//! Places in the Dunes and in the Cinders.

use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::parts::*;
use crate::plants::*;
use crate::yard::*;

/// Water in the sand, palms round it, and grass as far as it reaches.
pub(crate) fn oasis(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    yard.rect(x - 84, y, 168, 4, TURF);
    yard.pool(x, y, (50, 24, 3), DIRT, WATER);
    for at in (x - 80..x + 80).step_by(2) {
        if (at - x).abs() > 48 && r.chance(60) {
            yard.fill(at, y - r.range(2, 7), 1, 8, GRASS);
        }
    }
    reeds(yard, r, x - 47, 6);
    reeds(yard, r, x + 48, 6);
    for off in [-72, -58, 57, 76] {
        palm(yard, r, x + off, y);
    }
    let side = if r.chance(50) { -1 } else { 1 };
    yard.put(Thing::Site(SiteKind::Fountain), x + side * 66, y);
    yard.prop(Prop::Urn, x - side * 66, y);
    yard.prop(Prop::Chest, x + side * 6, y + 21);
}

/// Pillars that hold nothing up any more, and a chamber that the sand has not
/// found.
pub(crate) fn temple(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.floor(x - 78, y, 156, 5, SANDSTONE);
    for (k, off) in [-66, -40, -14, 14, 40, 66].into_iter().enumerate() {
        let tall = if off * side < 0 { 46 } else { r.range(14, 40) };
        yard.fill(x + off - 4, y - tall, 8, tall, PILLAR);
        yard.fill(x + off - 6, y - tall - 3, 12, 3, PILLAR);
        if k % 2 == 0 {
            yard.heap(x + off + 8, y, 11, 6, SAND);
        }
    }
    // What is left of the roof.
    yard.rect(x - side * 40 - 36, y - 57, 72, 8, SANDSTONE);
    yard.rect(x - side * 40 - 30, y - 61, 60, 4, SANDSTONE);
    let floor = y + 86;
    yard.chamber(x, floor, 60, 42, SANDSTONE, Wall::Blocks);
    yard.ladder(x + side * 26, (y, floor), 42, SANDSTONE, Wall::Blocks);
    yard.prop(Prop::Sarcophagus, x - side * 48, floor);
    yard.prop(Prop::Sarcophagus, x + side * 48, floor);
    yard.prop(Prop::Urn, x - side * 32, floor);
    yard.heap(x - side * 4, floor, 14, 8, COIN);
    for off in [-36, 6] {
        yard.put(Thing::Torch, x + side * off, floor - 26);
    }
    // The real grave is behind the wall.
    yard.chamber(x - side * 88, floor, 18, 28, SANDSTONE, Wall::Blocks);
    yard.treasure(r, x - side * 88, floor);
    yard.stain((x - 80, y - 64, 160, 70), SANDSTONE, CLAY, 16, 8);
}

/// The ribs of something that would have been longer than a street.
pub(crate) fn ribs(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    // How high the back is, along its length.
    let spine = |k: i32| y - 62 + (k - 2) * (k - 2) * 3;
    for k in 0..6 {
        let (a, b) = (x + side * (k * 22 - 64), x + side * ((k + 1) * 22 - 64));
        if k < 5 {
            yard.limb((a, spine(k)), (b, spine(k + 1)), (2.8, 2.8), BONE);
        }
        yard.op(Op::Ellipse(a, spine(k), 5, 5, BONE));
        // Down to where anyone can still go under, and from there on so worn
        // that nobody runs into them.
        let elbow = (a - side * 9, (spine(k) + y - DOOR) / 2);
        yard.limb((a, spine(k)), elbow, (2.0, 1.8), BONE);
        yard.limb(elbow, (a - side * 6, y - DOOR - 2), (1.8, 1.5), BONE);
        yard.limb((a - side * 6, y - DOOR - 2), (a, y + 5), (1.6, 1.2), RIB);
    }
    // The skull, with a hollow for an eye, looks out of the sand.
    let head = x + side * 66;
    yard.op(Op::Ellipse(head, y - 7, 18, 13, BONE));
    yard.op(Op::Ellipse(head + side * 5, y - 11, 4, 4, EMPTY));
    yard.rect(head + side * 12 - 5, y - 2, 10, 2, EMPTY);
    yard.heap(head - side * 14, y, 17, 9, SAND);
    // It had swallowed something.
    let floor = y + 34;
    yard.rect(x - 16, floor - 20, 32, 20, EMPTY);
    yard.rect(x - 20, floor, 40, 5, SANDSTONE);
    yard.treasure(r, x, floor);
}

/// Traders, or what they left standing: awnings, a fire, and goods.
pub(crate) fn caravan(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.rect(x - 66, y, 132, 4, CLAY);
    yard.awning(x - side * 34, y, 27, 47);
    yard.backs.push(Back::Scene(Scene::Bed, x - side * 40, y));
    yard.put(Thing::Site(SiteKind::Shop), x + side * 40, y);
    yard.prop(Prop::Brazier, x, y);
    yard.prop(Prop::Cart, x - side * 28, y);
    yard.prop(Prop::Crate, x - side * 52, y);
    yard.prop(Prop::Urn, x + side * 17, y);
    yard.lamp(x + side * 68, y);
}

/// A lake of fire, with stones across it.
pub(crate) fn causeway(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let half = 74;
    yard.rect(x - half - 8, y - 12, 2 * half + 16, 12, EMPTY);
    yard.rect(x - half - 8, y, 2 * half + 16, 26, BASALT);
    yard.rect(x - half, y, 2 * half, 19, EMPTY);
    yard.rect(x - half, y + 6, 2 * half, 13, LAVA);
    // Four stones, broad enough to land on.
    for k in 0..4 {
        let at = x - 45 + k * 30;
        let w = r.range(13, 16);
        yard.rect(at - w / 2, y - r.range(0, 5), w, 26, OBSIDIAN);
    }
    // Under the lake, and warm.
    let floor = y + 66;
    let side = if r.chance(50) { -1 } else { 1 };
    yard.chamber(x + side * 26, floor, 30, 27, BASALT, Wall::Basalt);
    yard.treasure(r, x + side * 26, floor);
}

/// A spire of black glass. It can be climbed; and something glows in it.
pub(crate) fn spire(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    for (off, half, tall) in [(-33, 11, 34), (31, 12, 41), (0, 29, 104)] {
        yard.op(Op::Spike(x + off, y + 3, half, -tall, OBSIDIAN));
    }
    yard.op(Op::Ellipse(x, y - 15, 14, 14, EMPTY));
    yard.rect(x - 12, y - 5, 24, 5, OBSIDIAN);
    yard.op(Op::Spike(x - 8, y - 5, 3, -12, CRYSTAL));
    yard.op(Op::Spike(x + 9, y - 5, 3, -9, CRYSTAL));
    yard.put(Thing::Site(SiteKind::Cache), x, y - 5);
    let side = if r.chance(50) { -1 } else { 1 };
    yard.floor(x + side * 48 - 9, y, 18, 4, BASALT);
    yard.put(Thing::Site(SiteKind::Shrine), x + side * 48, y);
}

/// An old mine: a winding frame, a shaft, and a gallery that was never emptied.
pub(crate) fn mine(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.floor(x - 46, y, 92, 5, BASALT);
    let shaft = x - side * 20;
    for s in [-1, 1] {
        yard.limb((shaft + s * 25, y), (shaft + s * 9, y - 50), (1.5, 1.2), BEAM);
    }
    yard.fill(shaft - 12, y - 52, 24, 3, BEAM);
    yard.gable(shaft, y - 52, 18, 9, WOOD);
    yard.prop(Prop::Cart, x + side * 26, y);
    yard.lamp(x + side * 42, y);
    let floor = y + 104;
    yard.chamber(x, floor, 88, 34, BASALT, Wall::Basalt);
    yard.ladder(shaft, (y, floor), 34, BASALT, Wall::Basalt);
    // Props of timber, rails, and seams on either hand.
    for off in [-66, -34, 4, 36, 68] {
        yard.fill(x + side * off - 1, floor - 32, 3, 32, BEAM);
        yard.fill(x + side * off - 9, floor - 34, 19, 3, BEAM);
    }
    yard.rect(x - 88, floor, 176, 2, IRON);
    for (dx, dy) in [(-94, -20), (95, -12), (52, 14), (-30, 12)] {
        yard.bore((x + dx - 7, floor + dy), (x + dx + 8, floor + dy - 3), (4.0, 3.0), 3.0, ORE);
    }
    yard.prop(Prop::Cart, x + side * 18, floor);
    yard.prop(Prop::Keg, x + side * 50, floor);
    yard.prop(Prop::Keg, x + side * 64, floor);
    yard.put(Thing::Torch, x + side * 20, floor - 20);
    yard.put(Thing::Torch, x - side * 52, floor - 20);
    yard.treasure(r, x - side * 74, floor);
}

/// A smithy built where the fire was free.
pub(crate) fn smithy(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    let eaves = yard.house(x, y, House { wall: BRICK, roof: BASALT, back: Wall::Bricks, wide: 80, storeys: 1, pitch: 30 });
    // The forge: a basin of lava under a flue.
    let forge = x - side * 24;
    yard.rect(forge - 9, y - 8, 18, 12, BRICK);
    yard.rect(forge - 6, y - 8, 12, 5, LAVA);
    yard.rect(forge - 5, eaves - 34, 10, 26, BRICK);
    yard.rect(forge - 2, eaves - 34, 4, 32, EMPTY);
    // The anvil.
    yard.fill(x + side * 2 - 3, y - 5, 6, 5, IRON);
    yard.fill(x + side * 2 - 7, y - 9, 14, 4, IRON);
    yard.put(Thing::Tool(any_tool(r)), x + side * 2, y - 12);
    yard.prop(Prop::Gear, x + side * 24, y);
    yard.treasure(r, x, eaves);
    yard.put(Thing::Torch, x + side * 14, y - 22);
}
