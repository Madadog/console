//! Tests that rubble comes to rest instead of spinning.

use crate::cells::*;
use crate::foes::Mob;
use crate::gen::*;
use crate::sim::*;
use crate::tests::*;
use crate::world::*;

/// Blows walls up and follows the pieces. How long the longest spin on one
/// spot went on, and the most pieces there were at once.
fn spins(seed: u32, m: Mat, under: Mat) -> (u32, usize) {
    let mut w = arena();
    w.grid.rng = seed * 7919 + 1;
    for y in 140..300 {
        for x in 100..400 {
            let wall = (x / 44 + seed as i32) % 2 == 0 && y > 150 || y > 200 && y < 216;
            let c = if y > 285 && under != EMPTY { under } else if wall { m } else { continue };
            w.grid.set(x, y, cell(c, 7));
        }
    }
    let mut run = [0u32; MAX_BODIES];
    let (mut worst, mut seen) = (0, 0);
    for t in 0..900 {
        if t % 50 == 0 && t < 400 {
            let r = w.grid.rand();
            w.explode(110.0 + (r % 280) as f32, 160.0 + (r / 512 % 120) as f32, 26.0);
        }
        w.step();
        seen = seen.max(w.stats().0);
        for s in 0..MAX_BODIES {
            let Some(b) = &w.bodies[s] else { run[s] = 0; continue };
            let rb = &w.phys.bodies[b.rb];
            let (a, v) = (rb.angvel(), rb.linvel().length());
            if a.abs() > 3.0 && v < 60.0 && !rb.is_sleeping() {
                run[s] += 1;
                worst = worst.max(run[s]);
            } else {
                run[s] = 0;
            }
        }
    }
    (worst, seen)
}

/// A few grains or drops on one side of a light piece used to hold all of it
/// up there, and so turn it on the spot like a motor, for up to eleven seconds.
#[test]
fn loose_stuff_does_not_keep_rubble_spinning() {
    for (m, under, seeds) in [(WOOD, EMPTY, [2, 3, 5]), (WOOD, SAND, [1, 3, 5]), (WOOD, WATER, [2, 3, 7]), (ICE, SNOW, [1, 3, 6]), (STONE, EMPTY, [1, 2, 5])] {
        for seed in seeds {
            let (longest, seen) = spins(seed, m, under);
            assert!(seen > 3, "{m} on {under}, seed {seed}: only {seen} pieces");
            assert!(longest < 60, "{m} on {under}, seed {seed}: one spins for {longest} ticks");
        }
    }
}

/// A foe in chunks that were put away went on standing on the slot of a body
/// there, and pressed down on whatever body got that slot next: from hundreds
/// of pixels aside, which spun a block on a chain for as long as it lasted.
#[test]
fn nobody_weighs_on_what_they_do_not_stand_on() {
    let mut r = Run::new(1, CLASSES[0]);
    r.world = arena();
    r.world.hang(256, 60, 31, Load::Block(20, 14, STONE));
    let s = r.world.bodies.iter().position(|b| b.as_ref().is_some_and(|b| b.tied)).expect("nothing hangs there");
    let foe = |x: f32| {
        let mut m = Mob::new(Foe::Slime, None, 1, x, 200.0);
        (m.a.on, m.awake) = (Some(s as u8), false);
        m
    };
    r.mobs = vec![foe(-900.0)];
    r.foes();
    assert_eq!(r.mobs[0].a.on, None, "it stands on what may be gone");
    // Nor do any that still think so weigh on it.
    for _ in 0..200 {
        r.world.weigh(s, 60.0, 100.0);
        r.world.step();
        let b = r.world.bodies[s].as_ref().expect("it fell apart");
        let spin = r.world.phys.bodies[b.rb].angvel();
        assert!(spin.abs() < 0.5, "it spins at {spin}");
    }
    // Whoever does stand on one end of it tips it.
    let b = r.world.bodies[s].as_ref().unwrap();
    let (x, y, before) = (b.pose.x + 9.0, b.pose.y - 7.0, b.pose.sin);
    for _ in 0..20 {
        r.world.weigh(s, x, y);
        r.world.step();
    }
    assert!(r.world.bodies[s].as_ref().unwrap().pose.sin > before + 0.02, "it doesn't feel who stands on it");
}
