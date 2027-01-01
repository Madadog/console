//! Cart-side bindings for the Amigo fantasy console.
//!
//! Build carts as `cdylib` for `wasm32-unknown-unknown`. The quickest way to
//! write one is to implement [`Cart`] and invoke [`cart!`]:
//!
//! ```ignore
//! use amigo_sdk::*;
//!
//! struct Game { x: i32 }
//!
//! impl Cart for Game {
//!     fn init() -> Self {
//!         set_mode(320, 180, Mode::Indexed);
//!         Game { x: 0 }
//!     }
//!     fn update(&mut self) { if btn(RIGHT) { self.x += 1 } }
//!     fn draw(&mut self) {
//!         cls(1);
//!         circfill(self.x, 90, 8, 6);
//!     }
//! }
//!
//! cart!(Game);
//! ```
//!
//! Colours are `u32`. In [`Mode::Indexed`] only the low byte is used (a
//! palette index). In [`Mode::Rgba`] they are `0xRRGGBBAA`; see [`rgba`]/[`rgb`].

#![no_std]

#[cfg(feature = "std")]
extern crate std;

pub mod assets;
pub mod d3;
pub mod tunes;

/// Raw imports. Prefer the safe wrappers at the crate root.
pub mod sys {
    use crate::Point;
    #[link(wasm_import_module = "amigo")]
    extern "C" {
        pub fn set_mode(w: i32, h: i32, mode: i32) -> i32;
        pub fn width() -> i32;
        pub fn height() -> i32;
        pub fn color_mode() -> i32;
        pub fn set_fps(fps: i32);
        pub fn time() -> f64;
        pub fn frame() -> i32;
        pub fn random() -> i32;
        pub fn quit();
        pub fn trace(ptr: *const u8, len: i32);
        pub fn save(ptr: *const u8, len: i32) -> i32;
        pub fn load(ptr: *mut u8, cap: i32) -> i32;

        pub fn net_open(open: i32);
        pub fn net_seats() -> i32;
        pub fn net_me() -> i32;
        pub fn net_token(seat: i32) -> i32;
        pub fn net_send(ptr: *const u8, len: i32) -> i32;
        pub fn net_read(seat: i32, ptr: *mut u8, cap: i32) -> i32;
        pub fn net_pending() -> i32;
        pub fn net_spare() -> i32;
        pub fn net_hand(kind: i32, ptr: *const u8, len: i32);
        pub fn net_take(ptr: *mut u8, cap: i32) -> i32;
        pub fn net_ready();
        pub fn net_check(hash: i32);

        pub fn cls(c: u32);
        pub fn clip(x: i32, y: i32, w: i32, h: i32);
        pub fn noclip();
        pub fn camera(x: i32, y: i32);
        pub fn pattern(bits: u32);
        pub fn pattern_alt(bits: u32, alt: u32);
        pub fn blend(mode: i32);
        pub fn pal(from: u32, to: u32);
        pub fn palt(c: u32, transparent: i32);
        pub fn pal_reset();
        pub fn palette_set(i: u32, rgb: u32);
        pub fn palette_get(i: u32) -> u32;
        pub fn palette_reset();
        pub fn palette_load(ptr: *const u32, count: i32);
        pub fn font(id: i32, scale: i32);

        pub fn pset(x: i32, y: i32, c: u32);
        pub fn points(xyc: *const Point, n: i32);
        pub fn pget(x: i32, y: i32) -> u32;
        pub fn line(x0: i32, y0: i32, x1: i32, y1: i32, c: u32);
        pub fn rect(x: i32, y: i32, w: i32, h: i32, c: u32);
        pub fn rectfill(x: i32, y: i32, w: i32, h: i32, c: u32);
        pub fn rrect(x: i32, y: i32, w: i32, h: i32, r: i32, c: u32);
        pub fn rrectfill(x: i32, y: i32, w: i32, h: i32, r: i32, c: u32);
        pub fn circ(x: i32, y: i32, r: i32, c: u32);
        pub fn circfill(x: i32, y: i32, r: i32, c: u32);
        pub fn ellipse(x: i32, y: i32, rx: i32, ry: i32, c: u32);
        pub fn ellipsefill(x: i32, y: i32, rx: i32, ry: i32, c: u32);
        pub fn tri(x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: u32);
        pub fn trifill(x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: u32);
        pub fn poly(pts: *const i32, n: i32, c: u32);
        pub fn polyfill(pts: *const i32, n: i32, c: u32);
        pub fn gradient(x: i32, y: i32, w: i32, h: i32, c0: u32, c1: u32, vertical: i32);

        pub fn text(ptr: *const u8, len: i32, x: i32, y: i32, c: u32) -> i32;
        pub fn text_width(ptr: *const u8, len: i32) -> i32;

        pub fn blit(ptr: *const u8, bpp: i32, w: i32, h: i32, x: i32, y: i32, flags: i32);
        pub fn blit_ex(
            ptr: *const u8, bpp: i32, stride: i32,
            sx: i32, sy: i32, sw: i32, sh: i32,
            dx: i32, dy: i32, dw: i32, dh: i32, flags: i32,
        );
        pub fn blit_xf(
            ptr: *const u8, bpp: i32, stride: i32,
            sx: i32, sy: i32, sw: i32, sh: i32,
            m: *const f32, tint: u32, flags: i32,
        );
        pub fn tex_poly(ptr: *const u8, bpp: i32, w: i32, h: i32, uv: *const f32, n: i32, m: *const f32, tint: u32, flags: i32);
        pub fn tex_tris(ptr: *const u8, bpp: i32, w: i32, h: i32, xyuv: *const f32, n: i32, tint: u32, flags: i32);
        pub fn sheet(ptr: *const u8, bpp: i32, w: i32, h: i32, cw: i32, ch: i32);
        pub fn spr(n: i32, x: i32, y: i32, flags: i32);
        pub fn spr_ex(n: i32, x: i32, y: i32, cw: i32, ch: i32, scale: i32, flags: i32);
        pub fn map(ptr: *const u8, map_w: i32, mx: i32, my: i32, mw: i32, mh: i32, dx: i32, dy: i32, empty: i32);
        pub fn lightmap(rgb: *const f32, fade: *const f32, out: *mut u32, w: i32, h: i32, ambient: u32);
        pub fn fb_write(ptr: *const u8);
        pub fn fb_read(ptr: *mut u8);

        pub fn d3_view(m: *const f32);
        pub fn d3_model(m: *const f32);
        pub fn d3_light(i: i32, x: f32, y: f32, z: f32, reach: f32, rgb: u32, power: f32);
        pub fn d3_ambient(sky: u32, ground: u32);
        pub fn d3_fog(rgb: u32, near: f32, far: f32);
        pub fn d3_clear();
        pub fn d3_tris(ptr: *const u8, bpp: i32, w: i32, h: i32, corners: *const crate::d3::Corner, n: i32, tint: u32, flags: i32);
        pub fn d3_image(ptr: *const u8, bpp: i32, w: i32, h: i32, version: u32);
        pub fn d3_mesh(corners: *const crate::d3::Corner, n: i32, version: u32, places: *const crate::d3::Place, count: i32, flags: i32);
        pub fn d3_shapes(shape: *const u32, stamps: *const crate::d3::Stamp, n: i32, flags: i32);

        pub fn btn(i: i32) -> i32;
        pub fn btnp(i: i32) -> i32;
        pub fn buttons() -> i32;
        pub fn key(k: i32) -> i32;
        pub fn keyp(k: i32) -> i32;
        pub fn mouse_x() -> i32;
        pub fn mouse_y() -> i32;
        pub fn mouse_buttons() -> i32;
        pub fn mouse_wheel() -> i32;
        pub fn mouse_pressed() -> i32;
        pub fn mouse_released() -> i32;
        pub fn mouse_inside() -> i32;
        pub fn cursor(show: i32);
        pub fn mouse_grab(on: i32);
        pub fn mouse_grabbed() -> i32;
        pub fn mouse_dx() -> f32;
        pub fn mouse_dy() -> f32;

        pub fn snd_wave(ch: i32, ptr: *const i8, len: i32) -> i32;
        pub fn snd_noise(ch: i32, short: i32);
        pub fn snd_freq(ch: i32, hz: f32);
        pub fn snd_vol(ch: i32, vol: f32);
        pub fn snd_pan(ch: i32, pan: f32);
        pub fn snd_env(ch: i32, attack: f32, decay: f32, sustain: f32, release: f32);
        pub fn snd_filter(ch: i32, mode: i32, cutoff: f32, resonance: f32);
        pub fn snd_on(ch: i32);
        pub fn snd_off(ch: i32);
        pub fn snd_master(vol: f32);

        pub fn snd_sample(slot: i32, ptr: *const u8, len: i32, format: i32) -> i32;
        pub fn snd_pcm(ch: i32, slot: i32, cycle: f32, flags: i32) -> i32;
        pub fn snd_loop(ch: i32, from: i32, to: i32);
        pub fn snd_offset(ch: i32, at: i32);
        pub fn snd_on_for(ch: i32, secs: f32);
        pub fn snd_shape(ch: i32, shape: f32);
        pub fn snd_dirt(ch: i32, drive: f32, crush: f32);
        pub fn snd_glide(ch: i32, secs: f32);
        pub fn snd_lfo(ch: i32, which: i32, shape: i32, hz: f32, start: f32);
        pub fn snd_env2(ch: i32, attack: f32, decay: f32, sustain: f32, release: f32);
        pub fn snd_seq(ch: i32, steps: *const i8, len: i32, hz: f32, flags: i32) -> i32;
        pub fn snd_knob(ch: i32, value: f32);
        pub fn snd_patch(ch: i32, src: i32, dst: i32, amount: f32) -> i32;
        pub fn snd_send(ch: i32, amount: f32);
        pub fn snd_echo(time: f32, feedback: f32, tone: f32, wobble: f32, smear: f32);
        pub fn snd_reset(ch: i32);
        pub fn snd_busy(ch: i32) -> i32;
        pub fn snd_meter(ch: i32) -> f32;
    }
}

// ------------------------------------------------------------------ constants

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    /// 8-bit palette indices; 256-entry editable palette.
    Indexed = 0,
    /// 32-bit `0xRRGGBBAA` with blending.
    Rgba = 1,
    /// As `Rgba`, with the 3D of [`d3`] drawn by the graphics card, where
    /// there is one. Pixels may then differ a little between machines.
    Gl = 2,
}

/// Common resolutions. Any size from 16x16 up to 1280x720 is accepted.
pub mod res {
    pub const TINY: (i32, i32) = (128, 128);
    pub const POCKET: (i32, i32) = (160, 144);
    pub const CLASSIC: (i32, i32) = (256, 224);
    pub const WIDE: (i32, i32) = (320, 180);
    pub const VGA_LO: (i32, i32) = (320, 240);
    pub const WIDE_HI: (i32, i32) = (480, 270);
    pub const HD_LO: (i32, i32) = (640, 360);
}

pub const LEFT: u32 = 0;
pub const RIGHT: u32 = 1;
pub const UP: u32 = 2;
pub const DOWN: u32 = 3;
pub const BTN_A: u32 = 4;
pub const BTN_B: u32 = 5;
pub const BTN_X: u32 = 6;
pub const BTN_Y: u32 = 7;
pub const START: u32 = 8;
pub const SELECT: u32 = 9;

/// Keyboard codes for [`key`]/[`keyp`]. Letters and digits use uppercase ASCII (`b'A'`).
pub mod keys {
    pub const BACKSPACE: u32 = 8;
    pub const TAB: u32 = 9;
    pub const ENTER: u32 = 13;
    pub const ESCAPE: u32 = 27;
    pub const SPACE: u32 = 32;
    pub const LEFT: u32 = 128;
    pub const RIGHT: u32 = 129;
    pub const UP: u32 = 130;
    pub const DOWN: u32 = 131;
    pub const SHIFT: u32 = 132;
    pub const CTRL: u32 = 133;
    pub const ALT: u32 = 134;
    pub const DELETE: u32 = 135;
    pub const HOME: u32 = 136;
    pub const END: u32 = 137;
    pub const PAGE_UP: u32 = 138;
    pub const PAGE_DOWN: u32 = 139;
    /// F1-F4 (140-143). F5-F12 belong to the host.
    pub const F1: u32 = 140;
    pub const F2: u32 = 141;
    pub const F3: u32 = 142;
    pub const F4: u32 = 143;
}

pub const MOUSE_LEFT: u32 = 1;
pub const MOUSE_RIGHT: u32 = 2;
pub const MOUSE_MIDDLE: u32 = 4;

/// Blit/sprite flags.
pub const FLIP_X: u32 = 1;
pub const FLIP_Y: u32 = 2;
pub const ROT_90: u32 = 4;
/// Textured shapes only: bilinear filtering instead of nearest-neighbour.
pub const TEX_LINEAR: u32 = 8;
/// Textured shapes only: tile the texture instead of stretching its edge.
pub const TEX_REPEAT: u32 = 16;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blend {
    Replace = 0,
    Alpha = 1,
    Add = 2,
    Multiply = 3,
}

pub const FONT_8X8: i32 = 0;
pub const FONT_MICRO: i32 = 1;
/// 5x7 letters, upper and lower case, 6 apart.
pub const FONT_SMALL: i32 = 2;

/// Base palette indices (0-15). 16-231 are a 6x6x6 colour cube, 232-255 a grey ramp.
pub mod col {
    pub const BLACK: u32 = 0;
    pub const NAVY: u32 = 1;
    pub const PURPLE: u32 = 2;
    pub const WINE: u32 = 3;
    pub const RED: u32 = 4;
    pub const ORANGE: u32 = 5;
    pub const YELLOW: u32 = 6;
    pub const WHITE: u32 = 7;
    pub const LIME: u32 = 8;
    pub const GREEN: u32 = 9;
    pub const TEAL: u32 = 10;
    pub const BLUE: u32 = 11;
    pub const SKY: u32 = 12;
    pub const GREY: u32 = 13;
    pub const SLATE: u32 = 14;
    pub const PINK: u32 = 15;

    /// Palette index of the colour-cube entry (r, g, b each 0..=5).
    pub const fn cube(r: u32, g: u32, b: u32) -> u32 {
        16 + r * 36 + g * 6 + b
    }
    /// Palette index of grey level 0..=23.
    pub const fn grey(level: u32) -> u32 {
        232 + level
    }
}

#[inline]
pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> u32 {
    (r as u32) << 24 | (g as u32) << 16 | (b as u32) << 8 | a as u32
}

#[inline]
pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    rgba(r, g, b, 255)
}

/// Convert `0xRRGGBB` to an opaque RGBA colour.
#[inline]
pub const fn hex(rgb: u32) -> u32 {
    (rgb << 8) | 0xFF
}

/// Replace the alpha of an RGBA colour.
#[inline]
pub const fn with_alpha(c: u32, a: u8) -> u32 {
    (c & 0xFFFF_FF00) | a as u32
}

// -------------------------------------------------------------- safe wrappers

/// Switch resolution and colour mode. Returns false if the size is out of range.
pub fn set_mode(w: i32, h: i32, mode: Mode) -> bool {
    unsafe { sys::set_mode(w, h, mode as i32) == 0 }
}
pub fn width() -> i32 { unsafe { sys::width() } }
pub fn height() -> i32 { unsafe { sys::height() } }
pub fn color_mode() -> Mode {
    match unsafe { sys::color_mode() } {
        0 => Mode::Indexed,
        2 => Mode::Gl,
        _ => Mode::Rgba,
    }
}
/// Target frame rate (1-240, default 60).
pub fn set_fps(fps: i32) { unsafe { sys::set_fps(fps) } }
/// Seconds of game time since boot (advances 1/fps per frame).
pub fn time() -> f64 { unsafe { sys::time() } }
pub fn frame() -> u32 { unsafe { sys::frame() as u32 } }
pub fn random() -> u32 { unsafe { sys::random() as u32 } }
/// Random integer in `lo..hi` (returns `lo` if the range is empty).
pub fn rnd_range(lo: i32, hi: i32) -> i32 {
    if hi <= lo { lo } else { lo + (random() % (hi - lo) as u32) as i32 }
}
/// Random float in `0.0..1.0`.
pub fn rnd() -> f32 { (random() >> 8) as f32 / (1u32 << 24) as f32 }
pub fn quit() { unsafe { sys::quit() } }
/// Write a line to the host console (and the error screen's log).
pub fn trace(s: &str) { unsafe { sys::trace(s.as_ptr(), s.len() as i32) } }
/// Persist up to 64 KiB next to the cart (`<cart>.sav`).
pub fn save(data: &[u8]) -> bool { unsafe { sys::save(data.as_ptr(), data.len() as i32) == 0 } }
/// Load saved data into `buf`; returns the number of bytes read, or `None` if there is no save.
pub fn load(buf: &mut [u8]) -> Option<usize> {
    let n = unsafe { sys::load(buf.as_mut_ptr(), buf.len() as i32) };
    (n >= 0).then_some(n as usize)
}

/// Playing together, each on their own computer, by a link (in the browser
/// only; on the desktop everyone plays alone).
///
/// Everyone runs the whole cart, and only what each of them presses is sent.
/// Frames go by for everyone in the same order, with the same packets in them,
/// and whoever joins gets a copy of the cart's memory as it is then. So
/// `update` has to do the same for everyone: what is shared may only depend on
/// what [`read`] returns, never on the local buttons, `time()` or `random()`.
/// What only one player sees, such as the camera, is free to differ.
pub mod net {
    use crate::sys;

    /// Whether others may join, and be here at all: say so in every `update`.
    /// While this is false, everyone who came waits and the cart plays alone.
    pub fn open(yes: bool) { unsafe { sys::net_open(yes as i32) } }
    /// The same, for a cart whose memory is too large to be copied to whoever
    /// joins. It says with [`place`] what they should get ready, and hands over
    /// the rest with [`hand`] when it is [`WANTED`].
    pub fn open_light(yes: bool) { unsafe { sys::net_open(if yes { 2 } else { 0 }) } }
    /// In [`seats`]: somebody waits to go on from here. In this very frame
    /// everyone's game has to come to be just what the bytes given to [`hand`]
    /// make of it. If that can't be now, do nothing, and it is asked for again.
    pub const WANTED: u32 = 1 << 9;
    /// Whoever comes from now on should get this ready first. Seat 0 only, and
    /// again whenever it changes.
    pub fn place(data: &[u8]) { unsafe { sys::net_hand(0, data.as_ptr(), data.len() as i32) } }
    /// All that someone who has the place ready needs to go on from here. Only
    /// seat 0's counts.
    pub fn hand(data: &[u8]) { unsafe { sys::net_hand(1, data.as_ptr(), data.len() as i32) } }
    /// What came from [`place`] or [`hand`] on another computer, if anything: look
    /// in every `update`, while [`seats`] is 0. Say [`ready`] once it is done. If it
    /// is longer than `buf`, only its length is returned, and it is there again.
    pub fn take(buf: &mut [u8]) -> usize { unsafe { sys::net_take(buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize }
    /// What was taken last is done. After a [`hand`], the next `update` is the
    /// first that everyone shares.
    pub fn ready() { unsafe { sys::net_ready() } }
    /// Who is here, one bit for each seat, or 0 while playing alone. Seat 0 is
    /// whoever's game it is.
    pub fn seats() -> u32 { unsafe { sys::net_seats() as u32 } }
    /// This player's seat. It can change from one frame to the next, when the
    /// memory is somebody else's.
    pub fn me() -> usize { unsafe { sys::net_me() as usize } }
    /// Tells whoever comes back from somebody new. Never 0.
    pub fn token(seat: usize) -> u32 { unsafe { sys::net_token(seat as i32) as u32 } }
    /// Sends up to 64 bytes to everyone, this player too. They come out of
    /// [`read`] some frames later.
    pub fn send(data: &[u8]) -> bool { unsafe { sys::net_send(data.as_ptr(), data.len() as i32) == 0 } }
    /// Everything that came from a seat for this frame, one packet after the
    /// other. Often nothing, and sometimes several. Don't trust it: it is from
    /// somebody else's computer.
    pub fn read(seat: usize, buf: &mut [u8]) -> usize {
        unsafe { sys::net_read(seat as i32, buf.as_mut_ptr(), buf.len() as i32) }.max(0) as usize
    }
    /// How many of the packets this player sent haven't come out of [`read`]
    /// yet. For showing at once what they will do, before everyone agrees.
    pub fn pending() -> usize { unsafe { sys::net_pending() }.max(0) as usize }
    /// How much of this computer's time is left over, in percent, on average.
    /// Only for what is shown here.
    pub fn spare() -> i32 { unsafe { sys::net_spare() } }
    /// A number made of the state that is shared, every now and then: whoever
    /// has another one than seat 0 gets a new copy.
    pub fn check(hash: u32) { unsafe { sys::net_check(hash as i32) } }
}

pub fn cls(c: u32) { unsafe { sys::cls(c) } }
pub fn clip(x: i32, y: i32, w: i32, h: i32) { unsafe { sys::clip(x, y, w, h) } }
pub fn noclip() { unsafe { sys::noclip() } }
pub fn camera(x: i32, y: i32) { unsafe { sys::camera(x, y) } }
/// 4x4 fill pattern for primitives (bit 15 = top-left). Set bits are skipped; 0 = solid.
pub fn pattern(bits: u16) { unsafe { sys::pattern(bits as u32) } }
/// Like [`pattern`] but set bits are drawn with `alt` instead of skipped.
pub fn pattern_alt(bits: u16, alt: u32) { unsafe { sys::pattern_alt(bits as u32, alt) } }
/// RGBA blend mode (ignored in indexed mode). Default [`Blend::Alpha`].
pub fn blend(mode: Blend) { unsafe { sys::blend(mode as i32) } }
/// Remap palette index `from` to `to` for subsequent drawing.
pub fn pal(from: u32, to: u32) { unsafe { sys::pal(from, to) } }
/// Mark a palette index transparent for images and sprites (index 0 is by default).
pub fn palt(c: u32, transparent: bool) { unsafe { sys::palt(c, transparent as i32) } }
/// Reset `pal` remaps and `palt` transparency.
pub fn pal_reset() { unsafe { sys::pal_reset() } }
/// Set the display colour (`0xRRGGBB`) of a palette entry.
pub fn palette_set(i: u32, rgb: u32) { unsafe { sys::palette_set(i, rgb) } }
pub fn palette_get(i: u32) -> u32 { unsafe { sys::palette_get(i) } }
pub fn palette_reset() { unsafe { sys::palette_reset() } }
/// Load consecutive palette entries starting at 0.
pub fn palette_load(colors: &[u32]) { unsafe { sys::palette_load(colors.as_ptr(), colors.len() as i32) } }
/// Select the font ([`FONT_8X8`], [`FONT_MICRO`] or [`FONT_SMALL`]) and integer scale.
pub fn font(id: i32, scale: i32) { unsafe { sys::font(id, scale) } }

pub fn pset(x: i32, y: i32, c: u32) { unsafe { sys::pset(x, y, c) } }

/// A pixel for [`points`].
#[repr(C)]
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
pub struct Point {
    pub x: i32,
    pub y: i32,
    pub c: u32,
}

/// Plots many pixels at once, as [`pset`] would one by one: much quicker for
/// particles than a call for each.
pub fn points(p: &[Point]) { unsafe { sys::points(p.as_ptr(), p.len() as i32) } }
/// Read a screen pixel (screen coordinates; camera is ignored).
pub fn pget(x: i32, y: i32) -> u32 { unsafe { sys::pget(x, y) } }
pub fn line(x0: i32, y0: i32, x1: i32, y1: i32, c: u32) { unsafe { sys::line(x0, y0, x1, y1, c) } }
pub fn rect(x: i32, y: i32, w: i32, h: i32, c: u32) { unsafe { sys::rect(x, y, w, h, c) } }
pub fn rectfill(x: i32, y: i32, w: i32, h: i32, c: u32) { unsafe { sys::rectfill(x, y, w, h, c) } }
pub fn rrect(x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) { unsafe { sys::rrect(x, y, w, h, r, c) } }
pub fn rrectfill(x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) { unsafe { sys::rrectfill(x, y, w, h, r, c) } }
pub fn circ(x: i32, y: i32, r: i32, c: u32) { unsafe { sys::circ(x, y, r, c) } }
pub fn circfill(x: i32, y: i32, r: i32, c: u32) { unsafe { sys::circfill(x, y, r, c) } }
pub fn ellipse(x: i32, y: i32, rx: i32, ry: i32, c: u32) { unsafe { sys::ellipse(x, y, rx, ry, c) } }
pub fn ellipsefill(x: i32, y: i32, rx: i32, ry: i32, c: u32) { unsafe { sys::ellipsefill(x, y, rx, ry, c) } }
pub fn tri(x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: u32) { unsafe { sys::tri(x0, y0, x1, y1, x2, y2, c) } }
pub fn trifill(x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: u32) { unsafe { sys::trifill(x0, y0, x1, y1, x2, y2, c) } }
/// Closed outline through `[x, y]` points.
pub fn poly(pts: &[[i32; 2]], c: u32) { unsafe { sys::poly(pts.as_ptr() as *const i32, pts.len() as i32, c) } }
/// Even-odd filled polygon through `[x, y]` points.
pub fn polyfill(pts: &[[i32; 2]], c: u32) { unsafe { sys::polyfill(pts.as_ptr() as *const i32, pts.len() as i32, c) } }
/// Two-colour gradient; interpolated in RGBA mode, ordered-dithered in indexed mode.
pub fn gradient(x: i32, y: i32, w: i32, h: i32, c0: u32, c1: u32, vertical: bool) {
    unsafe { sys::gradient(x, y, w, h, c0, c1, vertical as i32) }
}

/// Draw text (supports `\n`); returns the x position after the last glyph.
pub fn text(s: &str, x: i32, y: i32, c: u32) -> i32 { unsafe { sys::text(s.as_ptr(), s.len() as i32, x, y, c) } }
pub fn text_width(s: &str) -> i32 { unsafe { sys::text_width(s.as_ptr(), s.len() as i32) } }
/// Draw text centred horizontally on `cx`.
pub fn text_centered(s: &str, cx: i32, y: i32, c: u32) -> i32 { text(s, cx - text_width(s) / 2, y, c) }

/// An image in cart memory. `bpp` is 1, 2, 4 or 8 (palette indices, packed
/// MSB-first) or 32 (bytes R,G,B,A).
#[derive(Clone, Copy)]
pub struct Image<'a> {
    pub data: &'a [u8],
    pub bpp: i32,
    pub w: i32,
    pub h: i32,
}

impl<'a> Image<'a> {
    pub const fn new(data: &'a [u8], bpp: i32, w: i32, h: i32) -> Self { Image { data, bpp, w, h } }
    pub fn draw(&self, x: i32, y: i32, flags: u32) {
        unsafe { sys::blit(self.data.as_ptr(), self.bpp, self.w, self.h, x, y, flags as i32) }
    }
    /// Draw sub-rect `(sx,sy,sw,sh)` scaled into `(dx,dy,dw,dh)`.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_ex(&self, sx: i32, sy: i32, sw: i32, sh: i32, dx: i32, dy: i32, dw: i32, dh: i32, flags: u32) {
        unsafe {
            sys::blit_ex(self.data.as_ptr(), self.bpp, self.w, sx, sy, sw, sh, dx, dy, dw, dh, flags as i32)
        }
    }
    /// Make this image the sprite sheet, cut into `cw`x`ch` cells.
    /// The data must stay alive (use a `static`).
    pub fn use_as_sheet(&self, cw: i32, ch: i32) {
        unsafe { sys::sheet(self.data.as_ptr(), self.bpp, self.w, self.h, cw, ch) }
    }
}

/// An affine transform for textured shapes. Build one with the constructors
/// and chain the methods; each step applies after the ones before it.
///
/// ```ignore
/// // Spin a 16x16 image about its middle, twice its size, at (x, y):
/// let m = Xform::translate(-8.0, -8.0).scale(2.0, 2.0).rotate(angle).then_translate(x, y);
/// image.draw_xf(&m, WHITE_TINT, 0);
/// ```
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Xform {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

/// The tint that leaves a texture's colours alone.
pub const WHITE_TINT: u32 = 0xFFFF_FFFF;

impl Xform {
    pub const IDENTITY: Xform = Xform { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    pub const fn translate(x: f32, y: f32) -> Xform {
        Xform { tx: x, ty: y, ..Xform::IDENTITY }
    }
    pub fn then_translate(mut self, x: f32, y: f32) -> Xform {
        self.tx += x;
        self.ty += y;
        self
    }
    pub fn scale(self, x: f32, y: f32) -> Xform {
        self.then(&Xform { a: x, d: y, ..Xform::IDENTITY })
    }
    /// Turn by `angle` radians (clockwise on screen, since y points down).
    pub fn rotate(self, angle: f32) -> Xform {
        self.rotate_by(math::cos(angle), math::sin(angle))
    }
    /// Turn by an angle whose cosine and sine you already have.
    pub fn rotate_by(self, cos: f32, sin: f32) -> Xform {
        self.then(&Xform { a: cos, b: sin, c: -sin, d: cos, tx: 0.0, ty: 0.0 })
    }
    /// Slide x by `kx` per unit of y, and y by `ky` per unit of x.
    pub fn skew(self, kx: f32, ky: f32) -> Xform {
        self.then(&Xform { b: ky, c: kx, ..Xform::IDENTITY })
    }
    /// This transform followed by `next`.
    pub fn then(&self, next: &Xform) -> Xform {
        let (a, b) = next.apply_vec(self.a, self.b);
        let (c, d) = next.apply_vec(self.c, self.d);
        let (tx, ty) = next.apply(self.tx, self.ty);
        Xform { a, b, c, d, tx, ty }
    }
    pub fn apply(&self, x: f32, y: f32) -> (f32, f32) {
        let (vx, vy) = self.apply_vec(x, y);
        (vx + self.tx, vy + self.ty)
    }
    /// Like [`Xform::apply`] for a direction: the translation is left out.
    pub fn apply_vec(&self, x: f32, y: f32) -> (f32, f32) {
        (self.a * x + self.c * y, self.b * x + self.d * y)
    }
    /// The transform that undoes this one. Not finite if it can't be undone.
    pub fn inverse(&self) -> Xform {
        let k = 1.0 / (self.a * self.d - self.b * self.c);
        let m = Xform { a: self.d * k, b: -self.b * k, c: -self.c * k, d: self.a * k, tx: 0.0, ty: 0.0 };
        let (x, y) = m.apply_vec(self.tx, self.ty);
        Xform { tx: -x, ty: -y, ..m }
    }
}

/// A corner of a textured triangle: where it is, and which texel lands there.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Vertex {
    pub x: f32,
    pub y: f32,
    pub u: f32,
    pub v: f32,
}

impl Image<'_> {
    /// Panics if `data` is too short, as the host would read past it.
    fn check(&self) {
        let bits = self.w as usize * self.h as usize * self.bpp as usize;
        assert!(self.data.len() * 8 >= bits, "image data is shorter than its size says");
    }
    /// Draw the whole image through `m`. Its top-left corner is the local
    /// origin, one unit per texel. `tint` (`0xRRGGBBAA`) multiplies the
    /// texture; it has no effect on palette images on an indexed screen.
    pub fn draw_xf(&self, m: &Xform, tint: u32, flags: u32) {
        self.draw_part_xf(0, 0, self.w, self.h, m, tint, flags)
    }
    /// Draw the sub-rect `(sx,sy,sw,sh)` through `m`, its corner at the origin.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_part_xf(&self, sx: i32, sy: i32, sw: i32, sh: i32, m: &Xform, tint: u32, flags: u32) {
        self.check();
        unsafe { sys::blit_xf(self.data.as_ptr(), self.bpp, self.w, sx, sy, sw, sh, (m as *const Xform).cast(), tint, flags as i32) }
    }
    /// Cut the polygon `uv` (texel coordinates, even-odd fill) out of the
    /// image and draw it through `m`. With [`TEX_REPEAT`] the image tiles, so
    /// the polygon can be any size.
    pub fn draw_poly(&self, uv: &[[f32; 2]], m: &Xform, tint: u32, flags: u32) {
        self.check();
        unsafe {
            sys::tex_poly(
                self.data.as_ptr(), self.bpp, self.w, self.h,
                uv.as_ptr() as *const f32, uv.len() as i32, (m as *const Xform).cast(), tint, flags as i32,
            )
        }
    }
    /// Draw a mesh: every three vertices are a triangle.
    pub fn draw_tris(&self, verts: &[Vertex], tint: u32, flags: u32) {
        self.check();
        unsafe {
            sys::tex_tris(
                self.data.as_ptr(), self.bpp, self.w, self.h,
                verts.as_ptr() as *const f32, verts.len() as i32, tint, flags as i32,
            )
        }
    }
}

/// Works out a light map, `w` cells wide. `light` is the colour each cell gives
/// off (1.0 is full), `fade` how much of it a step into that cell leaves: near
/// 1 for air, lower for walls. What reaches each cell is added to `ambient`
/// (`0xRRGGBB`) and written to `out` as RGBA pixels. Stretch those over the
/// screen with [`Image::draw_xf`], [`TEX_LINEAR`] and [`Blend::Multiply`].
pub fn lightmap(light: &[[f32; 3]], fade: &[f32], out: &mut [u32], w: usize, ambient: u32) {
    let h = out.len() / w.max(1);
    assert!(light.len() >= w * h && fade.len() >= w * h);
    unsafe { sys::lightmap(light.as_ptr() as *const f32, fade.as_ptr(), out.as_mut_ptr(), w as i32, h as i32, ambient) }
}

/// Draw sheet cell `n`.
pub fn spr(n: i32, x: i32, y: i32, flags: u32) { unsafe { sys::spr(n, x, y, flags as i32) } }
/// Draw a `cw`x`ch`-cell block starting at cell `n`, integer scaled.
pub fn spr_ex(n: i32, x: i32, y: i32, cw: i32, ch: i32, scale: i32, flags: u32) {
    unsafe { sys::spr_ex(n, x, y, cw, ch, scale, flags as i32) }
}
/// Draw a region of a byte tilemap (`map_w` tiles wide) using the sprite sheet.
/// Tiles equal to `empty` (or pass `-1`) are skipped.
#[allow(clippy::too_many_arguments)]
pub fn map(tiles: &[u8], map_w: i32, mx: i32, my: i32, mw: i32, mh: i32, dx: i32, dy: i32, empty: i32) {
    unsafe { sys::map(tiles.as_ptr(), map_w, mx, my, mw, mh, dx, dy, empty) }
}
/// Bytes needed for a full-screen buffer in the current mode.
pub fn fb_size() -> usize {
    let n = (width() * height()) as usize;
    if color_mode() == Mode::Indexed { n } else { n * 4 }
}
/// Copy a full-screen buffer (indices, or R,G,B,A bytes) to the screen.
pub fn fb_write(buf: &[u8]) {
    assert!(buf.len() >= fb_size(), "fb_write: buffer too small");
    unsafe { sys::fb_write(buf.as_ptr()) }
}
/// Copy the screen into `buf`.
pub fn fb_read(buf: &mut [u8]) {
    assert!(buf.len() >= fb_size(), "fb_read: buffer too small");
    unsafe { sys::fb_read(buf.as_mut_ptr()) }
}

pub fn btn(i: u32) -> bool { unsafe { sys::btn(i as i32) != 0 } }
pub fn btnp(i: u32) -> bool { unsafe { sys::btnp(i as i32) != 0 } }
pub fn buttons() -> u32 { unsafe { sys::buttons() as u32 } }
pub fn key(k: u32) -> bool { unsafe { sys::key(k as i32) != 0 } }
pub fn keyp(k: u32) -> bool { unsafe { sys::keyp(k as i32) != 0 } }
pub fn mouse() -> (i32, i32) { unsafe { (sys::mouse_x(), sys::mouse_y()) } }
pub fn mouse_buttons() -> u32 { unsafe { sys::mouse_buttons() as u32 } }
pub fn mouse_wheel() -> i32 { unsafe { sys::mouse_wheel() } }
/// Mouse buttons that went down this frame (`MOUSE_*` bits).
pub fn mouse_pressed() -> u32 { unsafe { sys::mouse_pressed() as u32 } }
/// Mouse buttons that went up this frame.
pub fn mouse_released() -> u32 { unsafe { sys::mouse_released() as u32 } }
/// Whether the pointer is over the screen.
pub fn mouse_inside() -> bool { unsafe { sys::mouse_inside() != 0 } }
/// Show or hide the host pointer while it is over the screen.
pub fn cursor(show: bool) { unsafe { sys::cursor(show as i32) } }
/// Ask to hold the pointer in the window (for mouse-look). While grabbed the
/// host pointer is hidden and [`mouse_delta`] keeps reporting motion even at
/// the window's edge. The player can take the pointer back with Esc (the
/// cart sees the Esc press and [`mouse_grabbed`] turning false); a second
/// Esc returns to the cart browser as usual. Grabbing again after that is
/// up to the cart, typically on a click.
pub fn mouse_grab(on: bool) { unsafe { sys::mouse_grab(on as i32) } }
/// Whether the pointer is grabbed (see [`mouse_grab`]).
pub fn mouse_grabbed() -> bool { unsafe { sys::mouse_grabbed() != 0 } }
/// Pointer motion this frame, in host pixels (raw, unaccelerated device
/// motion while grabbed on the GL backend), so mouse-look sensitivity doesn't
/// change with the window size. Positive is right / down.
pub fn mouse_delta() -> (f32, f32) { unsafe { (sys::mouse_dx(), sys::mouse_dy()) } }

// -------------------------------------------------------------------- helpers

/// Fixed-capacity string for formatting without an allocator.
pub struct StrBuf<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> StrBuf<N> {
    pub const fn new() -> Self { StrBuf { buf: [0; N], len: 0 } }
    pub fn as_str(&self) -> &str { unsafe { core::str::from_utf8_unchecked(&self.buf[..self.len]) } }
}

impl<const N: usize> Default for StrBuf<N> {
    fn default() -> Self { Self::new() }
}

impl<const N: usize> core::fmt::Write for StrBuf<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        // Truncate on a char boundary when full.
        let mut n = s.len().min(N - self.len);
        while !s.is_char_boundary(n) {
            n -= 1;
        }
        self.buf[self.len..self.len + n].copy_from_slice(&s.as_bytes()[..n]);
        self.len += n;
        Ok(())
    }
}

/// `text!(x, y, color, "score {}", n)` — formatted text without allocation.
#[macro_export]
macro_rules! text {
    ($x:expr, $y:expr, $c:expr, $($fmt:tt)*) => {{
        let mut s = $crate::StrBuf::<256>::new();
        let _ = core::fmt::Write::write_fmt(&mut s, format_args!($($fmt)*));
        $crate::text(s.as_str(), $x, $y, $c)
    }};
}

/// `log!("x = {}", x)` — formatted [`trace`].
#[macro_export]
macro_rules! log {
    ($($fmt:tt)*) => {{
        let mut s = $crate::StrBuf::<256>::new();
        let _ = core::fmt::Write::write_fmt(&mut s, format_args!($($fmt)*));
        $crate::trace(s.as_str())
    }};
}

/// Turn pixel art into palette indices at compile time.
/// `.` or space-separated `0` = 0, hex digits `0-9a-f` = index; whitespace is ignored.
///
/// ```ignore
/// static SHIP: [u8; 16] = art("
///     .77.
///     7cc7
///     7777
///     5..5");
/// ```
pub const fn art<const N: usize>(s: &str) -> [u8; N] {
    let b = s.as_bytes();
    let mut out = [0u8; N];
    let (mut i, mut n) = (0, 0);
    while i < b.len() {
        let v = match b[i] {
            b'.' => Some(0),
            c @ b'0'..=b'9' => Some(c - b'0'),
            c @ b'a'..=b'f' => Some(c - b'a' + 10),
            c @ b'A'..=b'F' => Some(c - b'A' + 10),
            _ => None,
        };
        if let Some(v) = v {
            assert!(n < N, "art: more pixels than the array holds");
            out[n] = v;
            n += 1;
        }
        i += 1;
    }
    assert!(n == N, "art: fewer pixels than the array holds");
    out
}

/// A map of tiles, one byte each, as the workshop saves them.
#[derive(Clone, Copy)]
pub struct TileMap<'a> {
    pub tiles: &'a [u8],
    pub w: i32,
    pub h: i32,
}

impl TileMap<'_> {
    /// The tile at a column and row, or 0 outside of the map.
    pub fn at(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.tiles[(y * self.w + x) as usize] }
    }
    /// Draws all of it with the sprite sheet, its corner at (x, y). What is off
    /// the screen costs nothing. Tile 0 is left out.
    pub fn draw(&self, x: i32, y: i32) {
        map(self.tiles, self.w, 0, 0, self.w, self.h, x, y, 0)
    }
}

/// A sprite sheet made in the workshop, or any `.bmp` with 256 colours or
/// fewer, as an [`Image`]. The path is relative to the source file.
///
/// ```ignore
/// static SPRITES: Image = include_sheet!("../assets/sprites.bmp");
/// // in init:
/// SPRITES.use_as_sheet(8, 8);
/// ```
#[macro_export]
macro_rules! include_sheet {
    ($path:expr) => {{
        const FILE: &[u8] = include_bytes!($path);
        const BMP: $crate::assets::Bmp = match $crate::assets::Bmp::open(FILE) {
            Ok(b) => b,
            Err(e) => panic!("{}", e),
        };
        #[allow(long_running_const_eval)]
        static PIXELS: [u8; (BMP.w * BMP.h) as usize] = {
            let mut out = [0; (BMP.w * BMP.h) as usize];
            let mut i = 0;
            while i < BMP.w * BMP.h {
                out[i as usize] = BMP.get(FILE, i % BMP.w, i / BMP.w);
                i += 1;
            }
            out
        };
        $crate::Image::new(&PIXELS, 8, BMP.w, BMP.h)
    }};
}

/// The colours of a `.bmp`, for [`palette_load`], if they aren't Amigo's own.
#[macro_export]
macro_rules! include_palette {
    ($path:expr) => {{
        const FILE: &[u8] = include_bytes!($path);
        const COLOURS: [u32; 256] = match $crate::assets::Bmp::open(FILE) {
            Ok(b) => {
                let mut out = [0; 256];
                let mut i = 0;
                while i < 256 {
                    out[i] = b.colour(FILE, i);
                    i += 1;
                }
                out
            }
            Err(e) => panic!("{}", e),
        };
        COLOURS
    }};
}

/// A map made in the workshop, or any `.csv` of tile numbers, as a [`TileMap`].
///
/// ```ignore
/// static MAP: TileMap = include_map!("../assets/map.csv");
/// // in draw:
/// MAP.draw(0, 0);
/// ```
#[macro_export]
macro_rules! include_map {
    ($path:expr) => {{
        const FILE: &[u8] = include_bytes!($path);
        #[allow(long_running_const_eval)]
        const SIZE: (i32, i32) = match $crate::assets::csv_size(FILE) {
            Ok(s) => s,
            Err(e) => panic!("{}", e),
        };
        #[allow(long_running_const_eval)]
        static TILES: [u8; (SIZE.0 * SIZE.1) as usize] = $crate::assets::csv_tiles(FILE);
        $crate::TileMap { tiles: &TILES, w: SIZE.0, h: SIZE.1 }
    }};
}

/// Sounds and songs made in the workshop, as [`tunes::Tunes`].
///
/// ```ignore
/// static TUNES: Tunes = include_tunes!("../assets/sounds.txt");
/// TUNES.play("jump");
/// ```
#[macro_export]
macro_rules! include_tunes {
    ($path:expr) => {{
        #[allow(long_running_const_eval)]
        const TUNES: $crate::tunes::Tunes = match $crate::tunes::Tunes::parse(include_bytes!($path)) {
            Ok(t) => t,
            Err(_) => panic!("a line of this sound file can't be read"),
        };
        TUNES
    }};
}

pub use tunes::Tunes;

/// The console's own chip.
struct Chip;

impl tunes::Synth for Chip {
    fn reset(&mut self, ch: i32) { snd::reset(ch) }
    fn wave(&mut self, ch: i32, table: &[i8]) { snd::wave(ch, table); }
    fn noise(&mut self, ch: i32, short: bool) { snd::noise(ch, short) }
    fn freq(&mut self, ch: i32, hz: f32) { snd::freq(ch, hz) }
    fn vol(&mut self, ch: i32, vol: f32) { snd::vol(ch, vol) }
    fn env(&mut self, ch: i32, attack: f32, decay: f32, sustain: f32, release: f32) { snd::env(ch, attack, decay, sustain, release) }
    fn bend(&mut self, ch: i32, octaves: f32, secs: f32) {
        snd::env2(ch, 0.0, secs, 0.0, 0.0);
        snd::patch(ch, snd::ENV2, snd::TO_PITCH, octaves);
    }
    fn hop(&mut self, ch: i32, semitones: i8, hz: f32) {
        snd::seq(ch, &[0, semitones], hz, 0);
        snd::patch(ch, snd::SEQ, snd::TO_PITCH, 1.0);
    }
    fn vibrato(&mut self, ch: i32, octaves: f32, hz: f32) {
        snd::lfo(ch, 0, snd::SINE, hz, 0.0);
        snd::patch(ch, snd::LFO_A, snd::TO_PITCH, octaves);
    }
    fn lowpass(&mut self, ch: i32, hz: f32) { snd::filter(ch, snd::LOWPASS, hz, 0.1) }
    fn drive(&mut self, ch: i32, amount: f32) { snd::dirt(ch, amount, 0.0) }
    fn send(&mut self, ch: i32, amount: f32) { snd::send(ch, amount) }
    fn on_for(&mut self, ch: i32, secs: f32) { snd::on_for(ch, secs) }
}

impl Tunes {
    /// Plays a sound by its name, on a channel from 4 to 7 that is free, or on
    /// channel 4 if none is. Says which, or `None` if there is no such sound.
    pub fn play(&self, name: &str) -> Option<i32> {
        let n = self.find(name)?;
        let ch = snd::spare(4..8).unwrap_or(4);
        self.play_on(ch, n, None);
        Some(ch)
    }
    /// Plays sound number `n` on a channel, on its own note or another.
    pub fn play_on(&self, ch: i32, n: usize, note: Option<i32>) {
        tunes::strike(&mut Chip, ch, &self.sounds[n], note)
    }
}

/// Plays the song of a sound file, over and over, on channels 0 to 3.
///
/// ```ignore
/// self.music.play();          // once
/// self.music.update(&TUNES);  // in every update
/// ```
#[derive(Clone, Copy, Default)]
pub struct Music {
    pub player: tunes::Player,
}

impl Music {
    pub const fn new() -> Music {
        Music { player: tunes::Player::STOPPED }
    }
    /// Starts the song from the beginning.
    pub fn play(&mut self) { self.player.start(0, false) }
    /// Starts it from the `n`th pattern in the song's order.
    pub fn play_from(&mut self, n: usize) { self.player.start(n, false) }
    pub fn stop(&mut self) { self.player.playing = false }
    pub fn playing(&self) -> bool { self.player.playing }
    /// Goes on by one frame, at 60 frames a second.
    pub fn update(&mut self, tunes: &Tunes) { self.player.tick(tunes, &mut Chip, 1.0 / 60.0) }
}

/// Integer sine/cosine-free helpers are left to the cart; these are tiny f32 ones
/// usable in `no_std` without libm.
pub mod math {
    /// Fast sine approximation (max error ~0.001), `x` in radians.
    pub fn sin(x: f32) -> f32 {
        const TAU: f32 = core::f32::consts::TAU;
        const PI: f32 = core::f32::consts::PI;
        let mut x = x % TAU;
        if x < -PI {
            x += TAU;
        } else if x > PI {
            x -= TAU;
        }
        let y = 4.0 / PI * x - 4.0 / (PI * PI) * x * if x < 0.0 { -x } else { x };
        0.225 * (y * if y < 0.0 { -y } else { y } - y) + y
    }
    pub fn cos(x: f32) -> f32 {
        sin(x + core::f32::consts::FRAC_PI_2)
    }
}

/// The sound chip: eight channels, 0 to 7, each playing a wavetable, noise or
/// a sample through an ADSR envelope and a resonant filter.
///
/// ```ignore
/// snd::wave(0, &snd::waves::PULSE25);
/// snd::env(0, 0.005, 0.1, 0.4, 0.2);
/// snd::note(0, 60.0); // middle C
/// ```
///
/// That is all a cart needs. Past it, every channel is a small modular synth:
/// two LFOs, a second envelope, a sequencer and a knob, with [`patch`] cords
/// from them, or from other channels, to nearly anything. And there is one
/// tape echo to [`send`] channels to.
///
/// ```ignore
/// // Wind: noise, with a filter that wanders.
/// snd::noise(5, false);
/// snd::freq(5, 24000.0);
/// snd::filter(5, snd::BANDPASS, 500.0, 0.4);
/// snd::lfo(5, 0, snd::DRIFT, 0.3, -1.0);
/// snd::patch(5, snd::LFO_A, snd::TO_CUTOFF, 1.0);
/// snd::env(5, 2.0, 0.0, 1.0, 2.0);
/// snd::on(5);
/// ```
///
/// Four channels at full volume are about as much as the mix takes before it
/// squashes: with more, turn them down.
pub mod snd {
    use super::sys;

    pub const FILTER_OFF: i32 = 0;
    pub const LOWPASS: i32 = 1;
    pub const HIGHPASS: i32 = 2;
    pub const BANDPASS: i32 = 3;
    pub const NOTCH: i32 = 4;

    /// How many channels there are: 0 to 7.
    pub const CHANNELS: i32 = 8;

    pub use crate::tunes::waves;

    /// Play `samples` (1 to 64 signed 8-bit values, one cycle) on a channel.
    pub fn wave(ch: i32, samples: &[i8]) -> bool {
        unsafe { sys::snd_wave(ch, samples.as_ptr(), samples.len() as i32) == 0 }
    }
    /// Switch a channel to noise. `short` gives metallic, pitched noise.
    /// For noise, the frequency is the noise clock rate.
    pub fn noise(ch: i32, short: bool) {
        unsafe { sys::snd_noise(ch, short as i32) }
    }
    pub fn freq(ch: i32, hz: f32) {
        unsafe { sys::snd_freq(ch, hz) }
    }
    /// 0 to 1.
    pub fn vol(ch: i32, vol: f32) {
        unsafe { sys::snd_vol(ch, vol) }
    }
    /// -1 (left) to 1 (right).
    pub fn pan(ch: i32, pan: f32) {
        unsafe { sys::snd_pan(ch, pan) }
    }
    /// Attack, decay and release in seconds; sustain level 0 to 1.
    pub fn env(ch: i32, attack: f32, decay: f32, sustain: f32, release: f32) {
        unsafe { sys::snd_env(ch, attack, decay, sustain, release) }
    }
    /// `mode` is one of the filter constants; resonance 0 to 1.
    pub fn filter(ch: i32, mode: i32, cutoff_hz: f32, resonance: f32) {
        unsafe { sys::snd_filter(ch, mode, cutoff_hz, resonance) }
    }
    /// Start the envelope (note on).
    pub fn on(ch: i32) {
        unsafe { sys::snd_on(ch) }
    }
    /// Release the envelope (note off).
    pub fn off(ch: i32) {
        unsafe { sys::snd_off(ch) }
    }
    pub fn master(vol: f32) {
        unsafe { sys::snd_master(vol) }
    }
    /// Set the pitch from a MIDI note number (69 = A4 = 440 Hz) and start it.
    pub fn note(ch: i32, midi: f32) {
        freq(ch, note_hz(midi));
        on(ch);
    }

    /// Note on for `secs`, then let go: a sound effect in one call.
    pub fn on_for(ch: i32, secs: f32) {
        unsafe { sys::snd_on_for(ch, secs) }
    }
    /// Play a MIDI note for `secs`.
    pub fn note_for(ch: i32, midi: f32, secs: f32) {
        freq(ch, note_hz(midi));
        on_for(ch, secs);
    }
    /// Whether a channel is still sounding, its release included.
    pub fn busy(ch: i32) -> bool {
        unsafe { sys::snd_busy(ch) != 0 }
    }
    /// The loudest a channel got in the last frame, 0 to about 1: for things
    /// on screen that move with a sound.
    pub fn meter(ch: i32) -> f32 {
        unsafe { sys::snd_meter(ch) }
    }
    /// The first channel in `among` that has gone quiet: `spare(4..8)`.
    pub fn spare(among: core::ops::Range<i32>) -> Option<i32> {
        among.into_iter().find(|&ch| !busy(ch))
    }
    /// Put a channel back as it is at boot, cords and all, silent and without
    /// a click. -1 does every channel and the echo. Samples stay loaded.
    pub fn reset(ch: i32) {
        unsafe { sys::snd_reset(ch) }
    }

    // ------------------------------------------------------------- samples

    /// Interpolate between samples; without it they are held, and crunch.
    pub const SMOOTH: i32 = 1;
    /// Loop, over the whole sample unless [`loop_between`] says otherwise.
    pub const LOOP: i32 = 2;
    /// Loop there and back.
    pub const PINGPONG: i32 = 4;
    /// Play as if the sample had been stored backwards.
    pub const REVERSE: i32 = 8;

    /// Load a signed 8-bit mono sample into a slot (0 to 63), over whatever
    /// was there. The console keeps a copy. All slots share 512 KiB; `false`
    /// if there isn't room.
    pub fn sample(slot: i32, pcm: &[i8]) -> bool {
        unsafe { sys::snd_sample(slot, pcm.as_ptr().cast(), pcm.len() as i32, 0) == 0 }
    }
    /// Load a sample of 4 bits each (IMA ADPCM, two to a byte, low half
    /// first, no header): half the size, and close to 8-bit quality.
    /// [`pack4`] makes them.
    pub fn sample4(slot: i32, packed: &[u8]) -> bool {
        unsafe { sys::snd_sample(slot, packed.as_ptr(), packed.len() as i32, 1) == 0 }
    }
    /// Give a slot's memory back.
    pub fn free(slot: i32) {
        unsafe { sys::snd_sample(slot, core::ptr::null(), 0, 0) };
    }
    /// Play a sample on a channel. [`freq`] is then its speed in samples per
    /// second. `flags` are [`SMOOTH`], [`LOOP`], [`PINGPONG`], [`REVERSE`].
    /// `false` if the slot is empty.
    pub fn pcm(ch: i32, slot: i32, flags: i32) -> bool {
        unsafe { sys::snd_pcm(ch, slot, 1.0, flags) == 0 }
    }
    /// Play a sample as an instrument, so [`note`] and [`freq`] mean pitch.
    /// It was recorded at `rate` samples per second, playing `midi`.
    pub fn instrument(ch: i32, slot: i32, rate: f32, midi: f32, flags: i32) -> bool {
        unsafe { sys::snd_pcm(ch, slot, rate / note_hz(midi), flags) == 0 }
    }
    /// Loop from one sample to just before another. Call it after [`pcm`].
    pub fn loop_between(ch: i32, from: i32, to: i32) {
        unsafe { sys::snd_loop(ch, from, to) }
    }
    /// Which sample the channel's notes start from. Call it after [`pcm`].
    pub fn offset(ch: i32, at: i32) {
        unsafe { sys::snd_offset(ch, at) }
    }
    /// Pack 8-bit samples for [`sample4`]. `N` is half the number of samples,
    /// rounded up. It is `const`, so a cart can do it while compiling.
    pub const fn pack4<const N: usize>(pcm: &[i8]) -> [u8; N] {
        let mut out = [0u8; N];
        let (mut at, mut index) = (0i32, 0i32);
        let mut i = 0;
        while i < pcm.len() && i / 2 < N {
            let step = STEPS[index as usize] as i32;
            let mut gap = ((pcm[i] as i32) << 8) - at;
            let mut code = 0;
            if gap < 0 {
                code = 8;
                gap = -gap;
            }
            // Say how far to move in halves of a step, as the console will.
            let mut moved = step >> 3;
            let mut bit = 2;
            while bit >= 0 {
                let part = step >> (2 - bit);
                if gap >= part {
                    gap -= part;
                    moved += part;
                    code |= 1 << bit;
                }
                bit -= 1;
            }
            at += if code & 8 != 0 { -moved } else { moved };
            at = if at > 32767 { 32767 } else if at < -32768 { -32768 } else { at };
            index += [-1, -1, -1, -1, 2, 4, 6, 8][(code & 7) as usize];
            index = if index < 0 { 0 } else if index > 88 { 88 } else { index };
            out[i / 2] |= (code as u8) << (4 * (i % 2));
            i += 1;
        }
        out
    }

    #[rustfmt::skip]
    const STEPS: [i16; 89] = [
        7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
        73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
        449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
        2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630,
        9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
    ];

    // ---------------------------------------------------------- modulation

    /// What a cord can carry from; see [`patch`].
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct Src(pub i32);

    /// The channel's two LFOs, -1 to 1.
    pub const LFO_A: Src = Src(0);
    pub const LFO_B: Src = Src(1);
    /// The channel's envelopes, 0 to 1.
    pub const ENV: Src = Src(2);
    pub const ENV2: Src = Src(3);
    /// The sequencer: a step of 12 semitones is 1.
    pub const SEQ: Src = Src(4);
    /// Whatever [`knob`] was set to.
    pub const KNOB: Src = Src(5);
    /// Octaves above middle C.
    pub const PITCH: Src = Src(6);
    /// A random number, -1 to 1, new for every note.
    pub const RAND: Src = Src(7);
    /// White noise.
    pub const NOISE: Src = Src(8);

    impl Src {
        /// This source times another. `LFO_A.times(ENV2)` is a vibrato that
        /// comes in with the second envelope.
        pub const fn times(self, other: Src) -> Src {
            Src(self.0 & 0xFF | (other.0 + 1) << 8)
        }
    }

    /// Channel `ch`'s sound, before its volume and pan, for FM and ring
    /// modulation. Turn its volume to 0 to hear only what it does to others.
    pub const fn channel(ch: i32) -> Src {
        Src(16 + ch)
    }
    /// Channel `ch`'s envelope: ducking is `env_of(3)` to [`TO_LEVEL`] by -1.
    pub const fn env_of(ch: i32) -> Src {
        Src(24 + ch)
    }

    /// Where a cord can go; see [`patch`].
    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct Dst(pub i32);

    /// In octaves: 1.0 / 12.0 is a semitone.
    pub const TO_PITCH: Dst = Dst(0);
    /// In cycles (for a sample, its whole length). From another channel this
    /// is FM as digital synths do it: 0.1 is warm, 1.0 is wild.
    pub const TO_PHASE: Dst = Dst(1);
    /// Added to [`shape`].
    pub const TO_SHAPE: Dst = Dst(2);
    /// Loudness is multiplied by 1 plus this: tremolo and ducking.
    pub const TO_LEVEL: Dst = Dst(3);
    /// Multiplies the sound by the source; the amount fades from dry to all ring.
    pub const TO_RING: Dst = Dst(4);
    pub const TO_PAN: Dst = Dst(5);
    /// In octaves.
    pub const TO_CUTOFF: Dst = Dst(6);
    pub const TO_RESONANCE: Dst = Dst(7);
    pub const TO_DRIVE: Dst = Dst(8);
    pub const TO_CRUSH: Dst = Dst(9);
    /// Added to [`send`].
    pub const TO_SEND: Dst = Dst(10);
    /// Speed of LFO A, in octaves.
    pub const TO_LFO_A: Dst = Dst(11);

    /// Plug a cord into a channel: whatever `src` does moves `dst`, times
    /// `amount`. The same cord again changes its amount, and 0 pulls it out.
    /// A channel takes eight; `false` if they are used up.
    ///
    /// ```ignore
    /// snd::lfo(2, 0, snd::SINE, 5.0, 0.0);
    /// snd::patch(2, snd::LFO_A, snd::TO_PITCH, 0.3 / 12.0); // vibrato
    /// ```
    pub fn patch(ch: i32, src: Src, dst: Dst, amount: f32) -> bool {
        unsafe { sys::snd_patch(ch, src.0, dst.0, amount) == 0 }
    }

    /// LFO shapes.
    pub const SINE: i32 = 0;
    pub const TRIANGLE: i32 = 1;
    /// Rises, then drops.
    pub const RISE: i32 = 2;
    /// Jumps up, then falls.
    pub const FALL: i32 = 3;
    pub const SQUARE: i32 = 4;
    /// A new random value each cycle, held.
    pub const HOLD: i32 = 5;
    /// Wanders from one random value to the next.
    pub const DRIFT: i32 = 6;

    /// Set LFO 0 or 1 of a channel. `start` is where in its cycle (0 to 1) a
    /// note starts it, or negative to let it run on through notes. `hz` can
    /// go as high as sound.
    pub fn lfo(ch: i32, which: i32, shape: i32, hz: f32, start: f32) {
        unsafe { sys::snd_lfo(ch, which, shape, hz, start) }
    }
    /// The second envelope, for cords. It starts and lets go with the first.
    pub fn env2(ch: i32, attack: f32, decay: f32, sustain: f32, release: f32) {
        unsafe { sys::snd_env2(ch, attack, decay, sustain, release) }
    }
    /// How long pitch takes to reach a new [`freq`]. 0 jumps.
    pub fn glide(ch: i32, secs: f32) {
        unsafe { sys::snd_glide(ch, secs) }
    }
    /// Sweep the pitch from one frequency to another in `secs`, evenly to the
    /// ear. Start the note as well with [`on`] or [`on_for`].
    pub fn slide(ch: i32, from_hz: f32, to_hz: f32, secs: f32) {
        glide(ch, 0.0);
        freq(ch, from_hz);
        glide(ch, secs);
        freq(ch, to_hz);
        glide(ch, 0.0);
    }

    /// Go round the steps until told to stop.
    pub const SEQ_LOOP: i32 = 1;
    /// Strike the envelopes again on every step.
    pub const SEQ_PLUCK: i32 = 2;
    /// A step that lets go of the note (with [`SEQ_PLUCK`]).
    pub const REST: i8 = -128;

    /// Up to 32 steps in semitones, `hz` of them a second, that start with
    /// each note. Patch [`SEQ`] somewhere to use them. Without [`SEQ_LOOP`]
    /// the note lets go after the last.
    pub fn seq(ch: i32, steps: &[i8], hz: f32, flags: i32) -> bool {
        unsafe { sys::snd_seq(ch, steps.as_ptr(), steps.len() as i32, hz, flags) == 0 }
    }
    /// Play an arpeggio once: `steps` are semitones above `midi`. Every later
    /// note on the channel plays them too, until `seq(ch, &[], 0.0, 0)`.
    pub fn arp(ch: i32, midi: f32, steps: &[i8], hz: f32) {
        seq(ch, steps, hz, SEQ_PLUCK);
        patch(ch, SEQ, TO_PITCH, 1.0);
        note(ch, midi);
    }
    /// Turn the channel's knob, -1 to 1. One number from the game can move
    /// everything [`KNOB`] is patched to; it is smoothed on the way.
    pub fn knob(ch: i32, value: f32) {
        unsafe { sys::snd_knob(ch, value) }
    }

    // ---------------------------------------------------------------- tone

    /// Bend a wave, -1 to 1: squeezes the first half of its cycle, or the
    /// second. On a square this is pulse width; on a triangle it leans to a saw.
    pub fn shape(ch: i32, shape: f32) {
        unsafe { sys::snd_shape(ch, shape) }
    }
    /// Overload (`drive`) and fewer, coarser samples (`crush`), 0 to 1 each.
    /// Both come before the filter.
    pub fn dirt(ch: i32, drive: f32, crush: f32) {
        unsafe { sys::snd_dirt(ch, drive, crush) }
    }
    /// How much of a channel goes to the echo, 0 to 1.
    pub fn send(ch: i32, amount: f32) {
        unsafe { sys::snd_send(ch, amount) }
    }
    /// The one tape echo that every channel shares. `time` is up to 1.3 s and
    /// slides when changed, as a motor would. `feedback` past 1 howls, but
    /// never past full volume. `tone` is in Hz: each repeat loses what is
    /// above it. `wobble` (0 to 1) is a worn motor. `smear` (0 to 1) blurs the
    /// repeats into a room: try `echo(0.06, 0.8, 3000.0, 0.2, 1.0)`.
    pub fn echo(time: f32, feedback: f32, tone: f32, wobble: f32, smear: f32) {
        unsafe { sys::snd_echo(time, feedback, tone, wobble, smear) }
    }

    pub use crate::tunes::note_hz;
}

/// Implement this for your game state and export it with [`cart!`].
pub trait Cart: Sized + 'static {
    /// Called once at boot. Set the video mode here.
    fn init() -> Self;
    /// Called every frame before [`Cart::draw`].
    fn update(&mut self) {}
    /// Called every frame after [`Cart::update`].
    fn draw(&mut self);
}

#[doc(hidden)]
pub fn __install_panic_hook() {
    #[cfg(feature = "std")]
    std::panic::set_hook(std::boxed::Box::new(|info| {
        let msg = std::format!("panic: {info}");
        trace(&msg);
    }));
}

/// Export `init`/`update`/`draw` for a type implementing [`Cart`].
#[macro_export]
macro_rules! cart {
    ($t:ty) => {
        static mut __AMIGO_CART: Option<$t> = None;

        #[allow(static_mut_refs)]
        fn __amigo_cart() -> &'static mut $t {
            // SAFETY: wasm32 carts are single-threaded and the host never re-enters.
            unsafe { (*core::ptr::addr_of_mut!(__AMIGO_CART)).as_mut().expect("cart not initialised") }
        }

        #[no_mangle]
        pub extern "C" fn init() {
            $crate::__install_panic_hook();
            let cart = <$t as $crate::Cart>::init();
            unsafe { *core::ptr::addr_of_mut!(__AMIGO_CART) = Some(cart) };
        }

        #[no_mangle]
        pub extern "C" fn update() {
            $crate::Cart::update(__amigo_cart());
        }

        #[no_mangle]
        pub extern "C" fn draw() {
            $crate::Cart::draw(__amigo_cart());
        }
    };
}

#[cfg(test)]
mod xform_tests {
    use super::*;

    #[test]
    fn steps_apply_in_order_and_undo() {
        let m = Xform::translate(-8.0, -8.0).scale(2.0, 2.0).rotate_by(0.0, 1.0).then_translate(100.0, 50.0);
        assert_eq!(m.apply(8.0, 8.0), (100.0, 50.0));
        // One texel right of the middle: two pixels, turned to point down.
        assert_eq!(m.apply(9.0, 8.0), (100.0, 52.0));
        let (x, y) = m.skew(0.3, 0.1).then(&m.skew(0.3, 0.1).inverse()).apply(3.0, 4.0);
        assert!((x - 3.0).abs() < 1e-3 && (y - 4.0).abs() < 1e-3);
    }
}
