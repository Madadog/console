//! Every texture and sprite is painted by code at start-up, then baked at
//! [`SHADES`] fog levels so the renderer picks a pre-darkened copy instead
//! of blending per pixel.

pub const TEX: usize = 64;
pub const SPR: usize = 32;
pub const SHADES: usize = 16;
/// What distant things fade into.
pub const FOG: (f32, f32, f32) = (6.0, 7.0, 12.0);

// Sprite frames.
pub const DRONE: usize = 0; // 0,1 idle, 2 attack, 3 pain, 4 dead
pub const CRAWLER: usize = 5; // 5,6 walk, 7 attack, 8 pain, 9 dead
pub const WARDEN: usize = 10; // 10,11 walk, 12 attack, 13 pain, 14 dead
pub const MEDKIT: usize = 15;
pub const SHELLS: usize = 16;
pub const CELLS: usize = 17;
pub const SCATTER: usize = 18;
pub const RIFLE: usize = 19;
pub const ORB: usize = 20;
pub const PUFF: usize = 21;
pub const SPARK: usize = 22;
pub const FRAMES: usize = 23;

// Floor and ceiling textures ("flats"). From FLAT_EMISSIVE on they glow:
// the renderer fogs them less.
pub const FLAT_FLOOR: u8 = 0;
pub const FLAT_GRATE: u8 = 1;
pub const FLAT_TRIM: u8 = 2;
pub const FLAT_CEIL: u8 = 3;
pub const FLAT_EMISSIVE: u8 = 4;
pub const FLAT_PAD: u8 = 4;
pub const FLAT_LIGHT: u8 = 5;
pub const FLATS: usize = 6;

pub const fn rgb(r: u8, g: u8, b: u8) -> u32 {
    (r as u32) << 24 | (g as u32) << 16 | (b as u32) << 8 | 0xFF
}

fn chan(c: u32, s: u32) -> f32 {
    ((c >> s) & 0xFF) as f32
}

fn pack(r: f32, g: f32, b: f32, a: u32) -> u32 {
    let q = |v: f32| v.clamp(0.0, 255.0) as u32;
    q(r) << 24 | q(g) << 16 | q(b) << 8 | (a & 0xFF)
}

/// Multiply a colour's brightness by `k`.
pub fn scale(c: u32, k: f32) -> u32 {
    pack(chan(c, 24) * k, chan(c, 16) * k, chan(c, 8) * k, c)
}

/// Add `d` to every channel.
fn lift(c: u32, d: f32) -> u32 {
    pack(chan(c, 24) + d, chan(c, 16) + d, chan(c, 8) + d, c)
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let m = |s| chan(a, s) + (chan(b, s) - chan(a, s)) * t;
    pack(m(24), m(16), m(8), a)
}

/// `c` seen through fog level `s` (0 = clear).
pub fn fogged(c: u32, s: usize) -> u32 {
    let f = s as f32 / (SHADES - 1) as f32;
    let f = f * f * (3.0 - 2.0 * f) * 0.95 + f * 0.05;
    pack(
        chan(c, 24) + (FOG.0 - chan(c, 24)) * f,
        chan(c, 16) + (FOG.1 - chan(c, 16)) * f,
        chan(c, 8) + (FOG.2 - chan(c, 8)) * f,
        c,
    )
}

pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ seed.wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ (h >> 15)
}

/// -1..1 per pixel.
fn grain(x: i32, y: i32, seed: u32) -> f32 {
    (hash(x, y, seed) & 0xFFFF) as f32 / 32767.5 - 1.0
}

struct Canvas {
    w: i32,
    h: i32,
    px: Vec<u32>,
}

impl Canvas {
    fn new(w: usize, h: usize, fill: u32) -> Canvas {
        Canvas { w: w as i32, h: h as i32, px: vec![fill; w * h] }
    }

    fn get(&self, x: i32, y: i32) -> u32 {
        self.px[(y.clamp(0, self.h - 1) * self.w + x.clamp(0, self.w - 1)) as usize]
    }

    fn set(&mut self, x: i32, y: i32, c: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }

    /// Apply `f(x, y, old)` over a rect.
    fn paint(&mut self, x: i32, y: i32, w: i32, h: i32, f: impl Fn(i32, i32, u32) -> u32) {
        for yy in y.max(0)..(y + h).min(self.h) {
            for xx in x.max(0)..(x + w).min(self.w) {
                let i = (yy * self.w + xx) as usize;
                self.px[i] = f(xx, yy, self.px[i]);
            }
        }
    }

    /// A raised panel: light top/left edge, dark bottom/right, grain.
    fn panel(&mut self, x: i32, y: i32, w: i32, h: i32, base: u32, seed: u32) {
        self.paint(x, y, w, h, |xx, yy, _| {
            let (lx, ly) = (xx - x, yy - y);
            let mut c = lift(base, grain(xx, yy, seed) * 5.0);
            if lx < 2 || ly < 2 {
                c = lift(c, 26.0);
            } else if lx >= w - 2 || ly >= h - 2 {
                c = scale(c, 0.62);
            }
            c
        });
    }

    fn rivet(&mut self, x: i32, y: i32, base: u32) {
        self.set(x, y, lift(base, 50.0));
        self.set(x + 1, y + 1, scale(base, 0.45));
        self.set(x + 1, y, lift(base, 15.0));
        self.set(x, y + 1, lift(base, 15.0));
    }

    /// A lit sphere (or ellipsoid with `ry` != `rx`), colour `base`.
    fn ball(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, base: u32, spec: f32) {
        let (x0, x1) = ((cx - rx).floor() as i32, (cx + rx).ceil() as i32);
        let (y0, y1) = ((cy - ry).floor() as i32, (cy + ry).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let nx = (x as f32 + 0.5 - cx) / rx;
                let ny = (y as f32 + 0.5 - cy) / ry;
                let d = nx * nx + ny * ny;
                if d > 1.0 {
                    continue;
                }
                let nz = (1.0 - d).sqrt();
                let l = (-0.45 * nx - 0.55 * ny + 0.7 * nz).max(0.0);
                let k = 0.28 + 0.85 * l;
                let hi = l.powi(12) * spec * 255.0;
                let c = scale(base, k);
                self.set(x, y, lift(c, hi));
            }
        }
    }

    /// A glow: additive-looking disc whose alpha falls off from the centre.
    fn glow(&mut self, cx: f32, cy: f32, r: f32, core: u32, edge: u32) {
        let (x0, x1) = ((cx - r).floor() as i32, (cx + r).ceil() as i32);
        let (y0, y1) = ((cy - r).floor() as i32, (cy + r).ceil() as i32);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = ((x as f32 + 0.5 - cx).powi(2) + (y as f32 + 0.5 - cy).powi(2)).sqrt() / r;
                if d >= 1.0 {
                    continue;
                }
                let c = mix(core, edge, d);
                let a = ((1.0 - d) * 1.6).min(1.0) * 255.0;
                let old = self.get(x, y);
                let oa = (old & 0xFF) as f32;
                let na = a.max(oa);
                let blended = if oa > 0.0 { mix(old, c, a / 255.0) } else { c };
                self.set(x, y, (blended & !0xFF) | na as u32);
            }
        }
    }

    fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32, c: u32) {
        let n = ((x1 - x0).abs().max((y1 - y0).abs()) * 2.0).ceil().max(1.0) as i32;
        for i in 0..=n {
            let t = i as f32 / n as f32;
            let (x, y) = (x0 + (x1 - x0) * t, y0 + (y1 - y0) * t);
            let r = thick * 0.5;
            for yy in (y - r).floor() as i32..=(y + r).floor() as i32 {
                for xx in (x - r).floor() as i32..=(x + r).floor() as i32 {
                    self.set(xx, yy, c);
                }
            }
        }
    }

    fn outline(&mut self, c: u32) {
        let src = self.px.clone();
        for y in 0..self.h {
            for x in 0..self.w {
                if src[(y * self.w + x) as usize] & 0xFF != 0 {
                    continue;
                }
                let solid = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| {
                    let (nx, ny) = (x + dx, y + dy);
                    nx >= 0 && ny >= 0 && nx < self.w && ny < self.h && src[(ny * self.w + nx) as usize] & 0xFF == 0xFF
                });
                if solid {
                    self.set(x, y, c);
                }
            }
        }
    }
}

// ------------------------------------------------------------ wall textures

const HULL: u32 = rgb(88, 96, 108);

fn hull(c: &mut Canvas, seed: u32) {
    let seam = rgb(26, 28, 34);
    c.rect(0, 0, 64, 64, seam);
    for (i, (x, y, w, h)) in [(1, 1, 31, 30), (33, 1, 30, 30), (1, 33, 22, 30), (24, 33, 39, 30)].into_iter().enumerate() {
        let tint = lift(HULL, (hash(i as i32, 0, seed) % 13) as f32 - 6.0);
        c.panel(x, y, w, h, tint, seed + i as u32);
        for (rx, ry) in [(x + 3, y + 3), (x + w - 5, y + 3), (x + 3, y + h - 5), (x + w - 5, y + h - 5)] {
            c.rivet(rx, ry, tint);
        }
    }
    // A vent on one panel.
    for k in 0..4 {
        c.rect(36, 40 + k * 5, 22, 2, rgb(30, 33, 40));
        c.rect(36, 42 + k * 5, 22, 1, lift(HULL, 20.0));
    }
}

fn pipes(c: &mut Canvas) {
    c.paint(0, 0, 64, 64, |x, y, _| lift(rgb(38, 42, 48), grain(x, y, 21) * 4.0));
    for (cx, r, col) in [(10.0, 6.0, rgb(150, 156, 166)), (28.0, 5.0, rgb(176, 108, 62)), (49.0, 9.0, rgb(126, 134, 146))] {
        c.paint(0, 0, 64, 64, |x, _, old| {
            let t = (x as f32 + 0.5 - cx) / r;
            if t.abs() >= 1.0 {
                return old;
            }
            let n = (1.0 - t * t).sqrt();
            let l = (0.35 + 0.75 * (n * 0.8 - t * 0.45).max(0.0)).min(1.25);
            lift(scale(col, l), n.powi(16) * 60.0)
        });
    }
    // Brackets.
    for by in [8, 40] {
        c.panel(0, by, 64, 6, rgb(70, 74, 82), 9);
        for bx in (4..64).step_by(12) {
            c.rivet(bx, by + 2, rgb(70, 74, 82));
        }
    }
}

fn console(c: &mut Canvas) {
    hull(c, 31);
    c.rect(6, 6, 52, 30, rgb(20, 22, 26));
    c.paint(8, 8, 48, 26, |x, y, _| {
        let row = (y - 9) / 4;
        let len = 10 + (hash(row, 0, 5) % 30) as i32;
        let on = (y - 9) % 4 < 2 && x - 10 < len && x >= 10 && y < 32;
        let scan = if y % 2 == 0 { 0.85 } else { 1.0 };
        if on {
            scale(rgb(110, 255, 160), scan)
        } else {
            scale(rgb(10, 40, 26), scan + grain(x, y, 7) * 0.1)
        }
    });
    let lights = [rgb(230, 60, 50), rgb(250, 190, 40), rgb(70, 220, 110), rgb(70, 150, 255)];
    for i in 0..8 {
        let col = lights[(hash(i, 1, 3) % 4) as usize];
        c.rect(8 + i * 6, 42, 4, 3, col);
        c.rect(8 + i * 6, 45, 4, 1, scale(col, 0.4));
    }
}

fn hazard(c: &mut Canvas) {
    hull(c, 47);
    c.rect(0, 22, 64, 20, rgb(20, 20, 20));
    c.paint(0, 24, 64, 16, |x, y, _| {
        let yellow = ((x + y) / 6) % 2 == 0;
        let base = if yellow { rgb(222, 176, 36) } else { rgb(32, 30, 28) };
        lift(base, grain(x, y, 4) * 8.0)
    });
}

fn viewport(c: &mut Canvas) {
    c.panel(0, 0, 64, 64, rgb(70, 76, 88), 11);
    c.rect(7, 7, 50, 50, rgb(30, 32, 38));
    c.paint(9, 9, 46, 46, |x, y, _| {
        // Space, a few stars, and the limb of a planet.
        let (px, py) = (x as f32 - 52.0, y as f32 - 66.0);
        let d = (px * px + py * py).sqrt();
        if d < 34.0 {
            let rim = ((d - 26.0) / 8.0).clamp(0.0, 1.0);
            let band = ((y as f32 * 0.7 + x as f32 * 0.2).sin() * 0.5 + 0.5) * 0.25;
            return mix(scale(rgb(196, 112, 64), 0.55 + band), rgb(255, 200, 150), rim * rim);
        }
        if d < 37.0 {
            return mix(rgb(60, 90, 170), rgb(8, 10, 26), (d - 34.0) / 3.0);
        }
        let h = hash(x, y, 77);
        if h.is_multiple_of(53) {
            return if h.is_multiple_of(3) { rgb(170, 200, 255) } else { rgb(235, 235, 235) };
        }
        mix(rgb(4, 5, 16), rgb(12, 14, 40), y as f32 / 64.0)
    });
    // Glass glint.
    c.line(14.0, 26.0, 26.0, 14.0, 1.0, rgb(60, 70, 100));
}

fn lift_door(c: &mut Canvas) {
    c.panel(0, 0, 64, 64, rgb(60, 66, 76), 13);
    for (x, w) in [(5, 26), (33, 26)] {
        c.panel(x, 8, w, 54, rgb(96, 104, 116), 14 + x as u32);
        for k in 0..6 {
            c.rect(x + 3, 14 + k * 8, w - 6, 1, rgb(60, 66, 76));
        }
    }
    c.rect(31, 8, 2, 54, rgb(14, 16, 20));
    // The "up" light strip and chevrons.
    c.rect(6, 2, 52, 4, rgb(30, 90, 50));
    c.paint(8, 3, 48, 2, |x, _, _| if x % 6 < 4 { rgb(110, 255, 150) } else { rgb(30, 90, 50) });
    for (k, y) in [26.0f32, 34.0].iter().enumerate() {
        let col = if k == 0 { rgb(110, 255, 150) } else { rgb(70, 200, 110) };
        c.line(24.0, y + 6.0, 32.0, *y, 2.0, col);
        c.line(32.0, *y, 40.0, y + 6.0, 2.0, col);
    }
}

fn crate_tex(c: &mut Canvas) {
    let wood = rgb(160, 98, 44);
    c.paint(0, 0, 64, 64, |x, y, _| {
        let plank = y / 16;
        let streak = ((x as f32 * 0.3 + plank as f32 * 7.0).sin() * 0.5 + 0.5) * 12.0;
        let c = lift(wood, streak + grain(x, y, 15) * 8.0 + (hash(plank, 0, 2) % 16) as f32 - 8.0);
        if y % 16 == 0 {
            scale(c, 0.45)
        } else {
            c
        }
    });
    let frame = rgb(110, 64, 28);
    c.rect(0, 0, 64, 5, frame);
    c.rect(0, 59, 64, 5, frame);
    c.rect(0, 0, 5, 64, frame);
    c.rect(59, 0, 5, 64, frame);
    c.line(5.0, 5.0, 58.0, 58.0, 4.0, frame);
    c.line(58.0, 5.0, 5.0, 58.0, 4.0, frame);
    for (x, y) in [(2, 2), (60, 2), (2, 60), (60, 60)] {
        c.rivet(x, y, rgb(150, 150, 150));
    }
}

fn rack(c: &mut Canvas) {
    c.paint(0, 0, 64, 64, |x, y, _| lift(rgb(22, 24, 30), grain(x, y, 33) * 3.0));
    c.rect(0, 0, 4, 64, rgb(60, 64, 72));
    c.rect(60, 0, 4, 64, rgb(60, 64, 72));
    let leds = [rgb(70, 230, 120), rgb(250, 180, 40), rgb(80, 160, 255), rgb(70, 230, 120)];
    for u in 0..8 {
        let y = u * 8;
        c.rect(4, y, 56, 1, rgb(54, 58, 66));
        for k in 0..4 {
            let h = hash(u, k, 9);
            if !h.is_multiple_of(3) {
                c.rect(8 + k * 4, y + 3, 2, 2, leds[(h % 4) as usize]);
            }
        }
        for s in 0..6 {
            c.rect(30 + s * 5, y + 3, 3, 3, rgb(10, 11, 14));
        }
    }
}

/// The wall textures, 1-based like the level cells (index 0 is unused).
fn walls() -> Vec<Canvas> {
    let mut out = Vec::new();
    for t in 0..=crate::world::WALL_TYPES {
        let mut c = Canvas::new(TEX, TEX, 0);
        match t as u8 {
            crate::world::WALL_PIPES => pipes(&mut c),
            crate::world::WALL_CONSOLE => console(&mut c),
            crate::world::WALL_HAZARD => hazard(&mut c),
            crate::world::WALL_VIEWPORT => viewport(&mut c),
            crate::world::WALL_LIFT => lift_door(&mut c),
            crate::world::WALL_CRATE => crate_tex(&mut c),
            crate::world::WALL_RACK => rack(&mut c),
            _ => hull(&mut c, 1),
        }
        out.push(c);
    }
    out
}

// ------------------------------------------------------------------- flats

fn flat_floor(c: &mut Canvas) {
    c.rect(0, 0, 64, 64, rgb(34, 36, 42));
    for (i, (x, y)) in [(1, 1), (33, 1), (1, 33), (33, 33)].into_iter().enumerate() {
        let tint = lift(rgb(64, 68, 76), (hash(i as i32, 3, 4) % 11) as f32 - 5.0);
        c.panel(x, y, 30, 30, tint, 40 + i as u32);
        if i == 1 || i == 2 {
            // Tread plate: raised diamonds.
            for ty in (y + 4..y + 27).step_by(6) {
                for tx in (x + 4 + (ty / 6 % 2) * 3..x + 27).step_by(6) {
                    c.set(tx, ty, lift(tint, 30.0));
                    c.set(tx + 1, ty, lift(tint, 14.0));
                    c.set(tx, ty + 1, scale(tint, 0.6));
                }
            }
        }
        for (rx, ry) in [(x + 2, y + 2), (x + 26, y + 2), (x + 2, y + 26), (x + 26, y + 26)] {
            c.rivet(rx, ry, tint);
        }
    }
}

fn flat_grate(c: &mut Canvas) {
    c.paint(0, 0, 64, 64, |x, y, _| {
        let bar = x % 8 < 3 || y % 8 < 3;
        if bar {
            let edge = x % 8 == 0 || y % 8 == 0;
            lift(if edge { rgb(96, 100, 108) } else { rgb(66, 70, 78) }, grain(x, y, 5) * 4.0)
        } else {
            // Glimpse of pipes below.
            let glow = ((x as f32 * 0.2).sin() * 0.5 + 0.5) * 18.0;
            rgb(10 + glow as u8, 12, 16)
        }
    });
}

fn flat_trim(c: &mut Canvas) {
    c.paint(0, 0, 64, 64, |x, y, _| {
        let yellow = ((x + y) / 8) % 2 == 0;
        let base = if yellow { rgb(196, 156, 34) } else { rgb(34, 32, 30) };
        lift(base, grain(x, y, 6) * 10.0)
    });
    c.rect(0, 0, 64, 2, rgb(20, 20, 20));
    c.rect(0, 0, 2, 64, rgb(20, 20, 20));
}

fn flat_pad(c: &mut Canvas) {
    c.paint(0, 0, 64, 64, |x, y, _| {
        let e = x.min(y).min(63 - x).min(63 - y);
        let ring = (3..8).contains(&e);
        let k = ((e as f32 - 5.0).abs() / 3.0).min(1.0);
        if ring {
            mix(rgb(170, 255, 200), rgb(40, 150, 90), k)
        } else {
            lift(rgb(22, 64, 44), grain(x, y, 8) * 5.0)
        }
    });
    for k in 0..3 {
        let y = 20.0 + k as f32 * 9.0;
        c.line(22.0, y + 8.0, 32.0, y, 2.5, rgb(110, 240, 160));
        c.line(32.0, y, 42.0, y + 8.0, 2.5, rgb(110, 240, 160));
    }
}

fn flat_ceiling(c: &mut Canvas, light: bool) {
    c.rect(0, 0, 64, 64, rgb(26, 27, 34));
    for (i, (x, y)) in [(1, 1), (33, 1), (1, 33), (33, 33)].into_iter().enumerate() {
        let tint = lift(rgb(42, 44, 54), (hash(i as i32, 9, 2) % 7) as f32 - 3.0);
        c.panel(x, y, 30, 30, tint, 60 + i as u32);
    }
    if light {
        // A light fitting across the middle, with a soft halo.
        c.paint(0, 0, 64, 64, |x, y, old| {
            let (dx, dy) = (((x as f32 - 31.5).abs() - 16.0).max(0.0), ((y as f32 - 31.5).abs() - 7.0).max(0.0));
            let d = (dx * dx + dy * dy).sqrt();
            mix(old, rgb(150, 160, 180), (1.0 - d / 14.0).max(0.0) * 0.6)
        });
        c.rect(12, 21, 40, 22, rgb(80, 86, 98));
        c.paint(14, 23, 36, 18, |x, _, _| if x % 6 == 2 { rgb(170, 180, 196) } else { rgb(236, 242, 255) });
    }
}

fn flats() -> Vec<Canvas> {
    (0..FLATS as u8)
        .map(|f| {
            let mut c = Canvas::new(TEX, TEX, 0);
            match f {
                FLAT_GRATE => flat_grate(&mut c),
                FLAT_TRIM => flat_trim(&mut c),
                FLAT_PAD => flat_pad(&mut c),
                FLAT_CEIL => flat_ceiling(&mut c, false),
                FLAT_LIGHT => flat_ceiling(&mut c, true),
                _ => flat_floor(&mut c),
            }
            c
        })
        .collect()
}

// ----------------------------------------------------------------- sprites

fn drone(c: &mut Canvas, frame: usize) {
    let body = rgb(70, 86, 120);
    if frame == 4 {
        // Wreck on the floor.
        c.ball(16.0, 28.0, 10.0, 4.0, scale(body, 0.7), 0.3);
        c.ball(10.0, 26.0, 3.0, 2.5, rgb(90, 90, 96), 0.4);
        c.rect(18, 25, 3, 2, rgb(255, 120, 40));
        c.outline(rgb(10, 12, 18));
        return;
    }
    let bob = if frame == 1 { 1.0 } else { 0.0 };
    // Fins.
    c.rect(3, 12 + bob as i32, 6, 3, rgb(50, 56, 70));
    c.rect(23, 12 + bob as i32, 6, 3, rgb(50, 56, 70));
    c.ball(16.0, 14.0 + bob, 10.0, 10.0, body, 0.7);
    c.rect(9, 20 + bob as i32, 14, 2, rgb(40, 46, 60));
    let eye = match frame {
        2 => rgb(255, 230, 140),
        _ => rgb(255, 60, 70),
    };
    c.ball(16.0, 14.0 + bob, 4.5, 4.5, rgb(30, 10, 14), 0.2);
    c.glow(16.0, 14.0 + bob, if frame == 2 { 5.0 } else { 3.2 }, rgb(255, 255, 230), eye);
    if frame == 3 {
        c.paint(0, 0, 32, 32, |_, _, p| if p & 0xFF != 0 { (mix(p, rgb(255, 255, 255), 0.55) & !0xFF) | (p & 0xFF) } else { p });
    }
    c.outline(rgb(10, 12, 18));
}

fn crawler(c: &mut Canvas, frame: usize) {
    let shell = rgb(96, 120, 70);
    let leg = rgb(54, 60, 50);
    if frame == 9 {
        c.ball(16.0, 28.0, 11.0, 3.5, scale(shell, 0.6), 0.2);
        for k in 0..4 {
            let x = 8.0 + k as f32 * 5.0;
            c.line(x, 27.0, x - 2.0 + k as f32, 20.0, 1.5, leg);
        }
        c.outline(rgb(8, 10, 8));
        return;
    }
    let step = if frame == 6 { 2.0 } else { 0.0 };
    let lift_front = if frame == 7 { 4.0 } else { 0.0 };
    for k in 0..3 {
        let x = 9.0 + k as f32 * 7.0;
        let s = if k % 2 == 0 { step } else { -step };
        c.line(x, 22.0, x - 5.0 + s, 31.0, 2.0, leg);
        c.line(x, 22.0, x + 5.0 - s, 31.0, 2.0, leg);
    }
    c.ball(16.0, 21.0 - lift_front * 0.5, 12.0, 6.5, shell, 0.5);
    // Plates.
    c.rect(10, 17 - lift_front as i32 / 2, 1, 6, scale(shell, 0.5));
    c.rect(21, 17 - lift_front as i32 / 2, 1, 6, scale(shell, 0.5));
    let ey = 21.0 - lift_front;
    for ex in [12.5f32, 16.0, 19.5] {
        c.glow(ex, ey, 1.8, rgb(255, 255, 200), rgb(255, 200, 40));
    }
    if frame == 7 {
        c.line(11.0, ey + 2.0, 8.0, ey + 6.0, 1.5, rgb(200, 200, 190));
        c.line(21.0, ey + 2.0, 24.0, ey + 6.0, 1.5, rgb(200, 200, 190));
    }
    if frame == 8 {
        c.paint(0, 0, 32, 32, |_, _, p| if p & 0xFF != 0 { (mix(p, rgb(255, 255, 255), 0.55) & !0xFF) | (p & 0xFF) } else { p });
    }
    c.outline(rgb(8, 10, 8));
}

fn warden(c: &mut Canvas, frame: usize) {
    let armour = rgb(150, 70, 60);
    let dark = rgb(56, 52, 60);
    if frame == 14 {
        c.ball(16.0, 27.0, 14.0, 5.0, scale(armour, 0.6), 0.3);
        c.ball(23.0, 24.0, 5.0, 4.0, dark, 0.3);
        c.glow(10.0, 24.0, 3.0, rgb(255, 220, 120), rgb(255, 80, 20));
        c.outline(rgb(12, 8, 8));
        return;
    }
    let stride = if frame == 11 { 2 } else { 0 };
    // Legs.
    c.rect(9 - stride, 22, 5, 10, dark);
    c.rect(18 + stride, 22, 5, 10, dark);
    c.rect(8 - stride, 29, 7, 3, scale(dark, 0.7));
    c.rect(17 + stride, 29, 7, 3, scale(dark, 0.7));
    // Torso and head.
    c.ball(16.0, 15.0, 10.0, 9.0, armour, 0.5);
    c.rect(11, 19, 10, 4, scale(armour, 0.6));
    c.ball(16.0, 6.0, 5.0, 4.0, dark, 0.6);
    c.rect(12, 5, 8, 2, rgb(80, 240, 255));
    // Arm cannons.
    for x in [2.0f32, 25.0] {
        c.ball(x + 2.5, 14.0, 3.5, 6.0, dark, 0.6);
        c.rect(x as i32 + 1, 19, 3, 4, rgb(30, 30, 34));
        if frame == 12 {
            c.glow(x + 2.5, 22.0, 4.0, rgb(255, 255, 220), rgb(255, 80, 200));
        }
    }
    if frame == 13 {
        c.paint(0, 0, 32, 32, |_, _, p| if p & 0xFF != 0 { (mix(p, rgb(255, 255, 255), 0.55) & !0xFF) | (p & 0xFF) } else { p });
    }
    c.outline(rgb(12, 8, 8));
}

fn pickup(c: &mut Canvas, frame: usize) {
    match frame {
        MEDKIT => {
            c.panel(7, 19, 18, 13, rgb(220, 224, 228), 3);
            c.rect(14, 21, 4, 9, rgb(40, 190, 90));
            c.rect(11, 24, 10, 3, rgb(40, 190, 90));
            c.rect(13, 17, 6, 2, rgb(120, 124, 130));
        }
        SHELLS => {
            for (k, x) in [8, 13, 18].into_iter().enumerate() {
                let y = 21 + (k % 2) as i32;
                c.paint(x, y, 5, 10, |xx, _, _| {
                    let t = (xx - x) as f32 / 4.0;
                    scale(rgb(200, 50, 40), 0.6 + 0.6 * (1.0 - (t - 0.4).abs()))
                });
                c.rect(x, y + 7, 5, 3, rgb(210, 170, 60));
            }
        }
        CELLS => {
            c.panel(10, 16, 12, 16, rgb(230, 190, 40), 5);
            c.rect(10, 22, 12, 4, rgb(50, 120, 230));
            c.rect(13, 14, 6, 2, rgb(150, 150, 160));
            c.glow(16.0, 24.0, 2.0, rgb(255, 255, 255), rgb(120, 200, 255));
        }
        SCATTER => {
            c.panel(3, 22, 22, 5, rgb(80, 84, 92), 6);
            c.panel(5, 26, 16, 3, rgb(60, 62, 68), 7);
            c.panel(22, 24, 8, 6, rgb(130, 80, 40), 8);
            c.rect(3, 21, 18, 1, rgb(140, 146, 156));
        }
        _ => {
            c.panel(1, 22, 26, 4, rgb(70, 74, 84), 6);
            for k in 0..4 {
                c.rect(4 + k * 4, 21, 2, 6, rgb(60, 200, 255));
            }
            c.panel(22, 23, 9, 7, rgb(50, 52, 60), 8);
            c.rect(10, 26, 3, 5, rgb(40, 42, 48));
        }
    }
    c.outline(rgb(10, 10, 12));
}

fn sprites() -> Vec<Canvas> {
    (0..FRAMES)
        .map(|f| {
            let mut c = Canvas::new(SPR, SPR, 0);
            match f {
                DRONE..=4 => drone(&mut c, f - DRONE),
                CRAWLER..=9 => crawler(&mut c, f),
                WARDEN..=14 => warden(&mut c, f),
                ORB => {
                    c.glow(16.0, 16.0, 9.0, rgb(255, 250, 255), rgb(240, 60, 220));
                    c.glow(16.0, 16.0, 4.0, rgb(255, 255, 255), rgb(255, 200, 250));
                }
                PUFF => c.glow(16.0, 16.0, 7.0, rgb(255, 255, 220), rgb(255, 170, 40)),
                SPARK => c.glow(16.0, 16.0, 6.0, rgb(255, 255, 255), rgb(90, 200, 255)),
                _ => pickup(&mut c, f),
            }
            c
        })
        .collect()
}

/// Images baked at every fog level, ready to blit: bytes R,G,B,A.
pub struct Bank {
    data: Vec<u32>,
    pub size: usize,
    pub frames: usize,
}

impl Bank {
    fn bake(images: &[Canvas], size: usize, fog: bool) -> Bank {
        let frames = images.len();
        let shades = if fog { SHADES } else { 1 };
        let mut data = Vec::with_capacity(shades * frames * size * size);
        for s in 0..shades {
            for img in images {
                data.extend(img.px.iter().map(|&p| fogged(p, s).to_be()));
            }
        }
        Bank { data, size, frames }
    }

    /// Pointer to frame `f` at fog level `s`, for `blit_ex`.
    pub fn ptr(&self, f: usize, s: usize) -> *const u8 {
        let s = s.min(self.data.len() / (self.frames * self.size * self.size) - 1);
        self.data[(s * self.frames + f) * self.size * self.size..].as_ptr() as *const u8
    }

    /// Every frame at every fog level, as stored (bytes R,G,B,A): frame `f`
    /// at level `s` starts at `(s * frames + f) * size * size`.
    pub fn raw(&self) -> &[u32] {
        &self.data
    }

    /// Pixel (x, y) of frame `f` at fog level 0, as 0xRRGGBBAA.
    pub fn pixel(&self, f: usize, x: usize, y: usize) -> u32 {
        u32::from_be(self.data[f * self.size * self.size + y * self.size + x])
    }
}

pub struct Art {
    pub walls: Bank,
    pub flats: Bank,
    pub sprites: Bank,
}

impl Art {
    pub fn new() -> Art {
        Art { walls: Bank::bake(&walls(), TEX, true), flats: Bank::bake(&flats(), TEX, true), sprites: Bank::bake(&sprites(), SPR, true) }
    }
}

impl Default for Art {
    fn default() -> Self {
        Self::new()
    }
}
