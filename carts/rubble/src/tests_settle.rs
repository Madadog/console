//! Tests of rubble that settles, and of rubble that must not.

use crate::cells::*;
use crate::gen::*;
use crate::tests::*;
use crate::world::*;
use rapier2d::prelude::Vector;

fn fill(w: &mut World, x: i32, y: i32, bw: i32, bh: i32, m: Mat) {
    for y in y..y + bh {
        for x in x..x + bw {
            w.grid.set(x, y, cell(m, 7));
        }
    }
}

/// Runs the world with rubble settling, and nobody about.
fn run(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step();
        w.settle_rubble(&|_| false, &|_, _, _, _| true);
    }
}

/// A piece with a pattern to it, a little askew.
fn piece(w: &mut World, x: i32, y: i32, bw: i32, bh: i32, m: Mat, turn: f32) -> usize {
    let cells = (0..bw * bh).map(|i| cell(m, ((i % bw) * 3 + i / bw * 5) as u8 & 15)).collect();
    let at = Place { x: x as f32, y: y as f32, cos: turn.cos(), sin: turn.sin() };
    w.add_body(bw, bh, cells, at, Vector::ZERO, 0.0, None).unwrap()
}

fn solid(w: &World) -> usize {
    count(&w.grid, BRICK)
}

#[test]
fn settled_rubble_looks_as_it_did_and_stays() {
    for turn in [0.0, 0.3, 0.7, 1.2] {
        let mut w = arena();
        let s = piece(&mut w, 250, 270, 17, 9, BRICK, turn);
        let mut last = Vec::new();
        for t in 0.. {
            assert!(t < 900, "never settles");
            if let Some(b) = &w.bodies[s] {
                last = b.lying();
            } else {
                break;
            }
            run(&mut w, 1);
        }
        let same = last.iter().filter(|c| w.grid.raw(c.0, c.1) == c.2).count();
        assert!(same + 6 >= last.len() && last.len() >= 140, "{turn}: {same} of {} cells", last.len());
        assert_eq!(solid(&w), same);
        run(&mut w, 600);
        assert_eq!((w.stats().0, solid(&w)), (0, same), "and that is that");
    }
}

#[test]
fn settled_rubble_falls_when_undermined() {
    let mut w = arena();
    fill(&mut w, 200, 240, 100, 8, STONE);
    fill(&mut w, 196, 240, 4, 60, BEDROCK);
    fill(&mut w, 300, 240, 4, 60, BEDROCK);
    piece(&mut w, 250, 230, 20, 10, BRICK, 0.0);
    run(&mut w, 500);
    assert_eq!((w.stats().0, solid(&w)), (0, 200));
    // Cut the ledge on both sides of it.
    for x in [230, 270] {
        w.carve(x as f32, 244.0, 7.0, 8, 0.0, 0.0);
    }
    run(&mut w, 40);
    assert!(w.stats().0 >= 1, "it comes down with the ledge");
    run(&mut w, 60);
    let low = (0..N * N).map(|i| (i % N, i / N)).filter(|&(x, y)| w.grid.mat(x, y) == BRICK || w.grid.body(x, y).is_some()).map(|c| c.1).min().unwrap();
    assert!(low > 260, "down to {low}");
}

#[test]
fn rubble_settles_on_sand_and_falls_when_that_runs_out() {
    let mut w = arena();
    fill(&mut w, 200, 270, 4, 30, BEDROCK);
    fill(&mut w, 300, 270, 4, 30, BEDROCK);
    fill(&mut w, 204, 270, 96, 30, SAND);
    piece(&mut w, 250, 262, 22, 10, WOOD, 0.0);
    run(&mut w, 900);
    assert_eq!((w.stats().0, w.perches.len()), (0, 1), "{:?}", w.bodies.iter().flatten().map(|b| (b.pose, b.support)).collect::<Vec<_>>());
    let top = |w: &World| (0..300).find(|&y| (204..300).any(|x| w.grid.mat(x, y) == LUMBER || w.grid.body(x, y).is_some())).unwrap();
    let y = top(&w);
    // The sand is let out below, not where the piece is.
    for x in 204..300 {
        for y in 285..300 {
            if w.grid.mat(x, y) == SAND {
                w.grid.set(x, y, 0);
            }
        }
    }
    run(&mut w, 400);
    assert!(top(&w) > y + 8, "from {y} to {}", top(&w));
    assert_eq!(count(&w.grid, LUMBER) + count(&w.grid, BODY) / 200 * 220, 220, "in one piece");
}

#[test]
fn settled_rubble_is_kept_with_its_chunk() {
    let mut w = arena();
    piece(&mut w, 250, 285, 20, 10, BRICK, 0.0);
    run(&mut w, 400);
    let was: Vec<Mat> = (0..64 * 32).map(|i| w.grid.mat(220 + i % 64, 270 + i / 64)).collect();
    assert_eq!(was.iter().filter(|m| **m == BRICK).count(), 200);
    w.focus(1200.0, 256.0);
    run(&mut w, 5);
    w.focus(256.0, 256.0);
    let now: Vec<Mat> = (0..64 * 32).map(|i| w.grid.mat(220 + i % 64, 270 + i / 64)).collect();
    assert!(was == now);
}

#[test]
fn heaps_settle_from_below() {
    // How well one settles is luck, so this goes by many.
    let mut left = 0;
    for k in 0..24 {
        let mut w = arena();
        for i in 0..12 {
            piece(&mut w, 230 + (i * 23 + k * 7) % 60, 285 - i * 14, 10 + (i + k) % 4, 7 + (i + k) % 3, BRICK, (i + k * 5) as f32);
        }
        run(&mut w, 1500);
        left += w.stats().0;
    }
    assert!(left <= 24 * 4, "{:.1} of 12 are still bodies", left as f32 / 24.0);
}

#[test]
fn some_things_never_settle() {
    type Set = fn(&mut World);
    let cases: [(&str, Set); 11] = [
        ("a crate", |w| {
            w.add_body(16, 16, vec![cell(WOOD, 3); 256], Place::at(250.0, 290.0), Vector::ZERO, 0.0, Some(Prop::Crate));
        }),
        ("a corpse", |w| {
            piece(w, 250, 290, 14, 10, FLESH, 0.0);
        }),
        ("a grating", |w| {
            piece(w, 250, 290, 14, 10, GRATE, 0.0);
        }),
        ("on a platform", |w| {
            fill(w, 200, 280, 100, 3, BEAM);
            fill(w, 196, 240, 4, 60, BEDROCK);
            fill(w, 300, 240, 4, 60, BEDROCK);
            piece(w, 250, 272, 14, 10, BRICK, 0.0);
        }),
        ("on a grate", |w| {
            fill(w, 200, 280, 100, 3, GRATE);
            piece(w, 250, 272, 14, 10, BRICK, 0.0);
        }),
        ("in water", |w| {
            fill(w, 200, 280, 4, 20, BEDROCK);
            fill(w, 300, 280, 4, 20, BEDROCK);
            fill(w, 204, 282, 96, 18, WATER);
            piece(w, 250, 290, 14, 10, BRICK, 0.0);
        }),
        ("between two walls", |w| {
            fill(w, 230, 270, 10, 30, STONE);
            fill(w, 250, 270, 10, 30, STONE);
            piece(w, 245, 290, 10, 10, BRICK, 0.0);
        }),
        ("under a low roof", |w| {
            fill(w, 200, 260, 100, 14, BEDROCK);
            fill(w, 196, 260, 4, 40, BEDROCK);
            piece(w, 250, 290, 14, 10, BRICK, 0.0);
        }),
        ("too tall", |w| {
            piece(w, 250, 280, 34, 32, BRICK, 0.0);
        }),
        ("a load", |w| w.hang(250, 20, 50, Load::Block(16, 12, BRICK))),
        ("on another body", |w| {
            w.add_body(20, 12, vec![cell(IRON, 3); 240], Place::at(250.0, 293.0), Vector::ZERO, 0.0, Some(Prop::Crate));
            piece(w, 250, 280, 14, 10, BRICK, 0.0);
        }),
    ];
    for (name, set) in cases {
        let mut w = arena();
        set(&mut w);
        let n = w.stats().0;
        run(&mut w, 900);
        assert_eq!(w.stats().0, n, "{name}");
    }
    // Nor while someone stands in it.
    let mut w = arena();
    piece(&mut w, 250, 294, 14, 10, BRICK, 0.0);
    for _ in 0..600 {
        w.step();
        w.settle_rubble(&|_| false, &|_, _, _, _| false);
    }
    assert_eq!(w.stats().0, 1);
}

#[test]
fn a_slab_too_big_for_a_perch_does_not_come_and_go() {
    let mut w = arena();
    fill(&mut w, 200, 270, 4, 30, BEDROCK);
    fill(&mut w, 300, 270, 4, 30, BEDROCK);
    fill(&mut w, 204, 270, 96, 30, SAND);
    piece(&mut w, 250, 255, 44, 22, WOOD, 0.0);
    for t in 0..1200 {
        run(&mut w, 1);
        assert_eq!(count(&w.grid, WOOD) + count(&w.grid, LUMBER), 0, "settled on tick {t}");
    }
}
