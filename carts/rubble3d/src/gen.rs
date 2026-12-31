//! Builds a layer: two storeys of three by two rooms in a block of rock, joined
//! into a maze, with winding stairs between the storeys, a shaft that one falls
//! in through and a pit that leads on down.
//!
//! A room should be a toy: something in it falls, burns, floods or rolls. Nothing
//! is needed to get through but one's feet, and everything can be dug through.
//!
//! The yardstick for sizes is RUBBLE, whose rooms are 16 of its players long and
//! 10 high, with doors of 3: here that is 228, 140 and 42 cells.

use crate::cells::*;
use crate::foes::{Kind, FIENDS};
use crate::maths::*;
use crate::nav::{Nav, PARTS};
use crate::stalls::StallKind;
use crate::stuff::*;

pub const ROOM: i32 = 240;
/// Rooms along x, along z, and on both storeys.
const RX: i32 = 3;
const RZ: i32 = 2;
const FLAT: usize = (RX * RZ) as usize;
const ROOMS: usize = 2 * FLAT;
/// Where the feet are on the floors of both storeys.
pub const FLOORS: [i32; 2] = [14, 162];
/// How wide the way down is, from its middle, and the winding stairs.
pub const PIT: f32 = 15.0;
const TURN: i32 = 36;
/// Half of how wide the ways through a room are, which are kept open.
const WAY: i32 = 17;
/// Where the first gallery of a room is, above its floor.
const GALLERY: i32 = 46;
/// How deep galleries are.
const DEEP: i32 = 18;
/// The last layer that has a name; the ones below are for whoever goes on.
pub const LAST: u32 = 7;

pub struct Biome {
    pub name: &'static str,
    rock: Mat,
    /// What is mixed into the rock.
    pockets: [Mat; 3],
    wall: Mat,
    floor: Mat,
    trim: Mat,
    /// Of 100, how many rooms are caves.
    caves: i32,
    pub fog: u32,
    rooms: &'static [Room],
    pub foes: &'static [Kind],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Room {
    Start,
    Exit,
    Arena,
    Stairs,
    Shrine,
    Hall,
    Store,
    Hopper,
    Pool,
    Tank,
    Scaffold,
    Weights,
    Crypt,
    Library,
    Grove,
    Crystals,
    Lava,
    Oil,
    Magazine,
    Kiosk,
    Boulders,
}
use Room::*;

/// The first is where every run begins, and the last where it ends.
pub static BIOMES: [Biome; 10] = {
    use Kind::*;
    [
        Biome {
            name: "THE KEEP", rock: ROCK, pockets: [DIRT, ORE, SAND], wall: BRICK, floor: FLAG, trim: STONE, caves: 0, fog: 0x0C0A12,
            rooms: &[Hall, Store, Hopper, Library, Kiosk, Weights, Scaffold, Pool, Store, Magazine],
            foes: &[Slime, Slime, Skeleton, Skeleton, Skeleton, Bat, Bat, Archer, Archer, Spider],
        },
        Biome {
            name: "THE CAVERNS", rock: ROCK, pockets: [DIRT, CLAY, ORE], wall: ROCK, floor: MOSS, trim: STONE, caves: 85, fog: 0x0A0E12,
            rooms: &[Grove, Crystals, Boulders, Hopper, Pool, Grove, Scaffold, Crystals, Oil],
            foes: &[Bat, Bat, Bat, Spider, Spider, Spider, Burrower, Burrower, Slime, Brute, Bomber, Golem, Shaman, Skeleton],
        },
        Biome {
            name: "THE SUNKEN HALLS", rock: ROCK, pockets: [CLAY, MOSS, SAND], wall: STONE, floor: MOSS, trim: MARBLE, caves: 25, fog: 0x08101A,
            rooms: &[Pool, Tank, Hall, Grove, Pool, Tank, Kiosk, Oil, Crypt],
            foes: &[Slime, Slime, Slime, Skeleton, Skeleton, Guard, Guard, Archer, Bat, Brute, Wraith, Shaman, Sporeling, Frost, Coil],
        },
        Biome {
            name: "THE FOUNDRY", rock: BASALT, pockets: [ORE, OBSIDIAN, IRON], wall: BASALT, floor: FLAG, trim: IRON, caves: 15, fog: 0x140A08,
            rooms: &[Lava, Weights, Magazine, Oil, Scaffold, Store, Lava, Weights, Boulders],
            foes: &[Imp, Imp, Imp, Bomber, Bomber, Bomber, Golem, Golem, Brute, Skeleton, Guard, Archer, Sentry, Shaman],
        },
        Biome {
            name: "THE OSSUARY", rock: ROCK, pockets: [BONE, CLAY, SAND], wall: BRICK, floor: MARBLE, trim: BONE, caves: 20, fog: 0x100E10,
            rooms: &[Crypt, Kiosk, Hopper, Library, Hall, Crypt, Weights, Boulders],
            foes: &[Skeleton, Skeleton, Skeleton, Wraith, Wraith, Wraith, Archer, Archer, Guard, Bat, Spider, Shaman, Husk, Golem],
        },
        Biome {
            name: "THE GLACIAL HALLS", rock: STONE, pockets: [ICE, SNOW, CRYSTAL], wall: ICE, floor: STONE, trim: MARBLE, caves: 40, fog: 0x101A26,
            rooms: &[Pool, Crystals, Hall, Weights, Kiosk, Crystals, Scaffold, Boulders, Crypt],
            foes: &[Frost, Frost, Frost, Skeleton, Skeleton, Archer, Brute, Golem, Bat, Guard, Burrower, Slime, Wraith, Shaman],
        },
        Biome {
            name: "THE FUNGAL DEEP", rock: ROCK, pockets: [FUNGUS, MOSS, DIRT], wall: MOSS, floor: MOSS, trim: BEAM, caves: 75, fog: 0x0E0C16,
            rooms: &[Grove, Grove, Pool, Hopper, Crystals, Oil, Boulders, Scaffold],
            foes: &[Sporeling, Sporeling, Sporeling, Sporeling, Slime, Slime, Spider, Spider, Burrower, Bat, Shaman, Brute, Bomber],
        },
        Biome {
            name: "THE CLOCKWORKS", rock: BASALT, pockets: [IRON, ORE, COPPER], wall: STONE, floor: FLAG, trim: COPPER, caves: 0, fog: 0x12100C,
            rooms: &[Weights, Scaffold, Tank, Store, Weights, Oil, Hall, Magazine, Kiosk],
            foes: &[Hound, Hound, Hound, Sentry, Sentry, Sentry, Coil, Coil, Golem, Golem, Guard, Bomber, Archer, Brute],
        },
        Biome {
            name: "THE BURIED CITY", rock: SANDROCK, pockets: [SAND, CLAY, GOLD], wall: SANDROCK, floor: SANDROCK, trim: MARBLE, caves: 15, fog: 0x1A140C,
            rooms: &[Hopper, Crypt, Kiosk, Hall, Hopper, Library, Boulders, Crypt, Store],
            foes: &[Scarab, Scarab, Husk, Husk, Husk, Dervish, Dervish, Dervish, Skeleton, Archer, Guard, Burrower, Wraith, Golem, Shaman],
        },
        Biome {
            name: "THE HOLLOW COURT", rock: BASALT, pockets: [OBSIDIAN, GOLD, CRYSTAL], wall: MARBLE, floor: FLAG, trim: GOLD, caves: 0, fog: 0x0E0A16,
            rooms: &[Hall, Kiosk, Weights, Lava, Library, Crypt, Tank, Magazine],
            foes: &[Guard, Guard, Imp, Golem, Brute, Archer, Archer, Bomber, Wraith, Wraith, Shaman, Husk, Hound, Coil],
        },
    ]
};

fn mix<T>(rng: &mut Rng, all: &mut [T]) {
    for k in (1..all.len()).rev() {
        all.swap(k, rng.int(0, k as i32 + 1) as usize);
    }
}

/// What a layer is made of: the keep first, the court of the king last, and all
/// that is between in another order each time.
pub fn biome(depth: u32, seed: u32) -> &'static Biome {
    if depth <= 1 {
        return &BIOMES[0];
    }
    if depth % LAST == 0 {
        return &BIOMES[9];
    }
    // All eight in a row before one comes again.
    let mut all: Vec<usize> = (1..9).collect();
    let mut rng = Rng::new(seed as u64 * 977 + (depth / 8) as u64);
    mix(&mut rng, &mut all);
    &BIOMES[all[(depth % 8) as usize]]
}

/// Who guards the way out of a layer: one of two, but for the last.
pub fn guard(depth: u32, seed: u32) -> Option<Kind> {
    let h = hash(depth as i32, 77, seed as i32) >> 5;
    let of = |v: &[Kind]| Some(v[h as usize % v.len()]);
    match depth {
        1 => of(&[Kind::Warden, Kind::Glutton]),
        3 => of(&[Kind::Queen, Kind::Worm]),
        5 => of(&[Kind::Smelter, Kind::Engine]),
        d if d % LAST == 0 => Some(Kind::King),
        d if d > LAST && d % 2 == 1 => of(&[Kind::Warden, Kind::Glutton, Kind::Queen, Kind::Worm, Kind::Smelter, Kind::Engine]),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub kind: Room,
    /// What stands in it, where the kind says only what it is for.
    theme: Room,
    pub cx: i32,
    pub cz: i32,
    pub f: i32,
    pub hx: i32,
    pub hz: i32,
    pub h: i32,
    pub cave: bool,
}

impl Place {
    pub fn mid(&self) -> V3 {
        v3(self.cx as f32, self.f as f32, self.cz as f32)
    }
    pub fn holds(&self, p: V3) -> bool {
        (p.x - self.cx as f32).abs() < self.hx as f32 && (p.z - self.cz as f32).abs() < self.hz as f32 && p.y > self.f as f32 - 12.0 && p.y < (self.f + self.h) as f32
    }
}

pub struct Layer {
    pub spawn: V3,
    pub exit: V3,
    pub rooms: Vec<Place>,
    /// Which rooms are joined, by number.
    pub ways: Vec<(usize, usize)>,
    pub chests: Vec<V3>,
    pub shrine: Option<V3>,
    pub stalls: Vec<(StallKind, V3)>,
    pub foes: Vec<(Kind, V3)>,
    pub boss: Option<(Kind, V3)>,
    /// Knows the ways already.
    pub nav: Nav,
}

/// Smooth noise in space, 0 to 1.
fn noise(p: V3, seed: i32) -> f32 {
    let c = cell(p);
    let f = p - low(c);
    let s = |t: f32| t * t * (3.0 - 2.0 * t);
    let (fx, fy, fz) = (s(f.x), s(f.y), s(f.z));
    let v = |x: i32, y: i32, z: i32| (hash(c[0] + x + seed * 57, c[1] + y, c[2] + z) & 0xFFFF) as f32 / 65535.0;
    let l = |a: f32, b: f32, k: f32| a + (b - a) * k;
    let side = |z: i32| l(l(v(0, 0, z), v(1, 0, z), fx), l(v(0, 1, z), v(1, 1, z), fx), fy);
    l(side(0), side(1), fz)
}

struct Mason<'a> {
    m: &'a mut Vec<Mat>,
    rng: Rng,
    b: &'static Biome,
    seed: i32,
    /// Where something worth having belongs.
    prizes: Vec<V3>,
    /// Where somebody could stand who shoots.
    perches: Vec<V3>,
}

impl Mason<'_> {
    fn put(&mut self, x: i32, y: i32, z: i32, m: Mat) {
        if inside([x, y, z]) {
            self.m[index([x, y, z])] = m;
        }
    }
    fn at(&self, x: i32, y: i32, z: i32) -> Mat {
        if inside([x, y, z]) { self.m[index([x, y, z])] } else { BEDROCK }
    }
    /// From one corner up to, but not with, the other.
    fn fill(&mut self, [x0, y0, z0]: Cell, [x1, y1, z1]: Cell, m: Mat) {
        let to = |v: i32, n: usize| v.clamp(0, n as i32) as usize;
        let (x0, x1) = (to(x0, NX), to(x1, NX));
        if x0 >= x1 {
            return;
        }
        for y in to(y0, NY)..to(y1, NY) {
            for z in to(z0, NZ)..to(z1, NZ) {
                let row = (y * NZ + z) * NX;
                self.m[row + x0..row + x1].fill(m);
            }
        }
    }
    /// Upright, round, around the middle of a cell.
    fn drum(&mut self, x: i32, z: i32, y0: i32, y1: i32, r: f32, m: Mat) {
        let k = r.ceil() as i32;
        for dz in -k..=k {
            for dx in -k..=k {
                if (dx * dx + dz * dz) as f32 <= r * r {
                    self.fill([x + dx, y0, z + dz], [x + dx + 1, y1, z + dz + 1], m);
                }
            }
        }
    }
    fn lump(&mut self, x: i32, y: i32, z: i32, r: [f32; 3], m: Mat, over: fn(Mat) -> bool) {
        let k = r.map(|r| r.ceil() as i32);
        for dy in -k[1]..=k[1] {
            for dz in -k[2]..=k[2] {
                for dx in -k[0]..=k[0] {
                    let d = (dx as f32 / r[0]).powi(2) + (dy as f32 / r[1]).powi(2) + (dz as f32 / r[2]).powi(2);
                    if d <= 1.0 && over(self.at(x + dx, y + dy, z + dz)) {
                        self.put(x + dx, y + dy, z + dz, m);
                    }
                }
            }
        }
    }
    fn beam(&mut self, a: V3, b: V3, r: f32, m: Mat) {
        let n = (b - a).len().ceil() as i32 + 1;
        for k in 0..=n {
            let p = a.mix(b, k as f32 / n as f32);
            let c = cell(p);
            let j = r.ceil() as i32;
            for y in -j..=j {
                for z in -j..=j {
                    for x in -j..=j {
                        let q = [c[0] + x, c[1] + y, c[2] + z];
                        if (middle(q) - p).len() <= r + 0.2 {
                            self.put(q[0], q[1], q[2], m);
                        }
                    }
                }
            }
        }
    }

    // ------------------------------------------------------- what stands about

    fn crate_at(&mut self, x: i32, y: i32, z: i32, s: i32, m: Mat) {
        self.fill([x - s / 2, y, z - s / 2], [x - s / 2 + s, y + s, z - s / 2 + s], m);
        self.fill([x - s / 2 + 2, y + 2, z - s / 2 + 2], [x - s / 2 + s - 2, y + s - 2, z - s / 2 + s - 2], AIR);
    }
    fn stack(&mut self, x: i32, y: i32, z: i32) {
        let s = self.rng.pick(&[8, 8, 10]);
        self.crate_at(x, y, z, s, CRATE);
        if self.rng.chance(0.45) {
            let (dx, dz) = (self.rng.int(-1, 2), self.rng.int(-1, 2));
            self.crate_at(x + dx, y + s, z + dz, 8, BOX);
            if self.rng.chance(0.3) {
                self.crate_at(x, y + s + 8, z, 6, CRATE);
            }
        }
    }
    fn keg(&mut self, x: i32, y: i32, z: i32) {
        self.drum(x, z, y, y + 8, 3.2, KEG);
    }
    fn barrel(&mut self, x: i32, y: i32, z: i32) {
        self.drum(x, z, y, y + 10, 4.2, BARREL);
        self.drum(x, z, y + 1, y + 9, 3.0, OIL);
    }
    fn pot(&mut self, x: i32, y: i32, z: i32) {
        self.drum(x, z, y, y + 5, 2.3, POT);
        self.drum(x, z, y + 1, y + 6, 1.1, AIR);
        self.drum(x, z, y + 5, y + 6, 1.6, POT);
    }
    fn torch(&mut self, x: i32, y: i32, z: i32, [dx, dz]: [i32; 2]) {
        // A bracket out of the wall, which is at the other side of `dx, dz`.
        for k in -2..3 {
            self.fill([x + dx * k, y, z + dz * k], [x + dx * k + 1, y + 1, z + dz * k + 1], IRON);
        }
        let (x, z) = (x + dx * 2, z + dz * 2);
        self.fill([x - 1, y + 1, z - 1], [x + 1, y + 3, z + 1], BEAM);
        self.fill([x - 1, y + 3, z - 1], [x + 1, y + 6, z + 1], TORCH);
    }

    /// Places on the floor in a loose grid, away from the ways through and from
    /// what is there already.
    fn lots(&mut self, p: &Place, step: i32, margin: i32) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        // Where there is no room for a second row, that goes by the wall.
        let (sx, sz) = (step.min(p.hx - margin).max(1), step.min(p.hz - margin).max(1));
        let (nx, nz) = ((p.hx - margin) / sx, (p.hz - margin) / sz);
        for j in -nz..=nz {
            for i in -nx..=nx {
                let (x, z) = (p.cx + i * sx + self.rng.int(-1, 2), p.cz + j * sz + self.rng.int(-1, 2));
                let r = (step / 2).min(margin);
                let open = [-r, 0, r].iter().all(|&a| [-r, 0, r].iter().all(|&c| self.at(x + a, p.f + 6, z + c) == AIR && self.at(x + a, p.f + 20, z + c) == AIR));
                if !open {
                    continue;
                }
                if p.cave {
                    // Even ground to stand on.
                    self.drum(x, z, p.f - 6, p.f, r as f32 + 1.0, self.b.floor);
                    self.drum(x, z, p.f, p.f + 5, r as f32, AIR);
                }
                out.push((x, z));
            }
        }
        for k in (1..out.len()).rev() {
            let j = self.rng.int(0, k as i32 + 1) as usize;
            out.swap(k, j);
        }
        out
    }

    // --------------------------------------------------------------- the rooms

    /// Makes the room, in `THIRDS` goes.
    fn carve(&mut self, p: &Place, go: usize) {
        let b = self.b;
        let (x0, x1, z0, z1) = (p.cx - p.hx, p.cx + p.hx, p.cz - p.hz, p.cz + p.hz);
        if p.cave {
            return self.hollow(p, go);
        }
        if go > 0 {
            return;
        }
        self.fill([x0 - 3, p.f - 3, z0 - 3], [x1 + 3, p.f + p.h + 3, z1 + 3], b.wall);
        self.fill([x0 - 3, p.f - 3, z0 - 3], [x1 + 3, p.f, z1 + 3], b.floor);
        self.fill([x0, p.f, z0], [x1, p.f + p.h, z1], AIR);
        // A skirting, a course halfway and a cornice, and ribs up the walls.
        for (y, high, deep) in [(p.f, 3, 1), (p.f + GALLERY - 6, 3, 2), (p.f + p.h - 6, 6, 3)] {
            self.fill([x0, y, z0], [x1, y + high, z0 + deep], b.trim);
            self.fill([x0, y, z1 - deep], [x1, y + high, z1], b.trim);
            self.fill([x0, y, z0], [x0 + deep, y + high, z1], b.trim);
            self.fill([x1 - deep, y, z0], [x1, y + high, z1], b.trim);
        }
        for side in [-1, 1] {
            // The first ones flank the doors.
            let mut t = 25;
            while t < p.hx.max(p.hz) - 6 {
                let at = if side > 0 { t - 3 } else { -t - 3 };
                if t < p.hx - 6 {
                    self.fill([p.cx + at, p.f, z0], [p.cx + at + 6, p.f + p.h, z0 + 3], b.trim);
                    self.fill([p.cx + at, p.f, z1 - 3], [p.cx + at + 6, p.f + p.h, z1], b.trim);
                }
                if t < p.hz - 6 {
                    self.fill([x0, p.f, p.cz + at], [x0 + 3, p.f + p.h, p.cz + at + 6], b.trim);
                    self.fill([x1 - 3, p.f, p.cz + at], [x1, p.f + p.h, p.cz + at + 6], b.trim);
                }
                t += 28;
            }
        }
    }

    /// A cave: the noise is known at every fourth cell, and in between by its
    /// neighbours, as there are millions of cells.
    fn hollow(&mut self, p: &Place, go: usize) {
        const G: i32 = 4;
        let (rx, rz) = (p.hx * 116 / 100 + 2, p.hz * 116 / 100 + 2);
        let (x0, y0, z0) = (p.cx - rx, p.f - 6, p.cz - rz);
        let (nx, ny, nz) = (2 * rx, p.h + 8, 2 * rz);
        let (gx, gy, gz) = ((nx / G + 2) as usize, (ny / G + 2) as usize, (nz / G + 2) as usize);
        let mut rough = Vec::with_capacity(gx * gy * gz);
        let ys = part(go, THIRDS, ny as usize);
        for y in 0..gy as i32 {
            for z in 0..gz as i32 {
                for x in 0..gx as i32 {
                    if (y + 1) * G < ys.start as i32 || (y - 1) * G > ys.end as i32 {
                        rough.push(0.0);
                        continue;
                    }
                    let q = v3((x0 + x * G) as f32, (y0 + y * G) as f32, (z0 + z * G) as f32);
                    rough.push(noise(q * 0.045, self.seed) * 0.65 + noise(q * 0.12, self.seed + 1) * 0.35);
                }
            }
        }
        // How far out each column is, and where its ground lies.
        let mut flat = Vec::with_capacity((nx * nz) as usize);
        for z in 0..nz {
            for x in 0..nx {
                let (a, c) = ((x - rx) as f32 / p.hx as f32, (z - rz) as f32 / p.hz as f32);
                let wide = (a * a * a * a + c * c * c * c).sqrt().sqrt();
                let ground = if wide < 1.16 { (noise(v3((x0 + x) as f32, 0.0, (z0 + z) as f32) * 0.05, self.seed + 2) - 0.6) * 7.0 * (wide * 1.5).min(1.0) } else { 0.0 };
                flat.push((wide, p.f as f32 + ground));
            }
        }
        let floor = self.b.floor;
        let mut line = vec![0.0f32; gx];
        for y in ys.start as i32..ys.end as i32 {
            let up = (y0 + y - p.f).max(0) as f32 / p.h as f32;
            let (h, fy) = ((y / G) as usize, (y % G) as f32 / G as f32);
            for z in 0..nz {
                let (d, fz) = ((z / G) as usize, (z % G) as f32 / G as f32);
                for (x, l) in line.iter_mut().enumerate() {
                    let at = |y: usize, z: usize| rough[(y * gz + z) * gx + x];
                    let (a, b) = (at(h, d) + (at(h, d + 1) - at(h, d)) * fz, at(h + 1, d) + (at(h + 1, d + 1) - at(h + 1, d)) * fz);
                    *l = a + (b - a) * fy;
                }
                if y0 + y < 1 || y0 + y >= NY as i32 || z0 + z < 1 || z0 + z >= NZ as i32 - 1 {
                    continue;
                }
                let row = index([0, y0 + y, z0 + z]);
                let row = &mut self.m[row..row + NX];
                for (x, &(wide, ground)) in flat[(z * nx) as usize..][..nx as usize].iter().enumerate() {
                    let x = x as i32;
                    let out = wide + up * up * 0.95;
                    if out >= 1.16 || x0 + x < 1 || x0 + x >= NX as i32 - 1 {
                        continue;
                    }
                    let i = (x0 + x) as usize;
                    let high = (y0 + y) as f32;
                    if high < ground {
                        if high >= ground - 3.0 && wide < 1.05 {
                            row[i] = floor;
                        }
                        continue;
                    }
                    let k = (x / G) as usize;
                    let n = line[k] + (line[k + 1] - line[k]) * ((x % G) as f32 / G as f32);
                    if out < 0.76 || out + 0.62 * n < 1.16 {
                        row[i] = AIR;
                    }
                }
            }
        }
    }

    fn light_up(&mut self, p: &Place) {
        let some = |rng: &mut Rng, least: i32, r: i32| rng.int(least, r.max(least + 1)) * if rng.chance(0.5) { 1 } else { -1 };
        if p.cave {
            // Light of its own, on the ground and from above.
            for k in 0..16 {
                // Off the ways through, as they would stop up a door.
                let (x, z) = (p.cx + some(&mut self.rng, WAY + 6, p.hx - 10), p.cz + some(&mut self.rng, WAY + 6, p.hz - 10));
                let Some(y) = (p.f - 6..p.f + 14).find(|&y| self.at(x, y, z) == AIR && self.at(x, y - 1, z) != AIR) else { continue };
                if k % 3 == 0 {
                    let high = self.rng.int(12, 20);
                    self.mushroom(x, y, z, high, 7.5, GLOWCAP);
                } else {
                    self.mushroom(x, y, z, 5, 3.0, GLOWCAP);
                }
            }
            for _ in 0..9 {
                let (x, z) = (p.cx + self.rng.int(-p.hx + 24, p.hx - 24), p.cz + self.rng.int(-p.hz + 24, p.hz - 24));
                let Some(top) = (p.f + 40..p.f + p.h + 3).find(|&y| self.at(x, y, z) != AIR) else { continue };
                let low = (top - self.rng.int(14, 46)).max(p.f + 50);
                self.fill([x, low, z], [x + 1, top + 2, z + 1], VINE);
                self.lump(x, low, z, [4.0, 3.0, 4.0], GLOWCAP, |o| o == AIR || o == VINE);
            }
            return;
        }
        // Between the ribs, low and high by turns.
        for (ts, up) in [([39i32, 95], 24), ([67, 1000], GALLERY + 24)] {
            for t in ts.into_iter().flat_map(|t| [t, -t]) {
                let y = p.f + up;
                if t.abs() < p.hx - 5 {
                    if self.rng.chance(0.85) { self.torch(p.cx + t, y, p.cz - p.hz + 2, [0, 1]) }
                    if self.rng.chance(0.85) { self.torch(p.cx + t, y, p.cz + p.hz - 3, [0, -1]) }
                }
                if t.abs() < p.hz - 5 {
                    if self.rng.chance(0.85) { self.torch(p.cx - p.hx + 2, y, p.cz + t, [1, 0]) }
                    if self.rng.chance(0.85) { self.torch(p.cx + p.hx - 3, y, p.cz + t, [-1, 0]) }
                }
            }
        }
        // Lamps on chains, which come down on whoever is below if one cuts them.
        for (x, z) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
            if self.rng.chance(0.75) {
                let y = p.f + self.rng.int(68, 88).min(p.h - 18);
                self.chandelier(p.cx + x * p.hx * 9 / 20, y, p.cz + z * p.hz * 9 / 20, p.f + p.h + 2);
            }
        }
    }

    fn chandelier(&mut self, x: i32, y: i32, z: i32, top: i32) {
        self.fill([x - 11, y, z - 1], [x + 11, y + 2, z + 1], IRON);
        self.fill([x - 1, y, z - 11], [x + 1, y + 2, z + 11], IRON);
        for (a, c) in [(-11, -1), (9, -1), (-1, -11), (-1, 9)] {
            self.fill([x + a, y + 2, z + c], [x + a + 2, y + 6, z + c + 2], TORCH);
        }
        self.fill([x - 1, y, z - 1], [x + 1, top, z + 1], CHAIN);
    }

    fn brazier(&mut self, x: i32, y: i32, z: i32) {
        self.fill([x - 3, y, z - 3], [x + 3, y + 2, z + 3], self.b.trim);
        self.fill([x - 1, y, z - 1], [x + 1, y + 11, z + 1], IRON);
        self.fill([x - 3, y + 11, z - 3], [x + 3, y + 13, z + 3], IRON);
        self.fill([x - 2, y + 13, z - 2], [x + 2, y + 16, z + 2], TORCH);
    }

    fn mushroom(&mut self, x: i32, y: i32, z: i32, high: i32, wide: f32, m: Mat) {
        let stem = if wide > 11.0 { 3.3 } else if wide > 5.0 { 1.6 } else { 1.0 };
        self.lump(x, y + high, z, [wide, wide * 0.5, wide], m, |o| o == AIR);
        self.lump(x, y + high - 2, z, [wide * 0.75, wide * 0.4, wide * 0.75], AIR, |o| o == FUNGUS || o == GLOWCAP);
        self.drum(x, z, y - 3, y + high, stem, BONE);
    }

    /// A pool in the floor with ways across it.
    fn basin(&mut self, p: &Place, rim: i32, m: Mat, lining: Mat, deep: i32) {
        let (a, c) = (p.hx - rim, p.hz - rim);
        self.fill([p.cx - a - 2, p.f - deep - 2, p.cz - c - 2], [p.cx + a + 2, p.f, p.cz + c + 2], lining);
        self.fill([p.cx - a, p.f - deep, p.cz - c], [p.cx + a, p.f + 6, p.cz + c], AIR);
        self.fill([p.cx - a, p.f - deep, p.cz - c], [p.cx + a, p.f - 2, p.cz + c], m);
    }

    /// A box by a wall: from where to where along it from its middle, how far from
    /// it, and how high. The walls are -z, +x, +z and -x.
    fn slab(&mut self, p: &Place, side: usize, t: [i32; 2], d: [i32; 2], y: [i32; 2], m: Mat) {
        let (t, x0, x1, z0, z1) = ([t[0].min(t[1]), t[0].max(t[1])], p.cx - p.hx, p.cx + p.hx, p.cz - p.hz, p.cz + p.hz);
        let t = if side % 2 == 0 { [p.cx + t[0], p.cx + t[1]] } else { [p.cz + t[0], p.cz + t[1]] };
        let (a, c) = match side {
            0 => ([t[0], z0 + d[0]], [t[1], z0 + d[1]]),
            1 => ([x1 - d[1], t[0]], [x1 - d[0], t[1]]),
            2 => ([t[0], z1 - d[1]], [t[1], z1 - d[0]]),
            _ => ([x0 + d[0], t[0]], [x0 + d[1], t[1]]),
        };
        self.fill([a[0], y[0], a[1]], [c[0], y[1], c[1]], m);
    }

    /// A gallery along one wall, its floor at `y`.
    fn deck(&mut self, p: &Place, side: usize, y: i32, low: i32) {
        let (b, long) = (self.b, if side % 2 == 0 { p.hx } else { p.hz });
        let m = if b.wall == BRICK { BRICK } else { STONE };
        self.slab(p, side, [-long, long], [0, DEEP], [y - 4, y - 1], m);
        self.slab(p, side, [-long, long], [0, DEEP], [y - 1, y], b.floor);
        self.slab(p, side, [-long, long], [DEEP - 1, DEEP], [y, y + 3], b.trim);
        // What holds it up, off the ways through.
        for t in [-81, -53, -25, 25, 53, 81] {
            self.slab(p, side, [t - 2, t + 3], [DEEP - 6, DEEP - 1], [low, y - 4], b.trim);
            for k in 0..4 {
                self.slab(p, side, [t - 3 - k, t + 4 + k], [DEEP - 7 - k, DEEP], [y - 8 + k, y - 7 + k], b.trim);
            }
        }
        for t in [-67, -39, 39, 67] {
            let (x, z) = match side {
                0 => (p.cx + t, p.cz - p.hz + 8),
                1 => (p.cx + p.hx - 8, p.cz + t),
                2 => (p.cx + t, p.cz + p.hz - 8),
                _ => (p.cx - p.hx + 8, p.cz + t),
            };
            self.perches.push(v3(x as f32, y as f32, z as f32));
        }
    }

    /// Steps along the edge of a gallery, up to it, away from the middle of the
    /// wall. `under` says how thick they are.
    fn flight(&mut self, p: &Place, side: usize, way: i32, y: [i32; 2], under: i32) {
        let n = (y[1] - y[0] + 2) / 3;
        for k in 0..n {
            let top = (y[0] + (k + 1) * 3).min(y[1]);
            let t = [way * (26 + k * 4), way * (30 + k * 4)];
            self.slab(p, side, t, [DEEP, DEEP + 13], [(top - under).max(y[0]), top], if self.b.wall == BRICK { STONE } else { self.b.trim });
        }
        // No parapet where one steps off.
        self.slab(p, side, [way * (26 + n * 4 - 14), way * (26 + n * 4)], [DEEP - 1, DEEP], [y[1], y[1] + 3], AIR);
        self.slab(p, side, [way * 24, way * 40], [DEEP - 1, DEEP], [y[0], y[0] + 3], AIR);
    }

    /// Galleries along the walls, with steps up to them, and now and then a
    /// second one above and a bridge across.
    fn galleries(&mut self, p: &Place) {
        let first = self.rng.int(0, 4) as usize;
        let n = self.rng.int(2, 5) as usize;
        let way = if self.rng.chance(0.5) { 1 } else { -1 };
        let y = p.f + GALLERY;
        for k in 0..n {
            self.deck(p, (first + k) % 4, y, p.f);
        }
        // Round the corners without a step.
        for k in 0..n {
            let side = (first + k) % 4;
            let long = if side % 2 == 0 { p.hx } else { p.hz };
            for e in [-1, 1] {
                self.slab(p, side, [e * (long - DEEP), e * long], [DEEP - 1, DEEP], [y, y + 3], AIR);
            }
        }
        self.flight(p, first, way, [p.f, y], 99);
        if self.b.wall != MARBLE && self.rng.chance(0.6) || n == 2 {
            let up = p.f + GALLERY * 2;
            if p.h > GALLERY * 2 + 20 {
                self.deck(p, first, up, y);
                self.flight(p, first, -way, [y, up], 8);
                self.prize(p, first, way * 60, up);
            }
        }
        self.prize(p, (first + n - 1) % 4, 0, y);
        if n == 4 {
            // Planks from one side to the other, on chains.
            let (side, across) = ((first + 1) % 4, if first % 2 == 0 { p.hx } else { p.hz });
            let t = 50 * if self.rng.chance(0.5) { 1 } else { -1 };
            self.slab(p, side, [t - 6, t + 6], [DEEP, across * 2 - DEEP], [y - 2, y], WOOD);
            self.slab(p, side, [t - 6, t + 6], [DEEP - 1, DEEP], [y, y + 3], AIR);
            self.slab(p, side, [t - 6, t + 6], [across * 2 - DEEP, across * 2 - DEEP + 1], [y, y + 3], AIR);
            for d in [across - 38, across + 38] {
                self.slab(p, side, [t - 8, t + 8], [d - 1, d + 2], [y - 4, y - 2], BEAM);
                for t in [t - 8, t + 7] {
                    self.slab(p, side, [t, t + 1], [d, d + 1], [y - 4, p.f + p.h + 2], CHAIN);
                }
            }
        }
    }

    fn prize(&mut self, p: &Place, side: usize, t: i32, y: i32) {
        let (x, z) = match side {
            0 => (p.cx + t, p.cz - p.hz + 9),
            1 => (p.cx + p.hx - 9, p.cz + t),
            2 => (p.cx + t, p.cz + p.hz - 9),
            _ => (p.cx - p.hx + 9, p.cz + t),
        };
        self.prizes.push(v3(x as f32, y as f32, z as f32));
    }

    /// Four parts of a room with the ways through between them, by which it is
    /// furnished. `gap` is what the middle takes up.
    fn plots(&self, p: &Place, gap: i32) -> [Place; 4] {
        let (hx, hz) = ((p.hx - gap) / 2, (p.hz - gap) / 2);
        [(-1, -1), (1, -1), (1, 1), (-1, 1)].map(|(x, z)| Place { cx: p.cx + x * (gap + hx), cz: p.cz + z * (gap + hz), hx, hz, ..*p })
    }

    fn furnish(&mut self, p: &Place) {
        let (cx, cz, f, h) = (p.cx, p.cz, p.f, p.h);
        let b = self.b;
        if p.kind == Arena {
            for k in 0..12 {
                let a = k as f32 * 0.5236 + 0.26;
                let (x, z) = (cx + (a.cos() * 82.0) as i32, cz + (a.sin() * 82.0) as i32);
                self.fill([x - 7, f, z - 7], [x + 7, f + 4, z + 7], b.trim);
                self.fill([x - 5, f, z - 5], [x + 5, f + h, z + 5], STONE);
                self.fill([x - 7, f + h - 9, z - 7], [x + 7, f + h, z + 7], b.trim);
                if k % 3 != 0 {
                    self.fill([x - 1, f + 30, z - 8], [x + 1, f + 32, z + 8], IRON);
                    self.fill([x - 1, f + 32, z - 8], [x + 1, f + 37, z - 6], TORCH);
                    self.fill([x - 1, f + 32, z + 6], [x + 1, f + 37, z + 8], TORCH);
                }
            }
            return;
        }
        let gap = match p.kind {
            Stairs => TURN + 6,
            Start | Exit => 30,
            _ => WAY,
        };
        let plots = self.plots(p, gap);
        let whole = p.kind == p.theme;
        if whole && matches!(p.kind, Pool | Lava) {
            self.lake(p, &plots);
        } else if p.cave {
            self.rocks(p, &plots);
        }
        if !p.cave {
            self.galleries(p);
        }
        if whole && matches!(p.kind, Pool | Lava) {
            return;
        }
        if p.theme == Hall {
            self.columns(p);
        }
        if !p.cave {
            // Fires around the middle, which is far from the walls.
            let d = if p.kind == Stairs { 33 } else { 25 };
            for (x, z) in [(-d, -d), (d, -d), (d, d), (-d, d)] {
                self.brazier(cx + x, f, cz + z);
            }
        }
        let turn = self.rng.int(0, 4) as usize;
        for k in 0..4 {
            let q = &plots[(k + turn) % 4];
            // Mostly of one kind, and a corner of something else.
            let kind = if k == 3 { self.rng.pick(b.rooms) } else { p.theme };
            if p.kind == Shrine && (k + turn) % 4 == 2 {
                self.spring(q);
            } else {
                self.plot(q, kind);
            }
        }
        if p.kind == Start {
            // Lined, or what is loose in the rock would pour in.
            self.drum(cx, cz, f + h, NY as i32 - 1, 17.5, self.b.rock);
            self.drum(cx, cz, f + h - 1, NY as i32 - 1, 14.0, AIR);
        }
    }

    /// Rocks from floor to ceiling, and terraces one can jump up.
    fn rocks(&mut self, p: &Place, plots: &[Place; 4]) {
        let rock = self.b.rock;
        let first = self.rng.int(0, 4) as usize;
        for k in 0..self.rng.int(2, 4) as usize {
            let q = &plots[(first + k) % 4];
            let (x, z) = (q.cx + self.rng.int(-6, 7), q.cz + self.rng.int(-6, 7));
            if k < 2 {
                let mut r = q.hx.min(q.hz) as f32 - 3.0;
                let mut y = p.f - 6;
                let mut top = p.f;
                for _ in 0..self.rng.int(2, 5) {
                    top += self.rng.int(8, 12);
                    for dz in -r as i32..=r as i32 {
                        for dx in -r as i32..=r as i32 {
                            let ragged = noise(v3((x + dx) as f32, top as f32, (z + dz) as f32) * 0.12, self.seed + 5) * 9.0;
                            if ((dx * dx + dz * dz) as f32).sqrt() < r - ragged {
                                self.fill([x + dx, y, z + dz], [x + dx + 1, top - 2, z + dz + 1], rock);
                                self.fill([x + dx, top - 2, z + dz], [x + dx + 1, top, z + dz + 1], self.b.floor);
                            }
                        }
                    }
                    y = top - 2;
                    r -= 8.0;
                    if r < 14.0 {
                        break;
                    }
                }
                self.prizes.push(v3(x as f32, top as f32, z as f32));
                self.perches.push(v3(x as f32 + 5.0, top as f32, z as f32));
            } else {
                // One that holds up the ceiling.
                for y in p.f - 6..p.f + p.h + 3 {
                    let t = (y - p.f) as f32 / p.h as f32;
                    let r = 9.0 + 34.0 * (t - 0.5).abs().powi(2) * 2.0;
                    for dz in -30..=30i32 {
                        for dx in -30..=30i32 {
                            let d = ((dx * dx + dz * dz) as f32).sqrt();
                            if d < r + 5.0 && d < r + 8.0 * (noise(v3((x + dx) as f32, y as f32, (z + dz) as f32) * 0.1, self.seed + 6) - 0.4) {
                                self.put(x + dx, y, z + dz, rock);
                            }
                        }
                    }
                }
            }
        }
    }

    /// Water or lava from wall to wall but for a rim, with islands in it.
    fn lake(&mut self, p: &Place, plots: &[Place; 4]) {
        let (cx, cz, f, b) = (p.cx, p.cz, p.f, self.b);
        let (rim, water) = (38, p.kind == Pool);
        let (m, lining, deep) = if water { (WATER, if b.wall == ROCK { ROCK } else { STONE }, 9) } else { (LAVA, BASALT, 7) };
        self.basin(p, rim, m, lining, deep);
        let (a, c) = (p.hx - rim + 4, p.hz - rim + 4);
        let (thick, way) = if water { (1, WOOD) } else { (3, STONE) };
        self.fill([cx - a, f - thick, cz - 9], [cx + a, f, cz + 9], way);
        self.fill([cx - 9, f - thick, cz - c], [cx + 9, f, cz + c], way);
        let stilt = if water { BEAM } else { STONE };
        for t in [-51, -27, -9, 6, 24, 48] {
            for e in [-9, 6] {
                self.fill([cx + t, f - deep, cz + e], [cx + t + 3, f - thick, cz + e + 3], stilt);
                self.fill([cx + e, f - deep, cz + t], [cx + e + 3, f - thick, cz + t + 3], stilt);
            }
        }
        for (k, q) in plots.iter().enumerate() {
            let (x, z) = (cx + (q.cx - cx).signum() * 36, cz + (q.cz - cz).signum() * 36);
            self.drum(x, z, f - deep - 1, f - 1, 14.0, lining);
            self.drum(x, z, f - 1, f, 14.0, b.floor);
            match k % 4 {
                0 => {
                    self.stack(x - 4, f, z - 3);
                    self.keg(x + 7, f, z + 3);
                }
                1 => self.prizes.push(v3(x as f32, f as f32, z as f32)),
                2 => {
                    self.fill([x - 5, f, z - 5], [x + 5, f + 4, z + 5], b.trim);
                    self.fill([x - 4, f, z - 4], [x + 4, f + p.h + 2, z + 4], b.trim);
                }
                _ => {
                    for (a, c) in [(-6, 0), (3, 6), (4, -5)] {
                        self.pot(x + a, f, z + c);
                    }
                }
            }
        }
        if p.cave {
            // Even ground around it.
            for side in 0..4 {
                let long = if side % 2 == 0 { p.hx } else { p.hz };
                self.slab(p, side, [30 - long, long - 30], [14, rim - 2], [f - 6, f], b.floor);
                self.slab(p, side, [30 - long, long - 30], [18, rim - 2], [f, f + 20], AIR);
            }
        }
    }

    fn columns(&mut self, p: &Place) {
        let (cx, cz, f, h, b) = (p.cx, p.cz, p.f, p.h, self.b);
        let far = p.hz - 50;
        for x in [-50, 50] {
            for z in [-far, far] {
                self.fill([cx + x - 8, f, cz + z - 8], [cx + x + 8, f + 4, cz + z + 8], b.trim);
                self.fill([cx + x - 6, f, cz + z - 6], [cx + x + 6, f + h, cz + z + 6], b.trim);
                self.fill([cx + x - 9, f + h - 8, cz + z - 9], [cx + x + 9, f + h, cz + z + 9], b.trim);
                // A banner on each side that looks at the way through.
                let to = if x < 0 { x + 6 } else { x - 7 };
                self.fill([cx + to, f + 34, cz + z - 5], [cx + to + 1, f + 84, cz + z + 5], CLOTH);
            }
        }
        if p.kind == Hall {
            self.fill([cx - 9, f - 1, cz - p.hz + 4], [cx + 9, f, cz + p.hz - 4], CLOTH);
        }
    }

    fn spring(&mut self, q: &Place) {
        let (x, z, f) = (q.cx, q.cz, q.f);
        self.drum(x, z, f - 4, f, 20.0, MARBLE);
        self.drum(x, z, f, f + 40, 19.0, AIR);
        self.drum(x, z, f, f + 3, 17.0, MARBLE);
        self.drum(x, z, f + 3, f + 6, 14.0, MARBLE);
        self.drum(x, z, f + 2, f + 6, 12.0, AIR);
        self.drum(x, z, f + 2, f + 5, 12.0, WATER);
        self.drum(x, z, f, f + 22, 3.2, MARBLE);
        self.lump(x, f + 26, z, [6.0, 7.0, 6.0], CRYSTAL, |o| o == AIR || o == MARBLE);
    }

    /// What stands in one part of a room.
    fn plot(&mut self, p: &Place, kind: Room) {
        let (cx, cz, f, h) = (p.cx, p.cz, p.f, p.h);
        let b = self.b;
        match kind {
            Hall => {
                for (k, (x, z)) in self.lots(p, 17, 8).into_iter().take(5).enumerate() {
                    if k == 0 {
                        // Somebody of note.
                        self.fill([x - 6, f, z - 6], [x + 6, f + 9, z + 6], b.trim);
                        self.fill([x - 3, f + 9, z - 2], [x + 3, f + 26, z + 2], MARBLE);
                        self.fill([x - 5, f + 17, z - 2], [x + 5, f + 25, z + 2], MARBLE);
                        self.lump(x, f + 29, z, [3.2, 3.6, 3.2], MARBLE, |o| o == AIR);
                    } else {
                        self.pot(x, f, z);
                    }
                }
            }
            Store => {
                let n = self.rng.int(7, 12) as usize;
                for (k, (x, z)) in self.lots(p, 15, 8).into_iter().take(n).enumerate() {
                    match k {
                        0 => self.keg(x, f, z),
                        1 => self.barrel(x, f, z),
                        2 => self.pot(x, f, z),
                        3 | 4 => {
                            // A large one, with others on it.
                            self.crate_at(x, f, z, 14, CRATE);
                            self.stack(x, f + 14, z);
                        }
                        _ => self.stack(x, f, z),
                    }
                }
            }
            Magazine => {
                for (k, (x, z)) in self.lots(p, 19, 9).into_iter().take(6).enumerate() {
                    if k > 3 {
                        self.stack(x, f, z);
                        continue;
                    }
                    self.keg(x - 4, f, z);
                    if k < 3 {
                        self.keg(x + 4, f, z);
                        self.keg(x, f + 8, z);
                    }
                }
            }
            Hopper => {
                for (k, (x, z)) in self.lots(p, 30, 15).into_iter().take(2).enumerate() {
                    let (r, up, deep) = if k == 0 { (13, f + 34, 20) } else { (8, f + 19, 13) };
                    for (a, c) in [(-r, -r), (r - 3, -r), (-r, r - 3), (r - 3, r - 3)] {
                        self.fill([x + a, f - 1, z + c], [x + a + 3, up, z + c + 3], BEAM);
                    }
                    if k == 0 {
                        self.fill([x - r, up - 14, z - r], [x + r, up - 12, z - r + 2], BEAM);
                        self.fill([x - r, up - 14, z + r - 2], [x + r, up - 12, z + r], BEAM);
                    }
                    self.fill([x - r, up, z - r], [x + r, up + deep, z + r], WOOD);
                    self.fill([x - r + 1, up + 1, z - r + 1], [x + r - 1, up + deep, z + r - 1], AIR);
                    let m = self.rng.pick(&[SAND, SAND, GRAVEL, WATER]);
                    self.fill([x - r + 1, up + 1, z - r + 1], [x + r - 1, up + deep - 1, z + r - 1], m);
                }
            }
            Pool | Lava => {
                let water = kind == Pool;
                let q = Place { hx: p.hx.min(p.hz), hz: p.hx.min(p.hz), ..*p };
                let r = q.hx - 13;
                if r > 8 && self.at(cx - r, f + 3, cz - r) == AIR && self.at(cx + r, f + 3, cz + r) == AIR && self.at(cx + r, f + 3, cz - r) == AIR && self.at(cx - r, f + 3, cz + r) == AIR {
                    self.basin(&q, 13, if water { WATER } else { LAVA }, if water { STONE } else { BASALT }, 7);
                }
            }
            Tank => {
                for (k, (x, z)) in self.lots(p, 32, 15).into_iter().take(2).enumerate() {
                    let (r, up, deep) = if k == 0 { (14, f + 26, 24) } else { (9, f + 17, 16) };
                    for (a, c) in [(-r, -r), (r - 4, -r), (-r, r - 4), (r - 4, r - 4)] {
                        self.fill([x + a, f - 1, z + c], [x + a + 4, up, z + c + 4], b.trim);
                    }
                    self.fill([x - r, up, z - r], [x + r, up + 2, z + r], b.trim);
                    self.fill([x - r, up + 2, z - r], [x + r, up + deep, z + r], GLASS);
                    self.fill([x - r + 1, up + 2, z - r + 1], [x + r - 1, up + deep, z + r - 1], WATER);
                    self.fill([x - r + 1, up + deep - 1, z - r + 1], [x + r - 1, up + deep, z + r - 1], AIR);
                }
            }
            Scaffold => {
                // Decks on posts, and steps up along them.
                let (d1, d2) = (f + 14, f + 28);
                let (x0, z0) = (cx - 25, cz - 9);
                let (x1, z1) = (cx + 8, cz + 14);
                for y in [f + 1, f + 20] {
                    if (-26..=26).step_by(4).any(|x| (-10..=14).step_by(4).any(|z| self.at(cx + x, y, cz + z) != AIR)) {
                        return self.plot(p, Store);
                    }
                }
                if p.cave {
                    self.fill([x0 - 2, f - 5, z0 - 2], [cx + 30, f, z1 + 2], b.floor);
                }
                for x in [x0, (x0 + x1) / 2, x1 - 2] {
                    for z in [z0, z1 - 2] {
                        self.fill([x, f - 1, z], [x + 2, d1, z + 2], BEAM);
                        if x < x1 - 2 {
                            self.fill([x, d1, z], [x + 2, d2, z + 2], BEAM);
                        }
                    }
                }
                self.fill([x0, d1, z0], [x1, d1 + 1, z1], WOOD);
                self.fill([x0, d2, z0], [(x0 + x1) / 2 + 2, d2 + 1, z1], WOOD);
                for k in 0..5 {
                    self.fill([x1 + k * 4, f, z0], [x1 + k * 4 + 4, d1 - 2 - k * 3, z0 + 11], if k % 2 == 0 { WOOD } else { BEAM });
                }
                for k in 0..4 {
                    let x = (x0 + x1) / 2 + 2 + k * 4;
                    self.fill([x, d1 + 1, z1 - 10], [x + 4, d2 - 2 - k * 3, z1], if k % 2 == 0 { WOOD } else { BEAM });
                }
                self.prizes.push(v3(x0 as f32 + 8.0, d2 as f32 + 1.0, (z0 + z1) as f32 * 0.5));
                self.perches.push(v3(x0 as f32 + 8.0, d1 as f32 + 1.0, (z0 + z1) as f32 * 0.5));
                for (x, z) in self.lots(p, 15, 8).into_iter().take(3) {
                    self.stack(x, f, z);
                }
            }
            Weights => {
                for (x, z) in self.lots(p, 28, 13).into_iter().take(3) {
                    let y = f + self.rng.int(19, 40);
                    let s = self.rng.int(5, 10);
                    let m = self.rng.pick(&[IRON, STONE]);
                    self.fill([x - s, y, z - s], [x + s, y + s * 2 - 2, z + s], m);
                    self.fill([x - 1, y + s * 2 - 2, z - 1], [x + 1, f + h + 3, z + 1], CHAIN);
                }
            }
            Crypt => {
                let lots = self.lots(p, 21, 10);
                for (k, &(x, z)) in lots.iter().enumerate().take(8) {
                    match k {
                        0..=3 => {
                            self.fill([x - 5, f, z - 8], [x + 5, f + 7, z + 8], STONE);
                            self.fill([x - 4, f + 1, z - 7], [x + 4, f + 7, z + 7], AIR);
                            self.fill([x - 2, f + 1, z - 6], [x + 2, f + 3, z + 5], BONE);
                            self.fill([x - 6, f + 7, z - 9], [x + 6, f + 9, z + 9], MARBLE);
                        }
                        4 => {
                            self.drum(x, z, f - 1, f + h + 2, 4.4, BONE);
                            self.lump(x, f, z, [9.0, 6.0, 9.0], BONE, |o| o == AIR);
                        }
                        5 => self.lump(x, f, z, [9.0, 5.0, 8.0], BONE, |o| o == AIR),
                        _ => self.pot(x, f, z),
                    }
                }
            }
            Library => {
                // They stand on their own and close enough to knock each other over.
                let (long, tall) = (p.hz.min(28), 7);
                let mut x = cx - p.hx + 12;
                while x < cx + p.hx - 12 {
                    let z = cz - long / 2;
                    let open = (-1..=5).step_by(3).all(|a| (-1..=long).step_by(3).all(|c| self.at(x + a, f + 4, z + c) == AIR && self.at(x + a, f + 34, z + c) == AIR));
                    if open {
                        self.fill([x, f, z], [x + 5, f + 2 + tall * 5, z + long], SHELF);
                        for k in 0..tall {
                            let y = f + 2 + k * 5;
                            self.fill([x + 1, y, z + 1], [x + 5, y + 4, z + long - 1], AIR);
                            for t in z + 1..z + long - 1 {
                                if self.rng.chance(0.8) {
                                    let high = self.rng.int(2, 5);
                                    self.fill([x + 1, y, t], [x + 4, y + high, t + 1], SHELF);
                                }
                            }
                        }
                    }
                    x += 15;
                }
            }
            Grove => {
                for (k, (x, z)) in self.lots(p, 19, 10).into_iter().take(9).enumerate() {
                    let y = f;
                    let m = if self.rng.chance(0.3) { GLOWCAP } else { FUNGUS };
                    match k {
                        // As high as a tree.
                        0 | 1 => {
                            let (high, wide) = (self.rng.int(46, 80), self.rng.between(15.0, 23.0));
                            self.mushroom(x, y, z, high, wide, m);
                        }
                        2..=5 => {
                            let (high, wide) = (self.rng.int(20, 34), self.rng.between(7.0, 11.0));
                            self.mushroom(x, y, z, high, wide, m);
                        }
                        _ => self.lump(x, y, z, [9.0, 6.0, 9.0], MOSS, |o| o == AIR),
                    }
                }
                for _ in 0..22 {
                    let (x, z) = (cx + self.rng.int(-p.hx, p.hx), cz + self.rng.int(-p.hz, p.hz));
                    let long = self.rng.int(12, 60);
                    let Some(top) = (f + 40..f + h + 3).find(|&y| self.at(x, y, z) != AIR) else { continue };
                    self.fill([x, (top - long).max(f + 24), z], [x + 1, top, z + 1], VINE);
                }
            }
            Crystals => {
                for (k, (x, z)) in self.lots(p, 19, 9).into_iter().take(8).enumerate() {
                    let up = k % 3 != 2;
                    let y = if up { f - 2 } else { (f + 30..f + h + 4).find(|&y| self.at(x, y, z) != AIR).unwrap_or(f + h) + 1 };
                    for _ in 0..self.rng.int(2, 5) {
                        let lean = self.rng.ball() * 0.7;
                        let long = self.rng.between(14.0, 38.0);
                        let d = v3(lean.x, if up { 1.0 } else { -1.0 }, lean.z).unit() * long;
                        let a = v3(x as f32, y as f32, z as f32);
                        self.beam(a, a + d, long * 0.075, CRYSTAL);
                    }
                }
            }
            Oil => {
                for (k, (x, z)) in self.lots(p, 22, 11).into_iter().take(6).enumerate() {
                    match k {
                        0 => {
                            self.drum(x, z, f - 5, f, 11.0, b.trim);
                            self.drum(x, z, f - 4, f, 10.0, OIL);
                            self.drum(x, z, f - 1, f, 10.0, AIR);
                        }
                        1..=4 => self.barrel(x, f, z),
                        _ => {
                            self.fill([x - 1, f - 2, z - 1], [x + 1, f + 12, z + 1], IRON);
                            self.fill([x - 1, f + 12, z - 1], [x + 1, f + 16, z + 1], TORCH);
                        }
                    }
                }
            }
            Kiosk => {
                let r = 15;
                let open = (-r..=r).step_by(5).all(|a| (-r..=r).step_by(5).all(|c| [4, 26, 38].iter().all(|&y| self.at(cx + a, f + y, cz + c) == AIR)));
                if !open {
                    return self.plot(p, Hall);
                }
                self.fill([cx - r - 1, f - 4, cz - r - 1], [cx + r + 1, f, cz + r + 1], b.floor);
                self.fill([cx - r - 1, f, cz - r - 1], [cx + r + 1, f + 3, cz + r + 1], b.trim);
                for (a, c) in [(-r, -r), (r - 4, -r), (-r, r - 4), (r - 4, r - 4)] {
                    self.fill([cx + a, f, cz + c], [cx + a + 4, f + 27, cz + c + 4], b.trim);
                }
                self.fill([cx - r - 1, f + 27, cz - r - 1], [cx + r + 1, f + 30, cz + r + 1], STONE);
                for k in 0..5 {
                    self.fill([cx - r + k * 3, f + 30 + k * 2, cz - r + k * 3], [cx + r - k * 3, f + 32 + k * 2, cz + r - k * 3], b.trim);
                }
                self.prizes.push(v3(cx as f32, f as f32 + 3.0, cz as f32));
                for (x, z) in self.lots(p, 16, 8).into_iter().take(4) {
                    self.pot(x, f, z);
                }
            }
            Boulders => {
                for (x, z) in self.lots(p, 32, 16).into_iter().take(1) {
                    let r = self.rng.int(9, 13);
                    for (a, c) in [(-7, -7), (5, -7), (-7, 5), (5, 5)] {
                        self.fill([x + a, f - 3, z + c], [x + a + 3, f + 18, z + c + 3], BEAM);
                    }
                    self.fill([x - 9, f + 18, z - 9], [x + 10, f + 20, z + 10], WOOD);
                    let r = r as f32 + 0.3;
                    self.lump(x, f + 20 + r as i32, z, [r, r, r], BOULDER, |o| o == AIR);
                }
                for (x, z) in self.lots(p, 17, 9).into_iter().take(3) {
                    self.lump(x, f, z, [7.0, 6.0, 7.0], b.rock, |o| o == AIR);
                }
            }
            Start | Exit | Arena | Stairs | Shrine => {}
        }
    }

    /// Winding stairs around a post, from one storey to the other.
    fn stairs(&mut self, cx: i32, cz: i32) {
        let (y0, y1) = (FLOORS[0], FLOORS[1]);
        let r = TURN as f32 + 0.6;
        self.drum(cx, cz, y1 - 3, y1, r + 3.0, self.b.trim);
        self.drum(cx, cz, y0, y1 + 14, r, AIR);
        for z in -TURN..=TURN {
            for x in -TURN..=TURN {
                let d = ((x * x + z * z) as f32).sqrt();
                if d > r {
                    continue;
                }
                if d < 5.0 {
                    self.fill([cx + x, y0, cz + z], [cx + x + 1, y1 - 1, cz + z + 1], self.b.trim);
                    continue;
                }
                let turn = ((z as f32).atan2(x as f32) / std::f32::consts::TAU).rem_euclid(1.0);
                for k in 0..4 {
                    let top = k * 48 + (turn * 16.0) as i32 * 3 + 1;
                    if top <= y1 - y0 {
                        let top = y0 + top;
                        let edge = d > r - 1.5 && turn * 16.0 % 1.0 < 0.5;
                        self.fill([cx + x, (top - 5).max(y0), cz + z], [cx + x + 1, top, cz + z + 1], if edge { self.b.trim } else { STONE });
                    }
                }
            }
        }
    }

    /// A passage from the middle of one room to that of the next.
    fn passage(&mut self, a: &Place, b: &Place, shut: bool) {
        let along_x = (a.cx - b.cx).abs() > (a.cz - b.cz).abs();
        let (from, to) = if along_x { (a.cx.min(b.cx), a.cx.max(b.cx)) } else { (a.cz.min(b.cz), a.cz.max(b.cz)) };
        let mid = if along_x { a.cz } else { a.cx };
        let gap = (from + to) / 2;
        let f = a.f;
        for t in from..to {
            for s in -18..18 {
                let far = (s * 2 + 1i32).abs();
                let arch = if far > 28 { 0 } else { 42 - far * far / 60 };
                for y in -1..46 {
                    let (x, z) = if along_x { (t, mid + s) } else { (mid + s, t) };
                    let m = self.at(x, f + y, z);
                    if m == AIR || m == BEDROCK {
                        continue;
                    }
                    if (0..arch).contains(&y) {
                        let near = (t - gap).abs() < 3;
                        self.put(x, f + y, z, if shut && near { if (s + 40) % 8 == 0 || y % 20 == 10 { BEAM } else { WOOD } } else { AIR });
                    } else if y == -1 {
                        self.put(x, f - 1, z, self.b.floor);
                    } else if (t - gap).abs() % 12 < 3 && m == self.b.rock || (t - gap).abs() < 15 && far <= 33 && y < arch.max(38) + 3 && m == self.b.wall {
                        self.put(x, f + y, z, self.b.trim);
                    }
                }
            }
        }
    }
}

/// A place for something with this radius and height on the floor of a room.
pub fn spot(w: &Cells, rng: &mut Rng, p: &Place, r: f32, h: f32) -> Option<V3> {
    for _ in 0..40 {
        let x = p.cx as f32 + rng.between(-1.0, 1.0) * (p.hx as f32 - r - 3.0);
        let z = p.cz as f32 + rng.between(-1.0, 1.0) * (p.hz as f32 - r - 3.0);
        for y in p.f - 3..p.f + 4 {
            let y = y as f32;
            if w.free(v3(x - r, y, z - r), v3(x + r, y + h, z + r)) {
                if w.solid(v3(x, y - 0.5, z)) && !is(w.get(cell(v3(x, y + 0.5, z))), F_LIQUID) {
                    return Some(v3(x, y, z));
                }
                break;
            }
        }
    }
    None
}

/// A layer in the making. It takes a while, so it goes by steps, each of which
/// fits in a tick.
pub struct Making {
    pub depth: u32,
    pub seed: u32,
    rng: Rng,
    w: Cells,
    patch: Vec<Mat>,
    s: i32,
    r: u32,
    plan: Plan,
    /// Of whoever builds.
    hands: Rng,
    prizes: Vec<V3>,
    perches: Vec<V3>,
    nav: Nav,
    step: usize,
}

#[derive(Default)]
struct Plan {
    rooms: Vec<Place>,
    exit: usize,
    start: usize,
    shrine: usize,
    ways: Vec<(usize, usize)>,
    extra: Vec<(usize, usize)>,
    stairs: Vec<usize>,
}

/// How many steps it takes to fill the world with rock, to carve and to furnish
/// the rooms, to look for what is loose, to wake it and let it run, and to learn
/// the ways.
const FILL: usize = 6;
const THIRDS: usize = 3;
const HOLD: usize = 12;
const WAKE: usize = 10;
const POUR: usize = 15;
const LEARN: usize = PARTS;
const STEPS: usize = 1 + FILL + ROOMS * THIRDS + 1 + HOLD + ROOMS + 1 + WAKE + POUR + LEARN + 1;

fn part(k: usize, n: usize, of: usize) -> std::ops::Range<usize> {
    k * of / n..(k + 1) * of / n
}

impl Making {
    /// `old` is a world that nobody needs any more: the new one goes there.
    pub fn new(depth: u32, seed: u32, old: Cells) -> Making {
        let mut rng = Rng::new(seed as u64 * 131 + depth as u64);
        let w = Cells::over(rng.next(), old);
        let s = (rng.next() & 0xFFF) as i32;
        Making { depth, seed, hands: Rng::new(rng.next() as u64), rng, w, patch: Vec::new(), s, r: 0, plan: Plan::default(), prizes: Vec::new(), perches: Vec::new(), nav: Nav::default(), step: 0 }
    }

    /// How far it is, 0 to 1.
    pub fn done(&self) -> f32 {
        self.step as f32 / STEPS as f32
    }

    /// Takes the world back, if this layer isn't wanted after all.
    pub fn stop(self) -> Cells {
        self.w
    }

    /// Goes on. Gives the layer once it is there.
    pub fn go_on(&mut self) -> Option<(Cells, Layer)> {
        let mut k = self.step;
        self.step += 1;
        let mut within = |n: usize| {
            let now = (k < n).then_some(k);
            k = k.wrapping_sub(n);
            if now.is_some() {
                k = usize::MAX / 2;
            }
            now
        };
        if within(1).is_some() {
            self.rock();
            self.plan = plan(self.depth, self.seed, &mut self.rng);
        } else if let Some(k) = within(FILL) {
            self.fill(part(k, FILL, NY));
            // What the world before this one left there.
            let part = part(k, FILL, CELLS);
            self.w.aux[part].fill(0);
        } else if let Some(k) = within(ROOMS * THIRDS) {
            let s = self.s;
            self.build(|m, p| {
                m.seed = s + (k / THIRDS) as i32 * 3 + 20;
                m.carve(&p.rooms[k / THIRDS], k % THIRDS);
            });
        } else if within(1).is_some() {
            self.build(|m, p| {
                for (k, &(x, y)) in p.ways.iter().chain(&p.extra).enumerate() {
                    if p.rooms[x].f == p.rooms[y].f {
                        m.passage(&p.rooms[x], &p.rooms[y], k >= p.ways.len() && k % 3 == 0);
                    }
                }
            });
        } else if let Some(k) = within(HOLD) {
            self.hold(part(k, HOLD, NY));
        } else if let Some(k) = within(ROOMS) {
            self.build(|m, p| {
                m.light_up(&p.rooms[k]);
                m.furnish(&p.rooms[k]);
            });
        } else if within(1).is_some() {
            self.finish();
        } else if let Some(k) = within(WAKE) {
            self.w.rouse(part(k, WAKE, NY));
        } else if within(POUR).is_some() {
            for _ in 0..2 {
                self.w.step();
            }
        } else if let Some(k) = within(LEARN) {
            self.nav.learn(&self.w, k);
        } else {
            return Some(self.people());
        }
        None
    }

    fn build(&mut self, f: impl FnOnce(&mut Mason, &Plan)) {
        let mut m = Mason {
            m: &mut self.w.mat, rng: Rng(self.hands.0), b: biome(self.depth, self.seed), seed: self.s,
            prizes: std::mem::take(&mut self.prizes), perches: std::mem::take(&mut self.perches),
        };
        f(&mut m, &self.plan);
        (self.hands, self.prizes, self.perches) = (m.rng, m.prizes, m.perches);
    }

    /// The rock, with ragged patches of other things in it.
    fn rock(&mut self) {
        let (b, s) = (biome(self.depth, self.seed), self.s);
        let mut patch = vec![b.rock; 64 * 32 * 64];
        for (i, m) in patch.iter_mut().enumerate() {
            let p = v3((i % 64) as f32, (i / 4096) as f32, (i / 64 % 64) as f32);
            for (k, &o) in b.pockets.iter().enumerate() {
                if noise(p * [0.17, 0.23, 0.3][k], s + 10 + k as i32) > [0.7, 0.8, 0.86][k] {
                    *m = o;
                }
            }
        }
        self.patch = patch;
        self.r = self.rng.next() | 1;
    }

    /// Row by row: rock, and over it what is in that row of patches. They go on
    /// as in a mirror where they end.
    fn fill(&mut self, ys: std::ops::Range<usize>) {
        let (mut r, patch, rock) = (self.r, &self.patch, biome(self.depth, self.seed).rock);
        let mirror = |v: usize, n: usize| if v / n % 2 == 0 { v % n } else { n - 1 - v % n };
        for y in ys {
            for z in 0..NZ {
                let row = &mut self.w.mat[(y * NZ + z) * NX..][..NX];
                r = r.wrapping_mul(0x915F_77F5).wrapping_add(0x3C6E_F35F);
                row.fill(rock);
                let (py, pz) = (mirror((y + (r >> 28 & 3) as usize) / 4, 32), mirror((z + (r >> 25 & 3) as usize) / 4, 64));
                let patch = &patch[(py * 64 + pz) * 64..][..64];
                for x in 0..NX / 4 {
                    let m = patch[mirror(x, 64)];
                    if m != rock {
                        r = r.wrapping_mul(0x915F_77F5).wrapping_add(0x3C6E_F35F);
                        let from = x * 4 + (r >> 28 & 3) as usize;
                        row[from..(from + 4).min(NX)].fill(m);
                    }
                }
            }
        }
        self.r = r;
    }

    /// What would trickle out of the walls and ceilings and stop up the ways is
    /// rock where it shows. Dig behind that and it still does.
    fn hold(&mut self, ys: std::ops::Range<usize>) {
        let b = biome(self.depth, self.seed);
        let mut loose = [false; 256];
        for &m in &b.pockets {
            loose[m as usize] = is(m, F_POWDER | F_LIQUID);
        }
        if !loose.contains(&true) {
            return;
        }
        let m = &mut self.w.mat;
        for y in ys.start.max(1)..ys.end {
            for z in 1..NZ - 1 {
                let row = (y * NZ + z) * NX;
                let these: Vec<usize> = m[row + 1..row + NX - 1].iter().enumerate().filter(|m| loose[*m.1 as usize]).map(|m| row + 1 + m.0).collect();
                for i in these {
                    if m[i - NX * NZ] == AIR || m[i - 1] == AIR || m[i + 1] == AIR || m[i - NX] == AIR || m[i + NX] == AIR {
                        m[i] = b.rock;
                    }
                }
            }
        }
    }

    /// Stairs, the way on, and the edge of the world.
    fn finish(&mut self) {
        self.build(|m, p| {
            for &i in &p.stairs {
                m.stairs(p.rooms[i].cx, p.rooms[i].cz);
            }
            let (pit, trim) = (p.rooms[p.exit], m.b.trim);
            let sealed = pit.kind == Arena;
            let n = [NX as i32, NY as i32, NZ as i32];
            if sealed {
                m.fill([0, 1, 0], [n[0], 5, n[2]], BEDROCK);
            }
            m.drum(pit.cx, pit.cz, pit.f - 6, pit.f + 1, PIT + 4.5, trim);
            m.drum(pit.cx, pit.cz, 0, pit.f + 2, PIT, AIR);
            if sealed {
                m.drum(pit.cx, pit.cz, pit.f - 4, pit.f, PIT, SEAL);
            }
            m.fill([0, n[1] - 1, 0], n, BEDROCK);
            m.fill([0, 1, 0], [1, n[1], n[2]], BEDROCK);
            m.fill([n[0] - 1, 1, 0], n, BEDROCK);
            m.fill([0, 1, 0], [n[0], n[1], 1], BEDROCK);
            m.fill([0, 1, n[2] - 1], n, BEDROCK);
        });
    }

    /// Who is there, and what is to be had.
    fn people(&mut self) -> (Cells, Layer) {
        let (depth, b) = (self.depth, biome(self.depth, self.seed));
        let w = std::mem::replace(&mut self.w, Cells::none());
        let mut prizes = std::mem::take(&mut self.prizes);
        let mut perches = std::mem::take(&mut self.perches);
        let Plan { rooms, exit, start, shrine, ways, extra, .. } = std::mem::take(&mut self.plan);
        let mut rng = Rng(self.rng.0);
        let pit = rooms[exit];
        // The third part of its room, as `furnish` counts them.
        let s = rooms[shrine];
        let mut layer = Layer {
            spawn: v3(rooms[start].cx as f32, (FLOORS[1] + 110) as f32, rooms[start].cz as f32),
            exit: v3(pit.cx as f32, pit.f as f32, pit.cz as f32),
            ways: ways.iter().chain(&extra).copied().collect(),
            chests: Vec::new(),
            shrine: Some(v3((s.cx + WAY + (s.hx - WAY) / 2) as f32, s.f as f32, (s.cz + WAY + (s.hz - WAY) / 2) as f32)),
            stalls: Vec::new(),
            foes: Vec::new(),
            boss: guard(depth, self.seed).map(|k| (k, pit.mid() + v3(0.0, 0.5, if k == Kind::Engine { -84.0 } else { -46.0 }))),
            nav: std::mem::take(&mut self.nav),
            rooms,
        };
        let rooms = &layer.rooms;
        mix(&mut rng, &mut prizes);
        for p in prizes {
            if layer.chests.len() < 4 && w.free(p + v3(-4.0, 0.1, -3.0), p + v3(4.0, 6.0, 3.0)) && w.solid(p - V3::UP * 0.5) {
                layer.chests.push(p);
            }
        }
        // Everywhere but where one comes in, and where whoever guards the way is.
        let mut order: Vec<usize> = (0..ROOMS).filter(|&i| i != start && rooms[i].kind != Arena).collect();
        mix(&mut rng, &mut order);
        for &i in &order {
            if layer.chests.len() < 5 {
                layer.chests.extend(spot(&w, &mut rng, &rooms[i], 5.0, 9.0));
            }
        }
        // An armory and a pedlar on each layer, and one or two of the others.
        let mut wants = vec![StallKind::Armory, StallKind::Shop];
        wants.push(if (depth + self.s as u32) % 2 == 0 { StallKind::Altar } else { StallKind::Cache });
        mix(&mut rng, &mut order);
        let mut left = wants.into_iter().peekable();
        for &i in order.iter().chain(&order).filter(|&&i| !matches!(rooms[i].kind, Stairs | Shrine)) {
            let Some(&k) = left.peek() else { break };
            if let Some(p) = spot(&w, &mut rng, &rooms[i], 9.0, 18.0) {
                layer.stalls.push((k, v3(p.x, p.y.floor(), p.z)));
                left.next();
            }
        }
        let many = (12 + depth * 5 / 2).min(30) as usize;
        // Some of those who shoot stand where they see all of the room.
        mix(&mut rng, &mut perches);
        for p in perches {
            let up: Vec<Kind> = b.foes.iter().copied().filter(|k| matches!(k, Kind::Archer | Kind::Imp | Kind::Bomber)).collect();
            if layer.foes.len() < many / 7 && !up.is_empty() && !rooms[start].holds(p) {
                let k = rng.pick(&up);
                let kit = k.kit();
                let r = kit.r + 0.5;
                if w.free(p + v3(-r, 0.1, -r), p + v3(r, kit.h, r)) && w.solid(p - V3::UP * 0.5) {
                    layer.foes.push((k, p + V3::UP * 0.1));
                }
            }
        }
        let mut next = 0;
        let mut tries = 0;
        while layer.foes.len() < many && tries < 200 {
            tries += 1;
            let i = order[next % order.len()];
            next += 1;
            if rooms[i].kind == Shrine {
                continue;
            }
            for _ in 0..rng.int(2, 5) {
                // Further down than the king lives other things have moved in.
                let k = if depth > LAST && rng.chance(0.3) { rng.pick(&FIENDS) } else { rng.pick(b.foes) };
                let kit = k.kit();
                let Some(p) = spot(&w, &mut rng, &rooms[i], kit.r + 0.5, kit.h) else { continue };
                layer.foes.push((k, p));
                if k == Kind::Scarab {
                    // Never one alone.
                    for a in 0..5 {
                        let a = a as f32 * 1.26;
                        layer.foes.push((k, p + v3(a.cos(), 0.0, a.sin()) * 8.0));
                    }
                }
            }
        }
        (w, layer)
    }
}

/// All at once, for tests.
pub fn build(depth: u32, seed: u32) -> (Cells, Layer) {
    let mut m = Making::new(depth, seed, Cells::none());
    loop {
        if let Some(l) = m.go_on() {
            return l;
        }
    }
}

/// Which rooms there are, and which lead to which.
fn plan(depth: u32, seed: u32, rng: &mut Rng) -> Plan {
    let b = biome(depth, seed);
    let boss = guard(depth, seed).is_some();
    let at = |x: i32, z: i32, l: i32| (l * RX * RZ + z * RX + x) as usize;
    let mut rooms: Vec<Place> = (0..ROOMS as i32).map(|i| {
        let (x, z, l) = (i % RX, i / RX % RZ, i / (RX * RZ));
        let cave = rng.int(0, 100) < b.caves;
        let kind = rng.pick(b.rooms);
        let least = if cave { 104 } else { 94 };
        // The ones below leave room for what the ones above have in their floors.
        let most = if l == 0 { 131 } else { 141 };
        Place {
            kind, theme: kind, cx: x * ROOM + ROOM / 2, cz: z * ROOM + ROOM / 2, f: FLOORS[l as usize],
            hx: rng.int(least, 115), hz: rng.int(least, 115), h: rng.int(most - 26, most), cave,
        }
    }).collect();
    let exit = at(rng.int(0, RX), rng.int(0, RZ), 0);
    // One falls in as far away as there is a room.
    let start = (FLAT..ROOMS).max_by_key(|&i| {
        let (a, b) = (&rooms[i], &rooms[exit]);
        (a.cx - b.cx).abs() + (a.cz - b.cz).abs() + rng.int(0, ROOM / 2)
    }).unwrap_or(FLAT);
    // Joined up from room to room, until all are.
    let mut part: Vec<usize> = (0..ROOMS).collect();
    fn root(part: &[usize], mut i: usize) -> usize {
        while part[i] != i {
            i = part[i];
        }
        i
    }
    let mut ways: Vec<(usize, usize)> = Vec::new();
    let mut all: Vec<(usize, usize)> = Vec::new();
    for l in 0..2 {
        for z in 0..RZ {
            for x in 0..RX {
                if x < RX - 1 { all.push((at(x, z, l), at(x + 1, z, l))) }
                if z < RZ - 1 { all.push((at(x, z, l), at(x, z + 1, l))) }
            }
        }
    }
    for k in (1..all.len()).rev() {
        all.swap(k, rng.int(0, k as i32 + 1) as usize);
    }
    let mut extra: Vec<(usize, usize)> = Vec::new();
    for (a, b) in all {
        let (ra, rb) = (root(&part, a), root(&part, b));
        if ra != rb {
            part[ra] = rb;
            ways.push((a, b));
        } else if rng.chance(0.5) {
            extra.push((a, b));
        }
    }
    // Two stairs between the storeys, not next to each other if that can be.
    let below: Vec<usize> = (0..FLAT).filter(|&i| i != exit && i + FLAT != start).collect();
    let first = rng.pick(&below);
    let off = |i: usize| (rooms[first].cx - rooms[i].cx).abs() + (rooms[first].cz - rooms[i].cz).abs();
    let second = below.iter().copied().filter(|&i| i != first).max_by_key(|&i| off(i).min(ROOM * 2) + rng.int(0, 9)).unwrap_or(first);
    let stairs = vec![first, second];
    for &i in &stairs {
        ways.push((i, i + FLAT));
        for i in [i, i + FLAT] {
            rooms[i].kind = Stairs;
            rooms[i].cave = false;
        }
    }
    rooms[start].kind = Start;
    rooms[start].cave = false;
    rooms[exit].kind = Exit;
    if boss {
        rooms[exit] = Place { kind: Arena, theme: Arena, hx: 114, hz: 114, h: 128, cave: false, ..rooms[exit] };
    }
    let free: Vec<usize> = (0..ROOMS).filter(|&i| !matches!(rooms[i].kind, Stairs | Start | Exit | Arena)).collect();
    let shrine = rng.pick(&free);
    rooms[shrine].kind = Shrine;
    // No two in a row alike.
    for k in 1..ROOMS {
        for _ in 0..4 {
            if rooms[k].theme == rooms[k - 1].theme && rooms[k].kind != Arena {
                let was = rooms[k].theme;
                rooms[k].theme = rng.pick(b.rooms);
                if rooms[k].kind == was {
                    rooms[k].kind = rooms[k].theme;
                }
            }
        }
    }
    Plan { rooms, exit, start, shrine, ways, extra, stairs }
}
