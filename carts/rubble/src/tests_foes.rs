//! Tests of the foes: finding their way, fighting, elites and bosses.

use crate::art;
use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::tests::on_floor;
use crate::tests::{arena, block, count};
use crate::world::*;

/// Writes every foe's pictures to $LINE_UP, or a temporary file: `--ignored`.
#[test]
#[ignore]
fn line_up() {
    let (w, h) = (400usize, 960usize);
    let mut out = vec![[58u8, 52, 70]; w * h];
    let (mut x, mut y, mut tall) = (4, 4, 0);
    let pics = FOES.iter().flat_map(|&f| art::foe(f)).chain(crate::art_foes::gear()).chain(FOES.iter().flat_map(|&f| crate::art_great::foe(f)));
    for p in pics {
        if x + p.w as usize + 4 > w {
            (x, y, tall) = (4, y + tall + 5, 0);
        }
        for i in 0..p.px.len() {
            let c = p.px[i].to_le_bytes();
            if c[3] > 0 {
                out[(y + i / p.w as usize) * w + x + i % p.w as usize] = [c[0], c[1], c[2]];
            }
        }
        x += p.w as usize + 5;
        tall = tall.max(p.h as usize);
    }
    let mut ppm = format!("P6 {w} {h} 255\n").into_bytes();
    ppm.extend(out.iter().flatten());
    let to = std::env::var_os("LINE_UP").map_or(std::env::temp_dir().join("line_up.ppm"), |p| p.into());
    std::fs::write(to, ppm).unwrap();
}

/// An empty hall with a floor at y = 300 from x = 20 to 492, the player in
/// the middle with a lot of health, and nobody else.
pub(crate) fn hall() -> Run {
    let mut r = on_floor(3, Class::Sword);
    r.world = arena();
    r.mobs.clear();
    r.loot.clear();
    r.torches.clear();
    r.sites.clear();
    r.hunt = Hunt::default();
    r.view = Some((256.0, 256.0));
    r.p.a = Actor::new(256.0, 300.0, 8, 14);
    (r.p.hp, r.p.max_hp, r.p.safe) = (1e6, 1e6, 0);
    r
}

pub(crate) fn fill(r: &mut Run, x: i32, y: i32, w: i32, h: i32, m: Mat) {
    for i in 0..w * h {
        r.world.grid.set(x + i % w, y + i / w, cell(m, 7));
    }
}

pub(crate) fn put(r: &mut Run, kind: Foe, elite: Option<Elite>, x: f32, y: f32) -> usize {
    let mut m = Mob::new(kind, elite, r.depth, x, y);
    if m.size > 1.0 {
        m.size = 1.0;
        m.a = Actor::new(x, y, kit(kind).w, kit(kind).h);
    }
    m.awake = true;
    r.mobs.push(m);
    r.mobs.len() - 1
}

/// Runs until `done`, at most `n` ticks. Returns how long it took.
pub(crate) fn until(r: &mut Run, n: u32, mut done: impl FnMut(&Run) -> bool) -> Option<u32> {
    (0..n).find(|_| {
        r.tick(&Input::default());
        done(r)
    })
}

fn stands_by(r: &Run) -> bool {
    r.mobs.first().is_some_and(|m| {
        let (a, p) = (&m.a, &r.p.a);
        (a.mid().0 - p.mid().0).abs() < 24.0 && (a.y + a.h as f32 - p.y - p.h as f32).abs() < 9.0
    })
}

// ------------------------------------------------------------- finding the way

#[test]
fn a_foe_drops_through_a_platform_to_the_player_below() {
    let mut r = hall();
    // A closed-in storey: the only way is down through the boards.
    fill(&mut r, 180, 254, 160, 4, BEAM);
    fill(&mut r, 176, 200, 4, 58, ROCK);
    fill(&mut r, 340, 200, 4, 58, ROCK);
    put(&mut r, Foe::Skeleton, None, 210.0, 254.0);
    let t = until(&mut r, 400, stands_by);
    assert!(t.is_some(), "at {:?}", r.mobs[0].a.mid());
}

#[test]
fn foes_pass_platforms_with_specks_on_them() {
    // Brutes keep their distance: the same storey will do.
    let level = |r: &Run| r.mobs.first().is_some_and(|m| m.a.ground && (m.a.y + m.a.h as f32 - r.p.a.y - 14.0).abs() < 4.0);
    for (m, kind) in [(ROCK, Foe::Skeleton), (SAND, Foe::Skeleton), (ROCK, Foe::Brute), (GRAVEL, Foe::Brute)] {
        let mut r = hall();
        fill(&mut r, 180, 268, 160, 4, BEAM);
        fill(&mut r, 176, 200, 4, 72, ROCK);
        fill(&mut r, 340, 200, 4, 72, ROCK);
        for x in (182..338).step_by(5) {
            fill(&mut r, x, 267, 1, 1, m);
        }
        put(&mut r, kind, None, 210.0, 267.0);
        assert!(until(&mut r, 400, level).is_some(), "{kind:?} down through {m}: at {:?}", r.mobs[0].a.mid());
        // And up again, onto what is left of them and more.
        for x in (182..338).step_by(5) {
            fill(&mut r, x, 267, 1, 1, m);
        }
        r.p.a = Actor::new(256.0, 266.0, 8, 14);
        assert!(until(&mut r, 900, level).is_some(), "{kind:?} up through {m}: at {:?}", r.mobs[0].a.mid());
    }
}

#[test]
fn a_foe_jumps_up_to_a_ledge() {
    let mut r = hall();
    fill(&mut r, 300, 262, 120, 38, ROCK);
    r.p.a = Actor::new(380.0, 262.0, 8, 14);
    for kind in [Foe::Skeleton, Foe::Brute, Foe::Slime] {
        r.mobs.clear();
        put(&mut r, kind, None, 150.0, 300.0);
        assert!(until(&mut r, 900, stands_by).is_some(), "{kind:?} at {:?}", r.mobs[0].a.mid());
    }
}

#[test]
fn a_foe_climbs_a_grated_shaft() {
    let mut r = hall();
    // Rooms' shafts: 40 wide, a grating every 24 cells, 170 up to a floor.
    fill(&mut r, 20, 130, 472, 32, ROCK);
    fill(&mut r, 236, 130, 40, 32, EMPTY);
    for i in 0..7 {
        fill(&mut r, 240, 130 + i * 24, 32, 3, GRATE);
    }
    r.p.a = Actor::new(330.0, 130.0, 8, 14);
    put(&mut r, Foe::Skeleton, None, 120.0, 300.0);
    let t = until(&mut r, 1500, stands_by);
    assert!(t.is_some(), "at {:?}", r.mobs[0].a.mid());
    // And down again.
    r.p.a = Actor::new(120.0, 300.0, 8, 14);
    assert!(until(&mut r, 1500, stands_by).is_some(), "at {:?}", r.mobs[0].a.mid());
}

#[test]
fn foes_leap_gaps_and_cross_planks() {
    let mut r = hall();
    // Two cliffs over a pool of lava; first a gap they can jump.
    fill(&mut r, 20, 240, 180, 60, ROCK);
    fill(&mut r, 236, 240, 256, 60, ROCK);
    fill(&mut r, 200, 290, 36, 10, LAVA);
    r.p.a = Actor::new(330.0, 240.0, 8, 14);
    put(&mut r, Foe::Skeleton, None, 120.0, 240.0);
    let hp = r.mobs[0].hp;
    assert!(until(&mut r, 700, stands_by).is_some(), "at {:?}", r.mobs[0].a.mid());
    assert_eq!(r.mobs[0].hp, hp, "unburnt");
    // Then a wide one, bridged by a loose plank.
    fill(&mut r, 236, 240, 50, 60, EMPTY);
    fill(&mut r, 200, 290, 86, 10, LAVA);
    r.mobs.clear();
    r.world.add_body(110, 4, vec![cell(STONE, 5); 440], Place::at(243.0, 237.0), rapier2d::prelude::Vector::ZERO, 0.0, None);
    put(&mut r, Foe::Skeleton, None, 120.0, 240.0);
    assert!(until(&mut r, 700, stands_by).is_some(), "at {:?}", r.mobs[0].a.mid());
}

#[test]
fn awake_foes_stay_out_of_lava() {
    for kind in FOES {
        // Those who fly, dig or fight in arenas of their own don't walk.
        if matches!(kind, Foe::Bat | Foe::Wraith | Foe::Burrower | Foe::Spider | Foe::Crow | Foe::Skate | Foe::Wisp | Foe::Gazer) || kind.is_boss() {
            continue;
        }
        let mut r = hall();
        fill(&mut r, 20, 280, 150, 20, ROCK);
        fill(&mut r, 290, 280, 202, 20, ROCK);
        fill(&mut r, 170, 288, 120, 12, LAVA);
        // The player is across, in plain sight.
        r.p.a = Actor::new(350.0, 280.0, 8, 14);
        put(&mut r, kind, None, 100.0, 280.0);
        for t in 0..900 {
            r.tick(&Input::default());
            let Some(m) = r.mobs.first() else { break };
            assert!(m.a.hot < 8, "{kind:?} in lava after {t}, at {:?} {:?}", m.a.mid(), m.act);
        }
    }
}

#[test]
fn a_foe_breaks_through_crates() {
    let mut r = hall();
    fill(&mut r, 180, 20, 8, 240, ROCK);
    // The doorway is stopped up with boards.
    fill(&mut r, 180, 260, 8, 40, WOOD);
    put(&mut r, Foe::Skeleton, None, 120.0, 300.0);
    assert!(until(&mut r, 1200, stands_by).is_some(), "at {:?}", r.mobs[0].a.mid());
}

#[test]
fn foes_lose_track_in_the_end() {
    let mut r = hall();
    fill(&mut r, 180, 20, 8, 280, BEDROCK);
    put(&mut r, Foe::Skeleton, None, 60.0, 300.0);
    until(&mut r, 100, |_| false);
    assert!(r.mobs[0].awake, "it still looks");
    until(&mut r, 500, |_| false);
    assert!(!r.mobs[0].awake);
}

// -------------------------------------------------------------------- fighting

#[test]
fn every_foe_hurts_and_can_be_killed() {
    for kind in FOES.into_iter().filter(|k| !k.tame()) {
        for depth in [1, 5] {
            let mut r = hall();
            r.depth = depth;
            if matches!(kind, Foe::Burrower | Foe::Worm) {
                fill(&mut r, 20, 280, 472, 20, ROCK);
                r.p.a = Actor::new(256.0, 280.0, 8, 14);
            }
            if kind == Foe::Skate {
                fill(&mut r, 20, 280, 472, 20, SAND);
                r.p.a = Actor::new(256.0, 280.0, 8, 14);
            }
            let feet = r.p.a.y + 14.0;
            put(&mut r, kind, None, 180.0, feet);
            r.mobs[0].hp *= 40.0;
            r.mobs[0].max_hp *= 40.0;
            let hit = until(&mut r, 1000, |r| r.p.hp < r.p.max_hp - 3.0);
            assert!(hit.is_some(), "{kind:?} never hurt the player; it is at {:?}, {:?}", r.mobs[0].a.mid(), r.mobs[0].act);
            for _ in 0..1000 {
                r.tick(&Input::default());
                for m in &r.mobs {
                    let (x, y) = m.a.mid();
                    assert!(x.is_finite() && y.is_finite() && x > 15.0 && x < 497.0 && y > 15.0 && y < if m.ghost() { 500.0 } else { 305.0 }, "{:?} at {x} {y}", m.kind);
                }
            }
            let Some(i) = r.mobs.iter().position(|m| m.kind == kind) else { continue };
            r.mobs[i].act = Act::Roam;
            r.wound_by(i, 1e9, 0.0, 0.0, Blow::Boom);
            // The game may be holding still for a blow that just landed.
            until(&mut r, 8, |_| false);
            assert!(!r.mobs.iter().any(|m| m.kind == kind && m.max_hp > 1000.0), "{kind:?} lives");
        }
    }
}

#[test]
fn guards_block_from_the_front_only() {
    let mut r = hall();
    let i = put(&mut r, Foe::Guard, None, 290.0, 300.0);
    r.mobs[i].a.face = -1.0;
    let hp = r.mobs[i].hp;
    r.wound(i, 10.0, 100.0, 0.0);
    assert_eq!(r.mobs[i].hp, hp, "from the front");
    r.wound(i, 5.0, -100.0, 0.0);
    assert!(r.mobs[i].hp < hp, "from behind");
    // Enough of it beats the shield down.
    (r.mobs[i].act, r.mobs[i].stun) = (Act::Roam, 0);
    for _ in 0..4 {
        r.wound(i, 10.0 * brunt(r.depth), 100.0, 0.0);
    }
    assert_eq!(r.mobs[i].act, Act::Stagger);
    let hp = r.mobs[i].hp;
    r.wound(i, 5.0, 100.0, 0.0);
    assert!(r.mobs[i].hp < hp, "with its shield down");
}

#[test]
fn shots_batted_back_hurt_their_shooters() {
    for kind in [ShotKind::Dart, ShotKind::Fire, ShotKind::Orb, ShotKind::Shard] {
        let mut r = hall();
        r.p.a.face = 1.0;
        let i = put(&mut r, Foe::Brute, None, 330.0, 300.0);
        r.mobs[i].act = Act::Stagger;
        r.mobs[i].stun = 200;
        let hp = r.mobs[i].hp;
        let (x, y) = r.p.a.mid();
        r.shots.push(Shot { kind, x: x + 24.0, y, vx: -30.0, vy: 0.0, life: 200, id: 0, foe: true, dmg: 8.0, by: 0 });
        let mine = r.p.hp;
        for t in 0..90 {
            r.tick(&Input { attack: t == 0, aim: Some((x + 100.0, y)), ..Default::default() });
        }
        assert!(r.mobs[i].hp < hp - 5.0, "{kind:?} does {}", hp - r.mobs[i].hp);
        assert_eq!(r.p.hp, mine, "{kind:?}");
    }
}

#[test]
fn stone_minds_rubble_more_than_blades() {
    let mut r = hall();
    let i = put(&mut r, Foe::Golem, None, 100.0, 300.0);
    let hp = r.mobs[i].hp;
    r.wound_by(i, 10.0, 0.0, 0.0, Blow::Blade);
    let cut = hp - r.mobs[i].hp;
    r.wound_by(i, 10.0, 0.0, 0.0, Blow::Rubble);
    assert!(hp - r.mobs[i].hp - cut > cut * 4.0);
}

#[test]
fn a_keg_batted_back_blows_up_its_thrower() {
    let mut r = hall();
    let i = put(&mut r, Foe::Bomber, None, 330.0, 300.0);
    let hp = r.mobs[i].hp;
    r.lit_keg(290.0, 280.0, 200.0, -60.0, 100);
    let s = r.hunt.fuses[0].0 as usize;
    r.world.bodies[s].as_mut().unwrap().thrown = 90;
    until(&mut r, 60, |_| false);
    assert!(r.mobs.is_empty() || r.mobs[i].hp < hp);
    assert!(r.p.hp > r.p.max_hp - 30.0, "and not the player");
}

#[test]
fn burrowers_leave_tunnels_and_frost_freezes_water() {
    let mut r = hall();
    fill(&mut r, 20, 260, 472, 40, ROCK);
    r.p.a = Actor::new(256.0, 260.0, 8, 14);
    let rock = count(&r.world.grid, ROCK);
    put(&mut r, Foe::Burrower, None, 120.0, 260.0);
    until(&mut r, 700, |_| false);
    assert!(count(&r.world.grid, ROCK) + 400 < rock, "dug {}", rock - count(&r.world.grid, ROCK));
    let mut r = hall();
    fill(&mut r, 100, 285, 100, 15, WATER);
    r.freeze_water(150.0, 290.0, 8);
    assert!(count(&r.world.grid, ICE) > 100);
}

#[test]
fn shamans_mend_and_hasten() {
    let mut r = hall();
    let i = put(&mut r, Foe::Golem, None, 330.0, 300.0);
    put(&mut r, Foe::Shaman, None, 370.0, 300.0);
    r.mobs[i].hp *= 0.5;
    let hp = r.mobs[i].hp;
    assert!(until(&mut r, 400, |r| r.mobs[i].hp > hp && r.mobs[i].haste > 0).is_some());
}

// --------------------------------------------------------------------- effects

#[test]
fn frost_and_shock_make_blows_count() {
    let mut r = hall();
    let i = put(&mut r, Foe::Golem, None, 100.0, 300.0);
    let blow = |r: &mut Run| {
        let hp = r.mobs[i].hp;
        r.wound_by(i, 6.0, 0.0, 0.0, Blow::Rubble);
        hp - r.mobs[i].hp
    };
    let plain = blow(&mut r);
    r.mobs[i].status.shock = 50;
    assert!((blow(&mut r) / plain - 1.3).abs() < 0.01);
    r.mobs[i].status = Status { frozen: 60, ..Default::default() };
    assert!((blow(&mut r) / plain - 2.0).abs() < 0.01);
    assert_eq!(r.mobs[i].status.frozen, 0, "it shakes the ice off");
    // A spark jumps to whoever is near.
    let j = put(&mut r, Foe::Skeleton, None, 125.0, 300.0);
    let hp = r.mobs[j].hp;
    r.mobs[i].status.shock = 50;
    blow(&mut r);
    assert!(r.mobs[j].hp < hp && r.mobs[j].status.shock > 0);
}

#[test]
fn the_frozen_stand_still_and_die_as_ice() {
    let mut r = hall();
    let i = put(&mut r, Foe::Skeleton, None, 200.0, 300.0);
    r.mobs[i].status.frozen = 90;
    let x = r.mobs[i].a.x;
    until(&mut r, 40, |_| false);
    assert_eq!(r.mobs[i].a.x, x);
    r.wound(i, 1000.0, 0.0, 0.0);
    until(&mut r, 2, |_| false);
    assert!(r.world.bodies.iter().flatten().any(|b| b.cells.iter().any(|c| (c >> 8) as Mat == ICE)));
}

#[test]
fn elites_do_as_their_names_say() {
    let dead = |e: Elite| {
        let mut r = hall();
        let i = put(&mut r, Foe::Skeleton, Some(e), 150.0, 300.0);
        r.wound_by(i, 1e6, 0.0, 0.0, Blow::Boom);
        r.tick(&Input::default());
        r
    };
    assert_eq!(dead(Elite::Splitting).mobs.len(), 2);
    assert!(dead(Elite::Splitting).mobs.iter().all(|m| m.elite.is_none()));
    let mut r = dead(Elite::Volatile);
    assert!(until(&mut r, 60, |r| r.fx.iter().any(|f| matches!(f, Fx::Boom(..)))).is_some());

    let bite = |e: Elite| {
        let mut r = hall();
        let i = put(&mut r, Foe::Skeleton, Some(e), 240.0, 300.0);
        r.mobs[i].hp *= 0.4;
        let hp = r.mobs[i].hp;
        assert!(until(&mut r, 300, |r| r.p.hp < r.p.max_hp - 3.0).is_some());
        (r.p.status, r.mobs[i].hp > hp)
    };
    assert!(bite(Elite::Molten).0.burn > 0);
    assert!(bite(Elite::Frosted).0.chill > 0);
    assert!(bite(Elite::Vampiric).1);
    assert!(!bite(Elite::Swift).1);

    let mut r = hall();
    let (a, b) = (put(&mut r, Foe::Skeleton, Some(Elite::Armored), 100.0, 300.0), put(&mut r, Foe::Skeleton, None, 420.0, 300.0));
    let hp = (r.mobs[a].hp, r.mobs[b].hp);
    r.wound(a, 8.0, 0.0, 0.0);
    r.wound(b, 8.0, 0.0, 0.0);
    assert!(hp.0 - r.mobs[a].hp < (hp.1 - r.mobs[b].hp) * 0.6);
}

// ---------------------------------------------------------------------- bosses

#[test]
fn bosses_fight_for_a_minute_and_change() {
    for kind in [Foe::Warden, Foe::Queen, Foe::Smelter, Foe::King, Foe::Glutton, Foe::Worm, Foe::Engine] {
        for seed in 0..3 {
            let mut r = hall();
            r.rng = Rng::new(seed);
            r.depth = (1..=LAST_FLOOR).find(|&d| bosses_of(d).contains(&kind)).unwrap();
            // An arena's height.
            fill(&mut r, 20, 20, 472, 140, ROCK);
            // One of them needs ground to dig in.
            let floor = if kind == Foe::Worm { 262 } else { 300 };
            fill(&mut r, 20, floor, 472, 300 - floor, ROCK);
            r.p.a = Actor::new(256.0, floor as f32, 8, 14);
            put(&mut r, kind, None, 380.0, floor as f32);
            r.mobs[0].max_hp *= 20.0;
            let mut acts = std::collections::HashSet::new();
            let (mut hits, mut last) = (0, r.p.hp);
            for t in 0..3600 {
                // It wears down, and the player runs about.
                if r.mobs[0].kind == kind {
                    r.mobs[0].hp = r.mobs[0].max_hp * (1.0 - t as f32 / 3700.0);
                }
                let walk = if t / 90 % 2 == 0 { 1 } else { -1 };
                r.tick(&Input { walk, jump: t % 50 == 0, jump_held: true, ..Default::default() });
                hits += (r.p.hp < last - 2.0) as i32;
                last = r.p.hp;
                let m = r.mobs.iter().find(|m| m.kind == kind).expect("lives");
                if m.act == Act::Wind {
                    acts.insert(m.pick);
                }
                let (x, y) = m.a.mid();
                assert!(x > 15.0 && x < 497.0 && y > 100.0 && y < 320.0, "{kind:?} at {x} {y}");
            }
            assert_eq!(r.mobs.iter().find(|m| m.kind == kind).unwrap().phase, 2, "{kind:?}");
            assert!(acts.len() >= 4, "{kind:?} only does {acts:?}");
            println!("{kind:?} {seed}: {hits} hits, attacks {acts:?}, {} mobs, {} bodies", r.mobs.len(), r.world.stats().0);
            assert!((4..60).contains(&hits), "{kind:?} hit {hits} times");
        }
    }
}

#[test]
fn walls_stun_the_warden_and_water_cracks_the_smelter() {
    let mut r = hall();
    let i = put(&mut r, Foe::Warden, None, 420.0, 300.0);
    (r.mobs[i].act, r.mobs[i].pick, r.mobs[i].a.face) = (Act::Charge, 1, 1.0);
    assert!(until(&mut r, 80, |r| r.mobs[i].act == Act::Stagger).is_some());

    let mut r = hall();
    r.depth = 5;
    let i = put(&mut r, Foe::Smelter, None, 420.0, 300.0);
    let blow = |r: &mut Run| {
        let hp = r.mobs[i].hp;
        r.wound(i, 10.0, 0.0, 0.0);
        hp - r.mobs[i].hp
    };
    let dry = blow(&mut r);
    fill(&mut r, 380, 270, 80, 28, WATER);
    until(&mut r, 3, |_| false);
    assert!(blow(&mut r) > dry * 3.0);
}

#[test]
fn eggs_hatch_unless_broken() {
    let mut r = hall();
    r.depth = 3;
    let i = put(&mut r, Foe::Queen, None, 400.0, 300.0);
    r.mobs[i].act = Act::Hide;
    let s = r.world.add_body(EGG.0, EGG.1, vec![cell(BONE, 9); 99], Place::at(100.0, 290.0), rapier2d::prelude::Vector::ZERO, 0.0, None).unwrap();
    r.hunt.eggs.push((s as u8, 20, 99));
    until(&mut r, 25, |_| false);
    assert!(r.mobs.iter().any(|m| m.kind == Foe::Spider && m.thrall));
    let n = r.mobs.len();
    let s = r.world.add_body(EGG.0, EGG.1, vec![cell(BONE, 9); 99], Place::at(100.0, 200.0), rapier2d::prelude::Vector::ZERO, 0.0, None).unwrap();
    r.hunt.eggs.push((s as u8, 40, 99));
    r.world.carve(100.0, 200.0, 4.0, 2, 0.0, 0.0);
    until(&mut r, 45, |_| false);
    assert!(r.mobs.len() <= n);
}

#[test]
fn curves_climb() {
    assert!((1.1..1.2).contains(&toughness(1)) && (1.55..1.65).contains(&sting(1)));
    assert!((1..LAST_FLOOR).all(|d| toughness(d + 1) / toughness(d) > 1.25 && sting(d + 1) / sting(d) > 1.1));
}

/// How long a middling player of each class takes over each boss, and what it
/// costs them, for tuning: run with `--ignored --nocapture`. The table guesses
/// how many times the starting damage, and how much health, they have by then.
#[test]
#[ignore]
fn duels() {
    for (kind, depth, power, health) in [(Foe::Warden, 1, 0.65, 65.0), (Foe::Queen, 3, 1.5, 110.0), (Foe::Smelter, 5, 3.0, 160.0), (Foe::King, 7, 6.0, 200.0)] {
        for class in CLASSES {
            for seed in 0..4 {
                let mut r = hall();
                r.p.class = class;
                r.rng = Rng::new(seed);
                r.depth = depth;
                fill(&mut r, 20, 20, 472, 140, ROCK);
                let i = put(&mut r, kind, None, 380.0, 300.0);
                r.mobs[i].max_hp /= power;
                r.mobs[i].hp /= power;
                let (mut lost, mut last, mut hits, mut t) = (0.0, r.p.hp, 0, 0);
                while let Some(m) = r.mobs.iter().find(|m| m.kind == kind).filter(|_| t < 7200) {
                    t += 1;
                    let dx = m.a.mid().0 - r.p.a.mid().0;
                    let (d, to) = (dx.abs(), dx.signum() as i32);
                    let mut inp = Input { jump_held: true, ..Default::default() };
                    // One attack in four catches them napping.
                    let slow = (t / 97 + seed) % 4 == 0;
                    match m.act {
                        Act::Wind if !slow => (inp.walk, inp.dodge) = (-to, d < 60.0 && m.t > 20),
                        Act::Charge if !slow => (inp.walk, inp.jump) = (-to, d < 70.0 && r.p.a.ground),
                        _ => {
                            inp.walk = if d > 20.0 { to } else { 0 };
                            (inp.attack, inp.special, inp.aim) = (d < 40.0, d < 60.0, Some(m.a.mid()));
                        }
                    }
                    r.tick(&inp);
                    let hurt = (last - r.p.hp).max(0.0);
                    (lost, hits, last) = (lost + hurt, hits + (hurt > 3.0) as i32, r.p.hp);
                }
                println!("{kind:?} {class:?} {seed}: {}s, lost {lost:.0} of {health}, {hits} hits", t / 60);
            }
        }
    }
}

// ------------------------------------------------------------------------ time

#[test]
fn forty_awake_foes_are_cheap() {
    let run = |foes: bool| {
        let mut r = hall();
        r.depth = 4;
        for i in 0..5 {
            fill(&mut r, 40 + i * 90, 250, 60, 4, BEAM);
            fill(&mut r, 40 + i * 90, 210, 60, 4, BEAM);
        }
        block(&mut r.world, 300, 280, 16, 16, STONE);
        let kinds = [Foe::Skeleton, Foe::Archer, Foe::Guard, Foe::Slime, Foe::Brute, Foe::Imp, Foe::Bat, Foe::Sporeling];
        for i in 0..if foes { 40 } else { 0 } {
            put(&mut r, kinds[i % 8], None, 40.0 + i as f32 * 10.0, [300.0, 250.0, 209.0][i % 3]);
        }
        let t = std::time::Instant::now();
        for _ in 0..600 {
            r.tick(&Input::default());
        }
        t.elapsed().as_secs_f64() / 600.0 * 1e6
    };
    let (none, forty) = (run(false), run(true));
    println!("{none:.0} us a tick without foes, {forty:.0} with forty");
    assert!(forty < 4000.0, "{forty:.0} us a tick");
}

/// Plays with a bot that can't die, and looks for people in walls, cells of
/// bodies that are gone, and bodies in walls.
#[test]
fn nobody_ends_up_in_a_wall() {
    let (mut wedged, mut ghosts, mut sunk) = (Vec::new(), 0, Vec::new());
    for seed in [2, 9, 17, 30] {
        let mut r = on_floor(seed, CLASSES[seed as usize % CLASSES.len()]);
        let mut bot = crate::bot::Bot::new(true);
        let mut since = std::collections::HashMap::new();
        for t in 0..60 * 100 {
            bot.play(&mut r);
            r.p.hp = r.p.max_hp;
            if r.state != State::Play || t % 20 != 0 {
                continue;
            }
            let g = &r.world.grid;
            let mut firm = |who: String, a: &Actor| {
                let (x, y) = a.cell();
                let inside = (0..a.w * a.h).filter(|i| {
                    let (x, y) = (x + i % a.w, y + i / a.w);
                    g.inside(x, y) && g.kind(x, y) == Kind::Solid && a.blocks(g, x, y)
                });
                let n = if inside.count() > 0 { since.get(&who).copied().unwrap_or(0) + 1 } else { 0 };
                if n == 9 {
                    wedged.push(format!("seed {seed} tick {t}: {who} at {:?}", a.cell()));
                }
                since.insert(who, n);
            };
            firm("player".into(), &r.p.a);
            for m in r.mobs.iter().filter(|m| m.awake && !m.ghost() && !m.hidden() && g.holds(m.a.x as i32, m.a.y as i32, m.a.x as i32, m.a.y as i32, 30)) {
                firm(format!("{:?} {}", m.kind, m.max_hp), &m.a);
            }
            for (x, y) in (0..N * N).map(|i| (g.x0 + i % N, g.y0 + i / N)) {
                if let Some(s) = g.body(x, y) {
                    ghosts += r.world.bodies[s as usize].is_none() as u32;
                }
            }
            for b in r.world.bodies.iter().flatten().filter(|b| !b.far) {
                let p = r.world.place(b);
                if g.kind(p.x as i32, p.y as i32) == Kind::Solid && g.speck(p.x as i32, p.y as i32).is_none() && !is_platform(g.mat(p.x as i32, p.y as i32)) {
                    sunk.push(format!("seed {seed} tick {t}: {:?} {}x{} at {:.0},{:.0}", b.prop, b.w, b.h, p.x, p.y));
                }
            }
        }
    }
    println!("{} sunk: {:?}", sunk.len(), &sunk[..sunk.len().min(20)]);
    println!("{} wedged: {wedged:#?}", wedged.len());
    println!("{ghosts} ghosts");
    assert!(wedged.is_empty() && ghosts == 0);
}
