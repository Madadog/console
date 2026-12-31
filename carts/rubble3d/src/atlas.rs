//! Where everything lies: seven lands side by side under the open sky, and
//! under each of them layer upon layer. Depth 0 is the land itself. Which land
//! it is goes with the seed, in the bits above the run's own, so that whatever
//! is made from a seed is another thing under each land.

use crate::foes::Kind;
use crate::gen::LAST;
use crate::maths::*;

/// Lands across, and the one a run begins in.
pub const LANDS: usize = 7;
pub const HOME: usize = 3;
const BITS: u32 = 24;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Land {
    Peaks,
    Barrows,
    Wood,
    Vale,
    Mire,
    Dunes,
    Cinders,
}

pub const ALL: [Land; LANDS] = [Land::Peaks, Land::Barrows, Land::Wood, Land::Vale, Land::Mire, Land::Dunes, Land::Cinders];

impl Land {
    pub fn name(self) -> &'static str {
        match self {
            Land::Peaks => "THE PALE PEAKS",
            Land::Barrows => "THE BARROWS",
            Land::Wood => "GLOAMWOOD",
            Land::Vale => "THE VALE",
            Land::Mire => "THE MIRE",
            Land::Dunes => "THE DUNES",
            Land::Cinders => "THE CINDERS",
        }
    }

    /// Which of the biomes is right under it, and which else is common further
    /// down.
    fn biomes(self) -> (usize, usize) {
        match self {
            Land::Peaks => (5, 1),
            Land::Barrows => (4, 0),
            Land::Wood => (6, 1),
            Land::Vale => (0, 1),
            Land::Mire => (2, 6),
            Land::Dunes => (8, 4),
            Land::Cinders => (3, 7),
        }
    }

    /// Who strays out of the way down into the daylight.
    pub fn strays(self) -> Kind {
        match self {
            Land::Peaks => Kind::Frost,
            Land::Barrows | Land::Vale => Kind::Skeleton,
            Land::Wood => Kind::Sporeling,
            Land::Mire => Kind::Slime,
            Land::Dunes => Kind::Husk,
            Land::Cinders => Kind::Imp,
        }
    }
}

/// The land of a seed. One without any is at home.
pub fn number(seed: u32) -> usize {
    (HOME + (seed >> BITS & 7) as usize) % LANDS
}
pub fn land(seed: u32) -> Land {
    ALL[number(seed)]
}
/// The seed of the whole world that this is one of.
pub fn world(seed: u32) -> u32 {
    seed & ((1 << BITS) - 1)
}
/// The same world's seed, for another land.
pub fn within(seed: u32, land: usize) -> u32 {
    world(seed) | (((land + LANDS - HOME) % LANDS) as u32) << BITS
}

/// How strong whoever lives in a place is, as a layer's number.
pub fn strength(depth: u32, seed: u32) -> u32 {
    if depth > 0 { depth } else { 1 + number(seed).abs_diff(HOME) as u32 / 2 }
}

/// What a place is called.
pub fn title(depth: u32, seed: u32) -> String {
    if depth == 0 { land(seed).name().into() } else { crate::gen::den(depth, seed).name.into() }
}

fn roll(depth: u32, seed: u32, what: i32) -> usize {
    (hash(number(seed) as i32 * 16 + what, depth as i32, world(seed) as i32 ^ 0xA71A5) >> 8 & 0xFFFF) as usize
}

/// Which biome a layer is of. The first is of a piece with the land above it;
/// further down anything may turn up, but not twice running.
pub fn biome_at(depth: u32, seed: u32) -> usize {
    let (own, other) = land(seed).biomes();
    if depth <= 1 {
        return own;
    }
    if number(seed) == HOME {
        if depth % LAST == 0 {
            return 9;
        }
        // All nine in a row before one comes again.
        let mut all: Vec<usize> = (0..9).collect();
        let mut rng = Rng::new(seed as u64 * 977 + (depth / 9) as u64);
        for k in (1..all.len()).rev() {
            all.swap(k, rng.int(0, k as i32 + 1) as usize);
        }
        return all[(depth % 9) as usize];
    }
    let r = roll(depth, seed, 0);
    let b = match r % 100 {
        0..=29 => own,
        30..=54 => other,
        _ => r / 100 % 9,
    };
    if b == biome_at(depth - 1, seed) { (b + 1 + r / 100 % 8) % 9 } else { b }
}

/// Who guards the way out of a layer: one of two, but for the last. There is
/// only one throne, and it is under the land where one began.
pub fn guard(depth: u32, seed: u32) -> Option<Kind> {
    let h = hash(depth as i32, 77, seed as i32) >> 5;
    let of = |v: &[Kind]| Some(v[h as usize % v.len()]);
    match depth {
        1 => of(&[Kind::Warden, Kind::Glutton]),
        3 => of(&[Kind::Queen, Kind::Worm]),
        5 => of(&[Kind::Smelter, Kind::Engine]),
        0 => None,
        d if d % LAST == 0 && number(seed) == HOME => Some(Kind::King),
        d if d >= LAST && d % 2 == 1 => of(&[Kind::Warden, Kind::Glutton, Kind::Queen, Kind::Worm, Kind::Smelter, Kind::Engine]),
        _ => None,
    }
}
