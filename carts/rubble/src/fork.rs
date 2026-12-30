//! A second copy of a run, a moment ahead of the real one.
//!
//! What a player presses counts when it has been to whoever's game it is and
//! back. A fork is a copy that has it already: it goes by the same rules, with
//! their keys as they press them, and with the others going on as they were. It
//! is what they see, so that all they do is answered at once: blows, shots, what
//! they dig, and how foes take it.
//!
//! The others do what they like, so sooner or later it is wrong. The real run is
//! compared with what the fork held then, and when that isn't the same, a new
//! copy is taken. It has the last keys to go through before it can be shown,
//! which is spread over a few ticks.

use crate::party::SEATS;
use crate::sim::*;
use rapier2d::prelude::*;
use std::collections::VecDeque;
use std::ops::{Deref, DerefMut};

/// Ticks that a new copy goes in one, and after how many it is time for one
/// even if nothing seems wrong: only what matters most is compared.
const HASTE: usize = 3;
const STALE: u32 = 40;
/// The most keys that can be on their way.
const FAR: usize = 40;
/// How far off, in cells, a body and a foe may be.
const SLIGHT: (f32, f32) = (0.5, 1.5);
/// How much of a mistake is still shown a tick later, and from how many cells
/// on it isn't hidden.
const FADE: f32 = 0.86;
const LEAP: f32 = 48.0;

/// What is compared: the player, their health, what flies, and the foes.
struct Mark {
    at: (f32, f32),
    hp: f32,
    shots: usize,
    foes: Vec<(f32, f32, f32)>,
}

impl Mark {
    fn of(r: &Run, turn: usize) -> Mark {
        let p = r.whereabouts(turn).0;
        Mark {
            at: (p.a.x, p.a.y),
            hp: p.hp,
            shots: r.shots.len(),
            foes: r.mobs.iter().map(|m| (m.a.x, m.a.y, m.hp)).collect(),
        }
    }

    fn is_like(&self, o: &Mark) -> bool {
        let near = |a: (f32, f32), b: (f32, f32), k: f32| (a.0 - b.0).abs() < k && (a.1 - b.1).abs() < k;
        near(self.at, o.at, SLIGHT.0)
            && self.hp == o.hp
            && self.shots == o.shots
            && self.foes.len() == o.foes.len()
            && self.foes.iter().zip(&o.foes).all(|(a, b)| near((a.0, a.1), (b.0, b.1), SLIGHT.1) && a.2 == b.2)
    }
}

/// A copy, and what it held after each of the keys that are on their way.
struct Copy {
    run: Box<Run>,
    looks: VecDeque<Mark>,
    age: u32,
}

#[derive(Default)]
pub(crate) struct Fork {
    seat: usize,
    /// The keys on their way, the oldest first.
    keys: VecDeque<Input>,
    live: Option<Copy>,
    /// The one being made, and how many of `keys` it has gone through.
    next: Option<(Copy, usize)>,
    /// How far from their places in `live` the player and the foes are shown, so
    /// that they needn't jump.
    pub off: (f32, f32),
    pub slips: Vec<(f32, f32)>,
    /// Ticks to leave it be, after a copy that came to nothing.
    rest: u32,
    /// Where the foes in `live` really are while they are drawn elsewhere.
    places: Vec<(f32, f32)>,
    /// Copies made so far.
    pub made: u32,
}

impl Copy {
    /// Goes a tick on. `false` if this is no good any more.
    fn go(&mut self, seat: usize, key: &Input, others: &[Input; SEATS]) -> bool {
        let mut all = *others;
        // Going in, and taking things on, has to wait for the real run.
        all[seat] = Input { enter: false, ..*key };
        self.run.tick_all(&all);
        let Some(turn) = self.run.turn_of(seat) else { return false };
        self.looks.push_back(Mark::of(&self.run, turn));
        self.run.whereabouts(turn).1 == State::Play && self.run.bound.is_none() && !self.run.is_won()
    }
}

impl Fork {
    pub fn drop(&mut self) {
        (self.live, self.next, self.off) = (None, None, (0.0, 0.0));
        self.keys.clear();
        self.slips.clear();
    }

    pub fn run(&mut self) -> Option<&mut Box<Run>> {
        self.live.as_mut().map(|c| &mut c.run)
    }

    /// Follows a tick of the real run. `keys` are those of the player in `seat`
    /// that it hasn't seen yet, and `others` what everyone was doing in it.
    pub fn follow(&mut self, real: &Run, seat: usize, keys: impl Iterator<Item = Input>, others: &[Input; SEATS]) {
        let keys: VecDeque<Input> = keys.collect();
        if seat != self.seat || keys.len() > FAR || keys.is_empty() {
            self.drop();
            self.seat = seat;
            if keys.is_empty() || keys.len() > FAR {
                return;
            }
        }
        // They go on as they are, but press nothing again.
        let others = others.map(|i| Input { jump: false, dodge: false, special: false, enter: false, tool: false, swap: false, ..i });
        // One came, and some were used up.
        let used = (self.keys.len() + 1).saturating_sub(keys.len());
        let key = *keys.back().unwrap();
        self.keys = keys;
        let Some(turn) = real.turn_of(seat).filter(|t| real.whereabouts(*t).1 == State::Play) else { return self.drop() };
        self.rest = self.rest.saturating_sub(1);

        if let Some(mut c) = self.live.take() {
            c.age += 1;
            let was = c.looks.drain(..used.min(c.looks.len())).last();
            let right = was.is_none_or(|w| w.is_like(&Mark::of(real, turn)));
            if self.next.is_none() && (!right || c.age > STALE) {
                self.renew(real);
            }
            if c.go(seat, &key, &others) {
                let turn = c.run.turn_of(seat).unwrap_or(0);
                c.run.face(turn);
                self.live = Some(c);
            }
        } else if self.next.is_none() {
            self.renew(real);
        }
        if let Some((mut c, mut done)) = self.next.take() {
            if c.age > 0 {
                // What the real run has used up since, this one has gone through
                // or will never need to.
                if used > done {
                    return self.renew(real);
                }
                c.looks.drain(..used);
                done -= used;
            }
            c.age += 1;
            let mut fit = true;
            for _ in 0..HASTE {
                if done < self.keys.len() && fit {
                    fit = c.go(seat, &self.keys[done], &others);
                    done += 1;
                }
            }
            if fit && done < self.keys.len() {
                self.next = Some((c, done));
            } else if fit {
                self.take_over(c);
            } else {
                self.rest = 12;
            }
        }
        for o in self.slips.iter_mut().chain([&mut self.off]) {
            *o = (o.0 * FADE, o.1 * FADE);
        }
    }

    fn renew(&mut self, real: &Run) {
        if self.rest > 0 {
            return;
        }
        self.made += 1;
        self.next = Some((Copy { run: Box::new(real.clone()), looks: VecDeque::new(), age: 0 }, 0));
    }

    /// Gets `live` ready to be drawn in place of the real run, or puts it back
    /// after that. The others are drawn as they really were last: where they
    /// will be is anyone's guess.
    pub fn dress(&mut self, real: &mut Run) {
        let Some(c) = &mut self.live else { return };
        for s in (0..SEATS).filter(|s| *s != self.seat) {
            c.run.swap_pal(real, s);
        }
        if self.places.is_empty() {
            self.places = c.run.mobs.iter().map(|m| (m.a.x, m.a.y)).collect();
            for (m, o) in c.run.mobs.iter_mut().zip(&self.slips) {
                (m.a.x, m.a.y) = (m.a.x + o.0, m.a.y + o.1);
            }
        } else {
            for (m, o) in c.run.mobs.iter_mut().zip(self.places.drain(..)) {
                (m.a.x, m.a.y) = o;
            }
        }
    }

    /// Shows the new copy from now on, everything first where it was.
    fn take_over(&mut self, mut c: Copy) {
        c.age = 0;
        if let Some(turn) = c.run.turn_of(self.seat) {
            c.run.face(turn);
        }
        let mut slips = vec![(0.0, 0.0); c.run.mobs.len()];
        if let Some(old) = &self.live {
            let small = |v: (f32, f32)| if v.0.hypot(v.1) > LEAP { (0.0, 0.0) } else { v };
            if let (Some(a), Some(b)) = (old.looks.back(), c.looks.back()) {
                self.off = small((self.off.0 + a.at.0 - b.at.0, self.off.1 + a.at.1 - b.at.1));
            }
            let (from, to) = (&old.run.mobs, &c.run.mobs);
            for (i, m) in to.iter().enumerate() {
                // Mostly each is still at its place in the list.
                let far = |k: usize| (from[k].a.x - m.a.x).hypot(from[k].a.y - m.a.y);
                let same = |k: &usize| from.get(*k).is_some_and(|o| o.kind == m.kind);
                let k = Some(i).filter(|k| same(k) && far(*k) < 16.0).or_else(|| (0..from.len()).filter(same).min_by(|a, b| far(*a).total_cmp(&far(*b))));
                if let Some(k) = k {
                    let was = self.slips.get(k).copied().unwrap_or_default();
                    slips[i] = small((was.0 + from[k].a.x - m.a.x, was.1 + from[k].a.y - m.a.y));
                }
            }
        }
        self.slips = slips;
        self.live = Some(c);
    }
}

/// Rapier's world, which can be copied.
pub struct Physics(pub PhysicsWorld);

impl Deref for Physics {
    type Target = PhysicsWorld;
    fn deref(&self) -> &PhysicsWorld {
        &self.0
    }
}

impl DerefMut for Physics {
    fn deref_mut(&mut self) -> &mut PhysicsWorld {
        &mut self.0
    }
}

impl Clone for Physics {
    fn clone(&self) -> Physics {
        let w = &self.0;
        // The pipelines and the solver only hold room to work in.
        Physics(PhysicsWorld {
            gravity: w.gravity,
            integration_parameters: w.integration_parameters,
            physics_pipeline: PhysicsPipeline::new(),
            collision_pipeline: CollisionPipeline::new(),
            islands: w.islands.clone(),
            broad_phase: w.broad_phase.clone(),
            narrow_phase: w.narrow_phase.clone(),
            bodies: w.bodies.clone(),
            colliders: w.colliders.clone(),
            impulse_joints: w.impulse_joints.clone(),
            multibody_joints: w.multibody_joints.clone(),
            soft_bodies: w.soft_bodies.clone(),
            ccd_solver: CCDSolver::new(),
        })
    }
}

#[cfg(test)]
mod tests {
    use crate::sim::*;
    use super::*;
    use crate::gen::*;
    use crate::party::SEATS;
    use std::time::Instant;

    /// A copy goes the same way as the run it is of.
    #[test]
    fn a_copy_goes_the_same_way() {
        for deep in [0, 6] {
            let mut run = if deep > 0 { Run::on(Floor::new(3, deep, FIRST), Class::Sword) } else { Run::new(3, Class::Sword) };
            run.join(1, 77, Class::Bow);
            let mut bot = crate::bot::Bot::new(true);
            let (mut copying, mut ticking) = (0.0, 0.0);
            for k in 0..40 {
                let from = Instant::now();
                let mut copy = run.clone();
                copying += from.elapsed().as_secs_f64();
                for _ in 0..15 {
                    let mut keys = [Input::default(); SEATS];
                    keys[0] = bot.think(&run);
                    let from = Instant::now();
                    run.tick_all(&keys);
                    ticking += from.elapsed().as_secs_f64();
                    copy.tick_all(&keys);
                    assert_eq!(run.imprint(), copy.imprint(), "after {k} copies");
                }
            }
            println!("layer {deep}: a copy {:.2} ms, a tick {:.2} ms", copying * 1000.0 / 40.0, ticking * 1000.0 / 600.0);
        }
    }

    /// With keys that take 9 ticks to come round and somebody else about, what
    /// is shown is nearly always what happens.
    #[test]
    fn a_fork_shows_what_will_happen() {
        const LATE: usize = 9;
        for (deep, class) in [(0, Class::Sword), (3, Class::Bow), (4, Class::Flail), (5, Class::Mason), (3, Class::Pick), (2, Class::Dagger)] {
            let mut run = if deep > 0 { Run::on(Floor::new(3, deep, FIRST), class) } else { Run::new(3, class) };
            run.join(1, 77, class);
            let mut bots = [crate::bot::Bot::new(true), crate::bot::Bot::new(true)];
            let mut fork = Fork::default();
            let mut sent: VecDeque<Input> = VecDeque::new();
            let mut seen: VecDeque<((f32, f32), Vec<f32>, (f32, f32))> = VecDeque::new();
            let (mut off, mut idle, mut hurt, mut n, mut bad) = (0.0, 0.0, 0.0, 0, 0);
            let mut spent = 0.0;
            for _ in 0..1200 {
                run.each(|r| r.p.hp = r.p.max_hp);
                // What they see is what they go by.
                let at = |r: &mut Run, bot: &mut crate::bot::Bot, seat: usize| {
                    let was = r.party_turn();
                    r.face(r.turn_of(seat).unwrap());
                    let k = if r.state == State::Play { bot.think(r) } else { Input::default() };
                    r.face(was);
                    Input { enter: false, ..k }
                };
                let mut keys = [Input::default(); SEATS];
                keys[0] = at(&mut run, &mut bots[0], 0);
                let mine = match fork.run() {
                    Some(r) => at(r, &mut bots[1], 1),
                    None => at(&mut run, &mut bots[1], 1),
                };
                sent.push_back(mine);
                if sent.len() > LATE {
                    keys[1] = sent.pop_front().unwrap();
                }
                run.face(0);
                run.tick_all(&keys);
                let from = Instant::now();
                fork.follow(&run, 1, sent.iter().copied(), &keys);
                spent += from.elapsed().as_secs_f64();
                let look = Mark::of(&run, run.turn_of(1).unwrap());
                let health = |r: &Run| r.mobs.iter().map(|m| m.hp).collect::<Vec<_>>();
                let shown = fork.run().map(|r| (Mark::of(r, r.turn_of(1).unwrap()).at, health(r)));
                let none = shown.is_none();
                let (a, h) = shown.unwrap_or((look.at, health(&run)));
                seen.push_back((a, h, look.at));
                if seen.len() > LATE {
                    let (a, h, was) = seen.pop_front().unwrap();
                    bad += none as i32;
                    n += 1;
                    let d = |p: (f32, f32)| (p.0 - look.at.0).hypot(p.1 - look.at.1).min(50.0);
                    (off, idle) = (off + d(a), idle + d(was));
                    let sum = |h: &[f32]| h.iter().sum::<f32>();
                    hurt += (sum(&h) - sum(&health(&run))).abs().min(200.0);
                }
            }
            println!("{class:?} on {deep}: off by {:.2} instead of {:.2}, health {:.2}, {} copies, none for {bad} of {n}, {:.2} ms", off / n as f32, idle / n as f32, hurt / n as f32, fork.made, spent * 1000.0 / 1200.0);
            assert!(off * 6.0 < idle && hurt < n as f32 * 8.0 && fork.made < 400, "{class:?} on {deep}");
        }
    }
}
