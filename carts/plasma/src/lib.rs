//! Plasma: two ways to make the same effect.
//!
//! * RGBA mode renders every pixel each frame into a buffer and pushes it with
//!   `fb_write`, then layers additive-blended glows on top.
//! * Indexed mode renders the index field once and animates it purely by
//!   rotating the palette (classic colour cycling: zero per-pixel work).
//!
//! Z (A): switch mode   X (B): switch resolution   mouse: move the glow

use amigo_sdk::math::{cos, sin};
use amigo_sdk::*;

const SIZES: [(i32, i32); 2] = [(320, 180), (160, 90)];

struct Plasma {
    mode: Mode,
    size: usize,
    sin_tab: [u8; 256],
    ramp: [[u8; 3]; 256],
    buf: Vec<u8>,
    t: u32,
}

impl Plasma {
    fn setup(&mut self) {
        let (w, h) = SIZES[self.size];
        set_mode(w, h, self.mode);
        self.buf = vec![0; fb_size()];
        if self.mode == Mode::Indexed {
            // Bake the index field once; animation is palette rotation.
            for y in 0..h {
                for x in 0..w {
                    // Indices 16..=255 animate; 0-15 stay as the base palette for the HUD.
                    self.buf[(y * w + x) as usize] = 16 + (self.field(x, y, w, 0) as u32 * 240 / 256) as u8;
                }
            }
        } else {
            palette_reset();
        }
    }

    #[inline]
    fn field(&self, x: i32, y: i32, w: i32, t: u32) -> u8 {
        let s = |i: u32| self.sin_tab[(i & 255) as usize] as u32;
        let scale = 320 / w as u32; // keep the look identical across resolutions
        let (x, y) = (x as u32 * scale, y as u32 * scale);
        let v = s(x + t) + s(y * 2 + t / 2) + s((x + y) / 2 + t * 3 / 2) + s(s(x / 2) + y + t);
        (v / 4) as u8
    }
}

impl Cart for Plasma {
    fn init() -> Self {
        let mut sin_tab = [0u8; 256];
        for (i, v) in sin_tab.iter_mut().enumerate() {
            *v = (127.5 + 127.5 * sin(i as f32 * core::f32::consts::TAU / 256.0)) as u8;
        }
        let mut ramp = [[0u8; 3]; 256];
        for (i, c) in ramp.iter_mut().enumerate() {
            let a = i as f32 * core::f32::consts::TAU / 256.0;
            *c = [
                (128.0 + 127.0 * sin(a)) as u8,
                (128.0 + 127.0 * sin(a + 2.1)) as u8,
                (128.0 + 127.0 * sin(a + 4.2)) as u8,
            ];
        }
        let mut p = Plasma { mode: Mode::Rgba, size: 0, sin_tab, ramp, buf: Vec::new(), t: 0 };
        p.setup();
        p
    }

    fn update(&mut self) {
        self.t = self.t.wrapping_add(1);
        if btnp(BTN_A) {
            self.mode = if self.mode == Mode::Rgba { Mode::Indexed } else { Mode::Rgba };
            self.setup();
        }
        if btnp(BTN_B) {
            self.size = (self.size + 1) % SIZES.len();
            self.setup();
        }
    }

    fn draw(&mut self) {
        let (w, h) = (width(), height());
        let t = self.t;
        match self.mode {
            Mode::Rgba | Mode::Gl => {
                for y in 0..h {
                    for x in 0..w {
                        let c = self.ramp[self.field(x, y, w, t) as usize];
                        let i = ((y * w + x) * 4) as usize;
                        self.buf[i..i + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
                    }
                }
                fb_write(&self.buf);
                // Additive glows on top of the software-rendered layer.
                blend(Blend::Add);
                let ft = t as f32 / 60.0;
                for k in 0..6 {
                    let a = ft + k as f32 * 1.047;
                    let (gx, gy) = (w / 2 + (cos(a) * w as f32 / 3.0) as i32, h / 2 + (sin(a * 1.3) * h as f32 / 3.0) as i32);
                    for r in (2..h / 8).rev().step_by(2) {
                        circfill(gx, gy, r, rgba(255, 200, 120, 18));
                    }
                }
                let (mx, my) = mouse();
                for r in (2..h / 5).rev().step_by(2) {
                    circfill(mx, my, r, rgba(120, 200, 255, 14));
                }
                blend(Blend::Alpha);
                rrectfill(4, 4, 150, 22, 4, rgba(0, 0, 0, 150));
                font(FONT_MICRO, 1);
                text!(9, 8, rgb(255, 255, 255), "RGBA {}X{}: FB_WRITE + ADD", w, h);
                text("Z: MODE  X: RES", 9, 15, rgb(190, 190, 190));
            }
            Mode::Indexed => {
                // Rotate the 256-entry palette through the colour ramp.
                let mut pal = [0u32; 256];
                for (i, p) in pal.iter_mut().enumerate() {
                    if i < 16 {
                        *p = palette_get(i as u32);
                    } else {
                        let c = self.ramp[((i - 16) * 256 / 240 + t as usize * 2) & 255];
                        *p = (c[0] as u32) << 16 | (c[1] as u32) << 8 | c[2] as u32;
                    }
                }
                palette_load(&pal);
                fb_write(&self.buf);
                rectfill(4, 4, 150, 16, col::BLACK);
                font(FONT_MICRO, 1);
                text!(7, 6, col::WHITE, "INDEXED {}X{}: PALETTE CYCLING", w, h);
                text("Z: MODE  X: RES", 7, 12, col::WHITE);
            }
        }
    }
}

cart!(Plasma);
