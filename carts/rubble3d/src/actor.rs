//! Whoever walks about: an upright box among cells. It steps up what is low by
//! itself, so nobody is caught on single cells, sand or crumbs.

use crate::bodies::*;
use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

/// What one steps up onto without a jump.
pub const STEP: f32 = 4.0;

#[derive(Clone, Copy, Debug)]
pub struct Actor {
    /// Where the feet are.
    pub p: V3,
    pub v: V3,
    pub r: f32,
    pub h: f32,
    pub ground: bool,
    /// Which way out of the wall it ran into this tick.
    pub bumped: Option<V3>,
    /// How fast it hit the ground this tick.
    pub landed: f32,
    /// How far the feet went up by themselves, which the eye follows slowly.
    pub lift: f32,
    /// What of it is under a liquid, 0 to 1, and which.
    pub wet: f32,
    pub liquid: Mat,
    pub flies: bool,
    /// Ticks for which it has been inside something.
    pub stuck: u32,
}

/// The world as one actor meets it: with only the bodies that are near and
/// large enough to be in the way.
pub struct Near<'a> {
    pub w: &'a Cells,
    pub b: Vec<&'a Body>,
}

impl<'a> Near<'a> {
    pub fn new(w: &'a Cells, bodies: &'a [Body], p: V3, r: f32) -> Near<'a> {
        // What flies about knocks one over; it isn't walked on.
        // Nor is anybody in the way who lies there.
        let slow = |b: &&Body| !b.held && !b.slight() && b.ink.is_none() && b.vel.len2() < 1600.0 && b.near(p, r);
        Near { w, b: bodies.iter().filter(slow).collect() }
    }
    fn free(&self, p: V3, r: f32, h: f32) -> bool {
        let e = 0.01;
        if !self.w.free(p + v3(e - r, e, e - r), p + v3(r - e, h - e, r - e)) {
            return false;
        }
        for b in &self.b {
            let mid = p + V3::UP * (h * 0.5);
            if (b.pos - mid).len() > b.radius + r + h * 0.5 {
                continue;
            }
            for y in 0..5 {
                for (x, z) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0), (0.0, 0.0)] {
                    if b.has(p + v3(x * r, 0.2 + y as f32 * (h - 0.4) * 0.25, z * r)) {
                        return false;
                    }
                }
            }
        }
        true
    }
}

impl Actor {
    pub fn new(p: V3, r: f32, h: f32) -> Actor {
        Actor { p, v: V3::ZERO, r, h, ground: false, bumped: None, landed: 0.0, lift: 0.0, wet: 0.0, liquid: AIR, flies: false, stuck: 0 }
    }
    pub fn mid(&self) -> V3 {
        self.p + V3::UP * (self.h * 0.5)
    }
    pub fn lo(&self) -> V3 {
        self.p - v3(self.r, 0.0, self.r)
    }
    pub fn hi(&self) -> V3 {
        self.p + v3(self.r, self.h, self.r)
    }
    pub fn fits(&self, s: &Near, p: V3) -> bool {
        s.free(p, self.r, self.h)
    }
    /// How far a point is from it, 0 inside.
    pub fn off(&self, p: V3) -> f32 {
        let d = |v: f32, a: f32, b: f32| (a - v).max(v - b).max(0.0);
        let (lo, hi) = (self.lo(), self.hi());
        v3(d(p.x, lo.x, hi.x), d(p.y, lo.y, hi.y), d(p.z, lo.z, hi.z)).len()
    }
    /// Where a ray goes into it.
    pub fn ray(&self, p: V3, d: V3, wide: f32) -> Option<f32> {
        let (lo, hi) = ((self.lo() - v3(wide, wide, wide)).arr(), (self.hi() + v3(wide, wide, wide)).arr());
        let (p, d) = (p.arr(), d.arr());
        let (mut a, mut b) = (0.0f32, f32::MAX);
        for k in 0..3 {
            if d[k].abs() < 1e-6 {
                if p[k] < lo[k] || p[k] > hi[k] {
                    return None;
                }
                continue;
            }
            let (s, t) = ((lo[k] - p[k]) / d[k], (hi[k] - p[k]) / d[k]);
            a = a.max(s.min(t));
            b = b.min(s.max(t));
        }
        (a <= b).then_some(a)
    }

    /// Moves for a tick by `v`, which falls by `gravity`.
    pub fn go(&mut self, s: &Near, gravity: f32, dt: f32) {
        self.bumped = None;
        self.landed = 0.0;
        self.lift = 0.0;
        self.dip(s);
        self.v.y -= gravity * dt;
        if !self.fits(s, self.p) && !self.wriggle(s) {
            self.v = V3::ZERO;
            return;
        }
        let was = self.ground;
        let d = self.v * dt;
        let n = (d.len().ceil() as i32).clamp(1, 12);
        let part = d * (1.0 / n as f32);
        for _ in 0..n {
            for (k, by) in [v3(part.x, 0.0, 0.0), v3(0.0, 0.0, part.z)].into_iter().enumerate() {
                if by.len2() == 0.0 {
                    continue;
                }
                let to = self.p + by;
                if self.fits(s, to) {
                    self.p = to;
                    continue;
                }
                // Up a step, from the ground or as one is about to land on it.
                let most = if was || self.v.y.abs() < 25.0 { STEP } else { 2.0 };
                let mut up = 1.0;
                let mut went = false;
                while up <= most {
                    let y = (self.p.y + up).floor() + 0.001;
                    if self.fits(s, v3(to.x, y, to.z)) && self.fits(s, v3(self.p.x, y, self.p.z)) {
                        self.lift += y - self.p.y;
                        self.p = v3(to.x, y, to.z);
                        self.v.y = self.v.y.max(0.0);
                        went = true;
                        break;
                    }
                    up += 1.0;
                }
                // Only a corner caught: round it.
                let aside = if k == 0 { v3(0.0, 0.0, 1.0) } else { v3(1.0, 0.0, 0.0) };
                for d in [0.6, -0.6, 1.2, -1.2, 1.8, -1.8] {
                    if went {
                        break;
                    }
                    if self.fits(s, to + aside * d) {
                        let to = self.p + aside * (d.signum() * by.len().min(d.abs()));
                        if self.fits(s, to) {
                            self.p = to;
                            went = true;
                        }
                    }
                }
                if !went {
                    let out = -by.unit();
                    self.bumped = Some(self.bumped.map_or(out, |b| (b + out).unit()));
                    if k == 0 { self.v.x = 0.0 } else { self.v.z = 0.0 }
                }
            }
            if part.y != 0.0 {
                let to = self.p + v3(0.0, part.y, 0.0);
                if self.fits(s, to) {
                    self.p = to;
                } else if part.y < 0.0 {
                    let y = self.p.y.floor() + 0.001;
                    if y < self.p.y && self.fits(s, v3(self.p.x, y, self.p.z)) {
                        self.p.y = y;
                    }
                    self.landed = self.landed.max(-self.v.y);
                    self.v.y = 0.0;
                } else {
                    self.v.y = 0.0;
                }
            }
        }
        self.ground = false;
        if self.v.y <= 0.0 && !self.flies {
            if !self.fits(s, self.p - V3::UP * 0.12) {
                self.ground = true;
            } else if was && self.landed == 0.0 {
                // Down a step, without leaving the ground.
                for k in 1..=STEP as i32 {
                    let y = self.p.y.floor() + 1.001 - k as f32;
                    if y >= self.p.y {
                        continue;
                    }
                    if !self.fits(s, v3(self.p.x, y, self.p.z)) {
                        break;
                    }
                    if !self.fits(s, v3(self.p.x, y - 0.12, self.p.z)) {
                        self.lift += y - self.p.y;
                        self.p.y = y;
                        self.v.y = 0.0;
                        self.ground = true;
                        break;
                    }
                }
            }
        }
    }

    fn dip(&mut self, s: &Near) {
        let mut n = 0.0;
        self.liquid = AIR;
        for k in 0..5 {
            let m = s.w.get(cell(self.p + V3::UP * (self.h * (k as f32 + 0.3) / 5.0)));
            if is(m, F_LIQUID) {
                n += 0.2;
                if self.liquid != LAVA {
                    self.liquid = m;
                }
            }
        }
        self.wet = n;
    }

    /// Out of what fell on it or grew round it. False if it can't.
    fn wriggle(&mut self, s: &Near) -> bool {
        self.stuck += 1;
        for d in 1..=(2 + self.stuck as i32 / 2).min(16) {
            for by in [V3::UP, v3(1.0, 0.0, 0.0), v3(-1.0, 0.0, 0.0), v3(0.0, 0.0, 1.0), v3(0.0, 0.0, -1.0)] {
                let to = self.p + by * d as f32;
                if self.fits(s, to) {
                    if by.y > 0.0 {
                        self.lift += d as f32;
                    }
                    self.p = to;
                    self.stuck = 0;
                    return true;
                }
            }
        }
        false
    }
}
