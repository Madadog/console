//! What is under the dreams, one screen a room. Each place looks like what it
//! runs on: a stairwell with its light on or off; a switchboard; a form.

use crate::art::*;
use crate::deep::{self, copies, dark, line as exchange, Area, Deep, Mover, AGAIN, RH, RW};
use crate::script::{UNDER, UNDER_WHO};
use crate::world::middle;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

const TOP: i32 = 2;
const S: i32 = 16;
const PINK: u32 = hex(0xf0c4cc);
const YELLOW: u32 = hex(0xf0dc92);
const RED: u32 = hex(0xc8323c);
const CHALK: u32 = hex(0x9ab4ff);
const SODIUM: u32 = hex(0xf0dca0);
/// A cord's colour, by its letter.
const CORDS: [u32; 5] = [hex(0xe0604a), hex(0x5aa8e0), hex(0x7ac86a), hex(0xe8c04a), hex(0xb88ad8)];

fn cord(kind: u8) -> u32 {
    CORDS[if kind == b'j' { 4 } else { (kind - b'a') as usize }]
}

pub fn draw(d: &Deep, ellis: Body, t: u32) {
    camera(0, -TOP);
    match &d.area {
        Area::Dark(a) => stairs(a, ellis, t),
        Area::Line(a) => switchboard(a, ellis, t),
        Area::Copies(a) => form(a, ellis, t),
    }
    camera(0, 0);
    if d.lost > 0 {
        // It goes the way that place would do it.
        let k = d.lost as f32 / AGAIN as f32;
        let c = if d.which == 2 { PAPER } else { NIGHT };
        rectfill(0, 0, W, H, al(c, (ease(k * 1.4) * 255.0) as i32));
    } else if d.t < 16 {
        let c = if d.which == 2 { PAPER } else { NIGHT };
        rectfill(0, 0, W, H, al(c, 255 - d.t as i32 * 16));
    }
}

/// The name of it on the way in, and of what lives there.
pub fn draw_name(which: usize, boss: bool, age: i32) {
    let k = (age * 8).min(255 - (age - 130) * 5);
    if k <= 0 {
        return;
    }
    let k = k.min(255);
    let name = if boss { UNDER_WHO[which] } else { UNDER[which] };
    font(FONT_8X8, 1);
    let w = text_width(name);
    let y = 74;
    rectfill(0, y - 9, W, 28, al(NIGHT, k * 3 / 4));
    let shown = (age / 3).clamp(0, name.len() as i32) as usize;
    label(&name[..shown], W / 2 - w / 2, y, al(PAPER, k));
    scrawl(W / 2 - w / 2 - 8, y + 12, W / 2 - w / 2 - 8 + (w + 16) * age.min(45) / 45, y + 12, al(if boss { RED } else { LEAD }, k), 5);
}

fn tiles(mut f: impl FnMut(i32, i32)) {
    for y in 0..RH {
        for x in 0..RW {
            f(x, y);
        }
    }
}

fn someone(p: Person, b: &Body, alpha: i32, t: u32) {
    draw_person(p, b, Pass::Colour, alpha, t);
    draw_person(p, b, Pass::Pencil, alpha, t);
}

fn walking(m: &Mover) -> Body {
    let facing = if m.fx.abs() > m.fy.abs() {
        if m.fx > 0.0 { Facing::Right } else { Facing::Left }
    } else if m.fy < 0.0 {
        Facing::Up
    } else {
        Facing::Down
    };
    Body { x: m.x, y: m.y, facing, pose: Pose::Walk, step: m.walked }
}

// ------------------------------------------------------------- LOWER GROUND

fn stairs(a: &dark::Dark, ellis: Body, t: u32) {
    let lit = a.lit;
    // It dips before it goes.
    let dip = a.going();
    let flicker = if dip > 0.55 && (t / 3) % 5 == 0 { 0.6 } else { 1.0 - 0.35 * dip };
    let power = if lit { flicker * (a.since as f32 / 8.0).min(1.0) } else { 0.0 };
    cls(NIGHT);
    let floor = mix(hex(0x1c1b2a), hex(0x8f8a72), power);
    let wall = mix(hex(0x12111c), hex(0x55604f), power);
    tiles(|x, y| {
        let (px, py) = (x * S, y * S);
        let c = a.room.get(x, y);
        let seed = x * 31 + y * 7;
        match c {
            b'#' => {
                rectfill(px, py, S, S, wall);
                if a.room.get(x, y + 1) != b'#' {
                    rectfill(px, py + 10, S, 6, shade(wall, 70));
                    line(px, py + 15, px + 15, py + 15, al(LEAD, 60));
                }
            }
            b':' => {
                // More stairs, a long way down.
                let deep = 16 + ((x + y) % 2) * 5;
                line(px, py + 8, px + 15, py + 8, al(LEAD, deep));
            }
            b'o' | b'x' => {
                let own = if c == b'o' { SODIUM } else { CHALK };
                if dark::holds(c, lit) {
                    let k = (a.since as f32 / 10.0).min(1.0);
                    let base = if c == b'o' { shade(floor, 112) } else { mix(NIGHT, CHALK, 0.42) };
                    rectfill(px, py, S, S, al(base, (k * 255.0) as i32));
                    scrawl_box(px + 1, py + 1, S - 2, S - 2, al(own, 190), seed);
                    if c == b'x' {
                        hatch(px + 3, py + 3, 10, 10, 4, al(CHALK, 90));
                    }
                    // About to go.
                    if c == b'o' && dip > 0.4 && (t / 4) % 2 == 0 {
                        rect(px + 3, py + 3, 10, 10, al(RED, 150));
                    }
                } else {
                    // Where it would be: corners, and nothing between.
                    for (cx, cy, sx, sy) in [(px + 2, py + 2, 1, 1), (px + 13, py + 2, -1, 1), (px + 2, py + 13, 1, -1), (px + 13, py + 13, -1, -1)] {
                        line(cx, cy, cx + sx * 3, cy, al(own, 130));
                        line(cx, cy, cx, cy + sy * 3, al(own, 130));
                    }
                }
            }
            _ => {
                rectfill(px, py, S, S, floor);
                if hash(x, y) % 4 == 0 {
                    pset(px + 3 + (hash(y, x) % 9) as i32, py + 5, al(LEAD, 110));
                }
                line(px, py + 15, px + 15, py + 15, shade(floor, 82));
                if a.room.get(x, y + 1) == b':' {
                    rectfill(px, py + 13, S, 3, shade(floor, 62));
                }
            }
        }
        if c == b'E' {
            way_down(px, py, lit);
        }
    });
    // The switch's own little light.
    for c in &a.coats {
        coat(a, c, lit, t);
    }
    someone(Person::Ellis, &ellis, 255, t);
    if !lit {
        let (x, y) = (ellis.x as i32, ellis.y as i32 - 8);
        glow(x, y, 46, hex(0x3a4a80), 0.5);
    } else {
        blend(Blend::Multiply);
        rectfill(0, -TOP, W, H, mix(hex(0x6c6a88), hex(0xfff8dc), power));
        blend(Blend::Alpha);
        glow(W / 2, 0, 150, SODIUM, 0.13 * power);
    }
    if let Some(left) = a.left.filter(|_| lit) {
        // The timer, turning back to nothing.
        let k = (left as f32 / 200.0).min(1.0);
        rectfill(W / 2 - 20, -1, 40, 3, al(NIGHT, 170));
        rectfill(W / 2 - 20, -1, (40.0 * k) as i32, 3, if k < 0.3 { RED } else { SODIUM });
    }
}

fn way_down(px: i32, py: i32, lit: bool) {
    let c = if lit { hex(0x2a2834) } else { hex(0x0a0910) };
    rectfill(px + 1, py + 1, 14, 14, c);
    for i in 0..4 {
        line(px + 2 + i, py + 3 + i * 3, px + 13 - i, py + 3 + i * 3, al(LEAD, 210 - i * 45));
    }
}

fn coat(a: &dark::Dark, c: &dark::Coat, lit: bool, t: u32) {
    let b = &c.body;
    let blue = hex(0x26334f);
    if c.falls > 0 {
        // Down, and round, and smaller.
        let k = c.falls as f32 / dark::FALLS as f32;
        if k < 1.0 {
            let s = 1.0 - k * 0.85;
            let (x, y) = (b.x + sin(k * 9.0) * 5.0 * k, b.y - 4.0 + k * 16.0);
            let wide = (7.0 * s) as i32;
            trifill(x as i32 - wide, y as i32 + (9.0 * s) as i32, x as i32 + wide, y as i32 + (7.0 * s) as i32, x as i32, y as i32 - (9.0 * s) as i32, al(blue, 255 - (k * 180.0) as i32));
            for i in 0..3 {
                circ(b.x as i32, b.y as i32, (k * 30.0) as i32 - i * 5, al(CHALK, (120.0 * (1.0 - k)) as i32));
            }
        }
        return;
    }
    let (x, y) = (b.x as i32, b.y as i32);
    if lit {
        // It's a coat. It's standing up, that's all.
        shadow(x, y, 6);
        line(x, y - 27, x, y - 22, LEAD);
        trifill(x - 8, y - 2, x + 8, y - 2, x, y - 26, blue);
        rectfill(x - 6, y - 19, 12, 17, blue);
        line(x, y - 21, x, y - 3, hex(0x141c30));
        rectfill(x - 7, y - 9, 14, 2, hex(0xc8d858));
        pset(x + 2, y - 15, SODIUM);
        pset(x + 2, y - 11, SODIUM);
        scrawl(x - 8, y - 2, x - 3, y - 21, al(LEAD, 170), 3);
        scrawl(x + 8, y - 2, x + 3, y - 21, al(LEAD, 170), 4);
    } else {
        let mut body = walking(b);
        if a.since < 16 {
            body.pose = Pose::Stand;
        }
        draw_shape(Person::Foreman, &body, Pass::Colour, 1.35, hex(0x05040a), t);
        draw_shape(Person::Foreman, &body, Pass::Pencil, 1.35, al(CHALK, 220), t);
        pset(x - 2, y - 27, PAPER);
        pset(x + 2, y - 27, PAPER);
    }
}

// ------------------------------------------------------------- THE EXCHANGE

fn switchboard(a: &exchange::Exchange, ellis: Body, t: u32) {
    let boss = !a.tones.is_empty();
    cls(hex(0x120e14));
    let floor = hex(0x6a4f42);
    tiles(|x, y| {
        let (px, py) = (x * S, y * S);
        match a.room.get(x, y) {
            b'#' => {
                rectfill(px, py, S, S, hex(0x261c22));
                if a.room.get(x, y + 1) != b'#' {
                    rectfill(px, py + 13, S, 3, hex(0x8a6a48));
                }
                // Sockets, and sockets.
                for i in 0..2 {
                    for j in 0..2 {
                        let on = hash(x * 2 + i, y * 2 + j + (t / 90) as i32) % 23 == 0;
                        rectfill(px + 3 + i * 8, py + 3 + j * 8, 2, 2, if on { hex(0xd8a850) } else { hex(0x0c090c) });
                    }
                }
            }
            c => {
                rectfill(px, py, S, S, floor);
                line(px, py + 15, px + 15, py + 15, al(NIGHT, 70));
                line(px + 15, py, px + 15, py + 15, al(NIGHT, 50));
                if c == b'E' {
                    way_down(px, py, true);
                }
                if c == b'D' {
                    if a.plugged() {
                        rectfill(px + 5, py, 6, 2, al(LEAD, 130));
                    } else {
                        rectfill(px + 4, py - 2, 8, 18, hex(0x8a6a48));
                        scrawl_box(px + 4, py - 2, 8, 18, LEAD, 3);
                        rectfill(px + 7, py + 6, 2, 3, RED);
                    }
                }
            }
        }
    });
    if boss {
        // The floor it has left.
        for tone in &a.tones {
            let from = deep::at(tone.x, tone.y);
            let far = deep::field(from, &|x, y| matches!(a.room.get(x, y), b'.' | b'S' | b'T') && !a.laid((x, y)));
            let c = if tone.held { hex(0x7ac86a) } else { mix(hex(0x503048), RED, (1.0 - (a.space as f32 / 90.0)).clamp(0.0, 1.0) * 0.5) };
            tiles(|x, y| {
                let d = far[deep::index((x, y))];
                if d != u16::MAX {
                    // The beat goes out from it.
                    let on = (t as i32 / 3 - d as i32).rem_euclid(18) < 3;
                    rectfill(x * S, y * S, S, S, al(c, if on { 130 } else { 60 }));
                }
            });
        }
    }
    // Jacks.
    tiles(|x, y| {
        let c = a.room.get(x, y);
        if !matches!(c, b'a'..=b'd' | b'j') {
            return;
        }
        let (cx, cy) = (x * S + 8, y * S + 8);
        let used = a.laid((x, y));
        circfill(cx, cy, 6, hex(0x0c090c));
        circ(cx, cy, 6, cord(c));
        circ(cx, cy, 5, shade(cord(c), 60));
        let wanted = a.trailing.as_ref().is_some_and(|k| k.kind == c && k.way[0] != (x, y)) && !used;
        if used {
            circfill(cx, cy, 3, cord(c));
        } else if wanted && (t / 10) % 2 == 0 {
            circ(cx, cy, 8, al(cord(c), 200));
        }
        if c != b'j' {
            // Not only by colour.
            font(FONT_MICRO, 1);
            text_centered(["1", "2", "3", "4"][(c - b'a') as usize], cx + 1, cy - 2, if used { NIGHT } else { PAPER });
        }
    });
    for c in &a.cords {
        lead(&c.way, None, cord(c.kind), t);
    }
    if let Some(c) = &a.trailing {
        lead(&c.way, Some((ellis.x, ellis.y - 6.0)), cord(c.kind), t);
    }
    someone(Person::Ellis, &ellis, 255, t);
    if let Some(c) = &a.trailing {
        // What is left on the drum, when it begins to matter.
        let left = a.most - c.way.len();
        if left < 9 {
            font(FONT_MICRO, 1);
            let s = format!("{left}");
            label_small(&s, ellis.x as i32 - text_width(&s) / 2, ellis.y as i32 - 32, if left < 4 { hex(0xff8a7a) } else { PAPER });
        }
    }
    for tone in &a.tones {
        engaged(tone, a.held, t);
    }
}

/// A cord, sagging a little, and its shadow.
fn lead(way: &[(i32, i32)], hand: Option<(f32, f32)>, c: u32, t: u32) {
    let mut p: Vec<(i32, i32)> = way.iter().map(|&w| { let m = middle(w); (m.0 as i32, m.1 as i32) }).collect();
    if let Some(h) = hand {
        p.pop();
        p.push((h.0 as i32, h.1 as i32));
    }
    for (off, col, wide) in [(3, al(NIGHT, 130), 1i32), (0, shade(c, 62), 2), (0, c, 0)] {
        for k in p.windows(2) {
            for w in -wide..=wide {
                if wide != 2 || w.abs() == 2 {
                    line(k[0].0 + w, k[0].1 + off, k[1].0 + w, k[1].1 + off, col);
                    line(k[0].0, k[0].1 + w + off, k[1].0, k[1].1 + w + off, col);
                }
            }
        }
    }
    // Plugged in, there's somebody on it.
    if hand.is_none() && p.len() > 1 {
        let n = (t as usize / 5) % (p.len() * 2);
        if n < p.len() {
            circfill(p[n].0, p[n].1, 2, PAPER);
        }
    }
}

fn engaged(tone: &exchange::Tone, held: u32, t: u32) {
    let on = held == 0 && (t / 22) % 2 == 0;
    let k = 1.0 - (held as f32 / exchange::HELD as f32).min(1.0);
    let (x, y) = (tone.x, tone.y - 4.0);
    let c = if tone.held { hex(0x9ad88a) } else { hex(0xff7a6a) };
    glow(x as i32, y as i32, if on { 30 } else { 22 }, c, 0.7 * k);
    // A ring that is being shaken by a note.
    let r = (if on { 9.0 } else { 6.5 }) * (0.25 + 0.75 * k);
    for pass in 0..2 {
        let mut last = None;
        for i in 0..=26 {
            let a = i as f32 / 26.0 * core::f32::consts::TAU;
            let wob = r + sin(a * 9.0 + t as f32 * 0.7 + pass as f32 * 2.0) * if on { 2.6 } else { 0.8 } * k;
            let p = ((x + cos(a) * wob) as i32, (y + sin(a) * wob) as i32);
            if let Some((lx, ly)) = last {
                line(lx, ly, p.0, p.1, if pass == 0 { c } else { al(PAPER, 200) });
            }
            last = Some(p);
        }
    }
    circfill(x as i32, y as i32, 2, NIGHT);
}

// --------------------------------------------------------------- TRIPLICATE

const SHEETS: [u32; 3] = [PAPER, PINK, YELLOW];

fn form(a: &copies::Copies, ellis: Body, t: u32) {
    let sheet = SHEETS[a.number()];
    cls(sheet);
    for i in 0..23 {
        line(0, i * 8, W, i * 8, al(hex(0x7a90c0), 46));
    }
    let boxes = a.boxes();
    tiles(|x, y| {
        let (px, py) = (x * S, y * S);
        let seed = x * 13 + y * 5;
        match a.room.get(x, y) {
            b'#' => {
                rectfill(px, py, S, S, shade(sheet, 78));
                hatch(px, py, S, S, 4, al(INK, 60));
                for (dx, dy, l) in [(0, 1, (px, py + 15, px + 15, py + 15)), (0, -1, (px, py, px + 15, py)), (1, 0, (px + 15, py, px + 15, py + 15)), (-1, 0, (px, py, px, py + 15))] {
                    if a.room.get(x + dx, y + dy) != b'#' {
                        scrawl(l.0, l.1, l.2, l.3, al(INK, 200), seed);
                    }
                }
            }
            c @ b'1'..=b'4' => {
                let down = a.down >> (c - b'1') & 1 != 0;
                circfill(px + 8, py + 8, 7, if down { INK } else { al(!0, 150) });
                circ(px + 8, py + 8, 7, INK);
                font(FONT_8X8, 1);
                text(["A", "B", "C", "D"][(c - b'1') as usize], px + 5, py + 4, if down { sheet } else { INK });
            }
            d @ b'5'..=b'8' => {
                font(FONT_8X8, 1);
                if a.open(d) {
                    rect(px, py, S, S, al(INK, 60));
                } else {
                    rectfill(px + 1, py + 1, 14, 14, INK);
                    text(["A", "B", "C", "D"][(d - b'5') as usize], px + 5, py + 4, sheet);
                }
            }
            b'E' => {
                rect(px + 1, py + 1, 14, 14, INK);
                line(px + 4, py + 8, px + 11, py + 8, INK);
                line(px + 8, py + 5, px + 11, py + 8, INK);
                line(px + 8, py + 11, px + 11, py + 8, INK);
            }
            _ => {}
        }
    });
    for &(x, y) in &boxes {
        let (px, py) = (x * S, y * S);
        let someone = a.everyone().iter().flatten().any(|p| deep::at(p.0, p.1) == (x, y));
        rectfill(px, py, S, S, al(!0, 160));
        rect(px, py, S, S, INK);
        rect(px - 2, py - 2, S + 4, S + 4, if someone { hex(0x3a8a4a) } else { al(RED, 170) });
        font(FONT_MICRO, 1);
        text("SIGN", px, py - 8, al(INK, 200));
        if someone && a.signing > 0 {
            // Being signed.
            let k = (a.signing as f32 / copies::TO_SIGN as f32).min(1.0);
            scrawl(px + 2, py + 12, px + 2 + (12.0 * k) as i32, py + 11, INK, 4);
        }
    }
    // The ones before, each on its own paper.
    for (i, c) in a.copies.iter().enumerate() {
        let m = c.at(a.clock);
        let moving = a.clock > 0 && a.clock < c.way.len() && c.struck.is_none();
        let mut b = walking(&Mover { x: m.x, y: m.y, fx: m.fx, fy: m.fy, walked: m.walked });
        if !moving {
            b.pose = Pose::Stand;
        }
        rrectfill(m.x as i32 - 8, m.y as i32 - 23, 16, 26, 3, al(SHEETS[i], 200));
        rrect(m.x as i32 - 8, m.y as i32 - 23, 16, 26, 3, al(INK, 90));
        draw_ink(Person::Ellis, &b, SHEETS[i], 210);
        if c.struck.is_some() {
            for d in 0..2 {
                line(m.x as i32 - 9, m.y as i32 - 18 + d, m.x as i32 + 9, m.y as i32 - 4 + d, RED);
                line(m.x as i32 - 9, m.y as i32 - 4 + d, m.x as i32 + 9, m.y as i32 - 18 + d, RED);
            }
        }
    }
    draw_ink(Person::Ellis, &ellis, sheet, 255);
    if let Some(pen) = &a.pen {
        examiner(a, pen, t);
    }
    // At the foot, where a form says it.
    font(FONT_MICRO, 1);
    let what = ["WHITE COPY, 1 OF 3", "PINK COPY, 2 OF 3", "YELLOW COPY, 3 OF 3"][a.number()];
    text(what, 4, H - TOP - 9, INK);
    if a.pen.is_some() && !a.gentle {
        for i in 0..copies::STRIKES as i32 {
            let x = W - 10 - i * 8;
            rect(x, H - TOP - 9, 6, 6, al(INK, 150));
            if i < a.strikes as i32 {
                line(x, H - TOP - 9, x + 5, H - TOP - 4, RED);
                line(x + 5, H - TOP - 9, x, H - TOP - 4, RED);
            }
        }
    }
    // Handed in: the sheet comes off.
    if a.since < 18 && a.clock == 0 && a.since > 0 {
        let k = a.since as i32 * 20;
        rectfill(k, -TOP, W, H, al(SHEETS[(a.number() + 2) % 3], 235));
        line(k, -TOP, k, H, INK);
    }
}

fn examiner(a: &copies::Copies, pen: &Mover, t: u32) {
    let done = a.signing >= copies::TO_SIGN;
    let mut b = walking(pen);
    if a.after.is_none() || done {
        b.pose = Pose::Stand;
    }
    let (x, y) = (pen.x as i32, pen.y as i32);
    draw_shape(Person::Foreman, &b, Pass::Colour, 1.3, hex(0x2a1418), t);
    draw_shape(Person::Foreman, &b, Pass::Pencil, 1.3, if done { al(INK, 200) } else { RED }, t);
    // The pen, held up like a lance.
    let side = if pen.fx < 0.0 { -1 } else { 1 };
    let (hx, hy) = (x + side * 8, y - 13);
    let up = if a.after.is_some() { 3 } else { 12 };
    for i in 0..3 {
        line(hx, hy + i, hx + side * 13, hy - up + i, if i == 1 { hex(0xff5a5a) } else { RED });
    }
    pset(hx + side * 14, hy - up + 1, INK);
    // Whom it has seen.
    if let Some(p) = a.after.and_then(|i| a.everyone()[i]) {
        let (px, py) = (p.0 as i32, p.1 as i32);
        if (t / 6) % 2 == 0 {
            rrect(px - 11, py - 26, 22, 30, 4, RED);
        }
    }
}

// ------------------------------------------------------------ the back cover

/// Inside the back cover, in pencil; or the last page, in ink. The last of
/// `lines` that is `shown` is still being written, by `k`.
pub fn draw_page(lines: &[&str], shown: usize, k: f32, ink: bool, t: u32) {
    let _ = t;
    cls(hex(0x15111c));
    glow(90, 40, 210, hex(0xffc878), 0.16);
    let (x0, w) = (34, 252);
    let paper = if ink { PAPER } else { hex(0xcbb894) };
    rectfill(x0 + 4, 12, w, 162, al(NIGHT, 140));
    rectfill(x0, 8, w, 162, paper);
    if ink {
        for i in 0..11 {
            line(x0, 26 + i * 13, x0 + w, 26 + i * 13, al(hex(0x7a94c4), 80));
        }
        line(x0 + 18, 8, x0 + 18, 170, al(RED, 70));
    } else {
        // Board, with the endpaper lifting.
        hatch(x0, 8, w, 162, 9, al(hex(0x8a7450), 34));
        scrawl_box(x0 + 5, 13, w - 10, 152, al(hex(0x7a6446), 120), 9);
        font(FONT_MICRO, 1);
        text("192 PAGES. FEINT, MARGIN.", x0 + 12, 157, al(hex(0x7a6446), 150));
    }
    let c = if ink { INK } else { LEAD_ON_PAPER };
    let gap = if ink { 26 } else { 42 };
    font(FONT_8X8, 1);
    for (i, l) in lines.iter().enumerate().take(shown) {
        let y = if ink { 18 } else { 28 } + i as i32 * gap;
        let part = if i + 1 == shown { k } else { 1.0 };
        let mut left = (l.len() as f32 * part) as usize;
        for (r, row) in wrap(l, 27).into_iter().enumerate() {
            let n = left.min(row.len());
            text(&row[..n], x0 + 24, y + r as i32 * 13, c);
            left -= n;
        }
    }
}
