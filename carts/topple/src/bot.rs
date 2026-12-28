//! Plays by itself: behind the title, and to find out how hard a tower is.

use crate::foes::Kind;
use crate::legs::*;
use crate::maths::*;
use crate::run::*;
use crate::world::*;

pub struct Bot {
    path: Vec<Cell>,
    think: u32,
    last: V3,
    stuck: u32,
    /// Ticks for which it hacks away at what is in front of it.
    dig: u32,
    pub fetches: bool,
}

impl Default for Bot {
    fn default() -> Bot {
        Bot { path: Vec::new(), think: 0, last: V3::ZERO, stuck: 0, dig: 0, fetches: true }
    }
}

impl Bot {
    pub fn play(&mut self, r: &mut Run) -> Input {
        let me = r.me.p;
        let mut i = Input { yaw: r.yaw, pitch: r.pitch, ..Input::default() };
        self.think = self.think.saturating_sub(1);
        if self.think == 0 && r.me.ground {
            self.think = 45;
            // A chest on this floor first, if the tower has time for it.
            let worst = r.site.loads.sections.iter().map(|s| s.strain).fold(0.0, f32::max);
            let chest = r.chests.iter().filter(|c| !c.1 && (c.0.y - me.y).abs() < 2.0 && self.fetches && worst < 0.85).map(|c| cell(c.0 + V3::UP * 0.1)).next();
            let near = |to: Cell, k: i32| move |c: Cell| (c[0] - to[0]).abs() + (c[2] - to[2]).abs() <= k && (c[1] - to[1]).abs() < 2;
            let found = chest.and_then(|to| r.nav.path(&r.site.world, me, 1500, near(to, 1), None));
            self.path = found.or_else(|| r.nav.path(&r.site.world, me, 90_000, near(cell(r.boat), 2), None)).unwrap_or_else(|| {
                // No way on: as far down as it goes, and then through the floor.
                let low = v3(me.x, 0.0, me.z);
                r.nav.path(&r.site.world, me, 20_000, |_| false, Some(low)).unwrap_or_default()
            });
            if self.path.is_empty() {
                self.dig = 40;
            }
        }
        let moved = (me - self.last).len() > 0.06;
        self.stuck = if moved { self.stuck.saturating_sub(2) } else { self.stuck + 1 };
        self.last = me;
        while self.path.first().is_some_and(|&c| (middle(c) - me).flat().len() < 0.45) {
            self.path.remove(0);
        }
        let mut look = None;
        if let Some(&c) = self.path.first() {
            look = Some(middle(c));
            i.ahead = 1.0;
            let to = middle(c) - me;
            let off = turn_to(r.yaw, to.yaw()).abs();
            if off > 0.9 {
                i.ahead = 0.0;
            }
            // Straight and open: a slide now and then.
            i.slide = self.path.len() > 9 && r.tick % 170 < 34;
            i.jump = c[1] as f32 > me.y + 0.55 && r.me.bumped.is_some() || self.stuck > 40 && self.stuck % 40 < 6;
        }
        if self.stuck > 100 {
            self.dig = 60;
            self.stuck = 0;
            self.think = 0;
        }
        i.jump |= !r.me.ground && r.me.v.y < -9.0;
        let eye = r.eye();
        let foe = r.foes.iter().filter(|f| f.kind != Kind::Kite).map(|f| f.a.mid() - eye).filter(|d| d.len() < 3.0).min_by(|a, b| a.len().total_cmp(&b.len()));
        let keg = r.kegs.iter().filter(|k| k.fuse.is_some()).map(|k| k.p - eye).find(|d| d.len() < 3.0);
        let mut pitch = -0.12;
        if let Some(d) = foe.or(keg) {
            look = Some(eye + d);
            pitch = d.y.atan2(d.flat().len());
            i.strike = true;
        } else if self.stuck > 24 && !self.path.is_empty() {
            // Rubble in the way: through it.
            pitch = [-0.15, -0.6, 0.3][self.stuck as usize / 24 % 3];
            i.strike = true;
        } else if self.dig > 0 {
            self.dig -= 1;
            pitch = -1.3;
            i.strike = true;
            i.jump = self.dig % 30 < 4;
        }
        if let Some(p) = look {
            let d = turn_to(r.yaw, (p - me).yaw());
            i.yaw = r.yaw + d.clamp(-0.14, 0.14);
        }
        i.pitch = r.pitch + (pitch - r.pitch).clamp(-0.08, 0.08);
        i
    }
}
