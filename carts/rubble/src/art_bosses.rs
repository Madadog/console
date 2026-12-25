//! Pictures of the glutton, the worm and the engine. The first two face right.

use crate::art::Pic;
use crate::art_foes::paint;
use crate::gen::Foe;

pub(crate) fn foe(f: Foe) -> Vec<Pic> {
    match f {
        Foe::Glutton => [Mouth::Shut, Mouth::Wide, Mouth::Full, Mouth::Flat].map(glutton).into(),
        Foe::Worm => vec![worm_head(false), worm_head(true), worm_link(0), worm_link(1), worm_tail()],
        _ => vec![engine(Door::Shut), engine(Door::Open), engine(Door::Broken), engine_arm(), engine_wheel()],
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

// ------------------------------------------------------------------- engine

/// Brass, iron and copper, from the dark of each to the light.
const YELLOW: [u32; 4] = [0x3A2814, 0x7A5A2A, 0xB48A42, 0xF0D088];
const GREY: [u32; 4] = [0x16181E, 0x343A46, 0x596472, 0x98A6B4];
const RED: [u32; 4] = [0x3A1A12, 0x7C3C26, 0xC06A44, 0xF4AE84];

/// The shutter over the engine's core.
#[derive(Clone, Copy, PartialEq)]
enum Door {
    Shut,
    Open,
    /// Off its hinges, and the lamps are out.
    Broken,
}

/// Light on an upright drum: `across` runs from -1 on the left to 1.
fn drum(across: f32) -> usize {
    if across.abs() > 0.93 { 0 } else if across < -0.72 { 1 } else if across < -0.3 { 3 } else if across < 0.45 { 2 } else { 1 }
}

/// A boiler as tall as a house: two lamps for eyes, a dial between them, and
/// the core behind a round shutter where its mouth would be.
fn engine(door: Door) -> Pic {
    const W: i32 = 66;
    const H: i32 = 64;
    paint(W, H, |x, y| {
        let dx = x as f32 + 0.5 - W as f32 / 2.0;
        // The core and its shutter.
        let (cy, r) = (39.0, 11.0);
        let d = dx.hypot(y as f32 + 0.5 - cy);
        if d < r + 3.0 {
            let a = (y as f32 + 0.5 - cy).atan2(dx);
            if d > r {
                let bolt = ((a * 10.0 / std::f32::consts::TAU).rem_euclid(1.0) - 0.5).abs() < 0.14;
                return Some(if bolt { YELLOW[3] } else if d > r + 2.2 { GREY[0] } else if !(-0.6..=2.6).contains(&a) { GREY[3] } else { GREY[2] });
            }
            let leaf = ((a + d * 0.09) * 6.0 / std::f32::consts::TAU).rem_euclid(1.0);
            let flap = door == Door::Broken && dx + (y as f32 - cy) * 0.5 > 5.0;
            if door == Door::Shut || flap {
                return Some(if d < 1.8 { 0xFF9040 } else if leaf < 0.1 { GREY[0] } else { GREY[if leaf < 0.45 { 2 } else { 1 }] });
            }
            if d > r - 2.2 {
                // What is left of the leaves, drawn back.
                return Some(if leaf < 0.5 { GREY[1] } else { GREY[0] });
            }
            let bar = (dx.abs() - 3.5).abs() < 0.8 || (y as f32 + 0.5 - cy).abs() < 0.8;
            return Some(match d {
                _ if bar && d > 3.0 => 0x8A2A14,
                d if d < 3.2 => 0xFFFCE0,
                d if d < 5.4 => 0xFFE070,
                d if d < 7.4 => 0xFFA030,
                _ => 0xE0501C,
            });
        }
        // Its eyes.
        for k in [-13.0, 13.0] {
            let d = (dx - k).hypot(y as f32 + 0.5 - 21.0);
            if d < 5.2 {
                let dark = door == Door::Broken;
                // Lids that slope towards the middle.
                let lid = (y as f32 - 19.0) < (13.0 - dx.abs()) * 0.45;
                return Some(match d {
                    d if d > 4.0 => YELLOW[if y < 20 { 3 } else { 0 }],
                    _ if lid => YELLOW[1],
                    _ if dark => 0x2A1C18,
                    d if d < 1.8 => 0xFFF4C0,
                    _ => 0xFF9A30,
                });
            }
        }
        // The dial. Its needle is drawn where the steam stands.
        let d = dx.hypot(y as f32 + 0.5 - 18.0);
        if d < 5.0 {
            return Some(if d > 3.9 { YELLOW[3] } else if dx > 1.4 && y < 18 { 0xD84030 } else { 0xE8E0C8 });
        }
        // Skids, and the grill of the fire box.
        if y > 58 {
            let foot = dx.abs() < 31.0;
            return foot.then_some(GREY[if y == 59 { 3 } else if y == 63 || (x + 2) % 9 == 0 { 0 } else { 1 }]);
        }
        if y > 53 && dx.abs() < 14.0 {
            return Some(if x % 4 < 2 { GREY[1] } else if door == Door::Broken { 0x2A1410 } else { [0xFFB040, 0xF07020, 0xC04818, 0x8A2A14, 0x501810][(y - 54) as usize] });
        }
        // The rams' sleeves.
        if (47..59).contains(&y) && (22.0..31.0).contains(&dx.abs()) {
            return Some(if y == 47 || y == 58 || dx.abs() > 30.0 { GREY[0] } else { RED[if y < 50 { 3 } else if y < 54 { 2 } else { 1 }] });
        }
        // Chimneys.
        for k in [-17.0, 17.0] {
            let half = if y < 3 { 5.0 } else { 3.6 };
            if y < 14 && (dx - k).abs() < half {
                return Some(if y == 3 { GREY[0] } else { GREY[drum((dx - k) / half)] });
            }
        }
        // The coil on its head.
        if y < 12 && dx.abs() < 2.0 + (y > 2) as i32 as f32 * 2.6 {
            return Some(if y < 3 { 0xD8ECFF } else { RED[if y % 3 == 0 { 0 } else { drum(dx / 4.6) }] });
        }
        // The drum itself, with a domed top and iron hoops.
        let half = if y < 24 { 26.0 * (1.0 - ((24 - y) as f32 / 15.0).powi(2)).max(0.0).sqrt() } else { 26.0 };
        if dx.abs() >= half {
            return None;
        }
        let k = drum(dx / half);
        let hoop = matches!(y, 26..=28 | 50..=52);
        Some(if hoop {
            if x % 6 == 2 && y % 3 == 0 { GREY[3] } else { GREY[k.min(2)] }
        } else if matches!(y, 29 | 53) || y == 49 {
            YELLOW[0]
        } else if (x == 14 || x == 51) && y > 29 && y % 5 == 0 {
            YELLOW[3]
        } else {
            YELLOW[k]
        })
    })
}

/// The head of an arm: a block of iron with a striped collar.
fn engine_arm() -> Pic {
    paint(17, 14, |x, y| {
        if y < 3 {
            return (4..13).contains(&x).then_some(RED[drum((x as f32 - 8.0) / 4.6)]);
        }
        let k = (x == 0 || x == 16 || y == 13) as usize;
        Some(if y < 8 {
            if k == 1 { 0x1C1A16 } else if (x + y) % 6 < 3 { 0xE8B830 } else { 0x2A2620 }
        } else if k == 1 {
            GREY[0]
        } else {
            GREY[if y == 8 { 3 } else if x < 4 { 2 } else { 1 }]
        })
    })
}

/// A cog wheel, to turn on the wall behind it.
fn engine_wheel() -> Pic {
    paint(33, 33, |x, y| {
        let (dx, dy) = (x as f32 - 16.0, y as f32 - 16.0);
        let (d, a) = (dx.hypot(dy), dy.atan2(dx));
        let tooth = (a * 12.0).cos() > 0.0;
        let spoke = ((a * 5.0 / std::f32::consts::TAU).rem_euclid(1.0) - 0.5).abs() * d < 1.4;
        if d > 16.4 || d > 13.4 && !tooth || (4.6..9.0).contains(&d) && !spoke {
            return None;
        }
        Some(YELLOW[if !(1.8..=15.0).contains(&d) { 0 } else if dx + dy < -6.0 { 2 } else { 1 }])
    })
}
