//! The falling-sand grid: one material per pixel, simulated by rules that only
//! look at a cell's neighbours.
//!
//! The grid holds a square window of the world, `n` cells wide: `N`, or `RING`
//! when several people play. Cells are stored at their world position modulo `n`, so the window can slide along with the player
//! without moving anything: chunks that fall off one side are saved and their
//! slots reused for the ones that come in on the other.

/// Cells along each side of the loaded window, for one player.
pub const N: i32 = 512;
/// The same for several, and what there is room for.
pub const RING: i32 = 1024;
/// Cells along each side of a chunk.
pub const CHUNK: i32 = 64;
/// Chunks along each side of the widest window.
pub const SLOTS: i32 = RING / CHUNK;
/// Colliders are built per tile of this size.
pub const TILE: i32 = 32;
/// Tiles along each side of the widest window.
pub const TILES: i32 = RING / TILE;
/// Light and shadow are counted per block of this size.
pub const BLOCK: i32 = 8;
/// Blocks along each side of the widest window.
pub const BLOCKS: i32 = RING / BLOCK;
const AREA: usize = (RING * RING) as usize;
/// Rules reach at most this far, so cells this close to the window's edge rest.
const EDGE: i32 = 9;

pub type Mat = u8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Empty,
    Solid,
    Powder,
    Liquid,
    Gas,
    /// A cell covered by a rigid body; its low byte is the body's slot.
    Body,
}

pub struct Info {
    pub name: &'static str,
    pub kind: Kind,
    /// Weight per cell. Heavier liquids sink through lighter ones.
    pub density: f32,
    /// How strong a blow has to be to break it. 9 never breaks.
    pub hard: u8,
    /// Chance in 256, per tick, of catching from a flame next to it.
    pub burn: u8,
    /// Light given off.
    pub glow: u8,
    /// What it falls apart into.
    pub debris: Mat,
    /// 0xRRGGBB, darkest and brightest shade.
    pub dark: u32,
    pub light: u32,
}

macro_rules! mats {
    ($($name:ident: $kind:ident, $density:expr, $hard:expr, $burn:expr, $glow:expr, $debris:ident, $dark:expr, $light:expr;)*) => {
        #[allow(non_camel_case_types, clippy::upper_case_acronyms)]
        #[repr(u8)]
        enum Id { $($name),* }
        $(pub const $name: Mat = Id::$name as Mat;)*
        pub const INFO: &[Info] = &[$(Info {
            name: stringify!($name), kind: Kind::$kind, density: $density, hard: $hard, burn: $burn,
            glow: $glow, debris: $debris, dark: $dark, light: $light,
        }),*];
    };
}

mats! {
    //        kind   density hard burn glow debris  dark      light
    EMPTY:    Empty,  0.0,   0,   0,   0,  EMPTY,  0x000000, 0x000000;
    ROCK:     Solid,  2.4,   3,   0,   0,  GRAVEL, 0x2B2836, 0x575468;
    BRICK:    Solid,  2.4,   3,   0,   0,  GRAVEL, 0x2F2A38, 0x7E7288;
    STONE:    Solid,  2.6,   3,   0,   0,  GRAVEL, 0x4C4F5E, 0xA3A6B0;
    MOSS:     Solid,  1.6,   2,  20,   0,  ASH,    0x24452F, 0x5E9A4A;
    WOOD:     Solid,  0.7,   2,  20,   0,  SPLINT, 0x4F3220, 0xA87445;
    BEAM:     Solid,  0.7,   1,  26,   0,  SPLINT, 0x3E281C, 0x8A5C38;
    CHAIN:    Solid,  3.0,   1,   0,   0,  EMPTY,  0x3B4048, 0x8C97A3;
    GRATE:    Solid,  3.0,   9,   0,   0,  EMPTY,  0x30363F, 0x76828F;
    IRON:     Solid,  4.0,   4,   0,   0,  EMPTY,  0x353B45, 0x8792A0;
    CLAY:     Solid,  1.6,   1,   0,   0,  SAND,   0x7A3F2B, 0xC97B4E;
    BONE:     Solid,  1.3,   1,   0,   0,  ASH,    0x8C8571, 0xEAE3CC;
    FLESH:    Solid,  1.1,   1,   0,   0,  BLOOD,  0x5A1F2C, 0xB04A4E;
    SLIME:    Solid,  1.0,   1,   0,   0,  ACID,   0x2F7A3A, 0x8BE06A;
    CRYSTAL:  Solid,  2.2,   2,   0,   3,  EMPTY,  0x3A6FC0, 0xBDF2FF;
    KEG:      Solid,  1.0,   1,   0,   0,  EMPTY,  0x6A1E1E, 0xD0503A;
    EMBER:    Solid,  0.6,   0,   0,   5,  ASH,    0xB0380F, 0xFFC04A;
    BEDROCK:  Solid,  5.0,   9,   0,   0,  EMPTY,  0x14121B, 0x201D2A;
    SAND:     Powder, 1.6,   0,   0,   0,  SAND,   0xB58A4A, 0xEBCB82;
    GRAVEL:   Powder, 2.0,   0,   0,   0,  GRAVEL, 0x45434F, 0x8B8998;
    ASH:      Powder, 0.6,   0,   0,   0,  ASH,    0x3A3638, 0x6B6668;
    SPLINT:   Powder, 0.5,   0,  30,   0,  SPLINT, 0x5E3E26, 0xB3814F;
    COIN:     Powder, 3.0,   0,   0,   1,  COIN,   0xC98A1C, 0xFFE98A;
    WATER:    Liquid, 1.0,   0,   0,   0,  WATER,  0x2A62B8, 0x3E80D8;
    OIL:      Liquid, 0.8,   0,  60,   0,  OIL,    0x1E1A20, 0x3A3038;
    BLOOD:    Liquid, 1.05,  0,   0,   0,  BLOOD,  0x6E1220, 0x9E1F2C;
    ACID:     Liquid, 1.1,   0,   0,   2,  ACID,   0x59B82C, 0xB9F25A;
    LAVA:     Liquid, 2.5,   0,   0,   9,  LAVA,   0xD6420E, 0xFFB02E;
    FIRE:     Gas,    0.0,   0,   0,   7,  EMPTY,  0xF0561A, 0xFFE27A;
    SMOKE:    Gas,    0.0,   0,   0,   0,  EMPTY,  0x2A272C, 0x4A464C;
    STEAM:    Gas,    0.0,   0,   0,   0,  EMPTY,  0x8C98A8, 0xC2CCD8;
    ICE:      Solid,  0.72,  2,   0,   0,  SNOW,   0x5E93C4, 0xD8F4FF;
    WEB:      Solid,  0.1,   0,  160,  0,  EMPTY,  0x8C8C9C, 0xE4E4F0;
    VINE:     Solid,  0.4,   1,  40,   0,  EMPTY,  0x1F4A26, 0x5FA83E;
    FUNGUS:   Solid,  0.8,   1,  14,   0,  SPORE,  0x5A2F63, 0xC27BB8;
    GLASS:    Solid,  2.0,   1,   0,   0,  SAND,   0x6FA8A8, 0xD8FFFA;
    ORE:      Solid,  3.0,   3,   0,   1,  COIN,   0x4A3A2A, 0xF2C24A;
    OBSIDIAN: Solid,  3.2,   4,   0,   0,  GRAVEL, 0x140F1E, 0x4A3D66;
    SNOW:     Powder, 0.5,   0,   0,   0,  SNOW,   0xA8C4DC, 0xF6FCFF;
    NITRE:    Powder, 1.4,   0,  110,  0,  NITRE,  0x2A2A2E, 0x76767C;
    SPORE:    Gas,    0.0,   0,   0,   0,  EMPTY,  0x7A4A86, 0xC58AD0;
    METHANE:  Gas,    0.0,   0,  250,  0,  EMPTY,  0x4E6A3A, 0x86A85A;
    BRASS:    Solid,  3.6,   4,   0,   0,  EMPTY,  0x4E3A1C, 0xD8B25C;
    COPPER:   Solid,  3.4,   3,   0,   0,  EMPTY,  0x5E2C1C, 0xE8935E;
    BELT_L:   Solid,  3.0,   4,   0,   0,  EMPTY,  0x26242C, 0x5C5A66;
    BELT_R:   Solid,  3.0,   4,   0,   0,  EMPTY,  0x26242C, 0x5C5A66;
    SANDSTONE: Solid, 2.0,   2,   0,   0,  SAND,   0x6E5232, 0xDCB880;
    QUICKSAND: Liquid, 1.5,  0,   0,   0,  QUICKSAND, 0x8A6A3C, 0xC29A5E;
    LINEN:    Solid,  0.5,   1,   90,  0,  ASH,    0x8A7E62, 0xDED0AA;
    PILLAR:   Solid,  2.0,   2,   0,   0,  SAND,   0x543C22, 0xC49A60;
    BODY:     Body,   0.0,   9,   0,   0,  EMPTY,  0x000000, 0x000000;
    // The open country. What is shown as debris of leaves and grass only flies.
    TURF:     Solid,  1.6,   1,   1,   0,  LOAM,   0x3E3F28, 0x86C24C;
    DIRT:     Solid,  1.7,   1,   0,   0,  LOAM,   0x33241C, 0x8E6844;
    LOAM:     Powder, 1.4,   0,   0,   0,  LOAM,   0x3E2C20, 0x7C5A3C;
    GRASS:    Solid,  0.2,   0,   90,  0,  GRASS,  0x3C4A2A, 0xB4D85A;
    PETAL:    Solid,  0.1,   0,   90,  0,  PETAL,  0xD8486A, 0xFFE88A;
    LEAF:     Solid,  0.15,  0,   34,  0,  LEAF,   0x15301F, 0x8CC64A;
    TRUNK:    Solid,  0.7,   2,   14,  0,  SPLINT, 0x2A1D18, 0x8A6444;
    FIRN:     Solid,  0.6,   1,   0,   0,  SNOW,   0x93B2D0, 0xF2FAFF;
    BASALT:   Solid,  2.8,   3,   0,   0,  GRAVEL, 0x1C1A22, 0x625C6C;
    THATCH:   Solid,  0.3,   1,   70,  0,  SPLINT, 0x6A4E24, 0xDCBA64;
    DAUB:     Solid,  1.6,   2,   0,   0,  SAND,   0x8E7F64, 0xE6DABA;
    RIB:      Solid,  1.0,   1,   0,   0,  ASH,    0x8C8571, 0xDCD4BC;
    STRAW:    Solid,  0.2,   0,   90,  0,  STRAW,  0x7C5C26, 0xEAD07A;
    SIGN:     Solid,  0.7,   1,  26,   0,  SPLINT, 0x4F3220, 0xA87445;
    // Floors to come up through: of what a dungeon is built of, but no more in
    // the way than a beam is. See `deck`.
    DECK_ROCK: Solid, 2.4,   3,   0,   0,  GRAVEL, 0x2B2836, 0x575468;
    DECK_STONE: Solid, 2.6,   3,   0,   0,  GRAVEL, 0x4C4F5E, 0xA3A6B0;
    DECK_MOSS: Solid, 1.6,   2,  20,   0,  ASH,    0x24452F, 0x5E9A4A;
    DECK_ICE: Solid, 0.72,  2,   0,   0,  SNOW,   0x5E93C4, 0xD8F4FF;
    DECK_FIRN: Solid, 0.6,   1,   0,   0,  SNOW,   0x93B2D0, 0xF2FAFF;
    DECK_IRON: Solid, 4.0,   4,   0,   0,  EMPTY,  0x353B45, 0x8792A0;
    DECK_BRASS: Solid, 3.6,   4,   0,   0,  EMPTY,  0x4E3A1C, 0xD8B25C;
    DECK_SANDSTONE: Solid, 2.0,   2,   0,   0,  SAND,   0x6E5232, 0xDCB880;
    DECK_BASALT: Solid, 2.8,   3,   0,   0,  GRAVEL, 0x1C1A22, 0x625C6C;
    // Wood that came to rest where it fell.
    LUMBER:   Solid,  0.7,   2,  20,   0,  SPLINT, 0x4F3220, 0xA87445;
}

pub fn info(m: Mat) -> &'static Info {
    &INFO[m as usize]
}

/// Solids an actor walks through and up into. Most can be stood on, but see
/// `Grid::carries`.
pub const fn is_platform(m: Mat) -> bool {
    matches!(m, BEAM | CHAIN | GRATE | WEB | VINE | PILLAR) || is_deck(m) || is_plant(m)
}

/// Floors to come up through, and wood that lies about.
pub const fn is_deck(m: Mat) -> bool {
    m >= DECK_ROCK && m <= LUMBER
}

/// What a floor of `m` is made of where one can come up through it. What there
/// is no such floor of stays as it is.
pub const fn deck(m: Mat) -> Mat {
    match m {
        ROCK => DECK_ROCK,
        STONE => DECK_STONE,
        MOSS => DECK_MOSS,
        ICE => DECK_ICE,
        FIRN => DECK_FIRN,
        IRON => DECK_IRON,
        BRASS => DECK_BRASS,
        SANDSTONE => DECK_SANDSTONE,
        BASALT => DECK_BASALT,
        WOOD => LUMBER,
        _ => m,
    }
}

/// The other way round: what a deck looks like, and does.
pub const fn undecked(m: Mat) -> Mat {
    match m {
        DECK_ROCK => ROCK,
        DECK_STONE => STONE,
        DECK_MOSS => MOSS,
        DECK_ICE => ICE,
        DECK_FIRN => FIRN,
        DECK_IRON => IRON,
        DECK_BRASS => BRASS,
        DECK_SANDSTONE => SANDSTONE,
        DECK_BASALT => BASALT,
        LUMBER => WOOD,
        _ => m,
    }
}

/// What floats, burns and splinters.
pub const fn is_wooden(m: Mat) -> bool {
    matches!(m, WOOD | BEAM | LUMBER | TRUNK | THATCH | SIGN)
}

/// What stands about under the sky in nobody's way: one walks past a tree, a
/// sign or the ribs of something huge, not into them. Nobody stands on them
/// either.
pub const fn is_plant(m: Mat) -> bool {
    matches!(m, TRUNK | RIB | SIGN) || is_flimsy(m)
}

/// Leaves, blades of grass and straw: they tear, and go up in one flame.
pub const fn is_flimsy(m: Mat) -> bool {
    matches!(m, LEAF | GRASS | PETAL | STRAW)
}

/// Ice and packed snow, which flames turn to water.
const fn is_frozen(m: Mat) -> bool {
    matches!(m, ICE | FIRN | DECK_ICE | DECK_FIRN)
}

/// Whether a shock runs through it.
pub fn conducts(m: Mat) -> bool {
    matches!(m, WATER | BLOOD | ACID) || is_metal(m)
}

/// Metal that carries a shock.
pub const fn is_metal(m: Mat) -> bool {
    matches!(m, COPPER | BRASS | DECK_BRASS)
}

/// Metal cells that one shock runs through: rails and plates go on for longer
/// than any pool, and it has to come to an end somewhere.
const METAL: usize = 1400;

/// Which way a belt runs: 1 or -1, or 0 for whatever is no belt.
pub const fn belt(m: Mat) -> i32 {
    (m == BELT_R) as i32 - (m == BELT_L) as i32
}

/// Cells of a heap that a belt takes along, from the belt up.
const HEAP: i32 = 12;

// Facts the rules need in the inner loop, packed into one table lookup.
const F_SOLID: u8 = 1;
const F_OPEN: u8 = 2; // empty or gas
const F_LIQUID: u8 = 4;
const F_POWDER: u8 = 8;
const F_ACTIVE: u8 = 16; // has a rule at all
const F_GAS: u8 = 32;
const F_FIRM: u8 = 64; // stops rigid bodies

const FACTS: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < INFO.len() {
        t[i] = match INFO[i].kind {
            Kind::Empty => F_OPEN,
            // Webs, vines and leaves give way to whatever falls on them.
            Kind::Solid if matches!(i as Mat, WEB | VINE) || is_flimsy(i as Mat) => F_SOLID,
            Kind::Solid => F_SOLID | F_FIRM,
            Kind::Powder => F_POWDER | F_ACTIVE,
            Kind::Liquid => F_LIQUID | F_ACTIVE,
            Kind::Gas => F_OPEN | F_GAS | F_ACTIVE,
            Kind::Body => 0,
        };
        i += 1;
    }
    t[EMBER as usize] |= F_ACTIVE;
    t
};

const GLOW: [u8; 256] = {
    let mut t = [0u8; 256];
    let mut i = 0;
    while i < INFO.len() {
        t[i] = INFO[i].glow;
        i += 1;
    }
    t
};

/// Index into `Grid::glow`: 1 for materials that shine cold.
fn is_cold(m: Mat) -> usize {
    (m == CRYSTAL || m == ACID) as usize
}

/// Alpha of each material's pixels.
const fn alpha(m: usize) -> u32 {
    match m as Mat {
        EMPTY | BODY => 0,
        WATER => 150,
        SMOKE => 110,
        STEAM => 90,
        SPORE | METHANE => 70,
        GLASS => 120,
        ICE => 220,
        ACID | BLOOD => 215,
        _ => 255,
    }
}

/// Pixels as the console wants them in memory (R, G, B, A bytes), by material and shade.
static COLORS: [u32; 256 * 16] = {
    let mut t = [0u32; 256 * 16];
    let mut m = 0;
    while m < INFO.len() {
        let mut s = 0;
        while s < 16 {
            let (d, l) = (INFO[m].dark, INFO[m].light);
            let mut out = alpha(m) << 24;
            let mut ch = 0;
            while ch < 3 {
                let shift = 16 - ch * 8;
                let (a, b) = ((d >> shift) & 255, (l >> shift) & 255);
                out |= ((a * (15 - s) + b * s) / 15) << (ch * 8);
                ch += 1;
            }
            t[m * 16 + s as usize] = out;
            s += 1;
        }
        m += 1;
    }
    t
};

/// A material's pixel for a shade in 0..16.
pub fn color(m: Mat, shade: u8) -> u32 {
    COLORS[m as usize * 16 + (shade & 15) as usize]
}

/// A cell: material in the high byte; shade (and whether it last moved on an
/// even or an odd tick) in the low one.
pub const fn cell(m: Mat, shade: u8) -> u16 {
    (m as u16) << 8 | shade as u16
}

/// Crumbs of wall up to this many cells are in nobody's way.
pub const SPECK: usize = 8;
/// So is loose stuff up to this deep, for those who jump up into it.
const DUST: i32 = 4;
/// Marks of a cell that moved, on an even tick and on an odd one.
const EVEN: u16 = 0x40;
const ODD: u16 = 0x80;
const MOVED: u16 = EVEN | ODD;
/// Marks what the weather left, which goes again by itself: see `showers.rs`.
pub const FLEETING: u16 = 0x10;

/// Things the rules can't settle on their own.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Event {
    /// A solid cell burned away or dissolved: what it held up may fall.
    Lost(i32, i32),
    /// Fire touches this body here.
    Heat(u8, i32, i32),
    /// Acid touches this body here.
    Corrode(u8, i32, i32),
    /// A heap of nitre goes off.
    Blast(i32, i32),
}

/// A rectangle inside a chunk, inclusive. Empty when `x1 < x0`.
#[derive(Clone, Copy)]
struct Span {
    x0: i32,
    y0: i32,
    x1: i32,
    y1: i32,
}

const NONE: Span = Span { x0: CHUNK, y0: CHUNK, x1: -1, y1: -1 };

#[derive(Clone)]
pub struct Grid {
    cells: Box<[u16; AREA]>,
    px: Box<[u32; AREA]>,
    /// Cells due an update, per chunk: this tick's and the next's.
    now: [Span; (SLOTS * SLOTS) as usize],
    next: [Span; (SLOTS * SLOTS) as usize],
    /// Chunks changed since they were loaded.
    pub touched: [bool; (SLOTS * SLOTS) as usize],
    /// Tiles whose solid cells changed since their collider was built.
    pub stale: [bool; (TILES * TILES) as usize],
    /// Light given off per block, by hot things and by cold ones, and solid
    /// cells per block.
    pub glow: [Box<[u16; (BLOCKS * BLOCKS) as usize]>; 2],
    pub dens: Box<[u8; (BLOCKS * BLOCKS) as usize]>,
    /// Cells along each side of the window, and its top-left corner.
    pub n: i32,
    pub x0: i32,
    pub y0: i32,
    pub tick: u32,
    pub rng: u32,
    pub events: Vec<Event>,
    /// Cells visited last tick, and the most that a tick may visit.
    pub visited: u32,
    pub budget: u32,
    /// Slots of bodies that are walked on but not into: a bridge's planks.
    pub lax: [bool; 256],
    /// Slots of the limbs of the fallen, whom people walk right through.
    pub limp: [bool; 256],
    /// Slots of boards and thin pieces of rubble: like planks to people, and
    /// like any other body to everything else.
    pub thin: [bool; 256],
    /// Slots of what is too small to be in anyone's way. The planks of a bridge
    /// are too, but those are `lax`.
    pub slight: [bool; 256],
    /// What lies on belts, for `run_belts`.
    rides: Vec<Ride>,
    seen: Box<[u16; AREA]>,
    stamp: u16,
    /// How often gas is blown sideways, in eighths of the time, to the left if
    /// negative, and the row from which on down the air is still.
    pub wind: (i32, i32),
}

/// A row of loose cells on a belt, from `x0` to `x1`.
#[derive(Clone)]
struct Ride {
    x0: i32,
    x1: i32,
    y: i32,
    way: i32,
}

fn zeroed<T: Copy + Default, const K: usize>() -> Box<[T; K]> {
    vec![T::default(); K].into_boxed_slice().try_into().ok().unwrap()
}

impl Default for Grid {
    fn default() -> Self {
        Self::new()
    }
}

impl Grid {
    pub fn new() -> Grid {
        Grid {
            cells: zeroed(),
            px: zeroed(),
            now: [NONE; (SLOTS * SLOTS) as usize],
            next: [NONE; (SLOTS * SLOTS) as usize],
            touched: [false; (SLOTS * SLOTS) as usize],
            stale: [true; (TILES * TILES) as usize],
            glow: [zeroed(), zeroed()],
            dens: zeroed(),
            n: N,
            x0: 0,
            y0: 0,
            tick: 0,
            rng: 0x9E37_79B9,
            events: Vec::new(),
            visited: 0,
            budget: 60_000,
            lax: [false; 256],
            thin: [false; 256],
            slight: [false; 256],
            limp: [false; 256],
            rides: Vec::new(),
            seen: zeroed(),
            stamp: 0,
            wind: (0, 0),
        }
    }

    // Where a place's cell, chunk, tile and block are kept. Rows are as long as
    // in the widest window, whatever the width.

    #[inline(always)]
    pub fn index(&self, x: i32, y: i32) -> usize {
        let m = self.n - 1;
        ((y & m) * RING + (x & m)) as usize & (AREA - 1)
    }

    #[inline(always)]
    pub(crate) fn slot(&self, x: i32, y: i32) -> usize {
        let m = self.n - 1;
        ((y & m) / CHUNK * SLOTS + (x & m) / CHUNK) as usize
    }

    pub fn tile(&self, x: i32, y: i32) -> usize {
        let m = self.n - 1;
        ((y & m) / TILE * TILES + (x & m) / TILE) as usize
    }

    /// The place in `glow` and `dens`.
    #[inline(always)]
    pub fn block_at(&self, x: i32, y: i32) -> usize {
        let m = self.n - 1;
        ((y & m) / BLOCK * BLOCKS + (x & m) / BLOCK) as usize
    }

    #[inline(always)]
    pub fn rand(&mut self) -> u32 {
        let mut x = self.rng;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.rng = x;
        x >> 4
    }

    #[inline(always)]
    fn chance(&mut self, one_in: u32) -> bool {
        self.rand().is_multiple_of(one_in)
    }

    /// Chunks along each side of the window.
    pub fn slots(&self) -> i32 {
        self.n / CHUNK
    }

    pub fn inside(&self, x: i32, y: i32) -> bool {
        x >= self.x0 && y >= self.y0 && x < self.x0 + self.n && y < self.y0 + self.n
    }

    /// Like `inside`, for a box with `m` cells to spare.
    pub fn holds(&self, x0: i32, y0: i32, x1: i32, y1: i32, m: i32) -> bool {
        self.inside(x0 - m, y0 - m) && self.inside(x1 + m, y1 + m)
    }

    /// The cell's bits; bedrock outside the window.
    #[inline(always)]
    pub fn raw(&self, x: i32, y: i32) -> u16 {
        if self.inside(x, y) {
            self.cells[self.index(x, y)]
        } else {
            cell(BEDROCK, 0)
        }
    }

    #[inline(always)]
    pub fn mat(&self, x: i32, y: i32) -> Mat {
        (self.raw(x, y) >> 8) as Mat
    }

    pub fn kind(&self, x: i32, y: i32) -> Kind {
        info(self.mat(x, y)).kind
    }

    /// The body covering this cell.
    #[inline(always)]
    pub fn body(&self, x: i32, y: i32) -> Option<u8> {
        let c = self.raw(x, y);
        ((c >> 8) as Mat == BODY).then_some(c as u8)
    }

    /// Whether a cell is something to stand on that doesn't stop anyone from
    /// passing up, down or through: a platform, or the plank of a bridge.
    #[inline(always)]
    pub fn carries(&self, x: i32, y: i32) -> bool {
        let c = self.raw(x, y);
        match (c >> 8) as Mat {
            BEAM | CHAIN | GRATE => true,
            BODY => {
                let s = c as u8 as usize;
                (self.lax[s] || self.thin[s]) && !self.limp[s]
            }
            m => is_deck(m),
        }
    }

    /// Whether people pass through a body, whether or not they can stand on it.
    pub fn yields(&self, s: u8) -> bool {
        let s = s as usize;
        self.lax[s] || self.thin[s] || self.slight[s]
    }

    /// Whether a cell of loose stuff has come to rest on something, and so
    /// bears a foot. What falls, or sinks, doesn't.
    pub fn rests(&self, x: i32, y: i32) -> bool {
        for i in 0..8 {
            let c = self.raw(x, y + i);
            let f = FACTS[(c >> 8) as usize & 255];
            if f & F_POWDER == 0 {
                return f & F_SOLID != 0 || (c >> 8) as Mat == BODY;
            }
            if c & MOVED != 0 {
                return false;
            }
        }
        true
    }

    /// Whether a cell of loose stuff has so much more of it around that nobody
    /// can push through.
    pub fn packed(&self, x: i32, y: i32) -> bool {
        let thick = |i: i32| FACTS[self.mat(x + i % 5 - 2, y + i / 5 - 2) as usize] & (F_POWDER | F_SOLID) != 0;
        self.rests(x, y) && (0..25).filter(|&i| thick(i)).count() > 15
    }

    /// Whether a cell of wall is a bump of one cell, or the end of a thread.
    #[inline(always)]
    pub fn nub(&self, x: i32, y: i32) -> bool {
        self.firm(x, y) && [(0, 1), (-1, 0), (1, 0), (0, -1)].into_iter().filter(|d| self.firm(x + d.0, y + d.1)).count() < 2
    }

    /// Whether a cell is loose stuff lying on somebody: it is no more in the
    /// way than they are.
    pub fn strewn(&self, x: i32, y: i32) -> bool {
        FACTS[self.mat(x, y) as usize] & F_POWDER != 0 && (y + 1..y + 4).any(|y| self.body(x, y).is_some_and(|s| self.limp[s as usize]))
    }

    /// Whether a cell stops people whichever way they go.
    #[inline(always)]
    fn firm(&self, x: i32, y: i32) -> bool {
        let m = self.mat(x, y);
        FACTS[m as usize] & F_SOLID != 0 && !is_platform(m)
    }

    /// The few cells of a crumb of wall that hangs on to nothing but
    /// platforms, if (`x`, `y`) is part of one, and how many there are.
    pub fn speck(&self, x: i32, y: i32) -> Option<([(i32, i32); SPECK], usize)> {
        if !self.firm(x, y) {
            return None;
        }
        // Most cells asked about are part of a wall, which this finds out fast.
        for (dx, dy) in [(0, 1), (-1, 0), (1, 0), (0, -1)] {
            if (1..=SPECK as i32).all(|i| self.firm(x + dx * i, y + dy * i)) {
                return None;
            }
        }
        let mut cells = [(x, y); SPECK];
        let (mut n, mut i) = (1, 0);
        while i < n {
            let (cx, cy) = cells[i];
            i += 1;
            for at in [(cx, cy + 1), (cx + 1, cy), (cx - 1, cy), (cx, cy - 1)] {
                if self.firm(at.0, at.1) && !cells[..n].contains(&at) {
                    if n == SPECK {
                        return None;
                    }
                    cells[n] = at;
                    n += 1;
                }
            }
        }
        Some((cells, n))
    }

    /// Whether a cell is loose stuff lying so thinly that anyone can put
    /// their head through it.
    pub fn dusting(&self, x: i32, y: i32) -> bool {
        let loose = |y: i32| FACTS[self.mat(x, y) as usize] & F_POWDER != 0;
        loose(y) && {
            let up = (1..=DUST).take_while(|i| loose(y - i)).count() as i32;
            up < DUST && up + (1..=DUST).take_while(|i| loose(y + i)).count() as i32 <= DUST
        }
    }

    /// How deep a cell lies in loose stuff that has come to rest: the number of
    /// cells of it from here down, at most `max`. None for what is in the air.
    pub fn depth(&self, x: i32, y: i32, max: i32) -> i32 {
        let mut last = 0;
        let mut n = 0;
        while n < max {
            let c = self.raw(x, y + n);
            if FACTS[(c >> 8) as usize & 255] & F_POWDER == 0 {
                break;
            }
            last = c;
            n += 1;
        }
        // Falling cells bear the mark of having just moved.
        if last & MOVED != 0 && self.kind(x, y + n) != Kind::Solid { 0 } else { n }
    }

    /// Nothing is loaded, and nothing goes on.
    pub(crate) fn forget(&mut self) {
        (self.now, self.next) = ([NONE; (SLOTS * SLOTS) as usize], [NONE; (SLOTS * SLOTS) as usize]);
    }

    /// The window's pixels, `RING` wide, at world position modulo `n`.
    pub fn pixels(&self) -> &[u32] {
        &self.px[..]
    }

    /// Writes a cell and everything kept in step with it.
    #[inline(always)]
    fn put(&mut self, x: i32, y: i32, c: u16) {
        let i = self.index(x, y);
        let old = self.cells[i];
        self.cells[i] = c;
        let (om, nm) = ((old >> 8) as usize, (c >> 8) as usize);
        self.px[i] = COLORS[(nm & 0xFF) * 16 + (c & 15) as usize];
        if om != nm {
            let solid = (FACTS[om & 255] ^ FACTS[nm & 255]) & F_SOLID != 0;
            if solid || GLOW[om & 255] != GLOW[nm & 255] {
                let b = self.block_at(x, y);
                let (was, is) = (&mut self.glow[is_cold(om as Mat)][b], GLOW[om & 255] as u16);
                *was = was.wrapping_sub(is);
                let (was, is) = (&mut self.glow[is_cold(nm as Mat)][b], GLOW[nm & 255] as u16);
                *was = was.wrapping_add(is);
                if solid {
                    self.stale[self.tile(x, y)] = true;
                    let d = if FACTS[nm & 255] & F_SOLID != 0 { 1 } else { u8::MAX };
                    self.dens[b] = self.dens[b].wrapping_add(d);
                }
            }
        }
        self.wake(x, y);
    }

    /// Schedules a cell and its neighbours for the next tick.
    #[inline(always)]
    pub fn wake(&mut self, x: i32, y: i32) {
        let s = self.slot(x, y);
        let (cx, cy) = (x & (CHUNK - 1), y & (CHUNK - 1));
        let n = &mut self.next[s];
        n.x0 = n.x0.min((cx - 1).max(0));
        n.y0 = n.y0.min((cy - 1).max(0));
        n.x1 = n.x1.max((cx + 1).min(CHUNK - 1));
        n.y1 = n.y1.max((cy + 1).min(CHUNK - 1));
        self.touched[s] = true;
        if cx == 0 || cy == 0 || cx == CHUNK - 1 || cy == CHUNK - 1 {
            self.wake_across(x, y);
        }
    }

    #[inline(never)]
    fn wake_across(&mut self, x: i32, y: i32) {
        let home = self.slot(x, y);
        for (dx, dy) in [(-1, -1), (0, -1), (1, -1), (-1, 0), (1, 0), (-1, 1), (0, 1), (1, 1)] {
            let (x, y) = (x + dx, y + dy);
            let s = self.slot(x, y);
            if s != home {
                let (cx, cy) = (x & (CHUNK - 1), y & (CHUNK - 1));
                let n = &mut self.next[s];
                *n = Span { x0: n.x0.min(cx), y0: n.y0.min(cy), x1: n.x1.max(cx), y1: n.y1.max(cy) };
            }
        }
    }

    /// Sets a cell inside the window; ignored outside it.
    pub fn set(&mut self, x: i32, y: i32, c: u16) {
        if self.inside(x, y) {
            self.put(x, y, c);
        }
    }

    pub fn set_mat(&mut self, x: i32, y: i32, m: Mat) {
        let s = (self.rand() & 15) as u8;
        self.set(x, y, cell(m, s));
    }

    /// Marks the body in `slot` as covering this cell.
    pub fn stamp_body(&mut self, x: i32, y: i32, slot: u8) {
        self.put(x, y, cell(BODY, slot));
    }

    /// Whether the chunk has cells due an update.
    pub fn busy(&self) -> usize {
        self.next.iter().filter(|s| s.x1 >= s.x0).count()
    }

    // ------------------------------------------------------------- streaming

    /// Fills a chunk without waking it, except its loose cells.
    pub fn load_chunk(&mut self, cx: i32, cy: i32, src: &[u16; (CHUNK * CHUNK) as usize]) {
        let (x0, y0) = (cx * CHUNK, cy * CHUNK);
        let s = self.slot(x0, y0);
        for y in 0..CHUNK {
            // A chunk's rows never wrap round the window's edge.
            let (to, from) = (self.index(x0, y0 + y), (y * CHUNK) as usize);
            let row = &src[from..from + CHUNK as usize];
            self.cells[to..to + CHUNK as usize].copy_from_slice(row);
            for (p, &c) in self.px[to..to + CHUNK as usize].iter_mut().zip(row) {
                *p = COLORS[(c >> 8) as usize * 16 + (c & 15) as usize];
            }
        }
        for by in (0..CHUNK).step_by(BLOCK as usize) {
            for bx in (0..CHUNK).step_by(BLOCK as usize) {
                let (mut glow, mut dens) = ([0, 0], 0);
                for y in by..by + BLOCK {
                    for x in bx..bx + BLOCK {
                        let m = (src[(y * CHUNK + x) as usize] >> 8) as usize & 255;
                        glow[is_cold(m as Mat)] += GLOW[m] as u16;
                        dens += FACTS[m] & F_SOLID;
                    }
                }
                let b = self.block_at(x0 + bx, y0 + by);
                (self.glow[0][b], self.glow[1][b]) = (glow[0], glow[1]);
                self.dens[b] = dens;
            }
        }
        for ty in 0..CHUNK / TILE {
            for tx in 0..CHUNK / TILE {
                self.stale[self.tile(x0 + tx * TILE, y0 + ty * TILE)] = true;
            }
        }
        self.touched[s] = false;
        // One pass over the whole chunk settles whatever was mid-air.
        self.next[s] = Span { x0: 0, y0: 0, x1: CHUNK - 1, y1: CHUNK - 1 };
        self.now[s] = NONE;
    }

    /// What is at a place to stay: not what the weather left there, and not a
    /// body's cells, which are kept elsewhere.
    pub fn lasting(&self, x: i32, y: i32) -> Mat {
        match self.raw(x, y) {
            c if c & FLEETING != 0 || (c >> 8) as Mat == BODY => EMPTY,
            c => (c >> 8) as Mat,
        }
    }

    /// The materials of a loaded chunk, run-length encoded as (count, material).
    /// Bodies are kept elsewhere, so the cells they cover are saved empty, as
    /// is what the weather left.
    pub fn pack_chunk(&self, cx: i32, cy: i32) -> Vec<u8> {
        let mut out: Vec<u8> = Vec::new();
        for i in 0..CHUNK * CHUNK {
            let m = self.lasting(cx * CHUNK + i % CHUNK, cy * CHUNK + i / CHUNK);
            match out.len() {
                n if n > 0 && out[n - 1] == m && out[n - 2] < 255 => out[n - 2] += 1,
                _ => out.extend([1, m]),
            }
        }
        out
    }

    pub fn is_touched(&self, cx: i32, cy: i32) -> bool {
        self.touched[self.slot(cx * CHUNK, cy * CHUNK)]
    }

    // ------------------------------------------------------------ simulation

    pub fn step(&mut self) {
        self.tick = self.tick.wrapping_add(1);
        self.now = self.next;
        self.next = [NONE; (SLOTS * SLOTS) as usize];
        self.visited = 0;
        let flip = self.tick & 1 == 0;
        let (lo_x, hi_x) = (self.x0 + EDGE, self.x0 + self.n - 1 - EDGE);
        let (lo_y, hi_y) = (self.y0 + EDGE, self.y0 + self.n - 1 - EDGE);
        // Start from a different column each tick, so a tick that runs out of
        // budget doesn't always starve the same side.
        let slots = self.slots();
        let shift = self.tick as i32 % slots;
        for row in (0..slots).rev() {
            for k in 0..slots {
                let col = (k + shift) % slots;
                let (ox, oy) = (self.x0 + col * CHUNK, self.y0 + row * CHUNK);
                let s = self.slot(ox, oy);
                let r = self.now[s];
                if r.x1 < r.x0 {
                    continue;
                }
                if self.visited > self.budget {
                    let n = &mut self.next[s];
                    *n = Span { x0: n.x0.min(r.x0), y0: n.y0.min(r.y0), x1: n.x1.max(r.x1), y1: n.y1.max(r.y1) };
                    continue;
                }
                let (ax, bx) = ((ox + r.x0).max(lo_x), (ox + r.x1).min(hi_x));
                let (ay, by) = ((oy + r.y0).max(lo_y), (oy + r.y1).min(hi_y));
                if ax > bx {
                    continue;
                }
                self.visited += ((bx - ax + 1) * (by - ay + 1).max(0)) as u32;
                for y in (ay..=by).rev() {
                    if flip {
                        for x in ax..=bx {
                            self.update(x, y);
                        }
                    } else {
                        for x in (ax..=bx).rev() {
                            self.update(x, y);
                        }
                    }
                }
            }
        }
        self.run_belts();
    }

    #[inline(always)]
    fn facts(&self, x: i32, y: i32) -> u8 {
        FACTS[(self.cells[self.index(x, y)] >> 8) as usize & 255]
    }

    #[inline(always)]
    fn update(&mut self, x: i32, y: i32) {
        let c = self.cells[self.index(x, y)];
        let f = FACTS[(c >> 8) as usize & 255];
        if f & F_ACTIVE == 0 {
            return;
        }
        // Already moved this tick; or the mark is an old one, so wipe it and
        // look again next tick.
        if c & self.mark() != 0 {
            self.cells[self.index(x, y)] = c & !MOVED;
            return self.wake(x, y);
        }
        if f & F_POWDER != 0 {
            self.powder(x, y, c);
        } else if f & F_LIQUID != 0 {
            self.liquid(x, y, c);
        } else if f & F_GAS != 0 {
            self.gas(x, y, c);
        } else {
            self.ember(x, y, c);
        }
    }

    /// Moves cell `c` from one place to another, swapping what was there.
    #[inline(always)]
    fn go(&mut self, x: i32, y: i32, nx: i32, ny: i32, c: u16) {
        let there = self.cells[self.index(nx, ny)];
        let mark = self.mark();
        self.put(nx, ny, (c & !MOVED) | mark);
        self.put(x, y, if there >> 8 == 0 { 0 } else { (there & !MOVED) | mark });
    }

    /// What a cell that moves this tick is marked with.
    #[inline(always)]
    fn mark(&self) -> u16 {
        if self.tick & 1 == 0 { EVEN } else { ODD }
    }

    /// Falls up to three cells. Returns whether it moved.
    #[inline(always)]
    fn fall(&mut self, x: i32, y: i32, c: u16) -> bool {
        let mut ny = y;
        while ny < y + 3 && self.facts(x, ny + 1) & F_OPEN != 0 {
            ny += 1;
        }
        // Loose stuff drops through gratings, all but coins.
        if ny == y && (self.cells[self.index(x, y + 1)] >> 8) as Mat == GRATE && (c >> 8) as Mat != COIN {
            let under = (2..6).find(|i| (self.cells[self.index(x, y + i)] >> 8) as Mat != GRATE).unwrap_or(6);
            if self.facts(x, y + under) & F_OPEN != 0 {
                ny = y + under;
            }
        }
        if ny > y {
            self.go(x, y, x, ny, c);
        }
        ny > y
    }

    /// Makes a note of a loose cell that lies on a belt.
    #[inline(always)]
    fn ride(&mut self, x: i32, y: i32) {
        let way = belt((self.cells[self.index(x, y + 1)] >> 8) as Mat);
        if way != 0 {
            self.note_ride(x, y, way);
        }
    }

    #[inline(never)]
    fn note_ride(&mut self, x: i32, y: i32, way: i32) {
        let near = |r: &&mut Ride| r.y == y && r.way == way && x >= r.x0 - 4 && x <= r.x1 + 4;
        if let Some(r) = self.rides.iter_mut().rev().find(near) {
            (r.x0, r.x1) = (r.x0.min(x), r.x1.max(x));
        } else if self.rides.len() < 40 {
            self.rides.push(Ride { x0: x, x1: x, y, way });
        }
    }

    /// Belts carry what lies on them, and what lies on that, by one cell every
    /// second tick. What can't go on is not woken, and so costs nothing.
    fn run_belts(&mut self) {
        if self.tick & 1 == 1 {
            return;
        }
        let loose = |g: &Grid, x: i32, y: i32| g.facts(x, y) & (F_POWDER | F_LIQUID) != 0;
        for r in std::mem::take(&mut self.rides) {
            let (front, span) = (if r.way > 0 { r.x1 } else { r.x0 }, r.x1 - r.x0);
            // From the front to the back, and on through what lay still behind.
            for i in 0..span + 200 {
                let x = front - r.way * i;
                if i > span && !loose(self, x, r.y) || !self.holds(x, r.y, x, r.y, EDGE) {
                    break;
                }
                if belt(self.mat(x, r.y + 1)) == r.way {
                    for y in (r.y - HEAP..=r.y).rev() {
                        // Water makes way for sand.
                        let gives = if self.facts(x, y) & F_POWDER != 0 { F_OPEN | F_LIQUID } else { F_OPEN };
                        if !loose(self, x, y) || self.facts(x + r.way, y) & gives == 0 {
                            break;
                        }
                        let (c, there) = (self.cells[self.index(x, y)], self.cells[self.index(x + r.way, y)]);
                        self.put(x + r.way, y, c & !MOVED);
                        self.put(x, y, there & !MOVED);
                    }
                }
            }
        }
    }

    fn powder(&mut self, x: i32, y: i32, c: u16) {
        if self.fall(x, y, c) {
            return;
        }
        self.ride(x, y);
        let r = self.rand();
        let below = self.facts(x, y + 1);
        if below & F_LIQUID != 0 {
            // Snow floats until it melts.
            if (c >> 8) as Mat == SNOW {
                return if (r >> 5) & 31 == 0 { self.set_mat(x, y, WATER) } else { self.wake(x, y) };
            }
            if (c >> 8) as Mat == SPLINT {
                return; // floats
            }
            if r & 3 == 0 {
                return self.go(x, y, x, y + 1, c);
            }
            return self.wake(x, y);
        }
        let d = if r & 16 == 0 { 1 } else { -1 };
        for d in [d, -d] {
            let side = self.facts(x + d, y);
            let diag = self.facts(x + d, y + 1);
            if side & (F_OPEN | F_LIQUID) != 0 && diag & (F_OPEN | F_LIQUID) != 0 {
                return self.go(x, y, x + d, y + 1, c);
            }
        }
    }

    fn liquid(&mut self, x: i32, y: i32, c: u16) {
        let m = (c >> 8) as Mat;
        match m {
            LAVA => {
                if self.react_lava(x, y) {
                    return;
                }
                if !self.tick.is_multiple_of(3) {
                    return self.wake(x, y);
                }
            }
            ACID => {
                if self.react_acid(x, y) {
                    return;
                }
            }
            QUICKSAND => {
                if self.thin(x, y) {
                    return;
                }
                if !self.tick.is_multiple_of(4) {
                    return self.wake(x, y);
                }
            }
            _ => {}
        }
        if self.fall(x, y, c) {
            return;
        }
        let r = self.rand();
        // Sink through anything lighter.
        let under = (self.cells[self.index(x, y + 1)] >> 8) as Mat;
        if FACTS[under as usize] & F_LIQUID != 0 && info(under).density < info(m).density {
            if r & 1 == 0 {
                return self.go(x, y, x, y + 1, c);
            }
            return self.wake(x, y);
        }
        let d = if r & 16 == 0 { 1 } else { -1 };
        self.ride(x, y);
        // Look along the surface for somewhere lower.
        let far = if self.facts(x, y - 1) & F_OPEN == 0 { 6 } else if m == QUICKSAND { 12 } else { 40 };
        for d in [d, -d] {
            for i in 1..=far {
                if self.facts(x + d * i, y) & F_OPEN == 0 {
                    break;
                }
                if self.facts(x + d * i, y + 1) & F_OPEN != 0 {
                    return self.go(x, y, x + d * i, y + 1, c);
                }
            }
        }
        // Under pressure, spread out; otherwise it has settled.
        if self.facts(x, y - 1) & F_LIQUID != 0 {
            for d in [d, -d] {
                let mut n = 0;
                while n < 5 && self.facts(x + d * (n + 1), y) & F_OPEN != 0 {
                    n += 1;
                }
                if n > 0 {
                    return self.go(x, y, x + d * n, y, c);
                }
            }
        }
    }

    /// Quicksand is sand that water holds apart. More water washes it out: what
    /// is left settles as ordinary sand. Returns whether the cell changed.
    fn thin(&mut self, x: i32, y: i32) -> bool {
        for (dx, dy) in [(0, -1), (1, 0), (-1, 0), (0, 1)] {
            if (self.cells[self.index(x + dx, y + dy)] >> 8) as Mat != WATER {
                continue;
            }
            self.wake(x, y);
            if self.chance(24) {
                if self.chance(2) {
                    self.set(x + dx, y + dy, 0);
                }
                self.set_mat(x, y, SAND);
                return true;
            }
        }
        false
    }

    /// Lava meets water, wood and bodies. Returns whether the cell changed.
    fn react_lava(&mut self, x: i32, y: i32) -> bool {
        for (dx, dy) in [(0, -1), (1, 0), (-1, 0), (0, 1)] {
            let (nx, ny) = (x + dx, y + dy);
            let n = self.cells[self.index(nx, ny)];
            match (n >> 8) as Mat {
                WATER => {
                    self.set_mat(nx, ny, STEAM);
                    if self.chance(3) {
                        self.set_mat(x, y, ROCK);
                        return true;
                    }
                }
                BODY => {
                    self.wake(x, y);
                    if self.chance(40) {
                        self.events.push(Event::Heat(n as u8, nx, ny));
                    }
                }
                ICE | SNOW | FIRN => self.melt(nx, ny),
                // It bakes to glass.
                QUICKSAND if self.chance(8) => self.set_mat(nx, ny, GLASS),
                m if info(m).burn > 0 => {
                    self.wake(x, y);
                    if self.chance(12) {
                        self.ignite(nx, ny, m);
                    }
                }
                _ => {}
            }
        }
        false
    }

    /// Acid eats what it touches and is used up. Returns whether it was.
    fn react_acid(&mut self, x: i32, y: i32) -> bool {
        for (dx, dy) in [(0, 1), (1, 0), (-1, 0), (0, -1)] {
            let (nx, ny) = (x + dx, y + dy);
            let n = self.cells[self.index(nx, ny)];
            let m = (n >> 8) as Mat;
            if m == BODY {
                self.wake(x, y);
                if self.chance(60) {
                    self.events.push(Event::Corrode(n as u8, nx, ny));
                    self.put(x, y, 0);
                    return true;
                }
            } else if FACTS[m as usize] & (F_SOLID | F_POWDER) != 0 && info(m).hard < 4 && m != COIN {
                self.wake(x, y);
                if self.chance(50) {
                    self.put(nx, ny, 0);
                    self.set_mat(x, y, if self.tick & 1 == 0 { STEAM } else { EMPTY });
                    self.events.push(Event::Lost(nx, ny));
                    return true;
                }
            }
        }
        false
    }

    /// Sets fire to a cell of material `m`.
    fn ignite(&mut self, x: i32, y: i32, m: Mat) {
        let to = if info(m).kind == Kind::Solid && m != WEB && !is_flimsy(m) { EMBER } else { FIRE };
        self.set_mat(x, y, to);
        // A grain of nitre flares up; now and then a heap of it goes off.
        if m == NITRE && self.chance(24) {
            let heap = (0..49).filter(|i| self.mat(x + i % 7 - 3, y + i / 7 - 3) == NITRE).count();
            if heap > 16 {
                self.events.push(Event::Blast(x, y));
            }
        }
        // A few of a burning crown's leaves will do, to notice what is left of it.
        if m == VINE || m == LEAF && self.chance(16) {
            self.events.push(Event::Lost(x, y));
        }
    }

    /// Turns ice or snow to water.
    fn melt(&mut self, x: i32, y: i32) {
        let ice = is_frozen(self.mat(x, y));
        self.set_mat(x, y, WATER);
        if ice {
            self.events.push(Event::Lost(x, y));
        }
    }

    /// Methane rises, spreads out under whatever stops it, and rests there.
    fn methane(&mut self, x: i32, y: i32, c: u16) {
        let r = self.rand();
        let open = |g: &Grid, x: i32, y: i32| g.cells[g.index(x, y)] >> 8 == 0;
        let d = if r & 16 == 0 { 1 } else { -1 };
        let to = if open(self, x, y - 1) {
            Some((x, y - 1))
        } else {
            // Along the ceiling to somewhere higher; or, pressed from below,
            // out of the way.
            let pressed = (self.cells[self.index(x, y + 1)] >> 8) as Mat == METHANE;
            [d, -d].into_iter().find_map(|d| {
                let n = (1..=24).take_while(|i| open(self, x + d * i, y)).count() as i32;
                match (1..=n).find(|i| open(self, x + d * i, y - 1)) {
                    Some(i) => Some((x + d * i, y - 1)),
                    None => (pressed && n > 0).then_some((x + d * n.min(6), y)),
                }
            })
        };
        // Slowly, but it only stays awake while it has somewhere to go.
        match to {
            Some((nx, ny)) if r & 1 == 0 => self.go(x, y, nx, ny, c),
            Some(_) => self.wake(x, y),
            None => {}
        }
    }

    fn gas(&mut self, x: i32, y: i32, c: u16) {
        let m = (c >> 8) as Mat;
        if m == METHANE {
            return self.methane(x, y, c);
        }
        let r = self.rand();
        if m == FIRE {
            for (i, (dx, dy)) in [(0, 1), (1, 0), (-1, 0), (0, -1)].into_iter().enumerate() {
                let (nx, ny) = (x + dx, y + dy);
                let n = self.cells[self.index(nx, ny)];
                let nm = (n >> 8) as Mat;
                let roll = (r >> (i * 5)) & 255;
                if nm == WATER || nm == BLOOD {
                    return self.set_mat(x, y, STEAM);
                }
                if (is_frozen(nm) && roll < 26) || (nm == SNOW && roll < 90) {
                    self.melt(nx, ny);
                    return self.set_mat(x, y, STEAM);
                }
                if nm == BODY && roll < 12 {
                    self.events.push(Event::Heat(n as u8, nx, ny));
                } else if info(nm).burn as u32 > roll {
                    self.ignite(nx, ny, nm);
                }
            }
            if r >> 8 & 15 == 0 {
                let to = if r & 0x3000 == 0 { SMOKE } else { EMPTY };
                return self.set_mat(x, y, to);
            }
        } else {
            let life = [120, 90, 420][(m == SMOKE) as usize + (m == SPORE) as usize * 2];
            if r.is_multiple_of(life) {
                return self.put(x, y, 0);
            }
            if r & 1 == 0 {
                return self.wake(x, y);
            }
            // Spores hang about: they drift any way, a little more down than up.
            if m == SPORE {
                let (nx, ny) = [(x, y + 1), (x + 1, y), (x - 1, y), (x, y - 1), (x + 1, y + 1), (x - 1, y + 1), (x, y), (x, y)][(r >> 16) as usize & 7];
                if self.cells[self.index(nx, ny)] >> 8 == 0 {
                    return self.go(x, y, nx, ny, c);
                }
                return self.wake(x, y);
            }
        }
        let blown = y < self.wind.1 && r >> 24 & 7 < self.wind.0.unsigned_abs();
        let d = if blown { self.wind.0.signum() } else { ((r >> 16) % 3) as i32 - 1 };
        for (nx, ny) in [(x + d, y - 1), (x, y - 1), (x + d, y)] {
            if (nx, ny) != (x, y) && self.cells[self.index(nx, ny)] >> 8 == 0 {
                // Flames flicker: a fresh shade as they climb.
                let c = if m == FIRE { cell(m, (r >> 20) as u8 & 15) } else { c };
                return self.go(x, y, nx, ny, c);
            }
        }
        self.wake(x, y);
    }

    fn ember(&mut self, x: i32, y: i32, c: u16) {
        self.wake(x, y);
        let r = self.rand();
        let (dx, dy) = [(0, -1), (1, 0), (-1, 0), (0, 1)][(r & 3) as usize];
        let (nx, ny) = (x + dx, y + dy);
        let n = (self.cells[self.index(nx, ny)] >> 8) as Mat;
        if n == WATER || (r >> 8).is_multiple_of(260) {
            let to = if n == WATER || r & 0x30 == 0 { ASH } else { EMPTY };
            self.set_mat(x, y, to);
            self.events.push(Event::Lost(x, y));
        } else if n == EMPTY {
            if (r >> 4) & 7 == 0 {
                self.set_mat(nx, ny, FIRE);
            }
        } else if matches!(n, ICE | SNOW | FIRN) {
            self.melt(nx, ny);
        } else if info(n).burn as u32 > (r >> 4) & 255 {
            self.ignite(nx, ny, n);
        } else if r & 0x700 == 0 {
            self.put(x, y, cell((c >> 8) as Mat, (r >> 12) as u8 & 15));
        }
    }

    /// Slow growth, by a few cells picked at random each tick: vines creep down
    /// and fungus breathes out spores.
    pub fn grow(&mut self) {
        let mut rng = crate::gen::Rng(self.tick.wrapping_mul(0x9E37_79B9) | 1);
        for _ in 0..12 {
            let r = rng.next() >> 4;
            let (x, y) = (self.x0 + 16 + (r & 511) as i32 * (self.n - 32) / 512, self.y0 + 16 + (r >> 9 & 511) as i32 * (self.n - 32) / 512);
            match self.mat(x, y) {
                VINE if self.mat(x, y + 1) == EMPTY => {
                    let long = (1..70).all(|i| self.mat(x, y - i) == VINE);
                    let clear = (2..22).all(|i| self.mat(x, y + i) == EMPTY);
                    if !long && clear {
                        self.set_mat(x, y + 1, VINE);
                    }
                }
                FUNGUS if self.mat(x, y - 1) == EMPTY => self.set_mat(x, y - 1, SPORE),
                _ => {}
            }
        }
    }

    /// The cells of liquid and metal that a shock would run through from (`x`,
    /// `y`), up to `max` of them. Empty if there are none close to there.
    pub fn conduct(&mut self, x: i32, y: i32, max: usize) -> Vec<(i32, i32)> {
        let start = (0..=10).flat_map(|d| [(0, d), (d, 0), (-d, 0), (0, -d)]).map(|(dx, dy)| (x + dx, y + dy)).find(|&(x, y)| conducts(self.mat(x, y)));
        let Some(start) = start else { return Vec::new() };
        self.begin_search();
        let mut cells = vec![start];
        self.seen[self.index(start.0, start.1)] = self.stamp;
        let (mut i, mut metal) = (0, 0);
        while i < cells.len() && cells.len() < max {
            let (x, y) = cells[i];
            i += 1;
            for (nx, ny) in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
                let m = self.mat(nx, ny);
                if conducts(m) && self.seen[self.index(nx, ny)] != self.stamp && (metal < METAL || !is_metal(m)) {
                    self.seen[self.index(nx, ny)] = self.stamp;
                    metal += is_metal(m) as usize;
                    cells.push((nx, ny));
                }
            }
        }
        cells
    }

    // ---------------------------------------------------------- connectivity

    /// Starts a group of `island` and `patch` searches that share what they
    /// learn.
    pub fn begin_search(&mut self) {
        if self.stamp > u16::MAX - 8 {
            self.seen.fill(0);
            self.stamp = 0;
        }
        self.stamp += 4;
    }

    /// The cells joined to (`x`, `y`) that are of a kind, if none of them is
    /// next to one that holds them. `None` as well if there are more than `max`,
    /// or if they have been looked at.
    pub(crate) fn patch(&mut self, x: i32, y: i32, max: usize, of: impl Fn(Mat) -> bool, holds: impl Fn(Mat) -> bool) -> Option<Vec<(i32, i32)>> {
        let held = self.stamp + 3;
        if self.seen[self.index(x, y)] == held || !self.claim(x, y) {
            return None;
        }
        let mut cells = vec![(x, y)];
        let mut i = 0;
        while i < cells.len() && cells.len() <= max {
            let (cx, cy) = cells[i];
            i += 1;
            for (nx, ny) in [(cx, cy + 1), (cx + 1, cy), (cx - 1, cy), (cx, cy - 1)] {
                let m = self.mat(nx, ny);
                if of(m) && self.seen[self.index(nx, ny)] != held {
                    if self.claim(nx, ny) {
                        cells.push((nx, ny));
                    }
                } else if of(m) || holds(m) {
                    i = usize::MAX;
                }
            }
        }
        if i < usize::MAX && cells.len() <= max {
            return Some(cells);
        }
        cells.iter().for_each(|&(x, y)| self.seen[self.index(x, y)] = held);
        None
    }

    /// Notes that a cell belongs to what is being gathered. `false` if it did
    /// already.
    pub(crate) fn claim(&mut self, x: i32, y: i32) -> bool {
        let i = self.index(x, y);
        let new = self.seen[i] != self.stamp + 2;
        self.seen[i] = self.stamp + 2;
        new
    }

    /// The solid cells joined to (`x`, `y`), if there are at most `max` of
    /// them and they fit in a box of side `span`: a piece nothing holds up.
    /// `None` if the cell isn't solid, was already searched, or is anchored.
    pub fn island(&mut self, x: i32, y: i32, max: usize, span: i32) -> Option<Vec<(i32, i32)>> {
        let (found, anchored) = (self.stamp, self.stamp + 1);
        let solid = |g: &Grid, x, y| FACTS[g.mat(x, y) as usize] & F_SOLID != 0;
        if !solid(self, x, y) || self.seen[self.index(x, y)] >= found {
            return None;
        }
        let mut cells = vec![(x, y)];
        self.seen[self.index(x, y)] = found;
        let (mut bx, mut by) = ((x, x), (y, y));
        let mut i = 0;
        let mut held = false;
        'search: while i < cells.len() {
            let (cx, cy) = cells[i];
            i += 1;
            for (nx, ny) in [(cx, cy + 1), (cx + 1, cy), (cx - 1, cy), (cx, cy - 1)] {
                if !solid(self, nx, ny) {
                    continue;
                }
                if self.mat(nx, ny) == BEDROCK || self.seen[self.index(nx, ny)] == anchored {
                    held = true;
                    break 'search;
                }
                if self.seen[self.index(nx, ny)] == found {
                    continue;
                }
                self.seen[self.index(nx, ny)] = found;
                cells.push((nx, ny));
                bx = (bx.0.min(nx), bx.1.max(nx));
                by = (by.0.min(ny), by.1.max(ny));
                if cells.len() > max || bx.1 - bx.0 >= span || by.1 - by.0 >= span {
                    held = true;
                    break 'search;
                }
            }
        }
        if held {
            for &(x, y) in &cells {
                self.seen[self.index(x, y)] = anchored;
            }
            return None;
        }
        Some(cells)
    }

    /// The solid cells of a collider tile, one bit per cell, a word per row.
    pub fn tile_mask(&self, tx: i32, ty: i32) -> [u32; TILE as usize] {
        std::array::from_fn(|y| {
            let start = self.index(tx * TILE, ty * TILE + y as i32);
            let row = &self.cells[start..start + TILE as usize];
            row.iter().rev().fold(0, |m, c| m << 1 | (FACTS[(c >> 8) as usize & 255] & F_FIRM != 0) as u32)
        })
    }
}

/// Covers the set bits of a mask with rectangles `(x, y, w, h)`, greedily.
pub fn rectangles(rows: &mut [u128]) -> Vec<(i32, i32, i32, i32)> {
    let mut out = Vec::new();
    for y in 0..rows.len() {
        while rows[y] != 0 {
            let x = rows[y].trailing_zeros();
            let w = (rows[y] >> x).trailing_ones();
            let run = if w == 128 { u128::MAX } else { ((1 << w) - 1) << x };
            let mut h = 0;
            while y + h < rows.len() && rows[y + h] & run == run {
                rows[y + h] &= !run;
                h += 1;
            }
            out.push((x as i32, y as i32, w as i32, h as i32));
        }
    }
    out
}
