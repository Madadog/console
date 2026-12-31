//! Relics, trials and rare rooms: that each does as it says.

use crate::arms::*;
use crate::cells::*;
use crate::foes::{Blow, Kind};
use crate::gen::*;
use crate::maths::*;
use crate::player::Hero;
use crate::relics::*;
use crate::run::*;
use crate::shots::Shell;
use crate::stalls::*;
use crate::stuff::*;
use crate::tests::*;

fn with(k: Relic) -> Run {
    let mut r = field(Class::Sword);
    r.bestow(k);
    r
}
fn wait(r: &mut Run, n: u32) {
    (0..n).for_each(|_| r.tick(&Input::default()));
}
fn go() -> Input {
    Input { ahead: 1.0, ..Default::default() }
}
fn foe(r: &mut Run, k: Kind, p: V3) -> usize {
    r.spawn(k, p);
    r.foes.append(&mut r.fresh);
    r.foes.last_mut().unwrap().awake = true;
    r.foes.len() - 1
}

#[test]
fn golden_touch_pays() {
    let mut r = with(Relic::Midas);
    let i = foe(&mut r, Kind::Skeleton, v3(100.0, 10.0, 85.0));
    r.strike(i, 900.0, V3::ZERO, Blow::Blade);
    assert!(r.site.bodies.list.iter().any(|b| b.cells.iter().any(|c| c.1 == GILT)));
    r.drops.clear();
    wait(&mut r, 5);
    for b in r.site.bodies.list.iter().map(|b| b.pos).collect::<Vec<_>>() {
        r.site.dig(b, 6.0, 1);
    }
    wait(&mut r, 1);
    assert!(r.drops.iter().any(|d| matches!(d.what, Loot::Coins(_))));
}

#[test]
fn walks_on_water_and_lava() {
    for m in [WATER, LAVA] {
        let run = |owns: bool| {
            let mut r = if owns { with(Relic::Tread) } else { field(Class::Sword) };
            fill(&mut r.site.w, [80, 2, 40], [120, 9, 90], m);
            fill(&mut r.site.w, [80, 9, 40], [120, 10, 90], AIR);
            r.site.w.begin();
            let mut low = 99.0f32;
            for _ in 0..90 {
                r.hero.hp = 60.0;
                r.tick(&go());
                low = low.min(r.me.p.y);
            }
            low
        };
        assert!(run(true) > 7.5 && run(false) < 7.0, "{m}: {} {}", run(true), run(false));
    }
}

#[test]
fn claws_dig_and_no_more_than_needed() {
    let far = |owns: bool| {
        let mut r = if owns { with(Relic::Mole) } else { field(Class::Sword) };
        fill(&mut r.site.w, [70, 10, 50], [130, 60, 88], ROCK);
        r.site.w.begin();
        for _ in 0..300 {
            r.tick(&go());
        }
        (r.me.p.z, r.site.w.solid(v3(100.0, 40.0, 70.0)), r.me.p.y)
    };
    let (own, bare) = (far(true), far(false));
    assert!(own.0 < 60.0 && own.1 && own.2 > 7.0, "{own:?}");
    assert!(bare.0 > 88.0);
}

#[test]
fn fire_and_lava_do_nothing_to_a_salamander() {
    let mut r = with(Relic::Salamander);
    fill(&mut r.site.w, [90, 6, 90], [110, 10, 110], LAVA);
    r.site.w.begin();
    let hp = r.hero.hp;
    wait(&mut r, 120);
    assert_eq!(r.hero.hp, hp);
    let mut r = with(Relic::Salamander);
    let mut flames = 0;
    for t in 0..20 {
        r.tick(&Input { dodge: t == 2, ..go() });
        flames = flames.max(count(&r.site.w, FIRE));
    }
    assert!(flames > 5, "{flames}");
}

#[test]
fn an_hourglass_slows_foes() {
    let far = |owns: bool| {
        let mut r = if owns { with(Relic::Hourglass) } else { field(Class::Sword) };
        let i = foe(&mut r, Kind::Skeleton, v3(100.0, 10.0, 20.0));
        r.hurt(1.0, None, "A TEST");
        let from = r.foes[i].a.p;
        wait(&mut r, 90);
        (r.foes[i].a.p - from).len()
    };
    assert!(far(true) < far(false) * 0.6, "{} {}", far(true), far(false));
}

#[test]
fn a_pact_costs_health_and_never_kills() {
    let mut r = with(Relic::Pact);
    let (mut n, hp) = (0, r.hero.hp);
    for t in 0..200 {
        let before = r.hero.hp;
        r.tick(&Input { special: t % 4 < 2, ..Default::default() });
        n += (r.hero.hp < before) as u32;
    }
    assert!(n > 5 && r.hero.hp < hp, "{n}");
    r.hero.hp = 0.5;
    r.arm.cool = 0;
    r.bleed_for_special();
    assert!(r.hero.hp == 0.5);
}

#[test]
fn shots_bend_and_coins_come() {
    let hit = |owns: bool| {
        let mut r = if owns { with(Relic::Lodestone) } else { field(Class::Sword) };
        let hp = r.hero.hp;
        r.shoot(v3(100.0, 21.0, 20.0), v3(0.0, 0.0, 150.0), Shell::Arrow, 5.0, false);
        wait(&mut r, 80);
        r.hero.hp < hp
    };
    assert!(hit(false) && !hit(true), "{} {}", hit(false), hit(true));
    let mut r = with(Relic::Lodestone);
    r.spill(v3(100.0, 12.0, 40.0), Loot::Coins(5));
    wait(&mut r, 240);
    assert!(r.hero.gold >= 5);
}

#[test]
fn a_cloud_lifts_and_costs() {
    let top = |owns: bool| {
        let mut r = if owns { with(Relic::Cloud) } else { field(Class::Hammer) };
        r.hero.boons = Hero::new(Class::Sword).boons;
        let mut top = 0.0f32;
        for t in 0..200 {
            r.tick(&Input { jump: t % 16 < 8, ..Default::default() });
            top = top.max(r.me.p.y);
        }
        top
    };
    assert!(top(true) > top(false) + 30.0, "{} {}", top(true), top(false));
    let lost = |mut r: Run| {
        let hp = r.hero.hp;
        r.hurt(10.0, None, "A TEST");
        hp - r.hero.hp
    };
    assert!((lost(with(Relic::Cloud)) / lost(field(Class::Sword)) - 1.2).abs() < 0.01);
}

#[test]
fn an_idol_is_stone_and_bursts() {
    let mut r = with(Relic::Idol);
    let i = foe(&mut r, Kind::Golem, v3(100.0, 10.0, 84.0));
    wait(&mut r, STILL + 2);
    let hp = r.hero.hp;
    assert!(r.stony() && !r.hurt(20.0, None, "A TEST") && r.hero.hp == hp);
    let was = r.foes[i].hp;
    r.tick(&go());
    assert!(!r.stony() && r.foes[i].hp < was);
}

#[test]
fn wisps_hunt() {
    let mut r = with(Relic::Lantern);
    let i = foe(&mut r, Kind::Bat, v3(100.0, 14.0, 80.0));
    r.strike(i, 900.0, V3::ZERO, Blow::Blade);
    assert_eq!(r.wonders.wisps.len(), 1);
    let j = foe(&mut r, Kind::Golem, v3(100.0, 10.0, 50.0));
    let id = r.foes[j].id;
    let was = r.foes[j].hp;
    let mut least = was;
    for _ in 0..300 {
        r.hero.hp = 90.0;
        r.tick(&Input::default());
        least = least.min(r.foes.iter().find(|f| f.id == id).map_or(0.0, |f| f.hp));
    }
    assert!(least < was && r.wonders.wisps.is_empty());
}

#[test]
fn coins_take_blows() {
    let mut r = with(Relic::Purse);
    r.hero.gold = 45;
    let hp = r.hero.hp;
    r.hurt(10.0, None, "A TEST");
    assert!(r.hero.hp == hp && r.hero.gold == 15);
    r.arm.safe = 0;
    r.hurt(10.0, None, "A TEST");
    assert!((hp - r.hero.hp - 5.0).abs() < 0.1 && r.hero.gold == 0);
}

#[test]
fn a_shadow_draws_and_bursts() {
    let mut r = with(Relic::Shadow);
    let i = foe(&mut r, Kind::Golem, v3(100.0, 10.0, 114.0));
    let was = r.foes[i].hp;
    r.tick(&Input { dodge: true, ..go() });
    assert!(r.tricks.decoy.as_ref().is_some_and(|d| d.shadow));
    wait(&mut r, 90);
    assert!(r.tricks.decoy.is_none() && r.foes[i].hp < was);
}

#[test]
fn bombs_come_back() {
    let mut r = with(Relic::Horn);
    assert!(r.hero.count(Tool::Bomb) > 2);
    r.hero.tools.clear();
    wait(&mut r, 430);
    assert_eq!(r.hero.count(Tool::Bomb), 1);
    wait(&mut r, 1500);
    assert_eq!(r.hero.count(Tool::Bomb), 3);
}

/// On a layer without a boss there is a trial: its doors shut, three waves
/// come, and there is a relic at the end. Whoever leaves has lost.
#[test]
fn trials_are_won_and_lost() {
    for lose in [false, true] {
        let mut r = Run::at(Hero::new(Class::Sword), 2, 6);
        let k = r.stalls.iter().position(|s| s.kind == StallKind::Trial).expect("a trial");
        let room = *r.layer.rooms.iter().find(|p| p.holds(r.stalls[k].p)).unwrap();
        r.me.p = r.stalls[k].p + v3(14.0, -6.0, 0.0);
        r.me.v = V3::ZERO;
        r.tick(&Input { take: true, ..Default::default() });
        assert!(r.trial.is_some());
        let gates = count(&r.site.w, BEDROCK);
        let mut seen = 0;
        for t in 0..4000 {
            r.hero.hp = 90.0;
            r.tick(&Input::default());
            seen = seen.max(r.trial.as_ref().map_or(0, |t| t.wave));
            if lose {
                r.me.p = r.layer.rooms.iter().find(|p| p.f == room.f && p.cx != room.cx && !matches!(p.kind, Room::Exit | Room::Start)).unwrap().mid() + v3(20.0, 1.0, 50.0);
                r.me.v = V3::ZERO;
            } else if t % 40 == 0 {
                for i in 0..r.foes.len() {
                    if room.holds(r.foes[i].a.p) {
                        r.strike(i, 9999.0, V3::ZERO, Blow::Blade);
                    }
                }
            }
            if r.trial.is_none() {
                break;
            }
        }
        let now = count(&r.site.w, BEDROCK);
        assert!(r.trial.is_none() && now + 500 < gates, "lose {lose}: wave {seen}, {:?}, {gates} {now}", r.foes.iter().filter(|f| room.holds(f.a.p)).map(|f| (f.kind, f.hp)).collect::<Vec<_>>());
        if lose {
            assert!(r.stalls[k].used && r.stalls[k].offer.is_none());
            continue;
        }
        assert_eq!(seen, 3);
        r.me.p = r.stalls[k].p + v3(14.0, -6.0, 0.0);
        r.cards = None;
        r.browse(k);
        assert!(matches!(r.cards.unwrap().cards[0], Some(Card::Relic(_))));
        assert!(r.choose(0) && r.hero.relics.count_ones() == 1 && r.stalls[k].used);
    }
}

/// Each rare room turns up somewhere, and about as often as it should.
#[test]
fn rare_rooms_turn_up() {
    let mut n = [0; 16];
    let mut all = 0;
    for seed in 0..300 {
        for depth in 1..8 {
            let b = (0..9).find(|&b| std::ptr::eq(&BIOMES[b], biome(depth, seed))).unwrap_or(9);
            if let Some(r) = Rare::of(b, depth, seed) {
                n[RARES.iter().position(|&x| x == r).unwrap()] += 1;
                all += 1;
            }
        }
    }
    assert!(n.iter().all(|&n| n > 8), "{n:?}");
    assert!((800..1100).contains(&all), "{all}");
}

/// The lamp on its chain, let go, opens the vault.
#[test]
fn the_contraption_works() {
    let all: Vec<(u32, u32)> = (0..400).flat_map(|s| [(1, s), (2, s)]).filter(|&(d, s)| {
        let b = if d == 1 { 0 } else { (0..9).find(|&b| std::ptr::eq(&BIOMES[b], biome(d, s))).unwrap() };
        Rare::of(b, d, s) == Some(Rare::Contraption)
    }).take(5).collect();
    assert_eq!(all.len(), 5);
    for (depth, seed) in all {
        contraption(depth, seed);
    }
}

fn contraption(depth: u32, seed: u32) {
    let mut r = Run::at(Hero::new(Class::Sword), depth, seed);
    let p = *r.layer.rooms.iter().find(|p| p.rare == Some(Rare::Contraption)).expect("a contraption");
    r.foes.clear();
    r.me.p = p.mid() + v3(-10.0, 0.0, -90.0);
    r.me.v = V3::ZERO;
    // Whether one gets through the wall somewhere.
    let open = |r: &Run| (44..55).any(|z| (0..7).any(|y| r.site.w.free(p.mid() + v3(28.0, y as f32 + 0.1, z as f32), p.mid() + v3(36.0, y as f32 + 14.0, z as f32 + 6.0))));
    assert!(!open(&r));
    r.site.dig(p.mid() + v3(-60.0, 90.0, -50.0), 4.0, 3);
    let from = (0..2500).find(|_| {
        r.tick(&Input::default());
        r.tick % 20 == 0 && open(&r)
    });
    eprintln!("open after {from:?}");
    assert!(from.is_some_and(|t| t > 200), "{from:?}");
}

/// Prints which layers have which rare room, or a trial, for looking at them.
#[test]
#[ignore]
fn where_rare() {
    let mut left = RARES.to_vec();
    for s in 1..400u32 {
        for d in 1..=7 {
            let b = if d == 1 { 0 } else { (0..10).find(|&b| std::ptr::eq(&BIOMES[b], biome(d, s))).unwrap() };
            if let Some(r) = Rare::of(b, d, s) {
                if let Some(i) = left.iter().position(|&x| x == r) {
                    left.remove(i);
                    println!("{r:?} {d} {s}");
                }
            }
        }
    }
}
