//! Lays out a floor: rooms on a grid of plots, passages between them, a guardian
//! behind a gate, and things to look at, break and bring down.

use crate::cells::*;
use crate::foes::Kind;
use crate::maths::*;
use crate::stuff::*;
use crate::themes::*;

/// Where the ground is: the layers below this are solid.
pub const GROUND: i32 = 12;
/// Plots are 46 to a side, four by four of them.
const PLOT: i32 = 46;
const EDGE: i32 = 4;
const SIDE: usize = 4;
/// Half as wide as a passage, and how high it is.
const PASS: i32 = 5;
const LOFT: i32 = 11;

pub const CHIMES: usize = 3;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    Start,
    Plain,
    Chime,
    Shop,
    Shrine,
    /// Walled off: only earth lies in the way.
    Secret,
    Guardian,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Shape {
    Hall,
    Round,
    Cave,
}

#[derive(Clone, Debug)]
pub struct Room {
    pub x: f32,
    pub z: f32,
    /// Half its size.
    pub w: f32,
    pub d: f32,
    pub h: f32,
    pub what: Use,
    shape: Shape,
    seed: i32,
}

impl Room {
    pub fn middle(&self) -> V3 {
        v3(self.x, GROUND as f32, self.z)
    }
    pub fn holds(&self, p: V3) -> bool {
        (p.x - self.x).abs() <= self.w && (p.z - self.z).abs() <= self.d
    }
    /// Below 0 inside, seen from above.
    fn rim(&self, p: V3) -> f32 {
        let (dx, dz) = ((p.x - self.x).abs(), (p.z - self.z).abs());
        let oval = ((dx / self.w).powi(2) + (dz / self.d).powi(2)).sqrt() * self.w.min(self.d) - self.w.min(self.d);
        match self.shape {
            Shape::Hall => (dx - self.w).max(dz - self.d),
            Shape::Round => oval,
            // Far off it makes no difference.
            Shape::Cave if oval > 9.0 => oval,
            Shape::Cave => oval + (noise(p, 0.12, self.seed) - 0.35) * 9.0,
        }
    }
    /// How high the roof is over a place.
    /// `rim` is how far it is to the rim there.
    fn roof(&self, p: V3, rim: f32) -> f32 {
        let top = GROUND as f32 + self.h;
        match self.shape {
            Shape::Hall => top,
            Shape::Round => top + rim.max(-10.0) * -0.3 - 3.0,
            Shape::Cave => top - (rim + 9.0).max(0.0) * 0.6 + noise(p.flat(), 0.2, self.seed + 7) * 5.0 - 3.0,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Thing {
    Chime(usize),
    Chest,
    /// Better than the others.
    Coffer,
    Shrine,
    Shop,
    /// The way down, once the guardian is gone.
    Stairs,
}

pub struct Floor {
    pub n: usize,
    pub world: World,
    pub rooms: Vec<Room>,
    pub things: Vec<(Thing, V3)>,
    pub foes: Vec<(Kind, V3)>,
    pub lamps: Vec<(V3, u32)>,
    pub start: V3,
    pub yaw: f32,
    /// What shuts the guardian's hall.
    pub gate: Vec<usize>,
    pub gate_at: V3,
    pub guardian: V3,
}

fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

/// 0 to 1, changing gently from place to place.
pub fn noise(p: V3, scale: f32, seed: i32) -> f32 {
    let q = p * scale;
    let f = [q.x.floor(), q.y.floor(), q.z.floor()];
    let t = [smooth(q.x - f[0]), smooth(q.y - f[1]), smooth(q.z - f[2])];
    let at = |i: usize| {
        let c = [i & 1, i >> 1 & 1, i >> 2];
        hash(f[0] as i32 + c[0] as i32 + seed * 131, f[1] as i32 + c[1] as i32, f[2] as i32 + c[2] as i32) as f32 / u32::MAX as f32
    };
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let x = |i: usize| mix(at(i), at(i + 1), t[0]);
    mix(mix(x(0), x(2), t[1]), mix(x(4), x(6), t[1]), t[2])
}

struct Mason {
    w: World,
    r: Rng,
    t: &'static Theme,
    lamps: Vec<(V3, u32)>,
}

impl Mason {
    /// Every cell of a box.
    fn each(lo: [i32; 3], hi: [i32; 3], mut f: impl FnMut(usize, V3)) {
        for y in lo[1].max(2)..=hi[1].min(NY as i32 - 3) {
            let odd = y & 1;
            let from = |v: i32| (v - odd + 1).div_euclid(2).max(1);
            let to = |v: i32, n: usize| (v - odd).div_euclid(2).min(n as i32 - 2);
            for j in from(lo[2])..=to(hi[2], NZ) {
                for i in from(lo[0])..=to(hi[0], NX) {
                    let c = [i * 2 + odd, y, j * 2 + odd];
                    f(index(c[0], c[1], c[2]), v3(c[0] as f32, c[1] as f32, c[2] as f32));
                }
            }
        }
    }

    /// Puts `m` wherever `at` says so, but not over bedrock.
    fn fill(&mut self, mid: V3, r: V3, m: u8, at: impl Fn(V3) -> bool) {
        let w = &mut self.w;
        let lo = [mid.x - r.x, mid.y - r.y, mid.z - r.z].map(|v| v.ceil() as i32);
        let hi = [mid.x + r.x, mid.y + r.y, mid.z + r.z].map(|v| v.floor() as i32);
        Mason::each(lo, hi, |i, p| {
            if w.mat[i] != BEDROCK && at(p) {
                w.lay(i, m);
            }
        });
    }

    fn block(&mut self, mid: V3, r: V3, m: u8) {
        self.fill(mid, r, m, |_| true);
    }

    /// How high the roof is over a place in the open.
    fn roof(&self, p: V3) -> f32 {
        let mut y = p.y + 2.0;
        while y < NY as f32 && !firm(self.w.at(v3(p.x, y, p.z))) {
            y += 0.5;
        }
        y
    }

    fn lamp(&mut self, p: V3) {
        if let Some(i) = self.w.cell_of(p) {
            if self.w.mat[i] != BEDROCK {
                self.w.lay(i, LAMP);
                self.lamps.push((middle(i), self.t.lamp));
            }
        }
    }

    /// A chain with something on it.
    fn hang(&mut self, p: V3, len: f32) -> f32 {
        let top = self.roof(p);
        let low = (top - len).max(p.y + 9.0);
        self.fill(v3(p.x, (top + low) * 0.5, p.z), v3(0.9, (top - low) * 0.5 + 1.0, 0.9), IRON, |q| (q.y as i32) & 1 == 0);
        low
    }

    fn sight(&mut self, s: Sight, room: &Room) {
        let r = &mut self.r;
        // Away from the middle, where people walk through.
        let (sx, sz) = (if r.chance(0.5) { 1.0 } else { -1.0 }, if r.chance(0.5) { 1.0 } else { -1.0 });
        let x = room.x + sx * r.between(7.0, (room.w - 4.0).max(7.5));
        let z = room.z + sz * r.between(7.0, (room.d - 4.0).max(7.5));
        let g = GROUND as f32;
        let p = v3(x, g, z);
        if room.rim(p) > -3.0 && s != Sight::Pool && s != Sight::Pillars {
            return;
        }
        let wall = self.t.wall;
        match s {
            Sight::Pillars => {
                let (px, pz) = (room.w * 0.55, room.d * 0.55);
                let thick = self.r.between(2.0, 3.2);
                for (sx, sz) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
                    let at = v3(room.x + px.max(7.5) * sx, g, room.z + pz.max(7.5) * sz);
                    if room.rim(at) > -2.0 {
                        continue;
                    }
                    let top = self.roof(at);
                    self.fill(v3(at.x, (g + top) * 0.5, at.z), v3(thick + 1.5, (top - g) * 0.5 + 1.0, thick + 1.5), wall, |q| {
                        let end = (q.y - g).min(top - q.y) < 2.0;
                        (q - at).flat().len() <= thick + if end { 1.5 } else { 0.0 }
                    });
                }
            }
            Sight::Chandelier => {
                let low = self.hang(p, self.r.clone().between(5.0, 9.0));
                self.fill(v3(x, low, z), v3(5.0, 1.0, 5.0), IRON, |q| {
                    let d = (q - v3(x, q.y, z)).len();
                    d > 2.5 && d < 4.6 || (q.x - x).abs() < 0.9 || (q.z - z).abs() < 0.9
                });
                for (dx, dz) in [(4.0, 0.0), (-4.0, 0.0)] {
                    self.lamp(v3(x + dx, low + 2.0, z + dz));
                }
            }
            Sight::Hanging => {
                // A great weight on one chain: a bell, a cage, a block.
                let low = self.hang(p, self.r.clone().between(3.0, 7.0));
                let m = self.r.pick(&[IRON, STONE, wall]);
                self.fill(v3(x, low - 2.5, z), v3(4.0, 3.5, 4.0), m, |q| (q - v3(x, low + 1.0, z)).flat().len() < 2.0 + (low + 1.0 - q.y) * 0.45);
            }
            Sight::Kegs => {
                for _ in 0..self.r.int(1, 4) {
                    let at = p + v3(self.r.between(-3.0, 3.0), 1.0, self.r.between(-3.0, 3.0));
                    self.fill(at, v3(1.6, 2.6, 1.6), KEG, |q| (q - at).flat().len() < 1.6);
                }
            }
            Sight::Cask => {
                let at = p + v3(0.0, 3.0, 0.0);
                self.fill(at, v3(4.0, 3.5, 4.0), WOOD, |q| ((q - at).x.powi(2) + (q - at).y.powi(2)).sqrt() < 3.6);
                self.fill(at, v3(3.0, 2.0, 2.4), OIL, |q| ((q - at).x.powi(2) + (q - at).y.powi(2)).sqrt() < 2.2);
            }
            Sight::Crates => {
                for _ in 0..self.r.int(2, 5) {
                    let k = self.r.between(1.4, 2.6);
                    let at = p + v3(self.r.between(-4.0, 4.0), k, self.r.between(-4.0, 4.0));
                    self.block(at, v3(k, k, k), WOOD);
                    if self.r.chance(0.4) {
                        self.block(at + v3(0.0, k * 1.8, 0.0), v3(k * 0.7, k * 0.8, k * 0.7), WOOD);
                    }
                }
            }
            Sight::Beams => {
                // Two posts and a beam right across the room, with a load.
                let top = g + (room.h - 5.0).min(15.0);
                let along = room.d - 2.0;
                self.block(v3(x, top, room.z), v3(1.2, 1.2, along + 3.0), WOOD);
                for s in [1.0, -1.0] {
                    self.block(v3(x, (g + top) * 0.5, room.z + along * 0.6 * s), v3(1.2, (top - g) * 0.5 + 1.0, 1.2), WOOD);
                }
                self.block(v3(x, top + 2.4, room.z + along * 0.3), v3(2.4, 1.6, 3.4), wall);
            }
            Sight::Pool => {
                let (rx, rz) = (self.r.between(6.0, room.w * 0.6), self.r.between(6.0, room.d * 0.6));
                let deep = if self.t.pool == LAVA { 2.0 } else { 3.0 };
                let m = self.t.pool;
                let at = v3(room.x + sx * room.w * 0.45, g - deep * 0.5, room.z + sz * room.d * 0.45);
                let (rim, seed) = (room.clone(), room.seed);
                self.fill(at, v3(rx, deep * 0.5, rz), m, |q| {
                    rim.rim(q) < -1.0
                        && ((q.x - at.x) / rx).powi(2) + ((q.z - at.z) / rz).powi(2) < 0.7 + noise(q, 0.25, seed) * 0.4
                        // A way across always stays dry.
                        && (m != LAVA || (q.x - rim.x).abs() > 5.0 && (q.z - rim.z).abs() > 5.0)
                });
            }
            Sight::Hopper => {
                // A bin in the roof full of sand, on boards.
                let top = self.roof(p);
                let m = if self.t.pool == LAVA { RUBBLE } else { SAND };
                self.block(v3(x, top + 3.0, z), v3(5.0, 4.0, 5.0), wall);
                self.block(v3(x, top + 3.5, z), v3(3.4, 3.4, 3.4), m);
                self.block(v3(x, top - 0.5, z), v3(4.4, 1.0, 4.4), WOOD);
            }
            Sight::Mushrooms => {
                for _ in 0..self.r.int(2, 4) {
                    let at = p + v3(self.r.between(-7.0, 7.0), 0.0, self.r.between(-7.0, 7.0));
                    let tall = self.r.between(5.0, (room.h - 6.0).max(6.0));
                    let cap = tall * 0.32 + 1.6;
                    if room.rim(at) > -3.0 || (at.x - room.x).abs() < 5.0 || (at.z - room.z).abs() < 5.0 {
                        continue;
                    }
                    self.fill(at + v3(0.0, tall * 0.5, 0.0), v3(1.5, tall * 0.5 + 0.5, 1.5), BONE, |q| (q - at).flat().len() < 1.5);
                    let c = at + v3(0.0, tall, 0.0);
                    self.fill(c + v3(0.0, cap * 0.3, 0.0), v3(cap, cap * 0.6, cap), FUNGUS, |q| {
                        let d = q - c;
                        d.flat().len2() + (d.y * 1.6).powi(2) < cap * cap
                    });
                    if self.r.chance(0.3) {
                        self.lamp(c + v3(0.0, -1.0, 1.6));
                    }
                }
            }
            Sight::Spores => {
                let c = p + v3(0.0, 5.0, 0.0);
                let seed = room.seed;
                self.fill(c, v3(7.0, 5.0, 7.0), GAS, |q| (q - c).len() < 7.0 && hash(q.x as i32 + seed, q.y as i32, q.z as i32) % 3 == 0);
                // Only the air of the room.
                let w = &mut self.w;
                Mason::each([(x - 8.0) as i32, 2, (z - 8.0) as i32], [(x + 8.0) as i32, GROUND - 1, (z + 8.0) as i32], |i, _| {
                    if w.mat[i] == GAS {
                        w.lay(i, MOSS);
                    }
                });
            }
            Sight::Spikes => {
                let m = if self.t.wall == ICE { ICE } else { STONE };
                for _ in 0..self.r.int(3, 7) {
                    let at = v3(room.x + self.r.between(-room.w, room.w) * 0.8, g, room.z + self.r.between(-room.d, room.d) * 0.8);
                    if room.rim(at) > -2.0 {
                        continue;
                    }
                    let top = self.roof(at) + 1.0;
                    let len = self.r.between(5.0, (room.h - 6.0).max(6.0));
                    let thick = 0.9 + len * 0.16;
                    self.fill(v3(at.x, top - len * 0.5, at.z), v3(thick, len * 0.5, thick), m, |q| (q - at).flat().len() < (q.y - top + len) / len * thick);
                }
            }
            Sight::Crystals => {
                for _ in 0..self.r.int(2, 5) {
                    let at = p + v3(self.r.between(-4.0, 4.0), -1.0, self.r.between(-4.0, 4.0));
                    let lean = v3(self.r.between(-0.5, 0.5), 1.0, self.r.between(-0.5, 0.5)).unit();
                    let len = self.r.between(5.0, 11.0);
                    self.fill(at + v3(0.0, 5.0, 0.0), v3(8.0, 8.0, 8.0), CRYSTAL, |q| {
                        let t = (q - at).dot(lean);
                        t > 0.0 && t < len && (q - at - lean * t).len() < 1.7 * (1.0 - t / len) + 0.7
                    });
                }
                if self.r.chance(0.6) {
                    self.lamp(p + v3(0.0, 2.0, 0.0));
                }
            }
            Sight::Statue => {
                let m = self.r.pick(&[wall, STONE, BONE]);
                self.block(p + v3(0.0, 1.0, 0.0), v3(2.9, 1.0, 2.9), wall);
                self.block(p + v3(0.0, 4.0, 0.0), v3(1.6, 2.6, 1.6), m);
                let c = p + v3(0.0, 9.0, 0.0);
                self.fill(c, v3(3.0, 3.4, 2.4), m, |q| ((q.x - x) / 3.0).powi(2) + ((q.y - c.y) / 3.4).powi(2) + ((q.z - z) / 2.4).powi(2) < 1.0);
                self.fill(p + v3(0.0, 13.4, 0.0), v3(1.7, 1.7, 1.7), m, |q| (q - p - v3(0.0, 13.4, 0.0)).len() < 1.8);
            }
            Sight::Heap => {
                let m = match self.t.wall {
                    ICE => SNOW,
                    SANDSTONE => SAND,
                    _ => RUBBLE,
                };
                let k = self.r.between(3.5, 6.5);
                self.fill(p, v3(k * 1.5, k, k * 1.5), m, |q| q.y >= g - 1.0 && (q - p).flat().len() * 0.7 + (q.y - g) < k);
            }
            Sight::Ore => {
                // In the wall, where the light catches it.
                let a = self.r.between(0.0, std::f32::consts::TAU);
                let d = v3(a.cos(), 0.0, a.sin());
                let from = v3(room.x, g + self.r.between(3.0, 8.0), room.z);
                if let Some(t) = self.w.cast(from, d, 40.0) {
                    let at = from + d * (t + 1.0);
                    for i in World::ball(at, 2.6) {
                        if solid(self.w.mat[i]) && self.w.mat[i] != BEDROCK && self.r.chance(0.6) {
                            self.w.lay(i, ORE);
                        }
                    }
                }
            }
        }
    }
}

pub fn floor(n: usize, seed: u64) -> Floor {
    let t = &THEMES[n.min(FLOORS - 1)];
    let mut r = Rng::new(seed ^ (n as u64 + 1).wrapping_mul(0xA5A5_1234_9E3B));

    // Which plots have a room. The guardian has the two at `gx` in the far row.
    let gx = r.int(0, SIDE as i32 - 1) as usize;
    let door = gx + r.int(0, 2) as usize;
    let start = 3 * SIDE + r.int(0, SIDE as i32) as usize;
    let taken = |p: usize| p == gx || p == gx + 1;
    let around = |p: usize| {
        let (x, z) = (p % SIDE, p / SIDE);
        let mut v = Vec::new();
        if x > 0 { v.push(p - 1) }
        if x + 1 < SIDE { v.push(p + 1) }
        if z > 0 { v.push(p - SIDE) }
        if z + 1 < SIDE { v.push(p + SIDE) }
        v.retain(|&q| !taken(q));
        v
    };
    // A walk through every plot but the guardian's, then some links more.
    let mut links: Vec<(usize, usize)> = Vec::new();
    let mut seen = vec![start];
    let mut path = vec![start];
    while let Some(&at) = path.last() {
        let next: Vec<usize> = around(at).into_iter().filter(|q| !seen.contains(q)).collect();
        if next.is_empty() || path.len() > 5 && r.chance(0.3) {
            path.pop();
            continue;
        }
        let to = r.pick(&next);
        links.push((at, to));
        seen.push(to);
        path.push(to);
    }
    // Rooms at the end of the way are left out: rock, or a secret.
    let gate_room = door + SIDE;
    let mut secret = None;
    for _ in 0..20 {
        let ends: Vec<usize> = seen.iter().copied().filter(|&p| {
            p != start && p != gate_room && links.iter().filter(|l| l.0 == p || l.1 == p).count() == 1
        }).collect();
        if seen.len() <= 10 || ends.is_empty() {
            break;
        }
        let out = r.pick(&ends);
        if secret.is_none() {
            secret = Some((out, links.iter().find(|l| l.1 == out || l.0 == out).copied().unwrap_or((out, out))));
        }
        seen.retain(|&p| p != out);
        links.retain(|l| l.0 != out && l.1 != out);
    }
    for &p in &seen.clone() {
        for q in around(p) {
            if q > p && seen.contains(&q) && !links.contains(&(p, q)) && !links.contains(&(q, p)) && r.chance(0.35) {
                links.push((p, q));
            }
        }
    }

    // What each is for. A chime is never in the first room.
    let mut uses = vec![(start, Use::Start)];
    let mut left: Vec<usize> = seen.iter().copied().filter(|&p| p != start).collect();
    let mut take = |r: &mut Rng, what: Use| {
        if !left.is_empty() {
            let i = r.int(0, left.len() as i32) as usize;
            uses.push((left.swap_remove(i), what));
        }
    };
    for _ in 0..CHIMES {
        take(&mut r, Use::Chime);
    }
    take(&mut r, Use::Shrine);
    if n % 2 == 1 || n == 6 {
        take(&mut r, Use::Shop);
    }
    uses.extend(left.iter().map(|&p| (p, Use::Plain)));
    if let Some((p, _)) = secret {
        uses.push((p, Use::Secret));
    }

    let centre = |p: usize| ((EDGE + p as i32 % SIDE as i32 * PLOT + PLOT / 2) as f32, (EDGE + p as i32 / SIDE as i32 * PLOT + PLOT / 2) as f32);
    let mut rooms: Vec<Room> = Vec::new();
    for &(p, what) in &uses {
        let (x, z) = centre(p);
        let small = what == Use::Secret;
        let shape = if small { Shape::Round } else if r.chance(t.caves) { Shape::Cave } else if r.chance(0.3) { Shape::Round } else { Shape::Hall };
        let wide = if shape == Shape::Hall { (13.0, 18.0) } else { (16.0, 20.0) };
        rooms.push(Room {
            x,
            z,
            w: if small { 10.0 } else { r.between(wide.0, wide.1) },
            d: if small { 10.0 } else { r.between(wide.0, wide.1) },
            h: if small { 11.0 } else { r.between(15.0, 25.0) },
            what,
            shape,
            seed: r.int(0, 1000),
        });
    }
    let (ax, az) = centre(gx);
    let hall = Room { x: ax + PLOT as f32 / 2.0, z: az, w: PLOT as f32 - 5.0, d: 18.0, h: 28.0, what: Use::Guardian, shape: Shape::Hall, seed: 5 };

    // Rock first, then what is cut out of it.
    let mut m = Mason { w: World::new(seed ^ n as u64), r, t, lamps: Vec::new() };
    let rock = m.r.int(0, 1000);
    // Veins of the other rock, looked up every few cells: this is most of the work.
    const V: usize = NX / 2;
    let mut veins = vec![0.0; V * V];
    for y in 2..NY - 2 {
        if y == 2 || y % 4 == 0 {
            for (k, v) in veins.iter_mut().enumerate() {
                *v = noise(v3((k % V) as f32 * 4.0, y as f32, (k / V) as f32 * 4.0), 0.09, rock);
            }
        }
        for j in 1..NZ - 1 {
            for i in 1..NX - 1 {
                let rough = (hash(i as i32, y as i32, j as i32) & 63) as f32 * 0.0012;
                let k = veins[j / 2 * V + i / 2] + rough > 0.65;
                m.w.lay(y * LAYER + j * NX + i, t.rock[k as usize]);
            }
        }
    }
    let cut = |m: &mut Mason, room: &Room| {
        let shell = if room.what == Use::Guardian { 5.0 } else { 2.0 };
        let (w, d) = (room.w + shell + 3.0, room.d + shell + 3.0);
        let lo = [(room.x - w) as i32, GROUND - 3, (room.z - d) as i32];
        let hi = [(room.x + w) as i32, GROUND + room.h as i32 + 6, (room.z + d) as i32];
        let built = room.shape != Shape::Cave;
        let world = &mut m.w;
        let t = m.t;
        Mason::each(lo, hi, |i, p| {
            let rim = room.rim(p);
            if rim > shell || world.mat[i] == AIR && rim > 0.0 {
                return;
            }
            let roof = room.roof(p, rim);
            let (low, high) = (p.y >= GROUND as f32, p.y <= roof);
            if rim <= 0.0 && low && high {
                world.lay(i, AIR);
            } else if world.mat[i] != AIR && rim <= shell && p.y <= roof + shell {
                // Nothing gets round the gate through the wall.
                if room.what == Use::Guardian && (rim > 2.0 || p.y > roof + 2.0 || p.y < GROUND as f32 - 2.0) {
                    world.lay(i, BEDROCK);
                } else if !low && rim <= 0.0 {
                    world.lay(i, t.floor);
                } else if built {
                    world.lay(i, t.wall);
                }
            }
        });
    };
    for room in &rooms {
        cut(&mut m, room);
    }
    let passage = |m: &mut Mason, a: usize, b: usize, with: u8| {
        let ((ax, az), (bx, bz)) = (centre(a), centre(b));
        let (lx, hx, lz, hz) = (ax.min(bx) as i32, ax.max(bx) as i32, az.min(bz) as i32, az.max(bz) as i32);
        let along_x = hx > lx;
        let (px, pz) = if along_x { (0, PASS + 2) } else { (PASS + 2, 0) };
        let t = m.t;
        let world = &mut m.w;
        Mason::each([lx - px, GROUND - 2, lz - pz], [hx + px, GROUND + LOFT + 2, hz + pz], |i, p| {
            let off = if along_x { (p.z - az).abs() } else { (p.x - ax).abs() };
            let arch = LOFT as f32 - (off - 2.0).max(0.0) * 0.7;
            let inner = off < PASS as f32 && p.y >= GROUND as f32 && p.y < GROUND as f32 + arch;
            if world.mat[i] == AIR || world.mat[i] == BEDROCK {
            } else if inner {
                world.lay(i, with);
            } else if p.y < GROUND as f32 {
                world.lay(i, t.floor);
            } else {
                world.lay(i, t.wall);
            }
        });
    };
    for &(a, b) in &links {
        passage(&mut m, a, b, AIR);
    }
    if let Some((_, (a, b))) = secret {
        passage(&mut m, a, b, DIRT);
    }
    // The guardian's hall goes in last, so that its walls are whole; then the
    // way to it, and the gate.
    cut(&mut m, &hall);
    let (dx, _) = centre(door);
    let front = hall.z + hall.d;
    let mut gate = Vec::new();
    let (_, gz) = centre(gate_room);
    {
        let w = &mut m.w;
        Mason::each([dx as i32 - PASS, GROUND, front as i32 - 2], [dx as i32 + PASS, GROUND + LOFT, gz as i32], |i, p| {
            let off = (p.x - dx).abs();
            if off < PASS as f32 && p.y < GROUND as f32 + LOFT as f32 - (off - 2.0).max(0.0) * 0.7 {
                let shut = p.z > front + 1.0 && p.z < front + 4.5;
                w.lay(i, if shut { BEDROCK } else { AIR });
                if shut {
                    gate.push(i);
                }
            }
        });
    }

    let g = GROUND as f32;
    let mut things = Vec::new();
    let mut foes = Vec::new();
    let mut chimes = 0;
    let total: u32 = t.foes.iter().map(|f| f.1).sum();
    for room in &rooms {
        let c = room.middle();
        // What the room is for stands in a corner of its middle.
        let spot = |r: &mut Rng, m: &World| {
            for _ in 0..60 {
                let p = v3(c.x + r.between(-0.75, 0.75) * room.w, g, c.z + r.between(-0.75, 0.75) * room.d);
                if room.rim(p) < -4.0 && (0..6).all(|k| {
                    let a = k as f32 * 1.047;
                    (0..4).all(|y| m.at(p + v3(a.cos() * 2.2, 0.8 + y as f32 * 2.0, a.sin() * 2.2)) == AIR)
                }) && firm(m.at(p - v3(0.0, 0.9, 0.0))) {
                    return p;
                }
            }
            c
        };
        let mut n_sights = m.r.int(2, 5);
        match room.what {
            Use::Start => n_sights = 2,
            Use::Secret => n_sights = 0,
            _ => {}
        }
        let all: u32 = t.sights.iter().map(|s| s.1).sum();
        for _ in 0..n_sights {
            let mut k = m.r.int(0, all as i32) as u32;
            let s = t.sights.iter().find(|s| {
                let hit = k < s.1;
                k = k.saturating_sub(s.1);
                hit
            });
            if let Some(s) = s {
                m.sight(s.0, room);
            }
        }
        // The crossing stays open whatever was built.
        let (cx, cz) = (c.x, c.z);
        m.fill(c + v3(0.0, 5.0, 0.0), v3(room.w, 5.0, room.d), AIR, |q| {
            ((q.x - cx).abs() < 3.4 || (q.z - cz).abs() < 3.4) && room.rim(q) < 0.0 && q.y >= g
        });
        // Two lamps on the walls.
        for k in 0..if room.what == Use::Secret { 1 } else { 2 } {
            let a = m.r.between(0.0, 1.5) + k as f32 * 3.1;
            let d = v3(a.cos(), 0.0, a.sin());
            let from = c + v3(0.0, 8.0, 0.0);
            if let Some(far) = m.w.cast(from, d, 60.0) {
                if far > 6.0 {
                    m.lamp(from + d * (far - 0.8));
                }
            }
        }
        match room.what {
            Use::Chime => {
                things.push((Thing::Chime(chimes), spot(&mut m.r, &m.w)));
                chimes += 1;
            }
            Use::Shop => things.push((Thing::Shop, spot(&mut m.r, &m.w))),
            Use::Shrine => things.push((Thing::Shrine, spot(&mut m.r, &m.w))),
            Use::Secret => {
                things.push((Thing::Coffer, c + v3(3.0, 0.0, 0.0)));
                things.push((Thing::Chest, c - v3(3.0, 0.0, 0.0)));
            }
            Use::Plain => things.push((Thing::Chest, spot(&mut m.r, &m.w))),
            _ => {}
        }
        if room.what == Use::Chime && m.r.chance(0.3) {
            things.push((Thing::Chest, spot(&mut m.r, &m.w)));
        }
        let many = match room.what {
            Use::Start | Use::Secret | Use::Shop => 0,
            Use::Shrine => 1,
            _ => m.r.int(2, 4) + n as i32 / 3,
        };
        for _ in 0..many {
            let mut k = m.r.int(0, total as i32) as u32;
            let kind = t.foes.iter().find(|f| {
                let hit = k < f.1;
                k = k.saturating_sub(f.1);
                hit
            }).map_or(Kind::Crawler, |f| f.0);
            foes.push((kind, spot(&mut m.r, &m.w)));
        }
    }
    // The hall of the guardian: pillars to run round, and lamps.
    for sx in [-1.0, 0.0, 1.0] {
        for sz in [-1.0, 1.0] {
            let at = v3(hall.x + sx * 22.0, g + 14.0, hall.z + sz * 9.0);
            m.fill(at, v3(3.0, 15.5, 3.0), t.wall, |q| (q - at).flat().len() < 2.6);
            m.lamp(at + v3(0.0, -4.0, -sz * 3.0));
        }
    }
    let first = rooms[0].middle();
    let towards = links.iter().find(|l| l.0 == start || l.1 == start).map(|l| if l.0 == start { l.1 } else { l.0 });
    let yaw = towards.map_or(0.0, |p| (v3(centre(p).0, 0.0, centre(p).1) - first.flat()).yaw());
    m.w.wake_all();
    m.w.loose.clear();
    m.w.dirty.fill(true);
    let guardian = hall.middle();
    things.push((Thing::Stairs, guardian));
    rooms.push(hall);
    Floor { n, world: m.w, rooms, things, foes, lamps: m.lamps, start: first, yaw, gate, gate_at: v3(dx, g, front + 3.0), guardian }
}
