//! What the player sees and hears: screens, camera, light, sprites and sound.

use crate::ambience::{Ambience, Place};
use crate::art::{self, Pic};
use crate::atlas::*;
use crate::bot::{Bot, Choice};
use crate::cells::*;
use crate::diary::{store, Diary, LOT};
use crate::feel::Feel;
use crate::gen::{Floor, Prop, Route, SiteKind, Theme, Works, BIOMES, FOES, ROOM_H, ROOM_W, TWISTS};
use crate::sfx::{self, Sfx};
use crate::hud::*;
use crate::ladder::{listed_at, read_on};
use crate::map_view::Sheet;
use crate::land_art::LandArt;
use crate::room_art::RoomArt;
use crate::room_view::{ambient, SOIL_LIGHT};
use crate::save::{self, Best, Filed, Kept, Opener};
use crate::sim::*;
use crate::sky::*;
use crate::sky_view::{SkyView, READY};
use crate::tape::{Move, Tape};
use crate::world::World;
use amigo_sdk::*;

pub const W: i32 = 384;
pub const H: i32 = 216;

pub const PAPER: u32 = 0xF4E9D0FF;
pub const DIM: u32 = 0x9A90A8FF;
pub const GOLD: u32 = 0xFFD35AFF;
pub const BLOOD_RED: u32 = 0xD8434AFF;

/// Light is worked out per block, a few blocks past the screen's edges.
pub const LW: usize = (W / BLOCK) as usize + 8;
pub const LH: usize = (H / BLOCK) as usize + 8;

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

/// What plays when the player doesn't.
pub enum Hand {
    Bot(Bot),
    Tape(Tape<'static>),
}

/// The run this cart was built to play.
#[cfg(feature = "tape")]
const TAPE: Option<&[u8]> = Some(include_bytes!(env!("RUBBLE_TAPE")));
#[cfg(not(feature = "tape"))]
const TAPE: Option<&[u8]> = None;
/// How long a tape waits before it takes a card, and at its end.
const READ: u32 = 75;
const LINGER: u32 = 240;

pub struct Game {
    pub screen: Screen,
    pub pick: usize,
    /// Plays instead of the player, for whoever watches.
    pub demo: Option<Hand>,
    /// The first floor of a run about to start.
    pub works: Option<Works>,
    /// The world of a run about to start, while it gets ready.
    pub dawn: Option<Box<World>>,
    /// The card it is about to take.
    want: Choice,
    pub t: u32,
    pub cam: (f32, f32),
    pub shake: f32,
    pub sfx: Sfx,
    ambience: Ambience,
    /// The title's sandbox.
    pub sand: Box<Grid>,
    pub players: Vec<Vec<Pic>>,
    pub weapons: Vec<Pic>,
    pub foes: Vec<Vec<Pic>>,
    pub greats: Vec<Vec<Pic>>,
    /// What foes hold, and throw.
    pub gear: [Pic; crate::art_foes::GEAR],
    pub keg: Pic,
    pub potion: Pic,
    pub(crate) homely: crate::folk_view::Homely,
    pub torch: Pic,
    /// Back walls, sites and tools.
    pub rooms: RoomArt,
    pub land: LandArt,
    /// The white streak behind a blade, and a soft round glow.
    pub streak: Pic,
    pub glow: Pic,
    pub light: Vec<[f32; 3]>,
    pub light_px: Vec<u32>,
    /// The light that is there without any lamp, which changes on the way from
    /// one place to another.
    pub air: [f32; 3],
    /// The block the light map starts at.
    pub light_at: (i32, i32),
    pub choice: usize,
    pub over: u32,
    /// Whether the world's map is open, and how it lies.
    pub map: bool,
    pub sheet: Sheet,
    /// Whether the mouse has been used to aim lately.
    pub mouse: bool,
    pub paused: bool,
    /// Which thing in the build is being read about, while paused.
    pub read: Option<usize>,
    pub best: Best,
    /// The run to go on with, as it was not long ago, and whether it is the one
    /// about to start.
    pub kept: Option<Filed>,
    pub going: Option<Kept>,
    /// The file of the run that is about to go on.
    opening: Option<Opener>,
    /// Whether the run is being written down, to be left.
    pub leaving: bool,
    diary: Diary,
    /// Damage numbers in the air.
    pub pops: Vec<Pop>,
    /// Sparks and blasts still fading.
    pub flashes: Vec<Flash>,
    /// What went before, to notice what changed, and dust in the air.
    pub feel: Feel,
    /// Whether the player was last seen using a pad, for the hints.
    pub pad: bool,
    /// The class in hand before a demo went through the others.
    own: usize,
    /// What was said about where a tape has got to.
    noted: Vec<String>,
    /// Asked to give the run up, and waiting for a second press.
    pub sure: bool,
    pub icons: Vec<Pic>,
    /// The sky, and the light that falls from it.
    pub sky: SkyView,
}

pub struct Pop {
    pub x: f32,
    pub y: f32,
    pub n: i32,
    pub t: i32,
    pub harm: Harm,
    /// Health the player lost or got back, and not a foe's.
    pub mine: bool,
}

pub struct Flash {
    pub what: Cue,
    pub t: i32,
    pub life: i32,
}

const LETTERS: [[u8; 5]; 5] = [
    [0b11110, 0b10001, 0b11110, 0b10010, 0b10001], // R
    [0b10001, 0b10001, 0b10001, 0b10001, 0b01110], // U
    [0b11110, 0b10001, 0b11110, 0b10001, 0b11110], // B
    [0b10000, 0b10000, 0b10000, 0b10000, 0b11111], // L
    [0b11111, 0b10000, 0b11110, 0b10000, 0b11111], // E
];
/// How many rooms to make in a frame behind the curtain: about as many as keep
/// it from stuttering.
const HASTE: i32 = 5;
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
        let mut file = vec![0u8; save::ROOM];
        let n = load(&mut file).unwrap_or(0).min(file.len());
        let (best, kept) = save::read(&file[..n]);
        let streak = (0..64).map(|i| {
            let (u, v) = (i % 16, i / 16);
            texel(rgba(255, 255, 255, (u * u * 255 / 225 * [2, 5, 9, 14][v as usize] / 14) as u8))
        });
        let glow = (0..32 * 32).map(|i| {
            let (x, y) = ((i % 32) as f32 - 15.5, (i / 32) as f32 - 15.5);
            let d = (1.0 - (x * x + y * y).sqrt() / 16.0).max(0.0);
            texel(rgba(255, 255, 255, (d * d * 255.0) as u8))
        });
        let tape = TAPE.and_then(Tape::new);
        Game {
            screen: Screen::Title,
            pick: tape.as_ref().map_or(0, |t| t.class),
            works: tape.as_ref().map(|t| Floor::of(t.seed, Tract::START)),
            mouse: tape.is_some(),
            demo: tape.map(Hand::Tape),
            dawn: None,
            air: [0.3; 3],
            want: Choice::Leave,
            t: 0,
            cam: (0.0, 0.0),
            shake: 0.0,
            sfx: Sfx::default(),
            ambience: Ambience::default(),
            sand: title_sand(),
            players: CLASSES.iter().map(|&c| art::player(c)).collect(),
            weapons: CLASSES.iter().map(|&c| art::weapon(c)).collect(),
            foes: FOES.iter().map(|&f| art::foe(f)).collect(),
            greats: FOES.iter().map(|&f| art::mob(f, true)).collect(),
            gear: crate::art_foes::gear(),
            keg: crate::art_foes::prop(Prop::Keg),
            potion: art::pic(&art::POTION, (0, 0)),
            homely: crate::folk_view::Homely::new(),
            torch: art::pic(&art::TORCH, (0, 0)),
            rooms: RoomArt::new(),
            land: LandArt::new(),
            streak: Pic { w: 16, h: 4, px: streak.collect() },
            glow: Pic { w: 32, h: 32, px: glow.collect() },
            light: vec![[0.0; 3]; LW * LH],
            light_px: vec![0; LW * LH],
            light_at: (i32::MIN / 2, 0),
            choice: 0,
            over: 0,
            map: false,
            sheet: Sheet::default(),
            paused: false,
            read: None,
            best,
            kept,
            going: None,
            opening: None,
            leaving: false,
            diary: Diary::default(),
            pops: Vec::new(),
            flashes: Vec::new(),
            feel: Feel::default(),
            pad: false,
            own: 0,
            noted: Vec::new(),
            sure: false,
            icons: crate::icons::all(),
            sky: SkyView::new(),
        }
    }

    // ---------------------------------------------------------------- update

    pub fn update(&mut self) {
        self.t += 1;
        self.sfx.tick();
        self.ambience.tick(self.around());
        self.hear_weather();
        let click = mouse_pressed() & MOUSE_LEFT != 0;
        self.watch_hands();
        let ok = btnp(BTN_A) || btnp(START) || keyp(keys::ENTER) || keyp(b'J' as u32);
        let left = btnp(LEFT_PAD) || keyp(b'A' as u32);
        let right = btnp(RIGHT_PAD) || keyp(b'D' as u32);
        let mut next = None;
        // A run about to start waits for its file, then for the place it starts
        // in.
        if let Some(o) = &mut self.opening {
            if !o.go_on(LOT) {
                self.going = self.opening.take().map(Opener::finish);
            }
            return;
        }
        if let Some(works) = &mut self.works {
            if !(0..HASTE).all(|_| works.go_on()) {
                let floor = self.works.take().unwrap().finish();
                let world = match &self.going {
                    Some(k) => k.world(floor),
                    None => World::new(floor),
                };
                self.dawn = Some(Box::new(world));
            }
            return;
        }
        if let Some(world) = &mut self.dawn {
            let (x, y) = self.going.as_ref().map_or(world.floor.first_view(), |k| k.at);
            self.sky.paint_hills(x as i32 - W / 2, READY);
            if (0..HASTE).any(|_| world.prepare(x, y)) {
                let world = *self.dawn.take().unwrap();
                let mut run = match self.going.take() {
                    Some(k) => k.resume(world),
                    None => Run::start(world, CLASSES[self.pick]),
                };
                run.patient = true;
                run.ticks = first_tick(&run).unwrap_or(run.ticks);
                for r in trying().iter().skip(5).filter_map(|&r| RELICS.get(r as usize)) {
                    run.bestow(*r);
                }
                if let Some(&k) = trying().get(4) {
                    let (x, y) = run.world.floor.start_pos();
                    if let Some(&kind) = FOES.get(k as usize % 100) {
                        let make = if k < 100 { |k, d, x, y| Mob::new(k, None, d, x, y) } else { Mob::great };
                        run.mobs.push(make(kind, run.depth, x as f32 + 90.0, y as f32));
                    } else if let Some(s) = run.sites.iter().find(|s| s.kind == SiteKind::Trial) {
                        run.p.a = Actor::new(s.x as f32, s.y as f32, 8, 14);
                    }
                }
                let (x, y) = run.p.a.mid();
                self.cam = frame_on(&run, x, y);
                self.pops.clear();
                self.flashes.clear();
                self.feel = Feel::on(&run);
                self.air = air(&run);
                (self.over, self.paused, self.map, self.sure) = (0, false, false, false);
                self.diary = Diary::new();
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
                let again = keyp(b'C' as u32) || (self.pad && btnp(BTN_X)) || (click && on_again(mouse()));
                if let Some(k) = self.kept.clone().filter(|_| again) {
                    self.pick = CLASSES.iter().position(|c| *c == k.who.class).unwrap_or(0);
                    self.sfx.play(2, sfx::PICK);
                    self.mouse = mouse_inside();
                    self.works = Some(k.who.place());
                    self.going = Some(k.who.clone());
                    self.opening = Some(Opener::new(k));
                } else if watch || ok || (click && over.is_some()) {
                    self.demo = watch.then(|| Hand::Bot(Bot::new(true)));
                    self.own = self.pick;
                    self.sfx.play(2, sfx::PICK);
                    self.mouse = mouse_inside();
                    self.works = Some(first_floor());
                }
            }
            // Any key ends a demo.
            Screen::Run(_) if matches!(self.demo, Some(Hand::Bot(_))) && (ok || click || keyp(b'B' as u32) || keyp(b'E' as u32) || btnp(BTN_B)) => {
                self.demo = None;
                self.pick = self.own;
                self.sfx.play(2, sfx::MOVE);
                next = Some(Screen::Title);
            }
            Screen::Run(run) if self.leaving => {
                if self.diary.close(run, &self.best, &mut self.kept) {
                    (self.leaving, next) = (false, Some(Screen::Title));
                }
            }
            Screen::Run(run) => {
                let shut = self.map && (keyp(b'E' as u32) || btnp(BTN_B) || mouse_pressed() & MOUSE_RIGHT != 0);
                if run.state == State::Play && !self.paused && self.demo.is_none() && (keyp(b'M' as u32) || btnp(SELECT) || shut) {
                    (self.map, self.sheet, self.shake) = (!self.map, Sheet::on(run.tract()), 0.0);
                    self.sfx.play(2, sfx::MOVE);
                    return;
                }
                // START on a pad uses what is there, and otherwise pauses.
                let idle = run.near_site().is_none() && !(run.at_exit() && run.is_last());
                let start = self.pad && btnp(START) && (idle || self.paused);
                if (keyp(b'P' as u32) || start) && run.state == State::Play {
                    (self.paused, self.sure, self.shake, self.read) = (!self.paused, false, 0.0, None);
                    self.sfx.play(2, sfx::MOVE);
                    if start {
                        return;
                    }
                }
                match run.state {
                    State::Choose(_) | State::Map if let Some(Hand::Tape(tape)) = &mut self.demo => {
                        self.over += 1;
                        match tape.peek() {
                            Some(Move::Take(k)) if self.over == READ / 2 => self.choice = k,
                            Some(Move::Take(_) | Move::Draught | Move::Leave) if self.over < READ => {}
                            Some(Move::Tick(i)) => {
                                tape.next();
                                run.tick(&i);
                            }
                            Some(m) => {
                                tape.next();
                                tape.make(m, run);
                                self.sfx.play(2, if m == Move::Draught { sfx::HEAL } else { sfx::PICK });
                                (self.over, self.choice) = (0, 0);
                            }
                            None if self.over > LINGER => quit(),
                            None => {}
                        }
                    }
                    State::Map if self.demo.is_some() => {
                        run.leave();
                    }
                    State::Map => {
                        self.over += 1;
                        let ways = [(left, (-1, 0)), (right, (1, 0)), (btnp(UP_PAD) || keyp(b'W' as u32), (0, -1)), (btnp(DOWN_PAD) || keyp(b'S' as u32), (0, 1))];
                        for (_, d) in ways.iter().filter(|w| w.0) {
                            let went = self.sheet.step(run, *d);
                            self.sfx.play(2, if went { sfx::MOVE } else { sfx::NO });
                        }
                        let over = self.sheet.under(run, mouse());
                        if let Some(t) = over.filter(|t| *t != self.sheet.pick && (mouse_delta() != (0.0, 0.0) || click)) {
                            self.sheet.pick = t;
                            self.sfx.play(2, sfx::MOVE);
                        }
                        let out = keyp(b'E' as u32) || btnp(BTN_B) || mouse_pressed() & MOUSE_RIGHT != 0;
                        if self.over > 8 && out && run.leave() {
                            self.sfx.play(2, sfx::MOVE);
                        } else if self.over > 20 && (ok || (click && over.is_some())) {
                            let go = self.sheet.pick != run.tract() && run.travel(self.sheet.pick);
                            self.sfx.play(2, if go { sfx::PICK } else { sfx::NO });
                        }
                    }
                    State::Choose(_) if let Some(Hand::Bot(bot)) = &mut self.demo => {
                        self.over += 1;
                        // Time to read the cards, then to see which it takes.
                        if self.over == 60 {
                            self.want = bot.choose(run);
                            if let Choice::Take(i) = self.want {
                                self.choice = i;
                            }
                        } else if self.over > 130 {
                            let took = matches!(self.want, Choice::Take(i) if run.choose(i));
                            if !took && !run.leave() {
                                run.choose(0);
                            }
                            self.sfx.play(2, sfx::PICK);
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
                        let site = matches!(pick.why, Why::Site(_));
                        if keyp(b'H' as u32) || (btnp(BTN_B) && !site) {
                            let bought = run.buy_draught();
                            self.sfx.play(2, if bought { sfx::HEAL } else { sfx::NO });
                        }
                        // A moment's pause, so a held attack doesn't choose.
                        let out = keyp(b'E' as u32) || (btnp(BTN_B) && site) || mouse_pressed() & MOUSE_RIGHT != 0;
                        if self.over > 8 && out && run.leave() {
                            self.sfx.play(2, sfx::MOVE);
                        } else if self.over > 20 && (ok || (click && over.is_some())) {
                            if run.choose(self.choice) {
                                self.sfx.play(2, sfx::PICK);
                                self.over = 0;
                            } else {
                                self.sfx.play(2, sfx::NO);
                            }
                        }
                    }
                    State::Down => {
                        if (0..HASTE).any(|_| run.dig()) {
                            let (x, y) = run.p.a.mid();
                            self.cam = frame_on(run, x, y);
                            self.pops.clear();
                            self.flashes.clear();
                            self.feel = Feel::on(run);
                            self.over = 0;
                        }
                    }
                    State::Dead | State::Won => {
                        self.over += 1;
                        if let (1, Some(Hand::Tape(_))) = (self.over, &self.demo) {
                            trace(if run.state == State::Won { "OUT" } else { "DEAD" });
                        }
                        if self.over == 1 && self.demo.is_none() {
                            finish(&mut self.best, &mut self.kept, run);
                        }
                        run.view = Some((self.cam.0 + W as f32 / 2.0, self.cam.1 + H as f32 / 2.0));
                        run.tick(&Input::default());
                        // Wherever the body falls, the camera goes along.
                        let (x, y) = run.p.a.mid();
                        let to = frame_on(run, x, y);
                        self.cam.0 += (to.0 - self.cam.0) * 0.1;
                        self.cam.1 += (to.1 - self.cam.1) * 0.1;
                        if let Some(Hand::Tape(_)) = self.demo {
                            if self.over > LINGER {
                                quit();
                            }
                        } else if self.over > 300 && self.demo.is_some() {
                            // On with the next class.
                            self.pick = (self.pick + 1) % CLASSES.len();
                            self.demo = Some(Hand::Bot(Bot::new(true)));
                            self.works = Some(first_floor());
                        } else if self.over > 70 && (ok || click) {
                            next = Some(Screen::Title);
                        }
                    }
                    State::Play if self.map => return,
                    State::Play if self.paused => {
                        let n = run.p.carried().len();
                        let up = btnp(UP_PAD) || keyp(b'W' as u32);
                        let down = btnp(DOWN_PAD) || keyp(b'S' as u32);
                        let old = self.read;
                        for (_, d) in [(left, (-1, 0)), (right, (1, 0)), (up, (0, -1)), (down, (0, 1))].iter().filter(|w| w.0) {
                            self.read = read_on(self.read, n, *d);
                        }
                        if mouse_delta() != (0.0, 0.0) || click {
                            self.read = listed_at((mouse().0 - W / 2, mouse().1), n);
                        }
                        if old != self.read && self.read.is_some() {
                            self.sfx.play(2, sfx::MOVE);
                        }
                        let later = keyp(b'L' as u32) || (self.pad && btnp(BTN_Y));
                        if later && !self.sure && waits(&self.kept, run) && self.demo.is_none() {
                            self.leaving = true;
                            self.sfx.play(2, sfx::PICK);
                            return;
                        }
                        // Giving up takes two presses.
                        if keyp(b'G' as u32) || (self.pad && btnp(BTN_B)) {
                            self.sfx.play(2, sfx::MOVE);
                            if self.sure {
                                if self.demo.take().is_none() {
                                    finish(&mut self.best, &mut self.kept, run);
                                } else {
                                    self.pick = self.own;
                                }
                                self.screen = Screen::Title;
                                return;
                            }
                            self.sure = true;
                        }
                        // The numbers and dust hang still, too.
                        return;
                    }
                    State::Play => {
                        if mouse_delta() != (0.0, 0.0) || click {
                            self.mouse = mouse_inside();
                        }
                        if let Some(Hand::Bot(_)) = self.demo {
                            // Nobody wants to watch a bot that has lost its way.
                            self.over += 1;
                            if self.over > 60 * 180 {
                                self.demo = Some(Hand::Bot(Bot::new(true)));
                                self.works = Some(first_floor());
                                return;
                            }
                        }
                        run.view = Some((self.cam.0 + W as f32 / 2.0, self.cam.1 + H as f32 / 2.0));
                        let inp = match &mut self.demo {
                            Some(Hand::Bot(bot)) => bot.think(run),
                            Some(Hand::Tape(tape)) => {
                                // Nobody was looking when it was played.
                                run.view = None;
                                let strayed = tape.strayed.is_some();
                                let Some(i) = tape.input(run) else {
                                    self.over += 1;
                                    if self.over > LINGER {
                                        quit();
                                    }
                                    return;
                                };
                                if tape.strayed.is_some() && !strayed {
                                    trace(&format!("the tape went another way by tick {}", tape.at));
                                }
                                self.over = 0;
                                note(run, &mut self.noted);
                                i
                            }
                            None => read_input(self.cam, self.mouse),
                        };
                        self.feel.falling = run.p.a.vy;
                        run.tick(&inp);
                        if matches!(run.state, State::Choose(_) | State::Map) {
                            (self.over, self.choice) = (0, 0);
                            self.sheet = Sheet::on(run.tract());
                        }
                        if self.demo.is_none() {
                            if run.cues.iter().any(|c| matches!(c, Cue::Enter | Cue::Stone)) {
                                self.diary.hurry();
                            }
                            self.diary.tick(run, &self.best, &mut self.kept);
                        }
                        let want = air(run);
                        for (a, b) in self.air.iter_mut().zip(want) {
                            *a += (b - *a) * 0.03;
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

    /// What there is to hear.
    fn around(&self) -> Option<Place> {
        let Screen::Run(run) = &self.screen else { return None };
        if self.paused || matches!(run.state, State::Dead | State::Won) {
            return None;
        }
        let t = run.tract();
        Some(if t.depth == 0 {
            Place::Open(t.place(), is_night(run.ticks))
        } else if run.boss().is_some_and(|b| b.awake) {
            Place::Fight(run.route.biome)
        } else {
            Place::Under(run.route.biome)
        })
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

    /// Whether this run can be left and gone on with later.
    pub(crate) fn can_wait(&self, run: &Run) -> bool {
        self.demo.is_none() && waits(&self.kept, run)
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
        self.draw_curtain();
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
        let open = self.sky.follow(run, cx, cy);
        cls(if open { self.sky.blank() } else { 0x0A0810FF });
        self.draw_walls(run, cx, cy);
        self.draw_backs(run, cx, cy);
        camera(cx, cy);
        let on_screen = |x: f32, y: f32, m: f32| x > cx as f32 - m && x < (cx + W) as f32 + m && y > cy as f32 - m && y < (cy + H) as f32 + m;

        // The ways down.
        for f in run.world.floors() {
            let (ex, ey) = f.exit_pos();
            if !on_screen(ex as f32, ey as f32, 40.0) {
                continue;
            }
            let open = !f.sealed;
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
        self.draw_folk(run);
        self.draw_machines(run, &on_screen);
        self.draw_chains(run);
        self.draw_boss_works(run);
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
        if open {
            self.draw_sky();
        }
        self.draw_beam();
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
        for f in run.world.floors() {
            let (ex, ey) = f.exit_pos();
            add(ex as f32, ey as f32 - 16.0, if f.sealed { [0.8, 0.2, 0.25] } else { [0.45, 0.55, 1.1] });
        }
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
        Self::lit_trial(run, &mut add);
        crate::folk_view::lit_country(run, &mut add);
        self.sky.shine(run, bx, by, light);
        let [r, g, b] = self.air.map(|v| (v * 255.0) as u32);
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
        self.draw_wonders(run, &halo);
        for s in &run.shots {
            if s.foe {
                self.draw_foe_shot(s);
            } else {
                self.draw_player_shot(run, s);
            }
        }
        if run.p.quake {
            let (x, y) = run.p.a.mid();
            halo(x, y, 18.0, 0xFFA04080);
        }
        self.draw_sparks(run);
        blend(Blend::Alpha);
        self.draw_dust();
        font(FONT_MICRO, 1);
        for &Pop { x, y, n, t, harm, mine } in &self.pops {
            let a = if t < 24 { 255 } else { 255 - (t - 24) * 20 };
            let (x, y) = (x as i32, (y - t as f32 * 0.4) as i32);
            if mine {
                let c = with_alpha(if n < 0 { 0xFF5A5AFF } else { 0x8CF078FF }, a as u8);
                for (d, c) in [(1, with_alpha(0x140E1CFF, a as u8)), (0, c)] {
                    if n < 0 { text!(x + d, y + d, c, "{n}") } else { text!(x + d, y + d, c, "+{n}") };
                }
                continue;
            }
            text!(x + 1, y + 1, with_alpha(0x140E1CFF, a as u8), "{n}");
            text!(x, y, with_alpha(crate::player_view::harm_color(harm), a as u8), "{n}");
            if harm == Harm::Crit {
                text!(x + if n > 99 { 12 } else if n > 9 { 8 } else { 4 }, y, with_alpha(GOLD, a as u8), "!");
            }
        }
        self.draw_tags(run, cx, cy);
        self.draw_prompt(run);
        self.draw_speech(run);
    }
}

/// Says where a tape has got to, once for each place and boss, for whoever
/// wants to find it again (`amigo --record --mark-traces`).
fn note(run: &Run, said: &mut Vec<String>) {
    let t = run.tract();
    let place = format!("{}, {}", t.place().name(), depth_name(t.depth).as_str());
    let boss = run.boss().filter(|b| b.awake).map(|b| b.kind.name().to_string());
    for s in std::iter::once(place).chain(boss) {
        if !said.contains(&s) {
            trace(&s);
            said.push(s);
        }
    }
}

/// The light there is without any lamp where the player is.
fn air(run: &Run) -> [f32; 3] {
    if run.theme() == Theme::Open { SOIL_LIGHT } else { ambient(run.route) }
}

/// Whether the kept run is this one.
fn same_run(kept: &Option<Filed>, run: &Run) -> bool {
    kept.as_ref().is_some_and(|k| (k.who.seed, k.who.class) == (run.seed, run.p.class))
}

/// Whether there is something to go on from later.
fn waits(kept: &Option<Filed>, run: &Run) -> bool {
    run.at_peace() || same_run(kept, run)
}

/// A run is over: it counts, and can't be gone on with.
fn finish(best: &mut Best, kept: &mut Option<Filed>, run: &Run) {
    best.count(run);
    if same_run(kept, run) {
        *kept = None;
    }
    store(best, kept);
}

/// For trying things out: built with `RUBBLE_AT=seed:land:depth`, every run
/// starts in that part of the world. With `RUBBLE_AT=seed:depth:biome:twist` it
/// is a floor by itself; with one more number, next to that foe, or its
/// larger kin with 100 more, or at the trial if there is no such foe, and any
/// after it are relics to have. The numbers are places in `BIOMES`, `TWISTS`,
/// `FOES` and `RELICS`.
fn trying() -> Vec<u32> {
    option_env!("RUBBLE_AT").map_or(Vec::new(), |s| s.split(':').filter_map(|n| n.parse().ok()).collect())
}

/// The tick a run starts at, for trying things out: built with
/// `RUBBLE_HOUR=18.5`, at that hour; with `RUBBLE_HOUR=18.5:3`, on the first
/// day on which there is that weather then, a place in `SPELLS`.
fn first_tick(run: &Run) -> Option<u32> {
    let mut say = option_env!("RUBBLE_HOUR")?.split(':');
    let from = tick_at(say.next()?.parse().ok()?);
    let kind = say.next().and_then(|n| SPELLS.get(n.parse::<usize>().ok()?));
    let suits = |t: &u32| {
        let w = weather(run.seed, run.tract().land, *t);
        kind.is_none_or(|k| w.kind == *k && (w.strength > 0.6 || *k == Spell::Clear))
    };
    (0..400).map(|day| from + day * DAY).find(suits)
}

/// Where a new run starts, to be made bit by bit.
fn first_floor() -> Works {
    match trying()[..] {
        [seed, depth, biome, twist, ..] => Floor::alone(seed, depth as i32, Route { biome: BIOMES[biome as usize], twist: TWISTS[twist as usize] }),
        [seed, land, depth] => Floor::of(seed, Tract { land: land as i32, depth: depth as i32 }),
        _ => Floor::of(random(), Tract::START),
    }
}

const LEFT_PAD: u32 = amigo_sdk::LEFT;
const RIGHT_PAD: u32 = amigo_sdk::RIGHT;
const UP_PAD: u32 = amigo_sdk::UP;
const DOWN_PAD: u32 = amigo_sdk::DOWN;

/// Reads the controls: WASD and the mouse, or arrows and J K L, or the pad:
/// A jumps, B strikes, X is the special and Y dodges; with down held, X uses
/// a tool and Y takes out the next. The keys that stand in for X and Y on the
/// pad mean something else here, so those only count without them.
fn read_input(cam: (f32, f32), with_mouse: bool) -> Input {
    let k = |c: u8| key(c as u32);
    let p = |c: u8| keyp(c as u32);
    let left = k(b'A') || btn(LEFT_PAD);
    let right = k(b'D') || btn(RIGHT_PAD);
    let down = k(b'S') || btn(amigo_sdk::DOWN);
    let pad_x = btnp(BTN_X) && !k(b'A');
    let pad_y = btnp(BTN_Y) && !k(b'S');
    let click = |b: u32| mouse_pressed() & b != 0;
    let (mx, my) = mouse();
    Input {
        walk: right as i32 - left as i32,
        down,
        jump: p(b'W') || btnp(BTN_A) || keyp(keys::SPACE) || btnp(amigo_sdk::UP),
        jump_held: k(b'W') || btn(BTN_A) || key(keys::SPACE) || btn(amigo_sdk::UP),
        attack: mouse_buttons() & MOUSE_LEFT != 0 || k(b'J') || btn(BTN_B),
        special: click(MOUSE_RIGHT) || p(b'K') || p(b'C') || p(b'Q') || (pad_x && !down),
        dodge: keyp(keys::SHIFT) || p(b'L') || p(b'V') || (pad_y && !down),
        enter: p(b'E') || keyp(keys::ENTER) || btnp(START),
        up: k(b'W') || btn(amigo_sdk::UP),
        tool: p(b'F') || p(b'I') || click(MOUSE_MIDDLE) || (pad_x && down),
        swap: p(b'R') || p(b'O') || (pad_y && down),
        aim: with_mouse.then(|| (cam.0 + mx as f32, cam.1 + my as f32)),
    }
}

/// The screen's corner for a view centred on a point, kept in the world.
fn frame_on(run: &Run, x: f32, y: f32) -> (f32, f32) {
    let f = &run.world.floor;
    let (w, h) = if f.lay.lone { (f.w * ROOM_W, f.h * ROOM_H) } else { (LANDS * WIDE * ROOM_W, i32::MAX) };
    ((x - W as f32 / 2.0).clamp(0.0, (w - W) as f32), (y - 8.0 - H as f32 / 2.0).clamp(0.0, (h - H) as f32))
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
