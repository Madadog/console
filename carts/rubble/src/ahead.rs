//! Shows a player's own doings at once. What they press only counts when it has
//! been to whoever's game it is and back, so that everyone's copy goes the same
//! way. Until then they are shown another copy that has it already: `fork.rs`.
//!
//! The host waits a single tick, and a slow computer has no time for a second
//! copy. For those `foresee.rs` works out where only their own body will be. The
//! real `Run` knows nothing of either.

use crate::actor::Actor;
use crate::fork::Fork;
use crate::game::*;
use crate::sfx;
use crate::world::Fx;
use crate::sim::*;
use amigo_sdk::net;
use std::collections::VecDeque;

/// The most ticks to look ahead. On a worse line it is only part of the way.
const FAR: usize = 45;
/// How much of a mistake is left after a tick, and from how many cells on it
/// is no use to hide it.
const FADE: f32 = 0.86;
const LEAP: f32 = 48.0;
/// Ticks within which a sound that was played early comes round.
const EARLY: i32 = 90;
/// The share of time in percent that has to be left over with a second copy, for
/// how many ticks it may be less, and how long to do without one after that,
/// longer each time.
const SPARE: i32 = 22;
const PANT: u32 = 45;
const NAP: u32 = 900;

#[derive(Default)]
pub(crate) struct Ahead {
    /// What was sent and hasn't come back: the keys, if it was those.
    sent: VecDeque<Option<Input>>,
    /// Where the body was seen to be after all of that, without `off`.
    last: Option<(f32, f32)>,
    /// How far from there it is shown, so that it needn't jump.
    off: (f32, f32),
    /// The body as it is to be drawn, when that isn't where it is.
    pub seen: Option<Player>,
    /// Sounds already played: jumps, dodges and blows, and ticks to forget them.
    heard: [(u32, i32); 3],
    pub fork: Fork,
    /// What was told of the fork that the real run hasn't come to yet: whose it
    /// is, and ticks to forget it.
    cues: Vec<(Cue, usize, i32)>,
    fx: Vec<(Fx, i32)>,
    /// Ticks without enough time, ticks of rest, and how many rests there were.
    pant: u32,
    nap: u32,
    naps: u32,
}

/// Where a cue is about, if it is about a place.
fn place_of(c: &Cue) -> Option<(f32, f32)> {
    use Cue::*;
    match *c {
        Hit(x, y, _) | Kill(x, y) | Warn(x, y) | Quake(x, y) | Block(x, y) | Drip(x, y, ..) | Arc(x, y, ..) | Burst(x, y, ..) | Stick(x, y) | Hiss(x, y) | Click(x, y) | Hum(x, y) | Gulp(x, y) | Bolt(x, y) => Some((x, y)),
        _ => None,
    }
}

/// Whether two things that happened are likely the same.
fn alike(a: &Cue, b: &Cue) -> bool {
    let near = match (place_of(a), place_of(b)) {
        (Some(a), Some(b)) => (a.0 - b.0).hypot(a.1 - b.1) < 60.0,
        _ => true,
    };
    core::mem::discriminant(a) == core::mem::discriminant(b) && near
}

/// What is only told once it is certain.
fn is_grave(c: &Cue) -> bool {
    use Cue::*;
    matches!(c, Die | Level | Found(_) | Enter | Stone | Won | Say(_) | Own(_))
}

impl Ahead {
    /// Leaves in `live` what is to be told now: what happened in it, and what
    /// happened in the real run without having been told before.
    fn sort_out(&mut self, real: &mut Run) {
        for c in &mut self.cues {
            c.2 -= 1;
        }
        for f in &mut self.fx {
            f.1 -= 1;
        }
        self.cues.retain(|c| c.2 > 0);
        self.fx.retain(|f| f.1 > 0);
        let Some(live) = self.fork.run() else { return };
        let mut tell: Vec<(Cue, usize)> = Vec::new();
        let mut told = Vec::new();
        for (i, c) in live.cues.iter().enumerate().filter(|(_, c)| !is_grave(c)) {
            let who = live.party.whose(i);
            tell.push((*c, who));
            if !matches!(c, Cue::As(_)) {
                told.push((*c, who, EARLY));
            }
        }
        let mut kind = None;
        for (i, c) in real.cues.iter().enumerate() {
            let who = real.party.whose(i);
            if matches!(c, Cue::As(_)) {
                kind = Some(*c);
                continue;
            }
            let kind = kind.take();
            if let Some(k) = self.cues.iter().position(|t| t.1 == who && alike(&t.0, c)) {
                self.cues.remove(k);
                continue;
            }
            tell.extend(kind.into_iter().chain([*c]).map(|c| (c, who)));
        }
        self.cues.append(&mut told);
        live.party.said = tell.iter().enumerate().map(|(i, t)| (i, t.1)).collect();
        live.cues = tell.into_iter().map(|t| t.0).collect();
        let at = |f: &Fx| match *f {
            Fx::Thud(x, y, _) | Fx::Crack(x, y, _) | Fx::Boom(x, y, _) => (x, y),
        };
        let fresh = live.fx.clone();
        for f in &real.fx {
            let (x, y) = at(f);
            let same = |t: &(Fx, i32)| core::mem::discriminant(&t.0) == core::mem::discriminant(f) && (at(&t.0).0 - x).hypot(at(&t.0).1 - y) < 60.0;
            match self.fx.iter().position(same) {
                Some(k) => drop(self.fx.remove(k)),
                None => live.fx.push(*f),
            }
        }
        self.fx.extend(fresh.into_iter().map(|f| (f, EARLY)));
    }

    /// Whether there is time for a second copy.
    fn is_fit(&mut self) -> bool {
        if self.nap > 0 {
            self.nap -= 1;
            return false;
        }
        self.pant = if net::spare() < SPARE { self.pant + 1 } else { self.pant.saturating_sub(2) };
        if self.pant > PANT {
            (self.pant, self.nap) = (0, NAP << self.naps.min(6));
            self.naps += 1;
        }
        self.nap == 0
    }

    /// Something was sent.
    pub fn said(&mut self, keys: Option<Input>) {
        self.sent.push_back(keys);
        while self.sent.len() > net::pending() {
            self.sent.pop_front();
        }
    }

    /// Whether this cue of one's own was heard when the key went down.
    pub fn was_heard(&mut self, c: &Cue) -> bool {
        let k = match c {
            Cue::Jump => 0,
            Cue::Dodge => 1,
            Cue::Swing => 2,
            _ => return false,
        };
        let h = &mut self.heard[k];
        let was = h.0 > 0;
        h.0 = h.0.saturating_sub(1);
        was
    }

    fn rest(&mut self) {
        (self.last, self.off, self.seen) = (None, (0.0, 0.0), None);
        self.fork.drop();
    }
}

impl Game {
    /// Where one's own body is seen.
    pub(crate) fn mine_at(&self, run: &Run) -> Actor {
        self.table.ahead.seen.as_ref().map_or(run.p.a, |p| p.a)
    }

    /// Looks ahead by all that is on its way. `Run::p` is whoever looks at this
    /// screen.
    pub(crate) fn look_on(&mut self, still: bool) {
        let Screen::Run(run) = &mut self.screen else { return };
        let ahead = &mut self.table.ahead;
        for h in &mut ahead.heard {
            h.1 -= 1;
            if h.1 <= 0 {
                h.0 = 0;
            }
        }
        while ahead.sent.len() > net::pending() {
            ahead.sent.pop_front();
        }
        let free = run.state == State::Play && !still && run.bound.is_none() && !run.is_lost() && !run.is_won();
        if !free {
            return ahead.rest();
        }
        if self.table.me > 0 && ahead.is_fit() {
            let others = self.table.chairs.map(|c| c.keys);
            ahead.fork.follow(run, self.table.me, ahead.sent.iter().flatten().copied(), &others);
            ahead.sort_out(run);
            let off = ahead.fork.off;
            if let Some(live) = ahead.fork.run() {
                let mut p = live.p.clone();
                (p.a.x, p.a.y) = (p.a.x + off.0, p.a.y + off.1);
                (ahead.last, ahead.off, ahead.seen) = (None, (0.0, 0.0), Some(p));
                return;
            }
        } else {
            ahead.fork.drop();
        }
        if run.p.hang.is_some() {
            return (ahead.last, ahead.seen) = (None, None);
        }
        let skip = ahead.sent.len().saturating_sub(FAR);
        let (mut p, before, did) = run.foresee(ahead.sent.iter().skip(skip).flatten());
        // It was thought to be there by now, and is seen to be here after all.
        if let Some((x, y)) = ahead.last {
            ahead.off.0 += x - before.0;
            ahead.off.1 += y - before.1;
        }
        ahead.last = Some((p.a.x, p.a.y));
        ahead.off = (ahead.off.0 * FADE, ahead.off.1 * FADE);
        if ahead.off.0.hypot(ahead.off.1) > LEAP {
            ahead.off = (0.0, 0.0);
        }
        (p.a.x, p.a.y) = (p.a.x + ahead.off.0, p.a.y + ahead.off.1);
        let sounds = [(did.jump, sfx::JUMP), (did.dodge, sfx::DODGE), (did.swing, sfx::SWINGS[p.class as usize])];
        for (h, (now, sound)) in ahead.heard.iter_mut().zip(sounds) {
            if now {
                *h = (h.0 + 1, EARLY);
                self.sfx.play(0, sound);
            }
        }
        ahead.seen = Some(p);
    }

    /// Does something with the copy that is shown in place of the real run.
    pub(crate) fn as_seen(&mut self, f: impl FnOnce(&mut Game)) {
        let mut fork = std::mem::take(&mut self.table.ahead.fork);
        let mut trade = |g: &mut Game| {
            if let (Screen::Run(run), Some(live)) = (&mut g.screen, fork.run()) {
                std::mem::swap(run, live);
            }
        };
        trade(self);
        f(self);
        trade(self);
        self.table.ahead.fork = fork;
    }

    /// The same, with everyone where they are to be drawn.
    pub(crate) fn as_drawn(&mut self, f: impl FnOnce(&mut Game)) {
        self.dress();
        self.as_seen(f);
        self.dress();
    }

    fn dress(&mut self) {
        if let Screen::Run(run) = &mut self.screen {
            self.table.ahead.fork.dress(run);
        }
    }

    /// The player at this screen.
    pub(crate) fn draw_mine(&mut self) {
        let Some(mut seen) = self.table.ahead.seen.take() else {
            let Screen::Run(run) = &self.screen else { return };
            return self.draw_player(run);
        };
        // Everything but how it moves is as it really is.
        let Screen::Run(run) = &mut self.screen else { return };
        std::mem::swap(&mut run.p, &mut seen);
        let Screen::Run(run) = &self.screen else { return };
        self.draw_player(run);
        let Screen::Run(run) = &mut self.screen else { return };
        std::mem::swap(&mut run.p, &mut seen);
        self.table.ahead.seen = Some(seen);
    }
}
