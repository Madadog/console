//! What is underfoot: a sheet of tiles for each place, a sheet of the eight
//! things a word can make the ground of, and a sheet of pencil edges.
//!
//! Every texture is 4x4 tiles and repeats, so nothing shows its grid. The
//! eight kinds have to be told apart at a glance and without their colours:
//!
//! | | |
//! |---|---|
//! | bramble | dark loops, thorns, berries |
//! | water | flat, with level glints that slide |
//! | snow | the palest thing there is, nearly blank |
//! | paper | sheets at angles, with writing on |
//! | glass | the floor shows through; slanted shines, a frame |
//! | ember | black crust, bright cracks |
//! | smoke | no edges at all: puffs that drift over everything |
//! | wind | the floor shows through; long streaks going its way |

use crate::art::*;
use crate::maps;
use crate::words::Matter;
use crate::world::*;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

const FLOOR: u8 = 1;
const SOFT: u8 = 17;
const TOP: u8 = 33;
const FACE: u8 = 49;
const CLIFF: u8 = 57;
const DEEP: u8 = 65;
const UNDER_WALL: u8 = 73;
/// How many pictures the moving kinds go round.
const TURNS: usize = 4;

/// The colours of a place: floor, its other floor, wall top, wall face, and
/// the light there is without any lamps.
pub struct Paint {
    pub floor: u32,
    pub soft: u32,
    pub top: u32,
    pub face: u32,
    pub dusk: u32,
}

pub fn paint_of(place: usize) -> Paint {
    let p = |floor, soft, top, face, dusk| Paint { floor: hex(floor), soft: hex(soft), top: hex(top), face: hex(face), dusk: hex(dusk) };
    match place {
        0 => p(0x9a95a2, 0x8a8494, 0x4e4a5e, 0x6f9484, 0x3a3848),
        1 => p(0x74804a, 0x7c5a3c, 0x3c6a40, 0x3a5c38, 0x5a6280),
        2 => p(0x7c8498, 0x6c7488, 0x4c4a5e, 0x8c5a50, 0x525a78),
        3 => p(0x94683f, 0x7a3440, 0x5e3f2a, 0x8a5c36, 0x584c44),
        4 => p(0xc4d6d2, 0x9cc8c8, 0x5c929c, 0xd8e6e4, 0x4a5e68),
        5 => p(0x6e5e5c, 0xa07a54, 0x463638, 0x8a4630, 0x5e4a4c),
        6 => p(0x707e98, 0x707e98, 0x3e4660, 0x58627c, 0x707c98),
        _ => p(0xf6f1e4, 0xf6f1e4, 0xe8e0cc, 0xe8e0cc, 0xffffff),
    }
}

fn hatchy(x: i32, y: i32) -> i32 {
    // Pencil under the colour: slanted, uneven.
    if (x + y).rem_euclid(5) == 0 && noise(x as f32 / 6.0, y as f32 / 6.0, 10, 9) > 0.45 { -7 } else { 0 }
}

/// One pixel of a place's floor. `x`, `y` 0-63.
fn floor_px(place: usize, x: i32, y: i32, c: &Paint) -> u32 {
    let n = noise(x as f32 / 8.0, y as f32 / 8.0, 8, 1);
    let fine = chance(x, y);
    let base = 88 + (n * 20.0) as i32 + (fine * 7.0) as i32 + hatchy(x, y);
    match place {
        1 => {
            // Trodden grass, thin in places, and small flowers.
            let worn = noise(x as f32 / 16.0, y as f32 / 16.0, 4, 3);
            let g = mix(c.floor, hex(0x8a7048), ((worn - 0.45) * 3.0).clamp(0.0, 0.85));
            let blade = hash(x, y / 3).is_multiple_of(19) && worn < 0.6;
            if hash(x / 2, y / 2 + 900).is_multiple_of(331) {
                return hex(0xe8dcb0);
            }
            shade(g, base + if blade { 16 } else { 0 })
        }
        2 => {
            // Flags, wet.
            let row = y / 16;
            let joint = y % 16 == 0 || (x + row % 2 * 16) % 32 == 0;
            let slab = (hash((x + row % 2 * 16) / 32 % 2, row) % 10) as i32;
            shade(c.floor, if joint { 58 } else { base - 6 + slab + if y % 16 == 1 { 9 } else { 0 } })
        }
        3 => {
            // Parquet, in fours.
            let (bx, by) = (x / 16, y / 16);
            let across = (bx + by) % 2 == 0;
            let (u, v) = if across { (x, y) } else { (y, x) };
            let strip = v / 4;
            let joint = v % 4 == 0 || u % 16 == 0;
            let grain = noise(u as f32 / 6.0, strip as f32 * 1.7 + (bx * 3 + by) as f32, 16, 5);
            shade(c.floor, if joint { 66 } else { 82 + (grain * 24.0) as i32 + hatchy(x, y) })
        }
        4 => {
            let joint = x % 8 == 0 || y % 8 == 0;
            let tile = (hash(x / 8, y / 8 + 40) % 9) as i32;
            shade(c.floor, if joint { 72 } else { 88 + tile + if x % 8 == 1 || y % 8 == 1 { 5 } else { 0 } })
        }
        5 => {
            // Iron plates with a tread, and soot.
            let (px, py) = (x % 32, y % 32);
            let seam = px == 0 || py == 0;
            let rivet = (px == 3 || px == 29) && (py == 3 || py == 29);
            let tread = (x + y * 2) % 8 == 0 && (x / 4 + y / 4) % 2 == 0;
            let soot = noise(x as f32 / 16.0, y as f32 / 16.0, 4, 6);
            shade(c.floor, if seam { 50 } else if rivet { 128 } else { base - (soot * 26.0) as i32 + if tread { 11 } else { 0 } })
        }
        6 => {
            // Stiff grass under a skin of frost.
            let frost = noise(x as f32 / 10.6, y as f32 / 10.6, 6, 4);
            let g = mix(c.floor, hex(0xa9b6cc), ((frost - 0.5) * 2.0).clamp(0.0, 0.55));
            let blade = hash(x, y / 4 + 70).is_multiple_of(13);
            shade(g, base + if blade { -14 } else { 0 })
        }
        7 => shade(c.floor, 99),
        _ => {
            // Terrazzo.
            let chip = hash(x / 2, y / 2 + 300) % 23;
            let k = if chip == 0 { 20 } else if chip == 1 { -22 } else { 0 };
            shade(c.floor, base - 6 + k)
        }
    }
}

/// The other floor: beds, stairs, sand. Stands for `%` in a map.
fn soft_px(place: usize, x: i32, y: i32, c: &Paint) -> u32 {
    let fine = (chance(x, y) * 12.0) as i32;
    match place {
        1 => {
            // Dug earth, in rows, with something coming up.
            let row = y % 8;
            let k = [70, 80, 96, 108, 110, 100, 86, 74][row as usize];
            let (gx, gy) = (x % 8 - 4, row - 3);
            if gx.abs() + gy.abs() < 2 + (hash(x / 8, y / 8) % 2) as i32 {
                return shade(hex(0x6a9a4a), 90 + fine);
            }
            shade(c.soft, k + fine)
        }
        0 => {
            // Steps, each a little darker than the one above.
            let s = y % 8;
            shade(c.soft, if s == 0 { 118 } else if s >= 6 { 58 } else { 92 - s * 3 + fine / 2 })
        }
        5 => {
            // Moulding sand, raked.
            shade(c.soft, 86 + fine + if (y + (x / 16 % 2) * 2) % 4 == 0 { -14 } else { 0 })
        }
        _ => shade(floor_px(place, x, y, c), 84),
    }
}

fn top_px(place: usize, x: i32, y: i32, c: &Paint) -> u32 {
    let n = noise(x as f32 / 8.0, y as f32 / 8.0, 8, 12);
    let fine = (chance(x, y + 77) * 10.0) as i32;
    match place {
        1 => {
            // Hedge: leaves catch the light one at a time.
            let leaf = hash(x / 2, y / 2 + 11) % 6;
            shade(c.top, 62 + (n * 44.0) as i32 + if leaf == 0 { 34 } else { 0 })
        }
        3 => shade(c.top, 74 + fine + if y % 16 == 0 || x % 32 == 0 { -20 } else { 0 }),
        6 => {
            let cap = noise(x as f32 / 10.6, y as f32 / 10.6, 6, 14);
            shade(mix(c.top, hex(0xb8c4da), ((cap - 0.5) * 2.2).clamp(0.0, 0.42)), 78 + (n * 26.0) as i32)
        }
        _ => shade(c.top, 78 + (n * 16.0) as i32 + fine / 2 + hatchy(x, y)),
    }
}

/// The front of a wall: 16 high, 128 long.
fn face_px(place: usize, x: i32, y: i32, c: &Paint) -> u32 {
    let fine = (chance(x, y + 191) * 10.0) as i32;
    let fall = 104 - y * 2;
    match place {
        0 => {
            // Gloss paint to the shoulder, cream above.
            if y < 5 { shade(hex(0xc4bca8), 86 + fine) } else if y == 5 { hex(0x2c3a36) } else { shade(c.face, fall - 4 + fine) }
        }
        1 => {
            let leaf = hash(x / 2, y / 2 + 31) % 5;
            shade(c.face, 100 - y * 4 + if leaf == 0 { 30 } else { 0 } + fine)
        }
        2 => {
            // Glazed brick, a cream band.
            let row = y / 4;
            let joint = y % 4 == 3 || (x + row % 2 * 4) % 8 == 0;
            let col = if row == 1 { hex(0xb8ae98) } else { c.face };
            shade(col, if joint { 58 } else { fall - 8 + (hash((x + row % 2 * 4) / 8, row) % 16) as i32 })
        }
        3 => {
            // Books. Nobody has looked at these for a while.
            if y < 2 || y == 15 {
                return shade(c.face, if y == 0 { 120 } else { 70 });
            }
            let (mut at, mut i) = (0, 0);
            loop {
                let wide = 2 + (hash(i, 5) % 3) as i32;
                if x < at + wide {
                    let tall = 3 + (hash(i, 6) % 4) as i32;
                    if y < tall {
                        return hex(0x1c120c);
                    }
                    let spine = [0x8a3a34, 0x3c5a4a, 0x6a5a88, 0xa88a4c, 0x40506e, 0x7a4a34, 0x94866c][(hash(i, 7) % 7) as usize];
                    let edge = x == at + wide - 1;
                    let band = wide > 2 && (y == tall + 2 || y == 12);
                    return shade(hex(spine), if edge { 56 } else if band { 130 } else { 92 + fine });
                }
                at += wide;
                i += 1;
            }
        }
        4 => {
            let joint = x % 8 == 0 || y % 8 == 7;
            let col = if (4..7).contains(&y) { hex(0x3a8ca0) } else { c.face };
            shade(col, if joint { 70 } else { fall - 4 + fine / 2 })
        }
        5 => {
            let row = y / 4;
            let joint = y % 4 == 3 || (x + row % 2 * 5) % 11 == 0;
            let sooty = noise(x as f32 / 9.0, y as f32 / 9.0, 14, 8);
            shade(c.face, if joint { 46 } else { fall - (sooty * 40.0) as i32 + fine })
        }
        6 => {
            let crack = noise(x as f32 / 5.3, y as f32 / 9.0, 24, 7);
            shade(c.face, fall + (crack * 44.0) as i32 - 24 + if y < 3 { 46 } else { 0 })
        }
        _ => shade(c.face, 100),
    }
}

/// The side of a drop, just under the edge you'd step off.
fn cliff_px(place: usize, x: i32, y: i32, c: &Paint) -> u32 {
    let far = 1.0 - y as f32 / 15.0;
    let from = match place {
        2 => shade(hex(0x5a5060), 90),
        4 => shade(hex(0x3a7c88), 90),
        _ => face_px(place, x, y, c),
    };
    let from = if y == 0 { shade(c.floor, 125) } else { from };
    al(from, (far * far * 235.0) as i32)
}

/// Nothing down there, but a ruled line, as there would be on a page.
fn deep_px(x: i32, y: i32) -> u32 {
    let speck = hash(x, y + 555) % 97;
    if speck == 0 { al(LEAD, 26) } else { 0 }
}

pub fn place_sheet(place: usize) -> Pic {
    let mut p = Pic::new(256, 80);
    let c = paint_of(place);
    let mut tile = |id: u8, u0: i32, v0: i32, f: &dyn Fn(i32, i32) -> u32| {
        let (tx, ty) = (id as i32 % 16 * 16, id as i32 / 16 * 16);
        for y in 0..16 {
            for x in 0..16 {
                p.set(tx + x, ty + y, f(u0 + x, v0 + y));
            }
        }
    };
    for i in 0..16u8 {
        let (u, v) = (i as i32 % 4 * 16, i as i32 / 4 * 16);
        tile(FLOOR + i, u, v, &|x, y| floor_px(place, x, y, &c));
        tile(SOFT + i, u, v, &|x, y| soft_px(place, x, y, &c));
        tile(TOP + i, u, v, &|x, y| top_px(place, x, y, &c));
    }
    for i in 0..8u8 {
        tile(FACE + i, i as i32 * 16, 0, &|x, y| face_px(place, x, y, &c));
        tile(CLIFF + i, i as i32 * 16, 0, &|x, y| cliff_px(place, x, y, &c));
        tile(DEEP + i, i as i32 * 16, 0, &deep_px);
    }
    tile(UNDER_WALL, 0, 0, &|_, y| al(hex(0x05040c), 120 - y * 14));
    p
}

// ------------------------------------------------------------ what words make

/// One pixel of a kind of ground, `x`, `y` 0-63, `t` which turn of [`TURNS`].
fn matter_px(m: Matter, x: i32, y: i32, t: i32, wind: (i32, i32)) -> u32 {
    let fine = chance(x, y);
    match m {
        // Bramble and paper are drawn on top of this, in strokes.
        Matter::Bramble => {
            let n = noise(x as f32 / 8.0, y as f32 / 8.0, 8, 21);
            shade(hex(0x2c3a30), 66 + (n * 40.0) as i32 + (fine * 12.0) as i32)
        }
        Matter::Water => {
            let n = noise(x as f32 / 16.0, y as f32 / 16.0, 4, 22);
            let c = mix(hex(0x1f5a86), hex(0x2f7ea6), n);
            // Level glints. They slide sideways as it turns.
            let row = y / 4;
            let u = (x + t * 4 * if row % 2 == 0 { 1 } else { -1 } + (hash(row, 3) % 64) as i32).rem_euclid(64);
            let long = 5 + (hash(row, 4) % 9) as i32;
            let glint = y % 4 == 1 && hash(row, 5) % 3 != 0 && (u < long || (32..32 + long / 2).contains(&u));
            if glint { hex(0x9ad8ea) } else { shade(c, 92 + (fine * 6.0) as i32) }
        }
        Matter::Snow => {
            let n = noise(x as f32 / 12.8, y as f32 / 12.8, 5, 23);
            let dent = noise(x as f32 / 6.4, y as f32 / 6.4, 10, 24);
            let c = mix(hex(0xd4def0), hex(0xf8fbff), n * 1.4);
            // Sparkle: a few points, a different few each turn.
            if hash(x + t * 131, y) % 409 == 0 {
                return hex(0xffffff);
            }
            shade(c, if dent > 0.8 { 96 } else { 100 })
        }
        Matter::Paper => shade(hex(0xc9bd9f), 78 + (fine * 8.0) as i32),
        Matter::Glass => {
            // Mostly the floor, in panes. Shines at a slant.
            if x % 16 == 0 || y % 16 == 0 {
                return al(hex(0xd8f0f4), 120);
            }
            let d = (x + y).rem_euclid(32);
            let run = noise(x as f32 / 16.0, y as f32 / 16.0, 4, 26);
            if (d == 4 || d == 5 || d == 8) && run > 0.35 { al(hex(0xf4feff), 210) } else { al(hex(0x9ce0ee), 92) }
        }
        Matter::Ember => {
            // Cells of crust; between them, where it is still going.
            let (mut near, mut next) = (99.0f32, 99.0f32);
            let (cx, cy) = (x / 8, y / 8);
            for j in -1..=1 {
                for i in -1..=1 {
                    let (gx, gy) = ((cx + i).rem_euclid(8), (cy + j).rem_euclid(8));
                    let px = (cx + i) as f32 * 8.0 + 1.0 + chance(gx, gy + 400) * 6.0;
                    let py = (cy + j) as f32 * 8.0 + 1.0 + chance(gx + 50, gy + 400) * 6.0;
                    let d = (px - x as f32).hypot(py - y as f32);
                    if d < near {
                        next = near;
                        near = d;
                    } else if d < next {
                        next = d;
                    }
                }
            }
            let gap = next - near;
            let beat = 0.75 + 0.25 * sin(t as f32 * core::f32::consts::FRAC_PI_2 + noise(x as f32 / 16.0, y as f32 / 16.0, 4, 27) * 6.0);
            if gap < 1.0 {
                mix(hex(0xc83c10), hex(0xffd868), beat * (1.1 - gap * 0.6))
            } else if gap < 2.2 {
                mix(hex(0x4a1410), hex(0xd84a18), beat * (2.2 - gap) * 0.8)
            } else {
                shade(hex(0x2a1c20), 80 + (fine * 34.0) as i32)
            }
        }
        // The puffs go on last, over whoever is in it.
        Matter::Smoke => {
            let n = noise(x as f32 / 16.0 + t as f32, y as f32 / 16.0, 4, 28);
            // Dark at the bottom of it, for the puffs to stand out against.
            al(mix(hex(0x24222e), hex(0x45424f), n), 205)
        }
        Matter::Wind => {
            let (u, v) = if wind.0 != 0 { (x * wind.0, y) } else { (y * wind.1, x) };
            let row = v / 3;
            let at = (u - t * 16 + (hash(row, 41) % 64) as i32).rem_euclid(64);
            let long = 14 + (hash(row, 42) % 22) as i32;
            if v % 3 == 1 && hash(row, 43) % 5 < 3 && at < long {
                // Brighter at the front.
                al(hex(0xf0faff), 40 + at * 190 / long)
            } else {
                al(hex(0x9cc0d8), 34)
            }
        }
    }
}

/// Eight rows of sixteen tiles.
fn matter_sheet(t: i32, wind: (i32, i32)) -> Pic {
    let mut p = Pic::new(256, 128);
    let mut tex = Pic::new(64, 64);
    for m in Matter::ALL {
        for y in 0..64 {
            for x in 0..64 {
                tex.set(x, y, matter_px(m, x, y, t, wind));
            }
        }
        if m == Matter::Bramble {
            bramble(&mut tex);
        }
        if m == Matter::Paper {
            sheets(&mut tex);
        }
        for i in 0..16 {
            for y in 0..16 {
                for x in 0..16 {
                    p.set(i * 16 + x, m as i32 * 16 + y, tex.get(i % 4 * 16 + x, i / 4 * 16 + y));
                }
            }
        }
    }
    p
}

/// Loops of it, thick and then thin, with thorns.
fn bramble(p: &mut Pic) {
    let at = |p: &mut Pic, x: f32, y: f32, c: u32| p.set(floor(x).rem_euclid(64), floor(y).rem_euclid(64), c);
    for i in 0..26 {
        let r = |k: i32| chance(i, k + 800);
        let (mut x, mut y, mut a) = (r(1) * 64.0, r(2) * 64.0, r(3) * core::f32::consts::TAU);
        let bend = (r(4) - 0.5) * 0.34;
        let c = mix(hex(0x2c4a30), hex(0x7a9a58), i as f32 / 26.0);
        for s in 0..34 {
            at(p, x, y + 1.0, hex(0x10140f));
            at(p, x, y, c);
            if i > 12 && s % 5 == 2 {
                let k = if s % 2 == 0 { 1.0 } else { -1.0 };
                at(p, x - sin(a) * k, y + cos(a) * k, shade(c, 130));
            }
            if i > 16 && s % 17 == 9 {
                for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    at(p, x + dx as f32, y + dy as f32, if dx + dy == 0 { hex(0xe8607a) } else { hex(0x8a2844) });
                }
            }
            x += cos(a);
            y += sin(a);
            a += bend;
        }
    }
}

/// Sheets of it, any way up, with lines on.
fn sheets(p: &mut Pic) {
    for i in 0..22 {
        let r = |k: i32| chance(i, k + 900);
        let (cx, cy, a) = (r(1) * 64.0, r(2) * 64.0, (r(3) - 0.5) * 1.5);
        let (ca, sa) = (cos(a), sin(a));
        let tone = 84 + (r(4) * 20.0) as i32;
        for j in -13..=13 {
            for k in -11..=11 {
                let (u, v) = (k as f32 * ca + j as f32 * sa, -(k as f32) * sa + j as f32 * ca);
                if u.abs() > 7.0 || v.abs() > 9.5 {
                    continue;
                }
                let edge = u.abs() > 6.0 || v.abs() > 8.6;
                let row = floor(v + 40.0);
                let ruled = row % 3 == 0 && u.abs() < 5.0 && v.abs() < 7.0 && !(row % 9 == 0 && u > 1.0);
                let c = if edge && (u > 6.0 || v > 8.6) {
                    shade(hex(0x9a8c70), 74)
                } else if ruled {
                    shade(hex(0x9a94a0), tone)
                } else {
                    shade(hex(0xf0e8d2), tone)
                };
                p.set(floor(cx + k as f32).rem_euclid(64), floor(cy + j as f32).rem_euclid(64), c);
            }
        }
    }
}

// ----------------------------------------------------------------- the pencil

/// Edges, one tile for each set of sides (1 right, 2 left, 4 below, 8 above).
/// Four hands of blank A (a firm line gone over twice), four of blank B (short
/// strokes), and two of plain outline for walls.
fn pencil_sheet() -> Pic {
    let mut p = Pic::new(256, 160);
    for hand in 0..10 {
        for mask in 0..16 {
            let (ox, oy) = (mask * 16, hand * 16);
            let kind = hand / 4;
            for side in 0..4 {
                if mask & (1 << side) == 0 {
                    continue;
                }
                let strokes = if kind == 0 { 2 } else { 1 };
                for s in 0..strokes {
                    for i in 0..16 {
                        let wave = noise(i as f32 / 5.0 + hand as f32 * 3.3, (side * 7 + s * 3) as f32, 40, 50);
                        let off = floor(wave * 2.2) + s;
                        let (x, y) = match side {
                            0 => (15 - off, i),
                            1 => (off, i),
                            2 => (i, 15 - off),
                            _ => (i, off),
                        };
                        let press = 0.6 + 0.4 * chance(i / 3 + hand * 9, side + s * 5);
                        let a = match kind {
                            0 => (if s == 0 { 200.0 } else { 90.0 }) * press,
                            // Dashes, with the pencil lifted between.
                            1 if i % 6 >= 4 => 0.0,
                            1 => 215.0 * press,
                            _ => 105.0 * press,
                        };
                        p.over(ox + x, oy + y, al(LEAD, a as i32));
                    }
                }
            }
        }
    }
    p
}

// ------------------------------------------------------------------ the layers

/// Everything needed to draw the ground of one place.
pub struct Stage {
    place: usize,
    sheet: Pic,
    made: Vec<Pic>,
    pencil: Pic,
    puff: Pic,
    ids: Vec<u8>,
}

/// Tiles across and down that can be on the screen at once.
const TW: i32 = 22;
const TH: i32 = 13;

fn is_wall(t: Tile) -> bool {
    matches!(t, Tile::Wall | Tile::Void)
}

impl Stage {
    pub fn new(place: usize) -> Stage {
        let wind = maps::dream(place).wind;
        // A puff, soft all round.
        let mut puff = Pic::new(40, 32);
        for y in 0..32 {
            for x in 0..40 {
                let d = ((x as f32 - 19.5) / 20.0).hypot((y as f32 - 15.5) / 16.0);
                let n = noise(x as f32 / 7.0, y as f32 / 7.0, 9, 60);
                let k = (1.0 - d + (n - 0.5) * 0.5).clamp(0.0, 1.0);
                // Lit from above, and thick enough to have an edge.
                let up = (n * 0.7 + (18 - y) as f32 / 26.0).clamp(0.0, 1.0);
                puff.set(x, y, al(mix(hex(0x4c4a5a), hex(0xdcd8e4), up), ((k * 1.7).min(1.0) * 190.0) as i32));
            }
        }
        Stage {
            place,
            sheet: place_sheet(place),
            made: (0..TURNS).map(|t| matter_sheet(t as i32, wind)).collect(),
            pencil: pencil_sheet(),
            puff,
            ids: vec![0; (TW * TH) as usize],
        }
    }
    pub fn place(&self) -> usize {
        self.place
    }

    fn layer(&mut self, cam: (i32, i32), f: impl Fn(i32, i32) -> u8) -> (i32, i32) {
        let (x0, y0) = (cam.0.div_euclid(16), cam.1.div_euclid(16));
        for j in 0..TH {
            for i in 0..TW {
                self.ids[(j * TW + i) as usize] = f(x0 + i, y0 + j);
            }
        }
        (x0 * 16, y0 * 16)
    }

    /// The place itself: floors, walls and drops.
    pub fn draw_place(&mut self, m: &Map, cam: (i32, i32)) {
        let at = self.layer(cam, |x, y| {
            let v4 = ((y & 3) * 4 + (x & 3)) as u8;
            let v8 = (x & 7) as u8;
            match m.tile(x, y) {
                Tile::Void => 0,
                Tile::Wall => {
                    let below = m.tile(x, y + 1);
                    if !is_wall(below) {
                        return FACE + v8;
                    }
                    // Walls more than two deep are just the page.
                    let near = (-2..=3).any(|j| (-2..=2).any(|i| !is_wall(m.tile(x + i, y + j))));
                    if near { TOP + v4 } else { 0 }
                }
                Tile::Drop => {
                    if matches!(m.tile(x, y - 1), Tile::Drop | Tile::Wall | Tile::Void) { DEEP + v8 } else { CLIFF + v8 }
                }
                Tile::Soft => SOFT + v4,
                _ => FLOOR + v4,
            }
        });
        self.sheet.image().use_as_sheet(16, 16);
        map(&self.ids, TW, 0, 0, TW, TH, at.0, at.1, 0);
        // A shadow where a wall meets the floor.
        let at = self.layer(cam, |x, y| {
            let floor = !matches!(m.tile(x, y), Tile::Wall | Tile::Void | Tile::Drop);
            if floor && matches!(m.tile(x, y - 1), Tile::Wall) { UNDER_WALL } else { 0 }
        });
        map(&self.ids, TW, 0, 0, TW, TH, at.0, at.1, 0);
    }

    /// What words have made. `skip` says which tiles are being redrawn just
    /// now, and will be drawn on their own.
    pub fn draw_made(&mut self, m: &Map, cam: (i32, i32), t: u32, skip: &dyn Fn(i32, i32) -> bool) {
        let at = self.layer(cam, |x, y| match m.ground(x, y) {
            Ground::Made(k) if !skip(x, y) => made_id(k, x, y),
            _ => 255,
        });
        self.made[(t / 9) as usize % TURNS].image().use_as_sheet(16, 16);
        map(&self.ids, TW, 0, 0, TW, TH, at.0, at.1, 255);
    }

    /// One tile of it, cut to `keep` of its height, or faded.
    pub fn draw_one(&self, k: Matter, x: i32, y: i32, t: u32, alpha: i32) {
        let id = made_id(k, x, y) as i32;
        let m = Xform::translate((x * 16) as f32, (y * 16) as f32);
        self.made[(t / 9) as usize % TURNS].image().draw_part_xf(id % 16 * 16, id / 16 * 16, 16, 16, &m, al(!0, alpha), 0);
    }

    /// The pencil: round blanks firmly, round walls faintly.
    pub fn draw_pencil(&mut self, m: &Map, cam: (i32, i32)) {
        let view = self.place == 6;
        let at = self.layer(cam, |x, y| {
            let me = m.tile(x, y);
            let hand = (hash(x, y) & 3) as u8;
            let sides = |out: &dyn Fn(Tile) -> bool| {
                out(m.tile(x + 1, y)) as u8
                    | (out(m.tile(x - 1, y)) as u8) << 1
                    | (out(m.tile(x, y + 1)) as u8) << 2
                    | (out(m.tile(x, y - 1)) as u8) << 3
            };
            match me {
                Tile::Blank(b) => (b * 4 + hand) * 16 + sides(&|t| t != me),
                // The view from the hill has nothing round it.
                Tile::Wall if view && y < 6 => 0,
                Tile::Wall => (8 + (hand & 1)) * 16 + sides(&|t| !is_wall(t)),
                Tile::Drop => (8 + (hand & 1)) * 16 + sides(&|t| t != me && !is_wall(t)),
                _ => 0,
            }
        });
        self.pencil.image().use_as_sheet(16, 16);
        // Tile 0 of every row is a set of no sides: nothing there to skip.
        map(&self.ids, TW, 0, 0, TW, TH, at.0, at.1, 0);
    }

    /// Smoke, over whoever is standing in it. It thins near `eye`.
    pub fn draw_smoke(&self, m: &Map, cam: (i32, i32), t: u32, eye: (f32, f32)) {
        let img = self.puff.image();
        let (x0, y0) = (cam.0.div_euclid(16), cam.1.div_euclid(16));
        for y in y0 - 1..y0 + TH {
            for x in x0 - 1..x0 + TW {
                if m.ground(x, y) != Ground::Made(Matter::Smoke) {
                    continue;
                }
                let h = hash(x, y);
                let a = t as f32 * 0.018 + (h % 628) as f32 / 100.0;
                let (px, py) = (x as f32 * 16.0 + 8.0 + sin(a) * 5.0, y as f32 * 16.0 + 6.0 + cos(a * 1.3) * 3.0);
                let d = (px - eye.0).hypot(py - eye.1);
                let k = ((d - 14.0) / 26.0).clamp(0.25, 1.0);
                let s = 0.85 + 0.12 * sin(a * 0.7);
                let m = Xform::translate(-20.0, -16.0).scale(s, s).then_translate(px, py);
                img.draw_xf(&m, al(!0, (k * 190.0) as i32), 0);
            }
        }
    }

    /// Curls of it going up, in pencil: so that it is smoke without its grey.
    pub fn draw_curls(&self, m: &Map, cam: (i32, i32), t: u32, eye: (f32, f32)) {
        let (x0, y0) = (cam.0.div_euclid(16), cam.1.div_euclid(16));
        for y in y0..y0 + TH {
            for x in x0..x0 + TW {
                let h = hash(x, y + 77);
                if m.ground(x, y) != Ground::Made(Matter::Smoke) || h % 5 > 2 {
                    continue;
                }
                let k = ((t + (h >> 4 & 0xff)) % 150) as f32 / 150.0;
                let (px, py) = (x as f32 * 16.0 + 8.0, y as f32 * 16.0 + 15.0 - k * 16.0);
                let near = (((px - eye.0).hypot(py - eye.1) - 14.0) / 26.0).clamp(0.2, 1.0);
                let c = al(hex(0xf0ecf6), (sin(k * core::f32::consts::PI) * 210.0 * near) as i32);
                let way = if h & 8 == 0 { 1.0 } else { -1.0 };
                // A tail, and then round and in.
                let mut last = (px - way * 5.0, py + 6.0);
                for i in 0..11 {
                    let a = i as f32 * 0.72 - 1.2;
                    let r = 5.4 - i as f32 * 0.42;
                    let p = (px + way * cos(a + 1.57) * r, py - sin(a + 1.57) * -r);
                    line(last.0 as i32, last.1 as i32, p.0 as i32, p.1 as i32, c);
                    last = p;
                }
            }
        }
    }
}

fn made_id(k: Matter, x: i32, y: i32) -> u8 {
    k as u8 * 16 + ((y & 3) * 4 + (x & 3)) as u8
}
