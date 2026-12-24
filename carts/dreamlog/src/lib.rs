//! DREAMLOG: a top-down adventure for the Lumen console, played in two books.
//! By day you write; by night you walk about in what you wrote.
//!
//! What the cart is about, and how its parts fit, is in `DESIGN.md`. Every
//! sentence is in `script.rs` and every map in `maps.rs`. The rules (`sim.rs`,
//! `presence.rs`, `days.rs`) make no console calls, so they build natively and
//! are tested: `solve.rs` proves that each dream can be got through, and
//! `bot.rs` plays the whole thing.

pub mod days;
pub mod deep;
pub mod hearing;
pub mod maps;
pub mod presence;
pub mod samples;
pub mod score;
pub mod script;
pub mod sim;
pub mod words;
pub mod world;

#[cfg(test)]
mod bot;
#[cfg(test)]
mod solve;
#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
mod art;
#[cfg(target_arch = "wasm32")]
mod curve_view;
#[cfg(target_arch = "wasm32")]
mod deep_view;
#[cfg(target_arch = "wasm32")]
mod dream_view;
#[cfg(target_arch = "wasm32")]
mod flat_view;
#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod hearing_view;
#[cfg(target_arch = "wasm32")]
mod log_view;
#[cfg(target_arch = "wasm32")]
mod sfx;
#[cfg(target_arch = "wasm32")]
mod street_view;

#[cfg(target_arch = "wasm32")]
mod cart {
    use crate::art::{H, W};
    use crate::game::Game;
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
