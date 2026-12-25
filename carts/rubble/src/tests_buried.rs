//! Tests of the buried city: quicksand, tombs and its foes.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::tests::{arena, block, count, steps};
use crate::world::*;

/// An empty hall with a floor at y = 300 from x = 20 to 492, the player in
/// the middle with a lot of health, and nobody else.
fn hall() -> Run {
    let mut r = Run::new(3, Class::Sword);
    r.world = arena();
    r.mobs.clear();
    r.loot.clear();
    r.torches.clear();
    r.sites.clear();
    r.machines.clear();
    r.hunt = Hunt::default();
    r.view = Some((256.0, 256.0));
    r.p.a = Actor::new(256.0, 300.0, 8, 14);
    (r.p.hp, r.p.max_hp, r.p.safe) = (1e6, 1e6, 0);
    r
}

fn fill(w: &mut World, x: i32, y: i32, width: i32, h: i32, m: Mat) {
    for i in 0..width * h {
        w.grid.set(x + i % width, y + i / width, cell(m, 7));
    }
}

/// A pit of `m` from x = 200 to 312, `deep` cells down from y = 300.
fn pit(w: &mut World, deep: i32, m: Mat) {
    fill(w, 180, 300, 152, deep + 8, BEDROCK);
    fill(w, 200, 300, 112, deep, m);
}

fn feet(a: &Actor) -> f32 {
    a.y + a.h as f32
}

// ------------------------------------------------------------------- quicksand

#[test]
fn quicksand_runs_much_slower_than_water() {
    let spread = |m: Mat| {
        let mut w = arena();
        fill(&mut w, 240, 250, 30, 50, m);
        steps(&mut w, 40);
        (20..492).filter(|&x| w.grid.mat(x, 299) == m).count()
    };
    let (water, sand) = (spread(WATER), spread(QUICKSAND));
    assert!(sand < water / 2, "{sand} against {water}");
    assert!(sand > 36, "but it does run: {sand}");
}

#[test]
fn quicksand_comes_to_rest() {
    let mut w = arena();
    fill(&mut w, 240, 250, 30, 40, QUICKSAND);
    steps(&mut w, 2500);
    assert_eq!(count(&w.grid, QUICKSAND), 1200, "none is lost");
    assert_eq!(w.grid.visited, 0);
}

#[test]
fn quicksand_swallows_slowly_and_lets_go_of_whoever_jumps() {
    let mut r = hall();
    pit(&mut r.world, 30, QUICKSAND);
    r.p.a = Actor::new(256.0, 304.0, 8, 14);
    let idle = Input::default();
    (0..40).for_each(|_| r.tick(&idle));
    let sunk = feet(&r.p.a);
    assert!((305.0..312.0).contains(&sunk), "going down, but not fast: {sunk}");
    let x = r.p.a.x;
    (0..30).for_each(|_| r.tick(&Input { walk: 1, ..Default::default() }));
    assert!(r.p.a.x - x < 26.0, "slowed: {}", r.p.a.x - x);
    (0..400).for_each(|_| r.tick(&idle));
    assert!(feet(&r.p.a) > 320.0, "all the way down");
    let out = (0..600).find(|t| {
        r.tick(&Input { walk: 1, jump: t % 12 == 0, jump_held: true, ..Default::default() });
        r.p.a.ground && feet(&r.p.a) <= 301.0
    });
    let out = out.expect("whoever goes on jumping gets out");
    assert!(out > 60, "with some trouble: {out}");
}

#[test]
fn stones_sink_in_quicksand_and_planks_float() {
    let mut w = arena();
    pit(&mut w, 40, QUICKSAND);
    let stone = block(&mut w, 230, 290, 12, 10, STONE);
    let plank = block(&mut w, 280, 290, 16, 5, WOOD);
    steps(&mut w, 60);
    let soon = w.bodies[stone].as_ref().unwrap().pose.y;
    assert!(soon < 322.0, "slowly: {soon}");
    steps(&mut w, 600);
    let y = |w: &World, s: usize| w.bodies[s].as_ref().unwrap().pose.y;
    assert!(y(&w, stone) > 325.0, "{}", y(&w, stone));
    assert!(y(&w, plank) < 303.0, "{}", y(&w, plank));
}

#[test]
fn water_washes_quicksand_out_to_sand() {
    let mut w = arena();
    pit(&mut w, 20, QUICKSAND);
    fill(&mut w, 200, 285, 112, 10, WATER);
    steps(&mut w, 1500);
    let (sand, quick) = (count(&w.grid, SAND), count(&w.grid, QUICKSAND));
    assert_eq!(sand + quick, 112 * 20, "none is lost");
    assert!(sand > 700, "{sand}");
}

#[test]
fn foes_keep_out_of_quicksand_but_get_out_of_it() {
    let mut r = hall();
    pit(&mut r.world, 30, QUICKSAND);
    r.p.a = Actor::new(420.0, 300.0, 8, 14);
    let mut m = Mob::new(Foe::Skeleton, None, 1, 120.0, 300.0);
    m.awake = true;
    r.mobs.push(m);
    for _ in 0..500 {
        r.tick(&Input::default());
        r.p.hp = 1e6;
        assert!(r.mobs[0].a.mire < 20, "it walked in");
    }
    r.mobs[0].a = Actor::new(256.0, 322.0, 8, 14);
    let out = (0..1500).find(|_| {
        r.tick(&Input::default());
        r.mobs[0].a.ground && feet(&r.mobs[0].a) <= 301.0
    });
    assert!(out.is_some(), "it never got out: {:?}", r.mobs[0].a);
}

#[test]
fn sandstone_comes_down_as_sand() {
    let mut w = arena();
    fill(&mut w, 200, 200, 60, 20, SANDSTONE);
    let n = w.shatter(230.0, 210.0, 12.0, 3, 0.0, 0.0);
    assert!(n > 200, "{n}");
    steps(&mut w, 300);
    let sand = count(&w.grid, SAND) as u32;
    assert!(sand * 3 > n, "{sand} of {n}");
}
