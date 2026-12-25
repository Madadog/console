//! The halls of the glutton, the worm and the engine. `rooms.rs` has the
//! others. `fx` and `fw` mirror a place, and a span, where the way out is on
//! the left.

use crate::cells::*;
use crate::gen::*;
use crate::rooms::*;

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

    pub(crate) fn worm_hall(&mut self, fx: Point, fw: Across) {
        self.glutton_hall(fx, fw);
    }

    pub(crate) fn engine_hall(&mut self, fx: Point, fw: Across) {
        self.glutton_hall(fx, fw);
    }
}
