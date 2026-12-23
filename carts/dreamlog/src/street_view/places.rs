//! What is along the street: the real places, all smaller than they were.
//! x is in street pixels, as in `maps::STREET`.

use super::*;

const DARK_BRICK: u32 = hex(0x8c5244);
const STONE: u32 = hex(0xd8ccb4);
const PANE: u32 = hex(0x7a94ac);
const LEAF: u32 = hex(0x5c9a58);
const IRON: u32 = hex(0x2c3a40);

type Seen<'a> = &'a dyn Fn(i32, i32) -> bool;

/// A wall, with a few of its bricks showing.
fn wall(x: i32, y: i32, w: i32, c: u32) {
    rectfill(x, y, w, FOOT - y, c);
    for i in 0..w * (FOOT - y) / 130 {
        let (a, b) = (hash(i, x) as i32 & 0xffff, hash(i, x + 1) as i32 & 0xffff);
        rectfill(x + a % (w - 6), y + b % (FOOT - y) / 4 * 4 + 1, 5, 2, shade(c, 86 + a % 26));
    }
}
/// A sash window: 14 by 20 or so, with a sill.
fn sash(x: i32, y: i32, w: i32, h: i32) {
    rectfill(x - 1, y - 3, w + 2, 3, STONE);
    rectfill(x, y, w, h, PANE);
    trifill(x + 1, y + h - 1, x + w - 2, y + 1, x + w - 2, y + h - 1, al(hex(0xc8dce8), 90));
    rect(x, y, w, h, hex(0xf0ead8));
    line(x, y + h / 2, x + w - 1, y + h / 2, hex(0xf0ead8));
    rectfill(x - 2, y + h, w + 4, 2, STONE);
}
fn door(x: i32, c: u32) {
    rectfill(x - 2, FOOT - 36, 20, 36, STONE);
    rectfill(x, FOOT - 33, 16, 33, c);
    rectfill(x + 2, FOOT - 31, 12, 5, PANE);
    rect(x + 2, FOOT - 23, 5, 18, shade(c, 74));
    rect(x + 9, FOOT - 23, 5, 18, shade(c, 74));
    pset(x + 13, FOOT - 16, hex(0xe8c060));
    rectfill(x - 3, FOOT - 2, 22, 2, shade(STONE, 84));
}
/// A tree in full leaf, stirring.
fn tree(x: i32, y: i32, r: i32, t: u32) {
    rectfill(x - 2, y, 4, FOOT - y, hex(0x6a5040));
    let sway = (sin(t as f32 * 0.02 + x as f32) * 1.5) as i32;
    for (dx, dy, k, c) in [(0, 0, 10, 78), (-6, 3, 7, 86), (6, 2, 7, 92), (-2, -5, 7, 104), (3, -4, 5, 118)] {
        circfill(x + dx * r / 10 + sway, y + dy * r / 10, k * r / 10, shade(LEAF, c));
    }
}
/// Railings, on a low wall.
fn railings(x: i32, w: i32) {
    rectfill(x, FOOT - 7, w, 7, shade(STONE, 84));
    line(x, FOOT - 24, x + w, FOOT - 24, IRON);
    line(x, FOOT - 11, x + w, FOOT - 11, IRON);
    for i in 0..w / 6 + 1 {
        line(x + i * 6, FOOT - 27, x + i * 6, FOOT - 7, IRON);
    }
}
fn sign(s: &str, x: i32, y: i32, c: u32) {
    font(FONT_8X8, 1);
    text_centered(s, x, y, c);
}

pub fn behind(look: &StreetLook, seen: Seen, t: u32) {
    // Yours. The one with a plant in it is two up.
    if seen(0, 210) {
        wall(0, 0, 196, hex(0x9a8a80));
        rectfill(192, 0, 6, FOOT, shade(hex(0x9a8a80), 80));
        rectfill(0, 62, 196, 3, STONE);
        for i in 0..4 {
            sash(12 + i * 46, 22, 17, 24);
        }
        for x in [12, 34, 132, 158] {
            sash(x, 70, 15, 20);
        }
        let (x, y) = (104, 22);
        for (dx, c) in [(1, 0xb0604c), (14, 0xb0604c)] {
            rectfill(x + dx, y + 1, 2, 21, hex(c));
        }
        rectfill(x + 6, y + 18, 6, 5, hex(0xc87850));
        for (dx, dy) in [(-3, -6), (0, -9), (3, -7), (-2, -3), (4, -3)] {
            line(x + 9, y + 18, x + 9 + dx, y + 18 + dy, hex(0x3c8a4c));
            circfill(x + 9 + dx, y + 18 + dy, 1, hex(0x58b060));
        }
        // The door's been left on the latch. You checked.
        door(82, hex(0x4c6a5c));
        rectfill(76, FOOT - 38, 28, 4, shade(STONE, 90));
        font(FONT_MICRO, 1);
        text("4A 4B", 82, FOOT - 43, PAPER);
        font(FONT_8X8, 1);
    }
    if seen(196, 60) {
        railings(198, 50);
        tree(222, 52, 21, t);
    }
    if seen(244, 180) {
        library();
    }
    if seen(420, 240) {
        for i in 0..4 {
            let (x, c) = (424 + i * 54, [0xb06a50, 0xc89a78, 0xa86058, 0xb8907c][i as usize]);
            wall(x, 30, 54, hex(c));
            polyfill(&[[x - 1, 31], [x + 6, 14], [x + 48, 14], [x + 55, 31]], hex(0x5c5868));
            rectfill(x + 38, 6, 9, 14, shade(hex(c), 84));
            rectfill(x + 53, 30, 1, 70, shade(hex(c), 70));
            sash(x + 7, 40, 14, 18);
            sash(x + 32, 40, 14, 18);
            sash(x + 7, 72, 16, 19);
            door(x + 31, hex([0x3a6a9a, 0xc8483c, 0x4a7a58, 0xe0b040][i as usize]));
        }
        // Washing, and somebody's radio.
        for i in 0..5 {
            let y = 22 + (sin(t as f32 * 0.05 + i as f32) * 1.6) as i32;
            rectfill(536 + i * 9, y, 6, 7, hex([0xf0e8d8, 0x7ab0d0, 0xe0887a, 0xf0e8d8, 0xe8c860][i as usize]));
        }
        line(530, 21, 584, 21, hex(0x6a6470));
    }
    if seen(640, 190) {
        baths();
    }
    if seen(826, 230) {
        curve(t);
    }
    if seen(1056, 270) {
        foundry();
    }
    if seen(1318, 280) {
        allotments(t);
    }
    if seen(1590, 300) {
        for (x, y, r) in [(1606, 48, 24), (1656, 40, 28), (1790, 44, 27), (1850, 50, 24)] {
            tree(x, y, r, t);
        }
        railings(1596, 290);
        for i in 0..70 {
            let x = 1598 + i * 4;
            let y = FOOT - 9 - (hash(i, 80) % 7) as i32;
            pset(x, y, hex([0xf4f0e0, 0xf0d050, 0xe08aa0][(hash(i, 81) % 3) as usize]));
            line(x, y + 1, x, FOOT - 7, shade(LEAF, 80));
        }
    }
    // The wire, and what holds it up.
    let wire = al(hex(0x2c3040), 190);
    for x in (40..1880).step_by(220) {
        if seen(x - 10, 60) {
            rectfill(x, WIRE - 8, 2, FOOT - WIRE + 10, IRON);
            line(x, WIRE - 5, x + 20, WIRE - 5, IRON);
            line(x + 1, WIRE + 3, x + 14, WIRE - 5, IRON);
        }
    }
    for x in (0..1880).step_by(40) {
        if seen(x, 40) {
            line(x, WIRE, x + 40, WIRE, wire);
        }
    }
    let _ = look;
}

/// It has steps, a clock that is right, and a light on.
fn library() {
    let c = hex(0xb87c5c);
    wall(248, 26, 168, c);
    rectfill(244, 24, 176, 5, STONE);
    polyfill(&[[292, 25], [332, 3], [372, 25]], shade(c, 92));
    line(290, 25, 332, 2, STONE);
    line(332, 2, 374, 25, STONE);
    circfill(332, 16, 6, hex(0xf6f0dc));
    circ(332, 16, 6, hex(0x5a4a40));
    line(332, 16, 332, 12, hex(0x2a2630));
    line(332, 16, 335, 17, hex(0x2a2630));
    rectfill(284, 32, 96, 13, hex(0x3c5a48));
    sign("LIBRARY", 332, 35, PAPER);
    for x in [254, 384] {
        rectfill(x, 40, 26, 46, STONE);
        rectfill(x + 3, 43, 20, 40, PANE);
        line(x + 13, 43, x + 13, 82, hex(0xf0ead8));
        line(x + 3, 58, x + 22, 58, hex(0xf0ead8));
    }
    // The doors, propped open by a dictionary.
    rectfill(290, 52, 26, 44, STONE);
    rectfill(293, 55, 20, 41, hex(0x5a4438));
    glow_oval(303.0, 78.0, 14.0, 20.0, hex(0xffe0a0), 0.5);
    rectfill(291, 55, 4, 41, hex(0x3c5a48));
    rectfill(311, 55, 4, 41, hex(0x3c5a48));
    rectfill(294, 94, 6, 3, hex(0xa84040));
    for i in 0..2 {
        rectfill(286 - i * 4, FOOT - 4 + i * 2, 34 + i * 8, 2, shade(STONE, 104 - i * 10));
    }
    // Her shelf, in the window, and the card.
    let (x, y) = (324, 52);
    rectfill(x, y, 50, 38, STONE);
    rectfill(x + 3, y + 3, 44, 32, hex(0x6a5240));
    glow_oval(x as f32 + 25.0, y as f32 + 14.0, 34.0, 24.0, hex(0xffe8b0), 0.45);
    for j in 0..2 {
        let sy = y + 17 + j * 16;
        rectfill(x + 3, sy, 44, 2, hex(0xa87a50));
        let mut bx = x + 5;
        let mut i = 0;
        while bx < x + 43 {
            let s = hash(i, j + 90);
            let (w, h) = (2 + (s % 3) as i32, 8 + (s / 3 % 5) as i32);
            // Some are out. That's the idea.
            if s % 5 != 0 {
                rectfill(bx, sy - h, w, h, hex([0xc84a3c, 0x4a7a9a, 0xe8c050, 0x5a8a5a, 0xf0e4cc, 0x8a5a8a][(s / 11 % 6) as usize]));
            }
            bx += w + 1;
            i += 1;
        }
    }
    rectfill(x + 14, y + 24, 23, 10, hex(0xfffaec));
    rect(x + 14, y + 24, 23, 10, hex(0xb84a40));
    font(FONT_MICRO, 1);
    text("IDA'S", x + 16, y + 26, hex(0x3a3640));
    font(FONT_8X8, 1);
}

/// Shut up, and then not: somebody has a grant.
fn baths() {
    let c = hex(0x9c5a48);
    wall(644, 34, 178, c);
    rectfill(640, 30, 186, 5, STONE);
    // The glass roof, which leaks.
    polyfill(&[[660, 30], [674, 12], [792, 12], [806, 30]], hex(0x9cc4cc));
    for i in 0..9 {
        line(674 + i * 15, 12, 662 + i * 18, 30, hex(0x4a6a70));
    }
    line(674, 12, 792, 12, hex(0x4a6a70));
    rectfill(690, 38, 86, 14, hex(0x3a9aa0));
    rect(690, 38, 86, 14, STONE);
    sign("BATHS", 733, 41, PAPER);
    for i in 0..7 {
        let x = 652 + i * 24;
        if i == 3 {
            continue;
        }
        circfill(x + 7, 64, 8, STONE);
        rectfill(x - 1, 64, 17, 26, STONE);
        circfill(x + 7, 65, 6, PANE);
        rectfill(x + 1, 65, 13, 22, PANE);
        line(x + 7, 59, x + 7, 86, hex(0xf0ead8));
        line(x + 1, 70, x + 13, 70, hex(0xf0ead8));
    }
    door(724, hex(0x2c6a70));
    // Tiles, round the bottom, green and cream.
    for i in 0..29 {
        rectfill(646 + i * 6, FOOT - 6, 5, 5, if i % 2 == 0 { hex(0x4aa09c) } else { hex(0xf0e8d0) });
    }
}

/// The corner. It's just a corner.
fn curve(t: u32) {
    // The bank it ended up on. The grass has come back.
    polyfill(&[[826, FOOT], [850, 86], [930, 80], [1010, 85], [1056, FOOT]], shade(LEAF, 112));
    for i in 0..60 {
        let x = 838 + i * 7 / 2;
        let y = 88 + (hash(i, 95) % 11) as i32;
        line(x, y, x + (hash(i, 96) % 3) as i32 - 1, y - 3, shade(LEAF, if i % 2 == 0 { 92 } else { 136 }));
    }
    for i in 0..14 {
        let (x, y) = (850 + i * 13, 88 + (hash(i, 97) % 8) as i32);
        pset(x, y, PAPER);
        pset(x + 1, y, hex(0xf0d050));
    }
    // Two new signs, and a light.
    for (x, turn) in [(842, false), (1006, true)] {
        rectfill(x, 52, 2, FOOT - 52, hex(0x9aa0a8));
        polyfill(&[[x - 11, 41], [x + 12, 41], [x + 12, 62], [x - 11, 62]], hex(0xf4c430));
        rect(x - 11, 41, 24, 22, hex(0x20242c));
        font(FONT_8X8, 1);
        if turn {
            // Which way it goes, before it does.
            for i in 0..3 {
                let a = x - 6 + i * 6;
                line(a + 2, 45, a - 2, 51, hex(0x20242c));
                line(a - 2, 51, a + 2, 57, hex(0x20242c));
                line(a + 3, 45, a - 1, 51, hex(0x20242c));
                line(a - 1, 51, a + 3, 57, hex(0x20242c));
            }
        } else {
            text("15", x - 7, 48, hex(0x20242c));
        }
    }
    rectfill(872, 40, 2, FOOT - 40, hex(0x9aa0a8));
    rectfill(867, 32, 12, 14, IRON);
    let on = t / 34 % 2 == 0;
    if on {
        fog(873.0, 39.0, 20.0, 20.0, hex(0xffc850), 0.55);
    }
    circfill(873, 39, 4, if on { hex(0xffe08a) } else { hex(0x7a5a28) });
}

pub fn between(look: &StreetLook, seen: Seen, t: u32) {
    let _ = (look, t);
    if seen(826, 230) {
        // The line on the road.
        for i in 0..5 {
            polyfill(&[[856 + i * 26, FOOT + 3], [866 + i * 26, FOOT + 3], [863 + i * 26, FOOT + 13], [853 + i * 26, FOOT + 13]], hex(0xf4ecd8));
        }
    }
}

/// They have kept the gate.
fn foundry() {
    for i in 0..3 {
        let (x, y) = (1064 + i * 88, 20 + (i % 2) * 12);
        let c = hex([0xc4b8a8, 0xa8b4b8, 0xc8a890][i as usize]);
        rectfill(x, y, 80, FOOT - y, c);
        rectfill(x + 74, y, 6, FOOT - y, shade(c, 86));
        for j in 0..(FOOT - y - 8) / 18 {
            for k in 0..4 {
                let (wx, wy) = (x + 6 + k * 17, y + 6 + j * 18);
                rectfill(wx, wy, 11, 11, PANE);
                if hash(k + i * 5, j) % 3 == 0 {
                    rectfill(wx - 1, wy + 7, 13, 5, shade(c, 72));
                }
            }
        }
    }
    let rust = hex(0x6a3e30);
    let x = 1190;
    for s in [-1, 1] {
        rectfill(x + s * 44 - 7, 34, 14, FOOT - 34, DARK_BRICK);
        rectfill(x + s * 44 - 9, 30, 18, 5, STONE);
        circfill(x + s * 44, 26, 4, STONE);
        // Each leaf, open, going nowhere.
        for i in 0..6 {
            line(x + s * (36 - i * 4), 58 - i * 2, x + s * (36 - i * 4), FOOT - 3, rust);
        }
        line(x + s * 37, 60, x + s * 15, 49, rust);
        line(x + s * 37, 76, x + s * 15, 74, rust);
        line(x + s * 37, FOOT - 4, x + s * 15, FOOT - 3, rust);
        line(x + s * 37, 76, x + s * 15, FOOT - 4, rust);
    }
    let mut last = (x - 38, 40);
    for i in 1..=16 {
        let a = i as f32 / 16.0;
        let p = (x - 38 + (a * 76.0) as i32, 40 - (sin(a * core::f32::consts::PI) * 17.0) as i32);
        for d in [0, 1, 10] {
            line(last.0, last.1 + d, p.0, p.1 + d, rust);
        }
        last = p;
    }
    font(FONT_MICRO, 1);
    rectfill(x - 26, 33, 53, 17, shade(rust, 66));
    rect(x - 26, 33, 53, 17, rust);
    text_centered("HARROWMOOR", x, 36, PAPER);
    text_centered("1874", x, 43, hex(0xe8c890));
    font(FONT_8X8, 1);
}

/// Everybody's, over the back; and hers.
fn allotments(t: u32) {
    polyfill(&[[1318, FOOT], [1330, 78], [1590, 76], [1600, FOOT]], hex(0x8a6a4c));
    for i in 0..9 {
        let y = 80 + i % 3 * 7;
        let x = 1334 + i * 28;
        for j in 0..5 {
            let c = [0x5c9a58, 0x7ab05a, 0x4a8a68][(i % 3) as usize];
            circfill(x + j * 5, y, 2, hex(c));
            pset(x + j * 5, y - 1, shade(hex(c), 140));
        }
    }
    // Two sheds, a greenhouse, and a scarecrow in a tramway jacket.
    for (x, w, c) in [(1346, 34, 0x7a9a8c), (1548, 30, 0xa87858)] {
        rectfill(x, 56, w, 26, hex(c));
        polyfill(&[[x - 3, 57], [x + 5, 46], [x + w - 3, 46], [x + w + 3, 57]], hex(0x4a4650));
        for i in 0..w / 6 {
            line(x + i * 6, 58, x + i * 6, 81, shade(hex(c), 84));
        }
        rectfill(x + w - 15, 62, 10, 20, shade(hex(c), 70));
        rectfill(x + 5, 63, 8, 8, PANE);
    }
    let gx = 1500;
    polyfill(&[[gx, 82], [gx, 60], [gx + 17, 48], [gx + 34, 60], [gx + 34, 82]], al(hex(0xc8e4e4), 170));
    poly(&[[gx, 82], [gx, 60], [gx + 17, 48], [gx + 34, 60], [gx + 34, 82]], hex(0xf0ead8));
    for i in 1..4 {
        line(gx + i * 8, 58, gx + i * 8, 82, hex(0xf0ead8));
    }
    let sx = 1400;
    line(sx, 52, sx, 84, hex(0x7a5a40));
    line(sx - 11, 60, sx + 11, 60, hex(0x7a5a40));
    rectfill(sx - 6, 58, 13, 15, hex(0x2f5a6e));
    let flap = (sin(t as f32 * 0.06) * 2.0) as i32;
    trifill(sx - 11, 58, sx - 5, 58, sx - 12, 66 + flap, hex(0x2f5a6e));
    trifill(sx + 11, 58, sx + 6, 58, sx + 12, 66 - flap, hex(0x2f5a6e));
    circfill(sx, 52, 4, hex(0xe0d0a8));
    rectfill(sx - 6, 47, 13, 2, hex(0x5a4a38));
    rectfill(sx - 3, 44, 7, 4, hex(0x5a4a38));
}

/// The plot itself comes right down to the path, and Kofi with it.
pub fn plot(look: &StreetLook, seen: Seen, t: u32) {
    if !seen(1410, 150) {
        return;
    }
    let (x, y) = (1452, WALK - 1);
    let soil = hex(0x6e4e38);
    polyfill(&[[x - 34, y + 1], [x - 28, y - 7], [x + 94, y - 7], [x + 100, y + 1]], soil);
    for i in 0..30 {
        pset(x - 26 + (hash(i, 100) % 118) as i32, y - 6 + (hash(i, 101) % 7) as i32, shade(soil, if i % 2 == 0 { 76 } else { 128 }));
    }
    // PEAS. PEAS? NOT PEAS.
    for i in 0..3 {
        line(x - 24 + i * 9, y - 1, x - 24 + i * 9, y - 6, hex(0x8a6a48));
        rectfill(x - 27 + i * 9, y - 9, 7, 4, hex(0xf4ecd4));
    }
    // Shallots.
    for i in 0..5 {
        let sx = x + 56 + i * 8;
        for d in [-2, 0, 2] {
            line(sx, y - 1, sx + d, y - 9 - (d == 0) as i32 * 2, hex(0x6aa850));
        }
        circfill(sx, y - 1, 1, hex(0xc87a68));
    }
    // Four canes a side, tied at the top; and beans, which want telling.
    let cane = hex(0xd8b878);
    for i in 0..5 {
        let cx = x + 2 + i * 9;
        let top = (x + 20 + (i - 2) * 3, y - 47);
        line(cx, y - 1, top.0, top.1, cane);
        // How far up this one has got, and how far out from its cane.
        let tied = (look.beans * 5.0 - i as f32).clamp(0.0, 1.0);
        let grown = 20 + (hash(i, 102) % 7) as i32 + (tied * 9.0) as i32;
        let mut last = (cx, y - 1);
        for j in 1..=grown / 3 {
            let k = j as f32 * 3.0 / 46.0;
            let loose = (1.0 - tied) * (j * j) as f32 * 0.09;
            let sway = sin(t as f32 * 0.04 + i as f32) * loose * 0.25;
            let px = cx as f32 + (top.0 - cx) as f32 * k + loose + sway + sin(j as f32 * 1.6) * 1.2;
            let p = (px as i32, y - 1 - j * 3 + (loose * 0.5) as i32);
            line(last.0, last.1, p.0, p.1, hex(0x3c7a40));
            let s = if j % 2 == 0 { 1 } else { -1 };
            circfill(p.0 + s * 3, p.1, 1 + (j < 6) as i32, shade(LEAF, 88 + (j % 3) * 18));
            if j > 3 && j % 3 == 0 {
                rectfill(p.0 - s * 2, p.1, 2, 2, hex(0xe8584c));
            }
            last = p;
        }
        if tied > 0.0 {
            for h in [12, 26] {
                let k = h as f32 / 46.0;
                let tx = cx + ((top.0 - cx) as f32 * k) as i32;
                line(tx - 2, y - h, tx + 2, y - h - 1, hex(0xf8f0d8));
                pset(tx + 3, y - h + 1, hex(0xf8f0d8));
            }
        }
    }
    line(x + 12, y - 45, x + 28, y - 45, hex(0xf8f0d8));
    // Kofi, on an upturned crate's worth of patience.
    let near = look.ellis.x > 1330.0;
    let kx = x + 46;
    let b = Body {
        x: kx as f32,
        y: (y + 3) as f32,
        facing: if near { Facing::Left } else { Facing::Right },
        pose: if look.helping { Pose::Reach } else { Pose::Stand },
        step: 0.0,
    };
    draw_person(Person::Kofi, &b, Pass::Colour, 255, t);
    if look.helping {
        // The string, between the two of you.
        let ex = look.ellis.x as i32 + if look.ellis.x as i32 > kx { -6 } else { 6 };
        let (a, c) = ((kx - 7, y - 15), (ex, y - 16));
        let mid = ((a.0 + c.0) / 2, a.1 + 4 + (sin(t as f32 * 0.08) * 1.5) as i32);
        line(a.0, a.1, mid.0, mid.1, hex(0xf8f0d8));
        line(mid.0, mid.1, c.0, c.1, hex(0xf8f0d8));
    }
    // A flask, a radio, and a second cup.
    rectfill(x + 104, y - 9, 5, 10, hex(0x3a7a5c));
    rectfill(x + 104, y - 11, 5, 2, hex(0xe8e0d0));
    for i in 0..2 {
        rectfill(x + 111 + i * 7, y - 3, 4, 4, hex(0xf0e8d8));
    }
}

/// What is on your side of the street.
pub fn before(look: &StreetLook, seen: Seen, t: u32) {
    if seen(480, 40) {
        // Red, and older than anybody.
        let (x, y) = (522, WALK - 3);
        ellipsefill(x + 1, y + 1, 11, 3, al(hex(0x04040a), 80));
        let red = hex(0xc83a30);
        rectfill(x - 8, y - 38, 17, 38, red);
        rectfill(x - 8, y - 38, 4, 38, shade(red, 118));
        rectfill(x + 6, y - 38, 3, 38, shade(red, 74));
        ellipsefill(x, y - 39, 10, 4, shade(red, 112));
        rectfill(x - 9, y - 38, 19, 2, shade(red, 84));
        rectfill(x - 9, y - 3, 19, 4, hex(0x2a2430));
        rectfill(x - 5, y - 32, 11, 3, hex(0x1c1420));
        rectfill(x - 4, y - 25, 9, 9, hex(0xf4ecd8));
        for i in 0..3 {
            line(x - 2, y - 23 + i * 2, x + 2, y - 23 + i * 2, hex(0x6a6470));
        }
        if look.posted && look.near == Some(2) {
            rectfill(x - 3, y - 31, 7, 1, hex(0xfaf7ee));
        }
    }
    if seen(900, 60) {
        // Flowers, tied to the pole. Somebody changes the water.
        let (x, y) = (948, WALK - 5);
        rectfill(x, 64, 3, y - 64, hex(0x6a7078));
        rectfill(x - 8, y - 11, 9, 11, al(hex(0xc8e4ec), 190));
        rectfill(x - 8, y - 7, 9, 7, al(hex(0x8ac4dc), 190));
        rect(x - 8, y - 11, 9, 11, hex(0xf0f4f4));
        for (dx, dy, c) in [(-9, -22, 0xf4f0e8), (-5, -26, 0xf0c840), (-1, -23, 0xe87a8a), (-7, -18, 0xe87a8a), (-2, -18, 0xf4f0e8), (2, -28, 0x8a7ac8), (-11, -16, 0xf0c840)] {
            line(x - 4, y - 8, x + dx, y + dy, hex(0x4a8a4c));
            circfill(x + dx, y + dy, 2, hex(c));
            pset(x + dx, y + dy, hex(0xf8e8a0));
        }
        rectfill(x - 1, y - 20, 5, 2, hex(0xf4ecd8));
        // A small tram, tin, that somebody was finished with.
        rectfill(x + 8, y - 4, 11, 4, hex(0x2f5a6e));
        rectfill(x + 9, y - 6, 9, 2, hex(0xf4ecd8));
    }
    // Pigeons, with business of their own.
    for i in 0..4 {
        let home = 262 + i * 11 + (hash(i, 110) % 5) as i32;
        let d = (look.ellis.x as i32 - home).abs();
        if !seen(home - 90, 180) {
            continue;
        }
        let up = ((46 - d).max(0) * 3).min(110);
        let (x, y) = (home + up / 2, WALK + 5 - up);
        let flap = if up > 0 { (t / 3 + i as u32) % 2 * 4 } else { 0 } as i32;
        let peck = (up == 0 && (t / 20 + i as u32 * 7) % 5 == 0) as i32 * 3;
        let c = hex([0x8a90a4, 0x74788c, 0xa8a4a8, 0x8a90a4][i as usize]);
        ellipsefill(x, y - 3, 4, 2, c);
        circfill(x + 4, y - 6 + peck, 1, shade(c, 80));
        pset(x + 4, y - 4 + peck, hex(0x6ab08a));
        if up > 0 {
            line(x, y - 4, x - 3, y - 6 - flap, c);
            line(x, y - 4, x + 2, y - 7 - flap, c);
        } else {
            line(x, y - 1, x, y, hex(0xd88a70));
        }
    }
    // The dog from the step, who has walked further than you.
    if seen(1090, 60) {
        dog(1110, WALK + 4, t);
    }
}

fn dog(x: i32, y: i32, t: u32) {
    let fur = hex(0x8a6444);
    ellipsefill(x, y, 11, 2, al(hex(0x04040a), 60));
    ellipsefill(x, y - 7, 7, 4, fur);
    for lx in [-6, -3, 2, 5] {
        rectfill(x + lx, y - 4, 2, 5, shade(fur, 90));
    }
    circfill(x - 8, y - 12, 4, fur);
    rectfill(x - 13, y - 12, 4, 3, shade(fur, 126));
    pset(x - 14, y - 12, hex(0x1c1418));
    pset(x - 9, y - 13, hex(0x1c1418));
    trifill(x - 8, y - 15, x - 4, y - 14, x - 5, y - 9, shade(fur, 68));
    let wag = if t % 160 < 80 { (sin(t as f32 * 0.5) * 2.0) as i32 } else { 0 };
    line(x + 6, y - 9, x + 10, y - 12 + wag, fur);
    line(x - 5, y - 9, x - 3, y - 7, hex(0xc83c30));
}

/// A shelter, a bench, and a board that says two minutes.
pub fn stop(seen: Seen, t: u32) {
    // Past the front of the tram, so that nothing stands between you and
    // whoever is sitting in it.
    let (x, y) = (1776, WALK - 5);
    if !seen(x - 40, 120) {
        return;
    }
    let post = hex(0x4a6a74);
    rectfill(x, 62, 3, y - 62, post);
    rectfill(x + 60, 62, 3, y - 62, post);
    rectfill(x - 5, 57, 74, 6, hex(0x2f5a6e));
    rectfill(x - 5, 62, 74, 1, hex(0xd8a848));
    rectfill(x + 3, 66, 57, y - 72, al(hex(0xd8ecf0), 44));
    line(x + 6, 100, x + 26, 68, al(hex(0xffffff), 90));
    line(x + 10, 100, x + 30, 68, al(hex(0xffffff), 60));
    rectfill(x + 7, y - 12, 34, 3, hex(0xb07848));
    rectfill(x + 10, y - 9, 2, 9, post);
    rectfill(x + 36, y - 9, 2, 9, post);
    // The board.
    let bx = x - 36;
    rectfill(bx + 12, 74, 2, y - 74, IRON);
    rectfill(bx, 56, 27, 19, IRON);
    font(FONT_MICRO, 1);
    text("9", bx + 4, 59, hex(0xffb840));
    if t / 40 % 4 > 0 {
        text("2 MIN", bx + 4, 67, hex(0xffb840));
    }
    font(FONT_8X8, 1);
}

/// What comes on as the light goes.
pub fn lit(look: &StreetLook, seen: Seen, e: f32) {
    let _ = look;
    let k = ((e - 0.35) / 0.4).clamp(0.0, 1.0);
    if k <= 0.0 {
        return;
    }
    let warm = hex(0xffd488);
    for x in (40..1880).step_by(220) {
        if seen(x - 20, 80) {
            circfill(x + 21, WIRE - 3, 2, al(hex(0xfff0c0), (k * 255.0) as i32));
            glow(x + 21, WIRE - 2, 20, warm, 0.42 * k);
            glow_oval(x as f32 + 21.0, WALK as f32 - 4.0, 46.0, 10.0, warm, 0.2 * k);
        }
    }
    if seen(1766, 90) {
        glow_oval(1807.0, 90.0, 40.0, 32.0, hex(0xffe8c0), 0.2 * k);
    }
    // And a few people in.
    for (x, y, w, h) in [(329, 57, 40, 28), (432, 41, 12, 16), (541, 73, 14, 17), (586, 41, 12, 16), (725, 70, 12, 4), (1155, 38, 11, 11), (1257, 56, 11, 11), (1101, 74, 11, 11), (1353, 64, 6, 6)] {
        if seen(x, w) {
            rectfill(x, y, w, h, al(warm, (k * 170.0) as i32));
        }
    }
}

/// Nearest of all, and going past quickest: what grows along the bottom.
pub fn verge(cam: i32, t: u32) {
    // Chalk, first, on the flags. Somebody has drawn a tram, with everyone in it.
    let chalk = al(hex(0xfffaf0), 170);
    let (x, y) = (604, 142);
    if x < cam + W && x + 90 > cam {
        scrawl_box(x, y, 60, 17, chalk, 5);
        for i in 0..5 {
            circ(x + 8 + i * 11, y + 6, 3, al([hex(0xffd0e0), hex(0xd0f0ff), hex(0xfff0a0)][(i % 3) as usize], 190));
        }
        for i in 0..2 {
            circ(x + 14 + i * 32, y + 20, 4, chalk);
        }
        scrawl(x + 24, y, x + 32, y - 7, chalk, 2);
        circ(x + 78, y - 2, 6, al(hex(0xfff0a0), 190));
    }
    camera(0, 0);
    let from = cam * 5 / 4;
    for i in from / 7 - 3..(from + W) / 7 + 3 {
        let s = hash(i, 120);
        // It comes in drifts, with bare edge between.
        let thick = noise(i as f32 / 11.0, 0.5, 400, 7);
        if thick < 0.42 {
            continue;
        }
        let x = i * 7 - from + (s % 5) as i32;
        let tall = ((thick - 0.42) * 76.0) as i32 + (s / 5 % 9) as i32;
        let bend = (sin(t as f32 * 0.025 + i as f32 * 0.4) * 2.0) as i32;
        let c = shade(hex(0x3f7a48), 74 + (s / 9 % 34) as i32);
        for d in [-3, 0, 3] {
            line(x + d, H, x + d * 2 + bend, H - tall * 2 / 3 - (d + 3), c);
        }
        if s % 4 == 0 && tall > 9 {
            // Cow parsley.
            let top = H - tall - 9;
            line(x, H, x + bend, top + 4, c);
            for d in [-6, -3, 0, 3, 6] {
                line(x + bend, top + 5, x + d + bend, top + d.abs() / 3, c);
                rectfill(x + d + bend - 1, top + d.abs() / 3 - 1, 3, 2, hex(0xf8f4e8));
            }
        } else if s % 9 == 1 {
            circfill(x + bend, H - tall * 2 / 3 - 4, 2, hex(0xe06450));
        }
    }
    camera(cam, 0);
}
