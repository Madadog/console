//! The kinds of dungeon there are: three to a biome, as in RUBBLE. Each has a
//! name, a way of joining its rooms, and rooms of its own beside those the whole
//! biome has. And the twists: what a layer does by itself.

use crate::gen::Room;
use crate::maths::*;

/// How a dungeon's rooms hang together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// A maze, with a few loops.
    Maze,
    /// Long halls: rooms side by side without a wall between them.
    Halls,
    /// Shafts through both storeys.
    Towers,
    /// A great chamber, two rooms wide and high, with the rest around it.
    Hub,
    /// Ways between all of them.
    Warren,
}

impl Shape {
    /// How likely two rooms that the maze left apart are joined after all.
    pub fn loops(self) -> f32 {
        match self {
            Shape::Maze => 0.5,
            Shape::Halls => 0.7,
            Shape::Towers => 0.35,
            Shape::Hub => 0.5,
            Shape::Warren => 1.0,
        }
    }
}

pub struct Den {
    pub name: &'static str,
    pub shape: Shape,
    /// The first layer it is met on.
    pub from: u32,
    /// Rooms of its own, and how common each is: between them they make up `OWN`
    /// of all.
    pub own: &'static [(Room, u32)],
}

const OWN: f32 = 0.62;

const fn den(name: &'static str, shape: Shape, from: u32, own: &'static [(Room, u32)]) -> Den {
    Den { name, shape, from, own }
}

/// Three to a biome, in the order of `BIOMES`; the first is the biome as such.
static DENS: [[Den; 3]; 9] = [
    [
        den("THE KEEP", Shape::Maze, 0, &[]),
        den("THE GAOL", Shape::Halls, 2, &[(Room::Gaol, 9), (Room::Barracks, 3), (Room::Gallows, 2)]),
        den("THE HIGH TOWERS", Shape::Towers, 2, &[(Room::Tower, 7), (Room::Library, 3), (Room::Hall, 3)]),
    ],
    [
        den("THE CAVERNS", Shape::Maze, 0, &[]),
        den("THE DEEP MINE", Shape::Halls, 2, &[(Room::Seam, 8), (Room::Scaffold, 5)]),
        den("CRYSTAL HOLLOWS", Shape::Hub, 2, &[(Room::Geode, 8), (Room::Crystals, 3)]),
    ],
    [
        den("THE SUNKEN HALLS", Shape::Maze, 0, &[]),
        den("THE AQUEDUCT", Shape::Halls, 2, &[(Room::Aqueduct, 9), (Room::Tank, 3)]),
        den("THE DROWNED TEMPLE", Shape::Hub, 2, &[(Room::Sanctum, 8), (Room::Pool, 3)]),
    ],
    [
        den("THE FOUNDRY", Shape::Maze, 0, &[]),
        den("THE POWDER MILLS", Shape::Warren, 4, &[(Room::Silo, 8), (Room::Magazine, 4)]),
        den("THE CALDERA", Shape::Hub, 3, &[(Room::Caldera, 8), (Room::Lava, 3)]),
    ],
    [
        den("THE OSSUARY", Shape::Maze, 0, &[]),
        den("THE CATACOMBS", Shape::Warren, 2, &[(Room::Niches, 9), (Room::Crypt, 3)]),
        den("THE BONE CATHEDRAL", Shape::Hub, 2, &[(Room::Nave, 8), (Room::Crypt, 3)]),
    ],
    [
        den("THE GLACIAL HALLS", Shape::Maze, 0, &[]),
        den("THE CREVASSES", Shape::Towers, 2, &[(Room::Crevasse, 8), (Room::Glacier, 4)]),
        den("THE FROZEN COURT", Shape::Halls, 2, &[(Room::Court, 9), (Room::Glacier, 3)]),
    ],
    [
        den("THE FUNGAL DEEP", Shape::Maze, 0, &[]),
        den("THE ROOTWAYS", Shape::Towers, 2, &[(Room::Roots, 8), (Room::Grove, 3)]),
        den("THE COMB", Shape::Warren, 2, &[(Room::Comb, 9), (Room::Nest, 3)]),
    ],
    [
        den("THE CLOCKWORKS", Shape::Maze, 0, &[]),
        den("THE GREAT CLOCK", Shape::Towers, 2, &[(Room::Clock, 7), (Room::Works, 4)]),
        den("THE ASSEMBLY", Shape::Halls, 2, &[(Room::Works, 11), (Room::Dynamo, 3)]),
    ],
    [
        den("THE BURIED CITY", Shape::Maze, 0, &[]),
        den("THE PYRAMID", Shape::Hub, 2, &[(Room::Pyramid, 7), (Room::Tomb, 5)]),
        den("THE BURIED STREETS", Shape::Halls, 2, &[(Room::Street, 9), (Room::Colonnade, 3)]),
    ],
];

static COURT: Den = den("THE HOLLOW COURT", Shape::Hub, 0, &[]);

impl Den {
    /// Which of its biome's a layer is.
    pub fn of(biome: usize, depth: u32, seed: u32) -> &'static Den {
        let Some(all) = DENS.get(biome) else { return &COURT };
        let n = all.iter().filter(|d| d.from <= depth).count();
        all.iter().filter(|d| d.from <= depth).nth((hash(biome as i32, depth as i32, seed as i32 ^ 0xDE17) >> 7) as usize % n).unwrap()
    }

    /// A kind of room for it, out of its own and its biome's.
    pub fn room(&self, rng: &mut Rng, common: &[Room]) -> Room {
        let all: u32 = self.own.iter().map(|t| t.1).sum();
        if all == 0 || !rng.chance(OWN) {
            return rng.pick(common);
        }
        let mut n = rng.int(0, all as i32) as u32;
        for t in self.own {
            if n < t.1 {
                return t.0;
            }
            n -= t.1;
        }
        self.own[0].0
    }
}

/// What a layer does by itself, or is unusual about.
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

impl Twist {
    pub fn of(depth: u32, seed: u32) -> Twist {
        let r = hash(depth as i32, seed as i32, 0x7157) >> 4;
        if depth < 2 || r % 100 < 30 { Twist::Plain } else { TWISTS[1 + (r / 100) as usize % (TWISTS.len() - 1)] }
    }

    /// Its name, and what it does.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Twist::Plain => ("QUIET", "NOTHING OUT OF THE ORDINARY"),
            Twist::Dark => ("DARK", "HARDLY ANY LIGHT, BUT FOES NOTICE YOU LATE"),
            Twist::Rich => ("RICH", "MORE COINS AND CHESTS, MORE ELITES ON GUARD"),
            Twist::Swarm => ("SWARM", "TWICE AS MANY FOES, EACH OF THEM WEAKER"),
            Twist::Volatile => ("VOLATILE", "KEGS, POWDER AND GAS ALL OVER THE PLACE"),
            Twist::Feather => ("FEATHER", "EVERYTHING FALLS SLOWLY, AND YOU JUMP HIGHER"),
            Twist::Proud => ("PROUD", "EVERY FOE IS AN ELITE. THERE IS A SECOND ARMORY"),
            Twist::Flood => ("FLOODED", "WATER COMES AND GOES. IT PUTS OUT WHAT BURNS"),
            Twist::Quake => ("TREMORS", "THE ROOF COMES DOWN NOW AND THEN, ON EVERYONE"),
        }
    }

    /// How fast things fall.
    pub fn falls(self) -> f32 {
        if self == Twist::Feather { 0.55 } else { 1.0 }
    }
    /// How many foes there are.
    pub fn crowd(self) -> f32 {
        if self == Twist::Swarm { 1.9 } else { 1.0 }
    }
    /// How much health foes have, and how hard they hit.
    pub fn foes(self) -> (f32, f32) {
        match self {
            Twist::Swarm => (0.55, 0.75),
            Twist::Proud => (0.8, 0.9),
            _ => (1.0, 1.0),
        }
    }
    /// How likely a great one and an elite are, in percent.
    pub fn odds(self, (great, elite): (f32, f32)) -> (f32, f32) {
        match self {
            Twist::Proud => (0.0, 100.0),
            Twist::Rich => (great, elite + 12.0),
            _ => (great, elite),
        }
    }
}
