//! Playing with others: who is here, what they do, and how each sees it on
//! their own screen.
//!
//! In here one part has to go the same way on everyone's computer, and the rest
//! is only about whoever sits at this one. The first comes first in every tick,
//! up to `Game::see_to_mine`. It may not look at the keys, the camera, or whose
//! screen this is.

use crate::game::*;
use crate::hud::*;
use crate::ladder::{listed_at, read_on};
use crate::map_view::Sheet;
use crate::party::{Deed, RAISE, SEATS};
use crate::sfx;
use crate::sim::*;
use crate::wire::{listen, Chair, Word, LONG};
use amigo_sdk::*;

/// What each seat is known by.
pub(crate) const SEAT: [u32; SEATS] = [0xFFD35AFF, 0x7AC8FFFF, 0x9CE870FF, 0xFF8CC8FF];
const NAMES: [&str; SEATS] = ["P1", "P2", "P3", "P4"];
pub(crate) const IS_DOWN: [&str; SEATS] = ["P1 IS DOWN. HOLD ON TO THEM TO BRING THEM BACK", "P2 IS DOWN. HOLD ON TO THEM TO BRING THEM BACK", "P3 IS DOWN. HOLD ON TO THEM TO BRING THEM BACK", "P4 IS DOWN. HOLD ON TO THEM TO BRING THEM BACK"];
const HAS_COME: [&str; SEATS] = ["", "P2 IS HERE", "P3 IS HERE", "P4 IS HERE"];
const YOU_ARE: [&str; SEATS] = ["", "YOU ARE P2", "YOU ARE P3", "YOU ARE P4"];
const HAS_GONE: [&str; SEATS] = ["", "P2 HAS LEFT", "P3 HAS LEFT", "P4 HAS LEFT"];
/// Ticks between one comparison of everyone's game and the next.
const COMPARE: u32 = 60;
/// Ticks to wait for an answer before a card can be asked for again.
const PATIENCE: i32 = 60;
/// Ticks for which the camera stays with one's own body, and how near a friend
/// has to be for it to stay longer.
const WAKE: i32 = 150;
const NEAR: f32 = 230.0;

#[derive(Default)]
pub(crate) struct Table {
    pub(crate) chairs: [Chair; SEATS],
    /// Ticks since the run ended.
    over: u32,

    // The rest is about this screen only.
    /// Whether the last tick was played with others, and in which seat.
    on: bool,
    pub(crate) me: usize,
    /// What the player was doing a tick ago, by kind.
    was: Option<core::mem::Discriminant<State>>,
    /// Ticks left to wait for an answer.
    asked: i32,
    /// Ticks since they fell.
    down: i32,
    pub(crate) ahead: crate::ahead::Ahead,
}

/// The keys that work menus.
#[derive(Clone, Copy)]
pub(crate) struct Hands {
    pub ok: bool,
    pub left: bool,
    pub right: bool,
    pub click: bool,
}

impl Hands {
    pub fn now() -> Hands {
        Hands {
            ok: btnp(BTN_A) || btnp(START) || keyp(keys::ENTER) || keyp(b'J' as u32),
            left: btnp(LEFT_PAD) || keyp(b'A' as u32),
            right: btnp(RIGHT_PAD) || keyp(b'D' as u32),
            click: mouse_pressed() & MOUSE_LEFT != 0,
        }
    }
}

/// The players other than this one, by seat.
pub(crate) fn others(run: &Run) -> impl Iterator<Item = (usize, &Player)> {
    (0..SEATS).filter(|s| *s != run.party.seat).filter_map(|s| Some((s, run.whereabouts(run.turn_of(s)?).0)))
}

impl Game {
    /// Whether there is anyone else, playing or about to.
    pub(crate) fn is_shared(&self) -> bool {
        net::seats() & !1 != 0 && self.demo.is_none() && matches!(self.screen, Screen::Run(_)) && self.works.is_none() && self.dawn.is_none()
    }

    /// Whether whoever is looking has a body in this run.
    pub(crate) fn is_playing(&self, run: &Run) -> bool {
        !self.table.on || run.turn_of(self.table.me).is_some()
    }

    /// Lets others in while there is a run for them to join.
    pub(crate) fn open_the_door(&self) {
        let ended = |r: &Run| !self.table.on && matches!(r.state, State::Dead | State::Won);
        net::open(self.demo.is_none() && !self.leaving && matches!(&self.screen, Screen::Run(r) if !ended(r)));
    }

    /// Everyone else has gone.
    pub(crate) fn alone_again(&mut self) {
        for c in &mut self.table.chairs {
            c.taken = false;
        }
        self.table.ahead = Default::default();
        if !std::mem::take(&mut self.table.on) {
            return;
        }
        (self.table.over, self.table.asked) = (0, 0);
        if let Screen::Run(run) = &mut self.screen {
            for s in 1..SEATS {
                run.part(s);
            }
        }
    }

    /// A tick with others.
    pub(crate) fn update_together(&mut self, hands: Hands) {
        let me = net::me();
        if !self.table.on || self.table.me != me {
            self.sit_down(me);
        }
        let words = self.hear_all();
        let Screen::Run(run) = &mut self.screen else { return };
        if self.leaving {
            if self.diary.close(run, &self.best, &mut self.kept) {
                (self.leaving, self.screen) = (false, Screen::Title);
            }
            return;
        }
        run.face(0);
        run.view = None;
        self.feel.falling = run.turn_of(me).map_or(0.0, |t| run.whereabouts(t).0.a.vy);
        let still = stands_still(run, &self.table.chairs);
        if !still {
            run.tick_all(&self.table.chairs.map(|c| c.keys));
            if run.cues.iter().any(|c| matches!(c, Cue::Enter | Cue::Stone)) {
                self.diary.hurry();
            }
            if !run.is_lost() && !run.is_won() && run.bound.is_none() {
                self.diary.tick(run, &self.best, &mut self.kept);
            }
        }
        self.come_and_go();
        if self.settle_up(&words) {
            return;
        }
        let Screen::Run(run) = &self.screen else { return };
        if !still && run.ticks.is_multiple_of(COMPARE) {
            net::check(run.imprint());
        }
        self.see_to_mine(hands);
        self.look_on(still);
        self.tell_all();
    }

    /// Reads what came in for this tick.
    fn hear_all(&mut self) -> Vec<(usize, Word)> {
        let (seats, mut words) = (net::seats(), Vec::new());
        let mut buf = [0u8; LONG * 170];
        for (s, c) in self.table.chairs.iter_mut().enumerate() {
            let here = seats >> s & 1 != 0;
            if here && !c.taken {
                c.sit(net::token(s));
            }
            c.taken = here;
            if !here {
                continue;
            }
            let n = net::read(s, &mut buf).min(buf.len());
            words.extend(listen(c, &buf[..n]).into_iter().map(|w| (s, w)));
        }
        words
    }

    /// Bodies for those who came, and none for those who left.
    fn come_and_go(&mut self) {
        let Screen::Run(run) = &mut self.screen else { return };
        for (s, c) in self.table.chairs.iter_mut().enumerate().skip(1) {
            let plays = run.turn_of(s).is_some();
            if !c.taken && plays {
                run.part(s);
                self.feel.tell(crate::feel::Say::Text(HAS_GONE[s]));
            }
            if !c.taken || plays {
                continue;
            }
            // Whoever was here before is let straight in.
            let class = c.wants.map(|k| CLASSES[k]).or(run.knows(c.token));
            let Some(class) = class.filter(|_| run.bound.is_none() && !run.is_lost() && !run.is_won()) else { continue };
            run.join(s, c.token, class);
            (c.wants, c.class) = (None, CLASSES.iter().position(|k| *k == class));
            self.feel.tell(crate::feel::Say::Text(if s == self.table.me { YOU_ARE } else { HAS_COME }[s]));
        }
    }

    /// What everyone chose. `true` if that is the end of it.
    fn settle_up(&mut self, words: &[(usize, Word)]) -> bool {
        let Screen::Run(run) = &mut self.screen else { return true };
        let ended = run.is_lost() || run.is_won();
        if ended {
            self.table.over += 1;
        } else {
            self.table.over = 0;
        }
        if self.table.over == 1 {
            if run.is_won() {
                run.each(|r| r.state = State::Won);
            }
            finish(&mut self.best, &mut self.kept, run);
        }
        let me = net::me();
        let mut told = None;
        for &(seat, w) in words {
            match w {
                Word::Do(deed) if !ended => {
                    let done = run.act(seat, deed);
                    if seat == me {
                        told = Some((deed, done));
                    }
                }
                Word::Join(k) => self.table.chairs[seat].wants = Some(k),
                Word::Later if seat == 0 && !ended && waits(&self.kept, run) => self.leaving = true,
                Word::GiveUp if seat == 0 && !ended => {
                    finish(&mut self.best, &mut self.kept, run);
                    self.screen = Screen::Title;
                    return true;
                }
                Word::Done if seat == 0 && self.table.over > 70 => {
                    self.screen = Screen::Title;
                    return true;
                }
                _ => {}
            }
        }
        if let Some((deed, done)) = told {
            self.table.asked = 0;
            self.answer(deed, done);
        }
        false
    }

    // -------------------------------------------------------- this one's own

    /// Whose screen this is has changed: the game began, or came from another
    /// computer, with whatever they were looking at.
    fn sit_down(&mut self, me: usize) {
        let t = &mut self.table;
        (t.on, t.me, t.was, t.asked, t.down) = (true, me, None, 0, 0);
        t.ahead = Default::default();
        if me == 0 {
            return;
        }
        (self.map, self.paused, self.sure, self.read, self.shake, self.over) = (false, false, false, None, 0.0, 0);
        self.mouse = mouse_inside();
        self.pops.clear();
        self.flashes.clear();
        self.pick = t.chairs[me].class.unwrap_or(self.pick);
        if let Screen::Run(run) = &mut self.screen {
            run.face(run.turn_of(me).unwrap_or(0));
            let (x, y) = run.p.a.mid();
            self.cam = frame_on(run, x, y);
            self.feel = crate::feel::Feel::on(run);
            self.air = air(run);
            run.face(0);
        }
    }

    /// From here on `Run::p` is whoever looks at this screen, until the next
    /// tick begins.
    fn see_to_mine(&mut self, hands: Hands) {
        let me = self.table.me;
        let Screen::Run(run) = &mut self.screen else { return };
        run.face(run.turn_of(me).unwrap_or(0));
        self.table.asked = (self.table.asked - 1).max(0);
        if mouse_delta() != (0.0, 0.0) || hands.click {
            self.mouse = mouse_inside();
        }
        if run.is_lost() || run.is_won() {
            self.over = self.table.over;
            let done = me == 0 && self.over > 70 && (hands.ok || hands.click);
            if done {
                self.say(Word::Done);
            }
            return self.watch();
        }
        if run.turn_of(me).is_none() {
            // They look on over the first player's shoulder while they choose.
            self.watch();
            let on_tile = self.pick_class(hands).is_some();
            if self.table.asked == 0 && (hands.ok || hands.click && on_tile) {
                self.sfx.play(2, sfx::PICK);
                self.say(Word::Join(self.pick));
            }
            return;
        }
        let now = Some(core::mem::discriminant(&run.state));
        if std::mem::replace(&mut self.table.was, now) != now {
            (self.over, self.choice, self.table.asked, self.table.down) = (0, 0, 0, 0);
            self.sheet = Sheet::on(run.tract());
        }
        let mut keys = Input::default();
        match run.state {
            State::Dead => {
                self.table.down += 1;
                (self.map, self.paused) = (false, false);
                self.watch();
            }
            State::Choose(_) | State::Map => {
                (self.map, self.paused) = (false, false);
                if self.table.asked > 0 {
                    self.over += 1;
                } else if let Some(deed) = self.menus(hands) {
                    self.say(Word::Do(deed));
                }
                self.look_ahead(None);
            }
            State::Play => {
                let turned = self.unfold();
                if self.paused {
                    self.leaf(hands);
                    self.leave_or_give_up();
                } else if !self.map && !turned {
                    keys = read_input(self.cam, self.mouse);
                }
                self.look_ahead(keys.aim);
            }
            State::Down | State::Won => {}
        }
        let away = self.map || self.paused;
        net::send(&Word::Keys(keys, away).pack());
        self.table.ahead.said(Some(keys));
    }

    /// Asks for something that needs an answer.
    fn say(&mut self, w: Word) {
        self.table.asked = PATIENCE;
        net::send(&w.pack());
        self.table.ahead.said(None);
    }

    /// The first player can end the run for everyone.
    fn leave_or_give_up(&mut self) {
        let Screen::Run(run) = &self.screen else { return };
        if self.table.me != 0 || self.table.asked > 0 {
            return;
        }
        if !self.sure && (keyp(b'L' as u32) || (self.pad && btnp(BTN_Y))) && waits(&self.kept, run) {
            self.sfx.play(2, sfx::PICK);
            self.say(Word::Later);
        } else if keyp(b'G' as u32) || (self.pad && btnp(BTN_B)) {
            self.sfx.play(2, sfx::MOVE);
            if self.sure {
                self.say(Word::GiveUp);
            }
            self.sure = true;
        }
    }

    /// For those without a body of their own to look after: the camera goes with
    /// what is left of them, and then with whoever is nearest.
    fn watch(&mut self) {
        let Screen::Run(run) = &self.screen else { return };
        let (x, y) = run.p.a.mid();
        let near = run
            .turns()
            .filter(|t| run.is_up(*t))
            .map(|t| run.whereabouts(t).0.a.mid())
            .min_by(|a, b| (a.0 - x).hypot(a.1 - y).total_cmp(&(b.0 - x).hypot(b.1 - y)));
        let to = near.filter(|n| self.table.down > WAKE && (n.0 - x).hypot(n.1 - y) > NEAR).unwrap_or((x, y));
        let to = frame_on(run, to.0, to.1);
        self.cam.0 += (to.0 - self.cam.0) * 0.1;
        self.cam.1 += (to.1 - self.cam.1) * 0.1;
        self.breathe();
    }

    // ------------------------------------------------ the same when alone

    /// Lets everyone know what happened, once: nothing clears these while the
    /// game waits.
    pub(crate) fn tell_all(&mut self) {
        let tell = |g: &mut Game| {
            g.react();
            if let Screen::Run(run) = &mut g.screen {
                run.cues.clear();
                run.fx.clear();
                run.party.said.clear();
            }
        };
        self.as_seen(tell);
        if let Screen::Run(run) = &mut self.screen {
            run.cues.clear();
            run.fx.clear();
            run.party.said.clear();
        }
    }

    /// Goes through the classes. Returns the one that is pointed at.
    pub(crate) fn pick_class(&mut self, h: Hands) -> Option<usize> {
        let over = tile_at(mouse());
        let n = CLASSES.len();
        let old = self.pick;
        if h.left {
            self.pick = (self.pick + n - 1) % n;
        }
        if h.right {
            self.pick = (self.pick + 1) % n;
        }
        if let Some(i) = over.filter(|_| mouse_delta() != (0.0, 0.0) || h.click) {
            self.pick = i;
        }
        if old != self.pick {
            self.sfx.play(2, sfx::MOVE);
        }
        over
    }

    /// Opens and shuts the map and the pack. `true` if that was all for now.
    pub(crate) fn unfold(&mut self) -> bool {
        let Screen::Run(run) = &self.screen else { return false };
        let shut = self.map && (keyp(b'E' as u32) || btnp(BTN_B) || mouse_pressed() & MOUSE_RIGHT != 0);
        if run.state == State::Play && !self.paused && self.demo.is_none() && (keyp(b'M' as u32) || btnp(SELECT) || shut) {
            (self.map, self.sheet, self.shake) = (!self.map, Sheet::on(run.tract()), 0.0);
            self.sfx.play(2, sfx::MOVE);
            return true;
        }
        // START on a pad uses what is there, and otherwise pauses.
        let idle = run.near_site().is_none() && run.fallen().is_none() && !(run.at_exit() && run.is_last());
        let start = self.pad && btnp(START) && (idle || self.paused);
        if (keyp(b'P' as u32) || start) && run.state == State::Play {
            (self.paused, self.sure, self.shake, self.read) = (!self.paused, false, 0.0, None);
            self.sfx.play(2, sfx::MOVE);
            return start;
        }
        false
    }

    /// Reads about what one has, with the pack open.
    pub(crate) fn leaf(&mut self, h: Hands) {
        let Screen::Run(run) = &self.screen else { return };
        let n = run.p.carried().len();
        let up = btnp(UP_PAD) || keyp(b'W' as u32);
        let down = btnp(DOWN_PAD) || keyp(b'S' as u32);
        let old = self.read;
        for (_, d) in [(h.left, (-1, 0)), (h.right, (1, 0)), (up, (0, -1)), (down, (0, 1))].iter().filter(|w| w.0) {
            self.read = read_on(self.read, n, *d);
        }
        if mouse_delta() != (0.0, 0.0) || h.click {
            self.read = listed_at((mouse().0 - W / 2, mouse().1), n);
        }
        if old != self.read && self.read.is_some() {
            self.sfx.play(2, sfx::MOVE);
        }
    }

    /// Goes through cards, or over the map at a waystone. Returns what is chosen.
    pub(crate) fn menus(&mut self, h: Hands) -> Option<Deed> {
        let Screen::Run(run) = &self.screen else { return None };
        self.over += 1;
        let away = keyp(b'E' as u32) || mouse_pressed() & MOUSE_RIGHT != 0;
        let State::Choose(pick) = run.state else {
            let ways = [(h.left, (-1, 0)), (h.right, (1, 0)), (btnp(UP_PAD) || keyp(b'W' as u32), (0, -1)), (btnp(DOWN_PAD) || keyp(b'S' as u32), (0, 1))];
            for (_, d) in ways.iter().filter(|w| w.0) {
                let went = self.sheet.step(run, *d);
                self.sfx.play(2, if went { sfx::MOVE } else { sfx::NO });
            }
            let over = self.sheet.under(run, mouse());
            if let Some(t) = over.filter(|t| *t != self.sheet.pick && (mouse_delta() != (0.0, 0.0) || h.click)) {
                self.sheet.pick = t;
                self.sfx.play(2, sfx::MOVE);
            }
            if self.over > 8 && (away || btnp(BTN_B)) {
                return Some(Deed::Leave);
            }
            return (self.over > 20 && (h.ok || (h.click && over.is_some()))).then_some(Deed::Travel(self.sheet.pick));
        };
        let n = slots(&pick) as usize;
        let over = card_at(mouse(), n as i32);
        let old = self.choice;
        if h.left {
            self.choice = (self.choice + n - 1) % n;
        }
        if h.right {
            self.choice = (self.choice + 1) % n;
        }
        if let Some(i) = over.filter(|_| mouse_delta() != (0.0, 0.0) || h.click) {
            self.choice = i;
        }
        if old != self.choice {
            self.sfx.play(2, sfx::MOVE);
        }
        let site = matches!(pick.why, Why::Site(_));
        if keyp(b'H' as u32) || (btnp(BTN_B) && !site) {
            return Some(Deed::Draught);
        }
        // A moment's pause, so a held attack doesn't choose.
        if self.over > 8 && (away || (btnp(BTN_B) && site)) {
            return Some(Deed::Leave);
        }
        (self.over > 20 && (h.ok || (h.click && over.is_some()))).then_some(Deed::Take(self.choice))
    }

    /// The sound of what came of it.
    pub(crate) fn answer(&mut self, deed: Deed, done: bool) {
        self.sfx.play(2, match deed {
            _ if !done => sfx::NO,
            Deed::Draught => sfx::HEAL,
            Deed::Leave => sfx::MOVE,
            _ => sfx::PICK,
        });
        if done && matches!(deed, Deed::Take(_)) {
            self.over = 0;
        }
    }

    /// The light there is changes slowly.
    fn breathe(&mut self) {
        let Screen::Run(run) = &self.screen else { return };
        let want = air(run);
        for (a, b) in self.air.iter_mut().zip(want) {
            *a += (b - *a) * 0.03;
        }
    }

    /// Looks a little ahead of the player, towards the aim.
    pub(crate) fn look_ahead(&mut self, aim: Option<(f32, f32)>) {
        self.breathe();
        let Screen::Run(run) = &self.screen else { return };
        let a = self.mine_at(run);
        let (x, y) = a.mid();
        let look = match aim {
            Some((ax, ay)) => ((ax - x).clamp(-150.0, 150.0) * 0.13, (ay - y).clamp(-100.0, 100.0) * 0.13),
            None => (a.face * 14.0, 0.0),
        };
        let to = frame_on(run, x + look.0, y + look.1);
        self.cam.0 += (to.0 - self.cam.0) * 0.14;
        self.cam.1 += (to.1 - self.cam.1) * 0.14;
    }

    // ------------------------------------------------------------------ draw

    /// Everyone else, with whatever they left lying about.
    pub(crate) fn draw_others(&mut self) {
        let Screen::Run(run) = &mut self.screen else { return };
        if !self.table.on {
            return;
        }
        let mine = run.turn_of(self.table.me);
        for s in 0..SEATS {
            let Screen::Run(run) = &mut self.screen else { return };
            let Some(t) = run.turn_of(s).filter(|t| Some(*t) != mine) else { continue };
            run.face(t);
            let Screen::Run(run) = &self.screen else { return };
            self.draw_tricks(run);
            if !matches!(run.state, State::Dead) {
                self.draw_player(run);
            }
            let Screen::Run(run) = &mut self.screen else { return };
            run.face(mine.unwrap_or(0));
        }
    }

    /// Names over the others' heads, where the fallen lie, and at the edge of the
    /// screen which way everyone is who isn't on it.
    pub(crate) fn draw_pals(&self, run: &Run, cx: i32, cy: i32) {
        if !run.party.is_on() {
            return;
        }
        font(FONT_MICRO, 1);
        for s in 0..SEATS {
            let Some(t) = run.turn_of(s) else { continue };
            let (p, state) = run.whereabouts(t);
            let (x, y) = (p.a.mid().0 as i32, p.a.y as i32);
            let mine = s == run.party.seat && self.is_playing(run);
            let c = SEAT[s];
            if state == State::Dead {
                let up = (self.t / 24 % 2) as i32;
                if !mine {
                    shaded_with(NAMES[s], x, y - 13 - up, c);
                }
                let help = run.help_of(t);
                if help > 0 {
                    rectfill(x - 16, y - 5, 32, 5, INK);
                    rectfill(x - 15, y - 4, 30 * help / RAISE, 3, c);
                }
            }
            if mine {
                continue;
            }
            let (ex, ey) = (x.clamp(cx + 10, cx + W - 10), y.clamp(cy + 30, cy + H - 14));
            if (ex, ey) != (x, y.clamp(cy - 12, cy + H)) && (ex != x || ey != y) && !(x == ex && y > cy - 12 && y < cy + H) {
                // Off to that side.
                let d = ((x - ex) as f32, (y - ey) as f32);
                let k = 7.0 / d.0.hypot(d.1).max(1.0);
                shaded_with(NAMES[s], ex, ey - 2, if state == State::Dead && self.t / 16 % 2 == 0 { BLOOD_RED } else { c });
                let (tx, ty) = (ex as f32 + d.0 * k, ey as f32 + d.1 * k);
                rectfill(tx as i32 - 1, ty as i32, 3, 3, c);
            } else if state != State::Dead {
                let busy = matches!(state, State::Choose(_) | State::Map) || self.table.chairs[s].away;
                shaded_with(if busy { "..." } else { NAMES[s] }, x, y - 15, c);
                rectfill(x - 8, y - 8, 16, 4, 0x140E1CC0);
                rectfill(x - 7, y - 7, (p.hp / p.max_hp * 14.0).ceil().clamp(0.0, 14.0) as i32, 2, c);
            }
        }
    }

    /// For whoever is down while others are not.
    pub(crate) fn draw_down(&self, run: &Run) {
        let dark = (self.table.down * 3).min(90) as u8;
        rectfill(0, 0, W, 26, rgba(8, 4, 12, dark * 2));
        rectfill(0, H - 26, W, 26, rgba(8, 4, 12, dark * 2));
        font(FONT_8X8, 1);
        text_centered("YOU ARE DOWN", W / 2, 9, BLOOD_RED);
        font(FONT_MICRO, 1);
        let help = run.party.help > 0;
        text_centered(if help { "HOLD ON. SOMEBODY HAS YOU" } else { "A FRIEND CAN BRING YOU BACK" }, W / 2, H - 16, if help { GOLD } else { PAPER });
        self.draw_feel(run);
    }

    /// For whoever has just come: who do they want to be?
    pub(crate) fn draw_welcome(&self, run: &Run) {
        rectfill(0, 74, W, H - 74, 0x0A0612D8);
        font(FONT_8X8, 1);
        text_centered("WHO ARE YOU?", W / 2, 82, PAPER);
        font(FONT_MICRO, 1);
        self.draw_classes();
        let c = if self.t / 20 % 3 > 0 { PAPER } else { DIM };
        let s = if self.table.chairs.get(self.table.me).is_some_and(|c| c.wants.is_some()) {
            "A MOMENT"
        } else if self.pad {
            "LEFT RIGHT: CHOOSE    A: JOIN IN"
        } else {
            "A D OR MOUSE: CHOOSE    CLICK OR ENTER: JOIN IN"
        };
        text_centered(s, W / 2, 202, c);
        let _ = run;
    }
}

/// Whether everyone who is on their feet has something else to look at. When
/// that is only one, the game waits for them as it does when they are alone.
fn stands_still(run: &Run, chairs: &[Chair; SEATS]) -> bool {
    if run.bound.is_some() || run.is_lost() || run.is_won() {
        return false;
    }
    (0..SEATS).filter_map(|s| Some((s, run.turn_of(s)?))).filter(|(_, t)| run.is_up(*t)).all(|(s, t)| {
        let state = run.whereabouts(t).1;
        chairs[s].away || matches!(state, State::Choose(_) | State::Map)
    })
}

fn shaded_with(s: &str, x: i32, y: i32, c: u32) {
    shaded(s, x - text_width(s) / 2, y, c);
}

