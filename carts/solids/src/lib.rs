//! Solids: a small island in the sky, drawn by the graphics card.
//!
//! Shows what `Mode::Gl` is for. The ground is one mesh and the stones round it
//! another, drawn at many places. Both are cut out of one image, and the card
//! keeps all three. `Mode::Rgba` draws the very same calls in software.
//!
//! left/right: turn   up/down: more or fewer stones   Z: graphics card or not
//! X: smooth or square texels

use amigo_sdk::d3::{self, Corner, Mat4, Place, Stamp};
use amigo_sdk::math::{cos, sin};
use amigo_sdk::*;

const W: i32 = 480;
const H: i32 = 270;
/// Cells from the middle of the island to its edge.
const R: i32 = 14;
/// Tiles of the image: this many, side by side, each this big.
const TILES: usize = 4;
const TILE: usize = 16;
const GRASS: usize = 0;
const EARTH: usize = 1;
const STONE: usize = 2;
const BRICK: usize = 3;

struct Solids {
    pixels: Vec<u8>,
    pixels_version: u32,
    ground: Vec<Corner>,
    ground_version: u32,
    stone: Vec<Corner>,
    stone_version: u32,
    many: usize,
    turn: f32,
    card: bool,
    smooth: bool,
}

fn noise(x: i32, y: i32) -> f32 {
    let mut h = (x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263)) as u32;
    h = (h ^ h >> 13).wrapping_mul(1_274_126_177);
    ((h ^ h >> 16) & 0xFFFF) as f32 / 65535.0
}

fn paint() -> Vec<u8> {
    let mut px = vec![0; TILES * TILE * TILE * 4];
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        let (x, y) = (i % (TILES * TILE), i / (TILES * TILE));
        let (tile, u) = (x / TILE, x % TILE);
        let n = noise(x as i32, y as i32);
        let (c, k) = match tile {
            GRASS => ([96, 168, 72], 0.75 + n * 0.35),
            EARTH => ([134, 96, 66], 0.7 + n * 0.4 - if y % 5 == 0 { 0.12 } else { 0.0 }),
            STONE => ([150, 152, 164], 0.75 + noise(u as i32 / 3, y as i32 / 3) * 0.25 + n * 0.1),
            _ => {
                let joint = y % 4 == 3 || (u + y / 4 % 2 * 4) % 8 == 7;
                ([188, 92, 70], if joint { 0.45 } else { 0.8 + n * 0.25 })
            }
        };
        for k3 in 0..3 {
            p[k3] = (c[k3] as f32 * k).min(255.0) as u8;
        }
        p[3] = 255;
    }
    px
}

/// Four corners, going round anticlockwise as seen, of a tile.
fn square(out: &mut Vec<Corner>, at: [[f32; 3]; 4], tile: usize, shade: [f32; 4]) {
    let (u, n) = ((tile * TILE) as f32, TILE as f32);
    let uv = [[u, n], [u + n, n], [u + n, 0.0], [u, 0.0]];
    let c: [Corner; 4] = core::array::from_fn(|i| {
        let g = (shade[i].clamp(0.0, 1.0) * 255.0) as u8;
        Corner::new(at[i], uv[i][0], uv[i][1], rgb(g, g, g))
    });
    out.extend([c[0], c[1], c[2], c[0], c[2], c[3]]);
}

/// How high the ground is, or nothing past the edge.
fn height(x: i32, z: i32) -> Option<i32> {
    let d = ((x * x + z * z) as f32).sqrt() + noise(x, z) * 1.5;
    let hill = 5.0 - ((x + 5) * (x + 5) + (z + 4) * (z + 4)) as f32 * 0.11;
    (d < R as f32).then_some(hill.max(0.0) as i32)
}

/// How far down the island goes under a cell.
fn depth(x: i32, z: i32) -> i32 {
    let d = ((x * x + z * z) as f32).sqrt() / R as f32;
    -1 - ((1.0 - d * d) * 9.0 + noise(z, x) * 2.5) as i32
}

fn island() -> Vec<Corner> {
    let mut out = Vec::new();
    for x in -R..=R {
        for z in -R..=R {
            let Some(top) = height(x, z) else { continue };
            let (low, t) = (depth(x, z), top as f32);
            let (x0, z0) = (x as f32 - 0.5, z as f32 - 0.5);
            let (x1, z1) = (x0 + 1.0, z0 + 1.0);
            // Darker in corners, where higher ground is next to it.
            let shade = |dx: i32, dz: i32| {
                let over = [(dx, 0), (0, dz), (dx, dz)].iter().filter(|(a, b)| height(x + a, z + b) > Some(top)).count();
                1.0 - over as f32 * 0.18
            };
            square(&mut out, [[x0, t, z1], [x1, t, z1], [x1, t, z0], [x0, t, z0]], GRASS, [shade(-1, 1), shade(1, 1), shade(1, -1), shade(-1, -1)]);
            let b = low as f32;
            square(&mut out, [[x0, b, z0], [x1, b, z0], [x1, b, z1], [x0, b, z1]], STONE, [0.7; 4]);
            for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let there = height(x + dx, z + dz).map(|h| (depth(x + dx, z + dz), h));
                for y in low..top {
                    if there.is_some_and(|(l, h)| (l..h).contains(&y)) {
                        continue;
                    }
                    let (a, c) = match (dx, dz) {
                        (1, 0) => ([x1, z1], [x1, z0]),
                        (-1, 0) => ([x0, z0], [x0, z1]),
                        (0, 1) => ([x0, z1], [x1, z1]),
                        _ => ([x1, z0], [x0, z0]),
                    };
                    let (y0, y1) = (y as f32, y as f32 + 1.0);
                    let k = if y < 0 { 1.0 + y as f32 * 0.05 } else { 1.0 };
                    let tile = if y < -3 { STONE } else { EARTH };
                    square(&mut out, [[a[0], y0, a[1]], [c[0], y0, c[1]], [c[0], y1, c[1]], [a[0], y1, a[1]]], tile, [k; 4]);
                }
            }
        }
    }
    out
}

/// A block with a ramp on it: 2 wide, from the middle.
fn stone() -> Vec<Corner> {
    let mut out = Vec::new();
    let s = [1.0; 4];
    square(&mut out, [[-1.0, -1.0, 1.0], [1.0, -1.0, 1.0], [1.0, 0.0, 1.0], [-1.0, 0.0, 1.0]], BRICK, s);
    square(&mut out, [[1.0, -1.0, 1.0], [1.0, -1.0, -1.0], [1.0, 1.0, -1.0], [1.0, 0.0, 1.0]], BRICK, s);
    square(&mut out, [[1.0, -1.0, -1.0], [-1.0, -1.0, -1.0], [-1.0, 1.0, -1.0], [1.0, 1.0, -1.0]], BRICK, s);
    square(&mut out, [[-1.0, -1.0, -1.0], [-1.0, -1.0, 1.0], [-1.0, 0.0, 1.0], [-1.0, 1.0, -1.0]], BRICK, s);
    square(&mut out, [[-1.0, 0.0, 1.0], [1.0, 0.0, 1.0], [1.0, 1.0, -1.0], [-1.0, 1.0, -1.0]], STONE, s);
    square(&mut out, [[-1.0, -1.0, -1.0], [1.0, -1.0, -1.0], [1.0, -1.0, 1.0], [-1.0, -1.0, 1.0]], STONE, s);
    out
}

impl Solids {
    fn mode(&self) {
        set_mode(W, H, if self.card { Mode::Gl } else { Mode::Rgba });
    }

    /// Where stone `i` is by now.
    fn place(&self, i: usize, t: f32) -> Place {
        let (a, b) = (noise(i as i32, 1), noise(i as i32, 2));
        let far = 18.0 + a * 16.0;
        let round = b * core::f32::consts::TAU + t * (0.4 - a * 0.25);
        let up = (noise(i as i32, 3) - 0.6) * 18.0 + sin(t + b * 9.0) * 0.5;
        let m = Mat4::translate([cos(round) * far, up, sin(round) * far])
            .then_first(&Mat4::turn_y(t * (a - 0.5) * 2.0 + b * 6.0))
            .then_first(&Mat4::turn_x(t * (b - 0.5) * 2.0))
            .then_first(&Mat4::scale([0.3 + a * 0.5; 3]));
        Place::new(&m, [0xFFFFFFFF, 0xC8D8FFFF, 0xFFE0C0FF][i % 3])
    }
}

impl Cart for Solids {
    fn init() -> Self {
        let s = Solids {
            pixels: paint(),
            pixels_version: d3::fresh(),
            ground: island(),
            ground_version: d3::fresh(),
            stone: stone(),
            stone_version: d3::fresh(),
            many: 200,
            turn: 0.6,
            card: true,
            smooth: false,
        };
        s.mode();
        s
    }

    fn update(&mut self) {
        self.turn += 0.003 + btn(RIGHT) as i32 as f32 * 0.03 - btn(LEFT) as i32 as f32 * 0.036;
        if btnp(UP) {
            self.many = (self.many * 2).min(3200);
        }
        if btnp(DOWN) {
            self.many = (self.many / 2).max(25);
        }
        if btnp(BTN_A) {
            self.card = !self.card;
            self.mode();
        }
        self.smooth ^= btnp(BTN_B);
    }

    fn draw(&mut self) {
        let t = frame() as f32 / 60.0;
        gradient(0, 0, W, H, 0x30589CFF, 0xF0C8A0FF, true);

        // The 3D all in one go, between the sky and the words.
        let (s, c) = (sin(self.turn), cos(self.turn));
        let eye = Mat4::eye([-s * 30.0, 11.0, c * 30.0], self.turn, -0.32);
        d3::view(&Mat4::perspective(0.62, W as f32 / H as f32, 0.5, 120.0).then_first(&eye));
        d3::ambient(0x707890, 0x584840);
        d3::fog(0xB8A8A0, 30.0, 75.0);
        d3::light(0, [0.6, 0.9, 0.3], 0.0, 0xFFE8C8, 0.75);
        let lamps: [[f32; 3]; 3] = core::array::from_fn(|i| {
            let a = t * 0.7 + i as f32 * 2.1;
            [cos(a) * 8.0, 2.2 + sin(a * 2.0) * 0.6, sin(a) * 8.0]
        });
        let colours = [0xFF6020, 0x40A0FF, 0xC040FF];
        for i in 0..3 {
            d3::light(1 + i as i32, lamps[i], 7.0, colours[i], 1.6);
        }
        let flags = if self.smooth { TEX_LINEAR } else { 0 };
        d3::image(&Image::new(&self.pixels, 32, (TILES * TILE) as i32, TILE as i32), self.pixels_version);
        d3::mesh(&self.ground, self.ground_version, flags);
        let places: Vec<Place> = (0..self.many).map(|i| self.place(i, t)).collect();
        d3::meshes(&self.stone, self.stone_version, &places, flags);
        let glow: [Stamp; 3] = core::array::from_fn(|i| Stamp::new(lamps[i], 0.35, colours[i] << 8 | 0xFF));
        d3::shapes(&d3::OCTAHEDRON, &glow, d3::UNLIT);
        // A pond, which is see-through and so comes last.
        let pond = Corner::new([0.0; 3], 0.0, 0.0, 0x60B0E090);
        let at = |x: f32, z: f32| Corner { at: [x, 0.12, z], ..pond };
        let (a, b, c, d) = (at(1.0, 9.0), at(9.0, 9.0), at(9.0, 1.0), at(1.0, 1.0));
        d3::tris(&[a, b, c, a, c, d], d3::GHOST);

        font(FONT_MICRO, 1);
        let how = if self.card { "GRAPHICS CARD" } else { "SOFTWARE" };
        text!(6, 6, 0xFFFFFFFF, "{how}   {} STONES", self.many);
        text!(6, H - 11, 0xFFFFFFC0, "Z: CARD OR SOFTWARE  X: SMOOTH  UP/DOWN: STONES  LEFT/RIGHT: TURN");
    }
}

cart!(Solids);
