//! Paints the atlas: a picture of 32 by 32 texels for each stuff and another for
//! its top, one texel to a cell, and a few soft round ones for smoke and light.

use crate::maths::*;
use crate::mesh::{tile, TILE};
use crate::stuff::*;

pub const SIDE: usize = 512;

/// Soft round things in the last row, 64 to a side: smoke, glow, ring.
pub fn soft(k: usize) -> (f32, f32) {
    ((k * 64) as f32, (SIDE - 64) as f32)
}
pub const SMOKY: usize = 0;
pub const GLOW: usize = 1;
pub const RING: usize = 2;

pub fn mix(a: u32, b: u32, k: f32) -> u32 {
    let k = k.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        ((x + (y - x) * k) as u32) << s
    };
    ch(16) | ch(8) | ch(0)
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

/// How bright a texel is between the darkest and brightest shade of its stuff.
fn shade(m: Mat, top: bool, x: i32, y: i32) -> f32 {
    let s = m as i32 * 2 + top as i32;
    let grain = (hash(x, y, s) & 255) as f32 / 255.0;
    let (fx, fy) = (x as f32, y as f32);
    let blotch = cloud(fx / 8.0, fy / 8.0, 4, s) * 0.6 + cloud(fx / 4.0, fy / 4.0, 8, s + 99) * 0.4;
    let rough = 0.08 + blotch * 0.5 + grain * 0.42;
    // Courses of blocks, each a little different, with dark joints.
    let blocks = |w: i32, h: i32, joint: f32| {
        let row = y / h;
        let bx = (x + row % 2 * w / 2).rem_euclid(32);
        let (jx, jy) = (bx % w, y % h);
        if jx == 0 || jy == h - 1 {
            return joint + grain * 0.08;
        }
        let own = (hash(bx / w, row, s) & 255) as f32 / 255.0;
        let edge = if jy == 0 { 0.16 } else if jy == h - 2 { -0.1 } else { 0.0 };
        0.22 + own * 0.3 + grain * 0.34 + blotch * 0.12 + edge
    };
    // Boards along one way, with the lines of the grain.
    let boards = |w: i32, along: bool| {
        let (a, b) = if along { (y, x) } else { (x, y) };
        let own = (hash(a / w, 3, s) & 255) as f32 / 255.0;
        let line = cloud(a as f32 * 0.9, b as f32 / 8.0, 32, s + a / w);
        if a % w == 0 || (b + a / w * 11) % 32 == 0 { 0.02 } else { 0.14 + own * 0.3 + line * 0.33 + grain * 0.22 }
    };
    let frame = |n: i32| {
        let (a, b) = (x % n, y % n);
        a == 0 || b == 0 || a == n - 1 || b == n - 1
    };
    match m {
        BRICK if !top => blocks(8, 4, 0.0),
        STONE | MARBLE | BASALT | SANDROCK if !top => blocks(16, 8, 0.05),
        FLAG | BRICK | STONE | MARBLE | BASALT | SANDROCK => blocks(8, 8, 0.05),
        WOOD | SHELF => boards(4, true),
        BEAM => boards(4, top),
        CRATE | BOX => {
            if frame(8) { 0.9 - grain * 0.2 } else if x % 8 == 1 || y % 8 == 1 { 0.05 } else { boards(2, false) * 0.7 }
        }
        KEG => if y % 8 == 1 && !top { 0.0 } else { boards(2, false) + 0.1 },
        BARREL => if y % 8 == 2 && !top { 1.0 } else { boards(2, false) * 0.7 },
        IRON | BLOCK | SEAL => {
            let rivet = matches!(x % 16, 2 | 13) && matches!(y % 16, 2 | 13);
            if rivet { 1.0 } else if frame(16) { 0.12 } else { 0.38 + blotch * 0.3 + grain * 0.12 }
        }
        CHAIN => if (x + y) % 3 == 0 { 0.1 } else { 0.8 },
        CLOTH => if x % 8 == 0 || (x + y) % 8 == 0 && y % 4 < 2 { 0.95 } else { 0.25 + blotch * 0.4 },
        CRYSTAL | ICE | GLASS => {
            let band = ((x * 2 + y) % 16) as f32 / 16.0;
            0.25 + (band - 0.5).abs() * 0.8 + grain * 0.2
        }
        ORE => if cloud(fx / 3.2, fy / 3.2, 10, 7) > 0.68 { 0.85 + grain * 0.15 } else { grain * 0.22 },
        ROCK | DIRT | BEDROCK | OBSIDIAN | CLAY | BOULDER => {
            let vein = (cloud(fx / 8.0, fy / 8.0, 4, s + 40) - 0.5).abs();
            if vein < 0.03 { 0.05 } else { rough }
        }
        TURF if !top => rough * 0.6,
        TURF => if grain > 0.93 { 1.0 } else { 0.25 + blotch * 0.45 + grain * 0.3 },
        LEAF | PINE => if grain > 0.86 { 0.95 } else if grain < 0.12 { 0.0 } else { 0.2 + blotch * 0.5 + grain * 0.25 },
        TRUNK if !top => if cloud(fx * 0.8, fy / 9.0, 26, s) < 0.32 { 0.05 } else { rough },
        THATCH => if y % 6 == 0 && !top { 0.1 } else { 0.25 + cloud(fx * 0.9, fy / 8.0, 29, s) * 0.5 + grain * 0.25 },
        DAUB => 0.5 + blotch * 0.35 + grain * 0.15,
        PETAL => ((hash(x / 2, 3, s) & 3) as f32) * 0.33,
        MOSS => if grain > 0.9 { 1.0 } else { rough },
        BONE => if y % 8 == 0 { 0.2 } else { 0.45 + blotch * 0.35 + grain * 0.2 },
        WATER => 0.3 + blotch * 0.5,
        LAVA => (cloud(fx / 5.4, fy / 5.4, 6, 9) * 1.5 - 0.3).clamp(0.0, 1.0),
        _ => rough,
    }
}

/// All of it, as bytes R, G, B, A.
pub fn atlas() -> Vec<u8> {
    let mut out = vec![0u8; SIDE * SIDE * 4];
    let mut put = |x: usize, y: usize, c: u32, a: u8| {
        let i = (y * SIDE + x) * 4;
        out[i..i + 4].copy_from_slice(&[(c >> 16) as u8, (c >> 8) as u8, c as u8, a]);
    };
    for m in 0..KINDS as Mat {
        for top in [false, true] {
            let (l, t) = tile(m, if top { 2 } else { 0 });
            for y in 0..TILE {
                for x in 0..TILE {
                    let i = info(m);
                    let c = if m == AIR { 0xFFFFFF } else { mix(i.dark, i.light, shade(m, top, x as i32, y as i32)) };
                    // Ore is rock with something in it.
                    let c = if m == ORE && shade(m, top, x as i32, y as i32) < 0.4 { mix(info(ROCK).dark, info(ROCK).light, shade(ROCK, top, x as i32, y as i32)) } else { c };
                    put(l as usize + x, t as usize + y, c, 255);
                }
            }
        }
    }
    for k in 0..3 {
        let (l, t) = soft(k);
        for y in 0..64 {
            for x in 0..64 {
                let (dx, dy) = ((x as f32 - 31.5) / 31.5, (y as f32 - 31.5) / 31.5);
                let d = (dx * dx + dy * dy).sqrt();
                let n = cloud(x as f32 / 13.0, y as f32 / 13.0, 9, 60) * 0.6 + cloud(x as f32 / 6.0, y as f32 / 6.0, 20, 61) * 0.4;
                let (c, a) = match k {
                    SMOKY => (mix(0xA8A098, 0xF0E8E0, n), ((1.0 - d) * 1.6 + (n - 0.5)).clamp(0.0, 1.0) * 0.7),
                    GLOW => (0xFFFFFF, (1.0 - d).clamp(0.0, 1.0).powi(2)),
                    _ => (0xFFFFFF, (1.0 - ((d - 0.84) * 9.0).abs()).clamp(0.0, 1.0)),
                };
                put(l as usize + x, t as usize + y, c, (a * 255.0) as u8);
            }
        }
    }
    out
}
