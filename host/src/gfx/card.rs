//! The 3D of `d3`, drawn by the graphics card for carts that ask for it with
//! `MODE_GL`. The calls are the same, and so is what they mean; only the pixels
//! differ a little, from one card to the next as well.
//!
//! The screen still lives in `Gfx`. The first 3D after anything else puts it on
//! the card, and the first thing after 3D that needs the screen takes it back
//! ([`Gfx::settle`]). So 3D mixes with every other drawing function, at the cost
//! of a copy each way whenever they change over: once a frame, for a cart that
//! draws its 3D in one go.
//!
//! What talks to the card is a [`Card`], one for each player. Where there is
//! none, as in tests, headless runs and on background threads, `d3` draws
//! instead. Carts can't tell, so replays stay on course either way.

// Builds without the gl window have no card to plug in.
#![cfg_attr(not(test), allow(dead_code))]

use super::d3::{Corner, Mat4, Mesh, Picture, Place, Shape, Stamp, FACE_CORNERS};
use super::*;
use std::cell::RefCell;
use std::collections::HashMap;

/// A corner as the card gets it.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Vertex {
    pub at: [f32; 3],
    pub uv: [f32; 2],
    pub rgba: [u8; 4],
    /// Of its face, times 32767.
    pub normal: [i16; 4],
    /// Which bit of `Copy::faces` shows it: `1 / 2^i`, less than 0 for those
    /// in the second half.
    pub face: f32,
}

/// One copy of a mesh.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Copied {
    pub m: [[f32; 3]; 4],
    pub rgba: [u8; 4],
    pub faces: [u16; 2],
}

/// Name, how many numbers, their type as OpenGL has it, whether they become
/// 0 to 1, and where they are in a [`Vertex`].
pub const VERTEX: [(&str, i32, u32, bool, usize); 5] =
    [("a_at", 3, FLOAT, false, 0), ("a_uv", 2, FLOAT, false, 12), ("a_rgba", 4, BYTE, true, 20), ("a_normal", 4, SHORT, false, 24), ("a_face", 1, FLOAT, false, 32)];
/// The same for a [`Copied`].
pub const COPIED: [(&str, i32, u32, bool, usize); 6] = [
    ("i_x", 3, FLOAT, false, 0),
    ("i_y", 3, FLOAT, false, 12),
    ("i_z", 3, FLOAT, false, 24),
    ("i_at", 3, FLOAT, false, 36),
    ("i_rgba", 4, BYTE, true, 48),
    ("i_faces", 2, 0x1403, false, 52),
];
const FLOAT: u32 = 0x1406;
const BYTE: u32 = 0x1401;
const SHORT: u32 = 0x1402;
const _: () = assert!(size_of::<Vertex>() == 36 && size_of::<Copied>() == 56);

/// How many times four numbers the shaders get, as `u`.
pub const UNIFORMS: usize = 14 + d3::LIGHTS * 2;

/// One draw call.
pub struct Draw<'a> {
    pub mesh: u32,
    /// Corners in it.
    pub n: u32,
    /// 0 for none.
    pub image: u32,
    pub linear: bool,
    pub repeat: bool,
    /// Faces are seen from both sides.
    pub two_sided: bool,
    /// The model is mirrored, and what goes round clockwise faces the front.
    pub turned: bool,
    /// Writes depths; heeds them.
    pub keep: bool,
    pub heed: bool,
    pub blend: Blend,
    /// x0, y0, x1, y1 on the screen.
    pub clip: (i32, i32, i32, i32),
    pub uniforms: &'a [[f32; 4]; UNIFORMS],
    pub copies: &'a [Copied],
}

/// A graphics card. Everything on it is upside down for OpenGL, so that its
/// first row is the top of the screen.
pub trait Card {
    /// Puts a screen there, pixels as bytes R, G, B, A. The depths stay if the
    /// size does. False if the card is gone.
    fn show(&mut self, w: i32, h: i32, pixels: &[u32]) -> bool;
    /// Takes the screen back. False if the card is gone.
    fn take(&mut self, w: i32, h: i32, pixels: &mut [u32]) -> bool;
    fn clear_depth(&mut self);
    /// Keeps a mesh or an image under a number, instead of what had it.
    fn mesh(&mut self, id: u32, corners: &[Vertex]);
    fn image(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]);
    fn drop_mesh(&mut self, id: u32);
    fn drop_image(&mut self, id: u32);
    fn draw(&mut self, d: &Draw);
    /// Nothing more comes this frame: whoever else uses the card may have it.
    fn rest(&mut self) {}
}

struct Kept<T> {
    what: T,
    id: u32,
    n: u32,
    /// The frame it was last drawn in.
    used: u32,
}

/// An image, and the palette it was drawn through.
type Look = (Picture, u64);

/// The card, and what is on it.
struct Desk {
    card: Box<dyn Card>,
    /// By cart and by where they are in its memory.
    meshes: HashMap<(u32, u32), Kept<Mesh>>,
    images: HashMap<(u32, u32, bool), Kept<Look>>,
    /// By what is in them, for those that come without a version.
    shapes: HashMap<u64, Kept<()>>,
    loose: HashMap<u64, Kept<()>>,
    last: u32,
    frame: u32,
}

/// Frames for which what isn't drawn is kept, and between looking for it.
const KEEP: u32 = 300;
const KEEP_LOOSE: u32 = 20;
const SWEEP: u32 = 16;
/// The mesh of triangles that are drawn once.
const ONCE: u32 = 0;

thread_local! {
    static DESK: RefCell<Option<Desk>> = const { RefCell::new(None) };
}

/// Gives this thread a card, for every screen on it.
pub fn plug_in(card: Box<dyn Card>) {
    let desk = Desk { card, meshes: HashMap::new(), images: HashMap::new(), shapes: HashMap::new(), loose: HashMap::new(), last: 0, frame: 0 };
    DESK.with(|d| *d.borrow_mut() = Some(desk));
}

/// Whether this thread has a card.
pub fn plugged_in() -> bool {
    DESK.with(|d| d.borrow().is_some())
}

/// Does without the card from now on, as it is gone.
pub fn unplug() {
    DESK.with(|d| *d.borrow_mut() = None);
}

/// To be called after a frame by a player that draws with the same card.
pub fn rest() {
    desk(|d| d.card.rest());
}

fn desk<R>(f: impl FnOnce(&mut Desk) -> R) -> Option<R> {
    DESK.with(|d| d.borrow_mut().as_mut().map(f))
}

/// Stirs a word into a hash.
pub(super) fn stir(h: u64, w: u64) -> u64 {
    (h ^ w).wrapping_mul(0x9E37_79B9_7F4A_7C15).rotate_left(29)
}

pub(super) fn stir_bytes(h: u64, b: &[u8]) -> u64 {
    let words = b.chunks_exact(8);
    let rest = words.remainder().iter().fold(b.len() as u64, |r, &b| r << 8 | b as u64);
    stir(words.fold(h, |h, w| stir(h, u64::from_le_bytes(w.try_into().unwrap()))), rest)
}

impl Desk {
    fn new_id(&mut self) -> u32 {
        // Never 0, which has its own meaning for both kinds.
        self.last = self.last % (u32::MAX - 1) + 1;
        self.last
    }

    fn sweep(&mut self) {
        self.frame = self.frame.wrapping_add(1);
        if !self.frame.is_multiple_of(SWEEP) {
            return;
        }
        let (now, card) = (self.frame, &mut self.card);
        let old = |used: u32, keep: u32| now.wrapping_sub(used) > keep;
        self.meshes.retain(|_, k| !old(k.used, KEEP) || { card.drop_mesh(k.id); false });
        self.shapes.retain(|_, k| !old(k.used, KEEP) || { card.drop_mesh(k.id); false });
        self.images.retain(|_, k| !old(k.used, KEEP) || { card.drop_image(k.id); false });
        self.loose.retain(|_, k| !old(k.used, KEEP_LOOSE) || { card.drop_image(k.id); false });
    }

    /// The number of a mesh, sent to the card if it's new.
    fn mesh(&mut self, cart: u32, m: &Mesh, corners: &[u8]) -> u32 {
        let read = || vertices(corners.chunks_exact(Corner::BYTES).map(Corner::read));
        if m.version == 0 {
            self.card.mesh(ONCE, &read());
            return ONCE;
        }
        let frame = self.frame;
        if let Some(k) = self.meshes.get_mut(&(cart, m.ptr)) {
            if k.what != *m {
                k.what = *m;
                self.card.mesh(k.id, &read());
            }
            k.used = frame;
            return k.id;
        }
        let id = self.new_id();
        self.card.mesh(id, &read());
        self.meshes.insert((cart, m.ptr), Kept { what: *m, id, n: m.n, used: frame });
        id
    }

    /// The number of an image. `kept` is what the cart calls it, if it has a
    /// version, and `colours` stands for the palette.
    fn image(&mut self, cart: u32, kept: Option<Picture>, tex: &Tex, colours: u64, g: &Gfx) -> u32 {
        let (linear, frame) = (tex.flags & TEX_LINEAR != 0, self.frame);
        let Some(p) = kept else {
            let size = (tex.w as u64) << 32 | (tex.h as u64) << 8 | (tex.src.bpp as u64) << 1 | linear as u64;
            let key = stir_bytes(stir(colours, size), tex.src.data);
            if let Some(k) = self.loose.get_mut(&key) {
                k.used = frame;
                return k.id;
            }
            let id = self.new_id();
            self.card.image(id, tex.w, tex.h, &texels(tex, g));
            self.loose.insert(key, Kept { what: (), id, n: 0, used: frame });
            return id;
        };
        if let Some(k) = self.images.get_mut(&(cart, p.ptr, linear)) {
            if k.what != (p, colours) {
                k.what = (p, colours);
                self.card.image(k.id, tex.w, tex.h, &texels(tex, g));
            }
            k.used = frame;
            return k.id;
        }
        let id = self.new_id();
        self.card.image(id, tex.w, tex.h, &texels(tex, g));
        self.images.insert((cart, p.ptr, linear), Kept { what: (p, colours), id, n: 0, used: frame });
        id
    }

    /// The number of a shape's triangles, and how many corners they have.
    fn shape(&mut self, s: &Shape) -> (u32, u32) {
        let mut key = s.corners.iter().flatten().fold(s.corners.len() as u64, |h, c| stir(h, c.to_bits() as u64));
        for f in &s.faces {
            key = stir_bytes(key, f);
        }
        if let Some(k) = self.shapes.get_mut(&key) {
            k.used = self.frame;
            return (k.id, k.n);
        }
        let mut all = Vec::with_capacity(s.faces.len() * (FACE_CORNERS - 2) * 3);
        for (i, f) in s.faces.iter().enumerate() {
            let fan = (2..f.len()).flat_map(|k| [f[0], f[k - 1], f[k]]);
            let from = all.len();
            all.extend(vertices(fan.map(|c| Corner { at: s.corners[c as usize], uv: (0.0, 0.0), rgba: !0 })));
            // A face is flat, and its first three corners say how it faces.
            let normal = all[from].normal;
            for v in &mut all[from..] {
                v.normal = normal;
                v.face = if i < 16 { 1.0 } else { -1.0 } / (1u32 << (i % 16)) as f32;
            }
        }
        let (id, n) = (self.new_id(), all.len() as u32);
        self.card.mesh(id, &all);
        self.shapes.insert(key, Kept { what: (), id, n, used: self.frame });
        (id, n)
    }
}

/// Corners for the card, each with the normal of its triangle.
fn vertices(corners: impl Iterator<Item = Corner>) -> Vec<Vertex> {
    let mut out: Vec<Vertex> = corners
        .map(|c| Vertex { at: c.at, uv: [c.uv.0, c.uv.1], rgba: c.rgba.to_be_bytes(), normal: [0; 4], face: 1.0 })
        .collect();
    out.truncate(out.len() / 3 * 3);
    for t in out.chunks_exact_mut(3) {
        let n = d3::unit(d3::cross(d3::sub(t[1].at, t[0].at), d3::sub(t[2].at, t[0].at))).map(|v| (v * 32767.0) as i16);
        for v in t {
            v.normal = [n[0], n[1], n[2], 0];
        }
    }
    out
}

/// An image as R, G, B, A bytes. To be smoothed, colours come times alpha, so
/// that clear texels don't darken an edge.
fn texels(tex: &Tex, g: &Gfx) -> Vec<u8> {
    let raw = Tex { flags: 0, tint: !0, ..*tex };
    let mut out = Vec::with_capacity((tex.w * tex.h * 4) as usize);
    for v in 0..tex.h as i64 {
        for u in 0..tex.w as i64 {
            let c = raw.texel(g, u << 16, v << 16);
            let a = ch(c, 0);
            let c = if tex.flags & TEX_LINEAR != 0 && a < 255 {
                let mul = |s| div255_round(ch(c, s) * a);
                pack(mul(24), mul(16), mul(8), a)
            } else {
                c
            };
            out.extend(c.to_be_bytes());
        }
    }
    out
}

fn clear(rgba: u32) -> bool {
    rgba & 0xFF == 0
}

impl Gfx {
    /// Takes the screen back from the card, if that's where it is. Everything
    /// that looks at the screen or draws on it has to come after this.
    #[inline(always)]
    pub fn settle(&mut self) {
        if self.on_card {
            self.take_back();
        }
    }

    #[cold]
    fn take_back(&mut self) {
        self.on_card = false;
        let mut px = std::mem::take(&mut self.scratch_a);
        px.clear();
        px.resize(self.rgba.len(), 0);
        if desk(|d| d.card.take(self.w, self.h, &mut px)) == Some(true) {
            for (to, p) in self.rgba.iter_mut().zip(&px) {
                *to = u32::from_be(*p);
            }
        } else {
            unplug();
        }
        self.scratch_a = px;
    }

    /// Between frames.
    pub(super) fn card_frame(&self) {
        if self.gl {
            desk(Desk::sweep);
        }
    }

    /// Puts the screen on the card. False if `d3` has to draw.
    fn deal(&mut self) -> bool {
        if !plugged_in() {
            return false;
        }
        if !self.on_card {
            let mut px = std::mem::take(&mut self.scratch_a);
            px.clear();
            px.extend(self.rgba.iter().map(|p| p.to_be()));
            self.on_card = desk(|d| d.card.show(self.w, self.h, &px)).unwrap_or(false);
            if !self.on_card {
                unplug();
            }
            self.scratch_a = px;
        }
        if self.on_card && self.d3.stale {
            desk(|d| d.card.clear_depth());
            self.d3.stale = false;
        }
        self.on_card
    }

    /// Stands for all that decides how an image with a palette looks.
    fn colours(&self, bpp: u32) -> u64 {
        if bpp == 32 {
            return 0;
        }
        (0..=255).fold(1, |h, c| stir(h, self.lookup(c) as u64))
    }

    /// Whether `d3_mesh` has to be given the corners. In a browser, reading
    /// them is a copy; on the desktop they are at hand.
    #[allow(dead_code)]
    pub fn d3_needs(&self, m: &Mesh) -> bool {
        let there = || desk(|d| d.meshes.get(&(self.id, m.ptr)).is_some_and(|k| k.what == *m)) == Some(true);
        !(self.gl && m.version != 0 && there())
    }

    /// Draws triangles once. False if `d3` has to.
    pub(super) fn card_tris(&mut self, tex: Option<&Tex>, corners: &[Corner], flags: u32) -> bool {
        if !self.deal() {
            return false;
        }
        let v = vertices(corners.iter().copied());
        let image = tex.map_or(0, |t| self.image_of(None, t));
        desk(|d| d.card.mesh(ONCE, &v));
        let place = Place { rgba: tex.map_or(!0, |t| t.tint), ..Place::HERE };
        self.play(ONCE, v.len() as u32, image, tex, &[copied(&place)], flags, false);
        true
    }

    /// Draws a mesh at many places. False if `d3` has to.
    pub(super) fn card_mesh(&mut self, m: &Mesh, tex: Option<&Tex>, corners: &[u8], places: &[Place], flags: u32) -> bool {
        if !self.deal() {
            return false;
        }
        let places: Vec<Copied> = places.iter().filter(|p| !clear(p.rgba)).map(copied).collect();
        if m.n == 0 || places.is_empty() {
            return true;
        }
        let image = tex.map_or(0, |t| self.image_of(self.d3.picture.filter(|p| p.version != 0), t));
        let id = desk(|d| d.mesh(self.id, m, corners)).unwrap_or(ONCE);
        self.play(id, m.n, image, tex, &places, flags, false);
        true
    }

    /// Stamps a shape. False if `d3` has to.
    pub(super) fn card_shapes(&mut self, shape: &Shape, stamps: &[Stamp], flags: u32) -> bool {
        if !self.deal() {
            return false;
        }
        let copies: Vec<Copied> = stamps
            .iter()
            .filter(|s| !clear(s.rgba) && s.size > 0.0 && s.size.is_finite())
            .map(|s| Copied {
                m: [[s.size, 0.0, 0.0], [0.0, s.size, 0.0], [0.0, 0.0, s.size], s.at],
                rgba: s.rgba.to_be_bytes(),
                faces: [s.faces as u16, (s.faces >> 16) as u16],
            })
            .collect();
        let Some((id, n)) = desk(|d| d.shape(shape)) else { return false };
        if !copies.is_empty() {
            let turned = d3::turned(&self.d3.model);
            self.play(id, n, 0, None, &copies, flags, turned);
        }
        true
    }

    fn image_of(&self, kept: Option<Picture>, tex: &Tex) -> u32 {
        let colours = self.colours(tex.src.bpp);
        desk(|d| d.image(self.id, kept, tex, colours, self)).unwrap_or(0)
    }

    #[allow(clippy::too_many_arguments)]
    fn play(&mut self, mesh: u32, n: u32, image: u32, tex: Option<&Tex>, copies: &[Copied], flags: u32, turned: bool) {
        let (x0, y0, x1, y1) = self.clip;
        if x0 >= x1 || y0 >= y1 || n == 0 {
            return;
        }
        let (d3, mut u) = (&self.d3, [[0f32; 4]; UNIFORMS]);
        let mut matrix = |at: usize, m: &Mat4| {
            for (to, c) in u[at..at + 4].iter_mut().zip(m.chunks_exact(4)) {
                to.copy_from_slice(c);
            }
        };
        matrix(0, &d3::mul(&d3.view, &d3.model));
        matrix(4, &d3.model);
        let four = |v: [f32; 3], w: f32| [v[0], v[1], v[2], w];
        let is = |b: bool| b as u32 as f32;
        (u[8], u[9]) = (four(d3.sky, is(flags & d3::DAYLIT != 0)), four(d3.ground, 0.0));
        let fog = d3.fog.filter(|_| flags & d3::NO_FOG == 0);
        if let Some(f) = fog {
            u[10] = four(f.rgb, 1.0);
            (u[11][0], u[11][1]) = (f.near, 1.0 / (f.far - f.near));
        }
        let (linear, repeat) = (flags & TEX_LINEAR != 0, flags & TEX_REPEAT != 0);
        if let Some(t) = tex {
            (u[11][2], u[11][3]) = (1.0 / t.w as f32, 1.0 / t.h as f32);
            u[12][2] = if linear { 2.0 } else { 1.0 };
        }
        let mut lights = 0;
        if flags & d3::UNLIT == 0 {
            for l in d3.lights.iter().flatten() {
                (u[14 + lights], u[14 + d3::LIGHTS + lights]) = (four(l.at, l.reach), four(l.rgb, 0.0));
                lights += 1;
            }
        }
        (u[12][0], u[12][1]) = (lights as f32, is(flags & d3::UNLIT != 0));
        u[12][3] = is(self.blend == Blend::Multiply);
        u[13][0] = if turned { -1.0 } else { 1.0 };
        let draw = Draw {
            mesh,
            n,
            image,
            linear,
            repeat,
            two_sided: flags & d3::TWO_SIDED != 0,
            turned,
            keep: flags & d3::GHOST == 0,
            heed: flags & d3::ON_TOP == 0,
            blend: self.blend,
            clip: self.clip,
            uniforms: &u,
            copies,
        };
        desk(|d| d.card.draw(&draw));
    }
}

fn copied(p: &Place) -> Copied {
    Copied { m: p.m, rgba: p.rgba.to_be_bytes(), faces: [!0; 2] }
}

/// What the shaders are given: `u` is as `Gfx::play` fills it in.
/// Both start with the version, which has to come first.
pub const VERTEX_SHADER: &str = r#"#version 100
precision highp float;
attribute vec3 a_at;
attribute vec2 a_uv;
attribute vec4 a_rgba;
attribute vec4 a_normal;
attribute float a_face;
attribute vec3 i_x;
attribute vec3 i_y;
attribute vec3 i_z;
attribute vec3 i_at;
attribute vec4 i_rgba;
attribute vec2 i_faces;
uniform vec4 u[46];
varying vec3 v_at;
varying vec3 v_normal;
varying vec2 v_uv;
varying vec4 v_rgba;
varying float v_w;

void main() {
    // Halving is exact, so this is bit `i` of the faces to be drawn.
    float bits = floor((a_face > 0.0 ? i_faces.x : i_faces.y) * abs(a_face));
    if (bits - 2.0 * floor(bits * 0.5) < 0.5) {
        gl_Position = vec4(2.0, 2.0, 2.0, 1.0);
        return;
    }
    vec4 here = vec4(i_x * a_at.x + i_y * a_at.y + i_z * a_at.z + i_at, 1.0);
    v_at = (mat4(u[4], u[5], u[6], u[7]) * here).xyz;
    mat3 turn = mat3(u[4].xyz, u[5].xyz, u[6].xyz) * mat3(i_x, i_y, i_z);
    // As the cross product of edges turned like this comes out.
    v_normal = cross(turn[1], turn[2]) * a_normal.x + cross(turn[2], turn[0]) * a_normal.y + cross(turn[0], turn[1]) * a_normal.z;
    v_uv = a_uv * u[11].zw;
    v_rgba = a_rgba * i_rgba;
    vec4 p = mat4(u[0], u[1], u[2], u[3]) * here;
    v_w = p.w;
    // Nothing is cut off for being far away.
    if (p.w > 0.0) p.z = min(p.z, p.w * 0.999999);
    gl_Position = vec4(p.x, -p.y, p.z, p.w);
}
"#;

pub const FRAGMENT_SHADER: &str = r#"#version 100
precision highp float;
uniform vec4 u[46];
uniform sampler2D image;
varying vec3 v_at;
varying vec3 v_normal;
varying vec2 v_uv;
varying vec4 v_rgba;
varying float v_w;

void main() {
    vec4 c = v_rgba;
    vec4 t = vec4(1.0);
    if (u[12].z > 0.5) {
        t = texture2D(image, v_uv);
        if (t.a < 0.002) discard;
        if (u[12].z > 1.5) t.rgb /= t.a;
    }
    // How much the sky and the sun count for, if that is what alpha says.
    float day = u[8].w > 0.5 ? c.a : 1.0;
    c.a = t.a * (u[8].w > 0.5 ? 1.0 : c.a);
    if (c.a < 0.002) discard;
    if (u[12].y < 0.5) {
        vec3 n = v_normal * (gl_FrontFacing ? u[13].x : -u[13].x);
        n *= inversesqrt(max(dot(n, n), 1e-30));
        vec3 sum = mix(vec3(1.0), mix(u[9].rgb, u[8].rgb, n.y * 0.5 + 0.5), day);
        for (int i = 0; i < 16; i++) {
            if (float(i) >= u[12].x) break;
            vec4 l = u[14 + i];
            float k;
            if (l.w > 0.0) {
                vec3 to = l.xyz - v_at;
                float d2 = dot(to, to);
                float fade = max(1.0 - d2 / (l.w * l.w), 0.0);
                k = fade * fade * max(dot(to, n), 0.0) / max(sqrt(d2), 1e-6);
            } else {
                k = max(dot(l.xyz, n), 0.0) * day;
            }
            sum += u[30 + i].rgb * k;
        }
        c.rgb *= sum;
    }
    c.rgb = min(c.rgb, 1.0) * t.rgb;
    c.rgb = mix(c.rgb, u[10].rgb, u[10].w * clamp((v_w - u[11].x) * u[11].y, 0.0, 1.0));
    // Multiplying, what is see-through leaves things as they are.
    if (u[12].w > 0.5) c.rgb = mix(vec3(1.0), c.rgb, c.a);
    gl_FragColor = c;
}
"#;

#[cfg(test)]
mod tests {
    use super::*;
    use std::rc::Rc;

    /// Writes down what it's told, and draws one red pixel a call.
    #[derive(Default)]
    struct Paper(Rc<RefCell<Vec<String>>>, Vec<u32>, usize, bool);

    impl Card for Paper {
        fn show(&mut self, _: i32, _: i32, pixels: &[u32]) -> bool {
            self.0.borrow_mut().push("show".into());
            (self.1, self.2) = (pixels.to_vec(), 0);
            !self.3
        }
        fn take(&mut self, _: i32, _: i32, pixels: &mut [u32]) -> bool {
            self.0.borrow_mut().push("take".into());
            pixels.copy_from_slice(&self.1);
            true
        }
        fn clear_depth(&mut self) {
            self.0.borrow_mut().push("clear".into());
        }
        fn mesh(&mut self, id: u32, corners: &[Vertex]) {
            self.0.borrow_mut().push(format!("mesh {id} of {}", corners.len()));
        }
        fn image(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) {
            assert_eq!(rgba.len() as u32, w * h * 4);
            self.0.borrow_mut().push(format!("image {id}"));
        }
        fn drop_mesh(&mut self, id: u32) {
            self.0.borrow_mut().push(format!("drop mesh {id}"));
        }
        fn drop_image(&mut self, id: u32) {
            self.0.borrow_mut().push(format!("drop image {id}"));
        }
        fn draw(&mut self, d: &Draw) {
            self.0.borrow_mut().push(format!("draw {} x{} image {}", d.mesh, d.copies.len(), d.image));
            self.1[self.2] = 0xFF0000FFu32.to_be();
            self.2 += 1;
        }
    }

    fn gl() -> Gfx {
        let mut g = Gfx::new(16, 16, ColorMode::Rgba);
        g.set_mode_number(16, 16, MODE_GL).unwrap();
        g
    }

    /// A triangle that covers the middle of the screen.
    fn corners(rgba: u32) -> Vec<u8> {
        [[-1f32, -1.0], [1.0, -1.0], [0.0, 1.0]]
            .iter()
            .flat_map(|p| [p[0].to_bits(), p[1].to_bits(), 0, (p[0] + 1.0).to_bits(), 0, rgba])
            .flat_map(u32::to_le_bytes)
            .collect()
    }

    #[test]
    fn what_stays_the_same_is_sent_once() {
        let said = Rc::new(RefCell::new(Vec::new()));
        plug_in(Box::new(Paper(said.clone(), Vec::new(), 0, false)));
        let heard = || std::mem::take(&mut *said.borrow_mut());
        let mut g = gl();
        let (c, texels) = (corners(!0), [255u8; 16]);
        let src = Src::new(&texels, 0, 32, 2, 2).unwrap();
        let tex = Tex { src: &src, x: 0, y: 0, w: 2, h: 2, flags: 0, tint: !0 };
        let frame = |g: &mut Gfx, version| {
            g.frame_start();
            g.cls(0x000000FF);
            g.d3_image(Some(Picture { ptr: 5, bpp: 32, w: 2, h: 2, version: 1 }));
            for _ in 0..2 {
                g.d3_mesh(&Mesh::new(64, 3, version), Some(&tex), &c, &[Place::HERE; 2], 0);
            }
            g.settle();
        };
        assert!(g.d3_needs(&Mesh::new(64, 3, 1)));
        frame(&mut g, 1);
        assert_eq!(heard(), ["show", "clear", "image 1", "mesh 2 of 3", "draw 2 x2 image 1", "draw 2 x2 image 1", "take"]);
        assert_eq!([g.pget(0, 0), g.pget(1, 0), g.pget(2, 0)], [0xFF0000FF, 0xFF0000FF, 0xFF]);
        assert!(!g.d3_needs(&Mesh::new(64, 3, 1)) && g.d3_needs(&Mesh::new(64, 3, 2)));
        frame(&mut g, 1);
        assert_eq!(heard(), ["show", "clear", "draw 2 x2 image 1", "draw 2 x2 image 1", "take"]);
        frame(&mut g, 2);
        assert_eq!(heard()[2..4], ["mesh 2 of 3", "draw 2 x2 image 1"]);
        // Another cart's are its own, though they are at the same address.
        assert!(gl().d3_needs(&Mesh::new(64, 3, 2)));
        // Nothing asks for the screen when all of it is painted over.
        g.d3_mesh(&Mesh::new(64, 3, 2), None, &c, &[Place::HERE], 0);
        g.cls(0xFF);
        g.settle();
        assert!(!heard().contains(&"take".to_string()));
        for _ in 0..KEEP + 2 * SWEEP {
            g.frame_start();
        }
        let mut last = heard();
        last.sort();
        assert_eq!(last, ["drop image 1", "drop mesh 2"]);
        // Version 0 is sent every time.
        assert!(g.d3_needs(&Mesh::new(64, 3, 0)));
        frame(&mut g, 0);
        assert_eq!(heard().iter().filter(|s| *s == "mesh 0 of 3").count(), 2);
    }

    #[test]
    fn without_a_card_or_when_it_is_gone_the_console_draws() {
        let c = corners(0x20C040FF);
        let draw = |g: &mut Gfx| {
            g.frame_start();
            g.cls(0xFF);
            g.d3_mesh(&Mesh::new(64, 3, 1), None, &c, &[Place::HERE], d3::UNLIT);
            g.settle();
            (g.pget(8, 8), g.look())
        };
        let mut plain = Gfx::new(16, 16, ColorMode::Rgba);
        let want = draw(&mut plain);
        assert_eq!(want.0, 0x20C040FF);
        let mut g = gl();
        let alone = draw(&mut g);
        assert_eq!(alone.0, want.0);
        plug_in(Box::new(Paper(Default::default(), Vec::new(), 0, true)));
        assert_eq!(draw(&mut g), alone);
        assert!(!plugged_in());
        // What replays compare is the same with a card that draws otherwise.
        plug_in(Box::new(Paper::default()));
        let other = draw(&mut g);
        assert!(other.0 != alone.0 && other.1 == alone.1);
        // And not when something else is drawn, or in another place.
        g.d3_mesh(&Mesh::new(64, 3, 2), None, &c, &[Place::HERE], d3::UNLIT);
        assert_ne!(g.look(), alone.1);
        // Once all is painted over, it's the pixels again.
        (g.cls(0xFF), plain.cls(0xFF));
        assert_eq!(g.look(), plain.look());
    }

    #[test]
    fn a_state_keeps_the_mode() {
        let mut g = gl();
        for drawn in [false, true] {
            if drawn {
                g.d3_mesh(&Mesh::new(64, 3, 1), None, &corners(!0), &[Place::HERE], 0);
            }
            let mut e = crate::state::Enc::default();
            g.save_state(&mut e);
            let mut h = Gfx::new(16, 16, ColorMode::Indexed);
            h.load_state(&mut crate::state::Dec::new(&e.buf)).unwrap();
            assert_eq!((h.mode_number(), h.shown_by_card, h.pget(8, 8)), (MODE_GL, drawn, g.pget(8, 8)));
        }
    }
}
