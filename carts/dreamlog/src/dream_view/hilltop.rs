//! What there is to see from the hill: the whole town, a long way down, and
//! the last tram coming up to you with its lights on.
//!
//! The view is a picture, painted once, that slides slower than the ground
//! does. Over it, each frame: the tram, a few lights that flicker, and the
//! drift, which covers all of it as it comes up behind you.

use super::DreamLook;
use crate::art::*;
use crate::world::*;
use lumen_sdk::math::sin;
use lumen_sdk::*;

const PW: i32 = 470;
const PH: i32 = 90;
/// Where the land stops and the sky starts, in the picture.
const FAR: i32 = 30;
/// Where the ground of the top terrace starts.
const EDGE: i32 = 96;

/// The line, from the depot on the left, round the baths, and up the hill to
/// the right: `k` 0 to 1.
fn on_the_line(k: f32) -> (f32, f32) {
    let x = 26.0 + k * 392.0;
    let bend = 9.0 * (-((k - 0.42) / 0.09) * ((k - 0.42) / 0.09)).exp();
    (x, FAR as f32 + 17.0 + 26.0 * k * k * k.sqrt() + bend - 6.0 * sin(k * 3.1))
}

fn paint() -> Pic {
    let mut p = Pic::new(PW, PH);
    let (top, low) = (hex(0x141a38), hex(0x4a5688));
    for y in 0..PH {
        for x in 0..PW {
            let c = if y < FAR {
                let k = y as f32 / FAR as f32;
                let cloud = noise(x as f32 / 38.0, y as f32 / 7.0, 13, 300);
                let c = mix(mix(top, low, k * k), hex(0x5a6490), ((cloud - 0.55) * 1.6).clamp(0.0, 0.5) * k);
                // The town, on the underside of the cloud.
                let mid = 1.0 - ((x - 190) as f32 / 210.0).abs();
                mix(c, hex(0xe09868), (mid.max(0.0) * k * k * 0.42).min(0.4))
            } else {
                let k = (y - FAR) as f32 / (PH - FAR) as f32;
                let patch = noise(x as f32 / 22.0, y as f32 / 6.0, 22, 301);
                mix(mix(hex(0x3a3c58), hex(0x161c34), (k * 2.4).min(1.0)), hex(0x2c3656), (patch - 0.4).clamp(0.0, 0.5))
            };
            p.set(x, y, shade(c, 98 + (hash(x, y) % 5) as i32));
        }
    }
    for i in 0..26 {
        let (x, y) = ((hash(i, 310) % PW as u32) as i32, (hash(i, 311) % 20) as i32);
        p.over(x, y, al(hex(0xe8f0ff), 90 + (hash(i, 312) % 120) as i32));
    }
    // Hills on the other side.
    for x in 0..PW {
        let h = (noise(x as f32 / 52.0, 0.5, 10, 302) * 8.0) as i32;
        for y in FAR - h..FAR + 2 {
            p.set(x, y, hex(0x2a3156));
        }
    }
    // Streets: strings of lights, close together far off and further apart near.
    let lights = [hex(0xffd890), hex(0xffb860), hex(0xffe8c0), hex(0xf49a50)];
    let mut y = FAR as f32 + 2.0;
    let mut row = 0;
    while y < PH as f32 - 14.0 {
        let near = (y - FAR as f32) / (PH - FAR) as f32;
        let gap = 3.0 + near * 9.0;
        let mut x = chance(row, 320) * gap;
        while x < PW as f32 {
            let i = (x * 3.0) as i32;
            // Thick in the middle of the town, then only roads.
            let town = 1.0 - ((x - 190.0) / 250.0).abs() - near * 0.5;
            let block = noise(x / 24.0, y / 5.0, 20, 303);
            if block * 0.8 + chance(i, row + 330) * 0.5 < town * 1.15 {
                let (px, py) = (x as i32, (y + sin(x * 0.03 + row as f32) * (1.0 + near * 3.0)) as i32);
                let c = lights[(hash(i, row + 340) & 3) as usize];
                let a = 150 + (hash(i, row + 341) % 105) as i32;
                p.over(px, py, al(c, a));
                if near > 0.3 && hash(i, 342) % 3 == 0 {
                    p.over(px + 1, py, al(c, a * 2 / 3));
                }
                if near > 0.2 {
                    p.over(px, py + 1, al(c, a / 4));
                }
            }
            x += gap * (0.6 + chance(i, row + 350) * 0.9);
        }
        y += 1.4 + near * 6.0;
        row += 1;
    }
    // Together they light the air over them.
    for y in 0..PH {
        for x in 0..PW {
            let d = ((x as f32 - 185.0) / 190.0).hypot((y as f32 - FAR as f32 - 6.0) / 26.0);
            if d < 1.0 {
                p.over(x, y, al(hex(0xffa860), ((1.0 - d) * 62.0) as i32));
            }
        }
    }
    let mut tower = |x: i32, y: i32, w: i32, h: i32, c: u32| {
        for j in y - h..y {
            for i in x..x + w {
                p.set(i, j, c);
            }
        }
    };
    // Yours. One window of it is lit, and it's the one you'd think.
    tower(118, 51, 9, 22, hex(0x1c2340));
    // The foundry.
    tower(282, 46, 16, 7, hex(0x1a1e36));
    tower(285, 46, 3, 20, hex(0x1a1e36));
    tower(292, 46, 3, 16, hex(0x1a1e36));
    for (x, y, c) in [(121, 36, 0xffe49a), (122, 36, 0xffe49a), (286, 25, 0xff5a48), (293, 29, 0xff5a48), (284, 43, 0xff9a50), (289, 43, 0xff9a50)] {
        p.set(x, y, hex(c));
    }
    for i in 0..9 {
        p.over(119 + i % 3 * 3, 40 + i / 3 * 3, al(hex(0x8a94c0), 90));
    }
    // The baths, on the bend, with the water lit from under.
    for j in 0..5 {
        for i in 0..18 {
            p.set(182 + i, 52 + j, if j == 0 { hex(0x24305a) } else { mix(hex(0x5ad0e0), hex(0x2a6a90), j as f32 / 5.0) });
        }
    }
    // The line, by its lamps.
    for i in 0..58 {
        let k = i as f32 / 57.0;
        let (x, y) = on_the_line(k);
        p.over(x as i32, y as i32 - 1, al(hex(0xf0f4ff), 130 + (k * 110.0) as i32));
        if k > 0.55 {
            p.over(x as i32, y as i32, al(hex(0x5a6488), 200));
            p.over(x as i32, y as i32 + 1, al(hex(0x5a6488), 140));
        }
    }
    p
}

fn picture() -> &'static Pic {
    static mut VIEW: Option<Pic> = None;
    // SAFETY: a cart is one thread, and this is painted once.
    #[allow(static_mut_refs)]
    unsafe {
        (*core::ptr::addr_of_mut!(VIEW)).get_or_insert_with(paint)
    }
}

/// How much of the view the drift has covered: none until it is on the top
/// terrace with you, and all of it when it's at your back.
fn covered(look: &DreamLook) -> f32 {
    let near = |x: f32, y: f32| (look.ellis.x - x).hypot(look.ellis.y - y);
    let up = ((230.0 - look.ellis.y) / 40.0).clamp(0.0, 1.0);
    look.it.as_ref().map_or(0.0, |it| (1.25 - near(it.body.x, it.body.y) / 130.0).clamp(0.0, 1.0) * up)
}

/// Whether any of it is on the screen.
fn in_sight(look: &DreamLook, cam: (i32, i32)) -> bool {
    look.place == 6 && cam.1 < EDGE + 6
}

/// The view, over the wall that stands for the end of the hill, and the snow
/// at its edge. Before anything that stands up.
pub fn draw(look: &DreamLook, cam: (i32, i32), t: u32) {
    if !in_sight(look, cam) {
        return;
    }
    let (x0, y0) = (cam.0 - cam.0 * 3 / 10, 8 + (cam.1 - 32) * 2 / 5);
    rectfill(cam.0, cam.1, W, (y0 - cam.1).max(0) + 1, hex(0x141a38));
    picture().draw(x0, y0);
    let hid = covered(look);
    let time = t as f32;
    // Some of them flicker.
    for i in 0..34 {
        let (x, y) = ((hash(i, 360) % PW as u32) as i32, FAR + 3 + (hash(i, 361) % 34) as i32);
        let k = 0.5 + 0.5 * sin(time * (0.02 + chance(i, 362) * 0.06) + i as f32);
        pset(x0 + x, y0 + y, al(hex(0xfff0c8), (k * 170.0) as i32));
    }
    // The tram. It takes half a minute to come up, and then it's there, at
    // your back, with its lights on.
    let k = ((t % 5600) as f32 / 1500.0).min(1.0);
    let (tx, ty) = on_the_line(0.24 + 0.6 * ease(k));
    let size = 0.5 + 1.6 * k * k;
    let (x, y) = (x0 + tx as i32, y0 + ty as i32);
    let (w, h) = ((20.0 * size) as i32, (6.0 * size) as i32);
    glow(x - w / 2, y - h / 2, (17.0 * size) as i32, hex(0xffd890), 0.42);
    rectfill(x - w, y - h - 1, w, h, hex(0x2c4a7a));
    for i in 0..5 {
        rectfill(x - w + 1 + i * (w - 1) / 5, y - h, ((w - 1) / 5 - 1).max(1), (h / 2).max(1), hex(0xffe8a8));
    }
    // Its headlamp, on the snow in front of it.
    glow_oval(x as f32 + 15.0 * size, (y - h / 2) as f32 + size, 18.0 * size, 4.0 * size, hex(0xfff0c8), 0.5);
    circfill(x, y - h / 2, 1, hex(0xffffff));

    // The drift, taking the lights one street after another, from the left.
    if hid > 0.0 {
        gradient(cam.0, cam.1, W, EDGE - cam.1, al(hex(0x7c8cb8), (hid * 90.0) as i32), al(hex(0xc4d0ea), (hid * 225.0) as i32), true);
        for i in 0..11 {
            let c = |s: i32| chance(i, s + 370);
            let across = i as f32 / 10.0;
            let k = ((hid * 1.9 - across * 0.9) * 1.1).clamp(0.0, 1.0);
            if k > 0.0 {
                let x = cam.0 as f32 - 10.0 + across * 340.0 + sin(time * 0.012 + i as f32) * 9.0;
                let y = EDGE as f32 + 6.0 - k * (10.0 + c(2) * 46.0);
                let r = 24.0 + c(3) * 16.0;
                fog(x, y, r * 1.8, r, mix(hex(0x8494c0), hex(0xd4def2), c(4) * 0.7 + 0.2), 0.7 * k);
            }
        }
    }

    // The edge: snow, a little over you, and a fence that has mostly gone.
    let crest = |x: i32| EDGE - 3 - (noise(x as f32 / 44.0, 0.5, 40, 380) * 9.0) as i32;
    for i in cam.0.div_euclid(12)..=(cam.0 + W).div_euclid(12) {
        let (x, a, b) = (i * 12, crest(i * 12), crest(i * 12 + 12));
        polyfill(&[[x, a], [x + 12, b], [x + 12, EDGE + 1], [x, EDGE + 1]], hex(0xa8b8d8));
        polyfill(&[[x, a], [x + 12, b], [x + 12, b + 3], [x, a + 3]], hex(0xe4ecfa));
        if i % 4 == 0 && hash(i, 381) % 4 != 0 {
            let lean = (hash(i, 382) % 5) as i32 - 2;
            line(x + 5, a + 4, x + 5 + lean, a - 10, hex(0x2c2c40));
            line(x + 6, a + 4, x + 6 + lean, a - 10, hex(0x2c2c40));
            if hash(i, 383) % 3 != 0 {
                line(x + 5 + lean, a - 8, x + 53, crest(x + 48) - 5, al(hex(0x2c2c40), 170));
            }
        }
    }
}

/// The light it gives. The view is far off: nothing here should darken it.
pub fn lights(look: &DreamLook, cam: (i32, i32), lamp: &mut dyn FnMut(f32, f32, u32, f32)) {
    if !in_sight(look, cam) {
        return;
    }
    for y in 0..EDGE / 16 {
        for x in cam.0 / 16 - 1..cam.0 / 16 + 22 {
            lamp(x as f32 * TS + 8.0, y as f32 * TS + 8.0, 0xffffffff, 1.0);
        }
    }
}

/// Down the cliffs, too: the town, showing between one terrace and the next.
pub fn below(look: &DreamLook, cam: (i32, i32), t: u32) {
    let deep = |x: i32, y: i32| look.map.tile(x, y) == Tile::Drop;
    let mut dots: Vec<Point> = Vec::new();
    for i in 0..420 {
        // It goes by at half the speed of the ground, being so far down.
        let x = ((hash(i, 390) & 0xfff) as i32 - cam.0 / 2).rem_euclid(W + 8) + cam.0;
        let y = ((hash(i, 391) & 0xfff) as i32 - cam.1 / 2).rem_euclid(H + 8) + cam.1;
        let (tx, ty) = (x.div_euclid(16), y.div_euclid(16));
        if !deep(tx, ty) || !deep(tx, ty - 1) || !deep(tx, ty + 1) && y.rem_euclid(16) > 4 {
            continue;
        }
        let dim = 160.0 + 60.0 * sin(t as f32 * 0.03 + i as f32);
        let c = [hex(0xffd890), hex(0xffb060), hex(0xfff0d0)][i as usize % 3];
        dots.push(Point { x, y, c: al(c, dim as i32) });
        if i % 4 == 0 {
            dots.push(Point { x: x + 1, y, c: al(c, dim as i32 / 2) });
        }
    }
    points(&dots);
}
