//! The game around a run: menus, keys, and what is kept.

use crate::arms::*;
use crate::atlas::{number, title, within as within_land, ALL};
use crate::realm::Came;
use crate::bot::Bot;
use crate::gen::Making;
use crate::hand::*;
use crate::party::Crew;
use crate::together::*;
use crate::wire::Word;
use crate::hud::*;
use crate::player::Hero;
use crate::run::*;
use crate::keep::{Packer, Past};
use crate::save::*;
use crate::scene::*;
use crate::sound::Sound;
use amigo_sdk::*;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum State {
    Title,
    Classes,
    Play,
    Paused,
    /// A hand on a waystone: where to?
    Travel,
    /// A bot plays, until somebody touches something.
    Watch,
}

/// The console's own buttons, as far as they come from a pad: the same buttons
/// are on keys that mean something else here.
#[derive(Default, Clone, Copy)]
pub(crate) struct Pad {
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
    pub(crate) fn hit(&self, b: u32) -> bool {
        self.held(b) && self.was >> b & 1 == 0
    }
}

pub struct Game {
    pub(crate) state: State,
    pub(crate) age: u32,
    pub(crate) tick: u32,
    pub(crate) run: Run,
    /// The next layer, who goes there, and its seed.
    pub(crate) making: Option<(Making, Hero, u32)>,
    pub(crate) kept: Kept,
    /// The place being written down, and the hero at that moment; ticks since the
    /// last time; and a place that is about to be put back.
    pub(crate) packing: Option<(Packer, Hero)>,
    pub(crate) since: u32,
    pub(crate) past: Option<Vec<u8>>,
    pub(crate) opened: Option<Past>,
    pub(crate) scene: Scene,
    pub(crate) hud: Hud,
    pub(crate) sound: Sound,
    pub(crate) bot: Bot,
    pub(crate) pad: Pad,
    pub(crate) yaw: f32,
    pub(crate) pitch: f32,
    pub(crate) hover: usize,
    pub(crate) at: (i32, i32),
    /// The button must be let go of first: it was for a menu.
    pub(crate) held_off: bool,
    pub(crate) grabbed: bool,
    pub(crate) map: bool,
    pub(crate) hint: usize,
    /// Ticks since the layer could be seen.
    pub(crate) seen: u32,
    /// Falling out of the bottom of the last one.
    pub(crate) falling: u32,
    pub(crate) turn: f32,
    /// The waystone was touched.
    pub(crate) asked: bool,
    /// How the place one is in was made, a run that is about to be taken up in
    /// the place that is being made, and who comes along there.
    pub(crate) mold: Option<Mold>,
    pub(crate) hand: Option<Hand>,
    pub(crate) crew: Option<Crew>,
    pub(crate) table: Table,
    /// Ticks until a new run begins by itself.
    pub(crate) again: u32,
    pub(crate) visit: Visit,
}

/// Ticks from one time that a run is written down to the next.
pub(crate) const KEEPS: u32 = 20 * 60;

fn letter(c: char) -> u32 {
    c as u32
}

const HINTS: [&str; 16] = [
    "THE ARROW MARKS THE PIT THAT LEADS DOWN. FIND IT, AND JUMP IN",
    "THE VILLAGERS HAVE JOBS, BROTH AND A SHARPER EDGE. PRESS E NEXT TO THEM",
    "WALK EAST OR WEST AND YOU COME TO OTHER LANDS. WAYSTONES LEAD BACK",
    "WOLVES KEEP AWAY FROM FIRE, AND TROLLS DON'T HEAL WHILE THEY BURN",
    "A TONGUE OUT OF THE BOG LETS GO WHEN YOU DODGE",
    "LEFT CLICK STRIKES, RIGHT CLICK IS YOUR SPECIAL, SHIFT DODGES",
    "F USES A TOOL, R TAKES OUT THE NEXT. YOU START WITH BOMBS: NO WALL HAS TO STAY",
    "JUMP AT A WALL AND JUMP AGAIN. LEDGES YOU CLIMB BY YOURSELF",
    "HOLD SPACE AT A CHAIN OR VINES TO CLIMB. S SLIDES DOWN, A JUMP WITH A WAY LEAPS OFF",
    "CUT WHAT HOLDS SOMETHING HEAVY, AND IT FALLS ON WHOEVER IS BELOW",
    "KEGS GO OFF, OIL BURNS, WATER TURNS LAVA TO STONE",
    "A SPARK OVER A FOE: ITS BLOW COMES NOW",
    "GOLDEN CHESTS HOLD BOONS. SO DOES EVERY LEVEL: PRESS E TO CHOOSE",
    "FOES DROP COINS. A PEDLAR ON EVERY LAYER TAKES THEM",
    "AN ARMORY HAS A MOD FOR YOUR WEAPON, FOR NOTHING. IT IS BLUE ON THE MAP",
    "TAB SHOWS THE MAP, V LOOKS THROUGH YOUR OWN EYES",
];

impl Game {
    pub fn new() -> Game {
        let mut b = vec![0u8; 65536];
        let kept = load(&mut b).and_then(|n| Kept::read(&b[..n.min(b.len())])).unwrap_or_default();
        Game {
            state: State::Title,
            age: 0,
            tick: 0,
            run: Run::nowhere(),
            making: None,
            kept,
            packing: None,
            since: 0,
            past: None,
            opened: None,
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
            map: true,
            hint: 0,
            seen: 0,
            falling: 0,
            turn: 0.0,
            asked: false,
            mold: None,
            hand: None,
            crew: None,
            table: Table::default(),
            again: 0,
            visit: Visit::No,
        }
    }

    fn demo(&mut self, depth: Option<u32>) {
        let seed = random() as u32;
        let depth = depth.unwrap_or((seed >> 20) % 6);
        let mut h = crate::bot::veteran(depth.max(1), seed);
        log!("SEED {depth} {seed}");
        // Above ground, in any of the lands at any hour.
        let mut seed = seed & 0xFFFF;
        if depth == 0 {
            h.time = random() as u32 % crate::sky::DAY;
            seed = within_land(seed, (random() as u32 >> 9) as usize % ALL.len());
        }
        self.make(h, depth, seed);
    }

    /// Begins to make a layer. Until it is there one looks at a curtain.
    pub(crate) fn make(&mut self, hero: Hero, depth: u32, seed: u32) {
        // The old layer makes room for it: two at once would be too much.
        let old = match self.making.take() {
            Some((m, _, _)) => m.stop(),
            None => std::mem::replace(&mut self.run, Run::nowhere()).site.w,
        };
        self.making = Some((Making::new(depth, seed, old), hero, seed));
        self.scene.ready = 0.0;
        (self.mold, self.hand, self.crew) = (None, None, None);
        self.falling = 0;
        self.seen = 0;
        (self.packing, self.since) = (None, 0);
    }

    /// Goes on with whatever has to be there before anything is seen.
    pub(crate) fn prepare(&mut self) {
        self.held_off = true;
        if self.making.is_none() {
            self.scene.refresh(&mut self.run);
        }
        self.make_on();
    }

    pub(crate) fn make_on(&mut self) {
        let Some((m, _, _)) = &mut self.making else { return };
        if let Some(b) = self.past.take() {
            // This takes a while, so nothing else is done along with it.
            self.opened = Past::open(&b);
            return;
        }
        if let Some(made) = m.go_on() {
            let (m, hero, seed) = self.making.take().unwrap();
            let mold = Mold::of(&made);
            self.run = match self.hand.take() {
                Some(h) => h.take_new(made, &mold),
                None => Run::as_left(hero, m.depth, seed, made, self.opened.take().as_ref()),
            };
            self.mold = Some(mold);
            if let Some(c) = self.crew.take() {
                self.run.muster(c);
            }
            // With others it says so along with their keys.
            self.run.first = self.kept.first && self.state == State::Play && !self.table.on && self.visit == Visit::No;
            self.enter();
        }
    }

    /// A run was put in place: everything that follows it starts afresh.
    fn enter(&mut self) {
        (self.yaw, self.pitch) = (self.run.yaw, self.run.pitch);
        self.scene.reset(&self.run);
        self.hud.clear();
        self.bot = Bot::default();
        self.seen = 0;
        self.falling = 0;
    }

    pub(crate) fn go(&mut self, s: State) {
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

    pub(crate) fn start(&mut self, hero: Hero, depth: u32, seed: u32) {
        self.kept.best = self.kept.best.max(depth);
        self.kept.class = hero.class as u32;
        self.kept.run = Some((seed, depth, hero.clone()));
        self.kept.place = None;
        (self.past, self.opened) = (None, None);
        self.keep();
        self.go(State::Play);
        self.make(hero, depth, seed);
    }

    /// Goes on with a run from where it was left.
    fn resume(&mut self, hero: Hero, depth: u32, seed: u32) {
        let place = self.kept.place.take();
        self.go(State::Play);
        self.make(hero, depth, seed);
        self.past = place.clone();
        self.opened = None;
        self.kept.place = place;
    }

    /// Writes down where everything is, some of it each tick. True once it is
    /// done, or can't be done now.
    pub(crate) fn jot(&mut self, chunks: usize) -> bool {
        if self.scene.ready < 1.0 {
            return true;
        }
        if self.packing.is_none() {
            if !self.run.at_peace() {
                return true;
            }
            let mut h = self.run.hero.clone();
            h.realm.note(self.run.chart());
            self.packing = Some((Packer::new(&self.run), h));
            return false;
        }
        if self.packing.as_mut().is_some_and(|p| !p.0.go_on(&self.run.site.w, chunks)) {
            return false;
        }
        if let Some((p, h)) = self.packing.take() {
            self.kept.run = Some((self.run.seed, self.run.depth, h));
            self.kept.place = Some(p.finish());
            self.keep();
        }
        self.since = 0;
        true
    }

    /// No run is kept any more.
    pub(crate) fn forget(&mut self) {
        (self.kept.run, self.kept.place, self.packing) = (None, None, None);
        self.keep();
    }

    /// The places to go to by waystone, then the draught, then to stay.
    pub(crate) fn stones(&self) -> Vec<(usize, u32)> {
        let r = &self.run;
        r.hero.realm.lit().into_iter().filter(|&t| t != (number(r.seed), r.depth)).collect()
    }
    fn travel_items(&self) -> Vec<String> {
        let mut all: Vec<String> = self.stones().iter().map(|&(l, d)| {
            let s = within_land(self.run.seed, l);
            if d == 0 { title(0, s) } else { format!("{}, {d}: {}", ALL[l].name(), title(d, s)) }
        }).collect();
        all.push(match self.run.draught_price() {
            Ok(n) => format!("A DRAUGHT FOR {n} GOLD"),
            Err(s) => s.into(),
        });
        all.push("STAY HERE".into());
        all
    }
    /// In a run of one's own it is done at once.
    fn travel(&mut self) {
        match self.travel_to() {
            Some(Word::Draught) => {
                if !self.run.buy_draught() {
                    self.run.cue(Cue::Not);
                }
            }
            Some(Word::Travel(land, depth)) => self.go_to(land, depth, Came::Stone),
            _ => {}
        }
    }

    /// Goes through the places. Returns what was picked.
    pub(crate) fn travel_to(&mut self) -> Option<Word> {
        let n = self.travel_items().len();
        let from = travel_from(n, self.hover);
        let yes = self.pick(n, 1, |p| menu_at(p.0, p.1, TRAVEL_TOP, TRAVEL.min(n)).map(|k| k + from));
        if self.age > 8 && (self.back() || keyp(letter('E'))) || yes && self.hover == n - 1 {
            self.go(State::Play);
            return None;
        }
        if yes && self.hover == n - 2 {
            return Some(Word::Draught);
        }
        yes.then(|| {
            let (land, depth) = self.stones()[self.hover];
            Word::Travel(land, depth)
        })
    }

    pub(crate) fn anew(&mut self, class: Class) {
        self.hint = 0;
        self.start(Hero::new(class), 0, random() as u32 & 0xFF_FFFF);
    }

    // ------------------------------------------------------------------ keys

    pub(crate) fn confirm_key(&self) -> bool {
        keyp(keys::ENTER) || keyp(keys::SPACE) || keyp(letter('Z')) || self.pad.hit(BTN_A) || self.pad.hit(START)
    }
    fn confirm(&self) -> bool {
        mouse_pressed() & MOUSE_LEFT != 0 || self.confirm_key()
    }
    pub(crate) fn back(&self) -> bool {
        keyp(keys::ESCAPE) || keyp(letter('P')) || self.pad.hit(BTN_B)
    }

    /// Steps through a list, by keys or by pointing. True if one was picked.
    /// With `wide`, that many stand side by side.
    pub(crate) fn pick(&mut self, n: usize, wide: usize, over: impl Fn((i32, i32)) -> Option<usize>) -> bool {
        let was = self.hover;
        let less = |b: u32, c: char| btnp(b) || keyp(letter(c));
        let row = if wide > 1 { wide } else { 1 };
        if less(UP, 'W') {
            self.hover = (self.hover + n - row) % n;
        }
        if less(DOWN, 'S') {
            self.hover = (self.hover + row) % n;
        }
        if wide > 1 && less(LEFT, 'A') {
            self.hover = (self.hover + n - 1) % n;
        }
        if wide > 1 && less(RIGHT, 'D') {
            self.hover = (self.hover + 1) % n;
        }
        let at = mouse();
        let on = over(at);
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

    pub(crate) fn play_input(&mut self) -> Input {
        let p = self.pad;
        if mouse_grabbed() {
            let (dx, dy) = mouse_delta();
            // A bow that is drawn is aimed with a steadier hand.
            let k = 0.0024 * self.kept.speed * (1.0 - 0.35 * self.run.arm.draw);
            self.yaw += dx * k;
            self.pitch += dy * k * if self.kept.upside { 1.0 } else { -1.0 };
        }
        // Without a mouse: the arrows turn, and with Y held they look up and down.
        let look = p.held(BTN_Y) || key(keys::CTRL);
        let axis = |a: bool, b: bool| b as i32 as f32 - a as i32 as f32;
        let to = axis(btn(LEFT), btn(RIGHT));
        self.turn += (to * 0.055 - self.turn) * 0.3;
        self.yaw += self.turn;
        let tilt = axis(btn(DOWN), btn(UP));
        if look {
            self.pitch += tilt * 0.035;
        }
        self.pitch = self.pitch.clamp(-1.45, 1.4);
        let (click, pressed) = if mouse_grabbed() { (mouse_buttons(), mouse_pressed()) } else { (0, 0) };
        let mut i = Input {
            ahead: (axis(key(letter('S')), key(letter('W'))) + if look { 0.0 } else { tilt }).clamp(-1.0, 1.0),
            side: axis(key(letter('A')), key(letter('D'))),
            yaw: self.yaw,
            pitch: self.pitch,
            jump: key(keys::SPACE) || p.held(BTN_A),
            dodge: key(keys::SHIFT) || key(letter('C')) || !look && p.held(BTN_B),
            strike: click & MOUSE_LEFT != 0 || key(letter('Z')) || !look && p.held(BTN_X),
            special: click & MOUSE_RIGHT != 0 || key(letter('X')) || look && p.held(BTN_X),
            tool: keyp(letter('F')) || keyp(letter('Q')) || pressed & MOUSE_MIDDLE != 0 || !look && p.hit(SELECT),
            swap: keyp(letter('R')) || mouse_grabbed() && mouse_wheel() != 0 || look && p.hit(SELECT),
            take: keyp(letter('E')) || look && p.hit(BTN_B),
            hold: key(letter('E')) || look && p.held(BTN_B),
            away: false,
            first: self.kept.first,
            leave: false,
            pick: None,
        };
        if self.held_off {
            self.held_off = i.strike || i.jump || i.special;
            (i.strike, i.jump, i.special) = (false, false, false);
        }
        i
    }

    // ---------------------------------------------------------------- a tick

    pub fn update(&mut self) {
        self.tick += 1;
        self.age += 1;
        self.pad.look();
        self.open_the_door();
        if self.visit() {
            return;
        }
        if self.tick == 1 {
            // Not at once: room for a world takes long to clear.
            self.demo(None);
        }
        self.sound.music = self.kept.music;
        if self.is_shared() {
            self.update_together();
            return self.hum();
        }
        self.alone_again();
        if self.again > 0 {
            self.again -= 1;
            if self.again == 0 {
                return self.anew(CLASSES[self.kept.class as usize % CLASSES.len()]);
            }
        }
        // While a layer is made there is nothing to do but wait.
        if self.scene.ready < 1.0 {
            self.prepare();
        }
        match self.state {
            State::Title => self.title(),
            State::Classes => self.classes(),
            State::Paused => self.paused(),
            State::Watch => {
                if self.age > 20 && (self.confirm() || self.back() || self.pad.down != 0) {
                    return self.go(State::Title);
                }
                self.watched();
            }
            State::Play => self.play(),
            State::Travel => self.travel(),
        }
        self.hum();
    }

    /// Music, by how much is going on.
    fn hum(&mut self) {
        let r = &self.run;
        let heat = r.foes.iter().filter(|f| f.awake).map(|f| if f.kind.boss() { 1.0 } else { 0.22 }).sum::<f32>().min(1.0);
        self.sound.tick(r.depth, if matches!(self.state, State::Paused | State::Travel) { 0.0 } else { heat }, r.boss().is_some());
    }

    fn step(&mut self, i: &Input) {
        if self.scene.ready < 1.0 {
            return;
        }
        self.seen += 1;
        self.run.tick(i);
        let loud = matches!(self.state, State::Play | State::Watch);
        for c in &std::mem::take(&mut self.run.cues) {
            self.asked |= matches!(c, Cue::Stone);
            self.scene.cue(&self.run, c);
            if loud {
                self.sound.cue(&self.run, c);
                self.hud.cue(c);
            }
        }
        self.scene.tick(&mut self.run);
        self.hud.tick(&self.run);
        self.scene.refresh(&mut self.run);
    }

    /// Lets the bot play on.
    fn watched(&mut self) {
        if self.scene.ready < 1.0 {
            return;
        }
        let i = self.bot.play(&mut self.run);
        self.step(&i);
        (self.yaw, self.pitch) = (self.run.yaw, self.run.pitch);
        let next = match self.run.phase {
            Phase::Dead(t) => t > 200,
            Phase::Won(t) => t > 400,
            Phase::Down | Phase::Over(_) => true,
            Phase::Play => self.run.tick > 60 * 240,
        };
        if next {
            self.demo(None);
        }
    }

    fn title_items(&self) -> Vec<String> {
        let mut all = Vec::new();
        if let Some((seed, depth, h)) = &self.kept.run {
            let at = if *depth == 0 { crate::atlas::title(0, *seed) } else { format!("LAYER {depth}") };
            all.push(format!("GO ON: {}, {at}", h.class.stats().name));
        }
        all.extend(["SET OUT".into(), "WATCH A BOT".into()]);
        all
    }

    fn title(&mut self) {
        self.watched();
        let n = self.title_items().len();
        let yes = self.pick(n, 1, |p| menu_at(p.0, p.1, 150, n));
        // A look round one of the layers, or a run that begins there.
        if let Some(d) = (0..=9u32).find(|d| keyp(letter('0') + d)) {
            self.go(State::Watch);
            return self.demo(Some(d));
        }
        if keyp(letter('B')) || yes && self.hover == n - 1 {
            return self.go(State::Watch);
        }
        if yes {
            if self.hover == n - 2 {
                self.go(State::Classes);
                self.hover = self.kept.class as usize;
            } else if let Some((seed, depth, h)) = self.kept.run.clone() {
                self.hint = if depth > 1 || h.realm.charts.len() > 1 { HINTS.len() } else { 0 };
                self.resume(h, depth, seed);
            }
        }
    }

    fn classes(&mut self) {
        self.watched();
        let yes = self.pick(9, 3, |p| (0..9).find(|&n| within(class_card(n), p)));
        if self.back() {
            return self.go(State::Title);
        }
        if yes {
            self.anew(CLASSES[self.hover]);
        }
    }

    fn pause_items(&self) -> Vec<String> {
        let k = &self.kept;
        let mut all = vec![
            "GO ON".into(),
            format!("MOUSE SPEED {:.1}", k.speed),
            format!("UP AND DOWN: {}", if k.upside { "FLIPPED" } else { "AS USUAL" }),
            format!("SEEN FROM: {}", if self.run.first { "OWN EYES" } else { "BEHIND" }),
            format!("MUSIC: {}", if k.music { "ON" } else { "OFF" }),
            "GIVE UP THIS RUN".into(),
            "TO THE TITLE".into(),
        ];
        if self.is_guest() {
            // The run is somebody else's.
            all.truncate(5);
        }
        all
    }

    fn eyes(&mut self) {
        self.kept.first = !self.kept.first;
        if !self.table.on {
            self.run.first = self.kept.first;
        }
        self.keep();
    }

    pub(crate) fn paused(&mut self) {
        // The moment is written down while nothing moves.
        let was = self.run.turn();
        self.run.face(0);
        if self.is_guest() {
            self.since = 0;
        } else if self.age == 1 {
            (self.packing, self.since) = (None, 1);
        }
        if self.since > 0 {
            self.jot(48);
        }
        self.run.face(was);
        let n = self.pause_items().len();
        let yes = self.pick(n, 1, |p| menu_at(p.0, p.1, 40, n));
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
            3 if turned => self.eyes(),
            4 if turned => {
                self.kept.music = !self.kept.music;
                self.keep();
            }
            5 if yes => {
                self.forget();
                return self.go(State::Title);
            }
            6 if yes => {
                // It goes on from right here, some other time.
                self.run.face(0);
                while !self.jot(64) {}
                return self.go(State::Title);
            }
            _ => {}
        }
        if self.age > 8 && self.back() {
            self.go(State::Play);
        }
    }

    pub(crate) fn view_keys(&mut self) {
        if keyp(letter('V')) {
            self.eyes();
        }
        if keyp(keys::TAB) || keyp(letter('M')) {
            self.map = !self.map;
        }
    }

    fn play(&mut self) {
        if self.scene.ready < 1.0 {
            return;
        }
        // Esc lets go of the mouse, and that is a pause.
        let lost = self.grabbed && !mouse_grabbed();
        self.grabbed = mouse_grabbed();
        let mut i = Input { yaw: self.yaw, pitch: self.pitch, first: self.kept.first, ..Input::default() };
        match self.run.phase {
            Phase::Play => {
                if self.run.cards.is_some() && keyp(letter('P')) {
                    // Back from the cards, not into the menu.
                    self.run.cards = None;
                } else if lost || keyp(keys::ESCAPE) || keyp(letter('P')) || self.pad.hit(START) || keyp(keys::ENTER) && self.run.cards.is_none() {
                    return self.go(State::Paused);
                }
                if self.run.cards.is_some() {
                    i.pick = self.choose();
                    i.leave = self.age > 8 && i.pick.is_none() && (keyp(letter('E')) || keyp(keys::BACKSPACE) || self.pad.hit(BTN_B));
                } else {
                    self.view_keys();
                    i = self.play_input();
                }
                if self.seen % 420 == 419 && self.hint < HINTS.len() {
                    self.hint += 1;
                }
            }
            p @ (Phase::Down | Phase::Over(_)) => {
                self.falling += 1;
                if self.falling >= 24 {
                    return self.next(p);
                }
            }
            Phase::Dead(t) => {
                if t == 0 {
                    self.forget();
                }
                if t > 80 && self.confirm() {
                    let class = self.run.hero.class;
                    return self.anew(class);
                }
                if t > 20 && self.back() {
                    return self.go(State::Title);
                }
            }
            Phase::Won(t) => {
                if t == 0 {
                    self.kept.wins += 1;
                    self.forget();
                }
                if t > 150 && (keyp(letter('E')) || self.pad.hit(BTN_B)) {
                    self.run.phase = Phase::Play;
                } else if t > 150 && self.confirm_key() {
                    return self.go(State::Title);
                }
            }
        }
        self.step(&i);
        self.since += 1;
        if self.since > KEEPS && self.run.phase == Phase::Play {
            self.jot(12);
        }
        if self.asked {
            self.asked = false;
            return self.go(State::Travel);
        }
        if self.run.phase != Phase::Play {
            (self.yaw, self.pitch) = (self.run.yaw, self.run.pitch);
        }
    }

    /// Which card, once one is taken. The mouse is held just now, so it moves a
    /// choice and doesn't point.
    pub(crate) fn choose(&mut self) -> Option<usize> {
        let c = &mut self.hud.chosen;
        *c = (*c).min(2);
        let was = *c;
        if btnp(LEFT) || keyp(letter('A')) {
            *c = (*c + 2) % 3;
        }
        if btnp(RIGHT) || keyp(letter('D')) {
            *c = (*c + 1) % 3;
        }
        if mouse_grabbed() {
            self.turn += mouse_delta().0;
            if self.turn.abs() > 46.0 {
                *c = if self.turn > 0.0 { (*c + 1).min(2) } else { c.saturating_sub(1) };
                self.turn = 0.0;
            }
        }
        if *c != was {
            self.sound.menu(false);
        }
        let c = *c;
        let direct = (0..3).find(|&k| keyp(letter('1') + k as u32));
        let clicked = mouse_grabbed() && mouse_pressed() & MOUSE_LEFT != 0;
        let yes = direct.or((clicked || self.confirm_key()).then_some(c));
        if yes.is_some() {
            self.sound.menu(true);
            self.turn = 0.0;
            self.held_off = true;
            self.hud.chosen = 1;
        }
        yes
    }

    pub fn draw(&mut self) {
        // One turns one's own head at once, whatever the others know of it.
        let told = (self.run.yaw, self.run.pitch, self.run.first);
        if self.table.on && self.making.is_none() && self.run.turn_of(self.table.me).is_some_and(|t| self.run.is_up(t)) {
            (self.run.yaw, self.run.pitch, self.run.first) = (self.yaw, self.pitch, self.kept.first);
        }
        let mut ahead = self.table.ahead.take();
        if let Some(a) = &mut ahead {
            self.run.trade_ahead(a);
        }
        self.scene.draw(&mut self.run);
        if let Some(a) = &mut ahead {
            self.run.trade_ahead(a);
        }
        self.table.ahead = ahead;
        (self.run.yaw, self.run.pitch, self.run.first) = told;
        let waits = self.scene.ready < 1.0;
        match self.state {
            State::Title => {
                let items = self.title_items();
                return self.hud.title(self.tick, &items, self.hover, &self.kept);
            }
            State::Classes => return self.hud.classes(self.hover, self.tick),
            State::Travel => {
                self.draw_together();
                let items = self.travel_items();
                return self.hud.travel(&self.run, &items, self.hover, self.tick);
            }
            State::Paused => {
                let items = self.pause_items();
                return self.hud.pause(&self.run, &items, self.hover, self.tick);
            }
            _ => {}
        }
        if waits {
            let (depth, seed) = self.making.as_ref().map_or((self.run.depth, self.run.seed), |m| (m.0.depth, m.0.seed));
            return self.hud.curtain(1.0, depth, seed, self.tick);
        }
        if self.table.on && self.run.turn_of(self.table.me).is_none() {
            return self.hud.classes(self.hover, self.tick);
        }
        let t = self.table.over;
        match self.run.phase {
            Phase::Dead(_) if self.table.on && !self.run.is_lost() => {
                self.hud.play(&self.run, &self.scene, self.tick, false);
            }
            Phase::Dead(_) if self.table.on && self.is_guest() => {
                self.hud.dead(&self.run, t.min(79));
                await_host(156);
            }
            Phase::Won(_) if self.table.on && self.is_guest() => {
                self.hud.won(&self.run, t.min(149));
                await_host(170);
            }
            Phase::Play | Phase::Down | Phase::Over(_) => {
                self.hud.play(&self.run, &self.scene, self.tick, self.map);
                if self.state == State::Watch && self.age < 240 {
                    self.hud.hint("A BOT IS PLAYING. PRESS SOMETHING TO GO BACK");
                } else if self.state == State::Play && self.run.cards.is_none() && self.seen > 40 {
                    if let Some(h) = HINTS.get(self.hint) {
                        self.hud.hint(h);
                    }
                }
            }
            Phase::Dead(t) => self.hud.dead(&self.run, t),
            Phase::Won(t) => self.hud.won(&self.run, t),
        }
        self.draw_together();
        let falling = self.falling.max(self.table.falling());
        if falling > 0 {
            let (d, s) = match self.run.leaves().unwrap_or(self.run.phase) {
                Phase::Over(d) => (0, within_land(self.run.seed, (number(self.run.seed) as i32 + d) as usize)),
                _ => (self.run.depth + 1, self.run.seed),
            };
            self.hud.curtain(falling as f32 / 24.0, d, s, self.tick);
        } else if self.seen < 30 {
            self.hud.curtain(1.0 - self.seen as f32 / 30.0, self.run.depth, self.run.seed, self.tick);
        }
    }
}
