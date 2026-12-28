//! Showcase: every drawing function, in every resolution, in both colour modes.
//!
//! LEFT/RIGHT: page   Z (A): next resolution   X (B): toggle indexed / RGBA

use amigo_sdk::math::{cos, sin};
use amigo_sdk::*;

const RESOLUTIONS: [(i32, i32); 7] =
    [res::TINY, res::POCKET, res::CLASSIC, res::WIDE, res::VGA_LO, res::WIDE_HI, res::HD_LO];
const PAGES: [&str; 4] = ["SHAPES", "IMAGES", "TEXTURE", "COLOUR"];

static ROBOT: [u8; 64] = art("
    ..7777..
    .7cccc7.
    7c1cc1c7
    7cccccc7
    .744447.
    ..7..7..
    .77..77.
    ........");

static HEART_1BPP: [u8; 8] = [0x6C, 0xFE, 0xFE, 0xFE, 0x7C, 0x38, 0x10, 0x00];

struct Showcase {
    res: usize,
    mode: Mode,
    page: usize,
    glow: Vec<u8>,
}

impl Showcase {
    fn apply_mode(&self) {
        let (w, h) = RESOLUTIONS[self.res];
        set_mode(w, h, self.mode);
    }

    /// Base palette colour `i` in whichever colour mode is active.
    fn c(&self, i: u32) -> u32 {
        match self.mode {
            Mode::Indexed => i,
            Mode::Rgba | Mode::Gl => hex(palette_get(i)),
        }
    }

    fn label(&self, s: &str, cx: i32, y: i32) {
        font(FONT_MICRO, 1);
        text_centered(s, cx, y, self.c(col::GREY));
    }

    fn shapes(&self, top: i32, w: i32, h: i32) {
        let (cols, rows) = (5, 3);
        let (cw, ch) = (w / cols, (h - top) / rows);
        let r = (cw.min(ch) / 2 - 6).max(3);
        let t = time() as f32;
        let small = ch < 34;
        for i in 0..cols * rows {
            let (x0, y0) = ((i % cols) * cw, top + (i / cols) * ch);
            let (cx, cy) = (x0 + cw / 2, y0 + if small { ch / 2 } else { ch / 2 - 3 });
            let colr = self.c([col::RED, col::ORANGE, col::YELLOW, col::LIME, col::SKY, col::PINK][i as usize % 6]);
            let name = match i {
                0 => { rect(cx - r, cy - r * 2 / 3, r * 2, r * 4 / 3, colr); "RECT" }
                1 => { rectfill(cx - r, cy - r * 2 / 3, r * 2, r * 4 / 3, colr); "RECTFILL" }
                2 => { rrect(cx - r, cy - r * 2 / 3, r * 2, r * 4 / 3, r / 3, colr); "RRECT" }
                3 => { rrectfill(cx - r, cy - r * 2 / 3, r * 2, r * 4 / 3, r / 3, colr); "RRECTFILL" }
                4 => { circ(cx, cy, r, colr); "CIRC" }
                5 => { circfill(cx, cy, r, colr); "CIRCFILL" }
                6 => { ellipse(cx, cy, r, r / 2, colr); "ELLIPSE" }
                7 => { ellipsefill(cx, cy, r, r / 2, colr); "ELLIPSEFILL" }
                8 => {
                    let a = t;
                    let p = |k: f32| (cx + (cos(a + k) * r as f32) as i32, cy + (sin(a + k) * r as f32) as i32);
                    let (p0, p1, p2) = (p(0.0), p(2.094), p(4.189));
                    tri(p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, colr);
                    "TRI"
                }
                9 => {
                    let a = -t;
                    let p = |k: f32| (cx + (cos(a + k) * r as f32) as i32, cy + (sin(a + k) * r as f32) as i32);
                    let (p0, p1, p2) = (p(0.0), p(2.094), p(4.189));
                    trifill(p0.0, p0.1, p1.0, p1.1, p2.0, p2.1, colr);
                    "TRIFILL"
                }
                10 | 11 => {
                    let mut pts = [[0i32; 2]; 10];
                    for (k, p) in pts.iter_mut().enumerate() {
                        let a = k as f32 * core::f32::consts::PI / 5.0 - core::f32::consts::FRAC_PI_2 + t * 0.5;
                        let rr = if k % 2 == 0 { r as f32 } else { r as f32 * 0.45 };
                        *p = [cx + (cos(a) * rr) as i32, cy + (sin(a) * rr) as i32];
                    }
                    if i == 10 { poly(&pts, colr); "POLY" } else { polyfill(&pts, colr); "POLYFILL" }
                }
                12 => {
                    for k in 0..12 {
                        let a = k as f32 * core::f32::consts::FRAC_PI_6 + t * 0.3;
                        line(cx, cy, cx + (cos(a) * r as f32) as i32, cy + (sin(a) * r as f32) as i32, colr);
                    }
                    "LINE"
                }
                13 => {
                    gradient(cx - r, cy - r * 2 / 3, r * 2, r * 4 / 3, self.c(col::NAVY), self.c(col::SKY), true);
                    "GRADIENT"
                }
                _ => {
                    pattern_alt(0b1010_0101_1010_0101, self.c(col::PURPLE));
                    circfill(cx, cy, r, colr);
                    pattern(0);
                    "PATTERN"
                }
            };
            if !small {
                self.label(name, x0 + cw / 2, y0 + ch - 7);
            }
        }
    }

    fn images(&self, top: i32, w: i32, h: i32) {
        let robot = Image::new(&ROBOT, 8, 8, 8);
        let s = ((h - top) / 40).clamp(1, 4);
        let cell = 8 * s + 6;
        let mut x = 6;
        let y = top + 6;
        let t = frame();
        for (flags, name) in [(0, "NONE"), (FLIP_X, "FLIPX"), (FLIP_Y, "FLIPY"), (ROT_90, "ROT90")] {
            robot.draw_ex(0, 0, 8, 8, x, y, 8 * s, 8 * s, flags);
            if s > 1 {
                self.label(name, x + 4 * s, y + 8 * s + 2);
            }
            x += cell;
        }
        // Palette remapping of the same sprite.
        for (i, &(from, to)) in [(col::SKY, col::LIME), (col::SKY, col::PINK), (col::SKY, col::ORANGE)].iter().enumerate() {
            pal(from, to);
            pal(col::RED, [col::BLUE, col::YELLOW, col::GREEN][i]);
            robot.draw_ex(0, 0, 8, 8, x, y, 8 * s, 8 * s, 0);
            pal_reset();
            x += cell;
        }
        // 1bpp bitmap tinted through pal(1, ..).
        let heart = Image::new(&HEART_1BPP, 1, 8, 8);
        let y2 = y + cell + 8;
        for (i, k) in [col::RED, col::PINK, col::ORANGE, col::YELLOW].iter().enumerate() {
            pal(1, *k);
            heart.draw_ex(0, 0, 8, 8, 6 + i as i32 * cell, y2, 8 * s, 8 * s, 0);
        }
        pal_reset();
        self.label("1BPP + PAL()", 6 + 2 * cell, y2 + 8 * s + 2);

        // 32bpp image with alpha (alpha is dithered in indexed mode).
        let glow = Image::new(&self.glow, 32, 16, 16);
        let y3 = y2 + 8 * s + 10;
        let gs = s.min(3);
        for k in 0..3 {
            glow.draw_ex(0, 0, 16, 16, 6 + k * 6 * gs, y3, 16 * gs, 16 * gs, 0);
        }
        self.label("32BPP RGBA", 6 + 8 * gs + 6 * gs, y3 + 16 * gs + 1);

        // Orbiting sprites drawn from the sprite sheet.
        Image::new(&ROBOT, 8, 8, 8).use_as_sheet(8, 8);
        let left = 6 + 4 * cell;
        let (ox, oy) = (left + (w - left) / 2, y2 + (h - y2) / 2);
        let rad = ((h - y2) / 2 - 8).min((w - left) / 2 - 8).max(8) as f32;
        for k in 0..8 {
            let a = k as f32 * 0.785 + t as f32 * 0.03;
            let flags = if k % 2 == 0 { 0 } else { FLIP_X };
            spr(0, ox + (cos(a) * rad) as i32 - 4, oy + (sin(a) * rad) as i32 - 4, flags);
        }
        spr_ex(0, ox - 4 * s, oy - 4 * s, 1, 1, s, 0);
    }

    /// Textured shapes: a 2x2 grid of an affine sprite, a polygon cut from a
    /// tiled texture, a mesh, and nearest against linear sampling.
    fn texture(&self, top: i32, w: i32, h: i32) {
        let t = time() as f32;
        let robot = Image::new(&ROBOT, 8, 8, 8);
        let (cw, ch) = (w / 2, (h - top) / 2);
        let r = (cw.min(ch) / 2 - 8).max(8) as f32;
        let mid = |i: i32| ((cw * (i % 2) + cw / 2) as f32, (top + ch * (i / 2) + ch / 2 - 4) as f32);

        let (x, y) = mid(0);
        let s = r / 6.0 * (1.0 + 0.25 * sin(t * 2.0));
        let spin = Xform::translate(-4.0, -4.0).scale(s, s).rotate(t).then_translate(x, y);
        robot.draw_xf(&spin, WHITE_TINT, 0);

        let (x, y) = mid(1);
        let mut star = [[0.0; 2]; 10];
        for (i, p) in star.iter_mut().enumerate() {
            let a = i as f32 * core::f32::consts::PI / 5.0;
            let k = if i % 2 == 0 { r } else { r * 0.5 };
            // The texture scrolls under the shape: cut it elsewhere, shift it back.
            *p = [sin(a) * k + t * 10.0, -cos(a) * k + t * 10.0];
        }
        let back = Xform::translate(-t * 10.0, -t * 10.0).rotate(-t * 0.4).then_translate(x, y);
        robot.draw_poly(&star, &back, WHITE_TINT, TEX_REPEAT);

        let (x, y) = mid(2);
        const N: usize = 8;
        let mut mesh = [Vertex::default(); N * 6];
        for i in 0..N {
            let v = |k: usize, v: f32| {
                let u = k as f32 / N as f32;
                let wave = sin(t * 4.0 - u * 6.0) * r * 0.25 * u;
                Vertex { x: x + (u * 2.0 - 1.0) * r, y: y + (v - 0.5) * r * 1.4 + wave, u: u * 16.0, v: v * 8.0 }
            };
            let (a, b, c, d) = (v(i, 0.0), v(i + 1, 0.0), v(i + 1, 1.0), v(i, 1.0));
            mesh[i * 6..i * 6 + 6].copy_from_slice(&[a, b, c, a, c, d]);
        }
        robot.draw_tris(&mesh, WHITE_TINT, TEX_REPEAT);

        let (x, y) = mid(3);
        let glow = Image::new(&self.glow, 32, 16, 16);
        for (dx, flags) in [(-0.55, 0), (0.55, TEX_LINEAR)] {
            let k = r / 14.0;
            let m = Xform::translate(-8.0, -8.0).scale(k, k).rotate(t * 0.5).then_translate(x + dx * r, y);
            glow.draw_xf(&m, rgba(255, 220, 120, 255), flags);
        }
        for (i, name) in ["XFORM", "POLY + REPEAT", "MESH", "NEAREST / LINEAR"].iter().enumerate() {
            let (x, y) = mid(i as i32);
            self.label(name, x as i32, y as i32 + r as i32 + 2);
        }
    }

    fn colour(&self, top: i32, w: i32, h: i32) {
        let avail = h - top - 4;
        let sw = (avail / 16).min(w / 2 / 16).max(1);
        let (px, py) = (4, top + 2);
        for i in 0..256u32 {
            rectfill(px + (i % 16) as i32 * sw, py + (i / 16) as i32 * sw, sw, sw, self.c(i));
        }
        let rx = px + 16 * sw + 8;
        let rw = w - rx - 4;
        let gh = (avail / 8).max(3);
        let pairs = [(col::NAVY, col::SKY), (col::WINE, col::YELLOW), (col::BLACK, col::WHITE)];
        for (i, &(a, b)) in pairs.iter().enumerate() {
            gradient(rx, py + i as i32 * (gh + 2), rw, gh, self.c(a), self.c(b), false);
        }
        let by = py + 3 * (gh + 2) + 2;
        let r = ((h - by) / 3).min(rw / 5).max(4);
        let cx = rx + rw / 2;
        let cy = by + r + r / 2;
        match self.mode {
            Mode::Rgba | Mode::Gl => {
                for (k, (m, name)) in [(Blend::Alpha, "ALPHA"), (Blend::Add, "ADD"), (Blend::Multiply, "MUL")].iter().enumerate() {
                    let bx = rx + rw * (2 * k as i32 + 1) / 6;
                    blend(Blend::Replace);
                    rectfill(bx - r, cy - r, r * 2, r * 2, rgb(60, 60, 90));
                    blend(*m);
                    let rr = r * 2 / 3;
                    circfill(bx - rr / 2, cy - rr / 3, rr, rgba(255, 60, 60, 170));
                    circfill(bx + rr / 2, cy - rr / 3, rr, rgba(60, 255, 60, 170));
                    circfill(bx, cy + rr / 2, rr, rgba(60, 120, 255, 170));
                    blend(Blend::Alpha);
                    self.label(name, bx, cy + r + 2);
                }
            }
            Mode::Indexed => {
                // Palette cycling: rotate entries 16..=21 every few frames.
                let shift = (frame() / 6) as i32;
                for k in 0..12 {
                    let idx = col::cube(5, (k % 6) as u32, 0);
                    pal(idx, col::cube(5, ((k + shift) % 6) as u32, 0));
                }
                for k in 0..12 {
                    circ(cx, cy, r - k * r / 12, col::cube(5, (k % 6) as u32, 0));
                }
                pal_reset();
                self.label("PAL() CYCLING", cx, cy + r + 2);
            }
        }
    }
}

impl Cart for Showcase {
    fn init() -> Self {
        let mut glow = vec![0u8; 16 * 16 * 4];
        for y in 0..16 {
            for x in 0..16 {
                let (dx, dy) = (x as f32 - 7.5, y as f32 - 7.5);
                let d = 1.0 - ((dx * dx + dy * dy) / 64.0).min(1.0);
                let i = (y * 16 + x) * 4;
                glow[i..i + 4].copy_from_slice(&[255, (120.0 + 135.0 * d) as u8, (60.0 * d) as u8, (255.0 * d * d) as u8]);
            }
        }
        let s = Showcase { res: 3, mode: Mode::Indexed, page: 0, glow };
        s.apply_mode();
        log!("showcase ready");
        s
    }

    fn update(&mut self) {
        if btnp(RIGHT) { self.page = (self.page + 1) % PAGES.len() }
        if btnp(LEFT) { self.page = (self.page + PAGES.len() - 1) % PAGES.len() }
        if btnp(BTN_A) {
            self.res = (self.res + 1) % RESOLUTIONS.len();
            self.apply_mode();
        }
        if btnp(BTN_B) {
            self.mode = if self.mode == Mode::Indexed { Mode::Rgba } else { Mode::Indexed };
            self.apply_mode();
        }
    }

    fn draw(&mut self) {
        let (w, h) = (width(), height());
        cls(self.c(col::NAVY));
        let top = 9;
        rectfill(0, 0, w, top - 1, self.c(col::BLACK));
        font(FONT_MICRO, 1);
        let m = if self.mode == Mode::Indexed { "INDEXED" } else { "RGBA" };
        text!(2, 1, self.c(col::WHITE), "{} {}/{}  {}X{} {}", PAGES[self.page], self.page + 1, PAGES.len(), w, h, m);
        let hint = "<> PAGE  Z RES  X MODE";
        if w >= 200 {
            text(hint, w - text_width(hint) - 2, 1, self.c(col::GREY));
        }
        match self.page {
            0 => self.shapes(top, w, h),
            1 => self.images(top, w, h),
            2 => self.texture(top, w, h),
            _ => self.colour(top, w, h),
        }
    }
}

cart!(Showcase);
