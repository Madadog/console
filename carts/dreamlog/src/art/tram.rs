//! Tram 9, from the side: on the street, going past the window, and once at
//! the kerb of a landing.

use super::*;

pub const TRAM_LONG: i32 = 176;
/// From the front to the middle of the nearest door, and between seats.
const DOOR_AT: i32 = 34;
const SEAT: i32 = 19;

pub struct Tram<'a> {
    /// Its front, and the rail.
    pub x: i32,
    pub y: i32,
    /// 1 going right, -1 left.
    pub way: i32,
    /// 0 shut, 1 open.
    pub doors: f32,
    /// Who is in which seat, from the front.
    pub seats: &'a [Option<Person>],
    pub driver: bool,
    /// Light in it, against the light outside: 0 by day, 1 at night.
    pub lit: f32,
}

/// Where a seat is, along from the front, toward the back.
pub fn seat_at(n: i32) -> i32 {
    DOOR_AT + 22 + n * SEAT
}

pub fn draw_tram(k: &Tram, t: u32) {
    let at = |along: i32, w: i32| if k.way > 0 { k.x - along - w } else { k.x + along };
    let bx = |along: i32, y: i32, w: i32, h: i32, c: u32| rectfill(at(along, w), k.y + y, w, h, c);
    let (body, cream) = (hex(0x2f5a6e), hex(0xeae0c6));
    let edge = hex(0x1c2c38);
    let inside = mix(hex(0x8fa4a8), hex(0xffe4a4), 0.35 + 0.65 * k.lit);
    let last = TRAM_LONG;
    ellipsefill(k.x - k.way * last / 2, k.y + 1, last / 2, 4, al(hex(0x04040a), 80));
    // Inside, and who is in there.
    bx(3, -46, last - 6, 36, inside);
    bx(3, -18, last - 6, 8, shade(inside, 62));
    for (n, who) in k.seats.iter().enumerate() {
        let along = seat_at(n as i32);
        bx(along + 5, -26, 3, 12, hex(0x7a3440));
        bx(along - 5, -17, 11, 3, hex(0x7a3440));
        if let Some(p) = who {
            let facing = if k.way > 0 { Facing::Right } else { Facing::Left };
            let b = Body { x: (k.x - k.way * along) as f32, y: (k.y - 15) as f32, facing, pose: Pose::Sit, step: 0.0 };
            draw_person(*p, &b, Pass::Colour, 255, t);
        }
        // The straps, all swinging together.
        let sway = (math::sin(t as f32 * 0.05) * 1.4) as i32;
        let sx = k.x - k.way * (along - 8);
        line(sx, k.y - 45, sx + sway, k.y - 40, shade(inside, 60));
    }
    if k.driver {
        let b = Body { x: (k.x - k.way * 13) as f32, y: (k.y - 11) as f32, facing: if k.way > 0 { Facing::Right } else { Facing::Left }, pose: Pose::Stand, step: 0.0 };
        draw_person(Person::Foreman, &b, Pass::Colour, 255, t);
    }
    // The body goes round the windows.
    bx(0, -52, last, 7, cream);
    bx(0, -22, last, 16, body);
    bx(0, -24, last, 2, cream);
    bx(0, -10, last, 1, hex(0xd8a848));
    for a in [0, 22, last - 4] {
        bx(a, -46, 4, 24, cream);
    }
    for n in 0..7 {
        bx(46 + n * SEAT, -46, 3, 24, cream);
    }
    // The door: two leaves, and a step that lights.
    let gap = (k.doors * 9.0) as i32;
    bx(DOOR_AT - 9, -46, 18, 40, mix(inside, hex(0xffffff), 0.2 * k.doors));
    for (a, w) in [(DOOR_AT - 9, 9 - gap), (DOOR_AT + gap, 9 - gap)] {
        if w > 0 {
            bx(a, -46, w, 40, shade(body, 130));
            if w > 4 {
                bx(a + 2, -43, w - 4, 20, inside);
            }
        }
    }
    bx(DOOR_AT - 9, -6, 18, 2, if k.doors > 0.1 { hex(0xffe08a) } else { edge });
    // Skirt and wheels.
    bx(6, -6, last - 12, 5, edge);
    for a in [26, 44, last - 48, last - 30] {
        let c = k.x - k.way * a;
        circfill(c, k.y - 2, 4, hex(0x20242c));
        circfill(c, k.y - 2, 1, hex(0x8a929c));
    }
    // Lamps, the number, and what it says on the front.
    bx(-1, -16, 3, 5, mix(hex(0xfff4c8), hex(0xffffff), k.lit));
    glow(k.x + k.way * 3, k.y - 14, 12 + (k.lit * 14.0) as i32, hex(0xffe8a8), 0.2 + 0.4 * k.lit);
    font(FONT_MICRO, 1);
    text("9", at(9, 4), k.y - 50, hex(0xa83a30));
    let name = "HILL TOP";
    text(name, at(62, text_width(name)), k.y - 50, body);
    text("HARROWMOOR TRAMWAY", at(74, text_width("HARROWMOOR TRAMWAY")), k.y - 18, shade(cream, 90));
    font(FONT_8X8, 1);
    rect(at(0, last), k.y - 52, last, 47, al(edge, 190));
    // The bow, up to the wire.
    let px = k.x - k.way * 96;
    line(px, k.y - 53, px - k.way * 7, k.y - 61, edge);
    line(px - k.way * 7, k.y - 61, px, k.y - 68, edge);
    line(px - 5, k.y - 68, px + 5, k.y - 68, edge);
}
