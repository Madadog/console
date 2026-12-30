//! Tests of the tiers of specials.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::specials::*;
use crate::tests_arms::*;

const BIG: f32 = 1.0e5;

fn at_tier(class: Class, tier: usize) -> Run {
    let mut r = lab(class);
    r.p.level = TIERS[tier];
    r
}

/// Uses the special once on foes standing at `at`, and looks on for `n` ticks.
/// Returns what each lost, in blows of the weapon.
fn once(r: &mut Run, at: &[f32], n: i32) -> Vec<f32> {
    for &dx in at {
        let i = dummy(r, dx, BIG);
        // Nothing they do gets in the way, and they are light.
        (r.mobs[i].kind, r.mobs[i].awake) = (Foe::Shaman, true);
        r.mobs[i].a.face = -1.0;
    }
    let (x, y) = r.p.a.mid();
    for t in 0..n {
        r.freeze = 0;
        r.p.safe = 5;
        for m in &mut r.mobs {
            m.stun = m.stun.max(2);
        }
        // A spear that stuck is called back.
        let back = t == 120 && r.tricks.lance.is_some();
        r.tick(&Input { special: t == 1 || back, aim: Some((x + 60.0, y)), ..Default::default() });
    }
    let one = r.p.class.stats().damage * r.p.might();
    r.mobs.iter().map(|m| (BIG - m.hp) / one).collect()
}

#[test]
fn tiers_come_with_levels_and_are_told() {
    let mut r = lab(Class::Sword);
    let mut told = Vec::new();
    while r.p.level < 15 {
        r.cues.clear();
        let was = r.p.tier();
        r.learn(need(r.p.level));
        let said: Vec<_> = r.cues.iter().filter_map(|c| if let Cue::Say(s) | Cue::Own(s) = c { Some(*s) } else { None }).collect();
        assert_eq!(said.len(), r.p.tier() - was, "level {}", r.p.level);
        told.extend(said);
    }
    assert_eq!(told, Class::Sword.tiers()[1..]);
    for (class, k) in CLASSES.into_iter().flat_map(|c| (0..4).map(move |k| (c, k))) {
        // Short enough for a line that also says when the next one comes.
        let s = class.tiers()[k];
        assert!(s.len() <= 72 && s.contains(&format!(" {}: ", NUMERALS[k])), "{s}");
        // It is what the class's card calls it, too.
        assert_eq!(s.split(' ').next(), class.stats().special.split(':').next());
    }
}

#[test]
fn what_a_tier_does_is_told_until_it_has_been_used() {
    let mut l = Lesson::default();
    let wait = |l: &mut Lesson, k: usize, n: i32| (0..n).for_each(|_| l.go_on(k, false));
    // Using it at once does not take the words away before they can be read.
    (0..5).for_each(|_| l.go_on(0, true));
    assert!(l.is_on());
    wait(&mut l, 0, 600);
    assert!(!l.is_on());
    // A new tier is told afresh, for as long as it takes to be tried.
    wait(&mut l, 1, 1200);
    assert!(l.is_on() && !l.is_news());
    l.go_on(1, true);
    l.go_on(1, true);
    assert!(l.is_on());
    l.go_on(1, true);
    assert!(!l.is_on());
    // But not for ever.
    wait(&mut l, 2, 3601);
    assert!(!l.is_on());
    // Beside the bar, there is room for it as far as the map.
    for (class, k) in CLASSES.into_iter().flat_map(|c| (0..4).map(move |k| (c, k))) {
        let (name, what) = class.tier_text(k);
        assert!(name.ends_with(NUMERALS[k]) && !what.is_empty() && class.tiers()[k].len() <= 60, "{name}: {what}");
    }
}

#[test]
fn every_tier_is_worth_more_than_the_last() {
    let mut bad = false;
    // A wall throws people about too much to tell: see below.
    for class in CLASSES.into_iter().filter(|c| *c != Class::Mason) {
        // Some lines of foes, near and far, and what all of them lose.
        let sums: Vec<f32> = (0..4)
            .map(|k| {
                // A foe that a spear carries off hurts others like any rubble,
                // and that is left out of it.
                let lines: &[&[f32]] = if class == Class::Spear { &[&[40.0], &[170.0], &[200.0]] } else { &[&[34.0, 48.0, 62.0], &[64.0], &[26.0, 86.0, 108.0]] };
                lines.iter().map(|at| {
                    once(&mut at_tier(class, k), at, 150).iter().sum::<f32>()
                }).sum()
            })
            .collect();
        println!("{class:?} {:.0?} damage, every {} ticks", sums.iter().map(|s| s * class.stats().damage).collect::<Vec<_>>(), class.stats().cooldown);
        // The spear's fourth is about where the pinned end up.
        let sums = if class == Class::Spear { &sums[..3] } else { &sums };
        bad |= !(sums.windows(2).all(|w| w[1] > w[0] * 1.04));
    }
    assert!(!bad);
}

#[test]
fn a_crescent_starts_short_and_ends_long() {
    let row = [30.0, 50.0, 70.0];
    let hit = |k: usize, at: &[f32]| once(&mut at_tier(Class::Sword, k), at, 60);
    // Only the first of a row, and nobody further off.
    let v = hit(0, &row);
    assert!(v[0] > 1.0 && v[1] == 0.0 && v[2] == 0.0, "{v:?}");
    assert_eq!(hit(0, &[100.0]), [0.0]);
    // Through them, but weaker; then as strong as ever, and then all the way.
    let v = hit(1, &row);
    assert!(v[0] > v[1] && v[1] > v[2] && v[2] > 0.3, "{v:?}");
    let v = hit(2, &row);
    assert!(v.iter().all(|n| *n > 1.8), "{v:?}");
    assert_eq!(hit(2, &[165.0]), [0.0]);
    assert!(hit(3, &[165.0])[0] > 1.8);
}

#[test]
fn a_shadowstep_opens_their_backs() {
    // Someone who fights back, and is struck once more right after the step.
    let mut r = at_tier(Class::Dagger, 0);
    let i = dummy(&mut r, 34.0, 5000.0);
    (r.mobs[i].awake, r.mobs[i].a.face) = (true, -1.0);
    let (x, y) = r.p.a.mid();
    r.tick(&Input { special: true, aim: Some((x + 60.0, y)), ..Default::default() });
    let mut stepped = 0.0;
    for _ in 0..34 {
        if r.p.step == 0 && stepped == 0.0 {
            stepped = r.mobs[0].hp;
        }
        let aim = Some(r.mobs[0].a.mid());
        let walk = if r.p.step == 0 { (r.mobs[0].a.mid().0 - r.p.a.mid().0).signum() as i32 } else { 0 };
        r.tick(&Input { attack: r.p.step == 0, walk, aim, ..Default::default() });
    }
    assert!(r.p.a.mid().0 > r.mobs[0].a.mid().0, "past them");
    let more = stepped - r.mobs[0].hp;
    assert!(more > 3.0 * 5.0, "blows at their back: {more}");
    // The last tier cuts them once more from there.
    let last = once(&mut at_tier(Class::Dagger, 3), &[30.0], 40)[0];
    assert!(last > 3.0 + 1.7, "{last}");
    // Bosses can't be dazed.
    let mut r = at_tier(Class::Dagger, 0);
    let i = dummy(&mut r, 34.0, 5000.0);
    r.mobs[i].kind = Foe::Warden;
    r.daze(i, 40);
    assert_eq!(r.mobs[i].stun, 0);
}

#[test]
fn a_spear_takes_one_along_and_later_everyone() {
    let met = |k: usize| {
        let mut r = at_tier(Class::Spear, k);
        (dummy(&mut r, 30.0, BIG), dummy(&mut r, 60.0, BIG));
        let (x, y) = r.p.a.mid();
        let mut met = [false; 2];
        for t in 0..30 {
            r.tick(&Input { special: t == 1, aim: Some((x + 60.0, y)), ..Default::default() });
            for s in r.shots.iter().filter(|s| s.kind == ShotKind::Lance) {
                met.iter_mut().zip(&r.mobs).for_each(|(h, m)| *h |= m.was_hit(s.id));
            }
        }
        met
    };
    assert_eq!((met(0), met(1)), ([true, false], [true, true]));
    // In the end the pinned come back with it.
    let back = |k: usize| {
        let mut r = at_tier(Class::Spear, k);
        for (x, y) in (330..340).flat_map(|x| (200..300).map(move |y| (x, y))) {
            r.world.grid.set(x, y, cell(STONE, 5));
        }
        once(&mut r, &[30.0], 30);
        let aim = Some(r.mobs[0].a.mid());
        assert!(r.tricks.lance.is_some());
        r.tick(&Input { special: true, aim, ..Default::default() });
        for _ in 0..50 {
            r.tick(&Input { aim, ..Default::default() });
        }
        r.mobs[0].a.mid().0 - r.p.a.mid().0
    };
    let (stay, come) = (back(2), back(3));
    assert!(stay > 30.0 && come.abs() < 40.0, "{stay} {come}");
}

#[test]
fn a_pour_ends_in_two_elements() {
    let mut r = at_tier(Class::Staff, 3);
    once(&mut r, &[], 140);
    assert_eq!(r.p.element, Element::Acid);
    let mut r = at_tier(Class::Staff, 2);
    once(&mut r, &[], 140);
    assert_eq!(r.p.element, Element::Frost);
}

#[test]
fn an_old_wall_bursts_in_the_end() {
    let hurt = |k: usize| {
        let mut r = at_tier(Class::Mason, k);
        let raise = |r: &mut Run, dx: f32| {
            r.p.special_wait = 0;
            let (x, y) = r.p.a.mid();
            r.tick(&Input { special: true, aim: Some((x + dx, y)), ..Default::default() });
            idle(r, 40);
        };
        for dx in [-90.0, -60.0, 60.0] {
            raise(&mut r, dx);
        }
        // Someone comes to stand beside the first of them.
        let i = dummy(&mut r, -106.0, BIG);
        r.mobs[i].kind = Foe::Brute;
        raise(&mut r, 90.0);
        assert_eq!(r.tricks.yard.walls.len(), RAMPART[k].0);
        BIG - r.mobs[i].hp
    };
    assert_eq!(hurt(2), 0.0);
    assert!(hurt(3) > 10.0);
}
