//! Machines built into rooms: presses, steam vents, dart traps, dynamos, spouts
//! and belts. They run by themselves while the player is near, and hurt whoever
//! is in the way, foes as well. Each says so first, for long enough to get away.

use crate::cells::*;
use crate::foes::Blow;
use crate::maths::*;
use crate::run::*;
use crate::shots::Shell;
use crate::stuff::*;
use crate::tricks::Effect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gadget {
    /// A block that slams down by this much, and goes back.
    Press(u32),
    /// Blows steam straight up, now and then.
    Vent,
    /// Shoots darts when someone passes in front of it.
    Darts,
    /// Pours this out, a little at a time.
    Spout(Mat),
    /// A coil that lets shocks go into the metal and the water around it.
    Dynamo,
    /// Takes along what lies on it, over half this length either way.
    Belt(u32),
}

/// What a machine is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beat {
    Rest,
    /// About to go off, and showing it.
    Warn,
    Work,
    /// A press: down, and then on its way back.
    Hold,
    Back,
}

pub struct Machine {
    pub what: Gadget,
    pub p: V3,
    /// Which way it points, or takes things.
    pub d: V3,
    pub beat: Beat,
    pub t: u32,
    /// How far down a press is; what is left in a spout or a trap.
    pub out: f32,
    pub broken: bool,
}

/// How far off the player may be for any of them to run.
const NEAR: f32 = 190.0;
/// Half a press's width, and how high its head is.
pub const HEAD: (f32, f32) = (8.0, 10.0);
/// How long it waits, shakes before it drops, and stays down.
const PRESS: (u32, u32, u32) = (130, 42, 26);
const SLAM: (f32, f32) = (16.0, 58.0);
/// How long a vent is quiet, hisses and blows; how high, and where it scalds.
const BLOW: (u32, u32, u32) = (130, 50, 110);
pub const JET: f32 = 70.0;
const SCALD: f32 = 15.0;
/// How far a trap sees, how long it takes to go off, and to load; its darts.
const TRAP: (f32, u32, u32) = (110.0, 22, 84);
const QUIVER: f32 = 8.0;
/// Cells in a spout.
const SPOUT: f32 = 5000.0;
/// How long a dynamo is quiet and winds up, how far it gets, and what it does.
const DYNAMO: (u32, u32) = (170, 75);
pub const ARC: f32 = 46.0;
const JOLT: (f32, f32) = (9.0, 18.0);
/// How fast a belt goes.
const BELT: f32 = 24.0;

impl Machine {
    pub fn new(what: Gadget, p: V3, d: V3) -> Machine {
        // Not all in step.
        let t = hash(p.x as i32, p.y as i32, p.z as i32) >> 6 & 127;
        let out = match what {
            Gadget::Spout(_) => SPOUT,
            Gadget::Darts => QUIVER,
            _ => 0.0,
        };
        Machine { what, p, d, beat: Beat::Rest, t, out, broken: false }
    }
    fn turn_to(&mut self, b: Beat) {
        (self.beat, self.t) = (b, 0);
    }
    /// Whether what holds it is still there.
    fn holds(&self, w: &Cells) -> bool {
        match self.what {
            Gadget::Press(_) => [(0.0, 0.0), (2.0, 2.0), (-2.0, -2.0)].iter().any(|&(x, z)| w.solid(self.p + v3(x, 1.0, z))),
            Gadget::Belt(_) => [0.0, 6.0, -6.0].iter().any(|&t| w.solid(self.p + self.d * t - V3::UP * 0.5)),
            Gadget::Spout(_) => w.solid(self.p + V3::UP * 1.5),
            Gadget::Darts => w.solid(self.p - self.d * 1.5),
            _ => w.solid(self.p - V3::UP * 0.5),
        }
    }
}

impl Run {
    pub fn machines_run(&mut self) {
        let mut all = std::mem::take(&mut self.machines);
        for m in all.iter_mut().filter(|m| !m.broken) {
            // What has begun is seen through.
            self.face_near(m.p);
            if (m.p - self.me.mid()).len() > NEAR && m.beat == Beat::Rest {
                continue;
            }
            m.t += 1;
            if m.t % 16 == 0 && !m.holds(&self.site.w) {
                m.broken = true;
                self.cue(Cue::Burst(m.p, 6.0, 0xB0A090));
                continue;
            }
            match m.what {
                Gadget::Press(far) => self.press(m, far as f32),
                Gadget::Vent => self.vent(m),
                Gadget::Darts => self.darts(m),
                Gadget::Spout(stuff) => self.spout(m, stuff),
                Gadget::Dynamo => self.dynamo(m),
                Gadget::Belt(long) => self.belt(m, long as f32),
            }
        }
        self.machines = all;
        self.face_lead();
    }

    fn press(&mut self, m: &mut Machine, far: f32) {
        let low = |out: f32| m.p.y - HEAD.1 - out;
        match m.beat {
            Beat::Rest if m.t > PRESS.0 => {
                m.turn_to(Beat::Warn);
                self.cue(Cue::Hiss(m.p));
            }
            Beat::Rest => {}
            Beat::Warn => {
                m.out = [0.0, 1.0, 0.4, 1.4][m.t as usize / 3 % 4];
                if m.t >= PRESS.1 {
                    m.turn_to(Beat::Work);
                }
            }
            Beat::Work => {
                let v = (0.8 + m.t as f32 * 0.35).min(4.0);
                let y = low((m.out + v).min(far));
                m.out = (m.out + v).min(far);
                let over = |p: V3, r: f32, h: f32| (p.x - m.p.x).abs() < HEAD.0 + r && (p.z - m.p.z).abs() < HEAD.0 + r && p.y + h > y && p.y < y + HEAD.1;
                let aside = |p: V3| {
                    let d = (p - m.p).flat();
                    if d.len() < 0.5 { v3(1.0, 0.0, 0.0) } else { d.unit() }
                };
                self.each_up(|r| {
                    if over(r.me.p, r.me.r, r.me.h) {
                        let d = aside(r.me.p);
                        r.hurt(SLAM.0 * sting(r.strong), None, "A PRESS");
                        r.me.v += d * 90.0;
                    }
                });
                for i in 0..self.foes.len() {
                    let f = &self.foes[i];
                    if f.hp > 0.0 && !f.hidden() && !f.kind.boss() && over(f.a.p, f.a.r, f.a.h) && !f.crushed(self.tick) {
                        self.foes[i].pressed = self.tick;
                        let d = aside(self.foes[i].a.p);
                        self.strike(i, SLAM.1 * self.hero.crusher() * brunt(self.strong), d * 110.0, Blow::Rubble);
                    }
                }
                // It breaks what is weak.
                let mid = v3(m.p.x, y, m.p.z);
                let mut hit = false;
                for (x, z) in [(-4.0, -4.0), (4.0, -4.0), (-4.0, 4.0), (4.0, 4.0)] {
                    if self.site.w.solid(mid + v3(x, -1.0, z)) {
                        hit = self.site.dig(mid + v3(x, -1.0, z), 4.5, 2) == 0 || hit;
                    }
                }
                self.site.knock(mid, 8.0);
                if m.out >= far || hit || m.t > 90 {
                    m.turn_to(Beat::Hold);
                    self.cue(Cue::Slam(mid));
                }
            }
            Beat::Hold if m.t > PRESS.2 => m.turn_to(Beat::Back),
            Beat::Hold => {}
            Beat::Back => {
                m.out -= 0.6;
                if m.out <= 0.0 {
                    m.out = 0.0;
                    m.turn_to(Beat::Rest);
                }
            }
        }
    }

    fn vent(&mut self, m: &mut Machine) {
        let puff = |run: &mut Run, n: u32, high: f32| {
            for _ in 0..n {
                let p = m.p + v3(run.rng.between(-4.0, 4.0), run.rng.between(0.5, high), run.rng.between(-4.0, 4.0));
                let c = cell(p);
                if inside(c) && run.site.w.mat[index(c)] == AIR {
                    run.site.w.put(index(c), STEAM, 26);
                }
            }
        };
        match m.beat {
            Beat::Rest if m.t > BLOW.0 => {
                m.turn_to(Beat::Warn);
                self.cue(Cue::Hiss(m.p));
            }
            Beat::Warn => {
                if self.rng.int(0, BLOW.1 as i32) < m.t as i32 {
                    puff(self, 1, 6.0);
                }
                if m.t > BLOW.1 {
                    m.turn_to(Beat::Work);
                    self.cue(Cue::Hiss(m.p));
                }
            }
            Beat::Work => {
                puff(self, 5, JET * 0.7);
                let over = |p: V3, r: f32| (p.x - m.p.x).abs() < 6.0 + r && (p.z - m.p.z).abs() < 6.0 + r && (-2.0..JET).contains(&(p.y - m.p.y));
                self.each_up(|r| {
                    if over(r.me.p, 0.0) {
                        // It carries one up. Only near the grate is it hot.
                        let high = r.me.p.y - m.p.y;
                        r.me.v.y = (r.me.v.y + 11.0 * (1.0 - high / JET) + 2.0).min(80.0);
                        r.me.ground = false;
                        if high < SCALD && m.t % 10 == 0 {
                            r.hurt(5.0 * sting(r.strong), None, "STEAM");
                        }
                    }
                });
                for i in 0..self.foes.len() {
                    let f = &mut self.foes[i];
                    if f.hp > 0.0 && !f.hidden() && f.kit().weight < 3.0 && over(f.a.p, 0.0) {
                        let high = f.a.p.y - m.p.y;
                        f.a.v.y = (f.a.v.y + 9.0 * (1.0 - high / JET) + 2.0).min(70.0);
                        if high < SCALD && m.t % 15 == 0 {
                            self.strike(i, 7.0 * brunt(self.strong), V3::ZERO, Blow::Spark);
                        }
                    }
                }
                if m.t > BLOW.2 {
                    m.turn_to(Beat::Rest);
                }
            }
            _ => {}
        }
    }

    fn darts(&mut self, m: &mut Machine) {
        match m.beat {
            Beat::Rest if m.t > TRAP.2 && m.out > 0.0 && m.t % 4 == 0 => {
                let me = self.prey().1;
                let passes = |p: V3, r: f32| {
                    let to = p - m.p;
                    let far = to.dot(m.d);
                    (2.0..TRAP.0).contains(&far) && (to - m.d * far).len() < r + 3.0
                };
                let mut on = passes(me, 5.0);
                on |= self.foes.iter().any(|f| f.awake && f.hp > 0.0 && !f.hidden() && passes(f.a.mid(), f.a.r));
                if on {
                    m.turn_to(Beat::Warn);
                    self.cue(Cue::Hiss(m.p));
                }
            }
            Beat::Warn if m.t > TRAP.1 => {
                m.turn_to(Beat::Rest);
                m.out -= 1.0;
                self.shoot(m.p + m.d * 2.0, m.d * 150.0, Shell::Dart, 7.0 * sting(self.strong), false);
                // Foes run into them too.
                let far = self.site.w.cast(m.p + m.d * 2.0, m.d, TRAP.0).map_or(TRAP.0, |h| h.t);
                let hit = (0..self.foes.len()).filter_map(|i| self.foes[i].a.ray(m.p, m.d, 1.0).filter(|&t| t < far && self.foes[i].hp > 0.0 && !self.foes[i].hidden()).map(|t| (t, i))).min_by(|a, b| a.0.total_cmp(&b.0));
                if let Some((_, i)) = hit {
                    self.strike(i, 14.0 * brunt(self.strong), m.d * 40.0, Blow::Shot);
                    self.foes[i].ail(Effect::Poison, 120);
                }
            }
            _ => {}
        }
    }

    fn spout(&mut self, m: &mut Machine, stuff: Mat) {
        if m.out <= 0.0 || m.t % 2 != 0 || (m.p - self.me.mid()).len() > 130.0 {
            return;
        }
        for _ in 0..5 {
            let c = cell(m.p + v3(self.rng.between(-2.5, 2.5), -1.0, self.rng.between(-2.5, 2.5)));
            if inside(c) && self.site.w.mat[index(c)] == AIR {
                self.site.w.put(index(c), stuff, 0);
                m.out -= 1.0;
            }
        }
    }

    fn dynamo(&mut self, m: &mut Machine) {
        match m.beat {
            Beat::Rest if m.t > DYNAMO.0 => {
                m.turn_to(Beat::Warn);
                self.cue(Cue::Hiss(m.p));
            }
            Beat::Warn => {
                if m.t % 12 == 0 {
                    let a = self.rng.between(0.0, 6.28);
                    let p = m.p + V3::UP * 26.0;
                    self.cue(Cue::Arc(p, p + v3(a.cos() * 7.0, -9.0, a.sin() * 7.0)));
                }
                if m.t > DYNAMO.1 {
                    m.turn_to(Beat::Rest);
                    self.discharge(m.p, ARC);
                }
            }
            _ => {}
        }
    }

    /// Whether a shock gets at whoever stands there: by metal, or by water.
    fn earthed(&self, p: V3, wet: f32) -> bool {
        wet > 0.05 || [(0.0, 0.0), (2.0, 0.0), (-2.0, 0.0), (0.0, 2.0), (0.0, -2.0)].iter().any(|&(x, z)| matches!(self.site.w.get(cell(p + v3(x, -0.6, z))), COPPER | IRON | WATER))
    }

    /// Lets a shock go at a place: whoever stands on metal or in water has it.
    pub fn discharge(&mut self, p: V3, far: f32) {
        self.cue(Cue::Burst(p + V3::UP * 3.0, far * 0.4, 0x90D0FF));
        for i in 0..self.foes.len() {
            let f = &self.foes[i];
            if f.hp > 0.0 && !f.hidden() && f.a.ground && (f.a.p - p).len() < far && self.earthed(f.a.p, f.a.wet) {
                let to = f.a.p;
                self.cue(Cue::Arc(p + V3::UP * 3.0, to + V3::UP * 2.0));
                self.strike(i, JOLT.1 * brunt(self.strong), V3::UP * 40.0, Blow::Spark);
                self.foes[i].ail(Effect::Shock, 90);
            }
        }
        self.each_up(|r| {
            let me = r.me.p;
            if r.me.ground && (me - p).len() < far && r.earthed(me, r.me.wet) {
                r.cue(Cue::Arc(p + V3::UP * 3.0, me + V3::UP * 2.0));
                if r.hurt(JOLT.0 * sting(r.strong), None, "A DYNAMO") {
                    r.me.v.y = 45.0;
                }
            }
        });
    }

    fn belt(&mut self, m: &mut Machine, long: f32) {
        let on = |p: V3, up: f32| {
            let to = p - m.p;
            to.dot(m.d).abs() < long && to.flat().dot(v3(-m.d.z, 0.0, m.d.x)).abs() < 7.0 && (-1.0..up).contains(&to.y)
        };
        let v = m.d * BELT;
        self.each_up(|r| {
            if r.me.ground && on(r.me.p, 3.0) {
                r.me.v += v * 0.24;
            }
        });
        for f in &mut self.foes {
            if f.a.ground && f.hp > 0.0 && on(f.a.p, 3.0) {
                f.a.v += v * 0.16;
            }
        }
        if m.t % 20 == 0 {
            // What rests on it comes loose, and goes along.
            for t in [-0.8, -0.4, 0.0, 0.4, 0.8] {
                let p = m.p + m.d * (long * t) + V3::UP * 4.0;
                if self.site.w.solid(p) {
                    self.site.knock(p, 3.0);
                }
            }
        }
        for b in &mut self.site.bodies.list {
            if on(b.pos, b.radius + 3.0) {
                b.vel.x += (v.x - b.vel.x) * if m.d.x != 0.0 { 0.12 } else { 0.0 };
                b.vel.z += (v.z - b.vel.z) * if m.d.z != 0.0 { 0.12 } else { 0.0 };
                b.met = 20;
            }
        }
    }
}
