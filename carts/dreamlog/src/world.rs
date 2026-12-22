//! The places: six dreams, the stairwell that joins them, the flat and the
//! hall outside it. Each dream is drawn up from a small chart of rooms and
//! the links between them, and a link can be shut by something that one of
//! the six abilities gets past.

pub const TS: f32 = 16.0;

pub const SHEARS: u8 = 1;
pub const STRIDE: u8 = 2;
pub const LAMP: u8 = 4;
pub const FLOAT: u8 = 8;
pub const EMBER: u8 = 16;
pub const HUSH: u8 = 32;
pub const ALL: u8 = 63;

pub const HUB: usize = 0;
pub const APT: usize = 7;
pub const HALL: usize = 8;

pub const NAMES: [&str; 9] = [
    "THE STAIRWELL",
    "THE ALLOTMENT",
    "THE TERMINUS",
    "THE STACKS",
    "THE BATHS",
    "THE FOUNDRY",
    "THE HILL",
    "FLAT 4C",
    "THE THRESHOLD",
];
pub const ABILITIES: [&str; 6] = ["SHEARS", "STRIDE", "LAMP", "FLOAT", "EMBER", "HUSH"];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Void,
    Floor,
    Wall,
    Gap,
    Bramble,
    Dark,
    Water,
    Ice,
    Grate,
}

impl Tile {
    /// The abilities it takes to get past this tile; `None` if nothing does.
    pub fn needs(self) -> Option<u8> {
        match self {
            Tile::Void | Tile::Wall => None,
            Tile::Floor => Some(0),
            Tile::Gap => Some(STRIDE),
            Tile::Bramble => Some(SHEARS),
            Tile::Dark => Some(LAMP),
            Tile::Water => Some(FLOAT),
            Tile::Ice => Some(EMBER),
            Tile::Grate => Some(HUSH),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Gives ability 0..6.
    Shrine(u8),
    /// Keepsake 0..6: one more heart.
    Keepsake(u8),
    /// A way through to another area.
    Portal(usize),
    /// A line of text that shows when you stand near.
    Echo(u8),
    /// Where sleep sets you down, and where you can wake from.
    Landing,
    Bed,
    Desk,
    Door,
    Window,
    Clock,
    Radio,
    Plant,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Thing {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FoeKind {
    Moth,
    Lunger,
    Spitter,
    Guardian,
    Door,
}

#[derive(Clone)]
pub struct Map {
    pub w: usize,
    pub h: usize,
    pub t: Vec<Tile>,
}

impl Map {
    pub fn new(w: usize, h: usize) -> Map {
        Map { w, h, t: vec![Tile::Void; w * h] }
    }
    pub fn get(&self, x: i32, y: i32) -> Tile {
        if x < 0 || y < 0 || x >= self.w as i32 || y >= self.h as i32 {
            Tile::Void
        } else {
            self.t[y as usize * self.w + x as usize]
        }
    }
    pub fn set(&mut self, x: i32, y: i32, t: Tile) {
        if x >= 0 && y >= 0 && x < self.w as i32 && y < self.h as i32 {
            self.t[y as usize * self.w + x as usize] = t;
        }
    }
    /// The tile under a point in pixels.
    pub fn at(&self, x: f32, y: f32) -> Tile {
        self.get((x / TS).floor() as i32, (y / TS).floor() as i32)
    }
    /// Turn the void that touches anything into wall.
    fn wall_in(&mut self) {
        let old = self.clone();
        for y in 0..self.h as i32 {
            for x in 0..self.w as i32 {
                if old.get(x, y) != Tile::Void {
                    continue;
                }
                let near = (-1..=1).any(|dy| (-1..=1).any(|dx| old.get(x + dx, y + dy) != Tile::Void));
                if near {
                    self.set(x, y, Tile::Wall);
                }
            }
        }
    }
    /// Shortest way over tiles that `abil` can pass, by 4-way steps.
    pub fn path(&self, from: (i32, i32), to: (i32, i32), abil: u8) -> Option<Vec<(i32, i32)>> {
        let ok = |x, y| self.get(x, y).needs().is_some_and(|n| n & abil == n);
        let idx = |x: i32, y: i32| y as usize * self.w + x as usize;
        if !ok(from.0, from.1) || !ok(to.0, to.1) {
            return None;
        }
        let mut prev = vec![usize::MAX; self.w * self.h];
        let mut q = std::collections::VecDeque::new();
        prev[idx(from.0, from.1)] = idx(from.0, from.1);
        q.push_back(from);
        while let Some((x, y)) = q.pop_front() {
            if (x, y) == to {
                let mut out = vec![to];
                let mut i = idx(x, y);
                while prev[i] != i {
                    i = prev[i];
                    out.push(((i % self.w) as i32, (i / self.w) as i32));
                }
                out.reverse();
                return Some(out);
            }
            for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (nx, ny) = (x + dx, y + dy);
                if ok(nx, ny) && prev[idx(nx, ny)] == usize::MAX {
                    prev[idx(nx, ny)] = idx(x, y);
                    q.push_back((nx, ny));
                }
            }
        }
        None
    }
}

pub struct Rng(pub u32);

impl Rng {
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x
    }
    /// `lo..hi`.
    pub fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo).max(1) as u32) as i32
    }
    pub fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
}

pub struct Built {
    pub map: Map,
    pub things: Vec<Thing>,
    pub spawns: Vec<(FoeKind, f32, f32)>,
    pub start: (f32, f32),
}

/// The charts. Rooms sit on a 4x3 grid at the even columns of the even
/// rows; the characters between them are the links.
///
/// Rooms: `o` a room with foes in it, `q` a quiet one, `e` a quiet one with
/// an echo, `S` the shrine, `K` a keepsake, `Z` the landing, a digit the way
/// through to that area.
///
/// Links: `-` and `|` open, `b` brambles, `g` a gap, `d` dark, `w` water,
/// `i` ice, `h` a grate.
pub const CHARTS: [[&str; 5]; 7] = [
    ["1-2-3  ", "| | |  ", "Z-e-q  ", "| | |  ", "6-5-4  "],
    ["Kwo-S  ", "  |    ", "0-e-ob2", "  |    ", "6he-o  "],
    ["1-o-ebS", "| |    ", "0 qgo-3", "  |    ", "Kdo-e  "],
    ["2-e-oiK", "| g    ", "0 o-ebS", "  |    ", "4do-o  "],
    ["3-o-edS", "| |    ", "0 o-ohK", "  g    ", "5wo-e  "],
    ["4-o-ewo", "|   | d", "0 Kho S", "    |  ", "6io-e  "],
    ["5-o-eio", "|   g |", "0 Kwo S", "    |  ", "1ho-e  "],
];

const CELL: i32 = 16;

fn link_tile(ch: u8) -> (Tile, Option<(Tile, i32)>) {
    // (what the whole passage is made of, a band across its middle and how deep)
    match ch {
        b'b' => (Tile::Floor, Some((Tile::Bramble, 3))),
        b'g' => (Tile::Floor, Some((Tile::Gap, 2))),
        b'i' => (Tile::Floor, Some((Tile::Ice, 2))),
        b'h' => (Tile::Floor, Some((Tile::Grate, 2))),
        b'd' => (Tile::Dark, None),
        b'w' => (Tile::Water, None),
        _ => (Tile::Floor, None),
    }
}

/// Which foes an area keeps.
fn foes_of(area: usize) -> &'static [FoeKind] {
    use FoeKind::*;
    match area {
        1 => &[Moth],
        2 => &[Moth, Lunger],
        3 => &[Moth, Spitter],
        4 => &[Lunger, Spitter],
        _ => &[Moth, Lunger, Spitter],
    }
}

pub fn build(area: usize) -> Built {
    match area {
        APT => apartment(),
        HALL => hall(),
        _ => dream(area),
    }
}

fn dream(area: usize) -> Built {
    let chart = CHARTS[area];
    let at = |x: usize, y: usize| chart[y].as_bytes()[x];
    let mut m = Map::new(64, 48);
    let mut rng = Rng(0x9E37_79B9 ^ (area as u32 * 7919 + 17));
    let mut things = Vec::new();
    let mut spawns = Vec::new();
    let mut start = (0.0, 0.0);
    let mut echoes = 0;

    for cy in 0..3i32 {
        for cx in 0..4i32 {
            let role = at(cx as usize * 2, cy as usize * 2);
            if role == b' ' {
                continue;
            }
            let (c0, c1) = (cx * CELL + 8, cy * CELL + 8);
            let plain = matches!(role, b'o' | b'q' | b'e');
            let (hw, hh) = match role {
                b'S' => (5, 5),
                b'o' | b'q' | b'e' => (rng.range(4, 6), rng.range(3, 6)),
                _ => (3, 3),
            };
            let (x0, x1, y0, y1) = (c0 - hw, c0 + hw + 1, c1 - hh, c1 + hh + 1);
            let chamfer = plain && rng.next() % 3 == 0;
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let (ex, ey) = ((x - x0).min(x1 - x), (y - y0).min(y1 - y));
                    if !(chamfer && ex + ey < 2) {
                        m.set(x, y, Tile::Floor);
                    }
                }
            }
            // Something of the place in each corner, clear of the cross that
            // the passages meet on.
            if plain && area != HUB {
                for (qx, qy) in [(0, 0), (1, 0), (0, 1), (1, 1)] {
                    if rng.f() > 0.65 {
                        continue;
                    }
                    let (ax, bx) = if qx == 0 { (x0 + 1, c0 - 2) } else { (c0 + 3, x1 - 1) };
                    let (ay, by) = if qy == 0 { (y0 + 1, c1 - 2) } else { (c1 + 3, y1 - 1) };
                    let pick = rng.next() % 3;
                    for y in ay..=by {
                        for x in ax..=bx {
                            let t = match (area, pick) {
                                (1, 0) => Tile::Wall,
                                (1, _) => Tile::Bramble,
                                (2, 0) if (x - ax) % 2 == 0 && (y - ay) % 2 == 0 => Tile::Wall,
                                (2, 0) => Tile::Floor,
                                (2, _) if y == ay || y == by => Tile::Gap,
                                (2, _) => Tile::Floor,
                                (3, 0) => Tile::Dark,
                                (3, _) if (x - ax) % 2 == 0 => Tile::Wall,
                                (3, _) => Tile::Floor,
                                (4, _) => Tile::Water,
                                (5, 0) if (x - ax) % 2 == 0 && (y - ay) % 2 == 0 => Tile::Wall,
                                (5, 0) => Tile::Floor,
                                (5, _) => Tile::Gap,
                                (6, 0) => Tile::Ice,
                                (6, _) if (x - ax) % 2 == 0 && (y - ay) % 2 == 0 => Tile::Wall,
                                _ => Tile::Floor,
                            };
                            m.set(x, y, t);
                        }
                    }
                }
            }
            let (px, mut py) = ((c0 + 1) as f32 * TS, (c1 + 1) as f32 * TS);
            if role.is_ascii_digit() {
                // A doorway stands against a wall that no passage comes in by.
                let up = cy > 0 && at(cx as usize * 2, cy as usize * 2 - 1) != b' ';
                py = if up { (y1 + 1) as f32 * TS - 7.0 } else { y0 as f32 * TS + 14.0 };
            }
            let kind = match role {
                b'S' => Some(Kind::Shrine(area as u8 - 1)),
                b'K' => Some(Kind::Keepsake(area as u8 - 1)),
                b'Z' => Some(Kind::Landing),
                b'e' => {
                    echoes += 1;
                    Some(Kind::Echo(echoes - 1))
                }
                b'0'..=b'6' => Some(Kind::Portal((role - b'0') as usize)),
                _ => None,
            };
            if let Some(kind) = kind {
                things.push(Thing { kind, x: px, y: py });
            }
            if role == b'Z' {
                start = (px, py + 8.0);
            }
            if role == b'S' && area >= 2 {
                spawns.push((FoeKind::Guardian, px, py - 48.0));
            }
            if role == b'o' {
                let kinds = foes_of(area);
                let n = 2 + rng.range(0, 2) + (area >= 4) as i32;
                let mut placed = 0;
                for _ in 0..40 {
                    if placed == n {
                        break;
                    }
                    let (x, y) = (rng.range(x0, x1 + 1), rng.range(y0, y1 + 1));
                    let far = (x - c0).abs() >= 2 || (y - c1).abs() >= 2;
                    if far && m.get(x, y) == Tile::Floor {
                        let k = kinds[rng.next() as usize % kinds.len()];
                        spawns.push((k, x as f32 * TS + 8.0, y as f32 * TS + 8.0));
                        placed += 1;
                    }
                }
            }
        }
    }

    // The links: straight passages two tiles wide between room centres.
    for cy in 0..3i32 {
        for cx in 0..4i32 {
            let (c0, c1) = (cx * CELL + 8, cy * CELL + 8);
            if cx < 3 {
                let ch = at(cx as usize * 2 + 1, cy as usize * 2);
                if ch != b' ' {
                    let (body, band) = link_tile(ch);
                    for x in c0..=c0 + CELL + 1 {
                        for y in c1..=c1 + 1 {
                            if m.get(x, y) == Tile::Void {
                                m.set(x, y, body);
                            }
                        }
                    }
                    if let Some((t, deep)) = band {
                        for x in c0 + 8..c0 + 8 + deep {
                            m.set(x, c1, t);
                            m.set(x, c1 + 1, t);
                        }
                    }
                }
            }
            if cy < 2 {
                let ch = at(cx as usize * 2, cy as usize * 2 + 1);
                if ch != b' ' {
                    let (body, band) = link_tile(ch);
                    for y in c1..=c1 + CELL + 1 {
                        for x in c0..=c0 + 1 {
                            if m.get(x, y) == Tile::Void {
                                m.set(x, y, body);
                            }
                        }
                    }
                    if let Some((t, deep)) = band {
                        for y in c1 + 8..c1 + 8 + deep {
                            m.set(c0, y, t);
                            m.set(c0 + 1, y, t);
                        }
                    }
                }
            }
        }
    }
    m.wall_in();
    Built { map: m, things, spawns, start }
}

const FLAT: [&str; 8] = [
    "##############",
    "###WW###C##O##",
    "#BB...P......#",
    "#BB..........#",
    "#.........DD.#",
    "#..R.........#",
    "#............#",
    "##############",
];

fn apartment() -> Built {
    let mut m = Map::new(14, 8);
    let mut things = Vec::new();
    let at = |x: i32, y: i32| {
        if x < 0 || y < 0 || x >= 14 || y >= 8 {
            b'#'
        } else {
            FLAT[y as usize].as_bytes()[x as usize]
        }
    };
    for y in 0..8 {
        for x in 0..14 {
            let ch = at(x, y);
            m.set(x, y, if ch == b'.' { Tile::Floor } else { Tile::Wall });
            let kind = match ch {
                b'B' => Kind::Bed,
                b'D' => Kind::Desk,
                b'O' => Kind::Door,
                b'W' => Kind::Window,
                b'C' => Kind::Clock,
                b'R' => Kind::Radio,
                b'P' => Kind::Plant,
                _ => continue,
            };
            // One thing for a piece of furniture more than a tile across.
            if at(x - 1, y) == ch || at(x, y - 1) == ch {
                continue;
            }
            let wide = if at(x + 1, y) == ch { 8.0 } else { 0.0 };
            let tall = if at(x, y + 1) == ch { 8.0 } else { 0.0 };
            things.push(Thing { kind, x: x as f32 * TS + 8.0 + wide, y: y as f32 * TS + 8.0 + tall });
        }
    }
    Built { map: m, things, spawns: Vec::new(), start: (3.0 * TS + 8.0, 3.0 * TS + 8.0) }
}

/// The hall outside the flat: a band of each dream across it, and the door
/// at the far end.
fn hall() -> Built {
    let mut m = Map::new(16, 50);
    for y in 1..49 {
        for x in 2..14 {
            m.set(x, y, Tile::Floor);
        }
    }
    let bands = [
        (Tile::Bramble, 43, 44),
        (Tile::Gap, 39, 40),
        (Tile::Dark, 33, 35),
        (Tile::Water, 27, 29),
        (Tile::Ice, 22, 23),
        (Tile::Grate, 17, 18),
    ];
    for (t, a, b) in bands {
        for y in a..=b {
            for x in 2..14 {
                m.set(x, y, t);
            }
        }
    }
    m.wall_in();
    let px = |x: i32, y: i32| (x as f32 * TS + 8.0, y as f32 * TS + 8.0);
    let foes = [
        (FoeKind::Moth, 4, 37),
        (FoeKind::Lunger, 11, 31),
        (FoeKind::Lunger, 5, 25),
        (FoeKind::Spitter, 10, 25),
        (FoeKind::Spitter, 8, 20),
    ];
    let mut spawns: Vec<_> = foes.iter().map(|&(k, x, y)| (k, px(x, y).0, px(x, y).1)).collect();
    spawns.push((FoeKind::Door, 8.0 * TS, 4.0 * TS));
    Built { map: m, things: Vec::new(), spawns, start: (8.0 * TS, 47.0 * TS) }
}
