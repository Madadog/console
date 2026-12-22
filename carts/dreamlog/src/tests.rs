use crate::sim::*;
use crate::world::*;
use std::collections::HashSet;

fn tile_of(x: f32, y: f32) -> (i32, i32) {
    ((x / TS).floor() as i32, (y / TS).floor() as i32)
}

/// Every tile `abil` can walk to from `from`.
fn flood(m: &Map, from: (i32, i32), abil: u8) -> HashSet<(i32, i32)> {
    let mut seen = HashSet::new();
    let mut stack = vec![from];
    while let Some((x, y)) = stack.pop() {
        if !m.get(x, y).needs().is_some_and(|n| n & abil == n) || !seen.insert((x, y)) {
            continue;
        }
        stack.extend([(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)]);
    }
    seen
}

/// The shrines and keepsakes that can be walked to from the landing, going
/// through every door that will open. Fills in `visited`.
fn within_reach(abil: u8, visited: &mut u8) -> (Vec<u8>, Vec<u8>) {
    let built: Vec<Built> = (0..7).map(build).collect();
    let (mut shrines, mut keeps) = (Vec::new(), Vec::new());
    let mut done = HashSet::new();
    let mut todo = vec![(HUB, tile_of(built[HUB].start.0, built[HUB].start.1))];
    while let Some((area, from)) = todo.pop() {
        if !done.insert((area, from)) {
            continue;
        }
        let seen = flood(&built[area].map, from, abil);
        for t in &built[area].things {
            if !seen.contains(&tile_of(t.x, t.y)) {
                continue;
            }
            match t.kind {
                Kind::Shrine(a) if !shrines.contains(&a) => shrines.push(a),
                Kind::Keepsake(k) if !keeps.contains(&k) => keeps.push(k),
                Kind::Portal(to) => {
                    if area == HUB && to != 1 && *visited & (1 << to) == 0 {
                        continue;
                    }
                    if area != HUB {
                        *visited |= 1 << to;
                    }
                    let back = built[to].things.iter().find(|b| b.kind == Kind::Portal(area)).expect("a way back");
                    todo.push((to, tile_of(back.x, back.y)));
                }
                _ => {}
            }
        }
    }
    shrines.sort();
    keeps.sort();
    (shrines, keeps)
}

#[test]
fn abilities_come_in_order_and_everything_is_reachable() {
    let (mut abil, mut visited) = (0u8, 0u8);
    for next in 0..6u8 {
        // Go round until the doors that open stop opening new ground.
        let mut got = within_reach(abil, &mut visited);
        loop {
            let again = within_reach(abil, &mut visited);
            if again == got {
                break;
            }
            got = again;
        }
        let new: Vec<u8> = got.0.iter().copied().filter(|a| abil & (1 << a) == 0).collect();
        assert_eq!(new, vec![next], "with abilities {abil:06b} the only new shrine should be {next}");
        abil |= 1 << next;
    }
    let (shrines, keeps) = within_reach(ALL, &mut visited);
    assert_eq!(shrines.len(), 6);
    assert_eq!(keeps, vec![0, 1, 2, 3, 4, 5]);
    assert_eq!(visited & 0b111_1110, 0b111_1110);
}

#[test]
fn every_keepsake_waits_for_a_later_ability() {
    // With only the abilities up to its own area's, a keepsake is out of reach.
    for k in 0..5u8 {
        let abil = (1u8 << (k + 1)) - 1;
        let mut visited = 0b111_1110;
        let (_, keeps) = within_reach(abil, &mut visited);
        assert!(!keeps.contains(&k), "keepsake {k} is reachable with {abil:06b}");
    }
}

#[test]
fn every_portal_has_its_way_back() {
    for a in 0..7 {
        for t in build(a).things {
            if let Kind::Portal(to) = t.kind {
                assert!(build(to).things.iter().any(|b| b.kind == Kind::Portal(a)), "{a} -> {to}");
            }
        }
    }
}

#[test]
fn progress_round_trips() {
    let p = Progress { abil: 0b10_1011, keeps: 0b1, visited: 0b110, ended: true };
    assert_eq!(Progress::from_bytes(&p.to_bytes()), Some(p));
    assert_eq!(Progress::from_bytes(&[1, 2, 3]), None);
}

/// A sim standing in an area with the given abilities.
fn in_area(area: usize, abil: u8) -> Sim {
    let mut s = Sim::new(Progress { abil, visited: 0b111_1110, ..Progress::default() });
    s.pending = Some(Travel::Area { to: area, from: HUB });
    s.travel();
    s.foes.clear();
    s
}

fn run(s: &mut Sim, n: usize, inp: Input) {
    for _ in 0..n {
        s.update(inp);
    }
}

/// Put the player just left of a horizontal band of `kind` and return the
/// x of the band's left edge.
fn before_band(s: &mut Sim, kind: Tile) -> f32 {
    for y in 0..s.map.h as i32 {
        for x in 1..s.map.w as i32 {
            if s.map.get(x, y) == kind && s.map.get(x - 1, y) == Tile::Floor && s.map.get(x - 2, y) == Tile::Floor {
                // A passage, not a pool in a room: wall above it.
                if s.map.get(x, y - 1) == Tile::Wall {
                    s.p.x = x as f32 * TS - 8.0;
                    s.p.y = y as f32 * TS + 8.0;
                    return x as f32 * TS;
                }
            }
        }
    }
    panic!("no band of {kind:?} in area {}", s.area);
}

const RIGHT: Input = Input { dx: 1.0, dy: 0.0, act: false, dash: false, shoot: false, hush: false };

#[test]
fn each_gate_holds_until_its_ability() {
    // (area with a left-to-right band, the tile, what opens it, the buttons)
    let cases = [
        (1, Tile::Bramble, SHEARS, Input { act: true, ..RIGHT }),
        (2, Tile::Gap, STRIDE, Input { dash: true, ..RIGHT }),
        (6, Tile::Ice, EMBER, Input { shoot: true, ..RIGHT }),
        (4, Tile::Grate, HUSH, Input { hush: true, ..RIGHT }),
        (5, Tile::Water, FLOAT, RIGHT),
        (4, Tile::Dark, LAMP, RIGHT),
    ];
    for (area, tile, abil, inp) in cases {
        let mut s = in_area(area, ALL & !abil);
        let edge = before_band(&mut s, tile);
        let mut told = false;
        for _ in 0..400 {
            s.update(inp);
            told |= s.events.contains(&Event::Blocked(tile));
        }
        assert!(s.p.x < edge, "{tile:?} let the player through without its ability");
        assert!(told, "{tile:?} never said it was in the way");

        let mut s = in_area(area, abil);
        let edge = before_band(&mut s, tile);
        run(&mut s, 400, inp);
        assert!(s.p.x > edge + 3.0 * TS, "{tile:?} stopped the player who had its ability (x {} edge {edge})", s.p.x);
    }
}

#[test]
fn a_short_stride_sets_you_back_where_you_began() {
    let mut s = in_area(2, STRIDE);
    let edge = before_band(&mut s, Tile::Gap);
    // Widen the gap past what a stride covers.
    let (tx, ty) = tile_of(edge, s.p.y);
    for x in tx..tx + 6 {
        s.map.set(x, ty, Tile::Gap);
        s.map.set(x, ty + 1, Tile::Gap);
        s.map.set(x, ty - 1, Tile::Gap);
    }
    let x0 = s.p.x;
    let mut fell = false;
    s.update(Input { dash: true, ..RIGHT });
    for _ in 0..60 {
        s.update(Input::default());
        fell |= s.events.contains(&Event::Fall);
    }
    assert!(fell);
    assert_eq!(s.p.x, x0);
    assert_eq!(s.p.hp, s.max_hp());
}

#[test]
fn dying_in_a_dream_is_waking_up() {
    let mut s = in_area(3, SHEARS);
    s.foes.push(Foe { x: s.p.x, y: s.p.y, ..moth() });
    let mut died = false;
    for _ in 0..2000 {
        s.update(Input::default());
        died |= s.events.contains(&Event::Died);
        if s.pending.is_some() {
            break;
        }
    }
    assert!(died);
    assert_eq!(s.travel(), Some(Travel::Wake));
    assert_eq!(s.area, APT);
    assert_eq!(s.p.hp, s.max_hp());
    assert_eq!(s.prog.abil, SHEARS);
}

fn moth() -> Foe {
    let mut s = Sim::new(Progress { abil: ALL, ..Progress::default() });
    s.pending = Some(Travel::Hall);
    s.travel();
    *s.foes.iter().find(|f| f.kind == FoeKind::Moth).unwrap()
}

#[test]
fn hush_hides_you_and_shears_and_embers_hurt() {
    let mut s = in_area(1, ALL);
    let m = Foe { x: s.p.x + 14.0, y: s.p.y, ..moth() };
    s.foes.push(m);
    s.update(Input { hush: true, ..Input::default() });
    run(&mut s, 60, Input::default());
    assert_eq!(s.p.hp, s.max_hp(), "hurt while hushed");

    let mut s = in_area(1, ALL);
    s.foes.push(Foe { x: s.p.x + 16.0, y: s.p.y, hp: 1, ..m });
    s.update(Input { act: true, ..RIGHT });
    run(&mut s, 10, Input::default());
    assert!(s.foes.is_empty(), "the shears missed");

    let mut s = in_area(1, ALL);
    s.foes.push(Foe { x: s.p.x + 40.0, y: s.p.y, hp: 2, ..m });
    s.update(Input { shoot: true, ..RIGHT });
    run(&mut s, 12, Input::default());
    assert!(s.foes.is_empty(), "the ember missed");
}

#[test]
fn the_stairwell_only_opens_doors_you_have_walked_to() {
    let mut s = Sim::new(Progress::default());
    s.pending = Some(Travel::Sleep);
    s.travel();
    let door = *s.things.iter().find(|t| t.kind == Kind::Portal(3)).unwrap();
    (s.p.x, s.p.y) = (door.x, door.y + 30.0);
    let mut sealed = false;
    for _ in 0..60 {
        s.update(Input { dy: -1.0, ..Input::default() });
        sealed |= s.events.contains(&Event::Sealed);
    }
    assert!(sealed && s.pending.is_none());
    s.prog.visited |= 1 << 3;
    (s.p.x, s.p.y) = (door.x, door.y + 30.0);
    run(&mut s, 60, Input { dy: -1.0, ..Input::default() });
    assert_eq!(s.pending, Some(Travel::Area { to: 3, from: HUB }));
}

// ------------------------------------------------------------------ the bot

/// Walk towards a point over the tiles, doing what each kind of tile in the
/// way asks for.
fn steer(s: &Sim, target: (f32, f32)) -> Input {
    let mut inp = Input::default();
    let p = &s.p;
    let from = tile_of(p.x, p.y);
    let toward = |tx: f32, ty: f32, inp: &mut Input| {
        inp.dx = if (tx - p.x).abs() > 1.0 { (tx - p.x).signum() } else { 0.0 };
        inp.dy = if (ty - p.y).abs() > 1.0 { (ty - p.y).signum() } else { 0.0 };
    };
    let Some(path) = s.map.path(from, tile_of(target.0, target.1), s.prog.abil) else {
        return inp;
    };
    if path.len() <= 2 {
        toward(target.0, target.1, &mut inp);
        return inp;
    }
    let n = path[1];
    let dir = ((n.0 - from.0) as f32, (n.1 - from.1) as f32);
    let centre = |t: (i32, i32)| (t.0 as f32 * TS + 8.0, t.1 as f32 * TS + 8.0);
    let (cx, cy) = centre(from);
    match s.map.get(n.0, n.1) {
        Tile::Bramble => {
            (inp.dx, inp.dy) = dir;
            inp.act = p.swing == 0;
        }
        Tile::Ice => {
            (inp.dx, inp.dy) = dir;
            inp.shoot = true;
        }
        Tile::Gap if p.dash == 0 && !s.over(Tile::Gap) => {
            let (ox, oy) = if dir.0 != 0.0 { (0.0, cy - p.y) } else { (cx - p.x, 0.0) };
            if ox.abs() > 1.5 || oy.abs() > 1.5 {
                toward(p.x + ox, p.y + oy, &mut inp);
            } else {
                (inp.dx, inp.dy) = dir;
                inp.dash = true;
            }
        }
        Tile::Grate if p.hush == 0 => inp.hush = true,
        _ => {
            let (nx, ny) = centre(n);
            toward(nx, ny, &mut inp);
        }
    }
    inp
}

fn thing(s: &Sim, kind: Kind) -> (f32, f32) {
    let t = s.things.iter().find(|t| t.kind == kind).unwrap_or_else(|| panic!("no {kind:?} in area {}", s.area));
    (t.x, t.y)
}

/// The floor tile next to a piece of furniture.
fn beside(s: &Sim, kind: Kind) -> (f32, f32) {
    let (x, y) = thing(s, kind);
    let mut best = (f32::MAX, (0.0, 0.0));
    for ty in 0..s.map.h as i32 {
        for tx in 0..s.map.w as i32 {
            let c = (tx as f32 * TS + 8.0, ty as f32 * TS + 8.0);
            let d = (c.0 - x).hypot(c.1 - y);
            if s.map.get(tx, ty) == Tile::Floor && d < best.0 {
                best = (d, c);
            }
        }
    }
    best.1
}

#[test]
fn a_bot_plays_it_through() {
    let mut s = Sim::new(Progress::default());
    s.god = true;
    let mut order = Vec::new();
    let mut left = false;
    for frame in 0..400_000 {
        if let Some(t) = s.travel() {
            if t == Travel::Street {
                left = true;
                break;
            }
        }
        let want = (0..6).find(|a| !s.has(1 << a)).map_or(7, |a| a as usize + 1);
        let mut fight = None;
        let target = match s.area {
            APT => {
                let kind = if want == 7 || s.prog.ended { Kind::Door } else { Kind::Bed };
                if s.usable() == Some(kind) {
                    s.update(Input { act: true, ..Input::default() });
                    continue;
                }
                beside(&s, kind)
            }
            HALL => {
                fight = s.guardian().map(|f| (f.x, f.y));
                fight.expect("the door")
            }
            HUB if want < 7 => {
                let open = want == 1 || s.prog.visited & (1 << want) != 0;
                thing(&s, Kind::Portal(if open { want } else { want - 1 }))
            }
            a if a == want => {
                fight = s.guardian().map(|f| (f.x, f.y));
                fight.unwrap_or(thing(&s, Kind::Shrine(a as u8 - 1)))
            }
            a if a + 1 == want && want < 7 => thing(&s, Kind::Portal(want)),
            _ => {
                s.wake();
                continue;
            }
        };
        let mut inp = steer(&s, target);
        if let Some((fx, fy)) = fight {
            let d = (fx - s.p.x).hypot(fy - s.p.y);
            let busy = inp.act || inp.dash || inp.hush || inp.shoot;
            if d < 90.0 && !busy && s.map.at(s.p.x, s.p.y) == Tile::Floor {
                inp.dx = (fx - s.p.x) / d;
                inp.dy = (fy - s.p.y) / d;
                inp.shoot = true;
                inp.act = d < 30.0 && s.p.swing == 0;
            }
        }
        s.update(inp);
        for e in &s.events {
            if let Event::Ability(a) = e {
                order.push(*a);
            }
        }
        assert!(frame < 399_999, "stuck in area {} at {:?}, wanting {want}, with {order:?}", s.area, (s.p.x, s.p.y));
    }
    assert_eq!(order, vec![0, 1, 2, 3, 4, 5]);
    assert!(left && s.prog.ended);
}
