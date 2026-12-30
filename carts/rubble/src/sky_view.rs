//! The sky behind the open country, and the light that falls from it: colours
//! by the hour, sun, moon and stars, clouds, and the far hills of `vista.rs`.
//! What is in front of it is `weather_view.rs`.
//!
//! The light map darkens everything that was drawn before it. The sky has a
//! light of its own, so the world is drawn on an empty screen first and lit;
//! then that picture is read back, and laid over the sky.

use crate::art::Pic;
use crate::atlas::*;
use crate::cells::*;
use crate::game::*;
use crate::gen::*;
use crate::ops::bumps;
use crate::showers::ground;
use crate::sim::*;
use crate::sky::{self, *};
use crate::vista::{Row, LONG, ROWS};
use crate::weather_view::Veils;
use amigo_sdk::*;

/// Columns kept of the ground's edge, and how many past the screen's edges are
/// known.
const EDGE: i32 = 1024;
const PAST: i32 = 72;
/// The ground on the whole is about this many rows down, and is this far down
/// the screen for whoever stands on it.
const LEVEL: i32 = 660;
const FOOT: i32 = 124;
/// Columns of far hills that are painted in a frame in which none are seen.
pub(crate) const READY: usize = 24;
/// Rows of ground that fog and rain still cover.
const DAMP: i32 = 14;
/// What a block of open air under the ground leaves of the light from above.
const DEEPER: f32 = 0.992;

/// What the gratings in a shaft leave of it, from one block to the next.
const GRATES: f32 = 0.994;

pub(crate) type Rgb = [f32; 3];

pub(crate) fn rgb(c: u32) -> Rgb {
    [16, 8, 0].map(|s| (c >> s & 255) as f32 / 255.0)
}

pub(crate) fn mix(a: Rgb, b: Rgb, t: f32) -> Rgb {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}

pub(crate) fn times(a: Rgb, k: f32) -> Rgb {
    a.map(|v| v * k)
}

/// As a colour to draw with; `a` is how much it covers, from 0 to 1.
pub(crate) fn paint(c: Rgb, a: f32) -> u32 {
    let ch = |v: f32| (v * 255.0).clamp(0.0, 255.0) as u8;
    rgba(ch(c[0]), ch(c[1]), ch(c[2]), ch(a))
}

/// A clear sky by the hour: at the top, half way down, and over the hills.
const SKY: [(f32, [u32; 3]); 13] = [
    (0.0, [0x050818, 0x0B1230, 0x18244A]),
    (4.4, [0x050818, 0x0E1638, 0x1E2A54]),
    (5.4, [0x1C2656, 0x56508A, 0xC07A78]),
    (6.3, [0x40609E, 0x9C90B4, 0xFFBE8C]),
    (7.6, [0x3E80CC, 0x86B8E4, 0xF4E2C4]),
    (9.5, [0x3480D8, 0x74B4EC, 0xC4E4F6]),
    (15.5, [0x3480D8, 0x74B4EC, 0xC4E4F6]),
    (17.4, [0x3A74C2, 0x86AED8, 0xF4DEB0]),
    (18.9, [0x3C4E94, 0xB07894, 0xFFA85A]),
    (19.9, [0x232A62, 0x6A4680, 0xE86A50]),
    (20.8, [0x0E1440, 0x2E2A5C, 0x6A4068]),
    (21.8, [0x050818, 0x0B1230, 0x18244A]),
    (24.0, [0x050818, 0x0B1230, 0x18244A]),
];
/// What far hills and clouds look like by the hour, next to noon.
const HILLS: [(f32, Rgb); 10] = [
    (0.0, [0.14, 0.19, 0.35]),
    (4.6, [0.14, 0.19, 0.35]),
    (6.0, [0.56, 0.44, 0.52]),
    (7.6, [0.95, 0.84, 0.78]),
    (9.5, [1.0, 1.0, 1.0]),
    (16.0, [1.0, 1.0, 1.0]),
    (18.6, [1.0, 0.70, 0.54]),
    (19.9, [0.48, 0.32, 0.43]),
    (21.4, [0.14, 0.19, 0.35]),
    (24.0, [0.14, 0.19, 0.35]),
];

/// The air of a land: what colour it gives the sky by day, and how much.
fn air(l: Land) -> (u32, f32) {
    match l {
        Land::Peaks => (0xD8E8FA, 0.12),
        Land::Barrows => (0x9AA4AC, 0.38),
        Land::Wood => (0x7CB8A8, 0.24),
        Land::Vale => (0x7CB4EC, 0.0),
        Land::Mire => (0x94A488, 0.42),
        Land::Dunes => (0xF0C890, 0.34),
        Land::Cinders => (0x7A3C34, 0.66),
    }
}

/// What the wall behind the open country is made of: soil, and rock below it.
fn ground_tint(l: Land) -> (u32, u32) {
    match l {
        Land::Peaks => (0x8C98B4, 0x7C88A4),
        Land::Barrows => (0x8A8272, 0x86868E),
        Land::Wood => (0x7E6A50, 0x6E7C74),
        Land::Vale => (0x9C7452, 0x84809A),
        Land::Mire => (0x6E6A4A, 0x66746C),
        Land::Dunes => (0xCC9A5C, 0xB08058),
        Land::Cinders => (0x6A4A4A, 0x5C4650),
    }
}

/// How much of that is left behind the ground, in soil and in rock. In the same
/// tone as `DIRT` and `ROCK`, nobody could tell a cave from what it is in.
const BEHIND: [f32; 2] = [0.62, 0.52];

/// What the weather does to the colours of the sky.
fn pall(w: &Weather) -> (u32, f32) {
    let (c, k) = match w.kind {
        Spell::Clear | Spell::Motes => (0, 0.0),
        Spell::Heat => (0xFFE0A0, 0.22),
        Spell::Cloudy => (0x98A4B4, 0.62),
        Spell::Rain => (0x6E7C8E, 0.80),
        Spell::Storm => (0x46505E, 0.90),
        Spell::Snow => (0xB4C2D4, 0.75),
        Spell::Fog => (0xB4BCC0, 0.80),
        Spell::Sand => (0xD0A062, 0.88),
        Spell::Ash => (0x5C403C, 0.72),
    };
    (c, k * w.strength)
}

pub struct SkyView {
    rows: [Row; 3],
    /// The first row of ground of the columns from `known.0` to `known.1`,
    /// each at its place modulo `EDGE`, in the world with this seed.
    edges: Vec<i32>,
    known: (i32, i32),
    seed: u32,
    /// Clouds, the pattern of a closed sky, and the wall behind the ground.
    clouds: Vec<Pic>,
    deck: Pic,
    walls: [Pic; 2],
    stars: Vec<(i32, i32, u32)>,
    pub(crate) veils: Veils,
    /// The world as it was drawn, to be laid over the sky.
    front: Vec<u32>,
    /// How far down the open air goes in each column of the light map, in the
    /// world's rows.
    pub(crate) roofs: [i32; LW],
    beam: Option<Beam>,
    /// Lightning: how bright the sky still is from it, and the last bolt, with
    /// its age.
    pub(crate) flash: f32,
    pub(crate) bolt: Option<(f32, f32, i32)>,
    /// How loud the weather is, and how bright it sounds.
    pub(crate) noise: (f32, f32),
    // Of this frame:
    now: Now,
}

/// The light that comes down a shaft.
#[derive(Clone, Copy)]
struct Beam {
    /// The middle of the shaft, the first row of ground around it, and the row
    /// of the floor it falls on.
    x: i32,
    top: i32,
    foot: i32,
    light: Rgb,
}

/// What the sky is like in this frame.
#[derive(Clone, Copy)]
pub(crate) struct Now {
    /// Whether the screen is on the open country or its ground, and whether
    /// any of the sky can be seen there.
    pub near: bool,
    pub open: bool,
    /// The row of the screen from which on down there is nothing but earth.
    pub low: i32,
    pub weather: Weather,
    pub ticks: u32,
    /// Where the screen is, in the world's cells.
    pub cam: (i32, i32),
    /// Top, middle and bottom of the sky, and the tint of the hills.
    pub sky: [Rgb; 3],
    pub hills: Rgb,
    /// The light that falls on the ground.
    pub light: Rgb,
    /// How much of a night it is, from 0 to 1.
    pub night: f32,
}

fn pic(w: i32, h: i32, f: impl Fn(i32, i32) -> u32) -> Pic {
    Pic { w, h, px: (0..w * h).map(|i| f(i % w, i / w)).collect() }
}

/// White that covers what is behind it by `a`, times `k`.
pub(crate) fn chalk(k: f32, a: f32) -> u32 {
    texel(paint([k; 3], a))
}

/// Smooth noise that can be tiled `w` by `h`; `step` divides both.
pub(crate) fn tiled(x: i32, y: i32, w: i32, h: i32, step: i32, salt: u32) -> f32 {
    let v = |i: i32, j: i32| (hash(i.rem_euclid(w / step), j.rem_euclid(h / step), salt) & 1023) as f32 / 1023.0;
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (i, fx) = (x.div_euclid(step), ease(x.rem_euclid(step) as f32 / step as f32));
    let (j, fy) = (y.div_euclid(step), ease(y.rem_euclid(step) as f32 / step as f32));
    let row = |j: i32| v(i, j) + (v(i + 1, j) - v(i, j)) * fx;
    row(j) + (row(j + 1) - row(j)) * fy
}

/// A cloud of a few round heads on a flat foot.
fn cloud(n: i32) -> Pic {
    let r = |i: i32, m: u32| (hash(n, i, 0xC10D) >> 6) % m;
    let w = 44 + n * 15;
    let h = 15 + n * 3;
    let heads: Vec<(f32, f32, f32)> = (0..4 + n)
        .map(|i| {
            let t = (i as f32 + 0.5) / (4 + n) as f32;
            let big = (1.0 - (2.0 * t - 1.0).powi(2)).sqrt();
            let rad = h as f32 * (0.24 + 0.24 * big) + r(i, 3) as f32;
            (rad + t * (w as f32 - 2.0 * rad), h as f32 - 2.0 - rad * (0.55 + 0.6 * big * r(i + 20, 100) as f32 / 100.0), rad)
        })
        .collect();
    pic(w, h, |x, y| {
        let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
        let mut tone = -1.0f32;
        for &(cx, cy, r) in &heads {
            let (dx, dy) = ((px - cx) / r, (py - cy) / r);
            if dx * dx + dy * dy < 1.0 {
                tone = tone.max(0.62 - dy * 0.42 - dx * 0.16);
            }
        }
        if tone < 0.0 || y >= h - 2 {
            return 0;
        }
        // In a few tones, as if by hand, with rough seams between them.
        let rough = (hash(x / 2, y / 2, n as u32) >> 5 & 15) as f32 * 0.006;
        let k = [0.72, 0.80, 0.88, 0.95, 1.0][((tone + rough) * 5.0).clamp(0.0, 4.0) as usize];
        chalk(k, 0.94)
    })
}

/// The wall behind the ground: earth with stones and roots in it, or rock.
fn wall(rock: bool) -> Pic {
    pic(64, 64, |x, y| {
        let speck = (hash(x / 2, y / 2, 7) >> 4 & 7) as f32;
        let v = if rock {
            let (big, seam) = (tiled(x, y, 64, 64, 16, 5), tiled(x, y, 64, 64, 8, 6));
            let crack = ((big * 6.0).fract() < 0.10) as i32 as f32;
            84.0 + speck * 2.0 + (big * 6.0).floor() * 7.0 + seam * 14.0 - crack * 26.0
        } else {
            let stone = hash(x / 5 + y / 4 * 7, y / 4, 31).is_multiple_of(13) && (x % 5 != 0) && (y % 4 != 0);
            let root = (tiled(x, y, 64, 64, 16, 8) - 0.5).abs() < 0.018;
            88.0 + speck * 3.0 + tiled(x, y, 64, 64, 8, 9) * 22.0 + stone as i32 as f32 * 26.0 - root as i32 as f32 * 26.0
        };
        chalk(v / 255.0, 1.0)
    })
}

impl SkyView {
    pub fn new() -> SkyView {
        let star = |i: i32| {
            let r = hash(i, 0, 0x57A2);
            ((r % (W as u32 + 40)) as i32, (r >> 10) as i32 % 132, 70 + (r >> 20) % 180)
        };
        let fine = Weather { kind: Spell::Clear, strength: 0.0, wind: 0.0 };
        SkyView {
            rows: std::array::from_fn(Row::new),
            edges: vec![LEVEL; EDGE as usize],
            known: (0, 0),
            seed: 0,
            clouds: (0..6).map(cloud).collect(),
            deck: pic(256, 64, |x, y| {
                let v = tiled(x, y * 2, 256, 128, 32, 1) * 0.6 + tiled(x, y * 2, 256, 128, 16, 2) * 0.3 + tiled(x, y, 256, 64, 8, 3) * 0.1;
                let a = ((v - 0.18) * 2.4).clamp(0.0, 1.0) * (1.0 - (y as f32 / 63.0).powi(2));
                chalk([0.72, 0.8, 0.88, 0.95, 1.0][((1.0 - v) * 5.0).clamp(0.0, 4.0) as usize], a)
            }),
            walls: [wall(false), wall(true)],
            stars: (0..120).map(star).collect(),
            veils: Veils::new(),
            front: vec![0; (W * H) as usize],
            roofs: [0; LW],
            beam: None,
            flash: 0.0,
            bolt: None,
            noise: (0.0, 400.0),
            now: Now { near: false, open: false, low: 0, weather: fine, ticks: 0, cam: (0, 0), sky: [[0.0; 3]; 3], hills: [1.0; 3], light: [1.0; 3], night: 0.0 },
        }
    }

    /// The first row of ground in a column on the screen, or near it.
    pub(crate) fn edge(&self, x: i32) -> i32 {
        self.edges[x.rem_euclid(EDGE) as usize]
    }

    /// Paints far hills, up to so many columns of each row. There is time for it
    /// before a run starts, and on the way up a shaft.
    pub(crate) fn paint_hills(&mut self, cx: i32, most: usize) {
        for (row, (pace, _)) in self.rows.iter_mut().zip(ROWS) {
            row.show((cx as f32 * pace).floor() as i32, most);
        }
    }

    /// Looks up the ground's edge from `a` to `b`, where it isn't known yet.
    fn survey(&mut self, run: &Run, a: i32, b: i32) {
        if self.seed != run.seed || a > self.known.1 || b < self.known.0 {
            (self.seed, self.known) = (run.seed, (a, a));
        }
        // A land that isn't ready yet is asked about again.
        let mut look = |x: i32| {
            let top = ground(&run.world, x).map(|g| g.top(x));
            self.edges[x.rem_euclid(EDGE) as usize] = top.unwrap_or(LEVEL);
            top.is_some()
        };
        let (from, to) = self.known;
        let right = (to..b).filter(|&x| !look(x)).min().unwrap_or(b.max(to));
        let left = (a..from).rev().filter(|&x| !look(x)).max().map_or(a.min(from), |x| x + 1);
        self.known = (left.max(right - EDGE), right);
    }

    /// Before a frame is drawn: finds out what the sky is like, and whether
    /// any of it can be seen.
    pub(crate) fn follow(&mut self, run: &Run, cx: i32, cy: i32) -> bool {
        (self.now.near, self.now.open) = (false, false);
        if run.world.floor.lay.lone || cy >= SKY_FOOT {
            return false;
        }
        self.survey(run, cx - PAST, cx + W + PAST);

        let mid = (cx + W / 2) as f32;
        let ((l, r, t), h) = (between(mid), hour(run.ticks));
        let w = sky::over(run.seed, mid, run.ticks);
        let night = by_hour(&[(0.0, [1.0]), (4.6, [1.0]), (6.2, [0.0]), (19.6, [0.0]), (21.4, [1.0]), (24.0, [1.0])], h)[0];
        let n = SKY.iter().position(|k| k.0 > h).unwrap_or(SKY.len() - 1);
        let ((h0, from), (h1, to)) = (SKY[n - 1], SKY[n]);
        // How bright it is, which goes for the air and the clouds as well.
        let hills = by_hour(&HILLS, h);
        let dim = |c: u32| {
            let c = rgb(c);
            std::array::from_fn(|i| c[i] * (hills[i] * 1.06).min(1.0))
        };
        let of = |l: i32, c: Rgb| {
            let (tint, k) = air(ALL_LANDS[l as usize]);
            mix(c, dim(tint), k)
        };
        let (gloom, thick) = pall(&w);
        let sky = std::array::from_fn(|i| {
            let c = mix(rgb(from[i]), rgb(to[i]), ((h - h0) / (h1 - h0)).clamp(0.0, 1.0));
            // The bad weather sits on top; towards the hills it is lighter.
            mix(mix(of(l, c), of(r, c), t), times(dim(gloom), [0.82, 0.94, 1.08][i]), thick)
        });
        // From the lowest ground on the screen on down, all is earth.
        let low = (cx..cx + W).step_by(4).map(|x| self.edge(x)).max().unwrap_or(cy) - cy;
        let open = low > 0;
        self.paint_hills(cx, if open { usize::MAX } else { READY });
        self.now = Now {
            near: true,
            open,
            low: (low + DAMP).min(H),
            weather: w,
            ticks: run.ticks,
            cam: (cx, cy),
            sky,
            hills: mix(hills, times(hills, if w.kind == Spell::Storm { 0.55 + 0.35 * night } else { 0.8 + 0.2 * night }), w.cover()),
            light: daylight(run.ticks, &w),
            night,
        };
        self.now.open
    }

    pub(crate) fn now(&self) -> &Now {
        &self.now
    }

    /// What to clear the screen with, so that whatever can be seen through is
    /// tinted by the sky.
    pub(crate) fn blank(&self) -> u32 {
        let (c, l) = (self.now.sky[2], self.now.light);
        paint(std::array::from_fn(|i| c[i] / l[i].max(0.05)), 0.0)
    }

    /// Lightning fades.
    pub(crate) fn tick(&mut self) {
        self.flash *= 0.84;
        self.bolt = self.bolt.and_then(|(x, y, t)| (t < 24).then_some((x, y, t + 1)));
        // Far away, a storm flickers all the time.
        let n = &self.now;
        let r = hash(n.ticks as i32 / 7, 3, 0xF1A5) % 1000;
        if n.open && n.weather.kind == Spell::Storm && r < (n.weather.strength * 40.0) as u32 {
            self.flash = self.flash.max(0.12 + (r % 7) as f32 * 0.05);
        }
    }

    // --------------------------------------------------------------- the light

    /// Lets the light of the sky into the light map, whose first block is
    /// (`bx`, `by`): down every column until something is in the way.
    pub(crate) fn shine(&mut self, run: &Run, bx: i32, by: i32, light: &mut [Rgb]) {
        let g = &run.world.grid;
        (self.roofs, self.beam) = ([i32::MIN; LW], None);
        if run.world.floor.lay.lone || g.y0 > SKY_FOOT + ROOM_H {
            return;
        }
        let (now, flash) = (&self.now, self.flash);
        let sun: Rgb = if now.open { now.light } else { daylight(run.ticks, &run.sky()) };
        let sun: Rgb = std::array::from_fn(|i| sun[i] + flash * [0.9, 0.95, 1.1][i]);
        // Doors and gratings let it through, a wall does not.
        let through: [f32; 65] = std::array::from_fn(|d| 1.0 - (d as f32 / 64.0).powi(3));
        let from = g.y0.div_euclid(BLOCK) + 1;
        for x in 0..LW as i32 {
            let px = (bx + x) * BLOCK + BLOCK / 2;
            let (top, mut s) = self.above(run, px);
            for y in from..by + LH as i32 {
                if s < 0.02 {
                    break;
                }
                let d = g.dens[g.block_at((bx + x) * BLOCK, y * BLOCK)];
                if y >= by {
                    let l = &mut light[(y - by) as usize * LW + x as usize];
                    *l = std::array::from_fn(|i| l[i].max(sun[i] * s));
                    if s > 0.4 {
                        self.roofs[x as usize] = (y + 1) * BLOCK;
                    }
                }
                s *= through[d.min(64) as usize] * if y * BLOCK > top { DEEPER } else { 1.0 };
            }
        }
        self.beam = shaft(run).map(|x| {
            let solid = |y: &i32| g.dens[g.block_at(x, y * BLOCK)] > 40;
            let top = self.top(x);
            let from = (top.max(g.y0) / BLOCK) + 2;
            let end = (g.y0 + g.n) / BLOCK;
            let foot = (from..end).find(solid).unwrap_or(end);
            Beam { x, top, foot: foot * BLOCK, light: sun }
        });
    }

    /// The first row of ground in a column, or about that if it is far off.
    fn top(&self, x: i32) -> i32 {
        if (self.known.0..self.known.1).contains(&x) { self.edge(x) } else { LEVEL }
    }

    /// The first row of ground in a column, and how much of the light gets as
    /// far as the top of the window.
    fn above(&self, run: &Run, x: i32) -> (i32, f32) {
        let y0 = run.world.grid.y0;
        let top = self.top(x);
        if y0 < top {
            return (top, 1.0);
        }
        // Down there, all of it comes in by the shaft.
        let inside = shaft(run).is_some_and(|mid| (x - mid).abs() <= HALF);
        let deep = ((y0 - top) / BLOCK) as f32;
        (top, if inside { (DEEPER * GRATES).powf(deep) } else { 0.0 })
    }

    // ----------------------------------------------------------- behind it all

    /// The wall behind the ground: earth, and rock further down. The camera is
    /// at the screen's corner.
    pub(crate) fn draw_ground(&self) {
        if !self.now.near {
            return;
        }
        let (cx, cy) = self.now.cam;
        let to_screen = Xform::translate(-cx as f32, -cy as f32);
        let foot = (cy + H).min(SKY_FOOT);
        const STRIP: i32 = 32;
        for (k, tex) in self.walls.iter().enumerate() {
            for i in cx.div_euclid(STRIP)..=(cx + W).div_euclid(STRIP) {
                let mut at = [[0.0f32; 2]; 11];
                let mut any = false;
                for (n, p) in at[..9].iter_mut().enumerate() {
                    let x = i * STRIP + n as i32 * 4;
                    let deep = if k == 0 { 2 + (bumps(x, 9, 3) * 6.0) as i32 } else { 20 + (bumps(x, 23, 4) * 22.0) as i32 };
                    let y = (self.edge(x) + deep).min(foot);
                    any |= y < foot;
                    *p = [x as f32, y as f32];
                }
                if !any {
                    continue;
                }
                (at[9], at[10]) = ([(i * STRIP + STRIP) as f32, foot as f32], [(i * STRIP) as f32, foot as f32]);
                let (a, b, t) = between((i * STRIP + STRIP / 2) as f32);
                let of = |l: i32| {
                    let c = ground_tint(ALL_LANDS[l as usize]);
                    rgb(if k == 0 { c.0 } else { c.1 })
                };
                image(tex).draw_poly(&at, &to_screen, paint(times(mix(of(a), of(b), t), BEHIND[k]), 1.0), TEX_REPEAT);
            }
        }
    }
}

/// The middle of the shaft that leads from the open country to the layer below
/// it, where the player is in one of the two.
fn shaft(run: &Run) -> Option<i32> {
    let l = &run.world.floor.lay;
    let s = [l.gate, l.from].into_iter().nth(l.depth as usize).filter(|_| !l.lone)?;
    Some(l.x * ROOM_W + s.col * ROOM_W + s.x)
}

/// How much each row of hills goes up and down when the ground does, and how
/// far under the first one its foot is.
const RISE: [f32; 3] = [0.10, 0.17, 0.27];
const DOWN: [i32; 3] = [0, 7, 16];

/// The row where the open country ends, and the first layer begins.
const SKY_FOOT: i32 = SKY_ROWS * ROOM_H;
const SKY_ROWS: i32 = crate::atlas::SKY;

impl Game {
    /// Puts the sky behind the world, which is on the screen by now, and lit.
    pub(crate) fn draw_sky(&mut self) {
        fb_read(bytes_mut(&mut self.sky.front));
        camera(0, 0);
        clip(0, 0, W, self.sky.now.low);
        self.draw_heaven();
        self.draw_hills();
        self.sky.veils.behind(self.sky.now(), self.t);
        self.draw_bolt();
        Image::new(bytes(&self.sky.front), 32, W, H).draw(0, 0, 0);
        self.draw_weather();
        noclip();
        let (cx, cy) = self.sky.now.cam;
        camera(cx, cy);
    }

    /// The light that falls down the shaft, which one sees from the bottom.
    pub(crate) fn draw_beam(&self) {
        let Some(b) = self.sky.beam else { return };
        let k = |y: i32| 0.20 * (DEEPER * GRATES).powf((y - b.top) as f32 / BLOCK as f32);
        let high = b.foot - b.top;
        if high <= 0 {
            return;
        }
        blend(Blend::Add);
        for (i, half) in [HALF - 4, HALF - 9, HALF - 15].into_iter().enumerate() {
            let c = |y: i32| paint(b.light, k(y) * [0.45, 0.35, 0.3][i]);
            // Out of the open it comes on softly.
            gradient(b.x - half, b.top, 2 * half, 24, paint(b.light, 0.0), c(b.top + 24), true);
            gradient(b.x - half, b.top + 24, 2 * half, high - 24, c(b.top + 24), c(b.foot), true);
        }
        // Dust hangs in it.
        for i in 0..24 {
            let (r, t) = (hash(i, 0, 0xD057), self.t as f32);
            let x = b.x as f32 + ((r % 31) as f32 - 15.0) + math::sin(t * 0.017 + i as f32) * 3.0;
            let y = b.top + 24 + ((r >> 5) as f32 + t * (0.06 + (r >> 20 & 7) as f32 * 0.01)) as i32 % (high - 24).max(1);
            pset(x as i32, y, paint(b.light, k(y) * (2.2 + 1.2 * math::sin(t * 0.03 + i as f32 * 2.0))));
        }
        blend(Blend::Alpha);
    }

    /// The colours of the sky, and what stands in it.
    fn draw_heaven(&self) {
        let (s, n) = (&self.sky, &self.sky.now);
        let h = hour(n.ticks);
        let lit = |c: Rgb| mix(c, [0.86, 0.88, 1.0], (s.flash * 0.7).min(1.0));
        let [top, mid, low] = n.sky.map(|c| paint(lit(c), 1.0));
        // It goes with the hills when the player gets up high, or far down.
        let foot = s.horizon(0.05);
        let half = foot * 5 / 9;
        gradient(0, 0, W, half.max(2), top, mid, true);
        gradient(0, half, W, (foot - half).max(2), mid, low, true);
        rectfill(0, foot, W, (H - foot).max(0), low);
        let clear = (1.0 - n.weather.cover() * 1.1).clamp(0.0, 1.0);
        blend(Blend::Add);
        if n.night * clear > 0.02 {
            let turn = (h * 9.0) as i32;
            let mut dots = [Point::default(); 120];
            for (i, (d, &(x, y, b))) in dots.iter_mut().zip(&s.stars).enumerate() {
                let blink = if hash(i as i32, (self.t / 9) as i32, 5).is_multiple_of(23) { 0.45 } else { 1.0 };
                let k = n.night * clear * blink * (1.0 - y as f32 / 150.0);
                let c = [0xFFFFFF00, 0xCFE0FF00, 0xFFE8C800][i % 3];
                *d = Point { x: (x - turn).rem_euclid(W + 40) - 20, y, c: c | (b as f32 * k) as u32 };
            }
            points(&dots);
        }
        // Both go from the left to the right, half a day apart.
        let arc = |from: f32, long: f32| {
            let u = (h - from).rem_euclid(24.0) / long;
            (u < 1.0).then(|| (20.0 + u * (W - 40) as f32, foot as f32 + 6.0 - math::sin(u * core::f32::consts::PI) * 100.0))
        };
        if let Some((x, y)) = arc(DAWN, DUSK - DAWN) {
            let red = ((y - 40.0) / 70.0).clamp(0.0, 1.0);
            // By day its glow is light added to the sky. Low down that would come
            // out white, so there it tints the sky instead.
            for (r, a, least) in [(120.0, 0.20, 0.04), (46.0, 0.42, 0.05)] {
                let k = a * clear + least;
                blend(Blend::Add);
                self.halo(x, y, r, paint([1.0, 0.95, 0.8], k * (1.0 - red)));
                blend(Blend::Alpha);
                self.halo(x, y, r, paint([1.0, 0.62, 0.32], (k * 1.4 * red).min(1.0)));
            }
            // The sun itself is paler than its glow ever gets, or it looks dark.
            circfill(x as i32, y as i32, 8, paint(mix([1.0, 1.0, 0.96], [1.0, 0.94, 0.74], red), clear));
        }
        if let Some((x, y)) = arc(DUSK - 1.0, 11.0) {
            let k = n.night * clear;
            blend(Blend::Add);
            self.halo(x, y, 62.0, paint([0.5, 0.62, 1.0], 0.26 * k));
            blend(Blend::Alpha);
            self.sky.moon(x as i32, y as i32, k);
        }
        blend(Blend::Alpha);
        self.draw_clouds();
    }

    fn draw_clouds(&self) {
        let (s, n) = (&self.sky, &self.sky.now);
        let (cover, wind) = (n.weather.cover(), n.weather.wind);
        let dark = if matches!(n.weather.kind, Spell::Rain | Spell::Storm) { 0.45 * n.weather.strength } else { 0.0 };
        let tone = |k: f32| times(mix(n.hills, n.sky[2], 0.22), (1.0 - dark) * k);
        // They drift on by the clock; the wind of the moment only shows in how
        // they lean.
        let drift = n.ticks as f32;
        const N: i32 = 13;
        for i in 0..N {
            let r = hash(i, 0, 0xC10);
            let k = ((0.42 + cover * 0.7) * N as f32 - i as f32).clamp(0.0, 1.0);
            if k <= 0.0 {
                break;
            }
            // Far ones are small, low and slow.
            let near = (r % 3) as f32 * 0.5;
            let p = &s.clouds[(i as usize * 5 + (r >> 9) as usize % 2) % 6];
            let size = 0.55 + near * 0.5;
            let (w, h) = (p.w as f32 * size, p.h as f32 * size);
            let long = W as f32 + 2.0 * w;
            let x = ((r >> 4) as f32 % long + drift * (0.02 + near * 0.035) - n.cam.0 as f32 * (0.02 + near * 0.03)).rem_euclid(long) - w;
            let y = 74.0 - near * 56.0 + (r >> 16 & 15) as f32 - h + (n_rise(n) as f32) * (0.04 + near * 0.05);
            let m = Xform::IDENTITY.scale(size, size).skew(-wind * 0.12, 0.0).then_translate(x, y);
            image(p).draw_xf(&m, paint(tone(0.92 + near * 0.08), k * (0.7 + near * 0.3)), 0);
        }
        if cover > 0.02 {
            for (i, (pace, y, big)) in [(0.03, 0.0, 1.4), (0.07, -14.0, 2.0)].into_iter().enumerate() {
                let x = drift * pace + n.cam.0 as f32 * 0.04 * (i + 1) as f32;
                let m = Xform::IDENTITY.scale(big, big).then_translate(-x.rem_euclid(256.0 * big), y);
                let c = tone(0.86 - i as f32 * 0.14);
                let far = W as f32 / big + 256.0;
                image(&s.deck).draw_poly(&[[0.0, 0.0], [far, 0.0], [far, 64.0], [0.0, 64.0]], &m, paint(mix(c, [0.9, 0.92, 1.0], s.flash * 0.6), cover * 0.85), TEX_REPEAT);
            }
        }
    }

    /// Three rows of hills, and more and more air in front of the far ones.
    fn draw_hills(&self) {
        let s = &self.sky;
        let (n, flash) = (s.now, s.flash);
        for (i, (pace, high)) in ROWS.into_iter().enumerate() {
            let u = (n.cam.0 as f32 * pace).floor() as i32;
            let y = s.horizon(RISE[i]) + DOWN[i];
            // At night the far ones are nearly as light as the sky.
            let c = mix(n.hills, times(n.sky[2], 1.1), [0.32, 0.16, 0.04][i] * (1.0 + n.night));
            let tint = paint(mix(c, [0.8, 0.85, 1.0], flash * 0.35), 1.0);
            let img = Image::new(bytes(&s.rows[i].px), 32, LONG, high);
            let hot = if n.weather.kind == Spell::Heat { n.weather.strength * (1.0 - n.night) } else { 0.0 };
            let band = if hot > 0.1 { 3 } else { high };
            for k in 0..high / band {
                // Hot air wavers.
                let sway = if hot > 0.1 { (math::sin(self.t as f32 * 0.09 + k as f32 * 0.8 + i as f32) * hot * (0.45 + k as f32 / 60.0)).round() } else { 0.0 };
                let (v0, v1) = ((k * band) as f32, if k == high / band - 1 { high as f32 } else { (k * band + band) as f32 });
                let (u0, u1) = (u.rem_euclid(LONG) as f32, (u.rem_euclid(LONG) + W) as f32);
                let m = Xform::translate(-u0 + sway, (y - high) as f32);
                img.draw_poly(&[[u0 - 2.0, v0], [u1 + 2.0, v0], [u1 + 2.0, v1], [u0 - 2.0, v1]], &m, tint, TEX_REPEAT);
            }
            // Down from its foot, it goes on as it is there, until the next one
            // is in front of it.
            let foot = if i < 2 { s.horizon(RISE[i + 1]) + DOWN[i + 1] } else { n.low };
            if y < foot {
                let u0 = u.rem_euclid(LONG) as f32;
                let m = Xform::translate(-u0, 1.0 - high as f32).scale(1.0, (foot - y) as f32).then_translate(0.0, y as f32);
                img.draw_poly(&[[u0, high as f32 - 1.0], [u0 + W as f32, high as f32 - 1.0], [u0 + W as f32, high as f32], [u0, high as f32]], &m, tint, TEX_REPEAT);
                let mist = mix(c, n.sky[2], 0.45);
                gradient(0, y, W, 60, paint(mist, 0.0), paint(mist, 0.6), true);
                rectfill(0, y + 60, W, (n.low - y - 60).max(0), paint(mist, 0.6));
            }
            let air = (n.weather.strength * match n.weather.kind {
                Spell::Fog => [0.62, 0.52, 0.40][i],
                Spell::Sand => [0.6, 0.45, 0.32][i],
                Spell::Snow => [0.42, 0.30, 0.18][i],
                Spell::Rain | Spell::Storm => [0.4, 0.26, 0.14][i],
                Spell::Ash => [0.3, 0.2, 0.1][i],
                _ => 0.0,
            }).min(1.0);
            if air > 0.01 {
                rectfill(0, 0, W, H, paint(mix(n.sky[2], [0.86, 0.88, 1.0], flash * 0.4), air));
            }
        }
    }
}

/// How much higher than usual the screen is.
fn n_rise(n: &Now) -> i32 {
    LEVEL - FOOT - n.cam.1
}

/// The memory of a slice of pixels, for the console to write to.
fn bytes_mut(px: &mut [u32]) -> &mut [u8] {
    // SAFETY: any four bytes are a u32, and u8 has no alignment.
    unsafe { core::slice::from_raw_parts_mut(px.as_mut_ptr() as *mut u8, px.len() * 4) }
}

impl SkyView {
    /// How far down the screen the foot of something far away is, that goes
    /// up and down by this share of what the ground does.
    fn horizon(&self, share: f32) -> i32 {
        FOOT + (n_rise(&self.now) as f32 * share) as i32
    }

    /// The moon, which wanes and grows from night to night.
    fn moon(&self, x: i32, y: i32, k: f32) {
        let dark = (nights(self.now.ticks) as f32 * 0.17 % 2.0 - 1.0).abs() * 0.8;
        for dy in -7..=7i32 {
            let half = (52.0 - (dy * dy) as f32).max(0.0).sqrt();
            // The edge of the shadow is half an ellipse.
            let cut = half * (1.0 - 2.0 * dark);
            let (a, b) = ((x as f32 - half) as i32, (x as f32 + cut) as i32);
            if b >= a {
                rectfill(a, y + dy, b - a + 1, 1, paint([0.93, 0.95, 1.0], k));
            }
        }
        for (dx, dy, w) in [(-3, -2, 2), (-1, 3, 3), (-5, 1, 1), (1, -4, 2)] {
            if (dx as f32) < 5.0 - 11.0 * dark {
                rectfill(x + dx, y + dy, w, 1 + w / 2, paint([0.74, 0.78, 0.88], k));
            }
        }
    }
}
