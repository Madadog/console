//! The engine: it stands where it was built, and its hall does the fighting.
//! Arms come down on marked lanes, flames shoot up between them, gears roll
//! out of its hatch and water runs from the pipes for a shock to run through.
//!
//! Every few jobs it has to let off steam, and then its core lies open. An
//! arm that comes down on something hard jams, and that opens it as well.

use crate::cells::*;
use crate::gen::*;
use crate::props::prop_cells;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;

// Its jobs.
pub const PRESS: u32 = 0;
pub const JETS: u32 = 1;
pub const GEARS: u32 = 2;
pub const STOKE: u32 = 3;
pub const SPARK: u32 = 4;
pub const HOUNDS: u32 = 5;
pub const VENT: u32 = 6;

/// How long it winds up for each of them.
const WINDS: [f32; 7] = [40.0, 44.0, 36.0, 28.0, 66.0, 40.0, 44.0];

/// Cells from its middle to the first arm on each side, and from arm to arm.
/// The flames are halfway between.
pub const NEXT: i32 = 52;
pub const APART: i32 = 36;
/// Half as wide as an arm's head, and how tall that is.
pub const HEAD: (i32, i32) = (8, 12);
/// Cells an arm comes down in a tick, and goes up.
const DROP: i32 = 12;
const LIFT: f32 = 2.4;
/// How long a flame burns, and how high.
const BURN: i32 = 42;
pub const FLAME: i32 = 40;
/// How far the rams at its feet reach out.
const RAM: f32 = 46.0;
/// Jobs between one letting off of steam and the next.
const JOBS: i32 = 3;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Press {
    Idle,
    /// Comes down in so many ticks: its lane is marked.
    Warn(i32),
    Down,
    /// Lies there for so many ticks before it goes up.
    Hold(i32),
    /// Stuck on something hard.
    Jam(i32),
}

#[derive(Clone)]
pub struct Arm {
    pub x: i32,
    /// Where the foot of its head is when it is up, how far below that it is,
    /// and what it will come down on.
    pub top: i32,
    pub out: f32,
    pub low: i32,
    pub act: Press,
}

impl Arm {
    pub fn foot(&self) -> i32 {
        self.top + self.out as i32
    }
}

/// What the engine has built into its hall.
#[derive(Clone, Default)]
pub struct Plant {
    pub arms: Vec<Arm>,
    /// Flames in the floor: where, and ticks until they burn, or below 0,
    /// until they are out again.
    pub jets: Vec<(i32, i32)>,
    pub floor: i32,
    /// Jobs since it last let off steam.
    pub steam: i32,
    /// Ticks that the pipes still run.
    pub pour: i32,
    /// Whether the arms go one after the other, or after the player.
    wave: bool,
    /// Where it is bolted down.
    spot: Option<(f32, f32)>,
}

impl Plant {
    /// Where the engine's feet are, or were.
    pub fn middle(&self) -> Option<(i32, i32)> {
        self.spot.map(|s| (s.0 as i32 + kit(Foe::Engine).w / 2, self.floor))
    }

    /// The arm or the flame that is about to hurt whoever is at (`x`, `y`):
    /// where it is, and in how many ticks.
    pub fn threat(&self, x: f32, y: f32) -> Option<(f32, i32)> {
        let near = |at: i32, far: i32| (at as f32 - x).abs() < far as f32;
        let arm = self.arms.iter().find_map(|a| match a.act {
            Press::Warn(t) if t < 40 && near(a.x, HEAD.0 + 6) && a.low as f32 > y => Some((a.x as f32, t)),
            _ => None,
        });
        arm.or_else(|| self.jets.iter().find(|j| (1..30).contains(&j.1) && self.low(y) && near(j.0, 11)).map(|j| (j.0 as f32, j.1)))
    }

    /// Whether a flame burns at (`x`, `y`), or is about to.
    pub fn burns(&self, x: f32, y: f32) -> bool {
        self.low(y) && self.jets.iter().any(|j| j.1 != 0 && j.1 < 20 && (j.0 as f32 - x).abs() < 9.0)
    }

    fn low(&self, y: f32) -> bool {
        self.floor as f32 - y < (FLAME + 8) as f32
    }

    /// How far the needle on its dial has come: 1 is full.
    pub fn pressure(&self) -> f32 {
        self.steam as f32 / (JOBS + 1) as f32
    }
}

impl Mob {
    /// Whether the engine's shutter is up.
    pub fn gapes(&self) -> bool {
        self.kind == Foe::Engine && (self.act == Act::Stagger || self.pick == VENT && matches!(self.act, Act::Hurl | Act::Strike))
    }

    /// How far out the rams at its feet are.
    pub fn ram(&self) -> f32 {
        if self.act != Act::Charge || self.pick != STOKE {
            return 0.0;
        }
        let t = self.t as f32;
        RAM * (t / 5.0).min(1.0).min((26.0 - t) / 12.0).max(0.0)
    }

    /// What gets through its plates.
    pub(crate) fn plates(&self, blunt: bool) -> f32 {
        let k = match self.act {
            Act::Stagger => 0.9,
            _ if self.gapes() => 1.6,
            _ => 0.55,
        };
        k * if blunt { 1.3 } else { 1.0 }
    }
}

impl Run {
    pub(crate) fn engine(&mut self, m: &mut Mob, l: &Look) {
        let haste = if m.phase > 0 { 0.85 } else { 1.0 };
        m.a.ground = true;
        let after = |t: f32| m.t as f32 > t * haste;
        match m.act {
            Act::Roam => {
                if after(26.0) {
                    let n = self.next_job(m, l);
                    self.plan(m, n);
                }
            }
            Act::Wind => {
                if m.t == 1 {
                    self.start_job(m);
                }
                let (x, y) = m.a.mid();
                if m.pick == VENT && m.t % 5 == 0 {
                    self.world.spray(x, m.a.y + 4.0, STEAM, 2, 60.0);
                }
                if !after(WINDS[m.pick.min(VENT) as usize]) {
                    return;
                }
                match m.pick {
                    PRESS | STOKE => return self.begin(m, Act::Charge),
                    GEARS | SPARK => return self.begin(m, Act::Hurl),
                    VENT => {
                        self.cues.push(Cue::Quake(x, y));
                        return self.begin(m, Act::Hurl);
                    }
                    HOUNDS => self.let_out(m),
                    _ => {}
                }
                self.begin(m, Act::Strike);
            }
            Act::Charge if m.pick == STOKE => self.stoke(m, l),
            Act::Charge => {
                // Arm after arm, wherever the player is by now.
                if !self.hunt.plant.wave && m.t < 60 && m.t % 26 == 1 {
                    self.press_near(32);
                }
                if m.t > 74 {
                    self.begin(m, Act::Strike);
                }
            }
            Act::Hurl => match m.pick {
                GEARS => self.roll_out(m, l),
                SPARK => {
                    if m.t % 10 == 1 {
                        self.shock_floor(m);
                    }
                    if m.t > 56 {
                        self.begin(m, Act::Strike);
                    }
                }
                _ => self.let_off(m, l),
            },
            Act::Stagger => self.rest(m, 140),
            _ => self.rest(m, if m.pick == VENT { 150 } else { 38 }),
        }
    }

    /// What it does next: whoever comes close is seen to first.
    fn next_job(&mut self, m: &Mob, l: &Look) -> u32 {
        if self.hunt.plant.steam >= JOBS + (m.phase > 0) as i32 {
            return VENT;
        }
        self.hunt.plant.steam += 1;
        if l.dx.abs() < m.a.w as f32 / 2.0 + RAM * 0.7 && l.dy.abs() < 40.0 && m.pick != STOKE {
            return STOKE;
        }
        let crew = self.mobs.iter().filter(|o| o.thrall && !o.link() && o.hp > 0.0).count();
        let gears = self.world.bodies.iter().flatten().filter(|b| b.prop == Some(Prop::Gear)).count();
        let mut jobs = vec![PRESS, JETS];
        if gears < 5 {
            jobs.push(GEARS);
        }
        if m.phase > 0 {
            jobs.push(SPARK);
            if crew == 0 {
                jobs.push(HOUNDS);
            }
        }
        self.one_of(m, &jobs)
    }

    /// Sets going what has to start before it is done winding up.
    fn start_job(&mut self, m: &Mob) {
        let (x, px) = (m.a.mid().0 as i32, self.p.a.mid().0 as i32);
        match m.pick {
            PRESS => {
                self.hunt.plant.wave = m.phase > 0 && self.rng.next() >> 7 & 1 == 0;
                if !self.hunt.plant.wave {
                    return self.press_near(40);
                }
                // From one end to the other, and never all at once.
                let back = px > x;
                let mut order: Vec<usize> = (0..self.hunt.plant.arms.len()).collect();
                order.sort_by_key(|&i| self.hunt.plant.arms[i].x * if back { -1 } else { 1 });
                for (n, i) in order.into_iter().enumerate() {
                    self.press(i, 40 + 9 * n as i32);
                }
            }
            JETS => self.light(44, |jet| m.phase > 0 || (jet > x) == (px > x)),
            SPARK => self.hunt.plant.pour = 124,
            VENT => self.hunt.plant.steam = 0,
            _ => {}
        }
        if m.phase > 1 && matches!(m.pick, GEARS | HOUNDS) {
            // Flames all the while.
            self.light(50, |jet| (jet > x) == (px > x));
        }
    }

    // ---------------------------------------------------------------- the arms

    /// Marks an arm's lane, if the arm is up and has room to come down.
    fn press(&mut self, i: usize, warn: i32) -> bool {
        let arm = &self.hunt.plant.arms[i];
        let (x, top) = (arm.x, arm.top);
        if arm.act != Press::Idle || arm.out > 20.0 || !self.world.grid.holds(x, top, x, top + 100, HEAD.0 + 2) {
            return false;
        }
        let under = |y: i32| (1 - HEAD.0..HEAD.0).step_by(2).any(|d| self.world.grid.kind(x + d, y) == Kind::Solid);
        let Some(low) = (top + 2..self.hunt.plant.floor + 8).find(|&y| under(y)) else { return false };
        if low < top + 24 {
            return false;
        }
        let arm = &mut self.hunt.plant.arms[i];
        (arm.low, arm.act) = (low, Press::Warn(warn));
        true
    }

    /// The arm nearest to the player that is free.
    fn press_near(&mut self, warn: i32) {
        let px = self.p.a.mid().0 as i32;
        let mut order: Vec<usize> = (0..self.hunt.plant.arms.len()).collect();
        order.sort_by_key(|&i| (self.hunt.plant.arms[i].x - px).abs());
        for i in order.into_iter().take(3) {
            if self.press(i, warn) {
                break;
            }
        }
    }

    fn run_arms(&mut self, m: &mut Mob) {
        let mut arms = std::mem::take(&mut self.hunt.plant.arms);
        for arm in &mut arms {
            let (x, y) = (arm.x as f32, arm.foot() as f32);
            match &mut arm.act {
                Press::Idle => arm.out = (arm.out - LIFT).max(0.0),
                Press::Warn(t) => {
                    *t -= 1;
                    // It lets itself down a bit, and trembles.
                    arm.out = arm.out.max((6 - *t / 6).max(0) as f32);
                    if *t <= 0 {
                        arm.act = Press::Down;
                    }
                }
                Press::Down => self.come_down(arm, m),
                Press::Hold(t) => {
                    *t -= 1;
                    if *t <= 0 {
                        arm.act = Press::Idle;
                    }
                }
                Press::Jam(t) => {
                    *t -= 1;
                    if *t % 12 == 0 {
                        self.world.spray(x, y - 4.0, FIRE, 2, 90.0);
                    }
                    if *t <= 0 {
                        // What it is stuck on gives way at last.
                        self.world.shatter(x, y + 6.0, 13.0, 4, 0.0, -60.0);
                        arm.act = Press::Idle;
                    }
                }
            }
        }
        self.hunt.plant.arms = arms;
    }

    /// One tick of an arm's way down, through whoever is under it.
    fn come_down(&mut self, arm: &mut Arm, m: &mut Mob) {
        let from = arm.foot();
        let to = (from + DROP).min(arm.low);
        // Something loose in the way: hard and big enough, and it jams.
        for y in from..to {
            let Some(s) = (1 - HEAD.0..HEAD.0).step_by(2).find_map(|d| self.world.grid.body(arm.x + d, y)) else { continue };
            let Some(b) = &self.world.bodies[s as usize] else { continue };
            let hard = b.cells.iter().filter(|&&c| info((c >> 8) as Mat).hard >= 3).count() > 110;
            if b.prop == Some(Prop::Keg) {
                self.world.grid.events.push(Event::Heat(s, arm.x, y));
            } else if hard && m.flinch == 0 {
                arm.out = (y - arm.top) as f32;
                arm.act = Press::Jam(130);
                let (x, y) = (arm.x as f32, y as f32);
                self.fx.push(Fx::Thud(x, y, 300.0));
                self.cues.push(Cue::Block(x, y));
                self.cues.push(Cue::Quake(m.a.mid().0, m.a.mid().1));
                m.flinch = 400;
                return self.begin(m, Act::Stagger);
            } else {
                self.world.shatter(arm.x as f32, y as f32 + 4.0, HEAD.0 as f32 + 3.0, 4, 0.0, 40.0);
            }
        }
        arm.out = (to - arm.top) as f32;
        let hits = |a: &Actor| (a.mid().0 - arm.x as f32).abs() < (HEAD.0 + a.w / 2 - 1) as f32 && a.y < to as f32 && a.y + a.h as f32 > (from - HEAD.1) as f32;
        if hits(&self.p.a) {
            let side = if self.p.a.mid().0 < arm.x as f32 { -1.0 } else { 1.0 };
            self.maul(m, 14.0, side * 190.0, -90.0);
        }
        let dmg = 60.0 * ruin(self.depth);
        for i in 0..self.mobs.len() {
            if self.mobs[i].crushed == 0 && hits(&self.mobs[i].a) {
                self.mobs[i].crushed = 18;
                self.wound_by(i, dmg, 0.0, 60.0, Blow::Rubble);
            }
        }
        if to == arm.low {
            arm.act = Press::Hold(14);
            let (x, y) = (arm.x as f32, to as f32);
            self.fx.push(Fx::Thud(x, y, 340.0));
            // Wood and glass break under it, the floor does not.
            self.world.shatter(x, y, HEAD.0 as f32 + 1.0, 2, 0.0, -80.0);
            for s in 0..self.world.bodies.len() {
                let Some(b) = &self.world.bodies[s] else { continue };
                let (dx, dy) = (b.pose.x - x, b.pose.y - y);
                if dx.abs() < 34.0 && dy.abs() < 20.0 {
                    self.world.shove(s, x, y, dx.signum() * 60.0, -90.0);
                }
            }
        }
    }

    // --------------------------------------------------------------- the floor

    /// Flames in the floor, in `warm` ticks.
    fn light(&mut self, warm: i32, which: impl Fn(i32) -> bool) {
        for jet in self.hunt.plant.jets.iter_mut().filter(|j| j.1 == 0 && which(j.0)) {
            jet.1 = warm;
        }
    }

    fn run_jets(&mut self, m: &mut Mob) {
        let floor = self.hunt.plant.floor;
        for i in 0..self.hunt.plant.jets.len() {
            let (x, t) = self.hunt.plant.jets[i];
            if t == 0 {
                continue;
            }
            let t = if t == 1 { -BURN } else { t - t.signum() };
            self.hunt.plant.jets[i].1 = t;
            if t > 0 || !self.world.grid.holds(x, floor - FLAME, x, floor, 6) || self.world.grid.kind(x, floor - 4) == Kind::Solid {
                continue;
            }
            if t % 3 == 0 {
                let r = self.rng.next() >> 6;
                self.world.throw(x + (r % 5) as i32 - 2, floor - 2, cell(FIRE, 12), (r >> 4 & 31) as f32 - 15.5, -130.0 - (r >> 9 & 63) as f32);
            }
            let hits = |a: &Actor| (a.mid().0 - x as f32).abs() < (3 + a.w / 2) as f32 && a.y + a.h as f32 > (floor - FLAME) as f32 && a.y < floor as f32;
            if hits(&self.p.a) {
                let side = if self.p.a.mid().0 < x as f32 { -1.0 } else { 1.0 };
                if self.maul(m, 8.0, side * 120.0, -120.0) {
                    self.afflict_player(Effect::Burn, 60);
                }
            }
        }
    }

    /// Lets the pipes run, the ones over the player the most.
    fn run_pipes(&mut self) {
        let plant = &mut self.hunt.plant;
        if plant.pour == 0 {
            return;
        }
        plant.pour -= 1;
        let (t, top) = (plant.pour, plant.arms.first().map_or(plant.floor - 100, |a| a.top));
        let px = self.p.a.mid().0;
        for i in 0..self.hunt.plant.jets.len() {
            let x = self.hunt.plant.jets[i].0;
            let near = (x as f32 - px).abs() < 84.0;
            if (near || (t + i as i32) % 6 == 0) && self.world.grid.holds(x, top, x, top, 12) {
                let r = self.rng.next() >> 6;
                // Beside the grates, or it would be gone at once.
                let side = if t % 2 == 0 { 9 } else { -9 };
                self.world.throw(x + side + (r % 3) as i32 - 1, top - 4, cell(WATER, (r >> 5 & 15) as u8), (r >> 9 & 15) as f32 - 7.5, 130.0);
            }
        }
    }

    /// A shock into whatever is wet around the player.
    fn shock_floor(&mut self, m: &mut Mob) {
        let (floor, (px, _)) = (self.hunt.plant.floor, self.p.a.mid());
        let feet = (self.p.a.y as i32 + self.p.a.h).min(floor + 6);
        let at = m.a.mid();
        let mut places: Vec<i32> = self.hunt.plant.jets.iter().map(|j| j.0).filter(|&x| (x as f32 - px).abs() < 100.0).collect();
        places.push(px as i32);
        let mut hit = false;
        for x in places {
            let wet = |y: &i32| conducts(self.world.grid.mat(x, *y));
            let Some(y) = (feet - 5..=feet).rev().chain(floor - 5..floor + 4).find(wet) else { continue };
            self.hunt.gleams.push((Gleam::Spark, (at.0, m.a.y - 12.0), (x as f32, y as f32), 7));
            let pool = self.world.electrify(x as f32, y as f32);
            hit |= pool.wets(&self.p.a);
            for i in 0..self.mobs.len() {
                if self.mobs[i].status.shock == 0 && pool.wets(&self.mobs[i].a) {
                    self.wound_by(i, 12.0 * ruin(self.depth), 0.0, -40.0, Blow::Spark);
                    self.afflict(i, Effect::Shock, 60);
                }
            }
        }
        if m.t == 1 {
            self.cues.push(Cue::Arc(at.0, at.1, px, feet as f32));
        }
        if hit && self.maul(m, 8.0, 0.0, -130.0) {
            self.afflict_player(Effect::Shock, 60);
        }
    }

    // -------------------------------------------------------------- the engine

    /// Gears from its hatch, one after the other: along the floor, then at the
    /// player's head. Later on, a lit keg among them.
    fn roll_out(&mut self, m: &mut Mob, l: &Look) {
        let n = 2 + (m.phase > 0) as i32;
        if m.t % 24 == 1 && m.t / 24 < n {
            m.crushed = 40;
            let k = m.t / 24;
            let (x, feet) = (m.a.mid().0 + l.toward * 18.0, m.a.y + m.a.h as f32);
            let t = (l.dx.abs() / 190.0).clamp(0.6, 1.1);
            let arc = (l.dx / t, (l.dy + 10.0) / t - 0.5 * GRAVITY * self.world.floor.gravity() * t);
            if k == 2 {
                self.lit_keg(x, feet - 34.0, arc.0, arc.1, 110);
            } else {
                let (y, v) = if k == 0 { (feet - 12.0, (l.toward * 165.0, 0.0)) } else { (feet - 34.0, arc) };
                let (w, h, cells) = prop_cells(Prop::Gear, self.rng.next() >> 8);
                self.world.add_body(w, h, cells, Place::at(x, y), Vector::new(v.0, v.1), v.0 / 9.0, Some(Prop::Gear));
            }
            self.cues.push(Cue::Shoot);
        }
        if m.t > n * 24 {
            self.begin(m, Act::Strike);
        }
    }

    /// Rams shoot out at its feet, on both sides.
    fn stoke(&mut self, m: &mut Mob, l: &Look) {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        let far = m.a.w as f32 / 2.0 + m.ram();
        if m.t < 13 {
            let low = self.p.a.y + self.p.a.h as f32 > feet - 16.0;
            if low && l.dx.abs() < far + 3.0 {
                self.maul(m, 10.0, l.toward * 230.0, -130.0);
            }
            for s in 0..self.world.bodies.len() {
                let Some(b) = &self.world.bodies[s] else { continue };
                let (dx, dy) = (b.pose.x - x, b.pose.y - feet);
                if dx.abs() < far + 8.0 && (-20.0..4.0).contains(&dy) && self.world.velocity(s).0.abs() < 100.0 {
                    let k = self.world.mass(s).max(1.0);
                    self.world.shove(s, b.pose.x, b.pose.y, dx.signum() * 170.0 * k, -50.0 * k);
                }
            }
        }
        if m.t == 1 {
            self.fx.push(Fx::Thud(x, feet, 260.0));
            self.cues.push(Cue::Shoot);
        }
        if m.t > 26 {
            self.begin(m, Act::Strike);
        }
    }

    /// Its door opens for hounds.
    fn let_out(&mut self, m: &mut Mob) {
        for side in [-1.0, 1.0] {
            let mut o = Mob::new(Foe::Hound, None, self.depth, m.a.mid().0 + side * 14.0, m.a.y + m.a.h as f32);
            o.max_hp *= 0.6;
            (o.hp, o.awake, o.thrall, o.stun) = (o.max_hp, true, true, 16);
            (o.a.vx, o.a.vy) = (side * 130.0, -110.0);
            self.mobs.push(o);
        }
    }

    /// Steam on all sides, which pushes away whoever stands close.
    fn let_off(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        for side in [-1.0, 1.0] {
            let r = self.rng.next() >> 6;
            self.world.throw((x + side * 20.0) as i32, (y - 14.0) as i32 + (r % 30) as i32, cell(STEAM, (r >> 5 & 15) as u8), side * (120.0 + (r >> 9 & 127) as f32), 0.0);
        }
        if m.t == 1 {
            self.fx.push(Fx::Thud(x, y, 300.0));
            self.hunt.gleams.push((Gleam::Ring(64.0), (x, y), (x, y), 20));
        }
        if l.d < 62.0 && m.t < 16 {
            self.p.a.vx = l.toward * 170.0;
            if m.t == 8 && l.d < 46.0 {
                self.maul(m, 4.0, l.toward * 200.0, -90.0);
            }
        }
        if m.t > 24 {
            self.begin(m, Act::Strike);
        }
    }

    // ---------------------------------------------------------------- the hall

    /// Finds out where everything is.
    fn build(&mut self, m: &Mob) {
        let (x, feet) = (m.a.mid().0 as i32, (m.a.y + m.a.h as f32) as i32);
        let hall = self.world.floor.arena().filter(|r| (r.0..r.0 + r.2).contains(&x) && (r.1..r.1 + r.3).contains(&feet));
        let (from, to) = hall.map_or((x - 240, x + 240), |r| (r.0 + 24, r.0 + r.2 - 24));
        let way_out = hall.map(|_| self.world.floor.exit_pos().0);
        let free = |x: &i32| (from..to).contains(x) && way_out.is_none_or(|e| (e - x).abs() > 32);
        let top = self.ceiling(x as f32, feet as f32 - 60.0, 90).unwrap_or(feet - 140) + HEAD.1 + 3;
        let rows = |first: i32| (0..5).flat_map(move |k| [x - first - k * APART, x + first + k * APART]).filter(free);
        let plant = &mut self.hunt.plant;
        plant.arms = rows(NEXT).map(|x| Arm { x, top, out: 0.0, low: feet, act: Press::Idle }).collect();
        plant.jets = rows(NEXT + APART / 2).map(|x| (x, 0)).collect();
        plant.floor = feet;
        plant.spot = Some((m.a.x, m.a.y));
    }

    /// Whatever it does itself, its hall goes on. Ice stops it all.
    pub(crate) fn engine_tick(&mut self, m: &mut Mob) {
        if self.hunt.plant.spot.is_none() {
            self.build(m);
        }
        // Bolted down, and so whatever happens to the floor.
        (m.a.x, m.a.y) = self.hunt.plant.spot.unwrap();
        (m.a.vx, m.a.vy, m.a.face, m.a.ground) = (0.0, 0.0, 1.0, true);
        if !m.awake || m.status.frozen > 0 {
            return;
        }
        self.run_arms(m);
        self.run_jets(m);
        self.run_pipes();
        if m.phase > 1 && !m.gapes() && self.ticks.is_multiple_of(130) && self.hunt.plant.jets.iter().all(|j| j.1 == 0) {
            // Near the end the arms no longer wait to be told. While there
            // are flames, their lanes are the way out.
            self.press_near(40);
        }
    }

    /// It falls apart, and everything stops where it is.
    pub(crate) fn burst_engine(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        let plant = &mut self.hunt.plant;
        plant.pour = 0;
        for jet in &mut plant.jets {
            jet.1 = 0;
        }
        for arm in &mut plant.arms {
            arm.act = Press::Idle;
        }
        // The belts that fed it stand still.
        if let Some((x, y, w, h)) = self.world.floor.arena() {
            for (x, y) in (y..y + h).flat_map(|y| (x..x + w).map(move |x| (x, y))) {
                if belt(self.world.grid.mat(x, y)) != 0 {
                    self.world.grid.set(x, y, cell(IRON, 4));
                }
            }
        }
        // What is left of it is too big to climb over in one piece.
        for (dy, r) in [(-8.0, 30.0), (-20.0, 20.0), (2.0, 22.0)] {
            self.world.shatter(x, y + dy, r, 4, 0.0, -110.0);
        }
        self.world.spray(x, y, STEAM, 60, 170.0);
        self.world.spray(x, y, FIRE, 30, 190.0);
        for side in [-1.0, 1.0] {
            let (w, h, cells) = prop_cells(Prop::Gear, 5);
            self.world.add_body(w, h, cells, Place::at(x + side * 12.0, y), Vector::new(side * 80.0, -150.0), side * 9.0, Some(Prop::Gear));
        }
        self.cues.push(Cue::Quake(x, y));
    }
}
