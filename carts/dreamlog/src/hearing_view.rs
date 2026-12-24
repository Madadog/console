//! The room, on the fourteenth of September; and what the recording looks
//! like, which is a line that somebody else's pen draws.

use crate::art::*;
use crate::hearing::{Hearing, Part};
use crate::script::{Heard, Who, TAPE};
use lumen_sdk::math::sin;
use lumen_sdk::*;

const WALL: u32 = hex(0xb9b6a4);
const FLOOR: u32 = hex(0x8f7f6a);

/// `trace` is how loud it has been, a frame at a time, the newest last.
pub fn draw(h: &Hearing, trace: &[f32], t: u32) {
    room(h, t);
    if matches!(h.part, Part::Tape | Part::Heard) {
        tape(h, trace, t);
    }
}

fn room(h: &Hearing, t: u32) {
    let playing = matches!(h.part, Part::Tape | Part::Heard);
    cls(WALL);
    rectfill(0, 96, W, 84, FLOOR);
    line(0, 96, W, 96, shade(FLOOR, 60));
    for i in 0..9 {
        line(0, 104 + i * i + i * 2, W, 104 + i * i + i * 2, al(shade(FLOOR, 70), 60));
    }
    // Municipal windows, high up, with September in them.
    for i in 0..3 {
        let x = 26 + i * 100;
        rectfill(x, 10, 62, 44, hex(0xdfe8ea));
        ellipsefill(x + 14 + i * 9, 50, 20, 9, hex(0xb8c4a0));
        rectfill(x, 54, 62, 4, shade(WALL, 80));
        scrawl_box(x, 10, 62, 44, LEAD_ON_PAPER, i);
        line(x + 31, 10, x + 31, 53, LEAD_ON_PAPER);
        line(x, 30, x + 61, 30, LEAD_ON_PAPER);
    }
    // Two doors: that one is his.
    for x in [2, 292] {
        rectfill(x, 40, 26, 56, hex(0x8a6a48));
        scrawl_box(x, 40, 26, 56, INK, x);
        rectfill(x + 18, 68, 3, 3, hex(0xd8c070));
    }
    // The bench, and who is at it.
    let (bx, by) = (118, 66);
    let grey = hex(0x4a4a58);
    ellipsefill(bx + 42, by - 13, 6, 7, hex(0xc89a78));
    ellipsefill(bx + 42, by - 17, 7, 4, hex(0x8a8688));
    rectfill(bx + 32, by - 6, 20, 8, grey);
    trifill(bx + 38, by - 6, bx + 46, by - 6, bx + 42, by, PAPER);
    rectfill(bx, by, 84, 30, hex(0x7a5c3e));
    rectfill(bx - 3, by - 2, 90, 4, hex(0x9a7850));
    scrawl_box(bx, by, 84, 30, INK, 11);
    // The jug.
    rectfill(bx + 8, by - 12, 8, 10, al(hex(0xd8ecf4), 190));
    rect(bx + 8, by - 12, 8, 10, al(INK, 150));
    // The speaker, on a table of its own.
    rectfill(222, 78, 34, 3, hex(0x9a7850));
    line(225, 81, 225, 98, INK);
    line(252, 81, 252, 98, INK);
    rectfill(229, 58, 20, 20, hex(0x2c2a34));
    circfill(239, 68, 7, hex(0x15131c));
    circ(239, 68, 4 + (h.listening && (t / 6) % 2 == 0) as i32, al(LEAD, 200));
    if h.listening {
        circfill(246, 61, 1, hex(0xff5a4a));
    }
    // Rows of chairs, and the people who came.
    let sit = |p, x: f32, y: f32| {
        let b = Body { x, y, facing: Facing::Up, pose: Pose::Sit, step: 0.0 };
        draw_person(p, &b, Pass::Colour, 255, t);
        draw_person(p, &b, Pass::Pencil, 200, t);
    };
    for row in 0..2 {
        for i in 0..11 {
            let (x, y) = (34 + i * 25, 122 + row * 27);
            if i == 5 {
                continue;
            }
            rectfill(x - 6, y - 12, 12, 9, hex(0x3e5a6a));
            line(x - 6, y - 3, x - 6, y + 3, INK);
            line(x + 5, y - 3, x + 5, y + 3, INK);
            rect(x - 6, y - 12, 12, 9, al(INK, 150));
        }
    }
    sit(Person::Kofi, 59.0, 122.0);
    sit(Person::Jo, 84.0, 122.0);
    sit(Person::Priya, 134.0, 122.0);
    // Somebody's brother. He has his back to you.
    if h.part != Part::Over {
        let (x, y) = (284, 122);
        ellipsefill(x, y - 4, 7, 8, hex(0x4e4a44));
        ellipsefill(x, y - 16, 5, 6, hex(0xc8a088));
        ellipsefill(x, y - 18, 5, 4, hex(0xc8c4c0));
        rectfill(x - 9, y - 1, 18, 4, hex(0x6a6458));
    }
    sit(Person::Ellis, 184.0, 149.0);
    if playing {
        // The rest of it goes away, while there is that to listen to.
        rectfill(0, 0, W, H, al(NIGHT, if h.listening { 120 } else { 60 }));
    }
}

fn tape(h: &Hearing, trace: &[f32], t: u32) {
    let (x0, y0, w, tall) = (20, 22, W - 40, 52);
    rectfill(x0 + 3, y0 + 3, w, tall, al(NIGHT, 120));
    rectfill(x0, y0, w, tall, PAPER);
    for i in 0..w / 14 {
        line(x0 + i * 14, y0, x0 + i * 14, y0 + tall - 1, al(hex(0xd08a80), 60));
    }
    line(x0, y0 + tall / 2, x0 + w - 1, y0 + tall / 2, al(hex(0xd08a80), 110));
    let mut last = (x0, y0 + tall / 2);
    let n = w - 6;
    for i in 0..n {
        let Some(j) = (trace.len() as i32 - n + i).try_into().ok().filter(|&j: &usize| j < trace.len()) else { continue };
        let a = trace[j];
        let wob = sin(j as f32 * 1.9) * 0.6 + (chance(j as i32, 5) - 0.5) * 1.1;
        let p = (x0 + i, y0 + tall / 2 + (wob * a * 21.0) as i32);
        if last.0 > x0 {
            line(last.0, last.1, p.0, p.1, INK);
        }
        last = p;
    }
    circfill(last.0 + 1, last.1, 2, hex(0xc8323c));
    let (clock, what) = h.now();
    font(FONT_8X8, 1);
    label(clock, x0 + 2, y0 - 12, PAPER);
    let far = h.at as i32 * (w - 60) / (TAPE.len() as i32 - 1);
    line(x0 + 56, y0 - 7, x0 + w - 1, y0 - 7, al(LEAD, 120));
    rectfill(x0 + 56 + far, y0 - 9, 3, 5, PAPER);
    let _ = t;
    // What is being said, for as long as it is.
    let (who, said, shown) = match what {
        Heard::Said(who, l) => (*who, *l, (h.k as f32 * 0.7) as usize),
        Heard::Song { both: false, .. } => (Who::Ida, "(singing)", 99),
        Heard::Song { .. } => (Who::None, "(both of them, singing)", 99),
    };
    say(who, said, shown.min(said.len()), t);
}
