//! Drawing the clockworks: machines, belts, and what their foes give off.

use crate::game::*;
use crate::gen::*;
use crate::sim::*;
use lumen_sdk::*;

impl Game {
    /// Which picture of a foe, how far it is stretched each way, and tilted.
    pub(crate) fn clock_pose(&self, m: &Mob, _n: usize, _t: u32) -> (usize, f32, f32, f32) {
        let _ = m;
        (0, 1.0, 1.0, 0.0)
    }

    /// Over the foe, in its own colours.
    pub(crate) fn clock_arms(&self, _m: &Mob, _fx: f32, _fy: f32, _t: u32) {}

    /// What they give off: over the darkness, with blending set to `Alpha`.
    pub(crate) fn clock_portents(&self, _run: &Run, _m: &Mob, _t: u32) {}

    /// Machines, behind the foes. The camera is set to the world.
    pub(crate) fn draw_machines(&self, run: &Run, on_screen: &dyn Fn(f32, f32, f32) -> bool) {
        for m in run.machines.iter().filter(|m| on_screen(m.x as f32, m.y as f32, 60.0)) {
            match m.what {
                Gadget::Spout(_) => rectfill(m.x - 4, m.y - 4, 8, 4, 0x4C4438FF),
                _ => rectfill(m.x - 5, m.y - 3, 10, 6, 0x8A6A34FF),
            }
        }
    }
}
