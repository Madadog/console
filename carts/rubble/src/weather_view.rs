//! The weather in front of the open country: rain, snow, ash and sand in the
//! air, fog on the ground, fireflies, and lightning. It keeps to where the sky
//! can see, so it is dry under a roof and in a cave.

use crate::art::Pic;
use crate::cells::*;
use crate::game::*;
use crate::gen::hash;
use crate::sky::*;
use crate::sky_view::*;
use lumen_sdk::*;

/// Patterns that are drawn over and over across the screen.
pub(crate) struct Veils {
    rain: Pic,
    flakes: Pic,
    sand: Pic,
    fog: Pic,
}

/// Paints single marks on an empty picture, which wraps round.
fn marks(w: i32, h: i32, n: i32, salt: u32, mut mark: impl FnMut(u32, &mut dyn FnMut(i32, i32, u32))) -> Pic {
    let mut px = vec![0u32; (w * h) as usize];
    for i in 0..n {
        let r = hash(i, n, salt);
        let (x, y) = ((r % w as u32) as i32, (r >> 8) as i32 % h);
        mark(hash(i, n, salt ^ 0x55), &mut |dx, dy, c| px[((y + dy).rem_euclid(h) * w + (x + dx).rem_euclid(w)) as usize] = c);
    }
    Pic { w, h, px }
}

impl Veils {
    pub(crate) fn new() -> Veils {
        let fog = (0..256 * 64).map(|i| {
            let (x, y) = (i % 256, i / 256);
            let v = tiled(x, y, 256, 64, 64, 1) * 0.55 + tiled(x, y, 256, 64, 32, 2) * 0.3 + tiled(x, y, 256, 64, 16, 3) * 0.15;
            // Thick at the foot, and nothing at either edge.
            let up = y as f32 / 63.0;
            chalk(1.0, ((v - 0.22) * 2.0).clamp(0.0, 1.0) * (up * 1.5).min(1.0) * ((1.0 - up) * 7.0).min(1.0))
        });
        Veils {
            rain: marks(64, 128, 46, 1, |r, put| {
                let (long, a) = (7 + (r % 9) as i32, 0.25 + (r >> 8 & 7) as f32 * 0.05);
                for i in 0..long {
                    put(0, i, chalk(1.0, a * (i + 1) as f32 / long as f32));
                }
            }),
            flakes: marks(96, 96, 26, 2, |r, put| {
                let a = 0.55 + (r >> 8 & 7) as f32 * 0.06;
                put(0, 0, chalk(1.0, a));
                if r & 3 == 0 {
                    put(1, 0, chalk(1.0, a * 0.8));
                    put(0, 1, chalk(0.9, a * 0.8));
                    put(1, 1, chalk(0.8, a * 0.6));
                }
            }),
            sand: marks(128, 64, 80, 3, |r, put| {
                let (long, a) = (3 + (r % 14) as i32, 0.18 + (r >> 8 & 7) as f32 * 0.05);
                for i in 0..long {
                    put(i, 0, chalk(0.85 + (r >> 12 & 1) as f32 * 0.15, a * (1.0 - (2 * i - long).abs() as f32 / (long + 1) as f32)));
                }
            }),
            fog: Pic { w: 256, h: 64, px: fog.collect() },
        }
    }

    /// The far side of it, between the hills and the world.
    pub(crate) fn behind(&self, n: &Now, t: u32) {
        let (w, k) = (n.weather, n.weather.strength);
        let whole = [[0.0, 0.0], [W as f32, 0.0], [W as f32, H as f32], [0.0, H as f32]];
        match w.kind {
            Spell::Rain | Spell::Storm => fall(&self.rain, &whole, t, n.cam, (0.6, 5.0, -w.wind * 0.5, 0.25), paint(times([0.7, 0.8, 0.95], bright(n)), k * 0.6)),
            Spell::Snow => fall(&self.flakes, &whole, t, n.cam, (0.7, 0.45, w.wind, 0.3), paint(times([1.0; 3], bright(n)), k * 0.7)),
            Spell::Ash => fall(&self.flakes, &whole, t, n.cam, (0.7, 0.3, w.wind, 0.3), paint(times([0.42, 0.36, 0.36], bright(n)), k * 0.8)),
            _ => {}
        }
    }
}

/// How bright something pale is that hangs in the air.
fn bright(n: &Now) -> f32 {
    0.38 + 0.62 * n.light[1].min(1.0)
}

/// Draws a pattern that falls, over a part of the screen: its size, how many
/// pixels it falls a tick, how much further it goes sideways, and how closely
/// it keeps to the ground when the screen moves.
fn fall(p: &Pic, part: &[[f32; 2]], t: u32, cam: (i32, i32), (size, speed, slant, near): (f32, f32, f32, f32), tint: u32) {
    let y = t as f32 * speed;
    let m = Xform::IDENTITY
        .skew(-slant, 0.0)
        .scale(size, size)
        .then_translate((y * slant - cam.0 as f32 * near).rem_euclid(p.w as f32 * size), (y - cam.1 as f32 * near).rem_euclid(p.h as f32 * size));
    drape(p, part, &m, tint);
}

/// Covers a part of the screen with a pattern that lies as `m` says.
fn drape(p: &Pic, part: &[[f32; 2]], m: &Xform, tint: u32) {
    let back = m.inverse();
    let mut uv = [[0.0f32; 2]; 2 * LW + 2];
    for (to, s) in uv.iter_mut().zip(part) {
        let (u, v) = back.apply(s[0], s[1]);
        *to = [u, v];
    }
    image(p).draw_poly(&uv[..part.len()], m, tint, TEX_REPEAT);
}

/// Covers a part of the screen with one colour.
fn cover(part: &[[f32; 2]], c: u32) {
    let mut all = [[0i32; 2]; 2 * LW + 2];
    for (to, p) in all.iter_mut().zip(part) {
        *to = p.map(|v| v as i32);
    }
    polyfill(&all[..part.len()], c);
}

/// The channel wind and rain are heard on.
const AIR: i32 = 4;

impl Game {
    /// Wind and rain, once a tick: they swell and fade, and are muffled for
    /// whoever is under the ground.
    pub(crate) fn hear_weather(&mut self) {
        let n = self.sky.now();
        let here = matches!(self.screen, Screen::Run(_)) && n.near;
        let (k, t) = (n.weather.strength, self.t as f32);
        let gust = 0.6 + 0.4 * math::sin(t * 0.013) * math::sin(t * 0.0047 + 1.0);
        let wind = n.weather.wind.abs() * gust;
        let (loud, bright) = match n.weather.kind {
            Spell::Rain => (0.09 * k + 0.03 * wind, 3200.0),
            Spell::Storm => (0.15 * k + 0.05 * wind, 2500.0),
            Spell::Sand => (0.05 * k + 0.12 * wind, 700.0 + 900.0 * gust),
            Spell::Snow | Spell::Ash => (0.01 * k + 0.09 * wind, 300.0 + 500.0 * gust),
            _ => (0.07 * wind, 260.0 + 420.0 * gust),
        };
        let (loud, bright) = if !here { (0.0, bright) } else if n.open { (loud, bright) } else { (loud * 0.5, bright * 0.3) };
        let was = self.sky.noise;
        let now = (was.0 + (loud - was.0) * 0.04, was.1 + (bright - was.1) * 0.05);
        self.sky.noise = now;
        const HEARD: f32 = 0.002;
        if now.0 > HEARD {
            if was.0 <= HEARD {
                snd::noise(AIR, false);
                snd::freq(AIR, 11000.0);
                snd::env(AIR, 0.05, 0.0, 1.0, 0.2);
                snd::on(AIR);
            }
            snd::vol(AIR, now.0);
            snd::filter(AIR, snd::LOWPASS, now.1, 0.25);
        } else if was.0 > HEARD {
            snd::off(AIR);
        }
    }

    /// The part of the screen under the open sky.
    fn open_air(&self) -> ([[f32; 2]; 2 * LW + 2], usize) {
        let mut at = [[0.0f32; 2]; 2 * LW + 2];
        let (cx, cy) = self.sky.now().cam;
        let x0 = self.light_at.0 * BLOCK - cx;
        at[0] = [x0 as f32, 0.0];
        let mut n = 1;
        for (i, r) in self.sky.roofs.iter().enumerate() {
            // Roofs are known by the block, but the ground's edge is smooth.
            for x in [x0 + i as i32 * BLOCK, x0 + (i as i32 + 1) * BLOCK] {
                let edge = self.sky.edge(x + cx) + 2;
                let y = if *r > edge - 2 * BLOCK { edge } else { *r };
                at[n] = [x as f32, y.saturating_sub(cy).clamp(0, H) as f32];
                n += 1;
            }
        }
        at[n] = [(x0 + LW as i32 * BLOCK) as f32, 0.0];
        (at, n + 1)
    }

    /// The near side of the weather, over the world.
    pub(crate) fn draw_weather(&self) {
        let n = self.sky.now();
        let (w, k, t) = (n.weather, n.weather.strength, self.t);
        let (part, len) = self.open_air();
        let part = &part[..len];
        let v = &self.sky.veils;
        let b = bright(n);
        if k > 0.01 {
            match w.kind {
                Spell::Rain | Spell::Storm => {
                    let c = times([0.78, 0.88, 1.0], b);
                    fall(&v.rain, part, t, n.cam, (1.0, 8.0, w.wind * -0.55, 1.0), paint(c, k));
                    if k > 0.4 {
                        fall(&v.rain, part, t, n.cam, (1.3, 11.0, w.wind * -0.6, 1.2), paint(c, k - 0.2));
                    }
                    self.splashes(k, paint(c, 0.7));
                }
                Spell::Snow => {
                    let sway = math::sin(t as f32 * 0.02) * 0.15;
                    fall(&v.flakes, part, t, n.cam, (1.0, 0.7, w.wind * 1.8 + sway, 1.0), paint([b; 3], k));
                    if k > 0.4 {
                        fall(&v.flakes, part, t, n.cam, (1.35, 1.1, w.wind * 2.2 - sway, 1.25), paint([b; 3], k - 0.1));
                    }
                }
                Spell::Ash => {
                    let c = times([0.5, 0.43, 0.42], b);
                    fall(&v.flakes, part, t, n.cam, (1.0, 0.4, w.wind * 1.4, 1.0), paint(c, k));
                    fall(&v.flakes, part, t, n.cam, (1.3, 0.6, w.wind * 1.9, 1.2), paint(c, k * 0.8));
                }
                Spell::Sand => {
                    let c = times([0.96, 0.78, 0.50], b);
                    let near = |i: usize| (t as f32 * [5.0, 8.0, 11.0][i] * w.wind.signum() - n.cam.0 as f32).rem_euclid(128.0 * 2.0);
                    drape(&v.fog, part, &Xform::IDENTITY.scale(1.0, 2.2).then_translate(near(0), -20.0), paint(c, k * 0.55));
                    for i in 0..3 {
                        let m = Xform::IDENTITY.scale(1.0 + i as f32 * 0.5, 1.0).then_translate(near(i), (i as i32 * 23 - n.cam.1).rem_euclid(64) as f32);
                        drape(&v.sand, part, &m, paint(c, k * 0.9));
                    }
                }
                Spell::Heat => rectfill(0, 0, W, H, paint([1.0, 0.72, 0.34], 0.07 * k * n.light[1].min(1.0))),
                Spell::Fog => self.draw_fog(part, k, b),
                Spell::Clear | Spell::Cloudy | Spell::Motes => {}
            }
        }
        blend(Blend::Add);
        match w.kind {
            Spell::Motes => self.motes(k),
            Spell::Ash => self.cinders(k),
            _ => {}
        }
        blend(Blend::Alpha);
        if self.sky.flash > 0.05 {
            cover(part, paint([0.86, 0.9, 1.0], self.sky.flash * 0.3));
        }
    }

    /// Where drops hit.
    fn splashes(&self, k: f32, c: u32) {
        let Screen::Run(run) = &self.screen else { return };
        let (cx, cy) = self.sky.now().cam;
        let mut dots = [Point::default(); 60];
        let mut n = 0;
        for i in 0..(k * 30.0) as i32 {
            let r = hash(i, (self.t / 3) as i32, 0x5B1);
            let x = (r % W as u32) as i32;
            let block = (x + cx - self.light_at.0 * BLOCK).div_euclid(BLOCK) as usize;
            // The roof is known by the block; the cell is one of the last few.
            let foot = self.sky.roofs[block.min(LW - 1)];
            let solid = |y: &i32| !matches!(run.world.grid.kind(x + cx, *y), Kind::Empty | Kind::Gas);
            let Some(y) = (foot - 2 * BLOCK..foot + BLOCK).find(solid) else { continue };
            let y = y - 1 - cy;
            for (dx, dy) in [(0, 0), if self.t.is_multiple_of(3) { (1, -1) } else { (-1, -1) }] {
                dots[n] = Point { x: x + dx, y: y + dy, c };
                n += 1;
            }
        }
        points(&dots[..n]);
    }

    /// Fog lies on the ground, in two sheets that drift past each other.
    fn draw_fog(&self, part: &[[f32; 2]], k: f32, b: f32) {
        let n = self.sky.now();
        let (cx, cy) = n.cam;
        let v = &self.sky.veils.fog;
        let c = mix(times([0.86, 0.9, 0.92], b), n.sky[2], 0.35);
        const STEP: i32 = 32;
        for (i, (pace, high)) in [(0.10, 62.0), (-0.16, 96.0)].into_iter().enumerate() {
            let mut verts = [Vertex::default(); 14 * 6];
            let mut m = 0;
            let slide = self.t as f32 * pace + i as f32 * 77.0;
            for q in cx.div_euclid(STEP)..=(cx + W).div_euclid(STEP) {
                let side = |x: i32| {
                    // Over the ground, on the whole.
                    let foot = (self.sky.edge(x - 12) + self.sky.edge(x) + self.sky.edge(x + 12)) as f32 / 3.0 + 12.0;
                    let at = |y: f32, v: f32| Vertex { x: (x - cx) as f32, y: y - cy as f32, u: x as f32 * (1.0 - i as f32 * 0.3) + slide, v };
                    (at(foot - high, 0.5), at(foot, 63.5))
                };
                let ((a, b), (c, d)) = (side(q * STEP), side(q * STEP + STEP));
                verts[m..m + 6].copy_from_slice(&[a, b, c, c, b, d]);
                m += 6;
            }
            image(v).draw_tris(&verts[..m], paint(c, k * [0.8, 0.6][i]), TEX_REPEAT | TEX_LINEAR);
        }
        cover(part, paint(c, k * 0.2));
    }

    /// Something light that hangs in the air: where the `i`th is, or None if
    /// that is not in the open.
    fn afloat(&self, i: i32, wide: f32, up: f32) -> Option<(f32, f32, u32)> {
        let n = self.sky.now();
        let (cx, cy) = (n.cam.0 as f32, n.cam.1 as f32);
        let (r, t) = (hash(i, 0, 0xF10A), self.t as f32);
        let long = W as f32 + 40.0;
        let x = ((r % 997) as f32 * 1.7 + t * wide * (0.6 + (r >> 10 & 7) as f32 * 0.1) + math::sin(t * 0.013 + i as f32) * 14.0 - cx).rem_euclid(long) - 20.0;
        let y = ((r >> 13) as f32 % 260.0 - t * up * (0.6 + (r >> 20 & 7) as f32 * 0.1) + math::sin(t * 0.021 + i as f32 * 2.0) * 7.0 - cy).rem_euclid(H as f32 + 20.0) - 10.0;
        let block = (x + cx) as i32 - self.light_at.0 * BLOCK;
        let roof = self.sky.roofs[(block / BLOCK).clamp(0, LW as i32 - 1) as usize];
        ((y + cy) < roof as f32 - 4.0).then_some((x, y, r))
    }

    /// Pollen in the light; at night, fireflies.
    fn motes(&self, k: f32) {
        let n = self.sky.now();
        for i in 0..(k * 46.0) as i32 {
            let Some((x, y, r)) = self.afloat(i, 0.12 + n.weather.wind * 0.3, 0.05) else { continue };
            let day = (1.0 - n.night) * (0.35 + 0.3 * math::sin(self.t as f32 * 0.04 + i as f32));
            if day > 0.02 {
                rectfill(x as i32, y as i32, 1 + (r >> 6 & 1) as i32, 1, paint([1.0, 0.95, 0.6], day));
            }
            let glow = n.night * (math::sin(self.t as f32 * 0.035 + i as f32 * 1.7) * 1.6 - 0.3).clamp(0.0, 1.0);
            if i % 2 == 0 && glow > 0.02 {
                self.halo(x, y, 8.0, paint([0.62, 1.0, 0.3], glow * 0.4));
                pset(x as i32, y as i32, paint([0.95, 1.0, 0.6], glow));
            }
        }
    }

    /// Embers on the wind.
    fn cinders(&self, k: f32) {
        let n = self.sky.now();
        for i in 0..(k * 26.0) as i32 {
            let Some((x, y, r)) = self.afloat(i, 0.3 + n.weather.wind * 2.2, 0.35) else { continue };
            let a = 0.55 + 0.45 * math::sin(self.t as f32 * 0.13 + i as f32 * 2.3);
            pset(x as i32, y as i32, paint([1.0, 0.55 + (r & 3) as f32 * 0.08, 0.2], a));
            if r & 1 == 0 {
                self.halo(x, y, 5.0, paint([1.0, 0.4, 0.12], a * 0.4));
            }
        }
    }

    // ------------------------------------------------------------- lightning

    /// A bolt, with the hills behind it and the world in front.
    pub(crate) fn draw_bolt(&self) {
        let Some((x, y, age)) = self.sky.bolt.filter(|b| b.2 < 14) else { return };
        let (cx, cy) = self.sky.now().cam;
        let (x, y) = (x as i32 - cx, y as i32 - cy);
        // It flickers: a fresh way down every few frames.
        let salt = (x + cx) as u32 * 16 + (age / 4) as u32;
        let a = (1.0 - age as f32 / 14.0) * if age % 4 == 3 { 0.4 } else { 1.0 };
        let (thin, thick) = (paint([0.72, 0.8, 1.0], a * 0.55), paint([1.0, 1.0, 1.0], a));
        let way = |from: i32, to: i32, x: i32, lean: f32, salt: u32, main: bool| {
            let (mut at, mut row) = (x, to);
            // From where it hits, up into the clouds.
            while row > from {
                let r = hash(row, 0, salt);
                let next = (row - 5 - (r % 7) as i32).max(from);
                let to = at + (r >> 8 & 15) as i32 - 7 + ((row - next) as f32 * lean) as i32;
                line(at, row, to, next, if main { thick } else { thin });
                if main {
                    line(at - 1, row, to - 1, next, thin);
                    line(at + 1, row, to + 1, next, thin);
                }
                (at, row) = (to, next);
            }
            at
        };
        way(-4, y, x, 0.0, salt, true);
        for i in 0..3 {
            let r = hash(i, 9, salt);
            let foot = y * (30 + (r % 40) as i32) / 100;
            way((foot - 60).max(-4), foot, x + (r >> 8 & 31) as i32 - 16, if i % 2 == 0 { 0.5 } else { -0.5 }, r, false);
        }
        blend(Blend::Add);
        self.halo(x as f32, y as f32, 60.0, paint([0.6, 0.7, 1.0], a * 0.6));
        blend(Blend::Alpha);
    }

    /// The warning before a bolt: sparks climb from the place it is going to
    /// strike, more and more of them, and the air above it glows.
    pub(crate) fn draw_charge(&self, x: f32, y: f32, left: i32) {
        let k = 1.0 - left as f32 / crate::showers::CHARGING as f32;
        blend(Blend::Add);
        self.halo(x, y, 10.0 + 14.0 * k, paint([0.45, 0.6, 1.0], 0.25 + 0.5 * k));
        let t = self.t as i32;
        for i in 0..4 + (k * 10.0) as i32 {
            let r = hash(i, t / 14, 0xB0);
            let up = (t % 14) as f32 * (0.8 + (r >> 8 & 7) as f32 * 0.25);
            let side = ((r % 21) as i32 - 10) as f32 * (1.0 - up / 50.0);
            let jag = (hash(i, t / 2, 3) % 3) as i32 - 1;
            rectfill((x + side) as i32 + jag, (y - up) as i32, 1, 2, paint([0.8, 0.9, 1.0], 0.5 + 0.5 * k));
        }
        blend(Blend::Alpha);
        if t / 5 % 2 == 0 {
            let half = (crate::showers::SCORCH * (1.6 - 0.6 * k)) as i32;
            line(x as i32 - half, y as i32, x as i32 - half + 5, y as i32, 0xA0C8FFE0);
            line(x as i32 + half, y as i32, x as i32 + half - 5, y as i32, 0xA0C8FFE0);
        }
    }
}
