//! Tests of the world as a whole: its geography, the ways between its parts,
//! and what stays as it was while nobody is there.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::*;

const SEEDS: std::ops::Range<u32> = 0..40;

fn tracts(deep: i32) -> impl Iterator<Item = Tract> {
    (0..LANDS).flat_map(move |land| (0..=deep).map(move |depth| Tract { land, depth }))
}

#[test]
fn every_place_belongs_to_one_part_of_the_world() {
    for t in tracts(12) {
        let (x, y, w, h) = t.bounds();
        for (px, py) in [(x, y), (x + w - 1, y), (x, y + h - 1), (x + w - 1, y + h - 1)] {
            assert_eq!(Tract::at(px, py), Some(t));
        }
        assert_ne!(Tract::at(x, y + h), Some(t));
        assert_ne!(Tract::at(x + w, y), Some(t));
        assert_eq!(t.off(x + 5, y + 5, x + 9, y + 9), 0);
    }
    assert_eq!(Tract::at(-1, 50), None);
    assert_eq!(Tract::at(LANDS * WIDE * ROOM_W, 50), None);
}

#[test]
fn both_sides_of_a_way_agree_where_it_is() {
    for seed in SEEDS {
        for t in tracts(10) {
            let l = Lay::of(seed, t);
            assert!((0..WIDE).contains(&l.gate.col) && GATES.contains(&l.gate.x));
            if let Some(under) = t.beside(0, 1) {
                let u = Lay::of(seed, under);
                assert_eq!((u.from, u.crack), (l.gate, l.rift));
                assert!((u.from.col - u.gate.col).abs() >= 2, "{t:?}: straight through");
            }
            if let Some(next) = t.beside(1, 0) {
                assert_eq!(Lay::of(seed, next).left, l.right);
            } else {
                assert_eq!(l.right, None);
            }
            // A keeper's hall is in a corner, and nobody passes through it.
            if let Some(k) = l.keeper {
                assert!(l.gate.col == 0 || l.gate.col == WIDE - 1);
                let hall = if k == Foe::King { l.h - 2 } else { l.h - 1 };
                assert!([l.left, l.right].iter().flatten().all(|r| *r < hall));
            } else if t.depth > 0 {
                assert!(l.rift.is_some());
            }
        }
        assert_eq!(Lay::of(seed, Tract { land: HOME, depth: LAST_FLOOR }).keeper, Some(Foe::King));
        // No two of a kind side by side.
        for t in tracts(10) {
            let (a, b) = (t.keeper(seed), t.beside(1, 0).and_then(|n| n.keeper(seed)));
            assert!(a.is_none() || a != b, "{a:?} twice, {t:?} of {seed}");
        }
    }
}

/// Every cell of the way through a gate can be passed, as painted.
#[test]
fn gates_fissures_and_passages_line_up() {
    for seed in 0..6 {
        for t in tracts(8).filter(|t| t.depth > 0 || t.land % 3 == 0) {
            let f = Floor::of(seed, t).finish();
            let mat = |f: &Floor, x: i32, y: i32| f.paint(x.div_euclid(CHUNK), y.div_euclid(CHUNK))[(y.rem_euclid(CHUNK) * CHUNK + x.rem_euclid(CHUNK)) as usize];
            let free = |m: Mat| info(m).kind != Kind::Solid || is_platform(m);
            let under = Floor::of(seed, t.beside(0, 1).unwrap()).finish();
            let (gx, gy) = f.exit_pos();
            let seam = under.bounds().1;
            let column = |f: &Floor, x: i32, a: i32, b: i32| (a..b).all(|y| free(mat(f, x, y)) || f.sealed && (y - gy - 3) / 4 == 0);
            for x in [gx - 17, gx, gx + 17] {
                assert!(column(&f, x, gy, seam) && column(&under, x, seam, seam + 100), "{t:?} of {seed}: the gate at {x}");
            }
            if let Some((x, y)) = f.well {
                assert!(column(&f, x, y, seam) && column(&under, x, seam, seam + 50), "{t:?} of {seed}: the fissure");
            }
            if let Some(row) = f.lay.right {
                let next = Floor::of(seed, t.beside(1, 0).unwrap()).finish();
                let (x, y) = (next.bounds().0, f.bounds().1 + row * ROOM_H + FLOOR - 6);
                for x in x - 12..x + 12 {
                    assert!(free(mat(if x < next.bounds().0 { &f } else { &next }, x, y)), "{t:?} of {seed}: the passage at {x}");
                }
            }
        }
    }
}

fn put(r: &mut Run, x: i32, y: i32) {
    r.p.a = Actor::new(x as f32, y as f32, 8, 14);
    r.land();
}

fn wait(r: &mut Run, n: i32) {
    for _ in 0..n {
        r.p.hp = r.p.max_hp;
        r.tick(&Input::default());
    }
}

#[test]
fn one_can_fall_from_the_grass_into_the_dungeon_and_climb_back() {
    let mut r = Run::new(5, Class::Sword);
    assert_eq!((r.tract(), r.depth), (Tract::START, 1));
    let (x, y) = r.world.floor.exit_pos();
    put(&mut r, x, y);
    let mut n = 0;
    while r.tract().depth == 0 {
        r.tick(&Input { down: true, ..Default::default() });
        n += 1;
        assert!(n < 400, "stuck at {:?}", r.p.a.mid());
    }
    wait(&mut r, 90);
    assert_eq!(r.tract(), Tract { land: HOME, depth: 1 });
    assert!(r.sites.iter().any(|s| s.kind == SiteKind::Waystone));
    // Up the rungs again.
    for t in 0..900 {
        let dx = x as f32 - r.p.a.mid().0;
        r.p.hp = r.p.max_hp;
        r.mobs.clear();
        r.tick(&Input { walk: if dx.abs() > 3.0 { dx.signum() as i32 } else { 0 }, jump: t % 3 == 0, jump_held: true, up: true, ..Default::default() });
        if r.tract().depth == 0 && r.p.a.ground && r.p.a.y < y as f32 {
            return;
        }
    }
    panic!("no way up: at {:?}", r.p.a.mid());
}

#[test]
fn what_is_left_behind_stays_as_it_was() {
    let t = Tract { land: HOME, depth: 2 };
    let mut r = Run::start(World::open(9, t), Class::Sword);
    let (x, y) = r.world.floor.start_pos();
    wait(&mut r, 30);
    // A hole in the wall, a foe with a scratch, a site used, a coin dropped.
    let hole = (x + 40, y + 6);
    for i in 0..60 {
        r.world.grid.set(hole.0 + i % 10, hole.1 + i / 10, 0);
    }
    r.mobs.retain(|m| m.kind != Foe::Mimic);
    r.mobs.truncate(4);
    r.mobs[0].hp = 3.0;
    let kinds: Vec<Foe> = r.mobs.iter().map(|m| m.kind).collect();
    r.sites[0].used = true;
    let used = (r.sites[0].x, r.sites[0].y);
    r.loot.clear();
    let props = r.world.stats().0;
    // Off to the far side of the world, and back.
    for land in [HOME + 2, HOME] {
        let to = Floor::of(9, Tract { land, depth: 2 }).finish().start_pos();
        put(&mut r, to.0, to.1);
        wait(&mut r, 5);
        assert_eq!(r.tract().land, land);
        if land != HOME {
            assert!(r.away.contains_key(&t) && !r.live.contains(&t));
            assert!(r.sites.iter().all(|s| (s.x, s.y) != used));
        }
    }
    wait(&mut r, 5);
    assert!((0..60).all(|i| r.world.grid.mat(hole.0 + i % 10, hole.1 + i / 10) != ROCK), "the hole is still there");
    let mut now: Vec<Foe> = r.mobs.iter().map(|m| m.kind).collect();
    let mut was = kinds.clone();
    now.sort_by_key(|k| *k as i32);
    was.sort_by_key(|k| *k as i32);
    assert_eq!(now, was);
    assert!(r.mobs.iter().any(|m| m.hp <= 4.0) && r.loot.is_empty());
    assert!(r.sites.iter().any(|s| (s.x, s.y) == used && s.used));
    assert!(r.world.stats().0.abs_diff(props) < 6, "{props} things, now {}", r.world.stats().0);
}

#[test]
fn a_keeper_seals_the_gate_until_it_falls() {
    let t = Tract { land: HOME, depth: 1 };
    let mut r = Run::start(World::open(4, t), Class::Sword);
    let (x, y) = r.world.floor.exit_pos();
    put(&mut r, x, y);
    let shut = |r: &Run| (x - 18..x + 18).filter(|&x| r.world.grid.mat(x, y + 4) == BEDROCK).count();
    r.p.max_hp = 1e6;
    r.p.hp = 1e6;
    wait(&mut r, 40);
    assert!(!r.exit_open() && shut(&r) == 36);
    r.mobs.retain(|m| !m.kind.is_boss());
    wait(&mut r, 40);
    assert!(r.exit_open() && shut(&r) == 0);
    assert!(r.charts[&t].open);
    // For good, also after a long way round.
    for land in [HOME + 2, HOME] {
        let to = Floor::of(4, Tract { land, depth: 1 }).finish().exit_pos();
        put(&mut r, to.0, to.1);
        wait(&mut r, 20);
    }
    assert!(r.exit_open() && shut(&r) == 0);
}

#[test]
fn waystones_that_are_lit_lead_to_each_other() {
    let mut r = Run::new(5, Class::Sword);
    let touch = |r: &mut Run| {
        let s = r.sites.iter().find(|s| s.kind == SiteKind::Waystone).copied().unwrap();
        put(r, s.x, s.y);
        r.mobs.clear();
        r.tick(&Input { enter: true, ..Default::default() });
    };
    touch(&mut r);
    assert_eq!(r.state, State::Play, "nowhere to go yet");
    let deep = Tract { land: HOME, depth: 2 };
    let (x, y) = Floor::of(5, deep).finish().start_pos();
    put(&mut r, x, y);
    assert_eq!((r.tract(), r.p.picks), (deep, 1), "a boon for going down");
    touch(&mut r);
    assert!(matches!(r.state, State::Choose(Pick { why: Why::Boon, .. })));
    assert!(r.choose(0));
    r.tick(&Input { enter: true, ..Default::default() });
    assert_eq!(r.state, State::Map);
    assert!(!r.travel(Tract { land: 0, depth: 0 }), "never been there");
    assert!(r.travel(Tract::START));
    assert_eq!((r.tract(), r.state, r.p.picks), (Tract::START, State::Play, 0));
    wait(&mut r, 5);
    assert!(r.p.a.mid().0 > 0.0 && r.world.grid.inside(r.p.a.x as i32, r.p.a.y as i32));
}

#[test]
fn what_lies_around_is_ready_before_one_gets_there() {
    let mut r = Run::new(8, Class::Sword);
    wait(&mut r, 600);
    let here = r.tract();
    for k in 0..9 {
        if let Some(t) = here.beside(k % 3 - 1, k / 3 - 1) {
            assert!(r.world.has(t), "{t:?}");
        }
    }
    assert!(r.world.around.len() < 12);
}

#[test]
fn one_can_dig_from_layer_to_layer_except_past_a_keeper() {
    let (mut dug, mut kept) = (0, 0);
    for (seed, land, depth) in (0..6).flat_map(|s| (1..5).map(move |d| (s, s as i32 % LANDS, d))) {
        let t = Tract { land, depth };
        let f = Floor::of(seed, t).finish();
        let (x0, y0, w, h) = t.bounds();
        // The last rows of cells, along the bottom but for the ends.
        let y = y0 + h - 3;
        let rock = (1..w / CHUNK - 1).filter(|c| {
            let m = f.paint(x0 / CHUNK + c, y.div_euclid(CHUNK));
            m[(y.rem_euclid(CHUNK) * CHUNK) as usize..][..CHUNK as usize].contains(&BEDROCK)
        });
        if t.keeper(seed).is_some() {
            assert!(rock.count() > 18, "a way round the keeper of {t:?} in {seed}");
            kept += 1;
        } else {
            assert_eq!(rock.count(), 0, "{t:?} in {seed}");
            dug += 1;
        }
    }
    assert!(dug > 3 && kept > 3);
}

#[test]
fn no_rock_comes_down_on_the_way_between_layers() {
    let (seed, t) = (0..200).flat_map(|s| tracts(4).map(move |t| (s, t))).find(|(s, t)| t.depth > 1 && t.route(*s).twist == Twist::Quake && t.keeper(*s).is_none()).unwrap();
    let mut r = Run::start(World::open(seed, t), Class::Sword);
    r.p.hp = 1e6;
    r.p.max_hp = 1e6;
    let (x, y) = r.world.floor.exit_pos();
    r.p.a = Actor::new(x as f32 + 50.0, y as f32, 8, 14);
    r.land();
    let mut fell = 0;
    for _ in 0..60 * 90 {
        r.tick(&Input::default());
        r.p.a.x = x as f32 + 46.0;
        for o in r.hunt.omens.iter().filter(|o| o.0 == Omen::Fall) {
            assert!((o.1 - x as f32).abs() > 30.0, "at {}, and the way down is at {x}", o.1);
            fell += 1;
        }
    }
    assert!(fell > 0, "nothing came down at all");
}
