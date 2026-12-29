//! Drawing the clockworks: machines, belts, and what their foes give off.

use crate::art::Pic;
use crate::cells::*;
use crate::clockwork::*;
use crate::game::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::BELT;
use amigo_sdk::*;
use std::f32::consts::TAU;

const BRIGHT: u32 = 0xF6DC8EFF;
const MID: u32 = 0xCFA24CFF;
const DARK: u32 = 0x4E3A1CFF;
const STEEL: u32 = 0xC9D2DEFF;

impl Game {
    /// Which picture of a foe, how far it is stretched each way, and tilted.
    pub(crate) fn clock_pose(&self, m: &Mob, n: usize, t: u32) -> (usize, f32, f32, f32) {
        let walking = m.a.vx.abs() > 6.0;
        let stride = [1, 0, 2, 0][(m.walk_t * 0.16) as usize % 4];
        match m.kind {
            Foe::Sentry if m.hung() => (0, 1.0, 1.0, 0.0),
            // On its back, kicking.
            Foe::Sentry if m.act == Act::Stagger => (1, 1.0, -1.0, math::sin(t as f32 * 0.5) * 0.16),
            Foe::Sentry => (1, 1.0, 1.0, 0.0),
            Foe::Hound => match m.act {
                Act::Wind => (if (t / 3).is_multiple_of(2) { 2 } else { 0 }, 1.06, 0.92, 0.1 * m.a.face),
                Act::Charge => (1 + (m.walk_t * 0.09) as usize % 2, 1.08, 0.94, 0.0),
                Act::Back => (1, 1.0, 1.0, -0.12 * m.a.face),
                // Its spring is down: it sags, and rises as it winds.
                Act::Stagger if m.pick == SPENT => (0, 1.0, 0.8 + 0.2 * (m.t as f32 / WINDING as f32).min(1.0), -0.3 * m.a.face),
                _ => (stride * walking as usize, 1.0, 1.0, 0.0),
            },
            _ => {
                // It hums with what it holds.
                let k = if m.act == Act::Wind { m.t as f32 / CHARGE as f32 } else { 0.0 };
                let shake = math::sin(t as f32 * 2.1) * 0.05 * k;
                let waddle = if walking { math::sin(m.walk_t * 0.35) * 0.07 } else { 0.0 };
                (if walking { stride.min(n - 1) } else { 0 }, 1.0 + shake, 1.0 - shake, waddle + if m.act == Act::Wind { 0.22 * m.a.face } else { 0.0 })
            }
        }
    }

    /// Over the foe, in its own colours.
    pub(crate) fn clock_arms(&self, m: &Mob, fx: f32, fy: f32, t: u32) {
        match m.kind {
            Foe::Sentry => {
                let down = !m.hung() && m.act == Act::Stagger;
                let a = if down { math::sin(t as f32 * 0.4) * 0.5 - 1.2 } else { m.aim.0 };
                let (c, s) = (math::cos(a), math::sin(a));
                let (x, y) = m.a.mid();
                let k = m.reach();
                let at = |along: f32, off: f32| ((x + (c * along - s * off) * k) as i32, (y + (s * along + c * off) * k) as i32);
                let stroke = |p: (i32, i32), q: (i32, i32), c: u32| line(p.0, p.1, q.0, q.1, c);
                // The string comes back as it is wound.
                let drawn = match m.act {
                    Act::Wind => -(m.t as f32 / 40.0).min(1.0) * 6.0,
                    Act::Strike => -4.0 + (m.t % 8) as f32,
                    _ => 2.0,
                };
                stroke(at(-4.0, 1.0), at(8.0, 1.0), 0x5E3A20FF);
                stroke(at(-4.0, 0.0), at(10.0, 0.0), 0xA87445FF);
                for side in [-1.0, 1.0] {
                    stroke(at(9.0, 0.0), at(7.0, side * 4.0), 0xF0F6FAFF);
                    stroke(at(7.0, side * 4.0), at(4.0, side * 7.0), STEEL);
                    stroke(at(4.0, side * 7.0), at(4.0 + drawn, 0.0), 0xE8E0C8C0);
                }
                if m.act == Act::Wind {
                    stroke(at(4.0 + drawn, 0.0), at(12.0, 0.0), 0xFFFFFFFF);
                }
                let eye = if m.act == Act::Wind { 0xFF4030FF } else if down { 0x40181CFF } else { 0xC23A3AFF };
                rectfill((x + c * 2.0) as i32 - 1, (y + s * 2.0) as i32 - 1, 2, 2, eye);
            }
            Foe::Hound => {
                // The key in its back: it runs down fast, and is wound slowly.
                let turn = match m.act {
                    Act::Charge => t as f32 * 0.9,
                    Act::Stagger if m.pick == SPENT => -(m.t as f32) * 0.28,
                    Act::Stagger | Act::Wind => 0.6,
                    _ if m.aim.0 <= 0.0 => 0.6,
                    _ => t as f32 * 0.35,
                };
                let sag = if m.act == Act::Stagger && m.pick == SPENT { 2.0 } else { 0.0 };
                let (x, y) = ((fx - m.a.face * 3.0) as i32, (fy - m.if_great(13.0, 9.0) + sag) as i32);
                let w = (math::cos(turn) * 3.6) as i32;
                rectfill(x, y - 3, 1, 4, STEEL);
                rectfill(x - w.abs(), y - 6, 2 * w.abs() + 1, 3, if w > 0 { BRIGHT } else { MID });
                pset(x, y - 5, DARK);
            }
            _ => {}
        }
    }

    /// What they give off: over the darkness, with blending set to `Alpha`.
    pub(crate) fn clock_portents(&self, run: &Run, m: &Mob, t: u32) {
        let (x, y) = m.a.mid();
        match m.kind {
            Foe::Sentry if m.act == Act::Wind => {
                // A thin line to where its first dart will go.
                let (c, s) = (math::cos(m.aim.0), math::sin(m.aim.0));
                let g = &run.world.grid;
                let far = (8..230).step_by(3).find(|&d| {
                    let m = g.mat((x + c * d as f32) as i32, (y + s * d as f32) as i32);
                    info(m).kind == Kind::Solid && !is_platform(m)
                });
                let far = far.unwrap_or(230) as f32;
                let set = m.t > 26;
                let c0 = if set { 0xFF5040C0 } else { 0xFF504000 | (40 + 3 * m.t as u32).min(130) };
                if set || !t.is_multiple_of(3) {
                    line((x + c * 10.0) as i32, (y + s * 10.0) as i32, (x + c * far) as i32, (y + s * far) as i32, c0);
                }
                blend(Blend::Add);
                self.halo(x + c * far, y + s * far, 4.0, 0xFF5040A0);
                self.halo(x + c * 3.0, y + s * 3.0, 5.0 + m.t as f32 * 0.12, 0xFF402080);
                blend(Blend::Alpha);
            }
            Foe::Sentry if m.awake && m.act != Act::Stagger => {
                // Its eye, which is how one finds it up there.
                blend(Blend::Add);
                self.halo(x + math::cos(m.aim.0) * 2.0, y + math::sin(m.aim.0) * 2.0, 7.0 + math::sin(t as f32 * 0.1), 0xFF503070);
                blend(Blend::Alpha);
            }
            Foe::Hound => {
                blend(Blend::Add);
                let (ex, ey) = if m.great { (x + m.a.face * 9.0, y - 5.0) } else { (x + m.a.face * 7.0, y - 3.0) };
                if m.awake && !(m.act == Act::Stagger && m.pick == SPENT) {
                    self.halo(ex, ey, if m.act == Act::Wind { 6.0 + m.t as f32 * 0.2 } else { 3.5 }, 0xFF301080);
                }
                if m.aim.1 > 0.0 {
                    // About to fly apart.
                    let k = m.aim.1 / OVERWOUND;
                    self.halo(x, y, 6.0 + 16.0 * k + math::sin(t as f32 * (0.4 + k)) * 3.0, 0xFFF0A000 | (50.0 + 110.0 * k) as u32);
                }
                blend(Blend::Alpha);
            }
            Foe::Coil => {
                let (bx, by) = (x, m.a.y - 1.0);
                blend(Blend::Add);
                match m.act {
                    Act::Wind => {
                        let k = (m.t as f32 / CHARGE as f32).min(1.0);
                        self.halo(bx, by, 5.0 + 15.0 * k + math::sin(t as f32 * 0.7) * 2.0 * k, 0x70B8FF00 | (70.0 + 130.0 * k) as u32);
                        self.halo(bx, by, 4.0 + 4.0 * k, 0xE0F4FFC0);
                        // How far it is going to reach.
                        for i in 0..42 {
                            if (i + t as i32 / 3) % 3 > 0 {
                                let a = i as f32 * TAU / 42.0;
                                let (px, py) = (x + math::cos(a) * ARC * m.reach(), m.a.y + 3.0 + math::sin(a) * ARC * m.reach());
                                pset(px as i32, py as i32, 0x90D0FF00 | (70.0 + 180.0 * k) as u32);
                            }
                        }
                        self.crackles(bx, by, 5.0 + 8.0 * k, 1 + (k * 3.0) as i32, t);
                    }
                    Act::Strike if m.t < 14 => self.halo(bx, by, 34.0 - 2.0 * m.t as f32, 0xC0E8FFB0),
                    Act::Stagger => {}
                    _ => self.halo(bx, by, 5.0, 0x5090D050),
                }
                blend(Blend::Alpha);
            }
            _ => {}
        }
    }

    /// Small bolts that jump out of a point and back.
    fn crackles(&self, x: f32, y: f32, r: f32, n: i32, t: u32) {
        for i in 0..n {
            let h = hash(t as i32 / 2, i, 23);
            let a = (h & 1023) as f32 * TAU / 1024.0;
            let b = a + ((h >> 10 & 63) as f32 - 31.5) * 0.02;
            let (mx, my) = (x + math::cos(a) * r * 0.55, y + math::sin(a) * r * 0.55);
            line(x as i32, y as i32, mx as i32, my as i32, 0xE8F8FFFF);
            line(mx as i32, my as i32, (x + math::cos(b) * r) as i32, (y + math::sin(b) * r) as i32, 0x90D0FFFF);
        }
    }

    /// The great wheel on the back wall, a tooth further at every tick, and a
    /// small one that it drives.
    pub(crate) fn draw_wheels(&self, p: &Pic, x: i32, y: i32, way: i32) {
        let (n, k) = (self.t / 40, ((self.t % 40) as f32 / 7.0).min(1.0));
        let turn = (n as f32 + k * k * (3.0 - 2.0 * k)) * TAU / 28.0 * if way % 2 == 0 { 1.0 } else { -1.0 };
        let mid = p.w as f32 / 2.0;
        for (size, turn, dx, dy) in [(1.0, turn, 0.0, 0.0), (0.5, -2.0 * turn + 0.11, 33.0, -23.0)] {
            let at = Xform::translate(-mid, -mid).scale(size, size).rotate(turn).then_translate(x as f32 + mid + dx, y as f32 + mid + dy);
            image(p).draw_xf(&at, WHITE_TINT, 0);
        }
    }

    /// Machines, behind the foes. The camera is set to the world.
    pub(crate) fn draw_machines(&self, run: &Run, on_screen: &dyn Fn(f32, f32, f32) -> bool) {
        if run.route.biome == Biome::Clockworks {
            self.draw_belts(run);
        }
        for m in run.machines.iter().filter(|m| on_screen(m.x as f32, m.y as f32, 130.0)) {
            let (x, y) = (m.x, m.y);
            match m.what {
                Gadget::Spout(_) => rectfill(x - 4, y - 4, 8, 4, 0x4C4438FF),
                Gadget::Piston(_) => {
                    // The plate it hangs from, and rings that go up and down with it.
                    rectfill(x - 15, y - 3, 30, 3, DARK);
                    rectfill(x - 14, y - 3, 28, 1, MID);
                    for dx in [-12, 11] {
                        pset(x + dx, y - 2, BRIGHT);
                    }
                    for i in 0..m.out / 9 {
                        rectfill(x - ROD / 2 - 1, y + m.out - 6 - i * 9, ROD + 2, 2, 0x6A7484FF);
                        pset(x - ROD / 2 + 2, y + m.out - 6 - i * 9, STEEL);
                    }
                    if m.beat == Beat::Warn && (self.t / 4).is_multiple_of(2) {
                        rectfill(x - HEAD.0 / 2, y + m.out + HEAD.1 - 1, HEAD.0, 1, 0xFF7040FF);
                    }
                }
                Gadget::Vent => self.draw_vent(m),
                Gadget::Darts(dir) => {
                    // A brass plate round a slot, with a tooth in it when loaded.
                    rectfill(x - if dir > 0 { 2 } else { 0 }, y - 4, 3, 9, DARK);
                    rectfill(x, y - 4, 1, 9, MID);
                    pset(x, y - 3, BRIGHT);
                    pset(x, y + 3, BRIGHT);
                    rectfill(x - (dir < 0) as i32, y - 1, 2, 3, 0x100C10FF);
                    if m.out == 0 {
                        // It has shot all it had.
                        rectfill(x, y - 1, 1, 3, DARK);
                    } else if m.beat == Beat::Warn {
                        rectfill(x, y, 1 + dir.abs() * m.t.min(9) / 4, 1, 0xFFFFFFFF);
                    }
                }
                Gadget::Dynamo => {
                    let hum = if m.beat == Beat::Warn { (self.t % 2) as i32 } else { 0 };
                    circfill(x + hum, y - COIL.1 - 1, 4, 0x8A94A6FF);
                    circfill(x + hum - 1, y - COIL.1 - 2, 2, STEEL);
                }
            }
        }
    }

    /// Tread that runs along the belts in sight, and back underneath, over
    /// rollers. Looks for them in steps, which no belt is small enough to miss.
    fn draw_belts(&self, run: &Run) {
        let (cx, cy) = (self.cam.0 as i32, self.cam.1 as i32);
        let g = &run.world.grid;
        let run_on = (self.t as f32 * BELT * DT) as i32;
        for y in (cy.div_euclid(4) * 4..cy + H + 4).step_by(4) {
            for x in (cx.div_euclid(8) * 8..cx + W + 8).step_by(8) {
                let way = belt(g.mat(x, y));
                if way == 0 || belt(g.mat(x, y - 4)) != 0 {
                    continue;
                }
                let top = (1..4).take_while(|d| belt(g.mat(x, y - d)) != 0).count() as i32;
                let deep = (1..8).take_while(|d| belt(g.mat(x, y + d)) != 0).count() as i32;
                let (top, foot) = (y - top, y + deep);
                let step = |d: i32| x + (d * run_on).rem_euclid(8);
                for (x, y) in [(step(way), top), (step(-way), foot)] {
                    if belt(g.mat(x, y)) != 0 && belt(g.mat(x + 1, y)) != 0 {
                        rectfill(x, y, 2, 1, 0xB4B0C0FF);
                    }
                }
                if x % 16 == 0 && foot - top > 2 && belt(g.mat(x + 2, top + 2)) != 0 {
                    let mid = (top + foot) / 2;
                    rectfill(x - 1, mid - 1, 4, 3, 0x8E6A2EFF);
                    let spoke = [(0, 0), (1, 0), (1, 1), (0, 1)][(way * run_on / 3).rem_euclid(4) as usize];
                    pset(x + spoke.0, mid + spoke.1 - (spoke.1 > 0) as i32, BRIGHT);
                }
            }
        }
    }

    /// A column of steam, thick at the grate and thin at the top.
    fn draw_vent(&self, m: &Machine) {
        let (x, y, t) = (m.x, m.y, self.t);
        rectfill(x - VENT - 2, y, 2, 3, MID);
        rectfill(x + VENT, y, 2, 3, MID);
        match m.beat {
            Beat::Warn => {
                let k = m.t.min(50) as u32;
                rectfill(x - VENT, y, 2 * VENT, 2, 0xFFFFFF00 | (k * 3));
                for i in 0..k as i32 / 10 {
                    let h = hash(t as i32 / 5, i, 31);
                    let (dx, up) = ((h % 13) as i32 - 6, (h >> 5 & 7) as i32 + (t % 5) as i32);
                    rectfill(x + dx, y - 2 - up, 1, 2, 0xE8F0F8A0);
                }
            }
            Beat::Work => {
                let high = m.out.max(4);
                for up in (0..high).step_by(3) {
                    // It widens and frays as it rises, in waves that go up with it.
                    let k = up as f32 / high as f32;
                    let sway = math::sin(up as f32 * 0.16 - t as f32 * 0.45);
                    let half = 5.0 + 3.0 * k + sway * (0.8 + 1.6 * k);
                    let mid = x as f32 + math::sin(up as f32 * 0.07 - t as f32 * 0.21) * 2.5 * k;
                    let fade = (1.0 - k * k) * 100.0;
                    rectfill((mid - half) as i32, y - up - 3, (half * 2.0) as i32, 3, 0xE8F0F800 | fade as u32);
                    if k < 0.6 {
                        rectfill((mid - half * 0.5) as i32, y - up - 3, half as i32, 3, 0xFFFFFF00 | (fade * (1.0 - k / 0.6)) as u32);
                    }
                }
                for i in 0..9 {
                    // Streaks, slower as they rise.
                    let h = hash(i, x, 37);
                    let up = (t as i32 * 5 + (h >> 4 & 127) as i32) % (high + 12);
                    let dx = (h % 13) as i32 - 6 + (math::sin(up as f32 * 0.1 + i as f32) * 1.6) as i32;
                    let len = (11 - up / 14).clamp(3, 11).min(up);
                    rectfill(x + dx, y - up, 1, len, 0xFFFFFF00 | (150 - up).max(30) as u32);
                }
            }
            _ => {}
        }
    }

    /// What machines give off, over the darkness.
    pub(crate) fn machine_lights(&self, run: &Run, t: u32) {
        blend(Blend::Add);
        for m in &run.machines {
            let (x, y) = (m.x as f32, m.y as f32);
            if (x - self.cam.0 - W as f32 / 2.0).abs() > 270.0 || (y - self.cam.1 - H as f32 / 2.0).abs() > 190.0 {
                continue;
            }
            match (m.what, m.beat) {
                (Gadget::Darts(dir), Beat::Warn) => self.halo(x + dir as f32 * 2.0, y, 3.0 + m.t as f32 * 0.3, 0xFFE0A0C0),
                (Gadget::Dynamo, Beat::Warn) => {
                    let k = (m.t as f32 / 75.0).min(1.0);
                    let y = y - COIL.1 as f32 - 1.0;
                    self.halo(x, y, 8.0 + 20.0 * k + math::sin(t as f32 * 0.6) * 2.0, 0x60A8FF00 | (60.0 + 140.0 * k) as u32);
                    self.crackles(x, y, 6.0 + 10.0 * k, 1 + (3.0 * k) as i32, t);
                    // All of the metal that is about to carry it glitters, more and more.
                    let n = m.rail.len().max(1);
                    for i in 0..((n / 14) as f32 * (0.3 + 0.7 * k)).min(90.0) as i32 {
                        let (rx, ry) = m.rail[(hash(t as i32 / 3, i, 43) as usize) % n];
                        pset(rx, ry, 0x90D0FF00 | (110.0 + 140.0 * k) as u32);
                    }
                }
                (Gadget::Dynamo, Beat::Work) => {
                    let y = y - COIL.1 as f32 - 1.0;
                    self.halo(x, y, 60.0 - 3.0 * m.t as f32, 0xB0E0FFC0);
                    self.crackles(x, y, 26.0, 5, t);
                    // Bolts run along all of what it stands on.
                    let n = m.rail.len();
                    for i in 0..(n / 60).min(26) {
                        let (rx, ry) = m.rail[(hash(t as i32, i as i32, 41) as usize) % n];
                        self.crackles(rx as f32, ry as f32, 7.0, 1, t + i as u32);
                    }
                }
                (Gadget::Dynamo, _) => self.halo(x, y - COIL.1 as f32 - 1.0, 6.0, 0x5090D060),
                _ => {}
            }
        }
        blend(Blend::Alpha);
    }
}
