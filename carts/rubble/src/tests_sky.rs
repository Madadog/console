//! Tests of the sky: the clock, the weather, and what it does to the world.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::sky::{self, *};
use crate::world::World;

/// The first tick at which a land has this weather in full, and by day.
fn during(seed: u32, land: Land, kind: Spell) -> u32 {
    let at = ALL_LANDS.iter().position(|l| *l == land).unwrap() as i32;
    let full = |t: &u32| {
        let w = sky::weather(seed, at, *t);
        w.kind == kind && (w.strength > 0.6 || kind == Spell::Clear) && (9.0..16.0).contains(&hour(*t))
    };
    (0..DAY * 60).step_by(300).find(full).unwrap()
}

/// A run in the middle of a land, where one arrives, with this weather.
fn out_in(seed: u32, land: Land, kind: Spell) -> Run {
    let t = Tract { land: ALL_LANDS.iter().position(|l| *l == land).unwrap() as i32, depth: 0 };
    let mut r = Run::start(World::open(seed, t), Class::Sword);
    r.ticks = during(seed, land, kind);
    r.mobs.clear();
    r
}

fn count(r: &Run, what: impl Fn(u16) -> bool) -> usize {
    let g = &r.world.grid;
    (0..N * N).filter(|i| what(g.raw(g.x0 + i % N, g.y0 + i / N))).count()
}

fn of(m: Mat) -> impl Fn(u16) -> bool {
    move |c| (c >> 8) as Mat == m
}

/// The first row of ground in a column.
fn foot(r: &Run, x: i32) -> i32 {
    crate::showers::ground(&r.world, x).unwrap().top(x)
}

fn wait(r: &mut Run, n: u32) {
    for _ in 0..n {
        (r.p.hp, r.p.safe) = (r.p.max_hp, 60);
        r.tick(&Input::default());
    }
}

#[test]
fn the_clock_goes_round_and_a_run_begins_in_the_morning() {
    assert_eq!(hour(0), 8.0);
    assert!(!is_night(0) && is_night(tick_at(23.0)) && is_night(tick_at(3.0)));
    for t in (0..DAY).step_by(97) {
        assert!((0.0..24.0).contains(&hour(t)));
        assert_eq!(hour(t), hour(t + DAY));
        // It only ever goes forward, but for midnight.
        let on = (hour(t + 60) - hour(t)).rem_euclid(24.0);
        assert!(on > 0.0 && on < 0.1, "{on}");
        assert!((hour(tick_at(hour(t))) - hour(t)).abs() < 0.01);
    }
    let dark = (0..DAY).filter(|t| is_night(*t)).count();
    assert!((DAY / 4..DAY / 2).contains(&(dark as u32)));
    assert_eq!((nights(0), nights(tick_at(23.0)), nights(tick_at(3.0)), nights(DAY)), (0, 1, 1, 1));
}

#[test]
fn the_weather_follows_from_the_seed_and_the_time() {
    let look = |seed: u32| (0..LANDS).flat_map(move |l| (0..DAY * 4).step_by(777).map(move |t| sky::weather(seed, l, t)));
    assert!(look(5).eq(look(5)));
    assert!(!look(5).eq(look(6)));
    assert_eq!(sky::over(5, 400.0, 9000), sky::weather(5, 0, 9000));
}

#[test]
fn every_land_has_weather_of_its_own_and_a_run_begins_on_a_fine_day() {
    let seen = |l: i32, k: Spell| (0..DAY * 12).step_by(600).any(|t| {
        let w = sky::weather(3, l, t);
        w.kind == k && w.strength > 0.5
    });
    for (l, k) in [(0, Spell::Snow), (1, Spell::Fog), (2, Spell::Motes), (3, Spell::Rain), (4, Spell::Storm), (5, Spell::Heat), (5, Spell::Sand), (6, Spell::Ash)] {
        assert!(seen(l, k), "{k:?} in {:?}", ALL_LANDS[l as usize]);
    }
    assert!(!seen(HOME, Spell::Storm) && !seen(5, Spell::Rain) && !seen(5, Spell::Snow));
    for seed in 0..50 {
        assert!((0..75 * 60).step_by(100).all(|t| sky::weather(seed, HOME, t).kind == Spell::Clear));
    }
}

#[test]
fn weather_light_and_wind_change_by_and_by() {
    for seed in 0..6 {
        for l in 0..LANDS {
            let mut last = sky::weather(seed, l, 0);
            for t in (4..DAY * 2).step_by(4) {
                let w = sky::weather(seed, l, t);
                assert!((0.0..=1.0).contains(&w.strength) && w.wind.abs() <= 1.0);
                let was = if last.kind == w.kind { last.strength } else { -last.strength };
                assert!((w.strength - was).abs() < 0.03, "{last:?} to {w:?}");
                assert!((w.wind - last.wind).abs() < 0.05, "{last:?} to {w:?}");
                let (a, b) = (daylight(t - 4, &last), daylight(t, &w));
                assert!((0..3).all(|c| (a[c] - b[c]).abs() < 0.03));
                last = w;
            }
        }
        // And on the way from one land to the next.
        for x in 1..LANDS * WIDE * ROOM_W / 4 {
            let (a, b) = (sky::over(seed, (x * 4 - 4) as f32, 20_000), sky::over(seed, (x * 4) as f32, 20_000));
            assert!(a.kind == b.kind || a.strength + b.strength < 0.06, "{a:?} to {b:?}");
            assert!((a.strength - b.strength).abs() < 0.06 && (a.wind - b.wind).abs() < 0.06);
        }
    }
}

#[test]
fn nights_are_dark_but_not_black() {
    let fine = Weather { kind: Spell::Clear, strength: 0.0, wind: 0.0 };
    let sum = |t: u32| daylight(t, &fine).iter().sum::<f32>();
    assert!(sum(tick_at(12.0)) > 2.9);
    assert!((0.6..1.2).contains(&sum(tick_at(1.0))));
}

#[test]
fn rain_makes_puddles_that_do_not_grow_and_dry_up_again() {
    for land in [Land::Vale, Land::Mire] {
        let mut r = out_in(4, land, Spell::Rain);
        let begun = r.ticks;
        let before = count(&r, of(WATER));
        let mut most = 0;
        // Rain for five minutes, as if it never stopped.
        for _ in 0..30 {
            wait(&mut r, 600);
            most = most.max(count(&r, of(WATER)) - before.min(count(&r, of(WATER))));
            r.ticks = begun + (r.ticks - begun) % 2400;
        }
        assert!((40..1200).contains(&most), "{land:?}: {most} cells of rain");
        // Then it is over, and three minutes later so are the puddles.
        for _ in 0..18 {
            r.ticks = during(4, land, if land == Land::Vale { Spell::Cloudy } else { Spell::Fog });
            wait(&mut r, 600);
        }
        let left = count(&r, |c| of(WATER)(c) && c & FLEETING != 0);
        assert!(left < 12, "{land:?}: {left} cells left");
    }
}

#[test]
fn an_hour_out_in_the_mire_leaves_it_no_wetter() {
    let mut r = out_in(9, Land::Mire, Spell::Rain);
    let before = count(&r, of(WATER));
    let mut most = before;
    for _ in 0..60 {
        wait(&mut r, 3600);
        most = most.max(count(&r, of(WATER)));
    }
    assert!(most < before + 1500, "from {before} up to {most}");
}

#[test]
fn what_the_weather_left_is_gone_when_nobody_looks() {
    let mut g = Grid::new();
    g.set(70, 70, cell(SNOW, 3) | FLEETING);
    g.set(71, 70, cell(SNOW, 3));
    let kept: usize = g.pack_chunk(1, 1).chunks_exact(2).filter(|run| run[1] == SNOW).map(|run| run[0] as usize).sum();
    assert_eq!(kept, 1);
}

/// Sets fire to a stack of beams on the grass, and says how much of it is left
/// after a while.
fn bonfire(kind: Spell) -> usize {
    let mut r = out_in(4, Land::Vale, kind);
    // Out of the village, where people would clear it away.
    let away = if r.world.floor.exit_pos().0 as f32 > r.p.a.x { -270.0 } else { 270.0 };
    r.p.a = Actor::new(r.p.a.x + away, r.p.a.y - 40.0, 8, 14);
    r.land();
    r.mobs.clear();
    // Under the open sky.
    let x = r.p.a.x as i32 + 60;
    for (x, up) in (0..50 * 90).map(|i| (x - 10 + i % 50, i / 50)) {
        let y = foot(&r, x) - 1 - up;
        r.world.grid.set_mat(x, y, EMPTY);
    }
    for (x, up) in (0..240).map(|i| (x + i % 30, i / 30)) {
        let y = foot(&r, x) - 1 - up;
        r.world.grid.set_mat(x, y, if up == 7 { EMBER } else { WOOD });
    }
    wait(&mut r, 500);
    (0..240).filter(|i| r.world.grid.mat(x + i % 30, foot(&r, x + i % 30) - 1 - i / 30) == WOOD).count()
}

#[test]
fn rain_puts_out_a_fire() {
    let (dry, wet) = (bonfire(Spell::Cloudy), bonfire(Spell::Rain));
    assert!(dry < 40 && wet > 120, "{dry} cells are left in the dry, {wet} in the rain");
    let mut r = out_in(4, Land::Vale, Spell::Rain);
    r.p.status.burn = 200;
    wait(&mut r, 90);
    assert_eq!(r.p.status.burn, 0);
}

#[test]
fn snow_lies_thinly_and_melts_when_it_stops() {
    let mut r = out_in(4, Land::Peaks, Spell::Snow);
    let begun = r.ticks;
    let before = count(&r, of(SNOW));
    for _ in 0..12 {
        wait(&mut r, 600);
        r.ticks = begun + (r.ticks - begun) % 2400;
    }
    let lies = count(&r, |c| of(SNOW)(c) && c & FLEETING != 0);
    assert!((200..2500).contains(&lies), "{lies} cells of snow, on {before}");
    for _ in 0..18 {
        r.ticks = during(4, Land::Peaks, Spell::Clear);
        wait(&mut r, 600);
    }
    let left = count(&r, |c| of(SNOW)(c) && c & FLEETING != 0);
    assert!(left < lies / 10, "{left} of {lies} left");
}

/// Waits for lightning to pick a place, and says which.
fn omen(r: &mut Run) -> (i32, i32) {
    for _ in 0..4000 {
        wait(r, 1);
        if let Some(o) = r.hunt.omens.iter().find(|o| o.0 == Omen::Bolt) {
            return (o.1 as i32, o.3);
        }
    }
    panic!("no lightning in a whole storm");
}

#[test]
fn lightning_strikes_the_highest_thing_after_a_warning() {
    let (x, left) = omen(&mut out_in(4, Land::Mire, Spell::Storm));
    assert!(left > 60, "{left} ticks are too little of a warning");
    // The same storm once more, with a pole a little way off.
    let mut r = out_in(4, Land::Mire, Spell::Storm);
    let (px, top) = (x + 10, foot(&r, x + 10) - 60);
    for i in 0..70 * 4 {
        r.world.grid.set_mat(px + i % 4, top + i / 4, WOOD);
    }
    let (x, left) = omen(&mut r);
    assert!((px..px + 4).contains(&x), "it strikes at {x} rather than {px}");
    for t in (0..left).rev() {
        r.cues.clear();
        wait(&mut r, 1);
        assert_eq!(r.cues.iter().any(|c| matches!(c, Cue::Bolt(..))), t == 0);
    }
    assert!((top..top + 5).any(|y| r.world.grid.mat(px + 1, y) != WOOD), "the pole is as good as before");
}

#[test]
fn wind_drives_smoke_along_in_the_open_only() {
    let drift = |wind: i32, still: i32| {
        let mut g = Grid::new();
        g.wind = (wind, still);
        for i in 0..100 {
            g.set_mat(250 + i % 10, 300 + i / 10, SMOKE);
        }
        for _ in 0..60 {
            g.step();
        }
        let xs: Vec<i32> = (0..N * N).filter(|i| g.mat(i % N, i / N) == SMOKE).map(|i| i % N - 255).collect();
        xs.iter().sum::<i32>() as f32 / xs.len() as f32
    };
    assert!(drift(6, 512) > 8.0 && drift(-6, 512) < -8.0);
    assert!(drift(6, 0).abs() < 4.0);
}
