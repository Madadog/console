//! Machines built into rooms: pistons, steam vents, dart traps, dynamos and
//! spouts. They run by themselves while anyone is near, and hurt whoever is in
//! the way: foes as well. Each says so first, for long enough to get away.
//!
//! A piston is made of cells, so everything meets it the way it meets a wall.
//! It never moves onto anybody: it throws them out to the side, or stops.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::Fx;

/// What a machine is doing.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beat {
    Rest,
    /// About to go off, and showing it.
    Warn,
    Work,
    /// A piston: down, and then on its way back.
    Hold,
    Back,
}

#[derive(Clone)]
pub struct Machine {
    pub what: Gadget,
    /// Where it is fixed: see `Gadget`.
    pub x: i32,
    pub y: i32,
    pub beat: Beat,
    /// Ticks into what it is doing.
    pub t: i32,
    /// How far out it is, for a piston; how many cells or darts are left, for a
    /// spout or a trap; how high the steam gets, for a vent.
    pub out: i32,
    /// Whether it is there yet: it builds itself in when anyone first comes near.
    built: bool,
    /// Where a dynamo's charge is going to run.
    pub rail: Vec<(i32, i32)>,
}

/// Ticks after which a piston on its way up breaks what is in its way.
const LONG: i32 = 260;

/// Cells that a spout has in it.
const SPOUT: i32 = 900;

/// A piston's head, and the rod it hangs on.
pub const HEAD: (i32, i32) = (22, 10);
pub const ROD: i32 = 8;
/// How long it waits, shakes before it drops, and stays down.
const PISTON: (i32, i32, i32) = (130, 42, 26);
/// Damage to the player, before `sting`, and to foes.
const SLAM: (f32, f32) = (17.0, 58.0);

/// Half a vent's width, and how high its steam gets.
pub const VENT: i32 = 7;
pub const JET: i32 = 112;
/// How long it is quiet, hisses and blows.
const BLOW: (i32, i32, i32) = (130, 50, 120);
/// So far above the grate the steam scalds; further up it only carries.
pub const SCALD: i32 = 26;

/// How far a dart trap sees, how long it takes to go off, and to load.
const TRAP: (i32, i32, i32) = (170, 22, 84);
/// How many darts there are in it.
const QUIVER: i32 = 6;

/// How long a dynamo is quiet, and winds up. Then what its shock does.
const DYNAMO: (i32, i32) = (170, 75);
const JOLT: f32 = 9.0;
/// The size of its coil.
pub const COIL: (i32, i32) = (12, 26);

impl Machine {
    /// What of it can't be told from where it is: whether it is there yet, and
    /// how much is left in it.
    pub(crate) fn wear(&self) -> (bool, i32) {
        (self.built, self.out)
    }

    pub(crate) fn worn(&mut self, (built, out): (bool, i32)) {
        (self.built, self.out) = (built, out);
    }

    pub fn new(what: Gadget, x: i32, y: i32) -> Machine {
        // Not all in step: pistons go off one after the other along a row.
        let t = match what {
            Gadget::Piston(_) => x.rem_euclid(ROOM_W) * 2 / 3,
            _ => (hash(x, y, 21) % 120) as i32,
        };
        let out = match what {
            Gadget::Spout(_) => SPOUT,
            Gadget::Darts(_) => QUIVER,
            _ => 0,
        };
        Machine { what, x, y, beat: Beat::Rest, t, out, built: false, rail: Vec::new() }
    }

    fn turn_to(&mut self, b: Beat) {
        (self.beat, self.t) = (b, 0);
    }

    /// The cells it may touch: left, top, right and bottom.
    fn reach(&self) -> (i32, i32, i32, i32) {
        let (x, y) = (self.x, self.y);
        match self.what {
            Gadget::Piston(len) => (x - 40, y - 4, x + 40, y + len + HEAD.1 + 2),
            Gadget::Vent => (x - 12, y - JET, x + 12, y + 3),
            _ => (x, y, x, y),
        }
    }
}

/// Whether the rod is this far from the left edge of the head.
fn on_rod(dx: i32) -> bool {
    (0..ROD).contains(&(dx - (HEAD.0 - ROD) / 2))
}

/// The shade of a cell of a piston, `dx` from its left edge and `dy` from the
/// top of its head; the rod is above that.
fn metal(dx: i32, dy: i32) -> u16 {
    const ROUND: [u8; ROD as usize] = [2, 6, 11, 14, 11, 8, 5, 2];
    let (w, h) = HEAD;
    if dy < 0 {
        return if on_rod(dx) { cell(IRON, ROUND[(dx - (w - ROD) / 2) as usize]) } else { 0 };
    }
    let edge = dx == 0 || dx == w - 1;
    match dy {
        0 => cell(BRASS, 14),
        // An iron face, notched.
        _ if dy >= h - 3 => cell(IRON, if dx % 5 == 2 { 2 } else { 11 - 3 * (dy + 3 - h) as u8 }),
        _ if dy == h - 4 => cell(BRASS, 2),
        _ if edge => cell(BRASS, 4),
        _ if dy == 3 && (dx == 3 || dx == w - 4) => cell(BRASS, 15),
        _ => cell(BRASS, 9 - dy as u8 / 2),
    }
}

impl Run {
    pub(crate) fn run_machines(&mut self) {
        let (px, py) = self.p.a.mid();
        let mut all = std::mem::take(&mut self.machines);
        all.retain_mut(|m| {
            let (px, py) = if self.party.is_on() {
                self.face_near(m.x as f32, m.y as f32);
                self.p.a.mid()
            } else {
                (px, py)
            };
            let (dx, dy) = (px - m.x as f32, py - m.y as f32);
            let near = dx.abs() < 230.0 && dy.abs() < 170.0;
            let (x0, y0, x1, y1) = m.reach();
            // What has begun is seen through, but nothing out of the window is.
            if !near && m.beat == Beat::Rest || !self.world.grid.holds(x0, y0, x1, y1, 12) {
                return true;
            }
            m.t += 1;
            match m.what {
                Gadget::Spout(stuff) => self.spout(m, stuff),
                Gadget::Piston(len) => return self.piston(m, len),
                Gadget::Vent => return self.vent(m),
                Gadget::Darts(dir) => return self.darts(m, dir),
                Gadget::Dynamo => return self.dynamo(m),
            }
            true
        });
        self.machines = all;
    }

    /// Lets a few cells go at a time, unless what it fills is full.
    fn spout(&mut self, m: &mut Machine, stuff: Mat) {
        if m.out > 0 && m.t % 3 == 0 && self.world.grid.mat(m.x, m.y + 4) == EMPTY {
            m.out -= 1;
            let shade = (self.rng.next() >> 9 & 15) as u8;
            self.world.throw(m.x + (m.t / 3) % 3 - 1, m.y + 1, cell(stuff, shade), 0.0, 30.0);
        }
    }

    // ---------------------------------------------------------------- pistons

    /// Returns whether it still works.
    fn piston(&mut self, m: &mut Machine, len: i32) -> bool {
        if !m.built {
            m.built = true;
            if !self.free(m, 0, HEAD.1) {
                return false;
            }
            self.paint_piston(m, 0);
        }
        if !self.piston_holds(m) {
            // Off its mount: what is left of it comes down.
            let own = self.piston_cells(m);
            self.world.grid.begin_search();
            self.world.uproot(&own);
            return false;
        }
        let bottom = (m.y + m.out + HEAD.1) as f32;
        let x = m.x as f32;
        match m.beat {
            Beat::Rest if m.t > PISTON.0 => {
                m.turn_to(Beat::Warn);
                self.cues.push(Cue::Hiss(x, bottom));
            }
            Beat::Rest => {}
            Beat::Warn => {
                // It strains at its rod, and dust comes down.
                let to = [0, 2, 1, 3][m.t as usize / 3 % 4].min(m.t / 4);
                self.move_piston(m, to, 1.0);
                if m.t % 5 == 0 {
                    let side = if m.t % 2 == 0 { 1 } else { -1 };
                    self.world.throw(m.x + side * (HEAD.0 / 2 + 1), m.y + 1, cell(if m.t % 3 == 0 { STEAM } else { SMOKE }, 9), side as f32 * 24.0, 20.0);
                }
                if m.t >= PISTON.1 {
                    m.turn_to(Beat::Work);
                }
            }
            Beat::Work => {
                let v = (1 + m.t / 2).min(6);
                let to = (m.out + v).min(len);
                if !self.move_piston(m, to, v as f32) || m.out >= len || m.t > 90 {
                    m.turn_to(Beat::Hold);
                    let bottom = (m.y + m.out + HEAD.1) as f32;
                    self.fx.push(Fx::Thud(x, bottom, 160.0 + 40.0 * v as f32));
                    for side in [-1, 1] {
                        for i in 0..3 {
                            self.world.throw(m.x + side * (HEAD.0 / 2 + 1), bottom as i32 - 1 - i, cell(SMOKE, 8), side as f32 * (50.0 + 20.0 * i as f32), -20.0);
                        }
                    }
                }
            }
            Beat::Hold if m.t > PISTON.2 => m.turn_to(Beat::Back),
            Beat::Hold => {}
            Beat::Back => {
                self.move_piston(m, m.out - 1, 0.0);
                if m.out <= 0 {
                    m.turn_to(Beat::Rest);
                }
            }
        }
        true
    }

    /// Whether the ceiling still holds a piston, and it is all of a piece.
    fn piston_holds(&self, m: &Machine) -> bool {
        let g = &self.world.grid;
        let own = |x: i32, y: i32| matches!(g.mat(x, y), BRASS | IRON);
        let mount = (m.x - ROD / 2..m.x + ROD / 2).filter(|&x| g.kind(x, m.y - 1) == Kind::Solid).count();
        mount >= 3 && own(m.x, m.y + m.out + HEAD.1 / 2) && (m.y..m.y + m.out).step_by(3).all(|y| own(m.x, y) || own(m.x - 2, y) || own(m.x + 2, y))
    }

    /// The cells of it that are still there.
    fn piston_cells(&self, m: &Machine) -> Vec<(i32, i32)> {
        let left = m.x - HEAD.0 / 2;
        let all = (0..m.out + HEAD.1).flat_map(|i| (0..HEAD.0).map(move |dx| (dx, i)));
        all.filter(|&(dx, i)| (i >= m.out || on_rod(dx)) && matches!(self.world.grid.mat(left + dx, m.y + i), BRASS | IRON)).map(|(dx, i)| (left + dx, m.y + i)).collect()
    }

    /// Whether a piston's head could be where it is, `h` rows of it from `from`.
    fn free(&self, m: &Machine, from: i32, h: i32) -> bool {
        let g = &self.world.grid;
        let left = m.x - HEAD.0 / 2;
        (from..from + h).all(|dy| (0..HEAD.0).all(|dx| !matches!(g.kind(left + dx, m.y + dy), Kind::Solid | Kind::Body) || matches!(g.mat(left + dx, m.y + dy), BRASS | IRON)))
    }

    /// Draws the piston in the grid, `out` cells out, after having been where it is.
    fn paint_piston(&mut self, m: &mut Machine, out: i32) {
        let left = m.x - HEAD.0 / 2;
        let g = &mut self.world.grid;
        for i in m.out.min(out)..m.out.max(out) + HEAD.1 {
            for dx in 0..HEAD.0 {
                g.set(left + dx, m.y + i, if i < out + HEAD.1 { metal(dx, i - out) } else { 0 });
            }
        }
        m.out = out;
    }

    /// Moves a piston's head to `to`, a row at a time, with this much force.
    /// Returns whether it got there.
    fn move_piston(&mut self, m: &mut Machine, to: i32, v: f32) -> bool {
        let mut out = m.out;
        while out != to {
            let down = to > out;
            // The row that it is about to take.
            let row = m.y + if down { out + HEAD.1 } else { out - 1 };
            if !self.make_way(m, row, down, v) {
                break;
            }
            out += if down { 1 } else { -1 };
        }
        if out != m.out {
            self.paint_piston(m, out);
        }
        out == to
    }

    /// Clears a row of cells for a piston's head: breaks what is weak, throws
    /// aside what is loose, pushes bodies, and people out to the side. Returns
    /// whether it is clear.
    fn make_way(&mut self, m: &Machine, row: i32, down: bool, v: f32) -> bool {
        let left = m.x - HEAD.0 / 2;
        let hits = v > 1.5;
        // Nobody is ever built in.
        let over = |a: &Actor| {
            let (x, y) = a.cell();
            x < left + HEAD.0 && x + a.w > left && y <= row && y + a.h > row
        };
        let mut clear = true;
        for i in 0..self.mobs.len() {
            if self.mobs[i].ghost() || !over(&self.mobs[i].a) {
                continue;
            }
            let mut a = self.mobs[i].a;
            // The biggest hold it up.
            clear &= !self.mobs[i].kind.is_boss() && self.cede(&mut a, m, down);
            self.mobs[i].a = a;
            if hits && self.mobs[i].crushed == 0 {
                self.mobs[i].crushed = 24;
                let (side, dmg) = ((a.mid().0 - m.x as f32).signum(), SLAM.1 * self.p.crusher() * ruin(self.depth));
                self.wound_by(i, dmg, side * 130.0, -40.0, Blow::Rubble);
            }
        }
        if over(&self.p.a) {
            let mut a = self.p.a;
            clear &= self.cede(&mut a, m, down);
            self.p.a = a;
            self.p.hang = None;
            if hits {
                let side = (a.mid().0 - m.x as f32).signum();
                self.hurt(SLAM.0 * self.sting(), side * 170.0, -60.0);
            }
        }
        if !clear {
            return false;
        }
        for x in (left..left + HEAD.0).filter(|x| down || !on_rod(x - left)) {
            let c = self.world.grid.raw(x, row);
            match self.world.grid.kind(x, row) {
                Kind::Empty | Kind::Gas => {}
                // On its way up, what lies on it drops off the edge.
                Kind::Powder | Kind::Liquid => {
                    self.world.grid.set(x, row, 0);
                    let side = if x < m.x { -1 } else { 1 };
                    let from = m.x + side * (HEAD.0 / 2 + 1);
                    self.world.throw(from, row - 1, c, side as f32 * (20.0 + 14.0 * v), -20.0 * v);
                }
                Kind::Body => {
                    let s = c as u8 as usize;
                    // Nor is it held down forever by what is wedged in over it.
                    if hits || !down && m.t > LONG {
                        self.world.break_at(x, row, if down { 2 } else { 4 }, 0.0, 40.0);
                    }
                    if x % 4 == 0 {
                        let k = self.world.mass(s).max(1.0);
                        self.world.shove(s, x as f32, row as f32, 0.0, if down { 12.0 * v * k } else { -14.0 * k });
                    }
                    clear &= self.world.grid.kind(x, row) != Kind::Body;
                }
                // On its way up that is rubble which has settled on it.
                Kind::Solid => clear &= self.world.break_at(x, row, if down { 2 } else { 4 }, 0.0, 40.0),
            }
        }
        clear
    }

    /// Moves an actor out of a piston's way: up with it, or else out to the
    /// nearer side where there is room. Returns whether there was.
    fn cede(&self, a: &mut Actor, m: &Machine, down: bool) -> bool {
        let g = &self.world.grid;
        let (x, y) = a.cell();
        if !down && !a.hits(g, x, y - 1, a.w, 1) {
            a.y -= 1.0;
            return true;
        }
        let (l, r) = (m.x - HEAD.0 / 2 - a.w, m.x + HEAD.0 / 2);
        let sides = if x + a.w / 2 < m.x { [l, r] } else { [r, l] };
        for (to, up) in [0, -3, -6, 3, 6].into_iter().flat_map(|up| sides.map(|to| (to, up))) {
            // Clear all the way there, and not through a wall.
            if !a.hits(g, to, y + up, a.w, a.h) && (to < x || !a.hits(g, m.x + HEAD.0 / 2, y + up, a.w, a.h)) {
                (a.x, a.y) = (to as f32, (y + up) as f32);
                a.ground = false;
                return true;
            }
        }
        false
    }

    // ------------------------------------------------------------------ vents

    fn vent(&mut self, m: &mut Machine) -> bool {
        let grates = |g: &Grid| (m.x - VENT..m.x + VENT).filter(|&x| g.mat(x, m.y) == GRATE).count() as i32;
        if !m.built {
            m.built = true;
            for (x, y) in (m.x - VENT..m.x + VENT).flat_map(|x| [(x, m.y), (x, m.y + 1)]) {
                if self.world.grid.kind(x, y) == Kind::Solid && self.world.grid.mat(x, y) != BEDROCK {
                    self.world.grid.set_mat(x, y, GRATE);
                }
            }
        }
        if grates(&self.world.grid) < VENT {
            return false;
        }
        let (x, y) = (m.x as f32, m.y as f32);
        match m.beat {
            Beat::Rest if m.t > BLOW.0 => {
                m.turn_to(Beat::Warn);
                self.cues.push(Cue::Hiss(x, y));
            }
            Beat::Warn => {
                // Wisps, more and more of them.
                if (self.rng.next() >> 5) as i32 % BLOW.1 < m.t {
                    self.steam(m, 1, 40.0);
                }
                if m.t > BLOW.1 {
                    m.turn_to(Beat::Work);
                    self.cues.push(Cue::Hiss(x, y));
                    self.fx.push(Fx::Thud(x, y, 150.0));
                }
            }
            Beat::Work => {
                // Whatever covers the grate, or hangs over it, stops the steam.
                let g = &self.world.grid;
                let shut = |y: i32| (m.x - 2..=m.x + 2).filter(|&x| matches!(g.kind(x, y), Kind::Solid | Kind::Powder | Kind::Liquid) && !is_platform(g.mat(x, y))).count() >= 3;
                let top = (1..JET).find(|&d| shut(m.y - d)).unwrap_or(JET) - 1;
                m.out = top.min(m.out + 8);
                self.steam(m, 3, 190.0);
                self.lift(m);
                if m.t % 34 == 0 {
                    self.cues.push(Cue::Hiss(x, y));
                }
                if m.t > BLOW.2 {
                    m.turn_to(Beat::Rest);
                    m.out = 0;
                }
            }
            _ => {}
        }
        true
    }

    /// Lets steam out of a grate.
    fn steam(&mut self, m: &Machine, n: i32, v: f32) {
        for _ in 0..n {
            let r = self.rng.next() >> 4;
            let x = m.x - VENT + 1 + (r % (2 * VENT as u32 - 2)) as i32;
            if matches!(self.world.grid.kind(x, m.y - 1), Kind::Empty | Kind::Gas) && self.world.parts.len() < 300 {
                self.world.throw(x, m.y - 1, cell(STEAM, (r >> 8 & 15) as u8), (r >> 12 & 31) as f32 - 15.5, -v * (0.5 + (r >> 17 & 31) as f32 / 40.0));
            }
        }
    }

    /// Carries up whoever and whatever light is in a jet of steam, and scalds
    /// those who are close to where it comes out.
    fn lift(&mut self, m: &Machine) {
        // How fast it takes someone up whose feet are at `y`: slower and slower.
        let speed = |y: f32| {
            let up = m.y as f32 - y;
            (up < m.out as f32 && up > -3.0).then(|| 215.0 * (1.0 - up.max(0.0) / JET as f32).sqrt() + 12.0)
        };
        let inside = |a: &Actor| (a.mid().0 - m.x as f32).abs() < (VENT - 1) as f32 + a.w as f32 / 2.0;
        let hot = |a: &Actor| a.y + a.h as f32 > (m.y - SCALD) as f32;
        for i in 0..self.mobs.len() {
            let a = &self.mobs[i].a;
            let Some(v) = speed(a.y + a.h as f32).filter(|_| inside(a) && !self.mobs[i].ghost()) else { continue };
            let k = if self.mobs[i].heavy() { 0.4 } else { 1.0 };
            let a = &mut self.mobs[i].a;
            if a.vy > -v * k {
                a.vy = (a.vy - 34.0 * k).max(-v * k);
                a.ground = false;
            }
            if hot(&self.mobs[i].a) && self.mobs[i].crushed == 0 && !self.mobs[i].hidden() {
                self.mobs[i].crushed = 20;
                self.cues.push(Cue::As(Harm::Fire));
                self.wound_by(i, 9.0 * ruin(self.depth), 0.0, 0.0, Blow::Spark);
            }
        }
        let p = &mut self.p;
        if let Some(v) = speed(p.a.y + p.a.h as f32).filter(|_| inside(&p.a) && p.hang.is_none()) {
            if p.a.vy > -v {
                p.a.vy = (p.a.vy - 34.0).max(-v);
                p.a.ground = false;
            }
            if hot(&p.a) {
                self.hurt(5.0 * self.sting(), self.p.a.vx, -v);
            }
        }
        for s in 0..self.world.bodies.len() {
            let Some(b) = &self.world.bodies[s] else { continue };
            let (bx, by) = (b.pose.x, b.pose.y);
            let mass = self.world.mass(s);
            let Some(v) = speed(by).filter(|_| (bx - m.x as f32).abs() < 11.0 && mass < 3.2 && !b.tied) else { continue };
            if self.world.velocity(s).1 > -v * 0.8 {
                self.world.shove(s, bx, by, 0.0, -30.0 * mass.max(1.0));
            }
        }
        // And a few loose cells at a time.
        for _ in 0..4 {
            let r = self.rng.next() >> 4;
            let (x, y) = (m.x - VENT + (r % (2 * VENT as u32)) as i32, m.y - 1 - (r >> 5) as i32 % m.out.clamp(1, 40));
            let c = self.world.grid.raw(x, y);
            if self.world.grid.kind(x, y) == Kind::Powder && self.world.parts.len() < 300 {
                self.world.grid.set(x, y, 0);
                self.world.throw(x, y, c, (r >> 12 & 63) as f32 - 31.5, -210.0);
            }
        }
    }

    // ------------------------------------------------------------ dart traps

    fn darts(&mut self, m: &mut Machine, dir: i32) -> bool {
        let (x, y) = (m.x as f32 + 0.5 + dir as f32 * 3.0, m.y as f32 + 0.5);
        // It goes with the wall it is set in.
        if (1..=2).any(|d| self.world.grid.kind(m.x - dir * d, m.y) != Kind::Solid) {
            return false;
        }
        match m.beat {
            Beat::Rest if m.out > 0 && m.t > TRAP.2 && m.t % 3 == 0 => {
                let passes = |a: &Actor| {
                    let ax = (a.mid().0 - x) * dir as f32;
                    y > a.y - 1.0 && y < a.y + a.h as f32 && ax > 6.0 && ax < TRAP.0 as f32 && self.clear_line(x, y, a.mid().0, y)
                };
                let foe = |m: &Mob| m.awake && !m.ghost() && passes(&m.a);
                if passes(&self.p.a) || self.mobs.iter().any(foe) {
                    m.turn_to(Beat::Warn);
                    self.cues.push(Cue::Click(x, y));
                }
            }
            Beat::Warn if m.t > TRAP.1 => {
                m.turn_to(Beat::Rest);
                m.out -= 1;
                let v = 330.0;
                self.shots.push(Shot { kind: ShotKind::Dart, x, y, vx: dir as f32 * v, vy: -6.0, life: 220, id: WILD, foe: true, dmg: 9.0 * self.sting(), by: self.party.seat });
                self.cues.push(Cue::Shoot);
            }
            _ => {}
        }
        true
    }

    // --------------------------------------------------------------- dynamos

    /// A coil that lets go into the metal it stands on, again and again.
    fn dynamo(&mut self, m: &mut Machine) -> bool {
        let (w, h) = COIL;
        let own = |g: &Grid| (0..w * h).filter(|i| is_metal(g.mat(m.x - w / 2 + i % w, m.y - h + i / w))).count() as i32;
        if !m.built {
            m.built = true;
            for i in 0..w * h {
                let (dx, dy) = (i % w, i / w);
                if let Some(c) = winding(dx, dy) {
                    self.world.grid.set(m.x - w / 2 + dx, m.y - h + dy, c);
                }
            }
        }
        if m.t % 8 == 0 && own(&self.world.grid) < w * h / 4 {
            return false;
        }
        let (x, y) = (m.x as f32, (m.y - 2) as f32);
        match m.beat {
            Beat::Rest if m.t > DYNAMO.0 => {
                m.turn_to(Beat::Warn);
                m.rail = self.world.conduct(x, y).all();
                self.cues.push(Cue::Hum(x, y));
            }
            Beat::Warn if m.t > DYNAMO.1 => {
                m.turn_to(Beat::Work);
                m.rail = self.discharge(x, y, JOLT, 90).all();
            }
            // For as long as the flash lasts.
            Beat::Work if m.t > 12 => {
                m.turn_to(Beat::Rest);
                m.rail.clear();
            }
            _ => {}
        }
        true
    }
}

/// A cell of a dynamo: turns of copper round an iron core, on a brass foot.
pub(crate) fn winding(dx: i32, dy: i32) -> Option<u16> {
    let (w, h) = COIL;
    let from = (dx * 2 + 1 - w).abs();
    Some(match dy {
        0..=3 if from <= 5 + dy * 2 => cell(BRASS, 14 - 2 * dy as u8),
        0..=3 => return None,
        _ if dy >= h - 4 => cell(BRASS, 10 - 2 * (dy + 4 - h) as u8),
        _ if from > 9 => return None,
        _ if dy % 3 == 0 => cell(IRON, if from > 5 { 1 } else { 5 }),
        _ => cell(COPPER, (13 - from) as u8),
    })
}
