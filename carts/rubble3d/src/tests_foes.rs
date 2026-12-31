//! Everybody that is against the player: that each does what it is for.

use crate::arms::*;
use crate::cells::*;
use crate::foes::{Kind, KINDS, *};
use crate::lords::PIECES;
use crate::maths::*;
use crate::run::*;
use crate::stuff::*;
use crate::tests::*;
use crate::tricks::Effect;

/// A field with walls round it and a ceiling over it.
fn hall(class: Class) -> Run {
    let mut r = field(class);
    fill(&mut r.site.w, [30, 10, 0], [34, 90, 200], BRICK);
    fill(&mut r.site.w, [170, 10, 0], [174, 90, 200], BRICK);
    fill(&mut r.site.w, [30, 10, 0], [174, 90, 4], BRICK);
    fill(&mut r.site.w, [30, 10, 170], [174, 90, 174], BRICK);
    fill(&mut r.site.w, [30, 90, 0], [174, 100, 174], BRICK);
    r.site.w.begin();
    r
}

fn put(r: &mut Run, k: Kind, p: V3) -> u32 {
    r.spawn(k, p);
    let f = r.fresh.iter_mut().find(|f| f.kind == k).unwrap();
    f.awake = true;
    f.id
}

/// Everybody gets at a player who only stands there.
#[test]
fn everybody_hurts() {
    let mut idle = Vec::new();
    for kind in KINDS {
        if matches!(kind, Kind::Egg | Kind::Link) || kind.wild() {
            continue;
        }
        let mut r = hall(Class::Sword);
        let (mut lost, mut first, mut moves) = (0.0, 0, Vec::new());
        let id = put(&mut r, kind, v3(100.0, if matches!(kind, Kind::Bat | Kind::Gazer) { 30.0 } else { 10.0 }, 48.0));
        for t in 0..1500 {
            r.hero.hp = 500.0;
            r.arm.poison = 0;
            r.tick(&Input::default());
            if r.hero.hp < 500.0 {
                lost += 500.0 - r.hero.hp;
                first = if first == 0 { t } else { first };
            }
            if let Some(State::Wind(m)) = r.foes.iter().find(|f| f.id == id).map(|f| f.state) {
                if !moves.contains(&m) {
                    moves.push(m);
                }
            }
        }
        eprintln!("{kind:?}: {lost:.0} lost in 25 s, first at {first}; {moves:?}");
        if lost == 0.0 {
            idle.push(kind);
        }
    }
    assert!(idle.is_empty(), "{idle:?}");
}

/// Who does what when, to look at: `KIND=Queen cargo test ... trace`.
#[test]
#[ignore]
fn trace() {
    let kind = KINDS.into_iter().find(|k| format!("{k:?}") == std::env::var("KIND").unwrap()).unwrap();
    let mut r = hall(Class::Sword);
    let id = put(&mut r, kind, v3(100.0, 10.0, 48.0));
    let mut was = State::Go;
    for t in 0..1500 {
        r.hero.hp = 500.0;
        r.tick(&Input::default());
        let Some(f) = r.foes.iter().find(|f| f.id == id) else { break };
        if f.state != was || t % 100 == 0 {
            eprintln!("{t}: {:?} {:?} at {:.0?} from {:.0?}, wait {}, {:.0} lost", f.state, f.mode, f.a.p.arr(), r.me.p.arr(), f.wait, 500.0 - r.hero.hp);
            was = f.state;
        }
    }
}

/// Everybody can be killed, and gives something for it.
#[test]
fn everybody_can_be_killed() {
    for kind in KINDS {
        if matches!(kind, Kind::Egg | Kind::Link) || kind.wild() {
            continue;
        }
        let mut r = hall(Class::Hammer);
        put(&mut r, kind, v3(100.0, if matches!(kind, Kind::Bat | Kind::Gazer) { 30.0 } else { 10.0 }, 60.0));
        let mut t = 0;
        // Those it calls up may well die first, and are worth nothing.
        while (r.hero.kills == 0 || r.foes.iter().any(|f| f.kind == kind && !f.raised)) && t < 4000 {
            t += 1;
            r.hero.hp = 500.0;
            let i = r.foes.iter().position(|f| f.kind == kind && !f.hidden());
            if let Some(i) = i.filter(|_| t % 20 == 0) {
                r.strike(i, 24.0, v3(0.0, 0.0, -30.0), Blow::Blade);
            }
            r.tick(&Input::default());
        }
        assert!(r.hero.kills > 0, "{kind:?} has {:?} left", r.foes.iter().map(|f| (f.kind, f.hp)).next());
        for _ in 0..5 {
            r.tick(&Input::default());
        }
        assert!(r.foes.iter().all(|f| !f.kind.thing()), "{kind:?} leaves pieces");
        assert!(r.hero.xp > 0.0 || r.hero.level > 1, "{kind:?} gives nothing: {} kills, {:?}", r.hero.kills, r.drops.iter().map(|d| d.what).collect::<Vec<_>>());
        assert!(!kind.boss() || r.drops.len() > 3, "{kind:?}");
    }
}

#[test]
fn a_husk_gets_up_unless_it_burns() {
    for (burns, great) in [(false, false), (true, false), (false, true)] {
        let mut r = hall(Class::Sword);
        put(&mut r, Kind::Husk, v3(100.0, 10.0, 60.0));
        if great {
            r.fresh[0].grow();
        }
        r.tick(&Input::default());
        let mut falls = 0;
        for t in 0..1200 {
            r.hero.hp = 500.0;
            if r.foes.is_empty() {
                break;
            }
            if burns {
                r.foes[0].ail(Effect::Burn, 60);
            }
            if t % 10 == 0 && r.foes[0].state != State::Do(Move::Heap) {
                let by = r.foes[0].most * 0.4;
                r.strike(0, by, V3::ZERO, Blow::Edge);
                falls += (r.foes[0].state == State::Do(Move::Heap)) as u32;
            }
            r.tick(&Input::default());
        }
        assert!(r.foes.is_empty());
        assert_eq!(falls, if burns { 0 } else if great { 2 } else { 1 });
    }
}

#[test]
fn elites_do_as_their_names_say() {
    let dead = |e: Elite| {
        let mut r = hall(Class::Sword);
        put(&mut r, Kind::Skeleton, v3(100.0, 10.0, 60.0));
        let was = r.fresh[0].most;
        r.fresh[0].set_apart(e);
        assert!(r.fresh[0].most > was);
        for _ in 0..30 {
            r.tick(&Input::default());
        }
        let trail = (0..NX as i32 / 2).any(|x| (40..95).any(|z| (10..16).any(|y| r.site.w.get([x, y, z]) == FIRE)));
        r.strike(0, 9e3, V3::ZERO, Blow::Edge);
        r.tick(&Input::default());
        (r, trail)
    };
    let (r, _) = dead(Elite::Splitting);
    assert_eq!(r.foes.len(), 2);
    assert!(r.foes.iter().all(|f| f.elite.is_none() && f.raised));
    let (mut r, trail) = dead(Elite::Molten);
    assert!(trail && count(&r.site.w, LAVA) > 5, "{trail}, {}", count(&r.site.w, LAVA));
    r.tick(&Input::default());
    let (mut r, _) = dead(Elite::Volatile);
    assert_eq!(r.omens.len(), 1);
    r.me.p = v3(100.0, 10.0, 66.0);
    for _ in 0..40 {
        r.tick(&Input::default());
    }
    assert!(r.hero.hp < r.hero.most(), "it should have gone off");
    let (r, _) = dead(Elite::Frosted);
    assert!(count(&r.site.w, SNOW) > 5);
}

#[test]
fn great_ones_are_larger() {
    for kind in KINDS {
        let mut r = field(Class::Sword);
        r.spawn(kind, v3(100.0, 10.0, 60.0));
        let (r0, h0, hp0) = (r.fresh[0].a.r, r.fresh[0].a.h, r.fresh[0].most);
        r.fresh[0].grow();
        let f = &r.fresh[0];
        assert_eq!(f.great, kind.great().is_some());
        if f.great {
            assert!(f.a.r > r0 && f.a.h > h0 && f.most > hp0 * 1.9 && f.kit().name != kind.kit().name);
            // Through doors, which are 42 high.
            assert!(f.a.h < 36.0, "{kind:?} is {}", f.a.h);
        }
    }
}

#[test]
fn shamans_heal() {
    let mut r = hall(Class::Sword);
    let id = put(&mut r, Kind::Brute, v3(140.0, 10.0, 40.0));
    put(&mut r, Kind::Shaman, v3(110.0, 10.0, 40.0));
    r.tick(&Input::default());
    r.foes[0].hp *= 0.3;
    let was = r.foes[0].hp;
    let mut most: f32 = 0.0;
    for _ in 0..500 {
        r.hero.hp = 500.0;
        r.tick(&Input::default());
        most = most.max(r.foes.iter().find(|f| f.id == id).map_or(0.0, |f| f.hp));
    }
    assert!(most > was * 1.5, "{was} became {most}");
}

#[test]
fn the_worm_is_one() {
    let mut r = hall(Class::Sword);
    put(&mut r, Kind::Worm, v3(100.0, 10.0, 50.0));
    let (mut out, mut apart, mut under) = (0, 0.0f32, 0);
    for _ in 0..1500 {
        r.hero.hp = 500.0;
        r.tick(&Input::default());
        let mut line: Vec<_> = r.foes.iter().map(|f| (if f.kind == Kind::Worm { -1 } else { f.tally as i32 }, f.a.p, f.hidden())).collect();
        line.sort_by_key(|l| l.0);
        assert_eq!(line.len(), PIECES as usize + 1);
        out = out.max(line.iter().filter(|l| !l.2).count());
        under += line[0].2 as u32;
        for w in line.windows(2) {
            apart = apart.max((w[0].1 - w[1].1).len());
        }
    }
    eprintln!("{out} pieces out at once, {apart:.0} apart at most, {under} ticks below");
    assert!(out >= 5 && apart < 26.0);
}

#[test]
fn the_glutton_chokes_on_kegs() {
    let mut r = hall(Class::Sword);
    put(&mut r, Kind::Glutton, v3(100.0, 10.0, 60.0));
    r.tick(&Input::default());
    let was = r.foes[0].hp;
    r.foes[0].to(State::Do(Move::Gulp), 90);
    r.foes[0].yaw = (v3(100.0, 0.0, 90.0) - r.foes[0].a.p).yaw();
    fill(&mut r.site.w, [97, 10, 84], [104, 19, 91], KEG);
    r.site.w.begin();
    for _ in 0..90 {
        r.hero.hp = 500.0;
        r.tick(&Input::default());
    }
    assert!(r.foes[0].hp < was * 0.95, "{} of {was}", r.foes[0].hp);
}

/// Draws everybody into a picture: `OUT=/tmp/all.ppm`.
#[test]
#[ignore]
fn portraits() {
    let (w, h, n) = (240usize, 220usize, 7usize);
    let rows = KINDS.len().div_ceil(n);
    let mut pic = vec![40u8; w * n * h * rows * 3];
    let mut deep = vec![f32::MAX; w * n * h * rows];
    for (i, kind) in KINDS.into_iter().enumerate() {
        let f = Foe::new(kind, V3::ZERO, 0.6, 1, 1);
        let k = (150.0 / f.a.h.max(f.a.r * 2.4)).min(8.0);
        let fig = crate::figure::foe(kind);
        for (p, (m, at)) in fig.parts.iter().zip(fig.stand(&f.pose())) {
            for y in 0..p.size[1] * 2 {
                for z in 0..p.size[2] * 2 {
                    for x in 0..p.size[0] * 2 {
                        let c = p.vox[(y / 2 * p.size[2] + z / 2) * p.size[0] + x / 2];
                        if c == 0 {
                            continue;
                        }
                        let q = at + m.apply(v3(x as f32 * 0.5 + 0.25, y as f32 * 0.5 + 0.25, z as f32 * 0.5 + 0.25));
                        // From in front, and a little above.
                        let (sx, sy, d) = (-q.x, q.y - q.z * -0.3, q.z);
                        let (px, py) = ((i % n * w + w / 2) as f32 + sx * k, ((i / n + 1) * h) as f32 - 30.0 - sy * k);
                        let shade = if y == 0 || c == 0 { 0.7 } else { 1.0 } * if x % 2 == 0 { 0.9 } else { 1.0 };
                        let s = (k * 0.6).ceil() as i32;
                        for b in -s / 2..=s / 2 {
                            for a in -s / 2..=s / 2 {
                                let (px, py) = (px as i32 + a, py as i32 + b);
                                if px < 0 || py < 0 || px >= (w * n) as i32 || py >= (h * rows) as i32 {
                                    continue;
                                }
                                let o = py as usize * w * n + px as usize;
                                if d < deep[o] {
                                    deep[o] = d;
                                    for t in 0..3 {
                                        pic[o * 3 + t] = ((c >> (16 - 8 * t) & 255) as f32 * shade) as u8;
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    let mut out = format!("P6 {} {} 255\n", w * n, h * rows).into_bytes();
    out.extend(pic);
    std::fs::write(std::env::var("OUT").unwrap(), out).unwrap();
}
/// Draws every kind of room from above, without its ceiling and two of its
/// walls: `OUT` is a folder, `ONLY` some of them.
#[test]
#[ignore]
fn rooms() {
    use crate::gen::Room::*;
    let only = std::env::var("ONLY").unwrap_or_default();
    let seed: u32 = std::env::var("SEED").map_or(3, |v| v.parse().unwrap());
    let all = [
        Barracks, Gallows, Glacier, Nest, Works, Boiler, Dynamo, Tomb, Sinkhole, Colonnade, Gaol, Tower, Seam, Geode, Aqueduct, Sanctum, Silo, Caldera, Niches, Nave,
        Crevasse, Court, Roots, Comb, Clock, Pyramid, Street, Hall, Store,
    ];
    let depth = std::env::var("DEPTH").map_or(1, |v| v.parse().unwrap());
    let rares = crate::gen::RARES.map(|r| (Hall, Some(r)));
    for (kind, rare) in all.map(|k| (k, None)).into_iter().chain(rares) {
        let name = rare.map_or(format!("{kind:?}"), |r| format!("R{r:?}"));
        if !only.is_empty() && !only.split(',').any(|o| o == name) {
            continue;
        }
        let (w, p, extras) = crate::gen::show(depth, seed, kind, rare, std::env::var("CAVE").is_ok(), std::env::var("WELL").is_ok());
        let (wide, high) = (560usize, 470usize);
        let mut pic = vec![20u8; wide * high * 3];
        // Every ray goes down and away, the same way for all.
        let d = v3(0.55, -0.62, 0.56).unit();
        let right = d.cross(V3::UP).unit();
        let up = right.cross(d);
        let mid = v3(p.cx as f32, p.f as f32 + 40.0, p.cz as f32);
        for y in 0..high {
            for x in 0..wide {
                let q = mid + right * ((x as f32 - wide as f32 / 2.0) * 0.55) + up * ((high as f32 / 2.0 - y as f32) * 0.55) - d * 230.0;
                let mut t = 0.0;
                // Through the roof of a cave, and what grows from it.
                let mut open = !p.cave;
                while t < 460.0 {
                    let r = q + d * t;
                    let c = cell(r);
                    let inn = c[0] > p.cx - p.hx && c[2] > p.cz - p.hz && c[1] < p.f + p.h - 8 && c[0] < p.cx + p.hx + 3 && c[2] < p.cz + p.hz + 3 && c[1] > 1;
                    let m = if inn { w.get(c) } else { AIR };
                    open |= inn && m == AIR && c[1] < p.f + 58;
                    if m != AIR && open {
                        let i = info(m);
                        let h = (hash(c[0], c[1], c[2]) & 255) as f32 / 255.0;
                        let rgb = crate::art::mix(i.dark, i.light, 0.3 + h * 0.4);
                        // Lit by which side of the cell it came in at.
                        let e = (r - low(c)).arr().map(|v| (v - 0.5).abs());
                        let k = if e[1] > e[0] && e[1] > e[2] { 1.0 } else if e[0] > e[2] { 0.7 } else { 0.5 };
                        for (n, s) in [16, 8, 0].into_iter().enumerate() {
                            pic[(y * wide + x) * 3 + n] = ((rgb >> s & 255) as f32 * k) as u8;
                        }
                        break;
                    }
                    t += 0.33;
                }
            }
        }
        for (e, at) in &extras {
            let o = *at + V3::UP * 4.0 - mid;
            let (x, y) = ((o.dot(right) / 0.55 + wide as f32 / 2.0) as usize, (high as f32 / 2.0 - o.dot(up) / 0.55) as usize);
            let c = match e {
                crate::gen::Extra::Foe(_) | crate::gen::Extra::Elite(..) => [255, 40, 40],
                crate::gen::Extra::Gadget(..) => [60, 255, 255],
                _ => [255, 230, 60],
            };
            for (dx, dy) in (0..36).map(|k| (k % 6, k / 6)) {
                if x + dx < wide && y + dy < high {
                    pic[((y + dy) * wide + x + dx) * 3..][..3].copy_from_slice(&c);
                }
            }
        }
        let mut out = format!("P6 {wide} {high} 255\n").into_bytes();
        out.extend(pic);
        std::fs::write(format!("{}/{name}.ppm", std::env::var("OUT").unwrap()), out).unwrap();
        eprintln!("{name}: {} extras", extras.len());
    }
}

/// How long each tick takes of what a watched run is: `RUN=6,1234`.
#[test]
#[ignore]
fn slow_ticks() {
    let v: Vec<u32> = std::env::var("RUN").unwrap().split(',').map(|v| v.parse().unwrap()).collect();
    let (w, l) = crate::gen::build(v[0], v[1] & 0xFFFF);
    let mut r = Run::within(crate::bot::veteran(v[0], v[1]), v[0], v[1] & 0xFFFF, (w, l));
    let mut bot = crate::bot::Bot::default();
    let mut all = Vec::new();
    for t in 0..std::env::var("TICKS").map_or(400, |t| t.parse().unwrap()) {
        let i = bot.play(&mut r);
        let from = std::time::Instant::now();
        r.tick(&i);
        all.push((from.elapsed().as_micros(), t, r.site.bodies.list.len(), r.site.w.awake(), r.foes.len(), r.shots.len()));
    }
    all.sort_by_key(|a| std::cmp::Reverse(a.0));
    for a in all.iter().take(12) {
        eprintln!("{} us at tick {}: {} bodies, {} chunks awake, {} foes, {} shots", a.0, a.1, a.2, a.3, a.4, a.5);
    }
}
