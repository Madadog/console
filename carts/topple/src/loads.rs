//! What holds the tower up, and when it no longer does.
//!
//! There are two questions, and each has its own answer.
//!
//! *Is this cell held?* Support spreads from the island: straight up for
//! nothing, sideways and downwards at a price that depends on the stuff. A cell
//! too far out cracks, and after a while breaks away; one that nothing reaches
//! falls at once.
//!
//! *Can this layer bear what is on it?* For each layer of the tower, the cells
//! that stand on others below are taken together as the section of a beam. The
//! weight above, and how far off the middle it sits, say how hard each of them
//! is pressed. Those that are pressed too hard crack and go, which leaves fewer
//! to bear the same, and so a tower that has been cut into on one side leans
//! that way and comes down.

use crate::maths::*;
use crate::shapes::*;
use crate::stuff::*;
use crate::world::*;

/// What reaching out may cost.
const LIMIT: u16 = 240;
const MOST: usize = 480;
const LOOSE: u16 = u16::MAX;
/// How far from the middle a cell still counts as the tower.
const WIDE: f32 = 16.5;
pub const MID: f32 = 32.0;

#[derive(Clone, Copy, Default, Debug)]
pub struct Section {
    /// How hard the worst cell is pressed: at 1 it starts to crack.
    pub strain: f32,
    /// How much of it stands, against how it was built.
    pub left: f32,
    /// Which way what is above leans, in cells off the middle.
    pub lean: V3,
    built: f32,
}

pub struct Loads {
    cost: Vec<u16>,
    buckets: Vec<Vec<u32>>,
    pub sections: Vec<Section>,
    /// The layer the tower stands on. Everything below it holds.
    pub base: i32,
    pub top: i32,
    /// Turns weight into strain, so that a new tower is at `EASE`.
    scale: f32,
    /// Ticks for which a layer has been past saving.
    doomed: Vec<u8>,
    marks: Vec<u8>,
    /// What each layer stands on. It stays as it is for as long as `cost` does.
    stands: Vec<Stand>,
    gathered: bool,
    /// `World::changes` when support was last spread.
    seen: u32,
}

/// A layer, and what lies on it.
#[derive(Clone, Default)]
struct Stand {
    /// Of all from the top down to here, and that times where it is.
    weight: f32,
    sum: V3,
    /// The cells that have something under them: where, what they bear, which.
    on: Vec<(f32, f32, f32, usize)>,
}

/// Calls `f` for every cell of some that isn't empty. Most are, and those are
/// passed over eight at a time.
#[inline(always)]
fn solid(mat: &[u8], from: usize, mut f: impl FnMut(usize)) {
    for (k, eight) in mat.chunks(8).enumerate() {
        if eight.try_into().is_ok_and(|e| u64::from_ne_bytes(e) == 0) {
            continue;
        }
        for (j, &m) in eight.iter().enumerate() {
            if m != AIR {
                f(from + k * 8 + j);
            }
        }
    }
}

/// The strain on the worst layer of a tower nobody has touched.
const EASE: f32 = 0.5;

#[derive(Default)]
pub struct Failing {
    /// Pieces that nothing holds.
    pub loose: Vec<Vec<Cell>>,
    /// Cells that are being crushed, and how much too hard they are pressed.
    pub crushed: Vec<(Cell, f32)>,
    /// Cells of layers that gave way: they go at once.
    pub severed: Vec<Cell>,
    /// Layers that gave way altogether, and which way they lean.
    pub gave: Vec<(i32, V3)>,
    /// Somewhere that is creaking.
    pub creak: Option<Cell>,
}

impl Loads {
    pub fn new(base: i32, top: i32) -> Loads {
        Loads {
            cost: vec![LOOSE; CELLS],
            buckets: vec![Vec::new(); MOST + 1],
            sections: vec![Section::default(); NY],
            base,
            top,
            scale: 1.0,
            doomed: vec![0; NY],
            marks: vec![0; CELLS],
            stands: vec![Stand::default(); NY],
            gathered: false,
            seen: 0,
        }
    }

    /// Takes the tower as it is for how it should be.
    pub fn settle(&mut self, w: &World) {
        self.spread(w);
        self.scale = 1.0;
        for y in self.base + 1..NY as i32 {
            self.sections[y as usize] = Section::default();
        }
        self.weigh(w, V3::ZERO, None);
        let worst = self.sections.iter().map(|s| s.strain).fold(0.0, f32::max);
        self.scale = EASE / worst.max(1e-6);
        for s in &mut self.sections {
            s.built = s.left;
        }
        self.weigh(w, V3::ZERO, None);
    }

    /// The tower gets tired: `k` more strain from the same weight.
    pub fn tire(&mut self, k: f32) {
        self.scale *= 1.0 + k;
    }

    /// Cells that will not stay where they are.
    pub fn unsound(&mut self, w: &World) -> Vec<Cell> {
        self.spread(w);
        ((self.base as usize + 1) * LAYER..CELLS).filter(|&i| w.mat[i] != AIR && self.cost[i] > LIMIT).map(place).collect()
    }

    pub fn held(&self, c: Cell) -> bool {
        c[1] <= self.base || self.cost[index(c)] <= LIMIT
    }

    /// Support, from the ground up.
    fn spread(&mut self, w: &World) {
        self.gathered = false;
        self.seen = w.changes;
        let from = self.base as usize * LAYER;
        self.cost[from..].fill(LOOSE);
        let (cost, buckets) = (&mut self.cost, &mut self.buckets);
        solid(&w.mat[from..from + LAYER], from, |i| {
            cost[i] = 0;
            buckets[0].push(i as u32);
        });
        // Which sides of a form hold on to a neighbour, a bit for each.
        let holds: [u8; FORMS] = std::array::from_fn(|f| (0..6).fold(0, |b, k| b | ((forms()[f].cover[k] != 0) as u8) << k));
        let step: [usize; KINDS] = std::array::from_fn(|m| (LIMIT as f32 / of(m as u8).reach) as usize);
        let lowest = from + LAYER;
        for b in 0..=MOST {
            let mut k = 0;
            while k < buckets[b].len() {
                let i = buckets[b][k] as usize;
                k += 1;
                if cost[i] as usize != b {
                    continue;
                }
                let (x, z) = (i % NX, i / NX % NZ);
                let mine = holds[w.form[i] as usize];
                // To the neighbours in the order of `SIDES`, if they are inside
                // and above what always holds.
                let sides = [(x + 1 < NX, i + 1), (x > 0, i.wrapping_sub(1)), (i + LAYER < CELLS, i + LAYER), (i >= lowest + LAYER, i.wrapping_sub(LAYER)), (z + 1 < NZ, i + NX), (z > 0, i.wrapping_sub(NX))];
                for (side, (there, j)) in sides.into_iter().enumerate() {
                    if mine >> side & 1 == 0 || !there || j < lowest {
                        continue;
                    }
                    let m = w.mat[j];
                    if m == AIR || holds[w.form[j] as usize] >> (side ^ 1) & 1 == 0 {
                        continue;
                    }
                    let to = if side == 2 { b } else { b + step[m as usize] };
                    if to <= MOST && (to as u16) < cost[j] {
                        cost[j] = to as u16;
                        buckets[to].push(j as u32);
                    }
                }
            }
            buckets[b].clear();
        }
    }

    /// Looks at everything again. `sway` is how hard the ground shakes, and
    /// which way. Called a few times a second.
    pub fn look(&mut self, w: &mut World, sway: V3) -> Failing {
        let mut out = Failing::default();
        if w.shaken {
            w.shaken = false;
            // It is also shaken while something cracks, which changes nothing.
            if self.seen != w.changes || !self.gathered {
                self.spread(w);
            }
            self.reached_out(w, &mut out);
        }
        self.weigh(w, sway, Some(&mut out));
        out
    }

    fn reached_out(&mut self, w: &mut World, out: &mut Failing) {
        let from = (self.base as usize + 1) * LAYER;
        let mut tired = false;
        let mut far = Vec::new();
        solid(&w.mat[from..], from, |i| {
            if self.cost[i] > LIMIT {
                far.push(i);
            }
        });
        for i in far {
            if self.marks[i] != 0 {
                continue;
            }
            if self.cost[i] != LOOSE {
                // Too far out: it cracks for a while first.
                tired = true;
                let by = 0.1 + 0.25 * (self.cost[i] - LIMIT) as f32 / LIMIT as f32;
                let luck = w.rng.f();
                if !w.wear(place(i), by * luck) {
                    if w.rng.chance(0.02) {
                        out.creak = Some(place(i));
                    }
                    continue;
                }
            }
            let piece = self.gather(w, i);
            out.loose.push(piece);
        }
        for p in &out.loose {
            for &c in p {
                self.marks[index(c)] = 0;
            }
        }
        // It goes on cracking though nothing else changes.
        w.shaken |= tired;
    }

    /// All that hangs together with a cell and isn't held.
    fn gather(&mut self, w: &World, i: usize) -> Vec<Cell> {
        let f = forms();
        let mut piece = vec![place(i)];
        self.marks[i] = 1;
        let mut k = 0;
        while k < piece.len() {
            let c = piece[k];
            k += 1;
            let cover = &f[w.form[index(c)] as usize].cover;
            for (side, s) in SIDES.iter().enumerate() {
                let n = [c[0] + s[0], c[1] + s[1], c[2] + s[2]];
                if cover[side] == 0 || !inside(n) || n[1] <= self.base {
                    continue;
                }
                let j = index(n);
                if w.mat[j] != AIR && self.cost[j] > LIMIT && self.marks[j] == 0 && f[w.form[j] as usize].cover[side ^ 1] != 0 {
                    self.marks[j] = 1;
                    piece.push(n);
                }
            }
        }
        piece
    }

    /// Finds what each layer stands on, and what lies on it.
    fn gather_stands(&mut self, w: &World) {
        let f = forms();
        let (mut weight, mut sum) = (0.0f32, V3::ZERO);
        let lo = (MID - WIDE) as usize;
        let hi = (MID + WIDE) as usize + 1;
        for y in (self.base as usize + 1..NY).rev() {
            let mut on = std::mem::take(&mut self.stands[y].on);
            on.clear();
            for z in lo..hi {
                let row = y * LAYER + z * NX;
                solid(&w.mat[row + lo..row + hi], row + lo, |i| {
                    if self.cost[i] > LIMIT {
                        return;
                    }
                    let (m, x) = (w.mat[i], i - row);
                    let form = &f[w.form[i] as usize];
                    let k = of(m).weight * form.bulk;
                    weight += k;
                    sum += middle([x as i32, y as i32, z as i32]) * k;
                    let below = i - LAYER;
                    if form.cover[3] != 0 && w.mat[below] != AIR && self.cost_at(below) <= LIMIT && f[w.form[below] as usize].cover[2] != 0 {
                        let part = if form.cover[3] == 1 { 1.0 } else { 0.5 };
                        let bears = of(m).bears.min(of(w.mat[below]).bears) * part;
                        on.push((x as f32 + 0.5, z as f32 + 0.5, bears, i));
                    }
                });
            }
            self.stands[y] = Stand { weight, sum, on };
        }
        self.gathered = true;
    }

    /// How hard each layer is pressed. With `out`, what is pressed too hard
    /// suffers for it.
    fn weigh(&mut self, w: &World, sway: V3, mut out: Option<&mut Failing>) {
        if !self.gathered {
            self.gather_stands(w);
        }
        for y in (self.base as usize + 1..NY).rev() {
            let Stand { weight, sum, on: ref stand } = self.stands[y];
            let s = &mut self.sections[y];
            if weight < 1.0 || stand.is_empty() {
                (s.strain, s.left) = (0.0, 0.0);
                self.doomed[y] = 0;
                continue;
            }
            let com = sum * (1.0 / weight);
            // Shaking pushes the weight to one side, the more the higher it is.
            let at = com + sway * (com.y - y as f32).max(0.0);
            let load = section(stand, at, weight);
            let left: f32 = stand.iter().map(|c| c.2).sum();
            s.left = if s.built > 0.0 { left / s.built } else { left };
            s.lean = load.lean;
            s.strain = load.worst * self.scale;
            let Some(out) = out.as_deref_mut() else { continue };
            let past = s.strain > 2.0 || load.bearing < 0.4 && s.strain > 1.0;
            self.doomed[y] = if past { self.doomed[y] + 1 } else { 0 };
            if self.doomed[y] > 5 {
                self.doomed[y] = 0;
                out.gave.push((y as i32, load.lean));
                out.severed.extend(stand.iter().map(|c| place(c.3)));
            } else if s.strain > 1.0 {
                for c in stand {
                    let much = load.press(c.0, c.1) * self.scale;
                    if much > 1.0 {
                        out.crushed.push((place(c.3), much - 1.0));
                    }
                }
                out.creak = stand.first().map(|c| place(c.3));
            }
        }
    }

    fn cost_at(&self, i: usize) -> u16 {
        if i / LAYER <= self.base as usize { 0 } else { self.cost[i] }
    }
}

struct Load {
    worst: f32,
    /// The share of the section that is pressed at all.
    bearing: f32,
    lean: V3,
    mid: (f32, f32),
    flat: f32,
    slope: (f32, f32),
}

impl Load {
    fn press(&self, x: f32, z: f32) -> f32 {
        self.flat + self.slope.0 * (x - self.mid.0) + self.slope.1 * (z - self.mid.1)
    }
}

/// Stone can be pressed but not pulled, so cells that would be pulled bear
/// nothing, and the rest is worked out again without them.
fn section(cells: &[(f32, f32, f32, usize)], at: V3, weight: f32) -> Load {
    let all: f32 = cells.iter().map(|c| c.2).sum();
    let mut l = Load { worst: 0.0, bearing: 1.0, lean: V3::ZERO, mid: (0.0, 0.0), flat: 0.0, slope: (0.0, 0.0) };
    for round in 0..5 {
        let on = |c: &(f32, f32, f32, usize)| round == 0 || l.press(c.0, c.1) > 0.0;
        // Mostly all of it is pressed, and then it comes out the same again.
        if round == 1 && cells.iter().all(on) {
            break;
        }
        let (mut a, mut mx, mut mz) = (0.0, 0.0, 0.0);
        for c in cells.iter().filter(|c| on(c)) {
            a += c.2;
            mx += c.2 * c.0;
            mz += c.2 * c.1;
        }
        if a < 0.5 {
            l.worst = 1e3;
            l.bearing = 0.0;
            break;
        }
        let (mx, mz) = (mx / a, mz / a);
        // Each cell is itself a square, so that a single row isn't nothing.
        let (mut xx, mut zz, mut xz) = (a / 12.0, a / 12.0, 0.0);
        for c in cells.iter().filter(|c| on(c)) {
            let (x, z) = (c.0 - mx, c.1 - mz);
            xx += c.2 * x * x;
            zz += c.2 * z * z;
            xz += c.2 * x * z;
        }
        let (ex, ez) = (at.x - mx, at.z - mz);
        if round == 0 {
            l.lean = v3(ex, 0.0, ez);
        }
        let det = (xx * zz - xz * xz).max(1e-3);
        l.slope = (weight * (ex * zz - ez * xz) / det, weight * (ez * xx - ex * xz) / det);
        l.flat = weight / a;
        l.mid = (mx, mz);
        l.bearing = a / all;
    }
    if l.bearing > 0.0 {
        l.worst = cells.iter().map(|c| l.press(c.0, c.1)).fold(0.0, f32::max);
    }
    l
}
