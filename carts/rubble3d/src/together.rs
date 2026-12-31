//! Playing with others: who is here, what they do, and how each sees it on
//! their own screen.
//!
//! In here one part has to go the same way on everyone's computer, and the rest
//! is only about whoever sits at this one. The first comes first in every tick,
//! up to `Game::see_to_mine`. It may not look at the keys, the eye, how far the
//! picture is, or whose screen this is.

use crate::arms::*;
use crate::atlas::{number, within as within_land};
use crate::cells::NZ;
use crate::game::*;
use crate::hand::*;
use crate::hud::*;
use crate::maths::*;
use crate::party::*;
use crate::player::{Ahead, Hero};
use crate::realm::Came;
use crate::run::*;
use crate::scene::{H, W};
use crate::stalls::StallKind;
use crate::wire::*;
use amigo_sdk::*;
use std::collections::VecDeque;

/// What each seat is known by.
pub(crate) const SEAT: [u32; SEATS] = [0xFFD35A, 0x7AC8FF, 0x9CE870, 0xFF8CC8];
const HAS_COME: [&str; SEATS] = ["", "P2 IS HERE", "P3 IS HERE", "P4 IS HERE"];
const YOU_ARE: [&str; SEATS] = ["", "YOU ARE P2", "YOU ARE P3", "YOU ARE P4"];
const HAS_GONE: [&str; SEATS] = ["", "P2 HAS LEFT", "P3 HAS LEFT", "P4 HAS LEFT"];
const IS_DOWN: [&str; SEATS] = ["P1 IS DOWN. HOLD E NEXT TO THEM", "P2 IS DOWN. HOLD E NEXT TO THEM", "P3 IS DOWN. HOLD E NEXT TO THEM", "P4 IS DOWN. HOLD E NEXT TO THEM"];
/// Ticks between one comparison of everyone's game and the next.
const COMPARE: u32 = 60;
/// Ticks for which a place that was just made lies still, so that everybody's
/// picture of it is there before anything happens.
const WAITS: u32 = 125;
/// Ticks to wait for an answer before something is asked for again.
const PATIENCE: u32 = 90;

#[derive(Default)]
pub(crate) struct Table {
    chairs: [Chair; SEATS],
    /// Ticks until this place comes to life.
    waits: u32,
    /// Ticks since somebody fell out of the bottom.
    falling: u32,

    // The rest is about this screen only.
    /// Whether the last tick was played with others, and in which seat.
    pub(crate) on: bool,
    pub(crate) me: usize,
    asked: u32,
    /// Ticks since the run ended.
    pub(crate) over: u32,
    /// What was sent and hasn't come back.
    sent: VecDeque<Option<Input>>,
    /// Where they will have led, where that was a tick ago, and by how much it
    /// is shown beside that, because it turned out otherwise.
    pub(crate) ahead: Option<Ahead>,
    shown: Option<V3>,
    off: V3,
}

impl Table {
    pub(crate) fn falling(&self) -> u32 {
        self.falling
    }
}

/// What a guest does before they are let in.
#[derive(Default, PartialEq)]
pub(crate) enum Visit {
    #[default]
    No,
    /// Gets a place ready.
    Place,
    /// Has the rest as well, and has to make another place for it.
    Hand,
}

impl Game {
    /// Whether this is somebody else's run.
    pub(crate) fn is_guest(&self) -> bool {
        self.visit != Visit::No || self.table.on && self.table.me != 0
    }

    pub(crate) fn is_shared(&self) -> bool {
        net::seats() & !1 != 0 && self.in_run()
    }
    fn in_run(&self) -> bool {
        matches!(self.state, State::Play | State::Paused | State::Travel)
    }

    /// Lets others in while there is a run for them to join.
    pub(crate) fn open_the_door(&self) {
        if self.is_guest() {
            // Whoever is a guest says the same as the host did.
            return net::open_light(true);
        }
        let ended = !self.table.on && self.making.is_none() && self.run.is_lost();
        let open = self.in_run() && !ended;
        net::open_light(open);
        if open {
            let (depth, seed) = self.making.as_ref().map_or((self.run.depth, self.run.seed), |m| (m.0.depth, m.0.seed));
            let mut b = b"PLAC".to_vec();
            b.extend(depth.to_le_bytes());
            b.extend(seed.to_le_bytes());
            net::place(&b);
        }
    }

    // ------------------------------------------------------------ on the way in

    /// A tick before one is let into somebody else's run. True while that goes on.
    pub(crate) fn visit(&mut self) -> bool {
        if net::seats() != 0 {
            self.visit = Visit::No;
            return false;
        }
        let mut b = vec![0u8; 16];
        let mut n = net::take(&mut b);
        if n == 0 && self.visit == Visit::No && !self.table.on {
            return false;
        }
        if n > b.len() {
            b = vec![0u8; n];
            n = net::take(&mut b);
        }
        let b = &b[..n];
        if let Some(b) = b.strip_prefix(b"PLAC").filter(|b| b.len() == 8) {
            let word = |k: usize| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
            self.come_to(word(0).min(999), word(4));
            self.visit = Visit::Place;
        } else if let Some(h) = Hand::open(b) {
            if h.afresh {
                // Everyone makes the place again, all in the same ticks.
                self.come_to(h.depth, h.seed);
                self.hand = Some(h);
                return self.let_in();
            }
            match h.take_here(&mut self.run, self.mold.as_ref()) {
                Ok(()) => return self.let_in(),
                Err(h) => {
                    self.come_to(h.depth, h.seed);
                    self.hand = Some(h);
                    self.visit = Visit::Hand;
                }
            }
        }
        if self.making.is_some() || self.scene.ready < 1.0 {
            self.prepare();
            let there = self.making.is_none() && (self.visit == Visit::Hand || self.scene.ready >= 1.0);
            if there && self.visit == Visit::Hand {
                return self.let_in();
            }
            if there {
                net::ready();
            }
        }
        true
    }

    fn come_to(&mut self, depth: u32, seed: u32) {
        self.state = State::Play;
        self.table = Table::default();
        (self.past, self.opened, self.hand, self.crew) = (None, None, None, None);
        self.make(Hero::new(Class::Sword), depth, seed);
    }

    /// The next tick is the first that is shared.
    fn let_in(&mut self) -> bool {
        net::ready();
        self.visit = Visit::No;
        self.taken_up();
        true
    }

    /// Everybody goes on from the same bytes: nobody's hands are on the keys.
    fn taken_up(&mut self) {
        self.scene.again();
        let t = &mut self.table;
        (t.chairs, t.waits, t.falling) = Default::default();
        self.set_chairs();
    }

    /// Everybody looks the way they did.
    fn set_chairs(&mut self) {
        for t in self.run.turns() {
            self.run.face(t);
            let r = &self.run;
            let i = Input { yaw: r.yaw, pitch: r.pitch, first: r.first, ..Input::default() };
            let c = &mut self.table.chairs[r.party.seat];
            (c.keys, c.held) = (i, i);
        }
        self.run.face(0);
    }

    /// Puts the run down and takes it up again, along with whoever comes in.
    /// Everyone does so in the same tick.
    fn hand_over(&mut self) -> bool {
        if self.making.is_some() || self.table.waits > 0 || !self.run.may_hand_on() {
            return false;
        }
        for t in self.run.turns() {
            self.run.face(t);
            self.run.first = false;
        }
        let b = self.run.hand_on();
        if net::me() == 0 {
            net::hand(&b);
        }
        let Some(h) = Hand::open(&b) else { return false };
        if h.afresh {
            self.make(Hero::new(Class::Sword), h.depth, h.seed);
            self.hand = Some(h);
        } else if h.take_here(&mut self.run, self.mold.as_ref()).is_err() {
            return false;
        }
        (self.packing, self.since) = (None, 0);
        self.taken_up();
        true
    }

    /// Everyone else has gone.
    pub(crate) fn alone_again(&mut self) {
        let on = std::mem::take(&mut self.table.on);
        self.table = Table { falling: self.table.falling, ..Table::default() };
        if !on {
            return;
        }
        self.falling = self.table.falling;
        self.run.face(0);
        self.crew = None;
        for s in 1..SEATS {
            self.run.part(s);
        }
    }

    // ------------------------------------------------------- the same for all

    /// A tick with others.
    pub(crate) fn update_together(&mut self) {
        let me = net::me();
        if !self.table.on || self.table.me != me {
            self.sit_down(me);
        }
        self.run.face(0);
        if net::seats() & net::WANTED != 0 && self.hand_over() {
            return self.see_to_mine();
        }
        let words = self.hear_all();
        if self.making.is_some() {
            self.make_on();
            if self.making.is_none() {
                self.table.waits = WAITS;
                self.set_chairs();
            }
        } else if self.table.waits > 0 {
            self.table.waits -= 1;
        } else {
            self.go_along(&words);
            if self.making.is_none() && self.run.tick % COMPARE == 0 {
                net::check(self.run.imprint());
            }
        }
        self.see_to_mine();
    }

    /// Reads what came in for this tick.
    fn hear_all(&mut self) -> Vec<(usize, Word)> {
        let (seats, mut words) = (net::seats(), Vec::new());
        let mut buf = [0u8; 2000];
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

    fn go_along(&mut self, words: &[(usize, Word)]) {
        if let Some(p) = self.run.leaves() {
            self.table.falling += 1;
            if self.table.falling >= 24 {
                self.table.falling = 0;
                self.next(p);
            }
            return;
        }
        self.run.tick_all(&self.table.chairs.map(|c| c.keys));
        self.show();
        self.come_and_go();
        for &(seat, w) in words {
            match w {
                Word::Join(k) => self.table.chairs[seat].wants = Some(k),
                Word::Stay if seat == 0 => self.run.stay(),
                Word::Travel(..) | Word::Draught => {
                    let Some(t) = self.run.turn_of(seat).filter(|&t| self.run.phase_of(t) == Phase::Play) else { continue };
                    self.run.face(t);
                    let at = self.run.me.p;
                    let by = self.run.stalls.iter().any(|s| s.kind == StallKind::Waystone && (s.p - at).len() < 34.0);
                    if by && w == Word::Draught {
                        self.run.buy_draught();
                    }
                    self.run.face(0);
                    if let Word::Travel(land, depth) = w {
                        if by && self.stones().contains(&(land, depth)) {
                            return self.go_to(land, depth, Came::Stone);
                        }
                    }
                }
                Word::Keys(_) | Word::Stay => {}
            }
        }
    }

    /// To the next layer or land, by way of whoever went first.
    pub(crate) fn next(&mut self, p: Phase) {
        let r = &mut self.run;
        if let Some(t) = r.turns().find(|&t| r.phase_of(t) == p) {
            let to = r.body(t).p;
            r.face(0);
            // The place one comes out at is kept with the first player.
            if let Phase::Over(d) = p {
                let z = to.z.clamp(0.0, NZ as f32 - 1.0) as u32;
                let came = if d > 0 { Came::West(z) } else { Came::East(z) };
                let to = number(r.seed) as i32 + d;
                return self.go_to(to as usize, 0, came);
            }
        }
        // A breather between two layers.
        let r = &mut self.run;
        let new = r.hero.realm.find(number(r.seed), r.depth + 1).is_none();
        let (land, depth) = (number(r.seed), r.depth + 1);
        r.each(|r| {
            if new && r.hero.hp > 0.0 {
                r.hero.hp = (r.hero.hp + r.hero.most() * 0.25).min(r.hero.most());
            }
        });
        self.go_to(land, depth, Came::Down);
    }

    /// Off to somewhere else, with all that is known of here, and with everyone.
    pub(crate) fn go_to(&mut self, land: usize, depth: u32, came: Came) {
        if self.table.on {
            // Whatever anyone was looking at.
            self.go(State::Play);
        }
        let r = &mut self.run;
        r.face(0);
        r.leave();
        let crew = r.crew(false);
        let mut h = r.hero.clone();
        h.realm.came = came;
        let seed = within_land(r.seed, land);
        if self.is_guest() {
            self.make(h, depth, seed);
        } else {
            self.start(h, depth, seed);
        }
        self.crew = Some(crew);
        self.table.falling = 0;
    }

    /// Bodies for those who came, and none for those who left.
    fn come_and_go(&mut self) {
        for s in 1..SEATS {
            let c = &mut self.table.chairs[s];
            let plays = self.run.turn_of(s).is_some();
            if !c.taken && plays {
                self.run.part(s);
                self.hud.say(HAS_GONE[s], SEAT[s], false);
            }
            if !c.taken || plays {
                continue;
            }
            // Whoever was here before is let straight in.
            let class = c.wants.map(|k| CLASSES[k]).or(self.run.knows(c.token));
            let Some(class) = class.filter(|_| !self.run.is_lost() && !self.run.is_won() && self.run.leaves().is_none()) else { continue };
            c.wants = None;
            let token = c.token;
            self.run.join(s, token, class);
            self.hud.say(if s == self.table.me { YOU_ARE } else { HAS_COME }[s], SEAT[s], false);
            if s == self.table.me {
                self.table.asked = 0;
                self.go(State::Play);
                self.yaw = self.run.yaw;
            }
        }
    }

    // -------------------------------------------------------- this one's own

    /// Whose screen this is has changed: the game began, or one came to it.
    fn sit_down(&mut self, me: usize) {
        let was = (self.table.on, self.table.me);
        (self.table.ahead, self.table.shown) = (None, None);
        (self.table.on, self.table.me) = (true, me);
        (self.table.asked, self.table.over) = (0, 0);
        self.table.sent.clear();
        self.table.falling = self.falling;
        if me == 0 && !was.0 {
            // It was played alone until now.
            self.falling = 0;
            if self.making.is_none() && self.scene.ready < 1.0 {
                self.table.waits = WAITS;
            }
            self.set_chairs();
        }
        if me != 0 {
            self.run.face(0);
            if let Some(t) = self.run.turn_of(me) {
                let (yaw, pitch) = self.run.waits(t).map_or((self.run.yaw, self.run.pitch), |o| (o.yaw, o.pitch));
                (self.yaw, self.pitch) = (yaw, pitch);
            } else {
                self.hover = self.kept.class as usize;
                self.age = 0;
                mouse_grab(false);
            }
        }
    }

    /// Shows and sounds what happened in this tick. Much of it is only about
    /// whoever it happened to.
    fn show(&mut self) {
        let cues = std::mem::take(&mut self.run.cues);
        let said = std::mem::take(&mut self.run.party.said);
        let mine = self.run.turn_of(self.table.me);
        for (k, c) in cues.iter().enumerate() {
            let seat = said.iter().rev().find(|s| s.0 <= k).map_or(0, |s| s.1);
            if let Some(t) = self.run.turn_of(seat) {
                self.run.face(t);
            }
            self.scene.cue(&self.run, c);
            let own = seat == self.table.me;
            let private = matches!(c, Cue::Swing(_) | Cue::Hurt(_) | Cue::Jump | Cue::Land(_) | Cue::Dash | Cue::Step | Cue::Level | Cue::Got(_) | Cue::Heal(_) | Cue::Drink | Cue::Tier(_) | Cue::Ghost(..) | Cue::Swap | Cue::Coin | Cue::Not | Cue::Paid | Cue::Stone);
            if matches!(c, Cue::Died) && !own {
                self.hud.say(IS_DOWN[seat], SEAT[seat], false);
            }
            if own || !private {
                self.asked |= own && matches!(c, Cue::Stone);
                self.run.face(mine.unwrap_or(0));
                self.sound.cue(&self.run, c);
                self.hud.cue(c);
            }
        }
        self.run.face(0);
        self.run.cues.clear();
        self.run.party.said.clear();
        self.scene.tick(&mut self.run);
    }

    /// From here on it is the turn of whoever looks at this screen, until the
    /// next tick begins.
    fn see_to_mine(&mut self) {
        let me = self.table.me;
        self.table.ahead = None;
        if self.making.is_some() {
            self.held_off = true;
            self.send(Word::Keys(Input { yaw: self.yaw, pitch: self.pitch, ..Input::default() }));
            return;
        }
        self.scene.refresh(&mut self.run);
        let mine = self.run.turn_of(me);
        self.run.face(mine.unwrap_or(0));
        self.hud.tick(&self.run);
        self.seen += 1;
        self.table.asked = self.table.asked.saturating_sub(1);
        let mut i = Input { yaw: self.yaw, pitch: self.pitch, first: self.kept.first, ..Input::default() };
        if self.run.is_lost() || self.run.is_won() {
            self.end();
        } else if mine.is_none() {
            return self.choose_class();
        } else if !self.run.is_up(self.run.turn()) {
            if self.state != State::Play {
                self.go(State::Play);
            }
        } else {
            i = self.my_keys();
        }
        self.send(Word::Keys(i));
        self.look_ahead();
        self.write_down();
    }

    /// The first player's computer keeps the run.
    fn write_down(&mut self) {
        self.since += 1;
        let whole = self.table.me == 0 && self.run.is_up(self.run.turn_of(0).unwrap_or(0)) && self.run.may_hand_on();
        if self.since > KEEPS && whole && self.scene.ready >= 1.0 {
            let was = self.run.turn();
            self.run.face(0);
            self.jot(12);
            self.run.face(was);
        }
    }

    fn end(&mut self) {
        self.table.over += 1;
        let (t, host) = (self.table.over, self.table.me == 0);
        if self.state != State::Play {
            self.go(State::Play);
        }
        if t == 1 && host {
            self.kept.wins += self.run.is_won() as u32;
            self.forget();
        }
        if !host {
            return;
        }
        if self.run.is_won() && t > 150 && keyp(b'E' as u32) {
            self.table.over = 0;
            self.send(Word::Stay);
        } else if t > if self.run.is_won() { 150 } else { 80 } && self.confirm_key() {
            // The others come along to the next one as soon as that is there.
            let again = self.run.is_lost();
            self.go(State::Title);
            self.again = if again { 3 } else { 0 };
        } else if t > 20 && self.back() {
            self.go(State::Title);
        }
    }

    /// They look on over the first player's shoulder while they choose.
    fn choose_class(&mut self) {
        let yes = self.pick(9, 3, |p| (0..9).find(|&n| within(class_card(n), p)));
        if yes && self.table.asked == 0 {
            self.table.asked = PATIENCE;
            self.kept.class = self.hover as u32;
            self.send(Word::Join(self.hover));
        }
    }

    /// Keys, and the menus that are open on this screen: the others play on.
    fn my_keys(&mut self) -> Input {
        self.table.over = 0;
        let none = Input { yaw: self.yaw, pitch: self.pitch, first: self.kept.first, ..Input::default() };
        let away = Input { away: true, ..none };
        if std::mem::take(&mut self.asked) {
            self.go(State::Travel);
        }
        match self.state {
            State::Paused => {
                self.paused();
                return away;
            }
            State::Travel => {
                if let Some(w) = self.travel_to() {
                    self.send(w);
                }
                return away;
            }
            _ => {}
        }
        if self.table.waits > 0 || self.scene.ready < 1.0 {
            self.held_off = true;
            return none;
        }
        let lost = self.grabbed && !mouse_grabbed();
        self.grabbed = mouse_grabbed();
        let cards = self.run.cards.is_some();
        if lost || keyp(keys::ESCAPE) || keyp(b'P' as u32) && !cards || self.pad.hit(START) || keyp(keys::ENTER) && !cards {
            self.go(State::Paused);
            return away;
        }
        if cards {
            let pick = self.choose();
            let leave = self.age > 8 && pick.is_none() && (keyp(b'E' as u32) || keyp(b'P' as u32) || keyp(keys::BACKSPACE) || self.pad.hit(BTN_B));
            return Input { pick, leave, ..none };
        }
        self.view_keys();
        self.play_input()
    }

    /// What one presses takes a while to come round. A guest sees at once where
    /// it will take them.
    fn look_ahead(&mut self) {
        let t = &mut self.table;
        while t.sent.len() > net::pending() {
            t.sent.pop_front();
        }
        if t.me == 0 || t.waits > 0 || t.sent.len() > 40 {
            (t.shown, t.off) = (None, V3::ZERO);
            return;
        }
        let Some(mut a) = self.run.foresee(t.sent.iter().flatten()) else {
            // They hang on something. From where they were shown it goes there softly.
            t.off = t.shown.map_or(V3::ZERO, |p| p - self.run.me.p);
            t.off = if t.off.len() > 30.0 { V3::ZERO } else { t.off * 0.8 };
            t.shown = Some(self.run.me.p + t.off);
            return;
        };
        // Something got in the way that couldn't be foreseen.
        if let Some(p) = t.shown {
            t.off = p - a.before;
        }
        t.off = if t.off.len() > 30.0 { V3::ZERO } else { t.off * 0.82 };
        a.me.p += t.off;
        t.shown = Some(a.me.p);
        t.ahead = Some(a);
    }

    fn send(&mut self, w: Word) {
        net::send(&w.pack());
        self.table.sent.push_back(if let Word::Keys(i) = w { Some(i) } else { None });
    }

    // ------------------------------------------------------------------ draw

    /// Everyone else on this screen, by name, and what there is to say to whoever
    /// is down.
    pub(crate) fn draw_together(&mut self) {
        if !self.table.on || self.making.is_some() || self.table.over > 0 {
            return;
        }
        let r = &self.run;
        let me = self.table.me;
        let mine = r.turn_of(me);
        let mut y = if self.table.waits > 0 { 0 } else { 26 };
        for s in 0..SEATS {
            let Some(t) = r.turn_of(s) else { continue };
            let (h, a, up) = (r.who(t), r.body(t), r.is_up(t));
            let part = h.hp / h.most();
            // A list of everyone, and names over the others' heads.
            let name = format!("P{}", s + 1);
            crate::hud::roll(&name, h.class.stats().name, h.level, 8, y, part, SEAT[s], up, s == me);
            y += 11;
            if Some(t) == mine {
                continue;
            }
            let over = a.p + V3::UP * if up { 19.0 } else { 9.0 };
            let far = (a.p - r.me.p).len();
            let help = r.help_of(t) as f32 / RAISE as f32;
            match self.scene.on_screen(over).filter(|p| (12..W - 12).contains(&p.0) && (30..H - 40).contains(&p.1)) {
                Some((x, y)) => crate::hud::name(&if up { name } else { format!("{name} IS DOWN") }, x, y, part, help, SEAT[s], up),
                None => {
                    let right = turn_to(r.yaw, (a.p - r.me.p).yaw()) > 0.0;
                    crate::hud::aside(&format!("{name} {:.0}", far / 7.0), right, H / 2 + 14 + s as i32 * 9, SEAT[s]);
                }
            }
        }
        if mine.is_none() || r.is_lost() || r.is_won() {
            return;
        }
        if !r.is_up(r.turn()) && !r.is_lost() {
            let t = r.help_of(r.turn());
            crate::hud::down(t as f32 / RAISE as f32, SEAT[me]);
        } else if let Some(t) = r.fallen() {
            let s = r.waits(t).map_or(0, |o| o.seat);
            crate::hud::hold_on(&format!("HOLD E TO BRING P{} BACK", s + 1), r.help_of(t) as f32 / RAISE as f32, SEAT[s]);
        }
    }
}
