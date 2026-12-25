//! Drawing what relics do, and the trial they are won in.

use crate::game::*;
use crate::gen::{hash, ROOM_H, ROOM_W};
use crate::sim::*;
use lumen_sdk::*;

/// The colour of everything about trials.
const TRIAL: u32 = 0xA060FF00;

impl Game {
    /// Wisps, whoever is about to arrive, and shut doors: over the darkness,
    /// with blending set to add.
    pub(crate) fn draw_wonders(&self, run: &Run, halo: &dyn Fn(f32, f32, f32, u32)) {
        for (k, w) in run.p.wonders.wisps.iter().enumerate() {
            let s = math::sin(self.t as f32 * 0.17 + k as f32);
            halo(w.x, w.y, 9.0 + s, 0x9070FFA0);
            halo(w.x, w.y, 3.5, 0xF0E0FFFF);
        }
        if run.p.wonders.slow > 0 {
            // A ring of sand runs round the player for as long as it lasts.
            let (x, y) = run.p.a.mid();
            let n = (run.p.wonders.slow / 10).min(15);
            for i in 0..n {
                let a = i as f32 * 0.42 - self.t as f32 * 0.02;
                pset((x + math::cos(a) * 14.0) as i32, (y + math::sin(a) * 14.0) as i32, 0xFFD890FF);
            }
        }
        let Some(t) = &run.trial else { return };
        for a in &t.coming {
            // A column of light that narrows to a thread.
            let k = (a.t as f32 / HERALD as f32).clamp(0.0, 1.0);
            let half = 2 + (k * 9.0) as i32;
            let (x, y) = (a.x as i32, a.y as i32);
            gradient(x - half, y - 44, half * 2, 44, TRIAL, TRIAL | (200.0 - 120.0 * k) as u32, true);
            halo(a.x, a.y - 8.0, 10.0 + 12.0 * k, TRIAL | 0x90);
            for i in 0..5 {
                let r = hash(i, x, self.t / 6);
                pset(x + (r % 21) as i32 - 10, y - (r >> 8) as i32 % 34, 0xE0C0FFFF);
            }
        }
        // Runes on whatever shuts the doors.
        for (x, y, w, h) in t.doors() {
            let s = 0.5 + 0.5 * math::sin(self.t as f32 * 0.08 + y as f32);
            rectfill(x, y, w, h, TRIAL | (40.0 + 40.0 * s) as u32);
            let (long, tall) = (w.max(h), h > w);
            for i in (4..long - 3).step_by(8) {
                let (rx, ry) = if tall { (x + w / 2 - 1, y + i) } else { (x + i, y + h / 2 - 1) };
                let r = hash(rx, ry, 9);
                for b in 0..9 {
                    if r >> b & 1 != 0 {
                        pset(rx + b % 3, ry + b / 3, 0xD0A0FFFF);
                    }
                }
            }
            halo((x + w / 2) as f32, (y + h / 2) as f32, 18.0 + long as f32 * 0.4, TRIAL | 0x40);
        }
    }

    /// The light of a trial, for the light map.
    pub(crate) fn lit_trial(run: &Run, add: &mut dyn FnMut(f32, f32, [f32; 3])) {
        for w in &run.p.wonders.wisps {
            add(w.x, w.y, [0.5, 0.45, 0.8]);
        }
        let Some(t) = &run.trial else { return };
        for a in &t.coming {
            add(a.x, a.y - 8.0, [0.7, 0.45, 1.1]);
        }
        let (x, y) = t.corner();
        // Bright enough all over to see who comes.
        for (dx, dy) in [(1, 1), (3, 1), (1, 3), (3, 3)] {
            add((x + ROOM_W * dx / 4) as f32, (y + ROOM_H * dy / 4) as f32, [0.42, 0.34, 0.56]);
        }
    }
}
