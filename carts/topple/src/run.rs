//! A descent: the player, the rules, and what happens by itself.

use crate::actor::*;
use crate::bodies::*;
use crate::foes::*;
use crate::gen::*;
use crate::legs::{Input, Legs, Move, TALL};
use crate::loads::MID;
use crate::maths::*;
use crate::nav::Nav;
use crate::shapes::*;
use crate::site::*;
use crate::stuff::*;
use crate::world::*;

pub const DT: f32 = 1.0 / 60.0;
/// A fall at this speed is felt.
const HARD: f32 = 15.0;
pub const REACH: f32 = 3.1;
/// Ticks for one stroke of the mallet, and when in it the blow lands.
pub const STROKE: u32 = 24;
const BLOW: u32 = 7;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Play,
    Dead(u32),
    /// Aboard, and away.
    Won(u32),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gift {
    Bombs,
    Props,
    Bread,
    Cloak,
    Boots,
    Mallet,
    Heart,
    Knees,
}

impl Gift {
    pub fn words(self) -> &'static str {
        match self {
            Gift::Bombs => "TWO BOMBS",
            Gift::Props => "TWO PROPS",
            Gift::Bread => "A LOAF: YOU FEEL BETTER",
            Gift::Cloak => "A WIDER CLOAK: GLIDE FOR LONGER",
            Gift::Boots => "QUICK BOOTS: RUN FASTER",
            Gift::Mallet => "A HEAVIER HEAD FOR YOUR MALLET",
            Gift::Heart => "A STOUT HEART: MORE HEALTH",
            Gift::Knees => "GOOD KNEES: FALL FURTHER UNHURT",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    Stir(Stir),
    Did(Move),
    Swing,
    /// The mallet met a wall, or somebody.
    Hit(V3, bool),
    Slain(V3, Kind),
    Hurt(f32),
    Died,
    Won,
    Got(Gift, V3),
    Snort(V3),
    Bite(V3),
    Gnaw(V3),
    Fuse(V3),
    Crash(V3),
    Throw(V3),
    Roar(V3),
    Stomp(V3),
    Heave(V3),
    Slam(V3),
    Clang(V3),
    Felled(V3),
    Whistle(V3),
    Quake,
    Propped(V3),
    Pound(V3),
    None,
    Tick,
}

pub struct Keg {
    pub p: V3,
    pub v: V3,
    pub fuse: Option<u32>,
    pub mine: bool,
}

pub struct Bomb {
    pub p: V3,
    pub v: V3,
    pub t: u32,
}

pub struct Shot {
    pub p: V3,
    pub v: V3,
    pub t: u32,
}

/// A stone from the sky: where it will hit, which way it comes, ticks to go.
#[derive(Clone, Copy)]
pub struct Star {
    pub to: V3,
    pub way: V3,
    pub t: u32,
}
pub const STAR: u32 = 130;

pub struct Run {
    pub n: usize,
    pub seed: u64,
    pub site: Site,
    pub storeys: i32,
    pub rooms: Vec<Room>,
    pub boat: V3,
    pub gate: usize,
    /// The middle of the stairs down from each floor.
    pub flights: Vec<V3>,
    pub me: Actor,
    pub legs: Legs,
    pub yaw: f32,
    pub pitch: f32,
    pub hp: f32,
    pub most: f32,
    pub bombs: u32,
    pub props: u32,
    force: f32,
    knees: f32,
    pub gifts: Vec<Gift>,
    /// Ticks into the stroke, or none.
    pub swing: u32,
    /// Coming down mallet first.
    pub pound: bool,
    pub foes: Vec<Foe>,
    pub wrecker: Wrecker,
    pub kegs: Vec<Keg>,
    pub thrown: Vec<Bomb>,
    pub shots: Vec<Shot>,
    pub stars: Vec<Star>,
    /// Where they are, and whether they were opened.
    pub chests: Vec<(V3, bool)>,
    pub phase: Phase,
    pub why: &'static str,
    pub tick: u32,
    /// Ticks played, without what comes after.
    pub time: u32,
    pub felled: u32,
    pub lowest: i32,
    /// How much of the tower was there at first.
    built: u32,
    pub stands: f32,
    pub quake: u32,
    pub jolt: f32,
    pub cues: Vec<Cue>,
    pub hurts: Vec<(f32, V3, &'static str)>,
    pub nav: Nav,
    pub rng: Rng,
    next: [u32; 3],
    stuck: u32,
    pub hurt_flash: u32,
    /// Rode it down, for how long: standing on a large piece that falls.
    pub ride: u32,
}

impl Run {
    pub fn new(n: usize, seed: u64) -> Run {
        let l = build(n, seed);
        let mut rng = Rng::new(seed ^ 0xF0E);
        let mut foes = Vec::new();
        for k in 0..l.storeys {
            let here: Vec<V3> = l.posts.iter().filter(|p| p.0 == k).map(|p| p.1).collect();
            let many = (1 + n / 2 + rng.int(0, 2) as usize).min(here.len());
            for p in &here[..many] {
                let kind = match rng.int(0, 10) {
                    0..=4 => Kind::Gnawer,
                    5..=7 => Kind::Sapper,
                    _ if n > 0 && k < l.storeys - 1 => Kind::Ram,
                    _ => Kind::Gnawer,
                };
                foes.push(Foe::new(kind, *p));
            }
        }
        for i in 0..(n + 1).div_ceil(2) {
            let a = i as f32 * 2.1;
            foes.push(Foe::new(Kind::Kite, v3(MID + a.cos() * 22.0, l.start.y + 3.0, MID + a.sin() * 22.0)));
        }
        let turn = rng.between(0.0, 6.28);
        let mut r = Run {
            n,
            seed,
            storeys: l.storeys,
            rooms: l.rooms,
            boat: l.boat,
            gate: l.gate,
            flights: l.flights.iter().enumerate().map(|(k, f)| flight_at(k as i32, *f)).collect(),
            me: Actor::new(l.start, 0.34, TALL),
            legs: Legs::new(),
            yaw: l.yaw,
            pitch: -0.1,
            hp: 100.0,
            most: 100.0,
            bombs: 3,
            props: 3,
            force: 34.0,
            knees: 0.0,
            gifts: Vec::new(),
            swing: 0,
            pound: false,
            foes,
            wrecker: Wrecker::new(turn),
            kegs: l.kegs.iter().map(|&p| Keg { p: p + V3::UP * 0.45, v: V3::ZERO, fuse: None, mine: false }).collect(),
            thrown: Vec::new(),
            shots: Vec::new(),
            stars: Vec::new(),
            chests: l.chests.iter().map(|&p| (p, false)).collect(),
            phase: Phase::Play,
            why: "",
            tick: 0,
            time: 0,
            felled: 0,
            lowest: l.storeys,
            built: 0,
            stands: 1.0,
            quake: 0,
            jolt: 0.0,
            cues: Vec::new(),
            hurts: Vec::new(),
            nav: Nav::new(),
            rng,
            next: [60 * 16, 60 * 28, 60 * 12],
            stuck: 0,
            hurt_flash: 0,
            ride: 0,
            site: Site::new(l.world, l.loads),
        };
        // A little more to spare than it was built with, to begin with.
        r.site.loads.tire(-0.3);
        r.built = r.count();
        r
    }

    /// Cells of the tower that stand.
    fn count(&self) -> u32 {
        let mut n = 0;
        for y in GROUND as usize + 1..=self.site.loads.top as usize + 1 {
            for z in 16..48 {
                let row = y * LAYER + z * NX;
                n += self.site.world.mat[row + 16..row + 48].iter().filter(|&&m| m != AIR).count() as u32;
            }
        }
        n
    }

    /// How eager they all are: taller towers have to be brought down faster.
    pub fn haste(&self) -> f32 {
        [0.36, 0.44, 0.54, 0.62, 0.68, 0.84][self.n.min(5)]
    }

    pub fn eye(&self) -> V3 {
        self.me.p + V3::UP * (self.me.h - 0.14)
    }
    pub fn aim(&self) -> V3 {
        V3::looking(self.yaw, self.pitch)
    }

    pub fn chests_open(&self) -> usize {
        self.chests.iter().filter(|c| c.1).count()
    }

    pub fn score(&self) -> u32 {
        let par = 60 * (40 + self.storeys as u32 * 16);
        self.felled + self.chests_open() as u32 * 100 + self.ride.min(300) + if matches!(self.phase, Phase::Won(_)) { 500 + par.saturating_sub(self.time) / 6 } else { 0 }
    }

    pub fn shake(&mut self, p: V3, k: f32) {
        self.jolt = (self.jolt + k * (1.0 - (p - self.me.p).len() / 45.0).max(0.0)).min(1.6);
    }

    pub fn tick(&mut self, i: &Input) {
        self.tick += 1;
        self.jolt *= 0.92;
        self.hurt_flash = self.hurt_flash.saturating_sub(1);
        match &mut self.phase {
            Phase::Play => {
                self.time += 1;
                self.play(i);
            }
            Phase::Dead(t) => *t += 1,
            Phase::Won(t) => {
                *t += 1;
                let t = *t;
                self.sail(t);
            }
        }
        self.foes_step();
        self.wrecker_step();
        self.things();
        self.sky();
        let me = self.me;
        let play = self.phase == Phase::Play;
        self.site.step(DT, |p| play && (p - me.mid()).flat().len() < 1.1 && (p.y - me.mid().y).abs() < 1.7);
        self.falling();
        for (much, push, why) in std::mem::take(&mut self.hurts) {
            self.hurt(much, push, why);
        }
        for s in std::mem::take(&mut self.site.stirs) {
            match s {
                Stir::Blast(p, r) => self.blasted(p, r),
                Stir::Thud(p, m, v) => self.shake(p, (m.sqrt() * v * 0.0022).min(0.9)),
                Stir::Gave(p) => self.shake(p, 1.3),
                _ => {}
            }
            self.cues.push(Cue::Stir(s));
        }
        if self.tick % 30 == 0 {
            // From fresh to twice what it was built for, in the time it should take.
            self.site.loads.tire(0.5 / (120.0 + 14.0 * self.storeys as f32));
            self.stands = self.count() as f32 / self.built as f32;
        }
    }

    // ------------------------------------------------------------ the player

    fn play(&mut self, i: &Input) {
        (self.yaw, self.pitch) = (i.yaw, i.pitch);
        self.legs.step(&mut self.me, &mut self.site, i, DT);
        for m in std::mem::take(&mut self.legs.done) {
            if let Move::Land(v) = m {
                self.landed(v);
            }
            self.cues.push(Cue::Did(m));
        }
        if self.me.jolt > 4.0 {
            let v = self.me.jolt;
            self.hurt((v - 4.0) * 2.0, V3::ZERO, "THE LANDING");
        }
        // Riding a piece of the tower down.
        let big = self.me.on.and_then(|id| self.site.bodies.get(id)).is_some_and(|b| b.cells.len() > 80 && b.vel.y < -2.0);
        self.ride += big as u32;
        self.stuck = if self.me.stuck { self.stuck + 1 } else { 0 };
        if self.stuck > 40 && self.stuck % 10 == 0 {
            self.hurt(5.0, V3::ZERO, "BEING BURIED");
        }
        if self.swing > 0 {
            self.swing += 1;
            if self.swing == BLOW {
                self.blow();
            }
            if self.swing > STROKE {
                self.swing = 0;
            }
        } else if i.strike && !self.pound {
            self.swing = 1;
            self.cues.push(Cue::Swing);
            // Down with all one's weight.
            if !self.me.ground && i.pitch < -0.75 && self.legs.wind > 60.0 && self.legs.rope.is_none() {
                self.pound = true;
                self.legs.wind -= 60.0;
                self.me.v.y = self.me.v.y.min(-4.0);
            }
        }
        if i.bomb {
            if self.bombs > 0 {
                self.bombs -= 1;
                let v = self.aim() * 14.0 + V3::UP * 3.0 + self.me.speed() * 0.6;
                self.thrown.push(Bomb { p: self.eye() + self.aim() * 0.4, v, t: 0 });
                self.cues.push(Cue::Throw(self.eye()));
            } else {
                self.cues.push(Cue::None);
            }
        }
        if i.prop {
            self.set_prop();
        }
        let me = self.me.p;
        for k in 0..self.chests.len() {
            let (p, open) = self.chests[k];
            if !open && (p - me).len() < 1.7 {
                self.chests[k].1 = true;
                self.give(p);
            }
            // They come down with the floor they stand on.
            if !self.site.solid(p - V3::UP * 0.1) && p.y > VOID {
                self.chests[k].0.y -= 0.16;
            }
        }
        self.lowest = self.lowest.min(storey(me.y).max(0));
        if me.y < -8.0 {
            self.hurt(9999.0, V3::ZERO, "THE LONG FALL");
        }
        if (me - self.boat).flat().len() < 2.4 && (me.y - self.boat.y).abs() < 3.0 {
            self.phase = Phase::Won(0);
            self.cues.push(Cue::Won);
        }
    }

    fn landed(&mut self, v: f32) {
        if self.pound {
            self.pound = false;
            let p = self.me.p - V3::UP * 0.5;
            let n = self.site.strike(p, 1.75, self.force * 0.7 + v * 2.6, V3::UP * -4.0);
            for id in self.site.bodies.list.iter().filter(|b| (b.pos - p).len() < b.radius + 1.0).map(|b| b.id).collect::<Vec<_>>() {
                self.site.strike_body(id, p, 1.4, self.force + v * 2.0);
            }
            self.cues.push(Cue::Pound(p));
            self.shake(p, 0.6);
            for f in &mut self.foes {
                let d = f.a.p - self.me.p;
                if d.len() < 3.2 {
                    f.hurt(30.0, d.flat().unit() * 6.0 + V3::UP * 4.0);
                }
            }
            // What breaks under it takes up some of the fall.
            if n > 0 {
                return self.fall(v - 4.5);
            }
        }
        self.fall(v);
    }

    fn fall(&mut self, v: f32) {
        let over = v - HARD - self.knees;
        if over > 0.0 {
            self.hurt(3.0 + over * 6.5, V3::ZERO, "THE FALL");
        }
    }

    fn blow(&mut self) {
        let (eye, aim) = (self.eye(), self.aim());
        // Quicker is harder.
        let pace = self.me.speed().dot(aim).max(0.0);
        let mut met = false;
        for f in &mut self.foes {
            let to = f.a.mid() - eye;
            if to.len() < REACH + f.a.r && to.unit().dot(aim) > 0.72 {
                f.hurt(self.force * 0.55 + pace * 1.6, aim.flat().unit() * (7.0 + pace * 0.4) + V3::UP * 4.0);
                self.cues.push(Cue::Hit(f.a.mid(), true));
                met = true;
            }
        }
        for (p, r) in self.wrecker.parts() {
            if !met && (p - eye).len() < r + REACH && (p - eye).unit().dot(aim) > 0.5 && self.wrecker.hurt(self.force * 0.35 + pace) {
                self.cues.push(Cue::Hit(eye + aim * 1.6, true));
                met = true;
            }
        }
        for k in &mut self.kegs {
            let to = k.p - eye;
            if to.len() < REACH && to.unit().dot(aim) > 0.75 {
                k.v = aim * 15.0 + V3::UP * 4.0;
                k.mine = true;
                self.cues.push(Cue::Hit(k.p, true));
                met = true;
            }
        }
        for s in &mut self.shots {
            let to = s.p - eye;
            if to.len() < REACH + 0.6 && to.unit().dot(aim) > 0.5 {
                s.v = aim * 20.0;
                met = true;
            }
        }
        if met {
            return;
        }
        if let Some((h, on)) = self.site.cast(eye, aim, REACH) {
            let p = eye + aim * (h.t + 0.3);
            let force = self.force + pace * 2.0;
            match on {
                None => {
                    self.site.strike(p, 0.85, force, aim * 3.0);
                }
                Some(id) => {
                    self.site.strike_body(id, p, 0.8, force);
                    if let Some(b) = self.site.bodies.list.iter_mut().find(|b| b.has(p) || b.id == id) {
                        b.mine = true;
                        b.push(p, aim * (b.mass.min(14.0) * 7.0));
                    }
                }
            }
            self.cues.push(Cue::Hit(p, false));
        }
    }

    /// A pole from the floor to whatever is above it.
    fn set_prop(&mut self) {
        let hit = self.site.world.cast(self.eye(), self.aim(), 7.0);
        let spot = hit.map(|h| cell(self.eye() + self.aim() * h.t + h.n * 0.5));
        let w = &self.site.world;
        let made = spot.filter(|_| self.props > 0).and_then(|mut c| {
            while w.at(c) == AIR && w.at([c[0], c[1] - 1, c[2]]) == AIR && c[1] > 1 {
                c[1] -= 1;
            }
            let high = (0..9).take_while(|k| w.at([c[0], c[1] + k, c[2]]) == AIR).count() as i32;
            let mine = (middle(c) - self.me.p).flat().len() < 0.9 && (c[1] as f32 - self.me.p.y).abs() < 9.0;
            (high > 0 && high < 9 && !mine).then_some((c, high))
        });
        let Some((c, high)) = made else {
            self.cues.push(Cue::None);
            return;
        };
        self.props -= 1;
        for k in 0..high {
            self.site.world.set([c[0], c[1] + k, c[2]], PROP, PILLAR);
        }
        self.cues.push(Cue::Propped(middle(c)));
    }

    fn give(&mut self, p: V3) {
        let lasting = [Gift::Cloak, Gift::Boots, Gift::Mallet, Gift::Heart, Gift::Knees];
        let g = if self.hp < self.most * 0.45 {
            Gift::Bread
        } else if self.rng.chance(0.6) {
            self.rng.pick(&lasting)
        } else {
            self.rng.pick(&[Gift::Bombs, Gift::Props])
        };
        match g {
            Gift::Bombs => self.bombs += 2,
            Gift::Props => self.props += 2,
            Gift::Bread => self.hp = (self.hp + 50.0).min(self.most),
            Gift::Cloak => self.legs.cloak += 0.4,
            Gift::Boots => self.legs.pace += 0.07,
            Gift::Mallet => self.force *= 1.3,
            Gift::Heart => {
                self.most += 25.0;
                self.hp += 25.0;
            }
            Gift::Knees => self.knees += 2.5,
        }
        self.gifts.push(g);
        self.cues.push(Cue::Got(g, p));
    }

    pub fn hurt(&mut self, much: f32, push: V3, why: &'static str) {
        if self.phase != Phase::Play || much <= 0.0 {
            return;
        }
        self.hp -= much;
        self.me.v += push;
        if push.y > 0.0 {
            self.me.ground = false;
        }
        self.hurt_flash = 16;
        self.cues.push(Cue::Hurt(much));
        if self.hp <= 0.0 {
            self.hp = 0.0;
            self.why = why;
            self.phase = Phase::Dead(0);
            self.cues.push(Cue::Died);
        }
    }

    /// What hits the player on its way down.
    fn falling(&mut self) {
        if self.phase != Phase::Play {
            return;
        }
        let me = self.me;
        for b in &mut self.site.bodies.list {
            if b.asleep || b.spent > 0 || self.me.on == Some(b.id) || (b.pos - me.mid()).len2() > (b.radius + 1.5) * (b.radius + 1.5) {
                continue;
            }
            let v = b.moving(me.mid()) - me.speed();
            let hit = [0.3, 0.9, 1.0].iter().any(|k| b.has(me.p + v3(0.0, me.h * k + 0.12, 0.0) - v.unit() * 0.15));
            if hit && v.len() > 5.0 {
                b.spent = 30;
                let much = ((v.len() - 4.0) * b.mass.cbrt() * 1.1).min(55.0);
                self.hurts.push((much, v.at_most(5.0).flat(), "FALLING STONE"));
            }
        }
    }

    fn blasted(&mut self, p: V3, r: f32) {
        self.shake(p, 1.1);
        let to = self.me.mid() - p;
        let k = 1.0 - to.len() / (r * 1.9);
        if k > 0.0 {
            self.hurts.push((42.0 * k, to.unit() * (13.0 * k) + V3::UP * (6.0 * k), "A BLAST"));
        }
        for f in &mut self.foes {
            let to = f.a.mid() - p;
            let k = 1.0 - to.len() / (r * 2.0);
            if k > 0.0 {
                f.hurt(90.0 * k, to.unit() * (14.0 * k) + V3::UP * (6.0 * k));
            }
        }
        if self.wrecker.parts().iter().any(|q| (q.0 - p).len() < q.1 + r) {
            self.wrecker.hurt(70.0);
        }
        for k in &mut self.kegs {
            let to = k.p - p;
            if to.len() < r * 1.5 {
                k.fuse = Some(k.fuse.unwrap_or(99).min(8));
                k.v += to.unit() * 6.0;
            }
        }
    }

    // ------------------------------------------------------ what lies about

    /// Something small that flies, bounces and rolls. True if it hit something.
    fn toss(site: &Site, p: &mut V3, v: &mut V3, r: f32, bounce: f32) -> bool {
        v.y -= GRAVITY * DT;
        let mut hit = false;
        let n = (v.len() * DT / 0.25).ceil().max(1.0);
        for _ in 0..n as i32 {
            let to = *p + *v * (DT / n);
            let met = |q: V3| site.world.touch(q).map(|t| t.1).or_else(|| site.bodies.over(q).and_then(|b| b.touch(b.inward(q)).map(|t| b.rot.apply(t.1))));
            let n = met(to - V3::UP * r).or_else(|| met(to + v.unit() * r));
            match n {
                Some(n) => {
                    let into = v.dot(n);
                    if into < 0.0 {
                        *v = (*v - n * into) * 0.86 - n * (into * bounce);
                    } else {
                        *p += n * 0.05;
                    }
                    hit = true;
                    break;
                }
                None => *p = to,
            }
        }
        hit
    }

    fn things(&mut self) {
        let mut bangs: Vec<(V3, f32, f32, bool)> = Vec::new();
        for k in &mut self.kegs {
            let hit = Run::toss(&self.site, &mut k.p, &mut k.v, 0.45, 0.3);
            // A hard knock sets one off.
            if hit && k.mine && k.v.len() > 6.5 && k.fuse.is_none_or(|f| f > 30) {
                k.fuse = Some(30);
            }
            if let Some(f) = &mut k.fuse {
                *f = f.saturating_sub(1);
                if *f == 0 {
                    bangs.push((k.p, 3.4, 105.0, k.mine));
                } else if *f % 30 == 0 {
                    self.cues.push(Cue::Fuse(k.p));
                }
            }
        }
        self.kegs.retain(|k| k.fuse != Some(0) && k.p.y > VOID);
        for b in &mut self.thrown {
            b.t += 1;
            Run::toss(&self.site, &mut b.p, &mut b.v, 0.18, 0.35);
            if b.t > 90 {
                bangs.push((b.p, 3.0, 95.0, true));
            }
        }
        self.thrown.retain(|b| b.t <= 90);
        let me = self.me.mid();
        let mut burst = Vec::new();
        for s in &mut self.shots {
            s.t += 1;
            s.v.y -= GRAVITY * 0.4 * DT;
            s.p += s.v * DT;
            if s.t > 3 && (self.site.solid(s.p) || (s.p - me).len() < 0.9 && self.phase == Phase::Play) || s.t > 300 {
                burst.push(s.p);
                s.t = 999;
            }
        }
        for f in &mut self.foes {
            if let Some(s) = self.shots.iter_mut().find(|s| s.t > 20 && s.t < 999 && (s.p - f.a.mid()).len() < 1.0) {
                f.hurt(30.0, s.v * 0.2);
                burst.push(s.p);
                s.t = 999;
            }
        }
        self.shots.retain(|s| s.t < 999);
        for p in burst {
            self.site.strike(p, 1.3, 18.0, V3::ZERO);
            for _ in 0..7 {
                let q = p + self.rng.ball() * 1.8;
                self.site.light(cell(q));
            }
            if (p - me).len() < 1.9 {
                self.hurts.push((11.0, (me - p).unit() * 3.0, "A FIREPOT"));
            }
            self.cues.push(Cue::Crash(p));
        }
        for (p, r, force, mine) in bangs {
            self.site.blast(p, r, force, mine);
        }
        // Whoever stands in a fire.
        if self.tick % 20 == 0 && self.phase == Phase::Play {
            let near = self.site.fires.iter().any(|f| (middle(f.0) - self.me.p - V3::UP * 0.3).len() < 1.15);
            if near {
                self.hurts.push((4.0, V3::ZERO, "FIRE"));
            }
        }
    }

    /// Stones from the sky, quakes, and more foes.
    fn sky(&mut self) {
        let calm = self.phase != Phase::Play;
        for n in &mut self.next {
            *n = n.saturating_sub(1);
        }
        if self.next[0] == 0 && self.n > 0 && !calm {
            self.next[0] = (self.rng.between(11.0, 17.0) * 60.0 / self.haste()) as u32;
            let a = self.rng.between(0.0, 6.28);
            let r = self.rng.between(2.0, 11.0);
            let way = v3(self.rng.between(-0.6, 0.6), -1.0, self.rng.between(-0.6, 0.6)).unit();
            let top = v3(MID + a.cos() * r, NY as f32 + 4.0, MID + a.sin() * r);
            if let Some(h) = self.site.world.cast(top, way, 90.0) {
                self.stars.push(Star { to: top + way * h.t, way, t: STAR });
                self.cues.push(Cue::Whistle(top + way * h.t));
            }
        }
        let mut hits = Vec::new();
        self.stars.retain_mut(|s| {
            s.t -= 1;
            if s.t == 0 {
                hits.push(*s);
            }
            s.t > 0
        });
        for s in hits {
            self.site.blast(s.to + s.way * 0.8, 3.1, 100.0, false);
        }
        if self.next[1] == 0 && self.n > 1 && !calm {
            self.next[1] = (self.rng.between(24.0, 36.0) * 60.0) as u32;
            self.quake = 200;
            self.cues.push(Cue::Quake);
        }
        if self.quake > 0 {
            self.quake -= 1;
            let k = (self.quake as f32 / 200.0 * 3.14).sin();
            let a = self.tick as f32 * 0.19;
            self.site.sway = v3(a.cos(), 0.0, (a * 0.7).sin()) * (0.05 * k);
            self.jolt = self.jolt.max(0.45 * k);
        } else {
            self.site.sway = V3::ZERO;
        }
        if self.next[2] == 0 && !calm {
            // Some climb in where the player is headed.
            self.next[2] = (self.rng.between(9.0, 15.0) * 60.0 / self.haste()) as u32;
            let k = (storey(self.me.p.y) - 1).clamp(0, self.storeys - 1);
            if self.foes.len() < 40 {
                let y = floor(k) + 1;
                for _ in 0..30 {
                    let c = [self.rng.int(21, 43), y, self.rng.int(21, 43)];
                    if crate::nav::footing(&self.site.world, c) && (middle(c) - self.me.p).len() > 9.0 {
                        let kind = if self.rng.chance(0.55) { Kind::Gnawer } else { Kind::Sapper };
                        self.foes.push(Foe::new(kind, middle(c) - V3::UP * 0.4));
                        break;
                    }
                }
            }
        }
    }

    /// The boat leaves, and the tower comes down behind it.
    fn sail(&mut self, t: u32) {
        let g = WAYS[self.gate];
        let out = v3(g[0] as f32, 0.0, g[1] as f32);
        let k = (t as f32 / 240.0).min(1.0);
        self.boat += (out * 7.5 + V3::UP * 2.6) * (k * k * DT) * if t < 420 { 1.0 } else { 0.0 };
        self.me.p = self.boat + V3::UP * 0.4 - out * 2.7;
        (self.me.v, self.me.carry, self.me.h) = (V3::ZERO, V3::ZERO, TALL);
        if t == 130 {
            let y = GROUND + 3;
            for (z, x, y) in (16..48).flat_map(|z| (16..48).flat_map(move |x| (y..y + 4).map(move |y| (z, x, y)))) {
                if out.x * (x as f32 - MID) + out.z * (z as f32 - MID) > -3.0 {
                    self.site.smash([x, y, z], V3::ZERO);
                }
            }
            self.site.loads.tire(3.0);
            self.site.stirs.push(Stir::Gave(v3(MID, y as f32, MID)));
        }
        let to = v3(MID, GROUND as f32 + self.storeys as f32 * 3.0, MID) - self.me.p;
        self.yaw += turn_to(self.yaw, to.yaw()) * 0.04;
        self.pitch += (to.y.atan2(to.flat().len()) - self.pitch) * 0.04;
    }
}
