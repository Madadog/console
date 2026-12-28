//! The world's rules: flowing, burning, breaking and falling.

use crate::bodies::*;
use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

/// A room 40 wide, long and high with a floor of stone at 10.
fn room() -> World {
    let mut w = World::new(1);
    for i in 0..CELLS {
        let [x, y, z] = place(i);
        if World::within(i) && y >= 10 && (40..=80).contains(&x) && (40..=80).contains(&z) {
            w.lay(i, AIR);
        } else if World::within(i) && y < 10 && y > 4 {
            w.lay(i, STONE);
        }
    }
    w
}

fn count(w: &World, m: u8) -> usize {
    w.mat.iter().filter(|&&k| k == m).count()
}

fn fill(w: &mut World, lo: [i32; 3], hi: [i32; 3], m: u8) -> usize {
    let mut n = 0;
    for i in 0..CELLS {
        let p = place(i);
        if (0..3).all(|k| p[k] >= lo[k] && p[k] <= hi[k]) {
            w.set(i, m);
            n += 1;
        }
    }
    n
}

#[test]
fn neighbours_agree_and_every_point_is_in_the_nearest_cell() {
    let i = index(50, 20, 50);
    for i in [i, index(51, 21, 51)] {
        for f in 0..14 {
            let n = (i as isize + AROUND[(i / LAYER) & 1][f]) as usize;
            let (a, b) = (place(i), place(n));
            assert_eq!([b[0] - a[0], b[1] - a[1], b[2] - a[2]], STEP[f]);
        }
    }
    let mut r = Rng::new(5);
    for _ in 0..5000 {
        let p = v3(r.between(5.0, 80.0), r.between(5.0, 40.0), r.between(5.0, 80.0));
        let c = nearest(p);
        assert!(c[0] & 1 == c[1] & 1 && c[1] & 1 == c[2] & 1);
        let near = (middle(index(c[0], c[1], c[2])) - p).len();
        let least = STEP.iter().map(|s| (v3((c[0] + s[0]) as f32, (c[1] + s[1]) as f32, (c[2] + s[2]) as f32) - p).len()).fold(9.0, f32::min);
        assert!(near <= least + 1e-4);
    }
}

#[test]
fn sand_piles_up_and_sleeps() {
    let mut w = room();
    let n = fill(&mut w, [56, 14, 56], [62, 34, 62], SAND);
    for _ in 0..600 {
        w.step();
    }
    assert_eq!(count(&w, SAND), n);
    assert_eq!(w.awake(), 0);
    let top = (0..CELLS).filter(|&i| w.mat[i] == SAND).map(|i| place(i)[1]).max().unwrap();
    assert!((13..20).contains(&top), "a heap {top} high");
}

#[test]
fn water_finds_its_level_and_sand_sinks_in_it() {
    let mut w = room();
    let n = fill(&mut w, [42, 11, 42], [50, 40, 78], WATER);
    for _ in 0..1500 {
        w.step();
    }
    assert_eq!(count(&w, WATER), n);
    let top = (0..CELLS).filter(|&i| w.mat[i] == WATER).map(|i| place(i)[1]).max().unwrap();
    let flat = n as i32 / (20 * 20) + 10;
    assert!(top <= flat + 3, "{top} high where {flat} would do");
    fill(&mut w, [60, 30, 60], [60, 30, 60], SAND);
    for _ in 0..200 {
        w.step();
    }
    let s = (0..CELLS).find(|&i| w.mat[i] == SAND).unwrap();
    assert!(place(s)[1] <= 11);
}

#[test]
fn fire_burns_wood_and_water_puts_it_out() {
    let mut w = room();
    fill(&mut w, [50, 10, 50], [60, 20, 60], WOOD);
    fill(&mut w, [48, 12, 50], [48, 12, 56], FIRE);
    let before = count(&w, WOOD);
    for _ in 0..1500 {
        w.step();
    }
    assert!(count(&w, WOOD) < before / 2, "{} of {before} left", count(&w, WOOD));
    let mut w = room();
    fill(&mut w, [50, 10, 50], [60, 12, 60], FIRE);
    fill(&mut w, [50, 14, 50], [60, 18, 60], WATER);
    for _ in 0..300 {
        w.step();
    }
    assert_eq!(count(&w, FIRE), 0);
    assert!(w.stirs.iter().any(|s| matches!(s, Stir::Sizzle(_))));
}

#[test]
fn lava_sets_in_water() {
    let mut w = room();
    fill(&mut w, [42, 11, 42], [78, 13, 78], WATER);
    fill(&mut w, [56, 24, 56], [62, 30, 62], LAVA);
    for _ in 0..900 {
        w.step();
    }
    assert!(count(&w, OBSIDIAN) > 5);
}

#[test]
fn what_is_cut_off_falls_as_one() {
    let mut w = room();
    // A block that hangs from the roof by a stalk.
    fill(&mut w, [54, 28, 54], [64, 34, 64], WOOD);
    fill(&mut w, [58, 35, 58], [60, 45, 60], WOOD);
    w.loose.clear();
    assert!(w.fallen(MOST).is_empty());
    w.carve(v3(59.0, 41.0, 59.0), 3.0, 9.0);
    let pieces = w.fallen(MOST);
    assert_eq!(pieces.len(), 1);
    assert!(count(&w, WOOD) < 10, "all but the stump is a body");
    let mut b = Bodies::default();
    b.add(Body::from_world(&pieces[0]));
    let mut knocks = 0;
    for _ in 0..600 {
        b.step(&mut w, 1.0 / 60.0);
        knocks += b.impacts.len();
    }
    assert!(knocks > 0);
    let o = &b.list[0];
    assert!(o.asleep, "still moving at {:?} {:?}", o.vel, o.spin);
    assert!((10.0..22.0).contains(&o.pos.y), "came to rest at {:?}", o.pos);
}

#[test]
fn bodies_stack_stay_and_wake_when_the_ground_goes() {
    let mut w = room();
    let mut b = Bodies::default();
    for k in 0..3 {
        let y = 14 + k * 9;
        let cells: Vec<_> = (0..CELLS).filter(|&i| {
            let p = place(i);
            (56..=62).contains(&p[0]) && (y..=y + 5).contains(&p[1]) && (56..=62).contains(&p[2])
        }).map(|i| (i, STONE)).collect();
        b.add(Body::from_world(&cells));
    }
    for _ in 0..900 {
        b.step(&mut w, 1.0 / 60.0);
    }
    assert!(b.list.iter().all(|b| b.asleep));
    let mut tops: Vec<f32> = b.list.iter().map(|b| b.pos.y).collect();
    tops.sort_by(f32::total_cmp);
    for t in tops.windows(2) {
        // Whether they stayed on each other or slid off, none is in another.
        assert!(t[0] > 9.0);
    }
    for i in 0..3 {
        for j in 0..i {
            assert!((b.list[i].pos - b.list[j].pos).len() > 4.5, "{tops:?}");
        }
    }
    let low = b.list.iter().map(|b| b.pos).min_by(|a, b| a.y.total_cmp(&b.y)).unwrap();
    w.carve(low - v3(0.0, 4.0, 0.0), 7.0, 99.0);
    b.stir(low, 7.0);
    for _ in 0..300 {
        w.step();
        b.step(&mut w, 1.0 / 60.0);
    }
    let now = b.list.iter().map(|b| b.pos.y).fold(99.0, f32::min);
    assert!(now < low.y - 1.0, "{now} from {}", low.y);
}

#[test]
fn bodies_break_in_two_and_settle_into_the_world() {
    let mut w = room();
    let cells: Vec<_> = (0..CELLS).filter(|&i| {
        let p = place(i);
        (46..=72).contains(&p[0]) && (20..=22).contains(&p[1]) && (58..=60).contains(&p[2])
    }).map(|i| (i, WOOD)).collect();
    let mut b = Bodies::default();
    let id = b.add(Body::from_world(&cells));
    let off = b.cut(id, v3(59.0, 21.0, 59.0), 2.5, 9.0);
    assert!(!off.is_empty());
    assert_eq!(b.list.len(), 2);
    assert_eq!(b.list.iter().map(|b| b.cells.len()).sum::<usize>() + off.len(), cells.len());
    for _ in 0..500 {
        b.step(&mut w, 1.0 / 60.0);
    }
    b.settle(&mut w, 0);
    assert!(count(&w, WOOD) > cells.len() / 4);
    assert_eq!(b.list.len(), 1);
}

mod play {
    use crate::bot::*;
    use crate::cells::*;
    use crate::gen::*;
    use crate::hero::*;
    use crate::maths::*;
    use crate::nav::*;
    use crate::run::*;
    use crate::save::*;
    use crate::stuff::*;

    /// Plays on until the dungeon is done, or for so many minutes.
    fn through(seed: u64, c: Calling, minutes: u32, say: bool) -> Run {
        let mut r = Run::new(seed, Hero::new(c), 0);
        let mut bot = Bot::default();
        let mut last = 0;
        let (mut hurts, mut flasks, mut boss) = (0.0, 0, 0);
        for t in 0..minutes * 3600 {
            let i = bot.play(&r);
            r.tick(&i);
            for c in &r.cues {
                match c {
                    Cue::Hurt(v) => hurts += v / r.hero.most_hp(),
                    Cue::Drank => flasks += 1,
                    Cue::Roar(..) if boss == 0 => boss = t,
                    _ => {}
                }
            }
            match r.phase {
                Phase::Dead(60) => {
                    if say {
                        println!("  {c:?} {seed}: died on floor {} at {:.1} min, level {}, {} chimes left, boss {:?}", r.n + 1, t as f32 / 3600.0, r.hero.level, r.chimes_left(), r.boss.is_some());
                    }
                    r = r.again(r.n);
                }
                Phase::Down(20) => {
                    if say {
                        println!("  {c:?} {seed}: floor {} done at {:.1} min (took {:.1}), level {}, {} deaths, {} kills ({} crushed), {} coins", r.n + 1, t as f32 / 3600.0, (t - last) as f32 / 3600.0, r.hero.level, r.hero.deaths, r.hero.kills, r.hero.crushed, r.hero.coins);
                    }
                    if say {
                        println!("stat {} {c:?} {:.2} {flasks} {:.1} {:.1}", r.n + 1, hurts, (t - boss) as f32 / 60.0, (boss - last) as f32 / 60.0);
                    }
                    (hurts, flasks, boss) = (0.0, 0, 0);
                    last = t;
                    r = r.again(r.n + 1);
                }
                Phase::Done => {
                    if say {
                        println!("  {c:?} {seed}: DONE at {:.1} min, level {}, {} deaths", t as f32 / 3600.0, r.hero.level, r.hero.deaths);
                    }
                    break;
                }
                _ => {}
            }
        }
        if say && r.phase != Phase::Done {
            println!("  {c:?} {seed}: gave up on floor {}, at {:?} ({:?}), {} chimes left, won {}", r.n + 1, r.me.p, r.phase, r.chimes_left(), r.won);
            println!("{:?} foes {:?} way {:?} stuck {}", bot.goal, r.foes.iter().filter(|f| f.act != crate::foes::Act::Sleep).map(|f| (f.kind, f.act, f.hp, f.a.p)).collect::<Vec<_>>(), bot.flow.way(&r.ground, r.me.p), bot.stuck);
            for _ in 0..90 {
                let i = bot.play(&r);
                r.tick(&i);
                if r.tick % 6 == 0 { println!("{:?} v {:?} g {} s {} b {} want {:.1} {:.1} yaw {:.2} {:.2} jump {} strike {} bodies {:?} faced {:?} cues {:?}", r.me.p.arr(), r.me.v.arr(), r.me.ground, r.me.stuck, r.me.bumped, i.ahead, i.side, i.yaw, i.pitch, i.jump, i.strike, r.bodies.list.iter().filter(|b| (b.pos - r.me.p).len() < b.radius + 8.0).map(|b| (b.pos.arr(), b.radius, b.cells.len())).collect::<Vec<_>>(), r.faced(), r.cues); }
            }
            for y in (8..32).rev() { println!("{y:2} {}   {}", (-20..20).map(|x| { let m = r.world.at(v3(r.me.p.x + x as f32, y as f32, r.me.p.z)); if m == AIR { '.' } else { (b'a' + m) as char } }).collect::<String>(), (-20..20).map(|x| { let m = r.world.at(v3(r.me.p.x, y as f32, r.me.p.z + x as f32)); if m == AIR { '.' } else { (b'a' + m) as char } }).collect::<String>()); }
            let (mx, mz) = (r.me.p.x as i32 / 2, r.me.p.z as i32 / 2);
            for z in mz - 20..mz + 20 {
                println!("{:3} {}", z * 2, (mx - 30..mx + 30).map(|x| {
                    if (x, z) == (mx, mz) { return '@'; }
                    if !(0..96).contains(&x) || !(0..96).contains(&z) { return ' '; }
                    let m = r.ground.top[z as usize * 96 + x as usize];
                    if m < 0 { '#' } else { (b'a' + m as u8 - 4) as char }
                }).collect::<String>());
            }
        }
        r
    }

    #[test]
    fn every_floor_can_be_walked() {
        for n in 0..7 {
            for seed in 0..12 {
                let f = floor(n, seed);
                let g = Ground::new(&f.world);
                let mut flow = Flow::default();
                flow.fill(&g, f.start, 2000);
                let chimes = f.things.iter().filter(|t| matches!(t.0, Thing::Chime(_))).count();
                assert_eq!(chimes, CHIMES, "floor {n} seed {seed}");
                for (t, p) in &f.things {
                    if matches!(t, Thing::Chime(_) | Thing::Shop | Thing::Shrine | Thing::Chest) && f.rooms.iter().any(|r| r.holds(*p) && r.what != Use::Secret) {
                        let near = (0..9).any(|k| flow.at(*p + v3((k % 3 - 1) as f32 * 2.0, 0.0, (k / 3 - 1) as f32 * 2.0)) != FAR);
                        assert!(near, "floor {n} seed {seed}: no way to {t:?} at {p:?}");
                    }
                }
                assert!(!f.gate.is_empty());
                assert!(flow.at(f.gate_at + v3(0.0, 0.0, 6.0)) != FAR, "floor {n} seed {seed}: no way to the gate");
                assert!(flow.at(f.guardian) == FAR, "the gate is open");
            }
        }
    }

    #[test]
    fn floors_stand_still_until_somebody_comes() {
        for n in 0..7 {
            let mut f = floor(n, 3);
            for _ in 0..400 {
                f.world.step();
            }
            assert!(f.world.awake() < 900, "floor {n}: {} cells still awake", f.world.awake());
            assert!(f.world.loose.is_empty() || f.world.fallen(1100).len() < 4, "floor {n} falls apart");
        }
        // The same seed is the same floor.
        assert!(floor(2, 9).world.mat == floor(2, 9).world.mat);
        assert_eq!(CELLS, 96 * 96 * 48);
    }

    #[test]
    fn what_is_kept_comes_back() {
        let mut h = Hero::new(Calling::Singer);
        let mut r = Rng::new(4);
        for _ in 0..5 {
            let b = h.offer(&mut r)[1];
            h.take(b);
            h.wear(crate::items::Item::find(&mut r, 3, 0.5, None));
        }
        let k = Kept { wins: 2, run: Some((77 << 33 | 5, 3, 1, h)), ..Kept::default() };
        let b = k.write();
        assert_eq!(Kept::read(&b), Some(k));
        for n in 0..b.len() {
            // Cut short it is no good, but does no harm.
            assert!(Kept::read(&b[..n]).is_none());
        }
    }

    /// How a bot fares: `SEEDS=2 cargo test ... survey --ignored --nocapture`
    #[test]
    #[ignore]
    fn survey() {
        let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(1);
        std::thread::scope(|s| {
            for c in CALLINGS {
                s.spawn(move || {
                    for seed in 0..seeds {
                        through(seed + 1, c, 40, true);
                    }
                });
            }
        });
    }
}
#[test]
#[ignore]
fn trace() {
    use crate::{bot::*, hero::*, run::*};
    let mut r = Run::new(1, Hero::new(Calling::Warden), 0);
    let mut bot = Bot::default();
    println!("{:?}", r.me.p);
    for t in 0..5400 {
        let i = bot.play(&r);
        r.tick(&i);
        for c in &r.cues { if !matches!(c, Cue::Step | Cue::Knock(..)) { println!("   {t} {c:?}"); } }
        if t % 60 == 0 {
            let near = r.foes.iter().min_by(|a, b| (a.a.p - r.me.p).len().total_cmp(&(b.a.p - r.me.p).len()));
            println!("{t} {:?} hp {:.0} ground {} stuck {} goal {:?} foe {:?}", r.me.p.arr(), r.hero.hp, r.me.ground, r.me.stuck, bot.goal.map(|g| g.arr()), near.map(|f| (f.kind, f.act, f.hp, (f.a.p - r.me.p).arr())));
        }
    }
}
#[test]
fn any_seed_makes_a_floor() {
    for k in 0..400u64 {
        let seed = k.wrapping_mul(0x9E37_79B9_7F4A_7C15) >> (k % 40);
        let f = crate::gen::floor(k as usize % 7, seed);
        assert_eq!(f.things.iter().filter(|t| matches!(t.0, crate::gen::Thing::Chime(_))).count(), 3);
    }
}
