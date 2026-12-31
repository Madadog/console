//! Four of those who guard the ways down: the Glutton, the Brood Queen, the
//! Worm and the Engine. The Warden, the Smelter and the King are in `foes.rs`.

use crate::bodies::*;
use crate::cells::*;
use crate::foes::{Kind, *};
use crate::maths::*;
use crate::run::*;
use crate::shots::*;
use crate::stuff::*;
use crate::tricks::Effect;

/// How many pieces the worm has behind its head.
pub const PIECES: u32 = 9;
/// Jobs the Engine does before it has to let off steam.
const JOBS: u32 = 3;

impl Run {
    pub(crate) fn lords_decide(&mut self, f: &mut Foe, to: V3, far: f32, off: f32, sees: bool) {
        let kit = f.kit();
        let hurt = f.hp / f.most;
        let phase = (hurt < 0.66) as u32 + (hurt < 0.33) as u32;
        if phase > f.phase {
            f.phase = phase;
            f.wait = f.wait.min(20);
            self.cue(Cue::Roar(f.a.mid(), f.kind));
            if f.kind == Kind::Glutton {
                self.sheds(f);
            }
        }
        let t = |n: u32| (n as f32 * (1.0 - 0.13 * phase as f32)) as u32;
        let rng = self.rng.f();
        let near = off < kit.reach * 0.7 && to.y.abs() < kit.h + 6.0;
        let wind = |f: &mut Foe, run: &mut Run, m: Move, n: u32| {
            f.to(State::Wind(m), n);
            f.at = run.prey().1;
            run.cue(Cue::Wind(f.a.mid(), f.kind));
        };
        match f.kind {
            Kind::Glutton => {
                if !f.a.ground || f.t < 16 {
                    return;
                }
                if f.wait > 0 || !sees {
                    // It has no feet: it goes in hops.
                    return wind(f, self, Move::Flop, t(if far < 50.0 { 34 } else { 24 }));
                }
                f.wait = t(170 + (rng * 80.0) as u32);
                let m = match self.rng.int(0, 4) {
                    0 | 1 if far < 105.0 => Move::Gulp,
                    2 => Move::Surge,
                    _ => Move::Spit,
                };
                wind(f, self, m, t(38));
            }
            Kind::Queen if f.mode == Mode::Hang => {
                if f.since > 60 && to.flat().len() < 12.0 || f.since > 260 {
                    wind(f, self, Move::Pounce, 26);
                    f.at = self.me.p;
                    self.omens.push(Omen { p: self.me.p, t: 40, what: Portent::Mark });
                } else if f.wait == 0 && sees {
                    f.wait = t(70);
                    wind(f, self, Move::Web, 20);
                }
            }
            Kind::Queen => {
                if near && sees && rng < 0.7 {
                    return wind(f, self, Move::Hit, t(kit.wind));
                }
                if f.wait > 0 || !sees {
                    return;
                }
                f.wait = t(140 + (rng * 60.0) as u32);
                let brood = self.places_brood;
                let m = match self.rng.int(0, 5) {
                    0 if brood < 6 => Move::Lay,
                    1 | 2 if self.site.w.cast(f.a.p + V3::UP * f.a.h, V3::UP, 160.0).is_some() => Move::Climb,
                    3 => Move::Web,
                    _ => Move::Spit,
                };
                wind(f, self, m, t(34));
            }
            Kind::Worm => {
                if f.wait > 0 || to.flat().len() > 46.0 {
                    return;
                }
                f.wait = t(120 + (rng * 50.0) as u32);
                // Out where it is, or up against somebody.
                f.tally += 1;
                let m = if f.tally % 3 == 0 { Move::Rear } else { Move::Breach };
                f.home.x = f.a.p.x;
                f.home.z = f.a.p.z;
                let up = v3(f.a.p.x, f.home.y, f.a.p.z);
                self.omens.push(Omen { p: up, t: t(42), what: Portent::Mark });
                self.cue(Cue::Slam(up));
                wind(f, self, m, t(42));
            }
            Kind::Engine => {
                if f.wait > 0 {
                    return;
                }
                f.wait = t(46);
                if f.tally >= JOBS {
                    f.tally = 0;
                    return wind(f, self, Move::Vent, 36);
                }
                f.tally += 1;
                let m = match self.rng.int(0, 6) {
                    0 | 1 => Move::Press,
                    2 => Move::Flames,
                    3 => Move::Gears,
                    4 if self.places_raised < 2 => Move::Hounds,
                    _ => Move::Sparks,
                };
                wind(f, self, m, t(kit.wind));
            }
            _ => {}
        }
    }

    /// The Glutton loses some of itself each time it is worn down.
    fn sheds(&mut self, f: &mut Foe) {
        let k = [1.0, 0.86, 0.72][f.phase.min(2) as usize];
        (f.a.r, f.a.h) = (f.kind.kit().r * k, f.kind.kit().h * k);
        self.site.w.splash(f.a.mid(), 7.0, ACID, 90);
        for side in [-1.0, 1.0] {
            let way = V3::looking(self.yaw + 1.57, 0.0) * side;
            self.spawn(Kind::Slime, f.a.p + way * 6.0 + V3::UP * 4.0);
            let s = self.fresh.last_mut().unwrap();
            s.a.v = way * 70.0 + V3::UP * 60.0;
            (s.awake, s.raised) = (true, true);
        }
    }

    pub(crate) fn lords_do(&mut self, f: &mut Foe, m: Move, harm: f32) {
        let (feet, me) = self.prey();
        let ahead = f.ahead();
        match m {
            Move::Flop => {
                let to = match self.nav.next(f.a.p) {
                    Some((p, _)) if (f.at - f.a.p).len() > 60.0 => (p - f.a.p).flat().unit() * 40.0,
                    _ => (f.at - f.a.p).flat().at_most(62.0),
                };
                f.a.v = lob(f.a.p, f.a.p + to, 46.0, 1.0) + V3::UP * 8.0;
                f.a.ground = false;
                f.to(State::Do(Move::Flop), 160);
            }
            Move::Gulp | Move::Surge | Move::Rear => {
                f.to(State::Do(m), match m { Move::Gulp => 90, Move::Surge => 60, _ => 190 });
                if m == Move::Rear {
                    f.a.p = f.home - V3::UP * 14.0;
                    f.go_by(Mode::Drift);
                    self.cue(Cue::Tear(f.home));
                    self.site.dig(f.home, 6.0, 3);
                }
                self.cue(Cue::Roar(f.a.mid(), f.kind));
            }
            Move::Spit => {
                f.to(State::Rest, 40);
                let from = f.head() + ahead * (f.a.r * 0.7);
                let n = 3 + f.phase * 2;
                for k in 0..n {
                    let o = if k == 0 { V3::ZERO } else { self.rng.ball().flat() * 30.0 };
                    self.shoot(from, lob(from, feet + o, 88.0, 0.8), Shell::Spit, harm * 0.6, false);
                }
                if f.tally > 0 {
                    // And whatever it had swallowed.
                    let mut b = ball(3, BOULDER);
                    b.pos = from + V3::UP * 4.0;
                    b.vel = lob(b.pos, me, 105.0, 1.0);
                    b.thrown = 1.0;
                    b.struck.push(f.id);
                    self.site.bodies.add(b);
                    f.tally = 0;
                }
            }
            Move::Lay => {
                f.to(State::Rest, 40);
                for k in 0..2 + f.phase {
                    let a = k as f32 * 2.1 + f.yaw;
                    let p = f.a.p + v3(a.cos(), 0.0, a.sin()) * 17.0 + V3::UP * 3.0;
                    if self.site.w.free(p - v3(3.5, 0.0, 3.5), p + v3(3.5, 8.0, 3.5)) {
                        self.spawn(Kind::Egg, p);
                    }
                }
            }
            Move::Climb => {
                f.a.v = V3::UP * 60.0;
                f.go_by(Mode::Hang);
                f.wait = 50;
                f.to(State::Go, 0);
            }
            Move::Pounce => {
                f.go_by(Mode::Fly);
                f.a.v = (f.at - f.a.p).unit() * 60.0;
                f.to(State::Do(Move::Flop), 160);
            }
            Move::Breach => {
                f.go_by(Mode::Drift);
                f.a.p = v3(f.home.x, f.home.y - 14.0, f.home.z);
                // Over the player, or through them.
                let to = (feet - f.home).flat();
                let to = to + to.unit() * 34.0;
                f.a.v = lob(f.a.p, f.a.p + to, 48.0, 1.0);
                f.a.v.y = f.a.v.y.max(88.0);
                let t = 2.0 * f.a.v.y / GRAVITY;
                f.a.v = v3(to.x / t, f.a.v.y, to.z / t);
                f.to(State::Do(Move::Breach), 260);
                self.bursts_out(f.home);
            }
            Move::Press => {
                f.to(State::Rest, 30);
                // One where somebody is, and others next to it.
                for k in 0..2 + f.phase {
                    let o = if k == 0 { self.me.v.flat() * 0.4 } else { self.rng.ball().flat() * 46.0 };
                    self.omens.push(Omen { p: feet + o, t: 46 + 14 * k, what: Portent::Press });
                }
            }
            Move::Flames => {
                f.to(State::Do(Move::Flames), 100);
                f.at = (me - f.a.p).flat().unit();
            }
            Move::Gears => {
                f.to(State::Rest, 36);
                for k in 0..1 + f.phase.min(2) as i32 {
                    let mut b = gear();
                    let way = turn((me - f.a.p).flat().unit(), [0.0, 0.4, -0.4][k as usize]);
                    b.pos = f.a.p + way * (f.a.r + 14.0) + V3::UP * 9.0;
                    if !self.site.w.free(b.pos - v3(7.0, 6.0, 7.0), b.pos + v3(7.0, 7.0, 7.0)) {
                        continue;
                    }
                    let side = way.cross(V3::UP).unit();
                    b.rot = M3([way, V3::UP, side * -1.0]);
                    b.vel = way * 105.0;
                    b.spin = side * -14.0;
                    b.thrown = 0.9;
                    b.struck.push(f.id);
                    self.site.bodies.add(b);
                }
                self.cue(Cue::Clang(f.a.mid()));
            }
            Move::Sparks => {
                f.to(State::Rest, 30);
                let from = f.a.mid() + ahead * (f.a.r + 3.0) + V3::UP * 6.0;
                let n = 1 + f.phase as i32;
                for k in -n..=n {
                    self.shoot(from, turn((me - from).unit() * 70.0, k as f32 * 0.35), Shell::Orb, harm * 0.7, false);
                }
            }
            Move::Hounds => {
                f.to(State::Rest, 30);
                for side in [-1.0, 1.0] {
                    let p = f.a.p + ahead * (f.a.r + 7.0) + ahead.cross(V3::UP) * (side * 13.0) + V3::UP;
                    if self.site.w.free(p - v3(4.5, 0.0, 4.5), p + v3(4.5, 10.0, 4.5)) {
                        self.spawn(Kind::Hound, p);
                        let s = self.fresh.last_mut().unwrap();
                        (s.awake, s.raised) = (true, true);
                        (s.hp, s.most) = (s.hp * 0.6, s.most * 0.6);
                    }
                }
            }
            Move::Vent => {
                f.to(State::Do(Move::Vent), 170 - 20 * f.phase);
                self.cue(Cue::Roar(f.a.mid(), f.kind));
            }
            _ => {}
        }
    }

    /// The ground breaks open where the worm comes out or goes in.
    fn bursts_out(&mut self, p: V3) {
        self.cue(Cue::Slam(p));
        self.cue(Cue::Tear(p));
        self.shake += 2.0;
        self.site.dig(p, 7.0, 3);
        self.site.shove(p, 18.0, V3::UP * 85.0, false);
        self.site.knock(p, 14.0);
    }

    pub(crate) fn lords_go_on(&mut self, f: &mut Foe, m: Move, harm: f32, wish: &mut V3) {
        let _ = wish;
        let (feet, me) = self.prey();
        match m {
            Move::Flop => {
                if f.mode == Mode::Fly {
                    f.a.v.y -= GRAVITY * 1.6 * crate::site::DT;
                }
                let down = f.a.v.y < 5.0;
                if !f.hit && down && self.me.off(f.a.mid()) < f.a.r * 1.05 && self.maul(f, harm * 1.2) {
                    f.hit = true;
                    self.me.v += (self.me.p - f.a.p).flat().unit() * 70.0 + V3::UP * 35.0;
                }
                let floor = f.a.ground || f.mode == Mode::Fly && (f.a.landed > 0.0 || self.site.w.solid(f.a.p - V3::UP * 1.5));
                if floor && f.t > 5 || f.t >= f.lasts {
                    let p = f.a.p;
                    self.cue(Cue::Slam(p));
                    self.shake += 2.4;
                    self.site.dig(p, f.a.r * 0.5, 2);
                    self.site.knock(p, 26.0);
                    self.site.shove(p, 30.0, V3::UP * 55.0, false);
                    if f.kind == Kind::Queen {
                        // On its back, and open to anything.
                        f.go_by(Mode::Walk);
                        f.to(State::Dazed, 90);
                    } else {
                        f.stretch = 0.6;
                        if f.phase > 0 {
                            for k in 0..3 {
                                self.ripple(p, turn(f.ahead(), k as f32 * 2.1), 2 + f.phase);
                            }
                        }
                        f.to(State::Rest, 20);
                    }
                }
            }
            Move::Gulp => {
                // It draws in all that lies about, and people too.
                let mouth = f.a.p + V3::UP * (f.a.h * 0.5) + f.ahead() * f.a.r;
                let d = me - mouth;
                if d.len() < 105.0 && self.site.w.sees(mouth + V3::UP * 4.0, me) {
                    self.me.v -= d.flat().unit() * 3.0;
                }
                let mut kegs = 0;
                let list = &mut self.site.bodies.list;
                for b in list.iter_mut().filter(|b| !b.held) {
                    let d = mouth - b.pos;
                    if d.len() < 90.0 {
                        b.vel += d.unit() * 5.0;
                        b.still = 0;
                        b.struck.push(f.id);
                    }
                }
                list.retain(|b| {
                    let gone = !b.held && (mouth - b.pos).len() < f.a.r + 3.0 && b.cells.len() < 500;
                    if gone {
                        kegs += (b.mostly() == KEG) as u32;
                        f.tally += 1;
                    }
                    !gone
                });
                if f.t % 10 == 0 {
                    self.site.knock(mouth + f.ahead() * 14.0, 16.0);
                    self.cue(Cue::Fizz(mouth + f.ahead() * 12.0));
                }
                if kegs > 0 {
                    // That didn't agree with it.
                    self.cue(Cue::Burst(f.a.mid(), 16.0, 0xFFB040));
                    self.cue(Cue::Slam(f.a.mid()));
                    f.hp = (f.hp - f.most * 0.12).max(1.0);
                    return f.to(State::Dazed, 130);
                }
                if !f.hit && self.me.off(mouth) < 5.0 && self.maul(f, harm) {
                    f.hit = true;
                    self.me.v += f.ahead() * 110.0 + V3::UP * 45.0;
                    f.to(State::Rest, 30);
                } else if f.t >= f.lasts {
                    f.to(State::Rest, 36);
                }
            }
            Move::Surge => {
                // Acid runs out from under it, and one jumps over that.
                let r = f.a.r + f.t as f32 * 1.25;
                for k in 0..22 {
                    let a = k as f32 * std::f32::consts::TAU / 22.0 + f.t as f32;
                    let p = f.a.p + v3(a.cos() * r, 1.0, a.sin() * r);
                    if self.site.w.free(p, p + v3(0.1, 0.1, 0.1)) && f.t % 3 == 0 {
                        self.site.w.splash(p, 1.3, ACID, 70);
                    }
                }
                let far = (self.me.p - f.a.p).flat().len();
                if !f.hit && (far - r).abs() < 4.0 && (-6.0..6.0).contains(&(self.me.p.y - f.a.p.y)) && self.maul(f, harm * 0.8) {
                    f.hit = true;
                }
                if f.t >= f.lasts {
                    f.to(State::Rest, 40);
                }
            }
            Move::Breach => {
                f.a.v.y -= GRAVITY * crate::site::DT;
                if !f.hit && self.me.off(f.a.mid()) < f.a.r + 2.0 && self.maul(f, harm) {
                    f.hit = true;
                    self.me.v += f.a.v.flat().unit() * 60.0 + V3::UP * 60.0;
                }
                if f.a.v.y < 0.0 && f.a.p.y < f.home.y - 4.0 {
                    self.bursts_out(v3(f.a.p.x, f.home.y, f.a.p.z));
                    f.go_by(Mode::Under);
                    f.a.v = v3(f.a.v.x * 0.4, -20.0, f.a.v.z * 0.4);
                    f.to(State::Go, 0);
                }
            }
            Move::Rear => {
                // It stands up out of the ground, spits, and then gasps for a
                // while with its mouth open.
                let up = if f.t < 130 { 34.0 } else { 8.0 };
                let sway = v3((f.t as f32 * 0.05).sin(), 0.0, (f.t as f32 * 0.037).cos()) * 7.0;
                let to = v3(f.home.x, f.home.y + up, f.home.z) + sway;
                f.a.v = (to - f.a.p) * 3.4;
                f.yaw += turn_to(f.yaw, (me - f.a.p).yaw()).clamp(-0.06, 0.06);
                if f.t > 40 && f.t < 125 && f.t % (26 - 4 * f.phase) == 0 {
                    let from = f.a.mid() + (me - f.a.mid()).unit() * 9.0;
                    let v = lob(from, feet + self.rng.ball().flat() * 14.0, 105.0, 0.8);
                    self.shoot(from, v, Shell::Spit, harm * 0.7, false);
                }
                if f.t == 60 && f.phase > 0 {
                    self.shake += 2.0;
                    self.bring_down(3 + 2 * f.phase);
                }
                if f.t == 8 && self.me.off(f.home) < 10.0 && self.maul(f, harm) {
                    self.me.v.y = 75.0;
                }
                if f.t >= f.lasts {
                    // Lies there with its mouth open.
                    f.a.v = V3::ZERO;
                    f.to(State::Dazed, 110);
                }
            }
            Move::Flames => {
                // Down the room in a line that turns, out of the floor.
                let way = turn(f.at, (f.t as f32 / 100.0 - 0.5) * 1.1 * if f.id % 2 == 0 { 1.0 } else { -1.0 });
                for lane in [-0.5, 0.0, 0.5] {
                    let way = turn(way, lane);
                    if f.t < 24 {
                        continue;
                    }
                    for k in 0..8 {
                        let p = f.a.p + way * (f.a.r + 6.0 + (k as f32 + self.rng.f()) * 11.0) + V3::UP * 2.5;
                        if f.t % 2 == 0 && self.site.w.get(cell(p)) == AIR {
                            self.site.w.splash(p, 1.8, FIRE, 150);
                        }
                    }
                    let d = (self.me.p - f.a.p).flat();
                    let on = d.dot(way);
                    if on > f.a.r && on < 100.0 && (d - way * on).len() < 5.0 && self.me.p.y - f.a.p.y < 9.0 && self.maul(f, harm * 0.7) {
                        self.ail_me(Effect::Burn, 70);
                    }
                }
                if f.t >= f.lasts {
                    f.to(State::Rest, 30);
                }
            }
            Move::Vent => {
                if f.t % 4 == 0 {
                    for side in [-1.0, 1.0] {
                        let p = f.a.p + V3::UP * f.a.h + f.ahead().cross(V3::UP) * (side * 8.0);
                        self.site.w.splash(p + V3::UP * 3.0, 3.0, STEAM, 120);
                    }
                }
                if f.t >= f.lasts {
                    f.to(State::Rest, 20);
                }
            }
            _ => {
                if f.t >= f.lasts {
                    f.to(State::Rest, 30);
                }
            }
        }
    }

    /// Where the worm has been, for what follows its head.
    pub(crate) fn trails(&mut self) {
        let Some(f) = self.foes.iter_mut().find(|f| f.kind == Kind::Worm) else { return self.trail.clear() };
        if f.state == State::Rest || f.state == State::Dazed || matches!(f.state, State::Do(Move::Rear)) {
            // Back below, once it has its breath again.
            if f.mode == Mode::Drift && f.state != State::Do(Move::Rear) {
                f.a.v = V3::ZERO;
                if f.t + 4 >= f.lasts {
                    f.go_by(Mode::Under);
                    f.a.v = V3::UP * -50.0;
                    f.to(State::Go, 0);
                }
            }
        }
        let d = f.a.v;
        let p = f.a.p;
        let last = self.trail.front().copied();
        // By how far it went, so that the pieces keep their distance.
        let step = last.map_or(1.0, |l| (l.0 - p).len());
        if step > 1.0 {
            let n = (step / 1.15) as usize;
            let from = last.unwrap().0;
            for k in 1..=n.min(12) {
                self.trail.push_front((from.mix(p, k as f32 / n.max(1) as f32), d));
            }
        } else if last.is_none() {
            self.trail.push_front((p, d));
        }
        while self.trail.len() < (PIECES as usize + 1) * 9 + 1 {
            let q = self.trail.back().map_or(p, |b| b.0);
            self.trail.push_back((q - V3::UP * 1.15, V3::UP));
        }
        self.trail.truncate((PIECES as usize + 1) * 9 + 1);
    }
}

/// A wheel with teeth, on its edge.
fn gear() -> Body {
    let mut cells = Vec::new();
    for y in -7i32..=7 {
        for x in -7i32..=7 {
            let r = ((x * x + y * y) as f32).sqrt();
            let a = (y as f32).atan2(x as f32) * 8.0 / std::f32::consts::TAU;
            if r < 5.6 && r > 1.4 || r < 7.6 && r > 1.4 && (a - a.floor()) < 0.5 {
                for z in -1..=1 {
                    cells.push(([x as i16, y as i16, z as i16], IRON));
                }
            }
        }
    }
    Body::new(cells)
}
