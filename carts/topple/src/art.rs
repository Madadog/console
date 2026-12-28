//! Paints the atlas: 16 by 16 pictures of what the tower is made of, each
//! whole, cracked and nearly broken, and a few soft ones for clouds and fire.

use crate::maths::*;
use crate::stuff::Tile;

pub const SIDE: usize = 256;
const T: usize = 16;
/// Rows of pictures from whole to cracked.
const NEXT: usize = 4;

/// Beyond what the stuff in the world uses.
pub const WHITE: Tile = 36;
pub const FUR: Tile = 37;
pub const LEATHER: Tile = 38;
pub const FACE: Tile = 39;
pub const GOLEM: Tile = 40;
pub const EYE: Tile = 41;
pub const WING: Tile = 42;
pub const CHEST: Tile = 43;
pub const HOT: Tile = 44;
pub const SAIL: Tile = 45;
pub const FLAME: [Tile; 4] = [48, 49, 50, 51];

/// The pixels where a picture is, with its cracks: left, top.
pub fn place(t: Tile, cracks: u8) -> (f32, f32) {
    let (x, y) = (t as usize % 16, t as usize / 16);
    ((x * T) as f32, ((y + cracks as usize * NEXT) * T) as f32)
}
/// Soft round things in the last rows, 64 to a side: cloud, glow, ring, smoke.
pub fn soft(k: usize) -> (f32, f32) {
    ((k * 64) as f32, 192.0)
}

fn mix(a: u32, b: u32, k: f32) -> u32 {
    crate::mesh::blend(a, b, k.clamp(0.0, 1.0))
}

/// Smooth noise that comes round again after `n` steps.
fn cloud(x: f32, y: f32, n: i32, seed: i32) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (fx, fy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let v = |a: i32, b: i32| (hash((ix as i32 + a).rem_euclid(n), (iy as i32 + b).rem_euclid(n), seed) & 0xFFFF) as f32 / 65535.0;
    let (t, b) = (v(0, 0) + (v(1, 0) - v(0, 0)) * fx, v(0, 1) + (v(1, 1) - v(0, 1)) * fx);
    t + (b - t) * fy
}

/// The colour of a pixel of a picture, 0xRRGGBB, and how solid it is.
fn pixel(t: Tile, x: i32, y: i32) -> (u32, u8) {
    let h = |s: i32| (hash(x, y, t as i32 * 7 + s) & 0xFF) as f32 / 255.0;
    let grain = h(0);
    let (fx, fy) = (x as f32, y as f32);
    let blotch = cloud(fx / 4.0, fy / 4.0, 4, t as i32) * 0.65 + cloud(fx / 2.0, fy / 2.0, 8, t as i32 + 50) * 0.35;
    let rough = |dark: u32, light: u32| mix(dark, light, blotch * 0.75 + grain * 0.25);
    // Blocks in courses: lit along the top, dark in the joints.
    let blocks = |w: i32, hh: i32, dark: u32, light: u32, joint: u32| {
        let row = y / hh;
        let bx = (x + row * w / 2).rem_euclid(16);
        let (jx, jy) = (bx % w, y % hh);
        if jx == w - 1 || jy == hh - 1 {
            return mix(joint, dark, grain * 0.4);
        }
        let own = (hash(bx / w, row, t as i32) & 0xFF) as f32 / 255.0;
        let c = mix(rough(dark, light), mix(dark, light, own), 0.5);
        if jy == 0 || jx == 0 { mix(c, 0xFFFFFF, 0.16) } else if jy == hh - 2 || jx == w - 2 { mix(c, 0, 0.12) } else { c }
    };
    let slab = |dark: u32, light: u32| {
        let c = rough(dark, light);
        if x == 0 || y == 0 { mix(c, 0xFFFFFF, 0.14) } else if x == 15 || y == 15 { mix(c, 0, 0.28) } else { c }
    };
    let boards = |w: i32, dark: u32, light: u32, across: bool| {
        let (a, b) = if across { (y, x) } else { (x, y) };
        let own = (hash(a / w, 5, t as i32) & 0xFF) as f32 / 255.0;
        let line = cloud(a as f32 * 1.3, b as f32 / 6.0, 16, t as i32 + a / w);
        let c = mix(dark, light, own * 0.4 + line * 0.5 + grain * 0.1);
        let end = (b + a / w * 5) % 16 == 0;
        if a % w == w - 1 || end { mix(c, 0, 0.42) } else if a % w == 0 { mix(c, 0xFFFFFF, 0.1) } else { c }
    };
    let c = match t {
        1 => if (x + y * 2 + (blotch * 6.0) as i32) % 9 == 0 { 0xC0A0FF } else { rough(0x3C3060, 0x7868B0) },
        2 => rough(0x5E564E, 0xA89C90),
        3 => if grain > 0.93 { 0xB09878 } else { rough(0x5A3E28, 0x8E6A48) },
        4 => if grain > 0.95 { 0xE8E070 } else { rough(0x4C8034, 0x90C058) },
        5 => {
            let edge = 3 + (hash(x, 1, 5) % 4) as i32;
            if y < edge { rough(0x4C8034, 0x88B850) } else { rough(0x5A3E28, 0x8E6A48) }
        }
        6 => slab(0x8C8880, 0xC4C0B6),
        7 => blocks(8, 8, 0x88847C, 0xC4BEB2, 0x5E5A54),
        8 => slab(0xBC9A64, 0xE8CC94),
        9 => blocks(16, 8, 0xC09C64, 0xF0D49C, 0x8C6C40),
        10 => slab(0x8E4C38, 0xC07860),
        11 => blocks(8, 4, 0x984832, 0xCC7858, 0xB8AC9C),
        12 | 13 => {
            let vein = (cloud(fx / 3.0 + blotch * 2.0, fy / 5.0, 5, 90) - 0.5).abs();
            let c = if vein < 0.05 { 0xA8A0B4 } else { rough(0xD4CED8, 0xF8F6F8) };
            if t == 13 && (y % 8 == 7 || (x + y / 8 * 8) % 16 == 15) { 0xA8A0AC } else { c }
        }
        14 => slab(0x3E3E4C, 0x686878),
        15 => blocks(8, 8, 0x424252, 0x747488, 0x2A2A36),
        16 => boards(4, 0x8A5C34, 0xCC9860, false),
        17 => boards(8, 0x7A5030, 0xB88450, true),
        18 => {
            let d = ((fx - 7.5).powi(2) + (fy - 7.5).powi(2)).sqrt();
            if d > 7.4 { 0x5C3C20 } else { mix(0xC89860, 0x966838, ((d * 1.8).sin() * 0.5 + 0.5) * 0.8 + grain * 0.2) }
        }
        19 => boards(16, 0x5E3C20, 0x966438, false),
        20 => blocks(8, 8, 0xA09688, 0xD0C6B8, 0x7C7468),
        21 => {
            let row = y / 4;
            let a = (x + row * 4) % 8;
            let c = mix(0x3C5478, 0x7090B8, (hash((x + row * 4) / 8, row, 21) & 0xFF) as f32 / 255.0 * 0.7 + grain * 0.3);
            if y % 4 == 3 || a == 0 { mix(c, 0, 0.35) } else if y % 4 == 0 { mix(c, 0xFFFFFF, 0.18) } else { c }
        }
        22 => {
            let rivet = matches!(x, 2 | 13) && matches!(y, 2 | 13);
            if rivet { 0xD0D8E0 } else { slab(0x687078, 0xA0A8B0) }
        }
        23 => {
            let edge = x == 0 || y == 0 || x == 15 || y == 15 || x == 7;
            if edge { 0x6A6258 } else if (x + y) % 11 < 2 { 0xF0FCFF } else { rough(0x90C8E0, 0xC0E8F8) }
        }
        24 => {
            let shelf = y % 8;
            if shelf == 7 || x == 0 || x == 15 {
                boards(8, 0x5A3820, 0x8A5C34, true)
            } else {
                let b = hash(x / 2, y / 8, 24);
                if shelf < (b >> 4 & 1) as i32 + 1 { 0x2C1C14 } else { mix([0x9C3030, 0x305890, 0x2E7848, 0xB08830, 0x704080, 0xC0B090][b as usize % 6], 0, if x % 2 == 1 { 0.25 } else { 0.0 }) }
            }
        }
        25 => {
            let edge = x < 2 || y < 2 || x > 13 || y > 13;
            let brace = (x - y).abs() < 2;
            let c = boards(4, 0x9C7040, 0xD0A468, edge);
            if edge || brace { mix(c, 0, if x == 2 || y == 2 { 0.4 } else { 0.18 }) } else { c }
        }
        26 | 27 => {
            let hoop = t == 26 && matches!(y, 2 | 3 | 12 | 13);
            if hoop { mix(0x40383C, 0x807880, grain * 0.4) } else if t == 26 && (6..10).contains(&y) && (5..11).contains(&x) { if (x + y) % 2 == 0 { 0x201010 } else { 0xF0D060 } } else { boards(4, 0x902820, 0xD04838, false) }
        }
        28 => {
            let d = (fx - 7.5).abs().max((fy - 7.5).abs());
            if d > 6.5 || x == 7 || x == 8 { 0x6A5030 } else { mix(0xFFFFE8, 0xFFC860, d / 7.0) }
        }
        29 => slab(0xC89028, 0xFFE878),
        30 => if grain < 0.14 { 0x2C5824 } else { rough(0x3C7830, 0x78B048) },
        31 => boards(3, 0x4C3420, 0x86603C, false),
        32 => {
            let edge = x < 2 || x > 13;
            if edge { 0xE0B050 } else if (x + y) % 8 == 0 || (x - y).rem_euclid(8) == 0 { 0xD05058 } else { rough(0x9C2C3C, 0xB83C4C) }
        }
        33 => if matches!(y, 1 | 2 | 13 | 14) { 0x485058 } else { boards(8, 0xC89848, 0xF0C878, false) },
        34 => slab(0xC89848, 0xF0C878),
        35 => {
            let c = rough(0x605850, 0xB0A89C);
            if cloud(fx / 3.0, fy / 3.0, 5, 71) > 0.6 { mix(c, 0, 0.4) } else { c }
        }
        WHITE => 0xFFFFFF,
        FUR => mix(0xB8B0A8, 0xFFFFFF, cloud(fx, fy / 4.0, 16, 3)),
        LEATHER => rough(0xA09080, 0xF0E0D0),
        FACE => {
            let eye = matches!(x, 3 | 4 | 11 | 12) && (5..8).contains(&y);
            let mouth = y > 10 && (4..12).contains(&x) && (y < 13 || x % 3 == 0);
            if eye { 0xFFF080 } else if mouth { 0x301010 } else { rough(0xA8A0A0, 0xF0E8E8) }
        }
        GOLEM => {
            let c = blocks(16, 16, 0x6C6460, 0xB8AEA4, 0x383030);
            let vein = (cloud(fx / 4.0, fy / 4.0, 4, 8) - 0.5).abs();
            if vein < 0.035 { 0xFF9040 } else { c }
        }
        EYE => mix(0xFFFFFF, 0xFF8020, (((fx - 7.5).powi(2) + (fy - 7.5).powi(2)).sqrt() / 8.0).min(1.0)),
        WING => if x % 5 == 0 { 0xC0B0A0 } else { rough(0xD0C0B0, 0xFFF4E8) },
        CHEST => {
            let band = matches!(x, 2 | 3 | 12 | 13) || y == 6 || y == 0 || y == 15;
            if (6..10).contains(&x) && (5..10).contains(&y) { 0xFFF0A0 } else if band { 0xE0A830 } else { boards(4, 0x7A4828, 0xA86C3C, true) }
        }
        HOT => mix(0xFF6010, 0xFFF0A0, blotch),
        SAIL => if x % 8 < 4 { rough(0xE8E0D0, 0xFFFFF8) } else { rough(0xC84848, 0xE06060) },
        _ => 0xFF00FF,
    };
    (c, 255)
}

/// How deep a crack runs through a pixel, 0 to 1.
fn crack(x: i32, y: i32, worse: bool) -> f32 {
    let (fx, fy) = (x as f32, y as f32);
    let line = |s: i32, k: f32| {
        let v = cloud(fx / k, fy / k, (16.0 / k) as i32, s) + cloud(fx / 2.0, fy / 2.0, 8, s + 1) * 0.35;
        1.0 - ((v - 0.68).abs() * 13.0).min(1.0)
    };
    let a = line(200, 8.0);
    if worse { a.max(line(300, 5.33)).max(line(400, 8.0)) } else { a }
}

/// All of it, as bytes R, G, B, A.
pub fn atlas() -> Vec<u8> {
    let mut out = vec![0u8; SIDE * SIDE * 4];
    let mut put = |x: usize, y: usize, c: u32, a: u8| {
        let i = (y * SIDE + x) * 4;
        out[i..i + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, a]);
    };
    for t in 0..48u8 {
        for k in 0..3u8 {
            let (left, top) = place(t, k);
            for y in 0..T {
                for x in 0..T {
                    let (mut c, a) = pixel(t, x as i32, y as i32);
                    if k > 0 {
                        let d = crack(x as i32, y as i32, k == 2);
                        let below = crack(x as i32, y as i32 - 1, k == 2);
                        c = if d > 0.5 { mix(c, 0x181414, 0.3 + d * 0.35) } else if below > 0.5 { mix(c, 0xFFFFFF, 0.2) } else { c };
                    }
                    put(left as usize + x, top as usize + y, c, a);
                }
            }
        }
    }
    for (k, t) in FLAME.iter().enumerate() {
        let (left, top) = place(*t, 0);
        for y in 0..T {
            for x in 0..T {
                let up = 1.0 - y as f32 / 15.0;
                let lick = cloud(x as f32 / 3.2, y as f32 / 4.0 + k as f32 * 1.7, 5, 30 + k as i32);
                let wide = 0.95 - up * 0.75;
                let d = (x as f32 - 7.5).abs() / 7.5 / wide.max(0.05);
                let heat = (1.0 - d) + (lick - 0.5) * 1.1 - up * 0.35;
                let c = if heat > 0.65 { 0xFFF4B0 } else if heat > 0.35 { 0xFFB838 } else { 0xF06020 };
                put(left as usize + x, top as usize + y, c, if heat > 0.08 { 235 } else { 0 });
            }
        }
    }
    for k in 0..4 {
        let (left, top) = soft(k);
        for y in 0..64 {
            for x in 0..64 {
                let (dx, dy) = ((x as f32 - 31.5) / 31.5, (y as f32 - 31.5) / 31.5);
                let d = (dx * dx + dy * dy).sqrt();
                let n = cloud(x as f32 / 13.0, y as f32 / 13.0, 9, 60 + k as i32) * 0.6 + cloud(x as f32 / 6.0, y as f32 / 6.0, 20, 61) * 0.4;
                let (c, a) = match k {
                    0 => {
                        let v = (1.0 - (dx * dx + dy * dy * 1.9).sqrt()) + (n - 0.5) * 0.9;
                        (mix(0xD0D8E8, 0xFFFFFF, 0.5 - dy * 0.6 + n * 0.3), (v * 2.6).clamp(0.0, 1.0) * 0.86)
                    }
                    1 => (0xFFFFFF, (1.0 - d).clamp(0.0, 1.0).powi(2)),
                    2 => (0xFFFFFF, (1.0 - ((d - 0.84) * 9.0).abs()).clamp(0.0, 1.0)),
                    _ => (mix(0xA8A098, 0xF0E8E0, n), ((1.0 - d) * 1.6 + (n - 0.5)).clamp(0.0, 1.0) * 0.7),
                };
                put(left as usize + x, top as usize + y, c, (a * 255.0) as u8);
            }
        }
    }
    out
}
