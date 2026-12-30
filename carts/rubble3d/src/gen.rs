//! Builds a layer: two storeys of four by four rooms in a block of rock, joined
//! into a maze, with winding stairs between the storeys, a shaft that one falls
//! in through and a pit that leads on down.
//!
//! A room should be a toy: something in it falls, burns, floods or rolls. Nothing
//! is needed to get through but one's feet, and everything can be dug through.

use crate::cells::*;
use crate::foes::Kind;
use crate::maths::*;
use crate::stuff::*;

pub const ROOM: i32 = 64;
/// Where the feet are on the floors of both storeys.
pub const FLOORS: [i32; 2] = [14, 70];
/// The last layer that has a name; the ones below are for whoever goes on.
pub const LAST: u32 = 6;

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

pub static BIOMES: [Biome; 6] = [
    Biome {
        name: "THE KEEP", rock: ROCK, pockets: [DIRT, ORE, SAND], wall: BRICK, floor: FLAG, trim: STONE, caves: 0, fog: 0x0C0A12,
        rooms: &[Hall, Store, Hopper, Library, Kiosk, Weights, Scaffold, Pool, Store, Magazine],
        foes: &[Kind::Slime, Kind::Skeleton, Kind::Skeleton, Kind::Bat, Kind::Archer],
    },
    Biome {
        name: "THE CAVERNS", rock: ROCK, pockets: [DIRT, CLAY, ORE], wall: ROCK, floor: MOSS, trim: STONE, caves: 85, fog: 0x0A0E12,
        rooms: &[Grove, Crystals, Boulders, Hopper, Pool, Grove, Scaffold, Crystals, Oil],
        foes: &[Kind::Slime, Kind::Bat, Kind::Bat, Kind::Brute, Kind::Bomber, Kind::Archer],
    },
    Biome {
        name: "THE SUNKEN HALLS", rock: ROCK, pockets: [CLAY, MOSS, SAND], wall: STONE, floor: MOSS, trim: MARBLE, caves: 25, fog: 0x08101A,
        rooms: &[Pool, Tank, Hall, Grove, Pool, Tank, Kiosk, Oil, Crypt],
        foes: &[Kind::Slime, Kind::Skeleton, Kind::Guard, Kind::Archer, Kind::Bat, Kind::Bomber],
    },
    Biome {
        name: "THE FOUNDRY", rock: BASALT, pockets: [ORE, OBSIDIAN, IRON], wall: BASALT, floor: FLAG, trim: IRON, caves: 15, fog: 0x140A08,
        rooms: &[Lava, Weights, Magazine, Oil, Scaffold, Store, Lava, Weights, Boulders],
        foes: &[Kind::Imp, Kind::Imp, Kind::Guard, Kind::Bomber, Kind::Golem, Kind::Brute],
    },
    Biome {
        name: "THE OSSUARY", rock: ROCK, pockets: [BONE, CLAY, SAND], wall: BRICK, floor: MARBLE, trim: BONE, caves: 20, fog: 0x100E10,
        rooms: &[Crypt, Kiosk, Hopper, Library, Hall, Crypt, Weights, Boulders],
        foes: &[Kind::Skeleton, Kind::Skeleton, Kind::Archer, Kind::Guard, Kind::Golem, Kind::Bat],
    },
    Biome {
        name: "THE HOLLOW COURT", rock: BASALT, pockets: [OBSIDIAN, GOLD, CRYSTAL], wall: MARBLE, floor: FLAG, trim: GOLD, caves: 0, fog: 0x0E0A16,
        rooms: &[Hall, Kiosk, Weights, Lava, Library, Crypt, Tank, Magazine],
        foes: &[Kind::Guard, Kind::Imp, Kind::Golem, Kind::Brute, Kind::Archer, Kind::Bomber],
    },
];

pub fn biome(depth: u32) -> &'static Biome {
    &BIOMES[(depth - 1) as usize % 6]
}
/// Who guards the way out of a layer.
pub fn guard(depth: u32) -> Option<Kind> {
    (depth % 2 == 0).then(|| [Kind::King, Kind::Warden, Kind::Smelter][(depth / 2 % 3) as usize])
}

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub kind: Room,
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
    pub foes: Vec<(Kind, V3)>,
    pub boss: Option<(Kind, V3)>,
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
        for y in y0..y1 {
            for z in z0..z1 {
                for x in x0..x1 {
                    self.put(x, y, z, m);
                }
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

    /// Places on the floor in a loose grid, away from the ways through.
    fn lots(&mut self, p: &Place, step: i32, margin: i32) -> Vec<(i32, i32)> {
        let mut out = Vec::new();
        // Where the room is too small for a second row, that goes by the wall.
        let (sx, sz) = (step.min(p.hx - margin), step.min(p.hz - margin));
        let (nx, nz) = ((p.hx - margin) / sx, (p.hz - margin) / sz);
        for j in -nz..=nz {
            for i in -nx..=nx {
                let (x, z) = (i * sx + self.rng.int(-1, 2), j * sz + self.rng.int(-1, 2));
                if x.abs().min(z.abs()) > margin + 2 {
                    out.push((p.cx + x, p.cz + z));
                }
            }
        }
        for k in (1..out.len()).rev() {
            let j = self.rng.int(0, k as i32 + 1) as usize;
            out.swap(k, j);
        }
        out
    }

    // --------------------------------------------------------------- the rooms

    fn carve(&mut self, p: &Place) {
        let b = self.b;
        let (x0, x1, z0, z1) = (p.cx - p.hx, p.cx + p.hx, p.cz - p.hz, p.cz + p.hz);
        if p.cave {
            for z in z0 - 3..z1 + 3 {
                for x in x0 - 3..x1 + 3 {
                    let (a, c) = ((x - p.cx) as f32 / p.hx as f32, (z - p.cz) as f32 / p.hz as f32);
                    let wide = (a.powi(4) + c.powi(4)).sqrt().sqrt();
                    if wide > 1.33 {
                        continue;
                    }
                    let ground = p.f as f32 + (noise(v3(x as f32, 0.0, z as f32) * 0.11, self.seed + 2) - 0.6) * 5.0 * (wide * 1.5).min(1.0);
                    for y in p.f - 4..p.f + p.h + 2 {
                        let q = v3(x as f32, y as f32, z as f32);
                        let up = (y - p.f) as f32 / p.h as f32;
                        let out = wide + (up * up) * 0.75;
                        if q.y < ground {
                            if q.y >= ground - 2.0 && wide < 1.1 {
                                self.put(x, y, z, b.floor);
                            }
                        } else if out < 0.82 || out < 1.32 && out + 0.5 * (noise(q * 0.09, self.seed) * 0.65 + noise(q * 0.21, self.seed + 1) * 0.35) < 1.32 {
                            self.put(x, y, z, AIR);
                        }
                    }
                }
            }
            return;
        }
        self.fill([x0 - 2, p.f - 2, z0 - 2], [x1 + 2, p.f + p.h + 2, z1 + 2], b.wall);
        self.fill([x0 - 2, p.f - 2, z0 - 2], [x1 + 2, p.f, z1 + 2], b.floor);
        self.fill([x0, p.f, z0], [x1, p.f + p.h, z1], AIR);
        // A skirting and a cornice, and ribs up the walls.
        for (y, m) in [(p.f, b.trim), (p.f + p.h - 2, b.trim)] {
            self.fill([x0, y, z0], [x1, y + 2, z0 + 1], m);
            self.fill([x0, y, z1 - 1], [x1, y + 2, z1], m);
            self.fill([x0, y, z0], [x0 + 1, y + 2, z1], m);
            self.fill([x1 - 1, y, z0], [x1, y + 2, z1], m);
        }
        let mut t = -p.hx + 11;
        while t < p.hx - 6 {
            for z in [z0, z1 - 2] {
                self.fill([p.cx + t, p.f, z], [p.cx + t + 4, p.f + p.h, z + 2], b.trim);
            }
            t += 20;
        }
        let mut t = -p.hz + 11;
        while t < p.hz - 6 {
            for x in [x0, x1 - 2] {
                self.fill([x, p.f, p.cz + t], [x + 2, p.f + p.h, p.cz + t + 4], b.trim);
            }
            t += 20;
        }
    }

    fn light_up(&mut self, p: &Place) {
        if p.cave {
            // Light of its own.
            for _ in 0..6 {
                // Off the ways through, as they would stop up a door.
                let mut off = |r: i32| self.rng.int(11, r - 6) * if self.rng.chance(0.5) { 1 } else { -1 };
                let (x, z) = (p.cx + off(p.hx), p.cz + off(p.hz));
                let Some(y) = (p.f - 4..p.f + 8).find(|&y| self.at(x, y, z) == AIR && self.at(x, y - 1, z) != AIR) else { continue };
                self.mushroom(x, y, z, 5, 3.0, GLOWCAP);
            }
            return;
        }
        let y = p.f + 19;
        let all = [
            (p.cx - p.hx + 2, p.cz - 13, [1, 0]), (p.cx + p.hx - 3, p.cz + 13, [-1, 0]),
            (p.cx - 13, p.cz + p.hz - 3, [0, -1]), (p.cx + 13, p.cz - p.hz + 2, [0, 1]),
        ];
        let skip = self.rng.int(0, 6) as usize;
        for (k, (x, z, d)) in all.into_iter().enumerate() {
            if k != skip {
                self.torch(x, y, z, d);
            }
        }
        if p.kind == Arena {
            for (x, z, d) in [(p.cx - p.hx + 2, p.cz + 34, [1, 0]), (p.cx + p.hx - 3, p.cz - 34, [-1, 0]), (p.cx + 34, p.cz + p.hz - 3, [0, -1]), (p.cx - 34, p.cz - p.hz + 2, [0, 1])] {
                self.torch(x, y, z, d);
            }
        }
    }

    fn mushroom(&mut self, x: i32, y: i32, z: i32, high: i32, wide: f32, m: Mat) {
        self.drum(x, z, y - 2, y + high, if wide > 5.0 { 1.6 } else { 1.0 }, BONE);
        self.lump(x, y + high, z, [wide, wide * 0.5, wide], m, |o| o == AIR);
        self.lump(x, y + high - 2, z, [wide * 0.75, wide * 0.4, wide * 0.75], AIR, |o| o == FUNGUS || o == GLOWCAP);
        self.drum(x, z, y - 2, y + high, if wide > 5.0 { 1.6 } else { 1.0 }, BONE);
    }

    fn basin(&mut self, p: &Place, m: Mat, lining: Mat, deep: i32) {
        let (a, c) = (p.hx - 13, p.hz - 13);
        self.fill([p.cx - a - 2, p.f - deep - 2, p.cz - c - 2], [p.cx + a + 2, p.f, p.cz + c + 2], lining);
        self.fill([p.cx - a, p.f - deep, p.cz - c], [p.cx + a, p.f + 6, p.cz + c], AIR);
        self.fill([p.cx - a, p.f - deep, p.cz - c], [p.cx + a, p.f - 2, p.cz + c], m);
    }

    fn furnish(&mut self, p: &Place) {
        let (cx, cz, f, h) = (p.cx, p.cz, p.f, p.h);
        let b = self.b;
        match p.kind {
            Hall => {
                let (a, c) = (p.hx / 2 + 1, p.hz / 2 + 1);
                for (x, z) in [(-a, -c), (a, -c), (-a, c), (a, c)] {
                    self.fill([cx + x - 4, f, cz + z - 4], [cx + x + 4, f + 3, cz + z + 4], b.trim);
                    self.fill([cx + x - 3, f, cz + z - 3], [cx + x + 3, f + h, cz + z + 3], b.trim);
                    self.fill([cx + x - 5, f + h - 4, cz + z - 5], [cx + x + 5, f + h, cz + z + 5], b.trim);
                }
                self.fill([cx - 5, f - 1, cz - p.hz + 4], [cx + 5, f, cz + p.hz - 4], CLOTH);
                for x in [-a, a] {
                    for z in [cz - p.hz + 2, cz + p.hz - 3] {
                        self.fill([cx + x - 4, f + 14, z], [cx + x + 4, f + h - 2, z + 1], CLOTH);
                    }
                }
                for (x, z) in self.lots(p, 14, 6).into_iter().take(4) {
                    self.pot(x, f, z);
                }
            }
            Store => {
                let n = self.rng.int(7, 11) as usize;
                for (k, (x, z)) in self.lots(p, 13, 7).into_iter().take(n).enumerate() {
                    match k {
                        0 | 1 => self.keg(x, f, z),
                        2 => self.barrel(x, f, z),
                        3 => self.pot(x, f, z),
                        _ => self.stack(x, f, z),
                    }
                }
            }
            Magazine => {
                let lots = self.lots(p, 14, 7);
                for (k, &(x, z)) in lots.iter().take(5).enumerate() {
                    self.keg(x, f, z);
                    if k < 3 {
                        self.keg(x + 7, f, z);
                        self.keg(x + 3, f + 8, z);
                    }
                }
                for &(x, z) in lots.iter().skip(5).take(3) {
                    self.stack(x, f, z);
                }
            }
            Hopper => {
                for (k, (x, z)) in self.lots(p, 25, 11).into_iter().take(3).enumerate() {
                    let up = f + 19;
                    for (a, c) in [(-8, -8), (6, -8), (-8, 6), (6, 6)] {
                        self.fill([x + a, f, z + c], [x + a + 2, up, z + c + 2], BEAM);
                    }
                    self.fill([x - 8, up, z - 8], [x + 8, up + 13, z + 8], WOOD);
                    self.fill([x - 7, up + 1, z - 7], [x + 7, up + 13, z + 7], AIR);
                    let m = [SAND, GRAVEL, WATER][if k == 0 { 0 } else { self.rng.int(0, 3) as usize }];
                    self.fill([x - 7, up + 1, z - 7], [x + 7, up + 12, z + 7], m);
                }
            }
            Pool => {
                self.basin(p, WATER, if b.wall == ROCK { ROCK } else { STONE }, 9);
                self.fill([cx - p.hx + 11, f - 1, cz - 5], [cx + p.hx - 11, f, cz + 5], WOOD);
                self.fill([cx - 5, f - 1, cz - p.hz + 11], [cx + 5, f, cz + p.hz - 11], WOOD);
                for t in [-12, 10] {
                    self.fill([cx + t, f - 9, cz - 4], [cx + t + 2, f - 1, cz + 4], BEAM);
                }
            }
            Lava => {
                self.basin(p, LAVA, BASALT, 7);
                self.fill([cx - p.hx + 11, f - 3, cz - 6], [cx + p.hx - 11, f, cz + 6], STONE);
                self.fill([cx - 6, f - 3, cz - p.hz + 11], [cx + 6, f, cz + p.hz - 11], STONE);
                for (x, z) in [(-14, 0), (14, 0), (0, -14), (0, 14)] {
                    self.fill([cx + x - 2, f - 7, cz + z - 2], [cx + x + 2, f - 2, cz + z + 2], STONE);
                }
            }
            Tank => {
                for (x, z) in self.lots(p, 28, 12).into_iter().take(2) {
                    let up = f + 17;
                    for (a, c) in [(-9, -9), (6, -9), (-9, 6), (6, 6)] {
                        self.fill([x + a, f, z + c], [x + a + 3, up, z + c + 3], b.trim);
                    }
                    self.fill([x - 9, up, z - 9], [x + 9, up + 2, z + 9], b.trim);
                    self.fill([x - 9, up + 2, z - 9], [x + 9, up + 16, z + 9], GLASS);
                    self.fill([x - 8, up + 2, z - 8], [x + 8, up + 16, z + 8], WATER);
                    self.fill([x - 8, up + 15, z - 8], [x + 8, up + 16, z + 8], AIR);
                }
            }
            Scaffold => {
                // Two decks on posts, and steps up along them.
                let (d1, d2) = (f + 14, f + 27);
                let (x0, z0) = (cx - p.hx + 3, cz + 9);
                let (x1, z1) = (cx + 6, cz + p.hz - 3);
                for x in [x0, (x0 + x1) / 2, x1 - 2] {
                    for z in [z0, z1 - 2] {
                        self.fill([x, f, z], [x + 2, d1, z + 2], BEAM);
                        if x < x1 - 2 {
                            self.fill([x, d1, z], [x + 2, d2, z + 2], BEAM);
                        }
                    }
                }
                self.fill([x0, d1, z0], [x1, d1 + 1, z1], WOOD);
                self.fill([x0, d2, z0], [(x0 + x1) / 2 + 2, d2 + 1, z1], WOOD);
                for k in 0..5 {
                    self.fill([x1 + k * 4, f, z0], [x1 + k * 4 + 4, d1 - 2 - k * 3, z0 + 9], if k % 2 == 0 { WOOD } else { BEAM });
                }
                for k in 0..4 {
                    let x = (x0 + x1) / 2 + 2 + k * 4;
                    self.fill([x, d1 + 1, z1 - 9], [x + 4, d2 - 2 - k * 3, z1], if k % 2 == 0 { WOOD } else { BEAM });
                }
                self.prizes.push(v3(x0 as f32 + 7.0, d2 as f32 + 1.0, (z0 + z1) as f32 * 0.5));
                for (x, z) in self.lots(p, 14, 7).into_iter().filter(|l| l.1 < cz - 6).take(3) {
                    self.stack(x, f, z);
                }
            }
            Weights => {
                for (x, z) in self.lots(p, 20, 9).into_iter().take(4) {
                    let y = f + self.rng.int(17, 23);
                    let s = self.rng.int(4, 7);
                    let m = self.rng.pick(&[IRON, STONE]);
                    self.fill([x - s, y, z - s], [x + s, y + s * 2 - 2, z + s], m);
                    self.fill([x - 1, y + s * 2 - 2, z - 1], [x + 1, f + h + 2, z + 1], CHAIN);
                }
            }
            Crypt => {
                let lots = self.lots(p, 18, 9);
                for &(x, z) in lots.iter().take(5) {
                    self.fill([x - 5, f, z - 8], [x + 5, f + 7, z + 8], STONE);
                    self.fill([x - 4, f + 1, z - 7], [x + 4, f + 7, z + 7], AIR);
                    self.fill([x - 2, f + 1, z - 6], [x + 2, f + 3, z + 5], BONE);
                    self.fill([x - 6, f + 7, z - 9], [x + 6, f + 9, z + 9], MARBLE);
                }
                for &(x, z) in lots.iter().skip(5).take(3) {
                    self.drum(x, z, f, f + h, 2.4, BONE);
                    self.lump(x, f, z, [6.0, 3.0, 6.0], BONE, |o| o == AIR);
                }
                for &(x, z) in lots.iter().skip(8).take(2) {
                    self.pot(x, f, z);
                }
            }
            Library => {
                // They stand on their own and close enough to knock each other over.
                for z in [cz - p.hz + 6, cz + 9] {
                    let mut x = cx - p.hx + 7;
                    while x < cx + p.hx - 7 {
                        if (x - cx).abs() > 8 {
                            let long = p.hz - 16;
                            self.fill([x, f, z], [x + 4, f + 22, z + long], SHELF);
                            for k in 0..4 {
                                self.fill([x + 1, f + 2 + k * 5, z + 1], [x + 4, f + 6 + k * 5, z + long - 1], AIR);
                                let mut t = z + 1;
                                while t < z + long - 1 {
                                    if self.rng.chance(0.8) {
                                        let m = self.rng.pick(&[SHELF, CLOTH, SHELF, SHELF]);
                                        let m = if m == CLOTH { SHELF } else { m };
                                        let high = self.rng.int(2, 5);
                                        self.fill([x + 1, f + 2 + k * 5, t], [x + 3, f + 2 + k * 5 + high, t + 1], m);
                                    }
                                    t += 1;
                                }
                            }
                        }
                        x += 11;
                    }
                }
            }
            Grove => {
                for (k, (x, z)) in self.lots(p, 13, 9).into_iter().take(9).enumerate() {
                    let Some(y) = (f - 4..f + 8).find(|&y| self.at(x, y, z) == AIR && self.at(x, y - 1, z) != AIR) else { continue };
                    if k < 6 {
                        let (high, wide) = (self.rng.int(20, 29), self.rng.between(6.0, 10.0));
                        let m = if self.rng.chance(0.3) { GLOWCAP } else { FUNGUS };
                        self.mushroom(x, y, z, high, wide, m);
                    } else {
                        self.lump(x, y, z, [6.0, 4.0, 6.0], MOSS, |o| o == AIR);
                    }
                }
                for _ in 0..26 {
                    let (x, z) = (cx + self.rng.int(-p.hx + 5, p.hx - 5), cz + self.rng.int(-p.hz + 5, p.hz - 5));
                    let long = self.rng.int(6, 22);
                    let Some(top) = (f + 12..f + h + 3).find(|&y| self.at(x, y, z) != AIR) else { continue };
                    // Not down into the ways through.
                    let low = if (x - cx).abs().min((z - cz).abs()) < 9 { (top - long).max(f + 18) } else { top - long };
                    self.fill([x, low, z], [x + 1, top, z + 1], VINE);
                }
            }
            Crystals => {
                for (k, (x, z)) in self.lots(p, 13, 8).into_iter().take(9).enumerate() {
                    let up = k % 3 != 2;
                    let y = if up { f - 2 } else { (f + 12..f + h + 4).find(|&y| self.at(x, y, z) != AIR).unwrap_or(f + h) + 1 };
                    for _ in 0..self.rng.int(2, 5) {
                        let lean = self.rng.ball() * 0.8;
                        let long = self.rng.between(9.0, 19.0);
                        let d = v3(lean.x, if up { 1.0 } else { -1.0 }, lean.z).unit() * long;
                        let a = v3(x as f32, y as f32, z as f32);
                        let r = self.rng.between(0.8, 1.8);
                        self.beam(a, a + d, r, CRYSTAL);
                    }
                }
            }
            Oil => {
                let lots = self.lots(p, 15, 8);
                for &(x, z) in lots.iter().take(2) {
                    self.drum(x, z, f - 4, f, 8.0, b.trim);
                    self.drum(x, z, f - 3, f, 7.0, OIL);
                    self.drum(x, z, f - 1, f + 8, 7.0, AIR);
                }
                for &(x, z) in lots.iter().skip(2).take(5) {
                    self.barrel(x, f, z);
                }
                for &(x, z) in lots.iter().skip(7).take(2) {
                    self.fill([x - 1, f - 2, z - 1], [x + 1, f + 7, z + 1], IRON);
                    self.fill([x - 1, f + 7, z - 1], [x + 1, f + 10, z + 1], TORCH);
                }
            }
            Kiosk => {
                let (x, z) = (cx + self.rng.pick(&[-15, 15]), cz + self.rng.pick(&[-15, 15]));
                for (a, c) in [(-11, -11), (8, -11), (-11, 8), (8, 8)] {
                    self.fill([x + a, f, z + c], [x + a + 3, f + 19, z + c + 3], b.trim);
                }
                self.fill([x - 12, f + 19, z - 12], [x + 12, f + 22, z + 12], STONE);
                for k in 0..4 {
                    self.fill([x - 11 + k * 3, f + 22 + k * 2, z - 11 + k * 3], [x + 11 - k * 3, f + 24 + k * 2, z + 11 - k * 3], b.trim);
                }
                self.prizes.push(v3(x as f32, f as f32, z as f32));
                for (x1, z1) in self.lots(p, 16, 8) {
                    if (x1 - x).abs() > 20 || (z1 - z).abs() > 20 {
                        self.pot(x1, f, z1);
                    }
                }
            }
            Boulders => {
                for (x, z) in self.lots(p, 24, 12).into_iter().take(3) {
                    let r = self.rng.int(6, 9);
                    for (a, c) in [(-4, -4), (3, -4), (-4, 3), (3, 3)] {
                        self.fill([x + a, f - 3, z + c], [x + a + 2, f + 13, z + c + 2], BEAM);
                    }
                    self.fill([x - 6, f + 13, z - 6], [x + 7, f + 14, z + 7], WOOD);
                    let r = r as f32 + 0.3;
                    self.lump(x, f + 14 + r as i32, z, [r, r, r], BOULDER, |o| o == AIR);
                }
            }
            Shrine => {
                self.drum(cx + 14, cz + 14, f, f + 4, 9.0, MARBLE);
                self.drum(cx + 14, cz + 14, f + 1, f + 6, 7.0, AIR);
                self.drum(cx + 14, cz + 14, f + 1, f + 3, 7.0, WATER);
                self.drum(cx + 14, cz + 14, f, f + 12, 2.0, MARBLE);
                self.lump(cx + 14, f + 14, cz + 14, [3.2, 3.2, 3.2], CRYSTAL, |o| o == AIR || o == MARBLE);
            }
            Start => {
                self.drum(cx, cz, f + h - 1, NY as i32 - 1, 9.0, AIR);
                for (x, z) in self.lots(p, 14, 7).into_iter().take(4) {
                    self.stack(x, f, z);
                }
            }
            Stairs => {
                for (x, z) in self.lots(p, 14, 6).into_iter().filter(|l| (l.0 - cx).abs().max((l.1 - cz).abs()) > 21).take(4) {
                    self.pot(x, f, z);
                }
            }
            Exit => {}
            Arena => {
                for k in 0..8 {
                    let a = k as f32 * 0.7854 + 0.39;
                    let (x, z) = (cx + (a.cos() * 38.0) as i32, cz + (a.sin() * 38.0) as i32);
                    self.fill([x - 4, f, z - 4], [x + 4, f + 3, z + 4], b.trim);
                    self.fill([x - 3, f, z - 3], [x + 3, f + h, z + 3], STONE);
                }
            }
        }
    }

    /// Winding stairs around a post, from one storey to the other.
    fn stairs(&mut self, cx: i32, cz: i32) {
        let (y0, y1) = (FLOORS[0], FLOORS[1]);
        self.drum(cx, cz, y0, y1 + 14, 18.6, AIR);
        for z in -18..=18 {
            for x in -18i32..=18 {
                let r = ((x * x + z * z) as f32).sqrt();
                if r > 18.6 {
                    continue;
                }
                if r < 2.5 {
                    self.fill([cx + x, y0, cz + z], [cx + x + 1, y1 - 1, cz + z + 1], self.b.trim);
                    continue;
                }
                let turn = ((z as f32).atan2(x as f32) / std::f32::consts::TAU).rem_euclid(1.0);
                for k in 0..2 {
                    let top = k * 32 + (turn * 16.0) as i32 * 2 + 1;
                    if top < y1 - y0 + 1 {
                        let top = y0 + top;
                        self.fill([cx + x, (top - 3).max(y0), cz + z], [cx + x + 1, top, cz + z + 1], STONE);
                    }
                }
            }
        }
    }

    /// A passage from the middle of one room to that of the next.
    fn passage(&mut self, a: &Place, b: &Place, shut: bool) {
        let along_x = (a.cx - b.cx).abs() > (a.cz - b.cz).abs();
        let (from, to) = if along_x { (a.cx.min(b.cx), a.cx.max(b.cx)) } else { (a.cz.min(b.cz), a.cz.max(b.cz)) };
        // A hall for a boss is wider than its neighbours, so go by them.
        let side = if a.kind == Arena { b } else { a };
        let mid = if along_x { side.cz } else { side.cx };
        let gap = (from + to) / 2;
        let f = a.f;
        for t in from..to {
            for s in -8..8 {
                for y in -1..23 {
                    let (x, z) = if along_x { (t, mid + s) } else { (mid + s, t) };
                    let arch = 21 - (s * 2 + 1).abs() / 5 * 2;
                    let open = (-6..6).contains(&s) && (0..arch).contains(&y);
                    let m = self.at(x, f + y, z);
                    if m == AIR || m == BEDROCK {
                        continue;
                    }
                    if open {
                        let near = (t - gap).abs() < 2;
                        self.put(x, f + y, z, if shut && near { WOOD } else { AIR });
                    } else if y == -1 {
                        self.put(x, f - 1, z, self.b.floor);
                    } else if (t - gap).abs() % 8 < 2 && self.at(x, f + y, z) == self.b.rock {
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
    rng: Rng,
    w: Cells,
    patch: Vec<Mat>,
    s: i32,
    r: u32,
    plan: Plan,
    /// Of whoever builds.
    hands: Rng,
    prizes: Vec<V3>,
    step: usize,
}

#[derive(Default)]
struct Plan {
    rooms: Vec<Place>,
    hall: Vec<usize>,
    whole: Option<Place>,
    exit: usize,
    start: usize,
    shrine: usize,
    ways: Vec<(usize, usize)>,
    extra: Vec<(usize, usize)>,
    stairs: Vec<usize>,
    free: Vec<usize>,
}

/// How many steps it takes to fill the world, to carve the rooms, to furnish
/// them and to let what pours run.
const FILL: usize = 6;
const CARVE: usize = 11;
const HOLD: usize = 4;
const FURNISH: usize = 4;
const POUR: usize = 15;
const STEPS: usize = 1 + FILL + CARVE + HOLD + FURNISH + POUR + 1;

/// The `k`th of `n` parts of 32 rooms.
fn some(k: usize, n: usize) -> std::ops::Range<usize> {
    k * 32 / n..(k + 1) * 32 / n
}

impl Making {
    pub fn new(depth: u32, seed: u32) -> Making {
        let mut rng = Rng::new(seed as u64 * 131 + depth as u64);
        let w = Cells::new(rng.next());
        let s = (rng.next() & 0xFFF) as i32;
        Making { depth, hands: Rng::new(rng.next() as u64), rng, w, patch: Vec::new(), s, r: 0, plan: Plan::default(), prizes: Vec::new(), step: 0 }
    }

    /// How far it is, 0 to 1.
    pub fn done(&self) -> f32 {
        self.step as f32 / STEPS as f32
    }

    /// Goes on. Gives the layer once it is there.
    pub fn go_on(&mut self) -> Option<(Cells, Layer)> {
        let mut k = self.step;
        self.step += 1;
        if k == 0 {
            self.rock();
            self.plan = plan(self.depth, &mut self.rng);
            return None;
        }
        k -= 1;
        if k < FILL {
            self.fill(k * NY / FILL..(k + 1) * NY / FILL);
            return None;
        }
        k -= FILL;
        if k < CARVE {
            self.carve(some(k, CARVE));
            return None;
        }
        k -= CARVE;
        if k < HOLD {
            self.hold(k * NY / HOLD..(k + 1) * NY / HOLD);
            return None;
        }
        k -= HOLD;
        if k < FURNISH {
            self.furnish(some(k, FURNISH), k == FURNISH - 1);
            return None;
        }
        k -= FURNISH;
        if k < POUR {
            for _ in 0..2 {
                self.w.step();
            }
            return None;
        }
        Some(self.people())
    }

    fn mason(&mut self) -> (Mason<'_>, &Plan) {
        let m = Mason { m: &mut self.w.mat, rng: Rng(self.hands.0), b: biome(self.depth), seed: self.s, prizes: std::mem::take(&mut self.prizes) };
        (m, &self.plan)
    }

    /// The rock, with ragged patches of other things in it.
    fn rock(&mut self) {
        let (b, s) = (biome(self.depth), self.s);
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

    fn fill(&mut self, ys: std::ops::Range<usize>) {
        let (mut r, patch) = (self.r, &self.patch);
        for y in ys {
            for z in 0..NZ {
                let row = &mut self.w.mat[(y * NZ + z) * NX..][..NX];
                for (x, m) in row.iter_mut().enumerate() {
                    r = r.wrapping_mul(0x915F_77F5).wrapping_add(0x3C6E_F35F);
                    let j = |v: usize, s: u32, n: usize| ((v + (r >> s & 3) as usize) / 4).min(n - 1);
                    *m = patch[(j(y, 28, 32) * 64 + j(z, 25, 64)) * 64 + j(x, 22, 64)];
                }
            }
        }
        self.r = r;
    }

    fn carve(&mut self, part: std::ops::Range<usize>) {
        let s = self.s;
        let (mut m, p) = self.mason();
        for i in part.clone() {
            if !p.hall.contains(&i) {
                m.seed = s + i as i32 * 3 + 20;
                m.carve(&p.rooms[i]);
            }
        }
        if part.start == 0 {
            if let Some(whole) = &p.whole {
                m.carve(whole);
            }
        }
        if part.end == 32 {
            for (k, &(x, y)) in p.ways.iter().chain(&p.extra).enumerate() {
                if p.rooms[x].f == p.rooms[y].f {
                    // Stops at the hall, which is where its four rooms would
                    // have been.
                    let (mut a, mut b) = (p.rooms[x], p.rooms[y]);
                    if p.hall.contains(&x) { a.kind = Arena }
                    if p.hall.contains(&y) { b.kind = Arena }
                    m.passage(&a, &b, k >= p.ways.len() && k % 3 == 0);
                }
            }
        }
        (self.hands, self.prizes) = (m.rng, m.prizes);
    }

    /// What would trickle out of the walls and ceilings and stop up the ways is
    /// rock where it shows. Dig behind that and it still does.
    fn hold(&mut self, ys: std::ops::Range<usize>) {
        let b = biome(self.depth);
        let loose = |m: Mat| b.pockets.contains(&m) && is(m, F_POWDER | F_LIQUID);
        let (loose, m): (Vec<bool>, _) = ((0..=255).map(|m| (m as usize) < INFO.len() && loose(m)).collect(), &mut self.w.mat);
        for y in ys.start.max(1)..ys.end {
            for z in 1..NZ - 1 {
                let row = (y * NZ + z) * NX;
                for i in row + 1..row + NX - 1 {
                    if loose[m[i] as usize] && (m[i - NX * NZ] == AIR || m[i - 1] == AIR || m[i + 1] == AIR || m[i - NX] == AIR || m[i + NX] == AIR) {
                        m[i] = b.rock;
                    }
                }
            }
        }
    }

    fn furnish(&mut self, part: std::ops::Range<usize>, last: bool) {
        let b = biome(self.depth);
        let (mut m, p) = self.mason();
        for i in part {
            if !p.hall.contains(&i) {
                m.light_up(&p.rooms[i]);
                m.furnish(&p.rooms[i]);
            }
        }
        if last {
            if let Some(whole) = &p.whole {
                m.light_up(whole);
                m.furnish(whole);
            }
            for &i in &p.stairs {
                m.stairs(p.rooms[i].cx, p.rooms[i].cz);
            }
            // The way on.
            let pit = p.whole.unwrap_or(p.rooms[p.exit]);
            if p.whole.is_some() {
                m.fill([0, 1, 0], [NX as i32, 5, NZ as i32], BEDROCK);
            }
            m.drum(pit.cx, pit.cz, pit.f - 6, pit.f + 1, 14.5, b.trim);
            m.drum(pit.cx, pit.cz, 0, pit.f + 2, 11.0, AIR);
            if p.whole.is_some() {
                m.drum(pit.cx, pit.cz, pit.f - 4, pit.f, 11.0, SEAL);
            }
            let n = [NX as i32, NY as i32, NZ as i32];
            m.fill([0, n[1] - 1, 0], n, BEDROCK);
            m.fill([0, 1, 0], [1, n[1], n[2]], BEDROCK);
            m.fill([n[0] - 1, 1, 0], n, BEDROCK);
            m.fill([0, 1, 0], [n[0], n[1], 1], BEDROCK);
            m.fill([0, 1, n[2] - 1], n, BEDROCK);
        }
        (self.hands, self.prizes) = (m.rng, m.prizes);
        if last {
            self.w.begin();
        }
    }

    /// Who is there, and what is to be had.
    fn people(&mut self) -> (Cells, Layer) {
        let (depth, b) = (self.depth, biome(self.depth));
        let boss = guard(depth);
        let w = std::mem::replace(&mut self.w, Cells::none());
        let prizes = std::mem::take(&mut self.prizes);
        let Plan { mut rooms, hall, whole, exit, start, shrine, ways, extra, free, .. } = std::mem::take(&mut self.plan);
        let mut rng = Rng(self.rng.0);
        let pit = whole.unwrap_or(rooms[exit]);
        let mut layer = Layer {
            spawn: v3(rooms[start].cx as f32, 108.0, rooms[start].cz as f32),
            exit: v3(pit.cx as f32, pit.f as f32, pit.cz as f32),
            rooms: Vec::new(),
            ways: ways.iter().chain(&extra).copied().collect(),
            chests: Vec::new(),
            shrine: Some(v3((rooms[shrine].cx + 14) as f32, rooms[shrine].f as f32, (rooms[shrine].cz + 14) as f32)),
            foes: Vec::new(),
            boss: boss.map(|k| (k, pit.mid() + v3(0.0, 0.5, -24.0))),
        };
        for p in prizes {
            if layer.chests.len() < 4 && w.free(p + v3(-4.0, 0.1, -3.0), p + v3(4.0, 6.0, 3.0)) {
                layer.chests.push(p);
            }
        }
        let mut order = free.clone();
        for k in (1..order.len()).rev() {
            order.swap(k, rng.int(0, k as i32 + 1) as usize);
        }
        for &i in &order {
            if layer.chests.len() < 4 && !matches!(rooms[i].kind, Scaffold | Kiosk | Shrine) {
                layer.chests.extend(spot(&w, &mut rng, &rooms[i], 5.0, 9.0));
            }
        }
        let many = (11 + depth * 2).min(27) as usize;
        let mut next = 0;
        let mut tries = 0;
        while layer.foes.len() < many && tries < 200 {
            tries += 1;
            let i = order[next % order.len()];
            next += 1;
            if rooms[i].kind == Shrine {
                continue;
            }
            for _ in 0..rng.int(1, 4) {
                let k = rng.pick(b.foes);
                let kit = k.kit();
                if let Some(p) = spot(&w, &mut rng, &rooms[i], kit.r + 0.5, kit.h) {
                    layer.foes.push((k, p));
                }
            }
        }
        for i in hall {
            rooms[i] = pit;
        }
        layer.rooms = rooms;
        (w, layer)
    }
}

pub fn build(depth: u32, seed: u32) -> (Cells, Layer) {
    let mut m = Making::new(depth, seed);
    loop {
        if let Some(l) = m.go_on() {
            return l;
        }
    }
}

/// Which rooms there are, and which lead to which.
fn plan(depth: u32, rng: &mut Rng) -> Plan {
    let b = biome(depth);
    let boss = guard(depth);
    let at = |x: i32, z: i32, l: i32| (l * 16 + z * 4 + x) as usize;
    let mut rooms: Vec<Place> = (0..32).map(|i| {
        let (x, z, l) = (i % 4, i / 4 % 4, i / 16);
        let cave = rng.int(0, 100) < b.caves;
        let least = if cave { 26 } else { 22 };
        Place {
            kind: rng.pick(b.rooms), cx: x * ROOM + 32, cz: z * ROOM + 32, f: FLOORS[l as usize],
            hx: rng.int(least, 29), hz: rng.int(least, 29), h: rng.int(34, 42), cave,
        }
    }).collect();
    let (ax, az) = (rng.int(0, 3), rng.int(0, 3));
    let hall = [at(ax, az, 0), at(ax + 1, az, 0), at(ax, az + 1, 0), at(ax + 1, az + 1, 0)];
    let in_hall = |i: usize| boss.is_some() && hall.contains(&i);
    let exit = if boss.is_some() { hall[0] } else { at(rng.int(0, 4), rng.int(0, 4), 0) };
    // One falls in as far away as there is a room.
    let start = (16..32).max_by_key(|&i| {
        let (a, b) = (&rooms[i], &rooms[exit]);
        (a.cx - b.cx).abs() + (a.cz - b.cz).abs() + rng.int(0, 40)
    }).unwrap_or(16);
    // Joined up from room to room, until all are.
    let mut part: Vec<usize> = (0..32).collect();
    fn root(part: &[usize], mut i: usize) -> usize {
        while part[i] != i {
            i = part[i];
        }
        i
    }
    let mut ways: Vec<(usize, usize)> = Vec::new();
    let mut stairs: Vec<usize> = Vec::new();
    if boss.is_some() {
        for &h in &hall[1..] {
            part[h] = hall[0];
        }
    }
    // The storeys first by themselves, then a few stairs between them.
    let mut all: Vec<(usize, usize)> = Vec::new();
    for l in 0..2 {
        for z in 0..4 {
            for x in 0..4 {
                if x < 3 { all.push((at(x, z, l), at(x + 1, z, l))) }
                if z < 3 { all.push((at(x, z, l), at(x, z + 1, l))) }
            }
        }
    }
    for k in (1..all.len()).rev() {
        all.swap(k, rng.int(0, k as i32 + 1) as usize);
    }
    let mut extra: Vec<(usize, usize)> = Vec::new();
    for (a, b) in all {
        if in_hall(a) && in_hall(b) {
            continue;
        }
        let (ra, rb) = (root(&part, a), root(&part, b));
        if ra != rb {
            part[ra] = rb;
            ways.push((a, b));
        } else if rng.chance(0.4) {
            extra.push((a, b));
        }
    }
    let mut below: Vec<usize> = (0..16).filter(|&i| !in_hall(i) && i != exit && i + 16 != start).collect();
    while stairs.len() < 4 && !below.is_empty() {
        let i = below.swap_remove(rng.int(0, below.len() as i32) as usize);
        // The last ones may be anywhere, but the first ones aren't neighbours.
        if stairs.len() < 3 && below.len() > 3 && stairs.iter().any(|&s| (rooms[s].cx - rooms[i].cx).abs() + (rooms[s].cz - rooms[i].cz).abs() <= ROOM) {
            continue;
        }
        stairs.push(i);
        ways.push((i, i + 16));
    }
    for &i in &stairs {
        for i in [i, i + 16] {
            rooms[i].kind = Stairs;
            rooms[i].cave = false;
            // Room to walk around them, whichever side one comes in from.
            (rooms[i].hx, rooms[i].hz) = (29, 29);
        }
        rooms[i].h = 40;
    }
    rooms[start].kind = Start;
    rooms[exit].kind = Exit;
    for i in [start, exit] {
        rooms[i].cave = false;
        (rooms[i].hx, rooms[i].hz) = (26, 26);
    }
    let free: Vec<usize> = (0..32).filter(|&i| !in_hall(i) && !matches!(rooms[i].kind, Stairs | Start | Exit)).collect();
    let shrine = rng.pick(&free);
    rooms[shrine].kind = Shrine;
    rooms[shrine].cave = false;
    // No room twice in a row where there is a choice.
    for k in 1..free.len() {
        if rooms[free[k]].kind == rooms[free[k - 1]].kind {
            rooms[free[k]].kind = rng.pick(b.rooms);
        }
    }
    // What is large needs a large room, to be out of the way.
    for p in &mut rooms {
        if matches!(p.kind, Tank | Hopper | Boulders | Weights | Crypt | Grove) {
            (p.hx, p.hz) = (28.max(p.hx), 28.max(p.hz));
        }
    }
    // The hall takes the place of its four rooms.
    let whole = Place { kind: Arena, cx: (ax + 1) * ROOM, cz: (az + 1) * ROOM, f: FLOORS[0], hx: 54, hz: 54, h: 49, cave: false };
    let hall = if boss.is_some() { hall.to_vec() } else { Vec::new() };
    Plan { rooms, hall, whole: boss.map(|_| whole), exit, start, shrine, ways, extra, stairs, free }
}
