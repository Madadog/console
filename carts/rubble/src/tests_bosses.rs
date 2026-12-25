//! Tests of the glutton, the worm and the engine, and of how the bosses that
//! share a floor compare.

use crate::cells::*;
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
    let mut r = Run::new(seed, class);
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
    r.mobs.iter().position(|m| m.kind == kind).unwrap()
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
                        let boss = r.mobs.iter().find(|m| m.kind == kind);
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
