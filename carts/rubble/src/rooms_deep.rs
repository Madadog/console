//! Rooms that belong to one kind of dungeon, for the first five biomes: see
//! `dens.rs`. Some of them can be any number of cells high, with a deck at the
//! level of each row's doors.

use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::rooms::*;

/// Middles of the gaps in a deck, from the left of its cell.
const GAPS: [i32; 2] = [73, 183];

impl Draft<'_> {
    // ----------------------------------------------------------------- decks

    /// Decks at the level of the doors of every row but the lowest: an island
    /// round the ladder, ledges at the sides, and in the gaps between them a
    /// bridge, a board of `walk`, or nothing. Returns the ledges: the middle
    /// of each, and its level.
    pub(crate) fn storeys(&mut self, slab: Mat, walk: Mat) -> Vec<(i32, i32)> {
        let (slab, walk) = (deck(slab), deck(walk));
        let mut ledges = Vec::new();
        for cy in 0..self.size.1 - 1 {
            let y = cy * ROOM_H + FLOOR;
            for cx in 0..self.size.0 {
                let x = cx * ROOM_W;
                let (ways, open) = { let c = self.at(cx, cy); (c.ways, c.open) };
                self.fill(x + 98, y, 60, 6, slab);
                for side in [LEFT, RIGHT] {
                    let (left, inner) = (side == LEFT, open & side != 0);
                    let has = (ways | open) & side != 0 || self.r.chance(60);
                    if has {
                        let (a, b) = match (left, inner) {
                            (true, true) => (0, 48),
                            (true, false) => (WALL - 6, 48),
                            (false, true) => (208, ROOM_W),
                            (false, false) => (208, ROOM_W - WALL + 6),
                        };
                        self.fill(x + a, y, b - a, 6, slab);
                        if !inner {
                            self.fill(x + if left { a } else { 220 }, y + 6, 28, 5, slab);
                        }
                        ledges.push((x + if left { 30 } else { 226 }, y));
                    }
                    let gap = x + if left { 48 } else { 158 };
                    match self.r.range(0, 3) {
                        0 if has => self.put(Thing::Bridge(50), gap, y),
                        1 | 2 => self.fill(gap, y, 50, 3, walk),
                        _ => {}
                    }
                }
                // Half way down, for those who climb.
                let low = self.at(cx, cy + 1);
                let (open, high) = (low.open, low.high);
                for (side, x, y) in [(LEFT, x + 6, y + 86), (RIGHT, x + 214, y + 62)] {
                    if (open | high) & side == 0 {
                        self.shelf(x, 36, y, slab);
                        ledges.push((x + 20, y));
                    }
                }
            }
        }
        self.struts(walk);
        ledges
    }

    /// Posts under the decks where two cells meet: nothing else is there to
    /// hold them. Pools make room above them, so these come again after those.
    fn struts(&mut self, m: Mat) {
        for cy in 0..self.size.1 - 1 {
            let y = cy * ROOM_H + FLOOR + 6;
            for x in (1..self.size.0).map(|cx| cx * ROOM_W) {
                self.fill(x - 11, y, 3, ROOM_H - 6, m);
                self.fill(x + 8, y, 3, ROOM_H - 6, m);
            }
        }
    }

    /// Something on every ledge, taken in turn.
    pub(crate) fn stock(&mut self, ledges: &[(i32, i32)], what: &[Prop]) {
        let from = self.r.range(0, 7) as usize;
        for (i, &(x, y)) in ledges.iter().enumerate() {
            if i == 0 || self.r.chance(70) {
                self.prop(what[(i + from) % what.len()], x, y);
            }
        }
    }

    /// Hangs something in the gaps of the uppermost deck. Lengths are from the
    /// ceiling.
    pub(crate) fn in_gaps(&mut self, chance: u32, len: (i32, i32), load: Load) {
        for cx in 0..self.size.0 {
            for x in GAPS {
                if self.r.chance(chance) {
                    let len = self.r.range(len.0, len.1);
                    self.hang(cx * ROOM_W + x, len, load);
                }
            }
        }
    }

    // ------------------------------------------------------------------ keep

    /// Cells for those who were never let out.
    pub(crate) fn gaol(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, w) = (i % 2 == 0, t.1 - t.0);
            if (k + i as i32 / 2) % 2 == 0 && w > 70 {
                // Up on a gallery: bars to look through and a door to break.
                let x = if left { t.0 - 6 } else { t.1 + 6 - 58 };
                self.rect(x, 74, 58, 50, BRICK);
                self.rect(x + 5, 80, 48, 38, EMPTY);
                let front = if left { x + 50 } else { x };
                self.rect(front, 80, 8, 38, EMPTY);
                self.rect(if left { front + 3 } else { front + 1 }, 94, 4, 24, WOOD);
                for y in [80, 85, 90] {
                    self.rect(front, y, 8, 2, IRON);
                }
                self.fill(if left { x + 58 } else { x - 22 }, 118, 22, 4, BEAM);
                self.fill(if left { x + 74 } else { x - 20 }, 122, 3, y0 - 122, BEAM);
                self.inmate(x + 26, 118);
                let p = if self.r.chance(50) { Prop::Barrel } else { Prop::Crate };
                self.prop(p, x + 24, y0);
            } else {
                // A pit with a grating over it.
                let (m, hw) = ((h.0 + h.1) / 2, ((h.1 - h.0) / 2 - 6).min(25));
                self.pits = true;
                self.rect(m - hw - 3, y0, 2 * hw + 6, 29, STONE);
                self.rect(m - hw, y0, 2 * hw, 26, EMPTY);
                self.rect(m - hw, y0, 2 * hw, 3, GRATE);
                self.inmate(m, y0 + 26);
                if w > 40 {
                    self.hang((t.0 + t.1) / 2, 34, Load::Prop(Prop::Cage));
                }
            }
        }
    }

    /// Whoever, or whatever, is in a cell.
    fn inmate(&mut self, x: i32, y: i32) {
        match self.r.range(0, 5) {
            0 | 1 => self.put(Thing::Foe(Foe::Skeleton), x, y),
            2 => self.put(Thing::Foe(Foe::Slime), x, y),
            3 => self.prop(Prop::Chest, x, y),
            4 => {
                self.ops.push(Op::Heap(x, y, 12, 5, BONE));
                self.put(Thing::Potion, x, y - 8);
            }
            _ => {
                self.ops.push(Op::Heap(x, y, 14, 6, BONE));
                self.prop(Prop::Urn, x - 12, y);
            }
        }
    }

    /// A stair tower, with a bell on top.
    pub(crate) fn tower(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(STONE, BEAM);
        self.stock(&ledges, &[Prop::Crate, Prop::Urn, Prop::Statue, Prop::Barrel, Prop::Chest]);
        if self.size.1 > 1 {
            self.in_gaps(45, (30, 60), if k == 0 { Load::Block(26, 22, IRON) } else { Load::Block(20, 14, STONE) });
            for h in halves {
                let m = (h.0 + h.1) / 2;
                if self.r.chance(50) {
                    self.heap(m, 26, 9, SPLINT);
                } else {
                    self.prop(Prop::Crate, m - 8, y0);
                    self.prop(Prop::Barrel, m + 12, y0);
                }
            }
            return;
        }
        // A winding stair, seen from the side.
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let left = i % 2 == 0;
            let at = |a: i32, w: i32| if left { h.0 + a } else { h.1 - a - w };
            for (n, y) in [(0, 122), (1, 84)] {
                let (x, w) = (at(if (n == 0) == (k == 0) { 34 } else { 0 }, 40), 40);
                self.slung(x, w, y, BEAM);
                let p = [Prop::Crate, Prop::Urn, Prop::Barrel][self.r.range(0, 2) as usize];
                self.prop(p, x + 20, y);
            }
            if h.1 - h.0 > 70 && self.r.chance(60) {
                self.hang(if left { t.1 - 2 } else { t.0 + 2 }, 40, Load::Block(18, 14, IRON));
            }
        }
    }

    // -------------------------------------------------------------- caverns

    /// Where the ore is: banks with rails down them, and stopes propped up.
    pub(crate) fn seam(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, m) = (i % 2 == 0, (h.0 + h.1) / 2);
            // The vein goes through floor and roof.
            self.ops.push(Op::Patch(h.0 - 10, 0, h.1 - h.0 + 20, 48, ROCK, ORE, 13, 11, 77 + i as u32));
            self.ops.push(Op::Patch(h.0 - 10, y0 + 2, h.1 - h.0 + 20, 26, ROCK, ORE, 13, 11, 99 + i as u32));
            if (k + i as i32) % 2 == 0 && h.1 - h.0 > 70 {
                // A loaded cart at the top of a slope, held by a chock.
                // Clear of the door, if there is one.
                let x = if left { h.0 + 10 } else { h.1 - 44 };
                self.rect(x, y0 - 26, 34, 26, ROCK);
                self.ops.push(Op::Ellipse(x + 17, y0 - 10, 13, 7, ORE));
                self.ops.push(Op::Slope(if left { x + 34 } else { x - 36 }, y0, 36, if left { -26 } else { 26 }, ROCK));
                self.rect(if left { x + 32 } else { x }, y0 - 32, 2, 6, WOOD);
                self.prop(Prop::Cart, x + 17, y0 - 26);
                self.rope(if left { t.1 - 8 } else { t.0 + 8 });
            } else {
                // Broken rock held up by boards, on props.
                let w = (t.1 - t.0 - 6).min(66);
                let x = (t.0 + t.1 - w) / 2;
                self.laden = true;
                self.rect(x, 30, w, 34, ROCK);
                self.rect(x + 4, 34, w - 8, 30, EMPTY);
                self.rect(x, 64, w, 4, BEAM);
                self.fill(x + 4, 40, w - 8, 24, GRAVEL);
                self.fill(x + w / 2 - 8, 34, 16, 6, COIN);
                for p in [x + 2, x + w - 5] {
                    self.fill(p, 68, 3, y0 - 68, BEAM);
                }
                let p = if self.r.chance(50) { Prop::Keg } else { Prop::Cart };
                self.prop(p, m, y0);
            }
        }
    }

    /// A hollow full of crystal, as wide and as high as it likes.
    pub(crate) fn geode(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(ROCK, BEAM);
        for &(x, y) in &ledges {
            // They grow on ledges, out of the way, and hang under them.
            let d = if x.rem_euclid(ROOM_W) < 128 { -1 } else { 1 };
            let (up, len) = (self.r.range(13, 22), self.r.range(12, 30));
            self.shard((x + d * 12, y + 2), (d * 2, -up), 3.0);
            self.shard((x, y + 4), (d * -4, len), 4.0);
            if self.r.chance(22) {
                self.prop(Prop::Chest, x - d * 6, y);
            }
        }
        // Great ones from the roof, leaning any way.
        for t in tops {
            for _ in 0..3 {
                let (x, dx, len) = (self.r.range(t.0 + 8, t.1 - 8), self.r.range(-14, 14), self.r.range(26, 54));
                self.shard((x, CEIL - 4), (dx, len + 10), 6.0);
            }
        }
        for h in halves {
            let m = (h.0 + h.1) / 2;
            if k == 0 {
                // A stone that is hollow, and not empty.
                self.rect(m - 24, y0 - 36, 48, 36, EMPTY);
                self.ops.push(Op::Ellipse(m, y0 - 13, 21, 16, STONE));
                self.ops.push(Op::Ellipse(m, y0 - 13, 17, 12, CRYSTAL));
                self.ops.push(Op::Ellipse(m, y0 - 13, 12, 8, EMPTY));
                self.ops.push(Op::Heap(m, y0 - 7, 8, 5, COIN));
            } else {
                for d in [-20, -4, 13] {
                    let (dx, len) = (self.r.range(-9, 9), self.r.range(12, 27));
                    self.shard((m + d, y0 + 3), (dx, -len - 3), 5.0);
                }
            }
        }
    }

    /// One crystal, from its root to its tip.
    fn shard(&mut self, from: (i32, i32), (dx, dy): (i32, i32), thick: f32) {
        self.ops.push(Op::Limb(Bough { from, to: (from.0 + dx, from.1 + dy), thick: (thick, 0.6), rough: 0.0, m: CRYSTAL }));
    }

    // --------------------------------------------------------------- sunken

    /// Water led across the room in stone troughs, high up.
    pub(crate) fn aqueduct(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        if let (0, Some((a, b))) = (k, self.wide()) {
            // One trough from wall to wall on a row of piers.
            let (a, b) = (a + 22, b - 22);
            self.trough(a, b - a, 104, 12);
            let n = ((b - a) / 56).max(2);
            for i in 0..=n {
                let x = a + 2 + i * (b - a - 8) / n;
                self.fill(x, 109, 4, y0 - 109, GRATE);
                self.fill(x - 4, 109, 12, 4, STONE);
                if i < n && i % 2 == 0 {
                    // A stopper in its bottom.
                    self.rect(x + 22, 104, 9, 5, CLAY);
                    let p = if self.r.chance(50) { Prop::Barrel } else { Prop::Urn };
                    self.prop(p, x + 26, y0);
                }
            }
            for x in [a - 6, b + 6] {
                self.rope(x);
            }
            for h in halves.iter().filter(|h| h.1 <= a || h.0 >= b) {
                self.pool(h.0 + 12, h.1 - h.0 - 24, 20, WATER);
            }
            return;
        }
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, w) = (i % 2 == 0, h.1 - h.0);
            if w < 60 {
                self.pool(h.0 + 4, w - 8, 20, WATER);
                continue;
            }
            // Three basins, each running over into the next, but for a board.
            let at = |a: i32, w: i32| if left { t.0 - 6 + a } else { t.1 + 6 - a - w };
            self.trough(at(0, 38), 38, 72, 14);
            self.trough(at(32, 36), 36, 112, 12);
            self.rect(at(34, 4), 60, 4, 10, WOOD);
            for a in [36, 62] {
                self.fill(at(a, 3), 117, 3, y0 - 117, BEAM);
            }
            self.pits = true;
            self.pool(h.0 + 12, w - 24, 20, WATER);
            self.vines((at(4, 30), at(4, 30) + 30), 2);
        }
    }

    /// A stone trough full of water. `y` is the top of its bottom.
    fn trough(&mut self, x: i32, w: i32, y: i32, deep: i32) {
        self.rect(x, y - deep - 2, w, deep + 7, STONE);
        self.rect(x + 4, y - deep - 2, w - 8, deep + 2, EMPTY);
        self.rect(x + 4, y - deep, w - 8, deep, WATER);
    }

    /// A temple under water: idols up on the decks, and pools round an altar.
    pub(crate) fn sanctum(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(STONE, GRATE);
        self.stock(&ledges, &[Prop::Statue, Prop::Urn, Prop::Statue, Prop::Chest]);
        for &(x, y) in &ledges {
            for d in [-14, 11] {
                let len = self.r.range(20, 60);
                self.fill(x + d, y + 6, 2, len, VINE);
            }
        }
        for (i, h) in halves.iter().enumerate() {
            let (m, w) = ((h.0 + h.1) / 2, h.1 - h.0);
            self.pool(h.0 + 8, w - 16, 24, WATER);
            if (i as i32 + k) % 2 == 0 {
                // An idol on a block in the middle of it.
                self.rect(m - 9, y0 - 2, 18, 28, STONE);
                self.rect(m - 11, y0 - 4, 22, 3, STONE);
                self.prop(Prop::Statue, m, y0 - 4);
            } else {
                for x in [m - 16, m + 10] {
                    self.rect(x, y0, 7, 26, STONE);
                }
                // Offerings.
                self.fill(m - 7, y0 + 21, 14, 3, COIN);
            }
            let t = tops[i];
            if self.size.1 == 1 {
                self.slung((t.0 + t.1) / 2 - 20, 40, 112, STONE);
                self.prop(if i == 0 { Prop::Brazier } else { Prop::Urn }, (t.0 + t.1) / 2, 112);
            }
        }
        if self.size.1 > 1 {
            self.struts(GRATE);
            self.in_gaps(50, (40, 70), Load::Prop(Prop::Brazier));
        }
    }

    // -------------------------------------------------------------- foundry

    /// Bins of powder on legs, with what they are for beneath.
    pub(crate) fn silo(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (m, wide) = ((t.0 + t.1) / 2, t.1 - t.0 > 60);
            let left = i % 2 == 0;
            let hw = if wide { 21 } else { 15 };
            self.rect(m - hw, 48, 2 * hw, 62, BRICK);
            self.rect(m - hw + 4, 50, 2 * hw - 8, 56, EMPTY);
            self.fill(m - hw + 4, 62, 2 * hw - 8, 44, if (i as i32 + k) % 3 == 2 { GRAVEL } else { NITRE });
            self.rect(m - hw - 2, 58, 2 * hw + 4, 3, IRON);
            self.rect(m - hw - 2, 96, 2 * hw + 4, 3, IRON);
            self.rect(m - 6, 106, 12, 4, WOOD);
            for x in [m - hw + 1, m + hw - 4] {
                self.fill(x, 110, 3, y0 - 110, GRATE);
                self.fill(x, CEIL - 2, 3, 30, BEAM);
            }
            let out = if left { h.1 - 10 } else { h.0 + 10 };
            if k == 1 && wide {
                // A fuse, from as far off as one can get.
                self.fill(m.min(out), y0 - 2, (m - out).abs(), 2, NITRE);
                self.prop(Prop::Keg, m, y0 - 2);
            } else {
                self.prop(Prop::Cart, m, y0);
                self.prop(Prop::Keg, if left { h.0 + 7 } else { h.1 - 7 }, y0);
            }
        }
    }

    /// The fire under the mountain: lakes of lava between columns of basalt.
    pub(crate) fn caldera(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(BASALT, GRATE);
        self.stock(&ledges, &[Prop::Boulder, Prop::Urn, Prop::Keg, Prop::Chest]);
        for &(x, y) in &ledges {
            for d in [-13, -4, 6, 13] {
                let len = self.r.range(6, 22);
                self.fill(x + d, y + 6, 5, len, BASALT);
            }
        }
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (m, w) = ((h.0 + h.1) / 2, h.1 - h.0);
            if w > 60 {
                self.pool(h.0 + 10, w - 20, 24, LAVA);
                // Six-sided columns to cross by, no two as high.
                let tall = self.r.range(2, 12);
                self.rect(m - 9, y0 - tall, 9, tall + 27, BASALT);
                self.rect(m, y0 - tall + 4, 9, tall + 23, BASALT);
            } else {
                self.pool(m - 14, 28, 20, LAVA);
            }
            for _ in 0..4 {
                let (x, len) = (self.r.range(t.0 + 2, t.1 - 8), self.r.range(20, 44));
                self.rect(x, CEIL - 4, 6, len, if k == 0 { BASALT } else { OBSIDIAN });
            }
            if self.size.1 == 1 && i % 2 == k as usize {
                self.hang((t.0 + t.1) / 2, 46, Load::Block(24, 16, BASALT));
            }
        }
        self.struts(GRATE);
    }

    // -------------------------------------------------------------- ossuary

    /// Walls full of the dead, one above the other.
    pub(crate) fn niches(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, w) = (i % 2 == 0, t.1 - t.0);
            if w < 60 {
                self.heap((h.0 + h.1) / 2, 14, 10, BONE);
                self.hang((t.0 + t.1) / 2, 30, Load::Prop(Prop::Cage));
                continue;
            }
            // A block of them, open towards the middle of the room.
            let bw = 56;
            let x = if left { t.0 - 6 } else { t.1 + 6 - bw };
            let floor = 121;
            self.rect(x, 44, bw, floor + 5 - 44, STONE);
            for y in [floor, floor - 25, floor - 50] {
                self.rect(if left { x + 7 } else { x }, y - 20, bw - 7, 20, EMPTY);
                let c = if left { x + 28 } else { x + bw - 28 };
                match self.r.range(0, 6) {
                    0..=2 => self.prop(Prop::Coffin, c, y),
                    3 => self.put(Thing::Foe(Foe::Skeleton), c, y),
                    4 => self.prop(Prop::Urn, c, y),
                    5 => self.ops.push(Op::Heap(c, y, 15, 7, BONE)),
                    _ => self.ops.push(Op::Heap(c, y, 9, 5, COIN)),
                }
            }
            // Pegs to climb by.
            let peg = if left { x + bw } else { x - 14 };
            for y in [floor, floor - 25, floor - 50] {
                self.fill(peg, y, 14, 3, BEAM);
            }
            self.fill(if left { peg + 11 } else { peg }, floor - 50, 3, y0 - floor + 50, BEAM);
            if k == 1 {
                self.heap(x + bw / 2, 20, 9, BONE);
                self.prop(Prop::Urn, x + bw / 2, y0 - 12);
            } else {
                self.prop(Prop::Coffin, x + bw / 2, y0);
            }
        }
    }

    /// A church built of whoever was buried there.
    pub(crate) fn cathedral(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(STONE, BEAM);
        self.stock(&ledges, &[Prop::Statue, Prop::Coffin, Prop::Urn, Prop::Statue]);
        for &(x, y) in &ledges {
            // Ribs for vaulting.
            let d = if x.rem_euclid(ROOM_W) < 128 { 1 } else { -1 };
            self.ops.push(Op::Limb(Bough { from: (x - d * 14, y + 40), to: (x + d * 14, y + 5), thick: (3.0, 2.0), rough: 0.0, m: RIB }));
        }
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (m, w) = ((h.0 + h.1) / 2, h.1 - h.0);
            // Vaults between the windows.
            for x in [t.0 + 6, t.1 - 13] {
                self.rect(x, CEIL - 4, 7, 38, BONE);
                self.rect(x - 2, CEIL + 34, 11, 4, STONE);
            }
            self.rect(m - 10, CEIL - 6, 20, 14, GLASS);
            if (i as i32 + k) % 2 == 0 && w > 60 {
                // Pews.
                for x in [m - 28, m - 6, m + 16] {
                    self.fill(x, y0 - 8, 12, 2, BEAM);
                    self.fill(x, y0 - 16, 2, 16, BEAM);
                    self.fill(x + 10, y0 - 8, 2, 8, BEAM);
                }
            } else {
                // An altar, and who it is to.
                self.rect(m - 24, y0 - 4, 48, 4, STONE);
                self.rect(m - 18, y0 - 9, 36, 5, BONE);
                self.prop(Prop::Coffin, m, y0 - 9);
            }
            if self.size.1 == 1 {
                self.lamp((t.0 + t.1) / 2);
            }
        }
        if self.size.1 > 1 {
            // One bell, and lamps.
            self.hang(GAPS[0], 60, Load::Block(30, 26, IRON));
            for cx in 0..self.size.0 {
                self.hang(cx * ROOM_W + GAPS[1], 70, Load::Prop(Prop::Brazier));
            }
        }
    }
}
