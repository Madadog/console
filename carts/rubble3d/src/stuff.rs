//! What the world is made of. The names, colours and strengths are RUBBLE's.

pub type Mat = u8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Empty,
    Solid,
    Powder,
    Liquid,
    Gas,
    /// Seen, but not felt: grass.
    Weed,
}

pub struct Info {
    pub name: &'static str,
    pub kind: Kind,
    /// Weight of a cell. Heavier things sink through lighter liquids.
    pub density: f32,
    /// How strong a blow has to be to break it. 9 never breaks.
    pub hard: u8,
    /// Chance in 256 of catching from a flame next to it, each time it is asked.
    pub burn: u8,
    /// The light it gives off, 0xRRGGBB, or 0.
    pub glow: u32,
    /// What it falls apart into.
    pub debris: Mat,
    /// Solids hold on to others of the same group only. Most are in group 0,
    /// and what stands about loose has a group of its own.
    pub group: u8,
    /// 0xRRGGBB, darkest and brightest shade.
    pub dark: u32,
    pub light: u32,
}

macro_rules! mats {
    ($($name:ident: $kind:ident, $density:expr, $hard:expr, $burn:expr, $glow:expr, $debris:ident, $group:expr, $dark:expr, $light:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u8)]
        enum Id { $($name),* }
        $(pub const $name: Mat = Id::$name as Mat;)*
        pub static INFO: &[Info] = &[$(Info {
            name: stringify!($name), kind: Kind::$kind, density: $density, hard: $hard, burn: $burn,
            glow: $glow, debris: $debris, group: $group, dark: $dark, light: $light,
        }),*];
    };
}

mats! {
    //        kind   density hard burn glow      debris  group dark      light
    AIR:      Empty,  0.0,   0,   0,   0,        AIR,    0, 0x000000, 0x000000;
    ROCK:     Solid,  2.4,   3,   0,   0,        GRAVEL, 0, 0x3E3A4C, 0x726E84;
    BRICK:    Solid,  2.4,   3,   0,   0,        GRAVEL, 0, 0x463E50, 0x948698;
    STONE:    Solid,  2.6,   3,   0,   0,        GRAVEL, 0, 0x5C5F6E, 0xABAEB8;
    FLAG:     Solid,  2.6,   3,   0,   0,        GRAVEL, 0, 0x4E4A58, 0x8E8A98;
    MOSS:     Solid,  1.6,   2,  12,   0,        LOAM,   0, 0x2C5236, 0x66A050;
    DIRT:     Solid,  1.7,   1,   0,   0,        LOAM,   0, 0x43301F, 0x8E6844;
    WOOD:     Solid,  0.7,   2,  40,   0,        SPLINT, 0, 0x5A3A24, 0xB07C4A;
    BEAM:     Solid,  0.7,   2,  40,   0,        SPLINT, 0, 0x442C1E, 0x8A5C38;
    CHAIN:    Solid,  3.0,   2,   0,   0,        AIR,    0, 0x3B4048, 0x9CA7B3;
    IRON:     Solid,  4.0,   4,   0,   0,        AIR,    0, 0x3E444E, 0x8E99A8;
    CLAY:     Solid,  1.6,   1,   0,   0,        SAND,   0, 0x7A3F2B, 0xC97B4E;
    BONE:     Solid,  1.3,   1,   0,   0,        ASH,    0, 0x8C8571, 0xEAE3CC;
    FLESH:    Solid,  1.1,   1,   8,   0,        BLOOD,  0, 0x5A1F2C, 0xB04A4E;
    SLIME:    Solid,  1.0,   1,   0,   0,        ACID,   0, 0x2F7A3A, 0x8BE06A;
    CRYSTAL:  Solid,  2.2,   2,   0,   0x6FB8FF, AIR,    0, 0x4A8FE0, 0xC8F4FF;
    OBSIDIAN: Solid,  3.2,   4,   0,   0,        GRAVEL, 0, 0x181226, 0x4E4070;
    BASALT:   Solid,  2.8,   3,   0,   0,        GRAVEL, 0, 0x28262E, 0x5E5868;
    MARBLE:   Solid,  2.6,   3,   0,   0,        GRAVEL, 0, 0x9A94A4, 0xE8E4EC;
    COPPER:   Solid,  4.0,   3,   0,   0,        AIR,    0, 0x7A4A20, 0xE0A458;
    SANDROCK: Solid,  2.2,   3,   0,   0,        SAND,   0, 0xA87E40, 0xE6CA8C;
    ORE:      Solid,  3.0,   3,   0,   0,        GRAVEL, 0, 0x4A3A2A, 0xF2C24A;
    GOLD:     Solid,  5.0,   3,   0,   0,        AIR,    0, 0xB07818, 0xFFE070;
    // What the killed turn to for whoever has the golden touch.
    GILT:     Solid,  3.0,   1,   0,   0,        AIR,    0, 0xB07818, 0xFFE070;
    GLASS:    Solid,  2.0,   1,   0,   0,        SAND,   0, 0x6FA8B8, 0xD8FFFA;
    ICE:      Solid,  0.72,  2,   0,   0,        SNOW,   0, 0x5E93C4, 0xD8F4FF;
    FIRN:     Solid,  0.5,   1,   0,   0,        SNOW,   0, 0x9CB8D4, 0xF0F8FF;
    VINE:     Solid,  0.4,   1,  90,   0,        AIR,    0, 0x1F4A26, 0x5FA83E;
    FUNGUS:   Solid,  0.8,   1,  20,   0,        AIR,    0, 0x6A3A74, 0xD28CC8;
    GLOWCAP:  Solid,  0.8,   1,  20,   0x58E0B0, AIR,    0, 0x3CA088, 0xB0FFE0;
    // What the open country is made of, and what people build of it.
    TURF:     Solid,  1.6,   1,   0,   0,        LOAM,   0, 0x3A6A2A, 0x86B84C;
    LEAF:     Solid,  0.3,   1,  70,   0,        AIR,    0, 0x24562A, 0x6CA440;
    PINE:     Solid,  0.3,   1,  70,   0,        AIR,    0, 0x1C4438, 0x4E8A5C;
    TRUNK:    Solid,  0.7,   2,  30,   0,        SPLINT, 0, 0x3E2C22, 0x80603F;
    THATCH:   Solid,  0.4,   1,  90,   0,        SPLINT, 0, 0x7A5C2C, 0xCFA85A;
    DAUB:     Solid,  1.4,   2,   0,   0,        SAND,   0, 0xA8987C, 0xE6DCC2;
    CLOTH:    Solid,  0.2,   1, 120,   0,        AIR,    0, 0x7A1E2A, 0xC24040;
    TORCH:    Solid,  0.6,   1,   0,   0xFFA850, AIR,    0, 0xFFA030, 0xFFF0A0;
    EMBER:    Solid,  0.6,   0,   0,   0xFF7020, ASH,    0, 0xB0380F, 0xFFC04A;
    // Shuts the way down until whoever guards it is dead.
    SEAL:     Solid,  5.0,   9,   0,   0xB050FF, AIR,    0, 0x5A2A8A, 0xC890FF;
    BEDROCK:  Solid,  5.0,   9,   0,   0,        AIR,    0, 0x1A1824, 0x2A2736;
    // What stands about on its own.
    CRATE:    Solid,  0.6,   2,  40,   0,        SPLINT, 1, 0x6E4A2A, 0xC89458;
    BOX:      Solid,  0.6,   2,  40,   0,        SPLINT, 2, 0x5E4028, 0xB48450;
    KEG:      Solid,  1.0,   1, 200,   0,        AIR,    3, 0x7A2018, 0xD85038;
    BARREL:   Solid,  0.8,   1,  40,   0,        OIL,    4, 0x3E3228, 0x84705A;
    BOULDER:  Solid,  2.6,   3,   0,   0,        GRAVEL, 5, 0x5E5A66, 0xA8A4AE;
    SHELF:    Solid,  0.6,   2,  60,   0,        SPLINT, 6, 0x4A2E1C, 0x98683C;
    POT:      Solid,  1.6,   1,   0,   0,        SAND,   7, 0x8A4A30, 0xD88A5C;
    BLOCK:    Solid,  3.4,   4,   0,   0,        AIR,    8, 0x40444E, 0x88909C;
    // What pours.
    SAND:     Powder, 1.6,   0,   0,   0,        SAND,   0, 0xB58A4A, 0xEBCB82;
    GRAVEL:   Powder, 2.0,   0,   0,   0,        GRAVEL, 0, 0x504E5A, 0x94929E;
    LOAM:     Powder, 1.4,   0,   0,   0,        LOAM,   0, 0x3E2C20, 0x7C5A3C;
    ASH:      Powder, 0.6,   0,   0,   0,        ASH,    0, 0x3A3638, 0x6B6668;
    SPLINT:   Powder, 0.5,   0,  60,   0,        SPLINT, 0, 0x5E3E26, 0xB3814F;
    SNOW:     Powder, 0.5,   0,   0,   0,        SNOW,   0, 0xA8C4DC, 0xF6FCFF;
    NITRE:    Powder, 1.4,   0, 235,   0,        NITRE,  0, 0x2A2A2E, 0x76767C;
    WATER:    Liquid, 1.0,   0,   0,   0,        WATER,  0, 0x2A62B8, 0x4E90E0;
    OIL:      Liquid, 0.8,   0, 150,   0,        OIL,    0, 0x1E1A20, 0x3A3038;
    BLOOD:    Liquid, 1.05,  0,   0,   0,        BLOOD,  0, 0x6E1220, 0x9E1F2C;
    ACID:     Liquid, 1.1,   0,   0,   0x90E040, ACID,   0, 0x59B82C, 0xB9F25A;
    // Slow to run, and to wade through.
    QUICKSAND: Liquid, 1.5,  0,   0,   0,        SAND,   0, 0x8A6A3C, 0xC29A5E;
    LAVA:     Liquid, 2.5,   0,   0,   0xFF6418, LAVA,   0, 0xD6420E, 0xFFB02E;
    // What stands in the way of nothing and nobody.
    GRASS:    Weed,   0.0,   0,  60,   0,        AIR,    0, 0x3E7A2C, 0x94C850;
    REED:     Weed,   0.0,   0,  60,   0,        AIR,    0, 0x6A6A34, 0xB0A860;
    PETAL:    Weed,   0.0,   0,  60,   0,        AIR,    0, 0xC84868, 0xFFD0E0;
    FIRE:     Gas,    0.0,   0,   0,   0,        AIR,    0, 0xF0561A, 0xFFE27A;
    SMOKE:    Gas,    0.0,   0,   0,   0,        AIR,    0, 0x2A272C, 0x4A464C;
    STEAM:    Gas,    0.0,   0,   0,   0,        AIR,    0, 0x8C98A8, 0xC2CCD8;
    // Stays where it is until something lights it.
    METHANE:  Gas,    0.0,   0, 255,   0,        AIR,    0, 0x4E6A3A, 0x86A85A;
}

pub const KINDS: usize = METHANE as usize + 1;

pub fn info(m: Mat) -> &'static Info {
    &INFO[m as usize]
}

/// Facts for the inner loops, one look-up each.
pub const F_SOLID: u8 = 1;
/// Air or a gas.
pub const F_OPEN: u8 = 2;
pub const F_LIQUID: u8 = 4;
pub const F_POWDER: u8 = 8;
/// Has a rule of its own.
pub const F_ACTIVE: u8 = 16;
pub const F_GAS: u8 = 32;
/// One can see through to what is behind.
pub const F_CLEAR: u8 = 64;

pub static FACTS: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < INFO.len() {
        t[i] = match INFO[i].kind {
            Kind::Empty => F_OPEN | F_CLEAR,
            Kind::Solid => F_SOLID,
            Kind::Powder => F_POWDER | F_ACTIVE,
            Kind::Liquid => F_LIQUID | F_ACTIVE,
            Kind::Weed => F_OPEN | F_CLEAR,
            Kind::Gas => F_OPEN | F_GAS | F_ACTIVE | F_CLEAR,
        };
        i += 1;
    }
    t[EMBER as usize] |= F_ACTIVE;
    t[WATER as usize] |= F_CLEAR;
    t[GLASS as usize] |= F_CLEAR;
    t
};

pub fn is(m: Mat, fact: u8) -> bool {
    FACTS[m as usize] & fact != 0
}
/// Whether one bumps into it: walls, and what is heaped up.
pub fn firm(m: Mat) -> bool {
    is(m, F_SOLID | F_POWDER)
}

/// Grass and flowers.
pub fn weed(m: Mat) -> bool {
    matches!(m, GRASS | REED | PETAL)
}

/// What a blade goes through in a clean line.
pub fn sliced(m: Mat) -> bool {
    matches!(m, WOOD | LEAF | PINE | TRUNK | THATCH | BEAM | CHAIN | BONE | FLESH | SLIME | VINE | FUNGUS | GLOWCAP | CLOTH | CRATE | BOX | BARREL | SHELF | KEG | TORCH)
}

/// Goes up in one flame, and leaves nothing.
pub fn flimsy(m: Mat) -> bool {
    matches!(m, OIL | VINE | GRASS | REED | PETAL | LEAF | PINE | THATCH | CLOTH | SPLINT | NITRE | METHANE)
}
