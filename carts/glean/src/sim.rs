//! The rules of GLEAN: rooms, the player, skills and the runes that reshape
//! them, enemies and bosses. No console calls, so this builds natively and
//! is tested. The cart feeds it an [`Input`] sixty times a second and reads
//! the lists and [`Ev`]ents back to draw and make noise.

use core::f32::consts::{PI, TAU};
use core::ops::{Add, AddAssign, Mul, Sub};

mod ground;
mod marks;
mod silt;
mod sites;
mod words;
pub use ground::*;
pub use marks::*;
pub use silt::*;
pub use sites::*;
pub use words::*;

pub const DT: f32 = 1.0 / 60.0;
pub const TILE: f32 = 16.0;
pub const RW: usize = 32;
pub const RH: usize = 20;
pub const MAX_SLOTS: usize = 4;
pub const MAX_RANK: u8 = 5;
/// The run is won on the stairs of this floor.
pub const LAST_FLOOR: u32 = 9;
/// Whoever goes on finds a fourth act, and its last floor is the bottom.
/// Past it the descent is endless.
pub const BOTTOM: u32 = 12;
/// Floors in an act. The second ends in a guardian, the third in a boss.
pub const FLOORS_PER_ACT: u32 = 3;
pub const PLAYER_R: f32 = 5.0;
const NO_SLOT: u8 = 255;

const MAX_SHOTS: usize = 360;
const MAX_BLASTS: usize = 160;
const MAX_ORBS: usize = 48;
const MAX_MINES: usize = 40;
pub const MAX_ESHOTS: usize = 300;
const MAX_ENEMIES: usize = 80;
const MAX_PENDING: usize = 96;
const MAX_MOTES: usize = 200;
const MAX_GLAIVES: usize = 24;
const MAX_TOTEMS: usize = 6;
const MAX_POOLS: usize = 10;
const MAX_HOUNDS: usize = 8;
const MAX_FIRES: usize = 16;
/// What steam does is this deep: too deep to light or chill anything again.
const STEAM_DEPTH: u8 = 10;

// ------------------------------------------------------------------- vectors

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct V2 {
    pub x: f32,
    pub y: f32,
}

pub const fn v2(x: f32, y: f32) -> V2 {
    V2 { x, y }
}

impl V2 {
    pub const ZERO: V2 = v2(0.0, 0.0);
    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
    pub fn dist(self, o: V2) -> f32 {
        (self - o).len()
    }
    /// Unit vector, or zero for a zero vector.
    pub fn norm(self) -> V2 {
        let l = self.len();
        if l > 1e-5 {
            self * (1.0 / l)
        } else {
            V2::ZERO
        }
    }
    pub fn angle(self) -> f32 {
        self.y.atan2(self.x)
    }
    pub fn from_angle(a: f32) -> V2 {
        v2(a.cos(), a.sin())
    }
    pub fn rot(self, a: f32) -> V2 {
        let (s, c) = a.sin_cos();
        v2(self.x * c - self.y * s, self.x * s + self.y * c)
    }
    pub fn perp(self) -> V2 {
        v2(-self.y, self.x)
    }
    pub fn dot(self, o: V2) -> f32 {
        self.x * o.x + self.y * o.y
    }
}

impl Add for V2 {
    type Output = V2;
    fn add(self, o: V2) -> V2 {
        v2(self.x + o.x, self.y + o.y)
    }
}
impl Sub for V2 {
    type Output = V2;
    fn sub(self, o: V2) -> V2 {
        v2(self.x - o.x, self.y - o.y)
    }
}
impl Mul<f32> for V2 {
    type Output = V2;
    fn mul(self, k: f32) -> V2 {
        v2(self.x * k, self.y * k)
    }
}
impl AddAssign for V2 {
    fn add_assign(&mut self, o: V2) {
        self.x += o.x;
        self.y += o.y;
    }
}

/// Distance from `p` to the segment `a`-`b`.
pub fn seg_dist(p: V2, a: V2, b: V2) -> f32 {
    let ab = b - a;
    let l2 = ab.dot(ab);
    let t = if l2 > 1e-6 { ((p - a).dot(ab) / l2).clamp(0.0, 1.0) } else { 0.0 };
    p.dist(a + ab * t)
}

#[derive(Clone)]
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9) | 1);
        for _ in 0..4 {
            r.next_u32();
        }
        r
    }
    pub fn next_u32(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// 0.0..1.0
    pub fn f(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo {
            lo
        } else {
            lo + (self.next_u32() % (hi - lo) as u32) as i32
        }
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn span(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }
}

// ------------------------------------------------------- skills, runes, boons

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Skill {
    Bolt,
    Lance,
    Chain,
    Mine,
    Nova,
    Orbit,
    Meteor,
    Rush,
    Glaive,
    Totem,
    Vortex,
    Scatter,
    Spire,
    Hound,
}

pub const NSKILLS: usize = 14;
pub const SKILLS: [Skill; NSKILLS] = [
    Skill::Bolt,
    Skill::Lance,
    Skill::Chain,
    Skill::Mine,
    Skill::Nova,
    Skill::Orbit,
    Skill::Meteor,
    Skill::Rush,
    Skill::Glaive,
    Skill::Totem,
    Skill::Vortex,
    Skill::Scatter,
    Skill::Spire,
    Skill::Hound,
];
/// The skills that carry a run alone best; a packrat's second comes from these.
pub const STARTERS: [Skill; 4] = [Skill::Bolt, Skill::Lance, Skill::Chain, Skill::Mine];

impl Skill {
    pub fn name(self) -> &'static str {
        [
            "BOLT", "LANCE", "CHAIN", "MINE", "NOVA", "ORBIT", "METEOR", "RUSH", "GLAIVE", "TOTEM", "VORTEX", "SCATTER", "SPIRE",
            "HOUND",
        ][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "A quick shot.",
            "A beam through every foe in a line.",
            "Lightning that hops between foes.",
            "Drops a mine that waits for a foe.",
            "A ring of force around you.",
            "Blades circle you for a while.",
            "A heavy strike after a short fall.",
            "Dash through foes, unharmed.",
            "A blade that flies out and comes back.",
            "A ward that shoots for you.",
            "A pool that drags foes in and grinds.",
            "A burst of pellets, close up.",
            "Spikes break the floor in a line.",
            "A spirit that hunts on its own.",
        ][self as usize]
    }
    /// Seconds between casts.
    pub fn cooldown(self) -> f32 {
        [0.32, 1.0, 0.85, 1.5, 2.2, 6.0, 3.0, 2.0, 1.4, 5.0, 4.0, 0.8, 1.7, 6.0][self as usize]
    }
    pub fn damage(self) -> f32 {
        [9.0, 20.0, 11.0, 26.0, 17.0, 7.0, 42.0, 16.0, 15.0, 6.0, 5.0, 6.0, 15.0, 9.0][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rune {
    Brutal,
    Haste,
    Swell,
    Echo,
    Fork,
    Ember,
    Frost,
    Volt,
    Leech,
    Burst,
    Link,
    Pierce,
    Seek,
    Split,
    Reap,
    Sharp,
    Surge,
    Hoard,
}

pub const NRUNES: usize = 18;
pub const RUNES: [Rune; NRUNES] = [
    Rune::Brutal,
    Rune::Haste,
    Rune::Swell,
    Rune::Echo,
    Rune::Fork,
    Rune::Ember,
    Rune::Frost,
    Rune::Volt,
    Rune::Leech,
    Rune::Burst,
    Rune::Link,
    Rune::Pierce,
    Rune::Seek,
    Rune::Split,
    Rune::Reap,
    Rune::Sharp,
    Rune::Surge,
    Rune::Hoard,
];

impl Rune {
    pub fn name(self) -> &'static str {
        [
            "BRUTAL", "HASTE", "SWELL", "ECHO", "FORK", "EMBER", "FROST", "VOLT", "LEECH", "BURST", "LINK", "PIERCE",
            "SEEK", "SPLIT", "REAP", "SHARP", "SURGE", "HOARD",
        ][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "+40% damage, 10% slower.",
            "20% faster cooldown.",
            "+30% size and reach.",
            "Casts again at half damage.",
            "More of it, each 10% weaker.",
            "Hits set foes burning.",
            "Hits chill foes: they slow.",
            "Hit foes take +20% damage.",
            "Kills heal you by 1.",
            "Foes it kills explode.",
            "Hits cast your next skill.",
            "Passes on through 2 more.",
            "It hunts for foes.",
            "Ends in a spray of shards.",
            "+60% to foes near death.",
            "+12% chance to crit.",
            "Every 4th cast hits double.",
            "+3% damage per rune on it.",
        ][self as usize]
    }
    /// What the rune does to this skill in particular, where that isn't
    /// obvious from [`Rune::desc`].
    pub fn note(self, s: Skill) -> &'static str {
        match (self, s) {
            (Rune::Fork, Skill::Bolt) => "+2 bolts in a fan.",
            (Rune::Fork, Skill::Lance) => "+2 beams in a fan.",
            (Rune::Fork, Skill::Chain) => "+1 arc to another foe.",
            (Rune::Fork, Skill::Mine) => "+1 mine each cast.",
            (Rune::Fork, Skill::Nova) => "+1 wider ring, a beat later.",
            (Rune::Fork, Skill::Orbit) => "+2 blades.",
            (Rune::Fork, Skill::Meteor) => "+1 meteor nearby.",
            (Rune::Fork, Skill::Rush) => "Leaves blasts in your wake.",
            (Rune::Fork, Skill::Glaive) => "+2 glaives in a fan.",
            (Rune::Fork, Skill::Totem) => "+2 shots each volley.",
            (Rune::Fork, Skill::Vortex) => "+1 pool nearby.",
            (Rune::Fork, Skill::Scatter) => "+3 pellets.",
            (Rune::Fork, Skill::Spire) => "+2 rows of spikes in a fan.",
            (Rune::Fork, Skill::Hound) => "+1 hound.",
            (Rune::Split, Skill::Spire) => "The last spike throws 6 shards.",
            (Rune::Split, Skill::Totem | Skill::Scatter) => "Its shots end in 3 shards.",
            (Rune::Pierce, Skill::Chain) => "+2 hops.",
            (Rune::Seek, Skill::Mine) => "Mines creep toward foes.",
            (Rune::Seek, _) => "Its shots curve toward foes.",
            (Rune::Split, Skill::Bolt) => "Bolts end in 3 shards.",
            (Rune::Split, _) => "The blast throws 6 shards.",
            _ => self.desc(),
        }
    }
    /// Whether the rune means anything on this skill. Pierce, Seek and
    /// Split need a shot or a blast to work on; the rest fit every skill.
    pub fn fits(self, s: Skill) -> bool {
        match self {
            Rune::Pierce => matches!(s, Skill::Bolt | Skill::Chain | Skill::Totem | Skill::Scatter),
            Rune::Seek => matches!(s, Skill::Bolt | Skill::Mine | Skill::Totem | Skill::Scatter),
            Rune::Split => matches!(s, Skill::Bolt | Skill::Mine | Skill::Meteor | Skill::Totem | Skill::Scatter | Skill::Spire),
            _ => true,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boon {
    Vigor,
    Fleet,
    Mend,
    Keen,
    Savage,
    Might,
    Quick,
    Plate,
    Thorns,
    Magnet,
    Scholar,
    Tumble,
    Phoenix,
}

pub const NBOONS: usize = 13;
pub const BOONS: [Boon; NBOONS] = [
    Boon::Vigor,
    Boon::Fleet,
    Boon::Mend,
    Boon::Keen,
    Boon::Savage,
    Boon::Might,
    Boon::Quick,
    Boon::Plate,
    Boon::Thorns,
    Boon::Magnet,
    Boon::Scholar,
    Boon::Tumble,
    Boon::Phoenix,
];

impl Boon {
    pub fn name(self) -> &'static str {
        [
            "VIGOR", "FLEET", "MEND", "KEEN", "SAVAGE", "MIGHT", "QUICK", "PLATE", "THORNS", "MAGNET", "SCHOLAR",
            "TUMBLE", "PHOENIX",
        ][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "+25 max health, and heal 25.",
            "+8% move speed.",
            "Regain 0.4 health a second.",
            "+8% chance to crit.",
            "Crits hit 40% harder.",
            "+10% damage, every skill.",
            "6% faster cooldowns.",
            "Take 10% less damage.",
            "Being hit blasts those near.",
            "Motes fly to you from afar.",
            "+15% from every mote.",
            "Your ability returns 20% sooner.",
            "Rise once from death.",
        ][self as usize]
    }
}

/// Rare, one of a kind, and each bends the whole build. Bosses guard them.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relic {
    Chorus,
    Kindling,
    Shatter,
    Conduit,
    Glass,
    Aegis,
    Magpie,
    Momentum,
    LastStand,
    Prism,
    Lexicon,
    Hourglass,
    Whetstone,
    Ledger,
    Reflex,
    Oracle,
}

pub const NRELICS: usize = 16;
pub const RELICS: [Relic; NRELICS] = [
    Relic::Chorus,
    Relic::Kindling,
    Relic::Shatter,
    Relic::Conduit,
    Relic::Glass,
    Relic::Aegis,
    Relic::Magpie,
    Relic::Momentum,
    Relic::LastStand,
    Relic::Prism,
    Relic::Lexicon,
    Relic::Hourglass,
    Relic::Whetstone,
    Relic::Ledger,
    Relic::Reflex,
    Relic::Oracle,
];

impl Relic {
    pub fn name(self) -> &'static str {
        [
            "CHORUS", "KINDLING", "SHATTER", "CONDUIT", "GLASS", "AEGIS", "MAGPIE", "MOMENTUM", "LAST STAND", "PRISM", "LEXICON",
            "HOURGLASS", "WHETSTONE", "LEDGER", "REFLEX", "ORACLE",
        ][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "One cast in five repeats, free.",
            "Burning foes pass it on as they die.",
            "Chilled foes are crit 30% more.",
            "Hits on shocked foes arc to another.",
            "+50% damage. Half your health.",
            "Shrug off a hit every 8 seconds.",
            "Shards give two runes and drop more.",
            "+15% speed, +25% damage on the move.",
            "+60% damage under 40% health.",
            "Every skill gains a Fork, at no cost.",
            "Every word counts once more.",
            "When you are hurt, the room holds still.",
            "+2% damage for every fight you win from now on.",
            "Each new floor pays a quarter of your coins again.",
            "Your ability casts your first skill too.",
            "Caches hold one more card.",
        ][self as usize]
    }
}

/// Who goes down. Chosen before a run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Class {
    #[default]
    Wanderer,
    Ox,
    Flint,
    Packrat,
    Scribe,
    Pledged,
}

pub const NCLASSES: usize = 6;
pub const CLASSES: [Class; NCLASSES] =
    [Class::Wanderer, Class::Ox, Class::Flint, Class::Packrat, Class::Scribe, Class::Pledged];

impl Class {
    pub fn name(self) -> &'static str {
        ["WANDERER", "OX", "FLINT", "PACKRAT", "SCRIBE", "PLEDGED"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "No edge and no flaw.",
            "150 health and thorns, but 10% slower.",
            "12% quicker on foot and on cooldowns. 70 health.",
            "Starts with two skills. Caches hold two cards, not three.",
            "Starts with a word on the first skill. 80 health, and motes teach 20% less.",
            "Starts sworn to two of the stranger's oaths, for better and worse.",
        ][self as usize]
    }
}

/// What the dodge key does. Chosen before a run.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Ability {
    #[default]
    Roll,
    Blink,
    Ward,
    Shove,
    Sprint,
    Still,
}

pub const ABILITIES: [Ability; 6] = [Ability::Roll, Ability::Blink, Ability::Ward, Ability::Shove, Ability::Sprint, Ability::Still];

/// A roll: how long, how fast, and how long nothing can hurt.
pub const ROLL_T: f32 = 0.18;
pub const ROLL_SPEED: f32 = 300.0;
pub const ROLL_SAFE: f32 = 0.2;
/// A blink: how far at most, and how long nothing can hurt after.
pub const BLINK_RANGE: f32 = 72.0;
pub const BLINK_SAFE: f32 = 0.12;
/// A ward: how long it stands, how fast you walk behind it, and how far
/// out it catches shots.
pub const WARD_T: f32 = 0.45;
pub const WARD_SLOW: f32 = 0.4;
pub const WARD_R: f32 = 12.0;
/// A shove: how far it reaches, how hard it throws, and how long nothing
/// can hurt.
pub const SHOVE_R: f32 = 64.0;
pub const SHOVE_KNOCK: f32 = 420.0;
pub const SHOVE_SAFE: f32 = 0.15;
/// A sprint: how long, and how much faster.
pub const SPRINT_T: f32 = 1.4;
pub const SPRINT_SPEED: f32 = 1.6;
/// How long the room holds still.
pub const STILL_T: f32 = 1.5;

impl Ability {
    pub fn name(self) -> &'static str {
        ["ROLL", "BLINK", "WARD", "SHOVE", "SPRINT", "STILL"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "Tumble a short way. Nothing touches you mid-roll.",
            "Vanish and appear a few steps on, past foes and pillars.",
            "Stand behind a ward a moment: nothing hurts you, and shots fly back.",
            "Throw back the foes around you and break their shots.",
            "Run 60% faster for a second and a half.",
            "Stop the room: foes and their shots wait while you don't.",
        ][self as usize]
    }
    /// Seconds before it can be used again, as it comes.
    pub fn cooldown(self) -> f32 {
        [0.9, 1.5, 2.0, 2.8, 3.5, 8.0][self as usize]
    }
}

/// A knob on how hard a run is, set by hand before it starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Knob {
    FoeDamage,
    FoeHealth,
    FoeCount,
    FoeSpeed,
    ShotSpeed,
    Elites,
    Health,
}

pub const NKNOBS: usize = 7;
pub const KNOBS: [Knob; NKNOBS] =
    [Knob::FoeDamage, Knob::FoeHealth, Knob::FoeCount, Knob::FoeSpeed, Knob::ShotSpeed, Knob::Elites, Knob::Health];

impl Knob {
    pub fn name(self) -> &'static str {
        ["FOE DAMAGE", "FOE HEALTH", "FOE COUNT", "FOE SPEED", "SHOT SPEED", "ELITES", "YOUR HEALTH"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "Everything that hurts you, times this.",
            "Every foe's health, bosses' too, times this.",
            "How many foes a wave or a hunt brings, times this.",
            "How fast foes walk, lunge and charge, times this.",
            "How fast foes' shots fly, times this.",
            "How often a foe comes as an elite, times this.",
            "The health you start with, times this.",
        ][self as usize]
    }
    /// The settings it has, as multipliers; 1 is the game as tuned.
    pub fn steps(self) -> &'static [f32] {
        match self {
            Knob::FoeDamage | Knob::FoeHealth => &[0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0],
            Knob::FoeCount => &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 2.5],
            Knob::FoeSpeed => &[0.6, 0.7, 0.8, 0.9, 1.0, 1.1, 1.2, 1.35, 1.5],
            Knob::ShotSpeed => &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0],
            Knob::Elites => &[0.0, 0.5, 1.0, 1.5, 2.0, 3.0],
            Knob::Health => &[0.5, 0.75, 1.0, 1.25, 1.5, 2.0, 3.0],
        }
    }
    /// Whether turning it up makes a run harder.
    pub fn harder_up(self) -> bool {
        self != Knob::Health
    }
}

/// Every knob's multiplier, in the order of `KNOBS`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Tune(pub [f32; NKNOBS]);

impl Default for Tune {
    fn default() -> Tune {
        Tune([1.0; NKNOBS])
    }
}

impl Tune {
    pub fn get(&self, k: Knob) -> f32 {
        self.0[k as usize]
    }
    /// Whether any knob makes the run easier than the game as tuned.
    pub fn easier(&self) -> bool {
        KNOBS.iter().any(|&k| if k.harder_up() { self.get(k) < 1.0 } else { self.get(k) > 1.0 })
    }
}

/// Everything chosen before a run.
#[derive(Clone, Copy, Debug)]
pub struct Setup {
    pub class: Class,
    /// Difficulty: each tier adds 20% to foes' health and 12% to their damage.
    pub tier: u32,
    /// The first skill.
    pub weapon: Skill,
    pub ability: Ability,
    pub tune: Tune,
}

impl Default for Setup {
    fn default() -> Setup {
        Setup { class: Class::Wanderer, tier: 0, weapon: Skill::Bolt, ability: Ability::Roll, tune: Tune::default() }
    }
}

/// What a room on the floor holds.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RoomKind {
    /// Where a floor begins: empty.
    Start,
    Fight,
    /// Many small foes, and more coins.
    Horde,
    /// A few elites, each sure to drop a shard.
    Hunt,
    /// No fight: a spring that heals and gives a boon.
    Rest,
    /// No fight: wares for coins.
    Shop,
    /// No fight: a cache for the taking.
    Vault,
    /// The guardian of an act's second floor.
    Mini,
    Boss,
    /// No fight: wares paid for out of your greatest health.
    Altar,
    /// No fight: work on the skills and runes you have, for coins.
    Forge,
    /// No fight: someone to swear an oath to.
    Stranger,
    /// A fight under a vow, that pays if it is kept.
    Trial,
}

pub const NROOMS: usize = 13;

impl RoomKind {
    pub fn name(self) -> &'static str {
        ["START", "FIGHT", "HORDE", "HUNT", "SPRING", "SHOP", "VAULT", "GUARDIAN", "BOSS", "ALTAR", "FORGE", "STRANGER", "TRIAL"]
            [self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "", "COINS", "MORE COINS", "RUNE SHARDS", "HEAL, A BOON", "SPEND COINS", "A CACHE", "TWO PICKS", "A RELIC", "PAY IN HEALTH",
            "REWORK A SKILL", "AN OATH", "TWO PICKS, UNDER A VOW",
        ][self as usize]
    }
    /// Whether its doors shut behind you until everything in it is dead.
    pub fn fight(self) -> bool {
        matches!(self, RoomKind::Fight | RoomKind::Horde | RoomKind::Hunt | RoomKind::Mini | RoomKind::Boss | RoomKind::Trial)
    }
}

/// What a shop sells.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Item {
    /// Two fifths of your health back.
    Heal,
    Opt(Opt),
}

#[derive(Clone, Copy, Debug)]
pub struct Ware {
    pub item: Item,
    pub price: u32,
    /// Paid in greatest health, not coins.
    pub blood: bool,
    pub sold: bool,
    pub pos: V2,
}

/// One room of a floor. Rooms sit on a grid and join through doors.
#[derive(Clone, Debug)]
pub struct Room {
    pub kind: RoomKind,
    /// Its cell on the floor's map.
    pub at: (i8, i8),
    /// The rooms through the north, east, south and west doors.
    pub doors: [Option<u8>; 4],
    pub seen: bool,
    /// Nothing left to fight (rooms without a fight count from the start).
    pub cleared: bool,
    /// Its cache or spring has been taken.
    pub looted: bool,
    /// The stairs down are here.
    pub exit: bool,
    pub wares: Vec<Ware>,
    seed: u32,
}

impl Room {
    fn new(kind: RoomKind, at: (i8, i8), seed: u32) -> Room {
        Room { kind, at, doors: [None; 4], seen: false, cleared: false, looted: false, exit: false, wares: Vec::new(), seed }
    }
    /// What a trial asks, known at its door.
    pub fn vow(&self) -> Option<Vow> {
        (self.kind == RoomKind::Trial).then(|| VOWS[(self.seed >> 8) as usize % VOWS.len()])
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Slot {
    pub skill: Skill,
    pub rank: u8,
    pub runes: [u8; NRUNES],
    /// Seconds until it can be cast again.
    pub cd: f32,
    /// Casts so far, for Surge.
    pub casts: u32,
    link_icd: f32,
}

impl Slot {
    pub fn new(skill: Skill) -> Slot {
        Slot { skill, rank: 1, runes: [0; NRUNES], cd: 0.0, casts: 0, link_icd: 0.0 }
    }
    pub fn rune(&self, r: Rune) -> u32 {
        self.runes[r as usize] as u32
    }
    pub fn rune_total(&self) -> u32 {
        self.runes.iter().map(|&n| n as u32).sum()
    }
}

/// What a slot does once its rank, runes and the player's boons are counted.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Spec {
    pub dmg: f32,
    pub cd: f32,
    pub area: f32,
    pub fork: u32,
    pub echo: u32,
    pub pierce: u32,
    pub seek: u32,
    pub split: u32,
    pub burn: u32,
    pub chill: u32,
    pub shock: u32,
    pub leech: u32,
    pub burst: u32,
    pub link: u32,
    pub reap: u32,
    pub sharp: u32,
    pub surge: u32,
    /// How many times over each word is on it.
    pub words: [u8; NWORDS],
}

pub fn spec(slot: &Slot, boons: &[u8; NBOONS], relics: &[bool; NRELICS], class: Class) -> Spec {
    let n = |r: Rune| slot.rune(r);
    let s = slot.skill;
    let dmg = s.damage()
        * (1.0 + 0.25 * (slot.rank as f32 - 1.0))
        * 1.4f32.powi(n(Rune::Brutal) as i32)
        * 0.9f32.powi(n(Rune::Fork) as i32)
        * (1.0 + 0.1 * boons[Boon::Might as usize] as f32)
        * (1.0 + 0.03 * (n(Rune::Hoard) * slot.rune_total()) as f32)
        * if relics[Relic::Glass as usize] { 1.5 } else { 1.0 };
    let cd = s.cooldown()
        * 1.1f32.powi(n(Rune::Brutal) as i32)
        * 0.8f32.powi(n(Rune::Haste) as i32)
        * 0.94f32.powi(boons[Boon::Quick as usize] as i32)
        * if class == Class::Flint { 0.88 } else { 1.0 };
    Spec {
        dmg,
        cd: cd.max(0.1),
        area: 1.0 + 0.3 * n(Rune::Swell) as f32,
        fork: n(Rune::Fork) + relics[Relic::Prism as usize] as u32,
        echo: n(Rune::Echo),
        pierce: n(Rune::Pierce),
        seek: n(Rune::Seek),
        split: n(Rune::Split),
        burn: n(Rune::Ember),
        chill: n(Rune::Frost),
        shock: n(Rune::Volt),
        leech: n(Rune::Leech),
        burst: n(Rune::Burst),
        link: n(Rune::Link),
        reap: n(Rune::Reap),
        sharp: n(Rune::Sharp),
        surge: n(Rune::Surge),
        words: WORDS.map(|w| match w.count(slot) {
            0 => 0,
            k => (k + relics[Relic::Lexicon as usize] as u32).min(99) as u8,
        }),
    }
}

// ------------------------------------------------------------------- choices

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Opt {
    Skill(Skill),
    /// A rune for the skill in this slot.
    Rune(usize, Rune),
    /// One more rank for the skill in this slot.
    Rank(usize),
    Boon(Boon),
    Relic(Relic),
    /// The skill in this slot becomes another, runes, rank and all.
    Reforge(usize, Skill),
    /// As many again of this rune on the skill in this slot.
    Twin(usize, Rune),
    Oath(Oath),
    /// Swear nothing.
    Refuse,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ChoiceKind {
    Start,
    Cache,
    Level,
    /// A boss's relics.
    Relic,
    /// The boon of a spring room.
    Spring,
    /// Oaths to swear, or not.
    Stranger,
}

#[derive(Clone, Debug)]
pub struct Choice {
    pub kind: ChoiceKind,
    pub opts: Vec<Opt>,
    /// How many more picks follow this one (a boss's cache gives two).
    pub more: u32,
}

// ------------------------------------------------------------------- enemies

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Grub,
    Dart,
    Spitter,
    Splitter,
    Mite,
    Brute,
    Bomber,
    Weaver,
    /// Leaps at where you stand; the landing is marked.
    Hopper,
    /// Sits and breeds mites until it is broken.
    Hive,
    /// Lines up a beam, then fires it.
    Lancer,
    /// Drifts through walls.
    Wraith,
    /// Quick and frail; where it dies, the floor burns a moment later.
    Cinder,
    /// Keeps away and shells the spot you stand on.
    Mortar,
    /// Tiny, fast, never in a straight line.
    Wisp,
    /// Marks a spot beside you and is there a moment later.
    Blinker,
    /// Slow and thick, and sheds rings of shots.
    Husk,
    /// Small, soft and many; swims in beats.
    Polyp,
    /// Keeps its shell to you, and is slow to turn it.
    Crab,
    /// Hunts under the floor, where nothing can touch it.
    Angler,
    /// Sheds spines when it is hit.
    Urchin,
    /// Sings, and you are drawn to her.
    Siren,
    Boss,
}

pub const NKINDS: usize = 22;
/// Every kind of foe but the bosses, in the order you might meet them.
pub const KINDS: [Kind; NKINDS] = [
    Kind::Grub,
    Kind::Dart,
    Kind::Spitter,
    Kind::Splitter,
    Kind::Mite,
    Kind::Hopper,
    Kind::Hive,
    Kind::Cinder,
    Kind::Bomber,
    Kind::Brute,
    Kind::Mortar,
    Kind::Lancer,
    Kind::Wisp,
    Kind::Wraith,
    Kind::Weaver,
    Kind::Blinker,
    Kind::Husk,
    Kind::Polyp,
    Kind::Crab,
    Kind::Angler,
    Kind::Urchin,
    Kind::Siren,
];

struct KindDef {
    hp: f32,
    speed: f32,
    r: f32,
    touch: f32,
    xp: f32,
    cost: f32,
}

impl Kind {
    pub fn name(self) -> &'static str {
        match self {
            Kind::Grub => "GRUB",
            Kind::Dart => "DART",
            Kind::Spitter => "SPITTER",
            Kind::Splitter => "SPLITTER",
            Kind::Mite => "MITE",
            Kind::Brute => "BRUTE",
            Kind::Bomber => "BOMBER",
            Kind::Weaver => "WEAVER",
            Kind::Hopper => "HOPPER",
            Kind::Hive => "HIVE",
            Kind::Lancer => "LANCER",
            Kind::Wraith => "WRAITH",
            Kind::Cinder => "CINDER",
            Kind::Mortar => "MORTAR",
            Kind::Wisp => "WISP",
            Kind::Blinker => "BLINKER",
            Kind::Husk => "HUSK",
            Kind::Polyp => "POLYP",
            Kind::Crab => "CRAB",
            Kind::Angler => "ANGLER",
            Kind::Urchin => "URCHIN",
            Kind::Siren => "SIREN",
            Kind::Boss => "BOSS",
        }
    }
    pub fn desc(self) -> &'static str {
        match self {
            Kind::Grub => "Walks at you. There are always more.",
            Kind::Dart => "Stops, takes aim, and lunges down the line it shows.",
            Kind::Spitter => "Keeps its distance and spits.",
            Kind::Splitter => "Killed, it is two mites.",
            Kind::Mite => "Small and quick.",
            Kind::Brute => "Thick, and slams the floor when you are close.",
            Kind::Bomber => "Runs up to you and goes off.",
            Kind::Weaver => "Keeps its distance and throws five shots at once.",
            Kind::Hopper => "Leaps at the spot you stand on.",
            Kind::Hive => "Sits and breeds mites, until it is broken or empty.",
            Kind::Lancer => "Lines up a beam, holds it still, and fires.",
            Kind::Wraith => "Comes straight at you, through the pillars.",
            Kind::Cinder => "Quick and frail. The floor burns where it dies.",
            Kind::Mortar => "Shells the spot you stand on, from anywhere.",
            Kind::Wisp => "Never comes in a straight line.",
            Kind::Blinker => "Marks a spot beside you, and is there.",
            Kind::Husk => "Slow, and sheds rings of shots.",
            Kind::Polyp => "Swims in beats, and never alone.",
            Kind::Crab => "Keeps its shell to you and turns slowly. Open after it snaps.",
            Kind::Angler => "Under the floor nothing can hurt it. It has to come up to bite.",
            Kind::Urchin => "Every blow it takes can shed its spines.",
            Kind::Siren => "When she sings you are drawn to her.",
            Kind::Boss => "",
        }
    }
    /// What touching one costs, before depth, tier and elite scaling.
    pub fn touch(self) -> f32 {
        self.def().touch
    }
    fn def(self) -> KindDef {
        let d = |hp, speed, r, touch, xp, cost| KindDef { hp, speed, r, touch, xp, cost };
        match self {
            Kind::Grub => d(20.0, 46.0, 6.0, 8.0, 1.0, 1.0),
            Kind::Dart => d(13.0, 60.0, 5.0, 11.0, 1.0, 1.5),
            Kind::Spitter => d(16.0, 36.0, 6.0, 6.0, 2.0, 2.0),
            Kind::Splitter => d(32.0, 36.0, 7.0, 9.0, 2.0, 2.5),
            Kind::Mite => d(6.0, 78.0, 3.5, 5.0, 0.5, 0.5),
            Kind::Brute => d(85.0, 34.0, 7.5, 12.0, 4.0, 4.0),
            Kind::Bomber => d(11.0, 76.0, 5.0, 0.0, 1.0, 1.5),
            Kind::Weaver => d(24.0, 34.0, 6.0, 6.0, 3.0, 3.0),
            Kind::Hopper => d(22.0, 30.0, 6.0, 9.0, 2.0, 2.0),
            Kind::Hive => d(70.0, 0.0, 8.0, 0.0, 5.0, 4.0),
            Kind::Lancer => d(18.0, 32.0, 6.0, 6.0, 3.0, 3.0),
            Kind::Wraith => d(16.0, 44.0, 6.0, 10.0, 2.0, 2.0),
            Kind::Cinder => d(12.0, 70.0, 4.5, 7.0, 1.0, 1.0),
            Kind::Mortar => d(22.0, 26.0, 6.5, 6.0, 3.0, 3.0),
            Kind::Wisp => d(8.0, 82.0, 3.5, 6.0, 0.5, 0.75),
            Kind::Blinker => d(20.0, 40.0, 6.0, 10.0, 3.0, 3.0),
            Kind::Husk => d(70.0, 24.0, 8.0, 12.0, 4.0, 4.0),
            Kind::Polyp => d(10.0, 60.0, 4.5, 6.0, 0.5, 0.75),
            Kind::Crab => d(48.0, 38.0, 8.0, 12.0, 4.0, 3.5),
            Kind::Angler => d(34.0, 54.0, 7.0, 12.0, 3.0, 3.0),
            Kind::Urchin => d(46.0, 18.0, 7.0, 12.0, 3.0, 3.0),
            Kind::Siren => d(28.0, 32.0, 6.0, 6.0, 4.0, 3.5),
            Kind::Boss => d(300.0, 30.0, 15.0, 14.0, 30.0, 99.0),
        }
    }
}

/// A boss's moves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Pattern {
    Charge,
    Ring,
    Spiral,
    Fan,
    Summon,
    Slam,
    /// Jumps at you and lands in a ring of shots.
    Leap,
    /// Marks a spot beside you and is there a moment later.
    Blink,
    /// Shells where you stand, one after another.
    Rain,
    /// Rays in every direction, shown before they burn.
    Beams,
    /// A wall of shots with one gap in it.
    Curtain,
    /// A charge that leaves fire behind it.
    Blaze,
    /// Goes under the floor, comes after you, and breaks out in a ring of shots.
    Dive,
    /// Rows of shots off the walls, each with one way through.
    Tide,
    /// Lines of marked floor that reach for you.
    Grasp,
}

/// One boss or guardian: its name, body and the moves it cycles through.
pub struct BossDef {
    pub name: &'static str,
    hp: f32,
    r: f32,
    speed: f32,
    moves: &'static [Pattern],
}

pub const NBOSSES: usize = 12;
/// Two bosses for each of three acts (the last of the third is a pair), a
/// guardian for each of four, and the one at the bottom.
pub const BOSSES: [BossDef; NBOSSES] = [
    BossDef { name: "THE BROOD", hp: 330.0, r: 15.0, speed: 30.0, moves: &[Pattern::Charge, Pattern::Summon, Pattern::Ring] },
    BossDef { name: "THE BOUNDER", hp: 300.0, r: 14.0, speed: 26.0, moves: &[Pattern::Leap, Pattern::Fan, Pattern::Leap, Pattern::Summon] },
    BossDef { name: "THE LENS", hp: 520.0, r: 15.0, speed: 28.0, moves: &[Pattern::Beams, Pattern::Fan, Pattern::Spiral, Pattern::Ring] },
    BossDef { name: "THE FURNACE", hp: 560.0, r: 16.0, speed: 26.0, moves: &[Pattern::Rain, Pattern::Blaze, Pattern::Slam, Pattern::Ring] },
    BossDef {
        name: "THE MAW",
        hp: 700.0,
        r: 16.0,
        speed: 30.0,
        moves: &[Pattern::Charge, Pattern::Spiral, Pattern::Summon, Pattern::Slam, Pattern::Fan, Pattern::Ring],
    },
    BossDef { name: "THE TWINS", hp: 380.0, r: 12.0, speed: 34.0, moves: &[Pattern::Blink, Pattern::Fan, Pattern::Charge] },
    BossDef { name: "THE TWINS", hp: 380.0, r: 12.0, speed: 26.0, moves: &[Pattern::Curtain, Pattern::Spiral, Pattern::Beams] },
    BossDef { name: "THE MATRON", hp: 150.0, r: 12.0, speed: 22.0, moves: &[Pattern::Summon, Pattern::Fan, Pattern::Charge] },
    BossDef { name: "THE BELLOWS", hp: 240.0, r: 12.0, speed: 30.0, moves: &[Pattern::Blaze, Pattern::Rain] },
    BossDef { name: "THE VEIL", hp: 320.0, r: 11.0, speed: 30.0, moves: &[Pattern::Blink, Pattern::Beams] },
    BossDef { name: "THE LAMPLIGHTER", hp: 420.0, r: 13.0, speed: 28.0, moves: &[Pattern::Dive, Pattern::Grasp, Pattern::Tide] },
    // Its moves are the player's own: see `Sim::gleaner_moves`.
    BossDef { name: "THE GLEANER", hp: 1050.0, r: 14.0, speed: 38.0, moves: &[] },
];
/// The first guardian in `BOSSES`; everything before it is a boss.
pub const FIRST_MINI: u8 = 7;
/// The one at the bottom.
pub const GLEANER: u8 = 11;
pub const NACTS: usize = 4;
pub const ACT_NAMES: [&str; NACTS] = ["THE FALLOWS", "THE KILN", "THE HOLLOW", "THE SILT"];
/// What a floor's act is called, past the bottom too.
pub fn place_name(depth: u32) -> &'static str {
    if depth > BOTTOM {
        "THE DEEP"
    } else {
        ACT_NAMES[act_of(depth)]
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Enemy {
    pub id: u32,
    pub kind: Kind,
    pub pos: V2,
    /// Knockback, decaying.
    pub vel: V2,
    pub hp: f32,
    pub max_hp: f32,
    pub r: f32,
    pub elite: bool,
    /// What it is doing: 0 is hunting; the rest depend on the kind (1 is
    /// always a wind-up the player should read).
    pub state: u8,
    pub t: f32,
    pub aim: V2,
    pub facing: V2,
    /// Seconds of rising out of the floor left; harmless and unharmed until 0.
    pub spawn: f32,
    pub flash: f32,
    pub burn: f32,
    pub burn_t: f32,
    pub chill_t: f32,
    pub shock: f32,
    pub shock_t: f32,
    /// Seconds until a lunge along `aim`; 0 when none is coming.
    pub tell: f32,
    /// How far that lunge or beam will go.
    pub reach: f32,
    /// A hopper's leap: from, to.
    pub from: V2,
    pub goal: V2,
    burn_tick: f32,
    last_slot: u8,
    rush_mark: u32,
    step: u32,
    cool: f32,
    /// How many moves a boss has finished.
    moves: u32,
    /// Which of `BOSSES` a boss is.
    pub variant: u8,
    /// How many rays a boss is lining up (spread evenly from `aim`).
    pub rays: u8,
    /// How high off the floor a leaping boss is, 0..1. Nothing touches it.
    pub lift: f32,
    /// Under the floor: it hurts nothing and nothing hurts it.
    pub under: bool,
    /// What an elite has over the others.
    pub mark: Option<Mark>,
    mark_t: f32,
    /// What is left of a shelled elite's shell.
    pub shell: f32,
    /// How many times it has grown back.
    pub shells: u8,
    /// An elite's mark has done the one thing it does once.
    pub spent: bool,
    /// Seconds frozen solid, and until it can be frozen again.
    pub frozen: f32,
    thaw: f32,
    /// How many times the last boss has turned on you.
    pub turned: u8,
}

impl Enemy {
    /// A guardian, not an act's boss.
    pub fn mini(&self) -> bool {
        self.kind == Kind::Boss && (FIRST_MINI..GLEANER).contains(&self.variant)
    }
    /// Whether it is there to be hit: risen, alive and not under the floor.
    pub fn up(&self) -> bool {
        self.hp > 0.0 && self.spawn <= 0.0 && !self.under
    }
    pub fn boss_name(&self) -> &'static str {
        BOSSES[self.variant as usize].name
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Src {
    pub slot: u8,
    /// How many links deep the cast was.
    pub depth: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub pos: V2,
    pub vel: V2,
    pub r: f32,
    pub dmg: f32,
    pub life: f32,
    pub pierce: i32,
    pub seek: u32,
    pub split: u32,
    pub shard: bool,
    pub src: Src,
    hit: [u32; 6],
    hits: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct EShot {
    pub pos: V2,
    pub vel: V2,
    pub r: f32,
    pub dmg: f32,
    pub life: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Blast {
    pub pos: V2,
    pub r: f32,
    pub dmg: f32,
    /// Seconds until it goes off.
    pub delay: f32,
    /// The delay it started with, for drawing the warning.
    pub wait: f32,
    pub hostile: bool,
    pub skill: Option<Skill>,
    pub src: Src,
    split: u32,
    /// The enemy winding it up; killing them calls it off.
    owner: u32,
    /// A vent's: it burns foes as well.
    pub scald: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Orb {
    pub pos: V2,
    pub angle: f32,
    pub radius: f32,
    pub life: f32,
    pub dmg: f32,
    pub src: Src,
    /// Fixed centre for linked casts; the player otherwise.
    pub anchor: Option<V2>,
    rest: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Mine {
    pub pos: V2,
    pub arm: f32,
    pub life: f32,
    pub dmg: f32,
    pub src: Src,
}

#[derive(Clone, Copy, Debug)]
pub struct Glaive {
    pub pos: V2,
    pub vel: V2,
    pub r: f32,
    pub dmg: f32,
    /// Seconds of flying out left; after that it comes home.
    pub out: f32,
    pub life: f32,
    pub src: Src,
    hit: [u32; 12],
    hits: u8,
}

#[derive(Clone, Copy, Debug)]
pub struct Totem {
    pub pos: V2,
    pub life: f32,
    pub dmg: f32,
    pub src: Src,
    fire: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Pool {
    pub pos: V2,
    pub r: f32,
    pub life: f32,
    pub dmg: f32,
    pub src: Src,
    tick: f32,
}

/// A spirit that runs foes down.
#[derive(Clone, Copy, Debug)]
pub struct Hound {
    pub pos: V2,
    pub vel: V2,
    /// Which way it looks.
    pub face: V2,
    pub r: f32,
    pub life: f32,
    pub dmg: f32,
    pub src: Src,
    bite: f32,
}

/// Burning floor, left by PYRE.
#[derive(Clone, Copy, Debug)]
pub struct Fire {
    pub pos: V2,
    pub r: f32,
    pub life: f32,
    pub dmg: f32,
    pub src: Src,
    tick: f32,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum MoteKind {
    Xp(f32),
    Heal,
    /// Dropped by elites: a free rune for one of your skills, at random.
    Rune,
    /// Money for the shop.
    Coin(u32),
}

#[derive(Clone, Copy, Debug)]
pub struct Mote {
    pub pos: V2,
    pub vel: V2,
    pub kind: MoteKind,
    pub age: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct RushState {
    pub dir: V2,
    pub t: f32,
    dmg: f32,
    src: Src,
    mark: u32,
    trail: f32,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub pos: V2,
    pub hp: f32,
    pub max_hp: f32,
    /// Last direction moved.
    pub face: V2,
    pub aim: V2,
    pub moving: bool,
    /// Seconds of invulnerability left.
    pub inv: f32,
    /// Seconds of a roll left.
    pub dodge_t: f32,
    /// Seconds until the ability can be used again.
    pub ability_cd: f32,
    dodge_dir: V2,
    /// Seconds of a ward left.
    pub ward_t: f32,
    /// Seconds of a sprint left.
    pub sprint_t: f32,
    pub rush: Option<RushState>,
    /// Seconds until the Aegis relic can turn another hit.
    pub aegis_cd: f32,
    pub level: u32,
    pub xp: f32,
    pub xp_need: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Fight,
    /// The doors are open and a cache or spring waits in the middle.
    Cleared,
    /// The doors are open and nothing here is left to take.
    Open,
    Dead,
    Won,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Ev {
    Cast(Skill, V2),
    Hit { pos: V2, dmg: f32, crit: bool },
    Kill { pos: V2, kind: Kind, elite: bool },
    Blast { pos: V2, r: f32, hostile: bool, skill: Option<Skill> },
    Beam { a: V2, b: V2, w: f32 },
    Arc { a: V2, b: V2 },
    EnemyBeam { a: V2, b: V2 },
    TotemShot(V2),
    /// The Aegis turned a hit.
    Block,
    GateOpen,
    Shards(V2),
    Hurt(f32),
    /// The ability was used, from here.
    Ability(Ability, V2),
    /// A ward turned a shot back, here.
    Reflect(V2),
    Xp,
    Heal,
    /// A rune shard was picked up: this slot gained this rune.
    Rune(usize, Rune),
    LevelUp,
    Spawn(V2),
    EnemyShot(V2),
    WindUp(V2),
    RoomClear,
    CacheOpen,
    NewRoom,
    NewFloor,
    Coin,
    /// Something was bought at this spot.
    Buy(V2),
    /// The player stepped across the floor to a room they had found.
    Warp,
    /// A rune spelled a word on this slot.
    Word(usize, Word),
    /// Lightning came down on a foe, here.
    Strike(V2),
    Freeze(V2),
    /// The floor shook, this far round.
    Quake(V2, f32),
    /// A blow glanced off a shell.
    Guard(V2),
    ShellBreak(V2),
    /// An elite got up again.
    Rise(V2),
    Rift { from: V2, to: V2 },
    /// A trial's vow was broken, or kept to the end.
    Vow(bool),
    Oath(Oath),
    Reroll,
    /// The last boss has lost a third of itself, and turns on you.
    Turn(V2),
    /// A skill became another.
    Reforge(usize, Skill),
    Boss,
    Revive,
    Dead,
    Won,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    /// Movement, each axis -1..1.
    pub mx: f32,
    pub my: f32,
    /// Where the pointer is in the room, if the player is aiming by hand.
    /// Without it skills aim at the nearest foe.
    pub aim: Option<V2>,
    pub cast: [bool; MAX_SLOTS],
    /// Use the ability (the dodge key).
    pub ability: bool,
    /// Step to this room, if `Sim::can_warp` allows it.
    pub warp: Option<u8>,
}

#[derive(Clone, Copy, Default, Debug)]
pub struct Stats {
    pub kills: u32,
    pub damage: f32,
    pub time: f32,
    pub hurt: f32,
    /// Fights won.
    pub rooms: u32,
}

#[derive(Clone, Copy)]
struct Cast {
    slot: u8,
    origin: V2,
    aim: V2,
    target: V2,
    mult: f32,
    depth: u8,
    delay: f32,
    echo: bool,
    /// Fire from wherever the player is by then.
    follow: bool,
}

pub struct Sim {
    pub rng: Rng,
    pub tiles: [u8; RW * RH],
    flow: [u16; RW * RH],
    /// What the floor does to whoever stands on it: see `gen_ground`.
    pub ground: [u8; RW * RH],
    /// The room's vents, and how long until each blows.
    pub vents: Vec<(V2, f32)>,
    rift_cd: f32,
    /// Changes whenever the room does.
    pub room_serial: u32,
    /// Changes whenever the walls do: a new room, or its doors moving.
    pub layout_serial: u32,
    /// Floor number, from 1.
    pub depth: u32,
    /// This floor's rooms; the first is where it starts.
    pub rooms: Vec<Room>,
    /// The room we are in.
    pub room: usize,
    pub coins: u32,
    /// Seconds since the player last hurt anything.
    pub lull: f32,
    /// Which of `BOSSES` waits at the end of this floor, if one does.
    pub boss: u8,
    /// The ware being stood on, and for how long.
    pub buy: Option<(usize, f32)>,
    pub phase: Phase,
    pub player: Player,
    pub slots: Vec<Slot>,
    pub specs: Vec<Spec>,
    pub boons: [u8; NBOONS],
    pub relics: [bool; NRELICS],
    pub class: Class,
    /// Difficulty: each tier adds 20% to foes' health and 12% to their damage.
    pub tier: u32,
    pub ability: Ability,
    pub tune: Tune,
    /// Seconds the room holds still for: no foe moves and no shot flies.
    pub still_t: f32,
    pub room_kind: RoomKind,
    pub glaives: Vec<Glaive>,
    pub totems: Vec<Totem>,
    pub pools: Vec<Pool>,
    pub enemies: Vec<Enemy>,
    pub shots: Vec<Shot>,
    pub eshots: Vec<EShot>,
    pub blasts: Vec<Blast>,
    pub orbs: Vec<Orb>,
    pub mines: Vec<Mine>,
    pub motes: Vec<Mote>,
    pending: Vec<Cast>,
    pub events: Vec<Ev>,
    pub choice: Option<Choice>,
    pub stats: Stats,
    /// Whether the last floor's stairs have been taken.
    pub won: bool,
    /// And whether the one at the bottom has fallen.
    pub bottomed: bool,
    pub phoenix_used: u32,
    /// Sworn to the stranger.
    pub oaths: [bool; NOATHS],
    /// The trial being fought.
    pub trial: Option<Trial>,
    /// Hands turned down on this floor.
    pub rerolls: u32,
    pub hounds: Vec<Hound>,
    pub fires: Vec<Fire>,
    /// Greatest health gained from HARVEST.
    pub harvested: f32,
    /// Fights won since the Whetstone was found.
    pub honed: u32,
    /// Beside a numbing elite.
    pub numb: bool,
    /// Where sirens draw the player, in pixels a second.
    pub pull: V2,
    /// Where the player's skills would land now.
    target: V2,
    glass_cd: f32,
    quakes: u32,
    waves_left: u32,
    wave_t: f32,
    levels_owed: u32,
    cache_picks: u32,
    next_id: u32,
    tick: u32,
    rush_serial: u32,
}

pub fn tile_centre(tx: usize, ty: usize) -> V2 {
    v2((tx as f32 + 0.5) * TILE, (ty as f32 + 0.5) * TILE)
}
/// Just inside the south door.
pub fn spawn_point() -> V2 {
    door_inside(2)
}
pub fn centre() -> V2 {
    v2(RW as f32 * TILE / 2.0, RH as f32 * TILE / 2.0)
}
/// Where the stairs down appear in a floor's last room.
pub fn stairs_point() -> V2 {
    v2(RW as f32 * TILE / 2.0, 4.5 * TILE)
}

/// Doors are numbered north, east, south, west; this is the step each takes
/// on the floor's map.
pub const DOOR_DIRS: [(i8, i8); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
/// The two wall tiles a door replaces.
pub fn door_tiles(d: usize) -> [usize; 2] {
    match d {
        0 => [RW / 2 - 1, RW / 2],
        1 => [(RH / 2 - 1) * RW + RW - 1, (RH / 2) * RW + RW - 1],
        2 => [(RH - 1) * RW + RW / 2 - 1, (RH - 1) * RW + RW / 2],
        _ => [(RH / 2 - 1) * RW, (RH / 2) * RW],
    }
}
/// The middle of a doorway.
pub fn door_point(d: usize) -> V2 {
    let (w, h) = (RW as f32 * TILE, RH as f32 * TILE);
    match d {
        0 => v2(w / 2.0, TILE / 2.0),
        1 => v2(w - TILE / 2.0, h / 2.0),
        2 => v2(w / 2.0, h - TILE / 2.0),
        _ => v2(TILE / 2.0, h / 2.0),
    }
}
/// Where you stand after coming in through a door.
pub fn door_inside(d: usize) -> V2 {
    let p = door_point(d);
    let (dx, dy) = DOOR_DIRS[d];
    v2(p.x - dx as f32 * 2.0 * TILE, p.y - dy as f32 * 2.0 * TILE)
}

/// 0 is the first act; the four cycle in the endless descent.
pub fn act_of(depth: u32) -> usize {
    ((depth.max(1) - 1) / FLOORS_PER_ACT) as usize % NACTS
}
/// What guards the stairs of a floor.
pub fn exit_kind(depth: u32) -> RoomKind {
    match depth % FLOORS_PER_ACT {
        0 => RoomKind::Boss,
        2 => RoomKind::Mini,
        _ => RoomKind::Fight,
    }
}
/// How hard a floor is, on the scale the foes' numbers were tuned to.
fn level(depth: u32) -> f32 {
    let d = depth.saturating_sub(1) as f32;
    1.0 + 1.45 * d + 0.11 * d * d
}
/// How far a foe gives to a knock: not at all for a hive, hardly for a
/// boss, less for an elite or a brute.
pub fn heft(e: &Enemy) -> f32 {
    match e.kind {
        Kind::Hive => 0.0,
        Kind::Boss => 0.1,
        _ if e.elite || e.kind == Kind::Brute => 0.4,
        _ => 1.0,
    }
}
/// How much frost slows a foe.
fn chill(e: &Enemy) -> f32 {
    if e.chill_t > 0.0 {
        if e.kind == Kind::Boss {
            0.8
        } else {
            0.55
        }
    } else {
        1.0
    }
}
fn hp_scale(depth: u32) -> f32 {
    let d = level(depth) - 1.0;
    1.0 + 0.2 * d + 0.04 * d * d + 0.0095 * d * d * d
}
fn dmg_scale(depth: u32) -> f32 {
    1.0 + 0.13 * (level(depth) - 1.0)
}

/// Add a room of `kind` through a free door of `parent`.
fn attach(rooms: &mut Vec<Room>, parent: usize, kind: RoomKind, rng: &mut Rng) -> Option<usize> {
    let (x, y) = rooms[parent].at;
    let first = rng.range(0, 4) as usize;
    for k in 0..4 {
        let d = (first + k) % 4;
        let at = (x + DOOR_DIRS[d].0, y + DOOR_DIRS[d].1);
        if at.0.abs() > 3 || at.1.abs() > 2 || rooms.iter().any(|r| r.at == at) {
            continue;
        }
        let i = rooms.len();
        rooms.push(Room::new(kind, at, rng.next_u32()));
        rooms[parent].doors[d] = Some(i as u8);
        rooms[i].doors[(d + 2) % 4] = Some(parent as u8);
        return Some(i);
    }
    None
}

/// Lay out a floor: a path of two or three fights from the start to the
/// room with the stairs, and dead ends off it: always a shop, often a
/// spring, a vault or one more fight.
pub fn gen_floor(rng: &mut Rng, depth: u32) -> Vec<Room> {
    'again: loop {
        let mut rooms = vec![Room::new(RoomKind::Start, (0, 0), rng.next_u32())];
        let n = rng.range(1, 3);
        let mut cur = 0;
        for k in 0..=n {
            let kind = if k == n {
                exit_kind(depth)
            } else if depth == 1 && k == 0 {
                RoomKind::Fight
            } else {
                [RoomKind::Fight, RoomKind::Fight, RoomKind::Horde, RoomKind::Hunt][rng.range(0, 4) as usize]
            };
            match attach(&mut rooms, cur, kind, rng) {
                Some(i) => cur = i,
                None => continue 'again,
            }
        }
        let exit = cur;
        rooms[exit].exit = true;
        let mut sides = vec![RoomKind::Shop];
        if rng.chance(0.5) {
            sides.push(RoomKind::Rest);
        }
        if rng.chance(0.3) {
            sides.push(RoomKind::Vault);
        }
        if rng.chance(0.35) {
            sides.push([RoomKind::Fight, RoomKind::Horde, RoomKind::Hunt][rng.range(0, 3) as usize]);
        }
        if depth > 1 {
            // Rooms that want something of you.
            for (kind, p) in [(RoomKind::Altar, 0.25), (RoomKind::Forge, 0.35), (RoomKind::Stranger, 0.28), (RoomKind::Trial, 0.35)] {
                if rng.chance(p) {
                    sides.push(kind);
                }
            }
        }
        for kind in sides {
            let mut placed = false;
            for _ in 0..16 {
                let parent = rng.range(0, rooms.len() as i32) as usize;
                // Nothing lies beyond the stairs, and dead ends stay dead ends.
                if parent != exit && (parent == 0 || rooms[parent].kind.fight()) && attach(&mut rooms, parent, kind, rng).is_some() {
                    placed = true;
                    break;
                }
            }
            if !placed && kind == RoomKind::Shop {
                continue 'again;
            }
        }
        return rooms;
    }
}

/// Lay out a room: a walled box with mirrored clumps of pillars. The middle
/// (for the cache), the entrance and the gate are kept clear, and clumps
/// stay two tiles apart, so every gap is wide enough for anything to pass.
/// The ways in from all four doors are kept clear too. Doors themselves
/// are cut by the run, which knows where they lead.
pub fn gen_room(rng: &mut Rng, kind: RoomKind) -> [u8; RW * RH] {
    let mut t = [0u8; RW * RH];
    for y in 0..RH {
        for x in 0..RW {
            if x == 0 || y == 0 || x == RW - 1 || y == RH - 1 {
                t[y * RW + x] = 1;
            }
        }
    }
    const SHAPES: [&[(i32, i32)]; 7] = [
        &[(0, 0)],
        &[(0, 0), (1, 0)],
        &[(0, 0), (0, 1)],
        &[(0, 0), (1, 0), (0, 1), (1, 1)],
        &[(0, 0), (1, 0), (2, 0)],
        &[(0, 0), (0, 1), (0, 2)],
        &[(0, 0), (1, 0), (0, 1)],
    ];
    let boss = matches!(kind, RoomKind::Boss | RoomKind::Mini);
    let keep_clear = |x: i32, y: i32| {
        let mid = (12..=19).contains(&x) && (7..=12).contains(&y);
        // A boss gets the whole middle of its room.
        let lane = (13..=18).contains(&x) && (boss || !(5..=14).contains(&y));
        let side = (8..=11).contains(&y) && !(8..=23).contains(&x);
        mid || lane || side
    };
    let want = match kind {
        RoomKind::Start | RoomKind::Shop | RoomKind::Altar | RoomKind::Forge | RoomKind::Stranger => 0,
        RoomKind::Boss | RoomKind::Mini => 3,
        _ => rng.range(4, 9),
    };
    let mut placed = 0;
    for _ in 0..200 {
        if placed >= want {
            break;
        }
        let shape = if boss { SHAPES[3] } else { SHAPES[rng.range(0, SHAPES.len() as i32) as usize] };
        let (ox, oy) = (rng.range(3, 15), rng.range(3, RH as i32 - 4));
        // Clear means: no wall within two tiles of any cell, bar the border
        // being exactly two away, and nothing in the kept-clear zones.
        let ok = shape.iter().all(|&(dx, dy)| {
            let (x, y) = (ox + dx, oy + dy);
            if !(3..=15).contains(&x) || !(3..RH as i32 - 3).contains(&y) || keep_clear(x, y) {
                return false;
            }
            for ny in y - 2..=y + 2 {
                for nx in x - 2..=x + 2 {
                    if t[ny as usize * RW + nx as usize] != 0 {
                        return false;
                    }
                }
            }
            true
        });
        if ok {
            for &(dx, dy) in shape {
                let (x, y) = ((ox + dx) as usize, (oy + dy) as usize);
                t[y * RW + x] = 2;
                t[y * RW + (RW - 1 - x)] = 2;
            }
            placed += 1;
        }
    }
    // Pillars were marked 2 so the spacing test saw only the border and
    // earlier clumps the same way on both halves; they are plain walls.
    for c in t.iter_mut() {
        if *c == 2 {
            *c = 1;
        }
    }
    t
}

impl Sim {
    pub fn new(seed: u32) -> Sim {
        Sim::start(seed, Setup::default())
    }

    pub fn with(seed: u32, class: Class, tier: u32) -> Sim {
        Sim::start(seed, Setup { class, tier, ..Setup::default() })
    }

    pub fn start(seed: u32, setup: Setup) -> Sim {
        let Setup { class, tier, weapon, ability, tune } = setup;
        let mut s = Sim {
            rng: Rng::new(seed),
            tiles: [0; RW * RH],
            flow: [u16::MAX; RW * RH],
            ground: [0; RW * RH],
            vents: Vec::new(),
            rift_cd: 0.0,
            room_serial: 0,
            layout_serial: 0,
            depth: 1,
            rooms: Vec::new(),
            room: 0,
            coins: 0,
            lull: 0.0,
            boss: 0,
            buy: None,
            phase: Phase::Fight,
            player: Player {
                pos: spawn_point(),
                hp: 100.0,
                max_hp: 100.0,
                face: v2(0.0, -1.0),
                aim: v2(0.0, -1.0),
                moving: false,
                inv: 0.0,
                dodge_t: 0.0,
                ability_cd: 0.0,
                dodge_dir: V2::ZERO,
                ward_t: 0.0,
                sprint_t: 0.0,
                rush: None,
                aegis_cd: 0.0,
                level: 0,
                xp: 0.0,
                xp_need: 8.0,
            },
            slots: Vec::new(),
            specs: Vec::new(),
            boons: [0; NBOONS],
            relics: [false; NRELICS],
            class,
            tier,
            ability,
            tune,
            still_t: 0.0,
            room_kind: RoomKind::Start,
            glaives: Vec::new(),
            totems: Vec::new(),
            pools: Vec::new(),
            enemies: Vec::new(),
            shots: Vec::new(),
            eshots: Vec::new(),
            blasts: Vec::new(),
            orbs: Vec::new(),
            mines: Vec::new(),
            motes: Vec::new(),
            pending: Vec::new(),
            events: Vec::new(),
            choice: None,
            stats: Stats::default(),
            won: false,
            bottomed: false,
            phoenix_used: 0,
            oaths: [false; NOATHS],
            trial: None,
            rerolls: 0,
            hounds: Vec::new(),
            fires: Vec::new(),
            harvested: 0.0,
            honed: 0,
            numb: false,
            pull: V2::ZERO,
            target: centre(),
            glass_cd: 0.0,
            quakes: 0,
            waves_left: 0,
            wave_t: 0.0,
            levels_owed: 0,
            cache_picks: 0,
            next_id: 1,
            tick: 0,
            rush_serial: 0,
        };
        s.apply(Opt::Skill(weapon));
        s.respec();
        if class == Class::Packrat {
            // A second skill: two of the other starters, at random.
            let mut pool: Vec<Skill> = STARTERS.iter().copied().filter(|&k| k != weapon).collect();
            while pool.len() > 2 {
                let drop = s.rng.range(0, pool.len() as i32) as usize;
                pool.remove(drop);
            }
            s.choice = Some(Choice { kind: ChoiceKind::Start, opts: pool.into_iter().map(Opt::Skill).collect(), more: 0 });
        }
        match class {
            Class::Ox => {
                s.player.max_hp = 150.0;
                s.boons[Boon::Thorns as usize] = 1;
            }
            Class::Flint => s.player.max_hp = 70.0,
            Class::Scribe => {
                s.player.max_hp = 80.0;
                // Any word the skill can carry, but not one that needs another skill.
                let fit: Vec<Word> = WORDS.iter().copied().filter(|w| w.fits(weapon) && w.other(Rune::Link).is_none()).collect();
                let (a, b) = fit[s.rng.range(0, fit.len() as i32) as usize].runes();
                s.set_rune(0, a, 1);
                s.set_rune(0, b, 1);
            }
            Class::Pledged => {
                for _ in 0..2 {
                    if let Some(&Opt::Oath(o)) = s.roll_oaths().first() {
                        s.swear(o);
                    }
                }
            }
            _ => {}
        }
        s.respec();
        s.player.max_hp *= tune.get(Knob::Health);
        s.player.hp = s.player.max_hp;
        s.begin_floor();
        s
    }

    // ------------------------------------------------------------- the room

    pub fn solid(&self, x: f32, y: f32) -> bool {
        if x < 0.0 || y < 0.0 {
            return true;
        }
        let (tx, ty) = ((x / TILE) as usize, (y / TILE) as usize);
        tx >= RW || ty >= RH || self.tiles[ty * RW + tx] != 0
    }
    pub fn blocked(&self, p: V2, r: f32) -> bool {
        let (x0, x1) = (((p.x - r) / TILE).floor() as i32, ((p.x + r) / TILE).floor() as i32);
        let (y0, y1) = (((p.y - r) / TILE).floor() as i32, ((p.y + r) / TILE).floor() as i32);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if tx < 0 || ty < 0 || tx >= RW as i32 || ty >= RH as i32 || self.tiles[ty as usize * RW + tx as usize] != 0
                {
                    return true;
                }
            }
        }
        false
    }
    fn wall_tile(&self, tx: i32, ty: i32) -> bool {
        tx < 0 || ty < 0 || tx >= RW as i32 || ty >= RH as i32 || self.tiles[ty as usize * RW + tx as usize] != 0
    }
    /// Whether a round body of radius `r` at `p` overlaps a wall. Unlike
    /// `blocked`, which tests the square around it, this lets a body tuck
    /// in beside a corner.
    pub fn hits(&self, p: V2, r: f32) -> bool {
        self.push_out(p, r).is_some()
    }
    /// The nearest way out of the first wall tile a round body overlaps.
    fn push_out(&self, p: V2, r: f32) -> Option<V2> {
        let (x0, x1) = (((p.x - r) / TILE).floor() as i32, ((p.x + r) / TILE).floor() as i32);
        let (y0, y1) = (((p.y - r) / TILE).floor() as i32, ((p.y + r) / TILE).floor() as i32);
        for ty in y0..=y1 {
            for tx in x0..=x1 {
                if !self.wall_tile(tx, ty) {
                    continue;
                }
                let (l, t) = (tx as f32 * TILE, ty as f32 * TILE);
                let near = v2(p.x.clamp(l, l + TILE), p.y.clamp(t, t + TILE));
                let d = p - near;
                let len = d.len();
                if len >= r {
                    continue;
                }
                if len > 0.001 {
                    // Outside the tile: straight away from its nearest point,
                    // which rounds a body off a corner.
                    return Some(near + d * (r / len));
                }
                // Inside it: out through the nearest open side.
                let sides = [
                    (p.x - l, v2(l - r, p.y), (-1, 0)),
                    (l + TILE - p.x, v2(l + TILE + r, p.y), (1, 0)),
                    (p.y - t, v2(p.x, t - r), (0, -1)),
                    (t + TILE - p.y, v2(p.x, t + TILE + r), (0, 1)),
                ];
                let mut best: Option<(f32, V2)> = None;
                for (depth, out, (dx, dy)) in sides {
                    if !self.wall_tile(tx + dx, ty + dy) && best.is_none_or(|b| depth < b.0) {
                        best = Some((depth, out));
                    }
                }
                return Some(best.map_or(p, |b| b.1));
            }
        }
        None
    }
    /// Move a round body by `d`. It stops at walls, slides along them and
    /// slips round a corner it only clips, rather than snagging on it.
    pub fn slide(&self, p: V2, d: V2, r: f32) -> V2 {
        const SKIN: f32 = 0.02;
        let mut p = p;
        // Short steps, so nothing fast tunnels through a pillar.
        let n = ((d.len() / (TILE * 0.4)).ceil() as i32).max(1);
        let s = d * (1.0 / n as f32);
        for _ in 0..n {
            let mut np = p + s;
            for _ in 0..4 {
                match self.push_out(np, r) {
                    Some(out) => np = out,
                    None => break,
                }
            }
            if !self.hits(np, r - SKIN) {
                p = np;
                continue;
            }
            // Wedged (a tight corner): fall back to one axis at a time.
            let nx = v2(p.x + s.x, p.y);
            if !self.hits(nx, r - SKIN) {
                p = nx;
            }
            let ny = v2(p.x, p.y + s.y);
            if !self.hits(ny, r - SKIN) {
                p = ny;
            }
        }
        p
    }
    /// Whether nothing solid lies between two points.
    pub fn sees(&self, a: V2, b: V2) -> bool {
        let d = b - a;
        let n = (d.len() / 6.0).ceil().max(1.0) as i32;
        (1..n).all(|i| {
            let p = a + d * (i as f32 / n as f32);
            !self.solid(p.x, p.y)
        })
    }
    /// Whether a body of radius `r` could walk straight from `a` to `b`.
    pub fn clear_path(&self, a: V2, b: V2, r: f32) -> bool {
        let side = (b - a).norm().perp() * r;
        self.sees(a, b) && self.sees(a + side, b + side) && self.sees(a - side, b - side)
    }
    /// How far a ray from `a` along unit `dir` gets before a wall, up to `max`.
    pub fn ray(&self, a: V2, dir: V2, max: f32) -> f32 {
        let mut t = 0.0;
        while t < max {
            let p = a + dir * (t + 3.0);
            if self.solid(p.x, p.y) {
                return t;
            }
            t += 3.0;
        }
        max
    }

    fn hp_mult(&self) -> f32 {
        hp_scale(self.depth) * (1.0 + 0.2 * self.tier as f32) * self.tune.get(Knob::FoeHealth)
    }
    /// What foes' blows are multiplied by here: the floor and the tier.
    pub fn dmg_mult(&self) -> f32 {
        dmg_scale(self.depth) * (1.0 + 0.12 * self.tier as f32)
    }

    /// How fast the player walks now, in pixels a second: behind a ward,
    /// sprinting, or neither.
    pub fn walk_speed(&self) -> f32 {
        let p = &self.player;
        let now = if p.ward_t > 0.0 {
            WARD_SLOW
        } else if p.sprint_t > 0.0 {
            SPRINT_SPEED
        } else {
            1.0
        };
        let numb = if self.numb { NUMB_SLOW } else { 1.0 };
        self.base_walk() * now * numb * self.footing(p.pos)
    }

    /// How fast the player walks with no ward up and no sprint on.
    pub fn base_walk(&self) -> f32 {
        let class = match self.class {
            Class::Ox => 0.9,
            Class::Flint => 1.12,
            _ => 1.0,
        };
        let momentum = if self.has_relic(Relic::Momentum) { 1.15 } else { 1.0 };
        let momentum = momentum * if self.sworn(Oath::Stone) { 0.85 } else { 1.0 };
        // With nothing to fight you stride out.
        let stride = if self.phase == Phase::Fight { 1.0 } else { 1.3 };
        92.0 * (1.0 + 0.08 * self.boons[Boon::Fleet as usize] as f32) * class * momentum * stride
    }

    /// How fast a foe walks now: its pace, slowed by frost, a little quicker
    /// for an elite and deeper down.
    pub fn foe_speed(&self, e: &Enemy) -> f32 {
        let pace = if e.kind == Kind::Boss { BOSSES[e.variant as usize].speed } else { e.kind.def().speed };
        let swift = if e.mark == Some(Mark::Swift) { 1.33 } else { 1.0 };
        pace * chill(e) * swift * if e.elite { 1.1 } else { 1.0 } * (1.0 + 0.015 * level(self.depth).min(20.0)) * self.pace()
    }

    /// What the foes' walks, lunges and charges are multiplied by: the
    /// FOE SPEED knob.
    pub fn pace(&self) -> f32 {
        self.tune.get(Knob::FoeSpeed)
    }

    /// How long the ability waits between uses, Tumble counted.
    pub fn ability_cooldown(&self) -> f32 {
        self.ability.cooldown() * 0.8f32.powi(self.boons[Boon::Tumble as usize] as i32)
    }

    /// Where a blink along `dir` from `from` lands: as far as it goes, up to
    /// its range, on open floor that can be walked to.
    pub fn blink_to(&self, from: V2, dir: V2) -> V2 {
        let mut d = BLINK_RANGE;
        while d > 0.0 {
            let q = from + dir * d;
            if !self.blocked(q, PLAYER_R) && self.flow_at(q) != u16::MAX {
                return q;
            }
            d -= 4.0;
        }
        from
    }

    /// Lay out the floor at `depth` and stand in its first room.
    pub(crate) fn begin_floor(&mut self) {
        self.rooms = gen_floor(&mut self.rng, self.depth);
        let act = act_of(self.depth) as u8;
        self.rerolls = 0;
        if self.depth > 1 && self.has_relic(Relic::Ledger) {
            self.coins += (self.coins / 4).min(40);
        }
        self.boss = match exit_kind(self.depth) {
            RoomKind::Boss if act == 3 => GLEANER,
            RoomKind::Boss => act * 2 + self.rng.range(0, 2) as u8,
            RoomKind::Mini => FIRST_MINI + act,
            _ => 0,
        };
        self.events.push(Ev::NewFloor);
        self.enter_room(0, None);
    }

    /// Walk into room `i`, through door `via` of the room before it.
    pub(crate) fn enter_room(&mut self, i: usize, via: Option<usize>) {
        self.room = i;
        let kind = self.rooms[i].kind;
        self.room_kind = kind;
        self.glaives.clear();
        self.totems.clear();
        self.pools.clear();
        self.hounds.clear();
        self.fires.clear();
        (self.numb, self.pull, self.trial) = (false, V2::ZERO, None);
        self.tiles = gen_room(&mut Rng::new(self.rooms[i].seed), kind);
        self.lay_ground(self.rooms[i].seed, kind);
        self.room_serial += 1;
        self.player.pos = via.map_or(centre(), |d| door_inside((d + 2) % 4));
        self.player.rush = None;
        self.player.dodge_t = 0.0;
        self.player.ward_t = 0.0;
        self.still_t = 0.0;
        self.enemies.clear();
        self.shots.clear();
        self.eshots.clear();
        self.blasts.clear();
        self.orbs.clear();
        self.mines.clear();
        // Nothing gleaned is left behind.
        for m in std::mem::take(&mut self.motes) {
            if m.kind != MoteKind::Heal {
                self.take_mote(m.kind);
            }
        }
        self.pending.clear();
        self.buy = None;
        let first = !self.rooms[i].seen;
        self.rooms[i].seen = true;
        self.waves_left = 0;
        self.events.push(Ev::NewRoom);
        if kind.fight() && !self.rooms[i].cleared {
            self.phase = Phase::Fight;
            self.wave_t = 0.7;
            match kind {
                RoomKind::Boss | RoomKind::Mini => {
                    let at = v2(centre().x, 5.0 * TILE);
                    if self.boss == 5 {
                        // The twins come as a pair, out of step.
                        self.spawn_boss(5, v2(at.x - 44.0, at.y), 1.0);
                        self.spawn_boss(6, v2(at.x + 44.0, at.y), 2.2);
                    } else {
                        self.spawn_boss(self.boss, at, 1.0);
                    }
                    self.events.push(Ev::Boss);
                }
                RoomKind::Hunt => self.waves_left = 1,
                _ if self.depth == 1 && self.stats.rooms == 0 => self.waves_left = 1,
                RoomKind::Trial => {
                    self.waves_left = 2;
                    self.rooms[i].vow().into_iter().for_each(|v| self.take_vow(v));
                }
                // The way down is held harder, and the last acts harder still.
                _ => {
                    self.waves_left = 2
                        + self.rooms[i].exit as u32
                        + (self.depth > 2 * FLOORS_PER_ACT) as u32
                        + self.sworn(Oath::Drove) as u32
                }
            }
        } else {
            self.rooms[i].cleared = true;
            if first && kind == RoomKind::Shop {
                self.stock(i);
            } else if first && kind == RoomKind::Altar {
                self.stock_altar(i);
            } else if first && kind == RoomKind::Forge {
                self.stock_forge(i);
            }
            self.phase = if self.reward_waiting() { Phase::Cleared } else { Phase::Open };
        }
        self.set_doors();
        self.update_flow();
    }

    pub(crate) fn make_boss(&mut self, variant: u8, pos: V2) -> Enemy {
        let def = &BOSSES[variant as usize];
        let hp = def.hp * self.hp_mult();
        let mut b = self.make_enemy(Kind::Boss, pos, false);
        b.variant = variant;
        b.r = def.r;
        b.hp = hp;
        b.max_hp = hp;
        b
    }

    fn spawn_boss(&mut self, variant: u8, pos: V2, wait: f32) {
        let mut b = self.make_boss(variant, pos);
        b.spawn = 1.6;
        b.t = wait;
        self.enemies.push(b);
    }

    /// Shut this room's doors for a fight, or open them.
    fn set_doors(&mut self) {
        let shut = (self.phase == Phase::Fight) as u8;
        for d in 0..4 {
            if self.rooms[self.room].doors[d].is_some() {
                for t in door_tiles(d) {
                    self.tiles[t] = shut;
                }
            }
        }
        self.layout_serial += 1;
    }

    /// Whether this room still has a cache or spring to take.
    fn reward_waiting(&self) -> bool {
        let r = &self.rooms[self.room];
        r.cleared && !r.looted && (r.exit || matches!(r.kind, RoomKind::Rest | RoomKind::Vault | RoomKind::Stranger | RoomKind::Trial))
    }

    /// The stairs down, once the floor's last room is beaten and emptied.
    pub fn stairs(&self) -> Option<V2> {
        let r = &self.rooms[self.room];
        (r.exit && r.cleared && r.looted && self.phase == Phase::Open).then(stairs_point)
    }

    /// Fill a shop's shelves: health, two cards a cache might hold, a boon,
    /// and now and then a relic.
    fn stock(&mut self, i: usize) {
        let mut items = vec![(Item::Heal, 15)];
        for o in self.roll_cache().into_iter().take(2) {
            let price = match o {
                Opt::Skill(_) => 36,
                Opt::Rank(_) => 30,
                _ => 28,
            };
            items.push((Item::Opt(o), price));
        }
        if let Some(&o) = self.roll_boons().first() {
            items.push((Item::Opt(o), 32));
        }
        if self.rng.chance(0.35) {
            if let Some(&o) = self.roll_relics().first() {
                items.push((Item::Opt(o), 75));
            }
        }
        self.shelve(i, items, false);
    }

    /// An altar's offers: two cards a cache might hold and a relic (a boon
    /// once the relics are gone), each for a slice of your greatest health.
    fn stock_altar(&mut self, i: usize) {
        let mut items = Vec::new();
        for o in self.roll_cache().into_iter().take(2) {
            items.push((Item::Opt(o), if matches!(o, Opt::Skill(_)) { 15 } else { 12 }));
        }
        match self.roll_relics().first() {
            Some(&o) => items.push((Item::Opt(o), 25)),
            None => {
                if let Some(&o) = self.roll_boons().first() {
                    items.push((Item::Opt(o), 10));
                }
            }
        }
        self.shelve(i, items, true);
    }

    fn shelve(&mut self, i: usize, items: Vec<(Item, u32)>, blood: bool) {
        let n = items.len() as f32;
        self.rooms[i].wares = items
            .into_iter()
            .enumerate()
            .map(|(k, (item, price))| Ware {
                item,
                price,
                blood,
                sold: false,
                pos: v2(centre().x + (k as f32 - (n - 1.0) / 2.0) * 40.0, centre().y),
            })
            .collect();
    }

    /// Whether you have what a ware costs. An altar leaves you 40 health.
    pub fn can_pay(&self, w: &Ware) -> bool {
        if w.blood {
            self.player.max_hp - w.price as f32 >= 40.0
        } else {
            self.coins >= w.price
        }
    }

    /// Whether you may step from here straight to room `i`: only out of a
    /// fight, and only to a shop or the stairs once you have found them.
    pub fn can_warp(&self, i: usize) -> bool {
        self.phase == Phase::Open
            && self.choice.is_none()
            && i != self.room
            && self.rooms.get(i).is_some_and(|r| r.seen && (r.exit || r.kind == RoomKind::Shop))
    }

    /// Step straight to room `i`, if `can_warp` allows it.
    pub fn warp(&mut self, i: usize) -> bool {
        if !self.can_warp(i) {
            return false;
        }
        self.enter_room(i, None);
        // Set down just inside a door, clear of the shelves and the stairs.
        let d = (0..4).find(|&d| self.rooms[i].doors[d].is_some()).unwrap_or(2);
        self.player.pos = door_inside(d);
        self.events.push(Ev::Warp);
        true
    }

    /// Whether a ware can still be bought and used.
    pub fn for_sale(&self, w: &Ware) -> bool {
        !w.sold
            && match w.item {
                Item::Heal => true,
                Item::Opt(Opt::Skill(k)) => self.slots.len() < MAX_SLOTS && !self.has_skill(k),
                Item::Opt(Opt::Rank(i)) => self.slots.get(i).is_some_and(|x| x.rank < MAX_RANK),
                Item::Opt(Opt::Relic(r)) => !self.relics[r as usize],
                // The forge may have changed the skill a rune was meant for.
                Item::Opt(Opt::Rune(i, r)) => self.slots.get(i).is_some_and(|x| r.fits(x.skill)),
                Item::Opt(Opt::Twin(i, r)) => self.slots.get(i).is_some_and(|x| x.rune(r) > 0),
                Item::Opt(Opt::Reforge(i, k)) => i < self.slots.len() && !self.has_skill(k),
                Item::Opt(_) => true,
            }
    }

    fn buy_ware(&mut self, i: usize) {
        let w = self.rooms[self.room].wares[i];
        if w.blood {
            self.player.max_hp -= w.price as f32;
            self.player.hp = self.player.hp.min(self.player.max_hp);
        } else {
            self.coins -= w.price;
        }
        self.rooms[self.room].wares[i].sold = true;
        match w.item {
            Item::Heal => {
                self.player.hp = (self.player.hp + self.player.max_hp * 0.4).min(self.player.max_hp);
                self.events.push(Ev::Heal);
            }
            Item::Opt(o) => {
                self.apply(o);
                self.respec();
            }
        }
        self.events.push(Ev::Buy(w.pos));
    }

    /// The door the player is standing in, if any.
    fn door_at(&self) -> Option<usize> {
        let p = self.player.pos;
        (0..4).find(|&d| {
            let c = door_point(d);
            let (along, across) = if d % 2 == 0 { (p.x - c.x, p.y - c.y) } else { (p.y - c.y, p.x - c.x) };
            self.rooms[self.room].doors[d].is_some() && along.abs() < TILE && across.abs() < 4.5
        })
    }

    pub(crate) fn make_enemy(&mut self, kind: Kind, pos: V2, elite: bool) -> Enemy {
        let d = kind.def();
        let boost = if elite { 3.2 } else { 1.0 };
        let hp = d.hp * self.hp_mult() * boost;
        self.next_id += 1;
        let mut e = Enemy {
            id: self.next_id,
            kind,
            pos,
            vel: V2::ZERO,
            hp,
            max_hp: hp,
            r: d.r * if elite { 1.2 } else { 1.0 },
            elite,
            state: 0,
            t: self.rng.span(0.6, 1.8),
            aim: v2(0.0, 1.0),
            facing: v2(0.0, 1.0),
            spawn: 0.8,
            flash: 0.0,
            burn: 0.0,
            burn_t: 0.0,
            chill_t: 0.0,
            shock: 0.0,
            shock_t: 0.0,
            tell: 0.0,
            reach: 0.0,
            from: pos,
            goal: pos,
            burn_tick: 0.0,
            last_slot: NO_SLOT,
            rush_mark: 0,
            step: 0,
            cool: 0.0,
            moves: 0,
            variant: 0,
            rays: 0,
            lift: 0.0,
            under: false,
            mark: None,
            mark_t: 0.0,
            shell: 0.0,
            spent: false,
            frozen: 0.0,
            thaw: 0.0,
            turned: 0,
            shells: 0,
        };
        if elite && self.depth > 1 {
            self.mark(&mut e);
        }
        e
    }

    /// A free spot at least `min` from the player.
    fn spawn_spot(&mut self, min: f32) -> V2 {
        for _ in 0..40 {
            let (tx, ty) = (self.rng.range(1, RW as i32 - 1) as usize, self.rng.range(1, RH as i32 - 1) as usize);
            let p = tile_centre(tx, ty);
            if self.tiles[ty * RW + tx] == 0 && p.dist(self.player.pos) >= min {
                return p;
            }
        }
        centre()
    }

    fn spawn_wave(&mut self) {
        let act = act_of(self.depth);
        // Each act has its own; past the last floor they all turn up.
        const POOLS: [&[Kind]; NACTS] = [
            &[Kind::Grub, Kind::Grub, Kind::Dart, Kind::Spitter, Kind::Splitter, Kind::Hopper, Kind::Hive],
            &[Kind::Cinder, Kind::Cinder, Kind::Bomber, Kind::Brute, Kind::Mortar, Kind::Lancer],
            &[Kind::Wisp, Kind::Wisp, Kind::Wraith, Kind::Weaver, Kind::Blinker, Kind::Husk],
            &[Kind::Polyp, Kind::Polyp, Kind::Crab, Kind::Angler, Kind::Urchin, Kind::Siren],
        ];
        const SWARMS: [&[Kind]; NACTS] = [
            &[Kind::Grub, Kind::Mite, Kind::Mite, Kind::Dart],
            &[Kind::Cinder, Kind::Cinder, Kind::Bomber],
            &[Kind::Wisp, Kind::Wisp, Kind::Wraith],
            &[Kind::Polyp, Kind::Polyp, Kind::Polyp, Kind::Angler],
        ];
        let deep = self.depth > BOTTOM;
        let all: Vec<Kind> = POOLS.iter().flat_map(|p| p.iter().copied()).collect();
        let pool: &[Kind] = if deep { &all } else { POOLS[act] };
        // A hive never comes to you, and a lone first skill may be one that
        // waits to be walked into: none on the first floor.
        let pool = if self.depth == 1 { &pool[..pool.len() - 1] } else { pool };
        if self.room_kind == RoomKind::Hunt {
            // A handful of elites and nothing else.
            let n = ((2 + self.depth / 3) as f32 * self.tune.get(Knob::FoeCount)).round().max(1.0) as u32;
            for _ in 0..n {
                let kind = loop {
                    let k = pool[self.rng.range(0, pool.len() as i32) as usize];
                    if !matches!(k, Kind::Hive | Kind::Bomber) {
                        break k;
                    }
                };
                let pos = self.spawn_spot(90.0);
                let e = self.make_enemy(kind, pos, true);
                self.enemies.push(e);
                self.events.push(Ev::Spawn(pos));
            }
            return;
        }
        let horde = self.room_kind == RoomKind::Horde;
        let pool: &[Kind] = if horde { SWARMS[act] } else { pool };
        let mut budget = (7.0 + 2.6 * level(self.depth)) * if horde { 1.6 } else { 1.0 } * self.tune.get(Knob::FoeCount);
        // The very first fight is gentle: grubs and a dart or two.
        let pool = if self.depth == 1 && self.stats.rooms == 0 { &pool[..3] } else { pool };
        // The last wave before the stairs is led by an elite.
        let mut guard = self.rooms[self.room].exit && self.waves_left == 0;
        let tier = self.tier as f32;
        let elite_p = if horde { 0.0 } else { (0.02 * (level(self.depth) - 1.0) + 0.03 * tier).clamp(0.0, 0.10 + 0.03 * tier) };
        let elite_p = if self.sworn(Oath::Quarry) && !horde { elite_p * 2.0 + 0.03 } else { elite_p };
        let elite_p = (elite_p * self.tune.get(Knob::Elites)).min(1.0);
        let mut tries = 0;
        while budget >= 1.0 && self.enemies.len() < MAX_ENEMIES - 4 && tries < 60 {
            tries += 1;
            let kind = pool[self.rng.range(0, pool.len() as i32) as usize];
            let elite = self.rng.chance(elite_p) || guard;
            let cost = kind.def().cost * if elite { 3.0 } else { 1.0 };
            if cost > budget && !guard {
                continue;
            }
            guard = false;
            budget -= cost;
            let pos = self.spawn_spot(90.0);
            let e = self.make_enemy(kind, pos, elite);
            self.enemies.push(e);
            self.events.push(Ev::Spawn(pos));
        }
    }

    fn update_flow(&mut self) {
        self.flow = [u16::MAX; RW * RH];
        let p = self.player.pos;
        let (px, py) = (((p.x / TILE) as usize).min(RW - 1), ((p.y / TILE) as usize).min(RH - 1));
        let mut queue = [0u16; RW * RH];
        let (mut head, mut tail) = (0, 0);
        self.flow[py * RW + px] = 0;
        queue[tail] = (py * RW + px) as u16;
        tail += 1;
        while head < tail {
            let i = queue[head] as usize;
            head += 1;
            let d = self.flow[i] + 1;
            let (x, y) = (i % RW, i / RW);
            for (nx, ny) in [(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))] {
                if nx < RW && ny < RH {
                    let j = ny * RW + nx;
                    if self.tiles[j] == 0 && self.flow[j] == u16::MAX {
                        self.flow[j] = d;
                        queue[tail] = j as u16;
                        tail += 1;
                    }
                }
            }
        }
    }

    /// Steps from this spot to the player along the floor (`u16::MAX` if walled off).
    pub fn flow_at(&self, p: V2) -> u16 {
        let (tx, ty) = ((p.x / TILE) as usize, (p.y / TILE) as usize);
        if tx < RW && ty < RH {
            self.flow[ty * RW + tx]
        } else {
            u16::MAX
        }
    }

    /// The way to walk from `p` to reach the player around the pillars.
    fn flow_dir(&self, p: V2) -> V2 {
        let (tx, ty) = (((p.x / TILE) as usize).min(RW - 1), ((p.y / TILE) as usize).min(RH - 1));
        let mut best = (self.flow[ty * RW + tx], None);
        for (nx, ny) in [(tx + 1, ty), (tx.wrapping_sub(1), ty), (tx, ty + 1), (tx, ty.wrapping_sub(1))] {
            if nx < RW && ny < RH && self.flow[ny * RW + nx] < best.0 {
                best = (self.flow[ny * RW + nx], Some((nx, ny)));
            }
        }
        match best.1 {
            Some((nx, ny)) => (tile_centre(nx, ny) - p).norm(),
            None => (self.player.pos - p).norm(),
        }
    }

    // ------------------------------------------------------------ the build

    fn respec(&mut self) {
        self.specs = self.slots.iter().map(|s| spec(s, &self.boons, &self.relics, self.class)).collect();
        let (hunger, fever) = (self.sworn(Oath::Hunger), self.sworn(Oath::Fever));
        for sp in self.specs.iter_mut() {
            if hunger {
                sp.dmg *= 1.35;
            }
            if fever {
                sp.cd = (sp.cd * 0.75).max(0.1);
            }
        }
    }
    pub fn boon(&self, b: Boon) -> u32 {
        self.boons[b as usize] as u32
    }
    pub fn has_skill(&self, s: Skill) -> bool {
        self.slots.iter().any(|x| x.skill == s)
    }

    fn roll_boons(&mut self) -> Vec<Opt> {
        let mut pool: Vec<Boon> =
            BOONS.iter().copied().filter(|&b| b != Boon::Phoenix || self.boon(b) <= self.phoenix_used).collect();
        let mut out = Vec::new();
        while out.len() < 3 && !pool.is_empty() {
            let i = self.rng.range(0, pool.len() as i32) as usize;
            out.push(Opt::Boon(pool.swap_remove(i)));
        }
        out
    }

    fn roll_cache(&mut self) -> Vec<Opt> {
        let mut pool: Vec<(Opt, f32)> = Vec::new();
        if self.slots.len() < MAX_SLOTS {
            let w = if self.slots.len() < 2 { 3.0 } else { 1.0 };
            for s in SKILLS {
                if !self.has_skill(s) {
                    pool.push((Opt::Skill(s), w));
                }
            }
        }
        for (i, slot) in self.slots.iter().enumerate() {
            for r in RUNES {
                if r.fits(slot.skill) && (r != Rune::Link || self.slots.len() > 1) && slot.runes[r as usize] < 99 {
                    // One that would spell a word comes up more often.
                    pool.push((Opt::Rune(i, r), if finishes(slot, r).is_empty() { 1.0 } else { 1.8 }));
                }
            }
            if slot.rank < MAX_RANK {
                pool.push((Opt::Rank(i), 0.9));
            }
        }
        let mut out = Vec::new();
        // The first cache always offers a second skill.
        let mut need_skill = self.slots.len() == 1;
        let cards = if self.class == Class::Packrat { 2 } else { 3 } + self.has_relic(Relic::Oracle) as usize;
        while out.len() < cards && !pool.is_empty() {
            let total: f32 = pool.iter().filter(|c| !need_skill || matches!(c.0, Opt::Skill(_))).map(|c| c.1).sum();
            let mut roll = self.rng.f() * total;
            let mut pick = pool.len() - 1;
            for (i, c) in pool.iter().enumerate() {
                if need_skill && !matches!(c.0, Opt::Skill(_)) {
                    continue;
                }
                pick = i;
                roll -= c.1;
                if roll <= 0.0 {
                    break;
                }
            }
            need_skill = false;
            out.push(pool.swap_remove(pick).0);
        }
        out
    }

    fn roll_relics(&mut self) -> Vec<Opt> {
        let mut pool: Vec<Relic> = RELICS.iter().copied().filter(|&r| !self.relics[r as usize]).collect();
        let mut out = Vec::new();
        while out.len() < 3 && !pool.is_empty() {
            let i = self.rng.range(0, pool.len() as i32) as usize;
            out.push(Opt::Relic(pool.swap_remove(i)));
        }
        out
    }

    pub fn has_relic(&self, r: Relic) -> bool {
        self.relics[r as usize]
    }

    /// A cache or spring is done with: the room has nothing more to give.
    fn finish_reward(&mut self) {
        self.phase = Phase::Open;
        if self.rooms[self.room].exit {
            self.events.push(Ev::GateOpen);
        }
    }

    fn apply(&mut self, opt: Opt) {
        match opt {
            Opt::Skill(s) => {
                if self.slots.len() < MAX_SLOTS && !self.has_skill(s) {
                    self.slots.push(Slot::new(s));
                }
            }
            Opt::Rune(slot, r) => self.set_rune(slot, r, 1),
            Opt::Twin(slot, r) => {
                let n = self.slots.get(slot).map_or(0, |s| s.runes[r as usize]);
                self.set_rune(slot, r, n);
            }
            Opt::Reforge(slot, k) => {
                if !self.has_skill(k) {
                    if let Some(s) = self.slots.get_mut(slot) {
                        s.skill = k;
                        s.cd = 0.0;
                        self.events.push(Ev::Reforge(slot, k));
                    }
                }
            }
            Opt::Oath(o) => self.swear(o),
            Opt::Refuse => self.coins += WALK_ON_COINS,
            Opt::Rank(slot) => {
                if let Some(s) = self.slots.get_mut(slot) {
                    s.rank = (s.rank + 1).min(MAX_RANK);
                }
            }
            Opt::Boon(b) => {
                self.boons[b as usize] = self.boons[b as usize].saturating_add(1);
                if b == Boon::Vigor {
                    self.player.max_hp += 25.0;
                    self.player.hp = (self.player.hp + 25.0).min(self.player.max_hp);
                }
            }
            Opt::Relic(r) => {
                self.relics[r as usize] = true;
                if r == Relic::Glass {
                    self.player.max_hp = (self.player.max_hp * 0.5).max(20.0);
                    self.player.hp = self.player.hp.min(self.player.max_hp);
                }
            }
        }
    }

    /// Take option `i` of the open choice.
    pub fn choose(&mut self, i: usize) {
        let Some(ch) = self.choice.take() else { return };
        let Some(&opt) = ch.opts.get(i) else {
            self.choice = Some(ch);
            return;
        };
        self.apply(opt);
        self.respec();
        match ch.kind {
            ChoiceKind::Cache | ChoiceKind::Relic => {
                self.cache_picks = ch.more;
                let opts = if ch.more > 0 { self.roll_cache() } else { Vec::new() };
                if opts.is_empty() {
                    self.finish_reward();
                } else {
                    self.choice = Some(Choice { kind: ChoiceKind::Cache, opts, more: ch.more - 1 });
                }
            }
            _ => {}
        }
    }

    /// After a win, keep going down.
    pub fn descend(&mut self) {
        if self.phase == Phase::Won {
            self.depth += 1;
            self.begin_floor();
        }
    }

    // ----------------------------------------------------------------- step

    pub fn step(&mut self, inp: &Input) {
        if self.choice.is_some() || matches!(self.phase, Phase::Dead | Phase::Won) {
            return;
        }
        if inp.warp.is_some_and(|i| self.warp(i as usize)) {
            return;
        }
        self.tick += 1;
        self.stats.time += DT;
        self.lull += DT;
        self.quakes = 0;
        self.glass_cd = (self.glass_cd - DT).max(0.0);
        let still = self.still_t > 0.0;
        self.still_t = (self.still_t - DT).max(0.0);
        self.update_player(inp);
        self.update_ground(still);
        self.update_trial();
        (self.numb, self.pull) = (false, V2::ZERO);
        self.update_pending();
        self.update_shots();
        self.update_orbs();
        self.update_mines();
        self.update_glaives();
        self.update_totems();
        self.update_pools();
        self.update_hounds();
        self.update_fires();
        self.update_blasts(still);
        if !still {
            self.update_enemies();
            self.update_eshots();
        }
        self.update_motes();
        self.enemies.retain(|e| e.hp > 0.0);
        if self.tick.is_multiple_of(8) {
            self.update_flow();
        }
        self.update_phase();
        if self.choice.is_none() && self.levels_owed > 0 && self.phase != Phase::Dead {
            self.levels_owed -= 1;
            let opts = self.roll_boons();
            self.choice = Some(Choice { kind: ChoiceKind::Level, opts, more: 0 });
        }
    }

    fn update_phase(&mut self) {
        match self.phase {
            Phase::Fight => {
                self.wave_t -= DT;
                if self.waves_left > 0 && (self.wave_t <= 0.0 || self.enemies.len() <= 3) {
                    self.waves_left -= 1;
                    self.wave_t = 10.0;
                    self.spawn_wave();
                } else if self.waves_left == 0 && self.enemies.is_empty() {
                    self.rooms[self.room].cleared = true;
                    self.stats.rooms += 1;
                    self.eshots.clear();
                    self.blasts.retain(|b| !b.hostile);
                    self.honed += self.has_relic(Relic::Whetstone) as u32;
                    self.fires.clear();
                    let (heal, coins) = match self.room_kind {
                        RoomKind::Trial => (0.04, self.end_trial()),
                        RoomKind::Boss => (0.35, 0),
                        RoomKind::Mini => (0.15, 0),
                        RoomKind::Horde => (0.04, 10),
                        _ => (0.04, 6),
                    };
                    self.player.hp = (self.player.hp + self.player.max_hp * heal).min(self.player.max_hp);
                    self.pay(centre(), coins);
                    if matches!(self.room_kind, RoomKind::Mini | RoomKind::Hunt) {
                        self.drop_mote(centre(), MoteKind::Rune);
                    }
                    self.phase = if self.reward_waiting() { Phase::Cleared } else { Phase::Open };
                    self.set_doors();
                    self.events.push(Ev::RoomClear);
                }
            }
            Phase::Cleared => {
                if self.player.pos.dist(centre()) < 14.0 {
                    self.rooms[self.room].looted = true;
                    self.events.push(Ev::CacheOpen);
                    if self.room_kind == RoomKind::Rest {
                        // The spring: health and a boon.
                        self.player.hp = (self.player.hp + self.player.max_hp * 0.3).min(self.player.max_hp);
                        self.events.push(Ev::Heal);
                        let opts = self.roll_boons();
                        self.finish_reward();
                        self.choice = Some(Choice { kind: ChoiceKind::Spring, opts, more: 0 });
                        return;
                    }
                    if self.room_kind == RoomKind::Stranger {
                        let opts = self.roll_oaths();
                        self.finish_reward();
                        self.choice = Some(Choice { kind: ChoiceKind::Stranger, opts, more: 0 });
                        return;
                    }
                    // A boss gives up a relic, then a cache like any other.
                    let relics = if self.room_kind == RoomKind::Boss { self.roll_relics() } else { Vec::new() };
                    if !relics.is_empty() {
                        self.choice = Some(Choice { kind: ChoiceKind::Relic, opts: relics, more: 1 });
                        return;
                    }
                    let picks = if matches!(self.room_kind, RoomKind::Mini | RoomKind::Trial) { 2 } else { 1 };
                    let opts = self.roll_cache();
                    if opts.is_empty() {
                        self.finish_reward();
                    } else {
                        self.choice = Some(Choice { kind: ChoiceKind::Cache, opts, more: picks - 1 });
                    }
                } else {
                    self.use_doors();
                }
            }
            Phase::Open => {
                let pp = self.player.pos;
                if self.stairs().is_some_and(|st| st.dist(pp) < 10.0) {
                    if (self.depth == LAST_FLOOR && !self.won) || (self.depth == BOTTOM && !self.bottomed) {
                        self.won = true;
                        self.bottomed = self.depth == BOTTOM;
                        self.phase = Phase::Won;
                        self.events.push(Ev::Won);
                    } else {
                        self.depth += 1;
                        self.begin_floor();
                    }
                    return;
                }
                // Stand on a ware you can pay for and it is yours.
                let near = self.rooms[self.room].wares.iter().position(|w| self.for_sale(w) && w.pos.dist(pp) < 10.0);
                self.buy = match near {
                    Some(i) if self.can_pay(&self.rooms[self.room].wares[i]) => {
                        let t = match self.buy {
                            Some((j, t)) if j == i => t + DT,
                            _ => 0.0,
                        };
                        if t >= 0.7 {
                            self.buy_ware(i);
                            None
                        } else {
                            Some((i, t))
                        }
                    }
                    _ => None,
                };
                self.use_doors();
            }
            Phase::Dead | Phase::Won => {}
        }
    }

    fn use_doors(&mut self) {
        if let Some(d) = self.door_at() {
            let next = self.rooms[self.room].doors[d].unwrap_or(0) as usize;
            self.enter_room(next, Some(d));
        }
    }

    /// Scatter `coins` from `pos`, a few to a mote.
    fn pay(&mut self, pos: V2, coins: u32) {
        let mut left = coins;
        while left > 0 {
            let v = left.min(if coins > 12 { 5 } else { 2 });
            self.drop_mote(pos, MoteKind::Coin(v));
            left -= v;
        }
    }

    fn nearest_enemy(&self, p: V2, max: f32, skip: &[u32]) -> Option<usize> {
        let mut best = (max, None);
        for (i, e) in self.enemies.iter().enumerate() {
            if e.up() && !skip.contains(&e.id) {
                let d = e.pos.dist(p) - e.r;
                if d < best.0 {
                    best = (d, Some(i));
                }
            }
        }
        best.1
    }

    fn update_player(&mut self, inp: &Input) {
        let p = &mut self.player;
        p.inv = (p.inv - DT).max(0.0);
        p.ability_cd = (p.ability_cd - DT).max(0.0);
        p.ward_t = (p.ward_t - DT).max(0.0);
        p.sprint_t = (p.sprint_t - DT).max(0.0);
        p.aegis_cd = (p.aegis_cd - DT).max(0.0);
        let mv = v2(inp.mx.clamp(-1.0, 1.0), inp.my.clamp(-1.0, 1.0));
        let mv = if mv.len() > 1.0 { mv.norm() } else { mv };
        p.moving = mv.len() > 0.1;
        if p.moving {
            p.face = mv.norm();
        }
        let regen = 0.4 * self.boons[Boon::Mend as usize] as f32;
        p.hp = (p.hp + regen * DT).min(p.max_hp);

        // Aim: the pointer if there is one, else the nearest foe in sight,
        // else any foe, else the way we're walking.
        let pos = p.pos;
        let face = p.face;
        let (aim, target) = match inp.aim {
            Some(at) if at.dist(pos) > 1.0 => {
                let d = at - pos;
                ((d).norm(), pos + d.norm() * d.len().min(170.0))
            }
            _ => {
                let mut best: (f32, Option<V2>) = (f32::MAX, None);
                for e in &self.enemies {
                    if e.up() {
                        let mut d = e.pos.dist(pos);
                        if d > 230.0 || !self.sees(pos, e.pos) {
                            d += 1000.0;
                        }
                        if d < best.0 {
                            best = (d, Some(e.pos));
                        }
                    }
                }
                match best.1 {
                    Some(at) => ((at - pos).norm(), pos + (at - pos).norm() * at.dist(pos).min(170.0)),
                    None => (face, pos + face * 60.0),
                }
            }
        };
        let aim = if aim == V2::ZERO { face } else { aim };
        self.player.aim = aim;
        self.target = target;
        // What the floor does, and the sirens.
        let carried = self.pull + self.drift(pos);

        // Movement: a rush or a roll overrides walking.
        let speed = self.walk_speed();
        if let Some(mut r) = self.player.rush {
            r.t -= DT;
            let np = self.slide(pos, r.dir * (520.0 * DT), PLAYER_R);
            self.player.pos = np;
            self.player.inv = self.player.inv.max(0.1);
            for i in 0..self.enemies.len() {
                let e = &self.enemies[i];
                if e.rush_mark != r.mark && e.pos.dist(np) < e.r + 12.0 {
                    self.enemies[i].rush_mark = r.mark;
                    self.hurt_enemy(i, r.dmg, r.src, r.dir * 60.0);
                }
            }
            let fork = self.specs.get(r.src.slot as usize).map_or(0, |s| s.fork);
            r.trail -= DT;
            if fork > 0 && r.trail <= 0.0 {
                r.trail = 0.05 / fork as f32;
                let area = self.specs[r.src.slot as usize].area;
                self.add_blast(np, 20.0 * area, r.dmg * 0.5, 0.12, Some(Skill::Rush), r.src, 0);
            }
            self.player.rush = if r.t > 0.0 { Some(r) } else { None };
        } else if self.player.dodge_t > 0.0 {
            self.player.dodge_t -= DT;
            let d = self.player.dodge_dir;
            self.player.pos = self.slide(pos, d * (300.0 * DT), PLAYER_R);
            self.player.inv = self.player.inv.max(0.08);
        } else {
            self.player.pos = self.slide(pos, (mv * speed + carried) * DT, PLAYER_R);
            if inp.ability && self.player.ability_cd <= 0.0 {
                let dir = if self.player.moving { face } else { aim };
                self.use_ability(dir);
            }
        }

        // Casting.
        for i in 0..self.slots.len() {
            let s = &mut self.slots[i];
            s.cd = (s.cd - DT).max(0.0);
            s.link_icd = (s.link_icd - DT).max(0.0);
            if inp.cast[i] && s.cd <= 0.0 && self.player.rush.is_none() {
                s.cd = self.specs[i].cd;
                s.casts += 1;
                let surge = self.specs[i].surge;
                let fourth = s.casts.is_multiple_of(4);
                let mult = if surge > 0 && fourth { 1.0 + surge as f32 } else { 1.0 };
                let origin = self.player.pos;
                if fourth && self.word(i as u8, Word::Storm) > 0 {
                    self.call_storm(i as u8);
                }
                let flurry = self.word(i as u8, Word::Flurry);
                if flurry > 0 && self.rng.chance((0.2 * flurry as f32).min(0.6)) {
                    self.slots[i].cd = 0.1;
                }
                let c = Cast { slot: i as u8, origin, aim, target, mult, depth: 0, delay: 0.0, echo: false, follow: true };
                self.cast(c);
                if self.has_relic(Relic::Chorus) && self.rng.chance(0.2) && self.pending.len() < MAX_PENDING {
                    // The whole cast again, echoes and all. A rush only repeats its blast.
                    self.pending.push(Cast { delay: 0.18, depth: 1, ..c });
                }
            }
        }
    }

    /// The dodge key, along `dir`.
    fn use_ability(&mut self, dir: V2) {
        let from = self.player.pos;
        match self.ability {
            Ability::Roll => {
                self.player.dodge_t = ROLL_T;
                self.player.inv = self.player.inv.max(ROLL_SAFE);
                self.player.dodge_dir = dir;
            }
            Ability::Blink => {
                self.player.pos = self.blink_to(from, dir);
                self.player.inv = self.player.inv.max(BLINK_SAFE);
            }
            Ability::Ward => {
                self.player.ward_t = WARD_T;
                self.player.inv = self.player.inv.max(WARD_T);
            }
            Ability::Shove => {
                for e in self.enemies.iter_mut() {
                    if e.up() && e.pos.dist(from) < SHOVE_R + e.r {
                        let away = if e.pos.dist(from) > 0.5 { (e.pos - from).norm() } else { dir };
                        e.vel += away * (SHOVE_KNOCK * heft(e));
                    }
                }
                self.eshots.retain(|s| s.pos.dist(from) >= SHOVE_R);
                self.player.inv = self.player.inv.max(SHOVE_SAFE);
            }
            Ability::Sprint => self.player.sprint_t = SPRINT_T,
            Ability::Still => self.still_t = STILL_T,
        }
        self.player.ability_cd = self.ability_cooldown();
        self.events.push(Ev::Ability(self.ability, from));
        self.break_vow(Vow::Grounded);
        if self.has_relic(Relic::Reflex) && !self.slots.is_empty() {
            // As a repeat, so that a rush doesn't take the ability's place.
            let (origin, aim, target) = (self.player.pos, self.player.aim, self.target);
            self.cast(Cast { slot: 0, origin, aim, target, mult: 1.0, depth: 1, delay: 0.0, echo: false, follow: false });
        }
    }

    fn update_pending(&mut self) {
        let mut i = 0;
        while i < self.pending.len() {
            self.pending[i].delay -= DT;
            if self.pending[i].delay <= 0.0 {
                let mut c = self.pending.swap_remove(i);
                if c.follow {
                    c.origin = self.player.pos;
                    c.aim = self.player.aim;
                }
                self.cast(c);
            } else {
                i += 1;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_blast(&mut self, pos: V2, r: f32, dmg: f32, delay: f32, skill: Option<Skill>, src: Src, split: u32) {
        if self.blasts.len() < MAX_BLASTS {
            self.blasts.push(Blast { pos, r, dmg, delay, wait: delay, hostile: false, skill, src, split, owner: 0, scald: false });
        }
    }
    fn add_threat(&mut self, pos: V2, r: f32, dmg: f32, delay: f32, owner: u32) {
        if self.blasts.len() < MAX_BLASTS {
            let src = Src { slot: NO_SLOT, depth: 9 };
            self.blasts.push(Blast { pos, r, dmg, delay, wait: delay, hostile: true, skill: None, src, split: 0, owner, scald: false });
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn add_shot(&mut self, pos: V2, vel: V2, r: f32, dmg: f32, life: f32, src: Src, sp: &Spec, shard: bool) {
        if self.shots.len() < MAX_SHOTS {
            self.shots.push(Shot {
                pos,
                vel,
                r,
                dmg,
                life,
                pierce: if shard { 0 } else { 2 * sp.pierce as i32 },
                seek: if shard { 0 } else { sp.seek },
                split: if shard { 0 } else { sp.split },
                shard,
                src,
                hit: [0; 6],
                hits: 0,
            });
        }
    }

    fn shards(&mut self, pos: V2, n: u32, dmg: f32, src: Src, skip: u32) {
        let Some(&sp) = self.specs.get(src.slot as usize) else { return };
        let a0 = self.rng.span(0.0, TAU);
        for k in 0..n {
            let a = a0 + TAU * k as f32 / n as f32;
            self.add_shot(pos, V2::from_angle(a) * 210.0, 2.0, dmg, 0.32, src, &sp, true);
            let swarm = sp.words[Word::Swarm as usize] as u32;
            if let Some(s) = self.shots.last_mut().filter(|s| s.shard && s.hits == 0) {
                // Not into the foe the parent just hit.
                if skip != 0 {
                    s.hit[0] = skip;
                    s.hits = 1;
                }
                if swarm > 0 {
                    s.seek = 1 + swarm;
                    s.life = 0.6;
                }
            }
        }
        self.events.push(Ev::Shards(pos));
    }

    fn cast(&mut self, c: Cast) {
        let Some(&sp) = self.specs.get(c.slot as usize) else { return };
        let skill = self.slots[c.slot as usize].skill;
        let src = Src { slot: c.slot, depth: c.depth };
        let dmg = sp.dmg * c.mult;
        if !c.echo {
            let canon = (0.5 + 0.25 * sp.words[Word::Canon as usize] as f32).min(1.0);
            for k in 1..=sp.echo {
                if self.pending.len() < MAX_PENDING {
                    self.pending.push(Cast { delay: 0.26 * k as f32, mult: c.mult * canon, echo: true, ..c });
                }
            }
        }
        self.events.push(Ev::Cast(skill, c.origin));
        let aim = if c.aim == V2::ZERO { v2(0.0, -1.0) } else { c.aim };
        match skill {
            Skill::Bolt => {
                let n = 1 + 2 * sp.fork;
                let gap = (0.2f32).min(2.6 / n as f32);
                for k in 0..n {
                    let a = (k as f32 - (n - 1) as f32 / 2.0) * gap;
                    self.add_shot(c.origin + aim * 6.0, aim.rot(a) * 280.0, 3.0 * sp.area, dmg, 0.8, src, &sp, false);
                }
            }
            Skill::Lance => {
                let n = 1 + 2 * sp.fork;
                let gap = (0.22f32).min(3.0 / n as f32);
                let w = 4.0 * sp.area;
                for k in 0..n {
                    let dir = aim.rot((k as f32 - (n - 1) as f32 / 2.0) * gap);
                    let len = self.ray(c.origin, dir, 240.0);
                    let end = c.origin + dir * len;
                    self.events.push(Ev::Beam { a: c.origin, b: end, w });
                    for i in 0..self.enemies.len() {
                        let e = &self.enemies[i];
                        if seg_dist(e.pos, c.origin, end) < w + e.r {
                            self.hurt_enemy(i, dmg, src, dir * 40.0);
                        }
                    }
                }
            }
            Skill::Chain => {
                let arcs = 1 + sp.fork;
                let hops = 3 + 2 * sp.pierce;
                let mut first: Vec<u32> = Vec::new();
                for _ in 0..arcs {
                    let mut seen: Vec<u32> = first.clone();
                    let mut from = c.origin;
                    let mut d = dmg;
                    let mut look = (c.origin + aim * 45.0, 125.0 * sp.area);
                    for h in 0..=hops {
                        let Some(i) = self.nearest_enemy(look.0, look.1, &seen) else {
                            if h == 0 && first.is_empty() {
                                self.events.push(Ev::Arc { a: from, b: from + aim * 40.0 });
                            }
                            break;
                        };
                        let e = self.enemies[i];
                        if h == 0 {
                            first.push(e.id);
                        }
                        seen.push(e.id);
                        self.events.push(Ev::Arc { a: from, b: e.pos });
                        self.hurt_enemy(i, d, src, V2::ZERO);
                        from = e.pos;
                        look = (e.pos, 78.0 * sp.area);
                        d *= match sp.words[Word::Skewer as usize] {
                            0 => 0.85,
                            k => 1.0 + 0.12 * k as f32,
                        };
                    }
                }
            }
            Skill::Mine => {
                for k in 0..=sp.fork {
                    let off = if k == 0 { V2::ZERO } else { V2::from_angle(self.rng.span(0.0, TAU)) * self.rng.span(16.0, 30.0) };
                    let mut pos = c.origin + off;
                    if self.blocked(pos, 3.0) {
                        pos = c.origin;
                    }
                    if self.mines.len() >= MAX_MINES {
                        // Full: the oldest goes off to make room next cast.
                        self.mines[0].life = 0.0;
                        continue;
                    }
                    let arm = if c.depth == 0 { 0.45 } else { 0.2 };
                    self.mines.push(Mine { pos, arm, life: 25.0, dmg, src });
                }
            }
            Skill::Nova => {
                for k in 0..=sp.fork {
                    let r = 46.0 * sp.area * (1.0 + 0.3 * k as f32);
                    self.add_blast(c.origin, r, dmg, 0.16 * k as f32, Some(Skill::Nova), src, 0);
                }
            }
            Skill::Orbit => {
                let n = 3 + 2 * sp.fork;
                let a0 = self.rng.span(0.0, TAU);
                for k in 0..n {
                    if self.orbs.len() >= MAX_ORBS {
                        self.orbs.swap_remove(0);
                    }
                    self.orbs.push(Orb {
                        pos: c.origin,
                        angle: a0 + TAU * k as f32 / n as f32,
                        radius: 30.0 * sp.area,
                        life: if c.depth == 0 && !c.echo { 4.0 } else { 2.2 },
                        dmg,
                        src,
                        anchor: if c.depth == 0 { None } else { Some(c.origin) },
                        rest: 0.0,
                    });
                }
            }
            Skill::Meteor => {
                for k in 0..=sp.fork {
                    let off = if k == 0 { V2::ZERO } else { V2::from_angle(self.rng.span(0.0, TAU)) * self.rng.span(22.0, 46.0) };
                    let split = if sp.split > 0 { 4 + 2 * sp.split } else { 0 };
                    self.add_blast(c.target + off, 38.0 * sp.area, dmg, 0.7 + 0.12 * k as f32, Some(Skill::Meteor), src, split);
                }
            }
            Skill::Rush => {
                if c.depth == 0 && !c.echo {
                    self.rush_serial += 1;
                    let dir = if self.player.moving { self.player.face } else { aim };
                    self.player.rush = Some(RushState { dir, t: 0.16, dmg, src, mark: self.rush_serial, trail: 0.0 });
                    self.player.dodge_t = 0.0;
                } else {
                    self.add_blast(c.origin, 28.0 * sp.area, dmg, 0.0, Some(Skill::Rush), src, 0);
                }
            }
            Skill::Glaive => {
                let n = 1 + 2 * sp.fork;
                let gap = (0.5f32).min(TAU / n as f32);
                for k in 0..n {
                    if self.glaives.len() >= MAX_GLAIVES {
                        break;
                    }
                    let dir = aim.rot((k as f32 - (n - 1) as f32 / 2.0) * gap);
                    self.glaives.push(Glaive {
                        pos: c.origin + dir * 6.0,
                        vel: dir * 260.0,
                        r: 6.0 * sp.area,
                        dmg,
                        out: 0.42,
                        life: 3.0,
                        src,
                        hit: [0; 12],
                        hits: 0,
                    });
                }
            }
            Skill::Totem => {
                let mut pos = c.origin + aim * 18.0;
                if self.blocked(pos, 4.0) {
                    pos = c.origin;
                }
                if self.totems.len() >= MAX_TOTEMS {
                    self.totems.remove(0);
                }
                let life = if c.depth == 0 && !c.echo { 6.0 } else { 3.0 };
                self.totems.push(Totem { pos, life, dmg, src, fire: 0.25 });
            }
            Skill::Vortex => {
                let at = if c.depth == 0 { c.target } else { c.origin };
                for k in 0..=sp.fork {
                    let off = if k == 0 { V2::ZERO } else { V2::from_angle(self.rng.span(0.0, TAU)) * self.rng.span(30.0, 54.0) };
                    if self.pools.len() >= MAX_POOLS {
                        self.pools.remove(0);
                    }
                    let life = if c.echo { 1.5 } else { 3.0 };
                    self.pools.push(Pool { pos: at + off, r: 40.0 * sp.area, life, dmg, src, tick: 0.1 });
                }
            }
            Skill::Scatter => {
                let n = 5 + 3 * sp.fork;
                let cone = (0.7 + 0.15 * sp.fork as f32).min(1.5);
                for k in 0..n {
                    let a = (k as f32 / (n - 1) as f32 - 0.5) * cone + self.rng.span(-0.04, 0.04);
                    let v = aim.rot(a) * self.rng.span(270.0, 330.0);
                    self.add_shot(c.origin + aim * 5.0, v, 2.0 * sp.area, dmg, 0.3, src, &sp, false);
                }
            }
            Skill::Spire => {
                let n = 1 + 2 * sp.fork;
                let gap = (0.42f32).min(TAU / n as f32);
                for k in 0..n {
                    let dir = aim.rot((k as f32 - (n - 1) as f32 / 2.0) * gap);
                    let far = self.ray(c.origin, dir, 150.0);
                    let spikes = ((far - 14.0) / 22.0).max(0.0) as i32 + 1;
                    for j in 0..spikes {
                        let split = if sp.split > 0 && j == spikes - 1 { 4 + 2 * sp.split } else { 0 };
                        let at = c.origin + dir * (18.0 + 22.0 * j as f32).min(far.max(8.0));
                        self.add_blast(at, 13.0 * sp.area, dmg, 0.05 + 0.045 * j as f32, Some(Skill::Spire), src, split);
                    }
                }
            }
            Skill::Hound => {
                for k in 0..=sp.fork {
                    if self.hounds.len() >= MAX_HOUNDS {
                        self.hounds.remove(0);
                    }
                    let vel = aim.rot(k as f32 * 2.4) * 120.0;
                    let life = if c.depth == 0 && !c.echo { 7.0 } else { 3.0 };
                    self.hounds.push(Hound { pos: c.origin, vel, face: vel.norm(), r: 4.0 * sp.area, life, dmg, src, bite: 0.1 });
                }
            }
        }
    }

    fn update_glaives(&mut self) {
        let pp = self.player.pos;
        let mut i = 0;
        while i < self.glaives.len() {
            let mut g = self.glaives[i];
            g.life -= DT;
            let mut done = g.life <= 0.0;
            if g.out > 0.0 {
                g.out -= DT;
                let np = g.pos + g.vel * DT;
                if self.solid(np.x, np.y) {
                    g.out = 0.0;
                } else {
                    g.pos = np;
                }
                if g.out <= 0.0 {
                    // The way back hits everything again.
                    g.hits = 0;
                }
            } else {
                // Home, through anything.
                g.vel = (pp - g.pos).norm() * 320.0;
                g.pos += g.vel * DT;
                done |= g.pos.dist(pp) < 9.0;
            }
            for j in 0..self.enemies.len() {
                let e = &self.enemies[j];
                let seen = &g.hit[..g.hits as usize];
                if e.up() && g.hits < 12 && e.pos.dist(g.pos) < e.r + g.r && !seen.contains(&e.id) {
                    g.hit[g.hits as usize] = e.id;
                    g.hits += 1;
                    self.hurt_enemy(j, g.dmg, g.src, g.vel.norm() * 20.0);
                }
            }
            if done {
                self.glaives.swap_remove(i);
            } else {
                self.glaives[i] = g;
                i += 1;
            }
        }
    }

    fn update_totems(&mut self) {
        let mut i = 0;
        while i < self.totems.len() {
            let mut t = self.totems[i];
            t.life -= DT;
            t.fire -= DT;
            if t.fire <= 0.0 {
                t.fire = 0.5;
                let mut best: (f32, Option<V2>) = (150.0, None);
                for e in &self.enemies {
                    let d = e.pos.dist(t.pos);
                    if e.up() && d < best.0 && self.sees(t.pos, e.pos) {
                        best = (d, Some(e.pos));
                    }
                }
                if let (Some(at), Some(&sp)) = (best.1, self.specs.get(t.src.slot as usize)) {
                    let dir = (at - t.pos).norm();
                    let n = 1 + 2 * sp.fork;
                    let gap = (0.22f32).min(2.6 / n as f32);
                    for k in 0..n {
                        let v = dir.rot((k as f32 - (n - 1) as f32 / 2.0) * gap) * 260.0;
                        self.add_shot(t.pos + dir * 5.0, v, 2.5 * sp.area, t.dmg, 0.6, t.src, &sp, false);
                    }
                    self.events.push(Ev::TotemShot(t.pos));
                }
            }
            if t.life <= 0.0 {
                self.totems.remove(i);
            } else {
                self.totems[i] = t;
                i += 1;
            }
        }
    }

    fn update_pools(&mut self) {
        let mut i = 0;
        while i < self.pools.len() {
            let mut p = self.pools[i];
            p.life -= DT;
            p.tick -= DT;
            let bite = p.tick <= 0.0;
            if bite {
                p.tick = 0.25;
            }
            for j in 0..self.enemies.len() {
                let e = &mut self.enemies[j];
                if !e.up() {
                    continue;
                }
                let d = p.pos - e.pos;
                let l = d.len();
                if l < p.r * 1.25 + e.r && !matches!(e.kind, Kind::Boss | Kind::Hive) && !(e.kind == Kind::Hopper && e.state == 2) {
                    let pull = if e.elite || e.kind == Kind::Brute { 2.5 } else { 6.0 };
                    e.vel += d.norm() * (pull * (l / 12.0).min(1.0));
                }
                if bite && l < p.r + e.r {
                    self.hurt_enemy(j, p.dmg, p.src, V2::ZERO);
                }
            }
            if p.life <= 0.0 {
                self.pools.remove(i);
            } else {
                self.pools[i] = p;
                i += 1;
            }
        }
    }

    /// Damage enemy `i` from a skill, with crits, the slot's status runes,
    /// links, and everything a kill sets off.
    fn hurt_enemy(&mut self, i: usize, dmg: f32, src: Src, knock: V2) {
        if !self.enemies[i].up() {
            return;
        }
        self.lull = 0.0;
        let sp = self.specs.get(src.slot as usize).copied();
        let word = |w: Word| sp.map_or(0, |s| s.words[w as usize] as u32);
        // Where the blow came from, by which way it knocks; one that comes
        // from nowhere in particular gets past any guard.
        let guarded = knock.len() > 0.5 && self.enemies[i].guards(knock * -1.0);
        let mut crit_p = 0.05 + 0.08 * self.boons[Boon::Keen as usize] as f32;
        let mut bonus = 1.0;
        let shocked;
        {
            let e = &self.enemies[i];
            if let Some(sp) = sp {
                crit_p += 0.12 * sp.sharp as f32;
                if sp.reap > 0 && e.hp < e.max_hp * 0.35 {
                    bonus *= 1.0 + 0.6 * sp.reap as f32;
                }
            }
            if e.chill_t > 0.0 && self.has_relic(Relic::Shatter) {
                crit_p += 0.3;
            }
            if self.player.moving && self.has_relic(Relic::Momentum) {
                bonus *= 1.25;
            }
            if self.player.hp < self.player.max_hp * 0.4 && self.has_relic(Relic::LastStand) {
                bonus *= 1.6;
            }
            shocked = e.shock > 0.0 && src.depth < 8 && self.has_relic(Relic::Conduit);
        }
        if word(Word::Miser) > 0 {
            bonus *= 1.0 + (self.coins as f32 / 300.0).min(0.2 + 0.2 * word(Word::Miser) as f32);
        }
        bonus *= 1.0 + 0.02 * self.honed as f32;
        if guarded {
            bonus *= GUARD;
        }
        let crit_x = 2.0 + 0.4 * self.boons[Boon::Savage as usize] as f32;
        let crit = self.rng.chance(crit_p);
        if self.enemies[i].shell > 0.0 {
            let e = &self.enemies[i];
            let took = dmg * bonus * (1.0 + e.shock) * if crit { crit_x } else { 1.0 };
            self.hit_shell(i, took);
            return;
        }
        if guarded {
            self.events.push(Ev::Guard(self.enemies[i].pos));
        }
        let e = &mut self.enemies[i];
        let mut dmg = dmg * bonus * (1.0 + e.shock);
        if crit {
            dmg *= crit_x;
        }
        // Fire on frost: both go out at once.
        let steam = word(Word::Steam) > 0 && src.depth < 9 && e.burn_t > 0.0 && e.chill_t > 0.0;
        let brittle = crit && word(Word::Brittle) > 0 && e.chill_t > 0.0;
        if sp.is_some() {
            e.last_slot = src.slot;
        }
        if steam {
            (e.burn_t, e.chill_t) = (0.0, 0.0);
        } else if let Some(sp) = sp.filter(|_| src.depth < STEAM_DEPTH) {
            if sp.burn > 0 {
                // Half the hit again over two seconds, per rune.
                e.burn = e.burn.max(dmg * 0.25 * sp.burn as f32);
                e.burn_t = 2.0;
            }
            if sp.chill > 0 {
                e.chill_t = e.chill_t.max(1.2 + 0.6 * sp.chill as f32);
            }
            if sp.shock > 0 {
                e.shock = e.shock.max(0.2 * sp.shock as f32);
                e.shock_t = 3.0;
            }
        }
        e.hp -= dmg;
        e.flash = 0.12;
        e.vel += knock * heft(e);
        let (pos, id) = (e.pos, e.id);
        let dead = !self.turn(i) && self.enemies[i].hp <= 0.0;
        self.stats.damage += dmg;
        self.events.push(Ev::Hit { pos, dmg, crit });
        if let Some(sp) = sp {
            if steam {
                let hot = dmg * 0.7 * word(Word::Steam) as f32;
                self.add_blast(pos, 27.0 * sp.area, hot, 0.0, None, Src { slot: src.slot, depth: STEAM_DEPTH }, 0);
            }
            if brittle {
                self.freeze(i, 0.6 + 0.2 * word(Word::Brittle) as f32);
            }
            if word(Word::Quake) > 0 && src.depth < 8 {
                self.quake(pos, id, dmg * 0.3 * word(Word::Quake) as f32, src, sp.area);
            }
        }
        if !dead {
            self.spines(i);
        }
        if shocked {
            if let Some(j) = self.nearest_enemy(pos, 80.0, &[id]) {
                self.events.push(Ev::Arc { a: pos, b: self.enemies[j].pos });
                self.hurt_enemy(j, dmg * 0.5, Src { slot: src.slot, depth: 8 }, V2::ZERO);
            }
        }
        if let Some(sp) = sp {
            let n = self.slots.len();
            if sp.link > 0 && n > 1 && src.depth < 2 && self.slots[src.slot as usize].link_icd <= 0.0 {
                self.slots[src.slot as usize].link_icd = 0.6 / sp.link as f32;
                if self.pending.len() < MAX_PENDING {
                    let aim = (pos - self.player.pos).norm();
                    self.pending.push(Cast {
                        slot: ((src.slot as usize + 1) % n) as u8,
                        origin: pos,
                        aim,
                        target: pos,
                        mult: (0.5 + 0.25 * word(Word::Accord) as f32).min(1.0),
                        depth: src.depth + 1,
                        delay: 0.06,
                        echo: false,
                        follow: false,
                    });
                }
            }
        }
        if dead && !self.rises(i) {
            self.on_kill(i);
        }
    }

    fn on_kill(&mut self, i: usize) {
        let e = self.enemies[i];
        self.stats.kills += 1;
        self.events.push(Ev::Kill { pos: e.pos, kind: e.kind, elite: e.elite });
        let xp = if e.mini() { 12.0 } else { e.kind.def().xp * if e.elite { 4.0 } else { 1.0 } };
        let n = if e.kind == Kind::Boss { 12 } else if e.elite { 3 } else { 1 };
        let coins = match e.kind {
            Kind::Boss if e.mini() => 20,
            Kind::Boss if matches!(e.variant, 5 | 6) => 15,
            Kind::Boss => 30,
            _ if e.elite => 3,
            _ => self.rng.chance(0.06) as u32,
        };
        self.pay(e.pos, coins);
        if e.kind == Kind::Cinder {
            let dmg = 9.0 * self.dmg_mult();
            self.add_threat(e.pos, 17.0, dmg, 0.6, 0);
        }
        if e.mark == Some(Mark::Volatile) {
            self.add_threat(e.pos, 38.0, 15.0 * self.dmg_mult(), 0.8, 0);
        }
        for _ in 0..n {
            self.drop_mote(e.pos, MoteKind::Xp(xp / n as f32));
        }
        let heal_p = if e.kind == Kind::Boss { 1.0 } else if e.elite { 0.3 } else { 0.035 };
        if self.rng.chance(heal_p) && !self.sworn(Oath::Hunger) {
            self.drop_mote(e.pos, MoteKind::Heal);
        }
        let shard_p = 0.12 + if self.has_relic(Relic::Magpie) { 0.18 } else { 0.0 } + if self.sworn(Oath::Quarry) { 0.25 } else { 0.0 };
        if e.elite && self.rng.chance(shard_p) {
            self.drop_mote(e.pos, MoteKind::Rune);
        }
        if e.burn_t > 0.0 && self.has_relic(Relic::Kindling) {
            for o in self.enemies.iter_mut() {
                if o.hp > 0.0 && o.id != e.id && o.pos.dist(e.pos) < 55.0 {
                    o.burn = o.burn.max(e.burn);
                    o.burn_t = 2.0;
                }
            }
        }
        if e.kind == Kind::Splitter {
            for k in 0..2 {
                if self.enemies.len() < MAX_ENEMIES {
                    let off = v2(if k == 0 { -5.0 } else { 5.0 }, 0.0);
                    let mut m = self.make_enemy(Kind::Mite, e.pos + off, false);
                    m.spawn = 0.25;
                    self.enemies.push(m);
                }
            }
        }
        let last = !self.enemies.iter().any(|o| o.kind == Kind::Boss && o.id != e.id && o.hp > 0.0);
        if e.kind == Kind::Boss && last {
            // Its brood dies with it.
            for o in self.enemies.iter_mut() {
                if o.hp > 0.0 {
                    o.hp = 0.0;
                    self.events.push(Ev::Kill { pos: o.pos, kind: o.kind, elite: o.elite });
                }
            }
            self.eshots.clear();
            self.blasts.retain(|b| !b.hostile);
        }
        if let Some(&sp) = self.specs.get(e.last_slot as usize) {
            if sp.leech > 0 {
                self.player.hp = (self.player.hp + sp.leech as f32).min(self.player.max_hp);
            }
            if sp.burst > 0 {
                let src = Src { slot: e.last_slot, depth: 9 };
                self.add_blast(e.pos, 26.0 * sp.area, sp.dmg * 0.5 * sp.burst as f32, 0.1, None, src, 0);
            }
            let pyre = sp.words[Word::Pyre as usize] as f32;
            if pyre > 0.0 && self.fires.len() < MAX_FIRES {
                let src = Src { slot: e.last_slot, depth: 9 };
                self.fires.push(Fire { pos: e.pos, r: 20.0 * sp.area, life: 2.6, dmg: sp.dmg * 0.25 * pyre, src, tick: 0.2 });
            }
            let harvest = sp.words[Word::Harvest as usize] as f32;
            let more = (0.2 * harvest).min(HARVEST_MAX - self.harvested);
            if more > 0.0 {
                self.harvested += more;
                self.player.max_hp += more;
                self.player.hp += more;
            }
        }
    }

    fn drop_mote(&mut self, pos: V2, kind: MoteKind) {
        if self.motes.len() < MAX_MOTES {
            let vel = V2::from_angle(self.rng.span(0.0, TAU)) * self.rng.span(20.0, 70.0);
            self.motes.push(Mote { pos, vel, kind, age: 0.0 });
        } else {
            self.take_mote(kind);
        }
    }

    fn take_mote(&mut self, kind: MoteKind) {
        match kind {
            MoteKind::Xp(v) => {
                self.gain_xp(v);
                self.events.push(Ev::Xp);
            }
            MoteKind::Heal => {
                self.player.hp = (self.player.hp + 12.0).min(self.player.max_hp);
                self.events.push(Ev::Heal);
            }
            MoteKind::Coin(v) => {
                self.coins += v * if self.sworn(Oath::Avarice) { 2 } else { 1 };
                self.events.push(Ev::Coin);
            }
            MoteKind::Rune => {
                if self.slots.is_empty() {
                    return;
                }
                for _ in 0..if self.has_relic(Relic::Magpie) { 2 } else { 1 } {
                    let slot = self.rng.range(0, self.slots.len() as i32) as usize;
                    let skill = self.slots[slot].skill;
                    let fits: Vec<Rune> =
                        RUNES.iter().copied().filter(|r| r.fits(skill) && (*r != Rune::Link || self.slots.len() > 1)).collect();
                    let r = fits[self.rng.range(0, fits.len() as i32) as usize];
                    self.set_rune(slot, r, 1);
                    self.events.push(Ev::Rune(slot, r));
                }
                self.respec();
            }
        }
    }

    fn gain_xp(&mut self, v: f32) {
        let drove = if self.sworn(Oath::Drove) { 1.5 } else { 1.0 };
        let slow = if self.class == Class::Scribe { 0.8 } else { 1.0 };
        let p = &mut self.player;
        p.xp += v * (1.0 + 0.15 * self.boons[Boon::Scholar as usize] as f32) * drove * slow;
        while p.xp >= p.xp_need {
            p.xp -= p.xp_need;
            p.level += 1;
            p.xp_need = 8.0 + 9.0 * p.level as f32 + 0.6 * (p.level * p.level) as f32;
            self.levels_owed += 1;
            self.events.push(Ev::LevelUp);
        }
    }

    fn update_shots(&mut self) {
        let mut i = 0;
        while i < self.shots.len() {
            let mut s = self.shots[i];
            s.life -= DT;
            if s.seek > 0 {
                if let Some(j) = self.nearest_enemy(s.pos, 130.0, &s.hit[..s.hits.min(6) as usize]) {
                    let want = (self.enemies[j].pos - s.pos).angle();
                    let have = s.vel.angle();
                    let mut d = want - have;
                    while d > PI {
                        d -= TAU;
                    }
                    while d < -PI {
                        d += TAU;
                    }
                    let turn = 5.0 * s.seek as f32 * DT;
                    s.vel = s.vel.rot(d.clamp(-turn, turn));
                }
            }
            let prev = s.pos;
            s.pos += s.vel * DT;
            let mut done = s.life <= 0.0;
            if self.solid(s.pos.x, s.pos.y) {
                s.pos = prev;
                done = true;
            }
            if !done {
                for j in 0..self.enemies.len() {
                    let e = &self.enemies[j];
                    if e.up() && e.pos.dist(s.pos) < e.r + s.r && !s.hit[..s.hits.min(6) as usize].contains(&e.id)
                    {
                        s.hit[s.hits as usize % 6] = e.id;
                        s.hits = (s.hits + 1).min(6);
                        self.hurt_enemy(j, s.dmg, s.src, s.vel.norm() * 30.0);
                        s.dmg *= 1.0 + 0.3 * self.word(s.src.slot, Word::Skewer) as f32;
                        s.pierce -= 1;
                        if s.pierce < 0 {
                            done = true;
                            break;
                        }
                    }
                }
            }
            if done {
                if s.split > 0 {
                    let last = if s.hits > 0 { s.hit[(s.hits as usize - 1) % 6] } else { 0 };
                    self.shards(s.pos, 3 * s.split, s.dmg * 0.4, s.src, last);
                }
                self.shots.swap_remove(i);
            } else {
                self.shots[i] = s;
                i += 1;
            }
        }
    }

    fn update_orbs(&mut self) {
        let mut i = 0;
        while i < self.orbs.len() {
            let mut o = self.orbs[i];
            o.life -= DT;
            o.rest -= DT;
            o.angle += 4.2 * DT;
            let c = o.anchor.unwrap_or(self.player.pos);
            // Blades swing out as they appear and fold in as they fade.
            let grow = (o.life.min(0.3) / 0.3).min(1.0);
            o.pos = c + V2::from_angle(o.angle) * (o.radius * grow);
            if o.rest <= 0.0 {
                for j in 0..self.enemies.len() {
                    let e = &self.enemies[j];
                    if e.up() && e.pos.dist(o.pos) < e.r + 5.0 {
                        o.rest = 0.25;
                        self.hurt_enemy(j, o.dmg, o.src, (e.pos - c).norm() * 25.0);
                        break;
                    }
                }
            }
            if o.life <= 0.0 {
                self.orbs.swap_remove(i);
            } else {
                self.orbs[i] = o;
                i += 1;
            }
        }
    }

    fn update_mines(&mut self) {
        let mut i = 0;
        while i < self.mines.len() {
            let mut m = self.mines[i];
            m.arm -= DT;
            m.life -= DT;
            let sp = self.specs.get(m.src.slot as usize).copied();
            let (area, seek, split) = sp.map_or((1.0, 0, 0), |s| (s.area, s.seek, s.split));
            let near = self.nearest_enemy(m.pos, 90.0, &[]);
            let mut boom = m.life <= 0.0;
            if let (Some(j), true) = (near, m.arm <= 0.0) {
                let e = &self.enemies[j];
                if e.pos.dist(m.pos) < e.r + 13.0 {
                    boom = true;
                } else if seek > 0 {
                    let step = (e.pos - m.pos).norm() * (34.0 * seek as f32 * DT);
                    m.pos = self.slide(m.pos, step, 3.0);
                }
            }
            if boom {
                let shards = if split > 0 { 4 + 2 * split } else { 0 };
                self.add_blast(m.pos, 34.0 * area, m.dmg, 0.0, Some(Skill::Mine), m.src, shards);
                self.mines.remove(i);
            } else {
                self.mines[i] = m;
                i += 1;
            }
        }
    }

    /// Blasts count down and go off; the foes' wait while the room is `still`.
    fn update_blasts(&mut self, still: bool) {
        let mut i = 0;
        while i < self.blasts.len() {
            if still && self.blasts[i].hostile {
                i += 1;
                continue;
            }
            self.blasts[i].delay -= DT;
            let b = self.blasts[i];
            if b.delay > 0.0 {
                // A wind-up dies with whoever was winding it.
                if b.owner != 0 && !self.enemies.iter().any(|e| e.id == b.owner && e.hp > 0.0) {
                    self.blasts.swap_remove(i);
                } else {
                    i += 1;
                }
                continue;
            }
            self.blasts.swap_remove(i);
            self.events.push(Ev::Blast { pos: b.pos, r: b.r, hostile: b.hostile, skill: b.skill });
            if b.hostile {
                if self.player.pos.dist(b.pos) < b.r + PLAYER_R - 2.0 {
                    self.hurt_player(b.dmg);
                }
                if b.scald {
                    let dmg = 14.0 * self.hp_mult();
                    for j in 0..self.enemies.len() {
                        if self.enemies[j].pos.dist(b.pos) < self.enemies[j].r + b.r {
                            self.hurt_enemy(j, dmg, b.src, V2::ZERO);
                        }
                    }
                }
            } else {
                for j in 0..self.enemies.len() {
                    let e = &self.enemies[j];
                    if e.pos.dist(b.pos) < e.r + b.r {
                        let knock = (e.pos - b.pos).norm() * 70.0;
                        self.hurt_enemy(j, b.dmg, b.src, knock);
                    }
                }
                if b.split > 0 {
                    self.shards(b.pos, b.split, b.dmg * 0.4, b.src, 0);
                }
            }
        }
    }

    fn hurt_player(&mut self, dmg: f32) {
        if self.player.inv > 0.0 || matches!(self.phase, Phase::Dead | Phase::Won) {
            return;
        }
        if self.has_relic(Relic::Aegis) && self.player.aegis_cd <= 0.0 {
            self.player.aegis_cd = 8.0;
            self.player.inv = 0.6;
            self.events.push(Ev::Block);
            return;
        }
        let fever = if self.sworn(Oath::Fever) { 1.25 } else { 1.0 };
        let dmg = dmg * fever * 0.9f32.powi(self.boons[Boon::Plate as usize] as i32) * self.tune.get(Knob::FoeDamage);
        self.player.hp -= dmg;
        self.player.inv = 0.6;
        self.stats.hurt += dmg;
        self.events.push(Ev::Hurt(dmg));
        self.break_vow(Vow::Untouched);
        self.spill();
        if self.has_relic(Relic::Hourglass) && self.glass_cd <= 0.0 {
            self.still_t = self.still_t.max(1.0);
            self.glass_cd = 5.0;
        }
        let thorns = self.boons[Boon::Thorns as usize];
        let src = Src { slot: NO_SLOT, depth: 9 };
        if thorns > 0 {
            self.add_blast(self.player.pos, 42.0, 22.0 * thorns as f32, 0.0, None, src, 0);
        }
        if self.player.hp <= 0.0 {
            if self.boon(Boon::Phoenix) > self.phoenix_used {
                self.phoenix_used += 1;
                self.player.hp = self.player.max_hp * 0.5;
                self.player.inv = 2.0;
                self.add_blast(self.player.pos, 90.0, 80.0, 0.0, None, src, 0);
                self.events.push(Ev::Revive);
            } else {
                self.player.hp = 0.0;
                self.phase = Phase::Dead;
                self.events.push(Ev::Dead);
            }
        }
    }

    fn fire(&mut self, pos: V2, vel: V2, dmg: f32) {
        if self.eshots.len() < MAX_ESHOTS {
            let vel = vel * self.tune.get(Knob::ShotSpeed);
            self.eshots.push(EShot { pos, vel, r: 3.0, dmg: dmg * self.dmg_mult(), life: 6.0 });
        }
    }

    fn update_enemies(&mut self) {
        let pp = self.player.pos;
        let scale = self.dmg_mult();
        for i in 0..self.enemies.len() {
            let mut e = self.enemies[i];
            if e.hp <= 0.0 {
                continue;
            }
            e.flash = (e.flash - DT).max(0.0);
            if e.spawn > 0.0 {
                e.spawn -= DT;
                self.enemies[i] = e;
                continue;
            }
            // Statuses.
            e.chill_t = (e.chill_t - DT).max(0.0);
            e.shock_t -= DT;
            if e.shock_t <= 0.0 {
                e.shock = 0.0;
            }
            if e.burn_t > 0.0 {
                e.burn_t -= DT;
                e.burn_tick += DT;
                if e.burn_tick >= 0.25 {
                    e.burn_tick = 0.0;
                    let d = e.burn * 0.25;
                    e.hp -= d;
                    self.enemies[i] = e;
                    if self.turn(i) {
                        continue;
                    }
                    self.stats.damage += d;
                    self.events.push(Ev::Hit { pos: e.pos, dmg: d, crit: false });
                    if e.hp <= 0.0 {
                        self.enemies[i] = e;
                        if !self.rises(i) {
                            self.on_kill(i);
                        }
                        continue;
                    }
                }
            }
            e.thaw = (e.thaw - DT).max(0.0);
            if e.frozen > 0.0 {
                // Solid: it does nothing, and touching it does nothing.
                e.frozen -= DT;
                e.vel = e.vel * 0.86;
                e.tell = 0.0;
                self.enemies[i] = e;
                continue;
            }
            self.update_mark(&mut e);
            let slow = chill(&e);
            let def = e.kind.def();
            let speed = self.foe_speed(&e);
            let to = pp - e.pos;
            let dist = to.len();
            let dir = to.norm();
            let sees = dist < 260.0 && self.sees(e.pos, pp);
            let direct = sees && self.clear_path(e.pos, pp, e.r.min(7.5));
            let hunt = if direct { dir } else { self.flow_dir(e.pos) };
            e.t -= DT * slow * if e.mark == Some(Mark::Swift) { 1.33 } else { 1.0 };
            e.tell = 0.0;
            e.rays = 0;
            let mut mv = V2::ZERO;
            match e.kind {
                Kind::Grub | Kind::Mite | Kind::Splitter | Kind::Cinder => mv = hunt * speed,
                Kind::Wisp => {
                    let weave = (self.stats.time * 7.0 + e.id as f32).sin() * 0.9;
                    mv = (hunt + hunt.perp() * weave).norm() * speed;
                }
                Kind::Mortar => {
                    mv = if !sees || dist > 150.0 {
                        hunt * speed
                    } else if dist < 90.0 {
                        dir * -speed
                    } else {
                        V2::ZERO
                    };
                    // It lobs over the pillars, so it needn't see you.
                    if e.t <= 0.0 && dist < 240.0 {
                        e.t = 2.8;
                        self.add_threat(pp, 24.0, 12.0 * scale, 1.0, e.id);
                        self.events.push(Ev::EnemyShot(e.pos));
                    }
                }
                Kind::Husk => {
                    mv = hunt * speed;
                    if e.t <= 0.0 && dist < 200.0 {
                        e.t = 3.2;
                        for k in 0..8 {
                            self.fire(e.pos, V2::from_angle(e.id as f32 + TAU * k as f32 / 8.0) * 62.0, 8.0);
                        }
                        self.events.push(Ev::EnemyShot(e.pos));
                    }
                }
                Kind::Blinker => match e.state {
                    0 => {
                        mv = hunt * speed;
                        if e.t <= 0.0 && dist < 210.0 {
                            e.state = 1;
                            e.t = 0.7;
                            e.aim = dir;
                            // Beside you or behind, never where you are looking.
                            let side = if e.id.is_multiple_of(2) { 2.3 } else { -2.3 };
                            let g = pp + dir.rot(side) * -26.0;
                            e.goal = if self.blocked(g, e.r) { pp } else { g };
                            self.add_threat(e.goal, 20.0, 12.0 * scale, 0.7 / slow, e.id);
                            self.events.push(Ev::WindUp(e.pos));
                        }
                    }
                    _ => {
                        if e.t <= 0.0 {
                            e.pos = e.goal;
                            e.vel = V2::ZERO;
                            e.state = 0;
                            e.t = 2.6;
                        }
                    }
                },
                Kind::Dart => match e.state {
                    0 => {
                        mv = hunt * speed;
                        if sees && dist < 100.0 && e.t <= 0.0 {
                            e.state = 1;
                            e.t = 0.45;
                            e.aim = dir;
                            self.events.push(Ev::WindUp(e.pos));
                        }
                    }
                    1 => {
                        e.tell = e.t.max(0.01);
                        e.reach = 95.0;
                        if e.t <= 0.0 {
                            e.state = 2;
                            e.t = 0.3;
                        }
                    }
                    2 => {
                        mv = e.aim * (300.0 * slow * self.pace());
                        if e.t <= 0.0 {
                            e.state = 0;
                            e.t = 0.9;
                        }
                    }
                    _ => e.state = 0,
                },
                Kind::Spitter | Kind::Weaver => {
                    let side = if e.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    mv = if !sees || dist > 130.0 {
                        hunt * speed
                    } else if dist < 70.0 {
                        dir * -speed
                    } else {
                        dir.perp() * (side * speed * 0.7)
                    };
                    if sees && e.t <= 0.0 && dist < 220.0 {
                        if e.kind == Kind::Spitter {
                            e.t = 1.9;
                            self.fire(e.pos + dir * e.r, dir * 92.0, 8.0);
                        } else {
                            e.t = 2.6;
                            for k in -2..=2 {
                                self.fire(e.pos + dir * e.r, dir.rot(k as f32 * 0.22) * 74.0, 7.0);
                            }
                        }
                        self.events.push(Ev::EnemyShot(e.pos));
                    }
                }
                Kind::Brute => match e.state {
                    0 => {
                        mv = hunt * speed;
                        if dist < 34.0 && e.t <= 0.0 {
                            e.state = 1;
                            e.t = 0.75;
                            self.add_threat(e.pos, 42.0, 18.0 * scale, 0.75, e.id);
                            self.events.push(Ev::WindUp(e.pos));
                        }
                    }
                    _ => {
                        if e.t <= -0.4 {
                            e.state = 0;
                            e.t = 0.8;
                        }
                    }
                },
                Kind::Bomber => match e.state {
                    0 => {
                        mv = hunt * speed;
                        if dist < 26.0 {
                            e.state = 1;
                            e.t = 0.5;
                            self.add_threat(e.pos, 36.0, 20.0 * scale, 0.5, e.id);
                            self.events.push(Ev::WindUp(e.pos));
                        }
                    }
                    _ => {
                        if e.t <= -0.02 {
                            // Went off: gone, with nothing to glean from it.
                            e.hp = 0.0;
                            self.events.push(Ev::Kill { pos: e.pos, kind: e.kind, elite: e.elite });
                        }
                    }
                },
                Kind::Boss => mv = self.boss_ai(&mut e, dir, hunt * speed, dist, slow),
                Kind::Polyp | Kind::Crab | Kind::Angler | Kind::Urchin | Kind::Siren => {
                    mv = self.silt_ai(&mut e, &Sense { dir, hunt, dist, sees, speed, slow, scale });
                }
                Kind::Hopper => match e.state {
                    0 => {
                        mv = hunt * speed;
                        if sees && dist < 150.0 && e.t <= 0.0 {
                            e.state = 1;
                            e.t = 0.35;
                            e.aim = dir;
                            self.events.push(Ev::WindUp(e.pos));
                        }
                    }
                    1 => {
                        if e.t <= 0.0 {
                            e.state = 2;
                            e.t = 0.6;
                            e.from = e.pos;
                            e.goal = if self.blocked(pp, e.r) { e.pos } else { pp };
                            self.add_threat(e.goal, 24.0, 13.0 * scale, 0.6 / slow, e.id);
                        }
                    }
                    _ => {
                        // In the air: over everything, touching nothing.
                        let f = (1.0 - e.t / 0.6).clamp(0.0, 1.0);
                        e.pos = e.from + (e.goal - e.from) * f;
                        e.facing = (e.goal - e.from).norm();
                        if e.t <= 0.0 {
                            e.pos = e.goal;
                            e.state = 0;
                            e.t = 1.5;
                        }
                        e.vel = V2::ZERO;
                        self.enemies[i] = e;
                        continue;
                    }
                },
                Kind::Hive => {
                    if e.t <= 0.0 && e.step < 5 {
                        e.t = 3.5;
                        e.step += 1;
                        for k in 0..2 {
                            if self.enemies.len() < MAX_ENEMIES {
                                let off = V2::from_angle(self.rng.span(0.0, TAU)) * 12.0;
                                let at = if self.blocked(e.pos + off, 4.0) { e.pos } else { e.pos + off };
                                let mut m = self.make_enemy(Kind::Mite, at, false);
                                m.spawn = 0.3 + 0.1 * k as f32;
                                self.enemies.push(m);
                            }
                        }
                        self.events.push(Ev::WindUp(e.pos));
                    }
                }
                Kind::Lancer => match e.state {
                    0 => {
                        let side = if e.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                        mv = if !sees || dist > 160.0 {
                            hunt * speed
                        } else if dist < 90.0 {
                            dir * -speed
                        } else {
                            dir.perp() * (side * speed * 0.6)
                        };
                        if sees && e.t <= 0.0 && dist < 230.0 {
                            e.state = 1;
                            e.t = 1.0;
                            e.aim = dir;
                            self.events.push(Ev::WindUp(e.pos));
                        }
                    }
                    _ => {
                        // Follows you, then holds still for the last moment.
                        if e.t > 0.35 {
                            e.aim = dir;
                        }
                        e.tell = e.t.max(0.01);
                        e.reach = self.ray(e.pos, e.aim, 320.0);
                        if e.t <= 0.0 {
                            let end = e.pos + e.aim * e.reach;
                            self.events.push(Ev::EnemyBeam { a: e.pos, b: end });
                            if seg_dist(pp, e.pos, end) < 3.0 + PLAYER_R {
                                self.hurt_player(15.0 * scale * if e.elite { 1.3 } else { 1.0 });
                            }
                            e.state = 0;
                            e.t = 2.2;
                            e.tell = 0.0;
                        }
                    }
                },
                Kind::Wraith => {
                    // Straight at you, through the pillars.
                    let step = (dir * speed + e.vel) * DT;
                    e.pos += step;
                    e.pos.x = e.pos.x.clamp(TILE + e.r, (RW - 1) as f32 * TILE - e.r);
                    e.pos.y = e.pos.y.clamp(TILE + e.r, (RH - 1) as f32 * TILE - e.r);
                    e.vel = e.vel * 0.86;
                    e.facing = dir;
                    if e.pos.dist(pp) < e.r + PLAYER_R - 1.0 {
                        self.hurt_player(def.touch * scale * if e.elite { 1.3 } else { 1.0 });
                    }
                    self.enemies[i] = e;
                    continue;
                }
            }
            if mv != V2::ZERO {
                e.facing = mv.norm();
            } else if e.state == 1 {
                e.facing = e.aim;
            }
            // Keep off each other.
            let mut push = V2::ZERO;
            for (j, o) in self.enemies.iter().enumerate() {
                if j != i && o.hp > 0.0 && !o.under && !e.under {
                    let d = e.pos - o.pos;
                    let l = d.len();
                    let min = e.r + o.r;
                    if l < min && l > 0.01 {
                        push += d * ((min - l) / l);
                    }
                }
            }
            let heavy = if matches!(e.kind, Kind::Boss | Kind::Hive) { 0.0 } else { 1.0 };
            let floor = if e.under || e.lift > 0.0 { V2::ZERO } else { self.drift(e.pos) * heavy };
            let grip = if e.under || e.kind == Kind::Boss { 1.0 } else { self.footing(e.pos) };
            let step = (mv * grip + e.vel + floor) * DT + push * (0.3 * heavy);
            e.pos = self.slide(e.pos, step, e.r.min(7.5));
            e.vel = e.vel * 0.86;
            // Touch.
            if def.touch > 0.0 && e.lift <= 0.0 && !e.under && e.pos.dist(pp) < e.r + PLAYER_R - 1.0 {
                let lunge = if e.state == 2 { 1.3 } else { 1.0 };
                self.hurt_player(def.touch * scale * lunge * if e.elite { 1.3 } else { 1.0 });
            }
            self.enemies[i] = e;
        }
    }

    /// One frame of a boss: walk at the player between moves, and run the
    /// current move. Returns its movement.
    fn boss_ai(&mut self, e: &mut Enemy, dir: V2, walk: V2, dist: f32, slow: f32) -> V2 {
        let act = act_of(self.depth);
        let own = if e.variant == GLEANER { self.gleaner_moves() } else { Vec::new() };
        let moves: &[Pattern] = if own.is_empty() { BOSSES[e.variant as usize].moves } else { &own };
        // A twin left alone is as angry as any boss at half health.
        let alone = matches!(e.variant, 5 | 6) && !self.enemies.iter().any(|o| o.kind == Kind::Boss && o.id != e.id && o.hp > 0.0);
        let rage = e.hp < e.max_hp * 0.5 || alone;
        let scale = self.dmg_mult();
        let pp = self.player.pos;
        e.cool -= DT;
        if e.state == 0 {
            // Between moves.
            if e.t <= 0.0 {
                e.state = 1;
                e.step = 0;
                e.cool = 0.0;
                e.t = 0.0;
                self.events.push(Ev::WindUp(e.pos));
            }
            return if dist > 50.0 { walk } else { V2::ZERO };
        }
        let pat = moves[e.moves as usize % moves.len()];
        let mut mv = V2::ZERO;
        let mut done = false;
        match pat {
            Pattern::Dive | Pattern::Tide | Pattern::Grasp => (mv, done) = self.silt_move(e, pat, dir, rage, scale, slow),
            Pattern::Leap => {
                // Even steps crouch, odd ones fly.
                if e.step.is_multiple_of(2) {
                    if e.cool <= 0.0 {
                        e.t = 0.5;
                        e.cool = 10.0;
                        self.events.push(Ev::WindUp(e.pos));
                    } else if e.t <= 0.0 {
                        e.step += 1;
                        e.t = 0.7;
                        e.from = e.pos;
                        e.goal = if self.blocked(pp, 7.5) { e.pos } else { pp };
                        self.add_threat(e.goal, e.r + 26.0, 18.0 * scale, 0.7 / slow, e.id);
                    }
                } else {
                    let f = (1.0 - e.t / 0.7).clamp(0.0, 1.0);
                    e.pos = e.from + (e.goal - e.from) * f;
                    e.lift = (f * PI).sin().max(0.01);
                    if e.t <= 0.0 {
                        e.pos = e.goal;
                        e.lift = 0.0;
                        for k in 0..10 {
                            self.fire(e.pos, V2::from_angle(TAU * k as f32 / 10.0 + e.step as f32) * 70.0, 9.0);
                        }
                        self.events.push(Ev::EnemyShot(e.pos));
                        e.step += 1;
                        e.cool = 0.0;
                        done = e.step >= if rage { 8 } else { 6 };
                    }
                }
            }
            Pattern::Blink => {
                if e.cool <= 0.0 {
                    if e.step > 0 {
                        e.pos = e.goal;
                        e.vel = V2::ZERO;
                        self.events.push(Ev::Spawn(e.pos));
                    }
                    if e.step >= if rage { 4 } else { 3 } {
                        done = true;
                    } else {
                        let g = pp + V2::from_angle(self.rng.span(0.0, TAU)) * 30.0;
                        e.goal = if self.blocked(g, 8.0) { e.pos } else { g };
                        self.add_threat(e.goal, e.r + 22.0, 16.0 * scale, 0.75, e.id);
                        self.events.push(Ev::WindUp(e.goal));
                        e.step += 1;
                        e.cool = 0.75;
                    }
                }
            }
            Pattern::Rain => {
                if e.cool <= 0.0 {
                    let off = if e.step == 0 {
                        V2::ZERO
                    } else {
                        V2::from_angle(self.rng.span(0.0, TAU)) * self.rng.span(10.0, 60.0)
                    };
                    self.add_threat(pp + off, 26.0, 14.0 * scale, 0.95, e.id);
                    if e.step.is_multiple_of(3) {
                        self.events.push(Ev::EnemyShot(e.pos));
                    }
                    e.step += 1;
                    e.cool = 0.28;
                    done = e.step >= if rage { 12 } else { 8 };
                }
                mv = walk * 0.5;
            }
            Pattern::Beams => {
                let n = if rage { 6 } else { 4 };
                if e.step.is_multiple_of(2) {
                    e.aim = dir;
                    e.t = 1.1;
                    e.step += 1;
                    self.events.push(Ev::WindUp(e.pos));
                } else {
                    // One ray follows you, then they all hold for the last moment.
                    if e.t > 0.4 {
                        e.aim = dir;
                    }
                    e.tell = e.t.max(0.01);
                    e.rays = n;
                    if e.t <= 0.0 {
                        let mut hit = false;
                        for k in 0..n {
                            let d = e.aim.rot(TAU * k as f32 / n as f32);
                            let end = e.pos + d * self.ray(e.pos, d, 420.0);
                            self.events.push(Ev::EnemyBeam { a: e.pos, b: end });
                            hit |= seg_dist(pp, e.pos, end) < 3.0 + PLAYER_R;
                        }
                        if hit {
                            self.hurt_player(16.0 * scale);
                        }
                        e.tell = 0.0;
                        e.rays = 0;
                        e.step += 1;
                        done = e.step >= if rage { 6 } else { 4 };
                    }
                }
            }
            Pattern::Curtain => {
                if e.cool <= 0.0 {
                    let gap = self.rng.range(2, 13);
                    let side = dir.perp();
                    for k in 0..15 {
                        if (k - gap).abs() > 1 {
                            self.fire(e.pos + side * ((k - 7) as f32 * 13.0), dir * 66.0, 9.0);
                        }
                    }
                    self.events.push(Ev::EnemyShot(e.pos));
                    e.step += 1;
                    e.cool = 1.0;
                    done = e.step >= if rage { 4 } else { 3 };
                }
            }
            Pattern::Charge | Pattern::Blaze => {
                // Even steps wind up (and fix the aim), odd ones lunge.
                if e.step.is_multiple_of(2) {
                    if e.cool <= 0.0 {
                        e.aim = dir;
                        e.t = 0.55;
                        e.cool = 10.0;
                    } else if e.t <= 0.0 {
                        e.step += 1;
                        e.t = 0.45;
                    } else {
                        e.tell = e.t;
                        e.reach = 140.0;
                    }
                } else {
                    mv = e.aim * (290.0 * slow * self.pace());
                    if pat == Pattern::Blaze && self.tick.is_multiple_of(4) {
                        self.add_threat(e.pos, 15.0, 10.0 * scale, 0.55, 0);
                    }
                    if e.t <= 0.0 {
                        e.step += 1;
                        e.cool = 0.0;
                        done = e.step >= if rage { 8 } else { 6 };
                    }
                }
            }
            Pattern::Ring => {
                if e.cool <= 0.0 {
                    let n = 14 + 2 * act as i32;
                    let off = e.step as f32 * 0.22;
                    for k in 0..n {
                        self.fire(e.pos, V2::from_angle(off + TAU * k as f32 / n as f32) * 78.0, 10.0);
                    }
                    self.events.push(Ev::EnemyShot(e.pos));
                    e.step += 1;
                    e.cool = 0.55;
                    done = e.step >= if rage { 4 } else { 3 };
                }
            }
            Pattern::Spiral => {
                if e.cool <= 0.0 {
                    let a = e.step as f32 * 0.31;
                    let arms = if rage { 3 } else { 2 };
                    for k in 0..arms {
                        self.fire(e.pos, V2::from_angle(a + TAU * k as f32 / arms as f32) * 84.0, 9.0);
                    }
                    if e.step.is_multiple_of(6) {
                        self.events.push(Ev::EnemyShot(e.pos));
                    }
                    e.step += 1;
                    e.cool = 0.09;
                    done = e.step >= 34;
                }
                mv = walk * 0.4;
            }
            Pattern::Fan => {
                if e.cool <= 0.0 {
                    for k in -3..=3 {
                        self.fire(e.pos, dir.rot(k as f32 * 0.17) * 118.0, 9.0);
                    }
                    self.events.push(Ev::EnemyShot(e.pos));
                    e.step += 1;
                    e.cool = 0.5;
                    done = e.step >= if rage { 5 } else { 3 };
                }
            }
            Pattern::Summon => {
                if e.step == 0 {
                    let n = 3 + act as u32 + rage as u32;
                    for k in 0..n {
                        if self.enemies.len() >= MAX_ENEMIES {
                            break;
                        }
                        let a = TAU * k as f32 / n as f32;
                        let mut pos = e.pos + V2::from_angle(a) * 36.0;
                        if self.blocked(pos, 6.0) {
                            pos = e.pos;
                        }
                        let kind = brood(act);
                        let m = self.make_enemy(kind, pos, false);
                        self.enemies.push(m);
                        self.events.push(Ev::Spawn(pos));
                    }
                    e.step = 1;
                    e.cool = 0.8;
                } else {
                    done = e.cool <= 0.0;
                }
            }
            Pattern::Slam => {
                if e.step == 0 {
                    self.add_threat(e.pos, 62.0, 20.0 * scale, 0.9, e.id);
                    let n = if rage { 6 } else { 4 };
                    for k in 0..n {
                        let p = e.pos + V2::from_angle(0.6 + TAU * k as f32 / n as f32) * 98.0;
                        self.add_threat(p, 40.0, 16.0 * scale, 1.35, e.id);
                    }
                    e.step = 1;
                    e.cool = 1.5;
                } else {
                    done = e.cool <= 0.0;
                }
            }
        }
        if done {
            e.state = 0;
            e.moves += 1;
            e.t = if rage { 0.6 } else { 1.1 };
        }
        mv
    }

    fn update_eshots(&mut self) {
        let pp = self.player.pos;
        let mut i = 0;
        while i < self.eshots.len() {
            let s = &mut self.eshots[i];
            s.pos += s.vel * DT;
            s.life -= DT;
            let (pos, vel, r, dmg) = (s.pos, s.vel, s.r, s.dmg);
            let mut done = s.life <= 0.0 || self.solid(pos.x, pos.y);
            if !done && self.player.ward_t > 0.0 && pos.dist(pp) < r + WARD_R {
                // The ward sends it back, at the nearest foe if there is one.
                let back = match self.nearest_enemy(pos, 220.0, &[]) {
                    Some(j) => (self.enemies[j].pos - pos).norm(),
                    None => vel.norm() * -1.0,
                };
                if self.shots.len() < MAX_SHOTS {
                    self.shots.push(Shot {
                        pos,
                        vel: back * (vel.len() * 1.5).max(180.0),
                        r: 3.0,
                        dmg: dmg * 3.0,
                        life: 1.5,
                        pierce: 0,
                        seek: 0,
                        split: 0,
                        shard: false,
                        src: Src { slot: NO_SLOT, depth: 9 },
                        hit: [0; 6],
                        hits: 0,
                    });
                }
                self.events.push(Ev::Reflect(pos));
                done = true;
            }
            if !done && pos.dist(pp) < r + PLAYER_R - 1.5 && self.player.inv <= 0.0 {
                self.hurt_player(dmg);
                done = true;
            }
            if done {
                self.eshots.swap_remove(i);
            } else {
                i += 1;
            }
        }
    }

    fn update_motes(&mut self) {
        let pp = self.player.pos;
        let reach = 34.0 * (1.0 + 0.6 * self.boons[Boon::Magnet as usize] as f32);
        let all = self.phase != Phase::Fight;
        let mut i = 0;
        while i < self.motes.len() {
            let mut m = self.motes[i];
            m.age += DT;
            let d = pp - m.pos;
            let l = d.len();
            if m.age > 0.35 && (all || l < reach) {
                m.vel = d.norm() * (m.vel.len() + 500.0 * DT).min(320.0);
                m.pos += m.vel * DT;
            } else {
                m.pos = self.slide(m.pos, m.vel * DT, 2.0);
                m.vel = m.vel * 0.9;
            }
            if l < 8.0 && m.age > 0.2 {
                self.take_mote(m.kind);
                self.motes.swap_remove(i);
            } else {
                self.motes[i] = m;
                i += 1;
            }
        }
    }
}
