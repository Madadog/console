//! Tests of what cards say that boons and mods come to at each level.

use crate::cells::*;
use crate::gen::Foe;
use crate::ladder::CW;
use crate::sim::*;
use crate::tests_arms::*;

fn all(class: Class) -> Vec<(&'static str, &'static str, i32, Vec<Rung>)> {
    let boons = BOONS.iter().map(|b| (b.text().0, b.text().1, b.rank().1, b.ladder(class)));
    let mods = MODS.iter().map(|m| (m.text().0, m.text().1, MOD_MAX, m.ladder(class)));
    boons.chain(mods).collect()
}

#[test]
fn every_level_is_told_and_fits_the_card() {
    let mut long = Vec::new();
    for class in CLASSES {
        for (name, what, top, rungs) in all(class) {
            assert!((1..=3).contains(&rungs.len()), "{name}");
            assert!(what.lines().count() <= 2 && what.lines().all(|l| l.len() * 4 < CW as usize - 2), "{name}: {what}");
            for r in rungs {
                assert_eq!(r.at.len(), top as usize, "{name}");
                if r.width() > CW - 4 {
                    long.push(format!("{class:?} {name}: {} {:?} is {} wide", r.what, r.at, r.width()));
                }
            }
        }
    }
    assert!(long.is_empty(), "{long:#?}");
}

/// The first number in what is said of level `n`.
fn said(rungs: &[Rung], k: usize, n: usize) -> f32 {
    let s: String = rungs[k].at[n - 1].chars().filter(|c| c.is_ascii_digit() || matches!(c, '.' | '-')).collect();
    s.parse().unwrap()
}

#[test]
fn what_is_said_is_what_happens() {
    let near = |what: &str, a: f32, b: f32, by: f32| assert!((a - b).abs() <= by, "{what}: said {a}, is {b}");
    for class in CLASSES {
        let plain = lab(class);
        // One will do for all of them: a new one takes a while to make.
        let mut r = lab(class);
        let fresh = |r: &mut Run| {
            r.mobs.clear();
            (r.p.boons, r.p.mods) = (Vec::new(), Vec::new());
            (r.p.max_hp, r.p.hp, r.p.gold, r.p.safe, r.p.streak) = (plain.p.max_hp, plain.p.hp, 0, 0, (0, 0));
        };
        let base = |f: fn(&Player) -> f32| f(&plain.p);
        for b in BOONS {
            let rungs = b.ladder(class);
            for n in 1..=b.rank().1 as usize {
                fresh(&mut r);
                for _ in 0..n {
                    r.bless(b);
                }
                let say = |k| said(&rungs, k, n);
                let name = format!("{class:?} {b:?} {n}");
                match b {
                    Boon::Vigor => near(&name, say(0), r.p.max_hp - plain.p.max_hp, 0.1),
                    Boon::Edge => near(&name, say(0), (r.p.force() / base(Player::force) - 1.0) * 100.0, 0.6),
                    Boon::Focus => near(&name, say(0), (r.p.special_cooldown() as f32 / plain.p.special_cooldown() as f32 - 1.0) * 100.0, 1.5),
                    Boon::Eye => {
                        near(&name, say(0), (r.p.crit().0 - plain.p.crit().0) * 100.0, 0.6);
                        near(&name, say(1), r.p.crit().1, 0.01);
                    }
                    Boon::Gilt => {
                        r.p.gold = 100_000;
                        near(&name, say(1), (r.p.force() / base(Player::force) - 1.0) * 100.0, 0.6);
                        r.p.gold = 60;
                        near(&name, 60.0 / say(0), (r.p.force() / base(Player::force) - 1.0) * 100.0, 0.1);
                    }
                    Boon::Streak => {
                        r.p.streak = (1, 99);
                        near(&name, say(0), (r.p.force() / base(Player::force) - 1.0) * 100.0, 0.6);
                    }
                    Boon::Armour => {
                        let hp = r.p.hp;
                        r.hurt(20.0, 0.0, 0.0);
                        near(&name, say(0), ((hp - r.p.hp) / 20.0 - 1.0) * 100.0, 0.6);
                    }
                    Boon::Ghost => {
                        r.hurt(1.0, 0.0, 0.0);
                        near(&name, say(0), r.p.safe as f32 / 60.0, 0.06);
                    }
                    Boon::Regrowth => {
                        r.p.hp = 10.0;
                        idle(&mut r, 600);
                        near(&name, say(0) / 6.0, r.p.hp - 10.0, 0.1);
                    }
                    Boon::Breaker if class != Class::Mason => {
                        let hard = [CLAY, WOOD, STONE, IRON].into_iter().filter(|m| info(*m).hard <= r.p.power()).next_back().unwrap();
                        assert_eq!(rungs[0].at[n - 1], info(hard).name, "{name}");
                    }
                    _ => {}
                }
            }
        }
        for m in MODS {
            let rungs = m.ladder(class);
            for n in 1..=MOD_MAX as usize {
                fresh(&mut r);
                r.p.mods = vec![m; n];
                let say = |k| said(&rungs, k, n);
                let name = format!("{class:?} {m:?} {n}");
                let put = |r: &mut Run, get: fn(&Status) -> i32| {
                    dummy(r, 18.0, 5000.0);
                    r.mobs[0].kind = Foe::Brute;
                    r.strike(0, 0.1, 0.0, 0.0, true);
                    get(&r.mobs[0].status) as f32 / 60.0
                };
                match m {
                    Mod::Flaming => near(&name, say(0), put(&mut r, |s| s.burn), 0.06),
                    Mod::Frost => {
                        // Four seconds of it freeze at once.
                        let got = put(&mut r, |s| if s.frozen > 0 { 240 } else { s.chill });
                        near(&name, say(0).min(4.0), got, 0.06);
                    },
                    Mod::Venom => near(&name, say(0), put(&mut r, |s| s.poison), 0.06),
                    Mod::Serrated => near(&name, say(0), put(&mut r, |s| s.bleed), 0.06),
                    Mod::Long if !class.shoots() => near(&name, say(0), (r.p.reach() / plain.p.reach() - 1.0) * 100.0, 0.6),
                    Mod::Heavy => {
                        near(&name, say(0), (r.p.force() / base(Player::force) - 1.0) * 100.0, 0.6);
                        near(&name, say(1), (r.p.haste() / base(Player::haste) - 1.0) * 100.0, 0.6);
                    }
                    Mod::Quick => near(&name, say(0), (r.p.haste() / base(Player::haste) - 1.0) * 100.0, 0.6),
                    Mod::Keen => near(&name, say(0), (r.p.crit().0 - plain.p.crit().0) * 100.0, 0.6),
                    Mod::Magnet => near(&name, say(1), (r.p.crusher() / base(Player::crusher) - 1.0) * 100.0, 0.6),
                    Mod::Echo => near(&name, say(0), r.ghostly() * 100.0, 0.6),
                    Mod::Berserk => {
                        r.p.hp = 0.001;
                        near(&name, say(0), (r.p.force() / base(Player::force) - 1.0) * 100.0, 0.6);
                    }
                    _ => {}
                }
            }
        }
    }
}

#[test]
fn whatever_is_carried_can_be_read_about() {
    for n in [1, 9, 10, 11, 25, 40, 48, 60] {
        // Down the first column with the keys, and across.
        assert_eq!(read_on(None, n, (0, 1)), Some(0));
        assert_eq!(read_on(Some(0), n, (0, -1)), Some(0));
        assert_eq!(read_on(Some(n - 1), n, (0, 1)), Some(n - 1));
        // With the pointer, each is found in one place, and all of them are.
        let mut seen = vec![false; n];
        for y in 0..216 {
            for x in -192..192 {
                if let Some(k) = listed_at((x, y), n) {
                    seen[k] = true;
                }
            }
        }
        assert!(seen.iter().all(|s| *s), "{n}: {seen:?}");
    }
    assert_eq!(read_on(None, 0, (1, 0)), None);
    let mut r = lab(Class::Sword);
    (r.p.mods, r.p.boons) = (vec![Mod::Keen, Mod::Frost, Mod::Keen], vec![Boon::Edge; 3]);
    assert_eq!(r.p.carried().len(), 4);
    assert_eq!(r.p.carried()[0], Carried::Special);
}
