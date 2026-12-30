//! Drawing what stands behind and in the rooms: walls, sites and loot.

use crate::game::*;
use crate::gen::*;
use crate::sim::*;
use amigo_sdk::*;

/// How a biome tints its back walls, and the light that is there without any
/// lamp, in 255ths.
fn mood(b: Biome) -> (u32, [f32; 3]) {
    match b {
        Biome::Keep => (WHITE_TINT, [0.24, 0.22, 0.31]),
        Biome::Caverns => (0xD8E4E8FF, [0.21, 0.22, 0.31]),
        Biome::Sunken => (0xC0E0FFFF, [0.17, 0.25, 0.34]),
        Biome::Foundry => (0xFFD8C0FF, [0.31, 0.21, 0.22]),
        Biome::Ossuary => (0xF0E0FFFF, [0.24, 0.21, 0.29]),
        Biome::Glacial => (0xE0F4FFFF, [0.23, 0.29, 0.39]),
        Biome::Fungal => (0xE0F0D8FF, [0.22, 0.25, 0.28]),
        Biome::Clockworks => (0xFFECD0FF, [0.29, 0.24, 0.23]),
        Biome::Buried => (0xFFE8C4FF, [0.31, 0.26, 0.21]),
    }
}

/// The light under the ground of the open country, where the sky's does not
/// reach. Enough to see the shape of a cave by.
pub(crate) const SOIL_LIGHT: [f32; 3] = [0.21, 0.23, 0.30];

/// The light on a floor without any lamp.
pub(crate) fn ambient(r: Route) -> [f32; 3] {
    let k = if r.twist == Twist::Dark { 0.28 } else { 1.0 };
    mood(r.biome).1.map(|v| v * k)
}

impl Game {
    /// The back wall of every room in sight, one tiled polygon each, and
    /// what hangs on it.
    pub(crate) fn draw_walls(&self, run: &Run, cx: i32, cy: i32) {
        let to_screen = Xform::translate(-cx as f32, -cy as f32);
        self.sky.draw_ground();
        for (biome, r) in run.world.floors().flat_map(|f| f.rooms.iter().map(|r| (f.route.biome, r))) {
            let (x, y) = (r.x * ROOM_W, r.y * ROOM_H);
            if x > cx + W || x + ROOM_W < cx || y > cy + H || y + ROOM_H < cy {
                continue;
            }
            if r.theme == Theme::Open {
                continue;
            }
            let wall = image(&self.rooms.walls[biome as usize]);
            let (x0, y0, x1, y1) = (x as f32, y as f32, (x + ROOM_W) as f32, (y + ROOM_H) as f32);
            let tint = match r.theme {
                Theme::Dunes | Theme::Street => 0xFFE4B8FF,
                Theme::Flooded | Theme::Cistern | Theme::Aqueduct | Theme::Sanctum | Theme::Court => 0xA8C8F0FF,
                Theme::Forge | Theme::Magazine | Theme::Caldera | Theme::Silo => 0xFFBCA0FF,
                Theme::Crypt | Theme::Shrine | Theme::Nave | Theme::Geode => 0xD0BCE8FF,
                Theme::Vault | Theme::Armory | Theme::Comb | Theme::Pyramid => 0xFFE8B8FF,
                Theme::Nest | Theme::Bog | Theme::Roots => 0xC8D8B0FF,
                Theme::Arena | Theme::Exit => 0xE8D0E0FF,
                _ => mood(biome).0,
            };
            wall.draw_poly(&[[x0, y0], [x1, y0], [x1, y1], [x0, y1]], &to_screen, tint, TEX_REPEAT);
            for (p, px, py) in self.rooms.hung(biome, r.theme, (r.x, r.y)).into_iter().flatten() {
                let (px, py) = (x + px - p.w / 2 - cx, y + py - cy);
                if px < W && px + p.w > 0 && py < H && py + p.h > 0 {
                    if biome == Biome::Clockworks && p.w == p.h {
                        self.draw_wheels(p, px, py, r.x + r.y);
                        continue;
                    }
                    image(p).draw(px, py, 0);
                }
            }
        }
    }

    /// Places to use, and loot. The camera is on the world.
    pub(crate) fn draw_sites(&self, run: &Run) {
        let (cx, cy) = (self.cam.0 as i32, self.cam.1 as i32);
        let seen = |x: i32, y: i32| x > cx - 40 && x < cx + W + 40 && y > cy - 10 && y < cy + H + 50;
        let bob = math::sin(self.t as f32 * 0.07) * 2.0;
        for s in run.sites.iter().filter(|s| seen(s.x, s.y)) {
            let at = |p: &crate::art::Pic, up: i32| image(p).draw(s.x - p.w / 2, s.y - p.h - up, 0);
            match s.kind {
                SiteKind::Armory => {
                    at(&self.rooms.plinth, 0);
                    if !s.used {
                        // The weapon it would be fitted to, turning in the air.
                        let w = &self.weapons[run.p.class as usize];
                        let m = Xform::translate(-w.w as f32 / 2.0, -w.h as f32 / 2.0).rotate(0.5 + 0.2 * bob).then_translate(s.x as f32, s.y as f32 - 21.0 + bob);
                        image(w).draw_xf(&m, WHITE_TINT, 0);
                    }
                }
                SiteKind::Shrine => at(&self.rooms.altar, 0),
                SiteKind::Shop => {
                    let k = &self.rooms.keeper;
                    image(k).draw(s.x - k.w / 2, s.y - 26 + (self.t / 40 % 2) as i32, 0);
                    at(&self.rooms.stall, 0);
                    if !s.used {
                        for (i, x) in [-20, 0, 18].into_iter().enumerate() {
                            let p = if i == 0 { &self.potion } else { &self.rooms.tools[(i * 3 + run.depth as usize) % 10] };
                            image(p).draw(s.x + x - p.w / 2, s.y - 14 - p.h, 0);
                        }
                    }
                }
                SiteKind::Fountain => {
                    at(&self.rooms.fountain, 0);
                    if !s.used {
                        for i in 0..4 {
                            let k = (self.t / 3 + i * 4) as i32 % 7;
                            pset(s.x - 5 - k.min(1), s.y - 12 + k, 0xBDF2FFFF);
                            pset(s.x + 4 + k.min(1), s.y - 13 + (k + i as i32) % 7, 0xBDF2FFFF);
                        }
                    }
                }
                SiteKind::Cache => at(&self.rooms.cache, 0),
                SiteKind::Waystone => {
                    rectfill(s.x - 6, s.y - 4, 12, 4, 0x5A5468FF);
                    rrectfill(s.x - 4, s.y - 26, 8, 23, 3, 0x7A7490FF);
                    rectfill(s.x - 1, s.y - 20, 2, 9, if run.lit_at(s.x, s.y) { 0x80F0FFFF } else { 0x3A3448FF });
                }
                SiteKind::Trial => {
                    at(&self.rooms.plinth, 0);
                    // Three relics turn over it, once they are won.
                    if let Some(o) = s.offer.filter(|_| !s.used) {
                        for (k, c) in o.cards.iter().flatten().enumerate() {
                            let Card::Relic(r) = c else { continue };
                            let a = self.t as f32 * 0.03 + k as f32 * 2.1;
                            self.icon(crate::icons::Icon::Relic(*r), s.x + (math::cos(a) * 13.0) as i32 - 3, s.y - 27 + (math::sin(a) * 3.0) as i32, 1.0, WHITE_TINT);
                        }
                    }
                }
            }
        }
        for (x, y) in run.world.floors().filter_map(|f| f.well).filter(|&(x, y)| seen(x, y)) {
            let p = &self.rooms.well;
            image(p).draw(x - p.w / 2, y - p.h, 0);
        }
        for (what, a) in &run.loot {
            if seen(a.x as i32, a.y as i32) {
                self.draw_loot(run, what, a);
            }
        }
        self.draw_cracks(run, cx, cy);
    }

    /// Cracks down hollow and thin walls, for as long as they stand.
    fn draw_cracks(&self, run: &Run, cx: i32, cy: i32) {
        let g = &run.world.grid;
        for c in run.world.floors().flat_map(|f| &f.cracks) {
            if c.x > cx + W || c.x + c.w < cx || c.y > cy + H || c.y + c.h < cy {
                continue;
            }
            let dot = |x: i32, y: i32| {
                if x >= c.x && y >= c.y && x < c.x + c.w && y < c.y + c.h && g.mat(x, y) == c.m {
                    pset(x, y, 0x0C0810FF);
                }
            };
            // One long crack along it, and short ones off that.
            let long = c.h.max(c.w);
            for i in 0..long {
                let side = (hash(i / 3, c.x + c.y, 41) % 5) as i32 - 2;
                let (x, y) = if c.h > c.w { (c.x + c.w / 2 + side, c.y + i) } else { (c.x + i, c.y + c.h / 2 + side / 2) };
                dot(x, y);
                if i % 7 == 3 {
                    let d = if hash(i, c.x, 43) & 1 == 0 { 1 } else { -1 };
                    for k in 1..4 {
                        dot(x + d * k, y + k / 2);
                    }
                }
            }
        }
    }

    /// The glow of places and tools, over the darkness, with blending set to
    /// add.
    pub(crate) fn glow_sites(&self, run: &Run, halo: &dyn Fn(f32, f32, f32, u32)) {
        let k = 1.0 + 0.1 * math::sin(self.t as f32 * 0.09);
        for s in run.sites.iter().filter(|s| !s.used) {
            let (x, y) = (s.x as f32, s.y as f32);
            match s.kind {
                SiteKind::Armory => halo(x, y - 20.0, 22.0 * k, 0xFFD06048),
                SiteKind::Shrine => halo(x, y - 12.0, 26.0 * k, 0xFF203050),
                SiteKind::Shop => halo(x, y - 24.0, 34.0, 0xFFB05030),
                SiteKind::Fountain => halo(x, y - 10.0, 24.0 * k, 0x50A0FF48),
                SiteKind::Cache => halo(x, y - 6.0, 16.0 * k, 0x80FFC038),
                SiteKind::Trial => halo(x, y - 14.0, 28.0 * k, 0xC080FF50),
                SiteKind::Waystone => halo(x, y - 16.0, 26.0 * k, if run.lit_at(s.x, s.y) { 0x60D0FF50 } else { 0x4060A028 }),
            }
        }
        for (x, y) in run.world.floors().filter_map(|f| f.well) {
            halo(x as f32, y as f32 - 14.0, 24.0 * k, 0x7050FF60);
        }
        for (what, a) in &run.loot {
            let c = if matches!(what, Loot::Tool(_)) { 0x80FFC040 } else { 0xFF506028 };
            halo(a.x + 3.0, a.y + 4.0, 11.0 * k, c);
        }
    }

    /// The light that places give off: position and colour.
    pub(crate) fn lit_sites(run: &Run, add: &mut dyn FnMut(f32, f32, [f32; 3])) {
        for s in run.sites.iter().filter(|s| !s.used) {
            let c = match s.kind {
                SiteKind::Armory | SiteKind::Shop => [1.0, 0.8, 0.5],
                SiteKind::Shrine => [0.9, 0.25, 0.3],
                SiteKind::Fountain => [0.4, 0.7, 1.0],
                SiteKind::Cache => [0.4, 0.7, 0.55],
                SiteKind::Trial => [0.7, 0.45, 1.0],
                SiteKind::Waystone if run.lit_at(s.x, s.y) => [0.45, 0.8, 1.0],
                SiteKind::Waystone => [0.25, 0.35, 0.5],
            };
            add(s.x as f32, s.y as f32 - 14.0, c);
        }
        for (x, y) in run.world.floors().filter_map(|f| f.well) {
            add(x as f32, y as f32 - 14.0, [0.5, 0.4, 1.1]);
        }
    }
}
