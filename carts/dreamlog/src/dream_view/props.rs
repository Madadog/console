//! What stands about: a landmark for each place, and its furniture.
//!
//! Everything is drawn twice (see `art::Pass`), so each piece says its shapes
//! once through [`Pen`], which fills them in the first pass and goes round
//! them in the second.

use super::DreamLook;
use crate::art::*;
use crate::maps::{self, Prop};
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

/// Draws a shape as colour or as its edge, whichever pass this is.
struct Pen {
    fill: bool,
    lead: u32,
}

impl Pen {
    fn bx(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if self.fill { rectfill(x, y, w, h, c) } else { rect(x, y, w, h, self.lead) }
    }
    /// Colour with no line round it.
    fn wash(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if self.fill {
            rectfill(x, y, w, h, c);
        }
    }
    fn shape(&self, p: &[[i32; 2]], c: u32) {
        if self.fill { polyfill(p, c) } else { poly(p, self.lead) }
    }
    fn oval(&self, x: i32, y: i32, rx: i32, ry: i32, c: u32) {
        if self.fill { ellipsefill(x, y, rx, ry, c) } else { ellipse(x, y, rx, ry, self.lead) }
    }
    fn ln(&self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        line(x0, y0, x1, y1, if self.fill { c } else { self.lead })
    }
    /// A line only the pencil draws.
    fn mark(&self, x0: i32, y0: i32, x1: i32, y1: i32) {
        if !self.fill {
            scrawl(x0, y0, x1, y1, self.lead, x0 + y0 * 3);
        }
    }
}

fn pen(pass: Pass, a: i32) -> Pen {
    Pen { fill: pass == Pass::Colour, lead: al(LEAD, a) }
}

pub fn prop(look: &DreamLook, i: usize, pass: Pass, t: u32) {
    let (what, tx, ty, tw, th) = maps::PROPS[look.place][i];
    let (x, y, w, h) = (tx * 16, ty * 16, tw * 16, th * 16);
    let p = pen(pass, 165);
    let foot = y + h;
    let wood = hex(0x86603e);
    match what {
        Prop::Shed => {
            // Gran's: green boards, a felt roof, a light on in it.
            let green = hex(0x5c8a6c);
            p.bx(x + 4, y + 14, w - 8, h - 14, green);
            if p.fill {
                for i in 0..(w - 8) / 6 {
                    line(x + 4 + i * 6, y + 14, x + 4 + i * 6, foot, shade(green, 74));
                }
            }
            p.shape(&[[x, y + 16], [x + 8, y - 12], [x + w - 8, y - 12], [x + w, y + 16]], hex(0x4c4656));
            for i in 1..4 {
                p.mark(x + 7 - i * 2, y - 12 + i * 7, x + w - 7 + i * 2, y - 12 + i * 7);
            }
            p.bx(x + 38, y + 24, 20, h - 24, hex(0x3e6450));
            p.mark(x + 40, y + 26, x + 56, foot - 4);
            // The window. Somebody has left a lamp on.
            p.bx(x + 74, y + 26, 16, 14, hex(0xffe08a));
            p.ln(x + 82, y + 26, x + 82, y + 39, hex(0x3e6450));
            p.ln(x + 74, y + 33, x + 89, y + 33, hex(0x3e6450));
            p.bx(x + 54, y + 44, 2, 3, hex(0xd8b860));
            // A spade's worth of tools against the side.
            p.ln(x + 12, y + 26, x + 14, foot - 2, wood);
            p.ln(x + 20, y + 28, x + 19, foot - 2, wood);
        }
        Prop::Glasshouse => {
            let glass = hex(0x9ccac8);
            p.wash(x + 2, y + 6, w - 4, h - 6, al(glass, 120));
            p.shape(&[[x + 2, y + 8], [x + 12, y - 10], [x + w - 12, y - 10], [x + w - 2, y + 8]], al(shade(glass, 120), 150));
            for i in 0..6 {
                let px = x + 2 + i * (w - 5) / 5;
                p.ln(px, y + 8, px, foot, hex(0xe0e8e0));
                p.ln(x + 12 + i * (w - 25) / 5, y - 10, px, y + 8, hex(0xe0e8e0));
            }
            p.ln(x + 2, y + 30, x + w - 3, y + 30, hex(0xe0e8e0));
            p.bx(x + 2, foot - 12, w - 4, 12, hex(0x8a6a58));
            if p.fill {
                // Tomatoes, gone over.
                for i in 0..7 {
                    circfill(x + 10 + i * 10, y + 36 + (hash(i, 3) % 8) as i32, 4, hex(0x4c7a48));
                    circfill(x + 11 + i * 10, y + 38 + (hash(i, 4) % 8) as i32, 1, hex(0xd8543c));
                }
            }
        }
        Prop::Canes => {
            // A row of tripods, with beans going up them.
            for i in 0..th {
                let fy = y + i * 16 + 14;
                let c = hex(0xc8a868);
                p.ln(x + 1, fy, x + 9, fy - 26, c);
                p.ln(x + 14, fy, x + 6, fy - 26, c);
                p.ln(x + 8, fy + 1, x + 8, fy - 27, shade(c, 80));
                if p.fill {
                    for k in 0..7 {
                        let h = hash(tx * 40 + i * 8 + k, ty);
                        let (lx, ly) = (x + 3 + (h % 10) as i32, fy - 3 - k * 3);
                        circfill(lx, ly, 2, if h & 64 == 0 { hex(0x4e8a44) } else { hex(0x6aa850) });
                        if h % 5 == 0 {
                            pset(lx + 1, ly - 1, hex(0xf07060));
                        }
                    }
                }
            }
            p.ln(x + 7, y - 13, x + 7, foot - 28, hex(0xd8c090));
        }
        Prop::Compost => {
            p.oval(x + w / 2, foot - 15, w / 2 - 1, 19, hex(0x6a4a34));
            if p.fill {
                for i in 0..26 {
                    let h = hash(i, 71);
                    let (cx, cy) = (x + 5 + (h % 38) as i32, foot - 27 + (h >> 8 & 15) as i32);
                    rectfill(cx, cy, 3, 1, [hex(0x8a9a4a), hex(0x9a6a3c), hex(0xc88a4a)][(h >> 16) as usize % 3]);
                }
            }
            for i in 0..4 {
                p.ln(x + 1 + i * 15, foot - 16, x + 1 + i * 15, foot, wood);
            }
            p.ln(x, foot - 10, x + w - 1, foot - 10, wood);
        }
        Prop::Butt => {
            p.bx(x + 4, y - 2, w - 8, h + 1, hex(0x3c6a72));
            p.oval(x + w / 2, y - 2, w / 2 - 4, 5, hex(0x8ac0d4));
            p.mark(x + 4, y + 9, x + w - 5, y + 9);
            p.mark(x + 4, y + 20, x + w - 5, y + 20);
        }
        Prop::Barrow => {
            p.shape(&[[x + 3, y - 1], [x + 25, y - 1], [x + 20, y + 9], [x + 8, y + 9]], hex(0x4a8a5a));
            p.oval(x + 6, foot - 4, 3, 3, hex(0x3a3440));
            p.ln(x + 20, y + 7, x + 31, y + 4, wood);
            p.ln(x + 19, y + 9, x + 21, foot - 1, wood);
        }
        Prop::Bench => {
            p.bx(x + 2, y - 4, w - 4, 5, hex(0x7a8aa8));
            p.bx(x + 1, y + 5, w - 2, 5, hex(0x8a9ab8));
            p.ln(x + 5, y + 10, x + 5, foot - 1, hex(0x4a5268));
            p.ln(x + w - 6, y + 10, x + w - 6, foot - 1, hex(0x4a5268));
        }
        Prop::Clock => {
            // Four faces on a post, and the canopy off it. 23:39, and working.
            let cx = x + w / 2;
            p.bx(cx - 4, y - 12, 8, h + 12, hex(0x3c4a78));
            p.bx(cx - 10, foot - 6, 20, 6, hex(0x2c3658));
            p.oval(cx, y - 24, 17, 17, hex(0x2c3658));
            p.oval(cx, y - 24, 14, 14, hex(0xfff0cc));
            let ink = if p.fill { hex(0x1c2030) } else { al(LEAD, 230) };
            for i in 0..12 {
                let a = i as f32 * core::f32::consts::FRAC_PI_6;
                pset(cx + (sin(a) * 11.0) as i32, y - 24 - (cos(a) * 11.0) as i32, ink);
            }
            // The minute hand has been about to get there for a while.
            let m = 39.0 + if t % 120 < 6 { 0.4 } else { 0.0 };
            let (ma, ha) = (m / 60.0 * core::f32::consts::TAU, (11.0 + m / 60.0) / 12.0 * core::f32::consts::TAU);
            line(cx, y - 24, cx + (sin(ma) * 11.0) as i32, y - 24 - (cos(ma) * 11.0) as i32, ink);
            line(cx, y - 24, cx + (sin(ha) * 7.0) as i32, y - 24 - (cos(ha) * 7.0) as i32, ink);
            p.wash(x - 14, y - 2, w + 28, 3, hex(0x54628c));
            p.mark(x - 14, y - 2, x + w + 14, y - 2);
            for s in [-1, 1] {
                p.ln(cx + s * 4, y + 8, cx + s * 30, y - 2, hex(0x3c4a78));
            }
        }
        Prop::Tickets => {
            p.bx(x + 2, y - 14, 13, 28, hex(0x5a6a94));
            p.bx(x + 4, y - 11, 9, 7, hex(0x9ae0a8));
            p.bx(x + 6, y + 2, 5, 3, hex(0x181824));
            p.bx(x + 18, y - 2, 11, 16, hex(0x6a7488));
            p.oval(x + 23, y - 2, 5, 2, hex(0x20202c));
        }
        Prop::Lockers => {
            let c = if look.place == 4 { hex(0x5aa6b0) } else { hex(0x7a84a0) };
            if tw >= th {
                p.bx(x, y - 12, w, 26, c);
                for i in 0..w / 8 {
                    p.ln(x + i * 8, y - 12, x + i * 8, y + 13, shade(c, 60));
                    p.wash(x + i * 8 + 2, y - 9, 4, 1, shade(c, 60));
                    p.wash(x + i * 8 + 5, y, 1, 3, hex(0xf0f0e0));
                }
            } else {
                // Seen end on: a tall back, one after another.
                p.bx(x + 2, y - 14, 12, h + 12, c);
                p.wash(x + 2, y - 14, 12, 3, shade(c, 130));
                for i in 0..th * 2 {
                    p.ln(x + 2, y - 6 + i * 8, x + 13, y - 6 + i * 8, shade(c, 62));
                    p.wash(x + 11, y - 3 + i * 8, 1, 3, hex(0xf0f0e0));
                }
            }
        }
        Prop::Kiosk => {
            p.bx(x + 1, y - 10, w - 2, h + 10, hex(0x4a5a80));
            p.bx(x + 4, y + 2, w - 8, 10, hex(0x20243a));
            p.bx(x - 2, y - 14, w + 4, 6, hex(0xb84a3c));
            for i in 0..6 {
                p.wash(x - 2 + i * 6, y - 14, 3, 6, hex(0xf0e4d0));
            }
            p.mark(x + 4, y + 18, x + w - 5, y + 18);
        }
        Prop::Buffers => {
            p.bx(x, y + 4, w, h - 6, hex(0x5a5060));
            for i in 0..4 {
                p.shape(&[[x + i * 8, y + 4], [x + i * 8 + 4, y + 4], [x + i * 8 + 8, y + 12], [x + i * 8 + 4, y + 12]], if i % 2 == 0 { hex(0xe8c040) } else { hex(0x242028) });
            }
            p.oval(x + 7, y + 20, 4, 4, hex(0xd84a38));
            p.oval(x + w - 8, y + 20, 4, 4, hex(0xd84a38));
        }
        Prop::Case | Prop::Cabinet => {
            let c = if what == Prop::Case { hex(0x8a5c36) } else { hex(0x9a7448) };
            p.bx(x, y - 20, w, h + 20, c);
            p.wash(x, y - 20, w, 3, shade(c, 130));
            let face = foot - 26;
            if what == Prop::Case {
                for row in 0..2 {
                    p.wash(x + 2, face + row * 12, w - 4, 10, hex(0x1c120c));
                    if p.fill {
                        let mut at = x + 2;
                        let mut i = tx * 31 + row * 17 + ty;
                        while at < x + w - 4 {
                            let k = hash(i, 9);
                            let (bw, bh) = (2 + (k % 3) as i32, 6 + (k >> 5) as i32 % 4);
                            let cs = [0x9a443c, 0x44684e, 0x746496, 0xb8965a, 0x4a5a7a, 0x84563c, 0xa89a7a];
                            rectfill(at, face + row * 12 + 10 - bh, bw.min(x + w - 2 - at), bh, hex(cs[(k >> 9) as usize % 7]));
                            at += bw + (k >> 14 & 7 == 0) as i32 * 2;
                            i += 1;
                        }
                    }
                    p.mark(x + 1, face + row * 12 + 10, x + w - 2, face + row * 12 + 10);
                }
            } else {
                for row in 0..3 {
                    for col in 0..w / 16 {
                        p.bx(x + col * 16 + 2, face + row * 8, 12, 7, shade(c, 88));
                        p.wash(x + col * 16 + 7, face + row * 8 + 3, 2, 1, hex(0xf0d890));
                    }
                }
            }
        }
        Prop::Steps => {
            // Library steps, and nobody up them.
            for i in 0..4 {
                p.bx(x + 6 + i * 9, foot - 7 - i * 7, 10, 7 + i * 7, shade(hex(0x9a7044), 96 - i * 7));
            }
            p.ln(x + 41, foot - 28, x + 41, foot - 44, hex(0xc8a050));
        }
        Prop::Desk => desk(&p, x, y, w, foot),
        Prop::Boiler => {
            let c = hex(0x5a7a86);
            p.bx(x + 6, y + 2, w - 12, h - 6, c);
            p.oval(x + w / 2, y + 2, w / 2 - 6, 8, shade(c, 125));
            p.bx(x + 10, foot - 20, 14, 12, hex(0x1c1c24));
            p.wash(x + 12, foot - 14 + (t / 8 % 2) as i32, 10, 5, hex(0xff9040));
            p.oval(x + 42, y + 20, 6, 6, hex(0xf0ece0));
            let a = -0.9 + 0.15 * sin(t as f32 * 0.09);
            line(x + 42, y + 20, x + 42 + (sin(a) * 5.0) as i32, y + 20 - (cos(a) * 5.0) as i32, hex(0xc03030));
            p.bx(x + w - 6, y + 8, 20, 5, hex(0x8aa0a8));
        }
        Prop::Pipes => {
            for i in 0..3 {
                p.bx(x + 1 + i * 5, y - 6, 4, h + 4, hex(0x8aa0a8));
            }
            p.oval(x + 8, y + 18, 5, 5, hex(0xc84a40));
        }
        Prop::Loungers => {
            // Plastic chairs, stacked, as nobody is in.
            for i in 0..4 {
                p.shape(&[[x + 4, foot - 6 - i * 5], [x + 26, foot - 6 - i * 5], [x + 28, foot - 18 - i * 5], [x + 24, foot - 18 - i * 5], [x + 23, foot - 9 - i * 5], [x + 4, foot - 9 - i * 5]], hex(0xe8a040));
            }
            p.ln(x + 6, foot - 5, x + 5, foot, hex(0xa0a8b0));
            p.ln(x + 24, foot - 5, x + 25, foot, hex(0xa0a8b0));
        }
        Prop::Board => {
            // The board: out over the deep end, with nobody on it.
            let my = y + h / 2;
            if p.fill {
                rectfill(x - 10, my + 6, 34, 6, al(hex(0x04040a), 110));
            }
            p.bx(x - 14, my - 6, w + 6, 8, hex(0xf4f8f8));
            for i in 0..5 {
                p.ln(x - 10 + i * 4, my - 5, x - 10 + i * 4, my, hex(0x5ac0d0));
            }
            p.bx(x + 24, my - 26, 3, 34, hex(0xa8bcc4));
            p.bx(x + 36, my - 26, 3, 34, hex(0xa8bcc4));
            for i in 0..4 {
                p.ln(x + 25, my - 8 + i * 5, x + 37, my - 8 + i * 5, hex(0xd8e4e8));
            }
        }
        Prop::Furnace => furnace(&p, x, y, w, foot, t),
        Prop::Ladle => {
            p.shape(&[[x + 6, y + 2], [x + w - 7, y + 2], [x + w - 12, foot - 3], [x + 11, foot - 3]], hex(0x5a5058));
            p.oval(x + w / 2, y + 2, w / 2 - 7, 5, hex(0x2a2024));
            p.wash(x + 14, y + 1, w - 28, 3, hex(0x7a3420));
            p.ln(x + 4, y - 12, x + 4, y + 12, hex(0x7a7078));
            p.ln(x + w - 5, y - 12, x + w - 5, y + 12, hex(0x7a7078));
            p.ln(x + 4, y - 12, x + w - 5, y - 12, hex(0x7a7078));
            p.ln(x + w / 2, y - 12, x + w / 2, y - 60, hex(0x4a4450));
        }
        Prop::Anvil => {
            p.shape(&[[x + 1, y + 12], [x + w - 1, y + 10], [x + w - 1, y + 20], [x + 22, y + 24], [x + 22, y + 32], [x + 27, y + 40], [x + 5, y + 40], [x + 10, y + 32], [x + 10, y + 22]], hex(0x6a6878));
            p.ln(x + 1, y + 13, x + w - 2, y + 11, hex(0xa8a8b8));
            p.bx(x + 4, y + 40, 24, 7, wood);
        }
        Prop::Press => {
            p.bx(x + 2, y - 14, w - 4, h + 12, hex(0x4e5a4c));
            p.bx(x + 7, y + 6, w - 14, 18, hex(0x1a1a20));
            p.bx(x + 12, y - 2, 8, 16, hex(0x9a98a4));
            p.oval(x + 16, y - 14, 10, 4, hex(0x6a7a66));
            p.ln(x + w - 5, y + 2, x + w + 4, y - 8, hex(0xc83c30));
        }
        Prop::Trolley => {
            p.bx(x + 1, y + 1, w - 2, 7, hex(0x6a5048));
            p.oval(x + 7, foot - 4, 3, 3, hex(0x2c282c));
            p.oval(x + w - 8, foot - 4, 3, 3, hex(0x2c282c));
            p.bx(x + 6, y - 5, 8, 6, hex(0x8a8290));
            p.bx(x + 16, y - 5, 8, 6, hex(0x8a8290));
        }
        Prop::Cards => {
            // Clocking-in cards, all in.
            p.bx(x + 2, y - 12, w - 4, 26, hex(0x5a4234));
            for i in 0..9 {
                p.bx(x + 6 + i * 6, y - 8, 4, 9, hex(0xe8d8b0));
                p.bx(x + 6 + i * 6, y + 4, 4, 9, hex(0xe8d8b0));
            }
        }
        Prop::Mould => {
            // A shape pressed in sand: what it is for has been forgotten.
            let c = hex(0x4a3628);
            match tx % 4 {
                0 => p.oval(x + w / 2, y + h / 2, 15, 15, c),
                1 => p.bx(x + 8, y + 16, w - 16, 14, c),
                2 => {
                    p.oval(x + w / 2, y + h / 2, 17, 17, c);
                    p.oval(x + w / 2, y + h / 2, 7, 7, hex(0xa07a54));
                }
                _ => p.shape(&[[x + 8, y + 10], [x + 40, y + 10], [x + 30, y + 24], [x + 40, y + 38], [x + 8, y + 38], [x + 18, y + 24]], c),
            }
        }
        Prop::Shelter => {
            // Hill Top. A bench, a roof, and a light that works. It's glass
            // at the back, for the view.
            let iron = hex(0x2c3a5e);
            p.wash(x + 2, y - 6, w - 4, h + 2, al(hex(0xffe4b0), 90));
            for i in 0..4 {
                let px = x + 2 + i * (w - 7) / 3;
                p.bx(px, y - 8, 3, h + 6, iron);
            }
            p.wash(x + 5, y + h / 2 - 6, w - 10, 1, al(hex(0xffffff), 90));
            if p.fill {
                for i in 0..3 {
                    let px = x + 7 + i * (w - 7) / 3;
                    line(px, y + 10, px + 9, y - 5, al(hex(0xffffff), 100));
                }
            }
            p.wash(x + 5, y - 7, w - 10, 2, hex(0xfff6d8));
            p.bx(x + 23, y, 11, 14, hex(0xf4ecd8));
            p.mark(x + 25, y + 3, x + 31, y + 3);
            p.mark(x + 25, y + 6, x + 31, y + 6);
            p.mark(x + 25, y + 9, x + 29, y + 9);
            p.bx(x + 7, foot - 11, w - 14, 4, hex(0xa87848));
            p.ln(x + 11, foot - 7, x + 11, foot - 2, iron);
            p.ln(x + w - 12, foot - 7, x + w - 12, foot - 2, iron);
            p.bx(x - 3, y - 14, w + 6, 6, iron);
            p.shape(&[[x - 4, y - 14], [x + 4, y - 18], [x + w - 10, y - 19], [x + w + 3, y - 14]], hex(0xeef4ff));
            p.bx(x + w - 8, y - 38, 3, 24, hex(0x5a6888));
            p.oval(x + w - 7, y - 42, 7, 7, hex(0xc83c3c));
            p.wash(x + w - 13, y - 44, 13, 4, hex(0xf4f4f4));
        }
    }
}

/// Her desk, under its lamp, with everything in reach.
fn desk(p: &Pen, x: i32, y: i32, w: i32, foot: i32) {
    let oak = hex(0x9c6c40);
    p.bx(x - 2, y - 4, w + 4, 10, shade(oak, 118));
    p.bx(x, y + 6, w, foot - y - 6, oak);
    for i in 0..4 {
        p.mark(x + 8 + i * 20, y + 8, x + 8 + i * 20, foot - 1);
    }
    // A pile of returns, a stamp, a letter, and the lamp.
    for i in 0..4 {
        p.bx(x + 4 + i % 2, y - 7 - i * 3, 14, 3, [hex(0x8a3a34), hex(0x3c5a4a), hex(0xa88a4c), hex(0x40506e)][i as usize]);
    }
    p.shape(&[[x + 46, y - 3], [x + 58, y - 4], [x + 60, y + 3], [x + 47, y + 4]], PAPER);
    if p.fill {
        line(x + 49, y - 1, x + 56, y - 1, INK);
        line(x + 49, y + 1, x + 57, y + 1, INK);
    }
    p.bx(x + 68, y - 6, 4, 5, hex(0x3a2a2a));
    p.ln(x + 32, y - 3, x + 32, y - 16, hex(0xd8b060));
    p.shape(&[[x + 24, y - 15], [x + 40, y - 15], [x + 36, y - 23], [x + 28, y - 23]], hex(0x8ae89a));
}

/// The furnace, banked but not out, and the handle that says it stops.
fn furnace(p: &Pen, x: i32, y: i32, w: i32, foot: i32, t: u32) {
    let c = hex(0x5c4644);
    p.shape(&[[x - 4, foot], [x + 2, y - 30], [x + 14, y - 44], [x + w - 15, y - 44], [x + w - 3, y - 30], [x + w + 3, foot]], c);
    for i in 0..4 {
        p.mark(x + 1 - i, y - 26 + i * 16, x + w - 2 + i, y - 26 + i * 16);
    }
    if p.fill {
        for i in 0..5 {
            for s in 0..7 {
                pset(x + 2 + s * 10, y - 24 + i * 12, shade(c, 160));
            }
        }
    }
    p.bx(x + 14, y - 74, 12, 32, hex(0x4a3c3e));
    let (mx, my) = (x + w / 2, foot - 13);
    p.oval(mx, my, 17, 12, hex(0x2a1614));
    if p.fill {
        let k = 0.5 + 0.5 * sin(t as f32 * 0.08);
        ellipsefill(mx, my + 1, 14, 10, mix(hex(0xd8481c), hex(0xff8a30), k));
        ellipsefill(mx, my + 3, 9, 6, mix(hex(0xffa040), hex(0xffe080), k));
        for i in 0..5 {
            line(mx - 12 + i * 6, my - 9, mx - 12 + i * 6, my + 10, hex(0x2a1614));
        }
    }
    // The handle.
    p.ln(x + w + 2, foot - 4, x + w + 9, foot - 22, hex(0xc8c0c8));
    p.oval(x + w + 10, foot - 23, 3, 3, hex(0xd83c2c));
}

/// Light that things give off.
pub fn lights(look: &DreamLook, lamp: &mut dyn FnMut(f32, f32, u32, f32), t: u32) {
    let flick = 1.0 + 0.07 * sin(t as f32 * 0.13) + 0.05 * sin(t as f32 * 0.31);
    for &(what, tx, ty, tw, th) in maps::PROPS[look.place] {
        let (x, y) = (tx as f32 * 16.0, ty as f32 * 16.0);
        let (w, h) = (tw as f32 * 16.0, th as f32 * 16.0);
        match what {
            Prop::Shed => {
                lamp(x + 82.0, y + h + 4.0, hex(0xffdc88), 1.25 * flick);
                lamp(x + 82.0, y + 34.0, hex(0xffdc88), 1.4);
            }
            Prop::Clock => {
                lamp(x + w / 2.0, y - 20.0, hex(0xffe4b0), 1.5);
                lamp(x + w / 2.0, y + h + 4.0, hex(0xffb870), 1.0);
            }
            Prop::Kiosk => lamp(x + w / 2.0, y + h, hex(0x9ab8ff), 0.55),
            Prop::Desk => {
                lamp(x + 32.0, y - 10.0, hex(0xe8ffd0), 2.1);
                lamp(x + 32.0, y + 26.0, hex(0xe8ffd0), 1.3);
            }
            Prop::Furnace => {
                lamp(x + w / 2.0, y + h + 6.0, hex(0xff8a3c), 2.0 * flick);
                lamp(x + w / 2.0, y + h - 14.0, hex(0xff9a4c), 1.8 * flick);
            }
            Prop::Boiler => lamp(x + 18.0, y + h, hex(0xff9a50), 1.1 * flick),
            Prop::Board => lamp(x + 10.0, y + 20.0, hex(0xa0f4ff), 0.95),
            Prop::Shelter => {
                lamp(x + w / 2.0, y + 12.0, hex(0xffe8c0), 1.8);
                lamp(x + w / 2.0, y + h + 6.0, hex(0xffdca8), 1.5);
            }
            Prop::Tickets => lamp(x + 8.0, y + 14.0, hex(0x9ae0a8), 0.6),
            _ => {}
        }
    }
}

/// Solid ground with nothing special about it.
pub fn solid(place: usize, tx: i32, ty: i32, pass: Pass, _t: u32) {
    let p = pen(pass, 140);
    let (x, y) = (tx * 16, ty * 16);
    let h = hash(tx, ty);
    match place {
        6 if h & 1 == 0 => {
            // A thorn, bare, leaning the way the wind goes.
            let c = hex(0x3a3444);
            if p.fill {
                shadow(x + 8, y + 14, 6);
            }
            p.ln(x + 8, y + 14, x + 7, y + 2, c);
            p.ln(x + 9, y + 14, x + 8, y + 2, c);
            p.ln(x + 7, y + 4, x + 1, y - 8, c);
            p.ln(x + 7, y + 2, x + 10, y - 14, c);
            p.ln(x + 8, y - 4, x + 15, y - 12, c);
            p.ln(x + 4, y - 2, x - 2, y - 4, c);
            p.ln(x + 9, y - 8, x + 5, y - 16, c);
            if p.fill {
                rectfill(x + 1, y - 9, 3, 1, hex(0xe8f0ff));
                rectfill(x + 11, y - 12, 4, 1, hex(0xe8f0ff));
            }
        }
        6 => {
            p.oval(x + 8, y + 9, 8, 6, hex(0x5a6480));
            if p.fill {
                ellipsefill(x + 7, y + 6, 6, 3, hex(0xe8f0ff));
            }
        }
        7 => p.bx(x + 2, y + 2, 12, 12, hex(0xe0d8c4)),
        _ => p.bx(x + 1, y - 4, 14, 18, hex(0x5a5464)),
    }
}
