//! What lies far off behind the open country: mountains, hills and woods, in
//! three rows that go by at different speeds. A row is one long picture that
//! runs past all the lands, so one sees the next land long before one is there.
//! Its columns are painted as they come in sight.

use crate::atlas::*;
use crate::game::W;
use crate::gen::hash;
use crate::ops::bumps;
use crate::sky::between;

/// Columns of a row that are kept.
pub(crate) const LONG: i32 = 512;
/// The rows from the furthest to the closest: how fast each goes by next to
/// the ground, and how high it can get.
pub(crate) const ROWS: [(f32, i32); 3] = [(0.09, 118), (0.2, 88), (0.38, 84)];

type Rgb = [f32; 3];

fn rgb(c: u32) -> Rgb {
    [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0)
}

fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

/// A pixel in memory order.
fn texel(c: Rgb) -> u32 {
    let ch = |v: f32| (v * 255.0).clamp(0.0, 255.0) as u32;
    ch(c[0]) | ch(c[1]) << 8 | ch(c[2]) << 16 | 0xFF00_0000
}

/// Noise in 0..1 that goes up and down in straight lines.
fn crags(u: i32, step: i32, salt: u32) -> f32 {
    let (i, f) = (u.div_euclid(step), u.rem_euclid(step) as f32 / step as f32);
    let v = |i| (hash(i, 1, salt) & 1023) as f32 / 1023.0;
    v(i) + (v(i + 1) - v(i)) * f
}

/// The colour of the air between here and there.
fn haze(l: Land) -> u32 {
    match l {
        Land::Peaks => 0xC8D8EC,
        Land::Barrows => 0xA4AEB4,
        Land::Wood => 0x8CB8B4,
        Land::Vale => 0xA8CCEC,
        Land::Mire => 0xA0AE98,
        Land::Dunes => 0xEAC898,
        Land::Cinders => 0x8A5A50,
    }
}

/// The ground of a row, where it is lit and where it is not.
fn earth(l: Land, row: usize) -> (u32, u32) {
    match (l, row) {
        (Land::Peaks, 0 | 1) => (0x8A94AC, 0x4C566E),
        (Land::Peaks, _) => (0xF2F8FF, 0xA8BCD8),
        (Land::Barrows, 0) => (0x74806A, 0x56625A),
        (Land::Barrows, 1) => (0x7C8858, 0x4E5A42),
        (Land::Barrows, _) => (0x68744A, 0x3C4634),
        (Land::Wood, 0) => (0x4E8068, 0x305C50),
        (Land::Wood, 1) => (0x3E7450, 0x204838),
        (Land::Wood, _) => (0x2E5A34, 0x16342A),
        (Land::Vale, 0) => (0x6C94B0, 0x4C7494),
        (Land::Vale, 1) => (0x7CB45C, 0x4E8A50),
        (Land::Vale, _) => (0x5C9C44, 0x34683C),
        (Land::Mire, 0) => (0x6A7A62, 0x4E5E50),
        (Land::Mire, 1) => (0x5E6C44, 0x3C4A38),
        (Land::Mire, _) => (0x4A5634, 0x283426),
        (Land::Dunes, 0) => (0xD08850, 0x9C5A40),
        (Land::Dunes, 1) => (0xE8B870, 0xB07C4C),
        (Land::Dunes, _) => (0xE0A85C, 0x9C683E),
        (Land::Cinders, 0) => (0x5A3A3E, 0x382630),
        (Land::Cinders, 1) => (0x4A3034, 0x281C24),
        (Land::Cinders, _) => (0x3A282C, 0x1A1218),
    }
}

/// How high the ground of a row is in a column.
fn ground(l: Land, row: usize, u: i32) -> f32 {
    let salt = l as u32 * 8 + row as u32 + 0x91;
    let b = |step: i32, high: f32| bumps(u, step, salt ^ step as u32) * high;
    let c = |step: i32, high: f32| crags(u, step, salt ^ step as u32) * high;
    // Dunes: long on the one side, steep on the other.
    let dune = |step: i32, high: f32| {
        let f = u.rem_euclid(step) as f32 / step as f32;
        let i = u.div_euclid(step);
        let tall = 0.5 + 0.5 * (hash(i, 3, salt) & 255) as f32 / 255.0;
        let k = if f < 0.68 { (f / 0.68).powf(1.4) } else { 1.0 - ((f - 0.68) / 0.32).powf(0.7) };
        k * tall * high
    };
    match (l, row) {
        (Land::Peaks, 0) => 26.0 + c(41, 52.0) + c(17, 20.0) + c(5, 6.0),
        (Land::Peaks, 1) => 14.0 + c(29, 30.0) + c(9, 11.0) + c(3, 3.0),
        (Land::Peaks, _) => 10.0 + b(54, 14.0) + b(11, 3.0),
        (Land::Barrows, 0) => 20.0 + b(90, 18.0) + b(23, 5.0),
        (Land::Barrows, 1) => 14.0 + b(38, 18.0) + b(9, 2.0),
        (Land::Barrows, _) => 9.0 + b(60, 11.0) + b(8, 2.0),
        (Land::Wood, 0) => 30.0 + b(76, 28.0) + b(19, 6.0) + c(4, 4.0),
        (Land::Wood, 1) => 20.0 + b(44, 12.0) + c(5, 4.0),
        (Land::Wood, _) => 8.0 + b(50, 7.0),
        (Land::Vale, 0) => 28.0 + b(84, 34.0) + b(27, 9.0),
        (Land::Vale, 1) => 16.0 + b(66, 24.0) + b(21, 4.0),
        (Land::Vale, _) => 7.0 + b(72, 13.0) + b(12, 2.0),
        (Land::Mire, 0) => 14.0 + b(70, 8.0) + c(5, 4.0),
        (Land::Mire, 1) => 9.0 + b(40, 7.0) + c(4, 2.0),
        (Land::Mire, _) => 5.0 + b(34, 6.0),
        (Land::Dunes, 0) => {
            // Flat hills with steep sides, one step above the other.
            let v = bumps(u, 58, salt);
            let step = |at: f32| ((v - at) * 14.0).clamp(0.0, 1.0);
            16.0 + b(80, 8.0) + step(0.5) * 24.0 + step(0.72) * 13.0 + c(3, 2.0)
        }
        (Land::Dunes, 1) => 8.0 + dune(74, 30.0) + b(100, 8.0),
        (Land::Dunes, _) => 6.0 + dune(110, 26.0) + b(60, 6.0),
        (Land::Cinders, 0) => {
            // Fire mountains.
            let dx = (u.rem_euclid(170) - 85).abs() as f32;
            let cone = 92.0 * (1.0 - dx / 78.0).max(0.0).powf(1.5);
            (18.0 + c(26, 16.0) + c(6, 4.0)).max(cone.min(68.0 + c(4, 4.0)) + c(9, 5.0))
        }
        (Land::Cinders, 1) => 10.0 + c(22, 24.0) + c(6, 8.0),
        (Land::Cinders, _) => 6.0 + c(26, 13.0) + c(5, 4.0),
    }
}

/// The colour of the ground, `d` pixels under its edge and `up` over the foot
/// of the row; `rise` is how much higher it is a little further right.
fn surface(l: Land, row: usize, u: i32, d: i32, up: i32, rise: f32) -> Rgb {
    let (lit, dark) = earth(l, row);
    let speck = |w: i32, h: i32, salt: u32| (hash(u.div_euclid(w), up.div_euclid(h), salt) >> 5 & 255) as f32 / 255.0;
    // The light comes from the left, and is best along the edge.
    let edge = (0.30 - d as f32 * 0.03).max(0.0);
    let k = (0.42 - rise * 0.16 + edge + (speck(2, 2, 4) - 0.5) * 0.22).clamp(0.0, 1.0);
    let c = mix(rgb(dark), rgb(lit), k);
    match (l, row) {
        (Land::Peaks, 0 | 1) => {
            // Snow on the heights, and in streaks down from there.
            let line = if row == 0 { 40.0 } else { 26.0 };
            let streak = crags(u + d / 2, 5, 71) * 26.0 + crags(u, 13, 72) * 8.0;
            if up as f32 + streak > line + 18.0 { mix(rgb(0x9CB4DC), rgb(0xFFFFFF), k + 0.25) } else { c }
        }
        (Land::Vale, 1) => {
            // Fields, with hedges between them.
            let (fx, fy) = ((u + up * 2).div_euclid(17), up.div_euclid(7));
            let hedge = (u + up * 2).rem_euclid(17) == 0 || up.rem_euclid(7) == 0;
            let field = [0x9CC860, 0xC8C860, 0x78B058, 0x5C9C50, 0xB4A858, 0x84BC68][hash(fx, fy, 9) as usize % 6];
            if d < 4 { c } else if hedge { mix(c, rgb(0x2E6038), 0.55) } else { mix(c, rgb(field), 0.42) }
        }
        (Land::Wood, 0 | 1) | (Land::Mire, 0) => {
            // Treetops all the way down.
            let (tx, ty) = (u + up.div_euclid(4) * 3, up.rem_euclid(4));
            if (tx.rem_euclid(5) - 2).abs() > ty { mix(c, rgb(dark), 0.6) } else { c }
        }
        (Land::Dunes, 0) => {
            let band = [0.0, 0.22, 0.05, 0.3, 0.12][(up + (crags(u, 11, 3) * 2.0) as i32).div_euclid(5).rem_euclid(5) as usize];
            mix(c, rgb(0x8A4438), band)
        }
        (Land::Dunes, _) if up.rem_euclid(5) == (bumps(u, 9, 8) * 4.0) as i32 => mix(c, rgb(dark), 0.25),
        (Land::Cinders, 0 | 1) => {
            // Fire shines out of the cracks.
            let crack = (crags(u + up / 3, 7, 21) - crags(up + u / 4, 6, 22)).abs();
            let hot = if row == 0 { up > 58 && d < 8 } else { d > 5 && crags(u, 31, 23) > 0.55 };
            if hot && crack < 0.10 { mix(rgb(0xE0482C), rgb(0xFFC060), 1.0 - crack * 10.0) } else { c }
        }
        _ => c,
    }
}

/// Things that stand in a row, each in a stretch of its own.
#[derive(Clone, Copy, PartialEq)]
enum Shape {
    Pine,
    Tree,
    Snag,
    Stone,
    Grave,
    Reeds,
    Cactus,
    Spire,
    House,
    Ruin,
}

/// What stands in a row: how wide a stretch it has, how many in 100 have one,
/// how tall it is at least and how much more it may be.
type Stand = (Shape, i32, u32, i32, i32);

fn stands(l: Land, row: usize) -> &'static [Stand] {
    use Shape::*;
    match (l, row) {
        (Land::Peaks, 1) => &[(Pine, 7, 55, 7, 6)],
        (Land::Peaks, 2) => &[(Pine, 15, 72, 18, 20)],
        (Land::Barrows, 1) => &[(Stone, 19, 40, 7, 7)],
        (Land::Barrows, 2) => &[(Snag, 71, 60, 20, 16), (Grave, 17, 42, 6, 5)],
        (Land::Wood, 1) => &[(Pine, 9, 80, 15, 15), (Tree, 13, 70, 12, 12)],
        (Land::Wood, 2) => &[(Pine, 23, 70, 34, 26), (Tree, 19, 85, 24, 26)],
        (Land::Vale, 1) => &[(House, 97, 75, 8, 2), (Tree, 11, 42, 6, 5)],
        (Land::Vale, 2) => &[(Tree, 37, 62, 18, 16), (Tree, 13, 35, 5, 5)],
        (Land::Mire, 1) => &[(Snag, 25, 60, 13, 10), (Reeds, 5, 50, 4, 5)],
        (Land::Mire, 2) => &[(Snag, 53, 70, 26, 20), (Reeds, 4, 72, 7, 9)],
        (Land::Dunes, 1) => &[(Ruin, 83, 60, 9, 12)],
        (Land::Dunes, 2) => &[(Cactus, 47, 55, 10, 10), (Ruin, 131, 60, 18, 14)],
        (Land::Cinders, 1) => &[(Spire, 21, 65, 12, 14)],
        (Land::Cinders, 2) => &[(Spire, 61, 55, 22, 20), (Snag, 29, 55, 14, 14)],
        _ => &[],
    }
}

/// How far something reaches to either side at most, if it is that tall.
fn spread(s: Shape, tall: i32) -> i32 {
    match s {
        Shape::Pine => 2 + tall * 2 / 5,
        Shape::Tree => 2 + tall / 2,
        Shape::Snag => 4 + tall * 2 / 5,
        Shape::Stone | Shape::Grave => 5,
        Shape::Reeds => 4,
        Shape::Cactus => 4,
        Shape::Spire => 4 + tall / 4,
        Shape::House => 6,
        Shape::Ruin => 14,
    }
}

/// The colour of something at a pixel, `dx` from its middle and `up` over its
/// foot. `r` is its own number.
fn shape(l: Land, s: Shape, dx: i32, up: i32, tall: i32, r: u32) -> Option<Rgb> {
    let (x, y, t) = (dx as f32, up as f32, tall as f32);
    let speck = (hash(dx, up, r) & 255) as f32 / 255.0;
    let bark = match l {
        Land::Cinders => 0x20161A,
        Land::Mire => 0x3A3A2C,
        Land::Barrows => 0x40382F,
        _ => 0x4A3626,
    };
    match s {
        Shape::Pine => {
            if up < tall / 7 {
                return (dx.abs() < 1 + tall / 24).then(|| rgb(0x3A2A22));
            }
            let tier = (4 + tall / 10) as f32;
            let half = (t - y) * 0.36 * (0.62 + 0.38 * ((t - y) % tier) / tier) + 0.5;
            if x.abs() > half {
                return None;
            }
            let white = l == Land::Peaks && ((t - y) % tier < tier * 0.45 || speck > 0.8);
            let k = (0.55 - x / half * 0.4 + (speck - 0.5) * 0.3).clamp(0.0, 1.0);
            Some(if white { mix(rgb(0x9CB8D8), rgb(0xFFFFFF), k) } else if l == Land::Peaks { mix(rgb(0x1E3C44), rgb(0x3E6A62), k) } else { mix(rgb(0x143028), rgb(0x3A7048), k) })
        }
        Shape::Tree => {
            let (wide, mid) = (t * 0.42 + 1.0, t * 0.64);
            // A crown of a few round tufts.
            let tuft = |ox: f32, oy: f32, k: f32| ((x - ox * wide) / (wide * k)).powi(2) + ((y - mid - oy * t) / (t * 0.36 * k)).powi(2);
            let d = tuft(0.0, 0.05, 0.82).min(tuft(-0.42, -0.08, 0.6)).min(tuft(0.45, -0.06, 0.58)) + (speck - 0.5) * 0.35;
            if d < 1.0 {
                let k = (0.45 - x / wide * 0.3 + (y - mid) / t * 0.8 + (speck - 0.5) * 0.35).clamp(0.0, 1.0);
                let (a, b) = if l == Land::Wood { (0x17382A, 0x4C8A48) } else { (0x24562E, 0x86C050) };
                return Some(mix(rgb(a), rgb(b), k));
            }
            (y < mid && dx.abs() < 1 + tall / 26).then(|| rgb(bark))
        }
        Shape::Snag => {
            let bend = |y: f32| (y * 0.23 + (r & 7) as f32).sin() * 1.6 * y / t;
            let trunk = (x - bend(y)).abs() < 0.8 + (1.0 - y / t) * t * 0.05;
            let branch = |at: f32, way: f32, long: f32| {
                let e = y - at * t;
                e >= 0.0 && e < long && (x - bend(at * t) - way * e * 1.15).abs() < 0.75
            };
            let way = if r & 16 == 0 { 1.0 } else { -1.0 };
            let any = up < tall && trunk || branch(0.45, way, t * 0.3) || branch(0.62, -way, t * 0.26) || branch(0.78, way, t * 0.16);
            any.then(|| mix(rgb(bark), rgb(0x8A8070), 0.10 + speck * 0.12))
        }
        Shape::Stone => {
            let half = 1.6 + (r >> 4 & 3) as f32 * 0.5 - y / t * 0.6;
            let top = t - ((dx + (r & 3) as i32) & 1) as f32;
            (y < top && (x + y * 0.06).abs() <= half).then(|| mix(rgb(0x5A6068), rgb(0xA8B0B0), (0.55 - x * 0.2 + speck * 0.2).clamp(0.0, 1.0)))
        }
        Shape::Grave => {
            let cross = r & 1 == 0;
            let lean = y * ((r >> 2 & 3) as f32 - 1.5) * 0.12;
            let x = x - lean;
            let on = if cross { x.abs() < 0.9 || x.abs() < 2.6 && (y - t * 0.66).abs() < 0.8 } else { x.abs() < 2.4 && (y < t - 2.0 || x.abs() < 1.4) };
            (on && up < tall).then(|| mix(rgb(0x4A5054), rgb(0x9AA2A0), (0.5 - x * 0.15 + speck * 0.2).clamp(0.0, 1.0)))
        }
        Shape::Reeds => {
            let x = x - y * ((r & 7) as f32 - 3.5) * 0.05;
            let head = y > t * 0.68 && y < t * 0.95;
            (up < tall && x.abs() < if head { 1.1 } else { 0.6 }).then(|| rgb(if head { 0x6A4A30 } else { 0x6E7C40 }))
        }
        Shape::Cactus => {
            let arm = |side: i32, from: f32, to: f32| dx * side == 4 && y >= from * t && y < to * t || (1..=4).contains(&(dx * side)) && up == (from * t) as i32;
            let on = dx.abs() <= 1 && up < tall || arm(1, 0.35, 0.8) || arm(-1, 0.5, 0.9);
            on.then(|| mix(rgb(0x3A5A34), rgb(0x84A050), (0.5 - x * 0.3).clamp(0.0, 1.0)))
        }
        Shape::Spire => {
            let half = (t - y) * 0.2 + crags(up, 3, r) * 1.6 - 0.4;
            let x = x - y * ((r >> 3 & 3) as f32 - 1.5) * 0.08;
            if up >= tall || x.abs() > half {
                return None;
            }
            let hot = (x - (y * 0.5 + r as f32 % 9.0).sin() * 1.4).abs() < 0.5 && y < t * 0.55 && r & 2 == 0;
            Some(if hot { rgb(0xF06A34) } else { mix(rgb(0x17111A), rgb(0x5E4448), (0.4 - x / half.max(1.0) * 0.35 + speck * 0.15).clamp(0.0, 1.0)) })
        }
        Shape::House => {
            let wall = dx.abs() <= 4 && up < 5;
            let roof = (5..10).contains(&up) && dx.abs() <= 10 - up;
            let chimney = dx == 3 && (8..12).contains(&up);
            if roof {
                return Some(mix(rgb(0x8A3A30), rgb(0xD06A48), (0.6 - x * 0.1).clamp(0.0, 1.0)));
            }
            (wall || chimney).then(|| rgb(if chimney { 0x7A6A64 } else if (dx == -2 || dx == 2) && (up == 2 || up == 3) { 0x4A3A38 } else { 0xE8DCC0 }))
        }
        Shape::Ruin => {
            // Pillars, some of them broken off, and a lintel on two.
            let i = (dx + 14).div_euclid(7);
            let high = if (1..=2).contains(&i) { t } else { t * (0.3 + (hash(i, 0, r) & 127) as f32 / 255.0) };
            let shaft = (dx + 14).rem_euclid(7) < 3 && y < high && (0..4).contains(&i);
            let lintel = (-8..=3).contains(&dx) && (0.0..3.0).contains(&(y - t));
            (shaft || lintel).then(|| mix(rgb(0x9A6A44), rgb(0xF0CC90), (0.75 - (dx + 14).rem_euclid(7) as f32 * 0.25 + speck * 0.15).clamp(0.0, 1.0)))
        }
    }
}

/// One row, as far as it is painted.
pub(crate) struct Row {
    row: usize,
    high: i32,
    /// `LONG` columns, each at its place modulo that.
    pub px: Vec<u32>,
    /// The columns that are there.
    from: i32,
    to: i32,
}

impl Row {
    pub(crate) fn new(row: usize) -> Row {
        let high = ROWS[row].1;
        Row { row, high, px: vec![0; (LONG * high) as usize], from: 0, to: 0 }
    }

    /// Sees to it that the columns from `u` on, a screen of them, are painted,
    /// or at least `most` more of them than there were.
    pub(crate) fn show(&mut self, u: i32, most: usize) {
        let (a, b) = (u, u + W + 1);
        if a > self.to || b < self.from {
            (self.from, self.to) = (a, a);
        }
        for _ in 0..most {
            if self.to < b {
                self.column(self.to);
                self.to += 1;
                self.from = self.from.max(self.to - LONG);
            } else if self.from > a {
                self.from -= 1;
                self.column(self.from);
                self.to = self.to.min(self.from + LONG);
            } else {
                break;
            }
        }
    }

    /// The lands around a column, and how much of the second there is.
    fn lands(&self, u: i32) -> (Land, Land, f32) {
        let half = W as f32 / 2.0;
        let (a, b, t) = between((u as f32 - half) / ROWS[self.row].0 + half);
        (ALL_LANDS[a as usize], ALL_LANDS[b as usize], t)
    }

    /// The edge of the ground in a column.
    fn edge(&self, u: i32) -> f32 {
        let (a, b, t) = self.lands(u);
        let of = |l: Land| ground(l, self.row, u);
        if t <= 0.0 { of(a) } else if t >= 1.0 { of(b) } else { of(a) + (of(b) - of(a)) * t }
    }

    fn column(&mut self, u: i32) {
        let (a, b, t) = self.lands(u);
        let (edge, rise) = (self.edge(u), self.edge(u + 2) - self.edge(u - 1));
        let top = edge as i32;
        let air = mix(rgb(haze(a)), rgb(haze(b)), t);
        // The further off, and the lower down, the more air is in between.
        let far = [0.52, 0.30, 0.13][self.row];
        let hazed = |c: Rgb, up: i32| texel(mix(c, air, far + (1.0 - far) * 0.55 * (1.0 - up as f32 / 40.0).clamp(0.0, 1.0)));
        let at = |up: i32| ((self.high - 1 - up) * LONG + u.rem_euclid(LONG)) as usize;
        for up in 0..self.high {
            let c = |l: Land| surface(l, self.row, u, top - up, up, rise);
            self.px[at(up)] = if up >= top { 0 } else { hazed(if t <= 0.0 { c(a) } else if t >= 1.0 { c(b) } else { mix(c(a), c(b), t) }, up) };
        }
        for l in [a, b].into_iter().take(if a == b { 1 } else { 2 }) {
            for (n, &(what, wide, share, least, more)) in stands(l, self.row).iter().enumerate() {
                let reach = 1 + spread(what, least + more) / wide;
                for i in u.div_euclid(wide) - reach..=u.div_euclid(wide) + reach {
                    let r = hash(i, n as i32, l as u32 * 8 + self.row as u32 + 0x77) >> 3;
                    let mid = i * wide + (r >> 4) as i32 % wide;
                    let (dx, tall) = (u - mid, least + (r >> 12) as i32 % (more + 1));
                    if dx.abs() > spread(what, tall) || r % 100 >= share {
                        continue;
                    }
                    // Where two lands meet, there is a bit of both.
                    let (a, b, t) = self.lands(mid);
                    let part = (l == a) as i32 as f32 * (1.0 - t) + (l == b) as i32 as f32 * t;
                    if part * 100.0 <= (r >> 20) as f32 % 100.0 {
                        continue;
                    }
                    let foot = self.edge(mid) as i32 - 2;
                    for up in 0..tall + 4 {
                        if let Some(c) = shape(l, what, dx, up, tall, r).filter(|_| (0..self.high).contains(&(foot + up))) {
                            self.px[at(foot + up)] = hazed(c, foot + up);
                        }
                    }
                }
            }
        }
    }
}
