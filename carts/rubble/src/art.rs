//! Sprites, as text: one character per pixel, looked up in `ink`.

use crate::cells::*;
use crate::gen::Foe;
use crate::sim::Class;

/// An image, with pixels as R, G, B, A bytes in memory order.
#[derive(Clone)]
pub struct Pic {
    pub w: i32,
    pub h: i32,
    pub px: Vec<u32>,
}

/// 0xRRGGBB for a character; `.` is clear. `c`/`d` are the wearer's colours.
pub(crate) fn ink(ch: u8, cloth: (u32, u32)) -> Option<u32> {
    Some(match ch {
        b'c' => cloth.0,
        b'd' => cloth.1,
        b's' => 0xF0B890,
        b'S' => 0xC07E60,
        b'h' => 0xC9D2DE,
        b'H' => 0x7F8A9C,
        b'k' => 0x1A1622,
        b'b' => 0x5A3A28,
        b'y' => 0xFFD35A,
        b'o' => 0xE08A2C,
        b'r' => 0xC23A3A,
        b'R' => 0x7A1E2A,
        b'w' => 0xFFFFFF,
        b'n' => 0xE8E0C8,
        b'N' => 0xA79F88,
        b'g' => 0x7ED957,
        b'G' => 0x3C8A3C,
        b'l' => 0xC8F59A,
        b'p' => 0x5B3F7A,
        b'P' => 0x36254C,
        b'm' => 0x8C6A4A,
        b'M' => 0x5E4430,
        _ => return None,
    })
}

pub fn pic(rows: &[&str], cloth: (u32, u32)) -> Pic {
    let w = rows[0].len() as i32;
    let mut px = Vec::with_capacity(rows.len() * w as usize);
    for r in rows {
        assert_eq!(r.len() as i32, w, "ragged sprite row {r:?}");
        px.extend(r.bytes().map(|b| ink(b, cloth).map_or(0, |c| (c << 8 | 255).swap_bytes())));
    }
    Pic { w, h: rows.len() as i32, px }
}

const HEADS: [[&str; 5]; 9] = [
    ["....hhhh....", "...hhhhhhr..", "...hHHkkkr..", "...hhsssk...", "....hsss...."],
    ["....dddd....", "...dddddd...", "...ddksks...", "...ddssss...", "....dccc...."],
    ["..n.HHHH.n..", "..nHHHHHHn..", "...HHkskH...", "...oossoo...", "...oooooo..."],
    // A crested helm, a feathered hood, a tall hat and a lamp on a hard one.
    ["..rrrrrr....", ".rryyyyyy...", ".r.yyykkk...", ".r.yysskk...", "....ysss...."],
    [".rr.cccc....", "..rcccccc...", "...ccsksk...", "...ccssss...", "....cdss...."],
    ["......cc....", ".....ccc....", "....cyyc....", "..dddddddd..", "....sksk...."],
    ["....oooo.w..", "...oooooyyw.", "..ooooooo...", "...sskskS...", "....mmmm...."],
    // An iron mask, and a flat cap over a scarf.
    ["....HHHH....", "...HhhhhH...", "...HhkhkH...", "...HhhhhH...", "....HkHk...."],
    ["............", "...mmmmmM...", "..mmmmmMMMM.", "...sskskS...", "...rrrrRs..."],
];

const TORSO: [&str; 5] = ["...cccccc...", "..cccccccc..", "..sdccccds..", "..sdyyyyds..", "....dddd...."];

/// Standing, two strides, and in the air.
const LEGS: [[&str; 4]; 4] = [
    ["....dddd....", "....d..d....", "....d..d....", "....bb.bb..."],
    ["....dddd....", "...dd..dd...", "..dd....dd..", "..b......bb."],
    ["....dddd....", ".....ddd....", "....ddbb....", "....bb......"],
    ["....ddddd...", "...dd..ddb..", "..bd....b...", "..b........."],
];

pub fn cloth(c: Class) -> (u32, u32) {
    match c {
        Class::Sword => (0x3F74D6, 0x27458C),
        Class::Dagger => (0x3E9A62, 0x1F4A3A),
        Class::Hammer => (0xC24A3A, 0x7A2A2A),
        Class::Spear => (0xD0A040, 0x86602A),
        Class::Bow => (0x7A8A3E, 0x4A5428),
        Class::Staff => (0x8A54D0, 0x4E2E84),
        Class::Pick => (0x3E8A9A, 0x24505E),
        Class::Flail => (0x8A8F9C, 0x4A4E5A),
        Class::Mason => (0xD6CCB4, 0x86745C),
    }
}

pub fn player(c: Class) -> Vec<Pic> {
    LEGS.iter()
        .map(|legs| {
            let rows: Vec<&str> = HEADS[c as usize].iter().chain(&TORSO).chain(legs).copied().collect();
            pic(&rows, cloth(c))
        })
        .collect()
}

/// Weapons point up; the grip is the middle of the bottom row.
pub fn weapon(c: Class) -> Pic {
    let rows: &[&str] = match c {
        Class::Sword => &[
            "..w..", ".whH.", ".whH.", ".whH.", ".whH.", ".whH.", ".whH.", ".whH.", ".whH.", ".whH.", ".whH.", ".whH.", "yyyyy", "..b..", "..b..", "..y..",
        ],
        Class::Dagger => &[".w.", "whH", "whH", "whH", "whH", "whH", "yyy", ".b.", ".b."],
        Class::Hammer => &[
            ".hhhhhhhhh.", "hhhhhhhhhhH", "hHhhhhhhhHH", "hHhhhhhhhHH", "hhhhhhhhhhH", ".HHHHHHHHH.", "....yyy....", ".....m.....", ".....m.....",
            ".....m.....", ".....m.....", ".....M.....", ".....m.....", ".....m.....", ".....M.....", ".....y.....",
        ],
        Class::Spear => &[
            "..w..", "..w..", ".whH.", ".whH.", "wwhHH", ".whH.", "..y..", ".rrr.", "..m..", "..m..", "..M..", "..m..", "..m..", "..m..", "..M..", "..m..", "..m..",
            "..m..", "..M..", "..m..", "..m..", "..m..", "..M..", "..m..",
        ],
        // The limbs, seen from behind the string; the string is drawn apart.
        Class::Bow => &["......mmm......", "...mmmMMMmmm...", ".mmM..yyy..Mmm.", "mM.....b.....Mm"],
        Class::Staff => &[
            "..y..", ".y.y.", "y...y", "y...y", ".y.y.", "..m..", "..m..", "..M..", "..m..", "..m..", "..M..", "..m..", "..m..", "..M..", "..m..", "..m..", "..M..",
        ],
        Class::Pick => &[
            "...hhhhh...", ".hhhhhhhhh.", "hhHHyyyHHhh", "hH..ymy..Hh", "H....m....H", ".....m.....", ".....M.....", ".....m.....", ".....m.....", ".....M.....",
            ".....m.....", ".....m.....", ".....b.....",
        ],
        // A handle; the chain and the ball are drawn apart. And a trowel.
        Class::Flail => &[".h.", "hhh", ".m.", ".m.", ".M.", ".m.", ".m.", ".M.", ".m.", ".y."],
        Class::Mason => &["...w...", "..whH..", "..whH..", ".wwhHH.", ".wwhHH.", "wwwhHHH", "wwwhHHH", ".hhhHH.", "...y...", "...h...", "...m...", "...m...", "...M...", "...m..."],
    };
    pic(rows, (0, 0))
}

pub fn foe(f: Foe) -> Vec<Pic> {
    let none = (0, 0);
    match f {
        Foe::Slime => vec![
            pic(&["............", "...llgg.....", "..lggggggg..", ".lggkggkggg.", ".gggkggkgggG", "ggggggggggGG", "gggGGGGGgGGG", ".GGGGGGGGGG."], none),
            pic(&["....llg.....", "...lgggg....", "..lggggggg..", "..ggkggkgg..", "..ggkggkggG.", "..gggggggGG.", "...gggGGGG..", "....GGGGG..."], none),
        ],
        Foe::Bat => vec![
            pic(&["pp........pp", "ppp.P..P.ppp", "Pppppppppppp", ".PppkpkppPP.", "..PppppppP..", "....pnpn....", "............"], none),
            pic(&["............", "....P..P....", "....pppp....", "..pppkpkpp..", ".ppppppppppp", "ppP.pnpn.Ppp", "pP........Pp"], none),
        ],
        Foe::Imp => vec![
            pic(
                &[
                    ".y.......y..", ".yr.....ry..", "..rrrrrrr...", "..rrykryk...", "..rrrrrrr...", "...rwkwkr...", "..rrrrrr....", ".rRrrrrRr...", ".r.rrrr.r.R.",
                    ".R.rrrr.R..R", "...rR.rR..R.", "...R...R.R..", "..RR..RR....",
                ],
                none,
            ),
            pic(
                &[
                    ".y.......y..", ".yr.....ry..", "..rrrrrrr...", "..rrykryk...", "..rrrrrrr...", "...rkkkkr...", "..rrrrrr.ry.", ".rRrrrrRr.y.", ".r.rrrr..R..",
                    ".R.rrrr..R..", "...rR.rR.R..", "..rR...R....", ".RR....RR...",
                ],
                none,
            ),
        ],
        Foe::Brute => {
            let c = (0x6E7A5A, 0x434C3A);
            let top = [
                "......cccc........", ".....cccccc.......", ".....cckccky......", ".....cccccc.......", "...HHcccwcwHH.....", "..HHHHHHHHHHHH....", ".HhhHccccccHhhH...",
                ".HhHccccccccHhH...", ".ccccccccccccccc..", ".cccdccccccdcccc..", ".ccddccccccddcc...", ".cc.dyyyyyyd.cc...", ".cc.dddddddd.cc...", ".ss.dddddddd.ss...",
            ];
            let legs = [
                ["....dddddddd......", "....ddd..ddd......", "....ccc..ccc......", "....HHH..HHH......", "....HHHH.HHHH....."],
                ["....dddddddd......", "...dddd..dddd.....", "...ccc....ccc.....", "..HHH......HHH....", "..HHHH.....HHHH..."],
            ];
            legs.iter().map(|l| pic(&top.iter().chain(l).copied().collect::<Vec<_>>(), c)).collect()
        }
        Foe::Skeleton => {
            let top = [
                "....nnnn....", "...nnnnnn...", "...nnkkrk...", "...nnnnnn...", "....nkNk....", "......N.....", "...nnnnnn...", "..n.NnNnN.n.", "..n.nnnnn.n.",
                "..N..NnN..N.",
            ];
            let legs = [
                ["....nnnn....", "....n..n....", "....N..N....", "....nn.nn..."],
                ["....nnnn....", "...nn..nn...", "...N....N...", "..nn....nn.."],
                ["....nnnn....", ".....nn.....", "....NNN.....", "....nn.nn..."],
            ];
            legs.iter().map(|l| pic(&top.iter().chain(l).copied().collect::<Vec<_>>(), none)).collect()
        }
        _ => crate::art_foes::foe(f),
    }
}

/// The pictures of a foe, or of the great one of its kind.
pub fn mob(f: Foe, great: bool) -> Vec<Pic> {
    if great { crate::art_great::foe(f) } else { foe(f) }
}

/// What a foe is made of, for when it falls apart.
pub fn stuff(f: Foe) -> Mat {
    match f {
        Foe::Slime => SLIME,
        Foe::Glutton => SLIME,
        Foe::Sentry | Foe::Hound | Foe::Coil | Foe::Engine => BRASS,
        Foe::Dervish => SANDSTONE,
        Foe::Husk => LINEN,
        Foe::Skeleton | Foe::Archer | Foe::Guard | Foe::King => BONE,
        Foe::Golem => STONE,
        Foe::Smelter => IRON,
        Foe::Mimic => WOOD,
        Foe::Frost => ICE,
        Foe::Sporeling => FUNGUS,
        Foe::Wraith => WEB,
        Foe::Wisp => ASH,
        Foe::Wight | Foe::Gravecaller => BONE,
        _ => FLESH,
    }
}

pub const POTION: [&str; 8] = ["..mm..", "..NN..", "..ww..", ".wrrw.", "wrrrrw", "wrwrrw", "wrrrrw", ".wwww."];
pub const TORCH: [&str; 8] = ["....", "....", ".oo.", "mMMm", ".mM.", ".mM.", ".mM.", "..M."];
