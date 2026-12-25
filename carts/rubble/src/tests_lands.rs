//! Tests of the open country: that it can be walked from end to end, that what
//! stands there is where it says.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::lands::*;
use crate::tests::*;
use crate::tests_rooms::Reach;
use crate::world::*;

/// The cells of a whole land, and where its corner is.
struct Whole {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    px: Vec<Mat>,
}

impl Whole {
    fn of(f: &Floor) -> Whole {
        let (x, y, w, h) = f.bounds();
        let mut px = vec![EMPTY; (w * h) as usize];
        for (cx, cy) in (0..w / CHUNK).flat_map(|cx| (0..h / CHUNK).map(move |cy| (cx, cy))) {
            for (i, m) in f.paint(cx + x / CHUNK, cy + y / CHUNK).into_iter().enumerate() {
                px[((cy * CHUNK + i as i32 / CHUNK) * w + cx * CHUNK + i as i32 % CHUNK) as usize] = m;
            }
        }
        Whole { x, y, w, h, px }
    }

    fn mat(&self, x: i32, y: i32) -> Mat {
        let (x, y) = (x - self.x, y - self.y);
        if (0..self.w).contains(&x) && (0..self.h).contains(&y) { self.px[(y * self.w + x) as usize] } else { BEDROCK }
    }

    /// Whether anyone is stopped by what is there, from any side.
    fn stops(&self, x: i32, y: i32) -> bool {
        let m = self.mat(x, y);
        matches!(info(m).kind, Kind::Solid | Kind::Powder) && !is_platform(m)
    }
}

/// Draws whole lands as painted, for looking at: run with
/// `VISTA=folder WHAT=seed:land,.. cargo test vista -- --ignored`.
#[test]
#[ignore]
fn vista() {
    let dir = std::env::var("VISTA").unwrap();
    for item in std::env::var("WHAT").unwrap().split(',') {
        let v: Vec<i32> = item.split(':').map(|v| v.parse().unwrap()).collect();
        let f = Floor::of(v[0] as u32, Tract { land: v[1], depth: 0 }).finish();
        let all = Whole::of(&f);
        let mut px: Vec<[u8; 3]> = (0..all.w * all.h)
            .map(|i| {
                let (x, y) = (all.x + i % all.w, all.y + i / all.w);
                let m = all.mat(x, y);
                let p = color(m, shade(m, x, y)).to_le_bytes();
                if m == EMPTY { [132, 172, 214] } else { [p[0], p[1], p[2]] }
            })
            .collect();
        let mut boxed = |x: i32, y: i32, w: i32, h: i32, c: [u8; 3]| {
            for i in 0..w * h {
                let (xx, yy) = (x - all.x + i % w, y - all.y + i / w);
                if (0..all.w).contains(&xx) && (0..all.h).contains(&yy) {
                    px[(yy * all.w + xx) as usize] = c;
                }
            }
        };
        for &(t, x, y) in f.rooms.iter().flat_map(|r| &r.things) {
            match t {
                Thing::Prop(p) => {
                    let (w, h, cells) = crate::props::prop_cells(p, x as u32);
                    for (i, c) in cells.iter().enumerate().filter(|(_, c)| **c != 0) {
                        let p = color((c >> 8) as Mat, *c as u8).to_le_bytes();
                        boxed(x - w / 2 + i as i32 % w, y - h + i as i32 / w, 1, 1, [p[0], p[1], p[2]]);
                    }
                }
                Thing::Site(_) => boxed(x - 6, y - 20, 12, 20, [255, 0, 255]),
                Thing::Torch => boxed(x - 1, y - 2, 3, 4, [255, 200, 60]),
                Thing::Chain(len, _) => boxed(x, y, 1, len, [60, 60, 70]),
                Thing::Bridge(w) => boxed(x, y, w, 3, [120, 80, 50]),
                _ => boxed(x - 2, y - 5, 5, 5, [0, 255, 200]),
            }
        }
        for l in lots(&f.lay) {
            boxed(l.x - l.half, 300 + l.what as i32 * 3, 2 * l.half, 2, [255, 255, 255]);
        }
        let mut out = format!("P6 {} {} 255\n", all.w, all.h).into_bytes();
        out.extend(px.iter().flatten());
        std::fs::write(format!("{dir}/{}-{}.ppm", v[0], v[1]), out).unwrap();
        println!("{item}: {:?}", lots(&f.lay).iter().map(|l| (l.what, l.x - all.x, l.y)).collect::<Vec<_>>());
    }
}

const SEEDS: std::ops::Range<u32> = 0..4;

fn land(seed: u32, land: i32) -> Floor {
    Floor::of(seed, Tract { land, depth: 0 }).finish()
}

/// Runs a check on every land of some seeds, on several threads.
fn all_over(seeds: std::ops::Range<u32>, check: impl Fn(u32, &Floor) + Sync) {
    std::thread::scope(|s| {
        for part in 0..LANDS {
            let (seeds, check) = (seeds.clone(), &check);
            s.spawn(move || seeds.for_each(|seed| check(seed, &land(seed, part))));
        }
    });
}

/// The first row of ground in a column, below what grows and what was built.
fn top(f: &Floor, x: i32) -> i32 {
    Ground::of(&f.lay).top(x)
}

fn crossable(seed: u32, f: &Floor) {
    let (x0, y0, w, _) = f.bounds();
    let (tag, all) = (format!("{:?} of {seed}", f.lay.tract.place()), Whole::of(f));
    // Just inside of either end, or of the cliffs there.
    let (a, b) = (if f.lay.tract.land == 0 { 110 } else { 30 }, w - if f.lay.tract.land == LANDS - 1 { 110 } else { 30 });
    let ends = [(a, top(f, x0 + a) - y0), (b, top(f, x0 + b) - y0)];
    let (start, exit) = (f.start_pos(), f.exit_pos());
    let (start, exit) = ((start.0 - x0, start.1 - y0), (exit.0 - x0, exit.1 - y0));
    let from = Reach::from(f, start.0, start.1);
    for e in ends {
        assert!(from.stands(e.0, e.1), "{tag}: no way from the waystone to {e:?}");
    }
    assert!(from.stands(exit.0, exit.1), "{tag}: no way down");
    // Whatever one can get to, one can get back from.
    let mut back = vec![ends[0], ends[1], exit];
    let things = f.rooms.iter().flat_map(|r| &r.things);
    for &(t, x, y) in things.filter(|t| matches!(t.0, Thing::Site(_) | Thing::Prop(_) | Thing::Potion | Thing::Tool(_))) {
        let at = (x - x0, y - y0);
        if from.stands(at.0, at.1) {
            back.push(at);
        } else if matches!(t, Thing::Site(k) if k != SiteKind::Cache) {
            panic!("{tag}: no way to {t:?} at {at:?}");
        }
    }
    back.extend(lots(&f.lay).iter().map(|l| (l.x - x0, l.y - y0)).filter(|l| from.stands(l.0, l.1)));
    let mut near: Vec<(i32, i32)> = Vec::new();
    for at in back {
        if near.iter().any(|n| (n.0 - at.0).abs() < 24 && (n.1 - at.1).abs() < 12) {
            continue;
        }
        near.push(at);
        // As close to it as there is room to stand.
        let free = |x: i32, y: i32| (0..10 * 16).all(|i| !all.stops(x0 + x - 6 + i % 10, y0 + y - 16 + i / 10));
        let near = (0..200).map(|i| (at.0 + [0, 4, -4, 8, -8, 12, -12, 16][i as usize % 8], at.1 - i / 8)).find(|p| free(p.0, p.1));
        let from = near.unwrap_or_else(|| panic!("{tag}: no room at {at:?}"));
        assert!(Reach::from(f, from.0, from.1).stands(start.0, start.1), "{tag}: no way back from {at:?} by {from:?} to {start:?}");
    }
}

#[test]
fn every_land_can_be_crossed_and_nothing_in_it_is_a_trap() {
    all_over(SEEDS, crossable);
}

/// The same for many more: `cargo test many_lands -- --ignored`.
#[test]
#[ignore]
fn many_lands_can_be_crossed() {
    let from: u32 = std::env::var("FROM").map_or(4, |v| v.parse().unwrap());
    all_over(from..from + 12, crossable);
}

#[test]
fn neighbouring_lands_meet_without_a_step() {
    for seed in 0..12 {
        for l in 1..LANDS {
            let (a, b) = (land(seed, l - 1), land(seed, l));
            let x = b.bounds().0;
            assert!((-3..3).all(|d| (top(&a, x + d) - top(&b, x + d)).abs() <= 1), "{l} of {seed}: they don't agree");
            assert!((x - 130..x + 130).all(|x| (top(&a, x) - top(&a, x + 1)).abs() <= 5), "{l} of {seed}: a cliff at the border");
        }
    }
}

#[test]
fn whatever_lies_about_stands_on_something() {
    all_over(0..3, |seed, f| {
        let all = Whole::of(f);
        let there = |x: i32, y: i32| matches!(info(all.mat(x, y)).kind, Kind::Solid | Kind::Powder) && !is_plant(all.mat(x, y));
        for &(t, x, y) in f.rooms.iter().flat_map(|r| &r.things) {
            let Thing::Prop(p) = t else { continue };
            let (w, h) = crate::props::prop_size(p);
            let (x0, tag) = (x - w / 2, format!("{t:?} at {x} {y} in {:?} of {seed}", f.lay.tract.place()));
            assert!((x0..x0 + w).all(|x| (y - h..y).all(|y| !all.stops(x, y))), "{tag} is stuck");
            // It may have a corner in the air, on a slope.
            let under = |d: i32| (x0..x0 + w).filter(|&x| there(x, y + d)).count();
            assert!((0..5).any(|d| under(d) > 0), "{tag} hangs in the air");
        }
    });
}

#[test]
fn villagers_have_room_to_stand() {
    for seed in 0..12 {
        let f = land(seed, HOME);
        let all = Whole::of(&f);
        let spots = doorsteps(&f.lay);
        assert!((4..=6).contains(&spots.len()));
        for &(x, y) in &spots {
            assert!((x - 5..x + 5).all(|x| all.stops(x, y) && (y - 16..y).all(|y| !all.stops(x, y))), "{seed}: {x} {y}");
        }
        assert!(spots.iter().all(|a| spots.iter().filter(|b| (a.0 - b.0).abs() < 20).count() == 1));
        assert!(doorsteps(&land(seed, HOME + 1).lay).is_empty());
    }
}

// ------------------------------------------------------------------- materials

#[test]
fn snow_melts_into_water() {
    let mut w = arena();
    for i in 0..40 * 6 {
        w.grid.set_mat(200 + i % 40, 294 + i / 40, FIRN);
    }
    steps(&mut w, 300);
    assert_eq!(count(&w.grid, FIRN), 240, "not by itself");
    (0..40).for_each(|i| w.grid.set_mat(200 + i, 292, LAVA));
    let mut wet = 0;
    for _ in 0..600 {
        w.step();
        wet = wet.max(count(&w.grid, WATER) + count(&w.grid, STEAM));
    }
    assert!(count(&w.grid, FIRN) < 200 && wet > 10, "{} left, {wet} wet", count(&w.grid, FIRN));
}

#[test]
fn fire_runs_through_a_field() {
    let mut w = arena();
    for i in 0..200 * 6 {
        w.grid.set_mat(200 + i % 200, 294 + i / 200, GRASS);
    }
    (0..20).for_each(|i| w.grid.set_mat(199 - i % 2, 299 - i / 2, FIRE));
    steps(&mut w, 1500);
    assert!(count(&w.grid, GRASS) < 400, "{} blades left", count(&w.grid, GRASS));
}

/// Nothing moves in a land that nobody has touched: no sand slides, no water
/// runs, no tree falls.
#[test]
fn lands_are_at_rest() {
    std::thread::scope(|s| {
        for part in 0..LANDS {
            s.spawn(move || {
                let mut w = World::open(3, Tract { land: part, depth: 0 });
                let (x0, _, span, _) = w.floor.bounds();
                for x in (x0 + 200..x0 + span - 200).step_by(300) {
                    let y = Ground::of(&w.floor.lay).top(x);
                    w.focus(x as f32, y as f32);
                    let (wood, leaves) = (count(&w.grid, TRUNK), count(&w.grid, LEAF));
                    steps(&mut w, 240);
                    assert!(w.grid.visited < 6000, "{part}: {} cells still move at {x}", w.grid.visited);
                    assert!(count(&w.grid, TRUNK) + 5 >= wood && count(&w.grid, LEAF) + 60 >= leaves, "{part}: something fell at {x}");
                }
            });
        }
    });
}
