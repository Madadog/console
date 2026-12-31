//! Solid shapes with depth: triangles, and one shape stamped many times.
//!
//! It works the way OpenGL does. A cart gives a view and a model matrix, lights
//! and fog, then triangles, and what is nearer hides what is behind. It is done
//! here rather than on the graphics card, so that a frame is the same to the
//! bit in a window, a web page, a replay and a test, and so that carts can mix
//! it with every other drawing function.
//!
//! None of it outlives a frame: `frame_start` puts everything back, so it never
//! has to be in a save state.
//!
//! Space is right-handed, and a face is seen from the side on which its corners
//! go round anticlockwise. Only `+ - * /` and square roots are used, which are
//! the same on every machine.

use super::tex::{fetch_rgba, TEX_LINEAR, TEX_REPEAT};
use super::*;

pub const UNLIT: u32 = 32;
pub const NO_FOG: u32 = 64;
pub const TWO_SIDED: u32 = 128;
/// Is hidden by what is nearer, but hides nothing itself.
pub const GHOST: u32 = 256;
/// Is not hidden by anything.
pub const ON_TOP: u32 = 512;
/// Solid, and its alpha says how much of its light comes from outside: the
/// ambient light and those without a reach count for so much, and the rest of
/// its colour is there whatever they are.
pub const DAYLIT: u32 = 1024;

pub const LIGHTS: usize = 16;
/// The most corners, faces, and corners to a face, of a shape.
pub const SHAPE_CORNERS: usize = 64;
pub const SHAPE_FACES: usize = 32;
pub const FACE_CORNERS: usize = 8;

type V3 = [f32; 3];
/// Column by column, as OpenGL has it.
pub type Mat4 = [f32; 16];

const IDENTITY: Mat4 = [1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0];

pub(super) fn mul(a: &Mat4, b: &Mat4) -> Mat4 {
    std::array::from_fn(|i| (0..4).map(|k| a[k * 4 + i % 4] * b[i / 4 * 4 + k]).sum())
}

pub(super) fn sub(a: V3, b: V3) -> V3 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

pub(super) fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// Whether it mirrors.
pub(super) fn turned(m: &Mat4) -> bool {
    m[0] * (m[5] * m[10] - m[6] * m[9]) - m[4] * (m[1] * m[10] - m[2] * m[9]) + m[8] * (m[1] * m[6] - m[2] * m[5]) < 0.0
}

fn dot(a: V3, b: V3) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

pub(super) fn unit(a: V3) -> V3 {
    let l = dot(a, a).sqrt();
    if l > 0.0 { a.map(|v| v / l) } else { a }
}

fn rgb(c: u32) -> V3 {
    [16, 8, 0].map(|s| super::ch(c, s) as f32 / 255.0)
}

/// Where a corner ends up: `x`, `y` and `z` are still to be divided by `w`.
#[derive(Clone, Copy, Default)]
struct Clip {
    x: f32,
    y: f32,
    z: f32,
    w: f32,
}

impl Clip {
    fn at(m: &Mat4, p: V3) -> Clip {
        let row = |i: usize| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i];
        Clip { x: row(0), y: row(1), z: row(2), w: row(3) }
    }
    /// A direction, which moving doesn't change.
    fn along(m: &Mat4, p: V3) -> Clip {
        let row = |i: usize| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2];
        Clip { x: row(0), y: row(1), z: row(2), w: row(3) }
    }
    fn plus(self, o: Clip, k: f32) -> Clip {
        Clip { x: self.x + o.x * k, y: self.y + o.y * k, z: self.z + o.z * k, w: self.w + o.w * k }
    }
    /// How far it is in front of the near plane.
    fn near(self) -> f32 {
        self.z + self.w
    }
    fn xyw(self) -> V3 {
        [self.x, self.y, self.w]
    }
    fn finite(self) -> bool {
        (self.x + self.y + self.z + self.w).is_finite()
    }
}

#[derive(Clone, Copy)]
pub(super) struct Light {
    /// Where it is; or, with no reach, which way it comes from.
    pub at: V3,
    pub reach: f32,
    pub rgb: V3,
}

#[derive(Clone, Copy)]
pub(super) struct Fog {
    pub rgb: V3,
    pub near: f32,
    pub far: f32,
}

impl Fog {
    /// How thick it is at a distance.
    #[inline(always)]
    fn at(&self, w: f32) -> f32 {
        ((w - self.near) / (self.far - self.near)).clamp(0.0, 1.0)
    }
}

/// A corner on the screen: pixels, depth, and 1/w.
#[derive(Clone, Copy, Default)]
struct Dot {
    x: f32,
    y: f32,
    z: f32,
    q: f32,
}

/// A value that changes evenly over the screen: at the top left, per pixel to
/// the right, and per pixel down.
#[derive(Clone, Copy, Default)]
struct Slope(f32, f32, f32);

impl Slope {
    fn at(self, x: f32, y: f32) -> f32 {
        self.0 + self.1 * x + self.2 * y
    }
}

/// What makes slopes for the plane through three dots.
struct Plane {
    a: Dot,
    d1: (f32, f32),
    d2: (f32, f32),
    k: f32,
}

impl Plane {
    fn new(p: [Dot; 3]) -> Option<Plane> {
        let d1 = (p[1].x - p[0].x, p[1].y - p[0].y);
        let d2 = (p[2].x - p[0].x, p[2].y - p[0].y);
        let k = 1.0 / (d1.0 * d2.1 - d2.0 * d1.1);
        k.is_finite().then_some(Plane { a: p[0], d1, d2, k })
    }
    fn slope(&self, v: [f32; 3]) -> Slope {
        let (e1, e2) = (v[1] - v[0], v[2] - v[0]);
        let dx = (e1 * self.d2.1 - e2 * self.d1.1) * self.k;
        let dy = (e2 * self.d1.0 - e1 * self.d2.0) * self.k;
        Slope(v[0] - dx * self.a.x - dy * self.a.y, dx, dy)
    }
}

pub struct D3 {
    pub(super) view: Mat4,
    pub(super) model: Mat4,
    pub(super) lights: [Option<Light>; LIGHTS],
    pub(super) sky: V3,
    pub(super) ground: V3,
    pub(super) fog: Option<Fog>,
    /// What `d3_mesh` cuts its triangles out of.
    pub(super) picture: Option<Picture>,
    /// Stands for all the 3D since the frame began, for carts whose pixels
    /// aren't the same everywhere.
    pub(super) tally: u64,
    /// How far away what is on each pixel is. Kept only by carts that use it.
    depth: Vec<f32>,
    /// Whether `depth` is as `frame_start` left it, to be cleared on first use.
    pub(super) stale: bool,
    touched: bool,
    /// Where each row of the face being filled starts and ends.
    left: Vec<f32>,
    right: Vec<f32>,
}

impl Default for D3 {
    fn default() -> D3 {
        D3 {
            view: IDENTITY,
            model: IDENTITY,
            lights: [None; LIGHTS],
            sky: [1.0; 3],
            ground: [1.0; 3],
            fog: None,
            picture: None,
            tally: 0,
            depth: Vec::new(),
            stale: true,
            touched: false,
            left: Vec::new(),
            right: Vec::new(),
        }
    }
}

impl D3 {
    /// Back to how each frame starts, keeping the buffers.
    fn reset(&mut self) {
        let (depth, left, right) = (std::mem::take(&mut self.depth), std::mem::take(&mut self.left), std::mem::take(&mut self.right));
        *self = D3 { depth, left, right, ..D3::default() };
    }

    /// The light on a surface at `at` facing `n`, which daylight reaches so much.
    fn lit(&self, at: V3, n: V3, among: &[Light], day: f32) -> V3 {
        let up = n[1] * 0.5 + 0.5;
        let mut sum: V3 = std::array::from_fn(|i| 1.0 + (self.ground[i] + (self.sky[i] - self.ground[i]) * up - 1.0) * day);
        if day == 1.0 {
            sum = std::array::from_fn(|i| self.ground[i] + (self.sky[i] - self.ground[i]) * up);
        }
        for l in among {
            let k = if l.reach > 0.0 {
                let to = sub(l.at, at);
                let d2 = dot(to, to);
                let fade = 1.0 - d2 / (l.reach * l.reach);
                let face = dot(to, n);
                if fade <= 0.0 || face <= 0.0 {
                    continue;
                }
                fade * fade * face / d2.sqrt().max(1e-6)
            } else {
                dot(l.at, n).max(0.0) * day
            };
            for i in 0..3 {
                sum[i] += l.rgb[i] * k;
            }
        }
        sum
    }

    /// 0 where there is no fog, 1 where there is nothing else.
    fn foggy(&self, w: f32, flags: u32) -> f32 {
        match self.fog {
            Some(f) if flags & NO_FOG == 0 => f.at(w),
            _ => 0.0,
        }
    }

    #[inline(always)]
    fn fogged(&self, c: V3, f: f32) -> V3 {
        match self.fog {
            Some(fog) if f > 0.0 => std::array::from_fn(|i| c[i] + (fog.rgb[i] - c[i]) * f),
            _ => c,
        }
    }
}

/// How much of the light from outside reaches something of this colour.
fn day(rgba: u32, flags: u32) -> f32 {
    if flags & DAYLIT != 0 { (rgba & 0xFF) as f32 / 255.0 } else { 1.0 }
}

/// And how solid it is.
fn solid(rgba: u32, flags: u32) -> u32 {
    if flags & DAYLIT != 0 { 255 } else { rgba & 0xFF }
}

fn colour(c: V3, a: u32) -> u32 {
    let byte = |v: f32| (v.min(1.0) * 255.0 + 0.5) as u32;
    byte(c[0]) << 24 | byte(c[1]) << 16 | byte(c[2]) << 8 | a
}

/// The most corners of triangles, and stamps, in one call.
pub const MOST_CORNERS: i32 = 3 << 18;
pub const MOST_STAMPS: i32 = 1 << 20;

/// A convex shape, ready to be stamped.
pub struct Shape {
    pub(super) corners: Vec<V3>,
    pub(super) faces: Vec<Vec<u8>>,
}

impl Shape {
    /// `words` is the number of corners and of faces, `x y z` of each corner,
    /// and for each face the number of its corners and which they are.
    /// Without `words` for all of it, how many are needed so far.
    pub fn read(words: &[u32]) -> Result<Shape, Missing> {
        let get = |i: usize| words.get(i).copied().ok_or(Missing::Words(i + 1));
        let bad = |s: &str| Missing::Sense(format!("d3_shapes: {s}"));
        let (nc, nf) = (get(0)? as usize, get(1)? as usize);
        if !(3..=SHAPE_CORNERS).contains(&nc) || !(1..=SHAPE_FACES).contains(&nf) {
            return Err(bad(&format!("a shape with {nc} corners and {nf} faces")));
        }
        get(2 + nc * 3)?;
        let corners = (0..nc).map(|i| std::array::from_fn(|k| f32::from_bits(words[2 + i * 3 + k]))).collect();
        let mut at = 2 + nc * 3;
        let mut faces = Vec::with_capacity(nf);
        for _ in 0..nf {
            let n = get(at)? as usize;
            if !(3..=FACE_CORNERS).contains(&n) {
                return Err(bad(&format!("a face with {n} corners")));
            }
            get(at + n)?;
            let face = &words[at + 1..at + 1 + n];
            if face.iter().any(|&c| c as usize >= nc) {
                return Err(bad("a face with a corner that isn't there"));
            }
            faces.push(face.iter().map(|&c| c as u8).collect());
            at += 1 + n;
        }
        Ok(Shape { corners, faces })
    }

    /// Reads a shape whose size isn't known yet: `bytes` gets so many words of
    /// it, and `wrong` turns what is the matter with it into an error.
    pub fn load<E>(mut bytes: impl FnMut(usize) -> Result<Vec<u8>, E>, wrong: impl Fn(String) -> E) -> Result<Shape, E> {
        let mut n = 2;
        loop {
            let words: Vec<u32> = bytes(n)?.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            match Shape::read(&words) {
                Ok(shape) => return Ok(shape),
                Err(Missing::Words(more)) => n = more,
                Err(Missing::Sense(e)) => return Err(wrong(e)),
            }
        }
    }
}

#[derive(Debug)]
pub enum Missing {
    Words(usize),
    Sense(String),
}

/// One stamp of a shape: where, how big, a bit for each face to draw, colour.
#[derive(Clone, Copy)]
pub struct Stamp {
    pub at: V3,
    pub size: f32,
    pub faces: u32,
    pub rgba: u32,
}

impl Stamp {
    pub const BYTES: usize = 24;
    #[inline]
    pub fn read(b: &[u8]) -> Stamp {
        let w = |i: usize| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        Stamp { at: [w(0), w(1), w(2)].map(f32::from_bits), size: f32::from_bits(w(3)), faces: w(4), rgba: w(5) }
    }
}

/// A corner of a triangle: where, the texel there, and a colour.
#[derive(Clone, Copy)]
pub struct Corner {
    pub at: V3,
    pub uv: (f32, f32),
    pub rgba: u32,
}

impl Corner {
    pub const BYTES: usize = 24;
    #[inline]
    pub fn read(b: &[u8]) -> Corner {
        let w = |i: usize| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        let f = |i: usize| f32::from_bits(w(i));
        Corner { at: [f(0), f(1), f(2)], uv: (f(3), f(4)), rgba: w(5) }
    }
}

/// An image that `d3_mesh` cuts triangles out of, as the cart gave it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Picture {
    pub ptr: u32,
    pub bpp: u32,
    pub w: u32,
    pub h: u32,
    /// Something else whenever the pixels change. 0: they may at any time.
    pub version: u32,
}

/// Where a cart has the corners of a mesh. They only have to be read again
/// when something here is new.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Mesh {
    pub ptr: u32,
    pub n: u32,
    /// As in [`Picture`].
    pub version: u32,
}

impl Mesh {
    /// Whole triangles, and not more than there may be.
    pub fn new(ptr: i32, n: i32, version: i32) -> Mesh {
        let n = n.clamp(0, MOST_CORNERS) as u32;
        Mesh { ptr: ptr as u32, n: n - n % 3, version: version as u32 }
    }
    pub fn bytes(&self) -> usize {
        self.n as usize * Corner::BYTES
    }
}

/// One copy of a mesh: where its axes and its middle go, and a tint.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub m: [V3; 4],
    pub rgba: u32,
}

impl Place {
    pub const BYTES: usize = 52;
    pub const HERE: Place = Place { m: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]], rgba: !0 };
    pub fn read(b: &[u8]) -> Place {
        let w = |i: usize| u32::from_le_bytes([b[i * 4], b[i * 4 + 1], b[i * 4 + 2], b[i * 4 + 3]]);
        Place { m: std::array::from_fn(|c| std::array::from_fn(|r| f32::from_bits(w(c * 3 + r)))), rgba: w(12) }
    }
    fn matrix(&self) -> Mat4 {
        std::array::from_fn(|i| if i % 4 == 3 { (i == 15) as u32 as f32 } else { self.m[i / 4][i % 4] })
    }
}

/// How a face of a shape looks from here, whichever stamp it is on.
struct Side<'a> {
    corners: &'a [u8],
    normal: V3,
    /// Its middle, from the middle of the shape.
    middle: V3,
    /// Seen when `dot(stamp, n) + size * k` is above 0.
    n: V3,
    k: f32,
}

/// A corner on its way to the screen, with all it carries.
#[derive(Clone, Copy)]
struct Fat {
    c: Clip,
    /// u, v, r, g, b, a
    v: [f32; 6],
}

impl Gfx {
    /// Between frames: 3D starts from nothing each time.
    pub fn frame_start(&mut self) {
        self.card_frame();
        if self.d3.touched {
            self.d3.reset();
        }
    }

    pub fn d3_view(&mut self, m: Mat4) {
        self.d3.touched = true;
        self.d3.view = m;
    }

    pub fn d3_model(&mut self, m: Mat4) {
        self.d3.touched = true;
        self.d3.model = m;
    }

    /// Light `i` shines from `at`, and fades to nothing at `reach`. With a
    /// reach of 0 it is far away, in the direction of `at`.
    pub fn d3_light(&mut self, i: i32, at: V3, reach: f32, c: u32, power: f32) {
        self.d3.touched = true;
        if let Some(l) = self.d3.lights.get_mut(i as usize) {
            let on = power > 0.0 && reach >= 0.0 && (at[0] + at[1] + at[2] + reach + power).is_finite();
            let at = if reach > 0.0 { at } else { unit(at) };
            *l = on.then(|| Light { at, reach, rgb: rgb(c).map(|v| v * power) });
        }
    }

    /// The light there is without lights, on what faces up and down.
    pub fn d3_ambient(&mut self, sky: u32, ground: u32) {
        self.d3.touched = true;
        self.d3.sky = rgb(sky);
        self.d3.ground = rgb(ground);
    }

    /// From `near` on things fade into `c`, and are gone at `far`.
    pub fn d3_fog(&mut self, c: u32, near: f32, far: f32) {
        self.d3.touched = true;
        self.d3.fog = (far > near).then(|| Fog { rgb: rgb(c), near, far });
    }

    /// Forgets how far away everything is, so that what comes next is in front.
    pub fn d3_clear(&mut self) {
        self.d3.touched = true;
        self.d3.stale = true;
    }

    fn d3_ready(&mut self) {
        let n = (self.w * self.h) as usize;
        self.d3.touched = true;
        if self.d3.stale || self.d3.depth.len() != n {
            self.d3.depth.clear();
            self.d3.depth.resize(n, f32::INFINITY);
            self.d3.stale = false;
        }
        self.d3.left.resize(self.h as usize, 0.0);
        self.d3.right.resize(self.h as usize, 0.0);
    }

    /// Adds a call to the tally of what was drawn.
    fn count(&mut self, words: impl Iterator<Item = u32>) {
        self.shown_by_card = true;
        self.d3.touched = true;
        self.d3.tally = words.fold(self.d3.tally, |h, w| card::stir(h, w as u64));
    }

    /// Adds all that decides how the next call looks.
    fn count_scene(&mut self, call: u32, flags: u32) {
        let d = &self.d3;
        let mut w = vec![call, flags, self.blend as u32, self.clip.0 as u32, self.clip.1 as u32, self.clip.2 as u32, self.clip.3 as u32];
        let mut floats: Vec<f32> = [&d.view[..], &d.model, &d.sky, &d.ground].concat();
        for l in &d.lights {
            floats.extend(l.map_or([0.0; 7], |l| [l.at[0], l.at[1], l.at[2], l.reach, l.rgb[0], l.rgb[1], l.rgb[2]]));
        }
        floats.extend(d.fog.map_or([0.0; 5], |f| [f.rgb[0], f.rgb[1], f.rgb[2], f.near, f.far]));
        // Not a number comes in many ways, not the same on every machine.
        w.extend(floats.iter().map(|f| if f.is_nan() { 1 } else { f.to_bits() }));
        self.count(w.into_iter());
    }

    /// Stamps a shape at many places, a flat colour to each face.
    pub fn d3_shapes(&mut self, shape: &Shape, stamps: impl Iterator<Item = Stamp>, flags: u32) {
        if !self.gl {
            return self.soft_shapes(shape, stamps, flags);
        }
        let stamps: Vec<Stamp> = stamps.collect();
        self.count_scene(1, flags);
        self.count(shape.corners.iter().flatten().map(|v| v.to_bits()));
        self.count(stamps.iter().flat_map(|s| [s.at[0].to_bits(), s.at[1].to_bits(), s.at[2].to_bits(), s.size.to_bits(), s.faces, s.rgba]));
        if !self.card_shapes(shape, &stamps, flags) {
            self.soft_shapes(shape, stamps.into_iter(), flags);
        }
    }

    fn soft_shapes(&mut self, shape: &Shape, stamps: impl Iterator<Item = Stamp>, flags: u32) {
        self.d3_ready();
        let m = self.d3.model;
        let mvp = mul(&self.d3.view, &m);
        let off: Vec<Clip> = shape.corners.iter().map(|&c| Clip::along(&mvp, c)).collect();
        let turn = |p: V3| -> V3 { std::array::from_fn(|i| m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2]) };
        let sides: Vec<Side> = shape.faces.iter().map(|f| {
            let at = |i: usize| shape.corners[f[i] as usize];
            let mid: V3 = std::array::from_fn(|k| f.iter().map(|&c| shape.corners[c as usize][k]).sum::<f32>() / f.len() as f32);
            let normal = unit(cross(sub(turn(at(1)), turn(at(0))), sub(turn(at(2)), turn(at(0)))));
            let o = |i: usize| off[f[i] as usize].xyw();
            // Right, up and forward are left-handed, which turns this about: it
            // is above 0 against what can be seen.
            let n = cross(sub(o(1), o(0)), sub(o(2), o(0)));
            Side { corners: f, normal, middle: turn(mid), n, k: dot(o(0), n) }
        }).collect();
        // How far the shape reaches past each edge of the view.
        let least = |f: fn(&Clip) -> f32| off.iter().map(f).fold(f32::MAX, f32::min);
        let edges = [least(|c| c.x - c.w), least(|c| -c.x - c.w), least(|c| c.y - c.w), least(|c| -c.y - c.w)];
        let (front, back) = (least(|c| -c.near()), least(|c| c.near()));
        let reach = shape.corners.iter().map(|&c| dot(turn(c), turn(c))).fold(0.0, f32::max).sqrt();
        let lights: Vec<Light> = self.d3.lights.iter().flatten().copied().collect();
        let mut close: Vec<Light> = Vec::with_capacity(LIGHTS);
        let mut dots = [Dot::default(); SHAPE_CORNERS];
        let mut poly = [Dot::default(); FACE_CORNERS + 1];
        let (hw, hh) = (self.w as f32 * 0.5, self.h as f32 * 0.5);
        let turned = turned(&m);
        for s in stamps {
            let c = Clip::at(&mvp, s.at);
            if !c.finite() || !s.size.is_finite() || s.size <= 0.0 || solid(s.rgba, flags) == 0 {
                continue;
            }
            let beyond = [c.x - c.w, -c.x - c.w, c.y - c.w, -c.y - c.w];
            if beyond.iter().zip(&edges).any(|(b, e)| b + e * s.size > 0.0) || -c.near() + front * s.size > 0.0 {
                continue;
            }
            let whole = c.near() + back * s.size > 0.0;
            let mid: V3 = Clip::at(&m, s.at).into();
            close.clear();
            if flags & UNLIT == 0 {
                close.extend(lights.iter().filter(|l| {
                    let (to, r) = (sub(l.at, mid), l.reach + reach * s.size);
                    l.reach == 0.0 || dot(to, to) < r * r
                }));
            }
            let base = rgb(s.rgba >> 8);
            let mut done = 0u64;
            for (i, side) in sides.iter().enumerate() {
                if s.faces >> i & 1 == 0 {
                    continue;
                }
                let facing = (dot(c.xyw(), side.n) + s.size * side.k > 0.0) != turned;
                if !facing && flags & TWO_SIDED == 0 {
                    continue;
                }
                let n = side.corners.len();
                let fill = if whole {
                    for (p, &ci) in poly.iter_mut().zip(side.corners) {
                        if done >> ci & 1 == 0 {
                            done |= 1 << ci;
                            dots[ci as usize] = project(c.plus(off[ci as usize], s.size), hw, hh);
                        }
                        *p = dots[ci as usize];
                    }
                    n
                } else {
                    let clip: Vec<Fat> = side.corners.iter().map(|&ci| Fat { c: c.plus(off[ci as usize], s.size), v: [0.0; 6] }).collect();
                    let cut = cut_near(&clip);
                    for (p, f) in poly.iter_mut().zip(&cut) {
                        *p = project(f.c, hw, hh);
                    }
                    cut.len()
                };
                if fill < 3 || self.misses(&poly[..fill]) {
                    continue;
                }
                let mut rgb = base;
                if flags & UNLIT == 0 {
                    let normal = if facing { side.normal } else { side.normal.map(|v| -v) };
                    let normal = if turned { normal.map(|v| -v) } else { normal };
                    let at = std::array::from_fn(|k| mid[k] + side.middle[k] * s.size);
                    let l = self.d3.lit(at, normal, &close, day(s.rgba, flags));
                    rgb = std::array::from_fn(|k| (base[k] * l[k]).min(1.0));
                }
                let rgb = self.d3.fogged(rgb, self.d3.foggy(c.w, flags));
                self.fill_flat(&poly[..fill], colour(rgb, solid(s.rgba, flags)), flags);
            }
        }
    }

    /// Fills a convex shape on the screen with one colour.
    fn fill_flat(&mut self, p: &[Dot], c: u32, flags: u32) {
        let Some((y0, y1)) = self.spans(p) else { return };
        // The three corners that lie furthest apart say best how it slants.
        let third = p.len() / 3;
        let Some(plane) = Plane::new([p[0], p[third], p[third * 2]]) else { return };
        let z = plane.slope([p[0].z, p[third].z, p[third * 2].z]);
        let (keep, always) = (flags & GHOST == 0, flags & ON_TOP != 0);
        let mode = self.blend;
        let solid = self.mode == ColorMode::Rgba && (mode == Blend::Replace || mode == Blend::Alpha && c & 0xFF == 0xFF);
        for y in y0..y1 {
            let (x0, x1) = self.span_at(y);
            if x0 >= x1 {
                continue;
            }
            let row = (y * self.w) as usize;
            let (a, b) = (row + x0 as usize, row + x1 as usize);
            let mut d = z.at(x0 as f32 + 0.5, y as f32 + 0.5);
            if solid && keep && !always {
                for (o, near) in self.rgba[a..b].iter_mut().zip(&mut self.d3.depth[a..b]) {
                    if d < *near {
                        *near = d;
                        *o = c;
                    }
                    d += z.1;
                }
                continue;
            }
            for i in a..b {
                if always || d < self.d3.depth[i] {
                    if keep {
                        self.d3.depth[i] = d;
                    }
                    self.put_rgba(i, (i - row) as i32, y, c);
                }
                d += z.1;
            }
        }
    }

    /// A true colour on either kind of screen, with alpha.
    #[inline(always)]
    fn put_rgba(&mut self, i: usize, x: i32, y: i32, c: u32) {
        match self.mode {
            ColorMode::Rgba if c & 0xFF == 0xFF && self.blend == Blend::Alpha => self.rgba[i] = c,
            ColorMode::Rgba => self.rgba[i] = blend(self.blend, self.rgba[i], c),
            ColorMode::Indexed => {
                let dither = BAYER4[(y & 3) as usize][(x & 3) as usize] as i32;
                if (c & 0xFF) as i32 > dither * 16 + 8 {
                    // A little of the pattern in the colour too, so shades blend.
                    let nudge = |s| (super::ch(c, s) as i32 + dither * 2 - 15).clamp(0, 255) as u32 & !3;
                    self.idx[i] = self.nearest_index(nudge(24) << 24 | nudge(16) << 16 | nudge(8) << 8 | 0xFF);
                }
            }
        }
    }

    /// Works out the rows of a convex shape, and which there are.
    fn spans(&mut self, p: &[Dot]) -> Option<(i32, i32)> {
        let (mut top, mut low) = (f32::MAX, f32::MIN);
        let (mut l, mut r) = (f32::MAX, f32::MIN);
        for d in p {
            if !(d.x.abs() < 1e7 && d.y.abs() < 1e7) {
                return None;
            }
            (top, low) = (top.min(d.y), low.max(d.y));
            (l, r) = (l.min(d.x), r.max(d.x));
        }
        let (cx0, cy0, cx1, cy1) = self.clip;
        if r < cx0 as f32 || l > cx1 as f32 {
            return None;
        }
        let (y0, y1) = (first(top, cy0, cy1), first(low, cy0, cy1));
        if y0 >= y1 {
            return None;
        }
        // Nor is anything to be drawn between two columns of centres.
        if first(l, cx0, cx1) >= first(r, cx0, cx1) {
            return None;
        }
        self.d3.left[y0 as usize..y1 as usize].fill(f32::MAX);
        self.d3.right[y0 as usize..y1 as usize].fill(f32::MIN);
        let mut prev = p[p.len() - 1];
        for &d in p {
            // From the upper end, so that neighbours agree on a shared edge.
            let (a, b) = if prev.y < d.y || prev.y == d.y && prev.x < d.x { (prev, d) } else { (d, prev) };
            prev = d;
            let (e0, e1) = (first(a.y, y0, y1), first(b.y, y0, y1));
            if e0 >= e1 {
                continue;
            }
            let k = (b.x - a.x) / (b.y - a.y);
            let rows = e0 as usize..e1 as usize;
            for ((l, r), y) in self.d3.left[rows.clone()].iter_mut().zip(&mut self.d3.right[rows]).zip(e0..) {
                let x = a.x + (y as f32 + 0.5 - a.y) * k;
                *l = if x < *l { x } else { *l };
                *r = if x > *r { x } else { *r };
            }
        }
        Some((y0, y1))
    }

    /// Whether no pixel to be drawn on has its centre in the box round `p`.
    fn misses(&self, p: &[Dot]) -> bool {
        let (cx0, cy0, cx1, cy1) = self.clip;
        let (mut l, mut r, mut top, mut low) = (f32::MAX, f32::MIN, f32::MAX, f32::MIN);
        for d in p {
            (l, r) = (l.min(d.x), r.max(d.x));
            (top, low) = (top.min(d.y), low.max(d.y));
        }
        first(top, cy0, cy1) >= first(low, cy0, cy1) || first(l, cx0, cx1) >= first(r, cx0, cx1)
    }

    #[inline(always)]
    fn span_at(&self, y: i32) -> (i32, i32) {
        let (cx0, _, cx1, _) = self.clip;
        (first(self.d3.left[y as usize], cx0, cx1), first(self.d3.right[y as usize], cx0, cx1))
    }

    /// Draws triangles, three corners to each. The texture is multiplied by the
    /// colours of the corners.
    pub fn d3_tris(&mut self, tex: Option<&Tex>, corners: impl Iterator<Item = Corner>, flags: u32) {
        if !self.gl {
            return self.soft_tris(tex, corners, flags);
        }
        let corners: Vec<Corner> = corners.collect();
        self.count_scene(2, flags);
        self.count(corners.iter().flat_map(|c| [c.at[0].to_bits(), c.at[1].to_bits(), c.at[2].to_bits(), c.uv.0.to_bits(), c.uv.1.to_bits(), c.rgba]));
        if !self.card_tris(tex, &corners, flags) {
            self.soft_tris(tex, corners.into_iter(), flags);
        }
    }

    fn soft_tris(&mut self, tex: Option<&Tex>, mut corners: impl Iterator<Item = Corner>, flags: u32) {
        self.d3_ready();
        let m = self.d3.model;
        let mvp = mul(&self.d3.view, &m);
        let lights: Vec<Light> = self.d3.lights.iter().flatten().copied().collect();
        let (hw, hh) = (self.w as f32 * 0.5, self.h as f32 * 0.5);
        while let (Some(a), Some(b), Some(c)) = (corners.next(), corners.next(), corners.next()) {
            let t = [a, b, c];
            let clip = t.map(|c| Clip::at(&mvp, c.at));
            if clip.iter().any(|c| !c.finite()) {
                continue;
            }
            let outside = |f: fn(&Clip) -> f32| clip.iter().all(|c| f(c) > 0.0);
            if outside(|c| c.x - c.w) || outside(|c| -c.x - c.w) || outside(|c| c.y - c.w) || outside(|c| -c.y - c.w) || outside(|c| -c.near()) {
                continue;
            }
            let o = clip.map(|c| c.xyw());
            let facing = dot(o[0], cross(sub(o[1], o[0]), sub(o[2], o[0]))) > 0.0;
            if !facing && flags & TWO_SIDED == 0 {
                continue;
            }
            // Most triangles are small, and many have no pixel to themselves.
            let whole = clip.iter().all(|c| c.near() - HAIR > 0.0);
            let p = clip.map(|c| project(c, hw, hh));
            if whole && self.misses(&p) {
                continue;
            }
            let world: [V3; 3] = t.map(|c| Clip::at(&m, c.at).into());
            let n = unit(cross(sub(world[1], world[0]), sub(world[2], world[0])));
            let n = if facing { n } else { n.map(|v| -v) };
            let fat: [Fat; 3] = std::array::from_fn(|i| {
                let mut c = rgb(t[i].rgba >> 8);
                if flags & UNLIT == 0 {
                    let l = self.d3.lit(world[i], n, &lights, day(t[i].rgba, flags));
                    c = std::array::from_fn(|k| (c[k] * l[k]).min(1.0));
                }
                Fat { c: clip[i], v: [t[i].uv.0, t[i].uv.1, c[0], c[1], c[2], solid(t[i].rgba, flags) as f32] }
            });
            if whole {
                self.fill_tri(tex, &fat, p, flags);
                continue;
            }
            let cut = cut_near(&fat);
            for i in 2..cut.len() {
                let t = [cut[0], cut[i - 1], cut[i]];
                self.fill_tri(tex, &t, t.map(|f| project(f.c, hw, hh)), flags);
            }
        }
    }

    /// The image that the meshes after this are cut out of.
    pub fn d3_image(&mut self, p: Option<Picture>) {
        self.d3.touched = true;
        self.d3.picture = p;
    }

    pub fn d3_picture(&self) -> Option<Picture> {
        self.d3.picture
    }

    /// Draws a mesh, `corners` as bytes, at each of the places. The corners
    /// may be left out when [`Gfx::d3_needs`] says so.
    pub fn d3_mesh(&mut self, mesh: &Mesh, tex: Option<&Tex>, corners: &[u8], places: &[Place], flags: u32) {
        if self.gl {
            self.count_scene(3, flags);
            let p = self.d3.picture.map_or([0; 5], |p| [p.ptr, p.bpp, p.w, p.h, p.version]);
            self.count([mesh.ptr, mesh.n, mesh.version].into_iter().chain(p));
            self.count(places.iter().flat_map(|p| p.m.iter().flatten().map(|v| v.to_bits()).chain([p.rgba])));
            if self.card_mesh(mesh, tex, corners, places, flags) {
                return;
            }
        }
        let model = self.d3.model;
        for p in places {
            if p.rgba & 0xFF == 0 {
                continue;
            }
            self.d3.model = if *p == (Place { rgba: p.rgba, ..Place::HERE }) { model } else { mul(&model, &p.matrix()) };
            let corners = corners.chunks_exact(Corner::BYTES).map(|b| {
                let c = Corner::read(b);
                Corner { rgba: tex::tinter(p.rgba)(c.rgba), ..c }
            });
            self.soft_tris(tex, corners, flags);
        }
        self.d3.model = model;
    }

    /// Fills a triangle that is all in front of the near plane, with its
    /// corners on the screen at `p`.
    fn fill_tri(&mut self, tex: Option<&Tex>, t: &[Fat; 3], p: [Dot; 3], flags: u32) {
        match tex {
            None => self.fill_with(t, p, flags, |_, _, _| None),
            // An image just as it is, which is what most are.
            Some(x) if x.src.bpp == 32 && x.tint == !0 && x.flags & (FLIP_X | FLIP_Y | TEX_LINEAR | TEX_REPEAT) == 0 => {
                let (d, w, h) = (x.src.data, x.w as i32 - 1, x.h as i32 - 1);
                let (from, stride) = ((x.y * x.src.stride + x.x) as usize, x.src.stride as usize);
                // Rounding towards 0 is rounding down once below 0 is cut off.
                self.fill_with(t, p, flags, |_, u, v| {
                    Some(fetch_rgba(d, from + (v as i32).clamp(0, h) as usize * stride + (u as i32).clamp(0, w) as usize))
                });
            }
            Some(x) => self.fill_with(t, p, flags, |g, u, v| Some(x.texel(g, (u * 65536.0).floor() as i64, (v * 65536.0).floor() as i64))),
        }
    }

    /// The same with the colour that `sample` finds at a texel, if there is one.
    #[inline(always)]
    fn fill_with(&mut self, t: &[Fat; 3], p: [Dot; 3], flags: u32, sample: impl Fn(&Gfx, f32, f32) -> Option<u32>) {
        /// How many pixels are worked out together.
        const N: usize = 8;
        let Some((y0, y1)) = self.spans(&p) else { return };
        let Some(plane) = Plane::new(p) else { return };
        let z = plane.slope(p.map(|d| d.z));
        let q = plane.slope(p.map(|d| d.q));
        let v: [Slope; 6] = std::array::from_fn(|k| plane.slope(std::array::from_fn(|i| t[i].v[k] * p[i].q)));
        let (keep, always) = (flags & GHOST == 0, flags & ON_TOP != 0);
        let fog = self.d3.fog.filter(|_| flags & NO_FOG == 0);
        for y in y0..y1 {
            let (x0, x1) = self.span_at(y);
            let row = (y * self.w) as usize;
            let fy = y as f32 + 0.5;
            // What a value is along this row, in the order `Slope::at` adds.
            let along = |s: Slope, fx: &[f32; N]| -> [f32; N] {
                let down = s.2 * fy;
                std::array::from_fn(|j| s.0 + s.1 * fx[j] + down)
            };
            for from in (x0..x1).step_by(N) {
                let n = ((x1 - from) as usize).min(N);
                let at = row + from as usize;
                let fx: [f32; N] = std::array::from_fn(|j| (from + j as i32) as f32 + 0.5);
                let d = along(z, &fx);
                let near = &self.d3.depth[at..at + n];
                if !always && near.iter().zip(&d).all(|(near, d)| d >= near) {
                    continue;
                }
                let w = along(q, &fx).map(|q| 1.0 / q);
                let mut all = [[0f32; N]; 6];
                for (l, s) in all.iter_mut().zip(&v) {
                    let down = s.2 * fy;
                    for j in 0..N {
                        l[j] = (s.0 + s.1 * fx[j] + down) * w[j];
                    }
                }
                let v = &all;
                for j in 0..n {
                    let i = at + j;
                    if !always && d[j] >= self.d3.depth[i] {
                        continue;
                    }
                    let mut c: V3 = std::array::from_fn(|k| v[2 + k][j].clamp(0.0, 1.0));
                    let mut a = v[5][j].clamp(0.0, 255.0);
                    if let Some(t) = sample(self, v[0][j], v[1][j]) {
                        if t & 0xFF == 0 {
                            continue;
                        }
                        let s = rgb(t >> 8);
                        c = std::array::from_fn(|k| c[k] * s[k]);
                        a = a * (t & 0xFF) as f32 / 255.0;
                    }
                    let a = (a + 0.5) as u32;
                    if a == 0 {
                        continue;
                    }
                    if keep {
                        self.d3.depth[i] = d[j];
                    }
                    if let Some(fog) = &fog {
                        c = self.d3.fogged(c, fog.at(w[j]));
                    }
                    self.put_rgba(i, from + j as i32, y, colour(c, a));
                }
            }
        }
    }
}

impl From<Clip> for V3 {
    fn from(c: Clip) -> V3 {
        [c.x, c.y, c.z]
    }
}

/// The first pixel whose centre is at or after `v`, kept inside `lo..=hi`.
#[inline(always)]
fn first(v: f32, lo: i32, hi: i32) -> i32 {
    let v = (v - 0.5).clamp(lo as f32, hi as f32);
    let whole = v as i32;
    whole + (whole as f32 != v) as i32
}

#[inline(always)]
fn project(c: Clip, hw: f32, hh: f32) -> Dot {
    let q = 1.0 / c.w;
    Dot { x: hw + c.x * q * hw, y: hh - c.y * q * hh, z: c.z * q, q }
}

/// Corners right on the near plane would be divided by nothing.
const HAIR: f32 = 1e-5;

/// Cuts off what is nearer than the near plane.
fn cut_near(p: &[Fat]) -> Vec<Fat> {
    let mut out = Vec::with_capacity(p.len() + 1);
    for (i, b) in p.iter().enumerate() {
        let a = &p[(i + p.len() - 1) % p.len()];
        let (na, nb) = (a.c.near() - HAIR, b.c.near() - HAIR);
        if (na > 0.0) != (nb > 0.0) {
            let t = na / (na - nb);
            let mix = |a: f32, b: f32| a + (b - a) * t;
            let c = Clip { x: mix(a.c.x, b.c.x), y: mix(a.c.y, b.c.y), z: mix(a.c.z, b.c.z), w: mix(a.c.w, b.c.w) };
            out.push(Fat { c, v: std::array::from_fn(|k| mix(a.v[k], b.v[k])) });
        }
        if nb > 0.0 {
            out.push(*b);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks along -z from the origin, 90 degrees high and wide.
    fn view() -> Mat4 {
        let (n, f) = (0.1f32, 100.0f32);
        let mut m = [0.0; 16];
        (m[0], m[5], m[10], m[11], m[14]) = (1.0, 1.0, (f + n) / (n - f), -1.0, 2.0 * f * n / (n - f));
        m
    }

    fn screen() -> Gfx {
        let mut g = Gfx::new(64, 64, ColorMode::Rgba);
        g.cls(0xFF);
        g.d3_view(view());
        g
    }

    /// A square facing +z, `r` to each side of (x, y).
    fn square(x: f32, y: f32, z: f32, r: f32, rgba: u32) -> Vec<Corner> {
        let c = |sx: f32, sy: f32| Corner { at: [x + sx * r, y + sy * r, z], uv: (sx + 1.0, 1.0 - sy), rgba };
        vec![c(-1.0, -1.0), c(1.0, -1.0), c(1.0, 1.0), c(-1.0, -1.0), c(1.0, 1.0), c(-1.0, 1.0)]
    }

    /// A cube reaching 1 to each side.
    fn cube() -> Shape {
        let mut w = vec![8, 6];
        for i in 0..8u32 {
            for k in 0..3 {
                w.push(if i >> k & 1 == 1 { 1f32 } else { -1.0 }.to_bits());
            }
        }
        for f in [[1u32, 3, 7, 5], [0, 4, 6, 2], [2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [0, 2, 3, 1]] {
            w.push(4);
            w.extend(f);
        }
        Shape::read(&w).unwrap()
    }

    fn stamp(x: f32, y: f32, z: f32, size: f32, rgba: u32) -> Stamp {
        Stamp { at: [x, y, z], size, faces: !0, rgba }
    }

    #[test]
    fn what_is_nearer_hides_what_is_behind() {
        for near_first in [true, false] {
            let mut g = screen();
            let (near, far) = (square(0.0, 0.0, -2.0, 0.5, 0xFF0000FF), square(0.0, 0.0, -4.0, 3.0, 0x00FF00FF));
            for s in if near_first { [near, far] } else { [far, near] } {
                g.d3_tris(None, s.into_iter(), UNLIT);
            }
            assert_eq!(g.pget(32, 32), 0xFF0000FF);
            // 0.5 at a distance of 2 is a quarter of the way: 8 pixels.
            assert_eq!([g.pget(24, 32), g.pget(23, 32), g.pget(39, 32), g.pget(40, 32)], [0xFF0000FF, 0x00FF00FF, 0xFF0000FF, 0x00FF00FF]);
            assert_eq!(g.pget(2, 32), 0xFF);
        }
    }

    #[test]
    fn squares_that_touch_leave_no_gap_and_are_seen_from_the_front_only() {
        let mut g = screen();
        g.set_blend(2);
        for i in -8..8 {
            for j in -8..8 {
                let s = square(i as f32 * 0.31 + 0.155, j as f32 * 0.31 + 0.155, -2.0, 0.155, 0x01010101);
                g.d3_tris(None, s.into_iter(), UNLIT | ON_TOP);
            }
        }
        let all: Vec<u32> = (0..64 * 64).map(|i| g.pget(i % 64, i / 64) >> 24).collect();
        assert!(all.iter().all(|&c| c <= 1), "drawn twice");
        assert!((0..64 * 64).all(|i| i % 64 < 4 || i % 64 > 59 || i / 64 < 4 || i / 64 > 59 || all[i] == all[32 * 64 + 32]), "a gap");
        let mut g = screen();
        let back: Vec<_> = square(0.0, 0.0, -2.0, 1.0, !0).into_iter().rev().collect();
        g.d3_tris(None, back.clone().into_iter(), UNLIT);
        assert_eq!(g.pget(32, 32), 0xFF);
        g.d3_tris(None, back.into_iter(), UNLIT | TWO_SIDED);
        assert_eq!(g.pget(32, 32), !0);
    }

    #[test]
    fn textures_keep_their_perspective() {
        // A floor from below the eye to far ahead, white for the half nearer
        // in space, which is far more than half of what is on the screen.
        let bytes = [255u8, 255, 255, 255, 0, 0, 255, 255];
        let src = Src::new(&bytes, 0, 32, 1, 2).unwrap();
        let tex = Tex { src: &src, x: 0, y: 0, w: 1, h: 2, flags: 0, tint: !0 };
        let c = |x: f32, z: f32, v: f32| Corner { at: [x, -1.0, z], uv: (0.5, v), rgba: !0 };
        let (a, b, d, e) = (c(-50.0, -2.0, 0.0), c(50.0, -2.0, 0.0), c(50.0, -10.0, 2.0), c(-50.0, -10.0, 2.0));
        let mut g = screen();
        g.d3_tris(Some(&tex), [a, b, d, a, d, e].into_iter(), UNLIT);
        // z = -6 is 1/6 below the middle: row 32 + 32 / 6 = 37.3.
        assert_eq!([g.pget(32, 38), g.pget(32, 36)], [!0, 0x0000FFFF]);
        assert_eq!(g.pget(32, 33), 0xFF);
    }

    #[test]
    fn shapes_are_the_same_as_their_triangles() {
        let shape = cube();
        let places = [stamp(0.3, 0.2, -5.0, 1.0, 0x80C040FF), stamp(-2.0, 1.0, -6.0, 0.5, 0x4080FFFF), stamp(0.4, -1.4, -0.9, 1.0, 0xFFFFFFFF), stamp(0.0, 0.0, 4.0, 1.0, !0)];
        let mut a = screen();
        a.d3_shapes(&shape, places.into_iter(), UNLIT);
        let mut b = screen();
        for s in places {
            for f in &shape.faces {
                for i in 2..f.len() {
                    let t = [f[0], f[i - 1], f[i]].map(|c| Corner {
                        at: std::array::from_fn(|k| s.at[k] + shape.corners[c as usize][k] * s.size),
                        uv: (0.0, 0.0),
                        rgba: s.rgba,
                    });
                    b.d3_tris(None, t.into_iter(), UNLIT);
                }
            }
        }
        let differ = (0..64 * 64).filter(|i| a.pget(i % 64, i / 64) != b.pget(i % 64, i / 64)).count();
        // Rounding moves a pixel here and there on an edge.
        assert!(differ < 20, "{differ} pixels differ");
        assert!((0..64 * 64).filter(|i| a.pget(i % 64, i / 64) != 0xFF).count() > 500);
    }

    #[test]
    fn lights_and_fog() {
        let shine = |g: &mut Gfx| {
            g.d3_tris(None, square(0.0, 0.0, -2.0, 1.0, !0).into_iter(), 0);
            g.pget(32, 32) >> 24
        };
        let mut g = screen();
        g.d3_ambient(0, 0);
        g.d3_light(0, [0.0, 0.0, 1.0], 0.0, 0xFFFFFF, 0.5);
        assert_eq!(shine(&mut g), 128);
        let mut g = screen();
        g.d3_ambient(0x202020, 0x202020);
        g.d3_light(0, [0.0, 0.0, -3.0], 5.0, 0xFFFFFF, 1.0);
        assert_eq!(shine(&mut g), 0x20, "from behind");
        let mut g = screen();
        g.d3_ambient(0, 0);
        g.d3_light(0, [0.0, 0.0, 0.0], 3.5, 0xFFFFFF, 1.0);
        assert!((20..60).contains(&shine(&mut g)), "faded");
        let mut g = screen();
        g.d3_fog(0x000000, 1.0, 3.0);
        assert!((127..=128).contains(&shine(&mut g)));
        // By daylight only as much of it is dimmed as alpha says.
        for (a, want) in [(0x00, 255), (0x80, 128), (0xFF, 0)] {
            let mut g = screen();
            g.d3_ambient(0, 0);
            g.d3_tris(None, square(0.0, 0.0, -2.0, 1.0, 0xFFFFFF00 | a).into_iter(), DAYLIT);
            let got = g.pget(32, 32);
            assert!((got >> 24).abs_diff(want) < 2 && got & 0xFF == 0xFF, "{a}: {got:08X}");
        }
        let mut g = screen();
        g.d3_fog(0x000000, 1.0, 3.0);
        shine(&mut g);
        // The next frame knows nothing of all that.
        g.frame_start();
        g.d3_view(view());
        assert_eq!(shine(&mut g), 255);
    }

    #[test]
    fn nothing_given_can_hurt() {
        assert!(matches!(Shape::read(&[]), Err(Missing::Words(1))));
        assert!(matches!(Shape::read(&[4, 1]), Err(Missing::Words(_))));
        assert!(matches!(Shape::read(&[9999, 1]), Err(Missing::Sense(_))));
        let mut r = 1u32;
        let mut next = || {
            r ^= r << 13;
            r ^= r >> 17;
            r ^= r << 5;
            r
        };
        for mode in [ColorMode::Rgba, ColorMode::Indexed] {
            let mut g = Gfx::new(33, 17, mode);
            let shape = cube();
            for round in 0..400 {
                // Raw bits, so infinities and the like come up too.
                let mut f = |wild: bool| if wild { f32::from_bits(next()) } else { next() as f32 / u32::MAX as f32 * 8.0 - 4.0 };
                let wild = round % 2 == 0;
                g.d3_view(if wild { std::array::from_fn(|_| f(true)) } else { view() });
                g.d3_model(if round % 4 == 0 { std::array::from_fn(|_| f(true)) } else { IDENTITY });
                g.d3_light(round % 20 - 2, [f(wild), f(wild), f(wild)], f(wild), 0xFFFFFF, f(wild));
                g.d3_fog(0x808080, f(wild), f(wild));
                let c: Vec<_> = (0..12).map(|_| Corner { at: [f(wild), f(wild), f(wild)], uv: (f(wild), f(wild)), rgba: f(wild).to_bits() | 0x80 }).collect();
                let s: Vec<_> = (0..8).map(|_| Stamp { at: [f(wild), f(wild), f(wild)], size: f(wild), faces: !0, rgba: 0x8899AAFF }).collect();
                g.d3_tris(None, c.into_iter(), (round as u32 & 31) << 5);
                g.d3_shapes(&shape, s.into_iter(), (round as u32 & 31) << 5);
            }
        }
    }
}
