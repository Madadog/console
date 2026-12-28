//! The world: a box of cells, each of some stuff and some form.
//!
//! Nothing in here moves. What comes loose is taken out of it and becomes a body
//! (`bodies.rs`); what holds and what doesn't is worked out in `loads.rs`.

use crate::maths::*;
use crate::shapes::*;
use crate::stuff::*;

pub const NX: usize = 64;
pub const NZ: usize = 64;
pub const NY: usize = 112;
pub const LAYER: usize = NX * NZ;
pub const CELLS: usize = LAYER * NY;

/// Chunks are 16 cells to a side.
pub const CX: usize = NX / 16;
pub const CZ: usize = NZ / 16;
pub const CY: usize = NY / 16;
pub const CHUNKS: usize = CX * CZ * CY;

pub type Cell = [i32; 3];

/// Anything made of cells: the world, or a piece that fell out of it.
pub trait Grid {
    /// What is there, and its form.
    fn get(&self, c: Cell) -> (u8, u8);

    fn solid(&self, p: V3) -> bool {
        let c = cell(p);
        let (m, s) = self.get(c);
        m != AIR && (s == CUBE || forms()[s as usize].holds(p - low(c)))
    }

    /// Whether the side `k` of a cell is all covered by its neighbour there.
    fn shut(&self, c: Cell, k: usize) -> bool {
        let s = SIDES[k];
        let (m, f) = self.get([c[0] + s[0], c[1] + s[1], c[2] + s[2]]);
        m != AIR && forms()[f as usize].cover[k ^ 1] == 1
    }

    /// How deep a point is inside, and the shortest way out.
    fn touch(&self, p: V3) -> Option<(f32, V3)> {
        let c = cell(p);
        let (m, s) = self.get(c);
        if m == AIR {
            return None;
        }
        let q = p - low(c);
        let mut best: Option<(f32, V3)> = None;
        for f in &forms()[s as usize].faces {
            let deep = f.d - f.n.dot(q);
            if deep < 0.0 {
                return None;
            }
            if best.is_none_or(|b| deep < b.0) && !f.side.is_some_and(|k| self.shut(c, k)) {
                best = Some((deep, f.n));
            }
        }
        Some(best.unwrap_or_else(|| {
            // Buried: towards where there is the most room.
            let mut out = V3::ZERO;
            for d in 0..27 {
                let d = [d % 3 - 1, d / 3 % 3 - 1, d / 9 - 1];
                if self.get([c[0] + d[0] * 2, c[1] + d[1] * 2, c[2] + d[2] * 2]).0 == AIR {
                    out += v3(d[0] as f32, d[1] as f32, d[2] as f32);
                }
            }
            (0.8, if out.len2() > 0.1 { out.unit() } else { V3::UP })
        }))
    }

    /// The first thing in the way of a ray.
    fn cast(&self, p: V3, d: V3, far: f32) -> Option<Hit> {
        first_hit(self, p, d, far)
    }
}

/// How a ray goes from cell to cell: how far to the next one along each axis,
/// and how far from one to the next after that.
fn strides(p: V3, d: V3) -> ([f32; 3], [f32; 3]) {
    let (c, pa, da) = (cell(p), p.arr(), d.arr());
    let inv = da.map(|v| if v.abs() < 1e-9 { f32::MAX } else { 1.0 / v.abs() });
    let next = std::array::from_fn(|k| {
        if inv[k] == f32::MAX { f32::MAX } else { (if da[k] > 0.0 { c[k] as f32 + 1.0 - pa[k] } else { pa[k] - c[k] as f32 }) * inv[k] }
    });
    (next, inv)
}

fn first_hit<G: Grid + ?Sized>(g: &G, p: V3, d: V3, far: f32) -> Option<Hit> {
    let mut c = cell(p);
    let step = d.arr().map(|v| if v > 0.0 { 1 } else { -1 });
    let (mut next, inv) = strides(p, d);
    let mut t = 0.0;
    while t <= far {
        let (m, s) = g.get(c);
        if m != AIR {
            if let Some(h) = meet(c, m, s, p, d, far) {
                return Some(h);
            }
        }
        let k = if next[0] < next[1] && next[0] < next[2] { 0 } else if next[1] < next[2] { 1 } else { 2 };
        t = next[k];
        next[k] += inv[k];
        c[k] += step[k];
    }
    None
}

/// Where a ray goes into what is in a cell.
fn meet(c: Cell, m: u8, form: u8, p: V3, d: V3, far: f32) -> Option<Hit> {
    let f = &forms()[form as usize];
    f.ray(p - low(c), d).filter(|&(t, _)| t <= far).map(|(t, i)| Hit { c, t, n: f.faces[i].n, m })
}

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub c: Cell,
    pub t: f32,
    pub n: V3,
    pub m: u8,
}

pub fn cell(p: V3) -> Cell {
    [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32]
}
/// The lowest corner of a cell.
pub fn low(c: Cell) -> V3 {
    v3(c[0] as f32, c[1] as f32, c[2] as f32)
}
pub fn middle(c: Cell) -> V3 {
    low(c) + v3(0.5, 0.5, 0.5)
}
pub fn inside([x, y, z]: Cell) -> bool {
    x >= 0 && y >= 0 && z >= 0 && x < NX as i32 && y < NY as i32 && z < NZ as i32
}
pub fn index([x, y, z]: Cell) -> usize {
    y as usize * LAYER + z as usize * NX + x as usize
}
pub fn place(i: usize) -> Cell {
    [(i % NX) as i32, (i / LAYER) as i32, (i % LAYER / NX) as i32]
}

/// What has become of a chunk since it was last drawn.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Dirt {
    Clean,
    /// Something in it cracked, which can wait.
    Cracked,
    /// Something went or came.
    Changed,
}

pub struct World {
    pub mat: Vec<u8>,
    pub form: Vec<u8>,
    /// How cracked, 0 to 255.
    pub hurt: Vec<u8>,
    /// Cells that look different from when they were last drawn, and the
    /// chunks they are in.
    pub fresh: Vec<bool>,
    pub dirty: Vec<Dirt>,
    /// Something went or came: supports are to be looked at again.
    pub shaken: bool,
    /// Counts changes, for whoever keeps something worked out from the cells.
    pub changes: u32,
    pub rng: Rng,
}

impl Grid for World {
    fn get(&self, c: Cell) -> (u8, u8) {
        if inside(c) {
            let i = index(c);
            (self.mat[i], self.form[i])
        } else {
            (AIR, CUBE)
        }
    }

    /// The same as for any grid, but quicker: most of what the game does is
    /// looking from one place to another.
    fn cast(&self, p: V3, d: V3, far: f32) -> Option<Hit> {
        if !inside(cell(p)) {
            return first_hit(self, p, d, far);
        }
        self.walk(p, d, far, |i| meet(place(i), self.mat[i], self.form[i], p, d, far))
    }
}

impl World {
    pub fn new(seed: u64) -> World {
        World {
            mat: vec![AIR; CELLS],
            form: vec![CUBE; CELLS],
            hurt: vec![0; CELLS],
            fresh: vec![true; CELLS],
            dirty: vec![Dirt::Changed; CHUNKS],
            shaken: true,
            changes: 0,
            rng: Rng::new(seed),
        }
    }

    /// Goes along a ray that begins inside, until it is out or `stop` has
    /// something to say about a cell that isn't empty.
    #[inline(always)]
    fn walk<R>(&self, p: V3, d: V3, far: f32, stop: impl Fn(usize) -> Option<R>) -> Option<R> {
        const STEP: [usize; 3] = [1, LAYER, NX];
        const SIZE: [i32; 3] = [NX as i32, NY as i32, NZ as i32];
        let (c, da) = (cell(p), d.arr());
        let (mut next, inv) = strides(p, d);
        // Backwards is forwards all the way round.
        let step: [usize; 3] = std::array::from_fn(|k| if da[k] > 0.0 { STEP[k] } else { STEP[k].wrapping_neg() });
        let mut left: [i32; 3] = std::array::from_fn(|k| if da[k] > 0.0 { SIZE[k] - 1 - c[k] } else { c[k] });
        let mut i = index(c);
        let mut t = 0.0;
        while t <= far {
            if self.mat[i] != AIR {
                if let Some(r) = stop(i) {
                    return Some(r);
                }
            }
            let k = if next[0] < next[1] && next[0] < next[2] { 0 } else if next[1] < next[2] { 1 } else { 2 };
            if left[k] == 0 {
                return None;
            }
            left[k] -= 1;
            t = next[k];
            next[k] += inv[k];
            i = i.wrapping_add(step[k]);
        }
        None
    }

    /// Whether anything is in the way of a ray, wherever and whatever it is.
    pub fn blocked(&self, p: V3, d: V3, far: f32) -> bool {
        if !inside(cell(p)) {
            return self.cast(p, d, far).is_some();
        }
        self.walk(p, d, far, |i| {
            (self.form[i] == CUBE || meet(place(i), self.mat[i], self.form[i], p, d, far).is_some()).then_some(())
        }).is_some()
    }

    pub fn at(&self, c: Cell) -> u8 {
        if inside(c) { self.mat[index(c)] } else { AIR }
    }

    /// Changes a cell.
    pub fn set(&mut self, c: Cell, m: u8, form: u8) {
        if !inside(c) {
            return;
        }
        let i = index(c);
        self.mat[i] = m;
        self.form[i] = form;
        self.hurt[i] = 0;
        self.shaken = true;
        self.changes = self.changes.wrapping_add(1);
        self.look(c);
    }

    /// Marks this cell and all round it, as they darken each other's corners
    /// and hide each other's sides.
    fn look(&mut self, c: Cell) {
        let lo: Cell = c.map(|v| (v - 1).max(0));
        let hi = [(c[0] + 1).min(NX as i32 - 1), (c[1] + 1).min(NY as i32 - 1), (c[2] + 1).min(NZ as i32 - 1)];
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                let row = index([0, y, z]);
                self.fresh[row + lo[0] as usize..=row + hi[0] as usize].fill(true);
                self.dirty[chunk_of([lo[0], y, z])] = Dirt::Changed;
                self.dirty[chunk_of([hi[0], y, z])] = Dirt::Changed;
            }
        }
    }

    /// Cracks a cell by so much of what it can take. True if that was the end
    /// of it; the cell is still there.
    pub fn wear(&mut self, c: Cell, much: f32) -> bool {
        if !inside(c) {
            return false;
        }
        let i = index(c);
        if self.mat[i] <= HEART {
            return false;
        }
        let was = self.hurt[i];
        self.hurt[i] = (was as f32 + much * 255.0).clamp(0.0, 255.0) as u8;
        if was / 86 != self.hurt[i] / 86 {
            self.fresh[i] = true;
            let d = &mut self.dirty[chunk_of(c)];
            *d = (*d).max(Dirt::Cracked);
        }
        self.hurt[i] == 255
    }

    /// Whether nothing is between two points.
    pub fn sees(&self, a: V3, b: V3) -> bool {
        let d = b - a;
        let l = d.len();
        l < 0.01 || self.cast(a, d * (1.0 / l), l - 0.05).is_none()
    }
}

pub fn chunk_of(c: Cell) -> usize {
    (c[1] as usize / 16 * CZ + c[2] as usize / 16) * CX + c[0] as usize / 16
}
