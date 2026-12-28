//! Plays by itself: rings the chimes, opens what is on the way, beats the
//! guardian and goes on down. For the title screen, and to see whether the
//! dungeon can be finished.

use crate::foes::{Act, Kind};
use crate::gen::{Thing, CHIMES};
use crate::hero::*;
use crate::maths::*;
use crate::nav::*;
use crate::run::*;
use crate::stuff::*;

#[derive(Default)]
pub struct Bot {
    flow: Flow,
    goal: Option<V3>,
    looked: u32,
    /// Where it was a while ago, to notice that it is stuck.
    was: V3,
    stuck: u32,
    yaw: f32,
    pitch: f32,
    left: Vec<usize>,
    floor: Option<usize>,
    turn: u32,
    /// There is no way to the goal but through things.
    lost: bool,
}

impl Bot {
    fn goal(&mut self, r: &Run) -> Option<V3> {
        let near = |p: V3| (p - r.me.p).len();
        // Worth a detour, if there is a way.
        let of = |want: &dyn Fn(Thing) -> bool, left: &[usize]| {
            (0..r.things.len())
                .filter(|&k| !r.things[k].2 && want(r.things[k].0) && !left.contains(&k))
                .min_by(|&a, &b| near(r.things[a].1).total_cmp(&near(r.things[b].1)))
        };
        if r.won {
            return Some(r.things.last()?.1);
        }
        if let Some(b) = r.boss {
            return r.foes.iter().find(|f| f.id == b).map(|f| f.a.p);
        }
        let k = of(&|t| matches!(t, Thing::Chime(_) | Thing::Chest | Thing::Shrine), &self.left);
        if r.chimes_left() > 0 || k.is_some() {
            // If all is out of reach, then through the rock to a chime.
            let any = of(&|t| matches!(t, Thing::Chime(_)), &[]);
            return k.or(any).map(|k| r.things[k].1);
        }
        r.rooms.last().map(|h| h.middle())
    }

    pub fn play(&mut self, r: &Run) -> Input {
        let mut i = Input { yaw: self.yaw, pitch: self.pitch, ..Input::default() };
        if self.floor != Some(r.n) || r.tick == 0 {
            *self = Bot { floor: Some(r.n), yaw: r.yaw, ..Bot::default() };
        }
        self.turn += 1;
        if let Phase::Choose(o) = r.phase {
            // What suits it, else the first.
            let best = match r.hero.calling {
                Calling::Hunter => Boon::Grace,
                Calling::Singer => Boon::Wit,
                _ => Boon::Might,
            };
            i.choose = if self.turn % 40 == 0 { 1 + o.iter().position(|&b| b == best || b == Boon::Skin).unwrap_or(0) } else { 0 };
            return i;
        }
        if r.phase != Phase::Play {
            return i;
        }
        let me = r.me.p;
        self.looked += 1;
        if self.looked % 30 == 1 {
            self.lost = false;
            for _ in 0..6 {
                self.goal = self.goal(r);
                let Some(g) = self.goal else { break };
                self.flow.fill(&r.ground, g, 600);
                let there = (0..9).any(|k| self.flow.at(me + v3((k % 3 - 1) as f32 * 2.0, 0.0, (k / 3 - 1) as f32 * 2.0)) != FAR);
                if there {
                    self.lost = false;
                    break;
                }
                self.lost = true;
                // No way there: a room that is hidden, or was buried.
                match (0..r.things.len()).find(|&k| r.things[k].1 == g) {
                    Some(k) if !self.left.contains(&k) => self.left.push(k),
                    _ => break,
                }
            }
            if (me - self.was).flat().len() < 3.0 && self.goal.is_some() {
                self.stuck += 1;
            } else {
                self.stuck = 0;
            }
            self.was = me;
            // A thing that can't be got to is not worth more time.
            if self.stuck > 12 {
                if let Some(k) = (0..r.things.len()).find(|&k| Some(r.things[k].1) == self.goal) {
                    self.left.push(k);
                }
                self.stuck = 0;
            }
        }

        let eye = r.eye();
        let foe = r.foes.iter().filter(|f| f.act != Act::Sleep || (f.a.p - me).len() < 24.0)
            .filter(|f| (f.a.p - me).len() < 50.0 && r.world.sees(eye, f.a.mid()))
            .min_by(|a, b| (a.a.p - me).len().total_cmp(&(b.a.p - me).len()));
        let kind = r.hero.weapon();
        let far = matches!(kind, crate::items::Kind::Bow | crate::items::Kind::Fork);
        let mut want = V3::ZERO;
        let hurt = r.hero.hp < r.hero.most_hp() * 0.45;
        i.drink = hurt && self.turn % 30 == 0;
        let aim = |s: &mut Bot, at: V3, quick: f32| {
            let d = at - eye;
            s.yaw += turn_to(s.yaw, d.yaw()).clamp(-quick, quick);
            let p = d.y.atan2(d.flat().len());
            s.pitch += (p - s.pitch).clamp(-quick, quick);
            turn_to(s.yaw, d.yaw()).abs() < 0.12
        };
        if let Some(f) = foe {
            let to = f.a.p - me;
            let d = to.flat().len();
            let speed = if far { 80.0 } else { 1e6 };
            let on = aim(self, f.a.mid() + f.a.v.flat() * (d / speed), 0.16);
            let reach = if far { 70.0 } else { crate::items::make(kind).reach + f.a.r - 1.5 };
            let boss = f.kind == Kind::Guardian;
            let side = v3(-to.z, 0.0, to.x).unit() * if self.turn / 90 % 2 == 0 { 1.0 } else { -1.0 };
            want = if far {
                if d < 16.0 { to.flat().unit() * -1.0 + side * 0.6 } else if d > 40.0 { to.flat().unit() } else { side }
            } else if d > reach * 0.8 {
                if d < 14.0 || (f.a.p.y - me.y).abs() < 3.0 && d < 30.0 { to.flat().unit() } else { r.flow_to(&mut self.flow, f.a.p) }
            } else {
                side * 0.5
            };
            i.strike = on && d < reach;
            // Out of the way of what is coming.
            let coming = f.act == Act::Wind && d < 13.0 && f.t + 12 > crate::foes::kit(f.kind).wind && f.kind != Kind::Archer;
            let shot = r.shots.iter().any(|s| !s.mine && (s.p - r.me.mid()).len() < 9.0);
            let ring = r.rings.iter().any(|g| ((me - g.at).flat().len() - g.r).abs() < 5.5);
            let fall = r.falls.iter().any(|g| (g.1 - me).flat().len() < 5.0);
            i.jump = ring || f.act == Act::Strike && boss && self.turn % 40 == 0;
            // It isn't perfect: now and then it doesn't see it coming.
            i.dodge = (coming || shot || fall) && hash(self.turn as i32 / 40, 3, 5) % 3 != 0;
            if i.dodge {
                want = side;
            }
            i.sing = r.sung == 0 && on && (r.held.is_some() || r.hero.breath > r.hero.most_breath() * 0.4) && self.turn % 20 == 0;
            let pick = |s: Song| SONGS.iter().position(|&x| x == s).unwrap_or(0) + 1;
            let songs = r.hero.songs;
            i.song = if hurt && songs >= 5 {
                pick(Song::Mend)
            } else if d < 11.0 {
                pick(Song::Shove)
            } else if songs >= 7 && self.turn / 200 % 2 == 0 {
                pick(Song::Downfall)
            } else if songs >= 3 && d > 14.0 {
                pick(Song::Ember)
            } else {
                pick(Song::Grip)
            };
            if r.held.is_some() {
                i.song = 0;
                i.strike = false;
            }
        } else {
            i.sing = r.held.is_some() && self.turn % 20 == 0;
            if let Some(g) = self.goal {
                let way = self.flow.way(&r.ground, me);
                let straight = (g - me).flat();
                want = if straight.len() < 5.0 || way == V3::ZERO { straight.unit() } else { way };
                // What is in the way may lie at its feet.
                let low = if self.stuck > 1 || self.lost { [1.0, 7.0, 3.0][(self.turn / 50 % 3) as usize] } else { 1.0 };
                aim(self, eye + want * 10.0 - v3(0.0, low, 0.0), 0.12);
                if self.stuck > 1 || self.lost {
                    // Through it, or over it, or round it.
                    i.jump = self.turn % 25 == 0;
                    i.strike = true;
                    let s = v3(-want.z, 0.0, want.x) * if self.stuck % 2 == 0 { 0.8 } else { -0.8 };
                    want = if self.stuck > 1 && self.turn / 40 % 3 == 0 { s } else { want };
                } else if r.me.bumped {
                    i.jump = self.turn % 30 == 0;
                }
            }
            if let Some(d) = r.faced() {
                if let Loot::Gear(it) = &r.drops[d].what {
                    let now = r.hero.gear[it.kind.slot()].as_ref();
                    // It stays with the kind of weapon it knows.
                    let fits = !it.kind.weapon() || it.kind == kind;
                    let better = now.is_none_or(|n| it.score() > n.score());
                    i.act = fits && better;
                    i.scrap = !i.act;
                }
            } else {
                i.act = self.turn % 10 == 0;
            }
        }
        // Not into lava.
        let ahead = me + want * 4.0;
        for y in [-1.0, 1.0] {
            if r.world.at(ahead + v3(0.0, y, 0.0)) == LAVA && r.me.ground && foe.is_some() {
                want = want * -0.6;
                break;
            }
        }
        i.yaw = self.yaw;
        i.pitch = self.pitch;
        let (a, s) = (V3::looking(self.yaw, 0.0), V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0));
        i.ahead = want.dot(a);
        i.side = want.dot(s);
        i
    }
}

impl Run {
    /// The way to somewhere else than where the player is.
    fn flow_to(&self, f: &mut Flow, to: V3) -> V3 {
        if self.tick % 20 == 0 {
            f.fill(&self.ground, to, 60);
        }
        f.way(&self.ground, self.me.p)
    }
}

/// How far a bot has come, for whoever watches.
pub fn progress(r: &Run) -> usize {
    r.n * (CHIMES + 1) + CHIMES - r.chimes_left()
}
