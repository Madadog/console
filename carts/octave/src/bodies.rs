//! Pieces of the world that came loose: rigid bodies made of cells.
//!
//! A body keeps the lattice it was cut from. For finding out what it touches,
//! the cells at its corners and edges stand for balls, which are pushed out of
//! the balls that the cells of the world, or of another body, stand for. The
//! pushes of a tick are worked out together, over a few rounds, with friction.

use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

pub const GRAVITY: f32 = 42.0;
/// The most cells a body has. More than that is held to be part of the world.
pub const MOST: usize = 1100;
/// Bodies at rest beyond this many become part of the world again.
const REST: usize = 14;
const SAMPLES: usize = 44;
const TOUCH: f32 = 1.75;
const ROUNDS: usize = 7;

pub struct Body {
    pub id: u32,
    /// Where each cell is in the body's own lattice, and what it is.
    pub cells: Vec<([i16; 3], u8)>,
    /// The same as a box of materials.
    lo: [i32; 3],
    size: [i32; 3],
    grid: Vec<u8>,
    /// The middle of its weight, in its own lattice.
    pub com: V3,
    pub pos: V3,
    pub rot: M3,
    pub vel: V3,
    pub spin: V3,
    pub mass: f32,
    inertia: M3,
    samples: Vec<V3>,
    pub radius: f32,
    pub asleep: bool,
    still: u32,
    held_by: usize,
    pub age: u32,
    /// Who threw it or brought it down: what it hits is to their credit.
    pub thrown: bool,
    /// Carried through the air by the player.
    pub gripped: bool,
    /// Ticks until it can hurt somebody again.
    pub spent: u32,
}

#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub at: V3,
    pub speed: f32,
    pub mass: f32,
    pub mat: u8,
    pub body: u32,
}

impl Body {
    fn new(cells: Vec<([i16; 3], u8)>) -> Body {
        let mut b = Body {
            id: 0,
            cells,
            lo: [0; 3],
            size: [0; 3],
            grid: Vec::new(),
            com: V3::ZERO,
            pos: V3::ZERO,
            rot: M3::ONE,
            vel: V3::ZERO,
            spin: V3::ZERO,
            mass: 0.0,
            inertia: M3::ONE,
            samples: Vec::new(),
            radius: 0.0,
            asleep: false,
            still: 0,
            held_by: 0,
            age: 0,
            thrown: false,
            gripped: false,
            spent: 0,
        };
        b.weigh();
        b
    }

    /// A body where these cells of the world are.
    pub fn from_world(piece: &[(usize, u8)]) -> Body {
        let first = place(piece[0].0).map(|v| v & !1);
        let cells = piece.iter().map(|&(i, m)| {
            let p = place(i);
            (std::array::from_fn(|k| (p[k] - first[k]) as i16), m)
        }).collect();
        let mut b = Body::new(cells);
        b.pos = v3(first[0] as f32, first[1] as f32, first[2] as f32) + b.com;
        b
    }

    /// Works out everything that follows from its cells.
    fn weigh(&mut self) {
        let at = |c: [i16; 3]| v3(c[0] as f32, c[1] as f32, c[2] as f32);
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        let mut sum = V3::ZERO;
        self.mass = 0.0;
        for &(c, m) in &self.cells {
            for k in 0..3 {
                lo[k] = lo[k].min(c[k] as i32);
                hi[k] = hi[k].max(c[k] as i32);
            }
            sum += at(c) * of(m).weight;
            self.mass += of(m).weight;
        }
        self.com = sum * (1.0 / self.mass);
        self.lo = lo;
        self.size = std::array::from_fn(|k| hi[k] - lo[k] + 1);
        self.grid.clear();
        self.grid.resize((self.size[0] * self.size[1] * self.size[2]) as usize, AIR);
        for k in 0..self.cells.len() {
            let (c, m) = self.cells[k];
            let i = self.slot(c.map(|v| v as i32)).unwrap_or(0);
            self.grid[i] = m;
        }
        let mut t = [[0.0f32; 3]; 3];
        self.radius = 0.0;
        let mut rim: Vec<(usize, V3)> = Vec::new();
        for &(c, m) in &self.cells {
            let r = at(c) - self.com;
            let w = of(m).weight;
            let a = r.arr();
            for i in 0..3 {
                for j in 0..3 {
                    // Each cell is itself a ball of about 1.
                    t[i][j] += w * (if i == j { r.len2() + 0.5 } else { 0.0 } - a[i] * a[j]);
                }
            }
            self.radius = self.radius.max(r.len() + 1.1);
            let open = STEP.iter().filter(|s| self.own(std::array::from_fn(|k| c[k] as i32 + s[k])) == AIR).count();
            if open > 0 {
                rim.push((open, r));
            }
        }
        let col = |j: usize| v3(t[0][j], t[1][j], t[2][j]);
        self.inertia = M3([col(0), col(1), col(2)]).inverse().unwrap_or(M3::ONE);
        rim.sort_by_key(|r| std::cmp::Reverse(r.0));
        // The corners, and an even choice of the rest.
        let sharp = rim.len().min(SAMPLES * 2 / 3);
        let rest = &rim[sharp..];
        let skip = rest.len().div_ceil(SAMPLES - SAMPLES * 2 / 3).max(1);
        self.samples = rim[..sharp].iter().chain(rest.iter().step_by(skip)).map(|r| r.1).collect();
    }

    fn slot(&self, c: [i32; 3]) -> Option<usize> {
        let d: [i32; 3] = std::array::from_fn(|k| c[k] - self.lo[k]);
        ((0..3).all(|k| d[k] >= 0 && d[k] < self.size[k])).then(|| ((d[1] * self.size[2] + d[2]) * self.size[0] + d[0]) as usize)
    }

    pub fn own(&self, c: [i32; 3]) -> u8 {
        self.slot(c).map_or(AIR, |i| self.grid[i])
    }

    /// A place in the world, in the body's lattice.
    pub fn inward(&self, p: V3) -> V3 {
        self.rot.undo(p - self.pos) + self.com
    }

    pub fn outward(&self, p: V3) -> V3 {
        self.pos + self.rot.apply(p - self.com)
    }

    pub fn at(&self, p: V3) -> u8 {
        self.own(nearest(self.inward(p)))
    }

    /// How fast the part of it at `p` moves.
    pub fn moving(&self, p: V3) -> V3 {
        self.vel + self.spin.cross(p - self.pos)
    }

    pub fn push(&mut self, at: V3, j: V3) {
        self.asleep = false;
        self.still = 0;
        self.vel += j * (1.0 / self.mass);
        let turn = self.unmoved((at - self.pos).cross(j));
        self.spin = (self.spin + turn).at_most(12.0);
    }

    /// What a twist does to its spin.
    fn unmoved(&self, twist: V3) -> V3 {
        self.rot.apply(self.inertia.apply(self.rot.undo(twist)))
    }

    /// Which material there is the most of.
    pub fn mostly(&self) -> u8 {
        let mut n = [0u32; KINDS];
        self.cells.iter().for_each(|c| n[c.1 as usize] += 1);
        (0..KINDS).max_by_key(|&k| n[k]).unwrap_or(0) as u8
    }

    /// The nearest ball of a lattice to a ball at `p`: how deep it is in, and
    /// which way is out.
    fn touch(p: V3, mat: impl Fn([i32; 3]) -> u8) -> Option<(f32, V3)> {
        let c = nearest(p);
        let mut out = V3::ZERO;
        let mut best: Option<(f32, V3)> = None;
        let here = firm(mat(c));
        for s in STEP {
            let n = [c[0] + s[0], c[1] + s[1], c[2] + s[2]];
            if !firm(mat(n)) {
                out += v3(s[0] as f32, s[1] as f32, s[2] as f32);
            } else if !here {
                let d = p - v3(n[0] as f32, n[1] as f32, n[2] as f32);
                let l = d.len();
                if l < TOUCH && best.is_none_or(|b| TOUCH - l > b.0) {
                    best = Some((TOUCH - l, d.unit()));
                }
            }
        }
        if here { Some((1.3, if out.len2() > 0.0 { out.unit() } else { V3::UP })) } else { best }
    }
}

#[derive(Default)]
pub struct Bodies {
    pub list: Vec<Body>,
    next: u32,
    pub impacts: Vec<Impact>,
}

struct Contact {
    a: usize,
    b: Option<usize>,
    at: V3,
    n: V3,
    /// Which speed apart the push should leave.
    want: f32,
    k: f32,
    sum: f32,
    rub: V3,
}

impl Bodies {
    pub fn add(&mut self, mut b: Body) -> u32 {
        self.next += 1;
        b.id = self.next;
        self.list.push(b);
        self.next
    }

    pub fn get(&mut self, id: u32) -> Option<&mut Body> {
        self.list.iter_mut().find(|b| b.id == id)
    }

    /// Wakes whatever may have rested on what changed here.
    pub fn stir(&mut self, p: V3, r: f32) {
        for b in &mut self.list {
            if (b.pos - p).len() < r + b.radius + 2.0 {
                b.asleep = false;
                b.still = 0;
            }
        }
    }

    pub fn step(&mut self, w: &mut World, dt: f32) {
        self.impacts.clear();
        for b in &mut self.list {
            b.age += 1;
            b.spent = b.spent.saturating_sub(1);
            if b.asleep {
                // Now and then, whether what it lies on is still there.
                if (b.age + b.id) % 16 == 0 {
                    let on = b.samples.iter().filter(|&&s| Body::touch(b.pos + b.rot.apply(s), |c| w.at_cell(c)).is_some()).count();
                    if on + 1 + b.held_by / 3 < b.held_by {
                        b.asleep = false;
                        b.still = 0;
                    }
                }
                continue;
            }
            let wet = b.samples.iter().step_by(4).filter(|&&s| liquid(w.at(b.pos + b.rot.apply(s)))).count() as f32 * 4.0 / b.samples.len().max(1) as f32;
            let light = b.cells.len() as f32 / b.mass;
            if !b.gripped {
                b.vel.y -= GRAVITY * dt * (1.0 - wet.min(1.0) * light.min(1.6));
            }
            let drag = 1.0 - 0.04 * wet.min(1.0);
            b.vel = (b.vel * drag).at_most(85.0);
            b.spin = (b.spin * 0.995 * drag).at_most(12.0);
        }
        let mut contacts = self.contacts(w);
        for _ in 0..ROUNDS {
            for c in &mut contacts {
                self.solve(c);
            }
        }
        // Whoever was knocked hard says so, once.
        for c in &contacts {
            let m = self.list[c.a].mass;
            let speed = c.sum / m;
            if speed > 7.0 && self.impacts.iter().all(|i| i.body != self.list[c.a].id) {
                let mat = self.list[c.a].mostly();
                self.impacts.push(Impact { at: c.at, speed, mass: m, mat, body: self.list[c.a].id });
            }
        }
        for b in self.list.iter_mut().filter(|b| !b.asleep) {
            b.pos += b.vel * dt;
            b.rot = b.rot.turned(b.spin * dt);
            let slow = b.vel.len2() < 1.6 && b.spin.len2() < 0.35 && !b.gripped;
            b.still = if slow { b.still + 1 } else { 0 };
            if b.still > 24 {
                b.asleep = true;
                b.held_by = b.samples.iter().filter(|&&s| Body::touch(b.pos + b.rot.apply(s), |c| w.at_cell(c)).is_some()).count();
                (b.vel, b.spin, b.thrown) = (V3::ZERO, V3::ZERO, false);
            }
        }
        self.singe(w);
        // Those that fell out of the world, which should not happen.
        self.list.retain(|b| b.pos.y > -4.0 && b.pos.x.is_finite());
        if self.list.iter().filter(|b| b.asleep).count() > REST {
            if let Some(i) = self.list.iter().position(|b| b.asleep) {
                self.settle(w, i);
            }
        }
    }

    fn contacts(&self, w: &World) -> Vec<Contact> {
        let mut out = Vec::new();
        for (i, b) in self.list.iter().enumerate() {
            if b.asleep {
                continue;
            }
            let from = out.len();
            for &s in &b.samples {
                let r = b.rot.apply(s);
                let p = b.pos + r;
                if let Some((deep, n)) = Body::touch(p, |c| w.at_cell(c)) {
                    out.push(self.contact(i, None, p - n * 0.9, n, deep));
                }
            }
            for (j, o) in self.list.iter().enumerate() {
                if j == i || (o.pos - b.pos).len() > o.radius + b.radius {
                    continue;
                }
                for &s in &b.samples {
                    let p = b.pos + b.rot.apply(s);
                    if (p - o.pos).len() > o.radius + 1.0 {
                        continue;
                    }
                    if let Some((deep, n)) = Body::touch(o.inward(p), |c| o.own(c)) {
                        let n = o.rot.apply(n);
                        out.push(self.contact(i, Some(j), p - n * 0.9, n, deep));
                    }
                }
            }
            // The deepest say enough.
            if out.len() - from > 20 {
                out[from..].sort_by(|a, b| b.want.total_cmp(&a.want));
                out.truncate(from + 20);
            }
        }
        out
    }

    fn contact(&self, a: usize, b: Option<usize>, at: V3, n: V3, deep: f32) -> Contact {
        let give = |i: usize| {
            let o = &self.list[i];
            let r = at - o.pos;
            1.0 / o.mass + n.dot(o.unmoved(r.cross(n)).cross(r))
        };
        let k = give(a) + b.map_or(0.0, |b| if self.list[b].asleep { 0.0 } else { give(b) });
        let v = self.list[a].moving(at) - b.map_or(V3::ZERO, |b| self.list[b].moving(at));
        let hit = -v.dot(n);
        let bounce = if hit > 9.0 { hit * 0.18 } else { 0.0 };
        Contact { a, b, at, n, want: bounce.max(((deep - 0.12) * 9.0).clamp(0.0, 9.0)), k: 1.0 / k, sum: 0.0, rub: V3::ZERO }
    }

    fn solve(&mut self, c: &mut Contact) {
        let v = self.list[c.a].moving(c.at) - c.b.map_or(V3::ZERO, |b| self.list[b].moving(c.at));
        let vn = v.dot(c.n);
        let sum = (c.sum + (c.want - vn) * c.k).max(0.0);
        let j = c.n * (sum - c.sum);
        c.sum = sum;
        let slip = v - c.n * vn;
        let rub = (c.rub - slip * (c.k * 0.7)).at_most(sum * 0.65);
        let j = j + rub - c.rub;
        c.rub = rub;
        let mut give = |i: usize, j: V3| {
            let b = &mut self.list[i];
            b.vel += j * (1.0 / b.mass);
            let t = b.unmoved((c.at - b.pos).cross(j));
            b.spin += t;
        };
        give(c.a, j);
        if let Some(b) = c.b {
            if self.list[b].asleep {
                // A nudge doesn't wake it, a knock does.
                if c.sum / self.list[b].mass > 1.5 {
                    self.list[b].asleep = false;
                    self.list[b].still = 0;
                }
            } else {
                let b_ = &mut self.list[b];
                b_.vel += j * (-1.0 / b_.mass);
                let t = b_.unmoved((c.at - b_.pos).cross(-j));
                b_.spin += t;
            }
        }
    }

    /// Fire and lava get at bodies too.
    fn singe(&mut self, w: &mut World) {
        let mut bang = Vec::new();
        for b in &mut self.list {
            if (b.age + b.id) % 3 != 0 || b.samples.is_empty() {
                continue;
            }
            let s = b.samples[w.rng.int(0, b.samples.len() as i32) as usize];
            let p = b.pos + b.rot.apply(s) + w.rng.ball();
            if !matches!(w.at(p), FIRE | LAVA) {
                continue;
            }
            let c = nearest(s + b.com);
            let burns = of(b.own(c)).burns;
            if burns > 0.0 && w.rng.chance(burns * 12.0) {
                bang.push((b.id, b.pos + b.rot.apply(s), b.own(c)));
            }
        }
        for (id, p, m) in bang {
            if m == KEG {
                w.stirs.push(Stir::Blast(p));
            }
            self.cut(id, p, 0.9, 99.0);
            if let Some(i) = w.cell_of(p) {
                if w.mat[i] == AIR {
                    w.set(i, FIRE);
                }
            }
        }
    }

    /// Breaks what a blow can break of a body, which may leave several, or none.
    /// Returns what came off, and where that was.
    pub fn cut(&mut self, id: u32, p: V3, r: f32, force: f32) -> Vec<(u8, V3)> {
        let Some(at) = self.list.iter().position(|b| b.id == id) else { return Vec::new() };
        let b = &mut self.list[at];
        let q = b.inward(p);
        let mut off = Vec::new();
        let (pos, rot, com) = (b.pos, b.rot, b.com);
        b.cells.retain(|&(c, m)| {
            let c = v3(c[0] as f32, c[1] as f32, c[2] as f32);
            let d = (c - q).len();
            let gone = d <= r && force * (1.0 - 0.5 * d / r) >= of(m).hard;
            if gone {
                off.push((m, pos + rot.apply(c - com)));
            }
            !gone
        });
        if off.is_empty() {
            return off;
        }
        let b = self.list.swap_remove(at);
        for piece in split(&b.cells) {
            // What is this small is only crumbs.
            if piece.len() < 4 {
                off.extend(piece.iter().map(|&(c, m)| (m, pos + rot.apply(v3(c[0] as f32, c[1] as f32, c[2] as f32) - com))));
                continue;
            }
            let mut n = Body::new(piece);
            n.rot = rot;
            n.pos = pos + rot.apply(n.com - com);
            n.vel = b.vel + b.spin.cross(n.pos - pos);
            n.spin = b.spin;
            (n.thrown, n.spent) = (b.thrown, b.spent);
            self.add(n);
        }
        off
    }

    /// Makes a body part of the world again, as well as it fits.
    pub fn settle(&mut self, w: &mut World, i: usize) {
        let b = self.list.swap_remove(i);
        for &(c, m) in &b.cells {
            let p = b.outward(v3(c[0] as f32, c[1] as f32, c[2] as f32));
            if let Some(i) = w.cell_of(p) {
                if !firm(w.mat[i]) {
                    w.set(i, m);
                }
            }
        }
        // Whatever of it touches nothing now stays where it is.
        w.loose.clear();
    }

    /// The first body on the way from `p`: which, and how far.
    pub fn cast(&self, p: V3, d: V3, far: f32) -> Option<(u32, f32)> {
        let mut best: Option<(u32, f32)> = None;
        for b in &self.list {
            let to = b.pos - p;
            let along = to.dot(d).clamp(0.0, far);
            if (p + d * along - b.pos).len() > b.radius {
                continue;
            }
            let mut t = (along - b.radius).max(0.0);
            let end = best.map_or(far, |b| b.1).min(along + b.radius);
            while t < end {
                if b.at(p + d * t) != AIR {
                    best = Some((b.id, t));
                    break;
                }
                t += 0.45;
            }
        }
        best
    }

    /// Whether a body is at this very place, and which.
    pub fn over(&self, p: V3) -> Option<&Body> {
        self.list.iter().find(|b| (b.pos - p).len2() < b.radius * b.radius && b.at(p) != AIR)
    }
}

/// The parts of a heap of cells that hang together.
fn split(cells: &[([i16; 3], u8)]) -> Vec<Vec<([i16; 3], u8)>> {
    use std::collections::HashMap;
    let at: HashMap<[i16; 3], usize> = cells.iter().enumerate().map(|(i, c)| (c.0, i)).collect();
    let mut seen = vec![false; cells.len()];
    let mut out = Vec::new();
    for s in 0..cells.len() {
        if seen[s] {
            continue;
        }
        seen[s] = true;
        let mut piece = vec![s];
        let mut k = 0;
        while k < piece.len() {
            let c = cells[piece[k]].0;
            k += 1;
            for d in STEP {
                if let Some(&n) = at.get(&[c[0] + d[0] as i16, c[1] + d[1] as i16, c[2] + d[2] as i16]) {
                    if !seen[n] {
                        seen[n] = true;
                        piece.push(n);
                    }
                }
            }
        }
        out.push(piece.into_iter().map(|i| cells[i]).collect());
    }
    out
}
