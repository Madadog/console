//! What stands on the level stretches of the open country. Each place is built
//! from its lot's seed. `marks_pale.rs` has those of the peaks and the barrows,
//! `marks_green.rs` those of the wood, the vale and the mire, and `marks_dry.rs`
//! those of the dunes and the cinders.
//!
//! Nothing here may stand in the way: whatever is solid has a way through it at
//! the height of the ground, or can be got over in a jump.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::lands::{Lot, Mark};
use crate::ops::*;
use crate::plants::*;
use crate::yard::*;
use crate::{marks_dry as dry, marks_green as green, marks_pale as pale, village};

pub(crate) fn build(yard: &mut Yard, l: &Lot) {
    let r = &mut Rng::new(l.seed(yard.lay.world));
    let (x, y) = (l.x, l.y);
    match l.what {
        // The way down is opened by itself.
        Mark::Mouth => {}
        Mark::Stone => waystone(yard, r, x, y),
        Mark::Village => village::build(yard, l, r),
        Mark::Pool => pool(yard, r, x, y),
        Mark::Tarn => pale::tarn(yard, r, x, y),
        Mark::Camp => pale::camp(yard, r, x, y),
        Mark::Gorge => pale::gorge(yard, r, x, y),
        Mark::Watch => pale::watch(yard, r, x, y),
        Mark::Crypt => pale::crypt(yard, r, x, y),
        Mark::Circle => pale::circle(yard, r, x, y),
        Mark::Chapel => pale::chapel(yard, r, x, y),
        Mark::Graves => pale::graves(yard, r, x, y),
        Mark::Hut => green::hut(yard, r, x, y),
        Mark::Toadstools => green::toadstools(yard, r, x, y),
        Mark::Fallen => green::fallen(yard, r, x, y),
        Mark::Den => green::den(yard, r, x, y),
        Mark::Mill => green::mill(yard, r, x, y),
        Mark::Farm => green::farm(yard, r, x, y),
        Mark::Brook => green::brook(yard, r, x, y),
        Mark::Wreck => green::wreck(yard, r, x, y),
        Mark::Boards => green::boards(yard, r, x, y),
        Mark::Drowned => green::drowned(yard, r, x, y),
        Mark::Oasis => dry::oasis(yard, r, x, y),
        Mark::Temple => dry::temple(yard, r, x, y),
        Mark::Ribs => dry::ribs(yard, r, x, y),
        Mark::Caravan => dry::caravan(yard, r, x, y),
        Mark::Causeway => dry::causeway(yard, r, x, y),
        Mark::Spire => dry::spire(yard, r, x, y),
        Mark::Mine => dry::mine(yard, r, x, y),
        Mark::Smithy => dry::smithy(yard, r, x, y),
    }
}

/// What the stones of a land are.
pub(crate) fn stone_of(land: Land) -> Mat {
    match land {
        Land::Peaks => ICE,
        Land::Barrows | Land::Vale => STONE,
        Land::Wood => ROCK,
        Land::Mire => BRICK,
        Land::Dunes => SANDSTONE,
        Land::Cinders => OBSIDIAN,
    }
}

/// The waystone on its flags, with two small stones for company.
fn waystone(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let m = stone_of(yard.lay.tract.place());
    yard.floor(x - 30, y, 60, 4, STONE);
    yard.put(Thing::Site(SiteKind::Waystone), x, y);
    for side in [-1, 1] {
        yard.op(Op::Spike(x + side * 48, y + 3, 5, -r.range(17, 25), m));
        yard.op(Op::Spike(x + side * 56, y + 3, 4, -r.range(8, 14), m));
        yard.lamp(x + side * 22, y);
    }
}

/// Water, or whatever a land has in its place.
fn pool(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let land = yard.lay.tract.place();
    match land {
        Land::Cinders => {
            yard.pool(x, y, (17, 13, 3), OBSIDIAN, LAVA);
            for side in [-1, 1] {
                yard.op(Op::Spike(x + side * 30, y + 3, 4, -r.range(7, 15), OBSIDIAN));
            }
        }
        Land::Peaks => {
            yard.pool(x, y, (34, 20, 6), FIRN, WATER);
            yard.rect(x - 34, y, 68, 5, ICE);
        }
        Land::Mire => {
            let deep = r.range(9, 20);
            yard.pool(x, y, (r.range(26, 36), deep, 3), DIRT, WATER);
            reeds(yard, r, x - 34, 9);
            reeds(yard, r, x + 34, 9);
            // Gas gathers under the mud.
            yard.op(Op::Ellipse(x, y + deep + 17, 16, 5, METHANE));
        }
        _ => {
            yard.pool(x, y, (r.range(28, 36), r.range(14, 22), 3), DIRT, WATER);
            reeds(yard, r, x + 33, 8);
            reeds(yard, r, x - 34, 7);
        }
    }
}
