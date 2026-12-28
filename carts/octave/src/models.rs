//! Foes and things, built of octahedra, some with their tips on.
//!
//! In a model `-z` is ahead, `y` up, and the feet are at the origin.

use crate::foes::{Act, Foe, Kind};
use crate::gen::Thing;
use crate::items;
use crate::maths::*;
use crate::mesh::{blend, shade};
use crate::themes::*;
use amigo_sdk::d3::Stamp;

#[derive(Default)]
pub struct Model {
    /// With their tips on, and with them cut off.
    pub sharp: Vec<Stamp>,
    pub blunt: Vec<Stamp>,
    /// Sharp ones that shine.
    pub glow: Vec<Stamp>,
    /// Makes all that isn't glowing this much like `tint`.
    pub tint: u32,
    pub tinted: f32,
}

impl Model {
    pub fn clear(&mut self) {
        self.sharp.clear();
        self.blunt.clear();
        self.glow.clear();
        self.tinted = 0.0;
    }
    fn colour(&self, rgb: u32) -> u32 {
        shade(if self.tinted > 0.0 { blend(rgb, self.tint, self.tinted) } else { rgb }, 1.0, 255)
    }
    pub fn sharp(&mut self, x: f32, y: f32, z: f32, size: f32, rgb: u32) {
        let c = self.colour(rgb);
        self.sharp.push(Stamp::new([x, y, z], size, c));
    }
    pub fn blunt(&mut self, x: f32, y: f32, z: f32, size: f32, rgb: u32) {
        let c = self.colour(rgb);
        self.blunt.push(Stamp::new([x, y, z], size, c));
    }
    pub fn glow(&mut self, x: f32, y: f32, z: f32, size: f32, rgb: u32) {
        self.glow.push(Stamp::new([x, y, z], size, shade(rgb, 1.0, 255)));
    }
    /// A row of them from one place to another.
    pub fn limb(&mut self, a: V3, b: V3, size: f32, rgb: u32) {
        let n = ((b - a).len() / (size * 1.1)).ceil().max(1.0) as i32;
        for i in 0..=n {
            let p = a.mix(b, i as f32 / n as f32);
            self.blunt(p.x, p.y, p.z, size, rgb);
        }
    }
}

pub fn foe(m: &mut Model, f: &Foe, floor: usize, tick: u32) {
    m.clear();
    let theme = &THEMES[floor];
    let body = theme.tint;
    let dark = blend(body, 0x181420, 0.55);
    let pale = blend(body, 0xF0E8D8, 0.6);
    if f.flash > 0 {
        (m.tint, m.tinted) = (0xFFFFFF, 0.75);
    } else if f.cold > 0 {
        (m.tint, m.tinted) = (0xA0E0FF, 0.55);
    } else if f.elite {
        (m.tint, m.tinted) = (0xFFC840, 0.28);
    }
    let eyes = match f.act {
        Act::Wind => 0xFFF080,
        Act::Dazed => 0x6080A0,
        Act::Sleep => 0x402020,
        _ => 0xFF5030,
    };
    let t = tick as f32 * 0.1 + f.id as f32;
    let walk = f.stride * 0.55;
    let (s, c) = (walk.sin(), walk.cos());
    // 0 to 1 as it winds up, and just after a blow.
    let wind = if f.act == Act::Wind { (f.t as f32 / crate::foes::kit(f.kind).wind as f32).min(1.0) } else { 0.0 };
    let struck = if matches!(f.act, Act::Strike | Act::Rest) && f.t < 14 { 1.0 - f.t as f32 / 14.0 } else { 0.0 };
    let k = f.a.h / crate::foes::kit(f.kind).h;
    match f.kind {
        Kind::Crawler => {
            let up = 1.4 + wind * 0.5 + (t * 2.0).sin() * 0.08;
            m.blunt(0.0, up, 0.5, 1.15, body);
            m.sharp(0.0, up + 0.2, -0.9, 1.1, pale);
            m.sharp(0.0, up + 0.5, 1.7, 0.8, dark);
            for side in [-1.0f32, 1.0] {
                for (i, z) in [-0.7, 0.4, 1.4].into_iter().enumerate() {
                    let a = (walk * 2.2 + i as f32 * 2.1 + side).sin() * 0.5;
                    m.sharp(side * 1.5, up * 0.8 + a.max(0.0), z + a * 0.6, 0.5, dark);
                    m.sharp(side * 2.1, 0.45 + a.max(0.0) * 0.7, z + a, 0.42, dark);
                }
                m.glow(side * 0.45, up + 0.5, -1.7, 0.26, eyes);
                m.sharp(side * 0.5, up - 0.4, -1.9 - struck * 0.6, 0.4, pale);
            }
        }
        Kind::Husk | Kind::Archer | Kind::Cantor => {
            let robe = f.kind == Kind::Cantor;
            let bone = if robe { blend(body, 0x20102C, 0.4) } else { 0xD8CDB4 };
            let lean = wind * 0.5 - struck * 1.0;
            for side in [-1.0f32, 1.0] {
                let swing = s * side;
                if robe {
                    m.blunt(side * 0.5, 0.9, 0.0, 0.95, bone);
                    m.blunt(side * 0.4, 2.2, 0.1, 0.85, bone);
                } else {
                    m.limb(v3(side * 0.55, 0.4 + (c * side).max(0.0) * 0.5, -swing * 1.1), v3(side * 0.5, 2.8, 0.0), 0.42, bone);
                }
            }
            m.blunt(0.0, 3.5, lean * 0.3, 0.8, if robe { body } else { dark });
            m.blunt(0.0, 4.6, lean * 0.6, 1.0, if robe { body } else { bone });
            m.sharp(0.0, 6.1, lean - 0.1, 0.95, if robe { pale } else { bone });
            for side in [-0.32f32, 0.32] {
                m.glow(side, 6.15, lean - 0.8, 0.2, eyes);
            }
            match f.kind {
                Kind::Husk => {
                    // A rusty blade, raised and brought down.
                    let up = wind * 2.6 - struck * 1.2;
                    let hand = v3(1.3, 4.0 + up, -0.8 - struck * 1.6);
                    m.limb(v3(1.0, 4.9, 0.0), hand, 0.36, bone);
                    let tip = hand + v3(0.0, 1.6 * wind + 0.4 - struck * 2.0, -2.6 + wind * 1.8);
                    m.limb(hand, tip, 0.3, 0x8890A0);
                    m.sharp(-1.25, 4.2, -0.5, 0.9, body);
                    m.limb(v3(-0.9, 4.9, 0.0), v3(-1.2, 4.0, -0.4), 0.34, bone);
                }
                Kind::Archer => {
                    m.limb(v3(-0.9, 4.9, 0.0), v3(-0.3, 4.9, -1.9), 0.34, bone);
                    for i in -3i32..=3 {
                        let a = i as f32;
                        m.sharp(-0.2, 4.9 + a * 0.62, -2.3 + a * a * 0.12, 0.34, body);
                    }
                    m.limb(v3(0.9, 4.9, 0.0), v3(0.2, 4.9, -1.4 + wind * 1.3), 0.32, bone);
                    if wind > 0.2 {
                        m.glow(0.0, 4.95, -2.8, 0.25, 0xFFF0B0);
                    }
                }
                _ => {
                    // Arms spread, and notes that circle.
                    for side in [-1.0f32, 1.0] {
                        m.limb(v3(side, 4.9, 0.0), v3(side * (1.7 + wind), 4.6 + wind * 2.0, -0.6), 0.4, bone);
                    }
                    for i in 0..3 {
                        let a = t * 0.7 + i as f32 * 2.09;
                        m.glow(a.cos() * 2.2, 6.6 + (a * 2.0).sin() * 0.4 + wind, a.sin() * 2.2, 0.32 + wind * 0.25, theme.lamp);
                    }
                }
            }
        }
        Kind::Blob => {
            let squash = if f.a.ground { 1.0 + (t * 1.3).sin() * 0.06 - wind * 0.25 } else { 1.15 };
            let j = k;
            m.blunt(0.0, 1.5 * squash * j, 0.0, 1.5 * j, body);
            for i in 0..5 {
                let a = i as f32 * 1.257 + t * 0.1;
                m.blunt(a.cos() * 1.1 * j / squash, 0.8 * j, a.sin() * 1.1 * j / squash, 0.8 * j, blend(body, dark, 0.35));
            }
            m.sharp(0.3 * j, 3.0 * squash * j, 0.2 * j, 0.7 * j, pale);
            for side in [-0.5f32, 0.5] {
                m.glow(side * j, 1.9 * squash * j, -1.4 * j, 0.28 * j, eyes);
            }
        }
        Kind::Wisp => {
            let r = 0.8 + wind * 0.4;
            m.glow(0.0, 1.3, 0.0, r, if f.act == Act::Wind { 0xFFFFE0 } else { theme.lamp });
            for i in 0..4 {
                let a = t * 0.9 + i as f32 * 1.571;
                let d = 1.7 - wind * 0.6;
                m.sharp(a.cos() * d, 1.3 + (a * 1.7).sin() * 0.7, a.sin() * d, 0.48, dark);
            }
            m.sharp(0.0, 2.7, 0.0, 0.4, pale);
            m.sharp(0.0, -0.1, 0.0, 0.4, pale);
        }
        Kind::Bomber => {
            let swell = 1.0 + wind * 0.45 + if f.act == Act::Wind { (t * 9.0).sin() * 0.08 } else { 0.0 };
            for side in [-1.0f32, 1.0] {
                m.sharp(side * 0.7, 0.45 + (s * side).max(0.0) * 0.5, -s * side * 0.8, 0.55, dark);
            }
            m.blunt(0.0, 2.1, 0.0, 1.35 * swell, body);
            m.sharp(0.0, 3.8 * swell.min(1.15), 0.0, 0.6, 0x605850);
            let spark = if f.act == Act::Wind { 0.5 } else { 0.25 };
            m.glow(0.0, 4.4 * swell.min(1.15), 0.0, spark, 0xFFE070);
            for side in [-0.5f32, 0.5] {
                m.glow(side, 2.4, -1.25 * swell, 0.26, eyes);
            }
        }
        Kind::Golem => {
            let rock = blend(crate::stuff::of(theme.rock[0]).rgb, body, 0.25);
            let dim = blend(rock, 0x101018, 0.4);
            for side in [-1.0f32, 1.0] {
                m.blunt(side * 1.2, 0.95 + (c * side).max(0.0) * 0.6, -s * side * 1.0, 1.0, dim);
                m.blunt(side * 1.15, 2.6, -s * side * 0.4, 0.95, rock);
                let up = wind * 4.5 - struck * 2.0;
                let out = -1.0 - struck * 3.0 - wind;
                m.blunt(side * 2.9, 6.6 + up * 0.3, 0.0, 1.15, rock);
                m.blunt(side * 3.2, 4.8 + up * 0.8, out * 0.5, 0.95, dim);
                m.blunt(side * 2.9 - side * wind * 1.5, 3.2 + up * 1.2, out, 1.3, rock);
            }
            m.blunt(0.0, 4.2, 0.0, 1.5, dim);
            m.blunt(0.0, 6.2, 0.2, 2.0, rock);
            m.blunt(0.0, 8.5, -0.4, 1.0, rock);
            m.glow(0.0, 6.2, -1.75, 0.55 + wind * 0.3, theme.lamp);
            for side in [-0.4f32, 0.4] {
                m.glow(side, 8.6, -1.35, 0.24, eyes);
            }
        }
        Kind::Guardian => guardian(m, f, floor, t, wind, struck),
    }
    if f.act == Act::Dazed {
        for i in 0..3 {
            let a = t * 1.5 + i as f32 * 2.09;
            m.glow(a.cos() * 1.6, f.a.h + 0.8, a.sin() * 1.6, 0.3, 0xFFF080);
        }
    }
    if f.elite {
        m.glow(0.0, f.a.h + 1.4, 0.0, 0.42, 0xFFD040);
    }
}

/// A guardian is a great bell that walks, dressed for its floor.
fn guardian(m: &mut Model, f: &Foe, floor: usize, t: f32, wind: f32, struck: f32) {
    let theme = &THEMES[floor];
    let body = theme.tint;
    let dark = blend(body, 0x141018, 0.6);
    let pale = blend(body, 0xFFF4E0, 0.55);
    let bronze = blend(0xB08038, body, 0.35);
    let hurt = 1.0 - f.hp / f.most;
    let sway = (f.stride * 0.35).sin();
    let hover = (t * 0.8).sin() * 0.25 + wind * 1.2;
    // The bell: rings of cells that get wider towards the rim.
    for (i, (y, r, n)) in [(3.2, 3.3, 11), (4.7, 2.9, 10), (6.2, 2.6, 9), (7.7, 2.2, 8), (9.1, 1.3, 5)].into_iter().enumerate() {
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU + i as f32 * 0.3;
            // Pieces are missing from one that is badly hurt.
            if hash(k, i as i32, floor as i32) % 100 < (hurt * 55.0) as u32 {
                continue;
            }
            let rgb = if i == 0 || i == 3 { pale } else { bronze };
            m.blunt(a.cos() * r + sway * 0.3, y + hover, a.sin() * r, 0.98, rgb);
        }
    }
    m.glow(sway * 0.8, 3.6 + hover, 0.0, 1.2 + wind * 0.5, theme.lamp);
    m.glow(0.0, 6.0 + hover, 0.0, 1.5 + (t * 2.0).sin() * 0.15 + hurt * 0.5, theme.lamp);
    // Its head, with a crown of as many spikes as the floor is deep.
    m.blunt(0.0, 10.9 + hover, -0.3, 1.45, dark);
    let eyes = if f.act == Act::Dazed { 0x6080A0 } else { 0xFFF0A0 };
    for side in [-0.6f32, 0.6] {
        m.glow(side, 11.1 + hover, -1.65, 0.38, eyes);
    }
    for i in 0..=floor {
        let a = i as f32 / (floor + 1) as f32 * std::f32::consts::TAU + t * 0.1;
        m.sharp(a.cos() * 1.3, 12.8 + hover, a.sin() * 1.3, 0.7, pale);
    }
    // Hands that float on their own.
    for side in [-1.0f32, 1.0] {
        let up = wind * 6.0 - struck * 4.0;
        let out = -1.5 - struck * 5.0 + wind * 1.0;
        let (x, y, z) = (side * (5.2 - wind * 0.8), 6.2 + up + (t + side).sin() * 0.4, out);
        m.blunt(x, y, z, 1.35, dark);
        for i in 0..3 {
            m.sharp(x + (i as f32 - 1.0) * 0.8, y - 1.1, z - 0.8, 0.62, pale);
        }
        m.sharp(side * 3.7, 8.7 + hover, 0.0, 1.2, body);
    }
    for i in 0..5 {
        let a = i as f32 * 1.257 + t * 0.35;
        m.sharp(a.cos() * 2.0, 1.2 + (t + i as f32).sin() * 0.3, a.sin() * 2.0, 0.6, dark);
    }
}

pub fn thing(m: &mut Model, t: Thing, used: bool, won: bool, floor: usize, tick: u32) {
    m.clear();
    let theme = &THEMES[floor];
    let a = tick as f32 * 0.03;
    match t {
        Thing::Chime(_) => {
            for (x, z) in [(1.3, 1.3), (-1.3, 1.3), (1.3, -1.3), (-1.3, -1.3)] {
                m.blunt(x, 0.6, z, 0.9, 0x606878);
            }
            m.blunt(0.0, 1.4, 0.0, 1.0, 0x808898);
            let y = 6.2 + (a * 1.4).sin() * 0.4;
            if used {
                m.sharp(0.0, y - 1.6, 0.0, 1.3, 0x505868);
            } else {
                m.glow(0.0, y, 0.0, 1.7, theme.lamp);
                for i in 0..4 {
                    let b = a * 1.6 + i as f32 * 1.571;
                    m.sharp(b.cos() * 2.5, y + (b * 2.0).sin() * 0.5, b.sin() * 2.5, 0.5, 0xF0F0FF);
                }
            }
        }
        Thing::Chest | Thing::Coffer => {
            let (wood, band) = if t == Thing::Coffer { (0x6040A0, 0xFFD860) } else { (0x8A5A30, 0xC0A060) };
            for x in [-1.4, 0.0, 1.4] {
                for z in [-0.7, 0.7] {
                    m.blunt(x, 0.8, z, 0.95, if x == 0.0 { band } else { wood });
                    if used {
                        m.blunt(x, 2.3, 1.6 + z * 0.3, 0.8, wood);
                    } else {
                        m.blunt(x, 1.9, z, 0.92, if x == 0.0 { band } else { blend(wood, 0, 0.15) });
                    }
                }
            }
            if !used {
                m.glow(0.0, 1.5, -1.6, 0.35, 0xFFF0A0);
            }
        }
        Thing::Shrine => {
            for i in 0..6 {
                let b = i as f32 * 1.047;
                m.blunt(b.cos() * 1.9, 0.5, b.sin() * 1.9, 0.9, 0xB8B0A0);
            }
            m.blunt(0.0, 1.5, 0.0, 1.0, 0xD8D0C0);
            m.blunt(0.0, 3.0, 0.0, 0.8, 0xD8D0C0);
            if used {
                m.sharp(0.0, 4.8, 0.0, 0.9, 0x606070);
            } else {
                m.glow(0.0, 5.4 + (a * 1.3).sin() * 0.3, 0.0, 1.2, 0x80FFB0);
            }
        }
        Thing::Shop => {
            // The peddler: a heap of robes and a hat behind a counter.
            for x in [-2.0, -0.7, 0.7, 2.0] {
                m.blunt(x, 1.0, -2.0, 0.9, 0x7A5230);
                m.blunt(x, 2.2, -2.0, 0.8, 0x946438);
            }
            m.blunt(0.0, 1.2, 0.6, 1.3, 0x3E5A8A);
            m.blunt(0.0, 3.0, 0.6, 1.15, 0x486AA0);
            m.sharp(0.0, 4.9 + (a * 1.7).sin() * 0.1, 0.5, 1.0, 0xE0B890);
            for i in 0..6 {
                let b = i as f32 * 1.047;
                m.sharp(b.cos() * 1.3, 5.7, 0.5 + b.sin() * 1.3, 0.55, 0xC04848);
            }
            m.sharp(0.0, 6.6, 0.5, 0.95, 0xC04848);
            m.glow(1.9, 3.6, -2.0, 0.5, 0xFFD080);
            m.sharp(-1.9, 3.3, -2.0, 0.45, 0x80D0FF);
            m.sharp(-0.8, 3.3, -2.0, 0.4, 0xFF90C0);
        }
        Thing::Stairs => {
            if !won {
                return;
            }
            // A ring to step through.
            for i in 0..14 {
                let b = i as f32 / 14.0 * std::f32::consts::TAU;
                m.blunt(b.cos() * 4.2, 5.4 + b.sin() * 4.2, 0.0, 0.95, 0xD8C8F0);
            }
            for i in 0..9 {
                let b = a * 2.0 + i as f32 * 0.7;
                let r = 3.1 * ((i as f32 * 0.37 + a).fract());
                m.glow(b.cos() * r, 5.4 + b.sin() * r, 0.0, 0.8, if i % 2 == 0 { 0xFFFFFF } else { theme.lamp });
            }
        }
    }
}

/// What is in the player's hand, as the eye has it: `swing` is 0 to 1 through
/// a blow, or 1 at rest.
pub fn weapon(m: &mut Model, k: items::Kind, rank: u8, swing: f32, tint: u32) {
    m.clear();
    let metal = [0xA8B0C0, 0x90C8F0, 0xF0D070, 0xF090D0][rank as usize & 3];
    let grip = 0x5A3A24;
    let hand = 0xD8A880;
    // Drawn back, through, and home again.
    let s = if swing < 1.0 { (swing * std::f32::consts::PI).sin() } else { 0.0 };
    match k {
        items::Kind::Sword => {
            let base = v3(1.7 - s * 2.2, -1.5 + s * 0.6, -2.9 - s * 0.8);
            let d = v3(-0.12 - s * 0.85, 0.95 - s * 0.55, -0.45 - s * 0.7).unit();
            m.limb(base - d * 0.5, base + d * 0.3, 0.17, grip);
            m.sharp(base.x, base.y, base.z, 0.34, hand);
            for i in -1..=1 {
                m.sharp(base.x + i as f32 * 0.3, base.y + 0.42, base.z, 0.24, 0xC09840);
            }
            for i in 0..8 {
                let p = base + d * (0.7 + i as f32 * 0.3);
                m.sharp(p.x, p.y, p.z, 0.25 - i as f32 * 0.014, metal);
            }
        }
        items::Kind::Maul => {
            let base = v3(1.6 - s * 1.0, -1.6 + s * 0.9, -2.9 - s * 0.6);
            let d = v3(-0.15, 0.95 - s * 1.35, -0.35 - s * 0.9).unit();
            let head = base + d * 2.5;
            m.limb(base - d * 0.7, head, 0.17, grip);
            m.sharp(base.x, base.y, base.z, 0.36, hand);
            for i in -2..=2 {
                m.blunt(head.x + i as f32 * 0.34, head.y, head.z, 0.42, if i % 2 == 0 { metal } else { blend(metal, 0, 0.3) });
            }
        }
        items::Kind::Pick => {
            let base = v3(1.6 - s * 0.7, -1.5 + s * 0.8, -2.8 - s * 0.6);
            let d = v3(-0.1, 0.95 - s * 1.2, -0.35 - s * 0.9).unit();
            let head = base + d * 2.1;
            m.limb(base - d * 0.6, head, 0.15, grip);
            m.sharp(base.x, base.y, base.z, 0.34, hand);
            for i in -3i32..=3 {
                let a = i as f32;
                m.sharp(head.x + 0.05, head.y + 0.1 - a.abs() * 0.06 - a * 0.05, head.z + a * 0.33, 0.27 - a.abs() * 0.03, metal);
            }
        }
        items::Kind::Bow => {
            let back = if swing < 1.0 { 0.0 } else { 0.5 };
            for i in -5i32..=5 {
                let a = i as f32;
                m.sharp(1.3 + a * 0.05, -0.7 + a * 0.32, -3.0 + a * a * 0.03 + s * 0.15, 0.2, if i.abs() > 3 { metal } else { grip });
            }
            m.sharp(1.25, -0.8, -3.0, 0.32, hand);
            for i in 0..8 {
                if swing >= 1.0 {
                    m.sharp(1.25 - i as f32 * 0.01, -0.65, -3.6 + back + i as f32 * 0.28, 0.09, 0xE8E0D0);
                }
            }
            m.sharp(1.3, -0.75, -2.0 + back, 0.28, hand);
        }
        _ => {
            let base = v3(1.5 - s * 0.3, -1.5 + s * 0.3, -2.9 - s * 0.7);
            m.limb(base - v3(0.0, 0.6, 0.0), base + v3(-0.05, 0.9, -0.3), 0.16, metal);
            m.sharp(base.x, base.y, base.z, 0.34, hand);
            for side in [-0.32f32, 0.32] {
                m.limb(base + v3(side - 0.05, 1.1, -0.35), base + v3(side - 0.05, 2.5, -0.75), 0.13, metal);
            }
            m.glow(base.x - 0.05, base.y + 1.9, base.z - 0.6, 0.18 + s * 0.35, tint);
        }
    }
}

pub fn drop(m: &mut Model, d: &crate::run::Drop) {
    use crate::run::Loot;
    m.clear();
    match &d.what {
        Loot::Coin(n) => {
            m.sharp(0.0, 0.5, 0.0, 0.42, 0xFFD040);
            if *n > 6 {
                m.sharp(0.5, 0.4, 0.2, 0.36, 0xF0B830);
            }
        }
        Loot::Heart(_) => m.glow(0.0, 0.7, 0.0, 0.5, 0xFF4858),
        Loot::Breath(_) => m.glow(0.0, 0.7, 0.0, 0.5, 0x58A8FF),
        Loot::Flask => {
            m.sharp(0.0, 0.6, 0.0, 0.7, 0xE03848);
            m.sharp(0.0, 1.4, 0.0, 0.35, 0xE8E0D0);
        }
        Loot::Gear(i) => {
            let rgb = items::RANKS[i.rank as usize & 3].1;
            let y = 1.6 + (d.age as f32 * 0.06).sin() * 0.2;
            if i.kind.weapon() {
                for j in 0..6 {
                    m.sharp(0.0, y - 0.8 + j as f32 * 0.45, 0.0, 0.34, if j == 0 { 0x5A3A24 } else { rgb });
                }
                m.sharp(0.5, y - 0.1, 0.0, 0.26, rgb);
                m.sharp(-0.5, y - 0.1, 0.0, 0.26, rgb);
            } else if i.kind == items::Kind::Armour {
                m.blunt(0.0, y, 0.0, 0.75, rgb);
                m.sharp(0.8, y + 0.4, 0.0, 0.45, rgb);
                m.sharp(-0.8, y + 0.4, 0.0, 0.45, rgb);
            } else {
                m.sharp(0.0, y, 0.0, 0.5, rgb);
                m.glow(0.0, y, 0.0, 0.36, 0xFFFFFF);
            }
            m.glow(0.0, 4.2, 0.0, 0.2, rgb);
        }
    }
}
