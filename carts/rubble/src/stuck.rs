//! What sticks in things: arrows, and the thrown spear. It goes along with
//! whatever it is in, and drops out when that breaks.

use crate::cells::*;
use crate::ragdoll::Limb;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::RigidBodyHandle;

/// How long an arrow stays, and how many ticks one that dropped has left.
const LAST: i32 = 260;
const DROPPED: i32 = 110;
/// Arrows that can be about at once.
const MOST: usize = 24;
/// How far from its tip something is still held, in cells.
const BITE: i32 = 3;

/// What holds something that stuck.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hold {
    /// Walls, floors and heaps.
    Wall,
    /// A body: its slot, whose it was at the time, and the tip and the angle as
    /// seen from it.
    Body { slot: usize, rb: RigidBodyHandle, at: (f32, f32), turn: f32 },
    /// Nothing: it falls, and turns.
    Air { vx: f32, vy: f32, spin: f32 },
}

/// An arrow that stuck: its tip, its angle and its age.
#[derive(Clone, Copy, Debug)]
pub struct Stuck {
    pub x: f32,
    pub y: f32,
    pub a: f32,
    pub t: i32,
    pub hold: Hold,
}

impl World {
    /// What is there to hold something with its tip here.
    pub(crate) fn hold_at(&self, x: f32, y: f32, a: f32) -> Option<Hold> {
        // A little further in than the tip, which made a hole.
        let (fx, fy) = (x + a.cos(), y + a.sin());
        let (cx, cy) = (fx.floor() as i32, fy.floor() as i32);
        let side = 2 * BITE + 1;
        let cells = (0..side * side).map(|i| (i % side - BITE, i / side - BITE)).filter(|d| d.0 * d.0 + d.1 * d.1 <= BITE * BITE);
        let held = |(dx, dy): (i32, i32)| {
            let (x, y) = (cx + dx, cy + dy);
            match self.grid.kind(x, y) {
                Kind::Solid | Kind::Powder => Some(Hold::Wall),
                Kind::Body => {
                    let slot = self.grid.body(x, y)? as usize;
                    let b = self.bodies[slot].as_ref().filter(|b| !matches!(b.limb, Limb::Live | Limb::Fresh(_)))?;
                    let p = self.place(b);
                    Some(Hold::Body { slot, rb: b.rb, at: p.local(fx - a.cos(), fy - a.sin()), turn: a - p.sin.atan2(p.cos) })
                }
                _ => None,
            }
        };
        cells.filter_map(|d| Some((d.0 * d.0 + d.1 * d.1, held(d)?))).min_by_key(|h| h.0).map(|h| h.1)
    }

    /// Where something that stuck there is by now: its tip and its angle.
    pub fn follow(&self, hold: &Hold, was: (f32, f32, f32)) -> (f32, f32, f32) {
        let Hold::Body { slot, rb, at, turn } = *hold else { return was };
        let Some(b) = self.bodies[slot].as_ref().filter(|b| b.rb == rb) else { return was };
        let p = self.place(b);
        let (x, y) = p.out(at.0, at.1);
        (x, y, turn + p.sin.atan2(p.cos))
    }

    /// Finds out what holds something now, given what did: a wall may have come
    /// loose, and a body may have broken up or turned to wall.
    pub(crate) fn still_holds(&self, hold: &Hold, (x, y, a): (f32, f32, f32)) -> Option<Hold> {
        if let Hold::Body { slot, rb, at, .. } = *hold {
            let there = |b: &Body| {
                let (px, py) = ((at.0 + b.cx).floor() as i32, (at.1 + b.cy).floor() as i32);
                (-BITE..=BITE).any(|dy| (-BITE..=BITE).any(|dx| b.solid(px + dx, py + dy)))
            };
            if self.bodies[slot].as_ref().is_some_and(|b| b.rb == rb && there(b)) {
                return Some(*hold);
            }
        }
        self.hold_at(x, y, a)
    }
}

impl Stuck {
    /// One tick of falling, until it lies on something.
    fn fall(&mut self, w: &World) {
        let Hold::Air { vx, vy, spin } = &mut self.hold else { return };
        *vy = (*vy + GRAVITY * w.floor.gravity() * DT).min(300.0);
        if w.grid.kind(self.x as i32, self.y as i32) == Kind::Liquid {
            (*vx, *vy, *spin) = (*vx * 0.9, vy.min(40.0), *spin * 0.9);
        }
        let (dx, dy) = (*vx * DT, *vy * DT);
        self.a += *spin;
        let n = dx.abs().max(dy.abs()).ceil().max(1.0);
        for _ in 0..n as i32 {
            let (x, y) = (self.x + dx / n, self.y + dy / n);
            let open = |x: f32, y: f32| matches!(w.grid.kind(x.floor() as i32, y.floor() as i32), Kind::Empty | Kind::Gas | Kind::Liquid);
            if open(x, y) {
                (self.x, self.y) = (x, y);
            } else if open(self.x, y) {
                // Off a wall, and on down.
                self.y = y;
                *vx = 0.0;
            } else {
                // It comes to lie flat.
                self.a = if self.a.cos() < 0.0 { std::f32::consts::PI } else { 0.0 };
                if let Some(h) = w.hold_at(self.x, self.y, self.a) {
                    self.hold = h;
                }
                return;
            }
        }
    }
}

impl Run {
    /// Leaves an arrow where it struck, if anything there can hold it.
    pub(crate) fn leave_arrow(&mut self, x: f32, y: f32, a: f32) {
        let Some(hold) = self.world.hold_at(x, y, a) else { return };
        let all = &mut self.tricks.stuck;
        if all.len() >= MOST {
            all.remove(0);
        }
        all.push(Stuck { x, y, a, t: 0, hold });
    }

    /// Takes the arrows along with what they are in.
    pub(crate) fn mind_arrows(&mut self) {
        let w = &mut self.world;
        for s in &mut self.tricks.stuck {
            s.t += 1;
            if matches!(s.hold, Hold::Air { .. }) {
                s.fall(w);
                continue;
            }
            (s.x, s.y, s.a) = w.follow(&s.hold, (s.x, s.y, s.a));
            s.hold = w.still_holds(&s.hold, (s.x, s.y, s.a)).unwrap_or_else(|| {
                let r = w.grid.rand();
                s.t = s.t.min(LAST - DROPPED);
                Hold::Air { vx: (r & 31) as f32 - 15.5, vy: -20.0, spin: ((r >> 5 & 31) as f32 - 15.5) * 0.012 }
            });
        }
        self.tricks.stuck.retain(|s| s.t < LAST);
    }
}
