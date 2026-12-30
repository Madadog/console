//! Tests of what sticks in things, of what falls upward, and of what bodies do
//! to the water they are in.

use crate::cells::*;
use crate::gen::*;
use crate::rares::{Rare, RARES};
use crate::sim::*;
use crate::tests::*;
use crate::tests_arms::*;
use crate::tests_rooms::snap;
use crate::world::*;
use rapier2d::prelude::Vector;

// ----------------------------------------------------------------------- water

/// A tank full of water up to y = 200, 200 wide.
fn tank() -> World {
    let mut w = arena();
    for y in 140..300 {
        for x in 146..366 {
            let m = if !(156..356).contains(&x) { STONE } else if y >= 200 { WATER } else { EMPTY };
            w.grid.set(x, y, if m == EMPTY { 0 } else { cell(m, 5) });
        }
    }
    w
}

/// How far the highest water is over the surface, drops in the air aside.
fn tower(w: &World) -> i32 {
    let wet = |y: i32| (156..356).any(|x| (0..3).all(|k| w.grid.mat(x, y + k) == WATER));
    200 - (20..300).find(|&y| wet(y)).unwrap_or(300)
}

#[test]
fn bodies_under_water_raise_no_towers() {
    for (vx, vy, spin) in [(260.0, 0.0, 0.0), (0.0, -200.0, 0.0), (60.0, 0.0, 14.0), (-150.0, 150.0, 4.0)] {
        let mut w = tank();
        let s = w.add_body(24, 24, vec![cell(STONE, 5); 576], Place::at(250.0, 262.0), Vector::new(vx, vy), spin, None).unwrap();
        steps(&mut w, 2);
        let (mut most, had) = (0, count(&w.grid, WATER));
        for t in 0..90 {
            if t % 15 == 0 {
                w.shove(s, 250.0, 262.0, vx, vy);
            }
            w.step();
            most = most.max(tower(&w));
        }
        // The body itself takes the room of some three rows.
        assert!(most <= 9, "{vx} {vy} {spin}: {most} high");
        steps(&mut w, 200);
        let left = count(&w.grid, WATER) + w.parts.len();
        assert!((left as i32 - had as i32).abs() < 40, "{had} cells of water, then {left}");
    }
}

#[test]
fn what_falls_into_water_splashes_but_only_a_little() {
    let mut w = tank();
    w.add_body(24, 24, vec![cell(STONE, 5); 576], Place::at(250.0, 120.0), Vector::new(0.0, 200.0), 0.0, None);
    let had = count(&w.grid, WATER);
    let (mut most, mut drops) = (0, 0);
    for _ in 0..150 {
        w.step();
        (most, drops) = (most.max(tower(&w)), drops.max(w.parts.len()));
    }
    assert!(most <= 12 && drops > 0, "{most} high, {drops} drops");
    steps(&mut w, 200);
    let left = count(&w.grid, WATER) + w.parts.len();
    assert!((left as i32 - had as i32).abs() < 40, "{had} cells of water, then {left}");
}

// ------------------------------------------------------------ what sticks there

/// Someone with a clear shot at a crate-sized stone on the floor, 40 to the right.
fn range(class: Class) -> (Run, usize) {
    let mut r = lab(class);
    let (x, y) = r.p.a.mid();
    let s = block(&mut r.world, x as i32 + 48, 288, 24, 24, STONE);
    idle(&mut r, 30);
    assert!(r.world.mass(s) > 4.0 && y > 270.0);
    (r, s)
}

/// Looses one arrow at a place, and waits until it is stuck.
fn shoot(r: &mut Run, x: f32, y: f32) {
    let (px, py) = r.p.a.mid();
    r.loose(ShotKind::Arrow, (y - py).atan2(x - px), 400.0, 150, 1.0);
    idle(r, 25);
    assert_eq!(r.tricks.stuck.len(), 1);
}

#[test]
fn an_arrow_goes_along_with_what_it_is_in() {
    let (mut r, s) = range(Class::Bow);
    let at = r.world.bodies[s].as_ref().unwrap().pose;
    shoot(&mut r, at.x, at.y);
    let off = |r: &Run| {
        let (a, b) = (r.tricks.stuck[0], r.world.bodies[s].as_ref().unwrap());
        let (x, y, _) = r.world.follow(&a.hold, (a.x, a.y, a.a));
        r.world.place(b).local(x, y)
    };
    assert!(matches!(r.tricks.stuck[0].hold, Hold::Body { .. }), "{:?}", r.tricks.stuck);
    let (was, from) = (off(&r), r.tricks.stuck[0].x);
    let m = r.world.mass(s);
    r.world.shove(s, at.x, at.y - 20.0, 160.0 * m, -160.0 * m);
    idle(&mut r, 30);
    let now = off(&r);
    assert!((was.0 - now.0).hypot(was.1 - now.1) < 0.1, "{was:?} {now:?}");
    assert!(r.tricks.stuck[0].x > from + 20.0, "the stone moved, and it with it");
}

#[test]
fn an_arrow_drops_when_what_it_is_in_is_gone() {
    // A body that is taken away, and a wall that is.
    let (mut r, s) = range(Class::Bow);
    let at = r.world.bodies[s].as_ref().unwrap().pose;
    shoot(&mut r, at.x, at.y - 8.0);
    r.world.put_away(s);
    let falls = |r: &mut Run| {
        let y = r.tricks.stuck[0].y;
        r.tricks.stuck[0].t = 0;
        idle(r, 60);
        let a = r.tricks.stuck[0];
        assert!(a.y > y + 4.0 && a.y > 297.0, "{y} {a:?}");
        assert_eq!((a.hold, a.a.sin().abs() < 0.01), (Hold::Wall, true), "it lies on the floor");
    };
    falls(&mut r);
    let mut r = lab(Class::Bow);
    let (x, y) = r.p.a.mid();
    let wall: Vec<(i32, i32)> = (240..300).flat_map(|y| (0..12).map(move |i| (x as i32 + 50 + i, y))).collect();
    wall.iter().for_each(|c| r.world.grid.set(c.0, c.1, cell(STONE, 5)));
    shoot(&mut r, x + 50.0, y - 20.0);
    assert_eq!(r.tricks.stuck[0].hold, Hold::Wall);
    wall.iter().for_each(|c| r.world.grid.set(c.0, c.1, 0));
    falls(&mut r);
}

#[test]
fn an_arrow_stays_in_a_wall_that_comes_down() {
    let mut r = lab(Class::Bow);
    let (x, y) = r.p.a.mid();
    let x = x as i32 + 50;
    // A slab on a thin leg.
    for (cx, cy) in (230..296).flat_map(|y| (0..14).map(move |i| (i, y))) {
        if cy < 286 || cx == 6 {
            r.world.grid.set(x + cx, cy, cell(STONE, 5));
        }
    }
    shoot(&mut r, x as f32, y - 25.0);
    for cy in 286..300 {
        r.world.break_at(x + 6, cy, 4, 0.0, 0.0);
    }
    idle(&mut r, 3);
    assert!(matches!(r.tricks.stuck[0].hold, Hold::Body { .. }), "{:?}", r.tricks.stuck);
}

#[test]
fn a_spear_sticks_at_the_angle_it_flew_at() {
    for up in [0.0, -30.0, -90.0, 5.0] {
        let mut r = lab(Class::Spear);
        let (x, y) = r.p.a.mid();
        for (cx, cy) in (140..300).flat_map(|y| (0..12).map(move |i| (x as i32 + 40 + i, y))) {
            r.world.grid.set(cx, cy, cell(STONE, 5));
        }
        let mut flew = 0.0;
        for t in 0..30 {
            r.tick(&Input { special: t == 1, aim: Some((x + 60.0, y + up)), ..Default::default() });
            if let Some(s) = r.shots.iter().find(|s| s.kind == ShotKind::Lance) {
                flew = s.vy.atan2(s.vx);
            }
        }
        let l = r.tricks.lance.as_ref().expect("it sticks");
        assert!((l.a - flew).abs() < 0.03 && (flew - up.atan2(60.0)).abs() < 0.12, "{up}: {} {flew}", l.a);
        assert_eq!(count(&r.world.grid, GRATE), 0);
        // Once the wall is gone, so is it.
        for (cx, cy) in (140..300).flat_map(|y| (0..12).map(move |i| (x as i32 + 40 + i, y))) {
            r.world.grid.set(cx, cy, 0);
        }
        idle(&mut r, 2);
        assert!(r.tricks.lance.is_none());
    }
    // It sticks in heavy things too, and goes along with them.
    let (mut r, s) = range(Class::Spear);
    let at = r.world.bodies[s].as_ref().unwrap().pose;
    for t in 0..20 {
        r.tick(&Input { special: t == 1, aim: Some((at.x, at.y)), ..Default::default() });
    }
    let l = r.tricks.lance.as_ref().expect("it sticks");
    assert!(matches!(l.hold, Hold::Body { slot, .. } if slot == s));
}

// ---------------------------------------------------------------- upside down

#[test]
fn what_is_upside_down_falls_upward() {
    let style = RARES.iter().position(|r| *r == Rare::Inverted).unwrap() as i32;
    let (mut r, i) = crate::tests_buried::room_from(0, Theme::Rare, style);
    let room = (r.world.floor.rooms[i].x * ROOM_W, r.world.floor.rooms[i].y * ROOM_H);
    let (mx, my) = (room.0 as f32 + 128.0, room.1 as f32 + 100.0);
    r.world.focus(mx, my);
    steps(&mut r.world, 240);
    let of = |w: &World, p: Prop| -> Vec<usize> {
        let here = |b: &Body| b.aloft && b.prop == Some(p) && (b.pose.x - mx).abs() < 128.0 && (b.pose.y - my).abs() < 128.0;
        (0..w.bodies.len()).filter(|&s| w.bodies[s].as_ref().is_some_and(|b| here(b))).collect()
    };
    let (statues, lamps) = (of(&r.world, Prop::Statue), of(&r.world, Prop::Brazier));
    assert_eq!((statues.len(), lamps.len()), (2, 2));
    let y = |w: &World, s: usize| w.bodies[s].as_ref().unwrap().pose.y - room.1 as f32;
    for &s in &statues {
        assert!(y(&r.world, s) < 50.0 && r.world.bodies[s].as_ref().unwrap().pose.cos < -0.95, "on its head up there: {}", y(&r.world, s));
    }
    let floor = FLOOR as f32;
    for &s in &lamps {
        assert!((35.0..60.0).contains(&(floor - y(&r.world, s))), "over the floor: {}", y(&r.world, s));
    }
    // Pulled down, a statue goes back up.
    let m = r.world.mass(statues[0]);
    r.world.shove(statues[0], mx, my, 0.0, 200.0 * m);
    steps(&mut r.world, 12);
    assert!(y(&r.world, statues[0]) > 40.0);
    steps(&mut r.world, 200);
    assert!(y(&r.world, statues[0]) < 50.0);
    // Cut loose, a lamp goes the same way, and what is left of its chain stands.
    let b = r.world.bodies[lamps[0]].as_ref().unwrap().pose;
    let (n, from) = (r.world.chains.len(), y(&r.world, lamps[0]));
    assert!((14..22).any(|d| r.world.cut_at(b.x as i32, b.y as i32 + d)));
    assert_eq!(r.world.chains.len(), n + 1);
    // Before it gets to the ceiling, and breaks there.
    steps(&mut r.world, 24);
    let up = of(&r.world, Prop::Brazier).into_iter().map(|s| y(&r.world, s)).fold(f32::MAX, f32::min);
    assert!(up < from - 25.0, "{from}, then {up}");
    // They are written down the way they are.
    let kept = r.world.put_away(statues[1]).unwrap();
    assert!(kept.aloft);
    let s = r.world.bring_back(kept).unwrap();
    steps(&mut r.world, 60);
    assert!(y(&r.world, s) < 50.0);
}

#[test]
fn chains_that_stand_up_are_climbed_the_right_way() {
    let mut r = lab(Class::Sword);
    let (x, y) = r.p.a.mid();
    r.world.tether(x as i32, 300, 90, Prop::Brazier);
    idle(&mut r, 20);
    let mut top = y;
    for _ in 0..90 {
        r.tick(&Input { up: true, ..Default::default() });
        top = top.min(r.p.a.mid().1);
    }
    assert!(r.p.hang.is_some() && top < y - 20.0, "{y} {top}");
}

/// A picture of the hall that is upside down: `SHEET=folder`.
#[test]
#[ignore]
fn stuck_sheet() {
    let dir = std::env::var("SHEET").unwrap();
    let style = RARES.iter().position(|r| *r == Rare::Inverted).unwrap() as i32;
    let (mut r, i) = crate::tests_buried::room_from(0, Theme::Rare, style);
    let (x, y) = (r.world.floor.rooms[i].x * ROOM_W + 128, r.world.floor.rooms[i].y * ROOM_H + 96);
    r.world.focus(x as f32, y as f32);
    (r.p.a.x, r.p.a.y) = (x as f32, y as f32 + 40.0);
    steps(&mut r.world, 120);
    snap(&r, &format!("{dir}/hall.ppm"), 300, 200);
}
