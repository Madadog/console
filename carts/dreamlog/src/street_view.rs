//! June: the street, from the side. The first place with a sky.
//!
//! Positions are in `maps::STREET`.

mod places;

use crate::art::*;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

#[derive(Clone, Copy, Debug, Default)]
pub struct StreetLook {
    /// `y` is ignored: the pavement is where it is.
    pub ellis: Body,
    /// Which of `maps::STREET` Ellis is at.
    pub near: Option<usize>,
    /// The form is posted.
    pub posted: bool,
    /// Kofi's beans, 0-1 tied in.
    pub beans: f32,
    /// Ellis is on the plot, holding the string.
    pub helping: bool,
    /// Where the tram is (its front, in street pixels), and its doors, 0-1.
    pub tram: Option<f32>,
    pub tram_doors: f32,
    /// Ellis is aboard, behind the third light.
    pub aboard: bool,
    /// 0 morning, 1 the light going.
    pub evening: f32,
    /// Fades everything to the page.
    pub white: f32,
}

/// The foot of the walls, the tram's rail, and where people walk.
const FOOT: i32 = 100;
const RAIL: i32 = 109;
const WALK: i32 = 123;
/// The wire is as high as the tram's bow.
const WIRE: i32 = RAIL - 68;

/// `cam` is the left of the screen, in street pixels.
pub fn draw(look: &StreetLook, cam: f32, t: u32) {
    let cam = cam as i32;
    camera(0, 0);
    let e = look.evening;
    sky(cam, e, t);
    camera(cam, 0);
    let seen = |x: i32, w: i32| x < cam + W && x + w > cam;
    places::behind(look, &seen, t);
    road(cam);
    places::between(look, &seen, t);
    if let Some(x) = look.tram {
        // The one at the stop goes on up; the one at the curve came down.
        let way = if look.ellis.x > 1300.0 { 1 } else { -1 };
        let mut seats = [None; 6];
        if look.aboard {
            seats[2] = Some(Person::Ellis);
        }
        draw_tram(&Tram { x: x as i32, y: RAIL, way, doors: look.tram_doors, seats: &seats, driver: true, lit: e * 0.8 }, t);
    }
    places::stop(&seen, t);
    places::plot(look, &seen, t);
    if !look.aboard {
        let mut b = look.ellis;
        b.y = WALK as f32;
        draw_person(Person::Ellis, &b, Pass::Colour, 255, t);
        if !look.posted {
            // The form, in the hand nearer you.
            let x = floor(b.x) + if b.facing == Facing::Left { -7 } else { 3 };
            rectfill(x, WALK - 14, 7, 5, hex(0xfaf7ee));
            rect(x, WALK - 14, 7, 5, hex(0x6a6470));
        }
    }
    places::before(look, &seen, t);
    places::verge(cam, t);
    // The light goes slowly, being June.
    if e > 0.0 {
        blend(Blend::Multiply);
        gradient(cam, 0, W, H, mix(!0, hex(0xf0d0c8), e), mix(!0, hex(0xb898a4), e), true);
        blend(Blend::Alpha);
        places::lit(look, &seen, e);
    }
    camera(0, 0);
    if look.white > 0.0 {
        rectfill(0, 0, W, H, al(PAPER, (look.white * 255.0) as i32));
    }
}

fn sky(cam: i32, e: f32, t: u32) {
    gradient(0, 0, W, 64, mix(hex(0x5aa4e0), hex(0x6a80c0), e), mix(hex(0xb8e0f4), hex(0xffc498), e), true);
    rectfill(0, 64, W, 40, mix(hex(0xd0ecf4), hex(0xffd0a0), e));
    // It goes over a good deal slower than you do.
    for i in 0..6 {
        let x = (i * 97 + 40 - cam / 9 + (t / 26) as i32 * (1 + i % 2)).rem_euclid(460) - 70;
        let y = 14 + (hash(i, 60) % 30) as i32;
        let c = mix(hex(0xffffff), hex(0xffd8c8), e);
        for (dx, dy, rx, ry) in [(0, 4, 26, 5), (-9, 0, 12, 7), (7, -2, 15, 9), (20, 2, 10, 5)] {
            ellipsefill(x + dx, y + dy, rx, ry, al(c, 150));
        }
    }
    // Hill Top, and the line going up it, and a tram the size of a match.
    let hx = 330 - cam / 6;
    let hill = mix(hex(0x8ab4a0), hex(0x8a7a98), e);
    ellipsefill(hx + 60, 118, 190, 66, hill);
    ellipsefill(hx - 150, 122, 170, 48, shade(hill, 108));
    for i in 0..26 {
        let k = i as f32 / 25.0;
        let x = hx - 60 + (k * 130.0) as i32;
        let y = 100 - (k * 42.0) as i32 - (sin(k * 3.0) * 4.0) as i32;
        pset(x, y, hex(0xf0ead8));
        pset(x + 1, y, hex(0xf0ead8));
        if i % 3 == 0 {
            rectfill(x - 3 + (hash(i, 61) % 16) as i32, y - 7 - (hash(i, 62) % 9) as i32, 4, 3, mix(hex(0xc8a890), hex(0xffd890), e));
        }
    }
    let k = (t as f32 / 2600.0).fract();
    rectfill(hx - 60 + (k * 130.0) as i32, 97 - (k * 42.0) as i32 - (sin(k * 3.0) * 4.0) as i32, 5, 3, hex(0x2f5a6e));
    // Swifts. They only come for the summer.
    for i in 0..5 {
        let a = t as f32 * 0.021 + i as f32 * 1.7;
        let x = 150 + (sin(a) * (70 + i * 14) as f32) as i32 - cam / 14;
        let y = 24 + (cos(a * 1.7) * 13.0) as i32 + i * 3;
        let flap = ((t / 4 + i as u32 * 3) % 5 < 2) as i32;
        line(x - 3, y - flap, x, y, hex(0x3a4258));
        line(x, y, x + 3, y - flap, hex(0x3a4258));
    }
}

fn road(cam: i32) {
    // One street, for whoever is on it: setts, the rail in them, and flags.
    rectfill(cam, FOOT, W, 14, hex(0x9a94a0));
    rectfill(cam, FOOT, W, 2, hex(0xb8b0b0));
    for x in (cam / 9 - 1)..(cam + W) / 9 + 1 {
        for (j, y) in [FOOT + 4, FOOT + 7, FOOT + 11].into_iter().enumerate() {
            let s = hash(x, j as i32 + 70);
            if s % 3 == 0 {
                rectfill(x * 9 + j as i32 * 3, y, 7, 2, shade(hex(0x9a94a0), 90 + (s / 7 % 18) as i32));
            }
        }
    }
    for y in [RAIL - 4, RAIL] {
        line(cam, y, cam + W, y, hex(0x6c6874));
        line(cam, y + 1, cam + W, y + 1, hex(0xd4d0d0));
    }
    rectfill(cam, FOOT + 14, W, 3, hex(0xd8d0c4));
    line(cam, FOOT + 16, cam + W, FOOT + 16, hex(0x8c8684));
    gradient(cam, FOOT + 17, W, H - FOOT - 17, hex(0xd0c6b8), hex(0xb0a69c), true);
    for (j, y) in [FOOT + 24, FOOT + 34, FOOT + 48, FOOT + 66].into_iter().enumerate() {
        line(cam, y, cam + W, y, hex(0xa89e94));
        let wide = 26 + j as i32 * 9;
        for i in cam / wide - 1..(cam + W) / wide + 2 {
            let x = i * wide + j as i32 * 11;
            line(x, y, x - 1, y - [7, 10, 14, 18][j], hex(0xb2a89e));
        }
    }
}
