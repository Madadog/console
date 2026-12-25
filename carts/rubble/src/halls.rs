//! The halls of the glutton, the worm and the engine. `rooms.rs` has the
//! others. `fx` and `fw` mirror a place, and a span, where the way out is on
//! the left.

use crate::cells::*;
use crate::rooms::*;

pub(crate) type Point<'a> = &'a dyn Fn(i32) -> i32;
pub(crate) type Across<'a> = &'a dyn Fn(i32, i32) -> i32;

impl Draft<'_> {
    pub(crate) fn glutton_hall(&mut self, fx: Point, fw: Across) {
        for x in [56, 368] {
            self.gallery(fw(x, 62), 62, 119);
        }
        self.slung(fw(222, 68), 68, 119, BEAM);
        self.rope(fx(132));
        self.rope(fx(364));
    }

    pub(crate) fn worm_hall(&mut self, fx: Point, fw: Across) {
        self.glutton_hall(fx, fw);
    }

    pub(crate) fn engine_hall(&mut self, fx: Point, fw: Across) {
        self.glutton_hall(fx, fw);
    }
}
