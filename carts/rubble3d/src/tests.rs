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
pub fn plain() -> Cells {
    let mut w = Cells::new(1);
    fill(&mut w, [0, 1, 0], [320, 10, 320], ROCK);
    w.begin();
    w
}
pub fn fill(w: &mut Cells, a: Cell, b: Cell, m: Mat) {
    for y in a[1]..b[1] {
        for z in a[2]..b[2] {
            for x in a[0]..b[0] {
                w.set([x, y, z], m);
            }
        }
    }
}
pub fn count(w: &Cells, m: Mat) -> usize {
    w.mat.iter().filter(|&&n| n == m).count()
}
/// A run on that floor with nobody there.
pub fn field(class: Class) -> Run {
    let mut r = Run::new(class, 1);
    r.site = Site::new(plain(), 1);
    r.foes.clear();
    r.chests.clear();
    r.stalls.clear();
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
    fill(&mut r.site.w, [80, 10, 20], [120, 34, 90], BRICK);
    r.site.w.begin();
    for t in 0..80 {
        r.tick(&Input { ahead: 1.0, jump: t > 5 && t < 40, ..Default::default() });
    }
    assert!((r.me.p.y - 34.0).abs() < 0.1, "should have pulled itself up: {:?}", r.me.p);
}

#[test]
fn layers_can_be_walked() {
    for depth in 1..=7 {
        for seed in 0..8 {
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
            nav.flood(&s.w, l.exit, 4000);
            let spawn = s.w.cast(l.spawn + V3::UP * 2.0, -V3::UP, 260.0).map(|h| l.spawn + V3::UP * (2.1 - h.t)).unwrap();
            let far = (0..9).filter_map(|k| nav.far_here(spawn + v3((k % 3 * 4 - 4) as f32, 3.0, (k / 3 * 4 - 4) as f32))).min();
            assert!(far.is_some(), "layer {depth} seed {seed}: no way from {:?} to {:?}", spawn, l.exit);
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

/// Lamps that come, go and are walled in are put right one by one: that has to
/// come to what counting all of them would.
#[test]
fn light_that_changes_is_right_in_the_end() {
    let mut w = Cells::new(5);
    let put = |w: &mut Cells, l: &mut Light, lo: Cell, hi: Cell, m: Mat| {
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    w.set([x, y, z], m);
                }
            }
        }
        for k in 0..CHUNKS {
            if std::mem::take(&mut w.dirty[k]) {
                l.look(w, k);
            }
        }
        l.work(1);
    };
    let mut l = Light::new();
    put(&mut w, &mut l, [80, 80, 80], [200, 84, 200], STONE);
    put(&mut w, &mut l, [120, 90, 120], [123, 93, 123], TORCH);
    put(&mut w, &mut l, [160, 90, 130], [163, 93, 133], TORCH);
    put(&mut w, &mut l, [138, 85, 100], [145, 110, 170], STONE);
    put(&mut w, &mut l, [120, 90, 120], [123, 92, 123], AIR);
    put(&mut w, &mut l, [100, 90, 150], [103, 93, 153], LAVA);
    put(&mut w, &mut l, [138, 88, 128], [145, 98, 138], AIR);
    while !l.settled() {
        l.work(3);
    }
    let mut new = Light::new();
    (0..CHUNKS).for_each(|k| new.look(&w, k));
    while !new.settled() {
        new.work(3);
    }
    let mut most = 0.0f32;
    for k in 0..4000 {
        let p = v3(90.0 + (k % 20) as f32 * 5.0, 87.0 + (k / 400) as f32 * 4.0, 90.0 + (k / 20 % 20) as f32 * 5.0);
        let (a, b) = (l.on(p, V3::UP), new.on(p, V3::UP));
        most = most.max((a - b).len());
        // A lamp that is a little brighter than it was isn't counted again.
        assert!((a - b).len() < 0.06 + b.len() * 0.08, "{p:?}: {a:?} instead of {b:?}");
    }
    println!("off by {most} at most");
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
    while !l.settled() {
        l.work(1000);
    }
    let near = l.on(v3(100.0, 10.0, 104.0), V3::UP).x;
    let far = l.on(v3(100.0, 10.0, 150.0), V3::UP).x;
    assert!(near > far && near > 0.3, "{near} and {far}");
}

#[test]
fn cards_say_what_things_do() {
    for class in CLASSES {
        let of = BOONS.iter().map(|b| (b.text(), b.ladder(class), b.rank().1)).chain(MODS.iter().map(|m| (m.text(), m.ladder(class), MOD_MAX)));
        for ((name, what), all, most) in of {
            assert!(what.is_ascii() && what.len() < 60, "{name}");
            for r in &all {
                assert!(r.at.len() == most as usize && r.width() < 116, "{name}: {} {:?}", r.what, r.at);
            }
            assert!(most < 2 || all.iter().any(|r| r.at[0] != r.at[1]), "{name}");
        }
    }
}

#[test]
fn each_class_fells_a_skeleton() {
    for class in CLASSES {
        let mut r = field(class);
        r.spawn(Kind::Skeleton, v3(100.0, 10.0, 70.0));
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
    r.tick(&Input { tool: true, ..Default::default() });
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
    while !l.settled() {
        l.work(1000);
    }
    eprintln!("work {:?}", t.elapsed());
    let t = std::time::Instant::now();
    let n: usize = (0..CHUNKS).map(|k| crate::mesh::chunk(&w, &l, k).hard.len()).sum();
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
                if k >= 9 * seeds as usize {
                    break;
                }
                let (class, seed) = (CLASSES[k % 9], (k / 9) as u32 + 100);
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
                            out += &format!(" STUCK at {:?}, seed {seed}, goal {:?}", r.me.p, bot.goal);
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

/// Every way between two rooms that can't be gone, over many layers.
#[test]
#[ignore]
fn blocked_ways() {
    let get = |k: &str, d: u32| std::env::var(k).ok().and_then(|v| v.parse().ok()).unwrap_or(d);
    for depth in get("DEPTH", 1)..=get("DEPTH", 7) {
        for seed in get("FROM", 0)..get("FROM", 0) + get("SEEDS", 5) {
            let (w, l) = build(depth, seed);
            let mut s = Site::new(w, 1);
            for _ in 0..60 {
                s.tick();
            }
            let mut nav = Nav::default();
            nav.flood(&s.w, l.exit, 5000);
            let far: Vec<bool> = l.rooms.iter().map(|p| (0..900).any(|k| nav.far_here(v3((p.cx + k % 30 * 6 - 87) as f32, p.f as f32 + 1.0, (p.cz + k / 30 * 6 - 87) as f32)).is_some())).collect();
            for &(a, b) in &l.ways {
                if far[a] != far[b] {
                    let (p, q) = (l.rooms[a], l.rooms[b]);
                    let mid = (p.mid() + q.mid()) * 0.5;
                    eprintln!("BLOCKED {depth} {seed}: {a} {:?} {} to {b} {:?} {} at {},{},{}", p.kind, far[a], q.kind, far[b], mid.x, mid.y, mid.z);
                }
            }
        }
    }
}

#[test]
fn a_bot_gets_through_the_first_layer() {
    for class in [Class::Sword, Class::Pick] {
        let mut r = Run::at(Hero::new(class), 1, 102);
        let mut bot = crate::bot::Bot::default();
        while r.phase == Phase::Play && r.tick < 60 * 240 {
            let i = bot.play(&mut r);
            r.tick(&i);
        }
        assert!(r.phase == Phase::Down, "{} after {} s: {:?} {}", class.stats().name, r.tick / 60, r.phase, r.why);
        assert!(r.hero.kills > 0 && r.hero.level > 0);
    }
}

#[test]
fn nothing_lodges_in_the_way_down() {
    let mut r = Run::at(Hero::new(Class::Sword), 1, 3);
    let e = r.layer.exit;
    r.me.p = e + v3(20.0, 2.0, 0.0);
    let c = cell(e);
    for z in -14..14 {
        for x in -14..14 {
            r.site.w.put(index([c[0] + x, c[1] + 2, c[2] + z]), WOOD, 0);
        }
    }
    r.sealed = false;
    for _ in 0..40 {
        r.tick(&Input::default());
    }
    assert!(!firm(r.site.w.get([c[0], c[1] + 2, c[2]])) && !firm(r.site.w.get([c[0] + 6, c[1] + 2, c[2] - 6])));
}

#[test]
fn what_is_kept_comes_back() {
    let mut h = Hero::new(Class::Staff);
    (h.level, h.gold, h.kills, h.hp) = (4, 77, 21, 12.5);
    h.give(Tool::Rift);
    h.mods[3] = 2;
    h.boons[2] = 2;
    h.relics = 0b1_0000_0000_0101;
    let k = crate::save::Kept { speed: 1.4, upside: true, best: 5, wins: 1, class: 4, run: Some((99, 4, h)), ..Default::default() };
    let b = k.write();
    assert_eq!(crate::save::Kept::read(&b).as_ref(), Some(&k));
    // As it was before there were relics: without that one word.
    let mut was = b.clone();
    was[3] = b'2';
    let at = 4 + 4 * (6 + 13);
    was.drain(at..at + 4);
    let old = crate::save::Kept::read(&was).unwrap().run.unwrap().2;
    let h = &k.run.as_ref().unwrap().2;
    assert!(old.relics == 0 && old.mods == h.mods && old.tools == h.tools && old.gold == h.gold);
    // Cut short anywhere, it is no save or one without a run, and no crash.
    for n in 0..b.len() {
        assert!(crate::save::Kept::read(&b[..n]).is_none_or(|k| k.run.is_none()));
    }
}

#[test]
fn old_saves_are_read() {
    let w = |all: &[u32]| b"RB31".iter().copied().chain(all.iter().flat_map(|v| v.to_le_bytes())).collect::<Vec<u8>>();
    let one = 1.0f32.to_bits();
    // A bow (3 of the old six) on layer 4, with 5 bombs; boons 1 to 20 in turn.
    let mut b = vec![one, 2, 5, 1, 3, 1, 99, 4, 3, 40.0f32.to_bits(), 6, one, 0, 5, 1, 30, 900];
    b.extend((0..20).map(|k| (k % 3) as u32));
    let k = crate::save::Kept::read(&w(&b)).unwrap();
    let (seed, depth, h) = k.run.unwrap();
    assert_eq!((k.best, seed, depth, h.class, h.level, h.count(Tool::Bomb)), (5, 99, 4, Class::Bow, 6, 5));
    assert_eq!((h.has(Boon::Edge), h.has(Boon::Swift), h.fit(Mod::Flaming), h.fit(Mod::Frost), h.has(Boon::Regrowth)), (1, 2, 1, 2, 1));
}

/// A foe in front of somebody with everything at its best.
fn duel(class: Class, level: u32) -> Run {
    let mut r = field(class);
    (r.hero.level, r.hero.hp) = (level, 1000.0);
    r.spawn(Kind::Brute, v3(100.0, 10.0, 80.0));
    r.tick(&Input::default());
    r.foes[0].hp = 100000.0;
    r.foes[0].most = 100000.0;
    r
}
fn at_foe(r: &Run) -> Input {
    let to = r.foes.first().map_or(V3::ZERO, |f| f.a.mid() - r.eye());
    Input { yaw: to.yaw(), pitch: to.unit().y.asin(), ..Default::default() }
}

#[test]
fn specials_grow() {
    for class in CLASSES {
        let mut did = Vec::new();
        for level in crate::specials::TIERS {
            let mut r = duel(class, level);
            for t in 0..260 {
                let mut i = at_foe(&r);
                // The spear is called back.
                i.special = t == 5 || class == Class::Spear && t == 120;
                r.hero.hp = 1000.0;
                r.tick(&i);
            }
            assert!(r.tricks.lance.is_none(), "the spear is back in hand");
            // What the level alone adds doesn't count.
            did.push((100000.0 - r.foes[0].hp) / r.hero.grown());
        }
        eprintln!("{class:?}: {did:.0?}");
        assert!(did[0] > 0.0, "{class:?} does nothing");
        assert!(did[3] >= did[0] * 0.95, "{class:?} gets worse: {did:?}");
    }
}

#[test]
fn mods_do_something() {
    let run = |class: Class, m: Option<Mod>| {
        let mut r = duel(class, 5);
        r.hero.gold = 50;
        r.hero.hp = 40.0;
        // A second one near by, for whatever jumps.
        r.spawn(Kind::Skeleton, v3(106.0, 10.0, 74.0));
        if let Some(m) = m {
            r.hero.mods[m as usize] = 3;
        }
        let mut most = [0; 5];
        let (mut blows, mut healed) = (0, 0.0f32);
        for t in 0..400 {
            let mut i = at_foe(&r);
            i.strike = t % 40 < 32;
            r.hero.hp = 40.0;
            r.tick(&i);
            healed += (r.hero.hp - 40.0).max(0.0);
            let f = &r.foes[0];
            for (a, b) in most.iter_mut().zip([f.burn, f.chill.max(f.frozen), f.poison, f.bleed, f.raw]) {
                *a = b.max(*a);
            }
            blows = r.arm.blows;
        }
        let gold = r.hero.gold + r.drops.iter().map(|d| if let crate::stalls::Loot::Coins(n) = d.what { n } else { 0 }).sum::<u32>();
        (100000.0 - r.foes[0].hp + (200.0 - r.foes.get(1).map_or(0.0, |f| f.hp)), most, blows, healed, gold)
    };
    for class in [Class::Sword, Class::Bow, Class::Mason] {
        let bare = run(class, None);
        eprintln!("{class:?} {bare:.0?}");
        assert!(bare.0 > 100.0);
        for m in MODS {
            let got = run(class, Some(m));
            eprintln!("  {m:?} {got:.0?}");
            let shows = match m {
                Mod::Flaming => got.1[0] > 0,
                Mod::Frost => got.1[1] > 0,
                Mod::Venom => got.1[2] > 0,
                Mod::Serrated => got.1[3] > 0,
                Mod::Drinker => got.3 > bare.3,
                Mod::Gilded => got.4 > bare.4,
                // These show elsewhere: on walls, rubble, what lies about, the killed.
                Mod::Long | Mod::Magnet | Mod::Delving | Mod::Shatter | Mod::Reaper | Mod::Caustic | Mod::Quick | Mod::Keen => got.0 > bare.0 * 0.6,
                Mod::Blasting => got.1[0] > 0 && got.0 > bare.0 * 0.8,
                _ => got.0 > bare.0,
            };
            assert!(shows, "{class:?} {m:?}: {got:?}, bare {bare:?}");
        }
    }
}

#[test]
fn tools_work_and_run_out() {
    for t in TOOLS {
        let mut r = duel(Class::Sword, 3);
        fill(&mut r.site.w, [80, 10, 40], [120, 60, 60], ROCK);
        r.site.w.begin();
        r.hero.tools = vec![(t, 2)];
        let rock = count(&r.site.w, ROCK);
        let mut i = at_foe(&r);
        if t == Tool::Planks {
            i.pitch = 0.5;
        }
        r.tick(&Input { tool: true, ..i });
        assert_eq!(r.hero.count(t), if t == Tool::Grapple { 2 } else { 1 }, "{t:?}");
        let (mut seen, mut cold) = (0, 0);
        for _ in 0..120 {
            let i = at_foe(&r);
            r.hero.hp = 1000.0;
            r.tick(&i);
            seen += r.tricks.decoy.is_some() as u32;
            cold = cold.max(r.foes[0].frozen);
        }
        let f = &r.foes[0];
        let hurt = f.hp < 100000.0;
        let fine = match t {
            Tool::Bomb | Tool::AcidVial | Tool::Rift => hurt,
            Tool::FrostFlask => hurt && cold > 0,
            Tool::OilFlask => count(&r.site.w, OIL) > 50,
            Tool::Planks => count(&r.site.w, BEAM) > 100,
            Tool::Drill => count(&r.site.w, ROCK) + 800 < rock,
            Tool::Blink => (r.me.p - v3(100.0, 10.0, 100.0)).len() > 8.0,
            Tool::Grapple => r.me.p.z < 86.0,
            Tool::Decoy => seen > 100,
        };
        assert!(fine, "{t:?}: {} {} {}", f.hp, f.chill, r.me.p.z);
    }
}

#[test]
fn stalls_take_what_they_ask() {
    use crate::stalls::*;
    let mut r = field(Class::Sword);
    // The trial and the waystone, which sells nothing, have tests of their own.
    for kind in STALLS.into_iter().filter(|k| !matches!(k, StallKind::Trial | StallKind::Waystone)) {
        r.stalls.push(Stall { kind, p: r.me.p, used: false, offer: None });
    }
    for k in 0..r.stalls.len() {
        r.browse(k);
        let had = r.cards.expect("something on offer");
        r.tick(&Input { leave: true, ..Default::default() });
        assert!(r.cards.is_none() && !r.stalls[k].used);
        r.browse(k);
        assert_eq!(r.cards, Some(had), "the same as before");
        r.hero.gold = 0;
        let shop = r.stalls[k].kind == StallKind::Shop;
        assert_eq!(r.choose(1), !shop, "nothing on credit");
        if shop {
            r.hero.gold = 1000;
            assert!(r.choose(1) && r.hero.gold < 1000 && r.cards.is_some_and(|p| p.cards[1].is_none()));
            assert!(!r.choose(1), "it is sold");
            r.cards = None;
        } else {
            assert!(r.stalls[k].used && r.cards.is_none());
        }
    }
    assert_eq!((r.hero.curses, r.hero.mods.iter().sum::<u8>()), (1, 1));
}

#[test]
fn begins_nowhere() {
    let r = Run::nowhere();
    assert!(r.foes.is_empty());
    crate::art::atlas();
}
