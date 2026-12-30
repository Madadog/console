//! The mason: tears blocks out of the walls and floors and throws them, and
//! raises walls. A block is made of what it was torn out of, leaves a hole, and
//! falls to bits where it lands, so that there is never more rubble than there
//! was stone.

use crate::cells::*;
use crate::chains::{groups, BODIES, TERRAIN};
use crate::gen::Prop;
use crate::sim::*;
use crate::specials::*;
use crate::volley::lob;
use crate::world::*;
use rapier2d::prelude::{RigidBodyHandle, Vector};

/// How long a block's sides are, and the fewest cells that make one.
const SIDE: i32 = 10;
const LEAST: i32 = 36;
/// A dent in the floor: how wide, how deep, how much further down in all, and
/// how much floor has to be left under it.
const DENT: (i32, i32) = (18, 5);
const DEEPEST: i32 = 12;
const LEFT_UNDER: i32 = 9;
/// How far to either side it is taken from.
const STOOP: i32 = 30;
/// How fast a block is thrown, and for how many ticks it flies at most.
const THROW: f32 = 350.0;
const FLIGHT: i32 = 150;
/// Loose bodies no bigger than this are picked up as they are.
const LIFT: i32 = 17;
/// Who is this close gets the trowel: from where, how long it takes to swing
/// it, and how far it reaches.
const CLOSE: f32 = 14.0;
pub const JAB: (i32, i32, i32) = (4, 4, 10);
pub const TROWEL: (f32, f32) = (21.0, 1.0);

/// How wide and how high a raised wall is, how far off, the gap that is left over them, and how far to the sides of them: nobody is
/// ever shut in.
const WALL: (i32, i32) = (10, 34);
const FAR: f32 = 110.0;
const GAP: i32 = 24;
const BESIDE: i32 = 14;
/// Rows that come up each tick.
const RISE: i32 = 3;

/// What the mason has at work on this floor.
#[derive(Clone, Default)]
pub struct Yard {
    /// The block in hand.
    pub block: Option<Block>,
    pub flying: Vec<Hurled>,
    pub walls: Vec<Rampart>,
    /// The blow under way is one with the trowel.
    pub jab: bool,
    /// Strips of floor that were dented, and how high they were before.
    dents: Vec<(i32, i32)>,
}

/// A block torn out, and not yet thrown.
#[derive(Clone)]
pub struct Block {
    pub w: i32,
    pub h: i32,
    pub cells: Vec<u16>,
    prop: Option<Prop>,
    /// Where it came from, and where it is.
    from: (f32, f32),
    pub x: f32,
    pub y: f32,
    pub turn: f32,
    /// The mason's own small brick, for want of anything better.
    poor: bool,
}

/// A block on its way.
#[derive(Clone)]
pub struct Hurled {
    slot: usize,
    rb: RigidBodyHandle,
    /// The blow it lands, and for how many times the weapon's damage.
    id: u32,
    k: f32,
    t: i32,
    poor: bool,
}

/// A wall raised out of the ground.
#[derive(Clone)]
pub struct Rampart {
    pub x: i32,
    /// The ground it stands on, how high it gets, and how high it is.
    pub y: i32,
    pub high: i32,
    pub up: i32,
    stuff: Mat,
    /// The blow it lands on whoever stands there.
    id: u32,
    /// Ticks for which something has been in its way.
    held: i32,
}

/// How hard a block of a material hits, in blows of the weapon: the harder and
/// the heavier, the harder.
pub fn heft(m: Mat) -> f32 {
    let i = info(m);
    0.42 + 0.14 * i.hard.min(4) as f32 + 0.14 * i.density
}

/// What loose stuff becomes when it is pressed into a block.
fn pressed(m: Mat) -> Mat {
    match m {
        SAND => SANDSTONE,
        SNOW => ICE,
        SPLINT => WOOD,
        ASH => CLAY,
        LOAM => DIRT,
        NITRE => KEG,
        _ => ROCK,
    }
}

fn mat(c: u16) -> Mat {
    (c >> 8) as Mat
}

/// The share of a block that is made of one material.
fn share(cells: &[u16], of: Mat) -> f32 {
    cells.iter().filter(|c| mat(**c) == of).count() as f32 / cells.iter().filter(|c| **c != 0).count().max(1) as f32
}

/// Whether a cell belongs to a wall or a floor.
fn firm(g: &Grid, x: i32, y: i32) -> bool {
    let m = g.mat(x, y);
    info(m).kind == Kind::Solid && !is_platform(m)
}

/// Whether a blow of `power` tears it out. Bedrock and gratings stay.
fn loosens(m: Mat, power: u8) -> bool {
    info(m).kind == Kind::Solid && info(m).hard <= power && !is_platform(m) && m != BEDROCK
}

impl Block {
    /// Loose cells packed together, `SIDE` wide.
    fn packed(mut cells: Vec<u16>, from: (f32, f32)) -> Block {
        cells.truncate((SIDE * SIDE) as usize);
        let h = (cells.len() as i32 + SIDE - 1) / SIDE;
        cells.resize((SIDE * h) as usize, 0);
        Block { w: SIDE, h, cells, prop: None, from, x: from.0, y: from.1, turn: 0.0, poor: false }
    }

    /// Trims the edges of what is no thing of its own, so that it looks cut:
    /// light above, dark below.
    fn trimmed(mut self) -> Block {
        for (i, c) in self.cells.iter_mut().enumerate().filter(|(_, c)| **c != 0) {
            let (x, y) = (i as i32 % self.w, i as i32 / self.w);
            let up = (y == 0) as i32 * 4 + (x == 0) as i32 * 2 - (y == self.h - 1) as i32 * 4 - (x == self.w - 1) as i32 * 3;
            *c = *c & !15 | ((*c & 15) as i32 + up).clamp(0, 15) as u16;
        }
        self
    }

    /// How many times the weapon's damage it does.
    fn weight(&self) -> f32 {
        let solid = self.cells.iter().filter(|c| **c != 0);
        let n = solid.clone().count().max(1) as f32;
        let each = solid.map(|c| heft(mat(*c))).sum::<f32>() / n;
        each * (n / 90.0).sqrt().clamp(0.55, 1.25)
    }
}

impl Run {
    /// Cuts what is solid out of a box, if there is enough of it that `power`
    /// can break.
    pub(crate) fn tear_out(&mut self, x0: i32, y0: i32, w: i32, h: i32, power: u8) -> Option<(i32, i32, Vec<u16>)> {
        let g = &mut self.world.grid;
        if !g.holds(x0, y0, x0 + w, y0 + h, 4) {
            return None;
        }
        let at = |i: i32| (x0 + i % w, y0 + i / w);
        let cells: Vec<u16> = (0..w * h).map(|i| g.raw(at(i).0, at(i).1)).map(|c| if loosens(mat(c), power) { c } else { 0 }).collect();
        if (cells.iter().filter(|c| **c != 0).count() as i32) < LEAST {
            return None;
        }
        for (i, _) in cells.iter().enumerate().filter(|(_, c)| **c != 0) {
            let (x, y) = at(i as i32);
            g.set(x, y, 0);
            g.events.push(Event::Lost(x, y));
        }
        self.torn_dust((x0 + w / 2) as f32, (y0 + h / 2) as f32, &cells);
        Some((w, h, cells))
    }

    /// The crack and the dust of something torn out.
    fn torn_dust(&mut self, x: f32, y: f32, cells: &[u16]) {
        self.world.fx.push(Fx::Crack(x, y, 12));
        for i in 0..6 {
            let Some(&c) = cells.get(i * cells.len() / 6).filter(|c| **c != 0) else { continue };
            let to = info(mat(c)).debris;
            if info(to).kind == Kind::Powder {
                let r = self.world.grid.rand();
                self.world.throw(x as i32, y as i32, cell(to, c as u8 & 15), (r & 127) as f32 - 63.5, -30.0 - (r >> 7 & 63) as f32);
            }
        }
    }

    // ------------------------------------------------------------ taking blocks

    /// Attack: a block out of the wall and into someone's face, or, for who is
    /// too close for that, the trowel.
    pub(crate) fn heave_block(&mut self, inp: &Input) {
        let (windup, swing, recover) = self.p.timing();
        let p = &mut self.p;
        if p.swing.is_none() && inp.attack {
            let combo = if p.combo.1 > 0 { (p.combo.0 + 1) % 3 } else { 0 };
            p.combo.0 = combo;
            let side = if combo % 2 == 0 { p.a.face } else { -p.a.face };
            self.blows += 1;
            p.swing = Some(Swing { t: 0, angle: p.aim, side, combo, id: self.blows });
            self.tricks.yard.jab = self.too_close();
            if !self.tricks.yard.jab {
                let b = self.take_block();
                self.tricks.yard.block = Some(if b.prop.is_some() { b } else { b.trimmed() });
            }
        }
        let Some(mut sw) = self.p.swing else { return };
        sw.t += 1;
        let end = if self.tricks.yard.jab {
            let haste = self.p.haste();
            let quick = |t: i32| ((t as f32 / haste).round() as i32).max(1);
            let (from, to) = (quick(JAB.0), quick(JAB.0) + quick(JAB.1));
            self.p.swing = Some(sw);
            if sw.t == from {
                self.cues.push(Cue::Swing);
                self.trowel_things(&sw);
                self.echo(&sw);
                self.fork(&sw);
            }
            if (from..to).contains(&sw.t) {
                // It hurts little, but it makes room.
                let sw = Swing { combo: 0, ..sw };
                self.land_within(&sw, 0.75, TROWEL.0 * self.p.reach() / self.p.class.stats().reach, TROWEL.1);
            }
            to + quick(JAB.2)
        } else {
            if sw.t <= windup {
                sw.angle = self.p.aim;
            }
            self.p.swing = Some(sw);
            if sw.t == windup {
                self.cues.push(Cue::Swing);
                self.hurl_block(&sw);
                self.echo(&sw);
            }
            windup + swing + recover
        };
        if sw.t >= end {
            (self.p.swing, self.p.combo.1) = (None, 24);
        }
    }

    /// Whether someone light enough to be shoved away stands right in front.
    fn too_close(&self) -> bool {
        let (x, y) = self.p.a.mid();
        self.mobs.iter().any(|m| {
            let (dx, dy) = (m.a.mid().0 - x, m.a.mid().1 - y);
            let d = dx.hypot(dy);
            !m.heavy() && !m.hidden() && d < CLOSE + m.a.w as f32 / 2.0 && (d < 8.0 || angle_between(dy.atan2(dx), self.p.aim) < 1.2)
        })
    }

    /// The trowel pushes loose things away as well, and cracks the weak ones.
    fn trowel_things(&mut self, sw: &Swing) {
        let (x, y) = self.p.a.mid();
        let (c, s) = (sw.angle.cos(), sw.angle.sin());
        self.attract(x + c * 20.0, y + s * 20.0);
        let at = (4..20).map(|r| (x + c * r as f32, y + s * r as f32)).find(|a| {
            let (cx, cy) = (a.0.floor() as i32, a.1.floor() as i32);
            firm(&self.world.grid, cx, cy) || self.world.grid.kind(cx, cy) == Kind::Body
        });
        let (tx, ty) = at.unwrap_or((x + c * 20.0, y + s * 20.0));
        if let Some(b) = self.world.grid.body(tx.floor() as i32, ty.floor() as i32) {
            let v = self.p.class.stats().shove;
            self.world.shove(b as usize, tx, ty, c * v, s * v - v * 0.25);
            if let Some(b) = &mut self.world.bodies[b as usize] {
                b.thrown = 90;
            }
            self.world.carve(tx + c * 2.0, ty + s * 2.0, 3.0, 2, c * 40.0, -30.0);
        }
        self.mark(tx, ty, c, s);
    }

    /// Takes the best there is: from the wall aimed at, off the ground, out of
    /// the floor, or some rubble. Failing all that, a brick out of the pocket.
    fn take_block(&mut self) -> Block {
        self.block_ahead()
            .or_else(|| self.block_of_heap(60))
            .or_else(|| self.block_of_floor())
            .or_else(|| self.block_of_heap(28))
            .or_else(|| self.block_of_rubble())
            .unwrap_or_else(|| {
                let (x, y) = self.p.a.mid();
                Block { w: 6, h: 5, cells: (0..30).map(|i| cell(BRICK, 6 + i % 5)).collect(), prop: None, from: (x, y), x, y, turn: 0.0, poor: true }
            })
    }

    /// How hard a stone a mason gets out: they know where to put the trowel.
    fn grasp(&self) -> u8 {
        self.p.power() + 1
    }

    /// The first thing in reach the way the player aims.
    fn block_ahead(&mut self) -> Option<Block> {
        let (x, y) = self.p.a.mid();
        let (c, s) = (self.p.aim.cos(), self.p.aim.sin());
        let (feet, power) = ((self.p.a.y + self.p.a.h as f32) as i32, self.grasp());
        for d in 4..=self.p.reach() as i32 {
            let (fx, fy) = (x + c * d as f32, y + s * d as f32);
            let (cx, cy) = (fx.floor() as i32, fy.floor() as i32);
            if let Some(b) = self.world.grid.body(cx, cy) {
                if self.world.grid.lax[b as usize] {
                    continue;
                }
                return self.lift_body(b as usize).or_else(|| self.chip_body(b as usize, fx + c * 4.0, fy + s * 4.0));
            }
            if !firm(&self.world.grid, cx, cy) {
                continue;
            }
            if cy >= feet - 1 {
                // The floor has a way of its own.
                return None;
            }
            let half = SIDE / 2;
            let (bx, by) = ((fx + c * 4.5) as i32 - half, ((fy + s * 4.5) as i32 - half).min(feet - SIDE));
            let (w, h, cells) = self.tear_out(bx, by, SIDE, SIDE, power)?;
            let from = ((bx + half) as f32, (by + half) as f32);
            return Some(Block { w, h, cells, prop: None, from, x: from.0, y: from.1, turn: 0.0, poor: false });
        }
        None
    }

    /// Off the ground: sand, gravel and the like, pressed together, if there
    /// is at least `least` of it.
    fn block_of_heap(&mut self, least: usize) -> Option<Block> {
        let ((x, _), feet) = (self.p.a.mid(), (self.p.a.y + self.p.a.h as f32) as i32);
        let g = &mut self.world.grid;
        let mut found = Vec::new();
        // The topmost first, and the nearest of those.
        for y in feet - 14..feet + 4 {
            for i in 0..36 {
                let cx = x as i32 + if i % 2 == 0 { i / 2 } else { -i / 2 - 1 };
                let c = g.raw(cx, y);
                if info(mat(c)).kind == Kind::Powder && mat(c) != COIN && found.len() < (SIDE * SIDE) as usize {
                    found.push((cx, y, c));
                }
            }
        }
        if found.len() < least {
            return None;
        }
        for &(x, y, _) in &found {
            g.set(x, y, 0);
        }
        let n = found.len() as f32;
        let from = (found.iter().map(|f| f.0 as f32).sum::<f32>() / n, found.iter().map(|f| f.1 as f32).sum::<f32>() / n);
        Some(Block::packed(found.iter().map(|f| cell(pressed(mat(f.2)), f.2 as u8 & 15)).collect(), from))
    }

    /// A shallow dent out of the floor: where it is highest, so that it wears
    /// down evenly, and never so deep that anyone gets stuck or falls through.
    fn block_of_floor(&mut self) -> Option<Block> {
        const COL: i32 = 6;
        let ((x, _), feet) = (self.p.a.mid(), (self.p.a.y + self.p.a.h as f32) as i32);
        let (power, side) = (self.grasp(), self.p.aim.cos());
        let g = &self.world.grid;
        let mut best: Option<(f32, i32, [i32; DENT.0 as usize])> = None;
        for k in -(STOOP + DENT.0 / 2) / COL..=(STOOP - DENT.0 / 2) / COL + 1 {
            let x0 = (x as i32).div_euclid(COL) * COL + k * COL;
            let mut tops = [0; DENT.0 as usize];
            let sound = tops.iter_mut().enumerate().all(|(i, top)| {
                let cx = x0 + i as i32;
                let Some(y) = (feet - 7..feet + DEEPEST + 3).find(|&y| firm(g, cx, y)) else { return false };
                *top = y;
                y > feet - 7 && (y..y + DENT.1).all(|y| loosens(g.mat(cx, y), power)) && (y + DENT.1..y + DENT.1 + LEFT_UNDER).all(|y| firm(g, cx, y))
            });
            let (hi, lo) = (*tops.iter().min().unwrap(), *tops.iter().max().unwrap());
            let mid = x0 + DENT.0 / 2;
            let was = |c: i32| self.tricks.yard.dents.iter().find(|d| d.0 == c && (d.1 - hi).abs() < 40).map_or(hi, |d| d.1);
            let deep = (0..DENT.0 / COL).any(|c| lo + DENT.1 - was(x0.div_euclid(COL) + c) > DEEPEST);
            if !sound || lo - hi > 6 || deep {
                continue;
            }
            let off = mid as f32 - x;
            let level = tops.iter().sum::<i32>() as f32 / DENT.0 as f32;
            // In front rather than behind, and not from right underfoot.
            let score = level * 2.0 + off.abs() * 0.06 + if off * side < 0.0 { 1.5 } else { 0.0 } + if off.abs() < 12.0 { 3.0 } else { 0.0 };
            if best.is_none_or(|b| score < b.0) {
                best = Some((score, x0, tops));
            }
        }
        let (_, x0, tops) = best?;
        let hi = *tops.iter().min().unwrap();
        for c in x0.div_euclid(COL)..x0.div_euclid(COL) + DENT.0 / COL {
            if !self.tricks.yard.dents.iter().any(|d| d.0 == c && (d.1 - hi).abs() < 40) {
                self.tricks.yard.dents.push((c, hi));
            }
        }
        let mut cells = Vec::new();
        for r in 0..DENT.1 {
            for (i, top) in tops.iter().enumerate() {
                let (cx, cy) = (x0 + i as i32, top + r);
                cells.push(self.world.grid.raw(cx, cy));
                self.world.grid.set(cx, cy, 0);
                self.world.grid.events.push(Event::Lost(cx, cy));
            }
        }
        let from = ((x0 + DENT.0 / 2) as f32, hi as f32);
        self.torn_dust(from.0, from.1 - 2.0, &cells);
        // One half of the strip on top of the other, so that it still looks it.
        let (half, w) = (DENT.0 / 2, DENT.0);
        let at = |i: i32| cells[(i / half % DENT.1 * w + i / half / DENT.1 * half + i % half) as usize];
        let cells = (0..w * DENT.1).map(at).collect();
        Some(Block { w: half, h: 2 * DENT.1, cells, prop: None, from, x: from.0, y: from.1, turn: 0.0, poor: false })
    }

    /// Some loose thing within arm's reach.
    fn block_of_rubble(&mut self) -> Option<Block> {
        let (x, y) = self.p.a.mid();
        let off = |b: &Body| (b.pose.x - x).hypot(b.pose.y - y);
        let near = |s: &usize| self.world.bodies[*s].as_ref().map(|b| off(b)).filter(|d| *d < 30.0);
        let mut all: Vec<(f32, usize)> = (0..MAX_BODIES).filter_map(|s| near(&s).map(|d| (d, s))).collect();
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        all.into_iter().find_map(|(_, s)| self.lift_body(s))
    }

    /// Picks a loose thing up whole, if it is small and nobody else's.
    fn lift_body(&mut self, s: usize) -> Option<Block> {
        let b = self.world.bodies[s].as_ref()?;
        let kept = matches!(b.prop, Some(Prop::Chest | Prop::Coffin | Prop::Sarcophagus | Prop::Brazier));
        let egg = self.hunt.eggs.iter().any(|e| e.0 as usize == s);
        if b.w > LIFT || b.h > LIFT || b.count() < 20 || b.tied || b.plank || b.far || kept || egg || !b.limb.free() {
            return None;
        }
        // One of the player's bombs goes off when it lands, fuse or no fuse.
        self.tricks.fuses.retain(|f| f.0 != s);
        self.tricks.yard.flying.retain(|f| f.slot != s);
        let d = self.world.put_away(s)?;
        let from = (d.place.x, d.place.y);
        Some(Block { w: d.w, h: d.h, cells: d.cells, prop: d.prop, from, x: from.0, y: from.1, turn: 0.0, poor: false })
    }

    /// Breaks a piece off something too big to lift.
    fn chip_body(&mut self, s: usize, x: f32, y: f32) -> Option<Block> {
        let b = self.world.bodies[s].as_ref()?;
        let (power, half) = (self.grasp(), SIDE / 2);
        let near = |c: &(i32, i32, u16)| (c.0 - x as i32).abs() <= half && (c.1 - y as i32).abs() <= half && loosens(mat(c.2), power);
        let cells: Vec<_> = b.lying().into_iter().filter(near).collect();
        if (cells.len() as i32) < LEAST {
            return None;
        }
        for &(x, y, _) in &cells {
            self.world.break_at(x, y, power, 0.0, -30.0);
        }
        Some(Block::packed(cells.iter().map(|c| c.2).collect(), (x, y)))
    }

    // ---------------------------------------------------------- throwing blocks

    /// Lets the block in hand go, to come down where the player points.
    fn hurl_block(&mut self, sw: &Swing) {
        let Some(b) = self.tricks.yard.block.take() else { return };
        let v = THROW * fitted::hurl(self.p.fit(Mod::Long));
        let a = match self.p.target {
            Some((tx, ty)) => lob(tx - b.x, ty - b.y, v, GRAVITY * self.world.floor.gravity()),
            None => sw.angle - 0.2 * sw.angle.cos(),
        };
        self.attract(b.x + a.cos() * 16.0, b.y + a.sin() * 16.0);
        let k = b.weight();
        // Chips off a forked one, each a small block beside it.
        for i in 0..self.p.fit(Mod::Forked) {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 } * (1 + i / 2) as f32;
            let of = b.cells[b.cells.len() / 2];
            let of = if of == 0 { cell(ROCK, 7) } else { of };
            let off = side * (b.w.max(b.h) as f32 / 2.0 + 4.0);
            let (x, y) = (b.x - a.sin() * off, b.y + a.cos() * off);
            let chip = Block { w: 5, h: 5, cells: (0..25).map(|n| of & !15 | (4 + n % 7)).collect(), prop: None, from: b.from, x, y, turn: 0.0, poor: true };
            self.launch_block(chip, a + side * 0.14, v * 0.95, k * 0.4);
        }
        self.launch_block(b, a, v, k);
    }

    /// Makes a body of a block, and sends it off. It never touches the player.
    fn launch_block(&mut self, b: Block, a: f32, v: f32, k: f32) {
        let (px, py) = self.p.a.mid();
        let (c, s) = (a.cos(), a.sin());
        let g = &self.world.grid;
        let fits = |x: f32, y: f32| {
            let (x0, y0) = ((x - b.w as f32 / 2.0).round() as i32, (y - b.h as f32 / 2.0).round() as i32);
            !(y0..y0 + b.h).any(|y| (x0..x0 + b.w).any(|x| firm(g, x, y)))
        };
        // Back towards the player, as far as it takes to be clear of walls.
        let places = (0..5).flat_map(|i| [0.0, -3.0, 3.0].map(|up| (b.x + (px - b.x) * i as f32 / 4.0, b.y + (py - b.y) * i as f32 / 4.0 + up)));
        let (x, y) = places.clone().find(|p| fits(p.0, p.1)).unwrap_or((px, py - 2.0));
        self.blows += 1;
        let vel = Vector::new(c * v, s * v);
        let Some(slot) = self.world.add_body(b.w, b.h, b.cells.clone(), Place::at(x, y), vel, c * 4.0, b.prop) else {
            return self.scatter_block(&b.cells, b.w, b.h, Place::at(x, y), (c * v, s * v), b.poor);
        };
        let body = self.world.bodies[slot].as_mut().unwrap();
        body.thrown = FLIGHT as u16;
        let (rb, shape) = (body.rb, body.collider);
        self.world.phys.colliders[shape].set_collision_groups(groups(BODIES, BODIES | TERRAIN));
        self.tricks.yard.flying.push(Hurled { slot, rb, id: self.blows, k, t: 0, poor: b.poor });
    }

    /// The ghost of a blow with the trowel, or of a block.
    pub(crate) fn haunt_mason(&mut self, sw: &Swing, k: f32) {
        if self.tricks.yard.jab {
            self.blows += 1;
            self.land_within(&Swing { id: self.blows, ..*sw }, k * 0.75, TROWEL.0, TROWEL.1);
        } else {
            self.loose(ShotKind::Shade, sw.angle, 330.0, 30, k * 1.2);
        }
    }

    /// The block in hand, the blocks in the air, and the walls going up.
    pub(crate) fn masonry(&mut self) {
        self.carry_block();
        for f in std::mem::take(&mut self.tricks.yard.flying) {
            if let Some(f) = self.fly_block(f) {
                self.tricks.yard.flying.push(f);
            }
        }
        self.build_walls();
    }

    /// Brings the block to hand, where it stops shots.
    fn carry_block(&mut self) {
        let Some(mut b) = self.tricks.yard.block.take() else { return };
        let (x, y) = self.p.a.mid();
        let Some(sw) = self.p.swing else {
            // Broken off by a dodge: it falls apart.
            return self.scatter_block(&b.cells, b.w, b.h, Place::at(b.x, b.y), (0.0, 0.0), b.poor);
        };
        let k = (sw.t as f32 / self.p.timing().0 as f32).min(1.0);
        let ease = 1.0 - (1.0 - k) * (1.0 - k);
        let to = (x + sw.angle.cos() * 12.0, y - 5.0 + sw.angle.sin() * 10.0);
        // Up out of its hole, and over.
        let lift = (k * std::f32::consts::PI).sin() * 7.0;
        (b.x, b.y) = (b.from.0 + (to.0 - b.from.0) * ease, b.from.1 + (to.1 - b.from.1) * ease - lift);
        b.turn = (1.0 - ease) * 1.6 * self.p.a.face;
        self.swat_shots(b.x, b.y, SIDE as f32 * 0.7);
        self.tricks.yard.block = Some(b);
    }

    /// One tick of a block's flight: it goes until it meets someone, or
    /// something, and is in bits then. Returns it if it flies on.
    fn fly_block(&mut self, mut f: Hurled) -> Option<Hurled> {
        f.t += 1;
        let b = self.world.bodies[f.slot].as_mut().filter(|b| b.rb == f.rb)?;
        b.thrown = b.thrown.max(30);
        let (pose, before, far) = (b.pose, b.before, b.far);
        let (hw, hh) = b.reach(&pose);
        self.world.steady(f.slot);
        let (vx, vy) = self.world.velocity(f.slot);
        // What it met has stopped it by now: go by how fast it came.
        let v = before.length().max(vx.hypot(vy)).max(1.0);
        let (c, s) = if before.length() > 1.0 { (before.x / before.length(), before.y / before.length()) } else { (vx / v, vy / v) };
        // The blow is dealt here, and not by the weight of it once more.
        for m in &mut self.mobs {
            let ((mx, my), r) = (m.a.mid(), 12.0 + v * DT);
            if (mx - pose.x).abs() < r + m.a.w as f32 / 2.0 && (my - pose.y).abs() < r + m.a.h as f32 / 2.0 {
                m.crushed = m.crushed.max(2);
            }
        }
        let n = (vx.hypot(vy) * DT / 4.0).ceil().max(1.0);
        for i in 0..=n as i32 {
            let (x, y) = (pose.x + vx * DT * i as f32 / n, pose.y + vy * DT * i as f32 / n);
            let met = |m: &Mob| {
                let ((mx, my), r) = (m.a.mid(), 0.8);
                !m.was_hit(f.id) && m.hp > 0.0 && !m.hidden() && (mx - x).abs() < hw * r + m.a.w as f32 / 2.0 && (my - y).abs() < hh * r + m.a.h as f32 / 2.0
            };
            while let Some(i) = self.mobs.iter().position(met) {
                self.mobs[i].note_hit(f.id);
                self.block_hits(&f, i, (c, s), v);
                f.k *= 0.5;
                // A long throw goes on through.
                if self.p.fit(Mod::Long) == 0 || f.k < 0.3 {
                    self.end_block(&f, (c * v, s * v));
                    return None;
                }
            }
        }
        let jolt = (vx - before.x).hypot(vy - before.y - self.world.phys.gravity.y * DT);
        if f.t > 1 && jolt > 70.0 {
            self.block_lands(&f, (pose.x + c * hw, pose.y + s * hh), (c, s));
            self.end_block(&f, (vx, vy));
            return None;
        }
        if f.t > FLIGHT || far || f.t > 20 && v < 30.0 {
            self.end_block(&f, (vx, vy));
            return None;
        }
        Some(f)
    }

    /// A block meets a foe, who feels what it is made of.
    fn block_hits(&mut self, f: &Hurled, i: usize, (c, s): (f32, f32), v: f32) {
        let Some(cells) = self.world.bodies[f.slot].as_ref().map(|b| b.cells.clone()) else { return };
        let made = |m: Mat, least: f32| share(&cells, m) > least;
        let push = self.p.class.stats().shove * (1.0 + worth::BREAKER * self.p.has(Boon::Breaker) as f32 + 0.35 * self.p.fit(Mod::Heavy) as f32);
        // Rubble it is, after all.
        let k = f.k * (v / THROW).clamp(0.5, 1.2) * (1.0 + worth::BLOCKS * worth::CRUSHER * self.p.has(Boon::Crusher) as f32);
        let harm = if made(ICE, 0.4) { Harm::Frost } else if made(EMBER, 0.1) { Harm::Fire } else { Harm::Plain };
        let how = if f.k >= 1.0 { Blow::Rubble } else { Blow::Blade };
        self.smite_by(i, k, c * push, s * push * 0.4 - 60.0, true, harm, how);
        self.mobs[i].crushed = 18;
        for (m, least, e, t) in [(ICE, 0.4, Effect::Chill, 110), (EMBER, 0.1, Effect::Burn, 150), (GLASS, 0.4, Effect::Bleed, 150), (FUNGUS, 0.4, Effect::Poison, 150), (CRYSTAL, 0.4, Effect::Shock, 90)] {
            if made(m, least) {
                self.afflict(i, e, t);
            }
        }
        let (x, y) = self.world.bodies[f.slot].as_ref().map_or(self.mobs[i].a.mid(), |b| (b.pose.x, b.pose.y));
        self.mark(x + c * 4.0, y + s * 4.0, c, s);
    }

    /// A block meets a wall, or another thing: it breaks what is weaker, and
    /// its splinters find whoever is near.
    fn block_lands(&mut self, f: &Hurled, (x, y): (f32, f32), (c, s): (f32, f32)) {
        self.mark(x, y, c, s);
        let power = (self.p.power() - 1).max(1);
        self.world.shatter(x + c * 4.0, y + s * 4.0, 5.0 + 3.0 * f.k, power, c * 60.0, s * 60.0 - 40.0);
        self.world.fx.push(Fx::Thud(x, y, 140.0 + 90.0 * f.k));
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let d = (mx - x).hypot(my - y);
            if d < 13.0 + self.mobs[i].a.w as f32 / 2.0 && !self.mobs[i].was_hit(f.id) {
                self.mobs[i].note_hit(f.id);
                self.strike(i, f.k * 0.4, (mx - x).signum() * 60.0, -50.0, true);
            }
        }
    }

    /// What is left of a block: a keg goes off, and the rest falls to bits.
    fn end_block(&mut self, f: &Hurled, v: (f32, f32)) {
        let Some(d) = self.world.put_away(f.slot) else { return };
        let (x, y) = (d.place.x, d.place.y);
        self.world.fx.push(Fx::Crack(x, y, 10));
        if d.prop == Some(Prop::Keg) || share(&d.cells, KEG) > 0.3 {
            return self.world.explode(x, y, 26.0 * self.p.sapper());
        }
        if share(&d.cells, EMBER) > 0.1 {
            self.ignite(x, y, 7.0, 10);
        }
        self.scatter_block(&d.cells, d.w, d.h, d.place, v, f.poor);
    }

    /// Scatters cells as what they fall apart into. Of what is solid a third is
    /// left, and of a brick out of nowhere nothing.
    fn scatter_block(&mut self, cells: &[u16], w: i32, h: i32, at: Place, (vx, vy): (f32, f32), poor: bool) {
        for (i, &c) in cells.iter().enumerate().filter(|(_, c)| **c != 0) {
            let (m, i) = (mat(c), i as i32);
            let r = self.world.grid.rand();
            let solid = info(m).kind == Kind::Solid;
            let to = if solid { info(m).debris } else { m };
            if to == EMPTY || solid && (poor || !r.is_multiple_of(3)) {
                continue;
            }
            let (x, y) = at.out((i % w) as f32 + 0.5 - w as f32 / 2.0, (i / w) as f32 + 0.5 - h as f32 / 2.0);
            let (jx, jy) = ((r >> 3 & 127) as f32 - 63.5, (r >> 10 & 127) as f32);
            self.world.throw(x as i32, y as i32, cell(to, c as u8 & 15), vx * 0.25 + jx, vy * 0.25 - jy);
        }
    }

    // ------------------------------------------------------------ raising walls

    /// Raises a wall where the player aims.
    pub(crate) fn raise_wall(&mut self, inp: &Input) {
        let (px, py) = self.p.a.mid();
        let (tx, ty) = inp.aim.unwrap_or((px + self.p.a.face * 34.0, py));
        let x0 = (px + (tx - px).clamp(-FAR, FAR)) as i32 - WALL.0 / 2;
        let Some((y, high)) = self.wall_ground((x0, (py + (ty - py).clamp(-90.0, 90.0)) as i32)) else {
            // No ground there, or no room over it.
            self.p.special_wait = self.p.special_wait.min(20);
            return self.cues.push(Cue::Empty);
        };
        let g = &self.world.grid;
        // Made of what most of the ground there is.
        let mut found: Vec<(Mat, i32)> = Vec::new();
        for (cx, cy) in (0..WALL.0 * 4).map(|i| (x0 + i % WALL.0, y + i / WALL.0)) {
            let m = g.mat(cx, cy);
            if matches!(m, ROCK | BRICK | STONE | SANDSTONE | WOOD | ICE | CLAY | MOSS | DIRT | TURF | BASALT | FIRN) {
                match found.iter_mut().find(|f| f.0 == m) {
                    Some(f) => f.1 += 1,
                    None => found.push((m, 1)),
                }
            }
        }
        let stuff = found.into_iter().max_by_key(|f| f.1).filter(|f| f.1 > 10).map_or(STONE, |f| f.0);
        self.blows += 1;
        self.tricks.yard.walls.push(Rampart { x: x0, y, high, up: 0, stuff, id: self.blows, held: 0 });
        self.world.fx.push(Fx::Thud(x0 as f32 + 5.0, y as f32, 200.0));
        if self.tricks.yard.walls.len() > RAMPART[self.p.tier()].0 {
            let old = self.tricks.yard.walls.remove(0);
            self.raze_wall(&old);
            if self.p.tier() == 3 {
                self.burst(old.x as f32 + 5.0, (old.y - old.up / 2) as f32, 38.0, 1.5, Harm::Plain, None);
            }
        }
    }

    /// The ground under a point, `WALL` wide, and how high a wall on it may be
    /// for people to get over it still.
    fn wall_ground(&self, (x0, y): (i32, i32)) -> Option<(i32, i32)> {
        let g = &self.world.grid;
        let floor = |x: i32, y: i32| firm(g, x, y) || matches!(g.mat(x, y), BEAM | GRATE);
        let mid = x0 + WALL.0 / 2;
        let y = if firm(g, mid, y) { (y - 70..y).rev().find(|&y| !firm(g, mid, y))? + 1 } else { (y..y + 110).find(|&y| floor(mid, y))? };
        // The lowest of the ground close by.
        let under = |x: i32| (y - 6..y + 8).find(|&y| floor(x, y));
        let base = (x0..x0 + WALL.0).filter_map(under).max()?;
        let room = |x: i32| (1..=WALL.1 + GAP).take_while(|k| !firm(g, x, base - 7 - k)).count() as i32 + 6;
        // So too beside it, where a lintel would keep them from jumping it.
        let beside = (x0 - BESIDE..x0 + WALL.0 + BESIDE).filter(|x| (x0..x0 + WALL.0).contains(x) || !(7..15).any(|k| firm(g, *x, base - k)));
        let high = (beside.map(room).min()? - GAP).min(WALL.1);
        (high >= 8 && g.holds(x0, base - WALL.1, x0 + WALL.0, base, 8)).then_some((base, high))
    }

    /// Walls going up push whatever is there up before them.
    fn build_walls(&mut self) {
        let mut walls = std::mem::take(&mut self.tricks.yard.walls);
        for w in walls.iter_mut().filter(|w| w.up < w.high) {
            for _ in 0..RISE {
                if w.up < w.high && !self.lay_course(w) {
                    break;
                }
            }
            self.dress_wall(w);
            if self.ticks.is_multiple_of(2) {
                let r = self.world.grid.rand();
                let side = if r & 1 == 0 { -1 } else { WALL.0 };
                self.world.throw(w.x + side, w.y - 2, cell(info(w.stuff).debris, 9), side.signum() as f32 * 60.0, -40.0 - (r >> 2 & 63) as f32);
            }
        }
        self.tricks.yard.walls = walls;
    }

    /// One more row on top. Returns whether there was room for it.
    fn lay_course(&mut self, w: &mut Rampart) -> bool {
        let row = w.y - w.up - 1;
        let (_, dmg, lift) = RAMPART[self.p.tier()];
        let over = |a: &Actor| a.x < (w.x + WALL.0) as f32 && a.x + a.w as f32 > w.x as f32 && a.y < (row + 1) as f32 && a.y + a.h as f32 > row as f32;
        // Whoever stands there goes up with it, and then some.
        let raise = |a: &mut Actor, g: &Grid, v: f32| {
            let (x, y) = (a.x.floor() as i32, row - a.h);
            if a.hits(g, x, y, a.w, a.h) {
                return false;
            }
            (a.y, a.vy, a.ground) = (y as f32, a.vy.min(-v), false);
            true
        };
        if over(&self.p.a) && self.p.hang.is_some() {
            self.release();
        }
        if over(&self.p.a) && !raise(&mut self.p.a, &self.world.grid, 170.0) {
            w.high = w.up;
            return false;
        }
        for i in 0..self.mobs.len() {
            if !over(&self.mobs[i].a) || self.mobs[i].ghost() {
                continue;
            }
            let big = self.mobs[i].heavy();
            if !raise(&mut self.mobs[i].a, &self.world.grid, if big { 90.0 } else { lift }) {
                // Up against the ceiling: out to the side.
                let a = &mut self.mobs[i].a;
                a.vx = (a.mid().0 - w.x as f32 - 5.0).signum() * 160.0;
                w.held += 1;
                if w.held > 14 {
                    w.high = w.up;
                }
                return false;
            }
            if !self.mobs[i].was_hit(w.id) {
                self.mobs[i].note_hit(w.id);
                self.strike(i, dmg, 0.0, -60.0, true);
                self.mobs[i].stun = self.mobs[i].stun.max(20);
            }
        }
        let cells: Vec<(i32, u16)> = (w.x..w.x + WALL.0).map(|x| (x, self.world.grid.raw(x, row))).collect();
        // Things have to get out of the way first, if they will.
        let mut stop = false;
        for &(x, c) in cells.iter().filter(|c| mat(c.1) == BODY) {
            if w.held < 14 {
                stop = true;
                self.world.shove(c as u8 as usize, x as f32, row as f32, 0.0, -34.0);
                if let Some(b) = &mut self.world.bodies[c as u8 as usize] {
                    b.thrown = b.thrown.max(60);
                }
            }
        }
        if stop {
            w.held += 1;
            return false;
        }
        for (x, c) in cells {
            match info(mat(c)).kind {
                Kind::Solid | Kind::Body => continue,
                Kind::Powder | Kind::Liquid => self.world.throw(x, row - 2, c, (x - w.x - 5) as f32 * 9.0, -150.0),
                _ => {}
            }
            self.world.grid.set(x, row, cell(w.stuff, 0));
        }
        w.up += 1;
        true
    }

    /// Gives the wall its look, which comes up with it: courses of blocks.
    fn dress_wall(&mut self, w: &Rampart) {
        for k in 0..w.up {
            for i in 0..WALL.0 {
                let (x, y) = (w.x + i, w.y - w.up + k);
                if self.world.grid.mat(x, y) != w.stuff {
                    continue;
                }
                let (n, r) = (k / 6, crate::gen::hash(i, k, w.id) & 3);
                let joint = k % 6 == 5 || i == [6, 2][n as usize % 2];
                let edge = (k % 6 == 0) as u32 * 3 + (i == 0) as u32 * 2;
                self.world.grid.set(x, y, cell(w.stuff, if joint { 2 } else { (8 + r + edge) as u8 }));
            }
        }
    }

    /// An old wall comes down, as gravel mostly.
    fn raze_wall(&mut self, w: &Rampart) {
        let mut n = 0;
        for (x, y) in (0..WALL.0 * w.up).map(|i| (w.x + i % WALL.0, w.y - w.up + i / WALL.0)) {
            let c = self.world.grid.raw(x, y);
            if mat(c) != w.stuff {
                continue;
            }
            n += 1;
            self.world.grid.set(x, y, 0);
            self.world.grid.events.push(Event::Lost(x, y));
            let r = self.world.grid.rand();
            if r.is_multiple_of(4) {
                self.world.throw(x, y, cell(info(w.stuff).debris, c as u8 & 15), (r >> 3 & 63) as f32 - 31.5, -((r >> 9 & 31) as f32));
            }
        }
        if n > 0 {
            self.world.fx.push(Fx::Crack(w.x as f32 + 5.0, (w.y - w.up / 2) as f32, 40));
        }
    }

    /// The dead let go of what they held.
    pub(crate) fn drop_block(&mut self) {
        if let Some(b) = self.tricks.yard.block.take() {
            self.scatter_block(&b.cells, b.w, b.h, Place::at(b.x, b.y), (0.0, 0.0), b.poor);
        }
    }
}
