//! Colours, brushes and people: everything the views share.
//!
//! Nothing here is an image file. Textures and people are painted once into
//! [`Pic`]s, and the rest is drawn as lines each frame.
//!
//! The look is a pencil drawing that light colours in: shapes are filled,
//! light multiplies them, and the pencil goes on last, so that a line can
//! always be seen, even where nothing is lit.

mod faces;
mod people;
mod say;
mod tram;

pub use faces::*;
pub use people::*;
pub use say::*;
pub use tram::*;

use lumen_sdk::*;

pub const W: i32 = 320;
pub const H: i32 = 180;

// ------------------------------------------------------------------- colours

/// Nearly black: the page at night.
pub const NIGHT: u32 = hex(0x0b0a12);
/// The page by day.
pub const PAPER: u32 = hex(0xece4d2);
pub const PAPER_SHADE: u32 = hex(0xd6ccb6);
/// What the pencil leaves, on dark and on paper.
pub const LEAD: u32 = hex(0xb9b4c4);
pub const LEAD_ON_PAPER: u32 = hex(0x6d6872);
/// The pen.
pub const INK: u32 = hex(0x23243f);
pub const JUMPER: u32 = hex(0xe3b23c);
/// Each place has one colour of its own: its lamps, its words, its door.
pub const ACCENT: [u32; 8] = [
    hex(0xc9b98c),
    hex(0xf2c45a),
    hex(0xff9a4a),
    hex(0x7fd08a),
    hex(0x62d6e0),
    hex(0xff5a2c),
    hex(0xc4d8ff),
    hex(0x23243f),
];

pub fn al(c: u32, a: i32) -> u32 {
    (c & 0xFFFF_FF00) | a.clamp(0, 255) as u32
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = (t.clamp(0.0, 1.0) * 256.0) as i32;
    let ch = |s: u32| {
        let (x, y) = ((a >> s & 255) as i32, (b >> s & 255) as i32);
        ((x + (((y - x) * t) >> 8)) as u32) << s
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

/// A colour times `k` percent, its alpha left alone.
pub fn shade(c: u32, k: i32) -> u32 {
    let ch = |s: u32| (((c >> s & 255) as i32 * k / 100).clamp(0, 255) as u32) << s;
    ch(24) | ch(16) | ch(8) | c & 255
}

pub fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x85EB_CA6B) ^ (y as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 13;
    h = h.wrapping_mul(0x27D4_EB2F);
    h ^ (h >> 15)
}

/// 0 to 1, the same for the same numbers.
pub fn chance(x: i32, y: i32) -> f32 {
    (hash(x, y) >> 8) as f32 / (1u32 << 24) as f32
}

pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Smooth noise that repeats every `wrap` cells, 0 to 1.
pub fn noise(x: f32, y: f32, wrap: i32, seed: i32) -> f32 {
    let (ix, iy) = (floor(x), floor(y));
    let (fx, fy) = (ease(x - ix as f32), ease(y - iy as f32));
    let at = |i: i32, j: i32| chance((ix + i).rem_euclid(wrap) + seed * 57, (iy + j).rem_euclid(wrap) + seed * 131);
    let top = at(0, 0) + (at(1, 0) - at(0, 0)) * fx;
    let low = at(0, 1) + (at(1, 1) - at(0, 1)) * fx;
    top + (low - top) * fy
}

pub fn floor(x: f32) -> i32 {
    let i = x as i32;
    if (i as f32) > x { i - 1 } else { i }
}

// ------------------------------------------------------------------ pictures

/// A picture in memory, painted by the cart. Pixels are R, G, B, A bytes.
#[derive(Clone, Default)]
pub struct Pic {
    pub w: i32,
    pub h: i32,
    px: Vec<u32>,
}

impl Pic {
    pub fn new(w: i32, h: i32) -> Pic {
        Pic { w, h, px: vec![0; (w * h) as usize] }
    }
    pub fn get(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return 0;
        }
        self.px[(y * self.w + x) as usize].swap_bytes()
    }
    /// Replaces the pixel.
    pub fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c.swap_bytes();
        }
    }
    /// Lays a colour over what is there, by its alpha.
    pub fn over(&mut self, x: i32, y: i32, c: u32) {
        let was = self.get(x, y);
        let (a, b) = (c & 255, was & 255);
        if a == 0 {
            return;
        }
        let done =
            if a == 255 || b == 0 { c } else { (mix(was, c, a as f32 / 255.0) & 0xFFFF_FF00) | a.max(b) };
        self.set(x, y, done);
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for j in y..y + h {
            for i in x..x + w {
                self.over(i, j, c);
            }
        }
    }
    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: u32) {
        for y in floor(cy - ry)..=floor(cy + ry) + 1 {
            for x in floor(cx - rx)..=floor(cx + rx) + 1 {
                let (dx, dy) = ((x as f32 - cx) / rx, (y as f32 - cy) / ry);
                if dx * dx + dy * dy <= 1.0 {
                    self.over(x, y, c);
                }
            }
        }
    }
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, c: u32) {
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1.0) as i32 + 1;
        let mut last = (i32::MIN, 0);
        for i in 0..=steps {
            let t = i as f32 / steps as f32;
            let p = (floor(x0 + (x1 - x0) * t + 0.5), floor(y0 + (y1 - y0) * t + 0.5));
            if p != last {
                self.over(p.0, p.1, c);
            }
            last = p;
        }
    }
    /// The pixels just inside its edge, in `c`: the drawing under the paint.
    pub fn outline(&self, c: u32) -> Pic {
        let mut p = Pic::new(self.w, self.h);
        for y in 0..self.h {
            for x in 0..self.w {
                let clear = |dx: i32, dy: i32| self.get(x + dx, y + dy) & 255 < 90;
                if !clear(0, 0) && (clear(1, 0) || clear(-1, 0) || clear(0, 1) || clear(0, -1)) {
                    p.set(x, y, c);
                }
            }
        }
        p
    }
    pub fn image(&self) -> Image<'_> {
        // SAFETY: the bytes of a u32 are bytes, and there are four to each.
        let bytes = unsafe { core::slice::from_raw_parts(self.px.as_ptr() as *const u8, self.px.len() * 4) };
        Image::new(bytes, 32, self.w, self.h)
    }
    pub fn draw(&self, x: i32, y: i32) {
        self.image().draw(x, y, 0);
    }
    pub fn draw_flip(&self, x: i32, y: i32, flip: bool) {
        self.image().draw(x, y, if flip { FLIP_X } else { 0 });
    }
    /// With a tint, whose alpha fades it.
    pub fn draw_tint(&self, x: f32, y: f32, tint: u32) {
        self.image().draw_xf(&Xform::translate(x, y), tint, 0);
    }
}

// -------------------------------------------------------------- the pencil

/// Whether a drawing is being coloured in, or its lines gone over. Things are
/// drawn twice: once for the light to fall on, and once after it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pass {
    Colour,
    Pencil,
}

/// A line by hand: it wavers, and the same `seed` wavers the same way.
pub fn scrawl(x0: i32, y0: i32, x1: i32, y1: i32, c: u32, seed: i32) {
    let long = (x1 - x0).abs().max((y1 - y0).abs());
    let n = (long / 9).max(1);
    let mut last = (x0, y0);
    for i in 1..=n {
        let mut p = (x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n);
        if i < n {
            let j = (hash(seed, i) % 3) as i32 - 1;
            if (x1 - x0).abs() > (y1 - y0).abs() {
                p.1 += j;
            } else {
                p.0 += j;
            }
        }
        line(last.0, last.1, p.0, p.1, c);
        last = p;
    }
}

/// A box by hand, its corners not quite met.
pub fn scrawl_box(x: i32, y: i32, w: i32, h: i32, c: u32, seed: i32) {
    scrawl(x - 1, y, x + w, y, c, seed);
    scrawl(x + w - 1, y - 1, x + w - 1, y + h, c, seed + 1);
    scrawl(x + w, y + h - 1, x, y + h - 1, c, seed + 2);
    scrawl(x, y + h, x, y, c, seed + 3);
}

/// Shading by hand: slanted strokes across a box.
pub fn hatch(x: i32, y: i32, w: i32, h: i32, gap: i32, c: u32) {
    let mut i = 0;
    while i < w + h {
        let (x0, y0) = if i < h { (x, y + i) } else { (x + i - h + 1, y + h - 1) };
        let (x1, y1) = if i < w { (x + i, y) } else { (x + w - 1, y + i - w + 1) };
        line(x0, y0, x1, y1, c);
        i += gap;
    }
}

/// A soft round light, added. Cheap: a few rings.
pub fn glow(x: i32, y: i32, r: i32, c: u32, strength: f32) {
    glow_oval(x as f32, y as f32, r as f32, r as f32, c, strength);
}

/// The same, wider than it is high or the other way about.
pub fn glow_oval(x: f32, y: f32, rx: f32, ry: f32, c: u32, strength: f32) {
    blend(Blend::Add);
    fog(x, y, rx, ry, c, strength);
    blend(Blend::Alpha);
}

/// Something with no edges, laid over: mist, breath, blown snow.
pub fn fog(x: f32, y: f32, rx: f32, ry: f32, c: u32, strength: f32) {
    static mut SOFT: Option<Pic> = None;
    // SAFETY: a cart is one thread, and this is painted once.
    #[allow(static_mut_refs)]
    let pic = unsafe { (*core::ptr::addr_of_mut!(SOFT)).get_or_insert_with(soft) };
    let m = Xform::translate(-32.0, -32.0).scale(rx / 32.0, ry / 32.0).then_translate(x, y);
    pic.image().draw_xf(&m, al(c, (strength * 255.0) as i32), if rx > 48.0 { TEX_LINEAR } else { 0 });
}

/// Light, fading to nothing at the edge of a 64 by 64 square. A little grain
/// in it keeps it from showing rings.
fn soft() -> Pic {
    let mut p = Pic::new(64, 64);
    for y in 0..64 {
        for x in 0..64 {
            let d = (x as f32 - 31.5).hypot(y as f32 - 31.5) / 31.0;
            let k = (1.0 - d).clamp(0.0, 1.0);
            let k = k * k * (3.0 - 2.0 * k) + (chance(x, y + 640) - 0.5) * 0.05 * k;
            p.set(x, y, al(!0, (k * 255.0) as i32));
        }
    }
    p
}

/// Text with a dark edge, for reading over anything.
pub fn label(s: &str, x: i32, y: i32, c: u32) {
    let a = (c & 255) as i32;
    for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        text(s, x + dx, y + dy, al(NIGHT, a * 4 / 5));
    }
    text(s, x, y, c);
}

/// The same in the micro font, which an edge would fill in: only a shadow
/// under it, and a little dark behind.
pub fn label_small(s: &str, x: i32, y: i32, c: u32) {
    let a = (c & 255) as i32;
    font(FONT_MICRO, 1);
    rectfill(x - 3, y - 2, text_width(s) + 5, 9, al(NIGHT, a / 2));
    text(s, x, y + 1, al(NIGHT, a));
    text(s, x, y, c);
    font(FONT_8X8, 1);
}

/// Break a line at spaces to fit `max` characters.
pub fn wrap(s: &str, max: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut last) = (0, 0);
    for (i, ch) in s.bytes().enumerate() {
        if ch == b' ' {
            last = i;
        }
        if i - start >= max && last > start {
            out.push(&s[start..last]);
            start = last + 1;
        }
    }
    out.push(&s[start..]);
    out
}

// -------------------------------------------------------------------- bodies

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Facing {
    #[default]
    Down,
    Up,
    Left,
    Right,
}


#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Pose {
    #[default]
    Stand,
    Walk,
    /// Hurrying: leaning into it.
    Hurry,
    /// Holding still, holding a breath.
    Hold,
    /// Carried by wind.
    Carried,
    Sit,
    Lie,
    /// A hand out: at the door, writing at a lamp.
    Reach,
}

/// Somebody standing somewhere. `x`, `y` is between the feet, in pixels.
/// `step` is how far they have ever walked, in pixels: it works the legs.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Body {
    pub x: f32,
    pub y: f32,
    pub facing: Facing,
    pub pose: Pose,
    pub step: f32,
}

// --------------------------------------------------------------- the light

/// How light it is, a tile at a time: a few lamps, and what is in their way.
/// Made each frame, then laid over the picture.
pub struct Light {
    /// The tile in its top left corner.
    x0: i32,
    y0: i32,
    give: Vec<[f32; 3]>,
    fade: Vec<f32>,
}

const LW: i32 = 24;
const LH: i32 = 15;
const CELL: f32 = 16.0;

impl Light {
    /// `fade` says how much light a tile lets through, 0 to 1.
    pub fn new(cam: (i32, i32), fade: impl Fn(i32, i32) -> f32) -> Light {
        let (x0, y0) = (cam.0.div_euclid(16) - 1, cam.1.div_euclid(16) - 1);
        let fade = (0..LW * LH).map(|i| fade(x0 + i % LW, y0 + i / LW)).collect();
        Light { x0, y0, give: vec![[0.0; 3]; (LW * LH) as usize], fade }
    }
    /// A lamp, in pixels. It is shared out among the four nearest tiles, so
    /// that it moves smoothly.
    pub fn lamp(&mut self, x: f32, y: f32, c: u32, k: f32) {
        let (gx, gy) = (x / CELL - 0.5 - self.x0 as f32, y / CELL - 0.5 - self.y0 as f32);
        let (ix, iy) = (floor(gx), floor(gy));
        for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
            let (i, j) = (ix + dx, iy + dy);
            if i >= 0 && j >= 0 && i < LW && j < LH {
                let g = &mut self.give[(j * LW + i) as usize];
                let k = k * (1.0 - 0.18 * ((gx - i as f32).abs() + (gy - j as f32).abs())) / 255.0;
                for (n, g) in g.iter_mut().enumerate() {
                    *g = g.max((c >> (24 - n as u32 * 8) & 255) as f32 * k);
                }
            }
        }
    }
    /// Multiplies it over everything drawn so far. Leaves the camera at 0, 0.
    pub fn lay(&self, cam: (i32, i32), dusk: u32) {
        let mut out = [0u32; (LW * LH) as usize];
        lightmap(&self.give, &self.fade, &mut out, LW as usize, dusk >> 8);
        // SAFETY: the bytes of a u32 are bytes, and there are four to each.
        let bytes = unsafe { core::slice::from_raw_parts(out.as_ptr() as *const u8, out.len() * 4) };
        camera(0, 0);
        blend(Blend::Multiply);
        let at = Xform::IDENTITY.scale(CELL, CELL).then_translate((self.x0 * 16 - cam.0) as f32, (self.y0 * 16 - cam.1) as f32);
        Image::new(bytes, 32, LW, LH).draw_xf(&at, WHITE_TINT, TEX_LINEAR);
        blend(Blend::Alpha);
    }
}
