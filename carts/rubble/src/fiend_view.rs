//! Drawing those who live below the Hollow King: how they stand, what they
//! hold, and what they are about to do.

use crate::fiends::*;
use crate::game::*;
use crate::gen::*;
use crate::sim::*;
use amigo_sdk::*;
use core::f32::consts::{FRAC_PI_2, PI};

// Places in `Game::gear`.
const CLEAVER: usize = 6;
const LANTERN: usize = 7;

impl Game {
    /// Which picture of a foe, how far it is stretched each way, and tilted.
    pub(crate) fn fiend_pose(&self, m: &Mob, t: u32) -> (usize, f32, f32, f32) {
        let walking = m.a.vx.abs() > 8.0 && m.a.ground;
        let stride = if walking { 1 + (m.walk_t / 9.0) as usize % 2 } else { 0 };
        let breath = math::sin(t as f32 * 0.07 + (m.pick & 7) as f32) * 0.02;
        match m.kind {
            Foe::Gazer => {
                let frame = match m.act {
                    Act::Wind | Act::Hurl => 2,
                    Act::Stagger => 3,
                    _ => (t / 18 % 2) as usize,
                };
                let shake = if m.act == Act::Hurl { math::sin(t as f32 * 1.7) * 0.05 } else { 0.0 };
                (frame, 1.0 + breath + shake, 1.0 - breath + shake, m.a.vx * 0.003)
            }
            Foe::Gravecaller => {
                // It narrows to nothing where it goes, and widens where it comes.
                let k = if m.act == Act::Back { ((m.t - FADES) as f32 / FADES as f32).abs().clamp(0.08, 1.0) } else { 1.0 };
                (stride % 2, k, 2.0 - k + breath, 0.0)
            }
            Foe::Juggernaut => {
                let low = if m.act == Act::Wind && m.pick != 0 { 0.08 } else { 0.0 };
                (if m.act == Act::Charge { 1 + (m.walk_t / 12.0) as usize % 2 } else { stride }, 1.0 + low + breath, 1.0 - low - breath, low * m.a.face)
            }
            // Crouched to leap, or stretched out in the air.
            Foe::Reaver if m.pick > 2 && m.act == Act::Wind => (0, 1.12, 0.84, 0.0),
            Foe::Reaver if !m.a.ground => (1, 0.94, 1.08, 0.0),
            _ => (stride, 1.0 - breath, 1.0 + breath, 0.0),
        }
    }

    pub(crate) fn fiend_arms(&self, m: &Mob, fx: f32, fy: f32, t: u32) {
        let f = m.a.face;
        let turn = |a: f32| if f < 0.0 { PI - a } else { a };
        let tint = if m.status.frozen > 0 { 0x90D0FFFF } else { WHITE_TINT };
        match m.kind {
            Foe::Reaver => {
                let blow = m.act == Act::Strike;
                // Down, back up, and then all the way over.
                let a = match m.act {
                    Act::Wind if m.pick == 1 => 1.0,
                    Act::Wind => -2.5,
                    Act::Charge => -2.3 + (m.t as f32 * 0.03).min(0.6),
                    Act::Strike if m.pick == 1 => 0.9 - (m.t as f32 * 0.5).min(2.6),
                    Act::Strike => -2.2 + (m.t as f32 * 0.6).min(2.9),
                    Act::Stagger => 1.1,
                    _ => -1.0,
                };
                let w = &self.gear[CLEAVER];
                let (hx, hy) = (fx + f * 6.0, fy - 9.0);
                let at = Xform::translate(-w.w as f32 / 2.0, 1.0 - w.h as f32).scale(f * 1.15, 1.15).rotate(turn(a) + FRAC_PI_2).then_translate(hx, hy);
                image(w).draw_xf(&at, tint, 0);
                if blow && m.t < 10 {
                    let s = Swing { t: 0, angle: turn(-0.3), side: if m.pick == 1 { -f } else { f }, combo: 0, id: 0 };
                    self.trail(if m.pick == 2 { 27.0 } else { 21.0 }, 1.6, 0xFF6048C0, &s, (fx + f * 4.0, fy - 10.0), (m.t as f32 * 0.22 - 0.8).min(1.0));
                }
            }
            Foe::Gravecaller => {
                let up = if m.act == Act::Wind { 6.0 } else { 0.0 };
                let w = &self.gear[LANTERN];
                let at = Xform::translate(-w.w as f32 / 2.0, -w.h as f32).rotate(f * 0.12).then_translate(fx + f * 6.0, fy - up);
                if m.act != Act::Back {
                    image(w).draw_xf(&at, tint, 0);
                }
            }
            Foe::Juggernaut if m.act == Act::Charge => {
                // The air piles up in front of it.
                for i in 0..3 {
                    let x = fx + f * (17.0 + 2.0 * i as f32);
                    let y = fy - 20.0 + (hash((t / 2) as i32, i, 5) % 14) as f32;
                    line(x as i32, y as i32, (x - f * 7.0) as i32, y as i32, 0xE8D8C080);
                }
            }
            _ => {}
        }
    }

    /// What glows, and what gives them away: over the darkness.
    pub(crate) fn fiend_portents(&self, run: &Run, m: &Mob, t: u32) {
        let ((x, y), feet) = (m.a.mid(), m.a.y + m.a.h as f32);
        let f = m.a.face;
        match m.kind {
            Foe::Gazer => {
                blend(Blend::Add);
                match m.act {
                    Act::Wind => {
                        // Where it will stare: red while it follows, white once
                        // it has made up its mind.
                        let (c, s) = (math::cos(m.aim.0), math::sin(m.aim.0));
                        let locked = m.t >= LOCKS;
                        let k = (m.t as f32 / AIMS as f32).min(1.0);
                        self.halo(x + f * 3.0, y - 2.0, 5.0 + 9.0 * k, 0xFF703090);
                        let tint = if locked { 0xFFF0C0C0 } else { 0xFF503080 };
                        for i in (10..200).step_by(if locked { 2 } else { 5 }) {
                            let r = (i as u32 + t % 5) as f32;
                            let (ax, ay) = (x + c * r, y + s * r);
                            let mat = run.world.grid.mat(ax as i32, ay as i32);
                            if crate::cells::info(mat).kind == crate::cells::Kind::Solid && !crate::cells::is_platform(mat) {
                                break;
                            }
                            pset(ax as i32, ay as i32, tint);
                        }
                    }
                    Act::Stagger => {}
                    _ => self.halo(x + f * 3.0, y - 2.0, 6.0, 0xFF602840),
                }
            }
            Foe::Gravecaller => {
                blend(Blend::Add);
                let k = if m.act == Act::Wind { m.t as f32 * 0.35 } else { 0.0 };
                let lift = if m.act == Act::Wind { 6.0 } else { 0.0 };
                if m.act != Act::Back {
                    self.halo(x + f * 7.0, feet - 17.0 - lift, 7.0 + k + math::sin(t as f32 * 0.15), if m.pick == CALL { 0x60FF8070 } else { 0xC070FF70 });
                } else {
                    self.halo(x, y, 16.0, 0x5030A080);
                }
                if m.act == Act::Wind && m.pick == CALL {
                    // The floor stirs where they will come up.
                    blend(Blend::Alpha);
                    for i in 0..9 {
                        let r = hash(t as i32 / 3, i, 21);
                        let side = [22.0, 44.0, -20.0][i as usize % 3] * f;
                        pset((x + side) as i32 + (r % 11) as i32 - 5, feet as i32 - 1 - (r >> 8 & 7) as i32, 0x90D0A0FF);
                    }
                }
            }
            Foe::Juggernaut => {
                // Its back glows: that is the side to be on.
                blend(Blend::Add);
                let k = if m.act == Act::Stagger { 1.6 } else { 1.0 } + 0.15 * math::sin(t as f32 * 0.11);
                self.halo(x - f * 9.0, feet - 18.0, 9.0 * k, 0xFF702850);
            }
            Foe::Reaver if m.act == Act::Wind => {
                blend(Blend::Add);
                self.halo(x + f * 2.0, m.a.y + 4.0, 6.0, 0xFF302870);
            }
            Foe::Stalker if m.veiled() => {
                // Two eyes now and then, and dust where it treads.
                blend(Blend::Alpha);
                if (t + (m.pick & 63)) % 70 < 9 {
                    let (ex, ey) = ((x + f) as i32, m.a.y as i32 + 3);
                    pset(ex, ey, 0xC4F6EAFF);
                    pset(ex + 2 * f as i32, ey, 0xC4F6EAFF);
                }
                if m.a.ground && m.a.vx.abs() > 12.0 {
                    for i in 0..2 {
                        let r = hash((t / 4) as i32, i, 23);
                        pset(x as i32 - f as i32 * (r % 9) as i32, feet as i32 - 1 - (r >> 5 & 3) as i32, 0xB0A898C0);
                    }
                }
            }
            _ => {}
        }
        blend(Blend::Alpha);
    }

    /// A stare on its way: white inside, and red around it.
    pub(crate) fn draw_stare(&self, (x, y): (f32, f32), (tx, ty): (f32, f32)) {
        let (dx, dy) = (tx - x, ty - y);
        let long = dx.hypot(dy).max(1.0);
        let (nx, ny) = (-dy / long, dx / long);
        let wild = math::sin(self.t as f32 * 0.9) * 0.7;
        for (w, c) in [(3.4 + wild, 0xFF401850), (2.0, 0xFF803090), (0.8, 0xFFF4D0FF)] {
            let at = |x: f32, y: f32, w: f32| ((x + nx * w) as i32, (y + ny * w) as i32);
            let (a, b, d, e) = (at(x, y, w), at(x, y, -w), at(tx, ty, w), at(tx, ty, -w));
            trifill(a.0, a.1, b.0, b.1, d.0, d.1, c);
            trifill(b.0, b.1, e.0, e.1, d.0, d.1, c);
        }
        self.halo(x, y, 11.0, 0xFFB06090);
        self.halo(tx, ty, 9.0 + wild * 2.0, 0xFFA050B0);
        for i in 0..4 {
            let r = hash(self.t as i32, i, 27);
            pset(tx as i32 + (r % 15) as i32 - 7, ty as i32 + (r >> 6) as i32 % 15 - 7, 0xFFD080FF);
        }
    }
}
