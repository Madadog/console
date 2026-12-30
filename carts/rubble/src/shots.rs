//! Things in flight that are not rubble.

use crate::cells::*;
use crate::sim::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShotKind {
    /// The sword's flying cut.
    Crescent,
    /// An imp's fire.
    Fire,
    /// A player's arrow, thrown spear and staff bolt.
    Arrow,
    Lance,
    Bolt(Element),
    /// An arrow that passed through a flame.
    FireArrow,
    /// A small cut off a forked blade, the spear on its way back, a tool in
    /// the air, and a drill at work.
    Sliver,
    Recall,
    Flask(Tool),
    Borer,
    /// The ghost of a thrown ball, or of a block.
    Shade,
    /// A foe's arrow, web, shard of ice, homing orb and spit.
    Dart,
    Web,
    Shard,
    Orb,
    Spit,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub kind: ShotKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: i32,
    /// The blow it belongs to, so that it hits each foe once.
    pub id: u32,
    /// Shot by a foe, at the player.
    pub foe: bool,
    pub dmg: f32,
    /// The seat of whoever let it fly, if no foe did.
    pub by: usize,
}

impl Run {
    pub(crate) fn fly(&mut self) {
        let shots = std::mem::take(&mut self.shots);
        for mut s in shots {
            if s.foe && self.lags() {
                self.shots.push(s);
                continue;
            }
            if s.foe {
                self.face_near(s.x, s.y);
            } else {
                self.face_seat(s.by);
            }
            s.life -= 1;
            let mut gone = s.life <= 0;
            if s.foe {
                gone |= self.fly_foe(&mut s);
            } else {
                let n = 4;
                for part in 0..n {
                    s.x += s.vx * DT / n as f32;
                    s.y += s.vy * DT / n as f32;
                    gone |= self.fly_ours(&mut s, part == 0, DT / n as f32);
                    if gone {
                        break;
                    }
                }
            }
            if !gone {
                self.shots.push(s);
            }
        }
    }

    /// Moves the flying cut's edge through the world. Returns whether it ends.
    /// It reaches `half` to either side, and each foe leaves `keep` of it.
    pub(crate) fn crescent(&mut self, s: &mut Shot, half: i32, keep: f32) -> bool {
        let v = s.vx.hypot(s.vy).max(1.0);
        let (c, si) = (s.vx / v, s.vy / v);
        let power = self.p.power();
        let mut blocked = false;
        for k in -half..=half {
            // Bowed back towards the tips.
            let (k, back) = (k as f32, (k * k) as f32 * 0.06);
            let (x, y) = ((s.x - si * k - c * back).floor() as i32, (s.y + c * k - si * back).floor() as i32);
            let m = self.world.grid.mat(x, y);
            self.world.cut_at(x, y);
            if k.abs() < 1.5 {
                if let Some(b) = self.world.grid.body(x, y) {
                    if self.world.bodies[b as usize].as_ref().is_some_and(|b| b.thrown < 80) {
                        self.world.shove(b as usize, x as f32, y as f32, c * 120.0, si * 120.0 - 40.0);
                        self.world.bodies[b as usize].as_mut().unwrap().thrown = 90;
                    }
                }
                self.world.break_at(x, y, power, c * 50.0, si * 50.0);
                blocked |= info(m).kind == Kind::Solid && info(m).hard > power && !is_platform(m);
            } else if is_platform(m) {
                self.world.break_at(x, y, 1, c * 50.0, si * 50.0);
            }
        }
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let size = self.mobs[i].a.w.max(self.mobs[i].a.h) as f32 / 2.0;
            if !self.mobs[i].was_hit(s.id) && (mx - s.x).hypot(my - s.y) < size + half as f32 * 0.8 {
                self.mobs[i].note_hit(s.id);
                let dmg = s.dmg;
                self.strike(i, dmg, c * 100.0 * dmg.min(1.4), -70.0 * dmg.min(1.0), true);
                s.dmg *= keep;
                if s.dmg < 0.2 {
                    return true;
                }
            }
        }
        blocked
    }
}
