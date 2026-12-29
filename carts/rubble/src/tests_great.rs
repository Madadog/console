//! Tests of the great ones: the larger foes of `great.rs`.

use crate::art;
use crate::cells::*;
use crate::gen::*;
use crate::great::{odds, of};
use crate::sim::*;
use crate::tests_foes::{fill, hall, until};

fn greats() -> impl Iterator<Item = Foe> {
    FOES.into_iter().filter(|&k| of(k).is_some())
}

fn put(r: &mut Run, kind: Foe, x: f32, y: f32) -> usize {
    let mut m = Mob::great(kind, r.depth, x, y);
    m.awake = true;
    r.mobs.push(m);
    r.mobs.len() - 1
}

/// A hall with the ground they need, and how high it is.
fn ground(kind: Foe) -> (Run, f32) {
    let mut r = hall();
    let m = match kind {
        Foe::Burrower => ROCK,
        Foe::Skate => SAND,
        _ => return (r, 300.0),
    };
    fill(&mut r, 20, 280, 472, 20, m);
    r.p.a = Actor::new(256.0, 280.0, 8, 14);
    (r, 280.0)
}

#[test]
fn whoever_hunts_has_a_larger_one() {
    for kind in FOES {
        let Some(g) = of(kind) else {
            assert!(!Mob::great(kind, 3, 0.0, 0.0).great, "{kind:?} has none, and is an ordinary one");
            continue;
        };
        assert!(!kind.is_boss() && !kind.tame());
        let k = kit(kind);
        let m = Mob::great(kind, 3, 0.0, 0.0);
        assert!(m.great && m.elite.is_none() && m.name() == g.name && g.name != kind.name());
        assert!(g.w * g.h * 2 >= k.w * k.h * 3, "{kind:?} is no larger");
        assert!(m.max_hp >= k.hp * toughness(3) * 1.5 && m.bite() > 1.1, "{kind:?} is no stronger");
        // Its pictures are its own, and there is one for each of its kin's.
        let (own, kin) = (crate::art_great::foe(kind), art::foe(kind));
        assert_eq!(own.len(), kin.len(), "{kind:?}");
        let area = |p: &[art::Pic]| p.iter().map(|p| p.px.iter().filter(|c| **c >> 24 > 0).count()).max().unwrap();
        assert!(area(&own) * 4 > area(&kin) * 5, "{kind:?} is drawn no larger");
        assert!(own[0].px != kin[0].px);
        assert!(own.iter().all(|p| p.w >= g.w - 6 && p.h >= g.h / 2), "{kind:?} has a picture too small for it");
    }
    assert!(greats().count() >= 30);
}

#[test]
fn every_great_one_hurts_and_can_be_killed() {
    let one = |kind: Foe| {
        for depth in [2, 6] {
            let (mut r, feet) = ground(kind);
            r.depth = depth;
            put(&mut r, kind, 180.0, feet);
            r.mobs[0].hp *= 40.0;
            r.mobs[0].max_hp *= 40.0;
            let hit = until(&mut r, 1000, |r| r.p.hp < r.p.max_hp - 3.0);
            assert!(hit.is_some(), "{kind:?} never hurt the player; it is at {:?}, {:?}", r.mobs[0].a.mid(), r.mobs[0].act);
            for _ in 0..1000 {
                r.tick(&Input::default());
                for m in &r.mobs {
                    let (x, y) = m.a.mid();
                    assert!(x.is_finite() && y.is_finite() && x > 15.0 && x < 497.0 && y > 15.0 && y < if m.ghost() { 500.0 } else { 305.0 }, "{:?} at {x} {y}", m.kind);
                }
            }
            let Some(i) = r.mobs.iter().position(|m| m.great) else { continue };
            r.mobs[i].act = Act::Roam;
            r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
            until(&mut r, 8, |_| false);
            assert!(!r.mobs.iter().any(|m| m.great), "{kind:?} lives");
        }
    };
    let all: Vec<Foe> = greats().collect();
    std::thread::scope(|s| {
        for part in all.chunks(8) {
            s.spawn(move || part.iter().for_each(|k| one(*k)));
        }
    });
}

#[test]
fn a_great_one_leaves_no_mods() {
    for kind in greats() {
        let (mut r, feet) = ground(kind);
        r.depth = 4;
        let i = put(&mut r, kind, 400.0, feet);
        r.mobs[i].act = Act::Roam;
        r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
        until(&mut r, 8, |_| false);
        assert!(!r.loot.iter().any(|l| matches!(l.0, Loot::Mod(_))), "{kind:?}");
    }
}

/// Everyone the floor has, with where they stand.
fn on(f: &Floor) -> impl Iterator<Item = (Thing, i32, i32)> + '_ {
    f.rooms.iter().flat_map(|r| r.things.iter().copied()).filter(|t| matches!(t.0, Thing::Foe(_) | Thing::Elite(..) | Thing::Great(_)))
}

#[test]
fn they_come_from_the_second_floor_on_and_more_of_them_further_down() {
    let share = |depth: i32, twist: Twist| {
        let (mut n, mut large) = (0, 0);
        for seed in 0..36 {
            let biome = if depth == 1 { Biome::Keep } else { BIOMES[seed as usize % BIOMES.len()] };
            for (t, ..) in on(&Floor::new(seed, depth, Route { biome, twist })) {
                n += 1;
                large += matches!(t, Thing::Great(_)) as i32;
            }
        }
        large as f32 / n as f32
    };
    assert_eq!((share(1, Twist::Plain), share(4, Twist::Proud)), (0.0, 0.0));
    let (two, six) = (share(2, Twist::Plain), share(6, Twist::Plain));
    println!("{two} of those on the second floor, {six} of those on the sixth");
    assert!(two > 0.02 && six > two * 1.4 && six < 0.3, "{two} {six}");
    assert!((2..12).all(|d| odds(Twist::Plain, d) <= 32));
}

#[test]
fn they_have_room_where_they_stand() {
    let mut n = 0;
    for seed in 0..27 {
        let mut r = Run::on(Floor::new(seed, 5, Route { biome: BIOMES[seed as usize % BIOMES.len()], twist: Twist::Plain }), Class::Sword);
        let all: Vec<_> = on(&r.world.floor).filter_map(|(t, x, y)| if let Thing::Great(k) = t { Some((k, x, y)) } else { None }).collect();
        for (k, x, y) in all {
            r.world.focus(x as f32, y as f32 - 10.0);
            let m = Mob::great(k, 5, x as f32, y as f32);
            // Those lie in the ground until someone comes.
            if m.ghost() || matches!(k, Foe::Burrower | Foe::Skate | Foe::Wight | Foe::Lurker | Foe::Scarab) {
                continue;
            }
            let (cx, cy) = m.a.cell();
            let g = &r.world.grid;
            // Their feet may be in a slope, or their backs in a rough ceiling.
            let up = if matches!(k, Foe::Spider | Foe::Sentry) { 4 } else { 0 };
            let inside = (m.a.w * up..m.a.w * (m.a.h - 5)).filter(|i| {
                let (x, y) = (cx + i % m.a.w, cy + i / m.a.w);
                g.inside(x, y) && g.kind(x, y) == Kind::Solid && g.mat(x, y) != BEAM && m.a.blocks(g, x, y)
            });
            let inside = inside.count();
            assert!(inside == 0, "seed {seed}: {k:?} at {x} {y} is {inside} cells into a wall");
            n += 1;
        }
    }
    assert!(n > 60, "{n}");
}

// ---------------------------------------------------------------- their tricks

/// The most shots in the air at once while it is at it.
fn volley(kind: Foe, great: bool) -> usize {
    let mut r = hall();
    r.p.a = Actor::new(330.0, 300.0, 8, 14);
    let m = if great { Mob::great(kind, 1, 190.0, 300.0) } else { Mob::new(kind, None, 1, 190.0, 300.0) };
    r.mobs.push(m);
    r.mobs[0].awake = true;
    let mut most = 0;
    until(&mut r, 500, |r| {
        most = most.max(r.shots.len());
        false
    });
    most
}

#[test]
fn those_who_shoot_shoot_more_at_once() {
    for kind in [Foe::Imp, Foe::Archer, Foe::Frost, Foe::Shaman] {
        let (one, more) = (volley(kind, false), volley(kind, true));
        assert!(more > one, "{kind:?}: {more} rather than {one}");
    }
}

#[test]
fn a_grave_ooze_comes_apart_twice() {
    let mut r = hall();
    put(&mut r, Foe::Slime, 400.0, 300.0);
    r.wound_by(0, 1e9, 0.0, 0.0, Blow::Boom);
    until(&mut r, 20, |r| r.mobs.len() == 2 && r.mobs.iter().all(|m| !m.great)).expect("two of them");
    assert!(r.mobs.iter().all(|m| m.kind == Foe::Slime && m.size == 1.5));
    until(&mut r, 60, |_| false);
    r.wound_by(0, 1e9, 0.0, 0.0, Blow::Boom);
    until(&mut r, 20, |r| r.mobs.len() == 3).expect("and each of those two more");
}

#[test]
fn a_barrow_kings_dead_go_when_he_does() {
    let mut r = hall();
    fill(&mut r, 20, 280, 472, 20, DIRT);
    r.p.a = Actor::new(256.0, 280.0, 8, 14);
    let m = Mob::great(Foe::Wight, 3, 330.0, 280.0);
    r.court(&m);
    r.mobs.push(m);
    assert_eq!(r.mobs.iter().filter(|m| m.kind == Foe::Skeleton && m.thrall).count(), 2);
    let i = r.mobs.iter().position(|m| m.great).unwrap();
    (r.mobs[i].act, r.mobs[i].pick) = (Act::Roam, 0);
    r.mobs[i].awake = true;
    r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
    until(&mut r, 30, |_| false);
    assert!(!r.mobs.iter().any(|m| m.kind == Foe::Skeleton), "they stand without him");
}

#[test]
fn a_pharaoh_gets_up_twice_and_counts_once() {
    let mut r = hall();
    r.p.a = Actor::new(460.0, 300.0, 8, 14);
    put(&mut r, Foe::Husk, 100.0, 300.0);
    for time in 0..2 {
        let hp = r.mobs[0].hp;
        r.wound(0, hp + 1.0, 0.0, 0.0);
        until(&mut r, 30, |r| r.mobs.is_empty()).expect("down");
        assert_eq!(r.kills, 0, "after {time}");
        until(&mut r, 900, |r| !r.mobs.is_empty()).expect("it gets up");
        assert!(r.mobs[0].great);
        r.p.a = Actor::new(460.0, 300.0, 8, 14);
    }
    r.wound(0, 1e4, 0.0, 0.0);
    until(&mut r, 60, |_| false);
    assert!(r.mobs.is_empty() && r.hunt.heaps.is_empty());
    assert_eq!(r.kills, 1);
}

#[test]
fn a_blow_does_not_stop_them() {
    for kind in [Foe::Skeleton, Foe::Imp, Foe::Wolf] {
        let shove = |great: bool| {
            let mut r = hall();
            let m = if great { Mob::great(kind, 1, 400.0, 300.0) } else { Mob::new(kind, None, 1, 400.0, 300.0) };
            r.mobs.push(m);
            r.wound(0, 5.0, 100.0, 0.0);
            r.mobs[0].a.vx
        };
        assert!(shove(true) < shove(false) * 0.6, "{kind:?}");
    }
}

/// How long one of each takes to kill, and what that costs, next to its lesser
/// kin: a middling player who steps back from half of what is coming.
#[test]
#[ignore]
fn bouts() {
    let bout = |kind: Foe, great: bool| {
        let (mut time, mut lost, mut left) = (0, 0.0, 0);
        const TIMES: u32 = 9;
        for seed in 0..TIMES {
            let (mut r, feet) = ground(kind);
            r.p.class = [Class::Sword, Class::Hammer, Class::Bow][seed as usize % 3];
            (r.rng, r.depth) = (Rng::new(seed), 3);
            r.p.a.x = 330.0;
            let m = if great { Mob::great(kind, 3, 200.0, feet) } else { Mob::new(kind, None, 3, 200.0, feet) };
            r.mobs.push(m);
    r.mobs[0].awake = true;
            let mut b = crate::bot::Bot::new(seed % 2 == 0);
            let mut t = 0;
            while (!r.mobs.is_empty() || !r.hunt.heaps.is_empty()) && t < 3600 {
                let hp = r.p.hp;
                b.play(&mut r);
                lost += (hp - r.p.hp).max(0.0);
                t += 1;
            }
            (time, left) = (time + t, left + !r.mobs.is_empty() as i32);
        }
        (time as f32 / TIMES as f32 / 60.0, lost / TIMES as f32, left)
    };
    let all: Vec<Foe> = greats().collect();
    std::thread::scope(|s| {
        for part in all.chunks(8) {
            s.spawn(move || {
                for &k in part {
                    let ((t, l, a), (tt, ll, aa)) = (bout(k, false), bout(k, true));
                    println!("{:15} {t:5.1}s -{l:4.0} ({a} left)   {:15} {tt:5.1}s -{ll:4.0} ({aa} left)", k.name(), of(k).unwrap().name);
                }
            });
        }
    });
}
