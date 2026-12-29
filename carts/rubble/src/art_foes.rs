//! Pictures of the foes that `art.rs` doesn't have, and what they hold.
//! They all face right.

use crate::art::{ink, Pic};
use crate::cells::color;
use crate::gen::{prop_cells, Foe, Prop};

/// More colours than the player's; whatever isn't here is in `art::ink`.
pub(crate) fn hue(ch: u8) -> Option<u32> {
    Some(match ch {
        // Ghost, stone, ice, mushroom, old wood, furnace and royal cloth.
        b't' => 0x6FC4BE,
        b'T' => 0x1E3E4C,
        b'v' => 0xC4F6EA,
        b'a' => 0xB0B3BE,
        b'A' => 0x7D808E,
        b'q' => 0x50535F,
        b'Q' => 0x2E3038,
        b'i' => 0xE2F7FF,
        b'I' => 0x5488BE,
        b'j' => 0x9CCBEE,
        b'f' => 0xD98AC4,
        b'F' => 0x8A4A86,
        b'E' => 0x552E5C,
        b'z' => 0xA87445,
        b'Z' => 0x5E3C26,
        b'O' => 0xFF7A1E,
        b'Y' => 0xFFE88A,
        b'u' => 0x3A2450,
        b'U' => 0x21142F,
        b'x' => 0x6E2B4A,
        b'X' => 0x43182F,
        b'e' => 0xA8485E,
        b'D' => 0x8463AC,
        // What hides in the dark.
        b'B' => 0x1C1A2C,
        b'C' => 0x343250,
        b'J' => 0xFF4A3A,
        _ => return None,
    })
}

pub(crate) fn draw(rows: &[&str], cloth: (u32, u32)) -> Pic {
    let w = rows[0].len() as i32;
    let mut px = Vec::with_capacity(rows.len() * w as usize);
    for r in rows {
        assert_eq!(r.len() as i32, w, "ragged sprite row {r:?}");
        px.extend(r.bytes().map(|b| hue(b).or_else(|| ink(b, cloth)).map_or(0, |c| (c << 8 | 255).swap_bytes())));
    }
    Pic { w, h: rows.len() as i32, px }
}

/// A picture worked out pixel by pixel, 0xRRGGBB or nothing.
pub(crate) fn paint(w: i32, h: i32, f: impl Fn(i32, i32) -> Option<u32>) -> Pic {
    Pic { w, h, px: (0..w * h).map(|i| f(i % w, i / w).map_or(0, |c| (c << 8 | 255).swap_bytes())).collect() }
}

/// One top on several pairs of legs.
pub(crate) fn stand(top: &[&str], legs: &[&[&str]], cloth: (u32, u32)) -> Vec<Pic> {
    legs.iter().map(|l| draw(&top.iter().chain(*l).copied().collect::<Vec<_>>(), cloth)).collect()
}

/// A picture of a prop as the world makes it.
pub fn prop(p: Prop) -> Pic {
    let (w, h, cells) = prop_cells(p, 3);
    Pic { w, h, px: cells.iter().map(|&c| if c == 0 { 0 } else { color((c >> 8) as u8, c as u8) | 0xFF00_0000 }).collect() }
}

const BONES: [&[&str]; 3] = [
    &["....nnnn....", "....n..n....", "....N..N....", "....nn.nn..."],
    &["....nnnn....", "...nn..nn...", "...N....N...", "..nn....nn.."],
    &["....nnnn....", ".....nn.....", "....NNN.....", "....nn.nn..."],
];

pub fn foe(f: Foe) -> Vec<Pic> {
    let none = (0, 0);
    match f {
        Foe::Archer => stand(
            &[
                "....dddd....", "...dcccccd..", "..dccddddd..", "..dcdkkrk...", "..dcdnnnn...", "...dcnkNk...", "...ddcc.....", "..ccccccc...", "..ncddcdn...",
                "..n.cccc.n..",
            ],
            &BONES,
            (0x5E8C4A, 0x2E4A2C),
        ),
        Foe::Spider => vec![
            draw(
                &[
                    "....D......D....", "...D.D....D.D...", "..D..DDDDDD..D..", ".D..DppxxppDD.D.", ".D.DppxpxppppDD.", "D..DppppppDprkrD", "D.DDDppppDDpkkpD", "D.D.DDDDDDDDnpn.",
                    "..D..D..D..D.D..", ".D..D....D..D.D.",
                ],
                none,
            ),
            draw(
                &[
                    "...D........D...", "...DD......DD...", "..D..DDDDDD.D...", "..D.DppxxppDD.D.", ".D.DppxpxppppDD.", ".D.DppppppDprkrD", ".DDDDppppDDpkkpD", "D...DDDDDDDDnpn.",
                    "D...D.D..D.D..D.", "...D..D..D..D..D",
                ],
                none,
            ),
            // Drawn up, on the ceiling or about to jump.
            draw(
                &[
                    "................", "......DDDD......", "..DDDDpppDDDDD..", ".D.DppxxxppD..D.", ".DDDpppxpppppDD.", ".D.DppxxxpDprkrD", ".D..DppppDDpkkpD", "..D.DDDDDDDDnpn.",
                    "..D.D.D..D.D.D..", "...D...DD...D...",
                ],
                none,
            ),
        ],
        Foe::Bomber => stand(
            &[
                "....RRRR....", "...RrrrrR...", ".g.ggggggg.g", ".Gg.yykyyk.G", "..ggyykyykG.", "...gggggggG.", "....gwkwkg..", "...mmbbmm...", "..gmrmmrmg..",
                "..Gmrmmrmg..",
            ],
            &[
                &["...bbyybb...", "....M..M....", "...bb..bbb.."],
                &["...bbyybb...", "...M....M...", "..bb....bbb."],
                &["...bbyybb...", "....MMM.....", "....bbbbb..."],
            ],
            none,
        ),
        Foe::Wraith => vec![
            draw(
                &[
                    ".....tttttt...", "...ttvvvvvtt..", "..ttvTTTTTTt..", "..tvTTwTTwTt..", "..tvTTwTTwTt..", "..tvTTTTTTTt..", "..ttTTTkkTTt..", ".tttvTTTTTt...", ".ttttvtttttvv.",
                    "tttttvtttttt.v", "ttTttvtttTtt..", "tT.tttttttT...", "t..ttTtttT....", "...tT.ttT.....", "..tt...tT.....", "..T.....t.....",
                ],
                none,
            ),
            draw(
                &[
                    ".....tttttt...", "...ttvvvvvtt..", "..ttvTTTTTTt..", "..tvTTwTTwTt..", "..tvTTwTTwTt..", "..tvTTTTTTTt..", "..ttTTTkkTTt..", ".tttvTTTTTt...", ".ttttvtttttvv.",
                    "tttttvtttttt.v", "ttTttvtttTtt..", "tT.tttttttT...", "tT..ttTttT....", ".t...tT.tt....", "......tT.tT...", ".......t..T...",
                ],
                none,
            ),
            // Mouth open, claws out.
            draw(
                &[
                    ".....tttttt...", "...ttvvvvvtt..", "..ttvTTTTTTt..", "..tvTwwTwwTt..", "..tvTTwTTwTt..", "..tvTTTTTTTt..", "..ttTTkkkkTt..", ".tttvTkkkkTt.v", ".ttttvTkkTtvv.",
                    "tttttvtttttt.v", "ttTttvttttvvvv", "tT.ttttttT...v", "t..ttTtttT....", "...tT.ttT.....", "..tt...tT.....", "..T.....t.....",
                ],
                none,
            ),
        ],
        Foe::Golem => {
            let top = [
                ".....aaaaa........", "....aaAAAAA.......", "....aAOYAOY.......", "....aAAAAAAq......", "..aaaqqqqqaaaa....", ".aaaaaaaaaaaAAA...", ".aAAaaaaaAAaaAAq..",
                "aaAqaaaAAAAaqAAAq.", "aAAqaaAAqAAAq.AAq.", "aAq.AAAAqqAAq.AAq.", "aAq.AAAAAAAqq.aAAq", "aAAq.qAAAAqq.aaAAq", "aAAAq.qqqqq..aAAAq", ".AAq.........qAAq.",
            ];
            let legs: [&[&str]; 2] = [
                &["....aAAqqAAq......", "....aAq..aAq......", "....aAq..aAq......", "...aaAq..aAAq.....", "...AAAq..AAAq....."],
                &["....aAAqqAAq......", "...aAAq..aAAq.....", "..aAAq....aAq.....", "..aAAq....aAAq....", "..AAAq....AAAq...."],
            ];
            stand(&top, &legs, none)
        }
        Foe::Burrower => vec![
            draw(
                &[
                    "................", ".....xxxxx......", "...xxeeeeexx....", "..xeeXeeXeeex...", ".xeeXeeXeeeekkx.", ".xeXeeXeeeesskw.", "xeeXeeXeeexswww.", "xeXeeXeeeexXkkw.",
                    ".xXeeXeeexXswww.", ".wXXwXXXwXXwXXw.", "..w..w..w..w....",
                ],
                none,
            ),
            draw(
                &[
                    "................", "................", "....xxxxxx......", "..xxeeXeeexxx...", ".xeeXeeXeeeekkx.", "xeeXeeXeeeeeskww", "xeXeeXeeeexsww..", "xeXeeXeeeexXkkk.",
                    ".xXeeXeeexXsww..", "..wXXwXXXwXXXwww", ".w..w..w..w.....",
                ],
                none,
            ),
        ],
        Foe::Mimic => vec![
            prop(Prop::Chest),
            draw(
                &[
                    "....zzzzzzzzzzz.....", "..zzzZzzzzzzZzzzz...", ".zzzzZzyyzzzZzzzzz..", ".zwzzZzzzzzzZzwzzzz.", ".ZwwZZwwZZwwZwwZZww.", "..kwkkkwkkkwkkwkkw..", "..kRkkkkkkkkkkkkk...",
                    "..kRrrrkkkkkkkwkkw..", "..krrrrrrrrkwkwwkww.", ".ZwRrrrrrrrrrwwZwwZ.", ".zzZzzzRRrrrrZzzzzz.", ".zzZzzzyyzRrrrzzzzz.", ".zzZzzzyyzzRrrrzzzz.", ".zzZzzzzzzzzRrrzzzz.",
                    ".ZZZZZZZZZZZZrrZZZZ.", "..ZZ.........ZZ.....",
                ],
                none,
            ),
            draw(
                &[
                    "....................", "...zzzzzzzzzzzzzz...", "..zzZzzzyyzzzzZzzz..", ".zzzZzzzzzzzzzZzzzz.", ".ZwwZwwZwwZZwwZwwZw.", ".zwwzwwzwwzzwwzwwzw.", ".zzZzzzyyyzzzzZzzzz.",
                    ".zzZzzzyyyzzzzZzzzz.", ".zzZzzzzyzzzzzZzzzz.", ".zzZzzzzzzzzzzZzzzz.", ".ZZZZZZZZZZZZZZZZZZ.", "...ZZ.........ZZ....",
                ],
                none,
            ),
        ],
        Foe::Guard => stand(
            &[
                "....rr......", "...rrhhhh...", "..rrhhhhhh..", "..rhHHHHHh..", "...hkkykyh..", "...hHHkHHh..", "....HHHHH...", "..HhhhhhhH..", ".hhHhhHhhHh.",
                ".HH.HyyyH.H.", ".nn.HHHHH.n.",
            ],
            &[
                &["....HhHhH...", "....hH.hH...", "....HH.HH...", "....hhh.hhh."],
                &["....HhHhH...", "...hH...hH..", "..HH....HH..", "..hhh...hhh."],
                &["....HhHhH...", ".....hHH....", "....HHHH....", "....hhhhh..."],
            ],
            none,
        ),
        Foe::Shaman => stand(
            &[
                "..g.r..y.r..", "..gGrGyGrG..", "...nnnnnnn..", "..nnnnnnnnn.", "..nkknnkkNn.", "..nkgnnkgNn.", "..NnnNNnnN..", "...nkNkNk...", "..ppNNNNpp..",
                ".ppppppppPp.", ".sPppyyppPs.", "..PpppppPP..",
            ],
            &[
                &["..PppPppPP..", "...PP.PPP...", "...ss..ss..."],
                &["..PppPpppP..", "..PPP..PPP..", "..ss....ss.."],
                &["...PpPppP...", "...PPPPP....", "....ssss...."],
            ],
            none,
        ),
        Foe::Frost => stand(
            &[
                "...i..i..i..", "...ij.i.ji..", "...jijijij..", "..jiiiiiij..", "..iiIIIIIi..", "..jiIwIIwI..", "..iiIIIIII..", ".jjiIIIIi...", ".jjjiiiijjj.",
                ".jIjjjjjjIi.", ".iIjjiijjI..",
            ],
            &[
                &["..IjjiijjI..", "..IjjjjjjI..", ".IIjjIjjjII.", ".I.IjI.jI.I."],
                &["..IjjiijjI..", ".IjjjjjjjI..", ".IjjIjjjjII.", "II.jI..IjI.."],
                &["..IjjiijjI..", "..IjjjjjjI..", "..IjjjIjjII.", "..I.jIjI.jI."],
            ],
            none,
        ),
        Foe::Sporeling => {
            let cap = [
                ".....ffffff.....", "...fffwwffff....", "..ffffwwfffwff..", ".fwwffffffwwwff.", ".fwwfffwfffwffF.", "ffffffFFFfffffFF", "FFFFFFEEEFFFFFFE", ".EEEnnnnnnnEEE..",
            ];
            let swollen = [
                "...ffffffffff...", "..ffwwwfffffff..", ".ffwwwwffffwwff.", "ffffwwffffwwwwff", "fwwfffffwffwwfff", "fwwffffwwwffffFF", "FFFfffFFFFFfFFFF", "EFFFFFEEEEFFFFFE",
            ];
            let body: [&[&str]; 2] =
                [&["....nnknnkn.....", "....nnknnkn.....", "...Nnnnnnnn.....", "...Nnnrrnnn.....", "....Nnnnnn......", "....NN..NN......"], &["....nnknnkn.....", "....nnknnkn.....", "...Nnnnnnnn.....", "...Nnnrrnnn.....", "....Nnnnnn......", "...NN....NN....."]];
            let mut v = stand(&cap, &body, none);
            v.push(stand(&swollen, &body[..1], none).remove(0));
            v
        }
        Foe::Warden => {
            let top = [
                "...........HHHHHHH..........", "..........HhhhhhhhH.........", ".........HhhhhhhhhhH........", ".........HhHHHHHHHHH........", ".........HhkOOkkOOkH........", ".........HhHHHhHHHHH........", ".........HhhHkHkHkHH........",
                "..........HhHkHkHkH.........", ".....dd...HHHHHHHHH..dd.....", "...ddccddd.HHHHHHH.dddccd...", "..dHHHHHccccccccccccHHHHHd..", ".dHhhhhHHcchcccccccHHhhhhHd.", ".dHhhHHHcccchHcccccHHhhhHHd.", ".ddHHHHdcccccchcccccdHHHHdd.",
                ".cccdd.dcccccccHhcccd.ddccc.", ".cccc..dccccccccchccd..cccc.", ".cccc..ddccccccccchHd..cccc.", ".HHHH..ddddccccccdddd..HHHH.", ".HhhH..bbbbbyyybbbbbb..HhhH.", ".HHHH..bmmmbyybbmmymb..HHHH.", ".Ssss...dddddddddyydd..sssS.",
                "..sss...ddddddddyydyy..sss..", "........dddddddddddd........",
            ];
            let legs: [&[&str]; 2] = [
                &["........ddddd..ddddd........", "........dccd....dccd........", "........dccd....dccd........", "........HhhH....HhhH........", "........HhhH....HhhH........", ".......HhhhH....HhhhH.......", ".......HHHHHH...HHHHHH......"],
                &["........ddddd..ddddd........", ".......dccd......dccd.......", ".......dccd......dccd.......", "......HhhH........HhhH......", "......HhhH........HhhH......", ".....HhhhH........HhhhH.....", ".....HHHHHH.......HHHHHH...."],
            ];
            stand(&top, &legs, (0x5A4888, 0x33284F))
        }
        Foe::Queen => {
            let top = [
                "..........PPPPPP........................", ".......PPPxxxxxxPPP...........yy..yy....", ".....PPxxxxeexxxxxxPP.........yYyyYy....", "....PxxxeeeeeexxxxxxxP.......pyyyyyyp...", "...PxxxeeweeweexxxxxxxP.....pppppppppp..",
                "..PxxeeeweeweeeexxxxxxP....ppprprprrppp.", "..PxxeeeeeeeeeeexxxxxxxPPPPppprrkrkrkpp.", ".PxxxxeeeweeeexxxxxxXXPpppppppprkrkrrpP.", ".PxxxxxxeeeexxxxxxxXXPpppPpppppppppppP..", ".PXxxxxxxxxxxxxxxXXXXPppPPppppppppppP...",
                ".PXXxxxxxxxxxxXXXXXXPPppPPPppppppnPnP...", "..PXXXXXXXXXXXXXXXXP.PPPPPPPPPPPPnPn....", "...PPXXXXXXXXXXXPPP..P..PP..PP..Pn.n....",
            ];
            let legs: [&[&str]; 2] = [
                &["..D..DDDDDDDDDD..D..D..D.D..D.D..D......", ".D..D..D...D..D...D.D.D..D..D..D..D.....", "D..D...D...D...D..DD..D..D..D..D...D....", "D..D..D....D...D..D...D.D...D...D...D...", "...D..D.....D..D..D...D.D....D..D...D...", "..D...D.....D...D.D..D..D....D...D...D.."],
                &["...D.DDDDDDDDDD.D..D..D..D..D.D..D......", "..D..D.D...D..D..D.D..D...D.D..D...D....", "..D.D..D....D..D..DD...D..D..D..D...D...", ".D..D..D....D..D..D....D..D..D...D..D...", ".D..D...D...D...D.D....D...D..D..D...D..", ".D...D..D....D..D.D...D....D..D...D..D.."],
            ];
            stand(&top, &legs, none)
        }
        Foe::Smelter => {
            let top = [
                "..............HHHHHHH...............", ".............HhhhhhhhH..............", ".............HhHHHHHHHH.............", ".............HhHOYHOYHH.............", ".............HhHOOHOOHH.............", ".............HhHHHHHHHH.............",
                "..........HH.HHkYkOkYkH.HH..........", "........HhhhHHHkOkYkOkHHhhhH........", ".......HhhhhhHHHHHHHHHhhhhhhH.......", "......HhhhhhhhhHHHHHhhhhhhhhhH......", "......HhhHHhhhhhhhhhhhhhhHHhhH......", ".....HhhHHHHhhHHHHHHHhhhHHHhhhH.....",
                ".....HhHHQHHhHQQQQQQQHhhHQHHhhH.....", "....HhhHQ.HHhQOOYYYOOQhHH.QHhhHH....", "....HhHHQ.HHHQOYYwYYOQHHH.QHHhhH....", "...HhhHQ..HHHQYYwwwYYQHHH..QHhhH....", "...HhhHQ..HHHQOYYwYYOQHHH..QHhhHH...", "...HhHHQ..HHHQkOkYkOkQHHH..QHHhhH...",
                "..HhhHQ...HHHQkOkOkOkQHHH...QHhhH...", "..HhhHQ...QHHHQQQQQQQHHHQ...QHhhHH..", ".HHhhHHQ..QHHHHHHHHHHHHHQ..QHHhhhH..", ".HhhhhHQ..QQHHQQHHHQQHHQQ..QHhhhhHH.", ".HhhhhHHQ..QHHHHHHHHHHHQ..QHHhhhhhH.", ".HHhhHHQ...QQQQQQQQQQQQQ...QHHhhHHH.",
                "..QHHQQ....HHHHHQQQHHHHH....QQHHQQ..",
            ];
            let legs: [&[&str]; 2] = [
                &[
                    "...........HhhHQ...QHhhH............", "..........HhhHHQ...QHhhHH...........", "..........HhhHQ.....QHhhH...........", "..........HOOHQ.....QHOOH...........", "..........HhhHQ.....QHhhH...........", "..........HhhHQ.....QHhhH...........",
                    ".........HhhhHHQ...QHHhhhH..........", ".........HhhhhhHQ..QHhhhhhH.........", "........HHHHHHHHQ..QHHHHHHHH........",
                ],
                &[
                    "..........HhhHHQ...QHHhhH...........", ".........HhhHHQ.....QHHhhH..........", ".........HhhHQ.......QHhhH..........", "........HOOHQ.........QHOOH.........", "........HhhHQ.........QHhhH.........", "........HhhHQ.........QHhhH.........",
                    ".......HhhhHHQ.......QHHhhhH........", ".......HhhhhhHQ......QHhhhhhH.......", "......HHHHHHHHQ......QHHHHHHHH......",
                ],
            ];
            stand(&top, &legs, none)
        }
        Foe::King => {
            let top = [
                "........y...y...y.....", "........yy.yYy.yy.....", "........yYyyryyYy.....", "........yyyyyyyyy.....", ".......nnnnnnnnnnn....", ".......nnnnnnnnnnN....", ".......nnkkknnkkkN....", ".......nnkgknnkgkN....", ".......NnkkknnkkkN....", "........NnnnkknnN.....",
                "........nkNkNkNkn.....", ".........NNkNkNN......", "......yy..NNNNN..yy...", ".....yYyuuuuuuuuyYy...", "....uuyuuuunnuuuuyuu..", "....uuuuUUnnnnUUuuuu..", "...uuuUUkkNkkNkkUUuu..", "...uuUUkknnnnnnkkUuu..", "...uuU.kkkNkkNkk.Uuu..", "...uu..uknnnnnnku.uuu.",
                "...nn..uukkNNkkuu.nn..", "...nN.uuyyyyyyyyuu.n..", "......uuuUxxxxUuuu....", ".....uuuUxxxxxxUuuu...", ".....uuuUxxxxxxUuuu...",
            ];
            let hem: [&[&str]; 2] = [
                &["....uuuUUxxxxxxUUuuu..", "....uuUUUXxxxxXUUUuu..", "...uuuUU.XxxxXX.UUuuu.", "...uuUU..XX.XXX..UUuu.", "...uU....X...X.....Uu.", "..uU................U."],
                &["....uuuUUxxxxxxUUuuu..", "...uuuUUUXxxxxXUUuuu..", "...uuUU..XxxxXX.UUuu..", "..uuUU...XXX.XX..UUuu.", "..uU......X...X...Uu..", "...U..............uU.."],
            ];
            stand(&top, &hem, none)
        }
        Foe::Sentry | Foe::Hound | Foe::Coil => crate::art_clock::foe(f),
        Foe::Scarab | Foe::Husk | Foe::Dervish => crate::art_buried::foe(f),
        Foe::Glutton | Foe::Worm | Foe::Engine => crate::art_bosses::foe(f),
        k if k.wild() => crate::art_wild::foe(k),
        k if k.is_fiend() => crate::art_fiends::foe(k),
        _ => vec![draw(&["k"], none)],
    }
}

/// What foes hold, pointing up, gripped at the middle of the bottom row: a
/// bow, a spear, a staff, a wand, the king's scythe; a shield, upright; and a
/// reaver's cleaver and a gravecaller's lantern.
pub const GEAR: usize = 8;
pub fn gear() -> [Pic; GEAR] {
    let g = |rows: &[&str]| draw(rows, (0x3F5E9E, 0x263A66));
    let [cleaver, lantern] = crate::art_fiends::gear();
    [
        g(&["....zzz....", "..zz...zz..", ".z.......z.", "z.........z", "wwwwwwwwwww"]),
        g(&[
            "..w..", ".whH.", ".whH.", "whhHH", ".hHH.", "..m..", "..m..", "..m..", "..M..", "..m..", "..m..", "..m..", "..M..", "..m..", "..m..", "..m..", "..M..", "..m..", "..m..", "..m..",
        ]),
        g(&[
            "..lgl..", ".lgggG.", ".gglgG.", ".ggggG.", "m.gGG.m", "mM.G.Mm", ".mMmMm.", "...m...", "...m...", "...M...", "...m...", "...m...", "...m...", "...M...", "...m...", "...m...",
        ]),
        g(&["...i...", "..iij..", ".iijjI.", "..jjI..", "...I...", "...a...", "...a...", "...A...", "...a...", "...a...", "...A...", "...a..."]),
        g(&[
            "......wwwwww......", "....whhhhhhhhw....", "...hhhHHHHHHhhhw..", "..hHHH....HHHHhhw.", "..Hy.........HHhhw", "...y...........Hhw", "...M............Hh", "...M.............H", "...m..............", "...M..............", "...M..............", "...m..............",
            "...M..............", "...M..............", "...m..............", "...M..............", "...M..............", "...m..............", "...M..............", "...M..............", "...y..............",
        ]),
        g(&[".hhhh", "hcccH", "hccdH", "hcydH", "hyyyH", "hcydH", "hccdH", "hccdH", "hccdH", "hccdH", ".hdH.", "..H.."]),
        cleaver,
        lantern,
    ]
}
