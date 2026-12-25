//! GLEAN — an action roguelike for the Lumen console.
//!
//! Fight down through nine floors, and three more under them. Caches hand
//! you a skill, a rune to bolt onto one, or a rank; every level a boon. Runes
//! stack without limit and change what a skill does (fork it, echo it, link
//! it to the next one), and some pairs spell a word that does something
//! neither rune does, so a run is the build you pile up.
//!
//! The rules (`sim.rs`) are plain Rust with no console calls, so they build
//! natively and are tested, a bot included. So do the notes of the music
//! (`score.rs`) and what the codex has seen (`codex.rs`). `game.rs` draws and
//! plays them.

pub mod bot;
pub mod codex;
pub mod score;
pub mod sim;

#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod music;
#[cfg(target_arch = "wasm32")]
mod sfx;

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
mod cart {
    use crate::game::{Game, H, W};
    use lumen_sdk::*;

    struct Glean(Game);

    impl Cart for Glean {
        fn init() -> Self {
            set_mode(W, H, Mode::Rgba);
            Glean(Game::new())
        }
        fn update(&mut self) {
            self.0.update();
        }
        fn draw(&mut self) {
            self.0.draw();
        }
    }

    cart!(Glean);
}
