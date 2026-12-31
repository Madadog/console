//! Cart loading and the host API exposed to WASM under the import module `amigo`
//! (and `lumen`, its old name).

use crate::audio::modular::Cord;
use crate::audio::{Chip, FilterMode, Source, RATE, VOICES};
use crate::gfx::d3::{self, Corner, Mesh, Picture, Place, Shape, Stamp};
use crate::gfx::{Affine, ColorMode, Gfx, Sheet, Src, Tex};
use crate::input::Input;
use crate::replay::{Marked, Moment, Recorder, Replay, Start};
use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};
use crate::state::{self, Dec, Enc};
use wasmtime::{Cache, CacheConfig, Caller, Config, Engine, Error, Extern, ExternType, Instance, Linker, Memory, Module, Store, Trap, TypedFunc, Val};

/// What carts import the console's functions from.
const MODULE: &str = "amigo";
/// The same, for carts built when the console was called Lumen. Replays hold
/// copies of such carts too.
const OLD_MODULE: &str = "lumen";
pub const DEFAULT_W: i32 = 320;
pub const DEFAULT_H: i32 = 180;
pub const MAX_SAVE: usize = 64 * 1024;
const LOG_LINES: usize = 12;

/// Everything a cart can touch, owned by the wasmtime store.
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
    save: Save,
    pub log: VecDeque<String>,
    /// How many lines the cart has traced.
    pub traced: usize,
    /// Nobody is to hear of it: a run behind the scenes.
    pub quiet: bool,
    /// Sound calls so far, when somebody wants to know (`--lint`).
    pub calls: Option<Vec<SoundCall>>,
}

/// Where `save` and `load` go.
enum Save {
    Nowhere,
    File(PathBuf),
    /// For replays, which start from the save as it was and leave the file be.
    Memory(Option<Vec<u8>>),
}

impl Save {
    fn read(&self) -> Option<Vec<u8>> {
        match self {
            Save::Nowhere => None,
            Save::File(p) => std::fs::read(p).ok(),
            Save::Memory(m) => m.clone(),
        }
    }

    /// Whether there is anywhere to write to, and how that went.
    fn write(&mut self, data: &[u8]) -> Option<std::io::Result<()>> {
        match self {
            Save::Nowhere => None,
            Save::File(p) => Some(std::fs::write(p, data)),
            Save::Memory(m) => {
                *m = Some(data.to_vec());
                Some(Ok(()))
            }
        }
    }
}

/// One call to a sound function.
#[derive(Clone, Debug)]
pub struct SoundCall {
    pub frame: u32,
    pub name: &'static str,
    /// -1 for functions that aren't about a channel.
    pub ch: i32,
    /// The arguments after the channel; for `snd_wave`, a hash and a length.
    pub args: [f32; 5],
    /// What the channel was doing before the call: held, and how loud.
    pub held: bool,
    pub level: f32,
    pub refused: bool,
}

/// More calls than this tell nobody anything new.
const MAX_CALLS: usize = 1 << 20;

impl Console {
    fn new(seed: u64, save: Save) -> Console {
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
            save,
            log: VecDeque::new(),
            traced: 0,
            quiet: false,
            calls: None,
        }
    }

    /// Note a sound call, if anyone is listening.
    fn heard(&mut self, name: &'static str, ch: i32, args: &[f32]) {
        let Some(calls) = self.calls.as_mut().filter(|c| c.len() < MAX_CALLS) else { return };
        let mut a = [0.0; 5];
        a[..args.len()].copy_from_slice(args);
        let (held, level) = self.audio.voice(ch).map_or((false, 0.0), |v| (v.held_down(), v.env.now * v.volume));
        calls.push(SoundCall { frame: self.frame, name, ch, args: a, held, level, refused: false });
    }

    /// 0, or -1 when a sound function refused its arguments.
    fn answer(&mut self, ok: bool) -> i32 {
        if let Some(call) = self.calls.as_mut().and_then(|c| c.last_mut()) {
            call.refused = !ok;
        }
        if ok { 0 } else { -1 }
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
        self.traced += 1;
        // Somebody listening to the sound isn't reading this.
        if self.calls.is_none() && !self.quiet {
            eprintln!("[cart] {line}");
        }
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
    /// Whether to record a replay of the run.
    pub record: bool,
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
    rec: Option<Recorder>,
}

impl Runtime {
    /// Loads a `.wasm` (or `.wat`) cart. Never fails: errors are captured in
    /// `self.error` so frontends can show them on screen.
    pub fn load(path: &Path, opts: &Options) -> Runtime {
        Runtime::open(path, opts, None, Runtime::save_for(path, opts))
    }

    /// Like `load`, but noting every sound call, from the first.
    pub fn listen(path: &Path, opts: &Options) -> Runtime {
        Runtime::open(path, opts, Some(Vec::new()), Runtime::save_for(path, opts))
    }

    /// Starts a cart the way it was started for a replay.
    pub fn again(path: &Path, r: &Replay) -> Runtime {
        let opts = Options { fuel: r.start.fuel, seed: r.start.seed, persist: false, record: false };
        Runtime::open(path, &opts, None, Save::Memory(r.start.save.clone()))
    }

    fn save_for(path: &Path, opts: &Options) -> Save {
        if opts.persist { Save::File(path.with_extension("sav")) } else { Save::Nowhere }
    }

    fn open(path: &Path, opts: &Options, calls: Option<Vec<SoundCall>>, save: Save) -> Runtime {
        // As it is before the cart gets to change it.
        let saved = if opts.record { save.read() } else { None };
        let mut store = Store::new(engine(), Console::new(opts.seed, save));
        store.data_mut().calls = calls;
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
            rec: None,
        };
        match rt.boot(path) {
            Ok(code) if opts.record => {
                let start = Start { hash: rt.hash, seed: opts.seed, fuel: opts.fuel, fps: rt.console().fps, save: saved };
                rt.rec = Some(Recorder::new(path, code, start));
            }
            Ok(_) => {}
            Err(e) => rt.fail(e),
        }
        rt
    }

    /// Returns the cart's code.
    fn boot(&mut self, path: &Path) -> Result<Vec<u8>, String> {
        let bytes = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        // Text carts are compiled to binary here so the module can be patched.
        let code = wat::parse_bytes(&bytes).map_err(|e| format!("invalid cart: {e}"))?;
        self.hash = state::fnv1a(&code);
        let (bytes, globals) = state::export_globals(&code);
        self.globals = globals;
        let module = compile(&bytes).map_err(|e| format!("invalid cart: {e}"))?;
        let mut linker = Linker::<Console>::new(engine());
        register(&mut linker).map_err(|e| format!("host API: {e}"))?;
        self.store.set_fuel(self.fuel).ok();
        let instance = linker
            .instantiate(&mut self.store, &module)
            .map_err(|e| describe(&e, "instantiate"))?;
        self.instance = Some(instance);
        let memory = instance.get_memory(&mut self.store, "memory");
        self.store.data_mut().memory = memory;
        let mut get = |name: &str| instance.get_typed_func::<(), ()>(&mut self.store, name).ok();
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
        self.store.data_mut().gfx.settle();
        Ok(code.into_owned())
    }

    /// Runs one frame: `update` then `draw`. Input must already be sampled.
    pub fn frame(&mut self) {
        if self.error.is_some() {
            return;
        }
        if let Some(r) = &mut self.rec {
            r.input(&self.store.data().input);
        }
        self.store.data_mut().gfx.frame_start();
        for (i, (name, f)) in [("update", self.update.clone()), ("draw", self.draw.clone())].into_iter().enumerate() {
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
        c.gfx.settle();
        let fps = c.fps;
        c.audio.render_frame(fps);
        c.frame = c.frame.wrapping_add(1);
        c.time += 1.0 / c.fps as f64;
        if let Some(r) = &mut self.rec {
            r.ran(&self.store.data().gfx);
        }
    }

    /// Marks this moment in the replay being recorded.
    pub fn mark(&mut self, what: &str) -> Option<Marked> {
        self.rec.as_ref()?;
        let now = Moment::of(self).ok();
        self.rec.as_mut()?.mark(what, now)
    }

    /// The save file as it is now.
    pub fn saved(&self) -> Option<Vec<u8>> {
        self.store.data().save.read()
    }

    /// Changes the save of a cart that keeps it in memory, as replays do.
    pub fn set_saved(&mut self, data: Option<Vec<u8>>) {
        if let Save::Memory(m) = &mut self.store.data_mut().save {
            *m = data;
        }
    }

    /// The replay being recorded.
    pub fn recorder(&self) -> Option<&Recorder> {
        self.rec.as_ref()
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
                    Val::F32(v) => (2, v as u64),
                    Val::F64(v) => (3, v),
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
        let old = data.get(..8) == Some(&state::OLD_MAGIC[..]);
        if data.len() < 16 || !(old || &data[..8] == state::MAGIC) {
            return Err("not an Amigo save state".into());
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
        let audio = state::get_chip(&mut d, old)?;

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
                2 => Val::F32(bits as u32),
                _ => Val::F64(bits),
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
        if let Some(r) = &mut self.rec {
            r.state(data);
        }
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
        let c = self.store.data_mut();
        if c.calls.is_none() {
            eprintln!("amigo: {msg}");
        }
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
        // However short the run was, this is worth looking into.
        if let Some(r) = &mut self.rec {
            r.flush();
        }
    }
}

/// What a cart asks for that the console doesn't have, or has with other
/// arguments, in words.
pub fn bad_imports(bytes: &[u8]) -> Result<Vec<String>, String> {
    let module = compile(bytes).map_err(|e| format!("isn't a cart: {e}"))?;
    let mut linker = Linker::<Console>::new(engine());
    register(&mut linker).map_err(|e| format!("host API: {e}"))?;
    let mut store = Store::new(engine(), Console::new(1, Save::Nowhere));
    let mut bad = Vec::new();
    for import in module.imports() {
        // Anything but a function will show when it's run.
        let ExternType::Func(wanted) = import.ty() else { continue };
        let (name, from) = (import.name(), import.module());
        match linker.get(&mut store, from, name) {
            Ok(Extern::Func(f)) if f.ty(&store).matches(&wanted) => {}
            Ok(_) => bad.push(format!("imports `{name}` with the wrong arguments or result.")),
            Err(_) => {
                let why = if is_ours(from) {
                    "which this console doesn't have: a newer one may, or the name is wrong"
                } else {
                    "but carts only have `amigo` to import from: build for wasm32-unknown-unknown"
                };
                bad.push(format!("imports `{name}` from `{from}`, {why}."));
            }
        }
    }
    Ok(bad)
}

/// Whether the console's functions can be imported from this module.
pub fn is_ours(module: &str) -> bool {
    module == MODULE || module == OLD_MODULE
}

fn describe(e: &Error, during: &str) -> String {
    match e.downcast_ref::<Trap>() {
        Some(Trap::OutOfFuel) => format!("`{during}` exceeded the CPU budget (infinite loop?)"),
        Some(trap) => format!("trap in `{during}`: {}", trap.to_string().trim_start_matches("wasm trap: ")),
        // The cause alone, without where in the machine code it happened.
        None => format!("error in `{during}`: {}", e.root_cause()),
    }
}

/// Whether compiled carts are kept on disk (`--store-compiled`), so that they
/// start at once the next time. Counts from the first cart compiled.
pub static STORE_COMPILED: AtomicBool = AtomicBool::new(false);

/// The compiler of carts, set up once for all of them.
fn engine() -> &'static Engine {
    static ENGINE: OnceLock<Engine> = OnceLock::new();
    ENGINE.get_or_init(|| {
        let mut config = Config::new();
        config.consume_fuel(true);
        // So that replays run the same on every machine. NaNs are left as the
        // machine makes them: settling their bits would halve the speed of
        // carts that do much with floats.
        config.relaxed_simd_deterministic(true);
        if STORE_COMPILED.load(Ordering::Relaxed) {
            // In wasmtime's own folder, which it keeps from growing too big.
            // A cart is found by a hash of all of its code, the settings here
            // and the version of wasmtime.
            match Cache::new(CacheConfig::new()) {
                Ok(cache) => {
                    config.cache(Some(cache));
                }
                Err(e) => eprintln!("amigo: compiled carts can't be stored: {e}"),
            }
        }
        Engine::new(&config).expect("this machine can run compiled carts")
    })
}

/// Compiles a cart, unless it is the one compiled last: that takes a second
/// for a big one, and reloads and replays start the same cart again and again.
fn compile(code: &[u8]) -> Result<Module, Error> {
    static LAST: Mutex<Option<(Vec<u8>, Module)>> = Mutex::new(None);
    // Held while compiling, so that nobody compiles the same cart alongside.
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, module)) = last.as_ref().filter(|(of, _)| of == code) {
        return Ok(module.clone());
    }
    let module = Module::new(engine(), code)?;
    *last = Some((code.to_vec(), module.clone()));
    Ok(module)
}

pub fn wrap(s: &str, width: usize) -> String {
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

/// Borrow cart memory and console state together, to draw.
fn split<'a>(caller: &'a mut Caller<'_, Console>) -> Result<(&'a mut [u8], &'a mut Console), Error> {
    let (mem, c) = split_still(caller)?;
    c.gfx.settle();
    Ok((mem, c))
}

/// The same for functions that neither look at the screen nor draw on it.
fn split_still<'a>(caller: &'a mut Caller<'_, Console>) -> Result<(&'a mut [u8], &'a mut Console), Error> {
    let mem = caller.data().memory.ok_or_else(|| Error::msg("cart does not export `memory`"))?;
    Ok(mem.data_and_store_mut(caller))
}

fn range(mem_len: usize, ptr: i32, len: i32) -> Result<std::ops::Range<usize>, Error> {
    let (p, l) = (ptr as u32 as usize, len as u32 as usize);
    match p.checked_add(l) {
        Some(end) if end <= mem_len => Ok(p..end),
        _ => Err(Error::msg(format!("memory access {p:#x}+{l} out of bounds"))),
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
    Error::msg(e)
}

type C<'a> = Caller<'a, Console>;

/// `gfx!(linker, "name", |g, a: i32, ...| expr)` — wraps a function that only needs `Gfx`.
macro_rules! gfx {
    ($l:ident, $name:literal, |$g:ident $(, $a:ident : $t:ty)*| $body:expr) => {
        $l.func_wrap(MODULE, $name, |mut c: C<'_> $(, $a: $t)*| {
            let $g = &mut c.data_mut().gfx;
            $g.settle();
            $body
        })?;
    };
}

/// The same for functions that neither look at the screen nor draw on it, so
/// that a card may keep it.
macro_rules! still {
    ($l:ident, $name:literal, |$g:ident $(, $a:ident : $t:ty)*| $body:expr) => {
        $l.func_wrap(MODULE, $name, |mut c: C<'_> $(, $a: $t)*| {
            let $g = &mut c.data_mut().gfx;
            $body
        })?;
    };
}

/// `con!(linker, "name", |c, a: i32, ...| expr)` — wraps a function on `Console`.
macro_rules! con {
    ($l:ident, $name:literal, |$c:ident $(, $a:ident : $t:ty)*| $body:expr) => {
        $l.func_wrap(MODULE, $name, |mut caller: C<'_> $(, $a: $t)*| {
            let $c = caller.data_mut();
            $body
        })?;
    };
}

/// Like `con!`, for a sound function on channel `$ch`; also noted for `--lint`.
macro_rules! snd {
    ($l:ident, $name:literal, |$c:ident, $ch:ident $(, $a:ident : $t:ty)*| $body:expr) => {
        $l.func_wrap(MODULE, $name, |mut caller: C<'_>, $ch: i32 $(, $a: $t)*| {
            let $c = caller.data_mut();
            $c.heard($name, $ch, &[$($a as f32),*]);
            $body
        })?;
    };
}

fn register(l: &mut Linker<Console>) -> Result<(), Error> {
    // -------------------------------------------------------------- system
    con!(l, "set_mode", |c, w: i32, h: i32, mode: i32| {
        match c.gfx.set_mode_number(w, h, mode) {
            Ok(()) => 0,
            Err(e) => {
                c.push_log(format!("set_mode: {e}"));
                -1
            }
        }
    });
    still!(l, "width", |g| g.w);
    still!(l, "height", |g| g.h);
    still!(l, "color_mode", |g| g.mode_number());
    con!(l, "set_fps", |c, fps: i32| {
        c.fps = fps.clamp(1, 240) as u32;
        c.fps_changed = true;
    });
    con!(l, "time", |c| c.time);
    con!(l, "frame", |c| c.frame as i32);
    con!(l, "random", |c| c.random() as i32);
    con!(l, "quit", |c| c.quit = true);
    l.func_wrap(MODULE, "trace", |mut caller: C<'_>, ptr: i32, len: i32| -> Result<(), Error> {
        let (mem, c) = split_still(&mut caller)?;
        let s = read_str(mem, ptr, len)?;
        c.push_log(s);
        Ok(())
    })?;
    l.func_wrap(MODULE, "save", |mut caller: C<'_>, ptr: i32, len: i32| -> Result<i32, Error> {
        let (mem, c) = split_still(&mut caller)?;
        let r = range(mem.len(), ptr, len)?;
        if r.len() > MAX_SAVE {
            return Ok(-1);
        }
        Ok(match c.save.write(&mem[r]) {
            Some(Ok(())) => 0,
            Some(Err(e)) => {
                c.push_log(format!("save failed: {e}"));
                -1
            }
            None => -1,
        })
    })?;
    l.func_wrap(MODULE, "load", |mut caller: C<'_>, ptr: i32, cap: i32| -> Result<i32, Error> {
        let (mem, c) = split_still(&mut caller)?;
        let r = range(mem.len(), ptr, cap)?;
        let Some(data) = c.save.read() else {
            return Ok(-1);
        };
        let n = data.len().min(r.len());
        mem[r.start..r.start + n].copy_from_slice(&data[..n]);
        Ok(n as i32)
    })?;

    // Playing together goes by a link to the web site. Here everyone is alone.
    con!(l, "net_open", |_c, _open: i32| ());
    con!(l, "net_seats", |_c| 0);
    con!(l, "net_me", |_c| 0);
    con!(l, "net_token", |_c, _seat: i32| 0);
    con!(l, "net_send", |_c, _ptr: i32, _len: i32| -1);
    con!(l, "net_read", |_c, _seat: i32, _ptr: i32, _cap: i32| 0);
    con!(l, "net_pending", |_c| 0);
    con!(l, "net_spare", |_c| 100);
    con!(l, "net_hand", |_c, _kind: i32, _ptr: i32, _len: i32| ());
    con!(l, "net_take", |_c, _ptr: i32, _cap: i32| 0);
    con!(l, "net_ready", |_c| ());
    con!(l, "net_check", |_c, _hash: i32| ());

    // ---------------------------------------------------------- draw state
    still!(l, "cls", |g, c: i32| g.cls(c as u32));
    still!(l, "clip", |g, x: i32, y: i32, w: i32, h: i32| g.clip(x, y, w, h));
    still!(l, "noclip", |g| g.noclip());
    still!(l, "camera", |g, x: i32, y: i32| g.camera(x, y));
    still!(l, "pattern", |g, bits: i32| g.set_pattern(bits as u32, None));
    still!(l, "pattern_alt", |g, bits: i32, alt: i32| g.set_pattern(bits as u32, Some(alt as u32)));
    still!(l, "blend", |g, mode: i32| g.set_blend(mode));
    still!(l, "pal", |g, from: i32, to: i32| g.pal(from as u32, to as u32));
    still!(l, "palt", |g, c: i32, t: i32| g.palt(c as u32, t != 0));
    still!(l, "pal_reset", |g| g.pal_reset());
    still!(l, "palette_set", |g, i: i32, rgb: i32| g.palette_set(i as u32, rgb as u32));
    still!(l, "palette_get", |g, i: i32| g.palette[(i & 0xFF) as usize] as i32);
    still!(l, "palette_reset", |g| g.palette_reset());
    l.func_wrap(MODULE, "palette_load", |mut caller: C<'_>, ptr: i32, count: i32| -> Result<(), Error> {
        let (mem, c) = split_still(&mut caller)?;
        let count = count.clamp(0, 256);
        let r = range(mem.len(), ptr, count * 4)?;
        for (i, b) in mem[r].chunks_exact(4).enumerate() {
            c.gfx.palette_set(i as u32, u32::from_le_bytes([b[0], b[1], b[2], b[3]]));
        }
        Ok(())
    })?;
    still!(l, "font", |g, id: i32, scale: i32| g.set_font(id, scale));

    // ---------------------------------------------------------- primitives
    gfx!(l, "pset", |g, x: i32, y: i32, c: i32| g.pset(x, y, c as u32));
    l.func_wrap(MODULE, "points", |mut caller: C<'_>, ptr: i32, n: i32| -> Result<(), Error> {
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
    l.func_wrap(MODULE, "poly", |mut caller: C<'_>, ptr: i32, n: i32, col: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let pts = read_points(mem, ptr, n)?;
        c.gfx.poly(&pts, col as u32);
        Ok(())
    })?;
    l.func_wrap(MODULE, "polyfill", |mut caller: C<'_>, ptr: i32, n: i32, col: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let pts = read_points(mem, ptr, n)?;
        c.gfx.polyfill(&pts, col as u32);
        Ok(())
    })?;

    // ---------------------------------------------------------------- text
    l.func_wrap(MODULE, "text", |mut caller: C<'_>, ptr: i32, len: i32, x: i32, y: i32, col: i32| -> Result<i32, Error> {
        let (mem, c) = split(&mut caller)?;
        let s = read_str(mem, ptr, len)?;
        Ok(c.gfx.text(&s, x, y, col as u32))
    })?;
    l.func_wrap(MODULE, "text_width", |mut caller: C<'_>, ptr: i32, len: i32| -> Result<i32, Error> {
        let (mem, c) = split_still(&mut caller)?;
        let s = read_str(mem, ptr, len)?;
        Ok(c.gfx.text_width(&s))
    })?;

    // -------------------------------------------------------------- images
    l.func_wrap(
        MODULE,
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
        MODULE,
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
                return Err(Error::msg("blit_ex: source rect wider than stride"));
            }
            let src = Src::new(mem, ptr as u32, bpp as u32, stride, sy + sh).map_err(host_err)?;
            c.gfx.blit(&src, sx, sy, sw, sh, dx, dy, dw, dh, flags as u32);
            Ok(())
        },
    )?;
    l.func_wrap(
        MODULE,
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
                return Err(Error::msg("blit_xf: source rect wider than stride"));
            }
            let src = Src::new(mem, ptr as u32, bpp as u32, stride, y + h).map_err(host_err)?;
            let tex = Tex { src: &src, x, y, w, h, flags: flags as u32, tint: tint as u32 };
            c.gfx.blit_xf(&tex, &read_affine(mem, m)?);
            Ok(())
        },
    )?;
    l.func_wrap(
        MODULE,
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
        MODULE,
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
        MODULE,
        "sheet",
        |mut caller: C<'_>, ptr: i32, bpp: i32, w: i32, h: i32, cw: i32, ch: i32| -> Result<(), Error> {
            let (mem, c) = split_still(&mut caller)?;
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
    l.func_wrap(MODULE, "spr", |mut caller: C<'_>, n: i32, x: i32, y: i32, flags: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        draw_sprite(mem, &mut c.gfx, n, x, y, 1, 1, 1, flags)
    })?;
    l.func_wrap(
        MODULE,
        "spr_ex",
        |mut caller: C<'_>, n: i32, x: i32, y: i32, cw: i32, ch: i32, scale: i32, flags: i32| -> Result<(), Error> {
            let (mem, c) = split(&mut caller)?;
            draw_sprite(mem, &mut c.gfx, n, x, y, cw, ch, scale, flags)
        },
    )?;
    l.func_wrap(
        MODULE,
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
                return Err(Error::msg("map: region wider than map"));
            }
            let r = range(mem.len(), ptr, (my + mh) * map_w)?;
            c.gfx.map(mem, &mem[r], map_w, mx, my, mw, mh, dx, dy, empty).map_err(host_err)
        },
    )?;
    l.func_wrap(
        MODULE,
        "lightmap",
        |mut caller: C<'_>, light: i32, fade: i32, out: i32, w: i32, h: i32, ambient: i32| -> Result<(), Error> {
            let (mem, _) = split_still(&mut caller)?;
            if !(0..=1024).contains(&w) || !(0..=1024).contains(&h) {
                return Err(Error::msg(format!("lightmap: bad size {w}x{h}")));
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
    l.func_wrap(MODULE, "fb_write", |mut caller: C<'_>, ptr: i32| -> Result<(), Error> {
        let (mem, c) = split_still(&mut caller)?;
        let r = range(mem.len(), ptr, c.gfx.fb_bytes() as i32)?;
        c.gfx.fb_write(&mem[r]);
        Ok(())
    })?;
    l.func_wrap(MODULE, "fb_read", |mut caller: C<'_>, ptr: i32| -> Result<(), Error> {
        let (mem, c) = split(&mut caller)?;
        let r = range(mem.len(), ptr, c.gfx.fb_bytes() as i32)?;
        c.gfx.fb_read(&mut mem[r]);
        Ok(())
    })?;

    // ------------------------------------------------------------------ 3D
    l.func_wrap(MODULE, "d3_view", |mut caller: C<'_>, m: i32| -> Result<(), Error> {
        let (mem, c) = split_still(&mut caller)?;
        c.gfx.d3_view(read_floats::<16>(mem, m, 1)?[0]);
        Ok(())
    })?;
    l.func_wrap(MODULE, "d3_model", |mut caller: C<'_>, m: i32| -> Result<(), Error> {
        let (mem, c) = split_still(&mut caller)?;
        c.gfx.d3_model(read_floats::<16>(mem, m, 1)?[0]);
        Ok(())
    })?;
    still!(l, "d3_light", |g, i: i32, x: f32, y: f32, z: f32, reach: f32, rgb: i32, power: f32| g
        .d3_light(i, [x, y, z], reach, rgb as u32, power));
    still!(l, "d3_ambient", |g, sky: i32, ground: i32| g.d3_ambient(sky as u32, ground as u32));
    still!(l, "d3_fog", |g, rgb: i32, near: f32, far: f32| g.d3_fog(rgb as u32, near, far));
    still!(l, "d3_clear", |g| g.d3_clear());
    l.func_wrap(
        MODULE,
        "d3_tris",
        |mut caller: C<'_>, ptr: i32, bpp: i32, w: i32, h: i32, verts: i32, n: i32, tint: i32, flags: i32| -> Result<(), Error> {
            let (mem, c) = split_still(&mut caller)?;
            let (w, h) = (w.max(0) as u32, h.max(0) as u32);
            let n = n.clamp(0, d3::MOST_CORNERS);
            let corners = mem[range(mem.len(), verts, n * Corner::BYTES as i32)?].chunks_exact(Corner::BYTES).map(Corner::read);
            if bpp == 0 || w == 0 || h == 0 {
                c.gfx.d3_tris(None, corners, flags as u32);
                return Ok(());
            }
            let src = Src::new(mem, ptr as u32, bpp as u32, w, h).map_err(host_err)?;
            let tex = Tex { src: &src, x: 0, y: 0, w, h, flags: flags as u32, tint: tint as u32 };
            c.gfx.d3_tris(Some(&tex), corners, flags as u32);
            Ok(())
        },
    )?;
    l.func_wrap(MODULE, "d3_shapes", |mut caller: C<'_>, shape: i32, stamps: i32, n: i32, flags: i32| -> Result<(), Error> {
        let (mem, c) = split_still(&mut caller)?;
        let shape = Shape::load(|words| Ok(mem[range(mem.len(), shape, words as i32 * 4)?].to_vec()), host_err)?;
        let n = n.clamp(0, d3::MOST_STAMPS);
        let stamps = mem[range(mem.len(), stamps, n * Stamp::BYTES as i32)?].chunks_exact(Stamp::BYTES).map(Stamp::read);
        c.gfx.d3_shapes(&shape, stamps, flags as u32);
        Ok(())
    })?;

    l.func_wrap(MODULE, "d3_image", |mut caller: C<'_>, ptr: i32, bpp: i32, w: i32, h: i32, version: i32| -> Result<(), Error> {
        let (mem, c) = split_still(&mut caller)?;
        let (w, h) = (w.max(0) as u32, h.max(0) as u32);
        let p = Picture { ptr: ptr as u32, bpp: bpp as u32, w, h, version: version as u32 };
        let some = bpp != 0 && w != 0 && h != 0;
        if some {
            Src::new(mem, p.ptr, p.bpp, w, h).map_err(host_err)?;
        }
        c.gfx.d3_image(some.then_some(p));
        Ok(())
    })?;
    l.func_wrap(
        MODULE,
        "d3_mesh",
        |mut caller: C<'_>, corners: i32, n: i32, version: i32, places: i32, count: i32, flags: i32| -> Result<(), Error> {
            let (mem, c) = split_still(&mut caller)?;
            let mesh = Mesh::new(corners, n, version);
            let corners = &mem[range(mem.len(), corners, mesh.bytes() as i32)?];
            let places: Vec<Place> = if places == 0 {
                vec![Place::HERE]
            } else {
                let n = count.clamp(0, d3::MOST_STAMPS);
                mem[range(mem.len(), places, n * Place::BYTES as i32)?].chunks_exact(Place::BYTES).map(Place::read).collect()
            };
            let flags = flags as u32;
            let Some(p) = c.gfx.d3_picture() else {
                c.gfx.d3_mesh(&mesh, None, corners, &places, flags);
                return Ok(());
            };
            let src = Src::new(mem, p.ptr, p.bpp, p.w, p.h).map_err(host_err)?;
            let tex = Tex { src: &src, x: 0, y: 0, w: p.w, h: p.h, flags, tint: !0 };
            c.gfx.d3_mesh(&mesh, Some(&tex), corners, &places, flags);
            Ok(())
        },
    )?;

    // --------------------------------------------------------------- input
    con!(l, "btn", |c, i: i32| c.input.btn(i as u32) as i32);
    con!(l, "btnp", |c, i: i32| c.input.btnp(i as u32) as i32);
    con!(l, "buttons", |c| c.input.buttons as i32);
    con!(l, "key", |c, k: i32| c.input.key(k as u32) as i32);
    con!(l, "keyp", |c, k: i32| c.input.keyp(k as u32) as i32);
    // --------------------------------------------------------------- audio
    l.func_wrap(MODULE, "snd_wave", |mut caller: C<'_>, ch: i32, ptr: i32, len: i32| -> Result<i32, Error> {
        let (mem, c) = split_still(&mut caller)?;
        let r = range(mem.len(), ptr, len)?;
        c.heard("snd_wave", ch, &[(state::fnv1a(&mem[r.clone()]) & 0xFF_FFFF) as f32, len as f32]);
        let ok = c.audio.set_wave(ch, &mem[r]);
        Ok(c.answer(ok))
    })?;
    snd!(l, "snd_noise", |c, ch, short: i32| {
        if let Some(v) = c.audio.voice(ch) {
            v.set_source(Source::Noise { short: short != 0 });
        }
    });
    snd!(l, "snd_freq", |c, ch, hz: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.set_freq(if hz.is_finite() { hz.max(0.0) } else { 0.0 });
        }
    });
    snd!(l, "snd_vol", |c, ch, vol: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.volume = finite(vol).clamp(0.0, 1.0);
        }
    });
    snd!(l, "snd_pan", |c, ch, pan: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.pan = finite(pan).clamp(-1.0, 1.0);
        }
    });
    snd!(l, "snd_env", |c, ch, a: f32, d: f32, s: f32, r: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.env.set(finite(a), finite(d), finite(s), finite(r));
        }
    });
    snd!(l, "snd_filter", |c, ch, mode: i32, cutoff: f32, res: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.filter = FilterMode::from_i32(mode);
            v.cutoff = finite(cutoff).clamp(10.0, 24_000.0);
            v.resonance = finite(res).clamp(0.0, 1.0);
        }
    });
    snd!(l, "snd_on", |c, ch| {
        if let Some(v) = c.audio.voice(ch) {
            v.note_on();
        }
    });
    snd!(l, "snd_off", |c, ch| {
        if let Some(v) = c.audio.voice(ch) {
            v.note_off();
        }
    });
    con!(l, "snd_master", |c, vol: f32| {
        c.heard("snd_master", -1, &[vol]);
        c.audio.master = finite(vol).clamp(0.0, 1.0);
    });

    // ------------------------------------------------------ audio: samples
    l.func_wrap(MODULE, "snd_sample", |mut caller: C<'_>, slot: i32, ptr: i32, len: i32, format: i32| -> Result<i32, Error> {
        let (mem, c) = split_still(&mut caller)?;
        let r = range(mem.len(), ptr, len)?;
        c.heard("snd_sample", -1, &[slot as f32, len as f32, format as f32]);
        let done = c.audio.bank.load(slot, &mem[r], format);
        let ok = done.is_ok();
        if let Err(e) = done {
            c.push_log(format!("snd_sample: {e}"));
        }
        Ok(c.answer(ok))
    })?;
    snd!(l, "snd_pcm", |c, ch, slot: i32, cycle: f32, flags: i32| {
        let ok = c.audio.set_sample(ch, slot, finite(cycle), flags);
        c.answer(ok)
    });
    snd!(l, "snd_loop", |c, ch, from: i32, to: i32| {
        if let Some(v) = c.audio.voice(ch) {
            v.player.set_loop(from, to);
        }
    });
    snd!(l, "snd_offset", |c, ch, at: i32| {
        if let Some(v) = c.audio.voice(ch) {
            v.player.offset = at.max(0) as u32;
        }
    });

    // --------------------------------------------- audio: modulation, tone
    snd!(l, "snd_on_for", |c, ch, secs: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.note_on();
            v.gate = (finite(secs).clamp(0.0, 3600.0) * RATE as f32) as u32 + 1;
        }
    });
    snd!(l, "snd_shape", |c, ch, shape: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.shape = finite(shape).clamp(-1.0, 1.0);
        }
    });
    snd!(l, "snd_dirt", |c, ch, drive: f32, crush: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.drive = finite(drive).clamp(0.0, 1.0);
            v.crush = finite(crush).clamp(0.0, 1.0);
        }
    });
    snd!(l, "snd_glide", |c, ch, secs: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.glide.secs = finite(secs).clamp(0.0, 60.0);
        }
    });
    snd!(l, "snd_lfo", |c, ch, which: i32, shape: i32, hz: f32, start: f32| {
        if let Some(lfo) = c.audio.voice(ch).and_then(|v| v.lfo.get_mut(which as usize)) {
            lfo.shape = shape;
            lfo.hz = finite(hz).clamp(0.0, 20_000.0);
            lfo.start = finite(start).clamp(-1.0, 1.0);
        }
    });
    snd!(l, "snd_env2", |c, ch, a: f32, d: f32, s: f32, r: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.env2.set(finite(a), finite(d), finite(s), finite(r));
        }
    });
    l.func_wrap(MODULE, "snd_seq", |mut caller: C<'_>, ch: i32, ptr: i32, len: i32, hz: f32, flags: i32| -> Result<i32, Error> {
        let (mem, c) = split_still(&mut caller)?;
        let r = range(mem.len(), ptr, len)?;
        c.heard("snd_seq", ch, &[len as f32, hz, flags as f32]);
        let ok = c.audio.set_seq(ch, &mem[r], finite(hz), flags);
        Ok(c.answer(ok))
    })?;
    snd!(l, "snd_knob", |c, ch, value: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.set_knob(finite(value).clamp(-1.0, 1.0));
        }
    });
    snd!(l, "snd_patch", |c, ch, src: i32, dst: i32, amount: f32| {
        let cord = Cord { src, dst, amount: finite(amount).clamp(-64.0, 64.0) };
        let ok = c.audio.voice(ch).is_some_and(|v| v.plug(cord));
        c.answer(ok)
    });
    snd!(l, "snd_send", |c, ch, amount: f32| {
        if let Some(v) = c.audio.voice(ch) {
            v.send = finite(amount).clamp(0.0, 1.0);
        }
    });
    con!(l, "snd_echo", |c, time: f32, feedback: f32, tone: f32, wobble: f32, smear: f32| {
        c.heard("snd_echo", -1, &[time, feedback, tone, wobble, smear]);
        c.audio.echo.set(finite(time), finite(feedback), finite(tone), finite(wobble), finite(smear));
    });
    snd!(l, "snd_reset", |c, ch| {
        if ch == -1 {
            (0..VOICES as i32).for_each(|ch| c.audio.reset(ch));
            c.audio.echo = Default::default();
        } else {
            c.audio.reset(ch);
        }
    });
    con!(l, "snd_busy", |c, ch: i32| c.audio.voice(ch).is_some_and(|v| v.busy()) as i32);
    con!(l, "snd_meter", |c, ch: i32| c.audio.voice(ch).map_or(0.0, |v| v.peak));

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
    l.alias_module(MODULE, OLD_MODULE)?;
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
        let dir = std::env::temp_dir().join(format!("amigo-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("{name}.wat"));
        std::fs::write(&path, wat).unwrap();
        let mut rt = Runtime::load(&path, &Options { fuel: 1_000_000, seed: 1, persist: false, record: false });
        for _ in 0..frames {
            rt.frame();
        }
        rt
    }

    const HEADER: &str = r#"
        (import "amigo" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
        (import "amigo" "rectfill" (func $rectfill (param i32 i32 i32 i32 i32)))
        (import "amigo" "text" (func $text (param i32 i32 i32 i32 i32) (result i32)))
        (memory (export "memory") 1)
    "#;

    /// A cart whose state lives in a non-exported global and in memory, and
    /// which also drives the sound chip.
    pub(crate) const STATEFUL: &str = r#"(module
        (import "amigo" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
        (import "amigo" "rectfill" (func $rectfill (param i32 i32 i32 i32 i32)))
        (import "amigo" "random" (func $random (result i32)))
        (import "amigo" "snd_freq" (func $freq (param i32 f32)))
        (import "amigo" "snd_on" (func $on (param i32)))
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
    fn carts_from_when_it_was_lumen_still_run() {
        let old = STATEFUL.replace("\"amigo\"", "\"lumen\"");
        assert_ne!(old, STATEFUL);
        let (was, is) = (run_wat("lumen", &old, 10), run_wat("amigo", STATEFUL, 10));
        assert!(was.error.is_none(), "{:?}", was.error);
        assert_eq!(screen(&was), screen(&is));
        assert_eq!(bad_imports(&wat::parse_str(&old).unwrap()), Ok(vec![]));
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
                (import "amigo" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
                (import "amigo" "blit_xf" (func $blit_xf (param i32 i32 i32 i32 i32 i32 i32 i32 i32 i32)))
                (import "amigo" "tex_tris" (func $tex_tris (param i32 i32 i32 i32 i32 i32 i32 i32)))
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
                (import "amigo" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
                (import "amigo" "points" (func $points (param i32 i32)))
                (import "amigo" "lightmap" (func $lightmap (param i32 i32 i32 i32 i32 i32)))
                (import "amigo" "pset" (func $pset (param i32 i32 i32)))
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
    fn solid_shapes_read_cart_memory() {
        // An identity matrix at 0, a triangle across the screen at 64, a shape
        // of that one triangle at 200 and a stamp of it at 300.
        let f = |v: f32| v.to_le_bytes().map(|b| format!("\\{b:02x}")).concat();
        let w = |v: u32| v.to_le_bytes().map(|b| format!("\\{b:02x}")).concat();
        let at = [[-1.0, -1.0, 0.0f32], [3.0, -1.0, 0.0], [-1.0, 3.0, 0.0]];
        let unit: String = (0..16).map(|i| f((i % 5 == 0) as u32 as f32)).collect();
        let corners: String = at.iter().map(|p| p.map(f).concat() + &f(0.0) + &f(0.0) + &w(0x112233FF)).collect();
        let shape = w(3) + &w(1) + &at.map(|p| p.map(f).concat()).concat() + &[3, 0, 1, 2].map(w).concat();
        let stamp = [0.0, 0.0, 0.0, 1.0].map(f).concat() + &w(1) + &w(0x445566FF);
        let place = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0].map(f).concat() + &w(0xFFFF00FF);
        let cart = |call: &str| {
            format!(
                r#"(module
                (import "amigo" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
                (import "amigo" "d3_view" (func $view (param i32)))
                (import "amigo" "d3_tris" (func $tris (param i32 i32 i32 i32 i32 i32 i32 i32)))
                (import "amigo" "d3_shapes" (func $shapes (param i32 i32 i32 i32)))
                (import "amigo" "d3_image" (func $image (param i32 i32 i32 i32 i32)))
                (import "amigo" "d3_mesh" (func $mesh (param i32 i32 i32 i32 i32 i32)))
                (memory (export "memory") 1)
                (data (i32.const 0) "{unit}") (data (i32.const 64) "{corners}")
                (data (i32.const 200) "{shape}") (data (i32.const 300) "{stamp}")
                (data (i32.const 400) "{place}") (data (i32.const 500) "\ff\80\ff\ff")
                (func (export "init") (drop (call $set_mode (i32.const 32) (i32.const 32) (i32.const 2))))
                (func (export "draw") (call $view (i32.const 0)) {call}))"#
            )
        };
        let tris = |n: i32| format!("(call $tris (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 0) (i32.const 64) (i32.const {n}) (i32.const -1) (i32.const 32))");
        let shapes = |s: i32, n: i32| format!("(call $shapes (i32.const {s}) (i32.const 300) (i32.const {n}) (i32.const 32))");
        // Two frames, as the second must not find the first one in its way.
        let image = |ptr: i32| format!("(call $image (i32.const {ptr}) (i32.const 32) (i32.const 1) (i32.const 1) (i32.const 1))");
        let mesh = |n: i32, places: i32, count: i32| format!("(call $mesh (i32.const 64) (i32.const {n}) (i32.const 1) (i32.const {places}) (i32.const {count}) (i32.const 32))");
        let seen = [
            ("d3_tris", tris(3), 0x112233FF),
            ("d3_shapes", shapes(200, 1), 0x445566FF),
            // As it is, tinted, and cut out of an image too.
            ("d3_mesh", mesh(3, 0, 0), 0x112233FF),
            ("d3_mesh2", mesh(3, 400, 1), 0x112200FF),
            ("d3_mesh3", image(500) + &mesh(3, 0, 0), 0x111133FF),
            ("d3_mesh4", mesh(3, 400, 0), 0x000000FF),
        ];
        for (name, call, c) in seen {
            let rt = run_wat(name, &cart(&call), 2);
            assert!(rt.error.is_none(), "{:?}", rt.error);
            assert_eq!(rt.console().gfx.pget(20, 20), c, "{name}");
            assert_eq!(rt.console().gfx.mode_number(), 2);
        }
        let wrong = [
            ("d3_oob", tris(6000), "out of bounds"),
            ("d3_oob2", shapes(200, 6000), "out of bounds"),
            ("d3_oob3", mesh(6000, 0, 0), "out of bounds"),
            ("d3_oob4", mesh(3, 400, 6000), "out of bounds"),
            ("d3_oob5", image(65534), "outside cart memory"),
            ("d3_bad", shapes(8, 1), "a shape with"),
        ];
        for (name, call, why) in wrong {
            assert!(run_wat(name, &cart(&call), 1).error.unwrap().contains(why), "{name}");
        }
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

    /// A cart that plays `frames` frames of random calls to the sound functions
    /// carts had when the chip had four channels, with awkward arguments and
    /// channels that don't exist (but not 4-7, which do now).
    fn four_channel_cart(seed: u32, frames: u32) -> String {
        let mut x = seed.wrapping_mul(0x9E37_79B9) | 1;
        let mut rnd = move |n: u32| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x % n
        };
        let mut body = String::new();
        for f in 0..frames {
            body += &format!("(if (i32.eq (call $frame) (i32.const {f})) (then\n");
            for _ in 0..if f == 0 { 24 } else { rnd(5) } {
                let ch = [0, 1, 2, 3, 0, 1, 2, 3, 0, 1, 2, 3, -1, 8, 99][rnd(15) as usize];
                let hz = ["27.5", "110", "261.6256", "440", "1318.5", "7000", "15000", "90000", "0", "-5", "nan", "inf"][rnd(12) as usize];
                let unit = ["0", "0.1", "0.25", "0.5", "0.77", "1", "-0.5", "-1", "3", "nan"][rnd(10) as usize];
                let secs = ["0", "0.001", "0.01", "0.08", "0.3", "2", "-1", "inf"][rnd(8) as usize];
                body += &match rnd(12) {
                    0 | 1 => format!("(drop (call $wave (i32.const {ch}) (i32.const {}) (i32.const {})))", rnd(64), rnd(66)),
                    2 => format!("(call $noise (i32.const {ch}) (i32.const {}))", rnd(2)),
                    3 | 4 => format!("(call $freq (i32.const {ch}) (f32.const {hz}))"),
                    5 => format!("(call $vol (i32.const {ch}) (f32.const {unit}))"),
                    6 => format!("(call $pan (i32.const {ch}) (f32.const {unit}))"),
                    7 => format!("(call $env (i32.const {ch}) (f32.const {secs}) (f32.const 0.05) (f32.const {unit}) (f32.const {secs}))"),
                    8 => format!("(call $filter (i32.const {ch}) (i32.const {}) (f32.const {hz}) (f32.const {unit}))", rnd(6)),
                    9 | 10 => format!("(call $on (i32.const {ch}))"),
                    _ => match rnd(8) {
                        0 => format!("(call $master (f32.const {unit}))"),
                        _ => format!("(call $off (i32.const {ch}))"),
                    },
                };
                body.push('\n');
            }
            body += "))\n";
        }
        format!(
            r#"(module
            (import "amigo" "frame" (func $frame (result i32)))
            (import "amigo" "snd_wave" (func $wave (param i32 i32 i32) (result i32)))
            (import "amigo" "snd_noise" (func $noise (param i32 i32)))
            (import "amigo" "snd_freq" (func $freq (param i32 f32)))
            (import "amigo" "snd_vol" (func $vol (param i32 f32)))
            (import "amigo" "snd_pan" (func $pan (param i32 f32)))
            (import "amigo" "snd_env" (func $env (param i32 f32 f32 f32 f32)))
            (import "amigo" "snd_filter" (func $filter (param i32 i32 f32 f32)))
            (import "amigo" "snd_on" (func $on (param i32)))
            (import "amigo" "snd_off" (func $off (param i32)))
            (import "amigo" "snd_master" (func $master (param f32)))
            (memory (export "memory") 1)
            (data (i32.const 0) "\00\19\31\47\5a\6a\75\7d\7f\7d\75\6a\5a\47\31\19\00\e7\cf\b9\a6\96\8b\83\81\83\8b\96\a6\b9\cf\e7")
            (data (i32.const 32) "\7f\7f\7f\7f\81\81\81\81\7f\7f\81\81\7f\81\7f\81\81\91\a1\b1\c1\d1\e1\f1\01\11\21\31\41\51\61\71")
            (data (i32.const 64) "\80\00\7f\10\05\fb\80\7f\33\44\55\66\77\88\99\aa\bb\cc\dd\ee\ff\00\11\22\33\44\55\66\77\88\99\aa")
            (func (export "update") {body}))"#
        )
    }

    /// Hash of every bit of the sound a cart makes.
    fn hear(rt: &mut Runtime, frames: u32) -> u64 {
        let mut bytes = Vec::new();
        for _ in 0..frames {
            rt.frame();
            for s in rt.console_mut().audio.take() {
                bytes.extend_from_slice(&s.to_bits().to_le_bytes());
            }
        }
        assert!(rt.error.is_none(), "{:?}", rt.error);
        state::fnv1a(&bytes)
    }

    /// Recorded from the four-channel chip, before it grew: carts written for
    /// it must come out bit for bit the same. The hashes hold for one maths
    /// library (`sin`, `tan`, `exp` may differ in the last bit in others).
    #[test]
    #[cfg(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu"))]
    fn four_channel_carts_sound_the_same_to_the_bit() {
        let heard: Vec<u64> = (1..=12)
            .map(|seed| hear(&mut run_wat(&format!("four{seed}"), &four_channel_cart(seed, 150), 0), 150))
            .collect();
        assert!(heard == FOUR_CHANNELS, "the sound changed: {heard:#x?}");
    }

    const FOUR_CHANNELS: [u64; 12] = [
        0xfaf8d3ac34b95374,
        0xda1e7304fee7664c,
        0x551318ddf9e4211d,
        0x911b9dac5daa145d,
        0x1b3946f99f1520ee,
        0x68d552c0058d86ef,
        0xc26db4bba7e0b55e,
        0x83603969145730fc,
        0x4c41cbbf80eca323,
        0xdd29f23618a1a4f2,
        0xfaed037b026bbd83,
        0x722cebd0a87be9db,
    ];

    /// A state saved by the four-channel console, 60 frames into cart 5.
    /// Going on from it must sound as it did then.
    #[test]
    #[cfg(all(target_arch = "x86_64", target_os = "linux", target_env = "gnu"))]
    fn states_with_four_voices_still_load() {
        let mut state = include_bytes!("testdata/four-voices.state").to_vec();
        let mut rt = run_wat("fourstate", &four_channel_cart(5, 150), 0);
        assert_eq!(&state[..8], state::OLD_MAGIC);
        // The cart's own hash depends on how `wat` assembles it.
        state[8..16].copy_from_slice(&rt.hash.to_le_bytes());
        rt.restore(&state).unwrap();
        assert_eq!(hear(&mut rt, 90), 0x1c556646bae9cec5);
    }

    /// Every sound import, as WebAssembly text.
    const SOUND: &str = r#"
        (import "amigo" "frame" (func $frame (result i32)))
        (import "amigo" "snd_wave" (func $wave (param i32 i32 i32) (result i32)))
        (import "amigo" "snd_noise" (func $noise (param i32 i32)))
        (import "amigo" "snd_freq" (func $freq (param i32 f32)))
        (import "amigo" "snd_vol" (func $vol (param i32 f32)))
        (import "amigo" "snd_pan" (func $pan (param i32 f32)))
        (import "amigo" "snd_env" (func $env (param i32 f32 f32 f32 f32)))
        (import "amigo" "snd_filter" (func $filter (param i32 i32 f32 f32)))
        (import "amigo" "snd_on" (func $on (param i32)))
        (import "amigo" "snd_off" (func $off (param i32)))
        (import "amigo" "snd_sample" (func $sample (param i32 i32 i32 i32) (result i32)))
        (import "amigo" "snd_pcm" (func $pcm (param i32 i32 f32 i32) (result i32)))
        (import "amigo" "snd_loop" (func $loop (param i32 i32 i32)))
        (import "amigo" "snd_offset" (func $offset (param i32 i32)))
        (import "amigo" "snd_on_for" (func $on_for (param i32 f32)))
        (import "amigo" "snd_shape" (func $shape (param i32 f32)))
        (import "amigo" "snd_dirt" (func $dirt (param i32 f32 f32)))
        (import "amigo" "snd_glide" (func $glide (param i32 f32)))
        (import "amigo" "snd_lfo" (func $lfo (param i32 i32 i32 f32 f32)))
        (import "amigo" "snd_env2" (func $env2 (param i32 f32 f32 f32 f32)))
        (import "amigo" "snd_seq" (func $seq (param i32 i32 i32 f32 i32) (result i32)))
        (import "amigo" "snd_knob" (func $knob (param i32 f32)))
        (import "amigo" "snd_patch" (func $patch (param i32 i32 i32 f32) (result i32)))
        (import "amigo" "snd_send" (func $send (param i32 f32)))
        (import "amigo" "snd_echo" (func $echo (param f32 f32 f32 f32 f32)))
        (import "amigo" "snd_reset" (func $reset (param i32)))
        (import "amigo" "snd_busy" (func $busy (param i32) (result i32)))
        (import "amigo" "snd_meter" (func $meter (param i32) (result f32)))
        (memory (export "memory") 1)
        (data (i32.const 0) "\00\19\31\47\5a\6a\75\7d\7f\7d\75\6a\5a\47\31\19\00\e7\cf\b9\a6\96\8b\83\81\83\8b\96\a6\b9\cf\e7")
    "#;

    /// Runs, on frame N, the calls listed for it.
    pub fn sound_cart(frames: &[(u32, String)]) -> String {
        let body: String = frames.iter().map(|(f, calls)| format!("(if (i32.eq (call $frame) (i32.const {f})) (then {calls}))\n")).collect();
        format!("(module {SOUND} (func (export \"update\") {body}))")
    }

    /// Random calls to everything, with every sort of argument there is.
    fn wild_cart(seed: u32, frames: u32) -> String {
        let mut x = seed.wrapping_mul(0x9E37_79B9) | 1;
        let mut rnd = move |n: usize| {
            x ^= x << 13;
            x ^= x >> 17;
            x ^= x << 5;
            x as usize % n
        };
        let list = (0..frames).map(|f| {
            let calls = (0..if f == 0 { 60 } else { rnd(8) }).map(|_| {
                let ch = [0, 1, 2, 3, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7, -1, 8, i32::MIN][rnd(19)];
                let mut any = || {
                    let n = ["0", "0.01", "0.3", "0.5", "1", "-1", "2", "25", "440", "-300", "8000", "1e9", "1e38", "-1e38", "1e-40", "nan", "-inf", "inf"];
                    format!("(f32.const {})", n[rnd(n.len())])
                };
                let [a, b, c, d, e] = [any(), any(), any(), any(), any()];
                let mut int = || [0, 1, 2, 3, 4, 5, 6, 7, 8, 11, 16, 18, 24, 31, 40, 300, 4096, 60_000, -1, 1 << 30, i32::MAX, i32::MIN][rnd(22)];
                let (i, j) = (int(), int());
                let small = rnd(64);
                match rnd(27) {
                    0 => format!("(drop (call $wave (i32.const {ch}) (i32.const 0) (i32.const {small})))"),
                    1 => format!("(call $noise (i32.const {ch}) (i32.const {i}))"),
                    2 | 3 => format!("(call $freq (i32.const {ch}) {a})"),
                    4 => format!("(call $vol (i32.const {ch}) {a})"),
                    5 => format!("(call $pan (i32.const {ch}) {a})"),
                    6 => format!("(call $env (i32.const {ch}) {a} {b} {c} {d})"),
                    7 => format!("(call $filter (i32.const {ch}) (i32.const {i}) {a} {b})"),
                    8 | 9 => format!("(call $on (i32.const {ch}))"),
                    10 => format!("(call $on_for (i32.const {ch}) {a})"),
                    11 => format!("(call $off (i32.const {ch}))"),
                    12 => format!("(drop (call $sample (i32.const {}) (i32.const 0) (i32.const {}) (i32.const {})))", small % 4, small * 9, small % 3),
                    13 | 14 => format!("(drop (call $pcm (i32.const {ch}) (i32.const {}) {a} (i32.const {i})))", small % 5),
                    15 => format!("(call $loop (i32.const {ch}) (i32.const {i}) (i32.const {j}))"),
                    16 => format!("(call $offset (i32.const {ch}) (i32.const {i}))"),
                    17 => format!("(call $shape (i32.const {ch}) {a}) (call $knob (i32.const {ch}) {b})"),
                    18 => format!("(call $dirt (i32.const {ch}) {a} {b})"),
                    19 => format!("(call $glide (i32.const {ch}) {a})"),
                    20 => format!("(call $lfo (i32.const {ch}) (i32.const {}) (i32.const {i}) {a} {b})", small % 3),
                    21 => format!("(call $env2 (i32.const {ch}) {a} {b} {c} {d})"),
                    22 => format!("(drop (call $seq (i32.const {ch}) (i32.const 0) (i32.const {small}) {a} (i32.const {i})))"),
                    23 | 24 => format!("(drop (call $patch (i32.const {ch}) (i32.const {}) (i32.const {}) {a}))", if small < 32 { small as i32 } else { i }, small % 13),
                    25 => format!("(call $send (i32.const {ch}) {a}) (call $echo {a} {b} {c} {d} {e})"),
                    _ if small == 0 => format!("(call $reset (i32.const {ch}))"),
                    _ => format!("(drop (call $busy (i32.const {ch}))) (drop (call $meter (i32.const {ch})))"),
                }
            });
            (f, calls.collect::<Vec<_>>().join("\n"))
        });
        sound_cart(&list.collect::<Vec<_>>())
    }

    #[test]
    fn no_sound_call_can_hurt_the_console() {
        let mut loud = 0;
        for seed in 1..=40 {
            let mut rt = run_wat(&format!("wild{seed}"), &wild_cart(seed, 60), 0);
            for _ in 0..60 {
                rt.frame();
                let s = rt.console_mut().audio.take();
                assert!(s.iter().all(|x| x.abs() <= 1.0), "seed {seed}");
                loud += s.iter().any(|x| x.abs() > 0.01) as u32;
            }
            assert!(rt.error.is_none(), "{:?}", rt.error);
        }
        assert!(loud > 1000, "and they should make some noise: {loud}");
        // Samples outside the cart's memory stop the cart, not the console.
        for (ptr, len) in [(65_530, 100), (-1, 1), (0, -1)] {
            let calls = format!("(drop (call $sample (i32.const 0) (i32.const {ptr}) (i32.const {len}) (i32.const 0)))");
            let rt = run_wat("sample_oob", &sound_cart(&[(0, calls)]), 1);
            assert!(rt.error.unwrap().contains("out of bounds"));
        }
    }

    /// A tune on every part of the chip, still going when it is saved.
    fn full_cart() -> String {
        let start = r#"
            (drop (call $sample (i32.const 5) (i32.const 0) (i32.const 32) (i32.const 0)))
            (drop (call $sample (i32.const 6) (i32.const 0) (i32.const 32) (i32.const 1)))
            (call $echo (f32.const 0.2) (f32.const 0.8) (f32.const 2000) (f32.const 0.7) (f32.const 0.6))
            (drop (call $pcm (i32.const 7) (i32.const 5) (f32.const 32) (i32.const 3)))
            (drop (call $pcm (i32.const 6) (i32.const 6) (f32.const 64) (i32.const 4)))
            (drop (call $wave (i32.const 5) (i32.const 0) (i32.const 32)))
            (call $loop (i32.const 7) (i32.const 3) (i32.const 29))
            (call $freq (i32.const 7) (f32.const 220)) (call $freq (i32.const 6) (f32.const 330))
            (call $glide (i32.const 5) (f32.const 2)) (call $freq (i32.const 5) (f32.const 200)) (call $freq (i32.const 5) (f32.const 900))
            (call $lfo (i32.const 5) (i32.const 0) (i32.const 6) (f32.const 9) (f32.const 0))
            (call $lfo (i32.const 6) (i32.const 1) (i32.const 5) (f32.const 90) (f32.const -1))
            (drop (call $seq (i32.const 7) (i32.const 0) (i32.const 3) (f32.const 7) (i32.const 3)))
            (call $env2 (i32.const 5) (f32.const 1) (f32.const 1) (f32.const 0.5) (f32.const 1))
            (drop (call $patch (i32.const 7) (i32.const 4) (i32.const 0) (f32.const 0.2)))
            (drop (call $patch (i32.const 5) (i32.const 0) (i32.const 0) (f32.const 0.1)))
            (drop (call $patch (i32.const 5) (i32.const 1046) (i32.const 1) (f32.const 0.1)))
            (drop (call $patch (i32.const 6) (i32.const 1) (i32.const 6) (f32.const 2)))
            (drop (call $patch (i32.const 6) (i32.const 8) (i32.const 3) (f32.const 0.2)))
            (call $filter (i32.const 6) (i32.const 1) (f32.const 900) (f32.const 0.8))
            (call $dirt (i32.const 6) (f32.const 0.5) (f32.const 0.4)) (call $shape (i32.const 5) (f32.const 0.4))
            (call $send (i32.const 5) (f32.const 0.5)) (call $send (i32.const 7) (f32.const 0.3))
            (call $on (i32.const 5)) (call $on_for (i32.const 6) (f32.const 0.6)) (call $on (i32.const 7))"#;
        // What the console says back goes into the sound, too.
        let answer = "(call $pan (i32.const 5) (call $meter (i32.const 7)))";
        let all = (1..80).map(|f| (f, answer.to_string()));
        sound_cart(&std::iter::once((0, start.to_string())).chain(all).collect::<Vec<_>>())
    }

    #[test]
    fn states_hold_the_whole_sound_chip() {
        let mut rt = run_wat("full", &full_cart(), 25);
        let snap = rt.snapshot().unwrap();
        rt.console_mut().audio.take();
        let first = hear(&mut rt, 50);
        // Go somewhere else first, so nothing is right by luck.
        rt.console_mut().audio = Chip::default();
        rt.restore(&snap).unwrap();
        assert!(rt.console().audio.echo.awake > 0, "the echo should be sounding");
        assert_eq!(rt.console().audio.bank.used(), 64);
        assert_eq!(hear(&mut rt, 50), first);
        // And a state of a state is the same state.
        rt.restore(&snap).unwrap();
        assert!(rt.snapshot().unwrap() == snap);
    }

    #[test]
    fn damaged_states_are_refused_or_harmless() {
        let mut rt = run_wat("damaged", &full_cart(), 25);
        let snap = rt.snapshot().unwrap();
        // The sound chip is the last thing in a state.
        let mut e = Enc::default();
        state::put_chip(&mut e, &rt.console().audio);
        let start = snap.len() - e.buf.len();
        let mut x = 7u32;
        let mut rnd = |n: usize| {
            x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (x >> 8) as usize % n
        };
        for _ in 0..300 {
            let mut bad = snap.clone();
            for _ in 0..4 {
                // Mostly the settings, which come before the echo's long tape.
                let at = start + rnd(e.buf.len().min(7000));
                bad[at] = [0, 0xFF, 0x7F, 0x80, rnd(256) as u8][rnd(5)];
            }
            if rt.restore(&bad).is_ok() {
                rt.console_mut().audio.take();
                rt.console_mut().audio.render(1600);
                assert!(rt.console_mut().audio.take().iter().all(|x| x.abs() <= 1.0));
            }
        }
        rt.restore(&snap[..snap.len() - 9]).expect_err("cut short");
    }
}
