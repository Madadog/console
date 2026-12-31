//! What the player carries: classes, boons, mods for the weapon and tools, and
//! how strong they make them. The numbers are here and in `ladder.rs`; what they
//! do is in `player.rs`, `tricks.rs` and `run.rs`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Sword,
    Dagger,
    Hammer,
    Spear,
    Bow,
    Staff,
    Pick,
    Flail,
    Mason,
}

pub const CLASSES: [Class; 9] = [
    Class::Sword, Class::Dagger, Class::Hammer, Class::Spear, Class::Bow, Class::Staff, Class::Pick, Class::Flail, Class::Mason,
];

pub struct Stats {
    pub name: &'static str,
    pub blurb: &'static str,
    pub special: &'static str,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    /// How far the weapon reaches, and half the arc it sweeps.
    pub reach: f32,
    pub arc: f32,
    /// Ticks before the blow lands, while it does, and after.
    pub windup: u32,
    pub swing: u32,
    pub recover: u32,
    /// Hardest stuff a plain blow breaks.
    pub power: u8,
    pub shove: f32,
    pub air_jumps: i32,
    /// Ticks between specials.
    pub cooldown: u32,
    /// How much of what a mod does comes with each blow: less for quick ones.
    pub dose: f32,
}

impl Class {
    pub fn stats(self) -> &'static Stats {
        const S: [Stats; 9] = [
            Stats {
                name: "SWORD", blurb: "SLICES CRATES, BEAMS AND CHAINS CLEAN THROUGH", special: "CRESCENT: A FLYING CUT",
                hp: 65.0, speed: 86.0, damage: 10.0, reach: 25.0, arc: 1.1, windup: 4, swing: 7, recover: 9, power: 2, shove: 90.0, air_jumps: 0, cooldown: 150, dose: 1.0,
            },
            Stats {
                name: "DAGGER", blurb: "QUICK. TRIPLE DAMAGE FROM BEHIND, AND A SECOND JUMP", special: "SHADOWSTEP: THROUGH FOES, AND DAZE THEM",
                hp: 56.0, speed: 101.0, damage: 5.6, reach: 18.0, arc: 0.8, windup: 1, swing: 4, recover: 5, power: 2, shove: 40.0, air_jumps: 1, cooldown: 90, dose: 0.5,
            },
            Stats {
                name: "HAMMER", blurb: "SLOW. CRACKS STONE AND SENDS BOULDERS FLYING", special: "QUAKE: SHATTER THE GROUND AROUND YOU",
                hp: 95.0, speed: 76.0, damage: 23.0, reach: 25.0, arc: 1.2, windup: 13, swing: 6, recover: 15, power: 3, shove: 230.0, air_jumps: 0, cooldown: 230, dose: 1.6,
            },
            Stats {
                name: "SPEAR", blurb: "LONG THRUSTS THAT KEEP FOES AWAY. NARROW: AIM WELL", special: "THROW: PINS FOES TO A WALL. AGAIN CALLS IT BACK",
                hp: 62.0, speed: 88.0, damage: 12.0, reach: 38.0, arc: 0.2, windup: 6, swing: 5, recover: 11, power: 2, shove: 105.0, air_jumps: 0, cooldown: 70, dose: 1.0,
            },
            Stats {
                name: "BOW", blurb: "HOLD TO DRAW. ARROWS DROP, CUT CHAINS AND CATCH FIRE", special: "RAIN: ARROWS FALL WHERE YOU AIM",
                hp: 54.0, speed: 91.0, damage: 13.0, reach: 300.0, arc: 0.1, windup: 24, swing: 2, recover: 7, power: 2, shove: 50.0, air_jumps: 0, cooldown: 210, dose: 1.1,
            },
            Stats {
                name: "STAFF", blurb: "BOLTS OF FIRE, FROST, ACID OR SAND, WHICH STAY BEHIND", special: "POUR: A STREAM OF IT, THEN THE NEXT ELEMENT",
                hp: 50.0, speed: 84.0, damage: 9.5, reach: 260.0, arc: 0.1, windup: 7, swing: 2, recover: 14, power: 1, shove: 60.0, air_jumps: 0, cooldown: 200, dose: 1.0,
            },
            Stats {
                name: "PICK", blurb: "WEAK, BUT EATS THROUGH ROCK. STARTS WITH 5 BOMBS", special: "DRILL: DASH THROUGH ROCK AND FOES",
                hp: 76.0, speed: 86.0, damage: 8.4, reach: 23.0, arc: 0.9, windup: 4, swing: 5, recover: 8, power: 3, shove: 80.0, air_jumps: 0, cooldown: 130, dose: 0.9,
            },
            Stats {
                name: "FLAIL", blurb: "HOLD TO SPIN THE BALL UP, LET GO TO LET IT FLY, THROUGH STONE AT FULL SPIN", special: "HAUL: BITES AND YANKS. THE LIGHT COME TO YOU, YOU GO TO THE HEAVY",
                hp: 64.0, speed: 83.0, damage: 13.0, reach: 60.0, arc: 1.4, windup: 5, swing: 8, recover: 12, power: 3, shove: 140.0, air_jumps: 0, cooldown: 200, dose: 1.2,
            },
            Stats {
                name: "MASON", blurb: "TEARS BLOCKS OUT OF WALLS AND FLOORS, AND THROWS THEM. HARD STONE HITS HARD", special: "WALL: RISES WHERE YOU AIM, AND THROWS UP WHO STANDS THERE",
                hp: 68.0, speed: 85.0, damage: 13.0, reach: 34.0, arc: 0.9, windup: 10, swing: 3, recover: 14, power: 2, shove: 120.0, air_jumps: 0, cooldown: 190, dose: 1.1,
            },
        ];
        &S[self as usize]
    }
    /// Whether it does its work from afar.
    pub fn shoots(self) -> bool {
        matches!(self, Class::Bow | Class::Staff | Class::Flail | Class::Mason)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    Fire,
    Frost,
    Acid,
    Sand,
}

pub const ELEMENTS: [Element; 4] = [Element::Fire, Element::Frost, Element::Acid, Element::Sand];

impl Element {
    pub fn next(self) -> Element {
        ELEMENTS[(self as usize + 1) % 4]
    }
    pub fn name(self) -> &'static str {
        ["FIRE", "FROST", "ACID", "SAND"][self as usize]
    }
    pub fn rgb(self) -> u32 {
        [0xFF8030, 0x90D8FF, 0xA0F050, 0xE8C880][self as usize]
    }
}

/// Damage is multiplied by this at each level, and health grows by so much.
pub const DAMAGE: f32 = 1.07;
pub const HEALTH: f32 = 6.0;
/// The share of all health that a new level heals.
pub const HEAL: f32 = 0.3;
/// Chance of a critical hit, and what it multiplies.
pub const CRIT: (f32, f32) = (0.04, 2.0);

/// Experience it takes to go up from `level`.
pub fn need(level: u32) -> f32 {
    let n = (level - 1) as f32;
    160.0 + 65.0 * n + 14.0 * n * n
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boon {
    Vigor,
    Edge,
    Swift,
    Leech,
    Breaker,
    Feather,
    Focus,
    Ward,
    Eye,
    Thorns,
    Armour,
    SecondWind,
    Dash,
    Pockets,
    Gilt,
    Crusher,
    FireHeart,
    Streak,
    Ghost,
    Giant,
    Luck,
    Blight,
    Sapper,
    Opener,
    Diver,
    Scholar,
    Regrowth,
    Riposte,
}

pub const BOONS: [Boon; 28] = [
    Boon::Vigor, Boon::Edge, Boon::Swift, Boon::Leech, Boon::Breaker, Boon::Feather, Boon::Focus, Boon::Ward, Boon::Eye, Boon::Thorns,
    Boon::Armour, Boon::SecondWind, Boon::Dash, Boon::Pockets, Boon::Gilt, Boon::Crusher, Boon::FireHeart, Boon::Streak, Boon::Ghost,
    Boon::Giant, Boon::Luck, Boon::Blight, Boon::Sapper, Boon::Opener, Boon::Diver, Boon::Scholar, Boon::Regrowth, Boon::Riposte,
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Rarity {
    Common,
    Rare,
    Epic,
}

impl Rarity {
    pub fn name(self) -> &'static str {
        ["COMMON", "RARE", "EPIC"][self as usize]
    }
}

/// What each stack of a boon is worth, where a number is all there is to it.
pub mod worth {
    pub const VIGOR: f32 = 20.0;
    pub const EDGE: f32 = 0.18;
    pub const SWIFT: f32 = 0.1;
    pub const LEECH: f32 = 1.5;
    /// How much harder rubble is shoved.
    pub const BREAKER: f32 = 0.3;
    /// What is left of the wait for a special, and of what fire and acid do.
    pub const FOCUS: f32 = 0.75;
    pub const WARD: f32 = 0.4;
    pub const EYE: f32 = 0.1;
    pub const EYE_BY: f32 = 0.25;
    pub const THORNS: f32 = 1.5;
    pub const ARMOUR: f32 = 0.87;
    pub const WIND: f32 = 0.4;
    /// Coins per 1% of damage, and the most it can come to for one stack.
    pub const GILT: (f32, f32) = (6.0, 0.35);
    pub const CRUSHER: f32 = 1.0;
    /// The part of that which goes for the blocks a mason throws.
    pub const BLOCKS: f32 = 0.35;
    /// Health back per second in flames.
    pub const HEART: f32 = 5.0;
    pub const STREAK: (f32, i32) = (0.06, 8);
    /// Ticks for which nobody who was hit is hit again, and those that are added.
    pub const SAFE: i32 = 36;
    pub const GHOST: i32 = 24;
    /// Chances in 100 of an epic card, and what luck adds to that and to drops.
    pub const EPIC: i32 = 9;
    pub const LUCK: (i32, i32) = (9, 6);
    pub const GIANT: f32 = 0.35;
    pub const BLIGHT: f32 = 0.5;
    pub const SAPPER: f32 = 0.35;
    pub const OPENER: f32 = 0.6;
    pub const DIVER: f32 = 0.3;
    pub const SCHOLAR: f32 = 0.3;
    /// Health back per second.
    pub const REGROWTH: f32 = 0.18;
    pub const RIPOSTE: f32 = 0.7;
}

impl Boon {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Boon::Vigor => ("VIGOR", "MORE HEALTH, AND YOU HEAL AS MUCH AT ONCE"),
            Boon::Edge => ("EDGE", "YOU HIT HARDER"),
            Boon::Swift => ("SWIFT", "FASTER, ON FOOT AND IN HAND"),
            Boon::Leech => ("LEECH", "EVERY KILL HEALS YOU"),
            Boon::Breaker => ("BREAKER", "BREAK HARDER THINGS, SHOVE THEM HARDER"),
            Boon::Feather => ("FEATHER", "MORE JUMPS IN THE AIR"),
            Boon::Focus => ("FOCUS", "YOUR SPECIAL IS BACK SOONER"),
            Boon::Ward => ("WARD", "FIRE, LAVA AND ACID HURT YOU LESS"),
            Boon::Eye => ("KEEN EYE", "MORE CRITICAL HITS, AND THEY HURT MORE"),
            Boon::Thorns => ("THORNS", "WHOEVER HURTS YOU IS HURT BACK"),
            Boon::Armour => ("ARMOUR", "BLOWS HURT YOU LESS"),
            Boon::SecondWind => ("SECOND WIND", "ONCE A LAYER, DEATH IS PUT OFF"),
            Boon::Dash => ("FLEET", "MORE DODGES BEFORE YOU NEED A REST"),
            Boon::Pockets => ("DEEP POCKETS", "TOOLS COME WITH MORE USES, EACH TIME"),
            Boon::Gilt => ("GILDED HAND", "COINS YOU CARRY ADD DAMAGE"),
            Boon::Crusher => ("AVALANCHE", "RUBBLE HURTS FOES MORE"),
            Boon::FireHeart => ("FIRE HEART", "FLAMES HEAL YOU. LAVA STILL WILL NOT"),
            Boon::Streak => ("BLOODLUST", "EACH KILL ADDS DAMAGE FOR A WHILE"),
            Boon::Ghost => ("GHOST", "HIT, YOU CAN'T BE HIT AGAIN FOR LONGER"),
            Boon::Giant => ("GIANT SLAYER", "HIT HARDER AT BOSSES, ELITES AND THE BIG"),
            Boon::Luck => ("LUCK", "RARER CARDS, MORE LOOT"),
            Boon::Blight => ("BLIGHT", "FIRE, POISON AND WOUNDS YOU DEAL HURT MORE"),
            Boon::Sapper => ("SAPPER", "BIGGER BLASTS, AND YOURS HARDLY HURT YOU"),
            Boon::Opener => ("FIRST BLOOD", "HIT HARDER AT THE UNHURT"),
            Boon::Diver => ("DIVER", "HIT HARDER WHILE IN THE AIR"),
            Boon::Scholar => ("SCHOLAR", "LEARN MORE FROM EVERY KILL"),
            Boon::Regrowth => ("REGROWTH", "HEAL SLOWLY, ALL THE TIME"),
            Boon::Riposte => ("RIPOSTE", "THE NEXT BLOW AFTER A DODGE HITS HARDER"),
        }
    }

    /// How rare it is, and how many times it can be taken.
    pub fn rank(self) -> (Rarity, u8) {
        use Rarity::*;
        match self {
            Boon::Vigor => (Common, 6),
            Boon::Edge => (Common, 5),
            Boon::Swift => (Common, 4),
            Boon::Leech => (Common, 3),
            Boon::Breaker => (Rare, 2),
            Boon::Feather => (Rare, 2),
            Boon::Focus => (Common, 3),
            Boon::Ward => (Common, 2),
            Boon::Eye => (Common, 4),
            Boon::Thorns => (Common, 3),
            Boon::Armour => (Common, 4),
            Boon::SecondWind => (Epic, 1),
            Boon::Dash => (Rare, 2),
            Boon::Pockets => (Common, 2),
            Boon::Gilt => (Rare, 2),
            Boon::Crusher => (Rare, 3),
            Boon::FireHeart => (Epic, 1),
            Boon::Streak => (Rare, 2),
            Boon::Ghost => (Rare, 2),
            Boon::Giant => (Rare, 2),
            Boon::Luck => (Rare, 2),
            Boon::Blight => (Rare, 3),
            Boon::Sapper => (Rare, 2),
            Boon::Opener => (Common, 2),
            Boon::Diver => (Common, 2),
            Boon::Scholar => (Common, 1),
            Boon::Regrowth => (Rare, 2),
            Boon::Riposte => (Common, 2),
        }
    }
}

// ------------------------------------------------------------------------ mods

/// Something fitted to the weapon. The same one can be fitted up to three
/// times, and is stronger each time.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mod {
    /// Blows set fire.
    Flaming,
    /// Blows chill, and in the end freeze.
    Frost,
    Venom,
    /// Blows shock; the spark jumps to others, further through water.
    Storm,
    Serrated,
    /// Every third blow goes off like a small keg.
    Blasting,
    Long,
    Heavy,
    Quick,
    /// Each blow is followed by a ghost of itself.
    Echo,
    /// Drags coins and loose bodies along.
    Magnet,
    /// Splashes acid.
    Caustic,
    /// Kills burst into shards.
    Shatter,
    /// Stronger the less health is left.
    Berserk,
    /// Finishes off the badly hurt.
    Reaper,
    Drinker,
    /// Each blow looses more: extra arrows and bolts, or small flying cuts.
    Forked,
    Keen,
    /// Blows bite holes in rock.
    Delving,
    /// Knocks coins out of people.
    Gilded,
}

pub const MODS: [Mod; 20] = [
    Mod::Flaming, Mod::Frost, Mod::Venom, Mod::Storm, Mod::Serrated, Mod::Blasting, Mod::Long, Mod::Heavy,
    Mod::Quick, Mod::Echo, Mod::Magnet, Mod::Caustic, Mod::Shatter, Mod::Berserk, Mod::Reaper, Mod::Drinker,
    Mod::Forked, Mod::Keen, Mod::Delving, Mod::Gilded,
];

/// The most of one mod that a weapon takes.
pub const MOD_MAX: u8 = 3;

impl Mod {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Mod::Flaming => ("FLAMING", "BLOWS SET FIRE TO FOES, OIL AND WOOD"),
            Mod::Frost => ("FROST", "4S OF CHILL FREEZE A FOE. WATER TURNS TO ICE"),
            Mod::Venom => ("VENOM", "BLOWS POISON, AND EACH ADDS TO IT"),
            Mod::Storm => ("STORM", "SPARKS JUMP BETWEEN FOES, FURTHER IF WET"),
            Mod::Serrated => ("SERRATED", "FOES BLEED, WORSE WHEN THEY MOVE. BLOWS ADD UP"),
            Mod::Blasting => ("BLASTING", "EVERY THIRD BLOW BLOWS UP"),
            Mod::Long => ("LONG", "REACHES FURTHER. SHOTS GO THROUGH FOES"),
            Mod::Heavy => ("HEAVY", "HARDER, SLOWER BLOWS. SMASHES THE FROZEN"),
            Mod::Quick => ("QUICK", "FASTER BLOWS"),
            Mod::Echo => ("ECHO", "A GHOST REPEATS EVERY BLOW"),
            Mod::Magnet => ("MAGNET", "PULLS COINS AND RUBBLE INTO YOUR BLOWS"),
            Mod::Caustic => ("CAUSTIC", "SPLASHES REAL ACID, WHICH EATS ANYTHING"),
            Mod::Shatter => ("SHATTER", "THE KILLED BURST INTO SHARDS"),
            Mod::Berserk => ("BERSERK", "THE LESS HEALTH LEFT, THE HARDER YOU HIT"),
            Mod::Reaper => ("REAPER", "FINISHES OFF THE BADLY HURT, AND THE POISONED"),
            Mod::Drinker => ("DRINKER", "HEAL BY PART OF THE DAMAGE YOU DEAL"),
            Mod::Forked => ("FORKED", "LOOSES EXTRA SHOTS, OR FLYING CUTS"),
            Mod::Keen => ("KEEN", "MORE CRITICAL HITS"),
            Mod::Delving => ("DELVING", "BLOWS BITE HOLES IN ROCK"),
            Mod::Gilded => ("GILDED", "KNOCKS COINS OUT OF FOES"),
        }
    }

    pub fn rarity(self) -> Rarity {
        match self {
            Mod::Echo | Mod::Forked | Mod::Blasting | Mod::Storm => Rarity::Epic,
            Mod::Shatter | Mod::Reaper | Mod::Drinker | Mod::Berserk | Mod::Frost | Mod::Quick | Mod::Caustic => Rarity::Rare,
            _ => Rarity::Common,
        }
    }
}

// ----------------------------------------------------------------------- tools

/// Things to use up, or to wait for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tool {
    Bomb,
    /// A hook on a chain that bites into walls and bodies.
    Grapple,
    OilFlask,
    FrostFlask,
    AcidVial,
    /// Sets a bridge of beams where it is aimed.
    Planks,
    /// Bores a tunnel.
    Drill,
    /// Swaps places with where it lands.
    Blink,
    /// Draws everything in, then lets go.
    Rift,
    /// Foes go for it instead.
    Decoy,
}

pub const TOOLS: [Tool; 10] = [
    Tool::Bomb, Tool::Grapple, Tool::OilFlask, Tool::FrostFlask, Tool::AcidVial, Tool::Planks, Tool::Drill, Tool::Blink, Tool::Rift, Tool::Decoy,
];

impl Tool {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Tool::Bomb => ("BOMB", "A KEG WITH A FUSE. STRIKE IT AT YOUR PERIL"),
            Tool::Grapple => ("GRAPPLE", "A HOOK AND CHAIN. NEVER USED UP"),
            Tool::OilFlask => ("OIL FLASK", "SPLASHES OIL. NOW FIND A FLAME"),
            Tool::FrostFlask => ("FROST FLASK", "FREEZES WATER, FOES, AND PUTS OUT FIRE"),
            Tool::AcidVial => ("ACID VIAL", "EATS FOES, FLOORS AND WALLS"),
            Tool::Planks => ("PLANKS", "A BRIDGE WHERE YOU AIM, OR UPWARDS, A LADDER"),
            Tool::Drill => ("DRILL", "BORES A TUNNEL THROUGH ROCK"),
            Tool::Blink => ("BLINK STONE", "THROW IT: YOU ARE WHERE IT LANDS"),
            Tool::Rift => ("RIFT", "DRAWS EVERYTHING IN, THEN BURSTS"),
            Tool::Decoy => ("DECOY", "FOES GO FOR IT INSTEAD OF YOU"),
        }
    }

    /// How many come at once.
    pub fn bundle(self) -> u32 {
        match self {
            Tool::Grapple => 1,
            Tool::Bomb | Tool::Planks => 3,
            Tool::Rift | Tool::Decoy => 1,
            _ => 2,
        }
    }

    /// Ticks before a tool can be used again.
    pub fn rest(self) -> u32 {
        match self {
            Tool::Grapple => 40,
            Tool::Drill => 60,
            _ => 20,
        }
    }

    /// What it costs in a shop on the first floor.
    pub fn price(self) -> u32 {
        match self {
            Tool::Grapple => 55,
            Tool::Rift | Tool::Decoy | Tool::Drill => 35,
            _ => 28,
        }
    }
}

