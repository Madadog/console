//! The world: octahedra with their tips cut off, packed without a gap.
//!
//! A cell lies wherever three whole numbers are all even or all odd, which is a
//! body-centred lattice. Each touches 14 others: six through its squares, 2 away
//! along an axis, and eight through its hexagons, 1 away on every axis. So a
//! grain of sand rests in the hollow between four others, and rolls down
//! a slope of its own accord.
//!
//! Only cells that may move are looked at. A cell that has come to rest sleeps
//! until something next to it changes.

use crate::maths::*;
use crate::stuff::*;

/// Cells along `x` and `z` in a layer, and layers. A layer is 1 high and its
/// cells 2 apart.
pub const NX: usize = 96;
pub const NZ: usize = 96;
pub const NY: usize = 48;
pub const LAYER: usize = NX * NZ;
pub const CELLS: usize = LAYER * NY;

/// Chunks are 16 to a side: 8 by 8 cells in 16 layers.
pub const CX: usize = 12;
pub const CZ: usize = 12;
pub const CY: usize = 3;
pub const CHUNKS: usize = CX * CZ * CY;

/// The most cells that move in one step; the rest wait for the next.
const BUSY: usize = 2600;

const AWAKE: u8 = 1;
/// Seen by the search for what has come loose, and known to hang together
/// with too much to fall.
const SEEN: u8 = 2;
const HELD: u8 = 4;

/// From a cell in an even or an odd layer to those around it, in the order of
/// the faces of `d3::CELL`.
pub const AROUND: [[isize; 14]; 2] = [around(0), around(1)];
/// The same in space.
pub const STEP: [[i32; 3]; 14] = {
    let mut s = [[0; 3]; 14];
    let mut f = 0;
    while f < 14 {
        if f < 6 {
            s[f][f / 2] = 2 - (f as i32 % 2) * 4;
        } else {
            let b = f as i32 - 6;
            s[f] = [1 - 2 * (b & 1), 1 - 2 * (b >> 1 & 1), 1 - 2 * (b >> 2)];
        }
        f += 1;
    }
    s
};
/// The four below a cell, among those.
const BELOW: [usize; 4] = [8, 9, 12, 13];
const ABOVE: [usize; 4] = [6, 7, 10, 11];
const BESIDE: [usize; 4] = [0, 1, 4, 5];
const OVER: usize = 2;

const fn around(odd: isize) -> [isize; 14] {
    let (x, z, y) = (1, NX as isize, LAYER as isize);
    let mut a = [x, -x, 2 * y, -2 * y, z, -z, 0, 0, 0, 0, 0, 0, 0, 0];
    let mut b = 0;
    while b < 8 {
        let up = if b >> 1 & 1 == 0 { y } else { -y };
        a[6 + b as usize] = up + (odd - (b & 1)) * x + (odd - (b >> 2)) * z;
        b += 1;
    }
    a
}

/// Things that happened, for the rest of the game to act on, show and sound.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stir {
    /// Something goes off here.
    Blast(V3),
    Sizzle(V3),
    /// Fire took hold.
    Catch(V3),
}

pub struct World {
    pub mat: Vec<u8>,
    flag: Vec<u8>,
    queue: Vec<u32>,
    later: Vec<u32>,
    /// Chunks that look different from when they were last drawn.
    pub dirty: Vec<bool>,
    /// Cells next to where something solid went: they may have come loose.
    pub loose: Vec<u32>,
    pub stirs: Vec<Stir>,
    pub rng: Rng,
    pub tick: u32,
}

pub fn index(x: i32, y: i32, z: i32) -> usize {
    y as usize * LAYER + (z >> 1) as usize * NX + (x >> 1) as usize
}

pub fn place(i: usize) -> [i32; 3] {
    let y = i / LAYER;
    let odd = (y & 1) as i32;
    let r = i % LAYER;
    [(r % NX) as i32 * 2 + odd, y as i32, (r / NX) as i32 * 2 + odd]
}

pub fn middle(i: usize) -> V3 {
    let [x, y, z] = place(i);
    v3(x as f32, y as f32, z as f32)
}

/// The cell that a point lies in.
pub fn nearest(p: V3) -> [i32; 3] {
    let even = |v: f32| (v * 0.5 + 0.5).floor() as i32 * 2;
    let e = [even(p.x), even(p.y), even(p.z)];
    let d = [p.x - e[0] as f32, p.y - e[1] as f32, p.z - e[2] as f32];
    if d[0].abs() + d[1].abs() + d[2].abs() <= 1.5 {
        return e;
    }
    std::array::from_fn(|k| if d[k] >= 0.0 { e[k] + 1 } else { e[k] - 1 })
}

fn inside([x, y, z]: [i32; 3]) -> bool {
    x >= 0 && y >= 0 && z >= 0 && x < NX as i32 * 2 && y < NY as i32 && z < NZ as i32 * 2
}

impl World {
    pub fn new(seed: u64) -> World {
        World {
            mat: vec![BEDROCK; CELLS],
            flag: vec![0; CELLS],
            queue: Vec::new(),
            later: Vec::new(),
            dirty: vec![true; CHUNKS],
            loose: Vec::new(),
            stirs: Vec::new(),
            rng: Rng::new(seed),
            tick: 0,
        }
    }

    /// What is at a place in space. Outside it is all bedrock.
    pub fn at(&self, p: V3) -> u8 {
        self.at_cell(nearest(p))
    }

    pub fn at_cell(&self, c: [i32; 3]) -> u8 {
        if inside(c) { self.mat[index(c[0], c[1], c[2])] } else { BEDROCK }
    }

    pub fn cell_of(&self, p: V3) -> Option<usize> {
        let c = nearest(p);
        inside(c).then(|| index(c[0], c[1], c[2]))
    }

    pub fn firm_at(&self, p: V3) -> bool {
        firm(self.at(p))
    }

    /// Not at the rim, so that all its neighbours are there.
    pub fn within(i: usize) -> bool {
        let [x, y, z] = place(i);
        x >= 2 && z >= 2 && y >= 2 && x < NX as i32 * 2 - 2 && z < NZ as i32 * 2 - 2 && y < NY as i32 - 2
    }

    /// Without waking anything: for making a floor before it is played.
    pub fn lay(&mut self, i: usize, m: u8) {
        self.mat[i] = m;
    }

    /// Changes a cell. Its neighbours wake, and if it was solid they may fall.
    pub fn set(&mut self, i: usize, m: u8) {
        let was = self.mat[i];
        if was == m || was == BEDROCK || !World::within(i) {
            return;
        }
        self.mat[i] = m;
        self.touch(i);
        self.wake(i);
        let gone = solid(was) && !solid(m);
        for d in AROUND[(i / LAYER) & 1] {
            let n = (i as isize + d) as usize;
            let k = self.mat[n];
            if k >= SAND {
                self.wake(n);
            } else if gone && k > BEDROCK {
                self.loose.push(n as u32);
            }
        }
    }

    pub fn wake(&mut self, i: usize) {
        if self.flag[i] & AWAKE == 0 && self.mat[i] >= SAND {
            self.flag[i] |= AWAKE;
            self.queue.push(i as u32);
        }
    }

    /// Everything that could move gets a go.
    pub fn wake_all(&mut self) {
        for i in 0..CELLS {
            if self.mat[i] >= SAND {
                self.wake(i);
            }
        }
    }

    /// The chunks that show this cell or a face of one next to it.
    fn touch(&mut self, i: usize) {
        let [x, y, z] = place(i);
        let of = |v: i32, n: usize| ((v - 2).max(0) as usize / 16, ((v + 2) as usize / 16).min(n - 1));
        let (xs, ys, zs) = (of(x, CX), of(y, CY), of(z, CZ));
        for cy in ys.0..=ys.1 {
            for cz in zs.0..=zs.1 {
                for cx in xs.0..=xs.1 {
                    self.dirty[(cy * CZ + cz) * CX + cx] = true;
                }
            }
        }
    }

    fn swap(&mut self, a: usize, b: usize) {
        let (ma, mb) = (self.mat[a], self.mat[b]);
        self.set(a, mb);
        self.set(b, ma);
    }

    pub fn awake(&self) -> usize {
        self.queue.len()
    }

    /// One step of everything that flows, falls or burns.
    pub fn step(&mut self) {
        self.tick += 1;
        let mut now = std::mem::take(&mut self.queue);
        let late = now.len().min(BUSY);
        self.later.clear();
        self.later.extend_from_slice(&now[late..]);
        now.truncate(late);
        for &i in &now {
            self.flag[i as usize] &= !AWAKE;
        }
        // From below, so that a column falls together.
        if self.tick % 4 == 0 {
            now.sort_unstable();
        }
        for &i in &now {
            let i = i as usize;
            match self.mat[i] {
                SAND..=ASH => self.pour(i),
                LAVA => {
                    if (self.tick + i as u32) % 5 == 0 {
                        self.scorch(i);
                        self.flow(i, 1);
                    } else {
                        self.wake(i);
                    }
                }
                WATER | OIL => self.flow(i, 4),
                FIRE => self.burn(i),
                STEAM | GAS => self.drift(i),
                _ => {}
            }
        }
        self.queue.extend_from_slice(&self.later);
        // Without a new buffer each time.
        now.clear();
        self.later = now;
    }

    fn near(&self, i: usize, f: usize) -> usize {
        (i as isize + AROUND[(i / LAYER) & 1][f]) as usize
    }

    /// Whether what weighs so much sinks into this.
    fn gives(&self, m: u8, weight: f32) -> bool {
        thin(m) || liquid(m) && of(m).weight < weight
    }

    fn pour(&mut self, i: usize) {
        let w = of(self.mat[i]).weight;
        let r = self.rng.next() as usize;
        for k in 0..4 {
            let n = self.near(i, BELOW[(r + k) % 4]);
            if self.gives(self.mat[n], w) && self.mat[n] != BEDROCK {
                return self.swap(i, n);
            }
        }
        if self.mat[i] == SNOW && AROUND[(i / LAYER) & 1].iter().any(|d| matches!(self.mat[(i as isize + d) as usize], FIRE | LAVA)) {
            self.set(i, WATER);
        }
    }

    fn flow(&mut self, i: usize, far: usize) {
        let m = self.mat[i];
        let w = of(m).weight;
        let r = self.rng.next() as usize;
        for k in 0..4 {
            let n = self.near(i, BELOW[(r + k) % 4]);
            if self.gives(self.mat[n], w) {
                return self.swap(i, n);
            }
        }
        // Along the level, to where it can go on down, or pushed from above.
        let pushed = ABOVE.iter().any(|&f| liquid(self.mat[self.near(i, f)])) || liquid(self.mat[self.near(i, OVER)]);
        for k in 0..4 {
            let f = BESIDE[(r / 4 + k) % 4];
            let mut n = i;
            for _ in 0..far {
                let next = self.near(n, f);
                if !thin(self.mat[next]) {
                    break;
                }
                n = next;
                if BELOW.iter().any(|&b| self.gives(self.mat[self.near(n, b)], w)) {
                    return self.swap(i, n);
                }
            }
            if pushed && n != i {
                return self.swap(i, n);
            }
        }
    }

    /// What lava does to what is next to it.
    fn scorch(&mut self, i: usize) {
        for f in 0..14 {
            let n = self.near(i, f);
            match self.mat[n] {
                WATER | SNOW => {
                    self.set(n, STEAM);
                    if self.rng.chance(0.5) {
                        self.set(i, OBSIDIAN);
                        self.stirs.push(Stir::Sizzle(middle(i)));
                        return;
                    }
                }
                ICE if self.rng.chance(0.2) => self.set(n, WATER),
                k => {
                    self.light(n, k, 2.0);
                }
            }
        }
    }

    /// May set a cell alight.
    fn light(&mut self, n: usize, m: u8, times: f32) -> bool {
        let p = of(m).burns * times;
        if p <= 0.0 || !self.rng.chance(p) {
            return false;
        }
        match m {
            KEG => {
                self.set(n, FIRE);
                self.stirs.push(Stir::Blast(middle(n)));
            }
            GAS => {
                self.set(n, FIRE);
                if self.rng.chance(0.04) {
                    self.stirs.push(Stir::Blast(middle(n)));
                }
            }
            _ => {
                self.set(n, FIRE);
                self.stirs.push(Stir::Catch(middle(n)));
            }
        }
        true
    }

    /// A flame lasts as long as it is lucky, and longer next to fuel.
    fn burn(&mut self, i: usize) {
        let mut fed = false;
        for f in 0..14 {
            let n = self.near(i, f);
            let m = self.mat[n];
            if m == WATER {
                self.set(i, STEAM);
                self.stirs.push(Stir::Sizzle(middle(i)));
                return;
            }
            if m == ICE && self.rng.chance(0.03) || m == SNOW && self.rng.chance(0.1) {
                self.set(n, WATER);
            }
            if of(m).burns > 0.0 {
                fed = true;
                self.light(n, m, 1.0);
            }
        }
        if self.rng.chance(if fed { 0.02 } else { 0.09 }) {
            let ash = fed && self.rng.chance(0.3);
            self.set(i, if ash { ASH } else { AIR });
            return;
        }
        if self.rng.chance(0.25) {
            let n = self.near(i, self.rng.clone().pick(&ABOVE));
            self.rng.next();
            if self.mat[n] == AIR {
                self.swap(i, n);
                return;
            }
        }
        self.wake(i);
        // It flickers.
        if self.tick % 4 == 0 {
            self.touch(i);
        }
    }

    fn drift(&mut self, i: usize) {
        let steam = self.mat[i] == STEAM;
        if steam && self.rng.chance(0.02) {
            return self.set(i, AIR);
        }
        // Spores hardly move: most of the time they needn't be looked at.
        if !steam && self.tick % 8 != i as u32 % 8 {
            return self.wake(i);
        }
        let f = if steam { self.rng.pick(&ABOVE) } else { self.rng.int(0, 14) as usize };
        let n = self.near(i, f);
        if self.mat[n] == AIR {
            self.swap(i, n);
        } else {
            self.wake(i);
        }
    }

    // ------------------------------------------------------------- breaking

    /// Every cell whose middle is within `r` of `p`.
    pub fn ball(p: V3, r: f32) -> Vec<usize> {
        let mut out = Vec::new();
        let r2 = r * r;
        let (y0, y1) = ((p.y - r).ceil().max(2.0) as i32, (p.y + r).floor().min(NY as f32 - 3.0) as i32);
        for y in y0..=y1 {
            let odd = y & 1;
            let dy = y as f32 - p.y;
            let w = (r2 - dy * dy).max(0.0).sqrt();
            let from = |v: f32| (((v - w - odd as f32) * 0.5).ceil() as i32).max(1);
            let to = |v: f32, n: usize| (((v + w - odd as f32) * 0.5).floor() as i32).min(n as i32 - 2);
            for j in from(p.z)..=to(p.z, NZ) {
                for i in from(p.x)..=to(p.x, NX) {
                    let (dx, dz) = ((i * 2 + odd) as f32 - p.x, (j * 2 + odd) as f32 - p.z);
                    if dx * dx + dy * dy + dz * dz <= r2 {
                        out.push(y as usize * LAYER + j as usize * NX + i as usize);
                    }
                }
            }
        }
        out
    }

    /// Breaks what a blow of this force can break within `r` of `p`: less and
    /// less towards the edge. Returns what was broken, and where.
    pub fn carve(&mut self, p: V3, r: f32, force: f32) -> Vec<(u8, usize)> {
        let mut out = Vec::new();
        for i in World::ball(p, r) {
            let m = self.mat[i];
            if !firm(m) || m == BEDROCK {
                continue;
            }
            let k = 1.0 - 0.5 * (middle(i) - p).len() / r.max(0.1);
            if force * k < of(m).hard {
                continue;
            }
            out.push((m, i));
            if m == KEG {
                self.stirs.push(Stir::Blast(middle(i)));
            }
            // Some of it stays as rubble, or digging would bury the digger.
            let left = of(m).crumbs != AIR && self.rng.chance(0.22);
            self.set(i, if left { of(m).crumbs } else { AIR });
        }
        out
    }

    /// The pieces of the world that nothing holds up any more, taken out of it.
    /// What hangs together with more than `most` cells is held.
    pub fn fallen(&mut self, most: usize) -> Vec<Vec<(usize, u8)>> {
        if self.loose.is_empty() {
            return Vec::new();
        }
        let seeds = std::mem::take(&mut self.loose);
        let mut seen: Vec<u32> = Vec::new();
        let mut pieces = Vec::new();
        for s in seeds {
            let s = s as usize;
            if !solid(self.mat[s]) || self.flag[s] & SEEN != 0 {
                continue;
            }
            let start = seen.len();
            seen.push(s as u32);
            self.flag[s] |= SEEN;
            let mut held = self.mat[s] == BEDROCK;
            let mut at = start;
            'search: while at < seen.len() && !held {
                let i = seen[at] as usize;
                at += 1;
                for d in AROUND[(i / LAYER) & 1] {
                    let n = (i as isize + d) as usize;
                    let m = self.mat[n];
                    if !solid(m) {
                        continue;
                    }
                    if m == BEDROCK || self.flag[n] & HELD != 0 {
                        held = true;
                        break 'search;
                    }
                    if self.flag[n] & SEEN == 0 {
                        self.flag[n] |= SEEN;
                        seen.push(n as u32);
                    }
                }
                held = seen.len() - start > most;
            }
            if held {
                for &i in &seen[start..] {
                    self.flag[i as usize] |= HELD;
                }
            } else {
                pieces.push(seen[start..].iter().map(|&i| (i as usize, self.mat[i as usize])).collect::<Vec<_>>());
            }
        }
        for i in seen {
            self.flag[i as usize] &= !(SEEN | HELD);
        }
        for piece in &pieces {
            for &(i, _) in piece {
                self.set(i, AIR);
            }
        }
        // Taking them out must not start the search again.
        self.loose.clear();
        pieces
    }

    /// Which way is out of the ground at `p`.
    pub fn slope(&self, p: V3) -> V3 {
        let c = nearest(p);
        let mut n = V3::ZERO;
        for s in STEP {
            if !firm(self.at_cell([c[0] + s[0], c[1] + s[1], c[2] + s[2]])) {
                n += v3(s[0] as f32, s[1] as f32, s[2] as f32);
            }
        }
        n.unit()
    }

    /// How far one can go from `p` in the direction `d` before the ground.
    pub fn cast(&self, p: V3, d: V3, far: f32) -> Option<f32> {
        let mut t = 0.0;
        while t < far {
            if self.firm_at(p + d * t) {
                return Some(t);
            }
            t += 0.45;
        }
        None
    }

    /// Whether nothing solid is in between.
    pub fn sees(&self, a: V3, b: V3) -> bool {
        let d = b - a;
        let l = d.len();
        let u = d.unit();
        let mut t = 0.8;
        while t < l {
            if self.firm_at(a + u * t) {
                return false;
            }
            t += 0.9;
        }
        true
    }
}
