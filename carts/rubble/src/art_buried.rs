//! Pictures of the buried city's foes, and the heap a husk leaves.

use crate::art::Pic;
use crate::art_foes::{draw, paint, stand};
use crate::cells::*;
use crate::gen::{hash, Foe};
use std::f32::consts::TAU;

/// Pictures of a dervish: so many turns of it nearly empty, and as many full.
pub(crate) const TURNS: usize = 4;

/// A coffin's lid: a striped hood around a painted face, crossed arms, bands.
pub(crate) const COFFIN: [&str; 32] = [
    ".....ssssss.....", "....sCbCbCbs....", "...sCbCbCbCbs...", "...sbbbbbbbbs...", "..sCbkkbbkkbCs..", "..sbCbbbbbbCbs..", "..sCbbkkkkbbCs..", "..sbCsbbbbsCbs..",
    ".sSCbsscCssbCSs.", "sSsCbCbCbCbCssSs", "ssSsCcCcCcCcsSss", "sscSSssssssSScss", "ssSccSssssSccSss", "sSsscSSSSSScssSs", "sSCCCCCCCCCCCCSs", "sSbbbbbbbbbbbbSs",
    "sSCCCCCCCCCCCCSs", "sSssScssssScssSs", ".sSsScssssScsSs.", ".sSCCCCCCCCCCSs.", ".sSssSckkcSssSs.", ".sSssckcckcssSs.", ".sSssSckkcSssSs.", ".sSCCCCCCCCCCSs.",
    "..sSssScsSsSSs..", "..sSssScsSssSs..", "..sSCCCCCCCCSs..", "..sSbbbbbbbbSs..", "...sSSSSSSSSs...", "..ssssssssssss..", "..sSSSSSSSSSSs..", "..ssssssssssss..",
];

const LEGS: [&[&str]; 3] = [
    &["....ccdc....", "....c..d....", "....d..c....", "....cc.cc..."],
    &["....ccdc....", "...cc..dc...", "...d....c...", "..cc....cc.."],
    &["....ccdc....", ".....cd.....", "....dcc.....", "....cc.cc..."],
];

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    let none = (0, 0);
    match f {
        // Two strides, and reared up with its wings out.
        Foe::Scarab => vec![
            draw(&["...tttt....", "..tvtItto..", ".ttItIItTko", ".tItIItITkk", ".TTTTTTTTo.", "..k.k..k.k."], none),
            draw(&["...tttt....", "..tvtItto..", ".ttItIItTko", ".tItIItITkk", ".TTTTTTTTo.", ".k..k.k..k."], none),
            draw(&[".v....o..o.", ".vvt...koo.", "..vtItTTkk.", ".ttItIItT..", ".tItIITT.k.", ".TTTTTk.k..", "..k.k......"], none),
        ],
        // Three strides, arms out, and halfway up from the ground.
        Foe::Husk => {
            let linen = (0xE2CF9C, 0xA08450);
            let top = [
                "....cccc....", "...cdcccc...", "...cckYkc...", "...ddckdd...", "....cdcc....", "..cccccdc...", ".ccddccccd..", ".c.ccddcccc.", ".d.dcccd.cc.",
                "c...ddcc..d.",
            ];
            let mut v = stand(&top, &LEGS, linen);
            v.push(draw(
                &[
                    ".......cccc.......", "......cdcccc......", "......cckYkc......", "......ddkkkd......", ".......cdkk.......", "......cccccccccdm.", ".....ccddccddcccm.",
                    "....ccdccdc....d..", "....d.ccccdcccdcm.", "...c..cddcc....cm.", ".......ccdc.......", "......cc..dc......", "......d....c......", ".....cc....cc.....",
                ],
                linen,
            ));
            v.push(draw(
                &["....cccc....", "...cdcccc...", "...cckYkc...", "..cddckdd...", "..cccdccccc.", ".cdcccdcd.cc", ".cccddcccd.d", "cdcccccdcccc", "ccddccddcccd"],
                linen,
            ));
            v
        }
        _ => (0..2 * TURNS).map(|i| whirl(i % TURNS, i >= TURNS)).collect(),
    }
}

/// Someone hooded, arms out and skirts flying, on a foot of whirling sand.
/// `turn`: how many parts of a fold it has turned by.
fn whirl(turn: usize, full: bool) -> Pic {
    let (w, h) = (20, 20);
    let phase = turn as f32 / TURNS as f32;
    paint(w, h, |x, y| {
        let (dx, fy) = (x as f32 + 0.5 - w as f32 / 2.0, y as f32);
        let grain = hash(x, y + turn as i32 * 31, 7) % 16;
        // The arms go round: now out to the sides, now across the front.
        let arm = 8.5 - 4.5 * (phase * TAU / 2.0).sin();
        let half = match y {
            0..=6 => [1.6, 2.8, 3.4, 3.6, 3.6, 3.2, 2.4][y as usize],
            7..=11 => 2.6,
            12..=16 => 3.0 + (fy - 11.0) * if full { 1.25 } else { 0.8 },
            _ => (20.0 - fy) * if full { 1.5 } else { 0.9 },
        };
        let rise = if dx > 0.0 { 0.0 } else { 1.0 };
        if (8..=9).contains(&y) && dx.abs() > 2.6 && dx.abs() < arm && y as f32 - rise == 8.0 {
            return Some(if dx.abs() > arm - 1.5 { 0xC07E60 } else { 0x34506E });
        }
        if dx.abs() <= half {
            // Folds, bunched up towards the edges as they are on anything round.
            let fold = ((dx / half).asin() * 3.0 + phase * TAU).sin();
            return Some(match y {
                3..=4 if (-0.6..2.9).contains(&dx) => if y == 4 && (x == 10 || x == 12) { 0xFFE88A } else { 0x16121E },
                0..=6 => if dx < -1.8 { 0x22384E } else if y < 2 { 0x4E7090 } else { 0x34506E },
                7..=10 => if fold > 0.2 { 0x34506E } else { 0x22384E },
                11 => 0xC99A56,
                12..=16 => [0x8A5E34, 0xC08C4C, 0xE6C27C][(fold * 1.4 + 1.5) as usize % 3],
                _ if grain < 5 => return None,
                _ => if fold > 0.0 { 0xEBCB82 } else { 0xB58A4A },
            });
        }
        // Sand flies about it, the more the fuller it is.
        let out = dx.abs() / (4.5 + fy * 0.35);
        (full && out < 1.5 && grain < 5 || !full && out < 1.2 && grain == 0).then_some(if grain % 2 == 0 { 0xEBCB82 } else { 0xB58A4A })
    })
}

/// A husk in a heap: linen, with some bones sticking out.
pub(crate) fn heap(left: bool) -> (i32, i32, Vec<u16>) {
    const ROWS: [&str; 7] = [
        "..........bbb.....", ".........bbbbb....", "...nn....bkbkb....", "..nNNnn..bbbbb.nn.", ".nnnnNNnnnbkbnnNNn", "nNNnbbbbnnNNnnnnnn", "nnnnnnNNnnnnnnNNnn",
    ];
    let w = ROWS[0].len();
    let pixel = |i: usize| {
        let x = if left { w - 1 - i % w } else { i % w };
        match ROWS[i / w].as_bytes()[x] {
            b'n' => cell(LINEN, 11 + (hash(i as i32, 3, 1) & 3) as u8),
            b'N' => cell(LINEN, 5),
            b'b' => cell(BONE, 12),
            b'k' => cell(BONE, 0),
            _ => 0,
        }
    };
    (w as i32, ROWS.len() as i32, (0..w * ROWS.len()).map(pixel).collect())
}
