//! Tests of what is kept between sessions.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::{Foe, Rng};
use crate::save::*;
use crate::sim::*;
use crate::town::*;
use crate::world::*;

/// The whole file at once, and what is in it.
fn pack(best: &Best, run: Option<&Kept>) -> Vec<u8> {
    let filed = run.map(|k| {
        let mut p = Packer::new(k.clone());
        while p.go_on(usize::MAX) {}
        p.finish()
    });
    write(best, filed.as_ref())
}

fn unpack(b: &[u8]) -> (Best, Option<Kept>) {
    let (best, filed) = read(b);
    (best, filed.map(|f| Opener::new(f).finish()))
}

/// The run after closing the game and opening it again.
fn again(r: &mut Run) -> Run {
    while !r.world.jot() {}
    let kept = Kept::of(r);
    let file = pack(&Best::default(), Some(&kept));
    assert!(file.len() <= ROOM, "{} bytes", file.len());
    let (_, back) = unpack(&file);
    assert!(back.as_ref() == Some(&kept));
    let k = back.unwrap();
    k.resume(k.world(k.place().finish()))
}

fn at_cell(r: &Run, x: i32, y: i32) -> Mat {
    if r.world.grid.inside(x, y) { r.world.grid.mat(x, y) } else { BEDROCK }
}

/// The solid cells round a place, without what bodies cover.
fn walls(r: &Run, (x, y): (i32, i32)) -> Vec<Mat> {
    let solid = |m: Mat| if info(m).kind == Kind::Solid { m } else { EMPTY };
    (y - 100..y + 100).flat_map(|y| (x - 100..x + 100).map(move |x| (x, y))).map(|(x, y)| solid(at_cell(r, x, y))).collect()
}

#[test]
fn a_run_is_kept_and_goes_on_the_same() {
    let mut r = Run::new(3, Class::Staff);
    r.p.boons.extend([Boon::Edge, Boon::Edge, Boon::Riposte]);
    r.p.mods.push(Mod::Gilded);
    r.p.relics.extend([Relic::Horn, Relic::Midas]);
    r.p.tools = vec![(Tool::Decoy, 2), (Tool::Grapple, 1)];
    (r.p.gold, r.p.level, r.p.xp, r.p.hp, r.p.curses, r.p.element) = (321, 5, 17, 33.5, 2, Element::Acid);
    r.town.jobs[1] = Some(Job { task: Task::Cull(Foe::Wolf, 2), done: 3, need: 6, gold: 40, extra: Extra::Tool });
    (r.town.honed, r.town.paid) = (2, 5);
    let feet = (r.p.a.mid().0 + 60.0, r.p.a.y + 14.0);
    r.loot = [Loot::Morsel, Loot::Keepsake].map(|l| (l, Actor::new(feet.0, feet.1, 7, 6))).into();
    let mut back = again(&mut r);
    assert_eq!(back.town, r.town);
    assert_eq!(back.loot.iter().map(|l| l.0).collect::<Vec<_>>(), [Loot::Morsel]);
    let p = |r: &Run| (r.p.boons.clone(), r.p.mods.clone(), r.p.relics.clone(), r.p.tools.clone(), (r.p.gold, r.p.level, r.p.xp, r.p.hp, r.p.curses, r.p.element));
    assert_eq!(p(&back), p(&r));
    assert_eq!((back.p.a.mid(), back.tract(), back.deepest), (r.p.a.mid(), r.tract(), r.deepest));
    // The same dice from here on.
    assert_eq!(back.rng.next(), r.rng.next());
}

#[test]
fn the_world_is_as_it_was_left() {
    for seed in [2, 11] {
        let mut r = Run::new(seed, Class::Hammer);
        let mut bot = crate::bot::Bot::new(true);
        let mut t = 0;
        while !(r.tract().depth == 2 && r.p.a.ground && r.at_peace() && t % 600 == 0) {
            bot.play(&mut r);
            r.p.hp = r.p.max_hp;
            t += 1;
            assert!(t < 60 * 400, "never got there");
        }
        // Something to remember it by.
        r.sites[0].used = true;
        let (x, y) = r.p.a.cell();
        r.world.explode(x as f32 + 40.0, y as f32 + 4.0, 22.0);
        for _ in 0..90 {
            r.tick(&Input::default());
        }
        let back = again(&mut r);
        let spot = r.p.a.cell();
        let (was, is) = (walls(&r, spot), walls(&back, spot));
        let off = was.iter().zip(&is).filter(|(a, b)| a != b).count();
        assert!(off < 40, "seed {seed}: {off} cells are different");
        // Rooms nobody has seen are drawn anew once one gets to that part.
        let here = r.tract();
        assert_eq!(back.charts[&here], r.charts[&here]);
        let seen = |r: &Run| {
            let mut c = r.charts.clone();
            c.values_mut().flat_map(|c| &mut c.plots).filter(|p| !p.seen).for_each(|p| *p = Default::default());
            c
        };
        assert!(seen(&back) == seen(&r), "seed {seed}: the map is different");
        let sites = |r: &Run| {
            let away = r.away.values().flat_map(|n| &n.sites);
            let mut v: Vec<_> = r.sites.iter().chain(away).filter(|s| s.used).map(|s| (s.x, s.y)).collect();
            v.sort();
            v
        };
        // Go and look: every part is as it was when one gets there.
        let mut back = back;
        for t in r.live.clone() {
            if !back.live.contains(&t) && back.world.has(t) {
                back.rouse(t);
            }
        }
        let used = sites(&back);
        let used_there: Vec<_> = sites(&r).into_iter().filter(|s| Tract::at(s.0, s.1 - 1).is_some_and(|t| back.live.contains(&t))).collect();
        assert_eq!(used, used_there);
        let about = |r: &Run, t: Tract| r.mobs.iter().filter(|m| !m.thrall && Tract::at(m.a.mid().0 as i32, m.a.mid().1 as i32) == Some(t)).count();
        assert_eq!(about(&back, here), about(&r, here));
        // And it can be played on.
        let mut bot = crate::bot::Bot::new(true);
        for _ in 0..600 {
            bot.play(&mut back);
            back.p.hp = back.p.max_hp;
        }
    }
}

#[test]
fn a_hole_far_away_is_still_there_two_sessions_later() {
    let mut r = Run::new(4, Class::Sword);
    let (x, y) = r.p.a.cell();
    let hole = |r: &Run| (0..40).filter(|d| info(at_cell(r, x + 60, y + 14 + d)).kind != Kind::Solid).count();
    let whole = hole(&r);
    r.world.explode(x as f32 + 60.0, y as f32 + 20.0, 20.0);
    for _ in 0..200 {
        r.tick(&Input::default());
    }
    let dug = hole(&r);
    assert!(dug > whole + 8, "{whole} to {dug}");
    // Off to somewhere else, and out of the game there.
    let go = |r: &mut Run, x: f32, y: f32| {
        r.p.a = Actor::new(x, y, 8, 14);
        r.land();
        for _ in 0..120 {
            r.p.hp = r.p.max_hp;
            r.tick(&Input::default());
        }
    };
    let (_, _, w, _) = r.tract().bounds();
    go(&mut r, x as f32 + 2.0 * w as f32, 500.0);
    let mut r = again(&mut again(&mut r));
    assert_ne!(r.tract(), Tract::START);
    go(&mut r, x as f32, y as f32 + 13.0);
    assert!(hole(&r) + 3 >= dug, "{dug} to {}", hole(&r));
}

#[test]
fn a_file_says_nothing_of_the_weather() {
    let mut r = Run::new(4, Class::Sword);
    while !r.world.jot() {}
    let (x, y) = r.p.a.cell();
    let chunk = ((x + 20).div_euclid(CHUNK), (y - 30).div_euclid(CHUNK));
    r.world.scars.of.clear();
    let sky = |r: &mut Run, c: u16| {
        for i in 0..40 {
            r.world.grid.set(x + 1 + i, y - 30, c);
        }
        while !r.world.jot() {}
        r.world.scars.of.contains_key(&chunk)
    };
    assert!(!sky(&mut r, cell(SNOW, 3) | FLEETING), "fallen snow was kept");
    assert!(sky(&mut r, cell(SNOW, 3)), "other snow was not");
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
    let mut r = Run::new(1, Class::Bow);
    r.p.tools.push((Tool::Bomb, 3));
    let kept = Kept::of(&r);
    let whole = pack(&best, Some(&kept));
    for n in 16..whole.len() {
        assert_eq!(unpack(&whole[..n]), (best, None), "cut at {n}");
        let mut bent = whole.clone();
        bent[n] ^= 0x41;
        assert_eq!(unpack(&bent), (best, None), "bent at {n}");
    }
    // Whatever it says of the world, nothing comes to harm by it.
    let world = r.write_world();
    for i in 0..world.len() {
        for at in 0..world[i].1.len().min(4) {
            let mut bent = world.clone();
            let n = bent[i].1.len();
            bent[i].1[at * n / 4] = 0xFE;
            let w = World::recall(kept.place().finish(), crate::keep::read_world(&bent, 1));
            let mut r = kept.resume(w);
            for _ in 0..3 {
                r.tick(&Input::default());
            }
        }
    }
}

#[test]
fn a_file_is_never_too_long_and_leaves_out_what_is_far() {
    let mut r = Run::new(6, Class::Sword);
    // Far more than fits: noise in every chunk of the land and what is under it.
    let mut rng = Rng::new(9);
    let (x0, _, w, h) = Tract::START.bounds();
    for c in 0..(w / CHUNK) * (h / CHUNK) {
        let at = (x0 / CHUNK + c % (w / CHUNK), c / (w / CHUNK));
        r.world.scars.of.insert(at, (0..400).map(|_| (rng.next() >> 9) as u8 % 40).collect());
    }
    let kept = Kept::of(&r);
    let file = pack(&Best::default(), Some(&kept));
    assert!(file.len() <= ROOM && file.len() > ROOM - 2048, "{} bytes", file.len());
    let back = unpack(&file).1.unwrap();
    assert!(back.world.len() < kept.world.len());
    assert!(back.world[..] == kept.world[..back.world.len()]);
}

/// The console stops a cart that takes too long over anything, so a long file
/// has to be read and written in many short steps.
#[test]
fn a_long_file_is_packed_and_unpacked_a_little_at_a_time() {
    let mut r = Run::new(6, Class::Sword);
    let mut rng = Rng::new(4);
    let (x0, ..) = Tract::START.bounds();
    for c in 0..100 {
        r.world.scars.of.insert((x0 / CHUNK + c % 20, c / 20), (0..400).map(|_| (rng.next() >> 9) as u8 % 40).collect());
    }
    let kept = Kept::of(&r);
    let (mut p, mut packs) = (Packer::new(kept.clone()), 1);
    while p.go_on(1000) {
        packs += 1;
    }
    let filed = p.finish();
    assert_eq!(write(&Best::default(), Some(&filed)), pack(&Best::default(), Some(&kept)));
    let (mut o, mut opens) = (Opener::new(filed), 1);
    while o.go_on(1000) {
        opens += 1;
    }
    assert!(o.finish() == kept);
    assert!(packs > 25 && opens > 25, "{packs} steps to pack, {opens} to unpack");
}

/// How big files get, what is in them, and how long it takes to look, to write
/// and to pack: `SEEDS` runs of ten minutes.
#[test]
#[ignore]
fn sizes() {
    let seeds: u32 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    std::thread::scope(|s| {
        for seed in 0..seeds {
            s.spawn(move || {
                let mut r = Run::new(seed, CLASSES[seed as usize % CLASSES.len()]);
                let mut bot = crate::bot::Bot::new(true);
                for t in 1..=60 * 600 {
                    bot.play(&mut r);
                    r.p.hp = r.p.max_hp;
                    if t % 7200 == 0 {
                        // The slowest step of looking, and then writing it all.
                        let mut slow = 0;
                        loop {
                            let at = std::time::Instant::now();
                            let done = r.world.jot();
                            slow = slow.max(at.elapsed().as_micros());
                            if done {
                                break;
                            }
                        }
                        let at = std::time::Instant::now();
                        let kept = Kept::of(&r);
                        let wrote = at.elapsed().as_micros();
                        let mut p = Packer::new(kept.clone());
                        let (at, mut bits) = (std::time::Instant::now(), 0);
                        while p.go_on(2500) {
                            bits += 1;
                        }
                        print!("[{slow} us, {wrote} us, {} us x {bits}] ", at.elapsed().as_micros() / (bits + 1));
                        let all: usize = kept.world.iter().map(|p| p.1.len()).sum();
                        println!("{seed}: {}s depth {} {all} bytes in {}: {}", t / 60, r.tract().depth, pack(&Best::default(), Some(&kept)).len(), r.weigh());
                    }
                }
            });
        }
    });
}

/// Writes the file of a run that a bot played: `FILE` says where to, `SEED` and
/// `SECS` which and for how long, and `STONE=1`
/// leaves it at the waystone. Next to the cart, it can be gone on with.
#[test]
#[ignore]
fn a_file_to_play() {
    let get = |k: &str, or: u32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(or);
    let mut r = Run::new(get("SEED", 1), Class::Hammer);
    let mut bot = crate::bot::Bot::new(true);
    for t in 0.. {
        bot.play(&mut r);
        r.p.hp = r.p.max_hp;
        if t > get("SECS", 200) * 60 && r.at_peace() {
            break;
        }
    }
    if get("STONE", 0) > 0 {
        let (x, y) = r.charts[&r.tract()].stone;
        r.p.a = Actor::new(x as f32, y as f32, 8, 14);
        r.p.picks = 0;
        r.land();
    }
    while !r.world.jot() {}
    std::fs::write(std::env::var("FILE").unwrap(), pack(&Best::default(), Some(&Kept::of(&r)))).unwrap();
}
