//! Several players in one run.

use crate::arms::*;
use crate::foes::*;
use crate::hand::*;
use crate::maths::*;
use crate::party::*;
use crate::player::Hero;
use crate::run::*;

const NONE: [Input; SEATS] = [Input { ahead: 0.0, side: 0.0, yaw: 0.0, pitch: 0.0, jump: false, dodge: false, strike: false, special: false, tool: false, swap: false, take: false, leave: false, pick: None, hold: false, away: false, first: false }; SEATS];

/// Two in the village, one next to the other.
fn two() -> Run {
    let mut r = Run::at(Hero::new(Class::Sword), 0, crate::atlas::within(3, crate::atlas::HOME));
    r.tick_all(&NONE);
    r.join(2, 77, Class::Bow);
    r.tick_all(&NONE);
    assert_eq!(r.turn_of(2), Some(1));
    assert!((r.body(1).p - r.me.p).len() < 20.0, "they arrive next to one another");
    r
}

#[test]
fn each_goes_their_own_way() {
    let mut r = two();
    let (a, b) = (r.me.p, r.body(1).p);
    let mut i = NONE;
    i[0] = Input { ahead: 1.0, yaw: 0.0, ..NONE[0] };
    i[2] = Input { ahead: 1.0, yaw: 3.1, ..NONE[0] };
    for _ in 0..30 {
        r.tick_all(&i);
    }
    let (da, db) = (r.me.p - a, r.body(1).p - b);
    assert!(da.flat().len() > 8.0 && db.flat().len() > 8.0 && da.dot(db) < 0.0, "{da:?} {db:?}");
    assert_eq!((r.hero.class, r.who(1).class, r.turn()), (Class::Sword, Class::Bow, 0));
    // Whoever leaves and comes back has what they had.
    r.face(1);
    r.hero.gold = 99;
    r.face(0);
    r.part(2);
    assert!(!r.party.is_on() && r.knows(77) == Some(Class::Bow));
    r.tick_all(&NONE);
    r.join(1, 77, Class::Hammer);
    assert_eq!((r.who(1).class, r.who(1).gold, r.hero.gold), (Class::Bow, 99, 0));
}

#[test]
fn a_foe_goes_for_whoever_is_near_and_both_learn_from_it() {
    let mut r = two();
    r.foes.clear();
    let at = r.body(1).p;
    r.me.p = r.me.p + (r.me.p - at).flat().unit() * 30.0;
    r.spawn(Kind::Husk, at + v3(6.0, 1.0, 0.0));
    r.foes.append(&mut r.fresh);
    r.foes[0].awake = true;
    let (one, two) = (r.hero.hp, r.who(1).hp);
    for _ in 0..200 {
        r.tick_all(&NONE);
        if r.who(1).hp < two {
            break;
        }
    }
    assert!(r.who(1).hp < two && r.hero.hp == one);
    r.strike(0, 1e6, V3::ZERO, Blow::Edge);
    assert!(r.hero.xp > 0.0 && r.hero.xp == r.who(1).xp);
}

#[test]
fn a_friend_gets_one_back_up() {
    let mut r = two();
    r.foes.clear();
    r.face(1);
    r.arm.safe = 0;
    r.hurt(1e6, None, "A TEST");
    r.face(0);
    assert!(!r.is_up(1) && !r.is_lost());
    let mut i = NONE;
    for _ in 0..60 {
        r.tick_all(&i);
    }
    assert!(!r.is_up(1));
    r.me.p = r.body(1).p + v3(5.0, 3.0, 0.0);
    i[0].hold = true;
    for _ in 0..RAISE + 5 {
        r.tick_all(&i);
    }
    assert!(r.is_up(1), "helped {}", r.help_of(1));
    assert!((r.who(1).hp - r.who(1).most() * 0.4).abs() < 1.0);
    // And when both are down it is over.
    for t in 0..2 {
        r.face(t);
        r.arm.safe = 0;
        r.hurt(1e6, None, "A TEST");
    }
    r.face(0);
    assert!(r.is_lost());
}

#[test]
fn one_reads_while_the_other_plays() {
    let mut r = two();
    r.face(1);
    r.hero.owed = 1;
    r.deal();
    r.face(0);
    let p = r.me.p;
    let mut i = NONE;
    i[0] = Input { ahead: 1.0, ..NONE[0] };
    for _ in 0..20 {
        r.tick_all(&i);
    }
    assert!((r.me.p - p).len() > 4.0);
    i[2].pick = Some(0);
    r.tick_all(&i);
    assert!(r.waits(1).unwrap().cards.is_none() && r.who(1).boons.iter().sum::<u8>() == 1);
    // With both reading, nothing moves.
    i[2] = Input { away: true, ..NONE[0] };
    i[0] = Input { away: true, ..NONE[0] };
    let was = r.site.w.rng;
    r.tick_all(&i);
    assert_eq!(was, r.site.w.rng);
}

/// What somebody without a plan does.
fn whims(t: u32, seat: u32) -> Input {
    let k = t / 40 + seat * 7;
    let h = crate::maths::hash(k as i32, seat as i32, 5);
    let on = |b: u32| h >> b & 3 == 0;
    Input { ahead: 1.0, side: if on(1) { 1.0 } else { 0.0 }, yaw: (h >> 4 & 63) as f32 * 0.1, pitch: -0.3, jump: on(3) && t % 9 == 0, dodge: on(5), strike: !on(7), special: on(9), tool: on(11) && t % 20 == 0, take: t % 30 == 0, pick: Some(1), ..Input::default() }
}

fn everyone(t: u32) -> [Input; SEATS] {
    std::array::from_fn(|s| whims(t, s as u32))
}

#[test]
fn whoever_joins_has_the_very_same_run() {
    for (depth, seed) in [(2, 77), (0, crate::atlas::within(3, crate::atlas::HOME))] {
        let made = crate::gen::build(depth, seed);
        let mold = Mold::of(&made);
        let mut h = Hero::new(Class::Pick);
        h.tools = vec![(Tool::Bomb, 30)];
        let mut a = Run::within(h, depth, seed, made);
        a.join(1, 5, Class::Hammer);
        for t in 0..900 {
            a.tick_all(&everyone(t));
            a.each(|r| if r.phase == Phase::Play { r.hero.hp = r.hero.most() });
            if a.leaves().is_some() {
                break;
            }
        }
        assert!(a.may_hand_on());
        let b = a.hand_on();
        println!("{} bytes", b.len());
        let (h, t) = (Hand::open(&b).unwrap(), std::time::Instant::now());
        assert!(h.take_here(&mut a, Some(&mold)).is_ok());
        println!("put back in {:?}", t.elapsed());
        // The other one had another world before.
        let mut m = crate::gen::Making::new(depth, seed, crate::gen::build(3, 5).0);
        let made = loop {
            if let Some(l) = m.go_on() {
                break l;
            }
        };
        let mold = Mold::of(&made);
        let mut b = Hand::open(&b).unwrap().take_new(made, &mold);
        assert_eq!(a.imprint(), b.imprint());
        for t in 0..400 {
            if t % 100 == 0 {
                assert!(a.site.w.mat == b.site.w.mat && a.site.w.aux == b.site.w.aux, "at {t}");
            }
            a.tick_all(&everyone(t));
            b.tick_all(&everyone(t));
            assert_eq!(a.imprint(), b.imprint(), "at {t}");
        }
    }
}

/// Whoever is a guest sees at once where their keys will take them. Mostly that
/// is where they get to.
#[test]
fn what_is_foreseen_comes_true() {
    const LATE: usize = 9;
    let mut r = Run::at(Hero::new(Class::Sword), 0, crate::atlas::within(3, crate::atlas::HOME));
    let key = |t: usize| {
        let n = |every: usize, k: u32| hash((t / every) as i32, 7, k as i32);
        Input { ahead: 1.0, side: (n(40, 1) % 3) as f32 - 1.0, yaw: (n(90, 2) % 628) as f32 / 100.0, jump: n(17, 3) % 3 == 0, dodge: t % 97 == 40, strike: n(50, 4) % 2 == 0, ..Input::default() }
    };
    let mut guesses = std::collections::VecDeque::new();
    let (mut near, mut all, mut idle, mut off) = (0, 0, 0.0, 0.0);
    for t in 0..900 {
        if t > 60 {
            let keys: Vec<Input> = (t..t + LATE).map(key).collect();
            let print = r.imprint();
            if let Some(a) = r.foresee(keys.iter()) {
                guesses.push_back((t + LATE, a.me.p, r.me.p));
            }
            assert_eq!(print, r.imprint(), "looking ahead changed something");
        }
        while guesses.front().is_some_and(|g| g.0 <= t) {
            let (_, p, was) = guesses.pop_front().unwrap();
            all += 1;
            near += ((p - r.me.p).len() < 2.0) as i32;
            (off, idle) = (off + (p - r.me.p).len(), idle + (was - r.me.p).len());
        }
        let mut inp: [Input; SEATS] = Default::default();
        inp[0] = key(t);
        r.hero.hp = r.hero.most();
        r.tick_all(&inp);
    }
    println!("{near} of {all}, off by {} instead of {}", off / all as f32, idle / all as f32);
    assert!(near * 10 > all * 7 && off * 4.0 < idle);
}
