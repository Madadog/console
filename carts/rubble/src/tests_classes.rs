//! Tests of the flail and the mason.

use crate::cells::*;
use crate::gen::*;
use crate::flail::Way;
use crate::sim::*;
use crate::specials::TIERS;
use crate::tests::*;
use crate::tests_arms::*;

/// Where the player aims, `(dx, dy)` from themselves.
fn at(r: &Run, dx: f32, dy: f32) -> Option<(f32, f32)> {
    let (x, y) = r.p.a.mid();
    Some((x + dx, y + dy))
}

/// A wall of a material, solid from `x0` to `x1` and `y0` to `y1`.
fn fill(r: &mut Run, (x0, x1): (i32, i32), (y0, y1): (i32, i32), m: Mat) {
    for y in y0..y1 {
        for x in x0..x1 {
            r.world.grid.set(x, y, cell(m, 5));
        }
    }
}

/// Spins the ball for `t` ticks, lets it go at `(dx, dy)`, and looks on for as
/// long as `see` says so, 200 ticks at most. Returns the ticks since.
fn throw(r: &mut Run, t: i32, (dx, dy): (f32, f32), mut see: impl FnMut(&mut Run) -> bool) -> i32 {
    for _ in 0..t {
        let aim = at(r, dx, dy);
        r.tick(&Input { attack: true, aim, ..Default::default() });
    }
    for n in 0..200 {
        let aim = at(r, dx, dy);
        r.tick(&Input { aim, ..Default::default() });
        if !see(r) {
            return n;
        }
    }
    200
}

// ------------------------------------------------------------------- the flail

#[test]
fn a_ball_gathers_speed_flies_and_comes_back() {
    let mut r = lab(Class::Flail);
    let mut speeds = Vec::new();
    for _ in 0..60 {
        let aim = at(&r, 80.0, 0.0);
        r.tick(&Input { attack: true, aim, ..Default::default() });
        assert_eq!(r.tricks.ball.way, Way::Spin);
        speeds.push(r.tricks.ball.speed());
    }
    let mean = |s: &[f32]| s.iter().sum::<f32>() / s.len() as f32;
    assert!(mean(&speeds[45..]) > mean(&speeds[..15]) * 1.7, "{speeds:?}");
    let (mut far, x) = (0.0f32, r.p.a.mid().0);
    let n = throw(&mut r, 0, (80.0, 0.0), |r| {
        far = far.max(r.tricks.ball.x - x);
        r.tricks.ball.way != Way::Rest
    });
    assert!((56.0..70.0).contains(&far), "to the end of its chain: {far}");
    assert!((12..45).contains(&n), "and home again, in {n}");
    // Let go sooner, it goes less far, and a tap is but a swing.
    let mut short = 0.0f32;
    throw(&mut r, 14, (80.0, 0.0), |r| {
        short = short.max(r.tricks.ball.x - x);
        r.tricks.ball.way != Way::Rest
    });
    assert!(short > 30.0 && short < far - 6.0, "{short}");
    throw(&mut r, 3, (80.0, 0.0), |r| {
        assert!(r.tricks.ball.way != Way::Fly);
        r.tricks.ball.way != Way::Rest
    });
}

#[test]
fn a_ball_hurts_by_how_fast_it_goes() {
    let hit = |spun: i32| {
        let mut r = lab(Class::Flail);
        let i = dummy(&mut r, 40.0, 5000.0);
        r.mobs[i].stun = 400;
        throw(&mut r, spun, (40.0, 0.0), |r| r.tricks.ball.way != Way::Rest);
        5000.0 - r.mobs[0].hp
    };
    let (slow, fast) = (hit(14), hit(55));
    assert!(slow > 4.0 && fast > slow * 2.5, "{slow} {fast}");
    // A tap is for who is close.
    let mut r = lab(Class::Flail);
    dummy(&mut r, 16.0, 5000.0);
    throw(&mut r, 3, (40.0, 0.0), |r| r.tricks.ball.way != Way::Rest);
    assert!(r.mobs[0].hp < 5000.0 - 8.0, "{}", r.mobs[0].hp);
}

#[test]
fn a_ball_breaks_stone_at_full_spin_only() {
    let broken = |spun: i32, m: Mat| {
        let mut r = lab(Class::Flail);
        fill(&mut r, (290, 330), (230, 300), m);
        let n = count(&r.world.grid, m);
        throw(&mut r, spun, (80.0, 0.0), |r| r.tricks.ball.way != Way::Rest);
        assert_eq!(r.tricks.ball.way, Way::Rest);
        n - count(&r.world.grid, m)
    };
    assert_eq!(broken(12, STONE), 0);
    let (full, wood) = (broken(55, STONE), broken(55, WOOD));
    assert!(full > 60 && wood > full, "{full} {wood}");
    assert_eq!(broken(55, BEDROCK), 0);
    // A thin wall it goes right through, and a crate is in splinters.
    let mut r = lab(Class::Flail);
    fill(&mut r, (285, 290), (230, 300), WOOD);
    block(&mut r.world, 300, 291, 14, 14, WOOD);
    let mut far = 0.0f32;
    throw(&mut r, 55, (80.0, 0.0), |r| {
        far = far.max(r.tricks.ball.x);
        r.tricks.ball.way != Way::Rest
    });
    assert!(far > 300.0, "{far}");
}

#[test]
fn a_ball_is_never_stuck_nor_lost() {
    // Thrown all ways out of a narrow hole in the rock, and out of the water.
    for (k, m) in [(0, STONE), (1, WOOD), (2, BEDROCK)] {
        for a in 0..12 {
            let mut r = lab(Class::Flail);
            fill(&mut r, (200, 246), (150, 300), m);
            fill(&mut r, (268, 340), (150, 300), m);
            fill(&mut r, (290, 330), (284, 300), 0);
            fill(&mut r, (246, 268), (150, 250), m);
            let (s, c) = (a as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            let n = throw(&mut r, 30 + 10 * k, (c * 90.0, s * 90.0), |r| {
                let b = &r.tricks.ball;
                assert!(b.x.is_finite() && (b.x - r.p.a.mid().0).hypot(b.y - r.p.a.mid().1) < 110.0);
                b.way != Way::Rest
            });
            assert!(n < 90, "{n} ticks to get home from {a} in {k}");
        }
    }
}

#[test]
fn a_chain_goes_round_corners() {
    let mut r = lab(Class::Flail);
    fill(&mut r, (200, 300), (260, 270), BEDROCK);
    let up = |r: &mut Run, y: f32| (r.p.a.x, r.p.a.y, r.p.a.vy) = (304.0, y, 0.0);
    // Held where it is while its owner goes down over the edge.
    for t in 0..14 {
        up(&mut r, 240.0 + 3.0 * t as f32);
        let b = &mut r.tricks.ball;
        (b.way, b.t, b.x, b.y, b.vx, b.vy) = (Way::Home, 0, 270.0, 250.0, 0.0, 0.0);
        r.swing_ball();
    }
    let b = &r.tricks.ball;
    assert!(!b.bends.is_empty());
    let way: Vec<_> = [(b.x, b.y)].into_iter().chain(b.bends.iter().copied()).chain([r.p.a.mid()]).collect();
    assert!(way.windows(2).all(|w| r.clear_line(w[0].0, w[0].1, w[1].0, w[1].1)), "{way:?}");
    for _ in 0..60 {
        up(&mut r, 280.0);
        r.swing_ball();
        let b = &r.tricks.ball;
        assert!(r.world.grid.mat(b.x as i32, b.y as i32) != BEDROCK, "through the ledge at {} {}", b.x, b.y);
        if b.way == Way::Rest {
            return;
        }
    }
    panic!("not home");
}

#[test]
fn a_ball_does_not_outlast_a_floor_or_its_owner() {
    let mut r = lab(Class::Flail);
    throw(&mut r, 50, (90.0, 0.0), |r| r.tricks.ball.way != Way::Fly);
    r.arrive();
    r.tick(&Input::default());
    let (b, m) = (&r.tricks.ball, r.p.a.mid());
    assert!(b.way == Way::Rest && (b.x - m.0).hypot(b.y - m.1) < 24.0);

    let mut r = lab(Class::Flail);
    throw(&mut r, 50, (90.0, 0.0), |r| r.tricks.ball.way != Way::Fly);
    let bodies = r.world.stats().0;
    r.p.hp = 0.0;
    idle(&mut r, 5);
    assert_eq!(r.state, State::Dead);
    assert_eq!(r.tricks.ball.way, Way::Rest);
    assert!(r.world.stats().0 > bodies, "it lies there as a thing");
}

#[test]
fn a_whirling_ball_grazes_and_keeps_shots_off() {
    let mut r = lab(Class::Flail);
    dummy(&mut r, 18.0, 5000.0);
    for _ in 0..90 {
        r.mobs[0].a.x = r.p.a.x + 16.0;
        r.mobs[0].stun = 2;
        let aim = at(&r, 80.0, 0.0);
        r.tick(&Input { attack: true, aim, ..Default::default() });
    }
    let dealt = 5000.0 - r.mobs[0].hp;
    assert!((8.0..60.0).contains(&dealt), "{dealt}");
    // A dodge ends it at once, and the ball is in hand.
    let aim = at(&r, 80.0, 0.0);
    r.freeze = 0;
    r.tick(&Input { attack: true, dodge: true, aim, ..Default::default() });
    idle(&mut r, 2);
    assert_eq!(r.tricks.ball.way, Way::Rest);
}

/// Hauls at `(dx, dy)` and waits until the ball is back.
fn haul(r: &mut Run, dx: f32, dy: f32) {
    r.p.level = TIERS[1];
    let aim = at(r, dx, dy);
    r.tick(&Input { aim, ..Default::default() });
    r.tick(&Input { special: true, aim, ..Default::default() });
    assert_eq!(r.tricks.ball.way, Way::Hook);
    for _ in 0..150 {
        r.tick(&Input { aim, ..Default::default() });
        if r.tricks.ball.way == Way::Rest {
            return;
        }
    }
    panic!("not back");
}

#[test]
fn a_haul_brings_light_things_in() {
    let mut r = lab(Class::Flail);
    dummy(&mut r, 80.0, 500.0);
    haul(&mut r, 80.0, 0.0);
    let d = r.mobs[0].a.mid().0 - r.p.a.mid().0;
    assert!(d.abs() < 40.0 && r.mobs[0].hp < 500.0, "{d}");
    assert!((r.p.a.mid().0 - 256.0).abs() < 6.0);

    let mut r = lab(Class::Flail);
    let b = block(&mut r.world, 330, 290, 12, 12, WOOD);
    idle(&mut r, 30);
    haul(&mut r, 74.0, 4.0);
    let x = r.world.bodies[b].as_ref().map(|b| b.pose.x).unwrap();
    assert!(x < 300.0, "{x}");
}

#[test]
fn a_haul_takes_the_player_to_what_is_heavy() {
    let mut r = lab(Class::Flail);
    let i = dummy(&mut r, 90.0, 900.0);
    r.mobs[i].kind = Foe::Brute;
    let x = r.p.a.x;
    haul(&mut r, 90.0, 0.0);
    assert!(r.p.a.x > x + 45.0, "{}", r.p.a.x - x);
    // Up to a ledge of bedrock.
    let mut r = lab(Class::Flail);
    fill(&mut r, (300, 400), (230, 240), BEDROCK);
    r.p.level = TIERS[1];
    let (aim, mut top) = (at(&r, 50.0, -60.0), 300.0f32);
    r.tick(&Input { aim, ..Default::default() });
    r.tick(&Input { special: true, aim, ..Default::default() });
    for _ in 0..60 {
        r.tick(&Input { aim, ..Default::default() });
        top = top.min(r.p.a.y);
    }
    assert!(top < 256.0, "{top}");
}

#[test]
fn a_haul_pulls_a_chunk_out_of_a_weak_wall() {
    let mut r = lab(Class::Flail);
    fill(&mut r, (320, 380), (230, 300), WOOD);
    let bodies = r.world.stats().0;
    haul(&mut r, 90.0, 0.0);
    assert!(60 * 70 - count(&r.world.grid, WOOD) >= 60);
    assert!(r.world.stats().0 > bodies);
    assert!((r.p.a.mid().0 - 256.0).abs() < 12.0, "the player stays");
}

// ------------------------------------------------------------------- the mason

/// Has the mason throw one block at `(dx, dy)`, and returns what it was of.
fn hurl(r: &mut Run, dx: f32, dy: f32, n: i32) -> Vec<u16> {
    let mut held = Vec::new();
    for t in 0..n {
        let aim = at(r, dx, dy);
        r.tick(&Input { attack: t < 3, aim, ..Default::default() });
        if let Some(b) = &r.tricks.yard.block {
            held = b.cells.clone();
        }
    }
    held
}

fn of(cells: &[u16], m: Mat) -> usize {
    cells.iter().filter(|c| **c >> 8 == m as u16).count()
}

#[test]
fn a_block_is_made_of_the_wall_and_leaves_a_hole() {
    for m in [STONE, WOOD, ICE, SANDSTONE, ORE, GLASS] {
        let mut r = lab(Class::Mason);
        fill(&mut r, (280, 340), (200, 300), m);
        let b = hurl(&mut r, 60.0, -10.0, 8);
        let gone = 60 * 100 - count(&r.world.grid, m);
        assert!(of(&b, m) >= 60 && gone == of(&b, m), "{}: {} {gone}", info(m).name, of(&b, m));
    }
    // From the ground when nothing is in reach, and loose stuff is pressed.
    let mut r = lab(Class::Mason);
    fill(&mut r, (20, 492), (300, 340), BRICK);
    let b = hurl(&mut r, 90.0, -10.0, 8);
    assert!(of(&b, BRICK) >= 80 && count(&r.world.grid, BRICK) < 472 * 40);
    let mut r = lab(Class::Mason);
    fill(&mut r, (262, 290), (290, 300), SAND);
    idle(&mut r, 40);
    let b = hurl(&mut r, 90.0, -10.0, 8);
    assert!(of(&b, SANDSTONE) >= 60, "{}", of(&b, SANDSTONE));
    // A crate is a block already.
    let mut r = lab(Class::Mason);
    let c = block(&mut r.world, 280, 292, 14, 14, WOOD);
    idle(&mut r, 20);
    let b = hurl(&mut r, 60.0, 0.0, 8);
    assert!(of(&b, WOOD) > 150 && r.world.bodies[c].is_none());
}

#[test]
fn nobody_digs_through_bedrock_or_falls_down_their_own_hole() {
    let mut r = lab(Class::Mason);
    let n = count(&r.world.grid, BEDROCK);
    for t in 0..600 {
        let aim = at(&r, 60.0, if t % 120 < 60 { 60.0 } else { 0.0 });
        r.tick(&Input { attack: true, aim, ..Default::default() });
    }
    assert_eq!(count(&r.world.grid, BEDROCK), n);
    // Thirty seconds on one spot of a thin floor over nothing.
    let mut r = lab(Class::Mason);
    fill(&mut r, (150, 360), (200, 222), ROCK);
    r.p.a = Actor::new(256.0, 200.0, 8, 14);
    for t in 0..1800 {
        let aim = at(&r, if t % 200 < 100 { 90.0 } else { -90.0 }, 40.0);
        r.tick(&Input { attack: true, aim, ..Default::default() });
        assert!(r.p.a.y < 216.0, "fell through");
    }
    for x in 150..360 {
        assert!((200..222).any(|y| r.world.grid.mat(x, y) == ROCK), "a hole at {x}");
    }
}

#[test]
fn harder_stuff_hits_harder() {
    let hit = |m: Mat| {
        let mut r = lab(Class::Mason);
        r.p.boons = vec![Boon::Breaker];
        fill(&mut r, (20, 492), (300, 340), m);
        let i = dummy(&mut r, 70.0, 5000.0);
        (r.mobs[i].stun, r.mobs[i].kind) = (400, Foe::Brute);
        let mut sum = 0.0;
        for _ in 0..4 {
            r.mobs[0].a.x = r.p.a.x + 66.0;
            let aim = Some(r.mobs[0].a.mid());
            for t in 0..50 {
                r.tick(&Input { attack: t < 3, aim, ..Default::default() });
            }
        }
        sum += 5000.0 - r.mobs[0].hp;
        sum / 4.0
    };
    let (iron, stone, wood, clay) = (hit(IRON), hit(STONE), hit(WOOD), hit(CLAY));
    assert!(iron > stone && stone > wood * 1.15 && wood > clay && clay > 5.0, "iron {iron}, stone {stone}, wood {wood}, clay {clay}");
}

#[test]
fn a_block_does_what_its_stuff_does() {
    let run = |m: Mat, see: &mut dyn FnMut(&Run)| {
        let mut r = lab(Class::Mason);
        fill(&mut r, (20, 492), (300, 330), m);
        let i = dummy(&mut r, 60.0, 5000.0);
        (r.mobs[i].stun, r.mobs[i].kind) = (400, Foe::Brute);
        for t in 0..60 {
            let aim = Some(r.mobs[0].a.mid());
            r.tick(&Input { attack: t < 3, aim, ..Default::default() });
            see(&r);
        }
    };
    let mut cold = 0;
    run(ICE, &mut |r| cold = cold.max(r.mobs[0].status.chill + r.mobs[0].status.frozen));
    assert!(cold > 20);
    let mut cut = 0;
    run(GLASS, &mut |r| cut = cut.max(r.mobs[0].status.bleed));
    assert!(cut > 20);
    let mut gold = 0;
    run(ORE, &mut |r| gold = gold.max(count(&r.world.grid, COIN) + r.world.parts.iter().filter(|p| p.c >> 8 == COIN as u16).count() + r.p.gold as usize));
    assert!(gold > 5, "{gold}");
    let mut fire = 0;
    run(KEG, &mut |r| fire = fire.max(count(&r.world.grid, FIRE)));
    assert!(fire > 20, "{fire}");
}

#[test]
fn a_trowel_makes_room_up_close() {
    let mut r = lab(Class::Mason);
    dummy(&mut r, 12.0, 500.0);
    r.mobs[0].stun = 60;
    let bricks = count(&r.world.grid, BEDROCK);
    for t in 0..22 {
        let aim = at(&r, 40.0, 0.0);
        r.tick(&Input { attack: t < 3, aim, ..Default::default() });
    }
    let m = &r.mobs[0];
    assert!(m.hp < 495.0 && m.a.mid().0 - r.p.a.mid().0 > 24.0, "{} {}", m.hp, m.a.mid().0 - r.p.a.mid().0);
    assert_eq!(count(&r.world.grid, BEDROCK), bricks);
}

/// Raises a wall `dx` to the side, and gives it time to come up.
fn wall(r: &mut Run, dx: f32, dy: f32, n: i32) {
    r.p.special_wait = 0;
    let aim = at(r, dx, dy);
    r.tick(&Input { aim, ..Default::default() });
    r.tick(&Input { special: true, aim, ..Default::default() });
    for _ in 0..n {
        r.tick(&Input { aim, ..Default::default() });
    }
}

#[test]
fn a_wall_comes_up_and_throws_whoever_stands_there() {
    let mut r = lab(Class::Mason);
    dummy(&mut r, 60.0, 500.0);
    let mut top = 300.0f32;
    let aim = at(&r, 60.0, 0.0);
    r.tick(&Input { special: true, aim, ..Default::default() });
    for _ in 0..40 {
        r.tick(&Input { aim, ..Default::default() });
        top = top.min(r.mobs[0].a.y);
    }
    assert!(count(&r.world.grid, STONE) >= 330, "{}", count(&r.world.grid, STONE));
    assert!(top < 250.0 && r.mobs[0].hp < 500.0, "{top}");
    // One underfoot lifts the player, who comes to no harm.
    let mut r = lab(Class::Mason);
    let hp = r.p.hp;
    wall(&mut r, 0.0, 10.0, 90);
    assert!(r.p.a.y < 256.0 && r.p.hp == hp, "{}", r.p.a.y);
    // Of what the ground is made of.
    let mut r = lab(Class::Mason);
    fill(&mut r, (20, 492), (300, 340), SANDSTONE);
    wall(&mut r, 50.0, 0.0, 30);
    assert_eq!(count(&r.world.grid, SANDSTONE), 472 * 40 + 340);
}

#[test]
fn a_wall_stops_shots() {
    let hurt = |walled: bool| {
        let mut r = lab(Class::Mason);
        if walled {
            wall(&mut r, 40.0, 0.0, 30);
        }
        let (x, y) = r.p.a.mid();
        r.shots.push(Shot { kind: ShotKind::Dart, x: x + 100.0, y, vx: -240.0, vy: 0.0, life: 90, id: 0, foe: true, dmg: 10.0, by: 0 });
        let hp = r.p.hp;
        idle(&mut r, 60);
        hp - r.p.hp
    };
    assert!(hurt(false) > 0.0);
    assert_eq!(hurt(true), 0.0);
}

#[test]
fn walls_never_shut_anyone_in() {
    // A corridor with doors as high as doors are: there is always a way over.
    for (k, level) in TIERS.into_iter().enumerate() {
        let mut r = lab(Class::Mason);
        r.p.level = level;
        fill(&mut r, (20, 492), (180, 260), BEDROCK);
        for dx in [30.0, -30.0, 40.0, -44.0, 24.0, 0.0] {
            wall(&mut r, dx, 0.0, 60);
            assert!(r.tricks.yard.walls.len() <= [1, 2, 3, 3][k]);
        }
        for x in 200..320 {
            let free = (260..300).filter(|&y| r.world.grid.kind(x, y) != Kind::Solid).count();
            assert!(free >= 24, "{free} left at {x}");
        }
    }
    // Out of a doorway with walls right in front of it, on either side.
    for dx in [0.0, 14.0, 20.0, 30.0] {
        for side in [1.0, -1.0] {
            let mut r = lab(Class::Mason);
            r.p.level = TIERS[1];
            fill(&mut r, (246, 266), (20, 260), BEDROCK);
            wall(&mut r, dx * side, 0.0, 40);
            wall(&mut r, (dx + 12.0) * side, 0.0, 40);
            let x = r.p.a.x;
            for t in 0..260 {
                r.tick(&Input { walk: side as i32, jump: t % 40 == 1, jump_held: true, ..Default::default() });
            }
            assert!((r.p.a.x - x) * side > 60.0, "{dx} {side}: {}", r.p.a.x - x);
        }
    }
    // And in the open they can be jumped.
    let mut r = lab(Class::Mason);
    r.p.level = TIERS[1];
    wall(&mut r, 30.0, 0.0, 40);
    wall(&mut r, -30.0, 0.0, 40);
    let x = r.p.a.x;
    for t in 0..200 {
        r.tick(&Input { walk: 1, jump: t % 50 == 1, jump_held: true, ..Default::default() });
    }
    assert!(r.p.a.x > x + 60.0, "{}", r.p.a.x - x);
}

#[test]
fn only_a_few_walls_stand() {
    for (level, many) in TIERS.into_iter().zip([1, 2, 3, 3]) {
        let mut r = lab(Class::Mason);
        r.p.level = level;
        for i in 0..5 {
            wall(&mut r, -80.0 + 40.0 * i as f32, 0.0, 40);
        }
        assert_eq!(r.tricks.yard.walls.len(), many);
        // At its best an old one bursts, and may take a bite out of the next.
        let (n, all) = (count(&r.world.grid, STONE), 340 * many);
        assert!((all * 3 / 4..=all + 10).contains(&n), "{n} of {all}");
    }
    // Torn up again for something to throw.
    let mut r = lab(Class::Mason);
    wall(&mut r, 34.0, 0.0, 40);
    let b = hurl(&mut r, 34.0, -4.0, 8);
    assert!(of(&b, STONE) > 60);
}

// ------------------------------------------------------------------------ both

#[test]
fn nothing_piles_up_over_a_long_fight() {
    for class in [Class::Flail, Class::Mason] {
        for m in [ROCK, WOOD] {
            let mut r = lab(class);
            r.p.mods = vec![Mod::Forked, Mod::Forked, Mod::Quick];
            fill(&mut r, (20, 492), (300, 340), m);
            fill(&mut r, (350, 390), (200, 300), m);
            let mut most = 0;
            for t in 0..2400 {
                if r.mobs.len() < 2 {
                    dummy(&mut r, 60.0, 60.0);
                }
                (r.p.hp, r.p.safe) = (r.p.max_hp, 5);
                let aim = Some(r.mobs[0].a.mid());
                r.tick(&Input { attack: t % 60 < 50, special: t % 97 == 0, aim, walk: if t % 300 < 20 { 1 } else if t % 300 < 40 { -1 } else { 0 }, ..Default::default() });
                // The dead have a limit of their own.
                most = most.max(r.world.stats().0 - r.world.dolls().1);
            }
            assert!(most < 40, "{class:?}: {most} bodies");
            assert!(r.tricks.yard.flying.len() < 12 && r.kills > 3, "{class:?} {} kills", r.kills);
        }
    }
}

#[test]
fn every_mod_makes_a_difference_to_both() {
    for class in [Class::Flail, Class::Mason] {
        // What some throws and close blows come to, at foes of all strengths.
        let run = |m: Option<Mod>| {
            let mut r = lab(class);
            r.p.mods = m.map_or(Vec::new(), |m| vec![m; 3]);
            r.p.hp = r.p.max_hp * 0.4;
            fill(&mut r, (20, 492), (300, 340), ROCK);
            fill(&mut r, (322, 340), (200, 300), ROCK);
            for x in 262..322 {
                r.world.grid.set(x, 299, cell(COIN, 5));
            }
            let mut sum = Vec::new();
            for (dx, spun, hp) in [(46.0, 52, 60.0), (14.0, 3, 19.0), (46.0, 52, 40.0), (14.0, 3, 8.0), (46.0, 52, 20.0)] {
                r.mobs.clear();
                dummy(&mut r, dx, hp);
                dummy(&mut r, dx + 14.0, 60.0);
                // Skeletons neither bleed nor sicken.
                r.mobs.iter_mut().for_each(|m| (m.kind, m.max_hp) = (Foe::Shaman, 100.0));
                for t in 0..100 {
                    r.p.safe = 5;
                    r.mobs.iter_mut().for_each(|m| m.stun = 3);
                    let aim = at(&r, dx, 0.0);
                    r.tick(&Input { attack: t < spun, aim, ..Default::default() });
                    let s: i32 = r.mobs.iter().map(|m| m.status.burn + m.status.chill + m.status.poison + m.status.shock + m.status.bleed).sum();
                    sum.push((s, r.mobs.iter().map(|m| m.hp).sum::<f32>()));
                }
            }
            (sum, r.p.gold, r.p.hp, count(&r.world.grid, ROCK), r.kills)
        };
        let plain = run(None);
        assert!(plain == run(None), "the same every time");
        for m in MODS {
            assert!(run(Some(m)) != plain, "{m:?} does nothing for the {class:?}");
        }
    }
}

#[test]
fn mods_add_damage_to_both() {
    for class in [Class::Flail, Class::Mason] {
        for m in [Mod::Flaming, Mod::Venom, Mod::Serrated, Mod::Blasting, Mod::Heavy, Mod::Quick, Mod::Echo, Mod::Caustic, Mod::Forked, Mod::Keen] {
            let (one, three) = (gain(class, &[m], false), gain(class, &[m; 3], false));
            // Bigger blasts throw them out of the way of the next blow.
            let more = if m == Mod::Blasting { 0.98 } else { 1.02 };
            assert!(one > 1.02 && three > one * more && three < 3.2, "{class:?} {m:?}: {one} {three}");
        }
        assert!(gain(class, &[Mod::Berserk], true) > 1.2);
    }
}

#[test]
fn both_get_on_with_water_and_jumps() {
    for class in [Class::Flail, Class::Mason] {
        let mut r = lab(class);
        r.splash(300.0, 260.0, WATER, 3000, 60);
        for t in 0..600 {
            r.p.hp = r.p.max_hp;
            let aim = at(&r, 60.0, (t % 80) as f32 - 40.0);
            r.tick(&Input { attack: t % 70 < 55, special: t % 90 == 0, dodge: t % 130 == 40, jump: t % 50 == 0, jump_held: true, aim, ..Default::default() });
            assert!(r.p.a.x.is_finite() && r.tricks.ball.x.is_finite());
        }
    }
}

#[test]
fn both_fight_hanging_from_a_chain() {
    for class in [Class::Flail, Class::Mason] {
        let mut r = lab(class);
        r.world.hang(256, 20, 250, Load::Bare);
        r.tick(&Input { up: true, jump: true, jump_held: true, ..Default::default() });
        for _ in 0..110 {
            r.tick(&Input { up: true, jump_held: true, ..Default::default() });
        }
        assert!(r.p.hang.is_some() && r.p.a.y < 230.0);
        dummy(&mut r, 30.0, 5000.0);
        r.mobs[0].kind = Foe::Brute;
        for t in 0..240 {
            r.mobs[0].stun = 5;
            let aim = Some(r.mobs[0].a.mid());
            r.tick(&Input { attack: t % 75 < 52, aim, ..Default::default() });
        }
        assert!(r.p.hang.is_some(), "{class:?} lost hold");
        assert!(r.mobs[0].hp < 5000.0 || class == Class::Flail);
        // Straight up along the chain: it holds.
        for t in 0..150 {
            let aim = at(&r, 0.0, -80.0);
            r.tick(&Input { attack: t % 75 < 52, aim, ..Default::default() });
        }
        assert!(r.p.hang.is_some(), "{class:?} cut their own chain");
    }
}
