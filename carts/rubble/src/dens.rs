//! The kinds of dungeon there are: three to a biome. Each has a name, a way of
//! joining its rooms, and rooms of its own beside those the whole biome has.
//! `rooms_deep.rs` and `rooms_far.rs` furnish those.

use crate::gen::*;

/// How a dungeon's rooms hang together.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shape {
    /// A maze, with a few loops and a few bigger rooms.
    Maze,
    /// Long halls side by side, some of them three rooms wide, and few ways
    /// from one storey to the next.
    Halls,
    /// Shafts as high as the whole layer.
    Towers,
    /// A great chamber in the middle, two rooms wide and high, with the rest
    /// around it.
    Hub,
    /// Small rooms with ways between nearly all of them.
    Warren,
}

impl Shape {
    /// Which ways the maze goes, by how often each is on the list.
    pub(crate) fn leanings(self) -> &'static [u8] {
        match self {
            Shape::Halls => &[LEFT, RIGHT, LEFT, RIGHT, LEFT, RIGHT, LEFT, RIGHT, UP, DOWN],
            Shape::Towers => &[LEFT, RIGHT, UP, DOWN, UP, DOWN, UP, DOWN],
            Shape::Warren => &[LEFT, RIGHT, UP, DOWN],
            _ => &[LEFT, RIGHT, LEFT, RIGHT, UP, DOWN],
        }
    }

    /// How likely two rooms that the maze left apart are joined after all, side
    /// by side and one above the other, in percent.
    pub(crate) fn loops(self) -> (u32, u32) {
        match self {
            Shape::Maze => (28, 14),
            Shape::Halls => (55, 8),
            Shape::Towers => (16, 40),
            Shape::Hub => (32, 20),
            Shape::Warren => (62, 34),
        }
    }

    /// How many bigger rooms there are, next to a maze, and how likely each is
    /// to go down rather than across, in percent.
    pub(crate) fn merges(self) -> (i32, u32) {
        match self {
            Shape::Maze => (0, 35),
            Shape::Halls => (1, 0),
            Shape::Towers => (1, 90),
            Shape::Hub => (-1, 35),
            Shape::Warren => (-1, 20),
        }
    }
}

#[derive(PartialEq, Debug)]
pub struct Den {
    pub name: &'static str,
    pub shape: Shape,
    /// The first layer it is met on. Whoever has just come down gets the plain
    /// one: bots died twice as often on the first layer without that.
    pub from: i32,
    /// Rooms of its own, and how common each is: between them they make up
    /// `OWN` percent of all.
    pub own: &'static [(Theme, u32)],
}

/// How much of a dungeon is rooms of its own, in percent, where it has any.
const OWN: u32 = 62;

const fn den(name: &'static str, shape: Shape, from: i32, own: &'static [(Theme, u32)]) -> Den {
    Den { name, shape, from, own }
}

/// Three to a biome, in the order of `BIOMES`. The first is the biome as such.
pub static DENS: [[Den; 3]; 9] = [
    [
        den("THE KEEP", Shape::Maze, 0, &[]),
        den("THE GAOL", Shape::Halls, 2, &[(Theme::Gaol, 9), (Theme::Barracks, 3), (Theme::Gallows, 2)]),
        den("THE HIGH TOWERS", Shape::Towers, 2, &[(Theme::Tower, 7), (Theme::Library, 3), (Theme::Hall, 3)]),
    ],
    [
        den("CAVERNS", Shape::Maze, 0, &[]),
        den("THE DEEP MINE", Shape::Halls, 2, &[(Theme::Seam, 8), (Theme::Mine, 5)]),
        den("CRYSTAL HOLLOWS", Shape::Hub, 2, &[(Theme::Geode, 8), (Theme::Cave, 3)]),
    ],
    [
        den("SUNKEN VAULTS", Shape::Maze, 0, &[]),
        den("THE AQUEDUCT", Shape::Halls, 2, &[(Theme::Aqueduct, 9), (Theme::Cistern, 3)]),
        den("THE DROWNED TEMPLE", Shape::Hub, 2, &[(Theme::Sanctum, 8), (Theme::Flooded, 3)]),
    ],
    [
        den("FOUNDRY", Shape::Maze, 0, &[]),
        // Powder and that much lava wait until one can take a knock.
        den("THE POWDER MILLS", Shape::Warren, 4, &[(Theme::Silo, 8), (Theme::Magazine, 4)]),
        den("THE CALDERA", Shape::Hub, 3, &[(Theme::Caldera, 8), (Theme::Forge, 3)]),
    ],
    [
        den("OSSUARY", Shape::Maze, 0, &[]),
        den("THE CATACOMBS", Shape::Warren, 2, &[(Theme::Niches, 9), (Theme::Crypt, 3)]),
        den("THE BONE CATHEDRAL", Shape::Hub, 2, &[(Theme::Nave, 8), (Theme::Crypt, 3)]),
    ],
    [
        den("GLACIAL HALLS", Shape::Maze, 0, &[]),
        den("THE CREVASSES", Shape::Towers, 2, &[(Theme::Crevasse, 8), (Theme::Glacier, 4)]),
        den("THE FROZEN COURT", Shape::Halls, 2, &[(Theme::Court, 9), (Theme::Glacier, 3)]),
    ],
    [
        den("FUNGAL DEEP", Shape::Maze, 0, &[]),
        den("THE ROOTWAYS", Shape::Towers, 2, &[(Theme::Roots, 8), (Theme::Fungus, 3)]),
        den("THE COMB", Shape::Warren, 2, &[(Theme::Comb, 9), (Theme::Nest, 3)]),
    ],
    [
        den("CLOCKWORKS", Shape::Maze, 0, &[]),
        den("THE GREAT CLOCK", Shape::Towers, 2, &[(Theme::Clock, 7), (Theme::Works, 4)]),
        den("THE ASSEMBLY", Shape::Halls, 2, &[(Theme::Assembly, 8), (Theme::Works, 3), (Theme::Dynamo, 2)]),
    ],
    [
        den("BURIED CITY", Shape::Maze, 0, &[]),
        den("THE PYRAMID", Shape::Hub, 2, &[(Theme::Pyramid, 7), (Theme::Tomb, 5)]),
        den("THE BURIED STREETS", Shape::Halls, 2, &[(Theme::Street, 9), (Theme::Colonnade, 3)]),
    ],
];

impl Den {
    /// Which of its biome's a layer is, by the seed that the layer is made from.
    pub fn of(seed: u32, biome: Biome, depth: i32) -> &'static Den {
        let all = &DENS[biome as usize];
        let n = all.iter().filter(|d| d.from <= depth).count();
        all.iter().filter(|d| d.from <= depth).nth((hash(biome as i32, depth, seed ^ 0xDE17) >> 7) as usize % n).unwrap()
    }

    /// A kind of room for it: `wide` ones fill several cells side by side.
    pub(crate) fn room(&self, r: &mut Rng, biome: Biome, depth: i32, wide: bool) -> Theme {
        let own = |t: &&(Theme, u32)| !wide || crate::rooms::is_wide(t.0);
        let all: u32 = self.own.iter().filter(own).map(|t| t.1).sum();
        if all == 0 || !r.chance(OWN) {
            return crate::rooms::common(r, biome, depth, wide);
        }
        let mut n = r.range(0, all as i32 - 1) as u32;
        for t in self.own.iter().filter(own) {
            if n < t.1 {
                return t.0;
            }
            n -= t.1;
        }
        unreachable!()
    }

    /// Its own kind of room that is more than one high, if it has one.
    pub(crate) fn tall(&self) -> Option<Theme> {
        self.own.iter().map(|t| t.0).find(|t| crate::rooms::is_tall(*t))
    }
}
