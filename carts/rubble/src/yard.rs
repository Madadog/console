//! Building in the open country. A `Yard` takes strokes and things in the
//! world's own cells, and hands each room they touch its share of them in the
//! end.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::lands::Ground;
use crate::ops::*;

/// What a wall at the back is of.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Wall {
    Planks,
    Stones,
    Bricks,
    /// The inside of a hollow tree.
    Heartwood,
    Blocks,
    Basalt,
}

/// A picture that hangs at the back, or stands far off.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Scene {
    Window,
    Shelf,
    Hearth,
    Bed,
    /// A mill's sails, which turn: the middle of their hub.
    Sails,
    /// A house further off.
    Cottage(u8),
    /// Trees behind the trees: which kind, and which of its pictures.
    Trees(Land, u8),
}

/// Something behind the cells: only to be looked at, so nothing but the views
/// asks what it is. Its place is in the world.
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
#[derive(Clone, Copy, Debug)]
pub enum Back {
    /// A wall: x, y, width, height, and how much higher it is in the middle,
    /// under a gable.
    Wall(Wall, i32, i32, i32, i32, i32),
    /// A picture: the middle of its bottom edge.
    Scene(Scene, i32, i32),
}

/// What is to be built in a land, in the order it is built in.
pub(crate) struct Yard<'a> {
    pub lay: Lay,
    pub ground: &'a Ground,
    pub ops: Vec<Op>,
    pub backs: Vec<Back>,
    /// Where one can climb down into the ground.
    pub holes: Vec<i32>,
    pub things: Vec<(Thing, i32, i32)>,
}

impl<'a> Yard<'a> {
    pub(crate) fn new(lay: Lay, ground: &'a Ground) -> Yard<'a> {
        Yard { lay, ground, ops: Vec::new(), backs: Vec::new(), holes: Vec::new(), things: Vec::new() }
    }

    /// Hands every room its share of it all, and returns what is only to be
    /// looked at.
    pub(crate) fn deal(self, rooms: &mut [Room]) -> Vec<Back> {
        let (lay, at) = (self.lay, |cx: i32, cy: i32| (cy * self.lay.w + cx) as usize);
        for op in self.ops {
            let (x, y, w, h) = op.bounds();
            let span = |a: i32, n: i32, size: i32, from: i32, most: i32| (a.div_euclid(size) - from).max(0)..((a + n - 1).div_euclid(size) - from + 1).min(most);
            for cy in span(y, h, ROOM_H, lay.y, lay.h) {
                for cx in span(x, w, ROOM_W, lay.x, lay.w) {
                    let room = &mut rooms[at(cx, cy)];
                    room.ops.push(op.clone().shift(-room.x * ROOM_W, -room.y * ROOM_H));
                }
            }
        }
        for (t, x, y) in self.things {
            // What stands on a room's first row belongs to the one above.
            let (cx, cy) = (x.div_euclid(ROOM_W) - lay.x, (y - 1).div_euclid(ROOM_H) - lay.y);
            if (0..lay.w).contains(&cx) && (0..lay.h).contains(&cy) {
                rooms[at(cx, cy)].things.push((t, x, y));
            }
        }
        self.backs
    }

    /// The first and the last column of the land.
    pub(crate) fn sides(&self) -> (i32, i32) {
        (self.lay.x * ROOM_W, (self.lay.x + self.lay.w) * ROOM_W - 1)
    }

    pub(crate) fn top(&self, x: i32) -> i32 {
        self.ground.top(x)
    }

    pub(crate) fn op(&mut self, op: Op) {
        self.ops.push(op);
    }

    pub(crate) fn put(&mut self, t: Thing, x: i32, y: i32) {
        self.things.push((t, x, y));
    }

    pub(crate) fn prop(&mut self, p: Prop, x: i32, y: i32) {
        self.put(Thing::Prop(p), x, y);
    }

    pub(crate) fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, m: Mat) {
        self.op(Op::Rect(x, y, w, h, m));
    }

    pub(crate) fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, m: Mat) {
        self.op(Op::Fill(x, y, w, h, m));
    }

    pub(crate) fn heap(&mut self, x: i32, y: i32, hw: i32, h: i32, m: Mat) {
        self.op(Op::Heap(x, y, hw, h, m));
    }

    pub(crate) fn bowl(&mut self, x: i32, y: i32, hw: i32, h: i32, m: Mat) {
        self.op(Op::Bowl(x, y, hw, h, m));
    }

    /// A straight limb, beam or tunnel.
    pub(crate) fn limb(&mut self, from: (i32, i32), to: (i32, i32), thick: (f32, f32), m: Mat) {
        self.op(Op::Limb(Bough { from, to, thick, rough: 0.0, m }));
    }

    /// The same with uneven sides, as in a cave.
    pub(crate) fn bore(&mut self, from: (i32, i32), to: (i32, i32), thick: (f32, f32), rough: f32, m: Mat) {
        self.op(Op::Limb(Bough { from, to, thick, rough, m }));
    }

    pub(crate) fn leaves(&mut self, x: i32, y: i32, rx: i32, ry: i32) {
        self.op(Op::Crown(x, y, rx, ry, hash(x, y, 101), LEAF));
    }

    /// Turns patches of a material in a box into another.
    pub(crate) fn stain(&mut self, (x, y, w, h): (i32, i32, i32, i32), from: Mat, to: Mat, percent: u8, size: u8) {
        self.op(Op::Patch(x, y, w, h, from, to, percent, size, hash(x, y, 103)));
    }

    /// A stretch of floor, flush with the ground, that no grass grows on.
    pub(crate) fn floor(&mut self, x: i32, y: i32, w: i32, thick: i32, m: Mat) {
        self.rect(x, y - 12, w, 12, EMPTY);
        self.rect(x, y, w, thick, m);
    }

    /// A pool: half its width, its depth, and how far under the rim it is full.
    pub(crate) fn pool(&mut self, x: i32, y: i32, (hw, deep, dip): (i32, i32, i32), bed: Mat, m: Mat) {
        self.bowl(x, y, hw + 4, deep + 4, bed);
        self.bowl(x, y, hw, deep, EMPTY);
        // What is left of the bowl under the water's surface.
        let w = (hw as f32 * (1.0 - dip as f32 / deep as f32).sqrt()) as i32;
        self.bowl(x, y + dip, w, deep - dip, m);
    }
}
