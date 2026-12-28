//! Draws the world as the player sees it.

use crate::cells::*;
use crate::foes::{Act, Kind};
use crate::maths::*;
use crate::mesh::{self, blend, shade, Chunk};
use crate::models::{self, Model};
use crate::run::*;
use crate::stuff::*;
use amigo_sdk::d3::{self, Mat4, Stamp};
use amigo_sdk::{cls, hex};
use std::collections::HashMap;

pub const W: i32 = 480;
pub const H: i32 = 270;
/// How much is seen above the middle, a step away.
const TALL: f32 = 0.7;

/// A bit of something that flies off.
#[derive(Clone, Copy)]
pub struct Spark {
    pub p: V3,
    pub v: V3,
    pub size: f32,
    pub rgb: u32,
    pub life: f32,
    pub fall: f32,
    pub glow: bool,
}

/// A word that floats up.
pub struct Word {
    pub p: V3,
    pub text: String,
    pub rgb: u32,
    pub age: u32,
}

/// A light that goes out by itself.
pub struct Flash {
    pub p: V3,
    pub rgb: u32,
    pub power: f32,
    pub reach: f32,
}

const SPARKS: usize = 300;

pub struct Scene {
    chunks: Vec<Chunk>,
    bodies: HashMap<u32, Vec<Stamp>>,
    pub sparks: Vec<Spark>,
    pub words: Vec<Word>,
    pub flashes: Vec<Flash>,
    model: Model,
    stamps: Vec<Stamp>,
    order: Vec<(u32, usize)>,
    pub view: Mat4,
    pub eye: V3,
    /// The eye follows the feet over bumps more gently.
    high: f32,
    bob: f32,
    tick: u32,
    rng: Rng,
}

fn turn(yaw: f32, at: V3) -> Mat4 {
    let (s, c) = (yaw.sin(), yaw.cos());
    Mat4::basis([c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c], at.arr())
}

impl Scene {
    pub fn new() -> Scene {
        Scene {
            chunks: (0..CHUNKS).map(|_| Chunk::default()).collect(),
            bodies: HashMap::new(),
            sparks: Vec::new(),
            words: Vec::new(),
            flashes: Vec::new(),
            model: Model::default(),
            stamps: Vec::new(),
            order: Vec::new(),
            view: Mat4::IDENTITY,
            eye: V3::ZERO,
            high: 0.0,
            bob: 0.0,
            tick: 0,
            rng: Rng::new(7),
        }
    }

    /// For another floor.
    pub fn reset(&mut self, r: &Run) {
        self.bodies.clear();
        self.sparks.clear();
        self.words.clear();
        self.flashes.clear();
        self.high = r.me.p.y;
        for c in &mut self.chunks {
            *c = Chunk::default();
        }
    }

    pub fn spark(&mut self, s: Spark) {
        if self.sparks.len() < SPARKS {
            self.sparks.push(s);
        } else {
            let k = self.rng.int(0, SPARKS as i32) as usize;
            self.sparks[k] = s;
        }
    }

    /// Bits of a colour all around a place.
    pub fn burst(&mut self, p: V3, n: u32, rgb: u32, speed: f32, size: f32, glow: bool) {
        for _ in 0..n {
            let d = self.rng.ball();
            let k = self.rng.between(0.7, 1.2);
            let s = Spark {
                p: p + d * 0.8,
                v: d * speed + v3(0.0, speed * 0.4, 0.0),
                size: size * self.rng.between(0.5, 1.2),
                rgb: shade(rgb, k, 0) >> 8,
                life: self.rng.between(0.5, 1.3),
                fall: if glow { 10.0 } else { 40.0 },
                glow,
            };
            self.spark(s);
        }
    }

    pub fn flash(&mut self, p: V3, rgb: u32, power: f32, reach: f32) {
        if self.flashes.len() < 8 {
            self.flashes.push(Flash { p, rgb, power, reach });
        }
    }

    pub fn word(&mut self, p: V3, text: String, rgb: u32) {
        if self.words.len() > 14 {
            self.words.remove(0);
        }
        self.words.push(Word { p, text, rgb, age: 0 });
    }

    /// Moves what is only for show.
    pub fn tick(&mut self, r: &Run) {
        self.tick += 1;
        let w = &r.world;
        self.sparks.retain_mut(|s| {
            s.life -= DT;
            s.v.y -= s.fall * DT;
            let next = s.p + s.v * DT;
            if w.firm_at(next) {
                s.v = v3(s.v.x * 0.5, s.v.y * -0.3, s.v.z * 0.5);
            } else {
                s.p = next;
            }
            s.life > 0.0
        });
        for x in &mut self.words {
            x.age += 1;
            x.p.y += 0.05;
        }
        self.words.retain(|x| x.age < 50);
        self.flashes.retain_mut(|f| {
            f.power *= 0.86;
            f.power > 0.05
        });
        for s in &r.shots {
            if (self.tick + s.life) % 3 == 0 {
                let (rgb, _) = shot_looks(s.kind, r);
                let p = s.p;
                self.spark(Spark { p, v: V3::ZERO, size: 0.24, rgb, life: 0.35, fall: 0.0, glow: true });
            }
        }
        // Embers in the hot places, snow in the cold one.
        if self.tick % 9 == 0 && self.sparks.len() < 120 {
            let p = r.eye() + self.rng.ball() * 22.0;
            if w.at(p) == AIR {
                let (rgb, fall) = match r.n {
                    4 => (0xFF8030, -3.0),
                    5 => (0xFFFFFF, 5.0),
                    3 => (0xC0F080, -0.6),
                    6 => (0xC090FF, -1.5),
                    _ => (0x908878, 0.4),
                };
                let v = self.rng.ball() * 1.5;
                self.spark(Spark { p, v, size: 0.11, rgb, life: 3.0, fall, glow: true });
            }
        }
        let k = if r.me.ground { 0.22 } else { 0.6 };
        self.high += (r.me.p.y - self.high) * k;
        let v = r.me.v.flat().len();
        if r.me.ground {
            self.bob += v * DT * 0.48;
        }
        // Keep what the bodies look like, and forget those that are gone.
        for b in &r.bodies.list {
            self.bodies.entry(b.id).or_insert_with(|| mesh::body(b));
        }
        if self.tick % 64 == 0 {
            self.bodies.retain(|id, _| r.bodies.list.iter().any(|b| b.id == *id));
        }
    }

    /// Looks again at the chunks that changed, those nearby first.
    pub fn refresh(&mut self, w: &mut World, eye: V3, most: usize) {
        self.order.clear();
        for c in 0..CHUNKS {
            if w.dirty[c] {
                self.order.push(((Scene::middle(c) - eye).len2() as u32, c));
            }
        }
        self.order.sort_unstable();
        for &(_, c) in self.order.iter().take(most) {
            w.dirty[c] = false;
            mesh::chunk(w, c, &mut self.chunks[c], self.tick / 4);
        }
    }

    fn middle(c: usize) -> V3 {
        v3((c % CX) as f32 * 16.0 + 8.0, (c / CX / CZ) as f32 * 16.0 + 8.0, (c / CX % CZ) as f32 * 16.0 + 8.0)
    }

    pub fn camera(&self, r: &Run) -> (V3, f32, f32) {
        let shake = r.shake * 0.5;
        let t = self.tick as f32;
        let bob = (self.bob * std::f32::consts::PI).sin() * 0.16;
        let fallen = match r.phase {
            Phase::Dead(t) => (t as f32 / 40.0).min(1.0),
            _ => 0.0,
        };
        let eye = v3(r.me.p.x, self.high + EYE - fallen * 4.6 + bob, r.me.p.z) + v3((t * 1.7).sin(), (t * 2.3).sin(), (t * 1.9).cos()) * shake;
        (eye, r.yaw + (t * 1.3).sin() * shake * 0.03, r.pitch + fallen * 0.5)
    }

    pub fn draw(&mut self, r: &Run, (eye, yaw, pitch): (V3, f32, f32), hands: bool) {
        let theme = r.theme();
        self.eye = eye;
        let lens = Mat4::perspective(TALL, W as f32 / H as f32, 0.3, 260.0);
        self.view = lens.then_first(&Mat4::eye(eye.arr(), yaw, pitch));
        // Under water, and deep in the dark.
        let wet = liquid(r.world.at(eye));
        let (fog, sight) = if wet { (blend(theme.fog, of(r.world.at(eye)).rgb, 0.4), 30.0) } else { (theme.fog, theme.sight) };
        cls(hex(fog));
        d3::view(&self.view);
        d3::ambient(theme.sky, theme.ground);
        d3::fog(fog, sight * 0.22, sight);
        self.lights(r, eye);

        let look = V3::looking(yaw, pitch);
        let mut order = std::mem::take(&mut self.order);
        order.clear();
        for c in 0..CHUNKS {
            let k = &self.chunks[c];
            if k.lit.is_empty() && k.glow.is_empty() && k.clear.is_empty() {
                continue;
            }
            let to = Scene::middle(c) - eye;
            let d = to.len();
            if d < sight + 14.0 && (d < 28.0 || to.dot(look) > d * 0.32 - 14.0) {
                order.push(((d * 16.0) as u32, c));
            }
        }
        order.sort_unstable();
        for &(_, c) in &order {
            let k = &self.chunks[c];
            if !k.lit.is_empty() {
                d3::shapes(&d3::CELL, &k.lit, 0);
            }
            if !k.glow.is_empty() {
                d3::shapes(&d3::CELL, &k.glow, d3::UNLIT);
            }
        }
        for b in &r.bodies.list {
            if (b.pos - eye).len() > sight + b.radius {
                continue;
            }
            if let Some(s) = self.bodies.get(&b.id) {
                let [x, y, z] = b.rot.0;
                let at = b.outward(V3::ZERO);
                d3::model(&Mat4::basis(x.arr(), y.arr(), z.arr(), at.arr()));
                d3::shapes(&d3::CELL, s, 0);
            }
        }
        self.gate(r);
        for f in &r.foes {
            let to = f.a.p - eye;
            if to.len() > sight || to.dot(look) < -8.0 {
                continue;
            }
            models::foe(&mut self.model, f, r.n, self.tick);
            d3::model(&turn(f.yaw, f.a.p - v3(0.0, 0.3, 0.0)));
            self.show();
            if f.burning > 0 && self.tick % 3 == 0 {
                let p = f.a.p + v3(self.rng.between(-1.0, 1.0) * f.a.r, self.rng.f() * f.a.h, self.rng.between(-1.0, 1.0) * f.a.r);
                self.spark(Spark { p, v: v3(0.0, 5.0, 0.0), size: 0.5, rgb: 0xFF9030, life: 0.4, fall: -10.0, glow: true });
            }
        }
        for &(t, p, used) in &r.things {
            if (p - eye).len() < sight {
                models::thing(&mut self.model, t, used, r.won, r.n, self.tick);
                let face = if t == crate::gen::Thing::Shop { (r.me.p - p).yaw() } else { p.x };
                d3::model(&turn(face, p));
                self.show();
            }
        }
        for d in &r.drops {
            if (d.p - eye).len() < 60.0 {
                models::drop(&mut self.model, d);
                d3::model(&turn(self.tick as f32 * 0.05 + d.p.x, d.p));
                self.show();
            }
        }
        d3::model(&Mat4::IDENTITY);
        self.small(r);
        // See-through things last, the furthest first.
        for &(_, c) in order.iter().rev() {
            let k = &self.chunks[c];
            if !k.clear.is_empty() {
                d3::shapes(&d3::CELL, &k.clear, d3::GHOST);
            }
        }
        self.order = order;
        if hands {
            self.hand(r, &lens);
        }
    }

    fn show(&mut self) {
        d3::shapes(&d3::CELL, &self.model.blunt, 0);
        d3::shapes(&d3::OCTAHEDRON, &self.model.sharp, 0);
        d3::shapes(&d3::OCTAHEDRON, &self.model.glow, d3::UNLIT);
    }

    /// Lamp 0 is the player's own; the rest go to whatever is near and bright.
    fn lights(&mut self, r: &Run, eye: V3) {
        d3::light(0, (eye + v3(0.0, 1.5, 0.0)).arr(), 46.0, 0xFFE4C0, 0.46);
        let mut all: Vec<(f32, V3, u32, f32, f32)> = Vec::new();
        let mut add = |p: V3, rgb: u32, power: f32, reach: f32| all.push(((p - eye).len() - reach - power * 8.0, p, rgb, power, reach));
        for (k, l) in r.lamps.iter().enumerate() {
            let flicker = 1.0 + ((self.tick as f32 * 0.13 + k as f32 * 2.0).sin() * (self.tick as f32 * 0.31 + k as f32).sin()) * 0.1;
            add(l.0 + v3(0.0, 0.5, 0.0), l.1, 0.95 * flicker, 34.0);
        }
        for f in &self.flashes {
            add(f.p, f.rgb, f.power, f.reach);
        }
        for s in &r.shots {
            add(s.p, shot_looks(s.kind, r).0, 0.8, 16.0);
        }
        for c in &self.chunks {
            if let Some((p, n)) = c.fire {
                let k = 0.8 + 0.2 * (self.tick as f32 * 0.4 + p.x).sin();
                add(p + v3(0.0, 1.0, 0.0), 0xFF9040, (0.35 + n * 0.05).min(1.3) * k, 26.0);
            }
            if let Some((p, n)) = c.lava {
                add(p + v3(0.0, 2.0, 0.0), 0xFF6020, (0.4 + n * 0.02).min(1.2), 26.0);
            }
        }
        for &(t, p, used) in &r.things {
            let rgb = match t {
                crate::gen::Thing::Chime(_) if !used => r.theme().lamp,
                crate::gen::Thing::Shrine if !used => 0x80FFB0,
                crate::gen::Thing::Shop => 0xFFD080,
                crate::gen::Thing::Stairs if r.won => 0xE0D0FF,
                _ => continue,
            };
            add(p + v3(0.0, 6.0, 0.0), rgb, 0.9, 24.0);
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        for (i, l) in all.iter().take(d3::LIGHTS as usize - 1).enumerate() {
            d3::light(i as i32 + 1, l.1.arr(), l.4, l.2, l.3);
        }
    }

    /// The bars that shut the guardian's hall.
    fn gate(&mut self, r: &Run) {
        if r.gate.is_empty() {
            return;
        }
        self.stamps.clear();
        let glow = 0.6 + 0.3 * (self.tick as f32 * 0.05).sin();
        for &i in &r.gate {
            let p = middle(i);
            let bar = (p.x as i32 / 2) % 2 == 0;
            let c = if bar { shade(blend(0x606878, r.theme().lamp, 0.3), 1.0, 255) } else { shade(r.theme().lamp, glow * 0.8, 255) };
            self.stamps.push(Stamp::new(p.arr(), 1.04, c));
        }
        d3::shapes(&d3::CELL, &self.stamps, 0);
    }

    fn small(&mut self, r: &Run) {
        let s = &mut self.stamps;
        s.clear();
        for p in self.sparks.iter().filter(|p| p.glow && (p.p - self.eye).len2() > 9.0) {
            s.push(Stamp::new(p.p.arr(), p.size * (p.life * 3.0).min(1.0), shade(p.rgb, 1.0, 255)));
        }
        for x in &r.shots {
            let (rgb, size) = shot_looks(x.kind, r);
            s.push(Stamp::new(x.p.arr(), size, shade(rgb, 1.0, 255)));
            if x.kind == ShotKind::Arrow {
                let d = x.v.unit();
                for i in 1..6 {
                    s.push(Stamp::new((x.p - d * (i as f32 * 0.4)).arr(), 0.13, 0xD8C8A8FF));
                }
            }
        }
        for g in &r.rings {
            let n = (g.r * 2.4) as i32 + 8;
            for i in 0..n {
                let a = i as f32 / n as f32 * std::f32::consts::TAU;
                let p = g.at + v3(a.cos() * g.r, 0.7 + (a * 9.0).sin() * 0.3, a.sin() * g.r);
                if !r.world.firm_at(p + v3(0.0, 0.8, 0.0)) {
                    s.push(Stamp::new(p.arr(), 0.8, shade(blend(r.theme().lamp, 0xFFFFFF, 0.4), 1.0, 255)));
                }
            }
        }
        for &(t, p) in &r.falls {
            for i in 0..12 {
                let a = i as f32 / 12.0 * std::f32::consts::TAU + t as f32 * 0.05;
                let k = 1.6 + t as f32 * 0.06;
                s.push(Stamp::new((p + v3(a.cos() * k, 0.6, a.sin() * k)).arr(), 0.35, 0xFF5040FF));
            }
        }
        d3::shapes(&d3::OCTAHEDRON, s, d3::UNLIT);
        s.clear();
        for p in self.sparks.iter().filter(|p| !p.glow && (p.p - self.eye).len2() > 9.0) {
            s.push(Stamp::new(p.p.arr(), p.size * (p.life * 3.0).min(1.0), shade(p.rgb, 1.0, 255)));
        }
        d3::shapes(&d3::OCTAHEDRON, s, 0);
    }

    fn hand(&mut self, r: &Run, lens: &Mat4) {
        d3::clear();
        d3::view(lens);
        d3::fog(0, 0.0, 0.0);
        for i in 1..d3::LIGHTS {
            d3::light(i, [0.0; 3], 0.0, 0, 0.0);
        }
        d3::light(0, [1.5, 3.0, 2.0], 0.0, 0xFFE8D0, 0.75);
        let pace = r.hero.pace().max(1.0);
        let swing = (r.swing as f32 / (pace * 0.9)).min(1.0);
        let rank = r.hero.gear[0].as_ref().map_or(0, |w| w.rank);
        models::weapon(&mut self.model, r.hero.weapon(), rank, swing, r.theme().lamp);
        let sway = (self.bob * std::f32::consts::FRAC_PI_2).sin() * 0.05;
        let dip = (self.bob * std::f32::consts::PI).sin().abs() * 0.05;
        // The other hand sings.
        let sing = r.sung.min(16) as f32 / 16.0;
        let song = crate::hero::SONGS[r.song];
        if sing > 0.0 || r.held.is_some() {
            let up = if r.held.is_some() { 1.0 } else { sing };
            let c = song_rgb(song);
            self.model.sharp(-1.6, -2.2 + up * 1.1, -2.8, 0.34, 0xD8A880);
            for i in 0..5 {
                let a = self.tick as f32 * 0.25 + i as f32 * 1.257;
                self.model.glow(-1.6 + a.cos() * 0.45, -1.75 + up * 1.1 + a.sin() * 0.45, -2.9, 0.1 + up * 0.06, c);
            }
        }
        d3::model(&Mat4::scale([0.8; 3]).then_first(&Mat4::translate([sway + 0.55, -dip - 0.6, -0.9])));
        self.show();
    }

    /// Where a place in the world is on the screen, if it is in front.
    pub fn on_screen(&self, p: V3) -> Option<(i32, i32)> {
        let c = self.view.apply(p.arr());
        (c[3] > 0.5).then(|| ((W as f32 * 0.5 * (1.0 + c[0] / c[3])) as i32, (H as f32 * 0.5 * (1.0 - c[1] / c[3])) as i32))
    }

    /// Shows what happened.
    pub fn cue(&mut self, r: &Run, c: &Cue) {
        match c {
            Cue::Broke(p, m, n) => {
                let glow = *m == LAMP;
                self.burst(*p, (*n / 2 + 2).min(14), of(*m).rgb, 13.0, 0.42, glow);
            }
            Cue::Struck(p, much, twice) => {
                let rgb = if *twice { 0xFFD040 } else { 0xFFFFFF };
                if *much >= 1.0 {
                    self.word(*p + v3(0.0, 1.0, 0.0), format!("{much:.0}"), rgb);
                }
                self.burst(*p, 3, 0xFFE0A0, 10.0, 0.22, true);
            }
            Cue::Slain(p, kind, _) => {
                let t = r.theme();
                let n = if *kind == Kind::Guardian { 60 } else { 16 };
                self.burst(*p, n, t.tint, 17.0, 0.7, false);
                self.burst(*p, n / 2, t.lamp, 13.0, 0.35, true);
                self.flash(*p, t.lamp, 1.2, 22.0);
            }
            Cue::Blast(p, k) => {
                self.flash(*p, 0xFFB060, 2.6, k * 7.0);
                self.burst(*p, 24, 0xFFA040, k * 4.5, 0.9, true);
                self.burst(*p, 10, 0x605850, k * 4.0, 0.7, false);
            }
            Cue::Thud(p, k) => self.burst(*p, (k * 7.0) as u32, 0x908878, 14.0, 0.45, false),
            Cue::Knock(p, m, k) if *k > 0.25 => self.burst(*p, (k * 12.0) as u32, of(*m).rgb, 10.0, 0.4, false),
            Cue::Sang(s, p) => {
                let rgb = song_rgb(*s);
                self.flash(r.eye() + r.aim() * 4.0, rgb, 1.2, 24.0);
                if *s == crate::hero::Song::Shove {
                    let (e, a) = (r.eye(), r.aim());
                    for _ in 0..22 {
                        let d = (a + self.rng.ball() * 0.5).unit();
                        self.spark(Spark { p: e + d * 3.0, v: d * 60.0, size: 0.28, rgb, life: 0.4, fall: 0.0, glow: true });
                    }
                } else if matches!(s, crate::hero::Song::Mend | crate::hero::Song::Octave) {
                    let p = r.me.p + v3(0.0, 2.0, 0.0) + r.aim().flat() * 3.0;
                    self.burst(p, 30, rgb, 24.0, 0.4, true);
                } else {
                    self.burst(*p, 8, rgb, 10.0, 0.35, true);
                }
            }
            Cue::Chime(_, p) => {
                self.flash(*p + v3(0.0, 6.0, 0.0), r.theme().lamp, 2.4, 60.0);
                self.burst(*p + v3(0.0, 6.0, 0.0), 40, r.theme().lamp, 22.0, 0.5, true);
            }
            Cue::Gate => self.burst(r.gate_at + v3(0.0, 5.0, 0.0), 50, r.theme().lamp, 18.0, 0.6, true),
            Cue::Opened(p) => self.burst(*p + v3(0.0, 2.0, 0.0), 16, 0xFFE080, 12.0, 0.3, true),
            Cue::Level(_) => self.burst(r.me.p + r.aim().flat() * 6.0 + v3(0.0, 1.0, 0.0), 30, 0xFFE060, 16.0, 0.35, true),
            Cue::Sizzle(p) => self.burst(*p, 1, 0xD0D8E0, 5.0, 0.4, true),
            Cue::Say(p, s) => self.word(*p + v3(0.0, 2.0, 0.0), s.to_string(), 0xFFE080),
            Cue::Alert(p, _) => self.word(*p + v3(0.0, 4.0, 0.0), "!".into(), 0xFF6040),
            Cue::Splash(p) => self.burst(*p, 10, of(r.theme().pool).rgb, 12.0, 0.5, false),
            _ => {}
        }
    }

    /// How near something dangerous is winding up, for the edge of the screen.
    pub fn danger(&self, r: &Run) -> bool {
        r.foes.iter().any(|f| f.act == Act::Wind && (f.a.p - r.me.p).len() < 12.0)
    }
}

pub fn song_rgb(s: crate::hero::Song) -> u32 {
    [0xC0E0FF, 0xE0C080, 0xFF8030, 0x80E0FF, 0x80FFA0, 0xB0A898, 0xD08050, 0xFFB0FF][s as usize]
}

fn shot_looks(k: ShotKind, r: &Run) -> (u32, f32) {
    match k {
        ShotKind::Arrow => (0xF0E0C0, 0.22),
        ShotKind::Bolt => (0xFF6060, 0.6),
        ShotKind::Seeker => (0xFF70D0, 0.55),
        ShotKind::Tone => (r.theme().lamp, 0.42),
        ShotKind::Ember => (0xFFA030, 0.8),
        ShotKind::Frost => (0x90E8FF, 0.7),
    }
}
