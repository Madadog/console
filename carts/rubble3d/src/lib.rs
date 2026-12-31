//! RUBBLE 3D: down through seven layers of a dungeon in which every cell can be
//! broken, burnt, melted or brought down on somebody. One cell is a fourteenth
//! as tall as the player.
//!
//! The game's rules are plain Rust and make no calls to the console, so they are
//! built and tested natively. What draws and sounds is only built for the cart.

pub mod actor;
pub mod arms;
pub mod airs;
pub mod atlas;
pub mod realm;
pub mod bodies;
pub mod bot;
pub mod cast;
pub mod cells;
pub mod crew;
pub mod dens;
pub mod figure;
pub mod foes;
pub mod gen;
pub mod kinds;
pub mod ladder;
pub mod light;
pub mod keep;
pub mod squeeze;
pub mod limp;
pub mod hang;
pub mod lords;
pub mod machines;
pub mod maths;
pub mod nav;
pub mod party;
pub mod hand;
pub mod wire;
pub mod player;
pub mod run;
pub mod save;
pub mod shots;
pub mod site;
pub mod sky;
pub mod specials;
pub mod relics;
pub mod stalls;
pub mod trial;
pub mod stuff;
pub mod tricks;
pub mod twists;
pub mod wilds;
pub mod pelts;
pub mod folk;
pub mod mend;
pub mod town;

pub mod art;
pub mod mesh;

#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod hud;
#[cfg(target_arch = "wasm32")]
mod together;
#[cfg(target_arch = "wasm32")]
mod outside;
#[cfg(target_arch = "wasm32")]
mod scene;
#[cfg(target_arch = "wasm32")]
mod sound;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_foes;
#[cfg(test)]
mod tests_rooms;
#[cfg(test)]
mod tests_relics;
#[cfg(test)]
mod tests_lands;
#[cfg(test)]
mod tests_wilds;
#[cfg(test)]
mod tests_town;
#[cfg(test)]
mod tests_limp;
#[cfg(test)]
mod tests_keep;
#[cfg(test)]
mod tests_party;

#[cfg(target_arch = "wasm32")]
mod cart {
    use crate::game::Game;
    use crate::scene::{H, W};
    use amigo_sdk::*;

    struct Rubble(Game);

    impl Cart for Rubble {
        fn init() -> Self {
            set_mode(W, H, Mode::Gl);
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
