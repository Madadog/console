//! The map of the whole world: what was seen of every land and of the layers
//! under it. At a waystone it is where one picks another to go to.

use crate::atlas::*;
use crate::game::*;
use crate::gen::{Biome, Den, Twist, ROOM_H, ROOM_W};
use crate::hud::*;
use crate::lands::Ground;
use crate::realm::{Chart, Plot, Spot};
use crate::sim::*;
use amigo_sdk::*;
use std::fmt::Write;

/// Where the map starts on the screen, and how big a room is on it.
const AT: (i32, i32) = (28, 24);
const ROOM: (i32, i32) = (8, 5);
/// Where the lines under it start.
const FOOT: i32 = 190;

/// What a land is covered with, seen from afar.
fn turf(land: Land) -> u32 {
    match land {
        Land::Peaks => 0xD8E8F4FF,
        Land::Barrows => 0x8C9468FF,
        Land::Wood => 0x3C7048FF,
        Land::Vale => 0x6CB048FF,
        Land::Mire => 0x6A6C40FF,
        Land::Dunes => 0xDCB464FF,
        Land::Cinders => 0x9C5044FF,
    }
}

/// A picture of rooms that can be scrolled down, and the waystone picked on it.
#[derive(Clone, Copy)]
pub struct Sheet {
    pub pick: Tract,
    down: i32,
}

impl Default for Sheet {
    fn default() -> Sheet {
        Sheet { pick: Tract::START, down: 0 }
    }
}

impl Sheet {
    /// Opens it on a part of the world.
    pub fn on(t: Tract) -> Sheet {
        let mut s = Sheet { pick: t, down: 0 };
        s.follow();
        s
    }

    /// Scrolls so that what is picked is in sight.
    fn follow(&mut self) {
        let (_, row) = self.pick.corner();
        let foot = AT.1 + (row + rows(self.pick.depth)) * ROOM.1;
        self.down = (foot - FOOT + 4).max(0);
    }

    /// Where a place in the world is on the screen.
    fn spot(&self, x: i32, y: i32) -> (i32, i32) {
        (AT.0 + x * ROOM.0 / ROOM_W, AT.1 + y * ROOM.1 / ROOM_H - self.down)
    }

    /// Goes to the next waystone that is lit that way, if there is one.
    pub fn step(&mut self, run: &Run, (dx, dy): (i32, i32)) -> bool {
        let Some(from) = run.charts.get(&self.pick).map(|c| c.stone) else { return false };
        let to = run.charts.iter().filter(|(_, c)| c.lit).filter_map(|(t, c)| {
            let (x, y) = (c.stone.0 - from.0, c.stone.1 - from.1);
            let (along, aside) = (x * dx + y * dy, (x * dy + y * dx).abs());
            (along > 40 && aside <= along * 3).then_some((along + aside * 2, *t))
        });
        let Some((_, t)) = to.min_by_key(|t| t.0) else { return false };
        self.pick = t;
        self.follow();
        true
    }

    /// The lit waystone under the pointer.
    pub fn under(&self, run: &Run, (x, y): (i32, i32)) -> Option<Tract> {
        let near = |c: &Chart| {
            let (sx, sy) = self.spot(c.stone.0, c.stone.1);
            (sx - x).abs().max((sy - 2 - y).abs())
        };
        run.charts.iter().filter(|(_, c)| c.lit).map(|(t, c)| (near(c), *t)).filter(|n| n.0 <= 5).min_by_key(|n| n.0).map(|n| n.1)
    }
}

impl Game {
    pub(crate) fn draw_sheet(&self, run: &Run) {
        let s = &self.sheet;
        cls(0x100C18FF);
        let foot = FOOT - 2;
        clip(0, 0, W, foot);
        let here = run.tract();
        let wide = WIDE * ROOM.0;
        // The lands' names, over their bit of sky.
        for (i, land) in ALL_LANDS.iter().enumerate() {
            let (x, y) = (AT.0 + i as i32 * wide, AT.1 - s.down);
            let t = Tract { land: i as i32, depth: 0 };
            let known = run.charts.keys().any(|c| c.land == t.land);
            gradient(x, y, wide, 3 * ROOM.1, rgb(24, 22, 48), if known { rgb(44, 58, 92) } else { rgb(24, 22, 40) }, true);
            text_block(if known { land.name() } else { "?" }, x + wide / 2, y - 16, 10, if t.land == here.land { PAPER } else { DIM });
        }
        // How deep each row of it is.
        for depth in 1..=run.deepest.max(1) {
            let y = AT.1 + (top(depth) + rows(depth) / 2) * ROOM.1 - s.down;
            text!(12, y, if depth == here.depth { PAPER } else { DIM }, "{depth}");
            line(AT.0 - 4, AT.1 + top(depth) * ROOM.1 - s.down, W - AT.0 + 4, AT.1 + top(depth) * ROOM.1 - s.down, 0x241C34FF);
        }
        for (t, c) in &run.charts {
            self.draw_chart(*t, c, run.seed);
        }
        // Waystones over all of it, and what one can be picked with.
        for (t, c) in &run.charts {
            let room = &c.plots[self.plot_of(*t, c.stone)];
            if !c.lit && !room.seen {
                continue;
            }
            let (x, y) = s.spot(c.stone.0, c.stone.1 - ROOM_H / 3);
            let col = if c.lit { 0x80F0FFFF } else { 0x686080FF };
            line(x, y - 2, x, y + 2, col);
            line(x - 1, y - 1, x - 1, y + 1, col);
            line(x + 1, y - 1, x + 1, y + 1, col);
            if run.state == State::Map && s.pick == *t {
                circ(x, y, 5 + (self.t / 10 % 2) as i32, PAPER);
            }
        }
        for (seat, p) in crate::together::others(run) {
            let (px, py) = p.a.cell();
            let (x, y) = s.spot(px, py);
            rectfill(x - 1, y - 1, 3, 3, 0x140E1CFF);
            rectfill(x - 1, y - 1, 2, 2, crate::together::SEAT[seat]);
        }
        // The player.
        let (px, py) = run.p.a.cell();
        let (x, y) = s.spot(px, py);
        if self.t / 14 % 3 > 0 {
            rectfill(x - 1, y - 1, 3, 3, INK);
            rectfill(x - 1, y - 1, 2, 2, 0xFFFFFFFF);
        }
        noclip();
        rectfill(0, foot, W, H - foot, 0x181222FF);
        line(0, foot, W, foot, 0x4A3E60FF);
        self.draw_foot(run);
    }

    fn plot_of(&self, t: Tract, (x, y): (i32, i32)) -> usize {
        let (rx, ry) = t.corner();
        ((y - 1).div_euclid(ROOM_H) - ry) as usize * WIDE as usize + (x.div_euclid(ROOM_W) - rx) as usize
    }

    /// One part of the world, as far as it was seen.
    fn draw_chart(&self, t: Tract, c: &Chart, seed: u32) {
        let (rx, ry) = t.corner();
        let (w, h) = ROOM;
        let col = biome_color(c.route.biome);
        let ground = (t.depth == 0).then(|| Ground::of(&Lay::of(seed, t)));
        let holes = [(rows(t.depth) - 1, h - 1, t.sink(seed)), (0, -1, t.beside(0, -1).and_then(|o| o.sink(seed)))];
        for (i, p) in c.plots.iter().enumerate().filter(|(_, p)| p.seen) {
            let (cx, cy) = (i as i32 % WIDE, i as i32 / WIDE);
            let (x, y) = (AT.0 + (rx + cx) * w, AT.1 + (ry + cy) * h - self.sheet.down);
            if t.depth == 0 && p.spot == Spot::Open {
                self.draw_country(x, y, cy, ground.as_ref().unwrap());
                continue;
            }
            let fill = match p.spot {
                Spot::Lair => 0xA03848FF,
                Spot::Vault => GOLD,
                Spot::Trial => 0xA868E8FF,
                _ => mix(col, 0x100C18FF, 0.5),
            };
            rectfill(x, y, w - 1, h - 1, fill);
            self.draw_doors(p, x, y, fill);
            for (_, dy, _) in holes.iter().filter(|(row, _, s)| cy == *row && s.is_some_and(|s| s.col == cx)) {
                line(x + 2, y + dy, x + 4, y + dy, fill);
            }
            if p.spot == Spot::Gate {
                // An arrow down, or the bars across it.
                let open = c.open;
                line(x + 2, y + 1, x + 4, y + 1, if open { PAPER } else { BLOOD_RED });
                pset(x + 3, y + 2, if open { PAPER } else { BLOOD_RED });
            } else if p.mark.is_some() {
                rectfill(x + 5, y + 1, 1, 2, 0x80FFB0FF);
            }
        }
    }

    fn draw_doors(&self, p: &Plot, x: i32, y: i32, c: u32) {
        let (w, h) = ROOM;
        for (d, dx, dy) in [(crate::gen::LEFT, -1, h - 3), (crate::gen::RIGHT, w - 1, h - 3), (crate::gen::UP, 3, -1), (crate::gen::DOWN, 3, h - 1)] {
            if p.doors & d != 0 {
                pset(x + dx, y + dy, c);
            }
        }
    }

    /// A room of open country: the lie of the land, and the soil under it.
    fn draw_country(&self, x: i32, y: i32, row: i32, g: &Ground) {
        let (w, h) = ROOM;
        for i in 0..w {
            let at = ((x - AT.0 + i) * 2 + 1) * ROOM_W / (2 * w);
            let top = y + (g.top(at) - row * ROOM_H).div_euclid(ROOM_H / h);
            if top < y + h {
                line(x + i, top.max(y), x + i, y + h - 1, if row > 3 { 0x2A2026FF } else { 0x3A2A28FF });
            }
            if (y..y + h).contains(&top) {
                pset(x + i, top, turf(Tract::at(at, 0).map_or(Land::Vale, |t| t.place())));
            }
        }
    }

    /// What is picked, or where the player is, and which keys do what.
    fn draw_foot(&self, run: &Run) {
        let picking = run.state == State::Map;
        let t = if picking { self.sheet.pick } else { run.tract() };
        let Some(c) = run.charts.get(&t) else { return };
        font(FONT_MICRO, 1);
        text!(8, FOOT + 3, PAPER, "{}: {}", t.place().name(), depth_name(t.depth).as_str());
        if t.depth > 0 {
            let twist = if c.route.twist == Twist::Plain { "" } else { c.route.twist.text().0 };
            let den = Den::of(t.seed(run.seed), c.route.biome, t.depth).name;
            text!(8, FOOT + 13, biome_color(c.route.biome), "{}{}{}", den, if twist.is_empty() { "" } else { ", " }, twist);
        } else {
            text("OPEN COUNTRY", 8, FOOT + 13, DIM);
        }
        let (ok, away, map) = if self.pad { ("A", "B", "SELECT") } else { ("ENTER OR CLICK", "E", "M") };
        let mut s = StrBuf::<64>::new();
                let _ = match picking {
            true if t == run.tract() => write!(s, "PICK A WAYSTONE    {away}: STAY HERE"),
            true => write!(s, "{ok}: GO THERE    {away}: STAY HERE"),
            false => write!(s, "{map}: CLOSE"),
        };
        text(s.as_str(), W - 8 - s.as_str().len() as i32 * 4, FOOT + 3, 0x7AC8FFFF);
    }
}

/// Two colours, so much of the first.
fn mix(a: u32, b: u32, k: f32) -> u32 {
    let of = |s: u32| ((a >> s & 255) as f32 * k + (b >> s & 255) as f32 * (1.0 - k)) as u32;
    rgb(of(24) as u8, of(16) as u8, of(8) as u8)
}

/// How each kind of layer is coloured on maps and signs.
pub fn biome_color(b: Biome) -> u32 {
    match b {
        Biome::Keep => 0xB8A8D0FF,
        Biome::Caverns => 0xC8A070FF,
        Biome::Sunken => 0x60A8F0FF,
        Biome::Foundry => 0xFF8848FF,
        Biome::Ossuary => 0xE0D8B8FF,
        Biome::Glacial => 0x9CE0FFFF,
        Biome::Fungal => 0xD080D8FF,
        Biome::Clockworks => 0xE8C068FF,
        Biome::Buried => 0xF0C890FF,
    }
}
