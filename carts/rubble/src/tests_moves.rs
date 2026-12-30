//! Tests of what the player gets caught on, and of what they don't.

use crate::actor::Actor;
use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::tests::*;
use crate::world::*;
use rapier2d::prelude::Vector;

fn alone(x: f32, feet: f32) -> Run {
    let mut r = on_floor(3, Class::Sword);
    r.mobs.clear();
    r.loot.clear();
    r.torches.clear();
    r.world = arena();
    r.p.a = Actor::new(x, feet, 8, 14);
    r.view = Some((256.0, 256.0));
    r
}

fn fill(r: &mut Run, x: i32, y: i32, w: i32, h: i32, m: Mat) {
    for (x, y) in (0..w * h).map(|i| (x + i % w, y + i / w)) {
        r.world.grid.set(x, y, cell(m, 7));
    }
}

fn hold(r: &mut Run, i: Input, n: u32) {
    for _ in 0..n {
        r.tick(&i);
    }
}

const STAND: Input = Input { walk: 0, jump: false, jump_held: false, attack: false, special: false, dodge: false, down: false, enter: false, hold: false, up: false, tool: false, swap: false, aim: None };
const RUN: Input = Input { walk: 1, ..STAND };
const RISE: Input = Input { jump_held: true, ..STAND };

fn feet(r: &Run) -> f32 {
    r.p.a.y + 14.0
}

fn leap(r: &mut Run, i: Input, n: u32) {
    r.tick(&Input { jump: true, ..i });
    hold(r, i, n);
}

#[test]
fn a_fall_slides_off_the_edge_of_a_ledge() {
    for m in [STONE, BEAM] {
        for over in 1..=2 {
            for side in [-1, 1] {
                // The body is 8 wide, and `over` of that is above the ledge.
                let mut r = alone(250.0, 200.0);
                let x = r.p.a.cell().0;
                fill(&mut r, if side < 0 { x - 30 + over } else { x + 8 - over }, 240, 30, 6, m);
                hold(&mut r, STAND, 90);
                assert!(feet(&r) > 299.0, "{over} of {m} on side {side}: feet at {}", feet(&r));
            }
        }
        // On half a foot one stands, and on a pixel if one is on the way there.
        let mut r = alone(250.0, 200.0);
        fill(&mut r, 250, 240, 30, 6, m);
        hold(&mut r, STAND, 90);
        assert_eq!(feet(&r), 240.0);
        let mut r = alone(250.0, 236.0);
        r.p.a.vx = 60.0;
        fill(&mut r, 254, 240, 60, 6, m);
        hold(&mut r, RUN, 20);
        assert_eq!(feet(&r), 240.0);
    }
}

#[test]
fn slopes_and_stairs_are_not_edges() {
    let mut r = alone(250.0, 200.0);
    for i in 0..60 {
        fill(&mut r, 220 + i, 300 - i, 1, i, STONE);
    }
    let mut last = 0.0;
    hold(&mut r, STAND, 60);
    for _ in 0..30 {
        assert!(r.p.a.ground);
        assert!(last == 0.0 || r.p.a.x == last, "slides down a slope");
        last = r.p.a.x;
        r.tick(&STAND);
    }
}

#[test]
fn a_jump_slides_along_a_curved_roof() {
    // A vault that comes down on the left: straight up, and along it.
    let mut r = alone(250.0, 300.0);
    for x in 200..330 {
        let d = (x - 290) as f32 / 60.0;
        let top = (290.0 - 60.0 * (1.0 - d * d).max(0.0).sqrt()) as i32;
        fill(&mut r, x, top - 12, 1, 12, STONE);
    }
    leap(&mut r, RISE, 0);
    let mut top = 999.0f32;
    for _ in 0..40 {
        r.tick(&RISE);
        top = top.min(r.p.a.y);
    }
    // It is at 250 right above.
    assert!(top < 251.0 && r.p.a.x > 247.0, "up to {top}, at {}", r.p.a.x);
    // And past the corner of a ceiling.
    for over in 1..=3 {
        let mut r = alone(250.0, 300.0);
        let x = r.p.a.cell().0;
        fill(&mut r, x - 40 + over, 270, 40, 6, STONE);
        leap(&mut r, RISE, 14);
        assert!(r.p.a.y < 264.0, "{over} under it: {}", r.p.a.y);
    }
    // More of it than that is a ceiling.
    let mut r = alone(250.0, 300.0);
    fill(&mut r, 210, 270, 41, 6, STONE);
    leap(&mut r, RISE, 14);
    assert!(r.p.a.y >= 276.0);
}

#[test]
fn bumps_of_one_pixel_stop_nobody() {
    let mut r = alone(100.0, 300.0);
    fill(&mut r, 40, 270, 400, 14, STONE);
    for x in (120..400).step_by(9) {
        fill(&mut r, x, 284, 1, 1 + x % 2, STONE);
        fill(&mut r, x + 3, 299, 1, 1, STONE);
    }
    r.p.a.y = 286.0;
    hold(&mut r, RUN, 100);
    assert!(r.p.a.x > 220.0, "at {}", r.p.a.x);
}

#[test]
fn a_stream_of_sand_stops_nobody() {
    for (w, m) in [(1, SAND), (4, GRAVEL), (8, SAND)] {
        let mut r = alone(200.0, 300.0);
        let mut most = 0.0f32;
        let mut t = 0;
        while r.p.a.x < 260.0 && t < 200 {
            fill(&mut r, 230, 200, w, 2, m);
            let y = r.p.a.y;
            r.tick(&RUN);
            most = most.max(y - r.p.a.y);
            t += 1;
        }
        assert!(t < 80, "{w} of {m}: {t} ticks, at {}", r.p.a.x);
        // Straight up in it as well.
        let mut r = alone(230.0, 300.0);
        let mut top = 999.0f32;
        for t in 0..40 {
            fill(&mut r, 230 - w / 2, 200, w, 2, m);
            r.tick(&Input { jump: t == 0, ..RISE });
            top = top.min(r.p.a.y);
        }
        assert!(top < 252.0, "{w} of {m}: up to {top}");
    }
}

#[test]
fn dust_in_water_stops_no_swimmer() {
    let mut r = alone(250.0, 290.0);
    fill(&mut r, 200, 180, 4, 120, BEDROCK);
    fill(&mut r, 300, 180, 4, 120, BEDROCK);
    fill(&mut r, 204, 200, 96, 100, WATER);
    let mut top = 999.0f32;
    for t in 0..240 {
        for x in (210..294).step_by(3) {
            if t % 6 == 0 && r.world.grid.mat(x, 201) == WATER {
                r.world.grid.set(x, 201, cell(SAND, 5));
            }
        }
        r.tick(&Input { jump: t % 12 == 0, ..RISE });
        top = top.min(r.p.a.y);
    }
    assert!(top < 200.0, "up to {top}");
}

#[test]
fn heaps_still_hold_and_stop_people() {
    let mut r = alone(250.0, 230.0);
    fill(&mut r, 200, 250, 4, 50, BEDROCK);
    fill(&mut r, 300, 250, 4, 50, BEDROCK);
    fill(&mut r, 204, 260, 96, 40, SAND);
    hold(&mut r, STAND, 90);
    assert!(r.p.a.ground && feet(&r) < 262.0, "sinks to {}", feet(&r));
    hold(&mut r, RUN, 30);
    assert!(feet(&r) < 263.0);
}

#[test]
fn small_pieces_and_remains_are_in_nobodys_way() {
    for (w, h, m) in [(6, 6, STONE), (12, 10, SLIME), (4, 9, BONE)] {
        let mut r = alone(200.0, 300.0);
        for i in 0..4 {
            block(&mut r.world, 230 + i * 3, 290 - i * 10, w, h, m);
        }
        hold(&mut r, STAND, 60);
        hold(&mut r, RUN, 60);
        assert!(r.p.a.x > 255.0, "{w}x{h} of {m}: at {}", r.p.a.x);
    }
}

#[test]
fn boards_and_thin_pieces_are_platforms() {
    for (w, h, m) in [(40, 14, WOOD), (40, 4, STONE), (30, 20, BEAM)] {
        let mut r = alone(250.0, 230.0);
        for x in [225, 268] {
            fill(&mut r, x, 265 + h, 8, 35 - h, BEDROCK);
        }
        let s = block(&mut r.world, 250, 264 + h / 2, w + 10, h, m);
        hold(&mut r, STAND, 60);
        assert!(r.p.a.ground && r.p.a.on == Some(s as u8), "{m}: stands on it");
        // Down through it, and up again.
        hold(&mut r, Input { down: true, ..STAND }, 40);
        assert!(feet(&r) > 295.0, "{m}: {}", feet(&r));
        leap(&mut r, RISE, 60);
        assert!(feet(&r) < 267.0, "{m}: back up to {}", feet(&r));
        // One that stands in the way doesn't.
        let mut r = alone(200.0, 300.0);
        block(&mut r.world, 230, 300 - w / 2, h, w, m);
        hold(&mut r, RUN, 45);
        assert!(r.p.a.x > 236.0, "{m}: at {}", r.p.a.x);
    }
    // Stone that is thick is as it was, and so are chests.
    let mut r = alone(200.0, 300.0);
    block(&mut r.world, 230, 290, 30, 20, IRON);
    hold(&mut r, RUN, 20);
    assert!(r.p.a.x < 215.0);
}

/// Puts a thing from the dungeon somewhere.
fn thing(r: &mut Run, p: Prop, x: f32, y: f32, v: Vector) -> usize {
    let (w, h, cells) = crate::props::prop_cells(p, 1);
    r.world.add_body(w, h, cells, Place::at(x, y), v, 0.0, Some(p)).unwrap()
}

#[test]
fn what_the_player_bumps_into_does_not_hurt_them() {
    for p in [Prop::Chest, Prop::Crate, Prop::Urn, Prop::Barrel, Prop::Boulder] {
        for off in [-9.0, -4.0, 0.0, 6.0] {
            // Onto it, from high up.
            let mut r = alone(250.0 + off, 60.0);
            thing(&mut r, p, 250.0, 290.0, Vector::ZERO);
            r.p.hp = 60.0;
            hold(&mut r, STAND, 150);
            assert_eq!(r.p.hp, 60.0, "fell on {p:?}, {off} aside");
            // Up into it, where it lies on a shelf with a gap.
            let mut r = alone(250.0 + off, 300.0);
            for x in [236, 256] {
                fill(&mut r, x, 272, 8, 28, BEAM);
            }
            thing(&mut r, p, 250.0, 262.0, Vector::ZERO);
            r.p.hp = 60.0;
            for t in 0..200 {
                r.tick(&Input { jump: t % 40 == 5, walk: t / 25 % 3 - 1, ..RISE });
            }
            assert_eq!(r.p.hp, 60.0, "jumped into {p:?}, {off} aside");
            // Stuck in it, and running about.
            let mut r = alone(250.0 + off, 300.0);
            r.p.hp = 60.0;
            thing(&mut r, p, 250.0, 290.0, Vector::ZERO);
            for t in 0..200 {
                r.tick(&Input { jump: t % 50 == 5, walk: if t / 40 % 2 == 0 { 1 } else { -1 }, ..RISE });
            }
            assert_eq!(r.p.hp, 60.0, "stuck in {p:?}, {off} aside");
        }
    }
}

#[test]
fn what_falls_or_flies_at_the_player_still_hurts() {
    for (x, y, v) in [(250.0, 120.0, Vector::ZERO), (190.0, 270.0, Vector::new(400.0, 0.0))] {
        let mut r = alone(250.0, 300.0);
        r.p.hp = 60.0;
        r.p.safe = 0;
        thing(&mut r, Prop::Boulder, x, y, v);
        hold(&mut r, STAND, 90);
        assert!(r.p.hp < 58.0, "from {x} {y}: {}", r.p.hp);
    }
}

#[test]
fn dungeon_floors_are_come_up_through() {
    for m in [STONE, ROCK, ICE, BRASS, SANDSTONE, BASALT] {
        assert!(is_platform(deck(m)) && undecked(deck(m)) == m && info(deck(m)).hard == info(m).hard);
        let mut r = alone(250.0, 300.0);
        fill(&mut r, 200, 266, 100, 7, deck(m));
        leap(&mut r, RISE, 60);
        assert!(r.p.a.ground && feet(&r) == 266.0, "{m}: {}", feet(&r));
        hold(&mut r, Input { down: true, ..STAND }, 40);
        assert!(feet(&r) > 299.0, "{m}: {}", feet(&r));
    }
}
