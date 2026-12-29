//! Tests of the village mending what was broken.

use crate::cells::*;
use crate::folk::*;
use crate::gen::Foe;
use crate::lands::{village, Lot};
use crate::sim::*;

/// The village by day, with nobody about but those who live there.
fn home(seed: u32) -> (Run, Lot) {
    let mut r = Run::new(seed, Class::Sword);
    let l = village(&r.world.floor.lay).unwrap();
    r.p.a.y -= 90.0;
    wait(&mut r, 60);
    (r, l)
}

fn wait(r: &mut Run, n: u32) {
    let at = r.p.a;
    for _ in 0..n {
        // The player keeps out of everyone's way.
        r.p.a = at;
        r.mobs.clear();
        r.p.hp = r.p.max_hp;
        // Whoever burns sets fire to whatever is about.
        r.p.status.burn = 0;
        // It never gets dark.
        r.ticks %= 6000;
        r.tick(&Input::default());
    }
    r.p.a = at;
}

/// Waits for the damage to be gone, and says how long that took.
fn mended(r: &mut Run, l: &Lot, most: u32) -> u32 {
    for t in (0..most).step_by(60) {
        if r.damage(l) == 0 && !r.folk.mend.broken() {
            return t;
        }
        wait(r, 60);
    }
    let some: Vec<_> = r.wrong(l).into_iter().take(9).map(|(x, y, a, b)| (x, y, info(a).name, info(b).name)).collect();
    let who: Vec<_> = r.folk.there.iter().map(|v| (v.a.x as i32 - l.x, v.a.y as i32 - l.y, v.chore)).collect();
    panic!("{} cells are still broken, such as {some:?}: {who:?}", r.damage(l));
}

#[test]
fn a_whole_village_gives_nobody_work() {
    for seed in 0..12 {
        let (mut r, l) = home(seed);
        wait(&mut r, 300);
        assert_eq!(r.damage(&l), 0, "seed {seed}");
        assert!(!r.folk.mend.broken() && r.folk.there.iter().all(|v| v.chore.is_none()));
    }
}

#[test]
fn villagers_rebuild_what_was_blown_up() {
    for seed in 0..6 {
        let (mut r, l) = home(seed);
        let mut broken = 0;
        let mut ladder = false;
        // A house's wall, its roof, the well, and the ground.
        for (dx, up) in [(-170, 20), (-150, 75), (-41, 4), (138, 40), (84, 40), (20, -6)] {
            r.world.explode((l.x + dx) as f32, (l.y - up) as f32, 34.0);
            wait(&mut r, 20);
            broken = broken.max(r.damage(&l));
        }
        assert!(broken > 400, "only {broken} cells broke");
        for _ in 0..40 {
            wait(&mut r, 30);
            ladder |= r.folk.there.iter().any(|v| v.up > 20.0);
        }
        let t = mended(&mut r, &l, 60 * 330);
        println!("seed {seed}: {broken} cells, {} seconds", t / 60 + 20);
        assert!(ladder, "nobody climbs");
        wait(&mut r, 300);
        assert!(r.folk.there.iter().all(|v| v.up == 0.0 && v.chore.is_none()));
    }
}

#[test]
fn a_burnt_down_house_is_built_again() {
    let (mut r, l) = home(3);
    for x in l.x - 176..l.x + 176 {
        if r.world.grid.mat(x, l.y - 60) == EMPTY && x % 5 == 0 {
            r.world.grid.set_mat(x, l.y - 78, FIRE);
            r.world.grid.set_mat(x, l.y - 40, FIRE);
        }
    }
    wait(&mut r, 600);
    let broken = r.damage(&l);
    assert!(broken > 300, "only {broken} cells burnt");
    println!("{broken} cells, {} seconds", mended(&mut r, &l, 60 * 400) / 60);
}

#[test]
fn nobody_works_with_a_foe_about_or_while_they_sleep() {
    let (mut r, l) = home(2);
    r.world.explode((l.x - 150) as f32, (l.y - 40) as f32, 34.0);
    r.world.explode((l.x + 138) as f32, (l.y - 40) as f32, 34.0);
    wait(&mut r, 400);
    assert!(r.folk.there.iter().any(|v| v.chore.is_some()));
    for who in 0..FOLK {
        let v = r.folk.there[who];
        let mut m = Mob::new(Foe::Slime, None, 1, v.a.mid().0 + 40.0, l.y as f32);
        m.awake = true;
        r.mobs = vec![m];
        for _ in 0..3 {
            r.tick(&Input::default());
        }
        assert!(r.folk.there[who].chore.is_none(), "{who} works on");
        wait(&mut r, 260);
    }
    r.ticks = 18_000;
    for _ in 0..600 {
        r.mobs.clear();
        r.tick(&Input::default());
    }
    assert!(r.folk.there.iter().all(|v| v.chore.is_none() || v.who == BRAM));
}

#[test]
fn it_is_done_by_the_time_one_comes_back() {
    let (mut r, l) = home(5);
    for dx in [-150, 0, 138] {
        r.world.explode((l.x + dx) as f32, (l.y - 30) as f32, 34.0);
    }
    wait(&mut r, 90);
    let (at, before) = ((r.p.a.x, r.p.a.y), r.damage(&l));
    let (x0, _, w, _) = r.tract().bounds();
    let far = if l.x > x0 + w / 2 { x0 + 200 } else { x0 + w - 200 };
    r.p.a = Actor::new(far as f32, 300.0, 8, 14);
    r.land();
    r.mobs.clear();
    r.tick(&Input::default());
    assert!(r.folk.there.is_empty());
    r.ticks += 60 * 120;
    r.p.a = Actor::new(at.0, at.1, 8, 14);
    r.land();
    r.mobs.clear();
    r.tick(&Input::default());
    let after = r.damage(&l);
    assert!(before > 200 && after * 10 < before, "{before} to {after}");
    wait(&mut r, 120);
    mended(&mut r, &l, 60 * 60);
}

#[test]
fn nobody_is_walled_in() {
    let (mut r, l) = home(1);
    let x = l.x + 20;
    for dy in [0, 16, 26] {
        r.world.explode(x as f32, (l.y + dy) as f32, 26.0);
        wait(&mut r, 4);
    }
    r.p.a = Actor::new(x as f32, (l.y + 12) as f32, 8, 14);
    wait(&mut r, 60 * 60);
    let (px, py) = r.p.a.mid();
    assert!(py > l.y as f32, "the hole is not deep enough: {py} {}", l.y);
    // The way up is as open as it was.
    let open = (l.y - 20..py as i32 - 8).all(|y| (-4..4).all(|d| r.world.grid.kind(px as i32 + d, y) != Kind::Solid));
    assert!(open, "walled in at {px} {py}");
    r.p.a.y -= 120.0;
    mended(&mut r, &l, 60 * 240);
}
