//! People: Ellis, and everybody who was on the tram. Each is painted once per
//! direction and step, from a head, a coat, and what they have in their hands.

use super::*;
use lumen_sdk::math::{cos, sin};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Person {
    Ellis,
    /// Ellis at work: the uniform, and nobody using the face.
    Foreman,
    Kofi,
    Jo,
    Ida,
    Priya,
    Callum,
}

#[derive(Clone, Copy, PartialEq)]
enum Hair {
    Mop,
    Short,
    Tail,
    Bob,
    Bun,
    Hat,
}

struct Spec {
    skin: u32,
    hair: u32,
    style: Hair,
    top: u32,
    /// Something worn over the top, down the front: a tabard, a towel.
    over: Option<u32>,
    legs: u32,
    shoes: u32,
    /// Shorter than the rest by this much.
    small: i32,
}

fn spec(p: Person) -> Spec {
    let s = |skin, hair, style, top, over: Option<u32>, legs, shoes, small| Spec {
        skin: hex(skin),
        hair: hex(hair),
        style,
        top: hex(top),
        over: over.map(hex),
        legs: hex(legs),
        shoes: hex(shoes),
        small,
    };
    match p {
        Person::Ellis => s(0xf0c8a0, 0x4a3530, Hair::Mop, 0xe3b23c, None, 0x56607c, 0x33303c, 0),
        Person::Foreman => s(0xd8b494, 0x4a3530, Hair::Mop, 0x2c3a5e, Some(0x384a78), 0x232a40, 0x14141c, 0),
        Person::Kofi => s(0x7a4e36, 0xd0ccc8, Hair::Short, 0x5e6a44, Some(0x8a6a48), 0x5a4a3c, 0x3a2c24, 0),
        Person::Jo => s(0xf2cdb0, 0xa8502e, Hair::Tail, 0x9aa0b0, Some(0x2f9c94), 0x3c4256, 0xe8e8ee, 0),
        Person::Ida => s(0xeec4a6, 0x7c6a68, Hair::Bob, 0x8c3450, Some(0x2f9a8c), 0x3c4058, 0x2c2430, 0),
        Person::Priya => s(0xb07848, 0x1e1a26, Hair::Bun, 0xd84a44, Some(0xe8eef0), 0xb07848, 0xf0f0f0, 0),
        Person::Callum => s(0xf4d0b4, 0xa8502e, Hair::Hat, 0xc8443c, None, 0x3c4a68, 0x2c2c38, 5),
    }
}

const CW: i32 = 26;
const CH: i32 = 32;
/// Between the feet, in a cell.
const FX: i32 = 13;
const FY: i32 = 30;

/// Which picture: the way it is seen from, and what the body is doing.
const FRAMES: usize = 13;
const HURRY: usize = 5;
const HOLD: usize = 9;
const CARRIED: usize = 10;
const SIT: usize = 11;
const REACH: usize = 12;

struct Figure {
    pics: Vec<Pic>,
    lines: Vec<Pic>,
}

/// Paints one picture. `side`: 0 from the front, 1 from behind, 2 facing right.
fn paint(p: Person, side: usize, frame: usize) -> Pic {
    let s = spec(p);
    let mut c = Pic::new(CW, CH);
    let dark = |c: u32| shade(c, 72);
    let light = |c: u32| mix(c, hex(0xfff4dc), 0.25);
    let walking = (1..=4).contains(&frame);
    let hurrying = (HURRY..HURRY + 4).contains(&frame);
    // 0 and 2 a foot out, 1 and 3 passing.
    let beat = if walking { frame - 1 } else if hurrying { frame - HURRY } else { 1 };
    let moving = walking || hurrying;
    let out = if moving && beat % 2 == 0 { if beat == 0 { 1 } else { -1 } } else { 0 };
    let bob = (moving && beat % 2 == 1) as i32 + (hurrying && beat % 2 == 0) as i32;
    let sit = frame == SIT;
    let hold = frame == HOLD;
    let carried = frame == CARRIED;
    let leg = 6 - s.small / 2;
    // Where the hips are, and the shoulders above them.
    let hip = FY - leg - bob + if sit { 3 } else { hold as i32 };
    let body = 9 - s.small / 2;
    let top = hip - body;
    let lean = if side == 2 { hurrying as i32 * 2 + (carried as i32) * -1 } else { 0 };

    // Legs.
    if sit {
        if side == 2 {
            c.rect(FX - 2, hip - 2, 8, 3, s.legs);
            c.rect(FX + 5, hip, 2, 4, dark(s.legs));
            c.rect(FX + 5, hip + 3, 4, 1, s.shoes);
        } else {
            c.rect(FX - 4, hip - 1, 3, 4, s.legs);
            c.rect(FX + 1, hip - 1, 3, 4, s.legs);
            c.rect(FX - 4, hip + 2, 3, 1, s.shoes);
            c.rect(FX + 1, hip + 2, 3, 1, s.shoes);
        }
    } else if side == 2 {
        let reach = if hurrying { 4 } else { 3 };
        for (far, dir) in [(true, -out), (false, out)] {
            let col = if far { dark(s.legs) } else { s.legs };
            let shoe = if far { dark(s.shoes) } else { s.shoes };
            for i in 0..leg {
                let x = FX - 2 + dir * reach * i / leg.max(1) + if carried { -i / 2 } else { 0 };
                c.rect(x, hip + i, 3, 1, col);
            }
            let x = FX - 2 + dir * reach * (leg - 1) / leg.max(1) + if carried { -leg / 2 } else { 0 };
            // The foot behind comes up on its toe.
            let lift = (dir < 0) as i32;
            c.rect(x, hip + leg - 1 - lift, 4, 1, shoe);
        }
        if moving && out == 0 {
            // Passing: one knee up.
            c.rect(FX, hip + leg - 3, 3, 1, s.legs);
        }
    } else {
        for (i, x) in [FX - 4, FX + 1].into_iter().enumerate() {
            let up = if out == 0 { 0 } else if (out > 0) == (i == 0) { 2 } else { 0 };
            let long = leg + bob.min(1) - up;
            c.rect(x, hip, 3, long, if up > 0 { dark(s.legs) } else { s.legs });
            c.rect(x, hip + long - 1, 3, 1, s.shoes);
        }
    }

    // The coat, narrower from the side.
    let half = if side == 2 { 4 } else { 5 };
    let x = FX - half + lean;
    let hold_up = hold as i32;
    for j in 0..body {
        // Shoulders rounded, hem a little wide.
        let inset = (j == 0) as i32;
        c.rect(x + inset, top + j, half * 2 - inset * 2, 1, if j >= body - 1 { dark(s.top) } else { s.top });
    }
    c.rect(x + 1, top + 1, 2, body - 3, light(s.top));
    if let Some(o) = s.over {
        match p {
            // A towel round the shoulders, a tabard, an open jacket.
            Person::Priya => {
                c.rect(x, top, half * 2, 4, o);
                c.rect(x + 1, top + 3, half * 2 - 2, 1, dark(o));
                c.rect(x, top + 2, half * 2, 1, hex(0x4ab0c0));
            }
            Person::Jo => {
                c.rect(x + 2, top, half * 2 - 4, body, o);
                if side == 0 {
                    c.rect(FX - 1, top + 1, 1, 3, light(o));
                    c.rect(FX - 1, top + 4, 2, 2, hex(0xf4f0e8));
                }
            }
            Person::Foreman => {
                c.rect(x + 1, top + 4, half * 2 - 2, 1, hex(0xc8d858));
                if side == 0 {
                    c.rect(FX - 1, top, 2, 4, hex(0xd0d4e0));
                    c.rect(FX, top + 1, 1, 4, hex(0x8a2c34));
                }
            }
            _ => {
                c.rect(x, top + 1, 3, body - 2, o);
                c.rect(x + half * 2 - 3, top + 1, 3, body - 2, dark(o));
            }
        }
    } else if p == Person::Ellis {
        // Ribbing at the hem and the neck of the jumper.
        c.rect(x, top + body - 2, half * 2, 1, dark(s.top));
        c.rect(FX - 2 + lean, top, 4, 1, dark(s.top));
    }

    // Arms. They swing against the legs.
    let sleeve = dark(s.top);
    let swing = if hurrying { 3 } else { 2 };
    if side == 2 {
        let a = out * swing;
        let (sx, sy) = (FX + lean, top + 2);
        let hand = if hold {
            (sx + 5, top - 2)
        } else if frame == REACH {
            (sx + 8, sy + 1)
        } else if carried {
            (sx - 6, sy - 3)
        } else if hurrying {
            (sx + a + 2, sy + 3)
        } else {
            (sx - a, sy + 5)
        };
        c.line(sx as f32, sy as f32, hand.0 as f32, hand.1 as f32, sleeve);
        c.line(sx as f32 + 1.0, sy as f32, hand.0 as f32 + 1.0, hand.1 as f32, sleeve);
        c.rect(hand.0, hand.1, 2, 2, s.skin);
    } else {
        for (i, dir) in [(0, -1), (1, 1)] {
            let a = if (i == 0) == (out > 0) { out.abs() * swing } else { 0 };
            let ax = FX + if dir < 0 { -7 } else { 5 };
            if hold {
                // Both hands up to the mouth.
                c.rect(FX + dir * 4 - (dir < 0) as i32, top - hold_up, 2, 4, sleeve);
                if side == 0 {
                    c.rect(FX - 2, top - 2, 4, 2, s.skin);
                }
            } else if carried {
                c.line((ax + 1) as f32, (top + 2) as f32, (ax + dir * 3 + 1) as f32, (top - 4) as f32, sleeve);
                c.line(ax as f32, (top + 2) as f32, (ax + dir * 3) as f32, (top - 4) as f32, sleeve);
                c.rect(ax + dir * 3, top - 5, 2, 2, s.skin);
            } else if frame == REACH && dir > 0 {
                c.rect(ax, top - 2, 2, 5, sleeve);
                c.rect(ax, top - 4, 2, 2, s.skin);
            } else {
                c.rect(ax, top + 1, 2, body - 3 - a / 2, sleeve);
                c.rect(ax, top + body - 2 - a / 2, 2, 2, s.skin);
            }
        }
    }

    // The head.
    let hy = top - 9 + hold_up + s.small / 5;
    let hx = FX - 5 + lean + (side == 2) as i32;
    head(&mut c, p, &s, side, hx, hy, hold, carried);
    c
}

#[allow(clippy::too_many_arguments)]
fn head(c: &mut Pic, p: Person, s: &Spec, side: usize, x: i32, y: i32, hold: bool, blown: bool) {
    let (hair, skin) = (s.hair, s.skin);
    let cheek = mix(skin, hex(0xc06050), 0.22);
    let under = shade(skin, 82);
    let deep = shade(hair, 74);
    let shine = mix(hair, hex(0xffffff), 0.18);
    // Skull: ten wide, ten high.
    c.rect(x + 1, y, 8, 1, hair);
    c.rect(x, y + 1, 10, 7, hair);
    match side {
        0 => {
            c.rect(x + 1, y + 4, 8, 4, skin);
            c.rect(x + 2, y + 8, 6, 1, under);
            c.rect(x + 1, y + 7, 1, 1, cheek);
            c.rect(x + 8, y + 7, 1, 1, cheek);
            let eye = hex(0x241c28);
            if p == Person::Foreman {
                // Shut.
                c.rect(x + 2, y + 6, 2, 1, under);
                c.rect(x + 6, y + 6, 2, 1, under);
            } else if hold {
                c.rect(x + 2, y + 5, 2, 1, eye);
                c.rect(x + 6, y + 5, 2, 1, eye);
            } else {
                c.rect(x + 3, y + 5, 1, 2, eye);
                c.rect(x + 6, y + 5, 1, 2, eye);
            }
            if p == Person::Ida {
                c.rect(x + 2, y + 5, 1, 1, hex(0x5a4a50));
                c.rect(x + 4, y + 5, 2, 1, hex(0x5a4a50));
                c.rect(x + 7, y + 5, 1, 1, hex(0x5a4a50));
            }
            if p == Person::Ellis {
                // A year of four in the morning.
                c.over(x + 3, y + 7, al(hex(0x9a7090), 130));
                c.over(x + 6, y + 7, al(hex(0x9a7090), 130));
            }
        }
        2 => {
            c.rect(x + 4, y + 4, 6, 4, skin);
            c.rect(x + 10, y + 6, 1, 1, skin);
            c.rect(x + 4, y + 8, 5, 1, under);
            c.rect(x + 4, y + 5, 1, 2, under);
            let eye = hex(0x241c28);
            if p == Person::Foreman {
                c.rect(x + 7, y + 6, 2, 1, under);
            } else {
                c.rect(x + 8, y + 5, 1, if hold { 1 } else { 2 }, eye);
            }
            c.rect(x + 8, y + 7, 1, 1, cheek);
            if p == Person::Ida {
                c.rect(x + 6, y + 5, 4, 1, hex(0x5a4a50));
            }
        }
        _ => {
            c.rect(x + 1, y + 7, 8, 1, deep);
            c.rect(x + 3, y + 8, 4, 1, under);
        }
    }
    match s.style {
        Hair::Mop => {
            // A cowlick, and a fringe that wants cutting.
            c.rect(x + 3, y - 1, 3, 1, hair);
            c.rect(x + 5, y - 2, 2, 1, hair);
            c.rect(x + 2, y + 1, 3, 1, shine);
            if side == 0 {
                c.rect(x + 1, y + 4, 2, 1, hair);
                c.rect(x + 5, y + 4, 3, 1, hair);
            } else if side == 2 {
                c.rect(x + 6, y + 4, 3, 1, hair);
            }
            if blown {
                c.rect(x - 2, y + 1, 3, 1, hair);
                c.rect(x - 3, y + 3, 3, 1, hair);
            }
        }
        Hair::Short => {
            c.rect(x + 2, y + 1, 5, 1, shine);
            // A flat cap.
            c.rect(x, y, 10, 3, hex(0x6a6250));
            c.rect(x + 1, y - 1, 8, 1, hex(0x7a725e));
            if side == 0 {
                c.rect(x, y + 3, 10, 1, hex(0x4a4438));
                c.rect(x + 2, y + 7, 6, 1, hair);
                c.rect(x + 2, y + 8, 6, 1, shade(hair, 85));
            } else if side == 2 {
                c.rect(x + 5, y + 3, 7, 1, hex(0x4a4438));
                c.rect(x + 7, y + 7, 3, 1, hair);
            }
        }
        Hair::Tail => {
            c.rect(x + 2, y + 1, 4, 1, shine);
            match side {
                0 => c.rect(x + 1, y + 4, 8, 1, hair),
                1 => {
                    c.rect(x + 3, y + 6, 4, 7, deep);
                    c.rect(x + 4, y + 5, 2, 1, hex(0x2f9c94));
                }
                _ => {
                    c.rect(x - 2, y + 3, 3, 2, hair);
                    c.rect(x - 4, y + 4, 3, 5, deep);
                }
            }
        }
        Hair::Bob => {
            c.rect(x - 1, y + 3, 2, 5, hair);
            if side != 2 {
                c.rect(x + 9, y + 3, 2, 5, hair);
            }
            c.rect(x + 2, y + 1, 5, 1, shine);
            if side == 0 {
                c.rect(x + 1, y + 4, 8, 1, hair);
            }
            // Grey, but only at the front.
            if side != 1 {
                c.rect(x + 5, y, 3, 1, hex(0xcac2c6));
                c.rect(x + 7, y + 1, 2, 3, hex(0xcac2c6));
            }
        }
        Hair::Bun => {
            c.rect(x + 3, y - 3, 4, 3, hair);
            c.rect(x + 4, y - 3, 1, 1, shine);
            c.rect(x + 2, y + 1, 3, 1, shine);
        }
        Hair::Hat => {
            let hat = hex(0x3e6ab8);
            c.rect(x, y, 10, 4, hat);
            c.rect(x + 1, y - 1, 8, 1, hat);
            c.rect(x, y + 3, 10, 1, hex(0xf0ece0));
            c.rect(x + 4, y - 3, 3, 2, hex(0xf0ece0));
        }
    }
}

impl Figure {
    fn new(p: Person) -> Figure {
        let mut pics = Vec::new();
        for side in 0..3 {
            for f in 0..FRAMES {
                pics.push(paint(p, side, f));
            }
        }
        let lines = pics.iter().map(|p| p.outline(LEAD)).collect();
        Figure { pics, lines }
    }
}

/// Everybody, painted the first time they are wanted.
static mut CAST: [Option<Figure>; 7] = [const { None }; 7];

#[allow(static_mut_refs)]
fn figure(p: Person) -> &'static Figure {
    // SAFETY: a cart is one thread, and nothing keeps this across a call that
    // changes it.
    unsafe { (*core::ptr::addr_of_mut!(CAST))[p as usize].get_or_insert_with(|| Figure::new(p)) }
}

/// Which picture, and whether it is turned round.
fn frame(b: &Body) -> (usize, bool) {
    let side = match b.facing {
        Facing::Down => 0,
        Facing::Up => 1,
        _ => 2,
    };
    // A stride is 22 pixels, whatever the speed: feet don't slide.
    let beat = |long: f32| ((b.step / long) as i32).rem_euclid(4) as usize;
    let f = match b.pose {
        Pose::Stand | Pose::Lie => 0,
        Pose::Walk => 1 + beat(5.5),
        Pose::Hurry => HURRY + beat(8.0),
        Pose::Hold => HOLD,
        Pose::Carried => CARRIED,
        Pose::Sit => SIT,
        Pose::Reach => REACH,
    };
    (side * FRAMES + f, b.facing == Facing::Left)
}

/// The shadow under somebody: soft, and two pixels flatter when they hurry.
pub fn shadow(x: i32, y: i32, r: i32) {
    ellipsefill(x, y, r, r * 2 / 5, al(hex(0x04040a), 70));
    ellipsefill(x, y, r - 2, r * 2 / 5 - 1, al(hex(0x04040a), 70));
}

/// Draws somebody. `alpha` 0-255. In the pencil pass, only their edge.
pub fn draw_person(p: Person, b: &Body, pass: Pass, alpha: i32, t: u32) {
    let fig = figure(p);
    let (i, flip) = frame(b);
    let set = if pass == Pass::Colour { &fig.pics } else { &fig.lines };
    let pic = &set[i];
    let (x, y) = (floor(b.x + 0.5), floor(b.y + 0.5));
    if pass == Pass::Colour && b.pose != Pose::Carried {
        shadow(x, y, if p == Person::Callum { 5 } else { 7 });
    }
    // Breathing, standing still: a pixel, now and then. Not while it is held.
    let breath = (b.pose == Pose::Stand && (t / 38) % 2 == 1) as i32;
    match b.pose {
        Pose::Carried | Pose::Lie => {
            let (a, up) = if b.pose == Pose::Carried {
                (0.32 * sin(t as f32 * 0.13), 7.0 + 2.0 * cos(t as f32 * 0.17))
            } else {
                (-core::f32::consts::FRAC_PI_2, 3.0)
            };
            let k = if flip { -1.0 } else { 1.0 };
            let m = Xform::translate(-FX as f32, -(FY - 11) as f32)
                .scale(k, 1.0)
                .rotate(a)
                .then_translate(b.x, b.y - 11.0 - up);
            pic.image().draw_xf(&m, al(!0, alpha), 0);
        }
        _ if alpha >= 255 && breath == 0 => pic.draw_flip(x - if flip { CW - FX } else { FX }, y - FY, flip),
        _ => {
            let k = if flip { -1.0 } else { 1.0 };
            let m = Xform::translate(-FX as f32, -FY as f32)
                .scale(k, 1.0 - breath as f32 / 30.0)
                .then_translate(x as f32, y as f32);
            pic.image().draw_xf(&m, al(!0, alpha), 0);
        }
    }
}

/// Somebody's outline and nothing else, stretched `tall`: what they are before
/// you know them. Colour is a hole in the picture; pencil goes round it twice
/// and never the same way twice.
pub fn draw_shape(p: Person, b: &Body, pass: Pass, tall: f32, c: u32, t: u32) {
    let fig = figure(p);
    let (i, flip) = frame(b);
    let k = if flip { -1.0 } else { 1.0 };
    let lean = match b.facing {
        Facing::Left => 0.16,
        Facing::Right => -0.16,
        _ => 0.0,
    };
    let at = |wide: f32, tall: f32, dx: f32, dy: f32| {
        let mut m = Xform::translate(-FX as f32, -FY as f32).scale(k * wide, tall);
        // Leaning the way it goes: the head is well ahead of the feet.
        m.c += lean * m.d;
        m.tx += lean * m.ty;
        m.then_translate(floor(b.x) as f32 + dx, floor(b.y) as f32 + dy)
    };
    let boil = (t / 6) as i32;
    match pass {
        Pass::Colour => fig.pics[i].image().draw_xf(&at(1.12, tall, 0.0, 0.0), c, 0),
        Pass::Pencil => {
            for n in 0..2 {
                let j = |s: i32| chance(boil * 5 + n, s) - 0.5;
                let m = at(1.12 + j(1) * 0.2, tall + j(2) * 0.16, j(3) * 3.0, j(4) * 2.0);
                fig.lines[i].image().draw_xf(&m, c, 0);
            }
        }
    }
}

/// Somebody as they are in a report: pen on paper, and only the jumper kept.
static mut INKED: [Option<Vec<Pic>>; 7] = [const { None }; 7];

pub fn draw_ink(p: Person, b: &Body, paper: u32, alpha: i32) {
    let fig = figure(p);
    // SAFETY: as for the cast.
    #[allow(static_mut_refs)]
    let slot = unsafe { &mut (*core::ptr::addr_of_mut!(INKED))[p as usize] };
    let pics = slot.get_or_insert_with(|| {
        fig.pics
            .iter()
            .map(|pic| {
                let mut out = pic.outline(INK);
                for y in 0..pic.h {
                    for x in 0..pic.w {
                        let c = pic.get(x, y);
                        if c & 255 < 90 || out.get(x, y) & 255 > 0 {
                            continue;
                        }
                        let (r, g, u) = ((c >> 24) as i32, (c >> 16 & 255) as i32, (c >> 8 & 255) as i32);
                        let light = (r * 3 + g * 5 + u) / 9;
                        let dark = light < 62 || light < 118 && (x + y) % 2 == 0;
                        let gold = p == Person::Ellis && r > 150 && r - u > 90;
                        // Grey hair is a few strokes, or there is no head to it.
                        let grey = (r - u).abs() < 26 && light < 226 && y < 14 && (x + y * 2) % 3 == 0;
                        let c = if gold {
                            JUMPER
                        } else if dark {
                            INK
                        } else if grey {
                            mix(paper, INK, 0.5)
                        } else {
                            paper
                        };
                        out.set(x, y, c);
                    }
                }
                out
            })
            .collect()
    });
    let (i, flip) = frame(b);
    let k = if flip { -1.0 } else { 1.0 };
    let m = Xform::translate(-FX as f32, -(FY as f32) + if b.pose == Pose::Lie { 11.0 } else { 0.0 }).scale(k, 1.0);
    let m = if b.pose == Pose::Lie { m.rotate(-core::f32::consts::FRAC_PI_2).then_translate(b.x, b.y - 6.0) } else { m.then_translate(floor(b.x) as f32, floor(b.y) as f32) };
    pics[i].image().draw_xf(&m, al(!0, alpha), 0);
}
