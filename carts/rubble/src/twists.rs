//! What some floors do by themselves: tides that come and go, and tremors.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;

/// A tide: calm until the first of these ticks, then warned of, rising, high,
/// falling, and gone at the last.
const TIDE: [i32; 5] = [420, 500, 860, 1120, 1500];
/// How high it gets, and cells let in and out per tick.
const HIGH: i32 = 24;
const FLOW: (i32, i32) = (16, 22);
/// Ticks between tremors, and how long one lasts.
const CALM: i32 = 1000;
const TREMOR: i32 = 80;

impl Run {
    pub(crate) fn weather(&mut self) {
        self.tricks.clock += 1;
        match self.route.twist {
            Twist::Flood => self.tide(),
            Twist::Quake => self.tremor(),
            _ => {}
        }
    }

    /// The floor under the player's feet, as a row of the world.
    fn ground_row(&self) -> i32 {
        floor_of(self.p.a.y + self.p.a.h as f32 - 2.0) as i32
    }

    fn tide(&mut self) {
        let t = self.tricks.clock % TIDE[4];
        if t == TIDE[0] {
            self.cues.push(Cue::Say("THE WATER IS RISING"));
        }
        let (px, base) = (self.p.a.mid().0 as i32, self.ground_row());
        let g = &mut self.world.grid;
        if (TIDE[1]..TIDE[2]).contains(&t) {
            // It wells up through the floor, wherever that is open.
            for _ in 0..FLOW.0 {
                let r = g.rand();
                let x = px - 220 + (r % 441) as i32;
                let top = base - 1 - HIGH * (t - TIDE[1]) / (TIDE[2] - TIDE[1]);
                for y in (top..base).rev() {
                    match g.kind(x, y) {
                        Kind::Solid if !is_platform(g.mat(x, y)) => break,
                        Kind::Empty | Kind::Gas => {
                            if g.inside(x, y) {
                                g.set(x, y, cell(WATER, (r >> 12 & 15) as u8));
                                self.tricks.poured += 1;
                            }
                            break;
                        }
                        _ => {}
                    }
                }
            }
        } else if (TIDE[3]..TIDE[4]).contains(&t) {
            for _ in 0..FLOW.1 {
                let x = px - 260 + (g.rand() % 521) as i32;
                if self.tricks.poured <= 0 {
                    break;
                }
                // Only what stands above the floor: pools stay full.
                if let Some(y) = (base - HIGH - 6..base).find(|&y| g.mat(x, y) == WATER) {
                    g.set(x, y, 0);
                    self.tricks.poured -= 1;
                }
            }
        }
    }

    fn tremor(&mut self) {
        let t = self.tricks.clock % CALM;
        let at = CALM - TREMOR;
        let (px, py) = self.p.a.mid();
        if t == at {
            self.cues.push(Cue::Warn(px, py));
            if self.tricks.clock < CALM {
                self.cues.push(Cue::Say("THE GROUND SHAKES. MIND THE ROOF"));
            }
            // Bits over everyone who is near, and more around the player.
            // Fewer where a lot has come down already.
            let gap = self.rng.range(30, 44) as f32;
            let lying = self.world.bodies.iter().flatten().filter(|b| b.prop.is_none() && !b.tied && !b.limb.soft() && (b.pose.x - px).abs() < 150.0 && (b.pose.y - py).abs() < 100.0).count();
            self.quake_roof((6 - lying as i32 / 5).clamp(1, 5), gap, 34);
            let near: Vec<(f32, f32)> = self.mobs.iter().map(|m| m.a.mid()).filter(|m| (m.0 - px).abs() < 200.0 && (m.1 - py).abs() < 90.0).take(4).collect();
            for (k, (x, y)) in near.into_iter().enumerate() {
                if let Some(c) = self.ceiling(x, y - 8.0, 190) {
                    self.hunt.omens.push((Omen::Fall, x, c as f32 + 1.0, 40 + k as i32 * 9));
                }
            }
            // Never into a shaft: what plugs one is in everybody's way.
            let shaft = |x: f32| (SHAFT.0 - 12..SHAFT.1 + 12).contains(&(x as i32).rem_euclid(ROOM_W));
            let world = &self.world;
            self.hunt.omens.retain(|o| o.0 != Omen::Fall || !shaft(o.1) && !world.floors().any(|f| f.is_way(o.1 as i32, o.2 as i32, 16)));
        }
        if t >= at && t % 9 == 0 {
            let x = px + (self.rng.range(-150, 150)) as f32;
            self.fx.push(Fx::Thud(x, py + 10.0, 150.0));
            // Dust off the ceiling, and everything loose hops.
            if let Some(c) = self.ceiling(x, py - 8.0, 190) {
                self.world.spray(x, c as f32 + 2.0, GRAVEL, 3, 30.0);
            }
            for s in 0..self.world.bodies.len() {
                let Some(b) = &self.world.bodies[s] else { continue };
                let (bx, by) = (b.pose.x, b.pose.y);
                if (bx - px).abs() < 180.0 && (by - py).abs() < 110.0 {
                    let side = self.rng.range(-26, 26) as f32;
                    self.world.shove(s, bx + side * 0.1, by, side, -48.0);
                }
            }
        }
    }
}
