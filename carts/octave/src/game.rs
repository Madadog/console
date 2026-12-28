//! The game around a run: menus, keys, and what is kept.

use crate::bot::Bot;
use crate::foes::Act;
use crate::hero::*;
use crate::hud::*;
use crate::maths::*;
use crate::run::*;
use crate::save::*;
use crate::scene::*;
use crate::sound::Sound;
use crate::themes::FLOORS;
use amigo_sdk::*;

#[derive(Clone, Copy, PartialEq, Eq)]
enum State {
    Title,
    Calling,
    Play,
    Paused,
    Map,
    /// A bot plays, until somebody touches something.
    Watch,
}

/// The console's own ten buttons, as far as they come from a pad: the same
/// buttons are on keys that mean something else here.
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
    fn let_go(&self, b: u32) -> bool {
        !self.held(b) && self.was >> b & 1 != 0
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
    /// Strike must be let go of first: it was for a menu.
    held_off: bool,
    /// The mouse was used last, not the pad.
    mouse: bool,
    grabbed: bool,
    y_held: u32,
    y_used: bool,
    choosing: u32,
    hint: u32,
}

fn letter(c: char) -> u32 {
    c as u32
}

const HINTS: [&str; 6] = [
    "MOUSE LOOKS, W A S D WALK, SPACE JUMPS, SHIFT DODGES",
    "LEFT CLICK STRIKES. ALMOST EVERYTHING HERE BREAKS",
    "RIGHT CLICK SINGS SHOVE. IT THROWS BACK FOES, ROCKS AND ARROWS",
    "THE WHEEL PICKS A SONG. GRIP TEARS A PIECE OUT OF THE WALL TO THROW",
    "WHAT FALLS ON THEM HURTS THEM MORE THAN YOU CAN. BRING IT DOWN",
    "F DRINKS A FLASK, TAB SHOWS THE MAP. THE MARKS AT THE TOP ARE CHIMES",
];

impl Game {
    pub fn new() -> Game {
        let mut b = vec![0u8; 4096];
        let kept = load(&mut b).and_then(|n| Kept::read(&b[..n.min(b.len())])).unwrap_or_default();
        let mut g = Game {
            state: State::Title,
            age: 0,
            tick: 0,
            run: Game::demo(random() as u64),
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
            mouse: true,
            grabbed: false,
            y_held: 0,
            y_used: false,
            choosing: 0,
            hint: 0,
        };
        g.enter();
        g
    }

    /// Somebody further down, for behind the title.
    fn demo(seed: u64) -> Run {
        let n = (seed & 31) as usize % FLOORS;
        let c = CALLINGS[(seed >> 5) as usize % 4];
        let mut h = Hero::new(c);
        let mut r = Rng::new(seed);
        for _ in 0..n * 2 {
            h.level += 1;
            let b = h.offer(&mut r)[0];
            h.take(b);
        }
        h.songs = (n + 2).min(SONGS.len());
        for k in 0..3 {
            let kind = [h.weapon(), crate::items::Kind::Armour, crate::items::Kind::Charm][k];
            if n > 0 {
                h.wear(crate::items::Item::find(&mut r, n, 0.1, Some(kind)));
            }
        }
        h.rest();
        Run::new(seed & 0xFFFF, h, n)
    }

    /// A run was put in place: everything that follows it starts afresh.
    fn enter(&mut self) {
        self.yaw = self.run.yaw;
        self.pitch = 0.0;
        self.scene.reset(&self.run);
        self.hud.banners.clear();
        self.bot = Bot::default();
        self.choosing = 0;
        for c in std::mem::take(&mut self.run.cues) {
            if self.state == State::Play || self.state == State::Watch {
                self.hud.cue(&self.run, &c);
            }
        }
    }

    fn go(&mut self, s: State) {
        self.state = s;
        self.age = 0;
        self.hover = 0;
        self.held_off = true;
        let play = s == State::Play;
        mouse_grab(play);
        self.grabbed = false;
        if !play {
            (0..snd::CHANNELS).for_each(snd::off);
        }
    }

    fn keep(&mut self) {
        save(&self.kept.write());
    }

    fn keep_run(&mut self) {
        self.kept.run = Some((self.run.seed, self.run.n, self.run.song, self.run.hero.clone()));
        self.keep();
    }

    // ------------------------------------------------------------------ keys

    fn confirm(&self) -> bool {
        mouse_pressed() & MOUSE_LEFT != 0 || self.confirm_key()
    }
    fn confirm_key(&self) -> bool {
        keyp(keys::ENTER) || keyp(keys::SPACE) || keyp(letter('Z')) || keyp(letter('E')) || self.pad.hit(BTN_A) || self.pad.hit(START)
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
            if let Some(k) = on {
                self.hover = k;
            }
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

    fn title_items(&self) -> Vec<String> {
        let mut v = Vec::new();
        if let Some((_, n, _, h)) = &self.kept.run {
            v.push(format!("GO ON: {}, FLOOR {}", h.calling.name(), n + 1));
        }
        v.push("A NEW DESCENT".into());
        v.push("WATCH A BOT".into());
        v
    }

    fn play_input(&mut self) -> Input {
        let mut i = Input::default();
        let shop = self.run.beside().is_some_and(|k| self.run.things[k].0 == crate::gen::Thing::Shop);
        let p = self.pad;
        if mouse_grabbed() {
            let (dx, dy) = mouse_delta();
            let k = 0.0026 * self.kept.settings.speed;
            self.yaw += dx * k;
            self.pitch += dy * k * if self.kept.settings.upside { 1.0 } else { -1.0 };
            self.mouse |= dx != 0.0 || dy != 0.0;
        }
        self.mouse |= key(letter('W')) || key(letter('A')) || key(letter('D'));
        self.mouse &= p.down == 0;
        let strafe = p.held(BTN_Y);
        let axis = |a: bool, b: bool| b as i32 as f32 - a as i32 as f32;
        i.ahead = axis(btn(DOWN) || key(letter('S')), btn(UP) || key(letter('W')));
        i.side = axis(key(letter('A')), key(letter('D')));
        let turn = axis(btn(LEFT), btn(RIGHT));
        if turn != 0.0 {
            if strafe {
                i.side += turn;
                self.y_used = true;
            } else {
                self.yaw += turn * 0.045;
            }
        }
        // Without a mouse the eye finds its own way up and down.
        let buttons = p.down != 0 || turn != 0.0 || btn(UP) || btn(DOWN) || key(letter('Z')) || key(letter('X'));
        if buttons || !self.mouse && !mouse_grabbed() {
            self.help_aim();
        }
        self.pitch = self.pitch.clamp(-1.45, 1.45);
        if p.held(BTN_Y) {
            self.y_held += 1;
        }
        let with_y = |b: u32| p.held(BTN_Y) && p.hit(b);
        if with_y(BTN_A) || with_y(BTN_B) || with_y(BTN_X) {
            self.y_used = true;
        }
        let alone = !p.held(BTN_Y);
        let click = if mouse_grabbed() { mouse_buttons() } else { 0 };
        i.strike = click & MOUSE_LEFT != 0 || key(letter('Z')) || p.held(BTN_A) && alone;
        if self.held_off {
            self.held_off = i.strike;
            i.strike = false;
        }
        let pressed = if mouse_grabbed() { mouse_pressed() } else { 0 };
        i.sing = pressed & MOUSE_RIGHT != 0 || keyp(letter('X')) || p.hit(BTN_X) && alone;
        i.jump = key(keys::SPACE) || p.held(BTN_B) && alone;
        i.dodge = keyp(keys::SHIFT) || keyp(letter('C')) || p.let_go(BTN_Y) && !self.y_used && self.y_held < 16;
        i.drink = keyp(letter('F')) || keyp(letter('Q')) || with_y(BTN_A);
        i.act = keyp(letter('E')) || with_y(BTN_X);
        i.scrap = keyp(letter('G')) || keyp(letter('R')) || with_y(BTN_B);
        if !p.held(BTN_Y) {
            self.y_held = 0;
            self.y_used = false;
        }
        let number = (1..=8).find(|n| keyp(letter('0') + n)).unwrap_or(0) as usize;
        let wheel = -mouse_wheel().signum() + p.hit(SELECT) as i32;
        if shop && !self.run.shop.is_empty() {
            let n = self.run.shop.len() as i32;
            self.hud.cursor = (self.hud.cursor as i32 + wheel).rem_euclid(n) as usize;
            i.choose = if i.act { self.hud.cursor + 1 } else { number };
        } else {
            i.song = number;
            i.turn_song = wheel;
        }
        (i.yaw, i.pitch) = (self.yaw, self.pitch);
        i
    }

    /// Looks up or down at whoever is ahead, and a little to the side.
    fn help_aim(&mut self) {
        let r = &self.run;
        let eye = r.eye();
        let best = r.foes.iter().filter(|f| f.act != Act::Sleep || (f.a.p - r.me.p).len() < 20.0)
            .map(|f| (f.a.mid() - eye, f))
            .filter(|(d, _)| d.len() < 55.0 && turn_to(self.yaw, d.yaw()).abs() < 0.4)
            .filter(|(_, f)| r.world.sees(eye, f.a.mid()))
            .min_by(|a, b| a.0.len().total_cmp(&b.0.len()));
        let to = best.map_or(-0.06, |(d, _)| d.y.atan2(d.flat().len()));
        self.pitch += (to - self.pitch) * 0.14;
        if let Some((d, _)) = best {
            self.yaw += turn_to(self.yaw, d.yaw()) * 0.07;
        }
    }

    // ---------------------------------------------------------------- a tick

    pub fn update(&mut self) {
        self.tick += 1;
        self.age += 1;
        self.pad.look();
        self.sound.music = self.kept.settings.music;
        match self.state {
            State::Title => self.title(),
            State::Calling => self.calling(),
            State::Paused => self.paused(),
            State::Map => {
                if keyp(keys::TAB) || keyp(letter('M')) || self.back() || self.confirm() || self.pad.hit(START) {
                    self.go(State::Play);
                }
            }
            State::Watch => {
                let any = mouse_pressed() != 0 || self.back() || self.confirm_key() || self.pad.down != 0;
                if any && self.age > 20 {
                    self.go(State::Title);
                    return;
                }
                self.watched();
            }
            State::Play => self.play(),
        }
        let fight = self.run.foes.iter().filter(|f| f.act != Act::Sleep && (f.a.p - self.run.me.p).len() < 60.0).count() as f32 * 0.25;
        let boss = self.run.boss.is_some();
        self.sound.tick(self.run.n, if boss { 1.0 } else { fight.min(1.0) }, boss);
    }

    /// Lets the bot play on, wherever it is.
    fn watched(&mut self) {
        let i = self.bot.play(&self.run);
        self.hud.cursor = i.choose.saturating_sub(1).min(2);
        self.step(&i);
        self.yaw = i.yaw;
        self.pitch = i.pitch;
        let next = match self.run.phase {
            Phase::Dead(t) if t > 150 => Some(self.run.again(self.run.n)),
            Phase::Down(t) if t > 45 => Some(self.run.again(self.run.n + 1)),
            Phase::Done if self.age % 600 == 599 => Some(Game::demo(random() as u64)),
            _ => None,
        };
        if let Some(r) = next {
            self.run = r;
            self.enter();
        }
    }

    fn step(&mut self, i: &Input) {
        self.run.tick(i);
        let cues = std::mem::take(&mut self.run.cues);
        let loud = matches!(self.state, State::Play | State::Watch);
        for c in &cues {
            self.scene.cue(&self.run, c);
            if loud {
                self.sound.cue(&self.run, c);
                self.hud.cue(&self.run, c);
            }
        }
        self.scene.tick(&self.run);
        self.hud.tick(&self.run);
        let eye = self.run.eye();
        // A new floor has all its chunks to look at.
        let most = if self.run.tick < 40 { 20 } else { 6 };
        self.scene.refresh(&mut self.run.world, eye, most);
    }

    fn title(&mut self) {
        // Behind the title somebody is at it already.
        self.watched();
        let items = self.title_items();
        let n = items.len();
        let yes = self.pick(n, false, |x, y| menu_at(x, y, 132, n));
        if keyp(letter('B')) {
            return self.watch(0);
        }
        // One floor of the seven, for a look around.
        if let Some(n) = (1..=FLOORS as u32).find(|n| keyp(letter('0') + n)) {
            return self.watch(n as usize - 1);
        }
        if !yes {
            return;
        }
        match self.hover + 3 - n {
            0 => {
                if let Some((seed, floor, song, hero)) = self.kept.run.clone() {
                    self.run = Run::new(seed, hero, floor);
                    self.run.song = song;
                    self.go(State::Play);
                    self.hint = 999;
                    self.enter();
                }
            }
            1 => self.go(State::Calling),
            _ => self.watch(0),
        }
    }

    fn watch(&mut self, n: usize) {
        self.go(State::Watch);
        self.run = Game::demo((random() & 0xFFFF_FFE0) as u64 | n as u64);
        self.enter();
    }

    fn calling(&mut self) {
        let yes = self.pick(CALLINGS.len(), true, |x, y| {
            (0..CALLINGS.len()).find(|&k| (calling_x(k)..calling_x(k) + 104).contains(&x) && (CARDS_Y..CARDS_Y + 130).contains(&y))
        });
        if self.back() {
            return self.go(State::Title);
        }
        if yes {
            let c = CALLINGS[self.hover];
            self.run = Run::new((random() as u64) << 16 ^ self.tick as u64, Hero::new(c), 0);
            self.go(State::Play);
            self.hint = 0;
            self.enter();
            self.keep_run();
        }
    }

    fn paused(&mut self) {
        let items = pause_items(&self.kept.settings);
        let n = items.len();
        let yes = self.pick(n, false, |x, y| menu_at(x, y, 40, n));
        let by = (btnp(RIGHT) as i32 - btnp(LEFT) as i32) as f32 * 0.1;
        let s = &mut self.kept.settings;
        match self.hover {
            0 if yes => return self.go(State::Play),
            1 if by != 0.0 || yes => {
                s.speed = if yes { if s.speed >= 2.95 { 0.2 } else { s.speed + 0.1 } } else { (s.speed + by).clamp(0.2, 3.0) };
                self.keep();
            }
            2 if by != 0.0 || yes => {
                s.upside = !s.upside;
                self.keep();
            }
            3 if by != 0.0 || yes => {
                s.music = !s.music;
                self.keep();
            }
            4 if yes => {
                // For whoever has dug a hole and can't get out of it.
                self.run = self.run.again(self.run.n);
                self.go(State::Play);
                self.enter();
                return self.keep_run();
            }
            5 if yes => {
                self.run = Game::demo(random() as u64);
                self.go(State::Title);
                return self.enter();
            }
            _ => {}
        }
        if self.age > 8 && (self.back() || self.pad.hit(START)) {
            self.go(State::Play);
        }
    }

    fn play(&mut self) {
        // Esc lets go of the mouse, and that is a pause.
        let lost = self.grabbed && !mouse_grabbed();
        self.grabbed = mouse_grabbed();
        if self.run.phase == Phase::Play {
            if lost || keyp(keys::ESCAPE) || keyp(letter('P')) || keyp(keys::ENTER) || self.pad.hit(START) {
                return self.go(State::Paused);
            }
            if keyp(keys::TAB) || keyp(letter('M')) {
                return self.go(State::Map);
            }
        }
        let mut i = Input { yaw: self.yaw, pitch: self.pitch, ..Input::default() };
        match self.run.phase {
            Phase::Play => {
                i = self.play_input();
                if self.run.n == 0 && self.run.tick % 380 == 379 {
                    self.hint += 1;
                }
                self.choosing = 0;
            }
            Phase::Choose(_) => {
                self.choosing += 1;
                if self.choosing == 1 {
                    self.hud.cursor = 1;
                }
                let step = btnp(RIGHT) as i32 + keyp(letter('D')) as i32 - btnp(LEFT) as i32 - keyp(letter('A')) as i32 - mouse_wheel().signum();
                if step != 0 {
                    self.hud.cursor = (self.hud.cursor as i32 + step).rem_euclid(3) as usize;
                    self.sound.menu(false);
                }
                if let Some(n) = (1..=3).find(|n| keyp(letter('0') + n)) {
                    i.choose = n as usize;
                } else if self.choosing > 24 && self.confirm() {
                    i.choose = self.hud.cursor + 1;
                }
                if i.choose > 0 {
                    self.sound.menu(true);
                    self.held_off = true;
                }
            }
            Phase::Dead(t) => {
                if t > 80 && self.confirm() || t > 900 {
                    self.held_off = true;
                    self.run = self.run.again(self.run.n);
                    self.enter();
                    self.keep_run();
                    return;
                }
            }
            Phase::Down(t) => {
                if t > 45 {
                    self.run = self.run.again(self.run.n + 1);
                    self.enter();
                    self.keep_run();
                    return;
                }
            }
            Phase::Done => {
                if self.choosing == 0 {
                    self.kept.wins += 1;
                    self.kept.run = None;
                    self.keep();
                    self.sound.cue(&self.run, &Cue::Won(FLOORS - 1));
                }
                self.choosing += 1;
                self.yaw += 0.002;
                if self.choosing > 210 && self.confirm() {
                    self.run = Game::demo(random() as u64);
                    self.go(State::Title);
                    return self.enter();
                }
            }
        }
        self.step(&i);
    }

    pub fn draw(&mut self) {
        let mut eye = self.scene.camera(&self.run);
        if self.state == State::Play {
            // The newest turn of the head, not that of the last tick.
            (eye.1, eye.2) = (eye.1 + self.yaw - self.run.yaw, eye.2 + self.pitch - self.run.pitch);
        }
        let hands = !matches!(self.run.phase, Phase::Dead(_) | Phase::Done);
        self.scene.draw(&self.run, eye, hands);
        match self.state {
            State::Title => {
                let items = self.title_items();
                self.hud.title(self.tick, self.kept.wins, &items, self.hover);
                return;
            }
            State::Calling => return self.hud.callings(self.tick, self.hover),
            State::Paused => {
                let items = pause_items(&self.kept.settings);
                return self.hud.pause(&self.run, &items, self.hover);
            }
            State::Map => return self.hud.map(&self.run),
            _ => {}
        }
        let danger = self.scene.danger(&self.run);
        if self.run.phase != Phase::Done {
            self.hud.play(&self.run, &self.scene, self.mouse, danger);
        }
        match self.run.phase {
            Phase::Choose(o) => self.hud.choose(&self.run, &o, if self.state == State::Watch { 99 } else { self.choosing }),
            Phase::Dead(t) => self.hud.dead(&self.run, t),
            Phase::Down(t) => self.hud.curtain(t as f32 / 40.0),
            Phase::Done => self.hud.victory(&self.run, if self.state == State::Watch { 400 } else { self.choosing }),
            Phase::Play => {
                if self.run.tick < 30 {
                    self.hud.curtain(1.0 - self.run.tick as f32 / 30.0);
                }
                if self.state == State::Watch && self.age < 240 {
                    self.hud.hint("A BOT IS PLAYING. PRESS SOMETHING TO GO BACK");
                } else if self.state == State::Play && self.run.n == 0 && self.run.boss.is_none() && self.mouse {
                    if let Some(h) = HINTS.get(self.hint as usize) {
                        self.hud.hint(h);
                    }
                }
            }
        }
    }
}

fn menu_at(x: i32, y: i32, top: i32, n: usize) -> Option<usize> {
    let k = (y - top + 4).div_euclid(MENU);
    ((W / 2 - 90..W / 2 + 90).contains(&x) && k >= 0 && (k as usize) < n).then_some(k as usize)
}
