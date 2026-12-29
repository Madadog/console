//! Tests of the clockworks: belts, machines, copper and its foes.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::tests::on_floor;
use crate::tests::{arena, block, count, steps};
use crate::world::{Place, World};

fn fill(g: &mut Grid, x: i32, y: i32, w: i32, h: i32, m: Mat) {
    for i in 0..w * h {
        g.set(x + i % w, y + i / w, cell(m, 7));
    }
}

/// An empty hall with a floor at y = 300 from x = 20 to 492, the player at
/// `x` with a lot of health, and nobody else.
fn hall(x: f32) -> Run {
    let mut r = on_floor(3, Class::Sword);
    r.world = arena();
    r.mobs.clear();
    r.loot.clear();
    r.torches.clear();
    r.sites.clear();
    r.machines.clear();
    r.hunt = Hunt::default();
    r.view = Some((256.0, 256.0));
    r.p.a = Actor::new(x, 300.0, 8, 14);
    (r.p.hp, r.p.max_hp, r.p.safe) = (1e6, 1e6, 0);
    r
}

fn put(r: &mut Run, kind: Foe, x: f32, y: f32) -> usize {
    let mut m = Mob::new(kind, None, r.depth, x, y);
    m.awake = true;
    r.mobs.push(m);
    r.mobs.len() - 1
}

fn idle(r: &mut Run, n: u32) {
    (0..n).for_each(|_| r.tick(&Input::default()));
}

/// Runs until `done`, at most `n` ticks. Returns how long it took.
fn until(r: &mut Run, n: u32, mut done: impl FnMut(&Run) -> bool) -> Option<u32> {
    (0..n).find(|_| {
        r.tick(&Input::default());
        done(r)
    })
}

// ----------------------------------------------------------------------- belts

/// Where the cells of a material are, on average, and how many.
fn middle(g: &Grid, m: Mat) -> (f32, f32, usize) {
    let all: Vec<(i32, i32)> = (0..N * N).map(|i| (g.x0 + i % N, g.y0 + i / N)).filter(|c| g.mat(c.0, c.1) == m).collect();
    let n = all.len().max(1) as f32;
    (all.iter().map(|c| c.0 as f32).sum::<f32>() / n, all.iter().map(|c| c.1 as f32).sum::<f32>() / n, all.len())
}

#[test]
fn belts_carry_a_heap_of_sand_as_a_whole() {
    for (m, way) in [(BELT_R, 1.0), (BELT_L, -1.0)] {
        let mut w = arena();
        fill(&mut w.grid, 100, 280, 300, 4, m);
        for y in 0..10 {
            fill(&mut w.grid, 240 + y, 279 - y, 21 - 2 * y, 1, SAND);
        }
        steps(&mut w, 10);
        let (x0, y0, n) = middle(&w.grid, SAND);
        steps(&mut w, 120);
        let (x1, y1, all) = middle(&w.grid, SAND);
        assert_eq!(n, all, "none is lost");
        assert!(((x1 - x0) * way - 60.0).abs() < 8.0, "it went from {x0} to {x1}");
        assert!((y1 - y0).abs() < 1.5, "and kept its shape: {y0}, then {y1}");
        // Over the edge, and there it stays.
        steps(&mut w, 900);
        assert_eq!(count(&w.grid, SAND), n);
        assert!(middle(&w.grid, SAND).1 > 290.0);
        assert_eq!(w.grid.visited, 0, "a belt that carries nothing costs nothing");
    }
}

#[test]
fn a_heap_at_the_end_of_a_belt_comes_to_rest() {
    let mut w = arena();
    fill(&mut w.grid, 100, 280, 200, 4, BELT_R);
    fill(&mut w.grid, 300, 240, 4, 44, STONE);
    fill(&mut w.grid, 120, 250, 60, 12, SAND);
    fill(&mut w.grid, 200, 276, 20, 2, WATER);
    steps(&mut w, 1500);
    assert_eq!(w.grid.visited, 0, "it lies still");
    assert!(middle(&w.grid, SAND).0 > 250.0, "{:?}", middle(&w.grid, SAND));
}

#[test]
fn belts_carry_bodies_and_let_the_blocked_ones_sleep() {
    for m in [WOOD, STONE, IRON] {
        let mut w = arena();
        fill(&mut w.grid, 100, 280, 250, 4, BELT_R);
        fill(&mut w.grid, 350, 230, 4, 54, STONE);
        let s = block(&mut w, 130, 270, 16, 16, m);
        steps(&mut w, 60);
        let x0 = w.place(w.bodies[s].as_ref().unwrap()).x;
        steps(&mut w, 120);
        let x1 = w.place(w.bodies[s].as_ref().unwrap()).x;
        assert!((45.0..90.0).contains(&(x1 - x0)), "{} from {x0} to {x1}", info(m).name);
        steps(&mut w, 900);
        let p = w.place(w.bodies[s].as_ref().unwrap());
        assert!(p.x > 335.0, "up against the wall, not at {}", p.x);
        assert_eq!(w.stats(), (1, 0), "where it sleeps");
        // Until the wall goes.
        fill(&mut w.grid, 350, 230, 4, 54, EMPTY);
        steps(&mut w, 200);
        assert!(w.place(w.bodies[s].as_ref().unwrap()).y > 285.0, "it went on over the edge");
    }
}

#[test]
fn belts_carry_whoever_stands_on_them() {
    let mut r = hall(256.0);
    fill(&mut r.world.grid, 60, 296, 400, 4, BELT_L);
    r.p.a.y = 282.0;
    let hound = put(&mut r, Foe::Golem, 360.0, 296.0);
    r.mobs[hound].stun = 10_000;
    idle(&mut r, 5);
    let (x, mx) = (r.p.a.x, r.mobs[hound].a.x);
    idle(&mut r, 60);
    assert!((x - r.p.a.x - 42.0).abs() < 4.0, "the player went {}", r.p.a.x - x);
    assert!((mx - r.mobs[hound].a.x - 42.0).abs() < 4.0, "the foe went {}", r.mobs[hound].a.x - mx);
    // Against it, one walks slowly; with it, fast.
    let mut go = |walk: i32| {
        let x = r.p.a.x;
        (0..60).for_each(|_| r.tick(&Input { walk, ..Default::default() }));
        r.p.a.x - x
    };
    let (up, down) = (go(1), go(-1));
    assert!((25.0..75.0).contains(&up), "{up}");
    assert!(down < -110.0, "{down}");
}

// ---------------------------------------------------------------------- copper

#[test]
fn copper_carries_a_shock_to_whoever_touches_it() {
    let mut w = arena();
    // A rail in the floor, a post at its end, and another rail apart from it.
    fill(&mut w.grid, 100, 300, 200, 2, COPPER);
    fill(&mut w.grid, 299, 260, 3, 42, COPPER);
    fill(&mut w.grid, 320, 300, 60, 2, COPPER);
    let pool = w.electrify(120.0, 296.0);
    assert!(pool.cells.is_empty() && !pool.metal.is_empty() && !w.live.is_empty());
    let at = |x: f32, y: f32| pool.wets(&Actor::new(x, y, 8, 14));
    assert!(at(250.0, 300.0), "on the rail");
    assert!(!at(250.0, 290.0), "not above it");
    assert!(at(306.0, 280.0), "leaning on the post");
    assert!(!at(350.0, 300.0), "not on the other rail");
}

#[test]
fn a_shock_does_not_run_through_metal_forever() {
    let mut w = arena();
    fill(&mut w.grid, 30, 296, 460, 8, BRASS);
    let pool = w.conduct(100.0, 295.0);
    assert!((500..2000).contains(&pool.metal.len()), "{}", pool.metal.len());
    assert!(!pool.wets(&Actor::new(450.0, 296.0, 8, 14)), "it is spent before that");
}

#[test]
fn a_blow_on_a_shocked_foe_runs_along_the_rail_it_stands_on() {
    let mut r = hall(60.0);
    fill(&mut r.world.grid, 200, 300, 200, 2, COPPER);
    let (a, b, c) = (put(&mut r, Foe::Golem, 220.0, 300.0), put(&mut r, Foe::Golem, 380.0, 300.0), put(&mut r, Foe::Golem, 450.0, 300.0));
    r.mobs.iter_mut().for_each(|m| m.stun = 1000);
    idle(&mut r, 3);
    r.afflict(a, Effect::Shock, 100);
    let was: Vec<f32> = r.mobs.iter().map(|m| m.hp).collect();
    r.wound(a, 30.0, 0.0, 0.0);
    assert!(r.mobs[b].hp < was[b], "through the copper");
    assert_eq!(r.mobs[c].hp, was[c], "and no further");
}

// -------------------------------------------------------------------- machines

#[test]
fn a_charged_weapon_that_strikes_a_rail_reaches_all_on_it() {
    let mut r = hall(200.0);
    fill(&mut r.world.grid, 180, 300, 200, 2, COPPER);
    put(&mut r, Foe::Golem, 370.0, 300.0);
    put(&mut r, Foe::Golem, 440.0, 300.0);
    let hp = r.mobs[0].hp;
    r.mark(212.0, 299.0, 0.0, 1.0);
    assert_eq!(r.mobs[0].hp, hp, "plain steel does nothing");
    r.p.mods = vec![crate::arms::Mod::Storm];
    r.mark(212.0, 299.0, 0.0, 1.0);
    assert!(r.mobs[0].hp < hp && r.mobs[1].hp == hp);
    assert_eq!(r.p.hp, r.p.max_hp, "whoever holds it is spared");
}

/// A ceiling at y = 200 over the hall, with a machine in it at (`x`, `y`).
fn with(what: Gadget, x: i32, y: i32, px: f32) -> Run {
    let mut r = hall(px);
    fill(&mut r.world.grid, 100, 180, 320, 20, STONE);
    r.machines.push(Machine::new(what, x, y));
    r
}

/// Whether anybody's box has something solid in it.
fn buried(r: &Run) -> bool {
    std::iter::once(&r.p.a).chain(r.mobs.iter().map(|m| &m.a)).any(|a| {
        let (x, y) = a.cell();
        (0..a.w * a.h).any(|i| r.world.grid.kind(x + i % a.w, y + i / a.w) == Kind::Solid)
    })
}

#[test]
fn a_piston_warns_slams_and_goes_back() {
    let mut r = with(Gadget::Piston(88), 250, 200, 330.0);
    let warned = until(&mut r, 400, |r| r.machines[0].beat == Beat::Warn).unwrap();
    let down = until(&mut r, 200, |r| r.machines[0].out == 88).unwrap();
    assert!((40..90).contains(&down), "{warned}, then {down}");
    assert_eq!(r.world.grid.mat(250, 200 + 88 + 5), BRASS);
    assert_eq!(r.world.grid.mat(250, 230), IRON, "on its rod");
    assert_eq!(r.world.grid.mat(241, 230), EMPTY);
    until(&mut r, 300, |r| r.machines[0].beat == Beat::Rest).unwrap();
    assert_eq!(r.world.grid.mat(250, 230), EMPTY);
    assert_eq!(count(&r.world.grid, BRASS) + count(&r.world.grid, IRON), 220, "it is all there");
}

#[test]
fn pistons_crush_whoever_is_under_them_and_never_bury_them() {
    // Everywhere under it, and with a wall on one side or the other.
    for (wall, x) in [None, Some(232), Some(262)].into_iter().flat_map(|w| [238, 243, 247, 250, 255, 261].map(|x| (w, x))) {
        for kind in [Foe::Skeleton, Foe::Brute, Foe::Hound] {
            let mut r = with(Gadget::Piston(100), 250, 200, x as f32);
            if let Some(w) = wall {
                fill(&mut r.world.grid, w, 230, 6, 70, STONE);
            }
            put(&mut r, kind, x as f32, 300.0);
            r.mobs[0].stun = 5000;
            r.mobs[0].hp = 5000.0;
            r.machines[0].t = 120;
            for _ in 0..500 {
                r.tick(&Input::default());
                r.p.safe = r.p.safe.min(20);
                assert!(!buried(&r), "{kind:?} at {x}, wall {wall:?}: {:?}, {:?}, {}", r.p.a.cell(), r.mobs[0].a.cell(), r.machines[0].out);
            }
            let hurt = (r.p.hp < r.p.max_hp, r.mobs[0].hp < 5000.0);
            assert!(hurt.0 && hurt.1, "{kind:?} at {x}, wall {wall:?}: {hurt:?}");
        }
    }
}

#[test]
fn a_piston_breaks_boards_and_stops_on_stone() {
    let mut r = with(Gadget::Piston(96), 250, 200, 330.0);
    fill(&mut r.world.grid, 200, 240, 100, 4, BEAM);
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Hold).unwrap();
    assert_eq!(r.machines[0].out, 90, "down to the floor");
    assert!((240..260).all(|x| r.world.grid.mat(x, 241) != BEAM));
    let mut r = with(Gadget::Piston(90), 250, 200, 330.0);
    let s = block(&mut r.world, 250, 289, 24, 20, STONE);
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Hold).unwrap();
    let out = r.machines[0].out;
    assert!((55..80).contains(&out), "{out}");
    assert!(r.world.bodies[s].is_some());
    until(&mut r, 300, |r| r.machines[0].beat == Beat::Rest).unwrap();
}

#[test]
fn a_piston_comes_down_with_the_ceiling_that_held_it() {
    let mut r = with(Gadget::Piston(60), 250, 200, 330.0);
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Hold).unwrap();
    fill(&mut r.world.grid, 230, 180, 40, 20, EMPTY);
    idle(&mut r, 60);
    assert!(r.machines.is_empty(), "it is a machine no more");
    assert!((180..320).any(|x| r.world.grid.body(x, 298).is_some()), "and has come down to the floor");
    assert_eq!(r.world.grid.mat(250, 230), EMPTY);
}

#[test]
fn a_piston_of_which_nothing_is_left_is_gone() {
    let mut r = with(Gadget::Piston(60), 250, 200, 330.0);
    idle(&mut r, 5);
    fill(&mut r.world.grid, 230, 180, 40, 60, EMPTY);
    idle(&mut r, 5);
    assert!(r.machines.is_empty());
}

#[test]
fn a_piston_goes_back_through_what_has_settled_on_it() {
    let mut r = with(Gadget::Piston(60), 250, 200, 330.0);
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Hold).unwrap();
    let head = r.machines[0].y + r.machines[0].out;
    fill(&mut r.world.grid, 239, head - 5, 7, 5, STONE);
    fill(&mut r.world.grid, 254, head - 3, 7, 3, WOOD);
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Rest).expect("it got back up");
    assert_eq!(r.machines[0].out, 0);
}

#[test]
fn whoever_rides_a_piston_up_gets_off_at_the_top() {
    let mut r = with(Gadget::Piston(60), 250, 200, 330.0);
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Hold).unwrap();
    r.p.a = Actor::new(243.0, 260.0, 8, 14);
    let mut top = 999.0f32;
    for _ in 0..200 {
        r.tick(&Input::default());
        top = top.min(r.p.a.y);
        assert!(!buried(&r), "{:?}", r.p.a.cell());
    }
    assert!(top < 220.0, "carried up to {top}");
    assert_eq!(r.machines[0].beat, Beat::Rest);
}

#[test]
fn a_vent_scalds_and_carries_up_whoever_is_over_it() {
    let mut r = hall(250.0);
    fill(&mut r.world.grid, 100, 300, 300, 2, STONE);
    r.machines.push(Machine::new(Gadget::Vent, 250, 300));
    put(&mut r, Foe::Skeleton, 254.0, 300.0);
    r.mobs[0].stun = 5000;
    r.mobs[0].hp = 500.0;
    until(&mut r, 300, |r| r.machines[0].beat == Beat::Work).unwrap();
    let (mut top, mut high) = (999.0f32, 999.0f32);
    for _ in 0..110 {
        r.tick(&Input::default());
        (top, high) = (top.min(r.p.a.y), high.min(r.mobs[0].a.y));
    }
    assert!(r.p.hp < r.p.max_hp && r.mobs[0].hp < 500.0);
    assert!(top < 215.0 && high < 230.0, "up to {top} and {high}");
    // It goes quiet, and they come down again.
    idle(&mut r, 90);
    assert!(r.p.a.ground);
}

#[test]
fn a_vent_throws_up_what_is_light() {
    let lifts = |m: Mat, size: i32| {
        let mut r = hall(400.0);
        fill(&mut r.world.grid, 100, 300, 300, 2, STONE);
        r.machines.push(Machine::new(Gadget::Vent, 250, 300));
        let s = block(&mut r.world, 250, 290, size, size, m);
        fill(&mut r.world.grid, 262, 297, 4, 3, SAND);
        let mut top = 999.0f32;
        for _ in 0..420 {
            r.tick(&Input::default());
            top = top.min(r.world.bodies[s].as_ref().unwrap().pose.y);
        }
        300.0 - top
    };
    assert!(lifts(WOOD, 14) > 60.0, "{}", lifts(WOOD, 14));
    assert!(lifts(STONE, 18) < 20.0, "{}", lifts(STONE, 18));
}

#[test]
fn a_lid_on_a_vent_keeps_the_steam_in() {
    let mut r = hall(250.0);
    fill(&mut r.world.grid, 100, 300, 300, 2, STONE);
    r.machines.push(Machine::new(Gadget::Vent, 250, 300));
    idle(&mut r, 2);
    fill(&mut r.world.grid, 235, 278, 30, 3, STONE);
    fill(&mut r.world.grid, 235, 278, 3, 22, STONE);
    fill(&mut r.world.grid, 262, 278, 3, 22, STONE);
    r.p.a = Actor::new(250.0, 278.0, 8, 14);
    until(&mut r, 300, |r| r.machines[0].beat == Beat::Work).unwrap();
    idle(&mut r, 60);
    assert_eq!(r.p.a.y, 264.0);
}

#[test]
fn darts_go_off_at_whoever_passes() {
    let mut r = with(Gadget::Darts(1), 110, 292, 300.0);
    fill(&mut r.world.grid, 100, 270, 10, 30, STONE);
    r.world.grid.set(110, 292, 0);
    idle(&mut r, 200);
    assert!(r.shots.is_empty(), "too far to see");
    put(&mut r, Foe::Golem, 200.0, 300.0);
    r.mobs[0].stun = 5000;
    let hp = r.mobs[0].hp;
    let shot = until(&mut r, 200, |r| !r.shots.is_empty()).expect("it saw the foe");
    assert!(shot >= 20, "after a click");
    idle(&mut r, 40);
    assert!(r.mobs[0].hp < hp);
    // The player, too, and not through a wall.
    r.mobs.clear();
    r.p.a = Actor::new(200.0, 300.0, 8, 14);
    until(&mut r, 200, |r| r.p.hp < r.p.max_hp).expect("hit the player");
    assert!(r.machines[0].out < 6, "it has only so many");
    r.shots.clear();
    fill(&mut r.world.grid, 150, 280, 4, 20, STONE);
    idle(&mut r, 60);
    r.shots.clear();
    idle(&mut r, 200);
    assert!(r.shots.is_empty());
    // It goes with its wall.
    fill(&mut r.world.grid, 100, 270, 10, 30, EMPTY);
    idle(&mut r, 5);
    assert!(r.machines.is_empty());
}

#[test]
fn a_dynamo_warns_and_then_shocks_the_rail_it_stands_on() {
    let mut r = hall(200.0);
    fill(&mut r.world.grid, 180, 300, 200, 2, COPPER);
    r.machines.push(Machine::new(Gadget::Dynamo, 300, 300));
    put(&mut r, Foe::Skeleton, 360.0, 300.0);
    put(&mut r, Foe::Skeleton, 420.0, 300.0);
    r.mobs.iter_mut().for_each(|m| (m.stun, m.hp) = (5000, 500.0));
    let quiet = until(&mut r, 400, |r| r.machines[0].beat == Beat::Warn).unwrap();
    assert!(r.p.hp == r.p.max_hp && quiet > 20);
    let warned = until(&mut r, 200, |r| r.p.hp < r.p.max_hp).unwrap();
    assert!(warned > 60, "there is time to jump off: {warned}");
    assert!(r.mobs[0].hp < 500.0, "foes as well");
    assert_eq!(r.mobs[1].hp, 500.0, "but not off the rail");
    // Whoever is in the air when it goes off is spared.
    let hp = r.p.hp;
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Warn).unwrap();
    until(&mut r, 100, |r| r.machines[0].t > 60).unwrap();
    r.tick(&Input { jump: true, jump_held: true, ..Default::default() });
    (0..26).for_each(|_| r.tick(&Input { jump_held: true, ..Default::default() }));
    assert_eq!(r.p.hp, hp);
}

#[test]
fn machines_out_of_the_window_wait() {
    let mut r = with(Gadget::Piston(60), 250, 200, 330.0);
    r.machines.push(Machine::new(Gadget::Vent, 9000, 9000));
    r.machines.push(Machine::new(Gadget::Darts(1), 9000, 60));
    r.machines.push(Machine::new(Gadget::Dynamo, -4000, 60));
    idle(&mut r, 300);
    assert_eq!(r.machines.len(), 4);
}

#[test]
fn a_piston_left_halfway_goes_on_when_somebody_comes_back() {
    let mut r = with(Gadget::Piston(88), 250, 200, 330.0);
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Work && r.machines[0].out > 30).unwrap();
    let away = |r: &mut Run, n: i32| {
        for _ in 0..n {
            r.p.a = Actor::new(1700.0, 300.0, 8, 14);
            r.view = Some((1700.0, 256.0));
            r.tick(&Input::default());
        }
        (r.machines[0].beat, r.machines[0].out)
    };
    let left = away(&mut r, 2);
    assert!(r.world.grid.x0 > 300, "its chunk is put away");
    assert_eq!(left.0, Beat::Work);
    assert_eq!(away(&mut r, 200), left, "and it waits");
    r.p.a = Actor::new(330.0, 300.0, 8, 14);
    r.view = Some((256.0, 256.0));
    until(&mut r, 400, |r| r.machines[0].beat == Beat::Rest).expect("it goes back up");
    assert_eq!(r.machines[0].out, 0);
    assert_eq!(count(&r.world.grid, BRASS) + count(&r.world.grid, IRON), 220, "it is all there");
}

// ------------------------------------------------------------------------ foes

/// A foe that will not die too soon.
fn tough(r: &mut Run, kind: Foe, x: f32, y: f32) -> usize {
    let i = put(r, kind, x, y);
    (r.mobs[i].hp, r.mobs[i].max_hp) = (4000.0, 4000.0);
    i
}

#[test]
fn a_sentry_shoots_from_the_ceiling_and_comes_down_with_it() {
    let mut r = hall(200.0);
    fill(&mut r.world.grid, 100, 180, 320, 20, STONE);
    tough(&mut r, Foe::Sentry, 300.0, 209.0);
    idle(&mut r, 20);
    assert!(r.mobs[0].hung() && r.mobs[0].a.y == 200.0, "{:?}", r.mobs[0].a.mid());
    let wound = until(&mut r, 300, |r| r.mobs[0].act == Act::Wind).unwrap();
    let shot = until(&mut r, 300, |r| !r.shots.is_empty()).unwrap();
    assert!(shot >= 25, "aims for {shot} after {wound}");
    until(&mut r, 400, |r| r.p.hp < r.p.max_hp).expect("hits the player");
    assert_eq!(r.mobs[0].a.mid().0, 300.0, "and stays where it is");
    // The ceiling over it goes.
    fill(&mut r.world.grid, 285, 180, 30, 20, EMPTY);
    until(&mut r, 10, |r| !r.mobs[0].hung() && r.mobs[0].act == Act::Stagger).expect("lets go");
    idle(&mut r, 60);
    assert!(r.mobs[0].a.ground && r.mobs[0].act == Act::Stagger, "on its back");
    let hp = r.p.hp;
    until(&mut r, 900, |r| r.p.hp < hp).expect("it still shoots from the floor");
}

#[test]
fn a_shock_or_a_good_knock_brings_a_sentry_down() {
    for shock in [true, false] {
        let mut r = hall(200.0);
        fill(&mut r.world.grid, 100, 180, 320, 20, STONE);
        let i = tough(&mut r, Foe::Sentry, 300.0, 209.0);
        idle(&mut r, 5);
        if shock {
            r.afflict(i, Effect::Shock, 60);
        } else {
            r.wound(i, 1700.0, 0.0, 0.0);
        }
        idle(&mut r, 60);
        assert!(!r.mobs[0].hung() && r.mobs[0].a.ground);
    }
}

#[test]
fn a_hound_charges_into_walls_and_winds_itself_up_again() {
    let mut r = hall(330.0);
    fill(&mut r.world.grid, 352, 250, 6, 50, BRICK);
    tough(&mut r, Foe::Hound, 200.0, 300.0);
    until(&mut r, 200, |r| r.mobs[0].act == Act::Wind).unwrap();
    let wound = until(&mut r, 200, |r| r.mobs[0].act == Act::Charge).unwrap();
    assert!(wound >= 20);
    until(&mut r, 100, |r| r.p.hp < r.p.max_hp).expect("runs into the player");
    // It misses whoever jumps, and hits the wall behind.
    let bricks = count(&r.world.grid, BRICK);
    until(&mut r, 100, |r| r.mobs[0].act == Act::Stagger).expect("dazed");
    assert!(count(&r.world.grid, BRICK) < bricks, "and the wall cracked");
    // Kept away from the player, it runs down before long.
    let down = until(&mut r, 900, |r| r.mobs[0].act == Act::Stagger && r.mobs[0].pick == crate::clockwork::SPENT).unwrap();
    let still = until(&mut r, 300, |r| r.mobs[0].act == Act::Roam).unwrap();
    assert!(still > 90, "down after {down}, wound after {still}");
}

#[test]
fn a_hound_runs_off_edges() {
    let mut r = hall(300.0);
    fill(&mut r.world.grid, 40, 240, 200, 6, STONE);
    fill(&mut r.world.grid, 320, 240, 100, 6, STONE);
    r.p.a = Actor::new(330.0, 240.0, 8, 14);
    tough(&mut r, Foe::Hound, 180.0, 240.0);
    until(&mut r, 300, |r| r.mobs[0].act == Act::Charge).unwrap();
    until(&mut r, 90, |r| r.mobs[0].a.y > 270.0).expect("over the edge, and down");
}

#[test]
fn a_shocked_hound_runs_faster_and_bursts() {
    let mut r = hall(256.0);
    let i = tough(&mut r, Foe::Hound, 400.0, 300.0);
    let bystander = tough(&mut r, Foe::Golem, 420.0, 300.0);
    (r.mobs[i].stun, r.mobs[bystander].stun) = (0, 5000);
    for _ in 0..200 {
        r.p.hp = r.p.max_hp;
        r.afflict(0, Effect::Shock, 20);
        r.tick(&Input::default());
        if r.mobs[0].kind != Foe::Hound {
            break;
        }
    }
    assert!(!r.mobs.iter().any(|m| m.kind == Foe::Hound), "it burst");
    assert!(!r.hunt.omens.is_empty() || !r.world.fx.is_empty());
}

#[test]
fn a_coil_charges_up_and_shocks_all_who_are_near() {
    let mut r = hall(256.0);
    tough(&mut r, Foe::Coil, 210.0, 300.0);
    let i = tough(&mut r, Foe::Golem, 212.0, 300.0);
    r.mobs[i].stun = 5000;
    until(&mut r, 400, |r| r.mobs[0].act == Act::Wind).unwrap();
    assert_eq!(r.p.hp, r.p.max_hp);
    let t = until(&mut r, 200, |r| r.p.hp < r.p.max_hp).unwrap();
    assert!(t >= 60, "{t}");
    assert!(r.mobs[1].hp < 4000.0 && r.mobs[1].status.shock > 0, "foes as well");
}

#[test]
fn a_coil_reaches_along_copper_and_water_shorts_it_out() {
    let mut r = hall(380.0);
    fill(&mut r.world.grid, 180, 300, 240, 2, COPPER);
    let i = tough(&mut r, Foe::Coil, 230.0, 300.0);
    until(&mut r, 500, |r| r.p.hp < r.p.max_hp).expect("through the rail");
    assert!((r.mobs[i].a.mid().0 - r.p.a.mid().0).abs() > 60.0, "from afar");
    // Into the water with it.
    let (x, y) = r.mobs[i].a.cell();
    fill(&mut r.world.grid, x - 20, y, 50, 15, WATER);
    let hp = r.mobs[i].hp;
    idle(&mut r, 4);
    assert!(r.mobs[i].act == Act::Stagger && r.mobs[i].hp < hp);
}

#[test]
fn striking_a_charged_coil_by_hand_stings_and_spends_the_charge() {
    for (class, stung) in [(Class::Sword, true), (Class::Bow, false)] {
        let mut r = hall(256.0);
        r.p.class = class;
        tough(&mut r, Foe::Coil, 275.0, 300.0);
        until(&mut r, 400, |r| r.mobs[0].charged()).unwrap();
        r.strike(0, 1.0, 0.0, 0.0, true);
        assert_eq!(r.p.hp < r.p.max_hp, stung, "{class:?}");
        assert_eq!(r.mobs[0].act == Act::Strike, stung);
        // An empty one is safe to hit.
        (r.mobs[0].act, r.p.safe, r.p.hp) = (Act::Roam, 0, r.p.max_hp);
        r.strike(0, 1.0, 0.0, 0.0, true);
        assert_eq!(r.p.hp, r.p.max_hp);
    }
}

// ----------------------------------------------------------------------- rooms

const HERE: Route = Route { biome: Biome::Clockworks, twist: Twist::Plain };

/// Every cell of a floor, and its width.
fn painted(f: &Floor) -> (Vec<Mat>, i32) {
    let (cw, ch) = f.chunks();
    let w = cw * CHUNK;
    let mut px = vec![ROCK; (w * ch * CHUNK) as usize];
    for (cx, cy) in (0..cw * ch).map(|c| (c % cw, c / cw)) {
        for (i, m) in f.paint(cx, cy).into_iter().enumerate() {
            px[((cy * CHUNK + i as i32 / CHUNK) * w + cx * CHUNK + i as i32 % CHUNK) as usize] = m;
        }
    }
    (px, w)
}

#[test]
fn rooms_of_the_clockworks_come_out_the_same_and_their_machines_fit() {
    let mut seen = std::collections::BTreeSet::new();
    let mut n = [0; 4];
    for seed in 0..60 {
        let f = Floor::new(seed, 2 + (seed % 5) as i32, HERE);
        let (px, w) = painted(&f);
        let mat = |x: i32, y: i32| px[(y * w + x) as usize];
        let solid = |x: i32, y: i32| info(mat(x, y)).kind == Kind::Solid;
        let free = |x: i32, y: i32| !solid(x, y) || is_platform(mat(x, y));
        if seed < 8 {
            let again = Floor::new(seed, f.depth, HERE);
            assert!(px == painted(&again).0);
            assert!(f.rooms.iter().zip(&again.rooms).all(|(a, b)| format!("{:?}", a.things) == format!("{:?}", b.things)));
        }
        for r in &f.rooms {
            if matches!(r.theme, Theme::Works | Theme::Boiler | Theme::Dynamo) {
                seen.insert((format!("{:?}", r.theme), r.style));
            }
            for &(t, x, y) in &r.things {
                let Thing::Gadget(g) = t else { continue };
                let at = format!("seed {seed}: {g:?} in {:?} {} at {} {}", r.theme, r.style, x - r.x * ROOM_W, y - r.y * ROOM_H);
                match g {
                    Gadget::Piston(len) => {
                        n[0] += 1;
                        let (half, h) = HEAD;
                        assert!((x - ROD / 2..x + ROD / 2).all(|x| solid(x, y - 1)), "{at}: held by nothing");
                        assert!((x - half / 2..x + half / 2).all(|x| (y..y + h).all(|y| free(x, y))), "{at}: no room for it");
                        let end = (y..y + len + h).take_while(|&y| free(x, y)).count() as i32;
                        assert!(end >= 60, "{at}: goes down {end}");
                    }
                    Gadget::Vent => {
                        n[1] += 1;
                        assert!((x - VENT..x + VENT).all(|x| solid(x, y) && free(x, y - 1)), "{at}: not in a floor");
                    }
                    Gadget::Darts(dir) => {
                        n[2] += 1;
                        assert!(solid(x - dir, y) && solid(x - 2 * dir, y) && (0..40).all(|d| free(x + dir * d, y)), "{at}: shoots at a wall");
                    }
                    Gadget::Dynamo => {
                        n[3] += 1;
                        assert!((x - COIL.0 / 2..x + COIL.0 / 2).all(|x| is_metal(mat(x, y)) && free(x, y - 4)), "{at}: not on a rail");
                    }
                    Gadget::Spout(_) => {}
                }
            }
        }
    }
    println!("pistons, vents, darts, dynamos: {n:?}");
    assert_eq!(seen.len(), 9, "{seen:?}");
    assert!(n.iter().all(|&n| n > 10), "{n:?}");
}

/// A floor with such a room in it, loaded, and the corner of that room.
fn room_of(theme: Theme, style: i32) -> (World, i32, i32) {
    for seed in 0.. {
        let f = Floor::new(seed, 4, HERE);
        if let Some(r) = f.rooms.iter().find(|r| (r.theme, r.style) == (theme, style) && r.closet == 0) {
            let (x, y) = (r.x * ROOM_W, r.y * ROOM_H);
            let mut w = World::new(f);
            w.focus((x + 128) as f32, (y + 96) as f32);
            return (w, x, y);
        }
    }
    unreachable!()
}

/// Breaks all of a material in a room, and lets things take their course.
fn unplug(w: &mut World, x0: i32, y0: i32, y1: i32, m: Mat) {
    for (x, y) in (y0..y1).flat_map(|y| (x0..x0 + ROOM_W).map(move |x| (x, y))) {
        if w.grid.mat(x, y) == m {
            w.break_at(x, y, 3, 0.0, 0.0);
        }
    }
    steps(w, 400);
}

#[test]
fn a_boiler_that_leaks_puts_out_its_fire() {
    let (mut w, x, y) = room_of(Theme::Boiler, 0);
    // Lava with nothing over it but air.
    let open = |w: &World| (0..ROOM_W * 24).map(|i| (x + i % ROOM_W, y + FLOOR + i / ROOM_W)).filter(|c| w.grid.mat(c.0, c.1) == LAVA && w.grid.mat(c.0, c.1 - 1) != LAVA && info(w.grid.mat(c.0, c.1 - 1)).kind != Kind::Solid).count();
    let fire = open(&w);
    unplug(&mut w, x, y + 60, y + 130, CLAY);
    assert!(fire > 20 && open(&w) < fire / 4, "{fire} cells of it, then {}", open(&w));
}

#[test]
fn a_tank_of_water_closes_the_gap_between_two_rails() {
    let (mut w, x, y) = room_of(Theme::Dynamo, 2);
    let rail = |w: &mut World| {
        let near = (x + 20..x + 236).filter(|&x| w.grid.mat(x, y + FLOOR) == COPPER).collect::<Vec<_>>();
        let live = w.conduct(near[0] as f32, (y + FLOOR) as f32).all();
        near.iter().filter(|&&x| live.iter().any(|c| *c == (x, y + FLOOR))).count()
    };
    let before = rail(&mut w);
    unplug(&mut w, x, y + 20, y + 60, BEAM);
    let after = rail(&mut w);
    assert!(before > 10 && after > before * 3 / 2, "{before} cells of rail, then {after}");
}

#[test]
fn nobody_is_put_under_a_press_or_over_a_vent() {
    for seed in 0..40 {
        for r in &Floor::new(seed, 4, HERE).rooms {
            let gadgets: Vec<i32> = r.things.iter().filter(|t| matches!(t.0, Thing::Gadget(_))).map(|t| t.1).collect();
            for (t, x, _) in r.things.iter().filter(|t| matches!(t.0, Thing::Foe(k) | Thing::Elite(k, _) | Thing::Great(k) if !matches!(k, Foe::Bat | Foe::Spider | Foe::Sentry))) {
                assert!(gadgets.iter().all(|g| (g - x).abs() > 14), "seed {seed}: {t:?} in {:?} {}", r.theme, r.style);
            }
        }
    }
}

#[test]
fn gears_roll() {
    let mut w = arena();
    for x in 0..80 {
        fill(&mut w.grid, 100 + x, 260 + x / 2, 1, 40 - x / 2, STONE);
    }
    let (gw, gh, cells) = prop_cells(Prop::Gear, 1);
    let place = Place { x: 112.0, y: 250.0, cos: 1.0, sin: 0.0 };
    let i = w.add_body(gw, gh, cells, place, rapier2d::prelude::Vector::ZERO, 0.0, Some(Prop::Gear)).expect("room for it");
    steps(&mut w, 240);
    let at = w.bodies[i].as_ref().unwrap().pose.x;
    assert!(at > 220.0, "over the foot of the slope and on: {at}");
}

#[test]
fn the_clockworks_can_be_walked_through() {
    let lost: Vec<u32> = std::thread::scope(|s| {
        let runs = [1, 4, 8, 13, 21, 30, 34, 55].map(|seed: u32| {
            s.spawn(move || {
                let mut r = on_floor(seed, CLASSES[seed as usize % CLASSES.len()]);
                (r.depth, r.route) = (2, HERE);
                r.world = World::new(Floor::new(seed, 2, HERE));
                r.arrive();
                let mut bot = crate::bot::Bot::new(true);
                for _ in 0..60 * 240 {
                    bot.play(&mut r);
                    r.p.hp = r.p.max_hp;
                    if r.at_exit() {
                        return None;
                    }
                }
                Some(seed)
            })
        });
        runs.into_iter().filter_map(|r| r.join().unwrap()).collect()
    });
    assert!(lost.len() <= 1, "lost on {lost:?}");
}
