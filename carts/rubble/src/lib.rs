//! RUBBLE — a falling-sand dungeon crawler for the Lumen console.
//!
//! Every pixel of the dungeon is a cell of some material: sand pours, water
//! levels out, oil burns, lava sets. Solid pixels that lose their hold on the
//! walls become rigid bodies, which Rapier moves and blows break apart.
//!
//! `cells.rs` is the falling-sand grid, `gen.rs` lays out and paints floors,
//! `world.rs` ties the grid to the rigid bodies and streams chunks, and
//! `sim.rs` has the player, the foes and the rules. None of them call the
//! console, so they build natively and are tested. `game.rs` draws and plays.

pub mod art;
pub mod cells;
pub mod gen;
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

    struct Rubble(Game);

    impl Cart for Rubble {
        fn init() -> Self {
            set_mode(W, H, Mode::Rgba);
            Rubble(Game::new())
        }
        fn update(&mut self) {
            self.0.update();
        }
        fn draw(&mut self) {
            self.0.draw();
        }
    }

    cart!(Rubble);
}
