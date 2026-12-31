//! Who lives in the open: that each does what it is for.

use crate::arms::*;
use crate::atlas::*;
use crate::cells::*;
use crate::foes::{Kind, KINDS, *};
use crate::maths::*;
use crate::run::*;
use crate::stalls::Loot;
use crate::stuff::*;
use crate::tests::*;
use crate::tests_lands::country;
use crate::wilds::*;

/// Hours of the day.
const NOON: f32 = 12.0;
const MIDNIGHT: f32 = 0.0;

/// Deep soft ground under the open sky, and nobody on it.
fn meadow(class: Class, m: Mat, hour: f32) -> Run {
    let mut r = field(class);
    fill(&mut r.site.w, [0, 1, 0], [260, 30, 260], m);
    fill(&mut r.site.w, [0, 1, 0], [260, 4, 260], ROCK);
    r.site.w.begin();
    r.me.p.y = 30.0;
    r.layer.ground = None;
    (r.depth, r.hero.time) = (0, crate::sky::tick_at(hour));
    r
}
fn put(r: &mut Run, k: Kind, x: f32, z: f32) -> u32 {
    r.spawn(k, v3(x, 30.1, z));
    let f = r.fresh.last_mut().unwrap();
    f.awake = !k.tame() && k != Kind::Wight;
    f.id
}
fn mound(r: &mut Run, c: Cell) {
    for y in 0..MOUND.1 {
        for z in -MOUND.0..=MOUND.0 {
            for x in -MOUND.0..=MOUND.0 {
                if in_mound(x, y, z) {
                    r.site.w.set([c[0] + x, c[1] + y, c[2] + z], DIRT);
                }
            }
        }
    }
}
fn it(r: &Run, id: u32) -> Option<&Foe> {
    r.foes.iter().find(|f| f.id == id)
}
fn wait(r: &mut Run, n: u32) {
    for _ in 0..n {
        r.hero.hp = r.hero.most();
        r.tick(&Input::default());
    }
}

/// Each of them gets at a player who only stands there.
#[test]
fn hunters_hurt() {
    let mut idle = Vec::new();
    for kind in KINDS.into_iter().filter(|k| k.wild() && !k.tame()) {
        for (great, soft) in [(false, SAND), (true, DIRT)] {
            let mut r = meadow(Class::Sword, soft, MIDNIGHT);
            if kind == Kind::Wight {
                mound(&mut r, [100, 30, 50]);
            }
            let id = put(&mut r, kind, 100.0, 50.0);
            if great {
                r.fresh.last_mut().unwrap().grow();
            }
            let (mut lost, mut first) = (0.0, 0);
            for t in 0..1200 {
                r.hero.hp = 500.0;
                r.arm.poison = 0;
                r.tick(&Input::default());
                lost += 500.0 - r.hero.hp;
                first = if first == 0 && lost > 0.0 { t } else { first };
            }
            eprintln!("{kind:?} {great}: {lost:.0} lost in 20 s, first at {first}, {:?}", it(&r, id).map(|f| (f.state, f.mode, f.a.p.arr(), f.hp)));
            if lost < 3.0 {
                idle.push((kind, great));
            }
        }
    }
    assert!(idle.is_empty(), "{idle:?}");
}

#[test]
fn game_runs_and_is_eaten() {
    for kind in KINDS.into_iter().filter(|k| k.tame()) {
        let mut r = meadow(Class::Bow, TURF, NOON);
        let id = put(&mut r, kind, 100.0, 70.0);
        wait(&mut r, 150);
        let f = it(&r, id).unwrap();
        let far = (f.a.p - r.me.p).len();
        assert!(far > 65.0, "{kind:?} is {far} away");
        // Shot, it leaves something to eat and nothing else.
        let i = r.foes.iter().position(|f| f.id == id).unwrap();
        let xp = r.hero.xp;
        for _ in 0..4 {
            r.strike(i, 30.0, V3::ZERO, Blow::Shot);
        }
        assert_eq!(r.hero.xp, xp);
        assert!(r.drops.iter().all(|d| d.what == Loot::Morsel) && (kind == Kind::Bird || !r.drops.is_empty()), "{kind:?}");
        // And that makes one well.
        if kind == Kind::Deer {
            let p = r.me.p + V3::UP;
            r.drops.iter_mut().for_each(|d| d.p = p);
            r.hero.hp = 30.0;
            for _ in 0..60 {
                r.tick(&Input::default());
            }
            assert!(r.hero.hp >= 49.0 && r.drops.is_empty(), "{}", r.hero.hp);
        }
    }
    // Wolves hunt whoever is about.
    let mut r = meadow(Class::Bow, TURF, NOON);
    r.me.p = v3(20.0, 30.0, 20.0);
    let hare = put(&mut r, Kind::Hare, 200.0, 200.0);
    let wolf = put(&mut r, Kind::Wolf, 200.0, 170.0);
    r.fresh.last_mut().unwrap().awake = false;
    wait(&mut r, 900);
    assert!(it(&r, hare).is_none() || (it(&r, hare).unwrap().a.p - v3(200.0, 30.0, 200.0)).len() > 50.0);
    assert!(it(&r, wolf).is_some());
}

#[test]
fn wolves_go_round_and_mind_fire() {
    let mut r = meadow(Class::Sword, TURF, NOON);
    let all = [put(&mut r, Kind::Wolf, 80.0, 40.0), put(&mut r, Kind::Wolf, 100.0, 40.0), put(&mut r, Kind::Wolf, 120.0, 40.0)];
    let mut round = 0;
    for _ in 0..600 {
        wait(&mut r, 1);
        let me = r.me.p;
        let ways: Vec<V3> = all.iter().filter_map(|&i| it(&r, i)).map(|f| (f.a.p - me).flat().unit()).collect();
        round += (ways.len() == 3 && ways.iter().any(|a| ways.iter().any(|b| a.dot(*b) < -0.3))) as u32;
    }
    assert!(round > 200, "on both sides for {round} ticks");
    // Behind a ring of flames one is left in peace.
    let mut r = meadow(Class::Sword, STONE, NOON);
    put(&mut r, Kind::Wolf, 100.0, 40.0);
    let mut lost = 0.0;
    for _ in 0..500 {
        for k in 0..60 {
            let a = k as f32 * 0.105;
            r.site.w.set([(100.0 + a.cos() * 20.0) as i32, 30, (100.0 + a.sin() * 20.0) as i32], EMBER);
        }
        r.hero.hp = 100.0;
        r.tick(&Input::default());
        lost += 100.0 - r.hero.hp;
    }
    assert!(lost < 1.0, "{lost}");
}

#[test]
fn a_crow_is_a_thief() {
    let mut r = meadow(Class::Bow, TURF, NOON);
    r.hero.gold = 50;
    let id = put(&mut r, Kind::Crow, 100.0, 60.0);
    let took = (0..900).any(|_| {
        wait(&mut r, 1);
        r.hero.gold < 50
    });
    assert!(took);
    let n = it(&r, id).unwrap().load;
    assert_eq!(r.hero.gold + n, 50);
    wait(&mut r, 120);
    assert!((it(&r, id).unwrap().a.p - r.me.p).len() > 60.0, "it makes off");
    let i = r.foes.iter().position(|f| f.id == id).unwrap();
    r.strike(i, 50.0, V3::ZERO, Blow::Shot);
    let back: u32 = r.drops.iter().map(|d| if let Loot::Coins(n) = d.what { n } else { 0 }).sum();
    assert!(back >= n, "{back} of {n}");
}

#[test]
fn a_lurker_pulls_and_lets_go() {
    let mut r = meadow(Class::Sword, DIRT, NOON);
    let id = put(&mut r, Kind::Lurker, 100.0, 48.0);
    wait(&mut r, 120);
    assert!(it(&r, id).unwrap().phase == 1 && count(&r.site.w, QUICKSAND) > 300, "{:?}", it(&r, id).map(|f| (f.state, f.mode, f.a.p, f.hp)));
    let held = (0..600).any(|_| {
        wait(&mut r, 1);
        it(&r, id).unwrap().state == State::Do(Move::Gulp)
    });
    assert!(held);
    let from = r.me.p.z;
    wait(&mut r, 40);
    assert!(r.me.p.z < from - 8.0, "{from} {}", r.me.p.z);
    // A dodge gets one free.
    r.tick(&Input { dodge: true, ..Default::default() });
    r.tick(&Input::default());
    assert!(it(&r, id).unwrap().state != State::Do(Move::Gulp));
}

#[test]
fn water_puts_out_a_wisp_and_fire_keeps_a_troll_from_healing() {
    let mut r = meadow(Class::Staff, TURF, NOON);
    let id = put(&mut r, Kind::Wisp, 100.0, 60.0);
    wait(&mut r, 30);
    let p = it(&r, id).unwrap().a.mid();
    r.site.w.splash(p, 7.0, WATER, 256);
    wait(&mut r, 8);
    assert!(it(&r, id).is_none(), "{:?}", it(&r, id).map(|f| (f.state, f.mode, f.a.p, f.hp)));

    let healed = |burnt: bool| {
        let mut r = meadow(Class::Staff, STONE, NOON);
        let id = put(&mut r, Kind::Troll, 200.0, 200.0);
        wait(&mut r, 2);
        let i = r.foes.iter().position(|f| f.id == id).unwrap();
        r.foes[i].hp *= 0.5;
        if burnt {
            r.foes[i].burn = 30;
        }
        let was = r.foes[i].hp;
        wait(&mut r, 260);
        it(&r, id).unwrap().hp - was
    };
    let (well, ill) = (healed(false), healed(true));
    assert!(well > 9.0 && ill <= 0.0, "{well} {ill}");
}

#[test]
fn a_wight_keeps_to_its_mound() {
    let mut r = meadow(Class::Sword, DIRT, NOON);
    mound(&mut r, [100, 30, 50]);
    let id = put(&mut r, Kind::Wight, 100.0, 50.0);
    wait(&mut r, 300);
    assert!(it(&r, id).unwrap().hidden(), "it sleeps by day");
    r.hero.time = crate::sky::tick_at(MIDNIGHT);
    let up = |r: &mut Run| (0..600).any(|_| {
        wait(r, 1);
        r.foes.iter().any(|f| f.id == id && !f.hidden() && f.state == State::Go)
    });
    assert!(up(&mut r), "and gets up by night");
    // Cut down it comes back, twice.
    for k in 0..3 {
        let i = r.foes.iter().position(|f| f.id == id).unwrap();
        while r.foes.get(i).is_some_and(|f| f.id == id && !f.hidden() && f.hp > 0.0) {
            r.strike(i, 12.0, V3::ZERO, Blow::Blade);
        }
        wait(&mut r, 2);
        assert_eq!(it(&r, id).is_some(), k < 2, "after {k}");
        if k < 2 {
            assert!(up(&mut r));
        }
    }
    // The sun is the end of one that can't go home.
    let mut r = meadow(Class::Sword, STONE, NOON);
    let id = put(&mut r, Kind::Wight, 100.0, 50.0);
    wait(&mut r, 800);
    assert!(it(&r, id).is_none(), "{:?}", it(&r, id).map(|f| (f.state, f.mode, f.a.p, f.hp)));
}

#[test]
fn a_boar_runs_its_head_in() {
    let dazed = |m: Mat| {
        let mut r = meadow(Class::Sword, STONE, NOON);
        fill(&mut r.site.w, [60, 30, 116], [140, 60, 122], m);
        r.site.w.begin();
        let id = put(&mut r, Kind::Boar, 100.0, 40.0);
        let mut n = 0;
        for _ in 0..500 {
            // One steps aside in time.
            r.me.p = v3(if it(&r, id).is_some_and(|f| matches!(f.state, State::Do(_))) { 124.0 } else { 100.0 }, 30.0, 100.0);
            wait(&mut r, 1);
            n += it(&r, id).is_some_and(|f| f.state == State::Dazed) as u32;
        }
        n
    };
    let (rock, earth) = (dazed(ROCK), dazed(DIRT));
    assert!(rock > 40, "{rock}");
    assert!(earth < rock, "{earth} of {rock}");
}

#[test]
fn every_land_has_its_own() {
    for land in 0..7 {
        let r = country(1, land);
        let (game, foes) = (r.foes.iter().filter(|f| f.kind.tame()).count(), r.foes.iter().filter(|f| f.kind.wild() && !f.kind.tame()).count());
        eprintln!("{}: {game} game, {foes} hunters: {:?}", ALL[land].name(), r.foes.iter().map(|f| f.kind).collect::<Vec<_>>());
        assert!(game > 1 && foes > 0 && game + foes > 8, "{}", ALL[land].name());
        assert!(r.foes.iter().any(|f| f.kind == hunters(ALL[land])[0].who), "{}", ALL[land].name());
    }
}

#[test]
fn others_come_along() {
    let mut r = country(1, 2);
    let n = r.foes.len();
    r.foes.clear();
    for k in 1..12 {
        r.tick = k * 1800;
        r.wander();
    }
    let come = r.fresh.len();
    assert!(come > 2 && come <= n + 4, "{come} of {n}");
    assert!(r.fresh.iter().all(|f| (f.a.p - r.me.p).len() > 100.0 && r.site.w.free(f.a.p + v3(-f.a.r, 0.2, -f.a.r), f.a.p + v3(f.a.r, f.a.h, f.a.r))));
}
