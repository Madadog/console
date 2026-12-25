//! Pictures of the people of the village, and of small things that belong to
//! them or lie about in the open country.

use crate::art::Pic;
use crate::art_foes::draw;

/// A leg of something, roasted.
const MORSEL: [&str; 7] = ["....cc.", "..cccdc", ".ccncdc", ".cccddc", ".dcdddd", "wwdddd.", "ww....."];

/// What people lose: a kettle, tongs, a basket, a lamp and a kite.
const LOST: [[&str; 8]; 5] = [
    ["...cccc....", "..c....c...", "..c....c...", "...nnnn....", ".ccnccccdc.", "ccncccccdcc", ".cccccccdc.", "..dcccdd..."],
    ["cc.......cc", "dcc.....ccd", ".dcc...ccd.", "..dcc.ccd..", "...dcyyd...", "...ccdcc...", "..cd...dc..", "..dcc.ccd.."],
    ["...ccccc...", "..c.....c..", ".c..r.r..c.", ".cgrgrgrgc.", "ccccccccccc", ".dcdcdcdcd.", ".cdcdcdcdc.", "..dcdcdcd.."],
    ["....ddd....", "...d...d...", "...ccccc...", "...dyyyd...", "...dynyd...", "...dyyyd...", "..ccccccc..", "..ddddddd.."],
    ["......ccd..", ".....cccdd.", "....ccccddd", "....dddcccc", ".n..dddccc.", "n.n..ddcc..", "n..n..dc...", ".n..nn....."],
];

/// Hester: a grey bun and a shawl.
const HESTER: [&[&str]; 3] = [
    &[
        "...aa.......", "..aaaa......", "..aaaaaaa...", "...aaasks...", "...aassss...", "....DDDD....", "...DDDDDD...", "..cDDDDDDc..",
        "..cdcDDcdc..", "..s.cccc.s..", "...cccccc...", "..cccccccc..", "..cccdcccc..", "...bb..bb...",
    ],
    &[
        "...aa.......", "..aaaa......", "..aaaaaaa...", "...aaasks...", "...aassss...", "....DDDD....", "...DDDDDD...", "..cDDDDDDc..",
        "..cdcDDcdc..", "..s.cccc.s..", "...cccccc...", "..ccccdccc..", ".ccccccdcc..", "..bb....bb..",
    ],
    &[
        "...aa.......", "..aaaa......", "..aaaaaaa...", "...aaasks...", "...aassss...", "....DDDD....", "...DDDDDD...", "..cDDDDDDc..",
        "..cdcDDcdc..", "..s.cccc.s..", "...cccccc...", "..cccccccc..", "..ccdccccc..", "....bbbb....",
    ],
];

/// Bram: bald, in an apron.
const BRAM: [&[&str]; 3] = [
    &[
        "............", "....ssss....", "...ssssss...", "...ssksks...", "...MssssM...", "....MMMM....", "..ssbbbbss..", ".sssbmmbsss.",
        ".ss.bmmb.ss.", ".ss.bmmb.ss.", ".SS.bmmb.SS.", "....dddd....", "....d..d....", "....b..b....", "....bb.bb...",
    ],
    &[
        "............", "....ssss....", "...ssssss...", "...ssksks...", "...MssssM...", "....MMMM....", "..ssbbbbss..", ".sssbmmbsss.",
        ".ss.bmmb.ss.", ".ss.bmmb.ss.", ".SS.bmmb.SS.", "....dddd....", "...dd..dd...", "..bd....d...", "..b.....bb..",
    ],
    &[
        "............", "....ssss....", "...ssssss...", "...ssksks...", "...MssssM...", "....MMMM....", "..ssbbbbss..", ".sssbmmbsss.",
        ".ss.bmmb.ss.", ".ss.bmmb.ss.", ".SS.bmmb.SS.", "....dddd....", ".....dd.....", "....dbbd....", "....bb.bb...",
    ],
];

/// Tilda: a straw hat.
const TILDA: [&[&str]; 3] = [
    &[
        "....yyyy....", "...yyyyyy...", ".ooooooooooo", "...oosksk...", "...oossss...", "...o.ss.....", "...cccccc...", "..cwwwwwwc..",
        "..cwwwwwwc..", "..s.wwww.s..", "...cccccc...", "..cccccccc..", "..cccdcccc..", "...bb..bb...",
    ],
    &[
        "....yyyy....", "...yyyyyy...", ".ooooooooooo", "...oosksk...", "...oossss...", "...o.ss.....", "...cccccc...", "..cwwwwwwc..",
        "..cwwwwwwc..", "..s.wwww.s..", "...cccccc...", "..ccccdccc..", ".ccccccdcc..", "..bb....bb..",
    ],
    &[
        "....yyyy....", "...yyyyyy...", ".ooooooooooo", "...oosksk...", "...oossss...", "...o.ss.....", "...cccccc...", "..cwwwwwwc..",
        "..cwwwwwwc..", "..s.wwww.s..", "...cccccc...", "..cccccccc..", "..ccdccccc..", "....bbbb....",
    ],
];

/// Osric: a miner's helmet, and a beard under it.
const OSRIC: [&[&str]; 3] = [
    &[
        "......y.....", "....HhhhY...", "...HhhhhH...", "..HHHHHHHHH.", "...nsskss...", "...nnssss...", "....nnnn....", "..ccnnnncc..",
        ".cccdnndccc.", ".cc.dccd.cc.", ".ss.byyb.ss.", "....dddd....", "....d..d....", "....b..b....", "....bb.bb...",
    ],
    &[
        "......y.....", "....HhhhY...", "...HhhhhH...", "..HHHHHHHHH.", "...nsskss...", "...nnssss...", "....nnnn....", "..ccnnnncc..",
        ".cccdnndccc.", ".cc.dccd.cc.", ".ss.byyb.ss.", "....dddd....", "...dd..dd...", "..bd....d...", "..b.....bb..",
    ],
    &[
        "......y.....", "....HhhhY...", "...HhhhhH...", "..HHHHHHHHH.", "...nsskss...", "...nnssss...", "....nnnn....", "..ccnnnncc..",
        ".cccdnndccc.", ".cc.dccd.cc.", ".ss.byyb.ss.", "....dddd....", ".....dd.....", "....dbbd....", "....bb.bb...",
    ],
];

/// Pip, who comes up to their elbows.
const PIP: [&[&str]; 3] = [
    &[
        "............", "............", "............", "............", "...ooooo....", "..oooooooo..", "..oosksks...", "...osssss...",
        "....sss.....", "...ccccc....", "..cccccccc..", "..s.ccc..s..", "....ddd.....", "....d.d.....", "....bb.bb...",
    ],
    &[
        "............", "............", "............", "............", "...ooooo....", "..oooooooo..", "..oosksks...", "...osssss...",
        "....sss.....", "...ccccc....", "..cccccccc..", "..s.ccc..s..", "....ddd.....", "...dd..d....", "...b...bb...",
    ],
    &[
        "............", "............", "............", "............", "...ooooo....", "..oooooooo..", "..oosksks...", "...osssss...",
        "....sss.....", "...ccccc....", "..cccccccc..", "...sccc.s...", "....ddd.....", ".....dd.....", "....bbb.....",
    ],
];

/// Those of the village, by number: standing, and two strides.
pub(crate) fn villager(who: usize) -> Vec<Pic> {
    let cut = |frames: &[&[&str]], cloth| frames.iter().map(|f| draw(f, cloth)).collect();
    match who {
        0 => cut(&HESTER, (0x7A4E86, 0x4A2E58)),
        1 => cut(&BRAM, (0x8A8F9C, 0x3E3A48)),
        2 => cut(&TILDA, (0x5E9A5A, 0x3A6642)),
        3 => cut(&OSRIC, (0x9A7A4A, 0x5E4A34)),
        _ => cut(&PIP, (0xC8503A, 0x7E3024)),
    }
}

pub(crate) fn morsel() -> Pic {
    draw(&MORSEL, (0xB0603A, 0x7A3A22))
}

pub(crate) fn lost(which: usize) -> Pic {
    let cloth = [(0x8A93A8, 0x545C74), (0x9A98A8, 0x5A5668), (0xC89A5A, 0x8A6236), (0x9A7A4A, 0x5E4A34), (0xD8503A, 0x4A78C8)][which];
    draw(&LOST[which], cloth)
}
