//! Rooms that belong to one kind of dungeon, for the last four biomes: see
//! `dens.rs`, and `rooms_deep.rs` for the others.

use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::rooms::*;

impl Draft<'_> {
    // -------------------------------------------------------------- glacial

    /// A crack in the ice, with bridges of snow that may not last.
    pub(crate) fn crevasse(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(ICE, FIRN);
        self.stock(&ledges, &[Prop::IceBlock, Prop::Urn, Prop::IceBlock, Prop::Chest]);
        for &(x, y) in &ledges {
            for d in [-12, 0, 11] {
                let len = self.r.range(10, 34);
                self.ops.push(Op::Spike(x + d, y + 5, 4, len, ICE));
            }
        }
        if self.size.1 > 1 {
            self.in_gaps(40, (30, 60), Load::Block(24, 20, ICE));
        }
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (m, w) = ((h.0 + h.1) / 2, h.1 - h.0);
            if (i as i32 + k) % 2 == 0 && w > 60 {
                // A pit under a crust of snow, with teeth at the bottom.
                self.pits = true;
                self.rect(m - 34, y0 - 36, 68, 36, EMPTY);
                self.rect(m - 28, y0, 56, 29, ICE);
                self.rect(m - 22, y0, 44, 26, EMPTY);
                self.rect(m - 22, y0, 44, 3, FIRN);
                for d in [-14, 0, 14] {
                    self.ops.push(Op::Spike(m + d, y0 + 26, 4, -9, ICE));
                }
                if self.r.chance(50) {
                    self.ops.push(Op::Heap(m, y0 + 26, 12, 4, COIN));
                }
            } else {
                self.heap(m, 34, 17, SNOW);
                self.prop(Prop::Boulder, m, y0 - 20);
            }
            if self.size.1 == 1 {
                for _ in 0..3 {
                    let (x, len) = (self.r.range(t.0 + 6, t.1 - 6), self.r.range(30, 64));
                    self.ops.push(Op::Spike(x, CEIL - 2, 6, len, ICE));
                }
            }
        }
    }

    /// The palace of a court that froze where it stood.
    pub(crate) fn court(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (m, w, tm) = ((h.0 + h.1) / 2, h.1 - h.0, (t.0 + t.1) / 2);
            self.rect(h.0, y0, w, 3, ICE);
            for x in [t.0 + 4, t.1 - 12] {
                self.rect(x, CEIL - 4, 8, 34, ICE);
                self.rect(x - 2, CEIL + 30, 12, 4, FIRN);
            }
            if w < 60 {
                self.prop(Prop::Statue, m, y0);
                continue;
            }
            match (i as i32 + k * 3 + self.r.range(0, 1)) % 4 {
                0 => {
                    // A throne on steps of ice, and whoever stood by it.
                    self.rect(m - 34, y0 - 4, 68, 4, ICE);
                    self.rect(m - 14, y0 - 8, 28, 4, ICE);
                    self.rect(m - 9, y0 - 38, 4, 30, ICE);
                    self.rect(m - 9, y0 - 17, 17, 9, FIRN);
                    self.rect(m + 5, y0 - 23, 3, 15, ICE);
                    self.prop(Prop::Statue, m + 24, y0 - 4);
                    self.prop(Prop::Statue, m - 24, y0 - 4);
                }
                1 => {
                    // Something of worth, in a block of ice.
                    self.rect(m - 20, y0 - 27, 40, 27, ICE);
                    self.rect(m - 13, y0 - 20, 26, 20, EMPTY);
                    self.prop(Prop::Chest, m, y0);
                    self.hang(tm, 24, Load::Block(20, 14, ICE));
                }
                2 => {
                    // A table laid, and a chandelier of ice over it.
                    self.fill(m - 27, y0 - 14, 54, 3, FIRN);
                    for x in [m - 23, m + 20] {
                        self.fill(x, y0 - 11, 3, 11, FIRN);
                    }
                    self.prop(Prop::Urn, m - 14, y0 - 14);
                    self.prop(Prop::Urn, m + 14, y0 - 14);
                    self.hang(tm, 30, Load::Block(38, 8, ICE));
                }
                _ => {
                    // A gallery.
                    self.slung(m - 28, 56, 118, ICE);
                    self.prop(Prop::IceBlock, m - 14, 118);
                    self.prop(Prop::Statue, m + 12, 118);
                    self.heap(m, 24, 8, SNOW);
                }
            }
        }
    }

    // --------------------------------------------------------------- fungal

    /// Among the roots of something that must be very large.
    pub(crate) fn roots(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(MOSS, BEAM);
        self.stock(&ledges, &[Prop::Puffball, Prop::Urn, Prop::Puffball, Prop::Chest]);
        for &(x, y) in &ledges {
            self.ops.push(Op::Heap(x + if x.rem_euclid(ROOM_W) < 128 { -15 } else { 15 }, y, 6, 5, FUNGUS));
        }
        let height = self.size.1 * ROOM_H;
        for (i, t) in tops.iter().enumerate() {
            // Each comes in through the roof and winds down to the floor.
            let d = if i % 2 == 0 { -1 } else { 1 };
            let mut at = ((t.0 + t.1) / 2 - d * 16, CEIL - 8);
            let mut thick = 7.0 + self.size.1 as f32;
            while at.1 < height - 70 {
                let to = (((t.0 + t.1) / 2 + self.r.range(-26, 26)).clamp(t.0 + 6, t.1 - 6), at.1 + self.r.range(34, 52));
                self.ops.push(Op::Limb(Bough { from: at, to, thick: (thick, thick - 1.2), rough: 1.0, m: BEAM }));
                if self.r.chance(55) {
                    // One goes off to the side.
                    let end = (to.0 - d * self.r.range(16, 34), to.1 + self.r.range(4, 26));
                    self.ops.push(Op::Limb(Bough { from: to, to: end, thick: (thick * 0.6, 1.0), rough: 0.6, m: BEAM }));
                }
                (at, thick) = (to, (thick - 1.2).max(2.5));
            }
            let end = (at.0 - d * 6, self.floor + 4);
            self.ops.push(Op::Limb(Bough { from: at, to: end, thick: (thick, 2.0), rough: 1.0, m: BEAM }));
            self.vines((t.0 + 4, t.1 - 4), 2);
        }
        for (i, h) in halves.iter().enumerate() {
            let m = (h.0 + h.1) / 2;
            if (i as i32 + k) % 2 == 0 {
                self.heap(m, 28, 10, MOSS);
                self.prop(Prop::Puffball, m + 6, y0 - 12);
            } else {
                self.toadstool(m, 32, 20);
            }
        }
    }

    /// Honeycomb, hung from the roof. What is in its cells had better stay
    /// there, mostly.
    pub(crate) fn comb(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        self.laden = true;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, w) = (i % 2 == 0, t.1 - t.0);
            let across = (w - 4) / 23;
            if across < 2 {
                self.toadstool((h.0 + h.1) / 2, 30, 14);
                continue;
            }
            let rows = if (k == 0) == left { 3 } else { 2 };
            let x0 = (t.0 + t.1 - across * 23) / 2 + 11;
            let cells: Vec<(i32, i32)> = (0..rows).flat_map(|r| (0..across - r % 2).map(move |c| (x0 + c * 23 + r % 2 * 12, 34 + r * 21))).collect();
            self.rect(x0 - 12, CEIL - 6, across * 23, 12, FUNGUS);
            for &(x, y) in &cells {
                self.ops.push(Op::Ellipse(x, y, 14, 13, FUNGUS));
            }
            for &(x, y) in &cells {
                self.ops.push(Op::Ellipse(x, y, 10, 9, EMPTY));
                match self.r.range(0, 9) {
                    0 | 1 => self.ops.push(Op::Ellipse(x, y, 8, 7, METHANE)),
                    // Honey, of a kind: it keeps until someone cuts it.
                    2..=4 => self.ops.push(Op::Ellipse(x, y, 10, 9, SLIME)),
                    5 => self.ops.push(Op::Heap(x, y + 8, 7, 5, COIN)),
                    6 => self.prop(Prop::Urn, x, y + 7),
                    7 => self.put(Thing::Potion, x, y + 7),
                    // Hatched, or robbed.
                    _ => self.rect(x - 4, y + 5, 9, 12, EMPTY),
                }
            }
            let m = (h.0 + h.1) / 2;
            if k == 1 && !left {
                // A piece that fell.
                self.heap(m, 24, 14, FUNGUS);
                self.prop(Prop::Puffball, m, y0 - 16);
            } else {
                self.prop(Prop::Puffball, m + if left { -14 } else { 14 }, y0);
            }
        }
    }

    // ----------------------------------------------------------- clockworks

    /// The inside of a clock: weights, wheels, and a face to read it by.
    pub(crate) fn clock(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(BRASS, GRATE);
        self.stock(&ledges, &[Prop::Urn, Prop::Crate, Prop::Urn, Prop::Chest]);
        if self.size.1 > 1 {
            // Pendulums, as long as the case lets them be.
            for (n, x) in [73, 183].into_iter().enumerate() {
                let len = if n as i32 == k { 82 } else { 50 };
                self.hang(x, len, Load::Block(24, 20, if n == 0 { BRASS } else { IRON }));
            }
        }
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, m, w) = (i % 2 == 0, (h.0 + h.1) / 2, h.1 - h.0);
            if w < 60 {
                self.prop(Prop::Gear, m, y0);
                continue;
            }
            if (i as i32 + k) % 2 == 0 {
                // The face, up out of the way, with a stopped pair of hands.
                let (cx, cy) = ((t.0 + t.1) / 2, y0 - 88);
                if t.1 - t.0 > 66 && self.size.1 == 1 {
                    self.rect(cx - 3, CEIL - 4, 6, cy - CEIL - 16, IRON);
                    self.ops.push(Op::Ellipse(cx, cy, 29, 29, BRASS));
                    self.ops.push(Op::Ellipse(cx, cy, 24, 24, EMPTY));
                    for (dx, dy) in [(0, -24), (24, 0), (0, 24), (-24, 0)] {
                        self.ops.push(Op::Ellipse(cx + dx, cy + dy, 3, 3, COPPER));
                    }
                    self.ops.push(Op::Limb(Bough { from: (cx, cy), to: (cx - 2, cy - 24), thick: (1.6, 1.0), rough: 0.0, m: IRON }));
                    self.ops.push(Op::Limb(Bough { from: (cx, cy), to: (cx + 13, cy + 7), thick: (1.6, 1.0), rough: 0.0, m: IRON }));
                }
                self.prop(Prop::Gear, m - 14, y0);
                self.prop(Prop::Crate, m + 12, y0);
            } else if self.at(if left { 0 } else { self.size.0 - 1 }, self.size.1 - 1).ways & if left { LEFT } else { RIGHT } != 0 {
                // Nothing that could roll into the doorway and stay there.
                self.heap(m, 18, 8, COPPER);
                self.prop(Prop::Crate, m, y0 - 9);
            } else {
                // A wheel at the top of a ramp, and one that is stuck.
                self.ops.push(Op::Slope(if left { h.0 + 4 } else { h.1 - 48 }, y0, 44, if left { -22 } else { 22 }, BRASS));
                let top = if left { h.0 + 12 } else { h.1 - 12 };
                self.prop(Prop::Gear, top, y0 - 24);
                self.rect(if left { top + 11 } else { top - 14 }, y0 - 30, 3, 14, WOOD);
                if self.size.1 == 1 {
                    self.weight((t.0 + t.1) / 2);
                }
            }
        }
    }

    /// Two belts, one above the other and each the other way, and a press for
    /// whatever gets to the end.
    pub(crate) fn assembly(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, w) = (i % 2 == 0, t.1 - t.0);
            let m = (h.0 + h.1) / 2;
            if w < 70 {
                self.prop(Prop::Gear, m, y0);
                continue;
            }
            // It brings things out of the wall, over the edge, and back below.
            let way = if left == (k == 0) { 1 } else { -1 };
            let x = if way > 0 { t.0 - 2 } else { t.0 + 14 };
            let (len, y) = (w - 12, 112);
            self.rect(x, y, len, 4, BRASS);
            self.rect(x, y - 5, len, 5, if way > 0 { BELT_R } else { BELT_L });
            for a in [4, len - 8] {
                self.fill(x + a, y + 4, 4, y0 - y - 4, GRATE);
                self.fill(x + a, CEIL - 2, 4, y - 5 - CEIL + 2, GRATE);
            }
            // A sill at its end, which a push gets things over.
            self.rect(if way > 0 { x + len - 3 } else { x }, y - 9, 3, 5, BRASS);
            let load = [Prop::Crate, Prop::Gear, Prop::Barrel, Prop::Keg];
            for n in 0..3 {
                let p = load[self.r.range(0, 3) as usize];
                self.prop(p, if way > 0 { x + 12 + n * 21 } else { x + len - 12 - n * 21 }, y - 5);
            }
            self.belt_floor(h.0 + 10, h.1 - h.0 - 20, -way);
        }
        if self.size.0 > 1 {
            // Where two rooms meet there is no belt: a press minds that.
            for cx in 1..self.size.0 {
                self.press(cx * ROOM_W);
            }
        }
    }

    // --------------------------------------------------------------- buried

    /// The inside of a pyramid: steps, traps, and what they are there to guard.
    pub(crate) fn pyramid(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        let ledges = self.storeys(SANDSTONE, PILLAR);
        self.stock(&ledges, &[Prop::Urn, Prop::Sarcophagus, Prop::Statue, Prop::Chest]);
        for (n, &(x, y)) in ledges.iter().enumerate() {
            // Corbels, each course a little further in than the last.
            let left = x.rem_euclid(ROOM_W) < 128;
            for (a, w) in [(0, 26), (1, 18), (2, 10)] {
                self.fill(if left { x - 22 } else { x + 22 - w }, y + 6 + a * 5, w, 5, SANDSTONE);
            }
            if n % 3 == 1 {
                self.put(Thing::Gadget(Gadget::Darts(if left { 1 } else { -1 })), if left { x + 18 } else { x - 19 }, y + 3);
            }
        }
        if self.size.1 > 1 {
            self.in_gaps(45, (24, 50), Load::Block(26, 20, SANDSTONE));
        }
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let left = i % 2 == 0;
            if (i as i32 + k) % 2 == 0 && h.1 - h.0 > 70 {
                self.chamber(*h, left);
            } else if self.size.1 == 1 {
                let filling = self.r.chance(50);
                self.burial(*h, *t, filling);
            } else {
                // Steps up to a coffin.
                let m = (h.0 + h.1) / 2;
                self.rect(m - 28, y0 - 7, 56, 7, SANDSTONE);
                self.rect(m - 18, y0 - 14, 36, 7, SANDSTONE);
                self.coffin(m, y0 - 14, 45);
            }
        }
    }

    /// Houses, with the desert where the sky was.
    pub(crate) fn street(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, w) = (i % 2 == 0, h.1 - h.0);
            let m = (h.0 + h.1) / 2;
            if w < 70 {
                self.prop(Prop::Urn, m, y0);
                self.heap(m, 14, 8, SAND);
                continue;
            }
            // A house with a doorway at either end, and a flat roof.
            let (x, hw, top) = (m - 31, 62, y0 - 42);
            self.rect(x, top, hw, 42, SANDSTONE);
            self.rect(x + 5, top + 5, hw - 10, 37, EMPTY);
            for (d, jamb) in [(x, x), (x + hw - 5, x + hw - 3)] {
                self.rect(d, y0 - 32, 5, 32, EMPTY);
                self.fill(jamb, y0 - 32, 3, 32, PILLAR);
            }
            self.rect(x - 2, top, hw + 4, 3, STONE);
            // An awning over the way in from the street.
            let a = if left { x + hw } else { x - 13 };
            self.fill(a, top + 6, 13, 2, LINEN);
            self.fill(if left { a + 11 } else { a }, top + 8, 2, 34, BEAM);
            match self.r.range(0, 3) {
                0 => {
                    self.fill(m - 14, y0 - 10, 28, 2, BEAM);
                    self.fill(m - 12, y0 - 8, 2, 8, BEAM);
                    self.fill(m + 10, y0 - 8, 2, 8, BEAM);
                    self.prop(Prop::Urn, m, y0 - 10);
                }
                1 => self.prop(Prop::Chest, m, y0),
                2 => {
                    self.prop(Prop::Urn, m - 12, y0);
                    self.prop(Prop::Urn, m + 10, y0);
                }
                _ => self.ops.push(Op::Heap(m, y0, 18, 9, SAND)),
            }
            // On the roof: a smaller house, or what came through the sky.
            if (i as i32 + k) % 2 == 0 && t.1 - t.0 > 70 {
                self.rect(m - 20, top - 34, 40, 34, SANDSTONE);
                self.rect(m - 15, top - 29, 30, 29, EMPTY);
                self.rect(if left { m + 15 } else { m - 20 }, top - 22, 5, 22, EMPTY);
                self.fill(if left { m + 17 } else { m - 20 }, top - 22, 3, 22, PILLAR);
                self.rect(m - 22, top - 34, 44, 3, STONE);
                let p = if self.r.chance(35) { Prop::Chest } else { Prop::Urn };
                self.prop(p, m - 2, top);
            } else {
                self.spout((t.0 + t.1) / 2, CEIL + 3);
                self.ops.push(Op::Heap(m, top, 24, 10, SAND));
            }
        }
    }
}
