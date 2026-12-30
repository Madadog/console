//! What the player carries: classes, boons, weapon mods and tools, and how
//! strong all of it makes them. The numbers are here; what they do is in
//! `player.rs`, `volley.rs`, `mods.rs` and `tools.rs`.

use crate::ladder::fitted;
use crate::actor::*;
use crate::hang::Grip;
use crate::relics::*;
use crate::status::*;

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

pub const CLASSES: [Class; 9] =
    [Class::Sword, Class::Dagger, Class::Hammer, Class::Spear, Class::Bow, Class::Staff, Class::Pick, Class::Flail, Class::Mason];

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
    pub windup: i32,
    pub swing: i32,
    pub recover: i32,
    /// Hardest material a plain blow breaks.
    pub power: u8,
    pub shove: f32,
    pub air_jumps: i32,
    /// Ticks between specials.
    pub cooldown: i32,
    /// How much of a mod's effect each blow carries: slow blows carry more.
    pub dose: f32,
}

impl Class {
    pub fn stats(self) -> &'static Stats {
        const S: [Stats; 9] = [
            Stats {
                name: "SWORD",
                blurb: "SLICES CRATES, BEAMS AND CHAINS CLEAN THROUGH. A GOOD ALL-ROUNDER.",
                special: "CRESCENT: A SHORT FLYING CUT, SPENT ON THE FIRST FOE IT MEETS.",
                hp: 65.0,
                speed: 98.0,
                damage: 10.0,
                reach: 25.0,
                arc: 1.25,
                windup: 4,
                swing: 7,
                recover: 9,
                power: 2,
                shove: 170.0,
                air_jumps: 0,
                cooldown: 150,
                dose: 1.0,
            },
            Stats {
                name: "DAGGER",
                blurb: "FAST AND LIGHT, WITH A SECOND JUMP. TRIPLE DAMAGE FROM BEHIND.",
                special: "SHADOWSTEP: DASH THROUGH FOES AND DAZE THEM, THEIR BACKS TO YOU. A KILL GIVES IT BACK.",
                hp: 56.0,
                speed: 116.0,
                damage: 5.2,
                reach: 17.0,
                arc: 0.8,
                windup: 1,
                swing: 4,
                recover: 5,
                power: 2,
                shove: 80.0,
                air_jumps: 1,
                cooldown: 80,
                dose: 0.5,
            },
            Stats {
                name: "HAMMER",
                blurb: "SLOW. CRACKS STONE AND SENDS BOULDERS FLYING INTO PEOPLE.",
                special: "QUAKE: COME DOWN AND SHATTER THE GROUND.",
                hp: 95.0,
                speed: 84.0,
                damage: 23.0,
                reach: 24.0,
                arc: 1.4,
                windup: 13,
                swing: 6,
                recover: 15,
                power: 3,
                shove: 420.0,
                air_jumps: 0,
                cooldown: 230,
                dose: 1.6,
            },
            Stats {
                name: "SPEAR",
                blurb: "LONG THRUSTS THAT KEEP FOES AWAY. NARROW: AIM WELL.",
                special: "THROW: PINS A FOE TO A WALL AND STICKS THERE, A STEP TO STAND ON. AGAIN TO CALL IT BACK.",
                hp: 62.0,
                speed: 98.0,
                damage: 12.0,
                reach: 38.0,
                arc: 0.32,
                windup: 6,
                swing: 5,
                recover: 11,
                power: 2,
                shove: 200.0,
                air_jumps: 0,
                cooldown: 70,
                dose: 1.0,
            },
            Stats {
                name: "BOW",
                blurb: "HOLD TO DRAW. ARROWS DROP, CUT CHAINS, AND CATCH FIRE IN FLAMES.",
                special: "RAIN: ARROWS FALL WHERE YOU AIM.",
                hp: 54.0,
                speed: 104.0,
                damage: 12.0,
                reach: 120.0,
                arc: 0.1,
                windup: 20,
                swing: 2,
                recover: 6,
                power: 1,
                shove: 90.0,
                air_jumps: 0,
                cooldown: 210,
                dose: 1.1,
            },
            Stats {
                name: "STAFF",
                blurb: "BOLTS OF FIRE, FROST, ACID OR SAND. EACH LEAVES THE REAL THING BEHIND, AND HURTS YOU LESS THAN OTHERS.",
                special: "POUR: A STREAM OF THE ELEMENT IN HAND, THEN ON TO THE NEXT ONE.",
                hp: 50.0,
                speed: 94.0,
                damage: 9.0,
                reach: 110.0,
                arc: 0.1,
                windup: 7,
                swing: 2,
                recover: 14,
                power: 1,
                shove: 110.0,
                air_jumps: 0,
                cooldown: 200,
                dose: 1.0,
            },
            Stats {
                name: "PICK",
                blurb: "WEAK BLOWS, BUT EATS THROUGH ROCK: MAKE YOUR OWN WAY. STARTS WITH 3 BOMBS.",
                special: "DRILL: DASH THROUGH ROCK AND FOES ALIKE.",
                hp: 76.0,
                speed: 96.0,
                damage: 8.4,
                reach: 21.0,
                arc: 1.1,
                windup: 4,
                swing: 5,
                recover: 8,
                power: 3,
                shove: 150.0,
                air_jumps: 0,
                cooldown: 130,
                dose: 0.9,
            },
            Stats {
                name: "FLAIL",
                blurb: "HOLD TO SPIN THE BALL UP, LET GO TO LET IT FLY. AT FULL SPIN IT GOES THROUGH STONE.",
                special: "HAUL: BITES AND YANKS. THE LIGHT COME TO YOU, YOU GO TO THE HEAVY.",
                hp: 64.0,
                speed: 92.0,
                damage: 13.0,
                reach: 60.0,
                arc: 1.5,
                windup: 10,
                swing: 8,
                recover: 12,
                power: 3,
                shove: 270.0,
                air_jumps: 0,
                cooldown: 200,
                dose: 1.2,
            },
            Stats {
                name: "MASON",
                blurb: "TEARS BLOCKS OUT OF WALLS AND FLOORS, AND THROWS THEM. THE HARDER THE STONE, THE HARDER THE HIT.",
                special: "WALL: RISES WHERE YOU AIM, AND THROWS UP WHO STANDS THERE.",
                hp: 68.0,
                speed: 94.0,
                damage: 13.0,
                reach: 40.0,
                arc: 0.6,
                windup: 10,
                swing: 3,
                recover: 14,
                power: 2,
                shove: 220.0,
                air_jumps: 0,
                cooldown: 190,
                dose: 1.1,
            },
        ];
        &S[self as usize]
    }

    /// Whether it shoots, and so aims all the time.
    pub fn shoots(self) -> bool {
        matches!(self, Class::Bow | Class::Staff | Class::Flail | Class::Mason)
    }
}

/// What a staff casts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    Fire,
    Frost,
    Acid,
    Sand,
}

pub const ELEMENTS: [Element; 4] = [Element::Fire, Element::Frost, Element::Acid, Element::Sand];

/// What a hit is made of, for its number's colour and its sparks.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Harm {
    Plain,
    Crit,
    Fire,
    Frost,
    Poison,
    Shock,
    Bleed,
    Acid,
}

// ---------------------------------------------------------------------- growth

/// Every curve by which the player grows, to be tuned in one place.
pub struct Growth {
    /// Damage is multiplied by this at each level.
    pub damage: f32,
    pub health: f32,
    /// The share of all health that a new level heals.
    pub heal: f32,
    /// Experience for the second level, how much more each one after asks, and
    /// how much that grows in turn, since floors fill up.
    pub first: f32,
    pub more: f32,
    pub bend: f32,
    /// Experience for a kill: a share of the foe's health, at most `cap` of
    /// it, and this much more for each floor down.
    pub worth: f32,
    pub cap: f32,
    pub depth: f32,
    pub elite: f32,
    /// Chance of a critical hit, and what it multiplies.
    pub crit: f32,
    pub crit_by: f32,
    /// Prices go up by this share of themselves for each floor down.
    pub prices: f32,
}

pub const GROWTH: Growth = Growth {
    damage: 1.07,
    health: 6.0,
    heal: 0.25,
    first: 200.0,
    more: 70.0,
    bend: 15.0,
    worth: 1.0,
    cap: 220.0,
    depth: 0.25,
    elite: 2.0,
    crit: 0.04,
    crit_by: 2.0,
    prices: 0.22,
};

/// Experience it takes to go up from `level`.
pub fn need(level: i32) -> u32 {
    let n = (level - 1) as f32;
    (GROWTH.first + GROWTH.more * n + GROWTH.bend * n * n) as u32
}

// ----------------------------------------------------------------------- boons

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
            Boon::Vigor => ("VIGOR", "MORE HEALTH, AND YOU\nHEAL AS MUCH AT ONCE"),
            Boon::Edge => ("EDGE", "YOU HIT HARDER"),
            Boon::Swift => ("SWIFT", "FASTER, ON FOOT\nAND IN HAND"),
            Boon::Leech => ("LEECH", "EVERY KILL HEALS YOU"),
            Boon::Breaker => ("BREAKER", "BREAK HARDER THINGS,\nSHOVE THEM HARDER"),
            Boon::Feather => ("FEATHER", "MORE JUMPS IN THE AIR"),
            Boon::Focus => ("FOCUS", "YOUR SPECIAL IS\nBACK SOONER"),
            Boon::Ward => ("WARD", "FIRE, LAVA AND ACID\nHURT YOU LESS"),
            Boon::Eye => ("KEEN EYE", "MORE CRITICAL HITS,\nAND THEY HURT MORE"),
            Boon::Thorns => ("THORNS", "WHOEVER HURTS YOU\nIS HURT BACK"),
            Boon::Armour => ("ARMOUR", "BLOWS HURT YOU LESS"),
            Boon::SecondWind => ("SECOND WIND", "ONCE A LAYER, DEATH\nIS PUT OFF"),
            Boon::Dash => ("FLEET", "MORE DODGES BEFORE\nYOU NEED A REST"),
            Boon::Pockets => ("DEEP POCKETS", "TOOLS COME WITH\nMORE USES, EACH TIME"),
            Boon::Gilt => ("GILDED HAND", "COINS YOU CARRY\nADD DAMAGE"),
            Boon::Crusher => ("AVALANCHE", "RUBBLE HURTS\nFOES MORE"),
            Boon::FireHeart => ("FIRE HEART", "FLAMES HEAL YOU.\nLAVA STILL WILL NOT"),
            Boon::Streak => ("BLOODLUST", "EACH KILL ADDS DAMAGE\nFOR A WHILE"),
            Boon::Ghost => ("GHOST", "HIT, YOU CAN'T BE HIT\nAGAIN FOR LONGER"),
            Boon::Giant => ("GIANT SLAYER", "HIT HARDER AT BOSSES,\nELITES AND THE BIG"),
            Boon::Luck => ("LUCK", "RARER CARDS,\nMORE LOOT"),
            Boon::Blight => ("BLIGHT", "FIRE, POISON AND WOUNDS\nYOU DEAL HURT MORE"),
            Boon::Sapper => ("SAPPER", "BIGGER BLASTS, AND\nYOURS HARDLY HURT YOU"),
            Boon::Opener => ("FIRST BLOOD", "HIT HARDER AT\nTHE UNHURT"),
            Boon::Diver => ("DIVER", "HIT HARDER WHILE\nIN THE AIR"),
            Boon::Scholar => ("SCHOLAR", "LEARN MORE\nFROM EVERY KILL"),
            Boon::Regrowth => ("REGROWTH", "HEAL SLOWLY,\nALL THE TIME"),
            Boon::Riposte => ("RIPOSTE", "THE NEXT BLOW AFTER\nA DODGE HITS HARDER"),
        }
    }

    /// How rare it is, and how many times it can be taken.
    pub fn rank(self) -> (Rarity, i32) {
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
pub const MOD_MAX: i32 = 3;

impl Mod {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Mod::Flaming => ("FLAMING", "BLOWS SET FIRE TO FOES,\nOIL AND WOOD"),
            Mod::Frost => ("FROST", "4S OF CHILL FREEZE A FOE.\nWATER TURNS TO ICE"),
            Mod::Venom => ("VENOM", "BLOWS POISON, AND\nEACH ADDS TO IT"),
            Mod::Storm => ("STORM", "SPARKS JUMP BETWEEN FOES,\nFURTHER IF WET"),
            Mod::Serrated => ("SERRATED", "FOES BLEED, WORSE WHEN\nTHEY MOVE. BLOWS ADD UP"),
            Mod::Blasting => ("BLASTING", "EVERY THIRD BLOW\nBLOWS UP"),
            Mod::Long => ("LONG", "REACHES FURTHER. SHOTS\nGO THROUGH FOES"),
            Mod::Heavy => ("HEAVY", "HARDER, SLOWER BLOWS.\nSMASHES THE FROZEN"),
            Mod::Quick => ("QUICK", "FASTER BLOWS"),
            Mod::Echo => ("ECHO", "A GHOST REPEATS\nEVERY BLOW"),
            Mod::Magnet => ("MAGNET", "PULLS COINS AND RUBBLE\nINTO YOUR BLOWS"),
            Mod::Caustic => ("CAUSTIC", "SPLASHES REAL ACID,\nWHICH EATS ANYTHING"),
            Mod::Shatter => ("SHATTER", "THE KILLED BURST\nINTO SHARDS"),
            Mod::Berserk => ("BERSERK", "THE LESS HEALTH LEFT,\nTHE HARDER YOU HIT"),
            Mod::Reaper => ("REAPER", "FINISHES OFF THE BADLY\nHURT, AND THE POISONED"),
            Mod::Drinker => ("DRINKER", "HEAL BY PART OF THE\nDAMAGE YOU DEAL"),
            Mod::Forked => ("FORKED", "LOOSES EXTRA SHOTS,\nOR FLYING CUTS"),
            Mod::Keen => ("KEEN", "MORE CRITICAL HITS"),
            Mod::Delving => ("DELVING", "BLOWS BITE HOLES\nIN ROCK"),
            Mod::Gilded => ("GILDED", "KNOCKS COINS OUT\nOF FOES"),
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
            Tool::Bomb => ("BOMB", "A KEG WITH A FUSE.\nSTRIKE IT AT YOUR PERIL"),
            Tool::Grapple => ("GRAPPLE", "A HOOK AND CHAIN.\nNEVER USED UP"),
            Tool::OilFlask => ("OIL FLASK", "SPLASHES OIL.\nNOW FIND A FLAME"),
            Tool::FrostFlask => ("FROST FLASK", "FREEZES WATER, FOES,\nAND PUTS OUT FIRE"),
            Tool::AcidVial => ("ACID VIAL", "EATS FOES, FLOORS\nAND WALLS"),
            Tool::Planks => ("PLANKS", "A BRIDGE WHERE YOU AIM,\nOR UPWARDS, A LADDER"),
            Tool::Drill => ("DRILL", "BORES A TUNNEL\nTHROUGH ROCK"),
            Tool::Blink => ("BLINK STONE", "THROW IT: YOU ARE\nWHERE IT LANDS"),
            Tool::Rift => ("RIFT", "DRAWS EVERYTHING IN,\nTHEN BURSTS"),
            Tool::Decoy => ("DECOY", "FOES GO FOR IT\nINSTEAD OF YOU"),
        }
    }

    /// How many come at once.
    pub fn bundle(self) -> i32 {
        match self {
            Tool::Grapple => 1,
            Tool::Bomb | Tool::Planks => 3,
            Tool::Rift | Tool::Decoy => 1,
            _ => 2,
        }
    }

    /// Ticks before a tool can be used again.
    pub fn rest(self) -> i32 {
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

// ---------------------------------------------------------------------- player

/// A blow in progress.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swing {
    pub t: i32,
    pub angle: f32,
    /// 1 or -1: which way round it sweeps. Alternates.
    pub side: f32,
    /// Counts up through a combo.
    pub combo: i32,
    /// The number of the blow, so that it hits each foe once.
    pub id: u32,
}

#[derive(Clone)]
pub struct Player {
    pub class: Class,
    pub a: Actor,
    pub hp: f32,
    pub max_hp: f32,
    pub gold: u32,
    pub boons: Vec<Boon>,
    pub swing: Option<Swing>,
    pub combo: (i32, i32),
    /// Ticks left of a dodge, and until the next.
    pub dodge: i32,
    pub dodge_wait: i32,
    /// Ticks left of a shadowstep or a drilling dash, and its direction.
    pub step: i32,
    pub step_dir: (f32, f32),
    /// Falling into a quake.
    pub quake: bool,
    pub special_wait: i32,
    pub safe: i32,
    pub flash: i32,
    pub status: Status,
    /// The chain it is hanging on.
    pub hang: Option<Grip>,
    pub level: i32,
    pub xp: u32,
    /// Boons still to be picked at the stairs.
    pub picks: i32,
    pub mods: Vec<Mod>,
    /// Tools and how many of each; the first is in hand.
    pub tools: Vec<(Tool, i32)>,
    pub coyote: i32,
    pub want_jump: i32,
    pub air_jumps: i32,
    pub drop: i32,
    pub aim: f32,
    /// The very point aimed at, if there is a pointer.
    pub target: Option<(f32, f32)>,
    pub walk_t: f32,
    pub landed: i32,
    /// Ticks until a tool can be used again.
    pub tool_wait: i32,
    /// What a staff casts, and ticks left of pouring it out.
    pub element: Element,
    pub pour: i32,
    /// Bargains struck: foes hit harder for each.
    pub curses: i32,
    /// Kills in a row, and ticks left to add to them.
    pub streak: (i32, i32),
    /// Ticks in which a riposte still counts.
    pub riposte: i32,
    /// Whether this floor's second wind is spent.
    pub winded: bool,
    /// Blows so far, to know every third.
    pub count: u32,
    /// A ghost of a blow on its way: in how many ticks, and the blow.
    pub echo: Option<(i32, Swing)>,
    /// Shows that a level was just gained.
    pub shine: i32,
    /// Rules it has changed, and what they keep track of.
    pub relics: Vec<Relic>,
    pub wonders: Wonders,
}

impl Player {
    pub fn new(class: Class) -> Player {
        let s = class.stats();
        Player {
            class,
            a: Actor::new(0.0, 0.0, 8, 14),
            hp: s.hp,
            max_hp: s.hp,
            gold: 0,
            boons: Vec::new(),
            swing: None,
            combo: (0, 0),
            dodge: 0,
            dodge_wait: 0,
            step: 0,
            step_dir: (0.0, 0.0),
            quake: false,
            special_wait: 0,
            safe: 0,
            flash: 0,
            status: Status::default(),
            hang: None,
            level: 1,
            xp: 0,
            picks: 0,
            mods: Vec::new(),
            tools: if class == Class::Pick { vec![(Tool::Bomb, 3)] } else { Vec::new() },
            coyote: 0,
            want_jump: 0,
            air_jumps: 0,
            drop: 0,
            aim: 0.0,
            target: None,
            walk_t: 0.0,
            landed: 0,
            tool_wait: 0,
            element: Element::Fire,
            pour: 0,
            curses: 0,
            streak: (0, 0),
            riposte: 0,
            winded: false,
            count: 0,
            echo: None,
            shine: 0,
            relics: Vec::new(),
            wonders: Wonders::default(),
        }
    }

    pub(crate) fn has(&self, b: Boon) -> i32 {
        self.boons.iter().filter(|x| **x == b).count() as i32
    }

    /// How many times a mod is fitted.
    pub(crate) fn fit(&self, m: Mod) -> i32 {
        self.mods.iter().filter(|x| **x == m).count() as i32
    }

    /// Whether health is full, as far as it is shown.
    pub fn whole(&self) -> bool {
        self.hp.ceil() >= self.max_hp
    }

    pub(crate) fn heal(&mut self, n: f32) {
        self.hp = (self.hp + n).min(self.max_hp);
    }

    pub(crate) fn quick(&self) -> f32 {
        1.0 + worth::SWIFT * self.has(Boon::Swift) as f32
    }

    pub fn power(&self) -> u8 {
        (self.class.stats().power + self.has(Boon::Breaker) as u8).min(4)
    }

    pub fn reach(&self) -> f32 {
        self.class.stats().reach * (1.0 + fitted::LONG * self.fit(Mod::Long) as f32)
    }

    pub fn special_cooldown(&self) -> i32 {
        (self.class.stats().cooldown as f32 * worth::FOCUS.powi(self.has(Boon::Focus))) as i32
    }

    /// How much faster than usual blows are.
    pub(crate) fn haste(&self) -> f32 {
        self.quick() * (1.0 + fitted::QUICK * self.fit(Mod::Quick) as f32) / (1.0 + fitted::HEAVY.1 * self.fit(Mod::Heavy) as f32)
    }

    /// Windup, swing and recovery at the current speed.
    pub fn timing(&self) -> (i32, i32, i32) {
        let s = self.class.stats();
        let k = self.haste();
        let q = |t: i32| ((t as f32 / k).round() as i32).max(1);
        (q(s.windup), q(s.swing), q(s.recover))
    }

    /// What levels alone multiply damage by. Rubble, fire and bombs grow by
    /// this too.
    pub fn might(&self) -> f32 {
        GROWTH.damage.powi(self.level - 1)
    }

    /// What everything the player carries multiplies damage by, whoever is hit.
    pub fn force(&self) -> f32 {
        let gilt = self.has(Boon::Gilt) as f32;
        let rich = (self.gold as f32 / worth::GILT.0 / 100.0).min(worth::GILT.1) * gilt;
        let lost = (1.0 - self.hp / self.max_hp).clamp(0.0, 1.0);
        self.might()
            * (1.0 + worth::EDGE * self.has(Boon::Edge) as f32)
            * (1.0 + rich)
            * (1.0 + worth::STREAK.0 * (self.streak.0 * self.has(Boon::Streak)) as f32)
            * (1.0 + fitted::HEAVY.0 * self.fit(Mod::Heavy) as f32)
            * (1.0 + fitted::BERSERK * self.fit(Mod::Berserk) as f32 * lost)
            * if self.a.ground { 1.0 } else { 1.0 + worth::DIVER * self.has(Boon::Diver) as f32 }
    }

    /// Chance of a critical hit, and what one multiplies damage by.
    pub fn crit(&self) -> (f32, f32) {
        let eye = self.has(Boon::Eye) as f32;
        (GROWTH.crit + worth::EYE * eye + fitted::KEEN * self.fit(Mod::Keen) as f32, GROWTH.crit_by + worth::EYE_BY * eye)
    }

    /// How much more what lingers hurts the player's foes: more for each
    /// level past the first of the mod that causes it.
    pub fn blight(&self, m: Mod) -> f32 {
        self.might() * (1.0 + worth::BLIGHT * self.has(Boon::Blight) as f32) * fitted::festers(self.fit(m))
    }

    /// How much more falling and flying rubble hurts them.
    pub fn crusher(&self) -> f32 {
        self.might() * (1.0 + worth::CRUSHER * self.has(Boon::Crusher) as f32 + fitted::magnet(self.fit(Mod::Magnet)).1)
    }

    /// How much bigger blasts are.
    pub fn sapper(&self) -> f32 {
        1.0 + worth::SAPPER * self.has(Boon::Sapper) as f32
    }
}
