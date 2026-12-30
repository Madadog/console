//! Where a player will be once what they press has come round: only by how they
//! move themselves, and without touching the world. See `ahead.rs`.

use crate::player::Did;
use crate::sim::*;

impl Run {
    /// Where whoever's turn it is will be after some more keys, as far as only
    /// they matter, where they were just before the last of those, and what the
    /// last will do that can be heard.
    pub(crate) fn foresee<'a>(&self, keys: impl Iterator<Item = &'a Input>) -> (Player, (f32, f32), Did) {
        let (mut p, mut did) = (self.p.clone(), Did::default());
        let mut before = (p.a.x, p.a.y);
        let armed = !matches!(p.class, Class::Flail | Class::Mason) && !self.spear_out();
        for inp in keys {
            before = (p.a.x, p.a.y);
            p.heed(inp, p.a.mid());
            did = p.stride(inp);
            p.dash();
            if inp.special && p.has_special() {
                p.special_wait = p.special_cooldown();
                p.throw_oneself();
            }
            if armed {
                did.swing = p.go_through_the_motions(inp);
            }
            p.sink_or_step(inp, self.world.floor.gravity());
            let (vy, was) = (p.a.vy, p.a.ground);
            p.travel(&self.world);
            if p.a.ground && !was && vy > 90.0 {
                p.landed = 8;
            }
            p.quake &= !p.a.ground;
        }
        (p, before, did)
    }
}

impl Player {
    /// `Run::blade` without anything that comes of it. `true` when the blow, or
    /// the arrow, goes off.
    fn go_through_the_motions(&mut self, inp: &Input) -> bool {
        let (windup, swing, recover) = self.timing();
        if self.dodge > 0 || self.step > 0 || self.quake || self.pour > 0 {
            return false;
        }
        if self.swing.is_none() && inp.attack {
            self.begin_swing(0);
        }
        let Some(mut sw) = self.swing else { return false };
        sw.t += 1;
        let mut off = sw.t == windup;
        if self.class.shoots() {
            if sw.t <= windup {
                sw.angle = self.aim;
                off |= !inp.attack && self.class == Class::Bow && sw.t * 3 > windup;
                sw.t = if off { windup } else { sw.t };
            }
        } else if off && self.a.ground {
            self.a.vx += sw.angle.cos() * 60.0;
        }
        self.swing = (sw.t < windup + swing + recover).then_some(sw);
        if self.swing.is_none() && !self.class.shoots() {
            self.combo.1 = 24;
        }
        // A staff has other sounds.
        off && self.class != Class::Staff
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gen::hash;

    /// Someone who runs about and tries everything.
    fn keys(t: i32) -> Input {
        let n = |every: i32, salt: u32| hash(t / every, 0, salt);
        Input {
            walk: n(35, 1) as i32 % 3 - 1,
            jump: t % 23 == 0,
            jump_held: t % 23 < n(23, 2) as i32 % 20,
            attack: n(50, 3).is_multiple_of(2),
            special: t % 211 == 60,
            dodge: t % 97 == 40,
            down: n(40, 4).is_multiple_of(9),
            aim: Some(((n(60, 5) % 4000) as f32, (n(60, 6) % 400) as f32)),
            ..Input::default()
        }
    }

    /// Mostly, what is foreseen 9 ticks ahead is what happens. Now and then a
    /// foe or a stone gets in the way, or a blow holds everything still.
    #[test]
    fn what_is_foreseen_comes_true() {
        const LATE: i32 = 9;
        for (k, class) in CLASSES.into_iter().enumerate() {
            let mut run = Run::new(k as u32 + 1, class);
            let mut guess = std::collections::VecDeque::new();
            let (mut near, mut far, mut idle, n) = (0, 0.0, 0.0, 900);
            for t in 0..n {
                let ahead: Vec<Input> = (t..t + LATE).map(keys).collect();
                guess.push_back((run.foresee(ahead.iter()).0.a, run.p.a));
                if t >= LATE {
                    let (g, was) = guess.pop_front().unwrap();
                    let off = |a: &crate::actor::Actor| (a.x - run.p.a.x).hypot(a.y - run.p.a.y);
                    near += (off(&g) < 2.0) as i32;
                    (far, idle) = (far + off(&g), idle + off(&was));
                }
                run.p.hp = run.p.max_hp;
                run.tick(&keys(t));
            }
            println!("{class:?}: {near} of {n}, off by {} instead of {}", far / n as f32, idle / n as f32);
            assert!(near * 100 > n * 70 && far * 6.0 < idle, "{class:?}: {near} of {n}, off by {far} instead of {idle}");
        }
    }
}
