//! Tests of the open country: what each of its creatures does, and who lives
//! where in it.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::haunts::*;
use crate::lands::{lots, Mark};
use crate::sim::*;
use crate::tests::count;
use crate::tests_foes::{fill, hall, put, until};
use crate::wilds::*;
use crate::world::*;
use std::collections::BTreeMap;

const NOON: u32 = 1;
const NIGHT: u32 = 18_001;
/// Where the ground begins in a meadow.
const TURF: i32 = 270;

/// The hall of the other tests under the open sky, with earth of some sort for
/// a floor.
fn meadow(ground: Mat, when: u32) -> Run {
    let mut r = hall();
    r.world.floor.lay.tract = Tract { land: HOME, depth: 0 };
    r.ticks = when;
    fill(&mut r, 20, TURF, 472, 30, ground);
    r.p.a = Actor::new(256.0, TURF as f32, 8, 14);
    r
}

fn beast(r: &mut Run, kind: Foe, x: f32) -> usize {
    put(r, kind, None, x, TURF as f32)
}

fn rest(r: &mut Run, n: u32) {
    until(r, n, |_| false);
}

fn hurt(r: &Run) -> bool {
    r.p.hp < r.p.max_hp
}

// ------------------------------------------------------------------ creatures

#[test]
fn wolves_come_from_both_sides() {
    let mut r = meadow(CLAY, NOON);
    for x in [70.0, 95.0, 120.0] {
        beast(&mut r, Foe::Wolf, x);
    }
    let split = until(&mut r, 700, |r| {
        let on = |side: f32| r.mobs.iter().any(|m| (m.a.mid().0 - r.p.a.mid().0) * side > 12.0);
        on(1.0) && on(-1.0)
    });
    assert!(split.is_some(), "all of them on one side");
    assert!(until(&mut r, 400, hurt).is_some(), "and they never bit");
}

#[test]
fn a_wolf_that_sees_the_player_wakes_the_pack() {
    let mut r = meadow(CLAY, NOON);
    beast(&mut r, Foe::Wolf, 150.0);
    let far = beast(&mut r, Foe::Wolf, 40.0);
    r.mobs[far].awake = false;
    rest(&mut r, 3);
    assert!(r.mobs.iter().all(|m| m.awake));
}

#[test]
fn wolves_keep_away_from_a_fire() {
    let mut r = meadow(ROCK, NOON);
    for x in [60.0, 90.0, 420.0] {
        beast(&mut r, Foe::Wolf, x);
    }
    r.p.a = Actor::new(256.0, TURF as f32, 8, 14);
    for t in 0..900 {
        // Two campfires with the player between them.
        for x in [224, 230, 286, 292] {
            r.world.grid.set(x, TURF - 2 - t % 3, cell(FIRE, 12));
        }
        r.tick(&Input::default());
    }
    assert!(!hurt(&r) && r.mobs.len() == 3);
    rest(&mut r, 900);
    assert!(hurt(&r), "once it is out they come");
}

#[test]
fn a_boar_ploughs_up_the_ground_and_stuns_itself_on_rock() {
    let charge = |wall: Mat| {
        let mut r = meadow(CLAY, NOON);
        fill(&mut r, 340, TURF - 40, 16, 40, wall);
        r.p.a = Actor::new(440.0, TURF as f32, 8, 14);
        let i = beast(&mut r, Foe::Boar, 180.0);
        r.mobs[i].act = Act::Charge;
        let row = count(&r.world.grid, CLAY);
        let done = until(&mut r, 240, |r| r.mobs[0].act == Act::Stagger || r.mobs[0].a.mid().0 > 370.0).unwrap();
        assert!(done > 20 && r.mobs[0].a.mid().0 > 300.0, "{:?}", r.mobs[0].a.mid());
        let left = count(&r.world.grid, CLAY);
        assert!(left < row - 20 || wall == CLAY, "no furrow: {row} and {left}");
        (r.mobs[0].act == Act::Stagger, r.mobs[0].hp < r.mobs[0].max_hp)
    };
    assert_eq!(charge(ROCK), (true, true), "rock stops it, and hurts");
    assert_eq!(charge(WOOD), (true, true), "so does a tree");
    assert!(!charge(CLAY).0, "a bank of earth doesn't");
}

#[test]
fn a_boar_is_wound_up_before_it_charges() {
    let mut r = meadow(CLAY, NOON);
    beast(&mut r, Foe::Boar, 100.0);
    until(&mut r, 400, |r| r.mobs[0].act == Act::Wind).unwrap();
    let t = until(&mut r, 100, |r| r.mobs[0].act == Act::Charge).unwrap();
    assert!(t > 30, "only {t} ticks");
    assert!(until(&mut r, 120, hurt).is_some());
}

#[test]
fn a_crow_makes_off_with_gold_and_drops_it_when_shot() {
    let mut r = meadow(CLAY, NOON);
    r.p.gold = 40;
    beast(&mut r, Foe::Crow, 200.0);
    assert!(until(&mut r, 900, |r| r.p.gold < 40).is_some());
    let took = 40 - r.p.gold;
    assert_eq!(r.mobs[0].load.len() as u32, took);
    let from = r.mobs[0].a.mid().0;
    rest(&mut r, 60);
    let away = |r: &Run, x: f32| (x - r.p.a.mid().0).abs();
    assert!(away(&r, r.mobs[0].a.mid().0) > away(&r, from) + 20.0, "it stays for more");
    r.wound(0, 1e3, 0.0, 0.0);
    rest(&mut r, 90);
    assert!(r.mobs.is_empty());
    let coins = count(&r.world.grid, COIN) as u32 + r.p.gold;
    assert!(coins + 2 >= 40, "{coins} coins of 40 left, {took} taken");
}

#[test]
fn a_crow_picks_up_coins_that_lie_about() {
    let mut r = meadow(CLAY, NOON);
    fill(&mut r, 180, TURF - 1, 5, 1, COIN);
    beast(&mut r, Foe::Crow, 160.0);
    assert!(until(&mut r, 400, |r| !r.mobs[0].load.is_empty()).is_some());
    assert!(!hurt(&r));
}

#[test]
fn a_lurker_wallows_and_pulls_in_whoever_comes_near() {
    let mut r = meadow(CLAY, NOON);
    r.p.a = Actor::new(330.0, TURF as f32, 8, 14);
    beast(&mut r, Foe::Lurker, 180.0);
    assert!(until(&mut r, 200, |r| r.mobs[0].hidden()).is_some(), "it can't get into the mud");
    assert!(count(&r.world.grid, QUICKSAND) > 150);
    r.p.a = Actor::new(r.mobs[0].a.mid().0 + 74.0, TURF as f32, 8, 14);
    assert!(until(&mut r, 400, |r| r.mobs[0].act == Act::Hurl).is_some());
    let off = |r: &Run| (r.p.a.mid().0 - r.mobs[0].a.mid().0).abs();
    let far = off(&r);
    assert!(until(&mut r, 200, |r| off(r) < far - 30.0).is_some(), "still {} off", off(&r));
}

#[test]
fn a_dodge_shakes_off_a_lurker() {
    let mut r = meadow(CLAY, NOON);
    r.p.a = Actor::new(330.0, TURF as f32, 8, 14);
    beast(&mut r, Foe::Lurker, 180.0);
    until(&mut r, 200, |r| r.mobs[0].hidden()).unwrap();
    r.p.a = Actor::new(r.mobs[0].a.mid().0 + 78.0, TURF as f32, 8, 14);
    until(&mut r, 400, |r| r.mobs[0].act == Act::Hurl).unwrap();
    rest(&mut r, 10);
    assert_eq!(r.mobs[0].act, Act::Hurl);
    r.tick(&Input { dodge: true, walk: 1, ..Default::default() });
    rest(&mut r, 2);
    assert_eq!(r.mobs[0].act, Act::Back);
}

#[test]
fn a_skate_swims_in_sand_and_not_in_rock() {
    let mut r = meadow(SAND, NOON);
    let i = beast(&mut r, Foe::Skate, 120.0);
    r.mobs[i].awake = false;
    assert!(until(&mut r, 60, |r| r.mobs[0].hidden()).is_some());
    r.mobs[0].awake = true;
    assert!(until(&mut r, 900, hurt).is_some(), "at {:?}", r.mobs[0].a.mid());
    // On rock, out of its reach.
    let mut r = meadow(SAND, NOON);
    fill(&mut r, 256, TURF, 236, 30, ROCK);
    r.p.a = Actor::new(400.0, TURF as f32, 8, 14);
    let i = beast(&mut r, Foe::Skate, 120.0);
    r.mobs[i].awake = false;
    until(&mut r, 60, |r| r.mobs[0].hidden()).unwrap();
    r.mobs[0].awake = true;
    for _ in 0..900 {
        r.tick(&Input::default());
        assert!(!r.mobs[0].hidden() || r.mobs[0].a.mid().0 < 260.0);
    }
    assert!(!hurt(&r));
}

#[test]
fn a_skate_that_lands_on_rock_lies_there() {
    let mut r = meadow(ROCK, NOON);
    let i = beast(&mut r, Foe::Skate, 200.0);
    r.mobs[i].act = Act::Charge;
    assert!(until(&mut r, 120, |r| r.mobs[0].act == Act::Stagger).is_some());
}

#[test]
fn a_wisp_sets_the_grass_alight_and_water_puts_it_out() {
    let mut r = meadow(CLAY, NOON);
    fill(&mut r, 20, TURF - 2, 472, 2, MOSS);
    r.p.a = Actor::new(256.0, TURF as f32 - 2.0, 8, 14);
    beast(&mut r, Foe::Wisp, 180.0);
    let lit = |r: &Run| count(&r.world.grid, FIRE) + count(&r.world.grid, EMBER) > 0;
    let moss = count(&r.world.grid, MOSS);
    assert!(until(&mut r, 900, lit).is_some());
    rest(&mut r, 300);
    assert!(count(&r.world.grid, MOSS) < moss - 20);
    let (x, y) = r.mobs[0].a.mid();
    fill(&mut r, x as i32 - 10, y as i32 - 10, 20, 20, WATER);
    rest(&mut r, 3);
    assert!(r.mobs.is_empty(), "it burns under water");
}

#[test]
fn a_troll_throws_what_it_digs_up() {
    for (ground, ball) in [(SNOW, ICE), (ROCK, STONE)] {
        let mut r = meadow(ground, NOON);
        fill(&mut r, 20, TURF + 12, 472, 18, ROCK);
        r.p.a = Actor::new(400.0, TURF as f32, 8, 14);
        beast(&mut r, Foe::Troll, 200.0);
        let bodies = r.world.stats().0;
        assert!(until(&mut r, 500, |r| r.world.stats().0 > bodies).is_some(), "it has thrown nothing");
        assert!(r.world.bodies.iter().flatten().any(|b| b.cells.iter().any(|c| (c >> 8) as Mat == ball)), "not {ball}");
    }
}

#[test]
fn a_trolls_wounds_close_unless_they_are_burnt() {
    let heals = |burnt: bool| {
        let mut r = meadow(ROCK, NOON);
        let i = beast(&mut r, Foe::Troll, 120.0);
        r.mobs[i].hp *= 0.4;
        let hp = r.mobs[i].hp;
        if burnt {
            r.mobs[i].aim.1 = 300.0;
        }
        rest(&mut r, 240);
        r.mobs[0].hp - hp
    };
    assert!(heals(false) > 5.0 && heals(true) <= 0.0);
}

/// A wight in its mound at x = 200, and the player next to it.
fn grave(when: u32) -> Run {
    let mut r = meadow(CLAY, when);
    for x in -MOUND.0..=MOUND.0 {
        let h = (MOUND.1 as f32 * (1.0 - (x as f32 / MOUND.0 as f32).powi(2)).sqrt()) as i32;
        fill(&mut r, 200 + x, TURF - h, 1, h, CLAY);
    }
    let mut m = Mob::new(Foe::Wight, None, 1, 200.0, (TURF - MOUND.1) as f32);
    m.awake = false;
    r.mobs.push(m);
    until(&mut r, 60, |r| r.mobs[0].hidden()).expect("no rest in that mound");
    r
}

#[test]
fn a_wight_sleeps_by_day_and_gets_up_at_night() {
    let mut r = grave(NOON);
    rest(&mut r, 400);
    assert!(r.mobs[0].hidden() && !hurt(&r));
    let mut r = grave(NIGHT);
    assert!(until(&mut r, 300, |r| r.mobs[0].act == Act::Wind).is_some());
    assert!(until(&mut r, 600, hurt).is_some());
}

#[test]
fn a_wight_cut_down_is_back_in_its_mound() {
    let mut r = grave(NIGHT);
    let up = |r: &Run| r.mobs.first().is_some_and(|m| m.act == Act::Roam);
    let mut rises = 0;
    while until(&mut r, 900, up).is_some() {
        rises += 1;
        assert!(rises < 5, "it never stays dead");
        r.wound(0, r.mobs[0].hp + 1.0, 0.0, 0.0);
        rest(&mut r, 12);
        r.p.a = Actor::new(256.0, TURF as f32, 8, 14);
    }
    assert_eq!(rises, 3);
    // Not if there is no mound to go back to.
    let mut r = grave(NIGHT);
    until(&mut r, 900, up).unwrap();
    fill(&mut r, 180, TURF - 14, 40, 14, EMPTY);
    r.wound(0, r.mobs[0].hp + 1.0, 0.0, 0.0);
    rest(&mut r, 12);
    assert!(r.mobs.is_empty());
}

/// A kept run only knows who lay in the ground, and where.
#[test]
fn whoever_lies_in_the_ground_does_so_after_a_break() {
    for kind in [Foe::Wight, Foe::Skate, Foe::Lurker] {
        let mut r = if kind == Foe::Wight { grave(NOON) } else { meadow(CLAY, NOON) };
        if kind != Foe::Wight {
            let i = beast(&mut r, kind, 200.0);
            r.mobs[i].awake = false;
            r.p.a = Actor::new(440.0, TURF as f32, 8, 14);
            until(&mut r, 300, |r| r.mobs[0].hidden()).unwrap();
        }
        let a = r.mobs[0].a;
        let mut m = Mob::new(kind, None, 1, a.mid().0, a.y + a.h as f32);
        (m.act, m.awake) = (Act::Hide, false);
        r.mobs = vec![m];
        rest(&mut r, 8);
        assert!(r.mobs[0].hidden() && (r.mobs[0].a.y - a.y).abs() < 4.0, "{kind:?}");
        r.ticks = NIGHT;
        r.p.a = Actor::new(256.0, TURF as f32, 8, 14);
        assert!(until(&mut r, 900, hurt).is_some(), "{kind:?} lies there for good");
    }
}

#[test]
fn the_sun_burns_a_wight() {
    let mut r = grave(NIGHT);
    until(&mut r, 900, |r| r.mobs[0].act == Act::Roam).unwrap();
    fill(&mut r, 180, TURF - 14, 40, 14, EMPTY);
    r.ticks = NOON;
    assert!(until(&mut r, 800, |r| r.mobs.is_empty()).is_some());
}

#[test]
fn game_runs_from_the_player_and_from_wolves() {
    for kind in [Foe::Deer, Foe::Hare, Foe::Bird] {
        let mut r = meadow(CLAY, NOON);
        let i = beast(&mut r, kind, 216.0);
        r.mobs[i].awake = false;
        rest(&mut r, 120);
        let m = &r.mobs[0];
        assert!((m.a.mid().0 - 260.0).abs() > 90.0 || m.a.mid().1 < 200.0, "{kind:?} at {:?}", m.a.mid());
        assert!(!hurt(&r));
    }
    // Wolves eat what they catch.
    let mut r = meadow(CLAY, NOON);
    fill(&mut r, 250, 20, 6, 250, ROCK);
    r.p.a = Actor::new(440.0, TURF as f32, 8, 14);
    let (w, d) = (beast(&mut r, Foe::Wolf, 60.0), beast(&mut r, Foe::Deer, 150.0));
    (r.mobs[w].awake, r.mobs[d].awake) = (false, false);
    assert!(until(&mut r, 1500, |r| r.mobs.len() == 1).is_some());
    assert!(r.mobs[0].kind == Foe::Wolf && r.loot.is_empty() && r.kills == 0);
}

#[test]
fn game_leaves_a_morsel_for_whoever_shoots_it() {
    let mut r = meadow(CLAY, NOON);
    let i = beast(&mut r, Foe::Deer, 285.0);
    r.p.hp = r.p.max_hp - 100.0;
    let hp = r.p.hp;
    r.wound(i, 1e3, 0.0, 0.0);
    rest(&mut r, 3);
    assert_eq!((r.mobs.len(), r.loot.len(), r.kills), (0, 2, 0));
    let mut n = 0;
    while !r.loot.is_empty() && n < 300 {
        let to = r.loot[0].1.mid().0 - r.p.a.mid().0;
        r.tick(&Input { walk: to.signum() as i32, ..Default::default() });
        n += 1;
    }
    assert!(r.p.hp >= hp + 15.0);
}

// ------------------------------------------------------------- who lives where

fn all_lands() -> impl Iterator<Item = Tract> {
    (0..LANDS).map(|land| Tract { land, depth: 0 })
}

#[test]
fn the_same_seed_has_the_same_creatures_in_the_same_places() {
    for t in all_lands() {
        let (a, b) = (dwellers(&Lay::of(11, t)), dwellers(&Lay::of(11, t)));
        assert!(!a.is_empty());
        assert_eq!(a, b);
        assert_ne!(a, dwellers(&Lay::of(12, t)));
        // What the rooms were given is what was to live there.
        let f = Floor::of(11, t).finish();
        let given = f.rooms.iter().flat_map(|r| &r.things).filter(|(k, ..)| matches!(k, Thing::Foe(_) | Thing::Elite(..) | Thing::Great(_))).count();
        assert_eq!(given, a.len(), "{t:?}");
    }
}

/// Prints who lives in each land, over many seeds: see it with `--nocapture`.
#[test]
fn each_land_has_its_own_creatures_and_none_near_home() {
    const SEEDS: u32 = 60;
    for t in all_lands() {
        let own = hunters(t.place())[0].who;
        let (mut kinds, mut foes) = (BTreeMap::<&str, usize>::new(), Vec::new());
        for seed in 0..SEEDS {
            let lay = Lay::of(seed, t);
            let (x0, _, w, _) = t.bounds();
            let all = dwellers(&lay);
            assert!(all.iter().any(|d| d.who == own), "{t:?} of {seed}: no {own:?}");
            for d in &all {
                *kinds.entry(d.who.name()).or_default() += 1;
                assert!((x0..x0 + w).contains(&d.x));
                for l in lots(&lay).into_iter().filter(|l| d.who != Foe::Lurker || !matches!(l.what, Mark::Pool | Mark::Boards)) {
                    let near = match l.what {
                        Mark::Stone | Mark::Village => 150,
                        _ if l.what.dry() => -1,
                        _ => l.half,
                    };
                    assert!((l.x - d.x).abs() > near, "{t:?} of {seed}: {:?} next to {:?}", d.who, l.what);
                }
            }
            foes.push(all.iter().filter(|d| !d.who.tame()).count());
        }
        foes.sort();
        let per = |n: usize| (n * 10 / SEEDS as usize) as f32 / 10.0;
        let list: Vec<String> = kinds.iter().map(|(k, n)| format!("{k} {}", per(*n))).collect();
        println!("{:<20} foes {}-{}, mostly {}: {}", t.place().name(), foes[0], foes[foes.len() - 1], foes[foes.len() / 2], list.join(", "));
        assert!(foes[0] >= 1 && foes[foes.len() - 1] <= 26);
    }
}

#[test]
fn nobody_lives_in_a_wall() {
    for seed in [3, 8] {
        for t in all_lands() {
            let r = Run::start(World::open(seed, t), Class::Sword);
            for m in r.mobs.iter().filter(|m| !m.hidden()) {
                let g = &r.world.grid;
                let (x, y) = (m.a.x as i32, m.a.y as i32);
                if g.holds(x, y, x + m.a.w, y + m.a.h, 2) {
                    assert!(!m.a.hits(g, x, y - 5, m.a.w, m.a.h), "{:?} of {seed} in {t:?} at {x} {y}", m.kind);
                }
            }
        }
    }
}

#[test]
fn others_come_along_but_never_more_and_more() {
    for land in [HOME, 1] {
        let t = Tract { land, depth: 0 };
        let mut r = Run::start(World::open(6, t), Class::Sword);
        let here = |r: &Run| r.mobs.iter().filter(|m| Tract::at(m.a.mid().0 as i32, m.a.mid().1 as i32) == Some(t)).count();
        let first = here(&r);
        // Somewhere wild, all alone, for three days.
        let (x0, _, w, _) = t.bounds();
        let all = lots(&r.world.floor.lay);
        let x = (x0 + 300..x0 + w - 300).find(|&x| is_wild(&all, x)).unwrap();
        let y = r.turf(x as f32, r.p.a.y, 300, 300).unwrap_or(r.p.a.y as i32);
        r.p.a = Actor::new(x as f32, y as f32 - 20.0, 8, 14);
        r.land();
        (r.p.max_hp, r.p.hp) = (1e6, 1e6);
        let (mut most, mut came) = (0, 0);
        for _ in 0..60 {
            r.ticks = r.ticks.next_multiple_of(1800) - 1;
            let n = here(&r);
            r.tick(&Input::default());
            came += here(&r).saturating_sub(n);
            most = most.max(here(&r));
            rest(&mut r, 5);
        }
        println!("{t:?}: {first} at first, {came} came, never more than {most}");
        assert!(came > 0 && most <= first + 8, "{first} at first, then {most}");
    }
}

/// Starts a run at the end of a land that is furthest from its way down.
fn from_the_edge(seed: u32, t: Tract, class: Class) -> Run {
    let mut r = Run::start(World::open(seed, t), class);
    let (x0, _, w, _) = t.bounds();
    let gate = r.world.floor.exit_pos().0;
    let x = if gate > x0 + w / 2 { x0 + 40 } else { x0 + w - 40 };
    let ground = r.world.floor.rooms.iter().filter(|r| (r.x * ROOM_W..(r.x + 1) * ROOM_W).contains(&x));
    let top = ground.flat_map(|r| &r.ops).find_map(|o| if let crate::ops::Op::Land(g) = o { Some(g.top(x)) } else { None });
    r.p.a = Actor::new(x as f32, top.unwrap() as f32 - 2.0, 8, 14);
    r.land();
    r
}

/// All the way across, past everyone who lives there.
#[test]
fn a_bot_gets_from_the_edge_to_the_gate_in_every_land() {
    std::thread::scope(|s| {
        for t in all_lands() {
            s.spawn(move || {
                let mut lost = Vec::new();
                for seed in 1..9 {
                    let class = CLASSES[seed as usize];
                    let mut r = from_the_edge(seed, t, class);
                    let mut bot = crate::bot::Bot::new(true);
                    let mut n = 0;
                    while r.tract().depth == 0 && n < 60 * 150 {
                        bot.play(&mut r);
                        r.p.hp = r.p.max_hp;
                        n += 1;
                    }
                    if r.tract().depth != 1 {
                        lost.push((seed, r.p.a.mid(), r.tract()));
                    }
                }
                // Some go down a cave and dig on from there: one in seven in the
                // worst of the lands.
                assert!(lost.len() < 5, "{t:?}: {lost:?}");
            });
        }
    });
}
