//! What lies over the picture: bars, words, the map and the menus.

use crate::cells::LAYER;
use crate::foes::Kind;
use crate::gen::{Thing, Use, CHIMES};
use crate::hero::*;
use crate::items::*;
use crate::maths::*;
use crate::mesh::blend as mix;
use crate::nav::NONE;
use crate::run::*;
use crate::save::Settings;
use crate::scene::{song_rgb, Scene, H, W};
use crate::themes::*;
use amigo_sdk::*;

const PAPER: u32 = 0xE8E4F0;
const DIM: u32 = 0x8C88A0;
const GOLD: u32 = 0xFFD060;
/// Letters of the small font, one after the other.
const SMALL: i32 = 4;

fn small(s: &str, x: i32, y: i32, rgb: u32) -> i32 {
    font(FONT_MICRO, 1);
    text(s, x + 1, y + 1, 0x000000C0);
    text(s, x, y, hex(rgb))
}

fn small_mid(s: &str, x: i32, y: i32, rgb: u32) {
    font(FONT_MICRO, 1);
    small(s, x - text_width(s) / 2, y, rgb);
}

fn big(s: &str, x: i32, y: i32, scale: i32, rgb: u32) {
    font(FONT_8X8, scale);
    let x = x - text_width(s) / 2;
    text(s, x + scale, y + scale, 0x000000C0);
    text(s, x, y, hex(rgb));
}

fn panel(x: i32, y: i32, w: i32, h: i32, edge: u32) {
    rectfill(x, y, w, h, 0x0C0A14D8);
    rect(x, y, w, h, with_alpha(hex(edge), 160));
}

fn bar(x: i32, y: i32, w: i32, h: i32, k: f32, rgb: u32) {
    rectfill(x - 1, y - 1, w + 2, h + 2, 0x000000B0);
    let n = (w as f32 * k.clamp(0.0, 1.0)) as i32;
    gradient(x, y, n, h, hex(mix(rgb, 0xFFFFFF, 0.25)), hex(mix(rgb, 0, 0.25)), true);
}

fn gem(x: i32, y: i32, r: i32, rgb: u32, full: bool) {
    let p = [[x, y - r], [x + r, y], [x, y + r], [x - r, y]];
    if full {
        polyfill(&p, hex(rgb));
        line(x - r, y, x, y - r, hex(mix(rgb, 0xFFFFFF, 0.5)));
    } else {
        polyfill(&p, 0x000000A0);
        poly(&p, hex(rgb));
    }
}

fn wrap(s: &str, most: usize) -> Vec<String> {
    let mut out = vec![String::new()];
    for w in s.split(' ') {
        let l = out.last().map_or(0, |l| l.len());
        if l > 0 && l + 1 + w.len() > most {
            out.push(String::new());
        }
        if let Some(l) = out.last_mut() {
            if !l.is_empty() {
                l.push(' ');
            }
            l.push_str(w);
        }
    }
    out
}

/// Something to read for a while.
pub struct Banner {
    pub head: String,
    pub sub: String,
    pub rgb: u32,
    pub age: u32,
}

pub struct Hud {
    pub banners: Vec<Banner>,
    map: Vec<u8>,
    /// The bars follow what they show a little later.
    hp: f32,
    boss: f32,
    pub cursor: usize,
}

impl Hud {
    pub fn new() -> Hud {
        Hud { banners: Vec::new(), map: vec![0; LAYER * 4], hp: 0.0, boss: 0.0, cursor: 0 }
    }

    pub fn say(&mut self, head: &str, sub: &str, rgb: u32) {
        self.banners.push(Banner { head: head.into(), sub: sub.into(), rgb, age: 0 });
    }

    pub fn tick(&mut self, r: &Run) {
        self.hp += (r.hero.hp / r.hero.most_hp() - self.hp) * 0.06;
        let b = r.foes.iter().find(|f| Some(f.id) == r.boss).map_or(0.0, |f| f.hp / f.most);
        self.boss += (b - self.boss) * 0.06;
        if let Some(b) = self.banners.first_mut() {
            b.age += 1;
            let long = 110 + b.sub.len() as u32 * 3;
            if b.age > long || self.banners.len() > 2 && self.banners[0].age > 70 {
                self.banners.remove(0);
            }
        }
    }

    pub fn cue(&mut self, r: &Run, c: &Cue) {
        match c {
            Cue::Floor(n) => {
                let t = &THEMES[*n];
                self.banners.clear();
                let sub = if *n == 0 { "RING THE THREE CHIMES, AND THE GATE TO THE GUARDIAN OPENS".to_string() } else { format!("FLOOR {} OF {FLOORS}. THE NOTE {} IS LOCKED UP HERE", n + 1, t.note) };
                self.say(t.name, &sub, t.lamp);
            }
            Cue::Chime(..) => match r.chimes_left() {
                0 => {}
                1 => self.say("ONE CHIME LEFT", "", r.theme().lamp),
                n => self.say(&format!("{n} CHIMES LEFT"), "", r.theme().lamp),
            },
            Cue::Gate => self.say("THE GATE IS OPEN", &format!("{} IS WAITING", r.theme().guardian), r.theme().lamp),
            Cue::Won(n) => {
                let sub = if *n + 1 == FLOORS { "THE LAST NOTE. GO UP AND SING IT" } else { "THE STAIRS ARE OPEN" };
                self.say(&format!("{} IS FREE", THEMES[*n].note), sub, GOLD);
            }
            Cue::Learned(s) => self.say(&format!("A NEW SONG: {}", s.name()), s.says(), song_rgb(*s)),
            _ => {}
        }
    }

    /// Everything that is there while one plays.
    pub fn play(&mut self, r: &Run, scene: &Scene, mouse: bool, danger: bool) {
        self.flashes(r, danger);
        for x in &scene.words {
            if let Some((sx, sy)) = scene.on_screen(x.p) {
                let big = x.text.len() < 4;
                let c = if x.age < 6 { 0xFFFFFF } else { x.rgb };
                if big {
                    font(FONT_8X8, 1);
                    text(&x.text, sx - text_width(&x.text) / 2 + 1, sy + 1, 0x000000C0);
                    text_centered(&x.text, sx, sy, hex(c));
                } else {
                    small_mid(&x.text, sx, sy, c);
                }
            }
        }
        self.foes(r, scene);
        // The middle of the picture.
        let c = if r.held.is_some() { hex(song_rgb(Song::Grip)) } else { 0xFFFFFFC0 };
        for (dx, dy) in [(-4, 0), (4, 0), (0, -4), (0, 4)] {
            line(W / 2 + dx, H / 2 + dy, W / 2 + dx * 7 / 4, H / 2 + dy * 7 / 4, c);
        }
        pset(W / 2, H / 2, c);
        self.bars(r);
        self.songs(r);
        if r.boss.is_none() {
            self.compass(r);
        }
        self.chart(r, W - 56, 8, 48, false);
        self.banner();
        self.prompt(r, scene, mouse);
    }

    fn flashes(&self, r: &Run, danger: bool) {
        let low = r.hero.hp < r.hero.most_hp() * 0.28;
        let k = (r.flash * 9).max(if low { 40 + ((r.tick as f32 * 0.12).sin() * 22.0) as u32 } else { 0 }).min(150) as u8;
        if k > 0 {
            let c = |a: u8| rgba(190, 16, 24, a);
            gradient(0, 0, 60, H, c(k), c(0), false);
            gradient(W - 60, 0, 60, H, c(0), c(k), false);
            gradient(0, 0, W, 34, c(k), c(0), true);
            gradient(0, H - 34, W, 34, c(0), c(k), true);
        }
        if danger {
            rect(1, 1, W - 2, H - 2, 0xFFB04050);
        }
        if r.burning > 0 {
            gradient(0, H - 26, W, 26, 0xFF802000, 0xFF802070, true);
        }
    }

    /// Little bars over those that were hurt.
    fn foes(&self, r: &Run, scene: &Scene) {
        for f in &r.foes {
            let far = (f.a.p - scene.eye).len();
            if f.hp >= f.most && !f.elite || f.kind == Kind::Guardian || far > 45.0 || !r.world.sees(scene.eye, f.a.mid()) {
                continue;
            }
            if let Some((x, y)) = scene.on_screen(f.a.p + v3(0.0, f.a.h + 1.4, 0.0)) {
                bar(x - 11, y, 22, 2, f.hp / f.most, if f.elite { GOLD } else { 0xE04848 });
                if f.elite {
                    gem(x - 16, y + 1, 2, GOLD, true);
                }
            }
        }
        if let Some(f) = r.foes.iter().find(|f| Some(f.id) == r.boss) {
            big(r.theme().guardian, W / 2, 8, 1, 0xFFD8D0);
            bar(W / 2 - 100, 20, 200, 5, self.boss, 0x803030);
            let n = (200.0 * (f.hp / f.most).clamp(0.0, 1.0)) as i32;
            gradient(W / 2 - 100, 20, n, 5, 0xFF7060FF, 0xA02838FF, true);
        }
    }

    fn bars(&self, r: &Run) {
        let h = &r.hero;
        let (x, y) = (10, H - 34);
        bar(x, y, 110, 8, self.hp, 0xF0E0D0);
        gradient(x, y, (110.0 * (h.hp / h.most_hp()).clamp(0.0, 1.0)) as i32, 8, 0xFF6858FF, 0xA82430FF, true);
        small(&format!("{:.0}/{:.0}", h.hp.max(0.0).ceil(), h.most_hp()), x + 3, y + 1, 0xFFFFFF);
        bar(x, y + 11, 110, 5, h.breath / h.most_breath(), 0x58A8F0);
        bar(x, y + 19, 110, 2, h.xp as f32 / h.next_level() as f32, GOLD);
        small(&format!("LEVEL {}", h.level), x, y - 9, PAPER);
        for i in 0..h.flasks as i32 {
            let fx = x + 118 + i * 8;
            rectfill(fx + 1, y - 1, 3, 2, 0xC0B8A8FF);
            circfill(fx + 2, y + 4, 3, 0xD03848FF);
            pset(fx + 1, y + 3, 0xFFC0C0FF);
        }
        gem(x + 121, y + 14, 3, GOLD, true);
        small(&h.coins.to_string(), x + 127, y + 11, GOLD);
    }

    fn songs(&self, r: &Run) {
        let n = r.hero.songs as i32;
        let x0 = W / 2 - n * 9 + 9;
        for i in 0..n {
            let s = SONGS[i as usize];
            let on = r.song == i as usize;
            let can = r.hero.breath >= s.cost();
            let rgb = if can { song_rgb(s) } else { 0x504C60 };
            gem(x0 + i * 18, H - 15, if on { 8 } else { 6 }, rgb, on || can && r.sung == 0);
            let c = if on && can { 0x000000 } else { PAPER };
            font(FONT_MICRO, 1);
            text_centered(&(i + 1).to_string(), x0 + i * 18 + 1, H - 17, hex(c));
        }
        let s = SONGS[r.song.min(r.hero.songs - 1)];
        small_mid(&format!("{} {:.0}", s.name(), s.cost()), W / 2, H - 33, song_rgb(s));
    }

    /// Which way things lie, along the top.
    fn compass(&self, r: &Run) {
        let (x, y, w) = (W / 2, 10, 84);
        rectfill(x - w, y - 5, w * 2, 11, 0x00000070);
        let mark = |p: V3, rgb: u32, full: bool, size: i32| {
            let d = p - r.me.p;
            let a = turn_to(r.yaw, d.yaw());
            let k = (a / 1.2).clamp(-1.0, 1.0);
            let near = d.flat().len();
            gem(x + (k * (w - 6) as f32) as i32, y, if near < 40.0 { size + 1 } else { size }, if k.abs() >= 1.0 { mix(rgb, 0, 0.45) } else { rgb }, full);
        };
        let lamp = r.theme().lamp;
        for &(t, p, used) in &r.things {
            match t {
                Thing::Chime(_) if !used => mark(p, lamp, true, 3),
                Thing::Stairs if r.won => mark(p, GOLD, true, 3),
                _ => {}
            }
        }
        if r.chimes_left() == 0 && !r.won && r.boss.is_none() {
            mark(r.gate_at, 0xFF7060, true, 3);
        }
        for i in 0..CHIMES as i32 {
            gem(x - 10 + i * 10, y + 11, 3, lamp, (i as usize) < CHIMES - r.chimes_left());
        }
    }

    /// The map: `size` on the screen for the whole floor, or what is near.
    fn chart(&mut self, r: &Run, x: i32, y: i32, size: i32, whole: bool) {
        const N: i32 = 96;
        let lamp = r.theme().lamp;
        for t in 0..LAYER {
            let c = if !r.known[t] {
                0
            } else if r.ground.top[t] == NONE {
                hex(mix(lamp, 0, 0.5))
            } else {
                let h = r.ground.top[t] as f32 - GROUND_F;
                hex(mix(0x34304A, lamp, (0.25 + h * 0.03).clamp(0.08, 0.7)))
            };
            self.map[t * 4..t * 4 + 4].copy_from_slice(&[(c >> 24) as u8, (c >> 16) as u8, (c >> 8) as u8, c as u8]);
        }
        let (mx, mz) = ((r.me.p.x * 0.5) as i32, (r.me.p.z * 0.5) as i32);
        let span = if whole { N } else { size };
        let (sx, sz) = if whole { (0, 0) } else { ((mx - span / 2).clamp(0, N - span), (mz - span / 2).clamp(0, N - span)) };
        let k = size / span;
        rectfill(x - 1, y - 1, size + 2, size + 2, 0x00000090);
        rect(x - 2, y - 2, size + 4, size + 4, with_alpha(hex(lamp), 90));
        Image::new(&self.map, 32, N, N).draw_ex(sx, sz, span, span, x, y, size, size, 0);
        let at = |p: V3| (x + ((p.x * 0.5) as i32 - sx) * k + k / 2, y + ((p.z * 0.5) as i32 - sz) * k + k / 2);
        let inside = |(px, py): (i32, i32)| px > x && py > y && px < x + size - 1 && py < y + size - 1;
        for &(t, p, used) in &r.things {
            let seen = r.known[crate::nav::tile(p)];
            let q = at(p);
            let (rgb, show) = match t {
                Thing::Chime(_) => (if used { DIM } else { lamp }, true),
                Thing::Stairs => (GOLD, r.won),
                Thing::Shop => (0x80D0FF, seen),
                Thing::Shrine => (0x80FFB0, seen && !used),
                Thing::Chest | Thing::Coffer => (0xD09050, seen && !used),
            };
            if show && inside(q) {
                gem(q.0, q.1, k + 1, rgb, !used);
            }
        }
        let g = at(r.gate_at);
        if inside(g) && !r.won {
            gem(g.0, g.1, k + 1, 0xFF7060, r.chimes_left() == 0);
        }
        let m = at(r.me.p);
        let d = V3::looking(r.yaw, 0.0);
        line(m.0, m.1, m.0 + (d.x * 5.0 * k as f32) as i32, m.1 + (d.z * 5.0 * k as f32) as i32, 0xFFFFFFFF);
        rectfill(m.0 - k / 2, m.1 - k / 2, k + 1, k + 1, 0xFFFFFFFF);
    }

    fn banner(&self) {
        let Some(b) = self.banners.first() else { return };
        let long = 110 + b.sub.len() as u32 * 3;
        let k = (b.age.min(14) * 18).min(long.saturating_sub(b.age) * 12).min(255) as u8;
        let c = |rgb: u32| with_alpha(hex(rgb), k);
        font(FONT_8X8, 2);
        let x = W / 2 - text_width(&b.head) / 2;
        text(&b.head, x + 2, 62, with_alpha(0, k / 2));
        text(&b.head, x, 60, c(b.rgb));
        font(FONT_MICRO, 1);
        text_centered(&b.sub, W / 2 + 1, 83, with_alpha(0, k));
        text_centered(&b.sub, W / 2, 82, c(PAPER));
    }

    /// What can be done right here.
    fn prompt(&mut self, r: &Run, scene: &Scene, mouse: bool) {
        let (act, scrap) = if mouse { ("E", "G") } else { ("Y+X", "Y+B") };
        if let Some(k) = r.faced() {
            if let Loot::Gear(it) = &r.drops[k].what {
                let old = r.hero.gear[it.kind.slot()].as_ref();
                let h = 34 + 8 * it.gifts.len().max(old.map_or(0, |o| o.gifts.len())) as i32;
                let y = H / 2 + 22;
                card(it, W / 2 + 14, y, h, &format!("{act}: WEAR   {scrap}: SELL FOR {}", it.price() / 4));
                match old {
                    Some(o) => card(o, W / 2 - 154, y, h, "WORN NOW"),
                    None => {
                        panel(W / 2 - 154, y, 140, h, DIM);
                        small("NOTHING WORN YET", W / 2 - 148, y + 6, DIM);
                    }
                }
                if let Some((x, y)) = scene.on_screen(r.drops[k].p + v3(0.0, 1.8, 0.0)) {
                    gem(x, y, 2, RANKS[it.rank as usize].1, true);
                }
                return;
            }
        }
        let Some(k) = r.beside() else { return };
        let s = match r.things[k].0 {
            Thing::Chest | Thing::Coffer => format!("{act}: OPEN"),
            Thing::Shrine => format!("{act}: PRAY. IT HEALS, AND GRANTS A BOON"),
            Thing::Stairs if r.n + 1 == FLOORS => format!("{act}: SING THE OCTAVE"),
            Thing::Stairs => format!("{act}: GO DOWN"),
            Thing::Shop => return self.shop(r, act),
            Thing::Chime(_) => return,
        };
        font(FONT_MICRO, 1);
        let w = text_width(&s) + 12;
        panel(W / 2 - w / 2, H / 2 + 28, w, 13, r.theme().lamp);
        small_mid(&s, W / 2, H / 2 + 32, PAPER);
    }

    fn shop(&mut self, r: &Run, act: &str) {
        self.cursor = self.cursor.min(r.shop.len().saturating_sub(1));
        let (x, w) = (W - 176, 166);
        let h = 30 + r.shop.iter().map(|s| 14 + if let Loot::Gear(i) = &s.0 { i.gifts.len() as i32 * 8 } else { 0 }).sum::<i32>();
        let mut y = H / 2 - h / 2;
        panel(x, y, w, h, 0x80D0FF);
        small("THE PEDLAR", x + 6, y + 5, 0x80D0FF);
        let c = r.hero.coins.to_string();
        small(&c, x + w - 8 - c.len() as i32 * SMALL, y + 5, GOLD);
        y += 17;
        for (k, (what, price)) in r.shop.iter().enumerate() {
            let on = k == self.cursor;
            let (name, rgb) = match what {
                Loot::Gear(i) => (format!("{} {}", i.name(), power(i)), RANKS[i.rank as usize].1),
                _ => ("FLASK".to_string(), 0xFF8080),
            };
            let tall = 12 + if let Loot::Gear(i) = what { i.gifts.len() as i32 * 8 } else { 0 };
            if on {
                rectfill(x + 2, y - 3, w - 4, tall, 0xFFFFFF18);
            }
            small(&format!("{} {name}", k + 1), x + 6, y, rgb);
            let p = price.to_string();
            small(&p, x + w - 8 - p.len() as i32 * SMALL, y, if *price > r.hero.coins { 0xE05050 } else { GOLD });
            if let Loot::Gear(i) = what {
                for (n, g) in i.gifts.iter().enumerate() {
                    small(&g.0.says(g.1), x + 14, y + 8 + n as i32 * 8, DIM);
                }
            }
            y += tall + 2;
        }
        small(&format!("WHEEL AND {act}, OR A NUMBER: BUY"), x + 6, y + 1, DIM);
    }

    pub fn choose(&self, r: &Run, offer: &[Boon; 3], age: u32) {
        rectfill(0, 0, W, H, 0x08060EA0);
        big(&format!("LEVEL {}", r.hero.level + 1 - r.owed.min(r.hero.level)), W / 2, 48, 2, GOLD);
        small_mid("TAKE ONE", W / 2, 72, PAPER);
        for (k, b) in offer.iter().enumerate() {
            let on = k == self.cursor;
            let x = boon_x(k);
            let y = 92 - if on { 4 } else { 0 } + (12u32.saturating_sub(age.saturating_sub(k as u32 * 4)) * 3) as i32;
            let rgb = [0xFF7868, 0x88E070, 0x78B0FF, 0xD8B890, 0x60D0E8, 0xC8C0B0, 0xD09060, 0xE04060, 0xB8F0B0, 0xE0A0FF, 0xFFE070, 0xFF90A0][*b as usize];
            panel(x, y, 124, 86, if on { 0xFFFFFF } else { rgb });
            gem(x + 62, y + 20, 10, rgb, true);
            small_mid(b.name(), x + 62, y + 38, if on { 0xFFFFFF } else { rgb });
            for (n, l) in wrap(b.says(), 26).iter().enumerate() {
                small_mid(l, x + 62, y + 51 + n as i32 * 8, PAPER);
            }
            small_mid(&(k + 1).to_string(), x + 62, y + 76, DIM);
        }
        small_mid("A NUMBER, OR LEFT / RIGHT AND STRIKE", W / 2, 196, DIM);
    }

    pub fn dead(&self, r: &Run, t: u32) {
        let k = (t * 3).min(190) as u8;
        rectfill(0, 0, W, H, rgba(20, 4, 10, k));
        if t > 40 {
            big("SILENCE", W / 2, 92, 4, 0xE04858);
            small_mid(&format!("FLOOR {}, LEVEL {}. A THIRD OF YOUR COINS IS GONE, THE REST IS STILL YOURS", r.n + 1, r.hero.level), W / 2, 136, PAPER);
        }
        if t > 80 {
            small_mid("STRIKE TO START THE FLOOR AGAIN", W / 2, 154, DIM);
        }
    }

    pub fn curtain(&self, k: f32) {
        rectfill(0, 0, W, H, rgba(6, 4, 10, (k.clamp(0.0, 1.0) * 255.0) as u8));
    }

    pub fn title(&self, tick: u32, wins: u32, items: &[String], hover: usize) {
        gradient(0, 0, W, H, 0x0A0614F0, 0x0A061450, true);
        for (k, c) in "OCTAVE".chars().enumerate() {
            let y = 36 + ((tick as f32 * 0.03 + k as f32 * 0.7).sin() * 3.0) as i32;
            big(&c.to_string(), W / 2 - 125 + k as i32 * 50, y, 6, THEMES[k].lamp);
        }
        small_mid("SEVEN FLOORS, SEVEN STOLEN NOTES", W / 2, 96, PAPER);
        for (k, t) in THEMES.iter().enumerate() {
            let y = 112 - ((tick as f32 * 0.05 - k as f32 * 0.8).sin() * 3.0).max(0.0) as i32;
            gem(W / 2 - 60 + k as i32 * 20, y, 5, t.lamp, wins > 0);
        }
        self.menu(items, hover, 132);
        if wins > 0 {
            small_mid(&format!("SUNG {wins} TIME{}", if wins == 1 { "" } else { "S" }), W / 2, H - 12, GOLD);
        }
    }

    fn menu(&self, items: &[String], hover: usize, y: i32) {
        for (k, s) in items.iter().enumerate() {
            let y = y + k as i32 * MENU;
            if k == hover {
                rectfill(W / 2 - 120, y - 3, 240, 13, 0xFFFFFF20);
                gem(W / 2 - 112, y + 3, 3, GOLD, true);
            }
            font(FONT_8X8, 1);
            text_centered(s, W / 2 + 1, y + 1, 0x000000C0);
            text_centered(s, W / 2, y, hex(if k == hover { 0xFFFFFF } else { 0xA8A4B8 }));
        }
    }

    pub fn callings(&self, tick: u32, hover: usize) {
        rectfill(0, 0, W, H, 0x0A0614D0);
        big("WHO GOES DOWN?", W / 2, 30, 2, PAPER);
        for (k, c) in CALLINGS.iter().enumerate() {
            let on = k == hover;
            let x = calling_x(k);
            let rgb = [0x88A8E8, 0xE09058, 0x90D870, 0xD890F0][k];
            let y = CARDS_Y - if on { 4 } else { 0 };
            panel(x, y, 104, 130, if on { 0xFFFFFF } else { rgb });
            let bob = if on { ((tick as f32 * 0.1).sin() * 2.0) as i32 } else { 0 };
            picture(Hero::new(*c).weapon(), x + 52, y + 32 + bob, rgb);
            font(FONT_8X8, 1);
            text_centered(c.name(), x + 52, y + 60, hex(if on { 0xFFFFFF } else { rgb }));
            for (n, l) in wrap(c.says(), 22).iter().enumerate() {
                small_mid(l, x + 52, y + 74 + n as i32 * 8, PAPER);
            }
            let h = Hero::new(*c);
            for (n, (name, v, c)) in [("MIGHT", h.might, 0xFF7868), ("GRACE", h.grace, 0x88E070), ("WIT", h.wit, 0x78B0FF)].into_iter().enumerate() {
                let y = y + 102 + n as i32 * 8;
                small(name, x + 10, y, DIM);
                bar(x + 38, y + 1, 54, 3, v / 10.0, c);
            }
        }
        small_mid("LEFT / RIGHT AND STRIKE, OR CLICK. ESC GOES BACK", W / 2, 222, DIM);
    }

    pub fn pause(&mut self, r: &Run, items: &[String], hover: usize) {
        rectfill(0, 0, W, H, 0x08060EC0);
        big("PAUSED", W / 2, 14, 2, PAPER);
        self.menu(items, hover, 40);
        let y = 126;
        let h = &r.hero;
        panel(12, y, 224, H - y - 10, DIM);
        small(&format!("{}, LEVEL {}", h.calling.name(), h.level), 20, y + 7, GOLD);
        small(&format!("MIGHT {:.0}   GRACE {:.0}   WIT {:.0}", h.full_might(), h.full_grace(), h.full_wit()), 20, y + 17, PAPER);
        small(&format!("BLOW {:.0}, {:.1} A SECOND   {:.0}% HIT TWICE AS HARD", h.blow(), 60.0 / h.pace(), h.luck() * 100.0), 20, y + 27, PAPER);
        small(&format!("{:.0}% OF DAMAGE GETS THROUGH", h.through() * 100.0), 20, y + 37, PAPER);
        let boons: Vec<String> = BOONS.iter().filter(|&&b| h.boons[b as usize] > 0).map(|&b| format!("{} {}", b.name(), h.boons[b as usize])).collect();
        for (k, l) in wrap(&boons.join(", "), 50).iter().take(4).enumerate() {
            small(l, 20, y + 49 + k as i32 * 8, DIM);
        }
        let s = h.ticks / 60;
        small(&format!("{} SLAIN, {} CRUSHED   {} CELLS BROKEN", h.kills, h.crushed, h.broken), 20, y + 86, PAPER);
        small(&format!("{} DEATHS   {}:{:02}:{:02}", h.deaths, s / 3600, s / 60 % 60, s % 60), 20, y + 96, PAPER);
        let s = SONGS[r.song.min(h.songs - 1)];
        for (k, l) in wrap(&format!("{}: {}", s.name(), s.says()), 50).iter().enumerate() {
            small(l, 20, y + 112 + k as i32 * 8, song_rgb(s));
        }
        panel(244, y, 224, H - y - 10, DIM);
        let mut gy = y + 7;
        for (k, g) in h.gear.iter().enumerate() {
            match g {
                Some(i) => {
                    small(&format!("{} {}", i.name(), power(i)), 252, gy, RANKS[i.rank as usize].1);
                    for g in &i.gifts {
                        gy += 8;
                        small(&g.0.says(g.1), 260, gy, DIM);
                    }
                }
                None => {
                    small(["NO WEAPON", "NO MAIL", "NO CHARM"][k], 252, gy, DIM);
                }
            }
            gy += 13;
        }
    }

    pub fn map(&mut self, r: &Run) {
        rectfill(0, 0, W, H, 0x08060EC8);
        self.chart(r, W / 2 - 96, 40, 192, true);
        big(r.theme().name, W / 2, 14, 2, r.theme().lamp);
        let rows = [(r.theme().lamp, "CHIME"), (0xFF7060, "GATE"), (0x80D0FF, "PEDLAR"), (0x80FFB0, "SHRINE"), (0xD09050, "CHEST"), (GOLD, "STAIRS")];
        for (k, (rgb, s)) in rows.iter().enumerate() {
            gem(24, 60 + k as i32 * 14, 4, *rgb, true);
            small(s, 34, 58 + k as i32 * 14, PAPER);
        }
        let hidden = r.rooms.iter().filter(|h| h.what == Use::Secret && !r.known[crate::nav::tile(h.middle())]).count();
        if hidden > 0 {
            small("SOMETHING HERE", W - 120, 58, DIM);
            small("IS WALLED UP", W - 120, 66, DIM);
        }
        small_mid("TAB: BACK", W / 2, H - 20, DIM);
    }

    pub fn victory(&self, r: &Run, t: u32) {
        rectfill(0, 0, W, H, rgba(16, 10, 30, (t * 2).min(150) as u8));
        // The scale goes up like a stair.
        for k in 0..8usize {
            if t as usize > 40 + k * 12 {
                let rgb = if k < 7 { THEMES[k].lamp } else { 0xFFFFFF };
                let y = 118 - k as i32 * 9 + ((t as f32 * 0.05 + k as f32).sin() * 2.0) as i32;
                gem(W / 2 - 105 + k as i32 * 30, y, 8, rgb, true);
                small_mid(["DO", "RE", "MI", "FA", "SOL", "LA", "TI", "DO"][k], W / 2 - 105 + k as i32 * 30, y + 12, rgb);
            }
        }
        if t > 150 {
            big("THE OCTAVE IS WHOLE", W / 2, 148, 2, GOLD);
            let h = &r.hero;
            let s = h.ticks / 60;
            small_mid(&format!("{} OF LEVEL {}, IN {}:{:02}:{:02}", h.calling.name(), h.level, s / 3600, s / 60 % 60, s % 60), W / 2, 176, PAPER);
            small_mid(&format!("{} SLAIN, {} OF THEM CRUSHED. {} CELLS BROKEN. {} DEATHS", h.kills, h.crushed, h.broken, h.deaths), W / 2, 188, PAPER);
        }
        if t > 210 {
            small_mid("STRIKE TO GO UP INTO THE LIGHT", W / 2, 210, DIM);
        }
    }

    pub fn hint(&self, s: &str) {
        font(FONT_MICRO, 1);
        let w = text_width(s) + 12;
        rectfill(W / 2 - w / 2, H - 56, w, 12, 0x000000A0);
        small_mid(s, W / 2, H - 53, 0xFFF0C0);
    }
}

/// How far apart the lines of a menu are.
pub const MENU: i32 = 14;
pub const CARDS_Y: i32 = 66;

pub fn boon_x(k: usize) -> i32 {
    W / 2 - 196 + k as i32 * 134
}

pub fn calling_x(k: usize) -> i32 {
    W / 2 - 227 + k as i32 * 116
}

pub fn pause_items(s: &Settings) -> Vec<String> {
    vec![
        "GO ON".into(),
        format!("MOUSE SPEED < {:.1} >", s.speed),
        format!("MOUSE UP LOOKS {}", if s.upside { "DOWN" } else { "UP" }),
        format!("MUSIC {}", if s.music { "ON" } else { "OFF" }),
        "START THE FLOOR AGAIN".into(),
        "QUIT. THE FLOOR STARTS OVER".into(),
    ]
}

fn power(i: &Item) -> String {
    match i.kind {
        Kind_::Charm => String::new(),
        Kind_::Armour => format!("-{:.0}%", i.power()),
        k => format!("{:.0} x {:.1}", i.power(), 60.0 / make(k).pace),
    }
}

use crate::items::Kind as Kind_;

fn card(i: &Item, x: i32, y: i32, h: i32, foot: &str) {
    let rgb = RANKS[i.rank as usize].1;
    panel(x, y, 140, h, rgb);
    small(&i.name(), x + 6, y + 5, rgb);
    small(&power(i), x + 6, y + 13, PAPER);
    for (k, g) in i.gifts.iter().enumerate() {
        small(&g.0.says(g.1), x + 6, y + 22 + k as i32 * 8, PAPER);
    }
    small(foot, x + 6, y + h - 9, DIM);
}

/// A weapon, drawn large with a few lines.
fn picture(k: Kind_, x: i32, y: i32, rgb: u32) {
    let c = hex(rgb);
    let l = hex(mix(rgb, 0xFFFFFF, 0.5));
    let w = hex(0x9A7048);
    match k {
        Kind_::Sword => {
            polyfill(&[[x + 14, y - 22], [x + 18, y - 18], [x - 5, y + 9], [x - 9, y + 5]], c);
            line(x + 16, y - 20, x - 7, y + 7, l);
            line(x - 14, y + 2, x - 2, y + 14, l);
            line(x - 9, y + 9, x - 17, y + 17, w);
            line(x - 8, y + 10, x - 16, y + 18, w);
        }
        Kind_::Maul => {
            for d in 0..3 {
                line(x - 16 + d, y + 18, x + 8 + d, y - 8, w);
            }
            polyfill(&[[x - 4, y - 14], [x + 8, y - 24], [x + 22, y - 6], [x + 10, y + 4]], c);
            line(x - 4, y - 14, x + 8, y - 24, l);
        }
        Kind_::Bow => {
            for d in 0..3 {
                let mut p = (x - 12, y - 22);
                for i in 1..=12 {
                    let a = i as f32 / 12.0 * std::f32::consts::PI;
                    let q = (x - 12 + (a.sin() * 22.0) as i32 + d, y - 22 + i * 44 / 12);
                    line(p.0, p.1, q.0, q.1, w);
                    p = q;
                }
            }
            line(x - 12, y - 22, x - 12, y + 22, l);
            line(x - 14, y, x + 18, y, c);
            trifill(x + 18, y - 3, x + 24, y, x + 18, y + 3, c);
        }
        _ => {
            for d in 0..3 {
                line(x + d, y + 22, x + d, y + 4, w);
                line(x - 9 + d, y - 22, x - 9 + d, y - 2, c);
                line(x + 9 + d, y - 22, x + 9 + d, y - 2, c);
                line(x - 9, y - 2 + d, x, y + 5 + d, c);
                line(x + 11, y - 2 + d, x + 2, y + 5 + d, c);
            }
            line(x - 9, y - 22, x - 9, y - 2, l);
            line(x + 9, y - 22, x + 9, y - 2, l);
        }
    }
}
