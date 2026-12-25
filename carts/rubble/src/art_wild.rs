//! Pictures of who lives in the open country, on foot, in the ground and in
//! the air. They all face right.

use crate::art::Pic;
use crate::art_foes::{draw, paint};
use crate::gen::{hash, Foe};
use std::f32::consts::TAU;

/// Standing, two strides, crouched, and in mid leap.
const WOLF: [&[&str]; 5] = [
    &[
        "................q.q.", "...............dqdq.", "...............cccd.", "..............cccykc", "q.........ddccccccck",
        "cq..dddddddcccccnnn.", "dcqdcccccccccccnn...", ".ddccccccccccccn....", "...cccccccccccn.....", "...ccdcnnnncccd.....",
        "...cd.d....cd.d.....", "...dd.dd...dd.dd....",
    ],
    &[
        "................q.q.", "...............dqdq.", "...............cccd.", "qq............cccykc", "ccqq......ddccccccck",
        ".dccdddddddccccccnnn", "...dcccccccccccnn...", "...cccccccccccccn...", "..ccccccccccccccdd..", ".ccd..nnnnn...cc.dd.",
        "cd...d.........ccdd.", "dd................d.",
    ],
    &[
        "................q.q.", "...............dqdq.", "...............cccd.", "..............cccykc", "qqq.......ddccccccck",
        "cccqddddddcccccccnnn", ".dddcccccccccccnn...", "....ccccccccccccn...", "....dcccccccccccd...", ".....ccdnnnncccd....",
        "......dcdd.ddcd.....", ".......ddd..ddd.....",
    ],
    &[
        "....................", "....................", "................q.q.", "...............dqdq.", "...............cccd.",
        "q.......dd....cccykc", "cq...dddccdddccccccc", "dccddcccccccccccnnn.", ".ddcccccccccccccwkw.", "..ccccccccccccnn....",
        ".ccd.ddnnnncccdd....", ".ddd.dd....ddd.ddd..",
    ],
    &[
        "...............q.q..", "..............dqdq..", "..............ccccd.", "q............cccykcc", "cqq......ddcccccccck",
        ".cccdddddccccccckww.", "...dcccccccccccrk...", "...cccccccccccccnnw.", "..cccccccccccccnn...", ".ccd..nnnnn..ccdcc..",
        "cd..............dccd", "d................d.d",
    ],
];

/// Standing, two strides, and with its head down.
const BOAR: [&[&str]; 4] = [
    &[
        "......QdQdQ...........", "....QdQdddQdQ.........", "...dddcccdddddQ.d.....", "..dcccccccccdddddd....", "d.cccccccccccccdkdd...",
        "dccccccccccccccccccS..", "dcccccccccccccccwccSk.", ".ccccccccccccccdwwcSS.", ".cccccccccccccdd.w....", ".dcccccccccccdd.......",
        "..dcd.ddddd.dcd.......", "..dcd.......dcd.......", "..kkk.......kkk.......",
    ],
    &[
        "......QdQdQ...........", "....QdQdddQdQ.........", "...dddcccdddddQ.d.....", "..dcccccccccdddddd....", "d.cccccccccccccdkdd...",
        "dccccccccccccccccccS..", "dcccccccccccccccwccSk.", ".ccccccccccccccdwwcSS.", ".cccccccccccccdd.w....", ".dcccccccccccccd......",
        ".dcd..ddddd...dcd.....", "dcd............dcd....", "kk..............kkk...",
    ],
    &[
        "......QdQdQ...........", "....QdQdddQdQ.........", "...dddcccdddddQ.d.....", "..dcccccccccdddddd....", "d.cccccccccccccdkdd...",
        "dccccccccccccccccccS..", "dcccccccccccccccwccSk.", ".ccccccccccccccdwwcSS.", ".cccccccccccccdd.w....", "..ccccccccccccd.......",
        "...ddcddddddcd........", "....ddcd..dcd.........", ".....kkk.kkk..........",
    ],
    &[
        "......QdQdQ...........", "....QdQdddQdQ.........", "...dddcccdddddd.......", "..dcccccccccdddddd....", ".dccccccccccccccddd...",
        ".cccccccccccccccckdd..", "dccccccccccccccccccc..", "dcccccccccccccccccwcS.", ".cccccccccccccdcccwwSk", ".dcccccccccccdd.dccwSS",
        "..dcd.ddddd.dcd...w...", "..dcd.......dcd.......", "..kkk.......kkk.......",
    ],
];

/// Wings up, wings down, sitting, and pecking.
const CROW: [&[&str]; 4] = [
    &[
        "..............", "....d.........", "...dcd........", "...ccdd...dd..", "....ccdd.dkcd.", "dd..dcccccccoo", ".ddcccccccd...",
        "...ddddddd....", "..............",
    ],
    &[
        "..............", "..............", "..........dd..", "dd..dddddcwcd.", "dddccccccccdoo", "...ddcccccd...", "....ccccd.....",
        "...dccd.......", "...dd.........",
    ],
    &[
        "...........dd.", "..........dcwd", "..........ccco", ".........dccd.", "..ddddddcccc..", "dddcccccccd...", "...dddccdd....",
        "......o.o.....", "......oo.oo...",
    ],
    &[
        "..............", "..............", "..............", "..ddddddddd...", "dddccccccccd..", "...ddcccccwcd.", "......o.odcccd",
        "......oo.oo.oo", "..............",
    ],
];

/// With its mouth shut, and open.
const LURKER: [&[&str]; 2] = [
    &[
        "............ll........", "...........lyyl.ll....", "...........cykcyyl....", "....dd...ccccccykcc...", "..dcccccccccccccccc...",
        ".dcclccccccccccccccc..", ".dcccccclccccccckkkkk.", "dccccccccccccckkddddd.", "dcclcccccnnnnnnnnnnd..", ".dcccccnnnnnnnnnnnd...",
        ".ccd.dnnnnnnnndcc.....", "cccd..........dccc....",
    ],
    &[
        "...........ll.........", "..........lyyl.ll.....", "..........cykcyylc....", "....dd...ccccccykccc..", "..dccccccccccccccccc..",
        ".dcclcccccccccccckkkk.", ".dcccccclccccckkkRRRR.", "dcccccccccccckRRRRrR..", "dcclccccccccckRrRRR...", ".dccccccnnnnnnkkkkk...",
        ".ccd.dnnnnnnnnnnnnd...", "cccd..........dccc....",
    ],
];

/// Its wings level, up and down.
const SKATE: [&[&str]; 3] = [
    &[
        "..........................", ".........ddddddd..........", "......ddcccccccccdd.......", "qd...dccnccncccccnccdd....",
        "..dddccccccccncccccccyd...", ".....dcccnccccccccccnk....", "....dcccccccccccnnnnn.....", "...dcccccnnnnnn...........",
        "..dnnnnn..................",
    ],
    &[
        ".....dd...................", "....dcccdd................", "....dccccccdd.............", "qd...dccncccccdddd........",
        "..ddddcccccncccccccdd.....", ".....dccncccccccncccyd....", "......dnccccccccccccnk....", "........dnnnnnnnnnnn......",
        "..........................",
    ],
    &[
        "..........................", "..........................", "qd...ddddddddddddd........", "..dddccnccncccccccccd.....",
        "....dcccccccccncccccyd....", "....dccncccccccccccnnk....", ".....dcccccccccnnnn.......", ".....dcccccnnnn...........",
        "......dnnnn...............",
    ],
];

/// Standing, two strides, and with its arms up.
const TROLL: [&[&str]; 4] = [
    &[
        "............................", "..........wccccw............", ".........wcccccccw..........", "........cccccdddcc..........",
        "........cccdkyddkyd.........", "........wcccddjjjj..........", ".........cccccdjjjj.........", "......wwcccccckkkk..........",
        "....wwcccccccckwkwk.........", "...wcccccccccccckkc.........", "..wcccccccccccccccccw.......", "..cccccccccccccccccccc......",
        ".wccdcccccccccccccdcccw.....", ".cccdccccccccccccddcccc.....", ".cccddcccccccccccdddccc.....", ".cccd.ccccnnnncccd.dccc.....",
        ".cccd.dcccnnnnnccd.dccc.....", ".dccd.dcccnnnnnccd.dccc.....", "..cccd.dcccnnncccd..ccc.....", "..cccd.ddccccccddd..ccc.....",
        "..djjd.ddddddddddd..djj.....", "..jjjj.dcccddccccd..jjjj....", "..j.jj.dcccd.dcccd..jj.j....", ".......wccd...dccw..........",
        "......wcccd...dcccw.........", "......djjjj...djjjj.........",
    ],
    &[
        "............................", "..........wccccw............", ".........wcccccccw..........", "........cccccdddcc..........",
        "........cccdkyddkyd.........", "........wcccddjjjj..........", ".........cccccdjjjj.........", "......wwcccccckkkk..........",
        "....wwcccccccckwkwk.........", "...wcccccccccccckkc.........", "..wcccccccccccccccccw.......", "..cccccccccccccccccccc......",
        ".wccdcccccccccccccdcccw.....", ".cccdccccccccccccd.dccc.....", "cccd.dcccccccccccd..dccc....", "cccd.dccccnnnncccd..dccc....",
        "cccd.dcccnnnnnnccd...ccc....", "dccd.dcccnnnnnnccd...dcc....", ".cccd.dcccnnnncccd...ccc....", ".djjd.ddccccccdddd...djj....",
        ".jjjj.dddddddddddd..jjjj....", ".j.jj..dccccddcccccd........", ".......dcccd...dcccd........", "......wcccd.....dccw........",
        ".....wcccd.......dccw.......", ".....djjjj.......djjjj......",
    ],
    &[
        "............................", "..........wccccw............", ".........wcccccccw..........", "........cccccdddcc..........",
        "........cccdkyddkyd.........", "........wcccddjjjj..........", ".........cccccdjjjj.........", "......wwcccccckkkk..........",
        "....wwcccccccckwkwk.........", "...wcccccccccccckkc.........", "..wcccccccccccccccccw.......", "..cccccccccccccccccccc......",
        ".wccdcccccccccccccdcccw.....", "..cccdcccccccccccdcccc......", "..dcccdccccccccccdccc.......", "...cccdcccnnnncccdccc.......",
        "...dccdcccnnnnnccdccc.......", "...cccdcccnnnnnccdccd.......", "....ccddcccnnncccdcc........", "...djjd.dcccccccddjj........",
        "...jjjj.ddddddddd.jjj.......", "...j.jj..dcccccd..j.j.......", "..........dcccd.............", ".........wcccccd............",
        ".........wccdccd............", ".........djjjjjj............",
    ],
    &[
        "...jjj..............jjj.....", "..jjjjj...wccccw...jjjjj....", "..jccjj..wcccccccw..jccj....", "..wccc..cccccdddcc..cccw....",
        "..cccc..cccdkyddkyd.cccc....", "..dcccw.wcccddjjjj.wcccd....", "...cccc..cccccdjjjjcccc.....", "...dccccccccccRkRkwccc......",
        "....dcccccccccRRRRkccd......", ".....dcccccccckwkwccd.......", "......dccccccccccccd........", "......cccccccccccccc........",
        "......cccccccccccccc........", "......cccccccccccccc........", "......cccccccccccccd........", "......cccnnnnncccccd........",
        "......dccnnnnnnccccd........", "......dcccnnnnnccccd........", "......dcccnnnncccdd.........", "......ddccccccccddd.........",
        "......dddddddddddd..........", ".......dcccddccccd..........", ".......dcccd.dcccd..........", ".......wccd...dccw..........",
        "......wcccd...dcccw.........", "......djjjj...djjjj.........",
    ],
];

/// Standing, and two strides.
const WIGHT: [&[&str]; 3] = [
    &[
        "..n.........n...", "..Nn.......nN...", "...N.QqAAq.N....", "...qqqAAAAqq....", "....qAAAAAAq....", "....qkvtkkvt....", "....dNkknkkN....",
        "....ddNnNnN.....", "...ddddNNN......", "..qAqdddddqAq...", "..AAqcccccqAA...", ".dqqdqAqAqdqq...", ".ddcdAqAqAdcn...", ".dc.dqAqAqd.n...",
        ".dd.mmmymmm.....", ".d..cdcccdc.....", "....cd.d.dc.....", "....dc...cd.....", "....qA...qA.....", "....qqq..qqq....",
    ],
    &[
        "..n.........n...", "..Nn.......nN...", "...N.QqAAq.N....", "...qqqAAAAqq....", "....qAAAAAAq....", "....qkvtkkvt....", "....dNkknkkN....",
        "....ddNnNnN.....", "...ddddNNN......", "..qAqdddddqAq...", "..AAqcccccqAA...", ".dqqdqAqAqdqq...", "dddcdAqAqAdcn...", "ddc.dqAqAqd.n...",
        "dd..mmmymmm.....", "d...dcccdcc.....", "...dcd...dcd....", "..qAd.....dc....", ".qAA.......qA...", ".qqq.......qqq..",
    ],
    &[
        "..n.........n...", "..Nn.......nN...", "...N.QqAAq.N....", "...qqqAAAAqq....", "....qAAAAAAq....", "....qkvtkkvt....", "....dNkknkkN....",
        "....ddNnNnN.....", "...ddddNNN......", "..qAqdddddqAq...", "..AAqcccccqAA...", ".dqqdqAqAqdqq...", ".ddcdAqAqAdcn...", ".ddddqAqAqd.n...",
        "..ddmmmymmm.....", "..d.dcdccdc.....", ".....dcdcd......", "......dcqA......", "......qAqqq.....", "......qqq.......",
    ],
];

/// Standing, two strides, and grazing.
const DEER: [&[&str]; 4] = [
    &[
        "...........n..n..n....", "...........nn.n.nn....", "............nnnn......", ".............NN.......", "............dccc......",
        "............ccckc.....", ".............cccck....", "............cccc......", "...........cccn.......", "..dccccccccccn........",
        ".wcccnccncccc.........", ".wdccccccccccc........", "...cccccccccc.........", "...ccnnnnnccc.........", "...cd.....dcc.........",
        "...cd......cd.........", "...d.......d.d........", "...d.......d.d........", "...kk......kk.........",
    ],
    &[
        "...............n..n...", ".............n.nnnn...", "..............nnn.....", "...............dccc...", "..............cccckc..",
        "...............cccck..", "..w.........dcccc.....", ".wwcccccccccccccn.....", "..dcccnccncccccn......", "..ccccccccccccc.......",
        ".cccccccccccccc.......", ".cccnnnnnnnncccc......", "ccd..........dccc.....", "cd.............dcd....", "d................dd...",
        "d.................dk..", "k.....................",
    ],
    &[
        "..............n..n....", "............n.nnnn....", ".............nnn......", "..............dccc....", ".............cccckc...",
        "..............cccck...", ".ww.........dcccc.....", "..wcccccccccccccn.....", "...dccnccncccccn......", "...cccccccccccc.......",
        "...ccccccccccccc......", "...dccnnnnnnccccd.....", "....dccd...dccd.......", ".....ddcd.dcd.........", "......d.dd.d..........",
        ".......k..k...........", "......................",
    ],
    &[
        "......................", "......................", "......................", "......................", "......................",
        "......................", "......................", ".....................n", "..dccccccccccc....nnn.", ".wcccnccnccccccc...nnn",
        ".wdcccccccccccccc.Nn..", "...cccccccccccddccccn.", "...ccnnnnnccc...dcckc.", "...cd.....dcc....cccc.", "...cd......cd.....cck.",
        "...d.......d.d........", "...d.......d.d........", "...kk......kk.........",
    ],
];

/// Sitting up, and in mid hop.
const HARE: [&[&str]; 2] = [
    &[".......dd...", "......dcdd..", "......dcdc..", ".......ccc..", "......cckck.", ".dcccccccc..", "wccccccccn..", "wcccdccnn...", ".cccddcc.dd."],
    &["............", "............", "....ddddd...", "...ddcccccc.", ".dcccccccckk", "wcccccccccc.", ".ccccnnncc..", "dcd.....dcd.", "d.........dd"],
];

/// Sitting, wings up, and wings down.
const BIRD: [&[&str]; 3] = [
    &["........", ".....dd.", "....ddkd", "dddddddy", ".ddddcc.", "...ccc..", "....kk.."],
    &["..dd....", "..ddd...", "...ddd..", ".dddddkd", "dddddccy", "....cc..", "........"],
    &["........", "......d.", ".ddddkd.", "dddddccy", "..dddc..", "..ddd...", "..dd...."],
];

fn cut(frames: &[&[&str]], hide: (u32, u32)) -> Vec<Pic> {
    frames.iter().map(|f| draw(f, hide)).collect()
}

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    match f {
        Foe::Wolf => cut(&WOLF, (0x9AA0AC, 0x646A78)),
        Foe::Boar => cut(&BOAR, (0x7A5640, 0x4A3228)),
        Foe::Crow => cut(&CROW, (0x33304A, 0x1E1C2C)),
        Foe::Lurker => cut(&LURKER, (0x6E7A3E, 0x3E4A2A)),
        Foe::Skate => cut(&SKATE, (0xD9A95E, 0x8E6432)),
        Foe::Troll => cut(&TROLL, (0xA9BFD0, 0x64809A)),
        Foe::Wight => cut(&WIGHT, (0x3E4A5E, 0x222A3A)),
        Foe::Deer => cut(&DEER, (0xB9814E, 0x7E5232)),
        Foe::Hare => cut(&HARE, (0xB79A78, 0x7D6448)),
        Foe::Bird => cut(&BIRD, (0xC8663A, 0x6E5A4A)),
        _ => (0..FLICKERS).map(flame).collect(),
    }
}

/// Pictures of a wisp, one after the other.
pub(crate) const FLICKERS: i32 = 4;

/// A flame with a face burnt into it.
fn flame(n: i32) -> Pic {
    let (w, h) = (13, 17);
    let turn = n as f32 / FLICKERS as f32 * TAU;
    paint(w, h, |x, y| {
        let up = (h - 1 - y) as f32 / h as f32;
        // It leans one way and then the other, the more the higher up.
        let mid = w as f32 / 2.0 + (turn + up * 4.0).sin() * 2.4 * up;
        let dx = (x as f32 + 0.5 - mid).abs();
        let half = if up < 0.3 { 3.0 + up * 8.0 } else { 5.4 * (1.0 - (up - 0.3) / 0.7).powf(0.8) };
        let torn = up > 0.55 && hash(x, y + n * 5, 5).is_multiple_of(5);
        if dx > half || torn {
            return None;
        }
        let face = (y == 10 || y == 11) && (x == 5 || x == 8) || y == 13 && (5..9).contains(&x);
        let hot = 1.0 - dx / half - up * 0.5;
        Some(if face { 0x3A1420 } else if hot > 0.55 { 0xFFF0B0 } else if hot > 0.25 { 0xFFC04A } else if hot > 0.0 { 0xFF7A1E } else { 0xC83A1E })
    })
}
