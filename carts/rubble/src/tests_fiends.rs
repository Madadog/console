//! Tests of those below the Hollow King: how each of them fights, and what
//! can be done about it.

use crate::cells::*;
use crate::gen::*;
use crate::people::CAST;
use crate::sim::*;
use crate::tests_foes::{fill, hall, put, until};

const FIENDS: [Foe; 5] = [Foe::Reaver, Foe::Gazer, Foe::Gravecaller, Foe::Juggernaut, Foe::Stalker];

/// How often the player is hurt within `n` ticks by a foe that starts out
/// `off` cells to their left.
fn hurts(kind: Foe, off: f32, n: u32) -> u32 {
    let mut r = hall();
    put(&mut r, kind, None, 256.0 - off, if kind == Foe::Gazer { 240.0 } else { 300.0 });
    let (mut hp, mut times) = (r.p.hp, 0);
    for _ in 0..n {
        r.tick(&Input::default());
        // Bleeding goes on for a while; only blows count.
        times += (r.p.hp < hp - 3.0) as u32;
        hp = r.p.hp;
    }
    times
}

#[test]
fn all_of_them_get_at_whoever_stands_still() {
    for kind in FIENDS {
        let n = hurts(kind, 130.0, 1500);
        assert!((2..30).contains(&n), "{kind:?} got through {n} times");
    }
}

#[test]
fn whatever_they_do_shows_first() {
    for kind in FIENDS {
        let mut r = hall();
        put(&mut r, kind, None, 126.0, if kind == Foe::Gazer { 240.0 } else { 300.0 });
        let (mut hp, mut wound) = (r.p.hp, 0);
        for _ in 0..1500 {
            r.tick(&Input::default());
            wound = if r.mobs.iter().any(|m| m.act == Act::Wind) { r.ticks } else { wound };
            if r.p.hp < hp {
                assert!(wound > 0 && r.ticks - wound < 150, "{kind:?} struck out of nowhere");
            }
            hp = r.p.hp;
        }
    }
}

#[test]
fn they_live_below_the_king_and_nowhere_else() {
    assert!(CAST.iter().all(|c| c.foe.is_fiend() == (c.from > LAST_FLOOR)));
    let count = |depth| {
        let mut n = [0; FOES.len()];
        for seed in 0..6 {
            let f = Floor::new(seed, depth, FIRST);
            for t in f.rooms.iter().flat_map(|r| &r.things) {
                if let Thing::Foe(k) | Thing::Elite(k, _) = t.0 {
                    n[k as usize] += 1;
                }
            }
        }
        n
    };
    assert!(FIENDS.iter().all(|k| count(LAST_FLOOR - 1)[*k as usize] == 0));
    let deep = count(9);
    assert!(FIENDS.iter().all(|k| deep[*k as usize] > 0), "{:?}", FIENDS.map(|k| deep[k as usize]));
}

#[test]
fn a_reaver_is_out_of_breath_after_its_third_cut() {
    let mut r = hall();
    put(&mut r, Foe::Reaver, None, 236.0, 300.0);
    let mut cuts = 0;
    let mut was = Act::Roam;
    let t = until(&mut r, 600, |r| {
        let m = &r.mobs[0];
        cuts += (m.act == Act::Strike && was != Act::Strike) as u32;
        was = m.act;
        m.act == Act::Stagger
    });
    assert!(t.is_some() && cuts == 3, "{cuts} cuts, {t:?}");
}

#[test]
fn a_stare_burns_through_rock_and_a_good_blow_breaks_it() {
    let mut r = hall();
    let i = put(&mut r, Foe::Gazer, None, 176.0, 250.0);
    until(&mut r, 600, |r| r.mobs[i].act == Act::Wind).expect("never took aim");
    // A wall goes up in between while it takes aim.
    fill(&mut r, 215, 200, 10, 100, STONE);
    until(&mut r, 200, |r| r.mobs[i].act == Act::Stagger).expect("never stared");
    let left = (0..1000).filter(|i| r.world.grid.mat(215 + i % 10, 200 + i / 10) == STONE).count();
    assert!(left < 960, "{left} of 1000 cells are left");

    let mut r = hall();
    let i = put(&mut r, Foe::Gazer, None, 176.0, 250.0);
    until(&mut r, 600, |r| r.mobs[i].act == Act::Wind).unwrap();
    let hp = r.mobs[i].hp;
    r.wound(i, hp * 0.05, -10.0, 0.0);
    assert_eq!(r.mobs[i].act, Act::Wind, "a scratch put it off");
    r.wound(i, hp * 0.2, -10.0, 0.0);
    assert_eq!(r.mobs[i].act, Act::Stagger);
    // And down it comes, to where a sword gets at it.
    let y = r.mobs[i].a.y;
    until(&mut r, 60, |r| r.mobs[i].a.y > y + 20.0).expect("it stays up there");
}

#[test]
fn the_dead_fall_with_whoever_called_them_and_are_worth_nothing() {
    let mut r = hall();
    let i = put(&mut r, Foe::Gravecaller, None, 130.0, 300.0);
    until(&mut r, 900, |r| r.mobs.iter().filter(|m| m.raised()).count() >= 2).expect("nobody got up");
    for _ in 0..1500 {
        r.tick(&Input::default());
        assert!(r.mobs.iter().filter(|m| m.raised()).count() <= 5);
    }
    if !r.mobs.iter().any(|m| m.raised()) {
        until(&mut r, 900, |r| r.mobs.iter().any(|m| m.raised())).unwrap();
    }
    let (xp, kills, loot) = (r.p.xp, r.kills, r.loot.len());
    let j = r.mobs.iter().position(|m| m.raised()).unwrap();
    r.mobs[j].hp = 0.0;
    r.bury();
    assert_eq!((r.p.xp, r.kills, r.loot.len()), (xp, kills, loot));
    let i = r.mobs.iter().position(|m| m.kind == Foe::Gravecaller).unwrap_or(i);
    r.mobs[i].hp = 0.0;
    r.tick(&Input::default());
    r.tick(&Input::default());
    assert!(r.mobs.is_empty(), "{} are still up", r.mobs.len());
}

#[test]
fn a_gravecaller_steps_away_from_whoever_gets_at_it() {
    let mut r = hall();
    put(&mut r, Foe::Gravecaller, None, 236.0, 300.0);
    let t = until(&mut r, 200, |r| r.mobs.iter().any(|m| m.kind == Foe::Gravecaller && (m.a.mid().0 - 260.0).abs() > 60.0));
    assert!(t.is_some_and(|t| t < 90), "{t:?}");
}

#[test]
fn plates_stop_blades_in_front_only() {
    let took = |vx: f32, act: Act, how: Blow| {
        let mut r = hall();
        let i = put(&mut r, Foe::Juggernaut, None, 200.0, 300.0);
        (r.mobs[i].a.face, r.mobs[i].act) = (1.0, act);
        let hp = r.mobs[i].hp;
        r.wound_by(i, 10.0, vx, 0.0, how);
        hp - r.mobs[i].hp
    };
    let front = took(-50.0, Act::Roam, Blow::Blade);
    assert!(took(50.0, Act::Roam, Blow::Blade) > 3.0 * front);
    assert!(took(-50.0, Act::Roam, Blow::Rubble) > 3.0 * front);
    assert!(took(-50.0, Act::Stagger, Blow::Blade) > 5.0 * front);
}

#[test]
fn a_juggernaut_goes_through_walls_but_not_through_everything() {
    let mut r = hall();
    let i = put(&mut r, Foe::Juggernaut, None, 110.0, 300.0);
    until(&mut r, 900, |r| r.mobs[i].act == Act::Wind).expect("never set out");
    fill(&mut r, 170, 240, 8, 60, STONE);
    until(&mut r, 200, |r| r.mobs[i].a.x > 190.0).unwrap_or_else(|| panic!("one wall stopped it: {:?} at {}", r.mobs[i].act, r.mobs[i].a.x));

    let mut r = hall();
    let i = put(&mut r, Foe::Juggernaut, None, 110.0, 300.0);
    until(&mut r, 900, |r| r.mobs[i].act == Act::Wind).unwrap();
    fill(&mut r, 170, 240, 8, 60, BEDROCK);
    until(&mut r, 200, |r| r.mobs[i].act == Act::Stagger).expect("it did not even notice");
    assert!(r.mobs[i].a.x < 170.0);
}

#[test]
fn a_stalker_shows_when_it_strikes_when_it_is_hurt_and_when_it_is_wet() {
    let mut r = hall();
    let i = put(&mut r, Foe::Stalker, None, 100.0, 300.0);
    r.tick(&Input::default());
    assert!(r.mobs[i].veiled());
    until(&mut r, 400, |r| r.mobs[i].act == Act::Wind).expect("never struck");
    assert!(!r.mobs[i].veiled());
    until(&mut r, 400, |r| r.mobs[i].veiled()).expect("never went away again");
    r.wound(i, 1.0, 10.0, 0.0);
    assert!(!r.mobs[i].veiled());
    until(&mut r, 400, |r| r.mobs[i].veiled()).unwrap();
    r.mobs[i].a.wet = 5;
    assert!(!r.mobs[i].veiled());
}
