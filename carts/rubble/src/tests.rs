//! Tests that run natively: `cargo test -p rubble --lib --target <host>`.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;

pub(crate) fn count(g: &Grid, m: Mat) -> usize {
    (0..N * N).filter(|i| g.mat(g.x0 + i % N, g.y0 + i / N) == m).count()
}

/// An empty box with a bedrock floor at y = 300, and nothing in it.
pub(crate) fn arena() -> World {
    let mut f = Floor::new(1, 1, FIRST);
    for r in &mut f.rooms {
        r.things.clear();
    }
    let mut w = World::new(f);
    w.focus(256.0, 256.0);
    for y in 0..N {
        for x in 0..N {
            w.grid.set(x, y, if (20..300).contains(&y) && (20..492).contains(&x) { 0 } else { cell(BEDROCK, 0) });
        }
    }
    w
}

pub(crate) fn block(w: &mut World, x: i32, y: i32, bw: i32, bh: i32, m: Mat) -> usize {
    w.add_body(bw, bh, vec![cell(m, 5); (bw * bh) as usize], Place::at(x as f32, y as f32), Vector::ZERO, 0.0, None).unwrap()
}

pub(crate) fn steps(w: &mut World, n: u32) {
    for _ in 0..n {
        w.step();
    }
}

// ------------------------------------------------------------------------ sand

#[test]
fn sand_piles_up_and_comes_to_rest() {
    let mut w = arena();
    for y in 100..160 {
        for x in 200..220 {
            w.grid.set_mat(x, y, SAND);
        }
    }
    steps(&mut w, 400);
    assert_eq!(count(&w.grid, SAND), 1200, "no grain is lost or made");
    assert_eq!(w.grid.visited, 0, "a settled heap costs nothing");
    let height = |x: i32| (100..300).filter(|&y| w.grid.mat(x, y) == SAND).count() as i32;
    assert!(height(210) > 15 && height(210) < 60, "a heap, not a column: {}", height(210));
    assert!((20..491).all(|x| (height(x) - height(x + 1)).abs() <= 4), "no cliffs");
}

#[test]
fn water_finds_its_level() {
    let mut w = arena();
    for y in 200..300 {
        for x in [200, 300] {
            w.grid.set(x, y, cell(STONE, 0));
        }
    }
    for y in 210..290 {
        for x in 202..222 {
            w.grid.set_mat(x, y, WATER);
        }
    }
    steps(&mut w, 900);
    assert_eq!(count(&w.grid, WATER), 1600);
    let top = |x: i32| (100..300).find(|&y| w.grid.mat(x, y) == WATER).unwrap_or(300);
    let (lo, hi) = (201..300).fold((999, 0), |(a, b), x| (a.min(top(x)), b.max(top(x))));
    assert!(hi - lo <= 3, "surface between {lo} and {hi}");
}

#[test]
fn fire_burns_wood_and_lava_boils_water() {
    let mut w = arena();
    for x in 100..160 {
        for y in 297..300 {
            w.grid.set(x, y, cell(BEAM, 3));
        }
    }
    w.grid.set_mat(100, 296, FIRE);
    w.grid.set(101, 297, cell(EMBER, 3));
    for (x, m) in [(300, LAVA), (310, WATER)] {
        for i in 0..100 {
            w.grid.set_mat(x + i % 10, 290 + i / 10, m);
        }
    }
    steps(&mut w, 1500);
    assert!(count(&w.grid, BEAM) < 60, "{} of 180 beam cells left", count(&w.grid, BEAM));
    assert!(count(&w.grid, WATER) < 60 && count(&w.grid, ROCK) > 0);
}

// ---------------------------------------------------------------------- bodies

#[test]
fn bodies_rest_on_sand_and_lie_in_the_grid() {
    let mut w = arena();
    let s = block(&mut w, 250, 270, 16, 16, WOOD);
    steps(&mut w, 200);
    let b = w.bodies[s].as_ref().unwrap();
    let p = w.place(b);
    assert!((p.y - 292.0).abs() < 1.5, "rests on the floor, at {}", p.y);
    assert_eq!(w.stats(), (1, 0), "and sleeps");
    let covered = count(&w.grid, BODY);
    assert!((240..=300).contains(&covered), "covers {covered} cells");
    // Sand poured on it stays on top.
    for i in 0..300 {
        w.grid.set_mat(243 + i % 15, 200 + i / 15, SAND);
    }
    steps(&mut w, 300);
    assert_eq!(count(&w.grid, SAND), 300);
    assert_eq!(w.grid.mat(250, 282), SAND);
}

#[test]
fn wood_floats_and_stone_sinks() {
    let mut w = arena();
    for y in 200..300 {
        for x in 100..200 {
            w.grid.set_mat(x, y, WATER);
        }
    }
    for y in 150..300 {
        w.grid.set(99, y, cell(BEDROCK, 0));
        w.grid.set(200, y, cell(BEDROCK, 0));
    }
    let wood = block(&mut w, 125, 190, 14, 14, WOOD);
    let stone = block(&mut w, 170, 190, 14, 14, STONE);
    steps(&mut w, 500);
    let y = |s: usize| w.place(w.bodies[s].as_ref().unwrap()).y;
    assert!(y(wood) < 215.0, "wood at {}", y(wood));
    assert!(y(stone) > 285.0, "stone at {}", y(stone));
    // Pushed aside, not destroyed.
    assert!(count(&w.grid, WATER) > 9900, "{}", count(&w.grid, WATER));
}

#[test]
fn a_cut_splits_a_body_in_two() {
    let mut w = arena();
    let s = block(&mut w, 250, 280, 40, 12, WOOD);
    steps(&mut w, 2);
    for y in 260..300 {
        w.break_at(250, y, 2, 0.0, 0.0);
    }
    steps(&mut w, 3);
    assert_eq!(w.stats().0, 2);
    let sizes: Vec<usize> = w.bodies.iter().flatten().map(|b| b.count()).collect();
    assert!(sizes.iter().all(|n| (200..=245).contains(n)), "{sizes:?}");
    assert!(w.bodies[s].is_some(), "slots are reused");
}

#[test]
fn a_blow_too_weak_leaves_no_mark() {
    let mut w = arena();
    block(&mut w, 250, 280, 20, 20, STONE);
    w.grid.set(100, 299, cell(ROCK, 0));
    assert_eq!(w.carve(250.0, 280.0, 8.0, 2, 0.0, 0.0), 0);
    assert!(!w.break_at(100, 299, 2, 0.0, 0.0));
    assert!(w.carve(250.0, 280.0, 8.0, 3, 0.0, 0.0) > 150);
}

#[test]
fn walls_come_loose_when_nothing_holds_them() {
    let mut w = arena();
    // A slab on a beam hanging from the ceiling.
    for y in 20..60 {
        w.grid.set(300, y, cell(CHAIN, 0));
    }
    for y in 60..80 {
        for x in 285..316 {
            w.grid.set(x, y, cell(STONE, 3));
        }
    }
    steps(&mut w, 5);
    assert_eq!(w.stats().0, 0, "held up");
    w.break_at(300, 40, 1, 0.0, 0.0);
    steps(&mut w, 5);
    assert_eq!(w.stats().0, 1, "falls as one piece");
    assert_eq!(w.grid.mat(300, 22), CHAIN, "the stub above the cut stays");
    steps(&mut w, 200);
    assert!(w.bodies.iter().flatten().all(|b| w.place(b).y > 270.0));
}

#[test]
fn explosions_throw_and_break() {
    let mut w = arena();
    for y in 280..300 {
        for x in 200..300 {
            w.grid.set(x, y, cell(ROCK, 0));
        }
    }
    let s = block(&mut w, 285, 270, 14, 14, IRON);
    w.explode(250.0, 278.0, 30.0);
    w.step();
    assert!(count(&w.grid, ROCK) < 1700);
    assert!(w.velocity(s).0 > 10.0);
}

#[test]
fn full_of_bodies_still_works() {
    let mut w = arena();
    for i in 0..MAX_BODIES as i32 + 10 {
        w.add_body(8, 8, vec![cell(STONE, 5); 64], Place::at((40 + i % 40 * 11) as f32, (60 + i / 40 * 20) as f32), Vector::ZERO, 0.0, None);
    }
    assert_eq!(w.stats().0, MAX_BODIES);
    w.shatter(250.0, 90.0, 40.0, 3, 0.0, 0.0);
    steps(&mut w, 120);
    assert!(w.stats().0 <= MAX_BODIES);
}

// -------------------------------------------------------------------- the floor

#[test]
fn floors_are_whole_and_repeatable() {
    for seed in 0..200 {
        for depth in 1..=LAST_FLOOR {
            let f = Floor::new(seed, depth, FIRST);
            assert_ne!(f.start, f.exit);
            assert!(f.rooms.iter().all(|r| r.dist < i32::MAX), "every room can be reached");
            for (i, r) in f.rooms.iter().enumerate() {
                for (d, back, dx, dy) in [(LEFT, RIGHT, -1, 0), (RIGHT, LEFT, 1, 0), (UP, DOWN, 0, -1), (DOWN, UP, 0, 1)] {
                    if r.doors & d != 0 {
                        let to = f.room_at((r.x + dx) * ROOM_W, (r.y + dy) * ROOM_H).expect("doors lead somewhere");
                        assert!(f.rooms[to].doors & back != 0, "seed {seed} room {i}");
                    }
                }
            }
        }
    }
    let (a, b) = (Floor::new(9, 2, FIRST), Floor::new(9, 2, FIRST));
    let (cw, ch) = a.chunks();
    assert!((0..cw * ch).all(|i| a.paint(i % cw, i / cw) == b.paint(i % cw, i / cw)));
}

#[test]
fn only_nearby_chunks_are_loaded_and_changes_last() {
    let mut w = World::new(Floor::new(4, 2, FIRST));
    w.focus(300.0, 256.0);
    let slots = (SLOTS * SLOTS) as u32;
    assert_eq!(w.loaded_chunks, slots);
    // Small moves load nothing; one chunk over loads one column.
    w.focus(310.0, 256.0);
    assert_eq!(w.loaded_chunks, slots);
    let x = w.grid.x0;
    w.focus(364.0, 256.0);
    assert_eq!(w.grid.x0, x + CHUNK);
    assert_eq!(w.loaded_chunks, slots + SLOTS as u32);
    // Leave a mark, a body, and go.
    let s = {
        for x in 330..350 {
            for y in 240..260 {
                w.grid.set(x, y, 0);
            }
        }
        for x in 330..350 {
            w.grid.set(x, 259, cell(IRON, 0));
        }
        block(&mut w, 340, 250, 12, 8, BONE)
    };
    steps(&mut w, 90);
    let (at, near) = (w.place(w.bodies[s].as_ref().unwrap()), w.stats().0);
    let look = |w: &World| -> Vec<Mat> { (0..1600).map(|i| w.grid.mat(320 + i % 40, 230 + i / 40)).collect() };
    let before = look(&w);
    w.focus(1200.0, 256.0);
    assert_eq!(w.grid.mat(340, 259), BEDROCK, "gone from memory");
    assert!(w.saved_bytes() < 40_000, "{} bytes", w.saved_bytes());
    steps(&mut w, 60);
    w.focus(364.0, 256.0);
    assert_eq!(look(&w), before);
    assert_eq!(w.stats().0, near);
    assert!(w.bodies.iter().flatten().any(|b| (w.place(b).x - at.x).abs() < 0.01 && (w.place(b).y - at.y).abs() < 0.01));
}

#[test]
fn every_room_settles() {
    for seed in 0..3 {
        for depth in [1, 4] {
            let rooms: Vec<_> = Floor::new(seed, depth, FIRST).rooms.iter().map(|r| (r.x, r.y, r.theme)).collect();
            let mut w = World::new(Floor::new(seed, depth, FIRST));
            for (rx, ry, theme) in rooms {
                w.focus((rx * ROOM_W + 128) as f32, (ry * ROOM_H + 96) as f32);
                steps(&mut w, 200);
                assert!(w.grid.visited < 16_000, "seed {seed} {theme:?}: {} cells still busy", w.grid.visited);
                assert!(w.parts.len() < 40);
            }
        }
    }
}

// --------------------------------------------------------------------- the game

/// A run on the first floor by itself, with no world around it.
pub(crate) fn on_floor(seed: u32, class: Class) -> Run {
    Run::on(Floor::new(seed, 1, FIRST), class)
}

/// Waits for the arrival grace to run out, on level ground by the crates.
pub(crate) fn start(class: Class) -> Run {
    let mut r = on_floor(3, class);
    r.mobs.clear();
    for _ in 0..70 {
        r.tick(&Input::default());
    }
    r
}

#[test]
fn the_player_walks_jumps_and_climbs() {
    let mut r = start(Class::Sword);
    let (x, y) = (r.p.a.x, r.p.a.y);
    assert!(r.p.a.ground);
    for _ in 0..10 {
        r.tick(&Input { walk: 1, ..Default::default() });
    }
    assert!(r.p.a.x > x + 8.0);
    r.tick(&Input { jump: true, jump_held: true, ..Default::default() });
    let mut top = y;
    for _ in 0..60 {
        r.tick(&Input { jump_held: true, ..Default::default() });
        top = top.min(r.p.a.y);
    }
    assert!((35.0..60.0).contains(&(y - top)), "jumped {}", y - top);
    assert!(r.p.a.ground);
}

/// Swings at the ground and a crate; returns cells of rock dug, and whether the
/// crate came apart. (Its pieces may crumble or settle, so they don't count.)
fn hack(class: Class) -> (usize, bool) {
    let mut r = start(class);
    let (w, h, cells) = prop_cells(Prop::Crate, 1);
    let place = Place::at(r.p.a.x + 26.0, r.p.a.y + 14.0 - h as f32 / 2.0);
    let slot = r.world.bring_back(Dormant { place, w, h, cells, prop: Some(Prop::Crate), reach: w.max(h), plank: false, origin: None }).unwrap();
    let (x0, y0) = (r.p.a.x as i32 - 30, r.p.a.y as i32);
    let rock = |r: &Run| (0..100 * 40).filter(|i| matches!(r.world.grid.mat(x0 + i % 100, y0 + i / 100), ROCK | BRICK | STONE)).count();
    let n = rock(&r);
    let mut apart = false;
    for i in 0..240 {
        let (x, y) = r.p.a.mid();
        r.tick(&Input { walk: (i < 20) as i32, attack: true, aim: Some((x + 20.0, y + if i < 120 { 0.0 } else { 20.0 })), ..Default::default() });
        apart |= r.world.bodies[slot].as_ref().is_none_or(|b| b.prop.is_none());
    }
    (n - rock(&r), apart)
}

#[test]
fn each_class_breaks_what_it_should() {
    let (sword, dagger, hammer) = (hack(Class::Sword), hack(Class::Dagger), hack(Class::Hammer));
    assert_eq!((sword.0, dagger.0), (0, 0), "blades don't dig");
    let (spear, bow, pick) = (hack(Class::Spear), hack(Class::Bow), hack(Class::Pick));
    assert_eq!((spear.0, bow.0), (0, 0), "nor do points");
    assert!(pick.0 > 100, "picks do: {}", pick.0);
    assert!(hammer.0 > 100, "hammers do: {}", hammer.0);
    assert!(sword.1 && hammer.1, "crates come apart: {sword:?} {dagger:?} {hammer:?}");
}

pub(crate) fn foe(r: &mut Run, dx: f32) {
    let mut donor = (0..50).find_map(|s| on_floor(s, Class::Sword).mobs.into_iter().find(|m| m.kind == Foe::Skeleton && m.elite.is_none())).unwrap();
    donor.a = Actor::new(r.p.a.mid().0 + dx, r.p.a.y + 14.0, 8, 14);
    r.mobs.push(donor);
}

#[test]
fn blows_kill_and_the_dead_fall_to_pieces() {
    for class in CLASSES {
        let mut r = start(class);
        foe(&mut r, 14.0);
        (r.p.hp, r.p.max_hp) = (1e4, 1e4);
        let bones = |r: &Run| r.world.bodies.iter().flatten().filter(|b| b.cells.iter().any(|&c| c != 0 && (c >> 8) as Mat == BONE)).count();
        let before = bones(&r);
        let mut ticks = 0;
        while !r.mobs.is_empty() && ticks < 400 {
            let aim = r.mobs[0].a.mid();
            let walk = if (aim.0 - r.p.a.mid().0).abs() > 14.0 { (aim.0 - r.p.a.mid().0).signum() as i32 } else { 0 };
            r.tick(&Input { attack: true, aim: Some(aim), walk, ..Default::default() });
            ticks += 1;
        }
        assert_eq!(r.kills, 1, "{class:?} took too long");
        // At once: they may shatter where they land.
        assert!(bones(&r) > before, "{class:?} leaves bones");
    }
}

#[test]
fn falling_rubble_hurts() {
    let mut r = start(Class::Sword);
    foe(&mut r, -20.0);
    let hp = r.mobs[0].hp;
    let (x, y) = r.mobs[0].a.mid();
    block(&mut r.world, x as i32, y as i32 - 70, 16, 16, STONE);
    for _ in 0..60 {
        r.tick(&Input::default());
    }
    assert!(r.mobs.is_empty() || r.mobs[0].hp < hp - 10.0);
}

/// Plays until a floor is done, the bot dies, or it takes too long over one.
pub(crate) fn play(seed: u32, class: Class, floors: i32, immortal: bool) -> (Run, u32) {
    play_as(true, seed, class, floors, immortal)
}

pub(crate) fn play_as(sharp: bool, seed: u32, class: Class, floors: i32, immortal: bool) -> (Run, u32) {
    let mut r = Run::new(seed, class);
    let mut bot = crate::bot::Bot::new(sharp);
    let (mut t, mut on_floor, mut depth) = (0, 0, 0);
    while on_floor < 60 * 240 && !matches!(r.state, State::Dead | State::Won) {
        if r.tract().depth > floors {
            break;
        }
        bot.play(&mut r);
        if immortal {
            r.p.hp = r.p.max_hp;
        }
        t += 1;
        on_floor = if r.tract().depth == depth { on_floor + 1 } else { 0 };
        depth = r.tract().depth;
    }
    (r, t)
}

#[test]
fn the_dungeon_can_be_played_through() {
    // Bots do get lost now and then, but no class should make a habit of it.
    let through = |class: Class| {
        let mut lost = Vec::new();
        for seed in [0, 3, 5, 7] {
            let (r, t) = play(seed, class, 2, true);
            if r.tract().depth != 3 {
                lost.push((seed, r.room().map(|r| (r.x, r.y, r.theme)), r.boss().map(|m| m.hp)));
            } else {
                assert!(r.kills > 3, "{class:?} on {seed} after {}s", t / 60);
            }
        }
        println!("{class:?} got lost on {lost:?}");
        assert!(lost.len() <= 1, "{class:?} got lost on {lost:?}");
    };
    std::thread::scope(|s| {
        for class in CLASSES {
            s.spawn(move || through(class));
        }
    });
}

/// How many of `SEEDS` runs of each class lose their way on the first three
/// layers, and where, for telling whether a change makes that worse.
#[test]
#[ignore]
fn astray() {
    let seeds: u32 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(10);
    let left = std::sync::Mutex::new((0..seeds * CLASSES.len() as u32).collect::<Vec<_>>());
    std::thread::scope(|s| {
        for _ in 0..2 {
            s.spawn(|| {
                while let Some(i) = { let next = left.lock().unwrap().pop(); next } {
                    let (seed, class) = (i + 100, CLASSES[i as usize % CLASSES.len()]);
                    let (r, t) = play(seed, class, 2, true);
                    let at = if r.tract().depth > 2 { "through".into() } else { format!("LOST {:?} at {:?} in {:?}", r.tract(), r.p.a.cell(), r.room().map(|r| (r.theme, r.style))) };
                    println!("{seed} {class:?} {}s {at}", t / 60);
                }
            });
        }
    });
}

/// How bots fare, for tuning: run with `--ignored --nocapture`. For each class,
/// how each careless and each sharp run ended: the floor it died on, with `b`
/// for a boss and `t` for a trial, `L` and the floor for getting lost there, `W`
/// for a win, `+` for one that went on past the end. Unkillable runs then show where bots lose their way, and how
/// strong players get.
#[test]
#[ignore]
fn survey() {
    let seeds: u32 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(8);
    std::thread::scope(|s| {
        let ways = [(false, false), (true, false), (true, true)];
        // `LOST=1` for the unkillable as well.
        let ways = if std::env::var("LOST").is_ok() { &ways[..] } else { &ways[..2] };
        let runs: Vec<_> = ways
            .iter()
            .copied()
            .flat_map(|how| CLASSES.map(|c| (how, c)))
            .map(|((sharp, immortal), class)| {
                s.spawn(move || {
                    let (mut out, mut where_) = (String::new(), String::new());
                    let (mut time, mut depth, mut relics) = (0, 0, 0);
                    for seed in 0..seeds {
                        let (r, t) = play_as(sharp, seed * 2 + 1, class, LAST_FLOOR + 1, immortal);
                        (time, depth, relics) = (time + t / 60, depth + r.depth, relics + r.p.relics.len());
                        out += &match r.state {
                            State::Won => " W".to_string(),
                            _ if r.depth > LAST_FLOOR + 1 => " +".to_string(),
                            State::Dead => format!(" {}", if r.boss().is_some_and(|m| m.awake) { format!("{}b", r.depth) } else if r.trial.is_some() { format!("{}t", r.depth) } else { r.depth.to_string() }),
                            _ => format!(" L{}", r.depth),
                        };
                        if !matches!(r.state, State::Won | State::Dead) && r.depth <= LAST_FLOOR + 1 {
                            where_ += &format!("\n    {}: floor {} {:?} at {:?}, {:?}", seed * 2 + 1, r.depth, r.room().map(|r| (r.theme, r.style)), r.p.a.cell(), r.boss().map(|m| (m.a.cell(), m.act)));
                        }
                        if immortal {
                            where_ += &format!("\n    {}: level {} boons {} mods {} gold {} kills {} of {}", seed * 2 + 1, r.p.level, r.p.boons.len(), r.p.mods.len(), r.p.gold, r.kills, r.mobs.len());
                        }
                    }
                    let name = if immortal { "unkillable" } else if sharp { "sharp" } else { "careless" };
                    format!("{name:10} {class:?}:{out}  mean floor {:.1}, {}s, {relics} relics{where_}", depth as f32 / seeds as f32, time / seeds)
                })
            })
            .collect();
        for r in runs {
            println!("{}", r.join().unwrap());
        }
    });
}

/// The state of the game after each of a few minutes with a bot that cannot
/// die, boiled down to a number, for checking that a change made to be faster
/// changes nothing else. `SEEDS` and `MINS` set how much of it to do. Also how
/// many bodies and links there are, and how many are awake.
#[test]
#[ignore]
fn fingerprint() {
    let env = |k: &str, d: u32| std::env::var(k).ok().and_then(|s| s.parse().ok()).unwrap_or(d);
    for seed in 0..env("SEEDS", 7) {
        let mut r = Run::new(seed * 5 + 2, CLASSES[seed as usize % CLASSES.len()]);
        let mut bot = crate::bot::Bot::new(true);
        let (mut out, mut busy, mut t) = (String::new(), [0usize; 4], 0);
        'all: for _ in 0..env("MINS", 4) {
            for _ in 0..3600 {
                if matches!(r.state, State::Dead | State::Won) {
                    break 'all;
                }
                bot.play(&mut r);
                r.p.hp = r.p.max_hp;
                t += 1;
                let (n, awake) = r.world.stats();
                let links = r.world.chains.iter().flat_map(|c| &c.links).filter(|l| l.slot.is_none());
                let up = links.clone().filter(|l| !r.world.phys.bodies[l.rb].is_sleeping()).count();
                for (b, n) in busy.iter_mut().zip([n, awake, links.count(), up]) {
                    *b += n;
                }
            }
            let mut h = 0xCBF2_9CE4_8422_2325u64;
            let mut eat = |v: u32| h = (h ^ v as u64).wrapping_mul(0x100_0000_01B3);
            let g = &r.world.grid;
            (0..N * N).for_each(|i| eat(g.raw(g.x0 + i % N, g.y0 + i / N) as u32));
            let px = g.pixels().iter().fold(0u32, |a, p| a.rotate_left(5) ^ p);
            eat(px);
            for a in r.mobs.iter().map(|m| &m.a).chain([&r.p.a]) {
                [a.x, a.y, a.vx, a.vy].iter().for_each(|v| eat(v.to_bits()));
            }
            for b in r.world.bodies.iter().flatten() {
                [b.pose.x, b.pose.y, b.pose.sin].iter().for_each(|v| eat(v.to_bits()));
            }
            eat(r.kills as u32);
            out += &format!(" {h:016x}");
        }
        println!("{seed}: floor {}{out}  awake bodies {:.1} of {:.1}, links {:.1} of {:.1}", r.depth, busy[1] as f32 / t as f32, busy[0] as f32 / t as f32, busy[3] as f32 / t as f32, busy[2] as f32 / t as f32);
    }
}

/// Where a bot is stuck, as text: `TRACE=class,seed`, and as a picture if
/// `SHEET` names a folder.
#[test]
#[ignore]
fn trace() {
    let v: Vec<u32> = std::env::var("TRACE").unwrap().split(',').map(|s| s.parse().unwrap()).collect();
    let mut r = Run::new(v[1], CLASSES[v[0] as usize]);
    let mut bot = crate::bot::Bot::new(true);
    let (mut t, mut on_floor, mut depth) = (0, 0, 1);
    // All of a floor's last minute, or what comes from second `v[2]` on.
    let last = v.get(2).map_or(4, |d| *d as i32);
    while on_floor < 60 * 240 && !matches!(r.state, State::Dead | State::Won) && r.tract().depth <= last {
        (t, on_floor) = (t + 1, if r.tract().depth == depth { on_floor + 1 } else { 0 });
        depth = r.tract().depth;
        if r.state == State::Play && on_floor > 60 * 210 && t % 40 == 0 {
            println!("{t} at {:?} vy {:.0} ground {} wall {} room {:?} exit {:?} next {:?} {}", r.p.a.cell(), r.p.a.vy, r.p.a.ground, r.p.a.wall, r.room().map(|r| (r.x, r.y)), { let e = &r.world.floor.rooms[r.world.floor.exit]; (e.x, e.y) }, r.world.floor.room_at(r.p.a.cell().0, r.p.a.cell().1).and_then(|h| bot.next_room(&r, h)).map(|n| (r.world.floor.rooms[n].x, r.world.floor.rooms[n].y)), bot.tell());
        } else if on_floor > 60 * 210 && t % 40 == 0 {
            println!("{t} {:?}", r.state);
        }
        bot.play(&mut r);
        r.p.hp = r.p.max_hp;
    }
    println!("{}s floor {} {:?} {:?}", t / 60, r.depth, r.route, r.room().map(|r| (r.theme, r.style, r.x, r.y, r.doors)));
    if let Ok(dir) = std::env::var("SHEET") {
        crate::tests_rooms::snap(&r, &format!("{dir}/trace.ppm"), 500, 400);
    }
    let (px, py) = r.p.a.cell();
    for y in (py - 70..py + 70).step_by(4) {
        let line: String = (px - 130..px + 130).step_by(2).map(|x| {
            if (x - px - 3).abs() < 5 && (y - py - 7).abs() < 8 { return '@'; }
            let m = r.world.grid.mat(x, y);
            match info(m).kind { Kind::Empty | Kind::Gas => ' ', Kind::Liquid => '~', Kind::Powder => ':', Kind::Body => 'o', Kind::Solid if is_platform(m) => '=', _ => '#' }
        }).collect();
        println!("{y:5} {line}");
    }
}

/// What each floor costs, for tuning: health lost on it, in bars, by careless
/// and by sharp bots that cannot die, how long its boss lasts, and what its
/// trial costs.
#[test]
#[ignore]
fn toll() {
    let seeds: u32 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(4);
    // How far down: below the King, too, if it is asked for, and then only the sharp.
    let last: i32 = std::env::var("DEEP").ok().and_then(|s| s.parse().ok()).unwrap_or(LAST_FLOOR);
    const F: usize = LAST_FLOOR as usize * 2 + 1;
    for sharp in [false, true] {
        if last > LAST_FLOOR && !sharp {
            continue;
        }
        let mut all = [[0.0f32; 8]; F];
        std::thread::scope(|s| {
            let runs: Vec<_> = CLASSES
                .map(|class| {
                    s.spawn(move || {
                        let mut sum = [[0.0f32; 8]; F];
                        for seed in 0..seeds {
                            let mut r = Run::new(seed * 2 + 1, class);
                            let mut bot = crate::bot::Bot::new(sharp);
                            bot.deeper = last > LAST_FLOOR;
                            let mut on_floor = 0;
                            let mut depth = 1;
                            while on_floor < 60 * 200 && r.state != State::Won && r.depth <= last {
                                let d = r.depth as usize;
                                let boss = r.boss().is_some_and(|m| m.awake);
                                bot.play(&mut r);
                                let lost = (r.p.max_hp - r.p.hp).max(0.0) / r.p.max_hp;
                                // Hurt enough to act as if it were, but no more.
                                r.p.hp = r.p.max_hp;
                                sum[d][if boss { 1 } else if r.trial.is_some() { 6 } else { 0 }] += lost;
                                sum[d][7] += r.cues.contains(&Cue::Say("YOU HELD OUT. CHOOSE A RELIC")) as i32 as f32;
                                sum[d][2] += boss as i32 as f32 / 60.0;
                                on_floor = if r.depth == depth { on_floor + 1 } else { 0 };
                                if r.depth != depth || r.state == State::Won {
                                    sum[d][3] += 1.0;
                                    sum[d][4] += r.p.level as f32;
                                    sum[d][5] += r.p.boons.len() as f32 + r.p.mods.len() as f32;
                                }
                                depth = r.depth;
                            }
                        }
                        sum
                    })
                })
                .into_iter()
                .collect();
            for r in runs {
                for (a, b) in all.iter_mut().zip(r.join().unwrap()) {
                    a.iter_mut().zip(b).for_each(|(a, b)| *a += b);
                }
            }
        });
        println!("{}", if sharp { "sharp" } else { "careless" });
        for (d, a) in all.iter().enumerate().skip(1).take(last as usize) {
            let n = a[3].max(1.0);
            println!("  floor {d}: {:.2} bars, boss {:.2} bars in {:.0}s, trial {:.2} bars; level {:.1}, {:.1} upgrades ({} runs, {} trials)", a[0] / n, a[1] / n, a[2] / n, a[6] / a[7].max(1.0), a[4] / n, a[5] / n, a[3], a[7]);
        }
    }
}
