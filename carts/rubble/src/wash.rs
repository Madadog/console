//! What a body does to the loose stuff it moves through. Water flows round it
//! into the room that it leaves behind; only what doesn't fit there goes to the
//! top, and spreads out at once.

use crate::cells::*;
use crate::world::*;

/// How far to either side of a body the water rises, and how far up or down
/// from one column to the next its surface is looked for.
const WIDE: i32 = 48;
const STEEP: i32 = 60;
/// A body this fast splashes: one drop for so many cells pushed aside, and how
/// fast the drops go at most.
const SPLASH: f32 = 90.0;
const DROPS: usize = 4;
const LEAP: f32 = 110.0;

/// A cell that something moved onto, and what was in it.
pub(crate) type Ousted = (i32, i32, u16);

fn is_open(k: Kind) -> bool {
    matches!(k, Kind::Empty | Kind::Gas)
}

impl World {
    /// Moves a body's cells to where it is now.
    pub(crate) fn restamp(&mut self, slot: usize) {
        let old = self.bodies[slot].as_ref().map_or(Vec::new(), |b| b.stamped.clone());
        self.unstamp(slot);
        self.stamp_from(slot, &old);
    }

    /// Whether there is any liquid beside or over these cells.
    pub(crate) fn in_water(&self, cells: &[(i32, i32)]) -> bool {
        cells.iter().any(|&(x, y)| self.is_washed(x, y))
    }

    fn is_washed(&self, x: i32, y: i32) -> bool {
        [(-1, 0), (1, 0), (0, -1)].iter().any(|d| self.grid.kind(x + d.0, y + d.1) == Kind::Liquid)
    }

    /// Finds room for the loose cells that a body moved onto. `old` is where it
    /// was, and `left` and `right` are the columns beside it.
    pub(crate) fn make_way(&mut self, slot: usize, mut out: Vec<Ousted>, old: &[(i32, i32)], left: i32, right: i32) {
        let liquid = |c: u16| info((c >> 8) as Mat).kind == Kind::Liquid;
        // What is heavy goes to the bottom, and then from there up.
        out.sort_by_key(|o| (liquid(o.2), -o.1));
        let holes = self.wake_of(old);
        let n = holes.len().min(out.len());
        for (&(x, y), o) in holes.iter().zip(&out) {
            self.grid.set(x, y, o.2);
        }
        let rest = out.split_off(n);
        let Some(top) = rest.iter().filter(|o| liquid(o.2)).map(|o| o.1).min() else {
            return rest.iter().for_each(|o| self.displace(o.0, o.1, o.2, left, right));
        };
        let (vx, vy) = self.velocity(slot);
        let v = vx.hypot(vy);
        let mut level = self.surface(left, right, top);
        for (i, &(x, y, c)) in rest.iter().enumerate() {
            if !liquid(c) {
                self.displace(x, y, c, left, right);
                continue;
            }
            // The lowest place, and of those the closest.
            let Some(k) = (0..level.len()).min_by_key(|&k| -level[k].1) else {
                self.displace(x, y, c, left, right);
                continue;
            };
            let at = level[k];
            if is_open(self.grid.kind(at.0, at.1 - 1)) {
                level[k].1 -= 1;
            } else {
                level.remove(k);
            }
            if v > SPLASH && i % DROPS == 0 {
                let r = self.grid.rand();
                let side = if r & 1 == 0 { left } else { right };
                if is_open(self.grid.kind(side, at.1)) {
                    let up = (v * 0.4).min(LEAP) * (0.5 + (r >> 1 & 31) as f32 / 62.0);
                    self.throw(side, at.1, c, (side - (left + right) / 2).signum() as f32 * up * 0.5, -up);
                    continue;
                }
            }
            self.grid.set(at.0, at.1, c);
        }
    }

    /// The cells a body has left that lie under water, the lowest first: next to
    /// some, or under it.
    fn wake_of(&self, old: &[(i32, i32)]) -> Vec<(i32, i32)> {
        let mut free: Vec<(i32, i32)> = old.iter().copied().filter(|&(x, y)| self.grid.inside(x, y) && is_open(self.grid.kind(x, y))).collect();
        if free.is_empty() {
            return free;
        }
        let (x0, x1) = free.iter().fold((i32::MAX, i32::MIN), |(a, b), c| (a.min(c.0), b.max(c.0)));
        let (y0, y1) = free.iter().fold((i32::MAX, i32::MIN), |(a, b), c| (a.min(c.1), b.max(c.1)));
        let w = x1 - x0 + 1;
        // 1 for a cell that is free, 2 for one that water gets to.
        let mut map = vec![0u8; (w * (y1 - y0 + 1)) as usize];
        free.iter().for_each(|&(x, y)| map[((y - y0) * w + x - x0) as usize] = 1);
        let mut next: Vec<(i32, i32)> = free.iter().copied().filter(|&(x, y)| self.is_washed(x, y)).collect();
        while let Some((x, y)) = next.pop() {
            let at = &mut map[((y - y0) * w + x - x0) as usize];
            if *at != 1 {
                continue;
            }
            *at = 2;
            for (x, y) in [(x - 1, y), (x + 1, y), (x, y + 1)] {
                if x >= x0 && x <= x1 && y <= y1 && map[((y - y0) * w + x - x0) as usize] == 1 {
                    next.push((x, y));
                }
            }
        }
        free.retain(|&(x, y)| map[((y - y0) * w + x - x0) as usize] == 2);
        free.sort_by_key(|c| -c.1);
        free
    }

    /// The first open cell over the water in each column to both sides of a
    /// body, as far as nothing is in between, the closest first.
    fn surface(&self, left: i32, right: i32, from: i32) -> Vec<(i32, i32)> {
        let mut out = Vec::with_capacity(2 * WIDE as usize);
        let mut ys = [Some(from); 2];
        for i in 0..WIDE {
            for (k, x) in [(0, left - i), (1, right + i)] {
                let Some(y) = ys[k] else { continue };
                let kind = self.grid.kind(x, y);
                if kind == Kind::Solid || !self.grid.inside(x, y) {
                    ys[k] = None;
                    continue;
                }
                let free = |y: &i32| is_open(self.grid.kind(x, *y));
                let at = if is_open(kind) {
                    (y..y + STEEP).find(|y| !free(&(y + 1)))
                } else {
                    // Not up through a roof, or onto some other body.
                    let full = |y: i32| matches!(self.grid.kind(x, y), Kind::Liquid | Kind::Powder);
                    (y - STEEP..y).rev().find(|&y| !full(y)).filter(free)
                };
                if let Some(at) = at {
                    out.push((x, at));
                    // On along the water that is under it.
                    ys[k] = Some(if self.grid.kind(x, at + 1) == Kind::Liquid { at + 1 } else { at });
                }
            }
        }
        out
    }
}
