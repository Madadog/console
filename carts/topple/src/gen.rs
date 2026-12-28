//! Builds an island and the tower on it.
//!
//! The tower is an octagon of storeys, each with four piers, a flight of stairs
//! down along one wall, and a room of some kind. The stairs change sides from
//! storey to storey, so that every room has to be crossed.

use crate::loads::{Loads, MID};
use crate::maths::*;
use crate::shapes::*;
use crate::stuff::*;
use crate::world::*;

/// The turf of the island. One walks at the height above.
pub const GROUND: i32 = 30;
/// From one floor to the next.
pub const STOREY: i32 = 7;
const R: f32 = 12.5;
const CORNER: f32 = 18.0;
pub const TOWERS: usize = 6;

pub struct Plan {
    pub name: &'static str,
    pub storeys: i32,
    pub wall: [u8; 2],
    pub pier: u8,
    pub floor: u8,
    /// Sky at the top, at the horizon, and what the sun is like.
    pub sky: [u32; 3],
    pub sun: V3,
}

pub static PLANS: [Plan; TOWERS] = [
    Plan { name: "THE LARK'S PERCH", storeys: 5, wall: [SAND, SAND], pier: SAND, floor: PLANK, sky: [0x3C78C8, 0xBFE0F0, 0xFFF0D0], sun: v3(0.55, 0.75, 0.35) },
    Plan { name: "THE LONG GRANARY", storeys: 6, wall: [BRICK, SAND], pier: STONE, floor: PLANK, sky: [0x4080B8, 0xE8DCC0, 0xFFE8C0], sun: v3(-0.6, 0.6, 0.4) },
    Plan { name: "SAINT AGNES ALOFT", storeys: 7, wall: [STONE, MARBLE], pier: MARBLE, floor: FLAG, sky: [0x5068A8, 0xF0B890, 0xFFC890], sun: v3(0.8, 0.36, -0.3) },
    Plan { name: "THE ASSAY OFFICE", storeys: 8, wall: [STONE, BRICK], pier: IRON, floor: PLANK, sky: [0x586878, 0xB8C0C0, 0xE8ECF0], sun: v3(0.3, 0.8, -0.5) },
    Plan { name: "THE WIDOW'S LIGHT", storeys: 9, wall: [BASALT, STONE], pier: STONE, floor: PLANK, sky: [0x182048, 0x5060A0, 0xB0C0FF], sun: v3(-0.5, 0.7, -0.4) },
    Plan { name: "KINGSFALL", storeys: 10, wall: [BASALT, MARBLE], pier: MARBLE, floor: FLAG, sky: [0x401828, 0xE07040, 0xFFB070], sun: v3(0.75, 0.42, 0.5) },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Gate,
    Hall,
    Library,
    Store,
    Garden,
    Chapel,
    Barracks,
    /// The floor is gone but for its beams.
    Loft,
    Ruin,
}

pub struct Level {
    pub n: usize,
    pub world: World,
    pub loads: Loads,
    pub storeys: i32,
    pub rooms: Vec<Room>,
    /// Which wall the stairs down from each floor go along, and which way.
    pub flights: Vec<(usize, bool)>,
    pub start: V3,
    pub yaw: f32,
    /// Where the boat lies, and the way it faces.
    pub boat: V3,
    pub gate: usize,
    pub chests: Vec<V3>,
    pub kegs: Vec<V3>,
    pub posts: Vec<(i32, V3)>,
}

/// The floor of storey `k` is at this height; one stands on it one higher.
pub fn floor(k: i32) -> i32 {
    GROUND + k * STOREY
}

/// Which storey a height belongs to.
pub fn storey(y: f32) -> i32 {
    ((y - GROUND as f32 - 0.5) / STOREY as f32).floor() as i32
}

fn off(x: i32, z: i32) -> (f32, f32) {
    (x as f32 + 0.5 - MID, z as f32 + 0.5 - MID)
}

fn within(dx: f32, dz: f32, by: f32) -> bool {
    dx.abs() <= R - by && dz.abs() <= R - by && dx.abs() + dz.abs() <= CORNER - by * 1.42
}

/// A place by a wall: `u` along it and `v` out from the middle.
fn by_wall(d: usize, u: f32, v: f32) -> (i32, i32) {
    let (o, a) = (WAYS[d], WAYS[(d + 1) % 4]);
    let x = o[0] as f32 * v + a[0] as f32 * u;
    let z = o[1] as f32 * v + a[1] as f32 * u;
    ((x + MID).floor() as i32, (z + MID).floor() as i32)
}

/// The head of the stairs that go down from floor `k`.
pub fn flight_at(k: i32, (d, back): (usize, bool)) -> V3 {
    let (x, z) = by_wall(d, if back { 2.5 } else { -2.5 }, 10.5);
    v3(x as f32 + 0.5, floor(k) as f32 + 1.0, z as f32 + 0.5)
}

struct Mason<'a> {
    w: &'a mut World,
    r: Rng,
}

impl Mason<'_> {
    fn put(&mut self, x: i32, y: i32, z: i32, m: u8, s: u8) {
        let c = [x, y, z];
        if inside(c) {
            let i = index(c);
            self.w.mat[i] = m;
            self.w.form[i] = s;
        }
    }
    fn free(&self, x: i32, y: i32, z: i32) -> bool {
        self.w.at([x, y, z]) == AIR
    }
    /// Only where there is nothing, on something.
    fn stand(&mut self, x: i32, y: i32, z: i32, m: u8, s: u8) -> bool {
        let ok = self.free(x, y, z) && self.w.get([x, y - 1, z]).1 == CUBE && !self.free(x, y - 1, z);
        if ok {
            self.put(x, y, z, m, s);
        }
        ok
    }
}

pub fn build(n: usize, seed: u64) -> Level {
    let plan = &PLANS[n % TOWERS];
    let mut w = World::new(seed);
    let r = Rng::new(seed ^ 0x70FF1E);
    let mut m = Mason { w: &mut w, r };
    let s = plan.storeys;
    let gate = m.r.int(0, 4) as usize;
    island(&mut m, gate, plan);

    let mut flights = vec![(0, false); s as usize + 1];
    let mut side = m.r.int(0, 4) as usize;
    for f in flights.iter_mut().skip(1).rev() {
        side = (side + m.r.int(1, 4) as usize) % 4;
        *f = (side, m.r.chance(0.5));
    }
    let mut rooms = vec![Room::Gate];
    let kinds = [Room::Hall, Room::Library, Room::Store, Room::Garden, Room::Chapel, Room::Barracks, Room::Loft, Room::Ruin];
    for k in 1..s as usize {
        let mut pick = m.r.pick(&kinds);
        while rooms[k - 1] == pick || k >= 2 && rooms[k - 2] == pick {
            pick = m.r.pick(&kinds);
        }
        rooms.push(pick);
    }
    let mut chests = Vec::new();
    let mut kegs = Vec::new();
    let mut posts = Vec::new();
    for k in 0..s {
        shell(&mut m, k, plan, gate);
    }
    crown(&mut m, s, plan);
    for k in 0..s {
        // The way down from the storey above ends in this room.
        flight(&mut m, k + 1, flights[k as usize + 1], plan);
    }
    // A shaft through some storeys, with beams across it: quick, for the nimble.
    let shaft = (m.r.int(1, 3), m.r.int(s - 2, s));
    for k in shaft.0 + 1..=shaft.1 {
        well(&mut m, k);
    }
    for k in 0..s {
        room(&mut m, k, rooms[k as usize], plan, &flights, &mut kegs);
        outside(&mut m, k, s, plan, gate);
        for _ in 0..40 {
            let (x, z) = (m.r.int(21, 43), m.r.int(21, 43));
            let y = floor(k) + 1;
            let open = (0..9).all(|i| m.free(x + i % 3 - 1, y, z + i / 3 - 1)) && !m.free(x, y - 1, z) && m.free(x, y + 1, z);
            let (dx, dz) = off(x, z);
            if !open || !within(dx, dz, 2.0) {
                continue;
            }
            let p = v3(x as f32 + 0.5, y as f32, z as f32 + 0.5);
            let mine = posts.iter().filter(|p: &&(i32, V3)| p.0 == k).count();
            if chests.iter().all(|c: &V3| c.y != p.y) && k > 0 && (k % 2 == 1 || m.r.chance(0.3)) {
                chests.push(p);
            } else if mine < 5 {
                posts.push((k, p));
            }
        }
    }
    let top = floor(s);
    let back = flights[s as usize].0;
    let (x, z) = by_wall((back + 2) % 4, 0.5, 8.5);
    for i in 0..9 {
        for y in 1..4 {
            m.put(x + i % 3 - 1, top + y, z + i / 3 - 1, AIR, CUBE);
        }
    }
    let start = v3(x as f32 + 0.5, top as f32 + 1.0, z as f32 + 0.5);
    let o = WAYS[back];
    let yaw = v3(o[0] as f32, 0.0, o[1] as f32).yaw();
    let g = WAYS[gate];
    let boat = v3(MID + g[0] as f32 * 28.0, GROUND as f32 + 1.0, MID + g[1] as f32 * 28.0);
    let mut loads = Loads::new(GROUND, top);
    // Whatever was built where it can't hold was never there.
    loop {
        let bad = loads.unsound(&w);
        if bad.is_empty() {
            break;
        }
        bad.into_iter().for_each(|c| w.set(c, AIR, CUBE));
    }
    loads.settle(&w);
    w.hurt.fill(0);
    w.shaken = false;
    Level { n, world: w, loads, storeys: s, rooms, flights, start, yaw, boat, gate, chests, kegs, posts }
}

fn island(m: &mut Mason, gate: usize, plan: &Plan) {
    let waves: [f32; 4] = std::array::from_fn(|_| m.r.between(0.0, 6.28));
    for z in 1..NZ as i32 - 1 {
        for x in 1..NX as i32 - 1 {
            let (dx, dz) = off(x, z);
            let r = (dx * dx + dz * dz).sqrt();
            let a = dz.atan2(dx);
            let rim = 25.5 + (a * 3.0 + waves[0]).sin() * 1.6 + (a * 5.0 + waves[1]).sin() * 1.2 + (a * 11.0 + waves[2]).sin() * 0.5;
            if r > rim {
                continue;
            }
            let k = r / rim;
            let jag = (hash(x / 3, 7, z / 3) & 7) as f32 * 0.7 + (hash(x, 9, z) & 3) as f32 * 0.5;
            let deep = (2.0 + 24.0 * (1.0 - k.powf(1.6)) + jag * (1.2 - k)) as i32;
            for y in (GROUND - deep).max(1)..=GROUND {
                let d = GROUND - y;
                let stuff = if r < 6.0 && d > 10 { HEART } else if d == 0 { GRASS } else if d < 3 { DIRT } else { ROCK };
                m.put(x, y, z, stuff, CUBE);
            }
            if r < 15.0 && within(dx, dz, -1.5) {
                m.put(x, GROUND, z, FLAG, CUBE);
                m.put(x, GROUND - 1, z, plan.wall[0], CUBE);
            }
        }
    }
    // The path to the boat, and the jetty it lies at.
    for v in 13..29 {
        for u in [-1.5, -0.5, 0.5, 1.5] {
            let (x, z) = by_wall(gate, u, v as f32 + 0.5);
            let solid = !m.free(x, GROUND, z);
            m.put(x, GROUND, z, if solid && v < 24 { FLAG } else { PLANK }, CUBE);
        }
    }
    let g = WAYS[gate];
    for _ in 0..26 {
        let a = m.r.between(0.0, 6.28);
        let r = m.r.between(17.8, 23.5);
        let (x, z) = ((MID + a.cos() * r) as i32, (MID + a.sin() * r) as i32);
        let (dx, dz) = off(x, z);
        // Not in the way, nor near enough to count as the tower.
        let side = (dx * g[1] as f32).abs() + (dz * g[0] as f32).abs();
        if dx * g[0] as f32 + dz * g[1] as f32 > 0.0 && side < 4.0 || dx.abs().max(dz.abs()) < 17.6 || m.w.at([x, GROUND, z]) != GRASS {
            continue;
        }
        if m.r.chance(0.45) {
            let h = m.r.int(3, 6);
            for y in 1..=h {
                m.put(x, GROUND + y, z, LOG, PILLAR);
            }
            for i in 0..75i32 {
                let (a, b, c) = (i % 5 - 2, i / 25, i / 5 % 5 - 2);
                if a.abs() + c.abs() + b < 4 && m.free(x + a, GROUND + h + b, z + c) && (a, c) != (0, 0) || b == 1 && a == 0 && c == 0 {
                    m.put(x + a, GROUND + h + b, z + c, LEAF, CUBE);
                }
            }
            m.put(x, GROUND + h + 2, z, LEAF, SPIRE);
        } else {
            m.put(x, GROUND + 1, z, ROCK, CUBE);
            let d = m.r.int(0, 4) as usize;
            m.stand(x + WAYS[d][0], GROUND + 1, z + WAYS[d][1], ROCK, RAMP + ((d + 2) % 4) as u8);
            if m.r.chance(0.4) {
                m.put(x, GROUND + 2, z, ROCK, SPIRE);
            }
        }
    }
}

/// Walls, piers and the ceiling of a storey, with its windows and doors.
fn shell(m: &mut Mason, k: i32, plan: &Plan, gate: usize) {
    let y0 = floor(k);
    let thick = k * 5 < plan.storeys * 2;
    let wall = plan.wall[(k % 2) as usize];
    for z in 16..48 {
        for x in 16..48 {
            let (dx, dz) = off(x, z);
            let pier = (4.0..6.0).contains(&dx.abs()) && (4.0..6.0).contains(&dz.abs());
            let rim = within(dx, dz, 0.0) && !within(dx, dz, if thick { 2.0 } else { 1.0 });
            // The slanting walls are smoothed with wedges.
            let slant = !within(dx, dz, 0.0) && dx.abs() < R && dz.abs() < R && dx.abs() + dz.abs() <= CORNER + 1.0;
            for y in y0 + 1..=y0 + STOREY {
                if rim {
                    m.put(x, y, z, if y == y0 + STOREY { plan.wall[0] } else { wall }, CUBE);
                } else if slant {
                    let to = match (dx > 0.0, dz > 0.0) {
                        (false, false) => 0,
                        (true, false) => 1,
                        (true, true) => 2,
                        _ => 3,
                    };
                    m.put(x, y, z, wall, WEDGE + to);
                } else if pier {
                    m.put(x, y, z, plan.pier, CUBE);
                }
            }
            if within(dx, dz, 1.0) && !rim && !pier {
                let edge = !within(dx, dz, 3.0) || (3.0..7.0).contains(&dx.abs()) && (3.0..7.0).contains(&dz.abs());
                m.put(x, y0 + STOREY, z, if edge { FLAG } else { plan.floor }, CUBE);
            }
        }
    }
    // Brackets at the heads of the piers, and beams from pier to pier.
    let y = y0 + STOREY - 1;
    for d in 0..4u8 {
        for s in [-1.0f32, 1.0] {
            for u in [4.5f32, 5.5] {
                for (v, back) in [(3.5, d), (6.5, (d + 2) % 4)] {
                    let (x, z) = by_wall(d as usize, u * s, v);
                    if m.free(x, y, z) {
                        m.put(x, y, z, plan.pier, UNDER + back);
                    }
                }
            }
        }
        for v in [4.5] {
            for u in -3..3 {
                let (x, z) = by_wall(d as usize, u as f32 + 0.5, v);
                if (d % 2 == 0) == (k % 2 == 0) {
                    m.put(x, y, z, BEAM, CUBE);
                }
            }
        }
        let (x, z) = by_wall(d as usize, 4.5, 3.5);
        m.put(x, y - 1, z, LAMP, CUBE);
    }
    for d in 0..4 {
        let door = k == 0 || m.r.chance(0.6);
        let wide = k == 0 && d == gate;
        for v in [11.5, 12.5] {
            for s in [-1.0f32, 1.0] {
                let near = (WAYS[(d + 1) % 4], if s < 0.0 { 0 } else { 1 });
                // The arch over an opening leans in from its two sides.
                let arch = |inner: bool| UNDER + ((d as u8 + 1 + 2 * (near.1 as u8 ^ inner as u8 ^ 1)) % 4);
                if door {
                    let (x, z) = by_wall(d, 0.5 * s, v);
                    for y in 1..=3 {
                        m.put(x, y0 + y, z, AIR, CUBE);
                    }
                    m.put(x, y0 + 4, z, if m.free(x, y0 + 3, z) && !wide { wall } else { AIR }, arch(false));
                    if wide {
                        let (x, z) = by_wall(d, 1.5 * s, v);
                        for y in 1..=4 {
                            m.put(x, y0 + y, z, if y < 4 { AIR } else { wall }, if y < 4 { CUBE } else { arch(false) });
                        }
                    }
                }
                if !wide {
                    for (u, inner) in [(3.5, true), (4.5, false)] {
                        let (x, z) = by_wall(d, u * s, v);
                        for y in 2..=4 {
                            m.put(x, y0 + y, z, if k % 3 == 2 && v > 12.0 { GLASS } else { AIR }, CUBE);
                        }
                        let solid = m.w.at([x, y0 + 6, z]) == wall;
                        if solid {
                            m.put(x, y0 + 5, z, wall, arch(inner));
                        }
                    }
                }
            }
        }
        // Where the wall is one cell thick the inner row is not a wall.
        if !thick {
            for u in -5..5 {
                let (x, z) = by_wall(d, u as f32 + 0.5, 11.5);
                for y in 1..=5 {
                    let (dx, dz) = off(x, z);
                    if within(dx, dz, 1.0) {
                        m.put(x, y0 + y, z, AIR, CUBE);
                    }
                }
            }
        }
    }
}

/// Seven ramps down from floor `k` along a wall.
fn flight(m: &mut Mason, k: i32, (d, back): (usize, bool), plan: &Plan) {
    let y = floor(k);
    let way = if back { -1.0 } else { 1.0 };
    let along = ((d + if back { 3 } else { 1 }) % 4) as u8;
    for i in 0..7 {
        let u = (i as f32 - 3.0) * way + 0.5;
        for v in [9.5, 10.5, 11.5] {
            let (x, z) = by_wall(d, u, v);
            let c = m.w.at([x, y - i - 1, z]);
            if v > 11.0 && c != AIR {
                continue;
            }
            if (1..5).contains(&i) {
                m.put(x, y, z, AIR, CUBE);
            }
            m.put(x, y - i, z, FLAG, RAMP + (along + 2) % 4);
            if i < 6 {
                m.put(x, y - i - 1, z, plan.pier, UNDER + along);
            }
        }
    }
}

/// Opens the middle of floor `k`, but for a beam or two.
fn well(m: &mut Mason, k: i32) {
    let y = floor(k);
    let cross = m.r.chance(0.5);
    for a in -3..3 {
        for b in -3..3 {
            let on = if k % 2 == 0 { a } else { b };
            let beam = (-1..1).contains(&on) || cross && a == b;
            let (x, z) = (MID as i32 + a, MID as i32 + b);
            m.put(x, y, z, if beam { BEAM } else { AIR }, CUBE);
        }
    }
}

fn room(m: &mut Mason, k: i32, kind: Room, plan: &Plan, flights: &[(usize, bool)], kegs: &mut Vec<V3>) {
    let y0 = floor(k);
    let y = y0 + 1;
    // Keep clear of the stairs up and the stairs down.
    let mut ways: Vec<usize> = vec![flights[k as usize + 1].0];
    if k > 0 {
        ways.push(flights[k as usize].0);
    }
    let clear = |x: i32, z: i32| {
        let (dx, dz) = off(x, z);
        within(dx, dz, 2.0) && ways.iter().all(|&d| dx * WAYS[d][0] as f32 + dz * WAYS[d][1] as f32 <= 7.0)
    };
    let spot = |m: &mut Mason| loop {
        let (x, z) = (m.r.int(20, 44), m.r.int(20, 44));
        if clear(x, z) {
            return (x, z);
        }
    };
    match kind {
        Room::Gate | Room::Hall => {
            for (a, b) in [(1.5f32, 8.5f32), (-1.5, 8.5), (8.5, 1.5), (8.5, -1.5), (1.5, -8.5), (-1.5, -8.5), (-8.5, 1.5), (-8.5, -1.5)] {
                let (x, z) = ((MID + a).floor() as i32, (MID + b).floor() as i32);
                if clear(x, z) && kind == Room::Hall {
                    for y in y..y0 + STOREY {
                        if m.free(x, y, z) {
                            m.put(x, y, z, plan.pier, PILLAR);
                        }
                    }
                }
            }
            for x in 27..37 {
                for z in 31..33 {
                    if !m.free(x, y0, z) && m.w.at([x, y0, z]) != BEAM {
                        m.put(x, y0, z, CLOTH, CUBE);
                    }
                }
            }
        }
        Room::Library => {
            for row in [22, 27, 36, 41] {
                for t in 21..43 {
                    let (x, z) = if k % 2 == 0 { (row, t) } else { (t, row) };
                    if (t / 4) % 3 == 1 || !clear(x, z) {
                        continue;
                    }
                    let h = m.r.int(2, 5);
                    for y in y..y + h {
                        if m.free(x, y, z) && !m.free(x, y - 1, z) {
                            m.put(x, y, z, SHELF, CUBE);
                        }
                    }
                }
            }
        }
        Room::Store => {
            for _ in 0..26 {
                let (x, z) = spot(m);
                let h = m.r.int(1, 4);
                let stuff = if m.r.chance(0.16) { POWDER } else { CRATE };
                for y in y..y + if stuff == POWDER { 1 } else { h } {
                    m.stand(x, y, z, stuff, if stuff == POWDER { PILLAR } else { CUBE });
                }
            }
            for _ in 0..2 {
                let (x, z) = spot(m);
                if m.free(x, y, z) && !m.free(x, y0, z) {
                    kegs.push(v3(x as f32 + 0.5, y as f32, z as f32 + 0.5));
                }
            }
        }
        Room::Garden => {
            for z in 20..44 {
                for x in 20..44 {
                    if clear(x, z) && !m.free(x, y0, z) && matches!(m.w.at([x, y0, z]), PLANK | FLAG) && hash(x / 3, k, z / 3) % 5 > 1 {
                        m.put(x, y0, z, GRASS, CUBE);
                    }
                }
            }
            for _ in 0..5 {
                let (x, z) = spot(m);
                if m.stand(x, y, z, LOG, PILLAR) {
                    m.put(x, y + 1, z, LOG, PILLAR);
                    m.put(x, y + 2, z, LEAF, CUBE);
                    for d in WAYS {
                        if m.free(x + d[0], y + 2, z + d[1]) {
                            m.put(x + d[0], y + 2, z + d[1], LEAF, CUBE);
                        }
                    }
                    if m.free(x, y + 3, z) {
                        m.put(x, y + 3, z, LEAF, SPIRE);
                    }
                }
            }
            for _ in 0..14 {
                let (x, z) = spot(m);
                m.stand(x, y, z, LEAF, SLAB);
            }
        }
        Room::Chapel => {
            for v in [0, 3, 6, 9] {
                for u in [-3, -2, 1, 2] {
                    let (x, z) = (MID as i32 + u, MID as i32 - 8 + v * 2);
                    if clear(x, z) {
                        m.stand(x, y, z, BEAM, SLAB);
                    }
                }
            }
            for (a, b) in [(-8, -8), (7, -8), (-8, 7), (7, 7)] {
                let (x, z) = (MID as i32 + a, MID as i32 + b);
                if clear(x, z) && m.stand(x, y, z, MARBLE, CUBE) {
                    m.put(x, y + 1, z, GOLD, SPIRE);
                }
            }
        }
        Room::Barracks => {
            for t in 21..43 {
                for h in 0..STOREY - 1 {
                    let door = matches!(t, 24 | 25 | 31 | 32 | 38 | 39) && h < 3;
                    for (x, z) in [(t, 27), (t, 36)] {
                        if !door && clear(x, z) && m.free(x, y + h, z) && !m.free(x, y0, z) {
                            m.put(x, y + h, z, PLANK, CUBE);
                        }
                    }
                }
            }
            for _ in 0..8 {
                let (x, z) = spot(m);
                m.stand(x, y, z, CLOTH, SLAB);
            }
        }
        Room::Loft => {
            for z in 20..44 {
                for x in 20..44 {
                    let (dx, dz) = off(x, z);
                    let near_pier = (3.0..7.0).contains(&dx.abs()) && (3.0..7.0).contains(&dz.abs());
                    let on_beam = (4.0..5.0).contains(&dx.abs()) || (4.0..5.0).contains(&dz.abs());
                    if k > 0 && within(dx, dz, 4.0) && clear(x, z) && !near_pier {
                        m.put(x, y0, z, if on_beam { BEAM } else { AIR }, CUBE);
                    }
                }
            }
        }
        Room::Ruin => {
            for _ in 0..6 {
                let (x, z) = spot(m);
                let r = m.r.between(1.2, 2.3);
                for a in -3..=3 {
                    for b in -3..=3 {
                        let d = ((a * a + b * b) as f32).sqrt();
                        if d < r && k > 0 && clear(x + a, z + b) && matches!(m.w.at([x + a, y0, z + b]), PLANK | FLAG) {
                            m.put(x + a, y0, z + b, AIR, CUBE);
                        }
                    }
                }
            }
            for _ in 0..16 {
                let (x, z) = spot(m);
                let s = m.r.pick(&[CUBE, SLAB, SPIRE, RAMP, RAMP + 1, RAMP + 2, RAMP + 3]);
                m.stand(x, y, z, RUBBLE, s);
            }
        }
    }
}

/// Balconies, a ledge around, beams that stick out, and scaffolds: the way down
/// for those who would rather not use the stairs.
fn outside(m: &mut Mason, k: i32, s: i32, plan: &Plan, gate: usize) {
    if k == 0 {
        return;
    }
    let y = floor(k);
    for d in 0..4 {
        let (x, z) = by_wall(d, 0.5, 12.5);
        let door = m.free(x, y + 1, z);
        let deep = if door { m.r.int(2, 4) } else { 0 };
        for u in -3..3 {
            for v in 0..deep {
                let (x, z) = by_wall(d, u as f32 + 0.5, 13.5 + v as f32);
                m.put(x, y, z, FLAG, CUBE);
                if v == 0 {
                    m.put(x, y - 1, z, plan.pier, UNDER + (d as u8 + 2) % 4);
                }
                if (v == deep - 1 || u == -3 || u == 2) && (u + v) % 2 == 0 {
                    m.put(x, y + 1, z, plan.pier, POST);
                }
            }
        }
        for u in -6..6 {
            let (x, z) = by_wall(d, u as f32 + 0.5, 13.5);
            if m.free(x, y, z) && m.r.chance(0.8) {
                m.put(x, y, z, plan.wall[0], if k % 2 == 0 { SLAB_TOP } else { UNDER + (d as u8 + 2) % 4 });
            }
        }
        // A pole to run out on, or to hook.
        if !door && m.r.chance(0.6) {
            let u = m.r.int(-4, 4) as f32 + 0.5;
            for v in 0..4 {
                let (x, z) = by_wall(d, u, 13.5 + v as f32);
                m.put(x, y, z, BEAM, CUBE);
            }
        }
        // Boards on posts, hung on the wall between two floors.
        if k < s && d != gate && m.r.chance(0.35) {
            let from = m.r.int(-5, 0);
            for u in from..from + 5 {
                for v in [13.5, 14.5] {
                    let (x, z) = by_wall(d, u as f32 + 0.5, v);
                    let y = y - 3;
                    if m.free(x, y, z) {
                        m.put(x, y, z, PLANK, SLAB_TOP);
                    }
                }
            }
        }
    }
}

/// The roof: battlements, and what is left of a belfry.
fn crown(m: &mut Mason, s: i32, plan: &Plan) {
    let y = floor(s) + 1;
    for z in 16..48 {
        for x in 16..48 {
            let (dx, dz) = off(x, z);
            if within(dx, dz, 0.0) && !within(dx, dz, 1.0) {
                m.put(x, y, z, plan.wall[0], CUBE);
                if (x + z) % 4 < 2 {
                    m.put(x, y + 1, z, plan.wall[0], CUBE);
                }
            }
        }
    }
    for (a, b) in [(-3, -3), (2, -3), (-3, 2), (2, 2)] {
        let (x, z) = (MID as i32 + a, MID as i32 + b);
        let h = if (a, b) == (2, 2) { 2 } else { 4 };
        for i in 0..h {
            m.put(x, y + i, z, plan.pier, PILLAR);
        }
    }
    for a in -3..3 {
        for b in -3..3 {
            if a >= 1 && b >= 0 || a + b > 2 {
                continue;
            }
            let (x, z) = (MID as i32 + a, MID as i32 + b);
            let form = match (a, b) {
                (-3, -3) => HIP,
                (-3, _) => RAMP,
                (_, -3) => RAMP + 1,
                _ => CUBE,
            };
            m.put(x, y + 4, z, ROOF, form);
            if form == CUBE && a < 1 && b < 1 {
                m.put(x, y + 5, z, ROOF, if a == -2 && b == -2 { HIP } else if a == -2 { RAMP } else if b == -2 { RAMP + 1 } else { CUBE });
            }
        }
    }
}
