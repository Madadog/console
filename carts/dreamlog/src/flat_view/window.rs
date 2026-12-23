//! The window, and how much of the street there is in it. Every dream that is
//! finished gives a little back.

use super::*;

const X: i32 = 83;
const Y: i32 = 19;
const WIDE: i32 = 30;
const HIGH: i32 = 30;

pub fn draw(look: &FlatLook, t: u32) {
    let (top, low) = match look.hour {
        Hour::Evening if look.dreams >= 5 => (hex(0x4a5a9a), hex(0xf0a878)),
        Hour::Evening => (hex(0x10142c), hex(0x2c3050)),
        Hour::Dark => (hex(0x0c1024), hex(0x1c2444)),
        Hour::Day => (hex(0xa8b4c4), hex(0xd0d4d8)),
        Hour::False => (hex(0xffffff), hex(0xfff8e0)),
        Hour::Morning => (hex(0x7ab0e0), hex(0xffe0a8)),
    };
    let night = matches!(look.hour, Hour::Evening | Hour::Dark);
    clip(X, Y, WIDE, HIGH);
    gradient(X, Y, WIDE, HIGH, top, low, true);
    if look.hour != Hour::False {
        outside(look, night, t);
    }
    noclip();
    // The frame, and a bar across the middle.
    let c = hex(0xe8e0d0);
    rect(X - 1, Y - 1, WIDE + 2, HIGH + 2, c);
    rectfill(X - 2, Y + HIGH, WIDE + 4, 3, c);
    rectfill(X + WIDE / 2 - 1, Y, 2, HIGH, c);
    rectfill(X, Y + HIGH / 2, WIDE, 1, c);
    // The curtains. Shut at first, near enough; they are further back each time.
    let drawn = match look.hour {
        Hour::False | Hour::Morning => 3,
        _ => [12, 10, 9, 7, 6, 4, 3][look.dreams.min(6)],
    };
    let cloth = hex(0xb0604c);
    rectfill(X - 7, Y - 5, WIDE + 14, 2, hex(0x8a6a48));
    for s in [0, 1] {
        for i in 0..5 + drawn {
            let x = if s == 0 { X - 6 + i } else { X + WIDE + 5 - i };
            let fold = [100, 84, 72, 90][(i % 4) as usize];
            line(x, Y - 3, x, Y + HIGH + 5 + (i % 4) / 2, shade(cloth, fold));
        }
    }
}

fn outside(look: &FlatLook, night: bool, t: u32) {
    let n = look.dreams;
    let dim = |c: u32| if night { mix(c, hex(0x0c1024), 0.72) } else { c };
    let lit = |x: i32, y: i32, on: bool| {
        rectfill(x, y, 2, 3, if on && night { hex(0xffd878) } else { dim(hex(0x5a6474)) });
    };
    // Hill Top, a long way up. The last evening you can see all of it.
    let far = if n >= 6 { hex(0x7a8ab0) } else { hex(0x4a5470) };
    ellipsefill(X + 22, Y + 25, 20, 12, dim(far));
    if n >= 6 {
        line(X + 12, Y + 24, X + 21, Y + 13, dim(hex(0xe8dcc0)));
        rectfill(X + 21, Y + 12, 1, 1, hex(0xffe8a0));
    }
    if n >= 5 {
        // A crane, where the foundry was.
        line(X + 25, Y + 4, X + 25, Y + 20, dim(hex(0xe8b040)));
        line(X + 19, Y + 5, X + 29, Y + 5, dim(hex(0xe8b040)));
        line(X + 20, Y + 5, X + 20, Y + 9, dim(hex(0xc8c8c8)));
    }
    if n >= 3 {
        // The library, open late.
        rectfill(X + 1, Y + 10, 11, 14, dim(hex(0xa87a58)));
        trifill(X, Y + 10, X + 12, Y + 10, X + 6, Y + 6, dim(hex(0x7a5a48)));
        for i in 0..3 {
            rectfill(X + 2 + i * 3, Y + 13, 2, 5, if night { hex(0xffe098) } else { hex(0x6a7484) });
        }
    } else {
        rectfill(X + 1, Y + 12, 11, 12, dim(hex(0x8a7068)));
        lit(X + 4, Y + 15, false);
    }
    // Over the road.
    rectfill(X + 13, Y + 14, 9, 11, dim(hex(0x9a6a58)));
    trifill(X + 12, Y + 14, X + 22, Y + 14, X + 17, Y + 9, dim(hex(0x5a4a50)));
    rectfill(X + 23, Y + 16, 8, 9, dim(hex(0x7a7a80)));
    // Your light's the only one on. No. There's one.
    lit(X + 15, Y + 17, true);
    lit(X + 19, Y + 17, n >= 2);
    lit(X + 25, Y + 19, n >= 4);
    // The hedge, before and after somebody cut it.
    let hedge = dim(hex(0x3e6a44));
    if n == 0 {
        for i in 0..8 {
            circfill(X + i * 4, Y + 25 - (hash(i, 6) % 3) as i32, 3, hedge);
        }
    } else {
        rectfill(X, Y + 23, WIDE, 3, hedge);
    }
    rectfill(X, Y + 26, WIDE, 4, dim(hex(0x4a4e5c)));
    if n >= 2 && n < 6 || n >= 6 && !night {
        // The tram, with its lights on.
        let x = X + 60 - (t as i32 / 3) % 220;
        rectfill(x, Y + 20, 20, 7, dim(hex(0x3a6a80)));
        for i in 0..5 {
            rectfill(x + 1 + i * 4, Y + 21, 3, 3, if night { hex(0xffe8a0) } else { hex(0xc8dce0) });
        }
    }
    if n == 2 {
        for i in 0..14 {
            let x = X + (hash(i, 1) % 30) as i32;
            let y = Y + ((hash(i, 2) % 30) as i32 + t as i32 / 2) % 30;
            line(x, y, x, y + 2, al(hex(0xc0d0e8), 120));
        }
    }
    if n >= 4 {
        // Steam off the baths.
        for i in 0..5 {
            let k = (t as i32 / 6 + i * 5) % 25;
            circfill(X + 28 - k / 8, Y + 14 - k / 2, 1 + k / 10, al(hex(0xe8ecf0), 90 - k * 3));
        }
    }
}
