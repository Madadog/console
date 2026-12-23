//! The thing in the dream. Far off, or hunting, it is a tall wrong shape gone
//! over and over in pencil. Near, and not hunting, it is somebody, with their
//! hands full: the same person all along, and the same walk.

use super::{DreamLook, ItLook};
use crate::art::*;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

pub fn who(place: usize) -> Person {
    match place {
        1 => Person::Kofi,
        2 => Person::Jo,
        3 => Person::Ida,
        4 => Person::Priya,
        5 => Person::Foreman,
        _ => Person::Callum,
    }
}

/// How plainly you can see who it is: 1 within three tiles, if it isn't after
/// you. She is always who she is, under that lamp.
fn clear(look: &DreamLook, it: &ItLook) -> f32 {
    let d = (it.body.x - look.ellis.x).hypot(it.body.y - look.ellis.y);
    let near = ease((92.0 - d) / 40.0);
    if look.place == 3 {
        return (1.0 - it.alert).max(0.15);
    }
    if it.manner.hunts() { 0.0 } else { near }
}

pub fn draw(look: &DreamLook, it: &ItLook, pass: Pass, t: u32) {
    let k = clear(look, it);
    if look.place == 6 {
        return drift(it, k, pass, t);
    }
    let p = who(look.place);
    let b = it.body;
    if k > 0.02 {
        held(look.place, &b, 1.0, (k * 255.0) as i32, pass, t);
        draw_person(p, &b, pass, (k * 255.0) as i32, t);
        if pass == Pass::Colour && it.wading {
            wade(&b);
        }
    }
    if k < 0.98 {
        shape(look.place, it, 1.0 - k, pass, t);
    }
}

fn wade(b: &Body) {
    let (x, y) = (b.x as i32, b.y as i32);
    ellipsefill(x, y, 9, 3, hex(0x2f7ea6));
    line(x - 9, y - 1, x + 9, y - 1, hex(0x9ad8ea));
}

/// How tall each is, against the person they are.
fn stretch(place: usize) -> f32 {
    match place {
        1 => 1.95,
        2 => 1.8,
        4 => 1.9,
        _ => 1.75,
    }
}

/// The wrong shape: too tall, going too far forward, and never still.
fn shape(place: usize, it: &ItLook, a: f32, pass: Pass, t: u32) {
    let b = it.body;
    let (x, y) = (b.x as i32, b.y as i32);
    let side = match b.facing {
        Facing::Left => -1,
        Facing::Right => 1,
        _ => 0,
    };
    let tall = stretch(place);
    let lean = side * 7;
    let hands = y - (15.0 * tall) as i32;
    if pass == Pass::Colour {
        ellipsefill(x, y, 11, 4, al(hex(0x04040a), (a * 130.0) as i32));
        draw_shape(who(place), &b, pass, tall, al(hex(0x08060e), (a * 246.0) as i32), t);
        burden(place, x + lean * 2 / 3, hands, side, y, t, a, pass);
        if it.wading {
            wade(&b);
        }
        return;
    }
    let c = mix(LEAD, ACCENT[place], it.alert * 0.55);
    draw_shape(who(place), &b, pass, tall, al(c, (a * 105.0) as i32), t);
    // Scribble, up and down the inside of it, from the neck to the knees.
    let boil = (t / 6) as i32;
    let ghost = al(c, (a * 46.0) as i32);
    let (top, foot) = (y - (19.0 * tall) as i32, y - 7);
    let mut last = (x + lean, top);
    for n in 1..=12 {
        let k = n as f32 / 12.0;
        let w = 3 + (k * 4.0) as i32 + (hash(boil, n) % 3) as i32;
        let p = (x + (lean as f32 * (1.0 - k)) as i32 + if n % 2 == 0 { w } else { -w }, top + ((foot - top) as f32 * k) as i32);
        line(last.0, last.1, p.0, p.1, ghost);
        last = p;
    }
    burden(place, x + lean * 2 / 3, hands, side, y, t, a, pass);
    // No face. Two lights where it would be, once it knows where you are.
    if it.alert > 0.05 && b.facing != Facing::Up {
        let (ex, ey) = (x + (lean as f32 * 1.3) as i32, y - (22.0 * tall) as i32);
        let lit = al(mix(c, hex(0xffffff), 0.7), (it.alert * a * 255.0) as i32);
        for s in [-2, 2] {
            rectfill(ex + s + side - 1, ey, 2, 2, lit);
        }
        glow(ex, ey, 9, ACCENT[place], 0.3 * it.alert * a);
    }
}

/// What it is carrying, as you first take it for: long, or many, or swinging.
#[allow(clippy::too_many_arguments)]
fn burden(place: usize, x: i32, y: i32, side: i32, foot: i32, t: u32, a: f32, pass: Pass) {
    let fill = pass == Pass::Colour;
    let c = if fill { al(hex(0x0c0a14), (a * 235.0) as i32) } else { al(LEAD, (a * 190.0) as i32) };
    let s = if side == 0 { 1 } else { side };
    let sway = (sin(t as f32 * 0.09) * 3.0) as i32;
    match place {
        1 => {
            // Over the shoulder: a scythe, you'd think. It's a spade.
            line(x + s * 6, y + 14, x - s * 12, y - 16 + sway / 2, c);
            line(x + s * 6, y + 15, x - s * 12, y - 15 + sway / 2, c);
            let (bx, by) = (x - s * 12, y - 16 + sway / 2);
            let blade = [[bx - 4, by - 2], [bx + 4, by - 4], [bx + 2, by - 13], [bx - 5, by - 11]];
            if fill { polyfill(&blade, c) } else { poly(&blade, c) }
        }
        2 => {
            // Straps and bags, and one arm up. Somebody waving down a tram.
            line(x + s * 4, y, x + s * 11, y - 15 + sway, c);
            line(x + s * 5, y, x + s * 12, y - 15 + sway, c);
            for i in 0..2 {
                let bx = x - s * (8 + i * 5) - sway;
                line(x - s * 3, y + 1, bx, y + 11 + i * 3, c);
                if fill { ellipsefill(bx, y + 15 + i * 3, 4, 5, c) } else { ellipse(bx, y + 15 + i * 3, 4, 5, c) }
            }
        }
        3 => {
            for i in 0..5 {
                let bx = x - 7 + (hash(i, 3) % 4) as i32;
                if fill { rectfill(bx, y + 9 - i * 4, 13, 4, c) } else { rect(bx, y + 9 - i * 4, 13, 4, c) }
            }
        }
        4 => {
            // Wings. It's a towel. One hand out for the wall.
            let w = 13 + sway;
            let wing = [[x - 3, y - 2], [x - w, y + 6], [x - w - 2, y + 19], [x, y + 8], [x + w + 2, y + 19], [x + w, y + 6], [x + 3, y - 2]];
            if fill { polyfill(&wing, c) } else { poly(&wing, c) }
            line(x, y + 2, x + s * 18, y + 3 + sway / 2, c);
        }
        _ => {
            // A lever as long as it is, dragging.
            line(x + s * 6, y - 4, x - s * 4, foot, c);
            line(x + s * 7, y - 4, x - s * 3, foot, c);
            if fill { circfill(x + s * 7, y - 6, 3, c) } else { circ(x + s * 7, y - 6, 3, c) }
        }
    }
}

/// What was in their hands: now it is only what it is.
fn held(place: usize, b: &Body, k: f32, a: i32, pass: Pass, _t: u32) {
    let fill = pass == Pass::Colour;
    let (x, y) = (b.x as i32, b.y as i32);
    let s = if b.facing == Facing::Left { -1 } else { 1 };
    let c = |c: u32| if fill { al(c, a) } else { al(LEAD, a * 3 / 5) };
    let _ = k;
    match place {
        1 => {
            // The spade, stood on its blade, held the way you'd hold a rail.
            line(x + s * 9, y - 22, x + s * 9, y - 5, c(hex(0xb08858)));
            line(x + s * 10, y - 22, x + s * 10, y - 5, c(hex(0x86603e)));
            line(x + s * 9 - 2, y - 23, x + s * 9 + 3, y - 23, c(hex(0xb08858)));
            if fill {
                rectfill(x + s * 9 - 2, y - 6, 6, 7, c(hex(0xa8b0b8)));
            }
        }
        2 => {
            // A carrier bag and a small rucksack that isn't hers.
            if fill {
                rectfill(x - s * 11 - 2, y - 11, 6, 7, c(hex(0xe8e4d8)));
                rectfill(x + s * 9 - 2, y - 12, 6, 7, c(hex(0xd85a4c)));
            }
            line(x - s * 11 + 1, y - 14, x - s * 11 + 1, y - 11, c(hex(0xe8e4d8)));
        }
        3 => {
            if fill {
                rectfill(x - 4, y - 14, 9, 6, c(hex(0x44684e)));
                rectfill(x - 3, y - 15, 7, 5, c(hex(0xf0e8d4)));
                line(x, y - 15, x, y - 10, c(hex(0xa89a80)));
            }
        }
        4 => {
            line(x - 2, y - 15, x, y - 11, c(hex(0xe04a40)));
            line(x + 2, y - 15, x, y - 11, c(hex(0xe04a40)));
            if fill {
                rectfill(x - 1, y - 11, 3, 2, c(hex(0xf0f0f0)));
            }
        }
        _ => {}
    }
}

/// It comes up behind like weather: a bank of snow with nothing in it to be
/// angry with. Then there is a boy.
fn drift(it: &ItLook, k: f32, pass: Pass, t: u32) {
    let (x, y) = (it.body.x, it.body.y);
    let a = 1.0 - k * 0.9;
    let time = t as f32;
    if pass == Pass::Colour {
        ellipsefill(x as i32, y as i32, 40, 7, al(hex(0x10142a), (a * 90.0) as i32));
        fog(x, y - 14.0, 74.0, 34.0, hex(0xaab8d8), 0.75 * a);
    }
    for i in 0..17 {
        let h = |s: i32| chance(i, s + 40);
        // Rolling: each lump goes over the top and under.
        let ang = time * 0.016 * (0.6 + h(1)) + h(2) * core::f32::consts::TAU;
        let (wide, high) = (42.0 + h(3) * 20.0, 15.0 + h(4) * 16.0);
        let px = x + cos(ang) * wide * (0.45 + 0.55 * h(5));
        let py = y - 2.0 - sin(ang).abs() * high - h(6) * 8.0;
        let r = 13.0 + h(7) * 11.0 + sin(time * 0.05 + i as f32) * 1.5;
        if pass == Pass::Colour {
            let up = ((y - py) / 34.0).clamp(0.0, 1.0);
            fog(px, py, r * 1.3, r, mix(hex(0x8496c0), hex(0xf6faff), up), 0.8 * a);
        }
    }
    if k > 0.02 {
        let alpha = (k * 255.0) as i32;
        let b = it.body;
        if pass == Pass::Colour {
            sledge(b.x as i32 + 13, b.y as i32 + 2, alpha);
        }
        draw_person(Person::Callum, &b, pass, alpha, t);
    }
}

pub fn sledge(x: i32, y: i32, a: i32) {
    let c = al(hex(0xe87838), a);
    rectfill(x - 8, y - 5, 16, 3, c);
    line(x - 8, y - 5, x - 10, y - 8, c);
    line(x - 6, y - 2, x + 7, y - 2, al(hex(0x5a5a68), a));
    line(x - 9, y - 7, x - 13, y - 13, al(hex(0xe8e0d0), a));
}
