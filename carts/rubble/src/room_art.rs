//! Pictures for the rooms: back walls and what hangs on them, places to use,
//! and loot. All are made once, when the cart starts.

use crate::art::Pic;
use crate::gen::{hash, Biome, Theme, BIOMES};

/// 0xRRGGBB as an opaque pixel in memory order.
fn px(c: u32) -> u32 {
    (c << 8 | 255).swap_bytes()
}

fn paint(w: i32, h: i32, f: impl Fn(i32, i32) -> Option<u32>) -> Pic {
    Pic { w, h, px: (0..w * h).map(|i| f(i % w, i / w).map_or(0, px)).collect() }
}

/// A colour times `k` percent.
fn shade(c: u32, k: i32) -> u32 {
    let ch = |s: u32| (((c >> s & 255) as i32 * k / 100).clamp(0, 255) as u32) << s;
    ch(16) | ch(8) | ch(0)
}

/// Sprites as text. `.` is clear.
fn ink(ch: u8) -> Option<u32> {
    Some(match ch {
        b'k' => 0x1A1622,
        b'K' => 0x302A3C,
        b'w' => 0xFFFFFF,
        b's' => 0xA3A6B0,
        b'S' => 0x6A6E7E,
        b'T' => 0x4C4F5E,
        b'b' => 0xA87445,
        b'B' => 0x6E4A2C,
        b'n' => 0xD0A070,
        b'r' => 0xD8434A,
        b'R' => 0x7A1E2A,
        b'y' => 0xFFD35A,
        b'o' => 0xE08A2C,
        b'g' => 0xB9F25A,
        b'G' => 0x59B82C,
        b'c' => 0xBDF2FF,
        b'C' => 0x5E93C4,
        b'u' => 0x3E80D8,
        b'p' => 0xC58AD0,
        b'P' => 0x6A3F8C,
        b'x' => 0x2A2430,
        b'e' => 0xEAE3CC,
        b'E' => 0x8C8571,
        _ => return None,
    })
}

fn text(rows: &[&str]) -> Pic {
    let w = rows[0].len() as i32;
    debug_assert!(rows.iter().all(|r| r.len() as i32 == w));
    paint(w, rows.len() as i32, |x, y| ink(rows[y as usize].as_bytes()[x as usize]))
}

pub struct RoomArt {
    /// Back walls, one to a biome: tiled across each room.
    pub walls: Vec<Pic>,
    /// What hangs on them: two to a biome, and then some for certain rooms.
    pub decor: Vec<Pic>,
    pub altar: Pic,
    pub plinth: Pic,
    pub stall: Pic,
    pub keeper: Pic,
    pub fountain: Pic,
    pub cache: Pic,
    pub well: Pic,
    /// One to a tool, in the order of `TOOLS`.
    pub tools: Vec<Pic>,
}

/// Noise in 0..n.
fn n(x: i32, y: i32, seed: u32, n: u32) -> i32 {
    (hash(x, y, seed) >> 4) as i32 % n as i32
}

/// A 64x64 tile of back wall.
fn wall(b: Biome) -> Pic {
    let grey = |v: i32, r: i32, g: i32, b: i32| Some(((v * r / 100).clamp(0, 255) << 16 | (v * g / 100).clamp(0, 255) << 8 | (v * b / 100).clamp(0, 255)) as u32);
    paint(64, 64, |x, y| {
        let speck = n(x / 2, y / 2, 7, 8);
        // Courses of blocks: whether this is a joint, and which block it is.
        let course = |bw: i32, bh: i32| {
            let row = y / bh;
            let bx = (x + row % 2 * bw / 2) % 64;
            (y % bh == 0 || bx % bw == 0, n(bx / bw, row, 3, 9), y % bh == 1)
        };
        match b {
            Biome::Keep => {
                let (joint, tone, lit) = course(16, 8);
                grey(if joint { 28 } else { 44 + speck + tone + lit as i32 * 5 }, 100, 90, 120)
            }
            // Well under the tone of `ROCK`, as there are no joints to tell it by.
            Biome::Caverns => grey(20 + speck * 3 / 4 + n(x / 8, y / 6, 5, 11) + (n(x / 16, y / 11, 6, 5) == 0) as i32 * 7, 100, 100, 112),
            Biome::Sunken => {
                let (joint, tone, lit) = course(32, 16);
                // Damp runs down from the joints.
                let damp = n(x / 3, 0, 8, 6) == 0 && y % 32 > 6;
                grey(if joint { 24 } else { 40 + speck + tone + lit as i32 * 6 - damp as i32 * 10 }, 76, if damp { 116 } else { 98 }, 122)
            }
            Biome::Foundry => {
                let (px, py) = (x % 32, y % 32);
                let rivet = (px == 3 || px == 28) && (py == 3 || py == 28);
                let seam = px == 0 || py == 0;
                let rust = n(x / 5, y / 7, 9, 7) == 0;
                grey(if seam { 22 } else if rivet { 74 } else { 40 + speck / 2 + (py == 1) as i32 * 10 }, if rust { 132 } else { 106 }, 88, if rust { 74 } else { 92 })
            }
            Biome::Ossuary => {
                // Rows of skulls between courses of stone.
                let row = y % 32;
                if row >= 20 {
                    let (cx, cy) = (x % 11 - 5, row - 26);
                    let skull = cx * cx + cy * cy < 22 && cy < 4;
                    let eye = (cx.abs() == 2 && (cy == 0 || cy == 1)) || (cy == 3 && cx % 2 == 0);
                    return grey(if eye { 14 } else if skull { 62 + speck - cy * 3 } else { 18 }, 104, 100, 92);
                }
                let joint = row == 0 || row == 19 || (x + y / 32 * 16) % 32 == 0;
                grey(if joint { 26 } else { 42 + speck + n(x / 32, y / 32, 4, 6) }, 104, 98, 112)
            }
            Biome::Glacial => {
                let glint = (x + y * 2) % 64 < 3 || (x * 2 - y).rem_euclid(64) < 2;
                grey(40 + speck + n(x / 9, y / 13, 5, 14) + glint as i32 * 16, 84, 110, 138)
            }
            Biome::Fungal => {
                // Roots through earth.
                let root = ((x * 3 + n(0, y / 9, 2, 14)) % 32 - 6).abs() < 2;
                grey(if root { 58 + speck } else { 32 + speck + n(x / 6, y / 5, 5, 12) }, if root { 112 } else { 94 }, if root { 92 } else { 106 }, if root { 104 } else { 96 })
            }
            Biome::Clockworks => {
                // Plates of brass, and pipes across them.
                let (px, py) = (x % 32, (y + x / 32 * 8) % 32);
                let pipe = (y % 64 - 20).abs() < 4;
                let seam = px == 0 || py == 0;
                let rivet = (px == 3 || px == 28) && (py == 3 || py == 28);
                let v = if pipe { 58 - (y % 64 - 20).abs() * 7 - (x % 24 == 0) as i32 * 16 } else if seam { 22 } else if rivet { 72 } else { 38 + speck / 2 + (py == 1) as i32 * 9 };
                grey(v, if pipe { 128 } else { 116 }, if pipe { 88 } else { 98 }, if pipe { 74 } else { 78 })
            }
            Biome::Buried => {
                // Courses of sandstone with a band of carvings.
                let row = y % 64;
                if (26..38).contains(&row) {
                    let (gx, gy) = (x % 10, row - 27);
                    let glyph = n(x / 10, y / 64, 4, 5);
                    let cut = (1..8).contains(&gx) && (0..10).contains(&gy) && match glyph {
                        0 => gx == 4 || gy == 2,
                        1 => (gx - 4).pow(2) + (gy - 4).pow(2) < 14 && (gx - 4).pow(2) + (gy - 4).pow(2) > 4,
                        2 => gx == gy || gx == 8 - gy,
                        3 => gy % 3 == 1,
                        _ => gx == 2 || gx == 6 || gy == 8,
                    };
                    return grey(if cut { 22 } else { 50 + speck / 2 }, 114, 98, 78);
                }
                let (joint, tone, _) = course(32, 13);
                grey(if joint && row > 1 { 26 } else { 40 + speck + tone }, 114, 98, 80)
            }
        }
    })
}

/// Tiled walls differ in tone; all decor is dark enough to stay behind.
fn decor() -> Vec<Pic> {
    let ring = |x: i32, y: i32, c: i32| (((x - c).pow(2) + (y - c).pow(2)) as f32).sqrt();
    vec![
        // Keep: a barred window, and a banner.
        paint(26, 42, |x, y| {
            let arch = |m: i32| x >= m && x < 26 - m && y < 42 - m && (y >= 13 || ((x - 13).pow(2) + (y - 13).pow(2)) < (13 - m).pow(2));
            if !arch(0) { None } else if !arch(3) { Some(0x4C4658) } else if x % 6 == 0 || y % 13 == 12 { Some(0x17141F) } else { Some(shade(0x2C3A5E, 70 + y * 2)) }
        }),
        paint(18, 40, |x, y| {
            if y < 2 { return Some(0x5A4630); }
            if x < 2 || x > 15 || y > 38 - (x - 9).abs() { return None; }
            let star = (x - 9).abs() + (y - 16).abs() < 5;
            Some(if star { 0x8A6E30 } else if x == 2 || x == 15 { 0x3E1820 } else { shade(0x66202C, 88 + (x % 4) * 6) })
        }),
        // Caverns: old props against the rock, and a vein of crystal.
        paint(40, 52, |x, y| ((3..7).contains(&x) || (33..37).contains(&x) || y < 5 || (x - y - 2).abs() < 2 && x < 16 || (40 - x - y - 2).abs() < 2 && x > 24).then(|| shade(0x4A3626, 80 + n(x, y / 5, 2, 30)))),
        paint(34, 30, |x, y| (0..5).any(|k| {
            let (cx, tall) = (4 + k * 6, 10 + (k * 7) % 17);
            y > 29 - tall && (x - cx).abs() <= 2 && (y - (29 - tall)) >= (x - cx).abs() * 2
        }).then(|| shade(0x355A8C, 60 + n(x / 2, y / 4, 3, 60)))),
        // Sunken: a drain in the wall, and a drowned arch.
        paint(24, 40, |x, y| {
            let d = ring(x, y, 11);
            if d > 12.0 { return ((8..15).contains(&x) && y > 18).then(|| shade(0x2C5A54, 90 - y)); }
            Some(if d > 9.0 { 0x47525E } else if x % 5 == 1 { 0x3A424C } else { 0x0C0E16 })
        }),
        paint(52, 60, |x, y| {
            let d = (((x - 26).pow(2) + (y - 26).pow(2)) as f32).sqrt();
            let edge = if y < 26 { d } else { (x - 26).abs() as f32 };
            if edge > 26.0 { None } else if edge > 21.0 { Some(shade(0x46545E, 80 + n(x / 5, y / 7, 2, 30))) } else { Some(shade(0x12202E, 70 + y)) }
        }),
        // Foundry: a great cog, and pipes.
        paint(44, 44, |x, y| {
            let d = ring(x, y, 22);
            let turn = ((y - 22) as f32).atan2((x - 22) as f32) * 10.0 / std::f32::consts::TAU;
            let tooth = (turn - turn.round()).abs() < 0.27;
            if d > if tooth { 21.5 } else { 17.5 } || d < 4.0 { None } else if d > 7.0 && d < 12.0 && (turn * 0.5 - (turn * 0.5).round()).abs() > 0.16 { None } else { Some(shade(0x54423A, 84 + n(x / 3, y / 3, 2, 24))) }
        }),
        paint(26, 72, |x, y| {
            let c = if x < 12 { x } else { x - 14 };
            if !(0..10).contains(&c) { return None; }
            let flange = y % 36 < 5;
            if !flange && !(1..9).contains(&c) { return None; }
            Some(shade(if flange { 0x625048 } else { 0x4C3E3C }, 60 + (5 - (c - 3).abs()) * 12))
        }),
        // Ossuary: a niche with someone in it, and a wreath of bones.
        paint(30, 50, |x, y| {
            let (cx, inside) = (x - 15, y >= 13 || (x - 15).pow(2) + (y - 13).pow(2) < 132);
            if !(y >= 15 || cx * cx + (y - 15).pow(2) < 225) || y > 48 { return None; }
            if !inside || !(3..27).contains(&x) || y > 45 { return Some(shade(0x57525E, 80 + n(x / 4, y / 5, 1, 30))); }
            let skull = cx * cx + (y - 14).pow(2) < 22;
            let robe = y > 18 && cx.abs() < 4 + (y - 18) / 5;
            Some(if skull { if cx.abs() == 2 && y == 14 { 0x100C16 } else { 0x7E7866 } } else if robe { shade(0x3A2C48, 80 + (x % 3) * 12) } else { 0x120E1A })
        }),
        paint(36, 36, |x, y| {
            let d = ring(x, y, 18);
            let turn = ((y - 18) as f32).atan2((x - 18) as f32) * 14.0 / std::f32::consts::TAU;
            let spoke = (turn - turn.round()).abs() < 0.22;
            if d < 6.0 { Some(if (x - 18).abs() == 2 && y == 18 { 0x100C16 } else { 0x78725E }) } else { (d < 17.0 && d > 8.0 && spoke).then_some(0x625C4C) }
        }),
        // Glacial: someone frozen in, and a frosted pane.
        paint(30, 52, |x, y| {
            let (cx, cy) = (x - 15, y - 26);
            let d = (cx * cx) as f32 / 210.0 + (cy * cy) as f32 / 650.0;
            if d > 1.0 { return None; }
            let man = cx * cx + (y - 15).pow(2) < 18 || (20..32).contains(&y) && cx.abs() < 6 || (32..46).contains(&y) && (1..5).contains(&cx.abs());
            Some(if man { 0x24384E } else { shade(0x4C7492, 80 + n((x + y) / 4, 0, 3, 30)) })
        }),
        paint(44, 26, |x, y| {
            let len = 6 + n(x / 5, 0, 5, 20) - (x % 5 - 2).abs() * 3;
            (y < len).then(|| shade(0x6A98B8, 110 - y * 2))
        }),
        // Fungal: roots, and caps that shine a little.
        paint(48, 60, |x, y| (0..4).any(|k| {
            let c = 6 + k * 12 + ((y as f32 * 0.13 + k as f32 * 2.0).sin() * 4.0) as i32;
            (x - c).abs() <= 2 - y / 24 && y < 60 - k * 9 % 25
        }).then(|| shade(0x4E3E48, 90 + n(x, y / 4, 2, 24)))),
        paint(40, 34, |x, y| (0..3).find_map(|k| {
            let (cx, cy, r) = ([9, 24, 33][k], [14, 6, 19][k], [8, 7, 6][k]);
            let (dx, dy) = (x - cx, y - cy);
            if dy <= 1 && dx * dx + dy * dy * 3 < r * r { Some(shade(0x6E4A8C, 80 + (dy + r) * 5)) } else { (dy > 0 && dx.abs() < 2).then_some(0x5A4E50) }
        })),
        // Clockworks: a great wheel, and dials.
        paint(56, 56, |x, y| {
            let (cx, cy) = (x as f32 - 27.5, y as f32 - 27.5);
            let (d, a) = (cx.hypot(cy), cy.atan2(cx));
            let tooth = (a * 14.0).cos() > 0.0;
            let on = d < 5.0 && d > 2.0 || (17.0..24.0).contains(&d) || (24.0..27.5).contains(&d) && tooth || d < 18.0 && ((a * 3.0).sin().abs() < 0.16);
            on.then(|| shade(0x6A5430, 72 + ((cx - cy) * 0.6) as i32 + n(x, y, 3, 8)))
        }),
        paint(40, 34, |x, y| (0..2).find_map(|k| {
            let (cx, cy, r) = ([12, 29][k], [15, 20][k], [11, 8][k]);
            let (dx, dy) = (x - cx, y - cy);
            let d = dx * dx + dy * dy;
            if d > r * r { return None; }
            let hand = if k == 0 { dx == 0 && dy < 1 && dy > -9 || dy == dx / 2 && dx > 0 && dx < 6 } else { dx == -dy && dx < 5 && dx > -1 };
            Some(if d > (r - 2) * (r - 2) { 0x6A5430 } else if hand { 0x1E1814 } else { shade(0x8C8468, 70 - d / 8) })
        })),
        // Buried: a painted slab, and an eye.
        paint(34, 54, |x, y| {
            if x < 2 || x > 31 || y < 2 || y > 51 { return Some(0x5A4630); }
            let (cx, cy) = (x - 17, y - 14);
            if cx * cx + cy * cy < 40 { return Some(if cy == 0 && cx.abs() == 2 { 0x1C1610 } else { 0x8A6A3A }); }
            let robe = y > 20 && cx.abs() < 4 + (y - 20) / 4;
            Some(if robe { if y % 6 < 2 { 0x35566A } else { 0x7A6038 } } else { shade(0x46382A, 90 + n(x / 2, y / 2, 3, 18)) })
        }),
        paint(48, 30, |x, y| {
            let (cx, cy) = (x as f32 - 23.5, y as f32 - 13.0);
            let lid = 12.0 - cx * cx / 48.0;
            let d = cx.hypot(cy);
            if cy.abs() < lid && cy.abs() > lid - 2.5 { return Some(0x8A6A3A); }
            if cy.abs() < lid && d < 6.0 { return Some(if d < 2.5 { 0x14100C } else { 0x35566A }); }
            (y > 24 && (x - 30).abs() < 2 || y > 20 && (x + y - 34).abs() < 2 && x < 14).then_some(0x8A6A3A)
        }),
        // Certain rooms: books, arms, tools of the mine, and crates.
        paint(56, 44, |x, y| {
            let (row, at) = (y / 11, y % 11);
            if x < 2 || x > 53 || at < 2 { return Some(0x3E2C22); }
            let b = hash(x / 3, row, 21);
            if at < 3 + (b % 4) as i32 { Some(0x15101A) } else { Some(shade([0x5A2A30, 0x2C4058, 0x4C4428, 0x35503A][(b >> 4) as usize % 4], 75 + (x % 3) * 12)) }
        }),
        paint(48, 40, |x, y| {
            if y == 8 || y == 9 || y == 29 || y == 30 { return Some(0x4A3626); }
            let (k, c) = (x / 12, x % 12 - 6);
            let blade = match k {
                0 | 2 => c.abs() < 1 && (2..26).contains(&y) || c.abs() < 4 && y == 26 || c == 0 && y < 33,
                1 => c == 0 && y < 36 || (2..9).contains(&y) && c.abs() < 5,
                _ => c == 0 && y < 38 || y < 12 && (0..5 - (y - 6).abs() / 2).contains(&c),
            };
            blade.then(|| shade(0x6A6E7E, 80 + (x % 2) * 20))
        }),
    ]
}

impl RoomArt {
    pub fn new() -> RoomArt {
        RoomArt {
            walls: BIOMES.iter().map(|&b| wall(b)).collect(),
            decor: decor(),
            altar: text(&[
                "...r..............r...",
                "..rRr............rRr..",
                "..TsT....RrrR....TsT..",
                "..TsT..RrrrrrrR..TsT..",
                "ssssssssRRRRRRssssssss",
                "SsssssssssrsssssssssSS",
                ".TTTTTTTTTrTTTTTTTTTT.",
                "..SsSSSSSSRSSSSSSSsS..",
                "..SsSkkSSSRSSSSkkSsS..",
                "..SsSSkSSSSSSSSkSSsS..",
                "..SsSSSSSSSSSSSSSSsS..",
                ".TTTTTTTTTTTTTTTTTTTT.",
                "ssssssssssssssssssssss",
            ]),
            plinth: text(&[
                "ssssssssssssss",
                "SsssssssssssSS",
                ".TTTTTTTTTTTT.",
                "..SsSyyyySsS..",
                "..SsSySSySsS..",
                "..SsSyyyySsS..",
                ".TTTTTTTTTTTT.",
                "ssssssssssssss",
            ]),
            stall: paint(60, 44, |x, y| {
                // A striped awning on two poles over a counter.
                let hem = 10 + if x / 5 % 2 == 0 { 2 } else { 0 } + (x % 5 == 2) as i32;
                if y < hem && x >= 4 - y / 2 && x < 56 + y / 2 {
                    return Some(shade(if (x - 30).div_euclid(5) % 2 == 0 { 0xB83A40 } else { 0xD8C8A8 }, 100 - (y > 8) as i32 * 25 + (y < 2) as i32 * 15));
                }
                if (x == 5 || x == 6 || x == 53 || x == 54) && y < 44 { return Some(if x % 5 == 0 { 0x8A5C38 } else { 0x4F3220 }); }
                if y < 30 || !(2..58).contains(&x) { return None; }
                Some(if y < 32 { 0xC08A54 } else if x % 9 == 0 { 0x3E281C } else { shade(0x7A5030, 90 + n(x / 9, y / 3, 2, 24)) })
            }),
            keeper: text(&[
                ".....KKKK.....",
                "...KKPPPPKK...",
                "..KPPPPPPPPK..",
                "..KPPkkkkPPK..",
                "..KPkkkkkkPK..",
                "..KPkykkykPK..",
                "..KPkkkkkkPK..",
                "..KPPkkkkPPK..",
                ".KPPPPPPPPPPK.",
                "KPPPPpPPpPPPPK",
                "KPPPPPyyPPPPPK",
                "KPPPPPyyPPPPPK",
                "KPPKPPPPPPKPPK",
                "KPPKPPPPPPKPPK",
            ]),
            fountain: text(&[
                "...........ss...........",
                "..........sSSs..........",
                ".........ccuucc.........",
                "........c..uu..c........",
                ".......c..SsTS..c.......",
                ".......u..SsTS..u.......",
                ".......u..SsTS..u.......",
                "ss.....u..SsTS..u.....ss",
                "Sscuuuuuuuuuuuuuuuuuucss",
                "SssuuuuuuuuuuuuuuuuuusSS",
                ".SssssssssssssssssssssS.",
                "..TTTTTTTTTTTTTTTTTTTT..",
                "....SsSSSSSSSSSSSSsS....",
                "...TTTTTTTTTTTTTTTTTT...",
                "..ssssssssssssssssssss..",
            ]),
            cache: text(&[
                "..SSSSSSSSSSSSSS..",
                ".SsssssssssssssSS.",
                "SsSTTTTTTTTTTTTSsS",
                "SsSTTTTTTTTTTTTSsS",
                "SSSSSSSyyyySSSSSSS",
                "kkkkkkkykkykkkkkkk",
                "SsSTTTTyyyyTTTTSsS",
                "SsSTTTTTTTTTTTTSsS",
                "SsSTTTTTTTTTTTTSsS",
                "SSSSSSSSSSSSSSSSSS",
            ]),
            well: paint(30, 26, |x, y| {
                let (dx, dy) = ((x - 15) as f32 / 14.5, (y - 14) as f32 / 4.5);
                let d = dx * dx + dy * dy;
                if y < 14 && (x == 2 || x == 27) || y < 2 && (2..28).contains(&x) { return Some(0x6E4A2C); }
                if x == 15 && y < 14 && y > 1 { return Some(0x8C97A3); }
                if d < 0.62 { return Some(shade(0x1C1440, 60 + (y - 8) * 10)); }
                if d < 1.0 { return Some(0xA3A6B0); }
                (y > 13 && (1..29).contains(&x)).then(|| if (y - 14) % 6 == 0 || (x + (y / 6 % 2) * 5) % 10 == 0 { 0x34343F } else { shade(0x6A6E7E, 85 + n(x / 10, y / 6, 2, 25)) })
            }),
            tools: [
                ["......y..", ".....o...", "....b....", "..KKKK...", ".KwKKKK..", ".KKKKKK..", ".KKKKKK..", ".KKKKKK..", "..KKKK..."],
                ["..s...s..", ".s..s..s.", ".ss.s.ss.", "..sssss..", "....s....", "....S....", "...S.S...", "....S....", "...S.S..."],
                ["...bb....", "...ss....", "..x..x...", ".x....x..", ".xxxxxx..", ".xoxxxx..", ".xxxxxx..", ".xxxxxx..", "..xxxx..."],
                ["...bb....", "...ss....", "..c..c...", ".c....c..", ".cwCCCc..", ".cCCwCc..", ".cCwCCc..", ".cCCCCc..", "..cccc..."],
                ["...bb....", "...ss....", "...ss....", "..s..s...", "..sggs...", "..sgGs...", "..sGgs...", "..sggs...", "...ss...."],
                [".........", "bbbbbbbb.", "BBBBBBBB.", ".........", ".nnnnnnnn", ".BBBBBBBB", ".........", "bbbbbbbb.", "BBBBBBBB."],
                ["........s", "......ss.", "..yySSs..", ".yyySSs..", ".oyySSSs.", ".ooy.SS..", "..bo..S..", ".bb......", "bb......."],
                ["....p....", "....p....", "...ppp...", "..ppwpp..", "pppwwwppp", "..ppwpp..", "...ppp...", "....p....", "....p...."],
                ["..PPPPP..", ".P.....P.", "P..ppp..P", "P.p...p.P", "P.p.k.p.P", "P.p...pP.", "P..pppP..", ".P.......", "..PPPPP.."],
                ["...eee...", "..ekeke..", "..eeeee..", "...eEe...", ".bbbbbbb.", "....b....", "...ybybb.", "....b....", "....b...."],
            ]
            .iter()
            .map(|r| text(r))
            .collect(),
        }
    }

    /// What hangs on the wall of a room: up to three pictures, and where the
    /// middle of each one's top goes, from the room's corner.
    pub fn hung(&self, b: Biome, t: Theme, at: (i32, i32)) -> [Option<(&Pic, i32, i32)>; 3] {
        std::array::from_fn(|k| {
            let r = hash(at.0 * 5 + k as i32, at.1, 31);
            let own = match t {
                // What is there needs nothing behind it.
                Theme::Rare => return None,
                Theme::Library => Some(BIOMES.len() * 2),
                Theme::Armory | Theme::Barracks | Theme::Gaol if k != 1 => Some(BIOMES.len() * 2 + 1),
                Theme::Magazine | Theme::Forge => Some(6 + (r >> 9 & 1) as usize),
                Theme::Crypt | Theme::Shrine if k == 1 => Some(8),
                Theme::Mine | Theme::Seam => Some(2),
                _ => None,
            };
            let i = own.unwrap_or(b as usize * 2 + (r >> 6 & 1) as usize);
            (own.is_some() || r % 100 < 72).then(|| (&self.decor[i], [48, 128, 208][k] + (r >> 12) as i32 % 21 - 10, 44 + (r >> 18) as i32 % 26))
        })
    }
}
