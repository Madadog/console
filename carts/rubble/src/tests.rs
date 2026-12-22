//! Tests that run natively: `cargo test -p rubble --lib --target <host>`.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;

fn count(g: &Grid, m: Mat) -> usize {
    (0..N * N).filter(|i| g.mat(g.x0 + i % N, g.y0 + i / N) == m).count()
}

/// An empty box with a bedrock floor at y = 300, and nothing in it.
fn arena() -> World {
    let mut f = Floor::new(1, 1, false);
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

fn block(w: &mut World, x: i32, y: i32, bw: i32, bh: i32, m: Mat) -> usize {
    w.add_body(bw, bh, vec![cell(m, 5); (bw * bh) as usize], Place::at(x as f32, y as f32), Vector::ZERO, 0.0, None).unwrap()
}

fn steps(w: &mut World, n: u32) {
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
            let f = Floor::new(seed, depth, depth == LAST_FLOOR);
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
    let (a, b) = (Floor::new(9, 2, false), Floor::new(9, 2, false));
    let (cw, ch) = a.chunks();
    assert!((0..cw * ch).all(|i| a.paint(i % cw, i / cw) == b.paint(i % cw, i / cw)));
}

#[test]
fn only_nearby_chunks_are_loaded_and_changes_last() {
    let mut w = World::new(Floor::new(4, 2, false));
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
            let rooms: Vec<_> = Floor::new(seed, depth, depth == 4).rooms.iter().map(|r| (r.x, r.y, r.theme)).collect();
            let mut w = World::new(Floor::new(seed, depth, depth == 4));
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

/// Waits for the arrival grace to run out, on level ground by the crates.
fn start(class: Class) -> Run {
    let mut r = Run::new(3, class);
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

/// Swings at the ground and the crates; returns cells of rock dug and pieces
/// of crate made.
fn hack(class: Class) -> (usize, usize) {
    let mut r = start(class);
    let (x0, y0) = (r.p.a.x as i32 - 30, r.p.a.y as i32);
    let rock = |r: &Run| (0..100 * 40).filter(|i| matches!(r.world.grid.mat(x0 + i % 100, y0 + i / 100), ROCK | BRICK)).count();
    let (n, b) = (rock(&r), r.world.stats().0);
    for i in 0..240 {
        let (x, y) = r.p.a.mid();
        r.tick(&Input { walk: (i < 20) as i32, attack: true, aim: Some((x + 20.0, y + if i < 120 { 0.0 } else { 20.0 })), ..Default::default() });
    }
    (n - rock(&r), r.world.stats().0 - b)
}

#[test]
fn each_class_breaks_what_it_should() {
    let (sword, dagger, hammer) = (hack(Class::Sword), hack(Class::Dagger), hack(Class::Hammer));
    assert_eq!((sword.0, dagger.0), (0, 0), "blades don't dig");
    assert!(hammer.0 > 100, "hammers do: {}", hammer.0);
    assert!(sword.1 >= 1 && hammer.1 >= 1, "crates come apart: {sword:?} {dagger:?} {hammer:?}");
}

fn foe(r: &mut Run, dx: f32) {
    let mut donor = (0..50).find_map(|s| Run::new(s, Class::Sword).mobs.into_iter().find(|m| m.kind == Foe::Skeleton)).unwrap();
    donor.a = Actor::new(r.p.a.mid().0 + dx, r.p.a.y + 14.0, 8, 14);
    r.mobs.push(donor);
}

#[test]
fn blows_kill_and_the_dead_fall_to_pieces() {
    for class in CLASSES {
        let mut r = start(class);
        foe(&mut r, 14.0);
        let bodies = r.world.stats().0;
        let mut ticks = 0;
        while !r.mobs.is_empty() && ticks < 400 {
            let aim = r.mobs[0].a.mid();
            let walk = if (aim.0 - r.p.a.mid().0).abs() > 14.0 { (aim.0 - r.p.a.mid().0).signum() as i32 } else { 0 };
            r.tick(&Input { attack: true, aim: Some(aim), walk, ..Default::default() });
            ticks += 1;
        }
        assert_eq!(r.kills, 1, "{class:?} took too long");
        r.tick(&Input::default());
        r.tick(&Input::default());
        assert!(r.world.stats().0 > bodies, "{class:?} leaves bones");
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

// ------------------------------------------------------------------------- a bot

/// Finds its way to the exit room by room, fighting what comes near.
struct Bot {
    last: (i32, i32),
    stuck: i32,
    lower: i32,
}

impl Bot {
    fn think(&mut self, r: &Run, t: u32) -> Input {
        let f = &r.world.floor;
        let (x, y) = r.p.a.mid();
        let mut i = Input::default();
        let here = f.room_at(x as i32, y as i32).unwrap_or(f.start);
        // The next room on the way, by walking back from the exit.
        let mut from = vec![usize::MAX; f.rooms.len()];
        from[f.exit] = f.exit;
        let mut q = vec![(f.exit, 0u8)];
        let mut k = 0;
        while k < q.len() {
            let at = q[k].0;
            k += 1;
            let room = &f.rooms[at];
            for (d, dx, dy) in [(LEFT, -1, 0), (RIGHT, 1, 0), (UP, 0, -1), (DOWN, 0, 1)] {
                if room.doors & d != 0 {
                    let to = f.room_at((room.x + dx) * ROOM_W, (room.y + dy) * ROOM_H).unwrap();
                    if from[to] == usize::MAX {
                        from[to] = at;
                        q.push((to, d));
                    }
                }
            }
        }
        let (room, next) = (&f.rooms[here], &f.rooms[from[here]]);
        let shaft = (room.x * ROOM_W + 128) as f32;
        let (dx, dy) = (next.x - room.x, next.y - room.y);
        let mut want = if here == f.exit { f.exit_pos().0 as f32 } else if dx != 0 { x + dx as f32 * 50.0 } else { shaft };
        let floor = (room.y * ROOM_H + FLOOR) as f32;
        // Down the shaft: on the way below, or not yet out of the ceiling.
        let high = floor - y;
        if high > 42.0 && r.p.a.wall != 0 {
            self.lower = 60;
        }
        self.lower -= 1;
        if dy > 0 || (dy == 0 && (self.lower > 0 || (high > 100.0 && (x - shaft).abs() < 21.0))) {
            want = shaft;
            i.down = (x - shaft).abs() < 6.0;
        }
        if dy < 0 && (x - shaft).abs() < 12.0 {
            i.jump = r.p.a.ground;
        }
        // Still in the shaft under the room's floor: climb out onto it first.
        if dy == 0 && y > floor + 4.0 {
            i.jump = r.p.a.ground;
            want = if (y - floor) > 10.0 { shaft } else { want };
        }
        i.jump_held = true;
        if let Some(m) = r.mobs.iter().filter(|m| m.awake).min_by_key(|m| ((m.a.mid().0 - x).hypot(m.a.mid().1 - y)) as i32) {
            let (mx, my) = m.a.mid();
            let d = (mx - x).hypot(my - y);
            if d < r.p.class.stats().reach + 10.0 {
                i.aim = Some((mx, my));
                i.attack = true;
                i.dodge = m.act == Act::Wind && m.t > 14;
                i.down = false;
                if !r.exit_open() || m.kind != Foe::Warden {
                    want = mx - (mx - x).signum() * 10.0;
                }
            } else if d < 90.0 && (my - y).abs() < 20.0 {
                i.special = true;
                i.aim = Some((mx, my));
            } else if !r.exit_open() && here == f.exit && m.kind == Foe::Warden {
                want = mx;
            }
        }
        if (want - x).abs() > if i.down { 6.0 } else { 3.0 } {
            i.walk = (want - x).signum() as i32;
        }
        // Not getting anywhere: jump, then hack.
        let at = (x as i32 / 10, y as i32 / 10);
        self.stuck = if at == self.last { self.stuck + 1 } else { 0 };
        self.last = at;
        if self.stuck > 12 {
            i.jump |= t % 24 == 0 && r.p.a.ground;
            i.attack |= self.stuck > 40;
            if self.stuck > 160 {
                i.walk = if t / 40 % 2 == 0 { 1 } else { -1 };
            }
        }
        if (r.p.a.wet > 0 || r.p.a.hot > 0) && t % 10 == 0 {
            i.jump = true;
        }
        i.enter = r.at_exit();
        i
    }
}

/// Plays until the end of `floors` floors, death, or giving up.
fn play(seed: u32, class: Class, floors: i32, immortal: bool) -> (Run, u32) {
    let mut r = Run::new(seed, class);
    let mut bot = Bot { last: (0, 0), stuck: 0, lower: 0 };
    let mut t = 0;
    let mut on_floor = 0;
    while on_floor < 60 * 100 {
        t += 1;
        on_floor += 1;
        match r.state {
            State::Play => {
                let i = bot.think(&r, t);
                r.tick(&i);
                if immortal {
                    r.p.hp = r.p.max_hp;
                }
            }
            State::Choose(_) if r.depth == floors => break,
            State::Choose(_) => {
                r.choose(0);
                on_floor = 0;
            }
            _ => break,
        }
    }
    (r, t)
}

#[test]
fn the_dungeon_can_be_played_through() {
    for class in CLASSES {
        for seed in [0, 3] {
            let (r, t) = play(seed, class, 2, true);
            assert!(r.depth == 2, "{class:?} on {seed} is still in {:?} after {}s", r.room().map(|r| (r.x, r.y, r.theme)), t / 60);
            assert!(r.kills > 3);
        }
    }
}

/// How bots fare on their own, for tuning: run with `--ignored --nocapture`.
#[test]
#[ignore]
fn survey() {
    for class in CLASSES {
        for seed in 0..6 {
            let (r, t) = play(seed, class, LAST_FLOOR, false);
            println!("{class:?} {seed}: floor {} {:?} hp {:.0} kills {} gold {} {}s", r.depth, r.state, r.p.hp, r.kills, r.p.gold, t / 60);
        }
    }
}
