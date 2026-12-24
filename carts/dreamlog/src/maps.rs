//! The maps. See `world.rs` for the format, and DESIGN.md for what each one
//! is about: every dream's puzzle acts out its link in what happened.

use crate::words::*;
use crate::world::Dream;

// ------------------------------------------------------------------ the maps

/// 0 is the stairwell, 1-6 the dreams, 7 the curve.
pub fn dream(n: usize) -> &'static Dream {
    [&STAIR, &ALLOT, &TERM, &STACKS, &BATHS, &FOUNDRY, &HILL, &CURVE][n]
}

/// In the stairwell, up against the wall of the pit.
pub fn by_the_drop(tile: (i32, i32)) -> bool {
    let at = |x: i32, y: i32| STAIR.rows.get(y as usize).and_then(|r| r.as_bytes().get(x as usize)).copied();
    (-2..=2).any(|dy| (-2..=2).any(|dx| at(tile.0 + dx, tile.1 + dy) == Some(b':')))
}
/// In STACKS, where the blank form was.
pub fn the_form() -> (i32, i32) {
    let y = STACKS.rows.iter().position(|r| r.contains('f')).unwrap();
    (STACKS.rows[y].find('f').unwrap() as i32, y as i32)
}

/// THE STAIRWELL: a ring of flights, every one of which goes down.
static STAIR: Dream = Dream {
    page: Page { a: Matter::Snow, b: Matter::Snow, it: Manner::Waits },
    inked: false,
    wind: (1, 0),
    words: &[],
    rows: &[
        "################################",
        "################################",
        "################################",
        "#.....%%%%%%......s.%%%%%%.....#",
        "#.....%%%%%%........%%%%%%.....#",
        "#.....%%%%%%........%%%%%%.....#",
        "#.....%%%%%%........%%%%%%....s#",
        "#.....####################.....#",
        "#%%%%%#::::::::::::::::::#%%%%%#",
        "#%%%%%#::::::::::::::::::#%%%%%#",
        "#%%%%%#::::::::::::::::::#%%%%%#",
        "#%%%%%#::::::::::::::::::#%%%%%#",
        "#%%%%%#::::::::::::::::::#%%%%%#",
        "#.....####################.....#",
        "#.###.####################.###.#",
        "#.....%%%%%%........%%%%%%.....#",
        "#.....%%%%%%........%%%%%%.....#",
        "#.....%%%%%%...S....%%%%%%.....#",
        "#.....%%%%%%.s......%%%%%%.....#",
        "################################",
    ],
};

/// ALLOTMENT: four plots, a lane across the middle and a ditch down it, like a
/// window. He works at the edge of the ditch.
static ALLOT: Dream = Dream {
    page: Page { a: Matter::Bramble, b: Matter::Water, it: Manner::Chases },
    inked: false,
    wind: (1, 0),
    words: &[Word::Manner(Manner::Waits), Word::Matter(Matter::Snow)],
    rows: &[
        "##################################################",
        "###......####......#########........#####......###",
        "##..................#######.....................##",
        "#..w............%%%..#bbb#...............++.....##",
        "#........+++++..%%%..#bbb#.....+++.......++......#",
        "#........+++++..%%%..#bbb#.....+++...............#",
        "#..%%%%..+++++..%%%..#bbb#.....+++..........%%%..#",
        "#..%%%%..+++++..%%%..#bbb#.........%%%%.....%%%..#",
        "#..%%%%..............#bbb#..L......%%%%.....%%%..#",
        "#.................L..#bbb#.......................#",
        "#....................#bbb#.......................#",
        "####...########...####bbb#####...##########...####",
        "#aaaaaaaaaaaaaaaaaaaaabbbaaaaaaaaaaaaaaaaaaaaaaaa#",
        "#aaaaaaaaaaaaaaaaaaaaabbbaaaaaaaaaaaaaaaaaaaaaaaa#",
        "#aaaaaaaaaaaaaaaaaaaaabbbaaaaaaaaaaaaaaaaaaaaaaaa#",
        "##...#######...#######bbb##...###########...######",
        "##....................bbb.....s.................##",
        "##....................bbb...........s............#",
        "#.........s...........bbb.............++++++.++..#",
        "#...%%..+..+..+.......bbb.....%%%%%...++++++.....#",
        "#...%%..+..+..+.....w.bbb..P..%%%%%...++++++.....#",
        "#...%%..+..+..+.......bbb.............++++++.....#",
        "#...%%..+..+..+.......bbb....................L...#",
        "#...%%..+..+..+.......bbb..E..%%%%%...%%%%%%.....#",
        "#..................s..bbb.....%%%%%...%%%%%%....##",
        "#.....................bbb#.....................###",
        "#........%%%%%%%......bbb#########################",
        "#........%%%%%%%......bbb################..#######",
        "#.....L...............bbb############bb..k.#######",
        "##.S..................bbbbbbbbbbbbbbbbb....#######",
        "##..........####......bbbbbbbbbbbbbbbbb....#######",
        "###......#########....bbb#########################",
        "##################################################",
    ],
};

/// TERMINUS: the up platform and its track, the island, our track and our
/// platform, one above another; and the apron the wind takes you to.
///
/// The middle of the island is hers. It stands right over our track with a gap
/// along its edge, so that from the first night she sees you go by and can come
/// no nearer; the way out of it is by the up track and the doors at the east
/// end, which somebody has to hold.
static TERM: Dream = Dream {
    page: Page { a: Matter::Wind, b: Matter::Glass, it: Manner::Chases },
    inked: false,
    wind: (1, 0),
    words: &[Word::Manner(Manner::Follows)],
    rows: &[
        "########################################################",
        "########################################################",
        "##................+++..........+++............##########",
        "##............................................##########",
        "#aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa##########",
        "#aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa##########",
        "#aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa##########",
        "##############################..########55##############",
        "##++++....k.#....................#.....bbbb..###########",
        "##..........#.......+++..........#.+++.bbbb..####++...##",
        "######6######.......+++..........#.+++.bbbb..####++...##",
        "##..........#....................#..s........####..w..##",
        "##.++.2...s.#....................#...........####.....##",
        "##....2..L..#....................#.L...111...####.....##",
        "##..........#....P...............#...........####.....##",
        "#aaaaaaaaaaaa::::::::::::::::::::aaaaaaaaaaaa::::.....##",
        "#aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa::::.....##",
        "#aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa::::.....##",
        "##...........................................####..L..##",
        "##.....L....bbbbbb...............s...........####.....##",
        "##..S.......bbbbbb.......bbbbbb......++......####.....##",
        "##........s.bbbbbb.......bbbbbb......++......####.....##",
        "####################...##########################.....##",
        "####################...##########################.....##",
        "####################..................bbbb............##",
        "####################..................bbbb............##",
        "########################################################",
        "########################################################",
    ],
};

/// STACKS: a round reading room. In at the top, into the aisles at the sides,
/// in to her at the bottom.
static STACKS: Dream = Dream {
    page: Page { a: Matter::Paper, b: Matter::Smoke, it: Manner::Listens },
    inked: true,
    wind: (1, 0),
    words: &[],
    rows: &[
        "###################################################",
        "########################...S...####################",
        "####################....L..........################",
        "##################.............s.....##############",
        "################.......................############",
        "##############...++.................++...##########",
        "#############....++...###########...++....#########",
        "############........###aaaaaaaaa###........########",
        "###########.......###aaaaa+++aaaaa###.......#######",
        "##########bbb....##aaaaaaaakaaaaaaaa##....bbb######",
        "##########bbb...##aaaaaaa#####aaaaaaa##...bbb######",
        "#########.bbb..##aaaaa####...####aaaaa##..bbb.#####",
        "#########.....##++aaa##.........##aaa++##.....#####",
        "########......##aaaa##...........##aaaa##......####",
        "########.s....#aaaa##.++.......++.##aaaa#......####",
        "########.....##aaaa#...............#aaaa##.....####",
        "########.......aaaa#...............#aaaa.......####",
        "########.......aaaa#.......P.......#aaaa.....s.####",
        "########.......aaaa#.....+++++.....#aaaa.......####",
        "########.....##aaaa#.......E.......#aaaa##.....####",
        "########...L..#aaaa##.............##aaaa#..L...####",
        "########......##aaaa##..L........##aaaa##......####",
        "#########.....##+++aa##.........##aa+++##.....#####",
        "#########.bbb..##aaaaa####...####aaaaa##..bbb.#####",
        "##########bbb...##aaaaaaa##f##aaaaaaa##...bbb######",
        "##########bbb....##a+aaaabbbbbaaaa+a##....bbb######",
        "###########.......##+aaaabbbbbaaaa+##.......#######",
        "############........###aabbbbbaa###........########",
        "#############....++...###########...++....#########",
        "##############...++.................++...##########",
        "################.......................############",
        "##################...................##############",
        "####################.......s.......################",
        "########################.......####################",
        "###################################################",
        "###################################################",
    ],
};

/// BATHS: five lanes and four ropes, with the floor gone in places.
static BATHS: Dream = Dream {
    page: Page { a: Matter::Water, b: Matter::Smoke, it: Manner::Listens },
    inked: false,
    wind: (0, 1),
    words: &[Word::Matter(Matter::Ember)],
    rows: &[
        "######################################################",
        "##++++....+###########################################",
        "##++++....+###########################################",
        "##++++....+###########################################",
        "##......w..##...aa:::aaaaaaaaaaaaaaaaaaaaa.....#######",
        "##.........##s..aa:::aaaaaaaaaaaaaaaaaaaaa.....#######",
        "##.........##...aa:::aaaaaaaaaaaaaaaaaaaaa..L..#######",
        "####aaa######...bbbbbbbbbbbbaabbbbbbbbbbbb.....#######",
        "####aaa######...aaaaaaaaaaaaaaaa:::aaaaaaa.....#######",
        "####aaa######.s.aaaaaaaaaaaaaaaa:::aaaaaaa.....#.....#",
        "#...........#...aaaaaaaaaaaaaaaa:::aaaaaaa.....#...++#",
        "#...........#...bbbbbaabbbbbaabbbbbbbbbbbb.....#...++#",
        "#..+..+..+..#...aaaaaaaa:::aaaaaaaaaaa:::a...11#.....#",
        "#..+..+..+......aaaaaaaa:::aaaaaaaaaaa:::%%%.115.....#",
        "#..+..+..+......aaaaaaaa:::aaaaaaaaaaa:::%%%.115..P..#",
        "#..+..+..+......baabbbbbbbbbbbbbbbbaabbbb%%%.115.....#",
        "#...............aaaaaaaaaaaaa:::aaaaaaaaaa...11#.....#",
        "#......s........aaaaaaaaaaaaa:::aaaaaaaaaa.....#..E..#",
        "#.S..L......#...aaaaaaaaaaaaa:::aaaaaaaaaa.....#...++#",
        "#...........#...bbbbbbbbbaabbbbbbaabbbbbbb.....#...++#",
        "#...........#...aa:::aaaaaaaaaaaaaaaaa:::a.....#######",
        "#...#####aa##...aa:::aaaaaaaaaaaaaaaaa:::a..s..#######",
        "#...#####aa##L..aa:::aaaaaaaaaaaaaaaaa:::a.....#######",
        "#...#####::##...##########################.....#######",
        "#...#####::##...##########################.....#######",
        "#...####....##########################################",
        "#...####....##########################################",
        "#...####k...##########################################",
        "#...#####aa###########################################",
        "#...#####::###########################################",
        "#...........##########################################",
        "#...........##########################################",
        "######################################################",
    ],
};

/// FOUNDRY: two halls the same, the furnace between them, the casting floor
/// along the bottom.
static FOUNDRY: Dream = Dream {
    page: Page { a: Matter::Ember, b: Matter::Smoke, it: Manner::Copies },
    inked: false,
    wind: (-1, 0),
    words: &[Word::Manner(Manner::Leads)],
    rows: &[
        "##############################################",
        "##############################################",
        "##############################################",
        "##############################################",
        "##############################################",
        "######......bbb....s.++++.#......bbb.....#####",
        "#++++#......bbb......++++.#......bbb.....#####",
        "#....#......bbb...........#......bbb.....#####",
        "#.w.26......bbb..L.....E..H...++.bbb..P..#####",
        "#....#.....+++......s.....#...++.bbb.....#####",
        "#....#.....+++......#######...++........2#####",
        "######..............#######.............2#####",
        "######..............#######.............2#####",
        "######...L.....++...#######....11+++....2#####",
        "######.........++...#######....11+++....2#####",
        "######.........++...#######.bbb..........#####",
        "######..........bbbb...5....bbb..........#####",
        "######.....s....bbbb#######.bbb.....++.k.#####",
        "######..........bbbb#######.bbb..........#####",
        "######...#####################################",
        "######...aaaaaaaaaaaaaaaaaaaaaaaaaaaaa......##",
        "######...aaaaaaaaaaaaaaaaaaaaaaaaaaaaa....s.##",
        "######...aaa%%%aaaa%%%aaaa%%%aaaa%%%aa.L....##",
        "######...aaa%%%aaaa%%%aaaa%%%aaaa%%%aa......##",
        "######...aaa%%%aaaa%%%aaaa%%%aaaa%%%aa...S..##",
        "######...aaaaaaaaaaaaaaaaaaaaaaaaaaaaa......##",
        "######...aaaaaaaaaaaaaaaaaaaaaaaaaaaaa......##",
        "##############################################",
        "##############################################",
    ],
};

/// HILL: five terraces and four cliffs, back and forth. The six rows over the
/// top one are the view, and `dream_view/hilltop.rs` draws it: the first ground
/// is row 6 on purpose.
static HILL: Dream = Dream {
    page: Page { a: Matter::Snow, b: Matter::Wind, it: Manner::Follows },
    inked: false,
    wind: (0, 1),
    words: &[],
    rows: &[
        "################################################",
        "################################################",
        "################################################",
        "################################################",
        "################################################",
        "################################################",
        "#++.....aaaaaaaaaa...+........aaaa........s++++#",
        "#+.......aaaaaaaaaa........L.aaaa...s...E..++++#",
        "#........aaaaaaaaaa..........aaaaaaaaa.........#",
        "#........aaaaaaaaaaa.........aaaaaaaaa.........#",
        "#........aaaaaaaaaaa.........aaaaaaaa.....L....#",
        "#........aaaaaaaaaa..........aaaaaaaa..........#",
        "#.........aaaaaaaa..+....+...aaaaaaa..+.......+#",
        "#:bbbbbb::::::::::::::::::::.............::::::#",
        "#:bbbbbb:::::::::::::::::::::::::::::::::::::::#",
        "#:bbbbbb::::.........::::::::::::::::::::::....#",
        "#.bbbbbb......................+........aaaaaaaa#",
        "#.bbbbbb............s..............L..aaaaaaaaa#",
        "#..........L..............bb..........aaaaaaaaa#",
        "#..............+......+...bb.....+.....aaaaaaaa#",
        "#:::::::........::::::::::::::.......::::aaaaa:#",
        "#::::::::::::::::::::::::::::::::::::::::aaaaa:#",
        "#:::::::::::::::::::.........::::::::::::aaaaa:#",
        "#aaaaaaa......+..................+.....aaaaaaaa#",
        "#aaaaaaa...L........s.................aaaaaaaaa#",
        "#aaaaaaaa........bb........L..........aaaaaaaaa#",
        "#aaaaaaa.........bb.....+......b.......aaaaaaaa#",
        "#:aaaaa::::::::::::::::::::::::::::::::::::::::#",
        "#:aaaaa:::::::::::::::::::::::k.b::::::::::::::#",
        "#:aaaaa:::::...........::::::::::::....::::::::#",
        "#aaaaaaa....+........aaaaaaaaaaa.+.....aaaaaaaa#",
        "#aaaaaaaa.........s...aaaaaaaaaa....L...aaaaaaa#",
        "#aaaaaaaa......L......aaaaaaaaaaa.......aaaaaaa#",
        "#aaaaaaa...............aaaaaaaa...+.....aaaaaaa#",
        "#:::::::.......:::::...........::::::::::aaaaa:#",
        "#::::::::::::::::::::::::::::::::::::::::aaaaa:#",
        "#:::::::::.......::::::::::::::::.....:::aaaaa:#",
        "#...............aaaaaaaaaa..............aaaaaaa#",
        "#..P......L......aaaaaaaaaa....L........aaaaaaa#",
        "#.......S........aaaaaaaaaaa...........aaaaaaaa#",
        "#.............+...aaaaaaaaa..+.........aaaaaaaa#",
        "################################################",
        "################################################",
    ],
};

/// THE CURVE: Tram 9 on its side, as drawn for the report, and the way up.
static CURVE: Dream = Dream {
    page: Page { a: Matter::Snow, b: Matter::Smoke, it: Manner::Waits },
    inked: false,
    wind: (0, -1),
    words: &[],
    rows: &[
        "",
        "",
        "                             ............",
        "                             ............",
        "                             ............",
        "                             ............",
        "                             ............",
        "                             ............",
        "                                 ....",
        "                                 bbbb",
        "                                 bbbb",
        "                                 bbbb",
        "                                 ....",
        "                                 ....",
        "                                 ....",
        "                                 ....",
        "                                 aaaa",
        "                                 aaaa",
        "                                 aaaa",
        "                                 ....",
        "                                 ....",
        "                                 ....",
        "                                 ....",
        "    ##########################   ....",
        "    #...#..+...+...+...+.....#..........",
        "    #........................#..........",
        "    #.S.................................",
        "    #........................#..........",
        "    #...#..+...+...+...+.....#..........",
        "    ##########################",
        "",
        "",
        "",
        "",
    ],
};

// ------------------------------------------------------------ what is in them

/// The stairwell: the floor in front of each dream's door, by dream (1-6 at
/// index 0-5). The door itself is in the wall above.
pub const WAYS: [(i32, i32); 6] = [(15, 3), (28, 3), (28, 15), (15, 15), (3, 15), (3, 3)];

/// What a stretch of solid ground is, where it isn't just any old solid.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Shed,
    Glasshouse,
    Canes,
    Compost,
    Butt,
    Barrow,
    Bench,
    Clock,
    Tickets,
    Lockers,
    Kiosk,
    Buffers,
    Case,
    Cabinet,
    Desk,
    Steps,
    Boiler,
    Pipes,
    Loungers,
    Board,
    Furnace,
    Ladle,
    Anvil,
    Press,
    Trolley,
    Cards,
    Mould,
    Shelter,
}

/// What stands where, by dream: the top left tile of each, and its size.
pub const PROPS: [&[(Prop, i32, i32, i32, i32)]; 8] = [
    &[],
    &[
        (Prop::Glasshouse, 9, 4, 5, 4),
        (Prop::Shed, 38, 18, 6, 4),
        (Prop::Canes, 8, 19, 1, 5),
        (Prop::Canes, 11, 19, 1, 5),
        (Prop::Canes, 14, 19, 1, 5),
        (Prop::Compost, 31, 4, 3, 3),
        (Prop::Butt, 41, 3, 2, 2),
        (Prop::Barrow, 45, 18, 2, 1),
    ],
    &[
        (Prop::Bench, 18, 2, 3, 1),
        (Prop::Bench, 31, 2, 3, 1),
        (Prop::Clock, 20, 9, 3, 2),
        (Prop::Clock, 35, 9, 3, 2),
        (Prop::Tickets, 3, 12, 2, 1),
        (Prop::Lockers, 2, 8, 4, 1),
        (Prop::Kiosk, 37, 20, 2, 2),
        (Prop::Buffers, 49, 9, 2, 2),
    ],
    &[
        (Prop::Case, 17, 5, 2, 2),
        (Prop::Case, 36, 5, 2, 2),
        (Prop::Case, 17, 28, 2, 2),
        (Prop::Case, 36, 28, 2, 2),
        (Prop::Case, 16, 12, 2, 1),
        (Prop::Case, 37, 12, 2, 1),
        (Prop::Case, 20, 25, 1, 2),
        (Prop::Case, 34, 25, 1, 2),
        (Prop::Case, 16, 22, 3, 1),
        (Prop::Case, 36, 22, 3, 1),
        (Prop::Steps, 26, 8, 3, 1),
        (Prop::Cabinet, 22, 14, 2, 1),
        (Prop::Cabinet, 31, 14, 2, 1),
        (Prop::Desk, 25, 18, 5, 1),
    ],
    &[
        (Prop::Boiler, 2, 1, 4, 3),
        (Prop::Pipes, 10, 1, 1, 3),
        (Prop::Lockers, 3, 12, 1, 4),
        (Prop::Lockers, 6, 12, 1, 4),
        (Prop::Lockers, 9, 12, 1, 4),
        (Prop::Board, 41, 13, 3, 3),
        (Prop::Loungers, 51, 10, 2, 2),
        (Prop::Loungers, 51, 18, 2, 2),
    ],
    &[
        (Prop::Furnace, 21, 5, 4, 2),
        (Prop::Press, 15, 13, 2, 3),
        (Prop::Ladle, 11, 9, 3, 2),
        (Prop::Trolley, 36, 17, 2, 1),
        (Prop::Ladle, 33, 13, 3, 2),
        (Prop::Press, 30, 8, 2, 3),
        (Prop::Cards, 1, 6, 4, 1),
        (Prop::Mould, 12, 22, 3, 3),
        (Prop::Mould, 19, 22, 3, 3),
        (Prop::Mould, 26, 22, 3, 3),
        (Prop::Mould, 33, 22, 3, 3),
    ],
    &[(Prop::Shelter, 43, 6, 4, 2)],
    &[],
];

// ------------------------------------------------------------------- the flat

/// The things in flat 4C, all on one screen.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FlatSpot {
    Bed,
    Window,
    Plant,
    Radio,
    Clock,
    Phone,
    /// The dish, on the side by the sink.
    Kitchen,
    Door,
    Desk,
    /// The pile of envelopes at the end of the desk.
    Report,
    Keepsakes,
}

pub struct Spot {
    pub what: FlatSpot,
    /// Solid ground it takes up, `x y w h` in pixels, or nothing (on a wall).
    pub solid: (i32, i32, i32, i32),
    /// Where your feet are when you are at it.
    pub stand: (i32, i32),
}

const fn spot(what: FlatSpot, solid: (i32, i32, i32, i32), stand: (i32, i32)) -> Spot {
    Spot { what, solid, stand }
}

/// Where feet may go in the flat: `x0 y0 x1 y1` in screen pixels.
pub const FLAT_FLOOR: (i32, i32, i32, i32) = (34, 76, 286, 136);
/// Where you get up, in the morning or at 4:04.
pub const FLAT_WAKE: (i32, i32) = (74, 98);
pub const FLAT: &[Spot] = &[
    spot(FlatSpot::Bed, (30, 60, 36, 46), (74, 92)),
    spot(FlatSpot::Window, (0, 0, 0, 0), (98, 76)),
    spot(FlatSpot::Plant, (120, 62, 14, 14), (127, 80)),
    spot(FlatSpot::Radio, (142, 60, 24, 16), (154, 80)),
    spot(FlatSpot::Clock, (0, 0, 0, 0), (178, 76)),
    spot(FlatSpot::Phone, (188, 60, 16, 16), (196, 80)),
    spot(FlatSpot::Kitchen, (206, 60, 34, 16), (223, 80)),
    spot(FlatSpot::Door, (0, 0, 0, 0), (261, 76)),
    spot(FlatSpot::Desk, (142, 106, 58, 16), (164, 126)),
    spot(FlatSpot::Report, (0, 0, 0, 0), (192, 126)),
    spot(FlatSpot::Keepsakes, (268, 100, 20, 30), (262, 114)),
];

// ----------------------------------------------------------------- the street

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Stop {
    /// The step of the flats, where the street starts.
    Step,
    /// `script::STREET` by number.
    Look(usize),
    Plot,
    TramStop,
}

/// What is along the street, and how far, in pixels.
pub const STREET: &[(Stop, i32)] = &[
    (Stop::Step, 90),
    (Stop::Look(0), 330),
    (Stop::Look(1), 500),
    (Stop::Look(2), 830),
    (Stop::Look(3), 920),
    (Stop::Look(4), 1190),
    (Stop::Plot, 1440),
    (Stop::TramStop, 1700),
];
pub const STREET_W: i32 = 1880;

// ------------------------------------------------------------------ the curve

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Beat {
    /// 101: the switch in the cab.
    Lights,
    /// 102: Callum, then his mother, and the back window they go out by.
    Callum,
    Jo,
    Window,
    /// 104: the foot of the hill. 105 is wherever you turn round.
    Hill,
    /// 106: Kofi.
    Kofi,
    /// 109, 110: Ida.
    Ida,
}

/// Where each thing happened, in tiles of `dream(7)`, in the order it is told.
pub const CURVE_BEATS: &[(Beat, i32, i32)] = &[
    (Beat::Lights, 5, 25),
    (Beat::Callum, 21, 27),
    (Beat::Jo, 26, 25),
    (Beat::Window, 29, 26),
    (Beat::Hill, 34, 21),
    (Beat::Kofi, 17, 25),
    (Beat::Ida, 13, 27),
];
