//! Tests of the buried city: quicksand, tombs and its foes.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::tests::on_floor;
use crate::tests::{arena, block, count, steps};
use crate::world::*;

/// An empty hall with a floor at y = 300 from x = 20 to 492, the player in
/// the middle with a lot of health, and nobody else.
fn hall() -> Run {
    let mut r = on_floor(3, Class::Sword);
    r.world = arena();
    r.mobs.clear();
    r.loot.clear();
    r.torches.clear();
    r.sites.clear();
    r.machines.clear();
    r.hunt = Hunt::default();
    r.view = Some((256.0, 256.0));
    r.p.a = Actor::new(256.0, 300.0, 8, 14);
    (r.p.hp, r.p.max_hp, r.p.safe) = (1e6, 1e6, 0);
    r
}

fn fill(w: &mut World, x: i32, y: i32, width: i32, h: i32, m: Mat) {
    for i in 0..width * h {
        w.grid.set(x + i % width, y + i / width, cell(m, 7));
    }
}

/// A pit of `m` from x = 200 to 312, `deep` cells down from y = 300.
fn pit(w: &mut World, deep: i32, m: Mat) {
    fill(w, 180, 300, 152, deep + 8, BEDROCK);
    fill(w, 200, 300, 112, deep, m);
}

fn feet(a: &Actor) -> f32 {
    a.y + a.h as f32
}

// ------------------------------------------------------------------- quicksand

#[test]
fn quicksand_runs_much_slower_than_water() {
    let spread = |m: Mat| {
        let mut w = arena();
        fill(&mut w, 240, 250, 30, 50, m);
        steps(&mut w, 40);
        (20..492).filter(|&x| w.grid.mat(x, 299) == m).count()
    };
    let (water, sand) = (spread(WATER), spread(QUICKSAND));
    assert!(sand < water / 2, "{sand} against {water}");
    assert!(sand > 36, "but it does run: {sand}");
}

#[test]
fn quicksand_comes_to_rest() {
    let mut w = arena();
    fill(&mut w, 240, 250, 30, 40, QUICKSAND);
    steps(&mut w, 2500);
    assert_eq!(count(&w.grid, QUICKSAND), 1200, "none is lost");
    assert_eq!(w.grid.visited, 0);
}

#[test]
fn quicksand_swallows_slowly_and_lets_go_of_whoever_jumps() {
    let mut r = hall();
    pit(&mut r.world, 30, QUICKSAND);
    r.p.a = Actor::new(256.0, 304.0, 8, 14);
    let idle = Input::default();
    (0..40).for_each(|_| r.tick(&idle));
    let sunk = feet(&r.p.a);
    assert!((305.0..312.0).contains(&sunk), "going down, but not fast: {sunk}");
    let x = r.p.a.x;
    (0..30).for_each(|_| r.tick(&Input { walk: 1, ..Default::default() }));
    assert!(r.p.a.x - x < 26.0, "slowed: {}", r.p.a.x - x);
    (0..400).for_each(|_| r.tick(&idle));
    assert!(feet(&r.p.a) > 320.0, "all the way down");
    let out = (0..600).find(|t| {
        r.tick(&Input { walk: 1, jump: t % 12 == 0, jump_held: true, ..Default::default() });
        r.p.a.ground && feet(&r.p.a) <= 301.0
    });
    let out = out.expect("whoever goes on jumping gets out");
    assert!(out > 60, "with some trouble: {out}");
}

#[test]
fn stones_sink_in_quicksand_and_planks_float() {
    let mut w = arena();
    pit(&mut w, 40, QUICKSAND);
    let stone = block(&mut w, 230, 290, 12, 10, STONE);
    let plank = block(&mut w, 280, 290, 16, 5, WOOD);
    steps(&mut w, 60);
    let soon = w.bodies[stone].as_ref().unwrap().pose.y;
    assert!(soon < 322.0, "slowly: {soon}");
    steps(&mut w, 600);
    let y = |w: &World, s: usize| w.bodies[s].as_ref().unwrap().pose.y;
    assert!(y(&w, stone) > 325.0, "{}", y(&w, stone));
    assert!(y(&w, plank) < 303.0, "{}", y(&w, plank));
}

#[test]
fn water_washes_quicksand_out_to_sand() {
    let mut w = arena();
    pit(&mut w, 20, QUICKSAND);
    fill(&mut w, 200, 285, 112, 10, WATER);
    steps(&mut w, 1500);
    let (sand, quick) = (count(&w.grid, SAND), count(&w.grid, QUICKSAND));
    assert_eq!(sand + quick, 112 * 20, "none is lost");
    assert!(sand > 700, "{sand}");
}

#[test]
fn foes_keep_out_of_quicksand_but_get_out_of_it() {
    let mut r = hall();
    pit(&mut r.world, 30, QUICKSAND);
    r.p.a = Actor::new(420.0, 300.0, 8, 14);
    let mut m = Mob::new(Foe::Skeleton, None, 1, 120.0, 300.0);
    m.awake = true;
    r.mobs.push(m);
    for _ in 0..500 {
        r.tick(&Input::default());
        r.p.hp = 1e6;
        assert!(r.mobs[0].a.mire < 20, "it walked in");
    }
    r.mobs[0].a = Actor::new(256.0, 322.0, 8, 14);
    let out = (0..1500).find(|_| {
        r.tick(&Input::default());
        r.mobs[0].a.ground && feet(&r.mobs[0].a) <= 301.0
    });
    assert!(out.is_some(), "it never got out: {:?}", r.mobs[0].a);
}

#[test]
fn sandstone_comes_down_as_sand() {
    let mut w = arena();
    fill(&mut w, 200, 200, 60, 20, SANDSTONE);
    let n = w.shatter(230.0, 210.0, 12.0, 3, 0.0, 0.0);
    assert!(n > 200, "{n}");
    steps(&mut w, 300);
    let sand = count(&w.grid, SAND) as u32;
    assert!(sand * 3 > n, "{sand} of {n}");
}

// ----------------------------------------------------------------------- husks

fn put(r: &mut Run, kind: Foe, x: f32, y: f32) -> usize {
    let mut m = Mob::new(kind, None, r.depth, x, y);
    m.awake = true;
    r.mobs.push(m);
    r.mobs.len() - 1
}

/// Ticks until `done`, at most `n`.
fn until(r: &mut Run, n: u32, mut done: impl FnMut(&Run) -> bool) -> Option<u32> {
    (0..n).find(|_| {
        r.tick(&Input::default());
        r.p.hp = 1e6;
        done(r)
    })
}

/// A husk that has just been cut down, well away from the player.
fn felled() -> Run {
    let mut r = hall();
    r.p.a = Actor::new(460.0, 300.0, 8, 14);
    let i = put(&mut r, Foe::Husk, 200.0, 300.0);
    let hp = r.mobs[i].hp;
    r.wound(i, hp + 1.0, 30.0, 0.0);
    until(&mut r, 10, |_| false);
    r
}

/// Coins on the floor and in the air.
fn coins(r: &Run) -> usize {
    count(&r.world.grid, COIN) + r.world.parts.iter().filter(|p| (p.c >> 8) as Mat == COIN).count() + r.p.gold as usize
}

#[test]
fn a_husk_gets_up_again_and_counts_once() {
    let mut r = felled();
    assert!(r.mobs.is_empty() && r.hunt.heaps.len() == 1);
    assert_eq!((r.kills, r.p.xp, coins(&r)), (0, 0, 0), "nothing for it yet");
    let up = until(&mut r, 600, |r| !r.mobs.is_empty()).expect("it stays down");
    assert!(up > 200, "after a while: {up}");
    assert!(r.mobs[0].hp < r.mobs[0].max_hp * 0.7 && r.hunt.heaps.is_empty());
    assert_eq!(count(&r.world.grid, BODY), 0, "the heap is what stood up");
    r.wound(0, 1e3, 0.0, 0.0);
    until(&mut r, 60, |_| false);
    assert!(r.mobs.is_empty() && r.hunt.heaps.is_empty(), "for good this time");
    assert_eq!(r.kills, 1);
    assert!(r.p.xp > 0 && coins(&r) > 0);
}

#[test]
fn a_heap_broken_up_or_burned_stays_down() {
    let mut r = felled();
    let (x, y) = (r.hunt.heaps[0].x, r.hunt.heaps[0].y);
    for _ in 0..4 {
        r.world.shatter(x, y, 12.0, 2, 0.0, -60.0);
        until(&mut r, 4, |_| false);
    }
    until(&mut r, 20, |_| false);
    assert!(r.hunt.heaps.is_empty() && r.mobs.is_empty(), "ground to bits");
    assert_eq!(r.kills, 1);
    let mut r = felled();
    let (x, y) = (r.hunt.heaps[0].x as i32, r.hunt.heaps[0].y as i32);
    for _ in 0..60 {
        for side in [x - 13, x + 10] {
            fill(&mut r.world, side, y - 2, 3, 4, FIRE);
        }
        r.tick(&Input::default());
    }
    assert!(until(&mut r, 1500, |r| r.hunt.heaps.is_empty()).is_some(), "it burns");
    assert!(r.mobs.is_empty(), "to nothing");
    assert_eq!(r.kills, 1);
}

#[test]
fn a_husk_under_a_wall_gives_up() {
    let mut r = felled();
    let (x, y) = (r.hunt.heaps[0].x as i32, r.hunt.heaps[0].y as i32);
    fill(&mut r.world, x - 20, y - 16, 40, 8, BEDROCK);
    let t = until(&mut r, 1500, |r| r.hunt.heaps.is_empty()).expect("it lies there forever");
    assert!(t > 320, "it tries for a while: {t}");
    until(&mut r, 10, |_| false);
    assert!(r.mobs.is_empty());
    assert_eq!(r.kills, 1, "it counts all the same");
}

#[test]
fn a_husk_on_fire_dies_for_good() {
    let mut r = hall();
    r.p.a = Actor::new(460.0, 300.0, 8, 14);
    let i = put(&mut r, Foe::Husk, 60.0, 300.0);
    r.afflict(i, Effect::Burn, 60);
    let t = until(&mut r, 1200, |r| r.mobs.is_empty()).expect("it burns to the end");
    assert!(t > 60, "not at once: {t}");
    assert!(r.hunt.heaps.is_empty());
    assert_eq!(r.kills, 1);
}

#[test]
fn a_husk_holds_on_until_dodged() {
    let mut r = hall();
    put(&mut r, Foe::Husk, 300.0, 300.0);
    let held = |r: &Run| r.mobs[0].act == Act::Hurl;
    until(&mut r, 400, held).expect("it never caught them");
    let x = r.p.a.x;
    let away = Input { walk: -1, ..Default::default() };
    (0..15).for_each(|_| r.tick(&away));
    assert!(held(&r) && (r.p.a.x - x).abs() < 8.0, "held: {} from {x}", r.p.a.x);
    r.tick(&Input { dodge: true, ..away });
    (0..12).for_each(|_| r.tick(&away));
    assert!(!held(&r) && x - r.p.a.x > 15.0, "loose: {} from {x}", r.p.a.x);
}

#[test]
fn a_coffin_rattles_and_lets_a_husk_out() {
    let mut r = hall();
    let (w, h, cells) = prop_cells(Prop::Sarcophagus, 3);
    let s = r.world.add_body(w, h, cells, Place::at(150.0, 284.0), rapier2d::prelude::Vector::ZERO, 0.0, Some(Prop::Sarcophagus)).unwrap();
    let i = put(&mut r, Foe::Husk, 150.0, 292.0);
    (r.mobs[i].awake, r.mobs[i].act) = (false, Act::Hide);
    until(&mut r, 300, |_| false);
    assert!(r.mobs[0].act == Act::Hide && r.world.bodies[s].is_some(), "nobody is near");
    r.p.a = Actor::new(190.0, 300.0, 8, 14);
    let mut warned = None;
    let out = until(&mut r, 200, |r| {
        let ticks = r.ticks;
        warned = warned.or(r.cues.iter().any(|c| matches!(c, Cue::Warn(..))).then_some(ticks));
        r.mobs[0].act != Act::Hide
    });
    assert!(out.is_some(), "it never came out");
    assert!(r.ticks - warned.expect("no warning") > 40);
    assert!(r.world.bodies[s].as_ref().is_none_or(|b| b.prop.is_none()), "the lid is broken");
}

// --------------------------------------------------------------------- scarabs

#[test]
fn scarabs_hide_in_sand_until_someone_is_near() {
    let mut r = hall();
    r.p.a = Actor::new(440.0, 300.0, 8, 14);
    fill(&mut r.world, 20, 284, 200, 16, SAND);
    let i = put(&mut r, Foe::Scarab, 120.0, 284.0);
    r.mobs[i].awake = false;
    until(&mut r, 200, |_| false);
    let m = &r.mobs[0];
    assert!(m.hidden() && loose_at(&r, m.a.mid()), "it dug in: {:?} {:?}", m.act, m.a.mid());
    let hp = m.hp;
    r.wound(0, 5.0, 0.0, 0.0);
    assert_eq!(r.mobs[0].hp, hp, "no blade gets at it there");
    r.p.a = Actor::new(150.0, 283.0, 8, 14);
    let out = until(&mut r, 200, |r| !r.mobs[0].hidden());
    assert!(out.is_some());
    let bitten = until(&mut r, 400, |r| r.cues.contains(&Cue::Hurt));
    assert!(bitten.is_some(), "at {:?}", r.mobs[0].a.mid());
}

fn loose_at(r: &Run, (x, y): (f32, f32)) -> bool {
    r.world.grid.kind(x as i32, y as i32) == Kind::Powder
}

#[test]
fn falling_sand_kills_a_scarab() {
    let mut r = hall();
    r.p.a = Actor::new(440.0, 300.0, 8, 14);
    let i = put(&mut r, Foe::Scarab, 120.0, 300.0);
    r.mobs[i].stun = 400;
    fill(&mut r.world, 100, 180, 40, 40, SAND);
    assert!(until(&mut r, 200, |r| r.mobs.is_empty()).is_some(), "{} left", r.mobs[0].hp);
}

// ----------------------------------------------------------------- the dervish

#[test]
fn a_dervish_takes_up_real_sand_and_throws_it() {
    let mut r = hall();
    r.p.a = Actor::new(440.0, 300.0, 8, 14);
    fill(&mut r.world, 80, 292, 60, 8, SAND);
    let all = |r: &Run| {
        let flying = r.world.parts.iter().filter(|p| (p.c >> 8) as Mat == SAND).count();
        count(&r.world.grid, SAND) + flying + r.mobs[0].load.len()
    };
    let i = put(&mut r, Foe::Dervish, 110.0, 292.0);
    let before = all(&r);
    until(&mut r, 400, |r| r.mobs[0].load.len() > 60).expect("it takes sand up");
    assert_eq!(all(&r), before, "every grain is somewhere");
    assert!(count(&r.world.grid, SAND) < before - 50, "out of the heap");
    // It is worth something as armour, and is knocked out by blows.
    let (hp, held) = (r.mobs[i].hp, r.mobs[i].load.len());
    r.wound(i, 10.0, 0.0, 0.0);
    assert!(hp - r.mobs[i].hp < 7.0 && r.mobs[i].load.len() < held);
    r.p.a = Actor::new(220.0, 300.0, 8, 14);
    assert!(until(&mut r, 900, |r| r.cues.contains(&Cue::Hurt)).is_some(), "it throws it");
}

#[test]
fn water_undoes_a_dervish() {
    let mut r = hall();
    r.p.a = Actor::new(440.0, 300.0, 8, 14);
    let i = put(&mut r, Foe::Dervish, 110.0, 300.0);
    r.mobs[i].load = vec![cell(SAND, 7); 90];
    fill(&mut r.world, 100, 270, 20, 12, WATER);
    assert!(until(&mut r, 60, |r| r.mobs[0].act == Act::Stagger).is_some());
    assert!(r.mobs[0].load.is_empty());
    until(&mut r, 30, |_| false);
    let (sand, mud) = (count(&r.world.grid, SAND), count(&r.world.grid, QUICKSAND));
    assert!(sand + mud > 70, "it came down: {sand} and {mud}");
    let hp = r.mobs[0].hp;
    r.wound(0, 5.0, 0.0, 0.0);
    assert!(hp - r.mobs[0].hp > 9.0, "open to blows");
}

// ----------------------------------------------------------------------- rooms

/// The first room of a theme and layout, one cell wide, that turns up.
fn room_of(theme: Theme, style: i32) -> (Run, usize) {
    room_from(0, theme, style)
}

/// The first such room from this seed on.
pub(crate) fn room_from(first: u32, theme: Theme, style: i32) -> (Run, usize) {
    for seed in first..first + 300 {
        let mut r = on_floor(seed, Class::Sword);
        r.route = Route { biome: Biome::Buried, twist: Twist::Plain };
        let floor = Floor::new(seed, 3, r.route);
        let Some(i) = floor.rooms.iter().position(|r| r.theme == theme && r.style == style && r.open == 0) else { continue };
        r.depth = 3;
        r.world = World::new(floor);
        r.arrive();
        r.mobs.clear();
        (r.p.hp, r.p.max_hp) = (1e6, 1e6);
        return (r, i);
    }
    panic!("no {theme:?} {style} anywhere");
}

#[test]
fn a_colonnade_comes_down_on_whoever_is_under_it() {
    // Now and then a bit of roof stays wedged between the walls, in one room in
    // twenty or so: of each style, one of five may.
    let mut wedged = [0; 3];
    for (style, first) in (0..3).flat_map(|style| (0..5).map(move |n| (style, n * 60))) {
        let (mut r, i) = room_from(first, Theme::Colonnade, style);
        let (x0, y0) = (r.world.floor.rooms[i].x * ROOM_W, r.world.floor.rooms[i].y * ROOM_H);
        // The player looks on from the middle, where the shafts are.
        r.p.a = Actor::new((x0 + 128) as f32, (y0 + FLOOR) as f32, 8, 14);
        r.world.focus((x0 + 128) as f32, (y0 + 96) as f32);
        steps(&mut r.world, 30);
        // How much there is up where the roof was, loose or not.
        let high = |r: &Run| (18..ROOM_W - 18).filter(|&x| (54..88).any(|y| matches!(r.world.grid.mat(x0 + x, y0 + y), SANDSTONE | PILLAR | STONE | BODY))).count();
        let sand = |r: &Run| (0..ROOM_W * (FLOOR - 110)).filter(|i| r.world.grid.mat(x0 + i % ROOM_W, y0 + 110 + i / ROOM_W) == SAND).count();
        let (before, clean) = (high(&r), sand(&r));
        assert!(before > 30, "{style}: {before} columns of cells up there");
        let feet: Vec<i32> = (18..ROOM_W - 18).filter(|x| r.world.grid.mat(x0 + x, y0 + 130) == PILLAR).collect();
        for &x in feet.iter().step_by(5) {
            put(&mut r, Foe::Skeleton, (x0 + x) as f32, (y0 + FLOOR) as f32);
        }
        for m in &mut r.mobs {
            (m.stun, m.hp, m.max_hp) = (9999, 1e4, 1e4);
        }
        let hp: f32 = r.mobs.iter().map(|m| m.hp).sum();
        // One pillar after the other, each cut once.
        for &x in feet.iter().step_by(8) {
            r.world.shatter((x0 + x + 4) as f32, (y0 + 146) as f32, 11.0, 2, 60.0, -30.0);
            until(&mut r, 30, |_| false);
        }
        until(&mut r, 120, |_| false);
        let after = high(&r);
        if after * 3 >= before {
            println!("{style} from {first}: {after} of {before} still up there");
            wedged[style as usize] += 1;
            continue;
        }
        assert!(r.mobs.iter().map(|m| m.hp).sum::<f32>() < hp - 20.0, "{style}: nobody was hurt");
        assert!(sand(&r) > clean + 200, "{style}: {} grains of sand on the floor, {clean} before", sand(&r));
    }
    assert!(wedged.iter().all(|&n| n <= 1), "{wedged:?}");
}

#[test]
fn scarabs_come_by_the_handful_and_the_same_every_time() {
    let route = Route { biome: Biome::Buried, twist: Twist::Plain };
    let all = |seed| -> Vec<(i32, i32)> {
        let f = Floor::new(seed, 3, route);
        f.rooms.iter().flat_map(|r| &r.things).filter(|t| matches!(t.0, Thing::Foe(Foe::Scarab) | Thing::Elite(Foe::Scarab, _) | Thing::Great(Foe::Scarab))).map(|t| (t.1, t.2)).collect()
    };
    let mut lonely = 0;
    for seed in 0..40 {
        let v = all(seed);
        assert_eq!(v, all(seed));
        lonely += v.iter().filter(|a| v.iter().filter(|b| (a.0 - b.0).abs() < 90 && (a.1 - b.1).abs() < 50).count() < 3).count();
        // The Pyramid and the Streets are full of them: one seed in forty has 61.
        assert!(v.len() < 70, "seed {seed}: {}", v.len());
    }
    assert_eq!(lonely, 0);
}

#[test]
fn sand_never_fills_a_doorway() {
    for theme in [Theme::Tomb, Theme::Sinkhole, Theme::Colonnade] {
        for style in 0..3 {
            let (mut r, i) = room_of(theme, style);
            let (x0, y0, ways) = { let m = &r.world.floor.rooms[i]; (m.x * ROOM_W, m.y * ROOM_H, m.doors) };
            r.p.a = Actor::new((x0 + 128) as f32, (y0 + 100) as f32, 8, 14);
            r.world.focus((x0 + 128) as f32, (y0 + 96) as f32);
            for _ in 0..3600 {
                r.world.step();
                r.run_machines();
            }
            for (side, x) in [(LEFT, 8), (RIGHT, ROOM_W - 9)] {
                let gap = (DOOR_TOP..FLOOR).filter(|&y| matches!(r.world.grid.kind(x0 + x, y0 + y), Kind::Empty | Kind::Gas)).count();
                assert!(ways & side == 0 || gap > 24, "{theme:?} {style}: {gap} left of the door");
            }
        }
    }
}
