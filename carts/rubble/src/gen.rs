//! The dungeon: a floor is a grid of rooms joined into a maze, and a room is a
//! short list of shapes to paint. Chunks are painted from those lists when
//! they load, so a floor costs nothing until the player gets near it, and an
//! untouched chunk can be forgotten and painted again.

use crate::cells::*;

pub const ROOM_W: i32 = 256;
pub const ROOM_H: i32 = 192;
/// Where a room's floor starts, from its top.
pub const FLOOR: i32 = 160;
const CEIL: i32 = 20;
const WALL: i32 = 14;
/// The shaft that joins a room to the one above or below.
pub const SHAFT: (i32, i32) = (108, 148);
const DOOR_TOP: i32 = 120;

pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;

/// xorshift; floors must come out the same from the same seed.
#[derive(Clone)]
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Rng {
        Rng(hash(seed as i32, 0x5EED, 77) | 1)
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        self.0
    }
    /// In `lo..=hi`.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + ((self.next() >> 3) % (hi - lo + 1).max(1) as u32) as i32
    }
    pub fn chance(&mut self, percent: u32) -> bool {
        (self.next() >> 3) % 100 < percent
    }
}

pub fn hash(x: i32, y: i32, seed: u32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77) ^ seed.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 13)
}

/// Smooth 1D noise in 0..1, one bump about every `step` cells.
fn bumps(x: i32, step: i32, seed: u32) -> f32 {
    let (i, f) = (x.div_euclid(step), x.rem_euclid(step) as f32 / step as f32);
    let v = |i| (hash(i, 0, seed) & 1023) as f32 / 1023.0;
    let t = f * f * (3.0 - 2.0 * f);
    v(i) + (v(i + 1) - v(i)) * t
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Theme {
    Start,
    Hall,
    Cave,
    Dunes,
    Flooded,
    Forge,
    Crypt,
    Vault,
    Exit,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Prop {
    Crate,
    Barrel,
    Keg,
    Boulder,
    Urn,
    Chest,
    Coffin,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Foe {
    Slime,
    Skeleton,
    Bat,
    Imp,
    Brute,
    Warden,
}

/// Something to put in a room: position is the middle of its bottom edge.
#[derive(Clone, Copy, Debug)]
pub enum Thing {
    Prop(Prop),
    Foe(Foe),
    Torch,
    Potion,
}

#[derive(Clone, Copy, Debug)]
enum Op {
    Rect(i32, i32, i32, i32, Mat),
    /// Like `Rect`, but only over empty cells.
    Fill(i32, i32, i32, i32, Mat),
    Ellipse(i32, i32, i32, i32, Mat),
    /// Hollows out a cave with an uneven floor and ceiling.
    Cave(u32),
    /// A heap standing on y: middle, y, half width, height.
    Heap(i32, i32, i32, i32, Mat),
    /// A spike hanging from y: middle, y, half width, length.
    Spike(i32, i32, i32, i32, Mat),
}

#[derive(Clone, Debug)]
pub struct Room {
    pub x: i32,
    pub y: i32,
    pub doors: u8,
    pub theme: Theme,
    /// Rooms from the start.
    pub dist: i32,
    ops: Vec<Op>,
    /// Positions are in the world.
    pub things: Vec<(Thing, i32, i32)>,
}

pub struct Floor {
    pub depth: i32,
    pub seed: u32,
    pub w: i32,
    pub h: i32,
    pub rooms: Vec<Room>,
    pub start: usize,
    pub exit: usize,
}

impl Floor {
    pub fn new(seed: u32, depth: i32, last: bool) -> Floor {
        let mut r = Rng::new(seed ^ (depth as u32).wrapping_mul(0x1357_9BDF));
        let (w, h) = (r.range(4, 5) + (depth > 1) as i32, 3 + (depth > 2) as i32);
        let n = (w * h) as usize;
        let mut doors = vec![0u8; n];
        // A maze by random depth-first search, then a few loops.
        let start = r.range(0, w - 1) as usize;
        let mut seen = vec![false; n];
        seen[start] = true;
        let mut path = vec![start];
        let step = |i: usize, d: u8| -> Option<usize> {
            let (x, y) = (i as i32 % w, i as i32 / w);
            let (nx, ny) = match d {
                LEFT => (x - 1, y),
                RIGHT => (x + 1, y),
                UP => (x, y - 1),
                _ => (x, y + 1),
            };
            (nx >= 0 && ny >= 0 && nx < w && ny < h).then(|| (ny * w + nx) as usize)
        };
        let back = |d: u8| match d {
            LEFT => RIGHT,
            RIGHT => LEFT,
            UP => DOWN,
            _ => UP,
        };
        while let Some(&at) = path.last() {
            let open: Vec<(u8, usize)> = [LEFT, RIGHT, LEFT, RIGHT, UP, DOWN]
                .into_iter()
                .filter_map(|d| step(at, d).filter(|&n| !seen[n]).map(|n| (d, n)))
                .collect();
            if open.is_empty() {
                path.pop();
                continue;
            }
            let (d, to) = open[r.range(0, open.len() as i32 - 1) as usize];
            doors[at] |= d;
            doors[to] |= back(d);
            seen[to] = true;
            path.push(to);
        }
        for i in 0..n {
            for d in [RIGHT, DOWN] {
                if let Some(to) = step(i, d) {
                    if r.chance(if d == RIGHT { 25 } else { 12 }) {
                        doors[i] |= d;
                        doors[to] |= back(d);
                    }
                }
            }
        }
        // Distances from the start; the exit is as far as it gets.
        let mut dist = vec![i32::MAX; n];
        dist[start] = 0;
        let mut queue = vec![start];
        let mut i = 0;
        while i < queue.len() {
            let at = queue[i];
            i += 1;
            for d in [LEFT, RIGHT, UP, DOWN] {
                if doors[at] & d != 0 {
                    let to = step(at, d).unwrap();
                    if dist[to] == i32::MAX {
                        dist[to] = dist[at] + 1;
                        queue.push(to);
                    }
                }
            }
        }
        let exit = *queue.last().unwrap();
        // A dead end, if there is one, hides the vault.
        let vault = queue.iter().rev().copied().find(|&i| i != exit && i != start && doors[i].count_ones() == 1);
        let mut rooms = Vec::with_capacity(n);
        for i in 0..n {
            let theme = if i == start {
                Theme::Start
            } else if i == exit {
                Theme::Exit
            } else if Some(i) == vault {
                Theme::Vault
            } else {
                const COMMON: [Theme; 9] = [
                    Theme::Hall, Theme::Cave, Theme::Dunes, Theme::Hall, Theme::Flooded, Theme::Cave, Theme::Crypt, Theme::Forge, Theme::Forge,
                ];
                // Fire and bones wait further down.
                COMMON[r.range(0, (4 + depth * 2).min(8)) as usize]
            };
            let mut room = Room {
                x: i as i32 % w,
                y: i as i32 / w,
                doors: doors[i],
                theme,
                dist: dist[i],
                ops: Vec::new(),
                things: Vec::new(),
            };
            room.furnish(&mut Rng::new(seed ^ hash(i as i32, depth, 3)), depth, last);
            rooms.push(room);
        }
        Floor { depth, seed, w, h, rooms, start, exit }
    }

    pub fn room_at(&self, x: i32, y: i32) -> Option<usize> {
        let (rx, ry) = (x.div_euclid(ROOM_W), y.div_euclid(ROOM_H));
        (rx >= 0 && ry >= 0 && rx < self.w && ry < self.h).then(|| (ry * self.w + rx) as usize)
    }

    /// Chunks across and down.
    pub fn chunks(&self) -> (i32, i32) {
        (self.w * ROOM_W / CHUNK, self.h * ROOM_H / CHUNK)
    }

    /// Where the player arrives, and where the way down is: the middle of the
    /// bottom edge, in the world.
    pub fn start_pos(&self) -> (i32, i32) {
        let r = &self.rooms[self.start];
        (r.x * ROOM_W + 60, r.y * ROOM_H + FLOOR)
    }

    pub fn exit_pos(&self) -> (i32, i32) {
        let r = &self.rooms[self.exit];
        (r.x * ROOM_W + 196, r.y * ROOM_H + FLOOR)
    }

    /// Paints a chunk's materials.
    pub fn paint(&self, cx: i32, cy: i32) -> [Mat; (CHUNK * CHUNK) as usize] {
        let mut buf = [BEDROCK; (CHUNK * CHUNK) as usize];
        let (x0, y0) = (cx * CHUNK, cy * CHUNK);
        if let Some(i) = self.room_at(x0, y0) {
            let room = &self.rooms[i];
            buf.fill(ROCK);
            let (lx, ly) = (x0 - room.x * ROOM_W, y0 - room.y * ROOM_H);
            for op in &room.ops {
                op.paint(&mut buf, lx, ly);
            }
            // Nothing breaks out of the floor's outer edge.
            let (w, h) = (self.w * ROOM_W, self.h * ROOM_H);
            for y in 0..CHUNK {
                for x in 0..CHUNK {
                    let (wx, wy) = (x0 + x, y0 + y);
                    if wx < 5 || wy < 5 || wx >= w - 5 || wy >= h - 5 {
                        buf[(y * CHUNK + x) as usize] = BEDROCK;
                    }
                }
            }
        }
        buf
    }
}

/// The shade a cell starts with: this is what draws bricks, grain and strata.
pub fn shade(m: Mat, x: i32, y: i32) -> u8 {
    let speck = (hash(x, y, 1) & 3) as i32;
    let s = match m {
        BRICK => {
            let row = y.div_euclid(7);
            let bx = x + row * 7;
            if y.rem_euclid(7) == 0 || bx.rem_euclid(14) == 0 {
                speck / 2
            } else {
                let edge = (y.rem_euclid(7) == 1) as i32 * 3;
                6 + (hash(bx.div_euclid(14), row, 2) % 5) as i32 + speck / 2 + edge
            }
        }
        ROCK | BEDROCK => {
            let layer = (hash(x.div_euclid(5), (y + (hash(x.div_euclid(9), 0, 6) & 3) as i32).div_euclid(4), 5) % 8) as i32;
            2 + layer + speck
        }
        STONE => {
            let edge = x.rem_euclid(16) == 0 || y.rem_euclid(12) == 0;
            if edge { 4 + speck } else { 9 + speck }
        }
        WOOD | BEAM => 4 + (hash(0, y, 8) % 7) as i32 + speck,
        CHAIN => if (x + y / 2).rem_euclid(2) == 0 { 13 } else { 3 },
        GRATE => if y.rem_euclid(3) == 0 { 14 } else if x.rem_euclid(4) < 2 { 8 } else { 2 },
        MOSS => 3 + (hash(x, 0, 9) % 8) as i32 + speck,
        _ => (hash(x, y, 4) & 15) as i32,
    };
    s.clamp(0, 15) as u8
}

impl Op {
    fn paint(&self, buf: &mut [Mat; (CHUNK * CHUNK) as usize], lx: i32, ly: i32) {
        // Runs `f` over the part of a room-space box inside this chunk.
        let mut each = |x: i32, y: i32, w: i32, h: i32, f: &mut dyn FnMut(i32, i32, &mut Mat)| {
            for yy in (y - ly).max(0)..(y + h - ly).min(CHUNK) {
                for xx in (x - lx).max(0)..(x + w - lx).min(CHUNK) {
                    f(xx + lx, yy + ly, &mut buf[(yy * CHUNK + xx) as usize]);
                }
            }
        };
        match *self {
            Op::Rect(x, y, w, h, m) => each(x, y, w, h, &mut |_, _, c| *c = m),
            Op::Fill(x, y, w, h, m) => each(x, y, w, h, &mut |_, _, c| {
                if *c == EMPTY {
                    *c = m
                }
            }),
            Op::Ellipse(cx, cy, rx, ry, m) => each(cx - rx, cy - ry, rx * 2 + 1, ry * 2 + 1, &mut |x, y, c| {
                let (dx, dy) = ((x - cx) as f32 / rx as f32, (y - cy) as f32 / ry as f32);
                if dx * dx + dy * dy <= 1.0 {
                    *c = m
                }
            }),
            Op::Heap(mx, y, hw, h, m) => each(mx - hw, y - h, hw * 2, h, &mut |x, yy, c| {
                let t = (x - mx) as f32 / hw as f32;
                if *c == EMPTY && (y - yy) as f32 <= h as f32 * (1.0 - t * t) {
                    *c = m
                }
            }),
            Op::Spike(mx, y, hw, len, m) => each(mx - hw, y, hw * 2 + 1, len, &mut |x, yy, c| {
                if (x - mx).abs() * len <= hw * (len - (yy - y)) {
                    *c = m
                }
            }),
            Op::Cave(seed) => {
                // The floor stays level at the doors and under the shaft.
                let calm = |x: i32| {
                    let d = (x - WALL).min(ROOM_W - WALL - x).min((x - 128).abs() - 24);
                    (d as f32 / 24.0).clamp(0.0, 1.0)
                };
                for xx in 0..CHUNK {
                    let x = xx + lx;
                    if !(WALL..ROOM_W - WALL).contains(&x) {
                        continue;
                    }
                    let top = CEIL + (bumps(x, 22, seed) * 26.0 + bumps(x, 7, seed ^ 1) * 6.0) as i32;
                    let bottom = FLOOR - ((bumps(x, 30, seed ^ 2) * 24.0 + bumps(x, 9, seed ^ 3) * 5.0) * calm(x)) as i32;
                    for yy in 0..CHUNK {
                        let y = yy + ly;
                        let c = &mut buf[(yy * CHUNK + xx) as usize];
                        if y >= top && y < bottom {
                            *c = EMPTY;
                        } else if y >= bottom && y < bottom + 2 + (hash(x, 0, seed) & 1) as i32 {
                            *c = MOSS;
                        }
                    }
                }
            }
        }
    }
}

impl Room {
    fn put(&mut self, t: Thing, x: i32, y: i32) {
        self.things.push((t, self.x * ROOM_W + x, self.y * ROOM_H + y));
    }

    /// Draws up the room: walls, contents, and who lives in it.
    fn furnish(&mut self, r: &mut Rng, depth: i32, last: bool) {
        use Op::*;
        let inner = (WALL, CEIL, ROOM_W - 2 * WALL, FLOOR - CEIL);
        let cave = matches!(self.theme, Theme::Cave | Theme::Dunes) || (self.theme == Theme::Flooded && r.chance(50));
        if cave {
            self.ops.push(Cave(r.next()));
        } else {
            self.ops.push(Rect(WALL - 7, CEIL - 7, ROOM_W - 2 * WALL + 14, FLOOR - CEIL + 14, BRICK));
            self.ops.push(Rect(inner.0, inner.1, inner.2, inner.3, EMPTY));
        }
        // The two halves of the room, clear of the shaft in the middle.
        let halves = [(WALL + 4, 100), (156, ROOM_W - WALL - 4)];
        let boss = self.theme == Theme::Exit && last;
        match self.theme {
            Theme::Start => {
                self.put(Thing::Torch, 40, 112);
                self.put(Thing::Prop(Prop::Crate), 86, FLOOR);
                self.put(Thing::Prop(Prop::Crate), 88, FLOOR - 16);
                self.put(Thing::Prop(Prop::Urn), 200, FLOOR);
                self.gallery(r, 162, 60, 122);
            }
            Theme::Hall => {
                for (a, b) in halves {
                    if r.chance(75) {
                        let w = r.range(46, 70);
                        let x = r.range(a, (b - w).max(a));
                        let mut y = r.range(118, 126);
                        self.gallery(r, x, w, y);
                        if r.chance(40) {
                            // A second storey, one jump up.
                            self.ops.push(Fill(x + 8, y - 38, w - 16, 4, BEAM));
                            self.ops.push(Fill(x + 8, y - 38, 3, 38, BEAM));
                            self.ops.push(Fill(x + w - 11, y - 38, 3, 38, BEAM));
                            y -= 38;
                        }
                        let p = [Prop::Urn, Prop::Crate, Prop::Barrel][r.range(0, 2) as usize];
                        self.put(Thing::Prop(p), x + w / 2, y);
                    } else {
                        self.weight(r, r.clone().range(a + 14, b - 14));
                    }
                }
            }
            Theme::Cave => {
                for (a, b) in halves {
                    for _ in 0..r.range(1, 3) {
                        let x = r.range(a + 6, b - 6);
                        self.ops.push(Spike(x, CEIL - 2, r.range(4, 8), r.range(36, 66), ROCK));
                    }
                    if r.chance(50) {
                        let x = r.range(a + 8, b - 8);
                        self.ops.push(Ellipse(x, FLOOR - 4, r.range(3, 5), r.range(7, 12), CRYSTAL));
                    }
                    if r.chance(60) {
                        self.put(Thing::Prop(Prop::Boulder), r.range(a + 12, b - 12), FLOOR - 40);
                    }
                }
            }
            Theme::Dunes => {
                for (a, b) in halves {
                    self.ops.push(Heap((a + b) / 2 + r.range(-8, 8), FLOOR, r.range(34, 44), r.range(20, 38), SAND));
                }
                // A hopper of sand held shut by a board.
                let (a, b) = halves[r.range(0, 1) as usize];
                let x = r.range(a, b - 46);
                self.ops.push(Rect(x, 0, 46, 60, BRICK));
                self.ops.push(Rect(x + 4, 24, 38, 36, SAND));
                self.ops.push(Rect(x + 4, 57, 38, 3, BEAM));
            }
            Theme::Flooded => {
                for (a, b) in halves {
                    let (x, w) = (a + 10, b - a - 20);
                    self.ops.push(Rect(x, FLOOR - 40, w, 62, EMPTY));
                    self.ops.push(Rect(x, FLOOR + 3, w, 19, WATER));
                    if r.chance(60) {
                        self.put(Thing::Prop(Prop::Crate), x + w / 2, FLOOR - 6);
                    }
                }
            }
            Theme::Forge => {
                for (a, b) in halves {
                    if r.chance(75) {
                        let (x, w) = (a + 12, b - a - 24);
                        self.ops.push(Rect(x - 4, FLOOR, w + 8, 26, STONE));
                        self.ops.push(Rect(x, FLOOR, w, 20, EMPTY));
                        self.ops.push(Rect(x, FLOOR + 10, w, 10, LAVA));
                        self.ops.push(Rect(x - 5, FLOOR, w + 10, 3, BEAM));
                    } else {
                        self.put(Thing::Prop(Prop::Barrel), a + 24, FLOOR);
                        self.put(Thing::Prop(Prop::Barrel), a + 38, FLOOR);
                        self.put(Thing::Prop(Prop::Keg), a + 31, FLOOR - 17);
                    }
                    if r.chance(40) {
                        self.weight(r, (a + b) / 2);
                    }
                }
            }
            Theme::Crypt => {
                for (a, b) in halves {
                    self.put(Thing::Prop(Prop::Coffin), r.range(a + 20, b - 20), FLOOR);
                    self.ops.push(Heap(r.range(a + 14, b - 14), FLOOR, 12, 6, BONE));
                    if r.chance(60) {
                        self.ops.push(Rect(r.range(a + 4, b - 16), CEIL, 12, r.range(30, 60), STONE));
                    }
                }
            }
            Theme::Vault => {
                self.ops.push(Rect(56, FLOOR - 10, 40, 10, STONE));
                self.put(Thing::Prop(Prop::Chest), 76, FLOOR - 10);
                self.put(Thing::Prop(Prop::Urn), 180, FLOOR);
                self.put(Thing::Prop(Prop::Urn), 194, FLOOR);
                self.put(Thing::Potion, 214, FLOOR);
                self.weight(r, 76);
            }
            Theme::Exit => {
                self.ops.push(Rect(176, FLOOR, 40, 4, STONE));
                if !boss {
                    self.gallery(r, 24, 56, 122);
                }
            }
        }
        // Doors last, so nothing blocks them.
        if self.doors & LEFT != 0 {
            self.ops.push(Rect(0, DOOR_TOP - 4, WALL + 2, 4, STONE));
            self.ops.push(Rect(0, DOOR_TOP, WALL + 4, FLOOR - DOOR_TOP, EMPTY));
        }
        if self.doors & RIGHT != 0 {
            self.ops.push(Rect(ROOM_W - WALL - 2, DOOR_TOP - 4, WALL + 2, 4, STONE));
            self.ops.push(Rect(ROOM_W - WALL - 4, DOOR_TOP, WALL + 4, FLOOR - DOOR_TOP, EMPTY));
        }
        let (sx, sw) = (SHAFT.0, SHAFT.1 - SHAFT.0);
        if self.doors & UP != 0 {
            self.ops.push(Rect(sx, 0, sw, CEIL + 34, EMPTY));
            for i in 0..6 {
                self.ops.push(Rect(sx + 4, 16 + i * 24, sw - 8, 3, GRATE));
            }
        }
        if self.doors & DOWN != 0 {
            self.ops.push(Rect(sx, FLOOR, sw, ROOM_H - FLOOR, EMPTY));
            self.ops.push(Rect(sx, FLOOR, sw, 3, GRATE));
            self.ops.push(Rect(sx + 4, FLOOR + 24, sw - 8, 3, GRATE));
        }
        if self.theme != Theme::Start {
            self.put(Thing::Torch, r.range(26, 50), r.range(96, 112));
            self.put(Thing::Torch, r.range(206, 230), r.range(96, 112));
        }
        self.populate(r, depth, boss);
    }

    /// A wooden platform on posts.
    fn gallery(&mut self, r: &mut Rng, x: i32, w: i32, y: i32) {
        self.ops.push(Op::Fill(x, y, w, 4, BEAM));
        let posts = r.range(2, 3);
        for i in 0..posts {
            self.ops.push(Op::Fill(x + 4 + i * (w - 11) / (posts - 1), y, 3, FLOOR - y, BEAM));
        }
    }

    /// A block of stone hanging on a chain.
    fn weight(&mut self, r: &mut Rng, x: i32) {
        let len = r.range(20, 48);
        self.ops.push(Op::Fill(x - 1, CEIL - 4, 2, len + 5, CHAIN));
        self.ops.push(Op::Rect(x - 10, CEIL + len, 20, 14, STONE));
    }

    fn populate(&mut self, r: &mut Rng, depth: i32, boss: bool) {
        if boss {
            return self.put(Thing::Foe(Foe::Warden), 180, FLOOR);
        }
        let pool: &[Foe] = match self.theme {
            Theme::Start => return,
            Theme::Vault => &[Foe::Skeleton],
            Theme::Hall => &[Foe::Skeleton, Foe::Slime, Foe::Bat, Foe::Skeleton],
            Theme::Cave => &[Foe::Bat, Foe::Slime, Foe::Bat, Foe::Brute],
            Theme::Dunes => &[Foe::Slime, Foe::Skeleton, Foe::Bat],
            Theme::Flooded => &[Foe::Slime, Foe::Bat, Foe::Slime],
            Theme::Forge => &[Foe::Imp, Foe::Skeleton, Foe::Imp],
            Theme::Crypt => &[Foe::Skeleton, Foe::Skeleton, Foe::Brute],
            Theme::Exit => &[Foe::Skeleton, Foe::Imp, Foe::Skeleton],
        };
        let n = r.range(1, 2) + depth / 2 + (self.dist > 3) as i32;
        for _ in 0..n {
            let mut foe = pool[r.range(0, pool.len() as i32 - 1) as usize];
            if foe == Foe::Brute && depth < 2 {
                foe = Foe::Skeleton;
            }
            // Never right inside a door.
            let x = r.range(56, 200);
            let y = if foe == Foe::Bat { r.range(60, 90) } else { FLOOR - 34 };
            self.put(Thing::Foe(foe), x, y);
        }
        if self.theme == Theme::Exit {
            self.put(Thing::Foe(if depth < 2 { Foe::Skeleton } else { Foe::Brute }), 196, FLOOR - 4);
        }
        if r.chance(22) {
            self.put(Thing::Potion, r.range(40, 90), FLOOR - 30);
        }
    }
}

/// A prop's cells, row by row, with its width and height.
pub fn prop_cells(p: Prop, seed: u32) -> (i32, i32, Vec<u16>) {
    let (w, h) = match p {
        Prop::Crate => (16, 16),
        Prop::Barrel => (13, 17),
        Prop::Keg => (12, 12),
        Prop::Boulder => (21, 19),
        Prop::Urn => (10, 12),
        Prop::Chest => (20, 13),
        Prop::Coffin => (34, 13),
    };
    let mut out = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            let rim = x.min(w - 1 - x).min(y).min(h - 1 - y);
            let speck = (hash(x, y, seed) & 3) as i32;
            let (dx, dy) = ((2 * x + 1 - w) as f32 / w as f32, (2 * y + 1 - h) as f32 / h as f32);
            // How far the outline bulges at this height.
            let round = |k: f32| dx.abs() <= 1.0 - k * dy * dy;
            let (m, s) = match p {
                Prop::Crate => {
                    let cross = (x - y).abs() < 2 || (x + y - 15).abs() < 2;
                    (WOOD, if rim < 2 { 11 + speck } else if cross { 9 + speck } else { 3 + (y % 4 == 0) as i32 * -2 + speck })
                }
                Prop::Barrel if !round(0.25) => (EMPTY, 0),
                Prop::Barrel if rim < 2 || !round(0.45) => (WOOD, if y % 5 == 2 { 1 } else { 6 + (x % 4) * 2 }),
                Prop::Barrel => (OIL, speck * 3),
                Prop::Keg => {
                    if dx * dx + dy * dy > 1.05 { (EMPTY, 0) } else { (KEG, if y == 3 || y == 8 { 1 } else { 8 + speck + (x < 4) as i32 * 3 }) }
                }
                Prop::Boulder => {
                    let wobble = 0.9 + 0.12 * ((seed & 7) as f32 + dx * 3.0 + dy * 2.0).sin();
                    if dx * dx + dy * dy > wobble { (EMPTY, 0) } else { (STONE, 9 - ((dx + dy) * 4.0) as i32 + speck) }
                }
                Prop::Urn => {
                    let half = [3, 2, 3, 4, 5, 5, 5, 5, 5, 4, 4, 3][y as usize];
                    let d = if x < 5 { 5 - x } else { x - 4 };
                    if d > half { (EMPTY, 0) } else if d < half - 1 && y > 3 && y < 10 { (COIN, speck * 5) } else { (CLAY, 13 - x + (y == 5) as i32 * -5) }
                }
                Prop::Chest => {
                    if rim == 0 && (x == 0 || x == w - 1) && y == 0 { (EMPTY, 0) }
                    else if y == 5 || x == 3 || x == w - 4 { if rim == 0 || y == 5 { (WOOD, 1) } else { (WOOD, 2) } }
                    else if rim >= 2 && y > 5 { (COIN, speck * 5) }
                    else { (WOOD, 9 + speck) }
                }
                Prop::Coffin => {
                    if rim < 3 || y == 5 { (STONE, if y == 5 { 1 } else { 9 + speck + (y == 0) as i32 * 3 }) }
                    else if (x / 2 + y) % 3 == 0 { (BONE, 10 + speck) }
                    else { (STONE, speck) }
                }
            };
            out.push(if m == EMPTY { 0 } else { cell(m, s.clamp(0, 15) as u8) });
        }
    }
    (w, h, out)
}
