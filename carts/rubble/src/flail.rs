//! The flail: an iron ball on a chain. It is no rigid body but goes by rules
//! of its own, so that it never jams and is never in its owner's way: it is
//! whirled round, flies, smashes what it is fast enough for, and is dragged
//! home along its chain, in the end through anything.

use crate::cells::*;
use crate::sim::*;
use crate::specials::*;
use crate::world::*;
use rapier2d::prelude::Vector;

/// Half as wide as the ball is.
pub const SIZE: f32 = 3.5;
/// Ticks of whirling until it goes as fast as it can, and until letting go
/// is a throw and no longer a tap.
const WHIRL: f32 = 50.0;
const TAP: i32 = 10;
/// How far out it goes round, how fast in radians a second, and how fast it is
/// let go: at first, and at full spin.
const ORBIT: (f32, f32) = (12.0, 18.0);
const TURN: (f32, f32) = (9.0, 23.0);
const SPEED: (f32, f32) = (250.0, 590.0);
/// How far a quick swing reaches, and how far round it goes to either side.
pub const SHORT: f32 = 24.0;
const ROUND: f32 = 1.5;
/// How fast it goes to break what is soft, and what the weapon breaks at best.
const SMASH: (f32, f32) = (230.0, 430.0);
/// How fast a haul goes.
const HAULING: f32 = 640.0;
/// Ticks a haul may take, and in which the ball gets home by the way it came.
const YANK: i32 = 34;
const REEL: i32 = 42;
/// The chain that hangs from the hand at rest.
const SLACK: f32 = 8.0;
/// How many of the places it was at last it remembers, for its streak.
pub const TRACE: usize = 10;

/// What the ball is up to.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Way {
    /// Hangs from the hand.
    #[default]
    Rest,
    Spin,
    /// A quick swing.
    Tap,
    Fly,
    /// Out to bite into something, and holding on to it.
    Hook,
    Bite(Hold),
    /// On its way back.
    Home,
}

/// What a haul has got hold of.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hold {
    /// Whoever was hit by this blow; `true` if they come along.
    Foe(bool),
    Body(usize, bool),
    Wall,
}

#[derive(Clone, Default, Debug)]
pub struct Ball {
    pub way: Way,
    /// Ticks it has been at it.
    pub t: i32,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// How far spun up it is, or was when it was let go, from 0 to 1.
    pub wind: f32,
    /// Its place on the circle, how far down that goes, and how far the ball
    /// has rolled.
    pub turn: f32,
    low: f32,
    pub roll: f32,
    /// The corners its chain goes round, from the ball to the hand.
    pub bends: Vec<(f32, f32)>,
    /// The handle: its far end, and which way it points.
    pub tip: (f32, f32),
    pub a: f32,
    /// The line it was let go along: from where, and at what angle.
    from: (f32, f32),
    aim: f32,
    /// The blow it lands, and what that has done already: shoved this body,
    /// cracked a wall, and left its mark.
    id: u32,
    shoved: Option<u8>,
    cracked: bool,
    marked: [bool; 2],
    /// Where it was, the latest first.
    pub trace: [(f32, f32); TRACE],
    /// Where the player was a tick ago, and ticks without getting anywhere.
    was: (f32, f32),
    stuck: i32,
}

impl Ball {
    /// A ball in hand.
    pub(crate) fn at((x, y): (f32, f32)) -> Ball {
        Ball { x, y, was: (x, y), trace: [(x, y); TRACE], ..Ball::default() }
    }

    pub fn speed(&self) -> f32 {
        self.vx.hypot(self.vy)
    }

    fn go(&mut self, way: Way) {
        (self.way, self.t, self.stuck) = (way, 0, 0);
    }
}

/// Between two numbers.
fn mix((a, b): (f32, f32), k: f32) -> f32 {
    a + (b - a) * k
}

/// How hard a ball hits at a speed, in blows of the weapon.
fn heft(speed: f32) -> f32 {
    0.35 + 2.4 * (speed / SPEED.1).min(1.15).powi(3)
}

/// The cells of a disc.
fn disc(x: f32, y: f32, r: f32) -> impl Iterator<Item = (i32, i32)> {
    let (x0, y0, n) = ((x - r).floor() as i32, (y - r).floor() as i32, (2.0 * r).ceil() as i32 + 1);
    (0..n * n).map(move |i| (x0 + i % n, y0 + i / n)).filter(move |&(cx, cy)| (cx as f32 + 0.5 - x).hypot(cy as f32 + 0.5 - y) <= r)
}

/// Whether a cell is part of a wall, for a ball.
fn wall(g: &Grid, x: i32, y: i32) -> bool {
    let m = g.mat(x, y);
    info(m).kind == Kind::Solid && !is_platform(m)
}

impl Run {
    /// Holding attack whirls the ball round, and letting go lets it fly.
    pub(crate) fn whirl(&mut self, inp: &Input) {
        let p = &mut self.p;
        let b = &mut self.tricks.ball;
        if b.way == Way::Rest && inp.attack {
            let combo = if p.combo.1 > 0 { (p.combo.0 + 1) % 3 } else { 0 };
            p.combo.0 = combo;
            self.blows += 1;
            p.swing = Some(Swing { t: 0, angle: p.aim, side: p.a.face, combo, id: self.blows });
            b.go(Way::Spin);
            (b.wind, b.id) = (0.0, self.blows);
            let (x, y) = p.a.mid();
            b.turn = (b.y - y).atan2(b.x - x);
        }
        let Some(sw) = p.swing.as_mut().filter(|_| b.way == Way::Spin) else { return };
        sw.t += 1;
        sw.angle = p.aim;
        if inp.attack {
            return;
        }
        self.blows += 1;
        let sw = Swing { side: p.a.face, id: self.blows, ..*sw };
        self.cues.push(Cue::Swing);
        if sw.t < TAP {
            p.swing = Some(sw);
            b.go(Way::Tap);
            b.wind = 0.0;
            if p.a.ground {
                p.a.vx += sw.angle.cos() * 50.0;
            }
            return;
        }
        p.swing = None;
        // The weight of it takes its owner along a little.
        let tug = if p.a.ground { 25.0 } else { 60.0 } * b.wind;
        p.a.vx += sw.angle.cos() * tug;
        let v = mix(SPEED, b.wind);
        self.loose_ball(sw.angle, v, Way::Fly);
        self.fork(&sw);
        self.echo(&sw);
    }

    /// Sends the ball off along `a`, from wherever it is.
    fn loose_ball(&mut self, a: f32, v: f32, way: Way) {
        self.blows += 1;
        let b = &mut self.tricks.ball;
        b.go(way);
        (b.vx, b.vy) = (a.cos() * v, a.sin() * v);
        (b.aim, b.from, b.id) = (a, self.p.a.mid(), self.blows);
        (b.shoved, b.cracked, b.marked) = (None, false, [false; 2]);
        b.bends.clear();
        let (x, y) = self.p.a.mid();
        self.attract(x + a.cos() * 30.0, y + a.sin() * 30.0);
    }

    /// Throws the ball to bite into what it meets.
    pub(crate) fn haul(&mut self) {
        self.p.swing = None;
        // Out of the hand, so as not to catch on what is beside the player.
        (self.tricks.ball.x, self.tricks.ball.y) = self.p.a.mid();
        self.loose_ball(self.p.aim, HAULING, Way::Hook);
    }

    /// The ghost of a blow: of a throw it flies the same way.
    pub(crate) fn haunt_flail(&mut self, sw: &Swing, k: f32) {
        let wind = self.tricks.ball.wind;
        if wind > 0.0 {
            let v = mix(SPEED, wind);
            self.loose(ShotKind::Shade, sw.angle, v, (self.p.reach() * 2.0 / v * 60.0) as i32, k * heft(v));
        } else {
            self.blows += 1;
            self.land_within(&Swing { id: self.blows, ..*sw }, k * 0.8, SHORT, ROUND);
        }
    }

    /// Moves the ball, whatever it is up to.
    pub(crate) fn swing_ball(&mut self) {
        if self.p.class != Class::Flail {
            return;
        }
        let mut b = std::mem::take(&mut self.tricks.ball);
        let mid = self.p.a.mid();
        // Left behind by some leap through space, or on arriving.
        if (b.x - mid.0).hypot(b.y - mid.1) > self.p.reach() * 3.5 {
            b = Ball::at(mid);
        }
        // A dodge, or anything else that ends a blow, ends the whirling too.
        if self.p.swing.is_none() && matches!(b.way, Way::Spin | Way::Tap) {
            b.go(Way::Rest);
        }
        let (x, y) = (b.x, b.y);
        match b.way {
            Way::Rest => {}
            Way::Spin => self.spin_ball(&mut b),
            Way::Tap => self.tap_ball(&mut b),
            Way::Fly | Way::Hook => self.fly_ball(&mut b),
            Way::Bite(h) => self.yank_chain(&mut b, h),
            Way::Home => self.reel_ball(&mut b),
        }
        b.t += 1;
        if matches!(b.way, Way::Spin | Way::Tap) {
            (b.vx, b.vy) = ((b.x - x) / DT, (b.y - y) / DT);
        }
        self.hold_handle(&mut b);
        if b.way == Way::Rest {
            dangle(&mut b, self.world.floor.gravity());
        }
        b.roll += if b.way == Way::Spin { 0.1 } else { (b.x - x) * 0.6 / SIZE + (b.y - y) * 0.1 };
        b.trace.rotate_right(1);
        (b.trace[0], b.was) = ((b.x, b.y), mid);
        self.tricks.ball = b;
    }

    /// Points the handle, and leads the chain round corners.
    fn hold_handle(&self, b: &mut Ball) {
        let (x, y) = self.p.a.mid();
        let face = self.p.a.face;
        if matches!(b.way, Way::Fly | Way::Hook | Way::Bite(_) | Way::Home) {
            self.thread_chain(b);
        } else {
            b.bends.clear();
        }
        let (long, reach) = match b.way {
            Way::Rest => {
                b.a = if face > 0.0 { -0.5 } else { std::f32::consts::PI + 0.5 };
                (3.0 * face, 7.0)
            }
            Way::Spin | Way::Tap => {
                b.a = b.turn;
                (0.0, 7.0)
            }
            _ => {
                let (tx, ty) = b.bends.last().copied().unwrap_or((b.x, b.y));
                b.a = (ty - y).atan2(tx - x);
                (0.0, 8.0)
            }
        };
        b.tip = (x + long + b.a.cos() * reach, y + b.a.sin() * reach);
    }

    /// Keeps the chain from going through walls: where the straight way to the
    /// player is cut off, it goes round by where they last had it.
    fn thread_chain(&self, b: &mut Ball) {
        let mid = self.p.a.mid();
        let clear = |a: (f32, f32), b: (f32, f32)| self.clear_line(a.0, a.1, b.0, b.1);
        let ball = (b.x, b.y);
        if !clear(b.bends.last().copied().unwrap_or(ball), mid) {
            if b.bends.len() < 8 {
                b.bends.push(b.was);
            }
        } else if !b.bends.is_empty() {
            let before = if b.bends.len() > 1 { b.bends[b.bends.len() - 2] } else { ball };
            if clear(before, mid) {
                b.bends.pop();
            }
        }
        if let Some(&(x, y)) = b.bends.first() {
            if (x - b.x).hypot(y - b.y) < 5.0 || clear(ball, b.bends.get(1).copied().unwrap_or(mid)) {
                b.bends.remove(0);
            }
        }
    }

    /// How long the chain is that is out.
    fn chain_out(&self, b: &Ball) -> f32 {
        let mut at = (b.x, b.y);
        let mut sum = 0.0;
        for &p in b.bends.iter().chain([&self.p.a.mid()]) {
            sum += (p.0 - at.0).hypot(p.1 - at.1);
            at = p;
        }
        sum
    }

    // ------------------------------------------------------------ in the hand

    /// Round and round: it grazes whoever comes close, and knocks shots away.
    fn spin_ball(&mut self, b: &mut Ball) {
        let side = self.p.swing.map_or(1.0, |s| s.side);
        let slow = if self.p.a.wet > 40 { 0.5 } else { 1.0 };
        b.wind = (b.wind + self.p.haste() * slow / WHIRL).min(1.0);
        let step = mix(TURN, b.wind) * slow * DT * side / 4.0;
        let was = b.turn;
        for _ in 0..4 {
            b.turn += step;
            self.ball_to(b, mix(ORBIT, b.wind));
            self.ball_grazes(b, 0.07 + 0.17 * b.wind, side);
        }
        // Once round.
        let round = |a: f32| (a / std::f32::consts::TAU).floor();
        if round(b.turn) != round(was) {
            self.blows += 1;
            b.id = self.blows;
            self.cues.push(Cue::Whirl(b.wind));
        }
        let (x, y) = (b.x, b.y);
        self.swat_shots(x, y, SIZE + 3.0);
    }

    /// Puts the ball where its angle says, as far out as the walls let it.
    fn ball_to(&mut self, b: &mut Ball, far: f32) {
        let (x, y) = self.p.a.mid();
        // It keeps off the ground its owner stands on.
        let low = if self.p.a.ground { (6.5 / far).min(1.0) } else { 1.0 };
        b.low += (low - b.low) * 0.1;
        let (c, s) = (b.turn.cos(), b.turn.sin() * if b.turn.sin() > 0.0 { b.low } else { 1.0 });
        let g = &self.world.grid;
        let free = |r: f32| {
            let (px, py) = (x + c * (r + SIZE - 1.0), y - 1.0 + s * (r + SIZE - 1.0));
            let (cx, cy) = (px.floor() as i32, py.floor() as i32);
            !wall(g, cx, cy) && !g.body(cx, cy).is_some_and(|s| !g.lax[s as usize])
        };
        let mut r = 4.0;
        while r < far && free(r + 1.0) {
            r += 1.0;
        }
        let r = r.min(far);
        if r + 1.0 < far {
            let (px, py) = (x + c * (r + SIZE), y - 1.0 + s * (r + SIZE));
            if let Some(b) = self.world.grid.body(px.floor() as i32, py.floor() as i32) {
                self.world.shove(b as usize, px, py, c * 20.0, s * 20.0 - 6.0);
                if let Some(b) = &mut self.world.bodies[b as usize] {
                    b.thrown = b.thrown.max(40);
                }
            }
        }
        (b.x, b.y) = (x + c * r, y - 1.0 + s * r);
    }

    /// Hits whoever the ball touches for `k`, once for each blow.
    fn ball_grazes(&mut self, b: &Ball, k: f32, side: f32) {
        let (px, _) = self.p.a.mid();
        while let Some(i) = self.ball_touches(b) {
            self.mobs[i].note_hit(b.id);
            let away = (self.mobs[i].a.mid().0 - px).signum();
            self.strike(i, k, away * (50.0 + 90.0 * b.wind) + side * 10.0, -40.0 * b.wind, true);
        }
    }

    /// The first foe the ball touches that its blow has not hit yet.
    fn ball_touches(&self, b: &Ball) -> Option<usize> {
        let r = SIZE + 0.5;
        self.mobs.iter().position(|m| {
            let a = &m.a;
            m.hp > 0.0 && !m.was_hit(b.id) && !m.hidden() && b.x > a.x - r && b.y > a.y - r && b.x < a.x + a.w as f32 + r && b.y < a.y + a.h as f32 + r
        })
    }

    /// Knocks foes' shots out of the air around a point.
    pub(crate) fn swat_shots(&mut self, x: f32, y: f32, r: f32) {
        let cues = &mut self.cues;
        self.shots.retain(|s| {
            let hit = s.foe && s.id & BACK == 0 && (s.x - x).hypot(s.y - y) < r;
            if hit {
                cues.push(Cue::Block(s.x, s.y));
            }
            !hit
        });
    }

    /// A quick swing across the front, for whoever is close.
    fn tap_ball(&mut self, b: &mut Ball) {
        let (_, swing, recover) = self.p.timing();
        let Some(mut sw) = self.p.swing else { return };
        // From wherever it was to well behind, and round.
        if b.t < swing {
            let k = (b.t + 1) as f32 / swing as f32;
            b.turn = sw.angle + sw.side * ROUND * (2.0 * k - 1.0);
            let far = SHORT * self.p.reach() / self.p.class.stats().reach;
            self.ball_to(b, far - SIZE);
            if b.t == 0 {
                b.trace = [(b.x, b.y); TRACE];
            }
            self.land_within(&sw, 0.8, far, ROUND);
            if b.t == swing / 2 {
                self.echo(&sw);
                self.fork(&sw);
                self.tap_things(b, &sw, far);
            }
        } else if b.t >= swing + recover {
            (self.p.swing, self.p.combo.1) = (None, 24);
            return b.go(Way::Rest);
        } else {
            // It swings on, ever slower.
            b.turn += sw.side * 0.09;
            let far = mix((SHORT - SIZE, ORBIT.0), (b.t - swing) as f32 / recover as f32);
            self.ball_to(b, far);
        }
        sw.t += 1;
        self.p.swing = Some(sw);
    }

    /// What a quick swing does to things: throws them, and breaks the soft.
    fn tap_things(&mut self, b: &mut Ball, sw: &Swing, far: f32) {
        let (x, y) = self.p.a.mid();
        let (c, s) = (sw.angle.cos(), sw.angle.sin());
        let g = &self.world.grid;
        let meets = |r: f32| {
            let (cx, cy) = ((x + c * r).floor() as i32, (y + s * r).floor() as i32);
            wall(g, cx, cy) || g.kind(cx, cy) == Kind::Body
        };
        let mut r = 4.0;
        while r < far && !meets(r) {
            r += 1.0;
        }
        let at = (x + c * r, y + s * r);
        self.mark(at.0, at.1, c, s);
        if r >= far {
            return;
        }
        if let Some(k) = self.world.grid.body(at.0.floor() as i32, at.1.floor() as i32) {
            self.ball_shoves(k, at, (c, s), 0.6);
        }
        let power = self.p.power().min(2);
        let n = self.world.shatter(at.0 + c * 4.0, at.1 + s * 4.0, 7.0, power, c * 60.0, s * 60.0 - 30.0);
        if n == 0 {
            self.cues.push(Cue::Block(at.0, at.1));
        }
        self.world.sway(at.0, at.1, 9.0, c * 90.0, s * 90.0);
        b.cracked = true;
    }

    /// Throws a body along, `k` times as hard as the weapon does.
    fn ball_shoves(&mut self, slot: u8, (x, y): (f32, f32), (c, s): (f32, f32), k: f32) {
        let v = k * self.p.class.stats().shove * (1.0 + 0.3 * self.p.has(Boon::Breaker) as f32 + 0.35 * self.p.fit(Mod::Heavy) as f32);
        self.world.shove(slot as usize, x, y, c * v, s * v - v * 0.2);
        if let Some(b) = &mut self.world.bodies[slot as usize] {
            b.thrown = 90;
        }
    }

    // ------------------------------------------------------------- in the air

    /// One tick of flight, a cell at a time.
    fn fly_ball(&mut self, b: &mut Ball) {
        let hook = b.way == Way::Hook;
        let (c, s) = (b.aim.cos(), b.aim.sin());
        if !hook {
            b.vy += 110.0 * DT;
        }
        let (mut dx, mut dy) = (b.vx * DT, b.vy * DT);
        if b.t < 9 {
            // Off the circle, and on to the line it was let go along.
            let (rx, ry) = (b.x - b.from.0, b.y - b.from.1);
            let (along, off) = (rx * c + ry * s, ry * c - rx * s);
            let back = along.min(0.0) * 0.4;
            dx += s * off * 0.4 - c * back;
            dy -= c * off * 0.4 + s * back;
        }
        let n = dx.hypot(dy).ceil().max(1.0);
        for _ in 0..n as i32 {
            let (x, y) = (b.x + dx / n, b.y + dy / n);
            if hook {
                if self.ball_bites(b, x, y) {
                    return;
                }
            } else if let Some((nx, ny)) = self.ball_meets(b, x, y) {
                let v = b.speed().max(1.0);
                let into = -(b.vx * nx + b.vy * ny) / v;
                if into > 0.4 || v < 110.0 {
                    return self.ball_rebounds(b, (nx, ny), into);
                }
                // At a slant it only scrapes along.
                (b.vx, b.vy) = (b.vx + nx * into * v, b.vy + ny * into * v);
                let d = dx * nx + dy * ny;
                (dx, dy) = (dx - nx * d, dy - ny * d);
                (b.x, b.y) = (b.x + nx * 0.5, b.y + ny * 0.5);
                continue;
            }
            (b.x, b.y) = (x, y);
            if !hook && self.ball_pounds(b) {
                return;
            }
            let far = self.p.reach() * if hook { HAUL[self.p.tier()].0 } else { 0.7 + 0.3 * b.wind };
            if self.chain_out(b) > far {
                // The end of the chain.
                if hook {
                    self.p.special_wait = self.p.special_wait.min(40);
                }
                (b.vx, b.vy) = (b.vx * 0.2, b.vy * 0.2);
                self.cues.push(Cue::Clink);
                return self.send_home(b);
            }
        }
        if b.t > 40 {
            return self.send_home(b);
        }
        if self.p.a.wet > 40 || info(self.world.grid.mat(b.x as i32, b.y as i32)).kind == Kind::Liquid {
            (b.vx, b.vy) = (b.vx * 0.9, b.vy * 0.9);
        }
    }

    fn send_home(&mut self, b: &mut Ball) {
        self.blows += 1;
        b.id = self.blows;
        b.go(Way::Home);
    }

    /// Off a wall that is too much for it.
    fn ball_rebounds(&mut self, b: &mut Ball, (nx, ny): (f32, f32), into: f32) {
        let v = b.speed();
        if v > 140.0 {
            self.cues.push(Cue::Block(b.x - nx * SIZE, b.y - ny * SIZE));
            self.world.fx.push(Fx::Thud(b.x, b.y, v * 0.4));
        }
        self.mark_ball(b, false);
        let out = 2.0 * into * v;
        (b.vx, b.vy) = ((b.vx + nx * out) * 0.3, (b.vy + ny * out) * 0.3);
        self.send_home(b);
    }

    /// What the mods do where the ball lands: once to a foe, once to a thing.
    fn mark_ball(&mut self, b: &mut Ball, foe: bool) {
        if !std::mem::replace(&mut b.marked[foe as usize], true) {
            let v = b.speed().max(1.0);
            self.mark(b.x, b.y, b.vx / v, b.vy / v);
        }
    }

    /// Hits whoever is in the way. Returns whether that stops the ball.
    fn ball_pounds(&mut self, b: &mut Ball) -> bool {
        let push = self.p.class.stats().shove * (1.0 + 0.35 * self.p.fit(Mod::Heavy) as f32);
        while let Some(i) = self.ball_touches(b) {
            let v = b.speed();
            let (c, s) = (b.vx / v.max(1.0), b.vy / v.max(1.0));
            self.mobs[i].note_hit(b.id);
            let k = push * v / SPEED.1;
            self.strike(i, heft(v), c * k, s * k * 0.5 - 60.0, true);
            self.mark_ball(b, true);
            // It goes on through the light ones, more so on a long chain.
            let kind = self.mobs[i].kind;
            let keep = if heavy(kind) { 0.35 } else { (0.82 + 0.06 * self.p.fit(Mod::Long) as f32).min(1.0) };
            (b.vx, b.vy) = (b.vx * keep, b.vy * keep);
            if heavy(kind) && self.mobs[i].hp > 0.0 {
                (b.vx, b.vy) = (-b.vx, -b.vy - 60.0);
                self.send_home(b);
                return true;
            }
        }
        false
    }

    /// What the ball meets at a place: it ploughs through loose stuff and
    /// smashes what it is fast enough for. Returns which way is out of what
    /// stops it, if anything does.
    fn ball_meets(&mut self, b: &mut Ball, x: f32, y: f32) -> Option<(f32, f32)> {
        let v = b.speed();
        let (c, s) = (b.vx / v.max(1.0), b.vy / v.max(1.0));
        let (mut nx, mut ny, mut soft, mut body) = (0.0, 0.0, u8::MAX, None);
        let mut slow = 0.0;
        for (cx, cy) in disc(x, y, SIZE) {
            let g = &mut self.world.grid;
            let raw = g.raw(cx, cy);
            let m = (raw >> 8) as Mat;
            match info(m).kind {
                Kind::Powder => {
                    g.set(cx, cy, 0);
                    let r = g.rand();
                    let (jx, jy) = ((r & 63) as f32 - 31.5, (r >> 6 & 63) as f32);
                    self.world.throw(cx, cy, raw, c * v * 0.25 + jx * 2.0, s * v * 0.15 - 40.0 - jy * 1.5);
                    slow += 6.0;
                }
                Kind::Liquid => slow += 0.6,
                Kind::Solid if matches!(m, WEB | VINE | CHAIN) || m == BEAM && s.abs() > 0.7 && v > SMASH.0 => {
                    self.world.break_at(cx, cy, 1, c * 40.0, s * 40.0);
                }
                Kind::Solid if !is_platform(m) => {
                    (nx, ny) = (nx + x - cx as f32 - 0.5, ny + y - cy as f32 - 0.5);
                    soft = soft.min(info(m).hard);
                }
                Kind::Body if !g.lax[raw as u8 as usize] => body = Some(raw as u8),
                _ => {}
            }
        }
        let out = nx.hypot(ny);
        let normal = if out > 0.5 { (nx / out, ny / out) } else { (-c, -s) };
        let best = self.p.power();
        let power = |v: f32| if v > SMASH.1 { best } else if v > SMASH.0 { best.min(2) } else { 1 };
        if (x - b.from.0).hypot(y - b.from.1) > 12.0 && v > SMASH.0 && self.p.hang.is_none() {
            self.world.cut_at(x as i32, y as i32);
        }
        if let Some(k) = body {
            let (power, k32) = (power(v), v / SPEED.1);
            if b.shoved != Some(k) {
                b.shoved = Some(k);
                self.ball_shoves(k, (x, y), (c, s), k32);
                self.mark_ball(b, false);
                if v > 150.0 {
                    self.world.shatter(x + c * 5.0, y + s * 5.0, 5.0 + 5.0 * k32, power, c * 80.0, s * 80.0 - 30.0);
                    self.freeze = self.freeze.max(2);
                }
            }
            for (cx, cy) in disc(x, y, SIZE + 0.7) {
                if self.world.grid.body(cx, cy) == Some(k) {
                    // What is loose gives way as well as breaking.
                    slow += if self.world.break_at(cx, cy, power, c * 60.0, s * 60.0 - 20.0) { 2.0 } else { 7.0 };
                }
            }
        }
        if soft < u8::MAX {
            // Only what it runs into head on takes its full weight.
            let into = -(c * normal.0 + s * normal.1) * v;
            let power = power(into);
            if into < 140.0 || soft > power {
                return Some(normal);
            }
            if !b.cracked {
                b.cracked = true;
                self.mark_ball(b, false);
                self.world.shatter(x + c * 5.0, y + s * 5.0, 5.0 + 6.0 * into / SPEED.1, power, c * 60.0, s * 60.0 - 40.0);
                self.freeze = self.freeze.max(3);
            }
            for (cx, cy) in disc(x, y, SIZE + 0.7) {
                if wall(&self.world.grid, cx, cy) {
                    let hard = info(self.world.grid.mat(cx, cy)).hard as f32;
                    if self.world.break_at(cx, cy, power, c * 50.0, s * 50.0 - 30.0) {
                        slow += hard * 1.7;
                    } else {
                        slow = f32::MAX;
                    }
                }
            }
        }
        let keep = ((v - slow) / v.max(1.0)).max(0.0);
        (b.vx, b.vy) = (b.vx * keep, b.vy * keep);
        (keep == 0.0 || b.speed() < 60.0).then_some(normal)
    }

    // --------------------------------------------------------------- the haul

    /// Whether the ball has bitten into something at a place.
    fn ball_bites(&mut self, b: &mut Ball, x: f32, y: f32) -> bool {
        (b.x, b.y) = (x, y);
        if let Some(i) = self.ball_touches(b) {
            self.mobs[i].note_hit(b.id);
            let m = &self.mobs[i];
            let light = !heavy(m.kind) && m.a.w * m.a.h < 200;
            self.strike(i, HAUL[self.p.tier()].1, 0.0, 0.0, true);
            self.mark_ball(b, true);
            b.go(Way::Bite(Hold::Foe(light)));
            return true;
        }
        let (cx, cy) = (x.floor() as i32, y.floor() as i32);
        let hold = match self.world.grid.body(cx, cy) {
            Some(k) if !self.world.grid.lax[k as usize] => {
                let tied = self.world.bodies[k as usize].as_ref().is_some_and(|b| b.tied);
                Hold::Body(k as usize, !tied && self.world.mass(k as usize) < 3.2)
            }
            _ if wall(&self.world.grid, cx, cy) => Hold::Wall,
            _ => return false,
        };
        self.cues.push(Cue::Stick(x, y));
        self.world.fx.push(Fx::Thud(x, y, 150.0));
        self.mark_ball(b, false);
        let (c, s) = (b.aim.cos(), b.aim.sin());
        if hold == Hold::Wall {
            // What is soft enough gives way, and comes along.
            if info(self.world.grid.mat(cx, cy)).hard < self.p.power() {
                if let Some(k) = self.tear_chunk(x + c * 5.0, y + s * 5.0) {
                    b.go(Way::Bite(Hold::Body(k, true)));
                    return true;
                }
            }
            (b.x, b.y) = (x - c * 2.0, y - s * 2.0);
        }
        b.go(Way::Bite(hold));
        true
    }

    /// Tears a chunk of wall out, as a body of its own.
    fn tear_chunk(&mut self, x: f32, y: f32) -> Option<usize> {
        let (w, h, cells) = self.tear_out(x as i32 - 6, y as i32 - 6, 12, 12, self.p.power())?;
        self.world.add_body(w, h, cells, Place::at(x, y), Vector::ZERO, 0.0, None)
    }

    /// Pulls in what the ball has hold of, or the player to it.
    fn yank_chain(&mut self, b: &mut Ball, hold: Hold) {
        let (px, py) = self.p.a.mid();
        let (dx, dy) = (px - b.x, py - b.y);
        let d = dx.hypot(dy).max(1.0);
        let (c, s) = (dx / d, dy / d);
        // A moment for the chain to go taut.
        let taut = b.t > 4;
        let foe = matches!(hold, Hold::Foe(_)).then(|| self.mobs.iter().position(|m| m.was_hit(b.id) && m.hp > 0.0)).flatten();
        let comes = match hold {
            Hold::Foe(light) => {
                let Some(i) = foe else { return self.send_home(b) };
                let m = &mut self.mobs[i];
                (b.x, b.y) = m.a.mid();
                m.stun = m.stun.max(if light { 36 } else { 6 });
                if light && taut {
                    (m.a.vx, m.a.vy, m.a.ground) = (c * 400.0, s * 400.0 - 15.0, false);
                }
                light
            }
            Hold::Body(k, light) => {
                let Some(o) = self.world.bodies[k].as_mut() else { return self.send_home(b) };
                o.thrown = o.thrown.max(90);
                (b.x, b.y) = (o.pose.x, o.pose.y);
                if light && taut {
                    let (vx, vy) = self.world.velocity(k);
                    self.world.shove(k, b.x, b.y, (c * 360.0 - vx) * 1.2, (s * 360.0 - vy) * 1.2 - 14.0);
                }
                light
            }
            Hold::Wall => false,
        };
        let near = d < if comes { 20.0 } else { 15.0 };
        if !comes && taut {
            if self.p.hang.is_some() {
                self.release();
            }
            let a = &mut self.p.a;
            // Held up by a ledge or a lintel for a while, it lets go.
            b.stuck = if (a.vx.hypot(a.vy)) < 60.0 && b.t > 6 { b.stuck + 1 } else { 0 };
            (a.vx, a.vy, a.ground) = (-c * 380.0, -s * 380.0, false);
            self.p.safe = self.p.safe.max(4);
        }
        if !near && b.t < YANK && b.stuck < 5 {
            return;
        }
        match hold {
            Hold::Foe(true) => {
                if let Some(i) = foe {
                    let a = &mut self.mobs[i].a;
                    (a.vx, a.vy) = (0.0, -60.0);
                    if near && self.p.tier() > 1 {
                        self.strike(i, 1.2, -c * 40.0, -60.0, true);
                    }
                }
            }
            Hold::Body(k, true) => {
                let (vx, vy) = self.world.velocity(k);
                self.world.shove(k, b.x, b.y, -vx * 0.8, -vy * 0.8 - 60.0);
            }
            _ if taut => {
                // Shoulder first into whoever it was, or up on to the ledge.
                let a = &mut self.p.a;
                (a.vx, a.vy) = (a.vx * 0.3, (a.vy * 0.4).min(0.0) - 120.0);
                if let (Some(i), true) = (foe, near) {
                    self.p.a.vx = c * 110.0;
                    self.p.safe = self.p.safe.max(20);
                    self.strike(i, 1.2, -c * 200.0, -60.0, true);
                    self.mobs[i].stun = self.mobs[i].stun.max(24);
                }
            }
            _ => {}
        }
        if near && self.p.tier() == 3 {
            self.burst(b.x, b.y, 36.0, 1.2, Harm::Plain, None);
        }
        (b.vx, b.vy) = (0.0, 0.0);
        self.send_home(b);
    }

    // --------------------------------------------------------------- the way home

    /// Drags the ball back along its chain. After a while nothing stops it.
    fn reel_ball(&mut self, b: &mut Ball) {
        let to = b.bends.first().copied().unwrap_or(self.p.a.mid());
        let (dx, dy) = (to.0 - b.x, to.1 - b.y);
        let d = dx.hypot(dy).max(0.1);
        if b.bends.is_empty() && d < 11.0 {
            (b.vx, b.vy) = (b.vx * 0.3, b.vy * 0.3);
            return b.go(Way::Rest);
        }
        let v = 430.0 * self.p.haste();
        let k = (0.05 + b.t as f32 * 0.02).min(0.4);
        b.vx += (dx / d * v - b.vx) * k;
        b.vy += (dy / d * v - b.vy) * k;
        let free = b.t > REEL || b.stuck > 6;
        if !free {
            b.vy += 700.0 * DT;
        }
        let (mx, my) = (b.vx * DT, b.vy * DT);
        let n = mx.hypot(my).ceil().max(1.0);
        let was = (b.x, b.y);
        let g = &self.world.grid;
        let open = |x: f32, y: f32| free || !disc(x, y, SIZE - 1.0).any(|(cx, cy)| wall(g, cx, cy));
        // One that is in the wall already comes out of it.
        let sunk = !open(b.x, b.y);
        for _ in 0..n as i32 {
            let (sx, sy) = (mx / n, my / n);
            // Straight on, or sliding, or over the edge that is in the way.
            let next = [(sx, sy), (sx, 0.0), (0.0, sy), (sx, -1.5), (dx.signum() * 0.7, -1.0)];
            let Some((x, y)) = next.iter().map(|o| (b.x + o.0, b.y + o.1)).find(|o| sunk || open(o.0, o.1)) else { break };
            (b.x, b.y) = (x, y);
        }
        b.stuck = if (b.x - was.0).hypot(b.y - was.1) < 0.6 && b.t > 3 { b.stuck + 1 } else { b.stuck };
        if b.speed() > 200.0 {
            while let Some(i) = self.ball_touches(b) {
                self.mobs[i].note_hit(b.id);
                self.strike(i, 0.25, 0.0, -30.0, true);
            }
        }
    }

    /// The dead let go of what they held: the ball drops, as a thing.
    pub(crate) fn drop_ball(&mut self) {
        let b = std::mem::take(&mut self.tricks.ball);
        if self.p.class != Class::Flail {
            return;
        }
        let cells = (0..49).map(|i| {
            let (x, y) = ((i % 7 - 3) as f32, (i / 7 - 3) as f32);
            if x.hypot(y) < 3.6 { cell(IRON, (8.0 - x - y).clamp(1.0, 14.0) as u8) } else { 0 }
        });
        let v = Vector::new(b.vx.clamp(-200.0, 200.0), b.vy.clamp(-200.0, 200.0));
        if let Some(s) = self.world.add_body(7, 7, cells.collect(), Place::at(b.x, b.y), v, 0.0, None) {
            self.world.bodies[s].as_mut().unwrap().thrown = 90;
        }
    }
}

/// Hangs from the handle, and sways.
fn dangle(b: &mut Ball, gravity: f32) {
    let was = (b.x, b.y);
    b.x += b.vx * DT;
    b.y += b.vy * DT + 9.0 * gravity * DT;
    let (dx, dy) = (b.x - b.tip.0, b.y - b.tip.1);
    let d = dx.hypot(dy);
    if d > SLACK {
        // Drawn in, not snatched, when it is still some way off.
        let to = SLACK.max(d - 5.0);
        (b.x, b.y) = (b.tip.0 + dx / d * to, b.tip.1 + dy / d * to);
    }
    (b.vx, b.vy) = ((b.x - was.0) / DT * 0.95, (b.y - was.1) / DT * 0.95);
    let v = b.speed();
    if v > 400.0 {
        (b.vx, b.vy) = (b.vx / v * 400.0, b.vy / v * 400.0);
    }
}
