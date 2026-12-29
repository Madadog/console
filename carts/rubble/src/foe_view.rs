//! Drawing the foes, what they shoot, and what they are about to do.

use crate::art::Pic;
use crate::game::*;
use crate::gen::*;
use crate::sim::*;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use amigo_sdk::*;

// Places in `Game::gear`, as `art_foes::gear` lists them.
const BOW: usize = 0;
const SPEAR: usize = 1;
const STAFF: usize = 2;
const WAND: usize = 3;
const SCYTHE: usize = 4;
const SHIELD: usize = 5;

/// The glow around an elite.
pub(crate) fn aura(e: Elite) -> u32 {
    match e {
        Elite::Swift => 0xF0F060FF,
        Elite::Armored => 0xA0B0C8FF,
        Elite::Molten => 0xFF7020FF,
        Elite::Volatile => 0xFF3030FF,
        Elite::Vampiric => 0xD01060FF,
        Elite::Frosted => 0x60C0FFFF,
        Elite::Splitting => 0x60F080FF,
    }
}

/// The light a foe's shot gives off.
pub(crate) fn shot_light(s: &Shot) -> [f32; 3] {
    match s.kind {
        ShotKind::Dart if s.id & HOT == 0 => [0.0; 3],
        ShotKind::Web => [0.2, 0.2, 0.25],
        ShotKind::Shard => [0.3, 0.6, 0.9],
        ShotKind::Orb => [0.7, 0.4, 1.1],
        ShotKind::Spit if s.id & SLAG == 0 => [0.4, 0.8, 0.2],
        _ => [1.2, 0.7, 0.3],
    }
}

impl Game {
    /// Which picture of a foe, how far it is stretched each way, and tilted.
    fn pose(&self, m: &Mob, n: usize, t: u32) -> (usize, f32, f32, f32) {
        let walking = m.a.vx.abs() > 8.0 && m.a.ground;
        // Two strides, or the two pictures there are in turn.
        let step = (m.walk_t / 9.0) as usize % 2;
        let stride = if !walking { 0 } else if n > 2 { 1 + step } else { step };
        let breath = math::sin(t as f32 * 0.09 + (m.pick & 7) as f32) * 0.025;
        match m.kind {
            Foe::Slime => {
                let squash = if m.act == Act::Roam && m.a.ground { 1.0 + math::sin(t as f32 * 0.15) * 0.08 } else { 0.85 };
                (!m.a.ground as usize, squash, 2.0 - squash, 0.0)
            }
            Foe::Bat => (if m.act == Act::Charge { 0 } else { (t / 6 % 2) as usize }, 1.0, 1.0, m.a.vx * 0.003),
            Foe::Imp => ((m.act == Act::Wind) as usize, 1.0, 1.0, 0.0),
            Foe::Spider => {
                let up = matches!(m.act, Act::Hide | Act::Back) || m.act == Act::Wind && m.pick >= 8;
                let shake = if m.act == Act::Wind { math::sin(t as f32 * 1.4) * 0.12 } else { 0.0 };
                let frame = if m.act == Act::Wind || m.act == Act::Charge { 2 } else { (m.walk_t / 6.0) as usize % 2 };
                (frame, 1.0, if up { -1.0 } else { 1.0 }, shake)
            }
            Foe::Queen => {
                let up = matches!(m.act, Act::Hide | Act::Back) || m.act == Act::Wind && m.pick >= 8;
                let shake = if m.act == Act::Wind { math::sin(t as f32 * 1.2) * 0.05 } else { 0.0 };
                ((m.walk_t / 8.0) as usize % 2, 1.0 + breath, if up { -1.0 } else { 1.0 - breath }, shake)
            }
            Foe::Wraith => (if matches!(m.act, Act::Wind | Act::Strike) { 2 } else { (t / 14 % 2) as usize }, 1.0, 1.0, m.a.vx * 0.002),
            Foe::Mimic => match m.act {
                Act::Hide => (0, 1.0, 1.0, 0.0),
                Act::Wind | Act::Charge => (1, 1.0, 1.0, 0.0),
                _ => (if t / 9 % 2 == 0 { 2 } else { 1 }, 1.0, 1.0, 0.0),
            },
            Foe::Sporeling if m.act == Act::Wind => {
                let k = 1.0 + m.t.min(34) as f32 * 0.008 + math::sin(t as f32 * 0.9) * 0.03;
                (2, k, k, 0.0)
            }
            Foe::Sporeling => (step * walking as usize, 1.0 + breath, 1.0 - breath, 0.0),
            Foe::King => ((t / 16 % 2) as usize, 1.0, 1.0, m.a.vx * 0.001),
            Foe::Sentry | Foe::Hound | Foe::Coil => self.clock_pose(m, n, t),
            Foe::Scarab | Foe::Husk | Foe::Dervish => self.buried_pose(m, n, t),
            Foe::Glutton | Foe::Worm | Foe::Engine => self.boss_pose(m, n, t),
            k if k.wild() => self.wild_pose(m, n, t),
            k if k.is_fiend() => self.fiend_pose(m, t),
            _ => (stride.min(n - 1), 1.0 - breath, 1.0 + breath, 0.0),
        }
    }

    pub(crate) fn draw_mob(&self, m: &Mob, t: u32) {
        if m.hidden() || m.link() {
            return;
        }
        if m.kind == Foe::Worm || m.limp.lies() {
            // `draw_boss_works` has drawn it, or its limbs lie about.
            return self.marks(m, t);
        }
        let pics = &if m.great { &self.greats } else { &self.foes }[m.kind as usize];
        let (frame, sx, sy, tilt) = self.pose(m, pics.len(), t);
        // Lean back to wind up, forward to strike.
        let lean = match m.act {
            _ if matches!(m.kind, Foe::Spider | Foe::Queen | Foe::Sporeling | Foe::Shaman | Foe::Engine | Foe::Gazer | Foe::Gravecaller | Foe::Juggernaut) || m.kind.wild() && m.kind != Foe::Wight => 0.0,
            Act::Wind => -0.22,
            Act::Strike if (0..14).contains(&m.t) => 0.35,
            Act::Charge if m.kind == Foe::Bomber || m.kind.is_boss() => 0.25,
            Act::Stagger => 0.3 + math::sin(t as f32 * 0.25) * 0.06,
            _ => 0.0,
        } * m.a.face * if m.kind.is_boss() { 0.5 } else { 1.0 };
        let p = &pics[frame];
        let (fx, fy) = (m.a.x + m.a.w as f32 / 2.0, m.a.y + m.a.h as f32);
        let at = Xform::translate(-p.w as f32 / 2.0, -p.h as f32);
        // Upside down on a ceiling: the feet are up.
        let fy = if sy < 0.0 { m.a.y } else { fy };
        let at = at.scale(m.a.face * m.size * sx, m.size * sy).rotate(tilt + lean + m.limp.lean()).then_translate(fx, fy);
        if let Some(e) = m.elite.filter(|_| !m.veiled() && (m.act != Act::Hide || m.kind != Foe::Mimic)) {
            // A coloured rim that breathes.
            blend(Blend::Add);
            let a = 120 + (math::sin(t as f32 * 0.12) * 60.0) as i32;
            for (dx, dy) in [(-1.0, 0.0), (1.0, 0.0), (0.0, -1.0), (0.0, 1.0)] {
                image(p).draw_xf(&at.then_translate(dx, dy), with_alpha(aura(e), a as u8), 0);
            }
            blend(Blend::Alpha);
        }
        let tint = if m.status.frozen > 0 {
            0x90D0FFFF
        } else if m.veiled() {
            0x90A0D01C
        } else if m.faint() {
            0xC0E0FF78
        } else if m.status.chill > 0 {
            0xA8D0FFFF
        } else if m.status.poison > 0 {
            0xB0F090FF
        } else if m.elite == Some(Elite::Armored) && m.poise > 0.0 {
            0xC0C8D8FF
        } else {
            WHITE_TINT
        };
        image(p).draw_xf(&at, tint, 0);
        self.draw_arms(m, fx, fy, t);
        if m.kind == Foe::Golem || m.kind == Foe::Smelter && m.poise > 0.0 {
            self.cracks(m, fx, fy);
        }
        let telling = m.act == Act::Wind && t / 4 % 2 == 0;
        if m.flash > 0 || telling {
            blend(Blend::Add);
            image(p).draw_xf(&at, if m.flash > 0 { WHITE_TINT } else { 0xFF805060 }, 0);
            blend(Blend::Alpha);
        }
        if m.sunk() {
            self.cover(m);
        }
        self.marks(m, t);
    }

    /// What it holds: at rest, drawn back, and on its way.
    fn draw_arms(&self, m: &Mob, fx: f32, fy: f32, t: u32) {
        let turn = |a: f32| if m.a.face < 0.0 { PI - a } else { a };
        let blow = |rest: f32| match m.act {
            Act::Wind => -2.2,
            Act::Strike => (m.t as f32 * 0.5 - 1.6).min(0.7),
            _ => rest,
        };
        // A great one's hands are further out, and what they hold is larger.
        let (f, big) = (m.a.face, m.reach());
        let hold = |w: &Pic, x: f32, y: f32, a: f32, grip: f32| {
            let at = Xform::translate(-w.w as f32 / 2.0, grip - w.h as f32).scale(big, big).rotate(a + FRAC_PI_2).then_translate(fx + (x - fx) * big, fy + (y - fy) * big);
            image(w).draw_xf(&at, if m.status.frozen > 0 { 0x90D0FFFF } else { WHITE_TINT }, 0);
        };
        match m.kind {
            Foe::Skeleton if m.great => hold(&self.weapons[0], fx + f * 4.0, fy - 6.5, turn(blow(-0.5)), 1.0),
            Foe::Skeleton => self.held(&self.weapons[0], fx + f * 3.0, fy - 7.0, turn(blow(-0.5)), 0xC8B8A0FF),
            Foe::Brute | Foe::Warden => {
                let k = if m.kind == Foe::Warden { 1.6 } else { big };
                let a = match m.act {
                    Act::Wind => -2.0,
                    Act::Strike => (m.t as f32 * 0.4 - 1.6).min(0.6),
                    Act::Hurl => -1.6,
                    Act::Stagger => 1.2,
                    _ => -0.9,
                };
                let w = &self.weapons[2];
                let (hx, hy) = (fx + f * 7.0 * k, fy - 8.0 * k);
                let at = Xform::translate(-w.w as f32 / 2.0, 1.0 - w.h as f32).scale(k, k).rotate(turn(a) + FRAC_PI_2).then_translate(hx, hy);
                image(w).draw_xf(&at, 0xB0B0C8FF, 0);
            }
            Foe::Archer => {
                let a = if m.act == Act::Wind { m.aim.1.atan2(m.aim.0) } else { turn(0.5) };
                let (hx, hy) = (fx + math::cos(a) * 4.0, fy - 7.0 + math::sin(a) * 4.0);
                hold(&self.gear[BOW], hx, hy, a, 1.0);
                if m.act == Act::Wind {
                    // The arrow, drawn back, and a thin line where it will go.
                    let back = (m.t as f32 * 0.12).min(3.0);
                    let p = |r: f32| ((fx + (hx - fx) * big + math::cos(a) * r) as i32, (fy + (hy - fy) * big + math::sin(a) * r) as i32);
                    let ((x0, y0), (x1, y1)) = (p(-back), p(9.0 - back));
                    line(x0, y0, x1, y1, 0xE8E0C8FF);
                    if m.t >= 24 {
                        for i in (14..110).step_by(6) {
                            let (x, y) = p(i as f32 + (t % 6) as f32);
                            pset(x, y, with_alpha(0xFF6050FF, (200 - i * 3 / 2) as u8));
                        }
                    }
                }
            }
            Foe::Guard => {
                let out = match m.act {
                    Act::Wind if m.pick == 0 => -7.0,
                    Act::Strike => (12.0 - m.t as f32 * 0.4).clamp(0.0, 12.0),
                    _ => 0.0,
                };
                let down = m.act == Act::Stagger;
                hold(&self.gear[SPEAR], fx + f * (out + 1.0), fy - 6.0, turn(if down { 1.3 } else if m.act == Act::Roam { -0.35 } else { 0.0 }), 7.0);
                let s = &self.gear[SHIELD];
                let (x, y) = if m.shielded() { (fx + f * 6.0, fy - 14.0) } else { (fx - f * 5.0, fy - 10.0) };
                let (x, y) = (fx + (x - fx) * big, fy + (y - fy) * big);
                image(s).draw_xf(&Xform::translate(-2.5, 0.0).scale(f * big, big).then_translate(x, y), WHITE_TINT, 0);
                if m.poise > 0.0 && m.shielded() && t / 3 % 3 == 0 {
                    line(x as i32 - 1, y as i32 + 3, x as i32 + 1, y as i32 + 7, 0x1A1622FF);
                }
            }
            Foe::Shaman => {
                let up = if m.act == Act::Wind { 5.0 } else { 0.0 };
                hold(&self.gear[STAFF], fx + f * 6.0, fy - up, -FRAC_PI_2 + f * 0.1, 0.0);
                if m.act == Act::Wind {
                    blend(Blend::Add);
                    self.halo(fx + f * 7.0 * big, fy - (up + 13.0) * big, 4.0 + m.t as f32 * 0.25, if m.pick == 0 { 0x60FF6080 } else { 0xB060FF90 });
                    blend(Blend::Alpha);
                }
            }
            Foe::Frost => {
                hold(&self.gear[WAND], fx + f * 5.0, fy - 5.0, turn(blow(-1.0).max(-1.6)), 1.0);
                if m.act == Act::Wind {
                    blend(Blend::Add);
                    self.halo(fx, fy - 7.0 * big, 6.0 + m.t as f32 * if m.pick == 1 { 0.9 } else { 0.3 }, 0x60B0FF60);
                    blend(Blend::Alpha);
                }
            }
            Foe::Bomber if m.act == Act::Wind && m.pick == 0 || m.act == Act::Charge => {
                let shake = math::sin(t as f32 * 1.1);
                let up = m.if_great(31.0, 24.0);
                image(&self.keg).draw(fx as i32 - 6 + shake as i32, (fy - up) as i32, 0);
                self.fuse(fx + 4.0, fy - up - 1.0, t);
            }
            Foe::King => {
                let a = match m.act {
                    Act::Wind if m.pick == 0 => -2.6,
                    Act::Wind => -FRAC_PI_2 - 0.2,
                    Act::Charge => -2.6 + (m.t as f32 * 0.3).min(3.4),
                    Act::Hurl => -FRAC_PI_2 + math::sin(t as f32 * 0.2) * 0.2,
                    Act::Stagger => 1.0,
                    _ => -1.2,
                };
                let grip = if m.act == Act::Charge { 4.0 } else { 8.0 };
                hold(&self.gear[SCYTHE], fx + f * 8.0, fy - 13.0, turn(a), grip);
                if m.act == Act::Charge && m.t > 4 && m.t < 15 {
                    let s = Swing { t: 0, angle: turn(-0.4), side: f, combo: 0, id: 0 };
                    self.trail(24.0, 1.9, 0xB070E0C0, &s, (fx + f * 8.0, fy - 13.0), (m.t as f32 * 0.16 - 0.8).min(1.0));
                }
            }
            Foe::Sentry | Foe::Hound | Foe::Coil => self.clock_arms(m, fx, fy, t),
            Foe::Scarab | Foe::Husk | Foe::Dervish => self.buried_arms(m, fx, fy, t),
            Foe::Glutton | Foe::Worm | Foe::Engine => self.boss_arms(m, fx, fy, t),
            k if k.wild() => self.wild_arms(m, fx, fy, t),
            k if k.is_fiend() => self.fiend_arms(m, fx, fy, t),
            _ => {}
        }
    }

    /// Cracks that spread as stone gives way.
    fn cracks(&self, m: &Mob, fx: f32, fy: f32) {
        let k = if m.kind == Foe::Smelter { 0.4 } else { m.hp / m.max_hp };
        let n = ((1.0 - k) * 7.0) as i32;
        for i in 0..n {
            let h = hash(i, m.kind as i32, 11);
            let (mut x, mut y) = (fx as i32 - m.a.w / 3 + (h % (m.a.w as u32 * 2 / 3)) as i32, fy as i32 - m.a.h + 5 + (h >> 8) as i32 % (m.a.h - 8));
            for j in 0..5 {
                let (nx, ny) = (x + ((h >> (10 + j * 2)) & 3) as i32 - 1, y + 1 + (h >> (j + 4) & 1) as i32);
                line(x, y, nx, ny, 0x201C28FF);
                (x, y) = (nx, ny);
            }
        }
    }

    /// Small signs of what ails someone.
    pub(crate) fn ails(&self, a: &Actor, s: &Status, t: u32) {
        let (x, y, w, h) = (a.x, a.y, a.w as f32, a.h as f32);
        let spot = |i: u32, slow: u32| {
            let r = hash((t / slow + i * 7) as i32, i as i32, 3);
            (x + (r & 255) as f32 / 255.0 * w, y + (r >> 8 & 255) as f32 / 255.0 * h)
        };
        if s.frozen > 0 {
            // A block of ice around it, with a glint.
            blend(Blend::Alpha);
            let (x0, y0, w, h) = (x as i32 - 2, y as i32 - 2, a.w + 4, a.h + 3);
            rectfill(x0, y0, w, h, 0x90D0FF50);
            rect(x0, y0, w, h, 0xD8F4FFB0);
            line(x0 + 2, y0 + h / 2, x0 + w / 2, y0 + 2, 0xFFFFFFA0);
        }
        if s.shock > 0 && t % 6 < 3 {
            for i in 0..2 {
                let ((a, b), (c, d)) = (spot(i, 3), spot(i + 4, 3));
                line(a as i32, b as i32, c as i32, d as i32, 0xFFF890FF);
            }
        }
        if s.poison > 0 {
            for i in 0..2 {
                let (a, b) = spot(i, 14);
                circ(a as i32, b as i32 - (t % 14) as i32 / 3, 1, 0x90E050FF);
            }
        }
        if s.bleed > 0 {
            for i in 0..2 {
                let (a, _) = spot(i, 16);
                pset(a as i32, (y + h * 0.6) as i32 + (t % 16) as i32 / 2, 0xC02030FF);
            }
        }
        if s.chill > 0 {
            let (a, b) = spot(1, 10);
            pset(a as i32, b as i32, 0xF0FCFFFF);
        }
    }

    fn marks(&self, m: &Mob, t: u32) {
        self.ails(&m.a, &m.status, t);
        let (x, y, w, h) = (m.a.x, m.a.y, m.a.w as f32, m.a.h as f32);
        if m.haste > 0 {
            for i in 0..2 {
                let a = x + (hash((t / 8 + i * 7) as i32, i as i32, 3) & 255) as f32 / 255.0 * w;
                line(a as i32, (y + h) as i32 - (t % 8) as i32, a as i32, (y + h) as i32 - (t % 8) as i32 - 3, 0x80FF80C0);
            }
        }
        if m.act == Act::Stagger {
            // Seeing stars.
            for i in 0..3 {
                let a = t as f32 * 0.12 + i as f32 * TAU / 3.0;
                pset((x + w / 2.0 + math::cos(a) * w * 0.5) as i32, (y - 4.0 + math::sin(a) * 2.0) as i32, GOLD);
            }
        }
    }

    pub(crate) fn fuse(&self, x: f32, y: f32, t: u32) {
        let r = hash(t as i32 / 2, 0, 5);
        for i in 0..3 {
            pset(x as i32 + (r >> (i * 4) & 3) as i32 - 1, y as i32 - (r >> (i * 4 + 2) & 3) as i32, [0xFFF0A0FF, 0xFFA030FF, 0xFF5020FF][i as usize]);
        }
    }

    /// Fuses, threads, dust before a fall, and light between foes: over the
    /// darkness, with blending set to add.
    pub(crate) fn draw_portents(&self, run: &Run) {
        let t = self.t;
        self.machine_lights(run, t);
        blend(Blend::Alpha);
        for m in &run.mobs {
            match m.kind {
                Foe::Spider if m.act == Act::Charge && m.aim.1 > 0.0 => {
                    let (x, y) = m.a.mid();
                    line(m.aim.0 as i32, m.aim.1 as i32, x as i32, y as i32 - 3, 0xC0C0D880);
                }
                Foe::Burrower if m.act == Act::Hide && m.awake || m.act == Act::Wind && m.pick == 9 => {
                    // The ground stirs.
                    let k = if m.act == Act::Wind { 3 } else { 1 };
                    for i in 0..5 * k {
                        let r = hash(t as i32 / 3, i, 9);
                        let x = m.aim.0 as i32 + (r % 17) as i32 - 8;
                        pset(x, m.aim.1 as i32 - (r >> 8 & 3) as i32 * k, 0xB0A890FF);
                    }
                }
                Foe::Smelter => {
                    // Its door glows, white hot before a breath.
                    let (x, y) = (m.a.mid().0, m.a.y + 11.0);
                    let hot = if m.act == Act::Wind { m.t as f32 * 0.5 } else { 0.0 };
                    blend(Blend::Add);
                    self.halo(x, y, 20.0 + hot + math::sin(t as f32 * 0.2) * 2.0, 0xFF802060);
                    self.halo(x, y, 7.0, 0xFFD070A0);
                    blend(Blend::Alpha);
                }
                Foe::King if m.act == Act::Back => {
                    // A darkness where he was, and where he will be.
                    blend(Blend::Add);
                    let k = 1.0 - (m.t as f32 / 14.0 - 1.0).abs();
                    let (x, y) = if m.t < 14 { m.aim } else { m.a.mid() };
                    self.halo(x, y, 20.0 * k.max(0.1), 0x8040FFA0);
                    blend(Blend::Alpha);
                }
                Foe::Warden if m.act == Act::Charge && m.pick == 3 || m.act == Act::Wind && m.pick == 3 => {
                    // Where it means to come down.
                    let x = m.leap.unwrap_or(run.p.a.mid().0) as i32;
                    let y = m.a.y as i32 + m.a.h;
                    let y = if m.act == Act::Wind { y } else { run.hunt.nav.spot(x as f32, m.a.y + m.a.h as f32 - 2.0).map_or(y, |s| s.y) };
                    if t / 3 % 2 == 0 {
                        line(x - 18, y, x + 18, y, 0xFF5040C0);
                    }
                }
                Foe::Sentry | Foe::Hound | Foe::Coil => self.clock_portents(run, m, t),
                Foe::Scarab | Foe::Husk | Foe::Dervish => self.buried_portents(run, m, t),
                Foe::Glutton | Foe::Worm | Foe::Engine => self.boss_portents(run, m, t),
                k if k.wild() => self.wild_portents(run, m, t),
                k if k.is_fiend() => self.fiend_portents(run, m, t),
                _ => {}
            }
        }
        self.heaps(run, t);
        for &(s, _) in &run.hunt.fuses {
            if let Some(b) = &run.world.bodies[s as usize] {
                self.fuse(b.pose.x, b.pose.y - 7.0, t);
            }
        }
        for &(s, left, _) in &run.hunt.eggs {
            if let Some(b) = run.world.bodies[s as usize].as_ref().filter(|_| left < 90 && t / 4 % 2 == 0) {
                circ(b.pose.x as i32, b.pose.y as i32, 7, 0xC0FF80A0);
            }
        }
        for &(o, x, y, left) in &run.hunt.omens {
            match o {
                Omen::Fall => {
                    // Dust trickles down, and a mark on the floor below.
                    for i in 0..6 {
                        let r = hash(t as i32 / 3 + i * 5, x as i32, 2);
                        pset(x as i32 + (r % 11) as i32 - 5, y as i32 + (r >> 6) as i32 % (90 - left.min(60)), 0xC0B8A8FF);
                    }
                    if let Some(s) = run.hunt.nav.spot(x, y + 14.0).filter(|_| t / 4 % 2 == 0) {
                        line(x as i32 - 8, s.y - 1, x as i32 + 8, s.y - 1, 0xFF6040A0);
                    }
                }
                Omen::Burst(r) => {
                    if t / 3 % 2 == 0 {
                        circ(x as i32, y as i32, r as i32, 0xFF5030C0);
                    }
                    circfill(x as i32, y as i32, 2 + (32 - left).max(0) / 5, 0xFFB050FF);
                }
                Omen::Bolt => self.draw_charge(x, y, left),
                Omen::Shock => line(x as i32 - 8, y as i32 - 1, x as i32 + 8, y as i32 - 1, 0xFFB060A0),
            }
        }
        blend(Blend::Add);
        for &(g, (x, y), (tx, ty), left) in &run.hunt.gleams {
            match g {
                Gleam::Stare => self.draw_stare((x, y), (tx, ty)),
                Gleam::Spark | Gleam::Mend => {
                    let c = if g == Gleam::Spark { 0xFFF8A0FF } else { 0x60FF70C0 };
                    let wild = if g == Gleam::Spark { 9.0 } else { 3.0 };
                    let (mut px, mut py) = (x, y);
                    for i in 1..=6 {
                        let k = i as f32 / 6.0;
                        let r = (hash(t as i32 / 2, i, 7) & 255) as f32 / 255.0 - 0.5;
                        let off = if i < 6 { r * wild } else { 0.0 };
                        let (nx, ny) = (x + (tx - x) * k + off, y + (ty - y) * k - off);
                        line(px as i32, py as i32, nx as i32, ny as i32, c);
                        (px, py) = (nx, ny);
                    }
                    if g == Gleam::Mend {
                        self.halo(tx, ty, 6.0 + left as f32 * 0.6, 0x40FF5060);
                    }
                }
                Gleam::Ring(r) => {
                    let k = 1.0 - left as f32 / 24.0;
                    self.halo(x, y, r * 1.2, 0x60A0E030);
                    circ(x as i32, y as i32, (r * k.max(0.35)) as i32, 0xA0D8FFC0);
                }
            }
        }
    }

    /// A foe's shot, over the darkness, with blending set to add.
    pub(crate) fn draw_foe_shot(&self, s: &Shot) {
        let v = s.vx.hypot(s.vy).max(1.0);
        let (c, si) = (s.vx / v, s.vy / v);
        let (x, y) = (s.x as i32, s.y as i32);
        let back = |r: f32| ((s.x - c * r) as i32, (s.y - si * r) as i32);
        match s.kind {
            ShotKind::Dart => {
                blend(Blend::Alpha);
                let fade = if s.id & STUCK != 0 { (s.life * 4).min(200) as u8 } else { 255 };
                let ((ax, ay), (bx, by)) = (back(9.0), back(7.0));
                line(ax, ay, x, y, with_alpha(0xB08A60FF, fade));
                line(ax, ay, bx, by, with_alpha(0xF0F0F0FF, fade));
                pset(x, y, with_alpha(0xFFFFFFFF, fade));
                blend(Blend::Add);
                if s.id & HOT != 0 {
                    self.halo(s.x, s.y, 10.0, 0xFF802070);
                    self.halo(s.x, s.y, 3.0, 0xFFE080FF);
                }
            }
            ShotKind::Web => {
                blend(Blend::Alpha);
                let a = self.t as f32 * 0.3;
                circfill(x, y, 2, 0xE4E4F0FF);
                for i in 0..5 {
                    let b = a + i as f32 * TAU / 5.0;
                    line(x, y, (s.x + math::cos(b) * 5.0) as i32, (s.y + math::sin(b) * 5.0) as i32, 0xC8C8DCC0);
                }
                blend(Blend::Add);
            }
            ShotKind::Shard => {
                self.halo(s.x, s.y, 9.0, 0x4090FF60);
                blend(Blend::Alpha);
                let ((ax, ay), (bx, by)) = (back(-3.0), back(5.0));
                line(ax, ay, bx, by, 0x9CD8FFFF);
                line(x, y, ax, ay, 0xFFFFFFFF);
                blend(Blend::Add);
            }
            ShotKind::Orb => {
                let k = math::sin(self.t as f32 * 0.3) * 1.5;
                self.halo(s.x, s.y, 13.0 + k, 0xA050FF80);
                self.halo(s.x, s.y, 5.0, 0xF0C0FFFF);
            }
            ShotKind::Spit if s.id & SLAG == 0 => {
                self.halo(s.x, s.y, 9.0, 0x80FF3050);
                self.halo(s.x, s.y, 4.0, 0xD0FF70FF);
                let (bx, by) = back(6.0);
                self.halo(bx as f32, by as f32, 3.0, 0x90E040A0);
            }
            _ => {
                self.halo(s.x, s.y, 14.0, 0xFF702860);
                self.halo(s.x, s.y, 5.0, 0xFFE080FF);
            }
        }
    }
}
