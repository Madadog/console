//! What some layers do by themselves: tides that come and go, and tremors.

use crate::cells::*;
use crate::dens::Twist;
use crate::gen::FLOORS;
use crate::maths::*;
use crate::run::*;
use crate::stuff::*;

/// A tide: calm until the first of these ticks, then warned of, rising, high,
/// falling, and gone at the last.
const TIDE: [u32; 5] = [420, 500, 860, 1120, 1480];
/// How high it gets, and how far from where the player was as it began.
const HIGH: u32 = 6;
const WIDE: i32 = 150;
/// Ticks between tremors, and how long one lasts.
const CALM: u32 = 1000;
const TREMOR: u32 = 80;

impl Run {
    pub fn twist(&mut self) {
        if self.phase != Phase::Play {
            return;
        }
        match self.layer.twist {
            Twist::Flood => self.tides(),
            Twist::Quake => self.tremors(),
            _ => {}
        }
    }

    fn tides(&mut self) {
        let t = self.tick % TIDE[4];
        if t == TIDE[0] {
            let me = cell(self.me.p);
            let f = if self.me.p.y > FLOORS[1] as f32 - 24.0 { FLOORS[1] } else { FLOORS[0] };
            self.tide = Some([me[0], f, me[2]]);
            self.cue(Cue::Say("THE WATER IS RISING"));
        }
        let Some([cx, f, cz]) = self.tide else { return };
        // A sheet at a time, and of that a few rows in each tick.
        let part = |from: u32, to: u32| {
            let each = (to - from) / HIGH;
            let k = t - from;
            let lines = 2 * WIDE;
            (k / each, cz - WIDE + (k % each) as i32 * lines / each as i32, lines / each as i32 + 1)
        };
        let xs = (cx - WIDE).max(1)..(cx + WIDE).min(NX as i32 - 1);
        let zs = |z: i32, n: i32| z.max(1)..(z + n).min(NZ as i32 - 1);
        let w = &mut self.site.w;
        if (TIDE[1]..TIDE[2]).contains(&t) {
            let (k, z, n) = part(TIDE[1], TIDE[2]);
            for z in zs(z, n) {
                for x in xs.clone() {
                    let i = index([x, f + k as i32, z]);
                    // Only where it has something to stand on.
                    if matches!(w.mat[i], AIR | FIRE | EMBER) && w.mat[i - NX * NZ] != AIR {
                        w.put(i, WATER, 0);
                    }
                }
            }
        } else if (TIDE[3]..TIDE[4]).contains(&t) {
            let (k, z, n) = part(TIDE[3], TIDE[4]);
            if k >= HIGH {
                return;
            }
            // Pools stay full: only what stands above the floor goes.
            for z in zs(z, n) {
                for x in xs.clone() {
                    for y in 0..=k as i32 / 2 {
                        let i = index([x, f + HIGH as i32 - 1 - k as i32 + y, z]);
                        if w.mat[i] == WATER {
                            w.put(i, AIR, 0);
                        }
                    }
                }
            }
        }
    }

    fn tremors(&mut self) {
        let t = self.tick % CALM;
        if t < CALM - TREMOR {
            return;
        }
        self.each(|r| r.shake = r.shake.max(1.6));
        let me = self.me.p;
        if t == CALM - TREMOR {
            if self.tick < CALM {
                self.cue(Cue::Say("THE GROUND SHAKES. MIND THE ROOF"));
            }
            self.cue(Cue::Roar(me, crate::foes::Kind::Engine));
            for k in 0..5 {
                let off = if k == 0 { V3::ZERO } else { v3(self.rng.between(-50.0, 50.0), 0.0, self.rng.between(-50.0, 50.0)) };
                self.fall_at(me + off, 34 + k * 9);
            }
            let near: Vec<V3> = self.foes.iter().filter(|f| f.awake && !f.hidden() && (f.a.p - me).len() < 110.0).map(|f| f.a.p).take(4).collect();
            for (k, p) in near.into_iter().enumerate() {
                self.fall_at(p, 40 + k as u32 * 9);
            }
        }
        if t % 9 == 0 {
            // Everything loose hops.
            for b in &mut self.site.bodies.list {
                if (b.pos - me).len() < 110.0 && !b.held {
                    b.vel += V3::UP * 24.0;
                    b.still = 0;
                    b.met = 30;
                }
            }
        }
    }

    /// Something comes down there, unless it would stop up the way down.
    fn fall_at(&mut self, p: V3, t: u32) {
        if (p - self.layer.exit).flat().len() > 24.0 {
            self.omens.push(Omen { p, t, what: Portent::Fall });
        }
    }
}
