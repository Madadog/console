//! Things that fall upward: what stands on the ceiling of a hall that is upside
//! down, and what floats over its floor on chains. They stay that way
//! wherever they end up, and so do their pieces.

use crate::chains::{is_firm, Chain, End, LINK};
use crate::gen::*;
use crate::props::prop_cells;
use crate::world::*;
use rapier2d::prelude::Vector;

impl Body {
    /// Which way it is pulled: -1 if it falls upward.
    pub(crate) fn pull(&self) -> f32 {
        if self.aloft { -1.0 } else { 1.0 }
    }
}

impl Chain {
    /// Whether it stands up from the floor, `at` cells from where it is tied.
    pub(crate) fn stands(&self, at: f32) -> bool {
        self.aloft && self.point(at - 3.0).1 > self.point(at + 3.0).1
    }
}

impl World {
    /// Has a body fall upward from now on.
    pub(crate) fn loft(&mut self, slot: usize) {
        let Some(b) = &mut self.bodies[slot] else { return };
        b.aloft = true;
        self.phys.bodies[b.rb].set_gravity_scale(-1.0, true);
    }

    /// A thing's place when it stands on its head under a ceiling at `y`.
    pub(crate) fn upended(x: f32, y: f32, w: i32, h: i32, cells: &[u16]) -> Place {
        let c = center(cells, w);
        Place { x: x + w as f32 / 2.0 - c.0, y: y + h as f32 - c.1, cos: -1.0, sin: 0.0 }
    }

    /// Ties something that falls upward to the floor under (`x`, `y`), on a
    /// chain of `len` cells or as long as there is room for.
    pub fn tether(&mut self, x: i32, y: i32, len: i32, p: Prop) {
        let firm = |w: &World, y: i32| is_firm(w.look(x, y));
        let Some(floor) = (y - 20..y + 60).find(|&y| firm(self, y) && !firm(self, y - 1)) else { return };
        let (w, h, cells) = prop_cells(p, (x * 31 + y) as u32);
        let free = (1..len + h + 1).take_while(|d| !firm(self, floor - d)).count() as i32;
        let len = len.min(free - h - 1).max(5) as f32;
        let (tx, ty) = (x as f32 + 0.5, floor as f32);
        let links = World::iron(tx, ty, tx, ty - len, (len / LINK).round().max(1.0) as usize);
        // Hooked in under its middle, at the lowest cell there.
        let (cx, cy) = center(&cells, w);
        let py = (0..h).rev().find(|py| cells[(py * w + cx as i32) as usize] != 0).unwrap_or(h - 1) as f32 + 1.0;
        let end = match self.add_body(w, h, cells, Place::at(tx, ty - len - py + cy), Vector::ZERO, 0.0, Some(p)) {
            Some(s) => {
                self.loft(s);
                End::Body(s as u8, cx, py)
            }
            None => End::Free,
        };
        let mut c = self.new_chain(links, End::Wall(tx, ty, x, floor), end);
        c.aloft = true;
        self.rig(c);
    }
}
