//! Cart loading and the host API exposed to WASM under the import module `lumen`.

use crate::audio::{Chip, FilterMode, Source};
use crate::gfx::{Affine, ColorMode, Gfx, Sheet, Src, Tex};
use crate::input::Input;
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use crate::state::{self, Dec, Enc};
use wasmi::{Caller, Config, Engine, Error, Instance, Linker, Memory, Module, Store, TrapCode, TypedFunc, Val};

pub const DEFAULT_W: i32 = 320;
pub const DEFAULT_H: i32 = 180;
pub const MAX_SAVE: usize = 64 * 1024;
const LOG_LINES: usize = 12;

/// Everything a cart can touch, owned by the wasmi store.
pub struct Console {
    pub gfx: Gfx,
    pub audio: Chip,
    pub input: Input,
    memory: Option<Memory>,
    pub frame: u32,
    pub time: f64,
    rng: u64,
    pub fps: u32,
    pub fps_changed: bool,
    pub quit: bool,
    save_path: Option<PathBuf>,
    pub log: VecDeque<String>,
}

impl Console {
    fn new(seed: u64, save_path: Option<PathBuf>) -> Console {
        Console {
            gfx: Gfx::new(DEFAULT_W, DEFAULT_H, ColorMode::Indexed),
            audio: Chip::default(),
            input: Input::default(),
            memory: None,
            frame: 0,
            time: 0.0,
            rng: seed | 1,
            fps: 60,
            fps_changed: true,
            quit: false,
            save_path,
            log: VecDeque::new(),
        }
    }

    fn random(&mut self) -> u32 {
        // xorshift64*
        let mut x = self.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.rng = x;
        (x.wrapping_mul(0x2545F4914F6CDD1D) >> 32) as u32
    }

    pub fn push_log(&mut self, line: String) {
        eprintln!("[cart] {line}");
        if self.log.len() == LOG_LINES {
            self.log.pop_front();
        }
        self.log.push_back(line);
    }
}

#[derive(Clone, Copy)]
pub struct Options {
    pub fuel: u64,
    pub seed: u64,
    /// Whether `save`/`load` use `<cart>.sav`. Off for throwaway runs such as previews.
    pub persist: bool,
}

pub struct Runtime {
    store: Store<Console>,
    instance: Option<Instance>,
    /// Export names of every mutable global (see `state::export_globals`).
    globals: Vec<String>,
    /// Hash of the cart binary, so states are not loaded into another cart.
    hash: u64,
    update: Option<TypedFunc<(), ()>>,
    draw: Option<TypedFunc<(), ()>>,
    fuel: u64,
    /// Seconds spent in `update` and in `draw` since the start.
    pub spent: [f64; 2],
    /// Fuel burnt in `update` and in `draw` since the start.
    pub burnt: [u64; 2],
    pub error: Option<String>,
}

impl Runtime {
    /// Loads a `.wasm` (or `.wat`) cart. Never fails: errors are captured in
    /// `self.error` so frontends can show them on screen.
    pub fn load(path: &Path, opts: &Options) -> Runtime {
        let mut config = Config::default();
        config.consume_fuel(true);
        let engine = Engine::new(&config);
        let save_path = opts.persist.then(|| path.with_extension("sav"));
        let store = Store::new(&engine, Console::new(opts.seed, save_path));
        let mut rt = Runtime {
            store,
            instance: None,
            globals: Vec::new(),
            hash: 0,
            update: None,
            draw: None,
            fuel: opts.fuel,
            spent: [0.0; 2],
            burnt: [0; 2],
            error: None,
        };
        if let Err(e) = rt.boot(&engine, path) {
            rt.fail(e);
        }
        rt
    }

    fn boot(&mut self, engine: &Engine, path: &Path) -> Result<(), String> {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        // Text carts are compiled to binary here so the module can be patched.
        let bytes = wat::parse_bytes(&bytes).map_err(|e| format!("invalid cart: {e}"))?;
        self.hash = state::fnv1a(&bytes);
        let (bytes, globals) = state::export_globals(&bytes);
        self.globals = globals;
        let module = Module::new(engine, &bytes[..]).map_err(|e| format!("invalid cart: {e}"))?;
        let mut linker = Linker::<Console>::new(engine);
        register(&mut linker).map_err(|e| format!("host API: {e}"))?;
        self.store.set_fuel(self.fuel).ok();
        let instance = linker
            .instantiate_and_start(&mut self.store, &module)
            .map_err(|e| describe(&e, "instantiate"))?;
        self.instance = Some(instance);
        let memory = instance.get_memory(&self.store, "memory");
        self.store.data_mut().memory = memory;
        let get = |name: &str| instance.get_typed_func::<(), ()>(&self.store, name).ok();
        self.update = get("update");
        self.draw = get("draw");
        let initialize = get("_initialize");
        let init = get("init");
        if self.update.is_none() && self.draw.is_none() {
            return Err("cart exports neither `update` nor `draw`".into());
        }
        for (name, f) in [("_initialize", initialize), ("init", init)] {
            if let Some(f) = f {
                self.store.set_fuel(self.fuel).ok();
                f.call(&mut self.store, ()).map_err(|e| describe(&e, name))?;
            }
        }
        Ok(())
    }

    /// Runs one frame: `update` then `draw`. Input must already be sampled.
    pub fn frame(&mut self) {
        if self.error.is_some() {
            return;
        }
        for (i, (name, f)) in [("update", self.update), ("draw", self.draw)].into_iter().enumerate() {
            if let Some(f) = f {
                self.store.set_fuel(self.fuel).ok();
                let t = std::time::Instant::now();
                let r = f.call(&mut self.store, ());
                self.spent[i] += t.elapsed().as_secs_f64();
                self.burnt[i] += self.fuel_used();
                if let Err(e) = r {
                    self.fail(describe(&e, name));
                    return;
                }
            }
        }
        let c = self.store.data_mut();
        let fps = c.fps;
        c.audio.render_frame(fps);
        c.frame = c.frame.wrapping_add(1);
        c.time += 1.0 / c.fps as f64;
    }

    /// Serialize the running cart: memory, mutable globals and console state.
    pub fn snapshot(&self) -> Result<Vec<u8>, String> {
        let instance = self.instance.ok_or("the cart is not running")?;
        let c = self.store.data();
        let mut e = Enc::default();
        e.buf.extend_from_slice(state::MAGIC);
        e.u64(self.hash);
        match c.memory {
            Some(m) => e.sparse(m.data(&self.store)),
            None => e.sparse(&[]),
        }
        let mut globals = Vec::new();
        for name in &self.globals {
            if let Some(g) = instance.get_global(&self.store, name) {
                let (tag, bits) = match g.get(&self.store) {
                    Val::I32(v) => (0, v as u32 as u64),
                    Val::I64(v) => (1, v as u64),
                    Val::F32(v) => (2, v.to_bits() as u64),
                    Val::F64(v) => (3, v.to_bits()),
                    _ => continue,
                };
                globals.push((name, tag, bits));
            }
        }
        e.u32(globals.len() as u32);
        for (name, tag, bits) in globals {
            e.str(name);
            e.u8(tag);
            e.u64(bits);
        }
        e.u32(c.frame);
        e.f64(c.time);
        e.u64(c.rng);
        e.u32(c.fps);
        let i = &c.input;
        e.u32(i.buttons);
        e.u32(i.prev_buttons);
        e.bytes(&i.keys.map(|k| k as u8));
        e.bytes(&i.prev_keys.map(|k| k as u8));
        c.gfx.save_state(&mut e);
        state::put_chip(&mut e, &c.audio);
        Ok(e.buf)
    }

    /// Restore a snapshot taken by [`Runtime::snapshot`] of the same cart.
    pub fn restore(&mut self, data: &[u8]) -> Result<(), String> {
        let instance = self.instance.ok_or("the cart is not running")?;
        if data.len() < 16 || &data[..8] != state::MAGIC {
            return Err("not a Lumen save state".into());
        }
        let mut d = Dec::new(&data[8..]);
        if d.u64()? != self.hash {
            return Err("this state belongs to a different build of the cart".into());
        }
        let mem = d.sparse()?;
        let mut globals = Vec::new();
        for _ in 0..d.u32()? {
            globals.push((d.str()?, d.u8()?, d.u64()?));
        }
        // Decode everything before touching the running cart.
        let frame = d.u32()?;
        let time = d.f64()?;
        let rng = d.u64()?;
        let fps = d.u32()?;
        let (buttons, prev_buttons) = (d.u32()?, d.u32()?);
        let (keys, prev_keys) = (d.bytes()?, d.bytes()?);
        let mut gfx = Gfx::new(DEFAULT_W, DEFAULT_H, ColorMode::Indexed);
        gfx.palette = self.store.data().gfx.palette;
        gfx.load_state(&mut d)?;
        let audio = state::get_chip(&mut d)?;

        if let Some(m) = self.store.data().memory {
            let page = 65536;
            let have = m.data(&self.store).len();
            if mem.len() > have {
                let pages = (mem.len() - have).div_ceil(page);
                m.grow(&mut self.store, pages as _).map_err(|e| format!("cannot grow memory: {e}"))?;
            }
            let dst = m.data_mut(&mut self.store);
            dst[..mem.len()].copy_from_slice(&mem);
            dst[mem.len()..].fill(0);
        }
        for (name, tag, bits) in globals {
            let Some(g) = instance.get_global(&self.store, &name) else { continue };
            let v = match tag {
                0 => Val::I32(bits as u32 as i32),
                1 => Val::I64(bits as i64),
                2 => Val::F32(f32::from_bits(bits as u32).into()),
                _ => Val::F64(f64::from_bits(bits).into()),
            };
            g.set(&mut self.store, v).map_err(|e| format!("cannot restore global {name}: {e}"))?;
        }
        let sheet = gfx.sheet;
        let c = self.store.data_mut();
        c.frame = frame;
        c.time = time;
        c.rng = rng;
        c.fps = fps.clamp(1, 240);
        c.fps_changed = true;
        c.input.buttons = buttons;
        c.input.prev_buttons = prev_buttons;
        for (k, &v) in c.input.keys.iter_mut().zip(keys) {
            *k = v != 0;
        }
        for (k, &v) in c.input.prev_keys.iter_mut().zip(prev_keys) {
            *k = v != 0;
        }
        c.gfx = gfx;
        c.gfx.sheet = sheet;
        c.audio = audio;
        c.quit = false;
        self.error = None;
        Ok(())
    }

    /// Instructions spent on the last callback.
    pub fn fuel_used(&self) -> u64 {
        self.fuel - self.store.get_fuel().unwrap_or(self.fuel)
    }

    pub fn console(&self) -> &Console {
        self.store.data()
    }

    pub fn console_mut(&mut self) -> &mut Console {
        self.store.data_mut()
    }

    /// Replace the screen with an error report.
    fn fail(&mut self, msg: String) {
        eprintln!("lumen: {msg}");
        let c = self.store.data_mut();
        let mut text = format!("CART HALTED\n\n{}\n", wrap(&msg, 76));
        if !c.log.is_empty() {
            text.push_str("\nLAST LOG LINES:\n");
            for l in &c.log {
                text.push_str(&wrap(l, 76));
                text.push('\n');
            }
        }
        text.push_str("\nF5 TO RELOAD");
        let mut g = Gfx::new(DEFAULT_W, DEFAULT_H, ColorMode::Indexed);
        g.cls(1);
        g.rectfill(0, 0, DEFAULT_W, 9, 4);
        g.set_font(1, 1);
        g.text(&text, 4, 2, 7);
        c.gfx = g;
        self.error = Some(msg);
    }
}

fn describe(e: &Error, during: &str) -> String {
    match e.as_trap_code() {
        Some(TrapCode::OutOfFuel) => format!("`{during}` exceeded the CPU budget (infinite loop?)"),
        Some(code) => format!("trap in `{during}`: {code}"),
        None => format!("error in `{during}`: {e}"),
    }
}

fn wrap(s: &str, width: usize) -> String {
    let mut out = String::new();
    for line in s.lines() {
        let mut col = 0;
        for word in line.split(' ') {
            if col > 0 && col + word.len() + 1 > width {
                out.push('\n');
                col = 0;
            } else if col > 0 {
                out.push(' ');
                col += 1;
            }
            out.push_str(word);
            col += word.len();
        }
        out.push('\n');
    }
    out.trim_end().to_owned()
}

// ---------------------------------------------------------------------- ABI

/// Borrow cart memory and console state together.
fn split<'a>(caller: &'a mut Caller<'_, Console>) -> Result<(&'a mut [u8], &'a mut Console), Error> {
    let mem = caller.data().memory.ok_or_else(|| Error::new("cart does not export `memory`"))?;
    Ok(mem.data_and_store_mut(caller))
}

fn range(mem_len: usize, ptr: i32, len: i32) -> Result<std::ops::Range<usize>, Error> {
    let (p, l) = (ptr as u32 as usize, len as u32 as usize);
    match p.checked_add(l) {
        Some(end) if end <= mem_len => Ok(p..end),
        _ => Err(Error::new(format!("memory access {p:#x}+{l} out of bounds"))),
    }
}

fn read_str(mem: &[u8], ptr: i32, len: i32) -> Result<String, Error> {
    Ok(String::from_utf8_lossy(&mem[range(mem.len(), ptr, len)?]).into_owned())
}

fn read_points(mem: &[u8], ptr: i32, n: i32) -> Result<Vec<(i32, i32)>, Error> {
    let n = n.clamp(0, 4096);
    let bytes = &mem[range(mem.len(), ptr, n * 8)?];
    Ok(bytes
        .chunks_exact(8)
        .map(|c| {
            (i32::from_le_bytes([c[0], c[1], c[2], c[3]]), i32::from_le_bytes([c[4], c[5], c[6], c[7]]))
        })
        .collect())
}

/// Reads `n` records of `N` little-endian floats.
fn read_floats<const N: usize>(mem: &[u8], ptr: i32, n: i32) -> Result<Vec<[f32; N]>, Error> {
    let bytes = &mem[range(mem.len(), ptr, n * N as i32 * 4)?];
    let float = |c: &[u8], i: usize| f32::from_le_bytes([c[i * 4], c[i * 4 + 1], c[i * 4 + 2], c[i * 4 + 3]]);
    Ok(bytes.chunks_exact(N * 4).map(|c| std::array::from_fn(|i| float(c, i))).collect())
}

fn read_affine(mem: &[u8], ptr: i32) -> Result<Affine, Error> {
    Ok(Affine(read_floats::<6>(mem, ptr, 1)?[0]))
}

fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

fn host_err(e: String) -> Error {
    Error::new(e)
}

type C<'a> = Caller<'a, Console>;

/// `gfx!(linker, "name", |g, a: i32, ...| expr)` — wraps a function that only needs `Gfx`.
macro_rules! gfx {
    ($l:ident, $name:literal, |$g:ident $(, $a:ident : $t:ty)*| $body:expr) => {
        $l.func_wrap("lumen", $name, |mut c: C<'_> $(, $a: $t)*| {
            let $g = &mut c.data_mut().gfx;
            $body
        })?;
    };
}

/// `con!(linker, "name", |c, a: i32, ...| expr)` — wraps a function on `Console`.
macro_rules! con {
    ($l:ident, $name:literal, |$c:ident $(, $a:ident : $t:ty)*| $body:expr) => {
        $l.func_wrap("lumen", $name, |mut caller: C<'_> $(, $a: $t)*| {
            let $c = caller.data_mut();
            $body
        })?;
    };
}

fn register(l: &mut Linker<Console>) -> Result<(), Error> {
    // -------------------------------------------------------------- system
    con!(l, "set_mode", |c, w: i32, h: i32, mode: i32| {
        let mode = if mode == 1 { ColorMode::Rgba } else { ColorMode::Indexed };
        match c.gfx.set_mode(w, h, mode) {
            Ok(()) => 0,
            Err(e) => {
                c.push_log(format!("set_mode: {e}"));
                -1
            }
        }
    });
    gfx!(l, "width", |g| g.w);
    gfx!(l, "height", |g| g.h);
    gfx!(l, "color_mode", |g| g.mode as i32);
    con!(l, "set_fps", |c, fps: i32| {
        c.fps = fps.clamp(1, 240) as u32;
        c.fps_changed = true;
    });
    con!(l, "time", |c| c.time);
    con!(l, "frame", |c| c.frame as i32);
    con!(l, "random", |c| c.random() as i32);
    con!(l, "quit", |c| c.quit = true);
    l.func_wrap("lumen", "trace", |mut caller: C<'_>, ptr: i32, len: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let s = read_str(mem, ptr, len)?;
        c.push_log(s);
        Ok(())
    })?;
    l.func_wrap("lumen", "save", |mut caller: C<'_>, ptr: i32, len: i32| -> Result<i32, Error> {
        let (mem, c) = split(&mut caller)?;
        let r = range(mem.len(), ptr, len)?;
        if r.len() > MAX_SAVE {
            return Ok(-1);
        }
        Ok(match &c.save_path {
            Some(p) => match std::fs::write(p, &mem[r]) {
                Ok(()) => 0,
                Err(e) => {
                    c.push_log(format!("save failed: {e}"));
                    -1
                }
            },
            None => -1,
        })
    })?;
    l.func_wrap("lumen", "load", |mut caller: C<'_>, ptr: i32, cap: i32| -> Result<i32, Error> {
        let (mem, c) = split(&mut caller)?;
        let r = range(mem.len(), ptr, cap)?;
        let Some(data) = c.save_path.as_ref().and_then(|p| std::fs::read(p).ok()) else {
            return Ok(-1);
        };
        let n = data.len().min(r.len());
        mem[r.start..r.start + n].copy_from_slice(&data[..n]);
        Ok(n as i32)
    })?;

    // ---------------------------------------------------------- draw state
    gfx!(l, "cls", |g, c: i32| g.cls(c as u32));
    gfx!(l, "clip", |g, x: i32, y: i32, w: i32, h: i32| g.clip(x, y, w, h));
    gfx!(l, "noclip", |g| g.noclip());
    gfx!(l, "camera", |g, x: i32, y: i32| g.camera(x, y));
    gfx!(l, "pattern", |g, bits: i32| g.set_pattern(bits as u32, None));
    gfx!(l, "pattern_alt", |g, bits: i32, alt: i32| g.set_pattern(bits as u32, Some(alt as u32)));
    gfx!(l, "blend", |g, mode: i32| g.set_blend(mode));
    gfx!(l, "pal", |g, from: i32, to: i32| g.pal(from as u32, to as u32));
    gfx!(l, "palt", |g, c: i32, t: i32| g.palt(c as u32, t != 0));
    gfx!(l, "pal_reset", |g| g.pal_reset());
    gfx!(l, "palette_set", |g, i: i32, rgb: i32| g.palette_set(i as u32, rgb as u32));
    gfx!(l, "palette_get", |g, i: i32| g.palette[(i & 0xFF) as usize] as i32);
    gfx!(l, "palette_reset", |g| g.palette_reset());
    l.func_wrap("lumen", "palette_load", |mut caller: C<'_>, ptr: i32, count: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let count = count.clamp(0, 256);
        let r = range(mem.len(), ptr, count * 4)?;
        for (i, b) in mem[r].chunks_exact(4).enumerate() {
            c.gfx.palette_set(i as u32, u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        }
        Ok(())
    })?;
    gfx!(l, "font", |g, id: i32, scale: i32| g.set_font(id, scale));

    // ---------------------------------------------------------- primitives
    gfx!(l, "pset", |g, x: i32, y: i32, c: i32| g.pset(x, y, c as u32));
    l.func_wrap("lumen", "points", |mut caller: C<'_>, ptr: i32, n: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let n = n.clamp(0, 1 << 20);
        for p in mem[range(mem.len(), ptr, n * 12)?].chunks_exact(12) {
            let at = |i: usize| i32::from_le_bytes([p[i], p[i + 1], p[i + 2], p[i + 3]]);
            c.gfx.pset(at(0), at(4), at(8) as u32);
        }
        Ok(())
    })?;
    gfx!(l, "pget", |g, x: i32, y: i32| g.pget(x, y) as i32);
    gfx!(l, "line", |g, x0: i32, y0: i32, x1: i32, y1: i32, c: i32| g.line(x0, y0, x1, y1, c as u32));
    gfx!(l, "rect", |g, x: i32, y: i32, w: i32, h: i32, c: i32| g.rect(x, y, w, h, c as u32));
    gfx!(l, "rectfill", |g, x: i32, y: i32, w: i32, h: i32, c: i32| g.rectfill(x, y, w, h, c as u32));
    gfx!(l, "rrect", |g, x: i32, y: i32, w: i32, h: i32, r: i32, c: i32| g.rrect(x, y, w, h, r, c as u32));
    gfx!(l, "rrectfill", |g, x: i32, y: i32, w: i32, h: i32, r: i32, c: i32| g.rrectfill(x, y, w, h, r, c as u32));
    gfx!(l, "circ", |g, x: i32, y: i32, r: i32, c: i32| g.circ(x, y, r, c as u32));
    gfx!(l, "circfill", |g, x: i32, y: i32, r: i32, c: i32| g.circfill(x, y, r, c as u32));
    gfx!(l, "ellipse", |g, x: i32, y: i32, rx: i32, ry: i32, c: i32| g.ellipse(x, y, rx, ry, c as u32));
    gfx!(l, "ellipsefill", |g, x: i32, y: i32, rx: i32, ry: i32, c: i32| g.ellipsefill(x, y, rx, ry, c as u32));
    gfx!(l, "tri", |g, x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: i32| g
        .tri(x0, y0, x1, y1, x2, y2, c as u32));
    gfx!(l, "trifill", |g, x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: i32| g
        .trifill(x0, y0, x1, y1, x2, y2, c as u32));
    gfx!(l, "gradient", |g, x: i32, y: i32, w: i32, h: i32, c0: i32, c1: i32, vertical: i32| g
        .gradient(x, y, w, h, c0 as u32, c1 as u32, vertical != 0));
    l.func_wrap("lumen", "poly", |mut caller: C<'_>, ptr: i32, n: i32, col: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let pts = read_points(mem, ptr, n)?;
        c.gfx.poly(&pts, col as u32);
        Ok(())
    })?;
    l.func_wrap("lumen", "polyfill", |mut caller: C<'_>, ptr: i32, n: i32, col: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let pts = read_points(mem, ptr, n)?;
        c.gfx.polyfill(&pts, col as u32);
        Ok(())
    })?;

    // ---------------------------------------------------------------- text
    l.func_wrap("lumen", "text", |mut caller: C<'_>, ptr: i32, len: i32, x: i32, y: i32, col: i32| -> Result<i32, Error> {
        let (mem, c) = split(&mut caller)?;
        let s = read_str(mem, ptr, len)?;
        Ok(c.gfx.text(&s, x, y, col as u32))
    })?;
    l.func_wrap("lumen", "text_width", |mut caller: C<'_>, ptr: i32, len: i32| -> Result<i32, Error> {
        let (mem, c) = split(&mut caller)?;
        let s = read_str(mem, ptr, len)?;
        Ok(c.gfx.text_width(&s))
    })?;

    // -------------------------------------------------------------- images
    l.func_wrap(
        "lumen",
        "blit",
        |mut caller: C<'_>, ptr: i32, bpp: i32, w: i32, h: i32, x: i32, y: i32, flags: i32| -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            let (w, h) = (w.max(0) as u32, h.max(0) as u32);
            let src = Src::new(mem, ptr as u32, bpp as u32, w, h).map_err(host_err)?;
            let (dw, dh) = if flags as u32 & crate::gfx::ROT_90 != 0 { (h, w) } else { (w, h) };
            c.gfx.blit(&src, 0, 0, w, h, x, y, dw as i32, dh as i32, flags as u32);
            Ok(())
        },
    )?;
    l.func_wrap(
        "lumen",
        "blit_ex",
        |mut caller: C<'_>,
         ptr: i32,
         bpp: i32,
         stride: i32,
         sx: i32,
         sy: i32,
         sw: i32,
         sh: i32,
         dx: i32,
         dy: i32,
         dw: i32,
         dh: i32,
         flags: i32|
         -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            let (sx, sy, sw, sh) = (sx.max(0) as u32, sy.max(0) as u32, sw.max(0) as u32, sh.max(0) as u32);
            let stride = stride.max(0) as u32;
            if sx + sw > stride {
                return Err(Error::new("blit_ex: source rect wider than stride"));
            }
            let src = Src::new(mem, ptr as u32, bpp as u32, stride, sy + sh).map_err(host_err)?;
            c.gfx.blit(&src, sx, sy, sw, sh, dx, dy, dw, dh, flags as u32);
            Ok(())
        },
    )?;
    l.func_wrap(
        "lumen",
        "blit_xf",
        |mut caller: C<'_>,
         ptr: i32,
         bpp: i32,
         stride: i32,
         sx: i32,
         sy: i32,
         sw: i32,
         sh: i32,
         m: i32,
         tint: i32,
         flags: i32|
         -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            let [stride, x, y, w, h] = [stride, sx, sy, sw, sh].map(|v| v.max(0) as u32);
            if x + w > stride {
                return Err(Error::new("blit_xf: source rect wider than stride"));
            }
            let src = Src::new(mem, ptr as u32, bpp as u32, stride, y + h).map_err(host_err)?;
            let tex = Tex { src: &src, x, y, w, h, flags: flags as u32, tint: tint as u32 };
            c.gfx.blit_xf(&tex, &read_affine(mem, m)?);
            Ok(())
        },
    )?;
    l.func_wrap(
        "lumen",
        "tex_poly",
        |mut caller: C<'_>, ptr: i32, bpp: i32, w: i32, h: i32, pts: i32, n: i32, m: i32, tint: i32, flags: i32| -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            let (w, h) = (w.max(0) as u32, h.max(0) as u32);
            let src = Src::new(mem, ptr as u32, bpp as u32, w, h).map_err(host_err)?;
            let tex = Tex { src: &src, x: 0, y: 0, w, h, flags: flags as u32, tint: tint as u32 };
            let pts: Vec<_> = read_floats::<2>(mem, pts, n.clamp(0, 4096))?.iter().map(|p| (p[0], p[1])).collect();
            c.gfx.tex_poly(&tex, &pts, &read_affine(mem, m)?);
            Ok(())
        },
    )?;
    l.func_wrap(
        "lumen",
        "tex_tris",
        |mut caller: C<'_>, ptr: i32, bpp: i32, w: i32, h: i32, verts: i32, n: i32, tint: i32, flags: i32| -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            let (w, h) = (w.max(0) as u32, h.max(0) as u32);
            let src = Src::new(mem, ptr as u32, bpp as u32, w, h).map_err(host_err)?;
            let tex = Tex { src: &src, x: 0, y: 0, w, h, flags: flags as u32, tint: tint as u32 };
            c.gfx.tex_tris(&tex, &read_floats::<4>(mem, verts, n.clamp(0, 4096 * 3))?);
            Ok(())
        },
    )?;
    l.func_wrap(
        "lumen",
        "sheet",
        |mut caller: C<'_>, ptr: i32, bpp: i32, w: i32, h: i32, cw: i32, ch: i32| -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            let sheet = Sheet {
                ptr: ptr as u32,
                bpp: bpp as u32,
                w: w.max(0) as u32,
                h: h.max(0) as u32,
                cw: cw.max(1) as u32,
                ch: ch.max(1) as u32,
            };
            Src::new(mem, sheet.ptr, sheet.bpp, sheet.w, sheet.h).map_err(host_err)?;
            c.gfx.sheet = Some(sheet);
            Ok(())
        },
    )?;
    l.func_wrap("lumen", "spr", |mut caller: C<'_>, n: i32, x: i32, y: i32, flags: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        draw_sprite(mem, &mut c.gfx, n, x, y, 1, 1, 1, flags)
    })?;
    l.func_wrap(
        "lumen",
        "spr_ex",
        |mut caller: C<'_>, n: i32, x: i32, y: i32, cw: i32, ch: i32, scale: i32, flags: i32| -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            draw_sprite(mem, &mut c.gfx, n, x, y, cw, ch, scale, flags)
        },
    )?;
    l.func_wrap(
        "lumen",
        "map",
        |mut caller: C<'_>,
         ptr: i32,
         map_w: i32,
         mx: i32,
         my: i32,
         mw: i32,
         mh: i32,
         dx: i32,
         dy: i32,
         empty: i32|
         -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            let (mx, my, mw, mh, map_w) = (mx.max(0), my.max(0), mw.max(0), mh.max(0), map_w.max(0));
            if mx + mw > map_w {
                return Err(Error::new("map: region wider than map"));
            }
            let r = range(mem.len(), ptr, (my + mh) * map_w)?;
            c.gfx.map(mem, &mem[r], map_w, mx, my, mw, mh, dx, dy, empty).map_err(host_err)
        },
    )?;
    l.func_wrap(
        "lumen",
        "lightmap",
        |mut caller: C<'_>, light: i32, fade: i32, out: i32, w: i32, h: i32, ambient: i32| -> Result<(), Error> {
            let (mem, _) = split(&mut caller)?;
            if !(0..=1024).contains(&w) || !(0..=1024).contains(&h) {
                return Err(Error::new(format!("lightmap: bad size {w}x{h}")));
            }
            let n = w * h;
            let mut map = read_floats::<3>(mem, light, n)?;
            let fade: Vec<f32> = read_floats::<1>(mem, fade, n)?.into_iter().map(|f| f[0]).collect();
            crate::gfx::light::spread(&mut map, &fade, w as usize, h as usize);
            let out = range(mem.len(), out, n * 4)?;
            for (o, l) in mem[out].chunks_exact_mut(4).zip(map) {
                o.copy_from_slice(&crate::gfx::light::pixel(l, ambient as u32));
            }
            Ok(())
        },
    )?;
    l.func_wrap("lumen", "fb_write", |mut caller: C<'_>, ptr: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let r = range(mem.len(), ptr, c.gfx.fb_bytes() as i32)?;
        c.gfx.fb_write(&mem[r]);
        Ok(())
    })?;
    l.func_wrap("lumen", "fb_read", |mut caller: C<'_>, ptr: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let r = range(mem.len(), ptr, c.gfx.fb_bytes() as i32)?;
        c.gfx.fb_read(&mut mem[r]);
        Ok(())
    })?;

    // --------------------------------------------------------------- input
    con!(l, "btn", |c, i: i32| c.input.btn(i as u32) as i32);
    con!(l, "btnp", |c, i: i32| c.input.btnp(i as u32) as i32);
    con!(l, "buttons", |c| c.input.buttons as i32);
    con!(l, "key", |c, k: i32| c.input.key(k as u32) as i32);
    con!(l, "keyp", |c, k: i32| c.input.keyp(k as u32) as i32);
    // --------------------------------------------------------------- audio
    l.func_wrap("lumen", "snd_wave", |mut caller: C<'_>, ch: i32, ptr: i32, len: i32| -> Result<i32, Error> {
        let (mem, c) = split(&mut caller)?;
        let r = range(mem.len(), ptr, len)?;
        Ok(if c.audio.set_wave(ch, &mem[r]) { 0 } else { -1 })
    })?;
    con!(l, "snd_noise", |c, ch: i32, short: i32| {
        if let Some(v) = c.audio.voice(ch) {
            v.source = Source::Noise { short: short != 0 };
        }
    });
    con!(l, "snd_freq", |c, ch: i32, hz: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.freq = if hz.is_finite() { hz.max(0.0) } else { 0.0 };
        }
    });
    con!(l, "snd_vol", |c, ch: i32, vol: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.volume = finite(vol).clamp(0.0, 1.0);
        }
    });
    con!(l, "snd_pan", |c, ch: i32, pan: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.pan = finite(pan).clamp(-1.0, 1.0);
        }
    });
    con!(l, "snd_env", |c, ch: i32, a: f32, d: f32, s: f32, r: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.attack = finite(a).clamp(0.0, 30.0);
            v.decay = finite(d).clamp(0.0, 30.0);
            v.sustain = finite(s).clamp(0.0, 1.0);
            v.release = finite(r).clamp(0.0, 30.0);
        }
    });
    con!(l, "snd_filter", |c, ch: i32, mode: i32, cutoff: f32, res: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.filter = FilterMode::from_i32(mode);
            v.cutoff = finite(cutoff).clamp(10.0, 24_000.0);
            v.resonance = finite(res).clamp(0.0, 1.0);
        }
    });
    con!(l, "snd_on", |c, ch: i32| {
        if let Some(v) = c.audio.voice(ch) {
            v.note_on();
        }
    });
    con!(l, "snd_off", |c, ch: i32| {
        if let Some(v) = c.audio.voice(ch) {
            v.note_off();
        }
    });
    con!(l, "snd_master", |c, vol: f32| c.audio.master = finite(vol).clamp(0.0, 1.0));

    // --------------------------------------------------------------- mouse
    con!(l, "mouse_x", |c| c.input.mouse.0);
    con!(l, "mouse_y", |c| c.input.mouse.1);
    con!(l, "mouse_buttons", |c| c.input.mouse_buttons as i32);
    con!(l, "mouse_wheel", |c| c.input.wheel);
    con!(l, "mouse_pressed", |c| c.input.mouse_pressed() as i32);
    con!(l, "mouse_released", |c| c.input.mouse_released() as i32);
    con!(l, "mouse_inside", |c| c.input.mouse_inside as i32);
    con!(l, "cursor", |c, show: i32| c.input.cursor = show != 0);
    con!(l, "mouse_grab", |c, on: i32| c.input.grab = on != 0);
    con!(l, "mouse_grabbed", |c| c.input.grab as i32);
    con!(l, "mouse_dx", |c| c.input.motion.0);
    con!(l, "mouse_dy", |c| c.input.motion.1);
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn draw_sprite(mem: &[u8], g: &mut Gfx, n: i32, x: i32, y: i32, cw: i32, ch: i32, scale: i32, flags: i32) -> Result<(), Error> {
    g.sprite(mem, n, x, y, cw, ch, scale, flags as u32).map_err(host_err)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    fn run_wat(name: &str, wat: &str, frames: u32) -> Runtime {
        let dir = std::env::temp_dir().join(format!("lumen-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.wat"));
        std::fs::write(&path, wat).unwrap();
        let mut rt = Runtime::load(&path, &Options { fuel: 1_000_000, seed: 1, persist: false });
        for _ in 0..frames {
            rt.frame();
        }
        rt
    }

    const HEADER: &str = r#"
        (import "lumen" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
        (import "lumen" "rectfill" (func $rectfill (param i32 i32 i32 i32 i32)))
        (import "lumen" "text" (func $text (param i32 i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
    "#;

    /// A cart whose state lives in a non-exported global and in memory, and
    /// which also drives the sound chip.
    pub(crate) const STATEFUL: &str = r#"(module
        (import "lumen" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
        (import "lumen" "rectfill" (func $rectfill (param i32 i32 i32 i32 i32)))
        (import "lumen" "random" (func $random (result i32)))
        (import "lumen" "snd_freq" (func $freq (param i32 f32)))
        (import "lumen" "snd_on" (func $on (param i32)))
        (memory (export "memory") 1)
        (global $x (mut i32) (i32.const 0))
        (func (export "init") (drop (call $set_mode (i32.const 32) (i32.const 32) (i32.const 0))) (call $on (i32.const 0)))
        (func (export "update")
            (global.set $x (i32.add (global.get $x) (i32.const 1)))
            (i32.store (i32.const 64) (i32.add (i32.load (i32.const 64)) (call $random)))
            (call $freq (i32.const 0) (f32.convert_i32_u (i32.and (i32.load (i32.const 64)) (i32.const 1023)))))
        (func (export "draw")
            (call $rectfill (i32.rem_u (global.get $x) (i32.const 32)) (i32.const 0) (i32.const 1) (i32.const 32)
                  (i32.load (i32.const 64)))))"#;

    fn screen(rt: &Runtime) -> Vec<u32> {
        let mut v = Vec::new();
        rt.console().gfx.to_rgb(&mut v);
        v
    }

    #[test]
    fn save_state_round_trip() {
        let mut rt = run_wat("stateful", STATEFUL, 10);
        assert!(rt.error.is_none(), "{:?}", rt.error);
        let snap = rt.snapshot().unwrap();
        let run = |rt: &mut Runtime| {
            let mut audio = Vec::new();
            for _ in 0..17 {
                rt.frame();
                audio.extend(rt.console_mut().audio.take());
            }
            (screen(rt), audio, rt.console().frame)
        };
        rt.console_mut().audio.take();
        let first = run(&mut rt);
        rt.restore(&snap).unwrap();
        rt.console_mut().audio.take();
        let second = run(&mut rt);
        assert_eq!(first.2, second.2);
        assert!(first.0 == second.0, "screens differ after restore");
        assert!(first.1 == second.1, "audio differs after restore");
        assert!(first.1.iter().any(|s| s.abs() > 0.01), "the cart should make sound");

        // A state from one cart must not load into another.
        let mut other = run_wat("other", &STATEFUL.replace("1023", "511"), 1);
        other.restore(&snap).expect_err("different cart");
    }

    #[test]
    fn draws_and_switches_mode() {
        let rt = run_wat(
            "ok",
            &format!(
                r#"(module {HEADER}
                (func (export "init") (drop (call $set_mode (i32.const 64) (i32.const 32) (i32.const 1))))
                (func (export "draw") (call $rectfill (i32.const 1) (i32.const 1) (i32.const 4) (i32.const 4) (i32.const 0x11223344))))"#
            ),
            3,
        );
        assert!(rt.error.is_none(), "{:?}", rt.error);
        let g = &rt.console().gfx;
        assert_eq!((g.w, g.h, g.mode), (64, 32, ColorMode::Rgba));
        assert_eq!(rt.console().frame, 3);
        assert_ne!(g.pget(2, 2), g.pget(10, 10));
    }

    #[test]
    fn runaway_loop_is_stopped_by_fuel() {
        let rt = run_wat(
            "loop",
            &format!(r#"(module {HEADER} (func (export "update") (loop $l (br $l))) (func (export "draw")))"#),
            1,
        );
        assert!(rt.error.as_deref().unwrap().contains("CPU budget"));
    }

    #[test]
    fn out_of_bounds_string_traps_cleanly() {
        let rt = run_wat(
            "oob",
            &format!(
                r#"(module {HEADER} (func (export "draw")
                    (drop (call $text (i32.const 65530) (i32.const 100) (i32.const 0) (i32.const 0) (i32.const 7)))))"#
            ),
            1,
        );
        assert!(rt.error.as_deref().unwrap().contains("out of bounds"));
        // The error screen replaced the cart's display.
        assert_eq!(rt.console().gfx.w, DEFAULT_W);
    }

    #[test]
    fn textured_shapes_read_cart_memory() {
        // A 1x1 RGBA texture at 0, an identity-ish matrix (scale 4) at 16, a
        // triangle's three x,y,u,v corners at 64.
        let cart = |call: &str| {
            format!(
                r#"(module
                (import "lumen" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
                (import "lumen" "blit_xf" (func $blit_xf (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32)))
                (import "lumen" "tex_tris" (func $tex_tris (param i32 i32 i32 i32 i32 i32 i32 i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "\11\22\33\ff")
                (func (export "init") (drop (call $set_mode (i32.const 32) (i32.const 32) (i32.const 1)))
                    (f32.store (i32.const 16) (f32.const 4)) (f32.store (i32.const 28) (f32.const 4))
                    (f32.store (i32.const 80) (f32.const 8)) (f32.store (i32.const 100) (f32.const 8)))
                (func (export "draw") {call}))"#
            )
        };
        let xf = |m: i32| format!("(call $blit_xf (i32.const 0) (i32.const 32) (i32.const 1) (i32.const 0) (i32.const 0) (i32.const 1) (i32.const 1) (i32.const {m}) (i32.const -1) (i32.const 0))");
        let tris = |n: i32| format!("(call $tex_tris (i32.const 0) (i32.const 32) (i32.const 1) (i32.const 1) (i32.const 64) (i32.const {n}) (i32.const -1) (i32.const 0))");
        for (name, call, hit, miss) in [("xf", xf(16), (3, 3), (4, 4)), ("tris", tris(3), (1, 1), (7, 7))] {
            let rt = run_wat(name, &cart(&call), 1);
            assert!(rt.error.is_none(), "{:?}", rt.error);
            let g = &rt.console().gfx;
            assert_eq!(g.pget(hit.0, hit.1), 0x112233FF, "{name}");
            assert_eq!(g.pget(miss.0, miss.1), 0x000000FF, "{name}");
        }
        for (name, call) in [("xf_oob", xf(65530)), ("tris_oob", tris(6000))] {
            assert!(run_wat(name, &cart(&call), 1).error.unwrap().contains("out of bounds"), "{name}");
        }
    }

    #[test]
    fn points_and_lightmaps_read_and_write_cart_memory() {
        // One point (3, 4, colour) at 0; a 3x3 light map at 64 lit at its left
        // edge, fades at 256, pixels at 512, whose middle is then drawn.
        let cart = |n: i32, w: i32| {
            format!(
                r#"(module
                (import "lumen" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
                (import "lumen" "points" (func $points (param i32 i32)))
                (import "lumen" "lightmap" (func $lightmap (param i32 i32 i32 i32 i32 i32)))
                (import "lumen" "pset" (func $pset (param i32 i32 i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "\03\00\00\00\04\00\00\00\ff\33\22\11")
                (func (export "init") (drop (call $set_mode (i32.const 32) (i32.const 32) (i32.const 1)))
                    (f32.store (i32.const 100) (f32.const 1)) (f32.store (i32.const 272) (f32.const 0.4)))
                (func (export "draw") (call $points (i32.const 0) (i32.const {n}))
                    (call $lightmap (i32.const 64) (i32.const 256) (i32.const 512) (i32.const {w}) (i32.const 3) (i32.const 0x000102))
                    (call $pset (i32.const 9) (i32.const 9) (i32.or (i32.const 255) (i32.shl (i32.load (i32.const 528)) (i32.const 8))))))"#
            )
        };
        let rt = run_wat("lights", &cart(1, 3), 1);
        assert!(rt.error.is_none(), "{:?}", rt.error);
        assert_eq!(rt.console().gfx.pget(3, 4), 0x112233FF);
        // R, G, B = 102, 1, 2, read back as a little-endian word.
        assert_eq!(rt.console().gfx.pget(9, 9), 0x020166FF);
        assert!(run_wat("points_oob", &cart(6000, 3), 1).error.unwrap().contains("out of bounds"));
        assert!(run_wat("light_bad", &cart(1, 5000), 1).error.unwrap().contains("bad size"));
    }

    #[test]
    fn missing_entry_points_reported() {
        let rt = run_wat("empty", "(module)", 0);
        assert!(rt.error.as_deref().unwrap().contains("neither"));
    }

    #[test]
    fn bad_mode_is_rejected_not_fatal() {
        let rt = run_wat(
            "badmode",
            &format!(
                r#"(module {HEADER}
                (global $r (export "r") (mut i32) (i32.const 0))
                (func (export "init") (global.set $r (call $set_mode (i32.const 5000) (i32.const 10) (i32.const 0))))
                (func (export "draw")))"#
            ),
            1,
        );
        assert!(rt.error.is_none());
        assert_eq!(rt.console().gfx.w, DEFAULT_W);
        assert!(rt.console().log.back().unwrap().contains("out of range"));
    }
}
