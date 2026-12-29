//! Rooms that are met once in a while, in any dungeon: a garden, a wreck, a
//! stone head as high as the room. Each fills one room that has no shaft in it,
//! and says something the first time that anyone walks in.

use crate::atlas::Lay;
use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::rooms::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rare {
    Garden,
    Hoard,
    Colossus,
    Wreck,
    Meteor,
    Hourglass,
    Tank,
    Camp,
    Chests,
    Contraption,
    Inverted,
    Kitchen,
    Wishes,
    Market,
    Chess,
    Relic,
}

pub const RARES: [Rare; 16] = [
    Rare::Garden, Rare::Hoard, Rare::Colossus, Rare::Wreck, Rare::Meteor, Rare::Hourglass, Rare::Tank, Rare::Camp, Rare::Chests, Rare::Contraption,
    Rare::Inverted, Rare::Kitchen, Rare::Wishes, Rare::Market, Rare::Chess, Rare::Relic,
];

/// How likely a layer is to have one, in percent.
const ODDS: u32 = 45;

impl Rare {
    /// What there is to say about it.
    pub fn text(self) -> &'static str {
        match self {
            Rare::Garden => "THE SUN NEVER SHONE HERE. IT GROWS ANYWAY",
            Rare::Hoard => "IT DIED ON TOP OF ITS GOLD",
            Rare::Colossus => "SOMEONE CARVED THIS, AND SOMEONE BURIED IT",
            Rare::Wreck => "HOW DID A SHIP GET DOWN HERE?",
            Rare::Meteor => "IT FELL A LONG WAY, AND IS STILL WARM",
            Rare::Hourglass => "THERE IS GOLD UNDER THE SAND",
            Rare::Tank => "GLASS, AND A LOT OF WATER BEHIND IT",
            Rare::Camp => "WHOEVER CAMPED HERE IS NOT COMING BACK",
            Rare::Chests => "SO MANY CHESTS. HOW LUCKY",
            Rare::Contraption => "CUT THE CHAIN AND STAND WELL BACK",
            Rare::Inverted => "WHICH WAY IS UP?",
            Rare::Kitchen => "SOMETHING BIG IS COOKING",
            Rare::Wishes => "EVERY COIN IS SOMEBODY'S WISH",
            Rare::Market => "NO QUESTIONS, NO REFUNDS",
            Rare::Chess => "A GAME, LEFT UNFINISHED",
            Rare::Relic => "WHOEVER LEFT THIS HERE MEANT IT TO STAY",
        }
    }

    /// Whether a layer may have it.
    fn fits(self, b: Biome, depth: i32) -> bool {
        use Biome::*;
        match self {
            Rare::Wreck => matches!(b, Caverns | Sunken | Glacial | Buried | Fungal),
            Rare::Hourglass => matches!(b, Keep | Ossuary | Clockworks | Buried),
            Rare::Tank => !matches!(b, Foundry | Caverns | Buried),
            Rare::Kitchen => depth > 2 && !matches!(b, Sunken | Clockworks),
            Rare::Chests | Rare::Market | Rare::Relic => depth > 1,
            Rare::Garden => b != Foundry,
            _ => true,
        }
    }

    /// Which one this layer has, if it has any: under one land none comes twice
    /// until most of them have been.
    pub(crate) fn of(r: &mut Rng, lay: &Lay, b: Biome) -> Option<usize> {
        if !r.chance(ODDS) {
            return None;
        }
        let mut deck: Vec<usize> = (0..RARES.len()).collect();
        let shuffle = &mut Rng::new(hash(lay.tract.land, 3, lay.world ^ 0x4A4E));
        for i in (1..deck.len()).rev() {
            deck.swap(i, shuffle.range(0, i as i32) as usize);
        }
        let from = lay.depth.max(0) as usize * 3;
        (0..deck.len()).map(|i| deck[(from + i) % deck.len()]).find(|&i| RARES[i].fits(b, lay.depth))
    }

    /// Dug out rather than built.
    pub(crate) fn is_cave(self) -> bool {
        matches!(self, Rare::Garden | Rare::Hoard | Rare::Wreck | Rare::Meteor | Rare::Kitchen)
    }

    /// Foes there, next to any other room.
    pub(crate) fn foes(self) -> f32 {
        match self {
            Rare::Garden | Rare::Camp | Rare::Market | Rare::Wishes | Rare::Chests | Rare::Kitchen => 0.0,
            Rare::Hoard | Rare::Relic => 0.6,
            _ => 0.9,
        }
    }
}

/// The middle of a room.
const M: i32 = ROOM_W / 2;

impl Draft<'_> {
    pub(crate) fn rare(&mut self) {
        match RARES[self.style as usize] {
            Rare::Garden => self.garden(),
            Rare::Hoard => self.hoard(),
            Rare::Colossus => self.colossus(),
            Rare::Wreck => self.wreck(),
            Rare::Meteor => self.meteor(),
            Rare::Hourglass => self.hourglass(),
            Rare::Tank => self.glass_tank(),
            Rare::Camp => self.camp(),
            Rare::Chests => self.chests(),
            Rare::Contraption => self.contraption(),
            Rare::Inverted => self.inverted(),
            Rare::Kitchen => self.kitchen(),
            Rare::Wishes => self.wishes(),
            Rare::Market => self.market(),
            Rare::Chess => self.chess(),
            Rare::Relic => self.relic_mound(),
        }
    }

    fn oval(&mut self, x: i32, y: i32, rx: i32, ry: i32, m: Mat) {
        self.ops.push(Op::Ellipse(x, y, rx, ry, m));
    }

    fn limb(&mut self, from: (i32, i32), to: (i32, i32), thick: (f32, f32), m: Mat) {
        self.ops.push(Op::Limb(Bough { from, to, thick, rough: 0.0, m }));
    }

    /// Someone strong stands guard, on layers where there are such.
    fn guard(&mut self, x: i32, y: i32) {
        let f = if self.lay.depth < 3 { Foe::Brute } else { Foe::Golem };
        let e = ELITES[self.r.range(0, ELITES.len() as i32 - 1) as usize];
        self.put(if self.lay.depth < 2 { Thing::Foe(f) } else { Thing::Elite(f, e) }, x, y);
    }

    /// Grass, flowers and a tree under crystals that shine like a sky.
    fn garden(&mut self) {
        let y0 = self.floor;
        self.rect(WALL, y0 - 14, ROOM_W - 2 * WALL, 14, EMPTY);
        self.rect(WALL, y0, ROOM_W - 2 * WALL, 4, TURF);
        self.rect(WALL, y0 + 4, ROOM_W - 2 * WALL, 12, DIRT);
        for k in 0..9 {
            let (x, len) = (30 + k * 24 + self.r.range(-7, 7), self.r.range(16, 34));
            self.ops.push(Op::Spike(x, CEIL - 2, 5, len, CRYSTAL));
        }
        self.ops.push(Op::Bowl(182, y0, 22, 11, WATER));
        self.limb((104, y0 + 3), (99, y0 - 40), (5.0, 3.5), TRUNK);
        self.limb((99, y0 - 40), (84, y0 - 66), (3.0, 1.5), TRUNK);
        self.limb((99, y0 - 40), (118, y0 - 64), (3.0, 1.5), TRUNK);
        let seed = self.r.next();
        for (x, y, rx, ry) in [(82, 88, 22, 14), (121, 90, 23, 14), (101, 76, 25, 15)] {
            self.ops.push(Op::Crown(x, y, rx, ry, seed, LEAF));
        }
        for x in (20..ROOM_W - 20).step_by(3) {
            if (156..208).contains(&x) {
                continue;
            }
            let tall = self.r.range(1, 6);
            self.fill(x, y0 - tall, 1, tall, GRASS);
            if tall > 4 {
                self.fill(x - 1, y0 - tall - 2, 3, 2, PETAL);
            }
        }
        self.put(Thing::Foe(Foe::Deer), 140, y0);
        self.put(Thing::Foe(Foe::Hare), 60, y0);
        self.put(Thing::Foe(Foe::Hare), 218, y0);
        self.put(Thing::Potion, 46, y0);
    }

    /// The bones of something huge, on what it guarded.
    fn hoard(&mut self) {
        let y0 = self.floor;
        self.rect(WALL + 8, 58, ROOM_W - 2 * WALL - 16, y0 - 58, EMPTY);
        self.heap(M - 6, 58, 20, GRAVEL);
        self.heap(M - 6, 62, 23, COIN);
        // Ribs that arch over the heap, a spine along the top, and the skull.
        for (k, tall) in [44, 56, 62, 58, 46].into_iter().enumerate() {
            let x = 82 + k as i32 * 19;
            self.limb((x, y0 + 2), (x - 5, y0 - tall / 2), (1.6, 2.4), RIB);
            self.limb((x - 5, y0 - tall / 2), (x + 4, y0 - tall), (2.4, 2.8), RIB);
        }
        self.limb((60, y0 - 26), (90, y0 - 50), (2.0, 3.0), RIB);
        self.limb((90, y0 - 50), (128, y0 - 63), (3.0, 3.6), RIB);
        self.limb((128, y0 - 63), (166, y0 - 50), (3.6, 3.0), RIB);
        self.limb((166, y0 - 50), (194, y0 - 20), (3.0, 2.6), RIB);
        self.oval(204, y0 - 12, 15, 10, RIB);
        self.limb((210, y0 - 9), (229, y0 - 4), (5.0, 3.0), RIB);
        self.oval(207, y0 - 14, 3, 3, EMPTY);
        self.limb((196, y0 - 20), (186, y0 - 33), (2.4, 0.8), RIB);
        self.prop(Prop::Chest, M - 6, y0 - 24);
        self.guard(48, y0);
    }

    /// A head of stone with a way in through the neck, and eyes that shine.
    fn colossus(&mut self) {
        let y0 = self.floor;
        self.oval(M, 104, 50, 66, STONE);
        self.rect(M - 48, 110, 96, y0 - 110, STONE);
        // Brow, nose and lips.
        self.rect(M - 50, 82, 100, 6, STONE);
        // A passage through it, a shaft up, and the chamber behind the eyes.
        self.rect(M - 60, y0 - 34, 120, 34, EMPTY);
        self.oval(M, 98, 32, 22, EMPTY);
        self.rect(M - 12, 100, 24, y0 - 100, EMPTY);
        self.rect(M - 30, 113, 20, 13, STONE);
        self.rect(M + 10, 113, 20, 13, STONE);
        self.rect(M - 12, 116, 24, 3, BEAM);
        for d in [-1, 1] {
            self.oval(M + d * 38, 95, 7, 5, CRYSTAL);
            self.rect(M + d * 54 - 5, 92, 10, 18, STONE);
        }
        self.prop(Prop::Chest, M - 20, 113);
        self.prop(Prop::Urn, M + 18, 113);
        for x in [30, 226] {
            self.prop(Prop::Boulder, x, y0);
        }
        self.heap(38, 20, 8, GRAVEL);
        self.heap(218, 20, 8, GRAVEL);
    }

    /// A ship, broken open where it lies.
    fn wreck(&mut self) {
        let y0 = self.floor;
        self.rect(WALL + 6, 50, ROOM_W - 2 * WALL - 12, y0 - 50, EMPTY);
        self.ops.push(Op::Bowl(M, 106, 82, 60, WOOD));
        self.ops.push(Op::Bowl(M, 100, 76, 60, EMPTY));
        self.rect(M - 50, y0 - 5, 100, 5, WOOD);
        // Bow and stern stand higher.
        self.limb((50, 112), (34, 88), (3.0, 2.0), WOOD);
        self.limb((206, 112), (217, 84), (4.0, 3.0), WOOD);
        self.rect(192, 84, 26, 4, WOOD);
        // The holes that sank it, big enough to walk through.
        self.rect(36, y0 - 33, 48, 28, EMPTY);
        self.rect(172, y0 - 33, 48, 28, EMPTY);
        self.fill(62, 114, 38, 4, BEAM);
        self.fill(124, 114, 72, 4, BEAM);
        for x in [70, 146, 186] {
            self.fill(x, 118, 3, y0 - 118, BEAM);
        }
        self.limb((116, y0 - 5), (110, 40), (3.0, 1.6), BEAM);
        self.limb((84, 60), (138, 52), (1.4, 1.4), BEAM);
        self.fill(92, 60, 14, 32, LINEN);
        self.fill(118, 56, 16, 26, LINEN);
        self.prop(Prop::Chest, 180, 114);
        self.prop(Prop::Barrel, 100, y0 - 5);
        self.prop(Prop::Barrel, 160, y0 - 5);
        self.prop(Prop::Crate, 140, y0 - 5);
        self.rope(120);
    }

    /// A stone from the sky in its crater, with something bright inside.
    fn meteor(&mut self) {
        let y0 = self.floor;
        self.pits = true;
        self.rect(WALL + 8, 70, ROOM_W - 2 * WALL - 16, y0 - 70, EMPTY);
        let seed = self.r.next();
        self.ops.push(Op::Tear(M, 7, 15, 60, seed));
        self.ops.push(Op::Bowl(M, y0 - 1, 66, 24, OBSIDIAN));
        self.ops.push(Op::Bowl(M, y0 - 1, 60, 19, EMPTY));
        for d in [-1, 1] {
            self.heap(M + d * 74, 15, 9, GRAVEL);
            self.ops.push(Op::Bowl(M + d * 30, y0 + 12, 8, 6, LAVA));
        }
        self.oval(M, y0 + 4, 21, 17, BASALT);
        self.oval(M, y0 + 4, 14, 11, ORE);
        self.oval(M, y0 + 4, 8, 6, CRYSTAL);
        self.prop(Prop::Boulder, 36, y0);
        self.prop(Prop::Boulder, 222, y0);
    }

    /// Glass as high as the room, with sand running through it onto gold.
    fn hourglass(&mut self) {
        let y0 = self.floor;
        for x in [M - 36, M + 32] {
            self.fill(x, CEIL - 2, 4, y0 - CEIL + 2, BEAM);
        }
        self.rect(M - 38, 25, 76, 5, BRASS);
        self.rect(M - 38, 122, 76, 5, BRASS);
        for y in [52, 100] {
            self.oval(M, y, 29, 25, GLASS);
        }
        self.oval(M, 52, 26, 22, EMPTY);
        self.oval(M, 100, 26, 22, EMPTY);
        self.rect(M - 1, 70, 3, 12, EMPTY);
        self.fill(M - 26, 50, 53, 25, SAND);
        self.ops.push(Op::Heap(M, 121, 22, 12, COIN));
        for (x, p) in [(46, Prop::Statue), (210, Prop::Statue), (62, Prop::Urn), (194, Prop::Urn)] {
            self.prop(p, x, y0);
        }
    }

    /// A tank of glass on a frame, with a chest that sank in it.
    fn glass_tank(&mut self) {
        let y0 = self.floor;
        let (x, w, top, low) = (M - 48, 96, 62, 118);
        self.rect(x, top, w, low - top, GLASS);
        self.rect(x + 4, top - 1, w - 8, low - top - 3, EMPTY);
        self.rect(x + 4, top + 4, w - 8, low - top - 8, WATER);
        self.rect(x - 2, low, w + 4, 4, IRON);
        for d in [4, w / 2, w - 7] {
            self.fill(x + d, low + 4, 3, y0 - low - 4, GRATE);
        }
        // Weeds and coral.
        for (d, len) in [(10, 24), (18, 34), (70, 28), (84, 18)] {
            self.rect(x + d, low - 4 - len, 2, len, VINE);
        }
        self.ops.push(Op::Spike(x + 28, low - 4, 5, -13, CRYSTAL));
        self.ops.push(Op::Spike(x + 62, low - 4, 4, -9, CRYSTAL));
        self.rect(x + 34, low - 7, 26, 3, COIN);
        self.prop(Prop::Chest, x + 47, low - 8);
        self.gallery(20, 44, 121);
        self.prop(Prop::Crate, 42, 121);
        self.prop(Prop::Statue, 214, y0);
    }

    /// A tent, a fire, and everything that its owner had.
    fn camp(&mut self) {
        let y0 = self.floor;
        // Thatch, on two poles: one walks in under it.
        self.ops.push(Op::Spike(86, y0, 27, -38, STRAW));
        self.ops.push(Op::Spike(86, y0, 15, -24, EMPTY));
        self.limb((60, y0), (88, y0 - 42), (1.2, 1.2), BEAM);
        self.limb((112, y0), (84, y0 - 42), (1.2, 1.2), BEAM);
        self.fill(72, y0 - 3, 28, 3, STRAW);
        self.prop(Prop::Brazier, 138, y0);
        self.ops.push(Op::Heap(166, y0, 13, 5, BONE));
        for (dx, dy) in [(28, 0), (44, 0)] {
            let t = any_tool(self.r);
            self.put(Thing::Tool(t), 138 + dx, y0 - 8 + dy);
        }
        self.put(Thing::Potion, 92, y0 - 4);
        self.prop(Prop::Crate, 206, y0);
        self.prop(Prop::Barrel, 222, y0);
        self.prop(Prop::Crate, 207, y0 - 17);
        self.put(Thing::Torch, 86, y0 - 46);
    }

    /// Five chests in a row. One of them is one.
    fn chests(&mut self) {
        let y0 = self.floor;
        let real = self.r.range(0, 4);
        for k in 0..5 {
            let x = 48 + k * 40;
            self.rect(x - 13, y0 - 5, 26, 5, STONE);
            if k == real {
                self.prop(Prop::Chest, x, y0 - 5);
                self.ops.push(Op::Heap(x, y0 - 5, 12, 3, COIN));
            } else {
                self.put(Thing::Foe(Foe::Mimic), x, y0 - 5);
            }
        }
        for x in [68, 188] {
            self.lamp(x);
        }
    }

    /// A lamp over a fuse, a fuse to a keg, a keg by a vault.
    fn contraption(&mut self) {
        let y0 = self.floor;
        // The vault is where nobody comes in, if there is such a side.
        let flip = self.way(RIGHT) && !self.way(LEFT);
        let fx = |x: i32| if flip { ROOM_W - x } else { x };
        let fw = |x: i32, w: i32| if flip { ROOM_W - x - w } else { x };
        self.rect(fw(172, 54), y0 - 38, 54, 38, IRON);
        self.rect(fw(172, 48), y0 - 32, 48, 32, EMPTY);
        self.rect(fw(172, 6), y0 - 32, 6, 32, BRICK);
        self.prop(Prop::Chest, fx(204), y0);
        self.ops.push(Op::Heap(fx(202), y0, 16, 6, COIN));
        self.fill(fw(36, 112), y0 - 2, 112, 2, NITRE);
        self.prop(Prop::Keg, fx(150), y0);
        self.prop(Prop::Keg, fx(163), y0);
        self.hang(fx(40), 62, Load::Prop(Prop::Brazier));
        // Somewhere to see it from.
        self.slung(fw(66, 46), 46, 119, IRON);
        self.prop(Prop::Boulder, fx(196), y0 - 38);
    }

    /// A hall with all its furniture on the ceiling.
    fn inverted(&mut self) {
        let y0 = self.floor;
        // A table, chairs, a carpet and shelves, all of them hanging down.
        self.rect(40, CEIL - 2, 176, 5, LINEN);
        self.fill(96, CEIL + 18, 64, 3, BEAM);
        for x in [100, 153] {
            self.fill(x, CEIL - 2, 3, 20, BEAM);
        }
        for x in [82, 168] {
            self.fill(x, CEIL + 10, 9, 2, BEAM);
            self.fill(x, CEIL - 2, 2, 12, BEAM);
            self.fill(x + 7, CEIL - 2, 2, 12, BEAM);
            self.fill(if x < M { x } else { x + 7 }, CEIL + 12, 2, 12, BEAM);
        }
        for x in [36, 208] {
            // Statues, on their heads.
            self.rect(x, CEIL - 2, 14, 6, STONE);
            self.rect(x + 2, CEIL + 4, 10, 14, STONE);
            self.oval(x + 7, CEIL + 21, 4, 4, STONE);
        }
        // Lamps that stand up on their chains, and doors under the roof.
        for x in [66, 190] {
            self.fill(x - 1, y0 - 44, 3, 44, GRATE);
            self.fill(x - 9, y0 - 46, 19, 3, GRATE);
            self.prop(Prop::Brazier, x, y0 - 46);
        }
        self.slung(M - 18, 36, 78, BEAM);
        self.prop(Prop::Chest, M, 78);
        self.rope(M + 26);
    }

    /// A kettle one could swim in, and the cook.
    fn kitchen(&mut self) {
        let y0 = self.floor;
        self.rect(WALL + 6, 60, ROOM_W - 2 * WALL - 12, y0 - 60, EMPTY);
        self.pits = true;
        self.rect(M - 20, y0, 40, 14, OBSIDIAN);
        self.rect(M - 16, y0, 32, 10, EMPTY);
        self.rect(M - 16, y0 + 5, 32, 5, LAVA);
        self.rect(M - 16, y0, 32, 3, GRATE);
        self.ops.push(Op::Bowl(M, 84, 38, 38, IRON));
        self.ops.push(Op::Bowl(M, 84, 33, 33, EMPTY));
        self.ops.push(Op::Bowl(M, 90, 30, 27, BLOOD));
        self.rect(M - 41, 82, 9, 4, IRON);
        self.rect(M + 32, 82, 9, 4, IRON);
        for x in [M - 30, M + 27] {
            self.fill(x, 86, 3, y0 - 86, GRATE);
        }
        // A spoon to match, and a table.
        self.limb((M + 8, 104), (M + 34, 50), (1.8, 1.8), BEAM);
        self.fill(22, 118, 56, 5, BEAM);
        for x in [26, 70] {
            self.fill(x, 123, 4, y0 - 123, BEAM);
        }
        self.prop(Prop::Urn, 34, 118);
        self.ops.push(Op::Heap(58, 118, 14, 7, BONE));
        self.ops.push(Op::Heap(222, y0, 18, 9, BONE));
        self.prop(Prop::Chest, 46, y0);
        self.put(Thing::Foe(Foe::Troll), 200, y0);
    }

    /// A pool with coins at the bottom, and a fountain that heals.
    fn wishes(&mut self) {
        let y0 = self.floor;
        self.pool(52, 104, 27, WATER);
        self.fill(54, y0 + 23, 100, 3, COIN);
        for x in [78, 118] {
            self.rect(x, y0, 13, 30, STONE);
        }
        self.prop(Prop::Statue, 84, y0);
        self.rect(178, y0 - 4, 52, 4, STONE);
        self.put(Thing::Site(SiteKind::Fountain), 204, y0 - 4);
        self.vines((60, 150), 5);
        self.put(Thing::Torch, 104, 92);
    }

    /// A trader who does not want to be found.
    fn market(&mut self) {
        let y0 = self.floor;
        self.put(Thing::Site(SiteKind::Shop), 176, y0);
        self.put(Thing::Site(SiteKind::Cache), 78, y0 - 4);
        self.rect(62, y0 - 4, 32, 4, STONE);
        for x in [48, 104, 140, 212] {
            self.fill(x, CEIL - 2, 3, 74, LINEN);
        }
        self.gallery(24, 40, 121);
        self.prop(Prop::Barrel, 36, 121);
        self.prop(Prop::Crate, 218, y0);
        self.prop(Prop::Crate, 220, y0 - 17);
        for x in [146, 206] {
            self.put(Thing::Torch, x, 110);
        }
    }

    /// A board, some of its pieces, and those who took over from the others.
    fn chess(&mut self) {
        let y0 = self.floor;
        for k in 0..13 {
            let m = if k % 2 == 0 { BONE } else { OBSIDIAN };
            self.rect(24 + k * 16, y0, 16, 8, m);
        }
        for x in [48, 80, 176, 208] {
            self.prop(Prop::Statue, x, y0);
        }
        self.put(Thing::Foe(Foe::Guard), 112, y0);
        self.put(Thing::Foe(if self.lay.depth < 3 { Foe::Skeleton } else { Foe::Guard }), 144, y0);
        self.slung(M - 26, 52, 80, STONE);
        self.prop(Prop::Chest, M, 80);
        self.rope(M - 38);
    }

    /// A weapon's worth, stuck in a stone under a shaft of light.
    fn relic_mound(&mut self) {
        let y0 = self.floor;
        for (hw, up) in [(56, 7), (42, 14), (28, 21)] {
            self.rect(M - hw, y0 - up, 2 * hw, 7, STONE);
        }
        self.put(Thing::Site(SiteKind::Armory), M, y0 - 21);
        for d in [-22, -8, 8, 22] {
            self.ops.push(Op::Spike(M + d, CEIL - 2, 6, 34 - d.abs() / 2, CRYSTAL));
        }
        for d in [-1, 1] {
            self.prop(Prop::Statue, M + d * 49, y0 - 7);
            self.rect(M + d * 90 - 6, y0 - 14, 12, 14, STONE);
            self.prop(Prop::Brazier, M + d * 90, y0 - 14);
        }
        self.guard(M - 72, y0);
    }
}
