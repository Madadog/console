//! Rooms of the buried city. The desert is above all of them, and most of
//! what holds it up can be cut: pillars are for walking past, and for bringing
//! down on whoever stands under them.

use crate::cells::*;
use crate::gen::*;
use crate::ops::Op::Heap;
use crate::rooms::*;

/// How high up a colonnade's roof lies.
const ROOF: i32 = 64;

impl Draft<'_> {
    // ----------------------------------------------------------------- parts

    /// A pillar of drums, 8 wide. `x` is its left edge.
    pub(crate) fn pillar(&mut self, x: i32, top: i32) {
        let y0 = self.floor;
        self.rect(x, top, 8, y0 - top, PILLAR);
        self.rect(x - 2, top, 12, 3, PILLAR);
        self.rect(x - 2, y0 - 4, 12, 4, PILLAR);
    }

    /// One of two, by chance.
    pub(crate) fn either<T>(&mut self, a: T, b: T) -> T {
        if self.r.chance(50) { a } else { b }
    }

    /// A coffin, stood on end. Now and then whoever is in it is not at rest.
    pub(crate) fn coffin(&mut self, x: i32, y: i32, restless: u32) {
        self.prop(Prop::Sarcophagus, x, y);
        if self.r.chance(restless) {
            self.put(Thing::Foe(Foe::Husk), x, y);
        }
    }

    /// A spout in a stone mouth.
    pub(crate) fn spout(&mut self, x: i32, y: i32) {
        self.rect(x - 6, y - 5, 12, 5, STONE);
        self.put(Thing::Gadget(Gadget::Spout(SAND)), x, y);
    }

    /// What the desert adds to any room: a drift against something, and a
    /// place where it is still coming in.
    pub(crate) fn sand_in(&mut self, halves: &[Span], tops: &[Span]) {
        if self.r.chance(55) {
            let (a, b) = halves[self.r.range(0, halves.len() as i32 - 1) as usize];
            let x = self.r.range(a + 14, (b - 14).max(a + 14));
            self.heap(x, 24, 8, SAND);
        }
        if matches!(self.theme, Theme::Hall | Theme::Crypt | Theme::Library | Theme::Barracks | Theme::Gallows) && self.r.chance(35) {
            let (a, b) = tops[self.r.range(0, tops.len() as i32 - 1) as usize];
            self.spout((a + b) / 2, CEIL + 3);
        }
    }

    // ----------------------------------------------------------------- tombs

    pub(crate) fn tomb(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        if let Some((a, b)) = self.wide().filter(|_| self.size.0 > 1 && k != 1) {
            self.mastaba(a, b);
            for (h, t) in halves.iter().zip(tops).filter(|(h, _)| h.1 <= a || h.0 >= b) {
                self.burial(*h, *t, false);
            }
            return;
        }
        let odd = self.r.range(0, 1);
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let left = i % 2 == 0;
            match k {
                1 => self.upper_tomb(*t, left),
                2 if h.1 - h.0 > 70 => self.chamber(*h, left),
                _ => self.burial(*h, *t, i as i32 % 2 == odd),
            }
        }
    }

    /// Coffins side by side on a step, with sand coming down on them, or a lamp
    /// and what they were buried with.
    pub(crate) fn burial(&mut self, h: Span, t: Span, filling: bool) {
        let (y0, m) = (self.floor, (h.0 + h.1) / 2);
        let wide = h.1 - h.0 > 70;
        let hw = if wide { 27 } else { 13 };
        self.rect(m - hw, y0 - 4, 2 * hw, 4, SANDSTONE);
        for x in if wide { vec![m - 15, m + 15] } else { vec![m] } {
            self.coffin(x, y0 - 4, 35);
        }
        if filling {
            self.spout((t.0 + t.1) / 2, CEIL + 3);
        } else {
            self.lamp((t.0 + t.1) / 2);
            self.heap(m, 7, 4, COIN);
        }
        if wide {
            let x = self.either(h.0 + 6, h.1 - 6);
            self.prop(Prop::Urn, x, y0);
        }
    }

    /// A coffin on a slab on two pillars, over whoever walks in under it.
    fn upper_tomb(&mut self, t: Span, left: bool) {
        let (y0, y) = (self.floor, 114);
        let w = (t.1 - t.0).min(46);
        let x = if left { t.0 } else { t.1 - w };
        self.rect(x, y, w, 6, SANDSTONE);
        self.pillar(x + 5, y + 6);
        self.pillar(x + w - 13, y + 6);
        self.coffin(x + w / 2, y, 20);
        let free = if left { x + w + 18 } else { x - 18 };
        if self.r.chance(50) {
            self.prop(Prop::Urn, x + w / 2, y0);
        } else {
            self.heap(x + w / 2, 8, 4, COIN);
        }
        if t.1 - t.0 > 70 {
            self.weight(free);
        }
    }

    /// A walled up chamber with a chest in it, filling with sand from the
    /// moment anyone comes near. The door is of clay; a dart waits at the back.
    pub(crate) fn chamber(&mut self, h: Span, left: bool) {
        let (y0, m) = (self.floor, (h.0 + h.1) / 2);
        let (x, w, y) = (m - 32, 64, y0 - 37);
        self.rect(x, y, w, 37, SANDSTONE);
        self.rect(x + 6, y + 6, w - 12, 31, EMPTY);
        self.rect(x - 2, y, w + 4, 3, STONE);
        let door = if left { x + w - 6 } else { x };
        self.rect(door, y0 - 22, 6, 22, CLAY);
        self.spout(m, y + 9);
        let back = if left { x + 18 } else { x + w - 18 };
        self.prop(Prop::Chest, back, y0);
        self.heap(m, 9, 5, COIN);
        let dir = if left { -1 } else { 1 };
        self.put(Thing::Gadget(Gadget::Darts(dir)), if left { x - 1 } else { x + w }, y0 - 7);
        self.prop(Prop::Urn, if left { x + 12 } else { x + w - 12 }, y);
    }

    /// A great flat tomb across the room, with a way in at either end.
    fn mastaba(&mut self, a: i32, b: i32) {
        let (y0, m) = (self.floor, (a + b) / 2);
        self.rect(m - 68, y0 - 28, 136, 28, SANDSTONE);
        self.rect(m - 46, y0 - 44, 92, 18, SANDSTONE);
        for (w, y) in [(140, y0 - 28), (96, y0 - 44)] {
            self.rect(m - w / 2, y, w, 3, STONE);
        }
        self.rect(m - 40, y0 - 38, 80, 38, EMPTY);
        for d in [-1, 1] {
            // A passage, walled up at the outer end.
            self.rect(if d < 0 { m - 68 } else { m + 40 }, y0 - 18, 28, 18, EMPTY);
            self.rect(if d < 0 { m - 66 } else { m + 61 }, y0 - 18, 5, 18, CLAY);
            self.weight(m + d * 82);
            self.prop(Prop::Statue, m + d * 38, y0 - 44);
        }
        self.coffin(m, y0, 60);
        let d = self.either(-1, 1);
        self.prop(Prop::Chest, m + d * 24, y0);
        self.prop(Prop::Urn, m - d * 20, y0);
        self.spout(m + d * 24, y0 - 35);
        self.lamp(m);
    }

    // -------------------------------------------------------------- sinkholes

    pub(crate) fn sinkhole(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        if let Some((a, b)) = self.wide().filter(|_| k == 1) {
            return self.lake(a, b);
        }
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (left, m, w) = (i % 2 == 0, (h.0 + h.1) / 2, h.1 - h.0);
            if k == 2 && w > 70 {
                // A mouth between two dunes, and more sand held back above it.
                self.pool(m - 15, 30, 26, QUICKSAND);
                self.heap(h.0 + 10, 16, 9, SAND);
                self.heap(h.1 - 10, 16, 9, SAND);
                self.hopper((t.0 + t.1) / 2 - 18, 36, 34, SAND, CLAY);
                continue;
            }
            let x = h.0 + 14;
            self.pool(x, w - 28, 26, QUICKSAND);
            if w > 70 {
                self.rect(m - 6, y0 - 1, 12, 30, SANDSTONE);
                let p = self.either(Prop::Crate, Prop::Statue);
                self.prop(p, m, y0 - 1);
            }
            // A ledge over it, with something that rolls.
            let long = (t.1 - t.0).min(50);
            let lx = if left { t.0 - 6 } else { t.1 + 6 - long };
            self.ledge(lx, long, 112, SANDSTONE);
            self.prop(Prop::Boulder, if left { lx + long - 14 } else { lx + 14 }, 112);
            if t.1 - t.0 > 70 {
                self.rope(if left { t.1 - 12 } else { t.0 + 12 });
            }
        }
    }

    /// Quicksand from wall to wall, with stumps of pillars to hop along on and
    /// blocks hung over it.
    fn lake(&mut self, a: i32, b: i32) {
        let y0 = self.floor;
        let (x, w) = (a + 16, b - a - 32);
        self.pool(x, w, 28, QUICKSAND);
        let n = (w / 38).max(1);
        for i in 0..n {
            let sx = x + (2 * i + 1) * w / (2 * n);
            let top = y0 - self.r.range(0, 9);
            self.rect(sx - 7, top, 14, y0 + 30 - top, SANDSTONE);
            if i % 2 == 0 {
                self.rope(sx + w / (2 * n));
            } else {
                self.hang(sx + w / (2 * n), 30, Load::Block(22, 16, SANDSTONE));
            }
            if i == n / 2 {
                self.prop(Prop::Urn, sx, top);
            }
        }
    }

    // ------------------------------------------------------------- colonnades

    pub(crate) fn colonnade(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        self.laden = true;
        let y0 = self.floor;
        for (i, (h, t)) in halves.iter().zip(tops).enumerate() {
            let (a, w) = (t.0 + 1, t.1 - t.0 - 2);
            let m = (h.0 + h.1) / 2;
            match k {
                1 => {
                    // Pillars that hold up nothing but what stands on them: they
                    // fall like trees.
                    for x in if w > 60 { vec![a + 14, a + w - 22] } else { vec![a + w / 2 - 4] } {
                        self.pillar(x, ROOF + 5);
                        self.rect(x - 4, ROOF, 16, 5, SANDSTONE);
                        let p = self.either(Prop::Statue, Prop::Boulder);
                        self.prop(p, x + 4, ROOF);
                    }
                    if w > 60 {
                        self.coffin(m, y0, 25);
                    }
                }
                2 => {
                    // One heavy block to a pillar.
                    let n = (w / 26).max(1);
                    for j in 0..n {
                        let x = a + (w - n * 26) / 2 + j * 26;
                        self.rect(x, ROOF - 10, 23, 22, if (i as i32 + j) % 2 == 0 { STONE } else { SANDSTONE });
                        self.pillar(x + 8, ROOF + 12);
                    }
                }
                _ => {
                    // A roof on three pillars, with the desert on top, and
                    // something that shines in it.
                    self.rect(a, ROOF, w, 11, SANDSTONE);
                    self.rect(a + 4, ROOF + 11, w - 8, 3, STONE);
                    for x in [a, a + w - 3] {
                        self.rect(x, ROOF - 9, 3, 9, SANDSTONE);
                    }
                    self.rect(a + 3, ROOF - 7, w - 6, 7, SAND);
                    self.ops.push(Heap(a + w / 2, ROOF - 7, 9, 4, COIN));
                    let n = if w > 60 { 3 } else { 2 };
                    for j in 0..n {
                        self.pillar(a + 6 + j * (w - 20) / (n - 1), ROOF + 14);
                    }
                }
            }
        }
        if k != 1 {
            let h = halves[self.r.range(0, halves.len() as i32 - 1) as usize];
            self.prop(Prop::Urn, (h.0 + h.1) / 2 + 12, y0);
        }
    }
}
