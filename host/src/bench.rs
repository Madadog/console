//! `amigo --bench`: timings for every drawing primitive in both colour modes,
//! and optionally for whole carts.

use crate::audio::modular::{self, dst, src, Cord};
use crate::audio::{pcm, Chip, FilterMode, RATE, VOICES};
use crate::cart::{Options, Runtime};
use crate::gfx::card::{Card, Draw, Vertex};
use crate::gfx::d3::{Corner, Shape, Stamp};
use crate::gfx::{Affine, ColorMode, Gfx, Sheet, Src, Tex};
use std::hint::black_box;
use std::path::{Path, PathBuf};
use std::time::Instant;

const W: i32 = 320;
const H: i32 = 180;

/// xorshift64. With `opaque`, colours have full alpha (the common case);
/// without, alpha is random too, to exercise blending.
struct Rng(u64, bool);

impl Rng {
    fn next(&mut self) -> u32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 32) as u32
    }
    fn range(&mut self, lo: i32, hi: i32) -> i32 {
        lo + (self.next() % (hi - lo) as u32) as i32
    }
    /// A colour for either mode: an index in the low byte, opaque RGBA above.
    fn color(&mut self) -> u32 {
        let alpha = if self.1 { 0xFF } else { self.next() & 0xFF };
        (self.next() & 0xFFFF_FF00) | alpha
    }
}

/// Fake cart memory: an 8bpp 128x128 sheet (index 0 = transparent), a 4bpp
/// copy at 0x4000, a 32x32 RGBA image at 0x8000, and a tile map at 0x10000.
fn memory() -> Vec<u8> {
    let mut m = vec![0u8; 0x12000];
    let mut r = Rng(99, true);
    for y in 0..128 {
        for x in 0..128 {
            // Sprites with transparent corners, like real art.
            let (cx, cy) = (x % 8, y % 8);
            let edge = (cx == 0 || cx == 7) && (cy == 0 || cy == 7);
            m[y * 128 + x] = if edge { 0 } else { (r.next() % 15 + 1) as u8 };
        }
    }
    for i in 0..128 * 128 / 2 {
        m[0x4000 + i] = (m[i * 2] << 4) | (m[i * 2 + 1] & 0xF);
    }
    for i in 0..32 * 32 {
        let a = if i % 32 < 4 { 0x40 } else { 0xFF };
        m[0x8000 + i * 4..0x8000 + i * 4 + 4].copy_from_slice(&[(i * 7) as u8, (i * 3) as u8, 200, a]);
    }
    for i in 0..64 * 32 {
        m[0x10000 + i] = (r.next() % 64) as u8;
    }
    m
}

/// A random turn and position. The angle comes from exact ratios (Pythagorean
/// triples), so the golden hashes don't depend on the platform's sine.
fn turned(r: &mut Rng) -> Affine {
    let (c, s) = [(0.6, 0.8), (-0.8, 0.6), (0.96, 0.28), (-0.28, -0.96)][r.range(0, 4) as usize];
    Affine([c, s, -s, c, r.range(-16, W) as f32, r.range(-16, H) as f32])
}

/// Looks into a box of things 80 wide, with lamps and fog.
fn field(g: &mut Gfx, r: &mut Rng) {
    let mut m = [0.0; 16];
    (m[0], m[5], m[10], m[11], m[14], m[15]) = (0.75, 1.25, -1.0, -1.0, 40.0, 40.0);
    g.d3_view(m);
    g.d3_ambient(0x404050, 0x202020);
    g.d3_fog(0x101018, 30.0, 80.0);
    for i in 0..8 {
        g.d3_light(i, [0, 0, 0].map(|_| r.range(-30, 30) as f32), 20.0, r.next(), 1.0);
    }
    g.d3_clear();
}

/// An octahedron, as `OCTAHEDRON` in the SDK.
fn octahedron() -> Shape {
    let mut words = vec![6, 8];
    for i in 0..6 {
        words.extend((0..3).map(|k| if i / 2 != k { 0.0f32 } else if i % 2 == 0 { 1.0 } else { -1.0 }.to_bits()));
    }
    for f in 0..8u32 {
        let (x, y, z) = (f & 1, 2 + (f >> 1 & 1), 4 + (f >> 2));
        words.extend(if f.count_ones() % 2 == 1 { [3, x, z, y] } else { [3, x, y, z] });
    }
    Shape::read(&words).expect("a whole shape")
}

type Case = (&'static str, u32, fn(&mut Gfx, &[u8], &mut Rng));

fn cases() -> Vec<Case> {
    vec![
        ("cls", 2_000, |g, _, r| g.cls(r.color())),
        ("pset", 200_000, |g, _, r| g.pset(r.range(-4, W + 4), r.range(-4, H + 4), r.color())),
        ("line 100px", 20_000, |g, _, r| {
            let (x, y) = (r.range(0, W), r.range(0, H));
            g.line(x, y, x + r.range(-70, 70), y + r.range(-70, 70), r.color())
        }),
        ("rect 32x24", 50_000, |g, _, r| g.rect(r.range(-16, W), r.range(-12, H), 32, 24, r.color())),
        ("rectfill 32x24", 50_000, |g, _, r| g.rectfill(r.range(-16, W), r.range(-12, H), 32, 24, r.color())),
        ("rectfill 32x24 alpha", 50_000, |g, _, r| {
            g.rectfill(r.range(-16, W), r.range(-12, H), 32, 24, (r.color() & 0xFFFF_FF00) | 0x80)
        }),
        ("rectfill 32x24 pattern", 50_000, |g, _, r| {
            g.set_pattern(0xA5A5, None);
            g.rectfill(r.range(-16, W), r.range(-12, H), 32, 24, r.color());
            g.set_pattern(0, None);
        }),
        ("rectfill full screen", 2_000, |g, _, r| g.rectfill(0, 0, W, H, r.color())),
        ("circ r12", 50_000, |g, _, r| g.circ(r.range(0, W), r.range(0, H), 12, r.color())),
        ("circfill r12", 50_000, |g, _, r| g.circfill(r.range(0, W), r.range(0, H), 12, r.color())),
        ("ellipse 30x12", 20_000, |g, _, r| g.ellipse(r.range(0, W), r.range(0, H), 30, 12, r.color())),
        ("rrectfill 40x20 r5", 50_000, |g, _, r| g.rrectfill(r.range(-20, W), r.range(-10, H), 40, 20, 5, r.color())),
        ("trifill ~40px", 50_000, |g, _, r| {
            let (x, y) = (r.range(0, W), r.range(0, H));
            g.trifill(x, y, x + r.range(-40, 40), y + r.range(-40, 40), x + r.range(-40, 40), y + r.range(-40, 40), r.color())
        }),
        ("polyfill hexagon r20", 20_000, |g, _, r| {
            let (x, y) = (r.range(0, W), r.range(0, H));
            let pts = [(x + 20, y), (x + 10, y + 17), (x - 10, y + 17), (x - 20, y), (x - 10, y - 17), (x + 10, y - 17)];
            g.polyfill(&pts, r.color())
        }),
        ("gradient 64x64", 5_000, |g, _, r| {
            let vertical = r.next() & 1 == 0;
            g.gradient(r.range(-32, W), r.range(-32, H), 64, 64, r.color(), r.color(), vertical)
        }),
        ("text 8x8, 16 chars", 20_000, |g, _, r| {
            g.set_font(0, 1);
            g.text("HELLO, AMIGO 123", r.range(-64, W), r.range(-8, H), r.color());
        }),
        ("text micro, 16 chars", 20_000, |g, _, r| {
            g.set_font(1, 1);
            g.text("HELLO, AMIGO 123", r.range(-32, W), r.range(-6, H), r.color());
            g.set_font(0, 1);
        }),
        ("spr 8x8 8bpp", 200_000, |g, m, r| {
            g.sprite(m, r.range(0, 256), r.range(-8, W), r.range(-8, H), 1, 1, 1, 0).unwrap()
        }),
        ("spr 16x16 8bpp flip", 100_000, |g, m, r| {
            g.sprite(m, r.range(0, 64) * 2, r.range(-16, W), r.range(-16, H), 2, 2, 1, 1).unwrap()
        }),
        ("spr 16x16 4bpp", 100_000, |g, m, r| {
            g.sheet = Some(Sheet { ptr: 0x4000, bpp: 4, w: 128, h: 128, cw: 8, ch: 8 });
            g.sprite(m, r.range(0, 64) * 2, r.range(-16, W), r.range(-16, H), 2, 2, 1, 0).unwrap();
            g.sheet = Some(Sheet { ptr: 0, bpp: 8, w: 128, h: 128, cw: 8, ch: 8 });
        }),
        ("spr 8x8 scaled x4", 20_000, |g, m, r| {
            g.sprite(m, r.range(0, 256), r.range(-32, W), r.range(-32, H), 1, 1, 4, 0).unwrap()
        }),
        ("blit 32x32 rgba", 20_000, |g, m, r| {
            let src = Src::new(m, 0x8000, 32, 32, 32).unwrap();
            g.blit(&src, 0, 0, 32, 32, r.range(-32, W), r.range(-32, H), 32, 32, 0)
        }),
        ("blit 64x64 rotated", 5_000, |g, m, r| {
            let src = Src::new(m, 0, 8, 128, 128).unwrap();
            g.blit(&src, 0, 0, 64, 64, r.range(-64, W), r.range(-64, H), 64, 64, 4)
        }),
        ("map 41x24 tiles (screen)", 500, |g, m, r| {
            let tiles = &m[0x10000..0x10000 + 64 * 32];
            g.map(m, tiles, 64, 0, 0, 64, 32, -r.range(0, 8), -r.range(0, 8), 0).unwrap()
        }),
        ("to_rgb (present)", 2_000, |g, _, _| {
            let mut v = Vec::new();
            g.to_rgb(&mut v);
            black_box(v);
        }),
        // Added after the golden hashes were first recorded; keep new cases last.
        ("vline / hline 60px", 50_000, |g, _, r| {
            let (x, y) = (r.range(-8, W), r.range(-30, H));
            g.line(x, y, x, y + 60, r.color());
            g.line(y, x / 2, y + 60, x / 2, r.color());
        }),
        ("blit_xf 32x32 rgba", 20_000, |g, m, r| {
            let src = Src::new(m, 0x8000, 32, 32, 32).unwrap();
            let tex = Tex { src: &src, x: 0, y: 0, w: 32, h: 32, flags: 0, tint: u32::MAX };
            g.blit_xf(&tex, &turned(r))
        }),
        ("blit_xf 32x32 linear tint", 5_000, |g, m, r| {
            let src = Src::new(m, 0x8000, 32, 32, 32).unwrap();
            let tex = Tex { src: &src, x: 0, y: 0, w: 32, h: 32, flags: 8, tint: r.color() };
            g.blit_xf(&tex, &turned(r))
        }),
        ("tex_poly hexagon 8bpp", 20_000, |g, m, r| {
            let src = Src::new(m, 0, 8, 128, 128).unwrap();
            let tex = Tex { src: &src, x: 0, y: 0, w: 128, h: 128, flags: 16, tint: u32::MAX };
            let hex = [(20.0, 0.0), (10.0, 17.0), (-10.0, 17.0), (-20.0, 0.0), (-10.0, -17.0), (10.0, -17.0)];
            g.tex_poly(&tex, &hex, &turned(r))
        }),
        ("d3_shapes 1000 stamps", 20, |g, _, r| {
            field(g, r);
            let stamps: Vec<Stamp> = (0..1000)
                .map(|_| Stamp { at: [0, 0, 0].map(|_| r.range(-40, 40) as f32), size: 1.0, faces: r.next(), rgba: r.color() | 0xFF })
                .collect();
            g.d3_shapes(&octahedron(), stamps.into_iter(), 0);
        }),
        ("d3_tris 100 textured", 20, |g, m, r| {
            field(g, r);
            let src = Src::new(m, 0, 8, 128, 128).unwrap();
            let tex = Tex { src: &src, x: 0, y: 0, w: 128, h: 128, flags: 16, tint: u32::MAX };
            let mut corners = Vec::new();
            for _ in 0..100 {
                let mid = [0, 0, 0].map(|_| r.range(-20, 20) as f32);
                corners.extend((0..3).map(|_| Corner {
                    at: mid.map(|v| v + r.range(-3, 4) as f32),
                    uv: (r.range(0, 128) as f32, r.range(0, 128) as f32),
                    rgba: r.color(),
                }));
            }
            g.d3_tris(Some(&tex), corners.into_iter(), 128);
        }),
        // Large and small ones, in all the ways there are.
        ("d3_tris 100 rgba", 20, |g, m, r| {
            field(g, r);
            let src = Src::new(m, 0x8000, 32, 32, 32).unwrap();
            for round in 0..10 {
                let flags = [0, 0, 32, 256, 512, 64, 16, 8, 1, 2][round] | 128;
                let tex = Tex { src: &src, x: 0, y: 0, w: 32, h: 32, flags, tint: if round == 1 { 0xFFC080E0 } else { !0 } };
                let mut corners = Vec::new();
                for _ in 0..10 {
                    let mid = [0, 0, 0].map(|_| r.range(-20, 20) as f32 + if round == 5 { 20.0 } else { 0.0 });
                    let size = r.range(1, 12);
                    corners.extend((0..3).map(|_| Corner {
                        at: mid.map(|v| v + r.range(-size, size + 1) as f32 * 0.7),
                        uv: (r.range(-9, 41) as f32 * 0.9, r.range(-9, 41) as f32 * 0.9),
                        rgba: if round % 2 == 0 { r.color() | 0xFF } else { r.color() },
                    }));
                }
                g.d3_tris((round != 4).then_some(&tex), corners.into_iter(), flags);
            }
        }),
    ]
}

/// Run each case `n` times (after a short warm-up), returning ns per call.
fn time(g: &mut Gfx, mem: &[u8], case: &Case, scale: f64) -> f64 {
    let n = ((case.1 as f64 * scale) as u32).max(1);
    let mut r = Rng(12345, true);
    for _ in 0..n / 10 {
        (case.2)(g, mem, &mut r);
    }
    let t = Instant::now();
    for _ in 0..n {
        (case.2)(g, mem, &mut r);
    }
    t.elapsed().as_secs_f64() * 1e9 / n as f64
}

fn setup(mode: ColorMode) -> Gfx {
    let mut g = Gfx::new(W, H, mode);
    g.sheet = Some(Sheet { ptr: 0, bpp: 8, w: 128, h: 128, cw: 8, ch: 8 });
    g.palt(0, true);
    g
}

/// The sound chip in a few states of business.
fn chips() -> Vec<(&'static str, Chip)> {
    const SAW: [u8; 32] = {
        let mut w = [0; 32];
        let mut i = 0;
        while i < 32 {
            w[i] = (i as i32 * 8 - 127) as u8;
            i += 1;
        }
        w
    };
    // Notes held on `n` channels, through a filter.
    let plain = |n: i32| {
        let mut c = Chip::default();
        for ch in 0..n {
            c.set_wave(ch, &SAW);
            if let Some(v) = c.voice(ch) {
                v.set_freq(220.0 + 110.0 * ch as f32);
                v.filter = FilterMode::Low;
                v.note_on();
            }
        }
        c
    };
    // Half waves and half samples, all sent to a smeared echo, with vibrato, a
    // filter envelope and autopan; two channels FM others and two have dirt.
    // Flat out, all of them do all of it, with every cord in use.
    let busy = |flat_out: bool| {
        let mut c = plain(VOICES as i32);
        let noise: Vec<u8> = (0..8000u32).map(|i| (i.wrapping_mul(2654435761) >> 24) as u8).collect();
        let _ = c.bank.load(0, &noise, pcm::PCM_8BIT);
        c.echo.set(0.2, 0.7, 3000.0, 0.5, 1.0);
        for ch in 0..VOICES as i32 {
            if ch % 2 == 1 {
                c.set_sample(ch, 0, 25.0, pcm::LOOP | if ch % 4 == 1 { pcm::SMOOTH } else { 0 });
            }
            c.set_seq(ch, &[0, 7, 12, 3], 6.0, modular::SEQ_LOOP);
            let Some(v) = c.voice(ch) else { continue };
            v.send = 0.5;
            v.env2.set(0.1, 0.1, 0.8, 0.1);
            if flat_out || ch < 2 {
                (v.drive, v.crush, v.shape) = (0.4, 0.2, 0.3);
            }
            let other = src::CHANNEL as i32 + (ch + 2) % VOICES as i32;
            let cords = [
                (src::LFO_A as i32, dst::PITCH, 0.05),
                (src::ENV2 as i32, dst::CUTOFF, 1.0),
                (src::LFO_B as i32, dst::PAN, 0.5),
                (other | (src::ENV2 as i32 + 1) << 8, dst::PHASE, 0.2),
                (src::SEQ as i32, dst::PITCH, 1.0),
                (src::NOISE as i32, dst::LEVEL, 0.1),
                (src::LFO_B as i32, dst::SHAPE, 0.4),
                (src::PITCH as i32, dst::CRUSH, 0.05),
            ];
            let used = if flat_out { 8 } else if ch < 2 { 4 } else { 3 };
            for (src, dst, amount) in cords.into_iter().take(used) {
                v.plug(Cord { src, dst: dst as i32, amount });
            }
            v.note_on();
        }
        c
    };
    // Notes long gone, with every filter and the output winding down.
    let mut quiet = plain(4);
    quiet.render(RATE as usize / 10);
    quiet.voices.iter_mut().for_each(|v| v.note_off());
    quiet.render(RATE as usize * 3);
    vec![
        ("sound: silence", Chip::default()),
        ("sound: after 3 s silence", quiet),
        ("sound: 4 plain channels", plain(4)),
        ("sound: 8 plain channels", plain(8)),
        ("sound: 8 busy channels", busy(false)),
        ("sound: 8 flat out", busy(true)),
    ]
}

/// `frames` and `seed` are for the carts.
pub fn run(filter: Option<&str>, carts: Option<&Path>, scale: f64, frames: u32, seed: u64) -> Result<(), String> {
    let mem = memory();
    println!("Amigo drawing benchmark, {W}x{H}. Times are per call (lower is better).\n");
    println!("{:<26} {:>12} {:>12}", "primitive", "indexed", "rgba");
    let mut total = [0.0f64; 2];
    for case in cases() {
        if filter.is_some_and(|f| !case.0.contains(f)) {
            continue;
        }
        let mut t = [0.0; 2];
        for (i, mode) in [ColorMode::Indexed, ColorMode::Rgba].into_iter().enumerate() {
            let mut g = setup(mode);
            t[i] = time(&mut g, &mem, &case, scale);
            total[i] += t[i].ln();
        }
        println!("{:<26} {:>12} {:>12}", case.0, fmt_ns(t[0]), fmt_ns(t[1]));
    }
    let n = cases().iter().filter(|c| filter.is_none_or(|f| c.0.contains(f))).count();
    if n > 0 {
        let mean = total.map(|t| fmt_ns((t / n as f64).exp()));
        println!("{:<26} {:>12} {:>12}", "geometric mean", mean[0], mean[1]);
    }

    println!("\n{:<26} {:>12}", "sound chip", "per frame");
    for (name, mut chip) in chips().into_iter().filter(|c| filter.is_none_or(|f| c.0.contains(f))) {
        let frames = (30.0 * scale) as u32 + 1;
        // The best of many goes: the machine has other things to do.
        let best = (0..80).map(|_| {
            let t = Instant::now();
            for _ in 0..frames {
                chip.render_frame(60);
                black_box(chip.take());
            }
            t.elapsed().as_secs_f64() * 1e9 / frames as f64
        });
        println!("{name:<26} {:>12}", fmt_ns(best.fold(f64::MAX, f64::min)));
    }

    let Some(target) = carts else { return Ok(()) };
    let list: Vec<PathBuf> = if target.is_dir() {
        let mut v: Vec<_> = std::fs::read_dir(target)
            .map_err(|e| e.to_string())?
            .filter_map(|e| e.ok().map(|e| e.path()))
            .filter(|p| matches!(p.extension().and_then(|e| e.to_str()), Some("wasm" | "wat")))
            .collect();
        v.sort();
        v
    } else {
        vec![target.to_path_buf()]
    };
    println!("\n{:<26} {:>10} {:>10} {:>10} {:>10} {:>11}", format!("cart ({frames} frames)"), "per frame", "slowest 1%", "update", "draw", "fuel/frame");
    for path in list {
        let name = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
        // 3D for a graphics card is timed with one that costs nothing too.
        for card in [false, true] {
            let t = match play(&path, frames, seed, card) {
                Ok(t) => t,
                Err(e) => {
                    println!("{name:<26} error: {e}");
                    break;
                }
            };
            if card && !t.gl {
                break;
            }
            let name = if card { "  without drawing its 3D" } else { &name };
            println!(
                "{name:<26} {:>10} {:>10} {:>10} {:>10} {:>10}K",
                fmt_ns(t.mean), fmt_ns(t.slowest), fmt_ns(t.parts[0]), fmt_ns(t.parts[1]), t.fuel / 1000
            );
        }
    }
    Ok(())
}

/// How long the frames of a cart took, in nanoseconds.
struct Took {
    mean: f64,
    /// The mean of the slowest hundredth: what is felt as a hitch.
    slowest: f64,
    /// In `update` and in `draw`.
    parts: [f64; 2],
    fuel: u64,
    /// It asked for the graphics card.
    gl: bool,
}

fn play(path: &Path, frames: u32, seed: u64, card: bool) -> Result<Took, String> {
    if card {
        crate::gfx::card::plug_in(Box::new(Idle));
    }
    let mut rt = Runtime::load(path, &Options { fuel: 500_000_000, seed, persist: false, record: false });
    for _ in 0..30 {
        rt.frame();
    }
    let (spent, burnt) = (rt.spent, rt.burnt);
    let mut took: Vec<f64> = (0..frames)
        .map(|_| {
            let t = Instant::now();
            rt.frame();
            rt.console_mut().audio.take();
            t.elapsed().as_secs_f64() * 1e9
        })
        .collect();
    if card {
        crate::gfx::card::unplug();
    }
    if let Some(e) = &rt.error {
        return Err(e.clone());
    }
    let n = frames as f64;
    let mean = took.iter().sum::<f64>() / n;
    took.sort_by(|a, b| b.total_cmp(a));
    let worst = took.len().div_ceil(100);
    Ok(Took {
        mean,
        slowest: took[..worst].iter().sum::<f64>() / worst as f64,
        parts: std::array::from_fn(|i| (rt.spent[i] - spent[i]) * 1e9 / n),
        fuel: (0..2).map(|i| rt.burnt[i] - burnt[i]).sum::<u64>() / frames as u64,
        gl: rt.console().gfx.mode_number() == crate::gfx::MODE_GL,
    })
}

/// A graphics card that draws nothing, and takes no time over it.
struct Idle;

impl Card for Idle {
    fn show(&mut self, _: i32, _: i32, _: &[u32]) -> bool {
        true
    }
    fn take(&mut self, _: i32, _: i32, _: &mut [u32]) -> bool {
        true
    }
    fn clear_depth(&mut self) {}
    fn mesh(&mut self, _: u32, _: &[Vertex]) {}
    fn image(&mut self, _: u32, _: u32, _: u32, _: &[u8]) {}
    fn drop_mesh(&mut self, _: u32) {}
    fn drop_image(&mut self, _: u32) {}
    fn draw(&mut self, _: &Draw) {}
}

fn fmt_ns(ns: f64) -> String {
    if ns >= 1e6 {
        format!("{:.2} ms", ns / 1e6)
    } else if ns >= 1e3 {
        format!("{:.2} µs", ns / 1e3)
    } else {
        format!("{ns:.0} ns")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fnv(h: &mut u64, bytes: &[u8]) {
        for &b in bytes {
            *h ^= b as u64;
            *h = h.wrapping_mul(0x100000001b3);
        }
    }

    /// Every primitive under several draw states, hashed. The constants were
    /// recorded before the drawing code was optimised: optimisations must
    /// not change a single pixel.
    #[test]
    fn optimisations_preserve_pixels() {
        let mem = memory();
        let mut report = String::new();
        let mut failed = false;
        for (ci, case) in cases().iter().enumerate() {
            if case.0.starts_with("to_rgb") {
                continue;
            }
            let mut h = 0xcbf29ce484222325u64;
            for mode in [ColorMode::Indexed, ColorMode::Rgba] {
                for config in 0..4 {
                    let mut g = setup(mode);
                    g.cls(0x10203040 | 0xFF);
                    match config {
                        1 => {
                            g.camera(5, -3);
                            g.clip(11, 7, 250, 150);
                        }
                        2 => g.set_pattern(0x5A3C, Some(0x33669980)),
                        3 => {
                            g.set_blend(2);
                            g.pal(3, 9);
                            g.palt(5, true);
                        }
                        _ => {}
                    }
                    let mut r = Rng(777 + ci as u64, false);
                    for _ in 0..150 {
                        (case.2)(&mut g, &mem, &mut r);
                    }
                    let mut px = vec![0u8; g.fb_bytes()];
                    g.fb_read(&mut px);
                    fnv(&mut h, &px);
                }
            }
            let want = GOLDEN.iter().find(|g| g.0 == case.0).map(|g| g.1);
            report += &format!("        (\"{}\", {h:#018x}),\n", case.0);
            if want != Some(h) {
                failed = true;
                eprintln!("{}: got {h:#018x}, want {want:x?}", case.0);
            }
        }
        if failed {
            eprintln!("const GOLDEN: &[(&str, u64)] = &[\n{report}    ];");
            panic!("drawing output changed");
        }
    }

    const GOLDEN: &[(&str, u64)] = &[
        ("cls", 0x9e084b3d8694ab25),
        ("pset", 0x7750be25da3d0ec7),
        ("line 100px", 0xfe1ea745120d31b6),
        ("rect 32x24", 0x5d97d02be3c3bf1b),
        ("rectfill 32x24", 0x0e9a6f9fa5ced8d1),
        ("rectfill 32x24 alpha", 0x8cbf43b783270dfd),
        ("rectfill 32x24 pattern", 0xfdb0e9e1d9d5a9b5),
        ("rectfill full screen", 0xbfb746d9ed18ccd1),
        ("circ r12", 0x6c416e9a026dde3c),
        ("circfill r12", 0xe3022f01d997df2c),
        ("ellipse 30x12", 0xd56341ec4445dd5c),
        ("rrectfill 40x20 r5", 0xb11e411d4a43e83f),
        ("trifill ~40px", 0x61472b655ff6e332),
        ("polyfill hexagon r20", 0x15d4da02a3d19a7e),
        ("gradient 64x64", 0xb41668b78d27bc64), // re-recorded when the case gained horizontal gradients; see gfx::tests::fast_paths_match_reference
        ("text 8x8, 16 chars", 0x57e4857120dfecf7),
        ("text micro, 16 chars", 0xe6b58a333c0fce77),
        ("spr 8x8 8bpp", 0x4868caea4d2a8f7b),
        ("spr 16x16 8bpp flip", 0x34dc6df473ac94de),
        ("spr 16x16 4bpp", 0x56d25f7cf1ced486),
        ("spr 8x8 scaled x4", 0xc831c903a868ef3f),
        ("blit 32x32 rgba", 0x224e683213bd3943),
        ("blit 64x64 rotated", 0xb9a01415a3cf6f1c),
        ("map 41x24 tiles (screen)", 0xdea6c820c77b20db),
        ("vline / hline 60px", 0x1ac424a7a42879b3), // checked against Bresenham in gfx::tests
        ("blit_xf 32x32 rgba", 0x634911a98f2ad087), // these three: checked against blit in gfx::tex::tests
        ("blit_xf 32x32 linear tint", 0x4d4c791caef05d71),
        ("tex_poly hexagon 8bpp", 0xe6bc36875a2b842e),
        ("d3_shapes 1000 stamps", 0x5857b0f35d62f5f9), // these two: checked against each other in gfx::d3::tests
        ("d3_tris 100 textured", 0x774a687ec481c84e),
        ("d3_tris 100 rgba", 0x2e06c77dc1fe455b), // recorded before triangles were filled eight pixels at a time
    ];
}
