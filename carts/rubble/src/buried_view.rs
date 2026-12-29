//! Drawing the buried city's foes.

use crate::art_buried::TURNS;
use crate::buried::{LOAD, TWITCH};
use crate::cells::color;
use crate::game::*;
use crate::gen::*;
use crate::sim::*;
use core::f32::consts::TAU;
use amigo_sdk::*;

/// A loose cell's colour.
fn grain(c: u16) -> u32 {
    color((c >> 8) as u8, c as u8).swap_bytes() | 255
}

impl Game {
    /// Which picture of a foe, how far it is stretched each way, and tilted.
    pub(crate) fn buried_pose(&self, m: &Mob, _n: usize, t: u32) -> (usize, f32, f32, f32) {
        let stride = (m.walk_t / 9.0) as usize % 2;
        let walking = m.a.vx.abs() > 5.0 && m.a.ground;
        match m.kind {
            Foe::Scarab => {
                let up = matches!(m.act, Act::Wind | Act::Charge) || !m.a.ground;
                let shake = if m.act == Act::Wind { math::sin(t as f32 * 1.6) * 0.1 } else { 0.0 };
                (if up { 2 } else { (m.walk_t / 4.0) as usize % 2 }, 1.0, 1.0, shake)
            }
            Foe::Husk => match m.act {
                Act::Strike | Act::Hurl => (3, 1.0, 1.0, 0.0),
                // On its knees first, then up.
                Act::Back if m.t < 24 => (4, 1.1 - m.t as f32 * 0.004, 0.5 + m.t as f32 * 0.02, math::sin(t as f32 * 0.8) * 0.05),
                _ => (if walking { 1 + stride } else { 0 }, 1.0, 1.0 + math::sin(t as f32 * 0.07 + (m.pick & 7) as f32) * 0.02, math::sin(m.walk_t * 0.2) * 0.07),
            },
            _ => {
                let full = m.load.len() * 3 > LOAD;
                let (fast, sx, sy) = match m.act {
                    Act::Wind if m.pick == 1 => (2, 1.15, 0.9),
                    Act::Wind => (2, 0.85, 1.1),
                    Act::Charge => (2, 1.0, 0.95),
                    Act::Stagger => (9, 0.9, 0.6),
                    _ => (3, 1.0, 1.0),
                };
                ((t / fast) as usize % TURNS + if full { TURNS } else { 0 }, sx, sy, m.a.vx * 0.0025)
            }
        }
    }

    /// Over the foe, in its own colours.
    pub(crate) fn buried_arms(&self, m: &Mob, fx: f32, fy: f32, t: u32) {
        match m.kind {
            Foe::Husk => {
                // A loose end of linen trails behind.
                let f = m.a.face;
                let (mut x, mut y) = (fx - f * 3.0 * m.reach(), fy - 9.0 * m.reach());
                for i in 1..7 {
                    let (nx, ny) = (x - f * 0.9 - m.a.vx * 0.012, y + 0.5 + math::sin(t as f32 * 0.13 - i as f32 * 0.8) * 0.9);
                    line(x as i32, y as i32, nx as i32, ny as i32, if i % 3 == 0 { 0xA79F88FF } else { 0xD8CEB0FF });
                    (x, y) = (nx, ny);
                }
            }
            // What it holds goes round and round it.
            Foe::Dervish if !m.load.is_empty() => {
                let n = (m.load.len() / 2).max(1);
                let tight = if m.act == Act::Wind { 1.0 - (m.t as f32 * 0.012).min(0.4) } else { 1.0 };
                for i in 0..n {
                    let up = (i * 7 % 19) as f32 / 19.0;
                    let a = t as f32 * if m.act == Act::Wind { 0.5 } else { 0.28 } + i as f32 * 2.4;
                    let size = m.size * m.reach();
                    let r = (3.0 + up * 9.0) * size * tight;
                    let (x, y) = (fx + math::cos(a) * r, fy - 1.0 - up * 18.0 * size + math::sin(a) * 1.5);
                    pset(x as i32, y as i32, with_alpha(grain(m.load[i * 2 % m.load.len()]), if math::sin(a) > 0.0 { 255 } else { 110 }));
                }
                if m.act == Act::Wind && m.pick == 1 {
                    // A lump, pressed together in front of it.
                    let k = (m.t as f32 * 0.12).min(4.0);
                    let (x, y) = ((fx + m.a.face * 11.0) as i32, fy as i32 - 13);
                    circfill(x, y, k as i32, 0xB98E54FF);
                    circfill(x - 1, y - 1, (k * 0.5) as i32, 0xE2BE7CFF);
                }
            }
            _ => {}
        }
    }

    /// What they give off: over the darkness, with blending set to `Alpha`.
    pub(crate) fn buried_portents(&self, run: &Run, m: &Mob, t: u32) {
        if m.act == Act::Hide {
            return;
        }
        let (x, y) = m.a.mid();
        let f = m.a.face;
        match m.kind {
            // A glint on the shell.
            Foe::Scarab => pset((x - f) as i32, m.a.y as i32, if t / 5 % 7 == m.pick % 7 { 0xE8FFFFFF } else { 0x6FC4BEA0 }),
            Foe::Husk => {
                let up = if m.act == Act::Back && m.t < 24 { 4.0 } else { 0.0 };
                blend(Blend::Add);
                self.halo(x + f * 1.5, m.a.y + m.if_great(4.5, 2.5) + up, m.if_great(6.0, 4.0), 0xFFC04070);
                blend(Blend::Alpha);
                if m.act == Act::Hurl {
                    // Its wrappings around whoever it holds.
                    let (px, py) = run.p.a.mid();
                    for i in 0..3 {
                        let (x0, y0) = (x + f * 7.0, m.a.y + 6.0 + i as f32 * 2.0);
                        let (x1, y1) = (px, py - 4.0 + i as f32 * 4.0);
                        let sag = math::sin(t as f32 * 0.3 + i as f32) * 2.0;
                        let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0 + sag);
                        line(x0 as i32, y0 as i32, mx as i32, my as i32, 0xD8CEB0FF);
                        line(mx as i32, my as i32, x1 as i32, y1 as i32, 0xA79F88FF);
                        line(px as i32 - 5, y1 as i32 + 1, px as i32 + 5, y1 as i32 - 1, 0xE8E0C8FF);
                    }
                }
            }
            Foe::Dervish if m.act == Act::Wind => {
                // Which way it will blow, or rush.
                let (px, py) = run.p.a.mid();
                let n = (px - x).hypot(py - y).max(1.0);
                let (c, s) = if m.pick == 2 { (f, 0.0) } else { ((px - x) / n, (py - y) / n) };
                let far = if m.pick == 2 { 46 } else { 80 };
                for i in 0..14 {
                    let r = hash(i, m.pick as i32, 3);
                    let along = (r as f32 / 64.0 + t as f32 * 2.0) % far as f32;
                    let across = ((r >> 9 & 63) as f32 / 31.5 - 1.0) * if m.pick == 0 { 3.0 + along * 0.2 } else { 3.0 };
                    let a = (m.t * 6).min(170) as f32 * (1.0 - along / far as f32);
                    pset((x + c * along - s * across) as i32, (y + s * along + c * across) as i32, with_alpha(0xF0D090FF, a as u8));
                }
            }
            _ => {}
        }
    }

    /// Heaps that are about to get up: an eye opens in them.
    pub(crate) fn heaps(&self, run: &Run, t: u32) {
        for h in run.hunt.heaps.iter().filter(|h| h.t < TWITCH) {
            let k = 1.0 - h.t as f32 / TWITCH as f32;
            blend(Blend::Add);
            self.halo(h.x, h.y - 2.0, 5.0 + 6.0 * k + math::sin(t as f32 * TAU / 16.0), 0xFFB04000 | (40.0 + 110.0 * k) as u32);
            blend(Blend::Alpha);
            pset(h.x as i32, h.y as i32 - 2, 0xFFE88AFF);
        }
    }
}
