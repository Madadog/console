//! The land on top of it all: hills under an open sky, a waystone, a way down,
//! and what else each of the seven has. The lie of the land follows from the
//! seed and the place alone, across all seven, so one runs on into the next.
//!
//! `marks.rs` has what stands on it.

use super::*;
use crate::atlas::{self, Land};
use crate::sky::Rgb;
use crate::atlas::{HOME, LANDS};
use crate::wilds::{dwellers, in_mound, MOUND, POOL};

/// Where the ground lies on the whole.
const LEVEL: f32 = 88.0;
/// How far level ground takes to go over into the hills.
const FADE: f32 = 34.0;
/// How far to either side of a border two lands mix.
const MIX: f32 = 56.0;
/// How deep any soil goes.
const SOIL: i32 = 44;
/// Coarse steps in which the hills are worked out.
const G: usize = 4;

/// What a stretch of a land is given to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    /// The way down.
    Mouth,
    /// The waystone, and where one arrives.
    Stone,
    /// The village at home, round its waystone.
    Village,
    Tarn,
    Camp,
    Gorge,
    Watch,
    Crypt,
    Circle,
    Chapel,
    Graves,
    Hut,
    Toadstools,
    Fallen,
    Den,
    Mill,
    Farm,
    Brook,
    Wreck,
    Boards,
    Drowned,
    Oasis,
    Temple,
    Ribs,
    Caravan,
    Causeway,
    Spire,
    Mine,
    Smithy,
    /// Water, or whatever a land has in its place.
    Pool,
}

impl Mark {
    /// How far it goes from its middle.
    pub fn half(self) -> i32 {
        match self {
            Mark::Village => 112,
            Mark::Mouth | Mark::Camp | Mark::Spire | Mark::Watch | Mark::Mill => 36,
            Mark::Stone | Mark::Smithy | Mark::Mine | Mark::Hut | Mark::Caravan | Mark::Den => 38,
            Mark::Tarn | Mark::Oasis | Mark::Causeway | Mark::Farm | Mark::Gorge => 58,
            Mark::Pool => 26,
            _ => 48,
        }
    }

    /// What the map calls it.
    pub fn name(self) -> &'static str {
        match self {
            Mark::Mouth => "THE WAY DOWN",
            Mark::Stone => "WAYSTONE",
            Mark::Village => "VILLAGE",
            Mark::Tarn => "FROZEN LAKE",
            Mark::Camp => "HUNTER'S CAMP",
            Mark::Gorge => "GORGE",
            Mark::Watch => "WATCHTOWER",
            Mark::Crypt => "LONG GRAVE",
            Mark::Circle => "STONE CIRCLE",
            Mark::Chapel => "CHAPEL",
            Mark::Graves => "GRAVES",
            Mark::Hut => "HUT ON STILTS",
            Mark::Toadstools => "TOADSTOOLS",
            Mark::Fallen => "FALLEN GIANT",
            Mark::Den => "OLDEST TREE",
            Mark::Mill => "WINDMILL",
            Mark::Farm => "FARM",
            Mark::Brook => "BROOK",
            Mark::Wreck => "WRECK",
            Mark::Boards => "BOARDWALK",
            Mark::Drowned => "SUNKEN HALL",
            Mark::Oasis => "OASIS",
            Mark::Temple => "TEMPLE",
            Mark::Ribs => "RIBS",
            Mark::Caravan => "CARAVAN",
            Mark::Causeway => "CAUSEWAY",
            Mark::Spire => "GLASS SPIRE",
            Mark::Mine => "OLD MINE",
            Mark::Smithy => "FIRE SMITHY",
            Mark::Pool => "POOL",
        }
    }
}

/// The places a land may have, and how many pools at most.
fn marks_of(l: Land) -> ([Mark; 4], usize) {
    match l {
        Land::Peaks => ([Mark::Tarn, Mark::Camp, Mark::Gorge, Mark::Watch], 0),
        Land::Barrows => ([Mark::Crypt, Mark::Circle, Mark::Chapel, Mark::Graves], 0),
        Land::Wood => ([Mark::Hut, Mark::Toadstools, Mark::Fallen, Mark::Den], 1),
        Land::Vale => ([Mark::Mill, Mark::Farm, Mark::Brook, Mark::Pool], 1),
        Land::Mire => ([Mark::Wreck, Mark::Boards, Mark::Drowned, Mark::Pool], 3),
        Land::Dunes => ([Mark::Oasis, Mark::Temple, Mark::Ribs, Mark::Caravan], 0),
        Land::Cinders => ([Mark::Causeway, Mark::Spire, Mark::Mine, Mark::Smithy], 1),
    }
}

/// Level ground with something on it.
#[derive(Clone, Copy, Debug)]
pub struct Lot {
    pub what: Mark,
    pub x: i32,
    pub z: i32,
    /// Where feet are there.
    pub y: i32,
    pub half: i32,
}

impl Lot {
    pub fn mid(&self) -> V3 {
        v3(self.x as f32, self.y as f32, self.z as f32)
    }
    pub fn off(&self, x: f32, z: f32) -> f32 {
        (x - self.x as f32).hypot(z - self.z as f32)
    }
}

/// The ground of one of the lands: `x` counts from its own edge, and goes on
/// past it into the next.
#[derive(Clone, Debug)]
pub struct Ground {
    pub land: Land,
    number: usize,
    world: i32,
    pub lots: Vec<Lot>,
    /// Trodden ways, from one place to another.
    pub paths: Vec<[(f32, f32); 2]>,
    /// The first open cell of each column, once that is worked out.
    tops: Vec<i16>,
}

/// Smooth noise over the ground, 0 to 1.
fn hills(x: f32, z: f32, step: f32, seed: i32) -> f32 {
    let (x, z) = (x / step, z / step);
    let (i, k) = (x.floor(), z.floor());
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fz) = (s(x - i), s(z - k));
    let v = |a: i32, c: i32| (hash(i as i32 + a, k as i32 + c, seed) & 0xFFFF) as f32 / 65535.0;
    let (a, b) = (v(0, 0) + (v(1, 0) - v(0, 0)) * fx, v(0, 1) + (v(1, 1) - v(0, 1)) * fx);
    a + (b - a) * fz
}

/// How far a place is from the line between two others.
fn from_line(x: f32, z: f32, [a, b]: [(f32, f32); 2]) -> f32 {
    let (dx, dz) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * dx + (z - a.1) * dz) / (dx * dx + dz * dz).max(1.0)).clamp(0.0, 1.0);
    (x - a.0 - dx * t).hypot(z - a.1 - dz * t)
}

impl Ground {
    pub fn of(seed: u32) -> Ground {
        let (number, world) = (atlas::number(seed), atlas::world(seed) as i32);
        let mut g = Ground { land: atlas::land(seed), number, world, lots: Vec::new(), paths: Vec::new(), tops: Vec::new() };
        let mut rng = Rng::new(seed as u64 * 7919 + 3);
        let home = number == HOME;
        let lot = |g: &Ground, what: Mark, x: i32, z: i32| {
            let half = what.half();
            // As high as the ground is there on the whole.
            let r = half as f32 * 0.7;
            let y = [(0.0, 0.0), (r, 0.0), (-r, 0.0), (0.0, r), (0.0, -r)].iter().map(|o| g.wild(x as f32 + o.0, z as f32 + o.1)).sum::<f32>() / 5.0;
            Lot { what, x, z, y: y as i32, half }
        };
        let side = if rng.chance(0.5) { 1 } else { -1 };
        let (sx, sz) = (360 - side * rng.int(100, 150), 240 + rng.int(-60, 61));
        let stone = if home { Mark::Village } else { Mark::Stone };
        g.lots.push(lot(&g, stone, sx, sz));
        g.lots.push(lot(&g, Mark::Mouth, sx + side * rng.int(200, 240), 240 + rng.int(-110, 111)));
        let (mut marks, pools) = marks_of(g.land);
        mix(&mut rng, &mut marks);
        for what in marks.into_iter().chain(std::iter::repeat_n(Mark::Pool, pools)) {
            let half = what.half();
            for _ in 0..80 {
                let (x, z) = (rng.int(66 + half, NX as i32 - 66 - half), rng.int(40 + half, NZ as i32 - 40 - half));
                if g.lots.iter().all(|l| l.off(x as f32, z as f32) > (l.half + half + 16) as f32) {
                    g.lots.push(lot(&g, what, x, z));
                    break;
                }
            }
        }
        let (stone, mouth) = (g.lots[0], g.lots[1]);
        let at = |l: &Lot| (l.x as f32, l.z as f32);
        g.paths.push([at(&stone), at(&mouth)]);
        for (x, n) in [(0.0, number), (NX as f32, number + 1)] {
            if (1..LANDS).contains(&n) {
                let near = if (stone.x as f32 - x).abs() < (mouth.x as f32 - x).abs() { at(&stone) } else { at(&mouth) };
                g.paths.push([near, (x, g.crossing(n))]);
            }
        }
        g
    }

    /// Where the way goes over the border before a land.
    fn crossing(&self, n: usize) -> f32 {
        150.0 + (hash(n as i32, 41, self.world) >> 6 & 255) as f32 * 0.7
    }

    /// Whether there is another land on that side.
    pub fn goes_on(&self, right: bool) -> bool {
        if right { self.number + 1 < LANDS } else { self.number > 0 }
    }

    /// How high a land lies in a column, if it went on for ever.
    fn height(&self, l: Land, x: f32, z: f32) -> f32 {
        let s = self.world;
        let mid = |step: f32, k: i32| hills(x, z, step, s ^ k * 7717) - 0.5;
        match l {
            Land::Peaks => {
                let slope = 34.0 + mid(230.0, 11) * 130.0 + mid(74.0, 12) * 26.0;
                // Shelves, with steep steps between them.
                let (n, f) = ((slope / 22.0).floor(), slope / 22.0 - (slope / 22.0).floor());
                let shelf = (n + ((f - 0.55) / 0.4).clamp(0.0, 1.0)) * 22.0;
                (slope + (shelf - slope) * 0.6).max(-24.0) + mid(17.0, 13) * 2.5
            }
            Land::Barrows => {
                // Old graves among the hills: low humps, some of them missing.
                let (i, k) = ((x / 86.0).floor(), (z / 86.0).floor());
                let r = hash(i as i32, k as i32, s ^ 23);
                let (cx, cz) = ((i + 0.3 + (r & 63) as f32 / 160.0) * 86.0, (k + 0.3 + (r >> 6 & 63) as f32 / 160.0) * 86.0);
                let t = (x - cx).hypot(z - cz) / (17 + (r >> 12) % 10) as f32;
                let hump = if r >> 20 & 3 == 0 { 0.0 } else { (1.0 - t * t).max(0.0) * (8 + (r >> 24) % 8) as f32 };
                4.0 + mid(250.0, 21) * 44.0 + mid(70.0, 22) * 8.0 + hump
            }
            Land::Wood => 8.0 + mid(190.0, 31) * 56.0 + mid(48.0, 32) * 14.0 + mid(14.0, 33) * 2.4,
            Land::Vale => mid(290.0, 41) * 44.0 + mid(90.0, 42) * 12.0,
            Land::Mire => -14.0 + mid(220.0, 51) * 14.0 + mid(36.0, 52) * 7.0,
            Land::Dunes => {
                // They rise slowly on one side and fall off on the other.
                let wave = |step: f32, k: i32| {
                    let t = (x + z * 0.45 + mid(120.0, k) * 60.0) / step;
                    let f = t - t.floor();
                    let up = if f < 0.68 { f / 0.68 } else { (1.0 - f) / 0.32 };
                    up * up * (3.0 - 2.0 * up) * (0.45 + 0.55 * hills(x, z, 160.0, s ^ k))
                };
                -12.0 + wave(150.0, 61) * 42.0 + wave(58.0, 62) * 7.0 + mid(400.0, 63) * 22.0
            }
            Land::Cinders => {
                let ledges = (hills(x, z, 26.0, s ^ 73) * 3.0).floor() * 3.0;
                8.0 + mid(200.0, 71) * 66.0 + mid(56.0, 72) * 24.0 + ledges
            }
        }
    }

    /// The land here and the one next to it, and how much there is of that.
    fn both(&self, x: f32) -> (Land, Land, f32) {
        let wide = NX as f32;
        let n = self.number as i32 + (x / wide).floor() as i32;
        let of = |n: i32| atlas::ALL[n.clamp(0, LANDS as i32 - 1) as usize];
        let x = x.rem_euclid(wide);
        let s = |t: f32| t * t * (3.0 - 2.0 * t) * 0.5;
        if x < MIX { (of(n), of(n - 1), s(1.0 - x / MIX)) } else if x > wide - MIX { (of(n), of(n + 1), s(1.0 - (wide - x) / MIX)) } else { (of(n), of(n), 0.0) }
    }

    /// The wild ground, as if nobody had ever built on it.
    fn wild(&self, x: f32, z: f32) -> f32 {
        let (a, b, t) = self.both(x);
        // Of the whole world, and not only this land.
        let (gx, wide) = (x + self.number as f32 * NX as f32, NX as f32 * LANDS as f32);
        let mut h = self.height(a, gx, z);
        if a != b {
            h += (self.height(b, gx, z) - h) * t;
        }
        // Up and up, at either end of the world, and rising to both sides.
        let end = |off: f32, wide: f32, tall: f32| { let k = (1.0 - off / wide).max(0.0); k * k * tall };
        h += end(gx.min(wide - gx), 84.0, 130.0);
        h += end(z.min(NZ as f32 - z).max(-22.0), 70.0, 46.0);
        LEVEL + h.min(150.0)
    }

    /// How high the ground is anywhere, also past the edges.
    pub fn at(&self, x: f32, z: f32) -> f32 {
        // Level ground counts for less and less past its ends.
        let (mut sum, mut all) = (0.0, 0.0);
        for l in &self.lots {
            let off = l.off(x, z) - l.half as f32;
            if off <= 0.0 {
                return l.y as f32;
            }
            if off < FADE {
                let t = 1.0 - off / FADE;
                let k = t * t * (3.0 - 2.0 * t);
                (sum, all) = (sum + k * l.y as f32, all + k);
            }
        }
        if all >= 1.0 { sum / all } else { sum + (1.0 - all) * self.wild(x, z) }
    }

    /// The first open cell of a column.
    pub fn top(&self, x: i32, z: i32) -> i32 {
        let (x, z) = (x.clamp(0, NX as i32 - 1), z.clamp(0, NZ as i32 - 1));
        self.tops[z as usize * NX + x as usize] as i32
    }

    /// Works out so many rows of columns.
    fn survey(&mut self, zs: std::ops::Range<usize>) {
        self.tops.resize(NX * NZ, 0);
        let (z0, z1) = (zs.start / G, zs.end.div_ceil(G) + 1);
        let wide = NX / G + 1;
        let rough: Vec<f32> = (z0..=z1).flat_map(|k| (0..=wide).map(move |i| (i, k))).map(|(i, k)| self.at((i * G) as f32, (k * G) as f32)).collect();
        for z in zs {
            let (k, fz) = (z / G - z0, (z % G) as f32 / G as f32);
            for x in 0..NX {
                let (i, fx) = (x / G, (x % G) as f32 / G as f32);
                let v = |i: usize, k: usize| rough[k * (wide + 1) + i];
                let (a, b) = (v(i, k) + (v(i + 1, k) - v(i, k)) * fx, v(i, k + 1) + (v(i + 1, k + 1) - v(i, k + 1)) * fx);
                self.tops[z * NX + x] = (a + (b - a) * fz + 0.5) as i16;
            }
        }
        // Where something stands it is level right up to the edge.
        for l in self.lots.clone() {
            for z in (l.z - l.half).max(0)..(l.z + l.half).min(NZ as i32) {
                for x in (l.x - l.half).max(0)..(l.x + l.half).min(NX as i32) {
                    if l.off(x as f32, z as f32) <= l.half as f32 {
                        self.tops[z as usize * NX + x as usize] = l.y as i16;
                    }
                }
            }
        }
    }

    /// How far something is from the nearest way.
    fn off_paths(&self, x: f32, z: f32) -> f32 {
        let bend = (hills(x, z, 40.0, self.world ^ 77) - 0.5) * 16.0;
        self.paths.iter().map(|&p| from_line(x + bend, z - bend, p)).fold(999.0, f32::min)
    }

    /// Whether a place is wild, and so far from wherever people go.
    pub fn is_wild(&self, x: f32, z: f32, clear: f32) -> bool {
        self.lots.iter().all(|l| l.off(x, z) > l.half as f32 + if matches!(l.what, Mark::Stone | Mark::Village) { clear } else { clear * 0.25 })
    }

    /// What the ground is of, `d` cells under the grass.
    fn soil(&self, (a, b, t): (Land, Land, f32), n: i32, [x, y, z]: Cell, d: i32, lies: bool) -> Mat {
        let l = if a == b || (hash(x / 3, y / 3, z / 3 ^ self.world) & 255) as f32 / 255.0 >= t { a } else { b };
        let r = hash(x / 5, y / 4, z / 5 ^ self.world << 3);
        let stone = r % 23 == 0;
        match l {
            Land::Peaks => {
                let high = ((y - 96) / 16).clamp(0, 4);
                if d < 2 + high && lies { SNOW } else if d < 6 + high { FIRN } else if r % 31 == 0 { ICE } else { ROCK }
            }
            Land::Barrows => if d < 2 { TURF } else if d < 18 + n { if r % 47 == 0 { BONE } else if stone { STONE } else { DIRT } } else { ROCK },
            Land::Wood => if d < 2 { MOSS } else if d < 28 + n { if stone { STONE } else { DIRT } } else { ROCK },
            Land::Vale => if d < 3 { TURF } else if d < 22 + n { if stone { STONE } else { DIRT } } else { ROCK },
            Land::Mire => if d < 2 { if hills(x as f32, z as f32, 27.0, self.world ^ 58) > 0.52 { MOSS } else { TURF } } else if d < 34 + n { if r % 5 == 0 { CLAY } else { DIRT } } else { ROCK },
            Land::Dunes => if d < 5 + n && lies { SAND } else if d < 34 + n { SANDROCK } else { ROCK },
            Land::Cinders => if d < 1 + n / 3 && lies { ASH } else if d < 40 { if r % 9 == 0 { OBSIDIAN } else { BASALT } } else { ROCK },
        }
    }

    /// What the ground looks like from afar, 0 to 1 each.
    pub fn tint(&self, x: f32) -> Rgb {
        let of = |l: Land| -> Rgb {
            let m = match l {
                Land::Peaks => SNOW,
                Land::Barrows | Land::Vale | Land::Mire => TURF,
                Land::Wood => MOSS,
                Land::Dunes => SAND,
                Land::Cinders => BASALT,
            };
            let (a, b) = (info(m).dark, info(m).light);
            [16, 8, 0].map(|s| ((a >> s & 255) as f32 * 0.55 + (b >> s & 255) as f32 * 0.45) / 255.0)
        };
        let (a, b, t) = self.both(x);
        let (a, b) = (of(a), of(b));
        std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
    }
}

/// How many steps it takes to work out the hills, to fill the world, and to
/// plant it.
const SURVEY: usize = 6;
const EARTH: usize = 64;
const SOW: usize = 8;
const LOTS: usize = 10;
pub(super) const STEPS: usize = 1 + SURVEY + EARTH + 1 + LOTS + SOW + 1 + ROUSE + 1 + LEARN + 1;
const ROUSE: usize = 20;

impl Making {
    /// Goes on with a land.
    pub(super) fn go_on_above(&mut self) -> Option<(Cells, Layer)> {
        let mut k = self.step;
        self.step += 1;
        let mut within = |n: usize| {
            let now = (k < n).then_some(k);
            k = if now.is_some() { usize::MAX / 2 } else { k.wrapping_sub(n) };
            now
        };
        if within(1).is_some() {
            self.ground = Some(Ground::of(self.seed));
        } else if let Some(k) = within(SURVEY) {
            self.ground.as_mut().unwrap().survey(part(k, SURVEY, NZ));
        } else if let Some(k) = within(EARTH) {
            self.earth(part(k, EARTH, NY));
            self.w.aux[part(k, EARTH, CELLS)].fill(0);
        } else if within(1).is_some() {
            self.land(|m, g| m.hollows(g));
        } else if let Some(k) = within(LOTS) {
            self.land(|m, g| {
                if let Some(l) = g.lots.get(k) {
                    m.mark(g, l);
                }
            });
        } else if let Some(k) = within(SOW) {
            self.land(|m, g| m.sow(g, k));
        } else if within(1).is_some() {
            let seed = self.seed;
            self.land(|m, g| {
                let l = g.lots[1];
                m.drum(l.x, l.z, 0, l.y + 14, PIT, AIR);
                m.dens(g, seed);
            });
        } else if let Some(k) = within(ROUSE) {
            self.w.rouse(part(k, ROUSE, NY));
        } else if within(1).is_some() {
            self.w.step();
        } else if let Some(k) = within(LEARN) {
            self.nav.learn(&self.w, k);
        } else {
            return Some(self.settlers());
        }
        None
    }

    fn land(&mut self, f: impl FnOnce(&mut Mason, &Ground)) {
        let g = self.ground.take().unwrap();
        self.build(|m, _| f(m, &g));
        self.ground = Some(g);
    }

    /// The ground, level by level.
    fn earth(&mut self, ys: std::ops::Range<usize>) {
        let g = self.ground.as_ref().unwrap();
        let whose: Vec<(Land, Land, f32)> = (0..NX).map(|x| g.both(x as f32)).collect();
        for y in ys {
            for z in 0..NZ {
                let patch: [i32; NX / 24] = std::array::from_fn(|k| (hash(k as i32, z as i32 / 24, g.world) & 7) as i32);
                let row = &mut self.w.mat[(y * NZ + z) * NX..][..NX];
                let tops = &g.tops[z * NX..][..NX];
                let (low, high) = tops.chunks_exact(16).fold((i16::MAX, 0), |(a, b), c| c.iter().fold((a, b), |(a, b), &t| (a.min(t), b.max(t))));
                if y as i16 >= high {
                    row.fill(AIR);
                    continue;
                }
                if (y as i16) < low - SOIL as i16 {
                    row.fill(if y == 0 { BEDROCK } else { ROCK });
                    // Ore, here and there.
                    let r = hash(y as i32 / 3, z as i32 / 3, g.world);
                    if r % 6 == 0 {
                        let x = (r >> 5) as usize % (NX - 8);
                        row[x..x + 5].fill(ORE);
                    }
                    continue;
                }
                let back = &g.tops[z.saturating_sub(1) * NX..][..NX];
                for x in 0..NX {
                    let top = tops[x] as i32;
                    let d = top - 1 - y as i32;
                    row[x] = if d < 0 {
                        AIR
                    } else if d > SOIL {
                        ROCK
                    } else {
                        let lies = (tops[x.saturating_sub(1)] as i32 - top).abs() <= 1 && (tops[(x + 1).min(NX - 1)] as i32 - top).abs() <= 1 && (back[x] as i32 - top).abs() <= 1;
                        g.soil(whose[x], patch[x / 24], [x as i32, y as i32, z as i32], d, lies)
                    };
                }
            }
        }
    }

    /// Who is there, and what is to be had.
    fn settlers(&mut self) -> (Cells, Layer) {
        let mut g = self.ground.take().unwrap();
        g.tops.shrink_to_fit();
        let w = std::mem::replace(&mut self.w, Cells::none());
        let mut rng = Rng(self.rng.0);
        let (stone, mouth) = (g.lots[0], g.lots[1]);
        let mut layer = Layer {
            spawn: stone.mid() + v3(0.0, 0.2, 13.0),
            exit: mouth.mid(),
            nav: std::mem::take(&mut self.nav),
            ..Layer::none()
        };
        for (e, p) in std::mem::take(&mut self.extras) {
            match e {
                Extra::Foe(k) => {
                    let k = k.unwrap_or(g.land.strays());
                    if matches!(k, Kind::Wight | Kind::Lurker) {
                        // In its mound, or its pool.
                        layer.foes.push((k, p));
                        continue;
                    }
                    let kit = k.kit();
                    // Beside whatever is in the way there.
                    let round = (0..40).map(|n| (n as f32 * 2.4, (n as f32).sqrt() * 2.6)).flat_map(|(a, d)| [0.1, 2.1, 5.1].map(|up| p + v3(a.cos() * d, up, a.sin() * d)));
                    let (lo, hi) = (v3(-kit.r, 0.1, -kit.r), v3(kit.r, kit.h, kit.r));
                    if let Some(p) = round.into_iter().find(|&q| w.free(q + lo, q + hi)) {
                        layer.foes.push((k, p));
                    }
                }
                Extra::Elite(k, e) => layer.elites.push((k, e, p)),
                Extra::Loot(l) => layer.loot.push((l, p)),
                Extra::Chest => layer.chests.push(p),
                Extra::Stall(k) => layer.stalls.push((k, p)),
                Extra::Gadget(d, to) => layer.gadgets.push((d, p, to)),
                Extra::Spring => layer.shrine = Some(p),
                Extra::Tool => layer.loot.push((Loot::Tool(rng.pick(&crate::arms::TOOLS)), p)),
            }
        }
        // The first chest anywhere holds a boon: up here they are for whoever
        // looks around, and only the hardest lands have that to give.
        mix(&mut rng, &mut layer.chests);
        // Some that came up the way down, on its far side.
        let strong = atlas::strength(0, self.seed);
        let away = (mouth.mid() - stone.mid()).flat().unit();
        for i in 0..rng.int(1, 3 + strong as i32) {
            let k = g.land.strays();
            let kit = k.kit();
            let p = mouth.mid() + away * 66.0 + v3(i as f32 * 14.0 - 14.0, 0.0, rng.between(-20.0, 20.0));
            if let Some(p) = stand(&w, &g, p, kit.r + 0.5, kit.h) {
                layer.foes.push((k, p));
            }
        }
        if stone.what == Mark::Village {
            layer.plan = Some(crate::mend::Plan::of(&w, [stone.x, stone.y, stone.z]));
        }
        layer.ground = Some(g);
        (w, layer)
    }
}

/// Room to stand at a place on the open ground, if there is any.
pub fn stand(w: &Cells, g: &Ground, p: V3, r: f32, h: f32) -> Option<V3> {
    if p.x < 12.0 || p.z < 12.0 || p.x > NX as f32 - 12.0 || p.z > NZ as f32 - 12.0 {
        return None;
    }
    let top = g.top(p.x as i32, p.z as i32);
    (top - 6..top + 14).map(|y| v3(p.x, y as f32 + 0.1, p.z)).find(|&q| w.solid(q - V3::UP * 0.6) && w.free(q + v3(-r, 0.0, -r), q + v3(r, h, r)))
}

impl Mason<'_> {
    /// The first open cell over solid ground, looking down from above it.
    pub(super) fn turf(&self, x: i32, z: i32, from: i32) -> i32 {
        let mut y = from;
        while y > 2 && !firm(self.at(x, y - 1, z)) {
            y -= 1;
        }
        y
    }

    /// Where the beasts are at home, with a mound or a pool for those who sleep
    /// in one.
    fn dens(&mut self, g: &Ground, seed: u32) {
        for (k, x, z) in dwellers(g, seed) {
            let (cx, cz) = (x as i32, z as i32);
            let y = g.top(cx, cz);
            let mut at = v3(x, y as f32, z);
            match k {
                Kind::Wight => {
                    for z in -MOUND.0..=MOUND.0 {
                        for x in -MOUND.0..=MOUND.0 {
                            for y0 in (-8..MOUND.1).filter(|&y0| in_mound(x, y0.max(0), z)) {
                                let c = [cx + x, y + y0, cz + z];
                                if y0 >= 0 || self.at(c[0], c[1], c[2]) == AIR {
                                    self.put(c[0], c[1], c[2], if in_mound(x, y0.max(0) + 1, z) { DIRT } else { TURF });
                                }
                            }
                        }
                    }
                    // And a stone at its head.
                    let foot = g.top(cx - MOUND.0 - 4, cz);
                    self.fill([cx - MOUND.0 - 6, foot - 4, cz - 4], [cx - MOUND.0 - 3, foot + 13, cz + 5], STONE);
                    self.fill([cx - MOUND.0 - 6, foot + 13, cz - 3], [cx - MOUND.0 - 3, foot + 15, cz + 4], STONE);
                }
                Kind::Lurker => {
                    let (r, deep) = POOL;
                    for z in -r..=r {
                        for x in -r..=r {
                            let d = (x * x + z * z) as f32 / (r * r) as f32;
                            if d < 1.0 {
                                self.fill([cx + x, y - 1 - (deep as f32 * (1.0 - d)) as i32, cz + z], [cx + x + 1, y - 1, cz + z + 1], QUICKSAND);
                                self.fill([cx + x, y - 1, cz + z], [cx + x + 1, y + 9, cz + z + 1], AIR);
                            }
                        }
                    }
                    at.y -= 3.0;
                }
                _ => {}
            }
            self.extras.push((Extra::Foe(Some(k)), at));
        }
    }

    /// Caves with something in them, and a winding way down into each.
    fn hollows(&mut self, g: &Ground) {
        let mut done = 0;
        for _ in 0..60 {
            if done == 3 {
                break;
            }
            let (x, z) = (self.rng.int(100, NX as i32 - 100), self.rng.int(80, NZ as i32 - 80));
            let a = self.rng.between(0.0, 6.28);
            let mouth = (x + (a.cos() * 62.0) as i32, z + (a.sin() * 62.0) as i32);
            let far = |x: i32, z: i32| g.lots.iter().all(|l| l.off(x as f32, z as f32) > l.half as f32 + 46.0) && (50..NX as i32 - 50).contains(&x) && (40..NZ as i32 - 40).contains(&z);
            if !far(x, z) || !far(mouth.0, mouth.1) {
                continue;
            }
            done += 1;
            let f = g.top(x, z) - 52;
            let floor = match g.land {
                Land::Dunes => SANDROCK,
                Land::Peaks => ICE,
                Land::Cinders => BASALT,
                _ => MOSS,
            };
            // Nothing loose over it, or it would soon be full.
            self.lump(x, f + 12, z, [36.0, 27.0, 36.0], if g.land == Land::Dunes { SANDROCK } else { ROCK }, |o| o != AIR);
            self.lump(x, f + 10, z, [30.0, 20.0, 30.0], AIR, |_| true);
            self.fill([x - 26, f - 4, z - 26], [x + 26, f, z + 26], ROCK);
            self.drum(x, z, f - 2, f, 25.0, floor);
            let (top, n) = (g.top(mouth.0, mouth.1), 9);
            let spot = |k: i32| {
                let t = k as f32 / n as f32;
                v3(x as f32 + (mouth.0 - x) as f32 * t, (f + 9) as f32 + (top + 5 - f - 9) as f32 * t.powf(1.1), z as f32 + (mouth.1 - z) as f32 * t)
            };
            for k in 3..n {
                self.beam(spot(k), spot(k + 1), 9.5, if g.land == Land::Dunes { SANDROCK } else { DIRT });
            }
            for k in 2..n {
                self.beam(spot(k), spot(k + 1), 7.6, AIR);
            }
            for k in 0..7 {
                let a = k as f32 * 0.9;
                self.mushroom(x + (a.cos() * 20.0) as i32, f, z + (a.sin() * 20.0) as i32, if k % 3 == 0 { 12 } else { 5 }, if k % 3 == 0 { 6.0 } else { 3.0 }, GLOWCAP);
            }
            let at = v3(x as f32, f as f32, z as f32);
            self.extras.push((Extra::Chest, at));
            self.extras.push((Extra::Foe(None), at + v3(10.0, 0.0, 6.0)));
            for _ in 0..3 {
                let a = self.rng.between(0.0, 6.28);
                self.lump(x + (a.cos() * 26.0) as i32, f + 8, z + (a.sin() * 26.0) as i32, [6.0, 5.0, 6.0], if done == 1 { GOLD } else { ORE }, |o| o != AIR);
            }
        }
    }

    // ------------------------------------------------------------- what grows

    /// Ways, trees and grass: a part of the land at a time.
    fn sow(&mut self, g: &Ground, k: usize) {
        let zs = part(k, SOW, NZ);
        let s = g.world;
        for z in zs.clone() {
            for x in 0..NX as i32 {
                let z = z as i32;
                let y = g.top(x, z);
                let (fx, fz) = (x as f32, z as f32);
                let ground = self.at(x, y - 1, z);
                let near = g.lots.iter().any(|l| l.off(fx, fz) < l.half as f32 - if l.what == Mark::Village { 0.0 } else { 6.0 });
                if near || !matches!(ground, TURF | MOSS | DIRT | SAND | SNOW | FIRN | ASH | BASALT | CLAY | SANDROCK) || self.at(x, y, z) != AIR {
                    continue;
                }
                let r = hash(x, z, s);
                if r & 3 == 0 || (x + z) & 1 == 0 {
                    let off = g.off_paths(fx, fz);
                    if off < 6.5 - (r >> 4 & 3) as f32 {
                        self.put(x, y - 1, z, match g.land { Land::Peaks => FIRN, Land::Dunes => SANDROCK, Land::Cinders => ROCK, _ => DIRT });
                        continue;
                    }
                }
                if self.at(x, y - 1, z) == DIRT {
                    continue;
                }
                // In tufts, and with bare places between them.
                let lush = hills(fx, fz, 26.0, s ^ 92);
                let (least, thin, most, m) = match g.land {
                    Land::Vale => (0.3, 26, 4, GRASS),
                    Land::Wood => (0.5, 34, 4, GRASS),
                    Land::Barrows => (0.5, 30, 5, REED),
                    Land::Mire => (0.4, 26, 8, REED),
                    Land::Dunes => (0.86, 40, 4, REED),
                    _ => continue,
                };
                if lush < least || (r >> 8) % thin != 0 {
                    continue;
                }
                let tall = 1 + ((r >> 16) % most) as i32;
                self.fill([x, y, z], [x + 1, y + tall, z + 1], m);
                if g.land == Land::Vale && r >> 22 & 3 == 0 || r >> 22 & 63 == 0 && g.land == Land::Wood {
                    self.put(x, y + tall, z, PETAL);
                }
            }
        }
        // And what is larger.
        let (n, room) = match g.land {
            Land::Peaks => (9, 15.0),
            Land::Barrows => (6, 20.0),
            Land::Wood => (24, 13.0),
            Land::Vale => (9, 20.0),
            Land::Mire => (10, 17.0),
            Land::Dunes => (7, 14.0),
            Land::Cinders => (9, 16.0),
        };
        for _ in 0..n {
            let (x, z) = (self.rng.int(22, NX as i32 - 22), self.rng.int(zs.start.max(20) as i32, zs.end.min(NZ - 20) as i32));
            let (fx, fz) = (x as f32, z as f32);
            if g.lots.iter().any(|l| l.off(fx, fz) < l.half as f32 + room * 0.7) || g.off_paths(fx, fz) < room * 0.6 {
                continue;
            }
            let y = g.top(x, z);
            if self.at(x, y - 1, z) == AIR || !(0..5).all(|k| self.at(x + k * 4 - 8, y + 9, z) == AIR) {
                continue;
            }
            self.grow(g.land, x, y, z);
        }
    }

    /// One thing that grows or lies in a land.
    fn grow(&mut self, l: Land, x: i32, y: i32, z: i32) {
        let roll = self.rng.int(0, 100);
        match l {
            Land::Vale => match roll {
                0..=59 => self.oak(x, y, z),
                60..=84 => self.bush(x, y, z),
                _ => self.rock_at(x, y, z, STONE),
            },
            Land::Wood => match roll {
                0..=44 => self.giant(x, y, z),
                45..=69 => self.pine(x, y, z, false),
                70..=84 => self.bush(x, y, z),
                85..=93 => self.stump(x, y, z),
                _ => self.mushroom(x, y, z, 9, 6.0, FUNGUS),
            },
            Land::Peaks => match roll {
                0..=69 => self.pine(x, y, z, true),
                _ => self.rock_at(x, y, z, ROCK),
            },
            Land::Barrows => match roll {
                0..=44 => self.bare(x, y, z),
                45..=74 => {
                    self.fill([x - 4, y - 3, z - 1], [x + 4, y + 10, z + 1], STONE);
                    self.fill([x - 3, y + 10, z - 1], [x + 3, y + 12, z + 1], STONE);
                }
                _ => self.rock_at(x, y, z, STONE),
            },
            Land::Mire => match roll {
                0..=54 => self.willow(x, y, z),
                55..=74 => self.stump(x, y, z),
                _ => self.bush(x, y, z),
            },
            Land::Dunes => match roll {
                0..=39 => self.cactus(x, y, z),
                40..=59 => self.palm(x, y, z),
                60..=79 => self.rock_at(x, y, z, SANDROCK),
                _ => self.beam(v3(x as f32, y as f32, z as f32), v3(x as f32 + 14.0, y as f32 + 5.0, z as f32 + 4.0), 1.2, BONE),
            },
            Land::Cinders => match roll {
                0..=39 => self.bare(x, y, z),
                40..=79 => self.rock_at(x, y, z, if roll % 2 == 0 { BASALT } else { OBSIDIAN }),
                _ => {
                    // A crack in the ground with a glow in it.
                    self.fill([x - 9, y - 4, z - 2], [x + 9, y, z + 2], BASALT);
                    self.fill([x - 8, y - 3, z - 1], [x + 8, y, z + 1], AIR);
                    self.fill([x - 8, y - 3, z - 1], [x + 8, y - 2, z + 1], LAVA);
                }
            },
        }
    }

    fn trunk(&mut self, x: i32, y: i32, z: i32, tall: i32, r: f32) {
        self.drum(x, z, y - 5, y + tall, r, TRUNK);
        for k in 0..3 {
            self.drum(x, z, y - 5, y + 4 - k * 2, r + 1.0 + k as f32, TRUNK);
        }
    }

    pub(super) fn oak(&mut self, x: i32, y: i32, z: i32) {
        let tall = self.rng.int(24, 34);
        self.trunk(x, y, z, tall, 2.3);
        let r = self.rng.between(10.0, 13.5);
        for (dx, dz, up, k) in [(0, 0, 3, 1.0), (7, 3, -2, 0.7), (-6, 5, 0, 0.72), (-2, -7, -3, 0.68)] {
            self.lump(x + dx, y + tall + up, z + dz, [r * k, r * k * 0.78, r * k], LEAF, |o| o == AIR);
        }
    }
    fn giant(&mut self, x: i32, y: i32, z: i32) {
        let tall = self.rng.int(52, 72);
        self.trunk(x, y, z, tall, 3.8);
        for k in 0..3 {
            let (a, up) = (self.rng.between(0.0, 6.28), self.rng.int(26, tall - 8));
            let to = v3(x as f32 + a.cos() * 13.0, (y + up + 6) as f32, z as f32 + a.sin() * 13.0);
            self.beam(v3(x as f32, (y + up) as f32, z as f32), to, 1.3, TRUNK);
            self.lump(to.x as i32, to.y as i32, to.z as i32, [8.0, 4.5, 8.0], if k == 0 { PINE } else { LEAF }, |o| o == AIR);
        }
        self.lump(x, y + tall, z, [16.0, 9.0, 16.0], PINE, |o| o == AIR);
        self.lump(x + 2, y + tall + 7, z - 2, [11.0, 7.0, 11.0], LEAF, |o| o == AIR);
    }
    pub(super) fn pine(&mut self, x: i32, y: i32, z: i32, snowy: bool) {
        let tall = self.rng.int(34, 52);
        self.trunk(x, y, z, tall - 4, 1.8);
        let n = tall / 9;
        for k in 0..n {
            let r = 11.0 * (1.0 - k as f32 / (n as f32 + 0.6));
            let y = y + 9 + k * 8;
            for d in 0..8 {
                self.drum(x, z, y + d, y + d + 1, r * (1.0 - d as f32 / 9.0), PINE);
            }
            if snowy {
                self.drum(x, z, y + 1, y + 2, r * 0.9, FIRN);
            }
        }
        self.trunk(x, y, z, tall - 6, 1.6);
    }
    pub(super) fn bare(&mut self, x: i32, y: i32, z: i32) {
        let tall = self.rng.int(24, 38);
        self.trunk(x, y, z, tall, 1.9);
        for k in 0..5 {
            let (a, up) = (k as f32 * 1.4 + self.rng.f(), tall * (4 + k) / 9);
            let from = v3(x as f32, (y + up) as f32, z as f32);
            let to = from + v3(a.cos() * 9.0, 7.0, a.sin() * 9.0);
            self.beam(from, to, 0.9, TRUNK);
            self.beam(to, to + v3(a.sin() * 4.0, 5.0, a.cos() * 4.0), 0.5, TRUNK);
        }
    }
    fn willow(&mut self, x: i32, y: i32, z: i32) {
        let tall = self.rng.int(22, 30);
        self.trunk(x, y, z, tall, 2.4);
        self.lump(x, y + tall, z, [12.0, 6.0, 12.0], LEAF, |o| o == AIR);
        for _ in 0..14 {
            let a = self.rng.between(0.0, 6.28);
            let (vx, vz) = (x + (a.cos() * 10.5) as i32, z + (a.sin() * 10.5) as i32);
            let low = y + self.rng.int(5, 14);
            self.fill([vx, low, vz], [vx + 1, y + tall, vz + 1], VINE);
        }
    }
    pub(super) fn palm(&mut self, x: i32, y: i32, z: i32) {
        let tall = self.rng.int(26, 36);
        let a = self.rng.between(0.0, 6.28);
        let (from, to) = (v3(x as f32, (y - 5) as f32, z as f32), v3(x as f32 + a.cos() * 7.0, (y + tall) as f32, z as f32 + a.sin() * 7.0));
        let bow = from.mix(to, 0.5) + v3(-a.cos() * 2.0, 0.0, -a.sin() * 2.0);
        self.beam(from, bow, 1.7, TRUNK);
        self.beam(bow, to, 1.4, TRUNK);
        for k in 0..7 {
            let a = k as f32 * 0.9;
            let mid = to + v3(a.cos() * 7.0, 2.5, a.sin() * 7.0);
            self.beam(to, mid, 1.0, LEAF);
            self.beam(mid, mid + v3(a.cos() * 5.0, -5.0, a.sin() * 5.0), 0.8, LEAF);
        }
    }
    fn stump(&mut self, x: i32, y: i32, z: i32) {
        self.trunk(x, y, z, 6, 3.6);
        self.drum(x, z, y + 5, y + 6, 2.6, BEAM);
    }
    fn bush(&mut self, x: i32, y: i32, z: i32) {
        self.lump(x, y + 2, z, [6.0, 5.0, 6.0], LEAF, |o| o == AIR);
        self.lump(x + 5, y + 1, z + 2, [4.5, 4.0, 4.5], LEAF, |o| o == AIR);
    }
    fn cactus(&mut self, x: i32, y: i32, z: i32) {
        let tall = self.rng.int(14, 24);
        self.drum(x, z, y - 4, y + tall, 2.2, LEAF);
        for s in [-1, 1] {
            let up = self.rng.int(6, tall - 4);
            self.fill([x.min(x + s * 6), y + up, z - 1], [x.max(x + s * 6) + 1, y + up + 2, z + 1], LEAF);
            self.fill([x + s * 6 - 1, y + up, z - 1], [x + s * 6 + 1, y + up + 7, z + 1], LEAF);
        }
    }
    pub(super) fn rock_at(&mut self, x: i32, y: i32, z: i32, m: Mat) {
        let r = self.rng.between(5.0, 9.0);
        self.lump(x, y + 1, z, [r, r * 0.8, r * 0.85], m, |o| o != LAVA);
        self.lump(x + 6, y, z + 3, [r * 0.6, r * 0.5, r * 0.6], m, |o| o != LAVA);
    }
}
