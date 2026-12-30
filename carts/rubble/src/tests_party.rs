//! Several people in one run.

use crate::bot::{Bot, Choice};
use crate::cells::*;
use crate::party::*;
use crate::sim::*;

/// A run at home with so many players, side by side.
fn together(seed: u32, n: usize) -> Run {
    let mut r = Run::new(seed, Class::Sword);
    for s in 1..n {
        r.join(s, s as u32 * 77, CLASSES[s * 2 % CLASSES.len()]);
    }
    r
}

fn still() -> [Input; SEATS] {
    [Input::default(); SEATS]
}

/// Lets a bot in every seat play for a tick.
fn play(r: &mut Run, bots: &mut [Bot], raise: bool) {
    let mut inp = still();
    let mut deeds = Vec::new();
    for t in r.turns() {
        r.face(t);
        let s = r.party.seat;
        match r.state {
            State::Play => {
                inp[s] = bots[s].think(r);
                if raise && r.fallen().is_some() {
                    inp[s] = Input { hold: true, ..Input::default() };
                }
            }
            State::Choose(_) => deeds.push((s, match bots[s].choose(r) {
                Choice::Take(k) => Deed::Take(k),
                Choice::Leave => Deed::Leave,
            })),
            State::Map => deeds.push((s, Deed::Leave)),
            _ => {}
        }
    }
    r.face(0);
    for (s, d) in deeds {
        if !r.act(s, d) && !r.act(s, Deed::Leave) {
            r.act(s, Deed::Take(0));
        }
    }
    r.tick_all(&inp);
}

fn health(r: &mut Run, seat: usize, hp: f32) {
    let t = r.turn_of(seat).unwrap();
    r.face(t);
    r.p.hp = hp;
    r.p.safe = if hp > 0.0 { r.p.safe } else { 0 };
    r.face(0);
}

fn state(r: &Run, seat: usize) -> State {
    r.whereabouts(r.turn_of(seat).unwrap()).1
}

#[test]
fn everyone_moves_by_their_own_keys() {
    let mut r = together(3, 3);
    for _ in 0..30 {
        r.tick_all(&still());
    }
    let at = |r: &Run, s: usize| r.whereabouts(r.turn_of(s).unwrap()).0.a.mid().0;
    let was = [0, 1, 2].map(|s| at(&r, s));
    let mut inp = still();
    (inp[1].walk, inp[2].walk) = (1, -1);
    for _ in 0..30 {
        r.tick_all(&inp);
    }
    assert!((at(&r, 0) - was[0]).abs() < 2.0);
    assert!(at(&r, 1) > was[1] + 15.0 && at(&r, 2) < was[2] - 15.0);
    assert_eq!(r.party.seat, 0, "the first player is in place between ticks");
}

/// All that is sent is what people press, so two copies must never part,
/// whoever's eyes each is seen through between ticks.
#[test]
fn two_copies_go_the_same_way() {
    std::thread::scope(|s| {
        for seed in 0..4u32 {
            s.spawn(move || {
                let run = |eyes: usize| {
                    let mut r = together(seed * 7 + 1, 2);
                    let mut bots: Vec<Bot> = (0..SEATS).map(|_| Bot::new(true)).collect();
                    let mut all = Vec::new();
                    for t in 0..60 * 50 {
                        if t == 700 {
                            r.join(3, 5, Class::Hammer);
                        }
                        if t == 1500 {
                            r.part(1);
                        }
                        if t == 2200 {
                            r.join(2, 77, Class::Bow);
                        }
                        r.face(0);
                        play(&mut r, &mut bots, true);
                        all.push(r.imprint());
                        r.face(r.turn_of(eyes).unwrap_or(0));
                    }
                    all
                };
                let (a, b) = (run(0), run(3));
                assert_eq!(a.iter().zip(&b).position(|(a, b)| a != b), None);
            });
        }
    });
}

#[test]
fn a_friend_who_holds_on_brings_the_fallen_back() {
    let mut r = together(5, 2);
    for _ in 0..90 {
        r.tick_all(&still());
    }
    r.mobs.clear();
    health(&mut r, 1, 0.0);
    r.tick_all(&still());
    assert_eq!(state(&r, 1), State::Dead);
    assert!(!r.is_lost());
    // Not by itself, and not by letting go halfway.
    let mut hold = still();
    hold[0].hold = true;
    for k in 0..RAISE * 3 {
        r.mobs.clear();
        r.tick_all(&if k / (RAISE / 2) % 2 == 0 { hold } else { still() });
        assert_eq!(state(&r, 1), State::Dead, "after {k}");
    }
    let at = r.whereabouts(r.turn_of(1).unwrap()).0.a;
    for _ in 0..RAISE * 2 {
        // Wherever the body has rolled to.
        (r.p.a.x, r.p.a.y) = (at.x, r.p.a.y);
        r.mobs.clear();
        r.tick_all(&hold);
    }
    assert_eq!(state(&r, 1), State::Play);
    let p = r.whereabouts(r.turn_of(1).unwrap()).0;
    assert!(p.hp > p.max_hp * 0.3 && p.hp < p.max_hp * 0.6, "{} of {}", p.hp, p.max_hp);
}

#[test]
fn it_is_over_once_nobody_is_left() {
    let mut r = together(5, 2);
    r.tick_all(&still());
    health(&mut r, 0, 0.0);
    r.tick_all(&still());
    assert_eq!((state(&r, 0), r.is_lost()), (State::Dead, false));
    health(&mut r, 1, 0.0);
    r.tick_all(&still());
    assert!(r.is_lost());
    for _ in 0..200 {
        r.tick_all(&still());
    }
}

#[test]
fn nobody_leaves_the_window() {
    let mut r = together(9, 2);
    let mut inp = still();
    (inp[0].walk, inp[1].walk) = (-1, 1);
    let mut furthest = 0.0f32;
    for t in 0..60 * 40 {
        for s in 0..2 {
            inp[s].jump = t % 40 == 0;
            inp[s].jump_held = t % 40 < 20;
            health(&mut r, s, 60.0);
        }
        if t == 60 * 20 {
            inp[0].walk = 0;
        }
        r.tick_all(&inp);
        let g = &r.world.grid;
        for t in r.turns() {
            let (x, y) = r.whereabouts(t).0.a.cell();
            assert!(g.holds(x, y, x + 8, y + 14, 150), "{x} {y} in {} {}", g.x0, g.y0);
        }
        let x = [0, 1].map(|t| r.whereabouts(t).0.a.x);
        furthest = furthest.max((x[0] - x[1]).abs());
    }
    assert!(furthest > 400.0, "{furthest}");
}

/// The others go on while someone reads their cards, and nothing hurts whoever
/// does.
#[test]
fn choosing_holds_nobody_up() {
    let mut r = together(5, 2);
    r.face(1);
    r.p.picks = 1;
    r.next_boon();
    r.face(0);
    let mut inp = still();
    inp[0].walk = 1;
    let (x, ticks) = (r.p.a.x, r.ticks);
    for _ in 0..40 {
        r.tick_all(&inp);
    }
    assert!(r.p.a.x > x + 20.0 && r.ticks >= ticks + 40);
    assert!(matches!(state(&r, 1), State::Choose(_)));
    r.face(1);
    let was = r.p.hp;
    r.hurt(20.0, 0.0, 0.0);
    assert_eq!(r.p.hp, was);
    r.face(0);
    assert!(r.act(1, Deed::Take(0)));
    assert_eq!(r.whereabouts(1).0.boons.len(), 1);
    assert_eq!((state(&r, 1), r.p.boons.len()), (State::Play, 0));
}

#[test]
fn whoever_comes_back_has_what_they_had() {
    let mut r = together(5, 2);
    r.face(1);
    r.p.gold = 123;
    let class = r.p.class;
    r.face(0);
    r.part(1);
    assert!(!r.party.is_on() && r.world.grid.n == N);
    for _ in 0..30 {
        r.tick(&Input::default());
    }
    r.join(2, 77, Class::Bow);
    assert_eq!(r.world.grid.n, RING);
    assert_eq!((r.whereabouts(1).0.gold, r.whereabouts(1).0.class), (123, class));
    r.join(1, 78, Class::Bow);
    assert_eq!((r.whereabouts(2).0.gold, r.whereabouts(2).0.class), (0, Class::Bow));
}

/// What is there stays there when the window gets wider, and narrower again.
#[test]
fn a_wider_window_changes_nothing() {
    let mut r = Run::new(4, Class::Sword);
    for _ in 0..120 {
        r.tick(&Input::default());
    }
    let look = |r: &Run| {
        let (x, y) = r.p.a.cell();
        (0..300 * 200).map(|i| r.world.grid.mat(x - 150 + i % 300, y - 100 + i / 300)).filter(|m| info(*m).kind == Kind::Solid).count()
    };
    let (was, bodies) = (look(&r), r.world.stats().0);
    r.join(1, 1, Class::Bow);
    assert!(look(&r).abs_diff(was) < 30, "{} and {}", look(&r), was);
    assert!(r.world.stats().0 >= bodies);
    r.part(1);
    assert!(look(&r).abs_diff(was) < 30, "{} and {}", look(&r), was);
    for _ in 0..120 {
        r.tick(&Input::default());
    }
}

/// How groups of bots fare, and how long a tick takes: `SEEDS`, `MINS`.
#[test]
#[ignore]
fn outing() {
    let env = |k: &str, d: u32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    for n in 1..=SEATS {
        for seed in 0..env("SEEDS", 3) {
            let mut r = together(seed * 2 + 1, n);
            let mut bots: Vec<Bot> = (0..SEATS).map(|_| Bot::new(true)).collect();
            let (mut falls, mut worst, mut t) = (0, 0.0f32, 0);
            let from = std::time::Instant::now();
            while t < 3600 * env("MINS", 3) && !r.is_lost() {
                let was = std::time::Instant::now();
                play(&mut r, &mut bots, true);
                worst = worst.max(was.elapsed().as_secs_f32() * 1000.0);
                falls += r.cues.iter().filter(|c| **c == Cue::Die).count();
                t += 1;
            }
            let ms = from.elapsed().as_secs_f32() * 1000.0 / t as f32;
            println!("{n} players, seed {seed}: {}s, deepest {}, level {}, {falls} falls, lost {}, {ms:.2} ms a tick, at worst {worst:.0}", t / 60, r.deepest, r.p.level, r.is_lost());
        }
    }
}
