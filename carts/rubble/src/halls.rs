//! The halls of the glutton, the worm and the engine. `rooms.rs` has the
//! others. `fx` and `fw` mirror a place, and a span, where the way out is on
//! the left.

use crate::cells::*;
use crate::engine::{APART, NEXT};
use crate::gen::*;
use crate::ops::*;
use crate::rooms::*;

/// Where the engine stands: as near to the middle as a thing can be.
pub(crate) const MIDST: i32 = 262;

pub(crate) type Point<'a> = &'a dyn Fn(i32) -> i32;
pub(crate) type Across<'a> = &'a dyn Fn(i32, i32) -> i32;

impl Draft<'_> {
    /// Plenty to swallow, some of it with a fuse; water to swell in, and a
    /// flame to be dried by.
    pub(crate) fn glutton_hall(&mut self, fx: Point, fw: Across) {
        let y0 = self.floor;
        for x in [124, 352] {
            self.pool(fw(x, 44), 44, 15, WATER);
        }
        self.gallery(fw(44, 62), 62, 119);
        self.slung(fw(204, 104), 104, 119, BEAM);
        self.slung(fw(232, 48), 48, 81, BEAM);
        self.slung(fw(346, 60), 60, 119, BEAM);
        self.rope(fx(146));
        self.rope(fx(330));
        self.hang(fx(186), 52, Load::Prop(Prop::Keg));
        self.hang(fx(420), 34, Load::Prop(Prop::Brazier));
        self.heap(fx(268), 17, 7, SAND);
        for (p, x, y) in [
            (Prop::Crate, 96, y0),
            (Prop::Keg, 64, 119),
            (Prop::Crate, 88, 119),
            (Prop::Boulder, 216, y0),
            (Prop::Barrel, 240, y0),
            (Prop::Boulder, 222, 119),
            (Prop::Crate, 292, y0),
            (Prop::Crate, 290, 119),
            (Prop::Keg, 256, 81),
            (Prop::Boulder, 384, 119),
        ] {
            self.prop(p, fx(x), y);
        }
    }

    /// Ground to dig in below and above, ledges on rods to get away onto, and
    /// weights to bring down on what comes out.
    pub(crate) fn worm_hall(&mut self, fx: Point, fw: Across) {
        (self.pits, self.laden) = (true, true);
        let y0 = self.floor;
        // Whatever this place is built of, the floor is something it can eat.
        self.rect(fw(WALL, 404), y0, 404, 3, STONE);
        self.rect(WALL, CEIL, 2 * ROOM_W - 2 * WALL, 28, ROCK);
        for (x, len) in [(84, 9), (116, 5), (186, 11), (222, 6), (290, 10), (318, 5), (394, 12), (450, 8)] {
            self.ops.push(Op::Spike(fx(x), CEIL + 27, 9, len, ROCK));
        }
        // The burrow that it sleeps in.
        self.rect(fw(186, 152), y0 + 9, 152, 16, EMPTY);
        self.rect(fw(320, 20), y0, 20, 20, EMPTY);
        self.heap(fx(312), 9, 6, GRAVEL);
        self.heap(fx(350), 11, 7, GRAVEL);
        for (x, w, y) in [(74, 54, 116), (172, 60, 112), (282, 54, 116), (376, 46, 112)] {
            self.fill(fw(x, w), y, w, 4, STONE);
            for r in [x + 3, x + w - 6] {
                self.fill(fw(r, 3), CEIL + 24, 3, y - CEIL - 24, BEAM);
            }
        }
        for x in [148, 256, 350] {
            self.put(Thing::Chain(24, Load::Block(24, 17, STONE)), fx(x), CEIL + 27);
        }
        self.put(Thing::Chain(999, Load::Bare), fx(58), CEIL + 27);
        for (p, x, y) in [(Prop::Boulder, 100, 116), (Prop::Boulder, 204, 112), (Prop::Keg, 188, 112), (Prop::Barrel, 300, 116), (Prop::Crate, 320, 116), (Prop::Keg, 400, 112), (Prop::Crate, 112, y0)] {
            self.prop(p, fx(x), y);
        }
    }

    /// Plates on the floor where its arms come down and grates where its
    /// flames come up: see `Run::build`, which counts them off from where the
    /// engine stands. Ledges to get away onto, and things to jam an arm with.
    pub(crate) fn engine_hall(&mut self, fx: Point, fw: Across) {
        (self.pits, self.laden) = (true, true);
        let y0 = self.floor;
        self.rect(fw(WALL, 404), y0, 404, 3, IRON);
        self.rect(fw(MIDST - 32, 64), y0, 64, 6, GRATE);
        self.rect(fw(40, 372), CEIL - 2, 372, 4, COPPER);
        // Ducts for the flames, which drain the floor as well.
        for (x, w) in [(46, 150), (330, 76)] {
            self.rect(fw(x, w), y0 + 12, w, 8, EMPTY);
        }
        for (k, side) in (0..5).flat_map(|k| [(k, -1), (k, 1)]) {
            let (arm, jet) = (MIDST + side * (NEXT + APART * k), MIDST + side * (NEXT + APART / 2 + APART * k));
            if arm < 420 {
                self.rect(fw(arm - 8, 16), y0, 16, 3, BRASS);
                self.rect(fw(arm - 10, 20), CEIL - 2, 20, 9, IRON);
            }
            if jet < 420 {
                self.rect(fw(jet - 2, 4), y0 + 2, 4, 11, EMPTY);
                self.rect(fw(jet - 2, 4), y0, 4, 2, GRATE);
                self.rect(fw(jet - 3, 6), CEIL - 2, 6, 8, COPPER);
            }
        }
        // Whatever rolls away is brought back to it, from both sides.
        for (x, w) in [(124, 28), (196, 34), (294, 34), (372, 28)] {
            let right = (x < MIDST) == (fx(0) == 0);
            self.rect(fw(x, w), y0, w, 3, if right { BELT_R } else { BELT_L });
        }
        // An arm stops at a grate, so it is safe under these.
        for x in [118, 366] {
            self.slung(fw(x, 40), 40, 119, GRATE);
        }
        for x in [186, 338] {
            self.rope(fx(x));
        }
        for (p, x, y) in [(Prop::Boulder, 128, 119), (Prop::Keg, 148, 119), (Prop::Keg, 376, 119), (Prop::Boulder, 396, 119), (Prop::Crate, 78, y0), (Prop::Barrel, 404, y0)] {
            self.prop(p, fx(x), y);
        }
    }
}
