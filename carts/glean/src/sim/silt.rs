//! The fourth act, below the way out: what lives in the Silt, and what
//! waits at the bottom of it with everything you know how to do.

use super::*;

/// How hard a siren draws you, in pixels a second, and from how far.
pub const SIREN_PULL: f32 = 46.0;
pub const SIREN_R: f32 = 200.0;
/// How much of a blow a crab feels on the side it keeps to you.
pub const GUARD: f32 = 0.3;

/// What a foe knows when it decides what to do.
pub(super) struct Sense {
    /// Straight at the player, and the way to walk to reach them.
    pub dir: V2,
    pub hunt: V2,
    pub dist: f32,
    pub sees: bool,
    pub speed: f32,
    pub slow: f32,
    pub scale: f32,
}

/// The move of the last boss that goes with a skill of yours.
pub fn answer(s: Skill) -> Pattern {
    match s {
        Skill::Bolt | Skill::Scatter => Pattern::Fan,
        Skill::Lance => Pattern::Beams,
        Skill::Chain => Pattern::Blink,
        Skill::Mine | Skill::Meteor => Pattern::Rain,
        Skill::Nova => Pattern::Ring,
        Skill::Orbit => Pattern::Spiral,
        Skill::Rush => Pattern::Charge,
        Skill::Glaive => Pattern::Curtain,
        Skill::Totem | Skill::Hound => Pattern::Summon,
        Skill::Vortex | Skill::Spire => Pattern::Grasp,
    }
}

impl Enemy {
    /// Whether an urchin has its spines out.
    pub fn bristling(&self) -> bool {
        self.cool <= 0.0
    }
    /// Whether a crab has its shell to whatever comes from this way.
    pub fn guards(&self, from: V2) -> bool {
        self.kind == Kind::Crab && self.state == 0 && self.frozen <= 0.0 && self.aim.dot(from.norm()) > 0.35
    }
}

impl Sim {
    /// The Gleaner's moves: an answer to every skill you carry, and its own.
    pub fn gleaner_moves(&self) -> Vec<Pattern> {
        let mut out: Vec<Pattern> = Vec::new();
        for s in &self.slots {
            let p = answer(s.skill);
            if !out.contains(&p) {
                out.push(p);
            }
        }
        // Its own come between yours.
        for (k, p) in [Pattern::Dive, Pattern::Tide, Pattern::Slam].into_iter().enumerate() {
            out.insert((2 * k + 1).min(out.len()), p);
        }
        out
    }

    /// The Gleaner falls by thirds. At each it is gone under the floor, and
    /// what it gleaned from the acts above comes up instead: whether it
    /// just did.
    pub(super) fn turn(&mut self, i: usize) -> bool {
        let e = &mut self.enemies[i];
        let mark = e.max_hp * (2 - e.turned.min(2)) as f32 / 3.0;
        if e.kind != Kind::Boss || e.variant != GLEANER || e.turned >= 2 || e.hp > mark {
            return false;
        }
        e.hp = mark;
        e.turned += 1;
        // Into the middle of a dive, whatever it was doing.
        (e.state, e.step, e.t, e.cool) = (1, 1, 1.6, 0.0);
        (e.under, e.lift, e.tell, e.rays) = (true, 0.0, 0.0, 0);
        let (id, pos, turned) = (e.id, e.pos, e.turned);
        self.enemies[i].moves = self.gleaner_moves().iter().position(|&p| p == Pattern::Dive).unwrap_or(0) as u32;
        self.blasts.retain(|b| b.owner != id);
        self.eshots.clear();
        self.events.push(Ev::Turn(pos));
        let gleaned = if turned == 1 {
            [Kind::Dart, Kind::Spitter, Kind::Lancer, Kind::Blinker]
        } else {
            [Kind::Brute, Kind::Weaver, Kind::Husk, Kind::Crab]
        };
        for k in gleaned {
            if self.enemies.len() < MAX_ENEMIES {
                let at = self.spawn_spot(90.0);
                let o = self.make_enemy(k, at, false);
                self.enemies.push(o);
                self.events.push(Ev::Spawn(at));
            }
        }
        true
    }

    /// One frame of a foe of the Silt. Returns how it moves.
    pub(super) fn silt_ai(&mut self, e: &mut Enemy, w: &Sense) -> V2 {
        let pp = self.player.pos;
        match e.kind {
            Kind::Polyp => {
                // In beats, like a jellyfish.
                let beat = (self.stats.time * 4.5 + e.id as f32 * 1.7).sin().max(0.0);
                w.hunt * (w.speed * (0.3 + 1.7 * beat))
            }
            Kind::Crab => match e.state {
                0 => {
                    // It turns its shell to you, but not quickly.
                    let turn = 1.5 * DT * w.slow * self.pace();
                    let off = (w.dir.angle() - e.aim.angle() + 3.0 * PI).rem_euclid(TAU) - PI;
                    e.aim = e.aim.rot(off.clamp(-turn, turn));
                    if w.dist < 42.0 && e.t <= 0.0 {
                        e.state = 1;
                        e.t = 0.65;
                        self.add_threat(e.pos + w.dir * 18.0, 25.0, 15.0 * w.scale, 0.65 / w.slow, e.id);
                        self.events.push(Ev::WindUp(e.pos));
                    }
                    w.hunt * w.speed
                }
                1 => {
                    if e.t <= 0.0 {
                        // Overreached: open until it gathers itself.
                        e.state = 2;
                        e.t = 1.2;
                    }
                    V2::ZERO
                }
                _ => {
                    if e.t <= 0.0 {
                        e.state = 0;
                        e.t = 1.0;
                    }
                    V2::ZERO
                }
            },
            Kind::Angler => match e.state {
                0 => {
                    e.under = true;
                    if e.t <= 0.0 || w.dist < 18.0 {
                        e.state = 1;
                        e.t = 0.7;
                        self.add_threat(e.pos, 27.0, 16.0 * w.scale, 0.7 / w.slow, e.id);
                        self.events.push(Ev::WindUp(e.pos));
                    }
                    w.hunt * w.speed
                }
                1 => {
                    if e.t <= 0.0 {
                        e.under = false;
                        e.state = 2;
                        e.t = 2.4;
                    }
                    V2::ZERO
                }
                _ => {
                    if e.t <= 0.0 {
                        e.under = true;
                        e.state = 0;
                        e.t = 3.4;
                    }
                    w.hunt * (w.speed * 0.25)
                }
            },
            Kind::Urchin => {
                e.cool -= DT * w.slow;
                w.hunt * w.speed
            }
            // The siren.
            _ => match e.state {
                0 => {
                    if w.sees && e.t <= 0.0 && w.dist < SIREN_R - 10.0 {
                        e.state = 1;
                        e.t = 2.6;
                        self.events.push(Ev::WindUp(e.pos));
                    }
                    let side = if e.id.is_multiple_of(2) { 1.0 } else { -1.0 };
                    if !w.sees || w.dist > 150.0 {
                        w.hunt * w.speed
                    } else if w.dist < 80.0 {
                        w.dir * -w.speed
                    } else {
                        w.dir.perp() * (side * w.speed * 0.6)
                    }
                }
                _ => {
                    if w.dist > 16.0 && w.dist < SIREN_R {
                        self.pull += (e.pos - pp).norm() * SIREN_PULL;
                    }
                    if e.t <= 0.0 {
                        e.state = 0;
                        e.t = 2.8;
                        for k in -2..=2 {
                            self.fire(e.pos, w.dir.rot(k as f32 * 0.35) * 70.0, 8.0);
                        }
                        self.events.push(Ev::EnemyShot(e.pos));
                    }
                    V2::ZERO
                }
            },
        }
    }

    /// An urchin that has been hit sheds its spines, if it has any grown.
    pub(super) fn spines(&mut self, i: usize) {
        let e = self.enemies[i];
        if e.kind != Kind::Urchin || e.cool > 0.0 || e.frozen > 0.0 {
            return;
        }
        self.enemies[i].cool = 1.5;
        let a = self.rng.span(0.0, TAU);
        for k in 0..7 {
            self.fire(e.pos, V2::from_angle(a + TAU * k as f32 / 7.0) * 88.0, 8.0);
        }
        self.events.push(Ev::EnemyShot(e.pos));
    }

    /// The moves that came up out of the Silt. Returns the boss's movement
    /// and whether the move is over.
    pub(super) fn silt_move(&mut self, e: &mut Enemy, pat: Pattern, dir: V2, rage: bool, scale: f32, slow: f32) -> (V2, bool) {
        let pp = self.player.pos;
        match pat {
            Pattern::Dive => match e.step % 3 {
                0 => {
                    if e.cool <= 0.0 {
                        e.under = true;
                        e.t = 1.5;
                        e.step += 1;
                        self.events.push(Ev::WindUp(e.pos));
                    }
                    (V2::ZERO, false)
                }
                1 => {
                    // Under the floor, after you, until it is there or tired.
                    if e.t <= 0.0 || pp.dist(e.pos) < 12.0 {
                        e.t = 0.6;
                        e.step += 1;
                        self.add_threat(e.pos, e.r + 24.0, 18.0 * scale, 0.6 / slow, e.id);
                        return (V2::ZERO, false);
                    }
                    (dir * (150.0 * slow * self.pace()), false)
                }
                _ => {
                    if e.t > 0.0 {
                        return (V2::ZERO, false);
                    }
                    e.under = false;
                    let n = if rage { 12 } else { 8 };
                    for k in 0..n {
                        self.fire(e.pos, V2::from_angle(TAU * k as f32 / n as f32 + e.step as f32) * 76.0, 9.0);
                    }
                    self.events.push(Ev::EnemyShot(e.pos));
                    e.step += 1;
                    e.cool = 1.1;
                    (V2::ZERO, e.step >= if rage { 9 } else { 6 })
                }
            },
            Pattern::Tide => {
                if e.cool > 0.0 {
                    return (V2::ZERO, false);
                }
                // A row of shots off one wall, with one way through it.
                let (rw, rh) = (RW as f32 * TILE, RH as f32 * TILE);
                let side = self.rng.range(0, 4);
                let (long, across) = if side < 2 { (rw, rh) } else { (rh, rw) };
                let gap = self.rng.span(0.22, 0.78) * long;
                let speed = across / 4.6;
                let mut at = TILE + 8.0;
                while at < long - TILE - 6.0 {
                    if (at - gap).abs() > 25.0 {
                        let near = TILE + 5.0;
                        let (pos, vel) = match side {
                            0 => (v2(at, near), v2(0.0, speed)),
                            1 => (v2(at, rh - near), v2(0.0, -speed)),
                            2 => (v2(near, at), v2(speed, 0.0)),
                            _ => (v2(rw - near, at), v2(-speed, 0.0)),
                        };
                        self.fire(pos, vel, 9.0);
                    }
                    at += 13.0;
                }
                self.events.push(Ev::EnemyShot(e.pos));
                e.step += 1;
                e.cool = 1.5;
                (V2::ZERO, e.step >= if rage { 4 } else { 3 })
            }
            _ => {
                // GRASP: the floor breaks open in lines that reach for you.
                if e.cool > 0.0 {
                    return (V2::ZERO, false);
                }
                let arms = if rage { 2 } else { 1 };
                for a in -arms..=arms {
                    let d = dir.rot(a as f32 * 0.55);
                    for k in 0..10 {
                        let p = e.pos + d * (e.r + 8.0 + 19.0 * k as f32);
                        if self.solid(p.x, p.y) {
                            break;
                        }
                        self.add_threat(p, 14.0, 14.0 * scale, 0.6 + 0.06 * k as f32, e.id);
                    }
                }
                self.events.push(Ev::WindUp(e.pos));
                e.step += 1;
                e.cool = 1.0;
                (V2::ZERO, e.step >= if rage { 4 } else { 3 })
            }
        }
    }
}
