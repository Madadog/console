//! Words, marks, floors that bite, rooms that deal, and the fourth act.

use super::*;

/// Give a slot runes as the game does it, and take up what they spell.
fn give(s: &mut Sim, slot: usize, r: Rune) -> Vec<Ev> {
    s.events.clear();
    s.choice = Some(Choice { kind: ChoiceKind::Cache, opts: vec![Opt::Rune(slot, r)], more: 0 });
    s.choose(0);
    std::mem::take(&mut s.events)
}

fn swear(s: &mut Sim, o: Oath) {
    s.choice = Some(Choice { kind: ChoiceKind::Stranger, opts: vec![Opt::Oath(o)], more: 0 });
    s.choose(0);
}

/// A run stood in a room of the given kind, below the first floor.
fn deep_room(kind: RoomKind) -> Sim {
    for seed in 1..400 {
        let mut s = started(seed);
        s.depth = 3;
        s.begin_floor();
        if let Some(i) = find(&s, kind) {
            s.enter_room(i, Some(0));
            return s;
        }
    }
    panic!("no {kind:?} room in 400 seeds");
}

/// Hit the player for about this much, now.
fn strike(s: &mut Sim, dmg: f32) -> Vec<Ev> {
    s.player.inv = 0.0;
    s.eshots.clear();
    s.eshots.push(EShot { pos: s.player.pos, vel: V2::ZERO, r: 3.0, dmg, life: 1.0 });
    s.events.clear();
    s.step(&Input::default());
    std::mem::take(&mut s.events)
}

/// An awake foe of this kind, sturdy, `dx, dy` from the player.
fn wake(s: &mut Sim, kind: Kind, dx: f32, dy: f32) -> u32 {
    let at = v2(s.player.pos.x + dx, s.player.pos.y + dy);
    let mut e = s.make_enemy(kind, at, false);
    (e.spawn, e.hp, e.max_hp) = (0.0, 100_000.0, 100_000.0);
    s.enemies.push(e);
    e.id
}

/// An awake elite with this mark.
fn marked(s: &mut Sim, kind: Kind, mark: Mark, dx: f32, dy: f32) -> u32 {
    let id = wake(s, kind, dx, dy);
    let e = s.enemies.last_mut().unwrap();
    (e.elite, e.mark) = (true, Some(mark));
    if mark == Mark::Shelled {
        e.shell = 100.0;
    }
    id
}

fn idle(s: &mut Sim, frames: u32) -> Vec<Ev> {
    let mut evs = Vec::new();
    for _ in 0..frames {
        s.step(&Input::default());
        evs.append(&mut s.events);
    }
    evs
}

// ------------------------------------------------------------------- words

#[test]
fn two_runes_that_belong_together_spell_a_word() {
    for w in WORDS {
        let (a, b) = w.runes();
        assert!(a != b && w.other(a) == Some(b) && w.other(b) == Some(a));
        let k = SKILLS.into_iter().find(|&k| w.fits(k)).unwrap_or_else(|| panic!("{} fits nothing", w.name()));
        let mut s = with(&[k, if k == Skill::Bolt { Skill::Nova } else { Skill::Bolt }]);
        assert!(!give(&mut s, 0, a).iter().any(|e| matches!(e, Ev::Word(..))), "{} takes both", w.name());
        assert_eq!(s.word(0, w), 0);
        // The second rune says so once; more of them only make it stronger.
        assert!(finishes(&s.slots[0], b).contains(&w));
        assert!(give(&mut s, 0, b).contains(&Ev::Word(0, w)), "{} goes unsaid", w.name());
        assert_eq!((s.word(0, w), s.word(1, w)), (1, 0));
        assert!(!give(&mut s, 0, b).iter().any(|e| matches!(e, Ev::Word(..))));
        assert_eq!(s.word(0, w), 1, "it takes pairs");
        give(&mut s, 0, a);
        assert_eq!(s.word(0, w), 2);
        s.relics[Relic::Lexicon as usize] = true;
        add_rune(&mut s, 0, a, 0);
        assert_eq!((s.word(0, w), s.word(1, w)), (3, 0), "the lexicon only lifts words you have");
    }
}

/// A bolt with these runes, and a dummy to shoot at.
fn worded(k: Skill, runes: &[(Rune, u8)], dx: f32) -> (Sim, u32) {
    let mut s = with(&[k]);
    for &(r, n) in runes {
        add_rune(&mut s, 0, r, n);
    }
    let id = dummy(&mut s, dx, 0.0);
    (s, id)
}

#[test]
fn words_do_what_they_say() {
    // PYRE: what it bursts leaves the floor burning, and the fire bites.
    let (mut s, id) = worded(Skill::Bolt, &[(Rune::Ember, 1), (Rune::Burst, 1)], 40.0);
    s.enemies.iter_mut().find(|e| e.id == id).unwrap().hp = 1.0;
    let mut fires = 0;
    for _ in 0..60 {
        hold(&mut s, 0, 1);
        fires = fires.max(s.fires.len());
    }
    assert_eq!(fires, 1);

    // BRITTLE: a crit on a chilled foe stops it dead.
    let (mut s, id) = worded(Skill::Bolt, &[(Rune::Frost, 1), (Rune::Sharp, 9)], 40.0);
    let mut froze = false;
    for _ in 0..90 {
        froze |= hold(&mut s, 0, 1).iter().any(|e| matches!(e, Ev::Freeze(_)));
    }
    assert!(froze && foe(&s, id).chill_t > 0.0);

    // STORM: a fourth cast brings lightning down on more than one foe.
    let (mut s, _) = worded(Skill::Bolt, &[(Rune::Volt, 1), (Rune::Surge, 1)], 60.0);
    let behind = dummy(&mut s, -60.0, 0.0);
    let evs = hold(&mut s, 0, 90);
    assert!(evs.iter().filter(|e| matches!(e, Ev::Strike(_))).count() >= 2);
    assert!(hp_lost(&s, behind) > 0.0, "the storm looks behind you");

    // HARVEST: kills raise your health, and stop at the cap.
    let (mut s, _) = worded(Skill::Bolt, &[(Rune::Reap, 9), (Rune::Leech, 9)], 40.0);
    let hp = s.player.max_hp;
    s.player.xp_need = 1e9;
    for _ in 0..60 {
        for e in s.enemies.iter_mut() {
            e.hp = 1.0;
        }
        while s.enemies.len() < 6 {
            let dy = s.enemies.len() as f32 * 6.0 - 18.0;
            dummy(&mut s, 40.0, dy);
        }
        hold(&mut s, 0, 20);
    }
    assert!((s.player.max_hp - hp - HARVEST_MAX).abs() < 0.01, "{} more", s.player.max_hp - hp);

    // FLURRY: the same time holds more casts.
    let casts = |n: u8| {
        let (mut s, _) = worded(Skill::Bolt, &[(Rune::Haste, 1), (Rune::Fork, n)], 60.0);
        hold(&mut s, 0, 4000);
        s.slots[0].casts
    };
    assert!(casts(1) as f32 > casts(0) as f32 * 1.1, "{} casts, then {}", casts(0), casts(1));

    // QUAKE: what stands beside the foe you hit feels it too.
    for (swell, felt) in [(0, false), (1, true)] {
        let (mut s, _) = worded(Skill::Bolt, &[(Rune::Brutal, 1), (Rune::Swell, swell)], 60.0);
        let near = dummy(&mut s, 60.0, 26.0);
        hold(&mut s, 0, 60);
        assert_eq!(hp_lost(&s, near) > 0.0, felt);
    }

    // CANON: echoes land harder.
    let echoed = |surge: u8| {
        let (mut s, id) = worded(Skill::Lance, &[(Rune::Echo, 1), (Rune::Surge, surge)], 60.0);
        hold(&mut s, 0, 40);
        hp_lost(&s, id)
    };
    // One cast and its echo: half again, or three quarters. Crits blur it.
    assert!(echoed(1) > echoed(0) * 1.05);

    // SWARM: shards turn after foes.
    let (mut s, _) = worded(Skill::Bolt, &[(Rune::Seek, 1), (Rune::Split, 1)], 40.0);
    let mut seeking = false;
    for _ in 0..60 {
        hold(&mut s, 0, 1);
        seeking |= s.shots.iter().any(|x| x.shard && x.seek > 0);
    }
    assert!(seeking);

    // SKEWER: the second foe in line takes more than the first.
    let (mut s, a) = worded(Skill::Bolt, &[(Rune::Pierce, 1), (Rune::Sharp, 1)], 40.0);
    let b = dummy(&mut s, 80.0, 0.0);
    s.specs[0].sharp = 0;
    hold(&mut s, 0, 20);
    idle(&mut s, 30);
    let (first, second) = (hp_lost(&s, a), hp_lost(&s, b));
    assert!(first > 0.0 && second > first * 1.2, "{first} then {second}");

    // MISER: coins are teeth.
    let rich = |coins: u32| {
        let (mut s, id) = worded(Skill::Lance, &[(Rune::Hoard, 1), (Rune::Brutal, 1)], 60.0);
        s.coins = coins;
        hold(&mut s, 0, 30);
        hp_lost(&s, id)
    };
    assert!((rich(60) / rich(0) - 1.2).abs() < 0.01);
    assert!((rich(6000) / rich(0) - 1.4).abs() < 0.01, "there is a most it can add");

    // STEAM: fire on frost puts both out, and scalds.
    let (mut s, id) = worded(Skill::Bolt, &[(Rune::Ember, 1), (Rune::Frost, 1)], 40.0);
    let near = dummy(&mut s, 40.0, 24.0);
    let mut out = false;
    for _ in 0..90 {
        hold(&mut s, 0, 1);
        let e = foe(&s, id);
        out |= hp_lost(&s, id) > 0.0 && e.burn_t <= 0.0 && e.chill_t <= 0.0;
    }
    assert!(out && hp_lost(&s, near) > 0.0);

    // ACCORD: a linked cast is no weaker cousin.
    let linked = |hoard: u8| {
        let mut s = with(&[Skill::Bolt, Skill::Lance]);
        add_rune(&mut s, 0, Rune::Link, 1);
        add_rune(&mut s, 0, Rune::Hoard, hoard);
        s.slots[0].runes[Rune::Brutal as usize] = 0;
        let id = dummy(&mut s, 60.0, 0.0);
        s.specs[0].dmg = 0.001;
        hold(&mut s, 0, 60);
        hp_lost(&s, id)
    };
    assert!(linked(1) > linked(0) * 1.2);
}

#[test]
fn nothing_stays_frozen_for_good() {
    let mut s = with(&[Skill::Bolt]);
    add_rune(&mut s, 0, Rune::Frost, 9);
    add_rune(&mut s, 0, Rune::Sharp, 9);
    let id = wake(&mut s, Kind::Grub, 80.0, 0.0);
    let (mut solid, mut free) = (0, 0);
    for _ in 0..600 {
        s.player.hp = s.player.max_hp;
        hold(&mut s, 0, 1);
        if foe(&s, id).frozen > 0.0 { solid += 1 } else { free += 1 }
    }
    assert!(solid > 60 && free > 60, "{solid} frames solid, {free} free");
    // And bosses never are.
    let mut s = facing(0);
    s.slots = vec![Slot::new(Skill::Bolt)];
    add_rune(&mut s, 0, Rune::Frost, 9);
    add_rune(&mut s, 0, Rune::Sharp, 9);
    for _ in 0..300 {
        s.player.hp = s.player.max_hp;
        s.enemies[0].hp = s.enemies[0].max_hp;
        hold(&mut s, 0, 1);
        assert!(s.enemies[0].frozen <= 0.0);
    }
}

// ------------------------------------------------------------------- marks

#[test]
fn elites_past_the_first_floor_are_marked() {
    let mut s = started(3);
    assert!(s.make_enemy(Kind::Grub, centre(), true).mark.is_none(), "the first floor is spared");
    s.depth = 5;
    let mut seen = Vec::new();
    for _ in 0..200 {
        assert!(s.make_enemy(Kind::Grub, centre(), false).mark.is_none());
        let m = s.make_enemy(Kind::Grub, centre(), true).mark.expect("a mark");
        if !seen.contains(&m) {
            seen.push(m);
        }
    }
    assert_eq!(seen.len(), NMARKS);
}

#[test]
fn every_mark_does_what_it_says() {
    // SWIFT outruns its kind.
    let mut s = with(&[]);
    let id = marked(&mut s, Kind::Grub, Mark::Swift, 90.0, 0.0);
    let quick = s.foe_speed(&foe(&s, id));
    s.enemies.last_mut().unwrap().mark = Some(Mark::Numbing);
    assert!(quick > s.foe_speed(&foe(&s, id)) * 1.3);

    // SHELLED: the shell takes it first, breaks, and grows back, thinner
    // each time, until it doesn't.
    let mut s = with(&[Skill::Bolt]);
    let id = marked(&mut s, Kind::Brute, Mark::Shelled, 40.0, 0.0);
    (s.enemies[0].state, s.enemies[0].t) = (5, 1e9);
    s.enemies[0].shell = 20.0;
    let evs = hold(&mut s, 0, 30);
    assert!(evs.iter().any(|e| matches!(e, Ev::Guard(_))) && hp_lost(&s, id) == 0.0);
    let mut broke = false;
    for _ in 0..60 {
        broke |= hold(&mut s, 0, 1).iter().any(|e| matches!(e, Ev::ShellBreak(_)));
    }
    assert!(broke && hp_lost(&s, id) > 0.0);
    let mut last = foe(&s, id).max_hp * 0.3;
    let mut grown = 0;
    loop {
        idle(&mut s, 60 * 6);
        let shell = foe(&s, id).shell;
        if shell <= 0.0 {
            break;
        }
        assert!(shell < last * 0.6 && shell == foe(&s, id).full_shell());
        (last, grown) = (shell, grown + 1);
        s.enemies[0].shell = 0.0;
    }
    assert!(grown >= 2);

    // VOLATILE: a marked blast where it fell.
    let mut s = with(&[Skill::Bolt]);
    marked(&mut s, Kind::Grub, Mark::Volatile, 40.0, 0.0);
    s.enemies[0].hp = 1.0;
    hold(&mut s, 0, 20);
    assert!(s.enemies.is_empty() && s.blasts.iter().any(|b| b.hostile));

    // MENDING: heals the common sort, not itself or other elites.
    let mut s = with(&[]);
    let a = marked(&mut s, Kind::Hive, Mark::Mending, 60.0, 0.0);
    let b = marked(&mut s, Kind::Hive, Mark::Mending, 60.0, 30.0);
    let c = wake(&mut s, Kind::Hive, 60.0, -30.0);
    for e in s.enemies.iter_mut() {
        e.hp *= 0.5;
    }
    idle(&mut s, 240);
    assert_eq!((hp_lost(&s, a), hp_lost(&s, b)), (50_000.0, 50_000.0));
    assert!(hp_lost(&s, c) < 45_000.0);

    // TEEMING: half dead, it isn't alone, but only once.
    let mut s = with(&[]);
    marked(&mut s, Kind::Hive, Mark::Teeming, 120.0, 0.0);
    s.enemies[0].t = 1e9;
    idle(&mut s, 5);
    assert_eq!(s.enemies.len(), 1);
    s.enemies[0].hp *= 0.4;
    idle(&mut s, 5);
    assert_eq!(s.enemies.len(), 4);
    idle(&mut s, 60);
    assert_eq!(s.enemies.len(), 4);

    // STORMING: shots, from a thing that has none.
    let mut s = with(&[]);
    marked(&mut s, Kind::Grub, Mark::Storming, 90.0, 0.0);
    let mut shots = 0;
    for _ in 0..200 {
        s.player.hp = s.player.max_hp;
        idle(&mut s, 1);
        shots = shots.max(s.eshots.len());
    }
    assert!(shots >= 3);

    // NUMBING: you wade beside it.
    let mut s = with(&[]);
    marked(&mut s, Kind::Hive, Mark::Numbing, 40.0, 0.0);
    let free = s.walk_speed();
    idle(&mut s, 2);
    assert!((s.walk_speed() / free - NUMB_SLOW).abs() < 0.01);
    s.enemies.clear();
    idle(&mut s, 2);
    assert_eq!(s.walk_speed(), free);

    // UNDYING: twice, not three times.
    let mut s = with(&[Skill::Bolt]);
    marked(&mut s, Kind::Brute, Mark::Undying, 40.0, 0.0);
    let kills = |evs: &[Ev]| evs.iter().filter(|e| matches!(e, Ev::Kill { .. })).count();
    s.enemies[0].hp = 1.0;
    let evs = hold(&mut s, 0, 20);
    assert!(evs.iter().any(|e| matches!(e, Ev::Rise(_))) && kills(&evs) == 0 && s.enemies.len() == 1);
    s.enemies[0].hp = 1.0;
    s.player.xp_need = 1e9;
    let evs = hold(&mut s, 0, 90);
    assert!(kills(&evs) == 1 && s.enemies.is_empty());
}

// ------------------------------------------------------------------ floors

#[test]
fn rooms_get_ground_and_keep_their_ways_clear() {
    let mut seen = [0u32; 6];
    for seed in 0..400 {
        for depth in [1, 2, 5, 8, 11] {
            let t = gen_room(&mut Rng::new(seed), RoomKind::Fight);
            let g = gen_ground(&mut Rng::new(seed ^ 99), RoomKind::Fight, depth, &t);
            for y in 0..RH {
                for x in 0..RW {
                    let v = g[y * RW + x];
                    if v == 0 {
                        continue;
                    }
                    seen[v as usize] += 1;
                    assert_eq!(t[y * RW + x], 0, "ground in a wall");
                    // As the act has it, and mirrored.
                    let other = g[y * RW + RW - 1 - x];
                    match act_of(depth) {
                        0 => assert_eq!((v, other), (BRAMBLE, BRAMBLE)),
                        1 => assert_eq!((v, other), (VENT, VENT)),
                        2 => assert_eq!((v, other), (RIFT, RIFT)),
                        _ => assert!((v, other) == (NORTH, SOUTH) || (v, other) == (SOUTH, NORTH)),
                    }
                }
            }
            assert!(depth > 1 || g.iter().all(|&v| v == 0), "the first floor is plain");
            let at = |p: V2| g[(p.y / TILE) as usize * RW + (p.x / TILE) as usize];
            assert!(at(centre()) == 0 && (0..4).all(|d| at(door_inside(d)) == 0));
            // Two rifts or none: each has somewhere to go.
            assert!(matches!(g.iter().filter(|&&v| v == RIFT).count(), 0 | 2));
            // Never in a boss's room, or a shop.
            for kind in [RoomKind::Boss, RoomKind::Mini, RoomKind::Shop, RoomKind::Start] {
                assert!(gen_ground(&mut Rng::new(seed), kind, depth, &t).iter().all(|&v| v == 0));
            }
        }
    }
    assert!(seen[1..].iter().all(|&n| n > 0), "{seen:?}");
}

#[test]
fn the_ground_does_what_it_says() {
    let lay = |v: u8| {
        let mut s = with(&[]);
        s.ground = [v; RW * RH];
        s
    };
    let east = Input { mx: 1.0, ..Default::default() };
    let walked = |s: &mut Sim| {
        let from = s.player.pos;
        for _ in 0..30 {
            s.step(&east);
        }
        s.player.pos - from
    };
    let plain = walked(&mut lay(0));
    let slow = walked(&mut lay(BRAMBLE));
    assert!((slow.x / plain.x - BRAMBLE_SLOW).abs() < 0.02);
    // Rolling clears them.
    let mut s = lay(BRAMBLE);
    let from = s.player.pos;
    s.step(&Input { mx: 1.0, ability: true, ..Default::default() });
    for _ in 0..8 {
        s.step(&east);
    }
    assert!(s.player.pos.x - from.x > 25.0);
    // Currents carry you, and foes with you.
    for (v, way) in [(NORTH, -1.0), (SOUTH, 1.0)] {
        let mut s = lay(v);
        let id = wake(&mut s, Kind::Husk, 90.0, 0.0);
        let (p, e) = (s.player.pos, foe(&s, id).pos);
        idle(&mut s, 30);
        assert!(((s.player.pos.y - p.y) * way - CURRENT * 0.5).abs() < 1.0);
        assert!((foe(&s, id).pos.y - e.y) * way > CURRENT * 0.3);
    }
    // A rift sets you down across the room, and doesn't take you straight back.
    let mut s = with(&[]);
    s.player.pos = tile_centre(5, 4);
    s.ground[4 * RW + 5] = RIFT;
    s.ground[4 * RW + RW - 6] = RIFT;
    let evs = idle(&mut s, 1);
    assert!(evs.iter().any(|e| matches!(e, Ev::Rift { .. })));
    assert!((s.player.pos.x - tile_centre(RW - 6, 4).x).abs() < 1.0);
    let evs = idle(&mut s, 300);
    assert!(!evs.iter().any(|e| matches!(e, Ev::Rift { .. })), "you stay till you step off it");
    // A vent burns you, and them.
    let mut s = fighting(5);
    s.enemies.clear();
    s.tiles = with(&[]).tiles;
    s.player.pos = centre();
    s.vents = vec![(centre() + v2(12.0, 0.0), 0.1)];
    let id = wake(&mut s, Kind::Hive, 24.0, 0.0);
    let hp = s.player.hp;
    idle(&mut s, 80);
    assert!(s.player.hp < hp && hp_lost(&s, id) > 0.0);
}

// ------------------------------------------------------------- rooms & deals

#[test]
fn a_forge_reworks_what_you_have() {
    for seed in 0..60 {
        let mut s = started(seed);
        s.depth = 4;
        s.slots = vec![Slot::new(Skill::Bolt), Slot::new(Skill::Nova)];
        s.slots[0].runes[Rune::Split as usize] = 2;
        s.slots[0].runes[Rune::Ember as usize] = 1;
        s.begin_floor();
        let Some(i) = find(&s, RoomKind::Forge) else { continue };
        s.enter_room(i, None);
        assert_eq!(s.phase, Phase::Open);
        let wares = s.rooms[i].wares.clone();
        assert_eq!(wares.len(), 3);
        assert!(wares.iter().all(|w| !w.blood && w.price > 0 && s.for_sale(w)));
        for w in &wares {
            match w.item {
                // Never into a skill that would waste a rune.
                Item::Opt(Opt::Reforge(slot, k)) => assert!(RUNES.iter().all(|&r| s.slots[slot].rune(r) == 0 || r.fits(k)) && !s.has_skill(k)),
                Item::Opt(Opt::Twin(slot, r)) => assert!(s.slots[slot].rune(r) > 0),
                Item::Opt(Opt::Rune(slot, r)) => assert!(!finishes(&s.slots[slot], r).is_empty()),
                ref other => panic!("a forge sells {other:?}"),
            }
        }
        // Take the lot, standing on each in turn.
        s.coins = 500;
        let (before, mut runes) = (s.slots.clone(), 0);
        for w in &wares {
            if s.for_sale(w) {
                s.player.pos = w.pos;
                idle(&mut s, 60);
                runes += matches!(w.item, Item::Opt(Opt::Rune(..))) as u32;
            }
        }
        let total = |v: &[Slot]| v.iter().map(|x| x.rune_total()).sum::<u32>();
        assert!(total(&s.slots) > total(&before) + runes, "the doubled runes are there");
        assert!(s.slots.iter().zip(&before).any(|(a, b)| a.skill != b.skill));
        for x in &s.slots {
            assert!(RUNES.iter().all(|&r| x.rune(r) == 0 || r.fits(x.skill)), "{:?}", x);
        }
        return;
    }
    panic!("no forge in sixty floors");
}

#[test]
fn a_stranger_offers_oaths_once() {
    let mut s = deep_room(RoomKind::Stranger);
    assert_eq!(s.phase, Phase::Cleared);
    s.player.pos = centre();
    idle(&mut s, 1);
    let ch = s.choice.clone().expect("an offer");
    assert_eq!((ch.kind, ch.opts.len()), (ChoiceKind::Stranger, 3));
    assert!(matches!((ch.opts[0], ch.opts[1]), (Opt::Oath(a), Opt::Oath(b)) if a != b));
    assert_eq!(ch.opts[2], Opt::Refuse);
    assert!(s.reroll_cost().is_none(), "nobody haggles with the stranger");
    let coins = s.coins;
    s.choose(2);
    assert_eq!((s.coins, s.phase), (coins + WALK_ON_COINS, Phase::Open));
    assert!(s.oaths.iter().all(|&o| !o));
    let here = s.room;
    s.enter_room(0, None);
    s.enter_room(here, None);
    idle(&mut s, 5);
    assert!(s.choice.is_none() && s.phase == Phase::Open, "one offer a stranger");
}

#[test]
fn every_oath_gives_and_takes() {
    let base = with(&[Skill::Bolt]);
    let sworn = |o: Oath| {
        let mut s = with(&[Skill::Bolt]);
        swear(&mut s, o);
        assert!(s.sworn(o));
        s
    };
    let s = sworn(Oath::Hunger);
    assert!((s.specs[0].dmg / base.specs[0].dmg - 1.35).abs() < 0.001);
    let mut s = sworn(Oath::Hunger);
    s.player.xp_need = 1e9;
    for _ in 0..300 {
        dummy(&mut s, 40.0, 0.0);
        s.enemies.last_mut().unwrap().hp = 1.0;
        s.enemies.last_mut().unwrap().elite = true;
        hold(&mut s, 0, 4);
        assert!(!s.motes.iter().any(|m| m.kind == MoteKind::Heal), "the hungry are not fed");
    }

    let s = sworn(Oath::Stone);
    assert_eq!(s.player.max_hp, base.player.max_hp + 80.0);
    assert!((s.walk_speed() / base.walk_speed() - 0.85).abs() < 0.001);

    let mut s = sworn(Oath::Fever);
    assert!((s.specs[0].cd / base.specs[0].cd - 0.75).abs() < 0.001);
    let mut b = with(&[Skill::Bolt]);
    strike(&mut s, 10.0);
    strike(&mut b, 10.0);
    let lost = |s: &Sim| s.player.max_hp - s.player.hp;
    assert!((lost(&s) / lost(&b) - 1.25).abs() < 0.01);

    let mut s = sworn(Oath::Avarice);
    s.coins = 20;
    s.motes.push(Mote { pos: s.player.pos, vel: V2::ZERO, kind: MoteKind::Coin(3), age: 1.0 });
    idle(&mut s, 30);
    assert_eq!(s.coins, 26);
    strike(&mut s, 5.0);
    assert_eq!(s.coins, 22);

    // DROVE: one more wave, and QUARRY: more elites.
    let waves = |o: Option<Oath>| {
        let mut s = started(8);
        s.depth = 4;
        s.begin_floor();
        if let Some(o) = o {
            swear(&mut s, o);
        }
        let i = s.rooms.iter().position(|r| r.kind == RoomKind::Fight && !r.exit).or(find(&s, RoomKind::Fight));
        s.enter_room(i.expect("a fight"), None);
        let mut waves = 0;
        while s.phase == Phase::Fight {
            // Each comes up all at once.
            waves += s.events.drain(..).any(|e| matches!(e, Ev::Spawn(_))) as u32;
            s.enemies.iter_mut().for_each(|e| (e.mark, e.hp) = (None, 0.0));
            (s.player.hp, s.player.xp) = (s.player.max_hp, 0.0);
            s.step(&Input::default());
            if s.choice.is_some() {
                s.choose(0);
            }
        }
        waves
    };
    assert_eq!(waves(Some(Oath::Drove)), waves(None) + 1);
    let elites = |o: Option<Oath>| {
        (0..60).map(|seed| {
            let mut s = started(seed);
            s.depth = 5;
            s.begin_floor();
            if let Some(o) = o {
                swear(&mut s, o);
            }
            let Some(i) = find(&s, RoomKind::Fight) else { return 0 };
            s.enter_room(i, None);
            idle(&mut s, 60);
            s.enemies.iter().filter(|e| e.elite).count()
        }).sum::<usize>()
    };
    assert!(elites(Some(Oath::Quarry)) as f32 > elites(None) as f32 * 1.4);
}

#[test]
fn a_trial_pays_whoever_keeps_the_vow() {
    let trial = |vow: Vow| {
        for seed in 0..400 {
            let mut s = started(seed);
            s.depth = 3;
            s.begin_floor();
            if let Some(i) = s.rooms.iter().position(|r| r.vow() == Some(vow)) {
                s.enter_room(i, None);
                assert_eq!(s.trial.map(|t| (t.vow, t.broken)), Some((vow, false)));
                return s;
            }
        }
        panic!("no trial of {vow:?}");
    };
    for vow in VOWS {
        // Kept: coins and a cache of two picks.
        let mut s = trial(vow);
        let coins = s.coins;
        clear_room(&mut s);
        assert!(s.trial.is_none() && s.phase == Phase::Cleared, "{vow:?}");
        idle(&mut s, 120);
        assert!(s.coins > coins || !s.motes.is_empty());
        assert_eq!(take_cache(&mut s), [ChoiceKind::Cache, ChoiceKind::Cache]);
        // Broken: only a fight.
        let mut s = trial(vow);
        s.player.max_hp = 1e6;
        s.player.hp = 1e6;
        let evs = match vow {
            Vow::Untouched => strike(&mut s, 5.0),
            Vow::Grounded => {
                s.step(&Input { ability: true, mx: 1.0, ..Default::default() });
                std::mem::take(&mut s.events)
            }
            Vow::Swift => idle(&mut s, 60 * 40),
        };
        assert!(evs.contains(&Ev::Vow(false)) && s.trial.unwrap().broken, "{vow:?}");
        clear_room(&mut s);
        assert_eq!(s.phase, Phase::Open, "{vow:?}: a broken vow pays nothing");
    }
}

#[test]
fn cards_can_be_turned_down_for_coins() {
    let mut s = with(&[Skill::Bolt, Skill::Nova]);
    s.choice = Some(Choice { kind: ChoiceKind::Level, opts: vec![Opt::Boon(BOONS[0]), Opt::Boon(BOONS[1]), Opt::Boon(BOONS[2])], more: 1 });
    s.coins = 0;
    assert_eq!(s.reroll_cost(), Some(6));
    assert!(!s.reroll(), "not on credit");
    s.coins = 20;
    let old = s.choice.clone().unwrap().opts;
    assert!(s.reroll());
    let ch = s.choice.clone().unwrap();
    assert!(ch.opts != old && ch.opts.len() == 3 && ch.more == 1 && ch.kind == ChoiceKind::Level);
    // Dearer each time, till the next floor.
    assert_eq!((s.coins, s.reroll_cost()), (14, Some(10)));
    assert!(s.reroll() && !s.reroll());
    s.choice = None;
    s.depth += 1;
    s.begin_floor();
    assert_eq!(s.rerolls, 0);
    // Relics are dear.
    s.choice = Some(Choice { kind: ChoiceKind::Relic, opts: vec![Opt::Relic(Relic::Glass)], more: 0 });
    assert_eq!(s.reroll_cost(), Some(18));
}

// ----------------------------------------------------------- the fourth act

#[test]
fn the_silt_has_its_own_ways() {
    // POLYP: closes in, in beats.
    let mut s = with(&[]);
    let id = wake(&mut s, Kind::Polyp, 120.0, 0.0);
    let mut steps = Vec::new();
    for _ in 0..90 {
        let was = foe(&s, id).pos;
        idle(&mut s, 1);
        steps.push(foe(&s, id).pos.dist(was));
    }
    let (lo, hi) = (steps.iter().copied().fold(9.0, f32::min), steps.iter().copied().fold(0.0, f32::max));
    assert!(hi > lo * 3.0 && foe(&s, id).pos.dist(s.player.pos) < 90.0);

    // CRAB: hit it in the shell and hardly mark it; from behind, or after
    // it snaps, it feels all of it.
    let mut s = with(&[Skill::Bolt]);
    let id = wake(&mut s, Kind::Crab, 70.0, 0.0);
    s.enemies[0].aim = v2(-1.0, 0.0);
    let evs = hold(&mut s, 0, 25);
    let guarded = hp_lost(&s, id);
    assert!(evs.iter().any(|e| matches!(e, Ev::Guard(_))) && guarded > 0.0);
    let e = foe(&s, id);
    assert!(e.guards(v2(-1.0, 0.0)) && !e.guards(v2(1.0, 0.0)));
    for _ in 0..600 {
        s.player.hp = s.player.max_hp;
        idle(&mut s, 1);
        if foe(&s, id).state == 2 {
            break;
        }
    }
    let e = foe(&s, id);
    assert!(e.state == 2 && !e.guards(v2(-1.0, 0.0)), "it snapped, and is open");

    // ANGLER: nothing touches it under the floor; it comes up to bite.
    let mut s = with(&[Skill::Nova]);
    let id = wake(&mut s, Kind::Angler, 60.0, 0.0);
    s.enemies[0].t = 3.0;
    idle(&mut s, 2);
    assert!(foe(&s, id).under && !foe(&s, id).up());
    let (mut hit_under, mut came_up) = (false, false);
    for _ in 0..60 * 8 {
        s.player.hp = s.player.max_hp;
        let (was, lost) = (foe(&s, id).under, hp_lost(&s, id));
        hold(&mut s, 0, 1);
        hit_under |= was && foe(&s, id).under && hp_lost(&s, id) > lost;
        came_up |= !foe(&s, id).under;
    }
    assert!(came_up && !hit_under && hp_lost(&s, id) > 0.0);

    // URCHIN: blows bring out the spines, not every blow.
    let mut s = with(&[Skill::Bolt]);
    wake(&mut s, Kind::Urchin, 80.0, 0.0);
    let mut volleys = 0;
    for _ in 0..240 {
        s.player.hp = s.player.max_hp;
        let n = s.eshots.len();
        hold(&mut s, 0, 1);
        volleys += (s.eshots.len() >= n + 5) as u32;
    }
    assert!((2..=4).contains(&volleys), "{volleys} volleys in four seconds");

    // SIREN: you are drawn to her while she sings.
    let mut s = with(&[]);
    wake(&mut s, Kind::Siren, 110.0, 0.0);
    let from = s.player.pos;
    let mut drawn = 0.0f32;
    for _ in 0..300 {
        s.player.hp = s.player.max_hp;
        idle(&mut s, 1);
        drawn = drawn.max(s.player.pos.x - from.x);
    }
    assert!(drawn > 40.0, "drawn {drawn}");
}

#[test]
fn the_gleaner_answers_what_you_carry_and_falls_by_thirds() {
    let mut s = facing(GLEANER);
    assert_eq!((s.depth, s.enemies[0].boss_name()), (BOTTOM, "THE GLEANER"));
    // It is always this one that waits at the bottom.
    for seed in 0..20 {
        let mut s = started(seed);
        s.depth = BOTTOM;
        s.begin_floor();
        assert_eq!(s.boss, GLEANER);
    }
    for k in SKILLS {
        s.slots = vec![Slot::new(k)];
        let moves = s.gleaner_moves();
        assert!(moves.contains(&answer(k)) && moves.contains(&Pattern::Dive) && moves.contains(&Pattern::Tide), "{k:?}: {moves:?}");
    }
    // However hard it is hit, it turns twice before it falls.
    s.slots = vec![Slot::new(Skill::Bolt)];
    add_rune(&mut s, 0, Rune::Haste, 1);
    let (mut turns, mut killed) = (0, false);
    for _ in 0..60 * 60 {
        s.player.hp = s.player.max_hp;
        s.specs[0].dmg = 1e7;
        let mut inp = Input::default();
        inp.cast[0] = true;
        inp.aim = s.enemies.iter().find(|e| e.kind == Kind::Boss).map(|e| e.pos);
        s.step(&inp);
        if s.choice.is_some() {
            s.choose(0);
        }
        for ev in s.events.drain(..) {
            match ev {
                Ev::Turn(_) => turns += 1,
                Ev::Kill { kind: Kind::Boss, .. } => killed = true,
                _ => {}
            }
        }
        if killed {
            break;
        }
    }
    assert!(killed && turns == 2, "{turns} turns");
}

#[test]
fn the_bottom_is_a_second_ending() {
    let mut s = started(11);
    s.won = true;
    s.depth = BOTTOM;
    s.begin_floor();
    let exit = find(&s, RoomKind::Boss).unwrap();
    s.enter_room(exit, None);
    clear_room(&mut s);
    take_cache(&mut s);
    s.player.pos = s.stairs().unwrap();
    idle(&mut s, 1);
    assert!(s.bottomed && s.phase == Phase::Won);
    s.descend();
    assert_eq!((s.depth, s.phase, place_name(s.depth)), (BOTTOM + 1, Phase::Open, "THE DEEP"));
    // Past it there are no more endings.
    let exit = s.rooms.iter().position(|r| r.exit).unwrap();
    s.enter_room(exit, None);
    clear_room(&mut s);
    take_cache(&mut s);
    s.player.pos = s.stairs().unwrap();
    idle(&mut s, 1);
    assert_eq!((s.depth, s.phase), (BOTTOM + 2, Phase::Open));
}

// ----------------------------------------------------------- more to stack

#[test]
fn spire_and_hound_do_what_they_say() {
    // SPIRE walks away from you, and stops at a wall.
    let mut s = with(&[Skill::Spire]);
    let far = dummy(&mut s, 120.0, 0.0);
    hold(&mut s, 0, 1);
    let at: Vec<f32> = s.blasts.iter().map(|b| b.pos.x - s.player.pos.x).collect();
    assert!(at.len() >= 5 && at.windows(2).all(|w| w[1] > w[0]), "{at:?}");
    idle(&mut s, 40);
    assert!(hp_lost(&s, far) > 0.0);
    let wide = {
        let mut s = with(&[Skill::Spire]);
        add_rune(&mut s, 0, Rune::Fork, 1);
        dummy(&mut s, 100.0, 0.0);
        hold(&mut s, 0, 1);
        s.blasts.len()
    };
    assert!(wide > at.len() * 2);
    let mut s = with(&[Skill::Spire]);
    s.player.pos = v2(TILE + 14.0, centre().y);
    dummy(&mut s, 60.0, 0.0);
    s.step(&Input { aim: Some(v2(0.0, centre().y)), cast: [true, false, false, false], ..Default::default() });
    assert!(s.blasts.iter().all(|b| b.pos.x >= TILE - 2.0), "no spikes past the wall");

    // HOUND finds them behind you and round corners, then is gone.
    let mut s = with(&[Skill::Hound]);
    let id = dummy(&mut s, -100.0, 60.0);
    hold(&mut s, 0, 1);
    assert_eq!(s.hounds.len(), 1);
    idle(&mut s, 180);
    assert!(hp_lost(&s, id) > s.specs[0].dmg * 2.0);
    idle(&mut s, 400);
    assert!(s.hounds.is_empty());
    add_rune(&mut s, 0, Rune::Fork, 30);
    hold(&mut s, 0, 1);
    assert!(s.hounds.len() <= 8, "a pack, not a plague");
}

#[test]
fn the_new_relics_bend_the_build() {
    let own = |k: &[Skill], r: Relic| {
        let mut s = with(k);
        s.relics[r as usize] = true;
        s
    };
    // HOURGLASS: a blow buys a breath, but not every blow.
    let mut s = own(&[], Relic::Hourglass);
    strike(&mut s, 5.0);
    assert!(s.still_t > 0.5);
    s.still_t = 0.0;
    strike(&mut s, 5.0);
    assert_eq!(s.still_t, 0.0);

    // WHETSTONE: each fight won is an edge.
    let mut s = fighting(5);
    s.relics[Relic::Whetstone as usize] = true;
    clear_room(&mut s);
    assert_eq!(s.honed, 1);
    let dealt = |honed: u32| {
        let mut s = with(&[Skill::Lance]);
        s.honed = honed;
        let id = dummy(&mut s, 50.0, 0.0);
        hold(&mut s, 0, 30);
        hp_lost(&s, id)
    };
    assert!((dealt(10) / dealt(0) - 1.2).abs() < 0.01);

    // LEDGER: interest, with a limit.
    for (coins, after) in [(40, 50), (1000, 1040)] {
        let mut s = own(&[Skill::Bolt], Relic::Ledger);
        (s.coins, s.depth) = (coins, 3);
        s.begin_floor();
        assert_eq!(s.coins, after);
    }

    // REFLEX: the ability throws the first skill as well.
    let mut s = own(&[Skill::Bolt], Relic::Reflex);
    dummy(&mut s, 60.0, 0.0);
    s.step(&Input { ability: true, mx: 1.0, ..Default::default() });
    assert!(!s.shots.is_empty());

    // ORACLE: one more card.
    let mut s = room_of(RoomKind::Vault);
    s.relics[Relic::Oracle as usize] = true;
    s.player.pos = centre();
    idle(&mut s, 1);
    assert_eq!(s.choice.as_ref().unwrap().opts.len(), 4);
}

#[test]
fn a_scribe_starts_with_a_word_and_the_pledged_with_oaths() {
    for k in SKILLS {
        for seed in 0..20 {
            let s = Sim::start(seed, Setup { class: Class::Scribe, weapon: k, ..Setup::default() });
            assert_eq!(s.player.max_hp, 80.0);
            assert!(WORDS.iter().any(|&w| s.word(0, w) > 0), "{k:?} has no word");
            assert!(s.slots[0].rune(Rune::Link) == 0, "a link to nothing");
        }
    }
    let mut seen = [0; NOATHS];
    for seed in 0..60 {
        let s = Sim::start(seed, Setup { class: Class::Pledged, ..Setup::default() });
        assert_eq!(s.oaths.iter().filter(|&&o| o).count(), 2);
        for o in OATHS {
            seen[o as usize] += s.sworn(o) as u32;
        }
        assert_eq!(s.player.hp, s.player.max_hp);
        assert_eq!(s.player.max_hp, if s.sworn(Oath::Stone) { 180.0 } else { 100.0 });
    }
    assert!(seen.iter().all(|&n| n > 0), "{seen:?}");
}

#[test]
fn everything_has_a_name_and_a_line_to_say() {
    let mut names: Vec<&str> = Vec::new();
    let mut say = |sort: &str, n: usize, all: Vec<(&'static str, &'static str)>| {
        assert_eq!(all.len(), n, "{sort}");
        let from = names.len();
        for (name, desc) in all {
            assert!(!name.is_empty() && desc.len() > 5 && desc.len() < 90, "{sort} {name}: {desc:?}");
            assert!(!names[from..].contains(&name), "two {sort}s called {name}");
            names.push(name);
        }
    };
    say("skill", 14, SKILLS.map(|x| (x.name(), x.desc())).to_vec());
    say("word", 12, WORDS.map(|x| (x.name(), x.desc())).to_vec());
    say("relic", 16, RELICS.map(|x| (x.name(), x.desc())).to_vec());
    say("class", 6, CLASSES.map(|x| (x.name(), x.desc())).to_vec());
    say("mark", 8, MARKS.map(|x| (x.name(), x.desc())).to_vec());
    say("oath", 6, OATHS.map(|x| (x.name(), x.desc())).to_vec());
    say("vow", 3, VOWS.map(|x| (x.name(), x.desc())).to_vec());
    say("foe", NKINDS, KINDS.map(|x| (x.name(), x.desc())).to_vec());
}
