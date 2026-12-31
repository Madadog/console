//! What the rest of the foes look like: parts of cells, like all in `figure.rs`.

use crate::figure::*;
use crate::foes::Kind;
use crate::stuff::*;

const FUR: u32 = 0x3A2E38;
const VENOM: u32 = 0xB8D848;
const PALE: u32 = 0xB8D4E8;
const COPPER: u32 = 0xC87840;
const GOLDEN: u32 = 0xE8B84A;
const WRAP: u32 = 0xC8B890;
const FLESHY: u32 = 0xB06A72;

/// A round lump, filled by how far each cell is from the middle.
pub(crate) fn blob(x: usize, y: usize, z: usize, tint: impl Fn(f32, i32, i32, i32) -> u32) -> Make {
    let mut m = Make::new(x, y, z);
    let h = [x as f32 / 2.0, y as f32 / 2.0, z as f32 / 2.0];
    for j in 0..y as i32 {
        for k in 0..z as i32 {
            for i in 0..x as i32 {
                let d = ((i as f32 + 0.5 - h[0]) / h[0]).powi(2) + ((j as f32 + 0.5 - h[1]) / h[1]).powi(2) + ((k as f32 + 0.5 - h[2]) / h[2]).powi(2);
                if d <= 1.04 {
                    m.put(i, j, k, tint(d, i, j, k) | 1 << 24);
                }
            }
        }
    }
    m
}

/// Legs bent like a spider's, a pair of pairs on each side.
fn eight(out: &mut Vec<Part>, long: i32, up: i32, thick: i32, spread: f32, y: f32, c: u32, k: f32) {
    for (role, side) in [(Role::WingL, -1.0f32), (Role::WingR, 1.0)] {
        let n = (spread * 2.0) as usize + thick as usize;
        let mut m = Make::new(long as usize, (y / k) as usize + up as usize + 1, n);
        let base = (y / k) as i32;
        for leg in 0..4 {
            let z = (leg as f32 * (n as f32 - thick as f32) / 3.0) as i32;
            for x in 0..long {
                // Up to the knee, and down to the floor.
                let t = x as f32 / (long - 1) as f32;
                let h = if t < 0.45 { base as f32 + up as f32 * t / 0.45 } else { (base + up) as f32 * (1.0 - (t - 0.45) / 0.55) };
                let x = if side > 0.0 { x } else { long - 1 - x };
                let deep = if t > 0.55 { 2 } else { 1 };
                for q in 0..deep {
                    for w in 0..thick {
                        m.put(x, h as i32 - q, z + w, if t > 0.4 && t < 0.52 { dim(c, 1.5) } else { c } | 1 << 24);
                    }
                }
            }
        }
        let pivot = [if side > 0.0 { 0.0 } else { long as f32 }, base as f32, n as f32 * 0.5];
        out.push(Part { scale: k, ..m.part(role, pivot, [side * 1.6 * k.max(1.0), y, 0.0]) });
    }
}

/// A long coat instead of legs.
pub(crate) fn robed(b: &Build, coat: u32, hem: u32, trunk: Make, arm: u32, hand: u32, head: Make) -> Vec<Part> {
    let mut p = folk(b, coat, hem, trunk, arm, hand, head);
    p.retain(|p| !matches!(p.role, Role::LegL | Role::LegR));
    let (w, h, d) = (b.trunk[0] + 1, b.leg[1] + 1, b.trunk[2] + 2);
    let skirt = Make::new(w as usize, h as usize, d as usize).b([0, 0, 0], [w, h, d], coat).b([0, 0, 0], [w, 1, d], hem).gone([0, 0, 0], [1, 1, 2]).gone([w - 2, 0, d - 1], [w, 1, d]).gone([w / 2, 0, 0], [w / 2 + 1, 2, 1]);
    p.push(skirt.part(Role::Cape, [w as f32 * 0.5, h as f32, d as f32 * 0.5], [0.0, h as f32, 0.0]));
    p
}

/// Four legs under a body.
pub(crate) fn four(out: &mut Vec<Part>, size: [i32; 3], at: (f32, f32), c: u32, end: u32) {
    let f = size.map(|v| v as f32);
    for (z, a, b) in [(-at.1, Role::LegL, Role::LegR), (at.1, Role::LegR, Role::LegL)] {
        for (role, x) in [(a, -at.0), (b, at.0)] {
            let m = Make::new(size[0] as usize, size[1] as usize, size[2] as usize).b([0, 0, 0], size, c).b([0, 0, 0], [size[0], 1, size[2]], end);
            out.push(m.part(role, [f[0] * 0.5, f[1] - 0.5, f[2] * 0.5], [x, f[1] - 0.5, z]));
        }
    }
}

pub fn crew(k: Kind) -> Figure {
    let fig = |parts: Vec<Part>, mat: Mat| Figure { parts, mat };
    let thin = Build { leg: [1, 6, 1], trunk: [6, 5, 3], arm: [1, 5, 1], head: [5, 5, 5] };
    match k {
        Kind::Spider => {
            let body = Make::new(7, 6, 11).b([1, 1, 0], [6, 5, 4], FUR).b([0, 0, 4], [7, 6, 11], dim(FUR, 0.8)).b([2, 5, 6], [5, 6, 9], VENOM).b([3, 4, 5], [4, 6, 10], VENOM)
                .dot(2, 3, 0, 0xFF4040).dot(4, 3, 0, 0xFF4040).dot(1, 4, 0, 0xFF4040).dot(5, 4, 0, 0xFF4040).dot(2, 1, 0, BONES).dot(4, 1, 0, BONES);
            let mut p = vec![body.part(Role::Trunk, [3.5, 0.0, 4.5], [0.0, 2.0, 0.0])];
            eight(&mut p, 7, 4, 1, 4.0, 4.0, FUR, 1.0);
            fig(p, FLESH)
        }
        Kind::Wraith => {
            let c = 0x8FA8C8;
            let head = Make::new(6, 6, 6).b([0, 0, 0], [6, 6, 6], c).gone([1, 1, 0], [5, 4, 1]).b([1, 1, 1], [5, 4, 2], INK).dot(1, 3, 1, 0xC0F0FF).dot(4, 3, 1, 0xC0F0FF).gone([0, 5, 0], [1, 6, 6]).gone([5, 5, 0], [6, 6, 6]);
            let trunk = Make::new(6, 5, 3).b([0, 0, 0], [6, 5, 3], c).b([2, 1, 0], [4, 4, 1], dim(c, 0.6));
            fig(robed(&thin, dim(c, 0.85), dim(c, 0.5), trunk, c, 0xD8ECFF, head), CLOTH)
        }
        Kind::Burrower => {
            let c = 0x7A5A48;
            let body = Make::new(9, 7, 12).b([1, 0, 2], [8, 6, 12], c).b([0, 1, 4], [9, 5, 10], dim(c, 0.85)).b([2, 6, 3], [7, 7, 11], dim(c, 0.7)).b([2, 1, 0], [7, 5, 2], FLESHY).dot(3, 3, 0, INK).dot(5, 3, 0, INK).b([3, 1, 0], [6, 2, 1], BONES);
            let claw = || Make::new(3, 3, 6).b([0, 0, 2], [3, 3, 6], c).b([0, 0, 0], [1, 2, 3], BONES).b([2, 0, 0], [3, 2, 3], BONES);
            fig(vec![
                body.part(Role::Trunk, [4.5, 0.0, 6.0], [0.0, 1.0, 0.0]),
                claw().part(Role::ArmL, [1.5, 1.5, 5.0], [-5.0, 2.5, -3.0]),
                claw().part(Role::ArmR, [1.5, 1.5, 5.0], [5.0, 2.5, -3.0]),
            ], FLESH)
        }
        Kind::Mimic => {
            // A chest like the others, until it opens.
            let w = 0x8A5A34;
            let low = Make::new(11, 5, 8).b([0, 0, 0], [11, 4, 8], w).b([0, 0, 0], [1, 4, 8], BRASS).b([10, 0, 0], [11, 4, 8], BRASS).b([5, 2, 0], [6, 4, 1], BRASS).gone([1, 3, 1], [10, 5, 7]).b([1, 2, 1], [10, 3, 7], RED)
                .b([1, 4, 0], [2, 5, 1], BONES).b([3, 4, 0], [4, 5, 1], BONES).b([7, 4, 0], [8, 5, 1], BONES).b([9, 4, 0], [10, 5, 1], BONES);
            let lid = Make::new(11, 4, 8).b([0, 1, 0], [11, 3, 8], w).b([1, 3, 1], [10, 4, 7], w).b([0, 1, 0], [1, 3, 8], BRASS).b([10, 1, 0], [11, 3, 8], BRASS).b([2, 0, 0], [3, 1, 1], BONES).b([5, 0, 0], [6, 1, 1], BONES).b([8, 0, 0], [9, 1, 1], BONES).dot(3, 2, 0, 0xFFE060).dot(7, 2, 0, 0xFFE060);
            let mut p = vec![low.part(Role::Trunk, [5.5, 0.0, 4.0], [0.0, 2.0, 0.0]), lid.part(Role::Head, [5.5, 0.0, 8.0], [0.0, 6.0, 4.0])];
            four(&mut p, [2, 2, 2], (3.5, 2.5), 0x5A2030, INK);
            fig(p, WOOD)
        }
        Kind::Shaman => {
            let head = Make::new(7, 8, 6).b([1, 0, 0], [6, 5, 5], BONES).b([1, 2, 0], [3, 4, 1], INK).b([4, 2, 0], [6, 4, 1], INK).dot(2, 3, 0, 0x60F090).dot(4, 3, 0, 0x60F090).b([0, 4, 1], [7, 5, 6], 0x4A6A3A).b([1, 5, 2], [2, 8, 3], RED).b([3, 5, 2], [4, 8, 3], VENOM).b([5, 5, 2], [6, 8, 3], RED);
            let trunk = Make::new(6, 5, 3).b([0, 0, 0], [6, 5, 3], 0x4A6A3A).b([1, 3, 0], [5, 4, 1], BONES).dot(2, 2, 0, BONES);
            let mut p = robed(&thin, 0x3A5230, 0x2A3A22, trunk, 0x8A9A5A, 0x8A9A5A, head);
            p.push(Make::new(5, 22, 3).b([2, 0, 1], [3, 18, 2], HAFT).b([1, 17, 0], [4, 21, 3], BONES).dot(1, 19, 0, 0x60F090).dot(3, 19, 0, 0x60F090).b([0, 16, 1], [5, 17, 2], RED).small(0.8, Role::Held, [2.5, 7.0, 1.5], grip(&thin)));
            fig(p, FLESH)
        }
        Kind::Frost => {
            let head = Make::new(5, 9, 5).b([0, 0, 0], [5, 5, 5], PALE).dot(1, 2, 0, 0x2060C0).dot(3, 2, 0, 0x2060C0).b([0, 3, 3], [5, 5, 5], 0xF0F8FF).b([0, 5, 1], [1, 7, 2], 0x80C8FF).b([2, 5, 0], [3, 9, 1], 0x80C8FF).b([4, 5, 1], [5, 7, 2], 0x80C8FF);
            let trunk = Make::new(6, 6, 3).b([0, 0, 0], [6, 6, 3], 0x3A6AA8).b([2, 0, 0], [4, 6, 1], 0xD8F0FF).b([0, 5, 0], [6, 6, 3], 0xF0F8FF);
            let b = Build { trunk: [6, 6, 3], ..thin };
            let mut p = robed(&b, 0x2C5288, 0xD8F0FF, trunk, 0x3A6AA8, PALE, head);
            p.push(Make::new(3, 18, 3).b([1, 0, 1], [2, 14, 2], 0x80C8FF).b([0, 13, 0], [3, 16, 3], 0xD8F4FF).b([1, 16, 1], [2, 18, 2], 0xFFFFFF).small(0.8, Role::Held, [1.5, 5.0, 1.5], grip(&b)));
            fig(p, ICE)
        }
        Kind::Sporeling => {
            let b = Build { leg: [2, 3, 2], trunk: [5, 5, 4], arm: [1, 4, 1], head: [5, 4, 5] };
            let cap = blob(12, 10, 12, |_, x, y, z| if (x * 3 + z * 5) % 11 < 2 && y > 6 { 0xF0E0C0 } else if y > 5 { 0xC05080 } else { 0x8A3A60 }).gone([0, 0, 0], [12, 4, 12]);
            let trunk = Make::new(5, 6, 4).b([0, 0, 0], [5, 6, 4], 0xE0D0B0).dot(1, 4, 0, INK).dot(3, 4, 0, INK).b([1, 2, 0], [4, 3, 1], 0x6A4A4A);
            let mut p = folk(&b, 0xC8B890, 0x8A7A5A, trunk, 0xE0D0B0, 0xC8B890, Make::new(1, 1, 1));
            p.retain(|p| p.role != Role::Head);
            p.push(cap.part(Role::Head, [6.0, 4.0, 6.0], [0.0, 8.5, 0.0]));
            fig(p, FUNGUS)
        }
        Kind::Sentry => {
            let m = Make::new(8, 8, 8).b([0, 3, 0], [8, 7, 8], COPPER).b([1, 1, 1], [7, 3, 7], DARK).b([2, 7, 2], [6, 8, 6], STEEL).b([1, 4, 0], [7, 6, 1], INK).b([3, 4, 0], [5, 6, 1], 0xFF5040).b([0, 4, 3], [8, 5, 5], STEEL);
            let barrel = Make::new(2, 2, 7).b([0, 0, 0], [2, 2, 7], DARK).b([0, 0, 0], [2, 2, 1], STEEL);
            fig(vec![m.part(Role::Trunk, [4.0, 0.0, 4.0], [0.0, 0.0, 0.0]), barrel.part(Role::Head, [1.0, 1.0, 5.0], [0.0, 1.5, -2.0])], IRON)
        }
        Kind::Hound => {
            let c = COPPER;
            let body = Make::new(5, 5, 11).b([0, 0, 0], [5, 5, 11], c).b([0, 1, 3], [5, 4, 8], DARK).b([1, 1, 4], [4, 5, 7], BRASS).b([2, 5, 0], [3, 5, 1], c);
            let key = Make::new(5, 4, 1).b([0, 1, 0], [2, 4, 1], BRASS).b([3, 1, 0], [5, 4, 1], BRASS).b([1, 1, 0], [4, 2, 1], BRASS).b([2, 0, 0], [3, 2, 1], BRASS);
            let head = Make::new(5, 6, 7).b([0, 1, 3], [5, 5, 7], c).b([1, 1, 0], [4, 3, 3], STEEL).b([1, 0, 0], [4, 1, 5], DARK).dot(1, 4, 3, 0xFFE060).dot(3, 4, 3, 0xFFE060).b([0, 5, 5], [1, 6, 6], c).b([4, 5, 5], [5, 6, 6], c).dot(1, 1, 0, BONES).dot(3, 1, 0, BONES);
            let mut p = vec![
                body.part(Role::Trunk, [2.5, 0.0, 5.5], [0.0, 4.0, 0.0]),
                head.part(Role::Head, [2.5, 2.0, 6.0], [0.0, 7.5, -4.8]),
                key.part(Role::Cape, [2.5, 0.0, 0.5], [0.0, 9.0, 1.5]),
            ];
            four(&mut p, [2, 5, 2], (2.0, 4.0), DARK, STEEL);
            fig(p, IRON)
        }
        Kind::Coil => {
            let b = Build { leg: [2, 5, 2], trunk: [7, 6, 5], arm: [2, 5, 2], head: [5, 5, 5] };
            let trunk = Make::new(7, 6, 5).b([0, 0, 0], [7, 6, 5], DARK).b([1, 1, 0], [6, 5, 1], COPPER).b([2, 2, 0], [5, 4, 1], 0x90D0FF);
            let mut head = Make::new(5, 8, 5).b([1, 0, 1], [4, 7, 4], DARK).b([1, 7, 1], [4, 8, 4], 0xD0F0FF);
            for y in [1, 3, 5] {
                head = head.b([0, y, 0], [5, y + 1, 5], COPPER).gone([1, y, 1], [4, y, 4]);
            }
            fig(folk(&b, STEEL, DARK, trunk, COPPER, STEEL, head), IRON)
        }
        Kind::Scarab => {
            let body = Make::new(5, 4, 6).b([0, 0, 1], [5, 3, 6], 0x2A6A8A).b([1, 3, 2], [4, 4, 5], 0x40A0B8).b([2, 1, 1], [3, 4, 6], GOLDEN).b([1, 0, 0], [4, 2, 1], INK).dot(1, 1, 0, 0xFFD060).dot(3, 1, 0, 0xFFD060);
            let mut p = vec![body.part(Role::Trunk, [2.5, 0.0, 3.0], [0.0, 1.0, 0.0])];
            eight(&mut p, 3, 1, 1, 2.0, 2.0, INK, 1.0);
            fig(p, BONE)
        }
        Kind::Husk => {
            let head = Make::new(5, 5, 5).b([0, 0, 0], [5, 5, 5], WRAP).b([0, 3, 0], [5, 4, 1], INK).dot(1, 3, 0, 0xFFC040).b([0, 1, 0], [5, 2, 1], dim(WRAP, 0.7)).b([3, 4, 0], [5, 5, 5], dim(WRAP, 0.8));
            let trunk = Make::new(6, 5, 3).b([0, 0, 0], [6, 5, 3], WRAP).b([0, 1, 0], [6, 2, 3], dim(WRAP, 0.7)).b([0, 3, 0], [6, 4, 3], dim(WRAP, 0.75)).b([2, 4, 0], [4, 5, 1], GOLDEN);
            let b = Build { leg: [2, 5, 2], ..FOLK };
            fig(folk(&b, WRAP, dim(WRAP, 0.6), trunk, WRAP, 0x6A5A48, head), BONE)
        }
        Kind::Dervish => {
            let head = Make::new(5, 6, 5).b([0, 0, 0], [5, 5, 5], 0x9A6A48).b([0, 3, 0], [5, 6, 5], 0xD8B060).b([0, 0, 0], [5, 2, 1], 0xD8B060).dot(1, 2, 0, INK).dot(3, 2, 0, INK);
            let trunk = Make::new(7, 5, 4).b([0, 0, 0], [7, 5, 4], 0xB87838).b([0, 0, 0], [7, 1, 4], RED);
            let b = Build { leg: [2, 6, 2], trunk: [7, 5, 4], arm: [2, 6, 2], head: [5, 5, 5] };
            let mut p = robed(&b, 0xD8B060, 0xB87838, trunk, 0xD8B060, 0x9A6A48, head);
            // The skirt stands out as it turns.
            p.push(Make::new(13, 2, 13).b([1, 0, 1], [12, 1, 12], 0xD8B878).b([3, 1, 3], [10, 2, 10], 0xD8B060).gone([1, 0, 1], [3, 1, 3]).gone([10, 0, 10], [12, 1, 12]).gone([10, 0, 1], [12, 1, 3]).gone([1, 0, 10], [3, 1, 12]).part(Role::Trunk, [6.5, 0.0, 6.5], [0.0, 1.0, 0.0]));
            fig(p, CLOTH)
        }
        Kind::Reaver => {
            let b = Build { leg: [3, 8, 3], trunk: [9, 7, 5], arm: [3, 8, 3], head: [5, 5, 5] };
            let c = 0x6A2030;
            let head = Make::new(9, 7, 5).b([2, 0, 0], [7, 5, 5], c).dot(3, 3, 0, 0xFFE040).dot(5, 3, 0, 0xFFE040).b([3, 1, 0], [6, 2, 1], INK).b([0, 3, 2], [2, 4, 3], BONES).b([7, 3, 2], [9, 4, 3], BONES).b([0, 4, 2], [1, 7, 3], BONES).b([8, 4, 2], [9, 7, 3], BONES);
            let trunk = Make::new(9, 7, 5).b([0, 0, 0], [9, 7, 5], c).b([2, 1, 0], [7, 6, 1], 0x3A1420).b([0, 5, 0], [2, 7, 5], INK).b([7, 5, 0], [9, 7, 5], INK).b([4, 2, 0], [5, 5, 1], 0xFF6030);
            let mut p = folk(&b, 0x3A1420, INK, trunk, c, INK, head);
            let blade = || Make::new(1, 4, 16).b([0, 1, 0], [1, 3, 14], STEEL).b([0, 0, 2], [1, 1, 12], 0xFFFFFF).b([0, 1, 13], [1, 2, 16], LEATHER);
            p.push(blade().part(Role::Held, [0.5, 1.5, 14.0], grip(&b)));
            p.push(blade().part(Role::Shield, [0.5, 1.5, 14.0], grip(&b)));
            fig(p, FLESH)
        }
        Kind::Gazer => {
            let ball = blob(13, 13, 13, |d, x, y, z| if d < 0.75 { FLESHY } else if z < 3 && (3..10).contains(&x) && (3..10).contains(&y) {
                if (5..8).contains(&x) && (5..8).contains(&y) { INK } else if (4..9).contains(&x) && (4..9).contains(&y) { 0xF08030 } else { 0xF8F0E0 }
            } else if (x * 7 + y * 3 + z * 5) % 13 == 0 { 0x8A3A48 } else { 0xA05868 });
            let mut p = vec![ball.part(Role::Trunk, [6.5, 0.0, 6.5], [0.0, 0.0, 0.0])];
            for (x, z) in [(-4.0, 1.0), (0.0, 3.0), (4.0, 1.0)] {
                p.push(Make::new(2, 6, 2).b([0, 0, 0], [2, 5, 2], 0x8A3A48).b([0, 4, 0], [2, 6, 2], 0xF8F0E0).dot(0, 5, 0, INK).part(Role::Head, [1.0, 0.0, 1.0], [x, 11.0, z]));
            }
            for x in [-3.0, 0.0, 3.0] {
                p.push(Make::new(1, 7, 1).b([0, 0, 0], [1, 7, 1], 0x8A3A48).part(Role::Cape, [0.5, 7.0, 0.5], [x, 1.5, 1.0]));
            }
            fig(p, FLESH)
        }
        Kind::Gravecaller => {
            let head = skull(5).b([0, 4, 0], [5, 6, 5], 0x2A2438).b([0, 0, 3], [5, 5, 5], 0x2A2438);
            let trunk = Make::new(7, 6, 4).b([0, 0, 0], [7, 6, 4], 0x2A2438).b([2, 1, 0], [5, 5, 1], BONES).b([2, 2, 0], [5, 3, 1], INK).b([0, 5, 0], [7, 6, 4], 0x60E0A0);
            let b = Build { leg: [1, 6, 1], trunk: [7, 6, 4], arm: [2, 6, 2], head: [5, 5, 5] };
            let mut p = robed(&b, 0x2A2438, 0x1A1624, trunk, 0x2A2438, BONES, head);
            p.push(Make::new(7, 26, 1).b([3, 0, 0], [4, 24, 1], HAFT).b([0, 22, 0], [4, 24, 1], STEEL).b([0, 19, 0], [1, 23, 1], STEEL).dot(3, 24, 0, 0x60F0A0).dot(3, 25, 0, 0x60F0A0).small(0.8, Role::Held, [3.5, 9.0, 0.5], grip(&b)));
            fig(p, BONE)
        }
        Kind::Juggernaut => {
            let b = Build { leg: [6, 7, 6], trunk: [16, 12, 11], arm: [5, 12, 6], head: [6, 5, 6] };
            let head = Make::new(6, 6, 6).b([0, 0, 0], [6, 5, 6], 0x4A4454).b([1, 2, 0], [5, 3, 1], 0xFF4030).b([2, 5, 1], [4, 6, 6], STEEL);
            let trunk = Make::new(16, 12, 11).b([0, 0, 2], [16, 12, 11], FLESHY).b([0, 0, 0], [16, 12, 3], DARK).b([1, 1, 0], [15, 5, 1], STEEL).b([1, 7, 0], [15, 11, 1], STEEL).b([7, 0, 0], [9, 12, 1], BRASS).b([2, 12, 3], [4, 12, 8], BONES);
            let mut p = folk(&b, FLESHY, DARK, trunk, FLESHY, DARK, head);
            for x in [-9.0, 9.0] {
                p.push(Make::new(6, 4, 8).b([0, 0, 0], [6, 4, 8], DARK).b([2, 3, 0], [4, 4, 8], STEEL).part(Role::Trunk, [3.0, 0.0, 4.0], [x, 16.5, 0.0]));
            }
            fig(p, FLESH)
        }
        Kind::Stalker => {
            let c = 0x2C3A40;
            let head = Make::new(5, 6, 6).b([0, 0, 1], [5, 5, 6], c).b([1, 1, 0], [4, 3, 2], dim(c, 0.7)).dot(1, 3, 1, 0x70FFD0).dot(3, 3, 1, 0x70FFD0).b([2, 5, 2], [3, 6, 6], 0x70B0A0);
            let trunk = Make::new(5, 6, 3).b([0, 0, 0], [5, 6, 3], c).b([2, 0, 2], [3, 6, 3], 0x70B0A0);
            let b = Build { leg: [2, 6, 2], trunk: [5, 6, 3], arm: [1, 7, 1], head: [5, 5, 5] };
            let mut p = folk(&b, c, INK, trunk, c, dim(c, 0.7), head);
            p.push(Make::new(1, 12, 2).b([0, 0, 0], [1, 11, 2], 0xA0F0D8).b([0, 11, 0], [1, 12, 1], 0xFFFFFF).small(0.8, Role::Held, [0.5, 1.0, 1.0], grip(&b)));
            p.push(Make::new(1, 1, 9).b([0, 0, 0], [1, 1, 9], c).part(Role::Cape, [0.5, 0.5, 0.0], [0.0, 7.0, 1.5]));
            fig(p, FLESH)
        }
        Kind::Glutton => {
            let body = blob(26, 28, 26, |d, x, y, z| {
                let mouth = z < 7 && (6..20).contains(&x) && (13..20).contains(&y);
                if mouth && d > 0.55 { if (y == 13 || y == 19) && x % 3 != 0 { BONES } else { 0x4A1420 } } else if d < 0.72 { 0x3A7A30 } else if (x * 5 + y * 3 + z * 7) % 17 == 0 { 0xC8F060 } else if y > 21 { 0x90D858 } else { 0x68B048 }
            }).gone([0, 0, 0], [26, 8, 26]);
            let eye = || Make::new(4, 4, 4).b([0, 0, 0], [4, 4, 4], 0xF8F0D0).b([1, 1, 0], [3, 3, 1], INK);
            fig(vec![
                body.part(Role::Trunk, [13.0, 8.0, 13.0], [0.0, 0.0, 0.0]),
                eye().part(Role::Trunk, [2.0, 0.0, 2.0], [-5.0, 17.0, -6.0]),
                eye().part(Role::Trunk, [2.0, 0.0, 2.0], [5.0, 17.0, -6.0]),
            ], SLIME)
        }
        Kind::Queen => {
            let c = 0x4A2038;
            let body = Make::new(14, 9, 12).b([2, 1, 0], [12, 8, 12], c).b([1, 2, 2], [13, 7, 10], dim(c, 1.2)).b([3, 8, 1], [11, 9, 11], dim(c, 0.7)).b([3, 4, 0], [5, 6, 1], 0xFF4040).b([9, 4, 0], [11, 6, 1], 0xFF4040).dot(6, 6, 0, 0xFF8060).dot(8, 6, 0, 0xFF8060).b([4, 0, 0], [6, 2, 2], BONES).b([8, 0, 0], [10, 2, 2], BONES).b([2, 8, 2], [4, 11, 4], GOLDEN);
            let tail = blob(18, 15, 20, |d, x, y, z| if d < 0.6 { 0x7A3050 } else if (x + z) % 7 < 2 && y > 9 { VENOM } else { dim(c, 0.8) });
            let crown = Make::new(8, 4, 3).b([0, 0, 0], [8, 2, 3], GOLDEN).b([0, 2, 0], [1, 4, 1], GOLDEN).b([3, 2, 0], [5, 4, 1], GOLDEN).b([7, 2, 0], [8, 4, 1], GOLDEN);
            let mut p = vec![
                body.part(Role::Trunk, [7.0, 0.0, 6.0], [0.0, 4.0, -5.0]),
                tail.part(Role::Trunk, [9.0, 0.0, 2.0], [0.0, 4.0, 1.0]),
                crown.part(Role::Trunk, [4.0, 0.0, 1.5], [0.0, 13.0, -7.0]),
            ];
            eight(&mut p, 17, 10, 2, 8.0, 8.0, c, 1.0);
            fig(p, FLESH)
        }
        Kind::Worm => {
            let mut m = blob(16, 16, 16, |d, x, y, _| if d < 0.6 { 0x8A3040 } else if (x + y) % 5 == 0 { 0xA08058 } else { 0xC8A070 });
            // The mouth: a hole with teeth all round.
            for y in 0..16 {
                for x in 0..16 {
                    let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
                    let r = (dx * dx + dy * dy).sqrt();
                    for z in 0..6 {
                        if r < 5.6 - z as f32 * 0.6 {
                            m.put(x, y, z, 0);
                        } else if r < 6.6 && z < 2 {
                            m.put(x, y, z, if (dy.atan2(dx) * 4.0) as i32 % 2 == 0 { BONES } else { 0x7A2030 } | 1 << 24);
                        }
                    }
                }
            }
            let m = m.b([5, 5, 5], [11, 11, 7], 0x501420);
            fig(vec![m.part(Role::Trunk, [8.0, 1.0, 8.0], [0.0, 0.0, 0.0])], FLESH)
        }
        Kind::Link => {
            let m = blob(14, 14, 13, |_, x, y, z| if z % 4 == 0 { 0x8A6A48 } else if y > 10 && x % 5 < 2 { 0x9A7850 } else if y < 3 { 0xE0C090 } else { 0xC8A070 });
            fig(vec![m.part(Role::Trunk, [7.0, 1.0, 6.5], [0.0, 0.0, 0.0])], FLESH)
        }
        Kind::Egg => {
            let m = blob(8, 11, 8, |d, x, y, z| if d < 0.6 { 0x90A840 } else if (x * 3 + y * 5 + z) % 9 == 0 { VENOM } else { 0xE8E0C8 });
            fig(vec![m.part(Role::Trunk, [4.0, 1.0, 4.0], [0.0, 0.0, 0.0])], SLIME)
        }
        Kind::Engine => {
            let iron = 0x4A4E58;
            let mut m = Make::new(30, 38, 26).b([0, 0, 0], [30, 38, 26], iron).b([2, 38, 2], [28, 38, 24], DARK).b([0, 0, 0], [30, 4, 26], DARK).b([0, 34, 0], [30, 38, 26], COPPER)
                .b([0, 4, 0], [3, 34, 26], COPPER).b([27, 4, 0], [30, 34, 26], COPPER)
                .b([7, 6, 0], [23, 17, 1], INK).b([8, 7, 0], [22, 16, 1], 0xFF7020).b([10, 8, 0], [20, 13, 1], 0xFFC040)
                .b([6, 21, 0], [13, 28, 1], INK).b([7, 22, 0], [12, 27, 1], 0xF8E8A0).b([17, 21, 0], [24, 28, 1], INK).b([18, 22, 0], [23, 27, 1], 0xF8E8A0);
            for x in [11, 15, 19] {
                m = m.b([x, 6, 0], [x + 1, 17, 1], DARK);
            }
            let hand = Make::new(1, 4, 1).b([0, 0, 0], [1, 4, 1], RED);
            let hand2 = Make::new(1, 4, 1).b([0, 0, 0], [1, 4, 1], RED);
            let stack = || Make::new(6, 14, 6).b([0, 0, 0], [6, 14, 6], DARK).b([0, 11, 0], [6, 13, 6], BRASS).gone([1, 5, 1], [5, 14, 5]);
            let wheel = |r: i32| {
                let n = (2 * r + 1) as usize;
                let mut w = Make::new(3, n, n);
                for y in -r..=r {
                    for z in -r..=r {
                        let d = ((y * y + z * z) as f32).sqrt();
                        let a = (y as f32).atan2(z as f32) * 8.0 / std::f32::consts::TAU;
                        if d < r as f32 * 0.82 && d > 1.5 || d <= r as f32 + 0.2 && d > 1.5 && a - a.floor() < 0.5 {
                            for x in 0..3 {
                                w.put(x, y + r, z + r, if d < r as f32 * 0.45 { DARK } else { BRASS } | 1 << 24);
                            }
                        }
                    }
                }
                w
            };
            fig(vec![
                m.part(Role::Trunk, [15.0, 0.0, 13.0], [0.0, 0.0, 0.0]),
                hand.part(Role::Head, [0.5, 0.0, 0.5], [-5.5, 24.5, -13.2]),
                hand2.part(Role::Head, [0.5, 0.0, 0.5], [5.5, 24.5, -13.2]),
                stack().part(Role::Trunk, [3.0, 0.0, 3.0], [-8.0, 37.0, 4.0]),
                stack().part(Role::Trunk, [3.0, 0.0, 3.0], [8.0, 37.0, 4.0]),
                wheel(8).part(Role::LegL, [1.5, 8.5, 8.5], [-16.5, 14.0, 2.0]),
                wheel(8).part(Role::LegR, [1.5, 8.5, 8.5], [16.5, 14.0, 2.0]),
                wheel(5).part(Role::LegR, [1.5, 5.5, 5.5], [-16.5, 26.0, -6.0]),
                wheel(5).part(Role::LegL, [1.5, 5.5, 5.5], [16.5, 26.0, -6.0]),
            ], IRON)
        }
        // The first ones are in `figure.rs`.
        _ => unreachable!(),
    }
}

/// The people of the village, by number: see `folk.rs`.
pub fn villager(who: usize) -> Figure {
    let small = who == crate::folk::PIP;
    let b = if small { Build { leg: [2, 3, 2], trunk: [4, 3, 3], arm: [1, 3, 1], head: [4, 4, 4] } } else { Build { leg: [2, 5, 2], trunk: [6, 5, 3], arm: [2, 5, 2], head: [5, 4, 5] } };
    let head = |hair: u32, skin: u32| Make::new(7, 8, 7).b([1, 0, 1], [6, 4, 6], skin).b([1, 3, 1], [6, 5, 6], hair).b([1, 1, 4], [6, 4, 6], hair).b([1, 0, 1], [6, 3, 2], skin).dot(2, 1, 1, INK).dot(4, 1, 1, INK);
    let trunk = |c: u32| Make::new(6, 5, 3).b([0, 0, 0], [6, 5, 3], c);
    let held = |m: Make, k: f32, at: [f32; 3]| m.small(k, Role::Held, at, grip(&b));
    let parts = match who {
        crate::folk::HESTER => {
            // Grey hair in a bun, a long blue dress, and a list.
            let h = head(0xB8B4B8, SKIN).b([2, 4, 5], [5, 7, 7], 0xA8A4AC);
            let mut p = robed(&b, 0x3A5488, 0x2A3C64, trunk(0x4464A0).b([1, 0, 0], [5, 4, 1], 0xE8E0D0), 0x4464A0, SKIN, h);
            p.push(held(Make::new(5, 6, 1).b([0, 0, 0], [5, 6, 1], 0xE8DCC0).b([1, 1, 0], [4, 2, 1], 0x8A7A60).b([1, 3, 0], [4, 4, 1], 0x8A7A60), 0.8, [2.5, 1.0, 0.5]));
            p
        }
        crate::folk::BRAM => {
            // Bald, with a red beard, an apron and a hammer.
            let h = head(0xD89A78, 0xE0A080).b([1, 0, 0], [6, 2, 1], 0xB8502A).b([1, 0, 1], [6, 1, 3], 0xB8502A);
            let mut p = folk(&b, 0x4A4048, LEATHER, trunk(0x8A7A68).b([1, 0, 0], [5, 4, 1], LEATHER), 0xE0A080, 0xE0A080, h);
            p.push(held(Make::new(3, 10, 5).b([1, 0, 2], [2, 9, 3], HAFT).b([0, 7, 0], [3, 10, 5], DARK), 0.9, [1.5, 1.5, 2.5]));
            p
        }
        crate::folk::TILDA => {
            // Under a white cap, with a green dress and a ladle.
            let h = head(0xC87838, SKIN).b([1, 4, 1], [6, 6, 6], 0xF4F0E8).b([0, 4, 0], [7, 5, 7], 0xE0DCD0);
            let mut p = robed(&b, 0x4A7A48, 0x365A36, trunk(0x5A9054).b([1, 0, 0], [5, 4, 1], 0xF4F0E8), 0x5A9054, SKIN, h);
            p.push(held(Make::new(3, 9, 3).b([1, 0, 1], [2, 8, 2], HAFT).b([0, 7, 0], [3, 9, 3], HAFT), 0.8, [1.5, 1.0, 1.5]));
            p
        }
        crate::folk::OSRIC => {
            // An old soldier with a hat and a stick.
            let h = head(0xE0E0E0, 0xD8A888).b([0, 4, 0], [7, 5, 7], 0x4A5A3A).b([1, 5, 1], [6, 7, 6], 0x4A5A3A).b([2, 0, 0], [5, 1, 1], 0xE0E0E0);
            let mut p = folk(&b, 0x5A4A3A, 0x3A2E26, trunk(0x6A7A50).b([0, 0, 0], [6, 1, 3], LEATHER), 0x6A7A50, 0xD8A888, h);
            p.push(held(Make::new(1, 14, 1).b([0, 0, 0], [1, 14, 1], HAFT), 0.9, [0.5, 11.0, 0.5]));
            p
        }
        _ => {
            let h = Make::new(6, 6, 6).b([1, 0, 1], [5, 4, 5], SKIN).b([1, 3, 0], [5, 5, 5], 0xE0A030).b([0, 2, 2], [6, 5, 5], 0xE0A030).dot(2, 1, 1, INK).dot(3, 1, 1, INK).b([2, 5, 2], [4, 6, 4], 0xE0A030);
            folk(&b, 0x3A5488, LEATHER, Make::new(4, 3, 3).b([0, 0, 0], [4, 3, 3], 0xC84838), 0xC84838, SKIN, h)
        }
    };
    Figure { parts, mat: FLESH }
}
