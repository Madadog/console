//! What more than one place in the open country is put together from: houses,
//! awnings, lamps and fences, and rooms under the ground with a way down.
//!
//! Posts and floors are beams, which nobody runs into: one goes past a post,
//! and jumps up through a floor. So a house has a door on either side, and is
//! in nobody's way.

use crate::cells::*;
use crate::gen::*;
use crate::yard::*;

/// How high a doorway is, and one storey.
pub(crate) const DOOR: i32 = 27;
pub(crate) const STOREY: i32 = 34;

/// A house to be built.
#[derive(Clone, Copy, Debug)]
pub(crate) struct House {
    pub wall: Mat,
    pub roof: Mat,
    /// What is seen behind whoever is inside.
    pub back: Wall,
    pub wide: i32,
    pub storeys: i32,
    /// How high its roof is over the eaves.
    pub pitch: i32,
}

impl Yard<'_> {
    /// Puts up a house: the middle of its floor. Returns how high its eaves are.
    pub(crate) fn house(&mut self, x: i32, y: i32, h: House) -> i32 {
        let (half, eaves) = (h.wide / 2, y - h.storeys * STOREY);
        self.rect(x - half - 9, eaves - h.pitch, 2 * half + 18, y - eaves + h.pitch, EMPTY);
        // Up to where the roof meets the walls, and on under the gable.
        let lift = h.pitch * 8 / (half + 8);
        self.backs.push(Back::Wall(h.back, x - half, eaves - lift, 2 * half, y - eaves + lift, h.pitch - lift - 1));
        self.rect(x - half - 3, y, 2 * half + 6, 5, STONE);
        self.rect(x - half, y, 2 * half, 2, WOOD);
        self.gable(x, eaves - 1, half + 8, h.pitch, h.roof);
        for side in [-1, 1] {
            let edge = if side < 0 { x - half } else { x + half - 4 };
            self.rect(edge, eaves - 2, 4, y - DOOR - eaves + 2, h.wall);
            // Door posts, and the one that carries the roof.
            for post in [edge, edge + 3] {
                self.rect(post, y - DOOR, 1, DOOR, BEAM);
            }
        }
        for k in 1..=h.storeys {
            self.fill(x - half + 4, y - k * STOREY, 2 * half - 8, 2, BEAM);
        }
        for k in 0..h.storeys {
            if k > 0 {
                self.backs.push(Back::Scene(Scene::Window, x - half / 2, y - k * STOREY - 11));
                self.backs.push(Back::Scene(Scene::Window, x + half / 2, y - k * STOREY - 11));
            }
        }
        eaves
    }

    /// A pitched roof: its middle, the height of its eaves, its half width and
    /// its height.
    pub(crate) fn gable(&mut self, x: i32, y: i32, hw: i32, h: i32, m: Mat) {
        for side in [-1, 1] {
            self.limb((x, y - h), (x + side * hw, y), (2.6, 2.6), m);
        }
    }

    /// Cloth over two posts: the middle of the ground under it.
    pub(crate) fn awning(&mut self, x: i32, y: i32, half: i32, high: i32) {
        for side in [-1, 1] {
            self.limb((x, y - high), (x + side * half, y - high + half / 3), (1.6, 1.3), LINEN);
            // Its fringe.
            self.fill(x + side * half - 1, y - high + half / 3, 3, 4, LINEN);
            self.fill(x + side * (half - 3), y - high + half / 3 - 2, 2, high - half / 3 + 2, BEAM);
        }
    }

    /// A lamp on a post.
    pub(crate) fn lamp(&mut self, x: i32, y: i32) {
        self.fill(x, y - 32, 2, 32, BEAM);
        self.fill(x - 5, y - 32, 5, 2, BEAM);
        self.put(Thing::Torch, x - 4, y - 25);
    }

    /// A fence that anyone walks through.
    pub(crate) fn fence(&mut self, x: i32, y: i32, w: i32) {
        self.fill(x, y - 8, w, 1, BEAM);
        self.fill(x, y - 4, w, 1, BEAM);
        for i in 0..=w / 9 {
            self.fill(x + i * 9, y - 11, 2, 11, BEAM);
        }
    }

    /// A board on a post, to know a place by. One walks past all of it.
    pub(crate) fn board(&mut self, x: i32, y: i32) {
        self.fill(x, y - 21, 2, 21, SIGN);
        self.fill(x - 7, y - 19, 16, 8, SIGN);
    }

    /// Rungs from a floor up to a height, close enough together to climb.
    pub(crate) fn rungs(&mut self, x: i32, w: i32, top: i32, foot: i32, m: Mat) {
        let mut y = foot - 24;
        while y > top + 9 {
            self.fill(x, y, w, 2, m);
            y -= 24;
        }
        self.fill(x, top, w, 2, m);
    }

    /// A room under the ground, walled, with its floor's middle at (`x`, `y`).
    pub(crate) fn chamber(&mut self, x: i32, y: i32, half: i32, high: i32, wall: Mat, back: Wall) {
        self.rect(x - half - 5, y - high - 5, 2 * half + 10, high + 11, wall);
        self.rect(x - half, y - high, 2 * half, high, EMPTY);
        self.backs.push(Back::Wall(back, x - half, y - high, 2 * half, high, 0));
    }

    /// A shaft with rungs, from an opening at height `top` to a floor below it.
    pub(crate) fn ladder(&mut self, x: i32, (top, foot): (i32, i32), high: i32, wall: Mat, back: Wall) {
        self.rect(x - 17, top, 34, foot - high - top, wall);
        self.rect(x - 13, top - 3, 26, foot - top + 3, EMPTY);
        self.rungs(x - 10, 20, top, foot, BEAM);
        self.backs.insert(0, Back::Wall(back, x - 13, top, 26, foot - top, 0));
    }

    /// A straight way through whatever stands at (`x`, `y`): half its length.
    pub(crate) fn passage(&mut self, x: i32, y: i32, half: i32, high: i32) {
        self.rect(x - half, y - high, 2 * half, high, EMPTY);
    }

    /// Something of worth: which one is up to `r`.
    pub(crate) fn treasure(&mut self, r: &mut Rng, x: i32, y: i32) {
        match r.range(0, 5) {
            0 => self.put(Thing::Site(SiteKind::Cache), x, y),
            1 => {
                self.prop(Prop::Urn, x - 8, y);
                self.put(Thing::Tool(any_tool(r)), x + 8, y - 4);
            }
            2 => {
                self.heap(x, y, 13, 6, COIN);
                self.put(Thing::Potion, x + 18, y);
            }
            _ => self.prop(Prop::Chest, x, y),
        }
    }

    /// Something that anyone might have left behind.
    pub(crate) fn clutter(&mut self, r: &mut Rng, x: i32, y: i32) {
        let p = match r.range(0, 4) {
            0 | 1 => Prop::Crate,
            2 => Prop::Barrel,
            3 => Prop::Urn,
            _ => Prop::Shelf,
        };
        self.prop(p, x, y);
    }
}
