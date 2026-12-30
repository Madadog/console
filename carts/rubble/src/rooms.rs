//! What is in the rooms: every theme with its layouts, and the bosses' halls.
//! A room should be a toy: something in it falls, burns, floods or rolls.

use crate::cells::*;
use crate::atlas::*;
use crate::gen::*;
use crate::ops::*;
use Op::*;

/// How likely each kind of room is in each biome, in the order of `BIOMES`,
/// and whether it can fill two cells side by side.
const COMMON: [(Theme, [u32; 9], bool); 24] = [
    //                keep cave sunk fire bone ice fungal clock buried
    (Theme::Hall,     [9, 0, 2, 3, 2, 3, 0, 4, 0], true),
    (Theme::Cave,     [0, 7, 2, 0, 0, 3, 3, 0, 2], true),
    (Theme::Dunes,    [3, 2, 0, 2, 2, 2, 0, 0, 6], false),
    (Theme::Flooded,  [3, 1, 8, 0, 0, 0, 2, 0, 0], true),
    (Theme::Forge,    [0, 0, 0, 9, 0, 0, 0, 1, 0], true),
    (Theme::Crypt,    [3, 0, 2, 0, 9, 0, 0, 0, 4], true),
    (Theme::Library,  [4, 0, 1, 0, 4, 0, 0, 1, 2], false),
    (Theme::Gallows,  [5, 0, 3, 3, 3, 2, 0, 4, 0], false),
    (Theme::Cistern,  [1, 0, 7, 1, 0, 1, 1, 1, 0], false),
    (Theme::Magazine, [1, 1, 0, 6, 0, 0, 0, 1, 0], false),
    (Theme::Fungus,   [0, 1, 0, 0, 0, 0, 9, 0, 0], true),
    (Theme::Glacier,  [0, 0, 0, 0, 0, 10, 0, 0, 0], true),
    (Theme::Mine,     [0, 6, 0, 2, 0, 1, 0, 0, 0], true),
    (Theme::Nest,     [0, 4, 1, 0, 3, 0, 3, 0, 1], false),
    (Theme::Quarry,   [1, 4, 0, 2, 2, 3, 0, 0, 2], false),
    (Theme::Bog,      [0, 0, 1, 0, 0, 0, 6, 0, 0], false),
    (Theme::Barracks, [5, 0, 1, 2, 2, 1, 0, 2, 1], false),
    (Theme::Chasm,    [0, 0, 0, 0, 0, 0, 0, 0, 0], false),
    (Theme::Works,    [0, 0, 0, 1, 0, 0, 0, 9, 0], true),
    (Theme::Boiler,   [0, 0, 0, 1, 0, 0, 0, 7, 0], false),
    (Theme::Dynamo,   [0, 0, 0, 0, 0, 0, 0, 6, 0], false),
    (Theme::Tomb,     [0, 0, 0, 0, 1, 0, 0, 0, 8], true),
    (Theme::Sinkhole, [0, 0, 0, 0, 0, 0, 0, 0, 7], true),
    (Theme::Colonnade,[0, 0, 0, 0, 0, 0, 0, 0, 6], false),
];

pub(crate) fn common(r: &mut Rng, b: Biome, depth: i32, wide: bool) -> Theme {
    let weight = |t: &(Theme, [u32; 9], bool)| {
        // Powder waits a floor.
        if wide && !t.2 || t.0 == Theme::Magazine && depth < 2 { 0 } else { t.1[b as usize] }
    };
    let all: u32 = COMMON.iter().map(weight).sum();
    let mut n = r.range(0, all as i32 - 1) as u32;
    for t in &COMMON {
        if n < weight(t) {
            return t.0;
        }
        n -= weight(t);
    }
    Theme::Hall
}

/// Whether a room of this kind may be several cells high, with a ladder down
/// the middle of each column.
pub(crate) fn is_tall(t: Theme) -> bool {
    matches!(t, Theme::Chasm | Theme::Tower | Theme::Geode | Theme::Sanctum | Theme::Caldera | Theme::Nave | Theme::Crevasse | Theme::Roots | Theme::Clock | Theme::Pyramid)
}

/// Whether it can fill cells side by side.
pub(crate) fn is_wide(t: Theme) -> bool {
    COMMON.iter().find(|c| c.0 == t).map_or(!matches!(t, Theme::Silo | Theme::Rare), |c| c.2)
}

/// How many layouts a theme has.
pub fn styles(t: Theme) -> i32 {
    match t {
        Theme::Hall | Theme::Cave | Theme::Forge => 4,
        Theme::Start => 1,
        Theme::Rare => crate::rares::RARES.len() as i32,
        _ if is_tall(t) => 2,
        Theme::Gaol | Theme::Seam | Theme::Aqueduct | Theme::Silo | Theme::Niches | Theme::Court | Theme::Comb | Theme::Assembly | Theme::Street => 2,
        Theme::Trial | Theme::Shop | Theme::Armory | Theme::Shrine | Theme::Quarry | Theme::Bog | Theme::Barracks | Theme::Library | Theme::Gallows => 2,
        _ => 3,
    }
}

/// What a biome builds with.
pub(crate) struct Look {
    /// Walls of built rooms, and what has got into them, in percent.
    pub wall: Mat,
    pub stain: (Mat, u8),
    /// What lies on the floor of caves.
    pub skin: Mat,
    /// Pillars, slabs and basins.
    pub slab: Mat,
    /// Loose stuff that piles up.
    pub dust: Mat,
}

pub(crate) fn look(b: Biome) -> Look {
    let (wall, stain, skin, slab, dust) = match b {
        Biome::Keep => (BRICK, (STONE, 14), MOSS, STONE, SAND),
        Biome::Caverns => (BRICK, (ROCK, 45), MOSS, STONE, SAND),
        Biome::Sunken => (STONE, (MOSS, 32), MOSS, STONE, SAND),
        Biome::Foundry => (BRICK, (IRON, 26), STONE, IRON, ASH),
        Biome::Ossuary => (STONE, (BONE, 28), BONE, STONE, ASH),
        Biome::Glacial => (BRICK, (ICE, 48), ICE, STONE, SNOW),
        Biome::Fungal => (BRICK, (MOSS, 48), FUNGUS, STONE, SAND),
        Biome::Clockworks => (BRICK, (BRASS, 22), IRON, BRASS, ASH),
        Biome::Buried => (SANDSTONE, (CLAY, 16), SANDSTONE, SANDSTONE, SAND),
    };
    Look { wall, stain, skin, slab, dust }
}

/// A room being furnished: one cell of the floor, or several merged ones.
/// Positions are from the top left corner of the first.
pub(crate) struct Draft<'a> {
    pub(crate) r: &'a mut Rng,
    pub(crate) rooms: &'a mut [Room],
    pub(crate) cells: &'a [usize],
    pub(crate) ops: Vec<Op>,
    pub(crate) things: Vec<(Thing, i32, i32)>,
    pub(crate) theme: Theme,
    pub(crate) style: i32,
    pub(crate) route: Route,
    pub(crate) lay: &'a Lay,
    /// Cells across and down.
    pub(crate) size: (i32, i32),
    /// The level of the lowest floor.
    pub(crate) floor: i32,
    pub(crate) pits: bool,
    pub(crate) laden: bool,
}

pub(crate) type Span = (i32, i32);

impl<'a> Draft<'a> {
    pub(crate) fn new(r: &'a mut Rng, rooms: &'a mut [Room], cells: &'a [usize], route: Route, lay: &'a Lay) -> Draft<'a> {
        let (a, b) = (&rooms[cells[0]], &rooms[*cells.last().unwrap()]);
        let size = (b.x - a.x + 1, b.y - a.y + 1);
        let theme = a.theme;
        let style = if theme == Theme::Rare { a.style } else { r.range(0, styles(theme) - 1) };
        Draft { r, rooms, cells, ops: Vec::new(), things: Vec::new(), theme, style, route, lay, size, floor: (size.1 - 1) * ROOM_H + FLOOR, pits: false, laden: false }
    }

    // ------------------------------------------------------------- the shell

    pub(crate) fn at(&self, cx: i32, cy: i32) -> &Room {
        &self.rooms[self.cells[(cy * self.size.0 + cx) as usize]]
    }

    /// Whether the outermost cell on this side has a door (or a thin wall).
    pub(crate) fn way(&self, side: u8) -> bool {
        self.at(if side == LEFT { 0 } else { self.size.0 - 1 }, self.size.1 - 1).ways & side != 0
    }

    pub(crate) fn biome(&self) -> Biome {
        self.route.biome
    }

    /// Whether this room is dug out rather than built.
    pub(crate) fn is_cave(&mut self) -> bool {
        match self.theme {
            Theme::Cave | Theme::Mine | Theme::Nest | Theme::Fungus | Theme::Glacier | Theme::Quarry | Theme::Bog | Theme::Sinkhole => true,
            Theme::Seam | Theme::Geode | Theme::Caldera | Theme::Crevasse | Theme::Roots | Theme::Comb => true,
            Theme::Rare => crate::rares::RARES[self.style as usize].is_cave(),
            Theme::Dunes => self.biome() != Biome::Keep || self.r.chance(50),
            Theme::Flooded => self.biome() != Biome::Keep && self.r.chance(50),
            Theme::Chasm | Theme::Vast => !matches!(self.biome(), Biome::Keep | Biome::Foundry | Biome::Clockworks),
            Theme::Arena | Theme::Exit | Theme::Start => false,
            _ => false,
        }
    }

    /// Hollows out every cell.
    fn shell(&mut self) {
        let l = look(self.biome());
        let cave = self.is_cave();
        let seed = self.r.next();
        // Smoother where things stand low over the floor.
        let rough = match self.theme {
            Theme::Fungus | Theme::Mine | Theme::Bog | Theme::Seam | Theme::Roots | Theme::Comb | Theme::Rare => 8,
            Theme::Quarry | Theme::Flooded => 13,
            _ => 22,
        };
        for cy in 0..self.size.1 {
            for cx in 0..self.size.0 {
                let (x, y, open) = (cx * ROOM_W, cy * ROOM_H, self.at(cx, cy).open);
                if cave {
                    self.ops.push(Cave(Hollow { x, y, seed, skin: l.skin, rough, open }));
                } else {
                    let left = if open & LEFT != 0 { 0 } else { WALL };
                    let right = if open & RIGHT != 0 { ROOM_W } else { ROOM_W - WALL };
                    let top = if open & UP != 0 { 0 } else { CEIL };
                    let bottom = if open & DOWN != 0 { ROOM_H } else { FLOOR };
                    // A lining, seven thick, and the room inside it.
                    let t = |side: u8| if open & side != 0 { 0 } else { 7 };
                    self.ops.push(Rect(x + left - t(LEFT), y + top - t(UP), right - left + t(LEFT) + t(RIGHT), bottom - top + t(UP) + t(DOWN), l.wall));
                    self.ops.push(Rect(x + left, y + top, right - left, bottom - top, EMPTY));
                }
            }
        }
        // Iron plates on a foundry's floor, slabs on a sunken one's.
        if !cave && self.biome() == Biome::Foundry {
            self.ops.push(Rect(WALL, self.floor, self.size.0 * ROOM_W - 2 * WALL, 3, IRON));
        }
        if let Some(m) = match self.biome() {
            _ if !cave => None,
            Biome::Caverns => Some((ORE, 3)),
            Biome::Glacial => Some((ICE, 38)),
            Biome::Fungal => Some((MOSS, 50)),
            Biome::Foundry => Some((OBSIDIAN, 45)),
            Biome::Ossuary => Some((BONE, 24)),
            _ => None,
        } {
            let seed = self.r.next();
            self.ops.push(Patch(0, 0, self.size.0 * ROOM_W, self.size.1 * ROOM_H, ROCK, m.0, m.1, 13, seed));
        }
    }

    // -------------------------------------------------------- where there is room

    /// Clear stretches of the lowest floor: two to a cell, either side of
    /// the shaft.
    pub(crate) fn halves(&self) -> Vec<Span> {
        let mut v = Vec::new();
        for cx in 0..self.size.0 {
            let c = self.at(cx, self.size.1 - 1);
            let x = cx * ROOM_W;
            let edge = |d: u8| if c.closet & d != 0 { 66 } else if c.open & d != 0 { 4 } else { 18 };
            v.push((x + edge(LEFT), x + 100));
            v.push((x + 156, x + ROOM_W - edge(RIGHT)));
        }
        v
    }

    /// The same, clear of doors up high: for things that hang.
    pub(crate) fn tops(&self) -> Vec<Span> {
        let mut v = self.halves();
        for (i, s) in v.iter_mut().enumerate() {
            let c = self.at(i as i32 / 2, self.size.1 - 1);
            if i % 2 == 0 && c.high & LEFT != 0 {
                s.0 = s.0.max(i as i32 / 2 * ROOM_W + 58);
            } else if i % 2 == 1 && c.high & RIGHT != 0 {
                s.1 = s.1.min((i as i32 / 2 + 1) * ROOM_W - 58);
            }
        }
        v
    }

    /// One long stretch of floor with no shaft in it, if there is one.
    pub(crate) fn wide(&self) -> Option<Span> {
        let halves = self.halves();
        let mut best = (0, 0);
        let mut from = halves[0].0;
        for cx in 0..self.size.0 {
            let shaft = self.at(cx, self.size.1 - 1).doors & (UP | DOWN) != 0;
            let (a, b) = (halves[cx as usize * 2], halves[cx as usize * 2 + 1]);
            let end = if shaft { a.1 } else { b.1 };
            if end - from > best.1 - best.0 {
                best = (from, end);
            }
            if shaft {
                from = b.0;
                if b.1 - from > best.1 - best.0 {
                    best = (from, b.1);
                }
            }
        }
        (best.1 - best.0 >= 180).then_some(best)
    }

    // --------------------------------------------------------------- its parts

    pub(crate) fn put(&mut self, t: Thing, x: i32, y: i32) {
        self.things.push((t, x, y));
    }

    pub(crate) fn prop(&mut self, p: Prop, x: i32, y: i32) {
        self.put(Thing::Prop(p), x, y);
    }

    pub(crate) fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, m: Mat) {
        self.ops.push(Rect(x, y, w, h, m));
    }

    pub(crate) fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, m: Mat) {
        self.ops.push(Fill(x, y, w, h, m));
    }

    /// Something on a chain from the ceiling. It is cut to fit later on.
    pub(crate) fn hang(&mut self, x: i32, len: i32, load: Load) {
        self.put(Thing::Chain(len, load), x, CEIL);
    }

    pub(crate) fn weight(&mut self, x: i32) {
        let len = self.r.range(20, 48);
        let m = if self.biome() == Biome::Glacial { ICE } else { STONE };
        self.hang(x, len, Load::Block(20, 14, m));
    }

    pub(crate) fn lamp(&mut self, x: i32) {
        let len = self.r.range(26, 50);
        self.hang(x, len, Load::Prop(Prop::Brazier));
    }

    pub(crate) fn rope(&mut self, x: i32) {
        self.hang(x, 999, Load::Bare);
    }

    /// A wooden platform on posts.
    pub(crate) fn gallery(&mut self, x: i32, w: i32, y: i32) {
        self.fill(x, y, w, 4, BEAM);
        let posts = if w > 80 { 4 } else { self.r.range(2, 3) };
        for i in 0..posts {
            self.fill(x + 4 + i * (w - 11) / (posts - 1), y, 3, self.floor - y, BEAM);
        }
    }

    /// A platform on rods from the ceiling.
    pub(crate) fn slung(&mut self, x: i32, w: i32, y: i32, m: Mat) {
        self.fill(x, y, w, 4, deck(m));
        for x in [x + 3, x + w - 6] {
            self.fill(x, CEIL - 2, 3, y - CEIL + 2, BEAM);
        }
    }

    /// A shelf in the wall on one side of a cell, tapering to nothing.
    pub(crate) fn shelf(&mut self, x: i32, w: i32, y: i32, m: Mat) {
        let m = deck(m);
        self.fill(x, y, w, 5, m);
        self.fill(x + 2, y + 5, w - 4, 2, m);
    }

    /// Whether a place is by an open side between two merged cells, with no
    /// wall to lean on.
    pub(crate) fn inner(&self, x: i32) -> bool {
        (1..self.size.0).any(|cx| (x - cx * ROOM_W).abs() < 40)
    }

    /// A shelf on a wall, or on rods where there is none.
    pub(crate) fn ledge(&mut self, x: i32, w: i32, y: i32, m: Mat) {
        if self.inner(x) || self.inner(x + w) {
            self.slung(x, w, y, m);
        } else {
            self.shelf(x, w, y, m);
        }
    }

    /// Whether an open flame hangs or stands near `x`.
    pub(crate) fn lit(&self, x: i32, far: i32) -> bool {
        self.things.iter().any(|t| matches!(t.0, Thing::Prop(Prop::Brazier) | Thing::Chain(_, Load::Prop(Prop::Brazier))) && (t.1 - x).abs() < far)
    }

    /// A bin on the ceiling, held shut by a board.
    pub(crate) fn hopper(&mut self, x: i32, w: i32, h: i32, m: Mat, plug: Mat) {
        self.laden = true;
        let wall = if m == LAVA { OBSIDIAN } else { look(self.biome()).slab };
        self.rect(x, 6, w, h, wall);
        self.rect(x + 4, 14, w - 8, h - 8, m);
        self.rect(x + 4, 3 + h, w - 8, 3, plug);
    }

    /// A basin in the floor.
    pub(crate) fn pool(&mut self, x: i32, w: i32, deep: i32, m: Mat) {
        if w < 20 {
            return;
        }
        self.pits = true;
        let wall = if m == LAVA { OBSIDIAN } else if m == ACID { GRATE } else { STONE };
        let y = self.floor;
        // Level ground around it, so that one can get out.
        self.rect(x - 14, y - 30, w + 28, 30, EMPTY);
        self.rect(x - 4, y, w + 8, deep + 5, wall);
        self.rect(x, y, w, deep, EMPTY);
        self.rect(x, y + 4, w, deep - 4, m);
        if m == WATER && self.biome() == Biome::Glacial {
            // Frozen over.
            self.rect(x, y, w, 4, ICE);
        }
    }

    /// What pools are full of here.
    pub(crate) fn liquid(&self) -> Mat {
        match self.biome() {
            Biome::Foundry => OIL,
            _ => WATER,
        }
    }

    /// Kegs under a board floor.
    pub(crate) fn mined(&mut self, x: i32, w: i32) {
        self.pits = true;
        let y = self.floor;
        self.rect(x, y, w, 18, EMPTY);
        self.rect(x - 3, y, w + 6, 3, BEAM);
        self.prop(Prop::Keg, x + 9, y + 18);
        if w > 34 {
            self.prop(Prop::Keg, x + w - 9, y + 18);
        }
    }

    /// A shelf of boulders with a gate. `x` is at the wall; `d` points away.
    pub(crate) fn chute(&mut self, x: i32, d: i32, y: i32) {
        let from = |a: i32, w: i32| if d > 0 { x + a } else { x - a - w };
        let l = look(self.biome());
        self.rect(from(-4, 56), y, 56, 6, l.slab);
        // It slopes down to the gate.
        self.ops.push(Slope(from(0, 48), y, 48, -14 * d, l.slab));
        self.rect(from(48, 4), y - 26, 4, 26, WOOD);
        self.prop(Prop::Boulder, x + d * 16, y - 12);
        self.prop(Prop::Boulder, x + d * 36, y - 6);
    }

    /// A raised tank against a wall, with a board for a gate.
    pub(crate) fn tank(&mut self, x: i32, d: i32, w: i32, y: i32, m: Mat) {
        let from = |a: i32, w: i32| if d > 0 { x + a } else { x - a - w };
        let gate = if m == LAVA { CLAY } else { WOOD };
        let wall = if m == LAVA { OBSIDIAN } else { look(self.biome()).slab };
        self.rect(from(-4, w + 8), y, w + 8, 6, wall);
        self.rect(from(-4, 4), y - 34, 4, 34, wall);
        if self.inner(x) {
            for a in [2, w - 5] {
                self.fill(from(a, 3), y + 6, 3, self.floor - y - 6, BEAM);
            }
        }
        self.rect(from(w, 4), y - 34, 4, 34, gate);
        self.fill(from(0, w), y - 28, w, 28, m);
    }

    /// A board across a stump, with a keg on the low end.
    pub(crate) fn seesaw(&mut self, x: i32) {
        let y = self.floor;
        self.ops.push(Spike(x, y, 7, -16, STONE));
        self.rect(x - 2, y - 13, 5, 13, STONE);
        self.prop(Prop::Plank, x, y - 13);
        self.prop(Prop::Keg, x + 23, y - 17);
    }

    /// A mushroom to stand on.
    pub(crate) fn toadstool(&mut self, x: i32, tall: i32, hw: i32) {
        let y = self.floor + 4;
        self.fill(x - 2, y - tall - 4, 4, tall + 4, BEAM);
        self.ops.push(Heap(x, y - tall, hw, 10, FUNGUS));
    }

    pub(crate) fn vines(&mut self, (a, b): Span, n: i32) {
        for _ in 0..n {
            let (x, len) = (self.r.range(a, b - 2), self.r.range(40, 100));
            if self.lit(x, 24) {
                continue;
            }
            self.fill(x, CEIL - 2, 2, len, VINE);
        }
    }

    pub(crate) fn heap(&mut self, x: i32, hw: i32, h: i32, m: Mat) {
        self.ops.push(Heap(x, self.floor, hw, h, m));
    }

    // ------------------------------------------------------------- furnishing

    pub(crate) fn furnish(mut self) {
        self.shell();
        let halves = self.halves();
        let tops = self.tops();
        let k = self.style;
        match self.theme {
            Theme::Start => self.start(),
            Theme::Hall => self.hall(k, &halves, &tops),
            Theme::Cave => self.cave(k, &halves, &tops),
            Theme::Dunes => self.dunes(k, &halves, &tops),
            Theme::Flooded => self.flooded(k, &halves, &tops),
            Theme::Forge => self.forge(k, &halves, &tops),
            Theme::Crypt => self.crypt(k, &halves, &tops),
            Theme::Vault => self.vault(k, &halves),
            Theme::Exit | Theme::Arena => {
                if self.cells.len() > 1 {
                    self.arena();
                } else {
                    self.way_out(k);
                }
            }
            Theme::Armory => self.armory(k),
            Theme::Shrine => self.shrine(k),
            Theme::Shop => self.shop(k),
            Theme::Library => self.library(k, &halves, &tops),
            Theme::Chasm => self.chasm(k),
            Theme::Gallows => self.gallows(k, &halves, &tops),
            Theme::Cistern => self.cistern(k, &halves, &tops),
            Theme::Magazine => self.magazine(k, &halves, &tops),
            Theme::Fungus => self.fungus(k, &halves, &tops),
            Theme::Glacier => self.glacier(k, &halves, &tops),
            Theme::Mine => self.mine(k, &halves, &tops),
            Theme::Nest => self.nest(k, &halves, &tops),
            Theme::Quarry => self.quarry(k, &halves, &tops),
            Theme::Bog => self.bog(k, &halves, &tops),
            Theme::Barracks => self.barracks(k, &halves, &tops),
            Theme::Works => self.works(k, &halves, &tops),
            Theme::Boiler => self.boiler(k, &halves, &tops),
            Theme::Dynamo => self.dynamo(k, &halves, &tops),
            Theme::Tomb => self.tomb(k, &halves, &tops),
            Theme::Sinkhole => self.sinkhole(k, &halves, &tops),
            Theme::Colonnade => self.colonnade(k, &halves, &tops),
            Theme::Gaol => self.gaol(k, &halves, &tops),
            Theme::Tower => self.tower(k, &halves, &tops),
            Theme::Seam => self.seam(k, &halves, &tops),
            Theme::Geode => self.geode(k, &halves, &tops),
            Theme::Aqueduct => self.aqueduct(k, &halves, &tops),
            Theme::Sanctum => self.sanctum(k, &halves, &tops),
            Theme::Silo => self.silo(k, &halves, &tops),
            Theme::Caldera => self.caldera(k, &halves, &tops),
            Theme::Niches => self.niches(k, &halves, &tops),
            Theme::Nave => self.cathedral(k, &halves, &tops),
            Theme::Crevasse => self.crevasse(k, &halves, &tops),
            Theme::Court => self.court(k, &halves, &tops),
            Theme::Roots => self.roots(k, &halves, &tops),
            Theme::Comb => self.comb(k, &halves, &tops),
            Theme::Clock => self.clock(k, &halves, &tops),
            Theme::Assembly => self.assembly(k, &halves, &tops),
            Theme::Pyramid => self.pyramid(k, &halves, &tops),
            Theme::Street => self.street(k, &halves, &tops),
            Theme::Rare => self.rare(),
            Theme::Trial => self.trial(k, &halves),
            Theme::Vast => self.vast(),
            // Nothing here is built.
            Theme::Open => {}
        }
        self.dress(&halves, &tops);
        self.finish();
    }

    /// What the biome and the twist add to any room.
    fn dress(&mut self, halves: &[Span], tops: &[Span]) {
        if matches!(self.theme, Theme::Start | Theme::Rare) {
            return;
        }
        let (biome, twist) = (self.biome(), self.route.twist);
        let calm = matches!(self.theme, Theme::Shop | Theme::Shrine | Theme::Armory);
        let side = |d: &mut Self, v: &[Span]| v[d.r.range(0, v.len() as i32 - 1) as usize];
        match biome {
            Biome::Fungal => {
                self.vines((tops[0].0, tops[tops.len() - 1].1), 3 * self.size.0);
                if !calm && self.r.chance(35) {
                    let s = side(self, halves);
                    let x = self.r.range(s.0 + 8, s.1 - 8);
                    self.prop(Prop::Puffball, x, self.floor);
                }
            }
            Biome::Sunken if self.r.chance(40) => self.vines((tops[0].0, tops[0].1), 2),
            Biome::Glacial => {
                for _ in 0..3 * self.size.0 {
                    let s = side(self, tops);
                    let (x, len) = (self.r.range(s.0 + 4, s.1 - 4), self.r.range(10, 26));
                    self.ops.push(Spike(x, CEIL - 1, 3, len, ICE));
                }
                if self.r.chance(50) {
                    let s = side(self, halves);
                    self.heap((s.0 + s.1) / 2, 26, 9, SNOW);
                }
            }
            Biome::Ossuary if !calm => {
                let s = side(self, halves);
                let x = self.r.range(s.0 + 14, s.1 - 14);
                self.heap(x, 13, 6, BONE);
            }
            Biome::Buried if !calm => self.sand_in(halves, tops),
            Biome::Caverns if !calm && self.r.chance(30) => {
                let s = side(self, tops);
                self.ops.push(Web(s.0 + 4, CEIL + 6, 24));
            }
            Biome::Clockworks if !calm => self.fit_out(halves),
            _ => {}
        }
        if calm {
            return;
        }
        if twist == Twist::Volatile {
            for s in halves {
                let x = self.r.range(s.0 + 10, s.1 - 10);
                match self.r.range(0, 3) {
                    0 | 1 => self.prop(Prop::Keg, x, self.floor),
                    2 => self.heap(x, 15, 5, NITRE),
                    _ if self.lit((s.0 + s.1) / 2, 70) => self.prop(Prop::Keg, x, self.floor),
                    _ => self.fill(s.0 + 8, CEIL - 2, s.1 - s.0 - 16, 14, METHANE),
                }
            }
        }
        if twist == Twist::Rich {
            let s = side(self, halves);
            let x = self.r.range(s.0 + 10, s.1 - 10);
            match self.r.range(0, 3) {
                0 => self.prop(Prop::Chest, x, self.floor),
                1 | 2 => self.heap(x, 9, 4, COIN),
                _ => self.prop(Prop::Urn, x, self.floor),
            }
        }
    }

    /// Hands the strokes and things out to the cells, and cuts the doors.
    fn finish(self) {
        let first = (self.rooms[self.cells[0]].x, self.rooms[self.cells[0]].y);
        let Draft { r, rooms, cells, ops, things, theme, style, route, pits, laden, .. } = self;
        let l = look(route.biome);
        let seed = r.next();
        for &i in cells {
            let room = &mut rooms[i];
            let (ox, oy) = ((room.x - first.0) * ROOM_W, (room.y - first.1) * ROOM_H);
            (room.style, room.pits, room.laden) = (style, pits, laden);
            for op in &ops {
                let op = op.clone().shift(-ox, -oy);
                let (x, y, w, h) = op.bounds();
                if x < ROOM_W && y < ROOM_H && x + w > 0 && y + h > 0 {
                    room.ops.push(op);
                }
            }
            room.ops.push(Patch(0, 0, ROOM_W, ROOM_H, l.wall, l.stain.0, l.stain.1, 15, seed));
            for &(t, x, y) in &things {
                if (x - ox).div_euclid(ROOM_W) == 0 && (y - oy).div_euclid(ROOM_H) == 0 {
                    room.put(t, x - ox, y - oy);
                }
            }
            // Doors last, so nothing blocks them.
            let (doors, open) = (room.doors & !room.open, room.open);
            if doors & LEFT != 0 {
                room.ops.push(Rect(0, DOOR_TOP - 4, WALL + 2, 4, STONE));
                room.ops.push(Rect(0, DOOR_TOP, WALL + 4, FLOOR - DOOR_TOP, EMPTY));
            }
            if doors & RIGHT != 0 {
                room.ops.push(Rect(ROOM_W - WALL - 2, DOOR_TOP - 4, WALL + 2, 4, STONE));
                room.ops.push(Rect(ROOM_W - WALL - 4, DOOR_TOP, WALL + 4, FLOOR - DOOR_TOP, EMPTY));
            }
            // Ladders of grating in the shafts, on rails.
            let (sx, sw) = (SHAFT.0, SHAFT.1 - SHAFT.0);
            if doors & UP != 0 || (open & UP != 0 && is_tall(theme)) {
                room.ops.push(Rect(sx, 0, sw, CEIL + 34, EMPTY));
                for x in [sx + 4, SHAFT.1 - 6] {
                    room.ops.push(Fill(x, 0, 2, FLOOR, GRATE));
                }
                for k in 0..6 {
                    room.ops.push(Rect(sx + 4, 16 + k * 24, sw - 8, 3, GRATE));
                }
            }
            if doors & DOWN != 0 || (open & DOWN != 0 && is_tall(theme)) {
                room.ops.push(Rect(sx, FLOOR, sw, ROOM_H - FLOOR, EMPTY));
                for x in [sx + 4, SHAFT.1 - 6] {
                    room.ops.push(Rect(x, FLOOR, 2, ROOM_H - FLOOR, GRATE));
                }
                room.ops.push(Rect(sx, FLOOR, sw, 3, GRATE));
                room.ops.push(Rect(sx + 4, FLOOR + 24, sw - 8, 3, GRATE));
            }
            if theme != Theme::Start && open & DOWN == 0 && route.biome != Biome::Sunken || r.chance(60) {
                for (a, b) in [(26, 50), (206, 230)] {
                    room.put(Thing::Torch, r.range(a, b), r.range(94, 108));
                }
            }
        }
    }

    // ------------------------------------------------------------- the layouts

    fn start(&mut self) {
        // The way in is by the left wall, or all of it the other way round.
        let (y, flip) = (self.floor, self.lay.from.x > ROOM_W / 2);
        let fx = |x: i32| if flip { ROOM_W - x } else { x };
        self.put(Thing::Torch, fx(26), 104);
        self.put(Thing::Site(SiteKind::Waystone), fx(94), y);
        self.prop(Prop::Crate, fx(164), y);
        self.prop(Prop::Crate, fx(166), y - 16);
        self.prop(Prop::Urn, fx(200), y);
        self.gallery(if flip { ROOM_W - 222 } else { 162 }, 60, 122);
    }

    fn hall(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        match (k, self.wide()) {
            (1, _) => {
                // Lamps over straw, between hanging pillars.
                for (h, t) in halves.iter().zip(tops) {
                    let (x, w) = ((t.0 + t.1) / 2, h.1 - h.0);
                    let slab = look(self.biome()).slab;
                    for px in [t.0 + 6, t.1 - 14] {
                        self.rect(px, CEIL - 4, 8, 34, slab);
                        self.rect(px - 3, CEIL + 30, 14, 4, slab);
                    }
                    self.lamp(x);
                    self.heap(x, 22, 9, SPLINT);
                    if w > 60 {
                        let p = if self.r.chance(50) { Prop::Barrel } else { Prop::Crate };
                        self.prop(p, h.0 + 16, y0);
                    }
                }
            }
            (2, Some((a, b))) => {
                // A long loft with a second storey, weights over the lot.
                let y = self.r.range(119, 124);
                self.gallery(a + 24, b - a - 48, y);
                let (c, w) = ((a + b) / 2, (b - a) / 3);
                self.fill(c - w / 2, y - 38, w, 4, BEAM);
                for x in [c - w / 2 + 3, c + w / 2 - 6] {
                    self.fill(x, y - 38, 3, 38, BEAM);
                }
                self.prop(Prop::Crate, c - 10, y - 38);
                self.prop(Prop::Barrel, a + 44, y);
                self.prop(Prop::Urn, b - 40, y);
                self.weight(a + 16);
                self.weight(b - 14);
            }
            (3, _) => {
                // Fallen in: rubble, and what is left of the upper floor.
                let slab = look(self.biome()).slab;
                for (i, h) in halves.iter().enumerate() {
                    let m = (h.0 + h.1) / 2;
                    if i % 2 == 0 {
                        self.heap(m, 34, 22, GRAVEL);
                        self.prop(Prop::Boulder, m + 4, y0 - 24);
                    } else {
                        self.ledge(h.1 - 34, 40, 116, slab);
                        self.heap(h.1 - 18, 14, 10, GRAVEL);
                        self.prop(Prop::Statue, h.1 - 14, 116);
                        self.prop(Prop::Crate, m - 14, y0);
                    }
                }
                let t = tops[self.r.range(0, tops.len() as i32 - 1) as usize];
                self.weight((t.0 + t.1) / 2);
            }
            _ => {
                for (h, t) in halves.iter().zip(tops) {
                    if self.r.chance(75) {
                        let w = self.r.range(46, 70).min(h.1 - h.0 - 2);
                        let x = self.r.range(h.0, (h.1 - w).max(h.0));
                        let mut y = self.r.range(119, 126);
                        self.gallery(x, w, y);
                        if self.r.chance(40) && w > 44 {
                            // A second storey, one jump up.
                            self.fill(x + 8, y - 38, w - 16, 4, BEAM);
                            self.fill(x + 8, y - 38, 3, 38, BEAM);
                            self.fill(x + w - 11, y - 38, 3, 38, BEAM);
                            y -= 38;
                        }
                        let p = [Prop::Urn, Prop::Crate, Prop::Barrel, Prop::Statue][self.r.range(0, 3) as usize];
                        self.prop(p, x + w / 2, y);
                    } else {
                        let x = self.r.range(t.0 + 14, (t.1 - 14).max(t.0 + 14));
                        self.weight(x);
                        self.prop(Prop::Crate, h.0 + 14, y0);
                    }
                }
            }
        }
    }

    fn cave(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let glow = if self.biome() == Biome::Fungal { FUNGUS } else { CRYSTAL };
        match k {
            1 => {
                // Ledges up the walls, with ore behind the top one.
                for (i, h) in halves.iter().enumerate() {
                    let left = i % 2 == 0;
                    let at = |w: i32| if left { h.0 - 8 } else { h.1 + 8 - w };
                    self.rect(at(66), 112, 66, y0 - 112, EMPTY);
                    self.ops.push(Ellipse(at(0), 74, 16, 9, ORE));
                    self.ledge(at(44), 44, 120, ROCK);
                    self.ledge(at(30), 30, 82, ROCK);
                    let x = if left { h.0 + 44 } else { h.1 - 44 };
                    self.rope(x);
                    if self.r.chance(50) {
                        self.prop(Prop::Boulder, at(30) + 15, 82);
                    } else {
                        self.prop(Prop::Urn, at(30) + 15, 82);
                    }
                }
            }
            2 => {
                // A mound in the middle of each side, and stone teeth above.
                for (h, t) in halves.iter().zip(tops) {
                    let m = (h.0 + h.1) / 2;
                    self.heap(m, 36, 26, ROCK);
                    self.ops.push(Ellipse(m, y0 - 4, 9, 7, ORE));
                    self.ops.push(Ellipse(m, y0 - 26, 3, 9, glow));
                    for d in [-24, 0, 24] {
                        let len = self.r.range(26, 52);
                        if (t.0..t.1).contains(&(m + d)) {
                            self.ops.push(Spike(m + d, CEIL - 2, 5, len, ROCK));
                        }
                    }
                }
            }
            3 => {
                // A crystal grotto with a hanging boulder.
                for (h, t) in halves.iter().zip(tops) {
                    for _ in 0..3 {
                        let (x, len) = (self.r.range(h.0 + 6, h.1 - 6), self.r.range(9, 18));
                        self.ops.push(Spike(x, y0 + 2, 4, -len, glow));
                        let (x, len) = (self.r.range(t.0 + 6, t.1 - 6), self.r.range(24, 44));
                        self.ops.push(Spike(x, CEIL - 2, 4, len, glow));
                    }
                    self.hang((t.0 + t.1) / 2, 50, Load::Prop(Prop::Boulder));
                }
            }
            _ => {
                for (h, t) in halves.iter().zip(tops) {
                    for _ in 0..self.r.range(1, 3) {
                        let (x, hw, len) = (self.r.range(t.0 + 6, t.1 - 6), self.r.range(4, 8), self.r.range(36, 66));
                        self.ops.push(Spike(x, CEIL - 2, hw, len, ROCK));
                    }
                    if self.r.chance(50) {
                        let (x, a, b) = (self.r.range(h.0 + 8, h.1 - 8), self.r.range(3, 5), self.r.range(7, 12));
                        self.ops.push(Ellipse(x, y0 - 4, a, b, glow));
                    }
                    if self.r.chance(70) {
                        let x = self.r.range(h.0 + 12, h.1 - 12);
                        self.prop(Prop::Boulder, x, y0 - 40);
                    }
                }
            }
        }
    }

    fn dunes(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let dust = look(self.biome()).dust;
        let y0 = self.floor;
        for h in halves {
            let (x, hw, tall) = ((h.0 + h.1) / 2 + self.r.range(-6, 6), self.r.range(30, 40).min((h.1 - h.0) / 2 + 4), self.r.range(18, 36));
            self.heap(x, hw, tall, dust);
        }
        match k {
            1 => {
                // Two hoppers, and a boulder to come down with one.
                for t in tops {
                    let w = (t.1 - t.0 - 8).min(46);
                    if w > 26 {
                        let m = if self.r.chance(50) { dust } else { GRAVEL };
                        self.hopper(t.0 + 4, w, 50, m, BEAM);
                    }
                }
                self.prop(Prop::Barrel, halves[0].0 + 10, y0 - 30);
            }
            2 => {
                // Half buried.
                let h = halves[1];
                self.prop(Prop::Coffin, (h.0 + h.1) / 2, y0 - 34);
                self.prop(Prop::Urn, halves[0].0 + 14, y0 - 30);
                self.prop(Prop::Chest, halves[0].1 - 16, y0 - 30);
                self.weight((tops[1].0 + tops[1].1) / 2);
                self.rope((tops[0].0 + tops[0].1) / 2);
            }
            _ => {
                let t = tops[self.r.range(0, 1) as usize];
                let w = (t.1 - t.0).min(46);
                if w > 26 {
                    let x = self.r.range(t.0, t.1 - w);
                    self.hopper(x, w, 54, dust, BEAM);
                }
            }
        }
    }

    fn flooded(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let m = self.liquid();
        match (k, self.wide()) {
            (1, Some((a, b))) => {
                // One long pool, stones to step on, and chains to swing over it.
                self.pool(a + 22, b - a - 44, 22, m);
                let n = (b - a - 44) / 62;
                for i in 1..=n {
                    let x = a + 22 + i * (b - a - 44) / (n + 1);
                    self.rect(x - 7, y0, 14, 24, STONE);
                    if i % 2 == 1 {
                        self.rope(x - 31);
                    } else {
                        self.hang(x - 31, 40, Load::Prop(Prop::Cage));
                    }
                }
                self.prop(Prop::Barrel, a + 60, y0 - 4);
                self.prop(Prop::Crate, b - 60, y0 - 4);
            }
            (2, _) => {
                // A pool, and a tank on the wall that could fill it again.
                for (i, h) in halves.iter().enumerate() {
                    if i % 2 == 0 {
                        self.pool(h.0 + 10, h.1 - h.0 - 20, 22, m);
                        self.prop(Prop::Crate, (h.0 + h.1) / 2, y0 - 4);
                        let t = tops[i];
                        self.rope((t.0 + t.1) / 2);
                    } else {
                        self.tank(h.1 + 4, -1, 48, 104, m);
                        self.prop(Prop::Urn, h.0 + 12, y0);
                    }
                }
            }
            _ => {
                for (h, t) in halves.iter().zip(tops) {
                    let (x, w) = (h.0 + 10, h.1 - h.0 - 20);
                    self.pool(x, w, 22, m);
                    if self.r.chance(60) {
                        let p = if self.r.chance(50) { Prop::Barrel } else { Prop::Crate };
                        self.prop(p, x + w / 2, y0 - 6);
                    }
                    match self.r.range(0, 2) {
                        0 => self.rope((t.0 + t.1) / 2),
                        1 => self.weight((t.0 + t.1) / 2),
                        _ => {}
                    }
                }
            }
        }
    }

    fn forge(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        // A pit of lava narrow enough to jump.
        let pit = |d: &mut Self, m: i32| {
            d.pool(m - 22, 44, 20, LAVA);
        };
        match (k, self.wide()) {
            (1, _) => {
                // Lava behind a clay gate, above a pile of kindling.
                for (i, h) in halves.iter().enumerate() {
                    let m = (h.0 + h.1) / 2;
                    if i % 2 == 0 {
                        self.tank(h.0 - 4, 1, 40, 100, LAVA);
                        self.prop(Prop::Crate, h.1 - 14, y0);
                    } else {
                        pit(self, m);
                        self.weight((tops[i].0 + tops[i].1) / 2);
                    }
                }
            }
            (2, Some((a, b))) => {
                // A lava channel with islands, under a catwalk.
                let n = (b - a - 20) / 66;
                for i in 0..n {
                    let x = a + 10 + (b - a - 20) * (2 * i + 1) / (2 * n);
                    pit(self, x);
                }
                self.fill(a + 14, 119, b - a - 28, 3, GRATE);
                let c = (a + b) / 2;
                self.hang(c, 30, Load::Block(24, 16, IRON));
                self.hang(c - 60, 24, Load::Prop(Prop::Keg));
                self.hang(c + 60, 24, Load::Prop(Prop::Keg));
            }
            (3, _) => {
                // Crucibles: hoppers of lava with a clay stopper.
                for (h, t) in halves.iter().zip(tops) {
                    let w = (t.1 - t.0 - 10).min(34);
                    if self.r.chance(60) && w > 24 {
                        self.hopper((t.0 + t.1 - w) / 2, w, 44, LAVA, CLAY);
                        self.prop(Prop::Statue, h.0 + 12, y0);
                    } else {
                        self.prop(Prop::Barrel, h.0 + 24, y0);
                        self.prop(Prop::Barrel, h.0 + 40, y0);
                        self.lamp((t.0 + t.1) / 2);
                    }
                }
            }
            _ => {
                for (h, t) in halves.iter().zip(tops) {
                    let m = (h.0 + h.1) / 2;
                    if self.r.chance(75) {
                        pit(self, m);
                        // Boards over it, for now.
                        self.rect(m - 26, y0, 52, 3, BEAM);
                    } else {
                        self.prop(Prop::Barrel, h.0 + 24, y0);
                        self.prop(Prop::Barrel, h.0 + 38, y0);
                        self.prop(Prop::Keg, h.0 + 31, y0 - 17);
                    }
                    if self.r.chance(40) {
                        self.weight((t.0 + t.1) / 2);
                    }
                }
            }
        }
    }

    fn crypt(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        match (k, self.wide()) {
            (1, _) => {
                // Coffins on shelves, one above the other.
                for (i, h) in halves.iter().enumerate() {
                    let at = |w: i32| if i % 2 == 0 { h.0 - 6 } else { h.1 + 6 - w };
                    self.ledge(at(52), 52, 119, STONE);
                    self.ledge(at(44), 44, 80, STONE);
                    self.prop(Prop::Coffin, at(52) + 24, 119);
                    self.prop(Prop::Coffin, at(44) + 21, 80);
                    let x = if i % 2 == 0 { h.0 + 62 } else { h.1 - 62 };
                    self.rope(x);
                }
            }
            (2, Some((a, b))) => {
                // Great slabs hanging over a line of tombs on plinths.
                let n = ((b - a) / 130).max(1);
                for i in 0..n {
                    let c = a + (b - a) * (2 * i + 1) / (2 * n);
                    self.hang(c, 34 + i % 2 * 14, Load::Block(42, 16, STONE));
                    self.rect(c - 26, y0 - 6, 52, 6, STONE);
                    self.prop(Prop::Coffin, c, y0 - 6);
                    if i > 0 {
                        self.lamp(a + (b - a) * i / n);
                        self.heap(a + (b - a) * i / n, 18, 7, BONE);
                    }
                }
                self.prop(Prop::Statue, a + 14, y0);
                self.prop(Prop::Statue, b - 14, y0);
            }
            _ => {
                for (h, t) in halves.iter().zip(tops) {
                    let x = self.r.range(h.0 + 20, h.1 - 20);
                    self.prop(Prop::Coffin, x, y0);
                    let x = self.r.range(h.0 + 14, h.1 - 14);
                    self.heap(x, 12, 6, BONE);
                    if self.r.chance(60) {
                        let (x, len) = (self.r.range(t.0 + 4, t.1 - 16), self.r.range(30, 60));
                        self.rect(x, CEIL - 3, 12, len, STONE);
                    } else {
                        self.lamp((t.0 + t.1) / 2);
                    }
                }
            }
        }
    }

    fn vault(&mut self, k: i32, halves: &[Span]) {
        let y0 = self.floor;
        let (a, b) = (halves[0], halves[1]);
        let m = (a.0 + a.1) / 2;
        match k {
            1 => {
                // Out of reach, but for a chain.
                self.shelf(b.1 - 36, 42, 78, STONE);
                self.prop(Prop::Chest, b.1 - 14, 78);
                self.rope(b.1 - 46);
                self.prop(Prop::Statue, m, y0);
                self.prop(Prop::Urn, b.0 + 20, y0);
                self.put(Thing::Potion, m + 24, y0);
            }
            2 => {
                // On an island.
                let c = (b.0 + b.1) / 2;
                let m = if self.biome() == Biome::Foundry || self.lay.depth > 4 { LAVA } else { self.liquid() };
                self.pool(c - 36, 24, 18, m);
                self.pool(c + 14, 24, 18, m);
                self.prop(Prop::Chest, c + 1, y0);
                self.prop(Prop::Urn, a.0 + 12, y0);
                self.prop(Prop::Urn, a.0 + 28, y0);
                self.lamp(c);
                self.put(Thing::Potion, a.1 - 20, y0);
            }
            _ => {
                // Under a weight.
                self.rect(m - 20, y0 - 10, 40, 10, STONE);
                self.prop(Prop::Chest, m, y0 - 10);
                self.prop(Prop::Urn, b.0 + 24, y0);
                self.prop(Prop::Urn, b.0 + 38, y0);
                self.put(Thing::Potion, b.0 + 58, y0);
                self.hang(m, 40, Load::Block(24, 14, STONE));
            }
        }
    }

    /// The way down of a floor without a boss.
    fn way_out(&mut self, k: i32) {
        let (y0, flip) = (self.floor, self.lay.gate.x < ROOM_W / 2);
        let fx = |x: i32| if flip { ROOM_W - x } else { x };
        let fw = |x: i32, w: i32| if flip { ROOM_W - x - w } else { x };
        self.rect(fw(172, 48), y0, 48, 4, STONE);
        match k {
            1 => {
                self.prop(Prop::Statue, fx(164), y0);
                self.prop(Prop::Statue, fx(228), y0);
                self.lamp(fx(60));
                self.heap(fx(60), 20, 8, SPLINT);
            }
            2 => {
                self.shelf(fw(12, 46), 46, 120, STONE);
                self.shelf(fw(12, 32), 32, 82, STONE);
                self.prop(Prop::Coffin, fx(32), 120);
                self.prop(Prop::Urn, fx(26), 82);
                self.rope(fx(70));
                self.weight(fx(152));
            }
            _ => {
                self.gallery(fw(24, 56), 56, 122);
                self.prop(Prop::Crate, fx(50), 122);
            }
        }
    }

    fn armory(&mut self, k: i32) {
        let y0 = self.floor;
        // A plinth on steps, clear of the shaft.
        self.rect(168, y0 - 4, 52, 4, STONE);
        self.rect(176, y0 - 9, 36, 5, STONE);
        self.put(Thing::Site(SiteKind::Armory), 194, y0 - 9);
        if k == 0 {
            // Racks to either side of the hall.
            self.gallery(26, 62, 121);
            self.prop(Prop::Crate, 40, 121);
            self.prop(Prop::Statue, 70, 121);
            self.prop(Prop::Statue, 159, y0);
        } else {
            self.prop(Prop::Statue, 40, y0);
            self.prop(Prop::Statue, 76, y0);
            self.lamp(58);
            self.fill(160, 82, 68, 4, BEAM);
            self.fill(164, CEIL, 3, 62, BEAM);
            self.fill(221, CEIL, 3, 62, BEAM);
            self.prop(Prop::Barrel, 182, 82);
            self.prop(Prop::Crate, 206, 82);
        }
        self.put(Thing::Torch, 176, 112);
        self.put(Thing::Torch, 212, 112);
    }

    fn shrine(&mut self, k: i32) {
        let y0 = self.floor;
        if k == 0 {
            self.rect(170, y0 - 5, 48, 5, STONE);
            self.put(Thing::Site(SiteKind::Shrine), 194, y0 - 5);
            self.prop(Prop::Brazier, 163, y0);
            self.prop(Prop::Brazier, 226, y0);
            self.heap(60, 22, 7, BONE);
            self.hang(60, 40, Load::Prop(Prop::Cage));
        } else {
            self.rect(164, y0 - 4, 60, 4, STONE);
            self.put(Thing::Site(SiteKind::Fountain), 194, y0 - 4);
            self.vines((160, 228), 4);
            self.shelf(12, 48, 120, STONE);
            self.prop(Prop::Urn, 34, 120);
            self.ops.push(Rect(20, y0 - 3, 60, 3, MOSS));
        }
    }

    fn shop(&mut self, k: i32) {
        let y0 = self.floor;
        self.put(Thing::Site(SiteKind::Shop), 194, y0);
        // A lamp that hangs clear of the stall.
        self.put(Thing::Torch, 164, 112);
        self.put(Thing::Torch, 224, 112);
        if k == 0 {
            self.gallery(24, 58, 121);
            self.prop(Prop::Barrel, 36, 121);
            self.prop(Prop::Crate, 62, 121);
        } else {
            self.prop(Prop::Shelf, 34, y0);
            self.prop(Prop::Shelf, 64, y0);
        }
        self.prop(Prop::Crate, 230, y0);
    }

    fn library(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let m = (h.0 + h.1) / 2;
            if k == 0 {
                // Shelves above and below, a lamp over them all.
                let w = (h.1 - h.0 - 8).min(66);
                self.gallery(m - w / 2, w, 121);
                self.prop(Prop::Shelf, m - w / 2 + 16, 121);
                if w > 50 {
                    self.prop(Prop::Shelf, m + w / 2 - 16, 121);
                }
                self.prop(if i == 0 { Prop::Shelf } else { Prop::Crate }, m, y0);
                self.lamp((t.0 + t.1) / 2);
            } else {
                // Stacks to the ceiling: they burn, and they topple.
                let x = if i % 2 == 0 { h.0 + 14 } else { h.1 - 14 };
                self.prop(Prop::Shelf, x, y0);
                if !self.way(if i % 2 == 0 { LEFT } else { RIGHT }) {
                    self.prop(Prop::Shelf, x, y0 - 30);
                }
                self.fill(m - 18 + (i as i32 % 2) * 6, 98, 30, 4, BEAM);
                self.fill(m - 6 + (i as i32 % 2) * 6, CEIL, 3, 78, BEAM);
                self.prop(if i == 0 { Prop::Statue } else { Prop::Urn }, m, 98);
            }
        }
    }

    /// Two cells high: ledges by the doors, an island on the ladder, and
    /// bridges that may not last. What lies below depends on the biome.
    fn chasm(&mut self, k: i32) {
        let y0 = self.floor;
        let l = look(self.biome());
        let (left, right) = (self.at(0, 0).ways & LEFT != 0, self.at(0, 0).ways & RIGHT != 0);
        let high = self.at(0, 0).high;
        let floor = deck(l.slab);
        self.fill(98, FLOOR, 60, 7, floor);
        for (side, x, to) in [(left, 0, 46), (right, 210, ROOM_W)] {
            if side {
                self.rect(x, FLOOR, to - x, 9, floor);
                self.fill(if x == 0 { 8 } else { 216 }, FLOOR + 9, 32, 6, floor);
            }
        }
        if left {
            self.put(Thing::Bridge(52), 46, FLOOR);
        }
        if right {
            self.put(Thing::Bridge(52), 158, FLOOR);
        }
        // Chains right down the middle of the gaps.
        for (x, d) in [(64, LEFT), (192, RIGHT)] {
            if k == 0 || high & d != 0 {
                self.hang(x, 210, Load::Bare);
            } else {
                self.hang(x, 40, Load::Block(24, 16, STONE));
            }
        }
        let halves = self.halves();
        for (i, h) in halves.iter().enumerate() {
            let m = (h.0 + h.1) / 2;
            match self.biome() {
                Biome::Keep | Biome::Sunken | Biome::Glacial => self.pool(h.0 + 12, h.1 - h.0 - 24, 22, WATER),
                Biome::Foundry => self.pool(m - 22, 44, 20, LAVA),
                Biome::Buried => self.pool(h.0 + 12, h.1 - h.0 - 24, 22, QUICKSAND),
                Biome::Clockworks => self.prop(Prop::Gear, m, y0),
                Biome::Caverns => {
                    for d in [-24, 0, 24] {
                        let len = self.r.range(12, 22);
                        self.ops.push(Spike(m + d, y0 + 2, 6, -len, ROCK));
                    }
                }
                Biome::Ossuary => {
                    self.heap(m, 36, 14, BONE);
                    self.prop(Prop::Coffin, m, y0 - 16);
                }
                Biome::Fungal => {
                    let tall = self.r.range(30, 38);
                    self.toadstool(m, tall, 24);
                    self.toadstool(m + if i == 0 { -14 } else { 14 }, tall + 38, 18);
                }
            }
        }
        // Half way up, for those who climb.
        self.shelf(6, 36, FLOOR + 86, l.slab);
        self.shelf(214, 36, FLOOR + 62, l.slab);
        self.prop(Prop::Urn, 36, FLOOR + 86);
        self.prop(Prop::Chest, 219, FLOOR + 62);
        // Ladders up to both lips: bridges get cut.
        for (side, x) in [(left, 14), (right, 228)] {
            if side {
                self.rect(x, FLOOR, 14, y0 - FLOOR, EMPTY);
                for rail in [x, x + 12] {
                    self.rect(rail, FLOOR, 2, y0 - FLOOR, GRATE);
                }
                for k in 0..(y0 - FLOOR) / 24 {
                    self.rect(x, FLOOR + k * 24, 14, 3, GRATE);
                }
            }
        }
    }

    fn gallows(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (w, m) = (t.1 - t.0, (t.0 + t.1) / 2);
            if k == 0 {
                // One of each, at all heights.
                let mut loads = vec![Load::Block(20, 14, STONE), Load::Prop(Prop::Cage), Load::Prop(Prop::Brazier), Load::Bare, Load::Block(16, 22, STONE)];
                for n in 0..if w > 70 { 3 } else { 2 } {
                    let load = loads.swap_remove(self.r.range(0, loads.len() as i32 - 1) as usize);
                    let len = if load == Load::Bare { 999 } else { self.r.range(16, 60) };
                    self.hang(t.0 + 12 + n * 28, len, load);
                }
                if i == 0 {
                    self.heap((h.0 + h.1) / 2, 20, 6, SPLINT);
                }
            } else {
                // A scaffold to stand on, with the loads slung below it.
                let y = 74;
                self.slung(m - w / 2 + 2, w - 4, y, BEAM);
                self.put(Thing::Chain(self.r.clone().range(8, 14), if i == 0 { Load::Block(24, 16, STONE) } else { Load::Prop(Prop::Cage) }), m, y + 4);
                self.prop(if i == 0 { Prop::Keg } else { Prop::Boulder }, m, y);
                self.rope(if i % 2 == 0 { t.1 + 2 } else { t.0 - 2 });
                self.prop(Prop::Crate, h.0 + 12, y0);
            }
        }
    }

    fn cistern(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let m = self.liquid();
        match k {
            1 => {
                // A dam on each side: over the door if there is one, or down
                // to the floor.
                for (i, side) in [(0, LEFT), (halves.len() - 1, RIGHT)] {
                    let h = halves[i];
                    let (x, d) = if side == LEFT { (h.0 - 4, 1) } else { (h.1 + 4, -1) };
                    if self.way(side) || self.r.chance(40) {
                        self.tank(x, d, 50, 106, m);
                    } else {
                        let from = |a: i32, w: i32| if d > 0 { x + a } else { x - a - w };
                        self.rect(from(46, 5), 78, 5, y0 - 78, WOOD);
                        self.fill(from(0, 46), 86, 46, y0 - 86, m);
                        self.prop(Prop::Barrel, x + d * 22, 84);
                    }
                }
            }
            2 => {
                // Pipes across the ceiling, dripping into a grated sump.
                for (h, t) in halves.iter().zip(tops) {
                    self.pool(h.0 + 14, h.1 - h.0 - 28, 24, m);
                    self.rect(h.0 + 14, y0, h.1 - h.0 - 28, 3, GRATE);
                    let w = t.1 - t.0;
                    self.laden = true;
                    self.rect(t.0, 34, w, 22, IRON);
                    self.rect(t.0 + 3, 37, w - 6, 16, m);
                    self.rect(t.0 + w / 2 - 6, 53, 12, 3, CLAY);
                }
            }
            _ => {
                // Tanks overhead, held by a board, over a dry basin.
                for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
                    let w = (t.1 - t.0 - 4).min(60);
                    if w > 28 {
                        self.hopper((t.0 + t.1 - w) / 2, w, 60, m, BEAM);
                    }
                    self.pits = true;
                    self.rect(h.0 + 10, y0, h.1 - h.0 - 20, 18, EMPTY);
                    self.prop(if i == 0 { Prop::Barrel } else { Prop::Statue }, (h.0 + h.1) / 2, y0 + 18);
                }
            }
        }
    }

    fn magazine(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        match k {
            1 => {
                // Racks of kegs and oil.
                for (h, t) in halves.iter().zip(tops) {
                    let w = (h.1 - h.0 - 8).min(62);
                    let x = (h.0 + h.1 - w) / 2;
                    self.gallery(x, w, 121);
                    self.prop(Prop::Keg, x + 12, 121);
                    self.prop(Prop::Barrel, x + w / 2, 121);
                    self.prop(Prop::Keg, x + w - 12, 121);
                    self.weight((t.0 + t.1) / 2);
                }
            }
            2 => {
                // Powder in bins; mind the lamp.
                for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
                    let m = (t.0 + t.1) / 2;
                    if i % 2 == 0 {
                        self.hopper(m - 18, 36, 48, NITRE, BEAM);
                        self.prop(Prop::Keg, h.0 + 12, y0);
                    } else {
                        self.heap((h.0 + h.1) / 2, 28, 12, NITRE);
                        self.lamp(m);
                    }
                }
            }
            _ => {
                // Kegs under the boards, and a fuse to each lot.
                for (i, h) in halves.iter().enumerate() {
                    let m = (h.0 + h.1) / 2;
                    self.mined(m - 22, 44);
                    let x = if i % 2 == 0 { h.0 + 2 } else { h.1 - 2 };
                    self.fill(x.min(m), y0 - 2, (x - m).abs(), 2, NITRE);
                    self.prop(Prop::Brazier, if i % 2 == 0 { h.0 + 10 } else { h.1 - 10 }, 98);
                    self.fill(if i % 2 == 0 { h.0 - 6 } else { h.1 - 18 }, 98, 24, 4, BEAM);
                }
            }
        }
    }

    fn fungus(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        match k {
            1 => {
                // Gas under the ceiling. One spark is enough.
                for (h, t) in halves.iter().zip(tops) {
                    let m = (h.0 + h.1) / 2;
                    self.fill(t.0 + 4, CEIL - 2, t.1 - t.0 - 8, 36, METHANE);
                    self.toadstool(m, 26, 26);
                    self.prop(Prop::Puffball, m + 24, y0);
                }
            }
            2 => {
                // A fallen log to crawl through or run along.
                for (i, h) in halves.iter().enumerate() {
                    let (x, w) = (h.0 + 4, h.1 - h.0 - 8);
                    if i % 2 == 0 {
                        self.rect(x, y0 - 28, w, 28, EMPTY);
                        self.rect(x, y0 - 28, w, 6, WOOD);
                        self.rect(x, y0 - 3, w, 3, WOOD);
                        self.ops.push(Heap(x + w / 2, y0 - 28, 16, 7, FUNGUS));
                        self.prop(Prop::Puffball, x + w / 2, y0 - 36);
                    } else {
                        self.toadstool((h.0 + h.1) / 2 - 12, 34, 20);
                        self.toadstool((h.0 + h.1) / 2 + 16, 70, 18);
                    }
                }
            }
            _ => {
                // Caps like stairs, puffballs between them.
                for (i, h) in halves.iter().enumerate() {
                    let w = h.1 - h.0;
                    let mut tall = [30, 36][i % 2];
                    for n in 0..if w > 70 { 3 } else { 2 } {
                        let n = if i % 2 == 0 { n } else { 2 - n };
                        self.toadstool(h.0 + 14 + n * 27, tall, self.r.clone().range(13, 17));
                        tall += 32;
                    }
                    self.prop(Prop::Puffball, (h.0 + h.1) / 2 + 4, y0);
                }
            }
        }
        let _ = tops;
    }

    fn glacier(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        match k {
            1 => {
                // Icicles thick as trees over drifts of snow.
                for (h, t) in halves.iter().zip(tops) {
                    self.heap((h.0 + h.1) / 2, 32, 16, SNOW);
                    for n in 0..3 {
                        let (x, len) = (t.0 + 12 + n * (t.1 - t.0 - 24) / 2, self.r.range(34, 66));
                        self.ops.push(Spike(x, CEIL - 2, 7, len, ICE));
                    }
                }
                self.prop(Prop::IceBlock, halves[0].0 + 12, y0);
            }
            2 => {
                // Slides down to the middle, blocks of ice at the top.
                for (i, h) in halves.iter().enumerate() {
                    let w = h.1 - h.0 - 22;
                    if i % 2 == 0 {
                        self.ops.push(Slope(h.0 + 14, y0, w, -30, ICE));
                        self.prop(Prop::IceBlock, h.0 + 28, y0 - 30);
                    } else {
                        self.ops.push(Slope(h.0 + 8, y0, w, 30, ICE));
                        self.prop(Prop::IceBlock, h.1 - 28, y0 - 30);
                    }
                    let t = tops[i];
                    self.hang((t.0 + t.1) / 2, 40, Load::Block(20, 18, ICE));
                }
            }
            _ => {
                // Frozen ponds. The ice bears you, but not a weight.
                for (h, t) in halves.iter().zip(tops) {
                    self.pool(h.0 + 12, h.1 - h.0 - 24, 24, WATER);
                    self.weight((t.0 + t.1) / 2);
                }
                self.prop(Prop::Barrel, halves[1].1 - 8, y0);
            }
        }
    }

    fn mine(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for h in halves {
            // Pit props.
            let m = (h.0 + h.1) / 2;
            for x in [h.0 + 8, h.1 - 11] {
                self.fill(x, CEIL, 3, y0 - CEIL + 4, BEAM);
            }
            if k != 1 {
                self.fill(h.0 + 2, 58, h.1 - h.0 - 4, 4, BEAM);
            }
            let (x, y) = (self.r.range(h.0, h.1), self.r.range(y0 + 6, y0 + 14));
            self.ops.push(Ellipse(x, y, 18, 7, ORE));
            if k == 0 {
                let p = if self.r.chance(60) { Prop::Cart } else { Prop::Boulder };
                self.prop(p, m, y0);
                self.ops.push(Ellipse(m, CEIL + 4, 20, 14, ORE));
            }
        }
        match k {
            1 => {
                // Two levels, with powder left on the upper one.
                for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
                    self.fill(h.0 + 2, 119, h.1 - h.0 - 4, 4, BEAM);
                    self.fill(h.0 + 12, 80, h.1 - h.0 - 24, 4, BEAM);
                    self.prop(if i % 2 == 0 { Prop::Keg } else { Prop::Cart }, (h.0 + h.1) / 2, 119);
                    self.prop(Prop::Urn, h.0 + 26, 80);
                    self.ops.push(Ellipse(if i % 2 == 0 { t.0 - 6 } else { t.1 + 6 }, 92, 14, 9, ORE));
                }
            }
            2 => {
                // A track up on trestles, a loaded cart, and kegs beneath.
                let (a, b) = self.wide().unwrap_or(halves[0]);
                self.fill(a, 120, b - a, 3, GRATE);
                self.prop(Prop::Cart, a + 24, 120);
                self.prop(Prop::Cart, a + 54, 120);
                self.prop(Prop::Keg, a + 40, y0);
                let h = halves[1];
                self.heap((h.0 + h.1) / 2, 26, 12, GRAVEL);
                self.prop(Prop::Boulder, (h.0 + h.1) / 2, y0 - 14);
            }
            _ => {}
        }
    }

    fn nest(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let edge = if i % 2 == 0 { t.0 + 2 } else { t.1 - 2 };
            let r = if k == 2 && i % 2 == 0 { 22 } else { self.r.range(34, 46) };
            self.ops.push(Web(edge, CEIL + 14, r));
            let m = (h.0 + h.1) / 2;
            match k {
                0 => {
                    // Things caught in webs, waiting for someone to cut them.
                    self.ops.push(Web(m, 92, 24));
                    self.prop([Prop::Boulder, Prop::Chest][i % 2], m, 66);
                    self.ops.push(Web(m, 66, 13));
                }
                1 => {
                    // Floors of web, one above another.
                    self.fill(h.0 - 4, 118, h.1 - h.0 + 8, 2, WEB);
                    self.fill(h.0 - 4, 80, h.1 - h.0 + 8, 2, WEB);
                    self.prop(Prop::Urn, m, 80);
                    self.prop(Prop::Urn, m + 16, y0);
                }
                _ => {
                    // Old bones, and a lamp that would clear the place.
                    self.ops.push(Web(m, y0 - 14, 26));
                    self.heap(m + 10, 16, 7, BONE);
                    if i % 2 == 0 {
                        self.lamp((t.0 + t.1) / 2);
                    } else {
                        self.rope((t.0 + t.1) / 2);
                    }
                }
            }
        }
    }

    fn quarry(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let last = halves.len() - 1;
        for (i, side) in [(0, LEFT), (last, RIGHT)] {
            let h = halves[i];
            if k == 0 {
                let (x, d) = if side == LEFT { (h.0 - 4, 1) } else { (h.1 + 4, -1) };
                self.chute(x, d, if tops[i] == h { 92 } else { 104 });
                self.rope(if side == LEFT { h.1 - 8 } else { h.0 + 8 });
            } else {
                self.seesaw((h.0 + h.1) / 2);
                self.weight((tops[i].0 + tops[i].1) / 2 - 22);
            }
        }
        self.heap(halves[last].0 + 14, 14, 9, GRAVEL);
        let _ = y0;
    }

    fn bog(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let m = (h.0 + h.1) / 2;
            let acid = (i as i32 + k) % 2 == 0 && self.biome() == Biome::Fungal;
            self.pool(m - 21, 42, 18, if acid { ACID } else { OIL });
            if acid {
                self.hang((t.0 + t.1) / 2, 40, Load::Prop(Prop::Boulder));
            } else if k == 0 {
                self.lamp((t.0 + t.1) / 2);
            } else {
                self.toadstool(h.0 + 10, 40, 14);
                self.prop(Prop::Plank, m, y0 - 1);
            }
            if self.biome() == Biome::Fungal {
                self.prop(Prop::Puffball, if i % 2 == 0 { h.1 - 6 } else { h.0 + 6 }, y0);
            }
        }
    }

    fn barracks(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let left = i % 2 == 0;
            let m = (h.0 + h.1) / 2;
            if k == 0 || left {
                // Bunks against the wall.
                let w = 40;
                let x = if left { h.0 - 4 } else { h.1 + 4 - w };
                for y in [122, 86] {
                    self.fill(x, y, w, 3, BEAM);
                    self.fill(x + 2, y - 2, w - 4, 2, SPLINT);
                }
                self.fill(if left { x + w - 3 } else { x }, 86, 3, y0 - 86, BEAM);
                self.prop(if left { Prop::Barrel } else { Prop::Crate }, if left { h.1 - 12 } else { h.0 + 12 }, y0);
            } else {
                // A mess table under a lamp.
                self.fill(m - 24, y0 - 13, 48, 3, BEAM);
                self.fill(m - 20, y0 - 10, 3, 10, BEAM);
                self.fill(m + 17, y0 - 10, 3, 10, BEAM);
                self.prop(Prop::Urn, m, y0 - 13);
                self.lamp((t.0 + t.1) / 2);
                self.prop(Prop::Barrel, h.1 - 10, y0);
            }
        }
    }

    // ------------------------------------------------------- the bosses' halls

    fn arena(&mut self) {
        let y0 = self.floor;
        let width = self.size.0 * ROOM_W;
        // Mirrored so that the way out is at the far end.
        let exit = self.cells.iter().position(|&i| self.rooms[i].theme == Theme::Exit).unwrap() as i32 % self.size.0;
        let flip = exit == 0;
        let fx = |x: i32| if flip { width - x } else { x };
        let fw = |x: i32, w: i32| if flip { width - x - w } else { x };
        self.rect(fw(428, 48), y0, 48, 4, STONE);
        let boss = self.lay.keeper.unwrap();
        self.put(Thing::Foe(boss), fx(if boss == Foe::Engine { crate::halls::MIDST } else { 330 }), y0);
        match boss {
            Foe::Warden => {
                // Ledges to get out of the way on, and weights he runs under.
                for x in [56, 368] {
                    self.gallery(fw(x, 62), 62, 119);
                }
                self.slung(fw(222, 68), 68, 119, BEAM);
                self.fill(fw(222, 68), 81, 68, 4, BEAM);
                for x in [150, 194, 310, 346] {
                    self.hang(fx(x), if x % 4 == 2 { 30 } else { 44 }, Load::Block(26, 18, STONE));
                }
                self.rope(fx(132));
                self.rope(fx(364));
                self.prop(Prop::Crate, fx(88), 119);
                self.prop(Prop::Barrel, fx(410), 119);
                self.prop(Prop::Keg, fx(256), 81);
                self.prop(Prop::Boulder, fx(236), 119);
            }
            Foe::Queen => {
                // Webs above, pools below, vines to climb and to burn.
                for (x, y, r) in [(30, 34, 46), (482, 34, 46), (190, 26, 34), (330, 26, 34)] {
                    self.ops.push(Web(fx(x), y, r));
                }
                self.pool(fw(150, 52), 52, 22, WATER);
                self.pool(fw(310, 52), 52, 22, WATER);
                for (x, w, y) in [(70, 50, 120), (226, 60, 120), (378, 50, 120), (118, 40, 82), (354, 40, 82)] {
                    self.slung(fw(x, w), w, y, STONE);
                    self.fill(fw(x + 4, w - 8), y + 4, w - 8, 2, MOSS);
                }
                for x in [96, 172, 256, 344, 412] {
                    self.fill(fw(x, 2), CEIL - 2, 2, 126, VINE);
                }
                for x in [196, 316] {
                    self.hang(fx(x), 38, Load::Prop(Prop::Brazier));
                }
                self.prop(Prop::Boulder, fx(138), 82);
                self.prop(Prop::Barrel, fx(374), 82);
                self.prop(Prop::Crate, fx(254), 120);
            }
            Foe::Smelter => {
                // Lava in the floor, water in the ceiling.
                for x in [112, 234, 356] {
                    self.pool(fw(x, 44), 44, 20, LAVA);
                }
                self.fill(fw(88, 336), 119, 336, 3, GRATE);
                for x in [100, 224, 348] {
                    self.hopper(fw(x, 64), 64, 52, WATER, CLAY);
                }
                for x in [88, 192, 316, 422] {
                    self.rope(fx(x));
                }
                self.hang(fx(206), 34, Load::Block(20, 16, IRON));
                self.hang(fx(332), 34, Load::Block(20, 16, IRON));
                self.prop(Prop::IceBlock, fx(60), y0);
                self.prop(Prop::Barrel, fx(300), y0);
            }
            Foe::Glutton => self.glutton_hall(&fx, &fw),
            Foe::Worm => self.worm_hall(&fx, &fw),
            Foe::Engine => self.engine_hall(&fx, &fw),
            _ => {
                // The King's hall: two storeys of galleries under chandeliers.
                let y = |up: i32| y0 - up;
                for (x, w, up) in [(10, 100, 41), (402, 100, 41), (10, 90, 119), (412, 90, 119)] {
                    self.shelf(fw(x, w), w, y(up), STONE);
                }
                for (x, w, up) in [(130, 66, 80), (316, 66, 80)] {
                    self.gallery(fw(x, w), w, y(up));
                }
                self.gallery(fw(206, 100), 100, y(119));
                for x in [130, 316] {
                    self.slung(fw(x, 66), 66, y(158), BEAM);
                }
                for x in [96, 256, 416] {
                    self.hang(fx(x), if x == 256 { 76 } else { 100 }, Load::Prop(Prop::Brazier));
                }
                for x in [56, 226, 286, 456] {
                    self.hang(fx(x), if x == 56 || x == 456 { 120 } else { 40 }, Load::Block(28, 20, STONE));
                }
                for x in [120, 201, 311, 392] {
                    self.rope(fx(x));
                }
                for (x, up) in [(70, 0), (440, 41), (256, 119)] {
                    self.prop(Prop::Coffin, fx(x), y(up));
                }
                for (x, up) in [(150, 0), (362, 0), (30, 119), (482, 119)] {
                    self.prop(Prop::Statue, fx(x), y(up));
                }
                self.prop(Prop::Barrel, fx(340), y(80));
                self.prop(Prop::Barrel, fx(164), y(158));
                self.heap(fx(200), 18, 7, BONE);
            }
        }
    }
}
