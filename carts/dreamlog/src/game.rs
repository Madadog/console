//! Drawing, text and input: plays the rules in `sim.rs`.

use crate::sfx::{self, Sfx};
use crate::sim::*;
use crate::world::*;
use lumen_sdk::*;

pub const W: i32 = 320;
pub const H: i32 = 180;

// ------------------------------------------------------------------- colour

const fn hx(rgb: u32) -> u32 {
    (rgb << 8) | 0xFF
}
fn al(c: u32, a: i32) -> u32 {
    (c & 0xFFFF_FF00) | a.clamp(0, 255) as u32
}
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = ((a >> s) & 255, (b >> s) & 255);
        ((x as f32 + (y as f32 - x as f32) * t) as u32) << s
    };
    ch(24) | ch(16) | ch(8) | 0xFF
}
fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x85EB_CA6B) ^ (y as u32).wrapping_mul(0xC2B2_AE35);
    h ^= h >> 13;
    h = h.wrapping_mul(0x27D4_EB2F);
    h ^ (h >> 15)
}

const BLACK: u32 = hx(0x05040a);
const PAPER: u32 = hx(0xe8e0d0);

struct Theme {
    bg0: u32,
    bg1: u32,
    floor: u32,
    floor2: u32,
    wall: u32,
    face: u32,
    accent: u32,
    /// How dark it is away from a light, 0-255.
    gloom: i32,
    grid: bool,
}

fn theme(area: usize, day: bool) -> Theme {
    let t = |bg0, bg1, floor, floor2, wall, face, accent, gloom, grid| Theme {
        bg0: hx(bg0),
        bg1: hx(bg1),
        floor: hx(floor),
        floor2: hx(floor2),
        wall: hx(wall),
        face: hx(face),
        accent: hx(accent),
        gloom,
        grid,
    };
    match area {
        0 => t(0x0b0a14, 0x171428, 0x3a3848, 0x34323f, 0x5c5674, 0x2a2838, 0xd8c890, 60, true),
        1 => t(0x08120e, 0x16281c, 0x3d4a2c, 0x46522e, 0x6b5a3a, 0x3a2f20, 0xf0d070, 40, false),
        2 => t(0x05070f, 0x0e1626, 0x2c3040, 0x272b3a, 0x4a5068, 0x1c2030, 0xff9a3c, 70, true),
        3 => t(0x080604, 0x150e0a, 0x3c2d22, 0x35271d, 0x6a4a30, 0x2a1c12, 0xe8d8b0, 175, false),
        4 => t(0x041014, 0x0a2228, 0x4a6a6c, 0x44625f, 0x7aa0a0, 0x2a4448, 0x9ff0e8, 45, true),
        5 => t(0x100404, 0x220a06, 0x3a2a28, 0x342422, 0x5c3a30, 0x24120e, 0xff6a2a, 80, false),
        6 => t(0x0c1020, 0x1e2840, 0x8a96ac, 0x808ca2, 0x3c4c5c, 0x202a36, 0xe8f4ff, 30, false),
        7 if day => t(0xf4e8d0, 0xf4e8d0, 0xa88458, 0x9e7c52, 0xe0d2b4, 0xb8a888, 0xfff0c0, 0, false),
        7 => t(0x05040a, 0x05040a, 0x3a3028, 0x352b24, 0x4a4458, 0x2c2838, 0xa0b0ff, 95, false),
        _ => t(0x06040a, 0x120a18, 0x30283a, 0x2b2434, 0x504060, 0x201828, 0xf0e8ff, 110, true),
    }
}

/// The colour an area's doorway glows.
fn door_colour(area: usize) -> u32 {
    theme(area, false).accent
}

// --------------------------------------------------------------------- text

const ECHOES: [&[&str]; 7] = [
    &["Every landing has your door on it."],
    &["Plot 14. The beans want tying in.", "Someone has kept the paths cut. Not you. Not lately."],
    &["LAST TRAM 23:40. It is always 23:41.", "A timetable with one name on it, and no destination."],
    &["OVERDUE: one (1) person.", "Every book here is the same book. You haven't finished it."],
    &["NO RUNNING. NO DIVING. NO SLEEPING.", "The deep end goes down past the building."],
    &["They poured a day here once. It has set.", "The shift ends when the whistle goes. The whistle is in your pocket."],
    &["From the top you could see your window, if the light were on.", "Sledge tracks, going up."],
];

const DOOR: [&str; 7] = [
    "Three locks, a chain, a chair under the handle. Not today.",
    "The chain is off. You don't remember taking it off.",
    "Two locks. Something out there is breathing, or it's the pipes.",
    "The chair is back at the desk. Two locks still.",
    "One lock. It is warm.",
    "The last lock turns a little when you look at it. Not yet.",
    "It isn't locked. Was it ever?",
];
const WINDOW: [&str; 7] = [
    "The street. The tram has not come in a long time.",
    "The street. Someone has cut the hedge opposite.",
    "Rain, going up.",
    "A light on in the library. It's hours past closing.",
    "The street is under water to the first-floor sills. It's calm.",
    "A glow over the rooftops, where the foundry was.",
    "Snow, and under it the same street. It looks close.",
];
const PLANT: [&str; 7] = [
    "A pot of soil. You water it anyway.",
    "A green thread, the width of a hair.",
    "Two leaves.",
    "It leans toward the window. There is no sun to lean to.",
    "It needs a bigger pot.",
    "A bud, shut tight.",
    "It has flowered. You never planted anything.",
];
const LOG: [&str; 7] = [
    "The log. First page, your handwriting: 'Write down what you bring back.' The rest is blank.",
    "SHEARS. From the allotment. Gran's plot. I used to keep the paths cut.",
    "STRIDE. From the terminus. I used to run for the last tram, and make it.",
    "LAMP. From the stacks. I used to read on until they put the lights out round me.",
    "FLOAT. From the baths. I used to lie back on the water and trust it.",
    "EMBER. From the foundry. I used to keep warm on very little.",
    "HUSH. From the hill. I used to be able to be quiet and not mind.",
];
const ABILITY_HELP: [&str; 6] = [
    "Z - cut what is in the way",
    "X - cross what can't be walked",
    "you carry your own light",
    "the water will hold you",
    "A - a spark, thrown",
    "S - be the wind a moment",
];
const GUARDIANS: [&str; 9] =
    ["", "", "THE CONDUCTOR", "THE LIBRARIAN", "THE ATTENDANT", "THE FOREMAN", "THE DRIFT", "", "THE DOOR"];

fn blocked_text(t: Tile) -> &'static str {
    match t {
        Tile::Gap => "Too wide to step across.",
        Tile::Bramble => "Brambles, thick as rope.",
        Tile::Dark => "Dark. Your feet won't go.",
        Tile::Water => "Deep water. You don't trust it.",
        Tile::Ice => "Ice, a wall of it.",
        _ => "A grate. Only the wind gets through.",
    }
}

/// Break a line at spaces to fit `max` characters.
fn wrap(s: &str, max: usize) -> Vec<&str> {
    let mut out = Vec::new();
    let (mut start, mut last) = (0, 0);
    for (i, ch) in s.char_indices() {
        if ch == ' ' {
            last = i;
        }
        if i - start >= max && last > start {
            out.push(&s[start..last]);
            start = last + 1;
        }
    }
    out.push(&s[start..]);
    out
}

// --------------------------------------------------------------------- game

#[derive(PartialEq)]
enum State {
    Title,
    Play,
    Pause,
    Street,
    End,
}

struct Part {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: i32,
    c: u32,
}

pub struct Game {
    sim: Sim,
    state: State,
    sfx: Sfx,
    cam: (f32, f32),
    fade: f32,
    white: bool,
    parts: Vec<Part>,
    trail: Vec<(f32, f32, i32)>,
    msg: (&'static str, i32),
    toast: i32,
    card: Option<(u8, i32)>,
    echo: (&'static str, i32),
    hint_cd: i32,
    shake: i32,
    died: bool,
    radio: bool,
    has_save: bool,
    hold: i32,
    scroll: f32,
    t: u32,
}

impl Game {
    pub fn new() -> Game {
        let mut buf = [0u8; 16];
        let prog = load(&mut buf).and_then(|n| Progress::from_bytes(&buf[..n]));
        Game {
            sim: Sim::new(prog.unwrap_or_default()),
            state: State::Title,
            sfx: Sfx::default(),
            cam: (0.0, 0.0),
            fade: 0.0,
            white: false,
            parts: Vec::new(),
            trail: Vec::new(),
            msg: ("", 0),
            toast: 0,
            card: None,
            echo: ("", 0),
            hint_cd: 0,
            shake: 0,
            died: false,
            radio: false,
            has_save: prog.is_some(),
            hold: 0,
            scroll: 0.0,
            t: 0,
        }
    }

    fn store(&mut self) {
        save(&self.sim.prog.to_bytes());
        self.has_save = true;
    }

    fn say(&mut self, s: &'static str) {
        if self.msg.0 != s || self.msg.1 > s.len() as i32 + 60 {
            self.msg = (s, 0);
        }
    }

    fn burst(&mut self, x: f32, y: f32, n: i32, c: u32, sp: f32) {
        for _ in 0..n {
            let a = rnd() * core::f32::consts::TAU;
            let s = (0.3 + rnd()) * sp;
            self.parts.push(Part { x, y, vx: math::cos(a) * s, vy: math::sin(a) * s, life: 14 + rnd_range(0, 18), c });
        }
    }

    fn cam_target(&self) -> (f32, f32) {
        let (mw, mh) = (self.sim.map.w as f32 * TS, self.sim.map.h as f32 * TS);
        let axis = |p: f32, m: f32, s: f32| if m <= s { (m - s) / 2.0 } else { (p - s / 2.0).clamp(0.0, m - s) };
        (axis(self.sim.p.x, mw, W as f32), axis(self.sim.p.y - 6.0, mh, H as f32))
    }

    pub fn update(&mut self) {
        self.t += 1;
        let day = self.sim.morning() || matches!(self.state, State::Street | State::End);
        let place = if self.state == State::Title { APT } else { self.sim.area };
        self.sfx.update(place, day);
        match self.state {
            State::Title => {
                if btnp(BTN_A) || btnp(START) {
                    self.state = State::Play;
                    self.cam = self.cam_target();
                    self.fade = 1.0;
                    self.toast = 0;
                    self.sfx.play(sfx::KEEPSAKE);
                    if self.sim.prog.ended {
                        self.say("Morning. The door is just a door. The bed is still there, if you left anything behind.");
                    } else if self.sim.prog.abil == 0 {
                        self.say("Late. The door stays shut. Arrows walk, Z looks at things. Bed, then.");
                    }
                }
                self.hold = if btn(BTN_B) && self.has_save { self.hold + 1 } else { 0 };
                if self.hold > 100 {
                    self.hold = 0;
                    self.sim = Sim::new(Progress::default());
                    self.store();
                    self.has_save = false;
                    self.sfx.play(sfx::FALL);
                }
            }
            State::Play => self.play(),
            State::Pause => {
                if btnp(START) || btnp(BTN_A) {
                    self.state = State::Play;
                } else if btnp(BTN_B) && self.sim.area != APT {
                    self.sim.wake();
                    self.state = State::Play;
                }
            }
            State::Street => {
                self.fade = (self.fade - 0.02).max(0.0);
                self.scroll += if btn(RIGHT) { 1.6 } else { 0.7 };
                if self.scroll > 2260.0 {
                    self.state = State::End;
                    self.fade = 1.0;
                    self.sfx.play(sfx::MORNING);
                }
            }
            State::End => {
                self.fade = (self.fade - 0.01).max(0.0);
                if self.fade == 0.0 && (btnp(BTN_A) || btnp(START)) {
                    self.state = State::Title;
                }
            }
        }
    }

    fn play(&mut self) {
        if btnp(START) && self.sim.pending.is_none() {
            self.state = State::Pause;
            self.sfx.play(sfx::BLIP);
            return;
        }
        if self.sim.pending.is_some() {
            self.fade += 1.0 / 26.0;
            if self.fade >= 1.0 {
                self.fade = 1.0;
                if let Some(t) = self.sim.travel() {
                    self.arrive(t);
                }
            }
        } else {
            self.fade = (self.fade - 1.0 / 26.0).max(0.0);
            if self.fade == 0.0 {
                self.white = false;
            }
        }

        let mut inp = Input::default();
        if self.card.is_none_or(|c| c.1 > 50) {
            inp.dx = btn(RIGHT) as i32 as f32 - btn(LEFT) as i32 as f32;
            inp.dy = btn(DOWN) as i32 as f32 - btn(UP) as i32 as f32;
            inp.act = btnp(BTN_A);
            inp.dash = btnp(BTN_B);
            inp.shoot = btnp(BTN_X);
            inp.hush = btnp(BTN_Y);
        }
        if let Some((a, t)) = self.card {
            self.card = (t < 420 && !(t > 50 && btnp(BTN_A))).then_some((a, t + 1));
            if self.card.is_some() {
                inp.act = false;
            }
        }
        #[cfg(feature = "debug")]
        self.debug();
        self.sim.update(inp);
        let events = self.sim.events.clone();
        for e in events {
            self.on(e);
        }

        let (px, py) = (self.sim.p.x, self.sim.p.y);
        if self.sim.p.dash > 0 || self.sim.p.hush > 0 {
            self.trail.push((px, py, 12));
        }
        self.trail.retain_mut(|t| {
            t.2 -= 1;
            t.2 > 0
        });
        for p in &mut self.parts {
            p.x += p.vx;
            p.y += p.vy;
            p.vx *= 0.94;
            p.vy *= 0.94;
            p.life -= 1;
        }
        self.parts.retain(|p| p.life > 0);

        let tgt = self.cam_target();
        self.cam.0 += (tgt.0 - self.cam.0) * 0.14;
        self.cam.1 += (tgt.1 - self.cam.1) * 0.14;
        self.shake = (self.shake - 1).max(0);
        self.hint_cd = (self.hint_cd - 1).max(0);
        self.toast = (self.toast - 1).max(0);
        if !self.msg.0.is_empty() {
            self.msg.1 += 1;
            if self.msg.1 % 3 == 1 && self.msg.1 < self.msg.0.len() as i32 {
                self.sfx.play(sfx::BLIP);
            }
            if self.msg.1 > self.msg.0.len() as i32 + 170 {
                self.msg = ("", 0);
            }
        }
        // Echoes speak when you stand by them.
        let near = self.sim.things.iter().find_map(|t| match t.kind {
            Kind::Echo(i) if (t.x - px).hypot(t.y - py) < 30.0 => Some(ECHOES[self.sim.area.min(6)][i as usize % 2]),
            _ => None,
        });
        match near {
            Some(s) => self.echo = (s, (self.echo.1 + 6).min(255)),
            None => self.echo.1 = (self.echo.1 - 6).max(0),
        }
    }

    /// G: nothing hurts. T: stand by the shrine, or the door in the hall.
    /// N: the next dream round. H: the hall. L: everything in hand.
    #[cfg(feature = "debug")]
    fn debug(&mut self) {
        let s = &mut self.sim;
        if keyp(b'G' as u32) {
            s.god = !s.god;
        }
        if keyp(b'L' as u32) {
            s.prog.abil = ALL;
            s.prog.visited = 0x7e;
        }
        if keyp(b'T' as u32) {
            let at = s.things.iter().find(|t| matches!(t.kind, Kind::Shrine(_))).map(|t| (t.x, t.y + 40.0));
            (s.p.x, s.p.y) = at.unwrap_or((8.0 * TS, 11.0 * TS));
        }
        if keyp(b'N' as u32) {
            s.pending = Some(Travel::Area { to: s.area % 6 + 1, from: HUB });
        }
        if keyp(b'H' as u32) {
            s.pending = Some(Travel::Hall);
        }
    }

    fn arrive(&mut self, t: Travel) {
        self.cam = self.cam_target();
        self.parts.clear();
        self.trail.clear();
        self.msg = ("", 0);
        self.echo.1 = 0;
        self.toast = 170;
        self.store();
        match t {
            Travel::Wake => {
                self.sfx.play(sfx::WAKE);
                let n = self.sim.prog.abil.count_ones();
                if self.died {
                    self.say("You wake with your heart going. The ceiling. 4:04.");
                } else if n == 6 {
                    self.say("Awake. Everything you went for is here. The door.");
                }
                self.died = false;
            }
            Travel::Morning => {
                self.white = true;
                self.sfx.play(sfx::MORNING);
                self.say("Light. Actual light. You have been asleep a long time.");
            }
            Travel::Hall => {
                self.sfx.play(sfx::PORTAL);
                self.say("The hall is longer than the building. All of it is here.");
            }
            Travel::Street => {
                self.state = State::Street;
                self.scroll = 0.0;
                self.white = true;
            }
            Travel::Sleep => self.sfx.play(sfx::PORTAL),
            Travel::Area { .. } => self.sfx.play(sfx::PORTAL),
        }
    }

    fn on(&mut self, e: Event) {
        let acc = theme(self.sim.area, false).accent;
        match e {
            Event::Swing => self.sfx.play(sfx::SWING),
            Event::Cut(x, y) => {
                self.sfx.play(sfx::CUT);
                self.burst(x, y, 7, hx(0x3c6a34), 1.6);
            }
            Event::Dash => self.sfx.play(sfx::DASH),
            Event::Fall => {
                self.sfx.play(sfx::FALL);
                self.say("You fall, and are standing where you were.");
            }
            Event::Shoot => self.sfx.play(sfx::SHOOT),
            Event::Melt(x, y) => {
                self.sfx.play(sfx::MELT);
                self.burst(x, y, 6, hx(0xc8e8ff), 1.2);
            }
            Event::HushOn => self.sfx.play(sfx::HUSH_ON),
            Event::HushOff => self.sfx.play(sfx::HUSH_OFF),
            Event::Hurt => {
                self.sfx.play(sfx::HURT);
                self.shake = 10;
            }
            Event::FoeHit(x, y) => {
                self.sfx.play(sfx::HIT);
                self.burst(x, y, 5, PAPER, 1.8);
            }
            Event::FoeDie(x, y, kind) => {
                self.sfx.play(sfx::DIE);
                let big = matches!(kind, FoeKind::Guardian | FoeKind::Door);
                self.burst(x, y, if big { 60 } else { 12 }, acc, if big { 4.0 } else { 2.0 });
                if kind == FoeKind::Guardian {
                    self.shake = 14;
                    self.say("It comes apart like a held breath. What it kept is yours to take.");
                }
                if kind == FoeKind::Door {
                    self.shake = 30;
                    self.white = true;
                }
            }
            Event::FoeShot => self.sfx.play(sfx::FOE_SHOT),
            Event::Windup => self.sfx.play(sfx::WINDUP),
            Event::Ability(a) => {
                self.sfx.play(sfx::ABILITY);
                self.card = Some((a, 0));
                let (x, y) = (self.sim.p.x, self.sim.p.y);
                self.burst(x, y, 40, acc, 3.0);
                self.store();
            }
            Event::Keepsake => {
                self.sfx.play(sfx::KEEPSAKE);
                self.say("A keepsake. Something small you had forgotten you owned. One more heart.");
                self.store();
            }
            Event::Heal => self.sfx.play(sfx::HEAL),
            Event::Blocked(t) => {
                if self.hint_cd == 0 && self.msg.0.is_empty() {
                    self.say(blocked_text(t));
                }
                self.hint_cd = 90;
            }
            Event::Sealed => {
                self.sfx.play(sfx::SEALED);
                self.say("A door you haven't dreamt yet. You'll have to come at it from the other side.");
            }
            Event::Died => self.died = true,
            Event::Use(kind) => self.used(kind),
        }
    }

    fn used(&mut self, kind: Kind) {
        let n = self.sim.prog.abil.count_ones() as usize;
        let day = self.sim.prog.ended;
        let s = match kind {
            Kind::Door if day => "It's just a door.",
            Kind::Door => DOOR[n],
            Kind::Window if day => "The street, and people on it. A tram goes by, on time.",
            Kind::Window => WINDOW[n],
            Kind::Plant if day => "It wants water. So do you.",
            Kind::Plant => PLANT[n],
            Kind::Clock if day => "7:12. And now 7:13.",
            Kind::Clock => "4:04. It has been 4:04 for a while.",
            Kind::Radio => {
                self.radio = !self.radio;
                match (self.radio, day) {
                    (false, _) => "Off.",
                    (true, true) => "The weather. It's going to be fine.",
                    (true, false) => "Static. Under the static, someone reading out a list of names.",
                }
            }
            Kind::Desk => {
                // The newest entry.
                let last = (0..6).rev().find(|a| self.sim.has(1 << a)).map_or(0, |a| a + 1);
                if day { "The log. The last page is today's, and blank. You could write: went out." } else { LOG[last] }
            }
            _ => return,
        };
        self.say(s);
    }

    // ------------------------------------------------------------- drawing

    pub fn draw(&mut self) {
        match self.state {
            State::Title => self.draw_title(),
            State::Street => self.draw_street(),
            State::End => self.draw_end(),
            _ => {
                self.draw_world();
                self.draw_hud();
                if self.state == State::Pause {
                    self.draw_pause();
                }
            }
        }
        if self.fade > 0.0 {
            let c = if self.white { hx(0xfff8e8) } else { BLACK };
            rectfill(0, 0, W, H, al(c, (self.fade * 255.0) as i32));
        }
    }

    fn draw_world(&mut self) {
        let s = &self.sim;
        let day = s.morning();
        let th = theme(s.area, day);
        let t = self.t as i32;
        let (sx, sy) = if self.shake > 0 { (rnd_range(-2, 3), rnd_range(-2, 3)) } else { (0, 0) };
        let (cx, cy) = (self.cam.0.round() as i32 + sx, self.cam.1.round() as i32 + sy);
        gradient(0, 0, W, H, th.bg0, th.bg1, true);
        // Far lights in the dark around the place.
        for i in 0..40 {
            let h = hash(i, s.area as i32 + 90);
            let x = ((h % 400) as i32 - cx / 4).rem_euclid(W + 40) - 20;
            let y = (((h >> 10) % 240) as i32 - cy / 4).rem_euclid(H + 40) - 20;
            let tw = math::sin(t as f32 * 0.02 + i as f32) * 30.0;
            pset(x, y, al(th.accent, 50 + tw as i32));
        }

        camera(cx, cy);
        let (tx0, ty0) = (cx.div_euclid(16), cy.div_euclid(16));
        for ty in ty0..=ty0 + 12 {
            for tx in tx0..=tx0 + 20 {
                self.draw_tile(&th, tx, ty);
            }
        }
        for th_ in &s.things {
            self.draw_thing(&th, th_);
        }
        for m in &s.motes {
            let bob = math::sin(t as f32 * 0.1 + m.0) * 2.0;
            if m.2 > 90 || t % 6 < 3 {
                circfill(m.0 as i32, (m.1 + bob) as i32 - 4, 2, hx(0xff8090));
                pset(m.0 as i32 - 1, (m.1 + bob) as i32 - 5, PAPER);
            }
        }
        for f in &s.foes {
            self.draw_foe(&th, f);
        }
        for &(x, y, life) in &self.trail {
            let c = if s.p.hush > 0 { PAPER } else { hx(0xc8a040) };
            rectfill(x as i32 - 3, y as i32 - 14, 6, 13, al(c, life * 9));
        }
        self.draw_player();
        blend(Blend::Add);
        for sh in &s.shots {
            let c = if sh.mine { hx(0xff8a30) } else { th.accent };
            circfill(sh.x as i32, sh.y as i32, 5, al(c, 50));
            circfill(sh.x as i32, sh.y as i32, 2, al(c, 255));
        }
        for p in &self.parts {
            pset(p.x as i32, p.y as i32, al(p.c, p.life * 14));
        }
        blend(Blend::Alpha);

        // The dark. Lights eat into it.
        if th.gloom > 0 || s.over(Tile::Dark) || s.area == HALL || s.area == 3 || s.area == 2 || s.area == 4 {
            let lamp = if s.has(LAMP) { 88.0 } else { 46.0 };
            let mut lights = vec![(s.p.x, s.p.y - 6.0, lamp)];
            for th_ in &s.things {
                let r = match th_.kind {
                    Kind::Echo(_) => 22.0,
                    Kind::Window => 60.0,
                    Kind::Desk => 30.0,
                    Kind::Radio if self.radio => 20.0,
                    Kind::Radio | Kind::Bed | Kind::Clock | Kind::Plant | Kind::Door => 0.0,
                    _ => 44.0,
                };
                if r > 0.0 {
                    lights.push((th_.x, th_.y, r));
                }
            }
            lights.extend(s.shots.iter().map(|sh| (sh.x, sh.y, if sh.mine { 40.0 } else { 18.0 })));
            for by in 0..=24 {
                for bx in 0..=40 {
                    let (x, y) = (tx0 * 16 + bx * 8, ty0 * 16 + by * 8);
                    let tile = s.map.get(x.div_euclid(16), y.div_euclid(16));
                    let base = match tile {
                        Tile::Void => 0,
                        Tile::Dark => 250,
                        _ => th.gloom,
                    };
                    if base == 0 {
                        continue;
                    }
                    let (mx, my) = (x as f32 + 4.0, y as f32 + 4.0);
                    let mut lit = 0.0f32;
                    for &(lx, ly, r) in &lights {
                        let d = (mx - lx).hypot(my - ly);
                        lit = lit.max(1.0 - (d - r * 0.35) / (r * 0.65));
                    }
                    let a = (base as f32 * (1.0 - lit.clamp(0.0, 1.0))) as i32;
                    if a > 0 {
                        rectfill(x, y, 8, 8, al(BLACK, a));
                    }
                }
            }
        }
        if s.has(LAMP) && s.area != APT && s.p.hush == 0 {
            blend(Blend::Add);
            let flick = (math::sin(t as f32 * 0.3) * 2.0) as i32;
            for (r, a) in [(44, 3), (34, 4), (25, 5), (17, 7), (10, 9)] {
                circfill(s.p.x as i32, s.p.y as i32 - 6, r + flick, al(hx(0xffc870), a));
            }
            blend(Blend::Alpha);
        }
        camera(0, 0);

        // Weather.
        let (vx, vy, c, streak) = match s.area {
            1 => (0.3, 0.15, hx(0xf0b0c0), false),
            2 => (-0.5, 3.0, hx(0x8090c0), true),
            4 => (0.0, -0.25, hx(0xc0fff8), false),
            5 => (0.12, -0.5, hx(0xff8030), false),
            6 => (-0.3, 0.6, hx(0xffffff), false),
            _ => (0.05, -0.06, th.accent, false),
        };
        for i in 0..36 {
            let h = hash(i, 7);
            let k = 0.5 + (h & 255) as f32 / 255.0;
            let sway = math::sin(t as f32 * 0.02 + i as f32) * 4.0;
            let x = ((h >> 8) % 320) as f32 + t as f32 * vx * k + sway - cx as f32 * 0.6;
            let y = ((h >> 18) % 180) as f32 + t as f32 * vy * k - cy as f32 * 0.6;
            let (x, y) = ((x as i32).rem_euclid(W), (y as i32).rem_euclid(H));
            if streak {
                line(x, y, x - 1, y + 4, al(c, 70));
            } else {
                pset(x, y, al(c, if day { 90 } else { 130 }));
            }
        }
        if !day {
            gradient(0, 0, 50, H, al(BLACK, 150), al(BLACK, 0), false);
            gradient(W - 50, 0, 50, H, al(BLACK, 0), al(BLACK, 150), false);
            gradient(0, 0, W, 30, al(BLACK, 130), al(BLACK, 0), true);
            gradient(0, H - 30, W, 30, al(BLACK, 0), al(BLACK, 130), true);
        }
    }

    fn floor(&self, th: &Theme, tx: i32, ty: i32) {
        let (x, y) = (tx * 16, ty * 16);
        let h = hash(tx, ty);
        rectfill(x, y, 16, 16, if h & 3 == 0 { th.floor2 } else { th.floor });
        if th.grid {
            rectfill(x, y + 15, 16, 1, al(BLACK, 60));
            rectfill(x + 15, y, 1, 16, al(BLACK, 60));
        }
        if (h >> 4) & 3 == 0 {
            let (dx, dy) = (((h >> 8) & 15) as i32, ((h >> 12) & 15) as i32);
            let c = if (h >> 16) & 1 == 0 { al(th.accent, 40) } else { al(BLACK, 70) };
            rectfill(x + dx.min(13), y + dy.min(14), 2, 1, c);
        }
    }

    fn draw_tile(&self, th: &Theme, tx: i32, ty: i32) {
        let m = &self.sim.map;
        let tile = m.get(tx, ty);
        let (x, y) = (tx * 16, ty * 16);
        let h = hash(tx, ty);
        let t = self.t as f32;
        match tile {
            Tile::Void => {}
            Tile::Floor | Tile::Dark => self.floor(th, tx, ty),
            Tile::Wall => {
                let below = m.get(tx, ty + 1);
                rectfill(x, y, 16, 16, mix(th.wall, th.face, (h & 7) as f32 / 28.0));
                if !matches!(m.get(tx, ty - 1), Tile::Wall | Tile::Void) || m.get(tx, ty - 1) == Tile::Void {
                    rectfill(x, y, 16, 1, mix(th.wall, PAPER, 0.25));
                }
                if !matches!(below, Tile::Wall | Tile::Void) {
                    rectfill(x, y + 7, 16, 9, th.face);
                    rectfill(x, y + 7, 16, 1, mix(th.face, BLACK, 0.4));
                    if h & 1 == 0 {
                        rectfill(x + ((h >> 3) & 7) as i32 + 2, y + 10, 1, 5, mix(th.face, BLACK, 0.3));
                    }
                }
            }
            Tile::Gap => {
                let molten = self.sim.area == 5;
                let base = if molten {
                    mix(hx(0x802008), hx(0xff7a20), 0.5 + 0.5 * math::sin(t * 0.05 + (h & 31) as f32))
                } else {
                    mix(th.bg0, BLACK, 0.5)
                };
                rectfill(x, y, 16, 16, base);
                if m.get(tx, ty - 1) != Tile::Gap {
                    rectfill(x, y, 16, 5, mix(th.face, BLACK, 0.3));
                }
                if self.sim.area == 2 {
                    rectfill(x, y + 9, 16, 1, hx(0x5a6078));
                    rectfill(x, y + 13, 16, 1, hx(0x5a6078));
                    rectfill(x + 4, y + 8, 2, 7, hx(0x2a2420));
                    rectfill(x + 12, y + 8, 2, 7, hx(0x2a2420));
                }
            }
            Tile::Water => {
                let deep = mix(th.accent, th.bg0, 0.72);
                rectfill(x, y, 16, 16, deep);
                for i in 0..2 {
                    let ph = t * 0.03 + ((h >> (i * 5)) & 31) as f32;
                    let wx = (math::sin(ph) * 5.0) as i32 + 6;
                    rectfill(x + wx, y + 3 + i * 8, 4, 1, al(th.accent, 70));
                }
                if !matches!(m.get(tx, ty - 1), Tile::Water) {
                    rectfill(x, y, 16, 2, mix(deep, BLACK, 0.4));
                }
            }
            Tile::Bramble => {
                self.floor(th, tx, ty);
                for i in 0..6 {
                    let k = hash(tx * 7 + i, ty * 3);
                    let (ax, ay) = ((k & 15) as i32, ((k >> 4) & 15) as i32);
                    let (bx, by) = (((k >> 8) & 15) as i32, ((k >> 12) & 15) as i32);
                    line(x + ax, y + ay, x + bx, y + by, if i % 2 == 0 { hx(0x1c3a20) } else { hx(0x2e5a2c) });
                    pset(x + bx, y + by, hx(0x9a4a5a));
                }
            }
            Tile::Ice => {
                rectfill(x, y, 16, 16, hx(0x9ac8e8));
                rectfill(x, y + 11, 16, 5, hx(0x6a98c0));
                line(x + 3, y + 8, x + 8, y + 2, hx(0xe8f8ff));
                pset(x + 11 - (h & 3) as i32, y + 5, hx(0xffffff));
            }
            Tile::Grate => {
                self.floor(th, tx, ty);
                rectfill(x, y, 16, 16, al(BLACK, 120));
                let a = if self.sim.p.hush > 0 { 110 } else { 255 };
                for i in 0..4 {
                    rectfill(x + 1 + i * 4, y, 2, 16, al(hx(0x8a8f9c), a));
                    rectfill(x + 1 + i * 4, y, 1, 16, al(hx(0xc8ccd8), a));
                }
                rectfill(x, y + 7, 16, 2, al(hx(0x6a6f7c), a));
            }
        }
    }

    fn icon(a: u8, x: i32, y: i32, c: u32) {
        match a {
            0 => {
                line(x - 3, y - 4, x + 2, y + 2, c);
                line(x + 3, y - 4, x - 2, y + 2, c);
                circ(x - 3, y + 3, 1, c);
                circ(x + 3, y + 3, 1, c);
            }
            1 => {
                for k in [-3, 1] {
                    line(x + k, y - 3, x + k + 3, y, c);
                    line(x + k + 3, y, x + k, y + 3, c);
                }
            }
            2 => {
                circfill(x, y + 1, 2, c);
                circ(x, y + 1, 4, c);
                rectfill(x - 1, y - 5, 3, 1, c);
            }
            3 => {
                for k in [-3, 0, 3] {
                    line(x - 4, y + k, x - 1, y + k - 1, c);
                    line(x - 1, y + k - 1, x + 4, y + k, c);
                }
            }
            4 => {
                trifill(x - 3, y + 3, x + 3, y + 3, x, y - 5, c);
                circfill(x, y + 2, 2, c);
            }
            _ => {
                circ(x, y, 4, c);
                circ(x + 1, y, 2, c);
                pset(x - 4, y + 4, c);
            }
        }
    }

    fn draw_thing(&self, th: &Theme, thing: &Thing) {
        let s = &self.sim;
        let (x, y) = (thing.x as i32, thing.y as i32);
        let t = self.t as f32;
        let n = s.prog.abil.count_ones() as i32;
        let day = s.morning();
        let pulse = math::sin(t * 0.06 + thing.x) * 0.5 + 0.5;
        let near = (thing.x - s.p.x).hypot(thing.y - s.p.y) < 44.0;
        match thing.kind {
            Kind::Portal(to) => {
                let sealed = s.area == HUB && to != 1 && s.prog.visited & (1 << to) == 0;
                let c = door_colour(to);
                rectfill(x - 7, y - 20, 14, 22, hx(0x14101c));
                if sealed {
                    for i in 0..3 {
                        rectfill(x - 8, y - 17 + i * 7, 16, 3, hx(0x3a3028));
                    }
                } else {
                    rectfill(x - 5, y - 18, 10, 20, mix(c, BLACK, 0.55 - pulse * 0.25));
                    rectfill(x - 2, y - 18, 4, 20, al(c, 90 + (pulse * 90.0) as i32));
                    blend(Blend::Add);
                    circfill(x, y - 8, 16, al(c, 16 + (pulse * 12.0) as i32));
                    ellipsefill(x, y + 3, 9, 3, al(c, 50));
                    blend(Blend::Alpha);
                }
                rect(x - 7, y - 20, 14, 22, mix(th.wall, PAPER, 0.3));
                if near && !sealed {
                    font(FONT_MICRO, 1);
                    text_centered(NAMES[to], x + 1, y - 28, al(c, 220));
                }
            }
            Kind::Shrine(a) => {
                ellipsefill(x, y + 2, 9, 4, mix(th.face, BLACK, 0.3));
                rectfill(x - 5, y - 4, 10, 6, mix(th.wall, PAPER, 0.2));
                if !s.has(1 << a) {
                    let held = s.guardian().is_some();
                    let bob = (math::sin(t * 0.07) * 2.0) as i32;
                    let c = if held { mix(th.accent, BLACK, 0.6) } else { th.accent };
                    if !held {
                        blend(Blend::Add);
                        circfill(x, y - 14 + bob, 12, al(c, 22 + (pulse * 20.0) as i32));
                        blend(Blend::Alpha);
                    }
                    Self::icon(a, x, y - 14 + bob, c);
                }
            }
            Kind::Keepsake(_) => {
                let bob = (math::sin(t * 0.08) * 2.0) as i32;
                blend(Blend::Add);
                circfill(x, y - 6 + bob, 8, al(hx(0xff90a0), 30));
                blend(Blend::Alpha);
                let w = (math::sin(t * 0.05) * 3.0) as i32;
                trifill(x - w.abs() - 1, y - 6 + bob, x + w.abs() + 1, y - 6 + bob, x, y - 11 + bob, hx(0xffd0d8));
                trifill(x - w.abs() - 1, y - 6 + bob, x + w.abs() + 1, y - 6 + bob, x, y - 1 + bob, hx(0xff8090));
            }
            Kind::Echo(_) => {
                let a = 90 + (pulse * 120.0) as i32;
                let bob = (math::sin(t * 0.04 + thing.y) * 3.0) as i32;
                rectfill(x - 2, y - 8 + bob, 5, 1, al(PAPER, a));
                rectfill(x, y - 10 + bob, 1, 5, al(PAPER, a));
            }
            Kind::Landing => {
                rectfill(x - 8, y - 12, 16, 24, al(PAPER, 26 + (pulse * 22.0) as i32));
                rect(x - 8, y - 12, 16, 24, al(PAPER, 110));
                rectfill(x - 6, y - 10, 12, 5, al(PAPER, 90));
                if near {
                    font(FONT_MICRO, 1);
                    text_centered("Z: WAKE", x + 1, y - 22, al(PAPER, 200));
                }
            }
            Kind::Bed => {
                rectfill(x - 15, y - 15, 30, 31, hx(0x3a2a20));
                rectfill(x - 13, y - 6, 26, 20, if day { hx(0x7088b0) } else { hx(0x38446a) });
                rectfill(x - 13, y - 6, 26, 2, if day { hx(0x90a8d0) } else { hx(0x4a5680) });
                rectfill(x - 11, y - 13, 22, 6, if day { PAPER } else { hx(0x9a98a8) });
            }
            Kind::Desk => {
                rectfill(x - 15, y - 7, 30, 13, hx(0x5a4030));
                rectfill(x - 15, y + 6, 30, 3, hx(0x3a2a20));
                rectfill(x - 7, y - 5, 6, 8, PAPER);
                rectfill(x - 1, y - 5, 6, 8, hx(0xd8d0c0));
                rectfill(x + 9, y - 6, 3, 3, hx(0xffd080));
                if !day {
                    blend(Blend::Add);
                    circfill(x + 10, y - 4, 16, al(hx(0xffc060), 18));
                    blend(Blend::Alpha);
                }
            }
            Kind::Door => {
                rectfill(x - 7, y - 16, 14, 24, hx(0x241a18));
                rectfill(x - 6, y - 15, 12, 23, if day { hx(0x9a6a40) } else { hx(0x5a4034) });
                rectfill(x - 4, y - 12, 8, 7, al(BLACK, 40));
                rectfill(x - 4, y - 2, 8, 7, al(BLACK, 40));
                rectfill(x + 3, y - 3, 2, 2, hx(0xd8c070));
                if !day {
                    // What still holds it shut.
                    for i in 0..(6 - n + 1) / 2 {
                        rectfill(x - 5, y - 13 + i * 6, 3, 3, hx(0xb0b4c0));
                    }
                    if n == 0 {
                        line(x - 6, y - 6, x + 5, y - 9, hx(0xb0b4c0));
                    }
                    if n == 6 {
                        rectfill(x - 6, y + 8, 12, 1, al(hx(0xfff0c0), 120 + (pulse * 120.0) as i32));
                    }
                } else {
                    rectfill(x - 6, y + 8, 12, 1, hx(0xfff8e0));
                }
            }
            Kind::Window => {
                rectfill(x - 15, y - 12, 30, 18, hx(0x241a18));
                if day {
                    gradient(x - 13, y - 10, 26, 14, hx(0x9fc8f0), hx(0xf8e0b8), true);
                    blend(Blend::Add);
                    trifill(x - 13, y + 6, x + 13, y + 6, x + 40, y + 70, al(hx(0xfff0c0), 26));
                    trifill(x - 13, y + 6, x - 4, y + 70, x + 40, y + 70, al(hx(0xfff0c0), 26));
                    blend(Blend::Alpha);
                } else {
                    gradient(x - 13, y - 10, 26, 14, hx(0x0c1030), hx(0x2a2850), true);
                    circfill(x + 6, y - 5, 2, hx(0xd8dcf0));
                    for i in 0..n {
                        pset(x - 11 + i * 4, y + 1 - (i % 2), door_colour(i as usize + 1));
                    }
                }
                rectfill(x - 1, y - 10, 1, 14, hx(0x241a18));
            }
            Kind::Clock => {
                circfill(x, y - 2, 5, PAPER);
                circ(x, y - 2, 5, hx(0x241a18));
                if day {
                    let a = t * 0.002;
                    line(x, y - 2, x + (math::sin(a) * 4.0) as i32, y - 2 - (math::cos(a) * 4.0) as i32, BLACK);
                    line(x, y - 2, x - 2, y - 1, BLACK);
                } else {
                    line(x, y - 2, x + 1, y - 6, BLACK);
                    line(x, y - 2, x + 2, y, BLACK);
                }
            }
            Kind::Radio => {
                rectfill(x - 6, y - 4, 12, 9, hx(0x6a5040));
                rectfill(x - 4, y - 2, 5, 5, hx(0x2a2420));
                line(x + 4, y - 4, x + 7, y - 11, hx(0x9a9aa8));
                let on = self.radio && (self.t / 20) % 2 == 0;
                pset(x + 3, y, if on { hx(0xff5040) } else { hx(0x4a2020) });
            }
            Kind::Plant => {
                rectfill(x - 4, y - 1, 8, 7, hx(0xa05a38));
                rectfill(x - 5, y - 2, 10, 2, hx(0xb86a44));
                let g = hx(0x5aa050);
                if n > 0 {
                    rectfill(x, y - 2 - n * 2, 1, n * 2, g);
                }
                for i in 0..(n - 1).max(0) {
                    let side = if i % 2 == 0 { -3 } else { 1 };
                    rectfill(x + side, y - 5 - i * 2, 3, 1, g);
                }
                if n >= 5 {
                    circfill(x, y - 3 - n * 2, if n == 6 { 2 } else { 1 }, if n == 6 { hx(0xffe070) } else { g });
                }
            }
        }
    }

    fn draw_foe(&self, th: &Theme, f: &Foe) {
        let (x, y) = (f.x as i32, f.y as i32);
        let t = self.t as f32;
        let s = &self.sim;
        let body = if f.hit > 0 { PAPER } else { mix(th.bg0, hx(0x181020), 0.5) };
        let (dx, dy) = (s.p.x - f.x, s.p.y - f.y);
        let d = dx.hypot(dy).max(1.0);
        let (ex, ey) = ((dx / d * 2.0) as i32, (dy / d * 2.0) as i32);
        ellipsefill(x, y + f.r as i32, f.r as i32, 2, al(BLACK, 80));
        match f.kind {
            FoeKind::Moth => {
                let w = (math::sin(t * 0.5 + f.x) * 3.0) as i32 + 4;
                let c = if f.hit > 0 { PAPER } else { mix(th.accent, hx(0x808090), 0.6) };
                trifill(x, y - 5, x - w, y - 9, x - w, y - 2, c);
                trifill(x, y - 5, x + w, y - 9, x + w, y - 2, c);
                rectfill(x, y - 8, 1, 6, hx(0x181020));
            }
            FoeKind::Lunger => {
                let (jx, jy) = if f.state == 1 { (rnd_range(-1, 2), rnd_range(-1, 2)) } else { (0, 0) };
                if f.state == 1 && (self.t / 3) % 2 == 0 {
                    line(x, y - 4, x + (f.vx * 14.0) as i32, y - 4 + (f.vy * 14.0) as i32, al(hx(0xff4040), 160));
                }
                circfill(x + jx, y - 4 + jy, 6, body);
                trifill(x - 6 + jx, y - 6, x - 3, y - 12, x - 1, y - 8, body);
                trifill(x + 6 + jx, y - 6, x + 3, y - 12, x + 1, y - 8, body);
                pset(x + ex + jx, y - 4 + ey + jy, if f.state == 1 { hx(0xff4040) } else { th.accent });
            }
            FoeKind::Spitter => {
                let charge = ((f.t - 80) as f32 / 30.0).clamp(0.0, 1.0);
                rectfill(x - 1, y - 6, 3, 10, body);
                rectfill(x - 4, y + 2, 9, 3, body);
                circfill(x, y - 9, 4 + (charge * 2.0) as i32, body);
                circfill(x + ex / 2, y - 9 + ey / 2, 1 + (charge * 2.0) as i32, mix(th.accent, PAPER, charge));
            }
            FoeKind::Guardian => {
                let wind = f.state == 1;
                let petals = s.area as i32 + 2;
                for i in 0..petals {
                    let a = t * 0.03 + i as f32 * core::f32::consts::TAU / petals as f32;
                    let r = if wind { 9.0 + (f.t as f32) * 0.3 } else { 15.0 };
                    circfill(x + (math::cos(a) * r) as i32, y - 8 + (math::sin(a) * r) as i32, 3, mix(th.accent, body, 0.5));
                }
                circfill(x, y - 8, 11, body);
                circ(x, y - 8, 11, if wind && (self.t / 3) % 2 == 0 { hx(0xff4040) } else { th.accent });
                circfill(x + ex, y - 8 + ey, 4, PAPER);
                circfill(x + ex * 2, y - 8 + ey * 2, 2, BLACK);
            }
            FoeKind::Door => {
                let wind = f.state == 1;
                let c = if f.hit > 0 { PAPER } else { hx(0x4a3028) };
                blend(Blend::Add);
                circfill(x, y - 10, 40, al(hx(0xfff0c0), 10 + if wind { 14 } else { 0 }));
                blend(Blend::Alpha);
                rectfill(x - 16, y - 40, 32, 52, hx(0x181014));
                rectfill(x - 14, y - 38, 28, 50, c);
                rectfill(x - 10, y - 34, 20, 18, al(BLACK, 50));
                rectfill(x - 10, y - 12, 20, 20, al(BLACK, 50));
                // Its locks go as it weakens.
                for i in 0..(f.hp * 6 / f.max.max(1) + 1).min(6) {
                    rectfill(x - 12 + (i % 2) * 20, y - 32 + (i / 2) * 14, 4, 4, hx(0xb0b4c0));
                }
                circfill(x, y - 14, 4, BLACK);
                circfill(x + ex / 2, y - 14 + ey / 2, 2, if wind { hx(0xff4040) } else { hx(0xfff0c0) });
                rectfill(x - 14, y + 12, 28, 1, al(hx(0xfff0c0), 160 + (math::sin(t * 0.1) * 80.0) as i32));
            }
        }
    }

    /// The tenant: cardigan, pyjamas, bare feet.
    fn person(x: i32, y: i32, fx: f32, fy: f32, walk: f32, wet: bool) {
        let step = ((walk / 6.0) as i32) % 2;
        let side = fx.abs() > fy.abs();
        if wet {
            ellipse(x, y - 4, 7, 3, al(PAPER, 120));
        } else {
            ellipsefill(x, y, 5, 2, al(BLACK, 90));
            rectfill(x - 3, y - 4 + step, 2, 4 - step, hx(0x8088a0));
            rectfill(x + 1, y - 3 - step, 2, 3 + step, hx(0x8088a0));
        }
        rectfill(x - 4, y - 11, 8, 7, hx(0xc8a040));
        rectfill(x - 4, y - 6, 8, 2, hx(0xa88030));
        if side {
            let k = if fx > 0.0 { 1 } else { -3 };
            rectfill(x + k, y - 10, 2, 5, hx(0xa88030));
        } else {
            rectfill(x - 5, y - 10, 1, 5, hx(0xa88030));
            rectfill(x + 4, y - 10, 1, 5, hx(0xa88030));
        }
        rectfill(x - 3, y - 17, 6, 6, hx(0xe8c8a8));
        let hair = hx(0x2a2030);
        rectfill(x - 4, y - 18, 8, 3, hair);
        if fy < -0.5 {
            rectfill(x - 4, y - 18, 8, 6, hair);
        } else if side {
            let k = if fx > 0.0 { -4 } else { 2 };
            rectfill(x + k, y - 18, 2, 6, hair);
            pset(x + if fx > 0.0 { 1 } else { -2 }, y - 14, BLACK);
        } else {
            pset(x - 2, y - 14, BLACK);
            pset(x + 1, y - 14, BLACK);
        }
    }

    fn draw_player(&self) {
        let p = &self.sim.p;
        let (x, y) = (p.x as i32, p.y as i32 + 4);
        let t = self.t as f32;
        if p.hush > 0 {
            // Not a person just now: a turn of the wind.
            let fading = p.hush < 25 && (self.t / 3) % 2 == 0;
            for i in 0..12 {
                let a = t * 0.2 + i as f32 * 0.52;
                let r = 3.0 + (i % 4) as f32 * 2.0;
                let (px, py) = (x + (math::cos(a) * r) as i32, y - 9 + (math::sin(a) * r * 0.8) as i32 - (i % 3));
                pset(px, py, al(PAPER, if fading { 90 } else { 220 }));
            }
            return;
        }
        if p.inv > 0 && (p.inv / 3) % 2 == 0 {
            return;
        }
        let wet = self.sim.over(Tile::Water);
        if wet {
            clip(0, 0, W, y - 4 - self.cam.1.round() as i32);
        }
        Self::person(x, y, p.fx, p.fy, p.walk, wet);
        noclip();
        if wet {
            ellipse(x, y - 4, 7, 3, al(PAPER, 120));
        }
        if p.swing > 0 {
            // The shears go through an arc in front.
            let base = p.fy.atan2(p.fx);
            let k = 1.0 - p.swing as f32 / 16.0;
            for i in 0..4 {
                let a = base - 1.2 + 2.4 * (k - i as f32 * 0.06).clamp(0.0, 1.0);
                let (c, s) = (math::cos(a), math::sin(a));
                let (cx, cy) = (p.x, p.y - 4.0);
                line(
                    (cx + c * 7.0) as i32,
                    (cy + s * 7.0) as i32,
                    (cx + c * 21.0) as i32,
                    (cy + s * 21.0) as i32,
                    al(PAPER, 255 - i * 60),
                );
            }
        }
    }

    fn draw_hud(&self) {
        let s = &self.sim;
        font(FONT_MICRO, 1);
        if s.area != APT {
            for i in 0..s.max_hp() {
                let (x, y) = (8 + i * 9, 7);
                let c = if i < s.p.hp { hx(0xff7088) } else { hx(0x3a2a38) };
                circfill(x, y, 2, c);
                circfill(x + 3, y, 2, c);
                trifill(x - 2, y + 1, x + 5, y + 1, x + 1, y + 5, c);
            }
            let keys = ["Z", "X", "", "", "A", "S"];
            for a in 0..6u8 {
                if !s.has(1 << a) {
                    continue;
                }
                let x = W - 70 + a as i32 * 12;
                let ready = match a {
                    1 => s.p.dash_cd == 0,
                    4 => s.p.shoot_cd == 0,
                    5 => s.p.hush_cd == 0 || s.p.hush > 0,
                    _ => true,
                };
                Self::icon(a, x, 9, if ready { PAPER } else { hx(0x606070) });
                text_centered(keys[a as usize], x + 1, 17, hx(0x8a8898));
            }
            if let Some(g) = s.guardian().filter(|g| (g.x - s.p.x).hypot(g.y - s.p.y) < 190.0) {
                let w = 120 * g.hp.max(0) / g.max.max(1);
                rectfill(W / 2 - 61, H - 13, 122, 5, al(BLACK, 200));
                rectfill(W / 2 - 60, H - 12, w, 3, hx(0xff7088));
                text_centered(GUARDIANS[s.area], W / 2, H - 21, PAPER);
            }
        }
        if self.toast > 0 {
            let a = (self.toast * 4).min(255).min((170 - self.toast) * 8);
            font(FONT_8X8, 1);
            let name = if s.morning() { "MORNING" } else { NAMES[s.area] };
            text_centered(name, W / 2 + 1, 27, al(BLACK, a));
            text_centered(name, W / 2, 26, al(PAPER, a));
            let w = text_width(name);
            rectfill(W / 2 - w / 2, 37, w, 1, al(PAPER, a / 2));
        }
        font(FONT_8X8, 1);
        if self.echo.1 > 0 && self.msg.0.is_empty() {
            for (i, l) in wrap(self.echo.0, 36).iter().enumerate() {
                text_centered(l, W / 2 + 1, H - 39 + i as i32 * 10, al(BLACK, self.echo.1));
                text_centered(l, W / 2, H - 40 + i as i32 * 10, al(PAPER, self.echo.1 * 4 / 5));
            }
        }
        if !self.msg.0.is_empty() {
            let lines = wrap(self.msg.0, 36);
            let h = lines.len() as i32 * 10 + 8;
            let y = H - h - 6;
            rrectfill(10, y, W - 20, h, 3, al(BLACK, 215));
            rrect(10, y, W - 20, h, 3, al(PAPER, 70));
            let mut left = self.msg.1.max(0) as usize;
            for (i, l) in lines.iter().enumerate() {
                let n = left.min(l.len());
                text(&l[..n], 16, y + 5 + i as i32 * 10, PAPER);
                left -= n;
            }
        }
        if let Some((a, t)) = self.card {
            let k = (t as f32 / 20.0).min(1.0).min((420 - t) as f32 / 20.0);
            let a8 = (k * 255.0) as i32;
            rectfill(0, 52, W, 76, al(BLACK, a8 * 4 / 5));
            rectfill(0, 52, W, 1, al(PAPER, a8 / 2));
            rectfill(0, 127, W, 1, al(PAPER, a8 / 2));
            font(FONT_8X8, 2);
            text_centered(ABILITIES[a as usize], W / 2, 60, al(PAPER, a8));
            font(FONT_8X8, 1);
            text_centered(ABILITY_HELP[a as usize], W / 2, 82, al(theme(s.area, false).accent, a8));
            for (i, l) in wrap(LOG[a as usize + 1], 38).iter().skip(1).enumerate() {
                text_centered(l, W / 2, 98 + i as i32 * 10, al(hx(0xa8a4b8), a8));
            }
        }
    }

    fn draw_pause(&self) {
        let s = &self.sim;
        rectfill(0, 0, W, H, al(BLACK, 225));
        font(FONT_8X8, 1);
        text("DREAMLOG", 16, 12, PAPER);
        rectfill(16, 23, 64, 1, al(PAPER, 120));
        font(FONT_MICRO, 1);
        for a in 0..6u8 {
            let y = 34 + a as i32 * 19;
            if s.has(1 << a) {
                Self::icon(a, 22, y + 5, door_colour(a as usize + 1));
                text(ABILITIES[a as usize], 34, y, PAPER);
                text(ABILITY_HELP[a as usize], 34, y + 8, hx(0x8a8898));
            } else {
                text(". . .", 34, y + 4, hx(0x4a4858));
            }
        }
        text!(16, 152, hx(0xff7088), "KEEPSAKES {} OF 6", s.prog.keeps.count_ones());
        // The places and how they join: a ring, and the stairwell in the middle.
        let (cx, cy) = (236, 84);
        let node = |a: usize| {
            if a == 0 {
                return (cx, cy);
            }
            let ang = (a as f32 - 1.0) / 6.0 * core::f32::consts::TAU - core::f32::consts::FRAC_PI_2;
            (cx + (math::cos(ang) * 56.0) as i32, cy + (math::sin(ang) * 46.0) as i32)
        };
        let seen = |a: usize| a == 0 || s.prog.visited & (1 << a) != 0;
        for a in 1..=6usize {
            let (x0, y0) = node(a);
            let b = a % 6 + 1;
            let (x1, y1) = node(b);
            if seen(a) && seen(b) {
                line(x0, y0, x1, y1, hx(0x5a5870));
            }
            if seen(a) {
                line(x0, y0, cx, cy, hx(0x2e2c40));
            }
        }
        for a in 0..=6usize {
            let (x, y) = node(a);
            if !seen(a) {
                circ(x, y, 3, hx(0x3a3848));
                continue;
            }
            let c = door_colour(a);
            circfill(x, y, 4, mix(c, BLACK, 0.4));
            circ(x, y, 4, c);
            if a == s.area && (self.t / 20) % 2 == 0 {
                circ(x, y, 7, PAPER);
            }
            let name = &NAMES[a][4..];
            text_centered(name, x + 1, y + if a == 0 { 8 } else if y < cy { -13 } else { 9 }, hx(0xa8a4b8));
        }
        let hint = if s.area == APT { "ENTER: BACK" } else { "ENTER: BACK     X: WAKE UP" };
        text_centered(hint, W / 2, 168, hx(0x8a8898));
    }

    fn draw_title(&self) {
        let t = self.t as f32;
        let day = self.sim.prog.ended;
        if day {
            gradient(0, 0, W, H, hx(0x9fc8f0), hx(0xf8e0b8), true);
            circfill(250, 60, 16, hx(0xfff4d0));
        } else {
            gradient(0, 0, W, H, hx(0x05040c), hx(0x1a1634), true);
            for i in 0..60 {
                let h = hash(i, 3);
                let tw = math::sin(t * 0.03 + i as f32) * 60.0;
                pset((h % 320) as i32, ((h >> 9) % 120) as i32, al(PAPER, 90 + tw as i32));
            }
        }
        // A block of flats; one window lit.
        let wall = if day { hx(0xb8a890) } else { hx(0x0c0a16) };
        rectfill(40, 70, 110, 110, wall);
        rectfill(36, 66, 118, 5, wall);
        for r in 0..4 {
            for c in 0..4 {
                let (x, y) = (50 + c * 25, 80 + r * 24);
                let lit = r == 1 && c == 2;
                let col = match (lit, day) {
                    (true, false) => hx(0xffd080),
                    (_, true) => hx(0x6a7890),
                    _ => hx(0x14122a),
                };
                rectfill(x, y, 14, 16, col);
                if lit && !day {
                    blend(Blend::Add);
                    circfill(x + 7, y + 8, 20, al(hx(0xffc060), 14 + (math::sin(t * 0.05) * 5.0) as i32));
                    blend(Blend::Alpha);
                    rectfill(x + 5, y + 7, 4, 9, hx(0x2a2030));
                }
            }
        }
        font(FONT_8X8, 3);
        text("DREAMLOG", 115, 25, al(BLACK, 120));
        text("DREAMLOG", 113, 23, if day { hx(0x2a2030) } else { PAPER });
        font(FONT_MICRO, 1);
        let dim = if day { hx(0x4a4858) } else { hx(0x8a8898) };
        text(if day { "THE LOG IS FINISHED" } else { "FLAT 4C. THE DOOR STAYS SHUT." }, 172, 100, dim);
        if (self.t / 30) % 2 == 0 {
            text(if self.has_save { "Z  GO BACK IN" } else { "Z  BEGIN" }, 172, 120, if day { BLACK } else { PAPER });
        }
        if self.has_save {
            text("HOLD X  FORGET EVERYTHING", 172, 132, dim);
            rectfill(172, 140, self.hold, 2, hx(0xff7088));
        }
    }

    fn draw_street(&self) {
        let sc = self.scroll as i32;
        gradient(0, 0, W, 130, hx(0x9fc8f0), hx(0xf8e0b8), true);
        circfill(260 - sc / 40, 40, 14, hx(0xfff8e0));
        for i in 0..30 {
            let h = hash(i, 11);
            let x = (i * 70 - sc / 3).rem_euclid(2100) - 60;
            let hgt = 30 + (h % 40) as i32;
            rectfill(x, 130 - hgt, 50, hgt, hx(0xc8c0d0));
        }
        rectfill(0, 130, W, 14, hx(0xd0c8b8));
        rectfill(0, 144, W, 36, hx(0x8a8890));
        for i in 0..12 {
            rectfill((i * 40 - sc).rem_euclid(W + 40) - 20, 162, 18, 2, hx(0xe8e0d0));
        }
        font(FONT_MICRO, 1);
        let plate = |x: i32, s: &str| {
            let w = text_width(s) + 6;
            rectfill(x - w / 2, 108, w, 9, hx(0xf4ecd8));
            rect(x - w / 2, 108, w, 9, hx(0x4a4858));
            rectfill(x, 117, 1, 13, hx(0x4a4858));
            text_centered(s, x + 1, 110, hx(0x2a2030));
        };
        // Your building, behind you.
        let x = 30 - sc;
        rectfill(x - 60, 20, 110, 110, hx(0xb8a890));
        rectfill(x + 10, 102, 16, 28, hx(0x9a6a40));
        // The six places, as they are by day.
        for i in 0..6 {
            let x = 380 + i * 300 - sc;
            if !(-200..W + 200).contains(&x) {
                continue;
            }
            match i {
                0 => {
                    for k in 0..9 {
                        rectfill(x - 80 + k * 20, 112, 2, 18, hx(0x8a6a48));
                        circfill(x - 70 + k * 20, 124, 5, hx(0x5aa050));
                    }
                    rectfill(x - 82, 118, 164, 2, hx(0x8a6a48));
                    rectfill(x + 40, 96, 30, 34, hx(0x7a5a40));
                    trifill(x + 36, 96, x + 74, 96, x + 55, 84, hx(0x5a4030));
                    plate(x - 20, "ALLOTMENTS - PLOT 14");
                }
                1 => {
                    rectfill(x - 50, 92, 4, 38, hx(0x4a5068));
                    rectfill(x + 46, 92, 4, 38, hx(0x4a5068));
                    rectfill(x - 56, 88, 112, 5, hx(0x4a5068));
                    // And the tram, on time.
                    let tx = x + 260 - (self.t as i32 * 2) % 620;
                    rectfill(x - 200, 150, 400, 1, hx(0x5a6078));
                    rectfill(x - 200, 154, 400, 1, hx(0x5a6078));
                    rrectfill(tx, 96, 90, 34, 4, hx(0xd86a3c));
                    rectfill(tx + 6, 102, 78, 12, hx(0xf8f0d8));
                    rectfill(tx + 40, 90, 2, 6, hx(0x4a5068));
                    plate(x, "TERMINUS");
                }
                2 => {
                    rectfill(x - 70, 60, 140, 70, hx(0xe0d8c8));
                    trifill(x - 76, 60, x + 76, 60, x, 38, hx(0xd0c8b8));
                    for k in 0..6 {
                        rectfill(x - 60 + k * 23, 66, 7, 64, hx(0xf4ecd8));
                    }
                    rectfill(x - 8, 100, 16, 30, hx(0x6a4a30));
                    plate(x + 50, "PUBLIC LIBRARY");
                }
                3 => {
                    rectfill(x - 70, 70, 140, 60, hx(0x7aa0a0));
                    for k in 0..7 {
                        rectfill(x - 70 + k * 20, 70, 1, 60, hx(0x9fc8c8));
                    }
                    circfill(x, 96, 18, hx(0x9ff0e8));
                    rectfill(x - 18, 96, 37, 34, hx(0x9ff0e8));
                    rectfill(x - 1, 78, 2, 52, hx(0x7aa0a0));
                    plate(x + 52, "MUNICIPAL BATHS");
                }
                4 => {
                    rectfill(x - 70, 76, 120, 54, hx(0x9a5a48));
                    for k in 0..3 {
                        trifill(x - 70 + k * 40, 76, x - 30 + k * 40, 76, x - 70 + k * 40, 60, hx(0x7a4a3c));
                    }
                    rectfill(x + 54, 30, 14, 100, hx(0x8a5244));
                    rectfill(x + 52, 28, 18, 4, hx(0x6a3a30));
                    plate(x - 10, "THE OLD FOUNDRY");
                }
                _ => {
                    clip(0, 0, W, 130);
                    ellipsefill(x, 150, 150, 80, hx(0x7ab068));
                    noclip();
                    for k in 0..5 {
                        trifill(x - 60 + k * 26, 90 + (k % 2) * 10, x - 68 + k * 26, 112, x - 52 + k * 26, 112, hx(0x3c6a44));
                    }
                    plate(x + 70, "THE HILL");
                }
            }
        }
        Self::person(110, 142, 1.0, 0.0, self.scroll * 1.6, false);
        if self.fade > 0.0 {
            rectfill(0, 0, W, H, al(hx(0xfff8e8), (self.fade * 255.0) as i32));
        }
    }

    fn draw_end(&self) {
        cls(hx(0xf4ecd8));
        font(FONT_8X8, 2);
        text_centered("DREAMLOG", W / 2, 40, hx(0x2a2030));
        font(FONT_8X8, 1);
        text_centered("last entry", W / 2, 76, hx(0x8a8898));
        text_centered("Woke up. Went out.", W / 2, 92, hx(0x2a2030));
        font(FONT_MICRO, 1);
        text!(W / 2 - 34, 124, hx(0x8a8898), "KEEPSAKES {} OF 6", self.sim.prog.keeps.count_ones());
        if (self.t / 30) % 2 == 0 {
            text_centered("Z", W / 2, 150, hx(0x2a2030));
        }
    }
}
