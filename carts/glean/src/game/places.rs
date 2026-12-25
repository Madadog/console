//! What rooms look like past their walls: the floors that do something, the
//! forge, the stranger and the trial.

use super::*;

/// How a tile of special floor is painted, pixel by pixel: a colour and how
/// brightly, or nothing where the plain floor shows.
pub(super) fn ground_px(kind: u8, x: i32, y: i32, th: u32, n: f32) -> Option<(u32, f32)> {
    let d = v2(x as f32 - 7.5, y as f32 - 7.5).len();
    match kind {
        BRAMBLE => {
            let a = (x * 2 + y + (th & 15) as i32) % 9;
            let b = (x - y * 2 + ((th >> 4) & 15) as i32).rem_euclid(11);
            // Two sets of stems over one another, and a thorn here and there.
            Some(if a == 0 {
                (0x3C5C30, if n > 0.9 { 1.9 } else { 0.95 })
            } else if b == 0 {
                (0x2E4A2A, 0.95)
            } else if a == 1 || b == 1 {
                (0x121C10, 1.0)
            } else {
                (0x1C2D1B, 0.9 + n * 0.2)
            })
        }
        VENT if d < 7.6 => Some(if d > 6.3 {
            (0x7A5240, 0.9 + n * 0.2)
        } else if y % 4 < 2 {
            (0x140A08, 1.0)
        } else {
            (0x4A3A34, 0.9 + n * 0.2)
        }),
        RIFT if d < 7.6 => Some((0x140D26, 0.8 + n * 0.4)),
        NORTH | SOUTH => {
            let wave = math::sin(x as f32 * 0.8 + (th & 7) as f32) * 0.12;
            Some((0x17404E, 1.0 + wave + (n - 0.5) * 0.14))
        }
        _ => None,
    }
}

impl Game {
    /// The floors that move: currents running, rifts turning, vents heating.
    pub(super) fn draw_ground(&self) {
        let s = &self.sim;
        let t = self.t;
        let (x0, y0) = ((self.cam.x / TILE) as usize, (self.cam.y / TILE) as usize);
        for ty in y0..(y0 + 15).min(RH) {
            for tx in x0..(x0 + 26).min(RW) {
                let g = s.ground[ty * RW + tx];
                let (x, y) = (tx as i32 * 16, ty as i32 * 16);
                match g {
                    NORTH | SOUTH if (tx + ty) % 2 == 0 => {
                        let up = if g == NORTH { -1 } else { 1 };
                        let run = ((t * 1.7 + (hash(tx as u32, ty as u32, 7) & 7) as f32 / 8.0) % 1.0 * 16.0) as i32;
                        let at = y + 8 + up * (run - 8);
                        let a = 0.85 * (1.0 - (run - 8).abs() as f32 / 9.0);
                        let c = fade(0x5AF0_D8FF, a);
                        line(x + 4, at - up * 3, x + 8, at, c);
                        line(x + 8, at, x + 12, at - up * 3, c);
                    }
                    RIFT => {
                        let c = 0xC58A_FFFF;
                        let live = s.rift(tile_centre(tx, ty)).is_some();
                        let a = if live { 1.0 } else { 0.35 };
                        for k in 0..9 {
                            let f = (t * 0.7 + k as f32 / 9.0) % 1.0;
                            let d = V2::from_angle(t * 3.0 + k as f32 * 0.9 + f * 3.0) * (7.0 * (1.0 - f));
                            pset(x + 8 + d.x as i32, y + 8 + d.y as i32, fade(mix(c, WHITE, f), a));
                        }
                        circ(x + 8, y + 8, 7, fade(c, 0.8 * a));
                        Self::glow(x + 8, y + 8, 10 + (math::sin(t * 4.0) * 1.5) as i32, c, 0.2 * a);
                    }
                    _ => {}
                }
            }
        }
        if s.phase == Phase::Fight {
            for &(p, left) in &s.vents {
                let heat = (1.0 - left / 1.4).clamp(0.0, 1.0);
                let (x, y) = px(p);
                if heat > 0.0 {
                    Self::glow(x, y, 8, 0xFF7A_2AFF, 0.5 * heat);
                }
            }
        }
    }

    /// The forge's fire and anvil, the stranger, or the ring a trial is
    /// fought in.
    pub(super) fn draw_prop(&self) {
        let s = &self.sim;
        let t = self.t;
        let c = room_col(s.room_kind);
        match s.room_kind {
            RoomKind::Forge => {
                let (x, y) = px(centre() + v2(0.0, -38.0));
                let hot = mix(0xFF5A_1AFF, GOLD, 0.5 + 0.5 * math::sin(t * 7.0));
                ellipsefill(x, y + 13, 24, 5, 0x0000_0070);
                // The hearth.
                rrectfill(x - 22, y - 12, 20, 24, 3, 0x3A2E_2CFF);
                rrect(x - 22, y - 12, 20, 24, 3, 0x6A54_4AFF);
                rrectfill(x - 18, y - 2, 12, 12, 2, 0x1A0A_06FF);
                for k in 0..3 {
                    let h = 6 + (math::sin(t * 11.0 + k as f32 * 2.0) * 2.0) as i32;
                    trifill(x - 17 + k * 4, y + 10, x - 13 + k * 4, y + 10, x - 15 + k * 4, y + 10 - h, hot);
                }
                Self::glow(x - 12, y + 4, 18, 0xFF7A_2AFF, 0.2 + 0.06 * math::sin(t * 9.0));
                // The anvil.
                rectfill(x + 9, y + 6, 8, 6, 0x4A50_5CFF);
                rectfill(x + 3, y + 1, 20, 5, 0x8A92_A2FF);
                trifill(x + 3, y + 1, x + 3, y + 5, x - 2, y + 1, 0x8A92_A2FF);
                line(x + 3, y + 1, x + 22, y + 1, WHITE);
                rectfill(x + 8, y - 1, 9, 2, hot);
                Self::glow(x + 12, y - 1, 7, hot, 0.3);
            }
            RoomKind::Stranger => {
                let (x, y) = px(centre());
                let here = s.phase == Phase::Cleared;
                // Candles, lit while there is somebody to talk to.
                for k in 0..6 {
                    let (cx, cy) = px(centre() + V2::from_angle(TAU * k as f32 / 6.0 + 0.5).rot(0.0) * 30.0);
                    rectfill(cx - 1, cy - 3, 2, 5, CREAM);
                    if here {
                        let f = (math::sin(t * 12.0 + k as f32 * 3.0) * 1.0) as i32;
                        Self::glow(cx, cy - 5, 6, GOLD, 0.25);
                        trifill(cx - 1, cy - 4, cx + 1, cy - 4, cx, cy - 7 + f, GOLD);
                    } else {
                        pset(cx, cy - 5, fade(DIM, 0.6));
                    }
                }
                if here {
                    let sway = (math::sin(t * 1.3) * 1.5) as i32;
                    ellipsefill(x, y + 8, 10, 3, 0x0000_0080);
                    trifill(x - 10, y + 8, x + 10, y + 8, x + sway, y - 18, mix(c, INK, 0.45));
                    trifill(x - 4, y + 8, x + 10, y + 8, x + sway, y - 18, mix(c, INK, 0.6));
                    circfill(x + sway, y - 11, 6, mix(c, INK, 0.45));
                    circfill(x + sway, y - 10, 4, 0x0608_0CFF);
                    let look = (s.player.pos - centre()).norm();
                    let lx = x + sway + (look.x * 1.5) as i32;
                    let ly = y - 10 + (look.y * 1.2) as i32;
                    pset(lx - 2, ly, WHITE);
                    pset(lx + 1, ly, WHITE);
                    Self::glow(x, y - 6, 18, c, 0.14 + 0.05 * math::sin(t * 2.0));
                }
            }
            RoomKind::Trial => {
                let Some(tr) = s.trial else { return };
                let c = if tr.broken { mix(RED, INK, 0.4) } else { c };
                let (x, y) = px(centre());
                for r in [44, 47] {
                    circ(x, y, r, fade(c, 0.35));
                }
                for k in 0..12 {
                    let d = V2::from_angle(TAU * k as f32 / 12.0 + if tr.broken { 0.0 } else { t * 0.15 });
                    let ((ax, ay), (bx, by)) = (px(centre() + d * 38.0), px(centre() + d * 44.0));
                    line(ax, ay, bx, by, fade(c, 0.5));
                }
            }
            _ => {}
        }
    }

    /// The vow being kept, along the top.
    pub(super) fn draw_trial(&self) {
        let Some(tr) = self.sim.trial.filter(|_| self.sim.phase == Phase::Fight) else { return };
        font(FONT_MICRO, 1);
        if tr.broken {
            Self::centred("THE VOW IS BROKEN", W / 2, 5, mix(RED, INK, 0.25));
            return;
        }
        let c = room_col(RoomKind::Trial);
        Self::centred(&format!("VOW: {}", tr.vow.desc()), W / 2, 5, c);
        if tr.vow == Vow::Swift {
            let low = tr.t < 6.0 && (self.t * 6.0) as i32 % 2 == 0;
            Self::bar(W / 2 - 40, 14, 80, 3, tr.t / (SWIFT_T + 6.0 * act_of(self.sim.depth) as f32), if low { WHITE } else { c });
            Self::shadow_text(&format!("{:.0}", tr.t.ceil()), W / 2 + 44, 13, c);
        }
    }
}
