//! Those who want the tower down, and what each of them does about it.

use crate::actor::*;
use crate::bodies::GRAVITY;
use crate::gen::*;
use crate::loads::MID;
use crate::maths::*;
use crate::nav::Nav;
use crate::run::*;
use crate::site::*;
use crate::stuff::*;
use crate::world::*;
use std::f32::consts::{FRAC_PI_2, TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Eats walls and piers.
    Gnawer,
    /// Sets kegs against them.
    Sapper,
    /// Runs into them, and into you.
    Ram,
    /// Flies about outside and throws fire.
    Kite,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Go,
    /// Busy with the wall there.
    Work(Cell),
    /// About to do something nasty.
    Wind,
    Charge(V3),
    Flee,
    Reel,
}

pub struct Foe {
    pub kind: Kind,
    pub a: Actor,
    pub hp: f32,
    pub yaw: f32,
    pub act: Act,
    /// Ticks in this act.
    pub t: u32,
    /// Has a keg on its back.
    pub laden: bool,
    pub flash: u32,
    /// How far it has walked, for its legs.
    pub stride: f32,
    path: Vec<Cell>,
    goal: Option<Cell>,
    think: u32,
    angry: bool,
}

impl Kind {
    pub fn name(self) -> &'static str {
        ["A GNAWER", "A SAPPER", "A RAM", "A KITE"][self as usize]
    }
    fn hp(self) -> f32 {
        [18.0, 30.0, 90.0, 22.0][self as usize]
    }
    fn size(self) -> (f32, f32) {
        [(0.38, 0.8), (0.36, 1.5), (0.7, 1.6), (0.5, 0.9)][self as usize]
    }
    pub fn worth(self) -> u32 {
        [10, 20, 50, 25][self as usize]
    }
}

impl Foe {
    pub fn new(kind: Kind, p: V3) -> Foe {
        let (r, h) = kind.size();
        Foe {
            kind,
            a: Actor::new(p, r, h),
            hp: kind.hp(),
            yaw: p.x,
            act: Act::Go,
            t: 0,
            laden: kind == Kind::Sapper,
            flash: 0,
            stride: 0.0,
            path: Vec::new(),
            goal: None,
            think: (p.x * 7.0 + p.z * 3.0) as u32 % 40,
            angry: false,
        }
    }

    pub fn hurt(&mut self, much: f32, push: V3) {
        self.hp -= much;
        self.flash = 8;
        self.angry = true;
        self.a.v += push * if self.kind == Kind::Ram { 0.3 } else { 1.0 };
        if self.kind != Kind::Ram || much > 40.0 {
            self.turn_to(Act::Reel);
        }
    }

    fn turn_to(&mut self, act: Act) {
        self.act = act;
        self.t = 0;
    }

    /// Something that holds the tower up, next to a place one can walk to.
    fn prey(nav: &mut Nav, s: &Site, at: V3, r: &mut Rng) -> Option<(Vec<Cell>, Cell)> {
        let w = &s.world;
        let mut skip = r.int(0, 40);
        let bears = |c: Cell| {
            let m = w.at(c);
            // Something that goes up all the way: a pier or a wall.
            m > HEART && of(m).bears > 0.8 && (0..5).all(|k| w.at([c[0], c[1] + k, c[2]]) != AIR)
        };
        let beside = |c: Cell| crate::shapes::WAYS.iter().map(|d| [c[0] + d[0], c[1], c[2] + d[1]]).find(|&n| bears(n));
        let level = at.y as i32;
        let skip = std::cell::Cell::new(std::mem::take(&mut skip));
        let path = nav.path(w, at, 900, |c| {
            let ok = (c[1] - level).abs() < 3 && beside(c).is_some();
            if ok {
                skip.set(skip.get() - 1);
            }
            ok && skip.get() < 0
        }, None)?;
        let end = path.last().copied().unwrap_or(cell(at + V3::UP * 0.2));
        beside(end).map(|c| (path, c))
    }

    /// Walks on along its path. True when it has arrived, or has none.
    fn walk(&mut self, near: &Near, pace: f32, dt: f32) -> bool {
        let mut want = V3::ZERO;
        while let Some(&c) = self.path.first() {
            let to = middle(c) - self.a.p;
            if to.flat().len() < 0.35 && to.y.abs() < 1.6 {
                self.path.remove(0);
                continue;
            }
            want = to.flat().unit();
            // A hop up, where the way goes up by a whole cell.
            if self.a.ground && self.a.bumped.is_some() && c[1] as f32 > self.a.p.y + 0.3 {
                self.a.v.y = 7.4;
            }
            break;
        }
        let there = self.path.is_empty();
        self.head(near, want * pace, 0.2, dt);
        there
    }

    fn head(&mut self, near: &Near, want: V3, grip: f32, dt: f32) {
        let grip = if self.a.ground { grip } else { grip * 0.2 };
        self.a.v.x += (want.x - self.a.v.x) * grip;
        self.a.v.z += (want.z - self.a.v.z) * grip;
        if want.len2() > 0.1 {
            self.yaw += turn_to(self.yaw, want.yaw()) * 0.2;
        }
        self.stride += self.a.v.flat().len() * dt;
        self.a.go(near, GRAVITY, dt);
    }

    fn face(&mut self, p: V3) {
        self.yaw += turn_to(self.yaw, (p - self.a.p).yaw()) * 0.2;
    }
}

impl Run {
    pub fn foes_step(&mut self) {
        let mut foes = std::mem::take(&mut self.foes);
        let me = self.me.p;
        for f in &mut foes {
            f.t += 1;
            f.flash = f.flash.saturating_sub(1);
            f.think = f.think.saturating_sub(1);
            if f.kind == Kind::Kite {
                self.kite(f);
                continue;
            }
            let near = Near::new(&self.site, f.a.p, 3.0);
            let to = me - f.a.p;
            let seen = to.len() < 13.0 && to.y.abs() < 3.0 && self.phase == Phase::Play && near.w.sees(f.a.mid(), self.me.mid());
            match f.act {
                Act::Reel => {
                    f.head(&near, V3::ZERO, 0.05, DT);
                    if f.t > 22 && f.a.ground {
                        f.turn_to(Act::Go);
                    }
                }
                Act::Flee => {
                    if f.walk(&near, 5.2, DT) || f.t > 260 {
                        f.turn_to(Act::Go);
                    }
                }
                Act::Go => match f.kind {
                    Kind::Ram if seen && f.think == 0 => {
                        f.turn_to(Act::Wind);
                        self.cues.push(Cue::Snort(f.a.p));
                    }
                    Kind::Gnawer if seen && to.len() < 6.0 => {
                        // Only when there is somebody to bite.
                        let way = to.flat().unit();
                        if to.len() < 1.5 && f.think == 0 {
                            f.think = 50;
                            self.hurts.push((8.0, way * 3.0, "A GNAWER"));
                            self.cues.push(Cue::Bite(f.a.p));
                        }
                        if f.a.bumped.is_some() && f.a.ground {
                            f.a.v.y = 7.0;
                        }
                        f.head(&near, way * if to.len() > 1.1 { 5.0 } else { 0.0 }, 0.12, DT);
                    }
                    _ => {
                        let there = f.walk(&near, if f.kind == Kind::Ram { 2.4 } else { 3.8 }, DT);
                        if there {
                            match f.goal.take() {
                                Some(c) if near.w.at(c) != AIR && (middle(c) - f.a.mid()).flat().len() < 2.2 => {
                                    f.turn_to(if f.kind == Kind::Ram { Act::Wind } else { Act::Work(c) });
                                    f.goal = Some(c);
                                }
                                _ if f.think == 0 => {
                                    f.think = 30;
                                    if let Some((p, c)) = Foe::prey(&mut self.nav, &self.site, f.a.p, &mut self.rng) {
                                        (f.path, f.goal) = (p, Some(c));
                                    }
                                }
                                _ => {}
                            }
                        } else if f.t % 240 == 239 {
                            // It gets nowhere.
                            f.path.clear();
                            f.goal = None;
                        }
                    }
                },
                Act::Work(c) => {
                    f.face(middle(c));
                    f.head(&near, V3::ZERO, 0.3, DT);
                    let gone = self.site.world.at(c) == AIR;
                    if gone || seen && to.len() < 4.0 && f.kind == Kind::Gnawer {
                        f.goal = None;
                        f.turn_to(Act::Go);
                    } else if f.kind == Kind::Gnawer {
                        if f.t % 24 == 0 {
                            let k = self.haste();
                            self.site.strike(middle(c), 0.7, 5.5 * k, V3::ZERO);
                            self.cues.push(Cue::Gnaw(middle(c)));
                        }
                    } else if f.t > 50 {
                        if f.laden {
                            f.laden = false;
                            let at = f.a.p + (middle(c) - f.a.p).flat().unit() * 0.35;
                            self.kegs.push(Keg { p: at + V3::UP * 0.45, v: V3::ZERO, fuse: Some(300), mine: false });
                            self.cues.push(Cue::Fuse(at));
                        }
                        // Away from it, as far as one gets.
                        let from = f.a.p;
                        f.path = self.nav.path(&self.site.world, f.a.p, 700, |n| (middle(n) - from).len() > 10.0, Some(from + (from - middle(c)) * 6.0)).unwrap_or_default();
                        f.goal = None;
                        f.turn_to(Act::Flee);
                    }
                    if f.kind == Kind::Sapper && !f.laden && f.t > 400 {
                        f.turn_to(Act::Go);
                    }
                }
                Act::Wind => {
                    let at = if seen { me } else { f.goal.map_or(me, middle) };
                    f.face(at);
                    f.head(&near, -(at - f.a.p).flat().unit() * 0.9, 0.2, DT);
                    if f.t > 48 {
                        let way = (at - f.a.p).flat().unit();
                        f.turn_to(Act::Charge(way));
                        f.goal = None;
                    }
                }
                Act::Charge(way) => {
                    f.head(&near, way * 11.5, 0.12, DT);
                    if to.len() < 1.7 && self.phase == Phase::Play {
                        self.hurts.push((24.0, way * 9.0 + V3::UP * 4.5, "A RAM"));
                        f.turn_to(Act::Reel);
                    } else if f.a.bumped.is_some() && f.t > 6 {
                        let at = f.a.mid() + way * 1.2;
                        self.site.strike(at, 1.7, 62.0, way * 6.0);
                        self.cues.push(Cue::Crash(at));
                        if f.t > 14 {
                            f.a.v = -way * 3.0;
                            f.think = 80;
                            f.turn_to(Act::Reel);
                        }
                    } else if f.t > 100 {
                        f.think = 60;
                        f.turn_to(Act::Go);
                    }
                }
            }
            // A sapper has another keg after a while.
            if f.kind == Kind::Sapper && !f.laden && f.t > 700 {
                f.laden = true;
                f.turn_to(Act::Go);
            }
            if f.a.landed > 15.0 {
                f.hp -= (f.a.landed - 15.0) * 9.0;
            }
            if f.a.stuck {
                f.hp -= 0.5;
            }
        }
        self.crush(&mut foes);
        foes.retain(|f| {
            if f.a.p.y < 0.0 {
                self.cues.push(Cue::Slain(f.a.p, f.kind));
                self.felled += f.kind.worth() * f.angry as u32;
                return false;
            }
            if f.hp <= 0.0 {
                self.cues.push(Cue::Slain(f.a.mid(), f.kind));
                self.felled += f.kind.worth();
                if f.laden {
                    self.kegs.push(Keg { p: f.a.mid(), v: f.a.v * 0.5 + V3::UP * 3.0, fuse: None, mine: false });
                }
            }
            f.hp > 0.0
        });
        foes.append(&mut self.foes);
        self.foes = foes;
    }

    fn kite(&mut self, f: &mut Foe) {
        let me = self.me.p;
        let near = Near::new(&self.site, f.a.p, 3.0);
        let off = f.a.p - v3(MID, 0.0, MID);
        let a = off.z.atan2(off.x);
        let to = self.me.mid() - f.a.p;
        match f.act {
            Act::Wind => {
                f.face(me);
                f.a.fly(&near, V3::UP * 0.5, 0.06, DT);
                if f.t > 45 {
                    // Leads a little, and lobs it.
                    let d = to.len();
                    let t = (d / 17.0).max(0.3);
                    let aim = to + self.me.speed() * (t * 0.5);
                    let v = aim * (1.0 / t) + V3::UP * (GRAVITY * 0.4 * t * 0.5);
                    self.shots.push(Shot { p: f.a.p, v, t: 0 });
                    self.cues.push(Cue::Throw(f.a.p));
                    f.think = 170;
                    f.turn_to(Act::Go);
                }
            }
            Act::Reel => {
                f.a.fly(&near, v3(0.0, -4.0, 0.0), 0.05, DT);
                if f.t > 40 {
                    f.turn_to(Act::Go);
                }
            }
            _ => {
                // Round and round, at the height at which somebody is.
                let next = a + 0.5;
                let r = 19.0 + (self.tick as f32 * 0.01 + f.hp).sin() * 2.0;
                let goal = v3(MID + next.cos() * r, me.y + 2.0 + (self.tick as f32 * 0.03).sin(), MID + next.sin() * r);
                let want = (goal - f.a.p).at_most(1.0) * 7.0;
                f.a.fly(&near, want, 0.05, DT);
                f.yaw += turn_to(f.yaw, want.yaw()) * 0.1;
                if f.think == 0 && to.len() < 26.0 && self.site.world.sees(f.a.p, self.me.mid()) && self.phase == Phase::Play {
                    f.turn_to(Act::Wind);
                }
            }
        }
    }

    /// What falls on them, and what they are hit with.
    fn crush(&mut self, foes: &mut [Foe]) {
        for b in &mut self.site.bodies.list {
            if b.asleep || b.spent > 0 {
                continue;
            }
            for f in foes.iter_mut() {
                let p = f.a.mid();
                if (b.pos - p).len2() > (b.radius + 1.5) * (b.radius + 1.5) {
                    continue;
                }
                let v = b.moving(p) - f.a.speed();
                let hit = [0.2, 0.6, 1.0].iter().any(|k| b.has(f.a.p + v3(0.0, f.a.h * k + 0.1, 0.0) - v.unit() * 0.2));
                if hit && v.len() > 4.0 {
                    f.hurt((v.len() - 3.0) * b.mass.cbrt() * 3.0, v.at_most(6.0));
                    b.spent = 12;
                }
            }
        }
    }
}

/// The giant that walks round the tower and beats on it.
pub struct Wrecker {
    /// Where on its round it is, and where it is going to.
    pub angle: f32,
    to: f32,
    pub hp: f32,
    pub act: Swing,
    pub t: u32,
    pub stride: f32,
    pub flash: u32,
    /// Where it is about to hit.
    pub aim: V3,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Swing {
    /// Not there yet.
    Sleep,
    Walk,
    Raise,
    Hit,
    /// Going down for good.
    Fall,
}

pub const TALL: f32 = 17.0;
const ROUND: f32 = 20.0;
pub const RAISE: u32 = 70;

impl Wrecker {
    pub fn new(angle: f32) -> Wrecker {
        Wrecker { angle, to: angle, hp: 320.0, act: Swing::Sleep, t: 0, stride: 0.0, flash: 0, aim: V3::ZERO, y: GROUND as f32 + 1.0 }
    }
    pub fn at(&self) -> V3 {
        v3(MID + self.angle.cos() * ROUND, self.y, MID + self.angle.sin() * ROUND)
    }
    /// Which way it looks: at the tower.
    pub fn yaw(&self) -> f32 {
        (v3(MID, 0.0, MID) - self.at().flat()).yaw()
    }
    /// Its trunk and its head, as balls.
    pub fn parts(&self) -> [(V3, f32); 4] {
        let p = self.at();
        [(p + V3::UP * 3.0, 2.0), (p + V3::UP * 7.5, 2.9), (p + V3::UP * 11.5, 3.1), (p + V3::UP * 15.5, 1.7)]
    }
    pub fn hurt(&mut self, much: f32) -> bool {
        if matches!(self.act, Swing::Sleep | Swing::Fall) {
            return false;
        }
        self.hp -= much;
        self.flash = 10;
        true
    }
}

impl Run {
    pub fn wrecker_step(&mut self) {
        // It warms to its work.
        let k = self.haste() * (0.5 + self.tick as f32 / 9000.0).min(1.4);
        let mut shook = None;
        let g = &mut self.wrecker;
        g.t += 1;
        g.flash = g.flash.saturating_sub(1);
        match g.act {
            Swing::Sleep => {
                if g.t as f32 > 60.0 * 7.0 {
                    g.act = Swing::Walk;
                    g.t = 0;
                    self.cues.push(Cue::Roar(g.at()));
                }
                return;
            }
            Swing::Walk => {
                let d = turn_to(g.angle, g.to);
                let step = d.clamp(-0.0032, 0.0032) * k;
                g.angle += step;
                let was = g.stride;
                g.stride += step.abs() * ROUND * 0.35;
                if (was / FRAC_PI_2) as i32 != (g.stride / FRAC_PI_2) as i32 {
                    self.cues.push(Cue::Stomp(g.at()));
                }
                if d.abs() < 0.01 && g.t as f32 * k > 100.0 {
                    let a = g.angle + self.rng.between(-0.16, 0.16);
                    let y = GROUND as f32 + self.rng.between(2.5, 11.5);
                    // As deep as it is still there.
                    let from = v3(MID + a.cos() * 17.0, y, MID + a.sin() * 17.0);
                    let way = v3(-a.cos(), 0.0, -a.sin());
                    let deep = self.site.world.cast(from, way, 17.0).map_or(6.0, |h| h.t + 0.6);
                    g.aim = from + way * deep;
                    g.act = Swing::Raise;
                    g.t = 0;
                    self.cues.push(Cue::Heave(g.at()));
                }
            }
            Swing::Raise => {
                if g.t > RAISE {
                    g.act = Swing::Hit;
                    g.t = 0;
                    let p = g.aim;
                    let a = g.angle;
                    self.site.strike(p, 2.5, 88.0, v3(-a.cos(), 0.1, -a.sin()) * 7.0);
                    self.cues.push(Cue::Slam(p));
                    shook = Some(p);
                    let d = self.me.mid() - p;
                    if d.len() < 3.6 {
                        self.hurts.push((34.0, d.unit() * 8.0 + V3::UP * 4.0, "THE WRECKER"));
                    }
                }
            }
            Swing::Hit => {
                if g.t > 40 {
                    g.act = Swing::Walk;
                    g.t = 0;
                    // It keeps to one side for a while, so that the tower leans.
                    let by = if self.rng.chance(0.25) { self.rng.between(1.2, 2.4) } else { self.rng.between(-0.55, 0.55) };
                    g.to = (g.angle + by) % TAU;
                }
            }
            Swing::Fall => {
                g.y -= 0.02 + g.t as f32 * 0.004;
                return;
            }
        }
        // It walks on what there is of the island, stones come down on it, and
        // it doesn't care for whoever stands at its feet.
        let parts = g.parts();
        for b in &mut self.site.bodies.list {
            if b.asleep || b.spent > 0 {
                continue;
            }
            let Some(p) = parts.iter().find(|p| (p.0 - b.pos).len() < p.1 + b.radius.min(3.0)) else { continue };
            let v = b.vel.len();
            if v > 6.0 {
                g.hurt(((v - 4.0) * b.mass.cbrt() * if b.mine { 1.4 } else { 0.35 }).min(70.0));
                b.spent = 40;
                let out = (b.pos - p.0).unit();
                b.push(b.pos - out * b.radius * 0.5, out * (b.mass * 5.0));
                self.cues.push(Cue::Clang(p.0));
            }
        }
        let foot = (self.me.p - g.at()).flat();
        if foot.len() < 2.3 && self.me.p.y < g.y + TALL {
            self.me.p += foot.unit() * 0.12;
            if g.act == Swing::Walk && self.tick % 40 == 0 {
                self.hurts.push((12.0, foot.unit() * 7.0 + V3::UP * 3.0, "THE WRECKER'S FOOT"));
            }
        }
        if g.hp <= 0.0 {
            g.act = Swing::Fall;
            g.t = 0;
            self.felled += 300;
            self.cues.push(Cue::Felled(g.at()));
        }
        if let Some(p) = shook {
            self.shake(p, 1.0);
        }
    }
}
