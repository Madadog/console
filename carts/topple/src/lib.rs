//! TOPPLE — down and out of a tower that is being brought down, for the
//! Amigo console.
//!
//! The tower stands on an island in the sky and is built of cells: cubes, and
//! cubes cut to ramps, wedges and pillars. It bears its own weight. Whoever
//! takes something away from it puts more on the rest, until it cracks, leans
//! and falls, in pieces, onto whoever is underneath.
//!
//! `world.rs` is the cells and `shapes.rs` their forms. `loads.rs` works out
//! what holds, `bodies.rs` moves what doesn't, and `site.rs` lets the two at
//! each other. `gen.rs` builds the towers. `actor.rs` is anybody on foot and
//! `legs.rs` how the player gets about; `foes.rs` is who is in the way, `nav.rs`
//! how they find theirs, and `run.rs` has the rules. `bot.rs` plays by itself.
//! None of them call the console, so they build natively and are tested.
//!
//! `art.rs` paints the textures and `mesh.rs` makes triangles, with the light on
//! them. `scene.rs` draws that with the console's 3D functions, `hud.rs` is what
//! lies over it and `sound.rs` what one hears. `game.rs` ties it together.

pub mod actor;
pub mod art;
pub mod bodies;
pub mod bot;
pub mod foes;
pub mod gen;
pub mod legs;
pub mod loads;
pub mod maths;
pub mod mesh;
pub mod nav;
pub mod run;
pub mod save;
pub mod shapes;
pub mod site;
pub mod stuff;
pub mod world;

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

    struct Topple(Game);

    impl Cart for Topple {
        fn init() -> Self {
            set_mode(W, H, Mode::Gl);
            Topple(Game::new())
        }
        fn update(&mut self) {
            self.0.update();
        }
        fn draw(&mut self) {
            self.0.draw();
        }
    }

    cart!(Topple);
}
