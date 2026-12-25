//! The ways down, one to a land: each looks as if it had always been there. Under
//! all of them is the same shaft with rungs, and a cellar with the gate to the
//! first layer in it.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::lands::Lot;
use crate::ops::*;
use crate::yard::*;

/// Half the cellar's width, and its height.
const VAULT: (i32, i32) = (54, 60);

/// Opens a land's way down at its place, to a floor at height `foot`.
pub(crate) fn open(yard: &mut Yard, l: &Lot, foot: i32) {
    let mut r = Rng::new(l.seed(yard.lay.world));
    let (land, x, y) = (yard.lay.tract.place(), l.x, l.y);
    let (wall, back) = match land {
        Land::Peaks => (ROCK, Wall::Planks),
        Land::Barrows | Land::Vale => (STONE, Wall::Stones),
        Land::Wood => (DIRT, Wall::Heartwood),
        Land::Mire => (BRICK, Wall::Bricks),
        Land::Dunes => (SANDSTONE, Wall::Blocks),
        Land::Cinders => (BASALT, Wall::Basalt),
    };
    // What stands over it, and where in it the shaft begins.
    let top = match land {
        Land::Peaks => mine(yard, x, y),
        Land::Barrows => barrow(yard, x, y),
        Land::Wood => hollow_tree(yard, x, y),
        Land::Vale => well_house(yard, x, y),
        Land::Mire => stair(yard, x, y),
        Land::Dunes => temple(yard, x, y),
        Land::Cinders => caldera(yard, x, y),
    };
    let (half, high) = VAULT;
    yard.rect(x - HALF - 6, top, 2 * HALF + 12, foot - high - top, wall);
    yard.rect(x - half - 5, foot - high - 5, 2 * half + 10, high + 5, wall);
    yard.rect(x - half, foot - high, 2 * half, high, EMPTY);
    yard.rect(x - HALF, top - 3, 2 * HALF, foot - top, EMPTY);
    yard.rect(x - half - 6, foot, 2 * half + 12, 5, if wall == DIRT { MOSS } else { STONE });
    // The lowest is over the portal, and can still be reached from the floor.
    yard.rungs(x - HALF + 4, 2 * HALF - 8, top, foot - 18, GRATE);
    yard.backs.push(Back::Wall(back, x - HALF, top, 2 * HALF, foot - high - top, 0));
    yard.backs.push(Back::Wall(back, x - half, foot - high, 2 * half, high, 0));
    // The cellar has its own look too.
    let side = if r.chance(50) { -1 } else { 1 };
    yard.put(Thing::Torch, x - side * 38, foot - 34);
    match land {
        Land::Peaks => {
            yard.prop(Prop::Cart, x + side * 38, foot);
            for k in [-44, -30, 28, 46] {
                yard.op(Op::Spike(x + k, foot - high, 4, r.range(10, 20), ICE));
            }
        }
        Land::Barrows => yard.prop(Prop::Coffin, x + side * 36, foot),
        Land::Wood => {
            for k in [-46, -33, 31, 45] {
                yard.fill(x + k, foot - high, 2, r.range(16, 34), VINE);
            }
        }
        Land::Vale => yard.prop(Prop::Barrel, x + side * 40, foot),
        Land::Mire => yard.stain((x - half - 5, foot - high - 5, 2 * half + 10, high + 5), BRICK, MOSS, 40, 7),
        Land::Dunes => yard.heap(x + side * half, foot, 22, 14, SAND),
        Land::Cinders => yard.op(Op::Spike(x + side * 46, foot, 5, -18, OBSIDIAN)),
    }
}

/// A frame of timber over a hole in the snow, with a wheel for the ropes.
fn mine(yard: &mut Yard, x: i32, y: i32) -> i32 {
    yard.floor(x - 40, y, 80, 5, WOOD);
    for side in [-1, 1] {
        yard.limb((x + side * 34, y), (x + side * 14, y - 58), (1.6, 1.3), BEAM);
        yard.limb((x + side * 29, y - 14), (x - side * 19, y - 44), (0.9, 0.9), BEAM);
        yard.prop(if side < 0 { Prop::Cart } else { Prop::Crate }, x + side * 49, y);
    }
    yard.fill(x - 17, y - 60, 34, 3, BEAM);
    yard.gable(x, y - 60, 24, 12, WOOD);
    yard.heap(x, y - 69, 20, 7, SNOW);
    yard.lamp(x + 40, y);
    y
}

/// A mound with a door in its flank, towards whoever comes from the waystone,
/// and the hole at the end of the passage.
fn barrow(yard: &mut Yard, x: i32, y: i32) -> i32 {
    let side = if yard.ground.lots[1].x < x { -1 } else { 1 };
    let end = x - side * (HALF + 2);
    yard.rect(x - 60, y, 120, 4, STONE);
    // The lining, the earth, and the grass on it.
    yard.rect((x + side * 44).min(end - side * 5), y - 34, 71, 34, STONE);
    yard.heap(x, y, 57, 47, DIRT);
    yard.heap(x, y, 60, 50, TURF);
    let door = x + side * 62;
    yard.rect(door.min(end), y - 28, (door - end).abs(), 28, EMPTY);
    yard.backs.push(Back::Wall(Wall::Stones, (x + side * 42).min(end), y - 28, 64, 28, 0));
    yard.rect(x + side * 42 - 9, y - 35, 18, 7, STONE);
    for off in [36, 47] {
        yard.fill(x + side * off - 2, y - 28, 4, 28, PILLAR);
    }
    yard.put(Thing::Torch, x + side * 27, y - 19);
    yard.put(Thing::Torch, x + side * 54, y - 19);
    y
}

/// A tree so old that there is room inside. Its wood is in nobody's way.
fn hollow_tree(yard: &mut Yard, x: i32, y: i32) -> i32 {
    yard.rect(x - 60, y - 12, 120, 12, EMPTY);
    for (dx, dy, rx, ry) in [(-34, 96, 30, 17), (34, 100, 31, 17), (0, 116, 38, 20), (-14, 88, 26, 12), (20, 84, 24, 12)] {
        yard.leaves(x + dx, y - dy, rx, ry);
    }
    yard.limb((x, y + 6), (x, y - 96), (32.0, 15.0), TRUNK);
    for side in [-1, 1] {
        yard.limb((x + side * 10, y - 78), (x + side * 40, y - 102), (6.0, 2.4), TRUNK);
        yard.limb((x + side * 24, y - 22), (x + side * 56, y + 5), (8.0, 2.4), TRUNK);
        yard.fill(x + side * 38, y - 96, 2, 44, VINE);
    }
    yard.limb((x, y - 8), (x, y - 46), (25.0, 9.0), EMPTY);
    yard.rect(x - 60, y, 120, 5, MOSS);
    yard.backs.push(Back::Wall(Wall::Heartwood, x - 26, y - 34, 52, 34, 20));
    yard.put(Thing::Torch, x - 16, y - 24);
    y
}

/// A ring of stones under a roof: nobody has drawn water here for long.
fn well_house(yard: &mut Yard, x: i32, y: i32) -> i32 {
    yard.floor(x - 44, y, 88, 5, STONE);
    for side in [-1, 1] {
        yard.rect(x + side * (HALF + 4) - 4, y - 4, 8, 4, STONE);
        yard.fill(x + side * (HALF + 5) - 1, y - 40, 3, 36, BEAM);
        yard.limb((x + side * (HALF + 5), y - 30), (x + side * 14, y - 39), (0.9, 0.9), BEAM);
    }
    yard.fill(x - 26, y - 42, 52, 3, BEAM);
    yard.gable(x, y - 42, 37, 20, THATCH);
    yard.put(Thing::Chain(26, Load::Bare), x, y - 34);
    yard.lamp(x + 46, y);
    yard.board(x - 48, y);
    y
}

/// Steps down into the mud, and what is left of the gate over them.
fn stair(yard: &mut Yard, x: i32, y: i32) -> i32 {
    let down = 20;
    yard.rect(x - 60, y - 12, 120, 12, EMPTY);
    yard.rect(x - 60, y, 120, 8, BRICK);
    for k in 0..4 {
        let half = 56 - k * 8;
        yard.rect(x - half, y + k * 5, 2 * half, 5, EMPTY);
        yard.rect(x - half, y + k * 5 + 5, 2 * half, 8, BRICK);
    }
    yard.stain((x - 60, y, 120, 30), BRICK, MOSS, 45, 6);
    for (side, tall) in [(-1, 62), (1, 47)] {
        yard.fill(x + side * 34 - 4, y - tall, 8, tall + 20, PILLAR);
        yard.rect(x + side * 34 - 7, y - tall - 5, 14, 5, STONE);
        yard.fill(x + side * 38, y - tall, 1, tall / 2, VINE);
    }
    // Half of its lintel has come down.
    yard.limb((x - 34, y - 68), (x + 4, y - 66), (3.4, 2.4), STONE);
    yard.put(Thing::Torch, x - 34, y - 26);
    yard.put(Thing::Torch, x + 34, y - 26);
    y + down
}

/// What still shows of a temple: a gate, a hall, and sand up to its sills.
fn temple(yard: &mut Yard, x: i32, y: i32) -> i32 {
    yard.rect(x - 58, y - 12, 116, 12, EMPTY);
    yard.rect(x - 52, y - 36, 104, 42, SANDSTONE);
    yard.rect(x - 42, y - 50, 84, 14, SANDSTONE);
    yard.rect(x - 24, y - 63, 48, 13, SANDSTONE);
    yard.passage(x, y, 54, 28);
    yard.backs.push(Back::Wall(Wall::Blocks, x - 51, y - 28, 102, 28, 0));
    for side in [-1, 1] {
        for off in [48, 30] {
            yard.fill(x + side * off - 3, y - 28, 6, 28, PILLAR);
        }
        yard.put(Thing::Torch, x + side * 39, y - 18);
        // The wind has been at it.
        yard.heap(x + side * 57, y, 13, 10, SAND);
        yard.op(Op::Spike(x + side * 48, y - 36, 3, -10, SANDSTONE));
    }
    yard.stain((x - 52, y - 64, 104, 36), SANDSTONE, CLAY, 18, 9);
    y
}

/// A cone of cinders that split open and went out: almost.
fn caldera(yard: &mut Yard, x: i32, y: i32) -> i32 {
    let rim = y - 34;
    yard.heap(x, y, 60, 46, BASALT);
    yard.rect(x - 29, y - 60, 58, 60 - 34, EMPTY);
    for (side, a, b) in [(-1, 14, 40), (1, 5, 33), (1, 26, 44)] {
        yard.limb((x + side * b, y + 4), (x + side * 32, y - a), (2.4, 1.2), LAVA);
    }
    for side in [-1, 1] {
        yard.op(Op::Spike(x + side * 33, rim, 5, -12, OBSIDIAN));
    }
    rim
}
