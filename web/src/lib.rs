//! The console for a web page.
//!
//! On the desktop wasmi runs the cart. Here the browser does, which is a good
//! deal faster, and this module is its other half: the very same screen and
//! sound chip as in `host/`, compiled to WebAssembly too. Every function
//! below without `player_` in front is one that carts import. `player.js` hands
//! them to the cart as they are, so the browser checks that their types agree.
//!
//! The cart keeps a memory of its own, which code here can't see. What a call
//! points at is copied over first, by [`cart_read`].
//!
//! `trace`, `save` and `load` are about the page more than the console, so
//! they are in `player.js`. `web/check.mjs` checks that nothing is missing.

#![cfg(target_arch = "wasm32")]
// Drawing calls naturally take many coordinates.
#![allow(clippy::too_many_arguments)]

#[allow(dead_code)]
#[path = "../../host/src"]
mod host {
    pub mod audio;
    pub mod font;
    pub mod gfx;
    pub mod input;
    pub mod state;
}
// The console's own modules look for each other at the root.
use host::{audio, font, gfx, input, state};

use audio::modular::Cord;
use audio::{Chip, FilterMode, Source, RATE, VOICES};
use gfx::card::{self, Card, Copied, Draw, Vertex};
use gfx::d3::{self, Corner, Mesh, Picture, Place, Shape, Stamp};
use gfx::{Affine, ColorMode, Gfx, Sheet, Src, Tex};
use input::{key, Input};
use std::cell::UnsafeCell;

#[link(wasm_import_module = "page")]
extern "C" {
    /// Copies from the cart's memory into this one. 0 if the cart has no such
    /// bytes.
    fn cart_read(from: u32, len: u32, to: *mut u8) -> i32;
    fn cart_write(to: u32, len: u32, from: *const u8) -> i32;
    /// Stops the cart, by throwing: this never returns.
    fn halt(msg: *const u8, len: usize) -> !;
    fn log(msg: *const u8, len: usize);
    // The graphics card, in card.js: see `Card`.
    /// Takes what the card has to know, as JSON. 0 if there can't be one.
    fn card_open(about: *const u8, len: usize) -> i32;
    fn card_show(w: i32, h: i32, pixels: *const u32) -> i32;
    fn card_take(w: i32, h: i32, pixels: *mut u32) -> i32;
    fn card_clear_depth();
    fn card_mesh(id: u32, corners: *const Vertex, bytes: usize);
    fn card_image(id: u32, w: u32, h: u32, rgba: *const u8);
    fn card_drop_mesh(id: u32);
    fn card_drop_image(id: u32);
    fn card_draw(what: *const [i32; 14], uniforms: *const [f32; 4], copies: *const Copied, n: usize);
}

/// The card of the page.
struct PageCard;

impl PageCard {
    /// Whether the page has one.
    fn open() -> bool {
        let parts = |p: &[(&str, i32, u32, bool, usize)]| {
            let all: Vec<_> = p.iter().map(|(name, n, kind, share, at)| format!("[\"{name}\",{n},{kind},{share},{at}]")).collect();
            format!("[{}]", all.join(","))
        };
        let about = format!(
            "{{\"vertex\":{:?},\"fragment\":{:?},\"corner\":{},\"cornerBytes\":{},\"copy\":{},\"copyBytes\":{},\"uniforms\":{}}}",
            card::VERTEX_SHADER,
            card::FRAGMENT_SHADER,
            parts(&card::VERTEX),
            size_of::<Vertex>(),
            parts(&card::COPIED),
            size_of::<Copied>(),
            card::UNIFORMS,
        );
        unsafe { card_open(about.as_ptr(), about.len()) != 0 }
    }
}

impl Card for PageCard {
    fn show(&mut self, w: i32, h: i32, pixels: &[u32]) -> bool {
        unsafe { card_show(w, h, pixels.as_ptr()) != 0 }
    }
    fn take(&mut self, w: i32, h: i32, pixels: &mut [u32]) -> bool {
        unsafe { card_take(w, h, pixels.as_mut_ptr()) != 0 }
    }
    fn clear_depth(&mut self) {
        unsafe { card_clear_depth() }
    }
    fn mesh(&mut self, id: u32, corners: &[Vertex]) {
        unsafe { card_mesh(id, corners.as_ptr(), size_of_val(corners)) }
    }
    fn image(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) {
        unsafe { card_image(id, w, h, rgba.as_ptr()) }
    }
    fn drop_mesh(&mut self, id: u32) {
        unsafe { card_drop_mesh(id) }
    }
    fn drop_image(&mut self, id: u32) {
        unsafe { card_drop_image(id) }
    }
    fn draw(&mut self, d: &Draw) {
        let (x0, y0, x1, y1) = d.clip;
        let is = |b: bool| b as i32;
        let what = [
            d.mesh as i32, d.n as i32, d.image as i32, is(d.linear), is(d.repeat), is(d.two_sided), is(d.turned),
            is(d.keep), is(d.heed), d.blend as i32, x0, y0, x1 - x0, y1 - y0,
        ];
        unsafe { card_draw(&what, d.uniforms.as_ptr(), d.copies.as_ptr(), d.copies.len()) }
    }
}

struct Console {
    gfx: Gfx,
    audio: Chip,
    input: Input,
    /// Where the sprite sheet is in the cart's memory.
    sheet_at: u32,
    frame: u32,
    time: f64,
    rng: u64,
    fps: u32,
    quit: bool,
    /// Keys as the page has them, by the codes in `input::key`.
    keys: [u8; 256],
    rgb: Vec<u32>,
    sound: Vec<f32>,
    /// The last image of `d3_image`, and its bytes.
    picture: Option<(Picture, Vec<u8>)>,
}

impl Console {
    /// The bytes of an image, read again only if they may have changed.
    fn picture(&mut self, p: Picture) -> &[u8] {
        if p.version == 0 || self.picture.as_ref().is_none_or(|(q, _)| *q != p) {
            let bytes = read_image(p.ptr as i32, p.bpp as i32, p.w, p.h);
            image(&bytes, p.bpp as i32, p.w, p.h);
            self.picture = Some((p, bytes));
        }
        &self.picture.as_ref().unwrap().1
    }
}

struct Global(UnsafeCell<Option<Console>>);
// SAFETY: a page's WebAssembly has one thread.
unsafe impl Sync for Global {}
static CONSOLE: Global = Global(UnsafeCell::new(None));

fn con() -> &'static mut Console {
    // SAFETY: one thread, and no function here calls another that carts or
    // the page can call while it holds on to this.
    unsafe { &mut *CONSOLE.0.get() }.as_mut().expect("player_boot comes first")
}

/// The screen, to draw on or to look at.
fn g() -> &'static mut Gfx {
    let g = still();
    g.settle();
    g
}

/// The same for functions that do neither, so that a card may keep it.
fn still() -> &'static mut Gfx {
    &mut con().gfx
}

fn stop(msg: &str) -> ! {
    unsafe { halt(msg.as_ptr(), msg.len()) }
}

fn note(msg: &str) {
    unsafe { log(msg.as_ptr(), msg.len()) }
}

fn or_stop<T>(r: Result<T, String>) -> T {
    r.unwrap_or_else(|e| stop(&e))
}

fn finite(x: f32) -> f32 {
    if x.is_finite() { x } else { 0.0 }
}

// ----------------------------------------------------------- the cart's memory

/// `len` bytes at `ptr`, or the end of the cart.
fn read(ptr: u32, len: usize) -> Vec<u8> {
    let mut v = Vec::with_capacity(len);
    // SAFETY: `cart_read` fills all of it, or says that it didn't.
    unsafe {
        if u32::try_from(len).is_err() || cart_read(ptr, len as u32, v.as_mut_ptr()) == 0 {
            stop(&format!("memory access {ptr:#x}+{len} out of bounds"));
        }
        v.set_len(len);
    }
    v
}

fn write(ptr: u32, data: &[u8]) {
    if unsafe { cart_write(ptr, data.len() as u32, data.as_ptr()) } == 0 {
        stop(&format!("memory access {ptr:#x}+{} out of bounds", data.len()));
    }
}

/// Carts count bytes in `i32`; a negative number is a mistake, and too much.
fn read_n(ptr: i32, len: i32) -> Vec<u8> {
    read(ptr as u32, len as u32 as usize)
}

fn read_str(ptr: i32, len: i32) -> String {
    String::from_utf8_lossy(&read_n(ptr, len)).into_owned()
}

/// `n` records of `N` little-endian numbers.
fn read_records<const N: usize>(ptr: i32, n: i32) -> impl Iterator<Item = [[u8; 4]; N]> {
    let bytes = read(ptr as u32, n.max(0) as usize * N * 4);
    (0..n.max(0) as usize).map(move |r| {
        std::array::from_fn(|i| {
            let at = (r * N + i) * 4;
            [bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]
        })
    })
}

fn read_points(ptr: i32, n: i32) -> Vec<(i32, i32)> {
    read_records::<2>(ptr, n.clamp(0, 4096)).map(|p| p.map(i32::from_le_bytes)).map(|[x, y]| (x, y)).collect()
}

fn read_floats<const N: usize>(ptr: i32, n: i32) -> Vec<[f32; N]> {
    read_records::<N>(ptr, n).map(|p| p.map(f32::from_le_bytes)).collect()
}

fn read_affine(ptr: i32) -> Affine {
    Affine(read_floats::<6>(ptr, 1)[0])
}

/// The rows `from..to` of an image, and its bytes. Rows that don't start on a
/// byte come with all those above them; `.1` is how many were left out.
fn read_rows(ptr: i32, bpp: i32, stride: u32, from: u32, to: u32) -> (Vec<u8>, u32) {
    let bits = |rows: u32| stride as u64 * rows as u64 * bpp.max(0) as u64;
    let skip = if bits(1) % 8 == 0 { from } else { 0 };
    let (start, end) = (bits(skip) / 8, bits(to).div_ceil(8));
    if ptr as u32 as u64 + end > u32::MAX as u64 {
        stop(&format!("image at {ptr:#x} ({end} bytes) is outside cart memory"));
    }
    (read(ptr as u32 + start as u32, (end - start) as usize), skip)
}

fn read_image(ptr: i32, bpp: i32, w: u32, h: u32) -> Vec<u8> {
    read_rows(ptr, bpp, w, 0, h).0
}

fn image(bytes: &[u8], bpp: i32, stride: u32, rows: u32) -> Src<'_> {
    or_stop(Src::new(bytes, 0, bpp as u32, stride, rows))
}

/// The sprite sheet as it is now: carts may paint on it.
fn read_sheet() -> Vec<u8> {
    // Without a sheet the drawing function has something to say about it.
    g().sheet.map_or(Vec::new(), |s| read_image(con().sheet_at as i32, s.bpp as i32, s.w, s.h))
}

// ------------------------------------------------------------------- the page

#[no_mangle]
extern "C" fn player_boot(seed: u32) {
    std::panic::set_hook(Box::new(|p| stop(&format!("the console panicked: {p}"))));
    let console = Console {
        gfx: Gfx::new(320, 180, ColorMode::Indexed),
        audio: Chip::default(),
        input: Input::default(),
        sheet_at: 0,
        frame: 0,
        time: 0.0,
        rng: seed as u64 | 1,
        fps: 60,
        quit: false,
        keys: [0; 256],
        rgb: Vec::new(),
        sound: Vec::new(),
        picture: None,
    };
    // SAFETY: as in `con`.
    unsafe { *CONSOLE.0.get() = Some(console) };
    if PageCard::open() {
        card::plug_in(Box::new(PageCard));
    }
}

/// 256 bytes for the page to write to: which keys are down.
#[no_mangle]
extern "C" fn player_keys() -> *mut u8 {
    con().keys.as_mut_ptr()
}

/// Before the cart's `update`. `pad` is what gamepads and buttons on the page
/// hold; the keyboard's share is worked out from the keys.
#[no_mangle]
extern "C" fn player_begin_frame(pad: u32, x: i32, y: i32, inside: i32, buttons: u32, wheel: i32, dx: f32, dy: f32) {
    let c = con();
    c.gfx.frame_start();
    let i = &mut c.input;
    i.begin_frame();
    for (down, &k) in i.keys.iter_mut().zip(&c.keys) {
        *down = k != 0;
    }
    i.keys[key::ESCAPE as usize] |= pad & 1 << input::PAD_MENU != 0;
    i.map_buttons();
    i.buttons |= pad & input::PAD_MASK;
    i.mouse = (x, y);
    i.mouse_inside = inside != 0;
    i.mouse_buttons = buttons;
    i.wheel = wheel;
    i.motion = (dx, dy);
}

/// After the cart's `draw`: makes the frame's sound and gets the clock on.
#[no_mangle]
extern "C" fn player_end_frame() {
    let c = con();
    c.gfx.settle();
    c.audio.render_frame(c.fps);
    c.sound.extend(c.audio.take());
    c.frame = c.frame.wrapping_add(1);
    c.time += 1.0 / c.fps as f64;
}

/// The screen as R, G, B, A bytes, `width()` by `height()`.
#[no_mangle]
extern "C" fn player_screen() -> *const u32 {
    let c = con();
    // `init` may have drawn too, before the first frame.
    c.gfx.settle();
    c.gfx.to_rgb(&mut c.rgb);
    for p in &mut c.rgb {
        *p = p.swap_bytes() >> 8 | 0xFF00_0000;
    }
    c.rgb.as_ptr()
}

/// How many samples there are since the last `player_sound_taken`; left and
/// right take turns.
#[no_mangle]
extern "C" fn player_sound_len() -> usize {
    con().sound.len()
}

#[no_mangle]
extern "C" fn player_sound() -> *const f32 {
    con().sound.as_ptr()
}

#[no_mangle]
extern "C" fn player_sound_taken() {
    con().sound.clear();
}

#[no_mangle]
extern "C" fn player_fps() -> u32 {
    con().fps
}

#[no_mangle]
extern "C" fn player_quit() -> i32 {
    con().quit as i32
}

/// Whether the cart wants the pointer shown over the screen.
#[no_mangle]
extern "C" fn player_cursor() -> i32 {
    con().input.cursor as i32
}

/// The player took the pointer back.
#[no_mangle]
extern "C" fn player_release_grab() {
    con().input.grab = false;
}

// ------------------------------------------------------------ what carts import

/// Exports functions under their own names.
macro_rules! api {
    ($(fn $name:ident($($a:ident: $t:ty),*) $(-> $r:ty)? $body:block)*) => {
        $(#[no_mangle] extern "C" fn $name($($a: $t),*) $(-> $r)? $body)*
    };
}

// System.
api! {
    fn set_mode(w: i32, h: i32, mode: i32) -> i32 {
        match still().set_mode_number(w, h, mode) {
            Ok(()) => 0,
            Err(e) => {
                note(&format!("set_mode: {e}"));
                -1
            }
        }
    }
    fn width() -> i32 { still().w }
    fn height() -> i32 { still().h }
    fn color_mode() -> i32 { still().mode_number() }
    fn set_fps(fps: i32) { con().fps = fps.clamp(1, 240) as u32 }
    fn time() -> f64 { con().time }
    fn frame() -> i32 { con().frame as i32 }
    fn random() -> i32 {
        // xorshift64*
        let c = con();
        let mut x = c.rng;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        c.rng = x;
        (x.wrapping_mul(0x2545F4914F6CDD1D) >> 32) as i32
    }
    fn quit() { con().quit = true }
}

// Draw state.
api! {
    fn cls(c: i32) { still().cls(c as u32) }
    fn clip(x: i32, y: i32, w: i32, h: i32) { still().clip(x, y, w, h) }
    fn noclip() { still().noclip() }
    fn camera(x: i32, y: i32) { still().camera(x, y) }
    fn pattern(bits: i32) { still().set_pattern(bits as u32, None) }
    fn pattern_alt(bits: i32, alt: i32) { still().set_pattern(bits as u32, Some(alt as u32)) }
    fn blend(mode: i32) { still().set_blend(mode) }
    fn pal(from: i32, to: i32) { still().pal(from as u32, to as u32) }
    fn palt(c: i32, t: i32) { still().palt(c as u32, t != 0) }
    fn pal_reset() { still().pal_reset() }
    fn palette_set(i: i32, rgb: i32) { still().palette_set(i as u32, rgb as u32) }
    fn palette_get(i: i32) -> i32 { still().palette[(i & 0xFF) as usize] as i32 }
    fn palette_reset() { still().palette_reset() }
    fn palette_load(ptr: i32, count: i32) {
        for (i, [rgb]) in read_records::<1>(ptr, count.clamp(0, 256)).enumerate() {
            still().palette_set(i as u32, u32::from_le_bytes(rgb));
        }
    }
    fn font(id: i32, scale: i32) { still().set_font(id, scale) }
}

// Primitives and text.
api! {
    fn pset(x: i32, y: i32, c: i32) { g().pset(x, y, c as u32) }
    fn points(ptr: i32, n: i32) {
        for p in read_records::<3>(ptr, n.clamp(0, 1 << 20)) {
            let [x, y, c] = p.map(i32::from_le_bytes);
            g().pset(x, y, c as u32);
        }
    }
    fn pget(x: i32, y: i32) -> i32 { g().pget(x, y) as i32 }
    fn line(x0: i32, y0: i32, x1: i32, y1: i32, c: i32) { g().line(x0, y0, x1, y1, c as u32) }
    fn rect(x: i32, y: i32, w: i32, h: i32, c: i32) { g().rect(x, y, w, h, c as u32) }
    fn rectfill(x: i32, y: i32, w: i32, h: i32, c: i32) { g().rectfill(x, y, w, h, c as u32) }
    fn rrect(x: i32, y: i32, w: i32, h: i32, r: i32, c: i32) { g().rrect(x, y, w, h, r, c as u32) }
    fn rrectfill(x: i32, y: i32, w: i32, h: i32, r: i32, c: i32) { g().rrectfill(x, y, w, h, r, c as u32) }
    fn circ(x: i32, y: i32, r: i32, c: i32) { g().circ(x, y, r, c as u32) }
    fn circfill(x: i32, y: i32, r: i32, c: i32) { g().circfill(x, y, r, c as u32) }
    fn ellipse(x: i32, y: i32, rx: i32, ry: i32, c: i32) { g().ellipse(x, y, rx, ry, c as u32) }
    fn ellipsefill(x: i32, y: i32, rx: i32, ry: i32, c: i32) { g().ellipsefill(x, y, rx, ry, c as u32) }
    fn tri(x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: i32) { g().tri(x0, y0, x1, y1, x2, y2, c as u32) }
    fn trifill(x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: i32) { g().trifill(x0, y0, x1, y1, x2, y2, c as u32) }
    fn gradient(x: i32, y: i32, w: i32, h: i32, c0: i32, c1: i32, vertical: i32) {
        g().gradient(x, y, w, h, c0 as u32, c1 as u32, vertical != 0)
    }
    fn poly(ptr: i32, n: i32, c: i32) { g().poly(&read_points(ptr, n), c as u32) }
    fn polyfill(ptr: i32, n: i32, c: i32) { g().polyfill(&read_points(ptr, n), c as u32) }
    fn text(ptr: i32, len: i32, x: i32, y: i32, c: i32) -> i32 { g().text(&read_str(ptr, len), x, y, c as u32) }
    fn text_width(ptr: i32, len: i32) -> i32 { still().text_width(&read_str(ptr, len)) }
}

// Images.
api! {
    fn blit(ptr: i32, bpp: i32, w: i32, h: i32, x: i32, y: i32, flags: i32) {
        let (w, h) = (w.max(0) as u32, h.max(0) as u32);
        let bytes = read_image(ptr, bpp, w, h);
        let (dw, dh) = if flags as u32 & gfx::ROT_90 != 0 { (h, w) } else { (w, h) };
        g().blit(&image(&bytes, bpp, w, h), 0, 0, w, h, x, y, dw as i32, dh as i32, flags as u32);
    }
    fn blit_ex(ptr: i32, bpp: i32, stride: i32, sx: i32, sy: i32, sw: i32, sh: i32, dx: i32, dy: i32, dw: i32, dh: i32, flags: i32) {
        let [stride, sx, sy, sw, sh] = [stride, sx, sy, sw, sh].map(|v| v.max(0) as u32);
        if sx + sw > stride {
            stop("blit_ex: source rect wider than stride");
        }
        let (bytes, skip) = read_rows(ptr, bpp, stride, sy, sy + sh);
        let src = image(&bytes, bpp, stride, sy + sh - skip);
        g().blit(&src, sx, sy - skip, sw, sh, dx, dy, dw, dh, flags as u32);
    }
    fn blit_xf(ptr: i32, bpp: i32, stride: i32, sx: i32, sy: i32, sw: i32, sh: i32, m: i32, tint: i32, flags: i32) {
        let [stride, x, y, w, h] = [stride, sx, sy, sw, sh].map(|v| v.max(0) as u32);
        if x + w > stride {
            stop("blit_xf: source rect wider than stride");
        }
        let (bytes, skip) = read_rows(ptr, bpp, stride, y, y + h);
        let src = image(&bytes, bpp, stride, y + h - skip);
        let tex = Tex { src: &src, x, y: y - skip, w, h, flags: flags as u32, tint: tint as u32 };
        g().blit_xf(&tex, &read_affine(m));
    }
    fn tex_poly(ptr: i32, bpp: i32, w: i32, h: i32, pts: i32, n: i32, m: i32, tint: i32, flags: i32) {
        let (w, h) = (w.max(0) as u32, h.max(0) as u32);
        let bytes = read_image(ptr, bpp, w, h);
        let src = image(&bytes, bpp, w, h);
        let tex = Tex { src: &src, x: 0, y: 0, w, h, flags: flags as u32, tint: tint as u32 };
        let pts: Vec<_> = read_floats::<2>(pts, n.clamp(0, 4096)).iter().map(|p| (p[0], p[1])).collect();
        g().tex_poly(&tex, &pts, &read_affine(m));
    }
    fn tex_tris(ptr: i32, bpp: i32, w: i32, h: i32, verts: i32, n: i32, tint: i32, flags: i32) {
        let (w, h) = (w.max(0) as u32, h.max(0) as u32);
        let bytes = read_image(ptr, bpp, w, h);
        let src = image(&bytes, bpp, w, h);
        let tex = Tex { src: &src, x: 0, y: 0, w, h, flags: flags as u32, tint: tint as u32 };
        g().tex_tris(&tex, &read_floats::<4>(verts, n.clamp(0, 4096 * 3)));
    }
    fn sheet(ptr: i32, bpp: i32, w: i32, h: i32, cw: i32, ch: i32) {
        let (w, h) = (w.max(0) as u32, h.max(0) as u32);
        image(&read_image(ptr, bpp, w, h), bpp, w, h);
        con().sheet_at = ptr as u32;
        // `read_sheet` brings it to the start of a buffer.
        still().sheet = Some(Sheet { ptr: 0, bpp: bpp as u32, w, h, cw: cw.max(1) as u32, ch: ch.max(1) as u32 });
    }
    fn spr(n: i32, x: i32, y: i32, flags: i32) { spr_ex(n, x, y, 1, 1, 1, flags) }
    fn spr_ex(n: i32, x: i32, y: i32, cw: i32, ch: i32, scale: i32, flags: i32) {
        or_stop(g().sprite(&read_sheet(), n, x, y, cw, ch, scale, flags as u32))
    }
    fn map(ptr: i32, map_w: i32, mx: i32, my: i32, mw: i32, mh: i32, dx: i32, dy: i32, empty: i32) {
        let [map_w, mx, my, mw, mh] = [map_w, mx, my, mw, mh].map(|v| v.max(0));
        if mx + mw > map_w {
            stop("map: region wider than map");
        }
        let tiles = read_n(ptr, (my + mh) * map_w);
        or_stop(g().map(&read_sheet(), &tiles, map_w, mx, my, mw, mh, dx, dy, empty))
    }
    fn lightmap(light: i32, fade: i32, out: i32, w: i32, h: i32, ambient: i32) {
        if !(0..=1024).contains(&w) || !(0..=1024).contains(&h) {
            stop(&format!("lightmap: bad size {w}x{h}"));
        }
        let mut map = read_floats::<3>(light, w * h);
        let fade: Vec<f32> = read_floats::<1>(fade, w * h).into_iter().map(|f| f[0]).collect();
        gfx::light::spread(&mut map, &fade, w as usize, h as usize);
        let lit: Vec<u8> = map.into_iter().flat_map(|l| gfx::light::pixel(l, ambient as u32)).collect();
        write(out as u32, &lit);
    }
    fn fb_write(ptr: i32) { still().fb_write(&read(ptr as u32, still().fb_bytes())) }
    fn fb_read(ptr: i32) {
        let mut screen = vec![0; g().fb_bytes()];
        g().fb_read(&mut screen);
        write(ptr as u32, &screen);
    }
}

// 3D.
api! {
    fn d3_view(m: i32) { still().d3_view(read_floats::<16>(m, 1)[0]) }
    fn d3_model(m: i32) { still().d3_model(read_floats::<16>(m, 1)[0]) }
    fn d3_light(i: i32, x: f32, y: f32, z: f32, reach: f32, rgb: i32, power: f32) {
        still().d3_light(i, [x, y, z], reach, rgb as u32, power)
    }
    fn d3_ambient(sky: i32, ground: i32) { still().d3_ambient(sky as u32, ground as u32) }
    fn d3_fog(rgb: i32, near: f32, far: f32) { still().d3_fog(rgb as u32, near, far) }
    fn d3_clear() { still().d3_clear() }
    fn d3_tris(ptr: i32, bpp: i32, w: i32, h: i32, verts: i32, n: i32, tint: i32, flags: i32) {
        let (w, h) = (w.max(0) as u32, h.max(0) as u32);
        let bytes = read(verts as u32, n.clamp(0, d3::MOST_CORNERS) as usize * Corner::BYTES);
        let corners = bytes.chunks_exact(Corner::BYTES).map(Corner::read);
        if bpp == 0 || w == 0 || h == 0 {
            return still().d3_tris(None, corners, flags as u32);
        }
        let texels = read_image(ptr, bpp, w, h);
        let src = image(&texels, bpp, w, h);
        let tex = Tex { src: &src, x: 0, y: 0, w, h, flags: flags as u32, tint: tint as u32 };
        still().d3_tris(Some(&tex), corners, flags as u32);
    }
    fn d3_image(ptr: i32, bpp: i32, w: i32, h: i32, version: i32) {
        let p = Picture { ptr: ptr as u32, bpp: bpp as u32, w: w.max(0) as u32, h: h.max(0) as u32, version: version as u32 };
        let some = bpp != 0 && p.w != 0 && p.h != 0;
        if some {
            con().picture(p);
        }
        still().d3_image(some.then_some(p));
    }
    fn d3_mesh(corners: i32, n: i32, version: i32, places: i32, count: i32, flags: i32) {
        let mesh = Mesh::new(corners, n, version);
        let places: Vec<Place> = if places == 0 {
            vec![Place::HERE]
        } else {
            let bytes = read(places as u32, count.clamp(0, d3::MOST_STAMPS) as usize * Place::BYTES);
            bytes.chunks_exact(Place::BYTES).map(Place::read).collect()
        };
        let flags = flags as u32;
        let corners = if still().d3_needs(&mesh) { read(mesh.ptr, mesh.bytes()) } else { Vec::new() };
        let Some(p) = still().d3_picture() else {
            return still().d3_mesh(&mesh, None, &corners, &places, flags);
        };
        let src = image(con().picture(p), p.bpp as i32, p.w, p.h);
        let tex = Tex { src: &src, x: 0, y: 0, w: p.w, h: p.h, flags, tint: !0 };
        still().d3_mesh(&mesh, Some(&tex), &corners, &places, flags);
    }
    fn d3_shapes(shape: i32, stamps: i32, n: i32, flags: i32) {
        let shape = or_stop(Shape::load(|words| Ok(read(shape as u32, words * 4)), |e| e));
        let bytes = read(stamps as u32, n.clamp(0, d3::MOST_STAMPS) as usize * Stamp::BYTES);
        still().d3_shapes(&shape, bytes.chunks_exact(Stamp::BYTES).map(Stamp::read), flags as u32);
    }
}

// Input.
api! {
    fn btn(i: i32) -> i32 { con().input.btn(i as u32) as i32 }
    fn btnp(i: i32) -> i32 { con().input.btnp(i as u32) as i32 }
    fn buttons() -> i32 { con().input.buttons as i32 }
    fn key(k: i32) -> i32 { con().input.key(k as u32) as i32 }
    fn keyp(k: i32) -> i32 { con().input.keyp(k as u32) as i32 }
    fn mouse_x() -> i32 { con().input.mouse.0 }
    fn mouse_y() -> i32 { con().input.mouse.1 }
    fn mouse_buttons() -> i32 { con().input.mouse_buttons as i32 }
    fn mouse_wheel() -> i32 { con().input.wheel }
    fn mouse_pressed() -> i32 { con().input.mouse_pressed() as i32 }
    fn mouse_released() -> i32 { con().input.mouse_released() as i32 }
    fn mouse_inside() -> i32 { con().input.mouse_inside as i32 }
    fn cursor(show: i32) { con().input.cursor = show != 0 }
    fn mouse_grab(on: i32) { con().input.grab = on != 0 }
    fn mouse_grabbed() -> i32 { con().input.grab as i32 }
    fn mouse_dx() -> f32 { con().input.motion.0 }
    fn mouse_dy() -> f32 { con().input.motion.1 }
}

/// Changes a channel, if there is such a one.
fn voice(ch: i32, change: impl FnOnce(&mut audio::Voice)) {
    if let Some(v) = con().audio.voice(ch) {
        change(v);
    }
}

/// 0, or -1 when a sound function refused its arguments.
fn answer(ok: bool) -> i32 {
    if ok { 0 } else { -1 }
}

// Sound.
api! {
    fn snd_wave(ch: i32, ptr: i32, len: i32) -> i32 { answer(con().audio.set_wave(ch, &read_n(ptr, len))) }
    fn snd_noise(ch: i32, short: i32) { voice(ch, |v| v.set_source(Source::Noise { short: short != 0 })) }
    fn snd_freq(ch: i32, hz: f32) { voice(ch, |v| v.set_freq(finite(hz).max(0.0))) }
    fn snd_vol(ch: i32, vol: f32) { voice(ch, |v| v.volume = finite(vol).clamp(0.0, 1.0)) }
    fn snd_pan(ch: i32, pan: f32) { voice(ch, |v| v.pan = finite(pan).clamp(-1.0, 1.0)) }
    fn snd_env(ch: i32, a: f32, d: f32, s: f32, r: f32) { voice(ch, |v| v.env.set(finite(a), finite(d), finite(s), finite(r))) }
    fn snd_filter(ch: i32, mode: i32, cutoff: f32, res: f32) {
        voice(ch, |v| {
            v.filter = FilterMode::from_i32(mode);
            v.cutoff = finite(cutoff).clamp(10.0, 24_000.0);
            v.resonance = finite(res).clamp(0.0, 1.0);
        })
    }
    fn snd_on(ch: i32) { voice(ch, |v| v.note_on()) }
    fn snd_off(ch: i32) { voice(ch, |v| v.note_off()) }
    fn snd_master(vol: f32) { con().audio.master = finite(vol).clamp(0.0, 1.0) }

    fn snd_sample(slot: i32, ptr: i32, len: i32, format: i32) -> i32 {
        let done = con().audio.bank.load(slot, &read_n(ptr, len), format);
        if let Err(e) = &done {
            note(&format!("snd_sample: {e}"));
        }
        answer(done.is_ok())
    }
    fn snd_pcm(ch: i32, slot: i32, cycle: f32, flags: i32) -> i32 { answer(con().audio.set_sample(ch, slot, finite(cycle), flags)) }
    fn snd_loop(ch: i32, from: i32, to: i32) { voice(ch, |v| v.player.set_loop(from, to)) }
    fn snd_offset(ch: i32, at: i32) { voice(ch, |v| v.player.offset = at.max(0) as u32) }

    fn snd_on_for(ch: i32, secs: f32) {
        voice(ch, |v| {
            v.note_on();
            v.gate = (finite(secs).clamp(0.0, 3600.0) * RATE as f32) as u32 + 1;
        })
    }
    fn snd_shape(ch: i32, shape: f32) { voice(ch, |v| v.shape = finite(shape).clamp(-1.0, 1.0)) }
    fn snd_dirt(ch: i32, drive: f32, crush: f32) {
        voice(ch, |v| {
            v.drive = finite(drive).clamp(0.0, 1.0);
            v.crush = finite(crush).clamp(0.0, 1.0);
        })
    }
    fn snd_glide(ch: i32, secs: f32) { voice(ch, |v| v.glide.secs = finite(secs).clamp(0.0, 60.0)) }
    fn snd_lfo(ch: i32, which: i32, shape: i32, hz: f32, start: f32) {
        voice(ch, |v| {
            if let Some(lfo) = v.lfo.get_mut(which as usize) {
                lfo.shape = shape;
                lfo.hz = finite(hz).clamp(0.0, 20_000.0);
                lfo.start = finite(start).clamp(-1.0, 1.0);
            }
        })
    }
    fn snd_env2(ch: i32, a: f32, d: f32, s: f32, r: f32) { voice(ch, |v| v.env2.set(finite(a), finite(d), finite(s), finite(r))) }
    fn snd_seq(ch: i32, ptr: i32, len: i32, hz: f32, flags: i32) -> i32 {
        answer(con().audio.set_seq(ch, &read_n(ptr, len), finite(hz), flags))
    }
    fn snd_knob(ch: i32, value: f32) { voice(ch, |v| v.set_knob(finite(value).clamp(-1.0, 1.0))) }
    fn snd_patch(ch: i32, src: i32, dst: i32, amount: f32) -> i32 {
        let cord = Cord { src, dst, amount: finite(amount).clamp(-64.0, 64.0) };
        answer(con().audio.voice(ch).is_some_and(|v| v.plug(cord)))
    }
    fn snd_send(ch: i32, amount: f32) { voice(ch, |v| v.send = finite(amount).clamp(0.0, 1.0)) }
    fn snd_echo(time: f32, feedback: f32, tone: f32, wobble: f32, smear: f32) {
        con().audio.echo.set(finite(time), finite(feedback), finite(tone), finite(wobble), finite(smear))
    }
    fn snd_reset(ch: i32) {
        let chip = &mut con().audio;
        if ch == -1 {
            (0..VOICES as i32).for_each(|ch| chip.reset(ch));
            chip.echo = Default::default();
        } else {
            chip.reset(ch);
        }
    }
    fn snd_busy(ch: i32) -> i32 { con().audio.voice(ch).is_some_and(|v| v.busy()) as i32 }
    fn snd_meter(ch: i32) -> f32 { con().audio.voice(ch).map_or(0.0, |v| v.peak) }
}
