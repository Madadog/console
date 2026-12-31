//! Draws the layer, who is in it, and what flies about.

use crate::arms::*;
use crate::art::{self, mix};
use crate::bodies::*;
use crate::cells::*;
use crate::figure::{self, Figure, Role};
use crate::foes::{Elite, Kind, Mode, Move, State, KINDS};
use crate::gen::biome;
use crate::dens::Twist;
use crate::light::*;
use crate::machines::{Beat, Gadget, HEAD};
use crate::maths::*;
use crate::mesh;
use crate::outside::{self, Look};
use crate::player::Act;
use crate::run::*;
use crate::shots::*;
use crate::site::*;
use crate::stalls::{Loot, StallKind, STALLS};
use crate::stuff::*;
use crate::tricks::Swung;
use amigo_sdk::d3::{Corner, Mat4, Place, Stamp};
use amigo_sdk::*;
use std::collections::HashMap;

pub const W: i32 = 480;
pub const H: i32 = 270;
/// How much of the height is seen at a distance of 1.
const LENS: f32 = 0.74;
/// Beyond this all is fog.
const FAR: f32 = 340.0;
/// How near something has to be to be made before anything is seen.
const FIRST: f32 = 350.0;

struct Kept {
    corners: Vec<Corner>,
    version: u32,
}

impl Kept {
    fn new(corners: Vec<Corner>) -> Kept {
        Kept { corners, version: d3::fresh() }
    }
    fn draw(&self, flags: u32) {
        if !self.corners.is_empty() {
            d3::mesh(&self.corners, self.version, flags);
        }
    }
    fn draw_at(&self, places: &[Place], flags: u32) {
        if !self.corners.is_empty() && !places.is_empty() {
            d3::meshes(&self.corners, self.version, places, flags);
        }
    }
}

/// A figure, and a mesh for each of its parts.
struct Cast {
    figure: Figure,
    parts: Vec<Kept>,
}

impl Cast {
    fn new(figure: Figure) -> Cast {
        let parts = figure.parts.iter().map(|p| {
            let [nx, ny, nz] = p.size;
            let mut out = Vec::new();
            let at = |x: i32, y: i32, z: i32| p.vox[(y as usize * nz + z as usize) * nx + x as usize];
            mesh::inked([nx, ny, nz], at, [0; 3], &mut out);
            Kept::new(out)
        }).collect();
        Cast { figure, parts }
    }
}

/// Dust, smoke and light: a soft round picture that turns to the eye.
struct Puff {
    p: V3,
    v: V3,
    size: f32,
    grow: f32,
    rgb: u32,
    life: f32,
    whole: f32,
    kind: usize,
}

struct Chip {
    p: V3,
    v: V3,
    size: f32,
    rgb: u32,
    life: f32,
    fall: f32,
}

struct Flash {
    p: V3,
    rgb: u32,
    power: f32,
    reach: f32,
}

/// A number that rises from whoever was hit.
pub struct Pop {
    pub p: V3,
    pub n: f32,
    pub t: u32,
    pub twice: bool,
}

pub struct Scene {
    atlas: Vec<u8>,
    atlas_version: u32,
    hard: Vec<Kept>,
    clear: Vec<Kept>,
    /// From each side of a chunk, to which others one may see.
    pass: Vec<[u8; 6]>,
    /// Chunks to be made again: 1 for their light, 2 because they changed, and 3
    /// those that never were.
    due: Vec<u8>,
    /// Those that never were, the nearest last.
    later: Vec<usize>,
    /// And those of them that would have been seen just now.
    missed: Vec<(f32, usize)>,
    /// Bodies by number, with how many cells they had.
    bodies: HashMap<u32, (usize, Kept)>,
    light: Light,
    heroes: Vec<Cast>,
    foes: Vec<Cast>,
    folk: Vec<Cast>,
    chest: Kept,
    lid: Kept,
    heart: Kept,
    meat: Kept,
    bag: Kept,
    arrow: Kept,
    bomb: Kept,
    bone: Kept,
    coin: Kept,
    gem: Kept,
    flask: Kept,
    /// What stands there to be browsed, by its kind.
    stalls: Vec<Kept>,
    ball: Kept,
    lance: Kept,
    borer: Kept,
    /// A press's head and a length of its rod; a trap; a coil; a slat of a belt.
    press: Kept,
    rod: Kept,
    trap: Kept,
    coil: Kept,
    slat: Kept,
    chips: Vec<Chip>,
    puffs: Vec<Puff>,
    flashes: Vec<Flash>,
    pub pops: Vec<Pop>,
    soft: Vec<Corner>,
    stamps: Vec<Stamp>,
    haze: Vec<Stamp>,
    view: Mat4,
    eye: V3,
    right: V3,
    up: V3,
    ahead: V3,
    tick: u32,
    rng: Rng,
    /// How much of the layer has been made, 0 to 1.
    pub ready: f32,
    /// How it looks outside, if this is.
    pub look: Option<Look>,
    /// The flag for whatever is solid.
    lit: u32,
    far: f32,
    /// The land past the edges.
    beyond: Kept,
    /// How much sky the eye has, and how bright lightning is just now.
    open: f32,
    bolt: f32,
}

fn v(a: V3) -> [f32; 3] {
    a.arr()
}

fn boxes(all: &[([f32; 3], [f32; 3], u32)]) -> Kept {
    let mut o = Vec::new();
    for &(lo, size, rgb) in all {
        let mut one = Vec::new();
        mesh::inked([1, 1, 1], |_, _, _| rgb | 1 << 24, [0; 3], &mut one);
        for c in &mut one {
            for k in 0..3 {
                c.at[k] = c.at[k] * size[k] + lo[k];
            }
        }
        o.extend(one);
    }
    Kept::new(o)
}

/// A bundle, tied at the top.
fn bag() -> Kept {
    let mut o = Vec::new();
    let at = |x: i32, y: i32, z: i32| {
        let r = [2.2, 3.1, 3.4, 3.1, 2.3, 1.1, 2.0][y as usize];
        if (x as f32 - 3.0).hypot(z as f32 - 3.0) > r { 0 } else if y == 5 { 0xC84838 | 1 << 24 } else if (x + y * 2 + z) % 4 == 0 { 0xE8D8A8 | 1 << 24 } else { 0xC8A868 | 1 << 24 }
    };
    mesh::inked([7, 7, 7], at, [0; 3], &mut o);
    for c in &mut o {
        c.at = [c.at[0] - 3.5, c.at[1] - 3.0, c.at[2] - 3.5];
    }
    Kept::new(o)
}

/// A joint on its bone.
fn meat() -> Kept {
    let mut v = vec![0u32; 5 * 9 * 5];
    for (y, z, x) in (0..9).flat_map(|y| (0..5).flat_map(move |z| (0..5).map(move |x| (y, z, x)))) {
        let d = (x as f32 - 2.0).hypot(z as f32 - 2.0);
        let r = [0.0, 0.0, 0.0, 1.6, 2.4, 2.6, 2.4, 2.0, 1.2][y];
        if y < 4 && d < 0.6 || y == 0 && d < 1.2 && z == 2 {
            v[(y * 5 + z) * 5 + x] = 0xE8E0C8 | 1 << 24;
        } else if d < r {
            v[(y * 5 + z) * 5 + x] = if (x + y + z) % 5 == 0 { 0xE0A070 } else { 0xB06038 } | 1 << 24;
        }
    }
    let mut o = Vec::new();
    mesh::inked([5, 9, 5], |x, y, z| v[((y * 5 + z) * 5 + x) as usize], [0; 3], &mut o);
    for c in &mut o {
        c.at = [c.at[0] - 2.5, c.at[1] - 4.0, c.at[2] - 2.5];
    }
    Kept::new(o)
}

/// Of rows of letters: a layer of cells each.
fn heart() -> Kept {
    let rows = ["..#.#..", ".#####.", ".#####.", "..###..", "...#..."];
    let at = |x: i32, y: i32, _: i32| {
        let c = rows[4 - y as usize].as_bytes()[x as usize];
        if c == b'#' { if x == 2 && y == 3 { 0xFFFFB0B0 } else { 0x1E83848 } } else { 0 }
    };
    let mut o = Vec::new();
    mesh::inked([7, 5, 2], |x, y, z| at(x, y, z) & 0x1FFFFFF, [0; 3], &mut o);
    for c in &mut o {
        c.at = [c.at[0] - 3.5, c.at[1] - 2.0, c.at[2] - 1.0];
    }
    Kept::new(o)
}

/// What stands in a room with cards on offer. Its front is to -z.
fn stall(k: StallKind) -> Kept {
    const WOODEN: u32 = 0x8A5A30;
    const PALE: u32 = 0xB88850;
    boxes(match k {
        StallKind::Armory => &[
            ([-8.0, 0.0, 0.0], [1.4, 16.0, 1.4], WOODEN), ([6.6, 0.0, 0.0], [1.4, 16.0, 1.4], WOODEN), ([-8.0, 12.0, -0.4], [16.0, 1.2, 1.0], PALE), ([-8.0, 4.0, -0.4], [16.0, 1.2, 1.0], PALE),
            ([-5.6, 2.0, -1.4], [0.9, 12.0, 0.9], 0xD8E4F0), ([-6.6, 4.6, -1.6], [2.9, 0.9, 1.2], 0xD8A840), ([-1.4, 1.0, -1.4], [0.9, 13.0, 0.9], 0x9C6838), ([-3.0, 11.4, -2.0], [4.0, 3.0, 2.0], 0xA0A8B8),
            ([3.2, 1.0, -1.4], [0.9, 15.0, 0.9], 0x9C6838), ([2.8, 15.0, -1.6], [1.7, 3.6, 1.2], 0xE8F0F8), ([-7.0, 0.0, -4.0], [14.0, 2.0, 5.0], 0x5A6070),
        ],
        StallKind::Altar => &[
            ([-7.0, 0.0, -4.0], [14.0, 2.0, 8.0], 0x4A4048), ([-5.4, 2.0, -2.8], [10.8, 5.0, 5.6], 0x5A4850), ([-7.0, 7.0, -4.0], [14.0, 1.6, 8.0], 0x6A5058), ([-3.4, 8.6, -2.0], [6.8, 0.5, 4.0], 0xC01818),
            ([-6.6, 8.6, -3.4], [1.2, 3.4, 1.2], 0xE8E0C8), ([5.4, 8.6, -3.4], [1.2, 2.4, 1.2], 0xE8E0C8), ([5.4, 8.6, 2.0], [1.2, 3.0, 1.2], 0xE8E0C8), ([-1.0, 2.0, -3.1], [2.0, 5.0, 0.5], 0xA01010),
        ],
        StallKind::Shop => &[
            ([-9.0, 0.0, -3.0], [18.0, 7.0, 6.0], WOODEN), ([-9.6, 7.0, -3.6], [19.2, 1.0, 7.2], PALE), ([-9.0, 8.0, 2.0], [1.2, 12.0, 1.2], WOODEN), ([7.8, 8.0, 2.0], [1.2, 12.0, 1.2], WOODEN),
            ([-10.0, 19.0, -5.0], [4.0, 1.2, 9.0], 0xC03830), ([-6.0, 19.0, -5.0], [4.0, 1.2, 9.0], 0xE8E0D0), ([-2.0, 19.0, -5.0], [4.0, 1.2, 9.0], 0xC03830), ([2.0, 19.0, -5.0], [4.0, 1.2, 9.0], 0xE8E0D0), ([6.0, 19.0, -5.0], [4.0, 1.2, 9.0], 0xC03830),
            ([-7.0, 8.0, -2.0], [2.4, 3.4, 2.4], 0x70D880), ([-3.6, 8.0, -1.6], [3.0, 2.4, 3.0], 0x302C38), ([1.0, 8.0, -2.0], [5.4, 1.0, 1.4], 0xD8E4F0), ([4.0, 8.0, 0.4], [2.4, 1.4, 1.6], 0xFFD060),
        ],
        StallKind::Cache => &[
            ([-6.0, 0.0, -4.0], [12.0, 8.0, 8.0], 0x507048), ([-6.3, 0.0, -4.3], [1.2, 8.3, 8.6], 0x9C6838), ([5.1, 0.0, -4.3], [1.2, 8.3, 8.6], 0x9C6838), ([-6.3, 3.4, -4.4], [12.6, 1.2, 8.8], 0x9C6838),
            ([-3.0, 8.0, -2.0], [3.0, 3.0, 3.0], 0x302C38), ([1.0, 8.0, -1.0], [2.4, 3.4, 2.4], 0x90E0FF), ([-1.2, 2.6, -4.7], [2.4, 2.8, 0.6], 0xFFE080),
        ],
        StallKind::Waystone => &[
            ([-5.0, 0.0, -4.0], [10.0, 2.0, 8.0], 0x6A7078), ([-3.6, 2.0, -2.4], [7.2, 9.0, 4.8], 0x808890), ([-3.0, 11.0, -2.0], [6.0, 7.0, 4.0], 0x8C949C), ([-2.0, 18.0, -1.5], [4.0, 3.0, 3.0], 0x98A0A8),
            // What is cut into it shines.
            ([-0.5, 4.0, -2.8], [1.0, 9.0, 0.6], 0x80F0E0), ([-2.2, 10.6, -2.8], [4.4, 1.0, 0.7], 0x80F0E0), ([-1.6, 14.0, -2.4], [3.2, 0.9, 0.6], 0x80F0E0), ([-0.4, 14.6, -2.4], [0.9, 2.4, 0.6], 0x80F0E0), ([-0.5, 5.0, 2.2], [1.0, 9.0, 0.6], 0x80F0E0),
        ],
        StallKind::Trial => &[
            ([-5.0, 0.0, -5.0], [10.0, 2.0, 10.0], 0x5A5068), ([-3.6, 2.0, -3.6], [7.2, 6.0, 7.2], 0x6A6080), ([-4.6, 8.0, -4.6], [9.2, 1.4, 9.2], 0x8A80A0), ([-4.9, 8.2, -4.9], [9.8, 0.5, 9.8], 0xC8A0FF),
            // A skull with a blade through it.
            ([-2.4, 9.4, -2.0], [4.8, 4.0, 4.4], 0xE8E0C8), ([-1.7, 11.0, -2.3], [1.2, 1.2, 0.5], 0x201828), ([0.5, 11.0, -2.3], [1.2, 1.2, 0.5], 0x201828), ([-0.5, 13.4, -0.2], [1.0, 9.0, 0.6], 0xD0D8E8), ([-2.0, 19.6, -0.4], [4.0, 1.0, 1.0], 0xC09040),
        ],
    })
}

fn place(m: &M3, at: V3, rgba: u32) -> Place {
    Place { x: v(m.0[0]), y: v(m.0[1]), z: v(m.0[2]), at: v(at), rgba }
}

/// Which way something fixed faces: anyhow, but always the same.
fn turned(p: V3) -> f32 {
    ((p.x * 0.07 + p.z * 0.13).sin() * 8.0).round() * std::f32::consts::FRAC_PI_4
}

/// Axes of something that points along `d`, its own -z.
fn along(d: V3, k: f32) -> M3 {
    let r = d.cross(if d.y.abs() > 0.99 { v3(1.0, 0.0, 0.0) } else { V3::UP }).unit();
    M3([r * k, r.cross(d) * k, d * -k])
}

impl Scene {
    pub fn new() -> Scene {
        Scene {
            atlas: art::atlas(),
            atlas_version: d3::fresh(),
            hard: Vec::new(),
            clear: Vec::new(),
            pass: Vec::new(),
            due: Vec::new(),
            later: Vec::new(),
            missed: Vec::new(),
            bodies: HashMap::new(),
            light: Light::new(),
            heroes: CLASSES.iter().map(|&c| Cast::new(figure::hero(c))).collect(),
            folk: (0..crate::folk::FOLK).map(|k| Cast::new(crate::cast::villager(k))).collect(),
            foes: KINDS.iter().map(|&k| Cast::new(figure::foe(k))).collect(),
            chest: boxes(&[
                ([-4.0, 0.0, -3.0], [8.0, 4.0, 6.0], 0x8A5A30), ([-4.3, 0.0, -3.3], [1.2, 4.2, 6.6], 0xD8A840), ([3.1, 0.0, -3.3], [1.2, 4.2, 6.6], 0xD8A840),
                ([-3.0, 3.0, -2.0], [6.0, 1.1, 4.0], 0x2A1A10),
            ]),
            lid: boxes(&[
                ([-4.0, 0.0, -6.0], [8.0, 2.4, 6.0], 0x9C6838), ([-4.3, 0.0, -6.3], [1.2, 2.7, 6.6], 0xE8B848), ([3.1, 0.0, -6.3], [1.2, 2.7, 6.6], 0xE8B848),
                ([-0.8, -1.0, -6.6], [1.6, 2.2, 1.0], 0xFFE080),
            ]),
            heart: heart(),
            meat: meat(),
            bag: bag(),
            arrow: boxes(&[([-0.25, -0.25, -1.0], [0.5, 0.5, 8.0], 0xC8A878), ([-0.5, -0.5, -2.4], [1.0, 1.0, 1.6], 0xD8E0E8), ([-0.8, -0.1, 5.4], [1.6, 0.2, 1.8], 0xE84848), ([-0.1, -0.8, 5.4], [0.2, 1.6, 1.8], 0xE84848)]),
            bomb: boxes(&[([-1.5, -1.5, -1.5], [3.0, 3.0, 3.0], 0x302C38), ([-0.5, 1.5, -0.5], [1.0, 1.0, 1.0], 0xC8A060), ([-1.6, -0.5, -1.6], [3.2, 0.8, 3.2], 0xC03A28)]),
            bone: boxes(&[([-0.6, -0.6, -2.5], [1.2, 1.2, 5.0], 0xEAE3CC), ([-1.2, -0.7, -3.4], [2.4, 1.4, 1.4], 0xEAE3CC), ([-1.2, -0.7, 2.0], [2.4, 1.4, 1.4], 0xEAE3CC)]),
            coin: boxes(&[([-1.2, -1.2, -0.35], [2.4, 2.4, 0.7], 0xFFD050), ([-0.6, -0.6, -0.5], [1.2, 1.2, 1.0], 0xFFF0A0)]),
            gem: boxes(&[([-1.0, -2.0, -1.0], [2.0, 4.0, 2.0], 0x90C8FF), ([-1.6, -1.0, -1.6], [3.2, 2.0, 3.2], 0x60A0F0)]),
            flask: boxes(&[([-1.3, -1.5, -1.3], [2.6, 2.6, 2.6], 0xE8E8F0), ([-0.5, 1.1, -0.5], [1.0, 1.4, 1.0], 0xC8A060)]),
            stalls: STALLS.iter().map(|&k| stall(k)).collect(),
            ball: boxes(&[([-2.0, -2.0, -2.0], [4.0, 4.0, 4.0], 0x606878), ([-3.0, -0.5, -0.5], [6.0, 1.0, 1.0], 0xB0B8C8), ([-0.5, -3.0, -0.5], [1.0, 6.0, 1.0], 0xB0B8C8), ([-0.5, -0.5, -3.0], [1.0, 1.0, 6.0], 0xB0B8C8)]),
            lance: boxes(&[([-0.4, -0.4, 0.0], [0.8, 0.8, 26.0], 0x8A5A30), ([-0.8, -0.3, -4.0], [1.6, 0.6, 4.5], 0xD8E4F0), ([-0.4, -0.3, -6.0], [0.8, 0.6, 2.2], 0xFFFFFF), ([-0.7, -0.7, 0.6], [1.4, 1.4, 1.4], 0xE84838)]),
            borer: boxes(&[([-2.0, -2.0, 0.0], [4.0, 4.0, 5.0], 0xC09040), ([-1.4, -1.4, -2.2], [2.8, 2.8, 2.2], 0xC8D0D8), ([-0.7, -0.7, -4.2], [1.4, 1.4, 2.0], 0xE8F0F8)]),
            press: boxes(&[
                ([-8.0, 0.0, -8.0], [16.0, 3.0, 16.0], 0x9098A8), ([-7.4, 3.0, -7.4], [14.8, 5.5, 14.8], 0xC08840), ([-8.0, 8.5, -8.0], [16.0, 1.5, 16.0], 0xE0B060),
                ([-8.2, 1.0, -5.0], [16.4, 1.0, 2.0], 0x505868), ([-8.2, 1.0, 3.0], [16.4, 1.0, 2.0], 0x505868),
            ]),
            rod: boxes(&[([-2.5, 0.0, -2.5], [5.0, 1.0, 5.0], 0xA0A8B8)]),
            trap: boxes(&[([-3.0, -3.0, -0.6], [6.0, 6.0, 1.6], 0x8A6A40), ([-1.6, -1.6, -1.0], [3.2, 3.2, 1.0], 0x201810)]),
            coil: boxes(&[
                ([-3.6, 3.0, -3.6], [7.2, 1.4, 7.2], 0xE09040), ([-3.6, 7.0, -3.6], [7.2, 1.4, 7.2], 0xE09040), ([-3.6, 11.0, -3.6], [7.2, 1.4, 7.2], 0xE09040), ([-3.6, 15.0, -3.6], [7.2, 1.4, 7.2], 0xE09040),
                ([-4.2, 23.0, -4.2], [8.4, 5.4, 8.4], 0xB0C8E0), ([-3.0, 28.4, -3.0], [6.0, 1.6, 6.0], 0xD0E4F8),
            ]),
            slat: boxes(&[([-5.8, 0.0, -1.3], [11.6, 0.7, 2.6], 0x4A4048)]),
            chips: Vec::new(),
            puffs: Vec::new(),
            flashes: Vec::new(),
            pops: Vec::new(),
            soft: Vec::new(),
            stamps: Vec::new(),
            haze: Vec::new(),
            view: Mat4::IDENTITY,
            eye: V3::ZERO,
            right: V3::ZERO,
            up: V3::UP,
            ahead: V3::ZERO,
            tick: 0,
            rng: Rng::new(11),
            ready: 0.0,
            look: None,
            lit: 0,
            far: FAR,
            beyond: Kept::new(Vec::new()),
            open: 1.0,
            bolt: 0.0,
        }
    }

    /// The run was put down and taken up again: the world looks as it did, but
    /// for what is marked, and nothing in it has the same number.
    pub fn again(&mut self) {
        self.bodies.clear();
    }

    pub fn reset(&mut self, r: &Run) {
        self.look = r.above().then(|| Look::of(r));
        self.lit = if r.above() { d3::DAYLIT } else { 0 };
        self.far = if r.above() { outside::FAR } else { FAR };
        self.beyond = Kept::new(r.layer.ground.as_ref().map_or(Vec::new(), outside::skirt));
        self.open = 1.0;
        self.bolt = 0.0;
        self.hard = (0..CHUNKS).map(|_| Kept::new(Vec::new())).collect();
        self.clear = (0..CHUNKS).map(|_| Kept::new(Vec::new())).collect();
        self.pass = vec![[63; 6]; CHUNKS];
        self.due = vec![3; CHUNKS];
        self.later.clear();
        self.missed.clear();
        self.bodies.clear();
        self.light = if r.above() { Light::under_the_sky() } else { Light::new() };
        self.chips.clear();
        self.puffs.clear();
        self.flashes.clear();
        self.pops.clear();
        self.ready = 0.0;
    }

    /// Makes the meshes of what has changed, the nearest first. True once all of
    /// the layer has been made for the first time.
    pub fn refresh(&mut self, r: &mut Run) -> bool {
        let w = &mut r.site.w;
        if self.ready < 1.0 {
            // At first nobody sees it: so much a tick as fits in one.
            let n = (self.ready * 100.0).round() as usize;
            let part = |n: usize, of: usize| n * CHUNKS / of..(n + 1) * CHUNKS / of;
            match n {
                0..=19 => {
                    self.eye = r.me.p;
                    part(n, 20).for_each(|k| self.light.look(w, k));
                }
                20..=29 => {
                    self.light.work(24);
                    if !self.light.settled() {
                        self.ready = (self.ready + 0.01).min(0.28);
                        return false;
                    }
                    self.ready = 0.3;
                    return false;
                }
                _ => {
                    let mut left = 180_000i32;
                    // What is far off can wait until one goes there: it is made
                    // bit by bit from then on.
                    let mid = |k: usize| low(chunk_at(k)) + v3(8.0, 8.0, 8.0);
                    let from = self.eye;
                    let (mut all, mut still) = (0, 0);
                    for k in (0..CHUNKS).filter(|&k| (mid(k) - from).len2() < FIRST * FIRST) {
                        all += 1;
                        if self.due[k] != 0 {
                            still += 1;
                            if left > 0 {
                                left -= self.make(w, k);
                            }
                        }
                    }
                    self.ready = 0.3 + 0.69 * (1.0 - still as f32 / all as f32);
                    if still == 0 {
                        self.ready = 1.0;
                        w.dirty.fill(false);
                    }
                    return still == 0;
                }
            }
            self.ready = ((n + 1) as f32 * 0.01).max(self.ready);
            return false;
        }
        for k in 0..CHUNKS {
            if w.dirty[k] {
                self.due[k] = 2;
            }
        }
        for k in self.light.work(10) {
            self.due[k] = self.due[k].max(1);
        }
        let eye = self.eye;
        let far = |k: usize| (low(chunk_at(k)) + v3(8.0, 8.0, 8.0) - eye).len();
        // Whatever broke is made at once, if it is near. What is merely lit
        // another way can wait.
        if (self.tick % 90 == 0 || self.later.is_empty()) && self.due.contains(&3) {
            self.later = (0..CHUNKS).filter(|&k| self.due[k] == 3).collect();
            self.later.sort_by_cached_key(|&k| -far(k) as i32);
        }
        let mut todo: Vec<(f32, usize)> = (0..CHUNKS).filter(|&k| matches!(self.due[k], 1 | 2)).map(|k| (far(k) + if self.due[k] == 1 { 90.0 } else { 0.0 }, k)).collect();
        todo.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut left = 26_000i32;
        for (d, k) in todo {
            if left <= 0 && d > 40.0 || left < -50_000 {
                break;
            }
            // Sand that runs a long way off is made anew now and then.
            if d > 70.0 && self.due[k] == 2 && (self.tick as usize + k) % (d as usize / 16) != 0 {
                continue;
            }
            if self.due[k] == 2 {
                self.light.look(w, k);
                w.dirty[k] = false;
            }
            left -= self.make(w, k);
        }
        let mut left = left.clamp(3_000, 10_000);
        // What is in view comes first, and may take longer.
        let mut missed = std::mem::take(&mut self.missed);
        if !missed.is_empty() {
            left += 20_000;
            missed.sort_by(|a, b| a.0.total_cmp(&b.0));
        }
        for (_, k) in missed {
            if left > 0 && self.due[k] == 3 {
                left -= self.make(w, k);
            }
        }
        while left > 0 {
            let Some(k) = self.later.pop() else { break };
            if self.due[k] == 3 {
                left -= self.make(w, k);
            }
        }
        let list = &r.site.bodies.list;
        self.bodies.retain(|id, _| list.iter().any(|b| b.id == *id));
        for b in list {
            let n = b.cells.len();
            if self.bodies.get(&b.id).is_none_or(|k| k.0 != n) {
                self.bodies.insert(b.id, (n, Kept::new(mesh::body(b))));
            }
        }
        false
    }

    /// Makes one. Says what that has taken, about.
    fn make(&mut self, w: &Cells, k: usize) -> i32 {
        self.due[k] = 0;
        let made = mesh::chunk(w, &self.light, k);
        let n = made.hard.len() + made.clear.len();
        self.pass[k] = made.pass;
        self.hard[k] = Kept::new(made.hard);
        self.clear[k] = Kept::new(made.clear);
        if !made.looked { 100 } else { 1500 + n as i32 * 2 }
    }

    // ---------------------------------------------------------- what flies about

    fn puff(&mut self, p: V3, v: V3, size: f32, grow: f32, rgb: u32, life: f32, kind: usize) {
        if self.puffs.len() < 260 {
            let v = v + self.rng.ball() * size * 0.5;
            self.puffs.push(Puff { p, v, size, grow, rgb, life, whole: life, kind });
        }
    }

    fn burst(&mut self, p: V3, n: u32, rgb: u32, speed: f32, size: f32) {
        for _ in 0..n {
            let v = self.rng.ball() * speed + V3::UP * speed * 0.4;
            let size = size * self.rng.between(0.6, 1.2);
            self.chips.push(Chip { p, v, size, rgb, life: self.rng.between(0.35, 0.9), fall: GRAVITY });
        }
    }

    pub fn tick(&mut self, r: &mut Run) {
        self.tick += 1;
        for (m, p, v) in std::mem::take(&mut r.site.crumbs) {
            if self.chips.len() > 500 || (p - self.eye).len() > 200.0 {
                continue;
            }
            let k = self.rng.f();
            let rgb = mix(info(m).dark, info(m).light, k);
            let (v, size) = (v + self.rng.ball() * 16.0, self.rng.between(0.3, 0.6));
            self.chips.push(Chip { p, v, size, rgb, life: 1.3, fall: GRAVITY });
            if self.rng.chance(0.12) {
                self.puff(p, v * 0.1, 2.0, 6.0, mix(rgb, 0xB0A8A0, 0.5), 0.7, art::SMOKY);
            }
        }
        let w = &r.site.w;
        for b in &mut self.chips {
            b.life -= DT;
            b.v.y -= b.fall * DT;
            let to = b.p + b.v * DT;
            if b.fall > 0.0 && w.solid(to) {
                b.v = v3(b.v.x * 0.5, b.v.y.abs() * 0.3, b.v.z * 0.5);
                b.life -= 0.04;
            } else {
                b.p = to;
            }
        }
        self.chips.retain(|b| b.life > 0.0);
        for p in &mut self.puffs {
            p.life -= DT;
            p.p += p.v * DT;
            p.v = p.v * 0.96;
            p.size += p.grow * DT;
        }
        self.puffs.retain(|p| p.life > 0.0);
        self.flashes.iter_mut().for_each(|f| f.power *= 0.86);
        self.flashes.retain(|f| f.power > 0.1);
        for p in &mut self.pops {
            p.t += 1;
            p.p.y += 0.22 / (1.0 + p.t as f32 * 0.06);
        }
        self.pops.retain(|p| p.t < 45);
        for i in 0..r.shots.len() {
            let s = &r.shots[i];
            if s.stuck.is_some() || self.puffs.len() > 200 {
                continue;
            }
            let (p, v) = (s.p, s.v * -0.05);
            match s.kind {
                Shell::Bolt(e) => {
                    self.puff(p, v, 2.2, -4.0, e.rgb(), 0.3, art::GLOW);
                    if self.tick % 2 == 0 {
                        self.burst(p, 1, e.rgb(), 8.0, 0.35);
                    }
                }
                Shell::Fire | Shell::Slag => self.puff(p, v, 2.6, -4.0, 0xFF8030, 0.35, art::GLOW),
                Shell::Bomb if s.age % 5 == 0 => self.burst(p + V3::UP * 2.5, 1, 0xFFE080, 14.0, 0.25),
                Shell::Arrow if s.lit => self.puff(p, v, 1.6, -3.0, 0xFF9030, 0.25, art::GLOW),
                _ => {}
            }
        }
        for f in &r.foes {
            if f.burn > 0 && self.tick % 5 == 0 {
                let p = f.a.mid() + self.rng.ball() * f.a.r;
                self.puffs.push(Puff { p, v: V3::UP * 14.0, size: 2.2, grow: -2.5, rgb: 0xFF7020, life: 0.5, whole: 0.5, kind: art::GLOW });
            }
            if f.chill > 0 && self.tick % 9 == 0 {
                let p = f.a.mid() + self.rng.ball() * f.a.r;
                self.puffs.push(Puff { p, v: V3::UP * -5.0, size: 1.4, grow: -1.0, rgb: 0xA0E0FF, life: 0.6, whole: 0.6, kind: art::GLOW });
            }
        }
        if r.arm.burn > 0 && self.tick % 4 == 0 {
            let p = r.me.mid() + self.rng.ball() * 3.0;
            self.puff(p, V3::UP * 14.0, 1.8, -2.0, 0xFF7020, 0.45, art::GLOW);
        }
        // Where the ceiling comes down soon.
        for o in &r.omens {
            if self.tick % 2 == 0 {
                let p = o.p + V3::UP * self.rng.between(10.0, 40.0) + self.rng.ball().flat() * 3.0;
                self.chips.push(Chip { p, v: V3::ZERO, size: 0.35, rgb: 0xA8A0A0, life: 0.8, fall: GRAVITY });
            }
        }
        // The spring, until it has been drunk from.
        if let (Some(p), false, 0) = (r.layer.shrine, r.drunk, self.tick % 9) {
            let p = p + self.rng.ball() * 6.0 + V3::UP * 4.0;
            self.puff(p, V3::UP * 9.0, 0.9, -0.5, 0x80FFC0, 1.2, art::GLOW);
        }
        if r.phase == Phase::Play && !r.sealed && self.tick % 6 == 0 {
            // And the way down breathes.
            let a = self.rng.between(0.0, 6.28);
            let p = r.layer.exit + v3(a.cos(), 0.0, a.sin()) * 14.0;
            if (p - self.eye).len() < 260.0 {
                self.puff(p, V3::UP * 12.0, 1.6, -0.8, 0xB070FF, 1.2, art::GLOW);
            }
        }
    }

    pub fn cue(&mut self, r: &Run, c: &Cue) {
        match *c {
            Cue::Stir(Stir::Blast(p, k)) => {
                self.flashes.push(Flash { p: p + V3::UP * 2.0, rgb: 0xFFB060, power: 14.0, reach: k * 5.0 });
                self.puff(p, V3::ZERO, k * 1.1, 30.0, 0xFFE0A0, 0.2, art::GLOW);
                self.puff(p, V3::ZERO, k * 0.4, 110.0, 0xFFD0A0, 0.3, art::RING);
                for _ in 0..10 {
                    let d = self.rng.ball();
                    let rgb = if self.rng.chance(0.4) { 0xFF9040 } else { 0x504840 };
                    self.puff(p + d * k * 0.4, d * 30.0 + V3::UP * 8.0, k * 0.36, 9.0, rgb, 0.9, art::SMOKY);
                }
                self.burst(p, 22, 0xFFB040, k * 7.0, 0.5);
            }
            Cue::Stir(Stir::Thud(p, m, speed, _)) => {
                let n = ((m * speed / 9000.0).cbrt() * 1.6) as u32;
                for _ in 0..n.min(9) {
                    let d = self.rng.ball().flat();
                    self.puff(p + d * (n as f32 * 1.3), d * 14.0, 2.0 + n as f32 * 0.5, 8.0, 0x908880, 0.9, art::SMOKY);
                }
            }
            Cue::Stir(Stir::Loose(p, n)) => {
                for _ in 0..(n / 160).clamp(1, 12) {
                    let d = self.rng.ball() * (n as f32).cbrt() * 0.6;
                    self.puff(p + d, V3::ZERO, 3.0, 7.0, 0x988F88, 1.0, art::SMOKY);
                }
            }
            Cue::Stir(Stir::Broke(p, m, n)) if n > 40 => {
                let rgb = mix(info(m).light, 0xA0A0A0, 0.4);
                for _ in 0..(n / 60).clamp(1, 6) {
                    let d = self.rng.ball() * 4.0;
                    self.puff(p + d, d, 3.0, 8.0, rgb, 0.7, art::SMOKY);
                }
            }
            Cue::Hit(p, n, twice) => {
                self.burst(p, if twice { 12 } else { 7 }, if twice { 0xFFE060 } else { 0xFFF0D0 }, 45.0, 0.4);
                self.puff(p, V3::ZERO, 3.5, 8.0, 0xFFF8E0, 0.12, art::GLOW);
                if self.pops.len() < 40 {
                    self.pops.push(Pop { p: p + V3::UP * 6.0 + self.rng.ball() * 3.0, n, t: 0, twice });
                }
            }
            Cue::Clang(p) => {
                self.burst(p, 9, 0xFFF0A0, 60.0, 0.3);
                self.puff(p, V3::ZERO, 2.5, 6.0, 0xFFFFFF, 0.1, art::GLOW);
            }
            Cue::Slain(p, k) => {
                let k = k.kit().r;
                self.burst(p, 20, 0xFFE8C0, 60.0, 0.5);
                self.puff(p, V3::ZERO, k, 40.0, 0xFFFFFF, 0.25, art::RING);
                self.puff(p, V3::UP * 10.0, k, 8.0, 0xB090D0, 0.6, art::SMOKY);
            }
            Cue::Slam(p) => {
                self.puff(p, V3::ZERO, 4.0, 70.0, 0xFFF0D0, 0.25, art::RING);
                for _ in 0..5 {
                    let d = self.rng.ball().flat() * 20.0;
                    self.puff(p, d, 3.0, 8.0, 0x988F88, 0.7, art::SMOKY);
                }
            }
            Cue::Dash => {
                for k in 0..4 {
                    self.puff(r.me.p + V3::UP * (2.0 + 3.0 * k as f32), V3::ZERO, 2.4, 3.0, 0xC8C0D0, 0.35, art::SMOKY);
                }
            }
            Cue::Land(v) if v > 60.0 => {
                for _ in 0..4 {
                    let d = self.rng.ball().flat() * 18.0;
                    self.puff(r.me.p, d, 1.6, 5.0, 0x989088, 0.5, art::SMOKY);
                }
            }
            Cue::Chest(p) => {
                self.burst(p + V3::UP * 5.0, 26, 0xFFD060, 50.0, 0.4);
                self.flashes.push(Flash { p: p + V3::UP * 8.0, rgb: 0xFFE080, power: 6.0, reach: 60.0 });
            }
            Cue::Level => {
                self.puff(r.me.mid(), V3::ZERO, 5.0, 60.0, 0xFFE080, 0.4, art::RING);
                self.flashes.push(Flash { p: r.me.mid(), rgb: 0xFFE080, power: 5.0, reach: 60.0 });
            }
            Cue::Heal(_) | Cue::Drink => {
                for _ in 0..7 {
                    let p = r.me.mid() + self.rng.ball() * 5.0;
                    self.puff(p, V3::UP * 14.0, 1.2, -1.0, 0x70FF90, 0.7, art::GLOW);
                }
            }
            Cue::Wake(p, k) => self.puff(p + V3::UP * k.kit().h, V3::UP * 6.0, 1.6, 2.0, 0xFF5040, 0.5, art::GLOW),
            Cue::Bolt(p) => {
                self.bolt = 1.3;
                self.flashes.push(Flash { p: p + V3::UP * 6.0, rgb: 0xC0D8FF, power: 16.0, reach: 120.0 });
                // From the clouds down, not straight.
                let mut q = p;
                for _ in 0..26 {
                    let n = q + V3::UP * 10.0 + self.rng.ball().flat() * 7.0;
                    for k in 0..6 {
                        self.puff(q.mix(n, k as f32 / 6.0), V3::ZERO, 1.9, -1.0, 0xE0ECFF, 0.3, art::GLOW);
                    }
                    q = n;
                }
                self.burst(p, 24, 0xFFE8A0, 70.0, 0.5);
            }
            Cue::Stone => {
                for s in r.stalls.iter().filter(|s| s.kind == StallKind::Waystone) {
                    self.puff(s.p + V3::UP * 12.0, V3::ZERO, 6.0, 60.0, 0x80F0E0, 0.5, art::RING);
                    self.burst(s.p + V3::UP * 14.0, 20, 0xF0FFF8, 40.0, 0.4);
                }
            }
            Cue::Fizz(p) => self.puff(p, V3::ZERO, 2.0, 7.0, 0xD8D0E0, 0.25, art::GLOW),
            Cue::Tier(_) => self.flashes.push(Flash { p: r.me.mid(), rgb: 0x90D8F0, power: 6.0, reach: 60.0 }),
            Cue::Arc(a, b) => {
                let to = b - a;
                let n = (to.len() / 1.6).clamp(3.0, 60.0) as u32;
                for k in 0..=n {
                    let p = a + to * (k as f32 / n as f32) + if k % n == 0 { V3::ZERO } else { self.rng.ball() * 1.3 };
                    self.puff(p, V3::ZERO, 0.9, -2.0, 0xD8F0FF, 0.16, art::GLOW);
                }
                self.flashes.push(Flash { p: b, rgb: 0xA0D0FF, power: 4.0, reach: 36.0 });
            }
            Cue::Burst(p, k, rgb) => {
                self.puff(p, V3::ZERO, k * 0.5, k * 3.0, rgb, 0.25, art::RING);
                self.burst(p, 14, rgb | 0xFF0000, k * 4.0, 0.45);
                for _ in 0..5 {
                    let d = self.rng.ball();
                    self.puff(p + d * k * 0.4, d * k, k * 0.3, 6.0, rgb, 0.5, art::SMOKY);
                }
                self.flashes.push(Flash { p, rgb, power: 5.0, reach: k * 3.5 });
            }
            Cue::Slash(p) => {
                let d = self.rng.ball().unit() * 8.0;
                for k in -5..=5 {
                    let k = k as f32 / 5.0;
                    self.puff(p + d * k, V3::ZERO, 1.8 * (1.1 - k.abs()), -3.0, 0xFFE8F0, 0.2, art::GLOW);
                }
            }
            Cue::Ghost(p, d) => {
                for k in 0..7 {
                    self.puff(p + d * (4.0 + 3.0 * k as f32), d * 12.0, 1.4 + k as f32 * 0.3, 2.0, 0xC8A0FF, 0.3, art::GLOW);
                }
            }
            Cue::Tear(p) => {
                self.burst(p, 16, 0xA09888, 40.0, 0.6);
                for _ in 0..4 {
                    let d = self.rng.ball() * 4.0;
                    self.puff(p + d, d, 3.0, 7.0, 0x989088, 0.6, art::SMOKY);
                }
            }
            Cue::Coin => self.burst(r.me.mid(), 3, 0xFFD060, 24.0, 0.3),
            Cue::Unsealed => {
                let p = r.layer.exit;
                self.puff(p, V3::ZERO, 8.0, 90.0, 0xC070FF, 0.6, art::RING);
                self.burst(p, 60, 0xC890FF, 70.0, 0.6);
            }
            _ => {}
        }
        self.chips.truncate(800);
    }

    pub fn on_screen(&self, p: V3) -> Option<(i32, i32)> {
        let c = self.view.apply(v(p));
        (c[3] > 0.3).then(|| ((W as f32 * 0.5 * (1.0 + c[0] / c[3])) as i32, (H as f32 * 0.5 * (1.0 - c[1] / c[3])) as i32))
    }

    // ------------------------------------------------------------------ drawing

    /// What something there is multiplied by to be lit as its surroundings are.
    fn shade(&self, p: V3) -> u32 {
        // Never so bright that a lantern on top of it is too much.
        let (l, sky) = self.light.both(p, V3::UP);
        let c = (l + v3(sky, sky, sky)) * 1.1 + v3(0.06, 0.06, 0.07);
        let most = c.x.max(c.y).max(c.z);
        // Outside the last is how much of it is the sky's.
        let day = if self.look.is_some() { (sky * 3.3 / (c.x + c.y + c.z)).clamp(0.0, 1.0) * 254.0 + 1.0 } else { 255.0 };
        colour(c * (0.72 / most.max(0.72)), day as u32)
    }

    /// By whose turn it is.
    pub fn draw(&mut self, r: &mut Run) {
        self.look = r.above().then(|| Look::of(r));
        let (mut fog, mut near) = (mix(biome(r.depth, r.seed).fog, 0, 0.35), 110.0);
        if let Some(l) = &self.look {
            // In a hole in the ground it is dark whatever the hour.
            let o = self.light.both(self.eye, V3::UP).1 / 0.9;
            self.open += (o.min(1.0) - self.open) * 0.06;
            fog = outside::hue(v3(0.03, 0.035, 0.05).mix(l.sky[2], self.open.powf(0.6)));
            (near, self.far) = (l.near, l.far);
        }
        cls(hex(fog));
        if self.ready < 1.0 {
            return;
        }
        let t = self.tick as f32;
        let shake = |a: f32, b: f32| ((t * a).sin() + (t * b).sin()) * r.shake;
        self.eye = r.eye() + v3(shake(1.9, 2.7), shake(2.3, 3.1), shake(2.1, 1.7)) * 0.28;
        let (mut yaw, mut pitch) = (r.yaw + shake(2.2, 1.3) * 0.004, r.pitch + shake(1.7, 2.9) * 0.004);
        if let Phase::Dead(t) = r.phase {
            // From above, on what is left.
            let k = (t as f32 / 60.0).min(1.0);
            self.eye = r.me.p + V3::UP * (12.0 + 26.0 * k) - V3::looking(r.yaw, 0.0) * (30.0 - 8.0 * k);
            if let Some(h) = r.site.w.cast(r.me.mid(), (self.eye - r.me.mid()).unit(), (self.eye - r.me.mid()).len()) {
                self.eye = r.me.mid() + (self.eye - r.me.mid()).unit() * (h.t - 1.0).max(0.0);
            }
            let d = r.me.mid() - self.eye;
            (yaw, pitch) = (d.yaw(), d.unit().y.asin());
        }
        let lens = Mat4::perspective(LENS, W as f32 / H as f32, 0.7, if r.above() { 1600.0 } else { 600.0 });
        self.view = lens.then_first(&Mat4::eye(v(self.eye), yaw, pitch));
        self.right = V3::looking(yaw + std::f32::consts::FRAC_PI_2, 0.0);
        self.ahead = V3::looking(yaw, pitch);
        self.up = self.right.cross(self.ahead);
        d3::image(&Image::new(&self.atlas, 32, art::SIDE as i32, art::SIDE as i32), self.atlas_version);
        d3::view(&self.view);
        let flash = self.bolt;
        self.bolt *= 0.8;
        if let Some(l) = &mut self.look {
            for c in &mut l.sky {
                *c = c.mix(v3(0.9, 0.93, 1.0), flash.min(0.8));
            }
            l.light = l.light.mix(v3(1.2, 1.25, 1.4), flash.min(1.0));
        }
        if let Some(l) = &self.look {
            outside::dome(l, self.eye, self.tick, self.right, self.up);
            outside::clouds(l, self.eye, self.ahead, self.tick, crate::atlas::world(r.seed));
        }
        let dim = if r.layer.twist == Twist::Dark { 0x484A58 } else { 0xFFFFFF };
        match &self.look {
            Some(l) => d3::ambient(outside::hue(l.light * 0.84), outside::hue(l.light.mix(l.sky[2], 0.2) * 0.62)),
            None => d3::ambient(dim, dim),
        }
        d3::fog(fog, near, self.far);
        d3::model(&Mat4::IDENTITY);
        self.lights(r);
        let row = |i: usize| v3(self.view.0[i], self.view.0[4 + i], self.view.0[8 + i]);
        let edges = [row(3) + row(0), row(3) - row(0), row(3) + row(1), row(3) - row(1)].map(V3::unit);
        let (eye, ahead, far) = (self.eye, self.ahead, self.far);
        let seen = |mid: V3, r: f32| {
            let to = mid - eye;
            to.dot(ahead) > -r && to.len2() < (far + r) * (far + r) && edges.iter().all(|e| to.dot(*e) > -r)
        };
        let mut near = self.open_to(eye, &seen);
        self.missed = near.iter().copied().filter(|n| self.due[n.1] == 3).collect();
        near.sort_by(|a, b| a.0.total_cmp(&b.0));
        for &(_, k) in &near {
            self.hard[k].draw(self.lit);
        }
        for b in &r.site.bodies.list {
            let Some((_, m)) = self.bodies.get(&b.id) else { continue };
            if seen(b.pos, b.radius) {
                // Whoever only lies there shows a hit like anybody.
                let hit = b.live && r.foes.iter().any(|f| f.limp.doll == b.doll && f.flash > 3);
                m.draw_at(&[place(&b.rot, b.pos - b.rot.apply(b.com), if hit { !0 } else { self.shade(b.pos + V3::UP * 2.0) })], self.lit);
            }
        }
        self.beyond.draw(self.lit);
        self.folk(r, &seen);
        self.stamps.clear();
        self.haze.clear();
        self.soft.clear();
        let mine = r.turn();
        for t in r.turns() {
            r.face(t);
            if t == mine || seen(r.me.mid(), 40.0) {
                self.player(r, t == mine);
            }
        }
        r.face(mine);
        self.things(r);
        self.little(r);
        for &(_, k) in near.iter().rev() {
            self.clear[k].draw(d3::GHOST);
        }
        self.see_through(r);
    }

    /// The chunks that may be seen from here, with how far they are: from the one
    /// the eye is in through whatever is open, and never back towards the eye.
    /// Rooms behind walls stay out of it.
    fn open_to(&self, eye: V3, seen: &dyn Fn(V3, f32) -> bool) -> Vec<(f32, usize)> {
        let n = [CX as i32, CY as i32, CZ as i32];
        let c = cell(eye * (1.0 / 16.0));
        let from: [i32; 3] = std::array::from_fn(|k| c[k].clamp(0, n[k] - 1));
        let number = |c: Cell| (c[1] as usize * CZ + c[2] as usize) * CX + c[0] as usize;
        // By which sides each was come in, and which may be left by.
        let mut been = vec![0u8; CHUNKS];
        let mut out = Vec::new();
        let mut todo: Vec<(Cell, u8)> = vec![(from, 63)];
        been[number(from)] = 64;
        while let Some((c, to)) = todo.pop() {
            for (s, d) in SIDES.iter().enumerate() {
                let axis = s / 2;
                if to >> s & 1 == 0 || (c[axis] - from[axis]) * d[axis] < 0 {
                    continue;
                }
                let next = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
                if !(0..n[axis]).contains(&next[axis]) {
                    continue;
                }
                let k = number(next);
                let side = s ^ 1;
                if been[k] >> side & 1 != 0 {
                    continue;
                }
                let mid = low(next) * 16.0 + v3(8.0, 8.0, 8.0);
                if been[k] == 0 {
                    if !seen(mid, 13.9) {
                        // 128: never mind it, whichever way one comes.
                        been[k] = 128 | 63;
                        continue;
                    }
                    if self.due[k] == 3 || !self.hard[k].corners.is_empty() || !self.clear[k].corners.is_empty() {
                        out.push(((mid - eye).len2(), k));
                    }
                }
                been[k] |= 1 << side;
                todo.push((next, self.pass[k][side]));
            }
        }
        let k = number(from);
        out.push((0.0, k));
        out
    }

    fn lights(&mut self, r: &Run) {
        // The lantern everybody carries down here.
        let flick = 1.0 + (self.tick as f32 * 0.13).sin() * 0.04 + (self.tick as f32 * 0.31).sin() * 0.03;
        // It hangs back a little, or the nearest wall would be all there is.
        let p = r.head() + (self.eye - r.head()) * 0.45 + V3::UP * 2.0;
        // By day nobody needs it.
        let dark = self.look.as_ref().map_or(1.0, |l| 1.0 - (l.light.y - 0.2).clamp(0.0, 0.8) / 0.8 * (self.light.both(r.head(), V3::UP).1 / 0.75).min(1.0));
        d3::light(0, v(p), 110.0, 0xFFD8A0, 1.9 * flick * dark);
        let mut all: Vec<(f32, V3, u32, f32, f32)> = Vec::new();
        let far = |p: V3| (p - self.eye).len();
        for f in &self.flashes {
            all.push((far(f.p) - 60.0, f.p, f.rgb, f.power, f.reach));
        }
        // Flames, a few of the many.
        let gas = &r.site.w.gas;
        let mut fires: Vec<(V3, f32)> = Vec::new();
        for &i in gas.iter().step_by(gas.len() / 260 + 1) {
            if r.site.w.mat[i as usize] == FIRE {
                let p = middle(crate::cells::place(i as usize));
                match fires.iter_mut().find(|f| (f.0 - p).len2() < 200.0) {
                    Some(f) => f.1 += 1.0,
                    None => fires.push((p, 1.0)),
                }
            }
        }
        for (p, n) in fires {
            let k = (n * 0.5).min(3.0) + (self.tick as f32 * 0.41 + p.x).sin() * 0.3;
            all.push((far(p), p + V3::UP * 2.0, 0xFF8030, 1.5 + k, 34.0 + n.min(10.0)));
        }
        for s in r.shots.iter().filter(|s| s.stuck.is_none()) {
            let (rgb, k) = match s.kind {
                Shell::Bolt(e) => (e.rgb(), 4.0),
                Shell::Fire | Shell::Slag => (0xFF8030, 4.0),
                Shell::Crescent => (0xA0E0FF, 4.0),
                Shell::Bomb => (0xFFC060, 2.0 + (s.age as f32 * 0.6).sin()),
                Shell::Arrow if s.lit => (0xFF9040, 3.0),
                Shell::Flask(t) => (crate::hud::tint_tool(t), 2.0),
                Shell::Borer => (0xFFC060, 3.0),
                Shell::Orb => (0xA070FF, 4.0),
                Shell::Shard => (0x90D8FF, 2.0),
                Shell::Spit => (0xA0E040, 2.5),
                _ => continue,
            };
            all.push((far(s.p), s.p, rgb, k, 42.0));
        }
        for f in r.foes.iter() {
            match f.kind {
                Kind::Smelter => all.push((far(f.a.mid()), f.a.mid() + V3::looking(f.yaw, 0.0) * 9.0, 0xFF7020, 4.0, 60.0)),
                Kind::King => all.push((far(f.a.mid()), f.a.mid() + V3::looking(f.yaw, 0.0) * 8.0, 0xA060FF, 3.0, 55.0)),
                Kind::Engine => all.push((far(f.a.mid()), f.a.p + V3::UP * 12.0 + V3::looking(f.yaw, 0.0) * 20.0, 0xFF8030, 4.0 + (self.tick as f32 * 0.3).sin(), 70.0)),
                Kind::Gazer if matches!(f.state, State::Wind(_) | State::Do(_)) => all.push((far(f.a.mid()), f.a.mid() + V3::looking(f.yaw, 0.0) * 9.0, 0xFFA040, 3.5, 50.0)),
                Kind::Coil if matches!(f.state, State::Wind(_)) => all.push((far(f.a.mid()), f.a.p + V3::UP * 20.0, 0x90D0FF, 1.0 + f.t as f32 * 0.06, 50.0)),
                _ if f.elite == Some(Elite::Molten) => all.push((far(f.a.mid()) + 15.0, f.a.mid(), 0xFF7020, 2.0, 34.0)),
                Kind::Bomber if matches!(f.state, State::Wind(_)) => all.push((far(f.a.mid()), f.a.mid(), 0xFF6040, 3.0 + 2.0 * (f.t as f32 * 0.8).sin(), 40.0)),
                _ => {}
            }
        }
        for s in r.stalls.iter().filter(|s| !s.used) {
            all.push((far(s.p) + 20.0, s.p + V3::UP * 16.0 + V3::looking(turned(s.p), 0.0) * 12.0, mix(s.kind.rgb(), 0xFFFFFF, 0.5), 1.2, 40.0));
        }
        for t in r.turns().filter(|&t| t != r.turn() && r.is_up(t)) {
            // Each has a lantern of their own.
            let p = r.body(t).p + V3::UP * 15.0;
            all.push((far(p) - 20.0, p, 0xFFD8A0, 1.5 * flick * dark, 90.0));
        }
        for q in r.tricks.rifts.iter().chain(r.party.rest.iter().flat_map(|o| &o.tricks.rifts)) {
            all.push((far(q.p) - 30.0, q.p, 0xA060FF, 5.0 + (self.tick as f32 * 0.7).sin(), 60.0));
        }
        all.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut most = d3::LIGHTS as usize;
        if let Some(l) = &self.look {
            most -= 1;
            d3::light(most as i32, v(l.sun), 0.0, if l.night > 0.7 { 0xA8C0FF } else { mix(0xFF9850, 0xFFF4DC, (l.sun.y * 1.8).min(1.0)) }, l.power);
        }
        for i in 1..most {
            match all.get(i - 1) {
                Some(l) => d3::light(i as i32, v(l.1), l.4, l.2, l.3),
                None => d3::light(i as i32, [0.0; 3], 0.0, 0, 0.0),
            }
        }
    }

    fn folk(&mut self, r: &Run, seen: &dyn Fn(V3, f32) -> bool) {
        for (n, cast) in self.foes.iter().enumerate() {
            let mut places: Vec<Vec<Place>> = vec![Vec::new(); cast.parts.len()];
            let mut faint: Vec<Vec<Place>> = vec![Vec::new(); cast.parts.len()];
            for f in r.foes.iter().filter(|f| f.kind as usize == n && !f.hidden() && !f.limp.lies() && seen(f.a.mid(), f.a.h.max(18.0))) {
                let rgba = if f.flash > 3 {
                    !0
                } else if f.frozen > 0 {
                    0xA0E0FFFF
                } else if f.chill > 0 {
                    0x90C0FFFF
                } else if r.wonders.slow > 0 {
                    0xE0C890FF
                } else if f.poison > 0 && self.tick % 24 < 12 {
                    0xA0E070FF
                } else if f.bleed > 0 && self.tick % 20 < 5 {
                    0xFF7070FF
                } else if f.state == State::Wind(Move::Fuse) && f.t % 8 < 4 {
                    0xFF9080FF
                } else if let Some(e) = f.elite {
                    // Its mark shows in all of it, more and less.
                    let k = 0.45 + 0.2 * (self.tick as f32 * 0.08 + f.id as f32).sin();
                    let s = self.shade(f.a.mid());
                    mix(s >> 8, e.text().1, k) << 8 | 255
                } else {
                    self.shade(f.a.mid())
                };
                // Some can hardly be seen, until they strike.
                let alpha = f.faint();
                let to = if alpha < 255 { &mut faint } else { &mut places };
                for (k, (m, at)) in cast.figure.stand(&f.pose()).into_iter().enumerate() {
                    to[k].push(place(&m, at, if alpha < 255 { rgba & !0xFF | alpha } else { rgba }));
                }
            }
            for (k, p) in places.iter().enumerate() {
                cast.parts[k].draw_at(p, self.lit);
                cast.parts[k].draw_at(&faint[k], d3::GHOST);
            }
        }
        for f in r.folk.there.iter().filter(|f| !f.inside && seen(f.a.p + V3::UP * f.up, 20.0)) {
            let mut q = crate::figure::Pose::at(f.a.p + V3::UP * f.up, f.yaw);
            (q.walk, q.pace) = (f.walk, if f.up > 0.0 { 0.5 } else { f.pace });
            let beat = self.tick as f32 * 0.05 + f.who as f32 * 1.7;
            q.look = beat.sin() * 0.06;
            let talks = r.folk.said.as_ref().is_some_and(|s| s.who == f.who && s.t < 90);
            if f.scared > 0 {
                (q.right, q.left) = (2.7, 2.7);
            } else if f.chore.is_some_and(|c| c.t > 0) && f.pace < 0.3 {
                // Up it goes, and down on the nail.
                let k = (self.tick as f32 / crate::mend::STROKE as f32).fract();
                (q.right, q.left) = (0.6 + 1.6 * if k < 0.7 { k / 0.7 } else { (1.0 - k) / 0.3 }, 0.9);
            } else if talks {
                q.right = 0.6 + (self.tick as f32 * 0.25).sin() * 0.4;
                q.look += (self.tick as f32 * 0.3).sin() * 0.1;
            } else if f.who == crate::folk::HESTER {
                q.right = 0.8;
            }
            let rgba = self.shade(f.a.mid() + V3::UP * f.up);
            let cast = &self.folk[f.who];
            for (k, (m, at)) in cast.figure.stand(&q).into_iter().enumerate() {
                cast.parts[k].draw_at(&[place(&m, at, rgba)], self.lit);
            }
        }
    }

    /// Whoever's turn it is, and what belongs to them.
    fn player(&mut self, r: &Run, mine: bool) {
        self.swings(r);
        self.strings(r);
        if r.hero.class == Class::Flail && !(r.first && mine && r.tricks.ball.way == Swung::Rest) && !matches!(r.phase, Phase::Dead(_)) {
            self.ball.draw_at(&[place(&along(V3::looking(r.tricks.ball.turn, 0.4), if r.tricks.ball.way == Swung::Rest { 0.8 } else { 1.0 }), self.ball_at(r), self.shade(r.me.mid()))], self.lit);
        }
        if let Some(l) = &r.tricks.lance {
            // `p` is where its point is.
            self.lance.draw_at(&[place(&along(l.d, 1.0), l.p - l.d * 5.0, self.shade(l.p - l.d * 8.0))], self.lit);
        }
        if let Some(d) = &r.tricks.decoy {
            // Somebody very like the player, but of straw.
            let mut q = crate::figure::Pose::at(d.a.p, d.yaw);
            (q.right, q.left) = (0.4 + (self.tick as f32 * 0.2).sin() * 0.4, 0.4);
            let cast = &self.heroes[r.hero.class as usize];
            for (k, (m, at)) in cast.figure.stand(&q).into_iter().enumerate() {
                if d.shadow {
                    cast.parts[k].draw_at(&[place(&m, at, 0x8060C0B0)], d3::GHOST);
                    continue;
                }
                cast.parts[k].draw_at(&[place(&m, at, if d.t < 60 && d.t % 8 < 4 { 0xFFA0A0FF } else { 0xE8C890FF })], self.lit);
            }
        }
        if matches!(r.phase, Phase::Dead(_)) {
            return;
        }
        let cast = &self.heroes[r.hero.class as usize];
        let close = r.first && mine;
        if !close && (self.eye - r.head()).len() < 11.0 {
            return;
        }
        let blink = r.arm.safe > 0 && r.arm.flash == 0 && r.arm.safe % 6 < 2;
        if blink {
            return;
        }
        let rgba = if r.arm.flash > 8 { 0xFF8070FF } else if r.stony() { 0xB0A898FF } else if r.arm.frozen > 0 { 0xA0E0FFFF } else { self.shade(r.me.mid()) };
        for (k, (m, at)) in cast.figure.stand(&r.stance()).into_iter().enumerate() {
            // The spear that was thrown is no longer in hand.
            if r.tricks.lance.is_some() && cast.figure.parts[k].role == Role::Held {
                continue;
            }
            // Through one's own eyes: only what is in hand.
            if close && !matches!(cast.figure.parts[k].role, Role::ArmR | Role::Held | Role::Shield) {
                continue;
            }
            // And that further out, or it would fill half the view.
            let at = if close { at + V3::looking(r.yaw, r.pitch) * 8.0 + V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0) * 1.5 - V3::UP * 3.0 } else { at };
            cast.parts[k].draw_at(&[place(&m, at, rgba)], self.lit);
        }
    }

    fn things(&mut self, r: &Run) {
        for (p, open) in &r.chests {
            let rgba = self.shade(*p + V3::UP * 5.0);
            // Its front to the middle of the room, more or less: to whoever comes.
            let m = along(V3::looking((p.x * 0.37).sin() * 0.4, 0.0), 1.0);
            self.chest.draw_at(&[place(&m, *p, rgba)], self.lit);
            let (s, c) = (if *open { -1.75f32 } else { 0.0 }).sin_cos();
            let lid = M3([m.0[0], m.0[1] * c - m.0[2] * s, m.0[1] * s + m.0[2] * c]);
            self.lid.draw_at(&[place(&lid, *p + m.apply(v3(0.0, 4.0, 3.0)), rgba)], self.lit);
        }
        for s in &r.stalls {
            let rgba = self.shade(s.p + V3::UP * 8.0);
            self.stalls[s.kind as usize].draw_at(&[place(&along(V3::looking(turned(s.p), 0.0), 1.0), s.p, rgba)], self.lit);
        }
        self.machines(r);
        let turn = self.tick as f32 * 0.06;
        let mut bags = Vec::new();
        let (mut hearts, mut meat, mut coins, mut gems, mut flasks) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for h in r.drops.iter().filter(|h| h.age < 3300 || h.age % 10 < 6) {
            let bob = (h.age as f32 * 0.08).sin() * 0.5;
            let m = |k: f32| along(V3::looking(turn + h.p.x, 0.0), k);
            match h.what {
                Loot::Morsel => meat.push(place(&m(0.8), h.p + V3::UP * (2.0 + bob), !0)),
                Loot::Keepsake => bags.push(place(&m(1.2), h.p + V3::UP * (3.0 + bob), !0)),
                Loot::Heart => hearts.push(place(&m(0.75), h.p + V3::UP * (2.6 + bob), !0)),
                Loot::Coins(n) => coins.push(place(&m((0.7 + n as f32 * 0.03).min(1.3)), h.p + V3::UP * (1.6 + bob * 0.5), !0)),
                Loot::Mod(k) => gems.push(place(&m(1.1), h.p + V3::UP * (3.4 + bob), crate::hud::tint_mod(k) << 8 | 255)),
                Loot::Tool(k) => flasks.push(place(&m(1.0), h.p + V3::UP * (2.4 + bob), crate::hud::tint_tool(k) << 8 | 255)),
            }
        }
        self.heart.draw_at(&hearts, d3::UNLIT);
        self.meat.draw_at(&meat, d3::UNLIT);
        self.bag.draw_at(&bags, d3::UNLIT);
        self.coin.draw_at(&coins, d3::UNLIT);
        self.gem.draw_at(&gems, d3::UNLIT);
        let (mut arrows, mut bombs, mut bones) = (Vec::new(), Vec::new(), Vec::new());
        for s in &r.shots {
            let rgba = self.shade(s.p);
            match s.kind {
                Shell::Arrow => arrows.push(place(&along(s.v.unit(), 0.9), s.p, rgba)),
                Shell::Bomb => {
                    let hot = s.age > 60 && s.age % 8 < 4;
                    let k = s.age.min(40) as f32 * 0.2;
                    bombs.push(place(&along(V3::looking(k, k), 1.0), s.p + V3::UP * 1.2, if hot { 0xFFA090FF } else { rgba | 0x30303000 }));
                }
                Shell::Flask(k) => flasks.push(place(&along(V3::looking(s.age as f32 * 0.3, s.age as f32 * 0.4), 1.0), s.p, crate::hud::tint_tool(k) << 8 | 255)),
                Shell::Borer => {
                    let m = along(s.v.unit(), 1.4);
                    let (sin, cos) = (s.age as f32 * 0.9).sin_cos();
                    self.borer.draw_at(&[place(&M3([m.0[0] * cos + m.0[1] * sin, m.0[1] * cos - m.0[0] * sin, m.0[2]]), s.p, rgba)], self.lit);
                }
                Shell::Bone => bones.push(place(&along(V3::looking(s.age as f32 * 0.5, 0.3), 1.0), s.p, 0xE8D8FFFF)),
                _ => {}
            }
        }
        self.flask.draw_at(&flasks, self.lit);
        self.arrow.draw_at(&arrows, self.lit);
        self.bomb.draw_at(&bombs, self.lit);
        self.bone.draw_at(&bones, self.lit);
    }

    fn machines(&mut self, r: &Run) {
        let (mut heads, mut rods, mut traps, mut coils, mut slats) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for m in r.machines.iter().filter(|m| !m.broken && (m.p - self.eye).len() < self.far) {
            match m.what {
                Gadget::Press(_) => {
                    let low = m.p.y - HEAD.1 - m.out;
                    let rgba = self.shade(v3(m.p.x, low - 2.0, m.p.z));
                    heads.push(place(&along(v3(0.0, 0.0, -1.0), 1.0), v3(m.p.x, low, m.p.z), rgba));
                    if m.out > 0.1 {
                        let mut q = along(v3(0.0, 0.0, -1.0), 1.0);
                        q.0[1] = q.0[1] * m.out;
                        rods.push(place(&q, v3(m.p.x, low + HEAD.1, m.p.z), rgba));
                    }
                }
                Gadget::Darts => traps.push(place(&along(m.d, 1.0), m.p, if m.beat == Beat::Warn { 0xFFC0A0FF } else { self.shade(m.p + m.d * 2.0) })),
                Gadget::Dynamo => {
                    let hot = m.beat == Beat::Warn && m.t % 8 < 4;
                    coils.push(place(&along(v3(0.0, 0.0, -1.0), 1.0), m.p, if hot { 0xC0E8FFFF } else { self.shade(m.p + V3::UP * 12.0) }));
                }
                Gadget::Belt(long) => {
                    let (long, step) = (long as f32, 4.0);
                    let off = (self.tick as f32 * 0.4) % step;
                    let q = along(m.d, 1.0);
                    let mut t = -long + off;
                    while t < long {
                        let p = m.p + m.d * t;
                        slats.push(place(&q, p, self.shade(p + V3::UP * 3.0)));
                        t += step;
                    }
                }
                Gadget::Vent | Gadget::Spout(_) => {}
            }
        }
        self.press.draw_at(&heads, self.lit);
        self.rod.draw_at(&rods, self.lit);
        self.trap.draw_at(&traps, self.lit);
        self.coil.draw_at(&coils, self.lit);
        self.slat.draw_at(&slats, self.lit);
    }

    /// Where the flail's ball is: on its way, or hanging from the hand.
    fn ball_at(&self, r: &Run) -> V3 {
        if r.tricks.ball.way != Swung::Rest || r.arm.act == Act::Swing {
            r.tricks.ball.p
        } else {
            let side = V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0);
            let sway = (r.arm.walk * 3.0).sin() * r.arm.pace;
            r.me.p + side * 5.0 + V3::looking(r.yaw, 0.0) * (3.5 + sway) + V3::UP * 4.0
        }
    }

    /// A chain, or a rope, from one place to another.
    fn string(&mut self, a: V3, b: V3, rgb: u32, sag: f32) {
        let n = ((b - a).len() / 1.5).clamp(2.0, 120.0) as u32;
        for k in 0..=n {
            let f = k as f32 / n as f32;
            let p = a + (b - a) * f - V3::UP * (sag * 4.0 * f * (1.0 - f));
            self.stamps.push(Stamp::new(v(p), if k % 2 == 0 { 0.45 } else { 0.28 }, rgb << 8 | 255));
        }
    }

    /// What somebody's flail and grapple hang from, and the web on them.
    fn strings(&mut self, r: &Run) {
        let side = V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0);
        if r.hero.class == Class::Flail && !(r.first && r.tricks.ball.way == Swung::Rest) && !matches!(r.phase, Phase::Dead(_)) {
            let hand = r.me.p + side * 4.0 + V3::UP * if r.tricks.ball.way == Swung::Spin { 16.0 } else { 9.0 };
            self.string(hand, self.ball_at(r), 0x8890A0, if r.tricks.ball.way == Swung::Rest { 0.5 } else { 0.0 });
        }
        if let Some(h) = &r.tricks.hook {
            self.string(r.me.p + side * 3.5 + V3::UP * 9.0, h.p, 0xA8B0C0, 0.0);
        }
        if r.arm.web > 0 {
            for k in 0..10 {
                let a = k as f32 * 0.63;
                self.stamps.push(Stamp::new(v(r.me.p + v3(a.cos() * 3.6, 2.0 + (k * 7 % 10) as f32, a.sin() * 3.6)), 0.4, 0xE8E8F0FF));
            }
        }
    }

    fn little(&mut self, r: &Run) {
        for b in &self.chips {
            let lit = b.rgb & 0xFF0000 == 0xFF0000;
            let rgba = if lit { b.rgb << 8 | 255 } else { colour(rgb3(b.rgb) * 0.75, 255) };
            self.stamps.push(Stamp::new(v(b.p), b.size * (b.life * 3.0).min(1.0), rgba));
        }
        let w = &r.site.w;
        let step = w.gas.len() / 5000 + 1;
        for &i in w.gas.iter().skip(self.tick as usize % step).step_by(step) {
            let (m, life) = (w.mat[i as usize], w.aux[i as usize] & 127);
            let p = middle(crate::cells::place(i as usize));
            if (p - self.eye).len2() > self.far * self.far || (p - self.eye).dot(self.ahead) < 0.0 {
                continue;
            }
            let h = hash(i as i32, self.tick as i32 / 3, 5);
            match m {
                FIRE => {
                    let k = (life as f32 / 34.0).min(1.0);
                    let rgb = mix(mix(0xC02808, 0xFF8018, (k * 2.0).min(1.0)), 0xFFE890, (k * 2.0 - 1.0).max(0.0) * (h & 255) as f32 / 255.0);
                    self.stamps.push(Stamp::new(v(p), 0.32 + k * 0.28, rgb << 8 | 255));
                }
                SMOKE | STEAM => {
                    let k = (life as f32 / 60.0).min(1.0);
                    let rgb = if m == SMOKE { 0x383438 } else { 0xB0C0D0 };
                    self.haze.push(Stamp::new(v(p), 0.75, rgb << 8 | (20.0 + 60.0 * k) as u32));
                }
                METHANE => self.haze.push(Stamp::new(v(p), 0.9, 0x90C06018)),
                _ => {}
            }
        }
        for f in r.folk.there.iter().filter(|f| f.up > 0.0 && !f.inside) {
            // Two rails and the rungs between them.
            let (d, side) = (V3::looking(f.yaw, 0.0), V3::looking(f.yaw + std::f32::consts::FRAC_PI_2, 0.0));
            let (foot, top) = (f.a.p + d * 3.0, f.a.p + d * 4.5 + V3::UP * (f.ladder + 6.0));
            for s in [-2.6, 2.6] {
                self.string(foot + side * s, top + side * s, 0x9A7248, 0.0);
            }
            let n = (f.ladder / 3.5) as i32 + 1;
            for k in 1..=n {
                let p = foot.mix(top, k as f32 / (n + 1) as f32);
                for i in -2..=2 {
                    self.stamps.push(Stamp::new(v(p + side * i as f32), 0.45, 0xB08858FF));
                }
            }
        }
        for s in &r.shots {
            match s.kind {
                Shell::Bolt(e) => self.stamps.push(Stamp::new(v(s.p), 1.1, mix(e.rgb(), 0xFFFFFF, 0.5) << 8 | 255)),
                Shell::Fire | Shell::Slag => self.stamps.push(Stamp::new(v(s.p), 1.3, 0xFFD070FF)),
                Shell::Orb => self.stamps.push(Stamp::new(v(s.p), 1.0, 0xE8D8FFFF)),
                Shell::Spit => self.stamps.push(Stamp::new(v(s.p), 1.2, 0xB8F060FF)),
                Shell::Clod => self.stamps.push(Stamp::new(v(s.p), 2.0, colour(rgb3(0xD8B060) * 0.7, 255))),
                Shell::Shard | Shell::Dart => {
                    let (d, rgb) = (s.v.unit(), if s.kind == Shell::Shard { 0xD0F4FFFF } else { 0xE0C8A0FF });
                    for k in 0..5 {
                        self.stamps.push(Stamp::new(v(s.p - d * (k as f32 * 0.8)), 0.55 - 0.07 * k as f32, rgb));
                    }
                }
                Shell::Web => {
                    for k in 0..12 {
                        let a = k as f32 * 0.52 + s.age as f32 * 0.1;
                        let o = (self.right * a.cos() + self.up * a.sin()) * if k % 2 == 0 { 3.2 } else { 1.7 };
                        self.stamps.push(Stamp::new(v(s.p + o), 0.35, 0xF0F0F8FF));
                    }
                }
                _ => {}
            }
        }
        for f in &r.foes {
            // What some hang on, and what one looks out with.
            let top = f.a.p + V3::UP * f.a.h;
            if f.kind == Kind::Sentry && f.mode == Mode::Hang && f.home.y > top.y {
                self.string(top, v3(top.x, f.home.y, top.z), 0x8890A0, 0.0);
            }
            if f.kind == Kind::Spider && f.state == State::Do(Move::Drop) && f.home.y > top.y {
                self.string(top, v3(top.x, f.home.y + 8.0, top.z), 0xD8D8E0, 0.0);
            }
            if f.kind == Kind::Lurker && matches!(f.state, State::Do(_)) {
                let from = r.mouth(f);
                let to = if f.state == State::Do(Move::Gulp) { r.me.mid() } else { from + f.at * (f.tally as f32 * 0.1) };
                self.string(from, to, 0xE06078, 0.0);
                self.stamps.push(Stamp::new(v(to), 1.3, 0xF08090FF));
            }
            if f.kind == Kind::Crow && f.load > 0 {
                self.stamps.push(Stamp::new(v(f.a.p + f.ahead() * 3.5 + V3::UP), 0.8, 0xFFD35AFF));
            }
        }
        d3::shapes(&d3::CUBE, &self.stamps, d3::UNLIT);
        d3::shapes(&d3::CUBE, &self.haze, d3::GHOST | d3::UNLIT);
    }

    /// A picture that turns to the eye. `at` is its left top in the atlas.
    fn card(out: &mut Vec<Corner>, p: V3, r: V3, u: V3, (l, t): (f32, f32), wide: f32, rgba: u32) {
        let c = |a: f32, b: f32| Corner::new(v(p + r * a + u * b), l + 0.05 + (a * 0.5 + 0.5) * (wide - 0.1), t + 0.05 + (0.5 - b * 0.5) * (wide - 0.1), rgba);
        let q = [c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)];
        out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
    }

    /// The trail of a blade: a piece of a ring about `p`, in the plane of `a` and
    /// `b`, from one angle to another, fading towards the first.
    fn arc(out: &mut Vec<Corner>, p: V3, a: V3, b: V3, (from, to): (f32, f32), (r0, r1): (f32, f32), rgb: u32, alpha: f32) {
        let (l, t) = art::soft(art::GLOW);
        let n = 9;
        let at = |k: usize, r: f32| {
            let f = k as f32 / n as f32;
            let (s, c) = (from + (to - from) * f).sin_cos();
            // The brightest spot of the soft picture, so that it is plain.
            Corner::new(v(p + (a * c + b * s) * r), l + 32.0, t + 32.0, rgb << 8 | (alpha * f * f * if r == r0 { 0.15 } else { 1.0 } * 255.0) as u32)
        };
        for k in 0..n {
            let q = [at(k, r0), at(k, r1), at(k + 1, r1), at(k + 1, r0)];
            out.extend([q[0], q[1], q[2], q[0], q[2], q[3]]);
        }
    }

    /// What somebody's blow leaves in the air, and their wisps and rifts.
    fn swings(&mut self, r: &Run) {
        let mut o = std::mem::take(&mut self.soft);
        let (right, up) = (self.right, self.up);
        let glow = art::soft(art::GLOW);
        let s = r.hero.class.stats();
        if matches!(r.phase, Phase::Dead(_)) {
            // Nothing any more.
        } else if r.arm.act == Act::Swing || r.arm.act == Act::Recover && r.arm.t < 5 {
            let k = if r.arm.act == Act::Swing { (r.arm.t as f32 / s.swing as f32).min(1.0) } else { 1.0 };
            let fade = if r.arm.act == Act::Swing { 0.75 } else { 0.75 - r.arm.t as f32 * 0.15 };
            let d = V3::looking(r.yaw, r.pitch);
            let side = V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0);
            let p = r.me.p + V3::UP * 9.0;
            let far = s.reach * r.hero.reach();
            let rgb = match r.hero.class {
                Class::Hammer => 0xFFD890,
                Class::Pick => 0xE8D8B0,
                _ => 0xD8F0FF,
            };
            if matches!(r.hero.class, Class::Hammer | Class::Pick) {
                // Over the head and down.
                Scene::arc(&mut o, p, d, side.cross(d), (1.9, 1.9 - 2.3 * k), (far * 0.55, far * 0.95), rgb, fade);
            } else if r.hero.class == Class::Spear {
                // Straight out, and thin.
                let end = (far * k).max(10.0);
                let mid = p + side * 2.0 + d * (end * 0.5 + 3.0);
                for u in [side.cross(d), side] {
                    Scene::card(&mut o, mid, d * (end * 0.5), u * 1.8, glow, 64.0, rgb << 8 | (fade * 220.0) as u32);
                }
            } else if !r.hero.class.shoots() {
                let lean = if r.arm.back { 0.35 } else { -0.35 };
                let across = (side + side.cross(d) * lean).unit() * if r.arm.back { 1.0 } else { -1.0 };
                Scene::arc(&mut o, p, d, across, (-s.arc * 1.2, -s.arc * 1.2 + s.arc * 2.4 * k), (far * 0.45, far), rgb, fade);
            }
        }
        for w in &r.wonders.wisps {
            Scene::card(&mut o, w.p, right * 5.0, up * 5.0, glow, 64.0, 0x90C8FFD0);
            Scene::card(&mut o, w.p, right * 2.0, up * 2.0, glow, 64.0, 0xFFFFFFF0);
        }
        for q in &r.tricks.rifts {
            let k = 6.0 + 12.0 * (q.t as f32 / crate::tricks::PULL as f32);
            Scene::card(&mut o, q.p, right * k, up * k, art::soft(art::RING), 64.0, 0xA060FFD0);
            Scene::card(&mut o, q.p, right * 6.0, up * 6.0, glow, 64.0, 0x301050FF);
            Scene::card(&mut o, q.p, right * 11.0, up * 11.0, glow, 64.0, 0xC090FF90);
        }
        self.soft = o;
    }

    /// Pictures that turn to the eye.
    fn see_through(&mut self, r: &Run) {
        let mut o = std::mem::take(&mut self.soft);
        let (right, up) = (self.right, self.up);
        let glow = art::soft(art::GLOW);
        for f in &r.foes {
            let to = V3::looking(f.yaw, 0.0);
            if let State::Do(m @ (Move::Hit | Move::Cut(_) | Move::Slash(_) | Move::Stab(_))) = f.state {
                let k = (f.t as f32 / f.lasts.max(1) as f32).min(1.0);
                let side = V3::looking(f.yaw + std::f32::consts::FRAC_PI_2, 0.0);
                let reach = f.kit().reach;
                let p = f.a.p + V3::UP * (f.a.h * 0.55);
                let rgb = match m { Move::Cut(_) => 0xC070FF, Move::Stab(_) => 0x80F0D0, _ => 0xFF8060 };
                if f.kind.boss() || matches!(m, Move::Slash(_)) {
                    Scene::arc(&mut o, p, to, side, (1.4, 1.4 - 2.8 * k), (reach * 0.5, reach * 1.05), rgb, 0.8);
                } else {
                    Scene::arc(&mut o, p, to, V3::UP, (1.8, 1.8 - 2.2 * k), (reach * 0.55, reach), rgb, 0.6);
                }
            }
            if f.kind == Kind::Gazer && matches!(f.state, State::Wind(Move::Beam) | State::Do(Move::Beam)) {
                let on = f.state == State::Do(Move::Beam);
                let from = f.a.mid();
                let d = if on { f.at } else { (f.at - from).unit() };
                let t = r.site.w.cast(from + d * f.a.r, d, 170.0).map_or(170.0, |h| h.t) + f.a.r;
                let side = d.cross(from - self.eye).unit() * if on { 2.6 + (self.tick as f32 * 0.9).sin() * 0.6 } else { 0.35 };
                let (mid, half) = (from + d * ((t + f.a.r) * 0.5), d * ((t - f.a.r) * 0.5));
                Scene::card(&mut o, mid, half, side, glow, 1.0, if on { 0xFFB060F0 } else { 0xFF604090 });
                if on {
                    Scene::card(&mut o, mid, half, side * 0.4, glow, 1.0, 0xFFFFFFF0);
                    Scene::card(&mut o, from + d * t, right * 7.0, up * 7.0, glow, 64.0, 0xFFA040E0);
                }
            }
            // A blow that is on its way: a spark over the one who deals it.
            if let State::Wind(m) = f.state {
                let left = f.lasts.saturating_sub(f.t);
                if left < 15 && m != Move::Hop {
                    let k = 1.0 + (15 - left) as f32 * 0.16 * (f.a.h / 14.0);
                    let p = f.a.p + V3::UP * (f.a.h * 1.08) - self.ahead * 2.0;
                    Scene::card(&mut o, p, right * (k * 2.4), up * (k * 0.45), glow, 64.0, 0xFF503000 | 235);
                    Scene::card(&mut o, p, right * (k * 0.45), up * (k * 2.4), glow, 64.0, 0xFF503000 | 235);
                }
            }
        }
        for s in &r.shots {
            match s.kind {
                Shell::Crescent => {
                    let d = s.v.unit();
                    let side = d.cross(V3::UP).unit();
                    let fade = (1.0 - s.age as f32 / s.lasts.max(1) as f32).sqrt();
                    let k0 = s.wide / 5.0;
                    for (k, r0) in [(1.0, 6.0), (0.5, 2.0)] {
                        Scene::arc(&mut o, s.p - d * 9.0, d, side, (0.0, 1.05 * k0.min(1.3)), (r0 * k0, 11.0 * k0), 0xB0E8FF, fade * k);
                        Scene::arc(&mut o, s.p - d * 9.0, d, side, (0.0, -1.05 * k0.min(1.3)), (r0 * k0, 11.0 * k0), 0xB0E8FF, fade * k);
                    }
                    Scene::card(&mut o, s.p, right * 6.0 * k0, up * 2.5, glow, 64.0, 0xC0F0FF00 | (fade * 150.0) as u32);
                }
                Shell::Bolt(e) => Scene::card(&mut o, s.p, right * 4.0, up * 4.0, glow, 64.0, e.rgb() << 8 | 200),
                Shell::Fire | Shell::Slag => Scene::card(&mut o, s.p, right * 4.4, up * 4.4, glow, 64.0, 0xFF8030C8),
                Shell::Bone => Scene::card(&mut o, s.p, right * 4.0, up * 4.0, glow, 64.0, 0xA050FF90),
                Shell::Orb => {
                    let k = 5.0 + (self.tick as f32 * 0.4).sin();
                    Scene::card(&mut o, s.p, right * k, up * k, glow, 64.0, 0xA878FFD0);
                }
                Shell::Shard => Scene::card(&mut o, s.p, right * 2.6, up * 2.6, glow, 64.0, 0x90D8FFB0),
                Shell::Spit => Scene::card(&mut o, s.p, right * 3.0, up * 3.0, glow, 64.0, 0xB0F050A0),
                Shell::Web => Scene::card(&mut o, s.p, right * 4.5, up * 4.5, art::soft(art::RING), 64.0, 0xE8E8F0C0),
                _ => {}
            }
        }
        for q in &r.omens {
            let k = 9.0 - q.t.min(40) as f32 * 0.1;
            let Some(h) = r.site.w.cast(q.p + V3::UP * 3.0, -V3::UP, 40.0) else { continue };
            Scene::card(&mut o, q.p + V3::UP * (3.4 - h.t), v3(k, 0.0, 0.0), v3(0.0, 0.0, -k), art::soft(art::RING), 64.0, 0xFF503000 | (230 - q.t.min(60) * 3));
        }
        for (p, open) in &r.chests {
            if !open {
                let k = 9.0 + (self.tick as f32 * 0.07 + p.x).sin() * 1.5;
                Scene::card(&mut o, *p + V3::UP * 4.0, right * k, up * k, glow, 64.0, 0xFFD06048);
            }
        }
        for h in &r.drops {
            let (rgb, k) = match h.what {
                Loot::Heart => (0xFF4050, 4.0),
                Loot::Morsel => (0xE09050, 3.0),
                Loot::Keepsake => (0xFFE8A0, 14.0 + (self.tick as f32 * 0.08).sin() * 3.0),
                Loot::Coins(_) => (0xFFC040, 2.6),
                Loot::Mod(m) => (crate::hud::tint_mod(m), 6.0),
                Loot::Tool(t) => (crate::hud::tint_tool(t), 4.5),
            };
            Scene::card(&mut o, h.p + V3::UP * 2.6, right * k, up * k, glow, 64.0, rgb << 8 | 80);
        }
        for s in r.stalls.iter().filter(|s| !s.used) {
            let k = 15.0 + (self.tick as f32 * 0.05 + s.p.x).sin() * 2.0;
            Scene::card(&mut o, s.p + V3::UP * 9.0, right * k, up * k, glow, 64.0, s.kind.rgb() << 8 | 56);
        }
        if let Some(l) = &self.look {
            let mut bits = Vec::new();
            outside::Fall { look: l, light: &self.light, eye: self.eye, ahead: self.ahead, tick: self.tick }.draw(&mut o, &mut bits);
            d3::shapes(&d3::CUBE, &bits, d3::UNLIT);
        }
        let mut far: Vec<(f32, &Puff)> = self.puffs.iter().map(|p| ((p.p - self.eye).len2(), p)).collect();
        far.sort_by(|a, b| b.0.total_cmp(&a.0));
        for (d, p) in far {
            // Not in one's face.
            let close = ((d.sqrt() - 5.0) / 12.0).clamp(0.0, 1.0);
            let k = (p.life / p.whole).min(1.0) * close;
            let s = p.size.max(0.1);
            let rgba = if p.kind == art::SMOKY {
                let lit = rgb3(p.rgb).mix(rgb3(p.rgb) * 0.5, 0.6);
                colour(lit, (k * 130.0) as u32)
            } else {
                p.rgb << 8 | (k * 225.0) as u32
            };
            if k > 0.02 {
                Scene::card(&mut o, p.p, right * s, up * s, art::soft(p.kind), 64.0, rgba);
            }
        }
        if !o.is_empty() {
            d3::mesh(&o, 0, d3::UNLIT | d3::GHOST | d3::TWO_SIDED);
        }
        self.soft = o;
    }
}
