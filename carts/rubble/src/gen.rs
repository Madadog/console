//! The dungeon: a floor is a grid of cells joined into a maze. Some cells are
//! merged into bigger rooms, and each is a short list of strokes to paint.
//! Chunks are painted from those lists when they load, so an untouched chunk
//! can be forgotten and painted again.
//!
//! This file has the names of things and the plan of a floor. `rooms.rs`
//! furnishes rooms, `people.rs` fills them with foes, `ops.rs` paints, and
//! `props.rs` has the pictures of loose things.

use crate::atlas::*;
use crate::cells::*;
pub use crate::dens::{Den, Shape, DENS};
use crate::ops::*;
use crate::people::*;
pub use crate::props::{prop_cells, prop_size};
use crate::rares::Rare;
use crate::rooms::*;
use crate::vast::{hardcore, join};

pub const ROOM_W: i32 = 256;
pub const ROOM_H: i32 = 192;
/// Where a room's floor starts, from its top.
pub const FLOOR: i32 = 160;
pub(crate) const CEIL: i32 = 20;
pub(crate) const WALL: i32 = 14;
/// The shaft that joins a room to the one above or below.
pub const SHAFT: (i32, i32) = (108, 148);
pub(crate) const DOOR_TOP: i32 = 120;

pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;

/// xorshift; floors must come out the same from the same seed.
#[derive(Clone)]
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(hash(seed as i32, 0x5EED, 77) | 1)
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// In `lo..=hi`.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + ((self.next() >> 3) % (hi - lo + 1).max(1) as u32) as i32
    }
    pub fn chance(&mut self, percent: u32) -> bool {
        (self.next() >> 3) % 100 < percent
    }
}

pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Theme {
    Start,
    Hall,
    Cave,
    Dunes,
    Flooded,
    Forge,
    Crypt,
    Vault,
    Exit,
    /// Wooden racks and a pedestal with weapon mods.
    Armory,
    /// A blood altar.
    Shrine,
    Shop,
    Library,
    /// A chasm crossed by hanging bridges.
    Chasm,
    /// Weights, cages and lamps on chains.
    Gallows,
    Cistern,
    Magazine,
    Fungus,
    Glacier,
    Mine,
    Nest,
    /// Boulders held back above the way.
    Quarry,
    /// Pools of oil and acid under rotting logs.
    Bog,
    /// Bunks, tables, and whoever sleeps there.
    Barracks,
    /// Belts, pistons and gears.
    Works,
    /// Boilers, and vents that blow steam.
    Boiler,
    /// Coils, and copper to carry what they give off.
    Dynamo,
    /// Sarcophagi, and sand pouring in.
    Tomb,
    /// Quicksand between islands.
    Sinkhole,
    /// Sandstone pillars that hold up more of it.
    Colonnade,
    // Rooms that one kind of dungeon has to itself: see `dens.rs`.
    /// Cells with bars, and pits with gratings.
    Gaol,
    /// A stair tower. Like the others marked so, it can be several cells high.
    Tower,
    /// Ore, rails and props.
    Seam,
    /// Crystal, in any direction. Tall.
    Geode,
    /// Water in stone troughs up high.
    Aqueduct,
    /// Idols and pools. Tall.
    Sanctum,
    /// Bins of powder on legs.
    Silo,
    /// Lava between columns of basalt. Tall.
    Caldera,
    /// Rows of the dead in the walls.
    Niches,
    /// A church of bones. Tall.
    Nave,
    /// Ice, and bridges of snow. Tall.
    Crevasse,
    /// A palace of ice.
    Court,
    /// Roots to climb. Tall.
    Roots,
    /// Honeycomb, not all of it empty.
    Comb,
    /// Weights and wheels. Tall.
    Clock,
    /// Belts above belts.
    Assembly,
    /// Traps, and a chamber. Tall.
    Pyramid,
    /// Houses under the sand.
    Street,
    /// Something that is met once in a while: see `rares.rs`. Its style says
    /// which.
    Rare,
    /// Sealed until every wave is beaten: then one relic of three.
    Trial,
    /// The rest of a boss's hall; its exit is in an `Exit`.
    Arena,
    /// Under the sky, or in the ground right under it.
    Open,
    /// A great hall, past the last floor: see `vast.rs`.
    Vast,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Crate,
    Barrel,
    Keg,
    Boulder,
    Urn,
    Chest,
    Coffin,
    /// A brazier: burns whatever it falls on.
    Brazier,
    Cage,
    Statue,
    IceBlock,
    Shelf,
    /// Bursts into spores.
    Puffball,
    Cart,
    /// A long board: a seesaw, or a bridge.
    Plank,
    /// A brass wheel with teeth: rolls, and crushes.
    Gear,
    /// A coffin of sandstone, painted. Not always empty.
    Sarcophagus,
}

pub const PROPS: [Prop; 17] = [
    Prop::Crate, Prop::Barrel, Prop::Keg, Prop::Boulder, Prop::Urn, Prop::Chest, Prop::Coffin, Prop::Brazier, Prop::Cage, Prop::Statue,
    Prop::IceBlock, Prop::Shelf, Prop::Puffball, Prop::Cart, Prop::Plank, Prop::Gear, Prop::Sarcophagus,
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foe {
    Slime,
    Skeleton,
    Bat,
    Imp,
    Brute,
    /// Shoots arrows, and keeps its distance.
    Archer,
    /// Hangs from ceilings, drops, spits webs.
    Spider,
    /// Runs at you with a lit keg, or lobs one.
    Bomber,
    /// Drifts through walls; only solid while it strikes.
    Wraith,
    /// Stone: blows barely mark it, rubble does.
    Golem,
    /// Tunnels through rock and bursts out.
    Burrower,
    /// Looks like a chest.
    Mimic,
    /// Blocks from the front.
    Guard,
    /// Heals and hastens others.
    Shaman,
    /// Freezes water and people.
    Frost,
    /// A walking mushroom that puffs spores.
    Sporeling,
    /// A crossbow of brass on the ceiling: turns, takes aim, and shoots.
    Sentry,
    /// Clockwork: runs until its spring is down.
    Hound,
    /// Charges up, and lets go into whatever carries it.
    Coil,
    /// Comes in swarms, out of the sand.
    Scarab,
    /// Gets up again unless it is burned or ground up.
    Husk,
    /// Whirls loose stuff about, and flings it.
    Dervish,
    // Bosses: two each for floors 1, 3 and 5, and the King on the last.
    Warden,
    Queen,
    Smelter,
    King,
    /// Swallows rubble, spits it out, and splits.
    Glutton,
    /// Eats its way through the walls.
    Worm,
    /// Fills its hall with belts, pistons and steam.
    Engine,
    // Those of the open country.
    /// Hunts in packs, from both sides. Shies from fire.
    Wolf,
    /// Charges, ploughs up the ground, and stuns itself on whatever is hard.
    Boar,
    /// Takes coins, and drops them again when it is shot down.
    Crow,
    /// Lies in a pool of mud of its own making and drags others in.
    Lurker,
    /// Swims through loose ground, and is stranded on anything harder.
    Skate,
    /// A flame that wanders. Sets the grass alight, and water puts it out.
    Wisp,
    /// Throws whatever it digs up. It heals, unless it burns.
    Troll,
    /// Sleeps in its mound by day, and gets up again while that stands.
    Wight,
    // Those who harm nobody.
    Deer,
    Hare,
    Bird,
    // Those below the King.
    /// Cuts three times over, and leaps.
    Reaver,
    /// An eye whose stare burns through rock.
    Gazer,
    /// Raises the dead and keeps behind them.
    Gravecaller,
    /// Plated in front. Charges through walls.
    Juggernaut,
    /// Not to be seen until it strikes.
    Stalker,
}

pub const FOES: [Foe; 45] = [
    Foe::Slime, Foe::Skeleton, Foe::Bat, Foe::Imp, Foe::Brute, Foe::Archer, Foe::Spider, Foe::Bomber, Foe::Wraith, Foe::Golem,
    Foe::Burrower, Foe::Mimic, Foe::Guard, Foe::Shaman, Foe::Frost, Foe::Sporeling, Foe::Sentry, Foe::Hound, Foe::Coil, Foe::Scarab, Foe::Husk,
    Foe::Dervish, Foe::Warden, Foe::Queen, Foe::Smelter, Foe::King, Foe::Glutton, Foe::Worm, Foe::Engine,
    Foe::Wolf, Foe::Boar, Foe::Crow, Foe::Lurker, Foe::Skate, Foe::Wisp, Foe::Troll, Foe::Wight, Foe::Deer, Foe::Hare, Foe::Bird,
    Foe::Reaver, Foe::Gazer, Foe::Gravecaller, Foe::Juggernaut, Foe::Stalker,
];

impl Foe {
    pub fn is_boss(self) -> bool {
        matches!(self, Foe::Warden | Foe::Queen | Foe::Smelter | Foe::King | Foe::Glutton | Foe::Worm | Foe::Engine)
    }
}

/// What sets a stronger foe apart.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Elite {
    Swift,
    Armored,
    /// Trails fire, and burns whoever it touches.
    Molten,
    /// Explodes when it dies.
    Volatile,
    Vampiric,
    /// Chills whoever it touches.
    Frosted,
    /// Splits in two when it dies.
    Splitting,
}

pub const ELITES: [Elite; 7] = [Elite::Swift, Elite::Armored, Elite::Molten, Elite::Volatile, Elite::Vampiric, Elite::Frosted, Elite::Splitting];

pub const LAST_FLOOR: i32 = 7;

/// Who may bar the way out of a floor: one of two, but for the last.
pub fn bosses_of(depth: i32) -> &'static [Foe] {
    match depth {
        1 => &[Foe::Warden, Foe::Glutton],
        3 => &[Foe::Queen, Foe::Worm],
        5 => &[Foe::Smelter, Foe::Engine],
        LAST_FLOOR => &[Foe::King],
        // Past the end, whoever is left; now and then the king again.
        d if d > LAST_FLOOR && d % LAST_FLOOR == 0 => &[Foe::King],
        d if d > LAST_FLOOR && d % 2 == 1 => &[Foe::Warden, Foe::Glutton, Foe::Queen, Foe::Worm, Foe::Smelter, Foe::Engine],
        _ => &[],
    }
}

/// Who bars the way out of a floor, in the run with this seed.
pub fn boss_of(depth: i32, seed: u32) -> Option<Foe> {
    let v = bosses_of(depth);
    (!v.is_empty()).then(|| v[(hash(depth, 0, seed ^ 0xB055) >> 5) as usize % v.len()])
}

/// What a whole floor is made of. The first is always a `Keep`.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Biome {
    Keep,
    Caverns,
    Sunken,
    Foundry,
    Ossuary,
    Glacial,
    Fungal,
    Clockworks,
    Buried,
}

pub const BIOMES: [Biome; 9] = [
    Biome::Keep, Biome::Caverns, Biome::Sunken, Biome::Foundry, Biome::Ossuary, Biome::Glacial, Biome::Fungal, Biome::Clockworks, Biome::Buried,
];

/// A rule that holds for a whole floor: a danger, and something to make up for it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Twist {
    Plain,
    /// Hardly any light; foes notice late.
    Dark,
    /// More coins and chests, and more elites guarding them.
    Rich,
    /// Many more foes, each weaker.
    Swarm,
    /// Kegs, nitre and gas everywhere.
    Volatile,
    /// Things fall slowly.
    Feather,
    /// Every foe is an elite; there is an extra armory.
    Proud,
    /// Water rises from below, and falls again.
    Flood,
    /// The ground shakes, and brings bits of the ceiling down.
    Quake,
}

pub const TWISTS: [Twist; 9] = [
    Twist::Plain, Twist::Dark, Twist::Rich, Twist::Swarm, Twist::Volatile, Twist::Feather, Twist::Proud, Twist::Flood, Twist::Quake,
];

impl Biome {
    /// Its name, and what it is like.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Biome::Keep => ("THE KEEP", "BRICK HALLS AND CELLARS.\nCRATES, CHAINS, OLD BONES"),
            Biome::Caverns => ("CAVERNS", "ORE, CRYSTAL, LONG DROPS.\nSPIDERS OVERHEAD"),
            Biome::Sunken => ("SUNKEN VAULTS", "DAMS AND CISTERNS.\nWATER PUTS OUT EVERYTHING"),
            Biome::Foundry => ("FOUNDRY", "LAVA, POWDER AND KEGS.\nMIND WHERE SPARKS FALL"),
            Biome::Ossuary => ("OSSUARY", "CRYPTS AND BONE WALLS.\nSOME WALK THROUGH THEM"),
            Biome::Glacial => ("GLACIAL HALLS", "ICE BREAKS, SNOW SLIDES.\nTHE COLD SLOWS YOU"),
            Biome::Fungal => ("FUNGAL DEEP", "SPORES POISON, GAS BURNS,\nVINES CAN BE CLIMBED"),
            Biome::Clockworks => ("CLOCKWORKS", "BELTS, PISTONS AND STEAM.\nCOPPER CARRIES SHOCKS"),
            Biome::Buried => ("BURIED CITY", "QUICKSAND AND OLD TOMBS.\nBURN WHAT GETS UP AGAIN"),
        }
    }
}

impl Twist {
    /// Its name, and what it does.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Twist::Plain => ("QUIET", "NOTHING OUT OF THE\nORDINARY"),
            Twist::Dark => ("DARK", "HARDLY ANY LIGHT, BUT\nFOES NOTICE YOU LATE"),
            Twist::Rich => ("RICH", "MORE COINS AND CHESTS,\nMORE ELITES ON GUARD"),
            Twist::Swarm => ("SWARM", "TWICE AS MANY FOES,\nEACH OF THEM WEAKER"),
            Twist::Volatile => ("VOLATILE", "KEGS, POWDER AND GAS\nALL OVER THE PLACE"),
            Twist::Feather => ("FEATHER", "EVERYTHING FALLS SLOWLY,\nAND YOU JUMP HIGHER"),
            Twist::Proud => ("PROUD", "EVERY FOE IS AN ELITE.\nTHERE IS A SECOND ARMORY"),
            Twist::Flood => ("FLOODED", "WATER COMES AND GOES.\nIT PUTS OUT WHAT BURNS"),
            Twist::Quake => ("TREMORS", "THE ROOF COMES DOWN NOW\nAND THEN, ON EVERYONE"),
        }
    }

    /// What things weigh here, next to anywhere else.
    pub fn gravity(self) -> f32 {
        if self == Twist::Feather { 0.55 } else { 1.0 }
    }

    /// A foe's health here, next to anywhere else.
    pub fn foe_health(self) -> f32 {
        if self == Twist::Swarm { 0.55 } else { 1.0 }
    }

    /// How many foes there are, next to anywhere else.
    pub fn foe_number(self) -> f32 {
        match self {
            Twist::Swarm => 2.0,
            // An elite counts for two.
            Twist::Proud => 1.35,
            _ => 1.0,
        }
    }
}

/// Where a staircase leads.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Route {
    pub biome: Biome,
    pub twist: Twist,
}

pub const FIRST: Route = Route { biome: Biome::Keep, twist: Twist::Plain };

/// Something fixed that the player can use with E.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SiteKind {
    /// One weapon mod of three.
    Armory,
    /// A boon, for blood.
    Shrine,
    /// Goods for coins.
    Shop,
    /// Heals, once.
    Fountain,
    /// One tool of three.
    Cache,
    /// Waves of foes, and then one relic of three.
    Trial,
    /// Where boons are chosen, runs are kept, and one waystone leads to
    /// another.
    Waystone,
}

/// A machine built into a room: see `machines.rs`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gadget {
    /// A block that slams down out of the ceiling by this much, and goes back.
    Piston(i32),
    /// Blows steam straight up, now and then.
    Vent,
    /// Shoots darts this way when someone passes in front of it.
    Darts(i32),
    /// Pours this out, a little at a time, while anyone is near.
    Spout(Mat),
    /// A coil on the floor that lets shocks go into the metal under it.
    Dynamo,
}

pub const SITES: [SiteKind; 7] = [SiteKind::Armory, SiteKind::Shrine, SiteKind::Shop, SiteKind::Fountain, SiteKind::Cache, SiteKind::Trial, SiteKind::Waystone];

/// What hangs on a chain.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Load {
    /// Nothing: a chain to climb and swing on.
    Bare,
    Prop(Prop),
    /// A block of a material: width, height.
    Block(i32, i32, Mat),
}

/// Something to put in a room: position is the middle of its bottom edge.
#[derive(Clone, Copy, Debug)]
pub enum Thing {
    Prop(Prop),
    Foe(Foe),
    Torch,
    Potion,
    Elite(Foe, Elite),
    /// A larger one: see `great.rs`.
    Great(Foe),
    Site(SiteKind),
    /// A tool lying about.
    Tool(crate::arms::Tool),
    /// A chain of this length; the position is where it hangs from.
    Chain(i32, Load),
    /// Stands on its head on the ceiling here, and falls upward.
    Upended(Prop),
    /// The same on a chain of this length, tied to the floor here.
    Tether(i32, Prop),
    /// A bridge of planks on chains from here to this far right.
    Bridge(i32),
    Gadget(Gadget),
}

#[derive(Clone, Debug)]
pub struct Room {
    pub x: i32,
    pub y: i32,
    pub doors: u8,
    /// Sides where there is no wall at all: the rest of the same big room.
    pub open: u8,
    pub theme: Theme,
    /// Which of its theme's layouts it has.
    pub style: i32,
    /// Rooms from the start.
    pub dist: i32,
    /// Lies on the shortest way to the exit.
    pub on_path: bool,
    /// Has pits in its floor, or something built into its ceiling.
    pub(crate) pits: bool,
    pub(crate) laden: bool,
    /// Sides with a door, or with a wall thin enough to be one.
    pub(crate) ways: u8,
    /// Sides with a hidden closet, and with a second door up high.
    pub(crate) closet: u8,
    pub(crate) high: u8,
    pub(crate) ops: Vec<Op>,
    /// Positions are in the world.
    pub things: Vec<(Thing, i32, i32)>,
}

impl Room {
    pub(crate) fn put(&mut self, t: Thing, x: i32, y: i32) {
        self.things.push((t, self.x * ROOM_W + x, self.y * ROOM_H + y));
    }
}

/// A wall that gives way, and is drawn cracked: a box in the world.
#[derive(Clone, Copy, Debug)]
pub struct Crack {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// What it is made of.
    pub m: Mat,
}

/// A closet behind a hollow wall: a box in the world.
#[derive(Clone, Copy, Debug)]
pub struct Secret {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

#[derive(Clone)]
pub struct Floor {
    pub route: Route,
    /// What kind of dungeon it is.
    pub den: &'static Den,
    pub depth: i32,
    pub seed: u32,
    /// Where it lies in the world, and what it joins.
    pub lay: Lay,
    pub w: i32,
    pub h: i32,
    pub rooms: Vec<Room>,
    pub start: usize,
    pub exit: usize,
    /// Where one arrives: the middle of the bottom edge.
    pub(crate) arrive: (i32, i32),
    /// A hidden second way down, past whoever guards the first: the middle of
    /// its top edge.
    pub well: Option<(i32, i32)>,
    pub cracks: Vec<Crack>,
    pub secrets: Vec<Secret>,
    /// Holes in the bedrock around it, as boxes from its corner.
    pub(crate) gaps: Vec<(i32, i32, i32, i32)>,
    /// The way down is shut, as its keeper stands.
    pub(crate) sealed: bool,
    /// What there is to see behind the open country's cells.
    #[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
    pub(crate) backs: Vec<crate::yard::Back>,
}

/// How thick the bedrock around a floor is, and a seal.
const RIM: i32 = 5;
/// How far into the rock what is next door shows.
const SEEP: i32 = 34;
const SEAL: i32 = 4;

const DIRS: [u8; 4] = [LEFT, RIGHT, UP, DOWN];

fn back(d: u8) -> u8 {
    match d {
        LEFT => RIGHT,
        RIGHT => LEFT,
        UP => DOWN,
        _ => UP,
    }
}

/// How the cells of a floor hang together, before anything is in them.
#[derive(Clone)]
pub(crate) struct Plan {
    pub(crate) w: i32,
    pub(crate) h: i32,
    doors: Vec<u8>,
    open: Vec<u8>,
    dist: Vec<i32>,
    path: Vec<bool>,
    /// Sides with a way out of the floor altogether.
    out: Vec<u8>,
    pub(crate) start: usize,
    pub(crate) exit: usize,
    /// The cells of the boss's hall, the top left one first.
    pub(crate) arena: Vec<usize>,
    /// Those of the great chamber in the middle, if there is one.
    hub: Vec<usize>,
}

impl Plan {
    fn step(&self, i: usize, d: u8) -> Option<usize> {
        let (x, y) = (i as i32 % self.w, i as i32 / self.w);
        let (nx, ny) = match d {
            LEFT => (x - 1, y),
            RIGHT => (x + 1, y),
            UP => (x, y - 1),
            _ => (x, y + 1),
        };
        (nx >= 0 && ny >= 0 && nx < self.w && ny < self.h).then(|| (ny * self.w + nx) as usize)
    }

    fn join(&mut self, i: usize, d: u8) {
        let to = self.step(i, d).unwrap();
        self.doors[i] |= d;
        self.doors[to] |= back(d);
    }

    /// Takes out the wall between two cells.
    pub(crate) fn merge(&mut self, i: usize, d: u8) {
        self.join(i, d);
        let to = self.step(i, d).unwrap();
        self.open[i] |= d;
        self.open[to] |= back(d);
    }

    fn new(r: &mut Rng, lay: &Lay, shape: Shape) -> Plan {
        let (w, h) = (lay.w, lay.h);
        let n = (w * h) as usize;
        let start = lay.from.col as usize;
        let exit = ((h - 1) * w + lay.gate.col) as usize;
        let mut p = Plan { w, h, doors: vec![0; n], open: vec![0; n], dist: vec![i32::MAX; n], path: vec![false; n], out: vec![0; n], start, exit, arena: Vec::new(), hub: Vec::new() };
        for (row, x, d) in [(lay.left, 0, LEFT), (lay.right, w - 1, RIGHT)] {
            if let Some(row) = row {
                p.out[(row * w + x) as usize] |= d;
            }
        }
        // The boss's hall fills the corner with the way down, with one way in,
        // on its inner side.
        let mut entry = None;
        if let Some(boss) = lay.keeper {
            let right = lay.gate.col > 0;
            let low = if right { exit - 1 } else { exit };
            p.merge(low, RIGHT);
            if boss == Foe::King {
                let top = low - w as usize;
                p.merge(top, RIGHT);
                p.merge(top, DOWN);
                p.merge(top + 1, DOWN);
                p.arena.extend([top, top + 1]);
            }
            p.arena.extend([low, low + 1]);
            entry = Some(if right { (low, LEFT) } else { (low + 1, RIGHT) });
        }
        // Great halls of another kind are further down.
        if shape == Shape::Hub && lay.depth <= LAST_FLOOR {
            p.set_hub(r, lay);
        }
        // A maze by random depth-first search, then a few loops.
        let mut seen = vec![false; n];
        seen[p.start] = true;
        for &i in &p.arena {
            seen[i] = true;
        }
        let mut path = vec![p.start];
        while let Some(&at) = path.last() {
            let open: Vec<(u8, usize)> = shape.leanings().iter().filter_map(|&d| p.step(at, d).filter(|&n| !seen[n]).map(|n| (d, n))).collect();
            if open.is_empty() {
                path.pop();
                continue;
            }
            let (d, to) = open[r.range(0, open.len() as i32 - 1) as usize];
            p.join(at, d);
            if p.hub.contains(&to) {
                // All of it is one room.
                p.hub.iter().for_each(|&i| seen[i] = true);
                path.extend(&p.hub);
            }
            seen[to] = true;
            path.push(to);
        }
        let loops = shape.loops();
        for i in 0..n {
            for d in [RIGHT, DOWN] {
                if let Some(to) = p.step(i, d) {
                    if r.chance(if d == RIGHT { loops.0 } else { loops.1 }) && !p.arena.contains(&i) && !p.arena.contains(&to) {
                        p.join(i, d);
                    }
                }
            }
        }
        if let Some((i, d)) = entry {
            p.join(i, d);
        }
        p.measure();
        p
    }

    /// Works out how far each cell is from the start, and the way to the exit.
    pub(crate) fn measure(&mut self) {
        let p = self;
        p.dist.fill(i32::MAX);
        p.path.fill(false);
        p.dist[p.start] = 0;
        let mut queue = vec![p.start];
        let mut i = 0;
        while i < queue.len() {
            let at = queue[i];
            i += 1;
            for d in DIRS {
                if p.doors[at] & d != 0 {
                    let to = p.step(at, d).unwrap();
                    if p.dist[to] == i32::MAX {
                        p.dist[to] = p.dist[at] + 1;
                        queue.push(to);
                    }
                }
            }
        }
        let mut at = p.exit;
        while at != p.start {
            p.path[at] = true;
            at = DIRS.into_iter().filter(|d| p.doors[at] & d != 0).filter_map(|d| p.step(at, d)).find(|&n| p.dist[n] == p.dist[at] - 1).unwrap();
        }
        p.path[p.start] = true;
    }

    /// Merges a square of four cells, clear of everything that has to be where
    /// it is, if there is room for one.
    fn set_hub(&mut self, r: &mut Rng, lay: &Lay) {
        let mut fits = Vec::new();
        for y in 0..self.h - 1 {
            // Never at a side: closets and fissures are there.
            for x in 1..self.w - 2 {
                let at = (y * self.w + x) as usize;
                let cells = [at, at + 1, at + self.w as usize, at + self.w as usize + 1];
                let over = |s: Option<Shaft>, row: i32| s.is_some_and(|s| row >= y && row <= y + 1 && (x..x + 2).contains(&s.col));
                let free = |i: &usize| *i != self.start && *i != self.exit && !self.arena.contains(i);
                if cells.iter().all(free) && !over(lay.sink, self.h - 1) && !over(lay.cave_in, 0) {
                    fits.push(cells);
                }
            }
        }
        if fits.is_empty() {
            return;
        }
        let c = fits[r.range(0, fits.len() as i32 - 1) as usize];
        self.merge(c[0], RIGHT);
        self.merge(c[2], RIGHT);
        self.merge(c[0], DOWN);
        self.merge(c[1], DOWN);
        self.hub.extend(c);
    }

    /// Cells off the way to the exit, dead ends first.
    fn aside(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.doors.len()).filter(|&i| !self.path[i] && !self.arena.contains(&i) && !self.hub.contains(&i)).collect();
        v.sort_by_key(|&i| ((self.doors[i] | self.out[i]).count_ones(), -self.dist[i]));
        v
    }

    /// Long ways are good, but the places off them need room.
    fn score(&self) -> i32 {
        let aside = self.aside().len() as i32;
        self.dist[self.exit].min(9) * 2 + aside.min(6) * 3
    }
}

/// A floor on its way: laid out, but with rooms yet to be settled. That takes a
/// while, so it is done over many ticks.
#[derive(Clone)]
pub struct Works {
    floor: Floor,
    rng: Rng,
    /// None out in the open.
    plan: Option<Plan>,
    settled: usize,
}

impl Works {
    pub(crate) fn new(floor: Floor, rng: Rng, plan: Option<Plan>) -> Works {
        Works { floor, rng, plan, settled: 0 }
    }

    pub fn tract(&self) -> Tract {
        self.floor.lay.tract
    }

    /// Settles the next room, if there is one left.
    pub fn go_on(&mut self) -> bool {
        let more = self.settled < self.floor.rooms.len();
        if more {
            match &self.plan {
                Some(p) => self.floor.settle(&mut self.rng, self.settled, p),
                None => crate::lands::settle(&mut self.floor, self.settled),
            }
            self.settled += 1;
        }
        more
    }

    /// The floor, with all its rooms settled.
    pub fn finish(mut self) -> Floor {
        while self.go_on() {}
        self.floor
    }
}

impl Floor {
    /// A floor by itself, with nothing around it.
    pub fn new(seed: u32, depth: i32, route: Route) -> Floor {
        Floor::alone(seed, depth, route).finish()
    }

    /// The same, to be made bit by bit.
    pub fn alone(seed: u32, depth: i32, route: Route) -> Works {
        Floor::begin(Lay::lone(seed, depth), seed, route)
    }

    /// Part of the world with this seed.
    pub fn of(seed: u32, t: Tract) -> Works {
        let begin = if t.depth == 0 { crate::lands::begin } else { Floor::begin };
        begin(Lay::of(seed, t), t.seed(seed), t.route(seed))
    }

    fn begin(lay: Lay, seed: u32, route: Route) -> Works {
        let depth = lay.depth;
        let mut r = Rng::new(seed ^ (depth as u32).wrapping_mul(0x1357_9BDF));
        let den = Den::of(seed, route.biome, depth);
        let mut p = (0..5).map(|_| Plan::new(&mut r, &lay, den.shape)).max_by_key(|p| p.score()).unwrap();
        let (w, h) = (p.w, p.h);
        let n = (w * h) as usize;
        let Route { biome, twist } = route;
        // Where there is a hole in the floor or the roof.
        let holes = [lay.rift.map(|c| (h - 1) * w + c), lay.crack, lay.sink.map(|s| (h - 1) * w + s.col), lay.cave_in.map(|s| s.col)];
        let halls = if hardcore(depth) { join(&mut r, &mut p, &holes.iter().flatten().map(|i| *i as usize).collect::<Vec<_>>()) } else { Vec::new() };

        // Places to use go in dead ends off the way, where there are any.
        let mut themes: Vec<Option<Theme>> = vec![None; n];
        themes[p.start] = Some(Theme::Start);
        for &i in &p.arena {
            themes[i] = Some(Theme::Arena);
        }
        themes[p.exit] = Some(Theme::Exit);
        for &i in &p.hub {
            themes[i] = den.tall();
        }
        for hall in &halls {
            // Now and then a long one is a longer one of the usual kind.
            let theme = if hall.len() == 3 && r.chance(40) { common(&mut r, biome, depth, true) } else { Theme::Vast };
            hall.iter().for_each(|&i| themes[i] = Some(theme));
        }
        let mut free = p.aside();
        free.extend((0..n).filter(|&i| p.path[i] && themes[i].is_none() && p.dist[i] > 1));
        // Nobody drops in on them, or has a hole in the floor.
        free.retain(|&i| themes[i].is_none() && !holes.contains(&Some(i as i32)));
        let mut wanted = vec![Theme::Armory];
        // Where no boss is in the way, something else tests the player.
        if depth > 1 && p.arena.is_empty() {
            wanted.push(Theme::Trial);
        }
        if depth > 1 {
            wanted.push(Theme::Shop);
        }
        wanted.extend([Theme::Shrine, Theme::Vault]);
        if twist == Twist::Proud {
            wanted.push(Theme::Armory);
        }
        if twist == Twist::Rich {
            wanted.push(Theme::Vault);
        }
        for (i, t) in free.into_iter().filter(|&i| i != p.start).zip(wanted) {
            themes[i] = Some(t);
        }

        // Some of the rest are merged into bigger rooms.
        let mut order: Vec<usize> = (0..n).collect();
        for i in (1..n).rev() {
            order.swap(i, r.range(0, i as i32) as usize);
        }
        let (more, down) = den.shape.merges();
        // The great halls past the last floor are in place of more of these.
        let more = if depth > LAST_FLOOR { 0 } else { more };
        let (mut big, mut quota) = (halls, 2 + (depth > 1) as i32 + (depth > 4) as i32 + more);
        for &i in &order {
            for d in if r.chance(down) { [DOWN, RIGHT] } else { [RIGHT, DOWN] } {
                if down == 0 && d == DOWN {
                    continue;
                }
                let Some(to) = p.step(i, d) else { continue };
                if quota > 0 && p.doors[i] & d != 0 && themes[i].is_none() && themes[to].is_none() {
                    p.merge(i, d);
                    let mut cells = vec![i, to];
                    let theme = if d == RIGHT { den.room(&mut r, biome, depth, true) } else { den.tall().filter(|_| r.chance(75)).unwrap_or(Theme::Chasm) };
                    // Halls and towers go on for a third.
                    let long = if d == RIGHT { den.shape == Shape::Halls } else { den.shape == Shape::Towers && theme != Theme::Chasm };
                    if let Some(end) = p.step(to, d).filter(|&e| long && p.doors[to] & d != 0 && themes[e].is_none() && r.chance(65)) {
                        p.merge(to, d);
                        cells.push(end);
                    }
                    for &i in &cells {
                        themes[i] = Some(theme);
                    }
                    big.push(cells);
                    quota -= 1;
                }
            }
        }
        // Once in a while there is something else: off the way, if it can be, and
        // never where a shaft would go through the middle of it.
        let mut style = 0;
        if let Some(what) = Rare::of(&mut r, &lay, biome) {
            let fits = |i: &&usize| themes[**i].is_none() && p.dist[**i] > 1 && p.doors[**i] & (UP | DOWN) == 0 && !holes.contains(&Some(**i as i32));
            if let Some(&i) = order.iter().filter(fits).min_by_key(|i| p.path[**i]) {
                (themes[i], style) = (Some(Theme::Rare), what as i32);
            }
        }
        let mut last = Theme::Start;
        let mut rooms: Vec<Room> = (0..n)
            .map(|i| {
                let theme = themes[i].unwrap_or_else(|| {
                    // Not the same twice running.
                    let t = den.room(&mut r, biome, depth, false);
                    if t == last { den.room(&mut r, biome, depth, false) } else { t }
                });
                last = theme;
                Room {
                    x: lay.x + i as i32 % w,
                    y: lay.y + i as i32 / w,
                    doors: p.doors[i] | p.out[i],
                    open: p.open[i],
                    theme,
                    style: if theme == Theme::Rare { style } else { 0 },
                    dist: p.dist[i],
                    on_path: p.path[i],
                    pits: false,
                    laden: false,
                    ways: p.doors[i] | p.out[i],
                    closet: 0,
                    high: 0,
                    ops: Vec::new(),
                    things: Vec::new(),
                }
            })
            .collect();
        if !p.arena.is_empty() {
            big.push(p.arena.clone());
        }
        if !p.hub.is_empty() {
            big.push(p.hub.clone());
        }
        for i in 0..n {
            if !big.iter().any(|b| b.contains(&i)) {
                big.push(vec![i]);
            }
        }
        big.sort_by_key(|b| b[0]);

        // What lies between rooms without a door: walls to break, high doors,
        // and hollow walls. These are settled first, as rooms make way for them.
        let mut links = Links::plan(&mut r, &p, &mut rooms, &lay);
        for cells in &big {
            Draft::new(&mut r, &mut rooms, cells, route, &lay).furnish();
        }
        let sealed = lay.keeper.is_some();
        let arrive = (rooms[p.start].x * ROOM_W + lay.from.x, rooms[p.start].y * ROOM_H + FLOOR);
        let mut f = Floor { route, den, depth, seed, lay, w, h, rooms, start: p.start, exit: p.exit, arrive, well: None, cracks: Vec::new(), secrets: Vec::new(), gaps: Vec::new(), sealed, backs: Vec::new() };
        links.dig(&mut r, &p, &mut f.rooms, biome);
        links.carve(&mut r, &mut f);
        f.open_up();
        Works::new(f, r, Some(p))
    }

    pub fn room_at(&self, x: i32, y: i32) -> Option<usize> {
        let (rx, ry) = (x.div_euclid(ROOM_W) - self.lay.x, y.div_euclid(ROOM_H) - self.lay.y);
        (rx >= 0 && ry >= 0 && rx < self.w && ry < self.h).then(|| (ry * self.w + rx) as usize)
    }

    /// Who bars the way out, if anyone does.
    pub fn boss(&self) -> Option<Foe> {
        self.lay.keeper
    }

    /// What things weigh on this floor, next to any other.
    pub fn gravity(&self) -> f32 {
        self.route.twist.gravity()
    }

    /// Chunks across and down.
    #[cfg(test)]
    pub fn chunks(&self) -> (i32, i32) {
        (self.w * ROOM_W / CHUNK, self.h * ROOM_H / CHUNK)
    }

    /// The cells it covers: x, y, width, height.
    pub fn bounds(&self) -> (i32, i32, i32, i32) {
        (self.lay.x * ROOM_W, self.lay.y * ROOM_H, self.w * ROOM_W, self.h * ROOM_H)
    }

    pub fn holds(&self, x: i32, y: i32) -> bool {
        self.room_at(x, y).is_some()
    }

    /// Where the player arrives, and where the way down is: the middle of the
    /// bottom edge, in the world.
    pub fn start_pos(&self) -> (i32, i32) {
        self.arrive
    }

    /// What the window surrounds at first.
    pub(crate) fn first_view(&self) -> (f32, f32) {
        let ((x, y), (x0, _, w, _)) = (self.start_pos(), self.bounds());
        (x.clamp(x0 + 192, x0 + w - 192) as f32, y as f32)
    }

    pub fn exit_pos(&self) -> (i32, i32) {
        let r = &self.rooms[self.exit];
        (r.x * ROOM_W + self.lay.gate.x, r.y * ROOM_H + FLOOR)
    }

    /// The boss's hall as a box in the world, if there is one: x, y, width,
    /// height.
    pub fn arena(&self) -> Option<(i32, i32, i32, i32)> {
        self.boss()?;
        let mut cells = self.rooms.iter().filter(|r| matches!(r.theme, Theme::Arena | Theme::Exit));
        let first = cells.next()?;
        let last = cells.next_back()?;
        Some((first.x * ROOM_W, first.y * ROOM_H, (last.x - first.x + 1) * ROOM_W, (last.y - first.y + 1) * ROOM_H))
    }

    /// Paints a chunk's materials.
    pub fn paint(&self, cx: i32, cy: i32) -> [Mat; (CHUNK * CHUNK) as usize] {
        let mut buf = [BEDROCK; (CHUNK * CHUNK) as usize];
        let (x0, y0) = (cx * CHUNK, cy * CHUNK);
        if let Some(i) = self.room_at(x0, y0) {
            let room = &self.rooms[i];
            let mut c = Canvas { px: &mut buf, x: x0 - room.x * ROOM_W, y: y0 - room.y * ROOM_H, w: CHUNK, h: CHUNK };
            self.paint_room(i, &mut c, true);
        }
        buf
    }

    /// Paints the part of a room that lies on a canvas, with or without the
    /// stains that only turn one solid into another.
    pub(crate) fn paint_room(&self, i: usize, c: &mut Canvas, stains: bool) {
        let room = &self.rooms[i];
        c.px.fill(ROCK);
        for op in &room.ops {
            if stains || !matches!(op, Op::Patch(..)) {
                op.paint(c);
            }
        }
        // Along its outer edge there is rock at least, but where it is open.
        let (w, h) = (self.w * ROOM_W, self.h * ROOM_H);
        let (x0, y0) = ((room.x - self.lay.x) * ROOM_W + c.x, (room.y - self.lay.y) * ROOM_H + c.y);
        if x0 < RIM || y0 < RIM || x0 + c.w > w - RIM || y0 + c.h > h - RIM {
            for y in 0..c.h {
                for x in 0..c.w {
                    let (wx, wy) = (x0 + x, y0 + y);
                    let gap = |g: &(i32, i32, i32, i32)| wx >= g.0 && wy >= g.1 && wx < g.0 + g.2 && wy < g.1 + g.3;
                    let edge = [(wx < RIM, LEFT), (wx >= w - RIM, RIGHT), (wy < RIM, UP), (wy >= h - RIM, DOWN)];
                    let sides = edge.iter().filter(|e| e.0).fold(0, |s, e| s | e.1);
                    if sides != 0 && !self.gaps.iter().any(gap) {
                        let m = &mut c.px[(y * c.w + x) as usize];
                        if sides & self.lay.hard != 0 {
                            *m = BEDROCK;
                        } else if info(*m).kind != Kind::Solid {
                            *m = ROCK;
                        }
                    }
                }
            }
        }
        if self.sealed && i == self.exit {
            Op::Rect(self.lay.gate.x - HALF, FLOOR + 3, 2 * HALF, SEAL, BEDROCK).paint(c);
        }
    }

    /// The seal over the way down, as a box in the world.
    pub fn seal(&self) -> (i32, i32, i32, i32) {
        let (x, y) = self.exit_pos();
        (x - HALF, y + 3, 2 * HALF, SEAL)
    }

    /// Whether a place is in a room with a way to the layer below or above, and
    /// over that or at most so far from it.
    pub(crate) fn is_way(&self, x: i32, y: i32, near: i32) -> bool {
        let Some(r) = self.room_at(x, y).map(|i| &self.rooms[i]) else { return false };
        let (lay, col, row) = (&self.lay, r.x - self.lay.x, r.y - self.lay.y);
        let by = |s: &Shaft| s.col == col && (x - r.x * ROOM_W - s.x).abs() <= HALF + near;
        row == self.h - 1 && by(&lay.gate) || row == 0 && !lay.lone && by(&lay.from)
    }

    /// Cuts the shaft that leads on down.
    pub(crate) fn cut_gate(&mut self) {
        use Op::*;
        let gx = self.lay.gate.x;
        let down = &mut self.rooms[self.exit].ops;
        down.push(Rect(gx - HALF, FLOOR, 2 * HALF, ROOM_H - FLOOR, EMPTY));
        for x in [gx - HALF + 4, gx + HALF - 6] {
            down.push(Rect(x, FLOOR, 2, ROOM_H - FLOOR, GRATE));
        }
        down.push(Rect(gx - HALF, FLOOR, 2 * HALF, 3, GRATE));
        down.push(Rect(gx - HALF + 4, FLOOR + 24, 2 * HALF - 8, 3, GRATE));
        // Nothing lies in front of it.
        down.push(Rect(gx - 18, FLOOR - 38, 36, 38, EMPTY));
        if !self.lay.lone {
            self.gaps.push((self.lay.gate.col * ROOM_W + gx - HALF, self.h * ROOM_H - RIM, 2 * HALF, RIM));
        }
    }

    /// Cuts the ways to whatever lies around it: the shaft it is reached by and
    /// the one that leads on, fissures, and passages to either side.
    fn open_up(&mut self) {
        use Op::*;
        self.cut_gate();
        let (lay, h, sx) = (self.lay, self.h * ROOM_H, self.lay.from.x);
        if lay.lone {
            return;
        }
        self.seep();
        let up = &mut self.rooms[self.start].ops;
        up.push(Rect(sx - HALF, 0, 2 * HALF, CEIL + 34, EMPTY));
        for x in [sx - HALF + 4, sx + HALF - 6] {
            up.push(Fill(x, 0, 2, FLOOR, GRATE));
        }
        for k in 0..6 {
            up.push(Rect(sx - HALF + 4, 16 + k * 24, 2 * HALF - 8, 3, GRATE));
        }
        self.gaps.push((lay.from.col * ROOM_W + sx - HALF, 0, 2 * HALF, RIM));
        let mid = |col: i32| if col == 0 { RIFT.0 } else { ROOM_W - RIFT.0 };
        if let Some(col) = lay.rift {
            self.gaps.push((col * ROOM_W + mid(col) - RIFT.1, h - RIM, 2 * RIFT.1, RIM));
        }
        if let Some(col) = lay.crack {
            // Something for whoever finds the way, and rungs to go back by.
            let (x, room) = (mid(col) - RIFT.1, &mut self.rooms[col as usize]);
            room.ops.push(Rect(x, 0, 2 * RIFT.1, CEIL + 34, EMPTY));
            for k in 0..5 {
                room.ops.push(Fill(x, 14 + k * 24, 2 * RIFT.1, 2, GRATE));
            }
            room.put(Thing::Prop(Prop::Chest), if col == 0 { 78 } else { ROOM_W - 78 }, FLOOR);
            self.gaps.push((col * ROOM_W + x, 0, 2 * RIFT.1, RIM));
        }
        self.fall_in();
        for (row, x) in [(lay.left, 0), (lay.right, self.w * ROOM_W - RIM)] {
            if let Some(row) = row {
                self.gaps.push((x, row * ROOM_H + DOOR_TOP, RIM, FLOOR - DOOR_TOP));
            }
        }
    }

    /// Makes the holes where the floor or the roof has fallen in, with what came
    /// down, and roots to climb by.
    fn fall_in(&mut self) {
        use Op::*;
        let (t, seed, last) = (self.lay.tract, self.lay.world, (self.w * (self.h - 1)) as usize);
        let half = |s: &Shaft| 18 + (hash(s.x, s.col, seed) >> 9) as i32 % 7;
        // The roots hang from the end of a beam, which one can climb through.
        let root = |s: &Shaft| s.x - half(s) + 12;
        // Nothing dangles in the way.
        let clear = |r: &mut Room, s: &Shaft| {
            let x = r.x * ROOM_W + s.x;
            r.things.retain(|(what, at, _)| !matches!(what, Thing::Chain(..) | Thing::Tether(..) | Thing::Bridge(_)) || (at - x).abs() > half(s) + 30);
        };
        if let Some(s) = self.lay.sink {
            let (n, x) = (half(&s), root(&s));
            self.rooms[last + s.col as usize].ops.extend([
                Rect(s.x - n, FLOOR - 30, 2 * n, 30, EMPTY),
                Tear(s.x, FLOOR, n, ROOM_H - FLOOR, seed),
                Rect(x - 22, FLOOR, 27, 3, BEAM),
                Fill(x, FLOOR, 2, ROOM_H - FLOOR, VINE),
            ]);
            clear(&mut self.rooms[last + s.col as usize], &s);
            self.gaps.push((s.col * ROOM_W + s.x - n - 6, self.h * ROOM_H - RIM, 2 * n + 12, RIM));
        }
        if let Some(s) = self.lay.cave_in {
            let (n, x) = (half(&s), root(&s));
            let from = t.beside(0, -1).map_or(ROCK, |o| vein(o.route(seed).biome).0);
            self.rooms[s.col as usize].ops.extend([
                Tear(s.x, 0, n, CEIL + 26, seed),
                Rect(s.x - n, CEIL + 26, 2 * n, FLOOR - CEIL - 60, EMPTY),
                Heap(s.x, FLOOR, n + 24, 20, GRAVEL),
                Ellipse(s.x + 9, FLOOR - 5, 9, 7, from),
                Ellipse(s.x - 14, FLOOR - 2, 7, 5, from),
                Fill(x, 0, 2, FLOOR - 24, VINE),
            ]);
            clear(&mut self.rooms[s.col as usize], &s);
            self.gaps.push((s.col * ROOM_W + s.x - n - 6, 0, 2 * n + 12, RIM));
        }
    }

    /// Lets what is next door show in the rock on the way there.
    pub(crate) fn seep(&mut self) {
        let (t, seed) = (self.lay.tract, self.lay.world);
        let sides = [(0, -1, (0, 0, ROOM_W, SEEP)), (0, 1, (0, ROOM_H - SEEP, ROOM_W, SEEP)), (-1, 0, (0, 0, SEEP, ROOM_H)), (1, 0, (ROOM_W - SEEP, 0, SEEP, ROOM_H))];
        for (dx, dy, (x, y, w, h)) in sides {
            let Some(to) = t.beside(dx, dy).filter(|_| dx == 0 || t.depth > 0) else { continue };
            let (m, much) = if to.depth == 0 { (CLAY, 40) } else { vein(to.route(seed).biome) };
            for r in self.rooms.iter_mut() {
                let (col, row) = (r.x - self.lay.x, r.y - self.lay.y);
                let there = match (dx, dy) {
                    (0, -1) => row == 0,
                    (0, _) => row == self.h - 1,
                    (-1, _) => col == 0,
                    _ => col == self.w - 1,
                };
                if there {
                    r.ops.push(Op::Patch(x, y, w, h, ROCK, m, much, 13, seed ^ (r.x as u32 * 31) ^ (r.y as u32 * 977)));
                }
            }
        }
    }

    /// Looks at a finished room, puts loose things where they fit, and moves
    /// the foes in.
    fn settle(&mut self, r: &mut Rng, i: usize, p: &Plan) {
        let mut s = Scout::new(self, i);
        s.tidy(&mut self.rooms[i]);
        let before_boss = self.boss().is_some() && p.path[i] && p.dist[i] + 1 == p.arena.iter().map(|&a| p.dist[a]).min().unwrap();
        let boss = self.boss().is_some();
        people(r, &mut self.rooms[i], &mut s, self.route, self.depth, boss, before_boss);
    }
}

/// Everything between rooms besides their doors.
#[derive(Default)]
struct Links {
    /// Cell and side of walls thin enough to break, and what they are made of.
    thin: Vec<(usize, Mat)>,
    high: Vec<usize>,
    /// Tunnels under the floor to the right, and hatches down.
    crawl: Vec<usize>,
    hatch: Vec<(usize, i32)>,
    /// Closets: cell and side. The first has the fissure, if there is one.
    closets: Vec<(usize, u8)>,
    well: bool,
}

/// Rooms that hold a place to use, and are left as they are.
fn is_quiet(t: Theme) -> bool {
    matches!(t, Theme::Start | Theme::Exit | Theme::Arena | Theme::Shop | Theme::Armory | Theme::Shrine | Theme::Trial | Theme::Rare)
}

impl Links {
    fn plan(r: &mut Rng, p: &Plan, rooms: &mut [Room], lay: &Lay) -> Links {
        let mut l = Links { well: lay.rift.is_some(), ..Links::default() };
        let mut busy = vec![0u8; rooms.len()];
        for i in 0..rooms.len() {
            let Some(to) = p.step(i, RIGHT) else { continue };
            if rooms[i].open & RIGHT != 0 {
                continue;
            }
            let (a, b) = (rooms[i].theme, rooms[to].theme);
            let door = rooms[i].doors & RIGHT != 0;
            let sealed = p.arena.contains(&i) || p.arena.contains(&to);
            if !door && !sealed && r.chance(38) {
                l.thin.push((i, EMPTY));
                busy[i] |= RIGHT;
                busy[to] |= LEFT;
                rooms[i].ways |= RIGHT;
                rooms[to].ways |= LEFT;
            }
            if !sealed && !is_quiet(a) && !is_quiet(b) && a != Theme::Vault && b != Theme::Vault && r.chance(if door { 26 } else { 20 }) {
                l.high.push(i);
                rooms[i].high |= RIGHT;
                rooms[to].high |= LEFT;
            }
        }
        // The fissure is behind the outermost wall.
        l.closets.extend(lay.rift.map(|c| (((p.h - 1) * p.w + c) as usize, if c == 0 { LEFT } else { RIGHT })));
        let fits = |i: usize, d: u8| !is_quiet(rooms[i].theme) && (rooms[i].doors | busy[i] | rooms[i].high) & d == 0 && !(is_tall(rooms[i].theme) && rooms[i].open & DOWN != 0) && !(rooms[i].theme == Theme::Vast && rooms[i].open & (UP | DOWN) != 0);
        let mut spots: Vec<(usize, u8)> = (0..rooms.len()).flat_map(|i| [(i, LEFT), (i, RIGHT)]).filter(|&(i, d)| fits(i, d) && l.closets.iter().all(|c| c.0 != i)).collect();
        let mut want = 1 + (lay.depth > 2) as usize + r.chance(50) as usize;
        while want > 0 && !spots.is_empty() {
            let (i, d) = spots.swap_remove(r.range(0, spots.len() as i32 - 1) as usize);
            // One to a room.
            spots.retain(|s| s.0 != i);
            l.closets.push((i, d));
            want -= 1;
        }
        for &(i, d) in &l.closets {
            rooms[i].closet |= d;
        }
        l
    }

    /// Tunnels and hatches, where the floors turned out to be whole.
    fn dig(&mut self, r: &mut Rng, p: &Plan, rooms: &mut [Room], biome: Biome) {
        let whole = |i: usize| !rooms[i].pits && !is_quiet(rooms[i].theme) && rooms[i].open & DOWN == 0;
        for i in 0..rooms.len() {
            if let Some(to) = p.step(i, RIGHT) {
                if rooms[i].open & RIGHT == 0 && whole(i) && whole(to) && rooms[i].closet & RIGHT == 0 && rooms[to].closet & LEFT == 0 && r.chance(30) {
                    self.crawl.push(i);
                }
            }
            if let Some(to) = p.step(i, DOWN) {
                if whole(i) && rooms[to].open & UP == 0 && !rooms[to].laden && !is_quiet(rooms[to].theme) && r.chance(18) {
                    let left = rooms[i].closet & LEFT == 0 && rooms[to].closet & LEFT == 0 && rooms[to].high & LEFT == 0;
                    let right = rooms[i].closet & RIGHT == 0 && rooms[to].closet & RIGHT == 0 && rooms[to].high & RIGHT == 0;
                    if left && !self.crawl.contains(&i.wrapping_sub(1)) {
                        self.hatch.push((i, 70));
                    } else if right && !self.crawl.contains(&i) {
                        self.hatch.push((i, 172));
                    }
                }
            }
        }
        for t in &mut self.thin {
            t.1 = [soft(biome), soft(biome), BRICK][r.range(0, 2) as usize];
        }
    }

    fn carve(&self, r: &mut Rng, f: &mut Floor) {
        use Op::*;
        let w = f.w as usize;
        let biome = f.route.biome;
        let crack = |f: &mut Floor, i: usize, x: i32, y: i32, w: i32, h: i32, m: Mat| {
            let (rx, ry) = (f.rooms[i].x * ROOM_W, f.rooms[i].y * ROOM_H);
            f.cracks.push(Crack { x: rx + x, y: ry + y, w, h, m });
        };
        for &(i, m) in &self.thin {
            f.rooms[i].ops.extend([Rect(ROOM_W - WALL - 8, DOOR_TOP, WALL + 8, FLOOR - DOOR_TOP, EMPTY), Rect(ROOM_W - 4, DOOR_TOP, 4, FLOOR - DOOR_TOP, m)]);
            f.rooms[i + 1].ops.extend([Rect(0, DOOR_TOP, WALL + 8, FLOOR - DOOR_TOP, EMPTY), Rect(0, DOOR_TOP, 4, FLOOR - DOOR_TOP, m)]);
            crack(f, i, ROOM_W - 4, DOOR_TOP, 8, FLOOR - DOOR_TOP, m);
        }
        for &i in &self.high {
            // A ledge to land on, and a chain up to it.
            let (x, ledge) = (ROOM_W - WALL - 34, HIGH_DOOR + 26);
            f.rooms[i].ops.extend([Rect(x, HIGH_DOOR, WALL + 34, 26, EMPTY), Rect(ROOM_W - WALL, HIGH_DOOR - 3, WALL, 3, STONE), Rect(x, ledge, 34, 4, BEAM)]);
            f.rooms[i + 1].ops.extend([Rect(0, HIGH_DOOR, WALL + 34, 26, EMPTY), Rect(0, HIGH_DOOR - 3, WALL, 3, STONE), Rect(WALL, ledge, 34, 4, BEAM)]);
            // With a door above and one below, this bit of wall has nothing to
            // hold it but a core that never breaks.
            f.rooms[i].ops.push(Rect(ROOM_W - 3, ledge + 6, 3, 30, BEDROCK));
            f.rooms[i + 1].ops.push(Rect(0, ledge + 6, 3, 30, BEDROCK));
            f.rooms[i].put(Thing::Chain(999, Load::Bare), x - 5, CEIL);
            f.rooms[i + 1].put(Thing::Chain(999, Load::Bare), WALL + 39, CEIL);
        }
        for &i in &self.crawl {
            let (top, tall) = (FLOOR + 6, 19);
            f.rooms[i].ops.extend([Rect(206, top, 50, tall, EMPTY), Rect(206, FLOOR - 2, 17, 8, EMPTY), Rect(206, FLOOR, 17, 3, BEAM)]);
            f.rooms[i + 1].ops.extend([Rect(0, top, 50, tall, EMPTY), Rect(33, FLOOR - 2, 17, 8, EMPTY), Rect(33, FLOOR, 17, 3, BEAM)]);
        }
        for &(i, x) in &self.hatch {
            let m = soft(biome);
            f.rooms[i].ops.extend([Rect(x, FLOOR, 18, ROOM_H - FLOOR, EMPTY), Rect(x, FLOOR, 18, 4, m)]);
            f.rooms[i + w].ops.push(Rect(x, 0, 18, CEIL + 34, EMPTY));
            crack(f, i, x, FLOOR, 18, 4, m);
        }
        for (k, &(i, d)) in self.closets.iter().enumerate() {
            let well = self.well && k == 0;
            // Whoever gets in should be glad of it; the way to the well is
            // always soft enough for a blade.
            let m = if well || r.chance(60) { soft(biome) } else { BRICK };
            let flip = |x: i32, w: i32| if d == LEFT { x } else { ROOM_W - x - w };
            let (x, wall) = (flip(WALL, 40), flip(54, 6));
            f.rooms[i].ops.extend([
                Rect(flip(WALL - 4, 50), 110, 50, FLOOR + 4 - 110, BRICK),
                Rect(x, 116, 40, FLOOR - 116, EMPTY),
                Rect(wall, DOOR_TOP, 6, FLOOR - DOOR_TOP, m),
            ]);
            crack(f, i, wall, DOOR_TOP, 6, FLOOR - DOOR_TOP, m);
            let (rx, ry) = (f.rooms[i].x * ROOM_W, f.rooms[i].y * ROOM_H);
            f.secrets.push(Secret { x: rx + x, y: ry + 116, w: 40, h: FLOOR - 116 });
            let mid = flip(34, 0);
            let room = &mut f.rooms[i];
            if well {
                room.ops.extend([Rect(mid - RIFT.1, FLOOR, 2 * RIFT.1, ROOM_H - FLOOR, EMPTY), Rect(mid - RIFT.1, FLOOR + 14, 2 * RIFT.1, 2, GRATE)]);
                f.well = Some((rx + mid, ry + FLOOR));
                continue;
            }
            match r.range(0, 4) {
                0 => room.put(Thing::Site(SiteKind::Cache), mid, FLOOR),
                1 | 2 => {
                    room.put(Thing::Prop(Prop::Chest), mid, FLOOR);
                    room.put(Thing::Tool(any_tool(r)), mid + 14, FLOOR - 14);
                }
                3 => {
                    // A seam of ore in the back.
                    room.ops.push(Ellipse(flip(16, 0), 138, 9, 16, ORE));
                    room.put(Thing::Potion, mid, FLOOR);
                }
                _ => {
                    room.ops.push(Heap(mid, FLOOR, 16, 9, COIN));
                    room.put(Thing::Tool(any_tool(r)), mid + 12, FLOOR - 14);
                }
            }
        }
    }
}

/// The top of doors up high.
const HIGH_DOOR: i32 = 44;

pub(crate) fn any_tool(r: &mut Rng) -> crate::arms::Tool {
    crate::arms::TOOLS[r.range(0, crate::arms::TOOLS.len() as i32 - 1) as usize]
}

/// What a biome's hollow walls are made of: any blade gets through it.
fn soft(b: Biome) -> Mat {
    match b {
        Biome::Keep | Biome::Foundry => WOOD,
        Biome::Caverns | Biome::Sunken => MOSS,
        Biome::Ossuary => BONE,
        Biome::Glacial => ICE,
        Biome::Fungal => FUNGUS,
        Biome::Clockworks => WOOD,
        Biome::Buried => CLAY,
    }
}

/// What a biome sends into the rock around it, and how much of that.
fn vein(b: Biome) -> (Mat, u8) {
    match b {
        Biome::Keep => (BRICK, 46),
        Biome::Caverns => (ORE, 6),
        Biome::Sunken => (MOSS, 46),
        Biome::Foundry => (OBSIDIAN, 26),
        Biome::Ossuary => (BONE, 40),
        Biome::Glacial => (ICE, 50),
        Biome::Fungal => (FUNGUS, 40),
        Biome::Clockworks => (COPPER, 26),
        Biome::Buried => (SANDSTONE, 50),
    }
}

/// The cells of a chunk painted with these materials.
pub(crate) fn shaded(mats: &[Mat; (CHUNK * CHUNK) as usize], cx: i32, cy: i32) -> [u16; (CHUNK * CHUNK) as usize] {
    let mut out = [0; (CHUNK * CHUNK) as usize];
    // Most of a floor is rock, so what its shade needs of each column is
    // worked out once.
    let cols: [_; CHUNK as usize] = std::array::from_fn(|i| {
        let x = cx * CHUNK + i as i32;
        (x, x.div_euclid(5), (hash(x.div_euclid(9), 0, 6) & 3) as i32)
    });
    for (j, (row, mats)) in out.chunks_exact_mut(CHUNK as usize).zip(mats.chunks_exact(CHUNK as usize)).enumerate() {
        let y = cy * CHUNK + j as i32;
        for ((c, &m), &(x, x5, dip)) in row.iter_mut().zip(mats).zip(&cols) {
            *c = match m {
                EMPTY => 0,
                ROCK | BEDROCK => cell(m, rock(hash(x, y, 1), hash(x5, (y + dip) >> 2, 5))),
                m => cell(m, shade(m, x, y)),
            };
        }
    }
    out
}

/// The shade of rock, from a cell's own noise and that of the layer it is in.
fn rock(own: u32, layer: u32) -> u8 {
    (2 + layer % 8 + (own & 3)) as u8
}

/// The shade a cell starts with: this is what draws bricks, grain and strata.
pub fn shade(m: Mat, x: i32, y: i32) -> u8 {
    let speck = (hash(x, y, 1) & 3) as i32;
    if is_deck(m) && m != LUMBER {
        // Laid in slats, so that one can tell it from a wall.
        let s = shade(undecked(m), x, y);
        return if x.rem_euclid(6) == 0 { s / 3 } else { (s + 1).min(15) };
    }
    let s = match m {
        BRICK => {
            let row = y.div_euclid(7);
            let bx = x + row * 7;
            if y.rem_euclid(7) == 0 || bx.rem_euclid(14) == 0 {
                speck / 2
            } else {
                let edge = (y.rem_euclid(7) == 1) as i32 * 3;
                6 + (hash(bx.div_euclid(14), row, 2) % 5) as i32 + speck / 2 + edge
            }
        }
        ROCK | BEDROCK => {
            let dip = (hash(x.div_euclid(9), 0, 6) & 3) as i32;
            return rock(hash(x, y, 1), hash(x.div_euclid(5), (y + dip).div_euclid(4), 5));
        }
        STONE => {
            let edge = x.rem_euclid(16) == 0 || y.rem_euclid(12) == 0;
            if edge { 4 + speck } else { 9 + speck }
        }
        WOOD | BEAM | SIGN | LUMBER => 4 + (hash(0, y, 8) % 7) as i32 + speck,
        CHAIN => if (x + y / 2).rem_euclid(2) == 0 { 13 } else { 3 },
        GRATE => if y.rem_euclid(3) == 0 { 14 } else if x.rem_euclid(4) < 2 { 8 } else { 2 },
        ICE => {
            // Long glints, and paler towards the edges of slabs.
            let glint = (x + y * 2).rem_euclid(23) < 2 || (x - y).rem_euclid(37) == 0;
            if glint { 13 + speck / 2 } else { 4 + (hash(x.div_euclid(7), y.div_euclid(5), 11) % 5) as i32 + speck / 2 }
        }
        IRON => {
            let (px, py) = (x.rem_euclid(18), y.rem_euclid(12));
            if px == 0 || py == 0 { 2 } else if (px == 3 || px == 15) && py == 3 { 14 } else { 6 + (py == 1) as i32 * 3 + speck / 2 }
        }
        BRASS | COPPER => {
            // Plates, with a rivet in each corner.
            let (px, py) = (x.rem_euclid(16), y.rem_euclid(10));
            if px == 0 || py == 0 { 2 } else if (px == 2 || px == 14) && (py == 2 || py == 8) { 15 } else { 6 + (py == 1) as i32 * 4 + speck / 2 }
        }
        BELT_L | BELT_R => 3 + ((x + y) & 1) + speck / 2,
        SANDSTONE => {
            // Big blocks in courses, weathered in bands.
            let row = y.div_euclid(11);
            let bx = x + row * 13;
            if y.rem_euclid(11) == 0 || bx.rem_euclid(26) == 0 { 2 + speck / 2 } else { 7 + (hash(0, y.div_euclid(2), 16) % 4) as i32 + (hash(bx.div_euclid(26), row, 17) % 3) as i32 + speck / 2 }
        }
        // Drums, one on the other, with flutes cut in them.
        PILLAR => if y.rem_euclid(18) == 0 { 1 } else { [4, 9, 12, 7][x.rem_euclid(4) as usize] + speck / 2 + (y.rem_euclid(18) == 1) as i32 * 2 },
        OBSIDIAN => 1 + (hash((x + y).div_euclid(6), (x - y).div_euclid(9), 12) % 9) as i32 + speck,
        FUNGUS => 5 + (hash(x.div_euclid(3), y.div_euclid(4), 13) % 5) as i32 + speck - (hash(x.div_euclid(4), y.div_euclid(3), 14).is_multiple_of(9)) as i32 * 5,
        SNOW => 9 + speck + (hash(x.div_euclid(6), y.div_euclid(3), 15) % 3) as i32,
        VINE => if (x + y / 3).rem_euclid(3) == 0 { 13 } else { 4 + speck },
        MOSS => 3 + (hash(x, 0, 9) % 8) as i32 + speck,
        TURF.. => crate::soils::tone(m, x, y, speck),
        _ => (hash(x, y, 4) & 15) as i32,
    };
    s.clamp(0, 15) as u8
}
