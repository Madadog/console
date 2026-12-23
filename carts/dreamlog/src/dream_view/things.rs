//! Lamps, words, signs and keepsakes; plates and doors; the stairwell's doors.

use super::DreamLook;
use crate::art::*;
use crate::maps;
use crate::words::*;
use crate::world::*;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

fn wood() -> u32 {
    hex(0x7a5638)
}

/// What lies flat: plates, doors, and where it leads.
pub fn flat(look: &DreamLook, cam: (i32, i32), pass: Pass, t: u32) {
    let m = look.map;
    let accent = ACCENT[look.place];
    let (x0, y0) = (cam.0.div_euclid(16), cam.1.div_euclid(16));
    for y in y0..y0 + 14 {
        for x in x0..x0 + 21 {
            let (px, py) = (x * 16, y * 16);
            match m.tile(x, y) {
                Tile::Plate(n) => {
                    let first = m.tile(x - 1, y) != Tile::Plate(n);
                    let last = m.tile(x + 1, y) != Tile::Plate(n);
                    let top = m.tile(x, y - 1) != Tile::Plate(n);
                    let foot = m.tile(x, y + 1) != Tile::Plate(n);
                    let down = look.doors[n as usize] > 0.05;
                    if pass == Pass::Colour {
                        let c = if look.place == 5 { hex(0x8a8088) } else { hex(0xd8b04a) };
                        rectfill(px, py + 2, 16, 14, shade(c, if down { 74 } else { 100 }));
                        // Studs, as on the edge of a platform.
                        for j in 0..2 {
                            for i in 0..4 {
                                pset(px + 2 + i * 4, py + 6 + j * 6, shade(c, 140));
                                pset(px + 3 + i * 4, py + 7 + j * 6, shade(c, 58));
                            }
                        }
                        if !down && foot {
                            rectfill(px, py + 15, 16, 2, shade(c, 50));
                        }
                    } else {
                        let c = if down { al(accent, 230) } else { al(LEAD, 150) };
                        let (l, r) = (px + first as i32, px + 15 - last as i32);
                        if top {
                            line(l, py + 2, r, py + 2, c);
                        }
                        if foot {
                            line(l, py + 15, r, py + 15, c);
                        }
                        if first {
                            line(l, py + 2, l, py + 15, c);
                        }
                        if last {
                            line(r, py + 2, r, py + 15, c);
                        }
                    }
                }
                Tile::Door(n) => {
                    let open = look.doors[n as usize];
                    let sideways = !matches!(m.tile(x, y - 1), Tile::Wall | Tile::Solid | Tile::Door(_));
                    door(px, py, open, sideways, accent, pass, m.tile(x - 1, y) != Tile::Door(n));
                }
                Tile::ItsDoor => {
                    let open = look.its_doors.contains(&(x, y)) as i32 as f32;
                    door(px, py, open, false, hex(0x8a88a8), pass, true);
                    if pass == Pass::Pencil && open == 0.0 {
                        // Its own mark: a hand.
                        let (hx, hy) = (px + 8, py + 8);
                        rectfill(hx - 2, hy, 5, 3, al(PAPER, 200));
                        for i in 0..4 {
                            line(hx - 2 + i, hy - 3 + (i % 3 == 0) as i32, hx - 2 + i, hy, al(PAPER, if i % 2 == 0 { 220 } else { 90 }));
                        }
                    }
                }
                _ => {}
            }
        }
    }
    // Where it leads, once that is somewhere it might: rings, going out, slow.
    if pass == Pass::Pencil && look.place > 0 && !look.page.it.hunts() {
        if let Some((x, y)) = m.end() {
            for i in 0..2 {
                let k = ((t + i * 60) % 120) as f32 / 120.0;
                let r = (k * 22.0) as i32;
                ellipse(x * 16 + 8, y * 16 + 11, r, r / 2, al(accent, ((1.0 - k) * 120.0) as i32));
            }
        }
    }
}

/// A door across a tile. `sideways` slides it along a wall you see from the
/// front; otherwise it is in a wall seen from the side.
fn door(x: i32, y: i32, open: f32, sideways: bool, accent: u32, pass: Pass, first: bool) {
    let gone = (open * 14.0) as i32;
    if sideways {
        // Two leaves. The first goes left, the second right.
        let w = 16 - gone;
        let at = if first { x } else { x + gone };
        if pass == Pass::Colour {
            rectfill(x, y - 8, 16, 24, hex(0x14121c));
            rectfill(x, y + 12, 16, 4, shade(accent, 40));
            if w > 0 {
                rectfill(at, y - 6, w, 21, hex(0x6a7488));
                rectfill(at + 2, y - 4, w - 4, 10, hex(0xd8e0c8));
                rectfill(at + 2, y + 8, w - 4, 4, hex(0x565e74));
            }
        } else {
            line(x, y - 7, x + 15, y - 7, al(LEAD, 190));
            if w > 1 {
                rect(at, y - 6, w, 22, al(LEAD, 190));
                rect(at + 2, y - 4, w - 4, 11, al(LEAD, 110));
            }
            // A lamp over it: shut, or held.
            rectfill(x + 6, y - 11, 4, 2, if open > 0.5 { hex(0xa0f0a0) } else { hex(0xd85a48) });
        }
        return;
    }
    let h = 16 - gone;
    if pass == Pass::Colour {
        rectfill(x + 3, y, 10, 16, hex(0x1c1822));
        if h > 0 {
            rectfill(x + 4, y - 6, 8, h + 6, hex(0x7a7484));
            for i in 0..(h + 6) / 4 {
                line(x + 4, y - 5 + i * 4, x + 11, y - 5 + i * 4, hex(0x4a4454));
            }
        }
    } else if h > 0 {
        rect(x + 4, y - 6, 8, h + 6, al(LEAD, 210));
        rectfill(x + 7, y - 9, 2, 2, if open > 0.5 { hex(0xa0f0a0) } else { hex(0xd85a48) });
    }
}

pub fn thing(look: &DreamLook, i: usize, pass: Pass, t: u32) {
    let th = look.map.things[i];
    let (x, y) = (th.x * 16 + 8, th.y * 16 + 13);
    match th.kind {
        Kind::Lamp(n) => lamp(look.place, x, y, look.lit & (1 << n) != 0, pass),
        Kind::Sign(n) => sign(look.place, n as usize, x, y, pass, t),
        Kind::Word(w) => word(w, x, y, ACCENT[look.place], pass, t),
        Kind::Keepsake => keepsake(look.place, x, y, pass, t),
        Kind::Form => {
            // A sheet on the floor, blank, curling at one corner.
            let c = [[x - 6, y - 7], [x + 5, y - 9], [x + 7, y + 1], [x - 5, y + 2]];
            if pass == Pass::Colour {
                polyfill(&c, PAPER);
                for j in 0..3 {
                    line(x - 3, y - 6 + j * 3, x + 3, y - 7 + j * 3, hex(0xa8a0a8));
                }
                circfill(x + 3, y - 1, 2, hex(0xb08a58));
                circfill(x + 3, y - 1, 1, PAPER);
            } else {
                poly(&c, al(PAPER, 235));
            }
        }
        Kind::End => {}
    }
}

/// Each place lights itself its own way.
fn lamp(place: usize, x: i32, y: i32, lit: bool, pass: Pass) {
    let c = ACCENT[place];
    let glass = if lit { mix(c, hex(0xffffff), 0.5) } else { shade(c, 34) };
    let line_c = al(if lit { mix(LEAD, c, 0.5) } else { LEAD }, 220);
    let fill = pass == Pass::Colour;
    if fill {
        shadow(x, y, 5);
    }
    match place {
        2 | 6 => {
            // A tram lamp on a post.
            if fill {
                rectfill(x - 1, y - 24, 2, 24, hex(0x5a6078));
                rectfill(x - 3, y - 2, 6, 2, hex(0x4a5068));
                rectfill(x - 4, y - 31, 8, 7, hex(0x3a4058));
                circfill(x, y - 28, 2, glass);
            } else {
                rect(x - 4, y - 31, 8, 8, line_c);
                line(x, y - 24, x, y - 1, line_c);
                line(x - 5, y - 33, x + 4, y - 33, line_c);
            }
        }
        3 => {
            // A reading lamp with a green shade, on a small table.
            if fill {
                rectfill(x - 6, y - 8, 12, 3, wood());
                rectfill(x - 5, y - 5, 2, 5, shade(wood(), 70));
                rectfill(x + 3, y - 5, 2, 5, shade(wood(), 70));
                rectfill(x, y - 14, 1, 6, hex(0xc8a050));
                trifill(x - 6, y - 14, x + 6, y - 14, x, y - 20, if lit { hex(0x8ae89a) } else { hex(0x2c4a38) });
                rectfill(x - 5, y - 15, 11, 2, glass);
            } else {
                tri(x - 6, y - 14, x + 6, y - 14, x, y - 20, line_c);
                rect(x - 6, y - 8, 12, 4, line_c);
            }
        }
        4 => {
            // A bulkhead light on a tiled block.
            if fill {
                rectfill(x - 5, y - 12, 10, 12, hex(0xc8dcd8));
                rectfill(x - 5, y - 1, 10, 2, hex(0x7a9a9a));
                ellipsefill(x, y - 7, 4, 3, glass);
            } else {
                rect(x - 5, y - 12, 10, 13, line_c);
                ellipse(x, y - 7, 4, 3, line_c);
                line(x - 4, y - 7, x + 4, y - 7, al(LEAD, 120));
            }
        }
        5 => {
            // A brazier.
            if fill {
                polyfill(&[[x - 6, y - 11], [x + 6, y - 11], [x + 4, y - 3], [x - 4, y - 3]], hex(0x4a4048));
                line(x - 4, y - 3, x - 5, y, hex(0x3a3038));
                line(x + 3, y - 3, x + 4, y, hex(0x3a3038));
                ellipsefill(x, y - 11, 5, 2, glass);
            } else {
                poly(&[[x - 6, y - 11], [x + 6, y - 11], [x + 4, y - 3], [x - 4, y - 3]], line_c);
                line(x - 4, y - 3, x - 5, y, line_c);
                line(x + 3, y - 3, x + 4, y, line_c);
            }
        }
        _ => {
            // A lantern, stood on the ground.
            if fill {
                rectfill(x - 4, y - 2, 8, 2, hex(0x6a5a48));
                rectfill(x - 3, y - 9, 6, 7, glass);
                rectfill(x - 4, y - 11, 8, 2, hex(0x6a5a48));
            } else {
                rect(x - 4, y - 11, 8, 12, line_c);
                line(x - 3, y - 13, x, y - 15, line_c);
                line(x + 3, y - 13, x, y - 15, line_c);
            }
        }
    }
}

fn lamp_height(place: usize) -> i32 {
    match place {
        2 | 6 => 28,
        3 => 15,
        4 => 7,
        5 => 11,
        _ => 6,
    }
}

/// The light itself, after everything.
pub fn shine(look: &DreamLook, t: u32) {
    let c = ACCENT[look.place];
    for (i, th) in look.map.things.iter().enumerate() {
        let (x, y) = (th.x * 16 + 8, th.y * 16 + 13);
        match th.kind {
            Kind::Lamp(n) if look.lit & (1 << n) != 0 => {
                let r = 13 + (sin(t as f32 * 0.19 + n as f32 * 2.0) * 1.6) as i32;
                let last = look.last_lamp == Some(n);
                glow(x, y - lamp_height(look.place), r, c, if last { 0.34 } else { 0.22 });
            }
            Kind::Word(_) if look.taken & (1 << i) == 0 => {
                glow(x, y - 5, 15 + (sin(t as f32 * 0.05) * 2.0) as i32, c, 0.16);
            }
            Kind::Keepsake if look.taken & (1 << i) == 0 => glow(x, y - 4, 9, hex(0xffe0a0), 0.16),
            _ => {}
        }
    }
}

/// A word lying on the ground, as itself: written there, and not quite still.
fn word(w: Word, x: i32, y: i32, c: u32, pass: Pass, t: u32) {
    if pass == Pass::Colour {
        return;
    }
    font(FONT_MICRO, 1);
    let name = w.name();
    let wide = text_width(name);
    let mut at = x - wide / 2;
    let bright = mix(c, hex(0xffffff), 0.55);
    for (i, ch) in name.char_indices() {
        let up = (sin(t as f32 * 0.06 + i as f32 * 0.9) * 1.4) as i32;
        let s = &name[i..i + ch.len_utf8()];
        at = label_at(s, at, y - 8 + up, bright);
    }
    font(FONT_8X8, 1);
    scrawl(x - wide / 2 - 2, y, x + wide / 2 + 1, y, al(c, 170), (t / 12) as i32);
}

fn label_at(s: &str, x: i32, y: i32, c: u32) -> i32 {
    label(s, x, y, c);
    x + text_width(s)
}

/// Something small, belonging to before.
fn keepsake(place: usize, x: i32, y: i32, pass: Pass, t: u32) {
    let y = y - 2 - (sin(t as f32 * 0.05) * 1.5 + 1.5) as i32;
    if pass == Pass::Colour {
        shadow(x, y + 5, 4);
    }
    small(place, x, y, pass);
}

/// The keepsake of a dream, about 12 pixels across. Used in the flat as well.
pub fn small(place: usize, x: i32, y: i32, pass: Pass) {
    let fill = pass == Pass::Colour;
    let edge = al(PAPER, 200);
    match place {
        1 => {
            // A tin, with labels standing in it.
            if fill {
                rectfill(x - 5, y - 4, 10, 6, hex(0x8a9aa0));
                for i in 0..3 {
                    rectfill(x - 4 + i * 3, y - 8 + i % 2, 2, 5, hex(0xf4ecd8));
                }
            } else {
                rect(x - 5, y - 4, 10, 6, edge);
            }
        }
        2 => {
            if fill {
                circfill(x, y - 2, 4, hex(0xe8c860));
                rectfill(x - 3, y - 3, 7, 2, hex(0x8a6a20));
            } else {
                circ(x, y - 2, 4, edge);
            }
        }
        3 => {
            if fill {
                rectfill(x - 6, y - 6, 12, 8, hex(0xf0e4c4));
                rectfill(x - 6, y - 6, 12, 2, hex(0xb04a40));
                line(x - 4, y - 1, x + 2, y - 1, INK);
            } else {
                rect(x - 6, y - 6, 12, 8, edge);
            }
        }
        4 => {
            if fill {
                ellipsefill(x, y - 2, 5, 4, hex(0x2c7ab0));
                line(x - 3, y - 2, x + 2, y - 2, hex(0xf8fcff));
                line(x - 3, y, x + 2, y, hex(0xf8fcff));
            } else {
                ellipse(x, y - 2, 5, 4, edge);
            }
        }
        5 => {
            if fill {
                circfill(x, y - 2, 4, hex(0xc88a3c));
                rectfill(x - 1, y - 3, 2, 2, hex(0x5a3414));
            } else {
                circ(x, y - 2, 4, edge);
                circ(x, y - 2, 2, al(PAPER, 110));
            }
        }
        _ => {
            // A mitten, and the start of its string.
            if fill {
                rectfill(x - 3, y - 6, 6, 7, hex(0xc84a48));
                rectfill(x + 3, y - 4, 2, 3, hex(0xc84a48));
                rectfill(x - 3, y, 6, 2, hex(0xf0e8dc));
            } else {
                rect(x - 3, y - 6, 6, 8, edge);
                line(x, y + 2, x - 4, y + 4, edge);
            }
        }
    }
}

/// Things to read. Each is itself, not a signpost.
fn sign(place: usize, n: usize, x: i32, y: i32, pass: Pass, t: u32) {
    let fill = pass == Pass::Colour;
    let lead = al(LEAD, 200);
    // A board on a stick; a sheet on the ground.
    let board = |w: i32, h: i32, c: u32, words: u32| {
        if fill {
            shadow(x, y, 5);
            rectfill(x - 1, y - 8, 2, 8, wood());
            rectfill(x - w / 2, y - 8 - h, w, h, c);
            for i in 0..(h - 3) / 3 {
                let long = w - 5 - (hash(i, n as i32) % 4) as i32;
                line(x - w / 2 + 2, y - 5 - h + i * 3, x - w / 2 + 2 + long, y - 5 - h + i * 3, words);
            }
        } else {
            rect(x - w / 2, y - 8 - h, w, h, lead);
            line(x, y - 8, x, y, lead);
        }
    };
    match (place, n) {
        (1, 0) => board(16, 10, hex(0x5a8a78), hex(0xf0e8c8)),
        (1, 1) => {
            // Twine on a nail.
            if fill {
                rectfill(x - 5, y - 16, 10, 16, shade(wood(), 80));
            } else {
                rect(x - 5, y - 16, 10, 16, lead);
                for i in 0..4 {
                    line(x - 3 + i * 2, y - 13, x - 4 + i * 2 + (i % 2), y - 4, al(hex(0xe0c890), 230));
                }
            }
        }
        (1, 2) => {
            // Bean canes, tied at the top.
            for i in 0..5 {
                let c = if fill { hex(0xc8a868) } else { al(hex(0xe8d8a8), 170) };
                line(x - 8 + i * 4, y, x, y - 24, c);
            }
            if fill {
                rectfill(x - 2, y - 25, 4, 3, hex(0xe8dcc0));
            }
        }
        (1, _) => {
            // A flask, its cup off, still warm.
            if fill {
                shadow(x, y, 4);
                rectfill(x - 3, y - 11, 6, 11, hex(0x3a6a8a));
                rectfill(x - 3, y - 13, 6, 3, hex(0xc8ccd0));
                rectfill(x + 5, y - 4, 4, 4, hex(0xc8ccd0));
            } else {
                rect(x - 3, y - 13, 6, 13, lead);
                for i in 0..3 {
                    let k = (t as i32 / 4 + i * 9) % 27;
                    pset(x + 6 + (sin(k as f32 * 0.4) * 1.6) as i32, y - 6 - k / 2, al(PAPER, 150 - k * 5));
                }
            }
        }
        (2, 0) => {
            // The board under the clock.
            board(24, 12, hex(0x1c2030), hex(0xffb050));
        }
        (2, _) => board(18, 14, hex(0xd8d4c4), hex(0x5a5a70)),
        (3, 0) => {
            // The returns bin, full.
            if fill {
                shadow(x, y, 7);
                rectfill(x - 7, y - 13, 14, 13, hex(0x6a4a30));
                rectfill(x - 5, y - 11, 10, 3, hex(0x181018));
                for i in 0..4 {
                    let j = i * 3 - 6;
                    polyfill(&[[x + j, y - 13], [x + j + 5, y - 15 - i % 2], [x + j + 6, y - 11], [x + j + 1, y - 10]], PAPER);
                }
            } else {
                rect(x - 7, y - 13, 14, 13, lead);
            }
        }
        (3, _) => {
            // A drawer left open, and a form in it.
            if fill {
                shadow(x, y, 7);
                rectfill(x - 7, y - 18, 14, 18, hex(0x7a5a3a));
                rectfill(x - 6, y - 16, 12, 4, hex(0x5a4028));
                rectfill(x - 8, y - 9, 16, 6, hex(0x9a7448));
                rectfill(x - 5, y - 12, 10, 5, PAPER);
                rectfill(x - 3, y - 11, 4, 1, hex(0xb04040));
            } else {
                rect(x - 7, y - 18, 14, 18, lead);
                rect(x - 8, y - 9, 16, 6, lead);
            }
        }
        (4, 3) => {
            // A footprint, wet.
            let c = if fill { hex(0x3a7484) } else { al(hex(0xa8f0f4), 130) };
            ellipsefill(x - 1, y - 4, 2, 3, c);
            circfill(x + 1, y - 9, 1, c);
            pset(x - 2, y - 9, c);
            pset(x - 3, y - 8, c);
        }
        (4, _) => board(20, 13, hex(0xe8f0ee), hex(0xb84848)),
        (5, 3) => board(12, 15, hex(0xd8c8a0), hex(0x6a5048)),
        (5, _) => board(18, 11, hex(0xd8b040), hex(0x241c1c)),
        (6, 1) => {
            // A window, on its own, standing in the snow. It's open, and there
            // is a room in it: a lamp on, and the end of a bunk.
            let sway = (sin(t as f32 * 0.03) * 2.0) as i32;
            let (l, u) = (x - 13, y - 40);
            if fill {
                // Its light, on the snow.
                polyfill(&[[l + 2, y], [l + 24, y], [l + 36, y + 26], [l - 8, y + 26]], al(hex(0xffd488), 120));
                rectfill(l - 1, u - 2, 28, 42, hex(0xf4f0e4));
                rectfill(l + 2, u + 1, 22, 36, hex(0xffd488));
                rectfill(l + 2, u + 1, 22, 9, hex(0xf0b868));
                for i in 0..5 {
                    rectfill(l + 4 + i * 4, u + 1, 1, 21, hex(0xf6c678));
                }
                circfill(l + 18, u + 13, 4, hex(0xfff6d0));
                rectfill(l + 17, u + 17, 2, 6, hex(0x8a5a3c));
                rectfill(l + 4, u + 22, 20, 3, hex(0x8a5a3c));
                rectfill(l + 5, u + 14, 2, 23, hex(0x9a6844));
                rectfill(l + 5, u + 18, 9, 4, hex(0xc84a40));
                rectfill(l + 5, u + 29, 19, 5, hex(0x4a70a8));
                // The curtain has blown out, and the sash stands open.
                polyfill(&[[l + 2, u + 1], [l + 7, u + 1], [l + 1 - sway, u + 20], [l - 8 - sway * 2, u + 31], [l - 4 - sway, u + 14]], hex(0xf8f4ff));
                polyfill(&[[l + 24, u + 1], [l + 34, u - 4 + sway], [l + 34, u + 31 + sway], [l + 24, u + 37]], al(hex(0xc8dcf0), 120));
                rectfill(l - 3, y - 3, 32, 4, hex(0xffffff));
            } else {
                rect(l - 1, u - 2, 28, 42, al(PAPER, 240));
                poly(&[[l + 24, u + 1], [l + 34, u - 4 + sway], [l + 34, u + 31 + sway], [l + 24, u + 37]], al(PAPER, 220));
                line(l + 24, u + 18, l + 34, u + 14 + sway, al(PAPER, 200));
                line(l + 7, u + 1, l - 8 - sway * 2, u + 31, al(LEAD, 160));
                line(l + 2, u + 1, l - 8 - sway * 2, u + 31, al(LEAD, 160));
            }
        }
        (6, 0) => board(22, 11, hex(0x2c4a7a), hex(0xf0f4ff)),
        (6, 2) => {
            // A cab seat, tipped up.
            if fill {
                shadow(x, y, 6);
                rectfill(x - 5, y - 17, 9, 11, hex(0x3a4a78));
                rectfill(x - 6, y - 6, 12, 3, hex(0x2c3a60));
                rectfill(x - 1, y - 3, 2, 3, hex(0x6a7088));
            } else {
                rect(x - 5, y - 17, 9, 11, lead);
                rect(x - 6, y - 6, 12, 3, lead);
            }
        }
        (6, _) => {
            // Written in the snow with a stick.
            let c = if fill { hex(0x3c4a6a) } else { al(hex(0x9ab0dc), 190) };
            for i in 0..3 {
                let mut last = (x - 8, y - 8 + i * 4);
                for k in 1..6 {
                    let p = (x - 8 + k * 3, y - 8 + i * 4 + (hash(k + n as i32 * 7, i) % 4) as i32 - 1);
                    line(last.0, last.1, p.0, p.1, c);
                    last = p;
                }
            }
        }
        _ => board(14, 9, hex(0xd8d0bc), hex(0x4a4658)),
    }
}

/// The stairwell's doors. Every one is 4C.
pub fn ways(look: &DreamLook, pass: Pass, t: u32) {
    for (i, &(wx, wy)) in maps::WAYS.iter().enumerate() {
        let there = i < look.ways as usize;
        let (x, y) = (wx * 16, wy * 16 - 26);
        let c = ACCENT[i + 1];
        if pass == Pass::Colour {
            if there {
                rectfill(x - 3, y - 2, 22, 28, hex(0x4a3a34));
                rectfill(x, y, 16, 26, mix(hex(0x7a3a3c), c, 0.25));
                rectfill(x + 2, y + 3, 5, 8, mix(hex(0x5a2a30), c, 0.2));
                rectfill(x + 9, y + 3, 5, 8, mix(hex(0x5a2a30), c, 0.2));
                rectfill(x + 2, y + 15, 12, 8, mix(hex(0x5a2a30), c, 0.2));
            }
            continue;
        }
        if there {
            rect(x - 3, y - 2, 22, 28, al(LEAD, 130));
            rect(x, y, 16, 26, al(LEAD, 200));
            font(FONT_MICRO, 1);
            text("4C", x + 5, y + 6, PAPER);
            font(FONT_8X8, 1);
            rectfill(x + 12, y + 14, 2, 2, hex(0xe8c870));
            // Light under it, the colour of what is on the other side.
            let k = 0.7 + 0.3 * sin(t as f32 * 0.04 + i as f32);
            rectfill(x + 1, y + 25, 14, 1, al(c, (k * 255.0) as i32));
            glow(x + 8, y + 27, 12, c, 0.16 * k);
        } else {
            // Where a door will be: pencilled, and not pressed hard.
            let a = 34 + (cos(t as f32 * 0.02 + i as f32) * 10.0) as i32;
            scrawl_box(x, y, 16, 26, al(LEAD, a), i as i32 * 5);
        }
    }
}
