//! The village putting itself back together. What it was made as follows from
//! the seed, so whatever is different is damage: the villagers haul off the
//! rubble and lay what is missing, a few cells to a stroke, always on to
//! something that stands.
//!
//! This file finds the damage and mends it, and `folk.rs` walks people there.

use crate::cells::*;
use crate::folk::*;
use crate::gen::shade;
use crate::lands::Lot;
use crate::ragdoll::Limb;
use crate::sim::*;
use crate::world::World;
use std::collections::BTreeMap;

/// How far the village goes from the middle of its ground: to the sides, up
/// over the roofs, and down to the bottom of the well.
const WIDE: i32 = 188;
const HIGH: i32 = 104;
const DEEP: i32 = 40;
/// How far around a place someone works on it.
const REACH: i32 = 12;
/// Ticks to a stroke, the cells it lays, how many it clears, and how much it
/// takes off a piece of rubble.
pub(crate) const STROKE: i32 = 28;
const CELLS: usize = 9;
const SWEEP: usize = 24;
const LUMP: usize = 120;
/// Strokes that someone waits for a fire to burn out or people to move on.
const PATIENCE: i32 = 6;
/// Ticks before anyone tries again where that was in vain.
const LATER: u32 = 600;
/// Cells mended each tick while nobody is there to see it.
const UNSEEN: f32 = 0.5;
/// How far off nobody sees it.
const SIGHT: f32 = 200.0;

type Chunk = (i32, i32);

/// What someone is at.
#[derive(Clone, Copy, Debug)]
pub struct Chore {
    pub at: (i32, i32),
    /// Where they stand for it, or put up a ladder.
    pub stand: i32,
    pub foot: i32,
    /// Ticks they have been at it, once they are there.
    pub t: i32,
    idle: i32,
    /// How close they have come to it, and how long ago.
    near: f32,
    since: i32,
}

impl Chore {
    /// Notes how far off someone still is. `true` once they get no closer.
    pub(crate) fn astray(&mut self, off: f32) -> bool {
        if off < self.near - 3.0 {
            (self.near, self.since) = (off, 0);
        }
        self.since += 1;
        self.since > 100
    }

    /// How far up the ladder it is done from.
    pub(crate) fn up(&self) -> f32 {
        let up = self.foot - self.at.1 - 9;
        if up > 10 { up as f32 } else { 0.0 }
    }
}

/// What is to be done about a cell.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Fix {
    Lay(Mat),
    Clear,
}

/// How a stroke went.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Stroke {
    Did(usize),
    /// Someone is in the way, or it burns.
    Wait,
    Done,
}

/// What the village was made as, and where it is damaged.
#[derive(Clone, Default)]
pub struct Mend {
    plan: BTreeMap<Chunk, Box<[Mat; (CHUNK * CHUNK) as usize]>>,
    /// Where one can start, in each chunk that isn't as it was.
    faults: BTreeMap<Chunk, (i32, i32)>,
    /// Pieces of rubble that lie about.
    junk: Vec<(i32, i32)>,
    /// How far the look round has got, in chunks.
    at: i32,
    /// Cells that would have been mended by now, had anyone been there to see.
    owed: f32,
    /// Whether that is being made up for right now.
    hasty: bool,
    /// Places nobody could get on with, and until when to leave them alone.
    vain: Vec<((i32, i32), u32)>,
}

impl Mend {
    /// Whether there is anything to do.
    pub(crate) fn broken(&self) -> bool {
        !self.faults.is_empty() || !self.junk.is_empty()
    }

    /// The player is back after so many ticks.
    pub(crate) fn after(ticks: u32) -> Mend {
        Mend { owed: ticks as f32 * UNSEEN, ..Mend::default() }
    }

    /// Whether someone tried around there not long ago, in vain.
    fn spoilt(&self, x: i32, y: i32) -> bool {
        self.vain.iter().any(|(p, _)| (p.0 - x).abs() <= REACH && (p.1 - y).abs() <= REACH)
    }

    fn made(&self, x: i32, y: i32) -> Option<Mat> {
        let c = self.plan.get(&(x.div_euclid(CHUNK), y.div_euclid(CHUNK)))?;
        Some(c[(y.rem_euclid(CHUNK) * CHUNK + x.rem_euclid(CHUNK)) as usize])
    }

    fn fix(&self, g: &Grid, x: i32, y: i32) -> Option<Fix> {
        let made = self.made(x, y)?;
        // Any fire has long burnt out by the time one is back.
        if self.hasty && matches!(g.mat(x, y), FIRE | EMBER) {
            return Some(if info(made).kind == Kind::Solid { Fix::Lay(made) } else { Fix::Clear });
        }
        differs(made, g.raw(x, y))
    }

    /// Whether a cell can be seen to now: what is laid has to hold on to
    /// something, and water to stay where it is poured.
    fn ready(&self, g: &Grid, x: i32, y: i32, f: Fix) -> bool {
        let Fix::Lay(m) = f else { return true };
        let sound = |x: i32, y: i32| g.kind(x, y) == Kind::Solid && !is_flimsy(g.mat(x, y)) && self.made(x, y).is_none_or(|m| info(m).kind == Kind::Solid);
        if info(m).kind == Kind::Liquid {
            let side = |d: i32| (1..40).map(|i| x + d * i).find(|&x| self.made(x, y) != Some(m)).is_some_and(|x| sound(x, y));
            return (sound(x, y + 1) || g.mat(x, y + 1) == m) && side(-1) && side(1);
        }
        // A roof may lie a little above its walls.
        [(0, 1), (-1, 0), (1, 0), (0, -1), (-1, 1), (1, 1), (0, 2), (0, 3)].iter().any(|d| sound(x + d.0, y + d.1))
    }
}

/// What is wrong with a cell, if anything is. What grows, what the weather left
/// and money are nobody's business.
fn differs(made: Mat, c: u16) -> Option<Fix> {
    let now = (c >> 8) as Mat;
    if made == now || c & FLEETING != 0 && now != BODY || matches!(now, BODY | FIRE | EMBER | LAVA) {
        return None;
    }
    let grown = |m: Mat| is_flimsy(m) || matches!(m, TRUNK | RIB | VINE | WEB | MOSS | ICE | FIRN);
    let soil = |m: Mat| matches!(m, TURF | DIRT | ROCK);
    let kind = info(now).kind;
    match info(made).kind {
        _ if grown(made) && kind != Kind::Powder => None,
        Kind::Solid if made == BEDROCK => None,
        Kind::Solid if grown(made) => Some(Fix::Clear),
        Kind::Solid if kind == Kind::Solid && !is_flimsy(now) && (grown(now) || soil(made) && soil(now)) => None,
        Kind::Solid => Some(Fix::Lay(made)),
        // Rubble that is wedged in the well comes out, but not ice.
        Kind::Liquid if matches!(kind, Kind::Empty | Kind::Powder) || kind == Kind::Solid && !grown(now) => Some(Fix::Lay(made)),
        Kind::Empty => match kind {
            Kind::Powder if !matches!(now, COIN | SNOW) => Some(Fix::Clear),
            Kind::Solid if !grown(now) => Some(Fix::Clear),
            Kind::Liquid if now != WATER => Some(Fix::Clear),
            _ => None,
        },
        _ => None,
    }
}

impl World {
    /// Takes a lump out of a piece of rubble, or all that is left of it.
    fn haul(&mut self, s: usize, (x, y): (i32, i32)) {
        let Some(b) = self.bodies[s].as_mut() else { return };
        if b.count() <= LUMP * 3 / 2 {
            self.put_away(s);
            return;
        }
        let (at, w) = (b.pose, b.w);
        let off = |i: usize| {
            let (px, py) = at.out((i as i32 % w) as f32 + 0.5 - b.cx, (i as i32 / w) as f32 + 0.5 - b.cy);
            (px - x as f32).hypot(py - y as f32)
        };
        let mut cells: Vec<(f32, usize)> = (0..b.cells.len()).filter(|&i| b.cells[i] != 0).map(|i| (off(i), i)).collect();
        cells.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        for (_, i) in cells.into_iter().take(LUMP) {
            b.set(i, 0);
        }
        b.dirty = true;
        b.cool = b.cool.min(1);
    }
}

impl Run {
    /// Whether a body is rubble in the village that nobody has a use for.
    fn is_junk(&self, l: &Lot, s: usize) -> bool {
        let Some(b) = &self.world.bodies[s] else { return false };
        let (dx, dy) = (b.pose.x as i32 - l.x, b.pose.y as i32 - l.y);
        let v = self.world.velocity(s);
        dx.abs() < WIDE && (-HIGH..DEEP).contains(&dy)
            && b.prop.is_none() && b.limb == Limb::No && !b.tied && !b.plank && !b.far && b.thrown == 0
            // What floats never lies quite still.
            && (self.folk.mend.hasty || b.whole() && (b.lain >= 45 && v.0.hypot(v.1) < 6.0 || b.support > 0.2 && v.0.hypot(v.1) < 30.0)) && !self.hunt.eggs.iter().any(|e| e.0 as usize == s)
    }

    /// Looks over one more part of the village. `true` once that was the last.
    fn look_over(&mut self, l: &Lot) -> bool {
        let m = &mut self.folk.mend;
        let (cx0, cy0) = ((l.x - WIDE).div_euclid(CHUNK), (l.y - HIGH).div_euclid(CHUNK));
        let (w, h) = ((l.x + WIDE).div_euclid(CHUNK) - cx0 + 1, (l.y + DEEP).div_euclid(CHUNK) - cy0 + 1);
        let c = (cx0 + m.at % w, cy0 + m.at / w);
        m.at = (m.at + 1) % (w * h);
        let last = m.at == 0;
        m.faults.remove(&c);
        if self.world.is_held(c) {
            // One room's picture at a time, the first time round.
            if let Some(f) = self.world.floor_at(c.0 * CHUNK, c.1 * CHUNK).filter(|_| !m.plan.contains_key(&c)) {
                m.plan.insert(c, Box::new(f.paint(c.0, c.1)));
            }
            let (g, plan) = (&self.world.grid, m.plan.get(&c));
            // From the ground up.
            let rows = ((c.1 * CHUNK).max(l.y - HIGH)..((c.1 + 1) * CHUNK).min(l.y + DEEP)).rev();
            let cols = (c.0 * CHUNK).max(l.x - WIDE)..((c.0 + 1) * CHUNK).min(l.x + WIDE);
            let all = rows.flat_map(|y| cols.clone().map(move |x| (x, y)));
            let is_new = |x: i32, y: i32| plan.is_some_and(|p| p[((y - c.1 * CHUNK) * CHUNK + x - c.0 * CHUNK) as usize] != g.mat(x, y));
            let first = all.into_iter().find(|&(x, y)| is_new(x, y) && m.fix(g, x, y).is_some_and(|f| m.ready(g, x, y, f) && !m.spoilt(x, y)));
            if let Some(at) = first {
                m.faults.insert(c, at);
            }
        }
        if last {
            let junk = (0..self.world.bodies.len()).filter(|&s| self.is_junk(l, s));
            self.folk.mend.junk = junk.filter_map(|s| self.world.bodies[s].as_ref()).map(|b| (b.pose.x as i32, b.pose.y as i32)).collect();
        }
        last
    }

    /// Whether something solid can be laid at a place without walling anyone
    /// in: whoever is down a hole gets to climb out first.
    fn is_vacant(&self, l: &Lot, x: i32, y: i32, m: Mat) -> bool {
        let near = |a: &Actor, side: i32, up: i32| {
            let (ax, ay) = a.cell();
            x >= ax - side && x < ax + a.w + side && y >= ay - up && y < ay + a.h + 1
        };
        let p = &self.p.a;
        if p.y as i32 + p.h > l.y + 4 && y >= l.y - 2 && near(p, 20, 60) {
            return false;
        }
        is_platform(m) || !std::iter::once(p).chain(self.mobs.iter().map(|m| &m.a)).chain(self.folk.there.iter().filter(|v| !v.inside && v.up == 0.0).map(|v| &v.a)).any(|a| near(a, 1, 1))
    }

    /// Mends what is broken near a place, the closest cells first, as much as
    /// so many people would at once.
    fn stroke(&mut self, l: &Lot, at: (i32, i32), hands: usize) -> Stroke {
        let near = |b: &crate::world::Body| (b.pose.x as i32 - at.0).abs() <= REACH && (b.pose.y as i32 - at.1).abs() <= REACH;
        if let Some(s) = (0..self.world.bodies.len()).find(|&s| self.world.bodies[s].as_ref().is_some_and(|b| near(b)) && self.is_junk(l, s)) {
            self.world.haul(s, at);
            return Stroke::Did(CELLS);
        }
        let g = &self.world.grid;
        let around = || (-REACH..=REACH).flat_map(|dy| (-REACH..=REACH).map(move |dx| (at.0 + dx, at.1 + dy)));
        let mut todo: Vec<(bool, i32, i32, i32, Fix)> = Vec::new();
        for (x, y) in around().filter(|&(x, y)| (x - l.x).abs() <= WIDE && (l.y - HIGH..l.y + DEEP).contains(&y)) {
            if matches!(g.mat(x, y), FIRE | EMBER) && !self.folk.mend.hasty {
                return Stroke::Wait;
            }
            let m = &self.folk.mend;
            if let Some(f) = m.fix(g, x, y).filter(|f| m.ready(g, x, y, *f)) {
                todo.push((f != Fix::Clear, (x - at.0).pow(2) + (y - at.1).pow(2), x, y, f));
            }
        }
        if todo.is_empty() {
            return Stroke::Done;
        }
        todo.sort_unstable_by_key(|t| (t.0, t.1));
        todo.retain(|t| match t.4 {
            Fix::Lay(m) => self.is_vacant(l, t.2, t.3, m),
            Fix::Clear => true,
        });
        let n = hands * if todo.first().is_some_and(|t| t.4 == Fix::Clear) { SWEEP } else { CELLS };
        todo.truncate(n);
        for &(_, _, x, y, f) in &todo {
            match f {
                Fix::Lay(m) => self.world.grid.set(x, y, cell(m, shade(m, x, y))),
                Fix::Clear => {
                    if self.world.grid.kind(x, y) == Kind::Solid {
                        // What lay on it comes down.
                        self.world.loose.push_back((x, y));
                    }
                    self.world.grid.set(x, y, 0);
                }
            }
        }
        if todo.is_empty() { Stroke::Wait } else { Stroke::Did(todo.len()) }
    }

    /// Goes on looking for damage, and makes up for the time that nobody was
    /// there. `back`: the player has just come.
    pub(crate) fn mind_village(&mut self, l: &Lot, back: bool) {
        let now = self.ticks;
        // A clock that was set back must not put it off for good.
        self.folk.mend.vain.retain(|v| v.1 > now && v.1 <= now + LATER);
        self.look_over(l);
        if self.folk.mend.owed < 1.0 {
            return;
        }
        self.folk.mend.hasty = back;
        let x = self.view.unwrap_or(self.p.a.mid()).0;
        // Whoever comes by waystone finds it done; whoever walks there must not
        // see it happen.
        for _ in 0..if back { 200 } else { 1 } {
            while back && !self.look_over(l) {}
            let m = &self.folk.mend;
            let all: Vec<(i32, i32)> = m.faults.values().chain(&m.junk).copied().filter(|p| back || (p.0 as f32 - x).abs() > SIGHT).collect();
            let mut did = 0;
            for at in all {
                if let Stroke::Did(n) = self.stroke(l, at, 8) {
                    did += n;
                }
            }
            self.folk.mend.owed -= did as f32;
            if did == 0 || self.folk.mend.owed < 1.0 {
                break;
            }
        }
        self.folk.mend.hasty = false;
        if (x - l.x as f32).abs() < SIGHT / 2.0 {
            self.folk.mend.owed = 0.0;
        }
    }

    /// Something for someone to do, if there is anything: the closest that
    /// nobody else is at.
    pub(crate) fn chore_for(&self, l: &Lot, v: &Villager, taken: &[(i32, i32)]) -> Option<Chore> {
        let m = &self.folk.mend;
        let free = |p: &(i32, i32)| taken.iter().all(|t| (t.0 - p.0).abs() > 2 * REACH || (t.1 - p.1).abs() > 2 * REACH);
        // Pip is not to climb anything.
        let may = |p: &(i32, i32)| v.who != PIP || p.1 > l.y - 18;
        let far = |p: &(i32, i32)| (p.0 - v.a.mid().0 as i32).abs() + (p.1 - l.y).abs() / 2;
        let at = m.faults.values().chain(&m.junk).copied().filter(|p| free(p) && may(p) && !m.spoilt(p.0, p.1)).min_by_key(far)?;
        let g = &self.world.grid;
        let stand = |x: i32| {
            let t = self.turf(x as f32, l.y as f32, 4, 4)?;
            let blocked = |x: i32, y: i32| match g.kind(x, y) {
                Kind::Solid => !is_platform(g.mat(x, y)),
                Kind::Powder => y < t - 3,
                Kind::Body => true,
                _ => false,
            };
            (!(t - 14..t).any(|y| (x - 4..x + 4).any(|x| blocked(x, y)))).then_some((x, t))
        };
        let (stand, foot) = (9..160).flat_map(|d| [at.0 - d, at.0 + d]).find_map(stand)?;
        Some(Chore { at, stand, foot, t: 0, idle: 0, near: f32::MAX, since: 0 })
    }

    /// One tick of work at a chore. `None` once it is done, or can't be.
    pub(crate) fn work(&mut self, l: &Lot, mut c: Chore) -> Option<Chore> {
        c.t += 1;
        if c.t % STROKE != 0 {
            return Some(c);
        }
        match self.stroke(l, c.at, 1) {
            Stroke::Did(_) => c.idle = 0,
            Stroke::Wait => c.idle += 1,
            Stroke::Done => return None,
        }
        if c.idle == 0 && (c.stand as f32 - self.p.a.mid().0).abs() < SIGHT {
            self.cues.push(Cue::Cry(crate::beasts::Cry::Hammer, c.stand as f32));
        }
        if c.idle == PATIENCE {
            self.folk.mend.vain.push((c.at, self.ticks + LATER));
            return None;
        }
        Some(c)
    }

    #[cfg(test)]
    pub(crate) fn damage(&self, l: &Lot) -> usize {
        self.wrong(l).len()
    }

    /// Every cell that isn't as it was made: where it is from the middle of the
    /// village, what it was, and what it is.
    #[cfg(test)]
    pub(crate) fn wrong(&self, l: &Lot) -> Vec<(i32, i32, Mat, Mat)> {
        let f = &self.world.floor;
        let (mut all, mut plans) = (Vec::new(), BTreeMap::new());
        for y in l.y - HIGH..l.y + DEEP {
            for x in l.x - WIDE..l.x + WIDE {
                let c = (x.div_euclid(CHUNK), y.div_euclid(CHUNK));
                let plan = plans.entry(c).or_insert_with(|| f.paint(c.0, c.1));
                let made = plan[(y.rem_euclid(CHUNK) * CHUNK + x.rem_euclid(CHUNK)) as usize];
                if differs(made, self.world.grid.raw(x, y)).is_some() {
                    all.push((x - l.x, y - l.y, made, self.world.grid.mat(x, y)));
                }
            }
        }
        all
    }
}
