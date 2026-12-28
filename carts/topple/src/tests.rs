use crate::gen::*;
use crate::maths::*;
use crate::shapes::*;
use crate::stuff::*;
use crate::world::*;

#[test]
fn forms_are_closed_and_fit_together() {
    for (i, f) in forms().iter().enumerate() {
        // Each edge has a face on both sides, or it would leak.
        let mut edges: Vec<(V3, V3)> = Vec::new();
        for face in &f.faces {
            for k in 0..face.at.len() {
                edges.push((face.at[k], face.at[(k + 1) % face.at.len()]));
            }
        }
        for &(a, b) in &edges {
            let back = edges.iter().filter(|e| (e.0 - b).len() < 1e-3 && (e.1 - a).len() < 1e-3).count();
            assert_eq!(back, 1, "form {i}");
        }
        assert!(f.bulk > 0.1 && f.bulk <= 1.001, "form {i}: {}", f.bulk);
    }
    let f = forms();
    // Two ramps side by side hide what is between them, as does a hip.
    assert_eq!(f[RAMP as usize].cover[4], f[RAMP as usize].cover[5]);
    assert_eq!(f[RAMP as usize].cover[0], 1);
    assert_eq!(f[RAMP as usize].cover[1], 0);
    assert_eq!(f[HIP as usize].cover[4], f[RAMP as usize].cover[5]);
    assert_eq!(f[UNDER as usize].cover[2], 1);
    for form in 3..23u8 {
        assert_eq!(turned(turned(form, 1), 3), form);
    }
    // The quarter turn goes from +x to +z.
    assert_eq!(f[(RAMP + 1) as usize].cover[4], 1);
}

#[test]
fn new_towers_stand() {
    for n in 0..TOWERS {
        for seed in 0..6 {
            let mut l = build(n, seed);
            let before = l.world.mat.iter().filter(|&&m| m != AIR).count();
            l.world.shaken = true;
            let (mut loose, mut crushed) = (0, 0);
            for _ in 0..60 {
                let f = l.loads.look(&mut l.world, V3::ZERO);
                loose += f.loose.len();
                crushed += f.crushed.len() + f.severed.len();
            }
            assert_eq!((loose, crushed), (0, 0), "tower {n} seed {seed}");
            let worst = l.loads.sections.iter().map(|s| s.strain).fold(0.0, f32::max);
            println!("tower {n} seed {seed}: {before} cells, loose {loose}, crushed {crushed}, strain {worst}");
        }
    }
}

fn site(n: usize, seed: u64) -> (crate::site::Site, Level) {
    let mut l = build(n, seed);
    let w = std::mem::replace(&mut l.world, World::new(0));
    let loads = std::mem::replace(&mut l.loads, crate::loads::Loads::new(GROUND, 0));
    (crate::site::Site::new(w, loads), l)
}

fn standing(s: &crate::site::Site) -> usize {
    s.world.mat[(GROUND as usize + 1) * LAYER..].iter().filter(|&&m| m != AIR).count()
}

/// Watches it for so many seconds and prints how it goes.
fn watch(s: &mut crate::site::Site, secs: u32) {
    let mut ms = 0.0f32;
    for t in 0..secs * 60 {
        let at = std::time::Instant::now();
        s.step(1.0 / 60.0, |_| false);
        ms = at.elapsed().as_secs_f32().mul_add(1e3, 0.0).max(ms);
        if t % 60 == 59 {
            let worst = s.loads.sections.iter().enumerate().max_by(|a, b| a.1.strain.total_cmp(&b.1.strain)).unwrap();
            let big = s.bodies.list.iter().map(|b| b.cells.len()).max().unwrap_or(0);
            println!("{:5.1}s {ms:5.2} ms, {} stand, {} bodies ({} awake), biggest {big}, strain {:.2} at {}, crumbs {}, left {:.2}", t as f32 / 60.0, standing(s), s.bodies.list.len(),
                s.bodies.list.iter().filter(|b| !b.asleep).count(), worst.1.strain, worst.0, s.crumbs.len(), worst.1.left);
            ms = 0.0;
        }
        s.crumbs.clear();
        s.stirs.clear();
    }
}

#[test]
fn cut_on_one_side_it_topples_that_way() {
    let (mut s, l) = site(2, 1);
    let before = standing(&s);
    let d = WAYS[(l.gate + 1) % 4];
    for y in 32..35 {
        for z in 16..48 {
            for x in 16..48 {
                let k = (x as f32 - 31.5) * d[0] as f32 + (z as f32 - 31.5) * d[1] as f32;
                if k > 3.0 {
                    s.world.set([x, y, z], AIR, CUBE);
                }
            }
        }
    }
    watch(&mut s, 20);
    assert!(standing(&s) < before / 2);
}

#[test]
fn eaten_from_below_it_comes_down() {
    let (mut s, _) = site(2, 1);
    let before = standing(&s);
    let mut r = Rng::new(4);
    for blow in 0..60 {
        let a = r.between(0.0, 3.0);
        let p = v3(32.0 + a.cos() * 12.0, r.between(33.0, 40.0), 32.0 + a.sin() * 12.0);
        s.strike(p, 2.4, 80.0, V3::ZERO);
        println!("blow {blow}");
        watch(&mut s, 2);
        if standing(&s) < before / 2 {
            return;
        }
    }
    panic!("it still stands");
}

#[test]
fn there_is_a_way_down() {
    use crate::nav::Nav;
    for n in 0..TOWERS {
        for seed in 0..12 {
            let l = build(n, seed);
            let to = cell(l.boat);
            let path = Nav::new().path(&l.world, l.start, 90_000, |c| (c[0] - to[0]).abs() + (c[2] - to[2]).abs() < 3, None);
            let long = path.as_ref().map(|p| p.len());
            if long.is_none() {
                let p = Nav::new().path(&l.world, l.start, 90_000, |_| false, Some(l.boat)).unwrap();
                panic!("tower {n} seed {seed}: ends at {:?} of {:?}, {:?}", p.last(), l.rooms, l.flights);
            }
            println!("tower {n} seed {seed}: {} steps, {} chests, {} posts", long.unwrap(), l.chests.len(), l.posts.len());
        }
    }
}

/// How long towers last if nobody is there, and how a bot fares in them.
/// `SEEDS=n` for more of them.
#[test]
#[ignore]
fn survey() {
    use crate::bot::Bot;
    use crate::legs::Input;
    use crate::run::*;
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(4u64);
    let one = move |n: usize| {
        let mut out = String::new();
        let mut last = Vec::new();
        for seed in 0..seeds {
            let mut r = Run::new(n, seed);
            // Out of harm's way.
            while r.tick < 60 * 400 && r.stands > 0.45 {
                r.hp = 100.0;
                r.me.p = v3(1.0, 100.0, 1.0);
                r.me.v = V3::ZERO;
                r.tick(&Input::default());
                r.cues.clear();
                r.site.crumbs.clear();
            }
            last.push(r.tick / 60);
        }
        out += &format!("tower {n}: alone it falls after {last:?} s\n");
        for seed in 0..seeds {
            let mut r = Run::new(n, seed);
            let mut bot = Bot::default();
            let (mut most, mut all) = (0.0f32, 0.0);
            while r.phase == Phase::Play && r.tick < 60 * 400 {
                let i = bot.play(&mut r);
                let at = std::time::Instant::now();
                r.tick(&i);
                let ms = at.elapsed().as_secs_f32() * 1e3;
                most = most.max(ms);
                all += ms;
                r.cues.clear();
                r.site.crumbs.clear();
            }
            out += &format!("  seed {seed}: {:?} {} after {} s at storey {} of {}, hp {:.0}, {} chests, stands {:.2}, wrecker {:.0}, {:.2} ms a tick, at most {most:.1}\n", r.phase, r.why, r.time / 60, r.lowest, r.storeys,
                r.hp, r.chests_open(), r.stands, r.wrecker.hp, all / r.tick as f32);
        }
        out
    };
    std::thread::scope(|s| {
        let all: Vec<_> = (0..TOWERS).map(|n| s.spawn(move || one(n))).collect();
        all.into_iter().for_each(|t| print!("{}", t.join().unwrap()));
    });
}

fn light_of(w: &World) -> crate::mesh::Light {
    let k = |v: f32| v3(v, v, v);
    crate::mesh::Light { sun: PLANS[5].sun.unit(), shine: k(0.6), sky: k(0.4), gloom: k(0.2), lamps: (0..CELLS).filter(|&i| w.mat[i] == LAMP).map(place).collect() }
}

/// Triangles in no particular order.
fn heap(c: &[amigo_sdk::d3::Corner]) -> Vec<[[u32; 6]; 3]> {
    let bits = |c: &amigo_sdk::d3::Corner| [c.at[0].to_bits(), c.at[1].to_bits(), c.at[2].to_bits(), c.u.to_bits(), c.v.to_bits(), c.rgba];
    let mut all: Vec<_> = c.chunks_exact(3).map(|t| [bits(&t[0]), bits(&t[1]), bits(&t[2])]).collect();
    all.sort();
    all
}

#[test]
fn a_skin_that_is_mended_is_as_good_as_new() {
    use crate::mesh::*;
    let (mut s, _) = site(2, 1);
    let light = light_of(&s.world);
    let mut skins: Vec<Skin> = (0..CHUNKS).map(|_| Skin::default()).collect();
    let mut r = Rng::new(7);
    for round in 0..12 {
        for (k, skin) in skins.iter_mut().enumerate() {
            if std::mem::replace(&mut s.world.dirty[k], Dirt::Clean) != Dirt::Clean {
                // Not enough to light them all at once.
                skin.renew(&mut s.world, k, &light, &mut 40);
            }
        }
        assert!(!s.world.fresh.contains(&true));
        let a = r.between(0.0, 6.28);
        let p = v3(32.0 + a.cos() * 12.0, r.between(33.0, 50.0), 32.0 + a.sin() * 12.0);
        s.strike(p, 2.4, if round % 3 == 0 { 12.0 } else { 80.0 }, V3::ZERO);
        s.world.set(cell(p), BRICK, RAMP);
    }
    s.world.fresh.fill(true);
    for (k, skin) in skins.iter_mut().enumerate() {
        let mut new = Skin::default();
        let mut w = World { mat: s.world.mat.clone(), form: s.world.form.clone(), hurt: s.world.hurt.clone(), fresh: s.world.fresh.clone(), ..World::new(0) };
        new.renew(&mut w, k, &light, &mut usize::MAX.clone());
        if s.world.dirty[k] != Dirt::Clean {
            skin.renew(&mut s.world, k, &light, &mut 0);
        }
        skin.relight();
        while skin.unlit() {
            skin.light(&s.world, k, &light, &mut 100);
        }
        let (a, b) = (heap(&skin.corners), heap(&new.corners));
        assert_eq!(a.len(), b.len(), "chunk {k}");
        // Light that is off by less than can be seen is left as it is.
        for (a, b) in a.iter().flatten().zip(b.iter().flatten()) {
            assert_eq!(a[..5], b[..5], "chunk {k}");
            assert!((0..4).all(|i| (a[5] >> (i * 8) & 255).abs_diff(b[5] >> (i * 8) & 255) < 4), "chunk {k}: {:x} {:x}", a[5], b[5]);
        }
    }
}

/// What a piece looks like may not depend on how often it has been broken:
/// each side keeps the colours it had in the tower.
#[test]
fn pieces_keep_their_light() {
    use crate::mesh::*;
    let (mut s, _) = site(2, 1);
    let light = light_of(&s.world);
    let skins: Vec<Skin> = (0..CHUNKS).map(|k| {
        let mut skin = Skin::default();
        skin.renew(&mut s.world, k, &light, &mut usize::MAX.clone());
        skin
    }).collect();
    // Where a triangle is, without its picture; and the whole of it.
    let spot = |t: &[[u32; 6]; 3]| t.map(|c| [c[0], c[1], c[2]]);
    let was: std::collections::HashMap<_, _> = skins.iter().flat_map(|s| heap(&s.corners)).map(|t| (spot(&t), t)).collect();
    let piece: Vec<Cell> = (0..CELLS).filter(|&i| s.world.mat[i] != AIR).map(place).filter(|c| c[1] > 40 && c[1] < 47 && c[0] > 36).collect();
    let id = s.let_go(&piece).unwrap();
    let root = s.bodies.get(id).unwrap().root;
    let peel = Peel::new(s.bodies.list.iter().flat_map(|b| &b.cells), &skins);
    let mut rng = Rng::new(3);
    for _ in 0..4 {
        let (mut old, mut all) = (0, 0);
        for b in &s.bodies.list {
            assert_eq!(b.root, root);
            for t in heap(&peel.cover(b, &light)) {
                all += 1;
                if let Some(before) = was.get(&spot(&t)) {
                    assert_eq!(t, *before);
                    old += 1;
                }
            }
        }
        println!("{} bodies: {old} of {all} triangles as they were", s.bodies.list.len());
        assert!(old * 4 > all);
        let big = s.bodies.list.iter().max_by_key(|b| b.cells.len()).unwrap();
        let (id, at) = (big.id, big.pos);
        s.bodies.shatter(id, 5, at, &mut rng);
    }
}

#[test]
#[ignore]
fn meshes_take_so_long() {
    use crate::mesh::*;
    let mut l = build(5, 1);
    let light = light_of(&l.world);
    let mut all = 0;
    let at = std::time::Instant::now();
    let mut most = (0.0f32, 0);
    for k in 0..CHUNKS {
        let t = std::time::Instant::now();
        let mut skin = Skin::default();
        skin.renew(&mut l.world, k, &light, &mut usize::MAX.clone());
        let n = skin.corners.len();
        most = if t.elapsed().as_secs_f32() > most.0 { (t.elapsed().as_secs_f32(), n) } else { most };
        all += n;
    }
    println!("{all} corners in {:?}, at most {:.2} ms for {}", at.elapsed(), most.0 * 1e3, most.1);
}

mod moves {
    use super::*;
    use crate::actor::*;
    use crate::legs::*;
    use crate::loads::Loads;
    use crate::run::DT;
    use crate::site::Site;

    /// A long floor at height 10, with whatever `more` puts on it. The player
    /// starts at (10, 10, 32) and looks along +x.
    fn yard(more: impl Fn(&mut World)) -> (Site, Actor, Legs) {
        let mut w = World::new(1);
        for z in 0..64 {
            for x in 0..64 {
                w.set([x, 9, z], STONE, CUBE);
            }
        }
        more(&mut w);
        let mut a = Actor::new(v3(10.0, 10.0, 32.0), 0.34, crate::legs::TALL);
        a.ground = true;
        (Site::new(w, Loads::new(9, 20)), a, Legs::new())
    }
    fn wall(w: &mut World, x: std::ops::Range<i32>, y: std::ops::Range<i32>, z: std::ops::Range<i32>) {
        for y in y {
            for z in z.clone() {
                for x in x.clone() {
                    w.set([x, y, z], STONE, CUBE);
                }
            }
        }
    }
    const EAST: Input = Input { ahead: 1.0, side: 0.0, yaw: std::f32::consts::FRAC_PI_2, pitch: 0.0, jump: false, slide: false, hook: false, strike: false, bomb: false, prop: false };

    /// Goes on for so many ticks, with what `keys` makes of each.
    fn go(s: &mut Site, a: &mut Actor, l: &mut Legs, n: u32, keys: impl Fn(u32, &Actor) -> Input) -> Vec<Move> {
        let mut done = Vec::new();
        for t in 0..n {
            let i = keys(t, a);
            l.step(a, s, &i, DT);
            done.append(&mut l.done);
        }
        done
    }

    #[test]
    fn runs_and_goes_up_ramps_and_slabs() {
        let (mut s, mut a, mut l) = yard(|w| {
            for z in 28..36 {
                w.set([14, 10, z], STONE, RAMP);
                for x in 15..30 {
                    w.set([x, 10, z], STONE, CUBE);
                    if x > 16 {
                        w.set([x, 11, z], STONE, if x < 18 { SLAB } else { CUBE });
                    }
                }
            }
        });
        let did = go(&mut s, &mut a, &mut l, 90, |_, _| EAST);
        assert!(a.p.x > 18.0 && (a.p.y - 12.0).abs() < 0.1, "{:?}", a.p);
        assert!(!did.contains(&Move::Climb), "that needs no hands");
    }

    #[test]
    fn pulls_itself_up_a_ledge_but_not_a_cliff() {
        for (high, up) in [(1, true), (2, true), (3, true), (5, false)] {
            let (mut s, mut a, mut l) = yard(|w| wall(w, 16..30, 10..10 + high, 28..36));
            go(&mut s, &mut a, &mut l, 140, |_, a| Input { jump: a.p.x > 14.6 && a.p.y < 11.3, ..EAST });
            assert_eq!(a.p.y > 9.9 + high as f32 && a.p.x > 16.0, up, "{high} high: {:?}", a.p);
        }
    }

    #[test]
    fn runs_along_a_wall_over_a_gap() {
        // No floor from 16 to 25, and a wall beside.
        let gap = |w: &mut World| {
            for z in 0..64 {
                for x in 16..25 {
                    w.set([x, 9, z], AIR, CUBE);
                }
            }
        };
        let over = |wall_there: bool| {
            let (mut s, mut a, mut l) = yard(|w| {
                gap(w);
                if wall_there {
                    wall(w, 12..40, 10..16, 33..35);
                }
            });
            a.p.z = 32.4;
            let did = go(&mut s, &mut a, &mut l, 150, |_, a| Input { yaw: EAST.yaw + 0.1, jump: a.p.x > 14.8 && a.p.x < 15.6, ..EAST });
            (a, did)
        };
        let (a, did) = over(true);
        assert!(did.contains(&Move::WallRun), "{did:?}");
        assert!(a.p.x > 25.0 && a.p.y > 9.9, "{:?} {did:?}", a.p);
        let (a, _) = over(false);
        assert!(a.p.y < 9.0, "without the wall it is too far: {:?}", a.p);
    }

    #[test]
    fn jumps_from_wall_to_wall() {
        let (mut s, mut a, mut l) = yard(|w| {
            wall(w, 8..14, 10..30, 34..36);
            wall(w, 8..14, 10..30, 29..31);
        });
        let (mut most, mut n, mut yaw, mut was) = (0.0f32, 0, 0.0, false);
        for _ in 0..240 {
            // At a wall: round, and off it.
            let jump = !was && (a.ground || a.bumped.is_some());
            if jump && !a.ground {
                yaw = std::f32::consts::PI - yaw;
            }
            was = jump;
            l.step(&mut a, &mut s, &Input { yaw, jump, ..EAST }, DT);
            n += l.done.iter().filter(|m| **m == Move::WallJump).count();
            most = most.max(a.p.y);
        }
        assert!(n >= 3 && most > 14.0, "{n} jumps, as high as {most}");
    }

    #[test]
    fn slides_under_what_it_cant_walk_under() {
        let bar = |w: &mut World| wall(w, 18..20, 11..14, 20..44);
        let (mut s, mut a, mut l) = yard(bar);
        go(&mut s, &mut a, &mut l, 120, |_, _| EAST);
        assert!(a.p.x < 18.0, "{:?}", a.p);
        let (mut s, mut a, mut l) = yard(bar);
        go(&mut s, &mut a, &mut l, 120, |_, a| Input { slide: a.p.x > 14.0 && a.p.x < 21.0, ..EAST });
        assert!(a.p.x > 21.0, "{:?}", a.p);
        assert_eq!(a.h, crate::legs::TALL);
    }

    #[test]
    fn a_cloak_makes_a_fall_long_and_soft() {
        let fall = |jump: bool| {
            let (mut s, mut a, mut l) = yard(|w| wall(w, 4..13, 10..24, 28..36));
            a.p.y = 24.0;
            let did = go(&mut s, &mut a, &mut l, 260, |t, _| Input { jump: jump && t > 40, ahead: if t < 230 { 1.0 } else { 0.0 }, ..EAST });
            let hard = did.iter().filter_map(|m| if let Move::Land(v) = m { Some(*v) } else { None }).fold(0.0, f32::max);
            (a.p.x, hard)
        };
        let (plain, hard) = fall(false);
        let (far, soft) = fall(true);
        assert!(hard > 20.0 && soft < 15.0, "{hard} {soft}");
        assert!(far > plain - 12.0);
    }

    #[test]
    fn the_hook_pulls_it_up() {
        let (mut s, mut a, mut l) = yard(|w| wall(w, 18..24, 20..22, 28..36));
        let mut most = 0.0f32;
        for t in 0..80 {
            l.step(&mut a, &mut s, &Input { pitch: 0.7, hook: t > 5, ahead: 0.0, ..EAST }, DT);
            most = most.max(a.p.y);
        }
        assert!(most > 15.0, "as high as {most}");
        // And lets go when what it holds is gone.
        l.step(&mut a, &mut s, &EAST, DT);
        l.step(&mut a, &mut s, &Input { pitch: 0.7, hook: true, ..EAST }, DT);
        for z in 28..36 {
            for x in 18..24 {
                s.world.set([x, 20, z], AIR, CUBE);
                s.world.set([x, 21, z], AIR, CUBE);
            }
        }
        l.step(&mut a, &mut s, &Input { pitch: 0.7, hook: true, ..EAST }, DT);
        assert!(l.rope.is_none());
    }

    #[test]
    fn rides_on_what_falls() {
        let (mut s, mut a, mut l) = yard(|w| {
            wall(w, 0..30, 4..9, 20..44);
            wall(w, 8..14, 24..26, 29..35);
        });
        a.p = v3(11.0, 26.0, 32.0);
        let piece: Vec<Cell> = (0..72).map(|i| [8 + i % 6, 24 + i / 36, 29 + i / 6 % 6]).collect();
        let id = s.let_go(&piece).unwrap();
        let mut rode = 0;
        for _ in 0..200 {
            s.step(DT, |_| false);
            l.step(&mut a, &mut s, &Input::default(), DT);
            rode += (a.on == Some(id)) as u32;
        }
        assert!(rode > 40, "{rode}");
        assert!(a.p.y > 9.9 && a.p.y < 14.0 && !a.stuck, "{:?}", a.p);
    }
}

#[test]
fn what_is_kept_comes_back() {
    use crate::save::Kept;
    let mut k = Kept { speed: 1.4, upside: true, music: false, ..Kept::default() };
    assert!(k.note(0, 900, 3000));
    assert!(!k.note(0, 800, 2000));
    assert_eq!(k.open, 2);
    assert_eq!(k.best[0], (900, 2000));
    assert_eq!(Kept::read(&k.write()), Some(k));
    assert_eq!(Kept::read(b"nonsense"), None);
    assert_eq!(Kept::read(&k.write()[..20]), None);
}

#[test]
fn a_bot_gets_out_of_the_first_tower() {
    use crate::bot::Bot;
    use crate::run::*;
    let won = (0..6).filter(|&seed| {
        let mut r = Run::new(0, seed);
        let mut bot = Bot::default();
        while r.phase == Phase::Play && r.tick < 60 * 200 {
            let i = bot.play(&mut r);
            r.tick(&i);
            r.cues.clear();
            r.site.crumbs.clear();
        }
        matches!(r.phase, Phase::Won(_))
    }).count();
    assert!(won >= 4, "{won} of 6");
}
