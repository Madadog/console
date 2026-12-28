//! What of the world can be seen: for each chunk, a stamp for every cell that
//! has a face in the open, with only those faces.

use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;
use amigo_sdk::d3::Stamp;

#[derive(Default)]
pub struct Chunk {
    pub lit: Vec<Stamp>,
    /// Shines by itself.
    pub glow: Vec<Stamp>,
    /// Can be seen through.
    pub clear: Vec<Stamp>,
    /// Where its fire and its lava are, and how much there is of each.
    pub fire: Option<(V3, f32)>,
    pub lava: Option<(V3, f32)>,
}

/// A colour times `k`, a little different from cell to cell.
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

/// A cell's own colour. Some stuff has grain.
pub fn paint(m: u8, [x, y, z]: [i32; 3]) -> u32 {
    let h = hash(x, y, z);
    let k = 0.86 + (h & 0xFF) as f32 / 255.0 * 0.28;
    let rgb = of(m).rgb;
    match m {
        BRICK => {
            // Courses, with the odd paler brick.
            let row = (y / 2) & 1;
            let k = if (x / 2 + row) % 3 == 0 { k * 0.8 } else { k };
            shade(rgb, k, 255)
        }
        WOOD => shade(rgb, if (x ^ z) & 2 == 0 { k } else { k * 0.84 }, 255),
        ORE => shade(if h >> 8 & 3 == 0 { 0xFFF0A0 } else { rgb }, k, 255),
        FUNGUS => shade(if h >> 8 & 7 == 0 { 0xF4E4D0 } else { rgb }, k, 255),
        KEG => shade(if y % 5 < 2 { 0x40302C } else { rgb }, k, 255),
        MOSS => shade(if h >> 8 & 3 == 0 { 0x6E7C58 } else { rgb }, k, 255),
        _ => shade(rgb, k, 255),
    }
}

/// Whether one can't see through it.
fn hides(m: u8) -> bool {
    m >= BEDROCK && m <= ASH || m == LAVA
}

pub fn chunk(w: &World, c: usize, out: &mut Chunk, tick: u32) {
    out.lit.clear();
    out.glow.clear();
    out.clear.clear();
    let (mut fire, mut lava) = ((V3::ZERO, 0.0f32), (V3::ZERO, 0.0f32));
    let (cx, cz, cy) = (c % CX, c / CX % CZ, c / CX / CZ);
    for y in cy * 16..cy * 16 + 16 {
        if y < 2 || y >= NY - 2 {
            continue;
        }
        let around = &AROUND[y & 1];
        for j in (cz * 8).max(1)..(cz * 8 + 8).min(NZ - 1) {
            let row = y * LAYER + j * NX;
            for i in (cx * 8).max(1)..(cx * 8 + 8).min(NX - 1) {
                let at = row + i;
                let m = w.mat[at];
                if m == AIR {
                    continue;
                }
                let mut faces = 0u32;
                if hides(m) {
                    for (f, d) in around.iter().enumerate() {
                        if !hides(w.mat[(at as isize + d) as usize]) {
                            faces |= 1 << f;
                        }
                    }
                } else {
                    for (f, d) in around.iter().enumerate() {
                        let n = w.mat[(at as isize + d) as usize];
                        if n != m && !hides(n) {
                            faces |= 1 << f;
                        }
                    }
                }
                if faces == 0 {
                    continue;
                }
                let odd = y as i32 & 1;
                let p = [i as i32 * 2 + odd, y as i32, j as i32 * 2 + odd];
                let mid = p.map(|v| v as f32);
                let pos = v3(mid[0], mid[1], mid[2]);
                let h = hash(p[0], p[1] + tick as i32, p[2]);
                match m {
                    FIRE => {
                        let size = 0.55 + (h & 0xFF) as f32 / 400.0;
                        let rgb = [0xFFD860, 0xFFA030, 0xFF6020][(h >> 8) as usize % 3];
                        out.glow.push(Stamp { at: mid, size, faces: !0, rgba: shade(rgb, 1.0, 255) });
                        fire = (fire.0 + pos, fire.1 + 1.0);
                    }
                    LAVA | LAMP => {
                        let k = 0.8 + (h & 0xFF) as f32 / 255.0 * 0.35;
                        out.glow.push(Stamp { at: mid, size: 1.0, faces, rgba: shade(of(m).rgb, k, 255) });
                        if m == LAVA {
                            lava = (lava.0 + pos, lava.1 + 1.0);
                        }
                    }
                    WATER | OIL | STEAM | GAS => {
                        let (a, size) = match m {
                            WATER => (0x98, 1.0),
                            OIL => (0xD0, 1.0),
                            STEAM => (0x40, 0.9),
                            _ => (0x48, 0.62),
                        };
                        let faces = if size < 1.0 { !0 } else { faces };
                        let k = 0.9 + (h & 0xFF) as f32 / 255.0 * 0.25;
                        out.clear.push(Stamp { at: mid, size, faces, rgba: shade(of(m).rgb, k, a) });
                    }
                    _ => {
                        // Darker where there is little sky about it.
                        let open = faces.count_ones() as f32;
                        let k = 0.58 + 0.42 * (open / 5.0).min(1.0);
                        let c = paint(m, p);
                        out.lit.push(Stamp { at: mid, size: 1.0, faces, rgba: shade(c >> 8, k, 255) });
                    }
                }
            }
        }
    }
    out.fire = (fire.1 > 0.0).then(|| (fire.0 * (1.0 / fire.1), fire.1));
    out.lava = (lava.1 > 0.0).then(|| (lava.0 * (1.0 / lava.1), lava.1));
}

/// A body, in its own lattice.
pub fn body(b: &crate::bodies::Body) -> Vec<Stamp> {
    let mut out = Vec::new();
    for &(c, m) in &b.cells {
        let c = c.map(|v| v as i32);
        let mut faces: u32 = 0;
        for (f, s) in STEP.iter().enumerate() {
            if b.own([c[0] + s[0], c[1] + s[1], c[2] + s[2]]) == AIR {
                faces |= 1 << f;
            }
        }
        if faces != 0 {
            let k = 0.7 + 0.3 * (faces.count_ones() as f32 / 6.0).min(1.0);
            out.push(Stamp { at: c.map(|v| v as f32), size: 1.0, faces, rgba: shade(paint(m, c) >> 8, k, 255) });
        }
    }
    out
}
