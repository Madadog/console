//! Tests of what the player carries: classes, mods, boons, tools and sites.

use crate::cells::*;
use crate::flail::Way;
use crate::gen::*;
use crate::sim::*;
use crate::tests::*;

/// A run in an empty box with a flat floor at y = 300, the player in the middle.
pub(crate) fn lab(class: Class) -> Run {
    let mut r = on_floor(3, class);
    r.world = arena();
    r.mobs.clear();
    r.torches.clear();
    r.loot.clear();
    r.sites.clear();
    r.p.a = Actor::new(256.0, 300.0, 8, 14);
    r.view = Some((256.0, 256.0));
    idle(&mut r, 70);
    assert!(r.p.a.ground);
    r
}

pub(crate) fn idle(r: &mut Run, n: i32) {
    for _ in 0..n {
        r.tick(&Input::default());
    }
}

/// A foe that takes blows and does nothing, `dx` from the player.
pub(crate) fn dummy(r: &mut Run, dx: f32, hp: f32) -> usize {
    let mut m = Mob::new(Foe::Skeleton, None, 1, r.p.a.mid().0 + dx, 300.0);
    (m.hp, m.max_hp) = (hp, hp);
    r.mobs.push(m);
    r.mobs.len() - 1
}

/// Keeps every foe standing still where it is, so that only blows count.
fn hold(r: &mut Run, at: &[f32]) {
    for (m, x) in r.mobs.iter_mut().zip(at) {
        m.a.x = *x;
        (m.a.vx, m.stun, m.act) = (0.0, 2, Act::Roam);
        m.a.face = -1.0;
        m.awake = true;
    }
}

/// Damage dealt to a dummy per second, over `secs` seconds of steady attack.
pub(crate) fn dps(r: &mut Run, secs: i32) -> f32 {
    r.mobs.clear();
    let (big, hp) = (1.0e6, r.p.hp);
    dummy(r, 16.0, big);
    r.mobs[0].kind = Foe::Shaman;
    let at = [r.mobs[0].a.x];
    for t in 0..secs * 60 {
        r.freeze = 0;
        hold(r, &at);
        (r.p.safe, r.p.hp, r.p.a.x) = (10, hp, 252.0);
        let aim = r.mobs[0].a.mid();
        // A flail is let go at full spin, and a wall would only get in the way.
        let attack = r.tricks.ball.way != Way::Spin || r.tricks.ball.wind < 1.0;
        let special = t % 60 == 0 && r.p.class != Class::Mason;
        r.tick(&Input { attack, aim: Some(aim), special, ..Default::default() });
    }
    (big - r.mobs[0].hp) / secs as f32
}

/// One plain blow at whatever stands right in front.
fn blow(r: &mut Run) {
    let (x, y) = r.p.a.mid();
    for t in 0..46 {
        r.freeze = 0;
        r.tick(&Input { attack: t < 20, aim: Some((x + 20.0, y)), ..Default::default() });
    }
}

pub(crate) fn give_mod(class: Class, m: Mod, n: usize) -> Run {
    let mut r = lab(class);
    r.p.mods = vec![m; n];
    r
}

fn tool(r: &mut Run, t: Tool, dx: f32, dy: f32) {
    r.p.tools = vec![(t, 1)];
    r.p.tool_wait = 0;
    let (x, y) = r.p.a.mid();
    let aim = Some((x + dx, y + dy));
    r.tick(&Input { aim, ..Default::default() });
    r.tick(&Input { aim, tool: true, ..Default::default() });
}

// --------------------------------------------------------------------- classes

#[test]
fn every_class_kills_with_attack_alone() {
    for class in CLASSES {
        let mut r = lab(class);
        let i = dummy(&mut r, 30.0, kit(Foe::Skeleton).hp);
        r.mobs[i].awake = true;
        let mut t = 0;
        while r.kills == 0 && t < 600 {
            r.p.safe = 5;
            let Some(aim) = r.mobs.first().map(|m| m.a.mid()) else { break };
            r.tick(&Input { attack: true, aim: Some(aim), ..Default::default() });
            t += 1;
        }
        assert_eq!(r.kills, 1, "{class:?}");
    }
}

#[test]
fn a_thrown_spear_pins_and_makes_a_step() {
    let mut r = lab(Class::Spear);
    for y in 200..300 {
        for x in 330..340 {
            r.world.grid.set(x, y, cell(STONE, 5));
        }
    }
    dummy(&mut r, 30.0, 500.0);
    let (x, y) = r.p.a.mid();
    let aim = Some((x + 60.0, y));
    r.tick(&Input { special: true, aim, ..Default::default() });
    for _ in 0..40 {
        r.tick(&Input { aim, ..Default::default() });
    }
    assert!(r.tricks.lance.is_some(), "it sticks");
    assert!(count(&r.world.grid, GRATE) >= 12, "and can be stood on");
    let mx = r.mobs[0].a.mid().0;
    assert!(mx > 300.0 && r.mobs[0].stun > 0, "carried to the wall and held: {mx}");
    // Calling it back clears the step, and gives the weapon back.
    r.tick(&Input { special: true, aim, ..Default::default() });
    for _ in 0..60 {
        r.tick(&Input { aim, ..Default::default() });
    }
    assert!(!r.spear_out());
    assert_eq!(count(&r.world.grid, GRATE), 0);
}

#[test]
fn arrows_cut_chains_and_light_in_flames() {
    let mut r = lab(Class::Bow);
    for y in 20..270 {
        r.world.grid.set(320, y, cell(CHAIN, 5));
    }
    for y in 270..284 {
        for x in 308..333 {
            r.world.grid.set(x, y, cell(STONE, 5));
        }
    }
    let bodies = r.world.stats().0;
    for _ in 0..90 {
        r.tick(&Input { attack: true, aim: Some((320.0, 240.0)), ..Default::default() });
    }
    assert!(r.world.stats().0 > bodies, "the weight falls");

    let mut r = lab(Class::Bow);
    r.torches.push((300, 290));
    let mut lit = false;
    for _ in 0..60 {
        r.tick(&Input { attack: true, aim: Some((300.0, 285.0)), ..Default::default() });
        lit |= r.shots.iter().any(|s| s.kind == ShotKind::FireArrow);
    }
    assert!(lit);
}

#[test]
fn a_staff_leaves_the_real_thing_and_changes_element() {
    for (e, m) in [(Element::Frost, SNOW), (Element::Acid, ACID), (Element::Sand, SAND)] {
        let mut r = lab(Class::Staff);
        r.p.element = e;
        let (x, y) = r.p.a.mid();
        let aim = Some((x + 60.0, y - 6.0));
        r.tick(&Input { special: true, aim, ..Default::default() });
        for _ in 0..60 {
            r.tick(&Input { aim, ..Default::default() });
        }
        assert!(count(&r.world.grid, m) > 40, "{e:?}: {}", count(&r.world.grid, m));
        assert_eq!(r.p.element, e.next());
    }
    // Fire lights oil.
    let mut r = lab(Class::Staff);
    r.splash(320.0, 296.0, OIL, 300, 14);
    let mut fire = 0;
    for _ in 0..90 {
        r.tick(&Input { attack: true, aim: Some((320.0, 292.0)), ..Default::default() });
        fire = fire.max(count(&r.world.grid, FIRE));
    }
    assert!(fire > 40, "{fire}");
}

#[test]
fn a_pick_digs_and_drills() {
    let wall = |r: &mut Run| {
        for y in 240..300 {
            for x in 272..340 {
                r.world.grid.set(x, y, cell(ROCK, 5));
            }
        }
    };
    let mut r = lab(Class::Pick);
    assert_eq!(r.p.tools, vec![(Tool::Bomb, 3)]);
    wall(&mut r);
    let (x, y) = r.p.a.mid();
    let aim = Some((x + 60.0, y));
    r.tick(&Input { special: true, aim, ..Default::default() });
    for _ in 0..40 {
        r.tick(&Input { aim, ..Default::default() });
    }
    assert!(r.p.a.mid().0 > 300.0, "drills through rock to {}", r.p.a.mid().0);

    // How far each gets into a wall in four seconds.
    let far = |class: Class| {
        let mut r = lab(class);
        wall(&mut r);
        for _ in 0..240 {
            let (x, y) = r.p.a.mid();
            r.tick(&Input { attack: true, walk: 1, aim: Some((x + 60.0, y)), ..Default::default() });
        }
        r.p.a.mid().0 - 268.0
    };
    let (pick, hammer, spear) = (far(Class::Pick), far(Class::Hammer), far(Class::Spear));
    assert!(pick > 40.0 && pick > hammer * 1.5 && spear < 4.0, "pick {pick}, hammer {hammer}, spear {spear}");
}

// ------------------------------------------------------------------------ mods

#[test]
fn mods_that_afflict_do() {
    for class in [Class::Sword, Class::Bow, Class::Staff] {
        for (m, get) in [
            (Mod::Flaming, (|s: &Status| s.burn) as fn(&Status) -> i32),
            (Mod::Frost, |s| s.chill + s.frozen),
            (Mod::Venom, |s| s.poison),
            (Mod::Storm, |s| s.shock),
            (Mod::Serrated, |s| s.bleed),
        ] {
            let mut r = give_mod(class, m, 2);
            r.p.element = Element::Sand;
            dummy(&mut r, 18.0, 5000.0);
            // Skeletons neither bleed nor sicken.
            r.mobs[0].kind = Foe::Brute;
            let mut most = 0;
            let (x, y) = r.p.a.mid();
            for _ in 0..50 {
                r.tick(&Input { attack: true, aim: Some((x + 20.0, y)), ..Default::default() });
                most = most.max(get(&r.mobs[0].status));
            }
            assert!(most > 30, "{class:?} {m:?}: {most}");
        }
    }
}

#[test]
fn mods_touch_the_world() {
    // Fire lights oil.
    let mut r = give_mod(Class::Sword, Mod::Flaming, 1);
    r.splash(276.0, 296.0, OIL, 120, 10);
    let mut fire = 0;
    for _ in 0..40 {
        r.tick(&Input { attack: true, aim: Some((276.0, 293.0)), ..Default::default() });
        fire = fire.max(count(&r.world.grid, FIRE));
    }
    assert!(fire > 20, "{fire}");
    // Frost makes ice of water.
    let mut r = give_mod(Class::Sword, Mod::Frost, 2);
    r.splash(280.0, 296.0, WATER, 160, 12);
    blow(&mut r);
    assert!(count(&r.world.grid, ICE) > 10);
    // Acid is acid.
    let mut r = give_mod(Class::Sword, Mod::Caustic, 3);
    dummy(&mut r, 18.0, 5000.0);
    blow(&mut r);
    assert!(count(&r.world.grid, ACID) + r.world.parts.iter().filter(|p| p.c >> 8 == ACID as u16).count() > 2);
    // Delving bites rock, which a sword does not.
    let dig = |n: usize| {
        let mut r = give_mod(Class::Sword, Mod::Delving, n);
        for y in 260..300 {
            for x in 270..300 {
                r.world.grid.set(x, y, cell(ROCK, 5));
            }
        }
        blow(&mut r);
        1200 - count(&r.world.grid, ROCK)
    };
    assert!(dig(0) == 0 && dig(1) > 15 && dig(3) > dig(1), "{} {}", dig(1), dig(3));
}

#[test]
fn sparks_jump_and_further_through_the_wet() {
    let hurt = |wet: bool, dx: f32| {
        let mut r = give_mod(Class::Sword, Mod::Storm, 1);
        dummy(&mut r, 16.0, 500.0);
        dummy(&mut r, 16.0 + dx, 500.0);
        r.mobs[1].a.wet = wet as i32 * 20;
        r.strike(0, 1.0, 0.0, 0.0, true);
        500.0 - r.mobs[1].hp
    };
    assert!(hurt(false, 40.0) > 0.0);
    assert_eq!(hurt(false, 80.0), 0.0);
    assert!(hurt(true, 80.0) > hurt(false, 40.0));
}

/// What a second of blows is worth with mods, as a multiple of without.
pub(crate) fn gain(class: Class, mods: &[Mod], wounded: bool) -> f32 {
    let run = |mods: &[Mod]| {
        let mut r = lab(class);
        r.p.mods = mods.to_vec();
        if wounded {
            r.p.hp = r.p.max_hp * 0.2;
        }
        dps(&mut r, 60)
    };
    run(mods) / run(&[])
}

#[test]
fn mods_that_add_damage_do() {
    for class in [Class::Sword, Class::Bow] {
        for m in [Mod::Flaming, Mod::Venom, Mod::Serrated, Mod::Blasting, Mod::Heavy, Mod::Quick, Mod::Echo, Mod::Caustic, Mod::Forked, Mod::Keen] {
            let (one, three) = (gain(class, &[m], false), gain(class, &[m; 3], false));
            println!("{class:?} {m:?}: {one:.2} {three:.2}");
            assert!(one > 1.02 && three > one * 1.02, "{class:?} {m:?}: {one} {three}");
            assert!(three < 3.2, "{class:?} {m:?}: too much, {three}");
        }
        assert!(gain(class, &[Mod::Berserk], true) > 1.2);
    }
}

#[test]
fn long_reaches_further() {
    let hits = |n: usize| {
        let mut r = give_mod(Class::Sword, Mod::Long, n);
        dummy(&mut r, 38.0, 500.0);
        blow(&mut r);
        r.mobs[0].hp < 500.0
    };
    assert!(!hits(0) && hits(3));
    // Arrows go on through.
    let mut r = give_mod(Class::Bow, Mod::Long, 1);
    dummy(&mut r, 20.0, 500.0);
    dummy(&mut r, 44.0, 500.0);
    blow(&mut r);
    assert!(r.mobs.iter().all(|m| m.hp < 500.0));
}

#[test]
fn magnets_pull_coins_and_rubble() {
    let mut r = give_mod(Class::Sword, Mod::Magnet, 2);
    for x in 276..290 {
        r.world.grid.set(x, 299, cell(COIN, 5));
    }
    let b = block(&mut r.world, 296, 290, 10, 10, WOOD);
    idle(&mut r, 20);
    let x = r.world.bodies[b].as_ref().unwrap().pose.x;
    for _ in 0..4 {
        r.attract(276.0, 292.0);
        idle(&mut r, 12);
    }
    assert!(r.p.gold >= 4, "{}", r.p.gold);
    assert!(r.world.bodies[b].as_ref().unwrap().pose.x < x - 4.0);
}

#[test]
fn kills_shatter_reapers_reap_drinkers_drink_and_gold_falls() {
    let mut r = give_mod(Class::Sword, Mod::Shatter, 2);
    dummy(&mut r, 16.0, 1.0);
    dummy(&mut r, 34.0, 500.0);
    r.mobs[1].stun = 60;
    r.strike(0, 1.0, 0.0, 0.0, true);
    r.bury();
    assert!(r.mobs[0].hp < 500.0, "shards hurt the one next to it");

    let mut r = give_mod(Class::Sword, Mod::Reaper, 2);
    dummy(&mut r, 16.0, 200.0);
    r.mobs[0].hp = 200.0 * 0.17 + 10.0;
    r.strike(0, 1.0, 0.0, 0.0, true);
    assert_eq!(r.mobs[0].hp, 0.0);
    // The poisoned sooner, and it spreads.
    let mut r = give_mod(Class::Sword, Mod::Reaper, 2);
    dummy(&mut r, 16.0, 200.0);
    let i = dummy(&mut r, 40.0, 200.0);
    let kind = Foe::Brute;
    (r.mobs[0].kind, r.mobs[i].kind) = (kind, kind);
    r.mobs[0].hp = 200.0 * 0.25 + 9.0;
    r.afflict(0, Effect::Poison, 100);
    r.strike(0, 1.0, 0.0, 0.0, true);
    assert_eq!(r.mobs[0].hp, 0.0);
    assert!(r.mobs[i].status.poison > 0);

    let mut r = give_mod(Class::Sword, Mod::Drinker, 3);
    r.p.hp = 20.0;
    dummy(&mut r, 16.0, 200.0);
    r.strike(0, 1.0, 0.0, 0.0, true);
    assert!(r.p.hp > 20.2);

    let mut r = give_mod(Class::Sword, Mod::Gilded, 3);
    dummy(&mut r, 16.0, 5000.0);
    for _ in 0..20 {
        r.strike(0, 1.0, 0.0, 0.0, true);
    }
    assert!(r.world.parts.iter().filter(|p| p.c >> 8 == COIN as u16).count() > 3);
}

#[test]
fn heavy_blows_smash_the_frozen() {
    let hit = |mods: &[Mod], frozen: bool| {
        let mut r = lab(Class::Sword);
        r.p.mods = mods.to_vec();
        dummy(&mut r, 16.0, 5000.0);
        dummy(&mut r, 34.0, 5000.0);
        r.mobs[0].status.frozen = frozen as i32 * 50;
        // Not by luck.
        while (r.rng.clone().next() >> 3) % 1000 < 400 {
            r.rng.next();
        }
        r.strike(0, 1.0, 0.0, 0.0, true);
        (5000.0 - r.mobs[0].hp, 5000.0 - r.mobs[1].hp)
    };
    assert!(hit(&[], true).0 > hit(&[], false).0 * 1.9);
    let (a, b) = hit(&[Mod::Heavy], true);
    assert!(a > hit(&[Mod::Heavy], false).0 * 2.4 && b > 0.0, "and shards fly: {a} {b}");
}

// ----------------------------------------------------------------------- boons

#[test]
fn every_boon_does_something() {
    for b in BOONS {
        let with = |n: usize| {
            let mut r = lab(Class::Sword);
            for _ in 0..n {
                r.bless(b);
            }
            r
        };
        // A number that ought to be bigger with the boon than without.
        let see: fn(&mut Run) -> f32 = match b {
            Boon::Vigor => |r| r.p.max_hp,
            Boon::Edge => |r| r.p.force(),
            Boon::Swift => |r| -(r.p.timing().0 + r.p.timing().1 + r.p.timing().2) as f32,
            Boon::Focus => |r| -r.p.special_cooldown() as f32,
            Boon::Breaker => |r| r.p.power() as f32,
            Boon::Eye => |r| r.p.crit().0,
            Boon::Gilt => |r| {
                r.p.gold = 150;
                r.p.force()
            },
            Boon::Crusher => |r| r.p.crusher(),
            Boon::Blight => |r| r.p.blight(Mod::Venom),
            Boon::Sapper => |r| {
                let (x, y) = r.p.a.mid();
                r.blast(x + 10.0, y, 30.0);
                r.p.hp
            },
            Boon::Diver => |r| {
                r.p.a.ground = false;
                r.p.force()
            },
            Boon::Leech => |r| {
                r.p.hp = 10.0;
                dummy(r, 20.0, 1.0);
                r.mobs[0].hp = 0.0;
                r.bury();
                r.p.hp
            },
            Boon::Feather => |r| {
                r.tick(&Input::default());
                r.p.air_jumps as f32
            },
            Boon::Ward => |r| {
                for _ in 0..30 {
                    r.p.status.burn = 9;
                    r.tick(&Input::default());
                }
                r.p.hp
            },
            Boon::FireHeart => |r| {
                r.p.hp = 30.0;
                for _ in 0..30 {
                    r.p.status.burn = 9;
                    r.tick(&Input::default());
                }
                r.p.hp
            },
            Boon::Regrowth => |r| {
                r.p.hp = 30.0;
                idle(r, 300);
                r.p.hp
            },
            Boon::Armour => |r| {
                r.hurt(20.0, 0.0, 0.0);
                r.p.hp
            },
            Boon::Ghost => |r| {
                r.hurt(20.0, 0.0, 0.0);
                r.p.safe as f32
            },
            Boon::Thorns => |r| {
                dummy(r, 20.0, 500.0);
                r.hurt(20.0, 0.0, 0.0);
                r.freeze = 0;
                r.tick(&Input::default());
                500.0 - r.mobs[0].hp
            },
            Boon::SecondWind => |r| {
                r.p.hp = 1.0;
                r.hurt(20.0, 0.0, 0.0);
                idle(r, 5);
                r.p.hp
            },
            Boon::Dash => |r| {
                let x = r.p.a.x;
                for t in 0..34 {
                    r.tick(&Input { walk: 1, dodge: t % 16 == 0, ..Default::default() });
                }
                r.p.a.x - x
            },
            Boon::Pockets => |r| {
                r.give(Tool::Bomb);
                r.p.tools[0].1 as f32
            },
            Boon::Streak => |r| {
                for _ in 0..4 {
                    dummy(r, 20.0, 1.0);
                    r.mobs[0].hp = 0.0;
                    r.bury();
                }
                r.p.level = 1;
                r.p.force()
            },
            Boon::Giant => |r| {
                dummy(r, 20.0, 5000.0);
                r.mobs[0].kind = Foe::Warden;
                r.strike(0, 1.0, 0.0, 0.0, false);
                5000.0 - r.mobs[0].hp
            },
            Boon::Opener => |r| {
                dummy(r, 20.0, 5000.0);
                r.strike(0, 1.0, 0.0, 0.0, false);
                5000.0 - r.mobs[0].hp
            },
            Boon::Riposte => |r| {
                r.tick(&Input { dodge: true, ..Default::default() });
                idle(r, 16);
                dummy(r, 20.0, 5000.0);
                while (r.rng.clone().next() >> 3) % 1000 < 400 {
                    r.rng.next();
                }
                r.strike(0, 1.0, 0.0, 0.0, true);
                5000.0 - r.mobs[0].hp
            },
            Boon::Scholar => |r| r.worth(&Mob::new(Foe::Skeleton, None, 1, 0.0, 0.0)),
            Boon::Luck => |r| {
                // Rare cards among a hundred choices.
                let mut n = 0;
                for _ in 0..100 {
                    (r.p.picks, r.owed) = (1, None);
                    r.next_boon();
                    let State::Choose(p) = r.state else { panic!() };
                    n += p.cards.iter().flatten().filter(|c| matches!(c, Card::Boon(b) if b.rank().0 != Rarity::Common)).count();
                }
                n as f32
            },
        };
        let (without, one) = (see(&mut with(0)), see(&mut with(1)));
        assert!(one > without, "{b:?}: {without} and then {one}");
    }
}

#[test]
fn boons_run_out() {
    let mut r = lab(Class::Sword);
    // All there are to have, and then back to the game.
    r.p.picks = 200;
    r.next_boon();
    let mut n = 0;
    while let State::Choose(Pick { why: Why::Boon, cards, .. }) = r.state {
        let i = cards.iter().position(|c| c.is_some()).unwrap();
        assert!(r.choose(i));
        n += 1;
    }
    assert_eq!(n, BOONS.iter().map(|b| b.rank().1).sum::<i32>());
    assert!(BOONS.iter().all(|b| r.p.has(*b) == b.rank().1));
    assert_eq!((r.state, r.p.picks), (State::Play, 0));
}

// ----------------------------------------------------------------------- tools

#[test]
fn bombs_go_off_when_the_fuse_is_down() {
    let mut r = lab(Class::Sword);
    for y in 285..300 {
        for x in 300..400 {
            r.world.grid.set(x, y, cell(ROCK, 5));
        }
    }
    dummy(&mut r, 90.0, 400.0);
    r.mobs[0].a.y -= 20.0;
    let n = count(&r.world.grid, ROCK);
    tool(&mut r, Tool::Bomb, 70.0, -10.0);
    assert!(r.p.tools.is_empty(), "used up");
    idle(&mut r, 60);
    assert_eq!(count(&r.world.grid, ROCK), n, "not yet");
    idle(&mut r, 60);
    assert!(count(&r.world.grid, ROCK) < n - 100);
    assert!(r.world.bodies.iter().flatten().all(|b| b.prop != Some(Prop::Keg)));
}

#[test]
fn flasks_splash_what_is_in_them() {
    let mut r = lab(Class::Sword);
    tool(&mut r, Tool::OilFlask, 60.0, 0.0);
    idle(&mut r, 60);
    assert!(count(&r.world.grid, OIL) > 120);
    let mut r = lab(Class::Sword);
    tool(&mut r, Tool::AcidVial, 60.0, 0.0);
    idle(&mut r, 30);
    assert!(count(&r.world.grid, ACID) > 60);
    let mut r = lab(Class::Sword);
    r.splash(310.0, 290.0, WATER, 400, 12);
    dummy(&mut r, 60.0, 500.0);
    tool(&mut r, Tool::FrostFlask, 60.0, 0.0);
    idle(&mut r, 45);
    assert!(count(&r.world.grid, ICE) > 100, "{}", count(&r.world.grid, ICE));
    assert!(r.mobs[0].status.frozen > 0);
}

#[test]
fn planks_bridge_and_climb() {
    let mut r = lab(Class::Sword);
    tool(&mut r, Tool::Planks, 60.0, 0.0);
    assert!(count(&r.world.grid, BEAM) == 0 || r.p.tools.is_empty());
    // Over a pit.
    let mut r = lab(Class::Sword);
    for y in 280..300 {
        for x in 230..266 {
            r.world.grid.set(x, y, cell(ROCK, 5));
        }
    }
    r.p.a = Actor::new(256.0, 280.0, 8, 14);
    idle(&mut r, 3);
    tool(&mut r, Tool::Planks, 60.0, 0.0);
    for _ in 0..30 {
        r.tick(&Input { walk: 1, ..Default::default() });
    }
    assert!(r.p.a.ground && r.p.a.y < 268.0 && r.p.a.x > 280.0, "walks on air at {} {}", r.p.a.x, r.p.a.y);
    // Up a ramp.
    let mut r = lab(Class::Sword);
    let y = r.p.a.y;
    tool(&mut r, Tool::Planks, 60.0, -30.0);
    for _ in 0..34 {
        r.tick(&Input { walk: 1, ..Default::default() });
    }
    assert!(r.p.a.y < y - 16.0, "walks up {}", y - r.p.a.y);
    let mut r = lab(Class::Sword);
    tool(&mut r, Tool::Planks, 0.0, -60.0);
    let y = r.p.a.y;
    for t in 0..240 {
        r.tick(&Input { jump: t % 30 == 0, jump_held: true, ..Default::default() });
    }
    assert!(r.p.a.y < y - 90.0, "climbs to {}", y - r.p.a.y);
}

#[test]
fn drills_bore_a_way_through() {
    let mut r = lab(Class::Sword);
    for y in 200..300 {
        for x in 280..350 {
            r.world.grid.set(x, y, cell(ROCK, 5));
        }
    }
    tool(&mut r, Tool::Drill, 60.0, 0.0);
    idle(&mut r, 100);
    for _ in 0..90 {
        r.tick(&Input { walk: 1, ..Default::default() });
    }
    assert!(r.p.a.x > 350.0, "walked through to {}", r.p.a.x);
}

#[test]
fn blink_stones_move_people() {
    let mut r = lab(Class::Sword);
    let x = r.p.a.x;
    tool(&mut r, Tool::Blink, 60.0, -20.0);
    idle(&mut r, 90);
    assert!(r.p.a.x > x + 60.0, "{}", r.p.a.x);
    // Onto someone: they trade places.
    let mut r = lab(Class::Sword);
    dummy(&mut r, 60.0, 500.0);
    tool(&mut r, Tool::Blink, 60.0, 0.0);
    idle(&mut r, 20);
    assert!(r.p.a.x > x + 40.0 && r.mobs[0].a.x < x + 20.0, "{} {}", r.p.a.x, r.mobs[0].a.x);
}

#[test]
fn rifts_gather_and_burst() {
    let mut r = lab(Class::Sword);
    dummy(&mut r, 130.0, 500.0);
    dummy(&mut r, 60.0, 500.0);
    let b = block(&mut r.world, 390, 292, 12, 12, WOOD);
    tool(&mut r, Tool::Rift, 60.0, -30.0);
    idle(&mut r, 40);
    let gap = |r: &Run| (r.mobs[0].a.x - r.mobs[1].a.x).abs();
    let _ = b;
    idle(&mut r, 50);
    assert!(gap(&r) < 45.0, "{}", gap(&r));
    idle(&mut r, 90);
    assert!(r.mobs.iter().all(|m| m.hp < 500.0));
}

#[test]
fn foes_fall_for_a_decoy() {
    let mut r = lab(Class::Sword);
    tool(&mut r, Tool::Decoy, 60.0, 0.0);
    idle(&mut r, 30);
    assert!(r.lure.is_some());
    dummy(&mut r, 100.0, 500.0);
    r.mobs[0].awake = true;
    let hp = r.p.hp;
    idle(&mut r, 200);
    let lure = r.lure.unwrap().0;
    assert!((r.mobs[0].a.mid().0 - lure).abs() < 40.0, "{} {}", r.mobs[0].a.x, lure);
    assert_eq!(r.p.hp, hp, "and its blows miss the player");
    idle(&mut r, 300);
    assert!(r.lure.is_none());
}

#[test]
fn a_grapple_is_kept() {
    let mut r = lab(Class::Sword);
    tool(&mut r, Tool::Grapple, 60.0, -40.0);
    assert_eq!(r.p.tools, vec![(Tool::Grapple, 1)]);
    r.give(Tool::Grapple);
    r.give(Tool::Rift);
    assert_eq!(r.p.tools.len(), 2);
    r.tick(&Input { swap: true, ..Default::default() });
    assert_eq!(r.p.tools[0].0, Tool::Rift);
}

// ------------------------------------------------------------ growing, choosing

#[test]
fn levels_come_with_kills() {
    let mut r = lab(Class::Sword);
    let (hp, force) = (r.p.max_hp, r.p.force());
    r.learn(need(1) + need(2));
    assert_eq!((r.p.level, r.p.xp, r.p.picks), (3, 0, 2));
    assert!(r.p.max_hp > hp + 11.0 && r.p.force() > force * 1.12);
    assert!(need(5) > need(4));
}

#[test]
fn a_waystone_gives_every_boon_that_is_owed() {
    let mut r = at_site(SiteKind::Waystone);
    r.p.picks = 3;
    enter(&mut r);
    let State::Choose(first) = r.state else { panic!() };
    // Walking away does not turn up other cards.
    assert!(r.leave() && r.state == State::Play);
    enter(&mut r);
    assert_eq!(r.state, State::Choose(first));
    for left in [3, 2, 1] {
        let State::Choose(p) = r.state else { panic!() };
        assert_eq!((p.why, r.p.picks), (Why::Boon, left));
        assert!(r.choose(1));
    }
    assert_eq!((r.state, r.p.boons.len()), (State::Play, 3));
}

fn at_site(kind: SiteKind) -> Run {
    let mut r = lab(Class::Sword);
    let (x, _) = r.p.a.mid();
    r.sites.push(Site { kind, x: x as i32, y: 300, used: false, offer: None });
    r
}

fn enter(r: &mut Run) {
    r.tick(&Input { enter: true, ..Default::default() });
}

#[test]
fn shops_sell_only_what_can_be_paid_for() {
    let mut r = at_site(SiteKind::Shop);
    r.p.hp = 10.0;
    enter(&mut r);
    let State::Choose(p) = r.state else { panic!() };
    assert!((0..3).all(|i| !r.choose(i)), "no coins, no goods");
    assert_eq!((r.p.gold, r.p.mods.len(), r.p.tools.len()), (0, 0, 0));
    // The same goods next time.
    assert!(r.leave());
    enter(&mut r);
    assert_eq!(r.state, State::Choose(p));
    let sum: u32 = p.prices.iter().map(|p| if let Price::Gold(n) = p { *n } else { panic!() }).sum();
    r.p.gold = sum;
    for i in 0..3 {
        assert!(r.choose(i));
        assert!(!r.choose(i), "sold");
    }
    assert_eq!((r.p.gold, r.p.mods.len(), r.p.tools.len()), (0, 1, 1));
    assert_eq!(r.p.hp, 50.0);
    assert!(r.sites[0].used && r.state == State::Play);
    // Dearer further down.
    r.depth = 5;
    assert!(r.cost(30) > 50);
}

#[test]
fn armories_caches_fountains_and_shrines_give() {
    let mut r = at_site(SiteKind::Armory);
    enter(&mut r);
    assert!(r.choose(0));
    assert_eq!((r.p.mods.len(), r.state, r.sites[0].used), (1, State::Play, true));

    let mut r = at_site(SiteKind::Cache);
    enter(&mut r);
    assert!(r.choose(2));
    assert_eq!(r.p.tools.len(), 1);

    let mut r = at_site(SiteKind::Fountain);
    enter(&mut r);
    assert!(!r.sites[0].used, "not wasted on the healthy");
    r.p.hp = 10.0;
    enter(&mut r);
    assert!(r.sites[0].used && r.p.hp > 30.0);

    let mut r = at_site(SiteKind::Shrine);
    enter(&mut r);
    let hp = r.p.hp;
    r.p.hp = 5.0;
    assert!(!r.choose(0), "not enough blood");
    r.p.hp = hp;
    assert!(r.choose(1));
    assert_eq!((r.p.curses, r.p.boons.len()), (1, 1));
}

#[test]
fn bosses_drop_a_mod_and_a_tool() {
    let mut r = lab(Class::Sword);
    r.mobs.push(Mob::new(Foe::Warden, None, 1, 290.0, 300.0));
    r.mobs[0].hp = 0.0;
    r.bury();
    assert!(r.loot.iter().any(|l| matches!(l.0, Loot::Mod(_))) && r.loot.iter().any(|l| matches!(l.0, Loot::Tool(_))));
    idle(&mut r, 60);
    for _ in 0..200 {
        let Some(x) = r.loot.iter().find(|l| l.0 != Loot::Potion).map(|l| l.1.mid().0) else { break };
        r.tick(&Input { walk: (x - r.p.a.mid().0).signum() as i32, ..Default::default() });
    }
    assert_eq!((r.p.mods.len(), r.p.tools.len()), (1, 1));
}

/// The mods and tools left by this many elites that die on a floor with a twist.
fn left_by(n: i32, twist: Twist) -> (usize, usize) {
    let mut r = lab(Class::Sword);
    r.route.twist = twist;
    let m = Mob::new(Foe::Skeleton, Some(Elite::Swift), 2, 290.0, 300.0);
    (0..n).for_each(|_| r.drop_loot(&m, 290.0, 300.0));
    let mods = r.loot.iter().filter(|l| matches!(l.0, Loot::Mod(_))).count();
    (mods, r.loot.len() - mods)
}

/// Every foe is an elite there: with what elites drop elsewhere, one floor would
/// fill a weapon with mods.
#[test]
fn a_proud_floor_is_no_mine_of_mods() {
    let (plain, proud) = (left_by(4000, Twist::Plain), left_by(4000, Twist::Proud));
    println!("mods and tools: {plain:?} elsewhere, {proud:?} on proud floors");
    assert!(proud.0 > 0 && proud.0 * 6 < plain.0);
    assert!(proud.1 * 4 < plain.1);
}

/// Takes boons and mods as a sensible player would, for `floors` floors.
fn build(class: Class, floors: i32) -> Run {
    let mut r = lab(class);
    let like = [Boon::Edge, Boon::Eye, Boon::Swift, Boon::Vigor, Boon::Streak, Boon::Opener, Boon::Blight, Boon::Armour];
    for f in 0..floors {
        r.learn(need(r.p.level));
        r.learn(need(r.p.level));
        r.p.picks += 1;
        r.next_boon();
        while let State::Choose(Pick { why: Why::Boon, cards, .. }) = r.state {
            let rank = |c: &Option<Card>| match c {
                Some(Card::Boon(b)) => like.iter().position(|l| l == b).unwrap_or(9),
                _ => 99,
            };
            r.choose((0..3).min_by_key(|i| rank(&cards[*i])).unwrap());
        }
        r.state = State::Play;
        // A mod on most floors, from armories, shops and bosses.
        if f != 2 {
            r.fit([Mod::Flaming, Mod::Quick, Mod::Echo, Mod::Keen, Mod::Echo, Mod::Quick][f as usize % 6]);
        }
    }
    r.p.hp = r.p.max_hp;
    r
}

#[test]
fn a_build_grows_strong() {
    for class in CLASSES {
        let start = dps(&mut build(class, 0), 15);
        let mid = dps(&mut build(class, 3), 15);
        let mut last = build(class, 6);
        let hp = last.p.max_hp / class.stats().hp;
        let end = dps(&mut last, 15);
        println!("{class:?}: {start:.1} a second, x{:.1} on floor 4, x{:.1} on floor 7, health x{hp:.1}", mid / start, end / start);
        assert!(end > start * 6.0 && end < start * 16.0, "{class:?}: x{}", end / start);
        assert!(mid > start * 2.0);
    }
}

/// How many levels a floor's foes are worth, for tuning.
#[test]
#[ignore]
fn experience() {
    for depth in 1..=LAST_FLOOR {
        let mut sum = 0.0;
        let mut n = 0;
        for seed in 0..20 {
            let r = Run::on(Floor::new(seed, depth, FIRST), Class::Sword);
            n += r.mobs.len();
            sum += r.mobs.iter().map(|m| r.worth(m)).sum::<f32>();
        }
        println!("floor {depth}: {} foes, {:.0} experience; levels {} and {} ask {}", n / 20, sum / 20.0, depth * 2 - 1, depth * 2, need(depth * 2 - 1) + need(depth * 2));
    }
}

#[test]
fn ice_that_bursts_can_come_back_by_a_spark() {
    let mut r = give_mod(Class::Sword, Mod::Heavy, 3);
    let (i, j) = (dummy(&mut r, 16.0, 1.0), dummy(&mut r, 26.0, 500.0));
    r.mobs[i].status.frozen = 60;
    r.mobs[j].status.shock = 60;
    assert!(r.smite(i, 1.0, 0.0, 0.0, true, Harm::Plain));
    assert!(r.mobs[i].hp < 0.0 && r.mobs[j].hp < 500.0);
}
