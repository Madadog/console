//! Four of those that bar the way out; the rest are in `glutton.rs`, `worm.rs`
//! and `engine.rs`. Each has a handful of attacks, wound up to
//! in plain sight, and gets worse as it is worn down. `pick` is the attack.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;

/// Below which share of health each boss's next phase starts.
pub(crate) const PHASES: [f32; 2] = [0.55, 0.25];

// The warden's attacks.
const SLAM: u32 = 0;
const RAM: u32 = 1;
const BOULDER: u32 = 2;
const LEAP: u32 = 3;
const ROOF: u32 = 4;

// The queen's. From `LURK` up, she is on the ceiling.
const BITE: u32 = 0;
const WEBS: u32 = 1;
const SPIT: u32 = 2;
const LAY: u32 = 3;
const LURK: u32 = 8;
const POUNCE: u32 = 9;

// The smelter's.
const FISTS: u32 = 0;
const THROW: u32 = 1;
const BREATH: u32 = 2;
const KEGS: u32 = 3;
const MELT: u32 = 4;

// The king's.
const SWEEP: u32 = 0;
const RAISE: u32 = 1;
const STEP: u32 = 2;
const ORBS: u32 = 3;
const FALL: u32 = 4;
const RAIN: u32 = 5;
const RINGS: u32 = 6;

/// What gets through a smelter's shell: little, until water cracks it or its
/// door stands open.
pub(crate) fn smelter_armour(m: &mut Mob, blunt: bool) -> f32 {
    if m.haste > 0 {
        return 1.0;
    }
    let open = matches!(m.act, Act::Strike | Act::Stagger);
    let k = if m.poise > 0.0 { 1.7 } else if open { 0.9 } else { 0.35 };
    k * if blunt { 1.3 } else { 1.0 }
}

impl Run {
    /// What goes on whatever a boss is doing.
    pub(crate) fn boss_tick(&mut self, m: &mut Mob) {
        if !m.awake {
            return;
        }
        let left = m.hp / m.max_hp;
        if (m.phase as usize) < PHASES.len() && left < PHASES[m.phase as usize] && m.hp > 0.0 && m.a.ground && matches!(m.act, Act::Roam | Act::Strike) {
            m.phase += 1;
            m.wait = 0;
            let (x, y) = m.a.mid();
            self.cues.push(Cue::Quake(x, y));
            self.hunt.gleams.push((Gleam::Ring(70.0), (x, y), (x, y), 24));
            // A roar throws everything back.
            for s in 0..self.world.bodies.len() {
                let Some(b) = &self.world.bodies[s] else { continue };
                let (bx, by) = (b.pose.x - x, b.pose.y - y);
                if bx.hypot(by) < 80.0 {
                    self.world.shove(s, x, y, bx.signum() * 140.0, -160.0);
                }
            }
            self.begin(m, Act::Strike);
        }
        match m.kind {
            Foe::Queen if m.status.burn > 0 => {
                // She is as dry as her webs.
                m.hp -= if m.a.web > 0 { 60.0 } else { 26.0 } * DT * brunt(self.depth);
            }
            Foe::Smelter => {
                m.poise = (m.poise - 1.0).max(0.0);
                if m.a.wet > 12 && m.a.hot == 0 && m.a.sour == 0 {
                    if m.poise <= 0.0 {
                        // Quenched: the shell cracks.
                        let (x, y) = m.a.mid();
                        self.world.spray(x, y, STEAM, 50, 130.0);
                        self.world.spray(x, y, GRAVEL, 14, 130.0);
                        self.fx.push(Fx::Crack(x, y, 90));
                        self.begin(m, Act::Stagger);
                    }
                    m.poise = 420.0;
                }
            }
            Foe::Worm => self.worm_tick(m),
            Foe::Engine => self.engine_tick(m),
            _ => {}
        }
    }

    /// Winds up attack `n`.
    pub(crate) fn plan(&mut self, m: &mut Mob, n: u32) {
        m.pick = n;
        self.begin(m, Act::Wind);
    }

    /// One of these, but not the one it did last.
    pub(crate) fn one_of(&mut self, m: &Mob, picks: &[u32]) -> u32 {
        let i = (self.rng.next() >> 4) as usize % picks.len();
        if picks[i] == m.pick { picks[(i + 1) % picks.len()] } else { picks[i] }
    }

    /// Lets pieces of the ceiling fall around the player: `n` of them, `gap`
    /// apart, the first right over them.
    pub(crate) fn quake_roof(&mut self, n: i32, gap: f32, after: i32) {
        let (px, py) = self.p.a.mid();
        for i in 0..n {
            let x = px + ((i + 1) / 2) as f32 * gap * if i % 2 == 0 { 1.0 } else { -1.0 };
            if let Some(y) = self.ceiling(x, py - 8.0, 190) {
                self.hunt.omens.push((Omen::Fall, x, y as f32 + 1.0, after + i * 7));
            }
        }
    }

    // ------------------------------------------------------------- the warden

    /// Charges, slams, throws boulders and comes down from above. A charge
    /// that ends at a wall leaves it stunned.
    pub(crate) fn warden(&mut self, m: &mut Mob, l: &Look) {
        let late = m.phase > 0;
        let haste = if late { 0.78 } else { 1.0 };
        let after = |t: f32| m.t as f32 > t * haste;
        match m.act {
            Act::Roam => {
                m.a.face = l.toward;
                if after(46.0) && m.a.ground {
                    let n = if l.dx.abs() < 42.0 && l.dy.abs() < 46.0 {
                        SLAM
                    } else if l.dy < -50.0 {
                        self.one_of(m, &[BOULDER, LEAP])
                    } else if m.wait > 0 {
                        // It has just run into a wall, and won't be had again
                        // at once.
                        self.one_of(m, if late { &[BOULDER, LEAP, ROOF] } else { &[BOULDER, LEAP] })
                    } else if late {
                        self.one_of(m, &[RAM, BOULDER, LEAP, ROOF])
                    } else {
                        self.one_of(m, &[RAM, BOULDER, RAM, LEAP])
                    };
                    self.plan(m, n);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                let t = [40.0, 50.0, 38.0, 40.0, 44.0][m.pick.min(4) as usize];
                if m.pick != RAM || m.t < 30 {
                    m.a.face = l.toward;
                }
                if !after(t) {
                    return;
                }
                match m.pick {
                    SLAM => {
                        self.slam(m, 26.0, 16.0, 12.0);
                        if late {
                            // The blow runs on along the floor.
                            let y = m.a.y + m.a.h as f32;
                            for k in 1..4 {
                                self.hunt.omens.push((Omen::Shock, m.a.mid().0 + m.a.face * (26.0 + 24.0 * k as f32), y, k * 9));
                            }
                        }
                        self.begin(m, Act::Strike);
                    }
                    RAM => self.begin(m, Act::Charge),
                    BOULDER => self.begin(m, Act::Hurl),
                    LEAP => {
                        // Over them, and down on where they stood.
                        m.aim = (m.a.mid().0 + l.dx, 0.0);
                        self.jump_to(m, m.aim.0, m.a.y + m.a.h as f32 - 34.0);
                        m.a.vy = -330.0;
                        self.begin(m, Act::Charge);
                    }
                    _ => {
                        self.slam(m, 20.0, 12.0, 12.0);
                        self.quake_roof(3, 34.0, 34);
                        self.begin(m, Act::Strike);
                    }
                }
            }
            Act::Charge if m.pick == LEAP => {
                if m.a.ground && m.t > 6 {
                    m.leap = None;
                    let (x, y) = (m.a.mid().0, m.a.y + m.a.h as f32);
                    let face = m.a.face;
                    self.slam(m, 0.0, 20.0, 13.0);
                    m.a.face = face;
                    self.cues.push(Cue::Quake(x, y));
                    for side in [-1.0, 1.0] {
                        for k in 1..if late { 4 } else { 2 } {
                            self.hunt.omens.push((Omen::Shock, x + side * (12.0 + 24.0 * k as f32), y, k * 9));
                        }
                    }
                    self.begin(m, Act::Strike);
                    m.t = -14;
                }
            }
            Act::Charge => {
                m.a.vx = m.a.face * if late { 205.0 } else { 178.0 };
                if m.a.overlaps(&self.p.a, 2.0) {
                    self.maul(m, 11.0, m.a.face * 240.0, -160.0);
                }
                if m.a.wall != 0 && m.t > 3 {
                    let (x, y) = m.a.mid();
                    self.world.shatter(x + m.a.face * 14.0, y, 15.0, 3, -m.a.face * 80.0, -60.0);
                    self.fx.push(Fx::Thud(x, y, 500.0));
                    self.cues.push(Cue::Quake(x, y));
                    m.a.vx = -m.a.face * 60.0;
                    // Each time it is baited, it is back on its feet sooner.
                    m.poise += 1.0;
                    m.wait = 420;
                    self.begin(m, Act::Stagger);
                } else if m.t > 80 {
                    self.begin(m, Act::Strike);
                }
            }
            Act::Hurl => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if m.t == 6 || (late && m.t == 28) {
                    let (w, h, cells) = prop_cells(Prop::Boulder, self.rng.next());
                    let (x, y) = m.a.mid();
                    let t = (l.dx.abs() / 230.0).clamp(0.4, 1.1);
                    let v = Vector::new(l.dx / t, (l.dy + 26.0) / t - 0.5 * GRAVITY * self.world.floor.gravity() * t);
                    self.world.add_body(w, h, cells, Place::at(x, y - 26.0), v, m.a.face * 4.0, Some(Prop::Boulder));
                    self.cues.push(Cue::Shoot);
                }
                if after(56.0) {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Stagger => {
                m.a.vx *= 0.85;
                if m.t as f32 > if late { 90.0 } else { 112.0 } * 0.84f32.powf(m.poise - 1.0).max(0.45) {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                m.a.vx *= 0.85;
                if after(56.0) {
                    self.begin(m, Act::Roam);
                }
            }
        }
    }

    // -------------------------------------------------------------- the queen

    /// Bites, spins webs, spits acid, lays eggs, and drops from the ceiling.
    /// Her webs burn, and so does she.
    pub(crate) fn queen(&mut self, m: &mut Mob, l: &Look) {
        let late = m.phase > 0;
        let haste = if late { 0.8 } else { 1.0 };
        let after = |t: f32| m.t as f32 > t * haste;
        let (x, y) = m.a.mid();
        let brood = self.hunt.eggs.len() + self.mobs.iter().filter(|o| o.thrall && !o.link() && o.hp > 0.0).count();
        match m.act {
            Act::Roam => {
                m.a.face = l.toward;
                if after(44.0) && m.a.ground {
                    let n = if l.d < 52.0 && m.pick != BITE {
                        BITE
                    } else if m.wait == 0 && self.ceiling(x, m.a.y, 170).is_some() {
                        LURK
                    } else {
                        self.one_of(m, if brood < 4 { &[WEBS, SPIT, BITE, LAY] } else { &[WEBS, SPIT, BITE] })
                    };
                    if n == LURK {
                        m.wait = 700;
                        m.pick = LURK;
                        return self.begin(m, Act::Back);
                    }
                    self.plan(m, n);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
            Act::Wind if m.pick >= LURK => {
                // Trembling, right above.
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                if after(30.0) {
                    m.a.vy = 220.0;
                    self.begin(m, Act::Charge);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if !after([34.0, 36.0, 34.0, 44.0][m.pick.min(3) as usize]) {
                    return;
                }
                match m.pick {
                    BITE => {
                        m.a.vx = l.toward * 190.0;
                        (m.a.vy, m.a.ground) = (-110.0, false);
                        return self.begin(m, Act::Charge);
                    }
                    WEBS => {
                        for k in 0..if late { 6 } else { 4 } {
                            let side = k as f32 * 34.0 - 50.0;
                            self.lob(m, ShotKind::Web, l.dx + side, l.dy - 20.0, 230.0, 4.0);
                        }
                    }
                    SPIT => {
                        for k in 0..if late { 4 } else { 3 } {
                            let t = 0.75 + 0.12 * k as f32;
                            let to = l.dx + (k as f32 - 1.0) * 30.0;
                            self.shoot(m, ShotKind::Spit, x + m.a.face * 12.0, y - 6.0, to / t, l.dy / t - 160.0 * t, 200, 10.0);
                        }
                    }
                    _ => {
                        for _ in 0..if late { 3 } else { 2 } {
                            self.lay(m);
                        }
                    }
                }
                self.begin(m, Act::Strike);
            }
            Act::Charge => {
                if m.a.overlaps(&self.p.a, 1.0) && self.maul(m, if m.pick >= LURK { 18.0 } else { 14.0 }, l.toward * 190.0, -130.0) {
                    self.afflict_player(Effect::Poison, 120);
                }
                if m.a.ground && m.t > 5 {
                    if m.pick >= LURK {
                        self.slam(m, 0.0, 20.0, 12.0);
                        // Down hard on her back: the time to strike.
                        self.begin(m, Act::Stagger);
                    } else {
                        self.begin(m, Act::Strike);
                    }
                }
            }
            Act::Back => {
                // Up to the ceiling.
                (m.a.vx, m.a.vy) = (m.a.vx * 0.8, -170.0);
                if self.ceiling(x, m.a.y + 1.0, 4).is_some() {
                    m.a.vy = 0.0;
                    self.begin(m, Act::Hide);
                } else if m.t > 120 {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Hide => {
                let v = if l.dx.abs() > 6.0 { l.toward * 74.0 / haste * self.pace(m) } else { 0.0 };
                if !self.creep(m, v) {
                    return self.begin(m, Act::Roam);
                }
                if m.t % 90 == 45 && brood < 5 {
                    self.lay(m);
                }
                if m.t % 70 == 69 {
                    self.lob(m, ShotKind::Web, l.dx, l.dy, 220.0, 4.0);
                }
                if m.t > 100 && l.dx.abs() < 14.0 || m.t > 400 {
                    self.plan(m, POUNCE);
                }
            }
            Act::Stagger => self.rest(m, if late { 60 } else { 85 }),
            _ => self.rest(m, 48),
        }
    }

    /// An egg, as a body that rolls about; it hatches unless it is broken.
    fn lay(&mut self, m: &Mob) {
        let (w, h) = EGG;
        let cells: Vec<u16> = (0..w * h)
            .map(|i| {
                let (dx, dy) = ((2 * (i % w) + 1 - w) as f32 / w as f32, (2 * (i / w) + 1 - h) as f32 / h as f32);
                let d = dx * dx + dy * dy * if dy < 0.0 { 1.0 } else { 1.15 };
                if d > 1.0 { 0 } else if d > 0.55 { cell(BONE, (13.0 - dx * 3.0) as u8) } else { cell(SLIME, (9.0 - dy * 5.0) as u8) }
            })
            .collect();
        let n = cells.iter().filter(|c| **c != 0).count();
        let (x, y) = (m.a.mid().0 - m.a.face * 10.0, m.a.y + m.a.h as f32 + if m.act == Act::Hide { 8.0 } else { -14.0 });
        let v = Vector::new(((self.rng.next() >> 6) % 160) as f32 - 80.0, if m.act == Act::Hide { 0.0 } else { -150.0 });
        if let Some(s) = self.world.add_body(w, h, cells, Place::at(x, y), v, 1.0, None) {
            self.hunt.eggs.push((s as u8, 300, n));
        }
    }

    // ------------------------------------------------------------ the smelter

    /// A walking furnace: fists, slag, a breath of fire, kegs, and floors
    /// turned to lava. Water cracks its shell.
    pub(crate) fn smelter(&mut self, m: &mut Mob, l: &Look) {
        let late = m.phase > 0;
        let haste = if late { 0.82 } else { 1.0 };
        let after = |t: f32| m.t as f32 > t * haste;
        let (x, y) = m.a.mid();
        if late && self.ticks.is_multiple_of(40) {
            // It leaks.
            let side = if self.ticks.is_multiple_of(80) { 1.0 } else { -1.0 };
            self.world.throw((x + side * 9.0) as i32, y as i32 + 4, cell(LAVA, 9), side * 50.0, -40.0);
        }
        match m.act {
            Act::Roam => {
                m.a.face = l.toward;
                if after(50.0) && m.a.ground {
                    let n = if l.dx.abs() < 40.0 && l.dy.abs() < 44.0 {
                        self.one_of(m, &[FISTS, FISTS, BREATH])
                    } else if l.dx.abs() < 95.0 {
                        self.one_of(m, if late { &[BREATH, THROW, MELT, KEGS] } else { &[BREATH, THROW, KEGS] })
                    } else {
                        self.one_of(m, if late { &[THROW, KEGS, MELT] } else { &[THROW, KEGS, THROW] })
                    };
                    self.plan(m, n);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if !after([40.0, 38.0, 46.0, 40.0, 52.0][m.pick.min(4) as usize]) {
                    return;
                }
                let feet = m.a.y + m.a.h as f32;
                match m.pick {
                    FISTS => {
                        self.slam(m, 26.0, 18.0, 17.0);
                        self.world.spray(x + m.a.face * 26.0, feet - 4.0, FIRE, 26, 170.0);
                        if late {
                            self.world.spray(x + m.a.face * 26.0, feet - 6.0, LAVA, 8, 120.0);
                        }
                    }
                    THROW => {
                        for k in 0..if late { 4 } else { 3 } {
                            let t = (l.d / 240.0).clamp(0.55, 1.0) + 0.1 * k as f32;
                            let to = l.dx + (k as f32 - 1.0) * 26.0;
                            self.shoot(m, ShotKind::Spit, x, y - 14.0, to / t, (l.dy + 14.0) / t - 160.0 * t, 200, 11.0);
                            if let Some(s) = self.shots.last_mut() {
                                s.id = SLAG;
                            }
                        }
                    }
                    BREATH => return self.begin(m, Act::Charge),
                    KEGS => {
                        m.crushed = 40;
                        for k in 0..if late { 3 } else { 2 } {
                            let t = 0.7 + 0.14 * k as f32;
                            let to = l.dx * (0.75 + 0.3 * k as f32);
                            self.lit_keg(x + m.a.face * 6.0, y - 26.0, (to / t).clamp(-300.0, 300.0), (l.dy + 26.0) / t - 0.5 * GRAVITY * self.world.floor.gravity() * t, 100 + k * 16);
                        }
                    }
                    _ => self.melt(l.dx + x, feet),
                }
                self.begin(m, Act::Strike);
            }
            Act::Charge => {
                // The breath: a cone in front of it, for most of a second.
                m.a.vx *= 0.8;
                let k = (m.t as f32 / 14.0).min(1.0);
                for _ in 0..3 {
                    let r = self.rng.next() >> 5;
                    let v = 150.0 + (r % 130) as f32;
                    self.world.throw((x + m.a.face * 14.0) as i32, (y - 2.0) as i32, cell(FIRE, 12), m.a.face * v * k, ((r >> 9) % 90) as f32 - 62.0);
                }
                let (px, py) = self.p.a.mid();
                let d = (px - x) * m.a.face;
                if d > 0.0 && d < 14.0 + 62.0 * k && (py - y).abs() < 9.0 + d * 0.28 && self.clear_line(x, y, px, py) && self.maul(m, 11.0, m.a.face * 120.0, -60.0) {
                    self.afflict_player(Effect::Burn, 90);
                }
                if m.t > 52 {
                    self.begin(m, Act::Strike);
                    m.t = -24;
                }
            }
            Act::Stagger => self.rest(m, 130),
            _ => self.rest(m, 58),
        }
    }

    /// Turns the top of the floor at (`x`, `y`) to lava.
    fn melt(&mut self, x: f32, y: f32) {
        self.fx.push(Fx::Crack(x, y, 60));
        for dx in -13..=13 {
            let cx = x as i32 + dx;
            let Some(top) = (y as i32 - 12..y as i32 + 30).find(|&r| self.world.grid.kind(cx, r) == Kind::Solid) else { continue };
            for r in top..top + 4 {
                if matches!(self.world.grid.mat(cx, r), ROCK | BRICK | STONE | MOSS | WOOD | BEAM | OBSIDIAN) {
                    self.world.grid.set_mat(cx, r, LAVA);
                }
            }
        }
    }

    // --------------------------------------------------------------- the king

    /// Sweeps, steps through the dark, calls up bones and brings the roof
    /// down; near the end, patterns across the whole hall.
    pub(crate) fn king(&mut self, m: &mut Mob, l: &Look) {
        let haste = [1.0, 0.85, 0.75][m.phase.min(2) as usize];
        let after = |t: f32| m.t as f32 > t * haste;
        let (x, y) = m.a.mid();
        match m.act {
            Act::Roam => {
                m.a.face = l.toward;
                if after(40.0) && m.a.ground {
                    let bones = self.mobs.iter().filter(|o| o.thrall && !o.link() && o.hp > 0.0).count();
                    let n = if m.phase >= 2 && m.wait == 0 {
                        m.wait = 420;
                        if (self.rng.next() >> 4).is_multiple_of(2) { RAIN } else { RINGS }
                    } else if l.d < 46.0 {
                        self.one_of(m, &[SWEEP, SWEEP, STEP])
                    } else if m.phase == 0 {
                        self.one_of(m, if bones < 3 { &[STEP, ORBS, RAISE] } else { &[STEP, ORBS] })
                    } else {
                        self.one_of(m, if bones < 3 { &[STEP, ORBS, FALL, RAISE] } else { &[STEP, ORBS, FALL] })
                    };
                    self.plan(m, n);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                if m.pick != SWEEP || m.t < 18 {
                    m.a.face = l.toward;
                }
                if !after([30.0, 46.0, 20.0, 34.0, 44.0, 56.0, 50.0][m.pick.min(6) as usize]) {
                    return;
                }
                match m.pick {
                    SWEEP => {
                        m.a.vx = m.a.face * 130.0;
                        return self.begin(m, Act::Charge);
                    }
                    RAISE => {
                        let n = 2 + (m.phase > 0) as i32;
                        for k in 0..n {
                            let bx = x + (k as f32 - (n - 1) as f32 / 2.0) * 38.0;
                            let kind = if m.phase > 0 && k == 0 { Foe::Archer } else { Foe::Skeleton };
                            let mut o = Mob::new(kind, None, self.depth, bx, m.a.y + m.a.h as f32);
                            if o.a.hits(&self.world.grid, o.a.x as i32, o.a.y as i32, o.a.w, o.a.h) {
                                continue;
                            }
                            o.max_hp *= 0.45;
                            (o.hp, o.awake, o.thrall, o.stun) = (o.max_hp, true, true, 40);
                            self.world.spray(bx, o.a.y + 10.0, ASH, 10, 90.0);
                            self.mobs.push(o);
                        }
                    }
                    STEP => {
                        // Gone; and then behind them.
                        m.aim = (x, y);
                        (m.a.vx, m.a.vy) = (0.0, 0.0);
                        return self.begin(m, Act::Back);
                    }
                    ORBS => {
                        let n = 3 + m.phase as i32;
                        for k in 0..n {
                            let a = -std::f32::consts::FRAC_PI_2 + (k as f32 - (n - 1) as f32 / 2.0) * 0.6;
                            self.shoot(m, ShotKind::Orb, x, y - 14.0, a.cos() * 120.0, a.sin() * 120.0, 210 + k * 12, 10.0);
                        }
                    }
                    FALL => self.quake_roof(5 + 2 * (m.phase > 1) as i32, 30.0, 40),
                    _ => return self.begin(m, Act::Hurl),
                }
                self.begin(m, Act::Strike);
            }
            Act::Charge => {
                // The blade comes round, once, and again when he is angry.
                m.a.vx *= 0.92;
                if (5..12).contains(&m.t) && self.in_front(m, 38.0, 24.0) {
                    self.maul(m, 15.0, m.a.face * 190.0, -120.0);
                }
                if m.t == 14 && m.phase > 0 && m.aim.1 >= 0.0 {
                    m.aim = (0.0, -1.0);
                    m.a.face = l.toward;
                    self.begin(m, Act::Wind);
                    (m.pick, m.t) = (SWEEP, 12);
                } else if m.t > 16 {
                    m.aim = (0.0, 0.0);
                    self.begin(m, Act::Strike);
                }
            }
            Act::Back => {
                if m.t == 14 {
                    // Behind their back, if there is room, or in front.
                    let (px, py) = (x + l.dx, y + l.dy);
                    let feet = py + 7.0;
                    for side in [-self.p.a.face, self.p.a.face, 0.0] {
                        let Some(s) = self.hunt.nav.spot(px + side * 30.0, feet) else { continue };
                        let (nx, ny) = (px + side * 30.0 - m.a.w as f32 / 2.0, (s.y - m.a.h) as f32);
                        if !s.bad && !m.a.hits(&self.world.grid, nx as i32, ny as i32, m.a.w, m.a.h) {
                            (m.a.x, m.a.y) = (nx, ny);
                            break;
                        }
                    }
                }
                if m.t > 26 {
                    m.aim = (0.0, 0.0);
                    if m.a.hits(&self.world.grid, m.a.x as i32, m.a.y as i32, m.a.w, m.a.h) {
                        // Shut in by rubble: it breaks.
                        self.world.carve(m.a.mid().0, m.a.mid().1, 16.0, 3, 0.0, -60.0);
                    }
                    m.a.face = if self.p.a.mid().0 < m.a.mid().0 { -1.0 } else { 1.0 };
                    self.plan(m, SWEEP);
                }
            }
            Act::Hurl => self.hall(m),
            Act::Stagger => self.rest(m, 90),
            _ => self.rest(m, if m.phase > 1 { 40 } else { 54 }),
        }
    }

    /// The king's patterns: shards that rain down in rows with a gap that
    /// moves, or rings of them that open at one side.
    fn hall(&mut self, m: &mut Mob) {
        m.a.vx *= 0.7;
        let (x, y) = m.a.mid();
        let beat = if m.pick == RAIN { 34 } else { 40 };
        if m.t % beat == 1 {
            let wave = m.t / beat;
            if m.pick == RAIN {
                let (px, py) = self.p.a.mid();
                let gap = ((wave * 2 + 3) % 7 - 3) as f32 * 26.0;
                for k in -8..=8 {
                    let sx = px + k as f32 * 20.0;
                    if (sx - px - gap).abs() < 21.0 {
                        continue;
                    }
                    if let Some(top) = self.ceiling(sx, py - 8.0, 150) {
                        self.shoot(m, ShotKind::Shard, sx, top as f32 + 3.0, 0.0, 108.0, 200, 9.0);
                    }
                }
            } else {
                let open = (self.rng.next() >> 5) as f32 * 0.001;
                let toward = (self.p.a.mid().1 - y).atan2(self.p.a.mid().0 - x);
                for k in 0..22 {
                    let a = k as f32 * std::f32::consts::TAU / 22.0;
                    if angle_between(a, toward + open.sin() * 0.5) < 0.42 {
                        continue;
                    }
                    self.shoot(m, ShotKind::Shard, x + a.cos() * 10.0, y + a.sin() * 10.0, a.cos() * 92.0, a.sin() * 92.0, 200, 9.0);
                }
            }
        }
        if m.t > beat * 5 {
            // Spent, for once.
            self.begin(m, Act::Stagger);
        }
    }
}
