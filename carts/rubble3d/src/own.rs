//! Rooms that belong to one kind of dungeon: see `dens.rs`. Each fills one of the
//! four parts of a room. A part is built in its own terms: how far it is from the
//! ways through, along both of them, and how high.

use super::*;
use crate::kinds::Elite;
use crate::machines::Gadget;

/// Something to put into the layer, besides what it is made of.
#[derive(Clone, Copy, Debug)]
pub enum Extra {
    /// Somebody of that kind, or whoever lives there.
    Foe(Option<Kind>),
    Elite(Kind, Elite),
    Loot(Loot),
    Chest,
    Stall(StallKind),
    /// And which way it points.
    Gadget(Gadget, V3),
    /// Water that heals.
    Spring,
    /// Any of the tools.
    Tool,
}

/// Open ground in a part of a room, away from galleries and stairs: its corner by
/// the ways through, which way it goes from there, and how large it is.
#[derive(Clone, Copy)]
pub(super) struct Yard {
    pub x: i32,
    pub z: i32,
    pub sx: i32,
    pub sz: i32,
    pub w: i32,
    pub d: i32,
    pub f: i32,
    /// How high it is to the ceiling.
    pub h: i32,
}

impl Yard {
    /// A place in it, by its middle.
    pub(super) fn at(&self, a: i32, c: i32) -> (i32, i32) {
        (self.x + self.sx * a, self.z + self.sz * c)
    }
    fn v(&self, a: i32, y: i32, c: i32) -> V3 {
        let (x, z) = self.at(a, c);
        v3(x as f32, (self.f + y) as f32, z as f32)
    }
}

impl Mason<'_> {
    /// The open ground in a part of a room, if there is enough of it.
    pub(super) fn yard(&mut self, p: &Place) -> Option<Yard> {
        let mid = |v: i32| v.div_euclid(ROOM) * ROOM + ROOM / 2;
        let (sx, sz) = ((p.cx - mid(p.cx)).signum(), (p.cz - mid(p.cz)).signum());
        for (a, c) in [(1, 1), (DEEP + 1, DEEP + 1), (DEEP + 15, DEEP + 1), (DEEP + 1, DEEP + 15), (DEEP + 15, DEEP + 15)] {
            let y = Yard { x: p.cx - sx * p.hx, z: p.cz - sz * p.hz, sx, sz, w: 2 * p.hx - a, d: 2 * p.hz - c, f: p.f, h: p.h };
            if y.w < 44 || y.d < 44 {
                continue;
            }
            let steps = |n: i32| (0..=8).map(move |k| 1 + k * (n - 2) / 8);
            let low = if p.cave { 12 } else { 2 };
            let open = steps(y.w).all(|a| steps(y.d).all(|c| {
                let (x, z) = y.at(a, c);
                (p.cave || self.at(x, p.f - 1, z) != AIR) && [low, 20, 42].iter().all(|&u| self.at(x, p.f + u, z) == AIR)
            }));
            if open {
                if p.cave {
                    let (w, d) = (y.w, y.d);
                    self.bar(&y, [0, -7, 0], [w, 0, d], self.b.floor);
                    self.bar(&y, [0, 0, 0], [w, 14, d], AIR);
                }
                return Some(y);
            }
        }
        None
    }

    /// From one corner of a box to the other, in a yard's terms.
    fn bar(&mut self, y: &Yard, a: Cell, b: Cell, m: Mat) {
        let (x0, x1) = (y.x + y.sx * a[0], y.x + y.sx * b[0]);
        let (z0, z1) = (y.z + y.sz * a[2], y.z + y.sz * b[2]);
        self.fill([x0.min(x1), y.f + a[1], z0.min(z1)], [x0.max(x1), y.f + b[1], z0.max(z1)], m);
    }
    /// A hollow box with walls so thick, open at the bottom.
    fn shell(&mut self, y: &Yard, a: Cell, b: Cell, k: i32, m: Mat) {
        self.bar(y, a, b, m);
        self.bar(y, [a[0] + k, a[1], a[2] + k], [b[0] - k, b[1] - k, b[2] - k], AIR);
    }
    fn heap(&mut self, y: &Yard, a: i32, c: i32, r: f32, high: f32, m: Mat) {
        let (x, z) = y.at(a, c);
        let (f, n) = (y.f, r.ceil() as i32);
        for dz in -n..=n {
            for dx in -n..=n {
                let k = 1.0 - ((dx * dx + dz * dz) as f32).sqrt() / r;
                for up in 0..(k * high).ceil() as i32 {
                    if self.at(x + dx, f + up, z + dz) == AIR {
                        self.put(x + dx, f + up, z + dz, m);
                    }
                }
            }
        }
    }
    /// The first thing above a place that isn't air.
    pub(super) fn roof(&self, x: i32, y: i32, z: i32) -> i32 {
        (y..NY as i32).find(|&y| self.at(x, y, z) != AIR).unwrap_or(NY as i32 - 1)
    }
    /// Hangs a block on a chain.
    fn weight(&mut self, y: &Yard, a: i32, c: i32, up: i32, [w, h]: [i32; 2], m: Mat) {
        let (x, z) = y.at(a, c);
        let (lo, top) = (y.f + up, self.roof(x, y.f + up + h, z));
        self.fill([x - w, lo, z - w], [x + w, lo + h, z + w], m);
        self.fill([x - 1, lo + h, z - 1], [x + 1, top + 2, z + 1], CHAIN);
    }
    fn add(&mut self, y: &Yard, a: i32, up: i32, c: i32, e: Extra) {
        self.extras.push((e, y.v(a, up, c)));
    }
    pub(super) fn idol(&mut self, x: i32, f: i32, z: i32, foot: Mat, m: Mat) {
        self.fill([x - 6, f, z - 6], [x + 6, f + 9, z + 6], foot);
        self.fill([x - 3, f + 9, z - 2], [x + 3, f + 26, z + 2], m);
        self.fill([x - 5, f + 17, z - 2], [x + 5, f + 25, z + 2], m);
        self.lump(x, f + 29, z, [3.2, 3.6, 3.2], m, |o| o == AIR);
    }
    pub(super) fn coffin(&mut self, x: i32, f: i32, z: i32, m: Mat, lid: Mat) {
        self.fill([x - 5, f, z - 8], [x + 5, f + 7, z + 8], m);
        self.fill([x - 4, f + 1, z - 7], [x + 4, f + 7, z + 7], AIR);
        self.fill([x - 2, f + 1, z - 6], [x + 2, f + 3, z + 5], BONE);
        self.fill([x - 6, f + 7, z - 9], [x + 6, f + 9, z + 9], lid);
    }
    /// A spike of something from a floor or a ceiling.
    fn fang(&mut self, x: i32, y: i32, z: i32, r: f32, long: i32, m: Mat) {
        for k in 0..long.abs() {
            let r = r * (1.0 - k as f32 / long.abs() as f32);
            let y = y + k * long.signum();
            self.drum(x, z, y, y + 1, r.max(0.4), m);
        }
    }
    fn wheel(&mut self, y: &Yard, a: i32, up: i32, c: i32, r: f32, m: Mat) {
        // It stands on its edge, with teeth.
        let n = r as i32 + 2;
        for v in -n..=n {
            for u in -n..=n {
                let d = ((u * u + v * v) as f32).sqrt();
                let teeth = ((v as f32).atan2(u as f32) * 5.0 / std::f32::consts::PI).rem_euclid(1.0) < 0.5;
                if d < r && (d > r * 0.72 || d < r * 0.3 || u.abs() < 2 || v.abs() < 2) || d < r + 2.0 && d >= r - 0.5 && teeth {
                    self.bar(y, [a + u, up + v, c - 1], [a + u + 1, up + v + 1, c + 2], m);
                }
            }
        }
    }

    /// Whoever, or whatever, is in a cell.
    fn inmate(&mut self, y: &Yard, a: i32, up: i32, c: i32) {
        match self.rng.int(0, 6) {
            0 | 1 => self.add(y, a, up, c, Extra::Foe(Some(Kind::Skeleton))),
            2 => self.add(y, a, up, c, Extra::Foe(Some(Kind::Slime))),
            3 => self.add(y, a, up, c, Extra::Chest),
            n => {
                let (x, z) = y.at(a, c);
                self.lump(x, y.f + up, z, [5.0, 3.0, 5.0], BONE, |o| o == AIR);
                self.add(y, a, up + 4, c, Extra::Loot(if n == 4 { Loot::Heart } else { Loot::Coins(4) }));
            }
        }
    }

    /// Builds one of them. `false` if there is no room for it.
    pub(super) fn own(&mut self, p: &Place, kind: Room) -> bool {
        let Some(y) = self.yard(p) else { return false };
        let y = &y;
        let (w, d, f, h) = (y.w, y.d, y.f, y.h);
        let b = self.b;
        let (ma, mc) = (w / 2, d / 2);
        match kind {
            // ---------------------------------------------------------- the keep
            Gaol => {
                // Two or three cells side by side, bars in front, and a walk on top.
                let n = d / 24;
                let deep = 24.min(w / 2);
                self.bar(y, [w - deep, 0, 0], [w, 24, n * 24 + 2], BRICK);
                for k in 0..n {
                    let c = k * 24 + 2;
                    self.bar(y, [w - deep, 0, c], [w - 2, 21, c + 22], AIR);
                    for t in (c..c + 22).step_by(3) {
                        self.bar(y, [w - deep, 0, t], [w - deep + 1, 21, t + 1], IRON);
                    }
                    self.bar(y, [w - deep, 0, c + 7], [w - deep + 2, 17, c + 15], WOOD);
                    self.bar(y, [w - 12, 5, c + 1], [w - 2, 6, c + 8], WOOD);
                    self.inmate(y, w - 9, 0, c + 14);
                }
                let (x, z) = y.at(w - deep - 6, 8);
                self.crate_at(x, f, z, 12, CRATE);
                self.stack(x, f + 12, z);
                self.cage(y, (w - deep) / 2, mc);
            }
            Barracks => {
                for c in (2..d - 22).step_by(24) {
                    // Bunks, one over the other.
                    for up in [4, 16] {
                        self.bar(y, [w - 12, up, c], [w - 1, up + 1, c + 20], WOOD);
                        self.bar(y, [w - 12, up + 1, c + 5], [w - 1, up + 2, c + 20], CLOTH);
                    }
                    for (a, e) in [(w - 12, 0), (w - 2, 0), (w - 12, 19), (w - 2, 19)] {
                        self.bar(y, [a, 0, c + e], [a + 1, 20, c + e + 1], BEAM);
                    }
                    if self.rng.chance(0.4) {
                        self.add(y, w - 18, 0, c + 10, Extra::Foe(None));
                    }
                }
                self.table(y, w / 3, mc);
            }
            Gallows => {
                self.cage(y, w / 3, d / 3);
                self.cage(y, w * 3 / 4, d * 2 / 3);
                let up = self.rng.int(24, 40);
                self.weight(y, w / 4, d * 3 / 4, up, [7, 12], IRON);
                self.heap(y, w * 3 / 4, d / 4, 9.0, 5.0, BONE);
            }
            Tower => {
                // A stair round a post, up to where there is a bell.
                let (x, z) = y.at(ma, mc);
                let r = (w.min(d) / 2 - 3).min(24) as f32;
                let high = (h - 46).min(84);
                self.helix(x, z, r, f, f + high, STONE, b.trim);
                self.prizes.push(v3(x as f32, (f + high) as f32, z as f32));
                let up = high + 24;
                self.weight(y, ma, mc, up, [6, 10], COPPER);
            }
            // ------------------------------------------------------- the caverns
            Seam => {
                for k in 0..5 {
                    let (a, c) = (self.rng.int(4, w - 4), self.rng.int(4, d - 4));
                    let (x, z) = y.at(a, c);
                    let r = self.rng.between(5.0, 9.0);
                    self.lump(x, f - 2, z, [r, 5.0, r], ORE, |o| o != AIR);
                    if k < 2 {
                        self.lump(x, f, z, [r, r * 1.1, r], ORE, |o| o == AIR);
                    }
                }
                // Broken rock held up by boards, on props, and rails to it.
                let (a, c) = (w - 32, d - 32);
                for (i, j) in [(0, 0), (27, 0), (0, 27), (27, 27)] {
                    self.bar(y, [a + i, 0, c + j], [a + i + 3, 30, c + j + 3], BEAM);
                }
                self.bar(y, [a, 30, c], [a + 30, 46, c + 30], WOOD);
                self.bar(y, [a + 1, 32, c + 1], [a + 29, 46, c + 29], GRAVEL);
                self.bar(y, [a + 9, 33, c + 9], [a + 21, 38, c + 21], GOLD);
                for e in [c + 10, c + 19] {
                    self.bar(y, [2, 0, e], [a + 30, 1, e + 1], IRON);
                }
                for t in (2..a + 28).step_by(6) {
                    self.bar(y, [t, -1, c + 8], [t + 2, 0, c + 22], BEAM);
                }
                self.cart(y, 14, c + 15);
            }
            Geode => {
                let (x, z) = y.at(ma + 4, mc + 4);
                let r = (w.min(d) / 2 - 5).min(27) as f32;
                self.lump(x, f + r as i32 - 7, z, [r, r, r], STONE, |o| o == AIR);
                self.lump(x, f + r as i32 - 7, z, [r - 3.0, r - 3.0, r - 3.0], CRYSTAL, |_| true);
                self.lump(x, f + r as i32 - 5, z, [r - 7.0, r - 6.0, r - 7.0], AIR, |_| true);
                // Cracked open, towards whoever comes.
                let (px, pz) = y.at(2, 2);
                self.beam(v3(x as f32, f as f32 + 9.0, z as f32), v3(px as f32, f as f32 + 9.0, pz as f32), 8.0, AIR);
                self.fill([x - 7, f, z - 7], [x + 7, f + 1, z + 7], STONE);
                self.add(y, ma + 4, 2, mc + 4, Extra::Loot(Loot::Coins(9)));
                if self.rng.chance(0.4) {
                    self.add(y, ma + 4, 1, mc + 4, Extra::Chest);
                }
                self.shards(y, 5);
            }
            // --------------------------------------------------- the sunken halls
            Aqueduct => {
                let c = d - 16;
                for a in (4..w - 6).step_by(24) {
                    self.bar(y, [a, 0, c], [a + 5, 40, c + 12], b.trim);
                    self.bar(y, [a - 2, 36, c - 1], [a + 7, 40, c + 13], b.trim);
                }
                self.bar(y, [0, 40, c - 2], [w, 52, c + 14], STONE);
                self.bar(y, [2, 43, c], [w - 2, 52, c + 12], WATER);
                self.bar(y, [2, 51, c], [w - 2, 52, c + 12], AIR);
                // A stopper in its bottom, and one in its side.
                self.bar(y, [ma - 3, 40, c + 3], [ma + 3, 43, c + 9], CLAY);
                self.bar(y, [w / 4, 43, c - 2], [w / 4 + 6, 50, c], CLAY);
                self.trough(y, [4, 6], [w - 6, d - 26]);
            }
            Sanctum => {
                self.trough(y, [3, 3], [w - 3, d - 3]);
                self.bar(y, [ma - 11, -8, mc - 11], [ma + 11, 1, mc + 11], MARBLE);
                self.bar(y, [ma - 9, 1, mc - 9], [ma + 9, 3, mc + 9], STONE);
                let (x, z) = y.at(ma, mc);
                self.idol(x, f + 3, z, STONE, MARBLE);
                self.bar(y, [0, -2, mc - 4], [ma - 8, 0, mc + 4], MARBLE);
                for (a, c) in [(9, 9), (w - 9, 9), (9, d - 9), (w - 9, d - 9)] {
                    let (x, z) = y.at(a, c);
                    let top = self.roof(x, f + 2, z).min(f + 40 + self.rng.int(0, 60));
                    self.drum(x, z, f - 8, top, 3.4, MARBLE);
                    self.drum(x, z, f - 8, f + 2, 5.0, STONE);
                }
                self.add(y, ma - 8, 4, mc, Extra::Loot(Loot::Coins(6)));
            }
            // ------------------------------------------------------- the foundry
            Silo => {
                let r = 14.min(w / 2 - 8);
                let m = if self.rng.chance(0.7) { NITRE } else { GRAVEL };
                for (a, c) in [(-r, -r), (r - 3, -r), (-r, r - 3), (r - 3, r - 3)] {
                    self.bar(y, [ma + a, 0, mc + c], [ma + a + 3, 22, mc + c + 3], IRON);
                }
                self.bar(y, [ma - r, 22, mc - r], [ma + r, 62, mc + r], BRICK);
                self.bar(y, [ma - r + 2, 24, mc - r + 2], [ma + r - 2, 62, mc + r - 2], AIR);
                self.bar(y, [ma - r + 2, 24, mc - r + 2], [ma + r - 2, 54, mc + r - 2], m);
                for up in [28, 50] {
                    self.bar(y, [ma - r - 1, up, mc - r - 1], [ma + r + 1, up + 2, mc - r], IRON);
                    self.bar(y, [ma - r - 1, up, mc + r], [ma + r + 1, up + 2, mc + r + 1], IRON);
                    self.bar(y, [ma - r - 1, up, mc - r], [ma - r, up + 2, mc + r], IRON);
                    self.bar(y, [ma + r, up, mc - r], [ma + r + 1, up + 2, mc + r], IRON);
                }
                self.bar(y, [ma - 4, 22, mc - 4], [ma + 4, 24, mc + 4], WOOD);
                let (x, z) = y.at(ma, mc);
                self.keg(x - 4, f + 1, z);
                self.keg(x + 4, f + 1, z);
                // A fuse, from as far off as one can get.
                self.bar(y, [2, 0, mc], [ma + 7, 1, mc + 2], NITRE);
                self.bar(y, [2, 0, 2], [4, 1, mc], NITRE);
            }
            Caldera => {
                let r = (w.min(d) / 2 - 4) as f32;
                let (x, z) = y.at(ma, mc);
                self.drum(x, z, f - 9, f, r + 1.5, BASALT);
                self.drum(x, z, f - 7, f - 2, r - 1.0, LAVA);
                self.drum(x, z, f - 2, f + 4, r - 1.0, AIR);
                for _ in 0..9 {
                    // Columns to cross by, no two as high.
                    let (a, c) = (self.rng.int(8, w - 8), self.rng.int(8, d - 8));
                    let (x, z) = y.at(a, c);
                    let up = self.rng.int(-1, 22);
                    self.drum(x, z, f - 8, f + up, 5.0, BASALT);
                }
                for _ in 0..5 {
                    let (a, c) = (self.rng.int(6, w - 6), self.rng.int(6, d - 6));
                    let (x, z) = y.at(a, c);
                    let top = self.roof(x, f + 30, z);
                    let long = self.rng.int(12, 40);
                    let m = if self.rng.chance(0.5) { BASALT } else { OBSIDIAN };
                    self.drum(x, z, (top - long).max(f + 34), top + 2, 4.0, m);
                }
            }
            // ------------------------------------------------------- the ossuary
            Niches => {
                // A block of them, three high, open to the ways through.
                let n = d / 20;
                self.bar(y, [w - 24, 0, 0], [w, 62, n * 20 + 3], STONE);
                for k in 0..n {
                    for t in 0..3 {
                        let (c, up) = (k * 20 + 3, t * 20 + 1);
                        self.bar(y, [w - 24, up, c], [w - 3, up + 15, c + 17], AIR);
                        let (x, z) = y.at(w - 11, c + 8);
                        match self.rng.int(0, 7) {
                            0..=2 => {
                                let u = f + up;
                                self.coffin(x, u, z, STONE, MARBLE);
                            }
                            3 => self.add(y, w - 12, up, c + 8, Extra::Foe(Some(Kind::Skeleton))),
                            4 => self.pot(x, f + up, z),
                            5 => self.lump(x, f + up, z, [8.0, 4.0, 7.0], BONE, |o| o == AIR),
                            _ => self.add(y, w - 12, up + 1, c + 8, Extra::Loot(Loot::Coins(5))),
                        }
                    }
                }
                // Pegs to climb by.
                for (k, up) in (8..62).step_by(9).enumerate() {
                    let c = 6 + k as i32 % 2 * 10;
                    self.bar(y, [w - 30, up, c], [w - 24, up + 2, c + 9], BEAM);
                }
                self.heap(y, w / 4, mc, 10.0, 6.0, BONE);
            }
            Nave => {
                for c in [10, d - 11] {
                    // Ribs that meet high up.
                    let top = (h - 8).min(92);
                    for (a, o) in [(6, 1), (w - 6, -1)] {
                        let mut from = y.v(a, 0, c);
                        for k in 1..=6 {
                            let t = k as f32 / 6.0;
                            let in_ = (t * t * (w / 2 - 6) as f32) as i32;
                            let to = y.v(a + o * in_, (t.sqrt() * top as f32) as i32, c);
                            self.beam(from, to, 2.2, BONE);
                            from = to;
                        }
                    }
                }
                for c in (20..d - 20).step_by(9) {
                    self.bar(y, [6, 0, c], [w / 2 - 3, 5, c + 1], BEAM);
                    self.bar(y, [6, 4, c], [w / 2 - 3, 5, c + 4], BEAM);
                    self.bar(y, [6, 5, c], [w / 2 - 3, 11, c + 1], BEAM);
                }
                self.bar(y, [w - 24, 0, mc - 14], [w - 4, 2, mc + 14], MARBLE);
                self.bar(y, [w - 20, 2, mc - 10], [w - 8, 9, mc + 10], BONE);
                self.bar(y, [w - 21, 9, mc - 11], [w - 7, 11, mc + 11], MARBLE);
                for c in [mc - 8, mc + 8] {
                    self.bar(y, [w - 15, 11, c - 1], [w - 13, 15, c + 1], TORCH);
                }
                self.add(y, w - 14, 11, mc, Extra::Loot(Loot::Coins(6)));
            }
            // ------------------------------------------------- the glacial halls
            Crevasse => {
                // A crack under a crust of snow, with teeth at the bottom.
                self.bar(y, [6, -10, 8], [w - 4, 0, d - 8], ICE);
                self.bar(y, [9, -9, 11], [w - 7, 0, d - 11], AIR);
                for _ in 0..14 {
                    let (a, c) = (self.rng.int(11, w - 9), self.rng.int(13, d - 13));
                    let (x, z) = y.at(a, c);
                    let long = self.rng.int(4, 8);
                    self.fang(x, f - 9, z, 2.4, long, ICE);
                }
                self.bar(y, [9, -1, 11], [w - 7, 0, d - 11], FIRN);
                self.icicles(y, 8);
                self.heap(y, w - 14, 5, 9.0, 6.0, SNOW);
            }
            Glacier => {
                for _ in 0..4 {
                    let (a, c) = (self.rng.int(12, w - 12), self.rng.int(12, d - 12));
                    let (x, z) = y.at(a, c);
                    let r = self.rng.between(8.0, 14.0);
                    let high = self.rng.between(9.0, 26.0);
                    self.lump(x, f, z, [r, high, r], ICE, |o| o == AIR);
                }
                self.heap(y, w / 4, d / 4, 13.0, 9.0, SNOW);
                self.icicles(y, 9);
            }
            Court => {
                self.bar(y, [2, -1, 2], [w - 2, 0, d - 2], ICE);
                match self.rng.int(0, 3) {
                    0 => {
                        // A throne, and whoever stood by it.
                        self.bar(y, [w - 26, 0, mc - 18], [w - 2, 3, mc + 18], ICE);
                        self.bar(y, [w - 20, 3, mc - 10], [w - 4, 6, mc + 10], ICE);
                        self.bar(y, [w - 16, 6, mc - 6], [w - 6, 12, mc + 6], FIRN);
                        self.bar(y, [w - 8, 12, mc - 6], [w - 5, 34, mc + 6], ICE);
                        for c in [mc - 14, mc + 14] {
                            let (x, z) = y.at(w - 12, c);
                            self.idol(x, f + 3, z, ICE, ICE);
                        }
                        self.add(y, w - 14, 13, mc, Extra::Loot(Loot::Coins(8)));
                    }
                    1 => {
                        // Something of worth, in a block of ice.
                        self.shell(y, [ma - 13, 0, mc - 13], [ma + 13, 22, mc + 13], 5, ICE);
                        self.add(y, ma, 0, mc, Extra::Chest);
                        self.weight(y, ma, mc, 48, [9, 7], ICE);
                    }
                    _ => {
                        // A table laid, and a chandelier of ice over it.
                        self.bar(y, [ma - 22, 7, mc - 7], [ma + 22, 9, mc + 7], FIRN);
                        for (a, c) in [(-20, -5), (17, -5), (-20, 2), (17, 2)] {
                            self.bar(y, [ma + a, 0, mc + c], [ma + a + 3, 7, mc + c + 3], ICE);
                        }
                        for a in [-14, 0, 13] {
                            let (x, z) = y.at(ma + a, mc);
                            self.pot(x, f + 9, z);
                        }
                        self.weight(y, ma, mc, 52, [14, 4], ICE);
                    }
                }
                for (a, c) in [(6, 6), (w - 6, d - 6)] {
                    let (x, z) = y.at(a, c);
                    let top = self.roof(x, f + 1, z);
                    self.drum(x, z, f - 1, top + 1, 3.6, ICE);
                }
            }
            // --------------------------------------------------- the fungal deep
            Roots => {
                for k in 0..3 {
                    // Each comes in through the roof and winds down to the floor.
                    let (x, z) = y.at(self.rng.int(10, w - 10), self.rng.int(10, d - 10));
                    let top = self.roof(x, f + 40, z);
                    let mut at = v3(x as f32, top as f32 + 3.0, z as f32);
                    let mut thick = 6.0 - k as f32;
                    while at.y > f as f32 - 2.0 {
                        let (x, z) = y.at(self.rng.int(8, w - 8), self.rng.int(8, d - 8));
                        let to = v3(at.x * 0.55 + x as f32 * 0.45, at.y - self.rng.between(18.0, 30.0), at.z * 0.55 + z as f32 * 0.45);
                        self.beam(at, to, thick, BEAM);
                        if self.rng.chance(0.5) {
                            // One that goes off to the side.
                            let end = to + self.rng.ball().flat() * 20.0 - V3::UP * self.rng.between(2.0, 16.0);
                            self.beam(to, end, (thick * 0.5).max(1.0), BEAM);
                        }
                        (at, thick) = (to, (thick - 0.5).max(2.2));
                    }
                }
                for _ in 0..4 {
                    let (x, z) = y.at(self.rng.int(8, w - 8), self.rng.int(8, d - 8));
                    let high = self.rng.int(8, 18);
                    if self.at(x, f + 2, z) == AIR {
                        self.mushroom(x, f, z, high, 5.0, GLOWCAP);
                    }
                }
                for _ in 0..12 {
                    let (x, z) = y.at(self.rng.int(4, w - 4), self.rng.int(4, d - 4));
                    let top = self.roof(x, f + 36, z);
                    let long = self.rng.int(12, 50);
                    self.fill([x, (top - long).max(f + 20), z], [x + 1, top + 1, z + 1], VINE);
                }
            }
            Comb => {
                // Honeycomb. What is in its cells had better stay there, mostly.
                let (na, nc) = ((w - 14) / 19, (d - 14) / 19);
                let high = 3;
                self.bar(y, [w - 7 - na * 19, 0, d - 7 - nc * 19], [w - 3, high * 18 + 4, d - 3], FUNGUS);
                for k in 0..high {
                    for i in 0..na {
                        for j in 0..nc {
                            let (a, c) = (w - 14 - i * 19, d - 14 - j * 19);
                            let (x, z) = y.at(a, c);
                            let u = f + 10 + k * 18;
                            self.lump(x, u, z, [9.0, 8.0, 9.0], AIR, |_| true);
                            match self.rng.int(0, 10) {
                                0 | 1 => self.lump(x, u, z, [7.0, 6.0, 7.0], METHANE, |o| o == AIR),
                                2..=4 => self.lump(x, u, z, [9.0, 8.0, 9.0], SLIME, |o| o == AIR),
                                5 => self.add(y, a, 4 + k * 18, c, Extra::Loot(Loot::Coins(5))),
                                6 => self.add(y, a, 4 + k * 18, c, Extra::Loot(Loot::Heart)),
                                7 => self.add(y, a, 3 + k * 18, c, Extra::Foe(Some(Kind::Spider))),
                                // Hatched, or robbed: one can get in there.
                                _ => {
                                    let (px, pz) = if self.rng.chance(0.5) { y.at(a - 14, c) } else { y.at(a, c - 14) };
                                    self.beam(v3(x as f32, u as f32, z as f32), v3(px as f32, u as f32, pz as f32), 6.0, AIR);
                                }
                            }
                        }
                    }
                }
            }
            Nest => {
                for _ in 0..7 {
                    // What was wrapped up and hung to keep.
                    let (x, z) = y.at(self.rng.int(8, w - 8), self.rng.int(8, d - 8));
                    let top = self.roof(x, f + 30, z);
                    let low = f + self.rng.int(12, 40);
                    self.fill([x, low, z], [x + 1, top + 2, z + 1], CLOTH);
                    self.lump(x, low, z, [3.6, 7.0, 3.6], BONE, |o| o == AIR || o == CLOTH);
                }
                for _ in 0..2 {
                    let (a, c) = (self.rng.int(12, w - 12), self.rng.int(12, d - 12));
                    self.add(y, a, 0, c, Extra::Foe(Some(Kind::Spider)));
                }
                self.heap(y, ma, mc, 9.0, 5.0, BONE);
                self.add(y, ma, 6, mc, Extra::Loot(Loot::Heart));
            }
            // --------------------------------------------------- the clockworks
            Clock => {
                // The face, with a stopped pair of hands, on a case.
                let (c, r) = (d - 8, (w / 2 - 5).min(26));
                self.bar(y, [ma - r, 0, c - 3], [ma + r, 16, c + 5], b.trim);
                self.bar(y, [ma - 6, 16, c - 2], [ma + 6, 34, c + 4], IRON);
                let up = 30 + r;
                for v in -r..=r {
                    for u in -r..=r {
                        let d = ((u * u + v * v) as f32).sqrt();
                        if d <= r as f32 {
                            self.bar(y, [ma + u, up + v, c - 1], [ma + u + 1, up + v + 1, c + 2], if d > r as f32 - 3.0 { COPPER } else { MARBLE });
                        }
                    }
                }
                for k in 0..12 {
                    let (s, q) = (k as f32 * 0.5236).sin_cos();
                    let (u, v) = ((s * (r - 6) as f32) as i32, (q * (r - 6) as f32) as i32);
                    self.bar(y, [ma + u - 1, up + v - 1, c - 2], [ma + u + 1, up + v + 1, c - 1], IRON);
                }
                self.beam(y.v(ma, up, c - 2), y.v(ma - 2, up + r - 9, c - 2), 0.8, IRON);
                self.beam(y.v(ma, up, c - 2), y.v(ma + r / 2, up - r / 3, c - 2), 1.2, IRON);
                self.wheel(y, 14, 11, 12, 10.0, COPPER);
                self.wheel(y, w - 13, 9, 16, 8.0, IRON);
                self.weight(y, ma, d / 2, 30, [6, 12], COPPER);
            }
            Works => {
                // A belt that brings things to a press, and one back below.
                let c = d - 14;
                self.bar(y, [2, 8, c - 7], [w - 2, 11, c + 7], IRON);
                for a in [3, ma - 2, w - 6] {
                    for e in [-6, 3] {
                        self.bar(y, [a, 0, c + e], [a + 3, 8, c + e + 3], IRON);
                    }
                }
                self.bar(y, [2, 11, c - 7], [w - 2, 13, c - 6], COPPER);
                let way = v3(y.sx as f32, 0.0, 0.0);
                self.add(y, ma, 11, c, Extra::Gadget(Gadget::Belt((w / 2 - 2) as u32), way));
                for a in [8, 22] {
                    let (x, z) = y.at(a, c + 1);
                    match self.rng.int(0, 3) {
                        0 => self.keg(x, f + 11, z),
                        1 => self.barrel(x, f + 11, z),
                        _ => self.crate_at(x, f + 11, z, 8, CRATE),
                    }
                }
                let (x, z) = y.at(w - 14, c);
                let top = self.roof(x, f + 20, z).min(f + 66);
                if top == f + 66 {
                    self.fill([x - 9, top, z - 9], [x + 9, top + 5, z + 9], IRON);
                    let up = self.roof(x, top + 5, z);
                    self.fill([x - 3, top + 5, z - 3], [x + 3, up + 1, z + 3], IRON);
                }
                self.add(y, w - 14, top - f, c, Extra::Gadget(Gadget::Press((top - f - 24) as u32), V3::UP * -1.0));
                self.wheel(y, 16, 13, 14, 12.0, COPPER);
                self.wheel(y, 38.min(w - 12), 9, 14, 8.0, IRON);
                if self.rng.chance(0.6) {
                    self.vent(y, ma, d / 3 + 4);
                }
            }
            Boiler => {
                let (x, z) = y.at(w - 18, mc);
                self.drum(x, z, f, f + 34, 13.0, COPPER);
                self.drum(x, z, f + 2, f + 32, 11.0, WATER);
                self.lump(x, f + 34, z, [13.0, 7.0, 13.0], COPPER, |o| o == AIR);
                for up in [8, 24] {
                    self.drum(x, z, f + up, f + up + 2, 13.8, IRON);
                    self.drum(x, z, f + up, f + up + 2, 11.0, WATER);
                }
                let top = self.roof(x, f + 42, z);
                self.fill([x - 3, f + 39, z - 3], [x + 3, top + 1, z + 3], IRON);
                for c in [d / 4, d * 3 / 4] {
                    self.vent(y, w / 3, c);
                }
            }
            Dynamo => {
                for a in [4, w - 20] {
                    self.bar(y, [a, -1, 4], [a + 16, 0, d - 4], COPPER);
                }
                self.bar(y, [4, -1, mc - 8], [w - 4, 0, mc + 8], COPPER);
                self.bar(y, [ma - 7, -1, mc - 7], [ma + 7, 2, mc + 7], IRON);
                self.bar(y, [ma - 3, 2, mc - 3], [ma + 3, 26, mc + 3], IRON);
                self.add(y, ma, 2, mc, Extra::Gadget(Gadget::Dynamo, V3::UP));
                for c in [8, d - 12] {
                    let (x, z) = y.at(w - 10, c);
                    self.stack(x, f, z);
                }
            }
            // -------------------------------------------------- the buried city
            Pyramid => {
                // Steps, a chamber inside, and what it is there to guard.
                let r = w.min(d) / 2 - 1;
                let n = (r - 5) / 4;
                for k in 0..n {
                    let e = r - k * 4;
                    self.bar(y, [ma - e, k * 5, mc - e], [ma + e, k * 5 + 5, mc + e], SANDROCK);
                }
                let top = n * 5;
                self.bar(y, [ma - 4, top, mc - 4], [ma + 4, top + 3, mc + 4], GOLD);
                if r > 26 {
                    self.bar(y, [ma - 14, 0, mc - 14], [ma + 14, 20, mc + 14], AIR);
                    self.bar(y, [ma - r, 0, mc - 6], [ma - 14, 17, mc + 6], AIR);
                    self.bar(y, [ma - 15, 0, mc - 6], [ma - 13, 17, mc + 6], CLAY);
                    let (x, z) = y.at(ma + 5, mc);
                    self.coffin(x, f, z, GOLD, MARBLE);
                    self.add(y, ma - 5, 0, mc - 8, Extra::Chest);
                    self.add(y, ma - 5, 0, mc + 7, Extra::Foe(Some(Kind::Husk)));
                    self.add(y, ma + 13, 9, mc, Extra::Gadget(Gadget::Darts, v3(-y.sx as f32, 0.0, 0.0)));
                }
            }
            Tomb => {
                self.bar(y, [2, -1, 2], [w - 2, 0, d - 2], MARBLE);
                for (a, c) in [(12, d / 4), (12, d * 3 / 4), (w - 14, d / 4), (w - 14, d * 3 / 4)] {
                    let (x, z) = y.at(a, c);
                    self.coffin(x, f, z, SANDROCK, MARBLE);
                    if self.rng.chance(0.25) {
                        self.add(y, ma, 0, c, Extra::Foe(Some(Kind::Husk)));
                    }
                }
                let (x, z) = y.at(ma, mc);
                let top = self.roof(x, f + 30, z);
                self.fill([x - 4, top - 3, z - 4], [x + 4, top + 2, z + 4], SANDROCK);
                self.add(y, ma, top - 4 - f, mc, Extra::Gadget(Gadget::Spout(SAND), V3::UP * -1.0));
                self.bar(y, [w - 2, 0, mc - 4], [w, 14, mc + 4], SANDROCK);
                self.add(y, w - 3, 9, mc, Extra::Gadget(Gadget::Darts, v3(-y.sx as f32, 0.0, 0.0)));
            }
            Street => {
                // A house with a doorway and a flat roof, and an awning.
                let (a, c, w1, d1) = (w - 40, d - 40, 38, 38);
                self.shell(y, [a, 0, c], [a + w1, 32, c + d1], 3, SANDROCK);
                self.bar(y, [a, 0, c + 12], [a + 3, 21, c + 26], AIR);
                self.bar(y, [a + 12, 12, c], [a + 26, 21, c + 3], AIR);
                self.bar(y, [a - 1, 32, c - 1], [a + w1 + 1, 34, c + d1 + 1], STONE);
                self.bar(y, [a - 1, 34, c - 1], [a + w1 + 1, 37, c], SANDROCK);
                self.bar(y, [a - 12, 23, c + 8], [a, 24, c + 30], CLOTH);
                for e in [c + 8, c + 29] {
                    self.bar(y, [a - 12, 0, e], [a - 11, 23, e + 1], BEAM);
                }
                match self.rng.int(0, 3) {
                    0 => self.table(y, a + 19, c + 22),
                    1 => self.add(y, a + 20, 0, c + 22, Extra::Chest),
                    _ => {
                        for e in [8, 16, 28] {
                            let (x, z) = y.at(a + 30, c + e);
                            self.pot(x, f, z);
                        }
                        self.add(y, a + 14, 0, c + 20, Extra::Foe(None));
                    }
                }
                // Boxes to get up on the roof by.
                let (x, z) = y.at(a - 8, c + d1 - 6);
                self.crate_at(x, f, z, 12, CRATE);
                let (x, z) = y.at(a + 6, c - 8);
                self.crate_at(x, f, z, 12, CRATE);
                self.crate_at(x, f + 12, z, 10, BOX);
                self.heap(y, w / 5, d / 5, 12.0, 7.0, SAND);
                if self.rng.chance(0.5) {
                    let (x, z) = y.at(a + 12, c + 14);
                    self.lump(x, f + 34, z, [10.0, 6.0, 10.0], SAND, |o| o == AIR);
                } else {
                    self.prizes.push(y.v(a + 28, 34, c + 28));
                }
            }
            Colonnade => {
                for (a, c) in [(10, 10), (w - 10, 10), (10, d - 10), (w - 10, d - 10)] {
                    let (x, z) = y.at(a, c);
                    self.fill([x - 6, f, z - 6], [x + 6, f + 3, z + 6], MARBLE);
                    self.drum(x, z, f + 3, f + 44, 4.4, SANDROCK);
                    self.fill([x - 6, f + 44, z - 6], [x + 6, f + 48, z + 6], MARBLE);
                }
                self.bar(y, [3, 48, 3], [w - 3, 56, 17], SANDROCK);
                self.bar(y, [3, 48, d - 17], [w - 3, 56, d - 3], SANDROCK);
                self.bar(y, [ma - 6, 56, 3], [ma + 6, 61, d - 3], SANDROCK);
                self.heap(y, ma, mc, 12.0, 7.0, SAND);
                self.prizes.push(y.v(w - 12, 56, 10));
            }
            Sinkhole => {
                self.bar(y, [4, -10, 4], [w - 4, 0, d - 4], SANDROCK);
                self.bar(y, [6, -9, 6], [w - 6, -1, d - 6], QUICKSAND);
                self.bar(y, [6, -1, 6], [w - 6, 0, d - 6], AIR);
                for (a, c) in [(ma, mc), (16, d - 16), (w - 16, 16)] {
                    let (x, z) = y.at(a, c);
                    self.drum(x, z, f - 9, f, 7.0, SANDROCK);
                }
                self.add(y, ma, 0, mc, Extra::Chest);
            }
            _ => return false,
        }
        true
    }

    fn vent(&mut self, y: &Yard, a: i32, c: i32) {
        self.bar(y, [a - 6, -2, c - 6], [a + 6, 0, c + 6], IRON);
        self.add(y, a, 0, c, Extra::Gadget(Gadget::Vent, V3::UP));
    }

    /// Basin of water in the floor.
    fn trough(&mut self, y: &Yard, [a, c]: [i32; 2], [a1, c1]: [i32; 2]) {
        self.bar(y, [a, -9, c], [a1, 0, c1], STONE);
        self.bar(y, [a + 2, -8, c + 2], [a1 - 2, 0, c1 - 2], AIR);
        self.bar(y, [a + 2, -8, c + 2], [a1 - 2, -2, c1 - 2], WATER);
    }

    pub(super) fn table(&mut self, y: &Yard, a: i32, c: i32) {
        self.bar(y, [a - 7, 6, c - 9], [a + 7, 7, c + 9], WOOD);
        for (i, j) in [(-6, -8), (5, -8), (-6, 7), (5, 7)] {
            self.bar(y, [a + i, 0, c + j], [a + i + 1, 6, c + j + 1], BEAM);
        }
        for e in [-4, 4] {
            let (x, z) = y.at(a, c + e);
            self.pot(x, y.f + 7, z);
        }
    }

    fn cart(&mut self, y: &Yard, a: i32, c: i32) {
        self.bar(y, [a - 7, 2, c - 6], [a + 7, 11, c + 6], CRATE);
        self.bar(y, [a - 6, 3, c - 5], [a + 6, 11, c + 5], ORE);
        for (i, j) in [(-6, -6), (3, -6), (-6, 4), (3, 4)] {
            self.bar(y, [a + i, 1, c + j], [a + i + 3, 3, c + j + 2], BLOCK);
        }
    }

    /// One who was never let out, up on a chain.
    fn cage(&mut self, y: &Yard, a: i32, c: i32) {
        let up = self.rng.int(16, 34);
        self.bar(y, [a - 6, up, c - 6], [a + 6, up + 1, c + 6], IRON);
        self.bar(y, [a - 6, up + 17, c - 6], [a + 6, up + 18, c + 6], IRON);
        for t in [-6, -2, 1, 5] {
            for (i, j) in [(t, -6), (t, 5), (-6, t), (5, t)] {
                self.bar(y, [a + i, up, c + j], [a + i + 1, up + 17, c + j + 1], IRON);
            }
        }
        let (x, z) = y.at(a, c);
        self.lump(x, y.f + up + 1, z, [3.6, 3.0, 3.6], BONE, |o| o == AIR);
        let top = self.roof(x, y.f + up + 18, z);
        self.fill([x - 1, y.f + up + 18, z - 1], [x + 1, top + 2, z + 1], CHAIN);
    }

    fn shards(&mut self, y: &Yard, n: i32) {
        for _ in 0..n {
            let (x, z) = y.at(self.rng.int(5, y.w - 5), self.rng.int(5, y.d - 5));
            let up = self.rng.chance(0.5);
            let foot = if up { y.f - 2 } else { self.roof(x, y.f + 40, z) + 1 };
            let lean = self.rng.ball() * 0.6;
            let long = self.rng.between(12.0, 34.0);
            let d = v3(lean.x, if up { 1.0 } else { -1.0 }, lean.z).unit() * long;
            let a = v3(x as f32, foot as f32, z as f32);
            self.beam(a, a + d, long * 0.08, CRYSTAL);
        }
    }

    fn icicles(&mut self, y: &Yard, n: i32) {
        for _ in 0..n {
            let (x, z) = y.at(self.rng.int(5, y.w - 5), self.rng.int(5, y.d - 5));
            let top = self.roof(x, y.f + 40, z);
            let long = self.rng.int(14, 44).min(top - y.f - 34);
            let r = self.rng.between(2.5, 4.6);
            if long > 6 {
                self.fang(x, top + 1, z, r, -long, ICE);
            }
        }
    }

    /// Winding steps around a post. One goes round once in 48 cells.
    pub(super) fn helix(&mut self, cx: i32, cz: i32, r: f32, y0: i32, y1: i32, m: Mat, edge: Mat) {
        let n = r.ceil() as i32;
        for z in -n..=n {
            for x in -n..=n {
                let d = ((x * x + z * z) as f32).sqrt();
                if d > r {
                    continue;
                }
                if d < 4.0 {
                    self.fill([cx + x, y0, cz + z], [cx + x + 1, y1, cz + z + 1], edge);
                    continue;
                }
                let turn = ((z as f32).atan2(x as f32) / std::f32::consts::TAU).rem_euclid(1.0);
                for k in 0..4 {
                    let top = y0 + k * 48 + (turn * 16.0) as i32 * 3 + 1;
                    if top <= y1 {
                        self.fill([cx + x, (top - 4).max(y0), cz + z], [cx + x + 1, top, cz + z + 1], if d > r - 1.5 { edge } else { m });
                    }
                }
            }
        }
    }
}
