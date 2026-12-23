//! Everything else made of paper: the cover, the report, the letters, the
//! nights going by, and the last line of all.

use super::*;

/// The desk, close to, by its own lamp or by the evening. Painted once: a
/// lamp this near lights every pixel of it.
fn desk(light: u32, k: f32) {
    static mut WAS: Option<(u32, Pic)> = None;
    // SAFETY: carts have one thread, and nothing keeps this between calls.
    #[allow(static_mut_refs)]
    let slot = unsafe { &mut *core::ptr::addr_of_mut!(WAS) };
    if slot.as_ref().is_none_or(|s| s.0 != light) {
        let mut p = Pic::new(W, H);
        for y in 0..H {
            for x in 0..W {
                let board = y / 16;
                let grain = noise(x as f32 / 26.0, y as f32 / 1.6, 64, board) - 0.5;
                let c = 84 + (hash(board, 40) % 14) as i32 + (grain * 26.0) as i32 - (y % 16 == 0) as i32 * 30;
                let (dx, dy) = ((x - 214) as f32 / 230.0, (y - 58) as f32 / 165.0);
                // A little noise in it, so that it fades without a step.
                let near = (1.0 - (dx * dx + dy * dy)).max(0.0) + (chance(x, y) - 0.5) * 0.05;
                let lit = 0.36 + near * k * 1.5;
                let wood = shade(hex(0x6a4a34), (c as f32 * lit) as i32);
                p.set(x, y, mix(wood, light, (near * k * 0.16).max(0.0)) | 255);
            }
        }
        *slot = Some((light, p));
    }
    slot.as_ref().unwrap().1.draw(0, 0);
}

/// The cover. `menu` is what is under it; `picked` which. `wipe` 0-1 is a
/// button held to begin again.
pub fn draw_title(menu: &[&str], picked: usize, wipe: f32, t: u32) {
    desk(hex(0xffd098), 0.6);
    // A notebook, square to nothing.
    let cloth = hex(0x2c3a5e);
    let (x, y) = (96, 10);
    polyfill(&[[x + 5, y + 8], [x + 136, y + 4], [x + 141, y + 122], [x + 9, y + 127]], al(hex(0x04030a), 130));
    polyfill(&[[x + 3, y + 5], [x + 131, y + 2], [x + 135, y + 117], [x + 6, y + 121]], PAPER_SHADE);
    let cover = [[x, y + 3], [x + 128, y], [x + 132, y + 114], [x + 3, y + 118]];
    polyfill(&cover, cloth);
    for i in 0..220 {
        let (px, py) = (x + 4 + (hash(i, 31) % 122) as i32, y + 5 + (hash(i, 32) % 108) as i32);
        pset(px, py, shade(cloth, 84 + (hash(i, 33) % 44) as i32));
    }
    rectfill(x + 4, y + 4, 9, 113, shade(cloth, 74));
    poly(&cover, al(LEAD, 150));
    line(x + 116, y + 1, x + 120, y + 114, hex(0x9a3a34));
    line(x + 117, y + 1, x + 121, y + 114, hex(0x7a2c28));
    // The label. You wrote it on the front, and felt stupid, and left it.
    let (lx, ly) = (x + 24, y + 26);
    polyfill(&[[lx, ly + 1], [lx + 84, ly - 1], [lx + 85, ly + 33], [lx + 1, ly + 35]], PAPER);
    rect(lx + 3, ly + 3, 79, 29, al(hex(0xb04a40), 150));
    font(FONT_8X8, 1);
    for (i, s) in ["DREAM", "LOG"].iter().enumerate() {
        for (j, ch) in s.char_indices() {
            let up = (hash(j as i32, i as i32 + 3) % 3) as i32 - 1;
            let gx = lx + 22 + i as i32 * 9 + j as i32 * 9;
            let gy = ly + 7 + i as i32 * 12 + up;
            let gone = wipe > 0.0 && (gx - lx) as f32 / 84.0 < wipe;
            let c = if gone { al(LEAD_ON_PAPER, 46) } else { hex(0x4a4650) };
            let letter = &s[j..j + ch.len_utf8()];
            text(letter, gx, gy, c);
            text(letter, gx + 1, gy, al(c, (c & 255) as i32 / 2));
        }
    }
    if wipe > 0.0 {
        let rx = lx + (wipe * 84.0) as i32 + (sin(t as f32 * 0.8) * 3.0) as i32;
        polyfill(&[[rx, ly + 14], [rx + 14, ly + 4], [rx + 21, ly + 12], [rx + 7, ly + 23]], hex(0xd87a78));
        for i in 0..12 {
            pset(lx + (hash(i, 2) % 84) as i32, ly + 30 + (hash(i, 3) % 7) as i32, al(hex(0x8a6a70), 200));
        }
    }
    // The pencil beside it, and the clock, which says what it says.
    let (px, py) = (252, 36);
    for i in 0..5 {
        line(px + i, py + i / 2, px + 24 + i, py + 74 + i / 2, shade(JUMPER, [84, 110, 128, 100, 76][i as usize]));
    }
    trifill(px + 24, py + 74, px + 29, py + 77, px + 31, py + 86, hex(0xf0dcb8));
    line(px + 30, py + 83, px + 31, py + 86, hex(0x1c1820));
    polyfill(&[[px - 2, py - 7], [px + 3, py - 9], [px + 5, py + 1], [px, py + 1]], hex(0xd87a78));
    let (cx, cy) = (48, 58);
    circfill(cx + 3, cy + 4, 27, al(hex(0x04030a), 110));
    circfill(cx, cy, 27, hex(0x3a4048));
    circfill(cx, cy, 23, hex(0xf2ead4));
    for i in 0..12 {
        let a = i as f32 * core::f32::consts::FRAC_PI_6;
        let r = if i % 3 == 0 { 17.0 } else { 19.0 };
        line(cx + (sin(a) * r) as i32, cy - (cos(a) * r) as i32, cx + (sin(a) * 21.0) as i32, cy - (cos(a) * 21.0) as i32, hex(0x3a3640));
    }
    let m = 4.0 / 60.0 * core::f32::consts::TAU;
    let h = (4.0 + 4.0 / 60.0) / 12.0 * core::f32::consts::TAU;
    for o in 0..2 {
        line(cx + o, cy, cx + o + (sin(m) * 18.0) as i32, cy - (cos(m) * 18.0) as i32, hex(0x20222a));
        line(cx + o, cy, cx + o + (sin(h) * 11.0) as i32, cy - (cos(h) * 11.0) as i32, hex(0x20222a));
    }
    circ(cx, cy, 27, al(LEAD, 130));
    // What you can do about it.
    let mut y = 140;
    for (i, s) in menu.iter().enumerate() {
        let w = text_width(s);
        let on = i == picked;
        label(s, (W - w) / 2, y, if on { PAPER } else { al(LEAD, 170) });
        if on {
            pencil((W - w) / 2 - 6, y + 6, t);
            scrawl((W - w) / 2, y + 10, (W + w) / 2, y + 10, al(JUMPER, 200), i as i32 * 5);
        }
        y += 14;
    }
}

/// The note before the title, and the credits: lines in the middle of the
/// page. `shown` 0-1 fades them in.
pub fn draw_lines(lines: &[&str], scroll: f32, shown: f32, _t: u32) {
    // By the end it is a page in daylight.
    let day = lines.first() == Some(&"DREAMLOG");
    let (paper, rule, ink) =
        if day { (PAPER, al(hex(0x7a94c4), 80), INK) } else { (NIGHT, al(hex(0x5a6a9a), 40), PAPER) };
    cls(paper);
    let gap = 13;
    let h = lines.len() as i32 * gap;
    let top = if h > H - 20 || scroll > 0.0 { 20 - scroll as i32 } else { (H - h) / 2 + 2 };
    let first = (top + 10).rem_euclid(gap);
    for i in 0..H / gap + 1 {
        line(0, first + i * gap, W, first + i * gap, rule);
    }
    font(FONT_8X8, 1);
    let wide = lines.iter().map(|l| text_width(l)).max().unwrap_or(0);
    let x = ((W - wide) / 2).max(4);
    for (i, l) in lines.iter().enumerate() {
        let y = top + i as i32 * gap;
        if (-10..H).contains(&y) {
            // They come in one after another.
            let k = (shown * 2.0 - i as f32 / lines.len() as f32).clamp(0.0, 1.0);
            text(l, x, y, al(ink, (k * 255.0) as i32));
        }
    }
}

/// Nights going by on black: `lines` with `shown` of them there, the last
/// one coming in by `k`.
pub fn draw_nights(lines: &[&str], shown: usize, k: f32, t: u32) {
    cls(NIGHT);
    for i in 0..13 {
        line(0, i * 14 + 6, W, i * 14 + 6, al(hex(0x5a6a9a), 26));
    }
    font(FONT_8X8, 1);
    let top = (H - lines.len() as i32 * 28) / 2 + 6;
    for (i, l) in lines.iter().enumerate().take(shown) {
        let a = if i + 1 == shown { k } else { 1.0 };
        let y = top + i as i32 * 28;
        text(l, 82, y, al(PAPER, (a * 240.0) as i32));
        // A window, as seen from the street, and whether it is lit.
        let lit = !l.contains("Slept");
        let (x, y) = (48, y - 6);
        let edge = al(LEAD, (a * 200.0) as i32);
        rectfill(x, y, 17, 19, al(if lit { hex(0xffd070) } else { hex(0x1c2038) }, (a * 235.0) as i32));
        rect(x - 1, y - 1, 19, 21, edge);
        line(x + 8, y, x + 8, y + 18, edge);
        line(x, y + 9, x + 16, y + 9, edge);
        if lit {
            glow(x + 8, y + 9, 24, hex(0xffc060), (0.3 + 0.02 * sin(t as f32 * 0.1 + i as f32)) * a);
        }
    }
}

// ----------------------------------------------------------------- the report

const RX0: i32 = 66;
const RW: i32 = 188;
const SHEET: u32 = hex(0xfaf7ee);

/// The report: page `n` of `script::REPORT`, with `turn` 0-1 the page turning.
pub fn draw_report(n: usize, turn: f32, _t: u32) {
    desk(hex(0xffe0b0), 0.55);
    // What is left of it, under this one.
    let left = (crate::script::REPORT.len() - n) as i32;
    rectfill(RX0 + 5, 10, RW, 166, al(hex(0x04030a), 110));
    for i in (0..left / 2 + 1).rev() {
        rectfill(RX0 + i, 6 + i, RW, 166, shade(SHEET, 86 + (i % 2) * 7));
    }
    if turn < 1.0 && n > 0 {
        report_page(n - 1);
        // Lifted from its edge, and over.
        let k = ease(turn);
        let edge = RX0 + RW - (k * RW as f32) as i32;
        clip(edge.max(0), 0, W, H);
        report_page(n);
        noclip();
        let curl = (24.0 * sin(k * core::f32::consts::PI)) as i32 + 4;
        gradient(edge - curl, 6, curl, 166, SHEET, hex(0xb8b2a4), false);
        line(edge, 6, edge, 171, al(hex(0x3a3440), 120));
    } else {
        report_page(n);
    }
}

fn report_page(n: usize) {
    let (number, words) = crate::script::REPORT[n];
    let ink = hex(0x20222c);
    rectfill(RX0, 6, RW, 166, SHEET);
    rect(RX0, 6, RW, 166, al(hex(0x3a3440), 90));
    if n == 0 {
        rectfill(RX0, 6, RW, 34, hex(0x2f5a6e));
        rectfill(RX0, 40, RW, 2, hex(0xd8a848));
        tram_plan(RX0 + 26, 22, RW - 52, hex(0xeae0c6));
        font(FONT_8X8, 1);
        for (i, r) in wrap(words, 20).iter().enumerate() {
            text(r, RX0 + 14, 62 + i as i32 * 14, ink);
        }
        return;
    }
    font(FONT_MICRO, 1);
    line(RX0 + 12, 18, RX0 + RW - 12, 18, al(ink, 90));
    text(number, RX0 + RW - 12 - text_width(number), 11, al(ink, 160));
    font(FONT_8X8, 1);
    let rows = wrap(words, 18);
    let top = 26;
    if number.starts_with(|c: char| c.is_ascii_digit()) {
        text(number, RX0 + 9, top, ink);
    }
    for (i, r) in rows.iter().enumerate() {
        text(r, RX0 + 32, top + i as i32 * 12, ink);
    }
    // Beside each, the drawing somebody made to be exact about it.
    let y = top + rows.len() as i32 * 12 + 4;
    let room = 168 - y;
    let c = al(ink, 210);
    let (x, mid) = (RX0 + 28, y + room / 2);
    match number {
        "41" => {
            // The doors, and forty seconds.
            let h = room.min(50);
            for i in 0..2 {
                rect(x + 20 + i * 30, mid - h / 2 + 3, 20, h - 6, c);
                rect(x + 23 + i * 30, mid - h / 2 + 6, 14, h / 2 - 6, c);
            }
            line(x + 42, mid, x + 48, mid, c);
            let r = (h / 2 - 4).min(18);
            circ(x + 104, mid, r, c);
            for a in 0..40 {
                let a = a as f32 / 60.0 * core::f32::consts::TAU;
                line(x + 104, mid, x + 104 + (sin(a) * (r - 2) as f32) as i32, mid - (cos(a) * (r - 2) as f32) as i32, al(ink, 50));
            }
            line(x + 104, mid, x + 104, mid - r + 2, c);
            line(x + 104, mid, x + 104 - r * 3 / 4, mid + r / 2, c);
        }
        "58" => {
            // Four, each in a drawer of its own.
            for i in 0..4 {
                rect(x - 1 + i * 35, mid - 6, 32, 24, c);
                form(x + 2 + i * 35, mid - 18, 26, 28, c);
                rectfill(x - 1 + i * 35, mid + 8, 32, 10, SHEET);
                rect(x - 1 + i * 35, mid + 8, 32, 10, c);
                line(x + 12 + i * 35, mid + 13, x + 18 + i * 35, mid + 13, c);
            }
        }
        "63" => curve_plan(x, y + 4, 136, room - 10, c),
        "71" => {
            // A hand on the handle; and the same hand, asleep.
            for i in 0..2 {
                let hx = x + 26 + i * 72;
                line(hx - 18, mid + 18, hx + 4, mid + 4, c);
                line(hx - 16, mid + 19, hx + 6, mid + 6, c);
                circ(hx + 7, mid + 3, 6, c);
                rrectfill(hx, mid - 8, 22, 10, 4, SHEET);
                rrect(hx, mid - 8, 22, 10, 4, c);
                line(hx + 21, mid - 7, hx + 38, mid - 14, c);
                line(hx + 21, mid, hx + 38, mid - 5, c);
                for f in 0..3 {
                    line(hx + 5 + f * 5, mid - 7, hx + 5 + f * 5, mid - 1, c);
                }
            }
        }
        "77" => {
            // Fourteen days, and eleven of them worked.
            for i in 0..14 {
                let (bx, by) = (x + 8 + i % 7 * 17, mid - 16 + i / 7 * 17);
                rect(bx, by, 14, 14, c);
                if ![2, 6, 10].contains(&i) {
                    hatch(bx + 1, by + 1, 12, 12, 3, al(ink, 150));
                }
            }
        }
        "80" => {
            for i in 0..9 {
                let hx = x + 8 + i * 15;
                circ(hx, mid - 6, 4, c);
                line(hx - 5, mid + 8, hx - 4, mid, c);
                line(hx + 5, mid + 8, hx + 4, mid, c);
                line(hx - 4, mid, hx + 4, mid, c);
                // Three of them said so.
                if i < 3 {
                    line(hx, mid - 13, hx + 3, mid - 19, c);
                }
            }
        }
        // There is no drawing of this one.
        "94" => {}
        "95" => {
            for i in 0..4 {
                form(x + 36 + i * 15, mid - 19 + i * 3, 26, 30, c);
            }
        }
        _ => {
            // Lines you also read.
            for i in 0..(room - 8) / 6 {
                let end = x + 142 - (hash(i, n as i32) % 14) as i32;
                let (mut at, mut j) = (x, 0);
                while at < end {
                    let w = 4 + (hash(j + i * 30, 5) % 13) as i32;
                    line(at, y + 4 + i * 6, (at + w).min(end), y + 4 + i * 6, al(ink, 78));
                    at += w + 3;
                    j += 1;
                }
            }
        }
    }
}

fn form(x: i32, y: i32, w: i32, h: i32, c: u32) {
    rectfill(x, y, w, h, SHEET);
    rect(x, y, w, h, c);
    for i in 0..4 {
        line(x + 4, y + 5 + i * 4, x + w - 6 - i * 2, y + 5 + i * 4, c);
    }
    // RECEIVED.
    rect(x + w - 13, y + 2, 10, 5, hex(0xb83c34));
}

fn tram_plan(x: i32, y: i32, w: i32, c: u32) {
    rrect(x, y - 8, w, 17, 4, c);
    for i in 0..(w - 24) / 13 {
        rect(x + 14 + i * 13, y - 6, 7, 5, c);
        rect(x + 14 + i * 13, y + 2, 7, 5, c);
    }
}

/// The curve, as drawn afterwards: the line, and nothing beside it.
fn curve_plan(x: i32, y: i32, w: i32, h: i32, c: u32) {
    for o in [0, 5] {
        let mut last = (x, y + 4 + o);
        for i in 1..=24 {
            let k = i as f32 / 24.0;
            let p = (x + (k * w as f32) as i32, y + 4 + o + (k * k * k * (h - 14) as f32) as i32);
            line(last.0, last.1, p.0, p.1, c);
            last = p;
        }
    }
    for i in 0..6 {
        line(x + i * 12, y + 16, x + 5 + i * 12, y + 16, al(c, 110));
    }
    trifill(x + 72, y + 13, x + 72, y + 19, x + 78, y + 16, c);
}

// ---------------------------------------------------------------- the letters

/// A letter in the hand, as `Who::Paper` reads it. 0 the council, 1 the
/// liaison officer, 2 Priya's, 3 the covering letter, 4 October, 5 the form.
pub fn draw_letter(which: usize, k: f32, _t: u32) {
    let k = ease(k);
    rectfill(0, 0, W, H, al(hex(0x05040a), (k * 170.0) as i32));
    let which = which.min(5);
    let (x, y, w, h) = (92, 10 + ((1.0 - k) * 170.0) as i32, 136, 150);
    let paper = hex([0xf8f6ee, 0xf4f4f4, 0xf4ead2, 0xfaf7ee, 0xfaf7ee, 0xf6e8c8][which]);
    let ink = hex([0x2a3a3c, 0x2c2c34, 0x2c4a8c, 0x20222c, 0x20222c, 0x4a3a34][which]);
    polyfill(&[[x + 5, y + 5], [x + w + 6, y + 3], [x + w + 8, y + h], [x + 7, y + h]], al(hex(0x04030a), 120));
    rectfill(x, y, w, h, paper);
    rect(x, y, w, h, al(hex(0x3a3440), 110));
    // Folded in three, to go in an envelope.
    for i in 1..3 {
        line(x, y + i * 44, x + w - 1, y + i * 44, shade(paper, 90));
        line(x, y + i * 44 + 1, x + w - 1, y + i * 44 + 1, shade(paper, 106));
    }
    let typed = |from: i32, left: i32, rows: i32| {
        for i in 0..rows {
            let end = x + w - 14 - if i % 5 == 4 { 50 } else { (hash(i, which as i32) % 16) as i32 };
            let (mut at, mut j) = (x + left, 0);
            while at < end {
                let long = 3 + (hash(j, i + which as i32 * 9) % 12) as i32;
                rectfill(at, y + from + i * 6, long.min(end - at), 2, al(ink, 120));
                at += long + 3;
                j += 1;
            }
        }
    };
    match which {
        0 => {
            // A tree in a square, which cost somebody a meeting.
            rectfill(x + 12, y + 10, 17, 17, hex(0x4a8a5c));
            trifill(x + 15, y + 22, x + 25, y + 22, x + 20, y + 12, hex(0xe8f0d8));
            rectfill(x + 19, y + 22, 3, 3, hex(0xe8f0d8));
            typed(14, 36, 2);
            typed(38, 14, 16);
        }
        1 => {
            // A badge at the top, and not much under it.
            circ(x + 22, y + 19, 8, hex(0x2c4a8c));
            circ(x + 22, y + 19, 5, hex(0x2c4a8c));
            typed(40, 14, 7);
            scrawl(x + 74, y + 98, x + 112, y + 92, ink, 4);
        }
        2 => {
            // Round handwriting, and it has been in water, or the pen has.
            for i in 0..14 {
                let ly = y + 14 + i * 9;
                line(x, ly + 3, x + w - 1, ly + 3, al(hex(0x7a94c4), 70));
                let end = x + w - 14 - (hash(i, 90) % 30) as i32;
                let (mut last, mut n) = ((x + 12, ly), 0);
                while last.0 < end {
                    let p = (last.0 + 1 + n % 2, ly + (sin(n as f32 * 1.3) * 2.4) as i32);
                    if n % 9 < 7 {
                        line(last.0, last.1, p.0, p.1, al(ink, 210));
                    }
                    last = p;
                    n += 1;
                }
            }
            for (bx, by, r) in [(96, 60, 17), (30, 104, 12), (110, 118, 9)] {
                ellipsefill(x + bx, y + by, r, r * 2 / 3, al(hex(0x8ab0d8), 60));
                ellipse(x + bx, y + by, r, r * 2 / 3, al(hex(0x6a84a8), 70));
            }
        }
        3 | 4 => {
            rectfill(x + 12, y + 10, w - 24, 3, hex(0x2f5a6e));
            typed(20, 14, 2);
            typed(42, 14, if which == 3 { 6 } else { 14 });
            if which == 4 {
                rect(x + 80, y + 18, 42, 13, hex(0xb83c34));
                font(FONT_MICRO, 1);
                text("DRAFT", x + 90, y + 22, hex(0xb83c34));
            } else {
                scrawl(x + 16, y + 92, x + 60, y + 88, INK, 7);
            }
        }
        _ => {
            // The form, and the ring your tea left on it.
            font(FONT_MICRO, 1);
            text("NEAR MISS", x + 12, y + 12, ink);
            for i in 0..5 {
                let by = y + 26 + i * 18;
                rectfill(x + 12, by, 20 + (hash(i, 3) % 14) as i32, 1, al(ink, 130));
                rect(x + 12, by + 4, w - 24, 11, al(ink, 120));
            }
            for r in [19, 20, 22] {
                circ(x + 96, y + 84, r, al(hex(0x8a5a2c), 105 - (r - 19) * 20));
            }
        }
    }
    font(FONT_8X8, 1);
}

/// Tonight's one line, chosen by the player.
pub fn draw_last_entry(answers: &[&str], picked: usize, written: f32, t: u32) {
    desk(hex(0xffc890), 0.75);
    let look = Tone { paper: PAPER, rule: al(hex(0x7a94c4), 92), pencil: hex(0x5a5560), ink: INK, faint: 100 };
    rectfill(MID - PAGE - 5, TOP - 2, PAGE * 2 + 10, HIGH + 5, hex(0x2c3a5e));
    page(MID - PAGE, TOP, PAGE, &look);
    page(MID, TOP, PAGE, &look);
    for i in 0..9 {
        line(MID - 1 - i, TOP, MID - 1 - i, TOP + HIGH - 1, al(hex(0x2a2030), 40 - i * 4));
        line(MID + i, TOP, MID + i, TOP + HIGH - 1, al(hex(0x2a2030), 30 - i * 3));
    }
    // On the left, nothing to change; a bean leaf, pressed.
    let green = hex(0x8aae6c);
    let vein = hex(0x587c48);
    let (x, y) = (78, 88);
    line(x - 4, y + 40, x, y + 6, vein);
    // Beans have leaves in threes.
    for (a, long) in [(-1.25f32, 27.0f32), (1.2, 26.0), (0.0, 33.0)] {
        let (s, c) = (sin(a), cos(a));
        let mut edge = [[0; 2]; 12];
        for (i, p) in edge.iter_mut().enumerate() {
            let side = if i < 6 { 1.0 } else { -1.0 };
            let along = if i < 6 { i } else { 11 - i } as f32 / 5.0;
            let wide = [0.0, 10.0, 12.5, 10.0, 5.0, 0.0][(along * 5.0) as usize] * side;
            let far = 5.0 + along * long;
            *p = [x + (s * far + c * wide) as i32, y + 5 - (c * far - s * wide) as i32];
        }
        polyfill(&edge, green);
        poly(&edge, vein);
        let at = |k: f32, w: f32| (x + (s * k + c * w) as i32, y + 5 - (c * k - s * w) as i32);
        let (p, q) = (at(0.0, 0.0), at(long + 4.0, 0.0));
        line(p.0, p.1, q.0, q.1, vein);
        for i in 1..4 {
            for w in [-7.0, 7.0] {
                let k = 5.0 + i as f32 * long / 5.0;
                let (p, q) = (at(k, 0.0), at(k + 5.0, w));
                line(p.0, p.1, q.0, q.1, al(vein, 150));
            }
        }
    }
    font(FONT_8X8, 1);
    if written > 0.0 {
        inked(answers[picked], written, FIRST + ROW * 4, INK);
    } else {
        let mut y = FIRST;
        for (i, a) in answers.iter().enumerate() {
            let on = i == picked;
            inked(a, 1.0, y, if on { hex(0x3a3640) } else { al(look.pencil, look.faint) });
            if on {
                pencil(RX - 5, y + 6, t);
            }
            y += ROW * (wrap(a, COLS).len() as i32) + ROW / 2;
        }
    }
    // The evening, still light, across both pages.
    blend(Blend::Multiply);
    gradient(MID - PAGE, TOP, PAGE * 2, HIGH, hex(0xfff0dc), hex(0xf0c8a8), true);
    blend(Blend::Alpha);
}
