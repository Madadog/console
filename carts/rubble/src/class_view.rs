//! Drawing the flail's ball and chain, and what a mason holds.

use crate::game::*;
use crate::sim::*;

impl Game {
    /// `hand` is where the player's hand is.
    pub(crate) fn draw_flail(&self, run: &Run, hand: (f32, f32)) {
        let p = &run.p;
        self.held(&self.weapons[Class::Flail as usize], hand.0, hand.1, p.aim, lumen_sdk::WHITE_TINT);
    }

    pub(crate) fn draw_mason(&self, run: &Run, hand: (f32, f32)) {
        let p = &run.p;
        self.held(&self.weapons[Class::Mason as usize], hand.0, hand.1, p.aim, lumen_sdk::WHITE_TINT);
    }
}
