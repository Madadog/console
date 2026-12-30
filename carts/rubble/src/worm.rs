//! The worm: a head and a long tail that follows it, eating its way through
//! the floor and the roof of its hall. It bursts out from below, leaps, sweeps
//! along the floor, spits, and brings the roof down. Plates cover its head
//! except when its mouth is open; the last link of its tail is the soft one.
//! The slab before the way out is too much for its teeth.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;
use std::collections::VecDeque;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

pub(crate) const BREACH: u32 = 0;
pub(crate) const LEAP: u32 = 1;
pub(crate) const SWEEP: u32 = 2;
pub(crate) const SPIT: u32 = 3;
pub(crate) const CLIMB: u32 = 4;
/// From here up it is in the roof.
pub(crate) const QUAKE: u32 = 5;
pub(crate) const DIVE: u32 = 6;

/// How many links its tail has in each phase.
pub(crate) const LINKS: [u32; 3] = [10, 8, 6];
/// Cells from one link to the next, and between two marks of its trail.
const GAP: f32 = 11.0;
const MARK: f32 = 2.0;
/// Trail kept beyond its tail, for backing out of a hole.
const SPARE: usize = 40;
/// How far under the floor it swims, and how wide it digs.
const DEPTH: f32 = 17.0;
const BORE: f32 = 9.0;
/// What pulls it down in the air: less than most, big as it is.
const PULL: f32 = 500.0;

/// Where it is at home: the ground it can dig from side to side, the hall
/// from wall to wall, the level of the floor, and how high it swims in the
/// roof.
#[derive(Clone, Copy, Default)]
struct Home {
    dig: (f32, f32),
    hall: (f32, f32),
    floor: f32,
    roof: f32,
}

#[derive(Clone, Default)]
pub struct Worm {
    /// Where its head has been, the latest first.
    trail: VecDeque<(f32, f32)>,
    /// Which way its head points.
    pub dir: f32,
    home: Home,
    /// Whether it is in the roof.
    pub up: bool,
    /// Whether it lies there like a rope.
    limp: bool,
    /// Its health when last looked at.
    was: f32,
}

impl Worm {
    /// Whether it can eat what is at a place: not the ground under the way out
    /// or the way in, nor anything around them.
    fn can_dig(&self, x: f32, y: f32) -> bool {
        let h = &self.home;
        let level = y < h.floor - 60.0;
        let (a, b) = if level { h.hall } else { h.dig };
        x > a && x < b && y > h.roof - 4.0 && y < h.floor + DEPTH + 3.0
    }

    /// Whether rubble can't fall on what is at this height.
    pub(crate) fn covers(&self, y: f32) -> bool {
        self.up || y > self.home.floor - 4.0
    }

    /// A place `far` behind its head.
    fn along(&self, head: (f32, f32), far: f32) -> (f32, f32) {
        let Some(&first) = self.trail.front() else { return head };
        let near = (first.0 - head.0).hypot(first.1 - head.1);
        let mix = |a: (f32, f32), b: (f32, f32), k: f32| (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
        if far < near {
            return mix(head, first, far / near);
        }
        let k = (far - near) / MARK;
        let last = self.trail.len() - 1;
        let i = (k as usize).min(last);
        mix(self.trail[i], self.trail[(i + 1).min(last)], k.fract())
    }

    /// Lays its trail anew through these places, from its head back.
    fn lay(&mut self, way: &[(f32, f32)]) {
        self.trail.clear();
        for w in way.windows(2) {
            let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let n = (dx.hypot(dy) / MARK).ceil().max(1.0);
            self.trail.extend((0..n as i32).map(|i| (w[0].0 + dx * i as f32 / n, w[0].1 + dy * i as f32 / n)));
        }
    }
}

impl Mob {
    /// Whether this is a link of a worm's tail. Links do nothing by
    /// themselves: the head moves them, and feels what they take.
    pub fn link(&self) -> bool {
        self.kind == Foe::Worm && self.thrall
    }

    /// Whether a worm's mouth stands open.
    pub(crate) fn agape(&self) -> bool {
        self.kind == Foe::Worm
            && match self.act {
                Act::Wind => self.pick == SPIT && self.t > 18,
                Act::Charge => self.pick != SWEEP,
                Act::Strike => self.pick == SPIT,
                Act::Stagger => true,
                _ => false,
            }
    }

    /// What of a blow gets through a worm's plates.
    pub(crate) fn worm_hide(&self, dir: f32, vx: f32, vy: f32, blunt: bool) -> f32 {
        if self.link() {
            return if self.leap.is_some() { 1.6 } else { 0.85 };
        }
        if self.agape() {
            1.4
        } else if !blunt && vx * dir.cos() + vy * dir.sin() < 0.0 {
            0.3
        } else {
            0.8
        }
    }
}

impl Run {
    pub(crate) fn worm(&mut self, m: &mut Mob, l: &Look) {
        if self.hunt.worm.trail.is_empty() {
            self.hatch(m);
        }
        let haste = [1.0, 0.86, 0.74][m.phase.min(2) as usize];
        let (x, y) = m.a.mid();
        let home = self.hunt.worm.home;
        let band = if self.hunt.worm.up { home.roof } else { home.floor + DEPTH };
        // It needs no floor to roar or to be stunned on.
        m.a.ground = true;
        match m.act {
            Act::Roam => self.lurk(m, l, haste),
            Act::Hide => {
                // On its way to where it means to come out.
                if matches!(m.pick, BREACH | DIVE) {
                    m.aim.0 = self.within(x + l.dx);
                }
                self.swim(m, (m.aim.0, band), 165.0 / haste, 0.13);
                if (x - m.aim.0).abs() < 14.0 && (y - band).abs() < 12.0 || m.t > 100 {
                    m.aim = (self.within(if m.t > 100 { x } else { m.aim.0 }), if self.hunt.worm.up { self.under_roof(m.aim.0) as f32 } else { self.ground_at(m.aim.0) });
                    self.begin(m, Act::Wind);
                }
            }
            Act::Wind => self.worm_winds(m, l, haste, band),
            Act::Charge if m.pick == SWEEP => {
                // Out, along the floor, and back in.
                let to = m.leap.unwrap_or(x);
                let on = (to - x) * m.a.face > 0.0 && m.t < 130;
                let goal = if on { (x + m.a.face * 30.0, home.floor - 7.0) } else { (x + m.a.face * 40.0, home.floor + DEPTH + 10.0) };
                self.swim(m, goal, (170.0 + 18.0 * m.phase as f32) / haste.max(0.86), 0.12);
                if m.t % 4 == 0 && y < home.floor {
                    self.world.throw(x as i32, home.floor as i32 - 3, cell(GRAVEL, 8), -m.a.vx * 0.3, -90.0);
                }
                self.snap(m, 10.0);
                if !on && y > home.floor + 8.0 {
                    m.leap = None;
                    self.begin(m, Act::Roam);
                }
            }
            Act::Charge => self.worm_flies(m),
            Act::Hurl => {
                // Round and round over the player's head: the roof comes down.
                let round = m.t as f32 * 0.11;
                self.swim(m, (self.within(x + l.dx + round.sin() * 60.0), home.roof + round.cos() * 5.0), 130.0, 0.16);
                if m.t % 46 == 6 {
                    self.cues.push(Cue::Quake(x, y));
                    self.quake_roof(2, 44.0, 44);
                }
                // Once, and later on twice.
                if m.t > if m.phase > 0 { 74 } else { 44 } {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Strike if m.pick == SPIT && y < home.floor => {
                // Spent: it hangs there with its mouth open.
                (m.a.vx, m.a.vy) = (0.0, if y < home.floor - 13.0 { 12.0 } else { 0.0 });
                if self.beat(m, 66) {
                    self.begin(m, Act::Back);
                }
            }
            Act::Strike => {
                self.swim(m, (x + 40.0 * m.a.face, band), 70.0, 0.08);
                if self.beat(m, 30) {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Back => {
                // Back down the hole it came out of.
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                let w = &mut self.hunt.worm;
                w.trail.pop_front();
                if let (Some(&to), Some(&next)) = (w.trail.front(), w.trail.get(3)) {
                    w.dir = (to.1 - next.1).atan2(to.0 - next.0);
                    (m.a.x, m.a.y) = (to.0 - m.a.w as f32 / 2.0, to.1 - m.a.h as f32 / 2.0);
                }
                if y > home.floor + DEPTH - 4.0 || m.t > 50 {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Stagger => self.flop(m, l),
        }
    }

    // ------------------------------------------------------------- under ground

    /// A place it can come out of, as close to `x` as there is.
    fn within(&self, x: f32) -> f32 {
        let (a, b) = self.hunt.worm.home.dig;
        x.clamp(a + 6.0, b - 6.0)
    }

    /// The level of the ground at `x`, as it is.
    fn ground_at(&self, x: f32) -> f32 {
        let floor = self.hunt.worm.home.floor as i32;
        (floor - 24..floor + 26).find(|&y| !matches!(self.world.grid.kind(x as i32, y), Kind::Empty | Kind::Gas)).unwrap_or(floor) as f32
    }

    /// To and fro under the player, or over them, until it has a mind to come
    /// out.
    fn lurk(&mut self, m: &mut Mob, l: &Look, haste: f32) {
        let (x, _) = m.a.mid();
        let Worm { home, up, .. } = self.hunt.worm;
        let (px, py) = (x + l.dx, m.a.mid().1 + l.dy);
        // Not into those who have come down its holes.
        let off = if !up && py > home.floor + 2.0 { -l.toward * 95.0 } else { (m.t as f32 * 0.045).sin() * 75.0 };
        let band = if up { home.roof } else { home.floor + DEPTH };
        self.swim(m, (self.within(px + off), band), 100.0 / haste, 0.09);
        if (m.t as f32) < 70.0 * haste {
            return;
        }
        let safe = !self.hunt.worm.can_dig(px, home.floor + 8.0);
        let n = if up {
            if m.pick != QUAKE { QUAKE } else { DIVE }
        } else if safe && m.flinch > 0 {
            self.one_of(m, &[SPIT, CLIMB])
        } else if safe {
            self.one_of(m, &[LEAP, SPIT, CLIMB])
        } else {
            self.one_of(m, &[BREACH, LEAP, SWEEP, SPIT, CLIMB])
        };
        m.pick = n;
        if n == QUAKE {
            return self.begin(m, Act::Wind);
        }
        // From the side with more room.
        let far = [0.0, 100.0, 125.0, 92.0, 46.0, 0.0, 0.0][n as usize];
        let (a, b) = home.dig;
        let side = if px - a < far + 20.0 {
            1.0
        } else if b - px < far + 20.0 {
            -1.0
        } else {
            -l.toward
        };
        m.aim.0 = self.within(px + side * far);
        self.begin(m, Act::Hide);
    }

    /// Turns its head towards a place, goes on, and eats what is in its way.
    fn swim(&mut self, m: &mut Mob, to: (f32, f32), speed: f32, turn: f32) {
        let (x, y) = m.a.mid();
        let off = (to.1 - y).atan2(to.0 - x) - self.hunt.worm.dir;
        let dir = self.hunt.worm.dir + ((off + PI).rem_euclid(TAU) - PI).clamp(-turn, turn);
        self.head_on(m, dir.cos() * speed, dir.sin() * speed);
        // It stays within its ground, and bedrock turns it aside.
        let home = self.hunt.worm.home;
        if y > home.floor + DEPTH + 2.0 && m.a.vy > 0.0 || y < home.roof - 3.0 && m.a.vy < 0.0 {
            m.a.vy = 0.0;
        }
        for (dx, dy) in [(m.a.vx, 0.0), (0.0, m.a.vy)] {
            let d = dx.hypot(dy).max(1.0);
            if self.world.grid.mat((x + dx / d * BORE) as i32, (y + dy / d * BORE) as i32) == BEDROCK {
                (m.a.vx, m.a.vy) = if dx != 0.0 { (0.0, m.a.vy) } else { (m.a.vx, 0.0) };
            }
        }
        self.eat(m);
    }

    /// Sets its speed, and points its head that way.
    fn head_on(&mut self, m: &mut Mob, vx: f32, vy: f32) {
        (m.a.vx, m.a.vy) = (vx, vy);
        self.hunt.worm.dir = vy.atan2(vx);
        m.a.face = if vx < 0.0 { -1.0 } else { 1.0 };
    }

    /// Eats the rock, and whatever else there is, ahead of it.
    fn eat(&mut self, m: &Mob) {
        if m.t % 2 == 1 {
            return;
        }
        let (x, y) = m.a.mid();
        let (c, s) = (self.hunt.worm.dir.cos(), self.hunt.worm.dir.sin());
        let (dx, dy) = (x + c * 5.0, y + s * 5.0);
        if self.hunt.worm.can_dig(dx, dy) && self.world.carve(dx, dy, BORE, 4, -c * 40.0, -s * 40.0) > 24 && self.ticks.is_multiple_of(6) {
            self.fx.push(Fx::Crack(dx, dy, 12));
        }
    }

    // -------------------------------------------------------------- coming out

    /// The ground stirs where it will come out; its head is already out of
    /// it when it means to spit.
    fn worm_winds(&mut self, m: &mut Mob, l: &Look, haste: f32, band: f32) {
        let (x, y) = m.a.mid();
        let home = self.hunt.worm.home;
        let toward = l.toward;
        let long = haste * [44.0, 40.0, 42.0, 58.0, 38.0, 34.0, 44.0][m.pick.min(6) as usize];
        if m.pick == SPIT {
            // Up out of the ground, then round to face the player.
            let want = home.floor - 26.0;
            let aim = -FRAC_PI_2 + if y > home.floor - 8.0 { 0.0 } else { toward * 1.1 };
            let off = (aim - self.hunt.worm.dir + PI).rem_euclid(TAU) - PI;
            self.hunt.worm.dir += off.clamp(-0.14, 0.14);
            m.a.face = if self.hunt.worm.dir.cos() < 0.0 { -1.0 } else { 1.0 };
            (m.a.vx, m.a.vy) = ((m.aim.0 - x) * 4.0, ((want - y) * 6.0).clamp(-150.0, 60.0));
            if y > want + 4.0 {
                self.eat(m);
            }
        } else {
            self.swim(m, (m.aim.0, band), 62.0, 0.13);
            if self.hunt.worm.up {
                // Dust and grit trickle from the roof.
                if m.t % 3 == 0 && m.pick == DIVE {
                    self.world.throw(m.aim.0 as i32 + m.t % 13 - 6, self.under_roof(m.aim.0), cell(GRAVEL, 9), 0.0, 20.0);
                }
            } else if m.t % 3 == 0 {
                let push = if matches!(m.pick, LEAP | SWEEP) { toward * 70.0 } else { 0.0 };
                self.world.throw(m.aim.0 as i32 + (m.t * 7) % 17 - 8, m.aim.1 as i32 - 1, cell(GRAVEL, 8), push + (m.t % 7) as f32 * 9.0 - 27.0, -70.0 - (m.t % 5) as f32 * 14.0);
            }
        }
        if (m.t as f32) < long {
            return;
        }
        if m.pick == SPIT {
            return self.spew(m, l);
        }
        self.cues.push(Cue::Quake(x, m.aim.1));
        let pull = PULL * self.world.floor.gravity();
        let up = |h: f32| (2.0 * pull * h).sqrt();
        match m.pick {
            BREACH => self.head_on(m, toward * 58.0, -up(y - home.floor + 78.0)),
            LEAP => {
                // Down on where the player stands.
                let v = up(y - home.floor + 62.0);
                let to = l.dx.clamp(-150.0, 150.0);
                m.aim.0 = x + to;
                self.head_on(m, to * pull / (2.0 * v) * 1.04, -v);
            }
            SWEEP => {
                let (a, b) = home.dig;
                m.leap = Some((x + toward * 235.0).clamp(a + 24.0, b - 24.0));
                self.head_on(m, toward * 90.0, -120.0);
            }
            CLIMB => self.head_on(m, 0.0, -up(y - home.roof + 24.0)),
            QUAKE => return self.begin(m, Act::Hurl),
            _ => {
                self.hunt.worm.up = false;
                self.head_on(m, 0.0, 130.0);
            }
        }
        self.begin(m, Act::Charge);
    }

    /// The highest open cell under the roof at `x`.
    fn under_roof(&self, x: f32) -> i32 {
        let Home { floor, roof, .. } = self.hunt.worm.home;
        self.ceiling(x, floor - 24.0, (floor - roof) as i32).map_or(roof as i32 + 12, |y| y + 1)
    }

    /// Through the air, and into the ground or the roof.
    fn worm_flies(&mut self, m: &mut Mob) {
        let home = self.hunt.worm.home;
        let vy = m.a.vy + PULL * self.world.floor.gravity() * DT;
        self.head_on(m, m.a.vx, vy);
        let (x, y) = m.a.mid();
        if (x - home.hall.0) * m.a.vx.signum() < 0.0 && x < home.hall.0 || x > home.hall.1 && m.a.vx > 0.0 {
            m.a.vx = 0.0;
        }
        self.eat(m);
        self.snap(m, 12.0);
        if m.pick == CLIMB {
            if y < home.roof + 5.0 || vy > 0.0 {
                self.hunt.worm.up = y < home.roof + 40.0;
                self.begin(m, Act::Roam);
            }
        } else if vy > 0.0 && y > home.floor - 7.0 && (!self.hunt.worm.can_dig(x, home.floor + 8.0) || self.world.grid.mat(x as i32, home.floor as i32 + 8) == BEDROCK) {
            // The slab holds, and its teeth don't.
            self.cues.extend([Cue::Quake(x, y), Cue::Block(x, y)]);
            self.world.spray(x, home.floor - 3.0, BONE, 10, 130.0);
            m.a.vy = -120.0;
            m.flinch = 300;
            self.begin(m, Act::Stagger);
        } else if vy > 0.0 && y > home.floor + 9.0 {
            self.begin(m, Act::Roam);
        } else if vy < 0.0 && y < home.roof {
            m.a.vy = 0.0;
        }
    }

    /// Whoever its head runs into.
    fn snap(&mut self, m: &mut Mob, dmg: f32) {
        if m.a.overlaps(&self.p.a, 0.0) {
            let side = if m.a.vx.abs() > 40.0 { m.a.vx.signum() } else { (self.p.a.mid().0 - m.a.mid().0).signum() };
            self.maul(m, dmg, side * 170.0, -170.0);
        }
    }

    /// Acid in an arc, and what it has been eating.
    fn spew(&mut self, m: &mut Mob, l: &Look) {
        let (c, s) = (self.hunt.worm.dir.cos(), self.hunt.worm.dir.sin());
        let (x, y) = (m.a.mid().0 + c * 11.0, m.a.mid().1 + s * 11.0);
        let (dx, dy) = (l.dx - c * 11.0, l.dy - s * 11.0);
        for k in 0..3 + m.phase as i32 {
            let t = 0.62 + 0.1 * k as f32;
            let to = dx + (k as f32 - 1.0) * 22.0 * l.toward;
            self.shoot(m, ShotKind::Spit, x, y, to / t, dy / t - 160.0 * t, 200, 7.0);
        }
        for k in 0..1 + m.phase as i32 {
            let cells = (0..81).map(|i| if (i % 9 - 4i32).pow(2) + (i / 9 - 4i32).pow(2) < 19 { cell(STONE, 6 + (i % 5) as u8) } else { 0 }).collect();
            let t = 0.75 + 0.16 * k as f32;
            let v = Vector::new(dx / t, dy / t - 0.5 * GRAVITY * self.world.floor.gravity() * t);
            self.world.add_body(9, 9, cells, Place::at(x, y - 3.0), v, 3.0, None);
        }
        for _ in 0..26 {
            let r = self.world.grid.rand();
            self.world.throw(x as i32, y as i32, cell(GRAVEL, (r & 15) as u8), c * 150.0 + (r >> 4 & 127) as f32 - 63.0, s * 150.0 - (r >> 11 & 127) as f32);
        }
        self.begin(m, Act::Strike);
    }

    // ----------------------------------------------------------------- stunned

    /// Stunned, it is no use to anyone under the ground: it heaves itself out
    /// and lies there like a rope.
    fn flop(&mut self, m: &mut Mob, l: &Look) {
        let home = self.hunt.worm.home;
        let pull = PULL * self.world.floor.gravity();
        let (x, y) = m.a.mid();
        if m.t == 1 {
            (self.hunt.worm.limp, self.hunt.worm.up, m.leap) = (true, false, None);
            m.a.vx = l.toward * 30.0;
            if y > home.floor - 6.0 {
                m.a.vy = -(2.0 * pull * (y - home.floor + 34.0)).sqrt();
            }
        }
        let vy = m.a.vy + pull * DT;
        if vy < 0.0 {
            self.head_on(m, m.a.vx, vy);
            self.eat(m);
        } else if self.rests(x, y + 8.0) {
            (m.a.vx, m.a.vy) = (m.a.vx * 0.6, 0.0);
            let flat = if m.a.face < 0.0 { PI } else { 0.0 };
            let off = (flat - self.hunt.worm.dir + PI).rem_euclid(TAU) - PI;
            self.hunt.worm.dir += off * 0.2;
        } else {
            m.a.vy = vy;
        }
        if self.beat(m, 160) {
            let mut way = vec![m.a.mid()];
            way.extend(self.links().iter().map(|&i| self.mobs[i].a.mid()));
            self.hunt.worm.lay(&way);
            self.hunt.worm.limp = false;
            m.pick = SWEEP;
            self.begin(m, Act::Roam);
        }
    }

    /// Whether something lies there that a tail could lie on.
    fn rests(&self, x: f32, y: f32) -> bool {
        matches!(self.world.grid.kind(x as i32, y as i32), Kind::Solid | Kind::Powder | Kind::Body)
    }

    // ---------------------------------------------------------------- the tail

    /// Its links among the mobs, from the neck back.
    fn links(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.mobs.len()).filter(|&i| self.mobs[i].link() && self.mobs[i].hp > 0.0).collect();
        v.sort_unstable_by_key(|&i| self.mobs[i].pick);
        v
    }

    /// Settles into its hall, tail and all.
    fn hatch(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        let feet = m.a.y + m.a.h as f32;
        // Outside a hall of its own it makes do with what is around it.
        let inside = |r: &(i32, i32, i32, i32)| x > r.0 as f32 && x < (r.0 + r.2) as f32 && y > r.1 as f32 && y < (r.1 + r.3) as f32;
        let hall = self.world.floor.arena().filter(inside);
        let (hall, dig) = match hall {
            Some((ax, _, aw, _)) => {
                let (a, b) = (ax as f32 + 30.0, (ax + aw) as f32 - 30.0);
                let way_out = self.world.floor.exit_pos().0 as f32;
                // On the side of the way out that has room for it, wherever it woke up.
                ((a, b), if way_out - a > b - way_out { (a + 6.0, way_out - 42.0) } else { (way_out + 42.0, b - 6.0) })
            }
            None => ((x - 240.0, x + 240.0), (x - 240.0, x + 240.0)),
        };
        // The highest that is seen from anywhere near: ledges hang below it.
        let roof = (-4..=4).filter_map(|k| self.ceiling(x + k as f32 * 20.0, y - 20.0, 170)).min().map_or(feet - 136.0, |r| r as f32 - 23.0);
        let w = &mut self.hunt.worm;
        w.home = Home { dig, hall, floor: feet, roof };
        w.dir = -FRAC_PI_2;
        w.was = m.hp;
        let far = GAP * LINKS[0] as f32 + SPARE as f32 * MARK;
        let side = if x - dig.0 > dig.1 - x { -1.0 } else { 1.0 };
        let low = feet + DEPTH;
        w.lay(&[(x, y), (x, low - 6.0), (x + side * 7.0, low), (x + side * far, low)]);
        for k in 0..LINKS[0] {
            let (lx, ly) = self.hunt.worm.along((x, y), GAP * (k + 1) as f32);
            let mut o = Mob::new(Foe::Worm, None, self.depth, lx, ly);
            o.size = 1.0 - 0.035 * k as f32;
            let r = (15.0 * o.size) as i32;
            (o.a.w, o.a.h) = (r, r);
            (o.pick, o.thrall, o.max_hp, o.hp) = (k, true, m.max_hp, m.max_hp);
            self.mobs.push(o);
        }
    }

    /// Whatever its head does: the tail follows, and what the tail feels, the
    /// head feels.
    pub(crate) fn worm_tick(&mut self, m: &mut Mob) {
        if self.hunt.worm.trail.is_empty() {
            self.hatch(m);
        }
        let mut links = self.links();
        // It loses the end of its tail with each phase.
        while links.len() > LINKS[m.phase.min(2) as usize] as usize {
            let i = links.pop().unwrap();
            self.mobs[i].hp = 0.0;
        }
        if m.status.frozen > 0 {
            // A lump of ice: out in the open it drops.
            let (x, y) = m.a.mid();
            m.a.vx *= 0.9;
            m.a.vy = if self.rests(x, y + 9.0) { 0.0 } else { (m.a.vy.max(m.a.vy * 0.8) + PULL * DT).min(300.0) };
        }
        // Where its head will be when it has moved.
        let head = (m.a.mid().0 + m.a.vx * DT, m.a.mid().1 + m.a.vy * DT);
        let mut felt = 0.0f32;
        let hard = m.a.vx.hypot(m.a.vy) > 60.0 && !self.hunt.worm.limp;
        if !self.hunt.worm.limp {
            let trail = &mut self.hunt.worm.trail;
            while let Some(&(x, y)) = trail.front() {
                let d = (head.0 - x).hypot(head.1 - y);
                if d < MARK {
                    break;
                }
                trail.push_front((x + (head.0 - x) * MARK / d, y + (head.1 - y) * MARK / d));
            }
            trail.truncate((GAP * (LINKS[0] + 1) as f32 / MARK) as usize + SPARE);
        }
        let mut last = head;
        for (k, &i) in links.iter().enumerate() {
            let (x, y) = self.mobs[i].a.mid();
            let to = if self.hunt.worm.limp {
                // It falls, and is dragged by the one before it.
                let fall = if self.rests(x, y + 6.0) { 0.0 } else { (self.mobs[i].a.vy + PULL * DT).min(300.0) };
                let y = y + fall * DT;
                let d = (last.0 - x).hypot(last.1 - y);
                let k = (1.0 - GAP / d.max(GAP)).max(0.0);
                (x + (last.0 - x) * k, y + (last.1 - y) * k)
            } else {
                self.hunt.worm.along(head, GAP * (k + 1) as f32)
            };
            let o = &mut self.mobs[i];
            (o.a.vx, o.a.vy) = ((to.0 - x) / DT, (to.1 - y) / DT);
            (o.a.x, o.a.y) = (to.0 - o.a.w as f32 / 2.0, to.1 - o.a.h as f32 / 2.0);
            // Which way it points, and whether it is the soft one.
            o.aim = (last.0 - to.0, last.1 - to.1);
            o.leap = (k + 1 == links.len()).then_some(0.0);
            (o.flash, o.crushed) = ((o.flash - 1).max(0), (o.crushed - 1).max(0));
            m.awake |= o.hp < o.max_hp;
            felt = felt.max(o.max_hp - o.hp);
            m.status.frozen = m.status.frozen.max(o.status.frozen);
            (o.hp, o.awake) = (o.max_hp, m.awake);
            if o.act == Act::Stagger && m.act != Act::Stagger && m.flinch == 0 {
                m.flinch = 400;
                self.begin(m, Act::Stagger);
            }
            let o = &mut self.mobs[i];
            (o.act, o.t, o.flinch) = (if m.act == Act::Stagger { Act::Stagger } else { Act::Roam }, 0, m.flinch);
            last = to;
            if hard && m.awake && self.mobs[i].a.overlaps(&self.p.a, -2.0) {
                let away = (self.p.a.mid().0 - to.0).signum();
                self.maul(m, 3.0, away * 120.0, -110.0);
            }
        }
        // A blast that takes in half of it still hurts it once.
        let own = (self.hunt.worm.was - m.hp).max(0.0);
        m.hp -= (felt - own).max(0.0);
        self.hunt.worm.was = m.hp;
    }

    /// A link comes off, or goes with the rest.
    pub(crate) fn burst_link(&mut self, o: &Mob) {
        let (x, y) = o.a.mid();
        let pic = crate::art::foe(Foe::Worm).swap_remove(2);
        self.remains(&pic, crate::art::stuff(Foe::Worm), o.a, 1.0, o.size, o.a.vx * 0.3, -60.0);
        self.world.spray(x, y, BLOOD, 8, 110.0);
        self.cues.push(Cue::Kill(x, y));
    }
}
