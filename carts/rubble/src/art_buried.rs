//! Pictures of the buried city's foes.

use crate::art::Pic;
use crate::art_foes::draw;
use crate::gen::Foe;

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    match f {
        Foe::Scarab => vec![draw(&["..IIIII...", ".IIjIIII..", "IIjIIIIIkk", "IIIIIIIIky", ".k.k.k.k.."], (0, 0))],
        Foe::Husk => vec![draw(&["....nnnn....", "...nnNnnn...", "...nNkkrk...", "...nnnnnn...", "....NnnN....", "...nnnnnn...", "..nNnnNnnnn.", "..nnNnnNn.nn", "...nnnnnn...", "...NnnNnn...", "...nn..nn...", "...nN..Nn...", "...nn..nn...", "...nnn.nnn.."], (0, 0))],
        _ => vec![draw(&["...oooooo...", "..oyyyyyyo..", "..oykyykyo..", "...oyyyyo...", ".oooyyyyooo.", "oyyyyyyyyyyo", ".ooyyyyyyoo.", "..oyyyyyyo..", "...oyyyyo...", "...oyyyyo...", "....oyyo....", "....oyyo....", "....oyyo....", ".....oo.....", ".....oo....."], (0, 0))],
    }
}
