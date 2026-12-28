//! The game around a run: menus, keys, and what is kept.

use crate::bot::Bot;
use crate::gen::*;
use crate::hud::*;
use crate::legs::Input;
use crate::run::*;
use crate::save::*;
use crate::scene::*;
use crate::sound::Sound;
use amigo_sdk::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Title,
    Towers,
    Play,
    Paused,
    /// A bot plays, until somebody touches something.
    Watch,
}

/// The console's own buttons, as far as they come from a pad: the same buttons
/// are on keys that mean something else here.
#[derive(Default, Clone, Copy)]
struct Pad {
    down: u32,
    was: u32,
}

impl Pad {
    fn look(&mut self) {
        self.was = self.down;
        self.down = 0;
        let twins: [(u32, &[u32]); 6] = [
            (BTN_A, &[b'Z' as u32, keys::SPACE]),
            (BTN_B, &[b'X' as u32]),
            (BTN_X, &[b'A' as u32]),
            (BTN_Y, &[b'S' as u32]),
            (START, &[keys::ENTER]),
            (SELECT, &[keys::TAB]),
        ];
        for (b, k) in twins {
            if btn(b) && !k.iter().any(|&k| key(k)) {
                self.down |= 1 << b;
            }
        }
    }
    fn held(&self, b: u32) -> bool {
        self.down >> b & 1 != 0
    }
    fn hit(&self, b: u32) -> bool {
        self.held(b) && self.was >> b & 1 == 0
    }
}

pub struct Game {
    state: State,
    age: u32,
    tick: u32,
    run: Run,
    kept: Kept,
    scene: Scene,
    hud: Hud,
    sound: Sound,
    bot: Bot,
    pad: Pad,
    yaw: f32,
    pitch: f32,
    hover: usize,
    at: (i32, i32),
    /// The button must be let go of first: it was for a menu.
    held_off: bool,
    grabbed: bool,
    hint: usize,
    best: bool,
}

fn letter(c: char) -> u32 {
    c as u32
}

const HINTS: [&str; 8] = [
    "GET DOWN AND TO THE BOAT BEFORE THE TOWER FALLS",
    "JUMP AT A WALL AND KEEP RUNNING TO RUN ALONG IT. JUMP AGAIN TO LEAVE IT",
    "HOLD SPACE IN THE AIR TO GLIDE",
    "HOLD RIGHT CLICK TO SWING FROM YOUR HOOK",
    "SHIFT SLIDES. JUST BEFORE YOU LAND IT ROLLS, AND THE FALL HURTS LESS",
    "IN THE AIR, LOOK DOWN AND STRIKE: YOU GO THROUGH WOODEN FLOORS",
    "ON THE LEFT IS THE TOWER. WHERE IT IS RED IT WILL BREAK. E PROPS IT UP",
    "BREAK SAPPERS BEFORE THEIR KEGS GO OFF, OR KNOCK THE KEGS AWAY",
];

impl Game {
    pub fn new() -> Game {
        let mut b = vec![0u8; 1024];
        let kept = load(&mut b).and_then(|n| Kept::read(&b[..n.min(b.len())])).unwrap_or_default();
        let mut g = Game {
            state: State::Title,
            age: 0,
            tick: 0,
            run: Game::demo(),
            kept,
            scene: Scene::new(),
            hud: Hud::new(),
            sound: Sound::new(),
            bot: Bot::default(),
            pad: Pad::default(),
            yaw: 0.0,
            pitch: 0.0,
            hover: 0,
            at: (0, 0),
            held_off: false,
            grabbed: false,
            hint: 0,
            best: false,
        };
        g.enter();
        g
    }

    fn demo() -> Run {
        let seed = random();
        Run::new((seed >> 20) as usize % TOWERS, seed as u64 & 0xFFFF)
    }

    /// A run was put in place: everything that follows it starts afresh.
    fn enter(&mut self) {
        (self.yaw, self.pitch) = (self.run.yaw, self.run.pitch);
        self.scene.reset(&self.run);
        self.hud.clear();
        self.bot = Bot::default();
        self.best = false;
    }

    fn go(&mut self, s: State) {
        self.state = s;
        self.age = 0;
        self.hover = 0;
        self.held_off = true;
        mouse_grab(s == State::Play);
        self.grabbed = false;
        if s != State::Play {
            (0..snd::CHANNELS).for_each(snd::off);
        }
    }

    fn keep(&mut self) {
        save(&self.kept.write());
    }

    fn start(&mut self, n: usize, seed: u64) {
        self.run = Run::new(n, seed);
        self.go(State::Play);
        self.hint = 0;
        self.enter();
        self.hud.say(PLANS[n].name, 0xF4ECDC, true);
    }

    // ------------------------------------------------------------------ keys

    fn confirm_key(&self) -> bool {
        keyp(keys::ENTER) || keyp(keys::SPACE) || keyp(letter('Z')) || self.pad.hit(BTN_A) || self.pad.hit(START)
    }
    fn confirm(&self) -> bool {
        mouse_pressed() & MOUSE_LEFT != 0 || self.confirm_key()
    }
    fn back(&self) -> bool {
        keyp(keys::ESCAPE) || keyp(letter('P')) || self.pad.hit(BTN_B)
    }

    /// Steps through a list, by keys or by pointing. True if one was picked.
    fn pick(&mut self, n: usize, across: bool, over: impl Fn(i32, i32) -> Option<usize>) -> bool {
        let (less, more) = if across { ((LEFT, 'A'), (RIGHT, 'D')) } else { ((UP, 'W'), (DOWN, 'S')) };
        let was = self.hover;
        if btnp(less.0) || keyp(letter(less.1)) {
            self.hover = (self.hover + n - 1) % n;
        }
        if btnp(more.0) || keyp(letter(more.1)) {
            self.hover = (self.hover + 1) % n;
        }
        let at = mouse();
        let on = over(at.0, at.1);
        if at != self.at {
            self.hover = on.unwrap_or(self.hover);
        }
        self.at = at;
        if self.hover != was {
            self.sound.menu(false);
        }
        let clicked = mouse_pressed() & MOUSE_LEFT != 0 && on.is_some();
        if clicked {
            self.hover = on.unwrap_or(0);
        }
        let yes = self.age > 8 && (clicked || self.confirm_key());
        if yes {
            self.sound.menu(true);
        }
        yes
    }

    fn play_input(&mut self) -> Input {
        let p = self.pad;
        if mouse_grabbed() {
            let (dx, dy) = mouse_delta();
            let k = 0.0026 * self.kept.speed;
            self.yaw += dx * k;
            self.pitch += dy * k * if self.kept.upside { 1.0 } else { -1.0 };
        }
        // Without a mouse: the arrows turn, and with Y held they look up and down.
        let look = p.held(BTN_Y) || key(keys::CTRL);
        let axis = |a: bool, b: bool| b as i32 as f32 - a as i32 as f32;
        self.yaw += axis(btn(LEFT), btn(RIGHT)) * 0.05;
        let tilt = axis(btn(DOWN), btn(UP));
        if look {
            self.pitch += tilt * 0.04;
        }
        self.pitch = self.pitch.clamp(-1.5, 1.5);
        let (click, pressed) = if mouse_grabbed() { (mouse_buttons(), mouse_pressed()) } else { (0, 0) };
        let mut i = Input {
            ahead: (axis(key(letter('S')), key(letter('W'))) + if look { 0.0 } else { tilt }).clamp(-1.0, 1.0),
            side: axis(key(letter('A')), key(letter('D'))),
            yaw: self.yaw,
            pitch: self.pitch,
            jump: key(keys::SPACE) || p.held(BTN_A),
            slide: key(keys::SHIFT) || key(letter('C')) || p.held(BTN_B),
            hook: click & MOUSE_RIGHT != 0 || key(letter('X')) || look && p.held(BTN_X),
            strike: click & MOUSE_LEFT != 0 || key(letter('Z')) || !look && p.held(BTN_X),
            bomb: keyp(letter('Q')) || pressed & MOUSE_MIDDLE != 0 || p.hit(SELECT),
            prop: keyp(letter('E')) || keyp(letter('F')) || look && p.hit(BTN_B),
        };
        if self.held_off {
            self.held_off = i.strike || i.jump;
            (i.strike, i.jump) = (false, false);
        }
        i
    }

    // ---------------------------------------------------------------- a tick

    pub fn update(&mut self) {
        self.tick += 1;
        self.age += 1;
        self.pad.look();
        self.sound.music = self.kept.music;
        match self.state {
            State::Title => self.title(),
            State::Towers => self.towers(),
            State::Paused => self.paused(),
            State::Watch => {
                if self.age > 20 && (self.confirm() || self.back() || self.pad.down != 0) {
                    return self.go(State::Title);
                }
                self.watched();
            }
            State::Play => self.play(),
        }
        let strain = self.run.site.loads.sections.iter().map(|s| s.strain).fold(0.0, f32::max);
        self.sound.tick(self.run.n, if self.state == State::Paused { 0.0 } else { strain });
    }

    fn step(&mut self, i: &Input) {
        self.run.tick(i);
        let loud = matches!(self.state, State::Play | State::Watch);
        for c in &std::mem::take(&mut self.run.cues) {
            self.scene.cue(&self.run, c);
            if loud {
                self.sound.cue(&self.run, c);
                self.hud.cue(c);
            }
        }
        self.scene.tick(&mut self.run);
        self.hud.tick(&self.run);
        // It begins behind a curtain, with time to get the light right.
        let most = if self.run.tick < 30 { 1500 } else { 160 };
        self.scene.refresh(&mut self.run, most);
    }

    /// Lets the bot play on.
    fn watched(&mut self) {
        let i = self.bot.play(&mut self.run);
        self.step(&i);
        (self.yaw, self.pitch) = (self.run.yaw, self.run.pitch);
        if matches!(self.run.phase, Phase::Dead(t) if t > 200) || matches!(self.run.phase, Phase::Won(t) if t > 900) {
            self.run = Game::demo();
            self.enter();
        }
    }

    fn title_items(&self) -> Vec<String> {
        vec![if self.kept.open > 1 { "CHOOSE A TOWER".into() } else { "GO UP THE FIRST TOWER".into() }, "WATCH A BOT".into()]
    }

    fn title(&mut self) {
        self.watched();
        let yes = self.pick(2, false, |x, y| menu_at(x, y, 146, 2));
        // One tower of the six, for a look round.
        if let Some(n) = (1..=TOWERS as u32).find(|n| keyp(letter('0') + n)) {
            self.run = Run::new(n as usize - 1, random() as u64 & 0xFFFF);
            self.go(State::Watch);
            return self.enter();
        }
        if keyp(letter('B')) || yes && self.hover == 1 {
            return self.go(State::Watch);
        }
        if yes {
            if self.kept.open > 1 {
                self.go(State::Towers);
                self.hover = self.kept.open - 1;
            } else {
                self.start(0, random() as u64);
            }
        }
    }

    fn towers(&mut self) {
        self.watched();
        let yes = self.pick(TOWERS, true, |x, y| (0..TOWERS).find(|&n| {
            let c = card(n);
            (c.0..c.0 + c.2).contains(&x) && (c.1..c.1 + c.3).contains(&y)
        }));
        if self.back() {
            return self.go(State::Title);
        }
        if yes && self.hover < self.kept.open {
            self.start(self.hover, random() as u64);
        }
    }

    fn pause_items(&self) -> Vec<String> {
        let k = &self.kept;
        vec![
            "GO ON".into(),
            format!("MOUSE SPEED {:.1}", k.speed),
            format!("LOOK UP AND DOWN: {}", if k.upside { "FLIPPED" } else { "AS USUAL" }),
            format!("MUSIC: {}", if k.music { "ON" } else { "OFF" }),
            "START THIS TOWER AGAIN".into(),
            "LEAVE".into(),
        ]
    }

    fn paused(&mut self) {
        let yes = self.pick(6, false, |x, y| menu_at(x, y, 56, 6));
        let by = (btnp(RIGHT) as i32 - btnp(LEFT) as i32) as f32 * 0.1;
        let turned = by != 0.0 || yes;
        match self.hover {
            0 if yes => return self.go(State::Play),
            1 if turned => {
                let s = &mut self.kept.speed;
                *s = if yes { if *s >= 2.95 { 0.2 } else { *s + 0.1 } } else { (*s + by).clamp(0.2, 3.0) };
                self.keep();
            }
            2 if turned => {
                self.kept.upside = !self.kept.upside;
                self.keep();
            }
            3 if turned => {
                self.kept.music = !self.kept.music;
                self.keep();
            }
            4 if yes => return self.start(self.run.n, self.run.seed),
            5 if yes => return self.go(State::Title),
            _ => {}
        }
        if self.age > 8 && self.back() {
            self.go(State::Play);
        }
    }

    fn play(&mut self) {
        // Esc lets go of the mouse, and that is a pause.
        let lost = self.grabbed && !mouse_grabbed();
        self.grabbed = mouse_grabbed();
        let mut i = Input { yaw: self.yaw, pitch: self.pitch, ..Input::default() };
        match self.run.phase {
            Phase::Play => {
                if lost || keyp(keys::ESCAPE) || keyp(letter('P')) || keyp(keys::ENTER) || self.pad.hit(START) {
                    return self.go(State::Paused);
                }
                i = self.play_input();
                if self.run.n < 2 && self.run.tick % 330 == 329 {
                    self.hint += 1;
                }
            }
            Phase::Dead(t) => {
                if t > 70 && self.confirm() {
                    return self.start(self.run.n, self.run.seed);
                }
                if self.back() {
                    self.go(State::Towers);
                    self.hover = self.run.n;
                    return;
                }
            }
            Phase::Won(t) => {
                if t == 0 {
                    self.best = self.kept.note(self.run.n, self.run.score(), self.run.time);
                    self.keep();
                }
                if t > 260 && self.confirm() || t > 200 && self.back() {
                    let next = (self.run.n + 1).min(TOWERS - 1);
                    self.go(State::Towers);
                    self.hover = next;
                    return;
                }
            }
        }
        self.step(&i);
        if self.run.phase != Phase::Play {
            (self.yaw, self.pitch) = (self.run.yaw, self.run.pitch);
        }
    }

    pub fn draw(&mut self) {
        let playing = self.run.phase == Phase::Play;
        self.scene.draw(&self.run, self.yaw, self.pitch, playing);
        match self.state {
            State::Title => {
                let items = self.title_items();
                return self.hud.title(self.tick, &items, self.hover);
            }
            State::Towers => return self.hud.towers(&self.kept, self.hover, self.tick),
            State::Paused => {
                let items = self.pause_items();
                return self.hud.pause(&items, self.hover, self.tick);
            }
            _ => {}
        }
        match self.run.phase {
            Phase::Play => {
                self.hud.play(&self.run, &self.scene, self.tick);
                self.hud.warnings(&self.run, &self.scene);
                if self.state == State::Watch && self.age < 240 {
                    self.hud.hint("A BOT IS PLAYING. PRESS SOMETHING TO GO BACK");
                } else if self.state == State::Play && self.run.n < 2 {
                    // The second tower goes on where the first left off.
                    if let Some(h) = HINTS.get(self.hint + self.run.n * 4) {
                        self.hud.hint(h);
                    }
                }
            }
            Phase::Dead(t) => self.hud.dead(&self.run, t),
            Phase::Won(t) => self.hud.won(&self.run, t, self.best),
        }
        if self.run.tick < 30 {
            self.hud.curtain(1.0 - self.run.tick as f32 / 30.0);
        }
    }
}
