//! The village at home: a few houses round the waystone, a well, a stall and a
//! fountain. Which side is which follows from the seed.

use crate::cells::*;
use crate::gen::*;
use crate::lands::Lot;
use crate::parts::*;
use crate::yard::*;

/// Where things stand, from the waystone, before the village is turned about.
const HOUSES: [(i32, i32, i32); 3] = [(-150, 52, 2), (-84, 46, 1), (138, 56, 2)];
const WELL: i32 = -41;
const FOUNTAIN: i32 = 42;
const STALL: i32 = 82;

/// Which way round the village is.
fn turn(l: &Lot, world: u32) -> i32 {
    if l.seed(world) & 1 == 0 { 1 } else { -1 }
}

/// Where villagers may stand: by their doors, by the well and at the stall.
pub(crate) fn doorsteps(l: &Lot, world: u32) -> Vec<(i32, i32)> {
    let side = turn(l, world);
    [HOUSES[0].0 + 38, HOUSES[1].0, WELL + 17, STALL + 20, HOUSES[2].0 - 6].map(|x| (l.x + side * x, l.y)).to_vec()
}

pub(crate) fn build(yard: &mut Yard, l: &Lot, r: &mut Rng) {
    let side = turn(l, yard.lay.world);
    let (y, at) = (l.y, |x: i32| l.x + side * x);
    // Trodden ground all the way.
    yard.rect(l.x - 176, y, 352, 3, DIRT);
    for k in 0..5 {
        yard.backs.insert(0, Back::Scene(Scene::Cottage((k % 3) as u8), l.x - 168 + k * 80 + r.range(-12, 12), y + 2));
    }
    let looks = [(DAUB, THATCH, Wall::Planks), (WOOD, THATCH, Wall::Planks), (STONE, WOOD, Wall::Stones)];
    for ((x, wide, storeys), (wall, roof, back)) in HOUSES.into_iter().zip(looks) {
        let x = at(x);
        let eaves = yard.house(x, y, House { wall, roof, back, wide, storeys, pitch: 22 });
        yard.backs.push(Back::Scene(Scene::Hearth, x - side * (wide / 2 - 13), y));
        yard.put(Thing::Torch, x + side * 6, y - 24);
        if storeys > 1 {
            yard.backs.push(Back::Scene(Scene::Bed, x + side * 6, y - STOREY));
            yard.clutter(r, x - side * (wide / 2 - 14), y - STOREY);
            // A chimney.
            yard.fill(x + side * wide / 4, eaves - 26, 6, 17, STONE);
        } else {
            yard.backs.push(Back::Scene(Scene::Shelf, x + side * 9, y));
        }
        // Under the roof is where people keep what they forget.
        yard.prop(Prop::Urn, x, eaves);
    }
    well(yard, at(WELL), y);
    yard.floor(l.x - 22, y, 44, 4, STONE);
    yard.put(Thing::Site(SiteKind::Waystone), l.x, y);
    yard.floor(at(FOUNTAIN) - 14, y, 28, 4, STONE);
    yard.put(Thing::Site(SiteKind::Fountain), at(FOUNTAIN), y);
    yard.put(Thing::Site(SiteKind::Shop), at(STALL), y);
    for x in [-114, -20, 20, 106, 172] {
        yard.lamp(at(x), y);
    }
    yard.fence(if side > 0 { l.x - 178 } else { l.x + 180 - 27 }, y, 18);
    yard.board(at(60), y);
}

/// A ring of stones round deep water, with a roof on two posts and a bucket.
fn well(yard: &mut Yard, x: i32, y: i32) {
    yard.rect(x - 11, y - 5, 22, 40, STONE);
    yard.rect(x - 7, y - 5, 14, 35, EMPTY);
    yard.rect(x - 7, y + 12, 14, 18, WATER);
    yard.rect(x - 7, y - 5, 14, 2, BEAM);
    for post in [x - 10, x + 8] {
        yard.fill(post, y - 34, 2, 29, BEAM);
    }
    yard.gable(x, y - 34, 15, 9, THATCH);
}
