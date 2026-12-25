use crate::sim::*;

/// A run with a bolt in hand, stood in its first room.
fn started(seed: u32) -> Sim {
    Sim::new(seed)
}

/// The index of the first room of this kind on the floor.
fn find(s: &Sim, kind: RoomKind) -> Option<usize> {
    s.rooms.iter().position(|r| r.kind == kind)
}

/// A run stood in the first fight of its first floor.
fn fighting(seed: u32) -> Sim {
    let mut s = started(seed);
    let i = s.rooms[0].doors.iter().flatten().map(|&i| i as usize).find(|&i| s.rooms[i].kind == RoomKind::Fight).unwrap();
    let d = s.rooms[0].doors.iter().position(|&x| x == Some(i as u8)).unwrap();
    s.enter_room(i, Some(d));
    s
}

/// A sim holding exactly these skills, in an empty first room.
fn with(skills: &[Skill]) -> Sim {
    let mut s = started(7);
    s.slots = skills.iter().map(|&k| Slot::new(k)).collect();
    s.specs = s.slots.iter().map(|x| spec(x, &s.boons, &s.relics, s.class)).collect();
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
    s.specs = s.slots.iter().map(|x| spec(x, &s.boons, &s.relics, s.class)).collect();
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
    let at = s.player.pos;
    let mut e = s.make_enemy(Kind::Brute, at, false);
    e.hp = 100_000.0;
    e.max_hp = 100_000.0;
    e.spawn = 0.0;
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
        for depth in [RoomKind::Start, RoomKind::Fight, RoomKind::Hunt, RoomKind::Shop, RoomKind::Vault, RoomKind::Mini, RoomKind::Boss] {
            let t = gen_room(&mut Rng::new(seed), depth);
            let open = |p: V2| t[(p.y / TILE) as usize * RW + (p.x / TILE) as usize] == 0;
            assert!(open(centre()) && open(stairs_point()) && (0..4).all(|d| open(door_inside(d))));
            // The way in from every door is two tiles wide and clear.
            for (d, &(dx, dy)) in DOOR_DIRS.iter().enumerate() {
                for i in door_tiles(d) {
                    for k in 1..4 {
                        let (x, y) = ((i % RW) as i32 - dx as i32 * k, (i / RW) as i32 - dy as i32 * k);
                        assert_eq!(t[y as usize * RW + x as usize], 0, "seed {seed} {depth:?}: door {d} is blocked");
                    }
                }
            }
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
            assert!((0..RW * RH).all(|i| t[i] != 0 || seen[i]), "seed {seed} {depth:?}: sealed pocket");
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
                    assert!(roomy, "seed {seed} {depth:?}: tight spot at {x},{y}");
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
        let base = spec(&Slot::new(skill), &boons, &[false; NRELICS], Class::Wanderer);
        let mut fitting = 0;
        for r in RUNES {
            let mut slot = Slot::new(skill);
            slot.runes[r as usize] = 1;
            let with = spec(&slot, &boons, &[false; NRELICS], Class::Wanderer);
            assert_ne!(base, with, "{r:?} does nothing to the numbers of {skill:?}");
            assert!(!r.name().is_empty() && !r.desc().is_empty() && !r.note(skill).is_empty());
            fitting += r.fits(skill) as u32;
        }
        assert!(fitting >= 15, "{skill:?} takes only {fitting} runes");
    }
    // Stacking keeps paying.
    let mut slot = Slot::new(Skill::Bolt);
    slot.runes[Rune::Brutal as usize] = 3;
    slot.rank = 3;
    let s = spec(&slot, &boons, &[false; NRELICS], Class::Wanderer);
    assert!((s.dmg - 9.0 * 1.5 * 1.4f32.powi(3)).abs() < 0.01);
    slot.runes[Rune::Haste as usize] = 40;
    assert!(spec(&slot, &boons, &[false; NRELICS], Class::Wanderer).cd >= 0.1, "cooldowns have a floor");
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
    // Not fire and frost on one skill: that is steam, and puts both out.
    for (runes, cold) in [([Rune::Frost, Rune::Volt], true), ([Rune::Ember, Rune::Volt], false)] {
        let mut s = with(&[Skill::Bolt]);
        add_rune(&mut s, 0, runes[0], 1);
        add_rune(&mut s, 0, runes[1], 2);
        let id = dummy(&mut s, 0.0, -30.0);
        hold(&mut s, 0, 30);
        let e = foe(&s, id);
        assert_eq!((e.burn > 0.0 && e.burn_t > 0.0, e.chill_t > 0.0), (!cold, cold));
        assert!((e.shock - 0.4).abs() < 1e-5);
    }
    let mut s = with(&[Skill::Bolt]);
    add_rune(&mut s, 0, Rune::Ember, 1);
    let id = dummy(&mut s, 0.0, -30.0);
    hold(&mut s, 0, 30);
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
    let mut inp = Input { my: -1.0, ability: true, ..Default::default() };
    s.step(&inp);
    assert!(s.player.inv > 0.0 && s.player.ability_cd > 0.0);
    inp.ability = false;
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
        assert!(!s.hits(s.player.pos, 4.9));
    }
}

/// An empty room, with this ability, the flow field caught up with it.
fn with_ability(a: Ability) -> Sim {
    let mut s = with(&[Skill::Bolt]);
    s.ability = a;
    for _ in 0..8 {
        s.step(&Input::default());
    }
    s
}

fn grub_at(s: &mut Sim, dx: f32, dy: f32) -> u32 {
    let at = s.player.pos + v2(dx, dy);
    let mut e = s.make_enemy(Kind::Grub, at, false);
    e.spawn = 0.0;
    e.hp = 1e6;
    e.max_hp = 1e6;
    let id = e.id;
    s.enemies.push(e);
    id
}

fn foe(s: &Sim, id: u32) -> Enemy {
    *s.enemies.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn every_ability_does_what_it_says() {
    let used = |s: &Sim| s.events.iter().any(|e| matches!(e, Ev::Ability(..)));

    // A blink is there at once, as far as it goes, and over a pillar.
    let mut s = with_ability(Ability::Blink);
    let from = s.player.pos;
    let (tx, ty) = ((from.x / TILE) as usize, (from.y / TILE) as usize);
    for x in tx - 1..=tx + 1 {
        s.tiles[(ty - 2) * RW + x] = 1;
    }
    for _ in 0..8 {
        s.step(&Input::default());
    }
    s.step(&Input { my: -1.0, ability: true, ..Default::default() });
    assert!(used(&s) && s.player.inv > 0.0 && s.player.ability_cd > 0.0);
    let moved = from.y - s.player.pos.y;
    assert!(moved > BLINK_RANGE - 4.0 && moved <= BLINK_RANGE + 2.0, "blinked {moved}");
    assert!(!s.blocked(s.player.pos, PLAYER_R));
    // Against the room's edge it stops short, inside.
    let mut s = with_ability(Ability::Blink);
    s.player.pos.y = 2.0 * TILE;
    s.step(&Input { my: -1.0, ability: true, ..Default::default() });
    assert!(used(&s) && !s.blocked(s.player.pos, PLAYER_R) && s.player.pos.y <= 2.0 * TILE);

    // A ward turns a shot back into the foe that sent it, and slows you.
    let mut s = with_ability(Ability::Ward);
    let id = dummy(&mut s, 0.0, -100.0);
    let p = s.player.pos;
    s.eshots.push(EShot { pos: p + v2(0.0, -40.0), vel: v2(0.0, 90.0), r: 3.0, dmg: 10.0, life: 6.0 });
    let walk = s.walk_speed();
    s.step(&Input { ability: true, ..Default::default() });
    assert!(used(&s) && s.player.ward_t > 0.0);
    assert!((s.walk_speed() - walk * WARD_SLOW).abs() < 0.01);
    let mut turned = false;
    for _ in 0..90 {
        s.events.clear();
        s.step(&Input::default());
        turned |= s.events.iter().any(|e| matches!(e, Ev::Reflect(_)));
    }
    assert!(turned && s.eshots.is_empty());
    assert_eq!(s.player.hp, s.player.max_hp);
    assert!(hp_lost(&s, id) >= 30.0, "the shot came back for {}", hp_lost(&s, id));

    // A shove throws back the foes near you and breaks their shots, but not
    // the ones further off.
    let mut s = with_ability(Ability::Shove);
    let near = grub_at(&mut s, 20.0, 0.0);
    let far = grub_at(&mut s, -160.0, 0.0);
    let p = s.player.pos;
    s.eshots.push(EShot { pos: p + v2(0.0, -40.0), vel: v2(0.0, 60.0), r: 3.0, dmg: 10.0, life: 6.0 });
    s.eshots.push(EShot { pos: p + v2(150.0, 0.0), vel: v2(-10.0, 0.0), r: 3.0, dmg: 10.0, life: 6.0 });
    let far_at = foe(&s, far).pos;
    s.step(&Input { ability: true, ..Default::default() });
    for _ in 0..20 {
        s.step(&Input::default());
    }
    assert!(foe(&s, near).pos.dist(p) > 50.0, "thrown to {}", foe(&s, near).pos.dist(p));
    assert!(foe(&s, far).pos.dist(p) < far_at.dist(p), "the far one keeps coming");
    assert_eq!(s.eshots.len(), 1);
    assert_eq!(s.player.hp, s.player.max_hp);

    // A sprint covers more ground for a while.
    let run = |sprint: bool| {
        let mut s = with_ability(Ability::Sprint);
        let from = s.player.pos;
        for k in 0..60 {
            s.step(&Input { mx: 1.0, ability: sprint && k == 0, ..Default::default() });
        }
        s.player.pos.dist(from)
    };
    let ratio = run(true) / run(false);
    assert!((ratio - SPRINT_SPEED).abs() < 0.05, "{ratio}");

    // While the room is still, nothing in it moves or counts down, and then
    // it all goes on.
    let mut s = with_ability(Ability::Still);
    let grub = grub_at(&mut s, 60.0, 0.0);
    let brute = dummy(&mut s, -20.0, 0.0);
    let i = s.enemies.iter().position(|e| e.id == brute).unwrap();
    (s.enemies[i].state, s.enemies[i].t) = (0, 0.0);
    let p = s.player.pos;
    s.eshots.push(EShot { pos: p + v2(0.0, -60.0), vel: v2(0.0, 60.0), r: 3.0, dmg: 10.0, life: 6.0 });
    s.step(&Input::default());
    assert_eq!(s.blasts.iter().filter(|b| b.hostile).count(), 1, "the brute winds up");
    s.step(&Input { ability: true, ..Default::default() });
    assert!(used(&s) && s.still_t > 0.0);
    let then = (foe(&s, grub).pos, s.eshots[0].pos, s.blasts[0].delay);
    for _ in 0..80 {
        s.step(&Input::default());
        assert_eq!((foe(&s, grub).pos, s.eshots[0].pos, s.blasts[0].delay), then);
    }
    for _ in 0..20 {
        s.step(&Input::default());
    }
    assert!(foe(&s, grub).pos != then.0 && s.blasts.first().is_none_or(|b| b.delay < then.2));
}

#[test]
fn the_knobs_turn() {
    let tuned = |k: Knob, v: f32, seed: u32| {
        let mut t = Tune::default();
        t.0[k as usize] = v;
        Sim::start(seed, Setup { tune: t, ..Setup::default() })
    };
    for k in KNOBS {
        assert!(k.steps().contains(&1.0), "{k:?} can be left as tuned");
        let lo = tuned(k, k.steps()[0], 1).tune;
        let hi = tuned(k, *k.steps().last().unwrap(), 1).tune;
        assert!(lo.easier() == k.harder_up() && hi.easier() != k.harder_up(), "{k:?}");
    }
    assert!(!Tune::default().easier());
    assert_eq!(tuned(Knob::Health, 2.0, 1).player.max_hp, 200.0);

    // The same shot hurts twice as much, and flies twice as fast.
    let hurt = |v: f32| {
        let mut s = tuned(Knob::FoeDamage, v, 1);
        let p = s.player.pos;
        s.eshots.push(EShot { pos: p + v2(0.0, -20.0), vel: v2(0.0, 60.0), r: 3.0, dmg: 10.0, life: 6.0 });
        for _ in 0..60 {
            s.step(&Input::default());
        }
        s.player.max_hp - s.player.hp
    };
    assert!(hurt(1.0) > 0.0 && (hurt(2.0) - 2.0 * hurt(1.0)).abs() < 0.01);
    let shot = |v: f32| {
        let mut s = tuned(Knob::ShotSpeed, v, 1);
        s.tiles = with(&[]).tiles;
        let at = s.player.pos + v2(100.0, 0.0);
        let mut e = s.make_enemy(Kind::Spitter, at, false);
        (e.spawn, e.t) = (0.0, 0.0);
        s.enemies.push(e);
        s.step(&Input::default());
        s.eshots[0].vel.len()
    };
    assert!((shot(2.0) / shot(1.0) - 2.0).abs() < 0.01);

    // Foes are tougher, quicker, more of them and more of them elite.
    let wave = |k: Knob, v: f32| {
        let (mut n, mut elites, mut hp, mut speed) = (0, 0, 0.0f32, 0.0f32);
        for seed in 1..=10 {
            let mut s = tuned(k, v, seed);
            s.depth = 6;
            s.begin_floor();
            // A plain fight: not the way down, which an elite always leads.
            (s.rooms[1].kind, s.rooms[1].exit, s.rooms[1].cleared) = (RoomKind::Fight, false, false);
            s.enter_room(1, None);
            for _ in 0..5 {
                s.step(&Input::default());
            }
            n += s.enemies.len();
            elites += s.enemies.iter().filter(|e| e.elite).count();
            for e in &s.enemies {
                hp = hp.max(e.max_hp / if e.elite { 3.2 } else { 1.0 });
                speed = speed.max(s.foe_speed(e));
            }
        }
        (n as f32, elites, hp, speed)
    };
    let plain = wave(Knob::FoeCount, 1.0);
    assert!(wave(Knob::FoeCount, 2.0).0 > plain.0 * 1.6 && wave(Knob::FoeCount, 0.5).0 < plain.0 * 0.7);
    assert!(plain.1 > 0 && wave(Knob::Elites, 0.0).1 == 0 && wave(Knob::Elites, 3.0).1 > plain.1 * 2);
    assert!((wave(Knob::FoeHealth, 2.0).2 / plain.2 - 2.0).abs() < 0.01);
    assert!((wave(Knob::FoeSpeed, 1.5).3 / plain.3 - 1.5).abs() < 0.01);
}

#[test]
fn choices_build_the_run() {
    // Any skill can be the first.
    for k in SKILLS {
        let s = Sim::start(3, Setup { weapon: k, ..Setup::default() });
        assert!(s.choice.is_none());
        assert_eq!(s.slots.iter().map(|x| x.skill).collect::<Vec<_>>(), [k]);
        assert_eq!(s.specs.len(), 1);
    }
    let mut s = Sim::start(3, Setup { weapon: Skill::Lance, ..Setup::default() });

    // The floor starts in an empty room with its doors open.
    assert_eq!((s.room_kind, s.phase), (RoomKind::Start, Phase::Open));
    for _ in 0..120 {
        s.step(&Input::default());
    }
    assert!(s.enemies.is_empty());
    // Walk to the end of the floor and clear it by hand: the cache there
    // opens a choice with a second skill in it.
    let exit = s.rooms.iter().position(|r| r.exit).unwrap();
    s.enter_room(exit, None);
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
    // And then the stairs, down to the next floor.
    assert_eq!(s.phase, Phase::Open);
    s.player.pos = s.stairs().expect("the stairs appear");
    s.step(&Input::default());
    assert_eq!((s.depth, s.room, s.room_kind, s.phase), (2, 0, RoomKind::Start, Phase::Open));
    assert_eq!(s.player.pos, centre());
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
    /// Times the ability was used.
    uses: u32,
}

/// A run as `class` at `tier` with `ability`, and one of the starters,
/// picked by the seed, in hand.
fn setup(seed: u32, class: Class, tier: u32, ability: Ability) -> Setup {
    let weapon = STARTERS[Rng::new(seed ^ 0x5EED).range(0, STARTERS.len() as i32) as usize];
    Setup { class, tier, weapon, ability, tune: Tune::default() }
}

fn bot_run(seed: u32, max_frames: u32) -> Run {
    bot_run_as(seed, max_frames, setup(seed, Class::Wanderer, 0, Ability::Roll))
}

/// Whole runs on these seeds, played side by side: each run is its own.
fn bot_runs(seeds: impl IntoIterator<Item = u32>, class: Class, tier: u32, ability: Ability) -> Vec<Run> {
    std::thread::scope(|sc| {
        let runs: Vec<_> =
            seeds.into_iter().map(|seed| sc.spawn(move || bot_run_as(seed, 60 * 60 * 25, setup(seed, class, tier, ability)))).collect();
        runs.into_iter().map(|r| r.join().unwrap_or_else(|e| std::panic::resume_unwind(e))).collect()
    })
}

fn bot_run_as(seed: u32, max_frames: u32, setup: Setup) -> Run {
    let mut s = Sim::start(seed, setup);
    let mut pick = Rng::new(seed ^ 0xABCD);
    let mut peak = [0usize; 6];
    let mut stuck = (0u32, 0u32);
    let mut uses = 0;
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
        uses += s.events.iter().filter(|e| matches!(e, Ev::Ability(..))).count() as u32;
        s.events.clear();
        for (k, n) in [s.shots.len(), s.blasts.len(), s.enemies.len(), s.eshots.len(), s.orbs.len(), s.mines.len()]
            .into_iter()
            .enumerate()
        {
            peak[k] = peak[k].max(n);
        }
        assert!(s.glaives.len() <= 24 && s.totems.len() <= 6 && s.pools.len() <= 10);
        // No room should hold the bot for five minutes.
        stuck = if stuck.0 == s.room_serial { (stuck.0, stuck.1 + 1) } else { (s.room_serial, 0) };
        assert!(
            stuck.1 < 60 * 300,
            "seed {seed} stuck on floor {} ({:?} {:?}, {} foes {:?}, at {:?}, {} coins, wares {:?}, doors {:?})",
            s.depth,
            s.room_kind,
            s.phase,
            s.enemies.len(),
            s.enemies.iter().map(|e| (e.kind, e.variant, e.hp as i32, e.pos.x as i32, e.pos.y as i32, e.state)).collect::<Vec<_>>(),
            s.player.pos,
            s.coins,
            s.rooms[s.room].wares,
            s.rooms[s.room].doors,
        );
        let p = s.player.pos;
        assert!(p.x.is_finite() && p.y.is_finite() && !s.hits(p, 4.9), "player out of the room");
        assert!(s.enemies.iter().all(|e| e.pos.x.is_finite() && e.hp.is_finite()));
    }
    assert!(peak[0] <= 360 && peak[1] <= 160 && peak[2] <= 80 && peak[3] <= 300, "{peak:?}");
    Run {
        depth: s.depth,
        won: s.won,
        time: s.stats.time,
        runes: s.slots.iter().map(|x| x.rune_total()).sum(),
        level: s.player.level,
        uses,
    }
}

#[test]
fn a_bot_gets_somewhere_and_the_run_is_repeatable() {
    let runs = bot_runs(1..=40, Class::Wanderer, 0, Ability::Roll);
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
    assert_eq!(s.specs[slot], spec(&s.slots[slot], &s.boons, &s.relics, s.class), "the spec follows the new rune");
}

// ------------------------------------------------------------ the expansion

/// Kill everything until the room is cleared, taking level-ups as they come.
fn clear_room(s: &mut Sim) {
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
        assert!(guard < 5000, "room never cleared");
    }
    s.events.clear();
}

/// Open the cache or spring and take the first card of everything it offers.
fn take_cache(s: &mut Sim) -> Vec<ChoiceKind> {
    s.player.pos = centre();
    s.step(&Input::default());
    let mut kinds = Vec::new();
    while let Some(ch) = &s.choice {
        kinds.push(ch.kind);
        s.choose(0);
    }
    kinds
}

/// Walk the player through door `d` of the room they are in.
fn through(s: &mut Sim, d: usize) {
    s.player.pos = door_point(d);
    s.step(&Input::default());
}

#[test]
fn floors_join_up_and_always_hold_a_shop() {
    let mut seen = [0u32; NROOMS];
    for seed in 1..=300 {
        for depth in 1..=12 {
            let rooms = gen_floor(&mut Rng::new(seed), depth);
            assert_eq!(rooms[0].kind, RoomKind::Start);
            assert_eq!(rooms.iter().filter(|r| r.kind == RoomKind::Start).count(), 1);
            assert_eq!(rooms.iter().filter(|r| r.kind == RoomKind::Shop).count(), 1, "one shop a floor");
            assert!(rooms.iter().filter(|r| r.kind == RoomKind::Rest).count() <= 1);
            // One way down, at a dead end, held by what the floor calls for.
            let exits: Vec<&Room> = rooms.iter().filter(|r| r.exit).collect();
            assert_eq!(exits.len(), 1);
            assert_eq!(exits[0].kind, exit_kind(depth));
            assert_eq!(exits[0].doors.iter().flatten().count(), 1);
            assert!(rooms.iter().all(|r| r.exit || !matches!(r.kind, RoomKind::Boss | RoomKind::Mini)));
            // No two rooms share a cell, and every door leads to the room
            // next door, which has the door back.
            for (i, r) in rooms.iter().enumerate() {
                assert!(rooms.iter().skip(i + 1).all(|o| o.at != r.at));
                for (d, door) in r.doors.iter().enumerate() {
                    if let Some(j) = *door {
                        let o = &rooms[j as usize];
                        assert_eq!(o.at, (r.at.0 + DOOR_DIRS[d].0, r.at.1 + DOOR_DIRS[d].1));
                        assert_eq!(o.doors[(d + 2) % 4], Some(i as u8));
                    }
                }
            }
            // Everything can be walked to, and the stairs are at least
            // three rooms from the start.
            let mut dist = vec![u32::MAX; rooms.len()];
            dist[0] = 0;
            let mut queue = vec![0];
            while let Some(i) = queue.pop() {
                for j in rooms[i].doors.iter().flatten().map(|&j| j as usize) {
                    if dist[j] == u32::MAX {
                        dist[j] = dist[i] + 1;
                        queue.push(j);
                    }
                }
            }
            assert!(dist.iter().all(|&d| d != u32::MAX));
            assert!(dist[rooms.iter().position(|r| r.exit).unwrap()] >= 2);
            for r in &rooms {
                seen[r.kind as usize] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 0), "every kind of room turns up: {seen:?}");
    assert_eq!((exit_kind(1), exit_kind(2), exit_kind(3), exit_kind(8), exit_kind(9)), (RoomKind::Fight, RoomKind::Mini, RoomKind::Boss, RoomKind::Mini, RoomKind::Boss));
    assert_eq!([1, 3, 4, 6, 7, 9, 10, 12, 13, 16].map(act_of), [0, 0, 1, 1, 2, 2, 3, 3, 0, 1]);
    assert_eq!([1, 9, 12, 13, 40].map(place_name), ["THE FALLOWS", "THE HOLLOW", "THE SILT", "THE DEEP", "THE DEEP"]);
}

#[test]
fn doors_shut_for_a_fight_and_rooms_remember() {
    let mut s = started(3);
    let d = s.rooms[0].doors.iter().position(|x| x.is_some_and(|j| s.rooms[j as usize].kind.fight())).unwrap();
    let next = s.rooms[0].doors[d].unwrap() as usize;
    assert!(door_tiles(d).iter().all(|&t| s.tiles[t] == 0), "the start's doors stand open");
    let serial = s.layout_serial;
    through(&mut s, d);
    assert_eq!((s.room, s.phase), (next, Phase::Fight));
    assert_eq!(s.player.pos, door_inside((d + 2) % 4));
    assert!(s.layout_serial > serial);
    let back = (d + 2) % 4;
    assert!(door_tiles(back).iter().all(|&t| s.tiles[t] == 1), "and shut behind you");
    // Shut means shut: pushing at the door goes nowhere.
    let (dx, dy) = DOOR_DIRS[back];
    for _ in 0..90 {
        s.enemies.clear();
        s.step(&Input { mx: dx as f32, my: dy as f32, ..Default::default() });
        s.player.hp = s.player.max_hp;
        if s.choice.is_some() {
            s.choose(0);
        }
        if s.phase != Phase::Fight {
            break;
        }
    }
    assert_eq!(s.room, next);
    s.player.pos = centre();
    clear_room(&mut s);
    assert!(s.rooms[next].cleared && door_tiles(back).iter().all(|&t| s.tiles[t] == 0));
    // Out and back in: no second fight.
    s.events.clear();
    through(&mut s, back);
    assert_eq!((s.room, s.phase), (0, Phase::Open));
    through(&mut s, d);
    assert_eq!((s.room, s.phase), (next, Phase::Open));
    for _ in 0..120 {
        s.step(&Input::default());
    }
    assert!(s.enemies.is_empty());
    assert!(s.stairs().is_none(), "no stairs here");
}

/// A run stood in a room of the given kind on its first floor.
fn room_of(kind: RoomKind) -> Sim {
    for seed in 1..200 {
        let mut s = started(seed);
        if let Some(i) = find(&s, kind).filter(|&i| !s.rooms[i].exit) {
            s.enter_room(i, Some(0));
            return s;
        }
    }
    panic!("no {kind:?} room in 200 seeds");
}

#[test]
fn a_spring_heals_and_gives_a_boon_without_a_fight() {
    let mut s = room_of(RoomKind::Rest);
    s.player.hp = 10.0;
    for _ in 0..120 {
        s.step(&Input::default());
    }
    assert!(s.enemies.is_empty() && s.phase == Phase::Cleared);
    let boons: u32 = s.boons.iter().map(|&b| b as u32).sum();
    assert_eq!(take_cache(&mut s), [ChoiceKind::Spring]);
    assert!(s.player.hp >= 10.0 + s.player.max_hp * 0.3 - 0.01);
    assert_eq!(s.boons.iter().map(|&b| b as u32).sum::<u32>(), boons + 1);
    assert_eq!(s.phase, Phase::Open);
    // Once only.
    let hp = s.player.hp;
    s.player.pos = centre();
    s.step(&Input::default());
    assert!(s.choice.is_none() && s.player.hp == hp);

    // A vault is a cache with nothing guarding it.
    let mut s = room_of(RoomKind::Vault);
    assert_eq!(s.phase, Phase::Cleared);
    assert_eq!(take_cache(&mut s), [ChoiceKind::Cache]);
    assert_eq!(s.phase, Phase::Open);
}

#[test]
fn shops_sell_for_coins() {
    let mut s = room_of(RoomKind::Shop);
    assert_eq!(s.phase, Phase::Open);
    let wares = s.rooms[s.room].wares.clone();
    assert!(wares.len() >= 4 && wares[0].item == Item::Heal);
    assert!(wares.iter().any(|w| matches!(w.item, Item::Opt(Opt::Boon(_)))));
    assert!(wares.iter().all(|w| w.price > 0 && !s.blocked(w.pos, 5.0)));
    for (i, a) in wares.iter().enumerate() {
        assert!(wares.iter().skip(i + 1).all(|b| a.item != b.item && a.pos.dist(b.pos) > 30.0));
    }
    // Penniless, standing on a ware does nothing.
    let boon = wares.iter().position(|w| matches!(w.item, Item::Opt(Opt::Boon(_)))).unwrap();
    s.player.pos = wares[boon].pos;
    for _ in 0..120 {
        s.step(&Input::default());
    }
    assert!(s.buy.is_none() && !s.rooms[s.room].wares[boon].sold);
    // With the money, it takes a moment's standing still, not a brush past.
    s.coins = wares[boon].price + 5;
    let boons: u32 = s.boons.iter().map(|&b| b as u32).sum();
    for _ in 0..20 {
        s.step(&Input::default());
    }
    assert!(s.buy.is_some() && !s.rooms[s.room].wares[boon].sold);
    for _ in 0..40 {
        s.step(&Input::default());
    }
    assert!(s.rooms[s.room].wares[boon].sold);
    assert_eq!(s.coins, 5);
    assert_eq!(s.boons.iter().map(|&b| b as u32).sum::<u32>(), boons + 1);
    assert!(s.events.iter().any(|e| matches!(e, Ev::Buy(_))));
    // Sold is sold.
    s.coins = 500;
    for _ in 0..120 {
        s.step(&Input::default());
    }
    assert_eq!(s.coins, 500);
    // Health is on the shelf too.
    s.player.hp = 1.0;
    s.player.pos = wares[0].pos;
    for _ in 0..60 {
        s.step(&Input::default());
    }
    assert!((s.player.hp - (1.0 + s.player.max_hp * 0.4)).abs() < 0.01);
    assert_eq!(s.coins, 500 - wares[0].price);
    // The shelves stay as they were when you come back.
    let left = s.rooms[s.room].wares.clone();
    let shop = s.room;
    s.enter_room(0, None);
    s.enter_room(shop, None);
    assert_eq!(s.rooms[shop].wares.len(), left.len());
    assert!(s.rooms[shop].wares.iter().zip(&left).all(|(a, b)| a.item == b.item && a.sold == b.sold));
}

#[test]
fn foes_pay_in_coins() {
    let mut s = fighting(2);
    assert_eq!(s.coins, 0);
    clear_room(&mut s);
    for _ in 0..200 {
        s.step(&Input::default());
        if s.choice.is_some() {
            s.choose(0);
        }
    }
    assert!(s.coins >= 6, "a fight pays: {}", s.coins);
    // Elites and bosses carry more.
    let mut s = with(&[Skill::Nova]);
    let id = dummy(&mut s, 0.0, -20.0);
    let e = s.enemies.iter_mut().find(|e| e.id == id).unwrap();
    e.elite = true;
    e.hp = 1.0;
    let mut inp = Input::default();
    inp.cast[0] = true;
    for _ in 0..200 {
        s.step(&inp);
        if s.choice.is_some() {
            s.choose(0);
        }
    }
    assert!(s.coins >= 3);
}

#[test]
fn a_hunt_is_all_elites_and_a_horde_pays_more() {
    let mut s = room_of(RoomKind::Hunt);
    for _ in 0..5 {
        s.step(&Input::default());
    }
    assert!(s.enemies.len() >= 2 && s.enemies.iter().all(|e| e.elite));
    // Burn them down, so that they die as foes do.
    for e in s.enemies.iter_mut() {
        e.spawn = 0.0;
        e.burn = 1e6;
        e.burn_t = 1.0;
    }
    for _ in 0..20 {
        s.step(&Input::default());
    }
    assert!(s.motes.iter().any(|m| m.kind == MoteKind::Rune), "a hunt always ends in a shard");
    assert_eq!(s.phase, Phase::Open, "one wave and it's done");

    let mut s = room_of(RoomKind::Horde);
    for _ in 0..5 {
        s.step(&Input::default());
    }
    assert!(s.enemies.len() >= 6 && s.enemies.iter().all(|e| !e.elite), "{} foes", s.enemies.len());
    clear_room(&mut s);
    let coins: u32 = s.motes.iter().map(|m| if let MoteKind::Coin(v) = m.kind { v } else { 0 }).sum();
    assert!(s.coins + coins >= 10, "a horde pays more: {}", s.coins + coins);
}

#[test]
fn bosses_guard_relics_and_relics_bend_the_build() {
    let mut s = started(11);
    s.depth = 3;
    s.begin_floor();
    let exit = find(&s, RoomKind::Boss).unwrap();
    s.enter_room(exit, None);
    assert_eq!(s.enemies.len(), 1);
    assert!(s.enemies[0].kind == Kind::Boss && !s.enemies[0].mini() && s.enemies[0].variant < 2);
    for _ in 0..5 {
        s.step(&Input::default());
    }
    clear_room(&mut s);
    assert!(s.stairs().is_none(), "no stairs until the hoard is taken");
    s.player.pos = centre();
    s.step(&Input::default());
    let ch = s.choice.clone().expect("the boss's cache opens");
    assert_eq!(ch.kind, ChoiceKind::Relic);
    assert_eq!(ch.opts.len(), 3);
    assert!(ch.opts.iter().all(|o| matches!(o, Opt::Relic(_))));
    s.choose(0);
    assert_eq!(s.relics.iter().filter(|&&r| r).count(), 1);
    assert_eq!(s.choice.as_ref().map(|c| c.kind), Some(ChoiceKind::Cache), "and a cache after it");
    s.choose(0);
    assert!(s.choice.is_none() && s.stairs().is_some());

    // A guardian holds the second floor of each act: two picks and a shard.
    let mut s = started(11);
    s.depth = 2;
    s.begin_floor();
    let exit = find(&s, RoomKind::Mini).unwrap();
    s.enter_room(exit, None);
    assert!(s.enemies.len() == 1 && s.enemies[0].mini());
    let boss = { let mut b = started(11); b.depth = 3; b.begin_floor(); let i = find(&b, RoomKind::Boss).unwrap(); b.enter_room(i, None); b.enemies[0].max_hp };
    assert!(s.enemies[0].max_hp < boss * 0.7, "a guardian is no boss");
    clear_room(&mut s);
    assert!(s.motes.iter().any(|m| m.kind == MoteKind::Rune));
    assert_eq!(take_cache(&mut s), [ChoiceKind::Cache, ChoiceKind::Cache]);
    assert!(s.relics.iter().all(|&r| !r));

    // The ninth floor's stairs are the way out; past them it goes on.
    let mut s = started(11);
    s.depth = LAST_FLOOR;
    s.begin_floor();
    let exit = find(&s, RoomKind::Boss).unwrap();
    s.enter_room(exit, None);
    clear_room(&mut s);
    take_cache(&mut s);
    s.player.pos = s.stairs().unwrap();
    s.step(&Input::default());
    assert!(s.won && s.phase == Phase::Won && s.depth == LAST_FLOOR);
    s.descend();
    assert_eq!((s.depth, s.room_kind, s.phase), (LAST_FLOOR + 1, RoomKind::Start, Phase::Open));

    // Glass: half the health, half again the damage.
    let mut s = with(&[Skill::Bolt]);
    let (hp, dmg) = (s.player.max_hp, s.specs[0].dmg);
    s.choice = Some(Choice { kind: ChoiceKind::Level, opts: vec![Opt::Relic(Relic::Glass)], more: 0 });
    s.choose(0);
    assert_eq!((s.player.max_hp, s.specs[0].dmg), (hp * 0.5, dmg * 1.5));
    assert!(s.player.hp <= s.player.max_hp);

    // Prism: a fork on everything.
    let mut s = with(&[Skill::Bolt]);
    s.relics[Relic::Prism as usize] = true;
    add_rune(&mut s, 0, Rune::Haste, 0);
    let evs = hold(&mut s, 0, 2);
    assert!(evs.iter().any(|e| matches!(e, Ev::Cast(..))));
    assert_eq!(s.shots.len(), 3);

    // Aegis: the first hit in eight seconds does nothing.
    let mut s = with(&[Skill::Bolt]);
    s.relics[Relic::Aegis as usize] = true;
    let mut blocked = 0;
    let mut hurt = 0;
    for _ in 0..(60 * 9) {
        if s.enemies.is_empty() {
            let mut e = template(&mut s);
            e.kind = Kind::Grub;
            e.state = 0;
            e.t = 0.0;
            e.pos = s.player.pos;
            s.enemies.push(e);
        }
        s.enemies[0].pos = s.player.pos;
        s.step(&Input::default());
        blocked += s.events.iter().filter(|e| matches!(e, Ev::Block)).count();
        hurt += s.events.iter().filter(|e| matches!(e, Ev::Hurt(_))).count();
        s.events.clear();
        s.player.hp = s.player.max_hp;
    }
    assert_eq!(blocked, 2, "once at the start, once eight seconds on");
    assert!(hurt > 5);
}

#[test]
fn classes_and_tiers_change_the_start() {
    let ox = Sim::with(1, Class::Ox, 0);
    assert_eq!((ox.player.max_hp, ox.boon(Boon::Thorns)), (150.0, 1));
    let flint = Sim::with(1, Class::Flint, 0);
    assert_eq!(flint.player.max_hp, 70.0);
    let plain = spec(&Slot::new(Skill::Bolt), &[0; NBOONS], &[false; NRELICS], Class::Wanderer);
    let quick = spec(&Slot::new(Skill::Bolt), &[0; NBOONS], &[false; NRELICS], Class::Flint);
    assert!(quick.cd < plain.cd);

    // A packrat takes a second skill from two starters at random, never the
    // one it came with; the world waits while it chooses.
    let mut seen = Vec::new();
    for seed in 0..40 {
        let rat = Sim::start(seed, Setup { class: Class::Packrat, weapon: Skill::Bolt, ..Setup::default() });
        let ch = rat.choice.clone().expect("a second skill");
        assert_eq!((ch.kind, ch.opts.len()), (ChoiceKind::Start, 2));
        assert!(!ch.opts.contains(&Opt::Skill(Skill::Bolt)) && ch.opts[0] != ch.opts[1]);
        seen.extend(ch.opts);
    }
    for k in [Skill::Lance, Skill::Chain, Skill::Mine] {
        assert!(seen.contains(&Opt::Skill(k)), "{k:?} is never offered");
    }
    let mut rat = Sim::start(1, Setup { class: Class::Packrat, weapon: Skill::Nova, ..Setup::default() });
    let before = rat.stats.time;
    rat.step(&Input::default());
    assert_eq!(rat.stats.time, before, "the world waits on a choice");
    let second = rat.choice.clone().unwrap().opts[1];
    rat.choose(1);
    assert!(rat.choice.is_none());
    assert_eq!(rat.slots.iter().map(|x| Opt::Skill(x.skill)).collect::<Vec<_>>(), [Opt::Skill(Skill::Nova), second]);
    let exit = rat.rooms.iter().position(|r| r.exit).unwrap();
    rat.enter_room(exit, None);
    clear_room(&mut rat);
    rat.player.pos = centre();
    rat.step(&Input::default());
    assert_eq!(rat.choice.as_ref().unwrap().opts.len(), 2, "a packrat's caches are thinner");

    // A tier up, the same foe is tougher.
    let hp = |tier: u32| {
        let mut s = Sim::with(4, Class::Wanderer, tier);
        let fight = find(&s, RoomKind::Fight).unwrap();
        s.enter_room(fight, None);
        for _ in 0..5 {
            s.step(&Input::default());
        }
        s.enemies.iter().filter(|e| e.kind == Kind::Grub && !e.elite).map(|e| e.max_hp).fold(0.0, f32::max)
    };
    assert!(hp(0) > 0.0 && hp(2) > hp(0) * 1.3);
}

#[test]
fn the_new_skills_do_what_they_say() {
    // A glaive hits on the way out and again on the way back.
    let mut s = with(&[Skill::Glaive]);
    let id = dummy(&mut s, 0.0, -40.0);
    let mut inp = Input::default();
    inp.cast[0] = true;
    s.step(&inp);
    assert_eq!(s.glaives.len(), 1);
    let mut hits = 0;
    for _ in 0..70 {
        s.step(&Input::default());
        hits += s.events.iter().filter(|e| matches!(e, Ev::Hit { .. })).count();
        s.events.clear();
    }
    assert_eq!(hits, 2);
    assert!(s.glaives.is_empty(), "and it comes home");
    assert!(hp_lost(&s, id) > 0.0);

    // A totem shoots on its own, and Fork fans its shots.
    let mut s = with(&[Skill::Totem]);
    add_rune(&mut s, 0, Rune::Fork, 1);
    dummy(&mut s, 60.0, 0.0);
    s.step(&inp);
    assert_eq!(s.totems.len(), 1);
    let mut most = 0;
    for _ in 0..40 {
        s.step(&Input::default());
        most = most.max(s.shots.len());
    }
    assert_eq!(most, 3);

    // A vortex drags foes in.
    let mut s = with(&[Skill::Vortex]);
    let mut e = template(&mut s);
    e.kind = Kind::Grub;
    e.id = 9100;
    e.pos = v2(s.player.pos.x + 80.0, s.player.pos.y - 34.0);
    s.enemies.push(e);
    let mut inp = Input::default();
    inp.cast[0] = true;
    inp.aim = Some(v2(s.player.pos.x + 80.0, s.player.pos.y));
    s.step(&inp);
    assert_eq!(s.pools.len(), 1);
    let before = s.enemies[0].pos.dist(s.pools[0].pos);
    for _ in 0..60 {
        s.step(&Input::default());
    }
    assert!(s.enemies[0].pos.dist(s.pools[0].pos) < before - 10.0);
    assert!(hp_lost(&s, 9100) > 0.0);

    // Scatter: five pellets, eight with a fork.
    for (fork, want) in [(0, 5), (1, 8)] {
        let mut s = with(&[Skill::Scatter]);
        add_rune(&mut s, 0, Rune::Fork, fork);
        let mut inp = Input::default();
        inp.cast[0] = true;
        s.step(&inp);
        assert_eq!(s.shots.len(), want);
    }

    // Surge: every fourth cast is doubled.
    let mut s = with(&[Skill::Nova]);
    add_rune(&mut s, 0, Rune::Surge, 1);
    dummy(&mut s, 0.0, -20.0);
    let mut evs = Vec::new();
    let mut inp = Input::default();
    inp.cast[0] = true;
    for _ in 0..60 * 14 {
        // Nothing else to kill: no levels to muddy the numbers.
        s.enemies.retain(|e| e.id >= 9000);
        s.step(&inp);
        evs.append(&mut s.events);
    }
    let mut hits: Vec<f32> =
        evs.iter().filter_map(|e| if let Ev::Hit { dmg, crit: false, .. } = e { Some(*dmg) } else { None }).collect();
    hits.dedup();
    let (lo, hi) = hits.iter().fold((f32::MAX, 0.0f32), |a, &d| (a.0.min(d), a.1.max(d)));
    assert!((hi / lo - 2.0).abs() < 0.01, "{lo} {hi}");
}

#[test]
fn the_new_foes_behave() {
    // A lancer's beam hurts whoever stands in it, and only then.
    let lancer = |dodge: bool| {
        let mut s = with(&[Skill::Bolt]);
        let mut e = template(&mut s);
        e.kind = Kind::Lancer;
        e.state = 0;
        e.t = 0.0;
        e.hp = 1e6;
        e.pos = v2(s.player.pos.x + 120.0, s.player.pos.y);
        s.enemies.push(e);
        let mut beams = 0;
        let mut hurt = 0;
        for _ in 0..200 {
            let tell = s.enemies[0].tell;
            let inp = Input { ability: dodge && tell > 0.0 && tell < 0.1, ..Default::default() };
            s.step(&inp);
            beams += s.events.iter().filter(|e| matches!(e, Ev::EnemyBeam { .. })).count();
            hurt += s.events.iter().filter(|e| matches!(e, Ev::Hurt(_))).count();
            s.events.clear();
            if beams > 0 {
                break;
            }
        }
        (beams, hurt)
    };
    assert_eq!(lancer(false), (1, 1));
    assert_eq!(lancer(true), (1, 0));

    // A hopper lands where you were; a hive hatches a brood and then runs dry.
    let mut s = with(&[Skill::Bolt]);
    let mut e = template(&mut s);
    e.kind = Kind::Hopper;
    e.state = 0;
    e.t = 0.0;
    e.pos = v2(s.player.pos.x + 100.0, s.player.pos.y);
    s.enemies.push(e);
    let at = s.player.pos;
    let mut flew = false;
    for _ in 0..70 {
        s.step(&Input::default());
        flew |= s.enemies[0].state == 2;
    }
    assert!(flew && s.enemies[0].pos.dist(at) < 2.0);

    let mut s = with(&[Skill::Bolt]);
    let mut e = template(&mut s);
    e.kind = Kind::Hive;
    e.state = 0;
    e.t = 0.0;
    e.pos = v2(s.player.pos.x + 150.0, s.player.pos.y - 100.0);
    s.enemies.push(e);
    let at = s.enemies[0].pos;
    let mut hatched = 0;
    for _ in 0..(60 * 30) {
        s.step(&Input::default());
        hatched += s.enemies.iter().filter(|e| e.kind == Kind::Mite && e.pos.dist(at) < 16.0).count();
        s.player.hp = s.player.max_hp;
        s.enemies.retain(|e| e.kind == Kind::Hive);
    }
    assert_eq!(hatched, 10);
    assert_eq!(s.enemies[0].pos, at, "a hive stays put");
}

#[test]
fn every_class_and_tier_can_be_played_by_the_bot() {
    for (class, tier) in [(Class::Ox, 0), (Class::Flint, 0), (Class::Packrat, 0), (Class::Wanderer, 3)] {
        let mut depths: Vec<u32> = bot_runs(1..=12, class, tier, Ability::Roll).iter().map(|r| r.depth).collect();
        depths.sort();
        println!("{class:?} tier {tier}: {depths:?}");
        assert!(depths[6] >= if tier == 0 { 4 } else { 2 }, "{class:?} tier {tier}: {depths:?}");
    }
}

#[test]
fn every_ability_can_be_played_by_the_bot() {
    // The roll has the long test to itself.
    for ability in &ABILITIES[1..] {
        let runs = bot_runs(1..=8, Class::Wanderer, 0, *ability);
        let mut depths: Vec<u32> = runs.iter().map(|r| r.depth).collect();
        depths.sort();
        let wins = runs.iter().filter(|r| r.won).count();
        let uses: Vec<u32> = runs.iter().map(|r| r.uses).collect();
        println!("{ability:?}: {depths:?}, wins {wins}, uses {uses:?}");
        assert!(depths[4] >= 5, "{ability:?}: {depths:?}");
        assert!(runs.iter().all(|r| r.uses > 0), "the bot never used {ability:?}");
    }
}

#[test]
fn corners_do_not_snag() {
    // A lone pillar, and a walker whose edge clips its corner by a few
    // pixels: they slip round it instead of stopping dead.
    for clip in [1.0, 2.0, 4.0] {
        for (dir, side) in [(v2(0.0, -1.0), -1.0), (v2(0.0, 1.0), 1.0), (v2(1.0, 0.0), -1.0), (v2(-1.0, 0.0), 1.0)] {
            let mut s = with(&[]);
            s.enemies.clear();
            for ty in 1..RH - 1 {
                for tx in 1..RW - 1 {
                    s.tiles[ty * RW + tx] = 0;
                }
            }
            s.tiles[8 * RW + 10] = 1;
            let mid = v2(10.5 * TILE, 8.5 * TILE);
            // Start two tiles short of the pillar, offset sideways so the
            // body overlaps its corner by `clip`.
            let off = dir.perp() * (side * (TILE / 2.0 + 5.0 - clip));
            s.player.pos = mid - dir * (2.0 * TILE) + off;
            let inp = Input { mx: dir.x, my: dir.y, ..Default::default() };
            for _ in 0..90 {
                s.step(&inp);
                assert!(!s.hits(s.player.pos, 4.9));
            }
            let gone = (s.player.pos - mid).x * dir.x + (s.player.pos - mid).y * dir.y;
            assert!(gone > 2.0 * TILE, "clip {clip} going {dir:?}: only got {gone}");
        }
    }
    // Head-on, a wall still stops you.
    let mut s = with(&[]);
    s.enemies.clear();
    s.tiles[8 * RW + 10] = 1;
    s.player.pos = v2(10.5 * TILE, 10.0 * TILE);
    for _ in 0..90 {
        s.step(&Input { my: -1.0, ..Default::default() });
    }
    assert!((s.player.pos.y - (9.0 * TILE + 5.0)).abs() < 0.1 && (s.player.pos.x - 10.5 * TILE).abs() < 0.1);
}

/// A floor with its last room entered, held by the given boss.
fn facing(variant: u8) -> Sim {
    let mut s = started(40 + variant as u32);
    s.depth = match variant {
        0 | 1 => 3,
        2 | 3 => 6,
        4 | 5 => 9,
        GLEANER => BOTTOM,
        _ => (variant as u32 - FIRST_MINI as u32) * 3 + 2,
    };
    s.begin_floor();
    s.boss = variant;
    let exit = s.rooms.iter().position(|r| r.exit).unwrap();
    s.enter_room(exit, None);
    s
}

#[test]
fn every_boss_fights_its_own_way_and_stays_in_the_room() {
    let mut names = Vec::new();
    for variant in [0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11] {
        let mut s = facing(variant);
        assert!(s.enemies.iter().all(|e| e.kind == Kind::Boss), "boss {variant}");
        assert_eq!(s.enemies.len(), if variant == 5 { 2 } else { 1 }, "boss {variant}");
        assert_eq!(s.enemies[0].mini(), (7..=10).contains(&variant));
        names.push(s.enemies[0].boss_name());
        let mut harm = 0;
        for f in 0..60 * 45 {
            s.player.hp = s.player.max_hp;
            // Walk a slow circle so aimed moves have something to chase.
            let a = f as f32 * 0.02;
            s.step(&Input { mx: a.cos(), my: a.sin(), ..Default::default() });
            harm += s.eshots.len() + s.blasts.iter().filter(|b| b.hostile).count();
            for e in &s.enemies {
                assert!(e.pos.x.is_finite() && e.pos.y.is_finite());
                assert!(e.pos.x > TILE && e.pos.x < (RW - 1) as f32 * TILE && e.pos.y > TILE && e.pos.y < (RH - 1) as f32 * TILE, "boss {variant} left the room at {:?}", e.pos);
            }
            assert!(s.eshots.len() <= MAX_ESHOTS, "boss {variant}");
            s.events.clear();
        }
        assert!(harm > 0, "boss {variant} never attacked");
        assert_eq!(s.phase, Phase::Fight);
    }
    names.sort();
    names.dedup();
    assert_eq!(names.len(), 11, "every boss has its own name");
}

#[test]
fn the_twins_fall_only_together() {
    let mut s = facing(5);
    s.step(&Input::default());
    s.enemies[0].hp = 0.0;
    for _ in 0..30 {
        s.player.hp = s.player.max_hp;
        s.step(&Input::default());
    }
    assert_eq!((s.phase, s.enemies.len()), (Phase::Fight, 1));
    clear_room(&mut s);
    assert_ne!(s.phase, Phase::Fight);
}

#[test]
fn each_act_has_its_own_foes() {
    use Kind::*;
    let themes: [&[Kind]; NACTS] = [
        &[Grub, Dart, Spitter, Splitter, Hopper, Hive, Mite],
        &[Cinder, Bomber, Brute, Mortar, Lancer, Mite],
        &[Wisp, Wraith, Weaver, Blinker, Husk, Mite],
        &[Polyp, Crab, Angler, Urchin, Siren, Mite],
    ];
    for depth in 1..=BOTTOM {
        let mut seen = Vec::new();
        for seed in 0..6 {
            let mut s = started(seed);
            s.depth = depth;
            s.begin_floor();
            let Some(i) = s.rooms.iter().position(|r| r.kind == RoomKind::Fight && !r.exit) else { continue };
            s.enter_room(i, Some(0));
            for _ in 0..60 * 12 {
                s.player.hp = s.player.max_hp;
                s.step(&Input::default());
                for e in &s.enemies {
                    if !seen.contains(&e.kind) {
                        seen.push(e.kind);
                    }
                }
            }
        }
        let theme = themes[act_of(depth)];
        assert!(seen.len() >= 2, "floor {depth} is thin: {seen:?}");
        assert!(seen.iter().all(|k| theme.contains(k)), "floor {depth}: {seen:?}");
    }
}

#[test]
fn found_shops_and_stairs_can_be_stepped_to() {
    let mut s = started(3);
    let (shop, exit) = (find(&s, RoomKind::Shop).unwrap(), s.rooms.iter().position(|r| r.exit).unwrap());
    assert!(!s.can_warp(shop) && !s.can_warp(exit), "not before they are found");
    s.rooms[shop].seen = true;
    s.rooms[exit].seen = true;
    s.rooms[exit].cleared = true;
    assert!(s.can_warp(shop) && s.can_warp(exit));
    assert!(!s.can_warp(0), "only to shops and stairs");
    // Asked for through the input, as the cart and the bot do.
    s.step(&Input { warp: Some(shop as u8), ..Default::default() });
    assert_eq!((s.room, s.room_kind, s.phase), (shop, RoomKind::Shop, Phase::Open));
    let open = |s: &Sim, p: V2| s.tiles[(p.y / TILE) as usize * RW + (p.x / TILE) as usize] == 0;
    assert!(open(&s, s.player.pos));
    // Arriving buys nothing and walks through no door.
    let coins = s.coins;
    for _ in 0..90 {
        s.step(&Input::default());
    }
    assert_eq!((s.room, s.coins), (shop, coins));
    assert!(!s.can_warp(shop), "not to where you stand");
    // Never out of a fight.
    let mut f = fighting(3);
    let here = f.room;
    f.rooms[shop].seen = true;
    assert!(!f.warp(shop));
    assert_eq!(f.room, here);
}

#[test]
fn an_altar_takes_health_for_its_wares() {
    let mut s = started(5);
    let i = s.rooms.len();
    s.rooms.push(s.rooms[0].clone());
    s.rooms[i].kind = RoomKind::Altar;
    s.rooms[i].seen = false;
    s.enter_room(i, Some(0));
    assert_eq!(s.phase, Phase::Open);
    let wares = s.rooms[i].wares.clone();
    assert!(wares.len() >= 2 && wares.iter().all(|w| w.blood && s.for_sale(w)));
    let (w, max) = (wares[0], s.player.max_hp);
    s.player.pos = w.pos;
    for _ in 0..60 {
        s.step(&Input::default());
        if s.choice.is_some() {
            s.choose(0);
        }
    }
    assert!(s.rooms[i].wares[0].sold);
    assert_eq!((s.player.max_hp, s.coins), (max - w.price as f32, 0));
    assert!(s.player.hp <= s.player.max_hp);
    // It will not take your last.
    s.player.max_hp = 45.0;
    s.player.hp = 45.0;
    assert!(!s.can_pay(&wares[1]));
    s.player.pos = wares[1].pos;
    for _ in 0..90 {
        s.step(&Input::default());
    }
    assert!(!s.rooms[i].wares[1].sold);
    // Floors after the first sometimes hold one, never more.
    let mut any = false;
    for seed in 0..60 {
        let n = gen_floor(&mut Rng::new(seed), 4).iter().filter(|r| r.kind == RoomKind::Altar).count();
        assert!(n <= 1 && gen_floor(&mut Rng::new(seed), 1).iter().all(|r| r.kind != RoomKind::Altar));
        any |= n == 1;
    }
    assert!(any);
}

mod deeper;
mod shelf;
