//! What has to stay true.

use crate::arms::*;
use crate::bodies::*;
use crate::cells::*;
use crate::foes::{self, Kind, *};
use crate::gen::*;
use crate::light::*;
use crate::maths::*;
use crate::nav::*;
use crate::player::*;
use crate::run::*;
use crate::shots::*;
use crate::site::*;
use crate::stuff::*;

/// A floor of rock and nothing on it.
fn plain() -> Cells {
    let mut w = Cells::new(1);
    fill(&mut w, [0, 1, 0], [256, 10, 256], ROCK);
    w.begin();
    w
}
fn fill(w: &mut Cells, a: Cell, b: Cell, m: Mat) {
    for y in a[1]..b[1] {
        for z in a[2]..b[2] {
            for x in a[0]..b[0] {
                w.set([x, y, z], m);
            }
        }
    }
}
fn count(w: &Cells, m: Mat) -> usize {
    w.mat.iter().filter(|&&n| n == m).count()
}
/// A run on that floor with nobody there.
fn field(class: Class) -> Run {
    let mut r = Run::new(class, 1);
    r.site = Site::new(plain(), 1);
    r.foes.clear();
    r.chests.clear();
    r.layer.shrine = None;
    r.me.p = v3(100.0, 10.0, 100.0);
    (r.yaw, r.pitch) = (0.0, 0.0);
    r.sealed = false;
    r
}

#[test]
fn sand_heaps_and_rests() {
    let mut w = plain();
    fill(&mut w, [100, 20, 100], [108, 40, 108], SAND);
    let n = count(&w, SAND);
    w.begin();
    for _ in 0..400 {
        w.step();
    }
    assert_eq!(count(&w, SAND), n);
    assert_eq!(w.get([104, 20, 104]), AIR, "the pillar should have become a heap");
    assert!((0..256).any(|x| w.get([x, 10, 104]) == SAND && !(100..108).contains(&x)), "and a wider one");
    assert!(w.rests(), "{} chunks still awake", w.awake());
}

#[test]
fn water_finds_its_level() {
    let mut w = plain();
    fill(&mut w, [96, 4, 96], [120, 10, 120], AIR);
    fill(&mut w, [98, 12, 98], [106, 30, 106], WATER);
    let n = count(&w, WATER);
    w.begin();
    for _ in 0..900 {
        w.step();
    }
    let top: Vec<i32> = (97..119).map(|x| (3..40).filter(|&y| w.get([x, y, 108]) == WATER).count() as i32).collect();
    assert!(count(&w, WATER) as f32 > n as f32 * 0.95, "{n} became {}", count(&w, WATER));
    assert!(top.iter().max().unwrap() - top.iter().min().unwrap() <= 2, "{top:?}, {} awake", w.awake());
}

#[test]
fn what_hangs_on_nothing_falls_and_settles() {
    let mut s = Site::new(plain(), 1);
    // A slab on a post, and then the post goes.
    fill(&mut s.w, [90, 30, 90], [110, 33, 110], BRICK);
    fill(&mut s.w, [99, 10, 99], [102, 30, 102], BRICK);
    s.w.begin();
    for _ in 0..30 {
        s.tick();
    }
    assert!(s.bodies.list.is_empty());
    s.dig(v3(100.5, 16.0, 100.5), 4.0, 3);
    for _ in 0..3 {
        s.tick();
    }
    assert!(!s.bodies.list.is_empty(), "the slab should be loose");
    for _ in 0..900 {
        s.tick();
    }
    assert!(s.bodies.list.is_empty(), "{} never came to rest", s.bodies.list.len());
    assert_eq!(s.w.get([95, 31, 95]), AIR);
}

#[test]
fn a_crate_is_sent_off_and_a_chain_is_cut() {
    let mut r = field(Class::Sword);
    fill(&mut r.site.w, [97, 10, 80], [105, 18, 88], CRATE);
    fill(&mut r.site.w, [100, 10, 60], [101, 60, 61], CHAIN);
    r.site.w.begin();
    let b = r.site.slice(v3(100.5, 18.0, 70.0), v3(0.0, 0.0, -1.0), V3::UP, 25.0, 2);
    assert!(b > 0, "a chain should be cut");
    r.site.knock(v3(100.0, 14.0, 88.0), 3.0);
    r.site.shove(v3(100.0, 14.0, 90.0), 9.0, v3(0.0, 20.0, -90.0), true);
    for _ in 0..4 {
        r.site.tick();
    }
    assert!(r.site.bodies.list.iter().any(|b| b.vel.z < -20.0), "the crate should fly");
}

#[test]
fn walks_over_steps_and_rubble() {
    let mut r = field(Class::Sword);
    // Steps of 3, single cells and a strip of sand in the way.
    for k in 0..5 {
        fill(&mut r.site.w, [90, 10, 60 - k * 6], [112, 13 + k * 3, 66 - k * 6], BRICK);
    }
    for x in 90..112 {
        if x % 3 == 0 {
            r.site.w.set([x, 10, 85], ROCK);
            r.site.w.set([x, 10, 80], SAND);
        }
    }
    r.site.w.begin();
    let i = Input { ahead: 1.0, ..Default::default() };
    let mut top = 0.0f32;
    for _ in 0..90 {
        r.tick(&i);
        top = top.max(r.me.p.y);
    }
    assert!(r.me.p.z < 40.0 && top > 24.0, "{:?}, {top}", r.me.p);
}

#[test]
fn jumps_and_climbs_ledges() {
    let mut r = field(Class::Sword);
    fill(&mut r.site.w, [80, 10, 60], [120, 34, 90], BRICK);
    r.site.w.begin();
    for t in 0..80 {
        r.tick(&Input { ahead: 1.0, jump: t > 5 && t < 40, ..Default::default() });
    }
    assert!((r.me.p.y - 34.0).abs() < 0.1, "should have pulled itself up: {:?}", r.me.p);
}

#[test]
fn layers_can_be_walked() {
    for depth in 1..=7 {
        for seed in 0..5 {
            let (mut w, l) = build(depth, seed);
            assert!(!w.solid(l.spawn + V3::UP), "layer {depth} seed {seed}: spawns in a wall");
            // As it is once everything has settled.
            w.begin();
            let mut s = Site::new(w, 1);
            for _ in 0..120 {
                s.tick();
            }
            let fell: usize = s.bodies.list.iter().map(|b| b.cells.len()).sum();
            assert!(fell < 1500, "layer {depth} seed {seed}: {fell} cells fell by themselves");
            let mut nav = Nav::default();
            nav.flood(&s.w, l.exit, 2000);
            let spawn = s.w.cast(l.spawn + V3::UP * 2.0, -V3::UP, 100.0).map(|h| l.spawn + V3::UP * (2.1 - h.t)).unwrap();
            let far = (0..9).filter_map(|k| nav.far_here(spawn + v3((k % 3 * 4 - 4) as f32, 3.0, (k / 3 * 4 - 4) as f32))).min();
            assert!(far.is_some(), "layer {depth} seed {seed}: no way from {:?} to {:?}, {}", spawn, l.exit, nav.around(spawn));
            let got = l.chests.iter().filter(|&&c| nav.far(c + V3::UP).is_some()).count();
            eprintln!("layer {depth} seed {seed}: {} steps, {} foes, {got} of {} chests, {fell} fell, {} awake", far.unwrap(), l.foes.len(), l.chests.len(), s.w.awake());
        }
    }
}

#[test]
fn everybody_stands_and_comes_apart() {
    let mut r = field(Class::Sword);
    for (k, &kind) in foes::KINDS.iter().enumerate() {
        r.spawn(kind, v3(40.0 + k as f32 * 14.0, 10.0, 60.0));
    }
    for _ in 0..120 {
        r.hero.hp = 60.0;
        r.tick(&Input::default());
    }
    for i in 0..r.foes.len() {
        r.strike(i, 1e6, v3(0.0, 0.0, -50.0), Blow::Boom);
        r.foes[i].hp = r.foes[i].hp.min(0.0);
    }
    assert!(r.site.bodies.list.len() > 30, "{}", r.site.bodies.list.len());
}

#[test]
fn light_falls_off() {
    let mut w = plain();
    w.set([100, 20, 100], TORCH);
    w.begin();
    let mut l = Light::new();
    for k in 0..CHUNKS {
        l.look(&w, k);
    }
    l.work(1000);
    let near = l.on(v3(100.0, 10.0, 104.0), V3::UP).x;
    let far = l.on(v3(100.0, 10.0, 150.0), V3::UP).x;
    assert!(near > far && near > 0.3, "{near} and {far}");
}

#[test]
fn boons_say_what_they_do() {
    for b in BOONS {
        let (name, what, most) = b.text();
        for n in 1..=most {
            let s = b.comes_to(n);
            assert!(s.len() < 24 && what.len() < 46 && s.is_ascii(), "{name}: {s}");
        }
        assert!(most < 2 || b.comes_to(1) != b.comes_to(2), "{name}");
    }
}

#[test]
fn each_class_fells_a_skeleton() {
    for class in CLASSES {
        let mut r = field(class);
        r.spawn(Kind::Skeleton, v3(100.0, 10.0, 60.0));
        r.hero.hp = 1000.0;
        let mut t = 0;
        while r.hero.kills == 0 && t < 1500 {
            t += 1;
            let to = r.foes.first().map_or(V3::ZERO, |f| f.a.mid() - r.head());
            let d = r.eye();
            let aim = r.foes.first().map_or(to, |f| f.a.mid() - d);
            r.tick(&Input { yaw: aim.yaw(), pitch: aim.unit().y.asin(), strike: t % 40 < 32, ..Default::default() });
        }
        eprintln!("{class:?}: {t} ticks, {} health lost", 1000.0 - r.hero.hp);
        assert!(r.hero.kills > 0, "{class:?}");
    }
}

#[test]
fn a_bomb_opens_a_wall() {
    let mut r = field(Class::Pick);
    fill(&mut r.site.w, [60, 10, 70], [140, 50, 76], BRICK);
    r.site.w.begin();
    r.tick(&Input { bomb: true, ..Default::default() });
    for _ in 0..200 {
        r.tick(&Input::default());
    }
    let left = count(&r.site.w, BRICK);
    assert!(left < 80 * 40 * 6 - 300, "{left} of {}", 80 * 40 * 6);
}

#[test]
fn a_shot_drops_as_reckoned() {
    let v = lob(V3::ZERO, v3(60.0, 0.0, 0.0), 100.0, 1.0);
    let t = 0.6;
    let y = v.y * t - 0.5 * GRAVITY * t * t;
    assert!((v.x * t - 60.0).abs() < 0.1 && y.abs() < 0.1);
}

/// How long the parts of making a layer take.
#[test]
#[ignore]
fn times() {
    let t = std::time::Instant::now();
    let (w, _) = build(2, 1);
    eprintln!("build {:?}", t.elapsed());
    let mut l = Light::new();
    let t = std::time::Instant::now();
    (0..CHUNKS).for_each(|k| l.look(&w, k));
    eprintln!("look {:?}", t.elapsed());
    let t = std::time::Instant::now();
    l.work(usize::MAX);
    eprintln!("work {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let n: usize = (0..CHUNKS).map(|k| crate::mesh::chunk(&w, &l, k).0.len()).sum();
    eprintln!("mesh {:?}, {n} corners", t.elapsed());
    let t = std::time::Instant::now();
    let a = crate::art::atlas();
    eprintln!("atlas {:?} {}", t.elapsed(), a.len());
    let t = std::time::Instant::now();
    let r = Run::new(Class::Sword, 1);
    eprintln!("run {:?} {}", t.elapsed(), r.foes.len());
}

/// Lets the bot go down by itself, to see how hard it is. SEEDS=n for more, and
/// DEPTH=n for how far.
#[test]
#[ignore]
fn survey() {
    let get = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (seeds, most, from) = (get("SEEDS", 1), get("DEPTH", 6), get("FROM", 1));
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..std::thread::available_parallelism().map_or(4, |n| n.get()) {
            s.spawn(|| loop {
                let k = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                if k >= 6 * seeds as usize {
                    break;
                }
                let (class, seed) = (CLASSES[k % 6], (k / 6) as u32 + 100);
                let mut h = Hero::new(class);
                let mut depth = from;
                let mut out = format!("{:7}", class.stats().name);
                loop {
                    let mut r = Run::at(h.clone(), depth, seed);
                    let mut bot = crate::bot::Bot::default();
                    let (mut lost, mut last) = (0.0, r.hero.hp);
                    while r.phase == Phase::Play && r.tick < 60 * 420 {
                        let i = bot.play(&mut r);
                        r.tick(&i);
                        lost += (last - r.hero.hp).max(0.0);
                        last = r.hero.hp;
                    }
                    let kills = r.hero.kills - h.kills;
                    out += &format!(" | {depth}: {}s {:.1} bars, {kills}/{} L{}", r.tick / 60, lost / r.hero.most(), r.layer.foes.len(), r.hero.level);
                    h = r.hero.clone();
                    match r.phase {
                        Phase::Dead(_) => {
                            out += &format!(" DEAD by {}", r.why);
                            break;
                        }
                        Phase::Play => {
                            out += &format!(" STUCK at {:?}, exit {:?}", r.me.p, r.layer.exit);
                            break;
                        }
                        _ => {}
                    }
                    h.hp = (h.hp + h.most() * 0.25).min(h.most());
                    depth += 1;
                    if depth > most {
                        break;
                    }
                }
                eprintln!("{out}");
            });
        }
    });
}

#[test]
#[ignore]
fn look_at_bot() {
    let get = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let class = CLASSES[get("CLASS", 0) as usize];
    let mut r = Run::at(Hero::new(class), get("DEPTH", 1), get("SEED", 100));
    let mut bot = crate::bot::Bot::default();
    for t in 0..get("TICKS", 6000) {
        let i = bot.play(&mut r);
        r.tick(&i);
        if t % get("EVERY", 120) == 0 {
            eprintln!("{t}: {:?} goal {:?} next {:?} far {:?} still {} ahead {:.1} jump {} ground {} bump {:?} hp {:.0}", r.me.p, bot.goal, bot.nav.next(r.me.p), bot.nav.far(r.me.p), bot.still, i.ahead, i.jump, r.me.ground, r.me.bumped.is_some(), r.hero.hp);
        }
    }
    for b in &r.site.bodies.list {
        eprintln!("999 body {} of {} at {:?} v {:?} spin {:?} age {} still {} r {} met {}", b.cells.len(), info(b.mostly()).name, b.pos, b.vel, b.spin, b.age, b.still, b.radius, b.met);
    }
    eprintln!("{}", bot.nav.around(r.me.p));
    let c = cell(r.me.p);
    for y in (c[1] - 14..c[1] + 20).rev() {
        let row: String = (c[0] - 20..c[0] + 20).map(|x| if firm(r.site.w.get([x, y, c[2]])) { (b'A' + r.site.w.get([x, y, c[2]]) % 26) as char } else { '.' }).collect();
        let row2: String = (c[2] - 20..c[2] + 20).map(|z| if firm(r.site.w.get([c[0], y, z])) { (b'A' + r.site.w.get([c[0], y, z]) % 26) as char } else { '.' }).collect();
        eprintln!("{y:3} {row}  {row2}");
    }
}

#[test]
#[ignore]
fn look_at_ways() {
    let get = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    let (w, l) = build(get("DEPTH", 2), get("SEED", 0));
    let mut site = Site::new(w, 1);
    for _ in 0..get("TICKS", 120) {
        site.tick();
    }
    let w = site.w;
    let mut nav = Nav::default();
    nav.flood(&w, l.exit, 5000);
    for (i, p) in l.rooms.iter().enumerate() {
        let far = (0..200).filter_map(|k| nav.far_here(v3((p.cx + k % 14 * 3 - 21) as f32, p.f as f32 + 1.0, (p.cz + k / 14 * 3 - 21) as f32))).min();
        eprintln!("{i:2} {:?} {},{} cave {} far {far:?} ways {:?}", p.kind, p.cx, p.cz, p.cave, l.ways.iter().filter(|w| w.0 == i || w.1 == i).map(|w| w.0 + w.1 - i).collect::<Vec<_>>());
    }
    let door: Vec<i32> = std::env::var("DOOR").unwrap_or("192,70,160".into()).split(',').map(|v| v.parse().unwrap()).collect();
    for dz in -5..=5 {
        let row: String = (-12..=12).map(|dx| nav.far_here(v3((door[0] + dx * 4) as f32, door[1] as f32 + 1.0, (door[2] + dz * 4) as f32)).map_or("  .".into(), |f| format!("{f:3}"))).collect::<Vec<_>>().join(" ");
        eprintln!("D {row}");
    }
    eprintln!("around {}", nav.around(v3(door[0] as f32, door[1] as f32, door[2] as f32)));
    for y in (door[1] - 4..door[1] + 26).rev() {
        let row: Vec<String> = (-12..=12).map(|d| format!("{:3}", w.get([door[0] + d * 2, y, door[2]]))).collect();
        eprintln!("S {y} {}", row.join(""));
    }
    for z in (-24..24).step_by(1) {
        let p = &l.rooms[get("ROOM", 0) as usize];
        let row: String = (-28..28).map(|x| {
            let h = w.cast(v3((p.cx + x) as f32 + 0.5, p.f as f32 + get("UP", 12) as f32 + 0.5, (p.cz + z) as f32 + 0.5), -V3::UP, 60.0).map_or(-1, |h| p.f as i32 + get("UP", 12) as i32 - h.t as i32 - p.f as i32 + 1);
            if h == 0 { '.' } else if h < 0 { char::from_digit((-h).min(35) as u32, 36).unwrap() } else { (b'A' + h as u8 - 1) as char }
        }).collect();
        eprintln!("{row}");
    }
}
