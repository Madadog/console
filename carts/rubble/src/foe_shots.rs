//! What foes shoot, throw and spit.

use crate::cells::*;
use crate::sim::*;

// What a foe's shot carries, in its `id`.
/// On fire: an arrow that flew through flames, or a molten foe's.
pub const HOT: u32 = 1;
/// Stuck in something, and harmless.
pub const STUCK: u32 = 2;
/// Spit that is lava, not acid.
pub const SLAG: u32 = 4;
pub const COLD: u32 = 8;
/// Batted back by the player: it hurts foes now.
pub const BACK: u32 = 16;
/// Out of a trap: it hurts whoever it meets.
pub const WILD: u32 = 32;

/// How fast each kind falls.
pub fn shot_pull(k: ShotKind) -> f32 {
    match k {
        ShotKind::Fire => 220.0,
        ShotKind::Dart => 70.0,
        ShotKind::Web => 200.0,
        ShotKind::Spit => 320.0,
        _ => 0.0,
    }
}

impl Run {
    /// Moves a foe's shot by a tick. Returns whether it is gone.
    pub(crate) fn fly_foe(&mut self, s: &mut Shot) -> bool {
        if s.id & STUCK != 0 {
            // It is gone when what it stuck in goes, or comes loose.
            return !matches!(self.world.grid.kind(s.x as i32, s.y as i32), Kind::Solid | Kind::Powder);
        }
        if s.kind == ShotKind::Orb && s.id & BACK == 0 {
            // Homes in, slowly.
            let (px, py) = self.quarry();
            let (dx, dy) = (px - s.x, py - s.y);
            let d = dx.hypot(dy).max(1.0);
            s.vx += (dx / d * 95.0 - s.vx) * 0.035;
            s.vy += (dy / d * 95.0 - s.vy) * 0.035;
        }
        const N: i32 = 4;
        for _ in 0..N {
            let (ox, oy) = (s.x, s.y);
            s.vy += shot_pull(s.kind) * DT / N as f32;
            s.x += s.vx * DT / N as f32;
            s.y += s.vy * DT / N as f32;
            if s.id & (BACK | WILD) != 0 {
                let hit = self.mobs.iter().position(|m| {
                    let a = &m.a;
                    m.hp > 0.0 && !m.ghost() && !m.hidden() && s.x > a.x - 2.0 && s.y > a.y - 2.0 && s.x < a.x + a.w as f32 + 2.0 && s.y < a.y + a.h as f32 + 2.0
                });
                if let Some(i) = hit {
                    let k = if s.id & BACK != 0 { 2.0 } else { 1.4 };
                    self.wound_by(i, s.dmg * k, s.vx.signum() * 90.0, -50.0, Blow::Blade);
                    return true;
                }
            }
            let (px, py) = self.p.a.mid();
            if s.id & BACK == 0 && (s.x - px).abs() < 6.0 && (s.y - py).abs() < 8.5 && self.p.safe == 0 {
                self.hit_player(s);
                return true;
            }
            let (cx, cy) = (s.x.floor() as i32, s.y.floor() as i32);
            let m = self.world.grid.mat(cx, cy);
            match info(m).kind {
                Kind::Empty => continue,
                Kind::Gas => {
                    if m == FIRE && s.kind == ShotKind::Dart {
                        s.id |= HOT;
                    }
                    continue;
                }
                Kind::Solid if is_platform(m) => {
                    let hot = s.kind == ShotKind::Fire || s.id & HOT != 0;
                    if !(hot && info(m).burn > 0) && !(s.kind == ShotKind::Dart && m == WEB) {
                        continue;
                    }
                }
                Kind::Liquid if m != WATER || s.kind == ShotKind::Dart => {
                    if s.kind == ShotKind::Dart {
                        (s.vx, s.vy) = (s.vx * 0.9, s.vy * 0.9);
                        s.id |= if m == LAVA { HOT } else { 0 };
                        s.id &= if m == WATER { !HOT } else { u32::MAX };
                        continue;
                    }
                }
                _ => {}
            }
            return self.shatter(s, ox, oy, m);
        }
        false
    }

    fn hit_player(&mut self, s: &Shot) {
        let was = self.p.hp;
        self.hurt(s.dmg, s.vx.signum() * 90.0, -70.0);
        if self.p.hp >= was {
            return;
        }
        let (e, n) = match s.kind {
            ShotKind::Fire => (Effect::Burn, 60),
            ShotKind::Shard => (Effect::Chill, 70),
            ShotKind::Orb => (Effect::Shock, 90),
            _ if s.id & (HOT | SLAG) != 0 => (Effect::Burn, 60),
            _ if s.id & COLD != 0 => (Effect::Chill, 70),
            _ => (Effect::Burn, 0),
        };
        if n > 0 {
            self.afflict_player(e, n);
        }
        if s.kind == ShotKind::Web {
            self.web(s.x, s.y, 7);
        }
        if s.kind == ShotKind::Spit {
            self.douse(s, s.x, s.y);
        }
    }

    /// A shot met cell `m`; (`x`, `y`) is just short of it.
    fn shatter(&mut self, s: &mut Shot, x: f32, y: f32, m: Mat) -> bool {
        let (cx, cy) = (s.x.floor() as i32, s.y.floor() as i32);
        let body = self.world.grid.body(cx, cy);
        if let Some(b) = body {
            self.world.shove(b as usize, s.x, s.y, s.vx * 0.1, s.vy * 0.1);
        }
        match s.kind {
            ShotKind::Dart => {
                if s.id & HOT != 0 {
                    self.world.spray(x, y, FIRE, 5, 40.0);
                }
                if body.is_some() {
                    return true;
                }
                // Stays where it struck, for a while.
                s.id |= STUCK;
                s.life = 160;
                return false;
            }
            ShotKind::Web => self.web(x, y, 6),
            ShotKind::Shard => {
                if m == WATER {
                    self.freeze_water(s.x, s.y, 6);
                } else {
                    self.world.spray(x, y, SNOW, 2, 50.0);
                }
            }
            ShotKind::Spit => self.douse(s, x, y),
            ShotKind::Orb => {}
            _ => {
                self.world.spray(x, y, FIRE, 16, 70.0);
                if let Some(b) = body {
                    for _ in 0..4 {
                        self.world.grid.events.push(Event::Heat(b, cx, cy));
                    }
                }
            }
        }
        true
    }

    fn douse(&mut self, s: &Shot, x: f32, y: f32) {
        if s.id & SLAG != 0 {
            self.world.spray(x, y, LAVA, 9, 45.0);
            self.world.spray(x, y, FIRE, 6, 70.0);
        } else {
            self.world.spray(x, y, ACID, 9, 55.0);
        }
    }

    /// Spins a ragged web over whatever is empty.
    pub(crate) fn web(&mut self, x: f32, y: f32, r: i32) {
        for dy in -r..=r {
            for dx in -r..=r {
                let d = dx * dx + dy * dy;
                // Threads outward, and rings across them.
                let thread = dx == 0 || dy == 0 || dx.abs() == dy.abs() || matches!(d, 8..=13 | 26..=36);
                let (cx, cy) = (x as i32 + dx, y as i32 + dy);
                if d <= r * r && thread && self.world.grid.mat(cx, cy) == EMPTY {
                    self.world.grid.set_mat(cx, cy, WEB);
                }
            }
        }
    }
}
