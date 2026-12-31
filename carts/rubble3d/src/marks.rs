//! What stands on the open land: the ways down, the waystone and the village,
//! and four places that each land has to itself.

use super::lands::{Ground, Lot, Mark};
use super::*;
use crate::atlas::Land;

/// A house: its middle, half of how wide and deep it is, how many storeys, and
/// which side its door is on (as `slab` counts them).
pub struct House {
    pub x: i32,
    pub z: i32,
    pub hx: i32,
    pub hz: i32,
    pub storeys: i32,
    pub door: usize,
    pub wall: Mat,
    pub roof: Mat,
}

/// From one floor of a house to the next.
pub const STOREY: i32 = 27;

/// The houses of the village, from its middle, before it is turned about: where
/// they are, how large, how many storeys, and the side their door is on.
const HOUSES: [([i32; 2], [i32; 2], i32, usize); 4] = [([-66, -44], [22, 18], 2, 2), ([4, -78], [20, 16], 1, 2), ([66, -30], [18, 23], 2, 3), ([-72, 38], [17, 20], 1, 1)];
/// And whatever else there is.
const WELL: [i32; 2] = [-30, 12];
const FOUNTAIN: [i32; 2] = [36, 40];
const STALL: [i32; 2] = [4, -46];
const ANVIL: [i32; 2] = [44, -52];
const BOARD: [i32; 2] = [22, 10];

/// Which way round the village is.
fn turn(l: &Lot) -> i32 {
    if hash(l.x, l.z, 5) & 1 == 0 { 1 } else { -1 }
}

/// Where each of the villagers lives: outside their door.
pub fn doorsteps(l: &Lot) -> Vec<V3> {
    let s = turn(l);
    let at = |x: i32, z: i32| v3((l.x + s * x) as f32, l.y as f32, (l.z + z) as f32);
    vec![at(BOARD[0] + 8, BOARD[1] + 6), at(ANVIL[0] - 10, ANVIL[1] + 8), at(-66, -14), at(-44, 38), at(4, -52)]
}

impl Mason<'_> {
    pub(super) fn mark(&mut self, g: &Ground, l: &Lot) {
        let (x, y, z) = (l.x, l.y, l.z);
        match l.what {
            Mark::Mouth => self.mouth(g.land, x, y, z),
            Mark::Stone => {
                self.drum(x, z, y - 3, y, 24.0, stone_of(g.land));
                self.waystone(x, y, z);
                for (dx, dz) in [(-20, -12), (20, -12)] {
                    self.fill([x + dx - 2, y - 2, z + dz - 2], [x + dx + 2, y + 9, z + dz + 2], stone_of(g.land));
                }
                self.lantern(x + 14, y, z + 16);
            }
            Mark::Village => self.village(l),
            Mark::Pool => match g.land {
                Land::Cinders => self.pond(x, y, z, 20, 7, LAVA, BASALT),
                Land::Mire => self.pond(x, y, z, 22, 8, QUICKSAND, CLAY),
                _ => {
                    self.pond(x, y, z, 22, 9, WATER, DIRT);
                    self.reeds(x, y, z, 23);
                }
            },
            Mark::Tarn => {
                // A frozen lake. Someone cut a hole in the ice, and dropped something.
                self.pond(x, y, z, 50, 12, WATER, ROCK);
                self.drum(x, z, y - 4, y - 1, 50.0, ICE);
                self.drum(x + 12, z - 8, y - 5, y, 7.0, AIR);
                self.drum(x + 12, z - 8, y - 12, y - 3, 7.0, WATER);
                self.extras.push((Extra::Chest, v3((x + 12) as f32, (y - 12) as f32, (z - 8) as f32)));
                self.stack(x + 24, y - 1, z - 10);
                self.lantern(x + 20, y - 1, z - 18);
            }
            Mark::Camp => {
                for (dx, dz) in [(-18, -6), (15, 12)] {
                    self.tent(x + dx, y, z + dz);
                }
                self.campfire(x, y, z);
                self.stack(x + 20, y, z - 14);
                self.barrel(x - 8, y, z + 20);
                self.extras.push((Extra::Stall(StallKind::Cache), v3(x as f32 - 2.0, y as f32, z as f32 - 24.0)));
                self.extras.push((Extra::Loot(Loot::Heart), v3(x as f32 + 15.0, y as f32 + 1.0, z as f32 + 12.0)));
            }
            Mark::Gorge => {
                // A split in the ground, with ledges all the way down and a bridge
                // that has seen better days.
                for t in -50i32..50 {
                    let w = 15 + (noise(v3(t as f32 * 0.09, 3.0, 0.0), self.seed) * 8.0) as i32 - (t.abs() - 36).max(0);
                    if w < 3 {
                        continue;
                    }
                    self.fill([x + t, y - 62, z - w - 3], [x + t + 1, y - 1, z + w + 3], ROCK);
                    for k in 0..5 {
                        let w = w - k;
                        self.fill([x + t, y - 58 + (4 - k) * 12 - if k == 0 { 0 } else { 2 }, z - w], [x + t + 1, y + 2, z + w], AIR);
                    }
                    self.fill([x + t, y - 58, z - w + 4], [x + t + 1, y + 2, z + w - 4], AIR);
                    self.fill([x + t, y - 61, z - w + 4], [x + t + 1, y - 58, z + w - 4], ICE);
                }
                self.steps(v3((x - 44) as f32, y as f32, z as f32), v3((x + 20) as f32, (y - 57) as f32, z as f32), 5, ROCK);
                for t in -20..20 {
                    if t % 7 != 3 {
                        self.fill([x + 26, y - 2, z + t], [x + 34, y - 1, z + t + 1], WOOD);
                    }
                }
                for dx in [26, 33] {
                    self.fill([x + dx, y - 3, z - 24], [x + dx + 1, y - 1, z + 24], BEAM);
                }
                self.extras.push((Extra::Chest, v3((x + 34) as f32, (y - 58) as f32, z as f32)));
                self.extras.push((Extra::Foe(None), v3((x + 24) as f32, (y - 57) as f32, z as f32)));
            }
            Mark::Watch => self.tower(x, y, z, 78, true),
            Mark::Crypt => {
                // A long grave: a door in its flank, and a stair down.
                self.lump(x, y, z, [42.0, 22.0, 22.0], TURF, |o| o == AIR);
                self.lump(x, y, z, [40.0, 20.0, 20.0], DIRT, |o| o == TURF);
                self.vault(x, y - 34, z, 34, 20, 26, STONE);
                self.fill([x - 44, y - 1, z - 8], [x - 18, y + 18, z + 8], STONE);
                self.fill([x - 46, y, z - 5], [x - 20, y + 15, z + 5], AIR);
                self.steps(v3((x - 34) as f32, y as f32, z as f32), v3((x + 2) as f32, (y - 34) as f32, z as f32), 5, STONE);
                for (k, t) in [(-14, -14), (14, -14), (-14, 14), (14, 14)].into_iter().enumerate() {
                    self.fill([x + 8 + t.0 - 8, y - 34, z + t.1 - 3], [x + 8 + t.0 + 6, y - 28, z + t.1 + 3], if k == 0 { MARBLE } else { STONE });
                }
                self.fill([x + 27, y - 24, z - 1], [x + 29, y - 18, z + 1], TORCH);
                self.extras.push((Extra::Chest, v3((x + 26) as f32, (y - 34) as f32, z as f32)));
                self.extras.push((Extra::Foe(None), v3((x + 12) as f32, (y - 34) as f32, z as f32)));
                self.extras.push((Extra::Foe(None), v3((x + 18) as f32, (y - 34) as f32, z as f32 + 8.0)));
            }
            Mark::Circle => {
                // A ring of stones, some with a lintel across, round an altar.
                for k in 0..10 {
                    let a = k as f32 * 0.6283;
                    let (sx, sz) = (x + (a.cos() * 34.0) as i32, z + (a.sin() * 34.0) as i32);
                    let tall = if k % 5 == 3 { 9 } else { 26 };
                    self.fill([sx - 3, y - 4, sz - 3], [sx + 3, y + tall, sz + 3], STONE);
                    if k % 5 < 2 {
                        let b = a + 0.6283;
                        let to = v3(x as f32 + b.cos() * 34.0, (y + 28) as f32, z as f32 + b.sin() * 34.0);
                        self.beam(v3(sx as f32, (y + 28) as f32, sz as f32), to, 2.4, STONE);
                    }
                }
                self.drum(x, z, y - 2, y, 14.0, STONE);
                self.extras.push((Extra::Stall(StallKind::Altar), v3(x as f32, y as f32, z as f32)));
            }
            Mark::Chapel => {
                // Without a roof. Its bell still hangs, and its vault is still shut.
                let (a, c) = (34, 18);
                self.fill([x - a, y - 2, z - c], [x + a, y, z + c], FLAG);
                for (dz, k) in [(-c, 0), (c - 3, 1)] {
                    for t in (-a..a).step_by(2) {
                        let tall = 14 + (noise(v3(t as f32 * 0.12, k as f32 * 9.0, 1.0), self.seed + 4) * 24.0) as i32;
                        self.fill([x + t, y, z + dz], [x + t + 2, y + tall, z + dz + 3], STONE);
                    }
                    for t in [-20, 0, 20] {
                        self.fill([x + t - 2, y + 8, z + dz], [x + t + 3, y + 22, z + dz + 3], AIR);
                    }
                }
                self.fill([x + a - 3, y, z - c], [x + a, y + 44, z + c], STONE);
                self.fill([x + a - 3, y + 26, z - 6], [x + a, y + 38, z + 6], AIR);
                self.fill([x + a - 2, y + 36, z - 1], [x + a - 1, y + 38, z + 1], CHAIN);
                self.drum(x + a - 2, z, y + 28, y + 36, 3.5, COPPER);
                self.vault(x, y - 32, z, 24, 14, 26, STONE);
                self.fill([x - 6, y - 3, z - 5], [x + 6, y, z + 5], WOOD);
                self.steps(v3((x + 6) as f32, (y - 3) as f32, z as f32), v3((x - 16) as f32, (y - 32) as f32, z as f32), 4, STONE);
                self.extras.push((Extra::Chest, v3((x - 20) as f32, (y - 32) as f32, z as f32 + 8.0)));
                self.extras.push((Extra::Foe(None), v3((x + 16) as f32, (y - 32) as f32, z as f32)));
                self.extras.push((Extra::Loot(Loot::Coins(9)), v3((x + 24) as f32, y as f32 + 1.0, z as f32)));
            }
            Mark::Graves => {
                for k in 0..12 {
                    let (gx, gz) = (x - 33 + k % 4 * 20, z - 22 + k / 4 * 22);
                    if k == 6 {
                        // One of them is open.
                        self.fill([gx - 4, y - 10, gz - 7], [gx + 4, y, gz + 7], AIR);
                        self.extras.push((Extra::Chest, v3(gx as f32, (y - 10) as f32, gz as f32)));
                    } else {
                        self.lump(gx, y - 1, gz + 2, [4.0, 3.0, 7.0], DIRT, |o| o == AIR);
                    }
                    self.fill([gx - 3, y - 2, gz - 9], [gx + 3, y + 8, gz - 7], STONE);
                }
                self.bare(x + 34, y, z - 30);
                self.extras.push((Extra::Foe(None), v3(x as f32 + 10.0, y as f32, z as f32 + 34.0)));
            }
            Mark::Hut => {
                // Up on stilts, with a fire going.
                for (a, c) in [(-15, -13), (15, -13), (-15, 13), (15, 13)] {
                    self.fill([x + a - 1, y - 5, z + c - 1], [x + a + 1, y + 20, z + c + 1], BEAM);
                }
                self.house(&House { x, z, hx: 17, hz: 15, storeys: 1, door: 0, wall: WOOD, roof: THATCH }, y + 20);
                self.steps(v3((x + 4) as f32, y as f32, (z - 42) as f32), v3((x + 4) as f32, (y + 20) as f32, (z - 15) as f32), 4, WOOD);
                self.extras.push((Extra::Stall(StallKind::Cache), v3(x as f32 - 7.0, (y + 20) as f32, z as f32 + 7.0)));
            }
            Mark::Toadstools => {
                // As high as houses, one leading up to the next.
                for (k, (dx, dz)) in [(-30, 0), (-12, -20), (12, -12), (24, 12), (0, 20)].into_iter().enumerate() {
                    let high = 11 + k as i32 * 11;
                    self.mushroom(x + dx, y, z + dz, high, 13.0, if k % 2 == 0 { FUNGUS } else { GLOWCAP });
                    if k == 4 {
                        let top = self.turf(x + dx, z + dz, y + high + 20);
                        self.extras.push((Extra::Chest, v3((x + dx) as f32, top as f32, (z + dz) as f32)));
                    }
                }
                self.extras.push((Extra::Foe(None), v3(x as f32, y as f32, z as f32)));
            }
            Mark::Fallen => {
                // A giant that fell long ago, and is hollow. One walks through it, or over.
                let (a, b) = (v3((x - 44) as f32, (y + 11) as f32, (z - 10) as f32), v3((x + 40) as f32, (y + 10) as f32, (z + 12) as f32));
                self.beam(a, b, 13.0, TRUNK);
                self.beam(a - (b - a).unit() * 6.0, b + (b - a).unit() * 6.0, 10.0, AIR);
                self.lump(x - 46, y + 6, z - 11, [5.0, 14.0, 14.0], TRUNK, |o| o == AIR);
                self.beam(a, a - v3(2.0, 0.0, 0.0), 9.0, AIR);
                for t in [-20, 4, 22] {
                    self.mushroom(x + t, y + 1, z + t / 4 + 5, 5, 3.0, GLOWCAP);
                }
                self.extras.push((Extra::Chest, v3(x as f32, y as f32 + 1.0, z as f32 + 1.0)));
                self.extras.push((Extra::Foe(None), v3(x as f32 - 22.0, y as f32 + 1.0, z as f32 - 4.0)));
            }
            Mark::Den => {
                // The oldest tree of the wood, and what lives between its roots.
                self.vault(x, y - 28, z, 20, 20, 20, DIRT);
                self.trunk_of(x, y, z, 92, 11.0);
                for k in 0..7 {
                    let a = k as f32 * 0.9;
                    let from = v3(x as f32, (y + 12) as f32, z as f32);
                    self.beam(from, v3(x as f32 + a.cos() * 26.0, (y - 3) as f32, z as f32 + a.sin() * 26.0), 2.5, TRUNK);
                    let up = v3(x as f32, (y + 58 + k * 5) as f32, z as f32);
                    let to = up + v3(a.cos() * 24.0, 10.0, a.sin() * 24.0);
                    self.beam(up, to, 2.0, TRUNK);
                    self.lump(to.x as i32, to.y as i32, to.z as i32, [13.0, 7.0, 13.0], PINE, |o| o == AIR);
                }
                self.lump(x, y + 94, z, [22.0, 12.0, 22.0], LEAF, |o| o == AIR);
                self.steps(v3((x - 32) as f32, y as f32, (z + 9) as f32), v3((x - 4) as f32, (y - 28) as f32, (z + 9) as f32), 4, DIRT);
                self.extras.push((Extra::Chest, v3((x + 12) as f32, (y - 28) as f32, z as f32 - 8.0)));
                for d in [-1.0, 1.0] {
                    self.extras.push((Extra::Foe(None), v3((x + 6) as f32, (y - 28) as f32, z as f32 + 8.0 * d)));
                }
            }
            Mark::Mill => {
                // Its sails stand still; up under the cap is the miller's hoard.
                self.tower(x, y, z, 58, false);
                let hub = v3(x as f32, (y + 48) as f32, (z - 19) as f32);
                self.beam(hub + v3(0.0, 0.0, 8.0), hub, 1.5, BEAM);
                for k in 0..4 {
                    let a = k as f32 * 1.5708 + 0.5;
                    let d = v3(a.cos(), a.sin(), 0.0);
                    let side = v3(-a.sin(), a.cos(), 0.0);
                    self.beam(hub, hub + d * 34.0, 0.9, BEAM);
                    for t in 8..34 {
                        for w in 1..7 {
                            let p = cell(hub + d * t as f32 + side * w as f32);
                            self.put(p[0], p[1], p[2], CLOTH);
                        }
                    }
                }
            }
            Mark::Farm => {
                self.house(&House { x: x - 22, z: z - 26, hx: 24, hz: 16, storeys: 1, door: 2, wall: WOOD, roof: THATCH }, y);
                for k in 0..7 {
                    let gx = x + 8 + k * 6;
                    self.fill([gx, y - 1, z - 4], [gx + 3, y + 1, z + 34], DIRT);
                    for t in 0..12 {
                        let gz = z - 3 + t * 3;
                        let tall = self.rng.int(5, 9);
                        self.fill([gx + 1, y + 1, gz], [gx + 2, y + 1 + tall, gz + 1], REED);
                    }
                }
                // A scarecrow.
                self.fill([x + 25, y, z + 15], [x + 26, y + 16, z + 16], BEAM);
                self.fill([x + 20, y + 10, z + 15], [x + 31, y + 11, z + 16], BEAM);
                self.fill([x + 23, y + 7, z + 14], [x + 28, y + 13, z + 17], CLOTH);
                self.fill([x + 24, y + 13, z + 14], [x + 27, y + 16, z + 17], THATCH);
                for (dx, dz) in [(-36, 6), (-26, 14), (-40, 20)] {
                    self.fill([x + dx - 5, y, z + dz - 4], [x + dx + 5, y + 8, z + dz + 4], THATCH);
                }
                self.stack(x - 12, y, z + 20);
                self.extras.push((Extra::Chest, v3((x - 38) as f32, y as f32, (z - 30) as f32)));
            }
            Mark::Brook => {
                // Water across, with a hump of a bridge over it.
                for t in -46i32..46 {
                    let c = ((t as f32 * 0.09).sin() * 6.0) as i32;
                    let w = 9 - (t.abs() - 38).max(0);
                    if w > 0 {
                        self.fill([x + t, y - 9, z + c - w - 2], [x + t + 1, y - 1, z + c + w + 2], DIRT);
                        self.fill([x + t, y - 7, z + c - w], [x + t + 1, y, z + c + w], AIR);
                        self.fill([x + t, y - 7, z + c - w], [x + t + 1, y - 2, z + c + w], WATER);
                    }
                }
                for t in -20..21 {
                    let up = (7.0 * (1.0 - (t as f32 / 20.0).powi(2))) as i32;
                    self.fill([x - 7, y - 3 + up, z + t], [x + 7, y + up, z + t + 1], STONE);
                    for dx in [-8, 7] {
                        self.fill([x + dx, y - 3 + up, z + t], [x + dx + 1, y + up + 4, z + t + 1], STONE);
                    }
                }
                self.reeds(x - 24, y, z + 6, 12);
                self.oak(x + 28, y, z - 26);
                self.extras.push((Extra::Tool, v3(x as f32 + 28.0, y as f32 + 1.0, z as f32 + 24.0)));
            }
            Mark::Wreck => {
                // A river boat that the mud has got: her deck slopes, and there is
                // water in the hold.
                self.pond(x, y, z, 44, 9, QUICKSAND, CLAY);
                for t in -34..34 {
                    let w = (13.0 * (1.0 - (t as f32 / 36.0).powi(4))) as i32;
                    let tilt = t / 7;
                    let deck = y + 6 + tilt;
                    self.fill([x + t, y - 9 + tilt, z - w], [x + t + 1, deck + 4, z + w], WOOD);
                    self.fill([x + t, y - 6 + tilt, z - w + 2], [x + t + 1, deck - 1, z + w - 2], AIR);
                    self.fill([x + t, y - 6 + tilt, z - w + 2], [x + t + 1, y - 1, z + w - 2], WATER);
                    self.fill([x + t, deck, z - w + 1], [x + t + 1, deck + 4, z + w - 1], AIR);
                }
                self.fill([x - 6, y, z - 5], [x + 6, y + 12, z + 5], AIR);
                self.beam(v3((x + 12) as f32, y as f32, z as f32), v3((x + 24) as f32, (y + 46) as f32, (z + 6) as f32), 1.6, BEAM);
                self.beam(v3((x + 16) as f32, (y + 34) as f32, (z - 9) as f32), v3((x + 24) as f32, (y + 36) as f32, (z + 18) as f32), 0.8, BEAM);
                for t in -8..18 {
                    self.fill([x + 20, y + 20, z + t], [x + 21, y + 34, z + t + 1], CLOTH);
                }
                self.extras.push((Extra::Chest, v3((x + 26) as f32, (y + 10) as f32, z as f32)));
                self.fill([x - 3, y - 4, z - 46], [x + 3, y, z - 12], WOOD);
            }
            Mark::Boards => {
                // A walk of boards over deep mud, with a hut halfway.
                self.pond(x, y, z, 46, 14, QUICKSAND, CLAY);
                for (a, b) in [([x - 48, z - 4], [x + 48, z + 4]), ([x - 4, z - 48], [x + 4, z + 48])] {
                    self.fill([a[0], y + 1, a[1]], [b[0], y + 3, b[1]], WOOD);
                }
                for t in [-40, -26, -13, 13, 26, 40] {
                    for d in [-4, 3] {
                        self.fill([x + t, y - 15, z + d], [x + t + 1, y + 1, z + d + 1], BEAM);
                        self.fill([x + d, y - 15, z + t], [x + d + 1, y + 1, z + t + 1], BEAM);
                    }
                }
                self.fill([x - 14, y - 15, z - 14], [x + 14, y + 1, z + 14], CLAY);
                self.fill([x - 15, y + 1, z - 15], [x + 15, y + 3, z + 15], WOOD);
                for (a, c) in [(-14, -14), (12, -14), (-14, 12), (12, 12)] {
                    self.fill([x + a, y + 3, z + c], [x + a + 2, y + 24, z + c + 2], BEAM);
                }
                self.gable(x, y + 24, z, 17, 17, THATCH);
                self.fill([x - 1, y + 17, z - 1], [x + 1, y + 24, z + 1], CHAIN);
                self.fill([x - 2, y + 14, z - 2], [x + 2, y + 17, z + 2], TORCH);
                self.extras.push((Extra::Stall(StallKind::Shop), v3(x as f32, (y + 3) as f32, (z + 7) as f32)));
            }
            Mark::Drowned => {
                // A hall that sank. Its arches still show; the rest is under the
                // mud, and half full of water.
                self.vault(x, y - 40, z, 38, 24, 36, STONE);
                self.fill([x - 38, y - 40, z - 24], [x + 38, y - 34, z + 24], WATER);
                for t in [-28, -10, 10, 28] {
                    for d in [-20, 20] {
                        self.fill([x + t - 3, y - 40, z + d - 3], [x + t + 3, y + 14, z + d + 3], STONE);
                    }
                    self.fill([x + t - 3, y + 11, z - 20], [x + t + 3, y + 16, z + 20], STONE);
                }
                self.fill([x - 7, y - 6, z - 8], [x + 7, y + 2, z + 8], AIR);
                self.steps(v3((x - 14) as f32, y as f32, z as f32), v3((x + 24) as f32, (y - 36) as f32, z as f32), 5, STONE);
                self.fill([x - 34, y - 34, z - 8], [x - 22, y - 32, z + 8], STONE);
                self.fill([x - 34, y - 40, z - 8], [x - 22, y - 34, z + 8], STONE);
                self.extras.push((Extra::Chest, v3((x - 28) as f32, (y - 32) as f32, z as f32)));
                self.fill([x - 37, y - 20, z - 1], [x - 35, y - 15, z + 1], TORCH);
            }
            Mark::Oasis => {
                self.drum(x, z, y - 3, y, 56.0, TURF);
                self.pond(x, y, z, 28, 10, WATER, DIRT);
                self.reeds(x, y, z, 29);
                for (dx, dz) in [(-38, 6), (-24, -34), (34, -20), (22, 36), (-14, 42)] {
                    self.palm(x + dx, y, z + dz);
                }
                self.extras.push((Extra::Spring, v3((x + 42) as f32, y as f32, (z + 12) as f32)));
                self.fountain(x + 42, y, z + 12);
            }
            Mark::Temple => {
                // Pillars that hold nothing up any more, and a chamber that the
                // sand has not found.
                self.fill([x - 44, y - 3, z - 26], [x + 44, y, z + 26], SANDROCK);
                for (k, t) in [-36, -18, 0, 18, 36].into_iter().enumerate() {
                    for d in [-20, 20] {
                        let tall = if k < 3 { 40 } else { self.rng.int(12, 36) };
                        self.drum(x + t, z + d, y, y + tall, 4.0, SANDROCK);
                        self.fill([x + t - 5, y + tall, z + d - 5], [x + t + 5, y + tall + 3, z + d + 5], SANDROCK);
                    }
                }
                self.fill([x - 42, y + 43, z - 26], [x + 6, y + 48, z + 26], SANDROCK);
                self.vault(x, y - 38, z, 30, 20, 28, SANDROCK);
                self.fill([x + 14, y - 11, z - 6], [x + 34, y, z + 6], AIR);
                self.steps(v3((x + 34) as f32, y as f32, z as f32), v3((x - 4) as f32, (y - 38) as f32, z as f32), 5, SANDROCK);
                for d in [-13, 13] {
                    self.fill([x - 24, y - 38, z + d - 3], [x - 10, y - 31, z + d + 3], MARBLE);
                }
                self.lump(x - 24, y - 38, z, [6.0, 4.0, 6.0], GOLD, |o| o == AIR);
                self.fill([x - 29, y - 24, z - 1], [x - 27, y - 19, z + 1], TORCH);
                self.extras.push((Extra::Chest, v3((x - 16) as f32, (y - 38) as f32, z as f32)));
                self.extras.push((Extra::Foe(None), v3((x + 18) as f32, (y - 38) as f32, z as f32 + 12.0)));
            }
            Mark::Ribs => {
                // Of something that would have been longer than a street.
                for k in 0..7 {
                    let t = -36 + k * 12;
                    let r = 24.0 - (k as f32 - 3.0).powi(2) * 1.4;
                    for s in 0..18 {
                        let a = s as f32 / 18.0 * 2.5 - 0.2;
                        let at = |a: f32, d: f32| v3((x + t) as f32, y as f32 + a.sin() * r * 1.2 - 2.0, z as f32 + a.cos() * r * d);
                        for d in [-1.0, 1.0] {
                            if a < 1.45 || k % 3 != 1 {
                                self.beam(at(a.min(1.5), d), at((a + 0.14).min(1.55), d), 1.6, BONE);
                            }
                        }
                    }
                }
                self.beam(v3((x - 42) as f32, (y + 26) as f32, z as f32), v3((x + 42) as f32, (y + 22) as f32, z as f32), 2.2, BONE);
                self.lump(x + 40, y + 8, z, [11.0, 10.0, 9.0], BONE, |_| true);
                self.lump(x + 46, y + 7, z, [6.0, 4.0, 6.0], AIR, |_| true);
                self.extras.push((Extra::Chest, v3(x as f32, y as f32, z as f32)));
                self.extras.push((Extra::Foe(None), v3(x as f32 - 18.0, y as f32, z as f32 + 6.0)));
            }
            Mark::Caravan => {
                for (a, c) in [(-20, -12), (18, -12), (-20, 10), (18, 10)] {
                    self.fill([x + a, y, z + c], [x + a + 2, y + 24, z + c + 2], BEAM);
                }
                for t in 0..42 {
                    self.fill([x - 22 + t, y + 24 + (t % 6 < 3) as i32, z - 14], [x - 21 + t, y + 25 + (t % 6 < 3) as i32, z + 14], CLOTH);
                }
                self.lantern(x + 26, y, z + 16);
                self.campfire(x, y, z + 26);
                for (dx, dz) in [(-28, 20), (-30, 6), (28, -8)] {
                    self.stack(x + dx, y, z + dz);
                }
                self.pot(x - 14, y, z + 6);
                self.extras.push((Extra::Stall(StallKind::Shop), v3(x as f32, y as f32, z as f32 - 2.0)));
            }
            Mark::Causeway => {
                // A lake of fire, with stones across it.
                self.pond(x, y, z, 50, 9, LAVA, BASALT);
                for k in 0..9 {
                    let t = -46 + k * 12;
                    let d = ((k as f32 * 1.7).sin() * 10.0) as i32;
                    self.drum(x + t.min(46), z + d, y - 9, y + if k % 3 == 1 { 3 } else { 1 }, 5.6, OBSIDIAN);
                }
                self.drum(x + 6, z + 28, y - 9, y + 2, 10.0, BASALT);
                self.drum(x + 4, z + 15, y - 9, y + 1, 4.5, OBSIDIAN);
                self.extras.push((Extra::Chest, v3((x + 6) as f32, (y + 2) as f32, (z + 28) as f32)));
            }
            Mark::Spire => {
                // Of black glass. It can be climbed; and something glows in it.
                for k in 0..9 {
                    let (a, r) = (k as f32 * 0.8, 24.0 - k as f32 * 2.2);
                    self.drum(x + (a.cos() * 3.0) as i32, z + (a.sin() * 3.0) as i32, y - 5 + k * 9, y + 4 + k * 9, r, if k % 2 == 0 { OBSIDIAN } else { BASALT });
                }
                for k in 0..32 {
                    let (a, up) = (k as f32 * 0.34, k * 5 / 2);
                    let r = 24.0 - up as f32 / 9.0 * 2.2 + 2.0;
                    self.drum(x + (a.cos() * r) as i32, z + (a.sin() * r) as i32, y - 3 + up, y + up + 1, 5.0, BASALT);
                }
                self.lump(x, y + 80, z, [4.0, 9.0, 4.0], CRYSTAL, |_| true);
                self.lump(x, y + 30, z, [7.0, 14.0, 7.0], CRYSTAL, |_| true);
                self.extras.push((Extra::Loot(Loot::Coins(16)), v3(x as f32 + 7.0, (y + 78) as f32, z as f32)));
                self.extras.push((Extra::Loot(Loot::Heart), v3(x as f32 - 7.0, (y + 78) as f32, z as f32)));
            }
            Mark::Mine => {
                // A winding frame, a shaft, and a gallery that was never emptied.
                self.vault(x, y - 46, z, 36, 12, 18, BASALT);
                self.vault(x, y - 46, z, 10, 34, 18, BASALT);
                self.fill([x - 7, y - 30, z - 7], [x + 7, y + 1, z + 7], AIR);
                for (a, c) in [(-9, -9), (8, -9), (-9, 8), (8, 8)] {
                    self.beam(v3((x + a * 2) as f32, y as f32, (z + c * 2) as f32), v3((x + a / 4) as f32, (y + 40) as f32, (z + c / 4) as f32), 1.3, BEAM);
                }
                self.fill([x - 3, y + 38, z - 1], [x + 3, y + 44, z + 1], IRON);
                self.fill([x, y - 20, z], [x + 1, y + 38, z + 1], CHAIN);
                self.fill([x - 5, y - 24, z - 5], [x + 5, y - 22, z + 5], WOOD);
                self.steps(v3((x + 6) as f32, y as f32, (z - 34) as f32), v3((x + 6) as f32, (y - 46) as f32, (z + 14) as f32), 4, BASALT);
                for (dx, dz) in [(-34, 6), (-30, -8), (33, 3)] {
                    self.lump(x + dx, y - 42, z + dz, [6.0, 6.0, 5.0], ORE, |o| o != AIR);
                }
                self.fill([x - 20, y - 33, z - 11], [x - 18, y - 28, z - 9], TORCH);
                self.keg(x + 22, y - 46, z - 5);
                self.extras.push((Extra::Chest, v3((x - 28) as f32, (y - 46) as f32, z as f32)));
                self.extras.push((Extra::Foe(None), v3((x + 26) as f32, (y - 46) as f32, z as f32 + 3.0)));
            }
            Mark::Smithy => {
                // Built where the fire was free.
                self.house(&House { x, z, hx: 22, hz: 18, storeys: 1, door: 2, wall: BASALT, roof: OBSIDIAN }, y);
                self.fill([x - 18, y - 4, z - 14], [x - 6, y + 4, z - 6], BASALT);
                self.fill([x - 16, y - 3, z - 13], [x - 8, y + 4, z - 7], AIR);
                self.fill([x - 16, y - 3, z - 13], [x - 8, y + 3, z - 7], LAVA);
                self.fill([x + 6, y, z - 8], [x + 9, y + 5, z - 5], BEAM);
                self.fill([x + 4, y + 5, z - 8], [x + 11, y + 8, z - 5], IRON);
                self.extras.push((Extra::Stall(StallKind::Armory), v3(x as f32 + 14.0, y as f32, z as f32 + 8.0)));
            }
        }
    }

    // ------------------------------------------------------------- the ways down

    fn mouth(&mut self, l: Land, x: i32, y: i32, z: i32) {
        let r = PIT + 3.0;
        let stone = stone_of(l);
        // Lined all the way, so that nothing runs in.
        self.drum(x, z, 1, y, r + 1.0, if y > 40 { ROCK } else { stone });
        self.drum(x, z, y - 5, y + 1, r + 2.0, stone);
        let posts = |m: &mut Self, high: i32, wood: Mat| {
            for (a, c) in [(-20, -20), (18, -20), (-20, 18), (18, 18)] {
                m.fill([x + a, y - 3, z + c], [x + a + 2, y + high, z + c + 2], wood);
            }
        };
        match l {
            Land::Peaks => {
                // A frame of timber over a hole in the snow, with a wheel for the ropes.
                for (a, c) in [(-20, -20), (18, -20), (-20, 18), (18, 18)] {
                    self.beam(v3((x + a) as f32, y as f32, (z + c) as f32), v3((x + a / 5) as f32, (y + 44) as f32, (z + c / 5) as f32), 1.4, BEAM);
                }
                self.drum(x, z, y + 40, y + 44, 5.0, IRON);
                self.fill([x - 1, y + 6, z - 1], [x + 1, y + 40, z + 1], CHAIN);
            }
            Land::Barrows => {
                self.lump(x, y, z, [34.0, 26.0, 34.0], DIRT, |o| o == AIR);
                self.lump(x, y, z, [35.0, 27.0, 35.0], TURF, |o| o == AIR);
                self.lump(x, y, z, [27.0, 20.0, 27.0], AIR, |_| true);
                self.drum(x, z, y - 5, y, 27.0, STONE);
                for s in [-1, 1] {
                    self.fill([(x + s * 20).min(x + s * 40), y, z - 9], [(x + s * 20).max(x + s * 40), y + 19, z + 9], STONE);
                    self.fill([(x + s * 18).min(x + s * 42), y, z - 6], [(x + s * 18).max(x + s * 42), y + 16, z + 6], AIR);
                }
            }
            Land::Wood => {
                // A tree so old that there is room inside.
                self.drum(x, z, y - 5, y + 62, 27.0, TRUNK);
                self.drum(x, z, y, y + 54, 22.0, AIR);
                for s in [-1, 1] {
                    self.fill([(x + s * 18).min(x + s * 32), y, z - 9], [(x + s * 18).max(x + s * 32), y + 24, z + 9], AIR);
                }
                for k in 0..6 {
                    let a = k as f32 * 1.05 + 0.4;
                    self.beam(v3(x as f32 + a.cos() * 24.0, (y + 12) as f32, z as f32 + a.sin() * 24.0), v3(x as f32 + a.cos() * 36.0, (y - 3) as f32, z as f32 + a.sin() * 36.0), 3.0, TRUNK);
                    self.lump(x + (a.cos() * 24.0) as i32, y + 68, z + (a.sin() * 24.0) as i32, [18.0, 10.0, 18.0], PINE, |o| o == AIR);
                }
                self.lump(x, y + 78, z, [26.0, 12.0, 26.0], LEAF, |o| o == AIR);
            }
            Land::Vale => {
                // A ring of stones under a roof: nobody has drawn water here for long.
                for k in 0..24 {
                    let a = k as f32 * 0.2618;
                    if k % 6 > 1 {
                        self.drum(x + (a.cos() * 18.5) as i32, z + (a.sin() * 18.5) as i32, y, y + 5, 2.4, STONE);
                    }
                }
                posts(self, 30, BEAM);
                self.gable(x, y + 30, z, 24, 24, THATCH);
            }
            Land::Mire => {
                for k in 0..3 {
                    self.drum(x, z, y - 5, y + 1 + k, 26.0 - k as f32 * 3.0, STONE);
                }
                posts(self, 32, STONE);
                self.fill([x - 22, y + 32, z - 22], [x + 22, y + 36, z - 16], STONE);
                self.fill([x - 22, y + 32, z + 16], [x + 8, y + 36, z + 22], STONE);
            }
            Land::Dunes => {
                for (s, tall) in [(-1, 40), (1, 40)] {
                    self.fill([x + s * 24 - 5, y - 4, z - 22], [x + s * 24 + 5, y + tall, z - 12], SANDROCK);
                }
                self.fill([x - 30, y + 40, z - 23], [x + 30, y + 47, z - 11], SANDROCK);
                self.fill([x - 26, y - 4, z + 18], [x + 26, y + 18, z + 24], SANDROCK);
                self.lump(x - 24, y, z + 14, [10.0, 6.0, 10.0], SAND, |o| o == AIR);
            }
            Land::Cinders => {
                // A cone of cinders that split open and went out: almost.
                for k in 0..11 {
                    self.drum(x, z, y - 3 + k * 2, y - 1 + k * 2, 35.0 - k as f32 * 1.4, BASALT);
                }
                self.drum(x, z, y, y + 24, 19.5, AIR);
                for s in [-1, 1] {
                    self.fill([(x + s * 14).min(x + s * 38), y, z - 9], [(x + s * 14).max(x + s * 38), y + 24, z + 9], AIR);
                }
                self.fill([x - 9, y - 1, z - 27], [x - 7, y + 14, z - 18], EMBER);
            }
        }
        for (a, c) in [(-24, -24), (24, 24)] {
            self.lantern(x + a, y, z + c);
        }
    }

    // -------------------------------------------------------------- pieces of it

    fn waystone(&mut self, x: i32, y: i32, z: i32) {
        self.drum(x, z, y - 3, y, 11.0, STONE);
        self.extras.push((Extra::Stall(StallKind::Waystone), v3(x as f32, y as f32, z as f32)));
    }

    /// A post with a light on it.
    pub(super) fn lantern(&mut self, x: i32, y: i32, z: i32) {
        self.fill([x - 1, y - 3, z - 1], [x + 1, y + 17, z + 1], BEAM);
        self.fill([x - 2, y + 17, z - 2], [x + 2, y + 18, z + 2], IRON);
        self.fill([x - 1, y + 18, z - 1], [x + 1, y + 21, z + 1], TORCH);
        self.fill([x - 2, y + 21, z - 2], [x + 2, y + 22, z + 2], IRON);
    }

    fn pond(&mut self, x: i32, y: i32, z: i32, r: i32, deep: i32, m: Mat, lining: Mat) {
        for k in 0..=deep + 2 {
            let t = k as f32 / (deep + 2) as f32;
            self.drum(x, z, y - 1 - k, y - k, (r + 2) as f32 * (1.0 - t * t).sqrt().max(0.2) + 1.0, lining);
        }
        for k in 0..deep {
            let t = k as f32 / deep as f32;
            self.drum(x, z, y - 1 - k, y - k, r as f32 * (1.0 - t * t).sqrt(), if k == 0 { AIR } else { m });
        }
    }

    fn reeds(&mut self, x: i32, y: i32, z: i32, r: i32) {
        for k in 0..r * 2 {
            let a = k as f32 * 2.399;
            let r = r as f32 + (k % 4) as f32;
            let (rx, rz) = (x + (a.cos() * r) as i32, z + (a.sin() * r) as i32);
            if firm(self.at(rx, y - 1, rz)) && self.at(rx, y, rz) == AIR {
                let tall = self.rng.int(4, 10);
                self.fill([rx, y, rz], [rx + 1, y + tall, rz + 1], REED);
            }
        }
    }

    /// Steps from one place to another, that high or low: `half` to either side,
    /// and with room to walk over them.
    fn steps(&mut self, a: V3, b: V3, half: i32, m: Mat) {
        let along_x = (a.x - b.x).abs() > (a.z - b.z).abs();
        let n = if along_x { (a.x - b.x).abs() } else { (a.z - b.z).abs() } as i32;
        for k in 0..=n {
            let p = a.mix(b, k as f32 / n.max(1) as f32);
            let c = cell(p);
            let (lo, hi) = if along_x { ([c[0], 0, c[2] - half], [c[0] + 1, 0, c[2] + half]) } else { ([c[0] - half, 0, c[2]], [c[0] + half, 0, c[2] + 1]) };
            self.fill([lo[0], c[1] - 3, lo[2]], [hi[0], c[1], hi[2]], m);
            self.fill([lo[0], c[1], lo[2]], [hi[0], c[1] + 17, hi[2]], AIR);
        }
    }

    /// A chamber in the ground: half its size, and how high it is.
    fn vault(&mut self, x: i32, f: i32, z: i32, hx: i32, hz: i32, h: i32, m: Mat) {
        for (lo, hi) in [([x - hx - 3, f - 3, z - hz - 3], [x + hx + 3, f, z + hz + 3]), ([x - hx - 3, f + h, z - hz - 3], [x + hx + 3, f + h + 3, z + hz + 3]), ([x - hx - 3, f, z - hz - 3], [x - hx, f + h, z + hz + 3]), ([x + hx, f, z - hz - 3], [x + hx + 3, f + h, z + hz + 3]), ([x - hx, f, z - hz - 3], [x + hx, f + h, z - hz]), ([x - hx, f, z + hz], [x + hx, f + h, z + hz + 3])] {
            // Not across one that is there already.
            for y in lo[1]..hi[1] {
                for z in lo[2]..hi[2] {
                    for x in lo[0]..hi[0] {
                        if self.at(x, y, z) != AIR || y >= f + h {
                            self.put(x, y, z, m);
                        }
                    }
                }
            }
        }
        self.fill([x - hx, f, z - hz], [x + hx, f + h, z + hz], AIR);
    }

    fn tent(&mut self, x: i32, y: i32, z: i32) {
        for k in 0..13 {
            for s in [-1, 1] {
                let a = x + s * (13 - k) - (s < 0) as i32;
                self.fill([a, y + k, z - 11], [a + 2, y + k + 2, z + 11], CLOTH);
            }
        }
        for e in [-10, 9] {
            self.fill([x, y, z + e], [x + 1, y + 15, z + e + 1], BEAM);
        }
    }

    fn campfire(&mut self, x: i32, y: i32, z: i32) {
        for k in 0..8 {
            let a = k as f32 * 0.785;
            self.lump(x + (a.cos() * 5.0) as i32, y, z + (a.sin() * 5.0) as i32, [1.8, 1.8, 1.8], STONE, |o| o == AIR);
        }
        self.fill([x - 3, y, z - 1], [x + 3, y + 2, z + 1], BEAM);
        self.fill([x - 1, y, z - 3], [x + 1, y + 2, z + 3], BEAM);
        self.fill([x - 1, y + 2, z - 1], [x + 1, y + 5, z + 1], TORCH);
    }

    fn fountain(&mut self, x: i32, y: i32, z: i32) {
        self.drum(x, z, y - 3, y + 4, 9.0, STONE);
        self.drum(x, z, y, y + 4, 7.0, AIR);
        self.drum(x, z, y, y + 3, 7.0, WATER);
        self.drum(x, z, y, y + 11, 1.6, STONE);
        self.drum(x, z, y + 10, y + 12, 3.4, STONE);
    }

    /// A roof with two slopes, over so much to either side.
    pub(super) fn gable(&mut self, x: i32, y: i32, z: i32, hx: i32, hz: i32, m: Mat) {
        // Its ridge goes along the longer side.
        let (long, short) = if hx >= hz { (hx, hz) } else { (hz, hx) };
        for k in 0..=short + 2 {
            let up = k * 4 / 5;
            for s in [-1, 1] {
                let d = s * (short + 2 - k);
                let (a, b) = (d.min(d + 1), d.max(d + 1));
                if hx >= hz { self.fill([x - long - 2, y + up, z + a], [x + long + 2, y + up + 3, z + b], m) } else { self.fill([x + a, y + up, z - long - 2], [x + b, y + up + 3, z + long + 2], m) }
            }
        }
    }

    fn trunk_of(&mut self, x: i32, y: i32, z: i32, tall: i32, r: f32) {
        for k in 0..tall {
            self.drum(x, z, y - 5 + k, y - 4 + k, r * (1.0 - 0.45 * k as f32 / tall as f32), TRUNK);
        }
    }

    /// A round tower with stairs up the inside of it.
    fn tower(&mut self, x: i32, y: i32, z: i32, tall: i32, broken: bool) {
        let (r, m) = (19.0, if broken { STONE } else { DAUB });
        self.drum(x, z, y - 5, y, r + 1.5, STONE);
        self.drum(x, z, y, y + tall, r, m);
        self.drum(x, z, y, y + 12, r + 1.0, STONE);
        self.drum(x, z, y, y + tall - 3, r - 3.0, AIR);
        self.fill([x - 6, y, z - 22], [x + 6, y + 20, z - 12], AIR);
        let n = (tall - 3) / 2;
        for k in 0..n {
            let a = k as f32 * 0.26 + 1.2;
            for t in 9..16 {
                let (sx, sz) = (x + (a.cos() * t as f32) as i32, z + (a.sin() * t as f32) as i32);
                self.fill([sx - 1, y + k * 2 - 2, sz - 1], [sx + 2, y + k * 2 + 1, sz + 2], if broken { STONE } else { WOOD });
            }
        }
        // Out at the top, where the stairs end.
        let a = n as f32 * 0.26 + 1.2;
        self.drum(x, z, y + tall - 3, y + tall, r - 3.0, WOOD);
        for k in 0..5 {
            let a = a - k as f32 * 0.26;
            self.drum(x + (a.cos() * 12.0) as i32, z + (a.sin() * 12.0) as i32, y + tall - 6, y + tall + 1, 5.0, AIR);
        }
        for up in [30, 48] {
            if up < tall - 10 {
                self.fill([x + 14, y + up, z - 3], [x + 21, y + up + 8, z + 3], AIR);
                self.fill([x - 21, y + up, z - 3], [x - 14, y + up + 8, z + 3], AIR);
            }
        }
        self.fill([x - 16, y + 18, z - 1], [x - 14, y + 23, z + 1], TORCH);
        if broken {
            // What is left of the storey above.
            for k in 0..26 {
                let a = k as f32 * 0.2417;
                let up = 5 + (noise(v3(k as f32 * 0.4, 2.0, 0.0), self.seed) * 16.0) as i32;
                self.drum(x + (a.cos() * 17.0) as i32, z + (a.sin() * 17.0) as i32, y + tall, y + tall + up, 2.4, STONE);
            }
        } else {
            for k in 0..12 {
                self.drum(x, z, y + tall + 18 + k * 2, y + tall + 20 + k * 2, r + 2.0 - k as f32 * 1.8, THATCH);
            }
            for k in 0..8 {
                let a = k as f32 * 0.785;
                self.fill([x + (a.cos() * 17.0) as i32 - 1, y + tall, z + (a.sin() * 17.0) as i32 - 1], [x + (a.cos() * 17.0) as i32 + 1, y + tall + 18, z + (a.sin() * 17.0) as i32 + 1], BEAM);
            }
        }
        self.extras.push((Extra::Chest, v3(x as f32 - 3.0, (y + tall) as f32, z as f32 - 2.0)));
    }

    /// Four walls, a door, windows, floors and a roof.
    pub(super) fn house(&mut self, h: &House, y: i32) {
        let (x, z, hx, hz) = (h.x, h.z, h.hx, h.hz);
        let high = h.storeys * STOREY;
        self.fill([x - hx - 1, y - 4, z - hz - 1], [x + hx + 1, y - 1, z + hz + 1], STONE);
        self.fill([x - hx, y - 1, z - hz], [x + hx, y + high, z + hz], h.wall);
        self.fill([x - hx, y - 1, z - hz], [x + hx, y + 3, z + hz], if h.wall == WOOD { BEAM } else { STONE });
        self.fill([x - hx + 2, y - 1, z - hz + 2], [x + hx - 2, y, z + hz - 2], WOOD);
        self.fill([x - hx + 2, y, z - hz + 2], [x + hx - 2, y + high, z + hz - 2], AIR);
        // Posts at the corners, and a beam all round at each storey.
        for (a, c) in [(-hx, -hz), (hx - 2, -hz), (-hx, hz - 2), (hx - 2, hz - 2)] {
            self.fill([x + a, y, z + c], [x + a + 2, y + high, z + c + 2], BEAM);
        }
        let p = Place { kind: Hall, theme: Hall, cx: x, cz: z, f: y, hx, hz, h: high, cave: false, well: false, rare: None };
        for s in 0..h.storeys {
            let up = y + s * STOREY;
            for side in 0..4 {
                let long = if side % 2 == 0 { hx } else { hz };
                self.slab(&p, side, [-long, long], [0, 2], [up + STOREY - 2, up + STOREY], BEAM);
                for t in [-long * 11 / 20, long * 11 / 20] {
                    if self.rng.chance(0.75) {
                        self.slab(&p, side, [t - 3, t + 3], [0, 2], [up + 9, up + 16], GLASS);
                    }
                }
            }
            if s > 0 {
                self.fill([x - hx + 2, up - 2, z - hz + 2], [x + hx - 2, up, z + hz - 2], WOOD);
            }
        }
        for s in 1..h.storeys {
            // Stairs along the wall across from the door, and what they need above
            // them.
            let up = y + (s - 1) * STOREY;
            let side = (h.door + 2) % 4;
            let long = if side % 2 == 0 { hx } else { hz };
            let n = (2 * long - 8).min(STOREY);
            for k in 0..n {
                let t = -long + 4 + k;
                let top = up + (k + 1) * STOREY / n;
                self.slab(&p, side, [t, t + 1], [2, 10], [up + STOREY - 2, up + STOREY], AIR);
                self.slab(&p, side, [t, t + 1], [2, 10], [(top - 4).max(up), top], WOOD);
            }
        }
        self.slab(&p, h.door, [-5, 5], [-1, 3], [y, y + 19], AIR);
        self.slab(&p, h.door, [-7, -5], [-1, 2], [y, y + 21], BEAM);
        self.slab(&p, h.door, [5, 7], [-1, 2], [y, y + 21], BEAM);
        self.slab(&p, h.door, [-7, 7], [-1, 2], [y + 19, y + 21], BEAM);
        self.gable(x, y + high, z, hx, hz, h.roof);
        // Its ends are walled up to the ridge.
        let (along_x, short) = (hx >= hz, hx.min(hz));
        for k in 0..short {
            let up = k * 4 / 5;
            for e in 0..2 {
                let side = if along_x { 1 + e * 2 } else { e * 2 };
                self.slab(&p, side, [-(short - k), short - k], [0, 2], [y + high + up, y + high + up + 1], h.wall);
            }
        }
        // A lamp from the ceiling, and what people have.
        for s in 0..h.storeys {
            let up = y + s * STOREY;
            self.fill([x - 1, up + 19, z - 1], [x + 1, up + 22, z + 1], TORCH);
            self.fill([x, up + 22, z], [x + 1, up + STOREY - 2 + (hx.min(hz) * 4 / 5) * (s + 1 == h.storeys) as i32, z + 1], CHAIN);
        }
        let side = (h.door + 1) % 4;
        let long = if side % 2 == 0 { hx } else { hz };
        self.slab(&p, side, [-long + 4, -long + 14], [2, 6], [y, y + 16], SHELF);
        self.slab(&p, side, [long - 14, long - 4], [2, 9], [y, y + 4], BEAM);
        self.slab(&p, side, [long - 14, long - 4], [2, 9], [y + 4, y + 5], CLOTH);
        let q = (h.door + 3) % 4;
        let (px, pz) = match q {
            0 => (x - 6, z - hz + 7),
            1 => (x + hx - 7, z - 6),
            2 => (x + 6, z + hz - 7),
            _ => (x - hx + 7, z + 6),
        };
        self.pot(px, y, pz);
    }

    /// A few houses round a square with a well, a stall, a smithy and a fountain.
    fn village(&mut self, l: &Lot) {
        let (s, y) = (turn(l), l.y);
        let at = |[x, z]: [i32; 2]| (l.x + s * x, l.z + z);
        // Trodden ground.
        for z in l.z - 90..l.z + 70 {
            for x in l.x - 95..l.x + 95 {
                let d = ((x - l.x) as f32 / 92.0).powi(2) + ((z - l.z + 12) as f32 / 74.0).powi(2);
                if d + noise(v3(x as f32, 0.0, z as f32) * 0.07, self.seed) * 0.5 < 1.0 {
                    self.put(x, y - 1, z, DIRT);
                }
            }
        }
        let looks = [(DAUB, THATCH), (WOOD, THATCH), (STONE, WOOD), (DAUB, WOOD)];
        for ((mid, size, storeys, door), (wall, roof)) in HOUSES.into_iter().zip(looks) {
            let (x, z) = at(mid);
            let door = if s < 0 && door % 2 == 1 { (door + 2) % 4 } else { door };
            self.house(&House { x, z, hx: size[0], hz: size[1], storeys, door, wall, roof }, y);
        }
        // The well: a ring of stones round deep water, with a roof on two posts.
        let (x, z) = at(WELL);
        self.drum(x, z, y - 26, y + 5, 9.0, STONE);
        self.drum(x, z, y - 24, y + 5, 6.0, AIR);
        self.drum(x, z, y - 24, y - 8, 6.0, WATER);
        for d in [-8, 7] {
            self.fill([x + d, y + 5, z - 1], [x + d + 1, y + 22, z + 1], BEAM);
        }
        self.gable(x, y + 22, z, 10, 8, THATCH);
        self.waystone(l.x, y, l.z);
        let (x, z) = at(FOUNTAIN);
        self.fountain(x, y, z);
        self.extras.push((Extra::Spring, v3(x as f32, y as f32, z as f32)));
        let (x, z) = at(STALL);
        self.extras.push((Extra::Stall(StallKind::Shop), v3(x as f32 - 26.0, y as f32, z as f32 + 4.0)));
        // Bram's anvil, under a roof of its own.
        let (x, z) = at(ANVIL);
        self.fill([x - 2, y, z - 2], [x + 2, y + 5, z + 2], BEAM);
        self.fill([x - 4, y + 5, z - 2], [x + 4, y + 8, z + 2], IRON);
        for (a, c) in [(-13, -10), (12, -10), (-13, 9), (12, 9)] {
            self.fill([x + a, y, z + c], [x + a + 1, y + 22, z + c + 1], BEAM);
        }
        self.gable(x, y + 22, z, 13, 10, WOOD);
        self.fill([x + s * 9 - 3, y, z - 8], [x + s * 9 + 3, y + 6, z - 2], STONE);
        self.fill([x + s * 9 - 2, y + 5, z - 7], [x + s * 9 + 2, y + 7, z - 3], TORCH);
        // The board with the jobs.
        let (x, z) = at(BOARD);
        for d in [-6, 5] {
            self.fill([x + d, y - 3, z], [x + d + 1, y + 16, z + 1], BEAM);
        }
        self.fill([x - 6, y + 6, z], [x + 6, y + 15, z + 1], WOOD);
        for (a, up) in [(-4, 8), (0, 10), (3, 7)] {
            self.fill([x + a, y + up, z - 1], [x + a + 2, y + up + 3, z], DAUB);
        }
        for (dx, dz) in [(-16, -20), (18, -24), (-48, 22), (60, 18), (6, 34), (84, -6)] {
            let (x, z) = at([dx, dz]);
            self.lantern(x, y, z);
        }
        for (dx, dz) in [(-90, -10), (86, 40), (-20, 74), (40, 78)] {
            let (x, z) = at([dx, dz]);
            self.oak(x, y, z);
        }
        // A fence along the back.
        for k in 0..18 {
            let a = 0.5 + k as f32 * 0.12;
            let (x, z) = (l.x + (a.cos() * 100.0) as i32, l.z + (a.sin() * 88.0) as i32);
            self.fill([x, y - 2, z], [x + 1, y + 9, z + 1], BEAM);
            let b = a + 0.12;
            let to = v3(l.x as f32 + b.cos() * 100.0, 0.0, l.z as f32 + b.sin() * 88.0);
            if k < 17 && k != 8 {
                for up in [4.0, 7.0] {
                    self.beam(v3(x as f32, y as f32 + up, z as f32), to + V3::UP * (y as f32 + up), 0.4, WOOD);
                }
            }
        }
        for (dx, dz) in [(-34, -26), (30, -80), (50, 6)] {
            let (x, z) = at([dx, dz]);
            self.stack(x, y, z);
        }
    }
}

/// What the stones of a land are.
fn stone_of(l: Land) -> Mat {
    match l {
        Land::Dunes => SANDROCK,
        Land::Cinders => BASALT,
        _ => STONE,
    }
}
