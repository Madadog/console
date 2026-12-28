//! What cells are made of.

pub const AIR: u8 = 0;
/// Holds everything up, and nothing breaks it.
pub const BEDROCK: u8 = 1;
pub const STONE: u8 = 2;
pub const BRICK: u8 = 3;
pub const DIRT: u8 = 4;
pub const SANDSTONE: u8 = 5;
pub const WOOD: u8 = 6;
pub const BONE: u8 = 7;
pub const ICE: u8 = 8;
pub const CRYSTAL: u8 = 9;
pub const IRON: u8 = 10;
pub const OBSIDIAN: u8 = 11;
pub const FUNGUS: u8 = 12;
pub const MOSS: u8 = 13;
/// Coins come out of it.
pub const ORE: u8 = 14;
/// Goes off when it is hit or burns.
pub const KEG: u8 = 15;
pub const LAMP: u8 = 16;

pub const SAND: u8 = 17;
pub const RUBBLE: u8 = 18;
pub const SNOW: u8 = 19;
pub const ASH: u8 = 20;

pub const WATER: u8 = 21;
pub const LAVA: u8 = 22;
pub const OIL: u8 = 23;

pub const FIRE: u8 = 24;
pub const STEAM: u8 = 25;
/// Spores: they hang about until a flame reaches them.
pub const GAS: u8 = 26;

pub const KINDS: usize = 27;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Air,
    Solid,
    Powder,
    Liquid,
    Gas,
}

pub struct Stuff {
    pub name: &'static str,
    pub state: State,
    pub rgb: u32,
    /// How hard a blow has to be to break it. Heavier liquids and powders sink
    /// through lighter ones.
    pub hard: f32,
    pub weight: f32,
    /// The chance per step that a flame next to it sets it alight.
    pub burns: f32,
    /// What is left of it when it is broken small.
    pub crumbs: u8,
    /// Breaks apart when it lands hard.
    pub brittle: bool,
}

const fn s(name: &'static str, state: State, rgb: u32, hard: f32, weight: f32, burns: f32, crumbs: u8, brittle: bool) -> Stuff {
    Stuff { name, state, rgb, hard, weight, burns, crumbs, brittle }
}

pub static STUFF: [Stuff; KINDS] = {
    use State::*;
    [
        s("air", Air, 0, 0.0, 0.0, 0.0, AIR, false),
        s("bedrock", Solid, 0x2A2A34, 1e9, 3.0, 0.0, AIR, false),
        s("stone", Solid, 0x7A7C88, 2.0, 2.4, 0.0, RUBBLE, false),
        s("brick", Solid, 0x9A5B48, 1.6, 2.0, 0.0, RUBBLE, true),
        s("dirt", Solid, 0x6B5036, 0.8, 1.5, 0.0, RUBBLE, false),
        s("sandstone", Solid, 0xC9A468, 1.2, 1.9, 0.0, SAND, true),
        s("wood", Solid, 0x8E6034, 0.8, 0.8, 0.022, AIR, false),
        s("bone", Solid, 0xD8CDB4, 0.7, 1.0, 0.0, AIR, true),
        s("ice", Solid, 0x9FD4F2, 0.9, 0.9, 0.0, SNOW, true),
        s("crystal", Solid, 0xA888F0, 1.4, 1.8, 0.0, AIR, true),
        s("iron", Solid, 0x5C6470, 4.0, 4.5, 0.0, AIR, false),
        s("obsidian", Solid, 0x3A2C50, 2.8, 2.7, 0.0, RUBBLE, true),
        s("fungus", Solid, 0xC04E78, 0.4, 0.6, 0.014, AIR, false),
        s("moss", Solid, 0x4E7A46, 0.8, 1.3, 0.002, RUBBLE, false),
        s("ore", Solid, 0xE8B83C, 1.6, 3.5, 0.0, RUBBLE, false),
        s("keg", Solid, 0xD03C28, 0.3, 1.0, 0.2, AIR, false),
        s("lamp", Solid, 0xFFD890, 0.4, 0.8, 0.0, AIR, true),
        s("sand", Powder, 0xDDBB78, 0.2, 1.6, 0.0, SAND, false),
        s("rubble", Powder, 0x77706A, 0.2, 2.0, 0.0, RUBBLE, false),
        s("snow", Powder, 0xE6F0FA, 0.1, 0.5, 0.0, SNOW, false),
        s("ash", Powder, 0x4A464A, 0.1, 0.6, 0.0, ASH, false),
        s("water", Liquid, 0x3C78C8, 0.0, 1.0, 0.0, AIR, false),
        s("lava", Liquid, 0xFF6A18, 0.0, 2.2, 0.0, AIR, false),
        s("oil", Liquid, 0x3A2A1C, 0.0, 0.8, 0.25, AIR, false),
        s("fire", Gas, 0xFFA030, 0.0, 0.0, 0.0, AIR, false),
        s("steam", Gas, 0xC8D4DC, 0.0, 0.0, 0.0, AIR, false),
        s("spores", Gas, 0x9AE05C, 0.0, 0.0, 1.0, AIR, false),
    ]
};

pub fn of(m: u8) -> &'static Stuff {
    &STUFF[m as usize]
}

/// The kinds are in order of their state, so these are quick.
pub fn solid(m: u8) -> bool {
    m >= BEDROCK && m <= LAMP
}
pub fn powder(m: u8) -> bool {
    m >= SAND && m <= ASH
}
pub fn liquid(m: u8) -> bool {
    m >= WATER && m <= OIL
}
/// Air, or as good as.
pub fn thin(m: u8) -> bool {
    m == AIR || m >= FIRE
}
/// What one can stand on and bumps into.
pub fn firm(m: u8) -> bool {
    m >= BEDROCK && m <= ASH
}
