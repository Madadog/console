//! Pictures of the great ones: the larger kin of the foes in `foes.rs`. They
//! all face right, and have as many pictures as their lesser kin, in the same
//! order. Rows may stop short: whatever is missing on the right is empty.

use crate::art::{ink, Pic};
use crate::art_buried::TURNS;
use crate::art_clock::metal;
use crate::art_foes::{hue, paint};
use crate::art_wild::FLICKERS;
use crate::gen::{hash, Foe};
use std::f32::consts::TAU;

/// A skull and some bones went down whole.
const SLIME: [&str; 2] = [
    "
.......lllllgggg
.....llwwggggggggg
....lwwggggggggggggg
...lwggggggggggggggggg
..lggggggkkkgggkkkggggg
..lgggggkyykgggkyykgggG
.lggggggkykkgggkykkggggG
.ggggggggkkkgggkkkgggggG
.glggnnnngggggggggggggGG
.gggnnnnnngggkkkkgggggGGG
gglgnkknkngggggggggNNgGGG
ggggnnnnnnggggggggNnnNGGGG
gggggnNnNgggNnnNggggggGGGG
gGgggggggggggggggggGGGGGGG
GGGgggggggggggggGGGGGGGGGG
.GGGGGGGGGGGGGGGGGGGGGGGG",
    "
.........llgggg
.......llwwgggggg
......lwwggggggggg
.....lwggggggggggggg
.....lgggggkkkggkkkg
....lgggggkyykgkyykgg
....lgggggkykkgkykkgG
....ggggggggggggggggG
....gnnnnggggkkkggggG
....nnnnnnggkkkkkggGG
....nkknknggggggggGGG
....nnnnnnggggNnnNGGG
.....nNnNgggggggggGG
.....gggggggggggGGGG
......GGggggggGGGGG
........GGGGGGGGG",
];

/// In a horned helmet and somebody's armour.
const SKELETON: [&str; 4] = [
    "
..n............n
..Nn..hhhhhh..nN
...NnhhhhhhhhnN
....hhhHHHHHhh
....hHHHHHHHHH
....nnkkknkkkn
....nnkrknkrkn
....Nnnnnknnnn
.....nkNkNkNk
..hhh..NNNN.hhh
.hhhhHnnnnnHhhhh
.hhhHNnkNknNHhhH
.HHH.nnNnNnn.HHH
..nn.NnkNknN..nn
..n...nNnNn...n
..NN.HHyyyHH..NN
..nn.HHhHhHH..nn",
    "
.....HH.HH.HH
.....nn...nn
.....nN...nN
.....hH...hH
.....hhh..hhh",
    "
.....HH.HH.HH
....nnn...nnn
...nnN.....nN
..hhH......hHH
..hhh.......hhh",
    "
.....HH.HH.HH
......nnnn
......nNnN
......hHHH
......hhhhh",
];

/// Red under the wings, and a mouth full of teeth.
const BAT: [&str; 2] = [
    "
pp....................pp
ppp..................ppp
pPpp.....p....p.....ppPp
pPRPp....pp..pp....pPRPp
pPRRPp..pppppppp..pPRRPp
.pPRRPpppprpprpppppPRRPp
.pPPRRPppprrprrpppPRRPPp
..pPPPPppPppppPpppPPPPp
..p..pPPpwkkkkwppPPp..p
......pPPwkRRkwpPPp
.........PpwwpP
..........PppP
...........PP",
    "

.........p....p
.........pp..pp
........pppppppp
.....ppppprpprpppppp
...ppPPppprrprrpppPPpp
..pPPRRPppPppppPpPRRPPp
.pPRRRRRPpwkkkkwpPRRRRPp
pPRRPPPp.PwkRRkwP.pPPRRPp
pPPp..pp..PpwwpP..pp..pPp
pp.........PppP........pp
p...........PP..........p",
];

/// Winged, with horns that turn up. Fire in its hand when it winds up.
const IMP: [&str; 2] = [
    "
..y............y
..yy..........yy
..oyr........ryo
...orrrrrrrrrro
....rrrrrrrrrr
R...rrryyrryyr...R
RR..rrrkyrrkyr..RR
RRR.rrrrrrrrrr.RRR
RrRRrrkwkwkwkrRRrR
RrrRRrrwkwkwrRRrrR
RrRrRrrrrrrrrrRrRR
.RrRrrRrrrrRrrRrR
..RrrRrroorrRrrR
...rr.rroorr.rr
...rR.rrrrrr.Rr
...rR.RrrrrR.Rr
...yy.RrrrrR.yy..R
......rrRRrr....RR
.....rrR..rrR....R
.....rR....rR...R
.....RR....RR.RR
....kkk....kkk",
    "
..y............y
..yy..........yy
..oyr........ryo..O
R..orrrrrrrrrro..OYO
RR..rrrrrrrrrr..OYYO
RrR.rrryyrryyr..OYwYO
RrRRrrrkyrrkyr..OYYYO
RrrRrrrrrrrrrr...rrr
RrRrrrkkkkkkkrR..rR
.RrRRrwkwkwkwrRR.rR
..RrRrkkkkkkkrRrrrR
...RrrRrrrrRrrRrrR
....rrRrroorrRRR
...rr.rroorr
...rR.rrrrrr
...rR.RrrrrR
...yy.RrrrrR.....R
......rrRRrr....RR
.....rrR..rrR....R
.....rR....rR...R
.....RR....RR.RR
....kkk....kkk",
];

/// Two heads, neither of them bright, and plates over a fat belly.
const BRUTE: [&str; 3] = [
    "
.......ccc.....cccc
......ccccc...cccccc
......ckcky..cckcckc
......ccccc..cccccccc
......cwcwc..cckkkkcc
.....HHcccHH.ccwckwcc
...HHHHHHHHHHHcccccHHH
..HhhHHHHHHHHHHHHHHHHhH
.HhhhHccHHHHHHHHHHccHhhH
.HhhHccccccccccccccccHhH
.HHHccccccccccccccccccHH
.ccccddccccccccccccddccc
.cccdHcccccccccccccccdcc
.ccc.dccccckcccccccccccc
.cccd.dccccccccccccc.ccc
.cccd.ddccccccccccdd.ccc
.dccd.bdddddddddddbb.dcc
.dccc.bbbbbyyybbbbbb.ccc
..ccc.mmmmmynymmmmmm.ccc
..sss.dmmddyyyddmmdd.sss
..sss..dddddddddddd..sss",
    "
.......dddddddddddd
.......dddd....dddd
.......cccc....cccc
.......ccdd....ccdd
.......HHHH....HHHH
......HHHHH....HHHHH",
    "
.......dddddddddddd
......ddddd...ddddd
.....cccc.......cccc
....cccd........cccd
....HHHH........HHHH
...HHHHH........HHHHH",
];

/// A long coat, a wide collar, and one eye that shines.
const ARCHER: [&str; 4] = [
    "
.......r
......rr
.....rdddddd
....rdcccccdd
...ddccccccccd
...dccdddddddd
...dcdkkkkkkk
...dcdkkkkyyk
...dcdnnkknnn
...ddcdnnnkn
....ddcnkNkN
..bddccdddd
.bcccccccccc
.bcccdcccdccc
.bccddcycdccn
.bcn.dcccd.nn
.bnn.mmymm.n
.bN..cdddc.",
    "
....dccddcd
...ddcn.ncdd
...dd.N.N.dd
...d..n.n..d
......bb.bb",
    "
....dccddcdd
...ddcnn.nncd
..dd.nN...nN.d
..d.nn.....nn
...bb......bbb",
    "
....dccddcd
...dddcnnccd
...dd..Nn.dd
...d...nN
......bbbb",
];

/// Black as pitch, with an hourglass on its back.
const SPIDER: [&str; 3] = [
    "
......PP..........PP
.....PDDP........PDDP
....PD..PDDDDDDDP..PDP
...PD..PDPPPPPPPDP..PDP
..PD..PDPPrrrrrPPDP..PD
..PD.PDPPPPrrrPPPPDPPPPDP
.PD..PPPPPPPrPPPPPPDrPrDPD
.PDDDPPPPPPrrrPPPPPPPPPPPD
.PD..PDPPPrrrrrPPPPDrPrPDD
PD.DDDPDPPPPPPPPPDDPPPPPDD
PD.D..PDDPPPPPPDD.PDwPwD.D
P..D.PD..DDPPDD.PD.PwDwP.D
...D.PD.PD....PD.PD..PD.DD
..PD.PD.PD....PD.PD..PD..D
..P..P..P......P..P..P...P",
    "
.....PP............PP
....PDDP..........PDDP
....PD.PDDDDDDDDP..PDP
...PD..PDPPPPPPPDP..PD
...PD.PDPPrrrrrPPDP.PDP
..PD.PDPPPPrrrPPPPDPPPPDP
..PD.PPPPPPPrPPPPPPDrPrDPD
.PDDDPPPPPPrrrPPPPPPPPPPPD
.PD..PDPPPrrrrrPPPPDrPrPDD
.PD.DDPDPPPPPPPPPDDPPPPPDD
PD.D..PDDPPPPPPDD.PDwPwDD
PD.D.PD..DDPPDD.PD.PwDwPD
P.D..PD..PD...PD..PD..PD
..D.PD...PD...PD..PD...PD
.P..P....P.....P...P....P",
    "

....................PPP
....PPPP...........PDDDP
..PPDDDDPPDDDDDDPPPD..PD
.PD....PDPPPPPPPDPP...PD
.PD..PPDPPrrrrrPPDPP..PDP
PD..PDPPPPPrrrPPPPDPPPPDP
PD.PDPPPPPPPrPPPPPPDrPrDPD
PD.PDPPPPPPrrrPPPPPPPPPPPD
PD.PDPDPPPrrrrrPPPPDrPrPDD
.PDPD.PDPPPPPPPPPDDPPPPPDD
.PDPDPDPDDPPPPDDDPDPwPwDPD
..P.PDPD..DDDDPD.PDPw.wPD
....PDPD.....PD..PD..PD
....P.P......P...P...P",
];

/// Goggles, a leather apron, and as much powder as it can carry.
const BOMBER: [&str; 4] = [
    "
......bbbbbb
.....bbbbbbbbb
.g...yyybyyybb..g
.ggg.yhybyhyb.ggG
..GggyyyyyyyyggG
....ggggggggggg
rrr.gggggggGGggg
rRrrgggkkkkkkgg
yyyyGggwkwkwkg
rRrrrGggggggG
rRrrbbmbbbmbbbg
yyyybmmbbbmmbbgg
rRrrbmmmmmmmbGgg
rRrrbmmbmbmmb.gG
.RR.bmmbmbmmb.gg
....bbbyyybbb",
    "
....bmmmmmmmb
.....MMM.MMM
.....MM...MM
....bbb...bbb
....bbbb..bbbb",
    "
....bmmmmmmmb
....MMMM.MMMM
...MMM.....MM
..bbb......bbb
..bbbb.....bbbb",
    "
....bmmmmmmmb
......MMMMM
......MMMM
.....bbbbb
.....bbbbbb",
];

/// Crowned with antlers, and nothing below but rags.
const WRAITH: [&str; 3] = [
    "
..I..I........I..I
..II.II......II.II
...IIIv......vIII
....IIvvvvvvvvII
.....ttttttttttt
....ttTTTTTTTTTt
...ttTTTTTTTTTTt
...ttTiiTTTTiiTt
...ttTTiiTTiiTTt
...ttTTTTTTTTTTt
...tttTTTkkTTTt
....tttTTkkTTtt
..tttttttttttttt
.tttItttttttttItt
.ttIIttItttItttItt
tttI.tIttttItt.Ittt
ttI..tIttItIttt.Itv
tt..ttIttItItt...vvv
vv..tIttttItItt..v.v
v.v.tI.ttIt.Itt
....t..tI.t..It
...tt..t..tt..t
...t...I...t..I
.......I...I",
    "
..I..I........I..I
..II.II......II.II
...IIIv......vIII
....IIvvvvvvvvII
.....ttttttttttt
....ttTTTTTTTTTt
...ttTTTTTTTTTTt
...ttTiiTTTTiiTt
...ttTTiiTTiiTTt
...ttTTTTTTTTTTt
...tttTTTkkTTTt
....tttTTkkTTtt
..tttttttttttttt
.tttItttttttttItt
.ttIIttItttItttItt
tttI.tIttttItt.Ittt
ttI..tIttItIttt.Itv
tt..ttIttItItt...vvv
vv..tIttttItItt..v.v
v.v..tItttItIt
.....tI.tt.Itt
......t.It..tt
......I..t...t
.........I...I",
    "
..I..I........I..I
..II.II......II.II
...IIIv......vIII
....IIvvvvvvvvII
.....ttttttttttt
....ttTTTTTTTTTt
...ttTiTTTTTTiTt
...ttTiiiTTiiiTt
...ttTTiiTTiiTTt
...ttTTTkkkkTTTt
...tttTkkkkkkTt...v.v
....ttTkkkkkkTt..vvvv
..ttttTTkkkkTtttttvvv
.tttItttTkkTtttttItv
.ttIIttIttttttttIv.v
tttI.tIttttIttII
ttI..tIttItIttt.tt.v.v
tt..ttIttItIttttttvvv
vv..tIttttItIttIIIvvv
v.v.tI.ttIt.Itt..v..v
....t..tI.t..It
...tt..t..tt..t
...t...I...t..I
.......I...I",
];

/// Moss on its shoulders, and a furnace of crystal where a heart would be.
const GOLEM: [&str; 3] = [
    "
.........aaaaaa
........aaaaaAAA
........aAAAAAAAq
........aAiiAiiAq
........aAjIAjIAq
...GgG..aAAAAAAAq.GgG
..GgggGaaqqqqqqqaaggGG
.aaGgaaaaaaaaaaaaaaGaAAA
.aaaaaaaaAAAAAAaaaaaAAAAq
aaaAAaaaAAjjjjAAaaAAaaAAq
aaAAqaaAAjiiiijAAaAqqaAAq
aaAqqaaAjiiwwiijAAAq.aAAq
aaAq.aaAjiwwwwijAAAq.aAAq
aaAq.aAAjiiwwiijAAq..aAAq
aaAq.qAAAjiiiijAAAq..aAAq
aaAAq.qAAAjjjjAAAq..aaAAq
aaaAq.qqAAAAAAAAqq..aaAAq
aaaAAq.qqqqqqqqqq..aaaAAq
aAAAAq.aAAAAAAAAq..aAAAAq
.AAAq..aAAqqqqAAq...AAAq",
    "
.......aaAq..aaAq
.......aAAq..aAAq
.......aAqq..aAqq
.......aaAq..aaAq
......aaaAAq.aaaAAq
......AAAAAq.AAAAAq",
    "
......aaAq....aaAq
.....aaAAq....aAAAq
.....aAqq......aAqq
....aaAq.......aaAq
...aaaAAq......aaaAAq
...AAAAAq......AAAAAq",
];

/// Plates like slate, and jaws that go through granite.
const BURROWER: [&str; 2] = [
    "

..........XXXXX
......XXXXxeeexXXX
....XXxeeXxeeexXxeXX
...XxeeexXxeeexXxeeexX
..XxeeexXxxeeexXxeeekkX
.XxeeexXxxeeeexXxeeekykX.w
.XxeexXxxeeeexXxeeeexssxww
XxxeexXxeeeeexXxeeexXsswww
XxeeexXxeeeexXxeeeexXkkkw
XxeeexXxeeeexXxeeexXkkkkk
XxxeexXxxeeexXxxeexXkkkkw
.XxxexXXxxxxXXxxxxXXsswww
.XXXXXXXXXXXXXXXXXXXssxww
..ww..ww..ww..ww..ww.X..w
..w...w...w...w...w",
    "


.........XXXXXX
.....XXXXxeeeexXXX
...XXxeeXxeeeexXxeXX
..XxeeexXxeeeexXxeeexX
.XxeeexXxxeeexXxeeeekkX
.XxeexXxxeeeexXxeeeekykXww
XxxeexXxeeeeexXxeeexXsssww
XxeeexXxeeeexXxeeeexXssww
XxeeexXxeeeexXxeeexXXkkk
XxxeexXxxeeexXxxeexXXssww
.XxxexXXxxxxXXxxxxXXsssww
.XXXXXXXXXXXXXXXXXXX.XXXww
.ww..ww..ww..ww..ww
.w...w...w...w...w",
];

/// A strongbox bound in iron. Shut, open, and on the move.
const MIMIC: [&str; 3] = [
    "
...HHzzzzzHHzzzzzHH
..HHHzzzzzHHzzzzzHHHH
.HHHzzzzzzHHzzzzzzHHHH
.HhHzzzzzzHHzzzzzzHhHH
.HhHzzzzzzHHzzzzzzHhHH
.HhHZZZZZZHHZZZZZZHhHH
.HHHHHHHHyyyyHHHHHHHHH
.HHHhhhhhyYYyhhhhhhHHH
.HhHZZZZZykkyZZZZZHhHH
.HhHzzzzzyykyzzzzzHhHH
.HhHzzzzzyyyyzzzzzHhHH
.HhHzzzzzzHHzzzzzzHhHH
.HhHZZZZZZHHZZZZZZHhHH
.HhHzzzzzzHHzzzzzzHhHH
.HhHzzzzzzHHzzzzzzHhHH
.HhHzzzzzzHHzzzzzzHhHH
.HHHhhhhhhHHhhhhhhHHHH
.HHHHHHHHHHHHHHHHHHHHH",
    "
.....HHzzzzzzHHzzzzzHH
...HHHzzzzzzzHHzzzzzzHHH
..HHhzzzzzzzyyyyzzzzzhHHH
.HHhHzzzzzzzyYYyzzzzzzHhHH
.HhHZZZZZZZZykkyZZZZZZHhHH
.HhHHHHHHHHHHHHHHHHHHHHhHH
.HwwHwwHwwHwwHwwHwwHwwHwHH
..ww.ww.ww.ww.ww.ww.ww.w
..w.kw.kw.kwkkw.kwkkwkkw
..kkkkkkOOkkkkkkOOkkkkkk
..kkkkkOYYOkkkkOYYOkkkkk
..kkRRkkOOkkkkkkOOkkkkkk
..kRrrrRRkkkkkkkkkkkkkkk
..krrrrrrrRRkkkwkkkwkkwk
.HwkrrrrrrrrrRkwwkwwkwwkH
.HwwHwwrrrrrrrrRwHwwHwwHH
.HHHhhhhRrrrrrrrrhhhhHHHH
.HhHzzzzzHRrrrrrrrzzzHhHH
.HhHzzzzzHHHRrrrrrrzzHhHH
.HhHZZZZZZHHZRrrrrrrZHhHH
.HhHzzzzzzHHzzRrrrrrzHhHH
.HHHhhhhhhHHhhhRrrrRhHHHH
.HHHHHHHHHHHHHHHRrRHHHHHH
...ZZZZ..........ZZZZ",
    "




...HHzzzzzzzHHzzzzzzHH
..HHHzzzzzzzHHzzzzzzHHHH
.HHhzzzzzzzyyyyzzzzzzhHHH
.HhHZZZOYZZykkyZZZOYZHhHH
.HhHZZZYOZZyyyyZZZYOZHhHH
.HHHHHHHHHHHHHHHHHHHHHHHH
.HwwHwwHwwHwwHwwHwwHwwHwH
..ww.ww.ww.ww.ww.ww.ww.w
.wwkwwkwwkwwkwwkwwkwwkww
.HwHwwHwwHwwHwwHwwHwwHwHH
.HHHhhhhhhhhhhhhhhhhhHHHH
.HhHzzzzzzzHHzzzzzzzzHhHH
.HhHzzzzzzzHHzzzzzzzzHhHH
.HhHZZZZZZZHHZZZZZZZZHhHH
.HhHzzzzzzzHHzzzzzzzzHhHH
.HHHhhhhhhhHHhhhhhhhhHHHH
.HHHHHHHHHHHHHHHHHHHHHHHH
...ZZZZ...........ZZZZ",
];

/// Gilded, with a plume as long as its back.
const GUARD: [&str; 4] = [
    "
....rrrrr
..rrrrrrrrr
.rrrRhhhhhh
.rrRhhhhhhhh
rrR.hHHHHHHhh
rrR.hyyyyyyyy
rr..hHkkHkkHh
rR..hHkOHkOHh
r...hHHHhHHHh
....yHkHkHkHy
.....HHHHHHH
..hhhyyyyyyyhhh
.hhhhHhhhhhHhhhh
.hhhHHhhyhhHHhhH
.HHHhhhyyyhhhHHH
..HH.HhhyhhH.HH
..hh.HHhhhHH.hh
..HH.yyyyyyy.HH
..nn.HhHhHhH.nn",
    "
.....HhH.HhH
.....hhH.hhH
.....HHH.HHH
.....yyy.yyy
.....hhhhhhhh",
    "
....HhHH.HhHH
....hhH...hhH
...HHH.....HHH
...yyy.....yyy
...hhhh....hhhh",
    "
.....HhHHHhH
......hhhhH
......HHHHH
......yyyyy
......hhhhhh",
];

/// A horned skull for a mask, and more skulls on its belt.
const SHAMAN: [&str; 4] = [
    "
N..............N
Nn....g.r.y...nN
nNn..gGrGyG..nNn
.nNnnnnnnnnnnNn
...nnnnnnnnnnn
..nnnnnnnnnnnnn
..nnkkknnkkknnn
..nnkgknnkgknnN
..nnkkknnkkknnN
..NnnnnkknnnnNN
...NNnnnnnnnNN
....nkNkNkNkN
..rrpNkNkNkNprr
.pprrppNNNNpprrp
.pppprrrrrrrrppp
.spPpppppppppPps
.ss.Ppyynyynp.ss
....pnkkpnkkp
....pnnnpnnnp",
    "
...pppNpppNppp
...pPppPppPppP
...PP..PP.PPP
.....ss..ss",
    "
...pppNpppNpppp
..ppPppPppPppPP
..PP..PP..PP.P
...ss......ss",
    "
...pppNpppNpp
....pPppPppPP
....PP.PPPPP
......ssss",
];

/// Tall, veiled, with a crown of icicles.
const FROST: [&str; 4] = [
    "
.i....i....i
.i.i..i..i.i
.ijijiiijiji
..jiijijijij
..Ijjjjjjjjji
..jiiiiiiiiij
..iiIIIIIIIii
.jiiIwwIwwIij
.jiiIIwIIwIij
.jiiIIIIIIIi
.jjiiIIwIIii
.jjjiiIIIiij
jjjjjiiiiijjjj
jIIjjjjjjjjjIIj
jI.jjjiijjjj.Ij
ii.IjjjiijjI.ii
i..IjjiijjjI..i
...jIjjiijIj
...jjIjjjIjjj",
    "
..jjjIjjjIjjjj
..jIjjIjIjjIjj
.jjIjjIjIjjIjjj
.jI.jI.jI.jI.Ij
.I..j...I..j..I",
    "
..jjjIjjjIjjjj
.jjIjjIjIjjIjjj
.jIjjIjjIjjjIjj
jjI.jI..jI.jI.Ij
jI..j....I..j..I",
    "
..jjjIjjjIjjj
..jIjjIjIjjIj
...jIjIjIjIjj
...jI.jIjI.Ij
....j..I.j..I",
];

/// A cap as wide as a table, with little ones growing under it.
const SPORELING: [&str; 5] = [
    "
........fffffffff
.....fffffwwwffffff
...ffffffwwwwwffffffff
..ffwwffffwwwfffffwwfff
.ffwwwwfffffffffffwwwwff
.fffwwffffffwwfffffwwffF
fffffffffffwwwwffffffffFF
fffffwwfffffwwffffwwffFFF
FFffffffffffffffffffFFFFF
EFFFFFFFFFFFFFFFFFFFFFFFE
.EEEFFEEFFEEFFEEFFEEFFEE",
    "
...EEEEnnnnnnnnnnEEEE
......nnnnnnnnnnnn
......nnkkknnkkknn..ff
......nnkOknnkOknn.ffff
.ff...nnkkknnkkknn..NN
ffff..Nnnnnnnnnnnn..Nn
.NN.NNNnnnnRRnnnnnNNN
.nNNNNnnnnRRRRnnnnN
......NnnnnRRnnnnn
......NNnnnnnnnnnN
.......NNnnnnnnnN",
    "
.......NNN...NNN
......NNNN...NNNN",
    "
......NNN.....NNN
.....NNNN.....NNNN",
    "
.....fffffffffffff
...ffffwwwwwffffffff
..ffwwwwwwwwwwfffffwff
.ffwwwwwwwwwwffffwwwwff
.fwwwwffffffffffwwwwwwff
ffwwwffffwwwfffffwwwwfff
fffffffwwwwwwffffffffffFF
fwwffffwwwwwwffffwwwfffFF
fwwwffffwwwffffffwwwffFFF
FffffffffffffffffffffFFFF
EFFFFFFFFFFFFFFFFFFFFFFFE",
];

/// Twice the brass: hung from its claw, and on its legs.
const SENTRY: [&str; 2] = [
    "
.HhhhhhhhhhhhhH
HhHHhHHHHHhHHhHH
HH.H..HhhH..H.HH
......HhhH
...3322222233
..321111122223
.33111122222233
.32111222222223
.32112222222223
.33222222222333
..332222222333
...4333333334
.....444444",
    "
.....444444
...3322222233
..321111122223
.33111122222233
.32111222222223
.32112222222223
.33222222222333
H.332222222333.H
HHh4333333334hHH
.HhhH.4444.HhhH
.HH.HH....HH.HH
.H...H....H...H
HH...HH..HH...HH",
];

/// A lion's mane of blades, and a wheel in its flank as big as its head.
const HOUND: [&str; 4] = [
    "
...............h.h.h
33............hHhHhHh
.33.........hhH3333Hh3
..3.........hH322r22h3
.33........hhH3211rr22hh
.3.2222222222H321111222hh
..321111112222H322222HHw
..32111333311H3H33kwkwkw
..3211344443122HhH3kkkk
..32134hhhh43122Hh.3333
..32134hkkh4312222H
..32134hhhh43122223
...3213444431222233
....33233332223333",
    "
...333.4334..3333
...3H3.......3H3
....H.........H
....H.........H
...kkk.......kkk",
    "
..3333.4334...3333
.3HH...........HH33
HH...............HHH
H..................H
kk.................kkk",
    "
....33334334.3333
.....3HH3..HHH3
......HH...HH
.......H...H
......kkk.kkk",
];

/// Two balls, two stacks, and one boiler that has to carry it all.
const COIL: [&str; 4] = [
    "
......hhhh
.....hwwhhH
....hwwhhhHH
....hwhhhhHH
.....hhhHHH
......HHHH
.......66
...66..66..66
..5556666666677
..777777777777
...55566666677
...7777777777
..5556666666677
..777777777777
...55566666677
...7777777777
..hhHHHHHHHHHH
..321111222233
.32111222222233
.321krr22krr233
.322kkr22kkr233
.32222222222233
.HHhHHhHHhHHhHH
..333333333344
...4444444444",
    "
....33....33
....HH....HH
...HHHH..HHHH",
    "
...33......33
..HHH.......HH
.HHHH......HHHH",
    "
......3333
......HHHH
.....HHHHHH",
];

/// Gold on its shell and a horn it could tip a cart with.
const SCARAB: [&str; 3] = [
    "
..............oo
.....tttttt....oo
...ttvvtttItt..koo
..tvvtttttIItt.kko
.ttvtttttItyyIkkkkk
.tyyyttttIyyIIkkOkk
ttItyyyyyIttIITkkkk
tItttItttIttIIT.kk
TTTTTTTTTTTTTTTooo
.kk..kk...kk..k
.k....k....k...k",
    "
..............oo
.....tttttt....oo
...ttvvtttItt..koo
..tvvtttttIItt.kko
.ttvtttttItyyIkkkkk
.tyyyttttIyyIIkkOkk
ttItyyyyyIttIITkkkk
tItttItttIttIIT.kk
TTTTTTTTTTTTTTTooo
..kk..kk.kk..kk
.k.....k..k..k",
    "
vv..............ooo
.vvv...........koo
.vtvvv........kkkoo
..vtttvvtttt.kkkkk
...tvvtttyyItkkOkk
..ttvtttyyIIITkkkk
.tyyyttyItttIT.kk.k
ttItyyyyIttIIT.ooo
tItttItttIIITk..k
TTTTTTTTTTTTk..k
.kk..kk..k.k
.k....k",
];

/// Gold over the wrappings, and a striped hood.
const HUSK: [&str; 6] = [
    "
.....yyyyy
....yIyIyIyy
...yIyyyyyIyI
...yyccccccyI
..yIycdccccyI
..yIcckOckOcy
..yIccddcddcI
..yIdccckkcdI
..IyycddccdyI
...yyyccccyy
.yyyyIyIyIyyyy
.cccyIyIyIycccc
.ccdcyyyyyccdcc
.cd.cdccdcdc.cc
.cc.dcccdccc.dc
.dc.ccdccddc.cd
cc..yyyIyyyy..cc
.d..ccdIdccd.dcd",
    "
....ccc.ccc
....dcc.dcc
....ccd.ccd
....ccc.ccc
....cccc.cccc",
    "
...cccc.cccc
...dcc...dcc
..ccd.....ccd
..ccc.....ccc
..cccc....cccc",
    "
....cccccc
.....dccdc
.....ccccd
.....ccdcc
.....cccccc",
    "
........yyyyy
.......yIyIyIyy
......yIyyyyyIyI
......yyccccccyI
.....yIycdccccyI
.....yIcckOckOcy
.....yIccddcddcI
.....yIdckkkkcdI
.....IyycdkkcdyI
......yyyccccyy
....yyyyIyIyIyccccccdm
...cccyIyIyIycdcccdccmm
..ccd.cyyyyyccccdccd.m
..cd..cdccdcdc...d
...dc.dcccdcccccdccccmm
......ccdccddccdccdccdm
.....yyyIyyyy.....d..m
.....ccdIdccd
.....ccc.cccc
.....dcc..dcc
....ccd...ccd
....ccc...ccc
....cccc..cccc",
    "
.....yyyyy
....yIyIyIyy
...yIyyyyyIyI
...yyccccccyI
..yIycdccccyI
..yIcckOckOcy
..yIccddcddcI
..yIdccckkcdI
.yyIyycddccdyyy
.cccyyyccccyyccc
cccdyIyIyIyyccdc
cd.ccyyyyyccc.cc
cc.dcccdccccd.dc
ccccdccdcccdcccc
dccccdcccddccccd",
];

/// Standing, two strides, crouched, and in mid leap: black, with a mane.
const WOLF: [&str; 5] = [
    "
.....................d..d
....................dcddc
...................ddccccd
.................dddcccrccc
................dddcccccccck
d............dddddccccccccc
dc.......dddddddddcccwkwkw
cd....ddddcccdddddcccnnn
dcd.ddcccccccccddddccnn
.dcccccccccccccccdddcn
.ddcccccccccccccccdddn
...ccccccccccccccccdd
...cccccncnnnncccccd
...cccd..n.n..dcccd
...dccd.......dccd
...dcd........dcd
...dcd........dcd
...nccd.......nccd",
    "

......................d..d
.....................dcddc
....................ddccccd
.................ddddcccrccc
...............dddddcccccccck
dd..........dddddddccccccccc
ccdd...ddddddddddddcccwkwkw
.dcddddcccccddddddcccnnnn
...ddccccccccccdddddccn
....cccccccccccccdddd
...ccccccccccccccccddd
..cccccccncnnnncccccccd
.dcccdd...n.n....dcccccd
dccd...............ddcccd
dcd...................dcd
ccd....................ccd
n......................n",
    "

.....................d..d
....................dcddc
...................ddccccd
.................dddcccrccc
................dddcccccccck
ddd..........dddddccccccccc
.dcdd...ddddddddddcccwkwkw
...cdddddcccdddddcccnnnn
.....dcccccccccdddddccn
.....cccccccccccccdddd
.....cccccccccccccccdd
......cccccncnnnccccd
......dcccd.nn.dcccd
.......dcccd..dcccd
.........dccddccd
.........ddccdcd
........nccdnccd",
    "




.....................d..d
....................dcddc
...................ddccccd
d.........ddddd..dddcccrccc
dc.....ddddcccdddddcccccccck
.cd..dddcccccccdddccccccccc
.dcddccccccccccdddcccwkwkw
..dccccccccccccddddcckkkk
...cccccccccccccdddccwkw
...cccccccccccccccddcnn
...cccccncnnnncccccdd
..dcccdd.n.n..ddcccd
..dcccd.......ddcccdd
..nnccccd......nnccccd",
    "

.....................d..d
....................dcddc
.................dddccccccd
dd..............dddcccrcccc
.dcd.........ddddcccccccccck
..cdd..ddddddddddcccccwkwk
...dddddccccddddddcccckkk
....dcccccccccddddddcckkk
....ccccccccccccdddddcwkwk
...ccccccccccccccdddddcnn
..cccccccccccccccccddd
.dcccccccncnnnncccccccdd
dcccdd....n.n...dddcccccdd
ccd.................ddcccccn
cd.....................ddccn
n",
];

/// Standing, two strides, and with its head down: old arrows in its hide.
const BOAR: [&str; 5] = [
    "
.............w
...........w.b...w
......Q.d.Q.bQ.Q.b
.....QdQdQdQbQdQbQdQ
....QdddddddddddbdddQdd.d
...dddccccccccccccddddddcd
..ddcccccccccccccccddddddd
.ddcccccccccccccccccddddddd
dddcccccccccccccccccccddrkdd
d.dccccccccccccccccccccdcccdd
..dcccccccccccccccccccccccccccS
..ccccccccccccccccccccccccccccSS
..cccccccccccccccccccccwccccccSk
..dcccccccccccccccccccdwwccwccSS
..ddccccccccccccccccccddwwwwcS
..dddccccccccccccccccdd..ww",
    "
...ddccd.dddddd.dccdd
...dccd.........dccd
...dccd.........dccd
...dcd..........dcd
...kkkk.........kkkk",
    "
..dddccd.dddddd.dcccdd
.ddccd...........dcccd
.dccd..............dccd
ddcd................dcd
kkkk................kkkk",
    "
....ddcccdddddddccdd
......dcccd..dcccd
.......dccd..dccd
........dcd.dcd
........kkkkkkkk",
    "
.............w
...........w.b...w
......Q.d.Q.bQ.Q.b
.....QdQdQdQbQdQbQdQ
....QdddddddddddbdddQdQ
...dddccccccccccccddddddd
..ddcccccccccccccccddddddd
.ddcccccccccccccccccddddddd.d
.ddcccccccccccccccccccdddddcd
dddccccccccccccccccccccddddddd
d.dccccccccccccccccccccccddrkdd
..dcccccccccccccccccccccccccccdd
..ccccccccccccccccccccccccccccccS
..cccccccccccccccccccccccccccccSS
..ddccccccccccccccccccddwccccccSk
..dddccccccccccccccccdd.wwccwccSS",
];

/// A vulture: wings up, wings down, sitting, and pecking.
const CROW: [&str; 4] = [
    "
.....d
....dcd
....dccd
....dcccd
....ddccdd.......rr
.....dcccdd.....rrrr
.....ddccccd...rrkrr
d.....dccccdnnnrrrroo
dd..dddcccccdnnnrr.oo
.ddddcccccccccnn....o
..ddccccccccccd
.....ddddddddd
.......oo..oo",
    "


.................rr
................rrrr
...............rrkrr
d..........nnnnrrrroo
dd..dddddddcnnnnrr.oo
.dddddccccccccnn....o
..ddcccccccccccd
....ddcccccccdd
.....dcccccd
....dcccdd.oo
....dccd
...dcd
...dd",
    "
...............rr
..............rrrr
..............rkrro
..............rrrooo
.............nrr..o
............nnn
.....dddddddnnnn
...ddccccccccnnn
..ddccccccccccd
.ddcccdccccccc
dddcddddccccd
.dd...ddddd
........o.o
........o.o
.......oo.ooo",
    "




.....ddddddd
...ddccccccccdd
..ddccccccccccnn
.ddcccdcccccccnnn
dddcddddcccccdnnnn
.dd...ddddd...nnrr
........o.o....rrrr
........o.o....rkrroo
.......oo.ooo..rrr.oo",
];

/// Moss and old bones on its back; with its mouth shut, and open.
const LURKER: [&str; 2] = [
    "
..................lll
.................lyyyl.lll
......N..N.......lykyllyyyl
.....NnNNnN.....ccyyycclykyl
....GgNnnNGg...cccccccccyyycc
...GggggGgggGccccccccccccccccc
..dcccggcccggcccccccccccccccccc
.dcclcccccccccccclcccccccccccccc
.dccccclcccccclcccccccccccccccck
dcccccccccccccccccckkkkkkkkkkkkk
dccclccccclccccckkkwkdwkddwkddd
dcccccccccccccnnnnnnnnnnnnnnnd
.dcccccccccnnnnnnnnnnnnnnnnnd
.dcccccd.dnnnnnnnnnnnnnndcc
.cccccd...........dddccccd
cccc.cc............ccc.cccc",
    "
................lll
...............lyyyl.lll
......N..N.....lykyllyyyl
.....NnNNnN...ccyyycclykyll
....GgNnnNGg.cccccccccyyyccc
...GggggGgggGccccccccccccccccc
..dcccggcccggcccccccccccccccckk
.dcclccccccccccclcccccckkkkwkkw
.dccccclccccccccccckkkkwRRwRRRw
dccccccccccccccccckwRRRRRRRRrrR
dccclccccclcccccckRRRRrrrrrrrR
dcccccccccccccccckRRrrrrrrrRR
.dccccccccccnnnnnnkkwkkwkkwk
.dcccccd.dnnnnnnnnnnnnnnnnnd
.cccccd...........dddccccd
cccc.cc............ccc.cccc",
];

/// All fin and teeth. Its body level, up and down.
const SKATE: [&str; 3] = [
    "
..............dd
.............dcd
............dccd
...........dcccd
dd......ddddccccdddddd
dcd..dddccccccccccccccdddd
.dcddccccccnccncccccccccccddd
..dcccccccccccccccdcdcdcckkccdd
..dccccccccccccccdcdcdccccccccccd
.dcdnnccccccccccccdcdcdccccwkwkwk
dcd..nnnnnccccccccccccccckRRRRR
dd.......nnnnnnnnnncccccckwkwkw
............dccdnnnnnnnnnnnn
...........dcdd
..........dd",
    "
............dd
............dcdd
d...........dcccd
dd.....ddddddccccddd
dcd.dddccccccccccccccddd
.dcdccccccnccncccccccccccdd
..dcccccccccccccccdcdcccccckdd
...cccccccccccccccdcdcdcccckkccd
..dcnncccccccccccccdcdcdccccccccd
..dd.nnnnccccccccccccdcccccwkwkwk
.dcd.....nnnnnccccccccccckRRRRR
.dd...........nnnnncccccckwkwkw
..................dcnnnnnnnnn
...................dcd
....................dd",
    "
................dd
..............ddcd
.............dcccd
dd.........ddccccd
dcdd..dddddcccccccddddd
..dcdccccccccccccccccccdddd
..dcccccccnccnccccdcdcccccccddd
..dcccccccccccccccdcdcdcckkccccdd
.dcdnncccccccccccccdcdcdcccccccccd
.dcd.nnnnncccccccccccdccccwkwkwkwk
.dd.......nnnnnnnccccccccRRRRRR
.............dccdnnnnncccwkwkwkw
............dccd....nnnnnnnn
...........dcd
...........dd",
];

/// Frost in its beard, tusks, and a pelt round its middle. Standing, two
/// strides, and with its arms up.
const TROLL: [&str; 5] = [
    "
............n........n
............nn......nn
.............nwccccwn
............wcccccccw
...........ccccddddddc
...........cccdkyddkyd
...........wccdddddddd
............ccddjjjjjj
.......wwwwccwiiijjiiiw
.....wwwccccwiinkkkkniw
....wwccccccwiinkkkkniw
...wccccccccwiiiiiiiiiw
..wccccccccccwiiiiiiiwcww
..cccccccccccciwiiiwiccccw
.wccccccccccccccwiwcccccccw
.cccdcccccccccccciccccdcccc
.cccdcccccccccccccccccddccc
.cccddccccccccccccccccd.ccc
wccd.dccccccnnnncccccc..cccw
cccd.dcccccnnnnnncccccd.dccc
cccd.ddccccnnnnnnccccdd.dccc
cccd.bbbbbbbbbbbbbbbbbb.dccc
dccd.bmbbmmbbbmmbbbmmbb..ccc
.ccc.mmmmmmmmmmmmmmmmmm..ccc
.djj.mMmmMmmmMmmmMmmMmm.djjd
.jjj..MM.mMm.mMm.MmM.M..jjjj
.jjj..dcccd.......dcccd.j.jj",
    "
......wcccd.......wcccd
......dcccd.......dcccd
......wccdd.......wccdd
.....wcccd.......wccccd
.....djjjjj......djjjjj",
    "
.....wccccd.......wccccd
.....dcccd.........dcccd
....wcccd...........wccd
....wccd...........wcccd
....djjjj..........djjjjj",
    "
........wcccd...wcccd
.........dcccd.dcccd
.........wcccdwccdd
.........wccdwcccd
.........djjjjjjjjj",
    "
..jjj...................jjj
.jjjjj......n........n.jjjjj
.jccjj......nn......nn.jjccj
.wccc........nwccccwn...cccw
.wccc.......wcccccccw...cccw
.dccc......ccccddddddc..cccd
.dcccw.....cccdkyddkyd.wcccd
..cccc.....wccdddddddd.cccc
..dcccw.....ccddjjjjjj.cccd
...ccccwwwwccwiiijjiiiwccc
...dcccccccccwiinRRRRniwcd
....dccccccccwiiRRRRRRiwc
.....dcccccccwiinRRRRniwc
......cccccccwwiikkkkiww
......cccccccciiiiiiiic
......ccccccccciwiiiwcc
......cccccccccciwiwccc
......cccccccccccicccccd
......ccccccnnnnccccccd
......dccccnnnnnncccccd
......dccccnnnnnnccccd
.....bbbbbbbbbbbbbbbbbb
.....bmbbmmbbbmmbbbmmbb
.....mmmmmmmmmmmmmmmmmm
.....mMmmMmmmMmmmMmmMmm
......MM.mMm.mMm.MmM.M
......dcccd.......dcccd",
];

/// A king in his grave goods. Standing, and two strides.
const WIGHT: [&str; 4] = [
    "
.....y..y..y..y
.....yy.yy.yy.y
.....yYyyrryyYy
.....yyyyyyyyyy
....qAnnnnnnnnN
....qnnnnnnnnnnN
....qnkkknnkkknN
....qnkvknnkvknN
....qNkkknnkkkNN
.....dNnnkknnnN
.....ddnkNkNkN
....dddNwNwNww
..yyyddwwwwwwwyyy
.yqAqyydwwwwwdyqAy
.yAqqAydcwwwcdyAqy
.dyyyydqcwwcqqdyyd
.ddcd.dqAyAyAqd.cn
.ddcd.dAqAqAqAd.nn
.ddc..dqAqAqAqd.n
.dcn..yyyyYyyyy
.dn...cdccccdcc
.d...ccdccccdccc",
    "
.....cdd.cdd.dcc
.....d.nn..nn.dd
.......nN..nN
.......yy..yy
.......qqq.qqq",
    "
....ccdd.cdd.ddcc
....d.nnn..nnn.dd
.....nN......nN
.....yy......yy
.....qqq.....qqq",
    "
.....ccdd.cddcc
......d.nnnn.dd
........nNnN
........yyyy
........qqqqq",
];

/// What a letter stands for in any of the other sheets.
fn tone(ch: u8, cloth: (u32, u32)) -> Option<u32> {
    metal(ch).or_else(|| hue(ch)).or_else(|| ink(ch, cloth))
}

/// A picture of the rows of each sheet, one under the other. `wide`: how far
/// it goes to the right at the least.
fn sheet(parts: &[&str], cloth: (u32, u32), wide: usize) -> Pic {
    let rows: Vec<&[u8]> = parts.iter().flat_map(|p| p.strip_prefix('\n').unwrap_or(p).split('\n')).map(str::as_bytes).collect();
    let w = rows.iter().map(|r| r.len()).max().unwrap_or(1).max(wide);
    let cell = |r: &[u8], x: usize| r.get(x).and_then(|&b| tone(b, cloth)).map_or(0, |c| (c << 8 | 255).swap_bytes());
    let px = rows.iter().flat_map(|r| (0..w).map(move |x| cell(r, x))).collect();
    Pic { w: w as i32, h: rows.len() as i32, px }
}

/// The pictures of a great one, if there is such a thing.
pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    // Each on its own, or one top on several pairs of legs. All of one width:
    // what someone stands on is the middle of the picture.
    let each = |s: &[&str], cloth: (u32, u32), wide: usize| -> Vec<Pic> { s.iter().map(|p| sheet(&[p], cloth, wide)).collect() };
    let stand = |s: &[&str], cloth: (u32, u32), wide: usize| -> Vec<Pic> { s[1..].iter().map(|l| sheet(&[s[0], l], cloth, wide)).collect() };
    let none = (0, 0);
    match f {
        Foe::Slime => each(&SLIME, none, 0),
        Foe::Skeleton => stand(&SKELETON, none, 18),
        Foe::Bat => each(&BAT, none, 25),
        Foe::Imp => each(&IMP, none, 21),
        Foe::Brute => stand(&BRUTE, (0x8A7A5A, 0x55483A), 25),
        Foe::Archer => stand(&ARCHER, (0x8A3E4A, 0x4C2430), 14),
        Foe::Spider => each(&SPIDER, none, 26),
        Foe::Bomber => stand(&BOMBER, none, 17),
        Foe::Wraith => each(&WRAITH, none, 20),
        Foe::Golem => stand(&GOLEM, none, 25),
        Foe::Burrower => each(&BURROWER, none, 26),
        Foe::Mimic => each(&MIMIC, none, 0),
        Foe::Guard => stand(&GUARD, none, 16),
        Foe::Shaman => stand(&SHAMAN, none, 16),
        Foe::Frost => stand(&FROST, none, 16),
        Foe::Sporeling => {
            let [cap, stalk, a, b, swollen] = SPORELING;
            [[cap, stalk, a], [cap, stalk, b], [swollen, stalk, a]].iter().map(|p| sheet(p, none, 25)).collect()
        }
        Foe::Sentry => each(&SENTRY, none, 16),
        Foe::Hound => stand(&HOUND, none, 25),
        Foe::Coil => stand(&COIL, none, 16),
        Foe::Scarab => each(&SCARAB, none, 20),
        Foe::Husk => {
            let mut v = stand(&HUSK[..4], (0xE2CF9C, 0xA08450), 16);
            v.extend(each(&HUSK[4..], (0xE2CF9C, 0xA08450), 16));
            v
        }
        Foe::Dervish => (0..2 * TURNS).map(|i| storm(i % TURNS, i >= TURNS)).collect(),
        Foe::Wolf => each(&WOLF, (0x6A6680, 0x282440), 28),
        Foe::Boar => {
            let mut v = stand(&BOAR[..4], (0x6A4436, 0x3C2822), 33);
            v.push(sheet(&[BOAR[4], BOAR[1]], (0x6A4436, 0x3C2822), 33));
            v
        }
        Foe::Crow => each(&CROW, (0x5A4A48, 0x322A30), 21),
        Foe::Lurker => each(&LURKER, (0x4E6E4A, 0x2A4034), 32),
        Foe::Skate => each(&SKATE, (0xB87A4A, 0x6E4028), 34),
        Foe::Troll => {
            let [body, a, b, c, up] = TROLL;
            [[body, a], [body, b], [body, c], [up, a]].iter().map(|p| sheet(p, (0x8FA6BC, 0x4C6480), 28)).collect()
        }
        Foe::Wight => stand(&WIGHT, (0x5A3048, 0x32202E), 18),
        Foe::Wisp => (0..FLICKERS).map(pyre).collect(),
        _ => Vec::new(),
    }
}

/// Someone horned and robed in red, on a storm that has grown round them.
fn storm(turn: usize, full: bool) -> Pic {
    let (w, h) = (32, 31);
    let phase = turn as f32 / TURNS as f32;
    paint(w, h, |x, y| {
        let (dx, fy) = (x as f32 + 0.5 - w as f32 / 2.0, y as f32);
        let grain = hash(x, y + turn as i32 * 31, 7) % 16;
        let arm = 13.0 - 6.0 * (phase * TAU / 2.0).sin();
        // Horns that curl out over a hood.
        if y < 6 && (dx.abs() - 5.0 - (3.0 - fy) * 0.5).abs() < 1.1 {
            return Some(if y < 2 { 0xFFF0C0 } else { 0xC9A26A });
        }
        let half = match y {
            0..=2 => 0.0,
            3..=11 => [2.4, 3.8, 4.7, 5.2, 5.4, 5.4, 5.2, 4.6, 3.6][y as usize - 3],
            12..=17 => 4.0,
            18..=25 => 4.6 + (fy - 17.0) * if full { 1.3 } else { 0.85 },
            _ => (31.0 - fy) * if full { 2.3 } else { 1.5 },
        };
        let drop = (dx.abs() * 0.25) as i32;
        if (13..=14).contains(&(y - drop + 2)) && dx.abs() > 4.0 && dx.abs() < arm {
            return Some(if dx.abs() > arm - 2.0 { 0xE0B080 } else if y - drop == 11 { 0xB8463A } else { 0x7A2A32 });
        }
        if dx.abs() <= half {
            let fold = ((dx / half).asin() * 3.0 + phase * TAU).sin();
            return Some(match y {
                6..=8 if (-1.6..4.4).contains(&dx) => if y == 7 && matches!(x, 15 | 16 | 18 | 19) { 0xFFF6B0 } else { 0x1A0E16 },
                0..=11 => if dx < -3.0 { 0x54202A } else if y < 5 { 0xD8604A } else { 0x9A3438 },
                12..=16 => if (y + x) % 5 == 0 { 0xE8B84A } else if fold > 0.2 { 0x9A3438 } else { 0x6A2430 },
                17 => 0xF0C860,
                18..=25 => [0x7E4630, 0xB87848, 0xE8B070][(fold * 1.4 + 1.5) as usize % 3],
                _ if grain < 5 => return None,
                _ => if fold > 0.0 { 0xE8B070 } else { 0xA86A42 },
            });
        }
        let out = dx.abs() / (7.0 + fy * 0.32);
        (full && out < 1.4 && grain < 5 || !full && out < 1.1 && grain == 0).then_some([0xF0C080, 0xB87848][grain as usize % 2])
    })
}

/// A flame that burns blue, crowned with tongues of itself.
fn pyre(n: i32) -> Pic {
    let (w, h) = (21, 27);
    let turn = n as f32 / FLICKERS as f32 * TAU;
    paint(w, h, |x, y| {
        let up = (h - 1 - y) as f32 / h as f32;
        let across = x as f32 + 0.5 - w as f32 / 2.0;
        // Three tongues, the middle one the tallest.
        let tongue = |at: f32, tall: f32, wide: f32| {
            let k = up / tall;
            if k >= 1.0 {
                return -1.0;
            }
            let mid = at * k.min(0.6) / 0.6 + (turn + up * 5.0 + at).sin() * 2.2 * k;
            let half = if k < 0.3 { wide * (0.7 + k) } else { wide * (1.0 - (k - 0.3) / 0.7).powf(0.75) };
            1.0 - (across - mid).abs() / half.max(0.1)
        };
        let hot = tongue(0.0, 1.0, 7.5).max(tongue(-6.0, 0.68, 4.0)).max(tongue(6.0, 0.72, 4.0));
        let torn = up > 0.6 && hash(x, y + n * 5, 5).is_multiple_of(5);
        if hot < 0.0 || torn {
            return None;
        }
        let eye = (14..=17).contains(&y) && ((6..=8).contains(&x) && y - 14 >= 8 - x || (12..=14).contains(&x) && y - 14 >= x - 12);
        let mouth = (20..=22).contains(&y) && (7..=13).contains(&x) && !(y == 20 && x % 2 == 0) && !(y == 22 && x % 2 == 1);
        let hot = hot - up * 0.45;
        Some(if eye || mouth { 0x141040 } else if hot > 0.5 { 0xF0FFFF } else if hot > 0.22 { 0xA0ECFF } else if hot > 0.0 { 0x4AA8FF } else { 0x3A50D0 })
    })
}
