//! Where everything lies. The world is one picture: seven lands side by side on
//! top, and under each of them layer upon layer of rooms, for as long as anyone
//! goes on down. A land, or one layer under it, is a `Tract`. What joins one to
//! the next follows from the seed alone, so either side can be made without the
//! other being there.

use crate::gen::*;

/// Lands across, and the one a run begins in.
pub const LANDS: i32 = 7;
pub const HOME: i32 = 3;
/// Rooms across a tract, and rows of them on top, most of them sky.
pub const WIDE: i32 = 6;
pub const SKY: i32 = 5;
/// Where shafts between layers stand in their rooms: by one wall or the other,
/// clear of those between a layer's own rooms.
pub const GATES: [i32; 2] = [60, 196];
/// A shaft's half width.
pub const HALF: i32 = 20;
/// How far from the wall a fissure is, and its half width.
pub const RIFT: (i32, i32) = (34, 8);

/// A land (depth 0), or a layer under it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Tract {
    pub land: i32,
    pub depth: i32,
}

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

pub const ALL_LANDS: [Land; LANDS as usize] = [Land::Peaks, Land::Barrows, Land::Wood, Land::Vale, Land::Mire, Land::Dunes, Land::Cinders];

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

    /// What lies right under it, and what else is common further down.
    fn biomes(self) -> (Biome, Biome) {
        match self {
            Land::Peaks => (Biome::Glacial, Biome::Caverns),
            Land::Barrows => (Biome::Ossuary, Biome::Keep),
            Land::Wood => (Biome::Fungal, Biome::Caverns),
            Land::Vale => (Biome::Keep, Biome::Caverns),
            Land::Mire => (Biome::Sunken, Biome::Fungal),
            Land::Dunes => (Biome::Buried, Biome::Ossuary),
            Land::Cinders => (Biome::Foundry, Biome::Clockworks),
        }
    }
}

/// Rows of rooms in a tract.
pub fn rows(depth: i32) -> i32 {
    match depth {
        0 => SKY,
        1..=3 => 3,
        4..=LAST_FLOOR => 4,
        // Room for great halls: see `vast.rs`.
        _ => 5,
    }
}

/// The row of the world a depth starts at.
pub fn top(depth: i32) -> i32 {
    match depth {
        0 => 0,
        1..=4 => SKY + 3 * (depth - 1),
        5..=8 => SKY + 9 + 4 * (depth - 4),
        _ => SKY + 25 + 5 * (depth - 8),
    }
}

impl Tract {
    /// Where a run begins.
    pub const START: Tract = Tract { land: HOME, depth: 0 };

    pub fn new(land: i32, depth: i32) -> Option<Tract> {
        ((0..LANDS).contains(&land) && depth >= 0).then_some(Tract { land, depth })
    }

    /// Whose place this is, of the world's cells.
    pub fn at(x: i32, y: i32) -> Option<Tract> {
        let (land, row) = (x.div_euclid(WIDE * ROOM_W), y.div_euclid(ROOM_H));
        let depth = match row - SKY {
            r if r < 0 => 0,
            r if r < 9 => 1 + r / 3,
            r if r < 25 => 4 + (r - 9) / 4,
            r => 8 + (r - 25) / 5,
        };
        Tract::new(land, depth).filter(|_| row >= 0)
    }

    /// One further across, and one further down.
    pub fn beside(self, dx: i32, dy: i32) -> Option<Tract> {
        Tract::new(self.land + dx, self.depth + dy)
    }

    /// Its first room, counting rooms from the world's corner.
    pub fn corner(self) -> (i32, i32) {
        (self.land * WIDE, top(self.depth))
    }

    /// The cells it covers: x, y, width, height.
    pub fn bounds(self) -> (i32, i32, i32, i32) {
        let (x, y) = self.corner();
        (x * ROOM_W, y * ROOM_H, WIDE * ROOM_W, rows(self.depth) * ROOM_H)
    }

    /// How far a box is from it, along the axis where that is more.
    pub fn off(self, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 {
        let (x, y, w, h) = self.bounds();
        (x - x1).max(x0 - (x + w)).max(y - y1).max(y0 - (y + h)).max(0)
    }

    pub fn place(self) -> Land {
        ALL_LANDS[self.land as usize]
    }

    /// The seed that everything in it is made from.
    pub fn seed(self, seed: u32) -> u32 {
        hash(self.land + 1, self.depth + 1, seed ^ 0x7AC7)
    }

    fn roll(self, seed: u32, what: i32) -> i32 {
        (hash(self.land * 16 + what, self.depth, seed ^ 0xA71A5) >> 8 & 0xFFFF) as i32
    }

    /// What it is like. The first layer is of a piece with the land above it;
    /// further down anything may turn up, but not twice running.
    pub fn route(self, seed: u32) -> Route {
        let (own, other) = self.place().biomes();
        let at = |b: Biome| BIOMES.iter().position(|x| *x == b).unwrap();
        let mut biome = own;
        if self.depth > 1 {
            let r = self.roll(seed, 0);
            biome = match r % 100 {
                0..30 => own,
                30..55 => other,
                _ => BIOMES[(r / 100) as usize % BIOMES.len()],
            };
            if biome == (Tract { depth: self.depth - 1, ..self }).route(seed).biome {
                biome = BIOMES[(at(biome) + 1 + (r / 100) as usize % (BIOMES.len() - 1)) % BIOMES.len()];
            }
        }
        let r = self.roll(seed, 1);
        let plain = match self.depth {
            0 => 100,
            1 => if self.land == HOME { 100 } else { 60 },
            _ => 30,
        };
        let twist = if r % 100 < plain { Twist::Plain } else { TWISTS[1 + (r / 100) as usize % (TWISTS.len() - 1)] };
        Route { biome, twist }
    }

    /// Who bars its way down: never the same as next door, and there is only
    /// one throne.
    pub fn keeper(self, seed: u32) -> Option<Foe> {
        let throne = bosses_of(self.depth) == [Foe::King];
        if throne && self.land == HOME {
            return Some(Foe::King);
        }
        let v = if throne { bosses_of(LAST_FLOOR + 2) } else { bosses_of(self.depth) };
        if v.is_empty() || throne && self.depth % 2 == 0 {
            return None;
        }
        let i = self.roll(seed, 2) as usize;
        let beside = self.beside(-1, 0).and_then(|t| t.keeper(seed));
        [v[i % v.len()], v[(i + 1) % v.len()]].into_iter().find(|k| Some(*k) != beside)
    }

    /// The shaft down out of it.
    pub fn gate(self, seed: u32) -> Shaft {
        let r = self.roll(seed, 3);
        if self.depth == 0 {
            // Next to where a run begins, and never far in from either side.
            return Shaft { col: if self.land == HOME { 4 } else { 1 + r % 4 }, x: GATES[(r / 8 % 2) as usize] };
        }
        let from = (Tract { depth: self.depth - 1, ..self }).gate(seed).col;
        Shaft::away(from, self.keeper(seed).is_some(), r)
    }

    /// The column of its outermost room with a fissure in the floor, if it has
    /// one: a way down past whoever bars the other.
    pub fn rift(self, seed: u32) -> Option<i32> {
        rift(self.depth, self.keeper(seed), self.gate(seed).col, self.roll(seed, 4))
    }

    /// Where its floor has fallen into the layer below, if it has: never in the
    /// way of a shaft or a fissure, and never where a keeper would mind.
    pub fn sink(self, seed: u32) -> Option<Shaft> {
        let r = self.roll(seed, 6);
        if self.depth == 0 || self.keeper(seed).is_some() || r % 100 >= 75 {
            return None;
        }
        let at: Vec<i32> = (1..WIDE - 1).filter(|c| *c != self.gate(seed).col).collect();
        Some(Shaft { col: at[(r / 100) as usize % at.len()], x: 112 + r / 700 % 33 })
    }

    /// The row of the passage to the tract on its right, counted from the top
    /// of both. On top there are no walls between them.
    pub fn passage(self, seed: u32) -> Option<i32> {
        let r = self.roll(seed, 5);
        let to = self.beside(1, 0).filter(|_| self.depth > 0 && r % 100 < 78)?;
        // Out of the way of a hall two rooms high.
        let throne = [self, to].iter().any(|t| t.keeper(seed) == Some(Foe::King));
        Some(if rows(self.depth) < 4 || throne { 1 } else { 1 + r / 100 % 2 })
    }
}

/// Where a shaft is: a column of its tract, and how far into that room.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Shaft {
    pub col: i32,
    pub x: i32,
}

impl Shaft {
    /// Well away from the shaft that leads in, and with a keeper in a corner.
    fn away(from: i32, kept: bool, r: i32) -> Shaft {
        if kept {
            return if from < WIDE / 2 { Shaft { col: WIDE - 1, x: GATES[1] } } else { Shaft { col: 0, x: GATES[0] } };
        }
        let far: Vec<i32> = (0..WIDE).filter(|c| (c - from).abs() >= 2).collect();
        Shaft { col: far[r as usize % far.len()], x: GATES[(r / 8 % 2) as usize] }
    }
}

/// Where the fissure is, if there is one: as far from the shaft as it gets.
fn rift(depth: i32, keeper: Option<Foe>, gate: i32, r: i32) -> Option<i32> {
    let has = match keeper {
        _ if depth == 0 => false,
        None => true,
        Some(Foe::King) => false,
        Some(_) => depth > 1 && r % 100 < 35,
    };
    has.then_some(if gate < WIDE / 2 { WIDE - 1 } else { 0 })
}

/// How a tract hangs together with whatever is around it.
#[derive(Clone, Copy, Debug)]
pub struct Lay {
    /// Which it is, and whether it is a floor by itself, with nothing around it.
    pub tract: Tract,
    pub lone: bool,
    /// The seed of the whole world.
    pub world: u32,
    pub depth: i32,
    /// Its first room, counting from the world's corner, and its size in rooms.
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// The shaft that leads in from above, and the one that leads on down.
    pub from: Shaft,
    pub gate: Shaft,
    pub keeper: Option<Foe>,
    /// Columns with a fissure in the floor, and in the roof.
    pub rift: Option<i32>,
    pub crack: Option<i32>,
    /// Where the floor has fallen in, and where the roof has: a hole that
    /// anyone can see.
    pub sink: Option<Shaft>,
    pub cave_in: Option<Shaft>,
    /// Rows with a passage out on the left and on the right.
    pub left: Option<i32>,
    pub right: Option<i32>,
    /// The sides, as door bits, that nobody digs through: the world's ends, and
    /// what is beside and under a keeper.
    pub hard: u8,
}

impl Lay {
    pub fn of(seed: u32, t: Tract) -> Lay {
        let ((x, y), over) = (t.corner(), t.beside(0, -1));
        let end = |at: bool, sides: u8| if at { sides } else { 0 };
        let hard = end(t.land == 0, LEFT) | end(t.land == LANDS - 1, RIGHT) | end(t.keeper(seed).is_some(), LEFT | RIGHT | DOWN) | end(over.is_none_or(|o| o.keeper(seed).is_some()), UP);
        Lay {
            tract: t,
            lone: false,
            world: seed,
            depth: t.depth,
            x,
            y,
            w: WIDE,
            h: rows(t.depth),
            from: over.map_or(Shaft { col: 1, x: GATES[0] }, |o| o.gate(seed)),
            gate: t.gate(seed),
            keeper: t.keeper(seed),
            rift: t.rift(seed),
            crack: over.and_then(|o| o.rift(seed)),
            sink: t.sink(seed),
            cave_in: over.and_then(|o| o.sink(seed)),
            left: t.beside(-1, 0).and_then(|l| l.passage(seed)),
            right: t.passage(seed),
            hard,
        }
    }

    /// A floor by itself: nothing leads in, and the way down ends in rock.
    pub fn lone(seed: u32, depth: i32) -> Lay {
        let r = (hash(depth, 5, seed ^ 0x10E) >> 8 & 0xFFFF) as i32;
        let keeper = boss_of(depth, seed);
        let from = Shaft { col: r / 16 % WIDE, x: GATES[0] };
        let gate = Shaft::away(from.col, keeper.is_some(), r / 3);
        Lay { tract: Tract { land: HOME, depth }, lone: true, world: seed, depth, x: 0, y: 0, w: WIDE, h: rows(depth.max(1)), from, gate, keeper, rift: rift(depth, keeper, gate.col, r / 7), crack: None, sink: None, cave_in: None, left: None, right: None, hard: LEFT | RIGHT | UP | DOWN }
    }
}
