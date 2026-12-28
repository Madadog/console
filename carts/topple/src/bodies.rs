//! Pieces that came loose: rigid bodies made of cells.
//!
//! A body keeps its cells as they were in the world. What it touches is found
//! with points on its rim, which are pushed out of whatever form they are in.
//! The pushes of a tick are worked out together, over a few rounds, with friction.

use crate::maths::*;
use crate::shapes::*;
use crate::stuff::*;
use crate::world::*;

pub const GRAVITY: f32 = 22.0;
/// Bodies at rest beyond this many become part of the world again.
const REST: usize = 20;
/// What is smaller is only crumbs.
pub const LEAST: usize = 5;
const ROUNDS: usize = 8;
/// Below this it has fallen off the island for good.
pub const VOID: f32 = -60.0;

pub type Bit = ([i16; 3], u8, u8);

pub struct Body {
    pub id: u32,
    /// The first body it was part of. All that came of that have their cells
    /// in the same grid.
    pub root: u32,
    /// Where each cell is in the body's own grid, what it is, and its form.
    pub cells: Vec<Bit>,
    lo: Cell,
    size: Cell,
    grid: Vec<(u8, u8)>,
    /// The middle of its weight, in its own grid.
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
    /// Ticks until it can hurt somebody again.
    pub spent: u32,
    /// The player had a hand in it.
    pub mine: bool,
}

/// A body hit something: the change of speed says how hard.
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub at: V3,
    pub n: V3,
    pub speed: f32,
    pub mass: f32,
    pub mat: u8,
    pub body: u32,
    /// The other body, if it wasn't the world.
    pub on: Option<u32>,
    /// The hardest of those of this body in this tick.
    pub first: bool,
}

impl Grid for Body {
    fn get(&self, c: Cell) -> (u8, u8) {
        self.slot(c).map_or((AIR, CUBE), |i| self.grid[i])
    }
}

impl Body {
    pub fn new(cells: Vec<Bit>) -> Body {
        let mut b = Body {
            id: 0,
            root: 0,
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
            spent: 0,
            mine: false,
        };
        b.weigh();
        b
    }

    /// A body where these cells of the world are. They are still there after.
    pub fn from_world(w: &World, piece: &[Cell]) -> Body {
        let mut b = Body::new(piece.iter().map(|&c| {
            let (m, s) = w.get(c);
            (c.map(|v| v as i16), m, s)
        }).collect());
        b.pos = b.com;
        b
    }

    fn weigh(&mut self) {
        let mid = |c: [i16; 3]| v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5);
        let f = forms();
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        let mut sum = V3::ZERO;
        self.mass = 0.0;
        for &(c, m, s) in &self.cells {
            for k in 0..3 {
                lo[k] = lo[k].min(c[k] as i32);
                hi[k] = hi[k].max(c[k] as i32);
            }
            let k = of(m).weight * f[s as usize].bulk;
            sum += mid(c) * k;
            self.mass += k;
        }
        self.com = sum * (1.0 / self.mass);
        self.lo = lo;
        self.size = std::array::from_fn(|k| hi[k] - lo[k] + 1);
        self.grid.clear();
        self.grid.resize((self.size[0] * self.size[1] * self.size[2]) as usize, (AIR, CUBE));
        for k in 0..self.cells.len() {
            let (c, m, s) = self.cells[k];
            if let Some(i) = self.slot(c.map(|v| v as i32)) {
                self.grid[i] = (m, s);
            }
        }
        let mut t = [[0.0f32; 3]; 3];
        self.radius = 0.0;
        let mut rim: Vec<(usize, u32, V3)> = Vec::new();
        for &(c, m, s) in &self.cells {
            let r = mid(c) - self.com;
            let k = of(m).weight * f[s as usize].bulk;
            let a = r.arr();
            for i in 0..3 {
                for j in 0..3 {
                    t[i][j] += k * (if i == j { r.len2() + 1.0 / 6.0 } else { 0.0 } - a[i] * a[j]);
                }
            }
            self.radius = self.radius.max(r.len() + 0.87);
            let (mut open, mut out) = (0, V3::ZERO);
            for d in SIDES {
                if self.get(std::array::from_fn(|k| c[k] as i32 + d[k])).0 == AIR {
                    open += 1;
                    out += low(d);
                }
            }
            if open > 0 {
                // Towards the open: a corner, an edge, or the middle of a side.
                let form = &f[s as usize];
                let mut p = v3(0.5, 0.5, 0.5) + out * 0.48;
                for face in &form.faces {
                    p -= face.n * (face.n.dot(p) - face.d).max(0.0);
                }
                rim.push((open, hash(c[0] as i32, c[1] as i32, c[2] as i32), v3(c[0] as f32, c[1] as f32, c[2] as f32) + p - self.com));
            }
        }
        let col = |j: usize| v3(t[0][j], t[1][j], t[2][j]);
        self.inertia = M3([col(0), col(1), col(2)]).inverse().unwrap_or(M3::ONE);
        rim.sort_by_key(|r| (std::cmp::Reverse(r.0), r.1));
        // The corners, and an even choice of the rest.
        let most = 48 + (self.cells.len() / 24).min(100);
        let sharp = rim.len().min(most * 2 / 3);
        let rest = &rim[sharp..];
        let skip = rest.len().div_ceil(most / 3).max(1);
        self.samples = rim[..sharp].iter().chain(rest.iter().step_by(skip)).map(|r| r.2).collect();
    }

    fn slot(&self, c: Cell) -> Option<usize> {
        let (x, y, z) = (c[0] - self.lo[0], c[1] - self.lo[1], c[2] - self.lo[2]);
        // What is below 0 is far too large without its sign.
        let fits = |v: i32, k: usize| (v as u32) < self.size[k] as u32;
        (fits(x, 0) && fits(y, 1) && fits(z, 2)).then(|| ((y * self.size[2] + z) * self.size[0] + x) as usize)
    }

    /// A place in the world, in the body's own grid.
    pub fn inward(&self, p: V3) -> V3 {
        self.rot.undo(p - self.pos) + self.com
    }
    pub fn outward(&self, p: V3) -> V3 {
        self.pos + self.rot.apply(p - self.com)
    }
    pub fn has(&self, p: V3) -> bool {
        (p - self.pos).len2() < self.radius * self.radius && self.solid(self.inward(p))
    }
    pub fn at(&self, p: V3) -> u8 {
        self.get(cell(self.inward(p))).0
    }

    /// How fast the part of it at `p` moves.
    pub fn moving(&self, p: V3) -> V3 {
        self.vel + self.spin.cross(p - self.pos)
    }

    pub fn push(&mut self, at: V3, j: V3) {
        self.wake();
        self.vel += j * (1.0 / self.mass);
        let turn = self.unmoved((at - self.pos).cross(j));
        self.spin = (self.spin + turn).at_most(9.0);
    }

    pub fn wake(&mut self) {
        self.asleep = false;
        self.still = 0;
    }

    /// What a twist does to its spin.
    fn unmoved(&self, twist: V3) -> V3 {
        self.rot.apply(self.inertia.apply(self.rot.undo(twist)))
    }

    /// Which stuff there is the most of.
    pub fn mostly(&self) -> u8 {
        let mut n = [0u32; KINDS];
        self.cells.iter().for_each(|c| n[c.1 as usize] += 1);
        (0..KINDS).max_by_key(|&k| n[k]).unwrap_or(0) as u8
    }

    fn resting(&self, w: &World) -> usize {
        self.samples.iter().filter(|&&s| w.solid(self.pos + self.rot.apply(s) - v3(0.0, 0.06, 0.0))).count()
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

/// What came off when something broke: the stuff, where, and how fast it goes.
pub type Crumb = (u8, V3, V3);

impl Bodies {
    pub fn add(&mut self, mut b: Body) -> u32 {
        self.next += 1;
        b.id = self.next;
        if b.root == 0 {
            b.root = b.id;
        }
        self.list.push(b);
        self.next
    }

    pub fn get(&self, id: u32) -> Option<&Body> {
        self.list.iter().find(|b| b.id == id)
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Body> {
        self.list.iter_mut().find(|b| b.id == id)
    }

    /// Wakes whatever may have rested on what changed here.
    pub fn stir(&mut self, p: V3, r: f32) {
        for b in &mut self.list {
            if (b.pos - p).len() < r + b.radius + 1.0 {
                b.wake();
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
                if (b.age + b.id) % 16 == 0 && b.resting(w) + 1 + b.held_by / 3 < b.held_by {
                    b.wake();
                }
                continue;
            }
            b.vel.y -= GRAVITY * dt;
            b.vel = b.vel.at_most(55.0);
            b.spin = (b.spin * 0.997).at_most(9.0);
        }
        let mut contacts = self.contacts(w);
        for _ in 0..ROUNDS {
            for c in &mut contacts {
                self.solve(c);
            }
        }
        // How hard each was stopped, by all that it touches taken together.
        let mut k = 0;
        while k < contacts.len() {
            let i = contacts[k].a;
            let mine = contacts[k..].iter().take_while(|c| c.a == i).count();
            let part = &mut contacts[k..k + mine];
            k += mine;
            let a = &self.list[i];
            let speed = part.iter().map(|c| c.sum).sum::<f32>() / a.mass;
            if speed < 2.2 {
                continue;
            }
            // Something large strikes in several places at once.
            part.sort_by(|a, b| b.sum.total_cmp(&a.sum));
            let mut at: Vec<V3> = Vec::new();
            for c in part.iter() {
                if at.len() < 1 + a.cells.len() / 60 && at.len() < 6 && at.iter().all(|p| (*p - c.at).len() > 4.0) {
                    at.push(c.at);
                    let on = c.b.map(|b| self.list[b].id);
                    self.impacts.push(Impact { at: c.at, n: c.n, speed, mass: a.mass, mat: a.at(c.at + c.n * 0.3), body: a.id, on, first: at.len() == 1 });
                }
            }
        }
        for b in self.list.iter_mut().filter(|b| !b.asleep) {
            b.pos += b.vel * dt;
            b.rot = b.rot.turned(b.spin * dt);
            let slow = b.vel.len2() < 0.5 && b.spin.len2() < 0.25;
            b.still = if slow { b.still + 1 } else { 0 };
            if b.still > 24 {
                b.asleep = true;
                b.held_by = b.resting(w);
                (b.vel, b.spin, b.mine) = (V3::ZERO, V3::ZERO, false);
            }
        }
        self.list.retain(|b| b.pos.y + b.radius > VOID && b.pos.x.is_finite());
    }

    /// One that has lain about for the longest, if there are too many: it is
    /// to become part of the world again.
    pub fn surplus(&self) -> Option<u32> {
        let resting = || self.list.iter().filter(|b| b.asleep);
        (resting().count() > REST).then(|| resting().min_by_key(|b| b.id).map(|b| b.id))?
    }

    fn contacts(&self, w: &World) -> Vec<Contact> {
        let mut out = Vec::new();
        for (i, b) in self.list.iter().enumerate() {
            if b.asleep {
                continue;
            }
            let from = out.len();
            for &s in &b.samples {
                let p = b.pos + b.rot.apply(s);
                if let Some((deep, n)) = w.touch(p) {
                    out.push(self.contact(i, None, p, n, deep));
                }
            }
            for (j, o) in self.list.iter().enumerate() {
                if j == i || (o.pos - b.pos).len() > o.radius + b.radius {
                    continue;
                }
                for &s in &b.samples {
                    let p = b.pos + b.rot.apply(s);
                    if (p - o.pos).len2() < o.radius * o.radius {
                        if let Some((deep, n)) = o.touch(o.inward(p)) {
                            out.push(self.contact(i, Some(j), p, o.rot.apply(n), deep));
                        }
                    }
                }
            }
            // The deepest say enough.
            let most = if b.cells.len() > 300 { 40 } else { 20 };
            if out.len() - from > most {
                out[from..].sort_by(|a, b| b.want.total_cmp(&a.want));
                out.truncate(from + most);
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
        let bounce = if hit > 5.0 { hit * 0.12 } else { 0.0 };
        Contact { a, b, at, n, want: bounce.max(((deep - 0.05) * 9.0).clamp(0.0, 4.5)), k: 1.0 / k, sum: 0.0, rub: V3::ZERO }
    }

    fn solve(&mut self, c: &mut Contact) {
        let v = self.list[c.a].moving(c.at) - c.b.map_or(V3::ZERO, |b| self.list[b].moving(c.at));
        let vn = v.dot(c.n);
        let sum = (c.sum + (c.want - vn) * c.k).max(0.0);
        let j = c.n * (sum - c.sum);
        c.sum = sum;
        let slip = v - c.n * vn;
        let rub = (c.rub - slip * (c.k * 0.7)).at_most(sum * 0.6);
        let j = j + rub - c.rub;
        c.rub = rub;
        let give = |b: &mut Body, j: V3| {
            b.vel += j * (1.0 / b.mass);
            let t = b.unmoved((c.at - b.pos).cross(j));
            b.spin += t;
        };
        give(&mut self.list[c.a], j);
        if let Some(b) = c.b {
            let b = &mut self.list[b];
            if !b.asleep {
                give(b, -j);
            } else if c.sum / b.mass > 0.8 {
                // A nudge doesn't wake it, a knock does.
                b.wake();
            }
        }
    }

    /// Takes cells away from a body, which may leave several, or none.
    pub fn cut(&mut self, id: u32, mut gone: impl FnMut(V3, u8) -> bool) -> Vec<Crumb> {
        let Some(at) = self.list.iter().position(|b| b.id == id) else { return Vec::new() };
        let b = &mut self.list[at];
        let mut off = Vec::new();
        let (pos, rot, com, vel, spin) = (b.pos, b.rot, b.com, b.vel, b.spin);
        let out = |c: [i16; 3]| pos + rot.apply(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5) - com);
        b.cells.retain(|&(c, m, _)| {
            let p = out(c);
            let gone = gone(p, m);
            if gone {
                off.push((m, p, vel + spin.cross(p - pos)));
            }
            !gone
        });
        if !off.is_empty() {
            let b = self.list.swap_remove(at);
            let parts = split(&b.cells, |_| 0);
            self.scatter(b, parts, &mut off, 0.0);
        }
        off
    }

    /// Breaks a body into about so many pieces, around where it was hit.
    pub fn shatter(&mut self, id: u32, parts: usize, hit: V3, rng: &mut Rng) -> Vec<Crumb> {
        let Some(at) = self.list.iter().position(|b| b.id == id) else { return Vec::new() };
        let b = self.list.swap_remove(at);
        let near = b.inward(hit);
        let seeds: Vec<V3> = (0..parts.max(2)).map(|k| {
            let c = b.cells[rng.int(0, b.cells.len() as i32) as usize].0;
            let p = v3(c[0] as f32, c[1] as f32, c[2] as f32);
            // More, and so smaller, pieces near the hit.
            if k % 2 == 0 { p.mix(near, 0.5) } else { p }
        }).collect();
        let pieces = split(&b.cells, |c| {
            let p = v3(c[0] as f32, c[1] as f32, c[2] as f32);
            (0..seeds.len()).min_by(|&a, &b| (seeds[a] - p).len2().total_cmp(&(seeds[b] - p).len2())).unwrap_or(0)
        });
        let mut off = Vec::new();
        self.scatter(b, pieces, &mut off, 0.8);
        off
    }

    fn scatter(&mut self, b: Body, parts: Vec<Vec<Bit>>, off: &mut Vec<Crumb>, apart: f32) {
        for part in parts {
            if part.len() < LEAST {
                off.extend(part.iter().map(|&(c, m, _)| {
                    let p = b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5));
                    (m, p, b.moving(p))
                }));
                continue;
            }
            let mut n = Body::new(part);
            n.rot = b.rot;
            n.pos = b.outward(n.com);
            n.vel = b.moving(n.pos) + (n.pos - b.pos).unit() * apart;
            n.spin = b.spin;
            n.root = b.root;
            (n.mine, n.spent) = (b.mine, b.spent);
            self.add(n);
        }
    }

    /// Makes a body part of the world again, as well as it fits.
    pub fn settle(&mut self, w: &mut World, id: u32, keep_out: impl Fn(V3) -> bool) {
        let Some(at) = self.list.iter().position(|b| b.id == id) else { return };
        let b = self.list.swap_remove(at);
        let r = b.radius.ceil() as i32;
        let mid = cell(b.pos);
        for y in -r..=r {
            for z in -r..=r {
                for x in -r..=r {
                    let c = [mid[0] + x, mid[1] + y, mid[2] + z];
                    let p = middle(c);
                    if !inside(c) || w.at(c) != AIR || keep_out(p) {
                        continue;
                    }
                    let (m, s) = b.get(cell(b.inward(p)));
                    if m != AIR {
                        // Forms only as far as it lies as it stood.
                        w.set(c, m, if b.rot.0[1].y > 0.97 && b.rot.0[0].x > 0.97 { s } else { CUBE });
                    }
                }
            }
        }
    }

    /// The first body on the way from `p`: which, and where.
    pub fn cast(&self, p: V3, d: V3, far: f32) -> Option<(u32, Hit)> {
        let mut best: Option<(u32, Hit)> = None;
        for b in &self.list {
            let to = b.pos - p;
            let along = to.dot(d);
            let far = best.as_ref().map_or(far, |b| b.1.t);
            if along + b.radius < 0.0 || along - b.radius > far || (to - d * along).len2() > b.radius * b.radius {
                continue;
            }
            // Only from where it begins, or a long way is stepped through.
            let skip = (along - b.radius).max(0.0);
            if let Some(mut h) = b.cast(b.inward(p + d * skip), b.rot.undo(d), (far - skip).max(0.0)) {
                h.t += skip;
                h.n = b.rot.apply(h.n);
                best = Some((b.id, h));
            }
        }
        best
    }

    /// Which body is at this very place.
    pub fn over(&self, p: V3) -> Option<&Body> {
        self.list.iter().find(|b| b.has(p))
    }
}

/// The parts of a heap of cells that hang together and are in the same group.
fn split(cells: &[Bit], group: impl Fn([i16; 3]) -> usize) -> Vec<Vec<Bit>> {
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for c in cells {
        for k in 0..3 {
            lo[k] = lo[k].min(c.0[k] as i32 - 1);
            hi[k] = hi[k].max(c.0[k] as i32 + 1);
        }
    }
    if cells.is_empty() {
        return Vec::new();
    }
    let size: Cell = std::array::from_fn(|k| hi[k] - lo[k] + 1);
    let slot = |c: Cell| (((c[1] - lo[1]) * size[2] + c[2] - lo[2]) * size[0] + c[0] - lo[0]) as usize;
    let mut at = vec![u32::MAX; (size[0] * size[1] * size[2]) as usize];
    for (i, c) in cells.iter().enumerate() {
        at[slot(c.0.map(|v| v as i32))] = i as u32;
    }
    let of: Vec<usize> = cells.iter().map(|c| group(c.0)).collect();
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
            let i = piece[k];
            let c = cells[i].0.map(|v| v as i32);
            k += 1;
            for d in SIDES {
                let n = at[slot([c[0] + d[0], c[1] + d[1], c[2] + d[2]])];
                if n != u32::MAX && !seen[n as usize] && of[n as usize] == of[i] {
                    seen[n as usize] = true;
                    piece.push(n as usize);
                }
            }
        }
        out.push(piece.into_iter().map(|i| cells[i]).collect());
    }
    out
}
