//! Rubble that has come to rest turns back into cells. A piece of wall that
//! fell and lay in one place for a while is written into the grid as it lies, and
//! its rigid body is given up.
//!
//! What touches a wall from then on is part of it, and comes loose the way any
//! wall does. What lies on sand touches nothing that holds it, so such pieces
//! are noted as perches, and looked at now and then: once the sand has gone
//! from under them they fall again.
//!
//! Only plain rubble settles, and only where it is out of the way: things with
//! a use, corpses, eggs and whatever burns or glows stay bodies, and so does
//! what lies on a platform, hangs over an edge, floats, wedges in between two
//! walls or leaves nobody room to get past above it.

use crate::cells::*;
use crate::ragdoll::Limb;
use crate::sim::Run;
use crate::world::*;

/// Ticks a piece has to lie in one place before it settles, asleep or not: one
/// that trembles in a heap would keep all of the heap awake.
const LONG: u16 = 120;
/// Ticks between two looks at the same body.
const TURN: usize = 15;
/// The highest a piece may lie, and the room above it that people need.
const HIGH: i32 = 26;
const ROOM: i32 = 22;
/// Rows that anyone walks up over.
const LOW: i32 = 5;
/// Perches there can be at once, and ticks from one look at them to the next.
const PERCHES: usize = 48;
const LOOK: u32 = 4;
/// Cells of the biggest piece, or heap of them, that can lie on sand alone.
const MAX_PERCH: usize = MAX_PIECE / 3;

/// What rubble may be made of. Metal grates are never to be cut loose again,
/// platforms let people through, and what glows would light up the grid.
fn plain(m: Mat) -> bool {
    info(m).kind == Kind::Solid && info(m).glow == 0 && (!is_platform(m) || m == LUMBER) && !matches!(m, FLESH | SLIME | KEG | BEDROCK | LINEN)
}

/// Whether what lies at a cell bears the weight of what is on it.
fn bears(g: &Grid, x: i32, y: i32) -> bool {
    match g.kind(x, y) {
        // What lies on a belt goes on with it.
        Kind::Solid => (!is_platform(g.mat(x, y)) || g.mat(x, y) == LUMBER) && belt(g.mat(x, y)) == 0,
        // More rubble, which may settle later on, but nothing that has a use.
        Kind::Body => !g.lax[g.raw(x, y) as u8 as usize],
        Kind::Powder => g.depth(x, y, 3) == 3 || g.kind(x, y + 1) == Kind::Solid || g.kind(x, y + 2) == Kind::Solid,
        _ => false,
    }
}

/// How far a body's cells got from one place to another.
fn moved(b: &Body, from: &Place, p: &Place) -> f32 {
    let r = b.w.max(b.h) as f32 / 2.0;
    (p.x - from.x).hypot(p.y - from.y) + ((p.sin - from.sin).abs() + (p.cos - from.cos).abs()) * r
}

impl World {
    /// Lets one piece of rubble settle, if any is ready to, and looks at one
    /// of those that did. `clear`: whether nobody is in a box of cells.
    pub(crate) fn settle_rubble(&mut self, spared: &dyn Fn(u8) -> bool, clear: &dyn Fn(i32, i32, i32, i32) -> bool) {
        let tick = self.grid.tick;
        self.look_at_perches();
        for s in (tick as usize % TURN..self.bodies.len()).step_by(TURN) {
            let Some(b) = &mut self.bodies[s] else { continue };
            let rb = &self.phys.bodies[b.rb];
            let p = Place::of(rb);
            if moved(b, &b.bed, &p) > 0.8 {
                (b.lain, b.bed) = (0, p);
                continue;
            }
            b.lain = b.lain.saturating_add(TURN as u16);
            if b.lain < LONG || rb.linvel().length() > 4.0 || spared(s as u8) {
                continue;
            }
            // Asked again now and then, in case what kept it has gone.
            b.lain = LONG - 60;
            if let Some(cells) = self.settled(s, clear) {
                return self.set_down(s, &cells);
            }
        }
    }

    /// The cells a body would become, if it can settle where it lies.
    fn settled(&mut self, s: usize, clear: &dyn Fn(i32, i32, i32, i32) -> bool) -> Option<Vec<(i32, i32, u16)>> {
        let b = self.bodies[s].as_ref()?;
        if b.prop.is_some() || b.limb != Limb::No || b.plank || b.aloft || b.tied || b.far || b.thrown > 0 || !b.whole() || !b.cells.iter().all(|&c| c == 0 || plain((c >> 8) as Mat)) {
            return None;
        }
        let cells = b.lying();
        // Part of it is stuck inside something else.
        if cells.len() * 10 < b.count() * 9 {
            return None;
        }
        let g = &self.grid;
        let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
        for &(x, y, _) in &cells {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        if y1 - y0 >= HIGH || !g.holds(x0, y0, x1, y1, ROOM + 2) || !clear(x0, y0, x1 + 1, y1 + 1) {
            return None;
        }
        // People pass through this, but wouldn't through a wall of the same.
        let wood = b.cells.iter().filter(|c| is_wooden((**c >> 8) as Mat)).count() * 2 > b.count();
        if g.yields(s as u8) && !wood && y1 - y0 >= LOW {
            return None;
        }
        let mine = |x: i32, y: i32| g.body(x, y) == Some(s as u8);
        // Where something bears it, and the walls it touches.
        let (mut from, mut to) = (i32::MAX, i32::MIN);
        let (mut left, mut right, mut ground, mut wall) = (false, false, false, false);
        for &(x, y, _) in &cells {
            for (nx, ny) in [(x, y + 1), (x, y - 1), (x - 1, y), (x + 1, y)] {
                if mine(nx, ny) {
                    continue;
                }
                if ny > y && bears(g, nx, ny) {
                    (from, to) = (from.min(x), to.max(x));
                    match g.body(nx, ny) {
                        Some(o) => {
                            let o = self.bodies[o as usize].as_ref()?;
                            if o.prop.is_some() || o.tied || o.lain < LONG / 2 {
                                return None;
                            }
                        }
                        None => {
                            ground = true;
                            wall |= g.kind(nx, ny) == Kind::Solid;
                        }
                    }
                }
                match g.kind(nx, ny) {
                    Kind::Liquid => return None,
                    Kind::Solid if ny < y => return None,
                    // A wall, and not just the next piece of the heap.
                    Kind::Solid if ny == y && g.kind(nx, y0 - 5) == Kind::Solid => {
                        if nx < x { left = true } else { right = true }
                    }
                    _ => {}
                }
            }
        }
        // On sand alone it would have to be a perch, and might only be let go
        // of again.
        if !wall && (cells.len() > MAX_PERCH || self.perches.len() >= PERCHES) {
            return None;
        }
        let mid = b.pose.x;
        if left && right || !ground || from as f32 > mid - 1.0 || (to as f32) < mid {
            return None;
        }
        // Nobody drops or climbs through it, and there is room above.
        let near = (x0 - 2..=x1 + 2).any(|x| (y0 - 3..=y1 + 3).any(|y| is_platform(g.mat(x, y)) && g.mat(x, y) != LUMBER && !is_plant(g.mat(x, y))));
        let low = (x0..=x1).any(|x| (y0 - ROOM..y0).any(|y| g.kind(x, y) == Kind::Solid));
        if near || low {
            return None;
        }
        Some(cells)
    }

    /// Writes a body into the grid, and gives it up.
    fn set_down(&mut self, s: usize, cells: &[(i32, i32, u16)]) {
        self.unstamp(s);
        let Some(b) = self.bodies[s].take() else { return };
        self.phys.remove_body(b.rb);
        for &(x, y, c) in cells {
            self.grid.set(x, y, if (c >> 8) as Mat == WOOD { cell(LUMBER, c as u8) } else { c });
        }
        // A turned piece can leave a cell or two cut off at its corners.
        for &(x, y, _) in cells {
            self.crumb(x, y);
        }
        self.grid.begin_search();
        let Some(&(x, y, _)) = cells.iter().min_by_key(|c| (c.0 as f32 - b.pose.x).abs() as i32 + (c.1 as f32 - b.pose.y).abs() as i32) else { return };
        if let Some(all) = self.grid.island(x, y, MAX_PIECE, MAX_SPAN) {
            // Nothing holds it: it lies on sand, maybe with others.
            self.perches.retain(|p| !all.contains(p));
            self.perches.push((x, y));
            if all.len() > MAX_PERCH || self.perches.len() > PERCHES {
                // Better too soon than never.
                self.let_go_of(&all);
            }
        }
    }

    /// Finds out whether one of the pieces on sand still lies on it.
    fn look_at_perches(&mut self) {
        let tick = self.grid.tick;
        if !tick.is_multiple_of(LOOK) || self.perches.is_empty() {
            return;
        }
        let i = (tick / LOOK) as usize % self.perches.len();
        let (x, y) = self.perches[i];
        // Out of the window nothing moves.
        if !self.grid.holds(x, y, x, y, MAX_SPAN / 2) {
            return;
        }
        self.grid.begin_search();
        let Some(all) = self.grid.island(x, y, MAX_PIECE, MAX_SPAN) else {
            // Broken up, or part of a wall by now.
            self.perches.swap_remove(i);
            return;
        };
        let mid = all.iter().map(|c| c.0 as f32 + 0.5).sum::<f32>() / all.len() as f32;
        let own: Vec<bool> = {
            // Which cells are its own, to tell them from what is under it.
            let (x0, y0) = (all.iter().map(|c| c.0).min().unwrap(), all.iter().map(|c| c.1).min().unwrap());
            let w = MAX_SPAN + 1;
            let mut v = vec![false; (w * w) as usize];
            all.iter().for_each(|c| v[((c.1 - y0) * w + c.0 - x0) as usize] = true);
            all.iter().map(|c| v[((c.1 + 1 - y0) * w + c.0 - x0) as usize]).collect()
        };
        let under = all.iter().zip(own).filter(|(c, own)| !own && bears(&self.grid, c.0, c.1 + 1)).map(|(c, _)| c.0);
        let (from, to) = under.fold((i32::MAX, i32::MIN), |(a, b), x| (a.min(x), b.max(x)));
        if from as f32 > mid || to as f32 + 1.0 < mid {
            self.perches.swap_remove(i);
            self.let_go_of(&all);
        }
    }

    /// Has `detach` find a piece that nothing holds.
    fn let_go_of(&mut self, all: &[(i32, i32)]) {
        if let Some(&(x, y)) = all.iter().min_by_key(|c| c.1) {
            self.perches.retain(|p| !all.contains(p));
            self.loose.push_back((x, y - 1));
        }
    }
}

impl Run {
    /// Lets rubble settle where it is in nobody's way.
    pub(crate) fn settle(&mut self) {
        let Run { world, p, mobs, hunt, .. } = self;
        let spared = |s: u8| hunt.eggs.iter().any(|e| e.0 == s);
        let clear = |x0: i32, y0: i32, x1: i32, y1: i32| {
            std::iter::once(&p.a).chain(mobs.iter().map(|m| &m.a)).all(|a| {
                let (x, y) = a.cell();
                x >= x1 || y >= y1 || x + a.w <= x0 || y + a.h <= y0
            })
        };
        world.settle_rubble(&spared, &clear);
    }
}
