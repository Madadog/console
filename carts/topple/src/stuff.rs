//! What things are made of.

pub const AIR: u8 = 0;
/// The heart of the island, which nothing breaks.
pub const HEART: u8 = 1;
pub const ROCK: u8 = 2;
pub const DIRT: u8 = 3;
pub const GRASS: u8 = 4;
pub const STONE: u8 = 5;
pub const SAND: u8 = 6;
pub const BRICK: u8 = 7;
pub const MARBLE: u8 = 8;
pub const BASALT: u8 = 9;
pub const PLANK: u8 = 10;
pub const BEAM: u8 = 11;
pub const FLAG: u8 = 12;
pub const ROOF: u8 = 13;
pub const IRON: u8 = 14;
pub const GLASS: u8 = 15;
pub const SHELF: u8 = 16;
pub const CRATE: u8 = 17;
/// Goes off when it breaks.
pub const POWDER: u8 = 18;
pub const LAMP: u8 = 19;
pub const GOLD: u8 = 20;
pub const LEAF: u8 = 21;
pub const LOG: u8 = 22;
pub const CLOTH: u8 = 23;
/// What the player shores things up with.
pub const PROP: u8 = 24;
pub const RUBBLE: u8 = 25;
pub const KINDS: usize = 26;

/// Pictures in the atlas, 16 to a row.
pub type Tile = u8;

pub struct Stuff {
    pub name: &'static str,
    /// The blow it takes to break it.
    pub hard: f32,
    pub weight: f32,
    /// How much weight a cell of it bears, beside the others.
    pub bears: f32,
    /// How many cells it reaches out sideways from what holds it.
    pub reach: f32,
    pub burns: bool,
    /// For crumbs and dust.
    pub rgb: u32,
    /// The pictures on its top, sides and bottom.
    pub tiles: [Tile; 3],
}

const fn s(name: &'static str, hard: f32, weight: f32, bears: f32, reach: f32, burns: bool, rgb: u32, tiles: [Tile; 3]) -> Stuff {
    Stuff { name, hard, weight, bears, reach, burns, rgb, tiles }
}

pub static STUFF: [Stuff; KINDS] = [
    s("AIR", 0.0, 0.0, 0.0, 1.0, false, 0, [0, 0, 0]),
    s("HEARTSTONE", 1e9, 3.0, 9.0, 99.0, false, 0x7060A0, [1, 1, 1]),
    s("ROCK", 34.0, 1.0, 1.4, 6.0, false, 0x8A8078, [2, 2, 2]),
    s("EARTH", 14.0, 0.8, 0.8, 4.0, false, 0x7A5A3C, [3, 3, 3]),
    s("TURF", 14.0, 0.8, 0.8, 8.0, false, 0x6A9A48, [4, 5, 3]),
    s("STONE", 30.0, 1.0, 1.0, 6.0, false, 0xA8A49C, [6, 7, 6]),
    s("SANDSTONE", 26.0, 0.95, 0.95, 6.0, false, 0xD8B880, [8, 9, 8]),
    s("BRICK", 28.0, 0.95, 1.0, 6.0, false, 0xB06048, [10, 11, 10]),
    s("MARBLE", 32.0, 1.1, 1.1, 6.0, false, 0xE4E0E4, [12, 13, 12]),
    s("BASALT", 36.0, 1.2, 1.2, 6.0, false, 0x585868, [14, 15, 14]),
    s("BOARDS", 13.0, 0.45, 0.5, 9.0, true, 0xB08050, [16, 17, 16]),
    s("TIMBER", 22.0, 0.55, 1.1, 12.0, true, 0x8A5C34, [18, 19, 18]),
    s("FLAGSTONE", 24.0, 0.9, 1.0, 8.0, false, 0xB4ACA0, [20, 7, 20]),
    s("SLATE", 14.0, 0.5, 0.6, 12.0, false, 0x506888, [21, 21, 16]),
    s("IRON", 60.0, 1.6, 3.0, 12.0, false, 0x9098A0, [22, 22, 22]),
    s("GLASS", 3.0, 0.3, 0.2, 5.0, false, 0xB0E0F0, [23, 23, 23]),
    s("BOOKS", 9.0, 0.5, 0.4, 3.0, true, 0xA07050, [17, 24, 16]),
    s("A CRATE", 9.0, 0.4, 0.4, 2.0, true, 0xC09058, [25, 25, 25]),
    s("POWDER", 8.0, 0.6, 0.4, 2.0, true, 0xC04030, [27, 26, 27]),
    s("A LAMP", 6.0, 0.3, 0.4, 3.0, false, 0xFFE0A0, [28, 28, 28]),
    s("GOLD", 24.0, 2.0, 1.0, 4.0, false, 0xFFD050, [29, 29, 29]),
    s("LEAVES", 3.0, 0.1, 0.2, 5.0, true, 0x508838, [30, 30, 30]),
    s("A TRUNK", 18.0, 0.6, 1.0, 5.0, true, 0x70502C, [18, 31, 18]),
    s("CLOTH", 3.0, 0.1, 0.1, 7.0, true, 0xB03848, [32, 32, 32]),
    s("A PROP", 30.0, 0.5, 4.0, 9.0, true, 0xE0B060, [34, 33, 34]),
    s("RUBBLE", 12.0, 0.8, 0.7, 2.0, false, 0x908880, [35, 35, 35]),
];

pub fn of(m: u8) -> &'static Stuff {
    &STUFF[m as usize]
}
