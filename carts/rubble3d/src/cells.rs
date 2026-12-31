//! The falling sand, in three dimensions: a box of cells, each of one material,
//! by rules that only look at a cell's neighbours.
//!
//! Eight cells are about a metre, so whoever walks about is fourteen cells tall.
//! Only chunks in which something moved a moment ago are looked at, so a place
//! that has come to rest costs nothing. What broke off is found here as well
//! (`come_loose`), and becomes a body in `bodies.rs`.

use crate::maths::*;
use crate::stuff::*;

pub const NX: usize = 720;
pub const NY: usize = 320;
pub const NZ: usize = 480;
pub const CELLS: usize = NX * NY * NZ;
/// Steps to the next cell along each axis.
pub const DX: usize = 1;
pub const DZ: usize = NX;
pub const DY: usize = NX * NZ;

/// Chunks are 16 cells to a side.
pub const CX: usize = NX / 16;
pub const CY: usize = NY / 16;
pub const CZ: usize = NZ / 16;
pub const CHUNKS: usize = CX * CY * CZ;

/// Steps for which a chunk is looked at after something moved in it.
const AWAKE: u8 = 24;
/// The mark of a row in which there is only gas that stays: looked at in every
/// fourth step.
const HAZE: u8 = 128;
/// Cells in a row, and steps from one row to the next.
const ROW: usize = 16;
const RY: usize = DY / ROW;
const RZ: usize = DZ / ROW;
/// What hangs together with more cells than this is held by the world.
const HELD: usize = 26_000;
/// How far a liquid looks for a way down.
const RUNS: usize = 9;

pub type Cell = [i32; 3];

pub fn cell(p: V3) -> Cell {
    [p.x.floor() as i32, p.y.floor() as i32, p.z.floor() as i32]
}
pub fn low(c: Cell) -> V3 {
    v3(c[0] as f32, c[1] as f32, c[2] as f32)
}
pub fn middle(c: Cell) -> V3 {
    low(c) + v3(0.5, 0.5, 0.5)
}
pub fn inside([x, y, z]: Cell) -> bool {
    (x as u32) < NX as u32 && (y as u32) < NY as u32 && (z as u32) < NZ as u32
}
pub fn index([x, y, z]: Cell) -> usize {
    (y as usize * NZ + z as usize) * NX + x as usize
}
pub fn place(i: usize) -> Cell {
    [(i % NX) as i32, (i / DY) as i32, (i / NX % NZ) as i32]
}
/// Whether a cell is one of the outermost.
fn rim(i: usize) -> bool {
    let (x, z) = (i % NX, i / NX % NZ);
    x == 0 || x == NX - 1 || z == 0 || z == NZ - 1
}

pub fn chunk_of(i: usize) -> usize {
    let (x, z, y) = (i % NX / 16, i / NX % NZ / 16, i / DY / 16);
    (y * CZ + z) * CX + x
}
/// The lowest corner of a chunk.
pub fn chunk_at(k: usize) -> Cell {
    [(k % CX * 16) as i32, (k / (CX * CZ) * 16) as i32, (k / CX % CZ * 16) as i32]
}

/// To the cell at each side: `+x -x +y -y +z -z`.
pub const SIDES: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
const AROUND: [usize; 6] = [DX, DX.wrapping_neg(), DY, DY.wrapping_neg(), DZ, DZ.wrapping_neg()];
const LEVEL: [usize; 4] = [DX, DZ, DX.wrapping_neg(), DZ.wrapping_neg()];

#[derive(Clone, Copy, Debug)]
pub struct Hit {
    pub c: Cell,
    pub t: f32,
    pub n: V3,
    pub m: Mat,
}

/// Anything made of cells: the world, or a piece that fell out of it.
pub trait Grid {
    fn get(&self, c: Cell) -> Mat;

    fn solid(&self, p: V3) -> bool {
        firm(self.get(cell(p)))
    }

    /// The first firm thing in the way of a ray.
    fn cast(&self, p: V3, d: V3, far: f32) -> Option<Hit> {
        let mut c = cell(p);
        let (pa, da) = (p.arr(), d.arr());
        let step = da.map(|v| if v > 0.0 { 1 } else { -1 });
        let inv = da.map(|v| if v.abs() < 1e-9 { f32::MAX } else { 1.0 / v.abs() });
        let mut next: [f32; 3] = std::array::from_fn(|k| {
            if inv[k] == f32::MAX { f32::MAX } else { (if da[k] > 0.0 { c[k] as f32 + 1.0 - pa[k] } else { pa[k] - c[k] as f32 }) * inv[k] }
        });
        let mut t = 0.0;
        let mut n = -d;
        while t <= far {
            let m = self.get(c);
            if firm(m) {
                return Some(Hit { c, t, n, m });
            }
            let k = if next[0] < next[1] && next[0] < next[2] { 0 } else if next[1] < next[2] { 1 } else { 2 };
            t = next[k];
            next[k] += inv[k];
            c[k] += step[k];
            n = V3::ZERO;
            *[&mut n.x, &mut n.y, &mut n.z][k] = -step[k] as f32;
        }
        None
    }

    /// How deep a point is inside something, and the shortest way out.
    fn touch(&self, p: V3) -> Option<(f32, V3)> {
        let c = cell(p);
        if !firm(self.get(c)) {
            return None;
        }
        let q = (p - low(c)).arr();
        let mut best = (f32::MAX, V3::UP);
        for (k, s) in SIDES.iter().enumerate() {
            let axis = [0, 0, 1, 1, 2, 2][k];
            let first = if k % 2 == 0 { 1.0 - q[axis] } else { q[axis] };
            for d in 1..=4 {
                let deep = first + (d - 1) as f32;
                if deep >= best.0 {
                    break;
                }
                if !firm(self.get([c[0] + s[0] * d, c[1] + s[1] * d, c[2] + s[2] * d])) {
                    best = (deep, low(*s));
                }
            }
        }
        Some(if best.0 == f32::MAX { (2.0, V3::UP) } else { best })
    }
}

/// What came off when something broke: the stuff, where, and how fast it goes.
pub type Crumb = (Mat, V3, V3);

pub struct Cells {
    pub mat: Vec<Mat>,
    /// How long it still burns or drifts, in seven bits. The highest one says
    /// in which kind of step it last moved.
    pub aux: Vec<u8>,
    /// For how many more steps each chunk is looked at, and in there each row of
    /// 16 cells along x: in a lake most of them lie still.
    awake: Vec<u8>,
    rows: Vec<u8>,
    /// Chunks that look different from when they were last drawn.
    pub dirty: Vec<bool>,
    /// Counts what became of the solids in each chunk, for the way on foot.
    pub changes: Vec<u32>,
    odd: u8,
    beat: usize,
    pub rng: u32,
    /// Flames, smoke and steam, after each step.
    pub gas: Vec<u32>,
    /// What gold and ore has been dug out is worth, in fourteenths of a coin, and
    /// where the last of it was.
    pub riches: u32,
    pub vein: V3,
    /// Cells that may have lost their hold.
    loose: Vec<u32>,
    /// Kegs that caught fire or were hit.
    pub lit: Vec<u32>,
    own: Vec<u64>,
    held: Vec<u64>,
    /// How many cells moved in the last step.
    pub moved: u32,
    /// How it was before anything happened, where something did.
    pub scars: crate::keep::Scars,
}

/// See `Cells::cast_off`.
pub struct Cast {
    awake: Vec<u8>,
    changes: Vec<u32>,
    rng: u32,
    flames: Vec<(u32, u8)>,
}

impl Grid for Cells {
    fn get(&self, c: Cell) -> Mat {
        if inside(c) { self.mat[index(c)] } else if c[1] < 0 { AIR } else { BEDROCK }
    }
}

impl Cells {
    /// No world at all, to stand in for one.
    pub fn none() -> Cells {
        Cells {
            mat: Vec::new(), aux: Vec::new(), awake: Vec::new(), rows: Vec::new(), dirty: Vec::new(), changes: Vec::new(), odd: 0, beat: 0, rng: 1, gas: Vec::new(), riches: 0, vein: V3::ZERO,
            loose: Vec::new(), lit: Vec::new(), own: Vec::new(), held: Vec::new(), moved: 0, scars: Default::default(),
        }
    }

    pub fn new(seed: u32) -> Cells {
        Cells::over(seed, Cells::none())
    }

    /// A new world in the room that an old one took up, which is a lot. What was
    /// in it is still there, unless there was none: `Making` writes over it.
    pub fn over(seed: u32, old: Cells) -> Cells {
        let (mat, aux) = if old.mat.len() == CELLS { (old.mat, old.aux) } else { (vec![AIR; CELLS], vec![0; CELLS]) };
        Cells {
            mat,
            aux,
            awake: vec![0; CHUNKS],
            rows: vec![0; CELLS / ROW],
            dirty: vec![true; CHUNKS],
            changes: vec![0; CHUNKS],
            odd: 0,
            beat: 0,
            rng: seed | 1,
            gas: Vec::new(),
            riches: 0,
            vein: V3::ZERO,
            loose: Vec::new(),
            lit: Vec::new(),
            own: vec![0; CELLS / 64],
            held: vec![0; CELLS / 64],
            moved: 0,
            scars: Default::default(),
        }
    }

    fn roll(&mut self) -> u32 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        self.rng
    }

    /// Something is different here: wakes what is around it, and has it drawn.
    fn stir(&mut self, i: usize, seen: bool) {
        let k = chunk_of(i);
        let (x, z, y) = (i % 16, i / NX % 16, i / DY % 16);
        let mut near = |k: usize| {
            self.awake[k] = AWAKE;
            self.dirty[k] |= seen;
        };
        near(k);
        if !seen {
            // Air for smoke, or one gas for another: that's nobody else's way.
            self.rows[i / ROW] = AWAKE;
            return;
        }
        if x == 0 && k % CX > 0 { near(k - 1) }
        if x == 15 && k % CX < CX - 1 { near(k + 1) }
        if z == 0 && k / CX % CZ > 0 { near(k - CX) }
        if z == 15 && k / CX % CZ < CZ - 1 { near(k + CX) }
        if y == 0 && k >= CX * CZ { near(k - CX * CZ) }
        if y >= 14 && k + CX * CZ < CHUNKS { near(k + CX * CZ) }
        // Whoever stands on it, next to it or slid past it may go on from here.
        let r = i / ROW;
        let mut wake = |r: usize| if let Some(t) = self.rows.get_mut(r) { *t = AWAKE };
        for r in [r.wrapping_sub(RY), r, r + RY, r + 2 * RY] {
            wake(r);
            if x == 0 { wake(r.wrapping_sub(1)) }
            if x == 15 { wake(r + 1) }
        }
        for r in [r, r + RY, r + 2 * RY] {
            wake(r.wrapping_sub(RZ));
            wake(r + RZ);
        }
    }

    /// The row of `i` goes on being looked at.
    fn keep(&mut self, i: usize) {
        self.awake[chunk_of(i)] = AWAKE;
        self.rows[i / ROW] = AWAKE;
    }

    /// After cells were written without a word: wakes those that may move.
    pub fn begin(&mut self) {
        self.rouse(0..NY);
    }

    /// Whether there is air next to a cell.
    pub fn shows(&self, i: usize) -> bool {
        AROUND.iter().any(|&d| self.mat.get(i.wrapping_add(d)).is_some_and(|&m| is(m, F_OPEN)))
    }

    /// The same for so many levels of it.
    pub fn rouse(&mut self, ys: std::ops::Range<usize>) {
        self.dirty.fill(true);
        for y in ys {
            for z in 0..NZ {
                let row = (y * NZ + z) * NX;
                for (x, some) in self.mat[row..row + NX].chunks_exact(16).enumerate() {
                    // What lies shut in, or is a pool at rest, may sleep on.
                    let moves = |(k, &m): (usize, &Mat)| {
                        let i = row + x * 16 + k;
                        let open = |n: usize| n < CELLS && is(self.mat[n], F_OPEN);
                        is(m, F_ACTIVE) && (is(m, F_GAS) || m == EMBER || open(i.wrapping_sub(DY)) || LEVEL.iter().map(|&d| i.wrapping_add(d)).any(|n| open(n) && (!is(m, F_POWDER) || open(n.wrapping_sub(DY)))))
                    };
                    if some.iter().enumerate().any(moves) {
                        self.awake[(y / 16 * CZ + z / 16) * CX + x] = AWAKE;
                        self.rows[row / ROW + x] = AWAKE;
                    }
                }
            }
        }
    }

    /// Changes a cell, whatever was there.
    pub fn put(&mut self, i: usize, m: Mat, life: u8) {
        let was = self.mat[i];
        self.scars.note(&self.mat, chunk_of(i));
        self.mat[i] = m;
        self.aux[i] = life & 127 | self.odd;
        if firm(was) != firm(m) {
            let k = chunk_of(i);
            self.changes[k] = self.changes[k].wrapping_add(1);
            // Grass doesn't outlive the ground it grew on.
            let mut up = i + DY;
            while !firm(m) && up < CELLS && weed(self.mat[up]) {
                self.scars.note(&self.mat, chunk_of(up));
                self.mat[up] = AIR;
                self.stir(up, true);
                up += DY;
            }
        }
        self.stir(i, !is(was, F_OPEN) || !is(m, F_OPEN) || weed(was));
    }

    pub fn set(&mut self, c: Cell, m: Mat) {
        if inside(c) && self.mat[index(c)] != BEDROCK {
            self.put(index(c), m, 60);
        }
    }

    /// Takes a cell away, and has a look at whether its neighbours still hold.
    pub fn take(&mut self, i: usize, leaves: Mat) {
        self.put(i, leaves, 60);
        for d in AROUND {
            let n = i.wrapping_add(d);
            if n < CELLS && is(self.mat[n], F_SOLID) {
                self.loose.push(n as u32);
            }
        }
    }

    pub fn doubt(&mut self, i: usize) {
        self.loose.push(i as u32);
    }

    fn swap(&mut self, i: usize, j: usize) {
        let seen = !(is(self.mat[i], F_OPEN) && is(self.mat[j], F_OPEN));
        self.scars.note(&self.mat, chunk_of(i));
        self.scars.note(&self.mat, chunk_of(j));
        self.mat.swap(i, j);
        self.aux.swap(i, j);
        self.aux[i] = self.aux[i] & 127 | self.odd;
        self.aux[j] = self.aux[j] & 127 | self.odd;
        self.moved += 1;
        self.stir(i, seen);
        self.stir(j, seen);
    }

    /// What it takes to put the world back to how it is now, but for the cells:
    /// those are in `scars`.
    pub fn cast_off(&self) -> Cast {
        let mut flames = Vec::new();
        for k in (0..CHUNKS).filter(|&k| self.awake[k] > 0) {
            let c = chunk_at(k);
            for n in 0..4096 {
                let i = index([c[0] + n % 16, c[1] + n / 256, c[2] + n / 16 % 16]);
                if matches!(self.mat[i], FIRE | EMBER | SMOKE | STEAM) {
                    flames.push((i as u32, self.aux[i] & 127));
                }
            }
        }
        Cast { awake: self.awake.clone(), changes: self.changes.clone(), rng: self.rng, flames }
    }

    /// As if nothing had ever happened here. False if too much did.
    pub fn recast(&mut self, c: &Cast) -> bool {
        if self.scars.too_many() {
            return false;
        }
        let mut scars = std::mem::take(&mut self.scars);
        scars.undo(&mut self.mat, |k| self.dirty[k] = true);
        self.aux.fill(0);
        for &(i, life) in &c.flames {
            self.aux[i as usize] = life;
        }
        self.awake.clone_from(&c.awake);
        self.rows.fill(0);
        for k in (0..CHUNKS).filter(|&k| c.awake[k] > 0) {
            let base = index(chunk_at(k)) / ROW;
            (0..256).for_each(|n| self.rows[base + n / 16 * RY + n % 16 * RZ] = AWAKE);
        }
        self.changes.clone_from(&c.changes);
        (self.odd, self.beat, self.rng, self.riches, self.vein, self.moved) = (0, 0, c.rng, 0, V3::ZERO, 0);
        self.gas.clear();
        self.loose.clear();
        self.lit.clear();
        true
    }

    /// One step of everything that moves.
    pub fn step(&mut self) {
        self.odd ^= 128;
        self.beat += 1;
        self.gas.clear();
        self.moved = 0;
        for k in 0..CHUNKS {
            if self.awake[k] == 0 {
                continue;
            }
            self.awake[k] -= 1;
            let flip = self.roll();
            let base = index(chunk_at(k)) / ROW;
            let (x, z) = (k % CX, k / CX % CZ);
            let edge = x == 0 || x == CX - 1 || z == 0 || z == CZ - 1;
            for y in 0..16 {
                for z in 0..16 {
                    let z = if flip & 1 != 0 { 15 - z } else { z };
                    let row = base + y * RY + z * RZ;
                    let t = self.rows[row];
                    if t == 0 || t & HAZE != 0 && (y * 7 + z + self.beat) % 4 != 0 {
                        continue;
                    }
                    self.rows[row] = 0;
                    let (at, row) = (row, row * ROW);
                    let mut sort = 0;
                    for x in 0..16 {
                        let i = row + if flip & 2 != 0 { 15 - x } else { x };
                        let m = self.mat[i];
                        if FACTS[m as usize] & F_ACTIVE != 0 && self.aux[i] & 128 != self.odd {
                            sort |= match m {
                                METHANE => 1,
                                ACID | LAVA | QUICKSAND => 2,
                                _ => 4,
                            };
                            self.act(i, m, edge);
                        }
                    }
                    // What can go nowhere from where it lies finds that out in a
                    // few steps, but for the slow ones. Something may have moved
                    // here while it was looked at.
                    self.rows[at] = match sort {
                        1 => AWAKE | HAZE,
                        _ => self.rows[at].max(t.saturating_sub(if sort & 2 != 0 { 1 } else { 2 })),
                    };
                }
            }
        }
    }

    fn act(&mut self, i: usize, m: Mat, edge: bool) {
        if i < DY {
            // Out through the bottom of the world.
            return self.put(i, AIR, 0);
        }
        if edge && rim(i) {
            // The cell next to it is on the far side of the world. Under the
            // open sky, where no wall runs along here, all this may do is fall.
            if is(m, F_GAS) || matches!(m, FIRE | EMBER) {
                self.put(i, AIR, 0);
            } else if self.passes(i - DY) {
                self.swap(i, i - DY);
            }
            return;
        }
        match m {
            FIRE => self.fire(i),
            SMOKE | STEAM => self.drift(i, m),
            EMBER => self.ember(i),
            WATER | OIL | BLOOD => {
                if m == BLOOD && self.roll() & 511 == 0 {
                    return self.put(i, AIR, 0);
                }
                self.run(i, m);
            }
            ACID => {
                if !self.bite(i) {
                    self.run(i, m);
                }
            }
            LAVA => self.lava(i),
            METHANE => {
                let r = self.roll();
                self.gas.push(i as u32);
                self.keep(i);
                if r & 7 == 0 {
                    self.rise(i, r >> 3 | 1);
                }
            }
            QUICKSAND => {
                if self.roll() & 7 == 0 {
                    self.run(i, m);
                } else {
                    self.aux[i] = self.aux[i] & 127 | self.odd;
                }
            }
            _ => self.pour(i, m),
        }
    }

    fn passes(&self, i: usize) -> bool {
        FACTS[self.mat[i] as usize] & F_OPEN != 0
    }

    /// Whether what is at `n` makes way for something as heavy as `m`.
    fn sinks(&mut self, n: usize, m: Mat) -> bool {
        let o = self.mat[n];
        let f = FACTS[o as usize];
        f & F_OPEN != 0 || f & F_LIQUID != 0 && info(o).density < info(m).density && self.roll() & 1 == 0
    }

    fn pour(&mut self, i: usize, m: Mat) {
        let under = i - DY;
        if self.sinks(under, m) {
            return self.swap(i, under);
        }
        if m == SNOW && self.mat[under] == WATER {
            return self.put(i, WATER, 0);
        }
        let r = self.roll() as usize;
        // Coarse stuff heaps up steeper than sand.
        let steep = matches!(m, GRAVEL | SPLINT);
        for k in 0..4 {
            let n = i.wrapping_add(LEVEL[(r + k) & 3]);
            if self.passes(n) && self.passes(n - DY) && (!steep || n < 2 * DY || self.passes(n - 2 * DY)) {
                return self.swap(i, n - DY);
            }
        }
    }

    fn run(&mut self, i: usize, m: Mat) {
        let under = i - DY;
        if self.sinks(under, m) {
            return self.swap(i, under);
        }
        let r = self.roll() as usize;
        let mut shut = true;
        for k in 0..4 {
            let n = i.wrapping_add(LEVEL[(r + k) & 3]);
            if self.passes(n) {
                if self.passes(n - DY) {
                    return self.swap(i, n - DY);
                }
                shut = false;
            }
        }
        if shut {
            return;
        }
        // Under others of its kind it is pressed outwards; on top it goes where
        // there is a way down, if one is near.
        let pressed = is(self.mat[i + DY], F_LIQUID);
        for k in 0..2 {
            let d = LEVEL[(r + k) & 3];
            let mut n = i;
            for s in 0..RUNS {
                let to = n.wrapping_add(d);
                if !self.passes(to) {
                    break;
                }
                n = to;
                if self.passes(n - DY) {
                    return self.swap(i, n - DY);
                }
                if pressed && s == 3 || rim(n) {
                    break;
                }
            }
            if pressed && n != i {
                return self.swap(i, n);
            }
        }
    }

    fn lava(&mut self, i: usize) {
        self.aux[i] = self.aux[i] & 127 | self.odd;
        let r = self.roll();
        if r % 3 != 0 {
            return;
        }
        for d in AROUND {
            let n = i.wrapping_add(d);
            if n >= CELLS {
                continue;
            }
            match self.mat[n] {
                WATER | BLOOD | SNOW | ICE => {
                    self.put(n, STEAM, 90);
                    return self.put(i, OBSIDIAN, 0);
                }
                o if info(o).burn > 0 => self.ignite(n, 255),
                _ => {}
            }
        }
        if r & 0xFFF == 1 && self.passes(i + DY) {
            self.put(i + DY, FIRE, 20);
        }
        self.run(i, LAVA);
    }

    fn bite(&mut self, i: usize) -> bool {
        let r = self.roll();
        if r & 7 != 0 {
            return false;
        }
        let n = i.wrapping_add(AROUND[(r >> 4) as usize % 6]);
        if n >= CELLS {
            return false;
        }
        let o = self.mat[n];
        if !firm(o) || info(o).hard > 3 || matches!(o, GLASS | GOLD | OBSIDIAN) {
            return false;
        }
        self.take(n, AIR);
        self.put(i, if r & 0x100 == 0 { SMOKE } else { ACID }, 40);
        true
    }

    /// A cell next to a flame may catch. `keen` is the flame's own share.
    pub fn ignite(&mut self, i: usize, keen: u32) {
        let m = self.mat[i];
        let burn = info(m).burn as u32;
        if burn == 0 {
            if m == ICE || m == SNOW {
                if self.roll() & 15 == 0 {
                    self.put(i, WATER, 0);
                }
            } else if m == WATER && self.roll() & 63 == 0 {
                self.put(i, STEAM, 90);
            }
            return;
        }
        if (self.roll() & 255) * 255 >= burn * keen {
            return;
        }
        if m == KEG {
            self.lit.push(i as u32);
        } else {
            let life = 30 + (self.roll() & 31) as u8;
            if m == NITRE && i >= DY && is(self.mat[i - DY], F_SOLID) {
                // On the floor it glows until the next grain has caught: a fuse.
                self.take(i, EMBER);
                self.aux[i] = 8 + life / 8 | self.odd;
            } else if flimsy(m) {
                self.take(i, FIRE);
                self.aux[i] = life | self.odd;
            } else {
                self.put(i, EMBER, 60 + life);
            }
        }
    }

    fn fire(&mut self, i: usize) {
        let life = self.aux[i] & 127;
        let r = self.roll();
        for k in [r % 6, (r >> 8) % 6] {
            let n = i.wrapping_add(AROUND[k as usize]);
            if n < CELLS {
                if self.mat[n] == WATER {
                    self.put(n, STEAM, 60);
                    return self.put(i, AIR, 0);
                }
                self.ignite(n, 90);
            }
        }
        if life <= 1 {
            return if r & 0x30000 == 0 { self.put(i, SMOKE, 70) } else { self.put(i, AIR, 0) };
        }
        self.aux[i] = life - 1 | self.odd;
        self.gas.push(i as u32);
        self.keep(i);
        self.rise(i, r >> 18);
    }

    fn rise(&mut self, i: usize, r: u32) {
        if r & 1 == 0 {
            return;
        }
        let up = i + DY;
        if up < CELLS && self.passes(up) && self.mat[up] != self.mat[i] {
            return self.swap(i, up);
        }
        let n = i.wrapping_add(LEVEL[(r >> 1 & 3) as usize]);
        if self.passes(n) && self.mat[n] != self.mat[i] {
            self.swap(i, n);
        }
    }

    fn drift(&mut self, i: usize, m: Mat) {
        let life = self.aux[i] & 127;
        let r = self.roll();
        if life <= 1 {
            return self.put(i, if m == STEAM && r & 7 == 0 { WATER } else { AIR }, 0);
        }
        self.aux[i] = life - (r & 1) as u8 | self.odd;
        self.gas.push(i as u32);
        self.keep(i);
        self.rise(i, r >> 4);
    }

    fn ember(&mut self, i: usize) {
        let life = self.aux[i] & 127;
        let r = self.roll();
        self.keep(i);
        let n = i.wrapping_add(AROUND[(r % 6) as usize]);
        if n < CELLS {
            let o = self.mat[n];
            if o == WATER {
                self.put(n, STEAM, 60);
                return self.take(i, ASH);
            }
            if is(o, F_OPEN) {
                if o != FIRE && r & 0x700 == 0 {
                    self.put(n, FIRE, 12 + (r >> 16 & 15) as u8);
                }
            } else {
                self.ignite(n, if o == NITRE { 255 } else { 46 });
            }
        }
        if life <= 1 {
            return self.take(i, if r & 0x3000 == 0 { ASH } else { AIR });
        }
        self.aux[i] = life - (r >> 20 & 1) as u8 | self.odd;
    }

    // ---------------------------------------------------------- what breaks off

    /// Looks at what may have lost its hold, and takes out of the world whatever
    /// did: each piece as its cells, still where they were.
    pub fn come_loose(&mut self) -> Vec<Vec<(Cell, Mat)>> {
        let mut out = Vec::new();
        if self.loose.is_empty() {
            return out;
        }
        let mut seeds = std::mem::take(&mut self.loose);
        let mut held: Vec<u32> = Vec::new();
        let mut work = 0;
        while let Some(s) = seeds.pop() {
            let s = s as usize;
            if !is(self.mat[s], F_SOLID) || self.held[s / 64] >> (s % 64) & 1 != 0 {
                continue;
            }
            if work > 3 * HELD {
                // The rest has to wait for the next tick.
                self.loose.push(s as u32);
                continue;
            }
            let (mut piece, stays) = self.gather(s);
            work += piece.len();
            for &i in &piece {
                self.own[i as usize / 64] = 0;
            }
            if stays {
                for &i in &piece {
                    self.held[i as usize / 64] |= 1 << (i % 64);
                }
                held.append(&mut piece);
                continue;
            }
            let group = info(self.mat[s]).group;
            let mut cells = Vec::with_capacity(piece.len());
            for &i in &piece {
                let i = i as usize;
                cells.push((place(i), self.mat[i]));
                self.put(i, AIR, 0);
                // What stood on it or hung from it, but wasn't part of it.
                for d in AROUND {
                    let n = i.wrapping_add(d);
                    if n < CELLS && is(self.mat[n], F_SOLID) && info(self.mat[n]).group != group {
                        seeds.push(n as u32);
                    }
                }
            }
            out.push(cells);
        }
        for i in held {
            self.held[i as usize / 64] = 0;
        }
        out
    }

    /// All that hangs together with a cell, and whether the world holds it.
    fn gather(&mut self, s: usize) -> (Vec<u32>, bool) {
        let group = info(self.mat[s]).group;
        let mut piece = vec![s as u32];
        self.own[s / 64] |= 1 << (s % 64);
        let mut k = 0;
        while k < piece.len() {
            let i = piece[k] as usize;
            k += 1;
            if self.mat[i] == BEDROCK || self.held[i / 64] >> (i % 64) & 1 != 0 || k > HELD {
                return (piece, true);
            }
            for d in AROUND {
                let n = i.wrapping_add(d);
                if n >= CELLS {
                    continue;
                }
                let m = self.mat[n];
                if is(m, F_SOLID) && info(m).group == group && self.own[n / 64] >> (n % 64) & 1 == 0 {
                    self.own[n / 64] |= 1 << (n % 64);
                    piece.push(n as u32);
                }
            }
        }
        (piece, false)
    }

    // --------------------------------------------------------------- breaking it

    /// Goes through the cells of a ball, as far as they are inside the world.
    pub fn ball(p: V3, r: f32, mut f: impl FnMut(usize, V3, f32)) {
        let (lo, hi) = (cell(p - v3(r, r, r)), cell(p + v3(r, r, r)));
        for y in lo[1].max(1)..=hi[1].min(NY as i32 - 1) {
            for z in lo[2].max(1)..=hi[2].min(NZ as i32 - 2) {
                for x in lo[0].max(1)..=hi[0].min(NX as i32 - 2) {
                    let q = middle([x, y, z]);
                    let d = (q - p).len();
                    if d <= r {
                        f(index([x, y, z]), q, d);
                    }
                }
            }
        }
    }

    /// Breaks what is weaker than `power` in a ball. Part of it stays as rubble.
    /// Adds some of what flies about to `crumbs`; returns how many cells broke.
    pub fn dig(&mut self, p: V3, r: f32, power: u8, crumbs: &mut Vec<Crumb>) -> u32 {
        let mut gone = 0;
        let mut found = Vec::new();
        Cells::ball(p, r, |i, q, d| found.push((i, q, d)));
        for (i, q, d) in found {
            let m = self.mat[i];
            if !firm(m) || info(m).hard > power {
                continue;
            }
            // A ragged edge.
            let r1 = self.roll();
            if d > r - 1.5 && r1 & 3 == 0 {
                continue;
            }
            if m == KEG {
                self.lit.push(i as u32);
                continue;
            }
            gone += 1;
            if matches!(m, GOLD | ORE | GILT) {
                self.riches += if m == GOLD { 2 } else { 1 };
                self.vein = q;
            }
            let debris = info(m).debris;
            let stays = debris != AIR && (is(m, F_POWDER) || r1 >> 4 & 3 == 0 || matches!(debris, OIL | ACID));
            self.take(i, if stays { debris } else { AIR });
            if r1 >> 8 & 7 == 0 {
                crumbs.push((m, q, (q - p).unit() * 22.0));
            }
        }
        gone
    }

    /// Cuts along a blade: a thin plane through `p`, as far as `reach` and within
    /// the arc around `d`. Only what a blade goes through.
    pub fn slice(&mut self, p: V3, d: V3, n: V3, reach: f32, power: u8, crumbs: &mut Vec<Crumb>) -> u32 {
        let mut gone = 0;
        let mut found = Vec::new();
        Cells::ball(p, reach, |i, q, far| {
            let to = q - p;
            if to.dot(n).abs() < 0.62 && (to.dot(d) > far * 0.35) {
                found.push((i, q));
            }
        });
        for (i, q) in found {
            let m = self.mat[i];
            if !firm(m) || !sliced(m) || info(m).hard > power {
                continue;
            }
            if m == KEG {
                self.lit.push(i as u32);
                continue;
            }
            gone += 1;
            if matches!(m, GOLD | ORE | GILT) {
                self.riches += if m == GOLD { 2 } else { 1 };
                self.vein = q;
            }
            self.take(i, if m == BARREL { OIL } else { AIR });
            if self.roll() & 3 == 0 {
                crumbs.push((m, q, d * 14.0));
            }
        }
        gone
    }

    /// Fills whatever is open in a ball.
    pub fn splash(&mut self, p: V3, r: f32, m: Mat, share: u32) {
        let mut found = Vec::new();
        Cells::ball(p, r, |i, _, _| found.push(i));
        for i in found {
            if self.passes(i) && self.roll() & 255 < share {
                let life = 24 + (self.roll() & 15) as u8;
                self.put(i, m, life);
            }
        }
    }

    /// Whether a box has room for somebody: nothing firm in it.
    pub fn free(&self, lo: V3, hi: V3) -> bool {
        let (a, b) = (cell(lo), cell(hi));
        if a[0] < 0 || a[2] < 0 || b[0] >= NX as i32 || b[2] >= NZ as i32 || b[1] >= NY as i32 {
            return false;
        }
        for y in a[1].max(0)..=b[1] {
            for z in a[2]..=b[2] {
                let row = index([0, y, z]);
                if self.mat[row + a[0] as usize..=row + b[0] as usize].iter().any(|&m| firm(m)) {
                    return false;
                }
            }
        }
        true
    }

    pub fn sees(&self, a: V3, b: V3) -> bool {
        let d = b - a;
        let l = d.len();
        l < 0.5 || self.cast(a, d * (1.0 / l), l - 0.5).is_none()
    }

    /// Whether nothing moves any more.
    pub fn rests(&self) -> bool {
        self.awake.iter().all(|&a| a == 0)
    }
    pub fn awake(&self) -> usize {
        self.awake.iter().filter(|&&a| a > 0).count()
    }
}
