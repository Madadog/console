//! Dodge: a small complete game. Indexed 160x144.
//!
//! Arrows move, avoid rocks, catch stars. Z / Enter to start.
//! Demonstrates the sprite sheet, tilemap, palette flashes, fill patterns and
//! persistent save data (high score).

use lumen_sdk::*;

const W: i32 = 160;
const H: i32 = 144;
const GROUND: i32 = H - 16;

const SPR_SHIP: i32 = 0;
const SPR_ROCK: i32 = 1;
const SPR_STAR: i32 = 2;
const SPR_GRASS: u8 = 3;
const SPR_DIRT: u8 = 4;
const SPR_HEART: i32 = 5;

static SPRITES: [[u8; 64]; 6] = [
    art("...77...
         ..7cc7..
         ..7cc7..
         .77cc77.
         7bb77bb7
         7b7777b7
         .7.44.7.
         ...55..."),
    art("..dddd..
         .dddeed.
         ddeddded
         ddddddde
         deddeddd
         dddddedd
         .deddde.
         ..eeee.."),
    art("...66...
         ...66...
         66677666
         .666666.
         ..6666..
         .666666.
         .66..66.
         ........"),
    art("99999999
         98999899
         99999999
         aaaaaaaa
         aaeaaaae
         aaaaaaaa
         aeaaaeaa
         aaaaaaaa"),
    art("aaaaaaaa
         aaaeaaaa
         aaaaaaea
         aaaaaaaa
         aeaaaaaa
         aaaaaeaa
         aaaaaaaa
         aaeaaaaa"),
    art(".44.44..
         4444444.
         4474444.
         4444444.
         .44444..
         ..444...
         ...4....
         ........"),
];

#[derive(PartialEq)]
enum State {
    Title,
    Play,
    Over,
}

#[derive(Clone, Copy)]
struct Thing {
    x: f32,
    y: f32,
    vy: f32,
    star: bool,
    spin: u32,
}

struct Spark {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: i32,
}

struct Dodge {
    sheet: Vec<u8>,
    tiles: Vec<u8>,
    stars_bg: Vec<(i32, i32, i32)>,
    state: State,
    px: f32,
    py: f32,
    lives: i32,
    hurt: i32,
    score: u32,
    best: u32,
    new_best: bool,
    things: Vec<Thing>,
    sparks: Vec<Spark>,
    t: u32,
}

impl Dodge {
    fn reset(&mut self) {
        self.px = (W / 2 - 4) as f32;
        self.py = (GROUND - 12) as f32;
        self.lives = 3;
        self.hurt = 0;
        self.score = 0;
        self.new_best = false;
        self.things.clear();
        self.sparks.clear();
        self.t = 0;
    }

    fn burst(&mut self, x: f32, y: f32, n: i32) {
        for _ in 0..n {
            let a = rnd() * core::f32::consts::TAU;
            let s = 0.5 + rnd() * 1.5;
            self.sparks.push(Spark { x, y, vx: math::cos(a) * s, vy: math::sin(a) * s, life: 20 + rnd_range(0, 20) });
        }
    }

    fn play(&mut self) {
        self.t += 1;
        let speed = 1.4;
        if btn(LEFT) { self.px -= speed }
        if btn(RIGHT) { self.px += speed }
        if btn(UP) { self.py -= speed }
        if btn(DOWN) { self.py += speed }
        self.px = self.px.clamp(0.0, (W - 8) as f32);
        self.py = self.py.clamp(12.0, (GROUND - 8) as f32);

        // Spawn: difficulty ramps with time.
        let level = 1.0 + self.t as f32 / 900.0;
        if rnd() < 0.03 * level {
            let star = rnd() < 0.2;
            self.things.push(Thing {
                x: rnd_range(0, W - 8) as f32,
                y: -8.0,
                vy: (0.6 + rnd() * 0.8) * level.min(3.0),
                star,
                spin: random() % 4,
            });
        }
        if self.t.is_multiple_of(60) {
            self.score += 1;
        }
        if self.hurt > 0 {
            self.hurt -= 1;
        }

        let (px, py) = (self.px, self.py);
        let mut hit = None;
        let mut caught = Vec::new();
        self.things.retain(|th| th.y < GROUND as f32);
        for (i, th) in self.things.iter_mut().enumerate() {
            th.y += th.vy;
            if (th.x - px).abs() < 6.0 && (th.y - py).abs() < 6.0 {
                if th.star {
                    caught.push(i);
                } else if hit.is_none() {
                    hit = Some(i);
                }
            }
        }
        for &i in caught.iter().rev() {
            let th = self.things.remove(i);
            self.score += 10;
            self.burst(th.x + 4.0, th.y + 4.0, 8);
        }
        if let Some(i) = hit {
            if self.hurt == 0 {
                let th = self.things.remove(i.min(self.things.len().saturating_sub(1)));
                self.burst(th.x + 4.0, th.y + 4.0, 24);
                self.lives -= 1;
                self.hurt = 90;
                if self.lives <= 0 {
                    self.state = State::Over;
                    if self.score > self.best {
                        self.best = self.score;
                        self.new_best = true;
                        save(&self.best.to_le_bytes());
                    }
                }
            }
        }
    }

    fn draw_world(&self) {
        // Parallax starfield.
        for &(x, y, s) in &self.stars_bg {
            let yy = (y + (frame() as i32 * s) / 4) % GROUND;
            pset(x, yy, if s > 2 { col::WHITE } else { col::SLATE });
        }
        // Scrolling ground strip from the tilemap.
        let scroll = (frame() / 2 % 8) as i32;
        map(&self.tiles, 21, 0, 0, 21, 2, -scroll, GROUND, -1);

        for th in &self.things {
            let flags = [0, FLIP_X, FLIP_Y, ROT_90][((th.spin + frame() / 10) % 4) as usize];
            spr(if th.star { SPR_STAR } else { SPR_ROCK }, th.x as i32, th.y as i32, if th.star { 0 } else { flags });
        }
        for s in &self.sparks {
            let c = if s.life > 25 { col::YELLOW } else if s.life > 12 { col::ORANGE } else { col::RED };
            pset(s.x as i32, s.y as i32, c);
        }
    }

    fn draw_ship(&self) {
        if self.hurt > 0 && (self.hurt / 4) % 2 == 0 {
            // Flash white by remapping every colour of the sprite.
            for c in 1..16 {
                pal(c, col::WHITE);
            }
        }
        spr(SPR_SHIP, self.px as i32, self.py as i32, 0);
        pal_reset();
    }

    fn hud(&self) {
        rectfill(0, 0, W, 10, col::BLACK);
        font(FONT_MICRO, 1);
        text!(2, 2, col::WHITE, "SCORE {}", self.score);
        text!(64, 2, col::GREY, "BEST {}", self.best);
        for i in 0..self.lives {
            spr(SPR_HEART, W - 10 - i * 9, 1, 0);
        }
    }

    fn panel(&self, title: &str, lines: &[&str]) {
        pattern(0b1010_0101_1010_0101);
        rectfill(0, 0, W, H, col::NAVY);
        pattern(0);
        rrectfill(4, 34, W - 8, 70, 6, col::NAVY);
        rrect(4, 34, W - 8, 70, 6, col::SKY);
        font(FONT_8X8, 2);
        text_centered(title, W / 2 + 1, 43, col::PURPLE);
        text_centered(title, W / 2, 42, col::YELLOW);
        font(FONT_MICRO, 1);
        for (i, l) in lines.iter().enumerate() {
            text_centered(l, W / 2, 68 + i as i32 * 8, col::WHITE);
        }
    }
}

impl Cart for Dodge {
    fn init() -> Self {
        set_mode(W, H, Mode::Indexed);
        // Pack the individual sprites into one 48x8 sheet (6 cells in a row).
        let n = SPRITES.len();
        let mut sheet = vec![0u8; n * 64];
        for (i, s) in SPRITES.iter().enumerate() {
            for y in 0..8 {
                for x in 0..8 {
                    sheet[y * n * 8 + i * 8 + x] = s[y * 8 + x];
                }
            }
        }
        let mut tiles = vec![SPR_GRASS; 21];
        tiles.extend([SPR_DIRT; 21]);
        let stars_bg = (0..40).map(|_| (rnd_range(0, W), rnd_range(0, GROUND), rnd_range(1, 4))).collect();
        let mut best = [0u8; 4];
        let best = match load(&mut best) {
            Some(4) => u32::from_le_bytes(best),
            _ => 0,
        };
        let mut g = Dodge {
            sheet,
            tiles,
            stars_bg,
            state: State::Title,
            px: 0.0,
            py: 0.0,
            lives: 3,
            hurt: 0,
            score: 0,
            best,
            new_best: false,
            things: Vec::new(),
            sparks: Vec::new(),
            t: 0,
        };
        g.reset();
        // The sheet lives in the cart struct, which lives for the whole program.
        Image::new(&g.sheet, 8, (n * 8) as i32, 8).use_as_sheet(8, 8);
        log!("dodge: best score {}", g.best);
        g
    }

    fn update(&mut self) {
        let go = btnp(BTN_A) || btnp(START);
        match self.state {
            State::Title if go => {
                self.reset();
                self.state = State::Play;
            }
            State::Over if go => {
                self.reset();
                self.state = State::Play;
            }
            State::Play => self.play(),
            _ => {}
        }
        for s in &mut self.sparks {
            s.x += s.vx;
            s.y += s.vy;
            s.vy += 0.05;
            s.life -= 1;
        }
        self.sparks.retain(|s| s.life > 0);
    }

    fn draw(&mut self) {
        cls(col::BLACK);
        self.draw_world();
        match self.state {
            State::Title => self.panel("DODGE", &["AVOID ROCKS, CATCH STARS", "ARROWS MOVE", "PRESS Z TO START"]),
            State::Play => {
                self.draw_ship();
                self.hud();
            }
            State::Over => {
                self.hud();
                let mut s = StrBuf::<32>::new();
                let _ = core::fmt::Write::write_fmt(&mut s, format_args!("SCORE {}", self.score));
                let best = if self.new_best { "NEW BEST!" } else { "" };
                self.panel("GAME OVER", &[s.as_str(), best, "PRESS Z TO RETRY"]);
            }
        }
    }
}

cart!(Dodge);
