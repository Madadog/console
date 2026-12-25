//! Pictures of what stands behind the cells in the open country: the inside of
//! walls, what people have in their houses, and the trees behind the trees. All
//! are made once, when the cart starts.

use crate::art::Pic;
use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::lands::Ground;
use crate::ops::*;
use crate::plants;
use crate::soils::SPAN;
use crate::yard::*;

/// Lands that have trees at the back, and how many pictures of them each.
const WOODED: [Land; 5] = [Land::Peaks, Land::Barrows, Land::Wood, Land::Vale, Land::Mire];
const KINDS: usize = 3;
/// The size of a picture of a tree.
const TREE: (i32, i32) = (112, 128);
/// A wall's tile.
const TILE: i32 = 32;

/// 0xRRGGBB as an opaque pixel in memory order.
fn px(c: u32) -> u32 {
    (c << 8 | 255).swap_bytes()
}

fn paint(w: i32, h: i32, f: impl Fn(i32, i32) -> Option<u32>) -> Pic {
    Pic { w, h, px: (0..w * h).map(|i| f(i % w, i / w).map_or(0, px)).collect() }
}

/// A colour, and `k` percent of another.
fn mix(a: u32, b: u32, k: i32) -> u32 {
    let ch = |s: u32| {
        let (a, b) = ((a >> s & 255) as i32, (b >> s & 255) as i32);
        ((a + (b - a) * k / 100) as u32) << s
    };
    ch(16) | ch(8) | ch(0)
}

/// Noise in 0..n.
fn n(x: i32, y: i32, seed: u32, n: u32) -> i32 {
    (hash(x, y, seed) >> 4) as i32 % n as i32
}

pub struct LandArt {
    walls: Vec<Pic>,
    trees: Vec<Pic>,
    cottages: Vec<Pic>,
    window: Pic,
    shelf: Pic,
    hearth: Pic,
    bed: Pic,
    pub sail: Pic,
}

impl LandArt {
    pub fn new() -> LandArt {
        LandArt {
            walls: [Wall::Planks, Wall::Stones, Wall::Bricks, Wall::Heartwood, Wall::Blocks, Wall::Basalt].map(wall).to_vec(),
            trees: WOODED.iter().flat_map(|l| (0..KINDS).map(move |k| tree(*l, k as u32))).collect(),
            cottages: (0..KINDS as i32).map(cottage).collect(),
            window: window(),
            shelf: shelf(),
            hearth: hearth(),
            bed: bed(),
            sail: sail(),
        }
    }

    pub fn wall(&self, w: Wall) -> &Pic {
        &self.walls[w as usize]
    }

    /// The picture of a scene, if it is one that stands still.
    pub fn scene(&self, s: Scene) -> Option<&Pic> {
        Some(match s {
            Scene::Window => &self.window,
            Scene::Shelf => &self.shelf,
            Scene::Hearth => &self.hearth,
            Scene::Bed => &self.bed,
            Scene::Cottage(k) => &self.cottages[k as usize % KINDS],
            Scene::Trees(l, k) => &self.trees[WOODED.iter().position(|w| *w == l)? * KINDS + k as usize % KINDS],
            Scene::Sails => return None,
        })
    }
}

/// The inside of a wall, dimmer than what stands in front of it.
fn wall(w: Wall) -> Pic {
    paint(TILE, TILE, |x, y| {
        let grain = n(x, y, 201, 3);
        let (dark, light, k) = match w {
            Wall::Planks => {
                let (row, seam) = (y / 8, (x + (y / 8) * 13) % 32 == 0);
                let knot = n(x / 3, row, 202, 9) == 0 && y % 8 == 4;
                (0x241812, 0x6E4A32, if y % 8 == 0 || seam { 10 } else { 46 + n(0, row, 203, 4) * 8 + grain * 5 - if knot { 22 } else { 0 } })
            }
            Wall::Stones | Wall::Bricks => {
                let (bw, bh) = if w == Wall::Stones { (16, 8) } else { (8, 4) };
                let row = y / bh;
                let bx = x + row % 2 * bw / 2;
                let k = if y % bh == 0 || bx % bw == 0 { 12 } else { 40 + n(bx % 32 / bw, row, 204, 5) * 7 + grain * 5 + (y % bh == 1) as i32 * 8 };
                if w == Wall::Stones { (0x1E2028, 0x666A78, k) } else { (0x1C1822, 0x584E60, k) }
            }
            Wall::Heartwood => {
                let k = n((x + n(0, y / 5, 205, 2)) % 32, y / 9, 206, 6) * 8 + n(x, 0, 207, 5) * 7 + grain * 4;
                (0x1C120E, 0x6A4630, k + 8)
            }
            Wall::Blocks => {
                let row = y / 16;
                let bx = (x + row * 11) % 32;
                let k = if y % 16 == 0 || bx == 0 { 14 } else { 52 + n(bx / 16, row, 208, 4) * 6 + grain * 5 + (y % 16 == 1) as i32 * 8 };
                (0x3A2818, 0x9A7850, k)
            }
            Wall::Basalt => {
                let col = x / 8;
                let cut = (y + n(col, 0, 209, 32)) % 32 == 0;
                (0x100E14, 0x4A4452, if x % 8 == 0 || cut { 8 } else { 38 + n(col, 1, 210, 5) * 8 + grain * 5 + (x % 8 == 1) as i32 * 10 })
            }
        };
        Some(mix(dark, light, k.clamp(0, 100)))
    })
}

/// A tree of a land as it looks from afar: the same strokes as the real ones, in
/// paler colours.
fn tree(land: Land, k: u32) -> Pic {
    let i = ALL_LANDS.iter().position(|l| *l == land).unwrap() as i32;
    let ground = Ground { x: 0, y: 0, seed: 0, lots: Vec::new() };
    let mut yard = Yard::new(Lay::of(0, Tract { land: i, depth: 0 }), &ground);
    let r = &mut Rng::new(977 + k * 31 + i as u32);
    let (w, h) = TREE;
    // Drawn in the middle of its land, so that it gets that land's colours.
    let x0 = i * SPAN + SPAN / 2;
    let (x, y) = (x0 + w / 2, h - 6);
    match land {
        Land::Peaks => plants::pine(&mut yard, r, x, y),
        Land::Wood => plants::giant(&mut yard, r, x, y),
        Land::Vale => plants::oak(&mut yard, r, x, y),
        Land::Mire => plants::willow(&mut yard, r, x, y),
        _ => plants::bare(&mut yard, r, x, y, 46),
    }
    let mut cells = vec![EMPTY; (w * h) as usize];
    for op in &yard.ops {
        op.clone().shift(-x0, 0).paint(&mut Canvas { px: &mut cells, x: 0, y: 0, w, h });
    }
    let (haze, much) = match land {
        Land::Peaks => (0xB4CCE4, 52),
        Land::Barrows => (0x8E9AA8, 50),
        Land::Wood => (0x3E5A66, 50),
        Land::Vale => (0x9CC0C4, 46),
        _ => (0x7E9A98, 50),
    };
    paint(w, h, |x, y| {
        let m = cells[(y * w + x) as usize];
        (m != EMPTY).then(|| mix(color(m, shade(m, x0 + x, y)).swap_bytes() >> 8, haze, much))
    })
}

/// A house further off, with a light on.
fn cottage(k: i32) -> Pic {
    let (w, h) = (64, 58 + k * 6);
    let (half, eaves) = (18 + k * 3, h - 30 - k * 5);
    let (wall, beam, roof) = [(0xB8AC90, 0x6A5442, 0x9A7E50), (0xA08C74, 0x5E4838, 0x8A5E44), (0x9A9CA6, 0x5C5862, 0x90744C)][k as usize];
    paint(w, h, |x, y| {
        let dx = (x - w / 2).abs();
        let c = if y < eaves + 3 {
            // The roof comes down past the walls.
            let up = eaves + 3 - y;
            let chimney = x > w / 2 + 6 && x < w / 2 + 11 && y > 4;
            if up <= half + 5 - dx && dx <= half + 4 {
                mix(roof, 0, (y % 4 == 0) as i32 * 16 + n(x, y / 4, 211, 3) * 6)
            } else if chimney {
                0x8A8690
            } else {
                return None;
            }
        } else if dx > half {
            return None;
        } else {
            let (lit, door) = ((dx - half / 2).abs() < 4 && (eaves + 9..eaves + 17).contains(&y), dx < 4 && y > h - 15);
            if lit {
                if dx == half / 2 || y == eaves + 13 { beam } else { 0xFFD88A }
            } else if door || dx == half || dx == 0 && y < h - 15 || y == eaves + 20 {
                beam
            } else {
                mix(wall, 0, n(x / 2, y / 2, 212, 3) * 4)
            }
        };
        Some(mix(c, 0xA8C4D4, 42))
    })
}

fn window() -> Pic {
    paint(12, 14, |x, y| {
        let edge = x == 0 || x == 11 || y == 0 || y == 13;
        let bar = x == 5 || x == 6 || y == 6;
        Some(if edge { 0x4A3424 } else if bar { 0x5E4430 } else { mix(0x9CD0EC, 0xE4F4FA, (x + y) * 5) })
    })
}

fn shelf() -> Pic {
    let jar = [0xB05A3A, 0x5E8C6A, 0xC8A050, 0x7A6AA0, 0xA8A49A];
    paint(26, 26, |x, y| {
        let (row, yy) = (y / 9, y % 9);
        if x == 0 || x == 25 || yy == 8 {
            return Some(0x5A3E2A);
        }
        let k = x / 5;
        let tall = 3 + n(k, row, 213, 4);
        let what = n(k, row, 214, 7) as usize;
        (yy >= 8 - tall && x % 5 != 0 && what < jar.len() && y < 26).then(|| mix(jar[what % 5], 0x201820, 30 + (x % 5 == 4) as i32 * 20))
    })
}

fn hearth() -> Pic {
    paint(24, 30, |x, y| {
        let dx = (x * 2 - 23).abs();
        let arch = y > 13 && dx < 15 && (y > 17 || dx < 15 - (17 - y) * 3);
        if arch {
            // Logs, and a low fire on them.
            let flame = 26 - n(x, 0, 215, 5) - (15 - dx) / 3;
            Some(if y > 27 { 0x5A3422 } else if y > flame { [0xFFD35A, 0xF08A2C, 0xD8501E][n(x, y, 216, 3) as usize] } else { 0x140E12 })
        } else if y < 11 && dx > 15 {
            None
        } else {
            let k = if y % 6 == 0 || (x + y / 6 * 5) % 9 == 0 { 45 } else { 14 + n(x / 4, y / 6, 217, 4) * 6 };
            Some(if y == 11 || y == 12 { 0x6A4A32 } else { mix(0x7C7884, 0x100C14, k) })
        }
    })
}

fn bed() -> Pic {
    paint(30, 13, |x, y| {
        let post = !(2..28).contains(&x);
        if post && y > if x < 2 { 0 } else { 5 } || y > 9 && y < 12 {
            return Some(0x5E422C);
        }
        if !(5..10).contains(&y) {
            return None;
        }
        Some(if x < 9 { if y == 5 && x < 3 { return None } else { 0xCCC4B0 } } else if x % 7 == 0 { 0x7A3038 } else { 0x9A4048 })
    })
}

/// One of a mill's sails, its hub at the bottom.
fn sail() -> Pic {
    paint(13, 46, |x, y| {
        if x == 3 || x == 4 {
            return Some(if x == 3 { 0x7A5638 } else { 0x4E3422 });
        }
        if y > 38 || x < 3 {
            return None;
        }
        if y % 6 == 2 || x == 12 { Some(0x6A4A30) } else { Some(mix(0xE6DCC0, 0xA89C80, n(x, y / 2, 218, 4) * 22)) }
    })
}
