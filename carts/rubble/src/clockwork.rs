//! The clockworks' foes: a sentry on the ceiling, a hound that runs until its
//! spring is down, and a coil that lets go into whatever carries a shock.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;
use std::f32::consts::{PI, TAU};

/// What a sentry's `phase` says.
pub const HUNG: u8 = 1;
const FALLEN: u8 = 2;
/// Its `pick`, once it has hit the floor.
const LANDED: u32 = 77;
/// How fast its darts are.
const DART: f32 = 300.0;

/// Ticks a hound runs for, and takes to wind itself up again.
pub const SPRING: f32 = 330.0;
pub const WINDING: i32 = 125;
/// Ticks of being shocked that burst it.
pub const OVERWOUND: f32 = 130.0;
/// Why it stands still, its `pick`: its spring is down, or it hit a wall.
pub const SPENT: u32 = 1;
const DAZED: u32 = 2;

/// How long a coil builds up its charge, and how far that jumps.
pub const CHARGE: i32 = 64;
pub const ARC: f32 = 50.0;

impl Run {
    /// Lets a shock go at a point: it runs through the metal and the liquid it
    /// finds there, and hurts every foe in touch with either, and the player.
    pub(crate) fn discharge(&mut self, x: f32, y: f32, dmg: f32, shock: i32) -> Pool {
        let pool = self.shock_foes(x, y, dmg, shock);
        if pool.wets(&self.p.a) && self.p.hang.is_none() {
            let was = self.p.hp;
            self.hurt(dmg * self.sting(), 0.0, -130.0);
            if self.p.hp < was {
                self.afflict_player(Effect::Shock, shock);
            }
        }
        pool
    }

    /// The same, for foes alone.
    pub(crate) fn shock_foes(&mut self, x: f32, y: f32, dmg: f32, shock: i32) -> Pool {
        let pool = self.world.electrify(x, y);
        self.cues.push(Cue::As(Harm::Shock));
        self.cues.push(Cue::Arc(x, y - 6.0, x, y));
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            if m.hp > 0.0 && !m.ghost() && pool.wets(&m.a) {
                let (mx, my) = m.a.mid();
                self.hunt.gleams.push((Gleam::Spark, (mx, my + m.a.h as f32 / 2.0), (mx, my), 8));
                self.wound_by(i, dmg * 1.6 * ruin(self.depth), 0.0, -60.0, Blow::Spark);
                self.afflict(i, Effect::Shock, shock);
            }
        }
        pool
    }

    /// A charged blow that lands on metal goes through all of it.
    pub(crate) fn earth(&mut self, x: f32, y: f32, dmg: f32) {
        let near = [(0, 0), (4, 0), (-4, 0), (0, 4), (0, -4)].into_iter().map(|d| (x as i32 + d.0, y as i32 + d.1));
        if let Some((x, y)) = near.into_iter().find(|&(x, y)| is_metal(self.world.grid.mat(x, y))) {
            self.shock_foes(x as f32, y as f32, dmg, 60);
        }
    }

    // ------------------------------------------------------------- the sentry

    /// Hangs a sentry on the ceiling above it, if there is one near enough.
    pub(crate) fn mount(&mut self, m: &mut Mob) {
        if m.phase != 0 {
            return;
        }
        m.phase = FALLEN;
        let ((x, _), (x0, _)) = (m.a.mid(), m.a.cell());
        let Some(y) = self.ceiling(x, m.a.y + 2.0, 170) else { return };
        if let Some(d) = (1..6).find(|d| !m.a.hits(&self.world.grid, x0, y + d, m.a.w, m.a.h)) {
            m.a.y = (y + d) as f32;
            m.phase = HUNG;
        }
    }

    /// A crossbow on a ball joint. `aim.0` is where it points. It turns no
    /// faster than it can, and shoots where it pointed when it was wound.
    pub(crate) fn sentry(&mut self, m: &mut Mob, l: &Look) {
        self.mount(m);
        let (x, y) = m.a.mid();
        if m.hung() {
            (m.a.vx, m.a.vy) = (0.0, 0.0);
            // A shock opens its claw, and so does a good knock.
            if self.ceiling(x, m.a.y + 1.0, 5).is_none() || m.status.shock > 0 || m.hp < m.max_hp * 0.6 {
                m.phase = FALLEN;
                self.cues.push(Cue::Click(x, y));
                return self.begin(m, Act::Stagger);
            }
        } else if m.a.ground {
            m.a.vx *= 0.7;
        }
        if m.act == Act::Stagger {
            // On its back, until it has got its legs under it.
            if m.a.ground && m.pick != LANDED {
                m.pick = LANDED;
                let hurt = m.max_hp * 0.15;
                m.hp -= hurt;
                m.flash = 6;
                self.cues.push(Cue::Hit(x, y, hurt));
                self.fx.push(Fx::Thud(x, y, 210.0));
            }
            if m.t > 110 {
                m.pick = 0;
                self.begin(m, Act::Roam);
            }
            return;
        }
        // Where to shoot, for a dart that drops a little on its way.
        let t = l.d / DART;
        let (dx, dy) = self.lead(l, t * 0.6);
        let want = (dy - 0.5 * shot_pull(ShotKind::Dart) * t * t).atan2(dx);
        let off = angle_between(want, m.aim.0);
        let follows = m.act == Act::Roam || m.act == Act::Wind && m.t < 26;
        if follows && l.sees {
            let turn = if m.hung() { 0.06 } else { 0.04 } * self.pace(m);
            let way = (want - m.aim.0 + PI).rem_euclid(TAU) - PI;
            m.aim.0 += way.clamp(-turn, turn);
        }
        match m.act {
            Act::Wind if self.beat(m, 40) => self.begin(m, Act::Strike),
            Act::Wind => {}
            Act::Strike => {
                let n = if m.hung() { 3 } else { 2 } + m.if_great(2, 0);
                if m.t % 8 == 1 && m.t < 8 * n {
                    let spread = if m.hung() { 0.05 } else { 0.24 };
                    let a = m.aim.0 + ((self.rng.next() >> 4) % 100) as f32 / 100.0 * spread - spread / 2.0;
                    let (c, s) = (a.cos(), a.sin());
                    self.shoot(m, ShotKind::Dart, x + c * 8.0, y + s * 8.0, c * DART, s * DART, 220, 8.0);
                }
                if self.beat(m, m.if_great(48, 30)) {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                let rests = if m.hung() { 65 } else { 95 };
                if l.sees && l.d < 210.0 && off < 0.2 && self.beat(m, rests) && self.may_strike() {
                    self.begin(m, Act::Wind);
                } else if !m.hung() && !l.sees && m.a.ground && m.t % 70 == 69 && self.hunt.nav.safe(&m.a, l.toward, 30.0, 60.0) {
                    // It has legs for no more than a hop.
                    (m.a.vx, m.a.vy, m.a.ground) = (l.toward * 75.0, -130.0, false);
                }
            }
        }
    }

    // -------------------------------------------------------------- the hound

    /// Runs on a spring, `aim.0` ticks of it. Then it has to stand and wind
    /// itself up. A shock winds it too far, `aim.1`, until it bursts.
    pub(crate) fn hound(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        let spring = SPRING * m.if_great(1.7, 1.0);
        if m.phase == 0 {
            (m.phase, m.aim) = (1, (spring, 0.0));
        }
        if m.status.shock > 0 {
            (m.haste, m.aim.0) = (m.haste.max(8), spring);
            m.aim.1 += 1.0;
            if self.ticks.is_multiple_of(6) {
                self.world.live.push((x as i32, m.a.y as i32, 5));
            }
            if m.aim.1 > OVERWOUND {
                m.hp = 0.0;
                self.cues.push(Cue::Click(x, y));
                self.hunt.omens.push((Omen::Burst(26.0), x, y, 26));
                return;
            }
        } else {
            m.aim.1 = (m.aim.1 - 0.3).max(0.0);
        }
        let speed = m.kit().speed;
        match m.act {
            Act::Wind => {
                // Its hind legs scrabble before it is off.
                m.a.vx = if m.t % 6 < 3 { -m.a.face * 10.0 } else { m.a.face * 6.0 };
                if m.t % 5 == 0 {
                    self.world.throw((x - m.a.face * 6.0) as i32, (m.a.y + m.a.h as f32) as i32 - 1, cell(SMOKE, 9), -m.a.face * 60.0, -20.0);
                }
                if self.beat(m, 26) {
                    self.begin(m, Act::Charge);
                    m.pick = 0;
                }
            }
            Act::Charge => {
                let (v, face) = (225.0 * self.pace(m).min(1.25), m.a.face);
                m.aim.0 -= 1.0;
                m.a.vx += (face * v - m.a.vx).clamp(-30.0, 30.0);
                if m.pick == 0 && m.a.overlaps(&self.p.a, 2.0) && self.maul(m, 11.0, face * 210.0, -120.0) {
                    m.pick = 1;
                }
                if m.a.wall as f32 == face {
                    return self.ram(m);
                }
                // Over any edge, but not into the fire.
                let past = l.dx * face < -50.0;
                if past || m.t > 80 || m.a.ground && !self.hunt.nav.safe(&m.a, face, 34.0, 999.0) {
                    self.begin(m, Act::Back);
                }
            }
            Act::Back => {
                // Skids to a halt.
                m.a.vx *= if m.a.ground { 0.86 } else { 0.97 };
                if m.a.ground && m.t > 14 {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Stagger => {
                m.a.vx *= 0.8;
                if m.pick == SPENT {
                    if m.t % 22 == 1 {
                        self.cues.push(Cue::Click(x, y));
                    }
                    if self.beat(m, WINDING) {
                        m.aim.0 = spring;
                        self.begin(m, Act::Roam);
                    }
                } else if m.t > m.if_great(34, 60) {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                m.aim.0 -= 1.0;
                if m.aim.0 <= 0.0 && m.a.ground {
                    m.pick = SPENT;
                    return self.begin(m, Act::Stagger);
                }
                let level = (l.dy + 7.0 - m.a.h as f32 / 2.0).abs() < 16.0;
                let far = l.dx.abs();
                if l.sees && level && far < 185.0 && m.a.ground && m.t > 24 && self.may_strike() && self.hunt.nav.safe(&m.a, l.toward, far.min(150.0), 999.0) {
                    m.a.face = l.toward;
                    return self.begin(m, Act::Wind);
                }
                // The last of the spring turns slowly.
                self.chase(m, l, speed * (0.45 + 0.55 * (m.aim.0 / 110.0).min(1.0)));
            }
        }
    }

    /// Head first into a wall, which cracks; so does whatever is not a wall.
    fn ram(&mut self, m: &mut Mob) {
        let (x, y) = (m.a.mid().0 + m.a.face * 11.0, m.a.mid().1);
        self.world.shatter(x, y - 2.0, m.if_great(15.0, 10.0), 3, m.a.face * 50.0, -60.0);
        self.fx.push(Fx::Thud(x, y, 330.0));
        if let Some(b) = m.a.push {
            self.world.shove(b as usize, x, y, m.a.face * 260.0, -120.0);
        }
        (m.a.vx, m.a.vy) = (-m.a.face * 70.0, -90.0);
        m.pick = DAZED;
        self.begin(m, Act::Stagger);
    }

    // --------------------------------------------------------------- the coil

    /// Builds up a charge, and lets go: through the air, and into whatever
    /// metal or water it touches. Water shorts it out.
    pub(crate) fn coil(&mut self, m: &mut Mob, l: &Look) {
        let ((x, y), feet) = (m.a.mid(), m.a.y + m.a.h as f32);
        let speed = m.kit().speed;
        if m.a.wet > 8 && m.act != Act::Stagger && m.flinch == 0 {
            let charged = m.act == Act::Wind;
            m.flinch = 260;
            m.hp -= m.max_hp * if charged { 0.25 } else { 0.1 };
            m.flash = 6;
            self.shock_out(m, feet, if charged { 13.0 } else { 6.0 });
            return self.begin(m, Act::Stagger);
        }
        match m.act {
            Act::Wind => {
                self.stroll(m, if l.dx.abs() > 14.0 { l.toward } else { 0.0 }, speed * 0.35);
                if m.t == 2 {
                    self.cues.push(Cue::Hum(x, y));
                }
                if m.t > 30 && m.t % 4 == 0 {
                    let r = self.rng.next() >> 3;
                    self.world.live.push((x as i32 - 6 + (r % 13) as i32, (m.a.y + (r >> 5 & 7) as f32) as i32, 4));
                }
                if self.beat(m, CHARGE) {
                    self.begin(m, Act::Strike);
                    self.shock_out(m, feet, 13.0);
                    self.arcs(m);
                }
            }
            Act::Strike => self.rest(m, 46),
            Act::Stagger => {
                m.a.vx *= 0.8;
                if m.t % 12 == 0 {
                    self.world.throw(x as i32, m.a.y as i32 - 1, cell(SMOKE, 6), 0.0, -30.0);
                }
                if m.t > 130 {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                let near = l.d < 74.0 * m.reach() || l.d < 170.0 && self.wired(m);
                if near && l.sees && m.t > 40 && self.may_strike() {
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, speed);
                }
            }
        }
    }

    /// Whether a coil and the player touch the same metal or water.
    fn wired(&mut self, m: &Mob) -> bool {
        let touches = |w: &World, a: &Actor| w.on_metal(a) || a.wet > 0;
        self.ticks.is_multiple_of(16)
            && touches(&self.world, &m.a)
            && touches(&self.world, &self.p.a)
            && self.world.conduct(m.a.mid().0, m.a.y + m.a.h as f32).wets(&self.p.a)
    }

    /// Lets a coil's charge into what it stands on or in, if that carries any.
    fn shock_out(&mut self, m: &mut Mob, feet: f32, dmg: f32) {
        if m.a.wet > 0 || self.world.on_metal(&m.a) {
            let pool = self.shock_foes(m.a.mid().0, feet, dmg, 90);
            if pool.wets(&self.p.a) && self.maul(m, dmg, 0.0, -130.0) {
                self.afflict_player(Effect::Shock, 60);
            }
        }
    }

    /// And to everyone near, through the air.
    fn arcs(&mut self, m: &mut Mob) {
        let (x, y, arc) = (m.a.mid().0, m.a.y + 3.0, ARC * m.reach());
        self.cues.push(Cue::Burst(x, y, 16.0, Harm::Shock));
        self.hunt.gleams.push((Gleam::Ring(arc), (x, y), (x, y), 10));
        for i in 0..self.mobs.len() {
            let (ox, oy) = self.mobs[i].a.mid();
            if self.mobs[i].hp > 0.0 && !self.mobs[i].ghost() && (ox - x).hypot(oy - y) < arc && self.clear_line(x, y, ox, oy) {
                self.hunt.gleams.push((Gleam::Spark, (x, y), (ox, oy), 10));
                self.wound_by(i, 18.0 * ruin(self.depth), (ox - x).signum() * 60.0, -40.0, Blow::Spark);
                self.afflict(i, Effect::Shock, 90);
            }
        }
        let (px, py) = self.p.a.mid();
        if (px - x).hypot(py - y) < arc && self.clear_line(x, y, px, py) {
            self.hunt.gleams.push((Gleam::Spark, (x, y), (px, py), 10));
            if self.maul(m, 12.0, (px - x).signum() * 150.0, -90.0) {
                self.afflict_player(Effect::Shock, 60);
            }
        }
    }

    /// Whoever strikes a coil that holds a charge, with metal and by hand,
    /// takes some of it, and lets the rest of it out.
    pub(crate) fn sting_back(&mut self, i: usize) {
        let m = &self.mobs[i];
        if !m.charged() || self.p.class.shoots() {
            return;
        }
        let ((x, y), (px, py)) = (m.a.mid(), self.p.a.mid());
        if (px - x).hypot(py - y) > 52.0 {
            return;
        }
        (self.mobs[i].act, self.mobs[i].t) = (Act::Strike, 0);
        self.hunt.gleams.push((Gleam::Spark, (x, y), (px, py), 8));
        self.cues.push(Cue::Arc(x, y, px, py));
        self.hurt(5.0 * self.sting(), (px - x).signum() * 120.0, -70.0);
    }
}

impl Mob {
    /// A sentry that still hangs on its ceiling.
    pub fn hung(&self) -> bool {
        self.kind == Foe::Sentry && self.phase == HUNG
    }

    /// A coil that has built up enough of a charge to see, and to feel.
    pub fn charged(&self) -> bool {
        self.kind == Foe::Coil && self.act == Act::Wind && self.t > CHARGE / 3
    }
}
