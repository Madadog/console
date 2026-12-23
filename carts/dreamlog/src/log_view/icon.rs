//! A thumbnail for each word, as somebody would draw it beside a list.
//! 16 wide, 13 high.

use super::*;

pub fn draw(w: Word, x: i32, y: i32, c: u32, t: u32, on: bool) {
    let ln = |a: i32, b: i32, d: i32, e: i32| line(x + a, y + b, x + d, y + e, c);
    let faint = al(c, (c & 255) as i32 / 2);
    let k = if on { t as f32 * 0.08 } else { 0.0 };
    match w {
        Word::Matter(m) => match m {
            Matter::Bramble => {
                for (i, r) in [(4, 4), (9, 5), (6, 3)].into_iter().enumerate() {
                    circ(x + r.0 + i as i32, y + 6 + i as i32 % 2, r.1, c);
                }
                for (a, b) in [(1, 2), (8, 0), (14, 4), (5, 12), (12, 12)] {
                    ln(a, b, a + 1, b - 1);
                }
            }
            Matter::Water => {
                for j in 0..4 {
                    let o = (sin(k + j as f32) * 1.6) as i32;
                    ln(o + j % 2 * 3, 1 + j * 3, o + 9 + j % 2 * 3, 1 + j * 3);
                }
            }
            Matter::Snow => {
                let (cx, cy) = (x + 7, y + 6);
                for (dx, dy) in [(6, 0), (3, 5), (3, -5)] {
                    line(cx - dx, cy - dy, cx + dx, cy + dy, c);
                }
                for (dx, dy) in [(4, 2), (4, -2), (-4, 2), (-4, -2)] {
                    pset(cx + dx, cy + dy, c);
                }
            }
            Matter::Paper => {
                poly(&[[x + 1, y + 3], [x + 8, y], [x + 11, y + 9], [x + 4, y + 12]], c);
                poly(&[[x + 7, y + 2], [x + 14, y + 4], [x + 12, y + 12], [x + 5, y + 10]], c);
                ln(8, 5, 12, 6);
                ln(7, 8, 11, 9);
            }
            Matter::Glass => {
                rect(x + 1, y, 13, 13, c);
                ln(7, 0, 7, 12);
                ln(3, 9, 9, 3);
                line(x + 6, y + 10, x + 11, y + 5, faint);
            }
            Matter::Ember => {
                for i in 0..3 {
                    let up = (sin(k * 2.0 + i as f32 * 2.0) * 1.5) as i32;
                    ln(3 + i * 4, 12, 1 + i * 4, 7);
                    ln(1 + i * 4, 7, 4 + i * 4, 2 + up);
                    ln(4 + i * 4, 2 + up, 6 + i * 4, 8);
                    ln(6 + i * 4, 8, 4 + i * 4, 12);
                }
            }
            Matter::Smoke => {
                for (i, r) in [(4, 3), (9, 4), (12, 3)].into_iter().enumerate() {
                    let up = (sin(k + i as f32) * 1.2) as i32;
                    circ(x + r.0, y + 8 - i as i32 + up, r.1, if i == 1 { c } else { faint });
                }
            }
            Matter::Wind => {
                for j in 0..3 {
                    let o = if on { (t as i32 / 3 + j * 4) % 5 } else { j };
                    ln(o, 2 + j * 4, 10 + o, 2 + j * 4);
                }
                for y0 in [1, 9] {
                    ln(12, y0, 14, y0 + 1);
                    ln(14, y0 + 1, 12, y0 + 3);
                }
            }
        },
        // The tall one is it. The small one is you.
        Word::Manner(m) => {
            let it = |a: i32| {
                circ(x + a, y + 2, 2, c);
                line(x + a, y + 5, x + a - 2, y + 12, c);
                line(x + a, y + 5, x + a + 2, y + 12, c);
            };
            let gold = hex(0xc88a18);
            let me = |a: i32| {
                circfill(x + a, y + 7, 1, gold);
                line(x + a, y + 9, x + a, y + 12, gold);
            };
            match m {
                Manner::Chases => {
                    let o = if on { (sin(k * 3.0) * 1.2) as i32 } else { 0 };
                    it(4 + o);
                    me(13);
                    line(x + 7, y + 7, x + 10, y + 7, faint);
                    line(x + 7, y + 10, x + 10, y + 10, faint);
                }
                Manner::Listens => {
                    it(5);
                    for r in [3, 6] {
                        for a in -2..=2 {
                            let a = a as f32 * 0.4;
                            pset(x + 8 + (cos(a) * r as f32) as i32, y + 3 + (sin(a) * r as f32) as i32, c);
                        }
                    }
                }
                Manner::Waits => {
                    it(7);
                    ln(2, 12, 12, 12);
                }
                Manner::Follows => {
                    me(3);
                    it(12);
                    line(x + 6, y + 11, x + 8, y + 11, faint);
                }
                Manner::Leads => {
                    it(5);
                    me(14);
                    line(x + 8, y + 11, x + 11, y + 11, faint);
                    ln(0, 6, 2, 4);
                    ln(0, 6, 2, 8);
                }
                Manner::Copies => {
                    it(3);
                    me(13);
                    for i in 0..4 {
                        pset(x + 8, y + 1 + i * 3, c);
                    }
                }
            }
        }
    }
}
