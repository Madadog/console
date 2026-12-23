//! THE CURVE: told, not remembered. Paper and ink, and only what somebody
//! wrote down.
//!
//! The ground is `maps::dream(7)`; where each paragraph happens is
//! `maps::CURVE_BEATS`.

use crate::art::*;
use crate::log_view::icon;
use crate::maps::{Beat, CURVE_BEATS};
use crate::script::{Who, CURVE, CURVE_CRASH};
use crate::words::Word;
use crate::world::{Ground, Map, Tile};
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

pub struct CurveLook<'a> {
    pub map: &'a Map,
    pub ellis: Body,
    /// The ones of `script::CURVE` that have been told: paragraphs print
    /// themselves on the page where they happened.
    pub told: usize,
    /// How much of the last of them has printed, 0-1.
    pub printing: f32,
    /// Carrying or leading somebody: 0 nobody, 1 Callum, 2 Jo, 3 Kofi.
    pub with: u8,
    /// Kofi has been moved. Callum and Jo are out once their paragraphs are told.
    pub kofi_moved: bool,
    /// Sitting with Ida: how long, in frames.
    pub stay: u32,
    /// The crew's lamps, coming, 0-1.
    pub crew: f32,
    /// The page going white at the end, 0-1.
    pub white: f32,
    /// How breath is, 0-1, while X is held; negative when it isn't.
    pub hold: f32,
}

/// Whiter than the log. It isn't yours.
const SHEET: u32 = hex(0xfaf8f1);
const PEN: u32 = hex(0x2c4a8c);
/// The car, lying on its side, cut open.
const CAR: (i32, i32, i32, i32) = (66, 374, 412, 98);

/// What the drawing has to remember from one frame to the next.
struct Kept {
    /// Where the driver walked. Somebody measured it, in the morning.
    steps: Vec<(i32, i32)>,
    /// The last of the two who have been brought out.
    out: u8,
    /// How near everything else is to being gone.
    veil: f32,
    /// How far Ellis has shuffled over, to be beside somebody and not on them.
    over: (f32, f32),
}
static mut KEPT: Kept = Kept { steps: Vec::new(), out: 0, veil: 0.0, over: (0.0, 0.0) };

/// The line of paragraph 96 and the silence. `k` 0-1 through it.
pub fn draw_crash(k: f32, _t: u32) {
    cls(SHEET);
    font(FONT_8X8, 1);
    printed(CURVE_CRASH, 52, 62, 27, ((k - 0.03) / 0.2).clamp(0.0, 1.0), INK, 13);
    // Twenty-six metres, to scale.
    let long = (ease(((k - 0.26) / 0.2).clamp(0.0, 1.0)) * 216.0) as i32;
    if long > 0 {
        line(52, 116, 52 + long, 116, INK);
        line(52, 112, 52, 120, INK);
    }
    if long >= 216 {
        line(268, 112, 268, 120, INK);
    }
}

/// A paragraph, as far as it has printed.
fn printed(s: &str, x: i32, y: i32, cols: usize, k: f32, c: u32, gap: i32) {
    let mut left = (k * s.len() as f32 + 0.5) as usize;
    for (i, r) in wrap(s, cols).iter().enumerate() {
        text(&r[..left.min(r.len())], x, y + i as i32 * gap, c);
        left = left.saturating_sub(r.len() + 1);
    }
}

fn spot(b: Beat) -> (i32, i32) {
    let s = CURVE_BEATS.iter().find(|s| s.0 == b).unwrap();
    (s.1 * 16 + 8, s.2 * 16 + 12)
}

pub fn draw(look: &CurveLook, cam: (i32, i32), t: u32) {
    // SAFETY: a cart is one thread, and this is the only thing that uses it.
    #[allow(static_mut_refs)]
    let kept = unsafe { &mut *core::ptr::addr_of_mut!(KEPT) };
    remember(kept, look);
    // Inside the car, a little higher: what is written about it is over it.
    let (ex, ey) = (look.ellis.x, look.ellis.y);
    let up = ((ey - 350.0) / 40.0).clamp(0.0, 1.0) * ((490.0 - ex) / 60.0).clamp(0.45, 1.0) * 22.0;
    // Out on the snow, a little to the right: there is page past the end of
    // the ground, and something written on it.
    let along = ease(((ex - 484.0) / 64.0).clamp(0.0, 1.0)) * 48.0;
    let cam = (cam.0 + along as i32, cam.1 - up as i32);
    camera(0, 0);
    cls(SHEET);
    camera(cam.0, cam.1);
    let seen = |x: i32, y: i32, w: i32, h: i32| x < cam.0 + W && x + w > cam.0 && y < cam.1 + H && y + h > cam.1;
    let lit = match look.told {
        0 => 0.0,
        1 => look.printing,
        _ => 1.0,
    };
    the_hill(look, kept, cam);
    if seen(CAR.0, CAR.1 - 20, CAR.2 + 60, CAR.3 + 60) {
        the_car(look, lit);
    }
    // Gone well before the next is written, and they don't come back if you let
    // go for a bit: two at once can't be read.
    let old = if look.told > 7 { 0.0 } else { 1.0 - look.stay as f32 / 200.0 };
    if old > 0.0 {
        paragraphs(look, 0, old, cam);
    }
    everybody(look, kept, t);
    // The longer you stay, the less there is of anything else.
    if kept.veil > 0.0 {
        rectfill(cam.0, cam.1, W, H, al(SHEET, (kept.veil * 236.0) as i32));
    }
    let mut ellis = Body { x: ex + kept.over.0, y: ey + kept.over.1, ..look.ellis };
    if look.stay > 0 || look.with == 3 {
        let (x, _) = spot(if look.stay > 0 { Beat::Ida } else { Beat::Kofi });
        ellis.facing = if ellis.x < x as f32 { Facing::Right } else { Facing::Left };
        if look.with == 3 {
            ellis.pose = Pose::Reach;
        }
    }
    ida(look, &ellis, kept, t);
    paragraphs(look, 7, 1.0, cam);
    draw_ink(Person::Ellis, &ellis, SHEET, 255);
    match look.with {
        // By the hand, and by the other hand.
        1 | 2 => {
            let side = if look.ellis.facing == Facing::Left { 11.0 } else { -11.0 };
            let who = if look.with == 1 { Person::Callum } else { Person::Jo };
            let b = Body { x: ex + side, y: ey + 1.0, ..look.ellis };
            draw_ink(who, &b, SHEET, 255);
            if who == Person::Callum {
                sledge(b.x as i32 + side as i32, b.y as i32);
            }
        }
        _ => {}
    }
    lamps(look, t);
    // It was snowing. Everybody agrees about that.
    for i in 0..34 {
        let (a, b) = (hash(i, 140) as i32 & 0xffff, hash(i, 141) as i32 & 0xffff);
        let fall = (t as i32 / (3 + i % 3)) + b;
        let x = cam.0 + (a + (sin(t as f32 * 0.02 + i as f32) * 5.0) as i32 - cam.0).rem_euclid(W);
        let y = cam.1 + (fall - cam.1).rem_euclid(H);
        rectfill(x, y, 1 + i % 2, 1 + i % 2, al(hex(0x8a90a8), 120));
    }
    camera(0, 0);
    if look.white > 0.0 {
        rectfill(0, 0, W, H, al(hex(0xffffff), (look.white * 255.0) as i32));
    }
}

fn remember(kept: &mut Kept, look: &CurveLook) {
    if look.told == 0 {
        kept.steps.clear();
        kept.out = 0;
    }
    kept.out = kept.out.max(look.with.min(2) * 2);
    // Handed out of the window, once nobody is holding on.
    if look.with == 0 && kept.out % 2 == 0 && kept.out > 0 {
        kept.out += 1;
    }
    if look.told > 1 {
        kept.out = 5;
    }
    let want = if look.stay == 0 {
        0.0
    } else if look.white > 0.0 {
        1.0
    } else {
        (look.stay as f32 / 260.0).min(1.0) * if look.hold > 0.0 { 1.0 } else { 0.55 } };
    kept.veil += (want - kept.veil) * 0.03;
    let mut over = (0.0, 0.0);
    if look.stay > 0 || look.with == 3 {
        let (x, y) = spot(if look.stay > 0 { Beat::Ida } else { Beat::Kofi });
        let side = if look.ellis.x < x as f32 && look.stay > 0 { -19.0 } else { 19.0 };
        over = (x as f32 + side - look.ellis.x, y as f32 + 1.0 - look.ellis.y);
    }
    kept.over.0 += (over.0 - kept.over.0) * 0.12;
    kept.over.1 += (over.1 - kept.over.1) * 0.12;
    let at = (look.ellis.x as i32, look.ellis.y as i32);
    let last = kept.steps.last().copied().unwrap_or((0, 0));
    // Only on the snow. There were none found inside.
    if at.0 > 484 && (at.0 - last.0).abs() + (at.1 - last.1).abs() > 8 && kept.steps.len() < 900 {
        kept.steps.push(at);
    }
}

/// The ground outside, which gets emptier the further up it you go.
fn the_hill(look: &CurveLook, kept: &Kept, cam: (i32, i32)) {
    let m = look.map;
    let faint = |y: i32| ((y - 40) * 230 / 330).clamp(0, 200);
    for ring in 0..9 {
        let mut last = None;
        for i in 0..=26 {
            let a = i as f32 / 26.0;
            let x = 320 + (a * 384.0) as i32;
            let bend = sin(a * 3.1 + ring as f32 * 0.7) * 26.0 - cos(a * 7.0 + ring as f32) * 7.0;
            let p = (x, 60 + ring * 32 + bend as i32);
            if let Some((lx, ly)) = last {
                // Not across the way up, which was walked on, nor through what is
                // written at the foot of it.
                if !(x > 520 && x < 600) && p.1 < 248 && p.1 > cam.1 - 10 && p.1 < cam.1 + H + 10 {
                    line(lx, ly, p.0, p.1, al(PEN, faint(p.1) / 3));
                }
            }
            last = Some(p);
        }
    }
    for y in cam.1.div_euclid(16)..=(cam.1 + H) / 16 {
        for x in cam.0.div_euclid(16)..=(cam.0 + W) / 16 {
            if x < 30 {
                continue;
            }
            let out = |x: i32, y: i32| matches!(m.tile(x, y), Tile::Wall | Tile::Void);
            if out(x, y) {
                continue;
            }
            let (px, py) = (x * 16, y * 16);
            let c = al(INK, faint(py));
            if out(x - 1, y) && x > 30 {
                scrawl(px, py, px, py + 16, c, x * 7 + y);
            }
            if out(x + 1, y) {
                scrawl(px + 15, py, px + 15, py + 16, c, x * 7 + y + 1);
            }
            if out(x, y - 1) {
                scrawl(px, py, px + 16, py, c, x * 7 + y + 2);
            }
            if out(x, y + 1) {
                scrawl(px, py + 15, px + 16, py + 15, c, x * 7 + y + 3);
            }
            // Where nobody was looking, pencil. It's the only place it takes.
            if let Ground::Made(k) = m.ground(x, y) {
                icon::draw(Word::Matter(k), px, py + 1, al(LEAD_ON_PAPER, 130), 0, false);
            }
        }
    }
    // The rails, which went on round. The car didn't.
    for o in [0, 7] {
        let mut last = (704, 498 + o);
        for i in 1..=30 {
            let k = i as f32 / 30.0;
            let p = (704 - (k * 480.0) as i32, 498 + o + (k * k * k * k * 90.0) as i32);
            line(last.0, last.1, p.0, p.1, al(INK, 170));
            last = p;
        }
    }
    for i in 0..5 {
        let y = 484 - i * 3;
        line(620 - i * 13, y + 11, 486, y - 8, al(INK, 60));
    }
    // North, and how big.
    let (x, y) = (660, 212);
    circ(x, y, 9, al(INK, 110));
    trifill(x - 4, y + 5, x + 4, y + 5, x, y - 13, al(INK, 130));
    for i in 0..4 {
        rect(630 + i * 14, 236, 14, 4, al(INK, 110));
        if i % 2 == 0 {
            rectfill(630 + i * 14, 236, 14, 4, al(INK, 110));
        }
    }
    // One line of footprints out, and one back.
    for (i, p) in kept.steps.iter().enumerate() {
        let side = if i % 2 == 0 { -2 } else { 2 };
        rectfill(p.0 + side, p.1 - 1, 2, 3, al(INK, 130));
    }
}

/// Tram 9 on its side, from above, with the top side taken off.
fn the_car(look: &CurveLook, lit: f32) {
    let (x, y, w, h) = CAR;
    // The underframe, and wheels, with nothing under them.
    for a in [44, 226] {
        rect(x + a, y + h, 70, 8, INK);
        for b in [6, 44] {
            rrect(x + a + b, y + h + 5, 20, 7, 2, INK);
            rectfill(x + a + b + 1, y + h + 6, 18, 2, al(INK, 90));
        }
    }
    rectfill(x, y, w, h, SHEET);
    rect(x, y, w, h, INK);
    rect(x + 4, y + 4, w - 8, h - 8, INK);
    // The cab, and its switch.
    line(x + 46, y + 4, x + 46, y + 30, INK);
    line(x + 46, y + h - 30, x + 46, y + h - 5, INK);
    let s = spot(Beat::Lights);
    rect(s.0 - 18, s.1 - 14, 7, 10, INK);
    let down = if look.told > 0 { 3 } else { 0 };
    rectfill(s.0 - 16, s.1 - 12 + down, 3, 3, INK);
    // The windows: sky on one side, and ground on the other.
    for i in 0..11 {
        let wx = x + 54 + i * 31;
        rectfill(wx, y, 24, 5, SHEET);
        rect(wx, y, 24, 5, INK);
        rectfill(wx, y + h - 5, 24, 5, SHEET);
        rect(wx, y + h - 5, 24, 5, INK);
        let c = wx + 6 + (hash(i, 150) % 12) as i32;
        for (dx, dy) in [(-6, -7), (-2, -10), (4, -8), (8, -5)] {
            line(c, y + h - 5, c + dx, y + h - 5 + dy, al(INK, 90));
        }
    }
    // Seats, which are shelves now.
    let m = look.map;
    for ty in 24..29 {
        for tx in 5..29 {
            if m.tile(tx, ty) != Tile::Solid {
                continue;
            }
            let (px, py) = (tx * 16, ty * 16);
            rrect(px + 1, py + 2, 14, 12, 2, INK);
            rect(px + 1, py + 2, 4, 12, INK);
            hatch(px + 6, py + 4, 8, 9, 3, al(INK, 80));
        }
    }
    // The way out is the back window, and it has been kicked out.
    let e = x + w;
    rectfill(e - 5, y + 14, 6, h - 28, SHEET);
    for (i, d) in [0, 1].into_iter().enumerate() {
        let gy = if d == 0 { y + 14 } else { y + h - 14 };
        let s = if i == 0 { 1 } else { -1 };
        for j in 0..3 {
            line(e - 4 + j * 2, gy, e - 4 + j * 2, gy + s * (6 - j * 2), INK);
        }
    }
    // Things people had with them.
    for i in 0..16 {
        let px = x + 60 + (hash(i, 151) % 330) as i32;
        let py = y + 66 + (hash(i, 152) % 20) as i32;
        match i % 4 {
            0 => rect(px, py, 5, 3, al(INK, 140)),
            1 => line(px, py, px + 4, py + 2, al(INK, 140)),
            2 => circ(px, py, 1, al(INK, 140)),
            _ => pset(px, py, INK),
        }
    }
    // Four lamps, one of them dead already; and the dark, until they are on.
    let edge = x + 4 + (lit * (w - 8) as f32) as i32;
    for i in 0..4 {
        let (lx, ly) = (x + 74 + i * 94, y + 12);
        circ(lx, ly, 3, INK);
        if i != 2 && lx < edge {
            circfill(lx, ly, 2, JUMPER);
            for a in 0..8 {
                let (s, c) = (sin(a as f32 * 0.785), cos(a as f32 * 0.785));
                line(lx + (s * 6.0) as i32, ly + (c * 6.0) as i32, lx + (s * 8.0) as i32, ly + (c * 8.0) as i32, al(INK, 130));
            }
        }
    }
    if lit < 1.0 {
        let c = al(INK, 120);
        let (y0, y1) = (y + 5, y + h - 6);
        let (ex, ey) = (look.ellis.x as i32, look.ellis.y as i32 - 10);
        for i in 0..(x + w - 5 - edge + h) / 4 {
            let a = edge + i * 4;
            // A stroke from the top, going back as it comes down; and it stops
            // short of the driver, who can see their own hands.
            let (mut py, mut from) = (y0, None);
            while py <= y1 {
                let px = a - (py - y0);
                let far = (px - ex) * (px - ex) + (py - ey) * (py - ey) * 2 > 700;
                let on = px >= edge && px < x + w - 5 && far;
                match (on, from) {
                    (true, None) => from = Some((px, py)),
                    (false, Some((fx, fy))) => {
                        line(fx, fy, px + 3, py - 3, c);
                        from = None;
                    }
                    _ => {}
                }
                py += 3;
            }
            if let Some((fx, fy)) = from {
                line(fx, fy, a - (y1 - y0), y1, c);
            }
        }
    }
}

/// Each on the page where it happened. Hers are in the margins.
fn paragraphs(look: &CurveLook, from: usize, a: f32, cam: (i32, i32)) {
    // x, y, how wide.
    const AT: [(i32, i32, usize); 9] = [
        (70, 320, 18),
        (396, 322, 16),
        (374, 479, 52),
        // By the foot of the path, to be read as you start up it; and then
        // the other side, for coming back.
        (604, 284, 12),
        (396, 258, 16),
        (218, 310, 18),
        (128, 291, 56),
        // Wherever you are sitting.
        (0, 2, 37),
        (0, 34, 37),
    ];
    let to = if from == 0 { 7 } else { 9 };
    for n in from..look.told.min(to) {
        let k = if n + 1 == look.told { look.printing } else { 1.0 };
        let (mut x, mut y, cols) = AT[n];
        if n > 6 {
            (x, y) = (cam.0 + 12, cam.1 + y);
        }
        let hers = CURVE[n].0 != Who::Paper;
        font(if hers { FONT_MICRO } else { FONT_8X8 }, 1);
        let c = al(if hers { PEN } else { INK }, (a * 255.0) as i32);
        printed(CURVE[n].1, x, y, cols, k, c, if hers { 9 } else { 10 });
        if hers {
            // Down the side of it, the way you mark a book.
            let rows = wrap(CURVE[n].1, cols).len() as i32;
            scrawl(x - 5, y - 1, x - 5, y + rows * 9 - 2, al(PEN, 150), n as i32);
        }
    }
    font(FONT_8X8, 1);
}

fn everybody(look: &CurveLook, kept: &Kept, t: u32) {
    let still = |x: i32, y: i32, facing, pose| Body { x: x as f32, y: y as f32, facing, pose, step: 0.0 };
    // Callum, and then his mother.
    let (c, j) = (spot(Beat::Callum), spot(Beat::Jo));
    if kept.out < 2 {
        draw_ink(Person::Callum, &still(c.0, c.1, Facing::Left, Pose::Sit), SHEET, 255);
        sledge(c.0 + 14, c.1);
    } else if kept.out > 2 {
        draw_ink(Person::Callum, &still(500, 452, Facing::Left, Pose::Stand), SHEET, 255);
        sledge(514, 454);
    }
    if kept.out < 4 {
        draw_ink(Person::Jo, &still(j.0, j.1, if kept.out < 2 { Facing::Left } else { Facing::Right }, Pose::Sit), SHEET, 255);
    } else if kept.out > 4 {
        draw_ink(Person::Jo, &still(490, 448, Facing::Right, Pose::Stand), SHEET, 255);
    }
    // Kofi, who could not breathe as he lay; and Priya, once she's got to him.
    let k = spot(Beat::Kofi);
    if look.kofi_moved {
        draw_ink(Person::Kofi, &still(k.0 + 14, k.1 - 4, Facing::Left, Pose::Sit), SHEET, 255);
        draw_ink(Person::Priya, &still(k.0 + 32, k.1, Facing::Left, Pose::Sit), SHEET, 255);
        for i in 0..2 {
            // His breath, showing.
            let a = (t as f32 / 50.0 + i as f32 * 0.5).fract();
            circ(k.0 + 4 - (a * 8.0) as i32, k.1 - 17 - (a * 5.0) as i32, 1 + (a * 2.0) as i32, al(INK, ((1.0 - a) * 130.0) as i32));
        }
    } else if look.with == 3 {
        draw_ink(Person::Kofi, &still(k.0, k.1, Facing::Left, Pose::Sit), SHEET, 255);
        draw_ink(Person::Priya, &still(k.0 - 16, k.1, Facing::Right, Pose::Reach), SHEET, 255);
    } else {
        draw_ink(Person::Kofi, &still(k.0, k.1, Facing::Left, Pose::Lie), SHEET, 255);
        // She walked past him to get to the others. She was there, though.
        let p = if look.told < 4 { (k.0 + 74, k.1 - 8) } else { (k.0 - 22, k.1 + 2) };
        let pose = if look.told < 4 { Pose::Stand } else { Pose::Sit };
        draw_ink(Person::Priya, &still(p.0, p.1, Facing::Right, pose), SHEET, 255);
    }
}

fn sledge(x: i32, y: i32) {
    rectfill(x - 8, y - 5, 16, 3, SHEET);
    rect(x - 8, y - 5, 16, 3, INK);
    line(x - 8, y - 5, x - 10, y - 8, INK);
    line(x - 6, y - 1, x + 7, y - 1, INK);
}

/// Ida Cole, in her seat, with somebody's coat over her, and her book.
fn ida(look: &CurveLook, you: &Body, kept: &Kept, t: u32) {
    let (x, y) = spot(Beat::Ida);
    let b = Body { x: x as f32, y: y as f32, facing: Facing::Right, pose: Pose::Sit, step: 0.0 };
    draw_ink(Person::Ida, &b, SHEET, 255);
    let coat = [[x - 5, y - 7], [x + 6, y - 7], [x + 11, y], [x + 9, y + 3], [x - 7, y + 3]];
    polyfill(&coat, SHEET);
    poly(&coat, INK);
    line(x - 3, y - 4, x - 4, y + 2, al(INK, 130));
    line(x + 2, y - 4, x + 3, y + 2, al(INK, 130));
    rect(x - 15, y - 1, 7, 5, INK);
    line(x - 12, y - 1, x - 12, y + 3, INK);
    if look.stay == 0 {
        return;
    }
    // Your hand, and hers.
    let to = you.x as i32;
    let near = if to > x { -4 } else { 4 };
    let mine = if to > x { x + 6 } else { x - 5 };
    line(mine, y - 8, to + near, you.y as i32 - 8, INK);
    line(mine, y - 7, to + near, you.y as i32 - 7, INK);
    // One of you was singing. It doesn't say.
    if look.stay > 860 && kept.veil > 0.3 {
        for i in 0..4 {
            let a = (t as f32 / 210.0 + i as f32 * 0.25).fract();
            let nx = (x + to) / 2 + (sin(a * 6.0 + i as f32 * 2.0) * 9.0) as i32;
            let ny = y - 24 - (a * 36.0) as i32;
            let c = al(INK, (sin(a * core::f32::consts::PI) * 190.0) as i32);
            rectfill(nx, ny, 3, 2, c);
            line(nx + 2, ny, nx + 2, ny - 6, c);
        }
    }
}

/// The first crew, with their lamps, in by the back window.
fn lamps(look: &CurveLook, t: u32) {
    if look.crew <= 0.0 {
        return;
    }
    let k = ease(look.crew);
    let a = (k.min(0.4) * 2.5 * 255.0) as i32;
    for i in 0..3 {
        let x = 510 + i * 46 - (k * 226.0) as i32;
        let y = 410 + [6, -8, 12][i as usize] + (sin(t as f32 * 0.09 + i as f32 * 2.0) * 1.5) as i32;
        circfill(x, y, 7, al(hex(0xffe9a0), a));
        circfill(x, y, 3, al(hex(0xffffff), a));
        circ(x, y, 7, al(INK, a));
        // Toward you.
        for d in -2..=2 {
            line(x - 11, y + d * 3, x - 19, y + d * 5, al(INK, a / 2));
        }
    }
}
