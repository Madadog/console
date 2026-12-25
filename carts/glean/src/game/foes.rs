//! How the foes of the Silt look, what a mark adds to an elite, and the
//! last things your skills learned to leave lying about.

use super::*;

/// A chain of short lines through points round `at`, from angle `a` to `b`.
fn arc(at: V2, r: f32, a: f32, b: f32, col: u32) {
    let n = 7;
    let p = |k: i32| px(at + V2::from_angle(a + (b - a) * k as f32 / n as f32) * r);
    for k in 0..n {
        let ((x0, y0), (x1, y1)) = (p(k), p(k + 1));
        line(x0, y0, x1, y1, col);
    }
}

impl Game {
    /// Something moving under the floor: ripples, and an angler's light.
    pub(super) fn draw_under(e: &Enemy, t: f32) {
        let (x, y) = px(e.pos);
        let c = if e.kind == Kind::Boss { boss_col(e.variant) } else { kind_col(e.kind) };
        let r = e.r * 1.1;
        ellipsefill(x, y + 2, r as i32, (r * 0.5) as i32, 0x0000_0060);
        for k in 0..2 {
            let f = (t * 0.9 + k as f32 * 0.5 + e.id as f32 * 0.3) % 1.0;
            ellipse(x, y + 2, (r * (0.6 + f)) as i32, (r * (0.3 + 0.5 * f)) as i32, fade(c, 0.6 * (1.0 - f)));
        }
        let bob = (math::sin(t * 5.0 + e.id as f32) * 1.5) as i32;
        Self::glow(x, y - 5 + bob, 5, GOLD, 0.35);
        rectfill(x, y - 5 + bob, 2, 2, GOLD);
    }

    pub(super) fn draw_silt(e: &Enemy, t: f32, c: u32, dark: u32, x: i32, y: i32) {
        let r = e.r as i32;
        let f = e.facing;
        match e.kind {
            Kind::Polyp => {
                let beat = math::sin(t * 4.5 + e.id as f32 * 1.7).max(0.0);
                let w = r + (beat < 0.3) as i32;
                for k in -1..=1 {
                    let sway = (math::sin(t * 7.0 + k as f32 + e.id as f32) * 1.5) as i32;
                    line(x + k * 2, y + 1, x + k * 2 + sway, y + 4 + (beat * 2.0) as i32, fade(c, 0.7));
                }
                ellipsefill(x, y - 1, w, r - 1, c);
                ellipse(x, y - 1, w, r - 1, dark);
                pset(x - 1, y - 2, WHITE);
            }
            Kind::Crab => {
                // Its shell is a plate on the side it keeps to you.
                let open = e.state != 0;
                for side in [-1.0, 1.0] {
                    let up = if e.state == 1 { 4.0 } else { 0.0 };
                    let (ax, ay) = px(e.pos + f.perp() * (side * (e.r + 1.0)) + f * 3.0);
                    let (bx, by) = px(e.pos + f.perp() * (side * (e.r + 3.0)) + f * (7.0 + up));
                    line(x, y, ax, ay, dark);
                    circfill(bx, by, 2, c);
                    pset(bx, by, INK);
                }
                ellipsefill(x, y, r + 1, r - 1, if open { mix(c, CREAM, 0.5) } else { c });
                ellipse(x, y, r + 1, r - 1, dark);
                let (ex, ey) = px(e.pos + f * 3.0);
                pset(ex - 1, ey, INK);
                pset(ex + 1, ey, INK);
                if !open && e.frozen <= 0.0 {
                    let a = e.aim.angle();
                    for k in 0..3 {
                        arc(e.pos, e.r + 2.0 + k as f32, a - 1.2, a + 1.2, if k == 1 { CREAM } else { mix(c, INK, 0.2) });
                    }
                }
            }
            Kind::Angler => {
                circfill(x, y, r, dark);
                circ(x, y, r, c);
                let gape = if e.state == 1 { 0.9 } else { 0.55 };
                let (mx, my) = px(e.pos - f * 2.0);
                let (ax, ay) = px(e.pos + f.rot(gape) * e.r);
                let (bx, by) = px(e.pos + f.rot(-gape) * e.r);
                trifill(mx, my, ax, ay, bx, by, INK);
                for q in [(ax, ay), (bx, by)] {
                    pset((mx + q.0) / 2, (my + q.1) / 2, CREAM);
                    pset(q.0, q.1, CREAM);
                }
                let (ex, ey) = px(e.pos + f.rot(1.4) * (e.r * 0.6));
                pset(ex, ey, WHITE);
                // The light it hunts by.
                let (lx, ly) = px(e.pos + f * (e.r + 5.0) + v2(0.0, -6.0));
                line(x, y - r, (x + lx) / 2, ly - 1, c);
                line((x + lx) / 2, ly - 1, lx, ly, c);
                Self::glow(lx, ly, 5, GOLD, 0.4);
                rectfill(lx - 1, ly - 1, 2, 2, GOLD);
            }
            Kind::Urchin => {
                // Bristling, it will shed them at a touch.
                let len = if e.bristling() { 5.0 + math::sin(t * 9.0 + e.id as f32) } else { 1.5 };
                for k in 0..10 {
                    let d = V2::from_angle(e.id as f32 + TAU * k as f32 / 10.0);
                    let ((ax, ay), (bx, by)) = (px(e.pos + d * (e.r - 1.0)), px(e.pos + d * (e.r + len)));
                    line(ax, ay, bx, by, if e.bristling() { mix(c, WHITE, 0.3) } else { dark });
                }
                circfill(x, y, r - 1, dark);
                circ(x, y, r - 1, c);
                let (ex, ey) = px(e.pos + f * 2.0);
                rectfill(ex - 1, ey - 1, 2, 2, CREAM);
            }
            _ => {
                // The siren: hair, a pale face, and rings when she sings.
                let sing = e.state != 0;
                for k in 0..5 {
                    let o = k as f32 - 2.0;
                    let sway = math::sin(t * 3.0 + k as f32 * 0.8) * 3.0;
                    let (ax, ay) = px(e.pos + v2(o * 2.0, -2.0));
                    let (bx, by) = px(e.pos + v2(o * 3.0 + sway, e.r + 7.0));
                    line(ax, ay, bx, by, if k % 2 == 0 { dark } else { c });
                }
                ellipsefill(x, y, r - 1, r, c);
                circfill(x, y - 2, r - 3, CREAM);
                pset(x - 2, y - 3, INK);
                pset(x + 2, y - 3, INK);
                if sing {
                    circfill(x, y, 1, INK);
                    blend(Blend::Add);
                    for k in 0..3 {
                        let f = 1.0 - (t * 0.8 + k as f32 / 3.0) % 1.0;
                        circ(x, y, 10 + (62.0 * f) as i32, fade(c, 0.45 * (1.0 - f)));
                    }
                    blend(Blend::Alpha);
                    Self::glow(x, y, r + 8, c, 0.3);
                }
            }
        }
    }

    /// The Lamplighter: jaws, and the lamp that hangs in front of them.
    pub(super) fn draw_lamplighter(e: &Enemy, t: f32, at: V2, look: V2, c: u32, dark: u32) {
        let (x, y) = px(at);
        let r = e.r as i32;
        for side in [-1.0, 1.0] {
            // Fins.
            let (ax, ay) = px(at + look.rot(side * 1.9) * (e.r - 1.0));
            let (bx, by) = px(at + look.rot(side * (2.2 + 0.2 * math::sin(t * 6.0))) * (e.r + 9.0));
            let (cx, cy) = px(at + look.rot(side * 2.5) * (e.r - 1.0));
            trifill(ax, ay, bx, by, cx, cy, dark);
        }
        circfill(x, y, r, dark);
        circ(x, y, r, c);
        let (mx, my) = px(at - look * 2.0);
        let gape = 0.6 + 0.15 * math::sin(t * 4.0);
        let (ax, ay) = px(at + look.rot(gape) * (e.r - 1.0));
        let (bx, by) = px(at + look.rot(-gape) * (e.r - 1.0));
        trifill(mx, my, ax, ay, bx, by, INK);
        for k in [0.4, 0.65, 0.9] {
            for (qx, qy) in [(ax, ay), (bx, by)] {
                pset(mx + ((qx - mx) as f32 * k) as i32, my + ((qy - my) as f32 * k) as i32, CREAM);
            }
        }
        for side in [-1.0, 1.0] {
            let (ex, ey) = px(at + look.rot(side * 1.3) * (e.r * 0.6));
            circfill(ex, ey, 2, CREAM);
            pset(ex, ey, if e.hp < e.max_hp * 0.5 { RED } else { INK });
        }
        let lamp = at + look * (e.r + 11.0) + v2(0.0, -8.0 + math::sin(t * 3.0) * 2.0);
        let (lx, ly) = px(lamp);
        let (hx, hy) = px(at + v2(0.0, -e.r - 9.0) + look * 4.0);
        line(x, y - r, hx, hy, c);
        line(hx, hy, lx, ly - 4, c);
        Self::glow(lx, ly, 16, GOLD, 0.16);
        Self::glow(lx, ly, 8, GOLD, 0.35);
        circfill(lx, ly, 3, GOLD);
        circ(lx, ly, 4, mix(GOLD, INK, 0.4));
    }

    /// The Gleaner: somebody in a cloak like yours, with a sickle, and what
    /// it took from you going round it.
    pub(super) fn draw_gleaner(e: &Enemy, t: f32, at: V2, look: V2, c: u32, orbs: &[u32]) {
        let (x, y) = px(at);
        let r = e.r as i32;
        let cloth = if e.flash > 0.0 { WHITE } else { [0x2F8F_88FF, 0x2470_7EFF, 0x4A2A_5AFF][e.turned.min(2) as usize] };
        // The cloak, longer than it should be.
        for k in -1..=1i32 {
            let sway = math::sin(t * 3.5 + k as f32) * 4.0;
            let (ax, ay) = px(at + look.perp() * (e.r * 0.95) - look * 2.0);
            let (bx, by) = px(at - look.perp() * (e.r * 0.95) - look * 2.0);
            let (dx, dy) = px(at - look * (e.r + 13.0 - 3.0 * k.abs() as f32) + look.perp() * (k as f32 * 9.0 + sway));
            trifill(ax, ay, bx, by, dx, dy, if k == 0 { cloth } else { mix(cloth, INK, 0.3) });
        }
        circfill(x, y, r - 1, mix(cloth, INK, 0.55));
        circ(x, y, r - 1, cloth);
        circfill(x, y - 2, r - 5, 0x0608_0CFF);
        let rage = e.hp < e.max_hp * 0.34;
        for side in [-1.0, 1.0] {
            let (ex, ey) = px(at + look * 4.0 + look.perp() * (side * 3.0) + v2(0.0, -2.0));
            rectfill(ex, ey, 2, 2, if rage { RED } else { c });
        }
        // The sickle, on the side it swings from.
        let swing = math::sin(t * 2.0) * 0.25;
        let hand = at + look.rot(1.2 + swing) * (e.r + 3.0);
        let ((hx, hy), (tx, ty)) = (px(hand - look * 6.0), px(hand + look * 7.0));
        line(hx, hy, tx, ty, 0x9A7A_4AFF);
        let a = look.angle();
        for k in 0..3 {
            arc(hand + look * 7.0 - look.perp() * 7.0, 8.0 - k as f32, a - 1.3, a + 1.5, if k == 0 { WHITE } else { DIM });
        }
        for (k, &col) in orbs.iter().enumerate() {
            let p = at + V2::from_angle(t * 1.6 + TAU * k as f32 / orbs.len() as f32) * (e.r + 12.0);
            let (ox, oy) = px(p);
            Self::glow(ox, oy, 6, col, 0.4);
            circfill(ox, oy, 3, col);
            pset(ox - 1, oy - 1, WHITE);
        }
    }

    /// What an elite's mark does to the floor round it, under its feet.
    pub(super) fn draw_aura(e: &Enemy, t: f32) {
        let (x, y) = px(e.pos);
        let ring = |r: f32, c: u32| {
            circfill(x, y, r as i32, fade(c, 0.06));
            circ(x, y, r as i32, fade(c, 0.35));
            let f = (t * 0.6) % 1.0;
            circ(x, y, (r * f) as i32, fade(c, 0.3 * (1.0 - f)));
        };
        match e.mark {
            Some(Mark::Mending) => ring(MEND_R, HEAL_COL),
            Some(Mark::Numbing) => ring(NUMB_R, 0x9AE0_FFFF),
            Some(Mark::Volatile) => Self::glow(x, y, e.r as i32 + 9, 0xFF6A_2AFF, 0.2 + 0.15 * math::sin(t * 8.0)),
            Some(Mark::Swift) => {
                let (bx, by) = px(e.pos - e.facing * (e.r + 9.0));
                line(x, y - 2, bx, by - 2, fade(WHITE, 0.4));
                line(x, y + 2, bx, by + 2, fade(WHITE, 0.25));
            }
            _ => {}
        }
    }

    /// Over the body: a shell, ice, and an elite's name for what it is.
    pub(super) fn draw_worn(e: &Enemy, t: f32, x: i32, y: i32) {
        let r = e.r as i32;
        if e.shell > 0.0 {
            let f = (e.shell / e.full_shell()).clamp(0.0, 1.0);
            let c = 0x9AE0_FFFF;
            circ(x, y, r + 4, fade(c, 0.35));
            arc(v2(x as f32, y as f32), e.r + 5.0, -FRAC_PI_2, -FRAC_PI_2 + TAU * f, c);
            arc(v2(x as f32, y as f32), e.r + 4.0, -FRAC_PI_2, -FRAC_PI_2 + TAU * f, c);
        }
        if e.mark == Some(Mark::Storming) && (t * 10.0) as i32 % 3 == 0 {
            let k = (t * 10.0) as i32 % 5 - 2;
            line(x + k * 2, y - r - 6, x + k * 2 + 2, y - r - 2, 0xC08A_FFFF);
            line(x + k * 2 + 2, y - r - 2, x + k * 2, y - r + 1, 0xC08A_FFFF);
        }
        if e.frozen > 0.0 {
            let c = 0xBFEC_FFFF;
            rrectfill(x - r - 2, y - r - 2, r * 2 + 4, r * 2 + 4, 3, fade(c, 0.4));
            rrect(x - r - 2, y - r - 2, r * 2 + 4, r * 2 + 4, 3, c);
            line(x - r, y - r + 3, x - r + 3, y - r, WHITE);
        }
        if let Some(m) = e.mark {
            font(FONT_MICRO, 1);
            // An undying one that has died once is only an elite.
            let c = if m == Mark::Undying && e.spent { DIM } else { GOLD };
            // Two that stand together: one name over the other.
            let up = if e.id.is_multiple_of(2) { 13 } else { 20 };
            Self::centred(m.name(), x, y - r - up, fade(c, 0.85));
        }
    }

    pub(super) fn draw_fire(f: &Fire, t: f32) {
        let (x, y) = px(f.pos);
        let a = (f.life / 0.5).min(1.0);
        let c = 0xFF7A_2AFF;
        ellipsefill(x, y, f.r as i32, (f.r * 0.7) as i32, fade(c, 0.16 * a));
        for k in 0..4 {
            let d = V2::from_angle(k as f32 * 2.4 + f.pos.x) * (f.r * 0.55);
            let (ax, ay) = px(f.pos + v2(d.x, d.y * 0.7));
            let h = 5 + (math::sin(t * 13.0 + k as f32 * 2.0) * 2.0) as i32;
            trifill(ax - 2, ay, ax + 2, ay, ax, ay - h, fade(c, 0.85 * a));
            pset(ax, ay - 1, fade(GOLD, a));
        }
    }

    pub(super) fn draw_hound(h: &Hound, t: f32) {
        if h.life < 0.8 && (t * 14.0) as i32 % 2 == 0 {
            return;
        }
        let c = skill_col(Skill::Hound);
        let (x, y) = px(h.pos);
        let f = h.face;
        let run = math::sin(t * 18.0 + h.pos.x * 0.1) * h.vel.len().min(100.0) * 0.02;
        ellipsefill(x, y + 4, 6, 2, 0x0000_0070);
        Self::glow(x, y, 9, c, 0.18);
        let (bx, by) = px(h.pos - f * 4.0);
        let (qx, qy) = px(h.pos + f * 3.0);
        for (o, s) in [(3.0, 1.0), (-4.0, -1.0)] {
            // Legs, out of step.
            let (lx, ly) = px(h.pos + f * (o + s * run) + v2(0.0, 5.0));
            line(px(h.pos + f * o).0, y, lx, ly, mix(c, INK, 0.4));
        }
        circfill(bx, by, 3, mix(c, INK, 0.25));
        circfill(qx, qy, 3, c);
        let (nx, ny) = px(h.pos + f * 7.0 + v2(0.0, -2.0));
        circfill(nx, ny, 2, c);
        pset(nx - 1, ny - 3, c);
        pset(nx + 1, ny - 3, c);
        pset(nx, ny, 0x5FE3_FFFF);
        let (tx, ty) = px(h.pos - f * 9.0 + v2(0.0, -3.0 + math::sin(t * 12.0) * 2.0));
        line(bx, by, tx, ty, c);
    }

    /// A spike thrown up by SPIRE: `f` runs from 1, out of the floor, to 0.
    pub(super) fn draw_spike(pos: V2, r: f32, f: f32) {
        let (x, y) = px(pos);
        let c = skill_col(Skill::Spire);
        let h = (r * 1.9 * (f * 1.6).min(1.0)) as i32;
        let w = (r * 0.42) as i32 + 1;
        ellipsefill(x, y + 1, w + 2, 2, fade(0x0000_00FF, 0.4 * f));
        trifill(x - w, y + 1, x + w, y + 1, x, y - h, fade(mix(c, INK, 0.35), (f * 3.0).min(1.0)));
        trifill(x - w, y + 1, x, y + 1, x, y - h, fade(c, (f * 3.0).min(1.0)));
    }
}
