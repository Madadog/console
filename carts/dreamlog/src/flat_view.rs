//! Flat 4C, and what is past its door.

mod door;
mod room;
mod window;

pub use door::*;

use crate::art::*;
use crate::maps::{self, FlatSpot};
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Hour {
    /// Desk lamp on, street dark.
    #[default]
    Evening,
    /// 4:04, woken: no lamp.
    Dark,
    /// The day the days happen in: grey, curtains half.
    Day,
    /// The morning that isn't: too bright, and slightly wrong.
    False,
    /// Ten to seven, June.
    Morning,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Clock {
    /// Stopped at 4:04.
    #[default]
    Stopped,
    /// Hours and minutes; it ticks.
    Goes(u8, u8),
    /// The morning that isn't: different each look (0-2).
    Wrong(u8),
}

#[derive(Clone, Debug, Default)]
pub struct FlatLook {
    pub ellis: Body,
    pub hour: Hour,
    pub clock: Clock,
    /// Dreams finished, 0-6: the window, the plant, the radio.
    pub dreams: usize,
    /// Keepsakes found, by dream (1-6).
    pub keepsakes: [bool; 7],
    /// Steps of the door taken, 0-7: 1 moves the chair, 2 loosens the chain.
    pub door_steps: usize,
    /// How far open the door stands, 0-1.
    pub door_open: f32,
    /// Your hand is on the door: 0 none, up to 1 at the height of the breath.
    pub panic: f32,
    /// Unopened envelopes on the desk: the report is the first of them.
    pub envelopes: usize,
    /// The report has been read.
    pub report_open: bool,
    /// Mrs Adeyemi's dish is on the side.
    pub dish: bool,
    /// The phone is ringing; somebody is knocking.
    pub ringing: bool,
    pub knock: bool,
    /// Ellis is in bed (draw the shape of them there, not `ellis`).
    pub in_bed: bool,
    /// Tram 9 is standing at the open door.
    pub tram: bool,
    /// What Z would act on: gets a pencil mark.
    pub near: Option<FlatSpot>,
}

/// Light from outside that comes in at the window, and what is left when no
/// lamp is on.
fn hours(h: Hour) -> (u32, u32, f32) {
    match h {
        Hour::Evening => (hex(0x57506c), hex(0xffa860), 0.5),
        Hour::Dark => (hex(0x30344e), hex(0x7a94d8), 0.75),
        Hour::Day => (hex(0xb2b4be), hex(0xe4ecf6), 0.6),
        Hour::False => (hex(0xf6f2ec), hex(0xffffff), 1.6),
        Hour::Morning => (hex(0xb8a89c), hex(0xffe2ac), 1.5),
    }
}

pub fn draw(look: &FlatLook, t: u32) {
    camera(0, 0);
    cls(NIGHT);
    for i in 0..12 {
        line(0, i * 16 + 7, W, i * 16 + 7, al(hex(0x5a6a9a), 26));
    }
    room::shell(look, t);
    window::draw(look, t);
    // What stands on the floor, nearest last, each in colour.
    let mut order: Vec<(i32, Option<FlatSpot>)> =
        maps::FLAT.iter().map(|s| (if s.solid.3 == 0 { 0 } else { s.solid.1 + s.solid.3 }, Some(s.what))).collect();
    if !look.in_bed {
        order.push((look.ellis.y as i32, None));
    }
    order.sort_by_key(|o| o.0);
    let all = |pass: Pass| {
        for (_, what) in &order {
            match what {
                Some(w) => room::spot(look, *w, pass, t),
                None => draw_person(Person::Ellis, &look.ellis, pass, 255, t),
            }
        }
    };
    all(Pass::Colour);
    light(look, t);
    if !look.in_bed {
        draw_person(Person::Ellis, &look.ellis, Pass::Colour, 90, t);
    }
    all(Pass::Pencil);
    room::edges();
    shine(look, t);
    if let Some(n) = look.near {
        mark(n, t);
    }
}

fn light(look: &FlatLook, t: u32) {
    let (dusk, sky, k) = hours(look.hour);
    let mut l = Light::new((0, 0), |x, y| if (2..18).contains(&x) && (1..9).contains(&y) { 0.84 } else { 0.4 });
    l.lamp(98.0, 34.0, sky, 1.3 * k);
    l.lamp(98.0, 78.0, sky, k);
    let lamp = look.hour == Hour::Evening;
    if lamp {
        let flick = 1.0 + 0.012 * sin(t as f32 * 0.4);
        l.lamp(150.0, 98.0, hex(0xffd89a), 1.75 * flick);
    }
    if look.dreams > 0 && !matches!(look.hour, Hour::Day | Hour::Morning | Hour::False) {
        l.lamp(154.0, 58.0, hex(0xffb050), 0.35 + 0.05 * look.dreams as f32);
    }
    if look.door_open > 0.0 {
        let c = if look.tram { hex(0xfff0c0) } else { hex(0xf0e4b0) };
        l.lamp(261.0, 50.0, c, (if look.tram { 2.0 } else { 1.2 }) * look.door_open);
    }
    if !look.in_bed {
        l.lamp(look.ellis.x, look.ellis.y - 8.0, hex(0xffe8d0), if look.hour == Hour::Dark { 0.6 } else { 0.72 });
    }
    l.lay((0, 0), dusk);
}

/// What is lit rather than lit up: over the dark, after the pencil.
fn shine(look: &FlatLook, t: u32) {
    let (_, sky, k) = hours(look.hour);
    // The window's shape, on the floor. In the morning it reaches the desk.
    let long = match look.hour {
        Hour::Morning => 62,
        Hour::Day => 26,
        Hour::Dark => 34,
        Hour::False => 58,
        Hour::Evening => 16,
    };
    // The morning that isn't has its shadows going the wrong way.
    let slant = if look.hour == Hour::False { -46 } else { long / 2 };
    blend(Blend::Add);
    for (a, b) in [(0, 13), (16, 29)] {
        let pane = [[84 + a, 62], [84 + b, 62], [84 + b + slant, 62 + long], [84 + a + slant, 62 + long]];
        polyfill(&pane, al(sky, (k * 34.0) as i32));
    }
    blend(Blend::Alpha);
    if look.hour == Hour::Evening {
        glow(150, 97, 26, hex(0xffd89a), 0.3);
    }
    if look.dreams > 0 {
        glow(150, 60, 7, hex(0xffb050), 0.5);
        // It hums. One arc for each note there is.
        for i in 0..look.dreams as i32 {
            let k = ((t as i32 + i * 34) % 204) as f32 / 204.0;
            let (x, y) = (154.0 + sin(k * 9.0 + i as f32) * 5.0 + i as f32 * 3.0 - 8.0, 54.0 - k * 26.0);
            pset(x as i32, y as i32, al(hex(0xffd8a0), ((1.0 - k) * 190.0) as i32));
            pset(x as i32 + 1, y as i32, al(hex(0xffd8a0), ((1.0 - k) * 110.0) as i32));
        }
    }
    if look.hour == Hour::False {
        blend(Blend::Add);
        rectfill(26, 14, 268, 130, al(hex(0xfff8ec), 34));
        blend(Blend::Alpha);
    }
    if look.ringing {
        let on = t / 4 % 2 == 0 && t % 120 < 70;
        if on {
            for i in 0..3 {
                let r = 9 + i * 5;
                for s in [-1, 1] {
                    scrawl(196 + s * r, 52 - r / 2, 196 + s * (r + 3), 60 - r / 2, al(PAPER, 200 - i * 50), i);
                }
            }
        }
    }
    if look.knock && t % 100 < 44 && t % 100 / 9 % 2 == 0 {
        for i in 0..3 {
            let y = 28 + i * 9;
            scrawl(242 - i * 2, y, 235 - i * 3, y - 3, al(PAPER, 210), i);
            scrawl(280 + i * 2, y, 287 + i * 3, y - 3, al(PAPER, 210), i + 5);
        }
    }
    if look.panic > 0.0 {
        panic(look, t);
    }
}

/// Your hand is on the door: breath, and the room going narrow round it.
fn panic(look: &FlatLook, t: u32) {
    let k = look.panic;
    let (cx, cy) = (look.ellis.x, look.ellis.y - 12.0);
    for i in 0..7 {
        let r = 200.0 - k * 118.0 + i as f32 * 14.0 + sin(t as f32 * 0.16) * 5.0 * k;
        for s in 0..40 {
            let a = s as f32 * 0.157 + i as f32 * 0.4;
            let j = (hash(s + i * 40, t as i32 / 7) % 9) as f32;
            let (x, y) = (cx + cos(a) * (r + j), cy + sin(a) * (r + j) * 0.72);
            line(x as i32, y as i32, (x + cos(a) * 26.0) as i32, (y + sin(a) * 19.0) as i32, al(hex(0x05040a), (k * 210.0) as i32));
        }
    }
    let beat = ((t % 40) as f32 / 40.0).min(1.0);
    let r = (12.0 + beat * 20.0 * k) as i32;
    circ(cx as i32, cy as i32, r, al(hex(0xffc8b0), ((1.0 - beat) * k * 150.0) as i32));
}

/// A pencil mark at the thing you would touch.
fn mark(n: FlatSpot, t: u32) {
    let (x, y, w, h) = match n {
        FlatSpot::Bed => (30, 48, 36, 58),
        FlatSpot::Window => (80, 16, 36, 36),
        FlatSpot::Plant => (118, 44, 18, 34),
        FlatSpot::Radio => (143, 50, 22, 14),
        FlatSpot::Clock => (167, 19, 22, 22),
        FlatSpot::Phone => (187, 51, 18, 13),
        FlatSpot::Kitchen => (206, 48, 34, 28),
        FlatSpot::Door => (246, 13, 30, 48),
        FlatSpot::Desk => (143, 92, 38, 18),
        FlatSpot::Report => (182, 92, 18, 18),
        FlatSpot::Keepsakes => (266, 86, 24, 44),
    };
    let c = al(JUMPER, 215);
    let s = (t / 14) as i32;
    let (r, b) = (x + w, y + h);
    for (px, py, dx, dy) in [(x, y, 1, 1), (r, y, -1, 1), (x, b, 1, -1), (r, b, -1, -1)] {
        scrawl(px, py, px + dx * 6, py, c, s);
        scrawl(px, py, px, py + dy * 6, c, s + 3);
    }
}
