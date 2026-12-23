//! The door: from inside, and what it has on the other side.

use super::*;

/// The door in the wall, and everything holding it shut.
pub fn from_inside(look: &FlatLook, pass: Pass, t: u32) {
    let fill = pass == Pass::Colour;
    let (x, y, w, h) = (249, 17, 24, 43);
    let green = hex(0x4e6e5e);
    let pencil = al(LEAD, 160);
    let open = ease(look.door_open);
    if !fill {
        rect(x - 2, y - 2, w + 4, h + 2, pencil);
    }
    if open > 0.02 {
        if fill {
            // The landing, and its light on a timer.
            rectfill(x, y, w, h, hex(0xb8b090));
            rectfill(x, y + 26, w, h - 26, hex(0x6a6e6c));
            rectfill(x + 9, y + 8, 9, 20, hex(0x7a3a3c));
            if look.tram {
                rectfill(x, y + 6, w, 28, hex(0xeae0c6));
                rectfill(x, y + 10, w, 12, hex(0xfff0b8));
                rectfill(x, y + 24, w, 10, hex(0x2f5a6e));
                rectfill(x + 11, y + 10, 2, 12, hex(0xeae0c6));
            }
        }
        // The door itself, swung in toward the wall.
        let wide = (w as f32 * (1.0 - open * 0.7)) as i32;
        let leaf = [[x, y], [x + wide, y + (open * 4.0) as i32], [x + wide, y + h + (open * 7.0) as i32], [x, y + h]];
        if fill { polyfill(&leaf, shade(green, 84)) } else { poly(&leaf, pencil) }
        return;
    }
    if fill {
        rectfill(x - 2, y - 2, w + 4, h + 2, hex(0xd8d0bc));
        rectfill(x, y, w, h, green);
        for (px, py, ph) in [(x + 3, y + 4, 14), (x + 13, y + 4, 14), (x + 3, y + 23, 16), (x + 13, y + 23, 16)] {
            rectfill(px, py, 8, ph, shade(green, 82));
        }
        // The spyhole. It has been looked through, after the third time.
        circfill(x + 12, y + 11, 2, hex(0xd8b060));
        pset(x + 12, y + 11, if look.door_steps >= 3 { hex(0xfff0b0) } else { hex(0x1c1820) });
        rectfill(x + 19, y + 21, 4, 2, hex(0xd8b060));
        // Light under it, when the landing's is on.
        if look.knock || t % 900 < 200 {
            line(x + 1, y + h - 1, x + w - 2, y + h - 1, hex(0xffe8a0));
        }
    } else {
        rect(x, y, w, h, pencil);
    }
    // Locks. There are more than there need to be.
    let brass = if fill { hex(0xd8b060) } else { pencil };
    if look.door_steps < 4 && look.hour != Hour::False {
        for i in 0..2 {
            rect(x + 19, y + 14 - i * 6, 4, 3, brass);
        }
    }
    if look.hour != Hour::False {
        let c = if fill { hex(0xe8dcb0) } else { al(PAPER, 160) };
        if look.door_steps < 2 {
            // The chain, across.
            for i in 0..6 {
                let (cx, cy) = (x + 14 + i * 2, y + 26 + [0, 1, 2, 2, 1, 0][i as usize]);
                rectfill(cx, cy, 1 + i % 2, 1, c);
            }
        } else {
            // Off, and hanging.
            let s = (sin(t as f32 * 0.04) * 1.2) as i32;
            for i in 0..5 {
                pset(x + w + (s * i) / 5, y + 27 + i * 2, c);
            }
        }
    }
    if look.door_steps < 1 && look.hour != Hour::False {
        room::chair_at_door(fill);
    }
}

/// A door opening: everything beyond it is seen between its edges.
fn opening(k: f32) -> bool {
    let k = ease(k);
    if k <= 0.0 {
        return false;
    }
    let wide = (W as f32 * k) as i32;
    clip((W - wide) / 2, 0, wide, H);
    true
}

fn closing(k: f32) {
    noclip();
    if k < 1.0 {
        let wide = (W as f32 * ease(k)) as i32;
        for x in [(W - wide) / 2, (W + wide) / 2 - 1] {
            rectfill(x - 3, 0, 6, H, hex(0x4e6e5e));
            line(x, 0, x, H, al(LEAD, 200));
        }
    }
}

const WALL: u32 = hex(0xc4bca0);
const GLOSS: u32 = hex(0x6f9484);
const STONE: u32 = hex(0x8e8a88);

/// The landing: wall, floor, and the door over the way.
fn landing(t: u32) {
    rectfill(0, 0, W, 76, WALL);
    rectfill(0, 56, W, 40, GLOSS);
    line(0, 55, W, 55, hex(0x2c3a36));
    // Terrazzo, going away.
    rectfill(0, 96, W, H - 96, STONE);
    for i in 0..340 {
        let (x, y) = ((hash(i, 1) % 320) as i32, 97 + (hash(i, 2) % 82) as i32);
        pset(x, y, shade(STONE, 70 + (hash(i, 3) % 70) as i32));
    }
    rectfill(0, 93, W, 4, hex(0x4a5a54));
    // The light, on its timer.
    let buzz = if t % 200 < 6 { 0.12 } else { 0.24 };
    rectfill(148, 0, 24, 6, hex(0xfff4d0));
    glow_oval(160.0, 6.0, 210.0, 90.0, hex(0xffe8b0), buzz);
}

fn front_door(x: i32, y: i32, name: &str, lit: bool) {
    rectfill(x - 4, y - 4, 52, 84, hex(0xe0d8c4));
    rectfill(x, y, 44, 80, hex(0x7a3a3c));
    for (px, py, ph) in [(5, 6, 26), (24, 6, 26), (5, 44, 30), (24, 44, 30)] {
        rectfill(x + px, y + py, 15, ph, hex(0x642c30));
        rect(x + px, y + py, 15, ph, hex(0x8e4a4a));
    }
    circfill(x + 22, y + 20, 2, hex(0xd8b060));
    text(name, x + 14, y + 33, hex(0xe8d8a0));
    circfill(x + 39, y + 41, 2, hex(0xd8b060));
    if lit {
        rectfill(x + 1, y + 78, 42, 2, hex(0xffe8a0));
        glow_oval(x as f32 + 22.0, y as f32 + 82.0, 34.0, 10.0, hex(0xffe0a0), 0.4);
    }
    scrawl_box(x - 4, y - 4, 52, 84, al(hex(0x3a3438), 160), x);
}

/// What the door shows when a step of it has been done (3 the spyhole, 4 the
/// latch, 5 the landing, 6 the stairs, 7 the step): a whole screen.
/// `k` 0 to 1 brings it in.
pub fn draw_beyond(step: usize, k: f32, t: u32) {
    if step < 3 || !opening(k) {
        return;
    }
    match step {
        3 => spyhole(t),
        4 => {
            // The latch: a hand's width of somewhere else.
            rectfill(0, 0, W, H, hex(0x3c564a));
            for i in 0..5 {
                rectfill(14, 8 + i * 36, 96, 30, hex(0x34493f));
                rectfill(206, 8 + i * 36, 100, 30, hex(0x34493f));
            }
            clip(124, 0, 66, H);
            landing(t);
            front_door(150, 16, "4B", true);
            noclip();
            rectfill(118, 0, 6, H, hex(0xd8d0bc));
            gradient(190, 0, 12, H, hex(0x6a8a7a), hex(0x3c564a), false);
            for (x, y) in [(118, 0), (190, 0)] {
                scrawl(x, y, x, H, al(LEAD, 200), x);
            }
            // Your hand, on the edge of it.
            let s = (sin(t as f32 * 0.3) * 0.8) as i32;
            for i in 0..4 {
                rrectfill(182 + s, 84 + i * 7, 15, 6, 2, hex(0xf0c8a0));
                rrect(182 + s, 84 + i * 7, 15, 6, 2, hex(0x9a7050));
            }
            let arm = [[196 + s, 84], [214 + s, 80], [W + 4, 98], [W + 4, 156], [212 + s, 116], [196 + s, 112]];
            polyfill(&arm, JUMPER);
            poly(&arm, shade(JUMPER, 60));
            line(200 + s, 84, 200 + s, 112, shade(JUMPER, 74));
            onions(t);
        }
        5 => {
            landing(t);
            front_door(60, 16, "4B", true);
            front_door(212, 16, "4A", false);
            // The dish, washed, on the mat.
            polyfill(&[[52, 104], [112, 104], [120, 116], [44, 116]], hex(0x7a5a3a));
            ellipsefill(82, 109, 17, 6, hex(0xf6f2ea));
            ellipse(82, 109, 17, 6, hex(0x8a8480));
            rooster(82, 107);
            back(166, 142, false);
        }
        6 => stairs(t),
        _ => street_step(t),
    }
    closing(k);
}

/// Somebody has been frying onions since about 1970.
fn onions(t: u32) {
    for i in 0..5 {
        let k = (t as i32 + i * 40) % 200;
        let mut last = (128, 60 + i * 9);
        for n in 1..12 {
            let x = 128 + n * 5 * k.min(100) / 100;
            let y = 60 + i * 9 + (sin(n as f32 * 0.8 + t as f32 * 0.04 + i as f32) * 3.0) as i32;
            line(last.0, last.1, x, y, al(hex(0xfff4d8), 60 - k / 4));
            last = (x, y);
        }
    }
}

fn rooster(x: i32, y: i32) {
    ellipsefill(x, y, 4, 2, hex(0xb8482c));
    circfill(x + 4, y - 2, 1, hex(0xe8b030));
    pset(x + 5, y - 4, hex(0xd83020));
    pset(x + 6, y - 2, hex(0xe8b030));
    line(x - 4, y, x - 7, y - 3, hex(0x2c6a4a));
    line(x - 4, y - 1, x - 6, y - 4, hex(0x3a4a8a));
}

/// Ellis from behind, feet at `x`, `y`.
fn back(x: i32, y: i32, sitting: bool) {
    let (pic, edge) = from_behind(sitting);
    let y = if sitting { y - 82 } else { y - 99 };
    ellipsefill(x, y + if sitting { 82 } else { 98 }, 18, 4, al(hex(0x04040a), 80));
    pic.draw(x - 40, y);
    edge.draw_tint((x - 40) as f32, y as f32, al(!0, 150));
}

fn spyhole(t: u32) {
    rectfill(0, 0, W, H, hex(0x0a0a0c));
    let (cx, cy, r) = (160, 66, 62);
    circfill(cx, cy, r, WALL);
    // Everything bends round the middle.
    for y in 0..r {
        let w = ((r * r - y * y) as f32).sqrt() as i32;
        let c = if y > 26 { STONE } else if y > 2 { GLOSS } else { WALL };
        line(cx - w, cy + y, cx + w, cy + y, shade(c, 100 - y / 2));
    }
    for i in -3i32..=3 {
        // The far wall's corners, bowed.
        if i != 0 {
            let mut last = None;
            for n in 0..=16 {
                let v = n as f32 / 8.0 - 1.0;
                let x = cx + (i as f32 * 21.0 * (1.0 - v * v * 0.35)) as i32;
                let p = (x, cy + (v * 58.0) as i32);
                if let Some((lx, ly)) = last {
                    if i.abs() != 2 {
                        line(lx, ly, p.0, p.1, al(hex(0x3a3a38), 70));
                    }
                }
                last = Some(p);
            }
        }
    }
    // The door over the way, small, and fat in the middle.
    polyfill(&[[146, 40], [174, 40], [179, 66], [175, 95], [145, 95], [141, 66]], hex(0x7a3a3c));
    poly(&[[146, 40], [174, 40], [179, 66], [175, 95], [145, 95], [141, 66]], hex(0x3a1c20));
    circfill(160, 54, 1, hex(0xd8b060));
    rectfill(146, 94, 29, 2, hex(0xffe8a0));
    circfill(172, 70, 1, hex(0xd8b060));
    glow_oval(160.0, 18.0, 60.0, 34.0, hex(0xfff0c8), if t % 200 < 6 { 0.3 } else { 0.7 });
    // Glass, and the dark round it.
    for i in 0..9 {
        circ(cx, cy, r - i, al(hex(0x0a0a0c), 230 - i * 25));
    }
    for i in 0..3 {
        circ(cx, cy, r + 2 + i * 3, hex(0x8a6a34 - i as u32 * 0x181408));
    }
    line(128, 28, 118, 44, al(hex(0xffffff), 120));
    line(130, 28, 119, 47, al(hex(0xffffff), 60));
}

/// From the top, looking down: only the treads show, and they get darker.
fn stairs(_t: u32) {
    rectfill(0, 0, W, H, WALL);
    // The walls either side go down with it.
    polyfill(&[[0, 60], [122, 34], [122, 48], [0, 120]], GLOSS);
    polyfill(&[[W, 60], [198, 34], [198, 48], [W, 120]], shade(GLOSS, 88));
    line(0, 60, 122, 34, hex(0x2c3a36));
    line(W, 60, 198, 34, hex(0x2c3a36));
    // The half landing, a flight below, and its window.
    rectfill(122, 14, 76, 40, shade(WALL, 66));
    rectfill(122, 34, 76, 20, shade(GLOSS, 58));
    rectfill(146, 16, 28, 14, hex(0x9ab4cc));
    rect(146, 16, 28, 14, hex(0xd8d0bc));
    line(160, 16, 160, 30, hex(0xd8d0bc));
    rectfill(122, 48, 76, 8, shade(STONE, 46));
    glow_oval(160.0, 26.0, 60.0, 30.0, hex(0xc8dcf0), 0.3);
    let steps = 11;
    let mut y = 54.0;
    for i in 0..steps {
        let k = i as f32 / (steps - 1) as f32;
        let deep = 4.0 + k * 9.0;
        let (h0, h1) = (38.0 + (y - 54.0) * 1.02, 38.0 + (y + deep - 54.0) * 1.02);
        let c = shade(STONE, 48 + (k * 62.0) as i32);
        let at = |h: f32, y: f32| [[160 - h as i32, y as i32], [160 + h as i32, y as i32]];
        let (a, b) = (at(h0, y), at(h1, y + deep));
        polyfill(&[a[0], a[1], b[1], b[0]], c);
        // The edge you'd step off is the far one, worn pale in the middle.
        line(a[0][0], y as i32, a[1][0], y as i32, shade(c, 60));
        line(a[0][0] + 6, y as i32 + 1, a[1][0] - 6, y as i32 + 1, shade(c, 132));
        y += deep;
    }
    rectfill(0, y as i32, W, H - y as i32, shade(STONE, 112));
    line(0, y as i32, W, y as i32, shade(STONE, 70));
    // The rail goes down too.
    for i in 0..8 {
        let k = i as f32 / 7.0;
        let (x, y) = (40.0 + k * 78.0, 132.0 - k * 80.0);
        line(x as i32, y as i32, x as i32, (y - 44.0 + k * 24.0) as i32, hex(0x3a4a5a));
    }
    for i in 0..4 {
        line(34, 92 + i, 120, 28 + i / 2, if i == 3 { hex(0x5a3a28) } else { hex(0x9a6844) });
    }
    // A bike, chained to nothing. Somebody's post.
    let (wx, wy) = (244, 118);
    for x in [wx, wx + 40] {
        circ(x, wy, 16, hex(0x20242c));
        circ(x, wy, 15, hex(0x3a424c));
        for (dx, dy) in [(11, 11), (11, -11), (15, 0), (0, 15)] {
            line(x - dx, wy - dy, x + dx, wy + dy, al(hex(0x5a626c), 110));
        }
    }
    let red = hex(0xc84a3c);
    for (a, b, c, d) in [(0, 0, 13, -23), (13, -23, 33, -23), (33, -23, 19, 0), (19, 0, 0, 0), (13, -23, 19, 0), (40, 0, 32, -30)] {
        line(wx + a, wy + b, wx + c, wy + d, red);
        line(wx + a, wy + b + 1, wx + c, wy + d + 1, red);
    }
    rectfill(wx + 9, wy - 28, 9, 2, hex(0x20242c));
    line(wx + 26, wy - 31, wx + 37, wy - 32, hex(0x20242c));
    for i in 0..3 {
        let x = 62 + i * 11;
        polyfill(&[[x, 128 + i], [x + 14, 126 + i], [x + 17, 132 + i], [x + 3, 134 + i]], [PAPER, hex(0xd8c8a0), hex(0xf4f0e8)][i as usize]);
        line(x + 5, 130 + i, x + 11, 129 + i, al(INK, 120));
    }
    back(166, 137, true);
}

/// The street, the actual one, from the step.
fn street_step(t: u32) {
    gradient(0, 0, W, 90, hex(0x9ab4cc), hex(0xe8e4d4), true);
    // Over the road.
    for i in 0..6 {
        let x = i * 60 - 14;
        let c = [hex(0xa86a58), hex(0x9a7a68), hex(0xb07a60)][i as usize % 3];
        rectfill(x, 34, 58, 62, c);
        polyfill(&[[x - 3, 34], [x + 61, 34], [x + 50, 16], [x + 8, 16]], hex(0x5c5460));
        for (wx, wy) in [(8, 42), (36, 42), (8, 68)] {
            rectfill(x + wx, wy, 14, 16, hex(0xe8e0d0));
            rectfill(x + wx + 2, wy + 2, 10, 12, hex(0x6a8094));
        }
        rectfill(x + 36, 66, 14, 30, [hex(0x3a5a7a), hex(0x7a3a3c), hex(0x3e6450)][i as usize % 3]);
    }
    rectfill(0, 96, W, 8, hex(0xb0a89c));
    rectfill(0, 104, W, 22, hex(0x5a5c66));
    line(0, 113, W, 113, hex(0x9aa0a8));
    line(0, 120, W, 120, hex(0x9aa0a8));
    rectfill(0, 126, W, 54, hex(0xb8b0a4));
    for i in 0..8 {
        line(i * 46 + 10, 126, i * 52 - 10, H, hex(0x9a9288));
    }
    // The door frame, either side of you. It's dark in there.
    for x in [0, W - 40] {
        rectfill(x, 0, 40, H, hex(0x2c3430));
    }
    rectfill(0, 0, W, 10, hex(0x2c3430));
    scrawl(40, 10, 40, H, al(LEAD, 200), 3);
    scrawl(W - 40, 10, W - 40, H, al(LEAD, 200), 9);
    // A dog, which has seen worse.
    let (x, y) = (208, 134);
    let fur = hex(0x8a6444);
    ellipsefill(x, y + 1, 18, 3, al(hex(0x04040a), 70));
    ellipsefill(x, y - 13, 14, 8, fur);
    for lx in [-10, -5, 5, 10] {
        rectfill(x + lx, y - 8, 4, 9, shade(fur, if lx % 2 == 0 { 84 } else { 100 }));
    }
    ellipsefill(x - 15, y - 22, 8, 7, fur);
    ellipsefill(x - 21, y - 19, 5, 4, shade(fur, 128));
    circfill(x - 25, y - 20, 1, hex(0x1c1418));
    pset(x - 17, y - 24, hex(0x1c1418));
    pset(x - 17, y - 23, hex(0x1c1418));
    trifill(x - 14, y - 28, x - 8, y - 27, x - 9, y - 18, shade(fur, 68));
    let wag = if t % 160 < 50 { (sin(t as f32 * 0.5) * 3.0) as i32 } else { 0 };
    line(x + 13, y - 16, x + 20, y - 22 + wag, fur);
    line(x + 13, y - 15, x + 20, y - 21 + wag, fur);
    line(x - 10, y - 17, x - 6, y - 14, hex(0xc83c30));
    back(118, 160, false);
}

/// Jo and Callum on the landing, seen past the door. `k` as above.
pub fn draw_callers(k: f32, t: u32) {
    if !opening(k) {
        return;
    }
    full_size();
    landing(t);
    front_door(236, 16, "4B", false);
    let jo = visitor(Person::Jo);
    let callum = visitor(Person::Callum);
    let b = (sin(t as f32 * 0.03) + 0.5) as i32;
    jo.0.draw(66, 4 + b);
    jo.1.draw(66, 4 + b);
    callum.0.draw(166, 40 - b / 2);
    callum.1.draw(166, 40 - b / 2);
    // The door, held about this far.
    rectfill(0, 0, 30, H, hex(0x3c564a));
    rectfill(30, 0, 5, H, hex(0x5e8272));
    scrawl(35, 0, 35, H, al(LEAD, 200), 4);
    closing(k);
}

/// Tram 9 at the kerb of the landing: six seats, lit.
pub fn draw_false_tram(k: f32, t: u32) {
    if !opening(k) {
        return;
    }
    landing(t);
    front_door(8, 16, "4B", false);
    // It is far too long for the stairs.
    let seats = [Some(Person::Ida), Some(Person::Kofi), Some(Person::Jo), Some(Person::Callum), Some(Person::Priya), None];
    glow_oval(160.0, 100.0, 220.0, 70.0, hex(0xffe8a8), 0.5);
    let x = 248 + ((1.0 - ease(k)) * 60.0) as i32;
    line(0, 124, W, 124, hex(0x5a5c66));
    line(0, 126, W, 126, hex(0xb0b4bc));
    draw_tram(&Tram { x, y: 124, way: 1, doors: 1.0, seats: &seats, driver: false, lit: 1.0 }, t);
    glow_oval(x as f32 - 34.0, 100.0, 26.0, 40.0, hex(0xfff0c0), 0.16);
    closing(k);
}
