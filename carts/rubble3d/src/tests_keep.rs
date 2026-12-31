//! A run that is taken up again is as it was left.

use crate::arms::*;
use crate::cells::*;
use crate::foes::*;
use crate::keep::*;
use crate::maths::*;
use crate::run::*;
use crate::save::Kept;
use crate::stuff::*;

fn pack(r: &Run) -> Vec<u8> {
    let mut p = Packer::new(r);
    while !p.go_on(&r.site.w, 16) {}
    p.finish()
}

/// By way of a file and back.
fn again(r: &Run) -> (Run, usize) {
    let b = pack(r);
    let n = b.len();
    let mut h = r.hero.clone();
    h.realm.note(r.chart());
    let k = Kept { run: Some((r.seed, r.depth, h)), place: Some(b), ..Default::default() };
    let file = k.write();
    assert!(file.len() <= 65536);
    let k = Kept::read(&file).unwrap();
    let (seed, depth, h) = k.run.unwrap();
    let past = Past::open(&k.place.unwrap()).expect("it should be readable");
    (Run::as_left(h, depth, seed, crate::gen::build(depth, seed), Some(&past)), n)
}

fn unlike(a: &Run, b: &Run) -> usize {
    a.site.w.mat.iter().zip(&b.site.w.mat).filter(|(a, b)| a != b && !is(**a, F_GAS)).count()
}

#[test]
fn a_run_goes_on_from_where_it_was_left() {
    for (depth, seed) in [(2, 77), (0, crate::atlas::within(3, crate::atlas::HOME))] {
        let mut r = Run::new(Class::Sword, seed);
        if depth != 1 {
            r = Run::at(crate::player::Hero::new(Class::Sword), depth, seed);
        }
        // Some digging, some dead, and a walk.
        let me = r.me.p;
        for k in 0..6 {
            r.site.dig(me + V3::looking(k as f32, 0.0) * 14.0 + V3::UP * 4.0, 6.0, 3);
        }
        r.site.boom(me + v3(20.0, 5.0, 0.0), 15.0, 5.0, false, 3);
        r.pay_out(me + v3(9.0, 6.0, 9.0), 40);
        r.hero.hp = 61.0;
        r.hero.gold = 123;
        for i in 0..r.foes.len().min(9) {
            if i % 2 == 0 {
                r.strike(i, 1e6, V3::ZERO, Blow::Edge);
            } else {
                r.strike(i, 3.0, V3::ZERO, Blow::Edge);
            }
        }
        for t in 0..500 {
            r.hero.hp = r.hero.hp.max(50.0);
            r.tick(&Input { ahead: (t < 60) as u32 as f32, yaw: 1.0, ..Default::default() });
        }
        let (b, n) = again(&r);
        let off = unlike(&r, &b);
        eprintln!("depth {depth}: {n} bytes, {off} cells differ, {} foes", r.foes.len());
        assert!((b.me.p - r.me.p).len() < 0.1 && (b.yaw - r.yaw).abs() < 0.01);
        assert_eq!((b.hero.hp, b.hero.gold, b.hero.kills), (r.hero.hp, r.hero.gold, r.hero.kills));
        assert_eq!(b.foes.len(), r.foes.len());
        for (a, b) in r.foes.iter().zip(&b.foes) {
            assert_eq!((a.id, a.kind, a.great, a.elite), (b.id, b.kind, b.great, b.elite));
            assert!((a.hp - b.hp).abs() < 0.01 && (a.a.p - b.a.p).len() < 3.1 && a.awake == b.awake, "{:?}", a.kind);
        }
        assert_eq!(b.drops.len(), r.drops.len());
        assert!(off < 60, "{off} cells are not as they were");
        // And it can be kept once more.
        let (c, _) = again(&b);
        assert!(unlike(&b, &c) < 60);
    }
}

#[test]
fn what_falls_falls_on_and_what_swings_hangs() {
    let mut r = Run::at(crate::player::Hero::new(Class::Sword), 1, 5);
    let me = cell(r.me.p + v3(0.0, 24.0, 0.0));
    let mut piece = Vec::new();
    for x in 0..10 {
        for y in 0..10 {
            for z in 0..10 {
                piece.push(([me[0] + x, me[1] + y, me[2] + z], BRICK));
            }
        }
    }
    r.site.bodies.add(crate::bodies::Body::from_world(&piece));
    let (mut b, _) = again(&r);
    let near = |r: &Run| (0..1000).filter(|&n| r.site.w.get(piece[n].0) == BRICK).count();
    assert!(near(&b) > 700, "{}", near(&b));
    for _ in 0..30 {
        b.site.tick();
    }
    assert!(near(&b) < 700, "it hangs in the air");
}

#[test]
fn a_spoilt_place_is_made_afresh() {
    let r = Run::at(crate::player::Hero::new(Class::Sword), 1, 5);
    let mut b = pack(&r);
    assert!(Past::open(&b).is_some());
    let n = b.len() / 2;
    b[n] ^= 4;
    assert!(Past::open(&b).is_none());
    assert!(Past::open(&[]).is_none());
}
