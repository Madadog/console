//! Presentation and game flow: sprites, tiles, backgrounds, effects, menus.
//! Everything that touches the console lives here; rules live in `sim`.

use crate::sim::{beam_off_left, beam_on, FAN_REACH, Event, Input, Kind, Level, Player, Power, Script, Tile, World, CHARS, CRUMBLE_FRAMES, EH, EW, PH, PLAT_H, PW, STAR_FRAMES, BOOTS_FRAMES, TILE};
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
const CRUMBLE: u8 = 22;
/// Four frames of conveyor belt.
const BELT: u8 = 23;
const ICE: u8 = 27;
/// Two frames each.
const WALKER: u8 = 28;
const SPIKY: u8 = 30;
const BAT: u8 = 32;
const TURRET: u8 = 34;
/// Power-ups, in `Power` order.
const POWER0: u8 = 35;
const PLATFORM: u8 = 39;
const FAN: u8 = 40;
const SHADE: u8 = 42;
const CELLS: usize = 44;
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
static ART: [[u8; 64]; GLIDE as usize + 1] = [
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

/// Art for the cells after `GLIDE` (belts are generated).
#[rustfmt::skip]
static ART2: [(u8, [u8; 64]); 18] = [
    (CRUMBLE, art("65555556
                   5535d535
                   55355555
                   3333.333
                   5d553552
                   55535553
                   35553555
                   33.33333")),
    (ICE, art("77777777
               7ccccc7c
               cc7ccccc
               ccccc7cc
               cbcccccc
               cccbcccb
               bcccbccc
               bbbbbbbb")),
    // A beetle (faces left).
    (WALKER, art("........
                  ..4444..
                  .474444.
                  44444444
                  4d44d444
                  11111111
                  .1.11.1.
                  1..1..1.")),
    (WALKER + 1, art("........
                      ..4444..
                      .474444.
                      44444444
                      4d44d444
                      11111111
                      1.1..1.1
                      .1....1.")),
    // A hedgehog with a back full of spines (faces left).
    (SPIKY, art("..7.7.7.
                 .7.777.7
                 77222227
                 22222222
                 2d172222
                 22222222
                 .2....2.
                 22...22.")),
    (SPIKY + 1, art(".7.7.7..
                     7.777.7.
                     77222227
                     22222222
                     2d172222
                     22222222
                     ..2..2..
                     .22.22..")),
    // A bat, wings up then down.
    (BAT, art("2......2
               22....22
               222..222
               22222222
               .227722.
               ..2172..
               ...22...
               ........")),
    (BAT + 1, art("........
                   ........
                   ...22...
                   .222222.
                   22277222
                   22.17.22
                   2..22..2
                   ........")),
    // A cannon pointing left.
    (TURRET, art("........
                  ..eeee..
                  .edddde.
                  44ddd7de
                  44dddd1e
                  .edddde.
                  eeeeeeee
                  11111111")),
    // Shield, orb, boots, star.
    (POWER0, art("..cccc..
                  .c77.cc.
                  c77...bc
                  c7.....c
                  c......c
                  cb....bc
                  .cbbbbc.
                  ..cccc..")),
    (POWER0 + 1, art("...ff...
                      ..f77f..
                      .f77fff.
                      ff7fffff
                      ffffff2f
                      .fff2f2.
                      ..f22f..
                      ...ff...")),
    (POWER0 + 2, art("........
                      ..55..7.
                      ..55.77.
                      ..5577..
                      ..555...
                      .5555555
                      55555555
                      33333333")),
    (POWER0 + 3, art("...66...
                      ...66...
                      66666666
                      .667766.
                      ..6666..
                      .66..66.
                      .6....6.
                      ........")),
    (PLATFORM, art("dddddddd
                    d7dddd7d
                    eeeeeeee
                    1e1e1e1e
                    11111111
                    ........
                    ........
                    ........")),
    // A floor fan, two blade positions.
    (FAN, art("eddddddd
               d7.d.7.e
               d.7d7..e
               ddd7ddde
               d.7d7..e
               d7.d.7.e
               eeeeeee1
               1e1e1e11")),
    (FAN + 1, art("eddddddd
                   d..7...e
                   d..7...e
                   d77777de
                   d..7...e
                   d..7...e
                   eeeeeee1
                   1e1e1e11")),
    // A shade: dozing, then awake and hunting (faces left).
    (SHADE, art("..eeee..
                 .eeeeee.
                 eeeeeeee
                 e11ee11e
                 eeeeeeee
                 eeeeeeee
                 e.ee.eee
                 ...e..e.")),
    (SHADE + 1, art("..2222..
                     .222222.
                     27722772
                     24722472
                     22222222
                     22111222
                     2.22.222
                     2..2..2.")),
];

/// Conveyor belt frame `k` (0..4): stripes that shift one pixel per frame.
fn belt(k: usize) -> [u8; 64] {
    let mut c = [0u8; 64];
    for x in 0..8 {
        let stripe = if (x + 8 - k) % 4 < 2 { col::YELLOW } else { col::SLATE } as u8;
        let roller = if x % 2 == 1 { col::GREY } else { col::NAVY } as u8;
        let rows = [col::GREY as u8, stripe, stripe, col::SLATE as u8, roller, roller, col::SLATE as u8, col::NAVY as u8];
        for (y, v) in rows.iter().enumerate() {
            c[y * 8 + x] = *v;
        }
    }
    c
}

fn build_sheet() -> Vec<u8> {
    let rows = CELLS.div_ceil(8);
    let mut sheet = vec![0u8; 64 * rows * 8];
    let mut cells: Vec<(usize, [u8; 64])> = ART.iter().copied().enumerate().collect();
    cells.extend(ART2.iter().map(|&(n, a)| (n as usize, a)));
    cells.extend((0..4).map(|k| (BELT as usize + k, belt(k))));
    for (n, cell) in cells.iter().map(|(n, c)| (*n, c)) {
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

static THEMES: [Theme; levels::COUNT] = [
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
    // FOUNDRY: rusted iron with steel plates on top.
    Theme {
        remap: &[
            (col::LIME, col::WHITE),
            (col::GREEN, col::GREY),
            (DIRT_D, col::cube(1, 0, 0)),
            (DIRT_M, col::cube(2, 1, 0)),
            (DIRT_L, col::cube(3, 1, 0)),
        ],
        top: col::GREY,
        fill: col::cube(2, 1, 0),
    },
    // GLACIER: snow over blue ice-rock.
    Theme {
        remap: &[
            (col::LIME, col::WHITE),
            (col::GREEN, col::cube(4, 5, 5)),
            (DIRT_D, col::cube(0, 1, 2)),
            (DIRT_M, col::cube(1, 2, 3)),
            (DIRT_L, col::cube(2, 3, 4)),
        ],
        top: col::WHITE,
        fill: col::cube(1, 2, 3),
    },
    // CITADEL: dark violet stone with moss.
    Theme {
        remap: &[
            (col::LIME, col::PINK),
            (col::GREEN, col::PURPLE),
            (DIRT_D, col::cube(1, 0, 1)),
            (DIRT_M, col::cube(1, 1, 2)),
            (DIRT_L, col::cube(2, 1, 3)),
        ],
        top: col::PURPLE,
        fill: col::cube(1, 1, 2),
    },
    // MARSH: moss over dark peat.
    Theme {
        remap: &[
            (col::LIME, col::cube(3, 4, 1)),
            (col::GREEN, col::cube(1, 3, 1)),
            (DIRT_D, col::cube(0, 1, 1)),
            (DIRT_M, col::cube(1, 2, 2)),
            (DIRT_L, col::cube(2, 3, 2)),
        ],
        top: col::cube(1, 3, 1),
        fill: col::cube(1, 2, 2),
    },
    // DUNES: sun-bleached sandstone.
    Theme {
        remap: &[
            (col::LIME, col::cube(5, 5, 3)),
            (col::GREEN, col::cube(5, 4, 2)),
            (DIRT_D, col::cube(3, 2, 1)),
            (DIRT_M, col::cube(4, 3, 1)),
            (DIRT_L, col::cube(5, 4, 2)),
        ],
        top: col::cube(5, 4, 2),
        fill: col::cube(4, 3, 1),
    },
    // ZENITH: starlit plating.
    Theme {
        remap: &[
            (col::LIME, col::WHITE),
            (col::GREEN, col::SKY),
            (DIRT_D, col::cube(0, 0, 2)),
            (DIRT_M, col::cube(1, 1, 3)),
            (DIRT_L, col::cube(2, 2, 5)),
        ],
        top: col::SKY,
        fill: col::cube(1, 1, 3),
    },
];

fn theme_pal(level: usize) {
    for &(a, b) in THEMES[level.min(levels::COUNT - 1)].remap {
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
                Tile::BeltL | Tile::BeltR => BELT,
                Tile::Ice => ICE,
                Tile::Fan => FAN,
                // Crumbling blocks and beams are drawn one by one; stops are invisible.
                Tile::Crumble | Tile::Stop | Tile::Beam | Tile::Empty => EMPTY,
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
                Tile::Crumble => col::ORANGE,
                Tile::BeltL | Tile::BeltR => col::GREY,
                Tile::Ice => col::SKY,
                Tile::Fan => col::WHITE,
                Tile::Beam => col::YELLOW,
                Tile::Stop | Tile::Empty => 0,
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
        3 => {
            // Furnace glow behind rows of works, smoke and sparks.
            gradient(0, 0, W, 90 + vy, col::cube(1, 0, 0), col::cube(3, 1, 0), true);
            gradient(0, 90 + vy, W, H, col::cube(3, 1, 0), col::cube(5, 2, 0), true);
            for layer in 0..2 {
                let par = 0.15 + layer as f32 * 0.2;
                let c = if layer == 0 { col::cube(2, 0, 0) } else { col::cube(1, 0, 0) };
                let span = 520.0;
                for i in 0..9 {
                    let h = hash(i + 40 + layer * 20);
                    let x = wrap(h as f32 % span - cam.0 * par, span) as i32 - 60;
                    let w = 30 + h % 40;
                    let top = 70 + layer * 25 + (h >> 4) % 40 + vy;
                    rectfill(x, top, w, H, c);
                    let cx = x + w / 3;
                    rectfill(cx, top - 26, 5, 26, c);
                    // Smoke drifting up from the stack.
                    for k in 0..4 {
                        let rise = ((t as i32 / 2 + k * 18 + h % 30) % 72) as f32;
                        let r = 2 + (rise / 14.0) as i32;
                        let sx = cx + 2 + (math::sin(rise * 0.08 + i as f32) * 4.0) as i32;
                        if layer == 0 {
                            circfill(sx, top - 28 - rise as i32, r, col::cube(2, 1, 1));
                        }
                    }
                    if layer == 1 {
                        for wy in 0..3 {
                            let lit = (h >> (wy + 2)) & 1 == 1;
                            if lit {
                                rectfill(x + 6, top + 8 + wy * 12, w - 12, 3, col::cube(5, 3, 0));
                            }
                        }
                    }
                }
            }
            // Pipes along the roof.
            let py = 24 + vy;
            rectfill(0, py, W, 4, col::cube(2, 1, 1));
            line(0, py, W, py, col::cube(3, 2, 2));
            let off = wrap(cam.0 * 0.6, 40.0) as i32;
            for x in (-off..W).step_by(40) {
                rectfill(x, py - 1, 3, 6, col::cube(3, 2, 2));
            }
            for i in 0..24 {
                let h = hash(i + 700);
                let life = (t as i32 + h % 97) % 97;
                let x = wrap(h as f32 % 360.0 - cam.0 * 0.5, 360.0) as i32 - 20;
                let y = 170 - life * 2 + vy;
                pset(x + (math::sin((life + i) as f32 * 0.2) * 2.0) as i32, y, if life % 6 < 3 { col::YELLOW } else { col::ORANGE });
            }
        }
        4 => {
            // Night sky with an aurora over icy peaks, and snow.
            gradient(0, 0, W, H, col::cube(0, 0, 1), col::cube(0, 2, 3), true);
            for i in 0..30 {
                let h = hash(i + 1200);
                pset(wrap(h as f32 % 360.0 - cam.0 * 0.03, 360.0) as i32 - 20, (h >> 8) % 60 + vy, col::WHITE);
            }
            let cols = [col::TEAL, col::LIME, col::cube(1, 5, 4), col::SKY];
            for x in (0..W).step_by(2) {
                let fx = x as f32 + cam.0 * 0.08;
                let y = 22 + vy + (math::sin(fx * 0.025 + tf * 0.012) * 10.0 + math::sin(fx * 0.061 - tf * 0.02) * 5.0) as i32;
                let len = 14 + (math::sin(fx * 0.04 + tf * 0.03) * 8.0) as i32;
                let c = cols[((fx * 0.02 + tf * 0.004) as usize) % 4];
                pattern(dither(6));
                line(x, y, x, y + len, c);
                pattern(0);
                pset(x, y, c);
            }
            for (layer, (par, base, c, cap)) in
                [(0.15, 120, col::cube(1, 2, 3), col::cube(4, 5, 5)), (0.35, 150, col::cube(1, 1, 2), col::cube(3, 4, 5))].iter().enumerate()
            {
                let span = 420.0;
                for i in 0..8 {
                    let h = hash(i + 1500 + layer as i32 * 30);
                    let x = wrap(h as f32 % span - cam.0 * par, span) as i32 - 60;
                    let half = 30 + h % 30;
                    let top = base - 30 - (h >> 5) % 40 + vy;
                    trifill(x - half, base + vy + 40, x + half, base + vy + 40, x, top, *c);
                    trifill(x - half / 4, top + half / 2 - 2, x + half / 4, top + half / 2 - 2, x, top, *cap);
                }
            }
            for i in 0..40 {
                let h = hash(i + 1800);
                let fall = ((t as i32 / 2 + h % 180) % 180) as f32;
                let x = wrap(h as f32 % 340.0 - cam.0 * 0.4 + math::sin(fall * 0.05 + i as f32) * 6.0, 340.0) as i32 - 10;
                pset(x, fall as i32 - 5, if i % 3 == 0 { col::WHITE } else { col::cube(4, 5, 5) });
            }
        }
        5 => {
            // A castle under a big moon.
            gradient(0, 0, W, H, col::BLACK, col::cube(1, 0, 2), true);
            for i in 0..40 {
                let h = hash(i + 2100);
                if !(t / 7 + i as u32).is_multiple_of(23) {
                    pset(wrap(h as f32 % 380.0 - cam.0 * 0.04, 380.0) as i32 - 30, (h >> 8) % 90 + vy, col::cube(4, 4, 5));
                }
            }
            let (mx, my) = (230 - (cam.0 * 0.04) as i32, 46 + vy);
            circfill(mx, my, 26, col::cube(4, 4, 3));
            circfill(mx, my, 24, col::cube(5, 5, 4));
            circfill(mx - 8, my - 5, 5, col::cube(4, 4, 3));
            circfill(mx + 7, my + 8, 3, col::cube(4, 4, 3));
            for (layer, (par, base, c)) in [(0.2, 130, col::cube(1, 0, 1)), (0.4, 150, col::BLACK)].iter().enumerate() {
                let span = 480.0;
                for i in 0..7 {
                    let h = hash(i + 2300 + layer as i32 * 40);
                    let x = wrap(h as f32 % span - cam.0 * par, span) as i32 - 60;
                    let w = 16 + h % 18;
                    let top = base - 40 - (h >> 6) % 50 + vy;
                    rectfill(x, top, w, H, *c);
                    trifill(x - 3, top, x + w + 3, top, x + w / 2, top - 14 - h % 10, *c);
                    // Battlements on the wall between towers.
                    let wall = base - 10 + vy;
                    rectfill(x + w, wall, 50, H, *c);
                    for k in 0..6 {
                        rectfill(x + w + k * 9, wall - 4, 5, 4, *c);
                    }
                    if layer == 0 && (h >> 3) % 3 != 0 {
                        let lit = if (t / 40 + i as u32).is_multiple_of(9) { col::ORANGE } else { col::YELLOW };
                        rectfill(x + w / 2 - 1, top + 12, 2, 4, lit);
                    }
                }
            }
        }
        6 => {
            // A misty bog at dusk: dead trees, reeds and fireflies.
            gradient(0, 0, W, 100 + vy, col::cube(0, 1, 1), col::cube(1, 3, 2), true);
            gradient(0, 100 + vy, W, H, col::cube(1, 3, 2), col::cube(3, 4, 2), true);
            circfill(70 - (cam.0 * 0.03) as i32, 50 + vy, 16, col::cube(4, 5, 3));
            hills(cam.0, 0.15, 118 + vy, 10.0, 3.0, col::cube(1, 2, 2));
            let span = 460.0;
            for i in 0..9 {
                let h = hash(i + 2600);
                let x = wrap(h as f32 % span - cam.0 * 0.3, span) as i32 - 50;
                let top = 70 + (h >> 4) % 40 + vy;
                let c = col::cube(0, 1, 1);
                rectfill(x, top, 3, H, c);
                line(x + 1, top + 10, x - 8, top - 2 + h % 6, c);
                line(x + 1, top + 18, x + 10, top + 6 + h % 5, c);
                line(x + 1, top + 4, x + 6, top - 8, c);
            }
            hills(cam.0, 0.45, 156 + vy, 6.0, 9.0, col::cube(0, 2, 1));
            // Mist bands.
            for k in 0..3 {
                let y = 104 + k * 18 + vy;
                let off = wrap(cam.0 * (0.2 + k as f32 * 0.1) + tf * 0.2, 64.0) as i32;
                pattern(dither(5));
                for x in (-off..W).step_by(64) {
                    ellipsefill(x + 20, y, 30, 3, col::cube(3, 4, 3));
                }
                pattern(0);
            }
            for i in 0..18 {
                let h = hash(i + 2800);
                let x = wrap(h as f32 % 360.0 - cam.0 * 0.5 + math::sin(tf * 0.02 + i as f32) * 8.0, 360.0) as i32 - 20;
                let y = 60 + (h >> 7) % 100 + vy + (math::sin(tf * 0.03 + i as f32 * 2.0) * 5.0) as i32;
                if (t / 10 + i as u32) % 5 < 3 {
                    pset(x, y, col::cube(5, 5, 2));
                }
            }
        }
        7 => {
            // Desert noon: a huge sun, pyramids and rolling dunes.
            gradient(0, 0, W, 90 + vy, col::cube(2, 4, 5), col::cube(5, 5, 3), true);
            gradient(0, 90 + vy, W, H, col::cube(5, 5, 3), col::cube(5, 3, 1), true);
            let (sx, sy) = (236 - (cam.0 * 0.03) as i32, 44 + vy);
            circfill(sx, sy, 24, col::cube(5, 5, 3));
            circfill(sx, sy, 20, col::cube(5, 5, 4));
            circfill(sx, sy, 15, col::WHITE);
            let span = 520.0;
            for i in 0..4 {
                let h = hash(i + 3100);
                let x = wrap(h as f32 % span - cam.0 * 0.12, span) as i32 - 80;
                let half = 28 + h % 26;
                let base = 128 + vy;
                trifill(x - half, base, x + half, base, x, base - half, col::cube(4, 3, 2));
                trifill(x, base, x + half, base, x, base - half, col::cube(3, 2, 1));
            }
            hills(cam.0, 0.22, 126 + vy, 9.0, 2.0, col::cube(5, 4, 2));
            hills(cam.0, 0.4, 144 + vy, 11.0, 6.0, col::cube(4, 3, 1));
            hills(cam.0, 0.62, 162 + vy, 7.0, 11.0, col::cube(3, 2, 1));
            // Blown sand.
            for i in 0..26 {
                let h = hash(i + 3300);
                let x = wrap(h as f32 % 360.0 - cam.0 * 0.5 + tf * (0.8 + (h % 3) as f32 * 0.3), 360.0) as i32 - 20;
                let y = 96 + (h >> 7) % 80 + vy + (math::sin(tf * 0.05 + i as f32) * 2.0) as i32;
                line(x, y, x + 2, y, col::cube(5, 5, 4));
            }
        }
        8 => {
            // Above the sky: stars, a ringed world and drifting dust.
            gradient(0, 0, W, H, col::BLACK, col::cube(0, 0, 2), true);
            for band in 0..3 {
                let y = 40 + band * 44 + vy;
                pattern(dither(3 + band as u8));
                for x in (0..W).step_by(4) {
                    let fx = x as f32 + cam.0 * 0.06;
                    let dy = (math::sin(fx * 0.02 + band as f32 * 2.0) * 12.0) as i32;
                    rectfill(x, y + dy, 4, 10 + band * 3, [col::cube(1, 0, 2), col::cube(0, 1, 2), col::cube(2, 0, 2)][band as usize]);
                }
                pattern(0);
            }
            for i in 0..70 {
                let h = hash(i + 3600);
                let par = 0.02 + (i % 3) as f32 * 0.03;
                let x = wrap(h as f32 % 380.0 - cam.0 * par, 380.0) as i32 - 30;
                let y = (h >> 8) % 190 + vy;
                if !(t / 5 + i as u32).is_multiple_of(19) {
                    pset(x, y, [col::WHITE, col::cube(3, 3, 5), col::cube(5, 5, 3)][i as usize % 3]);
                }
            }
            let (px, py) = (90 - (cam.0 * 0.05) as i32, 62 + vy);
            pattern(dither(8));
            ellipse(px, py, 44, 9, col::cube(4, 4, 5));
            ellipse(px, py, 40, 8, col::cube(3, 3, 5));
            pattern(0);
            circfill(px, py, 24, col::cube(1, 2, 4));
            circfill(px - 3, py - 3, 20, col::cube(2, 3, 5));
            ellipsefill(px - 4, py - 8, 12, 3, col::cube(3, 4, 5));
            ellipsefill(px + 3, py + 6, 14, 3, col::cube(1, 2, 4));
            clip(0, py, W, H);
            ellipse(px, py, 44, 9, col::cube(4, 4, 5));
            ellipse(px, py, 40, 8, col::cube(3, 3, 5));
            noclip();
            circfill(250 - (cam.0 * 0.08) as i32, 120 + vy, 7, col::cube(4, 3, 3));
            circfill(248 - (cam.0 * 0.08) as i32, 118 + vy, 2, col::cube(3, 2, 2));
            // Girders of the station, far below.
            let off = wrap(cam.0 * 0.3, 48.0) as i32;
            for x in (-off..W).step_by(48) {
                rectfill(x, 164 + vy, 3, H, col::cube(0, 0, 1));
                line(x, 164 + vy, x + 48, 176 + vy, col::cube(0, 0, 1));
            }
            rectfill(0, 164 + vy, W, 2, col::cube(0, 1, 2));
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
                Event::Stomp(x, y) => {
                    self.shake = self.shake.max(1.5);
                    self.burst(x, y, 10, 1.6, col::WHITE, 0.08);
                    self.burst(x, y + 2.0, 6, 1.0, col::YELLOW, 0.08);
                }
                Event::Kill(x, y) => {
                    self.shake = self.shake.max(2.0);
                    self.burst(x, y, 14, 2.2, col::YELLOW, 0.05);
                    self.burst(x, y, 8, 1.4, CHAR_COL[w.ch], 0.05);
                }
                Event::Hurt => {
                    self.shake = 4.0;
                    self.flash = 2;
                    self.burst(cx, cy, 18, 2.4, col::SKY, 0.06);
                }
                Event::Power(k) => {
                    self.flash = 2;
                    self.burst(cx, cy, 16, 1.8, POWER_COL[k as usize], 0.0);
                }
                Event::Crack(tx, ty) => {
                    let (x, y) = (tx as f32 * TILE + 4.0, ty as f32 * TILE);
                    for _ in 0..3 {
                        self.parts.push(Part { x: x + rf(-4.0, 4.0), y, vx: rf(-0.3, 0.3), vy: rf(-0.6, 0.0), life: 10, c: col::ORANGE, g: 0.1 });
                    }
                }
                Event::Crumble(tx, ty) => {
                    let (x, y) = (tx as f32 * TILE, ty as f32 * TILE);
                    for i in 0..10 {
                        let c = if i % 2 == 0 { col::ORANGE } else { col::WINE };
                        self.parts.push(Part { x: x + rf(0.0, 8.0), y: y + rf(0.0, 8.0), vx: rf(-0.5, 0.5), vy: rf(-0.5, 0.5), life: 26, c, g: 0.15 });
                    }
                }
                Event::Shoot(x, y) => {
                    for _ in 0..4 {
                        self.parts.push(Part { x, y, vx: rf(-0.6, 0.0), vy: rf(-0.4, 0.4), life: 10, c: col::GREY, g: 0.0 });
                    }
                }
            }
        }
    }

    fn tick(&mut self, w: &World) {
        let p = &w.p;
        let trail = p.boots_t > 0 && p.vx.abs() > 1.6 && w.frames.is_multiple_of(3);
        if (p.dash_t > 0 || trail) && w.dead_t == 0 {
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

/// Colour of each power-up's sparkle, in `Power` order.
const POWER_COL: [u32; 4] = [col::SKY, col::PINK, col::ORANGE, col::YELLOW];

fn draw_player(w: &World, t: u32) {
    let p = &w.p;
    // Blink while the shield's mercy lasts.
    if p.hurt_t > 0 && (t / 3).is_multiple_of(2) {
        return;
    }
    let (cx, cy) = p.center();
    if let Some(r) = p.rope {
        line(cx as i32, cy as i32, r.ax as i32, r.ay as i32, col::cube(4, 4, 3));
        circfill(r.ax as i32, r.ay as i32, 1, col::GREY);
    }
    if p.miss.0 > 0 {
        line(cx as i32, cy as i32, p.miss.1 as i32, p.miss.2 as i32, if p.miss.0 > 4 { col::GREY } else { col::SLATE });
    }
    let (cell, flags) = sprite_for(p, w.ch);
    if p.star_t > 0 {
        // Rainbow while starry (calming down as it runs out).
        let fast = p.star_t > 90 || (t / 4).is_multiple_of(2);
        if fast {
            let rainbow = [col::RED, col::ORANGE, col::YELLOW, col::LIME, col::SKY, col::PINK];
            for i in 1..16 {
                pal(i, rainbow[((t / 3) as usize + i as usize) % 6]);
            }
            pal(col::WHITE, col::WHITE);
            pal(col::NAVY, col::NAVY);
        }
    }
    spr(cell as i32, p.x as i32 - 1, sprite_y(p.y, flags), flags);
    pal_reset();
    if p.shield {
        let (cx, cy) = (cx as i32, cy as i32);
        let c = if (t / 6).is_multiple_of(2) { col::SKY } else { col::WHITE };
        pattern(dither(6));
        circ(cx, cy, 7, c);
        pattern(0);
        pset(cx - 4, cy - 5, col::WHITE);
    }
}

/// Moving platforms, crumbling blocks, power-ups, enemies and shots.
fn draw_things(w: &World, t: u32) {
    for pl in &w.platforms {
        let (x, y) = (pl.x as i32, pl.y as i32);
        let n = (pl.w / TILE) as i32;
        for i in 0..n {
            spr(PLATFORM as i32, x + i * 8, y, 0);
        }
        let _ = PLAT_H;
    }
    for &(tx, ty) in &w.lvl.crumbles {
        let state = w.crumbling.iter().find(|c| c.tx == tx && c.ty == ty).map(|c| c.t);
        let (x, y) = (tx * 8, ty * 8);
        if w.lvl.tile(tx, ty) == Tile::Crumble {
            // Shake harder as it's about to go.
            let dx = match state {
                Some(k) if k > 0 && k < CRUMBLE_FRAMES - 6 => ((t as i32 + tx) % 3) - 1,
                _ => 0,
            };
            spr(CRUMBLE as i32, x + dx, y, 0);
        } else if state.is_some_and(|k| k > -40) && (t / 3).is_multiple_of(2) {
            pattern(dither(10));
            rect(x, y, 8, 8, col::ORANGE);
            pattern(0);
        }
    }
    // Fans: streaks of air rising as far as the draft reaches.
    for (i, &(tx, ty)) in w.lvl.fans.iter().enumerate() {
        let reach = (1..=FAN_REACH)
            .take_while(|&k| matches!(w.lvl.tile(tx, ty - k), Tile::Empty | Tile::Stop | Tile::Beam | Tile::OneWay))
            .count() as i32;
        if (t / 3).is_multiple_of(2) {
            spr(FAN as i32 + 1, tx * 8, ty * 8, 0);
        }
        let span = reach * 8;
        if span > 0 {
            for k in 0..2 {
                let h = hash(i as i32 * 7 + k + 50);
                let rise = (t as i32 * 2 + h % span + k * span / 2) % span;
                let x = tx * 8 + 1 + (h >> 4) % 6;
                let y = ty * 8 - 1 - rise;
                let c = if rise > span * 2 / 3 { col::cube(2, 3, 4) } else { col::WHITE };
                line(x, y, x, y - 3, c);
            }
        }
    }
    // Zapper beams between their emitters.
    for &(tx, ty0, ty1) in &w.lvl.beams {
        let (x, y0, y1) = (tx * 8 + 3, ty0 * 8, ty1 * 8 + 7);
        if beam_on(w.frames, tx) {
            let c = if (t / 2).is_multiple_of(2) { col::YELLOW } else { col::WHITE };
            pattern(dither(8));
            rectfill(x - 1, y0, 4, y1 - y0 + 1, col::ORANGE);
            pattern(0);
            rectfill(x, y0, 2, y1 - y0 + 1, c);
            let spark = y0 + (hash(t as i32 + tx) % (y1 - y0 + 1));
            pset(x - 2 + (hash(t as i32 * 3 + tx) % 6), spark, col::WHITE);
        } else if beam_off_left(w.frames, tx) < 30 && (t / 3).is_multiple_of(2) {
            // About to fire: a warning flicker.
            pattern(dither(6));
            line(x, y0, x, y1, col::RED);
            pattern(0);
        }
        rectfill(x - 2, y0, 6, 2, col::GREY);
        rectfill(x - 1, y0 + 2, 4, 1, col::SLATE);
        rectfill(x - 2, y1 - 1, 6, 2, col::GREY);
        rectfill(x - 1, y1 - 2, 4, 1, col::SLATE);
    }
    for (i, it) in w.items.iter().enumerate() {
        if it.taken {
            // A spent orb shows where it'll grow back.
            if it.kind == Power::Orb {
                pattern(dither(12));
                circ(it.x as i32 + 4, it.y as i32 + 4, 3, col::PINK);
                pattern(0);
            }
            continue;
        }
        let bob = (math::sin(t as f32 * 0.12 + i as f32) * 1.5) as i32;
        let (x, y) = (it.x as i32, it.y as i32 + bob);
        if (t / 4 + i as u32 * 5).is_multiple_of(9) {
            pset(x + (hash(t as i32 + i as i32) & 7), y - 2, col::WHITE);
        }
        spr(POWER0 as i32 + it.kind as i32, x, y, 0);
    }
    for e in &w.enemies {
        let (x, y) = (e.x as i32, e.y as i32 - 1);
        let flip = if e.face > 0.0 { FLIP_X } else { 0 };
        let cell = match e.kind {
            Kind::Walker => WALKER + ((e.t / 8) % 2) as u8,
            Kind::Spiky => SPIKY + ((e.t / 10) % 2) as u8,
            Kind::Flyer => BAT + ((e.t / 6) % 2) as u8,
            Kind::Turret => TURRET,
            Kind::Shade => SHADE + e.awake() as u8,
        };
        if e.alive {
            // A turret about to fire flashes.
            if e.kind == Kind::Turret && e.t % 100 > 84 && (t / 2).is_multiple_of(2) {
                pal(col::RED, col::WHITE);
            }
            if e.kind == Kind::Shade {
                // Shades drift and trail wisps.
                let bob = (math::sin(e.t as f32 * 0.1) * 1.5) as i32;
                if e.awake() {
                    pattern(dither(7));
                    circfill(x + 4 - e.face as i32 * 4, y + 5 + bob, 3, col::PURPLE);
                    pattern(0);
                }
                spr(cell as i32, x, y + bob, flip);
            } else {
                spr(cell as i32, x, y, flip);
            }
            pal_reset();
        } else if e.dead_t < 40 {
            // Knocked out: flip over and fall off the screen.
            let d = e.dead_t as f32;
            spr(cell as i32, x, y - 4 + (d * d * 0.08 - d * 0.8) as i32, flip | FLIP_Y);
        }
        let _ = (EW, EH);
    }
    for b in &w.bullets {
        circfill(b.x as i32, b.y as i32, 2, col::ORANGE);
        pset(b.x as i32, b.y as i32, col::YELLOW);
        pset(b.x as i32 - b.vx.signum() as i32 * 3, b.y as i32, col::WINE);
    }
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

// -------------------------------------------------------------- overworld

/// Where each stage sits on the world map.
const NODES: [(i32, i32); levels::COUNT] =
    [(28, 98), (61, 48), (94, 102), (127, 44), (160, 98), (193, 50), (226, 102), (259, 46), (292, 96)];

const MEDAL_NAMES: [&str; 4] = ["", "BRONZE", "SILVER", "GOLD"];
const MEDAL_COL: [u32; 4] = [col::SLATE, col::cube(4, 2, 1), col::cube(4, 4, 5), col::YELLOW];

/// A little medal disc centred on (x, y).
fn medal_icon(x: i32, y: i32, m: u8) {
    if m == 0 {
        return;
    }
    line(x - 1, y - 5, x - 1, y - 3, col::RED);
    line(x + 1, y - 5, x + 1, y - 3, col::BLUE);
    circfill(x, y, 3, MEDAL_COL[m as usize]);
    circ(x, y, 3, col::BLACK);
    pset(x - 1, y - 1, col::WHITE);
}

/// A point `f` (0..1) of the way along the path from stage `i` to `i + 1`.
fn path_point(i: usize, f: f32) -> (i32, i32) {
    let ((x0, y0), (x1, y1)) = (NODES[i], NODES[i + 1]);
    let (x0, y0, x1, y1) = (x0 as f32, y0 as f32, x1 as f32, y1 as f32);
    // Bow the path sideways a little.
    let (mx, my) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (nx, ny) = (-(y1 - y0) * 0.25, (x1 - x0) * 0.25);
    let side = if i.is_multiple_of(2) { 1.0 } else { -1.0 };
    let (cx, cy) = (mx + nx * side, my + ny * side);
    let u = 1.0 - f;
    ((u * u * x0 + 2.0 * u * f * cx + f * f * x1) as i32, (u * u * y0 + 2.0 * u * f * cy + f * f * y1) as i32)
}

/// Stage `i`'s island and landmark around its marker at (x, y).
fn island(i: usize, x: i32, y: i32, t: u32, open: bool) {
    let th = &THEMES[i];
    let (land, edge) = if open { (th.fill, th.top) } else { (col::cube(1, 1, 2), col::SLATE) };
    // Surf, then the island blob.
    let blobs = [(0, 2, 20), (-12, 4, 13), (12, 3, 14), (-4, -6, 12), (6, 8, 11)];
    let foam = if (t / 20 + i as u32).is_multiple_of(2) { col::cube(3, 4, 5) } else { col::cube(2, 4, 5) };
    for &(dx, dy, r) in &blobs {
        circfill(x + dx, y + dy, r + 2, foam);
    }
    for &(dx, dy, r) in &blobs {
        circfill(x + dx, y + dy, r, edge);
    }
    for &(dx, dy, r) in &blobs {
        circfill(x + dx, y + dy + 2, r - 2, land);
    }
    if !open {
        return;
    }
    let (lx, ly) = (x + 10, y - 8);
    match i {
        // Trees.
        0 => {
            for (k, &(dx, dy)) in [(-22, -4), (-15, -9), (-8, -2)].iter().enumerate() {
                let (tx, ty) = (lx + dx, ly + dy);
                rectfill(tx, ty, 2, 5, col::cube(2, 1, 0));
                circfill(tx + 1, ty - 2, 4, if k == 1 { col::cube(0, 3, 1) } else { col::GREEN });
            }
        }
        // A cave mouth in a hill.
        1 => {
            circfill(lx, ly + 2, 10, col::cube(2, 2, 3));
            circfill(lx, ly + 6, 4, col::BLACK);
            rectfill(lx - 4, ly + 6, 9, 4, col::BLACK);
            pset(lx - 6, ly - 2, col::TEAL);
            pset(lx + 5, ly - 4, col::SKY);
        }
        // A tower above the clouds.
        2 => {
            rectfill(lx - 2, ly - 14, 5, 16, col::cube(4, 4, 5));
            trifill(lx - 4, ly - 14, lx + 6, ly - 14, lx + 1, ly - 22, col::PINK);
            let drift = ((t / 6) % 12) as i32;
            for k in 0..3 {
                circfill(lx - 12 + k * 7 + drift / 3, ly - 2 + (k % 2) * 2, 4, col::WHITE);
            }
        }
        // Works with a smoking stack.
        3 => {
            rectfill(lx - 10, ly - 4, 16, 8, col::cube(2, 1, 1));
            rectfill(lx + 2, ly - 16, 4, 12, col::cube(2, 1, 1));
            rectfill(lx - 8, ly - 2, 3, 2, col::YELLOW);
            rectfill(lx - 3, ly - 2, 3, 2, col::YELLOW);
            for k in 0..3 {
                let rise = (t as i32 / 3 + k * 8) % 24;
                circfill(lx + 4 + rise / 5, ly - 18 - rise, 1 + rise / 8, col::GREY);
            }
        }
        // Snowy peaks.
        4 => {
            trifill(lx - 16, ly + 4, lx, ly + 4, lx - 8, ly - 14, col::cube(2, 3, 4));
            trifill(lx - 6, ly + 4, lx + 10, ly + 4, lx + 2, ly - 10, col::cube(1, 2, 3));
            trifill(lx - 11, ly - 6, lx - 5, ly - 6, lx - 8, ly - 14, col::WHITE);
            trifill(lx - 1, ly - 4, lx + 5, ly - 4, lx + 2, ly - 10, col::WHITE);
        }
        // The citadel.
        5 => {
            let c = col::cube(1, 1, 2);
            rectfill(lx - 12, ly - 6, 22, 10, c);
            for &tx in &[lx - 14, lx + 8] {
                rectfill(tx, ly - 14, 6, 18, c);
                trifill(tx - 1, ly - 14, tx + 7, ly - 14, tx + 3, ly - 20, col::PURPLE);
            }
            for k in 0..4 {
                rectfill(lx - 10 + k * 5, ly - 9, 3, 3, c);
            }
            rectfill(lx - 3, ly - 1, 4, 5, col::BLACK);
            if (t / 30).is_multiple_of(2) {
                pset(lx - 11, ly - 10, col::YELLOW);
            }
        }
        // A pond with reeds.
        6 => {
            ellipsefill(lx - 6, ly + 2, 10, 5, col::cube(0, 2, 2));
            ellipsefill(lx - 8, ly + 1, 4, 1, col::cube(1, 3, 3));
            for (k, &dx) in [-16, -13, 3, 6, 9].iter().enumerate() {
                let sway = ((t / 24 + k as u32) % 2) as i32;
                line(lx + dx, ly + 2, lx + dx + sway, ly - 7 - (k as i32 % 2) * 3, col::cube(3, 4, 1));
                rectfill(lx + dx + sway, ly - 9 - (k as i32 % 2) * 3, 1, 3, col::cube(2, 1, 0));
            }
        }
        // Pyramids.
        7 => {
            trifill(lx - 18, ly + 4, lx + 2, ly + 4, lx - 8, ly - 12, col::cube(5, 5, 3));
            trifill(lx - 8, ly + 4, lx + 2, ly + 4, lx - 8, ly - 12, col::cube(3, 2, 1));
            trifill(lx - 2, ly + 5, lx + 12, ly + 5, lx + 5, ly - 6, col::cube(5, 5, 3));
            trifill(lx + 5, ly + 5, lx + 12, ly + 5, lx + 5, ly - 6, col::cube(3, 2, 1));
        }
        // A spire with a beacon among the stars.
        _ => {
            rectfill(lx - 3, ly - 12, 6, 16, col::cube(2, 2, 5));
            rectfill(lx - 5, ly - 2, 10, 6, col::cube(1, 1, 3));
            trifill(lx - 3, ly - 12, lx + 3, ly - 12, lx, ly - 22, col::WHITE);
            let on = (t / 16).is_multiple_of(2);
            circfill(lx, ly - 24, if on { 2 } else { 1 }, if on { col::YELLOW } else { col::ORANGE });
            for k in 0..3 {
                let h = hash(k + 77);
                if !(t / 12 + k as u32).is_multiple_of(3) {
                    pset(lx - 16 + h % 30, ly - 20 + (h >> 5) % 10, col::WHITE);
                }
            }
        }
    }
}

// ------------------------------------------------------------------ save

/// Version 1 (three stages) and version 2 (six) saves still load.
const SAVE_VER: u8 = 3;

struct Progress {
    unlocked: usize,
    gems: [u8; levels::COUNT],
    best: [u32; levels::COUNT],
}

impl Progress {
    fn load() -> Progress {
        let mut p = Progress { unlocked: 1, gems: [0; levels::COUNT], best: [0; levels::COUNT] };
        let mut buf = [0u8; 4 + levels::COUNT * 5];
        let Some(len) = load(&mut buf) else { return p };
        let n = match buf[..3] {
            [b'S', b'6', 1] => 3,
            [b'S', b'6', 2] => 6,
            [b'S', b'6', SAVE_VER] => levels::COUNT,
            _ => return p,
        };
        if len < 4 + n * 5 {
            return p;
        }
        p.unlocked = (buf[3] as usize).clamp(1, levels::COUNT);
        for i in 0..n {
            p.gems[i] = buf[4 + i];
            let o = 4 + n + i * 4;
            p.best[i] = u32::from_le_bytes([buf[o], buf[o + 1], buf[o + 2], buf[o + 3]]);
        }
        // Clearing the old last stage opens the first new one.
        if n < levels::COUNT && p.best[n - 1] > 0 {
            p.unlocked = p.unlocked.max(n + 1);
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
    /// The overworld: travel between stages.
    Map,
    Play,
}

struct Clear {
    time: u32,
    deaths: u32,
    kills: u32,
    gems: u32,
    new_best: bool,
}

struct Run {
    level: usize,
    w: World,
    tiles: Vec<u8>,
    /// Belt tiles (index into `tiles`, moving right?), animated each frame.
    belts: Vec<(usize, bool)>,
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
    /// Overworld travel in progress: (from, to, progress 0..1).
    walk: Option<(usize, usize, f32)>,
    auto_walk: bool,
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

const PAUSE_ITEMS: [&str; 4] = ["RESUME", "RESTART", "WORLD MAP", "RUNNERS"];

impl Game {
    fn go(&mut self, s: Scene) {
        if self.next.is_none() {
            self.next = Some(s);
        }
    }

    fn start_run(&mut self) {
        let lvl = levels::load(self.lsel);
        let tiles = render_tiles(&lvl);
        let mut belts = Vec::new();
        for ty in 0..lvl.h {
            for tx in 0..lvl.w {
                match lvl.tile(tx, ty) {
                    Tile::BeltL => belts.push(((ty * lvl.w + tx) as usize, false)),
                    Tile::BeltR => belts.push(((ty * lvl.w + tx) as usize, true)),
                    _ => {}
                }
            }
        }
        let w = World::new(lvl, self.sel);
        let (cx, cy) = w.p.center();
        let cam = ((cx - W as f32 / 2.0).max(0.0), (cy - H as f32 / 2.0).max(0.0));
        self.run = Some(Run { level: self.lsel, w, tiles, belts, fx: Fx::default(), cam, paused: false, menu: 0, win_t: 0, clear: None });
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
                    Scene::Map => {
                        self.lsel = self.lsel.min(self.progress.unlocked - 1);
                        self.walk = None;
                        if core::mem::take(&mut self.auto_walk) && self.lsel + 1 < self.progress.unlocked {
                            self.walk = Some((self.lsel, self.lsel + 1, 0.0));
                        }
                    }
                    Scene::Title => {}
                }
            }
            return;
        }
        self.fade = self.fade.saturating_sub(2);
        match self.scene {
            Scene::Title => self.update_title(),
            Scene::Select => self.update_select(),
            Scene::Map => self.update_map(),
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
            self.go(Scene::Map);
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

    fn update_map(&mut self) {
        if let Some((from, to, f)) = self.walk {
            let f = f + 1.0 / 26.0;
            if f >= 1.0 {
                self.walk = None;
                self.lsel = to;
            } else {
                self.walk = Some((from, to, f));
                if ((f * 26.0) as u32).is_multiple_of(7) {
                    self.sfx.menu_move();
                }
            }
            return;
        }
        if btnp(BTN_B) {
            self.go(Scene::Select);
            return;
        }
        if confirm() {
            self.go(Scene::Play);
            return;
        }
        // Travel to the neighbouring stage that lies the way pressed.
        let d = match () {
            _ if btnp(LEFT) => (-1.0, 0.0),
            _ if btnp(RIGHT) => (1.0, 0.0),
            _ if btnp(UP) => (0.0, -1.0),
            _ if btnp(DOWN) => (0.0, 1.0),
            _ => return,
        };
        let here = NODES[self.lsel];
        let mut best = None;
        for n in [self.lsel.wrapping_sub(1), self.lsel + 1] {
            if n >= self.progress.unlocked {
                continue;
            }
            let (dx, dy) = ((NODES[n].0 - here.0) as f32, (NODES[n].1 - here.1) as f32);
            let len = (dx * dx + dy * dy).sqrt();
            let dot = (dx * d.0 + dy * d.1) / len;
            if dot > 0.25 && best.is_none_or(|(_, b)| dot > b) {
                best = Some((n, dot));
            }
        }
        match best {
            Some((n, _)) => self.walk = Some((self.lsel, n, 0.0)),
            None => self.sfx.menu_back(),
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
                // Back on the map, walk on to the next stage.
                self.lsel = run.level;
                self.auto_walk = true;
                return Some(Scene::Map);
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
                    2 => return Some(Scene::Map),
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
        let k = (self.t / 4) as usize % 4;
        for &(i, right) in &run.belts {
            run.tiles[i] = BELT + if right { k } else { 3 - k } as u8;
        }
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
                run.clear = Some(Clear { time, deaths: run.w.deaths, kills: run.w.kills, gems: self.progress.gems[l].count_ones(), new_best });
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
            draw_player(&d.w, self.t);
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

    fn draw_map(&self) {
        let t = self.t;
        let tf = t as f32;
        // Sea.
        gradient(0, 0, W, H, col::cube(0, 1, 3), col::cube(0, 2, 4), true);
        for i in 0..36 {
            let h = hash(i + 4000);
            let x = wrap(h as f32 % 360.0 + tf * 0.15 * (1 + h % 2) as f32, 360.0) as i32 - 20;
            let y = (h >> 7) % 132 + 4;
            let k = ((tf * 0.05 + i as f32) as i32) % 4;
            line(x, y, x + 3 + k, y, col::cube(1, 3, 4));
        }
        // Paths between stages (dim past the last open one).
        for i in 0..levels::COUNT - 1 {
            let open = i + 1 < self.progress.unlocked;
            for k in 0..=24 {
                let (x, y) = path_point(i, k as f32 / 24.0);
                if k % 2 == 0 {
                    let c = if open { col::cube(5, 4, 3) } else { col::cube(1, 2, 3) };
                    rectfill(x - 1, y - 1, 2, 2, c);
                }
            }
        }
        // Islands with a landmark each.
        for (i, &(x, y)) in NODES.iter().enumerate() {
            island(i, x, y, t, i < self.progress.unlocked);
        }
        // Stage markers.
        for (i, &(x, y)) in NODES.iter().enumerate() {
            let open = i < self.progress.unlocked;
            let cleared = self.progress.best[i] > 0;
            let c = if !open {
                col::SLATE
            } else if cleared {
                match levels::medal(i, self.progress.best[i]) {
                    0 => col::SKY,
                    m => MEDAL_COL[m as usize],
                }
            } else {
                col::WHITE
            };
            circfill(x, y + 1, 5, col::BLACK);
            circfill(x, y, 5, c);
            circfill(x, y, 3, if open { THEMES[i].top } else { col::cube(1, 1, 2) });
            if i == self.lsel && self.walk.is_none() {
                let r = 7 + ((t / 8) % 2) as i32;
                circ(x, y, r, col::WHITE);
            }
            if open {
                let mask = self.progress.gems[i];
                for g in 0..5 {
                    let got = mask & (1 << g) != 0;
                    pset(x - 4 + g * 2, y + 8, if got { col::SKY } else { col::cube(1, 1, 2) });
                }
            } else {
                // A padlock.
                rect(x - 2, y - 4, 5, 4, col::GREY);
                rectfill(x - 3, y - 1, 7, 5, col::GREY);
            }
        }
        // The runner, hopping along the path.
        let (rx, ry) = match self.walk {
            Some((from, to, f)) => {
                let (seg, f) = if to > from { (from, f) } else { (to, 1.0 - f) };
                let (x, y) = path_point(seg, f);
                let hop = (math::sin(f * 26.0 / 6.5 * core::f32::consts::PI).abs() * 4.0) as i32;
                (x, y - hop)
            }
            None => NODES[self.lsel],
        };
        let going_left = matches!(self.walk, Some((from, to, _)) if NODES[to].0 < NODES[from].0);
        let frame = if self.walk.is_some() { ((t / 5) % 2) as i32 } else { ((t / 20) % 2) as i32 };
        spr(CHAR0 as i32 + self.sel as i32 * 2 + frame, rx - 4, ry - 12, if going_left { FLIP_X } else { 0 });

        // Header.
        rectfill(0, 0, W, 11, col::NAVY);
        line(0, 11, W, 11, col::BLACK);
        small();
        text("WORLD MAP", 4, 3, col::WHITE);
        spr(CHAR0 as i32 + self.sel as i32 * 2, 60, 2, 0);
        text(CHARS[self.sel].name, 70, 3, CHAR_COL[self.sel]);
        let total = self.progress.total_gems();
        gem_icon(W - 52, 1, total > 0);
        text!(W - 42, 3, col::WHITE, "{}/{}", total, levels::COUNT * 5);

        // Stage card.
        let i = match self.walk {
            Some((_, to, _)) => to,
            None => self.lsel,
        };
        let m = &self.minimaps[i];
        panel(4, 132, 312, 44, CHAR_COL[self.sel]);
        big();
        shadow_text(m.name, 10, 137, col::WHITE);
        let mask = self.progress.gems[i];
        for g in 0..5 {
            gem_icon(10 + g * 10, 148, mask & (1 << g) != 0);
        }
        small();
        let best = self.progress.best[i];
        let medal = levels::medal(i, best);
        if medal < 3 {
            // The next medal up and the time that earns it.
            medal_icon(68, 152, medal + 1);
            text(time_str(levels::medal_time(i, medal + 1)).as_str(), 75, 150, MEDAL_COL[medal as usize + 1]);
        }
        if best > 0 {
            text!(10, 159, col::GREY, "BEST {}", time_str(best).as_str());
            medal_icon(68, 162, medal);
            text(MEDAL_NAMES[medal as usize], 75, 159, MEDAL_COL[medal as usize]);
        } else {
            text("NOT CLEARED", 10, 159, col::SLATE);
        }
        text("Z PLAY  X RUNNERS", 10, 168, col::SLATE);
        let (mw, mh) = (m.w.min(186), m.h);
        let (mx, my) = (124, 154 - mh / 2);
        rectfill(mx - 1, my - 1, mw + 2, mh + 2, col::BLACK);
        clip(mx, my, mw, mh);
        Image::new(&m.img, 8, m.w, m.h).draw(mx, my, 0);
        noclip();
        for (g, &(gx, gy)) in m.gems.iter().enumerate() {
            let got = mask & (1 << g) != 0;
            if (got || (t / 10).is_multiple_of(2)) && gx < mw {
                pset(mx + gx, my + gy, if got { col::YELLOW } else { col::SKY });
            }
        }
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

        draw_things(w, self.t);
        run.fx.draw_ghosts();
        let show = w.dead_t == 0 && (run.win_t < 12 || run.win_t % 2 == 0) && run.win_t < 24;
        if show {
            draw_player(w, self.t);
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
        // Power-ups in hand, with what's left of the timed ones.
        let mut hx = 150;
        let p = &w.p;
        let timed = [(p.shield, 0, 0u16, 1u16), (p.boots_t > 0, 2, p.boots_t, BOOTS_FRAMES), (p.star_t > 0, 3, p.star_t, STAR_FRAMES)];
        for (on, k, left, full) in timed {
            if !on {
                continue;
            }
            spr(POWER0 as i32 + k, hx, 2, 0);
            if left > 0 {
                let n = (left as i32 * 12 / full as i32).max(1);
                rectfill(hx + 10, 5, 12, 2, col::BLACK);
                rectfill(hx + 10, 5, n, 2, POWER_COL[k as usize]);
                hx += 26;
            } else {
                hx += 12;
            }
        }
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
            let medal = levels::medal(run.level, c.time);
            if medal > 0 {
                medal_icon(182, 72, medal);
                text(MEDAL_NAMES[medal as usize], 189, 70, MEDAL_COL[medal as usize]);
            }
            if medal < 3 {
                text(time_str(levels::medal_time(run.level, medal + 1)).as_str(), 189, 78, MEDAL_COL[medal as usize + 1]);
            }
            if c.new_best {
                text("NEW BEST!", 140, 78, if (self.t / 8).is_multiple_of(2) { col::LIME } else { col::YELLOW });
            }
            text("FALLS", 104, 88, col::GREY);
            text!(140, 88, col::WHITE, "{}", c.deaths);
            text("FOES", 170, 88, col::GREY);
            text!(196, 88, col::WHITE, "{}", c.kills);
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
            walk: None,
            auto_walk: false,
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
            Scene::Map => self.draw_map(),
            Scene::Play => self.draw_play(),
        }
        if self.fade > 0 {
            shade(0, 0, W, H, self.fade, col::BLACK);
        }
    }
}

cart!(Game);
