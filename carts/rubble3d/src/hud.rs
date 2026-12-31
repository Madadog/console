//! What lies over the picture: bars, the map, cards, words and menus.

use crate::arms::*;
use crate::art::mix;
use crate::foes::Kind;
use crate::cells::{NX, NZ};
use crate::dens::Twist;
use crate::gen::{Ground, Mark, Room, FLOORS, LAST};
use crate::maths::*;
use crate::player::Act;
use crate::atlas::{land, title};
use crate::run::*;
use crate::save::Kept;
use crate::scene::{Scene, H, W};
use crate::specials::NUMERALS;
use crate::relics::RELICS;
use crate::stalls::*;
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
    rectfill(x, y, w, h, 0x14101CD8);
    rect(x, y, w, h, 0xF4ECDC60);
}
fn bar(x: i32, y: i32, w: i32, h: i32, k: f32, rgb: u32) {
    rectfill(x - 1, y - 1, w + 2, h + 2, 0x000000A0);
    let n = (w as f32 * k.clamp(0.0, 1.0)) as i32;
    if n > 0 {
        gradient(x, y, n, h, hex(mix(rgb, 0xFFFFFF, 0.3)), hex(mix(rgb, 0, 0.2)), true);
    }
}
/// Words that don't fit in one line, in the middle of `x`.
fn lines(s: &str, x: i32, y: i32, wide: i32, rgb: u32) -> i32 {
    font(FONT_MICRO, 1);
    let mut y = y;
    let mut line = String::new();
    for word in s.split(' ') {
        let more = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if text_width(&more) > wide && !line.is_empty() {
            small_mid(&line, x, y, rgb);
            y += 9;
            line = word.to_string();
        } else {
            line = more;
        }
    }
    small_mid(&line, x, y, rgb);
    y + 9
}

pub fn clock(ticks: u32) -> String {
    format!("{}:{:02}", ticks / 3600, ticks / 60 % 60)
}

/// The colour of a boon, by what it is good for.
fn tint(b: Boon) -> u32 {
    match b {
        Boon::Vigor | Boon::Leech | Boon::Regrowth | Boon::SecondWind | Boon::Ghost => 0x70D880,
        Boon::Armour | Boon::Ward | Boon::Thorns => 0x80B8E8,
        Boon::Swift | Boon::Feather | Boon::Focus | Boon::Dash | Boon::Riposte | Boon::Diver => 0xE8E080,
        Boon::FireHeart | Boon::Sapper => 0xFF9050,
        Boon::Gilt | Boon::Luck | Boon::Pockets | Boon::Scholar => 0xFFD060,
        Boon::Blight => 0xA8E060,
        _ => 0xE88080,
    }
}
pub fn tint_mod(m: Mod) -> u32 {
    match m {
        Mod::Flaming | Mod::Blasting => 0xFF9050,
        Mod::Frost | Mod::Shatter => 0x90E0FF,
        Mod::Venom | Mod::Caustic => 0xA8E060,
        Mod::Storm => 0xF0F080,
        Mod::Serrated | Mod::Berserk | Mod::Drinker => 0xF06060,
        Mod::Echo | Mod::Reaper | Mod::Magnet => 0xC8A0FF,
        Mod::Gilded => 0xFFD060,
        _ => 0xD8E0E8,
    }
}
pub fn tint_tool(t: Tool) -> u32 {
    match t {
        Tool::Bomb => 0xE07050,
        Tool::Grapple => 0xC0C8D8,
        Tool::OilFlask => 0xB08850,
        Tool::FrostFlask => 0x90E0FF,
        Tool::AcidVial => 0xA0F040,
        Tool::Planks => 0xD0A060,
        Tool::Drill => 0xE8C060,
        Tool::Blink => 0xC0A0FF,
        Tool::Rift => 0xA060FF,
        Tool::Decoy => 0xE0A0C0,
    }
}

struct Banner {
    s: String,
    rgb: u32,
    t: u32,
    big: bool,
}

pub struct Hud {
    banners: Vec<Banner>,
    health: f32,
    boss: f32,
    empty: u32,
    /// The card that is pointed at.
    pub chosen: usize,
}

impl Hud {
    pub fn new() -> Hud {
        Hud { banners: Vec::new(), health: 60.0, boss: 1.0, empty: 0, chosen: 0 }
    }

    pub fn clear(&mut self) {
        self.banners.clear();
        self.boss = 1.0;
    }

    pub fn say(&mut self, s: &str, rgb: u32, big: bool) {
        self.banners.retain(|b| b.big != big);
        self.banners.push(Banner { s: s.into(), rgb, t: 0, big });
    }

    pub fn tick(&mut self, r: &Run) {
        self.empty = self.empty.saturating_sub(1);
        self.health += (r.hero.hp - self.health) * 0.08;
        if let Some(b) = r.boss() {
            self.boss += (b.hp / b.most - self.boss) * 0.06;
        }
        for b in &mut self.banners {
            b.t += 1;
        }
        self.banners.retain(|b| b.t < 130);
    }

    pub fn cue(&mut self, c: &Cue) {
        match *c {
            Cue::Got(s) => self.say(s, GOLD, false),
            Cue::Tier(s) => self.say(s, 0x90D8F0, false),
            Cue::Level => self.say("LEVEL UP", GOLD, true),
            Cue::Roar(_, k) if self.boss > 0.99 => self.say(k.kit().name, 0xFFB060, true),
            Cue::Unsealed => self.say("THE WAY DOWN IS OPEN", 0xC890FF, true),
            Cue::Not => self.empty = 24,
            Cue::Say(s) => self.say(s, 0xE8D8B0, false),
            _ => {}
        }
    }

    fn banner(&self) {
        for b in &self.banners {
            if b.t > 105 && b.t % 4 < 2 {
                continue;
            }
            if b.big {
                let pop = if b.t < 6 { 3 } else { 2 };
                big(&b.s, W / 2, 58 - pop * 2, pop, b.rgb);
            } else {
                small_mid(&b.s, W / 2, 84, b.rgb);
            }
        }
    }

    pub fn play(&mut self, r: &Run, scene: &Scene, tick: u32, map: bool) {
        let most = r.hero.most();
        let part = r.hero.hp / most;
        if r.arm.flash > 0 || part < 0.3 {
            let a = if r.arm.flash > 0 { r.arm.flash * 8 } else { 26 + ((tick as f32 * 0.12).sin() * 14.0) as u32 };
            let c = 0xE0201000;
            gradient(0, 0, W, 34, c | a, c, true);
            gradient(0, 0, 44, H, c | a, c, false);
            gradient(0, H - 34, W, 34, c, c | a, true);
            gradient(W - 44, 0, 44, H, c, c | a, false);
        }
        for p in &scene.pops {
            if let Some((x, y)) = scene.on_screen(p.p) {
                let s = format!("{:.0}", p.n.max(1.0));
                if p.twice {
                    big(&s, x, y - 4, 1, GOLD);
                } else {
                    small_mid(&s, x, y, if p.t < 6 { 0xFFFFFF } else { 0xF0E0C0 });
                }
            }
        }
        self.over_foes(r, scene);
        self.way(r, scene, tick);
        self.cross(r);
        // -------------------------------------------------------- health and such
        let (x, y) = (10, H - 24);
        bar(x, y, 130, 8, self.health / most, 0x802018);
        let c = if part < 0.3 { RED } else { 0xE85850 };
        let n = (130.0 * part.clamp(0.0, 1.0)) as i32;
        gradient(x, y, n, 8, hex(mix(c, 0xFFFFFF, 0.3)), hex(mix(c, 0, 0.2)), true);
        small(&format!("{:.0}", r.hero.hp.ceil()), x + 134, y + 1, PAPER);
        bar(x, y + 12, 130, 3, r.hero.xp / need(r.hero.level), 0x60A8F0);
        small(&format!("LEVEL {}", r.hero.level), x, y - 10, PAPER);
        if r.hero.owed > 0 && r.cards.is_none() {
            let c = if tick % 40 < 28 { GOLD } else { PAPER };
            small(&format!("E: CHOOSE A BOON{}", if r.hero.owed > 1 { format!(" ({})", r.hero.owed) } else { String::new() }), x + 42, y - 10, c);
        }
        // What ails one, in a word each.
        let mut at = x;
        for (n, name, rgb) in [
            (r.arm.burn, "BURNING", 0xFF9040), (r.arm.chill, "CHILLED", 0x90D0FF), (r.arm.frozen, "FROZEN", 0xC0F0FF), (r.arm.poison, "POISONED", 0xB0E050),
            (r.arm.bleed, "BLEEDING", 0xFF6070), (r.arm.web, "WEBBED", 0xE8E8F0),
        ] {
            if n > 0 {
                at += small(name, at, y - 20, rgb) + 6;
            }
        }
        if r.hero.gold > 0 || r.depth != 1 {
            rectfill(x + 134, y + 11, 4, 5, hex(GOLD));
            rectfill(x + 135, y + 12, 1, 3, 0xFFF0B0FF);
            small(&format!("{}", r.hero.gold), x + 141, y + 11, GOLD);
        }
        // Special, dodge and the tool in hand.
        let x = W - 100;
        let k = 1.0 - r.arm.cool as f32 / r.hero.cooldown().max(1) as f32;
        let name = r.hero.class.stats().special.split(':').next().unwrap_or("");
        let rgb = if r.hero.class == Class::Staff { r.hero.element.rgb() } else { 0x90D8F0 };
        let end = small(name, x, H - 34, if k >= 1.0 { PAPER } else { DIM });
        small(NUMERALS[r.hero.tier()], end + 4, H - 34, GOLD);
        if r.arm.lesson.is_on() && r.hero.tier() > 0 {
            small_right(r.hero.class.tier_text(r.hero.tier()).1, W - 10, H - 45, if r.arm.lesson.is_news() { GOLD } else { DIM });
        }
        if r.hero.class == Class::Staff {
            small_right(r.hero.element.name(), W - 10, H - 34, rgb);
        }
        bar(x, H - 25, 90, 4, k, if k >= 1.0 { rgb } else { mix(rgb, 0x404048, 0.5) });
        bar(x, H - 18, 90, 2, 1.0 - r.arm.rest as f32 / 42.0, 0xC8C0B0);
        let flash = self.empty > 0 && self.empty % 8 < 4;
        match r.hero.tools.first() {
            Some(&(t, n)) => {
                let wait = r.arm.tool_wait > 0;
                let end = small(t.text().0, x, H - 13, if flash { RED } else if wait { DIM } else { tint_tool(t) });
                if t != Tool::Grapple {
                    for k in 0..n.min(8) as i32 {
                        rectfill(end + 4 + k * 4, H - 12, 2, 5, hex(tint_tool(t)));
                    }
                }
                if r.hero.tools.len() > 1 {
                    small_right(&format!("R: +{}", r.hero.tools.len() - 1), W - 10, H - 13, DIM);
                }
            }
            None => {
                small("NO TOOLS", x, H - 13, if flash { RED } else { DIM });
            }
        }
        small(&if r.above() { format!("{}, {}", r.title(), crate::outside::when(r.hero.time)) } else { format!("{}  {}", r.depth, r.title()) }, 8, 8, PAPER);
        if r.layer.twist != Twist::Plain {
            small(r.layer.twist.text().0, 8, 16, 0xC890FF);
        }
        if let Some(b) = r.boss() {
            small_mid(b.kit().name, W / 2, 10, 0xFFB060);
            bar(W / 2 - 110, 20, 220, 6, self.boss, 0x802018);
            let n = (220.0 * (b.hp / b.most).clamp(0.0, 1.0)) as i32;
            gradient(W / 2 - 110, 20, n, 6, 0xFFB070FF, 0xC04830FF, true);
            for k in [1, 2] {
                rectfill(W / 2 - 110 + 220 * k / 3, 20, 1, 6, 0x000000A0);
            }
        }
        // Whoever is talking has said how to answer.
        if let Some(u) = r.reach().filter(|_| r.phase == Phase::Play && r.fallen().is_none()).filter(|u| !matches!(u, Use::Folk(k) if r.folk.said.as_ref().is_some_and(|s| s.who == *k))) {
            let s = match u {
                Use::Folk(k) => format!("E: TALK TO {}", crate::folk::NAMES[k]),
                Use::Chest(_) => "E: OPEN".to_string(),
                Use::Spring => "E: DRINK".to_string(),
                Use::Stall(k) if r.stalls[k].kind == StallKind::Waystone && !r.lit => "E: WAKE THE WAYSTONE".into(),
                Use::Stall(k) => format!("{}. E: {}", r.stalls[k].kind.text().0, r.stalls[k].kind.text().1),
            };
            small_mid(&s, W / 2, H / 2 + 34, if tick % 40 < 28 { GOLD } else { PAPER });
        }
        if map {
            self.map(r, W - 74, 8, 8, tick);
        }
        if let Some(s) = &r.folk.said {
            self.speech(s);
        }
        if let Some((j, t)) = r.folk.news.filter(|n| n.1 < 260 && r.folk.said.is_none()) {
            small_mid(&j.brief(), W / 2, 94, if j.is_done() { GOLD } else if t < 20 { 0xFFFFFF } else { 0xD8C8A0 });
        }
        self.banner();
        if let Some(cards) = &r.cards {
            self.cards(r, cards, tick);
        }
    }

    fn cross(&self, r: &Run) {
        let (cx, cy) = (W / 2, H / 2);
        let on = r.aim().1.is_some();
        let c = if on { 0xFF9070F0 } else { 0xFFFFFFC0 };
        let far = if r.hero.class == Class::Bow && r.arm.draw > 0.0 { 9 - (r.arm.draw * 6.0) as i32 } else if r.arm.act == Act::Ready { 3 } else { 5 };
        for (x, y, w, h) in [(cx - far - 2, cy, 3, 1), (cx + far, cy, 3, 1), (cx, cy - far - 2, 1, 3), (cx, cy + far, 1, 3)] {
            rectfill(x, y, w, h, c);
        }
        rectfill(cx, cy, 1, 1, c);
        if r.hero.class == Class::Bow && r.arm.draw >= 1.0 {
            rect(cx - 6, cy - 6, 13, 13, 0xFFE080B0);
        }
    }

    fn over_foes(&self, r: &Run, scene: &Scene) {
        for f in &r.foes {
            let mark = f.elite.is_some() || f.great;
            if !f.awake || f.hp >= f.most && !mark || f.kind.boss() || f.kind.thing() || f.hidden() || f.faint() < 100 || (f.a.p - r.me.p).len() > 110.0 {
                continue;
            }
            if let Some((x, y)) = scene.on_screen(f.a.p + V3::UP * (f.a.h + 4.0)) {
                if mark {
                    let (name, rgb) = match f.elite {
                        Some(e) => (format!("{} {}", e.text().0, f.kit().name), e.text().1),
                        None => (f.kit().name.to_string(), 0xFFC860),
                    };
                    if r.site.w.sees(r.head(), f.a.mid()) {
                        small_mid(&name, x, y - 9, rgb);
                    } else {
                        continue;
                    }
                }
                rectfill(x - 9, y, 18, 3, 0x000000A0);
                rectfill(x - 8, y + 1, (16.0 * f.hp / f.most).ceil() as i32, 1, if f.kind == Kind::Guard { 0xA0B8D8FF } else { 0xFF6050FF });
            }
        }
    }

    /// What someone in the village says.
    fn speech(&self, s: &crate::folk::Said) {
        let mut lines = vec![String::new()];
        for w in s.text.split(' ') {
            let l = lines.last_mut().unwrap();
            if l.len() + w.len() > 55 {
                lines.push(w.to_string());
            } else {
                if !l.is_empty() {
                    l.push(' ');
                }
                l.push_str(w);
            }
        }
        let (w, h) = (236, 18 + lines.len() as i32 * 9);
        let (x, y) = ((W - w) / 2, H - 46 - h);
        rectfill(x, y, w, h, 0x16121EE0);
        rectfill(x, y, w, 1, 0xC8A868FF);
        rectfill(x, y + h - 1, w, 1, 0x6A5838FF);
        small(crate::folk::NAMES[s.who], x + 8, y + 5, GOLD);
        // Letter by letter, but not for long.
        let mut left = s.t as usize * 2;
        for (i, l) in lines.iter().enumerate() {
            let n = left.min(l.len());
            left -= n;
            small(&l[..n], x + 8, y + 14 + i as i32 * 9, PAPER);
        }
        if s.deal.is_some() {
            small_right("E: YES    WALK AWAY: NO", x + w - 8, y + 5, GOLD);
        }
    }

    /// Where the way down is.
    fn way(&self, r: &Run, scene: &Scene, tick: u32) {
        let to = r.layer.exit + V3::UP * 6.0;
        if r.phase != Phase::Play || (to - r.me.p).flat().len() < 16.0 {
            return;
        }
        let (rgb, s) = if r.sealed { (0xC890FF, "SEALED") } else { (GOLD, "DOWN") };
        let bob = ((tick as f32 * 0.1).sin() * 2.0) as i32;
        let at = scene.on_screen(to).filter(|p| (20..W - 20).contains(&p.0) && (40..H - 50).contains(&p.1));
        match at {
            Some((x, y)) => {
                polyfill(&[[x - 4, y - 5 + bob], [x + 4, y - 5 + bob], [x, y + bob]], hexa(rgb, 200));
                small_mid(&format!("{s} {:.0}", (to - r.me.p).len() / 7.0), x, y - 14 + bob, rgb);
            }
            None => {
                let right = turn_to(r.yaw, (to - r.me.p).yaw()) > 0.0;
                let x = if right { W - 12 } else { 12 };
                let w = if right { 6 } else { -6 };
                polyfill(&[[x, H / 2 - 5], [x + w, H / 2], [x, H / 2 + 5]], hexa(rgb, 200));
                if right { small_right(s, x - 4, H / 2 - 3, rgb) } else { small(s, x + 5, H / 2 - 3, rgb); }
            }
        }
    }

    /// Both storeys, the one the player is on brighter.
    fn map(&self, r: &Run, x: i32, y: i32, cell: i32, tick: u32) {
        if let Some(g) = &r.layer.ground {
            return self.land_map(r, g, x, y, cell, tick);
        }
        let up = r.me.p.y > FLOORS[1] as f32 - 8.0;
        let k = cell as f32 * 4.0 / NX as f32;
        let to = |p: V3| (x + (p.x * k) as i32, y + (p.z * k) as i32);
        let (wide, tall) = ((NX as f32 * k) as i32, (NZ as f32 * k) as i32);
        rectfill(x - 3, y - 3, wide + 6, tall + 6, 0x14101CA0);
        for (now, storey) in [(false, !up), (true, up)] {
            for p in r.layer.rooms.iter().filter(|p| (p.f > 100) == storey) {
                let (a, b) = (to(v3((p.cx - p.hx) as f32, 0.0, (p.cz - p.hz) as f32)), to(v3((p.cx + p.hx) as f32, 0.0, (p.cz + p.hz) as f32)));
                let rgb = if p.kind == Room::Shrine && !r.drunk { 0x409070 } else { 0x686078 };
                if now {
                    rectfill(a.0, a.1, b.0 - a.0, b.1 - a.1, hex(rgb));
                } else {
                    rect(a.0, a.1, b.0 - a.0, b.1 - a.1, 0x50486060);
                }
            }
            if now {
                for &(a, b) in &r.layer.ways {
                    let (Some(a), Some(b)) = (r.layer.rooms.get(a), r.layer.rooms.get(b)) else { continue };
                    if (a.f > 100) == storey || (b.f > 100) == storey {
                        let (a, b) = (to(a.mid()), to(b.mid()));
                        line(a.0, a.1, b.0, b.1, 0x686078FF);
                    }
                }
            }
        }
        for (p, open) in &r.chests {
            if !open && (p.y > FLOORS[1] as f32 - 8.0) == up {
                let (x, y) = to(*p);
                rectfill(x - 1, y - 1, 2, 2, hex(GOLD));
            }
        }
        for s in r.stalls.iter().filter(|s| !s.used && (s.p.y > FLOORS[1] as f32 - 8.0) == up) {
            let (x, y) = to(s.p);
            rectfill(x - 1, y - 1, 3, 3, hex(s.kind.rgb()));
        }
        if !up || tick % 60 < 30 {
            let (x, y) = to(r.layer.exit);
            circ(x, y, 3, if r.sealed { 0xC890FFFF } else { 0xFFFFFFFF });
        }
        others(r, |p| ((p.y > FLOORS[1] as f32 - 8.0) == up).then(|| to(p)));
        let (mx, my) = to(r.me.p);
        let d = V3::looking(r.yaw, 0.0);
        let at = |a: V3| [mx + a.x.round() as i32, my + a.z.round() as i32];
        let s = v3(-d.z, 0.0, d.x);
        polyfill(&[at(d * 5.0), at(s * 2.5 - d * 2.0), at(s * -2.5 - d * 2.0)], hex(PAPER));
        small_mid(if up { "UPPER FLOOR" } else { "LOWER FLOOR" }, x + wide / 2, y + tall + 5, DIM);
    }

    /// The land from above, with what there is on it.
    fn land_map(&self, r: &Run, g: &Ground, x: i32, y: i32, cell: i32, tick: u32) {
        let k = cell as f32 * 4.0 / NX as f32;
        let to = |a: f32, b: f32| (x + (a * k) as i32, y + (b * k) as i32);
        let (wide, tall) = to(NX as f32, NZ as f32);
        rectfill(x - 3, y - 3, wide - x + 6, tall - y + 6, 0x14101CA0);
        let soil = g.tint(NX as f32 * 0.5);
        rectfill(x, y, wide - x, tall - y, hex(mix(crate::light::colour(v3(soil[0], soil[1], soil[2]), 0) >> 8, 0x201820, 0.45)));
        for [a, b] in &g.paths {
            let (a, b) = (to(a.0, a.1), to(b.0, b.1));
            line(a.0, a.1, b.0, b.1, 0xC8B890A0);
        }
        for l in &g.lots {
            let (a, b) = to(l.x as f32, l.z as f32);
            match l.what {
                Mark::Mouth => circ(a, b, 3, 0xFFFFFFFF),
                Mark::Stone | Mark::Village => rectfill(a - 1, b - 1, 3, 3, hex(StallKind::Waystone.rgb())),
                Mark::Pool => {}
                _ => rectfill(a, b, 2, 2, 0xE8D8B0FF),
            }
        }
        for (p, open) in &r.chests {
            // Only those one could have seen.
            if !open && (*p - r.me.p).len() < 110.0 {
                let (a, b) = to(p.x, p.z);
                rectfill(a - 1, b - 1, 2, 2, hex(GOLD));
            }
        }
        for d in r.drops.iter().filter(|d| d.what == Loot::Keepsake) {
            // What one was sent for, as well as they could describe the place.
            let (a, b) = to(d.p.x, d.p.z);
            circ(a, b, 3, hex(if tick % 40 < 28 { GOLD } else { PAPER }));
        }
        others(r, |p| Some(to(p.x, p.z)));
        let (mx, my) = to(r.me.p.x, r.me.p.z);
        let d = V3::looking(r.yaw, 0.0);
        let at = |a: V3| [mx + a.x.round() as i32, my + a.z.round() as i32];
        let s = v3(-d.z, 0.0, d.x);
        polyfill(&[at(d * 5.0), at(s * 2.5 - d * 2.0), at(s * -2.5 - d * 2.0)], hex(PAPER));
        let here = g.lots.iter().find(|l| l.what != Mark::Pool && l.off(r.me.p.x, r.me.p.z) < l.half as f32 + 6.0);
        small_mid(here.map_or("OPEN COUNTRY", |l| l.what.name()), (x + wide) / 2, tall + 5, DIM);
    }

    /// Where one may go by waystone.
    pub fn travel(&self, r: &Run, items: &[String], hover: usize, tick: u32) {
        rectfill(0, 0, W, H, 0x100C18B8);
        big("WAYSTONE", W / 2, 14, 2, StallKind::Waystone.rgb());
        small_mid(&format!("{} GOLD", r.hero.gold), W / 2, 34, GOLD);
        let from = travel_from(items.len(), hover);
        menu(&items[from..items.len().min(from + TRAVEL)], hover - from, TRAVEL_TOP, tick);
        if items.len() > TRAVEL {
            small_mid(&format!("{} OF {}", hover + 1, items.len()), W / 2, H - 14, DIM);
        }
    }

    fn cards(&self, r: &Run, p: &Pick, tick: u32) {
        rectfill(0, 0, W, H, 0x100C1890);
        let (title, rgb) = match p.why {
            Why::Boon => ("CHOOSE A BOON", PAPER),
            Why::Stall(k) => (r.stalls[k].kind.text().0, r.stalls[k].kind.rgb()),
        };
        big(title, W / 2, 40, 2, rgb);
        for (i, c) in p.cards.iter().enumerate() {
            let (x, y, w, h) = boon_card(i);
            let mid = x + w / 2;
            let on = self.chosen == i;
            panel(x, y, w, h);
            if on {
                rect(x - 1, y - 1, w + 2, h + 2, hex(if tick % 30 < 20 { GOLD } else { PAPER }));
            }
            let Some(c) = c else {
                small_mid("SOLD", mid, y + h / 2, DIM);
                continue;
            };
            let class = r.hero.class;
            let (kind, rgb, (name, what), all, has, most) = match *c {
                Card::Boon(b) => (b.rank().0.name(), tint(b), b.text(), b.ladder(class), r.hero.boons[b as usize], b.rank().1),
                Card::Mod(m) => (m.rarity().name(), tint_mod(m), m.text(), m.ladder(class), r.hero.mods[m as usize], MOD_MAX),
                Card::Tool(t) => ("TOOL", tint_tool(t), t.text(), Vec::new(), 0, 0),
                Card::Relic(k) => ("RELIC", k.rgb(), k.text(), Vec::new(), 0, 0),
                Card::Draught => ("DRINK", 0x70FF90, ("DRAUGHT", "DRINK IT NOW"), Vec::new(), 0, 0),
            };
            rectfill(x + 1, y + 1, w - 2, 4, hex(rgb));
            small_mid(kind, mid, y + 8, match kind { "EPIC" => 0xD890FF, "RARE" => 0x80C0FF, _ => DIM });
            big(name, mid, y + 18, 1, rgb);
            lines(what, mid, y + 31, w - 12, PAPER);
            // What it comes to each time: gold is what one has, green what one would.
            for (n, rung) in all.iter().enumerate() {
                let mut at = small(rung.what, mid - rung.width() / 2, y + 62 + n as i32 * 10, DIM);
                for (k, s) in rung.row().enumerate() {
                    let c = if k + 1 == has as usize { GOLD } else if k == has as usize { 0x80F080 } else { 0x80788C };
                    at = small(s, at + crate::ladder::STEP, y + 62 + n as i32 * 10, c);
                }
            }
            match *c {
                Card::Tool(t) => {
                    let n = t.bundle() + if t == Tool::Grapple { 0 } else { r.hero.has(Boon::Pockets) as u32 };
                    small_mid(&if t == Tool::Grapple { "NEVER USED UP".to_string() } else { format!("{n} USES. YOU HAVE {}", r.hero.count(t)) }, mid, y + 66, GOLD);
                }
                Card::Draught => small_mid(&format!("HEALS {:.0}", crate::stalls::DRAUGHT.1), mid, y + 66, GOLD),
                _ => {
                    for k in 0..most as i32 {
                        let c = if k < has as i32 { rgb } else if k == has as i32 { 0x80F080 } else { 0x504858 };
                        rectfill(mid - most as i32 * 4 + k * 8, y + h - 24, 6, 3, hex(c));
                    }
                }
            }
            let can = r.can_pay(p.prices[i]) && (*c != Card::Draught || r.hero.hp < r.hero.most());
            let price = match p.prices[i] {
                _ if *c == Card::Draught && r.hero.hp >= r.hero.most() => "YOU ARE WELL".to_string(),
                Price::Free => String::new(),
                Price::Gold(n) => format!("{n} COINS"),
                Price::Blood(n) => format!("COSTS {n} HEALTH"),
                Price::Vigor(n) => format!("{n} LESS HEALTH FOR GOOD"),
                Price::Curse => format!("FOES HIT {:.0}% HARDER", crate::stalls::CURSE * 100.0),
            };
            small(&format!("{}", i + 1), x + 4, y + h - 12, DIM);
            small_mid(&price, mid + 2, y + h - 12, if can { GOLD } else { RED });
        }
        small_mid(&format!("YOU HAVE {} COINS", r.hero.gold), W / 2, 218, GOLD);
        small_mid("1, 2, 3 OR ARROWS AND ENTER. E: LATER. TIME STANDS STILL", W / 2, 230, DIM);
    }

    pub fn hint(&self, s: &str) {
        font(FONT_MICRO, 1);
        let w = text_width(s);
        rectfill(W / 2 - w / 2 - 6, H - 52, w + 12, 13, 0x14101CB0);
        small_mid(s, W / 2, H - 49, PAPER);
    }

    pub fn title(&self, tick: u32, items: &[String], hover: usize, kept: &Kept) {
        gradient(0, 0, W, 130, 0x100C18C0, 0x100C1800, true);
        gradient(0, 140, W, 130, 0x100C1800, 0x100C18D0, true);
        let word = "RUBBLE";
        for (i, c) in word.chars().enumerate() {
            let k = i as i32 - 3;
            let lean = ((tick as f32 * 0.02 + i as f32 * 0.7).sin() * 1.5) as i32;
            let (x, y) = (W / 2 + k * 42 + 21 - 34, 28 + lean + [0, 3, 1, 4, 0, 2][i]);
            block(x, y, c, mix(0xB05838, 0xE8A050, i as f32 / 5.0));
        }
        big("3D", W / 2 + 134, 36, 4, 0x90D8F0);
        small_mid("EVERYTHING BREAKS. DIG, BURN AND FLOOD YOUR WAY DOWN", W / 2, 84, PAPER);
        menu(items, hover, 150, tick);
        if kept.best > 0 {
            let won = if kept.wins > 0 { format!(". THE HOLLOW KING FELL {} TIME{}", kept.wins, if kept.wins == 1 { "" } else { "S" }) } else { String::new() };
            small_mid(&format!("DEEPEST LAYER: {}{won}", kept.best), W / 2, H - 26, GOLD);
        }
        small_mid("MOUSE OR ARROWS, CLICK OR ENTER", W / 2, H - 14, DIM);
    }

    pub fn classes(&self, hover: usize, tick: u32) {
        rectfill(0, 0, W, H, 0x100C18B0);
        big("WHO GOES DOWN?", W / 2, 20, 2, PAPER);
        for (i, c) in CLASSES.iter().enumerate() {
            let (x, y, w, h) = class_card(i);
            let s = c.stats();
            let on = i == hover;
            panel(x, y, w, h);
            if on {
                rectfill(x + 1, y + 1, w - 2, h - 2, 0xF4ECDC18);
                rect(x - 1, y - 1, w + 2, h + 2, hex(if tick % 30 < 20 { GOLD } else { PAPER }));
            }
            big(s.name, x + w / 2, y + 7, 1, if on { 0xFFFFFF } else { DIM });
            weapon(*c, x + 24, y + 34, if on { 1.0 } else { 0.55 });
            for (k, (v, most, rgb)) in [(s.hp, 95.0, 0xE85850), (s.speed - 40.0, 44.0, 0xE8E080), (s.damage / (s.windup + s.swing + s.recover) as f32, 0.75, 0xFFA060)].into_iter().enumerate() {
                small(["LIFE", "PACE", "HARM"][k], x + 48, y + 22 + k as i32 * 9, DIM);
                bar(x + 70, y + 24 + k as i32 * 9, w - 78, 2, v / most, rgb);
            }
        }
        let s = CLASSES[hover].stats();
        small_mid(s.blurb, W / 2, 228, PAPER);
        small_mid(s.special, W / 2, 240, GOLD);
        small_mid("ENTER OR CLICK TO GO DOWN, ESC TO GO BACK", W / 2, H - 14, DIM);
    }

    pub fn pause(&self, r: &Run, items: &[String], hover: usize, tick: u32) {
        rectfill(0, 0, W, H, 0x100C18B8);
        big("PAUSED", W / 2, 14, 2, PAPER);
        menu(items, hover, 40, tick);
        self.map(r, 14, 20, 9, tick);
        // What one has so far, and what it comes to.
        let mut y = 20;
        for b in BOONS {
            let n = r.hero.boons[b as usize];
            if n > 0 {
                small_right(b.text().0, W - 84, y, tint(b));
                small(&comes_to(&b.ladder(r.hero.class), n), W - 80, y, PAPER);
                y += 8;
            }
        }
        for m in MODS {
            let n = r.hero.mods[m as usize];
            if n > 0 {
                small_right(m.text().0, W - 84, y, tint_mod(m));
                small(&comes_to(&m.ladder(r.hero.class), n), W - 80, y, PAPER);
                y += 8;
            }
        }
        if r.hero.town.honed > 0 {
            small_right("BRAM'S EDGE", W - 84, y, 0xE8C060);
            small(&format!("+{:.0}%", r.hero.town.keen() * 100.0 - 100.0), W - 80, y, PAPER);
            y += 8;
        }
        for (k, j) in r.hero.town.jobs.iter().flatten().enumerate() {
            small(&j.brief(), 14, 146 + k as i32 * 8, if j.is_done() { GOLD } else { 0xD8C8A0 });
        }
        for k in RELICS.into_iter().filter(|&k| r.hero.owns(k)) {
            small_right(k.text().0, W - 84, y, k.rgb());
            small("RELIC", W - 80, y, PAPER);
            y += 8;
        }
        let tools: Vec<String> = r.hero.tools.iter().map(|&(t, n)| if t == Tool::Grapple { t.text().0.to_string() } else { format!("{n} {}", t.text().0) }).collect();
        small_mid(&tools.join(", "), W / 2, H - 24, 0xE07050);
        let keys = [
            ("W A S D, MOUSE", "RUN AND LOOK"), ("SPACE", "JUMP, OFF WALLS TOO"), ("SHIFT", "DODGE: NOTHING HITS YOU"),
            ("LEFT CLICK", r.hero.class.stats().blurb), ("RIGHT CLICK", r.hero.class.tiers()[r.hero.tier()]), ("F, R / E", "USE A TOOL, TAKE THE NEXT / OPEN, DRINK, CHOOSE"), ("V / TAB", "THROUGH YOUR OWN EYES / MAP"),
        ];
        for (i, (a, b)) in keys.iter().enumerate() {
            let y = 174 + i as i32 * 9;
            small_right(a, 150, y, GOLD);
            small(b, 160, y, PAPER);
        }
        small_mid(&format!("{}, LEVEL {}, {} KILLS, {}", r.hero.class.stats().name, r.hero.level, r.hero.kills, clock(r.hero.time)), W / 2, H - 14, DIM);
    }

    pub fn dead(&self, r: &Run, t: u32) {
        let k = (t as f32 / 60.0).min(1.0);
        rectfill(0, 0, W, H, 0x20080800 | (k * 130.0) as u32);
        if t > 40 {
            big("YOU ARE RUBBLE", W / 2, 84, 3, RED);
            small_mid(&if r.above() { format!("{} DID IT, IN {}", r.why, r.title()) } else { format!("{} DID IT, ON LAYER {}, {}", r.why, r.depth, r.title()) }, W / 2, 120, PAPER);
            small_mid(&format!("{}, LEVEL {}, {} KILLS, {}", r.hero.class.stats().name, r.hero.level, r.hero.kills, clock(r.hero.time)), W / 2, 132, DIM);
        }
        if t > 80 {
            small_mid("ENTER OR CLICK TO START AGAIN, ESC FOR THE TITLE", W / 2, 156, GOLD);
        }
    }

    pub fn won(&self, r: &Run, t: u32) {
        if t < 90 {
            return;
        }
        rectfill(0, 0, W, H, 0x100C1800 | ((t - 90).min(50) * 3));
        big("THE COURT IS EMPTY", W / 2, 62, 2, GOLD);
        small_mid("THE HOLLOW KING IS A HEAP OF BONES, AND ALL ABOVE HIM IS RUBBLE", W / 2, 92, PAPER);
        small_mid(&format!("{}, LEVEL {}, {} KILLS, {}", r.hero.class.stats().name, r.hero.level, r.hero.kills, clock(r.hero.time)), W / 2, 106, DIM);
        if t > 150 {
            small_mid("ENTER: LEAVE WITH THE CROWN", W / 2, 134, GOLD);
            small_mid(&format!("E: GO DEEPER. BELOW LAYER {LAST} IT NEVER ENDS"), W / 2, 146, 0xC890FF);
        }
    }

    pub fn curtain(&self, k: f32, depth: u32, seed: u32, tick: u32) {
        rectfill(0, 0, W, H, 0x0C0A1200 | (k.clamp(0.0, 1.0) * 255.0) as u32);
        if k > 0.6 {
            let name = title(depth, seed);
            if depth == 0 {
                big(&name, W / 2, H / 2 - 20, 3, PAPER);
                small_mid("UNDER THE OPEN SKY", W / 2, H / 2 + 8, GOLD);
            } else {
                big(&format!("LAYER {depth}"), W / 2, H / 2 - 24, 3, PAPER);
                small_mid(&if seed >> 24 == 0 { name } else { format!("{name}, UNDER {}", land(seed).name()) }, W / 2, H / 2 + 8, GOLD);
            }
            let twist = Twist::of(depth, seed);
            if twist != Twist::Plain {
                small_mid(&format!("{}: {}", twist.text().0, twist.text().1), W / 2, H / 2 + 38, 0xC890FF);
            }
            for i in 0..3 {
                let on = tick / 12 % 3 == i;
                rectfill(W / 2 - 10 + i as i32 * 8, H / 2 + 24, 4, 4, if on { 0xFFD060FF } else { 0x504858FF });
            }
        }
    }
}

/// What so many of a thing come to, in a word or two.
fn comes_to(all: &[crate::ladder::Rung], n: u8) -> String {
    all.first().and_then(|r| r.at.get(n as usize - 1).map(|a| format!("{a} {}", r.what))).unwrap_or_default()
}

fn hexa(rgb: u32, a: u32) -> u32 {
    rgb << 8 | a
}

/// A letter on a block with a piece missing.
fn block(x: i32, y: i32, c: char, rgb: u32) {
    rectfill(x - 16, y - 1, 37, 40, 0x00000070);
    rectfill(x - 18, y - 4, 37, 40, hex(rgb));
    for k in 0..12i32 {
        let h = hash(k, c as i32, 3);
        let (a, b) = ((h & 31) as i32 / 4 * 4, (h >> 8 & 31) as i32 / 4 * 4);
        rectfill(x - 18 + a + 2, y - 4 + b + 2, 4, 4, hex(mix(rgb, if h & 0x10000 == 0 { 0 } else { 0xFFFFFF }, 0.14)));
    }
    rect(x - 18, y - 4, 37, 40, 0xFFF0D080);
    font(FONT_8X8, 4);
    text(&c.to_string(), x - 14, y + 2, 0x281410FF);
}

/// A weapon, large enough to be known by.
fn weapon(c: Class, x: i32, y: i32, k: f32) {
    let p = |a: i32, b: i32, w: i32, h: i32, rgb: u32| rectfill(x + a, y + b, w, h, hex(mix(0x202028, rgb, k)));
    match c {
        Class::Sword => {
            for i in 0..10 {
                p(-4 + i * 2, 8 - i * 2 - 2, 3, 3, 0xD8E4F0);
            }
            p(-9, 2, 3, 3, 0xD8A840);
            p(-6, 5, 3, 3, 0xD8A840);
            p(-3, 8, 3, 3, 0xD8A840);
            p(-9, 8, 4, 4, 0x8A5A30);
        }
        Class::Dagger => {
            for i in 0..5 {
                p(-1 + i * 2, 2 - i * 2, 3, 3, 0xD8E4F0);
            }
            p(-5, 1, 3, 3, 0x9060C0);
            p(-2, 4, 3, 3, 0x9060C0);
            p(-7, 6, 4, 4, 0x6A4A30);
        }
        Class::Hammer => {
            for i in 0..9 {
                p(-9 + i * 2, 9 - i * 2, 3, 3, 0x9C6838);
            }
            p(1, -14, 13, 6, 0xA0A8B8);
            p(8, -8, 6, 6, 0x788090);
        }
        Class::Bow => {
            for (i, w) in [0, 3, 5, 6, 6, 5, 3, 0].into_iter().enumerate() {
                p(-4 + w, -12 + i as i32 * 3, 3, 3, 0x9C6838);
            }
            p(-4, -12, 1, 24, 0xE8E0D0);
            p(-10, -1, 18, 1, 0xE8E0D0);
        }
        Class::Staff => {
            for i in 0..9 {
                p(-9 + i * 2, 9 - i * 2, 3, 3, 0x7A5A8A);
            }
            p(7, -13, 7, 7, 0xFF8030);
            p(9, -11, 3, 3, 0xFFF0C0);
        }
        Class::Spear => {
            for i in 0..12 {
                p(-13 + i * 2, 12 - i * 2, 2, 2, 0x9C6838);
            }
            p(9, -13, 4, 4, 0xD8E4F0);
            p(12, -15, 3, 3, 0xFFFFFF);
            p(7, -10, 3, 3, 0xE84838);
        }
        Class::Flail => {
            for i in 0..5 {
                p(-11 + i * 2, 11 - i * 2, 3, 3, 0x9C6838);
            }
            for (i, d) in [(0, 0), (2, -3), (4, -5), (7, -6)] {
                p(i - 1, d, 2, 2, 0xA0A8B8);
            }
            p(6, -8, 9, 9, 0x687080);
            p(9, -10, 3, 13, 0x90A0B0);
            p(4, -5, 13, 3, 0x90A0B0);
        }
        Class::Mason => {
            p(-9, 2, 10, 8, 0xA89880);
            p(1, 2, 8, 8, 0x8C7C68);
            p(-5, -6, 10, 8, 0xB8A890);
            for i in 0..3 {
                p(9 + i * 2, -6 - i * 2, 3, 3, 0x9C6838);
            }
            p(3, -6, 6, 4, 0xD0D8E0);
        }
        Class::Pick => {
            for i in 0..9 {
                p(-9 + i * 2, 9 - i * 2, 3, 3, 0x9C6838);
            }
            for (i, d) in [(-6, 0), (-3, -2), (0, -3), (3, -3), (6, -2), (9, 1), (11, 4)] {
                p(i, -8 + d, 4, 3, 0xB0B8C8);
            }
        }
    }
}

fn menu(items: &[String], hover: usize, top: i32, tick: u32) {
    for (i, s) in items.iter().enumerate() {
        let y = top + i as i32 * MENU;
        let on = i == hover;
        if on {
            rectfill(W / 2 - 96, y - 4, 192, MENU - 1, 0xF4ECDC30);
            let k = (tick / 12 % 2) as i32;
            polyfill(&[[W / 2 - 90 + k, y - 1], [W / 2 - 85 + k, y + 3], [W / 2 - 90 + k, y + 7]], hex(GOLD));
        }
        big(s, W / 2, y, 1, if on { 0xFFFFFF } else { DIM });
    }
}

/// How many places are listed at once, where, and from which on.
pub const TRAVEL: usize = 13;
pub const TRAVEL_TOP: i32 = 50;
pub fn travel_from(n: usize, hover: usize) -> usize {
    hover.saturating_sub(TRAVEL / 2).min(n.saturating_sub(TRAVEL))
}

/// Which line of a menu is here.
pub fn menu_at(x: i32, y: i32, top: i32, n: usize) -> Option<usize> {
    let k = (y - top + 4).div_euclid(MENU);
    ((W / 2 - 96..W / 2 + 96).contains(&x) && k >= 0 && (k as usize) < n).then_some(k as usize)
}

type Area = (i32, i32, i32, i32);

pub fn within((x, y, w, h): Area, p: (i32, i32)) -> bool {
    (x..x + w).contains(&p.0) && (y..y + h).contains(&p.1)
}
pub fn class_card(n: usize) -> Area {
    (31 + (n as i32 % 3) * 142, 42 + (n as i32 / 3) * 60, 134, 54)
}
pub fn boon_card(n: usize) -> Area {
    (44 + n as i32 * 132, 68, 128, 142)
}

// ------------------------------------------------------------ with others about

/// Where the others are on a map.
fn others(r: &Run, at: impl Fn(V3) -> Option<(i32, i32)>) {
    for t in r.turns() {
        if let (Some(o), Some((x, y))) = (r.waits(t), at(r.body(t).p)) {
            rectfill(x - 2, y - 2, 4, 4, 0x000000A0);
            rectfill(x - 1, y - 1, 2, 2, hex(crate::together::SEAT[o.seat]));
        }
    }
}

/// A line in the list of who plays.
pub fn roll(name: &str, class: &str, level: u32, x: i32, y: i32, part: f32, rgb: u32, up: bool, own: bool) {
    let end = small(name, x, y, rgb);
    if !up {
        small("DOWN", end + 4, y, RED);
        return;
    }
    bar(x + 12, y + 1, 34, 3, part, rgb);
    small(&format!("{class} {level}{}", if own { ", YOU" } else { "" }), x + 51, y, DIM);
}

/// Over somebody's head: who that is, how they fare, or how far along they are
/// with being raised.
pub fn name(s: &str, x: i32, y: i32, part: f32, help: f32, rgb: u32, up: bool) {
    small_mid(s, x, y - 8, if up { rgb } else { RED });
    if up {
        bar(x - 9, y, 18, 1, part, rgb);
    } else if help > 0.0 {
        bar(x - 16, y + 1, 32, 3, help, GOLD);
    }
}

/// Which way somebody is who isn't on the screen.
pub fn aside(s: &str, right: bool, y: i32, rgb: u32) {
    let (x, w) = if right { (W - 11, 5) } else { (11, -5) };
    polyfill(&[[x, y - 3], [x + w, y], [x, y + 3]], hexa(rgb, 200));
    if right { small_right(s, x - 4, y - 2, rgb) } else { small(s, x + 5, y - 2, rgb); }
}

pub fn down(help: f32, rgb: u32) {
    big("YOU ARE DOWN", W / 2, 60, 2, RED);
    small_mid(if help > 0.0 { "SOMEBODY HOLDS ON TO YOU" } else { "A FRIEND CAN BRING YOU BACK: THEY HOLD E NEXT TO YOU" }, W / 2, 82, PAPER);
    if help > 0.0 {
        bar(W / 2 - 50, 94, 100, 5, help, rgb);
    }
}

pub fn hold_on(s: &str, help: f32, rgb: u32) {
    small_mid(s, W / 2, H / 2 + 34, rgb);
    if help > 0.0 {
        bar(W / 2 - 40, H / 2 + 44, 80, 4, help, GOLD);
    }
}

/// What a guest reads when it is over.
pub fn await_host(y: i32) {
    small_mid("P1 DECIDES WHAT COMES NEXT", W / 2, y, GOLD);
}
