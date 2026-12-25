//! Drawing the buried city's foes.

use crate::game::*;
use crate::sim::*;

impl Game {
    /// Which picture of a foe, how far it is stretched each way, and tilted.
    pub(crate) fn buried_pose(&self, _m: &Mob, _n: usize, _t: u32) -> (usize, f32, f32, f32) {
        (0, 1.0, 1.0, 0.0)
    }

    /// Over the foe, in its own colours.
    pub(crate) fn buried_arms(&self, _m: &Mob, _fx: f32, _fy: f32, _t: u32) {}

    /// What they give off: over the darkness, with blending set to `Alpha`.
    pub(crate) fn buried_portents(&self, _run: &Run, _m: &Mob, _t: u32) {}
}
