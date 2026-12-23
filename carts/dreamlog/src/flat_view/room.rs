//! The room: four walls, and everything Ellis has.

use super::*;

const LEFT: i32 = 26;
const RIGHT: i32 = 294;
const TOP: i32 = 14;
const SKIRT: i32 = 60;
const FRONT: i32 = 144;

/// Walls and floor.
pub fn shell(look: &FlatLook, _t: u32) {
    let paper = if look.hour == Hour::False { hex(0xd8c8a8) } else { hex(0x9aa89c) };
    rectfill(LEFT, TOP, RIGHT - LEFT, SKIRT - TOP, paper);
    // Wallpaper that was here when you came: stripes, and a sprig.
    for i in 0..22 {
        let x = LEFT + i * 12;
        rectfill(x, TOP, 5, SKIRT - TOP, shade(paper, 94));
        for j in 0..4 {
            let y = TOP + 5 + j * 11 + i % 2 * 5;
            pset(x + 8, y, shade(paper, 76));
            pset(x + 7, y + 1, shade(paper, 82));
            pset(x + 9, y + 1, shade(paper, 82));
        }
    }
    // Where the damp comes in, and has been seen to since.
    if look.dreams < 4 && look.hour != Hour::False {
        for i in 0..5 {
            ellipsefill(212 + i * 7, TOP + 2, 9 - i, 5 - i / 2, al(hex(0x5a6450), 60));
        }
    }
    rectfill(LEFT, SKIRT - 4, RIGHT - LEFT, 4, hex(0xd8d0bc));
    line(LEFT, SKIRT - 1, RIGHT - 1, SKIRT - 1, hex(0x6a6458));
    let wood = hex(0x94704e);
    for i in 0..(FRONT - SKIRT) / 7 {
        let y = SKIRT + i * 7;
        rectfill(LEFT, y, RIGHT - LEFT, 7, shade(wood, 92 + (hash(i, 3) % 12) as i32));
        line(LEFT, y, RIGHT - 1, y, shade(wood, 66));
        for j in 0..4 {
            let x = LEFT + (hash(i, j + 9) % 260) as i32;
            line(x, y, x, y + 6, shade(wood, 66));
        }
    }
    // A rug, straightened at some point.
    let o = if look.dreams < 2 { 3 } else { 0 };
    polyfill(&[[84, 86 + o], [134, 86], [136, 124], [86, 124 + o]], hex(0x8a4a48));
    poly(&[[88, 90 + o], [130, 90], [132, 120], [90, 120 + o]], hex(0xd8b888));
    for i in 0..4 {
        let x = 95 + i * 9;
        polyfill(&[[x, 105], [x + 4, 98], [x + 8, 105], [x + 4, 112]], hex(0xb87850));
    }
    // Cups on the floor. Fewer, as it goes on.
    for i in 0..(5 - look.dreams as i32).max(0) {
        let (x, y) = ([72, 80, 140, 137, 76][i as usize], [116, 124, 118, 128, 130][i as usize]);
        rectfill(x, y - 4, 4, 5, [hex(0xd8d0c0), hex(0x7a9ab0), hex(0xc87a5a)][i as usize % 3]);
        pset(x + 4, y - 2, hex(0xd8d0c0));
        line(x, y - 4, x + 3, y - 4, hex(0x3a2c24));
    }
    rectfill(LEFT, FRONT, RIGHT - LEFT, 3, hex(0x3c3440));
}

/// The pencil round all of it.
pub fn edges() {
    let c = al(LEAD, 170);
    scrawl_box(LEFT, TOP, RIGHT - LEFT, FRONT - TOP, c, 3);
    scrawl(LEFT, SKIRT, RIGHT, SKIRT, al(LEAD, 90), 8);
}

struct Pen(bool, u32);
impl Pen {
    fn bx(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if self.0 { rectfill(x, y, w, h, c) } else { rect(x, y, w, h, self.1) }
    }
    fn wash(&self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if self.0 {
            rectfill(x, y, w, h, c);
        }
    }
    fn shape(&self, p: &[[i32; 2]], c: u32) {
        if self.0 { polyfill(p, c) } else { poly(p, self.1) }
    }
    fn oval(&self, x: i32, y: i32, rx: i32, ry: i32, c: u32) {
        if self.0 { ellipsefill(x, y, rx, ry, c) } else { ellipse(x, y, rx, ry, self.1) }
    }
    fn ln(&self, a: i32, b: i32, c: i32, d: i32, col: u32) {
        line(a, b, c, d, if self.0 { col } else { self.1 })
    }
}

pub fn spot(look: &FlatLook, what: FlatSpot, pass: Pass, t: u32) {
    let p = Pen(pass == Pass::Colour, al(LEAD, 150));
    match what {
        FlatSpot::Bed => bed(look, &p, t),
        FlatSpot::Window => {}
        FlatSpot::Plant => plant(look, &p, t),
        FlatSpot::Radio => radio(look, &p, t),
        FlatSpot::Clock => clock(look, &p, t),
        FlatSpot::Phone => phone(look, &p, t),
        FlatSpot::Kitchen => kitchen(look, &p, t),
        FlatSpot::Door => super::door::from_inside(look, pass, t),
        FlatSpot::Desk => desk(look, &p),
        FlatSpot::Report => report(look, &p),
        FlatSpot::Keepsakes => shelf(look, pass),
    }
}

fn bed(look: &FlatLook, p: &Pen, t: u32) {
    let quilt = hex(0x5a7aa4);
    p.bx(30, 48, 36, 14, hex(0x7a5a40));
    p.bx(30, 60, 36, 46, hex(0xe4dccc));
    if look.in_bed {
        // Hair on a pillow, and a shape going up and down.
        p.bx(36, 63, 24, 11, hex(0xf6f0e4));
        p.oval(48, 69, 6, 5, hex(0x4a3530));
        p.wash(44, 70, 8, 4, hex(0xf0c8a0));
        let up = (sin(t as f32 * 0.04) * 1.5) as i32;
        p.bx(31, 75, 34, 31, quilt);
        p.oval(47, 88, 11, 13 + up, shade(quilt, 116));
        p.ln(37, 78, 40, 103, shade(quilt, 70));
        p.ln(58, 78, 55, 103, shade(quilt, 70));
        return;
    }
    let made = look.dreams >= 3 || look.hour == Hour::False;
    p.bx(36, 63, 24, 10, hex(0xf6f0e4));
    if made {
        p.bx(31, 76, 34, 30, quilt);
        p.wash(31, 76, 34, 4, hex(0xf6f0e4));
    } else {
        // Thrown back.
        p.shape(&[[31, 84], [44, 78], [65, 88], [65, 106], [31, 106]], quilt);
        p.shape(&[[44, 78], [66, 74], [72, 90], [65, 88]], shade(quilt, 120));
    }
    if p.0 {
        for j in 0..3 {
            for i in 0..4 {
                pset(36 + i * 8, 90 + j * 6, shade(quilt, 135));
            }
        }
    }
}

/// It was a pot of soil. It is a bean.
fn plant(look: &FlatLook, p: &Pen, t: u32) {
    p.bx(121, 64, 13, 12, hex(0x6a4c38));
    p.shape(&[[122, 56], [133, 56], [131, 64], [124, 64]], hex(0xb8643c));
    p.wash(123, 56, 9, 2, hex(0x3c2a20));
    let n = look.dreams as i32;
    if n == 0 {
        return;
    }
    if n >= 4 {
        // The pencil you gave it.
        p.ln(130, 56, 130, 36, JUMPER);
        p.wash(130, 35, 1, 2, hex(0x1c1820));
    }
    let tall = [0, 4, 9, 13, 19, 23, 34][n.min(6) as usize];
    let green = hex(0x5a9a48);
    let sway = |y: i32| (sin(t as f32 * 0.03 + y as f32 * 0.2) * 0.8) as i32;
    let mut last = (127, 56);
    for i in 1..=tall {
        // It leans at the window, until there is something to climb.
        let x = if n < 4 { 127 - i * i / 30 } else { 129 + [0, 1, 2, 1][(i / 2 % 4) as usize] - if i > 21 { (i - 21) * 2 / 3 } else { 0 } };
        let q = (x + sway(i), 56 - i);
        line(last.0, last.1, q.0, q.1, if p.0 { green } else { al(hex(0xa8d88a), 150) });
        if i % 5 == 4 && i > 5 {
            let s = if i / 5 % 2 == 0 { 1 } else { -1 };
            let leaf = [[q.0, q.1], [q.0 + s * 3, q.1 - 3], [q.0 + s * 7, q.1 - 1], [q.0 + s * 3, q.1 + 2]];
            p.shape(&leaf, shade(green, 118));
        }
        last = q;
    }
    if n >= 2 {
        p.oval(last.0 - 2, last.1 - 1, 2, 1, shade(green, 130));
        p.oval(last.0 + 2, last.1 - 1, 2, 1, shade(green, 118));
    }
    if n >= 6 && p.0 {
        for (x, y) in [(124, 40), (133, 34), (127, 28)] {
            rectfill(x, y, 2, 2, hex(0xf07060));
        }
    }
}

fn radio(look: &FlatLook, p: &Pen, t: u32) {
    p.bx(142, 64, 24, 12, hex(0x6a4c38));
    p.ln(144, 70, 163, 70, hex(0x4a3428));
    p.bx(144, 53, 20, 11, hex(0xa86a3c));
    p.wash(146, 55, 9, 7, hex(0x5a3820));
    if p.0 {
        for i in 0..4 {
            line(146, 55 + i * 2, 154, 55 + i * 2, hex(0xc89a60));
        }
    }
    p.wash(157, 55, 6, 3, if look.dreams > 0 { hex(0xffd070) } else { hex(0x4a4438) });
    p.wash(157 + look.dreams.min(5) as i32, 55, 1, 3, hex(0xc83c30));
    p.wash(158, 60, 2, 2, hex(0xe8dcc0));
    p.wash(161, 60, 2, 2, hex(0xe8dcc0));
    let sway = if look.dreams > 0 { (sin(t as f32 * 0.2) * 0.6) as i32 } else { 0 };
    p.ln(162, 53, 170 + sway, 38, hex(0xc8ccd0));
}

fn clock(look: &FlatLook, p: &Pen, t: u32) {
    let (cx, cy) = (178, 30);
    p.oval(cx, cy, 10, 10, hex(0x3a4048));
    p.oval(cx, cy, 8, 8, hex(0xf6f0dc));
    let (h, m, wrong) = match look.clock {
        Clock::Stopped => (4.0, 4.0, false),
        Clock::Goes(h, m) => (h as f32, m as f32, false),
        Clock::Wrong(0) => (8.0, 10.0, false),
        Clock::Wrong(1) => (2.0, 40.0, false),
        Clock::Wrong(_) => (4.0, 4.0, true),
    };
    let ink = if p.0 { hex(0x20222a) } else { al(LEAD, 230) };
    for i in 0..12 {
        let a = i as f32 * core::f32::consts::FRAC_PI_6;
        pset(cx + (sin(a) * 6.6 + 0.5) as i32, cy - (cos(a) * 6.6 + 0.5) as i32, al(hex(0x20222a), 160));
    }
    // On the wrong side of the glass: outside the rim, and pointing in.
    let hand = |turn: f32, long: f32| {
        let (s, c) = (sin(turn * core::f32::consts::TAU), cos(turn * core::f32::consts::TAU));
        let (from, to) = if wrong { (11.0, 11.0 + long) } else { (0.0, long) };
        line(cx + (s * from) as i32, cy - (c * from) as i32, cx + (s * to) as i32, cy - (c * to) as i32, ink);
    };
    hand(m / 60.0, 6.0);
    hand((h % 12.0 + m / 60.0) / 12.0, 4.0);
    if matches!(look.clock, Clock::Goes(..)) && p.0 {
        let a = (t / 60 % 60) as f32 / 60.0 * core::f32::consts::TAU;
        line(cx, cy, cx + (sin(a) * 6.0) as i32, cy - (cos(a) * 6.0) as i32, hex(0xc83c30));
    }
}

fn phone(look: &FlatLook, p: &Pen, t: u32) {
    p.bx(188, 64, 16, 12, hex(0x6a4c38));
    let j = if look.ringing && t % 120 < 70 { (t as i32 / 2) % 3 - 1 } else { 0 };
    let red = hex(0xb03c34);
    p.shape(&[[190 + j, 64], [202 + j, 64], [200 + j, 57], [192 + j, 57]], red);
    p.oval(196 + j, 61, 3, 2, hex(0xf0e8d8));
    p.bx(189 + j, 53 - j.abs(), 14, 3, shade(red, 120));
    p.wash(189 + j, 53 - j.abs(), 3, 5, shade(red, 120));
    p.wash(200 + j, 53 - j.abs(), 3, 5, shade(red, 120));
}

fn kitchen(look: &FlatLook, p: &Pen, t: u32) {
    // The side, a sink, and a fridge with a number on it.
    p.bx(206, 60, 34, 16, hex(0xc8c0ac));
    p.bx(206, 57, 34, 4, hex(0x7a8a90));
    p.ln(217, 62, 217, 75, hex(0x8a8474));
    p.ln(228, 62, 228, 75, hex(0x8a8474));
    p.bx(210, 57, 9, 3, hex(0x4a5a60));
    p.ln(214, 57, 214, 51, hex(0xd0d8dc));
    p.ln(214, 51, 211, 52, hex(0xd0d8dc));
    p.bx(206, 30, 18, 13, hex(0xb8b09c));
    p.ln(215, 31, 215, 42, hex(0x8a8474));
    p.bx(226, 28, 12, 9, PAPER);
    if p.0 {
        // The number, where it can be found.
        for i in 0..3 {
            line(228, 30 + i * 2, 235 - i, 30 + i * 2, INK);
        }
    }
    // Kettle.
    p.shape(&[[221, 57], [227, 57], [226, 51], [222, 51]], hex(0xc0c8cc));
    if look.hour == Hour::False || look.hour == Hour::Morning {
        for i in 0..4 {
            let k = (t as i32 / 3 + i * 8) % 32;
            pset(220 - k / 6 + (sin(k as f32 * 0.4) * 1.5) as i32, 50 - k / 2, al(hex(0xffffff), 150 - k * 4));
        }
    }
    if look.dish {
        // A rooster on it.
        p.oval(234, 55, 5, 3, hex(0xf4f0e8));
        p.wash(232, 53, 3, 2, hex(0xc83c30));
        p.wash(235, 53, 2, 1, hex(0x3a7a4a));
        p.wash(231, 52, 1, 1, hex(0xe8b030));
    }
}

fn desk(look: &FlatLook, p: &Pen) {
    let oak = hex(0x9a6c44);
    // The chair, if it isn't under the handle.
    if look.door_steps >= 1 {
        chair(p, 157, 126);
    }
    p.shape(&[[144, 100], [198, 100], [201, 111], [141, 111]], shade(oak, 114));
    p.bx(142, 111, 58, 11, oak);
    p.ln(160, 112, 160, 121, shade(oak, 60));
    p.ln(181, 112, 181, 121, shade(oak, 60));
    // The lamp.
    let on = look.hour == Hour::Evening;
    p.wash(147, 103, 6, 2, hex(0x2c4a3c));
    p.ln(150, 103, 150, 94, hex(0xd8b060));
    p.shape(&[[143, 96], [157, 96], [153, 89], [147, 89]], if on { hex(0xffe8a8) } else { hex(0x3c7a58) });
    // The log: a notebook, shut or open, and a pencil.
    if look.hour == Hour::Evening || look.hour == Hour::Dark {
        p.shape(&[[161, 101], [170, 102], [170, 109], [160, 108]], PAPER);
        p.shape(&[[179, 101], [170, 102], [170, 109], [180, 108]], shade(PAPER, 94));
        if p.0 {
            for i in 0..3 {
                line(162, 103 + i * 2, 168, 103 + i * 2, LEAD_ON_PAPER);
                line(172, 103 + i * 2, 176 - i, 103 + i * 2, INK);
            }
        }
    } else {
        p.shape(&[[164, 101], [176, 101], [177, 109], [163, 109]], hex(0x2c3a5e));
        p.wash(167, 103, 6, 2, PAPER);
    }
    p.ln(173, 100, 181, 104, JUMPER);
}

fn report(look: &FlatLook, p: &Pen) {
    if look.report_open {
        p.shape(&[[183, 101], [196, 101], [198, 109], [182, 109]], PAPER);
        if p.0 {
            for i in 0..3 {
                line(185, 103 + i * 2, 194, 103 + i * 2, INK);
            }
        }
        return;
    }
    // As thick as a phone book.
    p.shape(&[[184, 98], [196, 98], [198, 105], [183, 105]], hex(0xc8a878));
    p.wash(183, 105, 15, 4, hex(0xe8e0d0));
    if p.0 {
        line(183, 107, 197, 107, hex(0xa89c88));
        line(187, 101, 193, 101, hex(0x5a4a38));
    }
    for i in 1..look.envelopes as i32 {
        p.shape(&[[185 + i, 97 - i * 3], [196 + i, 96 - i * 3], [197 + i, 102 - i * 3], [186 + i, 103 - i * 3]], hex(0xf4eee0));
    }
}

pub fn chair_at_door(p_fill: bool) {
    let p = Pen(p_fill, al(LEAD, 150));
    let c = hex(0xb07a48);
    // Tipped back, its top rail under the handle.
    p.ln(264, 43, 258, 66, c);
    p.ln(273, 43, 268, 66, c);
    p.bx(263, 40, 12, 4, c);
    p.shape(&[[260, 55], [271, 55], [268, 60], [256, 60]], shade(c, 118));
    p.ln(257, 60, 262, 70, c);
    p.ln(267, 60, 272, 70, c);
}

fn chair(p: &Pen, x: i32, y: i32) {
    let c = hex(0xb07a48);
    p.bx(x + 2, y - 18, 12, 4, c);
    p.ln(x + 2, y - 14, x + 2, y - 4, c);
    p.ln(x + 13, y - 14, x + 13, y - 4, c);
}

/// Something small from each place, as they turn up.
fn shelf(look: &FlatLook, pass: Pass) {
    let p = Pen(pass == Pass::Colour, al(LEAD, 150));
    let c = hex(0x7a5a40);
    p.bx(268, 88, 20, 42, c);
    for i in 0..3 {
        let y = 90 + i * 13;
        p.wash(270, y, 16, 11, hex(0x4a3428));
        p.ln(269, y + 11, 286, y + 11, shade(c, 140));
        // Until then, what was on it: a space, and dust.
        for j in 0..2 {
            let n = (i * 2 + j + 1) as usize;
            if look.keepsakes[n] {
                crate::dream_view::small(n, 274 + j * 8, y + 9, pass);
            }
        }
    }
}
