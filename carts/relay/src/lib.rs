//! RELAY — a first-person shooter for the Lumen console.
//!
//! A raycaster: walls are textured columns, the floor and ceiling are runs
//! of flat colour per tile, enemies and pickups are billboards clipped
//! against a depth buffer. Everything is drawn with the console's own blits
//! and fills; textures and sprites are painted by code at start-up.
//!
//! Mouse look grabs the pointer (Esc gives it back and pauses); WASD moves.

pub mod art;
pub mod world;

#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod sfx;

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
mod cart {
    use crate::game::{Game, H, W};
    use lumen_sdk::*;

    struct Relay(Game);

    impl Cart for Relay {
        fn init() -> Self {
            set_mode(W, H, Mode::Rgba);
            Relay(Game::new())
        }
        fn update(&mut self) {
            self.0.update();
        }
        fn draw(&mut self) {
            self.0.draw();
        }
    }

    cart!(Relay);
}
