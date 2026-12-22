//! What the player sees and hears: screens, camera, light, sprites and sound.

use crate::art::{self, Pic};
use crate::cells::*;
use crate::gen::{Foe, Prop, Theme, DOWN, LEFT, RIGHT, ROOM_H, ROOM_W, UP};
use crate::sfx::{self, Sfx};
use crate::sim::{Act, Boon, Class, Cue, Input, Run, ShotKind, State, Swing, CLASSES, DRAUGHT, LAST_FLOOR};
use crate::world::Fx;
use lumen_sdk::*;

pub const W: i32 = 384;
pub const H: i32 = 216;

const PAPER: u32 = 0xF4E9D0FF;
const DIM: u32 = 0x9A90A8FF;
const GOLD: u32 = 0xFFD35AFF;
const BLOOD_RED: u32 = 0xD8434AFF;

/// Light is worked out per block, a few blocks past the screen's edges.
const LW: usize = (W / BLOCK) as usize + 8;
const LH: usize = (H / BLOCK) as usize + 8;

/// The memory of a slice of pixels, for the console to read.
fn bytes(px: &[u32]) -> &[u8] {
    // SAFETY: any u32 is four valid bytes, and u8 has no alignment.
    unsafe { core::slice::from_raw_parts(px.as_ptr() as *const u8, px.len() * 4) }
}

fn image(p: &Pic) -> Image<'_> {
    Image::new(bytes(&p.px), 32, p.w, p.h)
}

/// A colour as image pixels hold it.
const fn texel(c: u32) -> u32 {
    c.swap_bytes()
}

enum Screen {
    Title,
    Run(Box<Run>),
}

pub struct Game {
    screen: Screen,
    pick: usize,
    t: u32,
    cam: (f32, f32),
    shake: f32,
    sfx: Sfx,
    /// The title's sandbox.
    sand: Box<Grid>,
    players: Vec<Vec<Pic>>,
    weapons: Vec<Pic>,
    foes: Vec<Vec<Pic>>,
    potion: Pic,
    torch: Pic,
    /// Back walls: bricks and bare rock, tiled across a room.
    walls: [Pic; 2],
    /// The white streak behind a blade, and a soft round glow.
    streak: Pic,
    glow: Pic,
    light: Vec<[f32; 3]>,
    light_px: Vec<u32>,
    /// The block the light map starts at.
    light_at: (i32, i32),
    choice: usize,
    over: u32,
    map: bool,
    /// Whether the mouse has been used to aim lately.
    mouse: bool,
    paused: bool,
    best: Best,
    /// Damage numbers: position, amount, age.
    pops: Vec<(f32, f32, i32, i32)>,
}

/// What is kept between sessions.
#[derive(Clone, Copy, Default)]
struct Best {
    depth: u32,
    gold: u32,
    wins: u32,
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
const TX: i32 = 24;
const TY: i32 = 24;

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
        let wall = |bricks: bool| {
            let px = (0..64 * 64)
                .map(|i| {
                    let (x, y) = (i % 64, i / 64);
                    let n = (crate::gen::hash(x / 2, y / 2, 7) & 7) as i32;
                    let v = if bricks {
                        let row = y / 8;
                        let bx = (x + row % 2 * 8) % 64;
                        if y % 8 == 0 || bx % 16 == 0 { 28 } else { 46 + n + (crate::gen::hash(bx / 16, row, 3) % 9) as i32 }
                    } else {
                        36 + n + ((crate::gen::hash(x / 8, y / 6, 5) & 15) as i32)
                    };
                    texel(rgb(v as u8, (v * 9 / 10) as u8, (v * 12 / 10) as u8))
                })
                .collect();
            Pic { w: 64, h: 64, px }
        };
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
            t: 0,
            cam: (0.0, 0.0),
            shake: 0.0,
            sfx: Sfx::default(),
            sand: title_sand(),
            players: CLASSES.iter().map(|&c| art::player(c)).collect(),
            weapons: CLASSES.iter().map(|&c| art::weapon(c)).collect(),
            foes: [Foe::Slime, Foe::Skeleton, Foe::Bat, Foe::Imp, Foe::Brute, Foe::Warden].iter().map(|&f| art::foe(f)).collect(),
            potion: art::pic(&art::POTION, (0, 0)),
            torch: art::pic(&art::TORCH, (0, 0)),
            walls: [wall(true), wall(false)],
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
        }
    }

    // ---------------------------------------------------------------- update

    pub fn update(&mut self) {
        self.t += 1;
        self.sfx.tick();
        let click = mouse_pressed() & MOUSE_LEFT != 0;
        let ok = btnp(BTN_A) || btnp(START) || keyp(b'J' as u32);
        let left = btnp(LEFT_PAD) || keyp(b'A' as u32);
        let right = btnp(RIGHT_PAD) || keyp(b'D' as u32);
        let mut next = None;
        match &mut self.screen {
            Screen::Title => {
                self.sand_rain();
                let over = card_at(mouse(), 3);
                let old = self.pick;
                if left {
                    self.pick = (self.pick + 2) % 3;
                }
                if right {
                    self.pick = (self.pick + 1) % 3;
                }
                if let Some(i) = over.filter(|_| mouse_delta() != (0.0, 0.0) || click) {
                    self.pick = i;
                }
                if old != self.pick {
                    self.sfx.play(2, sfx::MOVE);
                }
                if ok || (click && over.is_some()) {
                    self.sfx.play(2, sfx::PICK);
                    let run = Run::new(random(), CLASSES[self.pick]);
                    let (x, y) = run.p.a.mid();
                    self.cam = frame_on(&run, x, y);
                    self.pops.clear();
                    (self.over, self.paused, self.mouse) = (0, false, mouse_inside());
                    next = Some(Screen::Run(Box::new(run)));
                }
            }
            Screen::Run(run) => {
                if keyp(b'M' as u32) || btnp(SELECT) {
                    self.map = !self.map;
                }
                if keyp(b'P' as u32) && run.state == State::Play {
                    self.paused = !self.paused;
                }
                match run.state {
                    State::Choose(_) => {
                        self.over += 1;
                        let over = card_at(mouse(), 3);
                        let old = self.choice;
                        if left {
                            self.choice = (self.choice + 2) % 3;
                        }
                        if right {
                            self.choice = (self.choice + 1) % 3;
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
                        if self.over > 20 && (ok || (click && over.is_some())) {
                            run.choose(self.choice);
                            self.sfx.play(2, sfx::DESCEND);
                            let (x, y) = run.p.a.mid();
                            self.cam = frame_on(run, x, y);
                            self.over = 0;
                        }
                    }
                    State::Dead | State::Won => {
                        self.over += 1;
                        if self.over == 1 {
                            let b = &mut self.best;
                            b.depth = b.depth.max(run.depth as u32);
                            b.gold = b.gold.max(run.p.gold);
                            b.wins += (run.state == State::Won) as u32;
                            b.save();
                        }
                        run.tick(&Input::default());
                        if self.over > 70 && (ok || click) {
                            next = Some(Screen::Title);
                        }
                    }
                    State::Play if self.paused => {}
                    State::Play => {
                        if mouse_delta() != (0.0, 0.0) || click {
                            self.mouse = mouse_inside();
                        }
                        let inp = read_input(self.cam, self.mouse);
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
        for c in &run.cues {
            match *c {
                Cue::Swing => self.sfx.play(0, sfx::SWINGS[class]),
                Cue::Special => self.sfx.play(0, sfx::SPECIALS[class]),
                Cue::Hit(x, y, d) => {
                    self.sfx.play_bent(1, sfx::HIT, -d * 0.1, pan(x));
                    self.pops.push((x, y - 8.0, d.round().max(1.0) as i32, 0));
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
                Cue::Descend => {}
                Cue::Won => self.sfx.play(2, sfx::WIN),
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
            p.3 += 1;
        }
        self.pops.retain(|p| p.3 < 36);
    }

    // ------------------------------------------------------------------ draw

    pub fn draw(&mut self) {
        camera(0, 0);
        match &self.screen {
            Screen::Title => self.draw_title(),
            Screen::Run(_) => {
                self.draw_world();
                self.draw_hud();
            }
        }
        // The pointer: a small cross.
        if mouse_inside() {
            cursor(false);
            let (x, y) = mouse();
            for (dx, dy) in [(-3, 0), (-2, 0), (2, 0), (3, 0), (0, -3), (0, -2), (0, 2), (0, 3)] {
                pset(x + dx, y + dy, PAPER);
            }
        }
    }

    fn draw_title(&self) {
        gradient(0, 0, W, H, rgb(24, 18, 34), rgb(52, 32, 42), true);
        blit_window(&self.sand, TX, TY, 0, 0, W, 92);
        font(FONT_MICRO, 1);
        text_centered("A DUNGEON MADE OF SAND, WATER, FIRE AND THINGS THAT FALL", W / 2, 90, DIM);
        for (i, c) in CLASSES.iter().enumerate() {
            let s = c.stats();
            let on = i == self.pick;
            let (x, y) = card(i, 3);
            draw_card(x, y, on);
            let (cx, cy) = (x as f32 + 26.0, y as f32 + 44.0);
            let bob = if on { math::sin(self.t as f32 * 0.12).abs() * 3.0 } else { 0.0 };
            let body = &self.players[i][0];
            let m = Xform::translate(-6.0, -14.0).scale(2.0, 2.0).then_translate(cx, cy - bob);
            image(body).draw_xf(&m, if on { WHITE_TINT } else { 0x9090A0FF }, 0);
            let w = &self.weapons[i];
            let turn = if on { self.t as f32 * 0.05 } else { 0.6 };
            let m = Xform::translate(-w.w as f32 / 2.0, -w.h as f32 / 2.0).scale(2.0, 2.0).rotate(turn).then_translate(x as f32 + 82.0, cy - 18.0);
            image(w).draw_xf(&m, if on { WHITE_TINT } else { 0x9090A0FF }, 0);
            text(s.name, x + 5, y + 51, if on { GOLD } else { PAPER });
            text!(x + 50, y + 51, DIM, "{} HP", s.hp as i32);
            text_wrapped(s.blurb, x + 5, y + 60, 26, DIM);
            text_wrapped(s.special, x + 5, y + 76, 26, if on { PAPER } else { DIM });
        }
        text_centered("A D OR MOUSE: CHOOSE    CLICK OR ENTER: GO DOWN", W / 2, 199, DIM);
        if self.best.depth > 0 {
            let mut s = StrBuf::<64>::new();
            let _ = core::fmt::Write::write_fmt(&mut s, format_args!("DEEPEST: FLOOR {}   MOST GOLD: {}   ESCAPES: {}", self.best.depth, self.best.gold, self.best.wins));
            text_centered(s.as_str(), W / 2, 208, GOLD);
        }
    }

    fn draw_world(&mut self) {
        let jolt = |s: u32| ((crate::gen::hash(self.t as i32, 0, s) & 255) as f32 / 127.5 - 1.0) * self.shake;
        let (cx, cy) = ((self.cam.0 + jolt(1)).round() as i32, (self.cam.1 + jolt(2)).round() as i32);
        let t = self.t;
        let Screen::Run(run) = &self.screen else { return };
        cls(0x0A0810FF);

        // The back wall of every room in sight, one tiled polygon each.
        let to_screen = Xform::translate(-cx as f32, -cy as f32);
        for r in &run.world.floor.rooms {
            let (x, y) = (r.x * ROOM_W, r.y * ROOM_H);
            if x > cx + W || x + ROOM_W < cx || y > cy + H || y + ROOM_H < cy {
                continue;
            }
            let (x0, y0, x1, y1) = (x as f32, y as f32, (x + ROOM_W) as f32, (y + ROOM_H) as f32);
            let (wall, tint) = match r.theme {
                Theme::Cave => (1, 0xB8D0C8FF),
                Theme::Dunes => (1, 0xFFE0A8FF),
                Theme::Flooded => (0, 0x9CC0F0FF),
                Theme::Forge => (0, 0xFFB090FF),
                Theme::Crypt => (0, 0xC8B8E8FF),
                Theme::Vault => (0, 0xFFE8B0FF),
                _ => (0, WHITE_TINT),
            };
            image(&self.walls[wall]).draw_poly(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], &to_screen, tint, TEX_REPEAT);
        }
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
        for a in &run.potions {
            image(&self.potion).draw(a.x as i32, a.y as i32 + (t / 20 % 2) as i32 - 1, 0);
        }
        for m in &run.mobs {
            if on_screen(m.a.x, m.a.y, 50.0) {
                self.draw_mob(m, t);
            }
        }
        if run.state != State::Dead {
            self.draw_player(run);
        }
        for p in &run.world.parts {
            pset(p.x as i32, p.y as i32, color((p.c >> 8) as Mat, p.c as u8).swap_bytes() | 0xFF);
        }
        self.shine(cx, cy);
        self.draw_lights(cx, cy);
    }

    fn draw_mob(&self, m: &crate::sim::Mob, t: u32) {
        let pics = &self.foes[m.kind as usize];
        let stride = if m.a.vx.abs() > 8.0 { 1 + (m.walk_t / 9.0) as usize % (pics.len().max(2) - 1).max(1) } else { 0 };
        let (frame, sx, sy, tilt) = match m.kind {
            Foe::Slime => {
                let squash = if m.a.ground { 1.0 + math::sin(t as f32 * 0.15) * 0.08 } else { 0.85 };
                (!m.a.ground as usize, squash, 2.0 - squash, 0.0)
            }
            Foe::Bat => ((t / 6 % 2) as usize, 1.0, 1.0, m.a.vx * 0.003),
            Foe::Imp => ((m.act == Act::Wind) as usize, 1.0, 1.0, 0.0),
            _ => (stride.min(pics.len() - 1), 1.0, 1.0, 0.0),
        };
        let k = if m.kind == Foe::Warden { 1.5 } else { 1.0 };
        // Lean back to wind up, forward to strike.
        let lean = match m.act {
            Act::Wind => -0.22,
            Act::Strike if m.t < 14 => 0.35,
            Act::Charge => 0.3,
            _ => 0.0,
        } * m.a.face;
        let p = &pics[frame];
        let (fx, fy) = (m.a.x + m.a.w as f32 / 2.0, m.a.y + m.a.h as f32);
        let at = Xform::translate(-p.w as f32 / 2.0, -p.h as f32).scale(m.a.face * k * sx, k * sy).rotate(tilt + lean).then_translate(fx, fy);
        image(p).draw_xf(&at, WHITE_TINT, 0);
        if m.kind == Foe::Skeleton {
            let a = match m.act {
                Act::Wind => -2.2,
                Act::Strike => (m.t as f32 * 0.5 - 1.6).min(0.7),
                _ => -0.5,
            };
            let a = if m.a.face < 0.0 { core::f32::consts::PI - a } else { a };
            self.held(&self.weapons[0], fx + m.a.face * 3.0, fy - 7.0, a, 0xC8B8A0FF);
        }
        if m.kind == Foe::Brute || m.kind == Foe::Warden {
            let a = match m.act {
                Act::Wind => -2.0,
                Act::Strike => (m.t as f32 * 0.4 - 1.6).min(0.6),
                Act::Hurl => -1.6,
                _ => -0.9,
            };
            let a = if m.a.face < 0.0 { core::f32::consts::PI - a } else { a };
            let w = &self.weapons[2];
            let (hx, hy) = (fx + m.a.face * 7.0 * k, fy - 8.0 * k);
            let at = Xform::translate(-w.w as f32 / 2.0, 1.0 - w.h as f32).scale(k, k).rotate(a + core::f32::consts::FRAC_PI_2).then_translate(hx, hy);
            image(w).draw_xf(&at, 0xB0B0C8FF, 0);
        }
        if m.flash > 0 || (m.act == Act::Wind && m.t / 4 % 2 == 0) {
            blend(Blend::Add);
            image(p).draw_xf(&at, if m.flash > 0 { WHITE_TINT } else { 0xFF805060 }, 0);
            blend(Blend::Alpha);
        }
        if m.hp < m.max_hp && m.kind != Foe::Warden {
            let (x, y, w) = (fx as i32 - 7, m.a.y as i32 - 6, 14);
            rectfill(x, y, w, 2, 0x201020FF);
            rectfill(x, y, (m.hp / m.max_hp * w as f32).ceil() as i32, 2, BLOOD_RED);
        }
    }

    /// Draws a weapon gripped at a point, pointing along `a`.
    fn held(&self, w: &Pic, x: f32, y: f32, a: f32, tint: u32) {
        let m = Xform::translate(-w.w as f32 / 2.0, 1.0 - w.h as f32).rotate(a + core::f32::consts::FRAC_PI_2).then_translate(x, y);
        image(w).draw_xf(&m, tint, 0);
    }

    fn draw_player(&self, run: &Run) {
        let p = &run.p;
        if p.safe > 0 && p.dodge == 0 && p.step == 0 && self.t / 3 % 2 == 0 {
            return;
        }
        let pics = &self.players[p.class as usize];
        let frame = if !p.a.ground {
            3
        } else if p.a.vx.abs() > 12.0 {
            1 + (p.walk_t / 9.0) as usize % 2
        } else {
            0
        };
        let (fx, fy) = (p.a.x + 4.0, p.a.y + 14.0);
        // Squash on landing, stretch in the air.
        let sq = if p.landed > 0 { p.landed as f32 * 0.03 } else if !p.a.ground { -(p.a.vy.abs() * 0.0005).min(0.15) } else { 0.0 };
        let mut m = Xform::translate(-6.0, -14.0).scale(p.a.face * (1.0 + sq), 1.0 - sq);
        if p.dodge > 0 {
            let turn = (13 - p.dodge) as f32 / 13.0 * core::f32::consts::TAU * p.a.face;
            m = m.then_translate(0.0, 7.0).rotate(turn).then_translate(0.0, -7.0);
        } else {
            m = m.rotate(p.a.vx * 0.0012);
        }
        let img = image(&pics[frame]);
        if p.step > 0 {
            // Afterimages trail a shadowstep.
            for i in 1..5 {
                let k = i as f32 * 6.0;
                let d = p.a.vx.hypot(p.a.vy).max(1.0);
                img.draw_xf(&m.then_translate(fx - p.a.vx / d * k, fy - p.a.vy / d * k), rgba(90, 255, 180, 140 - i * 28), 0);
            }
        }
        let at = m.then_translate(fx, fy);
        img.draw_xf(&at, WHITE_TINT, 0);
        if p.flash > 0 {
            blend(Blend::Add);
            img.draw_xf(&at, 0xFF6060FF, 0);
            blend(Blend::Alpha);
        }
        if p.dodge > 0 {
            return;
        }
        let w = &self.weapons[p.class as usize];
        let (mx, my) = p.a.mid();
        let arc = p.class.stats().arc;
        let a = match p.swing {
            _ if p.quake => core::f32::consts::FRAC_PI_2,
            Some(s) => {
                let (wind, swing, rec) = p.timing();
                let k = if s.t < wind {
                    -1.0 - 0.25 * s.t as f32 / wind as f32
                } else if s.t < wind + swing {
                    -1.0 + 2.0 * (s.t - wind + 1) as f32 / swing as f32
                } else {
                    1.0 - 0.6 * (s.t - wind - swing) as f32 / rec as f32
                };
                if s.t >= wind && s.t < wind + swing + 3 {
                    self.trail(p.class, &s, mx, my, k.min(1.0));
                }
                s.angle + s.side * arc * k
            }
            None => {
                let rest = if p.class == Class::Hammer { -2.3 } else { 0.5 };
                if p.a.face < 0.0 { core::f32::consts::PI - rest } else { rest }
            }
        };
        self.held(w, mx + math::cos(a) * 3.0 + p.a.face, my + 1.0 + math::sin(a) * 3.0, a, WHITE_TINT);
    }

    /// The ribbon a weapon leaves behind it: a bent, textured strip.
    fn trail(&self, c: Class, s: &Swing, x: f32, y: f32, k: f32) {
        const N: usize = 8;
        let st = c.stats();
        let (near, far) = (st.reach * 0.45, st.reach + 3.0);
        let mut mesh = [Vertex::default(); N * 6];
        let at = |i: usize, r: f32, v: f32| {
            let u = i as f32 / N as f32;
            let a = s.angle + s.side * st.arc * (-1.0 + (k + 1.0) * u);
            Vertex { x: x + math::cos(a) * r, y: y + math::sin(a) * r, u: u * 16.0, v }
        };
        for i in 0..N {
            let (a, b, c, d) = (at(i, near, 0.0), at(i + 1, near, 0.0), at(i + 1, far, 4.0), at(i, far, 4.0));
            mesh[i * 6..i * 6 + 6].copy_from_slice(&[a, b, c, a, c, d]);
        }
        blend(Blend::Add);
        let tint = [0xA0C8FFD0, 0x90FFC0D0, 0xFFC890E0][c as usize];
        image(&self.streak).draw_tris(&mesh, tint, TEX_LINEAR);
        blend(Blend::Alpha);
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
            add(s.x, s.y, if s.kind == ShotKind::Fire { [1.2, 0.7, 0.3] } else { [0.6, 0.8, 1.2] });
        }
        // Two sweeps, one from each corner, carry light everywhere.
        let mut spread = |i: usize, from: [usize; 4]| {
            let mut l = light[i];
            for (n, j) in from.into_iter().enumerate() {
                let k = if n < 2 { fade[i] } else { fade[i] * (0.65 + 0.35 * fade[i]) };
                for ch in 0..3 {
                    l[ch] = l[ch].max(light[j][ch] * k);
                }
            }
            light[i] = l;
        };
        for y in 1..LH - 1 {
            for x in 1..LW - 1 {
                let i = y * LW + x;
                spread(i, [i - 1, i - LW, i - LW - 1, i - LW + 1]);
            }
            for x in (1..LW - 1).rev() {
                let i = y * LW + x;
                spread(i, [i + 1, i - LW, i - LW - 1, i - LW + 1]);
            }
        }
        for y in (1..LH - 1).rev() {
            for x in (1..LW - 1).rev() {
                let i = y * LW + x;
                spread(i, [i + 1, i + LW, i + LW + 1, i + LW - 1]);
            }
            for x in 1..LW - 1 {
                let i = y * LW + x;
                spread(i, [i - 1, i + LW, i + LW + 1, i + LW - 1]);
            }
        }
        for (o, l) in self.light_px.iter_mut().zip(&self.light) {
            let c = |v: f32, base: f32| ((base + v) * 255.0).min(255.0) as u32;
            *o = c(l[0], 0.24) | c(l[1], 0.22) << 8 | c(l[2], 0.31) << 16 | 0xFF00_0000;
        }
    }

    /// Flames, flying cuts and numbers, drawn over the darkness.
    fn draw_lights(&self, cx: i32, cy: i32) {
        let Screen::Run(run) = &self.screen else { return };
        let glow = image(&self.glow);
        let halo = |x: f32, y: f32, r: f32, c: u32| {
            if x > cx as f32 - r && x < (cx + W) as f32 + r && y > cy as f32 - r && y < (cy + H) as f32 + r {
                let m = Xform::translate(-16.0, -16.0).scale(r / 16.0, r / 16.0).then_translate(x, y);
                glow.draw_xf(&m, c, TEX_LINEAR);
            }
        };
        blend(Blend::Add);
        for (i, &(x, y)) in run.torches.iter().enumerate() {
            let k = math::sin(self.t as f32 * 0.21 + i as f32 * 2.0);
            halo(x as f32, y as f32 - 3.0, 22.0 + k, 0xFF902838);
            halo(x as f32 + k * 0.5, y as f32 - 4.0, 4.0, 0xFFD070FF);
        }
        for s in &run.shots {
            match s.kind {
                ShotKind::Fire => {
                    halo(s.x, s.y, 14.0, 0xFF702860);
                    halo(s.x, s.y, 5.0, 0xFFE080FF);
                }
                ShotKind::Crescent => {
                    let a = s.vy.atan2(s.vx);
                    let swing = Swing { t: 0, angle: a, side: 1.0, combo: 0 };
                    let back = 14.0;
                    self.trail(Class::Sword, &swing, s.x - math::cos(a) * back, s.y - math::sin(a) * back, 1.0);
                    blend(Blend::Add);
                    let up = Swing { side: -1.0, ..swing };
                    self.trail(Class::Sword, &up, s.x - math::cos(a) * back, s.y - math::sin(a) * back, 1.0);
                    blend(Blend::Add);
                }
            }
        }
        if run.p.quake {
            let (x, y) = run.p.a.mid();
            halo(x, y, 18.0, 0xFFA04080);
        }
        blend(Blend::Alpha);
        font(FONT_MICRO, 1);
        for &(x, y, n, t) in &self.pops {
            let a = if t < 24 { 255 } else { 255 - (t - 24) * 20 };
            text!(x as i32 - 3, (y - t as f32 * 0.4) as i32, with_alpha(if n >= 25 { GOLD } else { PAPER }, a as u8), "{n}");
        }
        if run.at_exit() && run.state == State::Play {
            let (x, y) = run.world.floor.exit_pos();
            let s = if !run.exit_open() { "SEALED WHILE THE WARDEN STANDS" } else if run.depth == LAST_FLOOR { "E: ESCAPE" } else { "E: GO DOWN" };
            text_centered(s, x, y - 46, PAPER);
        }
    }

    fn draw_hud(&self) {
        camera(0, 0);
        let Screen::Run(run) = &self.screen else { return };
        let p = &run.p;
        font(FONT_MICRO, 1);
        // Health, and how far off the special is.
        let w = (p.max_hp * 0.7) as i32;
        rectfill(6, 6, w + 2, 9, 0x140E1CFF);
        rectfill(7, 7, w, 7, 0x4A1C28FF);
        rectfill(7, 7, (p.hp / p.max_hp * w as f32).ceil() as i32, 7, if p.hp < p.max_hp * 0.3 && self.t / 12 % 2 == 0 { PAPER } else { BLOOD_RED });
        text!(10, 8, PAPER, "{}/{}", p.hp.ceil() as i32, p.max_hp as i32);
        let full = p.special_cooldown().max(1);
        let ready = p.special_wait == 0;
        rectfill(6, 16, 42, 4, 0x140E1CFF);
        rectfill(7, 17, 40 - 40 * p.special_wait / full, 2, if ready { 0x7AC8FFFF } else { 0x3C5A80FF });
        text!(6, 23, GOLD, "{} GOLD", p.gold);
        text!(6, 31, DIM, "FLOOR {}/{}", run.depth, LAST_FLOOR);
        for (i, b) in p.boons.iter().enumerate() {
            text(b.text().0, 6, 40 + i as i32 * 7, DIM);
        }
        if self.map {
            self.draw_map(run);
        }
        if let Some(m) = run.boss() {
            text_centered("THE WARDEN", W / 2, 196, PAPER);
            rectfill(92, 203, 200, 6, 0x140E1CFF);
            rectfill(93, 204, (m.hp.max(0.0) / m.max_hp * 198.0) as i32, 4, BLOOD_RED);
        }
        if run.depth == 1 && run.theme() == Theme::Start && run.state == State::Play {
            text_centered("A D: WALK   SPACE: JUMP, AGAIN OFF WALLS   S: DROP   SHIFT: DODGE", W / 2, 198, PAPER);
            text_centered("LEFT MOUSE: STRIKE   RIGHT MOUSE: SPECIAL   E: USE THE STAIRS   M: MAP", W / 2, 206, PAPER);
        }
        match run.state {
            State::Play if self.paused => {
                rectfill(0, 0, W, H, 0x00000090);
                text_centered("PAUSED - P TO GO ON", W / 2, H / 2, PAPER);
            }
            State::Play => {}
            State::Choose(boons) => self.draw_boons(run, &boons),
            State::Dead | State::Won => {
                let won = run.state == State::Won;
                let a = (self.over * 3).min(170) as u8;
                rectfill(0, 0, W, H, rgba(8, 4, 12, a));
                if self.over > 40 {
                    font(FONT_8X8, 2);
                    text_centered(if won { "YOU GOT OUT" } else { "BURIED" }, W / 2, 70, if won { GOLD } else { BLOOD_RED });
                    font(FONT_MICRO, 1);
                    let mut s = StrBuf::<96>::new();
                    let secs = run.ticks / 60;
                    let _ = core::fmt::Write::write_fmt(&mut s, format_args!("FLOOR {}   {} KILLS   {} GOLD   {}:{:02}", run.depth, run.kills, p.gold, secs / 60, secs % 60));
                    text_centered(s.as_str(), W / 2, 98, PAPER);
                    if self.over > 70 {
                        text_centered("CLICK OR ENTER", W / 2, 116, DIM);
                    }
                }
            }
        }
    }

    fn draw_boons(&self, run: &Run, boons: &[Boon; 3]) {
        rectfill(0, 0, W, H, 0x0A0612D0);
        font(FONT_8X8, 1);
        text_centered("THE STAIRS GO DOWN", W / 2, 56, PAPER);
        font(FONT_MICRO, 1);
        text_centered("TAKE ONE THING WITH YOU", W / 2, 72, DIM);
        for (i, b) in boons.iter().enumerate() {
            let (x, y) = card(i, 3);
            draw_card(x, y, i == self.choice);
            let (name, what) = b.text();
            let m = Xform::translate(-16.0, -16.0).scale(1.1, 1.1).then_translate(x as f32 + 56.0, y as f32 + 24.0);
            blend(Blend::Add);
            image(&self.glow).draw_xf(&m, [0xFF6060FF, 0xFFE080FF, 0x80FFC0FF, 0xFF80C0FF, 0xE0A070FF, 0xC0E0FFFF, 0x80A0FFFF, 0xFF9040FF][*b as usize], TEX_LINEAR);
            blend(Blend::Alpha);
            text_centered(name, x + 56, y + 46, if i == self.choice { GOLD } else { PAPER });
            for (k, l) in what.split('\n').enumerate() {
                text_centered(l, x + 56, y + 58 + k as i32 * 8, DIM);
            }
        }
        let mut s = StrBuf::<96>::new();
        let _ = core::fmt::Write::write_fmt(&mut s, format_args!("H: DRINK A DRAUGHT, +{} HEALTH FOR {} GOLD  ({} GOLD, {}/{} HEALTH)", DRAUGHT.1 as i32, DRAUGHT.0, run.p.gold, run.p.hp.ceil() as i32, run.p.max_hp as i32));
        text_centered(s.as_str(), W / 2, 200, if run.p.gold >= DRAUGHT.0 { GOLD } else { DIM });
    }

    fn draw_map(&self, run: &Run) {
        let f = &run.world.floor;
        let (cw, ch) = (9, 6);
        let (x0, y0) = (W - 6 - f.w * (cw + 2), 6);
        let here = run.room().map(|r| (r.x, r.y));
        for (r, seen) in f.rooms.iter().zip(&run.seen) {
            if !seen {
                continue;
            }
            let (x, y) = (x0 + r.x * (cw + 2), y0 + r.y * (ch + 2));
            let c = match r.theme {
                Theme::Exit => 0x7A9AFFFF,
                Theme::Vault => GOLD,
                Theme::Start => 0xA8A0B8FF,
                _ => 0x6A6280FF,
            };
            rectfill(x, y, cw, ch, c);
            for (d, dx, dy, w, h) in [(LEFT, -1, 2, 1, 2), (RIGHT, cw, 2, 1, 2), (UP, 4, -1, 2, 1), (DOWN, 4, ch, 2, 1)] {
                if r.doors & d != 0 {
                    rectfill(x + dx, y + dy, w, h, c);
                }
            }
            if here == Some((r.x, r.y)) && self.t / 16 % 3 > 0 {
                rectfill(x + 3, y + 2, 3, 2, PAPER);
            }
        }
    }
}

const LEFT_PAD: u32 = lumen_sdk::LEFT;
const RIGHT_PAD: u32 = lumen_sdk::RIGHT;

/// Reads the controls: WASD and the mouse, or arrows and J K L, or the pad.
fn read_input(cam: (f32, f32), with_mouse: bool) -> Input {
    let k = |c: u8| key(c as u32);
    let p = |c: u8| keyp(c as u32);
    let left = k(b'A') || btn(LEFT_PAD);
    let right = k(b'D') || btn(RIGHT_PAD);
    let (mx, my) = mouse();
    Input {
        walk: right as i32 - left as i32,
        down: k(b'S') || btn(lumen_sdk::DOWN),
        jump: p(b'W') || keyp(keys::SPACE) || btnp(lumen_sdk::UP),
        jump_held: k(b'W') || key(keys::SPACE) || btn(lumen_sdk::UP),
        attack: mouse_buttons() & MOUSE_LEFT != 0 || k(b'J') || k(b'X'),
        special: mouse_pressed() & MOUSE_RIGHT != 0 || p(b'K') || p(b'C') || p(b'Q'),
        dodge: keyp(keys::SHIFT) || p(b'L') || p(b'V'),
        enter: p(b'E') || keyp(keys::ENTER),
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
fn blit_window(g: &Grid, wx: i32, wy: i32, dx: i32, dy: i32, w: i32, h: i32) {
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

/// Top-left corner of card `i` of `n`.
fn card(i: usize, n: i32) -> (i32, i32) {
    (W / 2 - n * 58 + i as i32 * 116 + 2, 102)
}

fn card_at((x, y): (i32, i32), n: i32) -> Option<usize> {
    (0..n as usize).find(|&i| {
        let (cx, cy) = card(i, n);
        x >= cx && y >= cy && x < cx + 112 && y < cy + 92
    })
}

fn draw_card(x: i32, y: i32, on: bool) {
    rrectfill(x, y, 112, 92, 4, if on { 0x3A2C4CFF } else { 0x211A2EFF });
    rrect(x, y, 112, 92, 4, if on { GOLD } else { 0x4A4060FF });
}

fn text_wrapped(s: &str, x: i32, y: i32, cols: usize, c: u32) {
    let (mut line, mut col) = (0, 0);
    for word in s.split(' ') {
        if col > 0 && col + word.len() > cols {
            (line, col) = (line + 1, 0);
        }
        text(word, x + col as i32 * 4, y + line * 7, c);
        col += word.len() + 1;
    }
}
