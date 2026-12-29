//! Pictures of those who live below the Hollow King. They face right.

use crate::art::Pic;
use crate::art_foes::{draw, paint, stand};
use crate::gen::Foe;

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    let none = (0, 0);
    match f {
        // Horns, a helmet, and more shoulder than anyone needs.
        Foe::Reaver => stand(
            &[
                "...w......w.....", "...wn....nw.....", "....nHHHHn......", "....HhhhhhH.....", "....HhkkkkH.....", "....HhkJkJH.....", "....HHhkkHH.....", ".....HHkHH......", "..aaRRRRRRaa....",
                ".aAAqRrrRqAAa...", ".aAqqRrRRqqAa...", ".qq.RRrRRR.qq...", ".SS.RRRRRR.sS...", "....bbyybb......", "....RrRRrR......",
            ],
            &[
                &["....RRRRRR......", "....HH..HH......", "....Hh..Hh......", "....HH..HH......", "....HHH.HHH....."],
                &["....RRRRRR......", "...HHH..HHH.....", "...Hh....Hh.....", "..HHH....HH.....", "..HHH....HHH...."],
                &["....RRRRRR......", ".....HHHH.......", "....HhHh........", "....HHHH........", "....HHHHHH......"],
            ],
            none,
        ),
        Foe::Gravecaller => stand(
            &[
                "..n........n..", "..nn.n..n.nn..", "...nnn..nnn...", "....nuuuun....", "...uuUUUUuu...", "...uUnnnnUu...", "...uUkgnkgu...", "...uUnnknnu...", "...uuUNkNUu...", "..uuuuUUuuu...",
                ".uDuuuuuuuDu..", ".uDuUggUuuDu..", ".uu.uUUuu.uu..", ".n..uuuuu..n..",
            ],
            &[
                &["...uuuDuuuu...", "..uuUuDuuUuu..", "..uU.uUu.uUu..", ".uU..U...U..u."],
                &["...uuuDuuuu...", "..uUuuDuUuuu..", ".uu.uU.uU.uuu.", ".U...U..U...U."],
            ],
            none,
        ),
        // Eyes and knives; of the rest there is not much to see.
        Foe::Stalker => stand(
            &[
                "....BBBBB.....", "...BBCCCBB....", "...BCkkkkB....", "...BCkvkvB....", "....BkkkB.....", "..BBBCCBBB....", ".BBCBCCCBBB...", ".BC.BCCBB.BBw.", ".B..BCCB...ww.", ".w..BBBB......", "ww..BCCB......",
            ],
            &[
                &["...BBCCBB.....", "...BB..BB.....", "..BB...BB.....", "..B.....B.....", "..BB....BB...."],
                &["...BBCCBB.....", "..BB....BB....", ".BB......BB...", ".B........B...", ".BB.......BB.."],
                &["...BBCCBB.....", "....BBBB......", "....BBB.......", "...B.B........", "...BBBB......."],
            ],
            none,
        ),
        // At rest, its feelers one way and the other; wide open; and shut.
        Foe::Gazer => vec![eye(0.0, Lid::Open), eye(2.2, Lid::Open), eye(1.0, Lid::Wide), eye(4.0, Lid::Shut)],
        Foe::Juggernaut => vec![hulk(0), hulk(1), hulk(2)],
        _ => vec![draw(&["k"], none)],
    }
}

/// What a reaver and a gravecaller hold, as in `art_foes::gear`.
pub(crate) fn gear() -> [Pic; 2] {
    let g = |rows: &[&str]| draw(rows, (0, 0));
    [
        g(&[
            "....w..", "...hw..", "..hhhw.", ".hhhhw.", ".hHhhw.", ".hHhhw.", ".hHhhw.", ".hHhrw.", ".hHhrw.", ".hHrrw.", "..Hhh..", "..yyy..", "...m...", "...M...", "...m...",
        ]),
        g(&[
            "..qqq..", ".qlglq.", ".qgwgq.", ".qlglq.", "..qqq..", ".n.q.n.", "..nnn..", "...Z...", "...z...", "...Z...", "...Z...", "...z...", "...Z...", "...Z...", "...z...", "...Z...", "...Z...", "...z...",
        ]),
    ]
}

/// How far (`x`, `y`) is from the middle of an oval: below 1 inside.
fn oval(x: i32, y: i32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    ((x as f32 + 0.5 - cx) / rx).hypot((y as f32 + 0.5 - cy) / ry)
}

/// One of a few colours, from dark to light.
fn shade(tones: &[u32], k: f32) -> u32 {
    tones[((k * tones.len() as f32) as usize).min(tones.len() - 1)]
}

#[derive(Clone, Copy, PartialEq)]
enum Lid {
    Open,
    Wide,
    Shut,
}

/// An eye with a few feelers hanging from it.
fn eye(phase: f32, lid: Lid) -> Pic {
    const HIDE: [u32; 5] = [0x2A1630, 0x45203F, 0x66304E, 0x8E4560, 0xB4637A];
    paint(20, 20, |x, y| {
        let ball = oval(x, y, 10.0, 7.5, 8.6, 7.5);
        if ball > 1.0 {
            // Feelers, thinner towards the end.
            let (fx, fy) = (x as f32 + 0.5, y as f32);
            let long = |i: i32| 17.0 + [1.0, 3.0, 2.0, 0.0][i as usize];
            let on = (0..4).any(|i| y > 11 && fy < long(i) && (fx - (4.5 + 3.6 * i as f32 + (fy * 0.6 + phase + i as f32).sin() * (fy - 11.0) * 0.22)).abs() < if fy < 15.0 { 1.0 } else { 0.6 });
            return on.then_some(if y > 15 { HIDE[1] } else { HIDE[2] });
        }
        let light = (0.75 - oval(x, y, 7.5, 4.0, 13.0, 13.0) * 0.75).clamp(0.0, 1.0);
        let skin = if ball > 0.88 { HIDE[0] } else { shade(&HIDE, light + 0.18) };
        let open = match lid {
            Lid::Open => 4.6,
            Lid::Wide => 5.8,
            Lid::Shut => 1.0,
        };
        let white = oval(x, y, 12.0, 7.5, 5.6, open);
        if white > 1.0 {
            // Veins on the hide, and a rim round the lids.
            return Some(if white < 1.25 { HIDE[4] } else if (x * 3 + y * 5) % 11 == 0 { HIDE[1] } else { skin });
        }
        let iris = oval(x, y, 13.5, 7.5, 3.2, 3.2);
        let slit = oval(x, y, 13.8, 7.5, if lid == Lid::Wide { 0.8 } else { 1.3 }, 2.6);
        Some(match lid {
            Lid::Shut => HIDE[0],
            _ if slit < 1.0 => 0x14060C,
            Lid::Wide if iris < 1.0 => if iris < 0.6 { 0xFFF0A0 } else { 0xFF8A30 },
            _ if iris < 1.0 => if iris < 0.62 { 0xFF8A30 } else { 0xC23A2A },
            _ if (x + 2 * y) % 7 == 0 => 0xD89A90,
            _ => 0xF0E2CC,
        })
    })
}

/// A beast in plates down to the ground in front, and bare behind, where what
/// drives it glows. `step`: how it stands.
fn hulk(step: i32) -> Pic {
    const HIDE: [u32; 5] = [0x241A24, 0x3A2A34, 0x523A44, 0x6E5054, 0x8C6A66];
    const PLATE: [u32; 5] = [0x2C3040, 0x4A5064, 0x6C748A, 0x98A2B6, 0xD0D8E4];
    paint(32, 27, |x, y| {
        let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
        // Horn and head, low in front.
        if (oval(x, y, 24.0, 3.5, 7.0, 8.0) - 1.0).abs() < 0.13 && fx > 27.0 && y < 9 {
            return Some(if y < 4 { 0xFFFFFF } else { 0xD8CDB0 });
        }
        let head = oval(x, y, 25.5, 12.5, 5.6, 5.2);
        if head < 1.0 {
            let k = (0.95 - (fy - 7.0) / 12.0).clamp(0.0, 1.0);
            return Some(match (x, y) {
                (27..=28, 11) => 0xFF5A30,
                (26, 11) | (29, 11) | (26..=29, 10) => 0x14101A,
                (24..=30, 15) if x % 2 == 0 => 0x14101A,
                _ if head > 0.84 => PLATE[0],
                _ => shade(&PLATE, k),
            });
        }
        let body = oval(x, y, 13.5, 10.5, 12.5, 10.0);
        if body < 1.0 {
            let k = (0.92 - fy / 21.0).clamp(0.0, 1.0);
            if fx < 13.0 {
                // Bare hide, with embers under it.
                let glow = [(4.5, 9.5, 2.4), (8.0, 5.5, 2.0), (8.5, 12.5, 1.8)].iter().map(|g| oval(x, y, g.0, g.1, g.2, g.2)).fold(9.0, f32::min);
                return Some(if glow < 0.55 { 0xFFE88A } else if glow < 1.0 { 0xFF7A1E } else if glow < 1.4 { 0x8A3A20 } else if body > 0.9 { HIDE[0] } else { shade(&HIDE, k) });
            }
            // Bands of plate, each over the one behind it, with rivets.
            let band = ((fx - 13.0) + (fy - 10.0).powi(2) * 0.03) % 5.0;
            return Some(if band < 1.0 || body > 0.93 { PLATE[0] } else if band < 2.0 { PLATE[4] } else if y % 5 == 2 && (3.0..4.0).contains(&band) { PLATE[1] } else { shade(&PLATE, k) });
        }
        // Legs like tree trunks.
        let (near, far) = [(0.0, 0.0), (2.5, -2.5), (-1.5, 1.5)][step as usize];
        for (at, plate) in [(8.0 + near, false), (19.0 + far, true)] {
            let wide = if y > 24 { 4.6 } else { 3.6 };
            if y > 16 && (fx - at).abs() < wide {
                let tone = if (fx - at).abs() > wide - 1.0 { 0 } else if y == 21 { 1 } else if fx > at { 2 } else { 3 };
                return Some(if plate { PLATE[tone] } else { HIDE[tone] });
            }
        }
        None
    })
}
