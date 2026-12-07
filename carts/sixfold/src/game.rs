//! Presentation and game flow: sprites, tiles, backgrounds, effects, menus.
//! Everything that touches the console lives here; rules live in `sim`.

use crate::sim::{Event, Input, Level, Player, Script, Tile, World, CHARS, PH, PW};
use crate::{demo, levels};
use lumen_sdk::*;

const W: i32 = 320;
const H: i32 = 180;

// ------------------------------------------------------------------ art

// Sheet cells.
const GRASS: u8 = 0;
const DIRT: u8 = 1;
const DIRT2: u8 = 2;
const BRICK: u8 = 3;
const PLANK: u8 = 4;
const SPIKE: u8 = 5;
const SPIKE_DOWN: u8 = 6;
const SPRING: u8 = 7;
const GEM: u8 = 8;
/// Two frames per character, in `CHARS` order.
const CHAR0: u8 = 9;
const GLIDE: u8 = 21;
const CELLS: usize = 22;
const EMPTY: u8 = 255;

const DIRT_D: u32 = col::cube(2, 1, 0);
const DIRT_M: u32 = col::cube(3, 2, 1);
const DIRT_L: u32 = col::cube(4, 3, 2);

/// Terrain art uses 1-3 for the three dirt shades.
const TERRAIN: [u8; 16] =
    [0, DIRT_D as u8, DIRT_M as u8, DIRT_L as u8, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
const SAME: [u8; 16] = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];

/// Signature colour per character (particles, names).
const CHAR_COL: [u32; 6] = [col::LIME, col::SKY, col::ORANGE, col::RED, col::PINK, col::cube(2, 3, 5)];

#[rustfmt::skip]
static ART: [[u8; 64]; CELLS] = [
    // GRASS
    art("88988898
         99999999
         29922992
         22223222
         21222212
         22222222
         22322122
         22222222"),
    // DIRT
    art("22222222
         21222232
         22222222
         22232222
         22222212
         23222222
         22222122
         22222222"),
    // DIRT2
    art("22222222
         22222222
         22212222
         22222222
         32222222
         22222232
         22222222
         22122222"),
    // BRICK
    art("dddddd1d
         eeeeee1e
         eeeeee1e
         11111111
         d1dddddd
         e1eeeeee
         e1eeeeee
         11111111"),
    // PLANK (one-way)
    art("66555565
         55555555
         3.3..3.3
         ........
         ........
         ........
         ........
         ........"),
    // SPIKE
    art("........
         ........
         .7...7..
         .7d..7d.
         7dd.7dd.
         7ddd7ddd
         dddddddd
         eeeeeeee"),
    // SPIKE_DOWN (flipped at build time)
    art("........
         ........
         .7...7..
         .7d..7d.
         7dd.7dd.
         7ddd7ddd
         dddddddd
         eeeeeeee"),
    // SPRING
    art("........
         ........
         ........
         44444444
         .4....4.
         ..dddd..
         .d....d.
         eeeeeeee"),
    // GEM
    art("...7....
         ..77c...
         .7cccc..
         7ccccbb.
         .cccbb..
         ..cbb...
         ...b....
         ........"),
    // HOP: a frog with eyes on top.
    art(".77..77.
         .71..71.
         99999999
         98888889
         99888899
         .999999.
         .9....9.
         99....99"),
    art(".77..77.
         .71..71.
         99999999
         98888889
         99888899
         .999999.
         9......9
         ........"),
    // WISP: a little ghost.
    art("..cccc..
         .c7cccc.
         cccc1c1c
         cccccccc
         cccccccc
         cccccccc
         cc.cc.cc
         c...c..c"),
    art("..cccc..
         .c7cccc.
         cccc1c1c
         cccccccc
         cccccccc
         cccccccc
         c.cc.cc.
         ..c...c."),
    // CLINK: a gecko.
    art("....555.
         ...55515
         5..55555
         55.5666.
         .5556665
         ..55555.
         ..5...5.
         .77...77"),
    art("....555.
         ...55515
         ...55555
         55.5666.
         .5556665
         ..55555.
         ...5.5..
         ...77.77"),
    // ZIP: a runner in a scarf.
    art("..4444..
         .444444.
         .4444714
         66666644
         .6644444
         ..4444..
         ..4..4..
         .44..44."),
    art("..4444..
         .444444.
         .4444714
         66666644
         6.644444
         ..4444..
         .4....4.
         44....44"),
    // TUMBLE: a boxy robot with an antenna.
    art("...6....
         ...2....
         ffffffff
         f71ff71f
         ffffffff
         fff33fff
         2ffffff2
         .2....2."),
    art("...6....
         ...2....
         ffffffff
         f71ff71f
         ffffffff
         fff33fff
         2ffffff2
         2......2"),
    // HOOK: a hatted climber.
    art("..3333..
         .333333.
         33333333
         .777171.
         .777777.
         .bbbbbb.
         .bbbbbb.
         .b....b."),
    art("..3333..
         .333333.
         33333333
         .777171.
         .777777.
         .bbbbbb.
         bbbbbbb.
         b.....b."),
    // WISP gliding: arms spread wide.
    art("..cccc..
         .c7cccc.
         7ccc1c17
         cccccccc
         .cccccc.
         .cccccc.
         ..c..c..
         ........"),
];

fn build_sheet() -> Vec<u8> {
    let rows = CELLS.div_ceil(8);
    let mut sheet = vec![0u8; 64 * rows * 8];
    for (n, cell) in ART.iter().enumerate() {
        let remap = if n <= BRICK as usize { &TERRAIN } else { &SAME };
        let (cx, cy) = (n % 8 * 8, n / 8 * 8);
        for y in 0..8 {
            let sy = if n == SPIKE_DOWN as usize { 7 - y } else { y };
            for x in 0..8 {
                sheet[(cy + y) * 64 + cx + x] = remap[cell[sy * 8 + x] as usize];
            }
        }
    }
    sheet
}

// ---------------------------------------------------------------- themes

/// Per-level look: palette remaps for terrain and minimap colours.
struct Theme {
    remap: &'static [(u32, u32)],
    top: u32,
    fill: u32,
}

static THEMES: [Theme; 3] = [
    Theme { remap: &[], top: col::GREEN, fill: DIRT_M },
    Theme {
        remap: &[(col::GREEN, col::TEAL), (col::LIME, col::SKY), (DIRT_D, col::NAVY), (DIRT_M, col::SLATE), (DIRT_L, col::GREY)],
        top: col::TEAL,
        fill: col::SLATE,
    },
    Theme {
        remap: &[
            (col::LIME, col::WHITE),
            (col::GREEN, col::cube(5, 4, 4)),
            (DIRT_D, col::cube(2, 2, 3)),
            (DIRT_M, col::cube(3, 3, 4)),
            (DIRT_L, col::cube(4, 4, 5)),
        ],
        top: col::WHITE,
        fill: col::cube(3, 3, 4),
    },
];

fn theme_pal(level: usize) {
    for &(a, b) in THEMES[level.min(2)].remap {
        pal(a, b);
    }
}

/// Sheet cells for every tile of a level (`EMPTY` where nothing is drawn).
fn render_tiles(lvl: &Level) -> Vec<u8> {
    let mut out = vec![EMPTY; (lvl.w * lvl.h) as usize];
    for ty in 0..lvl.h {
        for tx in 0..lvl.w {
            out[(ty * lvl.w + tx) as usize] = match lvl.tile(tx, ty) {
                Tile::Solid if ty == 0 || !lvl.tile(tx, ty - 1).solid() => GRASS,
                Tile::Solid if (tx * 7 + ty * 13) % 5 == 0 => DIRT2,
                Tile::Solid => DIRT,
                Tile::Brick => BRICK,
                Tile::OneWay => PLANK,
                Tile::Spike => SPIKE,
                Tile::SpikeDown => SPIKE_DOWN,
                Tile::Spring => SPRING,
                Tile::Empty => EMPTY,
            };
        }
    }
    out
}

/// One pixel per tile, for the level select screen.
fn minimap(lvl: &Level, level: usize) -> Vec<u8> {
    let th = &THEMES[level];
    let mut out = vec![0u8; (lvl.w * lvl.h) as usize];
    for ty in 0..lvl.h {
        for tx in 0..lvl.w {
            let c = match lvl.tile(tx, ty) {
                Tile::Solid if ty == 0 || !lvl.tile(tx, ty - 1).solid() => th.top,
                Tile::Solid => th.fill,
                Tile::Brick => col::SLATE,
                Tile::OneWay => col::ORANGE,
                Tile::Spike | Tile::SpikeDown => col::RED,
                Tile::Spring => col::YELLOW,
                Tile::Empty => 0,
            };
            out[(ty * lvl.w + tx) as usize] = c as u8;
        }
    }
    let (gx, gy) = lvl.goal;
    for y in gy - 1..=gy {
        out[(y * lvl.w + gx) as usize] = col::PINK as u8;
    }
    out
}

fn draw_tiles(tiles: &[u8], lvl: &Level, cam: (i32, i32), view: (i32, i32)) {
    let mx = (cam.0 / 8).max(0);
    let my = (cam.1 / 8).max(0);
    let mw = (view.0 / 8 + 2).min(lvl.w - mx);
    let mh = (view.1 / 8 + 2).min(lvl.h - my);
    if mw > 0 && mh > 0 {
        map(tiles, lvl.w, mx, my, mw, mh, mx * 8, my * 8, EMPTY as i32);
    }
}

// ------------------------------------------------------------ backgrounds

fn hash(n: i32) -> i32 {
    let mut x = n.wrapping_mul(0x2c1b3c6d) ^ 0x297a2d39;
    x ^= x >> 15;
    x = x.wrapping_mul(0x297a2d39);
    (x ^ (x >> 12)) & 0x7fff_ffff
}

fn wrap(v: f32, m: f32) -> f32 {
    v - (v / m).floor() * m
}

/// Rolling ridge line: `x` in world pixels.
fn ridge(x: f32, seed: f32, amp: f32) -> f32 {
    (math::sin(x * 0.013 + seed) * 0.6 + math::sin(x * 0.031 + seed * 2.3) * 0.3 + math::sin(x * 0.07 + seed * 5.1) * 0.1) * amp
}

fn hills(cam_x: f32, par: f32, base: i32, amp: f32, seed: f32, c: u32) {
    let off = cam_x * par;
    for x in 0..W {
        let top = base + ridge(x as f32 + off, seed, amp) as i32;
        line(x, top, x, H, c);
    }
}

fn clouds(cam_x: f32, par: f32, y0: i32, n: i32, c: u32, shade: u32, t: f32) {
    let span = (W + 120) as f32;
    for i in 0..n {
        let h = hash(i + 77);
        let x = wrap(h as f32 % span - cam_x * par + t * 0.1, span) as i32 - 60;
        let y = y0 + (h >> 8) % 40;
        let s = 6 + (h >> 4) % 6;
        ellipsefill(x, y + 2, s * 2, s, shade);
        ellipsefill(x, y, s * 2, s, c);
        circfill(x - s, y, s - 1, c);
        circfill(x + s / 2, y - s / 2, s, c);
    }
}

fn background(level: usize, cam: (f32, f32), t: u32) {
    let tf = t as f32;
    let vy = -(cam.1 * 0.15) as i32;
    match level {
        0 => {
            gradient(0, 0, W, 70 + vy, col::cube(2, 3, 5), col::SKY, true);
            gradient(0, 70 + vy, W, H, col::SKY, col::cube(4, 5, 5), true);
            clouds(cam.0, 0.1, 10 + vy, 7, col::WHITE, col::cube(4, 5, 5), tf);
            hills(cam.0, 0.2, 110 + vy, 18.0, 1.0, col::cube(2, 4, 3));
            hills(cam.0, 0.4, 135 + vy, 14.0, 4.0, col::GREEN);
            hills(cam.0, 0.6, 158 + vy, 8.0, 7.0, col::cube(1, 3, 1));
        }
        1 => {
            gradient(0, 0, W, H, col::NAVY, col::cube(1, 0, 2), true);
            // Rock columns with stalactites.
            let span = 480.0;
            for i in 0..8 {
                let h = hash(i + 5);
                let x = wrap(h as f32 % span - cam.0 * 0.25, span) as i32 - 60;
                let w = 14 + h % 22;
                rectfill(x, 0, w, H, col::cube(1, 1, 2));
                trifill(x, 30 + vy + h % 40, x + w, 30 + vy + h % 40, x + w / 2, 60 + vy + h % 50, col::cube(1, 1, 2));
            }
            hills(cam.0, 0.35, 150 + vy, 12.0, 2.0, col::cube(1, 1, 2));
            // Glowing crystals.
            for i in 0..22 {
                let h = hash(i + 300);
                let x = wrap(h as f32 % 640.0 - cam.0 * 0.5, 640.0) as i32 - 100;
                let y = 20 + (h >> 7) % 150 + vy;
                let c = [col::TEAL, col::SKY, col::PINK, col::PURPLE][(h >> 3) as usize % 4];
                let s = 2 + (h >> 5) % 4;
                trifill(x, y, x + s, y - s * 2, x + s * 2, y, c);
                if (t / 8 + i as u32).is_multiple_of(13) {
                    pset(x + s, y - s * 2 - 1, col::WHITE);
                }
            }
        }
        _ => {
            let b = [col::NAVY, col::PURPLE, col::WINE, col::ORANGE, col::YELLOW];
            let ys = [0, 50, 95, 140];
            for i in 0..4 {
                let y0 = if i == 0 { 0 } else { ys[i] + vy };
                let y1 = if i == 3 { H } else { ys[i + 1] + vy };
                gradient(0, y0, W, y1 - y0, b[i], b[i + 1], true);
            }
            for i in 0..40 {
                let h = hash(i + 900);
                let x = wrap(h as f32 % 400.0 - cam.0 * 0.05, 400.0) as i32 - 40;
                let y = (h >> 9) % 70 + vy;
                if !(t / 6 + i as u32).is_multiple_of(17) {
                    pset(x, y, if i % 5 == 0 { col::YELLOW } else { col::WHITE });
                }
            }
            circfill(250 - (cam.0 * 0.05) as i32, 160 + vy, 22, col::cube(5, 4, 2));
            clouds(cam.0, 0.15, 80 + vy, 6, col::cube(3, 1, 2), col::WINE, tf);
            clouds(cam.0, 0.3, 125 + vy, 6, col::cube(4, 2, 2), col::cube(3, 1, 2), tf);
        }
    }
}

// --------------------------------------------------------------- effects

struct Part {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
    c: u32,
    g: f32,
}

struct Ghost {
    x: f32,
    y: f32,
    flags: u32,
    cell: u8,
    life: u8,
}

#[derive(Default)]
struct Fx {
    parts: Vec<Part>,
    ghosts: Vec<Ghost>,
    shake: f32,
    flash: u8,
}

fn rf(lo: f32, hi: f32) -> f32 {
    lo + rnd() * (hi - lo)
}

impl Fx {
    fn burst(&mut self, x: f32, y: f32, n: usize, speed: f32, c: u32, g: f32) {
        for _ in 0..n {
            let a = rf(0.0, core::f32::consts::TAU);
            let s = rf(0.3, 1.0) * speed;
            self.parts.push(Part { x, y, vx: math::cos(a) * s, vy: math::sin(a) * s, life: rf(14.0, 30.0) as u8, c, g });
        }
    }

    fn dust(&mut self, x: f32, y: f32, dir: f32) {
        for i in 0..5 {
            let s = if i % 2 == 0 { 1.0 } else { -1.0 };
            self.parts.push(Part {
                x: x + rf(-2.0, 2.0),
                y,
                vx: s * rf(0.2, 0.8),
                vy: -rf(0.1, 0.5) * dir,
                life: rf(8.0, 16.0) as u8,
                c: col::cube(4, 4, 4),
                g: 0.0,
            });
        }
    }

    /// React to the frame's simulation events.
    fn events(&mut self, w: &World) {
        let p = &w.p;
        let (cx, cy) = p.center();
        let feet = if p.grav > 0.0 { p.y + PH } else { p.y };
        for e in &w.events {
            match *e {
                Event::Jump | Event::Land => self.dust(cx, feet, p.grav),
                Event::WallJump => {
                    let x = if p.vx > 0.0 { p.x } else { p.x + PW };
                    for _ in 0..6 {
                        self.parts.push(Part { x, y: cy + rf(-3.0, 3.0), vx: p.vx.signum() * rf(0.2, 1.0), vy: rf(-0.5, 0.5), life: 12, c: col::WHITE, g: 0.0 });
                    }
                }
                Event::AirJump => {
                    for i in 0..10 {
                        let a = i as f32 * 0.628;
                        self.parts.push(Part { x: cx, y: feet, vx: math::cos(a) * 1.4, vy: math::sin(a) * 0.5, life: 14, c: col::LIME, g: 0.0 });
                    }
                }
                Event::Dash => {
                    self.shake = self.shake.max(2.0);
                    self.burst(cx, cy, 10, 2.0, col::YELLOW, 0.0);
                }
                Event::Flip => {
                    for i in 0..12 {
                        self.parts.push(Part {
                            x: cx + rf(-4.0, 4.0),
                            y: cy,
                            vx: rf(-0.3, 0.3),
                            vy: -p.grav * rf(0.5, 2.5),
                            life: 14 + i as u8,
                            c: if i % 2 == 0 { col::PINK } else { col::PURPLE },
                            g: 0.0,
                        });
                    }
                }
                Event::Grapple => {
                    if let Some(r) = p.rope {
                        self.burst(r.ax, r.ay, 6, 1.2, col::WHITE, 0.05);
                    }
                }
                Event::GrappleMiss => {}
                Event::Spring => {
                    self.shake = self.shake.max(1.5);
                    for _ in 0..10 {
                        self.parts.push(Part { x: cx + rf(-4.0, 4.0), y: feet, vx: rf(-0.4, 0.4), vy: rf(-2.5, -0.5), life: 18, c: col::YELLOW, g: 0.08 });
                    }
                }
                Event::Gem(_) => {
                    self.burst(cx, cy, 16, 2.0, col::SKY, 0.0);
                    self.burst(cx, cy, 8, 1.2, col::WHITE, 0.0);
                    self.flash = 3;
                }
                Event::Checkpoint(_) => self.burst(cx, cy - 6.0, 14, 1.6, col::LIME, 0.05),
                Event::Died(x, y) => {
                    self.shake = 5.0;
                    self.burst(x, y, 24, 2.6, CHAR_COL[w.ch], 0.1);
                    self.burst(x, y, 10, 1.5, col::WHITE, 0.1);
                }
                Event::Goal => {
                    self.flash = 6;
                    self.burst(cx, cy, 30, 2.5, col::PINK, 0.0);
                }
            }
        }
    }

    fn tick(&mut self, w: &World) {
        let p = &w.p;
        if p.dash_t > 0 && w.dead_t == 0 {
            let (cell, flags) = sprite_for(p, w.ch);
            self.ghosts.push(Ghost { x: p.x, y: p.y, flags, cell, life: 12 });
        }
        for g in &mut self.ghosts {
            g.life -= 1;
        }
        self.ghosts.retain(|g| g.life > 0);
        for q in &mut self.parts {
            q.x += q.vx;
            q.y += q.vy;
            q.vy += q.g;
            q.vx *= 0.96;
            q.life -= 1;
        }
        self.parts.retain(|q| q.life > 0);
        self.shake *= 0.85;
        self.flash = self.flash.saturating_sub(1);
    }

    fn draw_ghosts(&self) {
        for g in &self.ghosts {
            if g.life < 6 && g.life % 2 == 0 {
                continue;
            }
            let c = if g.life > 8 { col::WHITE } else if g.life > 4 { col::SKY } else { col::BLUE };
            for i in 1..16 {
                pal(i, c);
            }
            spr(g.cell as i32, g.x as i32 - 1, sprite_y(g.y, g.flags), g.flags);
            pal_reset();
        }
    }

    fn draw_parts(&self) {
        for q in &self.parts {
            if q.life > 14 {
                rectfill(q.x as i32, q.y as i32, 2, 2, q.c);
            } else {
                pset(q.x as i32, q.y as i32, q.c);
            }
        }
    }
}

fn sprite_for(p: &Player, ch: usize) -> (u8, u32) {
    let mut cell = CHAR0 + ch as u8 * 2;
    let moving = p.on_ground && p.vx.abs() > 0.2 && (p.walk / 6.0) as i32 % 2 == 1;
    if moving || (!p.on_ground && !p.clinging) {
        cell += 1;
    }
    if p.gliding {
        cell = GLIDE;
    }
    let facing = if p.clinging { p.wall as f32 } else { p.facing };
    let mut flags = if facing < 0.0 { FLIP_X } else { 0 };
    if p.grav < 0.0 {
        flags |= FLIP_Y;
    }
    (cell, flags)
}

fn sprite_y(y: f32, flags: u32) -> i32 {
    if flags & FLIP_Y != 0 { y as i32 } else { y as i32 - 1 }
}

fn draw_player(w: &World) {
    let p = &w.p;
    let (cx, cy) = p.center();
    if let Some(r) = p.rope {
        line(cx as i32, cy as i32, r.ax as i32, r.ay as i32, col::cube(4, 4, 3));
        circfill(r.ax as i32, r.ay as i32, 1, col::GREY);
    }
    if p.miss.0 > 0 {
        line(cx as i32, cy as i32, p.miss.1 as i32, p.miss.2 as i32, if p.miss.0 > 4 { col::GREY } else { col::SLATE });
    }
    let (cell, flags) = sprite_for(p, w.ch);
    spr(cell as i32, p.x as i32 - 1, sprite_y(p.y, flags), flags);
}

// -------------------------------------------------------------------- UI

const BAYER: [u8; 16] = [0, 8, 2, 10, 12, 4, 14, 6, 3, 11, 1, 9, 15, 7, 13, 5];

/// 4x4 ordered-dither pattern covering `k` of 16 pixels.
fn dither(k: u8) -> u16 {
    let mut bits = 0u16;
    for (i, &b) in BAYER.iter().enumerate() {
        if b >= k {
            bits |= 1 << (15 - i);
        }
    }
    bits
}

fn shade(x: i32, y: i32, w: i32, h: i32, k: u8, c: u32) {
    pattern(dither(k));
    rectfill(x, y, w, h, c);
    pattern(0);
}

fn small() {
    font(FONT_MICRO, 1);
}

fn big() {
    font(FONT_8X8, 1);
}

fn shadow_text(s: &str, x: i32, y: i32, c: u32) {
    text(s, x + 1, y + 1, col::NAVY);
    text(s, x, y, c);
}

fn centered(s: &str, y: i32, c: u32) {
    shadow_text(s, W / 2 - text_width(s) / 2, y, c);
}

fn time_str(frames: u32) -> StrBuf<16> {
    let mut s = StrBuf::<16>::new();
    let _ = core::fmt::Write::write_fmt(
        &mut s,
        format_args!("{}:{:02}.{:02}", frames / 3600, frames / 60 % 60, frames % 60 * 100 / 60),
    );
    s
}

/// Greedy word wrap at `cols` characters.
fn wrap_text(s: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut cur = String::new();
    for word in s.split(' ') {
        if !cur.is_empty() && cur.len() + 1 + word.len() > cols {
            lines.push(core::mem::take(&mut cur));
        }
        if !cur.is_empty() {
            cur.push(' ');
        }
        cur.push_str(word);
    }
    if !cur.is_empty() {
        lines.push(cur);
    }
    lines
}

fn gem_icon(x: i32, y: i32, got: bool) {
    if !got {
        for i in 1..16 {
            pal(i, col::SLATE);
        }
    }
    spr(GEM as i32, x, y, 0);
    pal_reset();
}

fn panel(x: i32, y: i32, w: i32, h: i32, border: u32) {
    rrectfill(x + 2, y + 2, w, h, 3, col::BLACK);
    rrectfill(x, y, w, h, 3, col::NAVY);
    rrect(x, y, w, h, 3, border);
}

// ------------------------------------------------------------------ save

const SAVE_VER: u8 = 1;

struct Progress {
    unlocked: usize,
    gems: [u8; levels::COUNT],
    best: [u32; levels::COUNT],
}

impl Progress {
    fn load() -> Progress {
        let mut p = Progress { unlocked: 1, gems: [0; levels::COUNT], best: [0; levels::COUNT] };
        let mut buf = [0u8; 4 + levels::COUNT * 5];
        if load(&mut buf) == Some(buf.len()) && buf[..3] == [b'S', b'6', SAVE_VER] {
            p.unlocked = (buf[3] as usize).clamp(1, levels::COUNT);
            for i in 0..levels::COUNT {
                p.gems[i] = buf[4 + i];
                let o = 4 + levels::COUNT + i * 4;
                p.best[i] = u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
            }
        }
        p
    }

    fn store(&self) {
        let mut buf = vec![b'S', b'6', SAVE_VER, self.unlocked as u8];
        buf.extend_from_slice(&self.gems);
        for b in self.best {
            buf.extend_from_slice(&b.to_le_bytes());
        }
        save(&buf);
    }

    fn total_gems(&self) -> u32 {
        self.gems.iter().map(|g| g.count_ones()).sum()
    }
}

// ------------------------------------------------------------------ game

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    Title,
    Select,
    Levels,
    Play,
}

struct Clear {
    time: u32,
    deaths: u32,
    gems: u32,
    new_best: bool,
}

struct Run {
    level: usize,
    w: World,
    tiles: Vec<u8>,
    fx: Fx,
    cam: (f32, f32),
    paused: bool,
    menu: usize,
    win_t: u32,
    clear: Option<Clear>,
}

struct Demo {
    ch: usize,
    w: World,
    script: Script,
    fx: Fx,
}

impl Demo {
    fn new(ch: usize) -> Demo {
        Demo { ch, w: World::new(demo::stage(), ch), script: demo::script(ch), fx: Fx::default() }
    }
}

/// Level select thumbnail.
struct MiniMap {
    img: Vec<u8>,
    w: i32,
    h: i32,
    name: &'static str,
    gems: Vec<(i32, i32)>,
}

struct Game {
    sheet: Vec<u8>,
    t: u32,
    scene: Scene,
    next: Option<Scene>,
    fade: u8,
    sel: usize,
    lsel: usize,
    progress: Progress,
    demo: Demo,
    demo_tiles: Vec<u8>,
    minimaps: Vec<MiniMap>,
    run: Option<Run>,
    sfx: crate::sfx::Sfx,
}

fn pad() -> Input {
    Input {
        left: btn(LEFT),
        right: btn(RIGHT),
        up: btn(UP),
        down: btn(DOWN),
        a: btn(BTN_A),
        a_pressed: btnp(BTN_A),
        b: btn(BTN_B),
        b_pressed: btnp(BTN_B),
    }
}

fn confirm() -> bool {
    btnp(BTN_A) || btnp(START)
}

const PAUSE_ITEMS: [&str; 4] = ["RESUME", "RESTART", "STAGES", "RUNNERS"];

impl Game {
    fn go(&mut self, s: Scene) {
        if self.next.is_none() {
            self.next = Some(s);
        }
    }

    fn start_run(&mut self) {
        let lvl = levels::load(self.lsel);
        let tiles = render_tiles(&lvl);
        let w = World::new(lvl, self.sel);
        let (cx, cy) = w.p.center();
        let cam = ((cx - W as f32 / 2.0).max(0.0), (cy - H as f32 / 2.0).max(0.0));
        self.run = Some(Run { level: self.lsel, w, tiles, fx: Fx::default(), cam, paused: false, menu: 0, win_t: 0, clear: None });
    }

    // ------------------------------------------------------------ update

    /// One frame of whichever scene is showing, including fades.
    fn step(&mut self) {
        // Fade out, switch scene, fade back in.
        if let Some(s) = self.next {
            self.fade += 2;
            if self.fade >= 16 {
                self.scene = s;
                self.next = None;
                match s {
                    Scene::Play => self.start_run(),
                    Scene::Select => self.demo = Demo::new(self.sel),
                    Scene::Levels => self.lsel = self.lsel.min(self.progress.unlocked - 1),
                    Scene::Title => {}
                }
            }
            return;
        }
        self.fade = self.fade.saturating_sub(2);
        match self.scene {
            Scene::Title => self.update_title(),
            Scene::Select => self.update_select(),
            Scene::Levels => self.update_levels(),
            Scene::Play => self.update_play(),
        }
    }


    fn update_title(&mut self) {
        if confirm() {
            self.go(Scene::Select);
        }
    }

    fn update_select(&mut self) {
        let (c, r) = (self.sel % 3, self.sel / 3);
        if btnp(LEFT) {
            self.sel = r * 3 + (c + 2) % 3;
        }
        if btnp(RIGHT) {
            self.sel = r * 3 + (c + 1) % 3;
        }
        if btnp(UP) || btnp(DOWN) {
            self.sel = (1 - r) * 3 + c;
        }
        if btnp(BTN_B) {
            self.go(Scene::Title);
        } else if confirm() {
            self.go(Scene::Levels);
        }
        if self.demo.ch != self.sel {
            self.demo = Demo::new(self.sel);
        }
        let d = &mut self.demo;
        match d.script.next() {
            Some(i) => {
                d.w.step(&i);
                d.fx.events(&d.w);
            }
            None => self.demo = Demo::new(self.sel),
        }
        let d = &mut self.demo;
        d.fx.tick(&d.w);
    }

    fn update_levels(&mut self) {
        let n = self.progress.unlocked;
        if btnp(UP) {
            self.lsel = (self.lsel + n - 1) % n;
        }
        if btnp(DOWN) {
            self.lsel = (self.lsel + 1) % n;
        }
        if btnp(BTN_B) {
            self.go(Scene::Select);
        } else if confirm() {
            self.go(Scene::Play);
        }
    }

    fn update_play(&mut self) {
        if let Some(s) = self.step_play() {
            self.go(s);
        }
    }

    /// One frame of play; returns the scene to switch to, if any.
    fn step_play(&mut self) -> Option<Scene> {
        let run = self.run.as_mut()?;
        if run.clear.is_some() {
            if confirm() {
                self.lsel = (run.level + 1).min(self.progress.unlocked - 1);
                return Some(Scene::Levels);
            }
            run.fx.tick(&run.w);
            return None;
        }
        if run.paused {
            if btnp(UP) {
                run.menu = (run.menu + PAUSE_ITEMS.len() - 1) % PAUSE_ITEMS.len();
            }
            if btnp(DOWN) {
                run.menu = (run.menu + 1) % PAUSE_ITEMS.len();
            }
            if btnp(START) || btnp(BTN_B) {
                run.paused = false;
                self.sfx.pause();
            } else if btnp(BTN_A) {
                match run.menu {
                    0 => {
                        run.paused = false;
                        self.sfx.pause();
                    }
                    1 => return Some(Scene::Play),
                    2 => return Some(Scene::Levels),
                    _ => return Some(Scene::Select),
                }
            }
            return None;
        }
        if btnp(START) {
            run.paused = true;
            run.menu = 0;
            self.sfx.pause();
            return None;
        }

        run.w.step(&pad());
        self.sfx.events(&run.w.events);
        run.fx.events(&run.w);
        run.fx.tick(&run.w);
        let mut dirty = false;
        for e in &run.w.events {
            if let Event::Gem(i) = *e {
                self.progress.gems[run.level] |= 1 << i;
                dirty = true;
            }
        }

        if run.w.won {
            run.win_t += 1;
            if run.win_t == 50 {
                let l = run.level;
                let time = run.w.frames;
                let new_best = self.progress.best[l] == 0 || time < self.progress.best[l];
                if new_best {
                    self.progress.best[l] = time;
                }
                self.progress.unlocked = self.progress.unlocked.max(l + 2).min(levels::COUNT);
                dirty = true;
                run.clear = Some(Clear { time, deaths: run.w.deaths, gems: self.progress.gems[l].count_ones(), new_best });
            }
        }
        if dirty {
            self.progress.store();
        }

        // Camera: look ahead in the facing direction, clamp to the level.
        let p = &run.w.p;
        let (cx, cy) = p.center();
        let tx = (cx + p.facing * 24.0 - W as f32 / 2.0).clamp(0.0, run.w.lvl.px_w() - W as f32);
        let ty = (cy - H as f32 / 2.0 - 8.0 * p.grav).clamp(0.0, (run.w.lvl.px_h() - H as f32).max(0.0));
        if run.w.dead_t == 0 || run.w.dead_t < 20 {
            run.cam.0 += (tx - run.cam.0) * 0.12;
            run.cam.1 += (ty - run.cam.1) * 0.12;
        }
        None
    }

    // -------------------------------------------------------------- draw

    fn draw_title(&self) {
        let t = self.t as f32;
        background(0, (t * 0.6, 0.0), self.t);
        // Ground strip.
        theme_pal(0);
        for x in 0..W / 8 + 1 {
            spr(GRASS as i32, x * 8, 152, 0);
            spr(DIRT as i32, x * 8, 160, 0);
            spr(DIRT2 as i32, x * 8, 168, 0);
        }
        pal_reset();
        // Six runners crossing the screen.
        for (i, def) in CHARS.iter().enumerate() {
            let speed = 0.5 + def.run * 0.45;
            let x = wrap(t * speed + i as f32 * 62.0, (W + 40) as f32) as i32 - 20;
            let hop = (math::sin(t * 0.08 + i as f32 * 1.7).abs() * 10.0) as i32;
            let mut cell = CHAR0 as i32 + i as i32 * 2 + ((self.t / 6 + i as u32) % 2) as i32;
            if i == 1 && hop > 6 {
                cell = GLIDE as i32;
            }
            spr(cell, x, 144 - hop, 0);
        }

        // Logo: one colour per letter, bobbing.
        font(FONT_8X8, 4);
        let word = "SIXFOLD";
        let x0 = W / 2 - 7 * 32 / 2;
        for (i, ch) in word.chars().enumerate() {
            let mut b = [0u8; 4];
            let s = ch.encode_utf8(&mut b);
            let x = x0 + i as i32 * 32;
            let y = 30 + (math::sin(t * 0.05 + i as f32 * 0.6) * 3.0) as i32;
            text(s, x + 3, y + 3, col::NAVY);
            text(s, x, y, CHAR_COL[i % 6]);
            text(s, x, y, CHAR_COL[i % 6]);
        }
        small();
        centered("SIX RUNNERS. SIX WAYS TO MOVE.", 70, col::WHITE);
        let total = self.progress.total_gems();
        big();
        if (self.t / 30).is_multiple_of(2) {
            centered("PRESS Z TO START", 96, col::YELLOW);
        }
        small();
        let mut s = StrBuf::<32>::new();
        let _ = core::fmt::Write::write_fmt(&mut s, format_args!("GEMS {}/{}", total, levels::COUNT * 5));
        gem_icon(W / 2 - 24, 113, total > 0);
        shadow_text(s.as_str(), W / 2 - 12, 115, col::WHITE);
        centered("ARROWS MOVE   Z JUMP   X SPECIAL   ENTER PAUSE", 128, col::cube(4, 5, 5));
    }

    fn draw_select(&self) {
        cls(col::NAVY);
        for y in (0..H).step_by(8) {
            shade(0, y, W, 1, 4, col::cube(1, 1, 2));
        }
        big();
        centered("CHOOSE YOUR RUNNER", 4, col::WHITE);

        for (i, def) in CHARS.iter().enumerate() {
            let (cx, cy) = (8 + (i as i32 % 3) * 104, 16 + (i as i32 / 3) * 46);
            let on = i == self.sel;
            let bg = if on { col::SLATE } else { col::cube(1, 1, 2) };
            rrectfill(cx, cy, 96, 42, 3, bg);
            if on {
                let blink = if (self.t / 8).is_multiple_of(2) { col::YELLOW } else { col::WHITE };
                rrect(cx - 1, cy - 1, 98, 44, 4, blink);
            } else {
                rrect(cx, cy, 96, 42, 3, col::cube(1, 1, 3));
            }
            let frame = if on { (self.t / 8) % 2 } else { 0 } as i32;
            let bob = if on { (math::sin(self.t as f32 * 0.15) * 2.0) as i32 } else { 0 };
            rectfill(cx + 5, cy + 34, 26, 2, col::BLACK);
            spr_ex(CHAR0 as i32 + i as i32 * 2 + frame, cx + 6, cy + 9 + bob, 1, 1, 3, 0);
            big();
            shadow_text(def.name, cx + 36, cy + 8, CHAR_COL[i]);
            small();
            for (j, l) in wrap_text(def.title, 14).iter().enumerate() {
                text(l, cx + 36, cy + 20 + j as i32 * 7, if on { col::WHITE } else { col::GREY });
            }
        }

        // Live demo of the highlighted runner.
        let (vx, vy, vw, vh) = (6, 110, 176, 64);
        rrect(vx - 2, vy - 2, vw + 4, vh + 4, 2, CHAR_COL[self.sel]);
        clip(vx, vy, vw, vh);
        gradient(vx, vy, vw, vh, col::cube(1, 1, 3), col::cube(2, 2, 4), true);
        camera(-vx, -vy);
        let d = &self.demo;
        draw_tiles(&self.demo_tiles, &d.w.lvl, (0, 0), (vw, vh));
        d.fx.draw_ghosts();
        if d.w.dead_t == 0 {
            draw_player(&d.w);
        }
        d.fx.draw_parts();
        camera(0, 0);
        noclip();

        let def = &CHARS[self.sel];
        let x = 192;
        small();
        for (j, l) in wrap_text(def.how, 30).iter().enumerate() {
            text(l, x, 111 + j as i32 * 7, col::YELLOW);
        }
        let jump_h = def.jump * def.jump / (2.0 * def.gravity);
        let stats = [("SPEED", def.run / 2.2), ("JUMP", jump_h / 35.0), ("AIR", def.air_control)];
        for (j, (name, v)) in stats.iter().enumerate() {
            let y = 135 + j as i32 * 10;
            text(name, x, y, col::GREY);
            let n = (v * 10.0 + 0.5) as i32;
            for k in 0..10 {
                let c = if k < n { CHAR_COL[self.sel] } else { col::cube(1, 1, 2) };
                rectfill(x + 26 + k * 9, y - 1, 7, 6, c);
            }
        }
        text("Z PICK   X BACK", x, 170, col::SLATE);
    }

    fn draw_levels(&self) {
        cls(col::NAVY);
        for y in (0..H).step_by(8) {
            shade(0, y, W, 1, 4, col::cube(1, 1, 2));
        }
        big();
        centered("CHOOSE A STAGE", 6, col::WHITE);
        spr_ex(CHAR0 as i32 + self.sel as i32 * 2 + ((self.t / 8) % 2) as i32, 10, 2, 1, 1, 2, 0);
        small();
        text(CHARS[self.sel].name, 30, 8, CHAR_COL[self.sel]);

        for i in 0..levels::COUNT {
            let y = 22 + i as i32 * 50;
            let on = i == self.lsel;
            let locked = i >= self.progress.unlocked;
            let m = &self.minimaps[i];
            let (mw, mh) = (m.w, m.h);
            panel(8, y, 304, 46, if on { col::YELLOW } else { col::cube(1, 1, 3) });
            let (mx, my) = (14, y + 23 - mh / 2);
            rectfill(mx - 1, my - 1, mw + 2, mh + 2, col::BLACK);
            if locked {
                for c in 1..=255 {
                    pal(c, col::cube(1, 1, 2));
                }
            }
            Image::new(&m.img, 8, mw, mh).draw(mx, my, 0);
            pal_reset();
            let x = 202;
            big();
            if locked {
                shadow_text("LOCKED", x, y + 6, col::SLATE);
                small();
                text("CLEAR THE STAGE ABOVE", x, y + 20, col::SLATE);
                continue;
            }
            text(m.name, x, y + 6, if on { col::WHITE } else { col::GREY });
            let mask = self.progress.gems[i];
            for g in 0..5 {
                gem_icon(x + g * 10, y + 18, mask & (1 << g) != 0);
            }
            small();
            let best = self.progress.best[i];
            if best > 0 {
                text!(x, y + 32, col::GREY, "BEST {}", time_str(best).as_str());
            } else {
                text("NOT CLEARED", x, y + 32, col::SLATE);
            }
            // Gem markers on the minimap.
            for (g, &(gx, gy)) in m.gems.iter().enumerate() {
                let got = mask & (1 << g) != 0;
                if got || (self.t / 10).is_multiple_of(2) {
                    pset(mx + gx, my + gy, if got { col::YELLOW } else { col::SKY });
                }
            }
        }
        small();
        centered("Z PLAY   X CHANGE RUNNER", 172, col::SLATE);
    }

    fn draw_play(&self) {
        let Some(run) = &self.run else { return };
        let w = &run.w;
        let shake = run.fx.shake;
        let (sx, sy) = if shake > 0.3 { (rf(-shake, shake), rf(-shake, shake)) } else { (0.0, 0.0) };
        let cam = ((run.cam.0 + sx) as i32, (run.cam.1 + sy) as i32);
        cls(col::NAVY);
        background(run.level, run.cam, self.t);

        camera(cam.0, cam.1);
        theme_pal(run.level);
        draw_tiles(&run.tiles, &w.lvl, cam, (W, H));
        pal_reset();

        // Checkpoints.
        for (i, &(tx, ty)) in w.lvl.checkpoints.iter().enumerate() {
            let (x, y) = (tx * 8 + 2, ty * 8 + 7);
            let on = w.checkpoint.is_some_and(|c| c >= i);
            rectfill(x - 2, y - 1, 6, 2, col::SLATE);
            line(x, y - 2, x, y - 15, col::GREY);
            let wave = (math::sin(self.t as f32 * 0.2 + i as f32) * 1.5) as i32;
            let c = if on { col::LIME } else { col::RED };
            trifill(x + 1, y - 15, x + 1, y - 9, x + 8 + wave, y - 12, c);
        }
        // Goal portal.
        let (gx, gy) = w.lvl.goal;
        let (px, py) = (gx * 8 + 4, gy * 8);
        ellipsefill(px, py, 5, 8, col::PURPLE);
        let ring = [col::PINK, col::SKY, col::WHITE, col::PINK];
        for k in 0..3 {
            let c = ring[((self.t / 5) as usize + k) % 4];
            ellipse(px, py, 5 - k as i32, 8 - k as i32 * 2, c);
        }
        if self.t.is_multiple_of(6) {
            let a = (hash(self.t as i32) % 628) as f32 / 100.0;
            pset(px + (math::cos(a) * 7.0) as i32, py + (math::sin(a) * 10.0) as i32, col::WHITE);
        }
        // Gems: bobbing; ones found on an earlier run are drawn as ghosts.
        let had = self.progress.gems[run.level];
        for (i, &(tx, ty)) in w.lvl.gems.iter().enumerate() {
            if w.gems[i] {
                continue;
            }
            let bob = (math::sin(self.t as f32 * 0.1 + i as f32) * 1.5) as i32;
            let (x, y) = (tx * 8, ty * 8 + bob);
            if had & (1 << i) != 0 {
                for c in 1..16 {
                    pal(c, col::SLATE);
                }
                pal(col::WHITE, col::GREY);
            }
            spr(GEM as i32, x, y, 0);
            pal_reset();
            if (self.t / 4 + i as u32 * 7).is_multiple_of(40) {
                pset(x + 1, y + 1, col::WHITE);
            }
        }

        run.fx.draw_ghosts();
        let show = w.dead_t == 0 && (run.win_t < 12 || run.win_t % 2 == 0) && run.win_t < 24;
        if show {
            draw_player(w);
        }
        run.fx.draw_parts();
        camera(0, 0);
        if run.fx.flash > 0 {
            shade(0, 0, W, H, run.fx.flash * 2, col::WHITE);
        }

        // HUD.
        rectfill(0, 0, W, 11, col::NAVY);
        line(0, 11, W, 11, col::BLACK);
        spr(CHAR0 as i32 + w.ch as i32 * 2, 2, 2, 0);
        small();
        text(w.def().name, 12, 3, CHAR_COL[w.ch]);
        let got = (0..w.gems.len()).filter(|&i| w.gems[i] || had & (1 << i) != 0).count();
        gem_icon(46, 1, true);
        text!(56, 3, col::WHITE, "{}/5", got);
        text!(80, 3, col::WHITE, "{}", time_str(w.frames).as_str());
        text!(124, 3, col::PINK, "x{}", w.deaths);
        let name = w.lvl.name;
        text(name, W - text_width(name) - 4, 3, col::GREY);

        if let Some(c) = &run.clear {
            shade(0, 0, W, H, 8, col::BLACK);
            panel(90, 40, 140, 96, col::YELLOW);
            big();
            centered("STAGE CLEAR!", 50, col::YELLOW);
            small();
            text("TIME", 104, 70, col::GREY);
            text(time_str(c.time).as_str(), 140, 70, col::WHITE);
            if c.new_best {
                text("NEW BEST!", 140, 78, if (self.t / 8).is_multiple_of(2) { col::LIME } else { col::YELLOW });
            }
            text("FALLS", 104, 90, col::GREY);
            text!(140, 90, col::WHITE, "{}", c.deaths);
            text("GEMS", 104, 102, col::GREY);
            for g in 0..5 {
                gem_icon(140 + g * 10, 100, (self.progress.gems[run.level] >> g) & 1 != 0);
            }
            text!(192, 102, col::WHITE, "{}/5", c.gems);
            centered("Z CONTINUE", 122, col::WHITE);
        } else if run.paused {
            shade(0, 0, W, H, 8, col::BLACK);
            panel(110, 50, 100, 70, col::WHITE);
            big();
            centered("PAUSED", 58, col::WHITE);
            for (i, item) in PAUSE_ITEMS.iter().enumerate() {
                let y = 74 + i as i32 * 11;
                let on = i == run.menu;
                small();
                if on {
                    text(">", 122, y, col::YELLOW);
                }
                text(item, 130, y, if on { col::YELLOW } else { col::GREY });
            }
        }
    }
}

impl Cart for Game {
    fn init() -> Self {
        set_mode(W, H, Mode::Indexed);
        let sheet = build_sheet();
        let rows = sheet.len() as i32 / 64;
        let demo_tiles = render_tiles(&demo::stage());
        let minimaps = (0..levels::COUNT)
            .map(|i| {
                let l = levels::load(i);
                MiniMap { img: minimap(&l, i), w: l.w, h: l.h, name: l.name, gems: l.gems.clone() }
            })
            .collect();
        let g = Game {
            sheet,
            t: 0,
            scene: Scene::Title,
            next: None,
            fade: 16,
            sel: 0,
            lsel: 0,
            progress: Progress::load(),
            demo: Demo::new(0),
            demo_tiles,
            minimaps,
            run: None,
            sfx: Default::default(),
        };
        Image::new(&g.sheet, 8, 64, rows * 8).use_as_sheet(8, 8);
        g
    }

    fn update(&mut self) {
        self.t += 1;
        self.sfx.tick();
        let menu = |g: &Game| (g.sel, g.lsel, g.run.as_ref().map_or(0, |r| r.menu));
        let before = (menu(self), self.next.is_some());
        self.step();
        let after = (menu(self), self.next.is_some());
        if !before.1 && after.1 {
            // A scene change: going back is a lower blip.
            if btnp(BTN_B) {
                self.sfx.menu_back();
            } else {
                self.sfx.menu_ok();
            }
        } else if after.0 != before.0 {
            self.sfx.menu_move();
        }
    }

    fn draw(&mut self) {
        pattern(0);
        match self.scene {
            Scene::Title => self.draw_title(),
            Scene::Select => self.draw_select(),
            Scene::Levels => self.draw_levels(),
            Scene::Play => self.draw_play(),
        }
        if self.fade > 0 {
            shade(0, 0, W, H, self.fade, col::BLACK);
        }
    }
}

cart!(Game);
