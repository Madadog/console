//! Finding the way on foot. The world is cut into columns 4 cells wide, and each
//! has a list of levels one can stand on. A search outward from a goal leaves
//! every level with how far it is, and whoever wants to get there goes downhill.

use crate::actor::STEP;
use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

const N: usize = NX / 4;
const M: usize = NZ / 4;
/// How high a jump gets, and how deep one lets oneself fall.
const JUMP: i32 = 15;
const DROP: i32 = 170;
const FAR: u16 = u16::MAX;
/// In how many parts the world is learnt.
pub const PARTS: usize = 24;

#[derive(Default, Clone)]
struct Column {
    seen: u32,
    /// Where feet can be, how far it is from there, and how much is open above.
    floors: Vec<(u16, u16, u16)>,
}

#[derive(Clone)]
pub struct Nav {
    cols: Vec<Column>,
    /// How often something changed in each pile of chunks.
    stamps: Vec<u32>,
    /// How many columns may still be looked over again in this search. Where a lot
    /// flows, those further off wait for the next one.
    looks: u32,
}

/// That many for a search in the middle of a game.
const LOOKS: u32 = 400;

impl Default for Nav {
    fn default() -> Nav {
        Nav { cols: vec![Column { seen: u32::MAX, floors: Vec::new() }; N * M], stamps: vec![0; CX * CZ], looks: 0 }
    }
}

fn at(p: V3) -> (i32, i32) {
    (((p.x - 1.0) / 4.0).floor() as i32, ((p.z - 1.0) / 4.0).floor() as i32)
}

/// Whether one gets from one level to the next past the ceilings of both.
fn passes(a: i32, room: i32, b: i32, other: i32) -> bool {
    a.max(b) + 13 <= (a + room).min(b + other)
}

impl Nav {
    /// Looks a column over again if something was built or broken in it.
    fn look(&mut self, w: &Cells, x: usize, z: usize) {
        let stamp = self.stamps[z / 4 * CX + x / 4];
        let c = &mut self.cols[z * N + x];
        if c.seen == stamp || self.looks == 0 && c.seen != u32::MAX {
            return;
        }
        self.looks = self.looks.saturating_sub(1);
        c.seen = stamp;
        c.floors.clear();
        // Room for somebody 6 cells wide.
        let mut room = 0;
        let mut y = NY as i32 - 2;
        while y >= 1 {
            let (from, to) = (x * 4, (x * 4 + 6).min(NX));
            let full = (z * 4..(z * 4 + 6).min(NZ)).any(|z| {
                let row = index([0, y, z as i32]);
                w.mat[row + from..row + to].iter().any(|&m| firm(m))
            });
            if full {
                if room >= 14 {
                    c.floors.push((y as u16 + 1, FAR, room as u16));
                }
                room = 0;
            } else {
                room += 1;
                if room == 1 && w.mat[index([x as i32 * 4 + 2, y, z as i32 * 4 + 2])] == LAVA {
                    room = 0;
                }
            }
            y -= 1;
        }
    }

    fn count(&mut self, w: &Cells) {
        self.stamps.fill(0);
        for pile in w.changes.chunks_exact(CX * CZ) {
            self.stamps.iter_mut().zip(pile).for_each(|(s, n)| *s = s.wrapping_add(*n));
        }
    }

    /// Looks over the `k`th part of the world, so that it isn't all to be
    /// done in the first search.
    pub fn learn(&mut self, w: &Cells, k: usize) {
        self.looks = u32::MAX;
        self.count(w);
        for z in k * M / PARTS..(k + 1) * M / PARTS {
            (0..N).for_each(|x| self.look(w, x, z));
        }
    }

    /// Looks for the ways to `goal`, from as far as `most` steps away.
    pub fn flood(&mut self, w: &Cells, goal: V3, most: u16) {
        self.flood_to(w, goal, most, None);
    }

    /// The same, but not much further than to where `who` is.
    pub fn flood_to(&mut self, w: &Cells, goal: V3, mut most: u16, who: Option<V3>) {
        self.looks = if who.is_some() || most <= 64 { LOOKS } else { u32::MAX };
        let who = who.map(|p| (at(p), p.y));
        self.count(w);
        for c in &mut self.cols {
            c.floors.iter_mut().for_each(|f| f.1 = FAR);
        }
        let (gx, gz) = at(goal);
        // Those to go on from, by how far they are: a step or a jump further than
        // now is at most three away.
        let mut todo: [Vec<(i32, i32, i32, i32)>; 4] = Default::default();
        // Where that is over a pit, its rim is near enough.
        for r in [1, 5] {
            if !todo[0].is_empty() {
                break;
            }
            for (dx, dz) in (-r..=r).flat_map(|z| (-r..=r).map(move |x| (x, z))) {
                let (x, z) = (gx + dx, gz + dz);
                if x < 0 || z < 0 || x >= N as i32 || z >= M as i32 {
                    continue;
                }
                self.look(w, x as usize, z as usize);
                for f in &mut self.cols[z as usize * N + x as usize].floors {
                    let d = goal.y - f.0 as f32;
                    if (-6.0..24.0).contains(&d) {
                        f.1 = 0;
                        todo[0].push((x, z, f.0 as i32, f.2 as i32));
                    }
                }
            }
        }
        let mut d = 0;
        while d < most && todo.iter().any(|t| !t.is_empty()) {
            let Some((x, z, y, room)) = todo[d as usize % 4].pop() else {
                d += 1;
                continue;
            };
            // Somebody was here by a shorter way.
            if self.cols[z as usize * N + x as usize].floors.iter().any(|f| f.0 as i32 == y && f.1 < d) {
                continue;
            }
            if who.is_some_and(|(c, h)| c == (x, z) && (h - y as f32).abs() < 6.0) {
                most = most.min(d + 16);
            }
            for (dx, dz) in [(1, 0), (0, 1), (-1, 0), (0, -1)] {
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= N as i32 || nz >= M as i32 {
                    continue;
                }
                let k = nz as usize * N + nx as usize;
                self.look(w, nx as usize, nz as usize);
                for f in &mut self.cols[k].floors {
                    // From there to here: up by no more than a jump.
                    let up = y - f.0 as i32;
                    if (-DROP..=JUMP).contains(&up) && f.1 > d + 1 && passes(f.0 as i32, f.2 as i32, y, room) {
                        f.1 = d + 1 + if up > STEP as i32 { 2 } else { 0 };
                        todo[f.1 as usize % 4].push((nx, nz, f.0 as i32, f.2 as i32));
                    }
                }
            }
        }
    }

    /// The same, but only for where feet are now.
    #[cfg(test)]
    pub fn far_here(&self, p: V3) -> Option<u16> {
        let (x, z) = at(p);
        self.floor(x, z, p.y).filter(|f| f.1 != FAR && (f.0 as f32) > p.y - 6.0).map(|f| f.1)
    }

    fn floor(&self, x: i32, z: i32, y: f32) -> Option<(u16, u16, u16)> {
        if x < 0 || z < 0 || x >= N as i32 || z >= M as i32 {
            return None;
        }
        // The one that feet at this height would come down on.
        self.cols[z as usize * N + x as usize].floors.iter().copied().filter(|f| f.0 as f32 <= y + STEP + 1.0).max_by_key(|f| f.0)
    }

    /// How many steps it is from here, if there is a way.
    pub fn far(&self, p: V3) -> Option<u16> {
        let (x, z) = at(p);
        self.floor(x, z, p.y).map(|f| f.1).filter(|&d| d != FAR)
    }

    /// Where to go next from here, and whether that takes a jump.
    pub fn next(&self, p: V3) -> Option<(V3, bool)> {
        let (x, z) = at(p);
        let floor = self.floor(x, z, p.y);
        let here = floor.map_or(FAR, |f| f.1);
        if let Some(f) = floor.filter(|f| f.1 != FAR && (f.0 as f32) < p.y - STEP - 1.0) {
            // On the edge of a way down: all the way over it first.
            let mid = v3(x as f32 * 4.0 + 3.0, f.0 as f32, z as f32 * 4.0 + 3.0);
            if (mid - p).flat().len() > 0.6 {
                return Some((mid, false));
            }
        }
        // On top of rubble the level below one's feet may not be the one the way
        // goes by. Then any way is better than none.
        self.better(p, here).or_else(|| self.better(p, FAR))
    }

    fn better(&self, p: V3, here: u16) -> Option<(V3, bool)> {
        let (x, z) = at(p);
        let mut best: Option<(u16, V3, bool)> = None;
        for dz in -1..=1i32 {
            for dx in -1..=1i32 {
                if dx == 0 && dz == 0 {
                    continue;
                }
                let (nx, nz) = (x + dx, z + dz);
                if nx < 0 || nz < 0 || nx >= N as i32 || nz >= M as i32 {
                    continue;
                }
                for f in &self.cols[nz as usize * N + nx as usize].floors {
                    let up = f.0 as f32 - p.y;
                    if f.0 as f32 + (f.2 as f32) < p.y + 12.0 {
                        continue;
                    }
                    if f.1 == FAR || up > JUMP as f32 || up < -DROP as f32 || f.1 >= here && here != FAR {
                        continue;
                    }
                    // Across corners only where both ways round are open.
                    if dx != 0 && dz != 0 {
                        let open = |x: i32, z: i32| self.floor(x, z, p.y).is_some_and(|g| (g.0 as f32 - p.y).abs() < 5.0 && g.1 != FAR);
                        if !open(nx, z) || !open(x, nz) || up.abs() > 5.0 {
                            continue;
                        }
                    }
                    if best.is_none_or(|b| f.1 < b.0) {
                        best = Some((f.1, v3(nx as f32 * 4.0 + 3.0, f.0 as f32, nz as f32 * 4.0 + 3.0), up > STEP));
                    }
                }
            }
        }
        best.map(|b| (b.1, b.2))
    }
}
