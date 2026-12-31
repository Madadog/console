//! The village putting itself back together. What it was made as is kept from
//! before anybody was there, so whatever is different is damage: the villagers
//! haul off the rubble and lay what is missing, a few cells to a stroke, always
//! on to something that stands. Whoever comes back later finds it whole: each
//! land is made anew.
//!
//! This file finds the damage and mends it, and `folk.rs` walks people there.

use crate::cells::*;
use crate::folk::*;
use crate::maths::*;
use crate::run::*;
use crate::stuff::*;
use std::collections::BTreeMap;

/// How far the village goes from the middle of its ground: to the sides, up
/// over the roofs, and down to the bottom of the well.
const WIDE: i32 = 110;
const HIGH: i32 = 82;
const DEEP: i32 = 28;
const SIZE: [usize; 3] = [2 * WIDE as usize, (HIGH + DEEP) as usize, 2 * WIDE as usize];
/// How far around a place someone works on it.
const REACH: i32 = 9;
/// Ticks to a stroke, and the cells it lays or clears, up to three times.
pub(crate) const STROKE: u32 = 28;
const LAYS: usize = 60;
const SWEEP: usize = 90;
/// Strokes that someone waits for a fire to burn out or people to move on.
const PATIENCE: u32 = 6;
/// Ticks before anyone tries again where that was in vain.
const LATER: u32 = 600;
/// How far away someone still gets on with a roof from the foot of the wall.
const STRETCH: f32 = 34.0;
/// Parts of the village looked over each tick, and how large they are.
const LOOKS: usize = 40;
const PART: usize = 11;
const PARTS: [usize; 3] = [SIZE[0] / PART, SIZE[1] / PART, SIZE[2] / PART];

/// What someone is at.
#[derive(Clone, Copy, Debug)]
pub struct Chore {
    pub at: Cell,
    /// Where they stand for it, or put up a ladder.
    pub stand: V3,
    /// Ticks they have been at it, once they are there.
    pub t: u32,
    idle: u32,
    /// How close they have come to it, and how long ago.
    near: f32,
    since: u32,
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
        let up = self.at[1] as f32 - self.stand.y - 9.0;
        if up > 10.0 { up } else { 0.0 }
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
    Did,
    /// Someone is in the way, or it burns.
    Wait,
    Done,
}

/// What the village was made as.
#[derive(Clone)]
pub struct Plan {
    lo: Cell,
    mat: Vec<Mat>,
}

impl Plan {
    /// Of the ground around `mid`, as it is now.
    pub fn of(w: &Cells, mid: Cell) -> Plan {
        let lo = [mid[0] - WIDE, mid[1] - DEEP, mid[2] - WIDE];
        let mut mat = Vec::with_capacity(SIZE[0] * SIZE[1] * SIZE[2]);
        for y in 0..SIZE[1] as i32 {
            for z in 0..SIZE[2] as i32 {
                let i = index([lo[0], lo[1] + y, lo[2] + z]);
                mat.extend_from_slice(&w.mat[i..i + SIZE[0]]);
            }
        }
        Plan { lo, mat }
    }

    fn made(&self, c: Cell) -> Option<Mat> {
        let d = [c[0] - self.lo[0], c[1] - self.lo[1], c[2] - self.lo[2]];
        (0..3).all(|k| d[k] >= 0 && (d[k] as usize) < SIZE[k]).then(|| self.mat[(d[1] as usize * SIZE[2] + d[2] as usize) * SIZE[0] + d[0] as usize])
    }

    fn fix(&self, w: &Cells, c: Cell) -> Option<Fix> {
        differs(self.made(c)?, w.get(c))
    }

    /// Whether a cell can be seen to now: what is laid has to hold on to
    /// something, and water to stay where it is poured.
    fn ready(&self, w: &Cells, c: Cell, f: Fix) -> bool {
        let Fix::Lay(m) = f else { return true };
        let sound = |d: Cell| {
            let c = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
            firm(w.get(c)) && !grows(w.get(c)) && self.made(c).is_none_or(firm)
        };
        if info(m).kind == Kind::Liquid {
            let side = |d: [i32; 2]| (1..14).map(|i| [c[0] + d[0] * i, c[1], c[2] + d[1] * i]).find(|&c| self.made(c) != Some(m)).is_some_and(|c| firm(w.get(c)));
            return (sound([0, -1, 0]) || w.get([c[0], c[1] - 1, c[2]]) == m) && [[1, 0], [-1, 0], [0, 1], [0, -1]].into_iter().all(side);
        }
        [[0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0]].into_iter().any(sound)
    }
}

/// What grows is nobody's business, nor are pots and crates: one that is broken
/// does not come back, and one that was moved may stay.
fn grows(m: Mat) -> bool {
    info(m).group > 0 || matches!(m, TRUNK | LEAF | PINE | VINE | FUNGUS | GLOWCAP | ICE | FIRN | GRASS | REED | PETAL)
}

/// What is wrong with a cell, if anything is. What grows and what the weather
/// left don't count.
fn differs(made: Mat, now: Mat) -> Option<Fix> {
    if made == now || matches!(now, FIRE | EMBER | LAVA | FLESH) {
        return None;
    }
    let soil = |m: Mat| matches!(m, TURF | DIRT | ROCK | MOSS | CLAY);
    let kind = info(now).kind;
    match info(made).kind {
        _ if made == BEDROCK || now == BEDROCK => None,
        _ if grows(made) => matches!(kind, Kind::Powder if now != SNOW).then_some(Fix::Clear),
        Kind::Solid if soil(made) && soil(now) || kind == Kind::Solid && grows(now) => None,
        Kind::Solid => Some(Fix::Lay(made)),
        Kind::Liquid if !matches!(kind, Kind::Liquid) && !matches!(now, ICE | STEAM) => Some(Fix::Lay(made)),
        Kind::Empty | Kind::Gas => match kind {
            Kind::Powder if now != SNOW => Some(Fix::Clear),
            Kind::Solid if !grows(now) => Some(Fix::Clear),
            Kind::Liquid if now != WATER => Some(Fix::Clear),
            _ => None,
        },
        _ => None,
    }
}

/// Where the village is damaged.
#[derive(Clone, Default)]
pub struct Mend {
    /// Where one can start, in each part that isn't as it was.
    faults: BTreeMap<usize, Cell>,
    /// How far the look round has got.
    at: usize,
    /// Places nobody could get on with, and until when to leave them alone.
    vain: Vec<(Cell, u32)>,
}

fn near(a: Cell, b: Cell, r: i32) -> bool {
    (0..3).all(|k| (a[k] - b[k]).abs() <= r)
}

impl Mend {
    /// Whether there is anything to do.
    pub(crate) fn broken(&self) -> bool {
        !self.faults.is_empty()
    }
}

impl Run {
    /// Looks over some more of the village.
    pub(crate) fn look_over(&mut self) {
        let Some(plan) = &self.layer.plan else { return };
        let (m, w, now) = (&mut self.folk.mend, &self.site.w, self.tick);
        m.vain.retain(|v| v.1 > now);
        for _ in 0..LOOKS {
            let k = m.at;
            m.at = (m.at + 1) % (PARTS[0] * PARTS[1] * PARTS[2]);
            let c = [k % PARTS[0], k / (PARTS[0] * PARTS[2]), k / PARTS[0] % PARTS[2]].map(|v| v * PART);
            m.faults.remove(&k);
            // From the ground up.
            let found = (0..PART).flat_map(|y| (0..PART).map(move |z| (y, z))).find_map(|(y, z)| {
                let (y, z) = (c[1] + y, c[2] + z);
                let made = &plan.mat[(y * SIZE[2] + z) * SIZE[0] + c[0]..][..PART];
                let at = [plan.lo[0] + c[0] as i32, plan.lo[1] + y as i32, plan.lo[2] + z as i32];
                if made == &w.mat[index(at)..][..PART] {
                    return None;
                }
                (0..PART as i32).map(|x| [at[0] + x, at[1], at[2]]).find(|&c| {
                    plan.fix(w, c).is_some_and(|f| plan.ready(w, c, f)) && !m.vain.iter().any(|v| near(v.0, c, REACH))
                })
            });
            if let Some(c) = found {
                m.faults.insert(k, c);
            }
        }
    }

    /// Whether something solid can be laid at a place without walling anyone
    /// in: whoever is down a hole gets to climb out first.
    fn is_vacant(&self, c: Cell) -> bool {
        let p = middle(c);
        let by = |a: &crate::actor::Actor, side: f32, up: f32| (p.x - a.p.x).abs() < a.r + side && (p.z - a.p.z).abs() < a.r + side && p.y > a.p.y - 1.5 && p.y < a.p.y + a.h + up;
        let level = self.layer.plan.as_ref().map_or(0.0, |p| (p.lo[1] + DEEP) as f32);
        if self.bodies_up().any(|a| a.p.y < level - 4.0 && by(a, 12.0, 60.0)) {
            return false;
        }
        !self.bodies_up().any(|a| by(a, 1.5, 1.5)) && !self.foes.iter().any(|f| by(&f.a, 1.5, 1.5)) && !self.folk.there.iter().any(|v| !v.inside && v.up == 0.0 && by(&v.a, 1.0, 1.0))
    }

    /// Mends what is broken near a place, the closest cells first.
    fn stroke(&mut self, at: Cell) -> Stroke {
        let Some(plan) = self.layer.plan.as_ref() else { return Stroke::Done };
        let w = &self.site.w;
        let mut todo: Vec<(bool, i32, Cell, Fix)> = Vec::new();
        for y in -REACH..=REACH {
            for z in -REACH..=REACH {
                for x in -REACH..=REACH {
                    let c = [at[0] + x, at[1] + y, at[2] + z];
                    if matches!(w.get(c), FIRE | EMBER) {
                        return Stroke::Wait;
                    }
                    if let Some(f) = plan.fix(w, c).filter(|f| plan.ready(w, c, *f)) {
                        todo.push((f != Fix::Clear, x * x + y * y + z * z, c, f));
                    }
                }
            }
        }
        if todo.is_empty() {
            return Stroke::Done;
        }
        todo.sort_unstable_by_key(|t| (t.0, t.1));
        todo.retain(|t| t.3 == Fix::Clear || self.is_vacant(t.2));
        todo.truncate(if todo.first().is_some_and(|t| t.3 == Fix::Clear) { SWEEP } else { LAYS });
        for &(_, _, c, f) in &todo {
            match f {
                Fix::Lay(m) => self.site.w.set(c, m),
                // What lay on it comes down.
                Fix::Clear => self.site.w.take(index(c), AIR),
            }
        }
        if todo.is_empty() { Stroke::Wait } else { Stroke::Did }
    }

    /// Something for someone to do, if there is anything: the closest that
    /// nobody else is at.
    pub(crate) fn chore_for(&mut self, v: &Villager, taken: &[Cell]) -> Option<Chore> {
        let level = (self.layer.plan.as_ref()?.lo[1] + DEEP) as f32;
        // Pip is not to climb anything.
        let may = |c: &Cell| (v.who != PIP || (c[1] as f32) < level + 18.0) && !taken.iter().any(|t| near(*t, *c, 2 * REACH));
        let far = |c: &Cell| (middle(*c) - v.a.p).len2() as i32;
        let at = self.folk.mend.faults.values().copied().filter(may).min_by_key(far)?;
        let w = &self.site.w;
        let mid = middle(at);
        let stand = (0..260).find_map(|k| {
            let (a, d) = (k as f32 * 2.4, 5.0 + (k as f32 / 260.0).sqrt() * STRETCH);
            let (x, z) = ((mid.x + a.cos() * d).floor() + 0.5, (mid.z + a.sin() * d).floor() + 0.5);
            let room = |y: f32| w.free(v3(x - 2.5, y, z - 2.5), v3(x + 2.5, y + 14.0, z + 2.5));
            let y = (-5..6).map(|y| level + y as f32).find(|&y| w.solid(v3(x, y - 0.5, z)) && room(y + 0.1))?;
            let up = mid.y - y - 9.0;
            // From inside a house one doesn't get at its roof.
            (up <= 10.0 || (1..=6).all(|k| room(y + up * k as f32 / 6.0))).then_some(v3(x, y + 0.1, z))
        });
        let Some(stand) = stand else {
            self.folk.mend.vain.push((at, self.tick + LATER));
            return None;
        };
        Some(Chore { at, stand, t: 0, idle: 0, near: f32::MAX, since: 0 })
    }

    /// One tick of work at a chore. `None` once it is done, or can't be.
    pub(crate) fn work(&mut self, mut c: Chore) -> Option<Chore> {
        c.t += 1;
        if c.t % STROKE != 0 {
            return Some(c);
        }
        match self.stroke(c.at) {
            Stroke::Did => {
                // On what was laid just now goes the next.
                let _ = self.stroke(c.at) == Stroke::Did && self.stroke(c.at) == Stroke::Did;
                c.idle = 0;
                self.cue(Cue::Hammer(middle(c.at)));
            }
            Stroke::Wait => c.idle += 1,
            Stroke::Done => return None,
        }
        if c.idle == PATIENCE {
            self.folk.mend.vain.push((c.at, self.tick + LATER));
            return None;
        }
        Some(c)
    }

    /// How many cells are not as they were made, and could be put right.
    #[cfg(test)]
    pub(crate) fn damage(&self) -> usize {
        let p = self.layer.plan.as_ref().unwrap();
        (0..p.mat.len()).filter(|&i| {
            let c = [p.lo[0] + (i % SIZE[0]) as i32, p.lo[1] + (i / (SIZE[0] * SIZE[2])) as i32, p.lo[2] + (i / SIZE[0] % SIZE[2]) as i32];
            p.fix(&self.site.w, c).is_some()
        }).count()
    }
}
