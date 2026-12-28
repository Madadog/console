//! The forms a cell can have: a cube, or a cube with something cut away.
//!
//! All of them are convex, so each is a handful of faces, and a point is inside
//! when it is behind every one. Directions go 0 `+x`, 1 `+z`, 2 `-x`, 3 `-z`,
//! which is how a quarter turn takes one to the next.

use crate::maths::*;
use std::sync::OnceLock;

pub const CUBE: u8 = 0;
pub const SLAB: u8 = 1;
pub const SLAB_TOP: u8 = 2;
/// Rises towards a direction: add 0 to 3.
pub const RAMP: u8 = 3;
/// The same upside down: a bracket below a ceiling, thickest at that side.
pub const UNDER: u8 = 7;
/// Where two ramps meet at an outer edge, highest towards the corner between a
/// direction and the next one.
pub const HIP: u8 = 11;
/// Where they meet at an inner edge.
pub const VALLEY: u8 = 15;
/// Upright, cut from corner to corner; what is left is towards that corner.
pub const WEDGE: u8 = 19;
pub const PILLAR: u8 = 23;
pub const POST: u8 = 24;
pub const SPIRE: u8 = 25;
pub const UNDER_HIP: u8 = 26;
pub const FORMS: usize = 30;

/// To the cell at each side, in the order of the SDK's cube: `+x -x +y -y +z -z`.
pub const SIDES: [[i32; 3]; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
/// Directions as steps in `x` and `z`.
pub const WAYS: [[i32; 2]; 4] = [[1, 0], [0, 1], [-1, 0], [0, -1]];

pub struct Face {
    pub at: Vec<V3>,
    pub n: V3,
    pub d: f32,
    /// The side of the cube it lies on, if it does.
    pub side: Option<usize>,
}

pub struct Form {
    pub faces: Vec<Face>,
    /// What of each side is covered: 0 nothing, 1 all of it, or a number that
    /// is the same for the same part.
    pub cover: [u16; 6],
    /// How much of a cube is left.
    pub bulk: f32,
}

/// Counted so that the outside sees them go round anticlockwise.
fn hull(points: &[V3]) -> Vec<Vec<V3>> {
    let mut faces: Vec<(V3, f32)> = Vec::new();
    let n = points.len();
    for a in 0..n {
        for b in 0..n {
            for c in 0..n {
                let m = (points[b] - points[a]).cross(points[c] - points[a]);
                if m.len2() < 1e-8 {
                    continue;
                }
                let m = m.unit();
                let d = m.dot(points[a]);
                if points.iter().all(|p| m.dot(*p) <= d + 1e-4) && faces.iter().all(|f| f.0.dot(m) < 0.999) {
                    faces.push((m, d));
                }
            }
        }
    }
    faces.iter().map(|&(m, d)| {
        let mut on: Vec<V3> = points.iter().copied().filter(|p| (m.dot(*p) - d).abs() < 1e-4).collect();
        let mid = on.iter().fold(V3::ZERO, |s, p| s + *p) * (1.0 / on.len() as f32);
        let u = (on[0] - mid).unit();
        let v = m.cross(u);
        on.sort_by(|p, q| {
            let a = |p: &V3| (*p - mid).dot(v).atan2((*p - mid).dot(u));
            a(p).total_cmp(&a(q))
        });
        on
    }).collect()
}

fn points(form: u8) -> Vec<V3> {
    let boxed = |x0: f32, x1: f32, y0: f32, y1: f32| -> Vec<V3> {
        (0..8).map(|i| v3(if i & 1 == 0 { x0 } else { x1 }, if i & 2 == 0 { y0 } else { y1 }, if i & 4 == 0 { x0 } else { x1 })).collect()
    };
    let p = |l: &[[f32; 3]]| -> Vec<V3> { l.iter().map(|c| v3(c[0], c[1], c[2])).collect() };
    let turn = |l: Vec<V3>, by: u8| -> Vec<V3> { (0..by).fold(l, |l, _| l.iter().map(|q| v3(1.0 - q.z, q.y, q.x)).collect()) };
    let flip = |l: Vec<V3>| -> Vec<V3> { l.iter().map(|q| v3(q.x, 1.0 - q.y, q.z)).collect() };
    let ramp = || p(&[[0., 0., 0.], [1., 0., 0.], [0., 0., 1.], [1., 0., 1.], [1., 1., 0.], [1., 1., 1.]]);
    let hip = || p(&[[0., 0., 0.], [1., 0., 0.], [0., 0., 1.], [1., 0., 1.], [1., 1., 1.]]);
    match form {
        SLAB => boxed(0.0, 1.0, 0.0, 0.5),
        SLAB_TOP => boxed(0.0, 1.0, 0.5, 1.0),
        3..=6 => turn(ramp(), form - RAMP),
        7..=10 => turn(flip(ramp()), form - UNDER),
        11..=14 => turn(hip(), form - HIP),
        15..=18 => turn(p(&[[0., 0., 0.], [1., 0., 0.], [0., 0., 1.], [1., 0., 1.], [1., 1., 0.], [0., 1., 1.], [1., 1., 1.]]), form - VALLEY),
        19..=22 => turn(p(&[[1., 0., 0.], [0., 0., 1.], [1., 0., 1.], [1., 1., 0.], [0., 1., 1.], [1., 1., 1.]]), form - WEDGE),
        PILLAR => {
            let (a, b) = (0.29, 0.71);
            let ring = [[a, 0.0], [b, 0.0], [1.0, a], [1.0, b], [b, 1.0], [a, 1.0], [0.0, b], [0.0, a]];
            ring.iter().flat_map(|r| [v3(r[0], 0.0, r[1]), v3(r[0], 1.0, r[1])]).collect()
        }
        POST => boxed(0.32, 0.68, 0.0, 1.0),
        SPIRE => p(&[[0., 0., 0.], [1., 0., 0.], [0., 0., 1.], [1., 0., 1.], [0.5, 1., 0.5]]),
        26..=29 => turn(flip(hip()), form - UNDER_HIP),
        _ => boxed(0.0, 1.0, 0.0, 1.0),
    }
}

fn build(form: u8) -> Form {
    let faces: Vec<Face> = hull(&points(form)).into_iter().map(|at| {
        let n = (at[1] - at[0]).cross(at[2] - at[1]).unit();
        let d = n.dot(at[0]);
        let side = SIDES.iter().enumerate().position(|(k, s)| {
            let out = v3(s[0] as f32, s[1] as f32, s[2] as f32);
            n.dot(out) > 0.999 && d > if k % 2 == 0 { 0.999 } else { -0.001 }
        });
        Face { at, n, d, side }
    }).collect();
    let mut cover = [0; 6];
    let mut bulk = 0.0;
    for f in &faces {
        for i in 2..f.at.len() {
            bulk += f.at[0].dot(f.at[i - 1].cross(f.at[i])) / 6.0;
        }
        let Some(k) = f.side else { continue };
        let area: f32 = (2..f.at.len()).map(|i| (f.at[i - 1] - f.at[0]).cross(f.at[i] - f.at[0]).len() * 0.5).sum();
        // Without the axis it looks along, so that both sides say the same.
        let mut on: Vec<(i32, i32)> = f.at.iter().map(|p| {
            let a = p.arr();
            ((a[(k / 2 + 1) % 3] * 20.0).round() as i32, (a[(k / 2 + 2) % 3] * 20.0).round() as i32)
        }).collect();
        on.sort();
        cover[k] = if area > 0.999 { 1 } else { on.iter().fold(7u32, |h, p| (h * 31 + p.0 as u32) * 37 + p.1 as u32) as u16 | 2 };
    }
    Form { faces, cover, bulk }
}

pub fn forms() -> &'static [Form] {
    static ALL: OnceLock<Vec<Form>> = OnceLock::new();
    ALL.get_or_init(|| (0..FORMS as u8).map(build).collect())
}

impl Form {
    /// Whether a point is in it, given from the cell's lowest corner.
    pub fn holds(&self, p: V3) -> bool {
        self.faces.iter().all(|f| f.n.dot(p) <= f.d)
    }
    /// Where a ray goes into it: how far, and which face.
    pub fn ray(&self, p: V3, d: V3) -> Option<(f32, usize)> {
        let (mut t0, mut t1, mut on) = (0.0f32, f32::MAX, None);
        for (i, f) in self.faces.iter().enumerate() {
            let (k, away) = (f.n.dot(d), f.d - f.n.dot(p));
            if k.abs() < 1e-7 {
                if away < 0.0 {
                    return None;
                }
            } else if k < 0.0 {
                if away / k > t0 || on.is_none() && away / k >= 0.0 {
                    (t0, on) = (away / k, Some(i));
                }
            } else {
                t1 = t1.min(away / k);
            }
        }
        (t0 <= t1).then_some((t0, on.unwrap_or(0)))
    }
}

/// What a form becomes when it is turned by quarters about the upright.
pub fn turned(form: u8, by: u8) -> u8 {
    match form {
        3..=22 => (form - 3) / 4 * 4 + 3 + ((form - 3) % 4 + by) % 4,
        26..=29 => 26 + (form - 26 + by) % 4,
        _ => form,
    }
}
