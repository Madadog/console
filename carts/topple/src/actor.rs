//! Whoever walks about: an upright post that slides along walls, climbs what is
//! low, and is carried by what it stands on.

use crate::bodies::*;
use crate::maths::*;
use crate::site::*;
use crate::world::*;

/// What one can step up onto without a jump.
pub const STEP_UP: f32 = 0.62;

#[derive(Clone, Copy, Debug)]
pub struct Actor {
    /// Where the feet are.
    pub p: V3,
    /// On its own feet: what carries it comes on top.
    pub v: V3,
    pub r: f32,
    pub h: f32,
    pub ground: bool,
    /// The body it stands on, and how fast that goes.
    pub on: Option<u32>,
    pub carry: V3,
    /// Which way out of the wall it ran into this tick.
    pub bumped: Option<V3>,
    /// How fast it hit the ground this tick.
    pub landed: f32,
    /// How hard what it stands on was stopped this tick.
    pub jolt: f32,
    /// Inside something and can't get out.
    pub stuck: bool,
    /// How much lower the ground is than a tick ago.
    pub fell: f32,
}

const RING: [(f32, f32); 8] = [(1.0, 0.0), (0.0, 1.0), (-1.0, 0.0), (0.0, -1.0), (0.7, 0.7), (-0.7, 0.7), (-0.7, -0.7), (0.7, -0.7)];

/// The site as one actor meets it: with only the bodies that are near.
pub struct Near<'a> {
    pub w: &'a World,
    pub b: Vec<&'a Body>,
}

impl<'a> Near<'a> {
    pub fn new(s: &'a Site, p: V3, r: f32) -> Near<'a> {
        Near { w: &s.world, b: s.bodies.list.iter().filter(|b| (b.pos - p).len2() < (b.radius + r) * (b.radius + r)).collect() }
    }
    pub fn solid(&self, p: V3) -> bool {
        self.w.solid(p) || self.b.iter().any(|b| b.has(p))
    }
    fn whose(&self, p: V3) -> Option<&'a Body> {
        if self.w.solid(p) { None } else { self.b.iter().find(|b| b.has(p)).copied() }
    }
}

impl Actor {
    pub fn new(p: V3, r: f32, h: f32) -> Actor {
        Actor { p, v: V3::ZERO, r, h, ground: false, on: None, carry: V3::ZERO, bumped: None, landed: 0.0, jolt: 0.0, stuck: false, fell: 0.0 }
    }

    pub fn mid(&self) -> V3 {
        self.p + v3(0.0, self.h * 0.5, 0.0)
    }

    /// How fast it really goes.
    pub fn speed(&self) -> V3 {
        self.v + self.carry
    }

    /// Whether there is no room for it with its feet at `p`, from `from` up.
    pub fn blocked(&self, s: &Near, p: V3, from: f32) -> bool {
        let n = if self.r < 0.3 { 4 } else { 8 };
        let gap = if self.h > 2.5 { 0.8 } else { 0.42 };
        let mut y = from;
        loop {
            if RING[..n].iter().any(|(x, z)| s.solid(p + v3(x * self.r, y, z * self.r))) || s.solid(p + v3(0.0, y, 0.0)) {
                return true;
            }
            if y >= self.h {
                return false;
            }
            y = (y + gap).min(self.h);
        }
    }

    /// The highest ground under it, between a step up and `down` below, and
    /// whose it is.
    fn floor(&self, s: &Near, down: f32) -> Option<(f32, Option<(u32, V3)>)> {
        let k = self.r * 0.75;
        let mut best: Option<(f32, V3)> = None;
        for (x, z) in [(0.0, 0.0), (k, 0.0), (-k, 0.0), (0.0, k), (0.0, -k)] {
            let mut y = STEP_UP;
            let low = best.map_or(-down, |b| b.0 - self.p.y);
            // Not up onto what this point is deep inside of: that is a wall.
            if s.solid(self.p + v3(x, y, z)) {
                continue;
            }
            while y > low {
                y -= 0.08;
                let q = self.p + v3(x, y, z);
                if s.solid(q) {
                    // Just where it begins, or the height would jitter.
                    let (mut under, mut over) = (y, y + 0.08);
                    for _ in 0..5 {
                        let half = (under + over) * 0.5;
                        if s.solid(self.p + v3(x, half, z)) { under = half } else { over = half }
                    }
                    best = Some((self.p.y + over, q));
                    break;
                }
            }
        }
        best.map(|(y, q)| (y, s.whose(q).map(|b| (b.id, b.moving(q)))))
    }

    /// Moves for a tick by `v`, which falls by `gravity`.
    pub fn go(&mut self, s: &Near, gravity: f32, dt: f32) {
        self.bumped = None;
        self.landed = 0.0;
        self.jolt = 0.0;
        self.fell = 0.0;
        self.v.y -= gravity * dt;
        if self.ground && self.on.is_some() {
            // What it stands on moves, and it with that.
            let to = self.p + self.carry * dt;
            if !self.blocked(s, to, STEP_UP) {
                self.p = to;
            }
        }
        self.shift(s, dt);
        let falls = self.v.y <= 0.0;
        let was = self.ground;
        let down = if was && falls { STEP_UP } else { (-self.v.y * dt).max(0.0) + 0.05 };
        self.ground = false;
        if falls {
            if let Some((top, whose)) = self.floor(s, down) {
                if top <= self.p.y + 0.1 || !self.blocked(s, v3(self.p.x, top, self.p.z), STEP_UP) {
                    let carry = whose.map_or(V3::ZERO, |w| w.1);
                    if was {
                        let change = carry - self.carry;
                        self.jolt = if self.on.is_some() { change.len() } else { 0.0 };
                        self.fell = self.p.y - top;
                        self.p.y += (top - self.p.y).clamp(-0.3, 0.16);
                    } else {
                        self.landed = (carry.y - self.v.y).max(0.0);
                        self.p.y = top;
                        // Lands with the speed it had, seen from where it lands.
                        self.v -= carry.flat();
                    }
                    self.v.y = 0.0;
                    self.ground = true;
                    self.on = whose.map(|w| w.0);
                    self.carry = carry;
                }
            }
        }
        if !self.ground {
            if was || self.on.is_some() {
                // Off it goes, with what it was carried by.
                self.v += self.carry;
                self.carry = V3::ZERO;
                self.on = None;
            }
            let y = self.p.y + self.v.y * dt;
            if self.v.y > 0.0 && self.blocked(s, v3(self.p.x, y, self.p.z), self.h) {
                self.v.y = 0.0;
            } else {
                self.p.y = y;
            }
        }
        self.stuck = false;
        if self.blocked(s, self.p, STEP_UP) {
            self.squeeze(s);
        }
    }

    /// Out of whatever it is in, the shortest way there is.
    fn squeeze(&mut self, s: &Near) {
        for k in 1..8 {
            let d = k as f32 * 0.16;
            for (x, y, z) in [(0.0, 1.0, 0.0), (1.0, 0.0, 0.0), (-1.0, 0.0, 0.0), (0.0, 0.0, 1.0), (0.0, 0.0, -1.0), (0.7, 0.7, 0.0), (-0.7, 0.7, 0.0), (0.0, 0.7, 0.7), (0.0, 0.7, -0.7), (0.0, -1.0, 0.0)] {
                let to = self.p + v3(x, y, z) * d;
                if !self.blocked(s, to, STEP_UP) {
                    self.p = self.p + (to - self.p).at_most(0.3);
                    return;
                }
            }
        }
        self.stuck = true;
        self.v = V3::ZERO;
    }

    /// Along `x` and `z`, one after the other, so that it slides along walls.
    fn shift(&mut self, s: &Near, dt: f32) {
        let d = self.v * dt;
        let n = (d.flat().len() / 0.2).ceil().max(1.0);
        let from = if self.ground { STEP_UP } else { 0.12 };
        for _ in 0..n as i32 {
            for (dx, dz) in [(d.x / n, 0.0), (0.0, d.z / n)] {
                if dx == 0.0 && dz == 0.0 {
                    continue;
                }
                let to = self.p + v3(dx, 0.0, dz);
                if !self.blocked(s, to, from) || self.blocked(s, self.p, from) && !s.solid(to + v3(0.0, self.h * 0.6, 0.0)) {
                    self.p = to;
                    continue;
                }
                // Wedges and other slants: along them.
                let side = v3(dz, 0.0, dx);
                let mut slid = false;
                for k in [1.0, -1.0] {
                    let to = self.p + v3(dx, 0.0, dz) * 0.5 + side * (k * 0.6);
                    if !self.blocked(s, to, from) && !self.blocked(s, to + v3(dx, 0.0, dz) * 2.0, from) {
                        self.p = to;
                        slid = true;
                        break;
                    }
                }
                if slid {
                    continue;
                }
                self.bumped = Some(v3(-dx, 0.0, -dz).unit());
                if dx != 0.0 { self.v.x *= 0.2 } else { self.v.z *= 0.2 }
            }
        }
    }

    /// Flies, bumping into things.
    pub fn fly(&mut self, s: &Near, want: V3, grip: f32, dt: f32) {
        self.v = self.v.mix(want, grip);
        self.bumped = None;
        self.ground = false;
        self.shift(s, dt);
        let y = self.p.y + self.v.y * dt;
        if self.blocked(s, v3(self.p.x, y, self.p.z), 0.0) {
            self.v.y *= -0.4;
        } else {
            self.p.y = y;
        }
    }
}
