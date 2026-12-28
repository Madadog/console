//! Draws the world, who is in it, and what flies about.

use crate::art;
use crate::bodies::*;
use crate::foes::{self, *};
use crate::gen::*;
use crate::legs::{Gait, Move};
use crate::loads::MID;
use crate::maths::*;
use crate::mesh::*;
use crate::run::*;
use crate::site::*;
use crate::stuff::*;
use crate::world::*;
use amigo_sdk::d3::{Corner, Mat4, Stamp};
use crate::mesh::blend;
use amigo_sdk::*;
use std::collections::HashMap;

pub const W: i32 = 480;
pub const H: i32 = 270;
/// How much of the height is seen at a distance of 1.
const LENS: f32 = 0.82;
/// Corners after which no more chunks are begun in a tick.
const BEGIN: usize = 6000;

struct Kept {
    corners: Vec<Corner>,
    version: u32,
}

impl Kept {
    fn new(corners: Vec<Corner>) -> Kept {
        Kept { corners, version: d3::fresh() }
    }
    fn draw(&self, flags: u32) {
        if !self.corners.is_empty() {
            d3::mesh(&self.corners, self.version, flags);
        }
    }
}

struct Chip {
    p: V3,
    v: V3,
    size: f32,
    rgb: u32,
    life: f32,
    fall: f32,
}

/// Dust, smoke and light: a soft round picture that turns to the eye.
struct Puff {
    p: V3,
    v: V3,
    size: f32,
    grow: f32,
    rgb: u32,
    life: f32,
    whole: f32,
    kind: usize,
}

struct Flash {
    p: V3,
    rgb: u32,
    power: f32,
    reach: f32,
}

pub struct Scene {
    atlas: Vec<u8>,
    atlas_version: u32,
    skins: Vec<Skin>,
    /// Of each skin.
    versions: Vec<u32>,
    bodies: HashMap<u32, Kept>,
    /// What bodies are covered with, by their roots.
    peels: HashMap<u32, Peel>,
    dome: Kept,
    far: Kept,
    light: Light,
    bits: Vec<Chip>,
    puffs: Vec<Puff>,
    flashes: Vec<Flash>,
    corners: Vec<Corner>,
    soft: Vec<Corner>,
    stamps: Vec<Stamp>,
    view: Mat4,
    eye: V3,
    right: V3,
    up: V3,
    tick: u32,
    bob: f32,
    roll: f32,
    dip: f32,
    low: f32,
    lens: f32,
    rng: Rng,
    /// When each chunk was last made.
    made: Vec<u32>,
}

fn v(a: V3) -> [f32; 3] {
    a.arr()
}

fn white(k: f32) -> V3 {
    v3(k, k, k)
}

impl Scene {
    pub fn new() -> Scene {
        Scene {
            atlas: art::atlas(),
            atlas_version: d3::fresh(),
            skins: Vec::new(),
            versions: Vec::new(),
            bodies: HashMap::new(),
            peels: HashMap::new(),
            dome: Kept::new(Vec::new()),
            far: Kept::new(Vec::new()),
            light: Light { sun: V3::UP, shine: white(0.6), sky: white(0.4), gloom: white(0.2), lamps: Vec::new() },
            bits: Vec::new(),
            puffs: Vec::new(),
            flashes: Vec::new(),
            corners: Vec::new(),
            soft: Vec::new(),
            stamps: Vec::new(),
            view: Mat4::IDENTITY,
            eye: V3::ZERO,
            right: V3::ZERO,
            up: V3::UP,
            tick: 0,
            bob: 0.0,
            roll: 0.0,
            dip: 0.0,
            low: 0.0,
            lens: LENS,
            rng: Rng::new(11),
            made: Vec::new(),
        }
    }

    pub fn reset(&mut self, r: &Run) {
        let sky = PLANS[r.n].sky;
        let dark = r.n == 4;
        let horizon = rgb3(sky[1]);
        self.light = Light {
            sun: PLANS[r.n].sun.unit(),
            shine: rgb3(sky[2]) * if dark { 0.5 } else { 0.82 },
            sky: (rgb3(sky[0]) * 0.35 + horizon * 0.65) * if dark { 0.6 } else { 0.5 },
            gloom: (horizon * 0.5 + white(0.5)) * if dark { 0.2 } else { 0.24 },
            lamps: (0..CELLS).filter(|&i| r.site.world.mat[i] == LAMP).map(crate::world::place).collect(),
        };
        self.skins = (0..CHUNKS).map(|_| Skin::default()).collect();
        self.versions = (0..CHUNKS).map(|_| d3::fresh()).collect();
        self.bodies.clear();
        self.peels.clear();
        self.bits.clear();
        self.puffs.clear();
        self.flashes.clear();
        self.dome = Kept::new(dome(&PLANS[r.n], r.seed));
        self.far = Kept::new(islands(r.seed, &self.light));
        self.made = vec![0; CHUNKS];
        self.lens = LENS;
    }

    /// Makes the meshes of what has changed, and looks at the light on up to
    /// `most` sides, the nearest first.
    pub fn refresh(&mut self, r: &mut Run, most: usize) {
        // Those that broke off first, while the skins are still as they were.
        let list = &r.site.bodies.list;
        self.bodies.retain(|id, _| list.iter().any(|b| b.id == *id));
        self.peels.retain(|id, _| list.iter().any(|b| b.root == *id));
        for b in list.iter().filter(|b| !self.bodies.contains_key(&b.id)).collect::<Vec<_>>() {
            let skins = &self.skins;
            let peel = self.peels.entry(b.root).or_insert_with(|| {
                Peel::new(list.iter().filter(|o| o.root == b.root).flat_map(|o| &o.cells), skins)
            });
            self.bodies.insert(b.id, Kept::new(peel.cover(b, &self.light)));
        }
        let w = &mut r.site.world;
        // A lamp that went out leaves its light on what was round it.
        let skins = &mut self.skins;
        self.light.lamps.retain(|&c| {
            let on = w.at(c) == LAMP;
            for k in 0..if on { 0 } else { 27 } {
                let q = [c[0] + (k % 3 - 1) * 8, c[1] + (k / 3 % 3 - 1) * 8, c[2] + (k / 9 - 1) * 8];
                if inside(q) {
                    skins[chunk_of(q)].relight();
                }
            }
            on
        });
        let eye = cell(self.eye);
        let far = |k: usize| {
            let (x, z, y) = ((k % CX * 16 + 8) as i32, (k / CX % CZ * 16 + 8) as i32, (k / CX / CZ * 16 + 8) as i32);
            (x - eye[0]).pow(2) + (y - eye[1]).pow(2) + (z - eye[2]).pow(2)
        };
        // Cracks that are far away can wait a little. What went or came can't,
        // or it would be seen twice, or not at all.
        let (now, made) = (self.tick, &self.made);
        let due = |k: usize| w.dirty[k] == Dirt::Changed || w.dirty[k] == Dirt::Cracked && now > made[k] + (far(k) as f32).sqrt() as u32 * 2;
        let mut todo: Vec<usize> = (0..CHUNKS).filter(|&k| due(k)).collect();
        todo.sort_by_key(|&k| far(k));
        let mut left = most;
        let mut begun = 0;
        for k in todo {
            if self.made[k] == 0 {
                // At the start there are many, and a frame has only so long.
                if begun > BEGIN {
                    continue;
                }
                begun += 1 + self.skins[k].corners.len();
            }
            let cracked = std::mem::replace(&mut w.dirty[k], Dirt::Clean) == Dirt::Cracked;
            self.made[k] = self.tick.max(1);
            self.skins[k].renew(w, k, &self.light, &mut left);
            begun += self.skins[k].corners.len();
            self.versions[k] = d3::fresh();
            if !cracked {
                self.skins[k].relight();
            }
        }
        let mut dim: Vec<usize> = (0..CHUNKS).filter(|&k| self.skins[k].unlit()).collect();
        dim.sort_by_key(|&k| far(k));
        for k in dim {
            if left == 0 {
                break;
            }
            if self.skins[k].light(w, k, &self.light, &mut left) {
                self.versions[k] = d3::fresh();
            }
        }
    }

    pub fn tick(&mut self, r: &mut Run) {
        self.tick += 1;
        for (m, p, v) in std::mem::take(&mut r.site.crumbs) {
            if self.bits.len() > 420 || (p - self.eye).len() > 60.0 {
                continue;
            }
            for _ in 0..2 {
                let v = v + self.rng.ball() * 3.5;
                let size = self.rng.between(0.09, 0.2);
                let k = self.rng.between(0.6, 1.05);
                let p = p + self.rng.ball() * 0.4;
                self.bits.push(Chip { p, v, size, rgb: shade(of(m).rgb, k, 255) >> 8, life: 1.6, fall: GRAVITY });
            }
            if self.rng.chance(0.3) {
                self.puff(p, v * 0.2, 0.9, 1.6, blend(of(m).rgb, 0xD8D0C8, 0.5), 0.9, 3);
            }
        }
        let w = &r.site.world;
        for b in &mut self.bits {
            b.life -= DT;
            b.v.y -= b.fall * DT;
            let to = b.p + b.v * DT;
            if b.fall > 0.0 && w.solid(to) {
                b.v = v3(b.v.x * 0.5, b.v.y.abs() * 0.3, b.v.z * 0.5);
                b.life -= 0.05;
            } else {
                b.p = to;
            }
        }
        self.bits.retain(|b| b.life > 0.0);
        for p in &mut self.puffs {
            p.life -= DT;
            p.p += p.v * DT;
            p.v = p.v * 0.96;
            p.size += p.grow * DT;
        }
        self.puffs.retain(|p| p.life > 0.0);
        self.flashes.iter_mut().for_each(|f| f.power *= 0.86);
        self.flashes.retain(|f| f.power > 0.05);
        if r.me.ground {
            self.bob += r.me.v.flat().len() * DT * 1.35;
        }
        let lean = match r.legs.gait {
            Gait::Wall(n) => -n.dot(V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0)) * 0.2,
            _ => 0.0,
        };
        self.roll += (lean - self.roll) * 0.13;
        self.dip += (0.0 - self.dip) * 0.16;
        self.low += ((crate::legs::TALL - r.me.h) - self.low) * 0.25;
        let pace = r.me.speed().len();
        let wide = LENS * (1.0 + ((pace - 7.0) * 0.018).clamp(0.0, 0.2));
        self.lens += (wide - self.lens) * 0.08;
        // Fires smoke, embers rise.
        for (c, _) in &r.site.fires {
            if self.rng.chance(0.03) && self.puffs.len() < 150 {
                let p = middle(*c) + V3::UP * 0.7;
                self.puffs.push(Puff { p, v: v3(0.0, 2.2, 0.0), size: 0.5, grow: 0.9, rgb: 0x484040, life: 1.6, whole: 1.6, kind: 3 });
            }
        }
        for s in &r.shots {
            self.puffs.push(Puff { p: s.p, v: V3::ZERO, size: 0.35, grow: -0.6, rgb: 0xFF9030, life: 0.3, whole: 0.3, kind: 1 });
        }
        // What strains lets go a little dust.
        if self.tick % 4 == 0 {
            let s = &r.site.loads.sections;
            let y = self.rng.int(r.site.loads.base + 1, r.site.loads.top) as usize;
            if s[y].strain > 0.8 {
                let a = self.rng.between(0.0, 6.28);
                let p = v3(MID + a.cos() * 12.0, y as f32 + 0.5, MID + a.sin() * 12.0);
                self.puff(p, V3::ZERO, 0.5, 1.5, 0xC8C0B4, 1.2, 3);
            }
        }
    }

    fn puff(&mut self, p: V3, v: V3, size: f32, grow: f32, rgb: u32, life: f32, kind: usize) {
        if self.puffs.len() < 220 {
            let v = v + self.rng.ball() * 0.6;
            self.puffs.push(Puff { p, v, size, grow, rgb, life, whole: life, kind });
        }
    }

    fn burst(&mut self, p: V3, n: u32, rgb: u32, speed: f32, size: f32) {
        for _ in 0..n {
            let v = self.rng.ball() * speed + V3::UP * speed * 0.3;
            let size = size * self.rng.between(0.6, 1.2);
            self.bits.push(Chip { p, v, size, rgb, life: self.rng.between(0.4, 0.9), fall: GRAVITY * 0.6 });
        }
    }

    pub fn cue(&mut self, r: &Run, c: &Cue) {
        match *c {
            Cue::Stir(Stir::Blast(p, k)) => {
                self.flashes.push(Flash { p, rgb: 0xFFB060, power: 5.0, reach: k * 5.0 });
                self.puff(p, V3::ZERO, k * 1.2, 5.0, 0xFFE0A0, 0.22, 1);
                self.puff(p, V3::ZERO, k * 0.4, 22.0, 0xFFD0A0, 0.35, 2);
                for _ in 0..9 {
                    let d = self.rng.ball();
                    let rgb = if self.rng.chance(0.4) { 0xFF9040 } else { 0x605850 };
                    self.puff(p + d * k * 0.5, d * 5.0 + V3::UP, 1.4, 2.4, rgb, 1.0, 3);
                }
                self.burst(p, 18, 0xFFB040, k * 4.5, 0.12);
            }
            Cue::Stir(Stir::Thud(p, m, _)) => {
                let n = (m.cbrt() as u32).clamp(1, 9);
                for _ in 0..n {
                    let d = self.rng.ball().flat();
                    self.puff(p + d * (n as f32 * 0.4), d * 4.0, 0.7 + n as f32 * 0.12, 2.2, 0xC8C0B0, 1.1, 3);
                }
            }
            Cue::Stir(Stir::Loose(p, n)) => {
                if n > 100 {
                    // The sun gets to places it didn't before.
                    self.skins.iter_mut().for_each(Skin::relight);
                }
                for _ in 0..(n / 12).clamp(1, 14) {
                    let d = self.rng.ball() * (n as f32).cbrt() * 0.6;
                    self.puff(p + d, V3::ZERO, 1.0, 1.8, 0xD0C8BC, 1.2, 3);
                }
            }
            Cue::Stir(Stir::Gave(p)) => {
                for k in 0..36 {
                    let a = k as f32 * 0.1745;
                    let d = v3(a.cos(), 0.0, a.sin());
                    self.puff(p + d * 12.5, d * 6.0, 1.8, 3.0, 0xD8D0C4, 1.7, 3);
                }
            }
            Cue::Stir(Stir::Creak(p)) => self.puff(p, V3::ZERO, 0.4, 1.0, 0xC8C0B4, 0.8, 3),
            Cue::Did(Move::Land(v)) => self.dip = -(v * 0.035).min(0.6),
            Cue::Did(Move::Hook(p)) => self.burst(p, 5, 0xFFE8A0, 4.0, 0.06),
            Cue::Did(Move::Slide) => self.puff(r.me.p, V3::ZERO, 0.4, 1.5, 0xC8C0B4, 0.6, 3),
            Cue::Hit(p, foe) => self.burst(p, if foe { 9 } else { 5 }, if foe { 0xFFF0C0 } else { 0xD8D0C0 }, 5.0, 0.07),
            Cue::Slain(p, _) => {
                self.burst(p, 16, 0x8868A0, 6.0, 0.16);
                self.puff(p, V3::UP, 0.7, 2.0, 0xB090D0, 0.7, 3);
            }
            Cue::Crash(p) | Cue::Slam(p) => {
                self.burst(p, 12, 0xD0C0A0, 7.0, 0.14);
                self.puff(p, V3::ZERO, 1.2, 3.0, 0xD0C8B8, 1.0, 3);
            }
            Cue::Pound(p) => {
                self.puff(p, V3::ZERO, 0.6, 9.0, 0xFFF0D0, 0.35, 2);
                self.burst(p, 10, 0xE0D0B0, 6.0, 0.1);
            }
            Cue::Got(_, p) => {
                self.burst(p + V3::UP * 0.6, 14, 0xF0B840, 3.5, 0.035);
                self.flashes.push(Flash { p: p + V3::UP, rgb: 0xFFE080, power: 2.0, reach: 9.0 });
            }
            Cue::Gnaw(p) => self.burst(p, 2, 0xC0B8A8, 3.0, 0.07),
            Cue::Felled(p) => {
                for k in 0..20 {
                    let d = self.rng.ball() * 4.0;
                    self.puff(p + V3::UP * k as f32 * 0.8 + d, d * 0.3, 2.0, 2.0, 0xB8A898, 2.0, 3);
                }
            }
            _ => {}
        }
        self.bits.truncate(700);
    }

    pub fn on_screen(&self, p: V3) -> Option<(i32, i32)> {
        let c = self.view.apply(v(p));
        (c[3] > 0.3).then(|| ((W as f32 * 0.5 * (1.0 + c[0] / c[3])) as i32, (H as f32 * 0.5 * (1.0 - c[1] / c[3])) as i32))
    }

    pub fn draw(&mut self, r: &Run, yaw: f32, pitch: f32, hands: bool) {
        let plan = &PLANS[r.n];
        cls(hex(plan.sky[1]));
        let j = r.jolt;
        let t = self.tick as f32;
        let shake = |a: f32, b: f32| ((t * a).sin() + (t * b).sin()) * j;
        let dead = if let Phase::Dead(t) = r.phase { (t as f32 / 40.0).min(1.0) } else { 0.0 };
        let bob = if r.me.ground { (self.bob * 3.1).sin().abs() * 0.05 } else { 0.0 };
        self.eye = r.me.p + V3::UP * (crate::legs::TALL - 0.14 - self.low + self.dip * 0.6 + bob - dead * 1.2) + v3(shake(1.9, 2.7), shake(2.3, 3.1), shake(2.1, 1.7)) * 0.045;
        // Climbing, the look goes to the ledge a little.
        let pitch = pitch + self.dip * 0.2 + shake(1.7, 2.9) * 0.012;
        let yaw = yaw + shake(2.2, 1.3) * 0.009;
        let roll = self.roll + dead * 0.5 + shake(1.1, 1.6) * 0.008;
        let look = Mat4::turn_z(-roll).then_first(&Mat4::eye(v(self.eye), yaw, pitch));
        let lens = Mat4::perspective(self.lens, W as f32 / H as f32, 0.08, 520.0);
        self.view = lens.then_first(&look);
        self.right = V3::looking(yaw + std::f32::consts::FRAC_PI_2, 0.0);
        self.up = self.right.cross(V3::looking(yaw, pitch));
        d3::image(&Image::new(&self.atlas, 32, art::SIDE as i32, art::SIDE as i32), self.atlas_version);
        d3::view(&self.view);
        d3::ambient(0xFFFFFF, 0xFFFFFF);
        d3::model(&Mat4::translate(v(self.eye)));
        self.dome.draw(d3::UNLIT | d3::NO_FOG);
        self.sky(plan, r.n == 4);
        d3::clear();
        d3::fog(plan.sky[1], 60.0, 420.0);
        d3::model(&Mat4::IDENTITY);
        self.lights(r);
        let ahead = V3::looking(yaw, pitch);
        // The four sides of what is seen, each facing in.
        let row = |i: usize| v3(self.view.0[i], self.view.0[4 + i], self.view.0[8 + i]);
        let edges = [row(3) + row(0), row(3) - row(0), row(3) + row(1), row(3) - row(1)].map(V3::unit);
        let seen = |mid: V3, r: f32| {
            let to = mid - self.eye;
            to.dot(ahead) > -r && edges.iter().all(|e| to.dot(*e) > -r)
        };
        // The nearest first, as they hide much of the others.
        let mut near: Vec<(f32, usize)> = (0..CHUNKS)
            .filter(|&k| !self.skins[k].corners.is_empty())
            .map(|k| (v3((k % CX * 16) as f32 + 8.0, (k / CX / CZ * 16) as f32 + 8.0, (k / CX % CZ * 16) as f32 + 8.0), k))
            .filter(|&(mid, _)| seen(mid, 13.9))
            .map(|(mid, k)| ((mid - self.eye).len2(), k))
            .collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (_, k) in near {
            d3::mesh(&self.skins[k].corners, self.versions[k], 0);
        }
        for b in &r.site.bodies.list {
            let Some(m) = self.bodies.get(&b.id) else { continue };
            if !seen(b.pos, b.radius) {
                continue;
            }
            let c = b.rot.0;
            d3::model(&Mat4::basis(v(c[0]), v(c[1]), v(c[2]), v(b.pos - b.rot.apply(b.com))));
            m.draw(0);
        }
        d3::model(&Mat4::IDENTITY);
        self.far.draw(0);
        self.folk(r);
        self.little(r);
        self.see_through(r);
        if hands {
            self.hands(r);
        }
    }

    fn lights(&mut self, r: &Run) {
        // A little light of one's own, so that no corner is all dark.
        d3::light(0, v(self.eye), 13.0, 0xFFE0B0, 0.8);
        let mut all: Vec<(f32, V3, u32, f32, f32)> = Vec::new();
        for f in &self.flashes {
            all.push(((f.p - self.eye).len(), f.p, f.rgb, f.power, f.reach));
        }
        for k in r.kegs.iter().filter(|k| k.fuse.is_some()) {
            all.push(((k.p - self.eye).len(), k.p + V3::UP * 0.7, 0xFFC060, 1.2 + (self.tick as f32 * 0.9).sin() * 0.5, 6.0));
        }
        for (i, (c, _)) in r.site.fires.iter().enumerate().filter(|(i, _)| i % 4 == 0) {
            let p = middle(*c) + V3::UP * 0.8;
            all.push(((p - self.eye).len() + 3.0, p, 0xFF8030, 1.5 + (self.tick as f32 * 0.31 + i as f32).sin() * 0.3, 8.0));
        }
        for s in &r.shots {
            all.push(((s.p - self.eye).len(), s.p, 0xFF9040, 1.4, 7.0));
        }
        for s in &r.stars {
            all.push((0.0, s.to - s.way * (s.t as f32 * 0.7), 0xFFC090, 2.5, 30.0));
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (i, l) in all.iter().take(d3::LIGHTS as usize - 1).enumerate() {
            d3::light(i as i32 + 1, v(l.1), l.4, l.2, l.3);
        }
    }

    /// A picture that turns to the eye. `at` is its left top in the atlas.
    fn card(out: &mut Vec<Corner>, p: V3, r: V3, u: V3, (l, t): (f32, f32), wide: f32, rgba: u32) {
        let c = |a: f32, b: f32| Corner::new(v(p + r * a + u * b), l + 0.05 + (a * 0.5 + 0.5) * (wide - 0.1), t + 0.05 + (0.5 - b * 0.5) * (wide - 0.1), rgba);
        let q = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
        out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    }

    fn show(corners: &[Corner], flags: u32) {
        // Out of the atlas, which is the image of this frame. It has a version,
        // so that nobody has to look whether it is still the same.
        if !corners.is_empty() {
            d3::mesh(corners, 0, flags);
        }
    }

    /// The sun, and clouds that drift.
    fn sky(&mut self, plan: &Plan, night: bool) {
        self.soft.clear();
        let sun = plan.sun.unit();
        let (a, b) = {
            let a = V3::UP.cross(sun).unit();
            (a, sun.cross(a))
        };
        // Seen from the middle, so that right is the other way about.
        let glow = |o: &mut Vec<Corner>, k: f32, rgba: u32| Scene::card(o, sun * 300.0, -a * k, b * k, art::soft(1), 64.0, rgba);
        glow(&mut self.soft, if night { 40.0 } else { 120.0 }, shade(plan.sky[2], 1.0, 150));
        glow(&mut self.soft, if night { 17.0 } else { 34.0 }, 0xFFFFFFFF);
        glow(&mut self.soft, if night { 14.0 } else { 26.0 }, 0xFFFFFFFF);
        let turn = self.tick as f32 * 0.00012;
        for i in 0..26 {
            let h = |s: i32| (hash(i, s, plan.storeys) & 0xFFFF) as f32 / 65535.0;
            let a = h(1) * 6.283 + turn * (1.0 + h(2));
            let up = if i < 13 { 0.08 + h(3) * 0.5 } else { -0.12 - h(3) * 0.75 };
            let d = v3(a.cos(), up, a.sin()).unit();
            let r = V3::UP.cross(d).unit();
            let u = d.cross(r);
            let k = 34.0 + h(4) * 60.0;
            let c = shade(blend(plan.sky[1], 0xFFFFFF, if night { 0.12 } else { 0.7 }), 1.0, 200);
            Scene::card(&mut self.soft, d * 280.0, -r * k, u * (k * 0.42), art::soft(0), 64.0, c);
        }
        Scene::show(&self.soft, d3::UNLIT | d3::NO_FOG | d3::GHOST);
    }

    fn folk(&mut self, r: &Run) {
        let mut o = std::mem::take(&mut self.corners);
        o.clear();
        for f in &r.foes {
            if (f.a.p - self.eye).len() < 60.0 {
                foe(&mut o, f, self.tick);
            }
        }
        wrecker(&mut o, &r.wrecker, self.tick);
        for (p, open) in &r.chests {
            let s = Stand::facing(*p, p.x);
            boxed(&mut o, &s, v3(-0.45, 0.0, -0.3), v3(0.45, 0.45, 0.3), art::CHEST, art::CHEST, white(1.0));
            let lid = s.joint(v3(0.0, 0.45, 0.3), if *open { 1.9 } else { 0.0 });
            boxed(&mut o, &lid, v3(-0.45, 0.0, -0.6), v3(0.45, 0.22, 0.0), art::CHEST, art::CHEST, white(1.0));
        }
        for k in &r.kegs {
            let turn = Stand::facing(k.p, k.p.x + k.p.z);
            let hot = k.fuse.is_some_and(|f| f % 16 < 8 || f < 40 && f % 6 < 3);
            let c = if hot { v3(1.6, 1.2, 1.0) } else { white(1.0) };
            boxed(&mut o, &turn, v3(-0.34, -0.45, -0.34), v3(0.34, 0.45, 0.34), 26, 26, c);
            boxed(&mut o, &turn, v3(-0.05, 0.45, -0.05), v3(0.05, 0.62, 0.05), art::HOT, art::HOT, white(1.0));
        }
        for b in &r.thrown {
            let s = Stand::facing(b.p, b.t as f32 * 0.3).joint(V3::ZERO, b.t as f32 * 0.25);
            let c = if b.t % 12 < 6 { v3(1.8, 0.7, 0.5) } else { white(0.5) };
            boxed(&mut o, &s, white(-0.17), white(0.17), 22, 22, c);
        }
        boat(&mut o, r, self.tick);
        if let Some(at) = r.legs.hooked(&r.site) {
            let hand = self.eye - self.right * 0.28 - V3::UP * 0.32 + V3::looking(r.yaw, r.pitch) * 0.45;
            let to = at - hand;
            let l = to.len();
            let s = Stand::facing(hand, to.yaw()).joint(V3::ZERO, to.y.atan2(to.flat().len()));
            boxed(&mut o, &s, v3(-0.022, -0.022, -l), v3(0.022, 0.022, 0.0), 23, 23, v3(1.4, 1.2, 0.8));
            boxed(&mut o, &s, v3(-0.1, -0.1, -l - 0.05), v3(0.1, 0.1, -l + 0.15), 22, 22, white(1.0));
        }
        for s in &r.stars {
            let p = s.to - s.way * (s.t as f32 * 0.7);
            let st = Stand::facing(p, self.tick as f32 * 0.1).joint(V3::ZERO, self.tick as f32 * 0.13);
            boxed(&mut o, &st, white(-0.8), white(0.8), art::HOT, art::HOT, white(1.5));
        }
        Scene::show(&o, 0);
        self.corners = o;
    }

    fn little(&mut self, r: &Run) {
        self.stamps.clear();
        for b in &self.bits {
            self.stamps.push(Stamp::new(v(b.p), b.size * (b.life * 2.5).min(1.0), shade(b.rgb, 0.95, 255)));
        }
        for s in &r.shots {
            self.stamps.push(Stamp::new(v(s.p), 0.17, 0xFFC060FF));
        }
        d3::shapes(&d3::CUBE, &self.stamps, 0);
    }

    fn see_through(&mut self, r: &Run) {
        let mut o = std::mem::take(&mut self.soft);
        o.clear();
        let (right, up) = (self.right, self.up);
        for (i, (c, left)) in r.site.fires.iter().enumerate() {
            let k = (*left as f32 / 60.0).min(1.0) * 0.75;
            let frame = (self.tick / 5 + i as u32) % 4;
            for (a, b) in [(0.0, 0.62), (0.45, 0.2), (-0.45, 0.2)] {
                let p = middle(*c) + right * a + V3::UP * b - V3::looking(r.yaw, 0.0) * 0.3;
                Scene::card(&mut o, p, right * k, V3::UP * k, art::place(art::FLAME[(frame as usize + (a * 2.5) as usize) % 4], 0), 16.0, !0);
            }
        }
        // Where a star will hit.
        for s in &r.stars {
            let k = 1.0 - s.t as f32 / STAR as f32;
            let p = s.to - s.way * 0.3;
            let size = 5.0 - k * 2.0;
            let a = (90.0 + 120.0 * k) as u32;
            Scene::card(&mut o, p, v3(size, 0.0, 0.0), v3(0.0, 0.0, -size), art::soft(2), 64.0, 0xFF603000 | a);
            let fire = s.to - s.way * (s.t as f32 * 0.7);
            for i in 0..6 {
                let k = 2.4 - i as f32 * 0.3;
                Scene::card(&mut o, fire - s.way * (i as f32 * 1.7), right * k, up * k, art::soft(1), 64.0, 0xFFA04000 | (200 - i * 30));
            }
        }
        // Where the wrecker is about to strike, for whoever is close by.
        if r.wrecker.act == Swing::Raise {
            let k = r.wrecker.t as f32 / foes::RAISE as f32;
            let s = 3.6 - k * 1.2;
            Scene::card(&mut o, r.wrecker.aim, right * s, up * s, art::soft(2), 64.0, 0xFF402000 | (60.0 + 160.0 * k) as u32);
        }
        for (p, open) in &r.chests {
            if !open {
                let k = 0.9 + (self.tick as f32 * 0.07 + p.x).sin() * 0.15;
                Scene::card(&mut o, *p + V3::UP * 0.5, right * k, up * k, art::soft(1), 64.0, 0xFFE08058);
            }
        }
        let k = 2.2 + (self.tick as f32 * 0.05).sin() * 0.3;
        Scene::card(&mut o, r.boat + V3::UP * 5.0, right * k, up * k, art::soft(1), 64.0, 0xFFE8A0C0);
        let mut far: Vec<(f32, &Puff)> = self.puffs.iter().map(|p| ((p.p - self.eye).len2(), p)).collect();
        far.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (d, p) in far {
            if d < 0.8 {
                continue;
            }
            let k = (p.life / p.whole).min(1.0);
            let a = (k * if p.kind == 3 { 170.0 } else { 235.0 }) as u32;
            let s = p.size.max(0.05);
            Scene::card(&mut o, p.p, right * s, up * s, art::soft(p.kind), 64.0, shade(p.rgb, 1.0, a));
        }
        Scene::show(&o, d3::UNLIT | d3::GHOST | d3::TWO_SIDED);
        self.soft = o;
    }

    /// The mallet, and the hand with the hook.
    fn hands(&mut self, r: &Run) {
        d3::clear();
        d3::view(&Mat4::perspective(0.72, W as f32 / H as f32, 0.05, 20.0));
        d3::fog(0, 0.0, 0.0);
        for i in 0..d3::LIGHTS {
            d3::light(i, [0.0; 3], 0.0, 0, 0.0);
        }
        let mut o = std::mem::take(&mut self.corners);
        o.clear();
        // Darker where the eye is in the dark.
        let open = r.site.world.cast(self.eye, V3::UP, 20.0).is_none() as u32 as f32;
        let k = 0.75 + 0.3 * open;
        let run = if r.me.ground { (r.me.v.len() / 7.0).min(1.0) } else { 0.2 };
        let sway = v3((self.bob * 3.1).sin() * 0.03 * run, -((self.bob * 6.2).cos() * 0.02 + 0.02) * run + self.dip * 0.2, 0.0);
        let t = r.swing as f32 / STROKE as f32;
        // Back, over, and to rest again.
        let swing = if r.pound { 1.75 } else if r.swing == 0 { 0.0 } else if t < 0.28 { -0.5 + t * 7.0 } else { 1.5 * (1.0 - (t - 0.28) / 0.72).powi(2) };
        let climb = if let Gait::Climb(_, _, k) = r.legs.gait { (k * 3.14).sin() } else { 0.0 };
        let s = Stand { at: v3(0.5 - swing * 0.2, -0.56 + climb * 0.25, -0.86) + sway, turn: M3::ONE }.tilt(V3::ZERO, 0.18 - swing * 0.12).joint(V3::ZERO, -0.35 - swing * 0.85 + climb * 0.4);
        boxed(&mut o, &s, v3(-0.025, -0.2, -0.025), v3(0.025, 0.52, 0.025), 19, 19, white(k));
        boxed(&mut o, &s, v3(-0.08, 0.42, -0.17), v3(0.08, 0.6, 0.17), 22, 22, white(k * 1.1));
        boxed(&mut o, &s, v3(-0.09, 0.45, -0.2), v3(0.09, 0.57, -0.15), 29, 29, white(k));
        boxed(&mut o, &s, v3(-0.045, -0.1, -0.05), v3(0.045, 0.04, 0.05), art::LEATHER, art::LEATHER, v3(0.9, 0.62, 0.48) * k);
        let gliding = r.legs.gait == Gait::Glide;
        let up = if r.legs.rope.is_some() { 0.16 } else { 0.0 } + climb * 0.3;
        let s = Stand { at: v3(-0.5, -0.56 + up, -0.8) - sway, turn: M3::ONE }.tilt(V3::ZERO, -0.12);
        boxed(&mut o, &s, v3(-0.06, -0.12, -0.12), v3(0.06, 0.02, 0.2), art::LEATHER, art::LEATHER, v3(0.45, 0.42, 0.6) * k);
        boxed(&mut o, &s, v3(-0.045, 0.02, -0.2), v3(0.045, 0.09, 0.08), 22, 22, white(k));
        if r.legs.rope.is_none() {
            boxed(&mut o, &s, v3(-0.02, 0.035, -0.3), v3(0.02, 0.075, -0.2), 29, 29, white(k));
        }
        if gliding {
            let f = (self.tick as f32 * 0.5).sin() * 0.02;
            for x in [-1.0f32, 1.0] {
                let s = Stand { at: v3(0.62 * x, 0.42 + f, -0.75), turn: M3::ONE }.tilt(V3::ZERO, x * 0.35);
                boxed(&mut o, &s, v3(-0.45, 0.0, -0.4), v3(0.45, 0.02, 0.3), 32, 32, white(k));
            }
        }
        d3::model(&Mat4::IDENTITY);
        d3::ambient(0xFFFFFF, 0xFFFFFF);
        Scene::show(&o, d3::NO_FOG);
        self.corners = o;
    }
}

fn foe(o: &mut Vec<Corner>, f: &Foe, tick: u32) {
    let hit = if f.flash > 0 { 1.8 } else { 1.0 };
    let s = Stand::facing(f.a.p, f.yaw);
    let step = (f.stride * 4.2).sin();
    match f.kind {
        Kind::Gnawer => {
            let c = v3(0.62, 0.5, 0.66) * hit;
            let bite = if matches!(f.act, Act::Work(_)) { (tick as f32 * 0.6).sin() * 0.12 } else { 0.0 };
            boxed(o, &s, v3(-0.27, 0.18, -0.3), v3(0.27, 0.6, 0.45), art::FUR, art::FUR, c);
            let head = s.joint(v3(0.0, 0.42, -0.3), bite);
            boxed(o, &head, v3(-0.22, -0.2, -0.36), v3(0.22, 0.18, 0.0), art::FUR, art::FACE, v3(0.9, 0.75, 0.9) * hit);
            boxed(o, &head, v3(-0.1, -0.32, -0.38), v3(0.1, -0.14, -0.3), art::WHITE, art::WHITE, v3(1.0, 0.95, 0.7));
            for (x, z, k) in [(-0.2, -0.2, step), (0.2, -0.2, -step), (-0.2, 0.32, -step), (0.2, 0.32, step)] {
                boxed(o, &s.joint(v3(x, 0.22, z), k * 0.6), v3(-0.06, -0.22, -0.06), v3(0.06, 0.0, 0.06), art::FUR, art::FUR, c * 0.7);
            }
            boxed(o, &s.joint(v3(0.0, 0.4, 0.45), 0.4 + step * 0.2), v3(-0.04, -0.04, 0.0), v3(0.04, 0.04, 0.5), art::LEATHER, art::LEATHER, c);
        }
        Kind::Sapper => {
            let c = v3(0.55, 0.72, 0.5) * hit;
            for (x, k) in [(-0.13, step), (0.13, -step)] {
                boxed(o, &s.joint(v3(x, 0.55, 0.0), k * 0.7), v3(-0.09, -0.55, -0.1), v3(0.09, 0.0, 0.1), art::LEATHER, art::LEATHER, v3(0.5, 0.4, 0.32) * hit);
            }
            boxed(o, &s, v3(-0.24, 0.5, -0.15), v3(0.24, 1.05, 0.17), 32, 32, v3(0.8, 0.9, 0.7) * hit);
            let head = s.joint(v3(0.0, 1.05, 0.0), 0.0);
            boxed(o, &head, v3(-0.17, 0.0, -0.2), v3(0.17, 0.32, 0.14), art::LEATHER, art::FACE, c * 1.3);
            boxed(o, &head, v3(-0.21, 0.24, -0.24), v3(0.21, 0.42, 0.18), 22, 22, white(0.9 * hit));
            let up = if matches!(f.act, Act::Work(_)) { 1.4 } else { step * 0.5 };
            for x in [-0.3, 0.3] {
                boxed(o, &s.joint(v3(x, 1.0, 0.0), up * if x < 0.0 { -1.0f32 } else { 1.0 }.max(up)), v3(-0.07, -0.5, -0.07), v3(0.07, 0.0, 0.07), art::LEATHER, art::LEATHER, c);
            }
            if f.laden {
                boxed(o, &s, v3(-0.27, 0.5, 0.18), v3(0.27, 1.15, 0.68), 26, 26, white(1.0));
            }
        }
        Kind::Ram => {
            let wind = f.act == Act::Wind;
            let c = if wind && tick % 10 < 5 { v3(1.5, 0.7, 0.6) } else { v3(0.72, 0.6, 0.52) * hit };
            boxed(o, &s, v3(-0.55, 0.55, -0.6), v3(0.55, 1.5, 0.85), art::FUR, art::FUR, c);
            let head = s.joint(v3(0.0, 1.15, -0.6), if wind || matches!(f.act, Act::Charge(_)) { -0.5 } else { 0.0 });
            boxed(o, &head, v3(-0.33, -0.35, -0.55), v3(0.33, 0.35, 0.05), art::FUR, art::FACE, c * 1.15);
            boxed(o, &head, v3(-0.42, 0.1, -0.72), v3(0.42, 0.42, -0.35), 22, 22, white(1.1 * hit));
            for x in [-1.0f32, 1.0] {
                boxed(o, &head.tilt(v3(0.42 * x, 0.2, -0.3), x * 0.4), v3(-0.12, -0.12, -0.5), v3(0.12, 0.12, 0.12), art::WHITE, art::WHITE, v3(0.9, 0.84, 0.7));
            }
            for (x, z, k) in [(-0.38, -0.4, step), (0.38, -0.4, -step), (-0.38, 0.6, -step), (0.38, 0.6, step)] {
                boxed(o, &s.joint(v3(x, 0.65, z), k * 0.6), v3(-0.14, -0.65, -0.14), v3(0.14, 0.0, 0.14), art::FUR, art::FUR, c * 0.65);
            }
        }
        Kind::Kite => {
            let c = v3(0.62, 0.5, 0.72) * hit;
            let flap = (tick as f32 * 0.24 + f.a.r).sin();
            boxed(o, &s, v3(-0.18, 0.2, -0.45), v3(0.18, 0.55, 0.5), art::FUR, art::FUR, c);
            boxed(o, &s, v3(-0.15, 0.4, -0.75), v3(0.15, 0.68, -0.4), art::FUR, art::FACE, c * 1.3);
            for x in [-1.0f32, 1.0] {
                let wing = s.tilt(v3(0.15 * x, 0.5, 0.0), x * flap * 0.6);
                let (a, b) = if x < 0.0 { (-1.5, 0.0) } else { (0.0, 1.5) };
                boxed(o, &wing, v3(a, -0.03, -0.35), v3(b, 0.03, 0.4), art::WING, art::WING, c * 1.2);
            }
            if f.act == Act::Wind {
                boxed(o, &s, v3(-0.16, -0.15, -0.16), v3(0.16, 0.17, 0.16), art::HOT, art::HOT, white(1.5));
            }
        }
    }
}

fn wrecker(o: &mut Vec<Corner>, g: &Wrecker, tick: u32) {
    let lift = g.act == Swing::Raise;
    let hit = if g.flash > 0 { 1.5 } else { 0.95 };
    let c = white(hit);
    let fall = if g.act == Swing::Fall { (g.t as f32 * 0.006).min(0.9) } else { 0.0 };
    let breathe = (tick as f32 * 0.03).sin() * 0.1;
    // It leans into the blow, and walks sideways round the tower.
    let k = g.t as f32 / RAISE as f32;
    let arm = match g.act {
        Swing::Raise => 0.4 + 2.5 * (k * 1.5).min(1.0) - if k > 0.86 { (k - 0.86) * 12.0 } else { 0.0 },
        Swing::Hit => 1.25 - g.t as f32 * 0.02,
        _ => 0.35,
    };
    let s = Stand::facing(g.at(), g.yaw()).joint(V3::ZERO, -fall);
    let step = g.stride.sin();
    for (x, k) in [(-1.5f32, step), (1.5, -step)] {
        let leg = s.tilt(v3(x, 5.6 + k * 0.35, 0.0), k * 0.16);
        boxed(o, &leg, v3(-0.95, -5.7, -1.0), v3(0.95, 0.0, 1.0), art::GOLEM, art::GOLEM, c * 0.85);
        boxed(o, &leg, v3(-1.25, -5.95 + k * 0.0, -1.7), v3(1.25, -4.7, 1.2), art::GOLEM, art::GOLEM, c * 0.7);
    }
    let trunk = s.joint(v3(0.0, 5.4, 0.0), if lift { k * 0.12 } else { -0.1 });
    boxed(o, &trunk, v3(-2.2, 0.0, -1.4), v3(2.2, 3.4, 1.4), art::GOLEM, art::GOLEM, c * 0.9);
    boxed(o, &trunk, v3(-3.0, 3.2, -1.9), v3(3.0, 8.0 + breathe, 1.9), art::GOLEM, art::GOLEM, c);
    boxed(o, &trunk, v3(-0.9, 4.4, -2.05), v3(0.9, 6.2, -1.8), art::HOT, art::HOT, white(1.3 + breathe));
    let head = trunk.joint(v3(0.0, 8.0 + breathe, -0.4), -0.15);
    boxed(o, &head, v3(-1.3, 0.0, -1.5), v3(1.3, 2.3, 1.1), art::GOLEM, art::GOLEM, c * 1.1);
    for x in [-0.65, 0.65] {
        boxed(o, &head, v3(x - 0.3, 1.1, -1.62), v3(x + 0.3, 1.6, -1.4), art::EYE, art::EYE, white(1.5));
    }
    for (x, a) in [(3.7f32, arm), (-3.7, 0.35 - step * 0.2)] {
        let upper = trunk.joint(v3(x, 7.2, 0.0), a);
        boxed(o, &upper, v3(-0.8, -4.2, -0.8), v3(0.8, 0.6, 0.8), art::GOLEM, art::GOLEM, c * 0.9);
        let lower = upper.joint(v3(0.0, -4.0, 0.0), 0.35);
        boxed(o, &lower, v3(-1.0, -3.8, -1.0), v3(1.0, 0.0, 1.0), art::GOLEM, art::GOLEM, c);
        if x > 0.0 {
            // A pier of some other tower, for a club.
            boxed(o, &lower, v3(-0.7, -4.4, -4.5), v3(0.7, -3.0, 2.0), 19, 19, c);
            boxed(o, &lower, v3(-1.6, -5.3, -7.6), v3(1.6, -2.1, -4.2), 22, 22, c * 0.95);
        }
    }
}

fn boat(o: &mut Vec<Corner>, r: &Run, tick: u32) {
    let g = crate::shapes::WAYS[r.gate];
    let out = v3(g[0] as f32, 0.0, g[1] as f32);
    let bob = (tick as f32 * 0.03).sin() * 0.12;
    let s = Stand::facing(r.boat + V3::UP * (bob - 0.5), out.yaw() + 1.5708);
    let c = white(1.0);
    boxed(o, &s, v3(-1.3, -0.3, -2.6), v3(1.3, 0.1, 2.6), 17, 17, c);
    for x in [-1.0f32, 1.0] {
        boxed(o, &s, v3(1.3 * x - 0.1, 0.0, -2.6), v3(1.3 * x + 0.1, 0.8, 2.6), 17, 17, c);
    }
    boxed(o, &s, v3(-1.0, -0.2, -3.5), v3(1.0, 0.95, -2.5), 17, 17, c);
    boxed(o, &s, v3(-1.1, -0.2, 2.5), v3(1.1, 1.0, 3.0), 17, 17, c);
    boxed(o, &s, v3(-0.09, 0.0, 0.9), v3(0.09, 5.4, 1.08), 19, 19, c);
    let k = (tick as f32 * 0.04).sin() * 0.08;
    let sail = s.joint(v3(0.0, 5.2, 0.85), 0.12 + k);
    boxed(o, &sail, v3(-1.6, -3.3, -0.05), v3(1.6, 0.0, 0.05), art::SAIL, art::SAIL, white(1.1));
    // What keeps it up.
    for z in [-1.8, 1.9] {
        boxed(o, &s, v3(-1.9, -0.9, z - 0.35), v3(1.9, -0.35, z + 0.35), 29, 29, white(1.1));
    }
}

/// The sky as a bowl about the eye: colours in rings.
fn dome(plan: &Plan, _seed: u64) -> Vec<Corner> {
    let [top, side, _] = plan.sky;
    let below = blend(side, 0xFFFFFF, if plan.storeys == 9 { 0.05 } else { 0.35 });
    let rings = [(-1.57f32, below), (-0.5, below), (-0.12, blend(side, below, 0.6)), (0.0, side), (0.14, blend(side, top, 0.25)), (0.45, blend(side, top, 0.7)), (1.0, top), (1.57, blend(top, 0, 0.12))];
    let mut o = Vec::new();
    const N: usize = 24;
    let p = |a: f32, k: usize| {
        let b = k as f32 / N as f32 * std::f32::consts::TAU;
        v(v3(a.cos() * b.cos(), a.sin(), a.cos() * b.sin()) * 400.0)
    };
    let (l, t) = art::place(art::WHITE, 0);
    for w in rings.windows(2) {
        for k in 0..N {
            let c = |a: (f32, u32), k: usize| Corner::new(p(a.0, k), l + 8.0, t + 8.0, shade(a.1, 1.0, 255));
            // Seen from inside.
            let q = [c(w[0], k), c(w[0], k + 1), c(w[1], k + 1), c(w[1], k)];
            o.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
    }
    o
}

/// Other islands a long way off, each with what is left of its tower.
fn islands(seed: u64, light: &Light) -> Vec<Corner> {
    let mut r = Rng::new(seed ^ 77);
    let mut o = Vec::new();
    for i in 0..9 {
        let a = i as f32 * 0.7 + r.between(-0.2, 0.2);
        let d = r.between(130.0, 260.0);
        let k = r.between(9.0, 22.0);
        let at = v3(MID + a.cos() * d, r.between(-50.0, 70.0), MID + a.sin() * d);
        let s = Stand::facing(at, r.between(0.0, 6.0));
        let c = light.sky + light.shine * 0.5 + light.gloom;
        for (y, w) in [(0.0, 1.0f32), (-0.3, 0.82), (-0.62, 0.55), (-0.95, 0.28)] {
            boxed(&mut o, &s, v3(-w, y - 0.36, -w * 0.9) * k, v3(w, y, w * 0.9) * k, 2, 2, c);
        }
        boxed(&mut o, &s, v3(-1.02, 0.0, -0.92) * k, v3(1.02, 0.05, 0.92) * k, 4, 4, c);
        let high = r.between(0.6, 2.6) * k;
        let lean = s.tilt(V3::ZERO, r.between(-0.12, 0.12));
        let w = k * 0.32;
        boxed(&mut o, &lean, v3(-w, 0.0, -w), v3(w, high, w), 7, 7, c);
        if r.chance(0.5) {
            boxed(&mut o, &lean, v3(-w, high, -w), v3(0.0, high + k * 0.3, w), 7, 7, c);
        }
    }
    o
}
