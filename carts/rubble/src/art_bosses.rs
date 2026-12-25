//! Pictures of the glutton, the worm and the engine. They face right.

use crate::art::Pic;
use crate::art_foes::paint;
use crate::gen::Foe;

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    match f {
        Foe::Glutton => [Mouth::Shut, Mouth::Wide, Mouth::Full, Mouth::Flat].map(glutton).into(),
        Foe::Worm => vec![worm_head(false), worm_head(true), worm_link(0), worm_link(1), worm_tail()],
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

// --------------------------------------------------------------------- worm

/// Its flesh and its plates, from the dark of each to the light.
const FLESHY: [u32; 4] = [0x4A1626, 0x84304A, 0xB4546A, 0xE09A94];
const PLATE: [u32; 4] = [0x2A2434, 0x54486A, 0x84769C, 0xC4BAD0];

/// Light from above: which shade a place on something round has. `up` runs
/// from -1 at the top to 1 at the bottom, `edge` is 0 at the rim.
fn shade(up: f32, edge: f32) -> usize {
    if edge < 0.12 { 0 } else if up < -0.35 { 3 } else if up < 0.25 { 2 } else { 1 }
}

/// The head, as wide as a barrel. Its middle is what it turns about.
fn worm_head(open: bool) -> Pic {
    const W: i32 = 30;
    const H: i32 = 24;
    paint(W, H, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - 15.0, y as f32 + 0.5 - 12.0);
        if open {
            // Four jaws spread round a throat full of teeth.
            let d = oval(x, y, 23.0, 12.0, 5.6, 9.6);
            if d < 1.0 {
                let a = (dy / 9.6).atan2((x as f32 + 0.5 - 23.0) / 5.6);
                let tooth = ((a * 14.0 / std::f32::consts::TAU).rem_euclid(1.0) - 0.5).abs() < 0.3;
                return Some(match d {
                    d if d > 0.74 => FLESHY[3],
                    d if d > 0.4 && tooth => 0xF4ECD0,
                    d if d > 0.4 => FLESHY[0],
                    d if d > 0.2 && !tooth => 0xC8B890,
                    _ => 0x16060C,
                });
            }
            for side in [-1.0, 1.0] {
                // A jaw, thrown wide.
                let (jx, jy) = (dx - 1.0, dy * side - 7.0 - dx * 0.34);
                if (0.0..12.0).contains(&jx) && jy.abs() < 3.4 - (jx - 6.0).abs() * 0.3 {
                    return Some(PLATE[if jy * side < -1.0 { 3 } else if jy * side < 1.2 { 2 } else { 1 }]);
                }
            }
        }
        let long = if open { 9.0 } else { 14.6 };
        let half = if dx < 0.0 { 9.4 } else { 10.6 * (1.0 - (dx / long).powi(2)).max(0.0).powf(0.62) };
        let edge = (half - dy.abs()) / 10.0;
        if edge <= 0.0 || dx < -14.0 {
            return None;
        }
        let up = dy / half.max(1.0);
        if dx > -4.0 {
            // Plates, that meet in a point.
            let seam = dx > 3.0 && dy.abs() < 0.9 || (dy.abs() - (dx + 3.0) * 0.42).abs() < 0.6 || dx < -2.8;
            let eye = !open && oval(x, y, 15.5, 6.6, 1.8, 1.3) < 1.0;
            return Some(if eye { 0xFFC040 } else if seam { PLATE[0] } else { PLATE[shade(up, edge)] });
        }
        Some(FLESHY[if (x + 1) % 5 == 0 { 0 } else { shade(up, edge) }])
    })
}

/// One link of its tail, with a plate on its back.
fn worm_link(n: i32) -> Pic {
    paint(17, 19, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - 8.5, y as f32 + 0.5 - 10.5);
        // A spine, leaning back.
        if dy < -6.0 && (dx + 1.0 + (dy + 6.0) * -0.5).abs() < (dy + 11.0) * 0.45 {
            return Some(PLATE[if n == 0 { 3 } else { 2 }]);
        }
        let d = (dx * dx + dy * dy).sqrt();
        if d > 8.2 {
            return None;
        }
        let edge = 1.0 - d / 8.4;
        if dy < -1.0 - dx * dx * 0.05 {
            let seam = dy > -2.4 - dx * dx * 0.05;
            return Some(PLATE[if seam { 0 } else { shade(dy / 8.0, edge) }]);
        }
        let fold = dx.abs() > 4.6 && dx.abs() < 5.8;
        Some(FLESHY[if fold { 0 } else if n == 1 && dy > 4.0 && dx.abs() < 3.0 { 3 } else { shade(dy / 9.0 - 0.2, edge) }])
    })
}

/// The end of it: no plate, and something soft that glows.
fn worm_tail() -> Pic {
    paint(22, 17, |x, y| {
        let (dx, dy) = (x as f32 + 0.5 - 13.0, y as f32 + 0.5 - 8.5);
        let half = if dx > 0.0 { (1.0 - (dx / 8.0).powi(2)).max(0.0).sqrt() * 7.6 } else { 7.6 * (1.0 + dx / 13.0).max(0.0).powf(1.3) };
        if dy.abs() > half {
            return None;
        }
        let d = oval(x, y, 13.0, 9.0, 5.0, 4.4);
        Some(match d {
            d if d < 0.3 => 0xFFF0B0,
            d if d < 0.75 => 0xFFB060,
            d if d < 1.15 => 0xD86048,
            _ => FLESHY[shade(dy / half.max(1.0), 1.0 - dy.abs() / half.max(0.1))],
        })
    })
}
