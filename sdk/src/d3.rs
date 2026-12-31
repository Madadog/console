//! Solid shapes with depth: triangles, and one shape stamped many times.
//!
//! Each frame starts with no lights, no fog and nothing drawn, so set the view
//! first and the rest after it, every frame:
//!
//! ```ignore
//! d3::view(&Mat4::perspective(1.0, 16.0 / 9.0, 0.1, 100.0).then_first(&Mat4::eye([0.0, 2.0, 5.0], yaw, pitch)));
//! d3::ambient(0x404050, 0x302010);
//! d3::light(0, [2.0, 3.0, 0.0], 12.0, 0xFFC080, 1.0);
//! d3::shapes(&d3::CUBE, &[Stamp::new([0.0, 0.0, 0.0], 1.0, rgb(200, 80, 40))], 0);
//! ```
//!
//! Space is right-handed with `y` up, matrices are laid out as in OpenGL, and
//! a face is seen from the side on which its corners go round anticlockwise.
//! The flags `TEX_LINEAR` and `TEX_REPEAT` work here as well.

use crate::{sys, Image};

/// Not touched by lights: drawn in its own colour.
pub const UNLIT: u32 = 32;
pub const NO_FOG: u32 = 64;
/// Seen from behind as well.
pub const TWO_SIDED: u32 = 128;
/// Is hidden by what is nearer, but hides nothing itself: for see-through
/// things, which are drawn last.
pub const GHOST: u32 = 256;
/// Is not hidden by anything.
pub const ON_TOP: u32 = 512;
/// For light that was worked out beforehand, under an open sky. It is solid, and
/// alpha says how much of its light comes from outside: `ambient` and lights
/// without a reach count for that much, and the rest of its colour is there at
/// night as well. So day turns to night without another mesh.
pub const DAYLIT: u32 = 1024;

pub const LIGHTS: i32 = 16;

/// Four columns of four, as OpenGL has them.
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Mat4(pub [f32; 16]);

impl Mat4 {
    pub const IDENTITY: Mat4 = Mat4::basis([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], [0.0; 3]);

    /// Takes the axes to `x`, `y` and `z`, and the origin to `at`.
    #[rustfmt::skip]
    pub const fn basis(x: [f32; 3], y: [f32; 3], z: [f32; 3], at: [f32; 3]) -> Mat4 {
        Mat4([
            x[0], x[1], x[2], 0.0,
            y[0], y[1], y[2], 0.0,
            z[0], z[1], z[2], 0.0,
            at[0], at[1], at[2], 1.0,
        ])
    }
    pub const fn translate(at: [f32; 3]) -> Mat4 {
        Mat4::basis([1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0], at)
    }
    pub const fn scale(k: [f32; 3]) -> Mat4 {
        Mat4::basis([k[0], 0.0, 0.0], [0.0, k[1], 0.0], [0.0, 0.0, k[2]], [0.0; 3])
    }
    /// A turn about `x`, from `y` towards `z`.
    pub fn turn_x(a: f32) -> Mat4 {
        let (s, c) = sin_cos(a);
        Mat4::basis([1.0, 0.0, 0.0], [0.0, c, s], [0.0, -s, c], [0.0; 3])
    }
    /// A turn about `y`, from `z` towards `x`.
    pub fn turn_y(a: f32) -> Mat4 {
        let (s, c) = sin_cos(a);
        Mat4::basis([c, 0.0, -s], [0.0, 1.0, 0.0], [s, 0.0, c], [0.0; 3])
    }
    /// A turn about `z`, from `x` towards `y`.
    pub fn turn_z(a: f32) -> Mat4 {
        let (s, c) = sin_cos(a);
        Mat4::basis([c, s, 0.0], [-s, c, 0.0], [0.0, 0.0, 1.0], [0.0; 3])
    }
    /// What an eye looking along `-z` sees. `tall` is how much of the height is
    /// seen at a distance of 1, from the middle up: 1 is 90 degrees in all.
    #[rustfmt::skip]
    pub fn perspective(tall: f32, aspect: f32, near: f32, far: f32) -> Mat4 {
        Mat4([
            1.0 / (tall * aspect), 0.0, 0.0, 0.0,
            0.0, 1.0 / tall, 0.0, 0.0,
            0.0, 0.0, (far + near) / (near - far), -1.0,
            0.0, 0.0, 2.0 * far * near / (near - far), 0.0,
        ])
    }
    /// The world as an eye at `at` has it. At yaw 0 it looks along `-z`;
    /// yaw turns it right and pitch up.
    pub fn eye(at: [f32; 3], yaw: f32, pitch: f32) -> Mat4 {
        Mat4::turn_x(-pitch).then_first(&Mat4::turn_y(yaw)).then_first(&Mat4::translate([-at[0], -at[1], -at[2]]))
    }
    /// Does `first`, and then this: the product `self * first`.
    pub fn then_first(&self, first: &Mat4) -> Mat4 {
        let (a, b) = (&self.0, &first.0);
        let mut m = [0.0; 16];
        for (i, v) in m.iter_mut().enumerate() {
            let (r, c) = (i % 4, i / 4 * 4);
            *v = a[r] * b[c] + a[4 + r] * b[c + 1] + a[8 + r] * b[c + 2] + a[12 + r] * b[c + 3];
        }
        Mat4(m)
    }
    /// Where a point ends up, still to be divided by the last number.
    pub fn apply(&self, p: [f32; 3]) -> [f32; 4] {
        let m = &self.0;
        core::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r])
    }
}

/// Close enough to the real ones that turned things keep their shape, and the
/// same on every machine.
pub fn sin_cos(a: f32) -> (f32, f32) {
    use core::f32::consts::{FRAC_PI_2, PI, TAU};
    let sin = |a: f32| {
        let mut a = a % TAU;
        if a > PI {
            a -= TAU;
        } else if a < -PI {
            a += TAU;
        }
        if a > FRAC_PI_2 {
            a = PI - a;
        } else if a < -FRAC_PI_2 {
            a = -PI - a;
        }
        let s = a * a;
        a * (1.0 - s / 6.0 * (1.0 - s / 20.0 * (1.0 - s / 42.0 * (1.0 - s / 72.0 * (1.0 - s / 110.0)))))
    };
    (sin(a), sin(a + FRAC_PI_2))
}

/// A corner of a triangle: where it is, the texel there, and a colour
/// (`0xRRGGBBAA`) that the texture is multiplied by.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Corner {
    pub at: [f32; 3],
    pub u: f32,
    pub v: f32,
    pub rgba: u32,
}

impl Corner {
    pub const fn new(at: [f32; 3], u: f32, v: f32, rgba: u32) -> Corner {
        Corner { at, u, v, rgba }
    }
}

/// One stamp of a shape: where, how big, a bit for each face to draw (the
/// first face is bit 0), and a colour.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Stamp {
    pub at: [f32; 3],
    pub size: f32,
    pub faces: u32,
    pub rgba: u32,
}

impl Stamp {
    /// With all of its faces.
    pub const fn new(at: [f32; 3], size: f32, rgba: u32) -> Stamp {
        Stamp { at, size, faces: !0, rgba }
    }
}

/// The projection, times where the eye is: what takes the world to the screen.
pub fn view(m: &Mat4) { unsafe { sys::d3_view(m.0.as_ptr()) } }
/// Where what is drawn from now on is in the world.
pub fn model(m: &Mat4) { unsafe { sys::d3_model(m.0.as_ptr()) } }
/// Lamp `i` (0 to 15) at `at`, which fades to nothing `reach` away. With a reach
/// of 0 it is the sun, in the direction of `at`. A power of 0 puts it out.
pub fn light(i: i32, at: [f32; 3], reach: f32, rgb: u32, power: f32) {
    unsafe { sys::d3_light(i, at[0], at[1], at[2], reach, rgb, power) }
}
/// The light there is without any lamps (`0xRRGGBB`), on what faces up and on
/// what faces down. White at first.
pub fn ambient(sky: u32, ground: u32) { unsafe { sys::d3_ambient(sky, ground) } }
/// Things fade into a colour from `near` on, and are gone at `far`.
pub fn fog(rgb: u32, near: f32, far: f32) { unsafe { sys::d3_fog(rgb, near, far) } }
/// Whatever is drawn after this is in front of whatever was before.
pub fn clear() { unsafe { sys::d3_clear() } }
/// Draws triangles, three corners to each.
pub fn tris(corners: &[Corner], flags: u32) {
    unsafe { sys::d3_tris(core::ptr::null(), 0, 0, 0, corners.as_ptr(), corners.len() as i32, !0, flags as i32) }
}
/// Draws triangles cut out of an image.
pub fn tris_of(image: &Image, corners: &[Corner], tint: u32, flags: u32) {
    image.check();
    unsafe { sys::d3_tris(image.data.as_ptr(), image.bpp, image.w, image.h, corners.as_ptr(), corners.len() as i32, tint, flags as i32) }
}

/// One copy of a mesh: where its axes and its middle go, and a colour
/// (`0xRRGGBBAA`) that it is multiplied by.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub x: [f32; 3],
    pub y: [f32; 3],
    pub z: [f32; 3],
    pub at: [f32; 3],
    pub rgba: u32,
}

impl Place {
    /// `m` only moves, turns, scales or slants: the last row is not looked at.
    pub const fn new(m: &Mat4, rgba: u32) -> Place {
        let m = &m.0;
        Place { x: [m[0], m[1], m[2]], y: [m[4], m[5], m[6]], z: [m[8], m[9], m[10]], at: [m[12], m[13], m[14]], rgba }
    }
}

/// A version nobody has had yet, for [`image`] and [`mesh`].
pub fn fresh() -> u32 {
    use core::sync::atomic::{AtomicU32, Ordering::Relaxed};
    static LAST: AtomicU32 = AtomicU32::new(0);
    LAST.fetch_add(1, Relaxed) + 1
}

/// The image that every [`mesh`] after this is cut out of, until the end of the
/// frame. Like the corners of a mesh, its pixels are only read again when
/// `version` is another than before, or 0.
pub fn image(image: &Image, version: u32) {
    image.check();
    unsafe { sys::d3_image(image.data.as_ptr(), image.bpp, image.w, image.h, version) }
}
/// Meshes after this have only the colours of their corners.
pub fn no_image() { unsafe { sys::d3_image(core::ptr::null(), 0, 0, 0, 0) } }

/// Draws triangles that stay the same for many frames, where [`model`] says.
///
/// With [`Mode::Gl`](crate::Mode::Gl) the graphics card keeps them, so that
/// drawing them again costs next to nothing. It goes by where the corners are
/// in memory, how many, and `version`: whenever you change any, or put others
/// in the same place, give a [`fresh`] one. With version 0 nothing is kept.
/// There is nothing to free: what isn't drawn for a while is forgotten.
pub fn mesh(corners: &[Corner], version: u32, flags: u32) {
    unsafe { sys::d3_mesh(corners.as_ptr(), corners.len() as i32, version, core::ptr::null(), 1, flags as i32) }
}
/// Draws a mesh many times over, each at its own place within [`model`].
pub fn meshes(corners: &[Corner], version: u32, places: &[Place], flags: u32) {
    if !places.is_empty() {
        unsafe { sys::d3_mesh(corners.as_ptr(), corners.len() as i32, version, places.as_ptr(), places.len() as i32, flags as i32) }
    }
}

/// Stamps a convex shape at many places: far quicker than its triangles.
///
/// A shape is a list of numbers: how many corners (to 64) and faces (to 32), the bits of
/// `x y z` of each corner, then for each face how many corners it has (to 8)
/// and which. [`CUBE`], [`OCTAHEDRON`] and [`CELL`] are ready-made.
pub fn shapes(shape: &[u32], stamps: &[Stamp], flags: u32) {
    let fits = shape.len() >= 2 && {
        let mut at = 2 + shape[0] as usize * 3;
        let mut left = shape[1];
        while left > 0 && at < shape.len() {
            at += 1 + shape[at] as usize;
            left -= 1;
        }
        left == 0 && at <= shape.len()
    };
    assert!(fits, "the shape is shorter than it says");
    unsafe { sys::d3_shapes(shape.as_ptr(), stamps.as_ptr(), stamps.len() as i32, flags as i32) }
}

/// Reaches 1 to each side. Its faces look along `+x -x +y -y +z -z`.
pub const CUBE: [u32; 56] = {
    let mut s = [0; 56];
    (s[0], s[1]) = (8, 6);
    let mut i = 0;
    while i < 24 {
        s[2 + i] = if i / 3 >> (i % 3) & 1 == 1 { 1f32 } else { -1.0 }.to_bits();
        i += 1;
    }
    const FACES: [[u32; 4]; 6] = [[1, 3, 7, 5], [0, 4, 6, 2], [2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [0, 2, 3, 1]];
    let mut f = 0;
    while f < 6 {
        s[26 + f * 5] = 4;
        let mut k = 0;
        while k < 4 {
            s[27 + f * 5 + k] = FACES[f][k];
            k += 1;
        }
        f += 1;
    }
    s
};

/// Reaches 1 along each axis. Face `i` looks towards `-x` if bit 0 of `i` is
/// set, `-y` if bit 1 is and `-z` if bit 2 is.
pub const OCTAHEDRON: [u32; 52] = {
    let mut s = [0; 52];
    (s[0], s[1]) = (6, 8);
    let mut i = 0;
    while i < 6 {
        s[2 + i * 3 + i / 2] = if i % 2 == 0 { 1f32 } else { -1.0 }.to_bits();
        i += 1;
    }
    let mut f = 0;
    while f < 8 {
        let (x, y, z) = (f & 1, 2 + (f >> 1 & 1), 4 + (f >> 2));
        let odd = (f ^ f >> 1 ^ f >> 2) & 1 == 1;
        s[20 + f * 4] = 3;
        s[21 + f * 4] = x as u32;
        s[22 + f * 4] = if odd { z } else { y } as u32;
        s[23 + f * 4] = if odd { y } else { z } as u32;
        f += 1;
    }
    s
};

/// An octahedron with its tips cut off, which fills space without a gap: put
/// one wherever three whole numbers are all even or all odd, and each touches
/// 14 others. Its square faces lie 1 from the middle.
///
/// The first six faces are the squares, towards the cells at `+x -x +y -y +z
/// -z`, 2 away. Face `6 + i` is a hexagon, towards the cell 1 away on each axis,
/// to the negative side for `x y z` if bit 0, 1, 2 of `i` is set.
pub const CELL: [u32; 160] = {
    let mut s = [0; 160];
    (s[0], s[1]) = (24, 14);
    // The corners are (0, 1, 2) in any order with any signs, halved.
    let mut corners = [[0i32; 3]; 24];
    let (mut n, mut at) = (0, 0);
    while at < 125 {
        let c = [at % 5 - 2, at / 5 % 5 - 2, at / 25 - 2];
        if c[0] * c[0] + c[1] * c[1] + c[2] * c[2] == 5 && c[0] * c[1] * c[2] == 0 {
            corners[n] = c;
            let mut k = 0;
            while k < 3 {
                s[2 + n * 3 + k] = (c[k] as f32 / 2.0).to_bits();
                k += 1;
            }
            n += 1;
        }
        at += 1;
    }
    const fn which(corners: &[[i32; 3]; 24], c: [i32; 3]) -> u32 {
        let mut i = 0;
        while corners[i][0] != c[0] || corners[i][1] != c[1] || corners[i][2] != c[2] {
            i += 1;
        }
        i as u32
    }
    let mut to = 74;
    let mut f = 0;
    while f < 6 {
        const ROUND: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];
        let (axis, side) = (f / 2, 1 - f as i32 % 2 * 2);
        s[to] = 4;
        let mut k = 0;
        while k < 4 {
            let mut c = [0; 3];
            c[axis] = 2 * side;
            c[(axis + 1) % 3] = ROUND[k][0];
            c[(axis + 2) % 3] = ROUND[k][1] * side;
            s[to + 1 + k] = which(&corners, c);
            k += 1;
        }
        to += 5;
        f += 1;
    }
    let mut f = 0;
    while f < 8 {
        const ROUND: [[i32; 3]; 6] = [[2, 1, 0], [1, 2, 0], [0, 2, 1], [0, 1, 2], [1, 0, 2], [2, 0, 1]];
        let sign = [1 - 2 * (f & 1), 1 - 2 * (f >> 1 & 1), 1 - 2 * (f >> 2)];
        let odd = sign[0] * sign[1] * sign[2] < 0;
        s[to] = 6;
        let mut k = 0;
        while k < 6 {
            let c = ROUND[if odd { 5 - k } else { k }];
            s[to + 1 + k] = which(&corners, [c[0] * sign[0], c[1] * sign[1], c[2] * sign[2]]);
            k += 1;
        }
        to += 7;
        f += 1;
    }
    s
};

#[cfg(test)]
mod tests {
    use super::*;

    /// Corners and faces of a shape, checking that the faces look outwards and
    /// that every edge has a face on both sides.
    fn check(s: &[u32], out: impl Fn(usize) -> [f32; 3]) {
        let c = |i: u32| -> [f32; 3] { core::array::from_fn(|k| f32::from_bits(s[2 + i as usize * 3 + k])) };
        let mut at = 2 + s[0] as usize * 3;
        let mut edges = [[0u8; 24]; 24];
        for f in 0..s[1] as usize {
            let n = s[at] as usize;
            let face = &s[at + 1..at + 1 + n];
            for i in 0..n {
                let (a, b, d) = (face[i], face[(i + 1) % n], face[(i + 2) % n]);
                edges[a as usize][b as usize] += 1;
                let (p, q, r) = (c(a), c(b), c(d));
                let (u, v): ([f32; 3], [f32; 3]) = (core::array::from_fn(|k| q[k] - p[k]), core::array::from_fn(|k| r[k] - q[k]));
                let normal = [u[1] * v[2] - u[2] * v[1], u[2] * v[0] - u[0] * v[2], u[0] * v[1] - u[1] * v[0]];
                let o = out(f);
                assert!((0..3).all(|k| normal[k] * o[k] >= 0.0 && (o[k] != 0.0 || normal[k] == 0.0)), "face {f}: {normal:?}");
            }
            at += 1 + n;
        }
        assert_eq!(at, s.len());
        for a in 0..24 {
            for b in 0..24 {
                assert!(edges[a][b] <= 1 && edges[a][b] == edges[b][a]);
            }
        }
    }

    #[test]
    fn shapes_are_closed_and_face_outwards() {
        let axis = |f: usize| core::array::from_fn(|k| if k == f / 2 { 1.0 - (f % 2) as f32 * 2.0 } else { 0.0 });
        let corner = |f: usize| core::array::from_fn(|k| 1.0 - (f >> k & 1) as f32 * 2.0);
        check(&CUBE, axis);
        check(&OCTAHEDRON, corner);
        check(&CELL, |f| if f < 6 { axis(f) } else { corner(f - 6) });
    }

    #[test]
    fn the_eye_looks_where_it_should() {
        let near = |a: [f32; 4], b: [f32; 3]| (0..3).all(|k| (a[k] - b[k]).abs() < 1e-5);
        let e = Mat4::eye([1.0, 2.0, 3.0], 0.0, 0.0);
        assert!(near(e.apply([1.0, 2.0, 0.0]), [0.0, 0.0, -3.0]));
        // Turned right by a quarter it looks along +x, and up is up.
        let e = Mat4::eye([1.0, 2.0, 3.0], core::f32::consts::FRAC_PI_2, 0.0);
        assert!(near(e.apply([5.0, 3.0, 3.0]), [0.0, 1.0, -4.0]));
        // Looking up, what is above is ahead.
        let e = Mat4::eye([0.0; 3], 0.0, core::f32::consts::FRAC_PI_2);
        assert!(near(e.apply([0.0, 2.0, 0.0]), [0.0, 0.0, -2.0]));
        for i in -100..100 {
            let a = i as f32 * 0.13;
            let (s, c) = sin_cos(a);
            assert!((s * s + c * c - 1.0).abs() < 1e-6 && (s - a.sin()).abs() < 1e-5);
        }
    }
}
