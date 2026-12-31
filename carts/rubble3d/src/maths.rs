//! Points in space, turns, and a source of chance.

use std::ops::{Add, AddAssign, Mul, Neg, Sub, SubAssign};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct V3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

pub const fn v3(x: f32, y: f32, z: f32) -> V3 {
    V3 { x, y, z }
}

impl V3 {
    pub const ZERO: V3 = v3(0.0, 0.0, 0.0);
    pub const UP: V3 = v3(0.0, 1.0, 0.0);

    pub fn dot(self, o: V3) -> f32 {
        self.x * o.x + self.y * o.y + self.z * o.z
    }
    pub fn cross(self, o: V3) -> V3 {
        v3(self.y * o.z - self.z * o.y, self.z * o.x - self.x * o.z, self.x * o.y - self.y * o.x)
    }
    pub fn len2(self) -> f32 {
        self.dot(self)
    }
    pub fn len(self) -> f32 {
        self.len2().sqrt()
    }
    /// As long as 1, or nothing if it was nothing.
    pub fn unit(self) -> V3 {
        let l = self.len();
        if l > 1e-9 { self * (1.0 / l) } else { V3::ZERO }
    }
    /// Without its height.
    pub fn flat(self) -> V3 {
        v3(self.x, 0.0, self.z)
    }
    /// No longer than `most`.
    pub fn at_most(self, most: f32) -> V3 {
        let l = self.len();
        if l > most { self * (most / l) } else { self }
    }
    pub fn mix(self, o: V3, k: f32) -> V3 {
        self + (o - self) * k
    }
    /// Each part by the same of another, as light does with colours.
    pub fn times(self, o: V3) -> V3 {
        v3(self.x * o.x, self.y * o.y, self.z * o.z)
    }
    pub fn arr(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }
    /// Which way an eye looks: along `-z` at yaw 0, and further right as it grows.
    pub fn looking(yaw: f32, pitch: f32) -> V3 {
        v3(yaw.sin() * pitch.cos(), pitch.sin(), -yaw.cos() * pitch.cos())
    }
    /// The yaw that looks this way.
    pub fn yaw(self) -> f32 {
        self.x.atan2(-self.z)
    }
}

impl Add for V3 {
    type Output = V3;
    fn add(self, o: V3) -> V3 {
        v3(self.x + o.x, self.y + o.y, self.z + o.z)
    }
}
impl Sub for V3 {
    type Output = V3;
    fn sub(self, o: V3) -> V3 {
        v3(self.x - o.x, self.y - o.y, self.z - o.z)
    }
}
impl Mul<f32> for V3 {
    type Output = V3;
    fn mul(self, k: f32) -> V3 {
        v3(self.x * k, self.y * k, self.z * k)
    }
}
impl Neg for V3 {
    type Output = V3;
    fn neg(self) -> V3 {
        self * -1.0
    }
}
impl AddAssign for V3 {
    fn add_assign(&mut self, o: V3) {
        *self = *self + o;
    }
}
impl SubAssign for V3 {
    fn sub_assign(&mut self, o: V3) {
        *self = *self - o;
    }
}

/// Three columns: where a turned thing's axes point.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct M3(pub [V3; 3]);

impl M3 {
    pub const ONE: M3 = M3([v3(1.0, 0.0, 0.0), v3(0.0, 1.0, 0.0), v3(0.0, 0.0, 1.0)]);

    pub fn apply(&self, v: V3) -> V3 {
        self.0[0] * v.x + self.0[1] * v.y + self.0[2] * v.z
    }
    /// The other way about, for a turn.
    pub fn undo(&self, v: V3) -> V3 {
        v3(self.0[0].dot(v), self.0[1].dot(v), self.0[2].dot(v))
    }
    pub fn then_first(&self, o: &M3) -> M3 {
        M3(o.0.map(|c| self.apply(c)))
    }
    pub fn transposed(&self) -> M3 {
        let [a, b, c] = self.0;
        M3([v3(a.x, b.x, c.x), v3(a.y, b.y, c.y), v3(a.z, b.z, c.z)])
    }
    pub fn inverse(&self) -> Option<M3> {
        let [a, b, c] = self.0;
        let (r0, r1, r2) = (b.cross(c), c.cross(a), a.cross(b));
        let k = 1.0 / a.dot(r0);
        k.is_finite().then(|| M3([r0 * k, r1 * k, r2 * k]).transposed())
    }
    /// Turned a little further, by `by` (an axis as long as the angle).
    pub fn turned(&self, by: V3) -> M3 {
        let [a, b, _] = self.0.map(|c| c + by.cross(c));
        // Straightened out, or it would slowly shear.
        let a = a.unit();
        let b = (b - a * a.dot(b)).unit();
        M3([a, b, a.cross(b)])
    }
}

/// xorshift64*
#[derive(Clone)]
pub struct Rng(pub u64);

impl Rng {
    pub fn new(seed: u64) -> Rng {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1);
        r.next();
        r.next();
        r
    }
    pub fn next(&mut self) -> u32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        (self.0.wrapping_mul(0x2545_F491_4F6C_DD1D) >> 32) as u32
    }
    /// 0 to 1.
    pub fn f(&mut self) -> f32 {
        (self.next() >> 8) as f32 / (1u32 << 24) as f32
    }
    pub fn between(&mut self, lo: f32, hi: f32) -> f32 {
        lo + (hi - lo) * self.f()
    }
    /// `lo..hi`
    pub fn int(&mut self, lo: i32, hi: i32) -> i32 {
        if hi <= lo { lo } else { lo + (self.next() % (hi - lo) as u32) as i32 }
    }
    pub fn chance(&mut self, p: f32) -> bool {
        self.f() < p
    }
    pub fn pick<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.int(0, of.len() as i32) as usize]
    }
    /// Somewhere within a ball of radius 1.
    pub fn ball(&mut self) -> V3 {
        loop {
            let v = v3(self.between(-1.0, 1.0), self.between(-1.0, 1.0), self.between(-1.0, 1.0));
            if v.len2() <= 1.0 {
                return v;
            }
        }
    }
}

/// A number that looks random but is always the same for the same place.
pub fn hash(x: i32, y: i32, z: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x8DA6_B343) ^ (y as u32).wrapping_mul(0xD816_3841) ^ (z as u32).wrapping_mul(0xCB1A_B31F);
    h ^= h >> 13;
    h = h.wrapping_mul(0x5BD1_E995);
    h ^ h >> 15
}

/// The shortest way round from one angle to another.
pub fn turn_to(from: f32, to: f32) -> f32 {
    use std::f32::consts::{PI, TAU};
    let d = (to - from) % TAU;
    if d > PI { d - TAU } else if d < -PI { d + TAU } else { d }
}
