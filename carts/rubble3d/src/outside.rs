//! What there is to see under the open sky: the sky itself, the land that goes
//! on past the edges of this one, and the weather.

use crate::art::{self, mix};
use crate::cells::*;
use crate::gen::{noise, Ground};
use crate::light::*;
use crate::maths::*;
use crate::mesh::tile;
use crate::run::*;
use crate::sky::{self, *};
use crate::stuff::AIR;
use amigo_sdk::d3::{Corner, Stamp};
use amigo_sdk::*;

/// How far one sees on a fine day.
pub const FAR: f32 = 640.0;
/// How far the land goes on past its edges, and in what steps.
const BEYOND: i32 = 600;
const STRIDE: i32 = 30;
/// How far away the sky is painted.
const DOME: f32 = 480.0;
/// The size of a lump of cloud, and how high they float.
const CLOUD: f32 = 34.0;
const ALOFT: f32 = 300.0;

/// How things look at this time of day in this weather.
#[derive(Clone, Copy)]
pub struct Look {
    /// The sky: at the top, half way down, and over the hills.
    pub sky: [V3; 3],
    /// What far things and clouds are tinted with.
    pub hills: V3,
    pub light: V3,
    /// Where the sun or the moon is, and how much light that gives.
    pub sun: V3,
    pub power: f32,
    pub night: f32,
    pub near: f32,
    pub far: f32,
    pub air: Weather,
}

fn of(c: [f32; 3]) -> V3 {
    v3(c[0], c[1], c[2])
}
pub fn hue(c: V3) -> u32 {
    colour(c, 0) >> 8
}

impl Look {
    pub fn of(r: &Run) -> Look {
        let (t, w) = (r.hero.time, r.air);
        let h = hour(t);
        let keys = SKY.map(|(h, c)| (h, std::array::from_fn::<f32, 9, _>(|i| (c[i / 3] >> (16 - i % 3 * 8) & 255) as f32 / 255.0)));
        let s = by_hour(&keys, h);
        let hills = of(by_hour(&HILLS, h));
        let mut sky: [V3; 3] = std::array::from_fn(|k| v3(s[k * 3], s[k * 3 + 1], s[k * 3 + 2]));
        for (k, c) in sky.iter_mut().enumerate() {
            let (rgb, much) = air(crate::atlas::land(r.seed));
            *c = c.mix(rgb3(rgb).times(hills), much);
            // Bad weather sits on top; towards the hills it is lighter.
            let (rgb, much) = pall(&w);
            *c = c.mix(rgb3(rgb).times(hills) * [0.72, 0.88, 1.0][k], much);
        }
        let light = of(daylight(t, &w));
        let up = (h - DAWN) / (DUSK - DAWN);
        let night = 1.0 - ((light.y - 0.28) / 0.5).clamp(0.0, 1.0);
        let (at, power) = if (0.0..1.0).contains(&up) { (up, ((up * 3.14).sin() * 3.0).min(1.0) * 0.52) } else { (((h - DUSK).rem_euclid(24.0)) / (24.0 - DUSK + DAWN), 0.16) };
        let (s, c) = (at * 3.1416).sin_cos();
        let thick = w.strength * match w.kind {
            Spell::Fog => 0.72,
            Spell::Sand => 0.66,
            Spell::Storm => 0.42,
            Spell::Snow => 0.46,
            Spell::Ash => 0.4,
            Spell::Rain => 0.3,
            _ => 0.0,
        };
        Look { sky, hills, light, sun: v3(c, s * 0.8 + 0.12, 0.45).unit(), power: power * (1.0 - 0.85 * w.cover()), night, near: 170.0 * (1.0 - thick) - 20.0 * thick, far: FAR * (1.0 - thick), air: w }
    }
}

fn plain(p: V3, rgba: u32) -> Corner {
    let (l, t) = tile(AIR, 0);
    Corner::new(p.arr(), l + 4.0, t + 4.0, rgba)
}

/// The land past the edges, in large flat pieces.
pub fn skirt(g: &Ground) -> Vec<Corner> {
    let mut o = Vec::new();
    let (nx, nz) = (NX as i32, NZ as i32);
    let at = |x: i32, z: i32| v3(x as f32, g.at(x as f32, z as f32) - 1.0, z as f32);
    let corner = |p: V3| {
        let k = 0.86 + 0.14 * noise(p * 0.05, 3);
        plain(p, colour(of(g.tint(p.x)) * (k * 0.92), 255))
    };
    let mut quad = |q: [V3; 4]| {
        let q = q.map(corner);
        o.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    };
    let side = |n: i32| (-BEYOND / STRIDE..(n + BEYOND) / STRIDE).map(|k| k * STRIDE);
    for z in side(nz) {
        for x in side(nx) {
            if !(0..nx).contains(&x) || !(0..nz).contains(&z) {
                quad([at(x, z), at(x, z + STRIDE), at(x + STRIDE, z + STRIDE), at(x + STRIDE, z)]);
            }
        }
    }
    // It hangs down along the edges, so that no gap shows where the two meet.
    let mut hang = |a: V3, b: V3| {
        let low = V3::UP * -40.0;
        quad([a, b, b + low, a + low]);
        quad([b, a, a + low, b + low]);
    };
    for x in (0..nx).step_by(STRIDE as usize) {
        hang(at(x, 0), at(x + STRIDE, 0));
        hang(at(x, nz), at(x + STRIDE, nz));
    }
    for z in (0..nz).step_by(STRIDE as usize) {
        hang(at(0, z), at(0, z + STRIDE));
        hang(at(nx, z), at(nx, z + STRIDE));
    }
    o
}

fn bands(l: &Look) -> [(f32, V3); 6] {
    [(-0.5, l.sky[2]), (0.0, l.sky[2]), (0.1, l.sky[2].mix(l.sky[1], 0.5)), (0.3, l.sky[1]), (0.7, l.sky[1].mix(l.sky[0], 0.7)), (1.571, l.sky[0])]
}

/// The colour of the sky in some direction: `e` up, and `d` towards the sun.
fn sky_at(l: &Look, e: f32, d: f32) -> V3 {
    let all = bands(l);
    let k = all.iter().position(|b| b.0 > e).unwrap_or(5).max(1);
    let ((e0, a), (e1, b)) = (all[k - 1], all[k]);
    // Warmer towards the sun when it is low.
    let low = (1.0 - l.sun.y * 2.2).max(0.0) * (1.0 - e.abs() * 1.6).max(0.0) * (d * 0.5 + 0.5).powi(3) * (1.0 - l.night) * (1.0 - l.air.cover());
    a.mix(b, ((e - e0) / (e1 - e0)).clamp(0.0, 1.0)) + v3(0.5, 0.24, 0.05) * low
}

/// The sky all round an eye. It is drawn before all else.
pub fn dome(l: &Look, eye: V3, tick: u32, right: V3, up: V3) {
    let mut o: Vec<Corner> = Vec::new();
    const N: usize = 14;
    let at = |a: f32, e: f32| eye + v3(a.cos() * e.cos(), e.sin(), a.sin() * e.cos()) * DOME;
    for b in bands(l).windows(2) {
        for k in 0..N {
            let (a0, a1) = (k as f32 * 6.2832 / N as f32, (k + 1) as f32 * 6.2832 / N as f32);
            let c = |a: f32, e: f32| plain(at(a, e), colour(sky_at(l, e, v3(a.cos(), 0.0, a.sin()).dot(l.sun.flat().unit())), 255));
            let (e0, e1) = (b[0].0, b[1].0);
            let q = [c(a0, e0), c(a1, e0), c(a1, e1), c(a0, e1)];
            o.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
    }
    d3::mesh(&o, 0, d3::UNLIT | d3::NO_FOG | d3::TWO_SIDED);
    d3::clear();
    let clear = (1.0 - l.air.cover() * 1.1).clamp(0.0, 1.0);
    if l.night > 0.05 && clear > 0.05 {
        let stars: Vec<Stamp> = (0..190).filter_map(|k| {
            let r = hash(k, 7, 0x57A2);
            let (a, y) = ((r & 1023) as f32 * 0.006136, (r >> 10 & 255) as f32 / 255.0);
            let e = (y * 0.98 + 0.06).min(1.0).asin();
            let p = at(a, e) - (at(a, e) - eye) * 0.04;
            let k = l.night * clear * (0.5 + 0.5 * ((tick as f32 * 0.03 + (r & 63) as f32).sin() * 0.3 + 0.7)) * (0.4 + (r >> 20 & 3) as f32 * 0.2);
            ((p - eye).dot(right.cross(up) * -1.0) > 0.0).then(|| Stamp::new(p.arr(), if r >> 22 & 7 == 0 { 1.5 } else { 0.9 }, colour(l.sky[0].mix(v3(1.0, 1.0, 1.0), k), 255)))
        }).collect();
        d3::shapes(&d3::CUBE, &stars, d3::UNLIT | d3::NO_FOG);
    }
    // The sun, or the moon: square, like all else.
    let mut o = Vec::new();
    let day = l.night < 0.7;
    let p = eye + l.sun * (DOME * 0.92);
    let mut card = |k: f32, rgb: u32, a: f32, soft: bool| {
        let (lu, tu) = if soft { art::soft(art::GLOW) } else { tile(AIR, 0) };
        let wide = if soft { 64.0 } else { 6.0 };
        let c = |a1: f32, b: f32| Corner::new((p + right * (a1 * k) + up * (b * k)).arr(), lu + 1.0 + (a1 * 0.5 + 0.5) * (wide - 2.0), tu + 1.0 + (0.5 - b * 0.5) * (wide - 2.0), rgb << 8 | (a.clamp(0.0, 1.0) * 255.0) as u32);
        let q = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
        o.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    };
    if day {
        let warm = mix(0xFF9040, 0xFFF4D0, (l.sun.y * 2.0).min(1.0));
        card(120.0, warm, 0.5 * clear, true);
        card(20.0, mix(warm, 0xFFFFFF, 0.4), clear, false);
    } else {
        card(70.0, 0x90A8E0, 0.35 * clear, true);
        card(15.0, 0xE4ECFA, clear, false);
    }
    d3::mesh(&o, 0, d3::UNLIT | d3::NO_FOG | d3::TWO_SIDED | d3::GHOST);
}

/// Clouds, as lumps that drift with the wind.
pub fn clouds(l: &Look, eye: V3, ahead: V3, tick: u32, seed: u32) {
    let cover = l.air.cover();
    let drift = tick as f32 * 0.06;
    let (cx, cz) = (((eye.x + drift) / CLOUD) as i32, (eye.z / CLOUD) as i32);
    let base = l.sky[1].mix(l.hills, 0.85 - 0.5 * pall(&l.air).1).mix(rgb3(pall(&l.air).0).times(l.hills), pall(&l.air).1 * 0.8);
    let mut o = Vec::new();
    for k in -15..=15 {
        for i in -15..=15i32 {
            let (x, z) = (cx + i, cz + k);
            let n = noise(v3(x as f32 * 0.21, 0.0, z as f32 * 0.27), seed as i32) * 0.7 + noise(v3(x as f32 * 0.6, 4.0, z as f32 * 0.6), seed as i32) * 0.3;
            let much = (n - (0.62 - 0.3 * cover)) * 6.0;
            if much <= 0.0 {
                continue;
            }
            let p = v3((x as f32 + 0.5) * CLOUD - drift, ALOFT, (z as f32 + 0.5) * CLOUD);
            let to = p - eye;
            if to.dot(ahead) < -CLOUD || i * i + k * k > 225 {
                continue;
            }
            // They get lost in the haze over the hills.
            let fade = (1.0 - to.flat().len() / (15.0 * CLOUD)).clamp(0.0, 1.0).sqrt();
            let behind = sky_at(l, to.unit().y.asin(), to.flat().unit().dot(l.sun.flat().unit()));
            let c = behind.mix(base * (0.92 + 0.08 * much.min(1.0)), fade * 0.88);
            o.push(Stamp::new(p.arr(), CLOUD * 0.5, colour(c, 255)));
        }
    }
    // The lower side of each is what one sees: they are flat below.
    for s in &mut o {
        s.at[1] = ALOFT + s.size;
    }
    d3::shapes(&d3::CUBE, &o, d3::UNLIT | d3::NO_FOG);
    d3::clear();
}

/// What falls and blows about. Nothing of it is kept: where each piece is goes
/// by the clock.
pub struct Fall<'a> {
    pub look: &'a Look,
    pub light: &'a Light,
    pub eye: V3,
    pub ahead: V3,
    pub tick: u32,
}

impl Fall<'_> {
    /// Where piece `k` is that moves by `v` a tick, in a box round the eye.
    fn at(&self, k: i32, v: V3, half: V3) -> V3 {
        let r = [hash(k, 1, 77), hash(k, 2, 77), hash(k, 3, 77)].map(|r| (r & 0xFFFF) as f32 / 65535.0);
        let mid = self.eye + self.ahead.flat().unit() * (half.x * 0.6);
        let t = self.tick as f32;
        let one = |r: f32, v: f32, mid: f32, half: f32| {
            let all = r * half * 2.0 + v * t;
            mid - half + (all - (mid - half)).rem_euclid(half * 2.0)
        };
        v3(one(r[0], v.x, mid.x, half.x), one(r[1], v.y, mid.y, half.y), one(r[2], v.z, mid.z, half.z))
    }

    pub fn draw(&self, soft: &mut Vec<Corner>, stamps: &mut Vec<Stamp>) {
        let w = &self.look.air;
        let (k, blow) = (w.strength, w.wind);
        if k < 0.03 {
            return;
        }
        let lit = self.look.light;
        let (l, t) = art::soft(art::GLOW);
        let mut streak = |p: V3, d: V3, wide: f32, rgba: u32| {
            let side = d.cross(p - self.eye).unit() * wide;
            let c = |a: f32, b: f32| Corner::new((p + d * a + side * b).arr(), l + 32.0, t + 32.0, rgba);
            let q = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
            soft.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        };
        let open = |p: V3| self.light.is_open(p);
        let shade = |c: u32| hue(rgb3(c).times(lit.mix(v3(1.0, 1.0, 1.0), 0.15)));
        match w.kind {
            Spell::Rain | Spell::Storm => {
                let v = v3(blow * 1.3, -4.6, 0.2);
                for i in 0..(k * 420.0) as i32 {
                    let p = self.at(i, v, v3(75.0, 60.0, 75.0));
                    if open(p) {
                        streak(p, v * 0.9, 0.09, shade(0xB8D0F0) << 8 | 120);
                    }
                }
                // And where it hits the ground.
                for i in 0..(k * 40.0) as i32 {
                    let r = hash(i, self.tick as i32 / 3, 9);
                    let (x, z) = (self.eye.x + self.ahead.x * 40.0 + (r & 127) as f32 - 64.0, self.eye.z + self.ahead.z * 40.0 + (r >> 7 & 127) as f32 - 64.0);
                    if let Some(y) = self.light.floor_at(x, z) {
                        stamps.push(Stamp::new([x, y + 0.3, z], 0.25, shade(0xD0E0F8) << 8 | 255));
                    }
                }
            }
            Spell::Snow => {
                for i in 0..(k * 420.0) as i32 {
                    let r = hash(i, 5, 3);
                    let v = v3(blow * 1.1 + 0.1 * ((r & 7) as f32 - 3.5) * 0.3, -0.42 - (r >> 4 & 7) as f32 * 0.03, 0.1);
                    let mut p = self.at(i, v, v3(80.0, 60.0, 80.0));
                    p.x += (self.tick as f32 * 0.04 + i as f32).sin() * 2.0;
                    if open(p) {
                        stamps.push(Stamp::new(p.arr(), 0.22 + (r >> 8 & 3) as f32 * 0.07, shade(0xF4F8FF) << 8 | 255));
                    }
                }
            }
            Spell::Sand => {
                let v = v3(blow * 5.5, -0.12, 0.3);
                for i in 0..(k * 300.0) as i32 {
                    let p = self.at(i, v, v3(85.0, 45.0, 85.0));
                    if open(p) {
                        streak(p, v * 0.8, 0.12, shade(0xF0CC88) << 8 | 90);
                    }
                }
            }
            Spell::Ash => {
                for i in 0..(k * 240.0) as i32 {
                    let r = hash(i, 5, 3);
                    let ember = r & 7 == 0;
                    let v = v3(blow * 0.9, if ember { 0.22 } else { -0.24 }, 0.05);
                    let mut p = self.at(i, v, v3(80.0, 55.0, 80.0));
                    p.z += (self.tick as f32 * 0.03 + i as f32).sin() * 3.0;
                    if open(p) {
                        let glow = mix(0xFF5010, 0xFFC040, (self.tick as f32 * 0.2 + i as f32).sin() * 0.5 + 0.5);
                        stamps.push(Stamp::new(p.arr(), if ember { 0.2 } else { 0.3 }, if ember { glow } else { shade(0x8A7E7C) } << 8 | 255));
                    }
                }
            }
            Spell::Motes | Spell::Heat | Spell::Clear | Spell::Cloudy | Spell::Fog => {
                // Pollen by day, and fireflies at night.
                let n = if w.kind == Spell::Motes { k * 130.0 } else { 0.0 };
                for i in 0..n as i32 {
                    let mut p = self.at(i, v3(0.03 + blow * 0.1, 0.004, 0.02), v3(70.0, 26.0, 70.0));
                    let a = self.tick as f32 * 0.02 + i as f32 * 1.7;
                    p += v3(a.sin() * 5.0, (a * 1.3).sin() * 3.0, (a * 0.7).cos() * 5.0);
                    if open(p) {
                        let blink = ((a * 3.0).sin() * 0.5 + 0.5).powi(2);
                        let (rgb, s) = if self.look.night > 0.5 { (mix(0x283818, 0xE0FF70, blink), 0.3) } else { (shade(0xFFF4C0), 0.18) };
                        stamps.push(Stamp::new(p.arr(), s, rgb << 8 | 255));
                    }
                }
            }
        }
    }
}

/// The name of a time of day.
pub fn when(t: u32) -> &'static str {
    match sky::hour(t) {
        h if h < DAWN => "NIGHT",
        h if h < 9.0 => "MORNING",
        h if h < 17.0 => "DAY",
        h if h < DUSK => "EVENING",
        _ => "NIGHT",
    }
}
