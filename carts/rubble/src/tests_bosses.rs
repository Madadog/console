//! Tests of the glutton, the worm and the engine, and of how the bosses that
//! share a floor compare.

use crate::cells::*;
use crate::engine::*;
use crate::engine::VENT;
use crate::gen::*;
use crate::glutton::*;
use crate::props::prop_cells;
use crate::sim::*;
use crate::tests::*;
use crate::tests_foes::*;
use crate::world::*;
use rapier2d::prelude::Vector;

/// A floor's boss in its own hall, with the player just come in and nobody
/// else about.
fn den(kind: Foe, nth: u32, class: Class) -> Run {
    let depth = (1..=LAST_FLOOR).find(|&d| bosses_of(d).contains(&kind)).unwrap();
    let seed = (0..).filter(|&s| boss_of(depth, s) == Some(kind)).nth(nth as usize).unwrap();
    let route = Route { biome: if depth == 1 { Biome::Keep } else { BIOMES[(nth as usize + depth as usize) % BIOMES.len()] }, twist: Twist::Plain };
    let mut r = on_floor(seed, class);
    (r.depth, r.route) = (depth, route);
    r.world = World::new(Floor::new(seed, depth, route));
    r.arrive();
    r.mobs.retain(|m| m.kind == kind);
    r.sites.clear();
    let (x, y, w, _) = r.world.floor.arena().unwrap();
    let left = r.world.floor.exit_pos().0 > x + w / 2;
    let at = if left { x + 26 } else { x + w - 34 };
    r.p.a = Actor::new(at as f32, (y + FLOOR) as f32, 8, 14);
    r.p.a.face = if left { 1.0 } else { -1.0 };
    r.world.focus(at as f32, (y + 80) as f32);
    r
}

/// Where a boss is among the mobs.
fn whose(r: &Run, kind: Foe) -> usize {
    r.mobs.iter().position(|m| m.kind == kind && !m.thrall).unwrap()
}

#[test]
fn either_boss_of_a_floor_turns_up_about_half_the_time() {
    for depth in [1, 3, 5] {
        let pair = bosses_of(depth);
        assert_eq!(pair.len(), 2);
        let first = (0..1000).filter(|&s| boss_of(depth, s) == Some(pair[0])).count();
        assert!((430..570).contains(&first), "{:?} on {first} of 1000", pair[0]);
        for seed in 0..12 {
            let f = Floor::new(seed, depth, FIRST);
            let kind = boss_of(depth, seed).unwrap();
            assert!(pair.contains(&kind));
            assert!(f.rooms.iter().flat_map(|r| &r.things).any(|t| matches!(t.0, Thing::Foe(k) if k == kind)), "{kind:?} is not in its hall");
        }
    }
}

/// It has room to move wherever in its hall it wakes up.
#[test]
fn a_worm_wakes_up_anywhere_in_its_hall() {
    for nth in 0..4 {
        for part in 0..12 {
            let mut r = den(Foe::Worm, nth, Class::Sword);
            let (x, _, w, _) = r.world.floor.arena().unwrap();
            let i = whose(&r, Foe::Worm);
            r.mobs[i].a.x = (x + 34 + part * (w - 80) / 11) as f32;
            r.mobs[i].awake = true;
            for _ in 0..900 {
                (r.p.hp, r.freeze) = (r.p.max_hp, 0);
                r.tick(&Input::default());
            }
        }
    }
}

#[test]
fn a_boss_that_strays_goes_back_to_its_hall() {
    for kind in [Foe::Warden, Foe::Queen, Foe::Smelter, Foe::King, Foe::Glutton] {
        let mut r = den(kind, 1, Class::Sword);
        let (x, y) = r.world.floor.start_pos();
        r.p.a = Actor::new(x as f32, y as f32, 8, 14);
        r.world.focus(x as f32, y as f32);
        let i = whose(&r, kind);
        // Lost in some room out of sight.
        let f = &r.world.floor;
        let (hx, hy, hw, hh) = f.arena().unwrap();
        let inside = |m: &Mob| (hx..hx + hw).contains(&(m.a.mid().0 as i32)) && (hy..hy + hh).contains(&(m.a.mid().1 as i32));
        let lost = f.rooms.iter().map(|k| (k.x * ROOM_W + 60, k.y * ROOM_H + FLOOR)).find(|&(x, y)| !(hx..hx + hw).contains(&x) && !r.world.grid.holds(x, y, x, y, 0));
        let Some((lx, ly)) = lost else { continue };
        let m = &mut r.mobs[i];
        (m.a.x, m.a.y, m.awake, m.hp) = (lx as f32, (ly - m.a.h) as f32, true, 300.0);
        assert!(!inside(m));
        until(&mut r, 90, |_| false);
        let m = &r.mobs[whose(&r, kind)];
        assert!(inside(m) && m.hp == 300.0 && !m.awake, "{kind:?} at {:?}", m.a.mid());
    }
}

// --------------------------------------------------------------------- glutton

/// A glutton in an empty hall about to suck in what is on its right, and the
/// player further off.
fn hungry() -> Run {
    let mut r = hall();
    r.p.a = Actor::new(440.0, 300.0, 8, 14);
    let i = put(&mut r, Foe::Glutton, None, 200.0, 300.0);
    let m = &mut r.mobs[i];
    (m.act, m.pick, m.a.face) = (Act::Hurl, GULP, 1.0);
    r
}

fn drop_prop(r: &mut Run, p: Prop, x: f32, y: f32) -> usize {
    let (w, h, cells) = prop_cells(p, 1);
    r.world.add_body(w, h, cells, Place::at(x, y), Vector::ZERO, 0.0, Some(p)).unwrap()
}

#[test]
fn the_glutton_swallows_rubble_and_spits_it_back() {
    let mut r = hungry();
    drop_prop(&mut r, Prop::Boulder, 260.0, 289.0);
    fill(&mut r, 280, 296, 20, 4, SAND);
    assert!(until(&mut r, 90, |r| !r.hunt.belly.lumps.is_empty()).is_some(), "swallowed");
    assert_eq!(r.world.stats().0, 0, "it is out of the world");
    until(&mut r, 60, |r| r.mobs[0].act == Act::Strike);
    let grit = r.hunt.belly.grit.len();
    assert!(grit > 10 && grit + count(&r.world.grid, SAND) <= 80, "{grit} grains, none of them made up");
    (r.mobs[0].act, r.mobs[0].pick, r.mobs[0].t) = (Act::Hurl, SPIT, 0);
    let thrown = until(&mut r, 20, |r| r.world.stats().0 == 1);
    assert!(thrown.is_some() && r.hunt.belly.lumps.is_empty(), "spat out");
    let s = r.world.bodies.iter().position(|b| b.is_some()).unwrap();
    assert!(r.world.velocity(s).0 > 90.0, "at the player");
}

#[test]
fn a_keg_inside_the_glutton_goes_off() {
    let mut r = hungry();
    let hp = r.mobs[0].hp;
    drop_prop(&mut r, Prop::Keg, 250.0, 293.0);
    assert!(until(&mut r, 90, |r| r.hunt.belly.lumps.iter().any(|b| b.fuse.is_some())).is_some(), "swallowed");
    assert_eq!(r.mobs[0].hp, hp);
    assert!(until(&mut r, 120, |r| r.mobs[0].act == Act::Stagger).is_some());
    assert!(hp - r.mobs[0].hp > r.mobs[0].max_hp * 0.15, "it lost {} of {hp}", hp - r.mobs[0].hp);
}

#[test]
fn the_glutton_comes_apart_and_its_young_die_with_it() {
    let mut r = hungry();
    let (w, mut young) = (r.mobs[0].a.w, 0);
    for (share, phase) in [(0.5, 1), (0.2, 2)] {
        r.mobs[0].hp = r.mobs[0].max_hp * share;
        assert!(until(&mut r, 900, |r| r.mobs[0].phase == phase && r.mobs.len() > young + 1).is_some(), "phase {phase}");
        young = r.mobs.len() - 1;
    }
    let i = whose(&r, Foe::Glutton);
    assert!(young >= 2 && r.mobs[i].a.w < w, "{young} young, {} wide", r.mobs[i].a.w);
    r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
    until(&mut r, 12, |_| false);
    assert!(r.mobs.is_empty(), "{} left", r.mobs.len());
}

#[test]
fn fire_dries_the_glutton_and_water_swells_it() {
    let wide = |m: Mat| {
        let mut r = hungry();
        r.mobs[0].act = Act::Roam;
        for _ in 0..10 {
            fill(&mut r, 170, 270, 60, 30, m);
            until(&mut r, 30, |_| false);
        }
        until(&mut r, 120, |r| r.mobs[0].a.ground);
        (r.hunt.belly.wet, r.mobs[0].a.w)
    };
    let (dry, wet) = (wide(FIRE), wide(WATER));
    assert!(dry.0 < -0.3 && wet.0 > 0.3 && dry.1 < wet.1, "{dry:?} {wet:?}");
}

// ------------------------------------------------------------------------ worm

/// Lets a boss fight someone who runs about and cannot die, while its health
/// runs out, and calls `look` after each tick.
fn worn_down(r: &mut Run, kind: Foe, ticks: i32, mut look: impl FnMut(&Run, i32)) {
    (r.p.hp, r.p.max_hp) = (1e6, 1e6);
    for t in 0..ticks {
        let i = whose(r, kind);
        r.mobs[i].awake = true;
        r.mobs[i].hp = r.mobs[i].max_hp * (1.0 - 0.95 * t as f32 / ticks as f32);
        let walk = if t / 130 % 2 == 0 { 1 } else { -1 };
        r.tick(&Input { walk, jump: t % 50 == 0, jump_held: true, ..Default::default() });
        look(r, t);
    }
}

#[test]
fn the_worm_digs_but_spares_the_ways_in_and_out() {
    for nth in 0..3 {
        let mut r = den(Foe::Worm, nth, Class::Sword);
        let (ax, ay, aw, ah) = r.world.floor.arena().unwrap();
        r.world.focus((ax + aw / 2) as f32, (ay + ah / 2) as f32);
        r.view = Some(((ax + aw / 2) as f32, (ay + ah / 2) as f32));
        // Kegs would dig holes of their own.
        for s in 0..r.world.bodies.len() {
            if r.world.bodies[s].as_ref().is_some_and(|b| b.prop == Some(Prop::Keg)) {
                r.world.put_away(s);
            }
        }
        let solid = |r: &Run, x: i32, y: i32| r.world.grid.kind(x, y) == Kind::Solid;
        let earth = |r: &Run| (0..aw * 40).filter(|i| solid(r, ax + i % aw, ay + FLOOR - 8 + i / aw)).count();
        let (x, y) = r.world.floor.exit_pos();
        let (door, other) = if x > ax + aw / 2 { (ax, 1) } else { (ax + aw - 1, -1) };
        // What it must leave alone: the ground at both doors, the walls
        // around the hall and all that is under it.
        let spared = |r: &Run| {
            let ground = (x - 24..x + 24).chain((0..24).map(|d| door + other * d)).filter(|&x| (0..9).any(|d| solid(r, x, y + d))).count();
            let under = (0..aw * 6).filter(|i| solid(r, ax + i % aw, ay + ah - 2 + i / aw)).count();
            (ground, under)
        };
        let (whole, before) = (spared(&r), earth(&r));
        assert_eq!(whole.0, 72, "ground at the doors");
        let mut aloft = 0;
        worn_down(&mut r, Foe::Worm, 3000, |r, t| {
            // On its rounds up there it is in the rock, not under it.
            let m = &r.mobs[whose(r, Foe::Worm)];
            if m.act == Act::Hurl {
                aloft += 1;
                assert!(m.a.mid().1 < (ay + 60) as f32, "circling at {} after {t}", m.a.mid().1 - ay as f32);
            }
            for m in &r.mobs {
                let (x, y) = m.a.mid();
                assert!(x > (ax + 14) as f32 && x < (ax + aw - 14) as f32 && y > (ay + 6) as f32 && y < (ay + ah) as f32, "out of its hall at {x} {y} after {t}");
            }
        });
        let i = whose(&r, Foe::Worm);
        r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
        until(&mut r, 60, |_| false);
        assert!(r.exit_open() && r.mobs.is_empty(), "{} left of it", r.mobs.len());
        assert!(aloft > 40, "it goes up into the roof now and then");
        let now = spared(&r);
        // Rubble that falls that far may chip it.
        assert!(now.0 >= whole.0 && now.1 * 20 > whole.1 * 19, "{whole:?}, then {now:?}");
        assert!(earth(&r) + 1500 < before, "it dug {} cells", before as i32 - earth(&r) as i32);
        // And one can still walk out.
        r.p.a = Actor::new((door + other * 26) as f32, y as f32, 8, 14);
        walks_out(r);
    }
}

/// The boss is dead: can one get from where the player stands to the way down?
fn walks_out(mut r: Run) {
    r.view = None;
    let mut bot = crate::bot::Bot::new(true);
    let out = (0..60 * 60).any(|_| {
        bot.play(&mut r);
        r.p.hp = r.p.max_hp;
        r.at_exit()
    });
    assert!(out, "stuck at {:?}, {}", r.p.a.mid(), bot.tell());
}

/// A worm in a box with ground enough to dig in.
fn burrow() -> Run {
    let mut r = hall();
    r.depth = 3;
    fill(&mut r, 20, 262, 472, 38, ROCK);
    r.p.a = Actor::new(330.0, 262.0, 8, 14);
    put(&mut r, Foe::Worm, None, 200.0, 262.0);
    until(&mut r, 2, |_| false);
    r
}

#[test]
fn the_tail_of_the_worm_follows_it_and_feels_for_it() {
    let mut r = burrow();
    let links = |r: &Run| {
        let mut v: Vec<&Mob> = r.mobs.iter().filter(|m| m.link()).collect();
        v.sort_by_key(|m| m.pick);
        v.iter().map(|m| m.a.mid()).collect::<Vec<_>>()
    };
    assert_eq!(links(&r).len(), 10);
    let start = links(&r)[9];
    for _ in 0..500 {
        r.tick(&Input::default());
        let mut last = r.mobs[whose(&r, Foe::Worm)].a.mid();
        for at in links(&r) {
            let d = (at.0 - last.0).hypot(at.1 - last.1);
            assert!(d < 17.0, "{d} cells between two links");
            last = at;
        }
    }
    let end = links(&r)[9];
    assert!((end.0 - start.0).hypot(end.1 - start.1) > 30.0, "its tail came along");
    // A blow to a link is felt by the head, and by the soft one the most.
    let mut cost = |n: u32| {
        let i = r.mobs.iter().position(|m| m.link() && m.pick == n).unwrap();
        let hp = r.mobs[whose(&r, Foe::Worm)].hp;
        r.wound(i, 40.0, 0.0, 0.0);
        until(&mut r, 6, |_| false);
        hp - r.mobs[whose(&r, Foe::Worm)].hp
    };
    let (middle, end) = (cost(4), cost(9));
    assert!(middle > 20.0 && end > middle * 1.5, "{middle} and {end}");
    // It is shorter in each phase, and all of it goes at once.
    for (share, left) in [(0.5, 8), (0.2, 6)] {
        let i = whose(&r, Foe::Worm);
        r.mobs[i].hp = r.mobs[i].max_hp * share;
        assert!(until(&mut r, 900, |r| r.mobs.iter().filter(|m| m.link()).count() == left).is_some());
    }
    let (i, kills) = (whose(&r, Foe::Worm), r.kills);
    r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
    until(&mut r, 12, |_| false);
    assert!(r.mobs.is_empty() && r.kills == kills + 1, "one kill, not eleven");
}

#[test]
fn a_worm_frozen_in_the_air_falls_down() {
    let mut r = burrow();
    let i = whose(&r, Foe::Worm);
    assert!(until(&mut r, 1500, |r| r.mobs[i].a.mid().1 < 210.0 && r.mobs[i].act == Act::Charge).is_some());
    let link = r.mobs.iter().position(|m| m.link()).unwrap();
    r.mobs[link].status.frozen = 90;
    until(&mut r, 70, |_| false);
    let (_, y) = r.mobs[i].a.mid();
    assert!((240.0..285.0).contains(&y) && r.mobs[i].status.frozen > 0, "at {y}");
}

#[test]
fn a_stunned_worm_comes_out_and_lies_there() {
    let mut r = burrow();
    let i = whose(&r, Foe::Worm);
    // A blast is felt through the ground.
    until(&mut r, 30, |_| false);
    let big = r.mobs[i].max_hp * 0.06;
    r.wound_by(i, big, 0.0, 0.0, Blow::Boom);
    assert_eq!(r.mobs[i].act, Act::Stagger);
    until(&mut r, 100, |_| false);
    assert!(r.mobs[i].act == Act::Stagger && r.mobs[i].a.mid().1 < 262.0, "at {:?}", r.mobs[i].a.mid());
    assert!(until(&mut r, 200, |r| r.mobs[i].a.mid().1 > 264.0).is_some(), "and digs itself in again");
}

// ---------------------------------------------------------------------- engine

/// An engine in its hall, wide awake, and the player close by.
pub(crate) fn works() -> (Run, usize) {
    let mut r = den(Foe::Engine, 0, Class::Sword);
    (r.p.hp, r.p.max_hp) = (1e6, 1e6);
    let i = whose(&r, Foe::Engine);
    let (x, _) = r.mobs[i].a.mid();
    r.p.a = Actor::new(x - 90.0, r.mobs[i].a.y + r.mobs[i].a.h as f32, 8, 14);
    r.mobs[i].awake = true;
    until(&mut r, 5, |_| false);
    assert!(r.hunt.plant.arms.len() >= 7 && r.hunt.plant.jets.len() >= 7);
    (r, i)
}

/// Stops the belts of its hall, so that whoever stands still stays there.
fn still(r: &mut Run) {
    for y in r.hunt.plant.floor..r.hunt.plant.floor + 3 {
        for x in r.world.grid.x0..r.world.grid.x0 + N {
            if belt(r.world.grid.mat(x, y)) != 0 {
                r.world.grid.set(x, y, cell(IRON, 4));
            }
        }
    }
}

/// Has it start on a job.
fn told(r: &mut Run, i: usize, job: u32) {
    let m = &mut r.mobs[i];
    (m.act, m.t, m.pick) = (Act::Wind, 0, job);
}

#[test]
fn the_engine_stays_where_it_was_built() {
    let (mut r, i) = works();
    let spot = (r.mobs[i].a.x, r.mobs[i].a.y);
    // Whatever is done to it, or to the ground that it stands on.
    let feet = spot.1 + r.mobs[i].a.h as f32;
    for t in 0..1200 {
        if t % 100 == 50 {
            r.world.carve(spot.0 + 20.0, feet + 6.0, 14.0, 9, 0.0, 0.0);
            r.wound_by(i, 30.0, 400.0, -300.0, Blow::Boom);
        }
        let walk = if t / 130 % 2 == 0 { 1 } else { -1 };
        r.tick(&Input { walk, ..Default::default() });
        let a = &r.mobs[i].a;
        assert!((a.x - spot.0).abs() < 1.0 && (a.y - spot.1).abs() < 1.0, "at {} {} after {t}", a.x, a.y);
    }
}

#[test]
fn the_engine_can_always_be_hurt_and_the_most_when_its_core_is_open() {
    let (mut r, i) = works();
    let mut cost = |act: Act, pick: u32| {
        (r.mobs[i].act, r.mobs[i].pick) = (act, pick);
        let hp = r.mobs[i].hp;
        r.wound(i, 100.0, 0.0, 0.0);
        hp - r.mobs[i].hp
    };
    for act in [Act::Roam, Act::Wind, Act::Charge, Act::Hurl, Act::Strike] {
        assert!(cost(act, PRESS) > 40.0, "{act:?}");
    }
    assert!(cost(Act::Strike, VENT) > 2.5 * cost(Act::Strike, PRESS));
    assert!(cost(Act::Stagger, 0) > 2.5 * cost(Act::Strike, PRESS));
    // It has to let off steam after a few jobs, whatever happens.
    for phase in 0..3 {
        r.mobs[i].phase = phase;
        r.mobs[i].hp = r.mobs[i].max_hp * [0.9, 0.4, 0.2][phase as usize];
        (r.mobs[i].act, r.mobs[i].t, r.mobs[i].pick) = (Act::Roam, 0, PRESS);
        assert!(until(&mut r, 1300, |r| r.mobs[i].pick == VENT && r.mobs[i].gapes()).is_some(), "in phase {phase}");
        let open = (0..200).filter(|_| {
            r.tick(&Input::default());
            r.mobs[i].gapes()
        });
        assert!(open.count() > 100, "long enough to get there");
    }
}

#[test]
fn an_arm_of_the_engine_strikes_its_lane_and_jams_on_a_boulder() {
    let (mut r, i) = works();
    still(&mut r);
    // One over solid ground, and not over the ducts: it strikes there twice.
    let under = r.hunt.plant.floor;
    let solid = |x: i32| (x - 12..x + 12).all(|x| (under..under + 20).all(|y| r.world.grid.kind(x, y) == Kind::Solid));
    let lane = r.hunt.plant.arms.iter().map(|a| a.x).filter(|x| solid(*x)).min_by_key(|x| (*x as f32 - r.p.a.mid().0).abs() as i32).unwrap();
    let floor = under as f32;
    // On the lane, and beside it.
    for (off, hit) in [(0.0, true), (17.0, false)] {
        (r.p.a, r.p.safe) = (Actor::new(lane as f32 + off, floor, 8, 14), 0);
        let hp = r.p.hp;
        told(&mut r, i, PRESS);
        assert!(until(&mut r, 30, |r| r.p.hp < hp).is_none(), "it warns first");
        assert_eq!(until(&mut r, 40, |r| r.p.hp < hp - 5.0).is_some(), hit, "{off} from the middle");
        until(&mut r, 200, |r| r.hunt.plant.arms.iter().all(|a| a.act == Press::Idle && a.out == 0.0));
    }
    r.p.a = Actor::new(lane as f32 + 17.0, floor, 8, 14);
    r.mobs[i].flinch = 0;
    drop_prop(&mut r, Prop::Boulder, lane as f32, floor - 10.0);
    until(&mut r, 30, |_| false);
    told(&mut r, i, PRESS);
    assert!(until(&mut r, 90, |r| r.mobs[i].act == Act::Stagger).is_some());
    assert!(r.hunt.plant.arms.iter().any(|a| matches!(a.act, Press::Jam(_))) && r.mobs[i].gapes());
}

/// Puts out the loose flames around a grate.
fn douse(r: &mut Run, x: i32, floor: i32) {
    for (x, y) in (x - 90..x + 90).flat_map(|x| (floor - 120..floor + 8).map(move |y| (x, y))) {
        if r.world.grid.mat(x, y) == FIRE {
            r.world.grid.set_mat(x, y, EMPTY);
        }
    }
}

#[test]
fn the_engine_lets_flames_up_and_shocks_a_wet_floor() {
    let (mut r, i) = works();
    still(&mut r);
    let floor = r.hunt.plant.floor as f32;
    let x = r.mobs[i].a.mid().0;
    let jet = r.hunt.plant.jets.iter().map(|j| j.0 as f32).find(|j| *j < x).unwrap();
    for (off, hit) in [(0.0, true), (17.0, false)] {
        (r.p.a, r.p.safe) = (Actor::new(jet - off, floor, 8, 14), 0);
        r.p.status = Status::default();
        let hp = r.p.hp;
        told(&mut r, i, JETS);
        assert!(until(&mut r, 36, |r| r.p.hp < hp).is_none(), "it warns first");
        assert_eq!(until(&mut r, 60, |r| r.p.hp < hp - 10.0).is_some(), hit, "{off} from the grate");
        until(&mut r, 120, |r| r.hunt.plant.jets.iter().all(|j| j.1 == 0));
        // A flame that is still licking about would singe who stands there next.
        douse(&mut r, jet as i32, floor as i32);
    }
    // The pipes wet the floor, but not what is under a ledge.
    for (off, hit) in [(18.0, true), (54.0, false)] {
        r.p.a = Actor::new(jet - off, floor, 8, 14);
        r.p.status = Status::default();
        until(&mut r, 60, |_| false);
        told(&mut r, i, SPARK);
        assert_eq!(until(&mut r, 125, |r| r.p.status.shock > 0).is_some(), hit, "a shock {off} from the grate");
        until(&mut r, 300, |r| r.mobs[i].act == Act::Roam);
    }
}

#[test]
fn the_hall_of_the_engine_stops_when_it_dies() {
    let (mut r, i) = works();
    r.mobs[i].phase = 2;
    r.mobs[i].hp = r.mobs[i].max_hp * 0.2;
    told(&mut r, i, HOUNDS);
    until(&mut r, 60, |_| false);
    assert!(r.mobs.iter().any(|m| m.kind == Foe::Hound && m.thrall));
    told(&mut r, i, JETS);
    until(&mut r, 50, |_| false);
    assert!(r.hunt.plant.jets.iter().any(|j| j.1 != 0));
    r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
    until(&mut r, 30, |_| false);
    assert!(r.mobs.is_empty() && r.exit_open());
    let out: Vec<_> = r.hunt.plant.arms.iter().map(|a| a.foot()).collect();
    until(&mut r, 200, |_| false);
    assert!(r.hunt.plant.jets.iter().all(|j| j.1 == 0) && r.hunt.plant.pour == 0);
    assert_eq!(out, r.hunt.plant.arms.iter().map(|a| a.foot()).collect::<Vec<_>>());
    // Nobody is hurt by what is left of it. Some of that lies about nearby.
    r.p.status = Status::default();
    let hp = r.p.hp;
    let x = r.hunt.plant.middle().unwrap().0;
    for x in r.hunt.plant.jets.iter().map(|j| j.0).filter(|j| (j - x).abs() > 120).collect::<Vec<_>>() {
        r.p.a = Actor::new(x as f32, r.hunt.plant.floor as f32, 8, 14);
        r.world.focus(x as f32, r.p.a.y);
        until(&mut r, 60, |_| false);
    }
    assert!(hp - r.p.hp < 5.0, "lost {}", hp - r.p.hp);
    // From the side it came in by, over what is left of it.
    let (ax, _, aw, _) = r.world.floor.arena().unwrap();
    let (x, y) = r.world.floor.exit_pos();
    let door = if x > ax + aw / 2 { ax + 30 } else { ax + aw - 30 };
    r.p.a = Actor::new(door as f32, y as f32, 8, 14);
    walks_out(r);
}

// ----------------------------------------------------------------- how they compare

/// The bot against both bosses of a floor, in their halls: how long it took,
/// and how much health of what a player has by then. `SEEDS` and `ONLY` (a
/// floor) keep it short. A boss's health is cut by what blows have grown to.
#[test]
#[ignore]
fn pairs() {
    let env = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u32>().ok());
    let seeds = env("SEEDS").unwrap_or(3);
    for (depth, power, health) in [(1, 0.8, 75.0), (3, 1.5, 120.0), (5, 3.0, 170.0)] {
        if env("ONLY").is_some_and(|d| d != depth) {
            continue;
        }
        for &kind in bosses_of(depth as i32) {
            let mut all = [0.0; 3];
            let mut by = std::collections::BTreeMap::new();
            for class in [Class::Sword, Class::Spear, Class::Hammer, Class::Bow, Class::Staff] {
                print!("{kind:?} {class:?}:");
                for n in 0..seeds {
                    let mut r = den(kind, n, class);
                    let mut bot = crate::bot::Bot::new(true);
                    let i = whose(&r, kind);
                    (r.mobs[i].hp, r.mobs[i].max_hp) = (r.mobs[i].hp / power, r.mobs[i].max_hp / power);
                    let (mut t, mut last, mut lost, mut left) = (0, 1.0e6, 0.0, 0.0);
                    (r.p.max_hp, r.p.hp) = (1.0e6, last);
                    while t < 60 * 200 && !r.exit_open() {
                        bot.play(&mut r);
                        let boss = r.mobs.iter().find(|m| m.kind == kind && !m.thrall);
                        left = boss.map_or(0.0, |m| m.hp / m.max_hp);
                        *by.entry(boss.map_or(String::new(), |m| format!("{:?} {}", m.act, m.pick % 10))).or_insert(0.0) += (last - r.p.hp).max(0.0) / seeds as f32 / 5.0;
                        lost += (last - r.p.hp).max(0.0);
                        last = r.p.hp;
                        t += 1;
                    }
                    let won = left == 0.0 && lost < health;
                    print!(" {}s -{lost:.0}{}", t / 60, if won { " won".into() } else if left > 0.0 { format!(" ({:.0}% left)", left * 100.0) } else { String::new() });
                    all = [all[0] + (t / 60) as f32, all[1] + lost, all[2] + won as i32 as f32];
                }
                println!();
            }
            let n = 5.0 * seeds as f32;
            println!("{kind:?}: {:.0}s, {:.0} of {health} health, {:.0}% won", all[0] / n, all[1] / n, all[2] * 100.0 / n);
            // What it was up to when it hurt.
            let by: Vec<_> = by.iter().filter(|b| *b.1 > 1.0).map(|(k, v)| format!("{k}: {v:.0}")).collect();
            println!("  {}\n", by.join(", "));
        }
    }
}
