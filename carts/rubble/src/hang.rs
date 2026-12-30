//! Hanging on: climbing chains and vines, swinging, and the grappling hook.

use crate::cells::*;
use crate::chains::End;
use crate::sim::*;
use crate::world::*;

/// A hold on a chain: which one (its id), and how far down it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grip {
    pub chain: usize,
    pub at: f32,
}

/// Stands for a vine, which is not a chain.
pub const VINES: usize = usize::MAX;

/// Cells a second.
const CLIMB: f32 = 62.0;
const SLIDE: f32 = 110.0;
/// How far a chain may be from the shoulders to be caught.
const REACH: f32 = 8.0;
/// How hard one can throw one's weight about, with the swing and against it.
const PUMP: f32 = 380.0;
const LEAN: f32 = 120.0;
/// How far a thrown hook flies: from a floor to the ceiling, not much further.
const THROW: i32 = 145;
/// Bodies up to this mass are pulled in; heavier ones hold the hook.
const LIGHT: f32 = 2.6;

/// Whether a key is held that takes one up a chain: any that jumps.
fn climbs(inp: &Input) -> bool {
    inp.up || inp.jump_held
}

impl Run {
    /// Takes hold of chains, climbs and swings. Returns whether that is all
    /// the player does this tick.
    pub(crate) fn hanging(&mut self, inp: &Input) -> bool {
        self.stir();
        self.world.no_grab = self.world.no_grab.saturating_sub(1);
        let caught = self.p.hang.is_none();
        if caught && !self.catch(inp) {
            return false;
        }
        let p = &self.p;
        // A hard knock, frost and moves of the whole body break the hold.
        let knocked = p.flash == 8 && self.world.last_hp - p.hp > (p.max_hp * 0.12).max(9.0);
        self.world.last_hp = p.hp;
        if knocked || p.status.frozen > 0 || p.step > 0 || p.quake {
            self.release();
            return false;
        }
        let held = self.p.hang;
        self.upkeep(inp);
        self.p.dodge = 0;
        self.deeds(inp);
        if self.p.hang != held {
            // A hook has bitten somewhere else.
            return true;
        }
        if self.p.step > 0 || self.p.quake {
            self.release();
            return true;
        }
        // Any key that jumps climbs while it is held. Pressed afresh along with
        // a direction it is a leap that way, at the top one up, and with down
        // held it lets go.
        let press = inp.jump && !caught;
        let top = self.world.rider.as_ref().is_some_and(|r| match self.world.chain(r.chain) {
            Some(c) if c.stands(r.at) => r.at >= c.len() - TOP - 1.0,
            _ => r.at <= TOP + 1.0,
        });
        let leap = press && !inp.down && (inp.walk != 0 || top);
        if leap || inp.dodge || press && inp.down {
            let (vx, vy) = self.world.rider_at().map_or((self.p.a.vx, self.p.a.vy), |r| (r.2, r.3));
            self.release();
            let a = &mut self.p.a;
            a.vx = (vx * 1.15 + inp.walk as f32 * 80.0).clamp(-330.0, 330.0);
            a.vy = if inp.down && !inp.dodge { vy.max(0.0) } else { (vy * 0.8).min(0.0) - if leap { 215.0 } else { 60.0 } };
            a.ground = false;
            self.p.want_jump = 0;
            self.world.no_grab = 16;
            if leap {
                self.cues.push(Cue::Jump);
            }
            return leap;
        }
        let on = if self.p.hang.is_some_and(|g| g.chain == VINES) { self.on_vine(inp) } else { self.on_chain(inp) };
        if !on {
            self.release();
        }
        true
    }

    /// Lets go of whatever the player holds, and keeps the speed.
    pub fn release(&mut self) {
        if self.world.rider.is_some() {
            if let Some((_, _, vx, vy)) = self.world.rider_at() {
                if self.p.flash != 8 {
                    (self.p.a.vx, self.p.a.vy) = (vx, vy);
                }
            }
            self.world.let_go();
        }
        self.p.hang = None;
        self.world.no_grab = self.world.no_grab.max(10);
    }

    /// Reaches for a chain or a vine.
    fn catch(&mut self, inp: &Input) -> bool {
        let p = &self.p;
        // A press in the air takes hold of whatever is there. Whoever runs, or
        // is on the way up, goes past with the key held; others catch on.
        let press = !p.a.ground && (inp.jump || p.want_jump > 0);
        let idle = climbs(inp) && inp.walk == 0 && (p.a.ground || p.a.vy > -30.0);
        let ready = (press || idle) && !inp.down && self.world.no_grab == 0;
        if !ready || p.dodge > 0 || p.step > 0 || p.quake || p.status.frozen > 0 {
            return false;
        }
        let (x, y) = p.a.mid();
        self.world.last_hp = p.hp;
        if let Some((id, at)) = self.world.handhold(x, y - 3.0, REACH) {
            let speed = (p.a.vx, p.a.vy.min(120.0));
            self.world.grab(id, at.max(TOP), (x, y), speed);
            self.p.hang = Some(Grip { chain: id as usize, at });
        } else if self.vines() > 10 {
            self.p.hang = Some(Grip { chain: VINES, at: 0.0 });
        } else {
            return false;
        }
        (self.p.want_jump, self.p.coyote) = (0, 0);
        self.p.air_jumps = self.p.class.stats().air_jumps + self.p.has(Boon::Feather);
        true
    }

    /// Cells of vine at the player's upper body.
    fn vines(&self) -> i32 {
        let (x, y) = self.p.a.cell();
        (0..self.p.a.w * 9).filter(|i| self.world.grid.mat(x + i % self.p.a.w, y + i / self.p.a.w) == VINE).count() as i32
    }

    /// Climbs and swings. Returns whether the player still holds on.
    fn on_chain(&mut self, inp: &Input) -> bool {
        let Some(r) = &mut self.world.rider else { return false };
        if r.lost {
            return false;
        }
        let (id, mut at) = (r.chain, r.at);
        let Some(c) = self.world.chain(id) else { return false };
        let (len, hook) = (c.len(), c.hook);
        // On one that stands up from the floor, up is the other way.
        let up = if c.stands(at) { -1.0 } else { 1.0 };
        if inp.down {
            at += SLIDE * DT * up;
            if !(-3.0..=len + 3.0).contains(&at) || self.p.a.ground {
                return false;
            }
        } else if climbs(inp) || (hook && self.p.a.ground) {
            at -= CLIMB * DT * up * if self.p.a.ground { 1.5 } else { 1.0 };
        }
        let r = self.world.rider.as_mut().unwrap();
        r.at = at.max(TOP.min(len)).min(if up < 0.0 { (len - TOP).max(0.0) } else { f32::MAX });
        self.p.hang = Some(Grip { chain: id as usize, at: r.at });
        self.world.seat();
        if inp.walk != 0 {
            let (.., vx, _) = self.world.rider_at().unwrap_or_default();
            // Pushing along with the swing builds it up.
            let k = if vx * inp.walk as f32 > 8.0 { PUMP } else { LEAN };
            self.world.push_rider(inp.walk as f32 * k * DT, 0.0);
        }
        // Whatever hangs below is no danger to whoever holds the chain.
        if let Some(End::Body(s, ..)) = self.world.chain(id).map(|c| c.bottom) {
            if let Some(b) = &mut self.world.bodies[s as usize] {
                b.thrown = b.thrown.max(20);
            }
        }
        // The body follows the rider, but minds the walls.
        let Some((x, y, ..)) = self.world.rider_at() else { return false };
        let (mx, my) = self.p.a.mid();
        let a = &mut self.p.a;
        (a.vx, a.vy) = (((x - mx) / DT).clamp(-420.0, 420.0), ((y - my) / DT).clamp(-420.0, 420.0));
        a.go(&self.world, true);
        let (nx, ny) = a.mid();
        let (dx, dy) = (x - nx, y - ny);
        if dx.hypot(dy) > 14.0 {
            return false;
        }
        if dx.hypot(dy) > 2.5 {
            self.world.place_rider(nx, ny);
        }
        let v = self.world.rider_at().unwrap_or_default();
        (self.p.a.vx, self.p.a.vy) = (v.2, v.3);
        // Walking off a chain that reaches the ground.
        !(self.p.a.ground && inp.walk != 0 && !climbs(inp) && !hook)
    }

    fn on_vine(&mut self, inp: &Input) -> bool {
        let climb = inp.down as i32 as f32 * SLIDE - (climbs(inp) && !inp.down) as i32 as f32 * CLIMB;
        let a = &mut self.p.a;
        (a.vx, a.vy) = (inp.walk as f32 * 48.0, climb);
        let was = *a;
        a.go(&self.world, true);
        if self.vines() < 4 {
            if climbs(inp) && self.p.a.y < was.y {
                // The top of it.
                self.p.a = was;
                self.p.a.vy = 0.0;
                self.p.a.vx = 0.0;
                return true;
            }
            return false;
        }
        !(self.p.a.ground && (inp.down || (inp.walk != 0 && !climbs(inp))))
    }

    /// Everyone about brushes chains aside, and weighs on what they stand on.
    fn stir(&mut self) {
        let w = &mut self.world;
        let holding = w.rider.is_some();
        for (i, a) in std::iter::once(&self.p.a).chain(self.mobs.iter().map(|m| &m.a)).enumerate() {
            let (x, y) = a.mid();
            if (i > 0 || !holding) && a.vx.hypot(a.vy) > 30.0 {
                w.sway(x, y, 8.0, a.vx * 0.1, a.vy * 0.03);
            }
            if let Some(s) = a.on {
                w.weigh(s as usize, x, a.y + a.h as f32);
            }
        }
    }

    /// Throws a hook along `aim`. It bites into walls and heavy bodies, which
    /// the player then hangs from; light bodies, foes and chains it pulls in.
    /// Returns whether it met anything.
    pub fn grapple(&mut self, aim: f32) -> bool {
        let (x, y) = self.p.a.mid();
        let (c, s) = (aim.cos(), aim.sin());
        self.cues.push(Cue::Shoot);
        for d in 6..THROW {
            let (fx, fy) = (x + c * d as f32, y + s * d as f32);
            let (cx, cy) = (fx.floor() as i32, fy.floor() as i32);
            if let Some(i) = self.mobs.iter().position(|m| fx > m.a.x - 2.0 && fx < m.a.x + m.a.w as f32 + 2.0 && fy > m.a.y - 2.0 && fy < m.a.y + m.a.h as f32 + 2.0) {
                self.reel_in(i, d as f32, c, s);
                return true;
            }
            if let Some((id, _)) = self.world.handhold(fx, fy, 3.0).filter(|h| self.p.hang.is_none_or(|g| g.chain != h.0 as usize)) {
                // Swings a chain over, to be caught.
                let far = self.world.chain(id).map_or(0.0, |c| c.len());
                let k = (d as f32 * 4.0).min(far * 5.0 + 60.0);
                self.world.sway(fx, fy, 9.0, -c * k, -s * k);
                self.world.fx.push(Fx::Thud(fx, fy, 130.0));
                return true;
            }
            let end = match self.world.grid.kind(cx, cy) {
                Kind::Solid if !matches!(self.world.grid.mat(cx, cy), WEB | VINE) => End::Wall(fx - c, fy - s, cx, cy),
                Kind::Body => {
                    let b = self.world.grid.body(cx, cy).unwrap();
                    if self.world.mass(b as usize) < LIGHT {
                        let (vx, vy) = self.world.velocity(b as usize);
                        let k = 150.0 + d as f32 * 1.6;
                        self.world.shove(b as usize, fx, fy, (-c * k - vx) * 1.6, (-s * k - vy) * 1.6 - 60.0);
                        if let Some(b) = &mut self.world.bodies[b as usize] {
                            b.thrown = 90;
                        }
                        self.world.fx.push(Fx::Thud(fx, fy, 130.0));
                        return true;
                    }
                    let Some(body) = &self.world.bodies[b as usize] else { return false };
                    let (lx, ly) = body.pose.local(fx, fy);
                    End::Body(b, lx + body.cx, ly + body.cy)
                }
                _ => continue,
            };
            let speed = (self.p.a.vx, self.p.a.vy);
            self.release();
            self.world.fx.push(Fx::Thud(fx, fy, 130.0));
            let Some(id) = self.world.hook(end, x, y) else { return false };
            let at = self.world.chain(id).map_or(0.0, |c| c.len()) - 0.5;
            self.world.grab(id, at, (x, y), speed);
            self.p.hang = Some(Grip { chain: id as usize, at });
            self.p.a.ground = false;
            self.world.last_hp = self.p.hp;
            return true;
        }
        false
    }

    /// Pulls a foe to the player, or the player to a foe too heavy for that.
    fn reel_in(&mut self, i: usize, d: f32, c: f32, s: f32) {
        let k = 170.0 + d * 1.5;
        let m = &mut self.mobs[i];
        m.awake = true;
        if m.a.w * m.a.h < 190 && !m.kind.is_boss() {
            m.stun = m.stun.max(26);
            (m.a.vx, m.a.vy) = (-c * k, -s * k - 70.0);
            m.a.ground = false;
        } else {
            self.release();
            (self.p.a.vx, self.p.a.vy) = (c * k, s * k - 60.0);
            self.p.a.ground = false;
        }
        let (x, y) = self.mobs[i].a.mid();
        self.world.fx.push(Fx::Thud(x, y, 130.0));
    }
}

/// The highest the hands get: room for a head under the ceiling.
const TOP: f32 = 9.0;
