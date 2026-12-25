//! Places in Gloamwood, in the Vale and in the Mire.

use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::parts::*;
use crate::plants::*;
use crate::yard::*;

/// Someone's hut, up on stilts, with a fire going.
pub(crate) fn hut(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let (half, deck) = (26, y - 36);
    for off in [-24, -8, 8, 24] {
        yard.limb((x + off, deck), (x + off + off / 6, y + 4), (1.4, 1.4), BEAM);
    }
    yard.house(x, deck, House { wall: WOOD, roof: THATCH, back: Wall::Planks, wide: 2 * half, storeys: 1, pitch: 26 });
    // The house's own footing is not wanted up here.
    yard.rect(x - half - 3, deck, 2 * half + 6, 5, EMPTY);
    yard.fill(x - half - 12, deck, 2 * half + 24, 3, BEAM);
    for off in [-24, -8, 8, 24] {
        yard.fill(x + off - 1, deck + 3, 3, 3, BEAM);
    }
    let side = if r.chance(50) { -1 } else { 1 };
    // Moss has got at the thatch.
    yard.stain((x - 40, deck - 64, 80, 40), THATCH, MOSS, 34, 5);
    yard.fill(x + side * 33 - 5, y - 18, 10, 2, BEAM);
    yard.backs.push(Back::Scene(Scene::Hearth, x + side * 6, deck));
    yard.backs.push(Back::Scene(Scene::Shelf, x - side * 6, deck));
    yard.put(Thing::Torch, x - side * 32, deck - 20);
    yard.treasure(r, x - side * 14, deck);
    yard.prop(Prop::Puffball, x + side * 48, y);
    yard.put(Thing::Potion, x + side * 18, deck);
}

/// Toadstools as high as houses, one leading up to the next.
pub(crate) fn toadstools(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    let mut cap = |yard: &mut Yard, x: i32, tall: i32, half: i32| {
        yard.limb((x, y + 3), (x + r.range(-3, 3), y - tall - 3), (2.6, 1.8), BEAM);
        yard.heap(x, y - tall, half, half * 6 / 10, FUNGUS);
        // Gills.
        yard.fill(x - half * 7 / 10, y - tall, half * 14 / 10, 2, BONE);
    };
    for (off, tall, half) in [(-50, 28, 15), (-26, 48, 17), (4, 74, 22), (34, 44, 17), (54, 28, 12)] {
        cap(yard, x + side * off, tall, half);
    }
    yard.prop(Prop::Puffball, x + side * 20, y);
    yard.put(Thing::Site(SiteKind::Cache), x + side * 4, y - 74 - 13);
}

/// A giant that fell long ago, and is hollow. One walks through it, or over.
pub(crate) fn fallen(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    let at = |dx: i32, dy: i32| (x + side * dx, y + dy);
    yard.rect(x - 60, y - 14, 120, 14, EMPTY);
    yard.rect(x - 62, y, 124, 6, MOSS);
    // Its upper side, thick at the foot of the tree, with stubs of branches.
    yard.bore(at(-52, -33), at(54, -36), (3.0, 6.0), 3.0, WOOD);
    yard.stain((x - 70, y - 50, 140, 24), WOOD, MOSS, 45, 7);
    for (from, to) in [((-30, -34), (-39, -54)), ((8, -36), (3, -50)), ((-39, -54), (-37, -62))] {
        yard.limb(at(from.0, from.1), at(to.0, to.1), (2.4, 1.2), TRUNK);
    }
    yard.leaves(at(-39, 0).0, y - 60, 11, 6);
    // The plate of its roots, and the splintered end.
    for k in 0..6 {
        yard.limb(at(57, -20), at(62 + (k % 3) * 3, 4 - k * 12), (4.5, 1.0), TRUNK);
    }
    yard.limb(at(-50, 2), at(-52, -32), (2.0, 2.6), TRUNK);
    yard.backs.push(Back::Wall(Wall::Heartwood, x - 53, y - 32, 108, 32, 0));
    yard.op(Op::Web(x - side * 24, y - 18, 11));
    for k in [-34, 8, 30] {
        yard.fill(x + k, y - 32, 1, r.range(9, 17), VINE);
    }
    yard.treasure(r, x - side * 6, y);
}

/// The oldest tree of the wood, and what lives between its roots.
pub(crate) fn den(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    giant(yard, r, x - side * 6, y);
    let floor = y + 74;
    yard.bore((x - 24, floor - 17), (x + 24, floor - 18), (17.0, 18.0), 5.0, EMPTY);
    yard.rect(x - 46, floor, 92, 6, MOSS);
    yard.ladder(x + side * 28, (y, floor), 32, DIRT, Wall::Heartwood);
    // Roots, down through its ceiling.
    for (a, b, len) in [(-26, -34, 30), (-14, -10, 40), (-2, 5, 34), (8, 14, 24)] {
        yard.limb((x + a, y + 4), (x + b, y + 10 + len), (3.0, 1.0), TRUNK);
    }
    yard.backs.push(Back::Scene(Scene::Bed, x - side * 28, floor));
    yard.op(Op::Web(x - side * 36, floor - 26, 11));
    for k in 0..3 {
        let at = x - side * (6 + k * 9);
        yard.rect(at, floor - 4, 1, 4, BONE);
        yard.rect(at - 2, floor - 6, 5, 2, FUNGUS);
    }
    yard.put(Thing::Torch, x + side * 12, floor - 18);
    yard.treasure(r, x - side * 14, floor);
}

/// A windmill. Its sails turn; up under the cap is the miller's hoard.
pub(crate) fn mill(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let (foot, head, storeys) = (27, 19, 3);
    let top = y - storeys * STOREY;
    yard.rect(x - 42, y - 12, 84, 12, EMPTY);
    // Tapering walls: a full tower, hollowed out.
    yard.rect(x - head, top, 2 * head, y - top, DAUB);
    for side in [-1, 1] {
        yard.limb((x + side * (head - 3), top), (x + side * (foot - 3), y - 2), (3.0, 3.0), DAUB);
        yard.limb((x + side * (head - 7), top), (x + side * (foot - 7), y), (3.0, 3.0), EMPTY);
    }
    yard.rect(x - head + 4, top, 2 * head - 8, y - top, EMPTY);
    yard.passage(x, y, foot + 4, DOOR);
    yard.rect(x - foot - 6, y, 2 * foot + 12, 6, STONE);
    for (k, half) in [foot - 4, foot - 7, head - 3].into_iter().enumerate() {
        yard.backs.push(Back::Wall(Wall::Planks, x - half, y - (k as i32 + 1) * STOREY, 2 * half, STOREY, if k == 2 { 26 } else { 0 }));
    }
    for side in [-1, 1] {
        yard.fill(x + side * (foot - 5) - 1, y - DOOR - 3, 3, DOOR + 3, BEAM);
    }
    for k in 1..=storeys {
        yard.fill(x - foot + 6, y - k * STOREY, 2 * foot - 12, 2, BEAM);
    }
    yard.gable(x, top, head + 5, 30, THATCH);
    yard.backs.push(Back::Scene(Scene::Sails, x, top + 4));
    let side = if r.chance(50) { -1 } else { 1 };
    yard.prop(Prop::Crate, x + side * 9, y - STOREY);
    yard.prop(Prop::Barrel, x - side * 11, y - STOREY);
    yard.heap(x + side * 8, y - 2 * STOREY, 7, 5, SPLINT);
    yard.put(Thing::Torch, x, y - 22);
    yard.treasure(r, x, y - storeys * STOREY);
    yard.fence(x + side * 34 - 9, y, 18);
}

/// A barn, a field with a scarecrow in it, and a cart.
pub(crate) fn farm(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    let barn = x - side * 54;
    yard.house(barn, y, House { wall: WOOD, roof: THATCH, back: Wall::Planks, wide: 64, storeys: 1, pitch: 30 });
    // Hay, up under the roof and down below.
    yard.heap(barn - side * 22, y - STOREY, 11, 7, THATCH);
    yard.heap(barn - side * 14, y, 11, 7, THATCH);
    yard.treasure(r, barn, y - STOREY);
    yard.prop(Prop::Barrel, barn + side * 9, y);
    yard.prop(Prop::Cart, x - side * 6, y);
    // Furrows, with corn as high as one's chest.
    let (a, b) = ((x + side * 14).min(x + side * 88), (x + side * 14).max(x + side * 88));
    yard.rect(a, y, b - a, 4, DIRT);
    for at in (a..b).step_by(2) {
        yard.fill(at, y - r.range(10, 16), 1, 16, GRASS);
        if r.chance(60) {
            yard.fill(at, y - 17, 1, 4, STRAW);
        }
    }
    let crow = x + side * 50;
    yard.fill(crow, y - 30, 2, 30, BEAM);
    yard.fill(crow - 9, y - 23, 20, 2, BEAM);
    yard.fill(crow - 5, y - 21, 12, 9, STRAW);
    yard.op(Op::Ellipse(crow, y - 31, 4, 4, STRAW));
    yard.fill(crow - 6, y - 36, 14, 2, STRAW);
    yard.fence(a, y, 18);
}

/// A brook with a hump of a bridge over it.
pub(crate) fn brook(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    yard.rect(x - 52, y - 12, 104, 12, EMPTY);
    yard.heap(x, y, 50, 17, STONE);
    yard.op(Op::Ellipse(x, y + 1, 27, 11, EMPTY));
    yard.pool(x, y, (34, r.range(18, 26), 3), DIRT, WATER);
    yard.stain((x - 50, y - 18, 100, 18), STONE, MOSS, 26, 5);
    for side in [-1, 1] {
        yard.fill(x + side * 24 - 1, y - 27, 2, 14, BEAM);
        yard.fill(x + side * 46 - 1, y - 16, 2, 14, BEAM);
        reeds(yard, r, x + side * 56, 5);
    }
}

/// A river boat that the mud has got: the deck slopes, and there is water in
/// the hold.
pub(crate) fn wreck(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    let at = |dx: i32, dy: i32| (x + side * dx, y + dy);
    yard.rect(x - 70, y - 12, 140, 12, EMPTY);
    yard.pool(x, y, (74, 13, 3), DIRT, WATER);
    // Keel, bow and stern, with a hole in her that one gets in by.
    yard.limb(at(-46, 9), at(36, 12), (3.0, 3.0), WOOD);
    yard.limb(at(-46, 9), at(-66, -27), (2.6, 2.0), WOOD);
    yard.limb(at(36, 12), at(58, -19), (2.6, 2.0), WOOD);
    yard.limb(at(58, -19), at(70, -22), (1.8, 1.0), WOOD);
    yard.limb(at(-62, -23), at(52, -13), (1.6, 1.6), BEAM);
    // Ribs, a broken mast and what hangs from it.
    for k in [-34, -16, 2, 20] {
        yard.limb(at(k, 10), at(k - 2, -17), (0.8, 0.8), BEAM);
    }
    yard.limb(at(-8, 8), at(6, -74), (2.0, 1.4), BEAM);
    yard.limb(at(-19, -59), at(25, -52), (1.0, 1.0), BEAM);
    for k in 0..12 {
        yard.fill(at(-16 + k * 3, 0).0, y - 57 + k / 2, 3, r.range(9, 16), LINEN);
    }
    yard.put(Thing::Torch, at(-56, 0).0, y - 33);
    yard.prop(Prop::Barrel, at(30, 0).0, y + 8);
    yard.treasure(r, at(-22, 0).0, y + 6);
    yard.prop(Prop::Crate, at(-44, 0).0, y - 23);
}

/// A walk of boards over deep mud, with a hut halfway.
pub(crate) fn boards(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.rect(x - 92, y - 12, 184, 12, EMPTY);
    yard.pool(x, y, (86, 24, 3), DIRT, WATER);
    yard.fill(x - 92, y - 4, 184, 2, BEAM);
    for k in -5..=5 {
        yard.fill(x + k * 17 - 1, y - 2, 2, 28, BEAM);
        yard.fill(x + k * 17 - 1, y - 9, 2, 5, BEAM);
    }
    let hut = x + side * 20;
    yard.put(Thing::Site(SiteKind::Shop), hut, y - 4);
    yard.lamp(x - side * 52, y - 4);
    reeds(yard, r, x - 82, 9);
    reeds(yard, r, x + 82, 9);
    // What was thrown in stays in.
    yard.heap(x - side * 34, y + 19, 12, 5, COIN);
}

/// A hall that sank. Its arches still show; the rest is under the mud, and half
/// full of water.
pub(crate) fn drowned(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let side = if r.chance(50) { -1 } else { 1 };
    yard.floor(x - 60, y, 120, 5, BRICK);
    for (off, tall) in [(-52, 34), (-18, 44), (18, 44), (52, 20)] {
        yard.fill(x + side * off - 4, y - tall, 8, tall, PILLAR);
    }
    yard.limb((x - side * 56, y - 36), (x + side * 22, y - 47), (3.6, 3.6), BRICK);
    yard.limb((x + side * 12, y - 47), (x + side * 24, y - 47), (4.4, 4.4), BRICK);
    let floor = y + 78;
    yard.chamber(x, floor, 62, 44, BRICK, Wall::Bricks);
    yard.ladder(x - side * 34, (y, floor), 44, BRICK, Wall::Bricks);
    yard.fill(x - 62, floor - 13, 124, 13, WATER);
    for off in [-12, 16, 44] {
        yard.fill(x + side * off - 4, floor - 44, 8, 44, PILLAR);
    }
    // A dry ledge at the far end.
    yard.rect(x + side * 48 - 14, floor - 18, 28, 18, BRICK);
    yard.treasure(r, x + side * 46, floor - 18);
    yard.put(Thing::Torch, x + side * 2, floor - 28);
    yard.prop(Prop::Urn, x, floor);
    yard.stain((x - 68, y - 52, 136, floor - y + 60), BRICK, MOSS, 42, 7);
}
