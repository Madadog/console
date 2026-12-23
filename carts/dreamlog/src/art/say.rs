//! The box that lines are said in, and who is saying them.

use super::*;
use crate::script::Who;

/// Letters across.
const COLS: usize = 36;
const LEFT: i32 = 14;
const ROW: i32 = 11;

/// A panel along the bottom, `rows` high. Gives the top of the first row.
fn panel(rows: i32, paper: bool, c: u32) -> i32 {
    let h = rows * ROW + 11;
    let y = H - h - 5;
    if paper {
        rectfill(7, y + 2, W - 12, h, al(hex(0x04040a), 120));
        rectfill(6, y, W - 12, h, PAPER);
        for i in 0..rows {
            line(12, y + 16 + i * ROW, W - 13, y + 16 + i * ROW, al(hex(0x7a90c0), 60));
        }
    } else {
        rectfill(6, y, W - 12, h, al(hex(0x0d0b15), 236));
    }
    scrawl_box(6, y, W - 12, h, al(c, if paper { 200 } else { 150 }), rows);
    y + 7
}

static FULL_SIZE: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);

/// Whoever is talking is on the screen already, full size: no small face this
/// frame.
pub fn full_size() {
    FULL_SIZE.store(true, core::sync::atomic::Ordering::Relaxed);
}

/// Who is speaking, on a tab of its own over the top edge of the box. The
/// micro font can't take an outline: it fills in.
fn tag(name: &str, x: i32, top: i32) {
    font(FONT_MICRO, 1);
    let w = text_width(name) + 8;
    rectfill(x, top - 17, w, 11, al(hex(0x0d0b15), 236));
    rect(x, top - 17, w, 11, al(LEAD, 120));
    text(name, x + 4, top - 14, PAPER);
    font(FONT_8X8, 1);
}

/// The box a line is said in, with the speaker's face. `shown` is how many
/// letters have come so far. Draws nothing for an empty line.
pub fn say(who: Who, words: &str, shown: usize, t: u32) {
    if words.is_empty() {
        return;
    }
    font(FONT_8X8, 1);
    let paper = who == Who::Paper;
    let rows = wrap(words, COLS);
    let n = rows.len() as i32;
    let ink = if paper { INK } else if who == Who::None { mix(PAPER, LEAD, 0.35) } else { PAPER };
    let top = panel(n.max(2), paper, if paper { LEAD_ON_PAPER } else { LEAD });
    let small = !FULL_SIZE.swap(false, core::sync::atomic::Ordering::Relaxed);
    if !who.name().is_empty() && !small {
        tag(who.name(), 12, top);
    }
    font(FONT_8X8, 1);
    if let Some(pic) = face(who).filter(|_| small) {
        // A sketch of them, on a bit of the same paper.
        let (x, y) = (12, top - 7 - FACE_H - 1);
        rectfill(x + 2, y + 2, FACE_W + 4, FACE_H + 4, al(hex(0x04040a), 110));
        rectfill(x, y, FACE_W + 4, FACE_H + 3, if matches!(who, Who::Fran | Who::Joan | Who::Adeyemi) { hex(0xc8c4cc) } else { PAPER });
        hatch(x + 1, y + 1, FACE_W + 2, FACE_H + 1, 5, al(LEAD_ON_PAPER, 34));
        clip(x + 1, y + 1, FACE_W + 2, FACE_H + 1);
        pic.draw(x + 2, y + 1);
        noclip();
        rect(x, y, FACE_W + 4, FACE_H + 3, al(LEAD_ON_PAPER, 200));
        tag(who.name(), x + FACE_W + 8, top);
    }
    let mut left = shown;
    for (i, row) in rows.iter().enumerate() {
        let k = left.min(row.len());
        text(&row[..k], LEFT, top + i as i32 * ROW, ink);
        // The space the line was broken at was a letter too.
        left = left.saturating_sub(row.len() + 1);
    }
    if shown >= words.len() && t / 24 % 2 == 0 {
        let (x, y) = (W - 17, H - 14);
        trifill(x, y, x + 6, y, x + 3, y + 4, al(ink, 210));
    }
}

/// A question's answers, under the question.
pub fn choose(answers: &[&str], picked: usize, t: u32) {
    font(FONT_8X8, 1);
    let rows: Vec<Vec<&str>> = answers.iter().map(|a| wrap(a, COLS - 3)).collect();
    let top = panel(rows.iter().map(|r| r.len() as i32).sum(), false, LEAD);
    let mut y = top;
    for (i, r) in rows.iter().enumerate() {
        let on = i == picked;
        for (j, s) in r.iter().enumerate() {
            text(s, LEFT + 20, y, if on { PAPER } else { al(LEAD, 150) });
            if on && j == 0 {
                pencil(LEFT + 15, y + 6, t);
                let w = text_width(s);
                scrawl(LEFT + 20, y + 9, LEFT + 20 + w, y + 9, al(JUMPER, 190), i as i32 * 7);
            }
            y += ROW;
        }
    }
}

/// A pencil, its point at `x`, `y`, not quite still.
pub fn pencil(x: i32, y: i32, t: u32) {
    let o = (t / 16 % 2) as i32;
    let (x, y) = (x - o, y);
    for k in 0..3 {
        line(x - 4, y - 4 + k, x - 12, y - 9 + k, if k == 1 { shade(JUMPER, 118) } else { shade(JUMPER, 84) });
    }
    line(x - 13, y - 10, x - 13, y - 7, hex(0xd87a78));
    line(x, y, x - 3, y - 4, hex(0xf0dcb8));
    line(x, y, x - 4, y - 2, hex(0xf0dcb8));
    pset(x, y, hex(0x1c1820));
}
