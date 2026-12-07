//! SIXFOLD — a platformer for the Lumen console with six playable characters.

pub mod demo;
pub mod levels;
pub mod sim;

#[cfg(target_arch = "wasm32")]
mod game;
#[cfg(target_arch = "wasm32")]
mod sfx;

#[cfg(test)]
mod tests;
