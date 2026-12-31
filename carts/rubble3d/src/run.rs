//! A run: the player, who else is there, and the rules between them.

use crate::actor::*;
use crate::arms::*;
use crate::bodies::*;
use crate::cells::*;
use crate::figure::{self, Figure};
use crate::foes::{Kind, *};
use crate::gen::*;
use crate::maths::*;
use crate::nav::Nav;
use crate::player::*;
use crate::shots::*;
use crate::site::*;
use crate::stuff::*;

/// What somebody wants the player to do.
#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub ahead: f32,
    pub side: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub dodge: bool,
    pub strike: bool,
    pub special: bool,
    pub bomb: bool,
    pub take: bool,
    /// Which of the cards on the table.
    pub pick: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Play,
    Dead(u32),
    /// Fell through to the next layer, and nothing more happens here.
    Down,
    /// The Hollow King is dead: one may leave.
    Won(u32),
}

/// What happened, for whoever draws it and makes the noise.
#[derive(Clone, Copy, Debug)]
pub enum Cue {
    Stir(Stir),
    Swing(Class),
    Shoot(V3, Shell),
    /// Somebody was hit: where, how hard, and whether twice as hard.
    Hit(V3, f32, bool),
    /// A blow met a shield or a wall that is too hard.
    Clang(V3),
    Hurt(f32),
    Slain(V3, Kind),
    Jump,
    Land(f32),
    Dash,
    Step,
    Level,
    Got(&'static str),
    Heal(f32),
    Chest(V3),
    Wake(V3, Kind),
    Wind(V3, Kind),
    Roar(V3, Kind),
    Slam(V3),
    Fizz(V3),
    Drink,
    Died,
    Unsealed,
    Not,
}

pub struct Heart {
    pub p: V3,
    pub v: V3,
    pub age: u32,
}

/// A place where something comes down soon.
pub struct Omen {
    pub p: V3,
    pub t: u32,
}

pub struct Run {
    pub site: Site,
    pub layer: Layer,
    pub depth: u32,
    pub seed: u32,
    pub hero: Hero,
    pub me: Actor,
    pub yaw: f32,
    pub pitch: f32,
    /// Seen from one's own eyes, and not from behind.
    pub first: bool,
    /// How far the eye lags behind steps, and how far it is from the head.
    pub lag: f32,
    pub zoom: f32,
    pub arm: Arm,
    pub foes: Vec<Foe>,
    /// Those who joined while the others had their turn.
    pub fresh: Vec<Foe>,
    pub shots: Vec<Shot>,
    pub hearts: Vec<Heart>,
    pub omens: Vec<Omen>,
    pub chests: Vec<(V3, bool)>,
    pub drunk: bool,
    pub cards: Option<[Boon; 3]>,
    pub phase: Phase,
    pub nav: Nav,
    pub tick: u32,
    pub cues: Vec<Cue>,
    pub shake: f32,
    /// Who did it.
    pub why: &'static str,
    pub rng: Rng,
    pub next_id: u32,
    /// How many are about to strike.
    pub winding: u32,
    /// Ticks for which the world holds its breath after a good hit.
    pub pause: u32,
    pub sealed: bool,
}

/// How much more health foes have at a depth, and how much harder they hit.
pub fn toughness(depth: u32) -> f32 {
    1.15 * 1.3f32.powi(depth as i32 - 1)
}
pub fn sting(depth: u32) -> f32 {
    1.2 * 1.2f32.powi(depth as i32 - 1)
}
/// What rubble, blasts and fire are worth against foes, to keep up with that.
pub fn brunt(depth: u32) -> f32 {
    1.24f32.powi(depth as i32 - 1)
}

impl Run {
    pub fn new(class: Class, seed: u32) -> Run {
        Run::at(Hero::new(class), 1, seed)
    }

    /// No layer yet, only a place for one.
    pub fn nowhere() -> Run {
        let layer = Layer { spawn: V3::ZERO, exit: V3::ZERO, rooms: Vec::new(), ways: Vec::new(), chests: Vec::new(), shrine: None, foes: Vec::new(), boss: None, nav: Nav::default() };
        Run::within(Hero::new(Class::Sword), 1, 0, (Cells::none(), layer))
    }

    pub fn at(hero: Hero, depth: u32, seed: u32) -> Run {
        Run::within(hero, depth, seed, build(depth, seed))
    }

    pub fn within(mut hero: Hero, depth: u32, seed: u32, (w, mut layer): (Cells, Layer)) -> Run {
        hero.winded = false;
        let me = Actor::new(layer.spawn, 3.0, 14.0);
        let to = layer.exit - layer.spawn;
        let mut r = Run {
            site: Site::new(w, seed as u64 + depth as u64),
            chests: layer.chests.iter().map(|&p| (p, false)).collect(),
            sealed: layer.boss.is_some(),
            depth,
            seed,
            hero,
            me,
            yaw: to.yaw(),
            pitch: -0.2,
            first: false,
            lag: 0.0,
            zoom: 10.0,
            arm: Arm::default(),
            foes: Vec::new(),
            fresh: Vec::new(),
            shots: Vec::new(),
            hearts: Vec::new(),
            omens: Vec::new(),
            drunk: false,
            cards: None,
            phase: Phase::Play,
            nav: std::mem::take(&mut layer.nav),
            tick: 0,
            cues: Vec::new(),
            shake: 0.0,
            why: "",
            rng: Rng::new(seed as u64 * 7 + depth as u64),
            next_id: 1,
            winding: 0,
            pause: 0,
            layer,
        };
        for (k, p) in r.layer.foes.clone() {
            r.spawn(k, p);
        }
        if let Some((k, p)) = r.layer.boss {
            r.spawn(k, p);
        }
        r.foes.append(&mut r.fresh);
        r
    }

    pub fn spawn(&mut self, k: Kind, p: V3) {
        let id = self.next_id;
        self.next_id += 1;
        let yaw = self.rng.between(-3.1, 3.1);
        self.fresh.push(Foe::new(k, p, yaw, id, self.depth));
    }

    pub fn head(&self) -> V3 {
        self.me.p + V3::UP * (self.me.h - 1.6 - self.lag)
    }
    pub fn look(&self) -> V3 {
        V3::looking(self.yaw, self.pitch)
    }

    /// Where the picture is taken from: behind the right shoulder, or nearer if
    /// there is a wall in the way.
    pub fn eye(&self) -> V3 {
        if self.first {
            return self.head();
        }
        let (way, _) = self.back();
        self.head() + way * self.zoom
    }

    /// Which way the eye is from the head, and how far at most.
    fn back(&self) -> (V3, f32) {
        let d = self.look();
        let right = V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0);
        let to = right * 8.5 + right.cross(d) * 6.5 - d * 40.0;
        let l = to.len();
        (to * (1.0 / l), l)
    }

    /// How much of that is open. Not by what a hair is caught on: by what is in
    /// the way of all of a small ball.
    fn room(&self) -> f32 {
        let (way, l) = self.back();
        let head = self.head();
        let right = way.cross(V3::UP).unit();
        let near = [V3::ZERO, right * 1.3, right * -1.3, V3::UP * 1.3, V3::UP * -1.3];
        near.iter().map(|&o| self.site.w.cast(head + o * 0.6, way, l + 1.5).map_or(l, |h| (h.t - 1.5).max(0.0))).fold(l, f32::min)
    }

    /// What is under the cross in the middle: where it is, and whoever that is.
    pub fn aim(&self) -> (V3, Option<u32>) {
        let (eye, d) = (self.eye(), self.look());
        // Nothing that is behind the player.
        let from = eye + d * (self.head() - eye).dot(d).max(0.0);
        let mut far = self.site.cast(from, d, 400.0).map_or(400.0, |h| h.0.t);
        let mut who = None;
        for f in &self.foes {
            if let Some(t) = f.a.ray(from, d, 0.8) {
                if t < far && f.hp > 0.0 {
                    far = t;
                    who = Some(f.id);
                }
            }
        }
        (from + d * far, who)
    }

    pub fn cue(&mut self, c: Cue) {
        self.cues.push(c);
    }

    pub fn boss(&self) -> Option<&Foe> {
        self.foes.iter().find(|f| f.kind.boss() && f.awake)
    }

    pub fn tick(&mut self, i: &Input) {
        self.cues.clear();
        self.shake *= 0.9;
        if self.pause > 0 {
            self.pause -= 1;
            return;
        }
        match &mut self.phase {
            Phase::Down => return,
            Phase::Won(t) | Phase::Dead(t) => *t += 1,
            Phase::Play => {}
        }
        self.tick += 1;
        self.hero.time += 1;
        if let Some(cards) = self.cards {
            // Whoever chooses is let alone: nothing moves.
            if let Some(&b) = i.pick.and_then(|k| cards.get(k)) {
                self.take(b);
            }
            return;
        }
        (self.yaw, self.pitch) = (i.yaw, i.pitch);
        self.site.tick();
        self.booms();
        if self.phase == Phase::Play {
            self.act(i);
        }
        // At once out of a wall, and at leisure away from it.
        let room = self.room();
        self.zoom = if room < self.zoom { room } else { self.zoom + (room - self.zoom) * 0.09 };
        self.crush();
        if self.tick % 14 == 1 {
            let p = self.me.p;
            self.nav.flood(&self.site.w, p, 64);
        }
        self.foes_act();
        self.shots_fly();
        self.gather(i);
        self.omens();
        self.keep_open();
        for s in std::mem::take(&mut self.site.stirs) {
            if let Stir::Blast(p, r) = s {
                self.shake += (1.0 - (p - self.me.p).len() / 160.0).max(0.0) * r * 0.16;
            }
            if let Stir::Thud(p, m, v, _) = s {
                self.shake += (1.0 - (p - self.me.p).len() / 100.0).max(0.0).powi(2) * (m * v / 160_000.0).min(2.0);
            }
            self.cues.push(Cue::Stir(s));
        }
        self.shake = self.shake.min(5.0);
        // Out through the bottom.
        if self.me.p.y < -6.0 && self.phase == Phase::Play {
            self.phase = Phase::Down;
        }
    }

    /// Nothing lodges in the way down: what comes to rest there crumbles.
    fn keep_open(&mut self) {
        let e = self.layer.exit;
        if self.sealed || self.tick % 30 != 0 || (e - self.me.p).len() > 90.0 {
            return;
        }
        let c = cell(e);
        for y in 1..c[1] + 12 {
            for z in -15..=15i32 {
                for x in -15..=15i32 {
                    let i = index([c[0] + x, y, c[2] + z]);
                    if x * x + z * z <= 240 && firm(self.site.w.mat[i]) {
                        self.site.w.put(i, AIR, 0);
                    }
                }
            }
        }
    }

    /// Three different boons that there is still room for.
    pub fn deal(&mut self) {
        let mut all: Vec<Boon> = BOONS.iter().copied().filter(|b| self.hero.boons[*b as usize] < b.text().2).collect();
        if all.len() < 3 {
            all = vec![Boon::Vigor, Boon::Edge, Boon::Armour];
        }
        let mut c = [Boon::Vigor; 3];
        for k in &mut c {
            *k = all.swap_remove(self.rng.int(0, all.len() as i32) as usize);
        }
        self.cards = Some(c);
    }

    fn take(&mut self, b: Boon) {
        self.cards = None;
        self.hero.owed = self.hero.owed.saturating_sub(1);
        self.hero.boons[b as usize] = (self.hero.boons[b as usize] + 1).min(9);
        if b == Boon::Vigor {
            self.hero.hp += 20.0;
        }
        self.arm.quiet = 12;
        self.cue(Cue::Got(b.text().0));
    }

    fn booms(&mut self) {
        let mut now = Vec::new();
        self.site.booms.retain_mut(|b| {
            b.wait = b.wait.saturating_sub(1);
            if b.wait == 0 {
                now.push(*b);
            }
            b.wait > 0
        });
        for mut b in now {
            if b.mine {
                b.r *= 1.0 + worth::SAPPER * self.hero.boon(Boon::Sapper);
            }
            self.site.blast(&b);
            let k = brunt(self.depth);
            for i in 0..self.foes.len() {
                let f = &self.foes[i];
                let far = f.a.off(b.p) / b.r;
                if far < 1.0 {
                    let to = (f.a.mid() - b.p).unit() + V3::UP * 0.5;
                    self.strike(i, b.harm * k * (1.0 - far * 0.5), to * 130.0, Blow::Boom);
                }
            }
            let far = self.me.off(b.p) / b.r;
            if far < 1.0 {
                let less = if b.mine { 0.35 * 0.3f32.powi(self.hero.boons[Boon::Sapper as usize] as i32) } else { 0.8 };
                let to = (self.me.mid() - b.p).unit() + V3::UP * 0.6;
                self.me.v += to * (110.0 * (1.0 - far * 0.6));
                self.hurt(b.harm * less * (1.0 - far * 0.5), Some(b.p), "A BLAST");
            }
        }
    }

    /// Bodies that fall on somebody, or are flung at them.
    fn crush(&mut self) {
        let mut hits = Vec::new();
        let more = 1.0 + worth::CRUSH * self.hero.boon(Boon::Avalanche);
        let k = brunt(self.depth);
        for b in &mut self.site.bodies.list {
            let speed = b.vel.len();
            // What one walks into or stands on isn't what hurts.
            if speed < 34.0 {
                if self.me.off(b.pos) < b.radius + 1.0 {
                    b.met = 20;
                }
                continue;
            }
            if b.mass < 45.0 || b.ink.is_some() {
                continue;
            }
            let harm = b.mass.sqrt() * speed * 0.0105 * b.thrown;
            for (i, f) in self.foes.iter().enumerate() {
                if b.struck.contains(&f.id) || f.hp <= 0.0 || (f.a.mid() - b.pos).len() > b.radius + f.a.h * 0.6 {
                    continue;
                }
                if meets(b, &f.a) && b.vel.dot(f.a.mid() - b.pos) > 0.0 {
                    b.struck.push(f.id);
                    hits.push((i, (harm * more * k).min(400.0 * k), b.vel * 0.4));
                }
            }
            if b.met == 0 && !b.struck.contains(&0) && (self.me.mid() - b.pos).len() < b.radius + 9.0 && meets(b, &self.me) && b.vel.dot(self.me.mid() - b.pos) > 0.0 {
                b.struck.push(0);
                let harm = (harm * if b.mine { 0.3 } else { 0.55 }).min(28.0 * sting(self.depth));
                hits.push((usize::MAX, harm, b.vel * 0.3));
            }
        }
        for (i, harm, v) in hits {
            if i == usize::MAX {
                if harm > 2.0 {
                    self.hurt(harm, Some(self.me.mid() - v), "FALLING RUBBLE");
                    self.me.v += v;
                }
            } else if i < self.foes.len() {
                self.strike(i, harm, v, Blow::Rubble);
            }
        }
    }

    fn omens(&mut self) {
        let mut due = Vec::new();
        self.omens.retain_mut(|o| {
            o.t -= 1;
            if o.t == 0 {
                due.push(o.p);
            }
            o.t > 0
        });
        for p in due {
            // A lump of whatever the ceiling is made of.
            let Some(h) = self.site.w.cast(p + V3::UP * 4.0, V3::UP, 90.0) else { continue };
            let r = self.rng.int(3, 5);
            let mut b = ball(r, BOULDER);
            b.pos = low(h.c) - V3::UP * (r as f32 + 1.0);
            b.vel = V3::UP * -30.0;
            b.spin = self.rng.ball() * 3.0;
            b.thrown = 0.8;
            self.site.bodies.add(b);
            self.site.w.dig(low(h.c), 4.0, 3, &mut self.site.crumbs);
        }
    }

    /// Hearts, chests, the spring, and what is owed.
    fn gather(&mut self, i: &Input) {
        let me = self.me.mid();
        let mut heals = 0;
        let w = &self.site.w;
        let full = self.hero.hp >= self.hero.most();
        self.hearts.retain_mut(|h| {
            h.age += 1;
            let to = me - h.p;
            if h.age > 24 && to.len() < 26.0 && !full {
                h.v = to.unit() * 95.0;
            } else {
                h.v.y -= GRAVITY * DT;
            }
            let p = h.p + h.v * DT;
            if w.solid(p) {
                h.v = v3(h.v.x * 0.5, h.v.y.abs() * 0.35, h.v.z * 0.5);
            } else {
                h.p = p;
            }
            if h.age > 24 && to.len() < 7.0 && !full {
                heals += 1;
                return false;
            }
            h.age < 3600 && h.p.y > -10.0
        });
        for _ in 0..heals {
            self.heal(self.hero.most() * 0.12);
        }
        if self.phase != Phase::Play {
            return;
        }
        if i.take {
            if let Some(k) = self.reach() {
                self.open(k);
            } else if self.hero.owed > 0 {
                self.deal();
            }
        }
    }

    /// What there is to take or use right here.
    pub fn reach(&self) -> Option<Use> {
        let near = |p: V3, r: f32| (p - self.me.p).len() < r;
        if let Some(k) = self.chests.iter().position(|c| !c.1 && near(c.0, 13.0)) {
            return Some(Use::Chest(k));
        }
        if !self.drunk && self.layer.shrine.is_some_and(|p| near(p, 26.0)) {
            return Some(Use::Spring);
        }
        None
    }

    fn open(&mut self, u: Use) {
        match u {
            Use::Chest(k) => {
                self.chests[k].1 = true;
                let p = self.chests[k].0;
                self.cue(Cue::Chest(p));
                // The first two hold boons, the others what one runs out of.
                if k < 2 {
                    self.hero.owed += 1;
                    self.deal();
                } else {
                    self.hero.bombs += 2;
                    self.cue(Cue::Got("2 BOMBS"));
                    self.hearts.extend([-1.0, 1.0].map(|s| Heart { p: p + V3::UP * 6.0, v: v3(18.0 * s, 55.0, 9.0), age: 0 }));
                }
            }
            Use::Spring => {
                self.drunk = true;
                self.heal(self.hero.most() * 0.6);
                self.cue(Cue::Drink);
            }
        }
    }

    pub fn heal(&mut self, by: f32) {
        let was = self.hero.hp;
        self.hero.hp = (was + by).min(self.hero.most());
        if self.hero.hp > was + 0.9 {
            self.cue(Cue::Heal(self.hero.hp - was));
        }
    }

    /// Parts of whoever died, as bodies.
    pub fn come_apart(&mut self, fig: &Figure, pose: &figure::Pose, v: V3) {
        if self.site.bodies.list.len() > 70 {
            return;
        }
        for (part, (turn, at)) in fig.parts.iter().zip(fig.stand(pose)) {
            if part.scale < 1.0 {
                continue;
            }
            let [nx, ny, nz] = part.size;
            let (mut cells, mut ink) = (Vec::new(), Vec::new());
            for y in 0..ny {
                for z in 0..nz {
                    for x in 0..nx {
                        let c = part.vox[(y * nz + z) * nx + x];
                        if c != 0 {
                            cells.push(([x as i16, y as i16, z as i16], fig.mat));
                            ink.push(c);
                        }
                    }
                }
            }
            if cells.len() < 5 {
                continue;
            }
            let mut b = Body::inked(cells, &ink);
            b.rot = M3([turn.0[0].unit(), turn.0[1].unit(), turn.0[2].unit()]);
            b.pos = at + turn.apply(b.com);
            b.vel = v + self.rng.ball() * 28.0 + V3::UP * 22.0;
            b.spin = self.rng.ball() * 7.0;
            self.site.bodies.add(b);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Chest(usize),
    Spring,
}

/// Whether a body is where somebody is.
fn meets(b: &Body, a: &Actor) -> bool {
    let lo = a.lo();
    for y in 0..4 {
        for (x, z) in [(0.5, 0.5), (0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            if b.has(lo + v3(x * a.r * 2.0, (y as f32 + 0.3) * a.h * 0.26, z * a.r * 2.0)) {
                return true;
            }
        }
    }
    // Or the other way about, for what is small.
    a.off(b.pos) < 1.5
}
