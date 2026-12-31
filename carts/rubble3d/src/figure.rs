//! Who is about, in cells: each is a handful of parts with a joint each, made of
//! cells as large as those of the walls. When somebody dies the parts come off
//! and are bodies like any other.

use crate::arms::Class;
use crate::foes::Kind;
use crate::maths::*;
use crate::stuff::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Role {
    Trunk,
    Head,
    ArmL,
    ArmR,
    LegL,
    LegR,
    /// In the right hand.
    Held,
    /// On the left arm.
    Shield,
    WingL,
    WingR,
    /// Hangs from the shoulders.
    Cape,
}

pub struct Part {
    pub role: Role,
    pub size: [usize; 3],
    /// 0 for nothing, or a colour with a bit above it.
    pub vox: Vec<u32>,
    /// Where it turns, in its own cells, and where that is on the figure.
    pub pivot: V3,
    pub joint: V3,
    pub scale: f32,
}

pub struct Figure {
    pub parts: Vec<Part>,
    /// What is left of it.
    pub mat: Mat,
}

/// How a figure stands.
#[derive(Clone, Copy, Debug)]
pub struct Pose {
    pub at: V3,
    pub yaw: f32,
    /// How far through a stride, and how long strides are.
    pub walk: f32,
    pub pace: f32,
    pub lean: f32,
    /// How far each arm is raised to the front, and how far the right one is
    /// swung to the left.
    pub right: f32,
    pub left: f32,
    pub across: f32,
    /// How far what it holds is turned up from the arm.
    pub wrist: f32,
    pub look: f32,
    /// Taller than usual, and thinner by as much.
    pub stretch: f32,
    pub roll: f32,
    /// Wings.
    pub flap: f32,
    /// How many times as large as its kind.
    pub size: f32,
}

impl Pose {
    pub fn at(p: V3, yaw: f32) -> Pose {
        Pose { at: p, yaw, walk: 0.0, pace: 0.0, lean: 0.0, right: 0.15, left: 0.0, across: 0.0, wrist: 1.2, look: 0.0, stretch: 1.0, roll: 0.0, flap: 0.0, size: 1.0 }
    }
}

fn turn_x(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    M3([v3(1.0, 0.0, 0.0), v3(0.0, c, s), v3(0.0, -s, c)])
}
fn turn_y(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    M3([v3(c, 0.0, s), v3(0.0, 1.0, 0.0), v3(-s, 0.0, c)])
}
fn turn_z(a: f32) -> M3 {
    let (s, c) = a.sin_cos();
    M3([v3(c, s, 0.0), v3(-s, c, 0.0), v3(0.0, 0.0, 1.0)])
}

/// Where a part is: its axes, as long as its cells are wide, and its corner.
pub type Stand = (M3, V3);

impl Figure {
    pub fn stand(&self, q: &Pose) -> Vec<Stand> {
        let body = turn_y(q.yaw).then_first(&turn_x(-q.lean)).then_first(&turn_z(q.roll));
        let wide = 1.0 / q.stretch.max(0.3).sqrt();
        let size = v3(wide, q.stretch, wide);
        let swing = (q.walk).sin() * q.pace;
        let mut hand = (body, q.at);
        let mut arm = (body, q.at);
        self.parts.iter().map(|p| {
            let own = match p.role {
                Role::Trunk => M3::ONE,
                Role::Head => turn_x(q.look),
                Role::LegL => turn_x(swing * 0.9),
                Role::LegR => turn_x(-swing * 0.9),
                Role::ArmL => turn_x(q.left - swing * 0.7 * (1.0 - q.left.min(1.0))),
                Role::ArmR => turn_y(-q.across).then_first(&turn_x(q.right + swing * 0.5 * (1.0 - q.right.min(1.0)).max(0.0))),
                Role::WingL => turn_z(-q.flap),
                Role::WingR => turn_z(q.flap),
                Role::Cape => turn_x(-0.12 - q.pace * 0.5 - (q.walk * 0.7).sin().abs() * 0.12 * q.pace),
                Role::Held => turn_x(-q.wrist),
                Role::Shield => turn_x(-q.left),
            };
            let (turn, at) = match p.role {
                Role::Held => (hand.0.then_first(&own), hand.1 + hand.0.apply(p.joint)),
                Role::Shield => (arm.0.then_first(&own), arm.1 + arm.0.apply(p.joint)),
                _ => {
                    let j = v3(p.joint.x * size.x, p.joint.y * size.y, p.joint.z * size.z);
                    (body.then_first(&own), q.at + body.apply(j))
                }
            };
            if p.role == Role::ArmR { hand = (turn, at) }
            if p.role == Role::ArmL { arm = (turn, at) }
            let m = M3([turn.0[0] * (p.scale * size.x), turn.0[1] * (p.scale * size.y), turn.0[2] * (p.scale * size.z)]);
            let at = at - m.apply(p.pivot);
            if q.size == 1.0 {
                return (m, at);
            }
            (M3(m.0.map(|a| a * q.size)), q.at + (at - q.at) * q.size)
        }).collect()
    }
}

pub(crate) struct Make {
    size: [usize; 3],
    vox: Vec<u32>,
}

impl Make {
    pub(crate) fn new(x: usize, y: usize, z: usize) -> Make {
        Make { size: [x, y, z], vox: vec![0; x * y * z] }
    }
    pub(crate) fn size(&self) -> [usize; 3] {
        self.size
    }
    /// The other way round from left to right.
    pub(crate) fn turned(mut self) -> Make {
        self.vox.chunks_mut(self.size[0]).for_each(|r| r.reverse());
        self
    }
    pub(crate) fn put(&mut self, x: i32, y: i32, z: i32, c: u32) {
        let [a, b, d] = self.size;
        if x >= 0 && y >= 0 && z >= 0 && (x as usize) < a && (y as usize) < b && (z as usize) < d {
            self.vox[(y as usize * d + z as usize) * a + x as usize] = c;
        }
    }
    /// A box from one corner up to, but not with, the other, a little uneven.
    pub(crate) fn b(mut self, lo: [i32; 3], hi: [i32; 3], c: u32) -> Make {
        for y in lo[1]..hi[1] {
            for z in lo[2]..hi[2] {
                for x in lo[0]..hi[0] {
                    let h = hash(x + 5, y * 3 + c as i32 % 97, z) & 7;
                    let c = if h == 0 { dim(c, 0.86) } else if h == 1 { dim(c, 1.1) } else { c };
                    self.put(x, y, z, c | 1 << 24);
                }
            }
        }
        self
    }
    pub(crate) fn dot(mut self, x: i32, y: i32, z: i32, c: u32) -> Make {
        self.put(x, y, z, c | 1 << 24);
        self
    }
    pub(crate) fn gone(mut self, lo: [i32; 3], hi: [i32; 3]) -> Make {
        for y in lo[1]..hi[1] {
            for z in lo[2]..hi[2] {
                for x in lo[0]..hi[0] {
                    self.put(x, y, z, 0);
                }
            }
        }
        self
    }
    pub(crate) fn part(self, role: Role, pivot: [f32; 3], joint: [f32; 3]) -> Part {
        Part { role, size: self.size, vox: self.vox, pivot: v3(pivot[0], pivot[1], pivot[2]), joint: v3(joint[0], joint[1], joint[2]), scale: 1.0 }
    }
    pub(crate) fn small(self, k: f32, role: Role, pivot: [f32; 3], joint: [f32; 3]) -> Part {
        Part { scale: k, ..self.part(role, pivot, joint) }
    }
}

pub fn dim(c: u32, k: f32) -> u32 {
    let f = |s: u32| (((c >> s & 255) as f32 * k).min(255.0) as u32) << s;
    f(16) | f(8) | f(0)
}

/// The sizes of somebody with two arms and two legs.
pub(crate) struct Build {
    pub(crate) leg: [i32; 3],
    pub(crate) trunk: [i32; 3],
    pub(crate) arm: [i32; 3],
    #[allow(dead_code)]
    pub(crate) head: [i32; 3],
}

pub(crate) const FOLK: Build = Build { leg: [2, 5, 2], trunk: [6, 5, 3], arm: [2, 5, 2], head: [5, 4, 5] };

/// Puts a head, a trunk and limbs together. The front is towards `-z`.
pub(crate) fn folk(b: &Build, leg: u32, boot: u32, trunk: Make, arm: u32, hand: u32, head: Make) -> Vec<Part> {
    let f = |v: i32| v as f32;
    let u = |v: [i32; 3]| Make::new(v[0] as usize, v[1] as usize, v[2] as usize);
    let hip = f(b.leg[1]);
    let neck = hip + f(b.trunk[1]);
    let limb = |s: [i32; 3], c: u32, end: u32| {
        let last = (s[1] / 4).max(1);
        u(s).b([0, 0, 0], s, c).b([0, 0, 0], [s[0], last, s[2]], end)
    };
    let apart = f(b.trunk[0]) * 0.5 - f(b.leg[0]) * 0.5 - 0.3;
    let out = f(b.trunk[0]) * 0.5 + f(b.arm[0]) * 0.5;
    let top = |s: [i32; 3]| [f(s[0]) * 0.5, f(s[1]) - 0.5, f(s[2]) * 0.5];
    let hs = head.size.map(|v| v as f32);
    let ts = trunk.size.map(|v| v as f32);
    vec![
        trunk.part(Role::Trunk, [ts[0] * 0.5, 0.0, ts[2] * 0.5], [0.0, hip, 0.0]),
        head.part(Role::Head, [hs[0] * 0.5, 0.0, hs[2] * 0.5], [0.0, neck, 0.0]),
        limb(b.leg, leg, boot).part(Role::LegL, top(b.leg), [-apart, hip - 0.5, 0.0]),
        limb(b.leg, leg, boot).part(Role::LegR, top(b.leg), [apart, hip - 0.5, 0.0]),
        limb(b.arm, arm, hand).part(Role::ArmL, top(b.arm), [-out, neck - 0.6, 0.0]),
        limb(b.arm, arm, hand).part(Role::ArmR, top(b.arm), [out, neck - 0.6, 0.0]),
    ]
}

/// Where the hand is, at the end of an arm.
pub(crate) fn grip(b: &Build) -> [f32; 3] {
    [0.0, 1.3 - b.arm[1] as f32, 0.0]
}

pub(crate) const SKIN: u32 = 0xF0B890;
pub(crate) const STEEL: u32 = 0xC9D2DE;
pub(crate) const DARK: u32 = 0x7F8A9C;
pub(crate) const LEATHER: u32 = 0x5A3A28;
pub(crate) const BRASS: u32 = 0xFFD35A;
pub(crate) const INK: u32 = 0x1A1622;
pub(crate) const RED: u32 = 0xC23A3A;
pub(crate) const BONES: u32 = 0xE8E0C8;
pub(crate) const OLD: u32 = 0xA79F88;
pub(crate) const HAFT: u32 = 0x8C6A4A;

fn face(m: Make, y: i32, skin: u32) -> Make {
    m.b([0, y, 0], [5, y + 3, 1], skin).dot(1, y + 1, 0, INK).dot(3, y + 1, 0, INK)
}

pub fn cloth(c: Class) -> (u32, u32) {
    match c {
        Class::Sword => (0x3F74D6, 0x27458C),
        Class::Dagger => (0x3E9A62, 0x1F4A3A),
        Class::Hammer => (0xC24A3A, 0x7A2A2A),
        Class::Bow => (0x7A8A3E, 0x4A5428),
        Class::Staff => (0x8A54D0, 0x4E2E84),
        Class::Pick => (0x3E8A9A, 0x24505E),
        Class::Spear => (0xD89A30, 0x8A4A20),
        Class::Flail => (0x6A6078, 0x3A3048),
        Class::Mason => (0xB8A890, 0x6A5A4A),
    }
}

pub fn hero(c: Class) -> Figure {
    let (hue, deep) = cloth(c);
    let head = |y: usize| face(Make::new(5, y, 5).b([0, 0, 1], [5, 4, 5], SKIN), 0, SKIN);
    let head = match c {
        Class::Sword => head(7).b([0, 3, 0], [5, 5, 5], STEEL).b([0, 0, 1], [5, 3, 5], STEEL).b([2, 5, 1], [3, 7, 5], RED).b([2, 3, 4], [3, 6, 5], RED),
        Class::Dagger => head(5).b([0, 3, 0], [5, 5, 5], deep).b([0, 0, 1], [5, 3, 5], deep).b([0, 0, 0], [5, 1, 1], hue),
        Class::Hammer => head(6).b([0, 3, 0], [5, 5, 5], DARK).b([0, 0, 0], [5, 1, 1], 0xE08A2C).b([0, 4, 2], [1, 6, 3], BONES).b([4, 4, 2], [5, 6, 3], BONES),
        Class::Bow => head(7).b([0, 3, 0], [5, 5, 5], hue).b([0, 0, 1], [5, 3, 5], hue).b([4, 4, 3], [5, 7, 4], RED),
        Class::Staff => head(10).b([0, 3, 0], [5, 4, 5], deep).b([1, 4, 1], [4, 7, 4], hue).b([1, 4, 1], [4, 5, 4], BRASS).b([2, 7, 2], [3, 9, 4], hue).b([2, 9, 3], [3, 10, 5], hue),
        // A crest from front to back.
        Class::Spear => head(8).b([0, 3, 0], [5, 5, 5], BRASS).b([0, 0, 1], [5, 3, 5], BRASS).b([2, 5, 0], [3, 7, 5], 0x2E8C8C).b([2, 7, 1], [3, 8, 4], 0x2E8C8C),
        Class::Flail => head(6).b([0, 3, 0], [5, 5, 5], deep).b([0, 0, 1], [5, 3, 5], deep).b([1, 5, 1], [4, 6, 4], hue).b([0, 0, 0], [5, 1, 1], HAFT),
        Class::Mason => head(6).b([0, 3, 0], [5, 5, 5], 0xE8E0D0).b([0, 5, 1], [5, 6, 4], 0xC8BCA8).b([1, 0, 0], [4, 1, 1], 0x6A4A30),
        Class::Pick => head(6).b([0, 3, 0], [5, 5, 5], 0xE08A2C).b([2, 3, 0], [3, 5, 1], 0xFFFFE0).b([1, 0, 0], [4, 1, 1], HAFT),
    };
    let trunk = Make::new(6, 5, 3).b([0, 0, 0], [6, 5, 3], hue).b([0, 0, 0], [6, 1, 3], LEATHER).dot(2, 0, 0, BRASS).dot(3, 0, 0, BRASS).b([0, 4, 0], [6, 5, 3], deep);
    let mut parts = folk(&FOLK, deep, LEATHER, trunk, hue, SKIN, head);
    parts.push(weapon(c));
    if matches!(c, Class::Sword | Class::Dagger | Class::Staff | Class::Flail) {
        parts.push(Make::new(6, 8, 1).b([0, 0, 0], [6, 8, 1], if c == Class::Sword { RED } else { deep }).part(Role::Cape, [3.0, 8.0, 0.0], [0.0, 9.8, 1.6]));
    }
    Figure { parts, mat: FLESH }
}

/// Weapons point up from the hand. They are finer than what they strike.
fn weapon(c: Class) -> Part {
    let (m, k, y) = match c {
        Class::Sword => (Make::new(5, 23, 1).b([1, 5, 0], [4, 22, 1], STEEL).b([2, 5, 0], [3, 23, 1], 0xFFFFFF).b([0, 4, 0], [5, 5, 1], BRASS).b([2, 0, 0], [3, 4, 1], LEATHER), 0.72, 2.0),
        Class::Dagger => (Make::new(3, 12, 1).b([0, 4, 0], [3, 11, 1], STEEL).b([1, 4, 0], [2, 12, 1], 0xFFFFFF).b([0, 3, 0], [3, 4, 1], BRASS).b([1, 0, 0], [2, 3, 1], LEATHER), 0.7, 1.5),
        Class::Hammer => (Make::new(5, 24, 11).b([2, 0, 5], [3, 24, 6], HAFT).b([0, 17, 0], [5, 23, 11], DARK).b([0, 17, 1], [5, 23, 3], STEEL).b([0, 17, 8], [5, 23, 10], STEEL).b([1, 23, 4], [4, 24, 7], BRASS), 0.72, 4.0),
        Class::Bow => (
            Make::new(1, 23, 5).b([0, 9, 0], [1, 14, 1], LEATHER).b([0, 5, 1], [1, 9, 2], HAFT).b([0, 14, 1], [1, 18, 2], HAFT).b([0, 2, 2], [1, 5, 3], HAFT).b([0, 18, 2], [1, 21, 3], HAFT).b([0, 0, 3], [1, 2, 4], HAFT).b([0, 21, 3], [1, 23, 4], HAFT).b([0, 0, 4], [1, 23, 5], BONES),
            0.7,
            11.5,
        ),
        Class::Staff => (Make::new(5, 27, 5).b([2, 0, 2], [3, 21, 3], HAFT).b([1, 21, 1], [4, 26, 4], 0xFF9A50).b([0, 20, 2], [1, 25, 3], BRASS).b([4, 20, 2], [5, 25, 3], BRASS).b([2, 26, 2], [3, 27, 3], 0xFFF0A0), 0.7, 9.0),
        Class::Spear => (Make::new(3, 48, 1).b([1, 0, 0], [2, 40, 1], HAFT).b([0, 39, 0], [3, 45, 1], STEEL).b([1, 40, 0], [2, 48, 1], 0xFFFFFF).b([0, 38, 0], [3, 39, 1], BRASS).b([1, 36, 0], [2, 38, 1], RED), 0.72, 15.0),
        Class::Flail => (Make::new(2, 15, 2).b([0, 0, 0], [2, 14, 2], HAFT).b([0, 12, 0], [2, 15, 2], DARK).b([0, 0, 0], [2, 2, 2], BRASS), 0.72, 3.0),
        Class::Mason => (Make::new(5, 13, 1).b([2, 0, 0], [3, 6, 1], HAFT).b([0, 5, 0], [5, 9, 1], STEEL).b([1, 9, 0], [4, 11, 1], STEEL).b([2, 11, 0], [3, 13, 1], 0xFFFFFF), 0.72, 2.0),
        Class::Pick => (Make::new(1, 21, 17).b([0, 0, 8], [1, 20, 9], HAFT).b([0, 18, 4], [1, 21, 13], STEEL).b([0, 17, 2], [1, 19, 5], STEEL).b([0, 17, 12], [1, 19, 15], STEEL).b([0, 15, 0], [1, 18, 2], DARK).b([0, 15, 15], [1, 18, 17], DARK), 0.72, 3.0),
    };
    let s = m.size.map(|v| v as f32);
    let z = if c == Class::Bow { 0.5 } else { s[2] * 0.5 };
    m.small(k, Role::Held, [s[0] * 0.5, y, z], grip(&FOLK))
}

pub(crate) fn skull(h: usize) -> Make {
    Make::new(5, h, 5).b([0, 1, 0], [5, 5, 5], BONES).b([1, 0, 0], [4, 1, 4], OLD).b([1, 2, 0], [2, 4, 1], INK).b([3, 2, 0], [4, 4, 1], INK).dot(2, 1, 0, INK)
}
pub(crate) fn ribs() -> Make {
    Make::new(6, 5, 3).b([0, 0, 0], [6, 5, 3], BONES).gone([0, 1, 0], [6, 2, 1]).gone([0, 3, 0], [6, 4, 1]).gone([0, 1, 2], [2, 2, 3]).gone([4, 1, 2], [6, 2, 3]).b([2, 0, 1], [4, 5, 2], OLD)
}

pub fn foe(k: Kind) -> Figure {
    let bone = Build { leg: [1, 5, 1], trunk: [6, 5, 3], arm: [1, 5, 1], head: [5, 5, 5] };
    let fig = |parts: Vec<Part>, mat: Mat| Figure { parts, mat };
    match k {
        Kind::Slime => {
            let mut m = Make::new(12, 9, 12);
            for y in 0..9 {
                for z in 0..12 {
                    for x in 0..12 {
                        let (dx, dy, dz) = (x as f32 - 5.5, y as f32 * 0.62, z as f32 - 5.5);
                        let d = (dx * dx + dy * dy * 1.4 + dz * dz).sqrt();
                        if d < 6.0 {
                            m.put(x, y, z, if y > 5 { 0xA8F080 } else if d > 5.0 { 0x7ED957 } else { 0x3C8A3C } | 1 << 24);
                        }
                    }
                }
            }
            let m = m.b([3, 4, 0], [5, 6, 2], INK).b([7, 4, 0], [9, 6, 2], INK).b([4, 2, 0], [8, 3, 1], 0x3C8A3C);
            fig(vec![m.part(Role::Trunk, [6.0, 0.0, 6.0], [0.0, 0.0, 0.0])], SLIME)
        }
        Kind::Bat => {
            let body = Make::new(4, 5, 5).b([0, 0, 0], [4, 4, 5], 0x5B3F7A).dot(0, 4, 1, 0x5B3F7A).dot(3, 4, 1, 0x5B3F7A).dot(0, 2, 0, 0xFF6050).dot(3, 2, 0, 0xFF6050).dot(1, 0, 0, BONES).dot(2, 0, 0, BONES);
            let wing = || Make::new(8, 1, 6).b([0, 0, 0], [8, 1, 4], 0x4A3364).b([0, 0, 4], [2, 1, 5], 0x36254C).b([3, 0, 4], [5, 1, 6], 0x36254C).b([6, 0, 4], [8, 1, 5], 0x36254C);
            fig(vec![
                body.part(Role::Trunk, [2.0, 0.0, 2.5], [0.0, 1.0, 0.0]),
                wing().part(Role::WingL, [8.0, 0.5, 3.0], [-1.8, 3.5, 0.0]),
                wing().part(Role::WingR, [0.0, 0.5, 3.0], [1.8, 3.5, 0.0]),
            ], FLESH)
        }
        Kind::Skeleton => {
            let mut p = folk(&bone, BONES, OLD, ribs(), BONES, OLD, skull(5));
            p.push(Make::new(3, 18, 1).b([0, 4, 0], [3, 17, 1], 0x8A7A68).b([1, 4, 0], [2, 18, 1], 0xB0A090).b([0, 3, 0], [3, 4, 1], LEATHER).b([1, 0, 0], [2, 3, 1], LEATHER).small(0.75, Role::Held, [1.5, 1.5, 0.5], grip(&bone)));
            fig(p, BONE)
        }
        Kind::Archer => {
            let head = skull(6).b([0, 4, 0], [5, 6, 5], 0x3C6A3C).b([0, 1, 3], [5, 5, 5], 0x3C6A3C);
            let mut p = folk(&bone, BONES, OLD, ribs().b([0, 0, 1], [6, 5, 3], 0x3C6A3C), BONES, OLD, head);
            p.push(weapon_bow().small(0.7, Role::Held, [0.5, 11.5, 0.5], grip(&bone)));
            fig(p, BONE)
        }
        Kind::Guard => {
            let b = Build { leg: [3, 5, 3], trunk: [7, 6, 4], arm: [2, 6, 3], head: [5, 5, 5] };
            let head = Make::new(5, 7, 5).b([0, 0, 0], [5, 6, 5], DARK).b([0, 3, 0], [5, 4, 1], INK).b([2, 1, 0], [3, 5, 1], STEEL).b([2, 6, 1], [3, 7, 5], RED);
            let trunk = Make::new(7, 6, 4).b([0, 0, 0], [7, 6, 4], DARK).b([1, 1, 0], [6, 6, 1], STEEL).b([0, 0, 0], [7, 1, 4], LEATHER);
            let mut p = folk(&b, DARK, INK, trunk, STEEL, DARK, head);
            p.push(Make::new(1, 30, 3).b([0, 0, 1], [1, 25, 2], HAFT).b([0, 24, 0], [1, 28, 3], STEEL).b([0, 28, 1], [1, 30, 2], STEEL).small(0.75, Role::Held, [0.5, 9.0, 1.5], grip(&b)));
            p.push(Make::new(9, 13, 2).b([0, 1, 0], [9, 13, 1], DARK).b([1, 0, 0], [8, 12, 1], STEEL).b([4, 1, 0], [5, 12, 1], RED).b([1, 6, 0], [8, 7, 1], RED).b([3, 5, 1], [6, 8, 2], LEATHER).part(Role::Shield, [5.0, 7.0, 2.0], [1.0, -4.0, -2.5]));
            fig(p, FLESH)
        }
        Kind::Imp => {
            let head = Make::new(7, 7, 5).b([1, 0, 0], [6, 4, 5], RED).b([0, 3, 1], [1, 7, 2], BRASS).b([6, 3, 1], [7, 7, 2], BRASS).dot(2, 2, 0, BRASS).dot(4, 2, 0, BRASS).b([2, 0, 0], [5, 1, 1], INK);
            let trunk = Make::new(5, 4, 3).b([0, 0, 0], [5, 4, 3], RED).b([1, 0, 0], [4, 3, 1], 0xE08A2C);
            let b = Build { leg: [2, 4, 2], trunk: [5, 4, 3], arm: [1, 5, 1], head: [7, 4, 5] };
            let mut p = folk(&b, 0x7A1E2A, INK, trunk, RED, 0x7A1E2A, head);
            p.push(Make::new(1, 7, 1).b([0, 0, 0], [1, 7, 1], 0x7A1E2A).dot(0, 0, 0, BRASS).part(Role::Cape, [0.5, 7.0, 0.0], [0.0, 5.0, 1.6]));
            fig(p, FLESH)
        }
        Kind::Bomber => {
            let head = Make::new(5, 6, 5).b([0, 0, 0], [5, 5, 5], 0x8A9A5A).b([0, 2, 0], [5, 4, 1], LEATHER).dot(1, 3, 0, 0xFFF0A0).dot(3, 3, 0, 0xFFF0A0).b([0, 4, 0], [5, 6, 5], LEATHER).b([1, 0, 0], [4, 1, 1], BONES);
            let trunk = Make::new(6, 7, 8).b([0, 0, 0], [6, 5, 3], 0x6A5A3A).b([1, 0, 3], [5, 7, 7], 0xC03A28).b([1, 1, 3], [5, 2, 7], INK).b([1, 5, 3], [5, 6, 7], INK).b([3, 6, 5], [4, 7, 6], BRASS);
            let mut p = folk(&FOLK, 0x6A5A3A, INK, trunk, 0x8A9A5A, 0x8A9A5A, head);
            p[0].pivot.z = 1.5;
            fig(p, FLESH)
        }
        Kind::Brute => {
            let b = Build { leg: [4, 6, 4], trunk: [12, 9, 7], arm: [4, 11, 4], head: [6, 5, 6] };
            let head = Make::new(6, 6, 6).b([0, 0, 0], [6, 5, 6], 0xB07A5A).b([0, 4, 0], [6, 6, 6], LEATHER).dot(1, 3, 0, INK).dot(4, 3, 0, INK).b([1, 1, 0], [5, 2, 1], INK).dot(1, 2, 0, BONES).dot(4, 2, 0, BONES);
            let trunk = Make::new(12, 9, 7).b([0, 0, 0], [12, 9, 7], 0xB07A5A).b([0, 0, 0], [12, 3, 7], LEATHER).b([2, 3, 0], [4, 9, 7], LEATHER);
            fig(folk(&b, LEATHER, INK, trunk, 0xB07A5A, 0x8A5A40, head), FLESH)
        }
        Kind::Golem => {
            let b = Build { leg: [5, 7, 5], trunk: [13, 11, 8], arm: [5, 14, 5], head: [6, 5, 6] };
            let c = 0x8E8A94;
            let head = Make::new(6, 5, 6).b([0, 0, 0], [6, 5, 6], c).b([1, 2, 0], [5, 3, 1], 0xFF9040);
            let trunk = Make::new(13, 11, 8).b([0, 0, 0], [13, 11, 8], c).b([0, 5, 0], [13, 6, 8], 0x5E5A66).b([5, 3, 0], [8, 8, 1], 0xFF9040).b([0, 9, 0], [13, 11, 8], 0x6E9A5A);
            fig(folk(&b, 0x7A7680, 0x5E5A66, trunk, c, 0x5E5A66, head), BOULDER)
        }
        Kind::Warden => {
            let b = Build { leg: [5, 10, 5], trunk: [13, 11, 8], arm: [4, 12, 5], head: [7, 7, 7] };
            let head = Make::new(9, 10, 7).b([1, 0, 0], [8, 7, 7], DARK).b([1, 3, 0], [8, 5, 1], INK).b([2, 4, 0], [3, 5, 1], 0xFFB040).b([6, 4, 0], [7, 5, 1], 0xFFB040).b([0, 5, 3], [1, 10, 4], BONES).b([8, 5, 3], [9, 10, 4], BONES);
            let trunk = Make::new(13, 11, 8).b([0, 0, 0], [13, 11, 8], 0x4E5666).b([2, 2, 0], [11, 10, 1], DARK).b([6, 0, 0], [7, 11, 1], BRASS).b([0, 0, 0], [13, 2, 8], LEATHER).b([0, 9, 0], [13, 11, 8], STEEL);
            let mut p = folk(&b, 0x4E5666, INK, trunk, DARK, INK, head);
            p.push(Make::new(3, 40, 12).b([1, 0, 5], [2, 39, 6], HAFT).b([1, 26, 0], [2, 37, 5], STEEL).b([1, 28, 0], [2, 35, 1], 0xFFFFFF).b([1, 29, 6], [2, 32, 11], DARK).b([1, 36, 5], [2, 40, 6], STEEL).part(Role::Held, [1.5, 12.0, 5.5], grip(&b)));
            p.push(Make::new(12, 18, 1).b([0, 0, 0], [12, 18, 1], 0x7A1E2A).part(Role::Cape, [6.0, 18.0, 0.0], [0.0, 20.5, 4.0]));
            fig(p, IRON)
        }
        Kind::Smelter => {
            let b = Build { leg: [6, 10, 6], trunk: [17, 14, 11], arm: [6, 16, 6], head: [8, 7, 8] };
            let head = Make::new(8, 9, 8).b([0, 0, 0], [8, 7, 8], 0x4A4048).b([1, 3, 0], [7, 5, 1], 0xFFB030).b([1, 1, 0], [7, 2, 1], 0xFF6018).b([3, 7, 3], [5, 9, 5], 0x2A2428);
            let trunk = Make::new(17, 14, 11).b([0, 0, 0], [17, 14, 11], 0x4A4048).b([4, 3, 0], [13, 10, 1], 0xFF6018).b([5, 4, 0], [12, 9, 1], 0xFFC040).b([6, 3, 0], [7, 10, 1], 0x2A2428).b([10, 3, 0], [11, 10, 1], 0x2A2428).b([2, 12, 8], [5, 14, 11], 0xFF6018).b([12, 12, 8], [15, 14, 11], 0xFF6018);
            fig(folk(&b, 0x3A3238, 0x2A2428, trunk, 0x5A4E54, 0xFF6018, head), IRON)
        }
        Kind::King => {
            let b = Build { leg: [3, 9, 3], trunk: [10, 10, 5], arm: [2, 11, 2], head: [7, 7, 7] };
            let head = Make::new(7, 11, 7).b([0, 1, 0], [7, 7, 7], BONES).b([1, 0, 0], [6, 1, 5], OLD).b([1, 3, 0], [3, 5, 1], INK).b([4, 3, 0], [6, 5, 1], INK).dot(2, 4, 0, 0xB050FF).dot(5, 4, 0, 0xB050FF).b([0, 7, 0], [7, 9, 7], BRASS).gone([1, 7, 1], [6, 9, 6])
                .b([0, 9, 0], [1, 11, 1], BRASS).b([6, 9, 0], [7, 11, 1], BRASS).b([0, 9, 6], [1, 11, 7], BRASS).b([6, 9, 6], [7, 11, 7], BRASS).b([3, 9, 0], [4, 11, 1], BRASS);
            let trunk = Make::new(10, 10, 5).b([0, 0, 0], [10, 10, 5], 0x5B3F7A).b([2, 2, 0], [8, 9, 1], BONES).b([2, 4, 0], [8, 5, 1], INK).b([2, 7, 0], [8, 8, 1], INK).b([0, 8, 0], [10, 10, 5], BRASS);
            let mut p = folk(&b, BONES, OLD, trunk, BONES, OLD, head);
            p.push(Make::new(7, 38, 1).b([2, 8, 0], [5, 37, 1], 0x9A70D8).b([3, 8, 0], [4, 38, 1], 0xE8D0FF).b([0, 7, 0], [7, 8, 1], BRASS).b([3, 0, 0], [4, 7, 1], LEATHER).part(Role::Held, [3.5, 4.0, 0.5], grip(&b)));
            p.push(Make::new(12, 19, 1).b([0, 0, 0], [12, 19, 1], 0x4A2A6A).b([0, 0, 0], [12, 2, 1], BRASS).part(Role::Cape, [6.0, 19.0, 0.0], [0.0, 18.6, 2.6]));
            fig(p, BONE)
        }
        k if k.wild() => crate::pelts::beast(k),
        _ => crate::cast::crew(k),
    }
}

pub(crate) fn weapon_bow() -> Make {
    Make::new(1, 23, 5).b([0, 9, 0], [1, 14, 1], LEATHER).b([0, 5, 1], [1, 9, 2], HAFT).b([0, 14, 1], [1, 18, 2], HAFT).b([0, 2, 2], [1, 5, 3], HAFT).b([0, 18, 2], [1, 21, 3], HAFT).b([0, 0, 3], [1, 2, 4], HAFT).b([0, 21, 3], [1, 23, 4], HAFT).b([0, 0, 4], [1, 23, 5], BONES)
}
