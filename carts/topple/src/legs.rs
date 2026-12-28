//! How the player gets about: runs, jumps, slides, runs along walls, pulls
//! itself up ledges, glides, and swings from a hook.

use crate::actor::*;
use crate::bodies::GRAVITY;
use crate::maths::*;
use crate::site::*;
use crate::world::*;

pub const TALL: f32 = 1.75;
const LOW: f32 = 0.85;
pub const RUN: f32 = 6.8;
const JUMP: f32 = 8.2;
/// How long one can run along a wall, and glide, in ticks.
const WALL: u32 = 66;
pub const GLIDE: f32 = 150.0;
pub const ROPE: f32 = 26.0;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub ahead: f32,
    pub side: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub slide: bool,
    pub hook: bool,
    pub strike: bool,
    pub bomb: bool,
    pub prop: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gait {
    Run,
    Air,
    Slide,
    /// Along a wall, whose way out this is.
    Wall(V3),
    /// Up onto a ledge: from, to, and how far, 0 to 1.
    Climb(V3, V3, f32),
    Glide,
}

/// What the hook holds: a place in the world, or in a body's own grid.
#[derive(Clone, Copy, Debug)]
pub struct Rope {
    pub on: Option<u32>,
    pub at: V3,
    pub long: f32,
}

/// What happened, for sounds and points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Move {
    Jump,
    WallJump,
    WallRun,
    Climb,
    Slide,
    Land(f32),
    Roll,
    Hook(V3),
    Miss,
    Glide,
    Step,
}

pub struct Legs {
    pub gait: Gait,
    pub wind: f32,
    pub rope: Option<Rope>,
    /// Lets the cloak carry one longer.
    pub cloak: f32,
    pub pace: f32,
    since_ground: u32,
    want_jump: u32,
    want_roll: u32,
    /// The wall last run along or jumped from, until one lands or finds another.
    spent: V3,
    wall_time: u32,
    was: Input,
    stride: f32,
    pub done: Vec<Move>,
}

impl Legs {
    pub fn new() -> Legs {
        Legs {
            gait: Gait::Air,
            wind: GLIDE,
            rope: None,
            cloak: 1.0,
            pace: 1.0,
            since_ground: 99,
            want_jump: 0,
            want_roll: 0,
            spent: V3::ZERO,
            wall_time: 0,
            was: Input::default(),
            stride: 0.0,
            done: Vec::new(),
        }
    }

    /// Where the hook holds, in the world.
    pub fn hooked(&self, s: &Site) -> Option<V3> {
        let r = self.rope?;
        match r.on {
            None => Some(r.at),
            Some(id) => s.bodies.get(id).map(|b| b.outward(r.at)),
        }
    }

    /// A wall beside, and the way out of it.
    fn wall(a: &Actor, s: &Near, way: V3) -> Option<V3> {
        // Eight ways about, those to the side first.
        let hits: Vec<V3> = (0..8).filter_map(|k| {
            let (z, x) = (k as f32 * std::f32::consts::FRAC_PI_4).sin_cos();
            let d = v3(x, 0.0, z);
            let near = d * (a.r + 0.28);
            (s.solid(a.p + near + v3(0.0, 0.5, 0.0)) && s.solid(a.p + near + v3(0.0, 1.2, 0.0))).then_some(d)
        }).collect();
        let first = hits.iter().copied().min_by(|p, q| p.dot(way).abs().total_cmp(&q.dot(way).abs()))?;
        // A flat wall is met in more than one of them, and faces their middle.
        let mut out = first;
        for _ in 0..2 {
            out = hits.iter().filter(|d| d.dot(out) > 0.3).fold(V3::ZERO, |sum, d| sum + *d).unit();
        }
        Some(-out)
    }

    /// A ledge ahead that the hands can reach, and where one would stand.
    fn ledge(a: &Actor, s: &Near, way: V3) -> Option<V3> {
        let ahead = way * (a.r + 0.3);
        if !s.solid(a.p + ahead + v3(0.0, 0.7, 0.0)) && !s.solid(a.p + ahead + v3(0.0, 1.3, 0.0)) && !s.solid(a.p + ahead + v3(0.0, 0.3, 0.0)) {
            return None;
        }
        let mut y = 2.25;
        if s.solid(a.p + ahead + v3(0.0, y, 0.0)) {
            return None;
        }
        while y > 0.5 {
            y -= 0.08;
            if s.solid(a.p + ahead + v3(0.0, y, 0.0)) {
                let to = a.p + way * (a.r + 0.45) + v3(0.0, y + 0.08, 0.0);
                let room = Actor { h: LOW, ..*a };
                return (!room.blocked(s, to, 0.12) && !room.blocked(s, v3(a.p.x, to.y, a.p.z), 0.12)).then_some(to);
            }
        }
        None
    }

    pub fn step(&mut self, a: &mut Actor, site: &mut Site, i: &Input, dt: f32) {
        self.done.clear();
        let was = std::mem::replace(&mut self.was, *i);
        let pressed = i.jump && !was.jump;
        self.want_jump = if pressed { 8 } else { self.want_jump.saturating_sub(1) };
        self.want_roll = if i.slide && !was.slide { 16 } else { self.want_roll.saturating_sub(1) };
        let ahead = V3::looking(i.yaw, 0.0);
        let right = V3::looking(i.yaw + std::f32::consts::FRAC_PI_2, 0.0);
        let want = (ahead * i.ahead + right * i.side).at_most(1.0);
        let run = RUN * self.pace;

        self.pull(a, site, i, &was, dt);
        let s = Near::new(site, a.p, 6.0);

        if let Gait::Climb(from, to, k) = self.gait {
            // Up first, and then over.
            let k = k + dt / (0.12 + 0.1 * (to.y - from.y).max(0.0));
            let up = (k * 1.6).min(1.0);
            let over = ((k - 0.45) / 0.55).clamp(0.0, 1.0);
            a.p = v3(from.x + (to.x - from.x) * over, from.y + (to.y - from.y) * up, from.z + (to.z - from.z) * over);
            self.gait = Gait::Climb(from, to, k);
            if k >= 1.0 || !s.solid(to - v3(0.0, 0.2, 0.0)) {
                self.gait = Gait::Air;
                a.v = a.v.flat().at_most(run).mix(want * run, 0.6);
                self.since_ground = 0;
            }
            return;
        }

        let sliding = self.gait == Gait::Slide;
        let on_wall = matches!(self.gait, Gait::Wall(_));
        let mut gravity = GRAVITY;
        if a.ground {
            self.since_ground = 0;
            self.spent = V3::ZERO;
            self.wall_time = 0;
            self.wind = (self.wind + 2.0).min(GLIDE * self.cloak);
            let pace = a.v.flat().len();
            if i.slide && !was.slide && pace > 3.5 && !sliding {
                self.gait = Gait::Slide;
                a.v = a.v.flat().unit() * pace.max(run * 1.45);
                self.done.push(Move::Slide);
            } else if sliding {
                // Downhill it gathers speed.
                a.v += a.v.flat().unit() * ((a.fell * 9.0).clamp(-1.0, 1.0) * 14.0 * dt);
                a.v = a.v * (1.0 - 0.75 * dt) + right * (i.side * 5.0 * dt);
                let room = !Actor { h: TALL, ..*a }.blocked(&s, a.p, STEP_UP);
                if (!i.slide || pace < 2.5) && room {
                    self.gait = Gait::Run;
                } else if pace < 2.5 {
                    // Under something low: on hands and knees.
                    a.v = want * 2.4;
                }
            } else {
                self.gait = Gait::Run;
                let much = want * run;
                // What one has too much of goes slowly.
                let grip = if pace > run * 1.05 && want.dot(a.v) > 0.0 { 2.2 } else { 13.0 };
                a.v = a.v.mix(v3(much.x, a.v.y, much.z), (grip * dt).min(1.0));
                self.stride += pace * dt;
                if self.stride > 2.3 && pace > 1.0 {
                    self.stride = 0.0;
                    self.done.push(Move::Step);
                }
            }
        } else {
            self.since_ground += 1;
            // Steers in the air without ever being slowed by it.
            let along = a.v.dot(want);
            let most = if self.rope.is_some() { run * 1.6 } else { run };
            if want.len2() > 0.01 && along < most {
                a.v += want * (24.0 * dt).min(most - along);
            }
            let wall = Legs::wall(a, &s, a.v.flat().unit());
            let pace = a.v.flat().len();
            let spent = self.spent;
            let fresh = |w: V3| w.dot(spent) < 0.6;
            self.gait = Gait::Air;
            if let Some(n) = wall.filter(|_| self.rope.is_none()) {
                let along = a.v.flat() - n * a.v.dot(n);
                let may = i.ahead > 0.0 && pace > 3.6 && along.len() > 3.0 && a.v.y > -9.0 && self.wall_time < WALL;
                if may && !i.slide && (on_wall || fresh(n)) {
                    if !on_wall {
                        self.done.push(Move::WallRun);
                        a.v.y = a.v.y.max(2.4);
                        self.wall_time = 0;
                    }
                    self.wall_time += 1;
                    self.spent = n;
                    self.gait = Gait::Wall(n);
                    let pace = along.len().max(run * 1.12);
                    a.v = along.unit() * pace - n * 0.8 + v3(0.0, a.v.y, 0.0);
                    gravity *= if a.v.y > 0.0 { 0.55 } else { 0.22 };
                    if self.wall_time % 15 == 0 {
                        self.done.push(Move::Step);
                    }
                }
                if self.want_jump > 0 && self.since_ground > 6 && (matches!(self.gait, Gait::Wall(_)) || fresh(n)) {
                    let along = a.v.flat() - n * a.v.dot(n).min(0.0);
                    // Away from the wall, and more the way one looks.
                    a.v = along * 0.9 + n * 5.0 + want * 1.6 + v3(0.0, JUMP * 0.95, 0.0);
                    self.spent = n;
                    self.wall_time = 0;
                    self.want_jump = 0;
                    self.gait = Gait::Air;
                    self.done.push(Move::WallJump);
                }
            }
            if self.gait == Gait::Air && i.jump && a.v.y < -0.5 && self.since_ground > 12 && self.wind > 0.0 && self.rope.is_none() {
                if self.since_ground > 13 && !was.jump || a.v.y < -3.4 {
                    self.gait = Gait::Glide;
                    if self.wind % 16.0 < 1.0 {
                        self.done.push(Move::Glide);
                    }
                    self.wind -= 1.0;
                    a.v.y += (-3.2 - a.v.y) * 0.14;
                    gravity = 0.0;
                    let to = ahead * (run * 1.35);
                    a.v = a.v.mix(v3(to.x, a.v.y, to.z), 0.025);
                }
            }
            // Hands find a ledge by themselves if one pushes towards it.
            if want.len2() > 0.2 && a.v.y < 6.0 && self.rope.is_none_or(|r| r.long < 3.5) {
                if let Some(to) = Legs::ledge(a, &s, want.unit()) {
                    self.climb(a, to);
                    return;
                }
            }
        }
        // A jump, also a moment after the edge, or a moment before landing.
        if self.want_jump > 0 && self.since_ground < 7 {
            let low = Actor { h: TALL, ..*a };
            if !low.blocked(&s, a.p + v3(0.0, 0.2, 0.0), 0.3) {
                a.v.y = JUMP + if sliding { 0.6 } else { 0.0 };
                a.v += a.carry;
                (a.carry, a.on, a.ground) = (V3::ZERO, None, false);
                self.want_jump = 0;
                self.since_ground = 99;
                self.gait = Gait::Air;
                self.done.push(Move::Jump);
            }
        }
        a.h = if self.gait == Gait::Slide { LOW } else { TALL };
        a.go(&s, gravity, dt);
        if a.landed > 3.0 {
            let rolled = a.landed > 11.0 && (self.want_roll > 0 || i.slide && a.v.flat().len() > 3.0);
            if rolled {
                self.done.push(Move::Roll);
                a.v += a.v.flat().unit() * 2.0;
            }
            self.done.push(Move::Land(if rolled { a.landed * 0.62 } else { a.landed }));
        }
        // Over something knee high, at a run.
        if a.ground && a.bumped.is_some() && want.len2() > 0.5 && a.v.flat().len() > 0.2 {
            let s = Near::new(site, a.p, 4.0);
            if let Some(to) = Legs::ledge(a, &s, want.unit()).filter(|to| to.y - a.p.y < 1.25) {
                self.climb(a, to);
            }
        }
    }

    fn climb(&mut self, a: &mut Actor, to: V3) {
        a.v = a.v.flat();
        (a.ground, a.on, a.carry) = (false, None, V3::ZERO);
        self.rope = None;
        self.spent = V3::ZERO;
        self.gait = Gait::Climb(a.p, to, 0.0);
        self.done.push(Move::Climb);
    }

    /// The hook and its rope.
    fn pull(&mut self, a: &mut Actor, site: &mut Site, i: &Input, was: &Input, dt: f32) {
        let hand = a.p + v3(0.0, 1.4, 0.0);
        if i.hook && !was.hook {
            let d = V3::looking(i.yaw, i.pitch);
            match site.cast(a.p + v3(0.0, a.h - 0.15, 0.0), d, ROPE) {
                Some((h, on)) => {
                    let at = a.p + v3(0.0, a.h - 0.15, 0.0) + d * h.t;
                    let own = on.and_then(|id| site.bodies.get(id)).map_or(at, |b| b.inward(at));
                    self.rope = Some(Rope { on, at: own, long: (at - hand).len() });
                    self.done.push(Move::Hook(at));
                }
                None => self.done.push(Move::Miss),
            }
        }
        if !i.hook {
            self.rope = None;
        }
        let Some(at) = self.hooked(site) else {
            self.rope = None;
            return;
        };
        let to = at - hand;
        let d = to.len();
        let Some(r) = &mut self.rope else { return };
        // What it held on to broke away.
        if r.on.is_none() && !site.world.solid(at + to.unit() * 0.1) || d > ROPE + 6.0 {
            self.rope = None;
            return;
        }
        r.long = (r.long - 9.0 * dt).max(1.6).min(d + 0.5);
        if let Some(b) = r.on.and_then(|id| site.bodies.get_mut(id)) {
            if b.mass < 60.0 {
                // Light enough to be the one that is pulled.
                let way = -to.unit();
                b.mine = true;
                b.push(at, way * (b.mass * 26.0 * dt) + v3(0.0, b.mass * GRAVITY * 0.7 * dt, 0.0));
                return;
            }
        }
        if d > r.long {
            let n = to.unit();
            if a.ground && n.y > 0.1 {
                a.ground = false;
                a.v.y = a.v.y.max(1.0);
            }
            let out = a.v.dot(n);
            let need = ((d - r.long) * 6.0).min(11.0);
            if out < need {
                a.v += n * (need - out).min(90.0 * dt);
            }
            a.v = a.v.at_most(19.0);
        }
        if d < 1.9 {
            self.rope = None;
        }
    }
}
