//! Pieces that came loose: rigid bodies made of cells.
//!
//! A body keeps its cells as they were in the world. What it touches is found
//! with points on its rim, which are pushed out of whatever they are in. The
//! pushes of a tick are worked out together, over a few rounds, with friction.
//! One that has come to rest is written back into the world (`settle`), so sand
//! lies on it, water stands behind it, and it burns like any other wall.

use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

pub const GRAVITY: f32 = 110.0;
/// What is smaller is only crumbs.
pub const LEAST: usize = 14;
const ROUNDS: usize = 8;
/// Ticks of lying still before it goes back into the world.
const LIES: u32 = 40;

pub type Bit = ([i16; 3], Mat);

pub struct Body {
    pub id: u32,
    pub cells: Vec<Bit>,
    lo: Cell,
    size: Cell,
    grid: Vec<Mat>,
    /// The colours of its cells, in the order of `grid`, for what was somebody.
    pub ink: Option<Vec<u32>>,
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
    pub still: u32,
    pub age: u32,
    /// Ticks until it can hurt the player: whoever touched it isn't hurt by it.
    pub met: u32,
    /// The player had a hand in it.
    pub mine: bool,
    /// Whoever it hit, so that each is hit once.
    pub struck: Vec<u32>,
    /// Does more harm than others: thrown by somebody.
    pub thrown: f32,
    /// In somebody's hands.
    pub held: bool,
    /// What it does to the first foe it hits, thrown as a weapon.
    pub hurl: f32,
    /// Parts of one doll, or of one chain, have the same number, and are not in
    /// each other's way. 0 for what is on its own.
    pub doll: u32,
    /// Of somebody who gets up again: nothing cuts it.
    pub live: bool,
}

/// Holds two bodies together at a point, or one to the world.
#[derive(Clone)]
pub struct Hinge {
    pub a: Option<u32>,
    pub b: u32,
    /// The point in the grid of each, or in the world.
    pub pa: V3,
    pub pb: V3,
    /// How `b` is turned at rest, seen from `a`, and how far it may turn from that.
    pub rest: M3,
    pub bend: f32,
    /// Ticks for which it has been torn at.
    pub worn: u32,
}

/// How far a hinge comes apart before it gives, in cells, and for how many ticks.
const GAP: f32 = 4.0;
const WORN: u32 = 6;

struct Joint {
    a: Option<usize>,
    b: usize,
    ra: V3,
    rb: V3,
    /// What a push does to the speeds at the point, undone.
    k: M3,
    want: V3,
    /// Turned further than it may: about which axis, and how fast it should turn back.
    over: Option<(V3, f32, f32)>,
}

/// A body hit something: the change of speed says how hard.
#[derive(Clone, Copy, Debug)]
pub struct Impact {
    pub at: V3,
    pub n: V3,
    pub speed: f32,
    pub mass: f32,
    pub mat: Mat,
    pub body: u32,
}

impl Grid for Body {
    fn get(&self, c: Cell) -> Mat {
        self.slot(c).map_or(AIR, |i| self.grid[i])
    }
}

impl Body {
    pub fn new(cells: Vec<Bit>) -> Body {
        let mut b = Body {
            id: 0,
            cells,
            lo: [0; 3],
            size: [0; 3],
            grid: Vec::new(),
            ink: None,
            com: V3::ZERO,
            pos: V3::ZERO,
            rot: M3::ONE,
            vel: V3::ZERO,
            spin: V3::ZERO,
            mass: 0.0,
            inertia: M3::ONE,
            samples: Vec::new(),
            radius: 0.0,
            still: 0,
            age: 0,
            met: 0,
            mine: false,
            struck: Vec::new(),
            thrown: 1.0,
            held: false,
            hurl: 0.0,
            doll: 0,
            live: false,
        };
        b.weigh();
        b
    }

    /// A body where these cells of the world were.
    pub fn from_world(piece: &[(Cell, Mat)]) -> Body {
        let mut b = Body::new(piece.iter().map(|&(c, m)| (c.map(|v| v as i16), m)).collect());
        b.pos = b.com;
        b
    }

    /// The same with a colour for each cell.
    pub fn inked(cells: Vec<Bit>, ink: &[u32]) -> Body {
        let mut b = Body::new(cells);
        let mut all = vec![0; b.grid.len()];
        for (k, c) in b.cells.iter().enumerate() {
            if let Some(i) = b.slot(c.0.map(|v| v as i32)) {
                all[i] = ink[k];
            }
        }
        b.ink = Some(all);
        b
    }

    pub fn bounds(&self) -> (Cell, Cell) {
        (self.lo, self.size)
    }
    pub fn ink_at(&self, c: Cell) -> u32 {
        self.ink.as_ref().and_then(|k| self.slot(c).map(|i| k[i])).unwrap_or(0)
    }

    fn weigh(&mut self) {
        let mid = |c: [i16; 3]| v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5);
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        let mut sum = V3::ZERO;
        for &(c, m) in &self.cells {
            for k in 0..3 {
                lo[k] = lo[k].min(c[k] as i32);
                hi[k] = hi[k].max(c[k] as i32);
            }
            let k = info(m).density.max(0.1);
            sum += mid(c) * k;
            self.mass += k;
        }
        self.com = sum * (1.0 / self.mass);
        self.lo = lo;
        self.size = std::array::from_fn(|k| hi[k] - lo[k] + 1);
        self.grid = vec![AIR; (self.size[0] * self.size[1] * self.size[2]) as usize];
        for k in 0..self.cells.len() {
            let (c, m) = self.cells[k];
            if let Some(i) = self.slot(c.map(|v| v as i32)) {
                self.grid[i] = m;
            }
        }
        let mut t = [[0.0f32; 3]; 3];
        let mut rim: Vec<(usize, u32, V3)> = Vec::new();
        for &(c, m) in &self.cells {
            let r = mid(c) - self.com;
            let k = info(m).density.max(0.1);
            let a = r.arr();
            for i in 0..3 {
                for j in 0..3 {
                    t[i][j] += k * (if i == j { r.len2() + 1.0 / 6.0 } else { 0.0 } - a[i] * a[j]);
                }
            }
            self.radius = self.radius.max(r.len() + 0.87);
            let (mut open, mut out) = (0, V3::ZERO);
            for d in SIDES {
                if self.get(std::array::from_fn(|k| c[k] as i32 + d[k])) == AIR {
                    open += 1;
                    out += low(d);
                }
            }
            if open > 0 {
                // Towards the open: a corner, an edge, or the middle of a side.
                rim.push((open, hash(c[0] as i32, c[1] as i32, c[2] as i32), r + out * 0.48));
            }
        }
        let col = |j: usize| v3(t[0][j], t[1][j], t[2][j]);
        self.inertia = M3([col(0), col(1), col(2)]).inverse().unwrap_or(M3::ONE);
        rim.sort_by_key(|r| (std::cmp::Reverse(r.0), r.1));
        // The corners, and an even choice of the rest.
        let most = 44 + (self.cells.len() / 120).min(90);
        let sharp = rim.iter().filter(|r| r.0 > 2).count().min(most / 2);
        let rest = &rim[sharp..];
        let skip = rest.len().div_ceil(most / 2).max(1);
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
    /// How fast the part of it at `p` moves.
    pub fn moving(&self, p: V3) -> V3 {
        self.vel + self.spin.cross(p - self.pos)
    }
    pub fn push(&mut self, at: V3, j: V3) {
        self.still = 0;
        self.vel += j * (1.0 / self.mass);
        let turn = self.unmoved((at - self.pos).cross(j));
        self.spin = (self.spin + turn).at_most(12.0);
    }
    /// What a twist does to its spin.
    fn unmoved(&self, twist: V3) -> V3 {
        self.rot.apply(self.inertia.apply(self.rot.undo(twist)))
    }
    /// Whether it is so little that it is in nobody's way.
    pub fn slight(&self) -> bool {
        self.cells.len() < 150
    }
    /// Which stuff there is the most of.
    pub fn mostly(&self) -> Mat {
        let mut n = [0u32; KINDS];
        self.cells.iter().for_each(|c| n[c.1 as usize] += 1);
        (0..KINDS).max_by_key(|&k| n[k]).unwrap_or(0) as Mat
    }
    /// Whether any of it is inside a ball.
    pub fn near(&self, p: V3, r: f32) -> bool {
        (self.pos - p).len() < r + self.radius
    }
}

#[derive(Default)]
pub struct Bodies {
    pub list: Vec<Body>,
    next: u32,
    /// How much of their weight things have lost, 0 to 1.
    pub ease: f32,
    pub impacts: Vec<Impact>,
    pub hinges: Vec<Hinge>,
    dolls: u32,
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
    /// A number for a new doll.
    pub fn doll(&mut self) -> u32 {
        self.dolls += 1;
        self.dolls
    }

    pub fn add(&mut self, mut b: Body) -> u32 {
        self.next += 1;
        b.id = self.next;
        self.list.push(b);
        self.next
    }
    pub fn get_mut(&mut self, id: u32) -> Option<&mut Body> {
        self.list.iter_mut().find(|b| b.id == id)
    }
    pub fn get(&self, id: u32) -> Option<&Body> {
        self.list.iter().find(|b| b.id == id)
    }

    pub fn step(&mut self, w: &Cells, dt: f32) {
        self.impacts.clear();
        // What is held goes where the hands go.
        let held: Vec<Body> = if self.list.iter().any(|b| b.held) {
            let (held, free) = std::mem::take(&mut self.list).into_iter().partition(|b| b.held);
            self.list = free;
            held
        } else {
            Vec::new()
        };
        for b in &mut self.list {
            b.age += 1;
            b.met = b.met.saturating_sub(1);
            b.vel.y -= GRAVITY * (1.0 - self.ease) * dt;
            // Water carries what is lighter, and slows down everything.
            let few = b.samples.len().div_ceil(12);
            let (mut wet, mut n) = (0.0, 0.0);
            for s in b.samples.iter().step_by(few) {
                n += 1.0;
                wet += is(w.get(cell(b.pos + b.rot.apply(*s))), F_LIQUID) as u32 as f32;
            }
            if wet > 0.0 {
                let share = wet / n;
                let dense = b.mass / b.cells.len() as f32;
                b.vel.y += GRAVITY * (1.0 - self.ease) * dt * share / dense.max(0.35);
                let drag = 1.0 - 0.06 * share;
                b.vel = b.vel * drag;
                b.spin = b.spin * drag;
            }
            if b.doll != 0 {
                // A chain that nobody holds soon hangs still.
                b.vel = b.vel * if b.ink.is_none() && b.met == 0 { 0.98 } else { 0.996 };
                b.spin = b.spin * 0.975;
            }
            b.vel = b.vel.at_most(230.0);
            b.spin = (b.spin * 0.995).at_most(12.0);
        }
        let joints = self.joints(w, dt);
        let mut contacts = self.contacts(w);
        for _ in 0..ROUNDS {
            for c in &mut contacts {
                self.solve(c);
            }
            for j in &joints {
                self.pull(j);
            }
        }
        // How hard each was stopped, by all that it touches taken together.
        let mut k = 0;
        while k < contacts.len() {
            let i = contacts[k].a;
            let mine = contacts[k..].iter().take_while(|c| c.a == i).count();
            let part = &contacts[k..k + mine];
            k += mine;
            let a = &self.list[i];
            let speed = part.iter().map(|c| c.sum).sum::<f32>() / a.mass;
            if speed < 20.0 {
                continue;
            }
            if let Some(c) = part.iter().max_by(|a, b| a.sum.total_cmp(&b.sum)) {
                self.impacts.push(Impact { at: c.at, n: c.n, speed, mass: a.mass, mat: a.mostly(), body: a.id });
            }
        }
        for b in &mut self.list {
            b.pos += b.vel * dt;
            b.rot = b.rot.turned(b.spin * dt);
            // The longer it goes on, the less one asks for.
            let ease = 1.0 + (b.age / 240) as f32;
            let slow = b.vel.len2() < 20.0 * ease.min(4.0) && b.spin.len2() < 0.35 * ease;
            b.still = if slow { b.still + 1 } else { b.still.saturating_sub(3) };
        }
        // Limbs and splinters that never quite come to rest are not kept.
        let kept = |b: &Body| b.live || b.doll != 0 && b.ink.is_none() || b.age < if b.ink.is_some() { 1500 } else if b.slight() { 2400 } else { u32::MAX };
        self.list.retain(|b| b.pos.y + b.radius > -30.0 && b.pos.y < NY as f32 + 20.0 && b.pos.x.is_finite() && kept(b));
        self.list.extend(held);
    }

    fn contacts(&self, w: &Cells) -> Vec<Contact> {
        let mut out = Vec::new();
        for (i, b) in self.list.iter().enumerate() {
            let from = out.len();
            for &s in &b.samples {
                let p = b.pos + b.rot.apply(s);
                if let Some((deep, n)) = w.touch(p) {
                    out.push(self.contact(i, None, p, n, deep));
                }
            }
            for (j, o) in self.list.iter().enumerate() {
                if j == i || b.doll != 0 && (o.doll == b.doll || b.ink.is_some() && o.ink.is_some()) || (o.pos - b.pos).len() > o.radius + b.radius {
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
            let most = if b.cells.len() > 900 { 36 } else { 18 };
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
        let k = give(a) + b.map_or(0.0, give);
        let v = self.list[a].moving(at) - b.map_or(V3::ZERO, |b| self.list[b].moving(at));
        let hit = -v.dot(n);
        let bounce = if hit > 35.0 { hit * 0.16 } else { 0.0 };
        Contact { a, b, at, n, want: bounce.max(((deep - 0.25) * 9.0).clamp(0.0, 30.0)), k: 1.0 / k, sum: 0.0, rub: V3::ZERO }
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
            give(&mut self.list[b], -j);
        }
    }

    /// Takes cells away from a body, which may leave several, or none.
    pub fn cut(&mut self, id: u32, mut gone: impl FnMut(V3, Mat) -> bool) -> Vec<Crumb> {
        let Some(at) = self.list.iter().position(|b| b.id == id) else { return Vec::new() };
        let b = &self.list[at];
        if b.live {
            return Vec::new();
        }
        let mut off = Vec::new();
        let left: Vec<Bit> = b.cells.iter().copied().filter(|&(c, m)| {
            let p = b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5));
            let gone = gone(p, m);
            if gone {
                off.push((m, p, b.moving(p)));
            }
            !gone
        }).collect();
        if !off.is_empty() {
            let b = self.list.swap_remove(at);
            let parts = split(&left, |_| 0);
            self.scatter(b, parts, &mut off, 0.0);
        }
        off
    }

    /// Breaks a body into about so many pieces, around where it was hit.
    pub fn shatter(&mut self, id: u32, parts: usize, hit: V3, rng: &mut Rng) -> Vec<Crumb> {
        let Some(at) = self.list.iter().position(|b| b.id == id) else { return Vec::new() };
        if self.list[at].live {
            return Vec::new();
        }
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
        self.scatter(b, pieces, &mut off, 9.0);
        off
    }

    fn scatter(&mut self, b: Body, parts: Vec<Vec<Bit>>, off: &mut Vec<Crumb>, apart: f32) {
        let old = self.list.len();
        for part in parts {
            if part.len() < LEAST {
                off.extend(part.iter().map(|&(c, m)| {
                    let p = b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5));
                    (m, p, b.moving(p))
                }));
                continue;
            }
            let mut n = if b.ink.is_some() {
                let ink: Vec<u32> = part.iter().map(|c| b.ink_at(c.0.map(|v| v as i32))).collect();
                Body::inked(part, &ink)
            } else {
                Body::new(part)
            };
            n.rot = b.rot;
            n.pos = b.outward(n.com);
            n.vel = b.moving(n.pos) + (n.pos - b.pos).unit() * apart;
            n.spin = b.spin;
            (n.mine, n.met, n.thrown) = (b.mine, b.met, b.thrown);
            n.struck = b.struck.clone();
            n.doll = b.doll;
            self.add(n);
        }
        // Its hinges go to whichever piece they are on.
        let new = &self.list[old..];
        let on = |p: V3| new.iter().find(|n| {
            let c = cell(p);
            (-1..=1).any(|x| (-1..=1).any(|y| (-1..=1).any(|z| n.get([c[0] + x, c[1] + y, c[2] + z]) != AIR)))
        }).map(|n| n.id);
        self.hinges.retain_mut(|h| {
            if h.b == b.id {
                let Some(id) = on(h.pb) else { return false };
                h.b = id;
            }
            if h.a == Some(b.id) {
                let Some(id) = on(h.pa) else { return false };
                h.a = Some(id);
            }
            true
        });
    }

    /// Everything that hangs together with a body, itself first.
    pub fn linked(&self, id: u32) -> Vec<u32> {
        let mut all = vec![id];
        let mut k = 0;
        while k < all.len() {
            for h in &self.hinges {
                let o = if h.b == all[k] { h.a } else if h.a == Some(all[k]) { Some(h.b) } else { None };
                if let Some(o) = o.filter(|o| !all.contains(o)) {
                    all.push(o);
                }
            }
            k += 1;
        }
        all
    }

    /// Those that have lain still for long enough to be part of the world again:
    /// one, and all that it hangs together with.
    pub fn resting(&self) -> Vec<u32> {
        for b in self.list.iter().filter(|b| b.still > LIES && !b.live) {
            if b.doll == 0 {
                return vec![b.id];
            }
            let all = self.linked(b.id);
            if all.iter().all(|&id| self.get(id).is_none_or(|b| b.still > if b.ink.is_none() && (b.pos - b.com).len() > 2.2 && all.len() > 1 { 9 * LIES } else { LIES })) {
                return all;
            }
        }
        Vec::new()
    }

    /// The hinges as they are now. Those that hold nothing any more, or were
    /// torn at for too long, are gone.
    fn joints(&mut self, w: &Cells, dt: f32) -> Vec<Joint> {
        if self.hinges.is_empty() {
            return Vec::new();
        }
        let mut out = Vec::with_capacity(self.hinges.len());
        let list = &self.list;
        self.hinges.retain_mut(|h| {
            let find = |id: u32| list.iter().position(|b| b.id == id);
            let Some(b) = find(h.b) else { return false };
            let a = match h.a {
                Some(id) => match find(id) {
                    Some(a) => Some(a),
                    None => return false,
                },
                None if !w.solid(h.pa + V3::UP * 0.5) => return false,
                None => None,
            };
            let (at, pb) = (a.map_or(h.pa, |a| list[a].outward(h.pa)), list[b].outward(h.pb));
            let gap = pb - at;
            h.worn = if gap.len() > GAP { h.worn + 1 } else { 0 };
            if h.worn > WORN && !list[b].live {
                return false;
            }
            let (ra, rb) = (a.map_or(V3::ZERO, |a| at - list[a].pos), pb - list[b].pos);
            let col = |e: V3| {
                let give = |b: &Body, r: V3| e * (1.0 / b.mass) + b.unmoved(r.cross(e)).cross(r);
                give(&list[b], rb) + a.map_or(V3::ZERO, |a| give(&list[a], ra))
            };
            let k = M3([col(v3(1.0, 0.0, 0.0)), col(V3::UP), col(v3(0.0, 0.0, 1.0))]).inverse().unwrap_or(M3([V3::ZERO; 3]));
            let mut over = None;
            if let Some(a) = a.filter(|_| h.bend < 3.0) {
                let (a, b) = (&list[a], &list[b]);
                let r = a.rot.transposed().then_first(&b.rot).then_first(&h.rest.transposed()).0;
                let turn = ((r[0].x + r[1].y + r[2].z - 1.0) * 0.5).clamp(-1.0, 1.0).acos();
                if turn > h.bend {
                    let axis = a.rot.apply(v3(r[1].z - r[2].y, r[2].x - r[0].z, r[0].y - r[1].x).unit());
                    let give = axis.dot(a.unmoved(axis)) + axis.dot(b.unmoved(axis));
                    if give > 0.0 {
                        over = Some((axis, ((turn - h.bend) * 6.0).min(5.0), 1.0 / give));
                    }
                }
            }
            out.push(Joint { a, b, ra, rb, k, want: (gap * (-0.25 / dt)).at_most(90.0), over });
            true
        });
        out
    }

    fn pull(&mut self, j: &Joint) {
        let at = |b: &Body, r: V3| b.vel + b.spin.cross(r);
        let v = at(&self.list[j.b], j.rb) - j.a.map_or(V3::ZERO, |a| at(&self.list[a], j.ra));
        let p = j.k.apply(j.want - v);
        let give = |b: &mut Body, r: V3, p: V3| {
            b.vel += p * (1.0 / b.mass);
            let t = b.unmoved(r.cross(p));
            b.spin += t;
        };
        give(&mut self.list[j.b], j.rb, p);
        if let Some(a) = j.a {
            give(&mut self.list[a], j.ra, -p);
        }
        if let (Some((axis, back, k)), Some(a)) = (j.over, j.a) {
            let w = (self.list[j.b].spin - self.list[a].spin).dot(axis);
            if w > -back {
                let twist = axis * ((-back - w) * k);
                let t = self.list[j.b].unmoved(twist);
                self.list[j.b].spin += t;
                let t = self.list[a].unmoved(twist);
                self.list[a].spin -= t;
            }
        }
    }

    /// Writes a body into the world, as well as it fits.
    pub fn settle(&mut self, w: &mut Cells, id: u32) {
        let Some(at) = self.list.iter().position(|b| b.id == id) else { return };
        let b = self.list.swap_remove(at);
        self.hinges.retain(|h| h.b != id && h.a != Some(id));
        // What came to rest where it was goes back just as it was.
        // A chain may have turned about itself, which nobody can tell.
        let off = b.pos - b.com;
        let same = if b.doll != 0 && b.ink.is_none() { off.len() < 2.5 && b.rot.0[1].y > 0.98 } else { off.len() < 1.2 && b.rot.0[1].y > 0.996 && b.rot.0[0].x > 0.99 };
        if same {
            for &(c, m) in &b.cells {
                let c = c.map(|v| v as i32);
                if inside(c) && !is(w.mat[index(c)], F_SOLID) {
                    w.set(c, m);
                }
            }
            return;
        }
        let r = b.radius.ceil() as i32;
        let mid = cell(b.pos);
        for y in -r..=r {
            for z in -r..=r {
                for x in -r..=r {
                    let c = [mid[0] + x, mid[1] + y, mid[2] + z];
                    if !inside(c) || is(w.mat[index(c)], F_SOLID) {
                        continue;
                    }
                    let m = b.get(cell(b.inward(middle(c))));
                    if m != AIR {
                        w.set(c, m);
                    }
                }
            }
        }
    }

    /// The first body on the way from `p`: which, and where.
    pub fn cast(&self, p: V3, d: V3, far: f32) -> Option<(u32, Hit)> {
        let mut best: Option<(u32, Hit)> = None;
        for b in self.list.iter().filter(|b| !b.held) {
            let to = b.pos - p;
            let along = to.dot(d);
            let far = best.as_ref().map_or(far, |b| b.1.t);
            if along + b.radius < 0.0 || along - b.radius > far || (to - d * along).len2() > b.radius * b.radius {
                continue;
            }
            // Only from where it begins, or a long way is stepped through.
            let skip = (along - b.radius).max(0.0);
            if let Some(mut h) = b.cast(b.inward(p + d * skip), b.rot.undo(d), (far - skip).clamp(0.0, b.radius * 2.0)) {
                h.t += skip;
                h.n = b.rot.apply(h.n);
                best = Some((b.id, h));
            }
        }
        best
    }
}

/// The parts of a heap of cells that hang together and are in the same part.
fn split(cells: &[Bit], part: impl Fn([i16; 3]) -> usize) -> Vec<Vec<Bit>> {
    if cells.is_empty() {
        return Vec::new();
    }
    let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
    for c in cells {
        for k in 0..3 {
            lo[k] = lo[k].min(c.0[k] as i32 - 1);
            hi[k] = hi[k].max(c.0[k] as i32 + 1);
        }
    }
    let size: Cell = std::array::from_fn(|k| hi[k] - lo[k] + 1);
    let slot = |c: Cell| (((c[1] - lo[1]) * size[2] + c[2] - lo[2]) * size[0] + c[0] - lo[0]) as usize;
    let mut at = vec![u32::MAX; (size[0] * size[1] * size[2]) as usize];
    for (i, c) in cells.iter().enumerate() {
        at[slot(c.0.map(|v| v as i32))] = i as u32;
    }
    let of: Vec<usize> = cells.iter().map(|c| part(c.0)).collect();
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
