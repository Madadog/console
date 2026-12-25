//! What the floor of a room does to whoever stands on it: brambles in the
//! Fallows, vents in the Kiln, rifts in the Hollow, currents in the Silt.

use super::*;

pub const BRAMBLE: u8 = 1;
pub const VENT: u8 = 2;
pub const RIFT: u8 = 3;
/// A current running north, and one running south.
pub const NORTH: u8 = 4;
pub const SOUTH: u8 = 5;

/// How fast anything walks through brambles, and how hard a current pushes.
pub const BRAMBLE_SLOW: f32 = 0.62;
pub const CURRENT: f32 = 40.0;
/// A vent blows this often, after showing for this long, this wide.
const VENT_EVERY: f32 = 3.6;
const VENT_WARN: f32 = 0.9;
pub const VENT_R: f32 = 21.0;

/// What a room's floor holds. Half of the rooms with a fight in them get
/// something, mirrored like their pillars; the middle and the ways in from
/// the doors stay plain, and so does the first floor.
pub fn gen_ground(rng: &mut Rng, kind: RoomKind, depth: u32, tiles: &[u8; RW * RH]) -> [u8; RW * RH] {
    let mut g = [0u8; RW * RH];
    let fits = matches!(kind, RoomKind::Fight | RoomKind::Horde | RoomKind::Hunt | RoomKind::Trial);
    if !fits || depth < 2 || !rng.chance(0.55) {
        return g;
    }
    let plain = |x: i32, y: i32| {
        let mid = (11..=20).contains(&x) && (6..=13).contains(&y);
        let lane = (13..=18).contains(&x) && !(5..=14).contains(&y);
        let side = (8..=11).contains(&y) && !(5..=26).contains(&x);
        mid || lane || side
    };
    let open = |x: i32, y: i32| {
        (1..RW as i32 - 1).contains(&x) && (1..RH as i32 - 1).contains(&y) && !plain(x, y) && tiles[y as usize * RW + x as usize] == 0
    };
    let set = |g: &mut [u8; RW * RH], x: i32, y: i32, v: u8, across: u8| {
        g[y as usize * RW + x as usize] = v;
        g[y as usize * RW + RW - 1 - x as usize] = across;
    };
    let act = act_of(depth);
    match act {
        0 => {
            for _ in 0..rng.range(2, 4) {
                let (cx, cy) = (rng.range(3, 13), rng.range(3, RH as i32 - 3));
                let r = rng.span(1.5, 2.6);
                for y in cy - 3..=cy + 3 {
                    for x in cx - 3..=(cx + 3).min(RW as i32 / 2 - 1) {
                        let d = v2((x - cx) as f32, (y - cy) as f32).len();
                        if d <= r && open(x, y) {
                            set(&mut g, x, y, BRAMBLE, BRAMBLE);
                        }
                    }
                }
            }
        }
        1 | 2 => {
            // Single tiles, well apart: a few vents, or one pair of rifts.
            let (want, what) = if act == 1 { (rng.range(2, 5), VENT) } else { (1, RIFT) };
            let mut at: Vec<(i32, i32)> = Vec::new();
            for _ in 0..80 {
                if at.len() as i32 >= want {
                    break;
                }
                let (x, y) = (rng.range(2, if act == 1 { 13 } else { 9 }), rng.range(2, RH as i32 - 2));
                // Never on the straight way between the side doors.
                if open(x, y) && !(8..=11).contains(&y) && at.iter().all(|&(ox, oy)| (ox - x).abs() + (oy - y).abs() >= 5) {
                    at.push((x, y));
                    set(&mut g, x, y, what, what);
                }
            }
        }
        _ => {
            // Up one side of the room and down the other.
            let (a, b) = if rng.chance(0.5) { (NORTH, SOUTH) } else { (SOUTH, NORTH) };
            let (x0, w) = (rng.range(2, 8), rng.range(3, 5));
            for y in 1..RH as i32 - 1 {
                for x in x0..x0 + w {
                    if open(x, y) {
                        set(&mut g, x, y, a, b);
                    }
                }
            }
        }
    }
    g
}

impl Sim {
    /// What the floor is made of here.
    pub fn ground_at(&self, p: V2) -> u8 {
        let (tx, ty) = ((p.x / TILE) as usize, (p.y / TILE) as usize);
        if p.x >= 0.0 && p.y >= 0.0 && tx < RW && ty < RH {
            self.ground[ty * RW + tx]
        } else {
            0
        }
    }
    /// How well anything walks here: 1 on plain floor.
    pub fn footing(&self, p: V2) -> f32 {
        if self.ground_at(p) == BRAMBLE {
            BRAMBLE_SLOW
        } else {
            1.0
        }
    }
    /// Where the floor carries what stands here, in pixels a second.
    pub fn drift(&self, p: V2) -> V2 {
        match self.ground_at(p) {
            NORTH => v2(0.0, -CURRENT),
            SOUTH => v2(0.0, CURRENT),
            _ => V2::ZERO,
        }
    }

    /// Where a rift would set down whoever stepped here now.
    pub fn rift(&self, p: V2) -> Option<V2> {
        (self.ground_at(p) == RIFT && self.rift_cd <= 0.0).then(|| v2(RW as f32 * TILE - p.x, p.y))
    }

    /// Lay the floor of the room just entered.
    pub(super) fn lay_ground(&mut self, seed: u32, kind: RoomKind) {
        self.ground = gen_ground(&mut Rng::new(seed ^ 0x6A09_E667), kind, self.depth, &self.tiles);
        self.vents = (0..RW * RH)
            .filter(|&i| self.ground[i] == VENT)
            .map(|i| (tile_centre(i % RW, i / RW), 1.0 + ((i / RW * 7) % 5) as f32 * 0.6))
            .collect();
        self.rift_cd = 0.0;
    }

    /// Vents blow while there is a fight on, and burn whoever is in the way;
    /// a rift sets the player down across the room.
    pub(super) fn update_ground(&mut self, still: bool) {
        if self.phase == Phase::Fight && !still {
            let dmg = 11.0 * self.dmg_mult();
            for k in 0..self.vents.len() {
                self.vents[k].1 -= DT;
                if self.vents[k].1 <= 0.0 {
                    self.vents[k].1 = VENT_EVERY;
                    self.add_threat(self.vents[k].0, VENT_R, dmg, VENT_WARN, 0);
                    if let Some(b) = self.blasts.last_mut() {
                        b.scald = true;
                    }
                }
            }
        }
        let p = self.player.pos;
        if self.ground_at(p) == RIFT {
            let to = self.rift(p).filter(|_| self.player.rush.is_none() && self.player.dodge_t <= 0.0);
            if let Some(to) = to {
                self.player.pos = to;
                self.player.inv = self.player.inv.max(0.2);
                self.rift_cd = 2.0;
                self.events.push(Ev::Rift { from: p, to });
            }
            // It has to be stepped off before it takes you again.
            self.rift_cd = self.rift_cd.max(0.4);
        }
        self.rift_cd = (self.rift_cd - DT).max(0.0);
    }
}
