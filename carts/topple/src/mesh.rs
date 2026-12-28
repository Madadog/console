//! Turns cells into triangles, with the light that falls on them worked out
//! once and painted onto the corners: sun, sky, lamps, and dark corners.

use crate::art;
use crate::bodies::Body;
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
    fn on<G: Grid>(&self, g: &G, p: V3, n: V3) -> V3 {
        let p = p + n * 0.04;
        let mut sum = self.gloom;
        let face = n.dot(self.sun);
        if face > 0.0 && g.cast(p, self.sun, 48.0).is_none() {
            sum += self.shine * face;
        }
        // A few looks about, always the same ways, so that it is even.
        let (u, v) = along(n);
        let mut open = 0.0;
        for (a, b) in [(0.0, 0.0), (0.9, 0.4), (-0.4, 0.9), (-0.9, -0.4), (0.4, -0.9)] {
            let d = (n + u * a + v * b).unit();
            if g.cast(p, d, 13.0).is_none() {
                open += 0.2 * (0.72 + 0.28 * d.y);
            }
        }
        sum += self.sky * open;
        for &c in &self.lamps {
            let to = middle(c) - p;
            let l = to.len();
            if l < LAMPLIGHT && l > 0.3 {
                let k = to.dot(n) / l;
                if k > -0.2 && g.cast(p, to * (1.0 / l), (l - 0.9).max(0.0)).is_none() {
                    let near = 1.0 - l / LAMPLIGHT;
                    sum += v3(1.0, 0.72, 0.4) * (near * near * (0.35 + k * 0.65) * 1.7);
                }
            }
        }
        sum
    }
}

/// The triangles of one cell. If it has to be `quick`, nothing casts a shadow.
fn one<G: Grid>(g: &G, c: Cell, hurt: u8, light: &Light, quick: bool, out: &mut Vec<Corner>) {
    let (m, s) = g.get(c);
    let form = &forms()[s as usize];
    let stuff = of(m);
    let at = low(c);
    let tint = 0.93 + (hash(c[0], c[1], c[2]) & 0xFF) as f32 / 255.0 * 0.09;
    for f in &form.faces {
        if let Some(k) = f.side {
            let d = SIDES[k];
            let (nm, ns) = g.get([c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
            let there = forms()[ns as usize].cover[k ^ 1];
            if nm != AIR && (there == 1 || there == form.cover[k]) && (nm != GLASS || m == GLASS) {
                continue;
            }
        }
        let tile = if f.n.y > 0.3 { stuff.tiles[0] } else if f.n.y < -0.3 { stuff.tiles[2] } else { stuff.tiles[1] };
        let (left, top) = art::place(tile, hurt / 86);
        let mid = f.at.iter().fold(V3::ZERO, |s, p| s + *p) * (1.0 / f.at.len() as f32);
        let lit = if m == LAMP { v3(1.0, 1.0, 1.0) } else if quick {
            (light.gloom + light.sky * 0.45 + light.shine * (f.n.dot(light.sun).max(0.0) * 0.5)) * tint
        } else {
            light.on(g, at + mid, f.n) * tint
        };
        let (u, v) = along(f.n);
        let corner = |p: V3| {
            // Darker where other cells stand close about it.
            let mut dark = 0.0;
            for (a, b) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                if quick {
                    break;
                }
                let q = at + p + f.n * 0.3 + (u * a + v * b) * 0.3;
                if g.get(cell(q)).0 != AIR && cell(q) != c {
                    dark += 0.17;
                }
            }
            let (tu, tv) = if f.n.y.abs() > 0.5 { (p.x, p.z) } else if f.n.x.abs() > f.n.z.abs() { (p.z, 1.0 - p.y) } else { (p.x, 1.0 - p.y) };
            let inset = |k: f32| 0.03 + k * 15.94;
            let k = if m == LAMP { 1.0 } else { 1.0 - dark };
            Corner::new((at + p).arr(), left + inset(tu), top + inset(tv), pack(lit * k, 255))
        };
        let first = corner(f.at[0]);
        let mut last = corner(f.at[1]);
        for p in &f.at[2..] {
            let next = corner(*p);
            out.extend([first, last, next]);
            last = next;
        }
    }
}

/// A chunk of the world, where it is.
pub fn chunk(w: &World, k: usize, light: &Light, out: &mut Vec<Corner>) {
    out.clear();
    let (cx, cz, cy) = (k % CX * 16, k / CX % CZ * 16, k / CX / CZ * 16);
    let mid = v3(cx as f32 + 8.0, cy as f32 + 8.0, cz as f32 + 8.0);
    let mut near = light.clone();
    near.lamps.retain(|&c| (middle(c) - mid).len() < 14.0 + LAMPLIGHT);
    for y in cy..cy + 16 {
        for z in cz..cz + 16 {
            for x in cx..cx + 16 {
                let c = [x as i32, y as i32, z as i32];
                let i = index(c);
                if w.mat[i] != AIR {
                    one(w, c, w.hurt[i], &near, false, out);
                }
            }
        }
    }
}

/// The light for a body: small ones are as dark as the room they are in.
pub fn about(w: &World, b: &Body, light: &Light) -> Light {
    let mut l = Light { lamps: Vec::new(), gloom: light.gloom * 1.3, ..light.clone() };
    if b.cells.len() < 150 {
        let clear = |d: V3| w.cast(b.pos, d, 40.0).is_none() as u32 as f32;
        l.shine = l.shine * clear(l.sun);
        let ways = [V3::UP, v3(1.0, 0.7, 0.0), v3(-1.0, 0.7, 0.0), v3(0.0, 0.7, 1.0), v3(0.0, 0.7, -1.0)];
        let open = ways.iter().map(|d| clear(d.unit())).sum::<f32>() * 0.2;
        l.sky = l.sky * (0.25 + 0.75 * open);
        // Lamps near it, from all sides alike.
        for c in &light.lamps {
            let k = 1.0 - (middle(*c) - b.pos).len() / LAMPLIGHT;
            if k > 0.0 {
                l.gloom += v3(1.0, 0.72, 0.4) * (k * k * 0.5);
            }
        }
    }
    l
}

/// Some cells of a body, in its own grid, in the light that is `about` it.
pub fn body(b: &Body, which: std::ops::Range<usize>, light: &Light, quick: bool, out: &mut Vec<Corner>) {
    for &(c, _, _) in &b.cells[which] {
        one(b, c.map(|v| v as i32), 0, light, quick, out);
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
