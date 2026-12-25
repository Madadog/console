//! What grows wild in each land, or lies about there. Trees are real wood: they
//! burn, and come down once they are cut through (see `felling.rs`). Everyone
//! walks past them, and past bushes; rocks are to be got over.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::soils::land_by;
use crate::yard::*;

/// How far a crown may reach to either side, and so how close to a land's edge
/// a tree may stand.
const REACH: i32 = 44;

/// Plants the wild parts of a land.
pub(crate) fn sow(yard: &mut Yard) {
    let mut r = Rng::new(hash(yard.lay.tract.land, 12, yard.lay.world ^ 0x50));
    let (x0, x1) = yard.sides();
    let mut x = x0 + REACH;
    while x < x1 - REACH {
        let land = land_by(x, r.next() >> 5);
        let y = yard.top(x);
        // How far it is from anything built.
        let built = yard.ground.lots.iter().map(|l| (l.x - x).abs() - l.half);
        let free = built.chain(yard.holes.iter().map(|h| (h - x).abs() - 24)).min().unwrap_or(999);
        if let (true, Some(n)) = (free > -20, woods(land)) {
            let pic = r.range(0, 2) as u8;
            if r.chance(n) {
                yard.backs.push(Back::Scene(Scene::Trees(land, pic), x + r.range(-9, 9), y + 9));
            }
        }
        if free > 6 {
            grow(yard, &mut r, land, x, y, free);
        }
        x += match land {
            Land::Wood => r.range(20, 36),
            Land::Peaks | Land::Mire | Land::Vale => r.range(24, 48),
            _ => r.range(34, 70),
        };
    }
}

/// How often there are trees far off, if there ever are, in percent.
fn woods(land: Land) -> Option<u32> {
    match land {
        Land::Wood => Some(90),
        Land::Peaks => Some(45),
        Land::Vale => Some(38),
        Land::Mire => Some(40),
        Land::Barrows => Some(22),
        _ => None,
    }
}

/// One thing that grows or lies in a land, on the ground at (`x`, `y`), with
/// so much room to either side.
fn grow(yard: &mut Yard, r: &mut Rng, land: Land, x: i32, y: i32, free: i32) {
    let roll = r.range(0, 99);
    // Crowns keep off roofs.
    let roomy = free > 26;
    let flat = (yard.top(x - 13) - y).abs().max((yard.top(x + 13) - y).abs()) < 5;
    match land {
        Land::Peaks => match roll {
            0..58 if y > 440 => pine(yard, r, x, y),
            0..60 if flat => rock(yard, r, x, y, ROCK),
            60..72 if flat => rock(yard, r, x, y, ICE),
            82..90 => yard.op(Op::Spike(x, y + 2, 4, -r.range(8, 15), CRYSTAL)),
            _ => {}
        },
        Land::Barrows => match roll {
            0..26 if roomy => bare(yard, r, x, y, 36),
            0..46 => headstone(yard, r, x, y),
            46..62 if flat => rock(yard, r, x, y, STONE),
            62..74 => bush(yard, r, x, y),
            74..82 => bones(yard, r, x, y),
            _ => {}
        },
        Land::Wood => match roll {
            0..58 if roomy => giant(yard, r, x, y),
            0..70 => bush(yard, r, x, y),
            70..84 => caps(yard, r, x, y),
            84..90 => stump(yard, r, x, y),
            90..95 => yard.prop(Prop::Puffball, x, y),
            _ => rock(yard, r, x, y, STONE),
        },
        Land::Vale => match roll {
            0..42 if roomy => oak(yard, r, x, y),
            0..62 => bush(yard, r, x, y),
            62..66 if flat => rock(yard, r, x, y, STONE),
            66..70 => stump(yard, r, x, y),
            _ => {}
        },
        Land::Mire => match roll {
            0..30 if roomy => willow(yard, r, x, y),
            0..44 => stump(yard, r, x, y),
            44..74 => reeds(yard, r, x, 14),
            74..84 => caps(yard, r, x, y),
            84..92 => bush(yard, r, x, y),
            _ => {}
        },
        Land::Dunes => match roll {
            0..30 => cactus(yard, r, x, y),
            30..44 if flat => rock(yard, r, x, y, SANDSTONE),
            44..56 => bones(yard, r, x, y),
            56..64 => yard.prop(Prop::Urn, x, y),
            // The top of something that the sand has all but covered.
            64..74 => yard.rect(x - 4, y - r.range(8, 22), 8, 40, SANDSTONE),
            _ => {}
        },
        Land::Cinders => match roll {
            0..34 => {
                let tall = r.range(10, 26);
                yard.op(Op::Spike(x, y + 4, 4 + tall / 6, -tall, OBSIDIAN));
                yard.op(Op::Spike(x + 7, y + 4, 4, -tall / 2 - 3, OBSIDIAN));
            }
            34..56 if flat => rock(yard, r, x, y, BASALT),
            56..68 if roomy => bare(yard, r, x, y, 26),
            68..76 if flat => ember_pit(yard, x, y),
            76..90 if flat => {
                yard.floor(x - 9, y, 18, 4, BASALT);
                yard.put(Thing::Gadget(Gadget::Vent), x, y);
            }
            _ => {}
        },
    }
}

// ----------------------------------------------------------------------- trees

/// Roots that spread a little at its foot.
fn roots(yard: &mut Yard, x: i32, y: i32, wide: i32) {
    for side in [-1, 1] {
        yard.limb((x, y - wide / 2), (x + side * wide, y + 3), (wide as f32 / 3.4, 1.0), TRUNK);
    }
}

/// A broad tree with a round crown.
pub(crate) fn oak(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let tall = r.range(34, 54);
    let head = (x + r.range(-4, 4), y - tall);
    let arms = [-1, 1].map(|side| {
        let from = y - tall * r.range(52, 72) / 100;
        ((x, from), (x + side * r.range(11, 17), from - r.range(8, 14)))
    });
    yard.leaves(head.0, head.1 - 2, r.range(17, 22), r.range(12, 15));
    for (_, to) in arms {
        yard.leaves(to.0, to.1 - 3, r.range(10, 13), r.range(8, 10));
    }
    yard.limb((x, y + 4), head, (3.8, 2.0), TRUNK);
    for (from, to) in arms {
        yard.limb(from, to, (1.8, 1.1), TRUNK);
    }
    roots(yard, x, y, 7);
}

/// A dark old tree, twice as high.
pub(crate) fn giant(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let tall = r.range(66, 90);
    let head = (x + r.range(-5, 5), y - tall);
    yard.leaves(head.0, head.1, r.range(21, 27), r.range(12, 15));
    let low = y - tall * r.range(55, 68) / 100;
    for side in [-1, 1] {
        let to = (x + side * r.range(14, 20), low - r.range(8, 20));
        yard.leaves(to.0, to.1 - 2, r.range(12, 16), r.range(7, 9));
        yard.limb((x, low + r.range(-4, 6)), to, (2.6, 1.2), TRUNK);
        // What hangs from it can be climbed.
        if r.chance(45) {
            yard.fill(to.0 + side * r.range(0, 6), to.1, 2, r.range(16, 38), VINE);
        }
    }
    yard.limb((x, y + 5), head, (5.4, 2.6), TRUNK);
    roots(yard, x, y, 12);
}

/// Tiers of needles.
pub(crate) fn pine(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let tall = r.range(44, 74);
    let tiers = 3 + tall / 24;
    for k in 0..tiers {
        let foot = y - 12 - (tall - 14) * k / tiers;
        let hw = 17 - 11 * k / tiers;
        yard.op(Op::Spike(x, foot, hw, -(tall / tiers + 13), LEAF));
    }
    yard.limb((x, y + 4), (x, y - tall), (2.6, 1.0), TRUNK);
}

/// A dead tree: nothing but its limbs.
pub(crate) fn bare(yard: &mut Yard, r: &mut Rng, x: i32, y: i32, tall: i32) {
    let tall = tall + r.range(-6, 10);
    let lean = r.range(-7, 7);
    yard.limb((x, y + 4), (x + lean, y - tall), (3.4, 1.4), TRUNK);
    for k in 0..4 {
        let side = if k % 2 == 0 { -1 } else { 1 };
        let at = 40 + k * 17;
        let from = (x + lean * at / 100, y - tall * at / 100);
        let elbow = (from.0 + side * r.range(7, 12), from.1 - r.range(2, 8));
        yard.limb(from, elbow, (1.7, 1.2), TRUNK);
        yard.limb(elbow, (elbow.0 + side * r.range(1, 5), elbow.1 - r.range(6, 12)), (1.2, 0.7), TRUNK);
    }
    roots(yard, x, y, 7);
}

/// A bent tree with creepers down to the water.
pub(crate) fn willow(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let tall = r.range(38, 52);
    let side = if r.chance(50) { -1 } else { 1 };
    let (mid, head) = ((x - side * 5, y - tall / 2), (x + side * 8, y - tall));
    yard.leaves(head.0, head.1, r.range(19, 24), 9);
    yard.limb((x, y + 4), mid, (4.2, 3.2), TRUNK);
    yard.limb(mid, head, (3.2, 1.8), TRUNK);
    yard.limb(mid, (x - side * 16, y - tall + 6), (2.0, 1.0), TRUNK);
    yard.leaves(x - side * 17, y - tall + 4, 11, 6);
    for _ in 0..6 {
        yard.fill(head.0 + r.range(-19, 19), head.1 + 2, 1, r.range(14, tall - 8), VINE);
    }
    roots(yard, x, y, 8);
}

/// A palm, bent by the wind.
pub(crate) fn palm(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let tall = r.range(38, 56);
    let bend = if r.chance(50) { -1 } else { 1 } * r.range(6, 13);
    let (a, b, head) = ((x, y + 4), (x + bend / 4, y - tall / 2), (x + bend, y - tall));
    for (out, up, drop) in [(17, 5, 9), (13, 9, 3), (19, 0, 13)] {
        for side in [-1, 1] {
            let elbow = (head.0 + side * out * 6 / 10, head.1 - up);
            yard.limb(head, elbow, (1.6, 1.8), LEAF);
            yard.limb(elbow, (head.0 + side * out, head.1 - up + drop), (1.8, 0.8), LEAF);
        }
    }
    yard.limb(a, b, (2.6, 1.9), TRUNK);
    yard.limb(b, head, (1.9, 1.5), TRUNK);
}

/// What is left of a tree.
fn stump(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    yard.limb((x, y + 3), (x, y - r.range(3, 7)), (4.0, 3.6), TRUNK);
    roots(yard, x, y, 8);
}

// ---------------------------------------------------------------------- smaller

fn bush(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let rx = r.range(7, 12);
    yard.leaves(x, y - 3, rx, r.range(5, 7));
    if r.chance(50) {
        yard.leaves(x + rx, y - 2, rx * 2 / 3, 4);
    }
}

/// Reeds, every so many cells.
pub(crate) fn reeds(yard: &mut Yard, r: &mut Rng, x: i32, half: i32) {
    let mut at = x - half;
    while at < x + half {
        let (y, tall) = (yard.top(at), r.range(7, 17));
        yard.fill(at, y - tall, 1, tall + 4, GRASS);
        at += r.range(1, 4);
    }
}

/// A handful of small mushrooms, low enough to step over.
fn caps(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    for k in 0..r.range(2, 5) {
        let at = x + k * 6 - 9;
        let y = yard.top(at).max(y - 3);
        yard.rect(at, y - 3, 1, 4, BONE);
        yard.rect(at - 1, y - 4, 3, 2, FUNGUS);
    }
}

fn cactus(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let tall = r.range(15, 30);
    yard.limb((x, y + 2), (x, y - tall), (2.6, 2.4), LEAF);
    for side in [-1, 1] {
        if r.chance(75) {
            let at = y - r.range(tall / 3, tall * 2 / 3);
            yard.limb((x, at), (x + side * 7, at), (1.4, 1.6), LEAF);
            yard.limb((x + side * 7, at), (x + side * 7, at - r.range(5, 10)), (1.6, 1.4), LEAF);
        }
    }
}

/// A lump of rock, half in the ground.
fn rock(yard: &mut Yard, r: &mut Rng, x: i32, y: i32, m: Mat) {
    let (rx, ry) = (r.range(6, 15), r.range(5, 11));
    yard.op(Op::Ellipse(x, y + 1, rx, ry, m));
    if r.chance(50) {
        yard.op(Op::Ellipse(x + rx, y + 2, rx * 2 / 3, ry * 2 / 3, m));
    }
}

fn headstone(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    let tall = r.range(8, 13);
    yard.rect(x - 3, y - tall, 7, tall + 5, STONE);
    yard.rect(x - 2, y - tall - 1, 5, 1, STONE);
    // Somebody lies there, and may have had something on them.
    yard.rect(x + 4, y + 12, 18, 5, BONE);
    if r.chance(35) {
        yard.rect(x + 9, y + 10, 7, 2, COIN);
    }
}

fn bones(yard: &mut Yard, r: &mut Rng, x: i32, y: i32) {
    yard.op(Op::Ellipse(x, y - 2, 5, 4, BONE));
    for k in 0..r.range(2, 4) {
        yard.limb((x + 8 + k * 5, y + 2), (x + 10 + k * 5, y - 7 + k), (0.8, 0.6), BONE);
    }
}

/// A crack in the ground with a glow in it, too narrow to fall into.
fn ember_pit(yard: &mut Yard, x: i32, y: i32) {
    yard.limb((x - 3, y + 1), (x + 4, y + 17), (2.4, 1.0), LAVA);
}
