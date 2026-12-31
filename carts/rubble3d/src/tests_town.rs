//! The people of the village: that they talk, pay, mend and hide.

use crate::atlas::*;
use crate::folk::*;
use crate::foes::{Blow, Kind};
use crate::maths::*;
use crate::run::*;
use crate::sky::tick_at;
use crate::stalls::*;
use crate::tests_lands::country;
use crate::town::*;

fn home() -> Run {
    let mut r = country(1, HOME);
    r.foes.clear();
    r.hero.time = tick_at(10.0);
    r
}
fn wait(r: &mut Run, n: u32) {
    for _ in 0..n {
        r.tick(&Input::default());
    }
}
/// Goes to somebody and talks to them.
fn ask(r: &mut Run, who: usize) -> String {
    let v = r.folk.there.iter().find(|v| v.who == who).unwrap();
    assert!(!v.inside);
    r.me.p = v.a.p + v3(9.0, 0.2, 0.0);
    r.talk(who);
    r.folk.said.as_ref().unwrap().text.clone()
}

#[test]
fn everyone_is_out_by_day_and_has_something_to_say() {
    let mut r = home();
    wait(&mut r, 200);
    assert_eq!(r.folk.there.len(), FOLK);
    assert!(r.folk.there.iter().all(|v| !v.inside && v.a.ground), "{:?}", r.folk.there);
    for who in 0..FOLK {
        let v = r.folk.there.iter().find(|v| v.who == who).unwrap();
        r.me.p = v.a.p + v3(9.0, 0.2, 0.0);
        assert!(matches!(r.reach(), Some(Use::Folk(_))), "{who}: {:?}", r.reach().is_some());
        for _ in 0..12 {
            let s = ask(&mut r, who);
            assert!(s.len() > 8 && s.is_ascii(), "{s}");
        }
    }
    // By night only two of them are about.
    r.hero.time = tick_at(23.0);
    r.me.p = v3(40.0, 200.0, 40.0);
    wait(&mut r, 900);
    let out: Vec<usize> = r.folk.there.iter().filter(|v| !v.inside).map(|v| v.who).collect();
    assert_eq!(out, [HESTER, BRAM]);
}

#[test]
fn a_foe_sends_them_indoors() {
    let mut r = home();
    wait(&mut r, 60);
    let p = r.folk.there[TILDA].a.p;
    r.spawn(Kind::Boar, p + v3(20.0, 4.0, 20.0));
    r.fresh.last_mut().unwrap().awake = true;
    r.folk.there[TILDA].scared = 9;
    assert_eq!(ask(&mut r, TILDA), "NOT NOW! BEHIND YOU!");
    wait(&mut r, 200);
    assert!(r.folk.there[TILDA].inside);
    // And out again, once it is gone.
    r.foes.clear();
    wait(&mut r, 300);
    assert!(!r.folk.there[TILDA].inside);
}

#[test]
fn jobs_are_given_done_and_paid() {
    let mut r = home();
    r.hero.town.offered = 0;
    let mut seen = std::collections::BTreeSet::new();
    let mut paid = 0;
    for _ in 0..40 {
        wait(&mut r, 1);
        let offer = ask(&mut r, HESTER);
        let Some(Deal::Job(j)) = r.folk.said.as_ref().unwrap().deal else { panic!("{offer}") };
        seen.insert(std::mem::discriminant(&j.task).clone().eq(&std::mem::discriminant(&Task::Reach(0))) as u8 * 10 + match j.task {
            Task::Cull(..) => 1,
            Task::Keeper(_) => 2,
            Task::Light(_) => 3,
            Task::Reach(_) => 4,
            Task::Fetch(..) => 5,
        });
        assert!(ask(&mut r, HESTER).starts_with("IT IS YOURS"));
        let at = r.hero.town.jobs.iter().position(|k| *k == Some(j)).unwrap();
        // What was agreed on outlives being written down.
        let k = crate::save::Kept { run: Some((r.seed, 0, r.hero.clone())), ..Default::default() };
        assert_eq!(crate::save::Kept::read(&k.write()).unwrap(), k);
        r.hero.town.jobs[at].as_mut().unwrap().done = j.need;
        let gold = r.hero.gold;
        assert!(ask(&mut r, HESTER).starts_with("WELL DONE"));
        assert_eq!(r.hero.gold, gold + j.gold);
        paid += 1;
        assert_eq!(r.hero.town.paid, paid);
    }
    assert_eq!(seen.len(), 5, "{seen:?}");
}

#[test]
fn kills_count_and_what_is_lost_is_found() {
    let mut r = home();
    let job = |task, need| Some(Job { task, done: 0, need, gold: 10, more: More::Nothing });
    let g = r.layer.ground.clone().unwrap();
    let (x, z) = (0..200).map(|k| (70 + k * 37 % 580, 60 + k * 53 % 360)).find(|&(x, z)| g.is_wild(x as f32, z as f32, 40.0)).unwrap();
    r.hero.town.jobs = [job(Task::Cull(Kind::Boar, HOME), 2), job(Task::Fetch(HOME, x as u16, z as u16), 1), job(Task::Reach(1), 1)];
    for _ in 0..2 {
        let p = r.me.p + v3(0.0, 0.0, -14.0);
        r.spawn(Kind::Boar, p);
        wait(&mut r, 1);
        let i = r.foes.iter().position(|f| f.kind == Kind::Boar).unwrap();
        r.strike(i, 900.0, V3::ZERO, Blow::Blade);
        wait(&mut r, 2);
    }
    assert!(r.hero.town.jobs[0].unwrap().is_done());
    wait(&mut r, 40);
    let d = r.drops.iter().find(|d| d.what == Loot::Keepsake).expect("it lies somewhere");
    assert!((d.p.x - x as f32).hypot(d.p.z - z as f32) < 40.0);
    r.me.p = d.p;
    wait(&mut r, 60);
    assert!(r.hero.town.jobs[1].unwrap().is_done());
    assert!(!r.hero.town.jobs[2].unwrap().is_done());
}

#[test]
fn broth_heals_and_the_smith_hones() {
    let mut r = home();
    wait(&mut r, 5);
    r.hero.hp = 20.0;
    assert!(ask(&mut r, TILDA).starts_with("SIT"));
    let hp = r.hero.hp;
    assert!(hp > 40.0);
    ask(&mut r, TILDA);
    assert_eq!(r.hero.hp, hp, "only once in a while");
    let was = r.might();
    r.hero.gold = 100;
    assert!(ask(&mut r, BRAM).starts_with("A BETTER EDGE"));
    assert!(ask(&mut r, BRAM).starts_with("THERE. 6%"));
    assert_eq!(r.hero.gold, 40);
    assert!((r.might() / was - 1.06).abs() < 0.01, "{was} {}", r.might());
}

/// Nothing is wrong with a village that nobody touched, and one that was blown
/// up is put together again.
#[test]
fn they_mend_what_is_broken() {
    let mut r = home();
    wait(&mut r, 700);
    assert!(!r.folk.mend.broken() && r.damage() == 0, "{} cells differ from the start", r.damage());
    let mid = r.layer.ground.as_ref().unwrap().lots[0].mid();
    // From up in the air one sees all of it, and is in nobody's way.
    r.me.p = mid + v3(0.0, 90.0, 0.0);
    r.me.v = V3::ZERO;
    for o in [v3(-66.0, 14.0, -26.0), v3(4.0, 3.0, 40.0), v3(48.0, 20.0, -30.0)] {
        r.site.boom(mid + o, 14.0, 0.0, false, 1);
    }
    let up = r.me.p;
    let mut left = 0;
    let mut worst = 0;
    for t in 0..22000 {
        (r.me.p, r.me.v, r.hero.time) = (up, V3::ZERO, tick_at(10.0));
        r.foes.clear();
        r.tick(&Input::default());
        if t % 1000 == 999 || t == 60 {
            left = r.damage();
            worst = worst.max(left);
            eprintln!("{t}: {left} cells, {:?}", r.folk.there.iter().map(|v| (v.who, v.inside, v.chore.map(|c| (c.at, c.t)))).collect::<Vec<_>>());
            if t > 4000 && left < worst / 10 {
                break;
            }
        }
    }
    assert!(worst > 1500, "{worst}");
    assert!(left < worst / 10, "{left} of {worst} left");
}

/// Whoever was on the way before there was anything to do here still is.
#[test]
fn runs_from_before_go_on() {
    let r = country(1, 2);
    let k = crate::save::Kept { run: Some((r.seed, 0, r.hero.clone())), ..Default::default() };
    let mut b = k.write();
    b[..4].copy_from_slice(b"RB34");
    b.truncate(b.len() - r.hero.town.pack().len() * 4);
    assert_eq!(crate::save::Kept::read(&b).unwrap(), k);
}
