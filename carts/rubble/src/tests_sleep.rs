//! Tests of what falls asleep, and of what wakes it.

use crate::cells::*;
use crate::tests::*;
use crate::world::*;

fn at(w: &World, s: usize) -> (f32, f32) {
    let p = w.place(w.bodies[s].as_ref().unwrap());
    (p.x, p.y)
}

fn box_of(w: &mut World, x: i32, y: i32, bw: i32, bh: i32, m: Mat) {
    for y in y..y + bh {
        for x in x..x + bw {
            w.grid.set(x, y, cell(m, 7));
        }
    }
}

/// Ticks until everything sleeps.
fn until_asleep(w: &mut World) -> u32 {
    for t in 0..3000 {
        if w.stats().1 == 0 && w.chain_stats().0 {
            return t;
        }
        w.step();
    }
    panic!("never sleeps");
}

#[test]
fn sleepers_wake_when_their_support_goes() {
    // On a ledge of rock, and on another block.
    for under in [STONE, EMPTY] {
        let mut w = arena();
        box_of(&mut w, 200, 240, 60, 60, STONE);
        let low = (under == EMPTY).then(|| block(&mut w, 230, 231, 16, 16, IRON));
        let s = block(&mut w, 230, if low.is_some() { 214 } else { 231 }, 16, 16, WOOD);
        until_asleep(&mut w);
        steps(&mut w, 200);
        let (_, y) = at(&w, s);
        match low {
            Some(b) => {
                assert!(w.put_away(b).is_some());
            }
            None => box_of(&mut w, 200, 240, 60, 60, EMPTY),
        }
        steps(&mut w, 60);
        assert!(at(&w, s).1 > y + 10.0, "off {under}: from {y} to {}", at(&w, s).1);
    }
}

#[test]
fn sleepers_wake_when_struck_or_blasted() {
    let mut w = arena();
    let s = block(&mut w, 250, 284, 16, 16, WOOD);
    until_asleep(&mut w);
    let (x, y) = at(&w, s);
    w.shove(s, x, y - 4.0, 120.0, -60.0);
    steps(&mut w, 20);
    assert!((at(&w, s).0 - x).abs() > 3.0);
    until_asleep(&mut w);
    let (x, _) = at(&w, s);
    w.explode(x - 24.0, 290.0, 26.0);
    steps(&mut w, 20);
    let b = w.bodies.iter().flatten().map(|b| w.place(b)).map(|p| (p.x - x).abs()).fold(0.0, f32::max);
    assert!(b > 3.0, "thrown by {b}");
}

#[test]
fn a_block_that_tips_is_not_caught_in_the_act() {
    // Its middle is just past the edge.
    for over in [1, 2, 3] {
        let mut w = arena();
        box_of(&mut w, 200, 240, 50, 60, STONE);
        let s = block(&mut w, 250 + over, 227, 12, 26, STONE);
        steps(&mut w, 400);
        assert!(at(&w, s).1 > 260.0, "{over} over the edge: at {:?}", at(&w, s));
    }
}

#[test]
fn what_floats_follows_the_water() {
    let mut w = arena();
    for x in [200, 300] {
        box_of(&mut w, x, 200, 4, 100, BEDROCK);
    }
    box_of(&mut w, 204, 240, 96, 60, WATER);
    let s = block(&mut w, 250, 232, 20, 14, WOOD);
    steps(&mut w, 600);
    let (_, y) = at(&w, s);
    // A hole in the side lets it out.
    box_of(&mut w, 300, 270, 4, 30, EMPTY);
    steps(&mut w, 900);
    assert!(at(&w, s).1 > y + 8.0, "sinks with it: {y} to {}", at(&w, s).1);
}
