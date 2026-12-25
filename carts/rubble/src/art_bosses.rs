//! Pictures of the glutton, the worm and the engine. They face right.

use crate::art::Pic;
use crate::art_foes::paint;
use crate::gen::Foe;

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    match f {
        Foe::Glutton => [Mouth::Shut, Mouth::Wide, Mouth::Full, Mouth::Flat].map(glutton).into(),
        _ => vec![paint(22, 20, |x, y| {
            let (dx, dy) = ((2 * x - 21) as f32 / 22.0, (2 * y - 19) as f32 / 20.0);
            (dx * dx + dy * dy < 1.0).then_some(if dx + dy < 0.0 { 0xC06A5E } else { 0x5A1F2C })
        })],
    }
}

/// Whether (`x`, `y`) is within an oval around (`cx`, `cy`): below 1 inside.
fn oval(x: i32, y: i32, cx: f32, cy: f32, rx: f32, ry: f32) -> f32 {
    ((x as f32 + 0.5 - cx) / rx).powi(2) + ((y as f32 + 0.5 - cy) / ry).powi(2)
}

// ------------------------------------------------------------------ glutton

/// What the glutton does with its mouth.
#[derive(Clone, Copy, PartialEq)]
enum Mouth {
    Shut,
    Wide,
    /// Cheeks blown up.
    Full,
    /// Seeing stars.
    Flat,
}

/// Leftovers of an earlier visitor, adrift in it.
const SKULL: [&str; 6] = [".nnnn.", "nnnnnn", "n..n.n", "nn.nnn", ".nNnN.", ".N.N.."];

fn glutton(mouth: Mouth) -> Pic {
    const W: i32 = 42;
    const H: i32 = 30;
    paint(W, H, |x, y| {
        let puff = if mouth == Mouth::Full { 1.5 } else { 0.0 };
        // A dome that spreads where it lies on the floor.
        let up = (H - 1 - y) as f32 / (H - 1) as f32;
        let half = (1.0 - up.powf(2.4)).max(0.0).sqrt() * 18.0 + (1.0 - up * 5.0).max(0.0) * 2.4 + puff * (1.0 - (up - 0.4).abs() * 2.5).max(0.0);
        let dx = x as f32 + 0.5 - W as f32 / 2.0;
        let rim = half - dx.abs();
        if rim < 0.0 {
            return None;
        }
        let top = y as f32 - (1.0 - (1.0 - (dx / 18.0).powi(2)).max(0.0).powf(1.0 / 2.4)) * (H - 1) as f32;
        let edge = rim.min(top + 1.0);
        // The face, on the right.
        let (ex, ey) = (23.0, 11.5);
        for k in [0.0, 9.0] {
            let d = oval(x, y, ex + k, ey, 3.6, 4.2);
            if d < 1.0 {
                let lid = (y as f32) < ey - 1.6 + if k > 0.0 { (x as f32 - ex - k) * -0.4 } else { (x as f32 - ex - k) * 0.4 };
                return Some(match mouth {
                    Mouth::Flat if (x as f32 + 0.5 - ex - k).abs() - (y as f32 + 0.5 - ey).abs() < 1.0 && (y as f32 + 0.5 - ey).abs() - (x as f32 + 0.5 - ex - k).abs() < 1.0 => 0x16301C,
                    _ if lid => 0x2C7A3C,
                    Mouth::Flat => 0xDFF0C8,
                    _ if oval(x, y, ex + k + 1.6, ey + 0.8, 1.7, 2.1) < 1.0 => 0x16301C,
                    _ => 0xF4FFE0,
                });
            }
            if d < 1.7 {
                return Some(0x2C7A3C);
            }
        }
        match mouth {
            Mouth::Shut if (20..36).contains(&x) && (y - 20 - ((x - 28) * (x - 28)) / -26).abs() < 1 => return Some(0x123018),
            Mouth::Shut if (x == 23 || x == 32) && (18..20).contains(&y) => return Some(0xF4FFE0),
            Mouth::Flat if (22..35).contains(&x) && y == 20 + (x / 2 % 2) => return Some(0x123018),
            Mouth::Full if oval(x, y, 33.0, 20.0, 2.4, 2.4) < 1.0 => return Some(0x123018),
            Mouth::Full if oval(x, y, 33.0, 20.0, 4.0, 4.0) < 1.0 => return Some(0x8CE868),
            Mouth::Wide => {
                let d = oval(x, y, 31.0, 21.0, 8.4, 6.6);
                if d < 1.0 {
                    let fang = (x - 25) % 4 < 2 && (y as f32) < 17.6 && x > 24 && x < 38 || (x - 27) % 5 < 2 && y > 24 && x > 25 && x < 37;
                    return Some(if fang { 0xF4FFE0 } else if d < 0.45 { 0x0A1810 } else { 0x1C4A2A });
                }
                if d < 1.35 {
                    return Some(0x8CE868);
                }
            }
            _ => {}
        }
        if (8..14).contains(&x) && (17..23).contains(&y) {
            match SKULL[(y - 17) as usize].as_bytes()[(x - 8) as usize] {
                b'n' => return Some(0xA8D89C),
                b'N' => return Some(0x78B07C),
                _ => {}
            }
        }
        let shine = oval(x, y, 11.0, 8.0, 3.4, 2.2) < 1.0 || oval(x, y, 7.4, 12.6, 1.5, 1.7) < 1.0;
        let bubble = [(17.0, 25.0, 2.2), (19.5, 17.5, 1.4), (6.5, 25.0, 1.5), (14.0, 13.5, 1.2)].iter().any(|b| (0.35..1.0).contains(&oval(x, y, b.0, b.1, b.2, b.2)));
        Some(if edge < 1.0 {
            0x18482A
        } else if edge < 2.2 {
            if dx + top < 4.0 { 0x9CF070 } else { 0x2C7A3C }
        } else if shine {
            0xF0FFD8
        } else if bubble {
            0x7CD860
        } else if up < 0.14 {
            0x2C7A3C
        } else if up + dx * -0.012 > 0.72 {
            0x62C452
        } else {
            0x43A048
        })
    })
}
