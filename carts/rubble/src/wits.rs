//! What each kind of foe does once it is awake. Everything that hurts is
//! wound up to first (`Act::Wind`), long enough to be seen and got away from.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;

/// The `pick` of a champion whose second swing it is.
const AGAIN: u32 = 3;

impl Run {
    pub(crate) fn think(&mut self, m: &mut Mob, l: &Look) {
        m.t += 1;
        let turns = !matches!(m.kind, Foe::Guard | Foe::Bat | Foe::Crow | Foe::Juggernaut) && !m.kind.is_boss() && !m.kind.tame();
        if m.act == Act::Roam && turns && (l.sees || l.d < 40.0) {
            m.a.face = l.toward;
        }
        match m.kind {
            Foe::Slime => self.slime(m, l),
            Foe::Skeleton => self.skeleton(m, l),
            Foe::Bat => self.bat(m, l),
            Foe::Imp => self.imp(m, l),
            Foe::Brute => self.brute(m, l),
            Foe::Archer => self.archer(m, l),
            Foe::Spider => self.spider(m, l),
            Foe::Bomber => self.bomber(m, l),
            Foe::Wraith => self.wraith(m, l),
            Foe::Golem => self.golem(m, l),
            Foe::Burrower => self.burrower(m, l),
            Foe::Mimic => self.mimic(m, l),
            Foe::Guard => self.guard(m, l),
            Foe::Shaman => self.shaman(m, l),
            Foe::Frost => self.frost(m, l),
            Foe::Sporeling => self.sporeling(m, l),
            Foe::Sentry => self.sentry(m, l),
            Foe::Hound => self.hound(m, l),
            Foe::Coil => self.coil(m, l),
            Foe::Scarab => self.scarab(m, l),
            Foe::Husk => self.husk(m, l),
            Foe::Dervish => self.dervish(m, l),
            Foe::Warden => self.warden(m, l),
            Foe::Queen => self.queen(m, l),
            Foe::Smelter => self.smelter(m, l),
            Foe::King => self.king(m, l),
            Foe::Glutton => self.glutton(m, l),
            Foe::Worm => self.worm(m, l),
            Foe::Engine => self.engine(m, l),
            Foe::Wolf => self.wolf(m, l),
            Foe::Boar => self.boar(m, l),
            Foe::Crow => self.crow(m, l),
            Foe::Lurker => self.lurker(m, l),
            Foe::Skate => self.skate(m, l),
            Foe::Wisp => self.wisp(m, l),
            Foe::Troll => self.troll(m, l),
            Foe::Wight => self.wight(m, l),
            Foe::Deer | Foe::Hare | Foe::Bird => self.shy(m, l),
            Foe::Reaver => self.reaver(m, l),
            Foe::Gazer => self.gazer(m, l),
            Foe::Gravecaller => self.gravecaller(m, l),
            Foe::Juggernaut => self.juggernaut(m, l),
            Foe::Stalker => self.stalker(m, l),
        }
    }

    // ------------------------------------------------------- what several share

    /// Stands and waits for `t` ticks, then goes back to roaming.
    pub(crate) fn rest(&mut self, m: &mut Mob, t: i32) {
        m.a.vx *= 0.85;
        if self.beat(m, t) {
            self.begin(m, Act::Roam);
        }
    }

    /// Keeps between `near` and `far` cells from the player, in sight.
    pub(crate) fn keep_off(&mut self, m: &mut Mob, l: &Look, near: f32, far: f32, speed: f32) {
        if !l.sees || l.d > far {
            return self.chase(m, l, speed);
        }
        if m.leap.is_some() {
            return;
        }
        if l.d < near {
            // Cornered, or at an edge: jump past them.
            let stuck = !self.stroll(m, -l.toward, speed) || m.a.wall as f32 == -l.toward;
            if stuck && m.a.ground && l.dx.abs() < 40.0 && m.wait < 60 {
                let x = m.a.mid().0;
                self.jump_to(m, x + l.toward * 62.0, m.a.y + m.a.h as f32 - 14.0);
            }
        } else {
            self.stroll(m, 0.0, speed);
        }
        if m.leap.is_none() {
            m.a.face = l.toward;
        }
    }

    /// Where the player will be in `t` seconds, from here, as best one can tell.
    pub(crate) fn lead(&self, l: &Look, t: f32) -> (f32, f32) {
        let a = &self.p.a;
        (l.dx + a.vx * t * 0.8, l.dy + if a.ground { 0.0 } else { (a.vy * t * 0.3).clamp(-20.0, 20.0) })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn shoot(&mut self, m: &Mob, kind: ShotKind, x: f32, y: f32, vx: f32, vy: f32, life: i32, dmg: f32) {
        let id = match m.elite {
            Some(Elite::Molten) => HOT,
            Some(Elite::Frosted) => COLD,
            _ => 0,
        };
        self.shots.push(Shot { kind, x, y, vx, vy, life, id, foe: true, dmg: dmg * m.bite() * self.sting(), by: self.party.seat });
        self.cues.push(Cue::Shoot);
    }

    /// Shoots at a point (`dx`, `dy`) from here, `v` cells a second fast,
    /// allowing for how a shot of this kind falls.
    pub(crate) fn lob(&mut self, m: &Mob, kind: ShotKind, dx: f32, dy: f32, v: f32, dmg: f32) {
        let (x, y) = (m.a.mid().0, m.a.mid().1 - 2.0);
        let t = (dx.hypot(dy) / v).max(0.12);
        self.shoot(m, kind, x, y, dx / t, dy / t - 0.5 * shot_pull(kind) * t, 220, dmg);
    }

    /// The same, and for a great one two more to either side.
    fn fan(&mut self, m: &Mob, kind: ShotKind, (dx, dy): (f32, f32), v: f32, dmg: f32) {
        let side: &[f32] = m.if_great(&[-0.24, 0.0, 0.24], &[0.0]);
        for (s, c) in side.iter().map(|a| a.sin_cos()) {
            self.lob(m, kind, dx * c - dy * s, dy * c + dx * s, v, dmg);
        }
    }

    /// Throws a body so that it comes down (`dx`, `dy`) from where it is.
    pub(crate) fn hurl(&mut self, slot: usize, dx: f32, dy: f32) {
        let t = (dx.abs() / 240.0).clamp(0.3, 1.0);
        self.cues.push(Cue::Shoot);
        let (tx, ty) = (dx / t, dy / t - 0.5 * GRAVITY * self.world.floor.gravity() * t);
        if self.world.hurl_doll(slot, Vector::new(tx, ty)) {
            return;
        }
        let k = self.world.mass(slot).max(1.0);
        let (vx, vy) = self.world.velocity(slot);
        let (x, y) = self.world.bodies[slot].as_ref().map_or((0.0, 0.0), |b| (b.pose.x, b.pose.y));
        self.world.shove(slot, x, y, (tx - vx) * k, (ty - vy) * k);
        if let Some(b) = &mut self.world.bodies[slot] {
            b.thrown = 0;
        }
    }

    // ------------------------------------------------------------- the old ones

    pub(crate) fn slime(&mut self, m: &mut Mob, l: &Look) {
        if !m.a.ground {
            return;
        }
        m.a.vx *= 0.7;
        if m.great && m.phase == 1 {
            // It comes down hard.
            m.phase = 0;
            self.ripple(m.a.mid().0, m.a.y + m.a.h as f32, &[-1.0, 1.0], 17.0, 1);
        }
        // Big ones wait longer and jump further.
        if m.t as f32 * self.pace(m) < 40.0 + (m.pick % 26) as f32 + 14.0 * (m.size - 1.0) {
            return;
        }
        m.t = 0;
        m.phase = m.great as u8;
        m.pick = self.rng.next() >> 4;
        let step = if l.dx.abs() < 60.0 && l.dy.abs() < 24.0 { None } else { self.hunt.nav.step(&m.a) };
        let toward = step.map_or(l.toward, |s| (s.x - m.a.mid().0).signum());
        match step {
            Some(s) if s.how == crate::nav::How::Jump => return self.jump_to(m, s.x, s.y),
            Some(s) if s.how == crate::nav::How::Drop => {
                m.sink = 10;
                return;
            }
            _ => {}
        }
        m.a.face = toward;
        if self.hunt.nav.safe(&m.a, toward, 44.0, 400.0) {
            // Down on top of them, not over them.
            let v = if step.is_none() { (l.dx.abs() * 1.8).clamp(24.0, 1e3) } else { 1e3 };
            m.a.vx = toward * v.min(m.kit().speed * 1.25 * self.pace(m).max(0.5));
        } else {
            m.a.vx = 0.0;
        }
        m.a.vy = -200.0 - 20.0 * (m.size - 1.0);
        m.a.ground = false;
    }

    pub(crate) fn skeleton(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed;
        match m.act {
            Act::Roam => {
                let swung = self.p.swing.is_some_and(|s| s.t <= 2);
                if l.d < 36.0 && swung && m.wait == 0 && m.a.ground && (self.rng.next() >> 4) % 5 < 2 && self.hunt.nav.safe(&m.a, -l.toward, 30.0, 20.0) {
                    // It sees the blow coming, and steps out of its reach.
                    m.wait = 100;
                    (m.a.vx, m.a.vy) = (-l.toward * 135.0, -95.0);
                    self.begin(m, Act::Back);
                } else if l.dx.abs() < 21.0 && l.dy.abs() < 16.0 && m.a.ground && self.may_strike() {
                    m.pick = self.rng.next() >> 4;
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                // Now and then it only makes as if to strike, then does.
                if m.t == 13 && m.pick % 4 == 1 {
                    m.pick = 0;
                    m.t = -12;
                }
                if self.beat(m, 24) {
                    m.a.face = if l.d < 30.0 { l.toward } else { m.a.face };
                    self.begin(m, Act::Strike);
                    if self.hunt.nav.safe(&m.a, m.a.face, 20.0, 20.0) {
                        m.a.vx = m.a.face * 120.0;
                    }
                }
            }
            Act::Back => {
                if m.a.ground {
                    self.stroll(m, -l.toward, speed);
                    m.a.face = l.toward;
                }
                if m.t > 26 {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                m.a.vx *= 0.88;
                if m.t <= 6 && self.in_front(m, 21.0, 16.0) {
                    self.maul(m, 12.0, m.a.face * 130.0, -80.0);
                }
                if m.great && m.pick != AGAIN && self.beat(m, 14) {
                    // And back again with the same swing.
                    m.pick = AGAIN;
                    m.a.face = l.toward;
                    self.begin(m, Act::Wind);
                    m.t = 6;
                } else if self.beat(m, 32) {
                    let back = m.pick % 3 == 0;
                    self.begin(m, if back { Act::Back } else { Act::Roam });
                }
            }
        }
    }

    fn bat(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed * self.pace(m);
        let fly = |m: &mut Mob, tx: f32, ty: f32, v: f32, k: f32| {
            let n = tx.hypot(ty).max(1.0);
            m.a.vx += (tx / n * v - m.a.vx) * k;
            m.a.vy += (ty / n * v - m.a.vy) * k;
        };
        m.a.face = if m.a.vx < 0.0 { -1.0 } else { 1.0 };
        match m.act {
            Act::Wind => {
                // Hangs in the air for a moment, then comes straight down.
                fly(m, -l.dx, -l.dy - 20.0, 26.0, 0.12);
                if self.beat(m, 16) {
                    m.aim = self.lead(l, 0.25);
                    self.begin(m, Act::Charge);
                }
            }
            Act::Charge => {
                let (tx, ty) = m.aim;
                fly(m, tx, ty, speed * 2.0, 0.2);
                if m.t > 34 || m.a.wall != 0 || m.a.ground {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                if l.sees {
                    // Each has its own place in the ring round the player.
                    let a = self.ticks as f32 * 0.045 + (m.pick & 63) as f32;
                    fly(m, l.dx + a.cos() * 48.0, l.dy - 34.0 + (a * 1.7).sin() * 9.0, speed, 0.06);
                    if m.t > 80 + (m.pick % 50) as i32 && l.d < 90.0 && self.may_strike() {
                        self.begin(m, Act::Wind);
                    }
                } else if let Some(s) = self.hunt.nav.step(&m.a) {
                    let (x, y) = m.a.mid();
                    fly(m, s.x - x, s.y - 14.0 - y, speed, 0.08);
                } else {
                    fly(m, l.dx, l.dy, speed, 0.05);
                }
            }
        }
    }

    fn imp(&mut self, m: &mut Mob, l: &Look) {
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if self.beat(m, 22) {
                    let (dx, dy) = self.lead(l, l.d / 190.0);
                    self.fan(m, ShotKind::Fire, (dx, dy), 190.0, 10.0);
                    // Deeper down, they throw twice.
                    let again = self.depth >= 3 && m.pick % 2 == 0;
                    m.pick = m.pick / 2 * 2 + 1;
                    self.begin(m, Act::Roam);
                    m.t = if again { 58 } else { 0 };
                }
            }
            _ => {
                self.keep_off(m, l, 66.0, 125.0, m.kit().speed);
                if m.t > 70 && l.d < 180.0 && l.sees && m.a.ground {
                    if m.t < 80 {
                        m.pick = self.rng.next() >> 4;
                    }
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    /// The nearest body within reach that a strong foe can pick up.
    pub(crate) fn rubble_near(&self, x: f32, y: f32) -> Option<usize> {
        (0..self.world.bodies.len()).find(|&s| {
            let Some(b) = &self.world.bodies[s] else { return false };
            (b.pose.x - x).abs() < 34.0 && (b.pose.y - y).abs() < 26.0 && b.w.max(b.h) < 30 && b.w * b.h > 40 && b.limb.free()
        })
    }

    fn brute(&mut self, m: &mut Mob, l: &Look) {
        match m.act {
            Act::Roam => {
                let (x, y) = m.a.mid();
                if l.dx.abs() < 29.0 && l.dy.abs() < 24.0 && m.a.ground {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if m.wait == 0 && l.sees && l.d > 50.0 && l.d < 190.0 && self.ticks.is_multiple_of(8) && self.rubble_near(x, y).is_some() {
                    m.pick = 1;
                    m.wait = 170;
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, 34) {
                    let (x, y) = m.a.mid();
                    match self.rubble_near(x, y) {
                        Some(s) if m.pick == 1 => {
                            let (tx, ty) = self.lead(l, 0.5);
                            let from = self.world.bodies[s].as_ref().map_or((x, y), |b| (b.pose.x, b.pose.y));
                            self.hurl(s, tx + x - from.0, ty + y - from.1);
                        }
                        _ => {
                            self.slam(m, 20.0, 12.0, 22.0);
                            if m.great {
                                self.ripple(x, m.a.y + m.a.h as f32, &[m.a.face], 46.0, 3);
                            }
                        }
                    }
                    m.crushed = 30;
                    self.begin(m, Act::Strike);
                }
            }
            _ => self.rest(m, 42),
        }
    }

    // ------------------------------------------------------------- the new ones

    pub(crate) fn archer(&mut self, m: &mut Mob, l: &Look) {
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                // It follows the player until just before it lets go.
                if m.t < 24 {
                    m.a.face = l.toward;
                    let (dx, dy) = self.lead(l, l.d / 330.0);
                    m.aim = (dx, dy);
                }
                if self.beat(m, 34) {
                    let (dx, dy) = m.aim;
                    self.fan(m, ShotKind::Dart, (dx, dy), 300.0, 11.0);
                    if self.depth >= 4 {
                        self.lob(m, ShotKind::Dart, dx, dy - 16.0, 270.0, 11.0);
                    }
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => {
                self.keep_off(m, l, 80.0, 170.0, m.kit().speed * 0.7);
                if self.beat(m, 46) {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                self.keep_off(m, l, 76.0, 165.0, m.kit().speed);
                if m.t > 24 && l.sees && l.d < 230.0 && m.a.ground {
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    /// Puts a spider on the ceiling above it, if there is one.
    pub(crate) fn perch(&mut self, m: &mut Mob) {
        let (x, _) = m.a.mid();
        if let Some(y) = self.ceiling(x, m.a.y, 170).filter(|_| m.t == 0) {
            let y = y as f32 + 1.0;
            let (x0, _) = m.a.cell();
            if let Some(d) = (0..10).find(|d| !m.a.hits(&self.world.grid, x0, y as i32 + d, m.a.w, m.a.h)) {
                m.a.y = y + d as f32;
                (m.act, m.a.vx, m.a.vy) = (Act::Hide, 0.0, 0.0);
                return;
            }
        }
        m.t = 1;
        m.a.vx *= 0.8;
    }

    /// Creeps along a ceiling. Returns false when there is none any more.
    pub(crate) fn creep(&mut self, m: &mut Mob, v: f32) -> bool {
        let (x, _) = m.a.mid();
        let Some(roof) = self.ceiling(x, m.a.y + 1.0, 16) else { return false };
        let ahead = self.ceiling(x + v.signum() * (m.a.w as f32 / 2.0 + 2.0), m.a.y + 6.0, 24);
        m.a.vx = if ahead.is_some() { v } else { 0.0 };
        m.a.vy = ((roof + 1) as f32 - m.a.y).clamp(-3.0, 3.0) * 20.0;
        if m.a.wall != 0 {
            // Under a bump: a little lower.
            m.a.vy = 40.0;
        }
        true
    }

    fn spider(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed;
        match m.act {
            Act::Hide => {
                let v = if l.dx.abs() > 8.0 { l.toward * speed * 0.7 * self.pace(m) } else { 0.0 };
                if !self.creep(m, v) {
                    return self.begin(m, Act::Roam);
                }
                if l.dy < 14.0 || !l.sees {
                    if m.t > 200 {
                        self.begin(m, Act::Charge);
                    }
                } else if l.dx.abs() < 16.0 {
                    m.pick = 8;
                    self.begin(m, Act::Wind);
                } else if m.wait == 0 && l.d < 170.0 && self.may_strike() {
                    m.pick = 9;
                    self.begin(m, Act::Wind);
                }
            }
            Act::Wind if m.pick >= 8 => {
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                if self.beat(m, if m.pick == 8 { 18 } else { 24 }) {
                    if m.pick == 9 {
                        self.web_at(m, l);
                        self.begin(m, Act::Hide);
                    } else {
                        // Down on a thread.
                        m.aim = (m.a.mid().0, m.a.y);
                        m.a.vy = 150.0;
                        self.begin(m, Act::Charge);
                    }
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, 18) {
                    if m.pick == 1 {
                        self.web_at(m, l);
                        self.begin(m, Act::Strike);
                    } else {
                        m.aim = (0.0, 0.0);
                        if self.hunt.nav.safe(&m.a, l.toward, 50.0, 60.0) {
                            m.a.vx = l.toward * 165.0;
                        }
                        (m.a.vy, m.a.ground) = (-130.0, false);
                        self.begin(m, Act::Charge);
                    }
                }
            }
            Act::Charge => {
                if m.a.overlaps(&self.p.a, 1.0) {
                    if self.maul(m, 9.0, m.a.vx.signum() * 90.0, -70.0) {
                        self.afflict_player(Effect::Poison, m.if_great(220, 100));
                    }
                    m.a.vx *= -0.4;
                    self.begin(m, Act::Strike);
                } else if m.a.ground && m.t > 4 {
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => self.rest(m, 26),
            Act::Back => {
                // Up again.
                (m.a.vx, m.a.vy) = (m.a.vx * 0.8, -110.0);
                if self.ceiling(m.a.mid().0, m.a.y + 1.0, 4).is_some() {
                    (m.a.vy, m.wait) = (0.0, m.wait.max(60));
                    self.begin(m, Act::Hide);
                } else if m.t > 90 {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                if l.d < 48.0 && l.dy.abs() < 24.0 && m.a.ground && self.may_strike() {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if m.wait == 0 && l.sees && l.d < 160.0 && m.a.ground {
                    m.pick = 1;
                    self.begin(m, Act::Wind);
                } else if m.t > 210 && m.a.ground && self.ceiling(m.a.mid().0, m.a.y, 130).is_some() {
                    m.aim = (0.0, 0.0);
                    self.begin(m, Act::Back);
                } else {
                    self.chase(m, l, speed);
                }
            }
        }
    }

    fn web_at(&mut self, m: &mut Mob, l: &Look) {
        m.wait = 230;
        let (dx, dy) = self.lead(l, l.d / 210.0);
        self.fan(m, ShotKind::Web, (dx, dy), 210.0, 3.0);
    }

    fn bomber(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed;
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if self.beat(m, 32) {
                    if m.pick == 0 {
                        m.wait = 150;
                        let t = (l.d / 210.0).clamp(0.45, 1.0);
                        let (dx, dy) = self.lead(l, t * 0.6);
                        let (x, y) = (m.a.mid().0, m.a.y - 8.0);
                        m.crushed = 30;
                        self.lit_keg(x, y, (dx / t).clamp(-260.0, 260.0), (dy + 8.0) / t - 0.5 * GRAVITY * self.world.floor.gravity() * t, 96);
                        if m.great {
                            // The next one a little further, and later.
                            let t = t * 1.25;
                            self.lit_keg(x - m.a.face * 6.0, y, (dx * 1.3 / t).clamp(-280.0, 280.0), (dy + 8.0) / t - 0.5 * GRAVITY * self.world.floor.gravity() * t, 124);
                        }
                        self.cues.push(Cue::Shoot);
                        self.begin(m, Act::Strike);
                    } else {
                        self.begin(m, Act::Charge);
                    }
                }
            }
            Act::Charge => {
                // Runs at them with the fuse burning.
                self.chase(m, l, speed * 2.1);
                let (x, y) = m.a.mid();
                if m.t > 130 || l.d < 17.0 && m.t > 12 {
                    m.hp = 0.0;
                    self.world.explode(x, y, m.if_great(38.0, 28.0));
                }
            }
            Act::Strike => self.rest(m, 40),
            _ => {
                let mad = m.hp < m.max_hp * 0.55;
                if m.a.ground && l.sees && (mad && l.d < 120.0 || l.d < 44.0) {
                    m.pick = 1;
                    self.begin(m, Act::Wind);
                } else if m.a.ground && l.sees && m.wait == 0 && l.d < 170.0 && self.hunt.fuses.len() < 5 {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else {
                    self.keep_off(m, l, 60.0, 130.0, speed);
                }
            }
        }
    }

    fn wraith(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed * self.pace(m);
        let drift = |m: &mut Mob, tx: f32, ty: f32, v: f32, k: f32| {
            let n = tx.hypot(ty);
            let v = v.min(n * 3.0);
            m.a.vx += (tx / n.max(1.0) * v - m.a.vx) * k;
            m.a.vy += (ty / n.max(1.0) * v - m.a.vy) * k;
        };
        match m.act {
            Act::Wind => {
                drift(m, 0.0, 0.0, 0.0, 0.1);
                m.a.face = l.toward;
                if self.beat(m, 32) {
                    let d = l.d.max(1.0);
                    (m.a.vx, m.a.vy) = (l.dx / d * 235.0, l.dy / d * 235.0);
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => {
                if m.t < 22 {
                    if m.a.overlaps(&self.p.a, 1.0) && self.maul(m, 12.0, m.a.vx.signum() * 120.0, -70.0) {
                        self.afflict_player(Effect::Chill, 70);
                        m.t = 22;
                    }
                } else {
                    // `poise`: a dread that has turned round once already.
                    if m.great && m.poise == 0.0 && m.t > 34 {
                        m.poise = 1.0;
                        self.begin(m, Act::Wind);
                        m.t = 6;
                        return;
                    }
                    // Solid and spent: the time to hit it.
                    drift(m, 0.0, 0.0, 0.0, 0.16);
                    if self.beat(m, 78) {
                        self.begin(m, Act::Back);
                    }
                }
            }
            Act::Back => {
                m.poise = 0.0;
                drift(m, -l.dx, -l.dy - 40.0, speed * 1.4, 0.07);
                if m.t > 60 {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                let sway = (self.ticks as f32 * 0.04 + (m.pick & 15) as f32).sin();
                let side = if m.pick % 2 == 0 { -1.0 } else { 1.0 };
                drift(m, l.dx + side * 52.0, l.dy - 16.0 + sway * 14.0, speed, 0.05);
                if m.t > 50 && l.d < 74.0 && self.may_strike() {
                    m.pick = self.rng.next() >> 4;
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    fn golem(&mut self, m: &mut Mob, l: &Look) {
        match m.act {
            Act::Roam => {
                if l.dx.abs() < 32.0 && l.dy.abs() < 26.0 && m.a.ground {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if m.wait == 0 && l.sees && l.d > 60.0 && l.d < 200.0 && m.a.ground {
                    m.pick = 1;
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.7;
                if self.beat(m, 42) {
                    if m.pick == 0 {
                        self.slam(m, 21.0, 17.0, 24.0);
                        if m.great {
                            self.ripple(m.a.mid().0, m.a.y + m.a.h as f32, &[-1.0, 1.0], 46.0, 3);
                        }
                    } else {
                        // Tears a lump out of itself.
                        m.wait = 260;
                        let (w, h, cells) = prop_cells(Prop::Boulder, self.rng.next());
                        let (x, y) = (m.a.mid().0, m.a.y - 12.0);
                        if let Some(s) = self.world.add_body(w, h, cells, Place::at(x, y), Vector::ZERO, m.a.face * 4.0, Some(Prop::Boulder)) {
                            let (dx, dy) = self.lead(l, 0.4);
                            self.hurl(s, dx, dy + 14.0);
                        }
                        if m.great {
                            self.bring_down();
                        }
                        m.crushed = 30;
                    }
                    self.begin(m, Act::Strike);
                }
            }
            _ => self.rest(m, 52),
        }
    }

    /// Whether a burrower can dig at a point: solid, and nothing it breaks
    /// its teeth on. Bedrock it only passes through.
    pub(crate) fn earthy(&self, x: f32, y: f32) -> bool {
        matches!(self.world.grid.mat(x as i32, y as i32), ROCK | BRICK | STONE | MOSS | BEDROCK | ICE | OBSIDIAN | ORE | SAND | GRAVEL | SNOW | TURF | DIRT | LOAM | CLAY | FIRN | BASALT)
    }

    fn burrower(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        let pace = self.pace(m);
        let feet = m.a.y + m.a.h as f32;
        match m.act {
            Act::Hide => {
                // Below the ground that the player stands on.
                let (px, py) = (x + l.dx, y + l.dy);
                let ground = (0..60).map(|d| py as i32 + d).find(|&r| self.earthy(px, r as f32) || self.world.grid.mat(px as i32, r) == BEDROCK).unwrap_or(py as i32 + 8);
                let (tx, ty) = (l.dx, ground as f32 + 15.0 - y);
                let n = tx.hypot(ty).max(1.0);
                let v = 78.0 * pace;
                m.a.vx += (tx / n * v - m.a.vx) * 0.12;
                m.a.vy += (ty / n * v - m.a.vy) * 0.12;
                m.a.face = l.toward;
                if self.ticks.is_multiple_of(4) {
                    let s = m.a.vx.hypot(m.a.vy).max(1.0);
                    self.world.carve(x + m.a.vx / s * 4.0, y + m.a.vy / s * 4.0, m.if_great(7.0, 5.0), 3, -m.a.vx * 0.3, 0.0);
                }
                // The ground stirs above it.
                m.aim = (x, (0..40).map(|d| y as i32 - d).find(|&r| m.t > 1 && !self.earthy(x, r as f32) && !matches!(self.world.grid.kind(x as i32, r), Kind::Gas | Kind::Empty) || self.world.grid.mat(x as i32, r) == EMPTY && r < y as i32 - 7).unwrap_or(y as i32 - 14) as f32);
                let open = !self.earthy(x - 7.0, y) && !self.earthy(x + 7.0, y) && !self.earthy(x, y + 8.0);
                if l.dx.abs() < 12.0 && ty.abs() < 14.0 && m.t > 40 && self.may_strike() {
                    m.pick = 9;
                    self.begin(m, Act::Wind);
                } else if open && m.t > 20 {
                    // Came out into a cave.
                    self.begin(m, Act::Roam);
                }
            }
            Act::Wind if m.pick == 9 => {
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                if m.t % 5 == 0 {
                    self.world.throw(x as i32 + m.t % 11 - 5, m.aim.1 as i32 - 1, cell(GRAVEL, 8), (m.t % 7) as f32 * 9.0 - 27.0, -80.0);
                }
                if self.beat(m, 30) {
                    // Up through whatever is above.
                    let top = m.aim.1.min(y - 6.0).max(y - 40.0);
                    let mut r = y;
                    while r > top - 4.0 {
                        self.world.carve(x, r, m.if_great(11.0, 7.0), 3, 0.0, -140.0);
                        r -= 6.0;
                    }
                    m.a.vy = -(2.0 * GRAVITY * 1.15 * (y - top + 30.0)).sqrt();
                    m.a.vx = l.dx.clamp(-20.0, 20.0) * 1.5;
                    self.begin(m, Act::Charge);
                    self.fx.push(Fx::Crack(x, top, 40));
                    if m.great {
                        self.ripple(x, m.aim.1, &[-1.0, 1.0], 20.0, 2);
                    }
                }
            }
            Act::Charge => {
                if m.a.overlaps(&self.p.a, 2.0) && self.maul(m, 14.0, l.toward * 60.0, -170.0) {
                    self.begin(m, Act::Strike);
                }
                if m.a.ground && m.t > 5 {
                    self.begin(m, Act::Strike);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, 18) {
                    self.begin(m, Act::Strike);
                    if self.in_front(m, 16.0, 14.0) {
                        self.maul(m, 11.0, l.toward * 120.0, -70.0);
                    }
                }
            }
            Act::Strike => {
                m.a.vx *= 0.85;
                if self.beat(m, 34) {
                    // `wait` runs while it is above ground.
                    m.wait = m.wait.max(1);
                    self.begin(m, Act::Roam);
                }
            }
            Act::Back => {
                // Digging in.
                (m.a.vx, m.a.vy) = (0.0, 38.0);
                if m.t % 4 == 0 {
                    self.world.carve(x, y + 5.0, m.if_great(11.0, 7.0), 3, 0.0, -70.0);
                }
                if m.t > 32 {
                    self.begin(m, Act::Hide);
                }
            }
            _ => {
                if m.a.ground && l.dx.abs() < 20.0 && l.dy.abs() < 14.0 && self.may_strike() {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if m.a.ground && m.t > 110 && self.earthy(x, feet + 2.0) && self.earthy(x - 5.0, feet + 12.0) && self.earthy(x + 5.0, feet + 12.0) {
                    self.begin(m, Act::Back);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
        }
    }

    fn mimic(&mut self, m: &mut Mob, l: &Look) {
        match m.act {
            Act::Hide => self.begin(m, Act::Roam),
            Act::Wind => {
                m.a.vx *= 0.7;
                if self.beat(m, 20) {
                    let far = l.d.clamp(20.0, 90.0);
                    if self.hunt.nav.safe(&m.a, l.toward, far, 60.0) {
                        m.a.vx = l.toward * far * 2.3;
                    }
                    (m.a.vy, m.a.ground) = (-165.0, false);
                    self.begin(m, Act::Charge);
                }
            }
            Act::Charge => {
                if m.a.overlaps(&self.p.a, 1.0) && self.maul(m, 17.0, l.toward * 110.0, -110.0) {
                    m.a.vx *= 0.2;
                    self.begin(m, Act::Strike);
                }
                if m.a.ground && m.t > 4 {
                    self.begin(m, Act::Strike);
                }
            }
            // A strongbox snaps twice: `poise` says whether it has.
            Act::Strike if m.great && m.poise == 0.0 && m.t > 12 && m.a.ground => {
                m.poise = 1.0;
                self.begin(m, Act::Wind);
                m.t = 4;
            }
            Act::Strike => self.rest(m, 38),
            _ => {
                if l.d < 80.0 && l.dy.abs() < 34.0 && m.a.ground && m.t > 26 && l.sees {
                    m.poise = 0.0;
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
        }
    }

    fn guard(&mut self, m: &mut Mob, l: &Look) {
        m.poise = (m.poise - 0.12 * brunt(self.depth)).max(0.0);
        // It is slow to turn: `pick` counts how long the player is behind it.
        if m.act == Act::Roam {
            if m.a.face != l.toward && l.d < 60.0 {
                m.pick = if m.pick > 200 { 0 } else { m.pick + 1 };
                if m.pick > 26 {
                    (m.a.face, m.pick) = (l.toward, 0);
                }
            } else {
                (m.a.face, m.pick) = (l.toward, 0);
            }
        }
        match m.act {
            Act::Roam => {
                let ahead = l.toward == m.a.face;
                if ahead && l.dx.abs() < 30.0 && l.dy.abs() < 16.0 && m.a.ground && self.may_strike() {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if ahead && m.wait == 0 && l.sees && l.dx.abs() < 95.0 && l.dy.abs() < 14.0 && m.a.ground {
                    m.pick = 1;
                    m.wait = 200;
                    self.begin(m, Act::Wind);
                } else {
                    let face = m.a.face;
                    self.chase(m, l, m.kit().speed);
                    if l.d < 60.0 {
                        m.a.face = face;
                    }
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, 28) {
                    let act = if m.pick == 1 { Act::Charge } else { Act::Strike };
                    self.begin(m, act);
                    if act == Act::Strike && self.hunt.nav.safe(&m.a, m.a.face, 14.0, 20.0) {
                        m.a.vx = m.a.face * 90.0;
                    }
                }
            }
            Act::Charge => {
                // Behind the shield.
                if self.hunt.nav.safe(&m.a, m.a.face, 20.0, 60.0) {
                    m.a.vx = m.a.face * m.if_great(185.0, 155.0);
                }
                if self.in_front(m, 6.0, 16.0) && self.maul(m, 10.0, m.a.face * 230.0, -110.0) || m.t > m.if_great(50, 34) || m.a.wall != 0 {
                    self.begin(m, Act::Strike);
                    m.t = 8;
                }
            }
            Act::Stagger => self.rest(m, 95),
            _ => {
                m.a.vx *= 0.86;
                if m.t <= 6 && self.in_front(m, 28.0, 14.0) {
                    self.maul(m, 13.0, m.a.face * 140.0, -70.0);
                }
                // The spear is out, and the shield aside.
                if self.beat(m, 48) {
                    (m.pick, m.poise) = (0, 0.0);
                    self.begin(m, Act::Roam);
                }
            }
        }
    }

    fn shaman(&mut self, m: &mut Mob, l: &Look) {
        const REACH: f32 = 120.0;
        let (x, y) = m.a.mid();
        let near = |o: &Mob| o.hp > 0.0 && o.kind != Foe::Shaman && (o.a.mid().0 - x).hypot(o.a.mid().1 - y) < REACH;
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, if m.pick == 0 { 44 } else { 30 }) {
                    if m.pick == 0 {
                        for i in 0..self.mobs.len() {
                            let o = &mut self.mobs[i];
                            if near(o) {
                                let share = if o.kind.is_boss() { 0.04 } else { m.if_great(0.45, 0.3) };
                                o.hp = (o.hp + o.max_hp * share).min(o.max_hp);
                                (o.haste, o.awake) = (300, true);
                                let to = o.a.mid();
                                self.hunt.gleams.push((Gleam::Mend, (x, y - 8.0), to, 16));
                            }
                        }
                        m.wait = 260;
                        self.cues.push(Cue::Heal);
                    } else {
                        m.wait = m.wait.max(90);
                        let (d, side) = (l.d.max(1.0), m.if_great(1, 0));
                        for i in -side..=side {
                            let k = i as f32 * 55.0;
                            self.shoot(m, ShotKind::Orb, x, y - 8.0, (l.dx * 60.0 - l.dy * k) / d, (l.dy * 60.0 + l.dx * k) / d - 30.0, 230, 9.0);
                        }
                    }
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => self.rest(m, 34),
            _ => {
                self.keep_off(m, l, 90.0, 150.0, m.kit().speed);
                if m.t < 40 || !m.a.ground {
                    return;
                }
                if m.wait == 0 && self.mobs.iter().any(|o| near(o) && o.awake && (o.hp < o.max_hp * 0.85 || o.haste == 0)) {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if l.sees && l.d < 200.0 && m.t > 90 {
                    m.pick = 1;
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    fn frost(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        // Water sets under its feet.
        if self.ticks.is_multiple_of(4) {
            self.freeze_water(x, m.a.y + m.a.h as f32 + 2.0, 9);
        }
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if self.beat(m, if m.pick == 0 { 28 } else { 36 }) {
                    if m.pick == 0 {
                        let a = l.dy.atan2(l.dx);
                        let all: &[f32] = m.if_great(&[-0.4, -0.2, 0.0, 0.2, 0.4], &[-0.2, 0.0, 0.2]);
                        for k in all {
                            let (s, c) = (a + k).sin_cos();
                            self.shoot(m, ShotKind::Shard, x + c * 6.0, y - 3.0 + s * 6.0, c * 190.0, s * 190.0, 120, 8.0);
                        }
                    } else {
                        // A burst of cold all round.
                        m.wait = 200;
                        let r = m.if_great(58.0, 42.0);
                        self.freeze_water(x, y, r as i32 - 2);
                        self.world.spray(x, y, SNOW, 20, 170.0);
                        self.hunt.gleams.push((Gleam::Ring(r), (x, y), (x, y), 14));
                        if l.d < r && self.maul(m, 9.0, l.toward * 160.0, -100.0) {
                            self.afflict_player(Effect::Chill, 170);
                        }
                    }
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => self.rest(m, 40),
            _ => {
                if l.d < m.if_great(54.0, 40.0) && m.wait == 0 && m.a.ground {
                    m.pick = 1;
                    self.begin(m, Act::Wind);
                } else if m.t > 60 && l.sees && l.d < 190.0 && m.a.ground {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else {
                    self.keep_off(m, l, 60.0, 130.0, m.kit().speed);
                }
            }
        }
    }

    fn sporeling(&mut self, m: &mut Mob, l: &Look) {
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, 34) {
                    let (x, y) = m.a.mid();
                    self.world.spray(x, y - 4.0, SPORE, m.if_great(90, 46), m.if_great(170.0, 120.0));
                    if l.d < m.if_great(42.0, 30.0) && self.maul(m, 8.0, l.toward * 110.0, -80.0) {
                        self.afflict_player(Effect::Poison, 90);
                    }
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => self.rest(m, 50),
            _ => {
                if l.d < m.if_great(38.0, 27.0) && m.a.ground {
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
        }
    }
}
