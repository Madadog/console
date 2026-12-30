//! RUBBLE — a falling-sand dungeon crawler for the Amigo console.
//!
//! Every pixel of the dungeon is a cell of some material: sand pours, water
//! levels out, oil burns, lava sets. Solid pixels that lose their hold on the
//! walls become rigid bodies, which Rapier moves and blows break apart.
//!
//! The world is one piece: seven lands under the sky, and layers of dungeon under
//! each. `atlas.rs` says what is where, `gen.rs` lays out and paints a layer and
//! `lands.rs` a land, and `streams.rs` gets whatever is near ready in time.
//!
//! `cells.rs` is the falling-sand grid, `world.rs` ties it to the rigid bodies
//! and streams chunks, and `sim.rs` has the player, the foes and the rules;
//! `realm.rs` moves foes in and out as the player gets about. `nav.rs` finds the
//! foes' way, and `wits.rs` and `bosses.rs` say what they do. `clockwork.rs` and
//! `buried.rs` have the foes of those biomes, `fiends.rs` those who live below the
//! last boss, where `vast.rs` builds the halls, `beasts.rs` and `haunts.rs` those
//! of the open country, `glutton.rs`, `worm.rs` and `engine.rs` a boss each, and
//! `flail.rs` and `mason.rs` a class each. `folk.rs`, `town.rs` and `mend.rs` are the
//! village, and `sky.rs` and `showers.rs` the weather. `limp.rs` and `ragdoll.rs`
//! are what becomes of the dead. `relics.rs` bends the rules for those who win a
//! `trial.rs`. `save.rs` turns a run into bytes, and `keep.rs` the world.
//! `party.rs` lets several people into a run.
//! `ladder.rs` has what mods come to at each level, and says it of boons too.
//! None of them call the console, so they build natively and are tested.
//! `game.rs` draws and plays, and `feel.rs` says back what happened.

pub mod actor;
pub mod arms;
pub mod art;
pub mod atlas;
pub mod art_foes;
mod art_bosses;
mod art_buried;
mod art_clock;
mod art_fiends;
mod art_great;
mod art_wild;
pub mod bosses;
pub mod bot;
mod buried;
mod beasts;
pub mod cells;
pub mod chains;
mod clockwork;
mod delves;
pub mod dens;
mod engine;
mod fiends;
mod figures;
mod felling;
mod flail;
mod folk;
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
mod foresee;
#[cfg_attr(not(target_arch = "wasm32"), allow(dead_code))]
pub mod fork;
pub mod foe_shots;
pub mod foes;
pub mod gen;
mod glutton;
pub mod great;
mod halls;
mod haunts;
pub mod hang;
pub mod limp;
pub mod nav;
pub mod icons;
mod keep;
mod lands;
pub mod ladder;
pub mod machines;
mod marks;
mod marks_dry;
mod marks_green;
mod marks_pale;
mod mason;
mod mend;
pub mod mods;
mod mouths;
mod ops;
mod parts;
pub mod party;
mod people;
mod plants;
pub mod player;
pub mod props;
pub(crate) mod ragdoll;
pub mod rares;
pub mod realm;
pub mod relics;
mod rooms;
mod rooms_buried;
mod rooms_clock;
mod rooms_deep;
mod rooms_far;
pub mod save;
mod settle;
pub mod shots;
mod showers;
pub mod sim;
pub mod sites;
pub mod sky;
mod soils;
pub mod specials;
pub mod status;
mod squeeze;
mod streams;
pub mod stuck;
mod wash;
mod aloft;
pub mod tape;
mod town;
mod wilds;
pub mod wire;
pub mod wits;
pub mod tools;
pub mod trial;
mod twists;
mod vast;
mod village;
pub mod volley;
pub mod world;
mod worm;
mod yard;

#[cfg(target_arch = "wasm32")]
mod ahead;
#[cfg(target_arch = "wasm32")]
mod ambience;
#[cfg(target_arch = "wasm32")]
mod art_folk;
#[cfg(target_arch = "wasm32")]
mod boss_view;
#[cfg(target_arch = "wasm32")]
mod buried_view;
#[cfg(target_arch = "wasm32")]
mod chain_view;
#[cfg(target_arch = "wasm32")]
mod class_view;
#[cfg(target_arch = "wasm32")]
mod clock_view;
#[cfg(target_arch = "wasm32")]
mod together;
#[cfg(target_arch = "wasm32")]
mod diary;
#[cfg(target_arch = "wasm32")]
mod map_view;
#[cfg(target_arch = "wasm32")]
mod feel;
#[cfg(target_arch = "wasm32")]
mod fiend_view;
#[cfg(target_arch = "wasm32")]
mod foe_view;
#[cfg(target_arch = "wasm32")]
mod folk_view;
#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod hud;
#[cfg(target_arch = "wasm32")]
mod player_view;
#[cfg(target_arch = "wasm32")]
mod relic_view;
#[cfg(target_arch = "wasm32")]
mod land_art;
#[cfg(target_arch = "wasm32")]
mod land_view;
#[cfg(target_arch = "wasm32")]
mod room_art;
#[cfg(target_arch = "wasm32")]
mod room_view;
#[cfg(target_arch = "wasm32")]
mod sfx;
#[cfg(target_arch = "wasm32")]
mod sky_view;
#[cfg(target_arch = "wasm32")]
mod vista;
#[cfg(target_arch = "wasm32")]
mod weather_view;
#[cfg(target_arch = "wasm32")]
mod wild_view;

#[cfg(test)]
mod tests;
#[cfg(test)]
mod tests_arms;
#[cfg(test)]
mod tests_stuck;
#[cfg(test)]
mod tests_bosses;
#[cfg(test)]
mod tests_buried;
#[cfg(test)]
mod tests_classes;
#[cfg(test)]
mod tests_clock;
#[cfg(test)]
mod tests_fiends;
#[cfg(test)]
mod tests_foes;
#[cfg(test)]
mod tests_folk;
#[cfg(test)]
mod tests_great;
#[cfg(test)]
mod tests_keep;
#[cfg(test)]
mod tests_ladder;
#[cfg(test)]
mod tests_lands;
#[cfg(test)]
mod tests_mend;
#[cfg(test)]
mod tests_moves;
#[cfg(test)]
mod tests_party;
#[cfg(test)]
mod tests_ragdoll;
#[cfg(test)]
mod tests_realm;
#[cfg(test)]
mod tests_relics;
#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests_maths;
#[cfg(test)]
mod tests_seat;
#[cfg(test)]
mod tests_settle;
#[cfg(test)]
mod tests_spin;
#[cfg(test)]
mod tests_sky;
#[cfg(test)]
mod tests_specials;
#[cfg(test)]
mod tests_sleep;
#[cfg(test)]
mod tests_wilds;
#[cfg(test)]
mod tests_world;
#[cfg(test)]
mod tests_rooms;

#[cfg(target_arch = "wasm32")]
mod cart {
    use crate::game::{Game, H, W};
    use amigo_sdk::*;

    struct Rubble(Game);

    impl Cart for Rubble {
        fn init() -> Self {
            set_mode(W, H, Mode::Rgba);
            Rubble(Game::new())
        }
        fn update(&mut self) {
            self.0.update();
            self.0.open_the_door();
        }
        fn draw(&mut self) {
            self.0.draw();
        }
    }

    cart!(Rubble);
}
