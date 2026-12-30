//! The great halls past the last floor of the way out: up to three rooms wide
//! and two high. `join` finds places for them before anything else is in a
//! floor, and `Draft::vast` furnishes them.
//!
//! A high one has two ways through it: along the ground, and from door to door
//! at the level of the upper rooms, with stairs of ledges between the two.

use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::rooms::*;

/// Rooms across and down, the biggest first: a floor gets one of each, as far
/// as they fit.
const SHAPES: [(i32, i32); 3] = [(3, 2), (2, 2), (3, 1)];
/// How many rooms are left for everything else at least: places to use need
/// some, and have to be off the way.
const SPARE: usize = 9;

/// Whether a floor has great halls.
pub(crate) fn hardcore(depth: i32) -> bool {
    depth > LAST_FLOOR
}

/// Joins cells of a plan into halls. Returns the cells of each, row by row,
/// the top left one first. None of them is one of `keep`.
pub(crate) fn join(r: &mut Rng, p: &mut Plan, keep: &[usize]) -> Vec<Vec<usize>> {
    let mut taken = vec![false; (p.w * p.h) as usize];
    for &i in keep.iter().chain(&p.arena).chain([&p.start, &p.exit]) {
        taken[i] = true;
    }
    let mut halls = Vec::new();
    for (w, h) in SHAPES {
        let cells = |x: i32, y: i32| (0..w * h).map(|k| ((y + k / w) * p.w + x + k % w) as usize).collect::<Vec<_>>();
        let spots: Vec<Vec<usize>> = (0..=p.h - h).flat_map(|y| (0..=p.w - w).map(move |x| (x, y))).map(|(x, y)| cells(x, y)).filter(|c| c.iter().all(|&i| !taken[i])).collect();
        let left = taken.iter().filter(|t| !**t).count();
        if spots.is_empty() || left < SPARE + (w * h) as usize {
            continue;
        }
        let hall = spots[r.range(0, spots.len() as i32 - 1) as usize].clone();
        for (k, &i) in hall.iter().enumerate() {
            taken[i] = true;
            if k as i32 % w < w - 1 {
                p.merge(i, RIGHT);
            }
            if (k as i32) < w * (h - 1) {
                p.merge(i, DOWN);
            }
        }
        halls.push(hall);
    }
    p.measure();
    halls
}

/// The level of the upper rooms' doors.
const UPPER: i32 = FLOOR;
/// How far apart ledges are that one jumps up by.
const RISE: i32 = 38;

impl Draft<'_> {
    pub(crate) fn vast(&mut self) {
        if self.size.1 > 1 {
            // The two high ones of a floor are never alike.
            let t = self.lay.tract;
            self.style = (self.size.0 + (hash(t.land, t.depth, self.lay.world ^ 0x7A57) >> 5) as i32 % 3) % 3;
            self.storey();
            match self.style {
                0 => self.nave(),
                1 => self.mere(),
                _ => self.mound(),
            }
            self.ladders();
        } else {
            match self.style {
                0 => self.trenches(),
                1 => self.barricades(),
                _ => self.gauntlet(),
            }
        }
    }

    /// What hangs and stands here is of wood, or of iron where wood would burn.
    fn frame(&self) -> Mat {
        if matches!(self.biome(), Biome::Foundry | Biome::Clockworks) { GRATE } else { BEAM }
    }

    /// The liquid that its basins hold.
    fn brew(&self) -> Mat {
        match self.biome() {
            Biome::Foundry => LAVA,
            Biome::Clockworks => OIL,
            Biome::Fungal => ACID,
            Biome::Buried => QUICKSAND,
            _ => WATER,
        }
    }

    /// Something of this place's own, on the lowest floor.
    fn piece(&mut self, x: i32) {
        let y = self.floor;
        match self.biome() {
            Biome::Keep => {
                self.rect(x - 14, y - 6, 28, 6, STONE);
                self.prop(Prop::Statue, x, y - 6);
            }
            Biome::Caverns => {
                for (d, len) in [(-13, 14), (0, 24), (12, 17)] {
                    self.ops.push(Op::Spike(x + d, y + 2, 5, -len, CRYSTAL));
                }
            }
            Biome::Sunken => {
                self.heap(x, 24, 8, MOSS);
                self.prop(Prop::Urn, x, y - 9);
            }
            Biome::Foundry => {
                self.rect(x - 15, y - 9, 30, 9, IRON);
                self.prop(Prop::Keg, x, y - 9);
            }
            Biome::Ossuary => {
                self.heap(x, 28, 13, BONE);
                self.prop(Prop::Coffin, x, y - 14);
            }
            Biome::Glacial => {
                self.heap(x, 26, 10, SNOW);
                self.prop(Prop::IceBlock, x, y - 11);
            }
            Biome::Fungal => {
                let tall = self.r.range(28, 36);
                self.toadstool(x, tall, 20);
            }
            Biome::Clockworks => self.prop(Prop::Gear, x, y),
            Biome::Buried => self.prop(Prop::Sarcophagus, x, y),
        }
    }

    /// Ledges at the upper doors, and platforms under the upper shafts, with
    /// bridges from each to the next.
    fn storey(&mut self) {
        let (wide, slab, frame) = (self.size.0 * ROOM_W, deck(look(self.biome()).slab), self.frame());
        // Where one can stand, from left to right.
        let mut stands = vec![(0, 48)];
        for cx in 0..self.size.0 {
            let x = cx * ROOM_W;
            stands.push((x + 98, x + 158));
            if cx > 0 {
                stands.push((x - 46, x + 46));
            }
        }
        stands.push((wide - 48, wide));
        stands.sort_unstable();
        for &(a, b) in &stands {
            let wall = a == 0 || b == wide;
            let shaft = !wall && (a + b) % (2 * ROOM_W) == ROOM_W && self.at(a / ROOM_W, 0).doors & UP != 0;
            if wall || shaft {
                self.rect(a, UPPER, b - a, 8, slab);
            } else {
                self.fill(a, UPPER, b - a, 4, frame);
                for x in [a + 4, b - 7] {
                    self.fill(x, CEIL - 2, 3, UPPER - CEIL + 2, frame);
                }
            }
        }
        // Some of the bridges are down already: the ledges below are for that.
        let mut out = 0;
        for w in stands.windows(2) {
            let (a, b) = (w[0].1, w[1].0);
            if out < self.size.0 - 1 && self.r.chance(22) {
                out += 1;
            } else {
                self.put(Thing::Bridge(b - a), a, UPPER);
            }
        }
        for (side, x) in [(LEFT, 24), (RIGHT, wide - 24)] {
            if self.at(if side == LEFT { 0 } else { self.size.0 - 1 }, 0).ways & side == 0 {
                self.prop(Prop::Chest, x, UPPER);
            }
        }
    }

    /// A stair of ledges on rods from the lowest floor up to the upper rooms,
    /// around `x`.
    fn stair(&mut self, x: i32, lean: i32) {
        let frame = self.frame();
        let mut y = self.floor - RISE;
        let mut side = lean;
        while y > UPPER + 20 {
            let at = x + side * 24;
            self.fill(at - 20, y, 40, 4, frame);
            y -= RISE;
            side = -side;
        }
        // One pair of posts holds them all.
        for d in [-42, 40] {
            self.fill(x + d, UPPER, 2, self.floor - UPPER, frame);
        }
    }

    /// Rails and rungs from the lowest floor to the ledges at either wall:
    /// bridges get cut. They go through whatever is in the way.
    fn ladders(&mut self) {
        let wide = self.size.0 * ROOM_W;
        for x in [30, wide - 44] {
            self.rect(x, UPPER, 14, self.floor - UPPER, EMPTY);
            for rail in [x, x + 12] {
                self.rect(rail, UPPER, 2, self.floor - UPPER, GRATE);
            }
            for k in 0..(self.floor - UPPER) / 24 {
                self.rect(x, UPPER + k * 24, 14, 3, GRATE);
            }
        }
    }

    // -------------------------------------------------------------- high ones

    /// A nave: weights and lamps on long chains between the bridges, stairs in
    /// the middle, and this place's own things in rows on the ground.
    fn nave(&mut self) {
        let halves = self.halves();
        for cx in 1..self.size.0 {
            self.stair(cx * ROOM_W, if cx % 2 == 0 { 1 } else { -1 });
        }
        for (i, h) in halves.iter().enumerate() {
            let m = (h.0 + h.1) / 2;
            // Over and under the platforms, not the bridges.
            let over = i as i32 / 2 * ROOM_W + 128;
            if i % 2 == 0 {
                self.piece(m);
                let load = [Load::Prop(Prop::Cage), Load::Prop(Prop::Brazier), Load::Block(28, 18, STONE)][self.r.range(0, 2) as usize];
                let len = self.r.range(24, 70);
                self.put(Thing::Chain(len, load), over, UPPER + 8);
            } else {
                self.gallery(m - 32, 64, self.floor - RISE - 1);
                let p = [Prop::Crate, Prop::Barrel, Prop::Statue][self.r.range(0, 2) as usize];
                self.prop(p, m, self.floor - RISE - 1);
            }
            if i % 2 == 0 && self.at(i as i32 / 2, 0).doors & UP == 0 {
                let load = [Load::Block(30, 20, STONE), Load::Prop(Prop::Brazier), Load::Block(24, 26, STONE)][self.r.range(0, 2) as usize];
                let len = self.r.range(30, 60);
                self.hang(over, len, load);
            }
        }
    }

    /// Most of the ground is under water, or worse. The way leads from one
    /// ledge to the next above it.
    fn mere(&mut self) {
        let (halves, brew, slab, frame) = (self.halves(), self.brew(), look(self.biome()).slab, self.frame());
        for (i, h) in halves.iter().enumerate() {
            let outer = i == 0 || i == halves.len() - 1;
            // Not under the ladders at the walls.
            let (a, b) = if i == 0 { (h.0 + 40, h.1 - 14) } else if outer { (h.0 + 14, h.1 - 40) } else { (h.0 + 14, h.1 - 14) };
            self.pool(a, b - a, 22, brew);
            let m = (a + b) / 2;
            // A stone in the middle to step on.
            if b - a > 44 {
                self.rect(m - 7, self.floor - 2, 14, 24, slab);
            }
            for (y, d) in [(self.floor - RISE, 1), (self.floor - 2 * RISE, -1), (self.floor - 3 * RISE, 1), (self.floor - 4 * RISE, -1)] {
                let d = if i % 2 == 0 { d } else { -d };
                self.fill(m + d * 12 - 18, y, 36, 4, frame);
            }
            for x in [m - 31, m + 29] {
                self.fill(x, UPPER, 2, self.floor - UPPER, frame);
            }
            if outer {
                self.prop(if i == 0 { Prop::Chest } else { Prop::Urn }, m - 12, self.floor - 2 * RISE);
            } else if self.r.chance(60) {
                self.prop(Prop::Boulder, m + 12, self.floor - 3 * RISE);
            }
        }
    }

    /// A stepped mound between two shafts, with a tunnel through it and a prize
    /// on top. One can jump to the upper level from there.
    fn mound(&mut self) {
        let (y0, slab) = (self.floor, look(self.biome()).slab);
        let at = self.r.range(1, self.size.0 - 1);
        for cx in 1..self.size.0 {
            let c = cx * ROOM_W;
            if cx != at {
                self.stair(c, 1);
                continue;
            }
            self.pits = true;
            for (n, half) in [96, 70, 42].into_iter().enumerate() {
                let y = y0 - 36 * (n as i32 + 1);
                self.rect(c - half, y, 2 * half, y0 - y, slab);
            }
            self.rect(c - 96, y0 - 30, 192, 30, EMPTY);
            for x in [c - 34, c + 28] {
                self.fill(x, y0 - 30, 6, 30, PILLAR);
            }
            self.prop(Prop::Coffin, c, y0);
            self.prop(Prop::Chest, c, y0 - 108);
            self.prop(Prop::Urn, c - 56, y0 - 72);
            self.prop(Prop::Urn, c + 56, y0 - 72);
            for (x, y) in [(c - 60, y0 - 18), (c + 60, y0 - 18), (c - 22, y0 - 122), (c + 22, y0 - 122)] {
                self.put(Thing::Torch, x, y);
            }
            // The last bit up from there.
            let frame = self.frame();
            self.fill(c + 30, y0 - 108 - RISE, 44, 4, frame);
            self.fill(c + 70, UPPER, 2, 108, frame);
        }
        let halves = self.halves();
        for h in [halves[0], halves[halves.len() - 1]] {
            self.piece((h.0 + h.1) / 2);
        }
    }

    // ------------------------------------------------------------- long ones

    /// Basins from end to end, planks over them, and something heavy over the
    /// planks.
    fn trenches(&mut self) {
        let (halves, tops, brew, frame) = (self.halves(), self.tops(), self.brew(), self.frame());
        for (i, (h, t)) in halves.iter().zip(&tops).enumerate() {
            let (a, b) = (h.0 + 14, h.1 - 14);
            self.pool(a, b - a, 20, brew);
            let y = self.floor - RISE;
            self.slung(a - 4, b - a + 8, y, frame);
            if i % 2 == 0 {
                self.slung(a + 12, (b - a - 24).max(30), y - RISE, frame);
                self.prop(Prop::Boulder, (a + b) / 2, y - RISE);
            } else {
                self.weight((t.0 + t.1) / 2);
                self.prop(Prop::Crate, a + 14, y);
            }
        }
    }

    /// A field of barricades, with powder behind them.
    fn barricades(&mut self) {
        let y0 = self.floor;
        for (i, h) in self.halves().into_iter().enumerate() {
            let m = (h.0 + h.1) / 2;
            let d = if i % 2 == 0 { 1 } else { -1 };
            self.rect(m + d * 16 - 3, y0 - 32, 6, 32, WOOD);
            self.ops.push(Op::Slope(m + d * 16 + if d > 0 { -23 } else { 3 }, y0, 20, 18 * d, look(self.biome()).dust));
            let p = if self.r.chance(45) { Prop::Keg } else { Prop::Barrel };
            self.prop(p, m - d * 16, y0);
            self.gallery(m - 30, 60, y0 - RISE - 2);
            let p = [Prop::Crate, Prop::Keg, Prop::Statue][self.r.range(0, 2) as usize];
            self.prop(p, m - d * 14, y0 - RISE - 2);
        }
        for t in self.tops().into_iter().step_by(2) {
            self.lamp((t.0 + t.1) / 2);
        }
    }

    /// Posts that shoot, and slabs on chains to put between them and oneself.
    fn gauntlet(&mut self) {
        let y0 = self.floor;
        let (halves, tops) = (self.halves(), self.tops());
        for (i, (h, t)) in halves.iter().zip(&tops).enumerate() {
            let m = (h.0 + h.1) / 2;
            if i % 3 == 1 {
                self.dart_post(m, if i < halves.len() / 2 { -1 } else { 1 });
            } else {
                self.piece(m);
            }
            self.hang((t.0 + t.1) / 2, 70, Load::Block(26, 20, STONE));
        }
        for cx in 1..self.size.0 {
            // A ledge over the middle, out of the way of the darts.
            self.slung(cx * ROOM_W - 34, 68, y0 - RISE, BEAM);
            self.slung(cx * ROOM_W - 22, 44, y0 - 2 * RISE, BEAM);
            self.prop(if cx == 1 { Prop::Chest } else { Prop::Urn }, cx * ROOM_W, y0 - 2 * RISE);
        }
    }
}
