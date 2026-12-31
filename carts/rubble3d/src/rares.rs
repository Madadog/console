//! Rooms that are met once in a while, in any dungeon, as in RUBBLE: a garden, a
//! wreck, a stone head as high as the room. Each stands in the middle of a room
//! of its own, with a way all round it, and says something the first time that
//! one walks in.

use super::own::Extra;
use super::*;
use crate::kinds::ELITES;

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
const ODDS: i32 = 45;

impl Rare {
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

    /// Whether a layer may have it, by the number of its biome.
    fn fits(self, biome: usize, depth: u32) -> bool {
        const CAVERNS: usize = 1;
        const SUNKEN: usize = 2;
        const FOUNDRY: usize = 3;
        const OSSUARY: usize = 4;
        const GLACIAL: usize = 5;
        const FUNGAL: usize = 6;
        const CLOCKWORKS: usize = 7;
        const BURIED: usize = 8;
        match self {
            Rare::Wreck => matches!(biome, CAVERNS | SUNKEN | GLACIAL | BURIED | FUNGAL),
            Rare::Hourglass => matches!(biome, 0 | OSSUARY | CLOCKWORKS | BURIED),
            Rare::Tank => !matches!(biome, FOUNDRY | CAVERNS | BURIED),
            Rare::Kitchen => depth > 2 && !matches!(biome, SUNKEN | CLOCKWORKS),
            Rare::Chests | Rare::Market | Rare::Relic => depth > 1,
            Rare::Garden => biome != FOUNDRY,
            _ => true,
        }
    }

    /// Which one a layer has, if it has any: in one run none comes twice until
    /// most of them have been.
    pub fn of(biome: usize, depth: u32, seed: u32) -> Option<Rare> {
        if (hash(depth as i32, seed as i32, 0x4A4E) >> 5) as i32 % 100 >= ODDS {
            return None;
        }
        let mut deck = RARES;
        mix(&mut Rng::new(seed as u64 * 53 + 11), &mut deck);
        (0..deck.len()).map(|i| deck[(depth as usize * 3 + i) % deck.len()]).find(|r| r.fits(biome, depth))
    }

    /// Dug out rather than built.
    pub(super) fn is_cave(self) -> bool {
        matches!(self, Rare::Garden | Rare::Hoard | Rare::Wreck | Rare::Meteor | Rare::Kitchen)
    }

    /// Foes there, next to any other room.
    pub(super) fn foes(self) -> f32 {
        match self {
            Rare::Garden | Rare::Camp | Rare::Market | Rare::Wishes | Rare::Chests | Rare::Kitchen => 0.0,
            Rare::Hoard | Rare::Relic => 0.6,
            _ => 0.9,
        }
    }
}

/// In terms of the middle of a room, on its floor.
#[derive(Clone, Copy)]
struct Hub {
    x: i32,
    y: i32,
    z: i32,
    h: i32,
}

impl Hub {
    fn v(&self, x: i32, y: i32, z: i32) -> V3 {
        v3((self.x + x) as f32, (self.y + y) as f32, (self.z + z) as f32)
    }
}

impl Mason<'_> {
    fn cube(&mut self, o: &Hub, a: Cell, b: Cell, m: Mat) {
        self.fill([o.x + a[0], o.y + a[1], o.z + a[2]], [o.x + b[0], o.y + b[1], o.z + b[2]], m);
    }
    fn ball(&mut self, o: &Hub, [x, y, z]: Cell, r: [f32; 3], m: Mat) {
        self.lump(o.x + x, o.y + y, o.z + z, r, m, |_| true);
    }
    fn limb(&mut self, o: &Hub, a: Cell, b: Cell, r: f32, m: Mat) {
        self.beam(o.v(a[0], a[1], a[2]), o.v(b[0], b[1], b[2]), r, m);
    }
    fn give(&mut self, o: &Hub, [x, y, z]: Cell, e: Extra) {
        self.extras.push((e, o.v(x, y, z)));
    }
    /// What pours, heaped up as steep as it stays.
    fn pile(&mut self, o: &Hub, x: i32, z: i32, r: i32, high: i32, m: Mat) {
        for dz in -r..=r {
            for dx in -r..=r {
                let up = ((1.0 - ((dx * dx + dz * dz) as f32).sqrt() / r as f32) * high as f32).ceil() as i32;
                for y in 0..up {
                    if self.at(o.x + x + dx, o.y + y, o.z + z + dz) == AIR {
                        self.put(o.x + x + dx, o.y + y, o.z + z + dz, m);
                    }
                }
            }
        }
    }
    /// Even ground in a cave, and air over it.
    fn clear(&mut self, o: &Hub, r: f32, high: i32, m: Mat) {
        self.drum(o.x, o.z, o.y - 7, o.y, r, m);
        self.drum(o.x, o.z, o.y, o.y + high, r, AIR);
    }
    /// Someone strong stands guard, on layers where there are such.
    fn sentinel(&mut self, o: &Hub, at: Cell, depth: u32) {
        let e = self.rng.pick(&ELITES);
        let k = if depth < 3 { Kind::Brute } else { Kind::Golem };
        self.give(o, at, if depth < 2 { Extra::Foe(Some(k)) } else { Extra::Elite(k, e) });
    }
    /// Boxes, pots and barrels in the corners.
    fn corners(&mut self, o: &Hub, far: i32) {
        for (x, z) in [(-1, -1), (1, -1), (1, 1), (-1, 1)] {
            let (x, z) = (o.x + x * far, o.z + z * far);
            match self.rng.int(0, 4) {
                0 => self.stack(x, o.y, z),
                1 => self.barrel(x, o.y, z),
                2 => [(-4, 2), (3, 4), (2, -4)].iter().for_each(|&(a, c)| self.pot(x + a, o.y, z + c)),
                _ => self.brazier(x, o.y, z),
            }
        }
    }

    pub(super) fn rare(&mut self, p: &Place, kind: Rare, depth: u32) {
        let o = &Hub { x: p.cx, y: p.f, z: p.cz, h: p.h };
        if !p.cave && !matches!(kind, Rare::Colossus | Rare::Contraption) {
            self.galleries(p);
        }
        match kind {
            Rare::Garden => {
                for (at, k) in [([-20, 1, 24], Kind::Deer), ([-34, 1, 12], Kind::Deer), ([16, 1, -34], Kind::Hare), ([-60, 1, -8], Kind::Hare)] {
                    self.give(o, at, Extra::Foe(Some(k)));
                }
                self.clear(o, 84.0, 40, MOSS);
                self.drum(o.x, o.z, o.y - 7, o.y - 2, 82.0, DIRT);
                for k in 0..11 {
                    // A sky of crystals.
                    let (s, c) = (k as f32 * 2.4).sin_cos();
                    let far = 14.0 + k as f32 * 6.5;
                    let (x, z) = (o.x + (c * far) as i32, o.z + (s * far) as i32);
                    let (top, long) = (self.roof(x, o.y + 45, z), self.rng.int(14, 32));
                    for t in 0..long + 2 {
                        self.drum(x, z, top + 2 - t, top + 3 - t, 5.0 * (1.0 - t as f32 / (long + 2) as f32) + 0.4, CRYSTAL);
                    }
                }
                self.ball(o, [44, 0, 38], [24.0, 6.0, 20.0], CLAY);
                self.ball(o, [44, 0, 38], [22.0, 5.0, 18.0], WATER);
                self.cube(o, [18, -1, 16], [70, 8, 60], AIR);
                for (x, z, high) in [(-46, -40, 52), (48, -46, 40), (-38, 50, 34)] {
                    let lean = self.rng.int(-6, 7);
                    self.limb(o, [x, -3, z], [x + lean, high, z - lean], 3.4, BEAM);
                    for k in 0..5 {
                        let a = k as f32 * 1.26 + x as f32;
                        let (ex, ez) = ((a.cos() * 17.0) as i32, (a.sin() * 17.0) as i32);
                        let up = high + self.rng.int(4, 14);
                        self.limb(o, [x + lean, high - 8, z - lean], [x + lean + ex, up, z - lean + ez], 1.4, BEAM);
                        self.lump(o.x + x + lean + ex, o.y + up + 3, o.z + z - lean + ez, [12.0, 7.0, 12.0], VINE, |m| m == AIR);
                    }
                    self.lump(o.x + x + lean, o.y + high + 12, o.z + z - lean, [14.0, 8.0, 14.0], VINE, |m| m == AIR);
                }
                for _ in 0..900 {
                    let (x, z) = (o.x + self.rng.int(-80, 81), o.z + self.rng.int(-80, 81));
                    if self.at(x, o.y - 1, z) != MOSS || self.at(x, o.y, z) != AIR {
                        continue;
                    }
                    let tall = self.rng.int(1, 4);
                    self.fill([x, o.y, z], [x + 1, o.y + tall, z + 1], VINE);
                    if tall == 3 {
                        let m = self.rng.pick(&[FUNGUS, GLOWCAP, CLOTH]);
                        self.fill([x, o.y + 3, z], [x + 1, o.y + 4, z + 1], m);
                    }
                }
                self.give(o, [-20, 2, 22], Extra::Loot(Loot::Heart));
                self.give(o, [24, 2, -30], Extra::Loot(Loot::Heart));
            }
            Rare::Hoard => {
                self.clear(o, 82.0, 64, self.b.floor);
                self.pile(o, 0, 0, 40, 16, GRAVEL);
                for _ in 0..9 {
                    let (x, z) = (self.rng.int(-26, 27), self.rng.int(-26, 27));
                    let up = (16.0 * (1.0 - ((x * x + z * z) as f32).sqrt() / 40.0)) as i32;
                    self.ball(o, [x, up - 1, z], [3.0, 2.0, 3.0], GOLD);
                    self.give(o, [x + 5, up + 5, z], Extra::Loot(Loot::Coins(4 + depth)));
                }
                // Ribs that arch over the heap, a spine along the top, the skull.
                for (k, tall) in [40, 50, 55, 52, 42, 30].into_iter().enumerate() {
                    let x = -44 + k as i32 * 17;
                    for s in [-1, 1] {
                        self.limb(o, [x, -2, s * 44], [x - 4, tall / 2, s * 42], 2.0, BONE);
                        self.limb(o, [x - 4, tall / 2, s * 42], [x, tall - 4, s * 24], 2.4, BONE);
                        self.limb(o, [x, tall - 4, s * 24], [x + 3, tall, 0], 2.6, BONE);
                    }
                }
                for (a, b) in [([-70, 6, 0], [-41, 40, 0]), ([-41, 40, 0], [-7, 55, 0]), ([-7, 55, 0], [27, 42, 0]), ([27, 42, 0], [56, 14, 0])] {
                    self.limb(o, a, b, 3.4, BONE);
                }
                self.ball(o, [68, 11, 0], [17.0, 11.0, 12.0], BONE);
                self.ball(o, [70, 3, 0], [15.0, 5.0, 8.0], AIR);
                for s in [-1, 1] {
                    self.ball(o, [72, 14, s * 10], [4.0, 4.0, 4.0], AIR);
                    self.limb(o, [60, 18, s * 7], [44, 32, s * 13], 1.6, BONE);
                }
                self.cube(o, [-6, 13, -5], [6, 16, 5], STONE);
                self.give(o, [0, 16, 0], Extra::Chest);
                self.sentinel(o, [-62, 1, 34], depth);
            }
            Rare::Colossus => {
                self.ball(o, [0, 52, 0], [42.0, 58.0, 46.0], STONE);
                self.cube(o, [-34, 0, -38], [34, 44, 38], STONE);
                // Brow, nose, lips and ears; it looks along -z.
                self.cube(o, [-34, 72, -48], [34, 79, -30], STONE);
                self.cube(o, [-6, 48, -58], [6, 74, -36], STONE);
                self.cube(o, [-18, 43, -47], [18, 47, -30], CLAY);
                for s in [-1, 1] {
                    self.ball(o, [s * 17, 65, -40], [8.0, 6.0, 7.0], MARBLE);
                    self.ball(o, [s * 17, 65, -45], [4.0, 4.0, 4.0], CRYSTAL);
                    self.cube(o, [s * 42 - 5, 48, -9], [s * 42 + 5, 72, 9], STONE);
                }
                self.cube(o, [-38, 102, -38], [38, 107, 38], self.b.trim);
                // Two ways through the neck, stairs up, and a chamber behind the
                // eyes.
                self.cube(o, [-60, 0, -15], [60, 34, 15], AIR);
                self.cube(o, [-15, 0, -60], [15, 34, 60], AIR);
                self.ball(o, [0, 62, 0], [30.0, 24.0, 32.0], AIR);
                self.cube(o, [-32, 34, -34], [32, 52, 34], STONE);
                self.drum(o.x, o.z, o.y + 30, o.y + 54, 14.0, AIR);
                self.helix(o.x, o.z, 13.0, o.y, o.y + 52, STONE, self.b.trim);
                self.give(o, [0, 52, 22], Extra::Chest);
                self.give(o, [-20, 54, 0], Extra::Loot(Loot::Coins(6)));
                self.give(o, [20, 54, 0], Extra::Loot(Loot::Heart));
                self.pot(o.x - 19, o.y + 52, o.z + 8);
                self.corners(o, 84);
            }
            Rare::Wreck => {
                self.clear(o, 86.0, 80, self.b.floor);
                let hull = |m: &mut Self, r: [f32; 3], up: i32, stuff: Mat| {
                    m.lump(o.x, o.y + up, o.z, r, stuff, |_| true);
                };
                hull(self, [80.0, 42.0, 30.0], 40, WOOD);
                hull(self, [77.0, 39.0, 27.5], 40, AIR);
                self.cube(o, [-86, 41, -34], [86, 90, 34], AIR);
                // A flat bottom, ribs, and what is left of the deck.
                self.cube(o, [-46, 0, -13], [46, 2, 13], WOOD);
                for x in (-60..=60).step_by(20) {
                    for s in [-1, 1] {
                        let wide = (27.0 * (1.0 - (x as f32 / 80.0).powi(2)).sqrt()) as i32;
                        self.limb(o, [x, 3, s * wide / 2], [x, 22, s * (wide - 3)], 1.4, BEAM);
                        self.limb(o, [x, 22, s * (wide - 3)], [x, 47, s * wide], 1.4, BEAM);
                    }
                }
                for z in -26..26i32 {
                    let far = (77.0 * (1.0 - (z as f32 / 27.5).powi(2)).max(0.0).sqrt()) as i32;
                    self.cube(o, [6, 34, z], [far, 36, z + 1], WOOD);
                    self.cube(o, [-far, 34, z], [-38, 36, z + 1], WOOD);
                }
                // The holes that sank it, big enough to walk through.
                for (x, z) in [(-28, -34), (28, 34), (-26, 32), (34, -32)] {
                    self.ball(o, [x, 12, z], [17.0, 18.0, 18.0], AIR);
                }
                self.limb(o, [78, 36, 0], [92, 62, 0], 2.6, BEAM);
                self.limb(o, [-76, 36, 0], [-86, 66, 0], 3.2, BEAM);
                let top = (o.h - 12).min(96);
                self.limb(o, [-4, 2, 0], [2, top, 6], 3.0, BEAM);
                self.limb(o, [1, 78, -30], [1, 82, 40], 1.6, BEAM);
                self.cube(o, [1, 50, -26], [2, 79, -5], CLOTH);
                self.cube(o, [1, 58, 14], [2, 81, 36], CLOTH);
                // Steps up to the deck.
                for k in 0..11 {
                    self.cube(o, [2 - k * 3, 2, -8], [5 - k * 3, 35 - k * 3, 4], WOOD);
                }
                // Lanterns that still burn.
                for (x, y, z) in [(84, 50, 0), (-80, 52, 0), (4, 30, 8), (-30, 25, -20)] {
                    self.cube(o, [x - 2, y - 1, z - 2], [x + 2, y, z + 2], IRON);
                    self.cube(o, [x - 1, y, z - 1], [x + 1, y + 4, z + 1], TORCH);
                }
                self.give(o, [48, 36, 0], Extra::Chest);
                self.barrel(o.x + 26, o.y + 2, o.z + 6);
                self.barrel(o.x + 38, o.y + 2, o.z - 5);
                self.stack(o.x - 36, o.y + 2, o.z + 4);
                self.give(o, [30, 38, 8], Extra::Loot(Loot::Coins(5)));
            }
            Rare::Meteor => {
                self.clear(o, 84.0, 60, self.b.floor);
                self.drum(o.x, o.z, o.y - 9, o.y + 5, 60.0, OBSIDIAN);
                for k in 0..6 {
                    // Up on its rim and down again, by steps.
                    self.drum(o.x, o.z, o.y + 3 - k * 2, o.y + 6, 57.0 - k as f32 * 6.0, AIR);
                    self.drum(o.x, o.z, o.y - 9, o.y + 1 - k * 2, 57.0 - k as f32 * 6.0, OBSIDIAN);
                }
                for k in 0..4 {
                    // Gaps in the rim, where the ways are.
                    let (s, c) = (k as f32 * std::f32::consts::FRAC_PI_2).sin_cos();
                    let (x, z) = ((c * 56.0) as i32, (s * 56.0) as i32);
                    self.cube(o, [x - 14, 0, z - 14], [x + 14, 6, z + 14], AIR);
                    let (x, z) = ((c - s) * 24.0, (s + c) * 24.0);
                    self.ball(o, [x as i32, -7, z as i32], [6.0, 3.0, 6.0], LAVA);
                }
                self.ball(o, [0, 6, 0], [21.0, 18.0, 21.0], BASALT);
                self.ball(o, [0, 6, 0], [15.0, 13.0, 15.0], ORE);
                self.ball(o, [0, 6, 0], [9.0, 8.0, 9.0], CRYSTAL);
                self.ball(o, [0, 6, 0], [4.0, 4.0, 4.0], GOLD);
                for _ in 0..12 {
                    let a = self.rng.between(0.0, 6.28);
                    let far = self.rng.between(62.0, 80.0);
                    let r = self.rng.between(2.0, 6.0);
                    self.ball(o, [(a.cos() * far) as i32, 1, (a.sin() * far) as i32], [r, r, r], BASALT);
                }
                if o.y == FLOORS[1] {
                    // The way it came.
                    for k in 0..16 {
                        self.drum(o.x + k / 2, o.z + k / 3, o.y + o.h - 4 + k, o.y + o.h - 3 + k, 21.0 - k as f32, AIR);
                    }
                }
            }
            Rare::Hourglass => {
                let high = 98;
                for (y, r) in [(0, 40.0), (high - 5, 36.0)] {
                    self.drum(o.x, o.z, o.y + y, o.y + y + 5, r, COPPER);
                }
                for (x, z) in [(-24, -24), (24, -24), (24, 24), (-24, 24)] {
                    self.drum(o.x + x, o.z + z, o.y + 5, o.y + high - 5, 2.6, BEAM);
                }
                self.cube(o, [-2, high, -2], [2, o.h + 2, 2], CHAIN);
                for y in [27, 71] {
                    self.ball(o, [0, y, 0], [27.0, 23.5, 27.0], GLASS);
                }
                for y in [27, 71] {
                    self.ball(o, [0, y, 0], [24.5, 21.0, 24.5], AIR);
                }
                self.drum(o.x, o.z, o.y + 45, o.y + 54, 1.6, AIR);
                for y in 50..72 {
                    let r = 24.5 * (1.0 - ((y - 71) as f32 / 21.0).powi(2)).max(0.0).sqrt();
                    self.drum(o.x, o.z, o.y + y, o.y + y + 1, r, SAND);
                }
                for k in 0..5 {
                    let (s, c) = (k as f32 * 1.26).sin_cos();
                    let at = [(c * 9.0) as i32, 8, (s * 9.0) as i32];
                    self.ball(o, at, [3.0, 2.0, 3.0], GOLD);
                    self.give(o, [at[0], 11, at[2]], Extra::Loot(Loot::Coins(6 + depth)));
                }
                for (x, z) in [(-62, -62), (62, -62), (62, 62), (-62, 62)] {
                    self.idol(o.x + x, o.y, o.z + z, self.b.trim, MARBLE);
                }
            }
            Rare::Tank => {
                let (x, z, low, top) = (50, 30, 32, 82);
                for (a, c) in [(-x, -z), (x - 5, -z), (-x, z - 5), (x - 5, z - 5), (-3, -z), (-3, z - 5)] {
                    self.cube(o, [a, 0, c], [a + 5, low, c + 5], IRON);
                }
                self.cube(o, [-x - 2, low, -z - 2], [x + 2, low + 4, z + 2], IRON);
                self.cube(o, [-x, low + 4, -z], [x, top, z], GLASS);
                self.cube(o, [-x + 2, low + 4, -z + 2], [x - 2, top, z - 2], AIR);
                self.cube(o, [-x + 2, low + 4, -z + 2], [x - 2, top - 6, z - 2], WATER);
                for (a, c) in [(-x - 1, -z - 1), (x - 1, -z - 1), (-x - 1, z - 1), (x - 1, z - 1)] {
                    self.cube(o, [a, low, c], [a + 2, top + 2, c + 2], IRON);
                }
                for _ in 0..16 {
                    let (a, c) = (self.rng.int(-x + 5, x - 5), self.rng.int(-z + 5, z - 5));
                    let long = self.rng.int(10, 38);
                    self.cube(o, [a, low + 4, c], [a + 1, low + 4 + long, c + 1], VINE);
                }
                for (a, c) in [(-30, 12), (34, -10), (18, 16)] {
                    self.limb(o, [a, low + 3, c], [a + 6, low + 18, c - 4], 2.2, CRYSTAL);
                    self.limb(o, [a + 2, low + 8, c], [a - 7, low + 16, c + 3], 1.4, CRYSTAL);
                }
                self.give(o, [0, low + 4, 0], Extra::Chest);
                for a in [-18, 18] {
                    self.give(o, [a, low + 6, 4], Extra::Loot(Loot::Coins(6)));
                }
                self.corners(o, 74);
            }
            Rare::Camp => {
                // A tent of cloth on poles, a fire with logs round it, and all that
                // its owner had.
                for k in 0..26 {
                    for s in [-1, 1] {
                        self.cube(o, [-66, k, -44 + s * (24 - k)], [-28, k + 2, -44 + s * (24 - k) + 1], CLOTH);
                    }
                }
                self.cube(o, [-66, 0, -66], [-65, 1, -22], AIR);
                for x in [-64, -31] {
                    self.cube(o, [x, 0, -45], [x + 2, 25, -43], BEAM);
                }
                self.cube(o, [-62, 0, -40], [-36, 2, -29], CLOTH);
                self.cube(o, [-62, 2, -40], [-55, 4, -29], FIRN);
                let fire = [34, 34];
                self.drum(o.x + fire[0], o.z + fire[1], o.y, o.y + 2, 9.0, STONE);
                self.drum(o.x + fire[0], o.z + fire[1], o.y + 1, o.y + 2, 7.0, ASH);
                for k in 0..5 {
                    let (s, c) = (k as f32 * 1.26).sin_cos();
                    self.limb(o, [fire[0] + (c * 6.0) as i32, 2, fire[1] + (s * 6.0) as i32], [fire[0], 10, fire[1]], 1.0, BEAM);
                }
                self.cube(o, [fire[0] - 2, 2, fire[1] - 2], [fire[0] + 2, 6, fire[1] + 2], TORCH);
                self.limb(o, [18, 3, 50], [30, 3, 58], 3.0, BEAM);
                self.limb(o, [54, 3, 22], [56, 3, 42], 3.0, BEAM);
                self.ball(o, [40, 0, 56], [6.0, 3.0, 5.0], BONE);
                for (x, z) in [(26, 22), (46, 40)] {
                    let t = self.rng.pick(&crate::arms::TOOLS);
                    self.give(o, [x, 3, z], Extra::Loot(Loot::Tool(t)));
                }
                self.give(o, [-46, 4, -34], Extra::Loot(Loot::Heart));
                self.give(o, [-40, 4, -52], Extra::Loot(Loot::Heart));
                self.stack(o.x - 50, o.y, o.z + 44);
                self.barrel(o.x - 36, o.y, o.z + 52);
                self.table(&Yard { x: o.x + 22, z: o.z - 66, sx: 1, sz: 1, w: 44, d: 44, f: o.y, h: o.h }, 20, 22);
            }
            Rare::Chests => {
                // Five of them in a half circle. One of them is one.
                let real = self.rng.int(0, 5);
                for k in 0..5 {
                    let a = 0.35 + k as f32 * 0.61;
                    let (x, z) = ((a.cos() * 54.0) as i32, (a.sin() * 54.0) as i32);
                    self.drum(o.x + x, o.z + z, o.y, o.y + 3, 11.0, self.b.trim);
                    self.give(o, [x, 3, z], if k == real { Extra::Chest } else { Extra::Foe(Some(Kind::Mimic)) });
                }
                for (x, z) in [(-40, -40), (40, -40), (-74, -20), (74, -20)] {
                    self.brazier(o.x + x, o.y, o.z + z);
                }
                self.ball(o, [0, 0, -50], [9.0, 4.0, 7.0], BONE);
            }
            Rare::Contraption => {
                // A lamp over a fuse, the fuse to two kegs, the kegs by a vault.
                self.cube(o, [30, 0, 30], [76, 34, 76], IRON);
                self.cube(o, [34, 0, 34], [72, 30, 72], AIR);
                self.cube(o, [30, 0, 44], [34, 20, 60], AIR);
                self.cube(o, [30, 0, 44], [32, 20, 60], BRICK);
                self.give(o, [58, 0, 53], Extra::Chest);
                for k in 0..4 {
                    self.give(o, [46 + k * 6, 2, 40], Extra::Loot(Loot::Coins(6 + depth)));
                }
                for (y, z) in [(0, 48), (0, 56), (8, 48), (8, 56), (16, 48), (16, 56)] {
                    self.keg(o.x + 27, o.y + y, o.z + z);
                }
                self.cube(o, [-62, 0, 51], [26, 2, 54], NITRE);
                self.cube(o, [-62, 0, -50], [-59, 2, 54], NITRE);
                self.drum(o.x - 60, o.z - 50, o.y, o.y + 2, 9.0, NITRE);
                let y = 58;
                // No other lamp there, or that would hold this one up.
                self.cube(o, [-76, y, -72], [-32, o.h, -28], AIR);
                self.cube(o, [-65, y, -55], [-55, y + 3, -45], IRON);
                self.cube(o, [-64, y + 3, -54], [-56, y + 7, -46], TORCH);
                self.cube(o, [-61, y, -51], [-59, o.h + 2, -49], CHAIN);
                // Somewhere to see it from.
                self.cube(o, [40, 0, -60], [62, 12, -38], STONE);
                self.cube(o, [40, 0, -66], [62, 6, -60], STONE);
                self.idol(o.x + 53, o.y + 34, o.z + 53, self.b.trim, STONE);
                self.stack(o.x + 84, o.y, o.z - 84);
                self.brazier(o.x - 84, o.y, o.z + 84);
            }
            Rare::Inverted => {
                // A hall with all its furniture on the ceiling.
                let up = |m: &mut Self, a: Cell, b: Cell, stuff: Mat| m.cube(o, [a[0], o.h - b[1], a[2]], [b[0], o.h - a[1], b[2]], stuff);
                up(self, [-9, 0, -90], [9, 1, 90], CLOTH);
                up(self, [-34, 12, 28], [34, 14, 50], WOOD);
                for (x, z) in [(-32, 30), (29, 30), (-32, 45), (29, 45)] {
                    up(self, [x, 0, z], [x + 3, 12, z + 3], BEAM);
                }
                for x in [-24, 0, 24] {
                    for (z, back) in [(16, 14), (58, 66)] {
                        up(self, [x - 4, 7, z], [x + 4, 8, z + 8], WOOD);
                        up(self, [x - 4, 8, back], [x + 4, 19, back + 2], WOOD);
                        for (a, c) in [(-4, 0), (3, 0), (-4, 7), (3, 7)] {
                            up(self, [x + a, 0, z + c], [x + a + 1, 7, z + c + 1], BEAM);
                        }
                    }
                }
                for x in [-64, 58] {
                    up(self, [x, 0, -70], [x + 8, 34, -30], SHELF);
                    for y in [3, 13, 23] {
                        up(self, [if x < 0 { x + 2 } else { x }, y, -68], [if x < 0 { x + 8 } else { x + 6 }, y + 8, -32], AIR);
                        up(self, [if x < 0 { x + 2 } else { x + 3 }, y, -66], [if x < 0 { x + 5 } else { x + 6 }, y + 6, -40], CLOTH);
                    }
                }
                for (x, z) in [(-34, -34), (34, -34)] {
                    // Statues on their heads.
                    up(self, [x - 6, 0, z - 6], [x + 6, 9, z + 6], self.b.trim);
                    up(self, [x - 3, 9, z - 2], [x + 3, 26, z + 2], MARBLE);
                    up(self, [x - 5, 17, z - 2], [x + 5, 25, z + 2], MARBLE);
                    self.ball(o, [x, o.h - 29, z], [3.2, 3.6, 3.2], MARBLE);
                }
                for (x, z) in [(-24, 72), (24, 72), (-24, -60), (24, -60)] {
                    up(self, [x - 3, 0, z - 3], [x + 3, 2, z + 3], self.b.trim);
                    up(self, [x - 1, 0, z - 1], [x + 1, 11, z + 1], IRON);
                    up(self, [x - 3, 11, z - 3], [x + 3, 13, z + 3], IRON);
                    up(self, [x - 2, 13, z - 2], [x + 2, 16, z + 2], TORCH);
                }
                // What ought to hang there stands on the floor.
                for (x, z) in [(-44, 44), (44, 44)] {
                    self.cube(o, [x - 1, 0, z - 1], [x + 1, 34, z + 1], CHAIN);
                    self.cube(o, [x - 11, 34, z - 1], [x + 11, 36, z + 1], IRON);
                    self.cube(o, [x - 1, 34, z - 11], [x + 1, 36, z + 11], IRON);
                    for (a, c) in [(-11, -1), (9, -1), (-1, -11), (-1, 9)] {
                        self.cube(o, [x + a, 30, z + c], [x + a + 2, 34, z + c + 2], TORCH);
                    }
                }
                // And stairs, to the chest there.
                self.helix(o.x + 42, o.z - 42, 15.0, o.y, o.y + 52, STONE, self.b.trim);
                self.cube(o, [16, 50, -52], [31, 52, -32], STONE);
                self.give(o, [23, 52, -42], Extra::Chest);
            }
            Rare::Kitchen => {
                self.clear(o, 82.0, 86, self.b.floor);
                // A fire in a ring of stones, and a kettle one could swim in.
                self.drum(o.x, o.z, o.y - 5, o.y + 5, 25.0, BASALT);
                self.drum(o.x, o.z, o.y - 3, o.y + 5, 21.0, AIR);
                self.drum(o.x, o.z, o.y - 3, o.y + 2, 21.0, LAVA);
                for k in 0..4 {
                    let (s, c) = (k as f32 * 1.571 + 0.785).sin_cos();
                    self.limb(o, [(c * 32.0) as i32, -2, (s * 32.0) as i32], [(c * 27.0) as i32, 34, (s * 27.0) as i32], 2.4, IRON);
                }
                self.ball(o, [0, 44, 0], [36.0, 32.0, 36.0], IRON);
                self.ball(o, [0, 44, 0], [33.0, 29.0, 33.0], AIR);
                self.cube(o, [-40, 48, -40], [40, 80, 40], AIR);
                for y in 15..40 {
                    let r = 33.0 * (1.0 - ((y - 44) as f32 / 29.0).powi(2)).max(0.0).sqrt();
                    self.drum(o.x, o.z, o.y + y, o.y + y + 1, r, BLOOD);
                }
                for s in [-1, 1] {
                    self.cube(o, [s * 38 - 4, 40, -6], [s * 38 + 4, 43, 6], IRON);
                }
                self.limb(o, [10, 22, 4], [38, 76, 12], 2.0, BEAM);
                for (x, z) in [(-14, 6), (6, -16)] {
                    self.ball(o, [x, 40, z], [4.0, 3.0, 4.0], BONE);
                }
                // A table to match, with a way up.
                self.cube(o, [-70, 20, -66], [-34, 23, -34], WOOD);
                for (x, z) in [(-69, -65), (-39, -65), (-69, -39), (-39, -39)] {
                    self.cube(o, [x, 0, z], [x + 4, 20, z + 4], BEAM);
                }
                self.crate_at(o.x - 28, o.y, o.z - 50, 12, CRATE);
                self.pot(o.x - 60, o.y + 23, o.z - 58);
                self.pot(o.x - 52, o.y + 23, o.z - 60);
                self.ball(o, [-44, 24, -44], [6.0, 4.0, 5.0], BONE);
                self.give(o, [-58, 23, -44], Extra::Chest);
                self.pile(o, 56, 52, 14, 8, BONE);
                // Whose kitchen it is.
                self.give(o, [52, 1, -44], Extra::Foe(Some(Kind::Troll)));
            }
            Rare::Wishes => {
                self.drum(o.x, o.z, o.y - 9, o.y, 46.0, STONE);
                self.drum(o.x, o.z, o.y - 8, o.y, 43.0, AIR);
                self.drum(o.x, o.z, o.y - 8, o.y - 1, 43.0, WATER);
                // Steps down into it on the ways, and someone in its middle.
                self.drum(o.x, o.z, o.y - 9, o.y + 2, 13.0, MARBLE);
                self.idol(o.x, o.y + 2, o.z, STONE, MARBLE);
                for (x, z) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    for k in 0..3 {
                        let far = 41 - k * 3;
                        self.cube(o, [x * far - 6, -9, z * far - 6], [x * far + 6, -2 - k * 2, z * far + 6], STONE);
                    }
                }
                for _ in 0..9 {
                    let a = self.rng.between(0.0, 6.28);
                    let far = self.rng.between(18.0, 34.0);
                    self.give(o, [(a.cos() * far) as i32, -5, (a.sin() * far) as i32], Extra::Loot(Loot::Coins(3 + depth)));
                }
                for (x, z) in [(56, 56), (-56, -56), (56, -56), (-56, 56)] {
                    self.drum(o.x + x, o.z + z, o.y, o.y + 4, 8.0, MARBLE);
                    self.give(o, [x, 6, z], Extra::Loot(Loot::Heart));
                }
            }
            Rare::Market => {
                for (x, z, kind) in [(48, 44, StallKind::Shop), (-46, 46, StallKind::Cache), (46, -46, StallKind::Shop)] {
                    // An awning over each.
                    self.cube(o, [x - 17, 34, z - 15], [x + 17, 35, z + 15], CLOTH);
                    for (a, c) in [(-17, -15), (16, -15), (-17, 14), (16, 14)] {
                        self.cube(o, [x + a, 0, z + c], [x + a + 1, 34, z + c + 1], BEAM);
                    }
                    self.give(o, [x, 0, z], Extra::Stall(kind));
                    self.pot(o.x + x - 13, o.y, o.z + z + 11);
                }
                self.stack(o.x - 50, o.y, o.z - 40);
                self.stack(o.x - 38, o.y, o.z - 54);
                self.barrel(o.x - 54, o.y, o.z - 56);
                for (x, z) in [(-22, 0), (0, 22), (22, 0), (0, -22)] {
                    let top = self.roof(o.x + x, o.y + 60, o.z + z) - o.y;
                    let long = self.rng.int(20, 40);
                    self.cube(o, [x - 5, top - long, z - 5], [x + 6, top + 1, z - 4], CLOTH);
                }
                for (x, z) in [(-24, 24), (24, 24), (24, -24), (-24, -24)] {
                    self.brazier(o.x + x, o.y, o.z + z);
                }
            }
            Rare::Chess => {
                let s = 15;
                for j in -4..4 {
                    for i in -4..4 {
                        self.cube(o, [i * s, -2, j * s], [i * s + s, 0, j * s + s], if (i + j) % 2 == 0 { BONE } else { OBSIDIAN });
                    }
                }
                self.cube(o, [-62, -2, -62], [62, -1, 62], self.b.trim);
                let on = |i: i32| i * s + s / 2;
                for (i, j, m) in [(-4, -4, MARBLE), (-3, -3, MARBLE), (0, -4, MARBLE), (3, -3, MARBLE), (3, 3, OBSIDIAN), (-3, 2, OBSIDIAN), (1, 3, OBSIDIAN), (-4, 3, OBSIDIAN)] {
                    self.idol(o.x + on(i), o.y, o.z + on(j), self.b.trim, m);
                }
                self.give(o, [on(-2), 1, on(0)], Extra::Foe(Some(Kind::Guard)));
                self.give(o, [on(2), 1, on(1)], Extra::Foe(Some(if depth < 3 { Kind::Skeleton } else { Kind::Guard })));
                self.give(o, [on(1), 1, on(-2)], Extra::Foe(Some(Kind::Skeleton)));
                self.give(o, [on(-1), 0, on(3)], Extra::Chest);
            }
            Rare::Relic => {
                for k in 0..7 {
                    let r = 52 - k * 6;
                    self.cube(o, [-r, k * 3, -r], [r, k * 3 + 3, r], if k % 2 == 0 { STONE } else { self.b.trim });
                }
                self.give(o, [0, 21, 0], Extra::Stall(StallKind::Armory));
                for k in 0..6 {
                    // A shaft of light.
                    let (s, c) = (k as f32 * 1.047).sin_cos();
                    let (x, z) = (o.x + (c * 17.0) as i32, o.z + (s * 17.0) as i32);
                    let (top, long) = (self.roof(x, o.y + 60, z), self.rng.int(22, 38));
                    for t in 0..long + 2 {
                        self.drum(x, z, top + 2 - t, top + 3 - t, 5.0 * (1.0 - t as f32 / (long + 2) as f32) + 0.4, CRYSTAL);
                    }
                }
                for (x, z) in [(-46, -46), (46, -46), (46, 46), (-46, 46)] {
                    self.idol(o.x + x, o.y + 3, o.z + z, self.b.trim, MARBLE);
                }
                for (x, z) in [(-66, -34), (66, -34), (66, 34), (-66, 34)] {
                    self.brazier(o.x + x, o.y, o.z + z);
                }
                self.sentinel(o, [-62, 1, 58], depth);
            }
        }
    }
}
