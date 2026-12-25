//! What is hidden in the ground of the open country: beds of other stuff in
//! the rock, seams of ore, and hollows that hold something worth digging for.
//! Some hollows have a way in, and some lead on to the next.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::yard::*;

/// The deepest row a hollow's floor may be at, from the top of the world, and
/// how far under the grass it is at least.
const LOWEST: i32 = SKY * ROOM_H - 34;
const COVER: i32 = 76;
/// How far apart hollows are, and how far a tunnel goes at most.
const APART: i32 = 150;
const FAR: i32 = 420;

pub(crate) fn dig(yard: &mut Yard) {
    let land = yard.lay.tract.place();
    let r = &mut Rng::new(hash(yard.lay.tract.land, 13, yard.lay.world ^ 0x50));
    let (x0, x1) = yard.sides();
    // Nothing deep that is built there may be in the way.
    let mut dug: Vec<(i32, i32)> = Vec::new();
    let deep = |yard: &Yard, a: i32, b: i32| yard.ground.lots.iter().any(|l| l.what.deep() && l.x + l.half + 60 > a && l.x - l.half - 60 < b);
    for _ in 0..40 {
        let x = r.range(x0 + 70, x1 - 70);
        if dug.len() < 5 && !deep(yard, x, x) && dug.iter().all(|d| (d.0 - x).abs() > APART) {
            let top = lowest(yard, x, 50);
            dug.push((x, r.range((top + COVER).min(LOWEST), (top + 190).min(LOWEST))));
        }
    }
    dug.sort_unstable();
    let joined: Vec<bool> = dug
        .windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            b.0 - a.0 < FAR && !deep(yard, a.0, b.0) && (a.0..b.0).step_by(16).all(|x| yard.top(x) + 40 < a.1.min(b.1))
        })
        .collect();
    // What is hollow, from where to where.
    let mut voids: Vec<(i32, i32)> = dug.iter().map(|d| (d.0 - 60, d.0 + 60)).collect();
    voids.extend(dug.windows(2).zip(&joined).filter(|(_, j)| **j).map(|(w, _)| (w[0].0, w[1].0)));
    beds(yard, r, land, &voids);
    // Tunnels first, so that the hollows' floors lie over them. They are level
    // as far as such a floor goes.
    for (w, _) in dug.windows(2).zip(&joined).filter(|(_, j)| **j) {
        let (a, b) = (w[0], w[1]);
        let way = [(a.0, a.1 - 13), (a.0 + 54, a.1 - 13), (b.0 - 54, b.1 - 13), (b.0, b.1 - 13)];
        way.windows(2).for_each(|w| yard.bore(w[0], w[1], (12.0, 12.0), 4.0, EMPTY));
        yard.put(Thing::Torch, (a.0 + b.0) / 2, (a.1 + b.1) / 2 - 18);
    }
    let mut open = r.chance(50);
    for &(x, y) in &dug {
        hollow(yard, r, land, x, y);
        // Every other one can be found without digging.
        let free = yard.ground.lots.iter().all(|l| (l.x - x).abs() > l.half + 40);
        if open && free {
            way_in(yard, r, x, y);
        }
        open = !open || !free;
    }
}

/// The lowest that the ground lies within so many cells of a column.
fn lowest(yard: &Yard, x: i32, half: i32) -> i32 {
    (-2..=2).map(|k| yard.top(x + half * k / 2)).max().unwrap()
}

/// Beds of other stuff in the rock, and veins of ore. What runs or trickles
/// keeps away from hollows.
fn beds(yard: &mut Yard, r: &mut Rng, land: Land, voids: &[(i32, i32)]) {
    let (x0, x1) = yard.sides();
    let stuff = match land {
        Land::Peaks => [ICE, STONE, BASALT, ICE],
        Land::Barrows => [CLAY, STONE, DIRT, GRAVEL],
        Land::Wood => [DIRT, MOSS, STONE, DIRT],
        Land::Vale => [DIRT, STONE, CLAY, GRAVEL],
        Land::Mire => [CLAY, DIRT, WATER, METHANE],
        Land::Dunes => [SANDSTONE, SAND, SANDSTONE, DIRT],
        Land::Cinders => [BASALT, OBSIDIAN, BASALT, LAVA],
    };
    let mut lens = |yard: &mut Yard, m: Mat, (rx, ry): (i32, i32), over: i32| {
        let x = r.range(x0 + 30 + rx, x1 - 30 - rx);
        let y = lowest(yard, x, rx) + r.range(over + ry, 250);
        let tilt = r.range(-rx / 5, rx / 5);
        let steady = info(m).kind == Kind::Solid;
        let near = |a: i32, b: i32| x + rx + 24 > a && x - rx - 24 < b;
        if steady || !voids.iter().any(|v| near(v.0, v.1)) && !yard.ground.lots.iter().any(|l| l.what.deep() && near(l.x - l.half, l.x + l.half)) {
            yard.bore((x - rx, y - tilt), (x + rx, y + tilt), (ry as f32 * 0.5, ry as f32 * 0.8), ry as f32 * 0.6, m);
        }
    };
    for k in 0..22 {
        lens(yard, stuff[k % 4], (24 + (k as i32 * 13) % 40, 7 + (k as i32 * 5) % 9), 56);
    }
    for k in 0..9 {
        lens(yard, if k % 3 == 2 { CRYSTAL } else { ORE }, (6 + k % 5, 4 + k % 3), 46);
    }
}

/// A cave with a level floor, something in it, and a look of its own.
fn hollow(yard: &mut Yard, r: &mut Rng, land: Land, x: i32, y: i32) {
    let half = r.range(34, 48);
    yard.bore((x - half + 10, y - 15), (x + half - 10, y - 17), (13.0, 15.0), 7.0, EMPTY);
    let floor = match land {
        Land::Peaks => FIRN,
        Land::Barrows | Land::Vale => STONE,
        Land::Wood | Land::Mire => MOSS,
        Land::Dunes => SANDSTONE,
        Land::Cinders => BASALT,
    };
    yard.rect(x - half, y, 2 * half, 7, floor);
    let side = if r.chance(50) { -1 } else { 1 };
    match land {
        Land::Peaks => {
            for k in [-26, -14, 9, 24] {
                yard.op(Op::Spike(x + k, y - 34, 4, r.range(9, 17), ICE));
            }
            yard.op(Op::Spike(x - side * 26, y + 1, 5, -14, CRYSTAL));
        }
        Land::Wood => {
            yard.op(Op::Web(x - side * 22, y - 22, 13));
            yard.fill(x + side * 12, y - 32, 2, 18, VINE);
        }
        // The air is bad down here.
        Land::Mire => yard.fill(x - half + 6, y - 32, 2 * half - 12, 9, METHANE),
        Land::Cinders => yard.bowl(x - side * 24, y, 8, 5, LAVA),
        Land::Dunes => yard.heap(x - side * 22, y, 15, 12, SAND),
        Land::Barrows => yard.prop(Prop::Coffin, x - side * 20, y),
        Land::Vale => yard.prop(Prop::Barrel, x - side * 22, y),
    }
    yard.treasure(r, x + side * 8, y);
}

/// A winding shaft from the grass down to a cave, with rungs all the way.
fn way_in(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let mouth = x + r.range(-16, 16);
    let top = yard.top(mouth);
    yard.holes.push(mouth);
    let bend = (x + r.range(-14, 14), (top + y) / 2);
    yard.bore((mouth, top - 6), bend, (9.0, 8.0), 3.0, EMPTY);
    yard.bore(bend, (x, y - 14), (8.0, 9.0), 3.0, EMPTY);
    // Each rung is where the shaft is at that height.
    let mut at = y - 24;
    while at > top - 2 {
        let (from, to) = if at < bend.1 { ((mouth, top - 6), bend) } else { (bend, (x, y - 14)) };
        let t = ((at - from.1) as f32 / (to.1 - from.1).max(1) as f32).clamp(0.0, 1.0);
        yard.fill(from.0 + ((to.0 - from.0) as f32 * t) as i32 - 13, at, 26, 2, BEAM);
        at -= 22;
    }
    // Something to know it by from afar.
    yard.fill(mouth - 17, yard.top(mouth - 17) - 20, 2, 22, BEAM);
    yard.fill(mouth - 17, yard.top(mouth - 17) - 20, 9, 2, BEAM);
    yard.put(Thing::Torch, mouth - 10, yard.top(mouth - 17) - 14);
}
