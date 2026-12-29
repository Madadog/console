//! Pictures of the clockworks' foes. They all face right. What turns or
//! points somewhere, a key or a crossbow, is drawn by `clock_view.rs`.

use crate::art::{ink, Pic};
use crate::gen::Foe;

/// Brass from bright to dark, and copper.
pub(crate) fn metal(ch: u8) -> Option<u32> {
    Some(match ch {
        b'1' => 0xF6DC8E,
        b'2' => 0xCFA24C,
        b'3' => 0x8E6A2E,
        b'4' => 0x4E3A1C,
        b'5' => 0xF0A878,
        b'6' => 0xB8603A,
        b'7' => 0x5E2C1C,
        _ => return None,
    })
}

fn draw(rows: &[&str]) -> Pic {
    let w = rows[0].len() as i32;
    let mut px = Vec::with_capacity(rows.len() * w as usize);
    for r in rows {
        assert_eq!(r.len() as i32, w, "ragged sprite row {r:?}");
        px.extend(r.bytes().map(|b| metal(b).or_else(|| ink(b, (0, 0))).map_or(0, |c| (c << 8 | 255).swap_bytes())));
    }
    Pic { w, h: rows.len() as i32, px }
}

/// One top on several pairs of legs.
fn stand(top: &[&str], legs: &[&[&str]]) -> Vec<Pic> {
    legs.iter().map(|l| draw(&top.iter().chain(*l).copied().collect::<Vec<_>>())).collect()
}

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    match f {
        // Bolted to a ceiling, and on the legs it has for the floor.
        Foe::Sentry => vec![
            draw(&["HhhhhhhhhH", "H.HHhhHH.H", "...HhhH...", "..122221..", ".21111222.", ".11112222.", ".21122223.", "..322233..", "...3333..."]),
            draw(&["...3333...", "..122221..", ".21111222.", ".11112222.", ".21122223.", ".H322233H.", "H.h3333h.H", "H..H..H..H", ".H......H."]),
        ],
        // Its head low, a wheel in its flank: standing, stretched out, gathered.
        Foe::Hound => stand(
            &[
                "..............33..", "3...........32123.", "33.........322r2h.", ".33..22222222222hh", "..32111112223Hh.hw", "..22134431122H....", "..2214hh411223....", "..3223443122333...",
            ],
            &[
                &["..33.3222233.33...", "..H...4334....H...", "..H...........H...", "..kk..........kk.."],
                &[".33..3222233..33..", "HH....4334.....HH.", "H................H", "kk...............k"],
                &["...333322333.33...", "....HH4334.HHH....", ".....H.....HH.....", "....kk....kk......"],
            ],
        ),
        // A ball on a stack of windings, on a barrel that walks.
        _ => stand(
            &[
                "....4hh4....", "...hwwhhH...", "...hwhhHH...", "....HhHH....", ".....66.....", "..56666667..", "...777777...", "..55666667..", "...777777...", "..55666667..", "..32222223..", "..21111223..",
                "..2kr22kr3..", "..32222233..", "...433334...",
            ],
            &[&["....3..3....", "....H..H....", "...HH..HH..."], &["...3....3...", "...H....H...", "..HH....HH.."], &[".....33.....", ".....HH.....", "....HHHH...."]],
        ),
    }
}
