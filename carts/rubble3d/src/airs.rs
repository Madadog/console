//! What the sky does to a land: rain puts out fires, and in a storm lightning
//! strikes whatever sticks out.

use crate::cells::*;
use crate::foes::Blow;
use crate::maths::*;
use crate::run::*;
use crate::sky::{self, *};
use crate::stuff::*;

/// Ticks from the first sparks to the bolt.
pub const CHARGING: u32 = 56;
/// How far from it one is hit.
const SCORCH: f32 = 13.0;
/// How far from the player it strikes at most.
const AIM: f32 = 120.0;

impl Run {
    /// Whether nothing is over a place but the sky.
    pub fn exposed(&self, p: V3) -> bool {
        self.above() && self.site.w.cast(p, V3::UP, (NY as f32 - 1.5 - p.y).max(0.1)).is_none()
    }

    pub(crate) fn airs(&mut self) {
        if !self.above() {
            return;
        }
        self.air = weather(self.seed, self.hero.time);
        let wet = self.air.rain();
        if wet > 0.1 {
            let n = self.site.w.gas.len();
            for _ in 0..(n / 30 + 2).min(12) {
                if n == 0 || !self.rng.chance(wet) {
                    break;
                }
                let i = self.site.w.gas[self.rng.int(0, n as i32) as usize] as usize;
                if self.site.w.mat[i] == FIRE && self.exposed(middle(place(i)) + V3::UP) {
                    self.site.w.put(i, if self.rng.chance(0.3) { STEAM } else { AIR }, 30);
                }
            }
            if self.tick % 12 == 0 {
                self.each_up(|r| {
                    if r.arm.burn > 0 && r.exposed(r.head() + V3::UP * 3.0) {
                        r.arm.burn = r.arm.burn.saturating_sub(24);
                    }
                });
                for i in 0..self.foes.len() {
                    if self.foes[i].burn > 0 && self.exposed(self.foes[i].a.p + V3::UP * (self.foes[i].a.h + 1.0)) {
                        self.foes[i].burn = self.foes[i].burn.saturating_sub(24);
                    }
                }
            }
        }
        if self.air.kind == Spell::Storm {
            self.brew();
        }
    }

    /// Now and then the storm picks the highest thing around.
    fn brew(&mut self) {
        let k = self.air.strength;
        if k < 0.45 || self.tick % 60 != 0 || self.omens.iter().any(|o| o.what == Portent::Bolt) || !self.rng.chance(k * 0.17) {
            return;
        }
        let at = self.me.p + v3(self.rng.between(-AIM, AIM), 0.0, self.rng.between(-AIM, AIM));
        let mut best: Option<V3> = None;
        let mut try_at = |p: V3| {
            if best.is_none_or(|b| p.y > b.y) {
                best = Some(p);
            }
        };
        for _ in 0..14 {
            let p = at + self.rng.ball().flat() * 24.0;
            if p.x < 2.0 || p.z < 2.0 || p.x > NX as f32 - 2.0 || p.z > NZ as f32 - 2.0 {
                continue;
            }
            if let Some(h) = self.site.w.cast(v3(p.x, NY as f32 - 2.0, p.z), -V3::UP, NY as f32) {
                try_at(v3(p.x, NY as f32 - 2.0 - h.t, p.z));
            }
        }
        // On open ground that may well be somebody's head.
        for p in self.foes.iter().map(|f| f.a.p + V3::UP * f.a.h).chain(self.bodies_up().map(|a| a.p + V3::UP * a.h)) {
            if (p - at).flat().len() < 24.0 && self.exposed(p + V3::UP) {
                try_at(p);
            }
        }
        if let Some(p) = best {
            self.omens.push(Omen { p, t: CHARGING, what: Portent::Bolt });
            self.cue(Cue::Hiss(p));
        }
    }

    /// It comes down: it cracks and lights what it hits.
    pub(crate) fn thunderbolt(&mut self, p: V3) {
        self.cue(Cue::Bolt(p));
        self.site.dig(p, 4.5, 3);
        self.site.w.splash(p, 4.0, FIRE, 160);
        for i in 0..self.foes.len() {
            let off = self.foes[i].a.off(p);
            if off < SCORCH {
                let d = (self.foes[i].a.mid() - p).flat().unit() * 90.0 + V3::UP * 60.0;
                self.strike(i, 34.0 * brunt(self.strong), d, Blow::Spark);
            }
        }
        self.each(|r| {
            if r.me.off(p) < SCORCH && r.hurt(12.0 * sting(r.strong), Some(p), "LIGHTNING") {
                r.me.v += (r.me.mid() - p).flat().unit() * 90.0 + V3::UP * 50.0;
            }
            r.shake += (1.0 - (p - r.me.p).len() / 200.0).max(0.0) * 3.0;
        });
    }

    /// Whether it is night, up here.
    pub fn dark(&self) -> bool {
        self.above() && sky::is_night(self.hero.time)
    }

    /// How hard the wind blows, and which way.
    pub fn wind(&self) -> V3 {
        v3(self.air.wind * 60.0, 0.0, self.air.wind.abs() * 14.0)
    }
}
