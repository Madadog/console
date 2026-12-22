//! DREAMLOG — a top-down action adventure for the Lumen console.
//!
//! Someone who will not open their front door goes to bed instead, and
//! brings six things back from six places that open onto each other.
//!
//! The maps (`world.rs`) and the rules (`sim.rs`) make no console calls, so
//! they build natively and are tested. `game.rs` draws and plays them.

pub mod sim;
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

    struct Dreamlog(Game);

    impl Cart for Dreamlog {
        fn init() -> Self {
            set_mode(W, H, Mode::Rgba);
            Dreamlog(Game::new())
        }
        fn update(&mut self) {
            self.0.update();
        }
        fn draw(&mut self) {
            self.0.draw();
        }
    }

    cart!(Dreamlog);
}
