//! Turns cells into triangles, with the light that falls on them worked out
//! once and painted onto the corners: sun, sky, lamps, and dark corners.
//!
//! Finding the light is most of the work, so each chunk has a `Skin`, which
//! remembers it for every side. When cells go or come, only what is round them is
//! made again, and the rest of the chunk is lit afresh later, some sides at a
//! time. What breaks off takes its skin along (`Peel`), so a piece looks as it
//! did in its place however often it breaks after that.

use crate::art;
use crate::bodies::{Bit, Body};
use crate::maths::*;
use crate::shapes::*;
use crate::stuff::*;
use crate::world::*;
use amigo_sdk::d3::Corner;

/// The light of the place.
#[derive(Clone)]
pub struct Light {
    /// Towards the sun, and its colour.
    pub sun: V3,
    pub shine: V3,
    pub sky: V3,
    /// What there is even where nothing else gets.
    pub gloom: V3,
    pub lamps: Vec<Cell>,
}

/// How far a lamp reaches.
pub const LAMPLIGHT: f32 = 9.0;

pub fn shade(rgb: u32, k: f32, a: u32) -> u32 {
    let ch = |s: u32| ((((rgb >> s) & 0xFF) as f32 * k) as u32).min(255);
    ch(16) << 24 | ch(8) << 16 | ch(0) << 8 | a
}

pub fn blend(a: u32, b: u32, k: f32) -> u32 {
    let ch = |s: u32| {
        let (x, y) = (((a >> s) & 0xFF) as f32, ((b >> s) & 0xFF) as f32);
        ((x + (y - x) * k) as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

pub fn rgb3(c: u32) -> V3 {
    v3((c >> 16 & 255) as f32, (c >> 8 & 255) as f32, (c & 255) as f32) * (1.0 / 255.0)
}

fn pack(c: V3, a: u32) -> u32 {
    let b = |v: f32| (v.clamp(0.0, 1.0) * 255.0) as u32;
    b(c.x) << 24 | b(c.y) << 16 | b(c.z) << 8 | a
}

/// Two directions along a face.
fn along(n: V3) -> (V3, V3) {
    let a = if n.y.abs() > 0.9 { v3(1.0, 0.0, 0.0) } else { V3::UP };
    let u = a.cross(n).unit();
    (u, n.cross(u))
}

impl Light {
    /// What falls on a face here, from everything that is far away or fixed.
    fn on(&self, g: &World, p: V3, n: V3) -> V3 {
        let p = p + n * 0.04;
        let mut sum = self.gloom;
        let face = n.dot(self.sun);
        if face > 0.0 && !g.blocked(p, self.sun, 48.0) {
            sum += self.shine * face;
        }
        // A few looks about, always the same ways, so that it is even.
        let (u, v) = along(n);
        let mut open = 0.0;
        for (a, b) in [(0.0, 0.0), (0.9, 0.4), (-0.4, 0.9), (-0.9, -0.4), (0.4, -0.9)] {
            let d = (n + u * a + v * b).unit();
            if !g.blocked(p, d, 13.0) {
                open += 0.2 * (0.72 + 0.28 * d.y);
            }
        }
        sum += self.sky * open;
        for &c in &self.lamps {
            let to = middle(c) - p;
            let l = to.len();
            if l < LAMPLIGHT && l > 0.3 {
                let k = to.dot(n) / l;
                if k > -0.2 && !g.blocked(p, to * (1.0 / l), (l - 0.9).max(0.0)) {
                    let near = 1.0 - l / LAMPLIGHT;
                    sum += v3(1.0, 0.72, 0.4) * (near * near * (0.35 + k * 0.65) * 1.7);
                }
            }
        }
        sum
    }
}

/// A side of a cell that can be seen, and the light on it.
#[derive(Clone, Copy)]
struct Side {
    c: [i16; 3],
    face: u8,
    /// How many corners its triangles have.
    n: u8,
    /// The light is only a guess, or isn't what the corners show.
    rough: bool,
    lit: V3,
}

fn small(c: Cell) -> [i16; 3] {
    c.map(|v| v as i16)
}

/// Whether nothing hides a face of a cell of stuff `m` and form `form`.
fn seen<G: Grid>(g: &G, c: Cell, m: u8, form: &Form, f: &Face) -> bool {
    let Some(k) = f.side else { return true };
    let d = SIDES[k];
    let (nm, ns) = g.get([c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
    if nm == AIR || nm == GLASS && m != GLASS {
        return true;
    }
    let there = forms()[ns as usize].cover[k ^ 1];
    there != 1 && there != form.cover[k]
}

fn centre(f: &Face) -> V3 {
    f.at.iter().fold(V3::ZERO, |s, p| s + *p) * (1.0 / f.at.len() as f32)
}

/// The triangles of a side.
fn paint<G: Grid>(g: &G, s: &Side, hurt: u8, out: &mut Vec<Corner>) {
    let c = s.c.map(|v| v as i32);
    let (m, form) = g.get(c);
    let f = &forms()[form as usize].faces[s.face as usize];
    let stuff = of(m);
    let at = low(c);
    let tint = 0.93 + (hash(c[0], c[1], c[2]) & 0xFF) as f32 / 255.0 * 0.09;
    let tile = if f.n.y > 0.3 { stuff.tiles[0] } else if f.n.y < -0.3 { stuff.tiles[2] } else { stuff.tiles[1] };
    let (left, top) = art::place(tile, hurt / 86);
    let lit = if m == LAMP { v3(1.0, 1.0, 1.0) } else { s.lit * tint };
    let (u, v) = along(f.n);
    let corner = |p: V3| {
        // Darker where other cells stand close about it.
        let mut dark = 0.0;
        if m != LAMP {
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                let q = cell(at + p + f.n * 0.3 + (u * a + v * b) * 0.3);
                if q != c && g.get(q).0 != AIR {
                    dark += 0.17;
                }
            }
        }
        let (tu, tv) = if f.n.y.abs() > 0.5 { (p.x, p.z) } else if f.n.x.abs() > f.n.z.abs() { (p.z, 1.0 - p.y) } else { (p.x, 1.0 - p.y) };
        let inset = |k: f32| 0.03 + k * 15.94;
        Corner::new((at + p).arr(), left + inset(tu), top + inset(tv), pack(lit * (1.0 - dark), 255))
    };
    let first = corner(f.at[0]);
    let mut last = corner(f.at[1]);
    for p in &f.at[2..] {
        let next = corner(*p);
        out.extend([first, last, next]);
        last = next;
    }
}

/// The triangles of a chunk, and the light on them.
#[derive(Default)]
pub struct Skin {
    pub corners: Vec<Corner>,
    /// In the order in which `corners` has them.
    sides: Vec<Side>,
    /// The next one whose light is to be looked at, and how many are.
    next: usize,
    left: usize,
}

const CHUNK: usize = 16 * 16 * 16;

/// Where a cell is in its chunk.
fn spot(c: [i16; 3]) -> usize {
    (c[1] as usize % 16 * 16 + c[2] as usize % 16) * 16 + c[0] as usize % 16
}

/// The lamps that reach into a chunk.
fn lamps_near(k: usize, light: &Light) -> Light {
    let mid = v3((k % CX * 16) as f32 + 8.0, (k / CX / CZ * 16) as f32 + 8.0, (k / CX % CZ * 16) as f32 + 8.0);
    let mut near = light.clone();
    near.lamps.retain(|&c| (middle(c) - mid).len() < 14.0 + LAMPLIGHT);
    near
}

impl Skin {
    /// Whether some of the light on it may no longer be right.
    pub fn unlit(&self) -> bool {
        self.left > 0
    }

    /// All of its light is to be looked at again.
    pub fn relight(&mut self) {
        self.left = self.sides.len();
    }

    /// Makes what is fresh in chunk `k` again. New sides are lit as long as
    /// `most` lasts, and by guess after that.
    pub fn renew(&mut self, w: &mut World, k: usize, light: &Light, most: &mut usize) {
        let from = [(k % CX * 16) as i32, (k / CX / CZ * 16) as i32, (k / CX % CZ * 16) as i32];
        let fresh = |w: &World, c: [i16; 3]| w.fresh[index(c.map(|v| v as i32))];
        // Takes out the sides of fresh cells, and closes the gaps they leave.
        let mut old: Vec<Side> = Vec::new();
        let (mut kept, mut to, mut run, mut at) = (0, 0, 0, 0);
        for i in 0..self.sides.len() {
            let s = self.sides[i];
            if fresh(w, s.c) {
                self.corners.copy_within(run..at, to);
                to += at - run;
                run = at + s.n as usize;
                old.push(s);
            } else {
                self.sides[kept] = s;
                kept += 1;
            }
            at += s.n as usize;
        }
        self.corners.copy_within(run..at, to);
        self.corners.truncate(to + at - run);
        self.sides.truncate(kept);
        // Those of one cell are next to each other.
        let mut first = vec![0u16; if old.is_empty() { 0 } else { CHUNK }];
        for (i, s) in old.iter().enumerate().rev() {
            first[spot(s.c)] = i as u16 + 1;
        }
        let near = lamps_near(k, light);
        let f = forms();
        for y in from[1]..from[1] + 16 {
            for z in from[2]..from[2] + 16 {
                let row = index([from[0], y, z]);
                if !w.fresh[row..row + 16].contains(&true) {
                    continue;
                }
                for x in 0..16 {
                    let i = row + x;
                    if !std::mem::take(&mut w.fresh[i]) || w.mat[i] == AIR {
                        continue;
                    }
                    let c = [from[0] + x as i32, y, z];
                    let (m, form) = (w.mat[i], &f[w.form[i] as usize]);
                    let was = if old.is_empty() { &[][..] } else {
                        match first[spot(small(c))] {
                            0 => &[],
                            n => &old[n as usize - 1..],
                        }
                    };
                    for (j, face) in form.faces.iter().enumerate() {
                        if !seen(w, c, m, form, face) {
                            continue;
                        }
                        let known = was.iter().take_while(|s| s.c == small(c)).find(|s| s.face == j as u8);
                        let (lit, rough) = match known {
                            Some(s) => (s.lit, s.rough),
                            None if m == LAMP => (V3::ZERO, false),
                            None if *most > 0 => {
                                *most -= 1;
                                (near.on(w, low(c) + centre(face), face.n), false)
                            }
                            None => (light.guess(), true),
                        };
                        let side = Side { c: small(c), face: j as u8, n: (face.at.len() as u8 - 2) * 3, rough, lit };
                        paint(w, &side, w.hurt[i], &mut self.corners);
                        self.sides.push(side);
                    }
                }
            }
        }
        self.next = if self.next < self.sides.len() { self.next } else { 0 };
        self.left = self.left.min(self.sides.len());
    }

    /// Looks at the light on as many sides as `most` allows, and shows what is
    /// new when it has been round. True if anything is.
    pub fn light(&mut self, w: &World, k: usize, light: &Light, most: &mut usize) -> bool {
        let near = lamps_near(k, light);
        while self.left > 0 && *most > 0 {
            *most -= 1;
            self.left -= 1;
            let s = &mut self.sides[self.next];
            let c = s.c.map(|v| v as i32);
            let (m, form) = w.get(c);
            if m != LAMP {
                let f = &forms()[form as usize].faces[s.face as usize];
                let lit = near.on(w, low(c) + centre(f), f.n);
                let off = lit - s.lit;
                s.rough |= off.x.abs().max(off.y.abs()).max(off.z.abs()) > 0.004;
                s.lit = lit;
            }
            self.next += 1;
            if self.next == self.sides.len() {
                self.next = 0;
                return self.show(w);
            }
        }
        self.left == 0 && self.show(w)
    }

    /// Paints the sides whose light is new.
    fn show(&mut self, w: &World) -> bool {
        let mut any = false;
        let mut at = 0;
        let mut new = Vec::new();
        for s in &mut self.sides {
            let n = s.n as usize;
            if std::mem::take(&mut s.rough) {
                new.clear();
                paint(w, s, w.hurt[index(s.c.map(|v| v as i32))], &mut new);
                self.corners[at..at + n].copy_from_slice(&new);
                any = true;
            }
            at += n;
        }
        any
    }
}

impl Light {
    /// What a side may look like that nobody has looked at yet.
    fn guess(&self) -> V3 {
        self.gloom + self.sky * 0.4
    }
}

/// What the outside of a piece looked like when it broke off. All that comes of
/// it, however small, is covered with this.
pub struct Peel {
    lo: Cell,
    size: Cell,
    /// For each cell, where its sides begin in `sides`, counted from 1.
    first: Vec<u32>,
    sides: Vec<(Side, u32)>,
    corners: Vec<Corner>,
}

impl Peel {
    /// Of all these cells, from the skins of the chunks as they were before.
    pub fn new<'a>(cells: impl Iterator<Item = &'a Bit> + Clone, skins: &[Skin]) -> Peel {
        let (mut lo, mut hi) = ([i32::MAX; 3], [i32::MIN; 3]);
        for b in cells.clone() {
            for k in 0..3 {
                lo[k] = lo[k].min(b.0[k] as i32);
                hi[k] = hi[k].max(b.0[k] as i32);
            }
        }
        let size: Cell = std::array::from_fn(|k| (hi[k] - lo[k] + 1).max(0));
        let mut p = Peel { lo, size, first: vec![0; (size[0] * size[1] * size[2]) as usize], sides: Vec::new(), corners: Vec::new() };
        // Which cells are meant, and then where their sides are.
        const MEANT: u32 = u32::MAX;
        for b in cells {
            if let Some(i) = p.slot(b.0) {
                p.first[i] = MEANT;
            }
        }
        for (k, skin) in skins.iter().enumerate() {
            let at = [(k % CX * 16) as i32, (k / CX / CZ * 16) as i32, (k / CX % CZ * 16) as i32];
            if (0..3).any(|a| at[a] > hi[a] || at[a] + 15 < lo[a]) {
                continue;
            }
            let mut at = 0;
            for s in &skin.sides {
                let n = s.n as usize;
                if let Some(i) = p.slot(s.c).filter(|&i| p.first[i] != 0) {
                    if p.first[i] == MEANT {
                        p.first[i] = p.sides.len() as u32 + 1;
                    }
                    p.sides.push((*s, p.corners.len() as u32));
                    p.corners.extend_from_slice(&skin.corners[at..at + n]);
                }
                at += n;
            }
        }
        p.first.iter_mut().filter(|f| **f == MEANT).for_each(|f| *f = 0);
        p
    }

    fn slot(&self, c: [i16; 3]) -> Option<usize> {
        let d: Cell = std::array::from_fn(|k| c[k] as i32 - self.lo[k]);
        (0..3).all(|k| (d[k] as u32) < self.size[k] as u32).then(|| ((d[1] * self.size[2] + d[2]) * self.size[0] + d[0]) as usize)
    }

    fn of(&self, c: [i16; 3]) -> &[(Side, u32)] {
        let from = self.slot(c).map_or(0, |i| self.first[i] as usize);
        if from == 0 {
            return &[];
        }
        let rest = &self.sides[from - 1..];
        &rest[..rest.iter().take_while(|s| s.0.c == c).count()]
    }

    /// The light on a side that was hidden: as on others of the same cell, or
    /// else of those next to it.
    fn beside(&self, c: [i16; 3], light: &Light) -> V3 {
        let (mut sum, mut n) = (V3::ZERO, 0.0);
        let mut add = |c| self.of(c).iter().for_each(|s| {
            sum += s.0.lit;
            n += 1.0;
        });
        add(c);
        for d in SIDES {
            add([c[0] + d[0] as i16, c[1] + d[1] as i16, c[2] + d[2] as i16]);
        }
        if n > 0.0 { sum * (1.0 / n) } else { light.guess() }
    }

    /// The triangles of a body, in its own grid.
    pub fn cover(&self, b: &Body, light: &Light) -> Vec<Corner> {
        let mut out = Vec::new();
        for &(c, m, form) in &b.cells {
            let at = c.map(|v| v as i32);
            let form = &forms()[form as usize];
            let known = self.of(c);
            let mut new = None;
            for (j, f) in form.faces.iter().enumerate() {
                if !seen(b, at, m, form, f) {
                    continue;
                }
                if let Some((s, from)) = known.iter().find(|s| s.0.face == j as u8) {
                    out.extend_from_slice(&self.corners[*from as usize..][..s.n as usize]);
                    continue;
                }
                let lit = *new.get_or_insert_with(|| self.beside(c, light));
                paint(b, &Side { c, face: j as u8, n: 0, rough: false, lit }, 0, &mut out);
            }
        }
        out
    }
}

/// Where something small stands, and how it is turned.
#[derive(Clone, Copy)]
pub struct Stand {
    pub at: V3,
    pub turn: M3,
}

impl Stand {
    pub fn facing(at: V3, yaw: f32) -> Stand {
        let (s, c) = yaw.sin_cos();
        // Its own -z is ahead, as an eye has it.
        Stand { at, turn: M3([v3(c, 0.0, s), V3::UP, v3(-s, 0.0, c)]) }
    }
    pub fn go(&self, p: V3) -> V3 {
        self.at + self.turn.apply(p)
    }
    /// A part of it that hangs at `p` and swings to the front by `a`.
    pub fn joint(&self, p: V3, a: f32) -> Stand {
        let (s, c) = a.sin_cos();
        Stand { at: self.go(p), turn: self.turn.then_first(&M3([v3(1.0, 0.0, 0.0), v3(0.0, c, s), v3(0.0, -s, c)])) }
    }
    /// The same, swung to the side.
    pub fn tilt(&self, p: V3, a: f32) -> Stand {
        let (s, c) = a.sin_cos();
        Stand { at: self.go(p), turn: self.turn.then_first(&M3([v3(c, s, 0.0), v3(-s, c, 0.0), v3(0.0, 0.0, 1.0)])) }
    }
}

/// A box from `lo` to `hi`, with a picture on each side: `front` on the one
/// it looks ahead with.
pub fn boxed(out: &mut Vec<Corner>, s: &Stand, lo: V3, hi: V3, tile: Tile, front: Tile, tint: V3) {
    const FACES: [[usize; 4]; 6] = [[1, 3, 7, 5], [0, 4, 6, 2], [2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [0, 2, 3, 1]];
    let p: [V3; 8] = std::array::from_fn(|i| s.go(v3(if i & 1 == 0 { lo.x } else { hi.x }, if i & 2 == 0 { lo.y } else { hi.y }, if i & 4 == 0 { lo.z } else { hi.z })));
    for (k, f) in FACES.iter().enumerate() {
        let n = s.turn.apply(low(SIDES[k]));
        let lit = 0.62 + 0.3 * n.y.max(-0.6) + 0.14 * n.x.abs();
        let (l, t) = art::place(if k == 5 { front } else { tile }, 0);
        let uv: [(f32, f32); 4] = match k {
            0 | 3 => [(15.9, 15.9), (15.9, 0.1), (0.1, 0.1), (0.1, 15.9)],
            5 => [(15.9, 15.9), (15.9, 0.1), (0.1, 0.1), (0.1, 15.9)],
            _ => [(0.1, 15.9), (15.9, 15.9), (15.9, 0.1), (0.1, 0.1)],
        };
        let c = pack(tint * lit, 255);
        let q: [Corner; 4] = std::array::from_fn(|i| Corner::new(p[f[i]].arr(), l + uv[i].0, t + uv[i].1, c));
        out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    }
}
