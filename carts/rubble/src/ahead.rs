//! Shows a player's own moves at once. What they press only counts when it has
//! been to whoever's game it is and back, so that everyone's copy goes the same
//! way. Until then `foresee.rs` works out where it will take them, and that is
//! what they see on their own screen. `Run` knows nothing of it.

use crate::actor::Actor;
use crate::game::*;
use crate::sfx;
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
}

impl Ahead {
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
        let Screen::Run(run) = &self.screen else { return };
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
        let free = run.state == State::Play && !still && run.p.hang.is_none() && run.bound.is_none() && !run.is_lost() && !run.is_won();
        if !free {
            return ahead.rest();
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
