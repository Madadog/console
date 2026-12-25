//! Pictures of the clockworks' foes.

use crate::art::Pic;
use crate::art_foes::draw;
use crate::gen::Foe;

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    match f {
        Foe::Sentry => vec![draw(&["..yyyyyyyy..", "...HyyyyH...", "....HhhH....", "...hhhhhh...", "..hhrhhrhhh.", "..hHhhhhHhww", "...hHHHHh...", "....hhhh...."], (0, 0))],
        Foe::Hound => vec![draw(&["..............yy", ".............yyy", "yy..yyyyyyyyyyry", ".yyyyHyyyHyyyyyy", "..yyyyyyyyyyyyww", "..yyHyyyyyHyy...", "..yy..yy..yy....", "..H...H...H.....", "..HH..HH..HH...."], (0, 0))],
        _ => vec![draw(&["....yyyy....", "...y....y...", "....yyyy....", "...y....y...", "....yyyy....", "...hhhhhh...", "..hhrhhrhh..", "..hhhhhhhh..", "..hHHHHHHh..", "...hhhhhh...", "...yyyyyy...", "....y..y....", "....y..y....", "...yy..yy...", "...yy..yy..."], (0, 0))],
    }
}
