//! What the player sees and hears: screens, camera, light, sprites and sound.

use crate::art::{self, Pic};
use crate::bot::{Bot, Choice};
use crate::cells::*;
use crate::gen::{Prop, Works, FOES, ROOM_H, ROOM_W};
use crate::sfx::{self, Sfx};
use crate::hud::*;
use crate::room_art::RoomArt;
use crate::room_view::ambient;
use crate::sim::*;
use crate::world::Fx;
use lumen_sdk::*;

pub const W: i32 = 384;
pub const H: i32 = 216;

pub const PAPER: u32 = 0xF4E9D0FF;
pub const DIM: u32 = 0x9A90A8FF;
pub const GOLD: u32 = 0xFFD35AFF;
pub const BLOOD_RED: u32 = 0xD8434AFF;

/// Light is worked out per block, a few blocks past the screen's edges.
const LW: usize = (W / BLOCK) as usize + 8;
const LH: usize = (H / BLOCK) as usize + 8;

/// The memory of a slice of pixels, for the console to read.
pub fn bytes(px: &[u32]) -> &[u8] {
    // SAFETY: any u32 is four valid bytes, and u8 has no alignment.
    unsafe { core::slice::from_raw_parts(px.as_ptr() as *const u8, px.len() * 4) }
}

pub fn image(p: &Pic) -> Image<'_> {
    Image::new(bytes(&p.px), 32, p.w, p.h)
}

/// A colour as image pixels hold it.
pub const fn texel(c: u32) -> u32 {
    c.swap_bytes()
}

pub enum Screen {
    Title,
    Run(Box<Run>),
}

pub struct Game {
    pub screen: Screen,
    pub pick: usize,
    /// Plays instead of the player, for whoever watches.
    pub demo: Option<Bot>,
    /// The first floor of a run about to start.
    pub works: Option<Works>,
    /// The card it is about to take.
    want: Choice,
    pub t: u32,
    pub cam: (f32, f32),
    pub shake: f32,
    pub sfx: Sfx,
    /// The title's sandbox.
    pub sand: Box<Grid>,
    pub players: Vec<Vec<Pic>>,
    pub weapons: Vec<Pic>,
    pub foes: Vec<Vec<Pic>>,
    /// What foes hold, and throw.
    pub gear: [Pic; crate::art_foes::GEAR],
    pub keg: Pic,
    pub potion: Pic,
    pub torch: Pic,
    /// Back walls, sites and tools.
    pub rooms: RoomArt,
    /// The white streak behind a blade, and a soft round glow.
    pub streak: Pic,
    pub glow: Pic,
    pub light: Vec<[f32; 3]>,
    pub light_px: Vec<u32>,
    /// The block the light map starts at.
    pub light_at: (i32, i32),
    pub choice: usize,
    pub over: u32,
    pub map: bool,
    /// Whether the mouse has been used to aim lately.
    pub mouse: bool,
    pub paused: bool,
    pub best: Best,
    /// Damage numbers in the air.
    pub pops: Vec<Pop>,
    /// Sparks and blasts still fading.
    pub flashes: Vec<Flash>,
    /// Something to tell the player, and for how long it has been up.
    pub toast: Option<(&'static str, i32)>,
    pub icons: Vec<Pic>,
}

pub struct Pop {
    pub x: f32,
    pub y: f32,
    pub n: i32,
    pub t: i32,
    pub harm: Harm,
}

pub struct Flash {
    pub what: Cue,
    pub t: i32,
    pub life: i32,
}

/// What is kept between sessions.
#[derive(Clone, Copy, Default)]
pub struct Best {
    pub depth: u32,
    pub gold: u32,
    pub wins: u32,
}

impl Best {
    fn load() -> Best {
        let mut b = [0u8; 16];
        if load(&mut b) != Some(16) || &b[..4] != b"RBL1" {
            return Best::default();
        }
        let n = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        Best { depth: n(4), gold: n(8), wins: n(12) }
    }
    fn save(&self) {
        let mut b = *b"RBL1............";
        for (i, v) in [self.depth, self.gold, self.wins].into_iter().enumerate() {
            b[4 + i * 4..8 + i * 4].copy_from_slice(&v.to_le_bytes());
        }
        save(&b);
    }
}

const LETTERS: [[u8; 5]; 5] = [
    [0b11110, 0b10001, 0b11110, 0b10010, 0b10001], // R
    [0b10001, 0b10001, 0b10001, 0b10001, 0b01110], // U
    [0b11110, 0b10001, 0b11110, 0b10001, 0b11110], // B
    [0b10000, 0b10000, 0b10000, 0b10000, 0b11111], // L
    [0b11111, 0b10000, 0b11110, 0b10000, 0b11111], // E
];
/// Where the title's sandbox starts, clear of the grid's resting edge.
pub const TX: i32 = 24;
pub const TY: i32 = 24;

fn title_sand() -> Box<Grid> {
    let mut g = Box::new(Grid::new());
    for (i, l) in [0usize, 1, 2, 2, 3, 4].into_iter().enumerate() {
        for (row, bits) in LETTERS[l].iter().enumerate() {
            for col in (0..5).filter(|c| bits & (16 >> c) != 0) {
                let (x, y) = (TX + 60 + i as i32 * 46 + col * 7, TY + 34 + row as i32 * 8);
                for yy in y..y + 8 {
                    for xx in x..x + 7 {
                        g.set(xx, yy, cell(STONE, crate::gen::shade(STONE, xx, yy)));
                    }
                }
            }
        }
    }
    g
}

impl Game {
    pub fn new() -> Game {
        let streak = (0..64).map(|i| {
            let (u, v) = (i % 16, i / 16);
            texel(rgba(255, 255, 255, (u * u * 255 / 225 * [2, 5, 9, 14][v as usize] / 14) as u8))
        });
        let glow = (0..32 * 32).map(|i| {
            let (x, y) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 15.5);
            let d = (1.0 - (x * x + y * y).sqrt() / 16.0).max(0.0);
            texel(rgba(255, 255, 255, (d * d * 255.0) as u8))
        });
        Game {
            screen: Screen::Title,
            pick: 0,
            demo: None,
            works: None,
            want: Choice::Leave,
            t: 0,
            cam: (0.0, 0.0),
            shake: 0.0,
            sfx: Sfx::default(),
            sand: title_sand(),
            players: CLASSES.iter().map(|&c| art::player(c)).collect(),
            weapons: CLASSES.iter().map(|&c| art::weapon(c)).collect(),
            foes: FOES.iter().map(|&f| art::foe(f)).collect(),
            gear: crate::art_foes::gear(),
            keg: crate::art_foes::prop(Prop::Keg),
            potion: art::pic(&art::POTION, (0, 0)),
            torch: art::pic(&art::TORCH, (0, 0)),
            rooms: RoomArt::new(),
            streak: Pic { w: 16, h: 4, px: streak.collect() },
            glow: Pic { w: 32, h: 32, px: glow.collect() },
            light: vec![[0.0; 3]; LW * LH],
            light_px: vec![0; LW * LH],
            light_at: (i32::MIN / 2, 0),
            choice: 0,
            over: 0,
            map: true,
            mouse: false,
            paused: false,
            best: Best::load(),
            pops: Vec::new(),
            flashes: Vec::new(),
            toast: None,
            icons: crate::icons::all(),
        }
    }

    // ---------------------------------------------------------------- update

    pub fn update(&mut self) {
        self.t += 1;
        self.sfx.tick();
        let click = mouse_pressed() & MOUSE_LEFT != 0;
        let ok = btnp(BTN_A) || btnp(START) || keyp(keys::ENTER) || keyp(b'J' as u32);
        let left = btnp(LEFT_PAD) || keyp(b'A' as u32);
        let right = btnp(RIGHT_PAD) || keyp(b'D' as u32);
        let mut next = None;
        // A run about to start waits for its first floor.
        if let Some(works) = &mut self.works {
            if works.go_on() || works.go_on() {
                let mut run = Run::on(self.works.take().unwrap().finish(), CLASSES[self.pick]);
                run.patient = true;
                let (x, y) = run.p.a.mid();
                self.cam = frame_on(&run, x, y);
                self.pops.clear();
                self.flashes.clear();
                self.toast = None;
                (self.over, self.paused) = (0, false);
                self.screen = Screen::Run(Box::new(run));
            }
            return;
        }
        match &mut self.screen {
            Screen::Title => {
                self.sand_rain();
                let over = tile_at(mouse());
                let n = CLASSES.len();
                let old = self.pick;
                if left {
                    self.pick = (self.pick + n - 1) % n;
                }
                if right {
                    self.pick = (self.pick + 1) % n;
                }
                if let Some(i) = over.filter(|_| mouse_delta() != (0.0, 0.0) || click) {
                    self.pick = i;
                }
                if old != self.pick {
                    self.sfx.play(2, sfx::MOVE);
                }
                let watch = keyp(b'B' as u32) || btnp(SELECT) || (click && on_watch(mouse()));
                if watch || ok || (click && over.is_some()) {
                    self.demo = watch.then(|| Bot::new(true));
                    self.sfx.play(2, sfx::PICK);
                    self.mouse = mouse_inside();
                    self.works = Some(Run::first(random()));
                }
            }
            // Any key ends a demo.
            Screen::Run(_) if self.demo.is_some() && (ok || click || keyp(b'B' as u32) || keyp(b'E' as u32) || btnp(BTN_B)) => {
                self.demo = None;
                self.sfx.play(2, sfx::MOVE);
                next = Some(Screen::Title);
            }
            Screen::Run(run) => {
                if keyp(b'M' as u32) || btnp(SELECT) {
                    self.map = !self.map;
                }
                if keyp(b'P' as u32) && run.state == State::Play {
                    self.paused = !self.paused;
                }
                match run.state {
                    State::Choose(_) if self.demo.is_some() => {
                        self.over += 1;
                        let bot = self.demo.as_mut().unwrap();
                        // Time to read the cards, then to see which it takes.
                        if self.over == 60 {
                            self.want = bot.choose(run);
                            if let Choice::Take(i) = self.want {
                                self.choice = i;
                            }
                        } else if self.over > 130 {
                            let floor = run.depth;
                            let took = matches!(self.want, Choice::Take(i) if run.choose(i));
                            if !took && !run.leave() {
                                run.choose(0);
                            }
                            self.sfx.play(2, if run.depth != floor { sfx::DESCEND } else { sfx::PICK });
                            (self.over, self.choice) = (0, 0);
                        }
                    }
                    State::Choose(pick) => {
                        self.over += 1;
                        let n = slots(&pick) as usize;
                        let over = card_at(mouse(), n as i32);
                        let old = self.choice;
                        if left {
                            self.choice = (self.choice + n - 1) % n;
                        }
                        if right {
                            self.choice = (self.choice + 1) % n;
                        }
                        if let Some(i) = over.filter(|_| mouse_delta() != (0.0, 0.0) || click) {
                            self.choice = i;
                        }
                        if old != self.choice {
                            self.sfx.play(2, sfx::MOVE);
                        }
                        if keyp(b'H' as u32) || btnp(BTN_B) {
                            let bought = run.buy_draught();
                            self.sfx.play(2, if bought { sfx::HEAL } else { sfx::NO });
                        }
                        // A moment's pause, so a held attack doesn't choose.
                        let out = keyp(b'E' as u32) || mouse_pressed() & MOUSE_RIGHT != 0;
                        if self.over > 8 && out && run.leave() {
                            self.sfx.play(2, sfx::MOVE);
                        } else if self.over > 20 && (ok || (click && over.is_some())) {
                            let floor = run.depth;
                            if run.choose(self.choice) {
                                let down = run.depth != floor;
                                self.sfx.play(2, if down { sfx::DESCEND } else { sfx::PICK });
                                if down {
                                    self.choice = 0;
                                }
                                self.over = 0;
                            } else {
                                self.sfx.play(2, sfx::NO);
                            }
                        }
                    }
                    State::Down => {
                        // Two rooms a frame, and the last of it by itself.
                        if run.dig() || run.dig() {
                            let (x, y) = run.p.a.mid();
                            self.cam = frame_on(run, x, y);
                            self.pops.clear();
                            self.flashes.clear();
                            self.over = 0;
                        }
                    }
                    State::Dead | State::Won => {
                        self.over += 1;
                        if self.over == 1 && self.demo.is_none() {
                            let b = &mut self.best;
                            b.depth = b.depth.max(run.depth as u32);
                            b.gold = b.gold.max(run.p.gold);
                            b.wins += (run.state == State::Won) as u32;
                            b.save();
                        }
                        run.tick(&Input::default());
                        if self.over > 300 && self.demo.is_some() {
                            // On with the next class.
                            self.pick = (self.pick + 1) % CLASSES.len();
                            self.demo = Some(Bot::new(true));
                            self.works = Some(Run::first(random()));
                        } else if self.over > 70 && (ok || click) {
                            next = Some(Screen::Title);
                        }
                    }
                    State::Play if self.paused => {}
                    State::Play => {
                        if mouse_delta() != (0.0, 0.0) || click {
                            self.mouse = mouse_inside();
                        }
                        if self.demo.is_some() {
                            // Nobody wants to watch a bot that has lost its way.
                            self.over += 1;
                            if self.over > 60 * 180 {
                                self.demo = Some(Bot::new(true));
                                self.works = Some(Run::first(random()));
                                return;
                            }
                        }
                        let inp = match &mut self.demo {
                            Some(bot) => bot.think(run),
                            None => read_input(self.cam, self.mouse),
                        };
                        run.view = Some((self.cam.0 + W as f32 / 2.0, self.cam.1 + H as f32 / 2.0));
                        run.tick(&inp);
                        if matches!(run.state, State::Choose(_)) {
                            (self.over, self.choice) = (0, 0);
                        }
                        // Look a little ahead of the player, towards the aim.
                        let (x, y) = run.p.a.mid();
                        let look = match inp.aim {
                            Some((ax, ay)) => ((ax - x).clamp(-150.0, 150.0) * 0.13, (ay - y).clamp(-100.0, 100.0) * 0.13),
                            None => (run.p.a.face * 14.0, 0.0),
                        };
                        let to = frame_on(run, x + look.0, y + look.1);
                        self.cam.0 += (to.0 - self.cam.0) * 0.14;
                        self.cam.1 += (to.1 - self.cam.1) * 0.14;
                    }
                }
                self.react();
                // Said once: nothing clears these while the game waits.
                if let Screen::Run(run) = &mut self.screen {
                    run.cues.clear();
                    run.fx.clear();
                }
            }
        }
        if let Some(s) = next {
            self.screen = s;
        }
    }

    fn sand_rain(&mut self) {
        let g = &mut self.sand;
        if !self.t.is_multiple_of(2) {
            return;
        }
        for k in 0..4 {
            let x = TX + 40 + (g.rand() % 300) as i32;
            let m = if (self.t / 500 + k).is_multiple_of(5) { WATER } else { SAND };
            if self.t % 900 < 640 {
                g.set_mat(x, TY - 8, m);
            }
        }
        // Drain at the bottom of the screen, so it never fills up.
        for x in TX - 10..TX + W + 10 {
            if g.mat(x, TY + 92) != EMPTY {
                g.set(x, TY + 92, 0);
            }
        }
        g.step();
    }

    /// Sounds, shakes and numbers for what happened this tick.
    fn react(&mut self) {
        let Screen::Run(run) = &self.screen else { return };
        self.shake *= 0.86;
        let mid = self.cam.0 + W as f32 / 2.0;
        let pan = |x: f32| ((x - mid) / 220.0).clamp(-0.8, 0.8);
        let class = run.p.class as usize;
        let mut harm = Harm::Plain;
        for c in &run.cues {
            match *c {
                Cue::Swing => self.sfx.play(0, sfx::SWINGS[class]),
                Cue::As(h) => harm = h,
                Cue::Special => self.sfx.play(0, sfx::SPECIALS[class]),
                Cue::Hit(x, y, d) => {
                    let hit = if harm == Harm::Crit { sfx::CRIT } else { sfx::HIT };
                    self.sfx.play_bent(1, hit, (-d * 0.1).max(-6.0), pan(x));
                    let whole = d.round().max(1.0) as i32;
                    // Several of a kind at one spot add up; others step aside.
                    let near = |p: &Pop| p.t < 12 && (p.x - x).abs() < 16.0 && (p.y - y).abs() < 24.0;
                    let n = self.pops.iter().filter(|p| near(p)).count() as f32;
                    match self.pops.iter_mut().find(|p| near(p) && p.harm == harm) {
                        Some(p) => (p.n, p.t) = (p.n + whole, p.t.min(4)),
                        None => self.pops.push(Pop { x: x + n * 9.0 - 3.0, y: y - 8.0 - n * 3.0, n: whole, t: 0, harm }),
                    }
                    harm = Harm::Plain;
                    self.shake = self.shake.max((d * 0.08).min(3.0));
                }
                Cue::Kill(x, _) => self.sfx.play_bent(1, sfx::KILL, 0.0, pan(x)),
                Cue::Hurt => {
                    self.sfx.play(0, sfx::HURT);
                    self.shake = self.shake.max(4.0);
                }
                Cue::Die => self.sfx.play(0, sfx::DEATH),
                Cue::Jump => self.sfx.play(0, sfx::JUMP),
                Cue::Land => self.sfx.play(0, sfx::LAND),
                Cue::Dodge => self.sfx.play(0, sfx::DODGE),
                Cue::Coin => self.sfx.play_bent(2, sfx::COIN, (self.t % 5) as f32, 0.0),
                Cue::Heal => self.sfx.play(2, sfx::HEAL),
                Cue::Warn(x, _) => self.sfx.play_bent(1, sfx::WARN, 0.0, pan(x)),
                Cue::Shoot => self.sfx.play(1, sfx::SHOOT),
                Cue::Quake(..) => {
                    self.sfx.play(3, sfx::BOOM);
                    self.shake = 7.0;
                }
                Cue::Block(x, _) => self.sfx.play_bent(1, sfx::CRACK, 14.0, pan(x)),
                Cue::Descend => {}
                Cue::Won => self.sfx.play(2, sfx::WIN),
                Cue::Drip(x, y, d, harm) => self.pops.push(Pop { x: x + 4.0, y: y - 4.0, n: d.round().max(1.0) as i32, t: 10, harm }),
                Cue::Arc(x, ..) => {
                    self.sfx.play_bent(3, sfx::ZAP, (self.t % 5) as f32, pan(x));
                    self.flashes.push(Flash { what: *c, t: 0, life: 9 });
                }
                Cue::Burst(x, _, r, h) => {
                    let which = match h {
                        Harm::Fire => 0,
                        Harm::Frost => 1,
                        Harm::Shock => 2,
                        _ => 3,
                    };
                    let big = r > 13.0;
                    let p = sfx::BURSTS[which];
                    self.sfx.play_bent(if big { 3 } else { 1 }, p, if big { -r * 0.08 } else { 3.0 }, pan(x));
                    self.shake = self.shake.max((r - 13.0).max(0.0) * 0.1);
                    self.flashes.push(Flash { what: *c, t: 0, life: if big { 14 } else { 8 } });
                }
                Cue::Echo(_) => {
                    self.sfx.play_bent(0, sfx::SWINGS[class], 5.0, 0.0);
                    self.flashes.push(Flash { what: *c, t: 0, life: 8 });
                }
                Cue::Cast(e) => self.sfx.play(0, sfx::CASTS[e as usize]),
                Cue::Stick(x, _) => self.sfx.play_bent(1, sfx::STICK, 0.0, pan(x)),
                Cue::Clink | Cue::Swap => self.sfx.play(0, sfx::CLINK),
                Cue::Level => {
                    self.sfx.play(2, sfx::LEVEL);
                    self.toast = Some(("LEVEL UP: ONE MORE BOON AT THE STAIRS", 0));
                }
                Cue::Found(name) => {
                    self.sfx.play(2, sfx::FOUND);
                    self.toast = Some((name, 0));
                }
                Cue::Tool(Tool::Blink) => self.sfx.play(0, sfx::WARP),
                Cue::Tool(_) => self.sfx.play(0, sfx::TOSS),
                Cue::Empty => self.sfx.play(2, sfx::NO),
            }
        }
        for f in &run.fx {
            match *f {
                Fx::Thud(x, y, v) => {
                    if (x - mid).abs() < 260.0 && (y - self.cam.1 - 108.0).abs() < 170.0 {
                        self.sfx.play_bent(3, sfx::THUD, -v * 0.01, pan(x));
                        self.shake = self.shake.max((v - 100.0) * 0.008);
                    }
                }
                Fx::Crack(x, _, n) => {
                    self.sfx.play_bent(3, sfx::CRACK, -(n as f32) * 0.04, pan(x));
                    self.shake = self.shake.max((n as f32 * 0.03).min(3.0));
                }
                Fx::Boom(x, _, _) => {
                    self.sfx.play_bent(3, sfx::BOOM, 0.0, pan(x));
                    self.shake = 8.0;
                }
            }
        }
        for p in &mut self.pops {
            p.t += 1;
        }
        self.pops.retain(|p| p.t < 36);
        for f in &mut self.flashes {
            f.t += 1;
        }
        self.flashes.retain(|f| f.t < f.life);
        self.toast = self.toast.and_then(|(s, t)| (t < 90).then_some((s, t + 1)));
    }

    // ------------------------------------------------------------------ draw

    pub fn draw(&mut self) {
        camera(0, 0);
        match &self.screen {
            Screen::Title => self.draw_title(),
            Screen::Run(_) => {
                self.draw_world();
                self.draw_hud();
                self.draw_demo();
            }
        }
        self.draw_stairs();
        // The pointer: a small cross.
        if mouse_inside() {
            cursor(false);
            let (x, y) = mouse();
            for (dx, dy) in [(-3, 0), (-2, 0), (2, 0), (3, 0), (0, -3), (0, -2), (0, 2), (0, 3)] {
                pset(x + dx, y + dy, PAPER);
            }
        }
    }

    fn draw_world(&mut self) {
        let jolt = |s: u32| ((crate::gen::hash(self.t as i32, 0, s) & 255) as f32 / 127.5 - 1.0) * self.shake;
        let (cx, cy) = ((self.cam.0 + jolt(1)).round() as i32, (self.cam.1 + jolt(2)).round() as i32);
        let t = self.t;
        let Screen::Run(run) = &self.screen else { return };
        cls(0x0A0810FF);

        self.draw_walls(run, cx, cy);
        camera(cx, cy);
        let on_screen = |x: f32, y: f32, m: f32| x > cx as f32 - m && x < (cx + W) as f32 + m && y > cy as f32 - m && y < (cy + H) as f32 + m;

        // The way down.
        let (ex, ey) = run.world.floor.exit_pos();
        if on_screen(ex as f32, ey as f32, 40.0) {
            let open = run.exit_open();
            rrectfill(ex - 15, ey - 36, 30, 52, 12, 0x5A5468FF);
            rrectfill(ex - 11, ey - 32, 22, 48, 9, 0x0C0814FF);
            for i in 0..5 {
                let c = if open { 0x6A8AFF00 } else { 0x80203000 };
                let k = 6.0 + i as f32 * 3.0;
                let m = Xform::translate(-16.0, -16.0).scale(k / 16.0, k / 11.0).rotate(t as f32 * 0.02 * (i + 1) as f32).then_translate(ex as f32, ey as f32 - 15.0);
                image(&self.glow).draw_xf(&m, c | 90, TEX_LINEAR);
            }
        }
        for &(x, y) in &run.torches {
            image(&self.torch).draw(x - 2, y - 4, 0);
        }

        blit_window(&run.world.grid, cx, cy, cx, cy, W, H);
        for b in run.world.bodies.iter().flatten() {
            let p = run.world.place(b);
            if on_screen(p.x, p.y, 60.0) {
                let m = Xform::translate(-b.cx, -b.cy).rotate_by(p.cos, p.sin).then_translate(p.x, p.y);
                Image::new(bytes(&b.px), 32, b.w, b.h).draw_xf(&m, WHITE_TINT, 0);
                if b.prop == Some(Prop::Keg) && t / 16 % 2 == 0 {
                    pset(p.x as i32, p.y as i32, GOLD);
                }
            }
        }
        self.draw_sites(run);
        self.draw_chains(run);
        for m in &run.mobs {
            if on_screen(m.a.x, m.a.y, 50.0) {
                self.draw_mob(m, t);
            }
        }
        self.draw_tricks(run);
        if run.state != State::Dead {
            self.draw_player(run);
        }
        let mut dots = [Point::default(); 128];
        for some in run.world.parts.chunks(dots.len()) {
            for (d, p) in dots.iter_mut().zip(some) {
                *d = Point { x: p.x as i32, y: p.y as i32, c: color((p.c >> 8) as Mat, p.c as u8).swap_bytes() | 0xFF };
            }
            points(&dots[..some.len()]);
        }
        self.shine(cx, cy);
        self.draw_lights(cx, cy);
    }

    /// Darkens the picture by the light map, which is worked out afresh every
    /// other frame: it lies in the world, so it can be a frame old.
    fn shine(&mut self, cx: i32, cy: i32) {
        let (bx, by) = (cx.div_euclid(BLOCK) - 4, cy.div_euclid(BLOCK) - 4);
        let near = (bx - self.light_at.0).abs() <= 2 && (by - self.light_at.1).abs() <= 2;
        if self.t.is_multiple_of(2) || !near {
            self.light_at = (bx, by);
            self.spread_light(bx, by);
        }
        let (bx, by) = self.light_at;
        blend(Blend::Multiply);
        let m = Xform::IDENTITY.scale(BLOCK as f32, BLOCK as f32).then_translate((bx * BLOCK) as f32, (by * BLOCK) as f32);
        Image::new(bytes(&self.light_px), 32, LW as i32, LH as i32).draw_xf(&m, WHITE_TINT, TEX_LINEAR);
        blend(Blend::Alpha);
    }

    /// Works out the light: every glowing block, torch and spell spreads to
    /// its neighbours, dimming a little through air and a lot through walls.
    fn spread_light(&mut self, bx: i32, by: i32) {
        let Screen::Run(run) = &self.screen else { return };
        let g = &run.world.grid;
        let mut fade = [0.0f32; LW * LH];
        for y in 0..LH as i32 {
            for x in 0..LW as i32 {
                let i = y as usize * LW + x as usize;
                let b = ((by + y).rem_euclid(BLOCKS) * BLOCKS + (bx + x).rem_euclid(BLOCKS)) as usize;
                let hot = (g.glow[0][b] as f32 * 0.02).min(1.1);
                let cold = (g.glow[1][b] as f32 * 0.02).min(0.8);
                self.light[i] = [hot + cold * 0.35, hot * 0.6 + cold * 0.75, hot * 0.25 + cold];
                fade[i] = 0.93 - 0.32 * g.dens[b] as f32 / 64.0;
            }
        }
        // A light between blocks is shared out among the four around it.
        let light = &mut self.light;
        let mut add = |x: f32, y: f32, c: [f32; 3]| {
            let (fx, fy) = (x / BLOCK as f32 - 0.5 - bx as f32, y / BLOCK as f32 - 0.5 - by as f32);
            let (ix, iy) = (fx.floor(), fy.floor());
            for (dx, dy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                let (x, y) = (ix as i32 + dx, iy as i32 + dy);
                if x >= 0 && y >= 0 && x < LW as i32 && y < LH as i32 {
                    let k = 1.0 - 0.13 * ((fx - x as f32).abs() + (fy - y as f32).abs());
                    let l = &mut light[y as usize * LW + x as usize];
                    for ch in 0..3 {
                        l[ch] = l[ch].max(c[ch] * k);
                    }
                }
            }
        };
        let (px, py) = run.p.a.mid();
        add(px, py, [0.92, 0.86, 0.8]);
        for (i, &(x, y)) in run.torches.iter().enumerate() {
            let k = 1.0 + 0.07 * math::sin(self.t as f32 * 0.21 + i as f32 * 2.0);
            add(x as f32, y as f32, [1.25 * k, 0.86 * k, 0.5 * k]);
        }
        let (ex, ey) = run.world.floor.exit_pos();
        add(ex as f32, ey as f32 - 16.0, if run.exit_open() { [0.45, 0.55, 1.1] } else { [0.8, 0.2, 0.25] });
        for s in &run.shots {
            add(s.x, s.y, match s.kind {
                _ if s.foe => crate::foe_view::shot_light(s),
                ShotKind::FireArrow | ShotKind::Bolt(Element::Fire) => [1.2, 0.7, 0.3],
                ShotKind::Bolt(Element::Acid) => [0.6, 0.95, 0.3],
                ShotKind::Bolt(Element::Frost) | ShotKind::Crescent => [0.6, 0.8, 1.2],
                ShotKind::Arrow | ShotKind::Flask(_) => [0.35, 0.35, 0.35],
                _ => [0.7, 0.65, 0.5],
            });
        }
        Self::lit_sites(run, &mut add);
        let [r, g, b] = ambient(run.route).map(|v| (v * 255.0) as u32);
        lightmap(light, &fade, &mut self.light_px, LW, r << 16 | g << 8 | b);
    }

    /// A soft round glow. Meant for additive blending.
    pub(crate) fn halo(&self, x: f32, y: f32, r: f32, c: u32) {
        let m = Xform::translate(-16.0, -16.0).scale(r / 16.0, r / 16.0).then_translate(x, y);
        image(&self.glow).draw_xf(&m, c, TEX_LINEAR);
    }

    /// Flames, flying cuts and numbers, drawn over the darkness.
    fn draw_lights(&self, cx: i32, cy: i32) {
        let Screen::Run(run) = &self.screen else { return };
        let halo = |x: f32, y: f32, r: f32, c: u32| {
            if x > cx as f32 - r && x < (cx + W) as f32 + r && y > cy as f32 - r && y < (cy + H) as f32 + r {
                self.halo(x, y, r, c);
            }
        };
        blend(Blend::Add);
        for (i, &(x, y)) in run.torches.iter().enumerate() {
            let k = math::sin(self.t as f32 * 0.21 + i as f32 * 2.0);
            halo(x as f32, y as f32 - 3.0, 22.0 + k, 0xFF902838);
            halo(x as f32 + k * 0.5, y as f32 - 4.0, 4.0, 0xFFD070FF);
        }
        self.draw_portents(run);
        self.glow_sites(run, &halo);
        for s in &run.shots {
            if s.foe {
                self.draw_foe_shot(s);
            } else {
                self.draw_player_shot(s);
            }
        }
        if run.p.quake {
            let (x, y) = run.p.a.mid();
            halo(x, y, 18.0, 0xFFA04080);
        }
        self.draw_sparks(run);
        blend(Blend::Alpha);
        font(FONT_MICRO, 1);
        for &Pop { x, y, n, t, harm } in &self.pops {
            let a = if t < 24 { 255 } else { 255 - (t - 24) * 20 };
            let (x, y) = (x as i32, (y - t as f32 * 0.4) as i32);
            text!(x + 1, y + 1, with_alpha(0x140E1CFF, a as u8), "{n}");
            text!(x, y, with_alpha(crate::player_view::harm_color(harm), a as u8), "{n}");
            if harm == Harm::Crit {
                text!(x + if n > 99 { 12 } else if n > 9 { 8 } else { 4 }, y, with_alpha(GOLD, a as u8), "!");
            }
        }
        self.draw_prompt(run);
    }
}

const LEFT_PAD: u32 = lumen_sdk::LEFT;
const RIGHT_PAD: u32 = lumen_sdk::RIGHT;

/// Reads the controls: WASD and the mouse, or arrows and J K L, or the pad:
/// A jumps, B strikes, X is the special and Y dodges; with down held, X uses
/// a tool and Y takes out the next. The keys that stand in for X and Y on the
/// pad mean something else here, so those only count without them.
fn read_input(cam: (f32, f32), with_mouse: bool) -> Input {
    let k = |c: u8| key(c as u32);
    let p = |c: u8| keyp(c as u32);
    let left = k(b'A') || btn(LEFT_PAD);
    let right = k(b'D') || btn(RIGHT_PAD);
    let down = k(b'S') || btn(lumen_sdk::DOWN);
    let pad_x = btnp(BTN_X) && !k(b'A');
    let pad_y = btnp(BTN_Y) && !k(b'S');
    let click = |b: u32| mouse_pressed() & b != 0;
    let (mx, my) = mouse();
    Input {
        walk: right as i32 - left as i32,
        down,
        jump: p(b'W') || btnp(BTN_A) || keyp(keys::SPACE) || btnp(lumen_sdk::UP),
        jump_held: k(b'W') || btn(BTN_A) || key(keys::SPACE) || btn(lumen_sdk::UP),
        attack: mouse_buttons() & MOUSE_LEFT != 0 || k(b'J') || btn(BTN_B),
        special: click(MOUSE_RIGHT) || p(b'K') || p(b'C') || p(b'Q') || (pad_x && !down),
        dodge: keyp(keys::SHIFT) || p(b'L') || p(b'V') || (pad_y && !down),
        enter: p(b'E') || keyp(keys::ENTER) || btnp(START),
        up: k(b'W') || btn(lumen_sdk::UP),
        tool: p(b'F') || p(b'I') || click(MOUSE_MIDDLE) || (pad_x && down),
        swap: p(b'R') || p(b'O') || (pad_y && down),
        aim: with_mouse.then(|| (cam.0 + mx as f32, cam.1 + my as f32)),
    }
}

/// The screen's corner for a view centred on a point, kept on the floor.
fn frame_on(run: &Run, x: f32, y: f32) -> (f32, f32) {
    let f = &run.world.floor;
    let edge = |v: f32, n: i32| v.clamp(0.0, n as f32);
    (edge(x - W as f32 / 2.0, f.w * ROOM_W - W), edge(y - 8.0 - H as f32 / 2.0, f.h * ROOM_H - H))
}

/// Copies part of the grid's window to the screen. The window wraps, so this
/// can take up to four blits.
pub fn blit_window(g: &Grid, wx: i32, wy: i32, dx: i32, dy: i32, w: i32, h: i32) {
    let img = Image::new(bytes(g.pixels()), 32, N, N);
    let (sx, sy) = (wx & (N - 1), wy & (N - 1));
    let (w0, h0) = (w.min(N - sx), h.min(N - sy));
    for (x, ox, pw) in [(sx, 0, w0), (0, w0, w - w0)] {
        for (y, oy, ph) in [(sy, 0, h0), (0, h0, h - h0)] {
            if pw > 0 && ph > 0 {
                img.draw_ex(x, y, pw, ph, dx + ox, dy + oy, pw, ph, 0);
            }
        }
    }
}
