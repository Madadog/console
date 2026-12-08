use crate::sim::*;

fn started(seed: u32) -> Sim {
    let mut s = Sim::new(seed);
    s.choose(0);
    s
}

/// A sim holding exactly these skills, in an empty first room.
fn with(skills: &[Skill]) -> Sim {
    let mut s = started(7);
    s.slots = skills.iter().map(|&k| Slot::new(k)).collect();
    s.specs = s.slots.iter().map(|x| spec(x, &s.boons)).collect();
    s.tiles = [0; RW * RH];
    for y in 0..RH {
        for x in 0..RW {
            if x == 0 || y == 0 || x == RW - 1 || y == RH - 1 {
                s.tiles[y * RW + x] = 1;
            }
        }
    }
    s.player.pos = centre();
    s
}

fn add_rune(s: &mut Sim, slot: usize, r: Rune, n: u8) {
    s.slots[slot].runes[r as usize] += n;
    s.specs = s.slots.iter().map(|x| spec(x, &s.boons)).collect();
}

/// Put a sturdy, awake dummy at an offset from the player; returns its id.
fn dummy(s: &mut Sim, dx: f32, dy: f32) -> u32 {
    // Waves would get in the way: run the sim once so the first is out,
    // then swap everything for the dummy.
    let id = 9000 + s.enemies.len() as u32;
    let mut e = template(s);
    e.id = id;
    e.pos = v2(s.player.pos.x + dx, s.player.pos.y + dy);
    s.enemies.push(e);
    id
}

fn template(s: &mut Sim) -> Enemy {
    if s.enemies.is_empty() {
        for _ in 0..3 {
            s.step(&Input::default());
        }
    }
    let mut e = s.enemies[0];
    if s.enemies.iter().all(|e| e.id < 9000) {
        s.enemies.clear();
    }
    e.kind = Kind::Brute;
    e.hp = 100_000.0;
    e.max_hp = 100_000.0;
    e.spawn = 0.0;
    e.elite = false;
    e.state = 5; // a brute's idle-after-slam state: it stands still
    e.t = 1e9;
    e
}

fn hp_lost(s: &Sim, id: u32) -> f32 {
    s.enemies.iter().find(|e| e.id == id).map_or(100_000.0, |e| e.max_hp - e.hp)
}

fn hold(s: &mut Sim, slot: usize, frames: u32) -> Vec<Ev> {
    let mut inp = Input::default();
    inp.cast[slot] = true;
    let mut evs = Vec::new();
    for _ in 0..frames {
        s.step(&inp);
        evs.append(&mut s.events);
        assert!(s.choice.is_none(), "unexpected choice");
    }
    evs
}

#[test]
fn rooms_are_open_and_keep_their_lanes_clear() {
    for seed in 1..300 {
        for depth in [1, 3, 5, 9, 10, 14, 15, 22] {
            let t = gen_room(&mut Rng::new(seed), depth);
            let open = |p: V2| t[(p.y / TILE) as usize * RW + (p.x / TILE) as usize] == 0;
            assert!(open(spawn_point()) && open(centre()) && open(gate_point()));
            // Flood from the entrance: every floor tile is reached.
            let mut seen = [false; RW * RH];
            let start = (spawn_point().y / TILE) as usize * RW + (spawn_point().x / TILE) as usize;
            let mut stack = vec![start];
            seen[start] = true;
            while let Some(i) = stack.pop() {
                for j in [i + 1, i - 1, i + RW, i - RW] {
                    if t[j] == 0 && !seen[j] {
                        seen[j] = true;
                        stack.push(j);
                    }
                }
            }
            assert!((0..RW * RH).all(|i| t[i] != 0 || seen[i]), "seed {seed} depth {depth}: sealed pocket");
            // No gap one tile wide: every floor tile sits in some open 2x2.
            for y in 1..RH - 1 {
                for x in 1..RW - 1 {
                    if t[y * RW + x] != 0 {
                        continue;
                    }
                    let free = |x: usize, y: usize| t[y * RW + x] == 0;
                    let roomy = [(0, 0), (1, 0), (0, 1), (1, 1)].iter().any(|&(ox, oy)| {
                        let (x0, y0) = (x - ox, y - oy);
                        free(x0, y0) && free(x0 + 1, y0) && free(x0, y0 + 1) && free(x0 + 1, y0 + 1)
                    });
                    assert!(roomy, "seed {seed} depth {depth}: tight spot at {x},{y}");
                }
            }
            // Mirrored left to right.
            for y in 0..RH {
                for x in 0..RW {
                    assert_eq!(t[y * RW + x], t[y * RW + RW - 1 - x]);
                }
            }
        }
    }
}

#[test]
fn every_rune_changes_every_skill_it_fits() {
    let boons = [0; NBOONS];
    for skill in SKILLS {
        let base = spec(&Slot::new(skill), &boons);
        let mut fitting = 0;
        for r in RUNES {
            let mut slot = Slot::new(skill);
            slot.runes[r as usize] = 1;
            let with = spec(&slot, &boons);
            assert_ne!(base, with, "{r:?} does nothing to the numbers of {skill:?}");
            assert!(!r.name().is_empty() && !r.desc().is_empty() && !r.note(skill).is_empty());
            fitting += r.fits(skill) as u32;
        }
        assert!(fitting >= 11, "{skill:?} takes only {fitting} runes");
    }
    // Stacking keeps paying.
    let mut slot = Slot::new(Skill::Bolt);
    slot.runes[Rune::Brutal as usize] = 3;
    slot.rank = 3;
    let s = spec(&slot, &boons);
    assert!((s.dmg - 9.0 * 1.5 * 1.4f32.powi(3)).abs() < 0.01);
    slot.runes[Rune::Haste as usize] = 40;
    assert!(spec(&slot, &boons).cd >= 0.1, "cooldowns have a floor");
}

#[test]
fn every_skill_hurts_a_foe_in_reach() {
    for skill in SKILLS {
        let mut s = with(&[skill]);
        let id = dummy(&mut s, 0.0, if skill == Skill::Mine { -14.0 } else { -24.0 });
        let evs = hold(&mut s, 0, 150);
        assert!(hp_lost(&s, id) > 0.0, "{skill:?} never hurt the dummy");
        assert!(evs.iter().any(|e| matches!(e, Ev::Cast(k, _) if *k == skill)));
        assert!(evs.iter().any(|e| matches!(e, Ev::Hit { .. })));
    }
}

#[test]
fn fork_makes_more_of_each_skill() {
    // Bolts: 1, then 3, then 5.
    for (n, want) in [(0, 1), (1, 3), (2, 5)] {
        let mut s = with(&[Skill::Bolt]);
        add_rune(&mut s, 0, Rune::Fork, n);
        hold(&mut s, 0, 1);
        assert_eq!(s.shots.len(), want);
    }
    let mut s = with(&[Skill::Orbit]);
    add_rune(&mut s, 0, Rune::Fork, 1);
    hold(&mut s, 0, 1);
    assert_eq!(s.orbs.len(), 5);
    let mut s = with(&[Skill::Mine]);
    add_rune(&mut s, 0, Rune::Fork, 2);
    hold(&mut s, 0, 1);
    assert_eq!(s.mines.len(), 3);
    let mut s = with(&[Skill::Meteor]);
    add_rune(&mut s, 0, Rune::Fork, 2);
    hold(&mut s, 0, 1);
    assert_eq!(s.blasts.len(), 3);
    let mut s = with(&[Skill::Lance]);
    add_rune(&mut s, 0, Rune::Fork, 1);
    let evs = hold(&mut s, 0, 1);
    assert_eq!(evs.iter().filter(|e| matches!(e, Ev::Beam { .. })).count(), 3);
    // Chain: a second arc finds the second foe.
    let mut s = with(&[Skill::Chain]);
    add_rune(&mut s, 0, Rune::Fork, 1);
    let (a, b) = (dummy(&mut s, -30.0, -40.0), dummy(&mut s, 30.0, -40.0));
    hold(&mut s, 0, 1);
    assert!(hp_lost(&s, a) > 0.0 && hp_lost(&s, b) > 0.0);
}

#[test]
fn echo_casts_again_and_link_casts_the_next_skill() {
    let mut s = with(&[Skill::Lance]);
    add_rune(&mut s, 0, Rune::Echo, 2);
    let mut inp = Input::default();
    inp.cast[0] = true;
    s.step(&inp);
    let mut casts = s.events.iter().filter(|e| matches!(e, Ev::Cast(..))).count();
    s.events.clear();
    for _ in 0..40 {
        s.step(&Input::default());
    }
    casts += s.events.iter().filter(|e| matches!(e, Ev::Cast(..))).count();
    assert_eq!(casts, 3, "one cast and two echoes");

    // Bolt -> Nova: the nova goes off where the bolt lands, not at the player.
    let mut s = with(&[Skill::Bolt, Skill::Nova]);
    add_rune(&mut s, 0, Rune::Link, 1);
    let id = dummy(&mut s, 0.0, -90.0);
    let far = s.enemies[0].pos;
    let evs = hold(&mut s, 0, 60);
    let novas: Vec<_> = evs
        .iter()
        .filter_map(|e| match e {
            Ev::Blast { pos, skill: Some(Skill::Nova), .. } => Some(*pos),
            _ => None,
        })
        .collect();
    assert!(!novas.is_empty(), "the link never fired");
    assert!(novas.iter().all(|p| p.dist(far) < 20.0));
    assert!(s.slots[1].cd == 0.0, "a linked cast costs no cooldown");
    assert!(hp_lost(&s, id) > 0.0);

    // A ring of links ends: three skills each linked to the next, no runaway.
    let mut s = with(&[Skill::Bolt, Skill::Nova, Skill::Chain]);
    for i in 0..3 {
        add_rune(&mut s, i, Rune::Link, 3);
    }
    for k in 0..8 {
        dummy(&mut s, -40.0 + 10.0 * k as f32, -50.0);
    }
    let evs = hold(&mut s, 0, 120);
    let casts = evs.iter().filter(|e| matches!(e, Ev::Cast(..))).count();
    assert!(casts > 10 && casts < 400, "{casts} casts in two seconds");
}

#[test]
fn status_runes_mark_the_foe() {
    let mut s = with(&[Skill::Bolt]);
    add_rune(&mut s, 0, Rune::Ember, 1);
    add_rune(&mut s, 0, Rune::Frost, 1);
    add_rune(&mut s, 0, Rune::Volt, 2);
    let id = dummy(&mut s, 0.0, -30.0);
    hold(&mut s, 0, 30);
    let e = s.enemies.iter().find(|e| e.id == id).unwrap();
    assert!(e.burn > 0.0 && e.burn_t > 0.0 && e.chill_t > 0.0 && (e.shock - 0.4).abs() < 1e-5);
    // Burning keeps hurting after the bolts stop.
    let before = hp_lost(&s, id);
    for _ in 0..60 {
        s.step(&Input::default());
    }
    assert!(hp_lost(&s, id) > before);
}

#[test]
fn pierce_seek_and_split_reshape_bolts() {
    // Three foes in a row: a plain bolt stops at the first.
    let line = |pierce: u8| {
        let mut s = with(&[Skill::Bolt]);
        add_rune(&mut s, 0, Rune::Pierce, pierce);
        let ids: Vec<u32> = (0..3).map(|k| dummy(&mut s, 0.0, -30.0 - 20.0 * k as f32)).collect();
        hold(&mut s, 0, 1);
        for _ in 0..50 {
            s.step(&Input::default());
        }
        ids.iter().filter(|&&id| hp_lost(&s, id) > 0.0).count()
    };
    assert_eq!(line(0), 1);
    assert_eq!(line(1), 3);

    // Aimed away from the only foe, a seeking bolt still finds it.
    let aimed_away = |seek: u8| {
        let mut s = with(&[Skill::Bolt]);
        add_rune(&mut s, 0, Rune::Seek, seek);
        let id = dummy(&mut s, 60.0, -40.0);
        let mut inp = Input { aim: Some(v2(s.player.pos.x, s.player.pos.y - 100.0)), ..Default::default() };
        inp.cast[0] = true;
        s.step(&inp);
        for _ in 0..60 {
            s.step(&Input::default());
        }
        hp_lost(&s, id) > 0.0
    };
    assert!(!aimed_away(0));
    assert!(aimed_away(2));

    let mut s = with(&[Skill::Bolt]);
    add_rune(&mut s, 0, Rune::Split, 1);
    dummy(&mut s, 0.0, -30.0);
    hold(&mut s, 0, 1);
    let mut shards = 0;
    for _ in 0..20 {
        s.step(&Input::default());
        shards = shards.max(s.shots.iter().filter(|x| x.shard).count());
    }
    assert_eq!(shards, 3);
}

#[test]
fn dodging_and_rushing_pass_through_harm() {
    let mut s = with(&[Skill::Rush]);
    let start = s.player.pos;
    let mut inp = Input { my: -1.0, dodge: true, ..Default::default() };
    s.step(&inp);
    assert!(s.player.inv > 0.0 && s.player.dodge_cd > 0.0);
    inp.dodge = false;
    for _ in 0..12 {
        s.step(&inp);
    }
    assert!(start.y - s.player.pos.y > 45.0, "a dodge covers ground");
    // Walls stop a rush.
    let mut s = with(&[Skill::Rush]);
    s.player.pos = v2(centre().x, 2.0 * TILE);
    let mut inp = Input { my: -1.0, ..Default::default() };
    inp.cast[0] = true;
    for _ in 0..30 {
        s.step(&inp);
        assert!(!s.blocked(s.player.pos, 4.9));
    }
}

#[test]
fn choices_build_the_run() {
    let mut s = Sim::new(3);
    let ch = s.choice.clone().unwrap();
    assert_eq!(ch.kind, ChoiceKind::Start);
    assert_eq!(ch.opts.len(), 3);
    let before = s.stats.time;
    s.step(&Input::default());
    assert_eq!(s.stats.time, before, "the world waits on a choice");
    s.choose(1);
    assert_eq!(s.slots.len(), 1);
    assert!(s.choice.is_none());

    // Clear the room by hand: the cache opens a choice with a second skill in it.
    for _ in 0..5 {
        s.step(&Input::default());
    }
    assert!(!s.enemies.is_empty(), "a wave arrives");
    let mut guard = 0;
    while s.phase == Phase::Fight {
        for e in s.enemies.iter_mut() {
            e.hp = 0.0;
        }
        s.step(&Input::default());
        if s.choice.is_some() {
            s.choose(0);
        }
        guard += 1;
        assert!(guard < 5000);
    }
    assert_eq!(s.phase, Phase::Cleared);
    s.player.pos = centre();
    s.step(&Input::default());
    let ch = s.choice.clone().expect("the cache opens");
    assert_eq!(ch.kind, ChoiceKind::Cache);
    assert!(ch.opts.iter().any(|o| matches!(o, Opt::Skill(_))));
    for (i, a) in ch.opts.iter().enumerate() {
        assert!(ch.opts.iter().skip(i + 1).all(|b| a != b), "offers differ");
    }
    s.choose(0);
    assert_eq!(s.phase, Phase::Gate);
    s.player.pos = gate_point();
    s.step(&Input::default());
    assert_eq!((s.depth, s.phase), (2, Phase::Fight));
    assert_eq!(s.player.pos, spawn_point());
}

#[test]
fn phoenix_rises_once() {
    let mut s = with(&[Skill::Bolt]);
    s.boons[Boon::Phoenix as usize] = 1;
    let mut died = false;
    let mut rose = false;
    for _ in 0..20_000 {
        if s.enemies.len() < 4 {
            let mut e = template(&mut s);
            e.kind = Kind::Grub;
            e.state = 0;
            e.pos = s.player.pos;
            e.id = 9500 + s.enemies.len() as u32;
            s.enemies.push(e);
        }
        s.step(&Input::default());
        if s.choice.is_some() {
            s.choose(0);
        }
        rose |= s.events.iter().any(|e| matches!(e, Ev::Revive));
        s.events.clear();
        if s.phase == Phase::Dead {
            died = true;
            break;
        }
    }
    assert!(rose && died);
}

// ----------------------------------------------------------------- the bot

use crate::bot::input as bot_input;

struct Run {
    depth: u32,
    won: bool,
    time: f32,
    runes: u32,
    level: u32,
}

fn bot_run(seed: u32, max_frames: u32) -> Run {
    let mut s = Sim::new(seed);
    let mut pick = Rng::new(seed ^ 0xABCD);
    let mut peak = [0usize; 6];
    for _ in 0..max_frames {
        if let Some(ch) = &s.choice {
            let n = ch.opts.len() as i32;
            s.choose(pick.range(0, n) as usize);
            continue;
        }
        if matches!(s.phase, Phase::Dead | Phase::Won) {
            break;
        }
        let inp = bot_input(&s);
        s.step(&inp);
        s.events.clear();
        for (k, n) in [s.shots.len(), s.blasts.len(), s.enemies.len(), s.eshots.len(), s.orbs.len(), s.mines.len()]
            .into_iter()
            .enumerate()
        {
            peak[k] = peak[k].max(n);
        }
        let p = s.player.pos;
        assert!(p.x.is_finite() && p.y.is_finite() && !s.blocked(p, 4.9), "player out of the room");
        assert!(s.enemies.iter().all(|e| e.pos.x.is_finite() && e.hp.is_finite()));
    }
    assert!(peak[0] <= 360 && peak[1] <= 160 && peak[2] <= 80 && peak[3] <= 300, "{peak:?}");
    Run {
        depth: s.depth,
        won: s.won,
        time: s.stats.time,
        runes: s.slots.iter().map(|x| x.rune_total()).sum(),
        level: s.player.level,
    }
}

#[test]
fn a_bot_gets_somewhere_and_the_run_is_repeatable() {
    let runs: Vec<Run> = (1..=40).map(|seed| bot_run(seed, 60 * 60 * 25)).collect();
    let mut depths: Vec<u32> = runs.iter().map(|r| r.depth).collect();
    depths.sort();
    let wins = runs.iter().filter(|r| r.won).count();
    println!("depths {depths:?}, wins {wins}");
    for r in &runs {
        println!("depth {:2} won {} time {:4.0}s runes {} level {}", r.depth, r.won, r.time, r.runes, r.level);
    }
    // A bot that picks at random and can't aim still clears the first act
    // more often than not, and doesn't simply walk the whole game.
    assert!(depths[depths.len() / 2] >= 5, "median depth {}", depths[depths.len() / 2]);
    assert!(wins < runs.len(), "the game shouldn't play itself");
    let (a, b) = (bot_run(5, 20_000), bot_run(5, 20_000));
    assert_eq!((a.depth, a.time, a.runes, a.level), (b.depth, b.time, b.runes, b.level));
}

#[test]
fn an_absurd_build_stays_in_bounds() {
    let mut s = with(&[Skill::Bolt, Skill::Meteor, Skill::Mine, Skill::Chain]);
    for i in 0..4 {
        for r in RUNES {
            if r.fits(s.slots[i].skill) {
                add_rune(&mut s, i, r, 6);
            }
        }
    }
    for k in 0..30 {
        dummy(&mut s, -150.0 + 10.0 * k as f32, -60.0);
    }
    let inp = Input { cast: [true; MAX_SLOTS], ..Default::default() };
    for _ in 0..600 {
        s.step(&inp);
        assert!(s.events.len() < 20_000);
        s.events.clear();
        assert!(s.shots.len() <= 360 && s.blasts.len() <= 160 && s.mines.len() <= 41 && s.orbs.len() <= 48);
    }
    assert!(s.stats.damage.is_finite() && s.stats.damage > 1000.0);
}

#[test]
fn elites_drop_a_rune_and_nothing_is_left_behind() {
    let mut s = with(&[Skill::Nova, Skill::Bolt]);
    let id = dummy(&mut s, 0.0, -20.0);
    let e = s.enemies.iter_mut().find(|e| e.id == id).unwrap();
    e.elite = true;
    e.hp = 1.0;
    let mut got = None;
    // Half of elites carry a shard: keep feeding them in until one does.
    for f in 0..2000 {
        if f % 100 == 99 && got.is_none() {
            let id = dummy(&mut s, 0.0, -20.0);
            let e = s.enemies.iter_mut().find(|e| e.id == id).unwrap();
            e.elite = true;
            e.hp = 1.0;
        }
        let mut inp = Input::default();
        inp.cast[0] = true;
        s.step(&inp);
        if s.choice.is_some() {
            s.choose(0);
        }
        for ev in s.events.drain(..) {
            if let Ev::Rune(slot, r) = ev {
                got = Some((slot, r));
            }
        }
    }
    let (slot, r) = got.expect("the elite's shard reached the player");
    assert!(s.slots[slot].rune(r) >= 1);
    assert!(r.fits(s.slots[slot].skill));
    assert_eq!(s.specs[slot], spec(&s.slots[slot], &s.boons), "the spec follows the new rune");
}
