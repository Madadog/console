//! NAME: a platformer for the Amigo fantasy console.
//! F5 builds and runs it. Esc comes back here.

use amigo_sdk::*;

static SPRITES: Image = include_sheet!("../assets/sprites.bmp");
static LEVEL: TileMap = include_map!("../assets/map.csv");
static TUNES: Tunes = include_tunes!("../assets/sounds.txt");

const W: i32 = 320;
const H: i32 = 180;
/// Tiles are 8 pixels wide. These are their numbers in the sprite sheet.
const COIN: u8 = 5;
const SPIKES: u8 = 19;
const FLAG: u8 = 20;
const CELLS: usize = (LEVEL_W * LEVEL_H) as usize;
const LEVEL_W: i32 = 80;
const LEVEL_H: i32 = 23;

/// Tiles 16 to 18 are ground.
fn solid(t: u8) -> bool {
    (16..=18).contains(&t)
}

struct Game {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    left: bool,
    grounded: bool,
    /// Frames for which a jump still counts after walking off an edge.
    coyote: i32,
    coins: i32,
    /// Which cells have had their coin taken.
    taken: [bool; CELLS],
    won: bool,
    music: Music,
}

impl Game {
    fn tile(&self, x: f32, y: f32) -> u8 {
        LEVEL.at(x as i32 >> 3, y as i32 >> 3)
    }

    /// Whether the player would be inside the ground at (x, y).
    fn hits(&self, x: f32, y: f32) -> bool {
        [(1.0, 0.0), (6.0, 0.0), (1.0, 7.0), (6.0, 7.0)].iter().any(|&(dx, dy)| solid(self.tile(x + dx, y + dy)))
    }

    fn start_again(&mut self) {
        (self.x, self.y, self.vx, self.vy) = (24.0, 100.0, 0.0, 0.0);
    }
}

impl Cart for Game {
    fn init() -> Self {
        set_mode(W, H, Mode::Indexed);
        SPRITES.use_as_sheet(8, 8);
        let mut music = Music::new();
        music.play();
        Game {
            x: 24.0,
            y: 100.0,
            vx: 0.0,
            vy: 0.0,
            left: false,
            grounded: false,
            coyote: 0,
            coins: 0,
            taken: [false; CELLS],
            won: false,
            music,
        }
    }

    fn update(&mut self) {
        self.music.update(&TUNES);

        // Walking.
        let push = btn(RIGHT) as i32 - btn(LEFT) as i32;
        self.vx = (self.vx + push as f32 * 0.25) * 0.86;
        if push != 0 {
            self.left = push < 0;
        }

        // Jumping: higher for as long as the button is held.
        self.coyote = if self.grounded { 6 } else { self.coyote - 1 };
        if btnp(BTN_A) && self.coyote > 0 {
            self.vy = -3.6;
            self.coyote = 0;
            TUNES.play("jump");
        }
        self.vy += if btn(BTN_A) && self.vy < 0.0 { 0.14 } else { 0.28 };
        self.vy = self.vy.min(4.0);

        // Moving, one way at a time, a pixel at most, up to whatever is there.
        for _ in 0..4 {
            if self.hits(self.x + self.vx / 4.0, self.y) {
                self.vx = 0.0;
            }
            self.x += self.vx / 4.0;
        }
        self.grounded = false;
        for _ in 0..4 {
            if self.hits(self.x, self.y + self.vy / 4.0) {
                self.grounded = self.vy > 0.0;
                self.vy = 0.0;
            }
            self.y += self.vy / 4.0;
        }

        // What the player is touching.
        let (cx, cy) = (self.x + 4.0, self.y + 4.0);
        let cell = ((cy as i32 >> 3) * LEVEL_W + (cx as i32 >> 3)) as usize;
        match self.tile(cx, cy) {
            COIN if !self.taken[cell] => {
                self.taken[cell] = true;
                self.coins += 1;
                TUNES.play("coin");
            }
            SPIKES => {
                TUNES.play("hurt");
                self.start_again();
            }
            FLAG if !self.won => {
                self.won = true;
                TUNES.play("power");
            }
            _ => {}
        }
        if self.y > H as f32 + 20.0 {
            TUNES.play("hurt");
            self.start_again();
        }
    }

    fn draw(&mut self) {
        cls(col::NAVY);
        // The camera follows, and stops at the ends of the level.
        let cam = (self.x as i32 - W / 2).clamp(0, LEVEL.w * 8 - W);
        for i in 0..40 {
            // Stars that move by less than the ground does.
            pset((i * 97 - cam / 4).rem_euclid(W), i * 53 % 110, col::SLATE);
        }
        camera(cam, 0);
        LEVEL.draw(0, 0);
        for (i, _) in self.taken.iter().enumerate().filter(|(_, t)| **t) {
            let i = i as i32;
            rectfill(i % LEVEL_W * 8, i / LEVEL_W * 8, 8, 8, col::NAVY);
        }

        let pose = if !self.grounded {
            4
        } else if self.vx.abs() > 0.2 {
            2 + (frame() / 6 % 2) as i32
        } else {
            1
        };
        spr(pose, self.x as i32, self.y as i32, if self.left { FLIP_X } else { 0 });

        camera(0, 0);
        text!(4, 4, col::YELLOW, "Coins {}", self.coins);
        if self.won {
            text_centered("You made it!", W / 2, 60, col::WHITE);
        }
    }
}

cart!(Game);
