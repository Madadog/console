//! Several people in one run.
//!
//! The rules in `run.rs` and all around it are about one player, whose things lie
//! about in `Run`: `hero`, `me`, `arm` and so on. The others wait in
//! `Party::rest`, and whoever's turn it is trades places with the one in `Run`:
//! see `face`. A foe faces whoever is nearest to it, a shot whoever let it fly.
//! Between ticks it is always the first player's turn, whose run it is.
//!
//! Everyone has the whole game, and all that is sent is what each player presses.
//! So nothing in here may depend on whose screen it is on.

use crate::actor::Actor;
use crate::arms::*;
use crate::cells::*;
use crate::maths::*;
use crate::nav::Nav;
use crate::player::*;
use crate::relics::Wonders;
use crate::run::*;
use crate::stalls::*;
use crate::tricks::Tricks;

/// How many can play together.
pub const SEATS: usize = 4;
/// Ticks to hold on to a fallen friend, from how near, and the share of health
/// they come back with.
pub const RAISE: u32 = 120;
const REACH: f32 = 20.0;
const BACK: f32 = 0.4;
/// How many of those who left are remembered.
const KEPT: usize = 8;
/// How near one has to stay to what one is choosing from.
const LEAVES: f32 = 34.0;

/// One of the others, or whatever of the first player's is in the way while
/// another takes their turn.
pub struct Pal {
    pub seat: usize,
    /// Tells whoever comes back from someone new.
    pub token: u32,
    pub hero: Hero,
    pub me: Actor,
    pub yaw: f32,
    pub pitch: f32,
    pub lag: f32,
    pub zoom: f32,
    pub arm: Arm,
    pub tricks: Tricks,
    pub wonders: Wonders,
    pub cards: Option<Pick>,
    pub owed: Option<[Option<Card>; 3]>,
    pub phase: Phase,
    nav: Nav,
    shake: f32,
    why: &'static str,
    /// The first player looks through their own eyes. Nobody else's are asked.
    first: bool,
    /// How far they are along with being raised, and what is left of them.
    pub help: u32,
    laid: u32,
    late: Late,
}

/// Keys that were pressed while the world held its breath.
#[derive(Clone, Copy, Default)]
pub(crate) struct Late {
    tool: bool,
    swap: bool,
    take: bool,
}

#[derive(Default)]
pub struct Party {
    pub rest: Vec<Pal>,
    /// Whoever left, and may come back.
    pub gone: Vec<(u32, Hero)>,
    /// Who is in `Run`: 0 for the first player, and otherwise one more than their
    /// place in `rest`.
    turn: usize,
    /// The rest of what a `Pal` has and a `Run` lacks.
    pub seat: usize,
    pub help: u32,
    laid: u32,
    late: Late,
    /// From which cue on they are about whom.
    pub said: Vec<(usize, usize)>,
}

impl Party {
    /// Whether there is more than one player.
    pub fn is_on(&self) -> bool {
        !self.rest.is_empty()
    }
    /// Whose a cue is, by seat.
    pub fn whose(&self, cue: usize) -> usize {
        self.said.iter().rev().find(|s| s.0 <= cue).map_or(0, |s| s.1)
    }
}

impl Pal {
    fn new(seat: usize, token: u32, hero: Hero, me: Actor, nav: Nav) -> Pal {
        Pal {
            seat, token, hero, me, yaw: 0.0, pitch: -0.2, lag: 0.0, zoom: 10.0, arm: Arm::default(), tricks: Tricks::default(), wonders: Wonders::default(),
            cards: None, owed: None, phase: Phase::Play, nav, shake: 0.0, why: "", first: false, help: 0, laid: 0, late: Late::default(),
        }
    }
}

/// Everyone but the first player, for going from one place to the next.
#[derive(Default)]
pub struct Crew {
    pub all: Vec<Mate>,
    pub gone: Vec<(u32, Hero)>,
    /// Whether the first player is down.
    pub down: bool,
}
pub struct Mate {
    pub seat: usize,
    pub token: u32,
    pub hero: Hero,
    pub down: bool,
    pub owed: Option<[Option<Card>; 3]>,
    /// Where they are, unless that is next to the first player.
    pub at: Option<(V3, f32, f32)>,
}

impl Run {
    // ------------------------------------------------------------ taking turns

    /// Trades places between whoever is in the run and the `k`th of the others.
    fn trade(&mut self, k: usize) {
        use std::mem::swap;
        let o = &mut self.party.rest[k];
        swap(&mut self.hero, &mut o.hero);
        // The village, the map of the world and the hour are everybody's.
        swap(&mut self.hero.town, &mut o.hero.town);
        swap(&mut self.hero.realm, &mut o.hero.realm);
        swap(&mut self.hero.time, &mut o.hero.time);
        swap(&mut self.me, &mut o.me);
        swap(&mut self.yaw, &mut o.yaw);
        swap(&mut self.pitch, &mut o.pitch);
        swap(&mut self.first, &mut o.first);
        swap(&mut self.lag, &mut o.lag);
        swap(&mut self.zoom, &mut o.zoom);
        swap(&mut self.arm, &mut o.arm);
        swap(&mut self.tricks, &mut o.tricks);
        swap(&mut self.wonders, &mut o.wonders);
        swap(&mut self.cards, &mut o.cards);
        swap(&mut self.owed, &mut o.owed);
        swap(&mut self.phase, &mut o.phase);
        swap(&mut self.nav, &mut o.nav);
        swap(&mut self.shake, &mut o.shake);
        swap(&mut self.why, &mut o.why);
        swap(&mut self.party.seat, &mut o.seat);
        swap(&mut self.party.help, &mut o.help);
        swap(&mut self.party.laid, &mut o.laid);
        swap(&mut self.party.late, &mut o.late);
    }

    /// Makes it somebody's turn: 0 is the first player, and the others follow.
    pub fn face(&mut self, turn: usize) {
        if turn == self.party.turn {
            return;
        }
        if self.party.turn > 0 {
            self.trade(self.party.turn - 1);
        }
        if turn > 0 {
            self.trade(turn - 1);
        }
        self.party.turn = turn;
        self.site.by = self.party.seat as u8;
        self.party.said.push((self.cues.len(), self.party.seat));
    }

    /// Whose turn it is when it is that of the player in this seat.
    pub fn turn_of(&self, seat: usize) -> Option<usize> {
        if self.party.seat == seat {
            return Some(self.party.turn);
        }
        let k = self.party.rest.iter().position(|o| o.seat == seat)?;
        // While somebody has a turn, the first player waits in their place.
        Some(if k + 1 == self.party.turn { 0 } else { k + 1 })
    }

    pub fn turn(&self) -> usize {
        self.party.turn
    }
    pub fn turns(&self) -> std::ops::RangeInclusive<usize> {
        0..=self.party.rest.len()
    }

    /// Where somebody waits while it isn't their turn. Nowhere if it is.
    pub fn waits(&self, turn: usize) -> Option<&Pal> {
        let own = self.party.turn;
        match turn {
            _ if turn == own => None,
            0 => Some(&self.party.rest[own - 1]),
            _ => Some(&self.party.rest[turn - 1]),
        }
    }

    pub fn body(&self, turn: usize) -> &Actor {
        self.waits(turn).map_or(&self.me, |o| &o.me)
    }
    pub fn who(&self, turn: usize) -> &Hero {
        self.waits(turn).map_or(&self.hero, |o| &o.hero)
    }
    pub fn phase_of(&self, turn: usize) -> Phase {
        self.waits(turn).map_or(self.phase, |o| o.phase)
    }
    fn chooses(&self, turn: usize) -> bool {
        self.waits(turn).map_or(self.cards.is_some(), |o| o.cards.is_some())
    }
    pub fn is_up(&self, turn: usize) -> bool {
        !matches!(self.phase_of(turn), Phase::Dead(_))
    }

    /// The bodies of all who are on their feet.
    pub fn bodies_up(&self) -> impl Iterator<Item = &Actor> {
        self.turns().filter(|&t| self.is_up(t)).map(|t| self.body(t))
    }

    /// How far the nearest of them is from a place.
    pub fn off_all(&self, p: V3) -> f32 {
        self.bodies_up().map(|a| (a.p - p).len()).fold(f32::MAX, f32::min)
    }

    /// Does something for each player in turn, and leaves it with whoever had it.
    pub(crate) fn each(&mut self, mut f: impl FnMut(&mut Run)) {
        let was = self.party.turn;
        for t in self.turns() {
            self.face(t);
            f(self);
        }
        self.face(was);
    }

    /// The same for each who is on their feet.
    pub(crate) fn each_up(&mut self, mut f: impl FnMut(&mut Run)) {
        self.each(|r| {
            if r.phase == Phase::Play {
                f(r);
            }
        });
    }

    /// Turns to whoever is nearest to a place. Those who are busy choosing are
    /// left in peace while there is anyone else.
    pub(crate) fn face_near(&mut self, p: V3) {
        if !self.party.is_on() {
            return;
        }
        // Whoever has a decoy out is where that is.
        let at = |t: usize| self.waits(t).map_or(&self.tricks, |o| &o.tricks).decoy.as_ref().map_or(self.body(t), |d| &d.a).mid();
        let far = |t: usize| (if !self.is_up(t) { 2 } else { self.chooses(t) as u32 }, (at(t) - p).len2());
        let near = self.turns().min_by(|&a, &b| {
            let (a, b) = (far(a), far(b));
            a.0.cmp(&b.0).then(a.1.total_cmp(&b.1))
        });
        self.face(near.unwrap_or(0));
    }

    /// Turns to the player in a seat, or the first if they have left.
    pub(crate) fn face_seat(&mut self, seat: usize) {
        if self.party.is_on() {
            self.face(self.turn_of(seat).unwrap_or(0));
        }
    }

    /// Whoever stands for the party: the first who is on their feet.
    pub(crate) fn face_lead(&mut self) {
        let t = self.turns().find(|&t| self.is_up(t)).unwrap_or(0);
        self.face(t);
    }

    /// Now one, now another of those who are on their feet, for what happens near
    /// somebody and doesn't matter to whom.
    pub(crate) fn face_some(&mut self) {
        if self.party.is_on() {
            let up: Vec<usize> = self.turns().filter(|&t| self.is_up(t)).collect();
            if !up.is_empty() {
                self.face(up[(self.tick / 240) as usize % up.len()]);
            }
        }
    }

    // -------------------------------------------------------- coming and going

    /// Someone joins, next to whoever is on their feet: with what they had, if
    /// they were here before.
    pub fn join(&mut self, seat: usize, token: u32, class: Class) {
        self.face(0);
        if self.turn_of(seat).is_some() || self.party.rest.len() + 1 >= SEATS {
            return;
        }
        let mut h = match self.party.gone.iter().position(|o| o.0 == token) {
            Some(k) => self.party.gone.remove(k).1,
            None => {
                let mut h = Hero::new(class);
                // They catch up with whoever's run it is.
                h.level = self.hero.level;
                h.owed = h.level - 1;
                h.hp = h.most();
                h
            }
        };
        h.hp = h.hp.max(1.0);
        self.face_lead();
        let me = self.beside();
        self.face(0);
        let mut o = Pal::new(seat, token, h, me, self.nav.clone());
        o.yaw = self.yaw;
        o.arm.safe = 90;
        self.party.rest.push(o);
    }

    /// Someone goes. What they have is kept, should they come back.
    pub fn part(&mut self, seat: usize) {
        self.face(0);
        let Some(t) = self.turn_of(seat).filter(|&t| t > 0) else { return };
        self.face(t);
        self.pack_up();
        self.face(0);
        let o = self.party.rest.remove(t - 1);
        if self.party.gone.len() == KEPT {
            self.party.gone.remove(0);
        }
        self.party.gone.push((o.token, o.hero));
        // Whatever of theirs is still in the air is nobody's.
        self.party.said.clear();
    }

    /// The class of whoever this was, if they were here before.
    pub fn knows(&self, token: u32) -> Option<Class> {
        self.party.gone.iter().find(|o| o.0 == token).map(|o| o.1.class)
    }

    /// Whatever is held is let go of.
    fn put_down(&mut self) {
        if let Some(b) = self.tricks.block.take().and_then(|id| self.site.bodies.get_mut(id)) {
            (b.held, b.still, b.met) = (false, 0, 60);
        }
    }

    /// Lets go of everything that is out in the world.
    fn pack_up(&mut self) {
        self.put_down();
        self.tricks = Tricks::default();
        self.cards = None;
        self.arm = Arm::default();
    }

    /// Room for one more next to whoever's turn it is.
    fn beside(&self) -> Actor {
        let w = &self.site.w;
        let r = self.me.r + 0.4;
        let free = |p: V3| w.free(p + v3(-r, 0.1, -r), p + v3(r, self.me.h, r)) && w.sees(self.me.mid(), p + V3::UP * 7.0);
        let round = (0..24).map(|k| {
            let a = self.yaw + k as f32 * 0.7854 + 0.8;
            self.me.p + v3(a.sin(), 0.02, a.cos()) * if k < 8 { 9.0 } else if k < 16 { 13.0 } else { 6.0 }
        });
        let taken = |p: V3| self.turns().any(|t| t != self.party.turn && (self.body(t).p - p).len() < 6.0);
        let p = round.into_iter().find(|&p| free(p) && !taken(p) && (0..8).any(|k| w.solid(p - V3::UP * (k as f32 + 0.5)))).unwrap_or(self.me.p);
        Actor::new(p, 3.0, 14.0)
    }

    /// Everyone but the first, to be taken along. The first is still here.
    pub fn crew(&mut self, stay: bool) -> Crew {
        self.face(0);
        self.each(|r| if !stay { r.pack_up() });
        let down = !self.is_up(0);
        let all = self.party.rest.iter().map(|o| Mate { seat: o.seat, token: o.token, hero: o.hero.clone(), down: matches!(o.phase, Phase::Dead(_)), owed: o.owed, at: stay.then_some((o.me.p, o.yaw, o.pitch)) }).collect();
        Crew { all, gone: self.party.gone.clone(), down }
    }

    /// They are here now, too.
    pub fn muster(&mut self, c: Crew) {
        self.face(0);
        for m in c.all {
            let me = m.at.map_or_else(|| self.beside(), |a| Actor::new(a.0, 3.0, 14.0));
            let mut o = Pal::new(m.seat, m.token, m.hero, me, self.nav.clone());
            (o.yaw, o.pitch) = m.at.map_or((self.yaw, self.pitch), |a| (a.1, a.2));
            o.owed = m.owed;
            if m.down {
                o.phase = Phase::Dead(1000);
                o.hero.hp = 0.0;
            }
            self.party.rest.push(o);
        }
        self.party.gone = c.gone;
        if c.down {
            self.phase = Phase::Dead(1000);
            self.hero.hp = 0.0;
        }
        self.party.said.clear();
    }

    // --------------------------------------------------------------- the tick

    /// Whether nobody is left to raise anybody.
    pub fn is_lost(&self) -> bool {
        self.turns().all(|t| !self.is_up(t))
    }
    /// Whether the last of them all is dead.
    pub fn is_won(&self) -> bool {
        self.turns().any(|t| matches!(self.phase_of(t), Phase::Won(_)))
    }
    /// The way that somebody goes, and everyone with them.
    pub fn leaves(&self) -> Option<Phase> {
        self.turns().map(|t| self.phase_of(t)).find(|p| matches!(p, Phase::Down | Phase::Over(_)))
    }

    /// Those who took a card or walk away from the cards. Whoever still looks at
    /// some is let alone.
    pub(crate) fn deal_with(&mut self, i: &Input) -> bool {
        let Some(pick) = self.cards else { return false };
        if let Why::Stall(k) = pick.why {
            // Somebody else may have been quicker.
            let there = self.stalls.get(k).filter(|s| !s.used && (s.p - self.me.p).len() < LEAVES);
            self.cards = there.and_then(|s| s.offer).filter(|o| o.cards.iter().flatten().count() > 0);
            if self.cards.is_none() {
                self.arm.quiet = 12;
                return false;
            }
        }
        if let Some(k) = i.pick {
            self.choose(k);
        } else if i.leave {
            self.cards = None;
            self.arm.quiet = 12;
        }
        true
    }

    /// Keeps the keys of those who press one just now, for the next tick.
    pub(crate) fn hold_keys(&mut self, inp: &[Input; SEATS]) {
        self.each(|r| {
            let (i, l) = (&inp[r.party.seat], &mut r.party.late);
            *l = Late { tool: l.tool | i.tool, swap: l.swap | i.swap, take: l.take | i.take };
        });
    }
    pub(crate) fn late_keys(&mut self, i: &Input) -> Input {
        let l = std::mem::take(&mut self.party.late);
        Input { tool: i.tool | l.tool, swap: i.swap | l.swap, take: i.take | l.take, ..*i }
    }

    /// Whether everyone who could do something reads, so that nothing moves.
    pub(crate) fn all_read(&self, inp: &[Input; SEATS]) -> bool {
        let mut up = self.turns().filter(|&t| self.phase_of(t) == Phase::Play).peekable();
        up.peek().is_some() && up.all(|t| self.chooses(t) || inp[self.waits(t).map_or(self.party.seat, |o| o.seat)].away)
    }

    // ------------------------------------------------------------- the fallen

    /// This is what is left of whoever's turn it is.
    pub(crate) fn lay_down(&mut self, trunk: Option<u32>) {
        self.party.laid = trunk.unwrap_or(0);
        self.put_down();
        self.tricks = Tricks::default();
        self.cards = None;
    }

    /// Who of the fallen is within reach of whoever's turn it is.
    pub fn fallen(&self) -> Option<usize> {
        self.turns().filter(|&t| t != self.party.turn && !self.is_up(t)).find(|&t| (self.body(t).mid() - self.me.mid()).len() < REACH)
    }

    /// How far along someone is with being raised.
    pub fn help_of(&self, turn: usize) -> u32 {
        self.waits(turn).map_or(self.party.help, |o| o.help)
    }

    /// Whoever holds on to what is left of a friend for long enough gets them
    /// back. A blow, or a step away, and it slips.
    pub(crate) fn raise_fallen(&mut self, inp: &[Input; SEATS]) {
        if !self.party.is_on() {
            return;
        }
        let mut held: Vec<(usize, Actor)> = Vec::new();
        self.each_up(|r| {
            if inp[r.party.seat].hold && r.cards.is_none() && r.arm.flash == 0 && r.arm.dash == 0 && r.arm.act == Act::Ready {
                held.extend(r.fallen().map(|t| (t, r.beside())));
            }
        });
        self.each(|r| {
            if r.is_up(r.party.turn) {
                r.party.help = 0;
                return;
            }
            // The body goes on falling, and its owner with it.
            if let Some(b) = r.site.bodies.get_mut(r.party.laid) {
                r.me.p = b.pos - V3::UP * 3.0;
            }
            let Some((_, by)) = held.iter().find(|h| h.0 == r.party.turn) else {
                r.party.help = r.party.help.saturating_sub(3);
                return;
            };
            r.party.help += 1;
            if r.party.help % 10 == 0 {
                let p = r.me.p + V3::UP * 6.0;
                r.cue(Cue::Burst(p, 4.0 + r.party.help as f32 * 0.06, 0xF0E0A0));
            }
            if r.party.help >= RAISE {
                r.stand_up(by);
            }
        });
    }

    /// Back on their feet, where their friend is.
    fn stand_up(&mut self, by: &Actor) {
        let laid = std::mem::take(&mut self.party.laid);
        if let Some(doll) = self.site.bodies.get_mut(laid).map(|b| b.doll).filter(|&d| d != 0) {
            self.site.bodies.list.retain(|b| b.doll != doll);
        }
        self.party.help = 0;
        self.phase = Phase::Play;
        self.me = by.clone();
        self.arm = Arm::default();
        (self.arm.safe, self.arm.quiet) = (120, 12);
        self.hero.hp = self.hero.most() * BACK;
        let p = self.me.mid();
        self.cue(Cue::Heal(self.hero.hp));
        self.cue(Cue::Burst(p, 12.0, 0xF0E0A0));
        self.cue(Cue::Got("BACK ON YOUR FEET"));
    }

    // -------------------------------------------------------------- the others

    /// Everyone learns from what one of them did. Whoever is down doesn't.
    pub(crate) fn all_learn(&mut self, xp: f32) {
        self.each(|r| {
            if r.is_up(r.party.turn) {
                r.learn(xp);
            } else {
                r.hero.xp = (r.hero.xp + xp).min(need(r.hero.level));
            }
        });
    }

    /// Boils the game down to a number, to tell whether two copies of it have
    /// gone different ways.
    pub fn imprint(&self) -> u32 {
        let mut h = 0x811C_9DC5u32;
        let mut eat = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193).rotate_left(5);
        let (w, s) = (&self.site.w, &self.site);
        for v in [self.tick, self.seed, self.depth, self.rng.0 as u32, s.rng.0 as u32, w.rng, w.moved, w.gas.len() as u32, self.next_id] {
            eat(v);
        }
        for t in self.turns() {
            let (a, h) = (self.body(t), self.who(t));
            for v in [a.p.x.to_bits(), a.p.y.to_bits(), a.p.z.to_bits(), h.hp.to_bits(), h.gold, h.xp.to_bits()] {
                eat(v);
            }
        }
        for v in self.foes.iter().flat_map(|f| [f.a.p.x, f.a.p.y, f.a.p.z, f.hp]) {
            eat(v.to_bits());
        }
        for v in s.bodies.list.iter().flat_map(|b| b.pos.arr()) {
            eat(v.to_bits());
        }
        w.changes.iter().for_each(|&v| eat(v));
        h
    }
}
