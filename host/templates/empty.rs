//! NAME: a cart for the Amigo fantasy console.
//! F5 builds and runs it. Esc comes back here.

use amigo_sdk::*;

struct Game {
    x: i32,
    y: i32,
}

impl Cart for Game {
    fn init() -> Self {
        // Any size from 16x16 to 1280x720. Mode::Rgba has all colours.
        set_mode(320, 180, Mode::Indexed);
        Game { x: 160, y: 90 }
    }

    fn update(&mut self) {
        if btn(LEFT) { self.x -= 2 }
        if btn(RIGHT) { self.x += 2 }
        if btn(UP) { self.y -= 2 }
        if btn(DOWN) { self.y += 2 }
    }

    fn draw(&mut self) {
        cls(col::NAVY);
        circfill(self.x, self.y, 12, col::ORANGE);
        text!(4, 4, col::WHITE, "Hello! x = {}, y = {}", self.x, self.y);
    }
}

cart!(Game);
