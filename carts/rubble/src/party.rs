//! Several people in one run.
//!
//! The rules in `sim.rs` and all around it are about one player, `Run::p`. The
//! others wait in `Party::rest`, and whoever's turn it is trades places with
//! the one in `Run::p`: see `face`. A foe faces whoever is nearest to it, a shot
//! whoever let it fly, and so on. Between ticks the first player, whose run it
//! is, is always the one in `Run::p`.
//!
//! Everyone has a whole copy of the game, and all that is sent is what each
//! player presses. So nothing in here may depend on whose screen it is on.

use crate::atlas::Tract;
use crate::cells::{N, RING};
use crate::nav::Nav;
use crate::sim::*;
use crate::world::World;

/// How many can play together.
pub const SEATS: usize = 4;
/// How far from the middle of everyone each may be, so that all of what they
/// see is in the window.
const LEASH: (f32, f32) = (250.0, 325.0);
/// Ticks of pulling at it before the others are drawn along.
const STRAIN: i32 = 90;
/// Ticks to hold on to a fallen friend, from how near, and the share of health
/// they come back with.
pub const RAISE: i32 = 120;
const REACH: (f32, f32) = (24.0, 26.0);
const BACK: f32 = 0.4;
/// How many of those who left are remembered.
const KEPT: usize = 8;

/// One of the others, or whatever of the first player's is in the way while
/// another takes their turn.
#[derive(Clone)]
pub struct Pal {
    pub seat: usize,
    /// Tells whoever comes back from someone new.
    pub token: u32,
    pub p: Player,
    pub tricks: Tricks,
    pub state: State,
    owed: Option<Pick>,
    lure: Option<(f32, f32)>,
    laid: Option<u32>,
    nav: Nav,
    /// The part of the world they were last in.
    at: Option<Tract>,
    /// The place they are choosing at.
    place: Option<(i32, i32)>,
    /// How far they are along with being raised.
    pub help: i32,
    /// Ticks spent pulling at the leash.
    strain: i32,
}

#[derive(Clone, Default)]
pub struct Party {
    pub rest: Vec<Pal>,
    gone: Vec<Pal>,
    /// Who is in `Run::p`: 0 for the first player, and otherwise one more than
    /// their place in `rest`.
    turn: usize,
    /// Their seat, and the rest of what a `Pal` has and a `Run` lacks.
    pub seat: usize,
    at: Option<Tract>,
    place: Option<(i32, i32)>,
    pub help: i32,
    strain: i32,
    /// From which cue on they are about whom.
    pub said: Vec<(usize, usize)>,
}

/// What a player does while the game shows them something to choose.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deed {
    Take(usize),
    Leave,
    Draught,
    Travel(Tract),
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

impl Run {
    // ------------------------------------------------------------ taking turns

    /// Trades places between whoever is in `p` and the `k`th of the others.
    fn trade(&mut self, k: usize) {
        use std::mem::swap;
        let o = &mut self.party.rest[k];
        swap(&mut self.p, &mut o.p);
        swap(&mut self.tricks, &mut o.tricks);
        swap(&mut self.state, &mut o.state);
        swap(&mut self.owed, &mut o.owed);
        swap(&mut self.lure, &mut o.lure);
        swap(&mut self.laid, &mut o.laid);
        swap(&mut self.hunt.nav, &mut o.nav);
        swap(&mut self.party.seat, &mut o.seat);
        swap(&mut self.party.at, &mut o.at);
        swap(&mut self.party.place, &mut o.place);
        swap(&mut self.party.help, &mut o.help);
        swap(&mut self.party.strain, &mut o.strain);
        self.world.swap_stand(k);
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
        // The part of the world that counts is the one they are in.
        let (x, y) = self.p.a.mid();
        if self.world.cross(x as i32, y as i32) {
            self.depth = if self.world.floor.lay.lone { self.world.floor.depth } else { strength(self.tract()) };
            self.route = self.world.floor.route;
        }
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

    #[cfg(test)]
    pub(crate) fn party_turn(&self) -> usize {
        self.party.turn
    }

    pub fn turns(&self) -> std::ops::RangeInclusive<usize> {
        0..=self.party.rest.len()
    }

    /// Someone's place in the world, and what they are up to.
    pub fn whereabouts(&self, turn: usize) -> (&Player, State) {
        let own = self.party.turn;
        match turn {
            _ if turn == own => (&self.p, self.state),
            0 => (&self.party.rest[own - 1].p, self.party.rest[own - 1].state),
            _ => (&self.party.rest[turn - 1].p, self.party.rest[turn - 1].state),
        }
    }

    /// Trades somebody's body and what they are at with another copy of the run,
    /// for a drawing.
    pub(crate) fn swap_pal(&mut self, o: &mut Run, seat: usize) {
        fn of(r: &mut Run, seat: usize) -> Option<(&mut Player, &mut Tricks, &mut State)> {
            let (t, own) = (r.turn_of(seat)?, r.party.turn);
            if t == own {
                return Some((&mut r.p, &mut r.tricks, &mut r.state));
            }
            let k = if t == 0 { own } else { t } - 1;
            let o = &mut r.party.rest[k];
            Some((&mut o.p, &mut o.tricks, &mut o.state))
        }
        if let (Some(a), Some(b)) = (of(self, seat), of(o, seat)) {
            std::mem::swap(a.0, b.0);
            std::mem::swap(a.1, b.1);
            std::mem::swap(a.2, b.2);
        }
    }

    pub fn is_up(&self, turn: usize) -> bool {
        !matches!(self.whereabouts(turn).1, State::Dead | State::Won)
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
            if !matches!(r.state, State::Dead | State::Won) {
                f(r);
            }
        });
    }

    /// Turns to whoever is nearest to a place. Those who are busy choosing are
    /// left in peace while there is anyone else.
    pub(crate) fn face_near(&mut self, x: f32, y: f32) {
        if !self.party.is_on() {
            return;
        }
        let far = |t: &usize| {
            let (p, state) = self.whereabouts(*t);
            let (px, py) = p.a.mid();
            let rank = match state {
                State::Dead | State::Won => 2,
                State::Play => 0,
                _ => 1,
            };
            (rank, (px - x).hypot(py - y))
        };
        let near = self.turns().min_by(|a, b| {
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
    fn face_lead(&mut self) {
        let t = self.turns().find(|t| self.is_up(*t)).unwrap_or(0);
        self.face(t);
    }

    /// Whether whoever's turn it is has come to another part of the world.
    pub(crate) fn strayed(&self) -> bool {
        self.party.is_on() && self.party.at != Some(self.tract())
    }

    pub(crate) fn note_place(&mut self) {
        self.party.at = Some(self.tract());
    }

    // ------------------------------------------------------- coming and going

    /// Someone joins, next to whoever is on their feet: with what they had, if
    /// they were here before.
    pub fn join(&mut self, seat: usize, token: u32, class: Class) {
        self.face(0);
        if self.turn_of(seat).is_some() || self.party.rest.len() + 1 >= SEATS {
            return;
        }
        if !self.party.is_on() {
            self.party.at = Some(self.tract());
            self.party.seat = 0;
        }
        self.face_lead();
        let (a, level) = (self.p.a, self.p.level);
        self.face(0);
        let mut o = match self.party.gone.iter().position(|o| o.token == token) {
            Some(k) => self.party.gone.remove(k),
            None => {
                let mut p = Player::new(class);
                // They catch up with whoever's run it is.
                p.level = level;
                p.picks = level - 1;
                p.max_hp += (level - 1) as f32 * GROWTH.health;
                p.hp = p.max_hp;
                Pal { seat, token, p, tricks: Tricks::default(), state: State::Play, owed: None, lure: None, laid: None, nav: Nav::default(), at: None, place: None, help: 0, strain: 0 }
            }
        };
        o.seat = seat;
        self.party.rest.push(o);
        self.world.seat_other();
        let t = self.party.rest.len();
        self.face(t);
        self.arrive_by(&a);
        if self.state != State::Dead {
            self.p.safe = 90;
        }
        self.face(0);
        self.widen();
    }

    /// Someone goes. What they have is kept, should they come back.
    pub fn part(&mut self, seat: usize) {
        self.face(0);
        let Some(t) = self.turn_of(seat).filter(|t| *t > 0) else { return };
        self.face(t);
        self.pack_up();
        self.lure = None;
        if self.state != State::Dead {
            self.state = State::Play;
        }
        self.face(0);
        self.world.unseat_other(t - 1);
        let mut o = self.party.rest.remove(t - 1);
        // There is no telling what becomes of the body.
        (o.laid, o.help, o.strain, o.place) = (None, 0, 0, None);
        if self.party.gone.len() == KEPT {
            self.party.gone.remove(0);
        }
        self.party.gone.push(o);
        self.widen();
    }

    /// Opens the window as wide as it has to be.
    fn widen(&mut self) {
        let n = if self.party.is_on() { RING } else { N };
        let (x, y) = if self.party.is_on() { self.midst() } else { self.view.unwrap_or(self.p.a.mid()) };
        self.world.widen(n, x, y);
    }

    /// Lets go of everything that is out in the world.
    fn pack_up(&mut self) {
        self.release();
        self.drop_block();
        self.recall();
        let p = &mut self.p;
        (p.swing, p.step, p.dodge, p.quake, p.pour, p.echo) = (None, 0, 0, false, 0, None);
        self.tricks.decoy = None;
        self.tricks.after = None;
    }

    /// Puts whoever's turn it is where someone else stands.
    fn arrive_by(&mut self, a: &Actor) {
        self.pack_up();
        self.p.a = Actor { face: a.face, x: a.x, y: a.y, ..Actor::new(0.0, 0.0, 8, 14) };
        self.tricks.ball = crate::flail::Ball::at(self.p.a.mid());
        self.p.safe = self.p.safe.max(60);
        let (x, y) = self.p.a.mid();
        self.world.warp_pawn(x, y - 1.0);
    }

    // --------------------------------------------------------------- the tick

    /// The middle of those who are on their feet: what the window keeps to.
    pub fn midst(&self) -> (f32, f32) {
        let up: Vec<(f32, f32)> = self.turns().filter(|t| self.is_up(*t)).map(|t| self.whereabouts(t).0.a.mid()).collect();
        if up.is_empty() {
            return self.world.eye;
        }
        let side = |v: fn(&(f32, f32)) -> f32| {
            let (lo, hi) = up.iter().map(v).fold((f32::MAX, f32::MIN), |b, v| (b.0.min(v), b.1.max(v)));
            (lo + hi) / 2.0
        };
        (side(|p| p.0), side(|p| p.1))
    }

    /// Whether somebody got out, which is the end of it for everyone.
    pub fn is_won(&self) -> bool {
        self.turns().any(|t| self.whereabouts(t).1 == State::Won)
    }

    /// Whether nobody is left to raise anybody.
    pub fn is_lost(&self) -> bool {
        self.turns().all(|t| self.whereabouts(t).1 == State::Dead)
    }

    /// A tick for everyone, by seat.
    pub fn tick_all(&mut self, inp: &[Input; SEATS]) {
        self.face(0);
        self.cues.clear();
        self.fx.clear();
        self.party.said.clear();
        if self.is_won() {
            return;
        }
        if self.bound.is_some() {
            return self.go_along();
        }
        if self.is_lost() {
            self.world.step();
            self.each(|r| r.mourn_here());
            self.fx.append(&mut self.world.fx);
            return;
        }
        if self.freeze > 0 {
            // With many blows landing, holding still for each would be too much.
            self.freeze = (self.freeze - 1).min(1);
            self.each(|r| {
                if inp[r.party.seat].jump {
                    r.p.want_jump = 8;
                }
            });
            return;
        }
        self.keep_together();
        let (vx, vy) = self.midst();
        if self.world.late && !self.world.ready_for(vx, vy) {
            return;
        }
        self.ticks += 1;
        self.each_up(|r| {
            let own = inp[r.party.seat];
            let own = if r.state == State::Play { own } else { Input::default() };
            r.player(&own);
        });
        self.face_lead();
        self.foes();
        self.fly();
        self.run_machines();
        if let Some((x, y)) = self.trial.as_ref().map(|t| t.corner()) {
            self.face_near(x as f32 + 128.0, y as f32 + 96.0);
        }
        self.run_trial();
        self.face_lead();
        self.weather();
        self.open_air();
        self.each_up(|r| r.tricks());
        let (vx, vy) = self.midst();
        if self.world.ready_for(vx, vy) {
            self.world.focus(vx, vy);
        }
        self.each_up(|r| {
            let (px, py) = r.p.a.mid();
            r.world.set_pawn(px, py - 1.0);
            r.shake_off();
        });
        self.face_lead();
        self.world.step();
        self.crush_foes();
        self.hazards_of_foes();
        self.ail_foes();
        self.each_up(|r| {
            r.crush_player();
            r.hazards_of_player();
            r.ail_player();
        });
        self.fx.append(&mut self.world.fx);
        for i in 0..self.fx.len() {
            if let crate::world::Fx::Boom(x, y, r) = self.fx[i] {
                self.blast_foes(x, y, r);
                self.each_up(|run| run.blast_player(x, y, r));
            }
        }
        self.face_lead();
        self.roam();
        self.each_up(|r| r.look_about());
        self.wander();
        self.mind_folk();
        self.mind_jobs();
        self.collect();
        self.bury();
        self.face_lead();
        self.settle();
        self.each_up(|r| {
            let own = inp[r.party.seat];
            if r.p.hp <= 0.0 && !r.second_wind() {
                r.die();
            } else if r.state != State::Play {
                r.keep_place();
            } else if own.enter && !r.by_the_fallen() {
                r.use_what_is_here();
                r.party.place = match r.state {
                    State::Choose(Pick { why: Why::Site(s), .. }) => r.sites.get(s).map(|s| (s.x, s.y)),
                    _ => None,
                };
            }
        });
        self.raise_fallen(inp);
        self.each(|r| {
            if r.state == State::Dead {
                r.mourn_here();
            }
        });
        self.face(0);
    }

    /// A body goes on falling, and its owner with it.
    fn mourn_here(&mut self) {
        if let Some((at, _)) = self.laid.and_then(|id| self.world.trunk(id)) {
            let a = &mut self.p.a;
            (a.x, a.y) = (at.x - a.w as f32 / 2.0, at.y - a.h as f32 / 2.0);
        }
    }

    // ------------------------------------------------------- staying together

    /// Nobody gets out of the window: whoever goes too far is held back, and if
    /// they insist, or fall, the others are drawn along.
    fn keep_together(&mut self) {
        let (cx, cy) = self.midst();
        let mut call = None;
        self.each_up(|r| {
            let (x, y) = r.p.a.mid();
            let (dx, dy) = (x - cx, y - cy);
            let out = dx.abs() > LEASH.0 && r.p.a.vx * dx > 0.0;
            if out {
                r.p.a.vx = 0.0;
                r.party.strain += 1;
                if r.party.strain == 20 {
                    r.cues.push(Cue::Own("WAIT FOR THE OTHERS, OR PULL THEM ALONG"));
                }
            } else {
                r.party.strain = (r.party.strain - 2).max(0);
            }
            let speed = r.p.a.vx.hypot(r.p.a.vy) + r.party.strain as f32 * 10.0;
            let too_far = dx.abs() > LEASH.0 + 30.0 || dy.abs() > LEASH.1 || r.party.strain > STRAIN;
            // Of those at either end, the one who is on the move leads.
            if too_far && call.is_none_or(|(_, s)| speed > s) {
                call = Some((r.party.turn, speed));
            }
        });
        let Some((to, _)) = call else { return };
        let a = self.whereabouts(to).0.a;
        self.each_up(|r| {
            r.party.strain = 0;
            let (x, y) = r.p.a.mid();
            if r.party.turn != to && (x - a.mid().0).hypot(y - a.mid().1) > 120.0 {
                r.leave();
                r.arrive_by(&a);
                r.cues.push(Cue::Own("DRAWN AFTER YOUR FRIENDS"));
            }
        });
    }

    /// On the way to another waystone: everyone goes, and the fallen are carried.
    fn go_along(&mut self) {
        let t = self.turns().find(|t| self.whereabouts(*t).1 == State::Down).unwrap_or(0);
        self.face(t);
        self.release();
        if (0..5).any(|_| self.dig()) {
            let a = self.p.a;
            self.each(|r| {
                if r.party.turn != t {
                    r.leave();
                    r.arrive_by(&a);
                    if let Some(id) = r.laid.take() {
                        r.world.drop_doll(id);
                    }
                }
            });
            self.note_place();
        }
        self.face(0);
    }

    // ------------------------------------------------------------ the fallen

    /// Who of the fallen is within reach of whoever's turn it is.
    pub fn fallen(&self) -> Option<usize> {
        let (x, y) = self.p.a.mid();
        self.turns().filter(|t| *t != self.party.turn).find(|t| {
            let (p, state) = self.whereabouts(*t);
            let (px, py) = p.a.mid();
            state == State::Dead && (px - x).abs() < REACH.0 && (py - y).abs() < REACH.1
        })
    }

    fn by_the_fallen(&self) -> bool {
        self.fallen().is_some()
    }

    /// How far along someone is with being raised.
    pub fn help_of(&self, turn: usize) -> i32 {
        let own = self.party.turn;
        match turn {
            _ if turn == own => self.party.help,
            0 => self.party.rest[own - 1].help,
            _ => self.party.rest[turn - 1].help,
        }
    }

    /// Whoever holds on to what is left of a friend for long enough gets them
    /// back. A blow, or a step away, and it slips.
    fn raise_fallen(&mut self, inp: &[Input; SEATS]) {
        let mut held: Vec<(usize, Actor)> = Vec::new();
        self.each_up(|r| {
            if r.state == State::Play && inp[r.party.seat].hold && r.p.flash == 0 && r.p.dodge == 0 && r.p.swing.is_none() {
                held.extend(r.fallen().map(|t| (t, r.p.a)));
            }
        });
        self.each(|r| {
            if r.state != State::Dead {
                r.party.help = 0;
                return;
            }
            let Some((_, by)) = held.iter().find(|h| h.0 == r.party.turn) else {
                r.party.help = (r.party.help - 3).max(0);
                return;
            };
            r.party.help += 1;
            let (x, y) = r.p.a.mid();
            if r.party.help % 8 == 0 {
                r.world.spray(x, y, crate::cells::ASH, 1, 60.0);
            }
            if r.party.help >= RAISE {
                r.stand_up(by);
            }
        });
    }

    /// Back on their feet, where their friend is.
    fn stand_up(&mut self, by: &Actor) {
        if let Some(id) = self.laid.take() {
            self.world.drop_doll(id);
        }
        self.party.help = 0;
        self.state = State::Play;
        self.world.pawn_solid(true);
        self.arrive_by(by);
        let p = &mut self.p;
        p.hp = p.max_hp * BACK;
        p.status = Status::default();
        (p.safe, p.shine) = (120, 60);
        self.cues.push(Cue::Heal);
        self.cues.push(Cue::Own("BACK ON YOUR FEET"));
    }

    // --------------------------------------------------------------- choosing

    /// Everybody else goes on while someone chooses, so what they choose from
    /// may change, or go.
    fn keep_place(&mut self) {
        let State::Choose(pick) = self.state else { return };
        let gone = match pick.why {
            Why::Site(_) => {
                let at = self.party.place;
                let s = self.sites.iter().position(|s| !s.used && Some((s.x, s.y)) == at);
                match s.filter(|_| self.is_close(at)) {
                    Some(s) => {
                        let why = Why::Site(s);
                        self.state = State::Choose(self.sites[s].offer.map_or(Pick { why, ..pick }, |now| Pick { why, ..now }));
                        false
                    }
                    None => true,
                }
            }
            Why::End => !self.at_exit(),
            Why::Boon => false,
        };
        if gone {
            self.leave();
        }
    }

    fn is_close(&self, at: Option<(i32, i32)>) -> bool {
        let (x, y) = self.p.a.mid();
        at.is_some_and(|(sx, sy)| (sx as f32 - x).abs() < 40.0 && (sy as f32 - y).abs() < 50.0)
    }

    /// What someone picked, or whether they walk away. Returns whether it came
    /// to anything.
    pub fn act(&mut self, seat: usize, deed: Deed) -> bool {
        let Some(t) = self.turn_of(seat) else { return false };
        self.face(t);
        self.keep_place();
        let done = self.make(deed);
        self.face(0);
        done
    }

    /// The same for whoever's turn it is.
    pub fn make(&mut self, deed: Deed) -> bool {
        match deed {
            Deed::Take(i) => {
                let out = matches!(self.state, State::Choose(p) if p.cards.get(i) == Some(&Some(Card::Out)));
                if out && !self.all_here() {
                    self.cues.push(Cue::Own("NOT WITHOUT THE OTHERS"));
                    return false;
                }
                self.choose(i)
            }
            Deed::Leave => self.leave(),
            Deed::Draught => self.buy_draught(),
            Deed::Travel(to) => self.bound.is_none() && to != self.tract() && self.travel_later(to),
        }
    }

    /// Who this was, if they were here before.
    pub fn knows(&self, token: u32) -> Option<Class> {
        self.party.gone.iter().find(|o| o.token == token).map(|o| o.p.class)
    }

    /// Whether everyone is on their feet and at the way out.
    fn all_here(&self) -> bool {
        let (x, y) = self.p.a.mid();
        self.turns().all(|t| {
            let (px, py) = self.whereabouts(t).0.a.mid();
            self.is_up(t) && (px - x).abs() < 80.0 && (py - y).abs() < 60.0
        })
    }

    fn travel_later(&mut self, to: Tract) -> bool {
        let patient = std::mem::replace(&mut self.patient, true);
        let went = self.travel(to);
        self.patient = patient;
        went
    }

    /// Boils the game down to a number, to tell whether two copies of it have
    /// gone different ways.
    pub fn imprint(&self) -> u32 {
        let mut h = 0x811C_9DC5u32;
        let mut eat = |v: u32| h = (h ^ v).wrapping_mul(0x0100_0193).rotate_left(5);
        let g = &self.world.grid;
        for v in [self.ticks, self.kills, self.rng.0, g.rng, g.tick, g.visited] {
            eat(v);
        }
        for t in self.turns() {
            let p = self.whereabouts(t).0;
            for v in [p.a.x.to_bits(), p.a.y.to_bits(), p.hp.to_bits(), p.gold, p.xp] {
                eat(v);
            }
        }
        for v in self.mobs.iter().flat_map(|m| [m.a.x, m.a.y, m.hp]) {
            eat(v.to_bits());
        }
        for v in self.world.bodies.iter().flatten().flat_map(|b| [b.pose.x, b.pose.y]) {
            eat(v.to_bits());
        }
        h
    }
}

impl World {
    /// Changes how wide the window is, round this place. Bodies stay as they
    /// are, and everything else is put away and fetched again.
    fn widen(&mut self, n: i32, x: f32, y: f32) {
        if self.grid.n == n {
            return;
        }
        for s in 0..self.bodies.len() {
            self.unstamp(s);
        }
        self.unload_all(n);
        self.focus(x, y);
        for s in 0..self.bodies.len() {
            self.stamp(s);
        }
    }
}
