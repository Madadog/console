//! What the open country is made of: how high each land lies, what its ground
//! is of, layer by layer, and what grows on it. All of it follows from the
//! place and the seed. Where two lands meet, both know of each other, and pass
//! into one another over a stretch.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::ops::*;

/// Where the ground lies on the whole, in cells from the top of the world.
pub(crate) const LEVEL: i32 = 660;
/// A land's width in cells, and that of the world.
pub(crate) const SPAN: i32 = WIDE * ROOM_W;
const WORLD: i32 = LANDS * SPAN;
/// How far to either side of a border two lands mix.
pub(crate) const MIX: i32 = 110;
/// Where the cliffs stand at the world's two ends, how wide their foot is, and
/// how high they are.
const CLIFF: (i32, i32, i32) = (64, 26, 400);
/// The deepest that any soil goes.
pub(crate) const DEEP: i32 = 64;

/// The land a column is in, and how much of the next one there is in it.
fn lands_at(x: i32) -> (Land, Land, f32) {
    let x = x.clamp(0, WORLD - 1);
    let at = |i: i32| ALL_LANDS[i.clamp(0, LANDS - 1) as usize];
    // The border next to it.
    let k = (x + SPAN / 2).div_euclid(SPAN);
    let t = ((x - k * SPAN) as f32 / MIX as f32).clamp(-1.0, 1.0) * 0.5 + 0.5;
    if k == 0 || k == LANDS { (at(x / SPAN), at(x / SPAN), 0.0) } else { (at(k - 1), at(k), t * t * (3.0 - 2.0 * t)) }
}

/// Hills that rise slowly on one side and fall off on the other, like dunes.
fn wave(x: i32, step: i32, seed: u32) -> f32 {
    let i = x.div_euclid(step);
    let f = x.rem_euclid(step) as f32 / step as f32;
    let (a, b) = (0.35 + 0.65 * (hash(i, 1, seed) & 255) as f32 / 255.0, 0.62 + 0.12 * (hash(i, 2, seed) & 255) as f32 / 255.0);
    let up = if f < b { f / b } else { (1.0 - f) / (1.0 - b) };
    a * up * up * (3.0 - 2.0 * up)
}

/// How far above `LEVEL` a land lies in a column, if it went on for ever.
fn height(land: Land, x: i32, seed: u32) -> f32 {
    let mid = |step: i32, s: u32| bumps(x, step, seed ^ s) - 0.5;
    match land {
        Land::Peaks => {
            // One great massif, with shelves in it and steep steps between them.
            let u = ((x - 60) as f32 / (SPAN - 160) as f32).clamp(0.0, 1.0);
            let slope = 26.0 + 215.0 * (u * std::f32::consts::PI).sin() + mid(170, 11) * 84.0 + mid(52, 12) * 30.0;
            let step = 25.0;
            let (n, f) = ((slope / step).floor(), slope / step - (slope / step).floor());
            let shelf = (n + ((f - 0.62) / 0.3).clamp(0.0, 1.0)) * step;
            slope + (shelf - slope) * 0.8 + mid(15, 13) * 3.0
        }
        Land::Barrows => 6.0 + mid(260, 21) * 52.0 + mid(74, 22) * 9.0 + mound(x, seed),
        Land::Wood => 10.0 + mid(190, 31) * 58.0 + mid(46, 32) * 18.0 + mid(13, 33) * 3.0,
        Land::Vale => mid(300, 41) * 46.0 + mid(90, 42) * 12.0,
        Land::Mire => -20.0 + mid(230, 51) * 16.0 + mid(38, 52) * 9.0,
        Land::Dunes => -14.0 + wave(x, 176, seed ^ 61) * 46.0 + wave(x + 40, 67, seed ^ 62) * 9.0 + mid(400, 63) * 26.0,
        Land::Cinders => 12.0 + mid(210, 71) * 74.0 + mid(58, 72) * 30.0 + (bumps(x, 17, seed ^ 73) * 3.0).floor() * 4.0,
    }
}

/// A row of old graves: low humps, some of them missing.
fn mound(x: i32, seed: u32) -> f32 {
    let (i, f) = (x.div_euclid(84), x.rem_euclid(84) - 42);
    let r = hash(i, 3, seed ^ 23);
    let t = f as f32 / (20 + r % 12) as f32;
    if r & 0x300 == 0 { 0.0 } else { (1.0 - t * t).max(0.0) * (7 + (r >> 12) % 9) as f32 }
}

/// The first row of ground in a column of the wild: whatever is built there may
/// have it level.
pub(crate) fn wild(x: i32, seed: u32) -> i32 {
    let (a, b, t) = lands_at(x);
    let mut h = height(a, x, seed);
    if a != b {
        h += (height(b, x, seed) - h) * t;
    }
    // Up and up, at either end of the world.
    let (at, foot, tall) = CLIFF;
    let off = x.min(WORLD - 1 - x);
    let up = ((at + foot - off) as f32 / foot as f32).clamp(0.0, 1.0) + bumps(x, 9, seed ^ 77) * 0.16;
    if off < at + foot {
        h += tall as f32 * up * up;
    }
    LEVEL - h as i32
}

/// The ground on the whole, without its bumps: what is built there goes by it.
pub(crate) fn plain(x: i32, half: i32, seed: u32) -> i32 {
    (0..5).map(|i| wild(x + (i - 2) * half / 2, seed)).sum::<i32>() / 5
}

/// What a land's ground is of, `d` cells down. `lies`: whether it is flat enough
/// there for loose stuff to stay where it is.
fn layer(land: Land, x: i32, y: i32, d: i32, lies: bool, seed: u32) -> Mat {
    // Layers get thicker and thinner.
    let n = (bumps(x, 37, seed ^ 81) * 10.0) as i32;
    let clump = |size: i32, over: f32| clouds(x, y, size, seed ^ 82) > over;
    let speck = |one_in: u32| hash(x.div_euclid(2), y.div_euclid(2), seed ^ 83).is_multiple_of(one_in);
    match land {
        Land::Peaks => {
            // The higher, the more snow.
            let high = ((LEVEL - 30 - y) / 24).clamp(0, 5);
            match d {
                _ if d < 1 + high && lies => SNOW,
                _ if d < 3 + high + n / 2 => FIRN,
                _ if d < 40 && clump(13, 0.7) => ICE,
                _ => ROCK,
            }
        }
        Land::Barrows => match d {
            0..2 => TURF,
            _ if d < 20 + n => if speck(90) { BONE } else if clump(7, 0.82) { STONE } else { DIRT },
            _ => ROCK,
        },
        Land::Wood => match d {
            _ if d < 2 + n / 4 => MOSS,
            _ if d < 34 + n => if clump(8, 0.84) { STONE } else { DIRT },
            _ => ROCK,
        },
        Land::Vale => match d {
            _ if d < 3 + (n & 1) => TURF,
            _ if d < 24 + n => if clump(8, 0.86) { STONE } else { DIRT },
            _ => ROCK,
        },
        Land::Mire => match d {
            0..2 => if bumps(x, 23, seed ^ 84) > 0.4 { MOSS } else { TURF },
            _ if d < 44 + n => if clump(12, 0.76) { CLAY } else { DIRT },
            _ => ROCK,
        },
        Land::Dunes => match d {
            _ if d < 7 + n && lies => SAND,
            _ if d < 34 + n * 2 => if clump(13, 0.66) { SANDSTONE } else { DIRT },
            _ => ROCK,
        },
        Land::Cinders => match d {
            _ if d < 1 + n / 3 && lies => ASH,
            _ if d < DEEP - 10 + n => if clump(11, 0.76) { OBSIDIAN } else { BASALT },
            _ => ROCK,
        },
    }
}

/// The ground of the world in a cell of it that is `d` cells under the grass.
pub(crate) fn soil(x: i32, y: i32, d: i32, lies: bool, seed: u32) -> Mat {
    let (a, b, t) = lands_at(x);
    let land = if a == b || clouds(x, y, 9, seed ^ 85) * 0.8 + 0.1 > t { a } else { b };
    layer(land, x, y, d, lies, seed)
}

/// What stands in the grass in a column: how high it is, and what is on top.
pub(crate) fn blades(x: i32, seed: u32) -> (i32, Mat) {
    let (a, b, t) = lands_at(x);
    let r = hash(x, 0, seed ^ 91);
    let land = if (r >> 20 & 255) as f32 / 256.0 >= t { a } else { b };
    // In tufts, and with bare places between them.
    let lush = bumps(x, 29, seed ^ 92);
    let (least, most) = match land {
        Land::Vale => (0.12, 6.0),
        Land::Wood => (0.45, 5.0),
        Land::Barrows => (0.55, 5.0),
        Land::Mire => (0.3, 9.0),
        _ => return (0, GRASS),
    };
    if lush < least {
        return (0, GRASS);
    }
    let tall = (most * (0.35 + 0.65 * lush) * (0.35 + (r & 255) as f32 / 390.0)) as i32;
    let bloom = land == Land::Vale && tall > 1 && (r >> 9).is_multiple_of(if bumps(x, 60, seed ^ 93) > 0.55 { 4 } else { 23 });
    (tall, if bloom { PETAL } else { GRASS })
}

/// How dark or pale what grows is in a column, from 0 to 15: the lands are told
/// apart by it from afar.
fn hue(m: Mat, x: i32) -> i32 {
    let of = |land: Land| {
        let (turf, leaf, dirt) = match land {
            Land::Peaks => (4, 3, 4),
            Land::Barrows => (2, 4, 4),
            Land::Wood => (5, 1, 2),
            Land::Vale => (10, 8, 6),
            Land::Mire => (4, 4, 1),
            Land::Dunes => (7, 9, 11),
            Land::Cinders => (0, 2, 0),
        };
        match m {
            LEAF => leaf,
            DIRT | LOAM | TRUNK => dirt,
            _ => turf,
        }
    };
    let (a, b, t) = lands_at(x);
    let (a, b) = (of(a), of(b));
    a + ((b - a) as f32 * t).round() as i32
}

/// The shade of a cell of what the open country is made of.
pub(crate) fn tone(m: Mat, x: i32, y: i32, speck: i32) -> i32 {
    match m {
        TURF => hue(m, x) + (hash(x, 0, 9) % 4) as i32 + speck / 2,
        // Blades: some columns catch the light.
        GRASS => hue(m, x) - 1 + (hash(x, 1, 9) % 6) as i32 + speck / 2,
        PETAL => (hash(x.div_euclid(3), 2, 9) % 16) as i32,
        // Clods, with a stone here and there.
        DIRT => hue(m, x) + (hash(x.div_euclid(3), y.div_euclid(2), 10) % 4) as i32 + speck / 2,
        LOAM => 4 + hue(m, x) / 2 + speck,
        LEAF => {
            // Rows of little scallops, lit from above.
            let row = y.div_euclid(4);
            let dx = (x + row * 3 + (hash(0, row, 11) % 3) as i32).rem_euclid(7) - 3;
            let dip = y.rem_euclid(4) + dx * dx / 4;
            let clump = (hash(x.div_euclid(8), y.div_euclid(6), 12) % 4) as i32;
            hue(m, x) + clump + [5, 3, 1, 0, -1, -1, -2][dip.clamp(0, 6) as usize] + speck / 2
        }
        // Bark: long furrows.
        TRUNK => 3 + hue(m, x) / 2 + (hash(x, (y + (hash(x, 0, 13) % 9) as i32).div_euclid(11), 14) % 7) as i32 + speck / 2,
        FIRN => 9 + (hash(x.div_euclid(7), y.div_euclid(3), 15) % 4) as i32 + speck / 2,
        BASALT => {
            // Columns, broken across at all sorts of heights.
            let k = x.rem_euclid(9);
            let cut = (y + (hash(x.div_euclid(9), 0, 16) % 17) as i32).rem_euclid(17);
            if k == 0 || cut == 0 { 1 } else { 5 + (hash(x.div_euclid(9), 1, 16) % 4) as i32 + (k == 1) as i32 * 3 - (k > 6) as i32 * 2 + speck / 2 }
        }
        RIB => 6 + speck + (hash(x, y.div_euclid(3), 19) % 6) as i32,
        THATCH => 5 + (hash(x, y.div_euclid(5), 17) % 7) as i32 + speck - (y.rem_euclid(5) == 0) as i32 * 4,
        _ => 10 + speck / 2 + (hash(x.div_euclid(5), y.div_euclid(4), 18) % 3) as i32,
    }
}

/// A land to go by in a column, for whatever grows there: `r` tells which of the
/// two, where they mix.
pub(crate) fn land_by(x: i32, r: u32) -> Land {
    let (a, b, t) = lands_at(x);
    if (r & 1023) as f32 / 1024.0 >= t { a } else { b }
}
