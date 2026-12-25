//! Tests of the village: its people, what they say, the jobs and the smith.

use crate::atlas::*;
use crate::folk::*;
use crate::gen::*;
use crate::lands::{lots, Mark};
use crate::realm::Chart;
use crate::sim::*;
use crate::town::*;
use crate::wilds::is_night;

const NIGHT: u32 = 12_000;

fn village(seed: u32) -> Run {
    let mut r = Run::new(seed, Class::Sword);
    r.mobs.clear();
    wait(&mut r, 60);
    r
}

fn wait(r: &mut Run, n: u32) {
    for _ in 0..n {
        r.p.hp = r.p.max_hp;
        r.tick(&Input::default());
    }
}

/// As if the player had been to a part of the world.
fn chart(r: &mut Run, land: i32, depth: i32, lit: bool, open: bool) {
    let c = Chart { lit, open, ..Chart::of(&r.world.floor) };
    r.charts.insert(Tract { land, depth }, c);
}

/// Walks up to someone, and talks.
fn talk_to(r: &mut Run, who: usize) -> String {
    let v = r.folk.there.iter().find(|v| v.who == who).unwrap();
    assert!(!v.inside, "{who} is indoors");
    r.p.a = Actor::new(v.a.mid().0, v.a.y + v.a.h as f32, 8, 14);
    r.p.a.ground = true;
    let sites = std::mem::take(&mut r.sites);
    r.tick(&Input { enter: true, ..Default::default() });
    r.sites = sites;
    let s = r.folk.said.as_ref().unwrap_or_else(|| panic!("{who} says nothing"));
    assert_eq!(s.who, who);
    s.text.clone()
}

/// Says yes, or talks again.
fn again(r: &mut Run) -> String {
    let who = r.folk.said.as_ref().unwrap().who;
    talk_to(r, who)
}

#[test]
fn five_people_stand_about_the_village_and_stay_near_it() {
    for seed in 0..12 {
        let mut r = village(seed);
        let l = lots(&r.world.floor.lay).into_iter().find(|l| l.what == Mark::Village).unwrap();
        assert_eq!(r.folk.there.len(), FOLK);
        for _ in 0..40 {
            r.mobs.clear();
            wait(&mut r, 30);
            for v in &r.folk.there {
                let (x, y) = v.a.mid();
                assert!(!v.inside && (x - l.x as f32).abs() < l.half as f32 + 60.0 && (y - l.y as f32).abs() < 60.0, "{} of {seed} at {x} {y}, the village at {} {}", v.who, l.x, l.y);
                assert!(!v.a.hits(&r.world.grid, v.a.x as i32, v.a.y as i32 - 5, v.a.w, v.a.h), "{} of {seed} in a wall", v.who);
            }
        }
        assert!(r.folk.there.iter().any(|v| v.walk_t > 10.0), "nobody takes a step");
    }
}

#[test]
fn they_go_indoors_at_night_but_for_two() {
    let mut r = village(4);
    r.ticks = NIGHT;
    assert!(is_night(r.ticks));
    for _ in 0..20 {
        r.mobs.clear();
        wait(&mut r, 30);
    }
    let out: Vec<usize> = r.folk.there.iter().filter(|v| !v.inside).map(|v| v.who).collect();
    assert_eq!(out, [HESTER, BRAM]);
    r.ticks = 0;
    r.mobs.clear();
    wait(&mut r, 260);
    assert!(r.folk.there.iter().all(|v| !v.inside));
}

#[test]
fn a_foe_sends_them_running_and_can_do_them_no_harm() {
    let mut r = village(4);
    let v = r.folk.there[TILDA];
    let mut m = Mob::new(Foe::Slime, None, 1, v.a.mid().0 + 60.0, v.a.y + 10.0);
    m.awake = true;
    r.mobs.push(m);
    wait(&mut r, 90);
    assert!(r.folk.there[TILDA].inside);
    r.mobs.clear();
    wait(&mut r, 400);
    assert!(!r.folk.there[TILDA].inside && r.folk.there.len() == FOLK);
}

#[test]
fn nobody_is_there_when_one_is_far_away() {
    let mut r = village(4);
    let (x, _, w, _) = r.tract().bounds();
    let far = if r.p.a.x > (x + w / 2) as f32 { x + 60 } else { x + w - 60 };
    r.p.a = Actor::new(far as f32, 300.0, 8, 14);
    r.land();
    wait(&mut r, 2);
    assert!(r.folk.there.is_empty());
}

#[test]
fn what_people_say_goes_by_what_one_has_done() {
    let mut r = village(4);
    for who in 0..FOLK {
        let first = r.lines(who);
        assert!(first.len() >= 3, "{who} has little to say");
        r.deepest = 5;
        for land in 0..LANDS {
            chart(&mut r, land, 0, true, false);
        }
        for depth in 1..4 {
            chart(&mut r, HOME, depth, false, true);
        }
        let then = r.lines(who);
        assert!(who == TILDA || first != then, "{who} hasn't heard");
        for l in first.iter().chain(&then) {
            assert!(l.len() <= 100 && !l.chars().any(|c| c.is_lowercase()), "{l}");
        }
        r.deepest = 0;
        r.charts.retain(|t, _| *t == Tract::START);
    }
    // The next time it is something else.
    let a = talk_to(&mut r, PIP);
    let b = again(&mut r);
    assert_ne!(a, b);
}

#[test]
fn talk_is_over_when_one_walks_off() {
    let mut r = village(4);
    talk_to(&mut r, OSRIC);
    r.p.a.x += 70.0;
    wait(&mut r, 2);
    assert!(r.folk.said.is_none());
    talk_to(&mut r, OSRIC);
    wait(&mut r, 900);
    assert!(r.folk.said.is_none());
}

#[test]
fn a_job_is_taken_done_and_paid_for() {
    let mut r = village(4);
    let offer = talk_to(&mut r, HESTER);
    let Some(Deal::Job(j)) = r.folk.said.as_ref().unwrap().deal else { panic!("no job: {offer}") };
    assert!(offer.contains(&j.text()) && r.town.jobs == [None; JOBS]);
    again(&mut r);
    assert_eq!(r.town.jobs[0], Some(j));
    // A hunt in this land, for the sake of it.
    r.town.jobs[0] = Some(Job { task: Task::Cull(Foe::Boar, HOME), done: 0, need: 2, gold: 50, extra: Extra::Tool });
    for k in 0..2 {
        assert_eq!(r.town.jobs[0].unwrap().done, k);
        let (x, y) = r.p.a.mid();
        r.mobs.push(Mob::new(Foe::Boar, None, 1, x + 30.0, y));
        r.wound(r.mobs.len() - 1, 1e4, 0.0, 0.0);
        wait(&mut r, 12);
        assert!(r.folk.news.is_some());
    }
    // Others don't count, and more than enough isn't more.
    r.p.gold = 5;
    r.loot.clear();
    wait(&mut r, 300);
    let thanks = talk_to(&mut r, HESTER);
    assert!(thanks.contains("50 GOLD"), "{thanks}");
    assert_eq!((r.town.jobs[0], r.town.paid, r.p.gold), (None, 1, 55));
    assert!(matches!(r.loot[..], [(Loot::Tool(_), _)]));
}

#[test]
fn there_are_never_more_than_three_jobs() {
    let mut r = village(4);
    for _ in 0..12 {
        talk_to(&mut r, HESTER);
        if r.folk.said.as_ref().unwrap().deal.is_some() {
            again(&mut r);
        }
        r.folk.said = None;
    }
    let jobs: Vec<Job> = r.town.jobs.iter().flatten().copied().collect();
    assert_eq!(jobs.len(), JOBS);
    assert!(jobs[0] != jobs[1] && jobs[1] != jobs[2] && jobs[0] != jobs[2]);
}

#[test]
fn a_job_turned_down_makes_room_for_another() {
    let mut r = village(4);
    let a = talk_to(&mut r, HESTER);
    r.p.a.x += 80.0;
    wait(&mut r, 3);
    assert_ne!(a, talk_to(&mut r, HESTER));
}

/// Every job can be done, and is noticed when it is.
#[test]
fn every_sort_of_job_comes_up_and_can_be_done() {
    let mut seen = [0; 5];
    for seed in 0..6 {
        let mut r = Run::new(seed, Class::Sword);
        for n in 0..60 {
            (r.town.offered, r.town.paid) = (n, n / 4);
            let j = r.next_task().expect("no job left");
            assert_eq!(Some(j), r.next_task());
            assert!(!j.is_done() && (20..200).contains(&j.gold), "{j:?}");
            assert!(j.text().len() < 64 && j.brief().len() < 64, "{}", j.text());
            r.town.jobs = [Some(j), None, None];
            let k = match j.task {
                Task::Cull(f, land) => {
                    let lay = Lay::of(seed, Tract { land, depth: 0 });
                    assert!(crate::wilds::hunters(lay.tract.place()).iter().any(|b| b.who == f));
                    0
                }
                Task::Keeper(land) => {
                    assert!(Tract { land, depth: 1 }.keeper(seed).is_some());
                    chart(&mut r, land, 1, false, true);
                    1
                }
                Task::Light(land) => {
                    chart(&mut r, land, 0, true, false);
                    2
                }
                Task::Reach(d) => {
                    assert!(d > r.deepest);
                    r.deepest = d;
                    3
                }
                Task::Fetch(..) => 4,
            };
            seen[k] += 1;
            if (1..4).contains(&k) {
                r.ticks = 20;
                r.mind_jobs();
                assert!(r.town.jobs[0].unwrap().is_done(), "{j:?} went by unnoticed");
            }
            r.town.jobs = [None; JOBS];
            r.deepest = 0;
            r.charts.clear();
        }
    }
    println!("{seen:?}");
    assert!(seen.iter().all(|n| *n > 8));
}

#[test]
fn what_was_lost_can_be_found_and_brought_back() {
    let mut r = village(4);
    let x = (0..).find_map(|k| {
        let x = r.tract().bounds().0 + 100 + k * 20;
        crate::wilds::is_wild(&lots(&r.world.floor.lay), x).then_some(x)
    });
    let x = x.unwrap();
    r.town.jobs[1] = Some(Job { task: Task::Fetch(HOME, x), done: 0, need: 1, gold: 40, extra: Extra::Nothing });
    wait(&mut r, 40);
    let lies = |r: &Run| r.loot.iter().filter(|l| l.0 == Loot::Keepsake).map(|l| l.1.mid().0).collect::<Vec<_>>();
    assert!(lies(&r).is_empty(), "it is in plain sight");
    let y = r.p.a.y;
    r.p.a = Actor::new(x as f32 - 60.0, y - 60.0, 8, 14);
    r.land();
    r.mobs.clear();
    wait(&mut r, 120);
    let at = lies(&r);
    assert!(at.len() == 1 && (at[0] - x as f32).abs() < 12.0, "{at:?} for {x}");
    // By then the player may have to walk a bit.
    for _ in 0..300 {
        let dx = x as f32 - r.p.a.mid().0;
        r.mobs.clear();
        r.tick(&Input { walk: dx.signum() as i32, jump: r.p.a.wall != 0, jump_held: true, ..Default::default() });
    }
    assert!(r.town.jobs[1].unwrap().is_done() && lies(&r).is_empty());
    wait(&mut r, 60);
    assert!(lies(&r).is_empty(), "there is another one");
}

#[test]
fn the_smith_makes_a_weapon_hit_harder_for_gold() {
    let mut r = village(4);
    r.p.gold = 30;
    talk_to(&mut r, BRAM);
    assert!(r.folk.said.as_ref().unwrap().deal.is_none(), "he sees who can't pay");
    r.p.gold = 2000;
    for (k, price) in HONING.into_iter().enumerate() {
        let gold = r.p.gold;
        let asks = talk_to(&mut r, BRAM);
        assert!(asks.contains(&format!("{price} GOLD")), "{asks}");
        again(&mut r);
        assert_eq!((r.p.gold, r.town.honed as usize), (gold - price, k + 1));
        r.folk.said = None;
    }
    talk_to(&mut r, BRAM);
    assert!(r.folk.said.as_ref().unwrap().deal.is_none());
    // And it shows.
    let blow = |honed: u8| {
        let mut r = village(4);
        r.town.honed = honed;
        let (x, y) = r.p.a.mid();
        r.mobs.push(Mob::new(Foe::Golem, None, 1, x + 20.0, y));
        let hp = r.mobs[0].hp;
        r.strike(0, 1.0, 0.0, 0.0, true);
        hp - r.mobs[0].hp
    };
    assert!(blow(5) > blow(0) * 1.2);
}

#[test]
fn there_is_broth_for_whoever_is_hurt() {
    let mut r = village(4);
    r.p.hp = 10.0;
    talk_to(&mut r, TILDA);
    let hp = r.p.hp;
    assert!(hp > 10.0 + r.p.max_hp * 0.3);
    r.p.hp = 10.0;
    again(&mut r);
    assert!(r.p.hp < 11.0, "not twice in a row");
    r.ticks += 5400;
    if is_night(r.ticks) {
        r.ticks = 18_000;
    }
    wait(&mut r, 40);
    r.p.hp = 10.0;
    talk_to(&mut r, TILDA);
    assert!(r.p.hp > 30.0);
}

#[test]
fn the_town_comes_back_from_bytes_as_it_was() {
    let mut t = Town { offered: 7, paid: 3, honed: 2, chats: [1, 0, 200, 4, 9], broth: 54_321, ..Default::default() };
    assert_eq!(Town::unpack(&Town::default().pack()), Some(Town::default()));
    let x = Tract { land: 2, depth: 0 }.bounds().0 + 77;
    let jobs = [Task::Cull(Foe::Wisp, 6), Task::Keeper(1), Task::Light(5), Task::Reach(12), Task::Fetch(2, x)];
    for (k, task) in jobs.into_iter().enumerate() {
        t.jobs[k % JOBS] = Some(Job { task, done: 1, need: 3, gold: 88, extra: [Extra::Nothing, Extra::Mod, Extra::Tool][k % 3] });
        assert_eq!(Town::unpack(&t.pack()).as_ref(), Some(&t));
    }
}

#[test]
fn broken_bytes_are_no_town() {
    let mut t = Town { honed: 1, ..Default::default() };
    t.jobs = [Some(Job { task: Task::Cull(Foe::Wolf, 2), done: 0, need: 3, gold: 40, extra: Extra::Tool }), Some(Job { task: Task::Reach(4), done: 0, need: 1, gold: 40, extra: Extra::Mod }), None];
    let good = t.pack();
    for n in 0..good.len() {
        assert_eq!(Town::unpack(&good[..n]), None);
    }
    assert_eq!(Town::unpack(&[&good[..], &[0]].concat()), None);
    let mut r = Rng::new(5);
    for _ in 0..20_000 {
        let mut b = good.clone();
        for _ in 0..r.range(1, 4) {
            let i = r.range(0, b.len() as i32 - 1) as usize;
            b[i] = r.next() as u8;
        }
        if let Some(t) = Town::unpack(&b) {
            // Whatever comes of it can be read out and played with.
            for j in t.jobs.iter().flatten() {
                j.text();
                j.brief();
            }
            t.keen();
            t.next_edge();
        }
    }
}

#[test]
fn bots_leave_the_village_behind() {
    for seed in [1, 6] {
        let mut r = Run::new(seed, Class::Sword);
        let mut bot = crate::bot::Bot::new(true);
        let mut n = 0;
        while r.tract().depth == 0 && n < 60 * 90 {
            bot.play(&mut r);
            r.p.hp = r.p.max_hp;
            n += 1;
        }
        assert!(r.tract().depth == 1, "{seed}: still at {:?}", r.p.a.mid());
    }
}
