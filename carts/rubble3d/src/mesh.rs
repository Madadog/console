//! Turns cells into triangles. Sides that lie in one plane and are of one stuff
//! become one, up to 8 cells wide: every cell still shows, since a picture has
//! one texel for each. `light.rs` says how bright their corners are.

use crate::bodies::Body;
use crate::cells::*;
use crate::light::*;
use crate::maths::*;
use crate::stuff::*;
use amigo_sdk::d3::Corner;

/// Pictures are 32 texels to a side, 16 to a row of the atlas.
pub const TILE: usize = 32;
/// Sides are cut here, so that light bends round things.
const CUT: usize = 8;

/// How bright each side is: `+x -x +y -y +z -z`.
const SHADE: [f32; 6] = [0.84, 0.76, 1.0, 0.6, 0.9, 0.7];

/// Where a picture begins in the atlas. Most stuff looks different on top.
pub fn tile(m: Mat, side: usize) -> (f32, f32) {
    let k = m as usize * 2 + (side == 2 || side == 3) as usize;
    ((k % 16 * TILE) as f32, (k / 16 * TILE) as f32)
}

/// Goes through the sides of a box of cells and joins what can be joined.
/// `at` is what is where (0 for nothing), `shows` whether the first is seen past
/// the second. Hands over the side, the lowest cell, its size along the two
/// other axes, and what it is.
fn join<T: Copy + PartialEq + Default>(size: [usize; 3], at: impl Fn(i32, i32, i32) -> T, shows: impl Fn(T, T) -> bool, start: Cell, mut out: impl FnMut(usize, Cell, [usize; 2], T)) {
    let none = T::default();
    let mut mask: Vec<T> = Vec::new();
    for side in 0..6 {
        let axis = side / 2;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let (nu, nv) = (size[u], size[v]);
        let d = SIDES[side];
        for a in 0..size[axis] {
            mask.clear();
            mask.resize(nu * nv, none);
            let mut any = false;
            for j in 0..nv {
                for i in 0..nu {
                    let mut c = [0i32; 3];
                    (c[axis], c[u], c[v]) = (a as i32, i as i32, j as i32);
                    let m = at(c[0], c[1], c[2]);
                    if m != none && shows(m, at(c[0] + d[0], c[1] + d[1], c[2] + d[2])) {
                        mask[j * nu + i] = m;
                        any = true;
                    }
                }
            }
            if !any {
                continue;
            }
            for j in 0..nv {
                let mut i = 0;
                while i < nu {
                    let m = mask[j * nu + i];
                    if m == none {
                        i += 1;
                        continue;
                    }
                    let end = |k: usize, of: usize, axis: usize| (CUT - (k as i32 + start[axis]).rem_euclid(CUT as i32) as usize).min(of - k);
                    let (most_u, most_v) = (end(i, nu, u), end(j, nv, v));
                    let mut wide = 1;
                    while wide < most_u && mask[j * nu + i + wide] == m {
                        wide += 1;
                    }
                    let mut tall = 1;
                    while tall < most_v && mask[(j + tall) * nu + i..(j + tall) * nu + i + wide].iter().all(|&o| o == m) {
                        tall += 1;
                    }
                    for t in 0..tall {
                        mask[(j + t) * nu + i..(j + t) * nu + i + wide].fill(none);
                    }
                    let mut c = start;
                    c[axis] += a as i32;
                    c[u] += i as i32;
                    c[v] += j as i32;
                    out(side, c, [wide, tall], m);
                    i += wide;
                }
            }
        }
    }
}

/// The corners of a side, so that the outside sees them go round anticlockwise.
fn corners(side: usize, c: Cell, [wide, tall]: [usize; 2]) -> [V3; 4] {
    let axis = side / 2;
    let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
    let base = {
        let mut b = low(c).arr();
        b[axis] += (side % 2 == 0) as u32 as f32;
        b
    };
    // A hair wider than they are, or there would be sparks between them.
    const H: f32 = 0.004;
    let p = |a: f32, b: f32| {
        let mut q = base;
        q[u] += a;
        q[v] += b;
        v3(q[0], q[1], q[2])
    };
    let (w, t) = (wide as f32 + H, tall as f32 + H);
    if side % 2 == 0 { [p(-H, -H), p(w, -H), p(w, t), p(-H, t)] } else { [p(-H, -H), p(-H, t), p(w, t), p(w, -H)] }
}

/// The texel for a corner of a side.
fn texel(side: usize, p: V3, c: Cell, (l, t): (f32, f32)) -> (f32, f32) {
    let n = TILE as f32;
    let (a, b, ca, cb) = match side / 2 {
        0 => (p.z, p.y, c[2], c[1]),
        1 => (p.x, p.z, c[0], c[2]),
        _ => (p.x, p.y, c[0], c[1]),
    };
    let own = |v: f32, c: i32| (v - c as f32) + c.rem_euclid(TILE as i32) as f32;
    let (a, b) = (own(a, ca).clamp(0.02, n - 0.02), own(b, cb).clamp(0.02, n - 0.02));
    (l + a, t + n - b)
}

fn quad(out: &mut Vec<Corner>, q: [Corner; 4]) {
    // Bent along the darker way, so that shade in corners is even.
    let lum = |c: &Corner| (c.rgba >> 24) + (c.rgba >> 16 & 255) + (c.rgba >> 8 & 255);
    if lum(&q[0]) + lum(&q[2]) >= lum(&q[1]) + lum(&q[3]) {
        out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    } else {
        out.extend([q[1], q[2], q[3], q[1], q[3], q[0]]);
    }
}

fn shines(m: Mat) -> bool {
    matches!(m, LAVA | EMBER | TORCH | SEAL)
}

/// Whether a side of `m` is seen past `o`.
fn seen(m: Mat, o: Mat) -> bool {
    let f = FACTS[o as usize];
    f & F_CLEAR != 0 && m != o
}

/// What a chunk looks like.
#[derive(Default)]
pub struct Made {
    /// The triangles of what is solid, and of what one sees through.
    pub hard: Vec<Corner>,
    pub clear: Vec<Corner>,
    /// From each side, to which others one may see through it: a bit for each.
    pub pass: [u8; 6],
    /// Whether it took any work.
    pub looked: bool,
}

/// What one may see from which side of a chunk to which, by blocks of 4 cells:
/// those that have a gap in them let one see on.
fn passes(near: &[Mat; 18 * 18 * 18]) -> [u8; 6] {
    let mut open = 0u64;
    for (i, _) in near.iter().enumerate().filter(|m| is(*m.1, F_CLEAR)) {
        let (x, z, y) = (i % 18, i / 18 % 18, i / 324);
        if (1..17).contains(&x) && (1..17).contains(&y) && (1..17).contains(&z) {
            open |= 1 << (((y - 1) / 4 * 4 + (z - 1) / 4) * 4 + (x - 1) / 4);
        }
    }
    // Blocks on each side, and those that have a neighbour that way.
    const LOW_X: u64 = 0x1111_1111_1111_1111;
    const LOW_Z: u64 = 0x000F_000F_000F_000F;
    let sides = [LOW_X << 3, LOW_X, 0xFFFF << 48, 0xFFFF, LOW_Z << 12, LOW_Z];
    let mut out = [0; 6];
    while open != 0 {
        // One hollow at a time.
        let mut all = open & open.wrapping_neg();
        loop {
            let more = (all | (all & !sides[0]) << 1 | (all & !sides[1]) >> 1 | all << 16 | all >> 16 | (all & !sides[4]) << 4 | (all & !sides[5]) >> 4) & open;
            if more == all {
                break;
            }
            all = more;
        }
        open &= !all;
        let to = (0..6).filter(|&s| all & sides[s] != 0).fold(0, |m, s| m | 1 << s);
        (0..6).filter(|&s| to >> s & 1 != 0).for_each(|s| out[s] |= to);
    }
    out
}

pub fn chunk(w: &Cells, light: &Light, k: usize) -> Made {
    let start = chunk_at(k);
    // With a rim of what is next to it.
    let mut near = [AIR; 18 * 18 * 18];
    for y in 0..18 {
        for z in 0..18 {
            let c = [start[0] - 1, start[1] + y - 1, start[2] + z - 1];
            let row = &mut near[((y * 18 + z) * 18) as usize..][..18];
            if c[1] < 0 {
                // Nobody sees the world from below.
                row.fill(BEDROCK);
            } else if inside(c) && inside([c[0] + 17, c[1], c[2]]) {
                row.copy_from_slice(&w.mat[index(c)..][..18]);
            } else {
                row.iter_mut().enumerate().for_each(|(x, m)| *m = w.get([c[0] + x as i32, c[1], c[2]]));
            }
        }
    }
    // Most of the world is either all air or buried.
    if near.iter().all(|&m| m == AIR) {
        return Made { pass: [63; 6], ..Made::default() };
    }
    if !near.iter().any(|&m| is(m, F_CLEAR)) {
        return Made::default();
    }
    let pass = passes(&near);
    let (mut hard, mut clear) = (Vec::with_capacity(1024), Vec::new());
    // Gases are drawn one by one.
    near.iter_mut().filter(|m| is(**m, F_GAS)).for_each(|m| *m = AIR);
    // The same as `join`, but every cell is looked at only once: for each side
    // and each slice of the chunk, what is seen there.
    let mut masks = [[AIR; 256]; 6 * 16];
    let mut any = [false; 6 * 16];
    const NEXT: [usize; 6] = [1, 1usize.wrapping_neg(), 324, 324usize.wrapping_neg(), 18, 18usize.wrapping_neg()];
    for y in 0..16 {
        for z in 0..16 {
            let row = ((y + 1) * 18 + z + 1) * 18 + 1;
            for x in 0..16 {
                let n = row + x;
                let m = near[n];
                if m == AIR {
                    continue;
                }
                let c = [x, y, z];
                for side in 0..6 {
                    if seen(m, near[n.wrapping_add(NEXT[side]) % near.len()]) {
                        let axis = side / 2;
                        let slice = side * 16 + c[axis];
                        masks[slice][c[(axis + 2) % 3] * 16 + c[(axis + 1) % 3]] = m;
                        any[slice] = true;
                    }
                }
            }
        }
    }
    // The light on the corners in a slice: most of them belong to several.
    let mut shades = [0u32; 17 * 17];
    for slice in (0..6 * 16).filter(|&k| any[k]) {
        let (side, mask) = (slice / 16, &mut masks[slice]);
        let axis = side / 2;
        let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
        let n = low(SIDES[side]);
        let d = SIDES[side];
        shades.fill(0);
        for j in 0..16 {
            let mut i = 0;
            while i < 16 {
                let m = mask[j * 16 + i];
                if m == AIR {
                    i += 1;
                    continue;
                }
                let (most_u, most_v) = (CUT - i % CUT, CUT - j % CUT);
                let mut wide = 1;
                while wide < most_u && mask[j * 16 + i + wide] == m {
                    wide += 1;
                }
                let mut tall = 1;
                while tall < most_v && mask[(j + tall) * 16 + i..(j + tall) * 16 + i + wide].iter().all(|&o| o == m) {
                    tall += 1;
                }
                for t in 0..tall {
                    mask[(j + t) * 16 + i..(j + t) * 16 + i + wide].fill(AIR);
                }
                let mut c = start;
                c[axis] += (slice % 16) as i32;
                c[u] += i as i32;
                c[v] += j as i32;
                let at = (i, j);
                i += wide;
                let see_through = matches!(m, WATER | GLASS);
                // Against walls it would only flicker.
                if m == WATER && side != 2 && w.get([c[0] + d[0], c[1] + d[1], c[2] + d[2]]) != AIR {
                    continue;
                }
                let to = tile(m, side);
                let q = corners(side, c, [wide, tall]).map(|p| {
                    let (a, b) = texel(side, p, c, to);
                    let rgba = if shines(m) {
                        light.glare()
                    } else {
                        let k = p.arr();
                        let far = |k: f32, from: i32, at: usize, size: usize| if k > from as f32 + size as f32 * 0.5 { at + size } else { at };
                        let (a, b) = (far(k[u], c[u], at.0, wide), far(k[v], c[v], at.1, tall));
                        let s = &mut shades[b * 17 + a];
                        if *s == 0 {
                            *s = light.paint(p, n, SHADE[side]);
                        }
                        *s
                    };
                    Corner::new(p.arr(), a, b, if see_through { rgba & !255 | if m == WATER { 165 } else { 110 } } else { rgba })
                });
                quad(if see_through { &mut clear } else { &mut hard }, q);
            }
        }
    }
    Made { hard, clear, pass, looked: true }
}

/// The triangles of a body, in its own grid. Its light comes when it is drawn.
pub fn body(b: &Body) -> Vec<Corner> {
    let (lo, size) = b.bounds();
    let mut out = Vec::new();
    let size = size.map(|v| v as usize);
    let own = |x: i32, y: i32, z: i32| [x + lo[0], y + lo[1], z + lo[2]];
    if b.ink.is_some() {
        inked(size, |x, y, z| if b.get(own(x, y, z)) == AIR { 0 } else { b.ink_at(own(x, y, z)) }, lo, &mut out);
        return out;
    }
    join(size, |x, y, z| b.get(own(x, y, z)), |_, o| o == AIR, lo, |side, c, size, m| {
        let to = tile(m, side);
        let k = (SHADE[side] * 255.0) as u32;
        let rgba = if shines(m) { !0 } else { k << 24 | k << 16 | k << 8 | 255 };
        quad(&mut out, corners(side, c, size).map(|p| {
            let (u, v) = texel(side, p, c, to);
            Corner::new(p.arr(), u, v, rgba)
        }));
    });
    out
}

/// The triangles of cells that have a colour each (0xRRGGBB and a bit above
/// that, so that black isn't nothing).
pub fn inked(size: [usize; 3], at: impl Fn(i32, i32, i32) -> u32, lo: Cell, out: &mut Vec<Corner>) {
    let (l, t) = tile(AIR, 0);
    let held = |x: i32, y: i32, z: i32| {
        let fits = x >= 0 && y >= 0 && z >= 0 && (x as usize) < size[0] && (y as usize) < size[1] && (z as usize) < size[2];
        if fits { at(x, y, z) } else { 0 }
    };
    join(size, held, |_, o| o == 0, lo, |side, c, size, m| {
        let rgba = colour(rgb3(m) * SHADE[side], 255);
        quad(out, corners(side, c, size).map(|p| Corner::new(p.arr(), l + 4.0, t + 4.0, rgba)));
    });
}
