//! Places in the Pale Peaks and in the Barrows.

use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::parts::*;
use crate::plants::*;
use crate::yard::*;

/// A frozen lake. Someone cut a hole in the ice, and dropped something.
pub(crate) fn tarn(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let deep = r.range(26, 34);
    // With air under the ice, for whatever falls in to push the water up into.
    yard.pool(x, y, (72, deep, 8), FIRN, WATER);
    yard.rect(x - 72, y, 144, 5, ICE);
    let hole = x + r.range(-26, 26);
    yard.rect(hole - 7, y, 14, 5, EMPTY);
    yard.fill(hole + 12, y - 7, 9, 2, BEAM);
    yard.fill(hole + 13, y - 5, 1, 5, BEAM);
    yard.fill(hole + 19, y - 5, 1, 5, BEAM);
    // It lies on the bed, on a flat stone.
    yard.rect(hole - 14, y + deep - 6, 28, 12, ROCK);
    yard.prop(Prop::Chest, hole, y + deep - 6);
    yard.op(Op::Ellipse(if hole < x { x + 40 } else { x - 40 }, y + 14, 9, 6, ICE));
    yard.prop(Prop::IceBlock, x + 58, y);
}

/// A hunter's camp: skins over poles, a light, and what the snow has not covered.
pub(crate) fn camp(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.floor(x - 34, y, 68, 3, DIRT);
    yard.awning(x - side * 14, y, 24, 44);
    yard.backs.push(Back::Scene(Scene::Bed, x - side * 20, y));
    yard.put(Thing::Torch, x + side * 6, y - 22);
    // Hides, hung up to dry.
    let rack = x + side * 42;
    yard.fill(rack - 9, y - 24, 2, 24, BEAM);
    yard.fill(rack + 8, y - 24, 2, 24, BEAM);
    yard.fill(rack - 11, y - 24, 23, 1, BEAM);
    yard.fill(rack - 5, y - 23, 5, 11, RIB);
    yard.fill(rack + 2, y - 23, 4, 8, RIB);
    yard.treasure(r, x - side * 6, y);
}

/// A gorge, with a bridge that has seen better days, and ledges all the way
/// down on either side.
pub(crate) fn gorge(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let (half, deep) = (40, 92);
    let floor = y + deep;
    yard.rect(x - half - 14, y, 2 * half + 28, 6, ROCK);
    yard.bore((x, y - 8), (x + r.range(-8, 8), floor - 26), (half as f32, 30.0), 9.0, EMPTY);
    yard.rect(x - half, y - 30, 2 * half, 60, EMPTY);
    yard.rect(x - 46, floor, 92, 8, FIRN);
    // Ledges, by turns.
    let mut at = floor - 26;
    let mut side = if r.chance(50) { -1 } else { 1 };
    while at > y + 6 {
        yard.rect(if side < 0 { x - half - 12 } else { x + half - 14 }, at, 26, 5, ICE);
        yard.fill(x - side * (half - 8) - 9, at + 12, 18, 2, BEAM);
        (at, side) = (at - 25, -side);
    }
    for side in [-1, 1] {
        yard.rect(x + side * (half + 4) - 4, y, 8, 26, ROCK);
        yard.fill(x + side * (half + 5) - 1, y - 14, 3, 14, BEAM);
    }
    yard.put(Thing::Bridge(2 * half), x - half, y);
    yard.op(Op::Spike(x - 26, floor + 1, 6, -20, CRYSTAL));
    yard.op(Op::Spike(x - 16, floor + 1, 4, -11, CRYSTAL));
    yard.treasure(r, x + 12, floor);
}

/// A watchtower that lost its top. The way up is inside.
pub(crate) fn watch(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let (half, storeys) = (22, 3);
    let head = y - storeys * STOREY;
    yard.rect(x - half - 8, y - 12, 2 * half + 16, 12, EMPTY);
    yard.rect(x - half, head, 2 * half, y - head, STONE);
    yard.rect(x - half + 5, head, 2 * half - 10, y - head, EMPTY);
    yard.passage(x, y, half, DOOR);
    yard.rect(x - half - 4, y, 2 * half + 8, 6, STONE);
    yard.backs.push(Back::Wall(Wall::Stones, x - half + 5, head + 14, 2 * half - 10, y - head - 14, 0));
    for side in [-1, 1] {
        yard.fill(x + side * (half - 2) - 1, y - DOOR, 3, DOOR, PILLAR);
        // A window on each storey but the lowest.
        yard.rect(x + side * half - 5, y - 2 * STOREY + 6, 10, 9, EMPTY);
    }
    for k in 1..=storeys {
        yard.fill(x - half + 5, y - k * STOREY, 2 * half - 10, 2, BEAM);
    }
    // Teeth along what is left of the top, lower on one side.
    let low = if r.chance(50) { -1 } else { 1 };
    yard.rect(x + low * half - 6, head, 12, 17, EMPTY);
    yard.rect(x - low * half - 3, head - 8, 6, 8, STONE);
    yard.stain((x - half, head, 2 * half, y - head), STONE, ROCK, 26, 5);
    yard.heap(x + low * 34, y, 10, 9, STONE);
    yard.put(Thing::Torch, x, y - 2 * STOREY + 12);
    yard.treasure(r, x, y - storeys * STOREY);
}

/// A long grave: a door in the mound's flank, and a stair down to whoever has
/// it.
pub(crate) fn crypt(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.rect(x - 70, y, 140, 3, DIRT);
    yard.rect(x + side * 14 - 40, y - 32, 80, 32, STONE);
    yard.heap(x, y, 66, 42, DIRT);
    yard.heap(x, y, 70, 45, TURF);
    // In from one side, as far as the shaft.
    let (door, end) = (x + side * 70, x - side * 12);
    yard.rect(door.min(end), y - 28, (door - end).abs(), 28, EMPTY);
    yard.rect(x + side * 43 - 9, y - 35, 18, 7, STONE);
    for off in [37, 48] {
        yard.fill(x + side * off - 1, y - 28, 3, 28, PILLAR);
    }
    yard.put(Thing::Torch, x + side * 28, y - 19);
    let floor = y + 84;
    yard.chamber(x, floor, 58, 38, STONE, Wall::Stones);
    yard.ladder(x, (y, floor), 38, STONE, Wall::Stones);
    for off in [-34, 34] {
        yard.fill(x + off - 3, floor - 38, 6, 38, PILLAR);
        yard.put(Thing::Torch, x + off + 8, floor - 24);
    }
    yard.prop(Prop::Sarcophagus, x - side * 48, floor);
    yard.prop(Prop::Coffin, x + side * 24, floor);
    // Behind the end wall is what the mourners kept quiet about.
    yard.chamber(x + side * 86, floor, 18, 26, STONE, Wall::Stones);
    yard.treasure(r, x + side * 86, floor);
    yard.prop(Prop::Urn, x + side * 50, floor);
    yard.stain((x - 64, floor - 44, 128, 50), STONE, MOSS, 22, 6);
}

/// A ring of stones, some with a lintel across, round an altar.
pub(crate) fn circle(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    yard.floor(x - 16, y, 32, 4, STONE);
    for side in [-1, 1] {
        // One goes between these: their feet are in nobody's way.
        for off in [22, 34] {
            yard.fill(x + side * off - 3, y - 34, 6, 36, PILLAR);
        }
        yard.rect(x + side * 28 - 12, y - 40, 24, 6, STONE);
        let tall = r.range(12, 22);
        yard.rect(x + side * 58 - 4, y - tall, 8, tall + 6, STONE);
        yard.rect(x + side * 58 - 3, y - tall - 2, 5, 2, STONE);
    }
    yard.stain((x - 64, y - 42, 128, 46), STONE, MOSS, 35, 5);
    yard.put(Thing::Site(SiteKind::Shrine), x, y);
}

/// A chapel without a roof. Its bell still hangs, and its vault is still shut.
pub(crate) fn chapel(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let half = 50;
    yard.floor(x - half - 6, y, 2 * half + 12, 6, STONE);
    yard.backs.push(Back::Wall(Wall::Stones, x - half + 4, y - 40, 2 * half - 8, 40, 0));
    for k in [-26, 0, 26] {
        yard.backs.push(Back::Scene(Scene::Window, x + k, y - 14));
    }
    for (side, tall) in [(-1, r.range(52, 66)), (1, r.range(40, 50))] {
        let edge = x + side * half;
        yard.rect(edge - 4, y - tall, 8, tall - DOOR, STONE);
        yard.fill(edge - 3, y - DOOR, 2, DOOR, PILLAR);
        yard.fill(edge + 1, y - DOOR, 2, DOOR, PILLAR);
        // What is left of the vaulting.
        yard.limb((edge, y - tall + 4), (edge - side * 22, y - tall - 9), (3.4, 2.2), STONE);
        yard.put(Thing::Torch, edge - side * 9, y - 22);
    }
    // The belfry.
    yard.fill(x - 15, y - 56, 3, 56, BEAM);
    yard.fill(x + 12, y - 56, 3, 56, BEAM);
    yard.gable(x, y - 56, 21, 14, WOOD);
    yard.rect(x - 16, y - 58, 32, 4, WOOD);
    yard.put(Thing::Chain(12, Load::Block(11, 10, COPPER)), x, y - 50);
    yard.stain((x - half - 6, y - 70, 2 * half + 12, 78), STONE, MOSS, 28, 6);
    let floor = y + 62;
    yard.chamber(x, floor, 34, 32, BRICK, Wall::Bricks);
    yard.ladder(x + 22, (y, floor), 32, BRICK, Wall::Bricks);
    // A lid that any blow gets through.
    yard.rect(x + 8, y - 1, 28, 3, WOOD);
    yard.treasure(r, x - 14, floor);
}

/// Rows of graves, one of them open, and the tree they hanged people from.
pub(crate) fn graves(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.fence(x - 62, y, 27);
    yard.fence(x + 35, y, 27);
    for k in 0..4 {
        let at = x + side * (2 + k * 17);
        let tall = r.range(8, 14);
        yard.rect(at - 3, y - tall, 7, tall + 4, STONE);
        yard.rect(at - 2, y - tall - 1, 5, 1, STONE);
        yard.rect(at - 4, y + 13, 8, 4, BONE);
        if k % 2 == 1 {
            yard.rect(at - 3, y + 10, 6, 3, COIN);
        }
    }
    // Dug up, from one side or the other.
    let open = x - side * 14;
    yard.rect(open - 19, y, 38, 17, EMPTY);
    yard.heap(open + side * 25, y, 8, 6, DIRT);
    // A box with its lid off, stuck in the earth: a loose one would jam in there.
    yard.rect(open - 13, y + 13, 26, 6, WOOD);
    yard.rect(open - 11, y + 13, 22, 4, EMPTY);
    yard.rect(open - 9, y + 15, 15, 2, BONE);
    yard.rect(open + 3, y + 14, 6, 3, COIN);
    let tree = x - side * 44;
    bare(yard, r, tree, y, 66);
    // High enough to walk under.
    yard.limb((tree, y - 60), (tree + side * 26, y - 64), (2.6, 1.8), TRUNK);
    yard.put(Thing::Chain(9, Load::Prop(Prop::Cage)), tree + side * 22, y - 52);
}
