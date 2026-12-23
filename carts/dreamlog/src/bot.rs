//! Somebody who plays the whole of it, by pressing the buttons: `Days` and
//! `Sim` as `game.rs` uses them, from the first phone call to the last line.
//!
//! It gets its ideas from the solver and carries them out on foot. So it also
//! proves that the solver and the simulation agree: if the solver says to walk
//! somewhere and the bot can't get there, [`Bot::night`] says so. It has no
//! special powers. It can be caught, and then it wakes, and tries again from
//! the last lamp.

use crate::days::*;
use crate::maps;
use crate::presence::{Mood, BEHIND};
use crate::sim::*;
use crate::solve::{Leg, Solver};
use crate::words::*;
use crate::world::*;

pub struct Bot {
    pub days: Days,
    /// Which of TERMINUS and STACKS, and of BATHS and FOUNDRY, to do first.
    pub second_first: bool,
    /// Go for the keepsakes as well.
    pub keepsakes: bool,
    pub caught: [u32; 7],
    pub nights: u32,
    pub frames: u64,
    /// What each beat was, for the tests.
    pub been: Vec<String>,
    /// Frames of breath left at the worst moment of each dream.
    pub worst: [f32; 7],
}

/// How a night ended.
enum Night {
    Met,
    Caught,
    /// It did what it came for, or the next thing to do is at the desk.
    Up,
}

impl Bot {
    pub fn new(second_first: bool, keepsakes: bool) -> Bot {
        Bot {
            days: Days::new(Save::default()),
            second_first,
            keepsakes,
            caught: [0; 7],
            nights: 0,
            frames: 0,
            been: Vec::new(),
            worst: [1.0; 7],
        }
    }

    /// Play until the credits have gone by.
    pub fn play(&mut self) {
        while self.days.save.chapter < 9 {
            self.beat();
            // Whatever has happened, it can be put down and picked up.
            let bytes = self.days.save.to_bytes();
            assert_eq!(Save::from_bytes(&bytes), Found::Good(Box::new(self.days.save.clone())), "a save from {:?}", self.days.beat());
        }
    }

    fn beat(&mut self) {
        let beat = self.days.beat();
        self.been.push(format!("{beat:?}").chars().take_while(|c| c.is_alphanumeric()).collect());
        match beat {
            Beat::Home(_) => {
                self.door();
                if self.days.save.chapter == 6 {
                    self.days.next();
                } else {
                    self.dream();
                }
                return;
            }
            Beat::Door => {
                while self.days.door().is_ok() {
                    self.door();
                }
            }
            Beat::Ask => self.days.save.callum = 1,
            Beat::LastEntry => {
                let mut e = LastEntry::default();
                for w in Matter::ALL.map(Word::Matter).into_iter().filter(|&w| self.days.save.owns(w)) {
                    assert!(!e.write(w).is_empty());
                    if e.done() {
                        break;
                    }
                }
                assert!(e.done(), "there should be words enough to be refused");
            }
            Beat::Curve => self.curve(),
            Beat::Street => self.street(),
            Beat::LastLine => self.days.save.line = 1,
            _ => {}
        }
        self.days.next();
    }

    fn door(&mut self) {
        if self.days.door().is_ok() {
            // Once, it lets go too soon.
            if self.days.save.door == 1 && self.days.save.door_tries == 1 {
                let mut n = self.days.hand_on_door();
                assert!(!n.stay());
            }
            let mut n = self.days.hand_on_door();
            while !n.stay() {
                self.frames += 1;
            }
            self.days.door_step();
        }
    }

    // ------------------------------------------------------------ one dream

    /// Everything from going to bed in one chapter to the dream being over.
    fn dream(&mut self) {
        let s = &self.days.save;
        let mut order = vec![1, 2, 3, 4, 5, 6];
        if self.second_first {
            order = vec![1, 3, 2, 5, 4, 6];
        }
        let n = *order.iter().find(|&&n| !s.done(n)).unwrap();
        assert!(s.open(n), "dream {n} should be open by now");
        let to = self.days.bed().expect("bed");
        assert!(to == 0 || to == n);
        if to == 0 {
            self.stairs(n);
        }
        let keepsake = keepsake_in(n);
        // The first night is as it was dreamt; the solver starts there too.
        let mut legs = Vec::new();
        let mut first = true;
        for _ in 0..60 {
            let s = &self.days.save;
            let want = (self.keepsakes && s.taken[n] >> keepsake & 1 == 0).then_some(keepsake);
            if first || legs.is_empty() {
                let mut v = Solver::new(n);
                v.own(s.owned);
                v.lucid(s.lucid());
                let found = match (first, want) {
                    (true, None) => v.solve(),
                    (true, Some(k)) => v.fetch(k),
                    _ => v.solve_from(s.lamp[n].checked_sub(1), s.taken[n], want),
                };
                legs = found.unwrap_or_else(|| panic!("dream {n}: the solver sees no way on from {s:?}")).legs;
                legs.reverse();
            }
            if let Some(Leg::Sleep(p)) = legs.last().cloned() {
                self.desk(n, p);
                legs.pop();
            }
            first = false;
            match self.night(n, &mut legs, want.is_none()) {
                Night::Met => {
                    self.days.finish(n);
                    return;
                }
                Night::Caught => {
                    self.caught[n] += 1;
                    self.days.wake(true);
                    legs.clear();
                }
                Night::Up => {
                    self.days.wake(false);
                }
            }
        }
        panic!("dream {n}: sixty nights, and it still isn't over");
    }

    /// Write a page at the desk, and read it over.
    fn desk(&mut self, n: usize, p: Page) {
        for (blank, w) in [Word::Matter(p.a), Word::Matter(p.b), Word::Manner(p.it)].into_iter().enumerate() {
            let now = self.days.save.pages[n];
            if [Word::Matter(now.a), Word::Matter(now.b), Word::Manner(now.it)][blank] != w {
                assert!(self.days.save.owns(w), "it hasn't got {w:?}");
                self.days.write(n, blank, w).unwrap();
            }
        }
        self.days.read_over(n);
        assert_eq!(self.days.bed(), Ok(n));
    }

    /// Down the stairs, to a dream's door.
    fn stairs(&mut self, n: usize) {
        let night = self.days.sleep(0);
        let mut sim = Sim::new(maps::dream(0), night);
        let way = sim.at.way(Feet::You, sim.tile, maps::WAYS[n - 1]).expect("a way to the door");
        for s in way {
            self.walk_to(&mut sim, s, false);
        }
    }

    /// A night in a dream, doing what the legs say.
    fn night(&mut self, n: usize, legs: &mut Vec<Leg>, finish: bool) -> Night {
        self.nights += 1;
        let night = self.days.sleep(n);
        let mut sim = Sim::new(maps::dream(n), night);
        self.settle(&mut sim);
        while let Some(leg) = legs.pop() {
            match leg {
                Leg::Go(steps) => {
                    for (i, s) in steps.iter().enumerate() {
                        let last = i + 1 == steps.len() && legs.is_empty();
                        if !self.walk_to(&mut sim, *s, last && finish) {
                            self.days.keep(&sim);
                            return if sim.over == Some(End::Met) { Night::Met } else { Night::Caught };
                        }
                    }
                }
                Leg::Write(blank, w) => {
                    // The solver reckons that it is at home while it hunts.
                    // So give it time to go home.
                    let mut t = 0;
                    while sim.it.as_ref().is_some_and(|i| i.manner.hunts() && i.mood != Mood::Still) && t < 1500 {
                        t += 1;
                        if !self.tick(&mut sim, Input::default()) {
                            return Night::Caught;
                        }
                    }
                    sim.write(blank, w).unwrap_or_else(|e| panic!("dream {n}: the solver writes {w:?} here, and the sim says {e:?}"));
                    self.days.keep(&sim);
                    self.settle(&mut sim);
                }
                Leg::Sleep(p) => {
                    legs.push(Leg::Sleep(p));
                    self.days.keep(&sim);
                    return Night::Up;
                }
            }
        }
        self.days.keep(&sim);
        if !finish {
            return Night::Up;
        }
        // It is over here: stop, and say so.
        for t in 0..1200 {
            let still = n == 6;
            let act = n != 3 && t % 20 == 0;
            self.tick(&mut sim, Input { still, act, ..Input::default() });
            match sim.over {
                Some(End::Met) => return Night::Met,
                Some(End::Caught) => return Night::Caught,
                None => {}
            }
        }
        panic!("dream {n}: the solver says it ends at {:?} with it at {:?}, and it doesn't", sim.tile, sim.it.as_ref().map(|i| i.tile));
    }

    /// One frame. False when the night is over.
    fn tick(&mut self, sim: &mut Sim, i: Input) -> bool {
        self.frames += 1;
        sim.update(i);
        let w = &mut self.worst[sim.place.min(6)];
        *w = w.min(sim.breath);
        if sim.events.iter().any(|e| matches!(e, Event::Took(_) | Event::Lamp(_))) {
            self.days.keep(sim);
        }
        sim.over.is_none()
    }

    /// Wait for it to have done all it is going to.
    fn settle(&mut self, sim: &mut Sim) {
        for _ in 0..3000 {
            let Some(i) = &sim.it else { return };
            if i.drifts || i.manner.hunts() || sim.over.is_some() {
                return;
            }
            let wants = i.moving() || !i.steps.is_empty() || {
                sim.at.downwind(i.feet(), i.tile.0, i.tile.1).is_some()
                    || crate::presence::It::wants(i.manner, &sim.at, i.tile, sim.tile, |w, t| sim.at.steps_to(w, t).into()).is_some()
            };
            if !wants {
                return;
            }
            self.tick(sim, Input::default());
        }
        panic!("dream {}: it never comes to rest, {BEHIND} behind or anywhere", sim.place);
    }

    /// Walk to the next tile. False if the night ended on the way.
    fn walk_to(&mut self, sim: &mut Sim, s: Step, last: bool) -> bool {
        let (gx, gy) = middle((s.x, s.y));
        let from = sim.tile;
        let mut t = 0;
        while sim.tile != (s.x, s.y) || (sim.you.x - gx).abs().max((sim.you.y - gy).abs()) > 3.0 || sim.flying() {
            // On the wind there is no standing in the middle of a tile.
            if sim.tile == (s.x, s.y) && sim.at.downwind(Feet::You, s.x, s.y).is_some() && !sim.flying() {
                break;
            }
            t += 1;
            assert!(
                t < 4000,
                "dream {}: the solver steps from {from:?} to {:?} ({:?}) and the sim is stuck at {:?} {:?}; page {:?}, doors {:b}, it {:?}",
                sim.place, (s.x, s.y), s.how, sim.tile, (sim.you.x, sim.you.y), sim.page, sim.at.doors, sim.it.as_ref().map(|i| (i.tile, i.manner)),
            );
            let axis = |d: f32| if d.abs() < 1.5 { 0.0 } else { d.signum() };
            let mut i = Input { dx: axis(gx - sim.you.x), dy: axis(gy - sim.you.y), ..Input::default() };
            if s.how != How::Walk {
                (i.dx, i.dy) = (0.0, 0.0);
            }
            self.nerve(sim, &mut i);
            if !self.tick(sim, i) {
                return false;
            }
        }
        if !last {
            self.settle(sim);
        }
        sim.over.is_none()
    }

    /// What anybody would do about the thing in the dream.
    fn nerve(&self, sim: &Sim, i: &mut Input) {
        let Some(it) = &sim.it else { return };
        let d = (it.x - sim.you.x).hypot(it.y - sim.you.y);
        if it.drifts {
            // Stop, until it draws off.
            if d < 34.0 && sim.breath > 0.2 || sim.holding && d < 66.0 && sim.breath > 0.2 {
                *i = Input { still: true, ..Input::default() };
            }
        } else if it.manner == Manner::Chases {
            i.hurry = matches!(it.mood, Mood::Hunt | Mood::Notice);
        } else if it.manner == Manner::Listens && it.mood != Mood::Still && it.mood != Mood::Home && d < 40.0 && sim.breath > 0.2 {
            // Let it go by.
            *i = Input { still: true, ..Input::default() };
        }
    }

    // --------------------------------------------------------------- the end

    fn curve(&mut self) {
        let mut c = Curve::new();
        let mut up = false;
        let mut said = 0;
        for t in 0..60_000 {
            if c.task == Task::Over {
                assert_eq!(c.told, crate::script::CURVE.len(), "every paragraph should have been told");
                assert!(said >= 5, "and every line with Ida");
                return;
            }
            self.frames += 1;
            let mut i = Input::default();
            match c.task {
                Task::Stay => i.still = true,
                // As long as it likes: ten seconds more.
                Task::AsLongAsYouLike => i.still = c.stay < 1900,
                Task::Lift | Task::Over => {}
                task => {
                    let here = tile_at(c.you.x, c.you.y);
                    // Up the hill till there is nothing, and then round.
                    let to = c.next().map(|(x, y)| tile_at(x, y)).unwrap_or_else(|| {
                        let foot = maps::CURVE_BEATS.iter().find(|b| b.0 == maps::Beat::Hill).unwrap();
                        let field = c.place.steps_to(Feet::You, (foot.1, foot.2));
                        let w = c.place.map.w;
                        let away = (0..field.len()).filter(|&i| field[i] == 8).map(|i| (i as i32 % w, i as i32 / w)).min_by_key(|t| t.1).unwrap();
                        up |= here == away;
                        if up { (foot.1, foot.2) } else { away }
                    });
                    match c.place.way(Feet::You, here, to) {
                        Some(way) => {
                            let next = way.first().map_or(to, |s| (s.x, s.y));
                            let (gx, gy) = middle(next);
                            let axis = |d: f32| if d.abs() < 1.0 { 0.0 } else { d.signum() };
                            (i.dx, i.dy) = (axis(gx - c.you.x), axis(gy - c.you.y));
                        }
                        None => panic!("the curve: no way from {here:?} to {to:?} for {task:?}"),
                    }
                    i.act = t % 10 == 0 && c.can_act();
                }
            }
            c.update(i);
            said += c.say.drain(..).count();
        }
        panic!("the curve never ends: stuck at {:?} {:?}", c.task, (c.you.x, c.you.y));
    }

    fn street(&mut self) {
        let mut st = Street::new();
        let mut talk = 0;
        for _ in 0..40_000 {
            self.frames += 1;
            st.update(Input { dx: 1.0, ..Input::default() }, talk > 0);
            talk = (talk - 1).max(0) + st.say.drain(..).count() as i32 * 100;
            if st.asking {
                self.days.save.tram = 1 + self.second_first as u8;
                st.answer(self.second_first as usize);
            }
            if st.over {
                assert!(st.posted, "the form should have been posted");
                assert_eq!(st.next, maps::STREET.len());
                return;
            }
        }
        panic!("the street never ends: at {} of {}", st.you.x, maps::STREET_W);
    }
}
