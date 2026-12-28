//! What lies over the picture: bars, the tower's strain, words and menus.

use crate::foes::{Kind, Swing, RAISE};
use crate::gen::*;
use crate::legs::GLIDE;
use crate::maths::*;
use crate::mesh::blend as mix;
use crate::run::*;
use crate::save::Kept;
use crate::scene::{Scene, H, W};
use crate::site::Stir;
use amigo_sdk::*;

const PAPER: u32 = 0xF4ECDC;
const DIM: u32 = 0xA8A094;
const GOLD: u32 = 0xFFD060;
const RED: u32 = 0xFF5038;
pub const MENU: i32 = 15;

fn small(s: &str, x: i32, y: i32, rgb: u32) -> i32 {
    font(FONT_MICRO, 1);
    text(s, x + 1, y + 1, 0x000000C0);
    text(s, x, y, hex(rgb))
}
fn small_mid(s: &str, x: i32, y: i32, rgb: u32) {
    font(FONT_MICRO, 1);
    small(s, x - text_width(s) / 2, y, rgb);
}
fn small_right(s: &str, x: i32, y: i32, rgb: u32) {
    font(FONT_MICRO, 1);
    small(s, x - text_width(s), y, rgb);
}
fn big(s: &str, x: i32, y: i32, scale: i32, rgb: u32) {
    font(FONT_8X8, scale);
    let x = x - text_width(s) / 2;
    text(s, x + scale, y + scale, 0x000000C0);
    text(s, x, y, hex(rgb));
}
fn panel(x: i32, y: i32, w: i32, h: i32) {
    rectfill(x, y, w, h, 0x14100CD0);
    rect(x, y, w, h, 0xF4ECDC60);
}
fn bar(x: i32, y: i32, w: i32, h: i32, k: f32, rgb: u32) {
    rectfill(x - 1, y - 1, w + 2, h + 2, 0x000000A0);
    let n = (w as f32 * k.clamp(0.0, 1.0)) as i32;
    if n > 0 {
        gradient(x, y, n, h, hex(mix(rgb, 0xFFFFFF, 0.3)), hex(mix(rgb, 0, 0.2)), true);
    }
}

pub fn clock(ticks: u32) -> String {
    format!("{}:{:02}.{}", ticks / 3600, ticks / 60 % 60, ticks % 60 / 6)
}

struct Banner {
    s: String,
    rgb: u32,
    t: u32,
    big: bool,
}

pub struct Hud {
    banners: Vec<Banner>,
    /// Not the same warning again too soon.
    hush: u32,
    health: f32,
    empty: u32,
}

impl Hud {
    pub fn new() -> Hud {
        Hud { banners: Vec::new(), hush: 0, health: 100.0, empty: 0 }
    }

    pub fn clear(&mut self) {
        self.banners.clear();
        self.hush = 0;
        self.health = 100.0;
    }

    pub fn say(&mut self, s: &str, rgb: u32, big: bool) {
        self.banners.retain(|b| b.big != big);
        self.banners.push(Banner { s: s.into(), rgb, t: 0, big });
    }

    fn warn(&mut self, s: &str) {
        if self.hush == 0 {
            self.say(s, RED, true);
            self.hush = 420;
        }
    }

    pub fn tick(&mut self, r: &Run) {
        self.hush = self.hush.saturating_sub(1);
        self.empty = self.empty.saturating_sub(1);
        self.health += (r.hp - self.health) * 0.08;
        for b in &mut self.banners {
            b.t += 1;
        }
        self.banners.retain(|b| b.t < if b.big { 120 } else { 170 });
        if r.phase == Phase::Play && r.site.loads.sections.iter().any(|s| s.strain > 0.95) {
            self.warn("THE TOWER IS GOING");
        }
    }

    pub fn cue(&mut self, c: &Cue) {
        match c {
            Cue::Got(g, _) => self.say(g.words(), GOLD, false),
            Cue::Stir(Stir::Gave(_)) => {
                self.hush = 0;
                self.warn("HOLD ON");
            }
            Cue::Quake => self.say("THE GROUND SHAKES", 0xFFB060, true),
            Cue::Roar(_) => self.say("THE WRECKER WAKES", 0xFFB060, true),
            Cue::Felled(_) => self.say("THE WRECKER IS DOWN", GOLD, true),
            Cue::None => self.empty = 24,
            _ => {}
        }
    }

    /// The tower from the side: how wide each layer still stands, and how
    /// hard it is pressed.
    fn gauge(&self, r: &Run, tick: u32) {
        let l = &r.site.loads;
        let n = l.top - l.base;
        let high = 176;
        let (mid, foot) = (24, 214);
        let y_of = |y: f32| foot - ((y - l.base as f32) / n as f32 * high as f32) as i32;
        rectfill(6, foot - high - 6, 37, high + 14, 0x14100C70);
        for y in l.base + 1..=l.top {
            let s = &l.sections[y as usize];
            if s.left <= 0.02 {
                continue;
            }
            let k = s.strain;
            let rgb = if k > 0.95 && tick % 16 < 8 { 0xFFFFFF } else if k > 0.75 { mix(0xFFC040, 0xFF3820, ((k - 0.75) * 4.0).min(1.0)) } else { mix(0x88B898, 0xFFC040, (k / 0.75).powi(2)) };
            let half = (2.0 + 9.0 * s.left.min(1.1)) as i32;
            let (a, b) = (y_of(y as f32 + 1.0), y_of(y as f32));
            let lean = (s.lean.x + s.lean.z).clamp(-6.0, 6.0) * 0.5;
            rectfill(mid - half + lean as i32, a, half * 2, (b - a).max(1), hex(if (y - l.base) % STOREY == 0 { mix(rgb, 0, 0.35) } else { rgb }));
        }
        rectfill(9, foot, 31, 3, 0x6A9A48FF);
        // The ones who are at it.
        for f in &r.foes {
            if f.kind != Kind::Kite && f.a.p.y > l.base as f32 && tick % 40 < 26 {
                let x = mid + ((f.a.p.x - 32.0) * 0.75) as i32;
                rectfill(x, y_of(f.a.p.y + 0.5), 1, 2, 0xD040C0FF);
            }
        }
        if r.wrecker.act != Swing::Sleep && r.wrecker.act != Swing::Fall {
            let raise = r.wrecker.act == Swing::Raise && tick % 8 < 4;
            rectfill(38, foot - 14, 3, 14, if raise { 0xFFFFFFFF } else { 0xFF8030FF });
        }
        let y = y_of(r.me.p.y).clamp(foot - high - 4, foot);
        polyfill(&[[42, y], [47, y - 3], [47, y + 3]], hex(PAPER));
        let me = storey(r.me.p.y);
        if me >= 0 {
            let s = if me >= r.storeys { "ROOF".into() } else if me == 0 { "GROUND".into() } else { format!("{me}") };
            small(&s, 50, y - 3, PAPER);
        }
    }

    pub fn play(&mut self, r: &Run, scene: &Scene, tick: u32) {
        // Edges: red for harm, white for speed.
        if r.hurt_flash > 0 || r.hp < 25.0 {
            let a = if r.hurt_flash > 0 { r.hurt_flash * 7 } else { 26 + ((tick as f32 * 0.12).sin() * 14.0) as u32 };
            for (x, y, w, h, v) in [(0, 0, W, 34, true), (0, 0, 44, H, false)] {
                gradient(x, y, w, h, 0xE0201000 | a, 0xE0201000, v);
            }
            gradient(0, H - 34, W, 34, 0xE0201000, 0xE0201000 | a, true);
            gradient(W - 44, 0, 44, H, 0xE0201000, 0xE0201000 | a, false);
        }
        self.gauge(r, tick);
        self.way(r, scene, tick);
        let (cx, cy) = (W / 2, H / 2);
        let near = r.site.cast(r.eye(), r.aim(), crate::legs::ROPE).map(|h| h.0.t);
        let c = match near {
            Some(t) if t < REACH => 0xFFFFFFE0,
            Some(_) => 0xFFE08090,
            None => 0xFFFFFF50,
        };
        for (x, y, w, h) in [(cx - 5, cy, 3, 1), (cx + 3, cy, 3, 1), (cx, cy - 5, 1, 3), (cx, cy + 3, 1, 3)] {
            rectfill(x, y, w, h, c);
        }
        // Health, and the wind in the cloak.
        let x = 62;
        bar(x, H - 20, 120, 7, self.health / r.most, 0x802018);
        let k = r.hp / r.most;
        if k > 0.0 {
            let c = if k < 0.3 { RED } else { 0xE86850 };
            gradient(x, H - 20, (120.0 * k) as i32, 7, hex(mix(c, 0xFFFFFF, 0.3)), hex(mix(c, 0, 0.2)), true);
        }
        small(&format!("{:.0}", r.hp.ceil()), x + 124, H - 20, PAPER);
        bar(x, H - 10, 80, 3, r.legs.wind / (GLIDE * r.legs.cloak), 0x80C8E8);
        let flash = self.empty > 0 && self.empty % 8 < 4;
        let x = W - 92;
        for (i, (s, n, c)) in [("Q BOMBS", r.bombs, 0xE07050), ("E PROPS", r.props, 0xE0B060)].into_iter().enumerate() {
            let y = H - 22 + i as i32 * 9;
            let c = if n == 0 { if flash { RED } else { 0x706860 } } else { c };
            small(s, x, y, if n == 0 { c } else { DIM });
            for k in 0..n.min(9) as i32 {
                rectfill(x + 38 + k * 5, y, 3, 6, hex(c));
            }
        }
        small_right(&clock(r.time), W - 8, 8, PAPER);
        small_right(&format!("CHESTS {} OF {}", r.chests_open(), r.chests.len()), W - 8, 17, GOLD);
        let y = small_banner(&self.banners, tick);
        let _ = y;
    }

    /// Where to go next: the stairs down, or the boat.
    fn way(&self, r: &Run, scene: &Scene, tick: u32) {
        if r.phase != Phase::Play {
            return;
        }
        let k = storey(r.me.p.y);
        let (to, s) = if k <= 0 { (r.boat + V3::UP * 2.0, "BOAT") } else {
            let f = r.flights[k.min(r.storeys) as usize];
            (f, "DOWN")
        };
        if (to - r.me.p).len() < 3.0 {
            return;
        }
        let bob = ((tick as f32 * 0.1).sin() * 2.0) as i32;
        let at = scene.on_screen(to).map(|(x, y)| (x, y - 8)).filter(|p| (60..W - 20).contains(&p.0) && (20..H - 40).contains(&p.1));
        match at {
            Some((x, y)) => {
                polyfill(&[[x - 4, y - 5 + bob], [x + 4, y - 5 + bob], [x, y + bob]], 0xFFE8A0E0);
                small_mid(s, x, y - 14 + bob, GOLD);
            }
            None => {
                let d = turn_to(r.yaw, (to - r.me.p).yaw());
                let right = d > 0.0;
                let x = if right { W - 14 } else { 62 };
                let w = if right { 6 } else { -6 };
                polyfill(&[[x, H / 2 - 5], [x + w, H / 2], [x, H / 2 + 5]], 0xFFE8A0E0);
                if right { small_right(s, x - 4, H / 2 - 3, GOLD) } else { small(s, x + 5, H / 2 - 3, GOLD); }
            }
        }
    }

    pub fn hint(&self, s: &str) {
        font(FONT_MICRO, 1);
        let w = text_width(s);
        rectfill(W / 2 - w / 2 - 6, H - 44, w + 12, 13, 0x14100CB0);
        small_mid(s, W / 2, H - 41, PAPER);
    }

    pub fn title(&self, tick: u32, items: &[String], hover: usize) {
        gradient(0, 0, W, 120, 0x100C18B0, 0x100C1800, true);
        gradient(0, 150, W, 120, 0x100C1800, 0x100C18C0, true);
        for (i, c) in "TOPPLE".chars().enumerate() {
            // Letters like blocks that are about to slide off.
            let k = i as i32 - 3;
            let lean = ((tick as f32 * 0.02 + i as f32 * 0.7).sin() * 2.5) as i32;
            let (x, y) = (W / 2 + k * 42 + 21, 30 + lean + i as i32 % 2 * 2);
            rectfill(x - 18 + 2, y - 4 + 3, 37, 40, 0x00000070);
            rectfill(x - 18, y - 4, 37, 40, hex(mix(0xC87850, 0xE8C890, i as f32 / 5.0)));
            rect(x - 18, y - 4, 37, 40, 0xFFF0D0B0);
            font(FONT_8X8, 4);
            let s = c.to_string();
            text(&s, x - 14, y + 2, 0x302018FF);
        }
        small_mid("THE TOWER IS COMING DOWN. BE QUICKER", W / 2, 82, PAPER);
        menu(items, hover, 146, tick);
        small_mid("MOUSE OR ARROWS, CLICK OR ENTER", W / 2, H - 14, DIM);
    }

    pub fn towers(&self, kept: &Kept, hover: usize, tick: u32) {
        rectfill(0, 0, W, H, 0x100C18A0);
        big("WHICH TOWER?", W / 2, 22, 2, PAPER);
        for (n, p) in PLANS.iter().enumerate() {
            let (x, y, w, h) = card(n);
            let open = n < kept.open;
            let on = n == hover;
            panel(x, y, w, h);
            if on {
                rect(x - 1, y - 1, w + 2, h + 2, hex(if tick % 30 < 20 { GOLD } else { PAPER }));
            }
            let foot = y + h - 40;
            let c = if open { [0xE0C080, 0xC07050, 0xD8D4D8, 0x98A0A8, 0x7080B0, 0xC06850][n] } else { 0x484440 };
            for k in 0..p.storeys {
                let half = 12 - k / 3;
                rectfill(x + w / 2 - half, foot - (k + 1) * 7, half * 2, 6, hex(mix(c, 0, (k % 2) as f32 * 0.14)));
            }
            polyfill(&[[x + 12, foot], [x + w - 12, foot], [x + w / 2 + 6, foot + 11], [x + w / 2 - 6, foot + 11]], hex(if open { 0x6A8A48 } else { 0x343230 }));
            if open {
                let (score, time) = kept.best[n];
                small_mid(&if score > 0 { format!("{score}") } else { "NEW".into() }, x + w / 2, y + h - 23, GOLD);
                small_mid(&if time > 0 { clock(time) } else { format!("{} FLOORS", p.storeys) }, x + w / 2, y + h - 13, DIM);
            } else {
                small_mid("SHUT", x + w / 2, y + h - 18, 0x706860);
            }
        }
        let p = &PLANS[hover];
        big(if hover < kept.open { p.name } else { "GET OUT OF THE ONE BEFORE" }, W / 2, 218, 1, PAPER);
        small_mid("ENTER TO GO UP THERE, ESC TO GO BACK", W / 2, H - 18, DIM);
    }

    pub fn pause(&self, items: &[String], hover: usize, tick: u32) {
        rectfill(0, 0, W, H, 0x100C18A0);
        big("PAUSED", W / 2, 24, 2, PAPER);
        menu(items, hover, 56, tick);
        let keys = [
            ("W A S D, MOUSE", "RUN AND LOOK"), ("SPACE", "JUMP, OFF WALLS TOO. HOLD: GLIDE"), ("SHIFT", "SLIDE. AS YOU LAND: ROLL"),
            ("LEFT CLICK", "MALLET. IN THE AIR, LOOKING DOWN: POUND"), ("RIGHT CLICK, HELD", "HOOK AND ROPE"), ("Q / E", "BOMB / PROP UP THE CEILING"),
        ];
        for (i, (a, b)) in keys.iter().enumerate() {
            let y = 168 + i as i32 * 11;
            small_right(a, W / 2 - 40, y, GOLD);
            small(b, W / 2 - 30, y, PAPER);
        }
        small_mid("ALONG WALLS AND UP LEDGES YOU GO BY YOURSELF: JUMP AT THEM AND KEEP RUNNING", W / 2, H - 22, DIM);
    }

    pub fn dead(&self, r: &Run, t: u32) {
        let k = (t as f32 / 60.0).min(1.0);
        rectfill(0, 0, W, H, 0x20080800 | (k * 150.0) as u32);
        if t > 25 {
            big("THAT WAS IT", W / 2, 90, 3, RED);
            let far = match r.lowest {
                0 => String::new(),
                1 => ", ONE FLOOR FROM THE GROUND".into(),
                n => format!(", {n} FLOORS FROM THE GROUND"),
            };
            small_mid(&format!("{} DID IT{far}", r.why), W / 2, 124, PAPER);
        }
        if t > 70 {
            small_mid("ENTER OR CLICK TO TRY THE SAME TOWER AGAIN, ESC FOR ANOTHER", W / 2, 150, DIM);
        }
    }

    pub fn won(&self, r: &Run, t: u32, best: bool) {
        if t < 60 {
            return;
        }
        let k = ((t - 60) as f32 / 40.0).min(1.0);
        gradient(0, 0, W, 80, 0x100C1800 | (k * 170.0) as u32, 0x100C1800, true);
        gradient(0, 160, W, 110, 0x100C1800, 0x100C1800 | (k * 190.0) as u32, true);
        big("AWAY!", W / 2, 24, 3, GOLD);
        if t > 150 {
            let rows = [
                ("TIME", clock(r.time)),
                ("CHESTS", format!("{} OF {}", r.chests_open(), r.chests.len())),
                ("FOES", format!("{}", r.felled)),
                ("RODE IT DOWN", format!("{}", r.ride.min(300))),
                ("IN ALL", format!("{}", r.score())),
            ];
            for (i, (a, b)) in rows.iter().enumerate() {
                if t < 150 + i as u32 * 18 {
                    break;
                }
                let y = 188 + i as i32 * 10;
                let c = if i == 4 { GOLD } else { PAPER };
                small_right(a, W / 2 - 8, y, if i == 4 { GOLD } else { DIM });
                small(b, W / 2 + 4, y, c);
            }
            if best && t > 240 {
                small_mid("A NEW BEST", W / 2 + 70, 228, if t % 30 < 18 { GOLD } else { PAPER });
            }
        }
        if t > 260 {
            small_mid("ENTER OR CLICK TO GO ON", W / 2, H - 16, DIM);
        }
    }

    pub fn curtain(&self, k: f32) {
        rectfill(0, 0, W, H, 0x100C1800 | (k.clamp(0.0, 1.0) * 255.0) as u32);
    }

    pub fn warnings(&self, r: &Run, scene: &Scene) {
        // The wrecker's next blow, if it is near.
        if r.wrecker.act == Swing::Raise && (r.wrecker.aim - r.me.mid()).len() < 9.0 {
            if let Some((x, y)) = scene.on_screen(r.wrecker.aim) {
                let k = r.wrecker.t as f32 / RAISE as f32;
                small_mid("LOOK OUT", x.clamp(80, W - 40), y.clamp(30, H - 60), mix(GOLD, RED, k));
            }
        }
    }
}

fn small_banner(all: &[Banner], _tick: u32) -> i32 {
    for b in all {
        let fade = if b.big { (120 - b.t.min(120)) as f32 / 30.0 } else { (170 - b.t.min(170)) as f32 / 30.0 };
        if fade < 1.0 && b.t % 4 < 2 {
            continue;
        }
        if b.big {
            let pop = if b.t < 6 { 3 } else { 2 };
            big(&b.s, W / 2, 52 - pop * 2, pop, b.rgb);
        } else {
            small_mid(&b.s, W / 2, 84, b.rgb);
        }
    }
    0
}

fn menu(items: &[String], hover: usize, top: i32, tick: u32) {
    for (i, s) in items.iter().enumerate() {
        let y = top + i as i32 * MENU;
        let on = i == hover;
        if on {
            rectfill(W / 2 - 90, y - 4, 180, MENU - 1, 0xF4ECDC30);
            let k = (tick / 12 % 2) as i32;
            polyfill(&[[W / 2 - 84 + k, y - 1], [W / 2 - 79 + k, y + 3], [W / 2 - 84 + k, y + 7]], hex(GOLD));
        }
        big(s, W / 2, y, 1, if on { 0xFFFFFF } else { DIM });
    }
}

/// Which line of a menu is here.
pub fn menu_at(x: i32, y: i32, top: i32, n: usize) -> Option<usize> {
    let k = (y - top + 4).div_euclid(MENU);
    ((W / 2 - 90..W / 2 + 90).contains(&x) && k >= 0 && (k as usize) < n).then_some(k as usize)
}

pub fn card(n: usize) -> (i32, i32, i32, i32) {
    (22 + n as i32 * 74, 56, 66, 146)
}
