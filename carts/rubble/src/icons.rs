//! Small pictures, 7 by 7, for mods, boons, tools and effects: `#` is bright,
//! `o` is dim, and the colour comes from what is drawn.

use crate::art::Pic;
use crate::sim::*;

pub const SIZE: i32 = 7;

/// Everything that has an icon.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Icon {
    Mod(Mod),
    Boon(Boon),
    Tool(Tool),
    Effect(Effect),
    Potion,
    Stairs,
}

// Seven rows of seven, end to end.
#[rustfmt::skip]
const MOD_ICONS: [&str; MODS.len()] = [
    "...#.....##.....###.#.####.###oo#####oo##..####..", // flaming
    "...#....#.#.#...#o#..###o###..#o#...#.#.#....#...", // frost
    "...#.....##.....###...#####..#o###..#oo##...###..", // venom
    "...###...###...###....#####....##....##....#.....", // storm
    "#o.....##o.....#......##o.....#......##o.....#...", // serrated
    "#..#..#.#.#.#...#o#..###o###..#o#...#.#.#.#..#..#", // blasting
    "....###.....##....#.#...#.....#.....#.....#......", // long
    ".#####.##############ooo#ooo...#......#......#...", // heavy
    "#..#....#..#....#..#....#..#..#..#..#..#..#..#...", // quick
    "##.oo...##.oo...##.oo..##.oo..##.oo.##.oo.##.oo..", // echo
    "oo...oo##...####...####...####...##.##.##...###..", // magnet
    ".#####...#.#....#.#...#...#..#ooo#.#ooooo#.#####.", // caustic
    "#..#..#.#...#....#...#.###.#...#....#...#.#..#..#", // shatter
    "#.....###...##.#####..#o#o#..#####...#.#....###..", // berserk
    ".####..#...##......##...#.##..#..#..#.....#......", // reaper
    "########ooooo#.#ooo#...###.....#......#.....###..", // drinker
    "#..#..##..#..#.#.#.#...###.....#......#......#...", // forked
    "..###...#...#.#..#..##.###.##..#..#.#...#...###..", // keen
    "..####..#..##.....#.#...#..#..#.....#.....#......", // delving
    "..###...#ooo#.#oo#oo##o##oo##oo#oo#.#ooo#...###..", // gilded
];
#[rustfmt::skip]
const BOON_ICONS: [&str; BOONS.len()] = [
    ".##.##.#####################.#####...###.....#...", // vigor
    ".....##....###...###.#.###...###....##....#..#...", // edge
    "....##..o.##..oo####....##...o##.#.o#...#..#.....", // swift
    "...#.....###...##.##..#...#..#####...###.....#...", // leech
    "##...#####.###.#####...#o#...#...#.#..#..##.#.#.#", // breaker
    ".....##...####..###o..###o#..#o##...o##...#......", // feather
    "..###...#...#.#.o#o.##.###.##.o#o.#.#...#...###..", // focus
    "########o###o##oo#oo##oo#oo#.#o#o#...###.....#...", // ward
    ".........###...#o#o#.#o###o#.#o#o#...###.........", // eye
    "#..#..#.#.#.#...###..#######..###...#.#.#.#..#..#", // thorns
    ".#...#.###.##########.#####..#o#o#..#####...###..", // armour
    "...#...#.###.###.#.######.##.#####...###...#...#.", // secondwind
    "#..#....#..#....#..#.ooo#..#..#..#..#..#..#..#...", // dash
    "..###...#...#.########ooooo##oo#oo##ooooo########", // pockets
    ".#.#.#..#.#.#..#####.########o###o#.#####...###..", // gilt
    "..##....####...###...o........##.##.####.####.###", // crusher
    ".##.##.###o#####ooo####ooo##.##o##...###.....#...", // fireheart
    ".#...#..#.#.#..#.#.#..#.#.#..#.#.#..#.#.#..o.o.o.", // streak
    "..###...#####.#.##.###.##.#################.##.#.", // ghost
    ".##.##..##.##..##.##..##.##..##.##.####.######.##", // giant
    ".##.##.###.###.##.##...###...##.##.###.###.##.##.", // luck
    "..###...#####.#.###.##.###.#.##o##...###....#.#..", // blight
    "....##....#..#..##....####..######.######..####..", // sapper
    "...#......#.....###....#o#...#ooo#..#ooo#...###..", // opener
    "#.....#.#...#...#.#..#..#..#.#...#...#.#.....#...", // diver
    ".......###.####o###o##o#.#o##o###o####.###...#...", // scholar
    "....##.##.###.###.#...###......#......#.....###..", // regrowth
    "#.....###...##.##.##...#.#...##.##.##...###.....#", // riposte
];
#[rustfmt::skip]
const TOOL_ICONS: [&str; TOOLS.len()] = [
    "....#.#...#.....###...#o###..#####..#####...###..", // bomb
    ".#.#.#..#.#.#..#####....#......o......#......o...", // grapple
    "..###.....#.....###...#...#.#ooooo##ooooo#.#####.", // oil
    "..###.....#.....###...#.#.#.#.###.##..#..#.#####.", // frost
    "..###....#.#....#.#....#o#....#o#....#o#....###..", // acid
    ".......########o##o##.......#########o##o#.......", // planks
    "##.....###o....###o....####...o###....o###.....##", // drill
    "...#.....#.#...#.o.#.#.ooo.#.#.o.#...#.#.....#...", // blink
    "..###...#...###..#..##.#o#.##..#..###...#...###..", // rift
    "..###....###.....#...#######..###....#.#...##.##.", // decoy
];
#[rustfmt::skip]
const OTHER_ICONS: [&str; 8] = [
    "...#.....##....###.#..#####.##oo##.##oo##..####..", // burn
    ".#.#.#...###..#.#.#.#.##o##.#.#.#.#..###...#.#.#.", // chill
    "..###...#####.#.###.##.###.#.##.##...#.#....###..", // poison
    "....##....##....##....#####....##....##....##....", // shock
    "...#.....###....###...#####..#o###..#oo##...###..", // bleed
    "########o...o##.o.o.##..#..##.o.o.##o...o########", // frozen
    "..###.....#.....#.#...#...#..#ooo#..#ooo#...###..", // potion
    "##.....o#......###.....o#......###.....o#......##", // stairs
];

impl Icon {
    fn rows(self) -> &'static str {
        match self {
            Icon::Mod(m) => MOD_ICONS[m as usize],
            Icon::Boon(b) => BOON_ICONS[b as usize],
            Icon::Tool(t) => TOOL_ICONS[t as usize],
            Icon::Effect(e) => OTHER_ICONS[e as usize],
            Icon::Potion => OTHER_ICONS[6],
            Icon::Stairs => OTHER_ICONS[7],
        }
    }

    /// Where it is in `all`.
    pub fn at(self) -> usize {
        let (m, b, t) = (MODS.len(), BOONS.len(), TOOLS.len());
        match self {
            Icon::Mod(x) => x as usize,
            Icon::Boon(x) => m + x as usize,
            Icon::Tool(x) => m + b + x as usize,
            Icon::Effect(x) => m + b + t + x as usize,
            Icon::Potion => m + b + t + 5,
            Icon::Stairs => m + b + t + 6,
        }
    }

    pub fn color(self) -> u32 {
        match self {
            Icon::Mod(m) => match m {
                Mod::Flaming | Mod::Blasting => 0xFF9040FF,
                Mod::Frost => 0x8CDCFFFF,
                Mod::Venom => 0x8CE060FF,
                Mod::Caustic => 0xC8F060FF,
                Mod::Storm => 0xFFF080FF,
                Mod::Serrated | Mod::Berserk | Mod::Drinker => 0xF0606AFF,
                Mod::Echo | Mod::Shatter => 0xC8A0FFFF,
                Mod::Gilded | Mod::Keen => 0xFFD35AFF,
                Mod::Reaper => 0xC0B0D8FF,
                _ => 0xD8DCE8FF,
            },
            Icon::Boon(b) => rarity_color(b.rank().0),
            Icon::Tool(t) => match t {
                Tool::Bomb => 0xF07850FF,
                Tool::OilFlask => 0xB89A80FF,
                Tool::FrostFlask => 0x8CDCFFFF,
                Tool::AcidVial => 0xB9F25AFF,
                Tool::Planks => 0xC89058FF,
                Tool::Blink | Tool::Rift => 0xC8A0FFFF,
                Tool::Decoy => 0xF0D0A0FF,
                _ => 0xC9D2DEFF,
            },
            Icon::Effect(e) => match e {
                Effect::Burn => 0xFF9040FF,
                Effect::Chill => 0x8CDCFFFF,
                Effect::Poison => 0x8CE060FF,
                Effect::Shock => 0xFFF080FF,
                Effect::Bleed => 0xF0606AFF,
            },
            Icon::Potion => 0xF0606AFF,
            Icon::Stairs => 0x90B0FFFF,
        }
    }
}

pub fn rarity_color(r: Rarity) -> u32 {
    [0xD8D0C0FF, 0x70B8FFFF, 0xD890FFFF][r as usize]
}

/// Every icon as a picture, in the order `Icon::at` gives.
pub fn all() -> Vec<Pic> {
    let effects = [Effect::Burn, Effect::Chill, Effect::Poison, Effect::Shock, Effect::Bleed];
    let list = MODS
        .map(Icon::Mod)
        .into_iter()
        .chain(BOONS.map(Icon::Boon))
        .chain(TOOLS.map(Icon::Tool))
        .chain(effects.map(Icon::Effect))
        .chain([Icon::Potion, Icon::Stairs]);
    list.map(|i| {
        let (c, dim) = (i.color(), (i.color() >> 1 & 0x7F7F7F00) | 255);
        let px = i.rows().bytes().map(|b| match b {
            b'#' => c.swap_bytes(),
            b'o' => dim.swap_bytes(),
            _ => 0,
        });
        Pic { w: SIZE, h: SIZE, px: px.collect() }
    })
    .collect()
}
