//! Machines built into rooms: pistons, steam vents, dart traps and spouts.
//! They run by themselves while anyone is near, and hurt whoever is in the
//! way: foes as well.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;

pub struct Machine {
    pub what: Gadget,
    /// Where it is fixed: see `Gadget`.
    pub x: i32,
    pub y: i32,
    /// Ticks into what it is doing.
    pub t: i32,
    /// How far out it is, for a piston; how many cells are left, for a spout.
    pub out: i32,
}

/// Cells that a spout has in it.
const SPOUT: i32 = 900;

impl Machine {
    pub fn new(what: Gadget, x: i32, y: i32) -> Machine {
        // Not all in step.
        let t = (hash(x, y, 21) % 120) as i32;
        Machine { what, x, y, t, out: if matches!(what, Gadget::Spout(_)) { SPOUT } else { 0 } }
    }
}

impl Run {
    pub(crate) fn run_machines(&mut self) {
        let (px, py) = self.p.a.mid();
        let mut all = std::mem::take(&mut self.machines);
        for m in &mut all {
            let (dx, dy) = (px - m.x as f32, py - m.y as f32);
            if dx.abs() > 230.0 || dy.abs() > 170.0 || !self.world.grid.holds(m.x, m.y, m.x, m.y, 16) {
                continue;
            }
            m.t += 1;
            match m.what {
                Gadget::Spout(stuff) => self.spout(m, stuff),
                Gadget::Piston(_) | Gadget::Vent | Gadget::Darts(_) => {}
            }
        }
        self.machines = all;
    }

    /// Lets a few cells go at a time, unless what it fills is full.
    fn spout(&mut self, m: &mut Machine, stuff: Mat) {
        if m.out > 0 && m.t % 3 == 0 && self.world.grid.mat(m.x, m.y + 4) == EMPTY {
            m.out -= 1;
            let shade = (self.rng.next() >> 9 & 15) as u8;
            self.world.throw(m.x + (m.t / 3) % 3 - 1, m.y + 1, cell(stuff, shade), 0.0, 30.0);
        }
    }
}
