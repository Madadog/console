//! Whoever walks about: an upright post that slides along walls, climbs what is
//! low, and is stood on by nobody.

use crate::bodies::*;
use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

/// What one can step up onto.
pub const STEP_UP: f32 = 2.7;

#[derive(Clone, Copy, Debug)]
pub struct Actor {
    /// Where the feet are.
    pub p: V3,
    pub v: V3,
    pub r: f32,
    pub h: f32,
    pub ground: bool,
    /// Ran into something this tick.
    pub bumped: bool,
    /// How deep in a liquid, 0 to 1, and which.
    pub wet: f32,
    pub liquid: u8,
    /// Inside something firm and can't get out.
    pub stuck: bool,
}

impl Actor {
    pub fn new(p: V3, r: f32, h: f32) -> Actor {
        Actor { p, v: V3::ZERO, r, h, ground: false, bumped: false, wet: 0.0, liquid: AIR, stuck: false }
    }

    pub fn mid(&self) -> V3 {
        self.p + v3(0.0, self.h * 0.5, 0.0)
    }

    /// Whether there is no room for it at `p`, and the body in the way.
    fn blocked(&self, w: &World, b: &Bodies, p: V3, from: f32) -> (bool, Option<u32>) {
        const RING: [(f32, f32); 8] = [(1.0, 0.0), (0.7, 0.7), (0.0, 1.0), (-0.7, 0.7), (-1.0, 0.0), (-0.7, -0.7), (0.0, -1.0), (0.7, -0.7)];
        let near = b.list.iter().any(|o| (o.pos - p).len() < o.radius + self.r + self.h);
        let mut y = from;
        loop {
            for (i, (x, z)) in RING.iter().enumerate() {
                if self.h < 5.0 && i % 2 == 1 {
                    continue;
                }
                let q = p + v3(x * self.r, y, z * self.r);
                if w.firm_at(q) {
                    return (true, None);
                }
                if near {
                    if let Some(o) = b.over(q) {
                        if !o.gripped {
                            return (true, Some(o.id));
                        }
                    }
                }
            }
            if y >= self.h {
                return (false, None);
            }
            y = (y + if self.h > 9.0 { 2.0 } else { 1.3 }).min(self.h);
        }
    }

    /// The highest ground under it, between a step up and `down` below.
    fn floor(&self, w: &World, b: &Bodies, down: f32) -> Option<f32> {
        let k = self.r * 0.6;
        let mut best: Option<f32> = None;
        let near = b.list.iter().any(|o| (o.pos - self.p).len() < o.radius + 6.0);
        for (x, z) in [(0.0, 0.0), (k, 0.0), (-k, 0.0), (0.0, k), (0.0, -k)] {
            let mut y = STEP_UP;
            let low = best.map_or(-down, |b| b - self.p.y);
            while y >= low {
                let q = self.p + v3(x, y, z);
                if w.firm_at(q) || near && b.over(q).is_some_and(|o| !o.gripped) {
                    best = Some(q.y + 0.15);
                    break;
                }
                y -= 0.3;
            }
        }
        best
    }

    /// Moves for a tick. `want` is where it would like to go, per second, and
    /// `grip` how quickly it gets its way.
    pub fn walk(&mut self, w: &World, b: &mut Bodies, want: V3, grip: f32, dt: f32) {
        self.look_wet(w);
        let slow = 1.0 - 0.45 * self.wet;
        let want = want * slow;
        self.v.x += (want.x - self.v.x) * grip;
        self.v.z += (want.z - self.v.z) * grip;
        self.v.y -= GRAVITY * dt * (1.0 - 0.75 * self.wet);
        if self.wet > 0.3 {
            self.v.y *= 0.95;
        }
        self.v.y = self.v.y.clamp(-70.0, 60.0);
        self.bumped = false;
        self.shift(w, b, dt);
        // Up and down.
        let falls = self.v.y <= 0.0;
        let down = if self.ground && falls { STEP_UP } else { (-self.v.y * dt).max(0.0) + 0.1 };
        let was = self.ground;
        self.ground = false;
        if falls {
            if let Some(top) = self.floor(w, b, down) {
                if top >= self.p.y - down {
                    // Up a step only as far as there is room overhead.
                    if top <= self.p.y + 0.4 || !self.blocked(w, b, v3(self.p.x, top, self.p.z), STEP_UP).0 {
                        self.p.y = if was { self.p.y + (top - self.p.y).clamp(-0.7, 0.55) } else { top };
                        self.v.y = 0.0;
                        self.ground = true;
                    }
                }
            }
        }
        if falls && !self.ground && (w.firm_at(self.p) || w.firm_at(self.p + v3(0.0, -0.3, 0.0))) {
            // Wedged between a floor and what is above it: at least no further down.
            self.v.y = 0.0;
            self.ground = true;
        }
        if !self.ground {
            let y = self.p.y + self.v.y * dt;
            if self.v.y > 0.0 && w.firm_at(v3(self.p.x, y + self.h + 0.3, self.p.z)) {
                self.v.y = 0.0;
            } else {
                self.p.y = y;
            }
        }
        // Buried: up and out, if it can.
        self.stuck = false;
        if self.blocked(w, b, self.p, STEP_UP).0 {
            let mid = self.mid();
            let out = w.slope(mid);
            let up = v3(self.p.x, self.p.y + 1.0, self.p.z);
            if !self.blocked(w, b, up, STEP_UP).0 {
                self.p = up;
            } else if out != V3::ZERO {
                // Upwards only if there is somewhere to come out: not on and on
                // through the rock to the top of the world.
                let open = (2..10).any(|k| !self.blocked(w, b, v3(self.p.x, self.p.y + k as f32, self.p.z), STEP_UP).0);
                self.p += if open { out } else { v3(out.x, out.y.min(0.0), out.z) } * 0.35;
                self.stuck = w.firm_at(mid);
            } else {
                self.stuck = true;
            }
        }
    }

    /// Flies, bumping into things.
    pub fn fly(&mut self, w: &World, b: &mut Bodies, want: V3, grip: f32, dt: f32) {
        self.look_wet(w);
        self.v = self.v.mix(want, grip);
        self.bumped = false;
        self.shift(w, b, dt);
        let y = self.p.y + self.v.y * dt;
        let probe = if self.v.y > 0.0 { y + self.h } else { y };
        if w.firm_at(v3(self.p.x, probe, self.p.z)) {
            self.v.y *= -0.4;
        } else {
            self.p.y = y;
        }
        self.ground = false;
        self.stuck = w.firm_at(self.mid());
        if self.stuck {
            self.p += w.slope(self.mid()) * 0.5 + v3(0.0, 0.1, 0.0);
        }
    }

    /// Along `x` and `z`, one after the other, so that it slides along walls.
    fn shift(&mut self, w: &World, b: &mut Bodies, dt: f32) {
        let d = self.v * dt;
        let n = (d.flat().len() / 0.8).ceil().max(1.0);
        let from = if self.ground { STEP_UP } else { 0.6 };
        for _ in 0..n as i32 {
            let at = self.p;
            for (dx, dz) in [(d.x / n, 0.0), (0.0, d.z / n)] {
                if dx == 0.0 && dz == 0.0 {
                    continue;
                }
                let to = self.p + v3(dx, 0.0, dz);
                match self.blocked(w, b, to, from) {
                    (false, _) => self.p = to,
                    (true, body) => {
                        // Out of a tight place any way is good that isn't worse.
                        if self.blocked(w, b, self.p, from).0 && !w.firm_at(to + v3(0.0, self.h * 0.6, 0.0)) {
                            self.p = to;
                            continue;
                        }
                        self.bumped = true;
                        if let Some(o) = body.and_then(|id| b.get(id)) {
                            let way = v3(dx, 0.0, dz).unit();
                            let k = (260.0 / o.mass).min(1.0) * o.mass * 0.7;
                            if o.vel.dot(way) < self.v.flat().len() * 0.6 {
                                o.push(self.p + v3(0.0, self.h * 0.4, 0.0) + way * self.r, way * k);
                            }
                        }
                        if dx != 0.0 { self.v.x *= 0.3 } else { self.v.z *= 0.3 }
                    }
                }
            }
            // Caught between two bumps of a wall: along it, whichever side goes.
            if self.p == at && self.bumped {
                let (x, z) = (d.x / n, d.z / n);
                for k in [0.8, -0.8, 1.6, -1.6] {
                    let to = at + v3(x - z * k, 0.0, z + x * k);
                    if !self.blocked(w, b, to, from).0 {
                        self.p = to;
                        self.v.x = d.x / dt * 0.8;
                        self.v.z = d.z / dt * 0.8;
                        break;
                    }
                }
            }
        }
    }

    fn look_wet(&mut self, w: &World) {
        let mut n = 0.0;
        self.liquid = AIR;
        for k in [0.1, 0.4, 0.75] {
            let m = w.at(self.p + v3(0.0, self.h * k + 0.4, 0.0));
            if liquid(m) {
                n += 1.0 / 3.0;
                self.liquid = m;
            }
        }
        self.wet = n;
    }

    /// Whether it touches something of this kind.
    pub fn touches(&self, w: &World, m: u8) -> bool {
        [0.1, 0.5, 0.9].iter().any(|k| w.at(self.p + v3(0.0, self.h * k, 0.0)) == m)
            || [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)].iter().any(|(x, z)| w.at(self.p + v3(x * self.r, -0.6, z * self.r)) == m)
    }
}
