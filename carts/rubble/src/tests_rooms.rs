//! Tests of the floors: their plans, their rooms, and who is in them.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::tests::on_floor;
use crate::world::*;

// -------------------------------------------------------------------- pictures

/// Reads the colours of a part of the world that is loaded.
pub(crate) fn shoot(w: &World, x: i32, y: i32, pw: i32, ph: i32, mut put: impl FnMut(i32, i32, [u8; 3])) {
    for i in 0..pw * ph {
        let (xx, yy) = (x + i % pw, y + i / pw);
        let c = w.grid.raw(xx, yy);
        let m = (c >> 8) as Mat;
        let p = if m == BODY {
            let b = w.bodies[c as u8 as usize].as_ref().unwrap();
            let (lx, ly) = b.pose.local(xx as f32 + 0.5, yy as f32 + 0.5);
            let (bx, by) = ((lx + b.cx).floor().clamp(0.0, b.w as f32 - 1.0) as i32, (ly + b.cy).floor().clamp(0.0, b.h as f32 - 1.0) as i32);
            b.px[(by * b.w + bx) as usize].to_le_bytes()
        } else {
            color(m, c as u8).to_le_bytes()
        };
        if p[3] > 0 {
            put(xx - x, yy - y, [p[0], p[1], p[2]]);
        }
    }
}

/// Draws every room of some floors, foes as boxes, for looking at: run with
/// `SHEET=folder cargo test sheet -- --ignored`.
#[test]
#[ignore]
fn sheet() {
    let dir = std::env::var("SHEET").unwrap();
    let list = std::env::var("WHAT").unwrap_or_default();
    for item in list.split(',') {
        let v: Vec<i32> = item.split(':').map(|v| v.parse().unwrap()).collect();
        let (seed, depth, biome, twist) = (v[0] as u32, v[1], BIOMES[v[2] as usize], TWISTS[v[3] as usize]);
        let route = Route { biome, twist };
        let mut run = on_floor(seed, Class::Sword);
        run.depth = depth;
        run.route = route;
        run.world = World::new(Floor::new(seed, depth, route));
        run.arrive();
        let (w, h) = (run.world.floor.w * ROOM_W, run.world.floor.h * ROOM_H);
        let mut px = vec![[24u8, 20, 32]; (w * h) as usize];
        for i in 0..run.world.floor.rooms.len() {
            let (x, y, theme, style) = { let r = &run.world.floor.rooms[i]; (r.x * ROOM_W, r.y * ROOM_H, r.theme, r.style) };
            run.world.focus((x + 128) as f32, (y + 96) as f32);
            for _ in 0..90 {
                run.world.step();
            }
            println!("{seed} {biome:?} {i}: {theme:?} {style} dist {} visited {} bodies {:?}", run.world.floor.rooms[i].dist, run.world.grid.visited, run.world.stats());
            shoot(&run.world, x, y, ROOM_W, ROOM_H, |xx, yy, p| px[((y + yy) * w + x + xx) as usize] = p);
        }
        let mut dot = |x: i32, y: i32, c: [u8; 3]| {
            if x >= 0 && y >= 0 && x < w && y < h {
                px[(y * w + x) as usize] = c;
            }
        };
        for m in &run.mobs {
            let (x, y) = (m.a.x as i32, m.a.y as i32);
            let c = [90 + (m.kind as u32 * 71 % 160) as u8, 40 + (m.kind as u32 * 37 % 200) as u8, 60 + (m.kind as u32 * 113 % 190) as u8];
            for i in 0..m.a.w * m.a.h {
                dot(x + i % m.a.w, y + i / m.a.w, if m.elite.is_some() && i % 3 == 0 { [255, 255, 0] } else { c });
            }
        }
        for s in &run.sites {
            for i in 0..12 * 12 {
                dot(s.x - 6 + i % 12, s.y - 12 + i / 12, [255, 0, 255]);
            }
        }
        for (_, a) in &run.loot {
            for i in 0..36 {
                dot(a.x as i32 + i % 6, a.y as i32 + i / 6, [0, 255, 200]);
            }
        }
        for c in &run.world.floor.cracks {
            for i in 0..c.w.max(c.h) {
                dot(c.x + i % c.w, c.y + i % c.h, [255, 0, 0]);
            }
        }
        for &(x, y) in &run.torches {
            dot(x, y, [255, 160, 0]);
            dot(x, y + 1, [255, 160, 0]);
        }
        for (p, c) in [(run.world.floor.well.unwrap_or((-99, 0)), [80, 80, 255]), (run.world.floor.exit_pos(), [80, 255, 80]), (run.world.floor.start_pos(), [255, 255, 255])] {
            for i in 0..14 * 20 {
                dot(p.0 - 7 + i % 14, p.1 - 20 + i / 14, c);
            }
        }
        if std::env::var("REACH").is_ok() {
            let (sx, sy) = if std::env::var("REACH").unwrap() == "2" { run.world.floor.exit_pos() } else { run.world.floor.start_pos() };
            let r = Reach::from(&run.world.floor, sx, sy);
            println!("0 reach from {sx} {sy}: {}", r.seen.iter().filter(|s| **s).count());
            for y in 0..h {
                for x in 0..w {
                    if r.seen[(y / 2 * r.w + x / 2) as usize] {
                        px[(y * w + x) as usize][1] |= 90;
                    }
                }
            }
        }
        for y in 0..h {
            for x in 0..w {
                if x % ROOM_W == 0 || y % ROOM_H == 0 {
                    px[(y * w + x) as usize] = [255, 255, 255];
                }
            }
        }
        let mut out = format!("P6 {w} {h} 255\n").into_bytes();
        out.extend(px.iter().flatten());
        std::fs::write(format!("{dir}/f{seed}_{depth}_{}_{}.ppm", v[2], v[3]), out).unwrap();
    }
}

/// Draws rooms that belong to one kind of dungeon, and the rare ones: every
/// layout, by itself and at its biggest, on a sheet for each theme. Run with
/// `SHEET=folder cargo test signature -- --ignored`, and `ONLY=Geode` for one.
#[test]
#[ignore]
fn signature_sheets() {
    let dir = std::env::var("SHEET").unwrap();
    let only = std::env::var("ONLY").unwrap_or_default();
    let mut best = std::collections::BTreeMap::<String, (u32, i32, Route, Vec<usize>)>::new();
    for i in 0..2400u32 {
        let (depth, biome) = (2 + (i % 6) as i32, BIOMES[(i / 6) as usize % BIOMES.len()]);
        let route = Route { biome, twist: Twist::Plain };
        let f = Floor::new(i, depth, route);
        for (k, r) in f.rooms.iter().enumerate() {
            let own = r.theme == Theme::Rare || f.den.own.iter().any(|o| o.0 == r.theme && o.0 as usize > Theme::Colonnade as usize);
            if !own || r.open & (LEFT | UP) != 0 || !format!("{:?}", r.theme).contains(&only) {
                continue;
            }
            let mut cells = vec![k];
            let (mut w, mut h) = (1, 1);
            while f.rooms[k + w - 1].open & RIGHT != 0 {
                w += 1;
            }
            while f.rooms[k + (h - 1) * f.w as usize].open & DOWN != 0 {
                h += 1;
            }
            for c in 1..w * h {
                cells.push(k + c / w * f.w as usize + c % w);
            }
            let name = format!("{:?}_{:02}_{}", r.theme, r.style, if w * h > 1 { format!("{w}x{h}") } else { String::new() });
            best.entry(name).or_insert((i, depth, route, cells));
        }
    }
    let list: Vec<_> = best.into_iter().collect();
    std::thread::scope(|s| {
        for part in 0..4 {
            let (list, dir) = (&list, &dir);
            s.spawn(move || {
                for (name, (seed, depth, route, cells)) in list.iter().skip(part).step_by(4) {
                    let mut run = on_floor(*seed, Class::Sword);
                    (run.depth, run.route) = (*depth, *route);
                    run.world = World::new(Floor::new(*seed, *depth, *route));
                    run.arrive();
                    let (a, b) = { let r = &run.world.floor.rooms; (&r[cells[0]], &r[*cells.last().unwrap()]) };
                    let (x0, y0, w, h) = (a.x * ROOM_W, a.y * ROOM_H, (b.x - a.x + 1) * ROOM_W, (b.y - a.y + 1) * ROOM_H);
                    let mut px = vec![[60u8, 56, 74]; (w * h) as usize];
                    for &c in cells {
                        let (x, y) = { let r = &run.world.floor.rooms[c]; (r.x * ROOM_W, r.y * ROOM_H) };
                        run.world.focus((x + 128) as f32, (y + 96) as f32);
                        for _ in 0..120 {
                            run.world.step();
                        }
                        shoot(&run.world, x, y, ROOM_W, ROOM_H, |xx, yy, p| px[((y - y0 + yy) * w + x - x0 + xx) as usize] = p);
                    }
                    let mut dot = |a: Actor, c: [u8; 3]| {
                        for i in 0..a.w * a.h {
                            let (x, y) = (a.x as i32 - x0 + i % a.w, a.y as i32 - y0 + i / a.w);
                            if (0..w).contains(&x) && (0..h).contains(&y) {
                                px[(y * w + x) as usize] = c;
                            }
                        }
                    };
                    run.mobs.iter().for_each(|m| dot(m.a, [230, 60, 60]));
                    run.sites.iter().for_each(|s| dot(Actor::new(s.x as f32, s.y as f32, 12, 12), [255, 0, 255]));
                    run.loot.iter().for_each(|l| dot(l.1, [0, 255, 200]));
                    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
                    out.extend(px.iter().flatten());
                    std::fs::write(format!("{dir}/{name}.ppm"), out).unwrap();
                }
            });
        }
    });
}

// ------------------------------------------------------------------- the plans

/// Every biome, twist and depth turns up among these, and then some that are
/// past the way out.
fn floors(n: u32) -> impl Iterator<Item = Floor> {
    (0..n + n / 3).map(move |i| {
        let depth = if i < n { 1 + (i % LAST_FLOOR as u32) as i32 } else { LAST_FLOOR + 1 + (i % 7) as i32 };
        let route = Route { biome: BIOMES[(i / 7) as usize % BIOMES.len()], twist: TWISTS[(i + i / 7) as usize % TWISTS.len()] };
        Floor::new(i.wrapping_mul(7919) ^ 0xA5, depth, if depth == 1 && i % 2 == 0 { FIRST } else { route })
    })
}

fn tag(f: &Floor) -> String {
    format!("seed {} depth {} {:?}", f.seed, f.depth, f.route)
}

fn count_of(f: &Floor, t: impl Fn(&Thing) -> bool) -> usize {
    f.rooms.iter().flat_map(|r| &r.things).filter(|x| t(&x.0)).count()
}

#[test]
fn doors_and_open_walls_meet() {
    for f in floors(980) {
        assert_ne!(f.start, f.exit);
        for r in &f.rooms {
            assert!(r.dist < i32::MAX, "{}: every room can be reached", tag(&f));
            assert_eq!(r.open & !r.doors, 0);
            for (d, back, dx, dy) in [(LEFT, RIGHT, -1, 0), (RIGHT, LEFT, 1, 0), (UP, DOWN, 0, -1), (DOWN, UP, 0, 1)] {
                if r.doors & d != 0 {
                    let to = &f.rooms[f.room_at((r.x + dx) * ROOM_W, (r.y + dy) * ROOM_H).expect("doors lead somewhere")];
                    assert!(to.doors & back != 0 && (r.open & d != 0) == (to.open & back != 0), "{}", tag(&f));
                    assert!(r.open & d == 0 || r.theme == to.theme || matches!((r.theme, to.theme), (Theme::Arena, Theme::Exit) | (Theme::Exit, Theme::Arena)));
                }
            }
        }
    }
}

#[test]
fn every_biome_has_its_dungeons_and_every_rare_room_turns_up() {
    let (mut dens, mut rares, mut hubs, mut long, mut high) = (std::collections::HashMap::new(), std::collections::HashMap::new(), 0, 0, 0);
    let (mut n, mut with) = (0, 0);
    for f in floors(1960) {
        *dens.entry(f.den.name).or_insert(0) += 1;
        n += 1;
        let v: Vec<&Room> = f.rooms.iter().filter(|r| r.theme == Theme::Rare).collect();
        assert!(v.len() < 2, "{}", tag(&f));
        for r in &v {
            with += 1;
            *rares.entry(r.style).or_insert(0) += 1;
            // Nobody arrives there by a shaft.
            assert!(r.doors & (UP | DOWN) == 0 && r.open == 0, "{}", tag(&f));
        }
        let hub = f.rooms.iter().any(|r| r.open & (RIGHT | DOWN) == RIGHT | DOWN && r.theme != Theme::Arena);
        hubs += (hub && f.den.shape == Shape::Hub) as i32;
        long += f.rooms.iter().any(|r| r.open == LEFT | RIGHT) as i32;
        high += f.rooms.iter().any(|r| r.open == UP | DOWN) as i32;
        for r in &f.rooms {
            assert!(!f.den.own.iter().any(|o| o.0 == r.theme) || r.open == 0 || crate::rooms::is_wide(r.theme) || crate::rooms::is_tall(r.theme), "{}: {:?}", tag(&f), r.theme);
        }
    }
    println!("{dens:?}\n{rares:?}\n{with} rare rooms on {n} floors, {hubs} hubs, {long} with a long hall, {high} with a high shaft");
    assert_eq!(dens.len(), 27);
    assert_eq!(rares.len(), crate::rares::RARES.len());
    assert!(with * 100 > n * 20 && with * 100 < n * 50);
    assert!(hubs > 100 && long > 100 && high > 60);
}

#[test]
fn every_floor_has_its_sites_and_its_boss() {
    let (mut wells, mut tools, mut aside, mut n) = (0, 0, 0, 0);
    for f in floors(980) {
        // What a rare room has is on top of that.
        let site = |k: SiteKind| f.rooms.iter().filter(|r| r.theme != Theme::Rare).flat_map(|r| &r.things).filter(|t| matches!(t.0, Thing::Site(s) if s == k)).count();
        let proud = (f.route.twist == Twist::Proud) as usize;
        assert_eq!(site(SiteKind::Armory), 1 + proud, "{}", tag(&f));
        assert_eq!(site(SiteKind::Shop), (f.depth > 1) as usize, "{}", tag(&f));
        assert!(site(SiteKind::Shrine) + site(SiteKind::Fountain) > 0, "{}", tag(&f));
        let bosses: Vec<Foe> = f.rooms.iter().flat_map(|r| &r.things).filter_map(|t| match t.0 {
            Thing::Foe(k) | Thing::Elite(k, _) if k.is_boss() => Some(k),
            _ => None,
        }).collect();
        assert_eq!(bosses, f.boss().into_iter().collect::<Vec<_>>(), "{}", tag(&f));
        if f.boss().is_none() {
            assert!(f.well.is_some(), "{}", tag(&f));
        }
        wells += f.well.is_some() as i32;
        tools += count_of(&f, |t| matches!(t, Thing::Tool(_)));
        aside += f.rooms.iter().filter(|r| matches!(r.theme, Theme::Armory | Theme::Shop | Theme::Shrine) && !r.on_path).count();
        n += f.rooms.iter().filter(|r| matches!(r.theme, Theme::Armory | Theme::Shop | Theme::Shrine)).count();
        // Foes keep to dry places, and off the arrival.
        let (sx, sy) = f.start_pos();
        for r in &f.rooms {
            for &(t, x, y) in &r.things {
                if matches!(t, Thing::Foe(_) | Thing::Elite(..) | Thing::Great(_)) {
                    assert!(r.theme != Theme::Start && ((x - sx).abs() > 120 || (y - sy).abs() > 60), "{}: {t:?} by the start", tag(&f));
                }
            }
        }
    }
    println!("{wells} wells in 980, {} tools a floor, {} of sites off the way", tools as f32 / 980.0, aside as f32 / n as f32);
    assert!(aside * 10 > n * 9);
}

/// Where a hammer bearer can get to without breaking anything: a box of 8 by
/// 14, on a grid of 2 cells, jumping 44 high and 58 far.
pub(crate) struct Reach {
    w: i32,
    h: i32,
    seen: Vec<bool>,
}

const RISE: usize = 22;
const PHASES: usize = RISE + 4;

impl Reach {
    /// From a place on a floor, as counted from the floor's corner.
    pub(crate) fn from(f: &Floor, x: i32, y: i32) -> Reach {
        let (px0, py0, pw, ph) = f.bounds();
        let (cw, _) = f.chunks();
        let mut px = vec![ROCK; (pw * ph) as usize];
        for c in 0..f.chunks().0 * f.chunks().1 {
            let (cx, cy) = (c % cw, c / cw);
            for (i, m) in f.paint(cx + px0 / CHUNK, cy + py0 / CHUNK).into_iter().enumerate() {
                px[((cy * CHUNK + i as i32 / CHUNK) * pw + cx * CHUNK + i as i32 % CHUNK) as usize] = m;
            }
        }
        let at = |x: i32, y: i32| px[(y.clamp(0, ph - 1) * pw + x.clamp(0, pw - 1)) as usize];
        // Sums over boxes, of what blocks and of what one can swim in.
        let mut sum = vec![[0i32; 2]; ((pw + 1) * (ph + 1)) as usize];
        for y in 0..ph {
            for x in 0..pw {
                let m = at(x, y);
                let k = info(m).kind;
                let v = [(matches!(k, Kind::Solid) && !is_platform(m) || k == Kind::Powder || matches!(m, LAVA | ACID)) as i32, (k == Kind::Liquid) as i32];
                let s = |x: i32, y: i32, n: usize| sum[(y * (pw + 1) + x) as usize][n];
                let t = std::array::from_fn(|n| v[n] + s(x, y + 1, n) + s(x + 1, y, n) - s(x, y, n));
                sum[((y + 1) * (pw + 1) + x + 1) as usize] = t;
            }
        }
        let boxed = |x: i32, y: i32, w: i32, h: i32, n: usize| {
            let s = |x: i32, y: i32| sum[(y * (pw + 1) + x) as usize][n];
            s(x + w, y + h) + s(x, y) - s(x, y + h) - s(x + w, y)
        };
        let (w, h) = (pw / 2, ph / 2);
        let clear = |x: i32, y: i32| x > 3 && y > 3 && x < w - 7 && y < h - 10 && boxed(x * 2, y * 2, 8, 14, 0) == 0;
        let foot = |x: i32, y: i32| boxed(x * 2, y * 2 + 14, 8, 2, 0) > 0 || (x * 2..x * 2 + 8).any(|x| (14..16).any(|d| is_platform(at(x, y * 2 + d)) && !is_plant(at(x, y * 2 + d)) && !is_platform(at(x, y * 2 + d - 1))));
        let mut seen = vec![false; (w * h) as usize];
        let mut states = vec![0u32; (w * h) as usize];
        let mut stack = vec![(x / 2 - 2, (y - 14) / 2, 0usize)];
        while let Some((x, y, t)) = stack.pop() {
            if !clear(x, y) {
                continue;
            }
            let i = (y * w + x) as usize;
            if states[i] >> t & 1 != 0 {
                continue;
            }
            states[i] |= 1 << t;
            seen[i] = true;
            let ground = foot(x, y);
            if boxed(x * 2, y * 2, 8, 14, 1) > 40 {
                // Swimming.
                stack.extend([(x + 1, y, t), (x - 1, y, t), (x, y - 1, 1), (x, y + 1, t)]);
            }
            if ground && (t == 0 || t > RISE) {
                for dx in [-1, 1] {
                    for up in 0..3 {
                        stack.push((x + dx, y - up, RISE + 1));
                    }
                }
                stack.push((x, y - 1, 1));
            }
            // In the air, two steps aside for every three up or down.
            let (dy, next) = if (1..RISE).contains(&t) { (-1, t + 1) } else { (1, if t < RISE + 1 || t == RISE + 3 { RISE + 1 } else { t + 1 }) };
            stack.push((x, y + dy, next));
            if t % 3 != 0 {
                stack.extend([(x + 1, y + dy, next), (x - 1, y + dy, next)]);
            }
            // Bumping one's head, or a wall.
            if dy < 0 {
                stack.push((x, y, RISE + 1));
            }
        }
        let _ = PHASES;
        Reach { w, h, seen }
    }

    /// Whether it gets to within a few cells of standing at a place.
    pub(crate) fn stands(&self, x: i32, y: i32) -> bool {
        let (x, y) = (x / 2 - 2, y / 2 - 7);
        (y - 12..=y + 4).any(|y| (x - 7..=x + 7).any(|x| x >= 0 && y >= 0 && x < self.w && y < self.h && self.seen[(y * self.w + x) as usize]))
    }
}

#[test]
fn everything_can_be_reached_without_breaking_a_wall() {
    std::thread::scope(|s| {
        for part in 0..7 {
            s.spawn(move || {
                for f in floors(392).skip(part).step_by(7) {
                    let (sx, sy) = f.start_pos();
                    let r = Reach::from(&f, sx, sy);
                    let secret = |x: i32, y: i32| f.secrets.iter().any(|s| x >= s.x && x < s.x + s.w && y >= s.y && y <= s.y + s.h);
                    let (ex, ey) = f.exit_pos();
                    assert!(r.stands(ex, ey), "{}: the exit", tag(&f));
                    for (i, room) in f.rooms.iter().enumerate() {
                        let (x, y) = (room.x * ROOM_W, room.y * ROOM_H);
                        // Both sides of every room, unless one is behind a dam.
                        if (room.theme, room.style) == (Theme::Cistern, 1) {
                            continue;
                        }
                        for side in [30..100, 156..226] {
                            let floor = if room.open & DOWN != 0 { 100..ROOM_H } else { 60..FLOOR + 1 };
                            assert!(side.clone().any(|dx| floor.clone().any(|dy| r.stands(x + dx, y + dy))), "{}: room {i} {:?} {} from {}", tag(&f), room.theme, room.style, side.start);
                        }
                        for &(t, x, y) in &room.things {
                            if matches!(t, Thing::Site(_)) && !secret(x, y) {
                                assert!(r.stands(x, y), "{}: {t:?} in room {i} {:?} {} at {} {}", tag(&f), room.theme, room.style, x - room.x * ROOM_W, y - room.y * ROOM_H);
                            }
                        }
                    }
                    // And back again.
                    let back = Reach::from(&f, ex, ey);
                    assert!(back.stands(sx, sy), "{}: no way back", tag(&f));
                    // Secrets are shut.
                    for s in &f.secrets {
                        assert!(!(s.x + 8..s.x + s.w - 8).any(|x| r.seen[((s.y + s.h - 20) / 2 * r.w + x / 2) as usize]), "{}: open secret", tag(&f));
                    }
                }
            });
        }
    });
}

#[test]
fn secrets_are_closed_boxes() {
    for f in floors(490) {
        assert!(!f.secrets.is_empty(), "{}", tag(&f));
        for s in &f.secrets {
            // Flood the closet: it stays inside its walls.
            let (w, h) = (s.w + 20, s.h + 20);
            let mut cells = vec![EMPTY; (w * h) as usize];
            let (x0, y0) = (s.x - 10, s.y - 10);
            for cy in y0 / CHUNK..=(y0 + h) / CHUNK {
                for cx in x0 / CHUNK..=(x0 + w) / CHUNK {
                    for (i, m) in f.paint(cx, cy).into_iter().enumerate() {
                        let (x, y) = (cx * CHUNK + i as i32 % CHUNK - x0, cy * CHUNK + i as i32 / CHUNK - y0);
                        if (0..w).contains(&x) && (0..h).contains(&y) {
                            cells[(y * w + x) as usize] = m;
                        }
                    }
                }
            }
            let cell = |x: i32, y: i32| cells[(y * w + x) as usize];
            let mut seen = vec![false; (w * h) as usize];
            let mut stack = vec![(w / 2, h / 2)];
            // But for a fissure under it, that leads further down.
            let deep = f.well.is_some_and(|(x, y)| x >= s.x && x < s.x + s.w && y > s.y && y < s.y + h);
            while let Some((x, y)) = stack.pop() {
                if deep && y >= h - 4 {
                    continue;
                }
                assert!(x > 1 && y > 1 && x < w - 2 && y < h - 2, "{}: a secret leaks", tag(&f));
                let i = (y * w + x) as usize;
                if seen[i] || info(cell(x, y)).kind == Kind::Solid {
                    continue;
                }
                seen[i] = true;
                stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
            }
        }
    }
}

#[test]
fn chains_hang_from_something_and_leave_head_room() {
    for f in floors(196) {
        for r in &f.rooms {
            for &(t, x, y) in &r.things {
                let mat = |x: i32, y: i32| f.paint(x / CHUNK, y / CHUNK)[(y % CHUNK * CHUNK + x % CHUNK) as usize];
                match t {
                    Thing::Chain(len, load) => {
                        assert!(info(mat(x, y - 1)).kind == Kind::Solid, "{}: {t:?} from {} in {:?} {} at {} {}", tag(&f), info(mat(x, y - 1)).name, r.theme, r.style, x - r.x * ROOM_W, y - r.y * ROOM_H);
                        let h = match load {
                            Load::Bare => 0,
                            Load::Prop(p) => prop_size(p).1,
                            Load::Block(_, h, _) => h,
                        };
                        let bottom = y + len + h;
                        assert!(r.open != 0 || bottom <= r.y * ROOM_H + FLOOR - 12, "{}: {t:?} in {:?} {}", tag(&f), r.theme, r.style);
                    }
                    Thing::Bridge(w) => {
                        for x in [x - 2, x + w + 2] {
                            assert!(info(mat(x, y + 2)).kind == Kind::Solid, "{}: a bridge to nowhere", tag(&f));
                        }
                    }
                    _ => {}
                }
            }
        }
    }
}

/// Every layout of every theme, and every arena, comes to rest.
#[test]
fn every_layout_settles() {
    let mut done = std::collections::HashSet::new();
    for f in floors(400) {
        // Bosses' halls past the way out are the same as before it.
        let old = |i: usize| f.rooms[i].theme == Theme::Arena && f.depth > LAST_FLOOR;
        let new: Vec<usize> = (0..f.rooms.len()).filter(|&i| !old(i) && done.insert((f.rooms[i].theme, f.rooms[i].style, f.route.biome, if f.rooms[i].theme == Theme::Arena { f.depth } else { 0 }))).collect();
        if new.is_empty() {
            continue;
        }
        let name = tag(&f);
        let mut w = World::new(f);
        for i in new {
            let (x, y, theme, style) = { let r = &w.floor.rooms[i]; (r.x, r.y, r.theme, r.style) };
            w.focus((x * ROOM_W + 128) as f32, (y * ROOM_H + 96) as f32);
            for _ in 0..200 {
                w.step();
            }
            assert!(w.grid.visited < 20_000, "{name} {theme:?} {style}: {} cells still busy", w.grid.visited);
            assert!(w.parts.len() < 60, "{name} {theme:?} {style}: {} parts", w.parts.len());
            assert!(w.stats().0 < 90, "{name} {theme:?} {style}: {} bodies", w.stats().0);
        }
    }
    println!("{} layouts", done.len());
}

/// Foe points per floor, old and new, for tuning.
#[test]
#[ignore]
fn crowds() {
    for depth in 1..=LAST_FLOOR + 4 {
        let (mut pts, mut n, mut elites, mut rooms) = (0, 0, 0, 0);
        let mut kinds = std::collections::BTreeMap::new();
        for seed in 0..60 {
            let f = Floor::new(seed, depth, Route { biome: if depth == 1 { Biome::Keep } else { BIOMES[seed as usize % BIOMES.len()] }, twist: Twist::Plain });
            rooms += f.rooms.len();
            for (t, ..) in f.rooms.iter().flat_map(|r| &r.things) {
                let (k, e) = match t { Thing::Foe(k) => (*k, false), Thing::Elite(k, _) | Thing::Great(k) => (*k, true), _ => continue };
                let cost = crate::people::CAST.iter().find(|c| c.foe == k).map_or(0, |c| c.cost);
                pts += if e { cost * 2 } else { cost };
                n += 1;
                elites += e as i32;
                *kinds.entry(format!("{k:?}")).or_insert(0) += 1;
            }
        }
        println!("floor {depth}: {:.1} rooms, {:.1} foes ({:.1} elite), {:.1} points; {:?}", rooms as f32 / 60.0, n as f32 / 60.0, elites as f32 / 60.0, pts as f32 / 60.0, kinds);
    }
}

/// A picture of what is around the player, as big as this.
pub(crate) fn snap(r: &Run, file: &str, w: i32, h: i32) {
    let (x, y) = r.p.a.mid();
    let (x0, y0) = (x as i32 - w / 2, y as i32 - h / 2);
    let mut px = vec![[24u8, 20, 32]; (w * h) as usize];
    shoot(&r.world, x0, y0, w, h, |x, y, p| px[(y * w + x) as usize] = p);
    for (a, c) in r.mobs.iter().map(|m| (m.a, [255, 0, 0])).chain([(r.p.a, [255; 3])]) {
        for i in 0..a.w * a.h {
            let (x, y) = (a.x as i32 + i % a.w - x0, a.y as i32 + i / a.w - y0);
            if (0..w).contains(&x) && (0..h).contains(&y) {
                px[(y * w + x) as usize] = c;
            }
        }
    }
    let mut out = format!("P6 {w} {h} 255\n").into_bytes();
    out.extend(px.iter().flatten());
    std::fs::write(file, out).unwrap();
}

/// Where immortal bots get stuck on their way down, with pictures if `SHEET`
/// names a folder.
#[test]
#[ignore]
fn walks() {
    std::thread::scope(|s| {
        for part in 0..8 {
            s.spawn(move || {
                for seed in (part..48).step_by(8) {
                    let class = CLASSES[seed as usize / 8 % CLASSES.len()];
                    let (r, t) = crate::tests::play(seed, class, LAST_FLOOR, true);
                    let (x, y) = r.p.a.mid();
                    let room = r.room().unwrap();
                    println!("{seed} {class:?}: floor {} {:?} {:?}, {:?} {} at {:.0} {:.0}, {}s, boss {:?}", r.depth, r.route, r.state == State::Play, room.theme, room.style, x - (room.x * ROOM_W) as f32, y - (room.y * ROOM_H) as f32, t / 60, r.boss().map(|m| m.hp));
                    let Ok(dir) = std::env::var("SHEET") else { continue };
                    snap(&r, &format!("{dir}/walk{seed}.ppm"), 300, 200);
                }
            });
        }
    });
}

/// The same on floors below the King, one at a time.
#[test]
#[ignore]
fn deep_walks() {
    std::thread::scope(|s| {
        for part in 0..4 {
            s.spawn(move || {
                for seed in (part..36).step_by(4) {
                    let mut r = Run::on(Floor::new(seed, 8 + seed as i32 % 2 * 2, Route { biome: BIOMES[seed as usize % BIOMES.len()], twist: Twist::Plain }), CLASSES[seed as usize / 4 % CLASSES.len()]);
                    // As strong as they would be by then, and no mortal.
                    (r.p.max_hp, r.p.hp, r.p.level) = (1e5, 1e5, 16);
                    r.p.boons = vec![Boon::Edge; 8];
                    let mut bot = crate::bot::Bot::new(true);
                    let mut t = 0;
                    while t < 60 * 500 && !r.at_exit() && r.state != State::Won {
                        bot.play(&mut r);
                        r.p.hp = r.p.max_hp;
                        t += 1;
                    }
                    let (x, y) = r.p.a.mid();
                    let at = r.room().map(|r| (r.theme, r.style, x - (r.x * ROOM_W) as f32, y - (r.y * ROOM_H) as f32));
                    println!("{seed} {:?} {:?}: {}s {}{at:?}", r.p.class, r.route.biome, t / 60, if t < 60 * 500 { "" } else { "LOST " });
                    let Ok(dir) = std::env::var("SHEET") else { continue };
                    snap(&r, &format!("{dir}/walk{seed}.ppm"), 400, 260);
                }
            });
        }
    });
}

#[test]
#[ignore]
fn how_long() {
    for depth in [1, 4, 7, 10] {
        let t = std::time::Instant::now();
        for seed in 0..50 {
            std::hint::black_box(Floor::new(seed, depth, Route { biome: BIOMES[seed as usize % BIOMES.len()], twist: Twist::Plain }));
        }
        println!("floor {depth}: {:.2} ms", t.elapsed().as_secs_f32() * 20.0);
    }
}
