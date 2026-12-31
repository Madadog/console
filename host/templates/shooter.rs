//! NAME: a shooter for the Amigo fantasy console.
//! F5 builds and runs it. Esc comes back here.

use amigo_sdk::*;

static SPRITES: Image = include_sheet!("../assets/sprites.bmp");
static TUNES: Tunes = include_tunes!("../assets/sounds.txt");

const W: i32 = 160;
const H: i32 = 180;
/// Numbers of sprites in the sheet.
const SHIP: i32 = 32;
const SHOT: i32 = 34;
const SAUCER: i32 = 35;
const BLAST: i32 = 37;

#[derive(Clone, Copy)]
struct Thing {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// Frames it has been there.
    age: i32,
}

struct Game {
    x: f32,
    y: f32,
    shots: Vec<Thing>,
    saucers: Vec<Thing>,
    blasts: Vec<Thing>,
    wait: i32,
    score: i32,
    best: i32,
    lives: i32,
    /// Frames for which nothing can hurt the ship.
    safe: i32,
    music: Music,
}

impl Game {
    fn new_game(&mut self) {
        (self.x, self.y) = (W as f32 / 2.0 - 4.0, 150.0);
        self.shots.clear();
        self.saucers.clear();
        (self.score, self.lives, self.safe) = (0, 3, 90);
    }
}

fn near(a: &Thing, x: f32, y: f32, reach: f32) -> bool {
    (a.x - x).abs() < reach && (a.y - y).abs() < reach
}

impl Cart for Game {
    fn init() -> Self {
        set_mode(W, H, Mode::Indexed);
        SPRITES.use_as_sheet(8, 8);
        let mut best = [0; 4];
        load(&mut best);
        let mut g = Game {
            x: 0.0,
            y: 0.0,
            shots: Vec::new(),
            saucers: Vec::new(),
            blasts: Vec::new(),
            wait: 0,
            score: 0,
            best: i32::from_le_bytes(best),
            lives: 0,
            safe: 0,
            music: Music::new(),
        };
        g.new_game();
        g.music.play();
        g
    }

    fn update(&mut self) {
        self.music.update(&TUNES);
        if self.lives == 0 {
            if btnp(START) || btnp(BTN_A) {
                self.new_game();
            }
            return;
        }

        self.x = (self.x + (btn(RIGHT) as i32 - btn(LEFT) as i32) as f32 * 1.6).clamp(0.0, W as f32 - 8.0);
        self.y = (self.y + (btn(DOWN) as i32 - btn(UP) as i32) as f32 * 1.6).clamp(90.0, H as f32 - 10.0);
        self.safe -= 1;
        self.wait -= 1;
        if btn(BTN_A) && self.wait <= 0 {
            self.wait = 9;
            self.shots.push(Thing { x: self.x, y: self.y - 6.0, vx: 0.0, vy: -4.0, age: 0 });
            TUNES.play("shoot");
        }

        // More of them come, the longer it goes on.
        if random() % (50 - (self.score / 100).min(35)) as u32 == 0 {
            self.saucers.push(Thing { x: rnd() * (W - 8) as f32, y: -8.0, vx: rnd() - 0.5, vy: 0.6 + rnd(), age: 0 });
        }

        for t in self.shots.iter_mut().chain(&mut self.saucers).chain(&mut self.blasts) {
            t.x += t.vx;
            t.y += t.vy;
            t.age += 1;
        }
        for s in &mut self.saucers {
            if s.x < 0.0 || s.x > (W - 8) as f32 {
                s.vx = -s.vx;
            }
        }

        // Shots that hit something, and saucers that were hit.
        let Game { shots, saucers, blasts, score, .. } = self;
        saucers.retain(|s| {
            let Some(hit) = shots.iter().position(|t| near(t, s.x, s.y, 7.0)) else { return s.y < H as f32 };
            shots.swap_remove(hit);
            blasts.push(Thing { vx: 0.0, vy: 0.3, age: 0, ..*s });
            *score += 10;
            TUNES.play("boom");
            false
        });
        shots.retain(|t| t.y > -8.0);
        blasts.retain(|b| b.age < 16);

        if self.safe <= 0 && self.saucers.iter().any(|s| near(s, self.x, self.y, 6.0)) {
            self.blasts.push(Thing { x: self.x, y: self.y, vx: 0.0, vy: 0.0, age: 0 });
            self.lives -= 1;
            self.safe = 90;
            TUNES.play("hurt");
            if self.lives == 0 && self.score > self.best {
                self.best = self.score;
                save(&self.best.to_le_bytes());
            }
        }
    }

    fn draw(&mut self) {
        cls(col::BLACK);
        for i in 0..60 {
            let speed = 1 + i % 3;
            pset(i * 61 % W, (i * 37 + frame() as i32 * speed / 2) % H, [col::SLATE, col::GREY, col::WHITE][(i % 3) as usize]);
        }
        for t in &self.shots {
            spr(SHOT, t.x as i32, t.y as i32, 0);
        }
        for s in &self.saucers {
            spr(SAUCER + s.age / 8 % 2, s.x as i32, s.y as i32, 0);
        }
        if self.lives > 0 && (self.safe <= 0 || self.safe / 4 % 2 == 0) {
            spr(SHIP + (frame() / 4 % 2) as i32, self.x as i32, self.y as i32, 0);
        }
        for b in &self.blasts {
            spr(BLAST + b.age / 8, b.x as i32, b.y as i32, 0);
        }
        text!(4, 3, col::WHITE, "{}", self.score);
        for i in 0..self.lives {
            spr(SHIP, W - 12 - i * 9, 2, 0);
        }
        if self.lives == 0 {
            text_centered("GAME OVER", W / 2, 70, col::RED);
            font(FONT_SMALL, 1);
            text!(48, 84, col::GREY, "Best {}", self.best);
            text_centered("Z to try again", W / 2, 96, col::WHITE);
            font(FONT_8X8, 1);
        }
    }
}

cart!(Game);
