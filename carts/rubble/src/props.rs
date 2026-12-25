//! Props: small pictures made of materials, that rigid bodies are made from.

use crate::cells::*;
use crate::gen::*;

/// A prop's width and height.
pub fn prop_size(p: Prop) -> (i32, i32) {
    match p {
        Prop::Crate => (16, 16),
        Prop::Barrel => (13, 17),
        Prop::Keg => (12, 12),
        Prop::Boulder => (21, 19),
        Prop::Urn => (10, 12),
        Prop::Chest => (20, 13),
        Prop::Coffin => (34, 13),
        Prop::Brazier => (15, 11),
        Prop::Cage => (19, 22),
        Prop::Statue => (13, 27),
        Prop::IceBlock => (18, 16),
        Prop::Shelf => (24, 30),
        Prop::Puffball => (15, 13),
        Prop::Cart => (24, 15),
        Prop::Plank => (60, 4),
        Prop::Gear => (19, 19),
        Prop::Sarcophagus => (16, 32),
    }
}

/// A statue's half width at each height: head, shoulders, robe, foot.
const STATUE: [i32; 27] = [1, 2, 2, 3, 3, 3, 2, 2, 5, 6, 6, 6, 5, 5, 5, 4, 4, 4, 4, 5, 5, 5, 5, 5, 6, 6, 6];

/// A prop's cells, row by row, with its width and height.
pub fn prop_cells(p: Prop, seed: u32) -> (i32, i32, Vec<u16>) {
    let (w, h) = prop_size(p);
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let rim = x.min(w - 1 - x).min(y).min(h - 1 - y);
            let speck = (hash(x, y, seed) & 3) as i32;
            let (dx, dy) = ((2 * x + 1 - w) as f32 / w as f32, (2 * y + 1 - h) as f32 / h as f32);
            // How far the outline bulges at this height.
            let round = |k: f32| dx.abs() <= 1.0 - k * dy * dy;
            let (m, s) = match p {
                Prop::Crate => {
                    let cross = (x - y).abs() < 2 || (x + y - 15).abs() < 2;
                    (WOOD, if rim < 2 { 11 + speck } else if cross { 9 + speck } else { 3 + (y % 4 == 0) as i32 * -2 + speck })
                }
                Prop::Barrel if !round(0.25) => (EMPTY, 0),
                Prop::Barrel if rim < 2 || !round(0.45) => (WOOD, if y % 5 == 2 { 1 } else { 6 + (x % 4) * 2 }),
                Prop::Barrel => (OIL, speck * 3),
                Prop::Keg => {
                    if dx * dx + dy * dy > 1.05 { (EMPTY, 0) } else { (KEG, if y == 3 || y == 8 { 1 } else { 8 + speck + (x < 4) as i32 * 3 }) }
                }
                Prop::Boulder => {
                    let wobble = 0.9 + 0.12 * ((seed & 7) as f32 + dx * 3.0 + dy * 2.0).sin();
                    if dx * dx + dy * dy > wobble { (EMPTY, 0) } else { (STONE, 9 - ((dx + dy) * 4.0) as i32 + speck) }
                }
                Prop::Urn => {
                    let half = [3, 2, 3, 4, 5, 5, 5, 5, 5, 4, 4, 3][y as usize];
                    let d = if x < 5 { 5 - x } else { x - 4 };
                    if d > half { (EMPTY, 0) } else if d < half - 1 && y > 3 && y < 10 { (COIN, speck * 5) } else { (CLAY, 13 - x + (y == 5) as i32 * -5) }
                }
                Prop::Chest => {
                    if rim == 0 && (x == 0 || x == w - 1) && y == 0 { (EMPTY, 0) }
                    else if y == 5 || x == 3 || x == w - 4 { if rim == 0 || y == 5 { (WOOD, 1) } else { (WOOD, 2) } }
                    else if rim >= 2 && y > 5 { (COIN, speck * 5) }
                    else { (WOOD, 9 + speck) }
                }
                Prop::Coffin => {
                    if rim < 3 || y == 5 { (STONE, if y == 5 { 1 } else { 9 + speck + (y == 0) as i32 * 3 }) }
                    else if (x / 2 + y) % 3 == 0 { (BONE, 10 + speck) }
                    else { (STONE, speck) }
                }
                // A clay bowl of coals on a foot. The oil in it feeds the
                // blaze when it breaks.
                Prop::Brazier => {
                    let half = [5, 7, 7, 7, 7, 6, 5, 3, 2, 4, 5][y as usize];
                    let d = (x - 7).abs();
                    if d > half || y == 0 && (x + seed as i32) % 3 == 0 { (EMPTY, 0) }
                    else if y < 2 && d < 7 { (EMBER, 8 + speck * 2) }
                    else if y < 5 && d < half - 1 { if speck == 0 { (FIRE, 10) } else { (OIL, speck * 4) } }
                    else { (CLAY, if y == 2 || y == 9 { 12 } else { 6 - x / 3 + speck }) }
                }
                Prop::Cage => {
                    let bar = x % 6 == 0;
                    if y < 3 { if (x - 9).abs() < 2 + y * 3 { (IRON, 12 - y * 2) } else { (EMPTY, 0) } }
                    else if y == 3 || y >= h - 2 || y == 12 && bar { (IRON, 11 + speck / 2) }
                    else if bar { (IRON, 7 + speck + (x == 0) as i32 * 3) }
                    // Whoever was in it.
                    else if y >= h - 5 && (x - 9).abs() < 5 - (h - 3 - y) { (BONE, 9 + speck) }
                    else { (EMPTY, 0) }
                }
                Prop::Statue => {
                    let half = STATUE[y as usize];
                    if (x - 6).abs() > half { (EMPTY, 0) }
                    else if y > 23 { (STONE, if y == 24 { 12 } else { 4 + speck / 2 }) }
                    else if y == 4 && (x == 5 || x == 8) { (STONE, 0) }
                    else {
                        let fold = y > 13 && (x + y / 6) % 3 == 0;
                        (STONE, 11 - (x - 3) + speck / 2 - fold as i32 * 3 - (y == 8 || y == 13) as i32 * 3)
                    }
                }
                Prop::IceBlock => {
                    let glint = (x + y) % 9 == 3 || (x + y) % 9 == 4 && y < 7;
                    if rim == 0 && (x < 1 || x == w - 1) && (y == 0 || y == h - 1) { (EMPTY, 0) } else { (ICE, if rim == 0 { 13 } else if glint { 15 } else { 5 + speck }) }
                }
                Prop::Shelf => {
                    // Books between the boards, in all sorts of shades.
                    let (row, at) = (y / 7, y % 7);
                    if x < 2 || x >= w - 2 || at == 0 || y >= h - 1 { (WOOD, if at == 0 { 12 } else { 7 + speck }) }
                    else {
                        let n = hash(x / 2 + (x / 5), row, seed);
                        if at <= (n % 3) as i32 { (WOOD, 0) } else { (BEAM, [2, 14, 6, 10, 4][(n >> 4) as usize % 5] + (x % 2) * 2) }
                    }
                }
                Prop::Puffball => {
                    let d = dx * dx + dy * dy;
                    if d > 1.02 { (EMPTY, 0) } else if d > 0.5 { (FUNGUS, 12 - ((dx + dy) * 3.0) as i32 - (speck == 0) as i32 * 5) } else { (SPORE, speck * 4) }
                }
                Prop::Cart => {
                    let wheel = [6, 17].iter().any(|c| (x - c).abs() < 4 && y > 9 && (x - c).pow(2) + (y - 12).pow(2) < 10);
                    if wheel { (IRON, if y == 12 && (x == 6 || x == 17) { 14 } else { 2 + speck }) }
                    else if y > 11 { (EMPTY, 0) }
                    else if y < 2 && x > 2 && x < w - 3 { if (hash(x / 3, 0, seed) & 1) as i32 > y - 1 { (ORE, speck * 5) } else { (EMPTY, 0) } }
                    else if x < y / 4 || x >= w - y / 4 { (EMPTY, 0) }
                    else if y < 9 && x > 3 && x < w - 4 && y > 1 { if y < 4 { (ORE, speck * 5) } else { (IRON, 5 + speck / 2 + (x % 7 == 0) as i32 * 5) } }
                    else { (IRON, if y == 2 || y == 11 { 12 } else { 8 }) }
                }
                Prop::Gear => {
                    // A rim with eight teeth, a hub, and four spokes in front of
                    // a dark web: a full disc rolls, a pierced one would not.
                    let (cx, cy) = (x as f32 - 9.0, y as f32 - 9.0);
                    let (d, a) = (cx.hypot(cy), cy.atan2(cx));
                    let tooth = (a * 8.0 + (seed & 3) as f32).cos() > 0.1;
                    let spoke = cx.abs() < 1.6 || cy.abs() < 1.6;
                    if d > 9.6 || d > 8.2 && !tooth { (EMPTY, 0) }
                    else if (3.4..5.4).contains(&d) && !spoke { (BRASS, speck / 2) }
                    else { (BRASS, if d < 1.5 { 1 } else { 8 - (cx + cy) as i32 / 3 + speck }) }
                }
                Prop::Sarcophagus => {
                    // A long lid with a painted face; whoever is in it is bone.
                    let half = [4, 5, 6, 6, 6, 5, 6, 7, 8, 8][(y as usize).min(9)] - (y > 26) as i32;
                    let d = if x < 8 { 8 - x } else { x - 7 };
                    if d > half { (EMPTY, 0) }
                    else if (2..6).contains(&y) && d < 4 { if y == 3 && (d == 2) { (CLAY, 0) } else { (CLAY, 13) } }
                    else if y > 10 && d < half - 2 && y < h - 3 { if y % 5 == 0 { (BONE, 4) } else { (BONE, 9 + speck) } }
                    else { (SANDSTONE, if y % 6 == 1 { 4 } else { 9 + speck - x / 6 }) }
                }
                Prop::Plank => (WOOD, if y == 0 { 12 } else { 5 + (hash(x / 11, y, seed) % 4) as i32 + speck / 2 }),
            };
            out.push(if m == EMPTY { 0 } else { cell(m, s.clamp(0, 15) as u8) });
        }
    }
    (w, h, out)
}
