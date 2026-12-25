//! Relics, the trial, tides and tremors, what is kept, and what lies past the
//! last floor.

use crate::cells::*;
use crate::gen::*;
use crate::save::{pack, unpack, Best, Kept};
use crate::sim::*;
use crate::tests::{foe, start};

fn with(r: Relic) -> Run {
    let mut run = start(Class::Sword);
    run.bestow(r);
    run
}

/// The same, but by the door, with level floor to the right.
fn at_door(relic: Option<Relic>) -> Run {
    let mut r = relic.map_or_else(|| start(Class::Sword), with);
    let (x, y) = r.world.floor.start_pos();
    let room = x.div_euclid(ROOM_W) * ROOM_W;
    r.p.a = Actor::new((room + 32) as f32, y as f32, 8, 14);
    wait(&mut r, 5, &Input::default());
    assert!(r.p.a.ground);
    r
}

fn wait(r: &mut Run, n: u32, i: &Input) {
    for _ in 0..n {
        r.tick(i);
    }
}

fn count(r: &Run, m: Mat, far: i32) -> usize {
    let (x, y) = r.p.a.mid();
    let (x, y) = (x as i32, y as i32);
    (y - far..y + far).flat_map(|y| (x - far..x + far).map(move |x| (x, y))).filter(|&(x, y)| r.world.grid.mat(x, y) == m).count()
}

// ---------------------------------------------------------------------- relics

#[test]
fn the_killed_turn_to_gold() {
    // Most of one goes to dust, so look at a few.
    let mut left = (0, 0);
    for n in 0..20 {
        let mut r = with(Relic::Midas);
        wait(&mut r, n, &Input::default());
        foe(&mut r, 30.0);
        r.wound(0, 1e6, 0.0, 0.0);
        wait(&mut r, 1, &Input::default());
        let of = |m: Mat| r.world.bodies.iter().flatten().flat_map(|b| b.cells.iter()).filter(|&&c| c != 0 && (c >> 8) as Mat == m).count();
        left = (left.0 + of(BRASS), left.1 + of(ORE));
    }
    assert!(left.0 > 400 && (left.0 / 12..left.0 / 4).contains(&left.1), "{left:?}");
}

/// A pool of a liquid beside the player, with the near edge at `dx`.
fn pool(r: &mut Run, m: Mat, dx: i32, w: i32) {
    let (x, feet) = (r.p.a.mid().0 as i32, (r.p.a.y + 14.0) as i32);
    for y in feet..feet + 16 {
        for x in x + dx..x + dx + w {
            r.world.grid.set_mat(x, y, m);
        }
    }
}

#[test]
fn water_and_lava_carry_whoever_walks_like_winter() {
    for m in [WATER, LAVA] {
        let across = |r: &mut Run| {
            let (x, y) = (r.p.a.x, r.p.a.y);
            pool(r, m, 8, 60);
            let mut deep: f32 = 0.0;
            for _ in 0..70 {
                r.tick(&Input { walk: 1, ..Default::default() });
                deep = deep.max(r.p.a.y - y);
            }
            (r.p.a.x - x, deep)
        };
        let (far, deep) = across(&mut at_door(Some(Relic::Tread)));
        assert!(far > 60.0 && deep < 4.0, "{} {far} {deep}", info(m).name);
        let (_, deep) = across(&mut at_door(None));
        assert!(deep > 6.0, "without it, it sinks: {deep}");
    }
}

#[test]
fn moles_walk_through_walls() {
    let wall = |r: &mut Run| {
        let (x, feet) = (r.p.a.mid().0 as i32, (r.p.a.y + 14.0) as i32);
        for y in feet - 60..feet {
            for x in x + 12..x + 40 {
                r.world.grid.set_mat(x, y, STONE);
            }
        }
        let x = r.p.a.x;
        wait(r, 300, &Input { walk: 1, ..Default::default() });
        r.p.a.x - x
    };
    assert!(wall(&mut at_door(None)) < 14.0);
    let far = wall(&mut at_door(Some(Relic::Mole)));
    assert!(far > 45.0, "{far}");
    // The same to the left, out of the room itself.
    let mut r = with(Relic::Mole);
    let x = r.p.a.x;
    wait(&mut r, 300, &Input { walk: -1, ..Default::default() });
    assert!(x - r.p.a.x > 60.0, "{}", x - r.p.a.x);
}

#[test]
fn salamanders_bathe_in_lava() {
    let mut r = with(Relic::Salamander);
    r.p.hp = 30.0;
    pool(&mut r, LAVA, -20, 40);
    wait(&mut r, 120, &Input::default());
    assert_eq!(r.p.hp, 30.0);
    let mut r = with(Relic::Salamander);
    let fires = count(&r, FIRE, 60);
    wait(&mut r, 1, &Input { dodge: true, walk: 1, ..Default::default() });
    wait(&mut r, 6, &Input::default());
    assert!(count(&r, FIRE, 60) > fires + 3);
}

#[test]
fn a_blow_slows_foes_down() {
    let gone = |hit: bool| {
        let mut r = with(Relic::Hourglass);
        foe(&mut r, 80.0);
        r.mobs[0].awake = true;
        if hit {
            r.hurt(1.0, 0.0, 0.0);
        }
        let x = r.mobs[0].a.x;
        wait(&mut r, 45, &Input::default());
        (x - r.mobs[0].a.x).abs()
    };
    let (fast, slow) = (gone(false), gone(true));
    assert!(slow > 0.0 && slow < fast * 0.6, "{slow} next to {fast}");
}

#[test]
fn a_pact_trades_health_for_specials_but_never_kills() {
    let mut r = with(Relic::Pact);
    let mut n = 0;
    for t in 0..200 {
        r.tick(&Input { special: t % 2 == 0, ..Default::default() });
        n += r.cues.iter().filter(|c| **c == Cue::Special).count();
    }
    assert!(n > 8, "{n} specials");
    assert!(r.p.hp < r.p.max_hp && r.p.hp > 0.0);
    r.p.hp = 0.5;
    wait(&mut r, 40, &Input { special: true, ..Default::default() });
    assert_eq!(r.p.hp, 0.5);
}

fn dart(r: &mut Run, dx: f32) {
    let (x, y) = r.p.a.mid();
    r.shots.push(Shot { kind: ShotKind::Dart, x: x + dx, y: y - 1.0, vx: -dx.signum() * 190.0, vy: 0.0, life: 90, id: 0, foe: true, dmg: 5.0 });
}

#[test]
fn shots_bend_away_from_a_lodestone() {
    let hit = |mut r: Run| {
        for dx in [-90.0, 90.0] {
            dart(&mut r, dx);
        }
        wait(&mut r, 60, &Input::default());
        r.p.hp < r.p.max_hp
    };
    assert!(hit(start(Class::Sword)));
    assert!(!hit(with(Relic::Lodestone)));
}

#[test]
fn coins_come_to_a_lodestone() {
    let mut r = at_door(Some(Relic::Lodestone));
    let (x, y) = r.p.a.mid();
    for i in 0..20 {
        r.world.grid.set_mat(x as i32 + 40 + i % 5, y as i32 + i / 5, COIN);
    }
    wait(&mut r, 400, &Input::default());
    assert!(r.p.gold >= 14, "{}", r.p.gold);
}

#[test]
fn a_cloud_carries_as_far_as_one_likes() {
    let top = |mut r: Run| {
        let y = r.p.a.y;
        let mut best: f32 = 0.0;
        for t in 0..160 {
            r.tick(&Input { jump: t % 18 == 0, jump_held: true, ..Default::default() });
            best = best.max(y - r.p.a.y);
        }
        best
    };
    let (with, without) = (top(with(Relic::Cloud)), top(start(Class::Sword)));
    assert!(with > without + 20.0, "{with} {without}");
}

#[test]
fn an_idol_stands_unhurt_and_bursts() {
    let mut r = with(Relic::Idol);
    wait(&mut r, STILL as u32 + 2, &Input::default());
    assert!(r.p.stony());
    r.hurt(20.0, 0.0, 0.0);
    assert_eq!(r.p.hp, r.p.max_hp);
    foe(&mut r, 18.0);
    let hp = r.mobs[0].hp;
    wait(&mut r, 2, &Input { walk: 1, ..Default::default() });
    assert!(!r.p.stony() && r.mobs.first().is_none_or(|m| m.hp < hp));
    // It does not last.
    wait(&mut r, 800, &Input::default());
    assert!(!r.p.stony());
}

#[test]
fn souls_go_for_the_living() {
    let mut r = with(Relic::Lantern);
    foe(&mut r, 24.0);
    r.wound(0, 1e6, 0.0, 0.0);
    wait(&mut r, 4, &Input::default());
    assert_eq!(r.p.wonders.wisps.len(), 1);
    foe(&mut r, 70.0);
    r.mobs[0].awake = true;
    let hp = r.mobs[0].hp;
    for _ in 0..300 {
        r.p.safe = 9;
        r.tick(&Input::default());
    }
    assert!(r.p.wonders.wisps.iter().all(|w| w.t < 300) && r.mobs.first().is_none_or(|m| m.hp < hp));
}

#[test]
fn coins_take_the_blow() {
    let mut r = with(Relic::Purse);
    r.p.gold = 30;
    r.hurt(20.0, 0.0, 0.0);
    assert_eq!(r.p.gold, 0);
    assert!((r.p.max_hp - r.p.hp - 10.0).abs() < 0.1, "{}", r.p.hp);
}

#[test]
fn a_dodge_leaves_a_shadow_that_bursts() {
    let mut r = with(Relic::Shadow);
    foe(&mut r, -14.0);
    let hp = r.mobs[0].hp;
    wait(&mut r, 1, &Input { dodge: true, walk: 1, ..Default::default() });
    assert!(r.tricks.decoy.is_some());
    wait(&mut r, 100, &Input::default());
    assert!(r.tricks.decoy.is_none() && r.mobs.first().is_none_or(|m| m.hp < hp));
}

#[test]
fn bombs_come_back_to_a_horn_but_do_not_pile_up() {
    let mut r = with(Relic::Horn);
    r.p.tools.clear();
    wait(&mut r, 3000, &Input::default());
    assert_eq!(r.p.tools, vec![(Tool::Bomb, 3)]);
}

// ------------------------------------------------------------------- the trial

/// A run on the plinth of its floor's trial.
pub(crate) fn on_trial(seed: u32) -> (Run, usize) {
    let route = Route { biome: BIOMES[seed as usize % BIOMES.len()], twist: Twist::Plain };
    let mut r = Run::on(Floor::new(seed, 2, route), Class::Sword);
    let s = r.sites.iter().position(|s| s.kind == SiteKind::Trial).expect("a trial on floor 2");
    let (x, y) = (r.sites[s].x as f32, r.sites[s].y as f32);
    r.p.a = Actor::new(x, y, 8, 14);
    r.world.focus(x, y);
    r.p.max_hp = 1e6;
    r.p.hp = 1e6;
    wait(&mut r, 5, &Input::default());
    (r, s)
}

#[test]
fn every_floor_without_a_boss_has_a_trial() {
    for seed in 0..40 {
        for depth in 1..=LAST_FLOOR + 5 {
            let f = Floor::new(seed, depth, FIRST);
            let n = f.rooms.iter().flat_map(|r| &r.things).filter(|t| matches!(t.0, Thing::Site(SiteKind::Trial))).count();
            assert_eq!(n, (f.boss().is_none() && depth > 1) as usize, "seed {seed} depth {depth}");
        }
    }
}

#[test]
fn a_trial_shuts_its_doors_until_three_waves_are_beaten() {
    for seed in 0..9 {
        let (mut r, s) = on_trial(seed);
        let room = r.world.floor.room_at(r.sites[s].x, r.sites[s].y - 8).unwrap();
        let (x0, y0) = (r.world.floor.rooms[room].x * ROOM_W, r.world.floor.rooms[room].y * ROOM_H);
        let open = |r: &Run| {
            let d = r.world.floor.rooms[room].doors;
            let free = |x: i32| (DOOR_TOP + 4..FLOOR - 2).filter(|&y| r.world.grid.kind(x0 + x, y0 + y) == Kind::Empty).count() > 20;
            (d & LEFT == 0 || free(8)) && (d & RIGHT == 0 || free(ROOM_W - 9))
        };
        assert!(open(&r), "seed {seed}");
        r.tick(&Input { enter: true, ..Default::default() });
        assert!(r.trial.is_some());
        let sides = r.world.floor.rooms[room].doors & (LEFT | RIGHT) != 0;
        assert!(!sides || !open(&r), "seed {seed}: shut");
        let (mut came, mut waves) = (0, 0);
        for _ in 0..3000 {
            r.tick(&Input::default());
            if r.freeze > 0 {
                continue;
            }
            waves = r.trial.as_ref().map_or(waves, |t| t.wave);
            for i in 0..r.mobs.len() {
                // Each gets a moment to show itself.
                if r.world.floor.room_at(r.mobs[i].a.mid().0 as i32, r.mobs[i].a.mid().1 as i32) == Some(room) && r.mobs[i].walk_t >= 0.0 && r.ticks % 40 == 0 {
                    came += 1;
                    r.wound(i, 1e6, 0.0, 0.0);
                }
            }
            if r.trial.is_none() {
                break;
            }
        }
        assert!(r.trial.is_none(), "seed {seed}: it ends");
        assert_eq!(waves, WAVES);
        assert!(came >= 4, "seed {seed}: {came} came");
        assert!(r.trial_won() && open(&r), "seed {seed}: open again");
        // One of three, and that is that.
        let (x, y) = (r.sites[s].x as f32, r.sites[s].y as f32);
        r.p.a = Actor::new(x, y, 8, 14);
        r.freeze = 0;
        r.tick(&Input { enter: true, ..Default::default() });
        let State::Choose(p) = r.state else { panic!("seed {seed}: {:?}", r.state) };
        assert!(p.cards.iter().all(|c| matches!(c, Some(Card::Relic(_)))));
        assert!(r.choose(1));
        assert_eq!(r.p.relics.len(), 1);
        assert!(r.sites[s].used && r.state == State::Play);
    }
}

#[test]
fn a_wave_lasts_until_its_husks_lie_still() {
    let (mut r, _) = on_trial(4);
    r.tick(&Input { enter: true, ..Default::default() });
    // The last wave, with one husk left of it.
    let (x, y) = r.trial.as_ref().unwrap().corner();
    let t = r.trial.as_mut().unwrap();
    (t.wave, t.t, t.coming) = (WAVES, HERALD + 1, Vec::new());
    r.mobs.clear();
    r.mobs.push(Mob::new(Foe::Husk, None, 2, (x + 120) as f32, (y + FLOOR) as f32));
    r.wound(0, r.mobs[0].hp + 1.0, 0.0, 0.0);
    for _ in 0..100 {
        r.tick(&Input::default());
    }
    assert!(r.mobs.is_empty() && r.hunt.heaps.len() == 1, "it lies in a heap");
    assert!(r.trial.is_some(), "it isn't over yet");
    while r.mobs.is_empty() {
        r.tick(&Input::default());
        assert!(r.ticks < 1500, "it gets up");
    }
    r.wound(0, 1e6, 0.0, 0.0);
    for _ in 0..60 {
        r.tick(&Input::default());
    }
    assert!(r.trial.is_none() && r.trial_won());
}

#[test]
fn whoever_leaves_a_trial_has_lost_it() {
    let (mut r, s) = on_trial(4);
    r.tick(&Input { enter: true, ..Default::default() });
    let (x, y) = r.world.floor.start_pos();
    r.p.a = Actor::new(x as f32, y as f32, 8, 14);
    r.world.focus(x as f32, y as f32);
    for _ in 0..400 {
        r.p.hp = r.p.max_hp;
        r.tick(&Input::default());
    }
    assert!(r.trial.is_none() && r.sites[s].used && !r.trial_won());
}

#[test]
fn bots_hold_out_too() {
    let mut won = 0;
    std::thread::scope(|sc| {
        let all: Vec<_> = (0..30)
            .map(|seed| {
                sc.spawn(move || {
                    let (mut r, _) = on_trial(seed * 3 + 1);
                    r.p.level = 4;
                    let mut bot = crate::bot::Bot::new(true);
                    for _ in 0..60 * 120 {
                        r.p.hp = r.p.max_hp;
                        bot.play(&mut r);
                        if !r.p.relics.is_empty() {
                            return true;
                        }
                    }
                    false
                })
            })
            .collect();
        won = all.into_iter().map(|t| t.join().unwrap()).filter(|w| *w).count();
    });
    assert!(won >= 24, "{won} of 30");
}

// ---------------------------------------------------------------------- twists

fn twisted(t: Twist) -> Run {
    let mut r = Run::on(Floor::new(12, 2, Route { biome: Biome::Keep, twist: t }), Class::Sword);
    r.p.max_hp = 1e6;
    r.p.hp = 1e6;
    r.mobs.clear();
    r
}

#[test]
fn tides_come_and_go() {
    let mut r = twisted(Twist::Flood);
    let wet = |r: &Run| {
        let (x, base) = (r.p.a.mid().0 as i32, floor_of(r.p.a.y) as i32);
        (x - 40..x + 160).flat_map(|x| (base - 40..base).map(move |y| (x, y))).filter(|&(x, y)| r.world.grid.mat(x, y) == WATER).count()
    };
    let dry = wet(&r);
    let mut most = 0;
    for _ in 0..1000 {
        r.tick(&Input::default());
        most = most.max(wet(&r));
    }
    assert!(most > dry + 900, "{dry} to {most}");
    wait(&mut r, 620, &Input::default());
    assert!(wet(&r) < most / 4, "{most} to {}", wet(&r));
}

#[test]
fn tremors_bring_the_roof_down() {
    let mut r = twisted(Twist::Quake);
    let bodies = r.world.stats().0;
    let mut warned = false;
    let mut hurt = false;
    let mut most = 0;
    for _ in 0..1100 {
        r.tick(&Input::default());
        warned |= r.cues.iter().any(|c| matches!(c, Cue::Warn(..)));
        hurt |= r.p.hp < r.p.max_hp;
        most = most.max(r.world.stats().0);
        assert!(!hurt || warned);
    }
    assert!(warned && most > bodies + 2, "{bodies} to {most}");
}

// -------------------------------------------------------------- what is kept

#[test]
fn a_run_is_kept_and_goes_on_the_same() {
    let mut r = start(Class::Staff);
    r.p.boons.extend([Boon::Edge, Boon::Edge, Boon::Riposte]);
    r.p.mods.push(Mod::Gilded);
    r.p.relics.extend([Relic::Horn, Relic::Midas]);
    r.p.tools = vec![(Tool::Decoy, 2), (Tool::Grapple, 1)];
    (r.p.gold, r.p.level, r.p.xp, r.p.hp, r.p.curses, r.p.element) = (321, 5, 17, 33.5, 2, Element::Acid);
    let kept = Kept::of(&r);
    let best = Best { depth: 6, gold: 900, wins: 2 };
    let (b, k) = unpack(&pack(&best, Some(&kept)));
    assert_eq!((b, k.as_ref()), (best, Some(&kept)));
    let mut back = kept.resume(kept.world(kept.place().finish()));
    assert_eq!(Kept::of(&back), kept);
    assert_eq!((back.p.a.x, back.mobs.len(), back.p.max_hp), (r.p.a.x, r.mobs.len(), r.p.max_hp));
    // The same dice from here on.
    assert_eq!(back.rng.next(), r.rng.next());
}

#[test]
fn old_and_broken_files_are_read_for_what_is_in_them() {
    let mut old = b"RBL1".to_vec();
    for v in [5u32, 700, 1] {
        old.extend(v.to_le_bytes());
    }
    let best = Best { depth: 5, gold: 700, wins: 1 };
    assert_eq!(unpack(&old), (best, None));
    assert_eq!(unpack(&[]), (Best::default(), None));
    assert_eq!(unpack(b"something else entirely, of some length"), (Best::default(), None));
    let mut r = start(Class::Bow);
    r.p.tools.push((Tool::Bomb, 3));
    let whole = pack(&best, Some(&Kept::of(&r)));
    for n in 16..whole.len() {
        assert_eq!(unpack(&whole[..n]), (best, None), "cut at {n}");
    }
    for i in 16..whole.len() {
        let mut bent = whole.clone();
        bent[i] = 0xFF;
        // Whatever is read can be played.
        if let (_, Some(k)) = unpack(&bent) {
            assert!(k.depth > 0 && k.level > 0);
        }
    }
    // The longest run fits in what the game reads.
    r.p.boons = vec![Boon::Edge; 255];
    r.p.mods = vec![Mod::Keen; 60];
    assert!(pack(&best, Some(&Kept::of(&r))).len() < 4096);
}

// ---------------------------------------------------------- past the last floor

#[test]
fn the_last_way_out_also_leads_down() {
    let at_the_end = || {
        let mut r = Run::on(Floor::new(5, LAST_FLOOR, FIRST), Class::Hammer);
        r.mobs.clear();
        let (x, y) = r.world.floor.exit_pos();
        r.p.a = Actor::new(x as f32, y as f32, 8, 14);
        r.world.focus(x as f32, y as f32);
        r.tick(&Input { enter: true, ..Default::default() });
        assert!(matches!(r.state, State::Choose(Pick { why: Why::End, .. })));
        r
    };
    let mut r = at_the_end();
    assert!(r.choose(0));
    assert_eq!(r.state, State::Won);
    let mut r = at_the_end();
    assert!(r.choose(1));
    // There is nothing in the way but a grate.
    assert_eq!(r.state, State::Play);
    let y = r.p.a.y;
    for _ in 0..60 {
        r.tick(&Input { down: true, ..Default::default() });
    }
    assert!(r.p.a.y > y + 12.0);
}

#[test]
fn floors_go_on_and_foes_grow() {
    let mut met = std::collections::HashSet::new();
    for seed in 0..12 {
        for depth in LAST_FLOOR + 1..LAST_FLOOR + 9 {
            let r = Run::on(Floor::new(seed, depth, Route { biome: BIOMES[(seed as i32 + depth) as usize % 9], twist: Twist::Plain }), Class::Sword);
            let boss = r.mobs.iter().any(|m| m.kind.is_boss());
            assert_eq!(boss, depth % 2 == 1 || depth % LAST_FLOOR == 0, "depth {depth}");
            if let Some(m) = r.mobs.iter().find(|m| m.kind.is_boss()) {
                met.insert(m.kind as usize);
                assert!(m.max_hp >= kit(m.kind).hp * 1.3, "{:?} on {depth}", m.kind);
            }
            assert!(r.mobs.len() > 8);
        }
    }
    assert_eq!(met.len(), 7, "all of them turn up again");
}

#[test]
fn a_purse_only_pays_for_blows_that_land() {
    let mut r = with(Relic::Purse);
    (r.p.gold, r.p.safe) = (100, 30);
    r.hurt(20.0, 0.0, 0.0);
    assert_eq!(r.p.gold, 100);
}
