//! Drawing the player, what they hold, and what they let fly.

use crate::art::Pic;
use crate::class_view::ghost_sweep;
use crate::game::*;
use crate::icons::Icon;
use crate::sim::*;
use crate::specials::*;
use crate::tools::PULL;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use amigo_sdk::*;

/// The colour of a class's trail, and of each element and kind of harm.
const TRAILS: [u32; 9] = [0xA0C8FFD0, 0x90FFC0D0, 0xFFC890E0, 0xFFE8A0E0, 0xD8F0A0C0, 0xC8A0FFC0, 0x90E0F0D0, 0xC8D0E0D0, 0xF0B890C0];
pub fn element_color(e: Element) -> u32 {
    [0xFF9040FF, 0x8CDCFFFF, 0xB9F25AFF, 0xEBCB82FF][e as usize]
}
pub fn harm_color(h: Harm) -> u32 {
    match h {
        Harm::Plain => PAPER,
        Harm::Crit => GOLD,
        Harm::Fire => 0xFF9A50FF,
        Harm::Frost => 0x9CE0FFFF,
        Harm::Poison => 0x9CE870FF,
        Harm::Shock => 0xFFF6A0FF,
        Harm::Bleed => 0xFF7078FF,
        Harm::Acid => 0xC8F060FF,
    }
}

impl Game {
    /// Draws a weapon gripped at a point, pointing along `a`.
    pub(crate) fn held(&self, w: &Pic, x: f32, y: f32, a: f32, tint: u32) {
        let m = Xform::translate(-w.w as f32 / 2.0, 1.0 - w.h as f32).rotate(a + FRAC_PI_2).then_translate(x, y);
        image(w).draw_xf(&m, tint, 0);
    }

    pub(crate) fn draw_player(&self, run: &Run) {
        let p = &run.p;
        let stone = p.stony();
        if p.safe > 0 && !stone && p.dodge == 0 && p.step == 0 && self.t / 3 % 2 == 0 {
            return;
        }
        let pics = &self.players[p.class as usize];
        let frame = if !p.a.ground {
            3
        } else if p.a.vx.abs() > 12.0 {
            1 + (p.walk_t / 9.0) as usize % 2
        } else {
            0
        };
        let (fx, fy) = (p.a.x + 4.0, p.a.y + 14.0);
        // Squash on landing, stretch in the air.
        let sq = if p.landed > 0 { p.landed as f32 * 0.03 } else if !p.a.ground { -(p.a.vy.abs() * 0.0005).min(0.15) } else { 0.0 };
        let mut m = Xform::translate(-6.0, -14.0).scale(p.a.face * (1.0 + sq), 1.0 - sq);
        if p.dodge > 0 {
            let turn = (13 - p.dodge) as f32 / 13.0 * TAU * p.a.face;
            m = m.then_translate(0.0, 7.0).rotate(turn).then_translate(0.0, -7.0);
        } else {
            m = m.rotate(p.a.vx * 0.0012);
        }
        let img = image(&pics[frame]);
        if p.step > 0 {
            // Afterimages trail a shadowstep, and a drill.
            let tint = if p.class == Class::Pick { 0x90E0F000 } else { 0x5AFFB400 };
            for i in 1..5 {
                let k = i as f32 * 6.0;
                let d = p.a.vx.hypot(p.a.vy).max(1.0);
                img.draw_xf(&m.then_translate(fx - p.a.vx / d * k, fy - p.a.vy / d * k), tint | (140 - i * 28), 0);
            }
        }
        let at = m.then_translate(fx, fy);
        img.draw_xf(&at, if p.status.frozen > 0 { 0x90D0FFFF } else if stone { 0x8C8C94FF } else { WHITE_TINT }, 0);
        if p.flash > 0 || p.shine > 40 {
            blend(Blend::Add);
            img.draw_xf(&at, if p.flash > 0 { 0xFF6060FF } else { 0xFFE080FF }, 0);
            blend(Blend::Alpha);
        }
        self.ails(&p.a, &p.status, self.t);
        if p.dodge > 0 {
            return;
        }
        self.draw_held(run);
    }

    /// The weapon in the player's hand, and its trail.
    fn draw_held(&self, run: &Run) {
        let p = &run.p;
        let w = &self.weapons[p.class as usize];
        let (mx, my) = p.a.mid();
        let turned = |rest: f32| if p.a.face < 0.0 { PI - rest } else { rest };
        // How far through the blow, from -1 to 1.
        let sweep = |s: &Swing| {
            let (wind, swing, rec) = p.timing();
            if s.t < wind {
                -1.0 - 0.25 * s.t as f32 / wind as f32
            } else if s.t < wind + swing {
                -1.0 + 2.0 * (s.t - wind + 1) as f32 / swing as f32
            } else {
                1.0 - 0.6 * (s.t - wind - swing) as f32 / rec as f32
            }
        };
        let hand = |a: f32, d: f32| (mx + math::cos(a) * d + p.a.face, my + 1.0 + math::sin(a) * d);
        match p.class {
            Class::Spear => {
                if run.spear_out() {
                    return;
                }
                let (a, push) = match p.swing {
                    Some(s) => {
                        let k = sweep(&s);
                        self.thrust(p, &s, k);
                        (s.angle, -9.0 + k * 9.0)
                    }
                    None => (turned(-1.15), -10.0),
                };
                let (x, y) = hand(a, push);
                self.held(w, x, y, a, WHITE_TINT);
            }
            Class::Bow => {
                let (a, pull, nocked) = match p.swing {
                    Some(s) => {
                        let wind = p.timing().0;
                        (s.angle, if s.t < wind { s.t as f32 / wind as f32 } else { 0.0 }, s.t < wind)
                    }
                    None => (if self.mouse { p.aim } else { turned(0.35) }, 0.0, false),
                };
                self.draw_bow(w, hand(a, 5.0), a, pull, nocked);
            }
            Class::Flail => self.draw_flail(run),
            Class::Mason => self.draw_mason(run, hand),
            Class::Staff => {
                let raise = p.swing.map_or(0.0, |s| (s.t as f32 / p.timing().0 as f32).min(1.0));
                let a = if p.pour > 0 || p.swing.is_some() { p.aim } else { turned(-1.2) };
                let (x, y) = hand(a, if p.pour > 0 { 2.0 } else { -4.0 + 6.0 * raise });
                self.held(w, x, y, a, WHITE_TINT);
                let c = element_color(p.element);
                let tip = (x + math::cos(a) * 14.0, y + math::sin(a) * 14.0);
                circfill(tip.0 as i32, tip.1 as i32, 1, c);
                blend(Blend::Add);
                self.halo(tip.0, tip.1, 7.0 + raise * 5.0 + math::sin(self.t as f32 * 0.2), (c & !255) | 150);
                blend(Blend::Alpha);
            }
            _ => {
                let a = match p.swing {
                    _ if p.quake => FRAC_PI_2,
                    _ if p.step > 0 && p.class == Class::Pick => p.step_dir.1.atan2(p.step_dir.0) + math::sin(self.t as f32 * 1.4) * 0.5,
                    Some(s) => {
                        let (wind, swing, _) = p.timing();
                        let k = sweep(&s);
                        if s.t >= wind && s.t < wind + swing + 3 {
                            self.trail(p.reach(), p.class.stats().arc, self.trail_tint(p), &s, (mx, my), k.min(1.0));
                        }
                        s.angle + s.side * p.class.stats().arc * k
                    }
                    None => turned(if p.class == Class::Hammer { -2.3 } else { 0.5 }),
                };
                let (x, y) = hand(a, 3.0);
                self.held(w, x, y, a, WHITE_TINT);
            }
        }
    }

    /// The colour of the player's trail: their class's, or a fitted element's.
    pub(crate) fn trail_tint(&self, p: &Player) -> u32 {
        let hot = [Mod::Flaming, Mod::Frost, Mod::Venom, Mod::Storm, Mod::Caustic].into_iter().filter(|m| p.mods.contains(m));
        let n = hot.clone().count();
        // Several take turns.
        match hot.clone().nth((self.t / 14) as usize % n.max(1)) {
            Some(m) => (Icon::Mod(m).color() & !255) | 0xE0,
            None => TRAILS[p.class as usize],
        }
    }

    /// The streak a spear leaves along its thrust.
    fn thrust(&self, p: &Player, s: &Swing, k: f32) {
        let (wind, swing, _) = p.timing();
        if s.t < wind || s.t > wind + swing + 2 {
            return;
        }
        let (x, y) = p.a.mid();
        let (c, si) = (math::cos(s.angle), math::sin(s.angle));
        let far = p.reach() * (0.75 + 0.25 * k) + 3.0;
        let at = |r: f32, side: f32, u: f32, v: f32| Vertex { x: x + c * r - si * side, y: y + si * r + c * side, u, v };
        let (a, b, d, e) = (at(6.0, -1.0, 0.0, 0.0), at(far, -3.5, 16.0, 0.0), at(far, 3.5, 16.0, 4.0), at(6.0, 1.0, 0.0, 4.0));
        blend(Blend::Add);
        image(&self.streak).draw_tris(&[a, b, d, a, d, e], self.trail_tint(p), TEX_LINEAR);
        self.halo(x + c * far, y + si * far, 6.0, (self.trail_tint(p) & !255) | 140);
        blend(Blend::Alpha);
    }

    fn draw_bow(&self, w: &Pic, (x, y): (f32, f32), a: f32, pull: f32, nocked: bool) {
        let (c, s) = (math::cos(a), math::sin(a));
        self.held(w, x, y, a, WHITE_TINT);
        let at = |f: f32, side: f32| ((x + c * f - s * side) as i32, (y + s * f + c * side) as i32);
        let (t0, t1, mid) = (at(0.0, -7.0), at(0.0, 7.0), at(-1.0 - pull * 6.0, 0.0));
        line(t0.0, t0.1, mid.0, mid.1, 0xE8E0C8FF);
        line(t1.0, t1.1, mid.0, mid.1, 0xE8E0C8FF);
        if nocked {
            self.draw_arrow(x + c * (6.0 - pull * 6.0), y + s * (6.0 - pull * 6.0), a, false);
        }
    }

    /// An arrow with its tip at a point.
    fn draw_arrow(&self, x: f32, y: f32, a: f32, lit: bool) {
        let (c, s) = (math::cos(a), math::sin(a));
        let at = |d: f32| ((x - c * d) as i32, (y - s * d) as i32);
        let (tip, neck, tail, end) = (at(0.0), at(2.0), at(8.0), at(10.0));
        line(neck.0, neck.1, tail.0, tail.1, 0xB88850FF);
        line(tail.0, tail.1, end.0, end.1, 0xE06050FF);
        line(tip.0, tip.1, neck.0, neck.1, if lit { 0xFFD070FF } else { 0xF0F4FFFF });
    }

    /// The ribbon a weapon leaves behind it: a bent, textured strip.
    pub(crate) fn trail(&self, reach: f32, arc: f32, tint: u32, s: &Swing, (x, y): (f32, f32), k: f32) {
        const N: usize = 8;
        let (near, far) = (reach * 0.45, reach + 3.0);
        let mut mesh = [Vertex::default(); N * 6];
        let at = |i: usize, r: f32, v: f32| {
            let u = i as f32 / N as f32;
            let a = s.angle + s.side * arc * (-1.0 + (k + 1.0) * u);
            Vertex { x: x + math::cos(a) * r, y: y + math::sin(a) * r, u: u * 16.0, v }
        };
        for i in 0..N {
            let (a, b, c, d) = (at(i, near, 0.0), at(i + 1, near, 0.0), at(i + 1, far, 4.0), at(i, far, 4.0));
            mesh[i * 6..i * 6 + 6].copy_from_slice(&[a, b, c, a, c, d]);
        }
        blend(Blend::Add);
        image(&self.streak).draw_tris(&mesh, tint, TEX_LINEAR);
        blend(Blend::Alpha);
    }

    /// What the player left standing about: arrows, the spear, the decoy.
    pub(crate) fn draw_tricks(&self, run: &Run) {
        let k = &run.tricks;
        for &(x, y, a, t) in &k.stuck {
            let quiver = if t < 10 { math::sin(t as f32 * 2.0) * 0.12 } else { 0.0 };
            self.draw_arrow(x, y, a + quiver, false);
        }
        if let Some(l) = &k.lance {
            let quiver = if l.t < 14 { math::sin(l.t as f32 * 1.8) * 0.1 } else { 0.0 };
            // Over the step it makes, which lies level.
            let a = if l.step.is_empty() { l.a } else if math::cos(l.a) < 0.0 { PI } else { 0.0 } + quiver;
            self.held(&self.weapons[Class::Spear as usize], l.x - math::cos(a) * 20.0, l.y - math::sin(a) * 20.0, a, WHITE_TINT);
        }
        if let Some(d) = &k.decoy {
            let img = image(&self.players[run.p.class as usize][if d.a.ground { 0 } else { 3 }]);
            let sway = math::sin(self.t as f32 * 0.25) * 0.12;
            let m = Xform::translate(-6.0, -14.0).scale(d.a.face, 1.0).rotate(sway).then_translate(d.a.x + 4.0, d.a.y + 14.0);
            let fade = if d.t < 60 && d.t / 4 % 2 == 0 { 90 } else { 230 };
            img.draw_xf(&m, 0xF0C89000 | fade, 0);
            let (x, y) = (d.a.x as i32 + 4, d.a.y as i32 - 5);
            text_centered("!", x, y - (self.t / 10 % 2) as i32, GOLD);
        }
        if run.state != State::Dead {
            self.draw_ball(run);
            self.draw_block(run);
        }
    }

    /// The player's shot, over the darkness, with blending set to add.
    pub(crate) fn draw_player_shot(&self, run: &Run, s: &Shot) {
        let a = s.vy.atan2(s.vx);
        let (c, si) = (math::cos(a), math::sin(a));
        match s.kind {
            ShotKind::Crescent | ShotKind::Sliver => {
                let small = s.kind == ShotKind::Sliver;
                let (reach, back, tint) = if small { (11.0, 8.0, 0xD8C0FFB0) } else {
                    // As wide as it cuts, and fainter once it is nearly spent.
                    let c = &CRESCENT[run.p.tier()];
                    let a = (TRAILS[0] & 255) as i32 * s.life.clamp(2, 6) / 6;
                    (c.half as f32 * 1.9 + 4.0, c.half as f32 + 2.0, with_alpha(TRAILS[0], a as u8))
                };
                for side in [1.0, -1.0] {
                    let sw = Swing { t: 0, angle: a, side, combo: 0, id: 0 };
                    self.trail(reach, 1.25, tint, &sw, (s.x - c * back, s.y - si * back), 1.0);
                    blend(Blend::Add);
                }
            }
            ShotKind::Arrow | ShotKind::FireArrow => {
                let lit = s.kind == ShotKind::FireArrow;
                self.streak_behind(s, 18.0, 1.2, if lit { 0xFF9040C0 } else { 0xE8F0FF50 });
                blend(Blend::Alpha);
                self.draw_arrow(s.x, s.y, a, lit);
                blend(Blend::Add);
                if lit {
                    self.halo(s.x, s.y, 9.0, 0xFF903090);
                }
            }
            ShotKind::Lance | ShotKind::Recall => {
                // It comes back spinning.
                let a = if s.kind == ShotKind::Recall { self.t as f32 * 0.7 } else { a };
                self.streak_behind(s, 34.0, 3.0, TRAILS[Class::Spear as usize]);
                blend(Blend::Alpha);
                let d = if s.kind == ShotKind::Recall { 12.0 } else { 20.0 };
                self.held(&self.weapons[Class::Spear as usize], s.x - math::cos(a) * d, s.y - math::sin(a) * d, a, WHITE_TINT);
                blend(Blend::Add);
            }
            ShotKind::Bolt(e) => {
                let tint = element_color(e);
                self.streak_behind(s, 16.0, 3.0, (tint & !255) | 170);
                self.halo(s.x, s.y, 11.0, (tint & !255) | 120);
                self.halo(s.x, s.y, 4.0, 0xFFFFFFE0);
            }
            ShotKind::Flask(t) => {
                blend(Blend::Alpha);
                let spin = self.t as f32 * 0.25;
                let m = Xform::translate(-3.5, -3.5).rotate(spin).then_translate(s.x, s.y);
                image(&self.icons[Icon::Tool(t).at()]).draw_xf(&m, WHITE_TINT, 0);
                blend(Blend::Add);
                self.halo(s.x, s.y, 9.0, (Icon::Tool(t).color() & !255) | 70);
            }
            ShotKind::Shade => self.draw_shade(s),
            ShotKind::Borer => {
                blend(Blend::Alpha);
                let shake = math::sin(self.t as f32 * 1.7) * 1.2;
                self.held(&self.weapons[Class::Pick as usize], s.x - c * 6.0, s.y - si * 6.0 + shake, a + shake * 0.3, WHITE_TINT);
                blend(Blend::Add);
                self.halo(s.x + c * 6.0, s.y + si * 6.0, 13.0, 0xFFC06090);
            }
            _ => {}
        }
    }

    /// A fading streak behind a shot. Meant for additive blending.
    pub(crate) fn streak_behind(&self, s: &Shot, long: f32, half: f32, tint: u32) {
        let v = s.vx.hypot(s.vy).max(1.0);
        let (c, si) = (s.vx / v, s.vy / v);
        let at = |d: f32, side: f32, u: f32, w: f32| Vertex { x: s.x - c * d - si * side, y: s.y - si * d + c * side, u, v: w };
        let (a, b, d, e) = (at(long, -half * 0.3, 0.0, 3.0), at(0.0, -half, 16.0, 3.0), at(0.0, half, 16.0, 4.0), at(long, half * 0.3, 0.0, 4.0));
        image(&self.streak).draw_tris(&[a, b, d, a, d, e], tint, TEX_LINEAR);
    }

    /// Rifts, sparks, blasts and a new level's glow, with blending set to add.
    pub(crate) fn draw_sparks(&self, run: &Run) {
        for r in &run.tricks.rifts {
            let k = 1.0 - r.t as f32 / PULL as f32;
            for i in 0..4 {
                let turn = self.t as f32 * 0.16 + i as f32 * FRAC_PI_2;
                let sw = Swing { t: 0, angle: turn, side: -1.0, combo: 0, id: 0 };
                self.trail(34.0 - 14.0 * k, 0.7, 0xA070FF90, &sw, (r.x, r.y), 1.0);
                blend(Blend::Add);
            }
            self.halo(r.x, r.y, 26.0 - 16.0 * k, 0x9050FFB0);
            self.halo(r.x, r.y, 5.0 + 3.0 * k, 0xFFFFFFFF);
        }
        for f in &self.flashes {
            match f.what {
                Cue::Arc(x0, y0, x1, y1) => {
                    // A crooked line, crooked another way every other frame.
                    let n = ((x1 - x0).hypot(y1 - y0) / 9.0).ceil().clamp(2.0, 14.0) as i32;
                    let (mut px, mut py) = (x0, y0);
                    for i in 1..=n {
                        let u = i as f32 / n as f32;
                        let j = |s: u32| if i == n { 0.0 } else { (crate::gen::hash(i, self.t as i32 / 2, s) & 7) as f32 - 3.5 };
                        let (x, y) = (x0 + (x1 - x0) * u + j(1), y0 + (y1 - y0) * u + j(2));
                        let c = if f.t < 5 { 0xFFFBD0FF } else { 0xB0A060FF };
                        line(px as i32, py as i32, x as i32, y as i32, c);
                        (px, py) = (x, y);
                    }
                    self.halo(x1, y1, 9.0, 0xFFF08040);
                }
                Cue::Burst(x, y, r, h) => {
                    let k = f.t as f32 / f.life as f32;
                    let c = harm_color(h) & !255;
                    self.halo(x, y, r * (0.7 + 0.6 * k), c | (170.0 * (1.0 - k)) as u32);
                    let ring = (r * (0.35 + 0.65 * k)) as i32;
                    circ(x as i32, y as i32, ring, c | (200.0 * (1.0 - k)) as u32);
                }
                Cue::Echo(s) => {
                    if let Some((reach, arc)) = ghost_sweep(run) {
                        let k = -1.0 + 2.0 * (f.t as f32 / f.life as f32);
                        self.trail(reach, arc, 0xB090FF90, &s, run.p.a.mid(), k);
                        blend(Blend::Add);
                    }
                }
                Cue::Block(x, y) => {
                    // Sparks off a shield.
                    for i in 0..5 {
                        let a = crate::gen::hash(i, x as i32, 4) as f32;
                        let (c, s) = (math::cos(a), math::sin(a));
                        let (r0, r1) = (1.0 + f.t as f32, 4.0 + f.t as f32 * 1.6);
                        line((x + c * r0) as i32, (y + s * r0) as i32, (x + c * r1) as i32, (y + s * r1) as i32, 0xFFF4C000 | (240 - f.t as u32 * 30));
                    }
                }
                _ => {}
            }
        }
        if run.p.shine > 0 {
            let (x, y) = run.p.a.mid();
            let k = 1.0 - run.p.shine as f32 / 60.0;
            circ(x as i32, y as i32, (6.0 + 34.0 * k) as i32, 0xFFE08000 | (220.0 * (1.0 - k)) as u32);
            self.halo(x, y, 30.0, 0xFFE08000 | (150.0 * (1.0 - k)) as u32);
        }
    }
}
