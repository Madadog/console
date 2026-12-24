//! Input, what is on the screen when, the text box and the camera. The rules
//! are in `sim.rs` and `days.rs`; the drawing is in the `_view` files, which
//! are given plain descriptions of what to draw; the sound is in `sfx.rs`.
//!
//! Keys: arrows walk; Z looks, takes, talks, writes; X holds still; A
//! hurries; Enter is the log; Tab is the pause.

use crate::art::{self, Body, Facing, Pose, H, W};
use crate::curve_view::{self, CurveLook};
use crate::days::*;
use crate::deep::{self, Area, Deep, DOWN_AFTER, TUNED_AFTER};
use crate::deep_view;
use crate::dream_view::{self, DreamLook, Fx, ItLook};
use crate::flat_view::{self, FlatLook};
use crate::hearing::{Hearing, Part};
use crate::hearing_view;
use crate::log_view::{self, Hand, LogLook};
use crate::maps::{self, FlatSpot, Stop};
use crate::presence::Mood;
use crate::script::{self, Line, Who};
use crate::sfx::{Cue, Sfx, SoundScene, Where};
use crate::sim::*;
use crate::street_view::{self, StreetLook};
use crate::words::*;
use crate::world::*;
use lumen_sdk::{self as sdk, *};
use std::collections::VecDeque;

const INK: u32 = sdk::rgb(0x2a, 0x26, 0x30);
const PALE: u32 = sdk::rgb(0xe8, 0xe0, 0xd0);
const DARK: u32 = sdk::rgb(5, 4, 10);
const LIGHT: u32 = sdk::rgb(0xff, 0xf8, 0xe8);

/// Frames of paragraph 96 and what comes after it.
const CRASH: i32 = 540;

// ------------------------------------------------------------------ the parts

/// Lines in the text box, one after another.
struct Talk {
    lines: VecDeque<Line>,
    shown: f32,
    /// Frames to wait at a comma or a full stop.
    wait: i32,
    /// Frames X has been down since it was pressed here; -1 when it isn't.
    skim: i32,
}

impl Talk {
    fn new(lines: impl IntoIterator<Item = Line>) -> Option<Talk> {
        let lines: VecDeque<Line> = lines.into_iter().collect();
        (!lines.is_empty()).then_some(Talk { lines, shown: 0.0, wait: 0, skim: -1 })
    }
}

/// What a question is about.
#[derive(Clone, Copy, PartialEq)]
enum Asked {
    Callum,
    Tram,
    /// Bed: back into the same dream, or the stairs?
    Bed,
    SleepOnIt(usize),
    /// "Had you ever had any difficulty at that curve?"
    Oath,
}
struct Choice {
    answers: Vec<&'static str>,
    picked: usize,
    about: Asked,
}

/// What the log is open for.
enum Use {
    /// At the desk: writing, and reading over.
    Desk,
    /// In a dream. By a lamp, one can write.
    Night,
    /// What a finished dream leaves on the right-hand page, being written.
    Facts { line: usize },
    /// `At 23:41 I _.`
    Last { entry: LastEntry, after: i32 },
    /// The one word in ink.
    Written,
}
struct Book {
    what: Use,
    entry: usize,
    hand: Hand,
    open: f32,
    shutting: bool,
    writing: Option<(usize, f32)>,
    refusal: (&'static str, i32),
    read_over: f32,
    /// How long Z has been down on this page; -1 when it isn't.
    held: i32,
    inking: f32,
    offered: bool,
    /// Frames without anything being done, for the reminder of the buttons.
    idle: i32,
}

impl Book {
    fn new(what: Use, entry: usize) -> Book {
        Book {
            what,
            entry,
            hand: Hand::Reading,
            open: 0.0,
            shutting: false,
            writing: None,
            refusal: ("", 0),
            read_over: 0.0,
            held: -1,
            inking: 0.0,
            offered: false,
            idle: 0,
        }
    }
    fn refuse(&mut self, s: &'static str) {
        self.refusal = (s, 170);
    }
}

struct Flat {
    you: Walker,
    hour: Hour,
    with: With,
    /// Somebody is ringing or knocking, and this is what they will say.
    waiting: Option<script::Scene>,
    /// The step of the door that is being tried.
    door: Option<usize>,
    nerve: Option<Nerve>,
    /// What the door has shown, coming in and going away.
    beyond: Option<(usize, f32)>,
    in_bed: bool,
    /// Lying down, the first time, before the light goes off; and for which
    /// dream.
    lying: Option<usize>,
    /// Told to read it over: the log comes next, without the walk.
    to_desk: bool,
    looks: usize,
    /// Frames for which a press of Z still counts, if you were a step short.
    eager: i32,
    door_open: f32,
    /// How far in a letter, the callers or the tram have come.
    k: f32,
    /// Frames of listening to the radio with your breath held.
    tuned: i32,
}

impl Flat {
    fn new(hour: Hour, with: With) -> Flat {
        let (x, y) = maps::FLAT_WAKE;
        Flat {
            you: Walker::at(x as f32, y as f32),
            hour,
            with,
            waiting: None,
            door: None,
            nerve: None,
            beyond: None,
            in_bed: false,
            lying: None,
            to_desk: false,
            looks: 0,
            eager: 0,
            door_open: 0.0,
            k: 0.0,
            tuned: 0,
        }
    }
    fn stand_at(&mut self, what: FlatSpot) {
        let s = maps::FLAT.iter().find(|s| s.what == what).expect("it is in the flat").stand;
        self.you = Walker::at(s.0 as f32, s.1 as f32);
        self.you.fy = -1.0;
    }
    fn near(&self) -> Option<FlatSpot> {
        let far = |s: &maps::Spot| (s.stand.0 as f32 - self.you.x).hypot(s.stand.1 as f32 - self.you.y);
        maps::FLAT.iter().filter(|s| far(s) < 17.0).min_by(|a, b| far(a).total_cmp(&far(b))).map(|s| s.what)
    }
}

struct Dreaming {
    sim: Box<Sim>,
    age: i32,
    /// Met it: how far in the picture of them is.
    met: Option<f32>,
    /// Frames since being caught.
    lost: i32,
    toast: (&'static str, i32),
    /// Frames stood still by the drop, in the stairwell.
    stood: i32,
    /// Frames spent by this lamp, for its label.
    by_lamp: i32,
    /// The buttons worth knowing just now, and for how long they have been.
    tip: (&'static str, i32),
    /// The `H` doors that stand open, for the view.
    opened: Vec<(i32, i32)>,
    /// What each blank is made of, how near the nearest of it is, and on which
    /// side, for the sound.
    made: [(Option<Matter>, f32, f32); 2],
}

/// Somewhere that isn't in the log.
struct Under {
    deep: Box<Deep>,
    /// Frames since the last name went up, and whether it was the boss's.
    age: i32,
    named: bool,
    shake: f32,
}

/// The nearest tile of each blank that is still what the page says: some of
/// it may have burnt.
fn nearest_made(sim: &Sim) -> [(Option<Matter>, f32, f32); 2] {
    let map = sim.map();
    let mut out = [(None, 0.0, 0.0); 2];
    let mut best = [f32::MAX; 2];
    for y in 0..map.h {
        for x in 0..map.w {
            let (Tile::Blank(n), Ground::Made(m)) = (map.tile(x, y), map.ground(x, y)) else { continue };
            let n = n as usize;
            let (tx, ty) = middle((x, y));
            let far = (tx - sim.you.x).hypot(ty - sim.you.y);
            if far < best[n] && Word::Matter(m) == on_page(sim.page, n) {
                best[n] = far;
                // Beside you, or under you, is as near as it gets.
                let near = (1.0 - (far / TS - 1.0).max(0.0) / 9.0).max(0.0);
                out[n] = (Some(m), near, ((tx - sim.you.x) / 120.0).clamp(-1.0, 1.0));
            }
        }
    }
    out
}

enum State {
    /// Only while another is being worked on.
    Between,
    Lines { lines: &'static [&'static str], age: i32 },
    Title { picked: usize, wipe: i32 },
    Flat(Flat),
    Night(Dreaming),
    /// Nothing but the log.
    Page,
    Nights { which: usize, shown: usize, k: f32 },
    Report { n: usize, turn: f32 },
    Crash(i32),
    Curve { c: Box<Curve>, white: f32, pencil: Option<usize> },
    Street(Box<Street>),
    LastLine { picked: usize, written: f32 },
    Credits { scroll: f32, last: bool },
    Under(Under),
    /// Inside the back cover, or the last page.
    Cover { lines: Vec<&'static str>, shown: usize, k: f32, ink: bool },
    Hearing { h: Box<Hearing>, trace: Vec<f32> },
}

/// Where a fade comes out.
#[derive(Clone, Copy)]
enum Then {
    Beat,
    Next,
    Sleep(usize),
    Wake { caught: bool },
    Finish(usize),
    Title,
    Under(usize),
    /// Up again, having beaten what was there or not.
    Up(Option<usize>),
    /// Back to wherever the save says.
    Resume,
}

pub struct Game {
    days: Days,
    has_save: bool,
    state: State,
    talk: Option<Talk>,
    ask: Option<Choice>,
    book: Option<Book>,
    /// The pause, and which line of it.
    pause: Option<usize>,
    fade: f32,
    white: bool,
    then: Option<Then>,
    fx: Fx,
    cam: (f32, f32),
    /// How far ahead of you it looks. It comes round gently when you turn.
    lead: (f32, f32),
    sfx: Sfx,
    t: u32,
    #[cfg(feature = "debug")]
    told: String,
}

fn facing(fx: f32, fy: f32) -> Facing {
    if fx.abs() > fy.abs() {
        if fx > 0.0 { Facing::Right } else { Facing::Left }
    } else if fy < 0.0 {
        Facing::Up
    } else {
        Facing::Down
    }
}
fn body(w: &Walker, hurry: bool) -> Body {
    let pose = match w.speed() {
        s if s < 0.12 => Pose::Stand,
        _ if hurry => Pose::Hurry,
        _ => Pose::Walk,
    };
    Body { x: w.x, y: w.y, facing: facing(w.fx, w.fy), pose, step: w.walked }
}
fn arrows() -> (f32, f32) {
    let axis = |on, back| btn(on) as i32 as f32 - btn(back) as i32 as f32;
    (axis(RIGHT, LEFT), axis(DOWN, UP))
}
/// The words that can go in one sort of blank, in the order `Hand` counts them.
fn owned(set: u16, manner: bool) -> Vec<Word> {
    let all: Vec<Word> = if manner { Manner::ALL.map(Word::Manner).into() } else { Matter::ALL.map(Word::Matter).into() };
    all.into_iter().filter(|w| set & w.bit() != 0).collect()
}
fn on_page(p: Page, blank: usize) -> Word {
    match blank {
        0 => Word::Matter(p.a),
        1 => Word::Matter(p.b),
        _ => Word::Manner(p.it),
    }
}
/// A step along a list with two buttons, going round at the ends.
fn along(at: &mut usize, n: usize, back: u32, on: u32) -> bool {
    let d = btnp(on) as i32 - btnp(back) as i32;
    if n > 0 {
        *at = (*at as i32 + d).rem_euclid(n as i32) as usize;
    }
    d != 0 && n > 1
}

impl Game {
    pub fn new() -> Game {
        let mut buf = [0u8; 512];
        let n = load(&mut buf).unwrap_or(0).min(buf.len());
        let found = Save::from_bytes(&buf[..n]);
        let state = match &found {
            Found::Old => State::Lines { lines: script::OLD_SAVE, age: 0 },
            Found::Bad => State::Lines { lines: script::BAD_SAVE, age: 0 },
            Found::Nothing => State::Lines { lines: script::NOTE, age: 0 },
            Found::Good(_) => State::Title { picked: 0, wipe: 0 },
        };
        let has_save = matches!(found, Found::Good(_));
        let save = if let Found::Good(s) = found { *s } else { Save::default() };
        Game {
            state,
            days: Days::new(save),
            has_save,
            talk: None,
            ask: None,
            book: None,
            pause: None,
            fade: 1.0,
            white: false,
            then: None,
            fx: Fx::default(),
            cam: (0.0, 0.0),
            lead: (0.0, 0.0),
            sfx: Sfx::default(),
            t: 0,
            #[cfg(feature = "debug")]
            told: String::new(),
        }
    }

    fn store(&mut self) {
        save(&self.days.save.to_bytes());
        self.has_save = true;
    }
    fn say(&mut self, lines: impl IntoIterator<Item = Line>) {
        self.talk = Talk::new(lines);
    }
    fn tell(&mut self, s: &'static str) {
        self.say((!s.is_empty()).then_some((Who::None, s)));
    }
    fn go(&mut self, then: Then) {
        if self.then.is_none() {
            self.then = Some(then);
        }
    }
    /// The same, through white.
    fn go_white(&mut self, then: Then) {
        self.white = true;
        self.go(then);
    }

    // ------------------------------------------------------------- a frame

    pub fn update(&mut self) {
        self.t += 1;
        #[cfg(feature = "debug")]
        self.debug();
        if let Some(then) = self.then {
            self.fade += 1.0 / 28.0;
            if self.fade >= 1.0 {
                self.fade = 1.0;
                self.then = None;
                self.arrive(then);
            }
        } else {
            self.fade = (self.fade - 1.0 / 28.0).max(0.0);
            if self.fade == 0.0 {
                self.white = false;
            }
        }
        let fronts = matches!(self.state, State::Title { .. } | State::Lines { .. });
        if self.pause.is_some() {
            self.paused();
        } else if btnp(SELECT) && self.then.is_none() && !fronts {
            // Told that Tab is for waking, that is what it is on.
            let wake = matches!(&self.state, State::Night(d) if d.tip.0.starts_with("Tab") && d.met.is_none());
            self.pause = Some(wake as usize);
            self.sfx.play(Cue::BookOpen);
        } else {
            let mut s = std::mem::replace(&mut self.state, State::Between);
            self.run(&mut s);
            self.state = s;
        }
        let scene = self.sound();
        self.sfx.scene(&scene);
        #[cfg(feature = "debug")]
        {
            self.say_where();
            self.status();
        }
    }

    /// One thing at a time takes the buttons: a fade, a line being said, a
    /// question, the log, and then the world.
    fn run(&mut self, s: &mut State) {
        let faded = self.then.is_some();
        let talked = self.talk.is_some();
        let asked = self.ask.is_some();
        if !faded {
            if talked {
                self.talking();
            } else if asked {
                self.asking(s);
            } else if self.book.is_some() {
                return self.reading(s);
            }
        }
        let busy = faded || talked || asked;
        // The last line has just been read, and there is nothing to answer.
        let said = talked && self.talk.is_none() && !asked && !faded;
        match s {
            State::Between | State::Page => {}
            State::Lines { lines, age } => {
                *age += 1;
                if !faded && *age > 40 && (btnp(BTN_A) || btnp(START)) {
                    self.sfx.play(Cue::PageTurn);
                    if lines.as_ptr() == script::NOTE.as_ptr() {
                        self.days.save.noted = true;
                        self.go(Then::Title);
                    } else {
                        (*lines, *age) = (script::NOTE, 0);
                    }
                }
            }
            State::Title { picked, wipe } => {
                if !faded {
                    self.title(picked, wipe);
                }
            }
            State::Flat(f) => self.flat(f, busy, said),
            State::Night(d) => self.night(d, busy, said),
            State::Nights { which, shown, k } => {
                *k = (*k + 1.0 / 80.0).min(1.0);
                if !faded && (*k >= 1.0 || btnp(BTN_A)) {
                    if *shown < script::NIGHTS[*which].len() {
                        (*shown, *k) = (*shown + 1, 0.0);
                    } else {
                        self.go(Then::Next);
                    }
                }
            }
            State::Report { n, turn } => {
                *turn = (*turn + 0.06).min(1.0);
                if faded || *turn < 1.0 {
                } else if btnp(LEFT) && *n > 0 {
                    (*n, *turn) = (*n - 1, 0.0);
                    self.sfx.play(Cue::PageTurn);
                } else if btnp(BTN_A) || btnp(RIGHT) {
                    self.sfx.play(Cue::PageTurn);
                    if *n + 1 < script::REPORT.len() {
                        (*n, *turn) = (*n + 1, 0.0);
                    } else {
                        self.go(Then::Next);
                    }
                }
            }
            State::Crash(age) => {
                *age += 1;
                if *age == 1 && !self.days.save.gentle {
                    self.sfx.play(Cue::Crash);
                }
                if *age > CRASH || btnp(BTN_B) || self.days.save.gentle {
                    self.go(Then::Next);
                }
            }
            State::Curve { c, white, pencil } => {
                if !faded {
                    self.curve(c, white, pencil, busy);
                }
            }
            State::Street(st) => self.street(st, busy),
            State::LastLine { picked, written } => {
                if *written > 0.0 {
                    *written = (*written + 1.0 / 90.0).min(2.0);
                    if *written >= 2.0 {
                        self.go(Then::Next);
                    }
                } else if !faded {
                    if along(picked, script::LAST_ENTRIES.len(), UP, DOWN) {
                        self.sfx.play(Cue::Move);
                    }
                    if btnp(BTN_A) {
                        *written = 0.01;
                        self.days.save.line = *picked as u8 + 1;
                        self.sfx.play(Cue::Pencil);
                    }
                }
            }
            State::Under(u) => self.under(u, busy, said),
            State::Cover { lines, shown, k, .. } => {
                if *k == 0.0 && !faded {
                    self.sfx.play(Cue::Ink);
                }
                *k = (*k + if faded { 0.0 } else { 1.0 / 110.0 }).min(1.0);
                if !faded && btnp(BTN_A) {
                    if *k < 1.0 {
                        *k = 1.0;
                    } else if *shown < lines.len() {
                        (*shown, *k) = (*shown + 1, 0.0);
                    } else {
                        let story = matches!(self.days.beat(), Beat::BackCover | Beat::InInk);
                        self.go(if story { Then::Next } else { Then::Beat });
                    }
                }
            }
            State::Hearing { h, trace } => self.hearing(h, trace, busy, said),
            State::Credits { scroll, last } => {
                *scroll += if btn(BTN_A) { 1.2 } else { 0.3 };
                let lines = if *last { script::LAST_CREDITS } else { script::CREDITS };
                if !faded && *scroll > lines.len() as f32 * 12.0 + 60.0 {
                    // The end of the last chapter. From here on it is just a
                    // flat with a bed in it.
                    self.days.next();
                    self.store();
                    // Or there is September.
                    self.go(if self.days.save.chapter == 10 { Then::Beat } else { Then::Title });
                }
            }
        }
    }

    // ----------------------------------------------------- lines and answers

    fn talking(&mut self) {
        let fast = self.days.save.speed == 2;
        let speed = [0.35, 0.65, 1.6][self.days.save.speed as usize];
        let Some(t) = &mut self.talk else { return };
        let (who, line) = t.lines[0];
        let full = line.len() as f32;
        // Keep X down and the lines go by, for somebody who has read them. It
        // has to be pressed here: it may be down already, holding a breath.
        t.skim = match t.skim {
            _ if btnp(BTN_B) => 0,
            n if n >= 0 && btn(BTN_B) => n + 1,
            _ => -1,
        };
        let go = btnp(BTN_A) || btnp(BTN_B) || t.skim > 24 && t.skim % 5 == 0;
        if t.shown < full {
            if go {
                t.shown = full;
            } else if t.wait > 0 {
                t.wait -= 1;
            } else {
                let was = t.shown as usize;
                t.shown = (t.shown + speed).min(full);
                let now = t.shown as usize;
                if now > was {
                    let c = line.as_bytes()[now - 1];
                    // A breath, where there would be one.
                    let next = line.as_bytes().get(now).copied().unwrap_or(b' ');
                    // One breath for three dots, not three.
                    if now < line.len() && !fast && !(c == b'.' && next == b'.') {
                        t.wait = match c {
                            b'.' | b'?' | b'!' => 14,
                            b',' | b':' | b';' => 6,
                            _ => 0,
                        };
                    }
                    if c.is_ascii_alphanumeric() && now.is_multiple_of(2) {
                        self.sfx.play(Cue::Letter(who));
                    }
                }
            }
        } else if go {
            t.lines.pop_front();
            (t.shown, t.wait) = (0.0, 0);
            if t.lines.is_empty() {
                self.talk = None;
            }
        }
    }

    fn asking(&mut self, s: &mut State) {
        let Some(c) = &mut self.ask else { return };
        if along(&mut c.picked, c.answers.len(), UP, DOWN) {
            self.sfx.play(Cue::Move);
        }
        if !btnp(BTN_A) {
            return;
        }
        let (n, about) = (c.picked, c.about);
        self.ask = None;
        self.sfx.play(Cue::Choose);
        match about {
            Asked::Callum => {
                self.days.save.callum = n as u8 + 1;
                let q = &script::CALLUMS_QUESTION;
                self.say(q.answers[n].1.iter().chain(q.after).copied());
            }
            Asked::Tram => {
                self.days.save.tram = n as u8 + 1;
                if let State::Street(st) = s {
                    st.answer(n);
                }
            }
            Asked::Bed => {
                let to = if n == 0 { self.days.save.next as usize } else { 0 };
                self.lie_down(to);
            }
            Asked::Oath => {
                self.days.save.oath = n as u8 + 1;
                self.store();
                if let State::Hearing { h, .. } = s {
                    h.answer();
                }
                self.say(script::COURT_ANSWERS[n].1.iter().chain(script::COURT_TAPE).copied());
            }
            Asked::SleepOnIt(place) => {
                if n == 0 {
                    self.days.sleep_on_it(place);
                    self.store();
                    if let Some(b) = &mut self.book {
                        b.shutting = true;
                    }
                }
            }
        }
    }

    // --------------------------------------------------------------- the log

    fn open_book(&mut self, what: Use, entry: usize) {
        self.book = Some(Book::new(what, entry));
        self.sfx.play(Cue::BookOpen);
    }

    /// One frame with the log open.
    fn reading(&mut self, s: &mut State) {
        let Some(mut b) = self.book.take() else { return };
        b.refusal.1 -= 1;
        if b.shutting {
            b.open -= 1.0 / 12.0;
            if b.open > 0.0 {
                self.book = Some(b);
            }
            return;
        }
        b.open = (b.open + 1.0 / 14.0).min(1.0);
        b.idle = if buttons() == 0 { b.idle + 1 } else { 0 };
        if let Some((_, k)) = &mut b.writing {
            *k += 1.0 / 50.0;
            if *k >= 1.0 {
                b.writing = None;
                // Written by a lamp: look up, and see what it did.
                b.shutting = matches!(b.what, Use::Night);
            }
        } else if b.open >= 1.0 {
            match &b.what {
                Use::Desk | Use::Night => self.write_in(&mut b, s),
                Use::Facts { .. } => self.ink_facts(&mut b),
                Use::Last { .. } => self.last_entry(&mut b),
                Use::Written => {
                    if b.inking == 0.0 {
                        self.sfx.play(Cue::Ink);
                    } else if b.inking >= 1.0 && btnp(BTN_A) {
                        self.go(Then::Next);
                    }
                    b.inking = (b.inking + 1.0 / 170.0).min(1.0);
                }
            }
        }
        self.book = Some(b);
    }

    fn write_in(&mut self, b: &mut Book, s: &mut State) {
        let desk = matches!(b.what, Use::Desk);
        if btnp(START) || btnp(BTN_B) && b.hand == Hand::Reading {
            b.shutting = true;
            self.sfx.play(Cue::BookShut);
            return;
        }
        if desk && !b.offered && self.days.offers(b.entry) {
            b.offered = true;
            let answers = vec![script::SLEEP_ON_IT, script::NOT_YET];
            self.ask = Some(Choice { answers, picked: 1, about: Asked::SleepOnIt(b.entry) });
            return;
        }
        let page = match s {
            State::Night(d) => d.sim.page,
            _ => self.days.save.pages[b.entry],
        };
        match b.hand {
            Hand::Reading => {
                // A finished dream is only for looking at, at the desk. By one
                // of its lamps, with nobody in it, there is nothing to spoil.
                let finished = desk && self.days.save.done(b.entry);
                if btnp(BTN_A) {
                    b.held = 0;
                }
                if btn(BTN_A) && b.held >= 0 {
                    b.held += 1;
                    if desk && !finished && b.held > 14 {
                        b.read_over += 1.0 / 220.0;
                        if b.read_over >= 1.0 {
                            self.days.read_over(b.entry);
                            self.store();
                            self.sfx.play(Cue::BookShut);
                            b.shutting = true;
                        }
                    }
                } else {
                    // A tap is for the pencil.
                    if (0..=14).contains(&b.held) && !finished {
                        b.hand = Hand::Blank(0);
                        self.sfx.play(Cue::Move);
                    }
                    b.held = -1;
                    b.read_over = (b.read_over - 0.02).max(0.0);
                }
                if btnp(DOWN) && !finished {
                    b.hand = Hand::Blank(0);
                    self.sfx.play(Cue::Move);
                } else if desk {
                    let known: Vec<usize> = (1..7).filter(|n| self.days.save.known >> n & 1 != 0).collect();
                    let mut at = known.iter().position(|&n| n == b.entry).unwrap_or(0);
                    if along(&mut at, known.len(), LEFT, RIGHT) {
                        (b.entry, b.offered, b.read_over) = (known[at], false, 0.0);
                        self.sfx.play(Cue::PageTurn);
                    }
                }
            }
            Hand::Blank(n) => {
                if btnp(BTN_B) || btnp(UP) && n == 0 {
                    b.hand = Hand::Reading;
                } else if btnp(UP) {
                    b.hand = Hand::Blank(n - 1);
                } else if btnp(DOWN) && n < 2 {
                    b.hand = Hand::Blank(n + 1);
                } else if btnp(BTN_A) {
                    let can = match s {
                        State::Night(d) => d.sim.lucid && d.sim.at_lamp().is_some(),
                        _ => true,
                    };
                    if !can {
                        b.refuse(script::CANT_WRITE_HERE);
                        self.sfx.play(Cue::Refuse);
                        return;
                    }
                    let words = owned(self.days.save.owned, n == 2);
                    let word = words.iter().position(|&w| w == on_page(page, n)).unwrap_or(0);
                    b.hand = Hand::Word { blank: n, word };
                }
                if b.hand != Hand::Blank(n) {
                    self.sfx.play(Cue::Move);
                }
            }
            Hand::Word { blank, mut word } => {
                let words = owned(self.days.save.owned, blank == 2);
                if along(&mut word, words.len(), LEFT, RIGHT) || along(&mut word, words.len(), UP, DOWN) {
                    b.hand = Hand::Word { blank, word };
                    self.sfx.play(Cue::Move);
                }
                if btnp(BTN_B) {
                    b.hand = Hand::Blank(blank);
                    self.sfx.play(Cue::Move);
                } else if btnp(BTN_A) {
                    let w = words[word];
                    let inked = blank == 2 && maps::dream(b.entry).inked;
                    if w == on_page(page, blank) && !inked {
                        b.hand = Hand::Blank(blank);
                        return;
                    }
                    let done = match s {
                        State::Night(d) => self.write_by_lamp(&mut d.sim, blank, w),
                        _ => self.days.write(b.entry, blank, w),
                    };
                    match done {
                        Ok(()) => {
                            b.writing = Some((blank, 0.0));
                            b.hand = Hand::Blank(blank);
                            self.sfx.play(Cue::Pencil);
                            self.store();
                        }
                        Err(why) => {
                            b.refuse(why);
                            self.sfx.play(Cue::Refuse);
                        }
                    }
                }
            }
        }
    }

    fn write_by_lamp(&mut self, sim: &mut Sim, blank: usize, w: Word) -> Result<(), &'static str> {
        let before = sim.map().made.clone();
        match sim.write(blank, w) {
            Ok(reacted) => {
                self.days.keep(sim);
                self.fx.redraw(&before, sim.map(), (sim.you.x, sim.you.y), &reacted);
                if let Word::Matter(m) = w {
                    self.sfx.play(Cue::Ground(m));
                    // What the reaction left behind says what it was.
                    if let Some(&(x, y)) = reacted.first() {
                        self.sfx.play(match sim.map().ground(x, y) {
                            Ground::Made(Matter::Smoke) => Cue::Drowns,
                            Ground::Made(_) => Cue::Melts,
                            _ => Cue::Burns,
                        });
                    }
                }
                Ok(())
            }
            Err(Refusal::Underfoot) => Err(script::UNDERFOOT),
            Err(Refusal::UnderIt) => Err(script::UNDER_IT),
            Err(Refusal::NotHere) => Err(script::CANT_WRITE_HERE),
            Err(Refusal::Inked) => Err(match w {
                Word::Manner(m) => script::IDA_REFUSES[m as usize],
                Word::Matter(_) => script::CURVE_INK,
            }),
        }
    }

    fn ink_facts(&mut self, b: &mut Book) {
        let Use::Facts { line } = &mut b.what else { return };
        let facts = self.days.facts(b.entry);
        if b.inking == 0.0 {
            self.sfx.play(Cue::Ink);
        }
        let dry = b.inking >= 1.0;
        b.inking = (b.inking + 1.0 / 70.0).min(1.0);
        if btnp(BTN_A) {
            if !dry {
                b.inking = 1.0;
            } else if *line + 1 < facts.len() {
                (*line, b.inking) = (*line + 1, 0.0);
            } else {
                self.go(Then::Beat);
            }
        }
    }

    fn last_entry(&mut self, b: &mut Book) {
        let Use::Last { entry, after } = &mut b.what else { return };
        if entry.done() {
            *after += 1;
            if *after > 240 || *after > 40 && btnp(BTN_A) {
                self.go(Then::Next);
            }
            return;
        }
        // Any word can be tried in this blank, so both lists make one.
        let mut all = owned(self.days.save.owned, false);
        let grounds = all.len();
        all.extend(owned(self.days.save.owned, true));
        let mut at = match b.hand {
            Hand::Word { blank: 2, word } => grounds + word,
            Hand::Word { word, .. } => word,
            _ => 0,
        };
        if along(&mut at, all.len(), LEFT, RIGHT) || along(&mut at, all.len(), UP, DOWN) {
            self.sfx.play(Cue::Move);
        }
        b.hand = if at >= grounds { Hand::Word { blank: 2, word: at - grounds } } else { Hand::Word { blank: 0, word: at } };
        if btnp(BTN_A) {
            b.refusal = (entry.write(all[at]), i32::MAX);
            b.writing = Some((0, 0.0));
            self.sfx.play(Cue::Refuse);
        }
    }

    // -------------------------------------------------------------- the flat

    fn flat(&mut self, f: &mut Flat, busy: bool, said: bool) {
        f.k = (f.k + 0.05).min(1.0);
        if let Some((_, k)) = &mut f.beyond {
            // It stays while there is something being said about it.
            *k = (*k + if self.talk.is_some() { 0.05 } else { -0.05 }).min(1.0);
            if *k <= 0.0 {
                f.beyond = None;
            }
        }
        if self.t.is_multiple_of(60) && self.days.ticks() && f.hour != Hour::False {
            self.sfx.play(Cue::ClockTick);
        }
        let rings = f.with == With::Phone;
        if f.waiting.is_some() && f.k >= 1.0 && self.t.is_multiple_of(if rings { 120 } else { 200 }) {
            self.sfx.play(if rings { Cue::PhoneRings } else { Cue::Knock });
        }
        let beat = self.days.beat();
        if said {
            if let Some(n) = f.lying {
                return self.lie_down(n);
            }
            f.in_bed = false;
            if std::mem::take(&mut f.to_desk) {
                return self.sit_down();
            }
            match beat {
                Beat::Talk(..) | Beat::Ask => return self.go(Then::Next),
                Beat::Door if f.beyond.is_some() && self.days.door().is_err() => return self.go_white(Then::Next),
                _ => {}
            }
        }
        if busy || f.beyond.is_some() {
            return;
        }

        // A hand on the door: nothing else, until it is over or you let go.
        if let Some(step) = f.door {
            if let Some(n) = &mut f.nerve {
                if !btn(BTN_A) && n.level < 0.06 {
                    // Only a tap: nothing has happened yet.
                    f.nerve = None;
                } else if !btn(BTN_A) {
                    (f.nerve, f.door) = (None, None);
                    self.tell(script::DOOR_LEFT);
                } else if n.stay() {
                    (f.nerve, f.door) = (None, None);
                    self.days.door_step();
                    self.store();
                    self.sfx.play(Cue::DoorStep(step));
                    if step >= 2 {
                        f.beyond = Some((step + 1, 0.0));
                    }
                    self.tell(script::DOOR_STEPS[step].1);
                }
                return;
            }
            if btnp(BTN_A) {
                f.nerve = Some(self.days.hand_on_door());
                self.sfx.play(Cue::HandOnDoor);
                return;
            }
        }

        let (dx, dy) = arrows();
        let (x0, y0, x1, y1) = maps::FLAT_FLOOR;
        let before = f.you.walked;
        f.you.walk(dx, dy, if btn(BTN_X) { 1.6 } else { 1.05 }, &|x, y| {
            let (x, y) = (x as i32, y as i32);
            let furniture = maps::FLAT.iter().any(|s| {
                let (sx, sy, w, h) = s.solid;
                x >= sx && x < sx + w && y >= sy && y < sy + h
            });
            x >= x0 && x < x1 && y >= y0 && y < y1 && !furniture
        });
        if (before / 13.0).floor() != (f.you.walked / 13.0).floor() {
            self.sfx.play(Cue::Step { on: None, hurry: false });
        }
        let near = f.near();
        // Not a sound but the one.
        let listens = near == Some(FlatSpot::Radio) && btn(BTN_B) && f.you.speed() < 0.05 && self.days.can_find(1);
        f.tuned = if listens { f.tuned + 1 } else { (f.tuned - 6).max(0) };
        if f.tuned >= TUNED_AFTER {
            self.sfx.play(Cue::PhoneDown);
            return self.go(Then::Under(1));
        }
        if near != Some(FlatSpot::Door) {
            f.door = None;
        }
        if btnp(START) && matches!(beat, Beat::Home(_)) {
            return self.sit_down();
        }
        f.eager = if btnp(BTN_A) { EAGER } else { f.eager - 1 };
        let Some(at) = near.filter(|_| f.eager > 0) else { return };
        f.eager = 0;
        // Somebody is waiting to be answered.
        if let Some(scene) = f.waiting {
            if at == if rings { FlatSpot::Phone } else { FlatSpot::Door } {
                f.waiting = None;
                f.k = 0.0;
                self.sfx.play(if rings { Cue::PhoneDown } else { Cue::DoorOpens });
                self.say(scene.iter().copied());
            }
            return;
        }
        match (beat, at) {
            (Beat::FalseMorning, _) => match at {
                FlatSpot::Clock => {
                    self.tell(script::FALSE_CLOCK[f.looks.min(2)]);
                    f.looks += 1;
                }
                FlatSpot::Desk | FlatSpot::Report => self.tell(script::FALSE_LOG),
                FlatSpot::Window => self.tell(script::FALSE_WINDOW),
                FlatSpot::Door => {
                    f.door_open = 1.0;
                    self.sfx.play(Cue::DoorOpens);
                    self.go(Then::Next);
                }
                _ => {}
            },
            (_, FlatSpot::Door) => match self.days.door() {
                Ok(step) => {
                    f.door = Some(step);
                    self.tell(script::DOOR_STEPS[step].0);
                }
                Err(_) if beat == Beat::Door => self.go_white(Then::Next),
                Err(s) => self.tell(s),
            },
            // Nothing else, on the last morning. You've got your shoes on.
            (Beat::Door, _) => self.tell(script::POST_IT),
            (_, FlatSpot::Desk) => self.sit_down(),
            (_, FlatSpot::Bed) => {
                if self.days.save.known == 0 {
                    (f.lying, f.in_bed) = (self.days.bed().ok(), true);
                    self.say(script::FIRST_BED.iter().copied());
                } else {
                    self.bed();
                    f.to_desk = self.talk.is_some();
                }
            }
            (_, FlatSpot::Keepsakes) => {
                let found = (1..7).filter(|&n| self.days.save.keepsake(n));
                let mut lines: Vec<Line> = found.map(|n| (Who::None, script::KEEPSAKES[n].1)).collect();
                if lines.is_empty() && self.days.save.beaten == 0 {
                    self.tell(script::NO_KEEPSAKES);
                } else {
                    let under = (0..3).filter(|&n| self.days.save.beaten >> n & 1 != 0);
                    lines.extend(under.map(|n| (Who::None, script::UNDER_SHELF[n])));
                    self.say(lines);
                }
            }
            (_, what) => self.tell(self.days.look(what)),
        }
    }

    fn sit_down(&mut self) {
        let s = &self.days.save;
        if s.chapter == 6 {
            // Every dream but one is written.
            self.go(Then::Next);
        } else if s.known == 0 {
            self.tell(script::NOTHING_TO_WRITE);
        } else {
            let last = s.order.iter().rev().find(|&&o| o != 0).copied().unwrap_or(1);
            let entry = if s.next != 0 { s.next } else { last };
            self.open_book(Use::Desk, entry as usize);
        }
    }

    fn bed(&mut self) {
        match self.days.bed() {
            Err(s) => self.tell(s),
            Ok(n) => {
                let s = &self.days.save;
                // Another door may have been open all this time.
                let elsewhere = (1..7).any(|m| m != n && s.open(m) && !s.done(m));
                if n != 0 && s.known != 0 && elsewhere {
                    let answers = vec![script::BED_BACK, script::BED_STAIRS];
                    self.ask = Some(Choice { answers, picked: 0, about: Asked::Bed });
                } else {
                    self.lie_down(n);
                }
            }
        }
    }
    fn lie_down(&mut self, place: usize) {
        self.sfx.play(Cue::Sleep);
        self.go(Then::Sleep(place));
    }

    // ------------------------------------------------------------- the night

    fn night(&mut self, d: &mut Dreaming, busy: bool, said: bool) {
        d.age += 1;
        d.toast.1 -= 1;
        d.by_lamp = if d.sim.at_lamp().is_some() { d.by_lamp + 1 } else { 0 };
        if let Some(k) = &mut d.met {
            *k = (*k + 0.03).min(1.0);
            if said {
                self.go_white(Then::Finish(d.sim.place));
            }
            return;
        }
        if d.sim.over == Some(End::Caught) {
            d.lost += 1;
            if d.lost > 38 {
                // The page has torn right across, so it is dark already.
                self.go(Then::Wake { caught: true });
                self.fade = 1.0;
            }
        } else if !busy {
            if btnp(START) {
                if d.sim.place == 0 {
                    self.go(Then::Wake { caught: false });
                } else {
                    self.open_book(Use::Night, d.sim.place);
                }
                return;
            }
            let (dx, dy) = arrows();
            d.sim.update(Input { dx, dy, act: btnp(BTN_A), still: btn(BTN_B), hurry: btn(BTN_X) });
            for e in d.sim.events.clone() {
                self.happened(d, e);
            }
            if d.sim.place == 0 {
                self.stairwell(d);
            } else if d.sim.place == 3 && btnp(BTN_A) && self.days.in_triplicate(d.sim.page, d.sim.taken) {
                let (x, y) = middle(maps::the_form());
                if (x - d.sim.you.x).hypot(y - d.sim.you.y) < 22.0 {
                    self.sfx.play(Cue::Paper);
                    self.go(Then::Under(2));
                }
            }
        }
        if d.age % 15 == 1 {
            d.made = nearest_made(&d.sim);
        }
        d.opened.clear();
        d.opened.extend(d.sim.map().its.iter().filter(|&&(x, y)| d.sim.at.its_open(x, y)));
        let tip = tip(d, !self.days.save.woken);
        d.tip = if tip == d.tip.0 { (tip, d.tip.1 + 1) } else { (tip, 0) };
        let look = dream_look(d, &self.days);
        self.fx.update(&look);
        // A little ahead of where you are going; and it stays there when you
        // stop, instead of drifting back.
        let you = &d.sim.you;
        if you.speed() > 0.3 {
            self.lead.0 += (you.fx * 22.0 - self.lead.0) * 0.035;
            self.lead.1 += (you.fy * 12.0 - self.lead.1) * 0.035;
        }
        self.follow((you.x + self.lead.0, you.y - 6.0 + self.lead.1), d.sim.map(), 0.12);
    }

    /// The doors of the stairwell: walk up to one that is there.
    fn stairwell(&mut self, d: &mut Dreaming) {
        // There is another way out, for somebody who lets the light go.
        let waits = d.sim.you.speed() < 0.05 && maps::by_the_drop(d.sim.tile) && self.days.can_find(0);
        d.stood = if waits { d.stood + 1 } else { 0 };
        if [600, 690, 775, 850].contains(&d.stood) {
            self.sfx.play(Cue::ItsStep { near: 0.2 + d.stood as f32 / 2000.0, pan: 0.2, wading: false, place: 5 });
        }
        if d.stood >= DOWN_AFTER {
            self.sfx.play(Cue::Landed);
            return self.go(Then::Under(0));
        }
        let n = maps::WAYS.iter().position(|&w| w == d.sim.tile).map(|i| i + 1);
        // Up against it: going past one isn't going through it.
        if let Some(n) = n.filter(|&n| self.days.save.open(n) && btn(UP) && d.sim.you.speed() < 0.1) {
            self.sfx.play(Cue::DoorOpens);
            self.go(Then::Sleep(n));
        }
    }

    fn happened(&mut self, d: &mut Dreaming, e: Event) {
        let (px, py) = (d.sim.you.x, d.sim.you.y);
        let n = d.sim.place;
        match e {
            Event::Step { x, y, on, reach, hurry } => {
                self.sfx.play(Cue::Step { on, hurry });
                // Only what something might hear is worth a ring.
                if reach > 20.0 {
                    self.fx.ripple(x, y, reach);
                }
            }
            Event::ItSteps { x, y, wading } => {
                let near = (1.0 - (x - px).hypot(y - py) / 200.0).max(0.0);
                self.sfx.play(Cue::ItsStep { near, pan: ((x - px) / 120.0).clamp(-1.0, 1.0), wading, place: n });
            }
            Event::Carried => self.sfx.play(Cue::Carried),
            Event::Flown => self.sfx.play(Cue::Flown),
            Event::Landed => self.sfx.play(Cue::Landed),
            Event::Lamp(_) => {
                self.sfx.play(Cue::Lamp);
                self.fx.spark(px, py);
                self.days.keep(&d.sim);
                self.store();
            }
            Event::Took(i) => {
                self.fx.spark(px, py);
                self.days.keep(&d.sim);
                self.store();
                match d.sim.map().things[i].kind {
                    Kind::Word(w) => {
                        d.toast = (w.name(), 150);
                        self.sfx.play(Cue::TakeWord);
                    }
                    Kind::Keepsake => {
                        self.sfx.play(Cue::TakeKeepsake);
                        self.tell(script::KEEPSAKES[n].0);
                    }
                    Kind::Form => {
                        self.sfx.play(Cue::Paper);
                        self.say(script::BLANK_FORM.iter().copied());
                    }
                    _ => {}
                }
            }
            Event::Read(i) => {
                self.sfx.play(Cue::Paper);
                let signs = if n == 0 { &script::STAIRWELL_SIGNS[..] } else { script::SIGNS[n] };
                self.tell(signs.get(i as usize).copied().unwrap_or(""));
            }
            Event::Plate(_, down) => {
                self.sfx.play(if down { Cue::PlateDown } else { Cue::PlateUp });
                self.sfx.play(if down { Cue::DoorOpens } else { Cue::DoorShuts });
            }
            Event::ItsDoor(..) => self.sfx.play(Cue::ItsDoor),
            Event::Noticed => self.sfx.play(Cue::Noticed),
            Event::Hunts => self.sfx.play(Cue::Hunts),
            Event::Lost => self.sfx.play(Cue::Lost),
            Event::Grabbed => {
                self.sfx.play(Cue::Grabbed);
                self.fx.shake = self.fx.shake.max(2.0);
            }
            Event::Held => self.sfx.play(Cue::BreathHeld),
            Event::Breathed => self.sfx.play(Cue::BreathOut),
            Event::Gasped => {
                self.sfx.play(Cue::Gasp);
                self.fx.ripple(px, py, 80.0);
            }
            Event::Caught => {
                self.sfx.play(Cue::Caught);
                self.fx.caught();
                // Soft: it is sleep letting go of you, not a blow.
                self.fx.shake = 2.0;
            }
            Event::Met => {
                self.sfx.play(Cue::Met(n));
                d.met = Some(0.0);
                self.say(script::MEETINGS[n].iter().copied());
            }
        }
    }

    fn follow(&mut self, at: (f32, f32), map: &Map, k: f32) {
        let axis = |p: f32, m: f32, s: f32| if m <= s { (m - s) / 2.0 } else { (p - s / 2.0).clamp(0.0, m - s) };
        let to = (axis(at.0, map.w as f32 * TS, W as f32), axis(at.1, map.h as f32 * TS, H as f32));
        self.cam.0 += (to.0 - self.cam.0) * k;
        self.cam.1 += (to.1 - self.cam.1) * k;
    }

    // ------------------------------------------------- what isn't in the log

    fn under(&mut self, u: &mut Under, busy: bool, said: bool) {
        u.age += 1;
        u.shake *= 0.86;
        let which = u.deep.which;
        if u.deep.beaten {
            if said {
                self.go_white(Then::Up(Some(which)));
            }
            return;
        }
        if busy {
            return;
        }
        let (dx, dy) = arrows();
        // X lets go of a cord, or tears a sheet up: once, for a press.
        let still = if which == 0 { btn(BTN_B) } else { btnp(BTN_B) };
        u.deep.update(Input { dx, dy, act: btnp(BTN_A), still, hurry: btn(BTN_X) });
        for e in u.deep.events.clone() {
            use deep::Event as E;
            match e {
                E::Step => self.sfx.play(Cue::Step { on: None, hurry: btn(BTN_X) }),
                E::Room => {
                    self.sfx.play(Cue::DoorOpens);
                    self.days.got_to(&u.deep);
                    self.store();
                    self.room_note(u);
                }
                E::LightOn => self.sfx.play(Cue::Switch(true)),
                E::LightOff => self.sfx.play(Cue::Switch(false)),
                E::ItFalls => {
                    self.sfx.play(Cue::Falls);
                    u.shake = 3.0;
                }
                E::Fell => self.sfx.play(Cue::Falls),
                E::PickUp => self.sfx.play(Cue::Plug(0)),
                E::PlugIn => self.sfx.play(Cue::Plug(1)),
                E::LetGo => self.sfx.play(Cue::Plug(2)),
                E::Taut => self.sfx.play(Cue::Refuse),
                E::Cut => self.sfx.play(Cue::Plug(3)),
                E::HandIn => self.sfx.play(Cue::PageTurn),
                E::TornUp => self.sfx.play(Cue::Tears),
                E::Plate(down) => self.sfx.play(if down { Cue::PlateDown } else { Cue::PlateUp }),
                E::Struck(_) => {
                    self.sfx.play(Cue::Tears);
                    u.shake = 2.0;
                }
                E::Signed => self.sfx.play(if which == 1 { Cue::DialTone } else { Cue::Ink }),
                E::Caught => {
                    self.sfx.play(Cue::Caught);
                    u.shake = 2.5;
                }
                E::Beaten => {
                    self.sfx.play(Cue::Lamp);
                    self.say(script::UNDER_LAST[which].iter().copied());
                }
            }
        }
        // Whatever is there walks about, too.
        if let (Area::Dark(a), 0) = (&u.deep.area, self.t % 26) {
            if !a.lit {
                if let Some(c) = a.coats.iter().find(|c| c.falls == 0) {
                    let near = (1.0 - (c.body.x - a.you.x).hypot(c.body.y - a.you.y) / 200.0).max(0.0);
                    self.sfx.play(Cue::ItsStep { near, pan: ((c.body.x - a.you.x) / 120.0).clamp(-1.0, 1.0), wading: false, place: 5 });
                }
            }
        }
    }
    /// What a room says for itself on coming in, once.
    fn room_note(&mut self, u: &mut Under) {
        if u.deep.boss() && !u.named {
            (u.age, u.named) = (0, true);
        }
        self.tell(script::UNDER_ROOMS[u.deep.which][u.deep.room]);
    }

    fn hearing(&mut self, h: &mut Hearing, trace: &mut Vec<f32>, busy: bool, said: bool) {
        if said {
            h.said();
            if h.part == Part::Asked {
                let answers = script::COURT_ANSWERS.iter().map(|a| a.0).collect();
                self.ask = Some(Choice { answers, picked: 0, about: Asked::Oath });
            } else if h.part == Part::Over {
                self.go_white(Then::Next);
            }
            return;
        }
        if busy {
            return;
        }
        let (was, part) = (h.at, h.part);
        h.update(btn(BTN_B));
        if h.listening {
            // The pen goes on, whether or not there is anything.
            let last = trace.last().copied().unwrap_or(0.0);
            trace.push(last + (h.loud() - last) * 0.2);
            if trace.len() > 600 {
                trace.drain(..300);
            }
            if let (script::Heard::Said(who, l), true) = (&h.now().1, h.k.is_multiple_of(3)) {
                if (h.k as f32 * 0.7) < l.len() as f32 {
                    self.sfx.play(Cue::Letter(*who));
                }
            }
        }
        if let Some(n) = h.note {
            let both = matches!(h.now().1, script::Heard::Song { both: true, .. });
            self.sfx.play(Cue::Sung { midi: n.0, frames: n.1, both });
        }
        if h.at != was && matches!(h.now().1, script::Heard::Song { .. }) {
            self.sfx.play(Cue::BreathHeld);
        }
        if h.part == Part::After && part != Part::After {
            self.say(script::COURT_AFTER.iter().copied());
        }
    }

    // ------------------------------------------------- the curve, the street

    fn curve(&mut self, c: &mut Curve, white: &mut f32, pencil: &mut Option<usize>, busy: bool) {
        if c.task == Task::Over {
            *white = (*white + 0.006).min(1.0);
            if *white >= 1.0 {
                self.go_white(Then::Next);
            }
            return;
        }
        // Staying goes on while things are being said.
        let staying = matches!(c.task, Task::Stay | Task::AsLongAsYouLike);
        if busy && !staying {
            return;
        }
        if let Some(p) = pencil {
            let words = owned(self.days.save.owned, false);
            if along(p, words.len(), LEFT, RIGHT) {
                self.sfx.play(Cue::Move);
            }
            if btnp(BTN_B) || btnp(START) {
                *pencil = None;
            } else if btnp(BTN_A) {
                let Word::Matter(m) = words[*p] else { return };
                *pencil = None;
                match c.pencil(m) {
                    Ok(()) => self.sfx.play(Cue::Pencil),
                    Err(s) => self.tell(s),
                }
            }
            return;
        }
        if btnp(START) {
            if c.unwritten() {
                *pencil = Some(0);
                self.sfx.play(Cue::Paper);
            } else if !busy {
                self.sfx.play(Cue::Refuse);
                self.tell(script::CURVE_INK);
            }
            return;
        }
        let (dx, dy) = arrows();
        let was = c.told;
        c.update(Input { dx, dy, act: btnp(BTN_A) && !busy, still: btn(BTN_B), hurry: false });
        if c.told > was {
            self.sfx.play(Cue::Ink);
            if c.told == 8 {
                self.sfx.play(Cue::Crew);
            }
        }
        if !c.steps.is_empty() {
            self.sfx.play(Cue::Step { on: Some(Matter::Snow), hurry: false });
        }
        if !c.say.is_empty() {
            let lines = std::mem::take(&mut c.say);
            match &mut self.talk {
                Some(t) => t.lines.extend(lines),
                None => self.say(lines),
            }
        }
        self.follow((c.you.x, c.you.y - 6.0), &c.place.map, 0.07);
    }

    fn street(&mut self, st: &mut Street, busy: bool) {
        let was = (st.posted, st.next, st.tram_doors > 0.5);
        st.update(Input { dx: arrows().0, hurry: btn(BTN_X), ..Input::default() }, busy);
        if !was.0 && st.posted {
            self.sfx.play(Cue::Post);
        }
        if was.1 != st.next && maps::STREET[st.next - 1].0 == Stop::TramStop {
            self.sfx.play(Cue::TramBell);
        }
        if was.2 != (st.tram_doors > 0.5) {
            self.sfx.play(Cue::TramDoors);
        }
        if !st.say.is_empty() {
            let lines = std::mem::take(&mut st.say);
            self.say(lines);
        }
        if st.asking && self.ask.is_none() {
            let answers = script::TRAM_CHOICE.iter().map(|c| c.0).collect();
            self.ask = Some(Choice { answers, picked: 0, about: Asked::Tram });
        }
        let to = (st.you.x - W as f32 * 0.42).clamp(0.0, (maps::STREET_W - W) as f32);
        self.cam.0 += (to - self.cam.0) * 0.06;
        if st.over {
            self.go_white(Then::Next);
        }
    }

    // ------------------------------------------------------ title and pause

    fn menu(&self) -> &'static [&'static str] {
        if self.has_save { &["Go on", "Begin again (hold)", "Options"] } else { &["Begin", "Options"] }
    }

    fn title(&mut self, picked: &mut usize, wipe: &mut i32) {
        if along(picked, self.menu().len(), UP, DOWN) {
            self.sfx.play(Cue::Move);
        }
        let what = self.menu()[*picked];
        let again = what.starts_with("Begin again");
        *wipe = if again && btn(BTN_A) { *wipe + 1 } else { 0 };
        if *wipe > 110 {
            // A new notebook, but the same reader.
            let old = &self.days.save;
            let save = Save { speed: old.speed, gentle: old.gentle, noted: true, ..Save::default() };
            self.days = Days::new(save);
            self.sfx.play(Cue::BookOpen);
            self.go(Then::Beat);
        } else if (btnp(BTN_A) || btnp(START)) && !again {
            self.sfx.play(Cue::BookOpen);
            if what == "Options" {
                self.pause = Some(0);
            } else {
                self.go(Then::Resume);
            }
        }
    }

    fn pause_lines(&self) -> Vec<String> {
        let s = &self.days.save;
        let mut v = vec!["Go on".to_string()];
        if matches!(&self.state, State::Night(d) if d.met.is_none()) {
            v.push("Wake up".into());
        }
        if matches!(&self.state, State::Under(u) if !u.deep.beaten) {
            v.push("This room again".into());
            v.push("Wake up".into());
        }
        v.push(format!("Text: {}", ["slow", "steady", "quick"][s.speed as usize]));
        v.push(format!("Gentle: {}", if s.gentle { "on" } else { "off" }));
        if !matches!(self.state, State::Title { .. }) {
            v.push("Leave it there".into());
        }
        v
    }

    fn paused(&mut self) {
        let Some(mut at) = self.pause else { return };
        let lines = self.pause_lines();
        if along(&mut at, lines.len(), UP, DOWN) {
            self.sfx.play(Cue::Move);
        }
        self.pause = Some(at);
        if btnp(SELECT) || btnp(BTN_B) || btnp(START) {
            self.pause = None;
            self.sfx.play(Cue::BookShut);
            return;
        }
        let (back, pressed) = (btnp(LEFT), btnp(BTN_A));
        if !(pressed || back || btnp(RIGHT)) {
            return;
        }
        match lines[at].split(':').next().unwrap_or("") {
            "Text" => self.days.save.speed = (self.days.save.speed + if back { 2 } else { 1 }) % 3,
            "Gentle" => {
                self.days.save.gentle ^= true;
                if let State::Night(d) = &mut self.state {
                    d.sim.gentle = self.days.save.gentle;
                }
                if let State::Under(u) = &mut self.state {
                    u.deep.gentle = self.days.save.gentle;
                }
            }
            _ if !pressed => return,
            "Go on" => self.pause = None,
            "This room again" => {
                self.pause = None;
                if let State::Under(u) = &mut self.state {
                    *u.deep = Deep::new(u.deep.which, u.deep.room, u.deep.gentle);
                }
            }
            "Wake up" => {
                self.pause = None;
                let deep = matches!(self.state, State::Under(_));
                self.go(if deep { Then::Up(None) } else { Then::Wake { caught: false } });
            }
            _ => {
                self.pause = None;
                self.go(Then::Title);
            }
        }
        self.sfx.play(Cue::Choose);
        if self.has_save {
            self.store();
        }
    }

    // --------------------------------------------------- from one to another

    fn arrive(&mut self, then: Then) {
        (self.talk, self.ask, self.book) = (None, None, None);
        match then {
            Then::Title => self.state = State::Title { picked: 0, wipe: 0 },
            Then::Resume if self.days.save.under > 0 => self.go_under(self.days.save.under as usize - 1),
            Then::Under(n) => self.go_under(n),
            Then::Up(beaten) => {
                let last = self.days.come_up(beaten);
                self.sfx.play(Cue::Wake { caught: false });
                self.beat();
                match (beaten, &mut self.state) {
                    (Some(_), _) if !last => {
                        let lines = self.back_cover();
                        self.state = State::Cover { shown: lines.len(), lines, k: 0.0, ink: false };
                    }
                    (_, State::Flat(f)) if f.hour == Hour::Evening && !last => f.hour = Hour::Dark,
                    _ => {}
                }
            }
            Then::Resume if self.days.save.asleep > 0 => self.sleep(self.days.save.asleep as usize - 1),
            Then::Resume | Then::Beat => self.beat(),
            Then::Next => {
                self.days.next();
                self.beat();
            }
            Then::Sleep(n) => self.sleep(n),
            Then::Wake { caught } => {
                let lost = matches!(&self.state, State::Night(d) if d.sim.fruitless());
                let lines = self.days.wake(caught || lost);
                self.sfx.play(Cue::Wake { caught });
                self.beat();
                if let State::Flat(f) = &mut self.state {
                    if f.hour == Hour::Evening {
                        f.hour = Hour::Dark;
                    }
                    f.in_bed = !lines.is_empty();
                }
                self.say(lines);
            }
            Then::Finish(n) => {
                let new = !self.days.save.done(n);
                self.days.finish(n);
                self.store();
                if new {
                    self.state = State::Page;
                    self.open_book(Use::Facts { line: 0 }, n);
                } else {
                    self.beat();
                }
            }
        }
    }

    /// The lines inside the back cover, in the order they are written there.
    fn back_cover(&self) -> Vec<&'static str> {
        (0..3).filter(|n| self.days.save.beaten >> n & 1 != 0).map(|n| script::BACK_COVER[n]).collect()
    }

    fn go_under(&mut self, which: usize) {
        let deep = Box::new(self.days.go_under(which));
        self.store();
        let mut u = Under { deep, age: 0, named: false, shake: 0.0 };
        self.room_note(&mut u);
        if u.deep.room == 0 {
            let note = self.talk.take().map(|t| t.lines).unwrap_or_default();
            self.say(script::UNDER_FIRST[which].iter().copied().chain(note));
        }
        self.state = State::Under(u);
    }

    fn sleep(&mut self, place: usize) {
        let night = self.days.sleep(place);
        self.store();
        let sim = Box::new(Sim::new(maps::dream(place), night));
        self.fx.clear();
        self.lead = (0.0, 0.0);
        self.follow((sim.you.x, sim.you.y), sim.map(), 1.0);
        self.state = State::Night(Dreaming { sim, age: 0, met: None, lost: 0, toast: ("", 0), stood: 0, by_lamp: 0, tip: ("", 0), opened: Vec::new(), made: Default::default() });
        if place == 0 && self.days.save.lucid() && !self.days.save.lucid_told {
            self.days.save.lucid_told = true;
            self.say(script::LUCID.iter().copied());
        }
    }

    /// Set the scene for wherever the story has got to.
    fn beat(&mut self) {
        self.store();
        self.state = match self.days.beat() {
            Beat::Talk(scene, hour, with) => State::Flat(self.scene(scene, hour, with)),
            Beat::Ask => {
                let q = &script::CALLUMS_QUESTION;
                self.say(q.lead.iter().copied());
                let answers = q.answers.iter().map(|a| a.0).collect();
                self.ask = Some(Choice { answers, picked: 0, about: Asked::Callum });
                let mut f = Flat::new(Hour::Day, With::Callers);
                f.stand_at(FlatSpot::Door);
                f.k = 1.0;
                State::Flat(f)
            }
            Beat::Home(hour) => State::Flat(Flat::new(hour, With::Nothing)),
            Beat::FalseMorning => State::Flat(Flat::new(Hour::False, With::Nothing)),
            Beat::Door => State::Flat(Flat::new(Hour::Morning, With::Nothing)),
            Beat::Nights(which) => State::Nights { which, shown: 0, k: 0.6 },
            Beat::LastEntry => {
                self.open_book(Use::Last { entry: LastEntry::default(), after: 0 }, 7);
                State::Page
            }
            Beat::Written => {
                self.open_book(Use::Written, 7);
                State::Page
            }
            Beat::Report => State::Report { n: 0, turn: 0.0 },
            Beat::Crash => State::Crash(0),
            Beat::Curve => {
                let c = Box::new(Curve::new());
                self.follow((c.you.x, c.you.y), &c.place.map, 1.0);
                State::Curve { c, white: 0.0, pencil: None }
            }
            Beat::Street => {
                self.cam = (0.0, 0.0);
                State::Street(Box::default())
            }
            Beat::LastLine => State::LastLine { picked: 0, written: 0.0 },
            Beat::Credits => State::Credits { scroll: 0.0, last: false },
            Beat::LastCredits => State::Credits { scroll: 0.0, last: true },
            Beat::BackCover => State::Cover { lines: self.back_cover(), shown: 1, k: 0.0, ink: false },
            Beat::InInk => State::Cover { lines: script::TOLD_AT_LAST.to_vec(), shown: 1, k: 0.0, ink: true },
            Beat::Hearing => {
                self.say(script::COURT.iter().copied());
                State::Hearing { h: Box::default(), trace: Vec::new() }
            }
        };
    }

    /// The flat, with something being said in it. When it is somebody else's
    /// idea, you go to the phone or the door yourself.
    fn scene(&mut self, scene: script::Scene, hour: Hour, with: With) -> Flat {
        let mut f = Flat::new(hour, with);
        let theirs = match with {
            With::Phone => matches!(scene[0].0, Who::Fran | Who::Joan),
            With::Knock | With::Callers => true,
            _ => false,
        };
        match with {
            With::Phone if !theirs => f.stand_at(FlatSpot::Phone),
            With::Tram => {
                f.stand_at(FlatSpot::Door);
                f.door_open = 1.0;
            }
            With::Nothing if hour != Hour::Evening => f.in_bed = true,
            _ => f.stand_at(FlatSpot::Desk),
        }
        if theirs {
            f.waiting = Some(scene);
            self.sfx.play(if with == With::Phone { Cue::PhoneRings } else { Cue::Knock });
        } else {
            match with {
                With::Letter(_) => self.sfx.play(Cue::Paper),
                With::Phone if hour == Hour::Evening => self.sfx.play(Cue::PhoneRings),
                _ => {}
            }
            self.say(scene.iter().copied());
        }
        f
    }

    // ------------------------------------------------- what it is to sound like

    fn sound(&self) -> SoundScene {
        let s = &self.days.save;
        let mut out = SoundScene {
            breath: 1.0,
            sight: 1.0,
            chord: s.dreams(),
            done: (1..7).filter(|&n| s.done(n)).fold(0, |bits, n| bits | 1 << n),
            hushed: self.talk.is_some() || self.book.is_some() || self.pause.is_some(),
            ..SoundScene::default()
        };
        match &self.state {
            State::Flat(f) => {
                out.at = Where::Flat(f.hour as u8);
                out.panic = f.nerve.as_ref().map_or(0.0, |n| n.level);
                out.radio = 0.35;
                out.tuned = f.tuned as f32 / TUNED_AFTER as f32;
            }
            State::Page | State::Report { .. } | State::LastLine { .. } => out.at = Where::Flat(0),
            State::Nights { .. } => out.at = Where::Black,
            State::Night(d) => {
                let sim = &d.sim;
                out.at = Where::Dream(sim.place);
                out.breath = sim.breath;
                out.holding = sim.holding;
                out.danger = sim.danger();
                out.sight = sim.sight();
                if let Some(i) = &sim.it {
                    out.it_near = (1.0 - (i.x - sim.you.x).hypot(i.y - sim.you.y) / 160.0).max(0.0);
                    out.hunted = i.manner.hunts() && i.mood == Mood::Hunt;
                }
                for (n, &(m, near, pan)) in d.made.iter().enumerate() {
                    (out.made[n], out.made_near[n], out.made_pan[n]) = (m, near, pan);
                }
                // Rewritten, the dream plays it back from where you need to go.
                if let Some((x, y)) = sim.goal().filter(|_| sim.page != maps::dream(sim.place).page) {
                    out.radio = (1.0 - (x - sim.you.x).hypot(y - sim.you.y) / 420.0).clamp(0.06, 1.0) * 0.6;
                    out.radio_pan = ((x - sim.you.x) / 160.0).clamp(-0.8, 0.8);
                }
            }
            State::Crash(_) => (out.at, out.silence) = (Where::Curve, true),
            State::Curve { c, .. } => {
                out.at = Where::Curve;
                out.told = c.told;
                out.staying = matches!(c.task, Task::Stay | Task::AsLongAsYouLike);
                out.holding = c.holding;
            }
            State::Street(st) => {
                out.at = Where::Street;
                out.evening = st.evening;
                out.tram = st.tram.map(|x| {
                    let d = x - st.you.x;
                    ((1.0 - d.abs() / 320.0).max(0.0), (d / 160.0).clamp(-1.0, 1.0))
                });
            }
            State::Credits { .. } => out.at = Where::Credits,
            State::Cover { .. } => out.at = Where::Flat(0),
            State::Hearing { h, .. } => {
                out.at = Where::Hearing;
                out.staying = h.listening;
            }
            State::Under(u) => {
                out.at = Where::Under(u.deep.which);
                let (x, y) = (u.deep.you().x, u.deep.you().y);
                let near = |ox: f32, oy: f32| (1.0 - (ox - x).hypot(oy - y) / 220.0).max(0.05);
                let boss = u.deep.boss() && u.deep.lost == 0 && !u.deep.beaten && self.talk.is_none();
                out.it_near = match &u.deep.area {
                    _ if !boss => 0.0,
                    Area::Dark(a) => a.coats.iter().filter(|c| c.falls == 0).map(|c| near(c.body.x, c.body.y)).fold(0.0, f32::max),
                    Area::Line(a) if a.held > 0 => 0.0,
                    Area::Line(a) => a.tones.iter().map(|c| near(c.x, c.y)).fold(0.0, f32::max),
                    Area::Copies(a) => a.pen.as_ref().filter(|_| a.clock > 0).map_or(0.0, |p| near(p.x, p.y)),
                };
                out.hunted = match &u.deep.area {
                    Area::Dark(a) => !a.lit,
                    Area::Line(_) => true,
                    Area::Copies(a) => a.after == Some(2),
                };
            }
            State::Title { .. } | State::Lines { .. } | State::Between => {}
        }
        if self.book.as_ref().is_some_and(|b| b.read_over > 0.0) {
            out.radio = 1.0;
        }
        out
    }

    // --------------------------------------------------------------- drawing

    pub fn draw(&mut self) {
        camera(0, 0);
        noclip();
        blend(Blend::Alpha);
        cls(DARK);
        let t = self.t;
        match &self.state {
            State::Between | State::Page => {}
            State::Lines { lines, age } => log_view::draw_lines(lines, 0.0, (*age as f32 / 40.0).min(1.0), t),
            State::Title { picked, wipe } => log_view::draw_title(self.menu(), *picked, *wipe as f32 / 110.0, t),
            State::Flat(f) => self.draw_flat(f),
            State::Night(d) => self.draw_night(d),
            State::Nights { which, shown, k } => log_view::draw_nights(script::NIGHTS[*which], *shown, *k, t),
            State::Report { n, turn } => log_view::draw_report(*n, *turn, t),
            State::Crash(age) => {
                curve_view::draw_crash((*age as f32 / CRASH as f32).min(1.0), t);
                hint("X  go past this", age - 20);
            }
            State::Curve { c, white, pencil } => self.draw_curve(c, *white, *pencil),
            State::Street(st) => {
                let look = StreetLook {
                    ellis: body(&st.you, btn(BTN_X)),
                    near: st.near,
                    posted: st.posted,
                    beans: st.beans,
                    helping: st.helping,
                    tram: st.tram,
                    tram_doors: st.tram_doors,
                    aboard: st.aboard,
                    evening: st.evening,
                    white: st.white,
                };
                street_view::draw(&look, self.cam.0, t);
            }
            State::LastLine { picked, written } => {
                log_view::draw_last_entry(&script::LAST_ENTRIES, *picked, written.min(1.0), t);
            }
            State::Credits { scroll, last } => {
                log_view::draw_lines(if *last { script::LAST_CREDITS } else { script::CREDITS }, *scroll, 1.0, t);
            }
            State::Under(u) => {
                let mut ellis = body(u.deep.you(), btn(BTN_X));
                if let Area::Dark(a) = &u.deep.area {
                    // An arm up, for a moment.
                    if a.lit && a.since < 14 {
                        ellis.pose = Pose::Reach;
                    }
                }
                deep_view::draw(&u.deep, ellis, t);
                if self.clear_view() {
                    deep_view::draw_name(u.deep.which, u.named, u.age);
                }
            }
            State::Cover { lines, shown, k, ink } => deep_view::draw_page(lines, *shown, *k, *ink, t),
            State::Hearing { h, trace } => {
                hearing_view::draw(h, trace, t);
                if self.clear_view() && !h.listening && matches!(h.part, Part::Tape) {
                    hint(script::COURT_HOLD, 60);
                } else if self.clear_view() && h.part == Part::Heard {
                    hint(script::COURT_RISE, 60);
                }
            }
        }
        camera(0, 0);
        if let Some(b) = &self.book {
            self.draw_book(b);
        }
        if let Some(talk) = &self.talk {
            let (who, line) = talk.lines[0];
            art::say(who, line, talk.shown as usize, t);
            // The first few say which button it is.
            if self.days.save.chapter == 0 && self.days.save.beat == 0 && talk.shown >= line.len() as f32 {
                font(FONT_MICRO, 1);
                text("Z", W - 26, H - 15, with_alpha(PALE, 200));
            }
        } else if let Some(c) = &self.ask {
            art::choose(&c.answers, c.picked, t);
        }
        if self.fade > 0.0 {
            let c = if self.white { LIGHT } else { DARK };
            rectfill(0, 0, W, H, with_alpha(c, (self.fade * 255.0) as u8));
        }
        if let Some(at) = self.pause {
            self.draw_pause(at);
        }
    }

    /// Nothing is in front of the world.
    fn clear_view(&self) -> bool {
        self.talk.is_none() && self.book.is_none() && self.ask.is_none() && self.then.is_none()
    }

    fn draw_flat(&self, f: &Flat) {
        let s = &self.days.save;
        let t = self.t;
        let hour = match f.hour {
            Hour::Evening => flat_view::Hour::Evening,
            Hour::Dark => flat_view::Hour::Dark,
            Hour::Day => flat_view::Hour::Day,
            Hour::False => flat_view::Hour::False,
            Hour::Morning => flat_view::Hour::Morning,
        };
        let clock = match f.hour {
            Hour::False => flat_view::Clock::Wrong(f.looks.min(2) as u8),
            Hour::Morning => flat_view::Clock::Goes(6, 50),
            _ if !self.days.ticks() => flat_view::Clock::Stopped,
            Hour::Dark => flat_view::Clock::Goes(4, 4),
            Hour::Day => flat_view::Clock::Goes(14, 20),
            Hour::Evening => flat_view::Clock::Goes(21, 10),
        };
        let mut ellis = body(&f.you, btn(BTN_X));
        if f.nerve.is_some() {
            ellis.pose = Pose::Reach;
        } else if btn(BTN_B) && ellis.pose == Pose::Stand && self.clear_view() {
            ellis.pose = Pose::Hold;
        }
        let answered = f.waiting.is_none();
        let mut keepsakes = [false; 7];
        for (n, k) in keepsakes.iter_mut().enumerate().skip(1) {
            *k = s.keepsake(n);
        }
        let look = FlatLook {
            ellis,
            hour,
            clock,
            dreams: s.dreams(),
            keepsakes,
            door_steps: s.door as usize,
            door_open: f.door_open,
            panic: f.nerve.as_ref().map_or(0.0, |n| n.level),
            envelopes: self.days.envelopes(),
            report_open: s.chapter >= 8,
            dish: self.days.dish(),
            ringing: f.with == With::Phone && !answered,
            knock: matches!(f.with, With::Knock | With::Callers) && !answered,
            in_bed: f.in_bed,
            tram: f.with == With::Tram,
            near: f.near().filter(|_| self.clear_view() && !f.in_bed),
        };
        flat_view::draw(&look, t);
        if f.tuned > 240 {
            // Everything but the radio goes a bit further off.
            let k = (f.tuned - 240) as f32 / (TUNED_AFTER - 240) as f32;
            rectfill(0, 0, W, H, with_alpha(DARK, (k * 170.0) as u8));
            art::glow(154, 62, 26, sdk::rgb(0x7a, 0xd8, 0x9a), 0.25 + 0.5 * k);
        }
        if let Some((step, k)) = f.beyond {
            flat_view::draw_beyond(step, k, t);
        }
        match f.with {
            With::Letter(n) if self.talk.is_some() => log_view::draw_letter(n, f.k, t),
            With::Callers if answered => flat_view::draw_callers(f.k, t),
            With::Tram => flat_view::draw_false_tram(f.k, t),
            _ => {}
        }
        if !self.clear_view() {
            return;
        }
        if f.door.is_some() {
            hint(script::DOOR_ASK, 60);
        } else if s.known == 0 && matches!(self.days.beat(), Beat::Home(_)) {
            hint("Arrows walk    Z look    Tab options", 60);
        }
    }

    fn draw_night(&self, d: &Dreaming) {
        let t = self.t;
        let s = &d.sim;
        let cam = (self.cam.0.round() as i32, self.cam.1.round() as i32);
        // Once the picture of them is all there, nothing shows behind it.
        if d.met.is_none_or(|k| k < 1.0) {
            dream_view::draw(&dream_look(d, &self.days), &self.fx, cam, t);
        }
        camera(0, 0);
        if let Some(k) = d.met {
            dream_view::draw_meeting(s.place, k, t);
            return;
        }
        if d.stood > 480 {
            // The light was in the way of it.
            let k = ((d.stood - 480) as f32 / (DOWN_AFTER - 480) as f32).min(1.0);
            let (x, y) = middle((s.you.x as i32 / 16, 10));
            let x = x.clamp(9.0 * TS, 25.0 * TS);
            art::glow(x as i32 - cam.0, y as i32 - cam.1, 30 + (k * 30.0) as i32, sdk::rgb(0xe8, 0xb8, 0x60), 0.12 + 0.6 * k);
        }
        dream_view::draw_arrival(s.place, d.age);
        if !self.clear_view() {
            return;
        }
        let (x, y) = (s.you.x as i32 - cam.0, s.you.y as i32 - cam.1);
        if d.toast.1 > 0 {
            label(d.toast.0, x, y - 34 - (150 - d.toast.1).min(12) / 2, d.toast.1 * 8);
        } else if s.can_meet() && s.place != 3 || s.sign().is_some() {
            label("Z", x, y - 32, 255);
        } else if s.lucid && d.by_lamp > 0 && s.place != 0 {
            // Said when you come to it, and then it leaves you be.
            label("Enter: write", x, y - 32, (240 - d.by_lamp) * 4);
        }
        hint(d.tip.0, d.tip.1.min(60));
    }

    fn draw_curve(&self, c: &Curve, white: f32, pencil: Option<usize>) {
        let staying = matches!(c.task, Task::Stay | Task::AsLongAsYouLike);
        let mut ellis = body(&c.you, false);
        if staying || c.task == Task::Over {
            ellis.pose = Pose::Sit;
        }
        let look = CurveLook {
            map: &c.place.map,
            ellis,
            told: c.told,
            printing: c.printing,
            with: c.with(),
            kofi_moved: c.kofi_moved(),
            stay: c.stay,
            crew: c.crew(),
            white,
            hold: if c.holding { 1.0 } else { -1.0 },
        };
        curve_view::draw(&look, (self.cam.0 as i32, self.cam.1 as i32), self.t);
        camera(0, 0);
        if let Some(p) = pencil {
            let words = owned(self.days.save.owned, false);
            page_note(&format!("<  {}  >", words[p].name()));
        } else if !self.clear_view() {
        } else if staying && !c.holding {
            page_note(script::CURVE_STAY);
        } else if c.may_rise() {
            page_note(script::CURVE_RISE);
        } else if c.can_act() {
            page_note("Z");
        } else if c.unwritten() {
            page_note(script::CURVE_GAP);
        }
    }

    fn draw_book(&self, b: &Book) {
        let s = &self.days.save;
        let mut words = [None; 3];
        let mut rubbed: [Vec<Word>; 3] = Default::default();
        let (mut hole, mut probably, mut inking) = (0.0, 0.0, 1.0);
        let mut facts: &[&str] = &[];
        match &b.what {
            Use::Last { entry, .. } => {
                rubbed[0].clone_from(&entry.tried);
                words[0] = rubbed[0].pop();
                hole = entry.hole();
            }
            Use::Written => (hole, probably) = (1.0, b.inking),
            _ => {
                let page = match &self.state {
                    State::Night(d) => d.sim.page,
                    _ => s.pages[b.entry],
                };
                for (n, w) in words.iter_mut().enumerate() {
                    *w = Some(on_page(page, n));
                    rubbed[n] = s.rubbed[b.entry][n].iter().flatten().copied().collect();
                }
                facts = self.days.facts(b.entry);
                if let Use::Facts { line } = b.what {
                    facts = &facts[..=line];
                    inking = b.inking;
                }
            }
        }
        let on_dream = (1..7).contains(&b.entry);
        let look = LogLook {
            entry: b.entry,
            known: s.known,
            words,
            rubbed: [&rubbed[0], &rubbed[1], &rubbed[2]],
            inked: on_dream && maps::dream(b.entry).inked,
            owned: s.owned,
            hand: b.hand,
            writing: b.writing,
            facts,
            inking,
            margin: if on_dream { self.days.margin(b.entry) } else { "" },
            hint: if on_dream { self.days.hint(b.entry) } else { "" },
            refusal: if b.refusal.1 > 0 { b.refusal.0 } else { "" },
            read_over: b.read_over,
            open: b.open,
            lucid: matches!(b.what, Use::Night),
            hole,
            probably,
        };
        log_view::draw(&look, self.t);
        // Always, for the first dream; after that only if you seem to wonder.
        let wait = if s.chapter == 0 { 30 } else { 300 };
        if b.idle > wait && b.open >= 1.0 && b.writing.is_none() && b.refusal.1 <= 0 && self.ask.is_none() {
            // At the foot of the right-hand page, where nothing else comes.
            let lines: &[&str] = match (&b.what, b.hand) {
                (Use::Desk, Hand::Reading) if s.done(b.entry) => &["X  shut the log"],
                (Use::Desk, Hand::Reading) => &["Z  change a word", "hold Z  read it over", "X  shut the log"],
                (Use::Desk | Use::Night, Hand::Blank(_)) => &["Up, Down  which word", "Z  rub it out", "X  leave it"],
                (Use::Desk, Hand::Word { .. }) if s.chapter == 0 => &["Up, Down  another word", "Z  write it"],
                _ => &[],
            };
            let c = if matches!(b.what, Use::Night) { PALE } else { INK };
            font(FONT_MICRO, 1);
            for (i, l) in lines.iter().enumerate() {
                let a = ((b.idle - wait) * 6).min(170) as u8;
                text(l, 182, 166 - 9 * (lines.len() - i) as i32, with_alpha(c, a));
            }
        }
    }

    fn draw_pause(&self, at: usize) {
        let lines = self.pause_lines();
        let h = lines.len() as i32 * 13 + 40;
        let y0 = (H - h) / 2;
        rectfill(0, 0, W, H, with_alpha(DARK, 170));
        rectfill(74, y0, 172, h, PALE);
        rect(77, y0 + 3, 166, h - 6, with_alpha(INK, 90));
        font(FONT_8X8, 1);
        for (i, l) in lines.iter().enumerate() {
            let y = y0 + 13 + i as i32 * 13;
            if i == at {
                text(">", 84, y, INK);
            }
            text(l, 96, y, with_alpha(INK, if i == at { 255 } else { 170 }));
        }
        font(FONT_MICRO, 1);
        let what = match lines[at].split(':').next().unwrap_or("") {
            "Gentle" => "breath lasts longer; the crash is skipped",
            "Wake up" => "you keep what you have, and the last lamp",
            "Text" => "or keep X down, to let lines go by",
            _ => "",
        };
        text_centered(what, W / 2, y0 + h - 16, with_alpha(INK, 190));
    }

    // ----------------------------------------------------------------- debug

    /// What is going on, in the console's log, whenever it changes.
    #[cfg(feature = "debug")]
    fn say_where(&mut self) {
        let state = match &self.state {
            State::Between => "between".to_string(),
            State::Lines { .. } => "lines".into(),
            State::Title { picked, .. } => format!("title {picked}"),
            State::Flat(f) => format!("flat {:?} near {:?} waiting {} door {:?} beyond {}", f.hour, f.near(), f.waiting.is_some(), f.door, f.beyond.is_some()),
            State::Night(d) => format!("night {} lamp {:?} over {:?}", d.sim.place, d.sim.lamp, d.sim.over),
            State::Page => "page".into(),
            State::Nights { which, shown, .. } => format!("nights {which} {shown}"),
            State::Report { n, .. } => format!("report {n}"),
            State::Crash(_) => "crash".into(),
            State::Curve { c, .. } => format!("curve {:?} told {}", c.task, c.told),
            State::Street(st) => format!("street {} asking {}", st.next, st.asking),
            State::LastLine { picked, .. } => format!("last line {picked}"),
            State::Credits { last, .. } => format!("credits {last}"),
            State::Under(u) => format!("under {} room {} lost {} beaten {}", u.deep.which, u.deep.room, u.deep.lost > 0, u.deep.beaten),
            State::Cover { shown, .. } => format!("cover {shown}"),
            State::Hearing { h, .. } => format!("hearing {:?} {}", h.part, h.at),
        };
        let book = self.book.as_ref().map(|b| format!(", book at {} {:?} {}", b.entry, b.hand, if b.refusal.1 > 0 { b.refusal.0 } else { "" }));
        let talk = self.talk.as_ref().map(|t| format!(", {:?}: {}", t.lines[0].0, t.lines[0].1));
        let ask = self.ask.as_ref().map(|a| format!(", asks {:?} {}", a.answers, a.picked));
        let beat: String = format!("{:?}", self.days.beat()).chars().take_while(|c| *c != '(').collect();
        let now = format!("{beat} | {state}{}{}{}", book.unwrap_or_default(), talk.unwrap_or_default(), ask.unwrap_or_default());
        if now != self.told {
            trace(&format!("{} {now}", self.t));
            self.told = now;
        }
    }

    /// Everything somebody would need to play it from outside, for a program
    /// that does: while I is held, a line a frame.
    #[cfg(feature = "debug")]
    fn status(&self) {
        if !key(b'I' as u32) {
            return;
        }
        let busy = match () {
            _ if self.then.is_some() || self.fade > 0.5 => "fade",
            _ if self.pause.is_some() => "pause",
            _ if self.talk.as_ref().is_some_and(|t| (t.shown as usize) < t.lines[0].1.len()) => "typing",
            _ if self.talk.is_some() => "said",
            _ if self.ask.is_some() => "ask",
            _ if self.book.is_some() => "book",
            _ => "free",
        };
        let book = self.book.as_ref().map_or("-".into(), |b| format!("{:?}/{}/{:.2}", b.hand, b.writing.is_some(), b.read_over).replace(' ', ""));
        let (what, more) = match &self.state {
            State::Flat(f) => ("flat", format!("{:.1} {:.1} near={:?} waits={} nerve={:.2}", f.you.x, f.you.y, f.near(), f.waiting.is_some(), f.nerve.as_ref().map_or(-1.0, |n| n.level))),
            State::Night(d) => {
                let s = &d.sim;
                let it = s.it.as_ref().map_or("none".into(), |i| format!("{:.0},{:.0},{:?},{:?}", i.x, i.y, i.manner, i.mood));
                let p = s.page;
                (
                    "night",
                    format!(
                        "{:.1} {:.1} place={} page={},{},{} doors={} its={} breath={:.2} it={it} lamp={:?} lucid={} over={:?} met={}",
                        s.you.x, s.you.y, s.place, p.a as u8, p.b as u8, p.it as u8, s.at.doors, s.at.its, s.breath, s.lamp, s.lucid, s.over, d.met.is_some()
                    ),
                )
            }
            State::Curve { c, .. } => {
                let n = c.next().unwrap_or((0.0, 0.0));
                ("curve", format!("{:.1} {:.1} task={:?} next={:.0},{:.0} stay={}", c.you.x, c.you.y, c.task, n.0, n.1, c.stay))
            }
            State::Under(u) => {
                let d = &u.deep;
                ("under", format!("{:.1} {:.1} which={} room={} t={} lost={} tries={}", d.you().x, d.you().y, d.which, d.room, d.t, d.lost, d.tries))
            }
            State::Hearing { h, .. } => ("hearing", format!("0 0 part={:?} at={}", h.part, h.at)),
            State::Street(st) => ("street", format!("{:.1} 0 next={}", st.you.x, st.next)),
            _ => ("other", String::new()),
        };
        let beat: String = format!("{:?}", self.days.beat()).chars().take_while(|c| *c != '(').collect();
        let v = &self.days.save;
        let p = v.pages[self.book.as_ref().map_or(1, |b| b.entry.min(6)).max(1)];
        let n = v.next as usize;
        let o = self.sound();
        let hears = [o.hunted, o.silence, o.staying, o.tram.is_some()].map(|b| b as u8);
        trace(&format!(
            "@ {what} {busy} beat={beat} ch={} book={book} {more} bookpage={},{},{} owned={} taken={} savelamp={} rough={} door={} today={} sound={hears:?}",
            v.chapter, p.a as u8, p.b as u8, p.it as u8, v.owned, v.taken[n], v.lamp[n], v.rough[n], v.door, v.door_today
        ));
    }

    /// Hold D and press: 1-6 a dream, with every word that should be owned by
    /// then; 7 the last night; 8 June; 9 after the end; 0 the stairwell.
    /// N: the next beat, or finish the dream. G: gone to its goal, or
    /// to the next thing at the curve. L: at the
    /// next lamp. W: wake, badly. Works from the title. U and 1-3: under, and
    /// N there is the next room; U and 4: September.
    #[cfg(feature = "debug")]
    fn debug(&mut self) {
        if !key(b'D' as u32) {
            return;
        }
        if key(b'U' as u32) {
            for n in 1..=4u8 {
                if keyp((b'0' + n) as u32) {
                    self.days = Days::new(Save { noted: true, speed: 2, chapter: 9, order: [1, 2, 3, 4, 5, 6], known: 0x7e, owned: 0xffff, ..Save::default() });
                    (self.then, self.pause, self.fade) = (None, None, 0.0);
                    if n < 4 {
                        self.arrive(Then::Under(n as usize - 1));
                    } else {
                        (self.days.save.chapter, self.days.save.beaten) = (10, 7);
                        self.arrive(Then::Beat);
                    }
                }
            }
            return;
        }
        for n in 0..=9u8 {
            if !keyp((b'0' + n) as u32) {
                continue;
            }
            let before: &[u8] = match n {
                0 => &[1, 2],
                1 => &[],
                2 => &[1],
                3 => &[1, 2],
                4 => &[1, 2, 3],
                5 => &[1, 2, 3, 4],
                6 => &[1, 2, 3, 4, 5],
                _ => &[1, 2, 3, 4, 5, 6],
            };
            self.days = Days::new(Save { noted: true, speed: 2, ..Save::default() });
            for &d in before {
                self.days.sleep(d as usize);
                self.days.finish(d as usize);
            }
            (self.then, self.pause, self.fade) = (None, None, 0.0);
            if n < 7 {
                while !matches!(self.days.beat(), Beat::Home(_)) {
                    self.days.next();
                }
                return self.arrive(Then::Sleep(n as usize));
            }
            (self.days.save.chapter, self.days.save.beat) = (n, 0);
            return self.arrive(Then::Beat);
        }
        if let (State::Under(u), true) = (&mut self.state, keyp(b'N' as u32)) {
            let (which, room) = (u.deep.which, u.deep.room + 1);
            if room < deep::rooms(which).len() {
                *u.deep = Deep::new(which, room, u.deep.gentle);
                self.days.got_to(&u.deep);
                (u.age, u.named) = (0, u.deep.boss());
            } else {
                self.arrive(Then::Up(Some(which)));
            }
            return;
        }
        if keyp(b'N' as u32) {
            let then = match &self.state {
                State::Night(d) if d.sim.place > 0 => Then::Finish(d.sim.place),
                State::Night(_) => Then::Wake { caught: false },
                State::Page if self.days.save.chapter < 7 => Then::Beat,
                _ => Then::Next,
            };
            // Being up and about isn't over until something is dreamt.
            if !matches!((&self.state, self.days.beat()), (State::Flat(_), Beat::Home(_))) || self.days.save.chapter == 6 {
                self.arrive(then);
            }
        }
        if keyp(b'W' as u32) && matches!(self.state, State::Night(_)) {
            self.arrive(Then::Wake { caught: true });
        }
        if let State::Curve { c, .. } = &mut self.state {
            if let Some((x, y)) = c.next().filter(|_| keyp(b'G' as u32)) {
                (c.you.x, c.you.y) = (x, y);
            }
        }
        if let State::Night(d) = &mut self.state {
            let goal = d.sim.goal().filter(|_| keyp(b'G' as u32)).map(|g| tile_at(g.0, g.1));
            let lamp = keyp(b'L' as u32).then(|| d.sim.map().lamp(Some(d.sim.lamp.map_or(0, |l| l + 1))));
            if let Some(tile) = goal.or(lamp) {
                (d.sim.you.x, d.sim.you.y) = middle(tile);
                d.sim.tile = tile;
            }
        }
    }
}

/// The buttons, said when they are wanted and not before: how to get away, on
/// the first night, once it has seen you; and that you can wake, once you have
/// a word and can't write by lamps yet.
fn tip(d: &Dreaming, first: bool) -> &'static str {
    let s = &d.sim;
    let after_you = s.it.as_ref().is_some_and(|i| i.manner.hunts() && matches!(i.mood, Mood::Notice | Mood::Hunt | Mood::Look));
    let since = 150 - d.toast.1;
    match () {
        _ if s.over.is_some() || s.place == 0 => "",
        _ if first && after_you => "A  run    X  hold still, and your breath",
        _ if after_you || s.lucid => "",
        _ if !d.toast.0.is_empty() && since > if first { 200 } else { 900 } => "Tab  wake up, and write it down",
        _ if first && d.age > 2400 => "Tab  wake up",
        _ => "",
    }
}

fn dream_look<'a>(d: &'a Dreaming, days: &Days) -> DreamLook<'a> {
    let s = &d.sim;
    let mut ellis = body(&s.you, s.hurrying);
    if s.carried || s.flying() {
        ellis.pose = Pose::Carried;
    } else if s.holding {
        ellis.pose = Pose::Hold;
    }
    let it = s.it.as_ref().map(|i| {
        let pose = if i.flying() {
            Pose::Carried
        } else if i.moving() || i.drifts {
            Pose::Walk
        } else {
            Pose::Stand
        };
        ItLook {
            body: Body { x: i.show.0, y: i.show.1, facing: facing(i.facing.0, i.facing.1), pose, step: i.walked },
            manner: i.manner,
            alert: if i.drifts { s.danger() } else { i.alert() },
            wading: matches!(s.map().ground(i.tile.0, i.tile.1), Ground::Made(Matter::Water | Matter::Smoke)),
        }
    });
    DreamLook {
        place: s.place,
        map: s.map(),
        page: s.page,
        ellis,
        breath: s.breath,
        unseen: s.unseen(),
        it,
        lit: s.lit,
        last_lamp: s.lamp,
        // All to do with copies: there it is again.
        taken: if days.in_triplicate(s.page, s.taken) { s.taken & !(1 << form_in_stacks()) } else { s.taken },
        doors: s.doors,
        its_doors: &d.opened,
        ways: if s.place == 0 { days.save.ways() as u8 } else { 0 },
    }
}

/// A line at the bottom, fading in and out over 360 frames.
fn hint(s: &str, age: i32) {
    if s.is_empty() || age < 0 {
        return;
    }
    let a = (age * 6).min((360 - age).max(0) * 6).clamp(0, 230);
    font(FONT_MICRO, 1);
    let w = text_width(s);
    rectfill(W / 2 - w / 2 - 5, H - 17, w + 10, 12, with_alpha(DARK, (a * 2 / 3) as u8));
    text_centered(s, W / 2, H - 14, with_alpha(PALE, a as u8));
}
/// The same on the white of the curve.
fn page_note(s: &str) {
    font(FONT_MICRO, 1);
    let w = text_width(s);
    rectfill(W / 2 - w / 2 - 5, H - 17, w + 10, 12, with_alpha(PALE, 230));
    text_centered(s, W / 2, H - 14, INK);
}
/// A word over somebody's head.
fn label(s: &str, x: i32, y: i32, a: i32) {
    let a = a.clamp(0, 200);
    font(FONT_MICRO, 1);
    let w = text_width(s);
    rrectfill(x - w / 2 - 3, y - 2, w + 6, 10, 2, with_alpha(DARK, (a * 2 / 3) as u8));
    text_centered(s, x, y, with_alpha(PALE, a as u8));
}
