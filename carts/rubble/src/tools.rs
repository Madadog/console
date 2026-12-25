//! Tools: things to throw, plant and stand on. Each one is made of the same
//! stuff as the dungeon, so they work on it, and on each other.

use crate::cells::*;
use crate::gen::{prop_cells, Prop};
use crate::sim::*;
use crate::volley::weight;
use crate::world::*;
use rapier2d::prelude::Vector;

/// Ticks on a bomb's fuse, that a rift pulls, and that a decoy lasts.
const FUSE: i32 = 95;
pub const PULL: i32 = 80;
const LASTS: i32 = 420;
/// How fast a bomb is thrown.
const BOMB: f32 = 270.0;

impl Run {
    /// Takes the next tool in hand.
    pub(crate) fn swap_tool(&mut self) {
        if self.p.tools.len() > 1 {
            self.p.tools.rotate_left(1);
            self.cues.push(Cue::Swap);
        }
    }

    /// Uses the tool in hand.
    pub(crate) fn use_tool(&mut self) {
        let Some(&(t, n)) = self.p.tools.first() else {
            return self.cues.push(Cue::Empty);
        };
        if self.p.tool_wait > 0 || self.p.pour > 0 {
            return;
        }
        self.p.tool_wait = t.rest();
        let a = self.p.aim;
        let (x, y) = self.p.a.mid();
        let (c, s) = (a.cos(), a.sin());
        let worked = match t {
            Tool::Grapple => {
                let bit = self.grapple(a);
                self.cues.push(if bit { Cue::Stick(x, y) } else { Cue::Empty });
                return;
            }
            Tool::Bomb => {
                let a = self.throw_angle(BOMB, GRAVITY);
                self.throw_bomb(a.cos(), a.sin())
            }
            Tool::Planks => self.lay_planks(a),
            Tool::Drill => {
                self.loose(ShotKind::Borer, a, 110.0, 84, 0.0);
                true
            }
            Tool::Decoy => {
                let mut d = Actor::new(x + c * 6.0, y + 6.0, 8, 14);
                (d.vx, d.vy, d.face) = (c * 150.0, s * 150.0 - 60.0, self.p.a.face);
                self.tricks.decoy = Some(Decoy { a: d, t: LASTS });
                true
            }
            _ => {
                let (k, v) = (ShotKind::Flask(t), if t == Tool::Blink { 360.0 } else { 300.0 });
                let a = self.throw_angle(v, weight(k));
                // These two open where they are aimed, even in mid-air.
                let far = self.p.target.map_or(1.0e3, |(tx, _)| (tx - x).abs());
                let life = if matches!(t, Tool::Blink | Tool::Rift) { far / (v * a.cos().abs()).max(1.0) * 60.0 + 1.0 } else { 110.0 };
                self.loose(k, a, v, life.min(110.0) as i32, 1.0);
                true
            }
        };
        self.cues.push(if worked { Cue::Tool(t) } else { Cue::Empty });
        if worked {
            if n > 1 {
                self.p.tools[0].1 -= 1;
            } else {
                self.p.tools.remove(0);
            }
        }
    }

    /// Hands the player `n` of a tool, or its usual bundle.
    pub(crate) fn give(&mut self, t: Tool) {
        let n = if t == Tool::Grapple { 1 } else { t.bundle() + self.p.has(Boon::Pockets) };
        match self.p.tools.iter_mut().find(|x| x.0 == t) {
            Some(_) if t == Tool::Grapple => {}
            Some(x) => x.1 += n,
            None => self.p.tools.push((t, n)),
        }
    }

    fn throw_bomb(&mut self, c: f32, s: f32) -> bool {
        let (w, h, cells) = prop_cells(Prop::Keg, 1);
        // Half size: a keg to carry in one hand.
        let small: Vec<u16> = (0..64).map(|i| cells[((i / 8) * h / 8 * w + (i % 8) * w / 8) as usize]).collect();
        let (x, y) = self.p.a.mid();
        let v = Vector::new(c * BOMB, s * BOMB);
        let at = Place::at(x + c * 9.0, y - 3.0 + s * 9.0);
        match self.world.add_body(8, 8, small, at, v, c * 6.0, Some(Prop::Keg)) {
            Some(b) => {
                self.world.bodies[b].as_mut().unwrap().thrown = 90;
                self.tricks.fuses.push((b, FUSE));
                true
            }
            None => false,
        }
    }

    /// Lays beams from the player's feet towards where they aim: a bridge or
    /// a ramp, or a ladder of rungs when aimed up.
    fn lay_planks(&mut self, a: f32) -> bool {
        let (x, _) = self.p.a.mid();
        let feet = self.p.a.y + self.p.a.h as f32;
        let mut n = 0;
        let mut put = |w: &mut World, x: i32, y: i32| {
            let free = matches!(w.grid.kind(x, y), Kind::Empty | Kind::Gas | Kind::Liquid);
            if free {
                w.grid.set(x, y, cell(BEAM, 6 + (x % 7 == 0) as u8 * 6));
                n += 1;
            }
            free
        };
        if a.sin() < -0.75 {
            for rung in 1..=5 {
                for dx in -9..9 {
                    put(&mut self.world, x as i32 + dx, feet as i32 - rung * 22);
                }
            }
        } else {
            let (c, slope) = (a.cos().signum(), (a.sin() / a.cos().abs().max(0.1)).clamp(-0.6, 0.6));
            for i in 0..76 {
                let (px, py) = (x + c * (i as f32 - 3.0), feet + (slope * i as f32).round());
                let (px, py) = (px.floor() as i32, py.floor() as i32);
                // Past the edge it stands on, it ends at the first wall.
                if !put(&mut self.world, px, py) && i > 24 && self.world.grid.kind(px, py) == Kind::Solid {
                    break;
                }
                put(&mut self.world, px, py + 1);
            }
        }
        n > 12
    }

    /// A flask breaks, at the last free place it was in, maybe on a foe.
    pub(crate) fn smash(&mut self, t: Tool, x: f32, y: f32, on: Option<usize>) {
        match t {
            Tool::OilFlask => {
                self.splash(x, y, OIL, 170, 15);
                self.cues.push(Cue::Burst(x, y, 14.0, Harm::Plain));
            }
            Tool::AcidVial => {
                self.splash(x, y, ACID, 110, 12);
                self.cues.push(Cue::Burst(x, y, 14.0, Harm::Acid));
                for i in 0..self.mobs.len() {
                    if self.off(i, x, y) < 22.0 {
                        self.smite(i, 1.0, 0.0, 0.0, false, Harm::Acid);
                    }
                }
            }
            Tool::FrostFlask => {
                self.cues.push(Cue::Burst(x, y, 38.0, Harm::Frost));
                self.world.freeze(x, y, 38.0);
                self.world.spray(x, y, SNOW, 40, 120.0);
                for i in 0..self.mobs.len() {
                    if self.off(i, x, y) < 44.0 {
                        self.smite(i, 0.5, 0.0, 0.0, false, Harm::Frost);
                        self.afflict(i, Effect::Chill, 300);
                    }
                }
            }
            Tool::Blink => self.blink(x, y, on),
            Tool::Rift => self.tricks.rifts.push(Rift { x, y, t: PULL }),
            _ => {}
        }
    }

    /// How far a foe is from a point.
    fn off(&self, i: usize, x: f32, y: f32) -> f32 {
        let (mx, my) = self.mobs[i].a.mid();
        (mx - x).hypot(my - y)
    }

    /// Fills the open cells around a point with `n` cells of a material.
    pub(crate) fn splash(&mut self, x: f32, y: f32, m: Mat, n: i32, r: i32) {
        let mut left = n;
        for d in 0..=r {
            for dy in -d..=d {
                for dx in -d..=d {
                    if dx.abs().max(dy.abs()) == d && left > 0 && matches!(self.world.grid.kind(x as i32 + dx, y as i32 + dy), Kind::Empty | Kind::Gas) {
                        self.world.grid.set_mat(x as i32 + dx, y as i32 + dy, m);
                        left -= 1;
                    }
                }
            }
        }
    }

    /// Puts the player where the stone landed, and whoever it hit where the
    /// player was.
    fn blink(&mut self, x: f32, y: f32, on: Option<usize>) {
        let (px, py) = self.p.a.mid();
        let from = (self.p.a.x, self.p.a.y + self.p.a.h as f32);
        let mut to = Actor::new(x, y + 7.0, 8, 14);
        if let Some(i) = on {
            let b = &self.mobs[i].a;
            to = Actor::new(b.mid().0, b.y + b.h as f32, 8, 14);
        } else {
            // The nearest place with room for a whole body.
            let g = &self.world.grid;
            let (x0, y0) = to.cell();
            let spot = (0..22).find_map(|d| {
                [(0, -1), (1, 0), (-1, 0), (0, 1), (1, -1), (-1, -1), (1, 1), (-1, 1)]
                    .into_iter()
                    .map(|(dx, dy)| (x0 + dx * d, y0 + dy * d))
                    .find(|&(x, y)| !to.hits(g, x, y, 8, 14))
            });
            let Some((sx, sy)) = spot else { return self.cues.push(Cue::Empty) };
            (to.x, to.y) = (sx as f32, sy as f32);
        }
        if let Some(i) = on.filter(|&i| !self.mobs[i].kind.is_boss()) {
            let b = &mut self.mobs[i].a;
            (b.x, b.y) = (from.0, from.1 - b.h as f32);
            self.mobs[i].stun = 50;
        }
        let a = &mut self.p.a;
        (a.x, a.y, a.vx, a.vy) = (to.x, to.y, 0.0, 0.0);
        self.p.hang = None;
        self.p.safe = self.p.safe.max(20);
        let (nx, ny) = self.p.a.mid();
        self.world.warp_pawn(nx, ny - 1.0);
        self.cues.push(Cue::Arc(px, py, nx, ny));
        self.cues.push(Cue::Burst(nx, ny, 14.0, Harm::Shock));
    }

    /// Fuses burn down, rifts pull, and the decoy stands its ground.
    pub(crate) fn run_tools(&mut self) {
        self.burn_fuses();
        self.pull_rifts();
        self.lure = None;
        if let Some(mut d) = self.tricks.decoy.take() {
            d.t -= 1;
            d.a.settle(&mut self.world);
            d.a.fall(self.world.floor.gravity());
            d.a.go(&self.world, false);
            if d.a.ground {
                d.a.vx *= 0.8;
            }
            if d.t > 0 {
                self.lure = Some(d.a.mid());
                self.tricks.decoy = Some(d);
            } else {
                let (x, y) = d.a.mid();
                self.world.spray(x, y, SMOKE, 14, 40.0);
                if self.p.owns(Relic::Shadow) {
                    self.burst(x, y, 32.0 * self.p.sapper(), 1.2, Harm::Shock, None);
                }
            }
        }
    }

    fn burn_fuses(&mut self) {
        for (slot, mut t) in std::mem::take(&mut self.tricks.fuses) {
            t -= 1;
            // It may have gone off by itself, or been left behind.
            let Some(b) = self.world.bodies[slot].as_mut().filter(|b| b.prop == Some(Prop::Keg) && b.w == 8) else { continue };
            let (x, y) = (b.pose.x, b.pose.y);
            if t > 0 {
                if t % 5 == 0 {
                    self.world.throw(x as i32, y as i32 - 6, cell(FIRE, 14), 0.0, -40.0);
                }
                self.tricks.fuses.push((slot, t));
                self.world.steady(slot);
                // It is no ball: on the ground it soon lies still.
                let (vx, vy) = self.world.velocity(slot);
                if vy.abs() < 60.0 {
                    self.world.shove(slot, x, y, -vx * 0.08, 0.0);
                }
            } else {
                // No longer a keg, or it would go off a second time.
                b.prop = None;
                self.world.explode(x, y, 30.0 * self.p.sapper());
            }
        }
    }

    fn pull_rifts(&mut self) {
        let mut rifts = std::mem::take(&mut self.tricks.rifts);
        rifts.retain_mut(|r| {
            r.t -= 1;
            for s in 0..self.world.bodies.len() {
                let Some(b) = &self.world.bodies[s] else { continue };
                let (x, y) = (b.pose.x, b.pose.y);
                let (dx, dy) = (r.x - x, r.y - y);
                let d = dx.hypot(dy);
                if d < 110.0 && d > 4.0 {
                    self.world.shove(s, x, y, dx / d * 26.0, dy / d * 26.0 - 8.0);
                    self.world.bodies[s].as_mut().unwrap().thrown = 60;
                }
            }
            for m in self.mobs.iter_mut() {
                let (x, y) = m.a.mid();
                let (dx, dy) = (r.x - x, r.y - y);
                let d = dx.hypot(dy).max(1.0);
                if d < 110.0 {
                    let k = if heavy(m.kind) { 0.25 } else { 1.0 };
                    m.a.vx += (dx / d * 150.0 - m.a.vx) * 0.2 * k;
                    m.a.vy += (dy / d * 150.0 - m.a.vy) * 0.2 * k;
                    if k == 1.0 {
                        m.stun = m.stun.max(3);
                    }
                }
            }
            // A few loose cells at a time.
            for _ in 0..70 {
                let n = self.world.grid.rand();
                let (a, d) = ((n & 1023) as f32 * std::f32::consts::TAU / 1024.0, 8.0 + (n >> 10 & 63) as f32 * 0.9);
                let (x, y) = ((r.x + a.cos() * d) as i32, (r.y + a.sin() * d) as i32);
                let c = self.world.grid.raw(x, y);
                if matches!(self.world.grid.kind(x, y), Kind::Powder | Kind::Liquid) && self.world.parts.len() < 300 {
                    self.world.grid.set(x, y, 0);
                    self.world.throw(x, y, c, -a.cos() * d * 5.0, -a.sin() * d * 5.0 - 40.0);
                }
            }
            if r.t == 0 {
                self.burst(r.x, r.y, 44.0 * self.p.sapper(), 3.0, Harm::Shock, None);
            }
            r.t > 0
        });
        self.tricks.rifts.append(&mut rifts);
    }
}
