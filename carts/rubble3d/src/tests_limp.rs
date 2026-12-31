//! Limp bodies, and hanging on.

use crate::arms::Class;
use crate::cells::*;
use crate::foes::{Kind, *};
use crate::hang::Grip;
use crate::maths::*;
use crate::run::*;
use crate::stuff::*;
use crate::tests::*;

/// The widest that any hinge gapes.
fn gape(r: &Run) -> f32 {
    let b = &r.site.bodies;
    b.hinges.iter().filter_map(|h| {
        let a = match h.a {
            Some(a) => b.get(a)?.outward(h.pa),
            None => h.pa,
        };
        Some((b.get(h.b)?.outward(h.pb) - a).len())
    }).fold(0.0, f32::max)
}

#[test]
fn the_dead_hang_together_and_come_to_rest() {
    for kind in [Kind::Skeleton, Kind::Brute, Kind::Imp, Kind::Archer] {
        let mut r = field(Class::Sword);
        r.me.p = v3(40.0, 10.01, 40.0);
        let mut f = Foe::new(kind, v3(100.0, 10.01, 100.0), 0.7, 9, 1);
        f.awake = true;
        r.foes.push(f);
        r.strike(0, 9999.0, v3(60.0, 20.0, 0.0), Blow::Shot);
        r.site.bodies.hinges.iter().for_each(|h| assert!(h.a.is_some()));
        let n = r.site.bodies.list.len();
        assert!(n >= 4, "{kind:?} is only {n} parts");
        let mut worst: f32 = 0.0;
        let mut t = 0;
        while !r.site.bodies.list.is_empty() && t < 900 {
            r.site.tick();
            t += 1;
            worst = worst.max(gape(&r));
        }
        eprintln!("{kind:?}: {n} parts, gape {worst:.2}, {t} ticks");
        assert!(worst < 3.0, "{kind:?} comes apart by {worst}");
        assert!(t < 900, "{kind:?} never lies still");
    }
}

#[test]
fn a_blast_knocks_one_over_and_it_gets_up() {
    let mut r = field(Class::Sword);
    r.me.p = v3(40.0, 10.01, 40.0);
    let mut f = Foe::new(Kind::Skeleton, v3(100.0, 10.01, 100.0), 0.0, 9, 1);
    f.hp = 500.0;
    f.most = 500.0;
    r.foes.push(f);
    r.tick = 10;
    r.strike(0, 100.0, v3(70.0, 60.0, 0.0), Blow::Boom);
    let (mut lay, mut far): (u32, f32) = (0, 0.0);
    for _ in 0..400 {
        r.foes_act();
        r.site.tick();
        r.tick += 1;
        lay += r.foes[0].limp.lies() as u32;
        far = far.max(r.foes[0].a.p.x);
    }
    assert!((45..=260).contains(&lay), "lay for {lay} ticks");
    let f = &r.foes[0];
    assert!(!f.limp.lies() && f.hp > 300.0 && far > 103.0, "{:?} {}", f.a.p, f.hp);
    assert!(r.site.bodies.list.iter().all(|b| !b.live));
}

/// A chain from a roof over an empty field, with something at its end.
fn hung(lamp: bool) -> Run {
    let mut r = field(Class::Sword);
    fill(&mut r.site.w, [60, 90, 60], [140, 96, 140], ROCK);
    fill(&mut r.site.w, [58, 10, 58], [62, 96, 62], ROCK);
    fill(&mut r.site.w, [99, 20, 99], [101, 91, 101], CHAIN);
    if lamp {
        fill(&mut r.site.w, [97, 16, 97], [103, 20, 103], IRON);
    }
    r.site.w.begin();
    r
}

fn act(r: &mut Run, i: &Input) {
    r.act(i);
    r.site.tick();
    r.tick += 1;
}

#[test]
fn a_chain_is_climbed_swung_and_left() {
    for lamp in [false, true] {
        let mut r = hung(lamp);
        r.yaw = 0.0;
        r.me.p = v3(100.0, 24.0, 103.0);
        r.me.ground = false;
        act(&mut r, &Input { jump: true, ..Default::default() });
        assert!(matches!(r.tricks.grip, Some(Grip::Swing(..))), "{:?}", r.tricks.grip);
        let mut worst: f32 = 0.0;
        for _ in 0..150 {
            act(&mut r, &Input { jump: true, ..Default::default() });
            worst = worst.max(gape(&r));
        }
        assert!(r.hangs());
        assert!(r.me.p.y > 68.0, "only got to {}", r.me.p.y);
        // Down a bit, and to and fro.
        for _ in 0..30 {
            act(&mut r, &Input { ahead: -1.0, ..Default::default() });
        }
        let mut far: f32 = 0.0;
        for t in 0..420 {
            let k = if t % 170 < 85 { 1.0 } else { -1.0 };
            act(&mut r, &Input { side: k, ..Default::default() });
            far = far.max((r.me.p.x - 100.0).abs());
            worst = worst.max(gape(&r));
        }
        eprintln!("lamp {lamp}: swung {far:.1}, gape {worst:.2}");
        assert!(r.hangs(), "lost hold");
        assert!(far > if lamp { 6.0 } else { 9.0 }, "hardly swings: {far}");
        assert!(worst < 3.5, "stretched by {worst}");
        act(&mut r, &Input { ahead: 1.0, jump: true, ..Default::default() });
        assert!(!r.hangs() && r.me.v.y > 20.0);
        // It comes to rest just as it was.
        for _ in 0..3000 {
            r.site.tick();
            if r.site.bodies.list.is_empty() {
                break;
            }
        }
        assert!(r.site.bodies.list.is_empty(), "still swings");
        for y in 24..90 {
            assert_eq!(r.site.w.get([100, y, 100]), CHAIN, "a gap at {y}");
        }
    }
}

#[test]
fn a_swinging_chain_can_be_cut_and_walked_through() {
    let mut r = hung(false);
    r.yaw = 0.0;
    fill(&mut r.site.w, [99, 12, 99], [101, 20, 101], CHAIN);
    r.me.p = v3(100.0, 10.01, 120.0);
    r.me.ground = true;
    let z = r.me.p.z;
    for _ in 0..70 {
        act(&mut r, &Input { ahead: 1.0, ..Default::default() });
    }
    assert!((r.me.p.z - z).abs() > 40.0, "stopped by a chain at {:?}", r.me.p);
    let n = r.site.bodies.list.len();
    assert!(n > 0);
    r.site.slice(v3(100.0, 50.0, 110.0), v3(0.0, 0.0, -1.0), V3::UP, 30.0, 2);
    for _ in 0..90 {
        r.site.tick();
    }
    assert!(r.site.w.get([100, 88, 100]) == CHAIN || r.site.bodies.list.iter().any(|b| b.pos.y > 60.0), "the upper part is gone");
    assert!(r.site.w.get([100, 30, 100]) != CHAIN && !r.site.bodies.list.iter().any(|b| b.pos.y > 25.0 && b.pos.y < 45.0), "the lower part still hangs");
}

#[test]
fn vines_are_climbed_over_the_top() {
    let mut r = field(Class::Sword);
    fill(&mut r.site.w, [80, 10, 60], [120, 60, 90], ROCK);
    fill(&mut r.site.w, [90, 12, 90], [110, 60, 91], VINE);
    r.site.w.begin();
    r.yaw = 0.0;
    r.me.p = v3(100.0, 10.01, 95.0);
    r.me.ground = true;
    act(&mut r, &Input { jump: true, ..Default::default() });
    assert_eq!(r.tricks.grip, Some(Grip::Still));
    
    for _ in 0..160 {
        act(&mut r, &Input { jump: true, ahead: 1.0, ..Default::default() });
        if r.me.p.y > 59.0 && r.me.p.z < 88.0 {
            break;
        }
    }
    assert!(r.me.p.y > 59.0, "got to {:?}", r.me.p);
}
