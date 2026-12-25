//! Drawing the glutton, the worm and the engine.

use crate::art::Pic;
use crate::engine::*;
use crate::engine::{HEAD, VENT};
use crate::game::*;
use crate::gen::*;
use crate::glutton::*;
use crate::sim::*;
use crate::worm::{DIVE, LEAP, QUAKE};
use lumen_sdk::*;

impl Game {
    /// Which picture of a boss, how far it is stretched each way, and tilted.
    pub(crate) fn boss_pose(&self, m: &Mob, _n: usize, t: u32) -> (usize, f32, f32, f32) {
        match m.kind {
            Foe::Glutton => self.glutton_pose(m, t),
            _ => {
                // It strains at its bolts.
                let hard = m.act == Act::Stagger || m.act == Act::Wind && m.pick == VENT || m.act == Act::Hurl;
                let s = math::sin(t as f32 * if hard { 1.1 } else { 0.2 }) * if hard { 0.02 } else { 0.008 };
                (if m.act == Act::Stagger { 2 } else { m.gapes() as usize }, 1.0 - s, 1.0 + s, 0.0)
            }
        }
    }

    /// Over the boss, in its own colours.
    pub(crate) fn boss_arms(&self, m: &Mob, fx: f32, fy: f32, t: u32) {
        if m.kind == Foe::Glutton && m.act == Act::Hurl && m.pick == GULP {
            self.suction(m, fx, fy, t);
        }
        if m.kind == Foe::Engine && m.ram() > 0.0 {
            // The rams at its feet.
            let out = m.ram() as i32;
            for side in [-1, 1] {
                let from = fx as i32 + side * 28;
                let left = from.min(from + side * out);
                rectfill(left, fy as i32 - 13, out, 5, 0x98A6B4FF);
                rectfill(left, fy as i32 - 10, out, 2, 0x343A46FF);
                rectfill(from + side * out - 3, fy as i32 - 17, 6, 14, 0x596472FF);
                rect(from + side * out - 3, fy as i32 - 17, 6, 14, 0x16181EFF);
            }
        }
    }

    /// What they give off: over the darkness, with blending set to `Alpha`.
    pub(crate) fn boss_portents(&self, run: &Run, m: &Mob, t: u32) {
        if m.kind == Foe::Worm && !m.link() {
            self.worm_signs(run, m, t);
        }
        if m.kind == Foe::Engine {
            self.engine_signs(run, m, t);
        }
        if m.kind == Foe::Glutton {
            self.belly(run, m, t);
            if matches!(m.act, Act::Wind | Act::Charge) && m.pick == FLOP {
                self.mark(run, if m.act == Act::Charge { m.aim.0 } else { run.p.a.mid().0 }, m, 22, t);
            }
        }
    }

    /// What is drawn before the foes: what the engine has built, and all of a
    /// worm, which turns every way.
    pub(crate) fn draw_boss_works(&self, run: &Run) {
        self.draw_plant(run);
        let pics = &self.foes[Foe::Worm as usize];
        let most = run.mobs.iter().filter(|m| m.link()).map(|m| m.pick).max().unwrap_or(0);
        // From the end of it, so that each lies over the one behind.
        for k in (0..=most).rev() {
            let Some(m) = run.mobs.iter().find(|m| m.link() && m.pick == k) else { continue };
            let p = &pics[if m.leap.is_some() { 4 } else { 2 + (k % 2) as usize }];
            let tint = if m.status.frozen > 0 { 0x90D0FFFF } else { WHITE_TINT };
            self.turned(p, m, m.aim.1.atan2(m.aim.0), tint);
        }
        if let Some(m) = run.mobs.iter().find(|m| m.kind == Foe::Worm && !m.link()) {
            let tint = if m.status.frozen > 0 { 0x90D0FFFF } else { WHITE_TINT };
            self.turned(&pics[m.agape() as usize], m, run.hunt.worm.dir, tint);
        }
    }

    /// Draws a picture that faces right turned to face `dir`, belly down.
    fn turned(&self, p: &Pic, m: &Mob, dir: f32, tint: u32) {
        let (x, y) = m.a.mid();
        let flip = if math::cos(dir) < 0.0 { -1.0 } else { 1.0 };
        let at = Xform::translate(-p.w as f32 / 2.0, -p.h as f32 / 2.0).scale(m.size, m.size * flip).rotate(dir).then_translate(x, y);
        image(p).draw_xf(&at, tint, 0);
        if m.flash > 0 || m.act == Act::Wind && self.t / 4 % 2 == 0 {
            blend(Blend::Add);
            image(p).draw_xf(&at, if m.flash > 0 { WHITE_TINT } else { 0xFF805060 }, 0);
            blend(Blend::Alpha);
        }
    }

    // ------------------------------------------------------------------ worm

    /// Where it will come out, and where it will come down.
    fn worm_signs(&self, run: &Run, m: &Mob, t: u32) {
        let (x, y) = (m.aim.0, m.aim.1);
        if m.act == Act::Wind && m.pick != QUAKE {
            for i in 0..12 {
                let r = hash(t as i32 / 3, i, 9);
                let up = (r >> 8 & 7) as f32 * (0.4 + m.t as f32 * 0.02);
                pset(x as i32 + (r % 27) as i32 - 13, (y + if run.hunt.worm.up { up } else { -up }) as i32, 0xB0A890FF);
            }
            if t / 3 % 2 == 0 {
                line(x as i32 - 12, y as i32, x as i32 + 12, y as i32, 0xFF5040C0);
            }
        }
        let falling = m.act == Act::Charge && m.pick == LEAP || matches!(m.act, Act::Wind | Act::Charge) && m.pick == DIVE;
        if falling {
            self.mark(run, x, m, 14, t);
        }
        if m.agape() {
            // Something glows down there.
            let (hx, hy) = m.a.mid();
            let (c, s) = (math::cos(run.hunt.worm.dir), math::sin(run.hunt.worm.dir));
            blend(Blend::Add);
            self.halo(hx + c * 8.0, hy + s * 8.0, 13.0 + math::sin(t as f32 * 0.3) * 2.0, 0xFF504050);
            blend(Blend::Alpha);
        }
    }

    /// Where someone means to come down.
    fn mark(&self, run: &Run, x: f32, m: &Mob, half: i32, t: u32) {
        let y = run.hunt.nav.spot(x, m.a.y + m.a.h as f32 - 2.0).map_or(m.a.y as i32 + m.a.h, |s| s.y);
        if t / 3 % 2 == 0 {
            line(x as i32 - half, y, x as i32 + half, y, 0xFF5040C0);
        }
    }

    // ---------------------------------------------------------------- engine

    /// The works behind the engine, and its arms.
    fn draw_plant(&self, run: &Run) {
        let plant = &run.hunt.plant;
        let Some((x, y)) = plant.middle() else { return };
        let pics = &self.foes[Foe::Engine as usize];
        let boss = run.mobs.iter().find(|m| m.kind == Foe::Engine);
        // Everything stops with it, and in ice.
        let on = boss.is_some_and(|m| m.awake && m.status.frozen == 0);
        let t = if on { self.t as f32 * 0.03 } else { 0.0 };
        let top = plant.arms.first().map_or(y - 80, |a| a.top) - 14;
        for (dx, dy, k, turn) in [(-34.0, -62.0, 1.0, 1.0), (0.0, -86.0, 0.8, -1.25), (31.0, -66.0, 0.9, 1.1)] {
            let at = Xform::translate(-16.5, -16.5).scale(k, k).rotate(t * turn).then_translate(x as f32 + dx, y as f32 + dy);
            image(&pics[4]).draw_xf(&at, 0x9088A0FF, 0);
        }
        for (dx, w, dark, light) in [(-21, 8, 0x343A46FF, 0x596472FF), (13, 8, 0x343A46FF, 0x596472FF), (-3, 6, 0x7C3C26FF, 0xC06A44FF)] {
            rectfill(x + dx, top, w, y - 50 - top, dark);
            rectfill(x + dx + 2, top, 2, y - 50 - top, light);
            for i in 0..4 {
                rectfill(x + dx - 1, top + 6 + i * 22, w + 2, 3, light);
            }
        }
        for a in &plant.arms {
            let (foot, head) = (a.foot(), 14);
            let shake = if matches!(a.act, Press::Warn(_) | Press::Jam(_)) { (self.t / 2 % 2) as i32 * 2 - 1 } else { 0 };
            // Thinner towards the end, like a telescope.
            for (w, from, c, light) in [(4, a.top - head, 0x596472FF, 0x98A6B4FF), (7, a.top - head, 0x343A46FF, 0x596472FF)] {
                let end = if w == 4 { foot - head } else { (foot - head).min(a.top + (foot - a.top) / 2) };
                rectfill(a.x - w / 2, from, w, end - from, c);
                rectfill(a.x - w / 2 + 1, from, 1, end - from, light);
            }
            image(&pics[3]).draw(a.x - 8 + shake, foot - head, 0);
        }
    }

    /// Lanes that are about to be struck, flames, the needle on its dial and
    /// the light of its core.
    fn engine_signs(&self, run: &Run, m: &Mob, t: u32) {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        let plant = &run.hunt.plant;
        for a in &plant.arms {
            match a.act {
                Press::Warn(left) => {
                    // Its lane, down to where it will stop.
                    let near = 1.0 - (left as f32 / 60.0).min(1.0);
                    let c = with_alpha(0xFF5040FF, (20.0 + near * 60.0) as u8);
                    rectfill(a.x - HEAD.0, a.foot(), 2 * HEAD.0, a.low - a.foot(), c);
                    if t / if left < 16 { 2 } else { 5 } % 2 == 0 {
                        line(a.x - HEAD.0, a.low - 1, a.x + HEAD.0 - 1, a.low - 1, 0xFF5040FF);
                        line(a.x - HEAD.0, a.low, a.x + HEAD.0 - 1, a.low, 0xFF5040FF);
                    }
                }
                Press::Jam(_) if t / 3 % 2 == 0 => rect(a.x - HEAD.0, a.foot() - 14, 17, 14, 0xFFE080FF),
                _ => {}
            }
        }
        blend(Blend::Add);
        for &(jx, left) in &plant.jets {
            let (jx, y) = (jx as f32, plant.floor as f32);
            if left > 0 {
                // It glows, and spits.
                let k = 1.0 - (left as f32 / 50.0).min(1.0);
                self.halo(jx, y, 5.0 + k * 9.0, with_alpha(0xFF8030FF, (90.0 + k * 130.0) as u8));
                let r = hash(t as i32 / 2, jx as i32, 3);
                pset(jx as i32 + (r % 5) as i32 - 2, (y - 1.0 - (r >> 5 & 7) as f32 * (0.4 + k)) as i32, 0xFFC060FF);
            } else if left < 0 {
                let tall = FLAME as f32 * (-left as f32 / 8.0).min(1.0);
                self.halo(jx, y - 3.0, 14.0, 0xFF9030B0);
                self.halo(jx, y - tall * 0.5, 15.0, 0xE0601870);
                // Tongues that lick up, the middle ones the highest.
                for dx in -5..=5i32 {
                    let r = (hash(t as i32 / 2, dx, jx as u32) & 255) as f32 / 255.0;
                    let up = tall * (1.0 - (dx * dx) as f32 / 34.0) * (0.55 + 0.5 * r);
                    let px = jx as i32 + dx;
                    line(px, y as i32 - 1, px, (y - up) as i32, 0xC0401860);
                    if dx.abs() < 4 {
                        line(px, y as i32 - 1, px, (y - up * 0.72) as i32, 0xE0902890);
                    }
                    if dx.abs() < 2 {
                        line(px, y as i32 - 1, px, (y - up * 0.45) as i32, 0xFFE0A0C0);
                    }
                }
            }
        }
        if m.gapes() {
            let s = math::sin(t as f32 * 0.3) * 3.0;
            self.halo(x, feet - 25.0, 24.0 + s, 0xFFB05090);
            self.halo(x, feet - 25.0, 12.0 + s, 0xFFF0C0C0);
        }
        if m.pick == SPARK && matches!(m.act, Act::Wind | Act::Hurl) {
            // Sparks round the coil on its head.
            let y = feet - 60.0;
            self.halo(x, y, 9.0 + (m.t as f32 * 0.12).min(10.0), 0x90C0FFA0);
            for i in 0..4 {
                let a = (hash(t as i32 / 2, i, 11) & 255) as f32 * 0.0246;
                let (c, s) = (math::cos(a), math::sin(a));
                line((x + c * 3.0) as i32, (y + s * 3.0) as i32, (x + c * 8.0 - s * 3.0) as i32, (y + s * 8.0 + c * 3.0) as i32, 0xC0E0FFFF);
                line((x + c * 8.0 - s * 3.0) as i32, (y + s * 8.0 + c * 3.0) as i32, (x + c * 14.0) as i32, (y + s * 14.0) as i32, 0xC0E0FFFF);
            }
        }
        blend(Blend::Alpha);
        if m.act != Act::Stagger {
            // The needle: in the red, it has to let off steam.
            let full = if m.pick == VENT && m.act == Act::Wind { 1.15 } else if m.gapes() { 0.0 } else { plant.pressure() };
            let a = -2.4 + full * 2.0 + math::sin(t as f32 * 0.9) * 0.05;
            line(x as i32, feet as i32 - 46, (x + math::cos(a) * 3.6) as i32, (feet - 46.0 + math::sin(a) * 3.6) as i32, 0x20140CFF);
        }
    }

    // --------------------------------------------------------------- glutton

    fn glutton_pose(&self, m: &Mob, t: u32) -> (usize, f32, f32, f32) {
        let s = |k: f32, a: f32| math::sin(t as f32 * k) * a;
        let (frame, wide) = match m.act {
            Act::Stagger => (3, 1.12 + s(0.2, 0.04)),
            Act::Wind if m.pick == GULP => (1, 0.92 + s(0.8, 0.03)),
            // Pressed flat, to push off.
            Act::Wind if m.pick == FLOP || m.pick == SURGE => (0, 1.05 + (m.t as f32 * 0.012).min(0.22)),
            Act::Wind => (2, 1.0 + s(0.9, 0.05)),
            Act::Hurl => (1, 1.0 + s(0.7, 0.05)),
            Act::Charge if m.pick == SURGE => (1, 1.25 + s(0.6, 0.05)),
            Act::Strike if (-16..0).contains(&m.t) => (0, 1.4 + m.t as f32 * -0.012 - 0.2),
            _ if !m.a.ground => (0, 1.0 - (m.a.vy.abs() * 0.0007).min(0.2)),
            _ => (0, 1.0 + s(0.12, 0.05)),
        };
        (frame, wide, 2.0 - wide, 0.0)
    }

    /// What it has swallowed, through its skin.
    fn belly(&self, run: &Run, m: &Mob, t: u32) {
        let (x, y) = m.a.mid();
        let belly = &run.hunt.belly;
        for (i, c) in belly.grit.iter().step_by(3).enumerate() {
            let r = hash(i as i32, 5, 1);
            let far = m.size * 12.0 * (1.0 - (i as f32 / 60.0) * 0.5);
            let (gx, gy) = (((r & 255) as f32 / 127.5 - 1.0) * far, (r >> 8 & 127) as f32 / 127.0 * -5.0);
            let sway = math::sin(t as f32 * 0.06 + i as f32) * 1.2;
            pset((x + gx + sway) as i32, (m.a.y + m.a.h as f32 - 2.0 + gy) as i32, with_alpha(crate::cells::color((c >> 8) as u8, *c as u8).swap_bytes(), 200));
        }
        for (i, b) in belly.lumps.iter().enumerate() {
            let a = t as f32 * 0.02 + i as f32 * 1.7;
            let (bx, by) = (x + math::cos(a) * 4.0 * m.size - m.a.face * 5.0 * m.size, y + 2.0 + math::sin(a * 1.3) * 3.0);
            let k = 0.62 * m.size;
            let at = Xform::translate(-b.w as f32 / 2.0, -b.h as f32 / 2.0).scale(k, k).rotate(a * 0.7).then_translate(bx, by);
            // A green cast: there is slime in front of it.
            Image::new(bytes(&b.px), 32, b.w, b.h).draw_xf(&at, 0x90E088C0, 0);
            if let Some(left) = b.fuse {
                let hot = 1.0 - (left as f32 / 96.0).min(1.0);
                blend(Blend::Add);
                self.halo(bx, by, 5.0 + hot * 14.0 + if t / 3 % 2 == 0 { 3.0 } else { 0.0 }, 0xFF9030A0);
                blend(Blend::Alpha);
                self.fuse(bx, by - 4.0, t);
            }
        }
    }

    /// Streaks of air on their way into its mouth.
    fn suction(&self, m: &Mob, _fx: f32, _fy: f32, t: u32) {
        let (x, y) = m.maw();
        for i in 0..14 {
            let r = hash(i, (t / 18) as i32, 7);
            let k = 1.0 - ((t + r % 18) % 18) as f32 / 18.0;
            let far = 14.0 + k * 90.0;
            let side = ((r >> 8 & 255) as f32 / 127.5 - 1.0) * (6.0 + far * 0.34);
            let p = |d: f32| ((x + m.a.face * d) as i32, (y + side * d / far.max(1.0)) as i32);
            let ((x0, y0), (x1, y1)) = (p(far), p(far - 9.0));
            line(x0, y0, x1, y1, with_alpha(0xD8FFC0FF, (30.0 + 110.0 * (1.0 - k)) as u8));
        }
    }
}
