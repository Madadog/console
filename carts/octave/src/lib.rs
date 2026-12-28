//! OCTAVE — a dungeon crawler in a world of octahedra, for the Amigo console.
//!
//! Every cell of the dungeon is an octahedron with its tips cut off, the one kind
//! that fills space, and is made of some stuff: sand pours, water levels out,
//! lava sets, spores burn. Whatever is solid can be broken, and what nothing
//! holds up any more comes down as a rigid body.
//!
//! `cells.rs` is that world and `bodies.rs` what falls in it. `gen.rs` lays out
//! the floors, which `themes.rs` describes. `run.rs` has the player and the
//! rules, `foes.rs` who is in the way, `hero.rs` and `items.rs` the numbers, and
//! `nav.rs` how one gets about. `bot.rs` plays by itself. None of them call the
//! console, so they build natively and are tested.
//!
//! `mesh.rs` and `models.rs` turn all that into stamps for the console's 3D
//! functions and `scene.rs` draws them; `hud.rs` is what lies over it, and
//! `sound.rs` what one hears. `game.rs` ties it together.

pub mod actor;
pub mod bodies;
pub mod bot;
pub mod cells;
pub mod foes;
pub mod gen;
pub mod hero;
pub mod items;
pub mod maths;
pub mod mesh;
pub mod models;
pub mod nav;
pub mod run;
pub mod save;
pub mod stuff;
pub mod themes;

#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod hud;
#[cfg(target_arch = "wasm32")]
mod scene;
#[cfg(target_arch = "wasm32")]
mod sound;

#[cfg(test)]
mod tests;

#[cfg(target_arch = "wasm32")]
mod cart {
    use crate::game::Game;
    use crate::scene::{H, W};
    use amigo_sdk::*;

    struct Octave(Game);

    impl Cart for Octave {
        fn init() -> Self {
            set_mode(W, H, Mode::Rgba);
            Octave(Game::new())
        }
        fn update(&mut self) {
            self.0.update();
        }
        fn draw(&mut self) {
            self.0.draw();
        }
    }

    cart!(Octave);
}
