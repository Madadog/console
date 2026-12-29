//! Rooms of the clockworks: press lines, boilers and coils. What a machine
//! does here it does to anyone, on a beat that can be learnt.

use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::rooms::*;

/// A belt that runs this way.
fn tread(way: i32) -> Mat {
    if way > 0 { BELT_R } else { BELT_L }
}

impl Draft<'_> {
    pub(crate) fn gadget(&mut self, g: Gadget, x: i32, y: i32) {
        self.put(Thing::Gadget(g), x, y);
    }

    /// A belt flush with the floor, between two brass sills.
    pub(crate) fn belt_floor(&mut self, x: i32, w: i32, way: i32) {
        self.pits = true;
        self.rect(x - 3, self.floor, w + 6, 7, BRASS);
        self.rect(x, self.floor, w, 5, tread(way));
    }

    /// The same with a lip at its far end: people step over it, and what the
    /// belt brings stays there, clear of doors and shafts.
    pub(crate) fn feed(&mut self, x: i32, w: i32, way: i32) {
        self.belt_floor(x, w, way);
        self.rect(if way > 0 { x + w } else { x - 4 }, self.floor - 3, 4, 3, BRASS);
    }

    /// A press in the ceiling that comes down to a hand's breadth over the floor.
    pub(crate) fn press(&mut self, x: i32) {
        self.laden = true;
        // A plate to hold it, whatever has got into the ceiling.
        self.rect(x - 14, CEIL - 6, 28, 6, IRON);
        self.gadget(Gadget::Piston(self.floor - CEIL - 13), x, CEIL);
    }

    pub(crate) fn vent(&mut self, x: i32) {
        self.pits = true;
        self.rect(x - 10, self.floor, 20, 6, IRON);
        self.gadget(Gadget::Vent, x, self.floor);
    }

    /// A post with a dart trap in it, low enough to jump, facing `way`.
    pub(crate) fn dart_post(&mut self, x: i32, way: i32) {
        let y = self.floor;
        self.rect(x - 5, y - 15, 10, 15, BRASS);
        self.rect(x - 6, y - 17, 12, 3, IRON);
        self.gadget(Gadget::Darts(way), if way > 0 { x + 5 } else { x - 6 }, y - 7);
    }

    /// The way from this side of the room towards its middle, if it ends at a
    /// wall with nothing in the way at this height.
    fn by_wall(&self, i: usize, h: Span) -> Option<(i32, i32)> {
        let last = i == 2 * self.size.0 as usize - 1;
        let side = if i == 0 { LEFT } else if last { RIGHT } else { return None };
        let c = self.at(if i == 0 { 0 } else { self.size.0 - 1 }, self.size.1 - 1);
        (c.high & side == 0 && c.closet & side == 0 && h.1 - h.0 > 70).then_some(if i == 0 { (WALL, 1) } else { (self.size.0 * ROOM_W - WALL, -1) })
    }

    // ---------------------------------------------------------------- works

    pub(crate) fn works(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        match (k, self.wide()) {
            (1, wide) => {
                // Belts up on brackets, loaded, behind boards. What comes down
                // is carried back to the wall by the belt on the floor.
                for (i, &h) in halves.iter().enumerate() {
                    let Some((x, d)) = self.by_wall(i, h) else {
                        self.short_line(h, tops[i], if i % 2 == 0 { 1 } else { -1 });
                        continue;
                    };
                    let from = |a: i32, w: i32| if d > 0 { x + a } else { x - a - w };
                    self.belt_floor(from(12, 70), 70, -d);
                    let y = 98;
                    self.rect(from(-4, 78), y, 78, 3, BRASS);
                    self.rect(from(0, 70), y - 4, 70, 5, tread(d));
                    self.rect(from(66, 4), y - 30, 4, 26, WOOD);
                    let load = [Prop::Gear, Prop::Crate, Prop::Gear, Prop::Barrel, Prop::Boulder];
                    for a in [13, 34, 55] {
                        let p = load[self.r.range(0, load.len() as i32 - 1) as usize];
                        self.prop(p, x + d * a, y - 4);
                    }
                }
                if let Some((a, b)) = wide {
                    if self.size.0 == 1 {
                        self.rope((a + b) / 2);
                    } else {
                        for x in [a + (b - a) / 3, b - (b - a) / 3] {
                            self.press(x);
                        }
                    }
                }
            }
            (2, Some((a, b))) => {
                // A hill with wheels at the top, and a belt down each side
                // that brings back what has rolled off it.
                let c = (a + b) / 2;
                self.rect(c - 26, y0 - 34, 52, 34, BRASS);
                self.ops.push(Op::Slope(c - 82, y0, 56, 34, BRASS));
                self.ops.push(Op::Slope(c + 26, y0, 56, -34, BRASS));
                // Hollow, with something in it for whoever gets in.
                self.rect(c - 20, y0 - 28, 40, 28, EMPTY);
                self.rect(c - 26, y0 - 22, 6, 22, CLAY);
                self.heap(c + 6, 11, 6, COIN);
                for d in [-1, 1] {
                    self.rect(c + d * 24 - 2, y0 - 56, 4, 22, WOOD);
                    self.prop(Prop::Gear, c + d * 11, y0 - 34);
                }
                self.prop(Prop::Gear, c, y0 - 54);
                if b - a > 260 {
                    self.belt_floor(a + 6, c - 90 - a, 1);
                    self.belt_floor(c + 84, b - c - 90, -1);
                    self.press(a + 50);
                    self.press(b - 50);
                }
            }
            (2, None) => {
                for (i, &h) in halves.iter().enumerate() {
                    let Some((x, d)) = self.by_wall(i, h) else {
                        self.short_line(h, tops[i], if i % 2 == 0 { -1 } else { 1 });
                        continue;
                    };
                    // Wheels on a shelf with a gate, over a belt.
                    let from = |a: i32, w: i32| if d > 0 { x + a } else { x - a - w };
                    self.rect(from(-4, 58), 104, 58, 5, BRASS);
                    self.ops.push(Op::Slope(from(0, 50), 104, 50, -16 * d, BRASS));
                    self.rect(from(50, 4), 80, 4, 24, WOOD);
                    self.prop(Prop::Gear, x + d * 14, 90);
                    self.prop(Prop::Gear, x + d * 36, 96);
                    self.belt_floor(from(10, 70), 70, d);
                }
            }
            (_, Some((a, b))) => {
                // The press line: one long belt under a row of presses.
                let way = if self.r.chance(50) { 1 } else { -1 };
                self.feed(a + 10, b - a - 20, way);
                // One of them at the very end, where everything gets to.
                let n = ((b - a) / 74).max(2);
                let end = if way > 0 { b - 22 } else { a + 22 };
                for i in 0..n {
                    self.press(end - way * i * (b - a - 60) / (n - 1));
                }
                let start = if way > 0 { a + 22 } else { b - 22 };
                for (i, p) in [Prop::Crate, Prop::Barrel, Prop::Crate].into_iter().enumerate() {
                    self.prop(p, start + way * 19 * i as i32, y0);
                }
            }
            _ => {
                for (i, (&h, &t)) in halves.iter().zip(tops).enumerate() {
                    self.short_line(h, t, if i % 2 == 0 { 1 } else { -1 });
                }
            }
        }
    }

    /// A belt with one press over it, in half a room.
    fn short_line(&mut self, h: Span, t: Span, way: i32) {
        let w = h.1 - h.0;
        if w < 50 {
            return self.prop(Prop::Gear, (h.0 + h.1) / 2, self.floor);
        }
        // It feeds the press.
        let x = (t.0 + t.1) / 2 + way * 8;
        let from = if way > 0 { h.0 + 5 } else { h.1 - 5 };
        self.feed(from.min(x + way * 13), (x + way * 13 - from).abs(), way);
        self.press(x);
        let p = if self.r.chance(50) { Prop::Crate } else { Prop::Gear };
        self.prop(p, from + way * 11, self.floor);
    }

    // --------------------------------------------------------------- boilers

    pub(crate) fn boiler(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        for (i, (&h, &t)) in halves.iter().zip(tops).enumerate() {
            let (w, m) = (h.1 - h.0, (h.0 + h.1) / 2);
            // Which way the middle of the room is.
            let d = if i % 2 == 0 { 1 } else { -1 };
            if w < 60 {
                self.vent(m);
                continue;
            }
            match k {
                1 => {
                    // Lava in a bin over a basin: together they go off.
                    let bin = (t.1 - t.0 - 6).min(34);
                    self.pool(h.0 + 16, w - 32, 20, WATER);
                    if bin > 24 {
                        self.hopper((t.0 + t.1 - bin) / 2, bin, 38, LAVA, CLAY);
                    }
                    self.prop(Prop::Gear, if d > 0 { h.0 + 4 } else { h.1 - 4 }, self.floor);
                }
                2 => {
                    // Loose things on a grating with steam under it, and a
                    // weight to throw them against.
                    self.vent(m);
                    self.slung(h.0 + 4, w - 8, 106, GRATE);
                    for (a, p) in [(-18, Prop::Barrel), (2, Prop::Crate), (20, Prop::Urn)] {
                        self.prop(p, m + a, 106);
                    }
                    if self.r.chance(50) {
                        self.weight(m - d * 30);
                    }
                }
                _ => self.kettle(h, t, d),
            }
        }
    }

    /// A boiler on legs over a bed of coals, and the vent that lets it breathe.
    fn kettle(&mut self, h: Span, t: Span, d: i32) {
        let y0 = self.floor;
        let (w, tall) = (44, 38);
        let x = if d > 0 { h.1 - w - 2 } else { h.0 + 2 };
        let (c, y) = (x + w / 2, y0 - 42 - tall);
        // Fire under a grating, sunk in the floor.
        self.pits = true;
        self.rect(c - 18, y0, 36, 16, OBSIDIAN);
        self.rect(c - 14, y0, 28, 12, EMPTY);
        self.rect(c - 14, y0 + 6, 28, 6, LAVA);
        self.rect(c - 14, y0, 28, 3, GRATE);
        // It stands on legs one can walk through, and hangs by its pipe.
        for a in [3, w - 6] {
            self.rect(x + a, y + tall, 3, y0 - y - tall, GRATE);
        }
        self.rect(c - 4, CEIL - 3, 8, y - CEIL + 4, IRON);
        self.rect(x + 3, y, w - 6, tall, BRASS);
        self.rect(x, y + 4, w, tall - 8, BRASS);
        self.rect(x + 5, y + 4, w - 10, tall - 8, EMPTY);
        self.rect(x + 5, y + 9, w - 10, tall - 13, WATER);
        // Its weak spots: a stopper underneath, and a glass to read it by.
        self.rect(c - 5, y + tall - 4, 10, 4, CLAY);
        self.rect(if d > 0 { x } else { x + w - 5 }, y + 14, 5, 9, GLASS);
        self.vent(if d > 0 { x - 17 } else { x + w + 17 });
        // Up there, where only steam takes one.
        let top = if t.1 - t.0 > 60 { [Prop::Urn, Prop::Chest, Prop::Gear][self.r.range(0, 2) as usize] } else { Prop::Urn };
        self.prop(top, c - d * 13, y);
    }

    // --------------------------------------------------------------- dynamos

    pub(crate) fn dynamo(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        let y0 = self.floor;
        self.pits = true;
        if let (0, Some((a, b))) = (k, self.wide()) {
            // One rail from wall to wall, with crates to stand on.
            self.rect(a + 4, y0, b - a - 8, 4, COPPER);
            let c = (a + b) / 2;
            self.gadget(Gadget::Dynamo, c, y0);
            for x in [c - 62, c - 34, c + 34, c + 62] {
                self.prop(Prop::Crate, x, y0);
            }
            self.lamp(c - 48);
            self.weight(c + 48);
            return;
        }
        for (i, (&h, &t)) in halves.iter().zip(tops).enumerate() {
            let (w, m) = (h.1 - h.0, (h.0 + h.1) / 2);
            let d = if i % 2 == 0 { 1 } else { -1 };
            // By the shaft, out of the doors' way.
            let inner = if d > 0 { h.1 - 9 } else { h.0 + 9 };
            if w < 60 {
                self.rect(h.0 + 2, y0, w - 4, 4, COPPER);
                self.gadget(Gadget::Dynamo, inner, y0);
                continue;
            }
            match k {
                1 => {
                    // A basin with a rim of copper, and boards over it.
                    self.pool(h.0 + 20, w - 44, 16, WATER);
                    self.rect(h.0 + 2, y0, 18, 4, COPPER);
                    self.rect(h.1 - 24, y0, 22, 4, COPPER);
                    self.gadget(Gadget::Dynamo, inner, y0);
                    self.fill(h.0 + 16, 120, w - 40, 4, BEAM);
                    for x in [h.0 + 17, h.1 - 27] {
                        self.fill(x, 120, 3, y0 - 120, BEAM);
                    }
                    let p = if self.r.chance(50) { Prop::Crate } else { Prop::Urn };
                    self.prop(p, m - 2, 120);
                }
                2 => {
                    // Two rails with a dry trench between them, and a tank of
                    // water over it: that closes the circuit.
                    self.rect(h.0 + 2, y0, w - 4, 4, COPPER);
                    self.rect(m - 16, y0, 32, 15, STONE);
                    self.rect(m - 12, y0, 24, 11, EMPTY);
                    self.rect(m - 16, y0, 4, 4, COPPER);
                    self.rect(m + 12, y0, 4, 4, COPPER);
                    let bin = (t.1 - t.0 - 6).min(34);
                    if bin > 20 {
                        self.hopper((m - bin / 2).max(t.0), bin, 34, WATER, BEAM);
                    }
                    self.gadget(Gadget::Dynamo, inner, y0);
                }
                _ => {
                    self.rect(h.0 + 2, y0, w - 4, 4, COPPER);
                    self.gadget(Gadget::Dynamo, inner, y0);
                    self.prop(Prop::Crate, m - d * 14, y0);
                    let p = if self.r.chance(50) { Prop::Crate } else { Prop::Barrel };
                    self.prop(p, m + d * 10, y0);
                    if self.r.chance(50) {
                        self.weight((t.0 + t.1) / 2);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------- everywhere else

    /// What the biome puts into rooms that are not of its own making.
    pub(crate) fn fit_out(&mut self, halves: &[Span]) {
        let own = matches!(self.theme, Theme::Works | Theme::Boiler | Theme::Dynamo);
        let i = self.r.range(0, halves.len() as i32 - 1) as usize;
        let h = halves[i];
        let x = self.r.range(h.0 + 12, h.1 - 12);
        if !own && self.r.chance(35) {
            self.prop(Prop::Gear, x, self.floor);
        }
        let hill = self.theme == Theme::Works && self.style == 2 && self.wide().is_some();
        if matches!(self.theme, Theme::Works | Theme::Hall | Theme::Barracks) && !hill && h.1 - h.0 > 60 && self.r.chance(if own { 45 } else { 30 }) {
            // By the shaft, against whoever comes in through the door.
            let i = i as i32;
            let (c, way) = (i / 2 * ROOM_W, if i % 2 == 0 { -1 } else { 1 });
            if self.at(i / 2, self.size.1 - 1).doors & DOWN != 0 || self.wide().is_none() {
                return self.dart_post(c + if way < 0 { 96 } else { 160 }, way);
            }
        }
        if self.theme == Theme::Hall && !self.pits && self.r.chance(35) {
            self.vent(if x < (h.0 + h.1) / 2 { h.0 + 14 } else { h.1 - 14 });
        }
    }
}
