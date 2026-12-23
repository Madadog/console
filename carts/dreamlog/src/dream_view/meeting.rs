//! Seen near, and unhunting: who it was, half-length, with their hands full.

use super::presence::who;
use crate::art::*;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

/// `k` 0 to 1 brings it in. The text box goes over the bottom of it.
pub fn draw_meeting(place: usize, k: f32, t: u32) {
    if place == 0 || k <= 0.0 {
        return;
    }
    let k = ease(k);
    rectfill(0, 0, W, H, al(hex(0x08070e), (k * 226.0) as i32));
    full_size();
    if k >= 1.0 {
        backdrop(place).draw(0, 0);
    } else {
        backdrop(place).draw_tint(0.0, 0.0, al(!0, (k * 255.0) as i32));
    }
    behind(place, k, t);
    let (pic, edge) = half_length(who(place));
    let (x, y) = ((W - HALF_W) as f32 / 2.0, 12.0 + (1.0 - k) * 10.0 + (sin(t as f32 * 0.035) * 0.8 + 0.5).floor());
    if k >= 1.0 {
        pic.draw(x as i32, y as i32);
    } else {
        pic.draw_tint(x, y, al(!0, (k * 255.0) as i32));
    }
    edge.draw_tint(x, y, al(!0, (k * 200.0) as i32));
    if place == 6 {
        snow(k, t);
    }
}

/// The dark, and what light there is in it. A whole screen, so it is painted
/// once and kept.
fn backdrop(place: usize) -> &'static Pic {
    static mut LAST: (usize, Option<Pic>) = (0, None);
    // SAFETY: a cart is one thread, and this is replaced only here.
    #[allow(static_mut_refs)]
    let last = unsafe { &mut *core::ptr::addr_of_mut!(LAST) };
    if last.0 != place || last.1.is_none() {
        let warm = mix(ACCENT[place], hex(0xffe8c8), 0.4);
        // The light is where the lamp is, if there is one.
        let (lx, ly) = [(160.0, 72.0), (160.0, 72.0), (160.0, 66.0), (92.0, 62.0), (160.0, 80.0), (246.0, 84.0), (160.0, 60.0)][place.min(6)];
        let mut p = Pic::new(W, H);
        for y in 0..H {
            for x in 0..W {
                let (u, v) = (x as f32, y as f32);
                let near = |cx: f32, cy: f32, r: f32| (1.0 - ((u - cx) / (r * 1.6)).hypot((v - cy) / r)).max(0.0);
                let k = near(160.0, 72.0, 104.0) * 0.3 + near(lx, ly, 70.0) * 0.36;
                // Pencil hatching where it falls off, as on the page.
                let hatch = (x + y) % 4 == 0 && k < 0.2;
                let k = k + (chance(x, y) - 0.5) * 0.025 - if hatch { 0.02 } else { 0.0 };
                p.set(x, y, mix(hex(0x08070e), warm, k));
            }
        }
        *last = (place, Some(p));
    }
    last.1.as_ref().unwrap()
}

/// A few lines of where you are.
fn behind(place: usize, k: f32, t: u32) {
    let c = al(LEAD, (k * 70.0) as i32);
    match place {
        1 => {
            for i in 0..5 {
                let x = 28 + i * 13;
                line(x, 128, 54, 30, c);
            }
            // Newly dug.
            for i in 0..6 {
                scrawl(196, 100 + i * 5, 310, 104 + i * 5, c, i * 5);
            }
        }
        2 => {
            // The doors, held.
            for x in [40, 86, 236, 282] {
                scrawl(x, 8, x, 130, c, x);
            }
            scrawl(30, 12, 292, 12, c, 4);
        }
        3 => {
            for i in 0..4 {
                scrawl(12, 26 + i * 26, 308, 26 + i * 26, c, i * 3);
                for j in 0..36 {
                    let h = hash(j, i + 60);
                    if h % 7 != 0 && !(110..210).contains(&(14 + j * 8)) {
                        let tall = 10 + (h % 9) as i32;
                        line(14 + j * 8, 25 + i * 26 - tall, 14 + j * 8, 25 + i * 26, c);
                    }
                }
            }
        }
        4 => {
            for i in 0..7 {
                let y = 84 + i * 8;
                let o = (sin(t as f32 * 0.03 + i as f32) * 8.0) as i32;
                line(20 + o, y, 110 + o, y, al(hex(0x7ae0ea), (k * 60.0) as i32));
                line(212 - o, y, 304 - o, y, al(hex(0x7ae0ea), (k * 60.0) as i32));
            }
        }
        5 => {
            for i in 0..4 {
                scrawl(218, 40 + i * 24, 306, 40 + i * 24, c, i * 3);
            }
        }
        _ => {
            // Where it had been coming from.
            for i in 0..14 {
                let a = t as f32 * 0.01 + i as f32;
                circ(30 + i * 20 + (cos(a) * 6.0) as i32, 46 + (hash(i, 8) % 50) as i32, 14 + (hash(i, 9) % 14) as i32, al(LEAD, (k * 34.0) as i32));
            }
        }
    }
}

fn snow(k: f32, t: u32) {
    for i in 0..70 {
        let x = ((hash(i, 1) & 0xffff) as i32 + t as i32 * (1 + i % 3) / 3).rem_euclid(W);
        let y = ((hash(i, 2) & 0xffff) as i32 + t as i32 * (1 + i % 3) / 2).rem_euclid(H);
        pset(x, y, al(hex(0xf0f6ff), (k * (70.0 + (i % 3) as f32 * 60.0)) as i32));
    }
}
