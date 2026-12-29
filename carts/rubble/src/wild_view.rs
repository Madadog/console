//! Drawing the creatures of the open country.

use crate::art_wild::FLICKERS;
use crate::beasts::RISING;
use crate::cells::*;
use crate::game::*;
use crate::gen::*;
use crate::sim::*;
use core::f32::consts::PI;
use amigo_sdk::*;

const TONGUE: u32 = 0xD8607AFF;
const COLD: u32 = 0x60F0E0FF;

/// The light that a creature gives off.
pub(crate) fn glow_of(m: &Mob) -> Option<[f32; 3]> {
    match m.kind {
        Foe::Wisp => {
            let k = match m.act {
                Act::Wind => 1.0 + m.t as f32 * 0.012,
                Act::Strike => 0.6,
                _ => 1.0,
            };
            Some(if m.great { [0.5 * k, 0.9 * k, 1.7 * k] } else { [1.25 * k, 0.75 * k, 0.32 * k] })
        }
        Foe::Wight if m.act != Act::Hide => Some([0.25, 0.6, 0.6]),
        _ => None,
    }
}

impl Game {
    /// Which picture of a creature, how far it is stretched each way, and
    /// tilted.
    pub(crate) fn wild_pose(&self, m: &Mob, _n: usize, t: u32) -> (usize, f32, f32, f32) {
        let f = m.a.face;
        let walking = m.a.vx.abs() > 5.0 && m.a.ground;
        let stride = |long: f32| 1 + (m.walk_t / long) as usize % 2;
        let breath = math::sin(t as f32 * 0.07 + (m.pick & 7) as f32) * 0.025;
        let rise = (m.a.vy * 0.0022).clamp(-0.45, 0.45) * f;
        match m.kind {
            Foe::Wolf => match m.act {
                Act::Wind => (3, 1.0 + m.t as f32 * 0.003, 1.0 - breath * 2.0, 0.0),
                Act::Charge => (4, 1.05, 1.0, rise),
                // Over its prey.
                Act::Roam if !m.awake && m.wait > 0 => (3, 1.0, 1.0 + math::sin(t as f32 * 0.5) * 0.05, 0.12 * f),
                _ if !m.a.ground => (1, 1.0, 1.0, rise),
                _ => (if walking { stride(11.0) } else { 0 }, 1.0, 1.0 + breath, 0.0),
            },
            Foe::Boar => match m.act {
                Act::Wind => (3, 1.0, 1.0, math::sin(t as f32 * 0.9) * 0.05 + 0.08 * f),
                Act::Charge => (stride(13.0), 1.06, 0.96, 0.12 * f + rise),
                Act::Stagger => (0, 1.0, 0.92, math::sin(t as f32 * 0.2) * 0.1),
                _ => (if walking { stride(8.0) } else { 0 }, 1.0, 1.0 + breath, 0.0),
            },
            Foe::Crow => {
                if !m.awake && m.a.ground {
                    let pecks = (t / 9 + (m.pick & 31)) % 14 < 3;
                    return (if pecks { 3 } else { 2 }, 1.0, 1.0, 0.0);
                }
                let fast = if m.act == Act::Wind { 3 } else { 6 };
                (if m.act == Act::Charge { 0 } else { ((t + (m.pick & 15)) / fast % 2) as usize }, 1.0, 1.0, (m.a.vy * 0.003).clamp(-0.6, 0.6) * f)
            }
            Foe::Lurker => {
                let open = matches!(m.act, Act::Strike | Act::Hurl) || m.act == Act::Back && m.aim.1 > 4.0;
                let gulp = if m.act == Act::Wind { math::sin(t as f32 * 0.7) * 0.06 } else { breath };
                (open as usize, 1.0 + gulp, 1.0 - gulp, 0.0)
            }
            Foe::Skate => match m.act {
                Act::Charge => ((t / 6 % 3) as usize, 1.0, 1.0, (m.a.vy * 0.0032).clamp(-0.8, 0.8) * f),
                Act::Stagger => ((t / 5 % 3) as usize, 1.0, 0.9, math::sin(t as f32 * 0.6) * 0.16),
                Act::Wind => (1, 1.0, 1.0, math::sin(t as f32) * 0.06 - 0.12 * f),
                _ => (0, 1.05, 0.85, 0.0),
            },
            Foe::Wisp => {
                let k = match m.act {
                    Act::Wind => 1.0 + (m.t as f32 * 0.012).min(0.45) + math::sin(t as f32 * 1.3) * 0.05,
                    Act::Strike => 0.62 + (m.t as f32 * 0.004).min(0.3),
                    _ => 1.0 + breath * 2.0,
                };
                ((t / 5) as usize % FLICKERS as usize, k, k, (-m.a.vx * 0.004).clamp(-1.1, 1.1))
            }
            Foe::Troll => match m.act {
                // Down for the ball, and up with it.
                Act::Wind if m.pick == 1 && m.t < 22 => (0, 1.06, 0.9, 0.34 * f),
                Act::Wind => (3, 1.0, 1.0 + (m.t as f32 * 0.002).min(0.06), -0.08 * f),
                Act::Strike if m.t < 16 => (0, 1.05, 0.94, 0.26 * f),
                _ => (if walking { stride(8.0) } else { 0 }, 1.0 - breath, 1.0 + breath, 0.0),
            },
            Foe::Wight => (if walking { stride(7.0) } else { 0 }, 1.0, 1.0 + breath, 0.0),
            Foe::Deer => {
                let grazes = !m.awake && !walking && (t / 90 + (m.pick & 7)) % 5 < 3;
                match () {
                    _ if grazes => (3, 1.0, 1.0, 0.0),
                    _ if !m.a.ground => (1, 1.0, 1.0, rise),
                    _ => (if walking { stride(if m.act == Act::Back { 15.0 } else { 6.0 }) } else { 0 }, 1.0, 1.0 + breath * 0.5, 0.0),
                }
            }
            Foe::Hare => (!m.a.ground as usize, 1.0, 1.0, if m.a.ground { 0.0 } else { rise }),
            _ => {
                if m.act != Act::Back {
                    let pecks = m.a.ground && (t / 8 + (m.pick & 31)) % 12 < 2;
                    return (0, 1.0, 1.0, if pecks { 0.5 * f } else { 0.0 });
                }
                (1 + ((t + (m.pick & 7)) / 4 % 2) as usize, 1.0, 1.0, 0.0)
            }
        }
    }

    /// Over the creature, in its own colours.
    pub(crate) fn wild_arms(&self, m: &Mob, fx: f32, fy: f32, t: u32) {
        let f = m.a.face;
        match m.kind {
            Foe::Lurker if m.aim.1 > 0.0 && matches!(m.act, Act::Strike | Act::Hurl | Act::Back) => {
                let (x, y) = (fx + f * m.if_great(9.0, 5.0), m.a.y + m.if_great(5.0, 3.0));
                let (c, s) = (math::cos(m.aim.0), math::sin(m.aim.0));
                let at = |r: f32, off: f32| ((x + c * r - s * off) as i32, (y + s * r + c * off) as i32);
                let taut = m.act == Act::Hurl;
                let mut last = at(0.0, 0.0);
                for i in 1..=8 {
                    let k = i as f32 / 8.0;
                    let wave = if taut { math::sin(t as f32 * 0.9 + k * 9.0) * 0.8 } else { math::sin(k * PI) * 2.0 };
                    let to = at(m.aim.1 * k, wave);
                    line(last.0, last.1, to.0, to.1, TONGUE);
                    line(last.0, last.1 + 1, to.0, to.1 + 1, 0x9A3A56FF);
                    last = to;
                }
                circfill(last.0, last.1, 2, TONGUE);
                pset(last.0 - 1, last.1 - 1, 0xFFB0C0FF);
            }
            Foe::Troll if m.act == Act::Wind && m.pick == 1 && m.t >= 20 && m.aim.0 > 0.0 => {
                // What it dug up, held over its head.
                let up = ((m.t - 20) as f32 * 1.4).min(11.0);
                let c = |s: u8| color(m.aim.0 as Mat, s).swap_bytes() | 255;
                let (x, y) = ((fx + f * 2.0) as i32, (fy - m.if_great(31.0, 24.0) - up) as i32);
                circfill(x, y, 5, c(4));
                circfill(x - 1, y - 1, 4, c(9));
                circfill(x - 2, y - 2, 2, c(14));
            }
            Foe::Wight if m.pick != RISING => {
                let turn = |a: f32| if f < 0.0 { PI - a } else { a };
                let a = match m.act {
                    Act::Wind => -2.3,
                    Act::Strike => (m.t as f32 * 0.42 - 1.8).min(0.8),
                    _ => 1.1,
                };
                if m.great {
                    let w = &self.weapons[0];
                    let at = Xform::translate(-w.w as f32 / 2.0, 1.0 - w.h as f32).scale(1.4, 1.4).rotate(turn(a) + PI / 2.0).then_translate(fx + f * 8.0, fy - 10.0);
                    image(w).draw_xf(&at, 0xFFD890FF, 0);
                } else {
                    self.held(&self.weapons[0], fx + f * 6.0, fy - 7.0, turn(a), 0x8FC0B8FF);
                }
            }
            // What it made off with, in its beak.
            Foe::Crow if !m.load.is_empty() => {
                let (x, y) = ((fx + f * m.if_great(10.0, 7.0)) as i32, fy as i32 - if m.a.ground && !m.awake { m.if_great(11, 8) } else { m.if_great(6, 3) });
                rectfill(x - 1, y, 3, 2, GOLD);
                pset(x, y, 0xFFF6C0FF);
            }
            Foe::Boar if m.act == Act::Wind => {
                // Its breath.
                let k = (m.t % 14) as f32;
                let (x, y) = ((fx + f * (m.if_great(17.0, 11.0) + k * 0.5)) as i32, (fy - 4.0 - k * 0.3) as i32);
                circ(x, y, 1 + (k * 0.2) as i32, with_alpha(0xF0E8E0FF, (170.0 - k * 11.0) as u8));
            }
            _ => {}
        }
    }

    /// The ground in front of whoever is still halfway in it.
    pub(crate) fn cover(&self, m: &Mob) {
        let Screen::Run(run) = &self.screen else { return };
        let (x, y) = (m.a.x as i32 - 8, m.a.y as i32 - 8);
        blit_window(&run.world.grid, x, y, x, y, m.a.w + 16, m.a.h + 16);
    }

    /// What they give off: over the darkness, with blending set to `Alpha`.
    pub(crate) fn wild_portents(&self, run: &Run, m: &Mob, t: u32) {
        let (x, y) = m.a.mid();
        let f = m.a.face;
        let glow = |x: f32, y: f32, r: f32, c: u32| {
            blend(Blend::Add);
            self.halo(x, y, r, c);
            blend(Blend::Alpha);
        };
        match m.kind {
            // Eyes in the dark.
            Foe::Wolf if run.dark() && m.status.frozen == 0 => {
                let low = if m.act == Act::Wind { 3.0 } else { 0.0 };
                let (ex, ey) = if m.great { (x + f * 11.0, m.a.y + low) } else { (x + f * 8.0, m.a.y + 0.5 + low) };
                glow(ex, ey, 5.0, m.if_great(0xFF402060, 0xFFC04050));
                rectfill(ex as i32, ey as i32, 2, 1, m.if_great(0xFF6040FF, 0xFFE070FF));
            }
            Foe::Lurker if m.act == Act::Hide => {
                // Two eyes on the mud, and a ring spreading round them.
                let shut = (t + (m.pick & 63)) % 150 < 6;
                let y = m.a.y as i32 - 2;
                for d in m.if_great([-6, 5], [-4, 3]) {
                    let ex = (x + f * 2.0) as i32 + d;
                    rectfill(ex - 1, y, 4, 3, 0x6E7A3EFF);
                    rectfill(ex, y, 2, 2, if shut { 0x4A5430FF } else { 0xFFD35AFF });
                }
                let k = (t % 80) as i32;
                if k < 40 {
                    let a = with_alpha(0xE8D8A0FF, (110 - k * 5 / 2).max(0) as u8);
                    line(x as i32 - 5 - k / 4, y + 3, x as i32 - 2 - k / 4, y + 3, a);
                    line(x as i32 + 3 + k / 4, y + 3, x as i32 + 6 + k / 4, y + 3, a);
                }
            }
            Foe::Skate if m.act == Act::Hide && m.awake || m.act == Act::Wind && m.phase == 1 => {
                // A hump in the sand over it, with a fin.
                let boils = m.act == Act::Wind;
                let top = m.a.y as i32 - 3;
                let c = color(run.world.grid.mat(x as i32, top + 2), 12).swap_bytes() | 255;
                let half = m.if_great(13, 9);
                for d in 1 - half..half {
                    let k = 1.0 - (d as f32 / half as f32).powi(2);
                    let shake = if boils { (hash(t as i32 / 2, d, 5) & 3) as f32 } else { 0.0 };
                    let up = (k * 3.0 + shake) as i32;
                    rectfill(x as i32 + d, top - up, 1, up + 1, c);
                }
                if !boils {
                    let (fx, tall) = ((x - f * 2.0) as i32, m.if_great(11, 7));
                    for i in 0..m.if_great(4, 1) {
                        line(fx - f as i32 * i, top - 3, fx - f as i32 * (tall - 4), top - tall, 0x8E6432FF);
                    }
                    line(fx - f as i32 * m.if_great(4, 1), top - 3, fx - f as i32 * (tall - 4), top - tall, 0xD9A95EFF);
                }
            }
            Foe::Wisp => {
                let k = if m.act == Act::Wind { 1.0 + m.t as f32 * 0.03 } else if m.act == Act::Strike { 0.6 } else { 1.0 };
                let (k, hot, core) = m.if_great((k * 1.5, 0x3070FF60, 0xA0E8FF90), (k, 0xFF782858, 0xFFD07090));
                glow(x, y, (17.0 + math::sin(t as f32 * 0.23) * 2.0) * k, hot);
                glow(x, y, 7.0 * k, core);
                if m.act == Act::Wind {
                    let n = m.aim.0.hypot(m.aim.1).max(1.0);
                    for i in (12..120).step_by(7) {
                        let r = (i + (t % 7) as i32) as f32;
                        pset((x + m.aim.0 / n * r) as i32, (y + m.aim.1 / n * r) as i32, with_alpha(0xFFA040FF, (m.t * 6).min(200 - i) as u8));
                    }
                }
            }
            // Its wounds close.
            Foe::Troll if m.aim.1 == 0.0 && m.hp < m.max_hp => {
                for i in 0..2 {
                    let k = ((t + i * 23) % 46) as f32;
                    let (px, py) = ((x - 6.0 + (hash((t + i * 23) as i32 / 46, i as i32, 3) & 15) as f32) as i32, (y + 6.0 - k * 0.4) as i32);
                    let c = with_alpha(0x80F080FF, (220.0 - k * 4.0) as u8);
                    line(px - 1, py, px + 1, py, c);
                    line(px, py - 1, px, py + 1, c);
                }
            }
            Foe::Wight if m.act == Act::Hide => {
                // A cold light in the mound, once it is dark.
                if run.dark() && m.aim.1 > 0.0 {
                    let k = 0.6 + math::sin(t as f32 * 0.05) * 0.4;
                    glow(x, m.aim.1 - 5.0, 16.0, 0x30A09000 | (20.0 + 50.0 * k) as u32);
                }
            }
            Foe::Wight => {
                let (dy, far) = m.if_great((3, 5.0), (2, 4.0));
                glow(x + f * 1.0, m.a.y + dy as f32 + 1.5, 6.0, 0x40D0C070);
                rectfill((x + f * m.if_great(0.0, 1.0)) as i32, m.a.y as i32 + dy, 1, 1, COLD);
                rectfill((x + f * far) as i32, m.a.y as i32 + dy, 1, 1, COLD);
            }
            Foe::Crow if !m.load.is_empty() => glow(x + f * 6.0, y, 7.0, 0xFFC04060),
            _ => {}
        }
    }
}
