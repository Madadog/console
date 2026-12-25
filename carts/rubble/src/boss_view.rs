//! Drawing the glutton, the worm and the engine.

use crate::game::*;
use crate::gen::*;
use crate::glutton::*;
use crate::sim::*;
use lumen_sdk::*;

impl Game {
    /// Which picture of a boss, how far it is stretched each way, and tilted.
    pub(crate) fn boss_pose(&self, m: &Mob, _n: usize, t: u32) -> (usize, f32, f32, f32) {
        match m.kind {
            Foe::Glutton => self.glutton_pose(m, t),
            _ => (0, 1.0, 1.0, 0.0),
        }
    }

    /// Over the boss, in its own colours.
    pub(crate) fn boss_arms(&self, m: &Mob, fx: f32, fy: f32, t: u32) {
        if m.kind == Foe::Glutton && m.act == Act::Hurl && m.pick == GULP {
            self.suction(m, fx, fy, t);
        }
    }

    /// What they give off: over the darkness, with blending set to `Alpha`.
    pub(crate) fn boss_portents(&self, run: &Run, m: &Mob, t: u32) {
        if m.kind == Foe::Glutton {
            self.belly(run, m, t);
            if matches!(m.act, Act::Wind | Act::Charge) && m.pick == FLOP {
                self.mark(run, if m.act == Act::Charge { m.aim.0 } else { run.p.a.mid().0 }, m, 22, t);
            }
        }
    }

    /// What they have set about the room, behind the foes: a worm's tail.
    pub(crate) fn draw_boss_works(&self, _run: &Run) {}

    /// Where someone means to come down.
    fn mark(&self, run: &Run, x: f32, m: &Mob, half: i32, t: u32) {
        let y = run.hunt.nav.spot(x, m.a.y + m.a.h as f32 - 2.0).map_or(m.a.y as i32 + m.a.h, |s| s.y);
        if t / 3 % 2 == 0 {
            line(x as i32 - half, y, x as i32 + half, y, 0xFF5040C0);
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
