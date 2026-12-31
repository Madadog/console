//! Everybody there is, in numbers: the kinds, the great one of each, and the
//! marks that set some apart.

use crate::tricks::Effect;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Kind {
    Slime,
    Bat,
    Skeleton,
    Archer,
    Guard,
    Imp,
    Bomber,
    Brute,
    Golem,
    Spider,
    Wraith,
    Burrower,
    Mimic,
    Shaman,
    Frost,
    Sporeling,
    Sentry,
    Hound,
    Coil,
    Scarab,
    Husk,
    Dervish,
    // Below the last layer that has a name.
    Reaver,
    Gazer,
    Gravecaller,
    Juggernaut,
    Stalker,
    // Who guard the ways down.
    Warden,
    Glutton,
    Queen,
    Worm,
    Smelter,
    Engine,
    King,
    /// A piece of the worm behind its head, and an egg of the queen's.
    Link,
    Egg,
    // Who lives under the open sky: see `wilds.rs`.
    Wolf,
    Boar,
    Crow,
    Lurker,
    Skate,
    Wisp,
    Troll,
    Wight,
    Deer,
    Hare,
    Bird,
}

pub const KINDS: [Kind; 47] = [
    Kind::Slime, Kind::Bat, Kind::Skeleton, Kind::Archer, Kind::Guard, Kind::Imp, Kind::Bomber, Kind::Brute, Kind::Golem,
    Kind::Spider, Kind::Wraith, Kind::Burrower, Kind::Mimic, Kind::Shaman, Kind::Frost, Kind::Sporeling, Kind::Sentry, Kind::Hound,
    Kind::Coil, Kind::Scarab, Kind::Husk, Kind::Dervish, Kind::Reaver, Kind::Gazer, Kind::Gravecaller, Kind::Juggernaut, Kind::Stalker,
    Kind::Warden, Kind::Glutton, Kind::Queen, Kind::Worm, Kind::Smelter, Kind::Engine, Kind::King, Kind::Link, Kind::Egg,
    Kind::Wolf, Kind::Boar, Kind::Crow, Kind::Lurker, Kind::Skate, Kind::Wisp, Kind::Troll, Kind::Wight, Kind::Deer, Kind::Hare, Kind::Bird,
];

/// Who comes only below the last named layer.
pub const FIENDS: [Kind; 5] = [Kind::Reaver, Kind::Gazer, Kind::Gravecaller, Kind::Juggernaut, Kind::Stalker];

#[derive(Clone, Copy)]
pub struct Kit {
    pub name: &'static str,
    /// Who did it, once the player is dead.
    pub by: &'static str,
    pub r: f32,
    pub h: f32,
    pub hp: f32,
    pub speed: f32,
    pub dmg: f32,
    pub reach: f32,
    /// Ticks between raising the arm and the blow.
    pub wind: u32,
    /// How little a shove moves it.
    pub weight: f32,
}

/// What makes a great one more than its kin: its name, and how many times the
/// size, the health, the bite and the speed.
#[derive(Clone, Copy)]
pub struct Great {
    pub name: &'static str,
    pub by: &'static str,
    pub size: f32,
    pub hp: f32,
    pub bite: f32,
    pub speed: f32,
}

/// How much further great ones reach.
const REACH: f32 = 1.3;

/// What sets a stronger foe apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Elite {
    Swift,
    Armored,
    /// Trails fire, and burns whoever it hits.
    Molten,
    /// Goes off a moment after it dies.
    Volatile,
    /// Heals by hitting.
    Vampiric,
    /// Chills whoever it hits, and freezes water.
    Frosted,
    /// Becomes two when it dies.
    Splitting,
}

pub const ELITES: [Elite; 7] = [Elite::Swift, Elite::Armored, Elite::Molten, Elite::Volatile, Elite::Vampiric, Elite::Frosted, Elite::Splitting];

impl Elite {
    pub fn text(self) -> (&'static str, u32) {
        match self {
            Elite::Swift => ("SWIFT", 0xF0F060),
            Elite::Armored => ("ARMORED", 0xA0B0C8),
            Elite::Molten => ("MOLTEN", 0xFF7020),
            Elite::Volatile => ("VOLATILE", 0xFF3030),
            Elite::Vampiric => ("VAMPIRIC", 0xD01060),
            Elite::Frosted => ("FROSTED", 0x60C0FF),
            Elite::Splitting => ("SPLITTING", 0x60F080),
        }
    }
    /// How much more health it has.
    pub fn health(self) -> f32 {
        match self {
            Elite::Swift | Elite::Splitting => 1.5,
            Elite::Volatile => 1.3,
            _ => 2.0,
        }
    }
}

/// How many of a hundred are great ones and how many are elites, at a depth.
/// Below the last named layer it stays as it is there: what elites leave would
/// soon make up for all that is new.
pub fn odds(depth: u32) -> (f32, f32) {
    let d = depth.min(7) as f32;
    if depth < 2 { (0.0, 0.0) } else { ((4.0 * depth as f32).min(32.0), 3.0 + 3.0 * d) }
}

impl Kind {
    pub fn kit(self) -> &'static Kit {
        #[allow(clippy::too_many_arguments)]
        const fn k(name: &'static str, by: &'static str, r: f32, h: f32, hp: f32, speed: f32, dmg: f32, reach: f32, wind: u32, weight: f32) -> Kit {
            Kit { name, by, r, h, hp, speed, dmg, reach, wind, weight }
        }
        static KITS: [Kit; 47] = [
            k("SLIME", "A SLIME", 5.0, 8.0, 26.0, 52.0, 6.0, 10.0, 18, 1.0),
            k("BAT", "A BAT", 3.5, 6.0, 14.0, 63.0, 5.0, 9.0, 20, 0.6),
            k("SKELETON", "A SKELETON", 3.0, 14.0, 36.0, 38.0, 8.0, 15.0, 26, 1.0),
            k("ARCHER", "AN ARCHER", 3.0, 14.0, 26.0, 34.0, 6.0, 130.0, 42, 1.0),
            k("GUARD", "A GUARD", 3.5, 16.0, 46.0, 29.0, 9.0, 20.0, 30, 1.5),
            k("IMP", "AN IMP", 3.0, 13.0, 28.0, 39.0, 5.5, 105.0, 34, 0.9),
            k("BOMBER", "A BOMBER", 3.0, 14.0, 24.0, 48.0, 22.0, 13.0, 40, 1.0),
            k("BRUTE", "A BRUTE", 6.0, 21.0, 105.0, 29.0, 15.0, 20.0, 38, 3.0),
            k("GOLEM", "A GOLEM", 6.5, 24.0, 90.0, 20.0, 14.0, 21.0, 42, 5.0),
            k("SPIDER", "A SPIDER", 5.0, 8.0, 22.0, 46.0, 7.0, 12.0, 22, 0.9),
            k("WRAITH", "A WRAITH", 3.5, 14.0, 30.0, 36.0, 10.0, 10.0, 32, 0.8),
            k("BURROWER", "A BURROWER", 4.5, 9.0, 40.0, 40.0, 10.0, 13.0, 20, 1.3),
            k("MIMIC", "A MIMIC", 5.0, 9.0, 70.0, 48.0, 14.0, 14.0, 22, 2.0),
            k("SHAMAN", "A SHAMAN", 3.0, 14.0, 28.0, 31.0, 7.5, 115.0, 32, 0.9),
            k("FROST WITCH", "A FROST WITCH", 3.0, 15.0, 30.0, 30.0, 6.5, 115.0, 30, 0.9),
            k("SPORELING", "A SPORELING", 4.0, 13.0, 32.0, 26.0, 7.0, 24.0, 34, 1.2),
            k("SENTRY", "A SENTRY", 4.5, 8.0, 26.0, 0.0, 6.0, 135.0, 40, 2.0),
            k("CLOCKWORK HOUND", "A CLOCKWORK HOUND", 4.5, 10.0, 36.0, 58.0, 9.0, 12.0, 26, 1.5),
            k("WALKING COIL", "A WALKING COIL", 4.0, 16.0, 58.0, 24.0, 11.0, 38.0, 64, 2.0),
            k("SCARAB", "A SCARAB", 2.5, 4.5, 9.0, 52.0, 3.0, 7.0, 14, 0.4),
            k("HUSK", "A HUSK", 3.0, 14.0, 38.0, 25.0, 9.5, 15.0, 36, 1.0),
            k("DERVISH", "A DERVISH", 4.0, 16.0, 38.0, 46.0, 7.0, 62.0, 28, 0.9),
            k("REAVER", "A REAVER", 4.0, 19.0, 105.0, 42.0, 11.0, 22.0, 26, 2.5),
            k("GAZER", "A GAZER", 6.5, 13.0, 60.0, 36.0, 12.0, 150.0, 50, 1.5),
            k("GRAVECALLER", "A GRAVECALLER", 3.5, 16.0, 62.0, 30.0, 9.0, 130.0, 48, 1.0),
            k("JUGGERNAUT", "A JUGGERNAUT", 8.0, 24.0, 200.0, 21.0, 17.0, 24.0, 38, 6.0),
            k("STALKER", "A STALKER", 3.0, 15.0, 50.0, 54.0, 9.5, 14.0, 24, 1.0),
            k("THE WARDEN", "THE WARDEN", 7.0, 29.0, 460.0, 33.0, 13.0, 29.0, 34, 9.0),
            k("THE GLUTTON", "THE GLUTTON", 12.0, 20.0, 480.0, 40.0, 11.0, 22.0, 36, 10.0),
            k("THE BROOD QUEEN", "THE BROOD QUEEN", 10.0, 17.0, 520.0, 42.0, 11.0, 26.0, 30, 9.0),
            k("THE WORM", "THE WORM", 7.0, 14.0, 540.0, 60.0, 12.0, 24.0, 40, 12.0),
            k("THE SMELTER", "THE SMELTER", 9.0, 33.0, 560.0, 24.0, 13.0, 28.0, 40, 14.0),
            k("THE ENGINE", "THE ENGINE", 15.0, 44.0, 620.0, 0.0, 12.0, 30.0, 40, 1000.0),
            k("THE HOLLOW KING", "THE HOLLOW KING", 5.0, 30.0, 900.0, 40.0, 15.0, 34.0, 30, 7.0),
            k("THE WORM", "THE WORM", 6.0, 12.0, 1.0, 0.0, 9.0, 8.0, 30, 50.0),
            k("AN EGG", "AN EGG", 3.5, 8.0, 12.0, 0.0, 0.0, 0.0, 30, 50.0),
            k("WOLF", "A WOLF", 4.0, 10.0, 26.0, 60.0, 8.0, 12.0, 30, 1.0),
            k("BOAR", "A BOAR", 5.0, 11.0, 64.0, 28.0, 13.0, 12.0, 38, 2.5),
            k("CROW", "A CROW", 3.0, 6.0, 8.0, 56.0, 3.0, 9.0, 26, 0.5),
            k("BOG LURKER", "A BOG LURKER", 6.0, 9.0, 46.0, 18.0, 5.0, 26.0, 36, 2.0),
            k("DUNE SKATE", "A DUNE SKATE", 6.0, 5.0, 34.0, 46.0, 10.0, 12.0, 36, 1.2),
            k("ASH WISP", "AN ASH WISP", 3.5, 9.0, 18.0, 34.0, 8.0, 10.0, 38, 0.7),
            k("TROLL", "A TROLL", 7.0, 26.0, 130.0, 20.0, 14.0, 23.0, 44, 4.0),
            k("WIGHT", "A WIGHT", 3.5, 16.0, 42.0, 28.0, 12.0, 19.0, 32, 1.2),
            k("DEER", "A DEER", 4.0, 15.0, 20.0, 78.0, 0.0, 0.0, 30, 1.2),
            k("HARE", "A HARE", 2.0, 5.0, 5.0, 68.0, 0.0, 0.0, 30, 0.4),
            k("BIRD", "A BIRD", 1.8, 4.0, 3.0, 52.0, 0.0, 0.0, 30, 0.3),
        ];
        &KITS[self as usize]
    }

    /// The great one of a kind, if there is one.
    pub fn great(self) -> Option<Great> {
        let (name, by, size, hp, bite, speed) = match self {
            Kind::Slime => ("GRAVE OOZE", "A GRAVE OOZE", 1.55, 2.6, 1.3, 0.95),
            Kind::Skeleton => ("BONE CHAMPION", "A BONE CHAMPION", 1.4, 2.6, 1.3, 0.95),
            Kind::Bat => ("BLOOD BAT", "A BLOOD BAT", 1.6, 3.2, 1.5, 0.95),
            Kind::Imp => ("FIEND", "A FIEND", 1.4, 2.6, 1.2, 0.9),
            Kind::Brute => ("ETTIN", "AN ETTIN", 1.25, 2.0, 1.15, 0.9),
            Kind::Archer => ("DEADEYE", "A DEADEYE", 1.35, 2.6, 1.2, 0.95),
            Kind::Spider => ("WIDOW", "A WIDOW", 1.55, 2.8, 1.3, 0.95),
            Kind::Bomber => ("SAPPER", "A SAPPER", 1.35, 2.6, 1.2, 0.9),
            Kind::Wraith => ("DREAD", "A DREAD", 1.5, 2.6, 1.3, 0.95),
            Kind::Golem => ("COLOSSUS", "A COLOSSUS", 1.3, 2.0, 1.15, 0.9),
            Kind::Burrower => ("GREAT BORER", "A GREAT BORER", 1.5, 2.4, 1.3, 0.95),
            Kind::Mimic => ("STRONGBOX", "A STRONGBOX", 1.35, 2.2, 1.2, 0.95),
            Kind::Guard => ("PALADIN", "A PALADIN", 1.35, 2.3, 1.3, 0.9),
            Kind::Shaman => ("HIGH SHAMAN", "A HIGH SHAMAN", 1.4, 2.6, 1.2, 0.95),
            Kind::Frost => ("WINTER QUEEN", "A WINTER QUEEN", 1.4, 2.6, 1.2, 0.95),
            Kind::Sporeling => ("ELDERCAP", "AN ELDERCAP", 1.6, 2.6, 1.3, 0.9),
            Kind::Sentry => ("BALLISTA", "A BALLISTA", 1.5, 2.6, 1.2, 1.0),
            Kind::Hound => ("CLOCKWORK LION", "A CLOCKWORK LION", 1.45, 2.4, 1.3, 0.95),
            Kind::Coil => ("STORM COIL", "A STORM COIL", 1.45, 2.2, 1.25, 0.9),
            Kind::Scarab => ("SCARAB KING", "A SCARAB KING", 1.9, 6.0, 2.0, 0.85),
            Kind::Husk => ("PHARAOH", "A PHARAOH", 1.4, 2.2, 1.3, 1.05),
            Kind::Dervish => ("SANDSTORM", "A SANDSTORM", 1.45, 2.3, 1.3, 0.95),
            Kind::Wolf => ("DIRE WOLF", "A DIRE WOLF", 1.45, 2.8, 1.35, 0.95),
            Kind::Boar => ("GREAT TUSKER", "A GREAT TUSKER", 1.5, 2.4, 1.25, 0.95),
            Kind::Crow => ("VULTURE", "A VULTURE", 1.6, 4.0, 2.0, 0.95),
            Kind::Lurker => ("MIRE MAW", "A MIRE MAW", 1.45, 2.4, 1.3, 1.0),
            Kind::Skate => ("DUNE SHARK", "A DUNE SHARK", 1.5, 2.6, 1.3, 1.05),
            Kind::Wisp => ("PYRE", "A PYRE", 1.6, 3.0, 1.3, 0.95),
            Kind::Troll => ("FROST GIANT", "A FROST GIANT", 1.25, 2.0, 1.15, 0.95),
            Kind::Wight => ("BARROW KING", "A BARROW KING", 1.4, 2.4, 1.25, 1.0),
            _ => return None,
        };
        Some(Great { name, by, size, hp, bite, speed })
    }

    /// Whether it shrugs an effect off.
    pub fn immune(self, e: Effect) -> bool {
        use Kind::*;
        let bones = matches!(self, Skeleton | Archer | King | Gravecaller);
        let stuff = matches!(self, Golem | Smelter | Engine | Sentry | Hound | Coil | Juggernaut);
        match e {
            Effect::Burn => matches!(self, Imp | Smelter | Golem | Engine | Wraith | Reaver | Wisp),
            Effect::Poison => bones || stuff || matches!(self, Wraith | Husk | Spider | Queen | Egg | Sporeling | Wisp | Wight),
            Effect::Bleed => bones || stuff || matches!(self, Slime | Glutton | Wraith | Husk | Dervish | Egg | Sporeling | Wisp | Wight),
            Effect::Raw => matches!(self, Slime | Glutton),
            Effect::Chill => matches!(self, Frost),
            Effect::Shock => false,
        }
    }
    pub fn boss(self) -> bool {
        matches!(self, Kind::Warden | Kind::Smelter | Kind::King | Kind::Glutton | Kind::Queen | Kind::Worm | Kind::Engine)
    }
    /// Gets about without its feet.
    pub fn flies(self) -> bool {
        matches!(self, Kind::Bat | Kind::Wraith | Kind::Gazer | Kind::Wisp)
    }
    /// Part of somebody else, or not worth anything.
    pub fn thing(self) -> bool {
        matches!(self, Kind::Link | Kind::Egg)
    }
}

/// The numbers of one of a kind, great or not.
pub fn kit_of(kind: Kind, great: bool) -> Kit {
    let k = *kind.kit();
    match kind.great().filter(|_| great) {
        Some(g) => Kit {
            name: g.name, by: g.by, r: k.r * g.size, h: k.h * g.size, hp: k.hp * g.hp, speed: k.speed * g.speed, dmg: k.dmg * g.bite,
            reach: k.reach * if k.reach < 40.0 { REACH } else { 1.0 }, weight: k.weight * 2.8, ..k
        },
        None => k,
    }
}
