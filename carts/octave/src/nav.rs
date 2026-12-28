//! Where one can stand, and which way is nearer to somewhere.
//!
//! Seen from above, the world is a grid of tiles 2 to a side. The ground of a tile
//! is the lowest place in it with room to stand.

use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

pub const NONE: i16 = -1;
const ROOM: usize = 7;
const LOW: usize = 5;
const HIGH: usize = 40;
/// How much higher the next tile may be.
pub const CLIMB: i16 = 3;

pub fn tile(p: V3) -> usize {
    let k = |v: f32, n: usize| ((v * 0.5) as i32).clamp(0, n as i32 - 1) as usize;
    k(p.z, NZ) * NX + k(p.x, NX)
}

pub fn tile_middle(t: usize) -> V3 {
    v3((t % NX) as f32 * 2.0 + 0.5, 0.0, (t / NX) as f32 * 2.0 + 0.5)
}

pub struct Ground {
    pub top: Vec<i16>,
    row: usize,
}

impl Ground {
    pub fn new(w: &World) -> Ground {
        let mut g = Ground { top: vec![NONE; LAYER], row: 0 };
        for _ in 0..NZ {
            g.look(w, 1);
        }
        g
    }

    /// Looks at the next few rows again.
    pub fn look(&mut self, w: &World, rows: usize) {
        for _ in 0..rows {
            let r = self.row * NX;
            self.row = (self.row + 1) % NZ;
            for t in r..r + NX {
                self.top[t] = Ground::stand(w, t);
            }
        }
    }

    fn stand(w: &World, t: usize) -> i16 {
        let mut free = 0;
        let mut top = NONE;
        for y in LOW..HIGH {
            let m = w.mat[y * LAYER + t];
            if firm(m) {
                free = 0;
                top = y as i16 + 1;
            } else if m == LAVA {
                // No place to go to.
                free = 0;
                top = NONE;
            } else {
                free += 1;
                if free >= ROOM && top != NONE {
                    return top;
                }
            }
        }
        NONE
    }
}

/// How many steps it is from every tile to a place.
pub struct Flow {
    pub dist: Vec<u16>,
    queue: Vec<u32>,
}

pub const FAR: u16 = u16::MAX;

impl Default for Flow {
    fn default() -> Flow {
        Flow { dist: vec![FAR; LAYER], queue: Vec::new() }
    }
}

const SIDES: [isize; 4] = [1, -1, NX as isize, -(NX as isize)];

impl Flow {
    pub fn fill(&mut self, g: &Ground, to: V3, most: u16) {
        self.dist.fill(FAR);
        self.queue.clear();
        let t = tile(to);
        self.dist[t] = 0;
        self.queue.push(t as u32);
        let mut at = 0;
        while at < self.queue.len() {
            let t = self.queue[at] as usize;
            at += 1;
            let d = self.dist[t];
            if d >= most {
                break;
            }
            for s in SIDES {
                let n = t as isize + s;
                if n < 0 || n as usize >= LAYER {
                    continue;
                }
                let n = n as usize;
                // One goes from `n` to `t`, so `t` must not be too high.
                if self.dist[n] == FAR && g.top[n] != NONE && (g.top[t] == NONE && d == 0 || g.top[t] - g.top[n] <= CLIMB) {
                    self.dist[n] = d + 1;
                    self.queue.push(n as u32);
                }
            }
        }
    }

    pub fn at(&self, p: V3) -> u16 {
        self.dist[tile(p)]
    }

    /// Which way to go from here: towards the best tile two steps around,
    /// away from walls.
    pub fn way(&self, g: &Ground, p: V3) -> V3 {
        let t = tile(p);
        let here = self.dist[t];
        let (tx, tz) = ((t % NX) as i32, (t / NX) as i32);
        let mut best = (here as f32, V3::ZERO);
        for dz in -2i32..=2 {
            for dx in -2i32..=2 {
                let (x, z) = (tx + dx, tz + dz);
                if x < 1 || z < 1 || x >= NX as i32 - 1 || z >= NZ as i32 - 1 || dx == 0 && dz == 0 {
                    continue;
                }
                let n = z as usize * NX + x as usize;
                if self.dist[n] == FAR {
                    continue;
                }
                // What lies between must be open as well.
                let half = (tz + dz / 2) as usize * NX + (tx + dx / 2) as usize;
                if self.dist[half] == FAR || here != FAR && self.dist[half] > here.saturating_add(1) {
                    continue;
                }
                let tight = SIDES.iter().filter(|s| g.top[(n as isize + **s) as usize] == NONE).count() as f32;
                let score = self.dist[n] as f32 + tight * 0.7;
                if score < best.0 || best.1 == V3::ZERO && here == FAR {
                    best = (score, (tile_middle(n) - p).flat());
                }
            }
        }
        best.1.unit()
    }
}
