//! Trees coming down. A tree is its wood: leaves hold nothing up, and a crown
//! that touches the next one's does not hang on to it. Once no wood leads down
//! to the ground any more, what is above the cut falls, crown and all. It sheds
//! its leaves where it strikes, so what stays is a trunk to walk along, to burn
//! or to chop up.

use crate::cells::*;
use crate::gen::hash;
use crate::world::*;
use rapier2d::prelude::Vector;

/// How far from the wood leaves still belong to a tree, in cells.
const TWIG: i32 = 24;
/// The most cells looked at for a tree's wood, and for a bunch of leaves.
const WOODEN: usize = 2200;
const BUNCH: usize = 700;
/// How a felled tree starts to go over: in cells and turns a second.
const LEAN: (f32, f32) = (12.0, 1.3);
/// The most leaves that fly when a crown bursts, or withers.
const FLURRY: usize = 90;

const BESIDE: [(i32, i32); 4] = [(0, 1), (1, 0), (-1, 0), (0, -1)];

/// Whether something that grows can hold on to a material.
fn holds(m: Mat) -> bool {
    info(m).kind == Kind::Solid && !is_plant(m) && !matches!(m, WEB | VINE)
}

impl World {
    /// Sees to what grows at a place next to something that is gone. `false` if
    /// nothing grows there.
    pub(crate) fn loosen(&mut self, x: i32, y: i32) -> bool {
        match self.grid.mat(x, y) {
            TRUNK => self.topple(x, y),
            m if is_flimsy(m) => self.wither(x, y),
            _ => return false,
        }
        true
    }

    /// Lets a tree fall that has no wood to stand on any more.
    fn topple(&mut self, x: i32, y: i32) {
        let Some(mut cells) = self.grid.patch(x, y, WOODEN, |m| m == TRUNK, holds) else { return };
        let wood = cells.len();
        // Its leaves, as far as the wood is close, and what hangs from it.
        let mut from = 0;
        for far in 0..MAX_SPAN {
            let ring = from..cells.len();
            from = ring.end;
            for i in ring {
                let (cx, cy) = cells[i];
                for (dx, dy) in BESIDE {
                    let (nx, ny) = (cx + dx, cy + dy);
                    let m = self.grid.mat(nx, ny);
                    if (m == VINE || m == LEAF && far < TWIG) && cells.len() < MAX_PIECE && self.grid.claim(nx, ny) {
                        cells.push((nx, ny));
                    }
                }
            }
        }
        let (x0, x1) = (cells.iter().map(|c| c.0).min().unwrap(), cells.iter().map(|c| c.0).max().unwrap());
        let (y0, y1) = (cells.iter().map(|c| c.1).min().unwrap(), cells.iter().map(|c| c.1).max().unwrap());
        // Twigs just drop off.
        if wood < 40 || x1 - x0 >= MAX_SPAN || y1 - y0 >= MAX_SPAN || self.free_slot().is_none() {
            return self.uproot(&cells[..wood]);
        }
        let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
        let mut pic = vec![0u16; (w * h) as usize];
        for &(x, y) in &cells {
            pic[((y - y0) * w + x - x0) as usize] = self.grid.raw(x, y) & !0xF0;
            self.grid.set(x, y, 0);
        }
        // What was too far out for it, or only seemed to belong to it.
        for &(x, y) in &cells[wood..] {
            for i in 0..9 {
                let (nx, ny) = (x + i % 3 - 1, y + i / 3 - 1);
                if is_flimsy(self.grid.mat(nx, ny)) {
                    self.wither(nx, ny);
                }
            }
        }
        let (cx, cy) = center(&pic, w);
        // Away from whoever cut it.
        let side = if x0 as f32 + cx < self.eye.0 { -1.0 } else { 1.0 };
        self.fx.push(Fx::Crack(x as f32, y as f32, wood as u32 / 8));
        self.add_body(w, h, pic, Place::at(x0 as f32 + cx, y0 as f32 + cy), Vector::new(side * LEAN.0, 0.0), side * LEAN.1, None);
    }

    /// Leaves and blades of grass that nothing holds are blown away.
    fn wither(&mut self, x: i32, y: i32) {
        let Some(cells) = self.grid.patch(x, y, BUNCH, is_flimsy, |m| m == TRUNK || holds(m)) else { return };
        let one_in = 1 + cells.len() / FLURRY;
        for (i, (x, y)) in cells.into_iter().enumerate() {
            let c = self.grid.raw(x, y);
            self.grid.set(x, y, 0);
            if i % one_in == 0 {
                self.flutter(x, y, c, 0.0, 0.0);
            }
        }
    }

    fn flutter(&mut self, x: i32, y: i32, c: u16, vx: f32, vy: f32) {
        let r = hash(x, y, self.grid.tick);
        self.throw(x, y, c & !0xF0, vx + (r & 127) as f32 - 63.0, vy - (r >> 8 & 63) as f32);
    }

    /// A tree that strikes something loses its leaves, and is timber from then
    /// on.
    pub(crate) fn shed(&mut self, s: usize) {
        let Some(b) = self.bodies[s].as_mut().filter(|b| b.cells.iter().any(|&c| (c >> 8) as Mat == TRUNK)) else { return };
        let (pose, middle, w) = (b.pose, (b.cx, b.cy), b.w);
        let mut gone = Vec::new();
        for (i, c) in b.cells.iter_mut().enumerate() {
            match (*c >> 8) as Mat {
                TRUNK => *c = cell(WOOD, *c as u8 & 15),
                LEAF | VINE => gone.push((i as i32, std::mem::take(c))),
                _ => {}
            }
        }
        b.dirty = true;
        let one_in = 1 + gone.len() / FLURRY;
        for (i, c) in gone.into_iter().step_by(one_in) {
            let (x, y) = pose.out((i % w) as f32 + 0.5 - middle.0, (i / w) as f32 + 0.5 - middle.1);
            self.flutter(x as i32, y as i32, c, 0.0, -30.0);
        }
    }
}
