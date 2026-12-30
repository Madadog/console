//! The Amigo video chip: an indexed (8-bit palette) or RGBA (32-bit) framebuffer
//! at a resolution chosen by the cart, plus the drawing pipeline.
//!
//! Colour values passed to drawing functions are interpreted per mode:
//! * Indexed: the low 8 bits are a palette index (remapped through `pal`).
//! * RGBA: `0xRRGGBBAA`, composited with the current blend mode.

use crate::font;

pub mod card;
pub mod d3;
pub mod light;
mod tex;
pub use tex::{Affine, Tex};
use tex::{TEX_LINEAR, TEX_REPEAT};
use std::sync::atomic::{AtomicU32, Ordering};

pub const MIN_DIM: i32 = 16;
pub const MAX_W: i32 = 1280;
pub const MAX_H: i32 = 720;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMode {
    Indexed = 0,
    Rgba = 1,
}

/// What `set_mode` is given for an RGBA screen on which the graphics card
/// draws the 3D, where there is one.
pub const MODE_GL: i32 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blend {
    Replace = 0,
    Alpha = 1,
    Add = 2,
    Multiply = 3,
}

const BAYER4: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

pub const FLIP_X: u32 = 1;
pub const FLIP_Y: u32 = 2;
pub const ROT_90: u32 = 4;

/// A borrowed image living in cart memory.
pub struct Src<'a> {
    data: &'a [u8],
    bpp: u32,
    stride: u32,
}

impl<'a> Src<'a> {
    /// Validates that `rows` rows of `stride` pixels at `ptr` lie inside `mem`.
    pub fn new(mem: &'a [u8], ptr: u32, bpp: u32, stride: u32, rows: u32) -> Result<Self, String> {
        if !matches!(bpp, 1 | 2 | 4 | 8 | 32) {
            return Err(format!("unsupported bits-per-pixel {bpp} (use 1, 2, 4, 8 or 32)"));
        }
        let pixels = stride as u64 * rows as u64;
        let bytes = (pixels * bpp as u64).div_ceil(8);
        let end = ptr as u64 + bytes;
        if end > mem.len() as u64 {
            return Err(format!("image at {ptr:#x} ({bytes} bytes) is outside cart memory"));
        }
        Ok(Src { data: &mem[ptr as usize..end as usize], bpp, stride })
    }
}

#[derive(Clone, Copy)]
pub struct Sheet {
    pub ptr: u32,
    pub bpp: u32,
    pub w: u32,
    pub h: u32,
    pub cw: u32,
    pub ch: u32,
}

pub struct Gfx {
    pub w: i32,
    pub h: i32,
    pub mode: ColorMode,
    /// The cart asked for the graphics card.
    gl: bool,
    /// The screen is on the card, and `rgba` is as it was before that.
    on_card: bool,
    /// Some of the screen may have been drawn by a card, or on its behalf.
    shown_by_card: bool,
    /// Tells carts apart on the card.
    id: u32,
    idx: Vec<u8>,
    rgba: Vec<u32>,
    /// Display palette, 0xRRGGBB.
    pub palette: [u32; 256],
    draw_pal: [u8; 256],
    transparent: [bool; 256],
    clip: (i32, i32, i32, i32), // x0, y0, x1, y1 (exclusive)
    cam: (i32, i32),
    pattern: u16,
    pattern_alt: Option<u32>,
    blend: Blend,
    font: u8,
    font_scale: i32,
    pub sheet: Option<Sheet>,
    /// Direct-mapped cache of RGB -> nearest palette index (key 0 = empty).
    nearest: Vec<(u32, u8)>,
    /// Reused buffers, so drawing never allocates in steady state.
    scratch_a: Vec<u32>,
    scratch_b: Vec<u32>,
    line: Vec<u32>,
    rows: Vec<(i32, i32)>,
    d3: d3::D3,
}

static LAST_ID: AtomicU32 = AtomicU32::new(0);
const NEAREST_SLOTS: usize = 4096;

impl Gfx {
    pub fn new(w: i32, h: i32, mode: ColorMode) -> Gfx {
        let mut g = Gfx {
            w: 0,
            h: 0,
            mode,
            gl: false,
            on_card: false,
            shown_by_card: false,
            id: LAST_ID.fetch_add(1, Ordering::Relaxed),
            idx: Vec::new(),
            rgba: Vec::new(),
            palette: default_palette(),
            draw_pal: [0; 256],
            transparent: [false; 256],
            clip: (0, 0, 0, 0),
            cam: (0, 0),
            pattern: 0,
            pattern_alt: None,
            blend: Blend::Alpha,
            font: 0,
            font_scale: 1,
            sheet: None,
            nearest: Vec::new(),
            scratch_a: Vec::new(),
            scratch_b: Vec::new(),
            line: Vec::new(),
            rows: Vec::new(),
            d3: d3::D3::default(),
        };
        g.set_mode(w, h, mode).expect("valid default mode");
        g
    }

    /// Switches resolution and colour mode. Clears the screen and resets draw state
    /// (the palette and sprite sheet are kept).
    pub fn set_mode(&mut self, w: i32, h: i32, mode: ColorMode) -> Result<(), String> {
        if !(MIN_DIM..=MAX_W).contains(&w) || !(MIN_DIM..=MAX_H).contains(&h) {
            return Err(format!("resolution {w}x{h} out of range ({MIN_DIM}..={MAX_W} x {MIN_DIM}..={MAX_H})"));
        }
        self.w = w;
        self.h = h;
        self.mode = mode;
        (self.gl, self.on_card, self.shown_by_card) = (false, false, false);
        let n = (w * h) as usize;
        match mode {
            ColorMode::Indexed => {
                self.idx = vec![0; n];
                self.rgba = Vec::new();
            }
            ColorMode::Rgba => {
                self.rgba = vec![0x000000FF; n];
                self.idx = Vec::new();
            }
        }
        self.reset_state();
        Ok(())
    }

    /// `set_mode` as carts call it, with a number for the mode.
    pub fn set_mode_number(&mut self, w: i32, h: i32, mode: i32) -> Result<(), String> {
        self.set_mode(w, h, if mode == 1 || mode == MODE_GL { ColorMode::Rgba } else { ColorMode::Indexed })?;
        self.gl = mode == MODE_GL;
        // The card still has the depths of the screen that was.
        self.d3.stale |= self.gl;
        Ok(())
    }

    pub fn mode_number(&self) -> i32 {
        if self.gl { MODE_GL } else { self.mode as i32 }
    }

    pub fn reset_state(&mut self) {
        self.pal_reset();
        self.clip = (0, 0, self.w, self.h);
        self.cam = (0, 0);
        self.pattern = 0;
        self.pattern_alt = None;
        self.blend = Blend::Alpha;
        self.font = 0;
        self.font_scale = 1;
    }

    // ------------------------------------------------------------------ state

    pub fn clip(&mut self, x: i32, y: i32, w: i32, h: i32) {
        let x0 = x.clamp(0, self.w);
        let y0 = y.clamp(0, self.h);
        let x1 = x.saturating_add(w.max(0)).clamp(0, self.w);
        let y1 = y.saturating_add(h.max(0)).clamp(0, self.h);
        self.clip = (x0, y0, x1, y1);
    }

    pub fn noclip(&mut self) {
        self.clip = (0, 0, self.w, self.h);
    }

    pub fn camera(&mut self, x: i32, y: i32) {
        self.cam = (x, y);
    }

    pub fn set_pattern(&mut self, bits: u32, alt: Option<u32>) {
        self.pattern = bits as u16;
        self.pattern_alt = alt;
    }

    pub fn set_blend(&mut self, mode: i32) {
        self.blend = match mode {
            0 => Blend::Replace,
            2 => Blend::Add,
            3 => Blend::Multiply,
            _ => Blend::Alpha,
        };
    }

    pub fn pal(&mut self, from: u32, to: u32) {
        self.draw_pal[(from & 0xFF) as usize] = to as u8;
    }

    pub fn palt(&mut self, c: u32, t: bool) {
        self.transparent[(c & 0xFF) as usize] = t;
    }

    pub fn pal_reset(&mut self) {
        for i in 0..256 {
            self.draw_pal[i] = i as u8;
            self.transparent[i] = false;
        }
        self.transparent[0] = true;
    }

    pub fn palette_set(&mut self, i: u32, rgb: u32) {
        self.palette[(i & 0xFF) as usize] = rgb & 0xFFFFFF;
        self.nearest.clear();
    }

    pub fn palette_reset(&mut self) {
        self.palette = default_palette();
        self.nearest.clear();
    }

    /// Serialize everything the cart can observe (not the colour-match cache).
    pub fn save_state(&self, e: &mut crate::state::Enc) {
        e.i32(self.w);
        e.i32(self.h);
        debug_assert!(!self.on_card);
        e.u8(self.mode_number() as u8 | (self.shown_by_card as u8) << 2);
        e.sparse(&self.idx);
        let rgba: Vec<u8> = self.rgba.iter().flat_map(|p| p.to_le_bytes()).collect();
        e.sparse(&rgba);
        for p in self.palette {
            e.u32(p);
        }
        e.bytes(&self.draw_pal);
        let t: Vec<u8> = self.transparent.iter().map(|&b| b as u8).collect();
        e.bytes(&t);
        for v in [self.clip.0, self.clip.1, self.clip.2, self.clip.3, self.cam.0, self.cam.1] {
            e.i32(v);
        }
        e.u32(self.pattern as u32);
        e.bool(self.pattern_alt.is_some());
        e.u32(self.pattern_alt.unwrap_or(0));
        e.u8(self.blend as u8);
        e.u8(self.font);
        e.i32(self.font_scale);
        e.bool(self.sheet.is_some());
        let s = self.sheet.unwrap_or(Sheet { ptr: 0, bpp: 0, w: 0, h: 0, cw: 0, ch: 0 });
        for v in [s.ptr, s.bpp, s.w, s.h, s.cw, s.ch] {
            e.u32(v);
        }
    }

    pub fn load_state(&mut self, d: &mut crate::state::Dec) -> crate::state::R<()> {
        let (w, h) = (d.i32()?, d.i32()?);
        let mode = d.u8()?;
        self.set_mode_number(w, h, (mode & 3) as i32)?;
        self.shown_by_card = mode & 4 != 0;
        let idx = d.sparse()?;
        let rgba = d.sparse()?;
        if idx.len() != self.idx.len() || rgba.len() != self.rgba.len() * 4 {
            return Err("save state framebuffer size mismatch".into());
        }
        self.idx = idx;
        for (p, c) in self.rgba.iter_mut().zip(rgba.chunks_exact(4)) {
            *p = u32::from_le_bytes([c[0], c[1], c[2], c[3]]);
        }
        for p in self.palette.iter_mut() {
            *p = d.u32()?;
        }
        let dp = d.bytes()?;
        let t = d.bytes()?;
        if dp.len() != 256 || t.len() != 256 {
            return Err("save state palette is corrupt".into());
        }
        self.draw_pal.copy_from_slice(dp);
        for (x, &v) in self.transparent.iter_mut().zip(t) {
            *x = v != 0;
        }
        self.clip = (d.i32()?, d.i32()?, d.i32()?, d.i32()?);
        self.cam = (d.i32()?, d.i32()?);
        self.pattern = d.u32()? as u16;
        let has_alt = d.bool()?;
        let alt = d.u32()?;
        self.pattern_alt = has_alt.then_some(alt);
        self.set_blend(d.u8()? as i32);
        self.font = d.u8()?;
        self.font_scale = d.i32()?;
        let has_sheet = d.bool()?;
        let v: Vec<u32> = (0..6).map(|_| d.u32()).collect::<Result<_, _>>()?;
        self.sheet = has_sheet.then_some(Sheet { ptr: v[0], bpp: v[1], w: v[2], h: v[3], cw: v[4], ch: v[5] });
        self.nearest.clear();
        Ok(())
    }

    pub fn set_font(&mut self, id: i32, scale: i32) {
        self.font = id.clamp(0, 1) as u8;
        self.font_scale = scale.clamp(1, 16);
    }

    // ------------------------------------------------------------- pixel core

    #[inline]
    fn in_clip(&self, x: i32, y: i32) -> bool {
        x >= self.clip.0 && y >= self.clip.1 && x < self.clip.2 && y < self.clip.3
    }

    /// Writes a colour at screen coordinates already clipped; applies remap/blend.
    #[inline]
    fn put(&mut self, x: i32, y: i32, c: u32) {
        let i = (y * self.w + x) as usize;
        match self.mode {
            ColorMode::Indexed => self.idx[i] = self.draw_pal[(c & 0xFF) as usize],
            ColorMode::Rgba => self.rgba[i] = blend(self.blend, self.rgba[i], c),
        }
    }

    #[inline]
    fn pattern_color(&self, x: i32, y: i32, c: u32) -> Option<u32> {
        if self.pattern == 0 {
            return Some(c);
        }
        let bit = 15 - ((y & 3) * 4 + (x & 3));
        if self.pattern & (1 << bit) != 0 {
            self.pattern_alt
        } else {
            Some(c)
        }
    }

    /// World-space plot with camera, clip and fill pattern.
    #[inline]
    fn plot(&mut self, x: i32, y: i32, c: u32) {
        let (x, y) = (x - self.cam.0, y - self.cam.1);
        if self.in_clip(x, y) {
            if let Some(c) = self.pattern_color(x, y, c) {
                self.put(x, y, c);
            }
        }
    }

    /// Horizontal span x0..=x1 in world space.
    fn span(&mut self, x0: i32, x1: i32, y: i32, c: u32) {
        let (mut a, mut b) = if x0 <= x1 { (x0, x1) } else { (x1, x0) };
        let y = y - self.cam.1;
        if y < self.clip.1 || y >= self.clip.3 {
            return;
        }
        a = (a - self.cam.0).max(self.clip.0);
        b = (b - self.cam.0).min(self.clip.2 - 1);
        if a > b {
            return;
        }
        let row = (y * self.w) as usize;
        let (i0, i1) = (row + a as usize, row + b as usize + 1);
        if self.pattern == 0 {
            match self.mode {
                ColorMode::Indexed => self.idx[i0..i1].fill(self.draw_pal[(c & 0xFF) as usize]),
                ColorMode::Rgba => fill_rgba(&mut self.rgba[i0..i1], self.blend, c),
            }
            return;
        }
        // The pattern's four bits for this row, leftmost pixel in bit 3,
        // resolved to a colour (or nothing) per column phase.
        let bits = (self.pattern >> (12 - (y & 3) * 4)) & 0xF;
        let phase: [Option<u32>; 4] = std::array::from_fn(|k| if bits & (8 >> k) == 0 { Some(c) } else { self.pattern_alt });
        match self.mode {
            ColorMode::Indexed => {
                let ph = phase.map(|p| p.map(|c| self.draw_pal[(c & 0xFF) as usize]));
                for (x, o) in (a..=b).zip(&mut self.idx[i0..i1]) {
                    if let Some(v) = ph[(x & 3) as usize] {
                        *o = v;
                    }
                }
            }
            ColorMode::Rgba => {
                let mode = self.blend;
                for (x, o) in (a..=b).zip(&mut self.rgba[i0..i1]) {
                    if let Some(c) = phase[(x & 3) as usize] {
                        *o = blend(mode, *o, c);
                    }
                }
            }
        }
    }

    /// Vertical run ya..=yb at column x, in world space.
    fn vline(&mut self, x: i32, ya: i32, yb: i32, c: u32) {
        let sx = x - self.cam.0;
        if sx < self.clip.0 || sx >= self.clip.2 {
            return;
        }
        let a = (ya - self.cam.1).max(self.clip.1);
        let b = (yb - self.cam.1).min(self.clip.3 - 1);
        if self.pattern == 0 && self.mode == ColorMode::Indexed {
            let v = self.draw_pal[(c & 0xFF) as usize];
            let w = self.w as usize;
            for sy in a..=b {
                self.idx[sy as usize * w + sx as usize] = v;
            }
            return;
        }
        for sy in a..=b {
            if let Some(c) = self.pattern_color(sx, sy, c) {
                self.put(sx, sy, c);
            }
        }
    }

    fn plot_points(&mut self, pts: &mut Vec<(i32, i32)>, c: u32) {
        pts.sort_unstable();
        pts.dedup();
        for &(x, y) in pts.iter() {
            self.plot(x, y, c);
        }
    }

    // ------------------------------------------------------------- primitives

    pub fn cls(&mut self, c: u32) {
        // Whatever a card has drawn is gone.
        (self.on_card, self.shown_by_card) = (false, false);
        match self.mode {
            ColorMode::Indexed => self.idx.fill(c as u8),
            ColorMode::Rgba => self.rgba.fill(c),
        }
    }

    pub fn pset(&mut self, x: i32, y: i32, c: u32) {
        self.plot(x, y, c);
    }

    /// Reads a screen pixel (screen space, camera ignored).
    pub fn pget(&self, x: i32, y: i32) -> u32 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h {
            return 0;
        }
        let i = (y * self.w + x) as usize;
        match self.mode {
            ColorMode::Indexed => self.idx[i] as u32,
            ColorMode::Rgba => self.rgba[i],
        }
    }

    fn line_impl(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32, last: bool) {
        // Axis-aligned lines cover the same pixels as Bresenham; draw them as runs.
        if y0 == y1 && (last || x0 != x1) {
            let x1 = if last { x1 } else { x1 - (x1 - x0).signum() };
            return self.span(x0, x1, y0, c);
        }
        if x0 == x1 && y0 != y1 {
            let y1 = if last { y1 } else { y1 - (y1 - y0).signum() };
            return self.vline(x0, y0.min(y1), y0.max(y1), c);
        }
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let (mut x, mut y, mut err) = (x0, y0, dx + dy);
        loop {
            let end = x == x1 && y == y1;
            if !end || last {
                self.plot(x, y, c);
            }
            if end {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x += sx;
            }
            if e2 <= dx {
                err += dx;
                y += sy;
            }
        }
    }

    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        self.line_impl(x0, y0, x1, y1, c, true);
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        self.span(x, x + w - 1, y, c);
        if h > 1 {
            self.span(x, x + w - 1, y + h - 1, c);
        }
        for yy in y + 1..y + h - 1 {
            self.plot(x, yy, c);
            if w > 1 {
                self.plot(x + w - 1, yy, c);
            }
        }
    }

    pub fn rectfill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let (y0, y1) = (y.max(self.clip.1 + self.cam.1), (y + h).min(self.clip.3 + self.cam.1));
        for yy in y0..y1 {
            self.span(x, x + w - 1, yy, c);
        }
    }

    /// For each row `dy` in 0..=ry, the range of |dx| covered by the
    /// first-quadrant outline of an ellipse (both axis scans, so no gaps).
    /// Rows with no outline pixel hold (i32::MAX, -1).
    fn ellipse_rows(&mut self, rx: i32, ry: i32) {
        let rows = &mut self.rows;
        rows.clear();
        rows.resize(ry as usize + 1, (i32::MAX, -1));
        let mut add = |x: i32, y: i32| {
            let r = &mut rows[y as usize];
            r.0 = r.0.min(x);
            r.1 = r.1.max(x);
        };
        if rx == 0 || ry == 0 {
            for x in 0..=rx {
                add(x, 0);
            }
            for y in 0..=ry {
                add(0, y);
            }
            return;
        }
        let (fx, fy) = (rx as f32, ry as f32);
        for x in 0..=rx {
            let t = x as f32 / fx;
            add(x, (fy * (1.0 - t * t).max(0.0).sqrt()).round() as i32);
        }
        for y in 0..=ry {
            let t = y as f32 / fy;
            add((fx * (1.0 - t * t).max(0.0).sqrt()).round() as i32, y);
        }
    }

    pub fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: u32) {
        if rx < 0 || ry < 0 {
            return;
        }
        self.ellipse_rows(rx, ry);
        let rows = std::mem::take(&mut self.rows);
        for (dy, &(lo, hi)) in rows.iter().enumerate() {
            let dy = dy as i32;
            for dx in lo..=hi {
                self.plot(cx + dx, cy + dy, c);
                if dx != 0 {
                    self.plot(cx - dx, cy + dy, c);
                }
                if dy != 0 {
                    self.plot(cx + dx, cy - dy, c);
                    if dx != 0 {
                        self.plot(cx - dx, cy - dy, c);
                    }
                }
            }
        }
        self.rows = rows;
    }

    pub fn ellipsefill(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: u32) {
        if rx < 0 || ry < 0 {
            return;
        }
        self.ellipse_rows(rx, ry);
        let rows = std::mem::take(&mut self.rows);
        for (dy, &(_, hw)) in rows.iter().enumerate() {
            let dy = dy as i32;
            self.span(cx - hw, cx + hw, cy + dy, c);
            if dy != 0 {
                self.span(cx - hw, cx + hw, cy - dy, c);
            }
        }
        self.rows = rows;
    }

    /// First-quadrant outline points (used by the rounded rectangle outline).
    fn quadrant(&mut self, r: i32) -> Vec<(i32, i32)> {
        self.ellipse_rows(r, r);
        let mut pts = Vec::new();
        for (y, &(lo, hi)) in self.rows.iter().enumerate() {
            for x in lo..=hi {
                pts.push((x, y as i32));
            }
        }
        pts
    }

    pub fn circ(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        self.ellipse(cx, cy, r, r, c);
    }

    pub fn circfill(&mut self, cx: i32, cy: i32, r: i32, c: u32) {
        self.ellipsefill(cx, cy, r, r, c);
    }

    pub fn rrect(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = r.clamp(0, (w.min(h) - 1) / 2);
        let (l, t, rr, b) = (x + r, y + r, x + w - 1 - r, y + h - 1 - r);
        let mut pts = Vec::new();
        for (px, py) in self.quadrant(r) {
            pts.extend_from_slice(&[(l - px, t - py), (rr + px, t - py), (l - px, b + py), (rr + px, b + py)]);
        }
        for xx in l..=rr {
            pts.push((xx, y));
            pts.push((xx, y + h - 1));
        }
        for yy in t..=b {
            pts.push((x, yy));
            pts.push((x + w - 1, yy));
        }
        self.plot_points(&mut pts, c);
    }

    pub fn rrectfill(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32) {
        if w <= 0 || h <= 0 {
            return;
        }
        let r = r.clamp(0, (w.min(h) - 1) / 2);
        self.ellipse_rows(r, r);
        let rows: Vec<i32> = self.rows.iter().map(|r| r.1).collect();
        let (l, rr) = (x + r, x + w - 1 - r);
        for yy in y..y + h {
            let d = if yy < y + r {
                y + r - yy
            } else if yy > y + h - 1 - r {
                yy - (y + h - 1 - r)
            } else {
                0
            };
            let hw = rows[d as usize];
            self.span(l - hw, rr + hw, yy, c);
        }
    }

    pub fn tri(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: u32) {
        self.poly(&[(x0, y0), (x1, y1), (x2, y2)], c);
    }

    pub fn trifill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, x2: i32, y2: i32, c: u32) {
        self.polyfill(&[(x0, y0), (x1, y1), (x2, y2)], c);
    }

    /// Closed polygon outline; every vertex is plotted exactly once.
    pub fn poly(&mut self, pts: &[(i32, i32)], c: u32) {
        match pts.len() {
            0 => {}
            1 => self.plot(pts[0].0, pts[0].1, c),
            n => {
                for i in 0..n {
                    let (a, b) = (pts[i], pts[(i + 1) % n]);
                    self.line_impl(a.0, a.1, b.0, b.1, c, false);
                }
            }
        }
    }

    /// Even-odd scanline fill. Vertices are pixel centres; edges follow a
    /// top-left rule so adjacent polygons tile without overlap.
    pub fn polyfill(&mut self, pts: &[(i32, i32)], c: u32) {
        if pts.len() < 3 {
            return self.poly(pts, c);
        }
        let ymin = pts.iter().map(|p| p.1).min().unwrap().max(self.clip.1 + self.cam.1);
        let ymax = pts.iter().map(|p| p.1).max().unwrap().min(self.clip.3 + self.cam.1 - 1);
        let mut xs: Vec<f32> = Vec::with_capacity(8);
        for y in ymin..=ymax {
            xs.clear();
            let n = pts.len();
            for i in 0..n {
                let (a, b) = (pts[i], pts[(i + 1) % n]);
                if (a.1 <= y) != (b.1 <= y) {
                    let t = (y - a.1) as f32 / (b.1 - a.1) as f32;
                    xs.push(a.0 as f32 + t * (b.0 - a.0) as f32);
                }
            }
            xs.sort_unstable_by(|a, b| a.total_cmp(b));
            for pair in xs.chunks_exact(2) {
                let (x0, x1) = (pair[0].ceil() as i32, pair[1].ceil() as i32 - 1);
                if x0 <= x1 {
                    self.span(x0, x1, y, c);
                }
            }
        }
    }

    /// Two-colour gradient. RGBA mode interpolates; indexed mode uses a 4x4
    /// ordered dither between the two palette entries.
    pub fn gradient(&mut self, x: i32, y: i32, w: i32, h: i32, c0: u32, c1: u32, vertical: bool) {
        if w <= 0 || h <= 0 {
            return;
        }
        let len = if vertical { h } else { w };
        // Clip in screen space.
        let (sx0, sy0) = ((x - self.cam.0).max(self.clip.0), (y - self.cam.1).max(self.clip.1));
        let (sx1, sy1) = ((x + w - self.cam.0).min(self.clip.2), (y + h - self.cam.1).min(self.clip.3));
        if sx0 >= sx1 || sy0 >= sy1 {
            return;
        }
        // Per step along the gradient: its colour (RGBA) or its t (indexed).
        let t = |i: i32| if len > 1 { i as f32 / (len - 1) as f32 } else { 0.0 };
        let (ox, oy) = (x - self.cam.0, y - self.cam.1);
        match self.mode {
            ColorMode::Rgba => {
                let mut cols = std::mem::take(&mut self.scratch_a);
                cols.clear();
                cols.extend((0..len).map(|i| lerp_rgba(c0, c1, t(i))));
                let w = self.w as usize;
                for sy in sy0..sy1 {
                    let row = &mut self.rgba[sy as usize * w + sx0 as usize..sy as usize * w + sx1 as usize];
                    if vertical {
                        fill_rgba(row, self.blend, cols[(sy - oy) as usize]);
                    } else {
                        for (sx, o) in (sx0..sx1).zip(row) {
                            *o = blend(self.blend, *o, cols[(sx - ox) as usize]);
                        }
                    }
                }
                self.scratch_a = cols;
            }
            ColorMode::Indexed => {
                // 4x4 ordered dither: pick c1 where t exceeds the Bayer threshold.
                let (a, b) = (self.draw_pal[(c0 & 0xFF) as usize], self.draw_pal[(c1 & 0xFF) as usize]);
                let mut ts = std::mem::take(&mut self.scratch_a);
                ts.clear();
                ts.extend((0..len).map(|i| t(i).to_bits()));
                let thresholds = BAYER4.map(|r| r.map(|v| (v as f32 + 0.5) / 16.0));
                for sy in sy0..sy1 {
                    let th = &thresholds[(sy & 3) as usize];
                    let row = (sy * self.w) as usize;
                    let out = &mut self.idx[row + sx0 as usize..row + sx1 as usize];
                    if vertical {
                        // t is constant along the row: four phases repeat.
                        let tv = f32::from_bits(ts[(sy - oy) as usize]);
                        let phase = th.map(|t| if tv > t { b } else { a });
                        for (sx, o) in (sx0..sx1).zip(out) {
                            *o = phase[(sx & 3) as usize];
                        }
                    } else {
                        for (sx, o) in (sx0..sx1).zip(out) {
                            let tv = f32::from_bits(ts[(sx - ox) as usize]);
                            *o = if tv > th[(sx & 3) as usize] { b } else { a };
                        }
                    }
                }
                self.scratch_a = ts;
            }
        }
    }

    // ------------------------------------------------------------------- text

    /// Draws text, returns the x position after the last character.
    pub fn text(&mut self, s: &str, x: i32, y: i32, c: u32) -> i32 {
        let m = font::metrics(self.font);
        let scale = self.font_scale;
        let font = self.font;
        let (gw, gh) = if font == font::FONT_MICRO { (3, 5) } else { (8, 8) };
        let (mut cx, mut cy) = (x, y);
        for ch in s.chars() {
            if ch == '\n' {
                cx = x;
                cy += m.line_height * scale;
                continue;
            }
            // Glyphs fully inside the clip skip the per-pixel clip test.
            let (sx, sy) = (cx - self.cam.0, cy - self.cam.1);
            let inside = sx >= self.clip.0
                && sy >= self.clip.1
                && sx + gw * scale <= self.clip.2
                && sy + gh * scale <= self.clip.3;
            let visible = sx + gw * scale > self.clip.0
                && sy + gh * scale > self.clip.1
                && sx < self.clip.2
                && sy < self.clip.3;
            if visible {
                font::for_each_pixel(font, ch, |px, py| {
                    for yy in 0..scale {
                        for xx in 0..scale {
                            let (ax, ay) = (sx + px * scale + xx, sy + py * scale + yy);
                            if inside || self.in_clip(ax, ay) {
                                self.put(ax, ay, c);
                            }
                        }
                    }
                });
            }
            cx += m.advance * scale;
        }
        cx
    }

    pub fn text_width(&self, s: &str) -> i32 {
        font::measure(self.font, s).0 * self.font_scale
    }

    // ----------------------------------------------------------------- images

    /// Palette index closest to an RGBA colour, via a direct-mapped cache.
    fn nearest_index(&mut self, rgba: u32) -> u8 {
        let key = rgba | 0xFF;
        if self.nearest.is_empty() {
            self.nearest = vec![(0, 0); NEAREST_SLOTS];
        }
        let slot = (key.wrapping_mul(0x9E37_79B1) >> 20) as usize % NEAREST_SLOTS;
        if self.nearest[slot].0 == key {
            return self.nearest[slot].1;
        }
        let (r, g, b) = ((rgba >> 24) as i32, ((rgba >> 16) & 0xFF) as i32, ((rgba >> 8) & 0xFF) as i32);
        let mut best = (i32::MAX, 0u8);
        for (i, &p) in self.palette.iter().enumerate() {
            let (pr, pg, pb) = ((p >> 16) as i32, ((p >> 8) & 0xFF) as i32, (p & 0xFF) as i32);
            let d = 2 * (r - pr).pow(2) + 4 * (g - pg).pow(2) + 3 * (b - pb).pow(2);
            if d < best.0 {
                best = (d, i as u8);
            }
        }
        self.nearest[slot] = (key, best.1);
        best.1
    }

    /// Blit the source rect (sx,sy,sw,sh) to the destination rect (dx,dy,dw,dh),
    /// nearest-neighbour scaled, with optional flips and 90° clockwise rotation
    /// (rotation is applied first, then flips, in destination orientation).
    #[allow(clippy::too_many_arguments)]
    pub fn blit(&mut self, src: &Src, sx: u32, sy: u32, sw: u32, sh: u32, dx: i32, dy: i32, dw: i32, dh: i32, flags: u32) {
        if sw == 0 || sh == 0 || dw <= 0 || dh <= 0 {
            return;
        }
        let rot = flags & ROT_90 != 0;
        let (ow, oh) = if rot { (sh, sw) } else { (sw, sh) };
        let (x0, y0) = (dx - self.cam.0, dy - self.cam.1);
        let lx0 = (self.clip.0 - x0).max(0);
        let ly0 = (self.clip.1 - y0).max(0);
        let lx1 = (self.clip.2 - x0).min(dw);
        let ly1 = (self.clip.3 - y0).min(dh);
        if lx0 >= lx1 || ly0 >= ly1 {
            return;
        }
        // Each destination pixel reads source pixel `rows[ly] + cols[lx]`
        // (an index in pixels): scaling, flips and rotation are folded into
        // these two tables, so the inner loop is a lookup and an add.
        let stride = src.stride;
        let mut cols = std::mem::take(&mut self.scratch_a);
        let mut rows = std::mem::take(&mut self.scratch_b);
        cols.clear();
        rows.clear();
        // Unscaled blits (sprites, tiles) need no division.
        let scale = |l: i32, o: u32, d: i32| if o == d as u32 { l as u32 } else { (l as u64 * o as u64 / d as u64) as u32 };
        for lx in lx0..lx1 {
            let mut ox = scale(lx, ow, dw);
            if flags & FLIP_X != 0 {
                ox = ow - 1 - ox;
            }
            cols.push(if rot { (sy + sh - 1 - ox) * stride + sx } else { ox });
        }
        for ly in ly0..ly1 {
            let mut oy = scale(ly, oh, dh);
            if flags & FLIP_Y != 0 {
                oy = oh - 1 - oy;
            }
            rows.push(if rot { oy } else { (sy + oy) * stride + sx });
        }
        let d = src.data;
        match src.bpp {
            8 => self.blit_indexed(&rows, &cols, x0 + lx0, y0 + ly0, |i| d[i] as u32),
            4 => self.blit_indexed(&rows, &cols, x0 + lx0, y0 + ly0, |i| ((d[i >> 1] >> if i & 1 == 0 { 4 } else { 0 }) & 0xF) as u32),
            2 => self.blit_indexed(&rows, &cols, x0 + lx0, y0 + ly0, |i| ((d[i >> 2] >> (6 - 2 * (i & 3))) & 3) as u32),
            1 => self.blit_indexed(&rows, &cols, x0 + lx0, y0 + ly0, |i| ((d[i >> 3] >> (7 - (i & 7))) & 1) as u32),
            _ => self.blit_rgba(&rows, &cols, x0 + lx0, y0 + ly0, |i| {
                u32::from_be_bytes([d[i * 4], d[i * 4 + 1], d[i * 4 + 2], d[i * 4 + 3]])
            }),
        }
        self.scratch_a = cols;
        self.scratch_b = rows;
    }

    /// Inner blit loop for palette-index sources; `fetch` reads pixel `i`.
    #[inline(always)]
    fn blit_indexed(&mut self, rows: &[u32], cols: &[u32], x: i32, y: i32, fetch: impl Fn(usize) -> u32) {
        let w = self.w as usize;
        match self.mode {
            ColorMode::Indexed => {
                for (r, &base) in rows.iter().enumerate() {
                    let out = &mut self.idx[(y as usize + r) * w + x as usize..][..cols.len()];
                    for (o, &c) in out.iter_mut().zip(cols) {
                        let v = fetch((base + c) as usize);
                        if !self.transparent[v as usize] {
                            *o = self.draw_pal[v as usize];
                        }
                    }
                }
            }
            ColorMode::Rgba => {
                let mode = self.blend;
                // Palette colours are opaque: alpha blending them is a plain store.
                let store = matches!(mode, Blend::Alpha | Blend::Replace);
                for (r, &base) in rows.iter().enumerate() {
                    let out = &mut self.rgba[(y as usize + r) * w + x as usize..][..cols.len()];
                    for (o, &c) in out.iter_mut().zip(cols) {
                        let v = fetch((base + c) as usize);
                        if !self.transparent[v as usize] {
                            let p = (self.palette[self.draw_pal[v as usize] as usize] << 8) | 0xFF;
                            *o = if store { p } else { blend(mode, *o, p) };
                        }
                    }
                }
            }
        }
    }

    /// Inner blit loop for RGBA sources.
    #[inline(always)]
    fn blit_rgba(&mut self, rows: &[u32], cols: &[u32], x: i32, y: i32, fetch: impl Fn(usize) -> u32) {
        let w = self.w as usize;
        match self.mode {
            ColorMode::Rgba => {
                let mut line = std::mem::take(&mut self.line);
                for (r, &base) in rows.iter().enumerate() {
                    let out = &mut self.rgba[(y as usize + r) * w + x as usize..][..cols.len()];
                    line.clear();
                    line.extend(cols.iter().map(|&c| fetch((base + c) as usize)));
                    composite(out, &line, self.blend);
                }
                self.line = line;
            }
            ColorMode::Indexed => {
                for (r, &base) in rows.iter().enumerate() {
                    let py = y + r as i32;
                    for (k, &c) in cols.iter().enumerate() {
                        let v = fetch((base + c) as usize);
                        let px = x + k as i32;
                        // Ordered-dither the alpha channel so soft edges survive quantisation.
                        let threshold = BAYER4[(py & 3) as usize][(px & 3) as usize] as u32 * 16 + 8;
                        if v & 0xFF > threshold {
                            let n = self.nearest_index(v);
                            self.idx[py as usize * w + px as usize] = n;
                        }
                    }
                }
            }
        }
    }

    /// Draw sprite `n` of the current sheet, `cw`x`ch` cells, scaled by `scale`.
    pub fn sprite(&mut self, mem: &[u8], n: i32, x: i32, y: i32, cw: i32, ch: i32, scale: i32, flags: u32) -> Result<(), String> {
        let s = self.sheet.ok_or("spr: no sprite sheet set (call `sheet` first)")?;
        let cols = (s.w / s.cw).max(1) as i32;
        let (cw, ch, scale) = (cw.max(1) as u32, ch.max(1) as u32, scale.max(1));
        let (sx, sy) = ((n.max(0) % cols) as u32 * s.cw, (n.max(0) / cols) as u32 * s.ch);
        let (sw, sh) = (s.cw * cw, s.ch * ch);
        if sx + sw > s.w || sy + sh > s.h {
            return Err(format!("spr: sprite {n} ({cw}x{ch} cells) is outside the sheet"));
        }
        let src = Src::new(mem, s.ptr, s.bpp, s.w, s.h)?;
        let rot = flags & ROT_90 != 0;
        let (dw, dh) = if rot { (sh, sw) } else { (sw, sh) };
        self.blit(&src, sx, sy, sw, sh, x, y, dw as i32 * scale, dh as i32 * scale, flags);
        Ok(())
    }

    /// Draw the `mw`x`mh` region at (`mx`,`my`) of a tile map `map_w` tiles
    /// wide, one sheet cell per tile, with its top-left at (`dx`,`dy`).
    /// Tiles equal to `empty` are skipped.
    pub fn map(&mut self, mem: &[u8], tiles: &[u8], map_w: i32, mx: i32, my: i32, mw: i32, mh: i32, dx: i32, dy: i32, empty: i32) -> Result<(), String> {
        let s = self.sheet.ok_or("map: no sprite sheet set")?;
        let src = Src::new(mem, s.ptr, s.bpp, s.w, s.h)?;
        let cols = (s.w / s.cw).max(1);
        let (tw, th) = (s.cw as i32, s.ch as i32);
        // Only tiles that overlap the clip rectangle.
        let (vx0, vy0) = (self.clip.0 + self.cam.0 - dx, self.clip.1 + self.cam.1 - dy);
        let (vx1, vy1) = (self.clip.2 + self.cam.0 - dx, self.clip.3 + self.cam.1 - dy);
        let tx0 = vx0.div_euclid(tw).max(0);
        let ty0 = vy0.div_euclid(th).max(0);
        let tx1 = (vx1 + tw - 1).div_euclid(tw).min(mw);
        let ty1 = (vy1 + th - 1).div_euclid(th).min(mh);
        for ty in ty0..ty1 {
            let row = ((my + ty) * map_w + mx) as usize;
            for tx in tx0..tx1 {
                let t = tiles[row + tx as usize] as i32;
                if t == empty {
                    continue;
                }
                let (sx, sy) = ((t as u32 % cols) * s.cw, (t as u32 / cols) * s.ch);
                if sx + s.cw > s.w || sy + s.ch > s.h {
                    return Err(format!("map: tile {t} is outside the sheet"));
                }
                self.blit(&src, sx, sy, s.cw, s.ch, dx + tx * tw, dy + ty * th, tw, th, 0);
            }
        }
        Ok(())
    }

    // ------------------------------------------------------------ framebuffer

    pub fn fb_bytes(&self) -> usize {
        match self.mode {
            ColorMode::Indexed => self.idx.len(),
            ColorMode::Rgba => self.rgba.len() * 4,
        }
    }

    /// Replace the screen with raw bytes (indices, or R,G,B,A quads).
    pub fn fb_write(&mut self, bytes: &[u8]) {
        (self.on_card, self.shown_by_card) = (false, false);
        match self.mode {
            ColorMode::Indexed => self.idx.copy_from_slice(bytes),
            ColorMode::Rgba => {
                for (d, s) in self.rgba.iter_mut().zip(bytes.chunks_exact(4)) {
                    *d = u32::from_be_bytes([s[0], s[1], s[2], s[3]]);
                }
            }
        }
    }

    pub fn fb_read(&self, out: &mut [u8]) {
        match self.mode {
            ColorMode::Indexed => out.copy_from_slice(&self.idx),
            ColorMode::Rgba => {
                for (d, s) in out.chunks_exact_mut(4).zip(self.rgba.iter()) {
                    d.copy_from_slice(&s.to_be_bytes());
                }
            }
        }
    }

    // ---------------------------------------------------------------- output

    /// Stands for what the frame looks like, the same on every machine. That
    /// can't be the pixels if a card had a hand in them: then it is what it
    /// was told to draw.
    pub fn look(&self) -> u64 {
        if self.shown_by_card {
            return self.d3.tally ^ self.w as u64;
        }
        let mut rgb = Vec::new();
        self.to_rgb(&mut rgb);
        rgb.iter().fold(self.w as u64, |h, &p| (h ^ p as u64).wrapping_mul(0x100000001b3).rotate_left(23))
    }

    /// Screen as 0x00RRGGBB (for the window).
    pub fn to_rgb(&self, out: &mut Vec<u32>) {
        out.clear();
        match self.mode {
            ColorMode::Indexed => out.extend(self.idx.iter().map(|&i| self.palette[i as usize])),
            ColorMode::Rgba => out.extend(self.rgba.iter().map(|&c| c >> 8)),
        }
    }
}

pub fn default_palette() -> [u32; 256] {
    // 0-15: Amigo's base palette.
    const BASE: [u32; 16] = [
        0x000000, 0x1a1c2c, 0x3b2d5c, 0x7a2e4a, 0xc6424f, 0xf08a4b, 0xffd166, 0xfff6e0,
        0x9be564, 0x3fa34d, 0x206a5d, 0x2e8bc0, 0x6ecbf5, 0x8a8fa8, 0x4a4e69, 0xf28fb5,
    ];
    let mut p = [0u32; 256];
    p[..16].copy_from_slice(&BASE);
    // 16-231: 6x6x6 colour cube.
    let level = [0u32, 0x33, 0x66, 0x99, 0xCC, 0xFF];
    for i in 0..216 {
        let (r, g, b) = (level[i / 36], level[(i / 6) % 6], level[i % 6]);
        p[16 + i] = (r << 16) | (g << 8) | b;
    }
    // 232-255: grey ramp.
    for i in 0..24 {
        let v = 8 + i as u32 * 10;
        p[232 + i] = (v << 16) | (v << 8) | v;
    }
    p
}

#[inline]
fn ch(c: u32, shift: u32) -> u32 {
    (c >> shift) & 0xFF
}

#[inline]
fn pack(r: u32, g: u32, b: u32, a: u32) -> u32 {
    (r.min(255) << 24) | (g.min(255) << 16) | (b.min(255) << 8) | a.min(255)
}

/// `(x + 127) / 255` (i.e. x / 255 rounded) without a division, for x <= 255 * 255.
#[inline(always)]
fn div255_round(x: u32) -> u32 {
    let x = x + 128;
    (x + (x >> 8)) >> 8
}

/// `x / 255` rounded down, without a division, for x <= 255 * 255.
#[inline(always)]
fn div255_floor(x: u32) -> u32 {
    (x + 1 + (x >> 8)) >> 8
}

/// Composites a row of colours over a row of the screen, as `blend` would one
/// by one.
fn composite(out: &mut [u32], src: &[u32], mode: Blend) {
    if mode == Blend::Replace {
        return out.copy_from_slice(src);
    }
    // Eight at a time: mostly they are all opaque or all clear.
    for (o, s) in out.chunks_mut(8).zip(src.chunks(8)) {
        let (all, any) = s.iter().fold((0xFF, 0), |(a, b), c| (a & c, b | (c & 0xFF)));
        if any == 0 {
            continue;
        }
        match mode {
            Blend::Alpha if all == 0xFF => o.copy_from_slice(s),
            Blend::Multiply if all == 0xFF => {
                for (o, &s) in o.iter_mut().zip(s) {
                    let mul = |k| div255_floor(ch(*o, k) * ch(s, k)) << k;
                    *o = mul(24) | mul(16) | mul(8) | (*o & 0xFF);
                }
            }
            _ => blend_row(o, s, mode),
        }
    }
}

/// `blend` for a few pixels, without a branch for each, so that the compiler
/// can do several at once: the sums come out the same for clear and opaque ones.
#[inline(always)]
fn blend_row(out: &mut [u32], src: &[u32], mode: Blend) {
    let each = out.iter_mut().zip(src);
    match mode {
        Blend::Replace => each.for_each(|(o, &s)| *o = s),
        Blend::Alpha => each.for_each(|(o, &s)| {
            let (d, sa) = (*o, s & 0xFF);
            let mix = |k| div255_round(ch(s, k) * sa + ch(d, k) * (255 - sa));
            *o = mix(24) << 24 | mix(16) << 16 | mix(8) << 8 | (sa + div255_round(ch(d, 0) * (255 - sa)));
        }),
        Blend::Add => each.for_each(|(o, &s)| *o = blend(Blend::Add, *o, s)),
        Blend::Multiply => each.for_each(|(o, &s)| *o = blend(Blend::Multiply, *o, s)),
    }
}

/// Composite `c` over every pixel of `out`.
fn fill_rgba(out: &mut [u32], mode: Blend, c: u32) {
    let sa = c & 0xFF;
    match mode {
        Blend::Replace => out.fill(c),
        Blend::Alpha if sa == 255 => out.fill(c),
        Blend::Alpha if sa == 0 => {}
        Blend::Alpha => {
            // Premultiply the source once.
            let ia = 255 - sa;
            let (r, g, b) = (ch(c, 24) * sa, ch(c, 16) * sa, ch(c, 8) * sa);
            for d in out {
                let dv = *d;
                let mix = |s: u32, sv: u32| div255_round(sv + ch(dv, s) * ia);
                *d = pack(mix(24, r), mix(16, g), mix(8, b), sa + div255_round(ch(dv, 0) * ia));
            }
        }
        _ => {
            for d in out {
                *d = blend(mode, *d, c);
            }
        }
    }
}

#[inline]
pub fn blend(mode: Blend, dst: u32, src: u32) -> u32 {
    let sa = src & 0xFF;
    match mode {
        Blend::Replace => src,
        Blend::Alpha => {
            if sa == 255 {
                return src;
            }
            if sa == 0 {
                return dst;
            }
            let ia = 255 - sa;
            let mix = |s| div255_round(ch(src, s) * sa + ch(dst, s) * ia);
            let da = dst & 0xFF;
            pack(mix(24), mix(16), mix(8), sa + div255_round(da * ia))
        }
        Blend::Add => {
            let add = |s| ch(dst, s) + div255_round(ch(src, s) * sa);
            pack(add(24), add(16), add(8), dst & 0xFF)
        }
        Blend::Multiply => {
            let mul = |s| {
                let m = div255_floor(ch(dst, s) * ch(src, s));
                div255_round(m * sa + ch(dst, s) * (255 - sa))
            };
            pack(mul(24), mul(16), mul(8), dst & 0xFF)
        }
    }
}

fn lerp_rgba(a: u32, b: u32, t: f32) -> u32 {
    let l = |s| {
        let (x, y) = (ch(a, s) as f32, ch(b, s) as f32);
        (x + (y - x) * t).round() as u32
    };
    pack(l(24), l(16), l(8), l(0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn division_free_255_is_exact() {
        for x in 0..=255 * 255u32 {
            assert_eq!(div255_round(x), (x + 127) / 255, "round {x}");
        }
        for x in 0..=255 * 255u32 {
            assert_eq!(div255_floor(x), x / 255, "floor {x}");
        }
    }

    /// The old outline: every quadrant point, mirrored, sorted, deduplicated.
    #[test]
    fn ellipse_rows_match_point_outline() {
        for rx in 0..40 {
            for ry in 0..40 {
                let mut g = Gfx::new(100, 100, ColorMode::Indexed);
                g.ellipse(50, 50, rx, ry, 7);
                let mut want = Gfx::new(100, 100, ColorMode::Indexed);
                let (fx, fy) = (rx as f32, ry as f32);
                let mut q = Vec::new();
                if rx == 0 || ry == 0 {
                    q.extend((0..=rx).map(|x| (x, 0)));
                    q.extend((0..=ry).map(|y| (0, y)));
                } else {
                    for x in 0..=rx {
                        let t = x as f32 / fx;
                        q.push((x, (fy * (1.0 - t * t).max(0.0).sqrt()).round() as i32));
                    }
                    for y in 0..=ry {
                        let t = y as f32 / fy;
                        q.push(((fx * (1.0 - t * t).max(0.0).sqrt()).round() as i32, y));
                    }
                }
                for (x, y) in q {
                    for (sx, sy) in [(1, 1), (-1, 1), (1, -1), (-1, -1)] {
                        want.pset(50 + sx * x, 50 + sy * y, 7);
                    }
                }
                assert_eq!(g.idx, want.idx, "ellipse {rx}x{ry}");
            }
        }
    }

    /// Axis-aligned lines and gradients against the original per-pixel code.
    #[test]
    fn fast_paths_match_reference() {
        let mut seed = 0x1234_5678u32;
        let mut rnd = |n: i32| {
            seed ^= seed << 13;
            seed ^= seed >> 17;
            seed ^= seed << 5;
            (seed % n as u32) as i32
        };
        for mode in [ColorMode::Indexed, ColorMode::Rgba] {
            for config in 0..4 {
                let mut fast = Gfx::new(64, 48, mode);
                let setup = |g: &mut Gfx| match config {
                    1 => {
                        g.camera(3, -2);
                        g.clip(5, 4, 50, 36);
                    }
                    2 => g.set_pattern(0x5A3C, Some(0x11223380)),
                    3 => g.set_blend(2),
                    _ => {}
                };
                setup(&mut fast);
                let mut slow = Gfx::new(64, 48, mode);
                setup(&mut slow);
                for _ in 0..300 {
                    let (x0, y0, len) = (rnd(80) - 8, rnd(70) - 8, rnd(40) - 20);
                    let c = (rnd(0xFFFFFF) as u32) << 8 | rnd(256) as u32;
                    let horizontal = rnd(2) == 0;
                    let (x1, y1) = if horizontal { (x0 + len, y0) } else { (x0, y0 + len) };
                    fast.line(x0, y0, x1, y1, c);
                    // Bresenham on an axis visits every pixel between the ends.
                    for k in 0..=len.abs() {
                        let (px, py) = if horizontal { (x0 + k * len.signum(), y0) } else { (x0, y0 + k * len.signum()) };
                        slow.pset(px, py, c);
                    }
                    // Polygon edges leave out their last pixel.
                    fast.tri(x0, y0, x1, y1, x0, y0, c ^ 0x5500);
                    let n = len.abs();
                    for k in 0..n {
                        let (px, py) = if horizontal { (x0 + k * len.signum(), y0) } else { (x0, y0 + k * len.signum()) };
                        slow.pset(px, py, c ^ 0x5500);
                    }
                    for k in (1..=n).rev() {
                        let (px, py) = if horizontal { (x0 + k * len.signum(), y0) } else { (x0, y0 + k * len.signum()) };
                        slow.pset(px, py, c ^ 0x5500);
                    }
                    if n == 0 {
                        slow.pset(x0, y0, c ^ 0x5500);
                    }

                    let (gx, gy, gw, gh) = (rnd(80) - 10, rnd(60) - 10, rnd(40) + 1, rnd(30) + 1);
                    let (c0, c1) = ((rnd(0xFFFFFF) as u32) << 8 | 0xFF, (rnd(0xFFFFFF) as u32) << 8 | rnd(256) as u32);
                    let vertical = rnd(2) == 0;
                    fast.gradient(gx, gy, gw, gh, c0, c1, vertical);
                    let len = if vertical { gh } else { gw };
                    for yy in gy..gy + gh {
                        for xx in gx..gx + gw {
                            let i = if vertical { yy - gy } else { xx - gx };
                            let t = if len > 1 { i as f32 / (len - 1) as f32 } else { 0.0 };
                            let (sx, sy) = (xx - slow.cam.0, yy - slow.cam.1);
                            let col = match mode {
                                ColorMode::Rgba => lerp_rgba(c0, c1, t),
                                ColorMode::Indexed => {
                                    let threshold = (BAYER4[(sy & 3) as usize][(sx & 3) as usize] as f32 + 0.5) / 16.0;
                                    if t > threshold { c1 } else { c0 }
                                }
                            };
                            if slow.in_clip(sx, sy) {
                                slow.put(sx, sy, col);
                            }
                        }
                    }
                }
                assert!(fast.idx == slow.idx && fast.rgba == slow.rgba, "{mode:?} config {config}");
            }
        }
    }

    #[test]
    fn blend_alpha_half() {
        let out = blend(Blend::Alpha, 0x000000FF, 0xFF000080);
        assert_eq!(out >> 24, 128);
        assert_eq!(out & 0xFF, 255);
    }

    #[test]
    fn rect_outline_plots_each_pixel_once() {
        let mut g = Gfx::new(32, 32, ColorMode::Rgba);
        g.cls(0x000000FF);
        g.rect(2, 2, 10, 6, 0xFFFFFF40);
        let first = g.pget(2, 2);
        for (x, y) in [(11, 2), (2, 7), (11, 7), (5, 2), (2, 4)] {
            assert_eq!(g.pget(x, y), first, "pixel {x},{y}");
        }
    }

    #[test]
    fn trifill_tiles_without_overlap() {
        let mut g = Gfx::new(32, 32, ColorMode::Rgba);
        g.cls(0x000000FF);
        g.trifill(0, 0, 20, 0, 0, 20, 0xFFFFFF80);
        g.trifill(20, 0, 20, 20, 0, 20, 0xFFFFFF80);
        let v = g.pget(5, 5);
        for y in 0..20 {
            for x in 0..20 {
                assert_eq!(g.pget(x, y), v, "pixel {x},{y}");
            }
        }
    }

    #[test]
    fn circle_matches_fill_extent() {
        let mut g = Gfx::new(64, 64, ColorMode::Indexed);
        g.circfill(32, 32, 10, 3);
        g.circ(32, 32, 10, 7);
        assert_eq!(g.pget(42, 32), 7);
        assert_eq!(g.pget(43, 32), 0);
        assert_eq!(g.pget(32, 32), 3);
    }

    #[test]
    fn blit_flip_and_rotate() {
        // 2x1 image: [1, 2]
        let mem = [1u8, 2];
        let src = Src::new(&mem, 0, 8, 2, 1).unwrap();
        let mut g = Gfx::new(16, 16, ColorMode::Indexed);
        g.blit(&src, 0, 0, 2, 1, 0, 0, 2, 1, FLIP_X);
        assert_eq!((g.pget(0, 0), g.pget(1, 0)), (2, 1));
        g.blit(&src, 0, 0, 2, 1, 4, 4, 1, 2, ROT_90);
        assert_eq!((g.pget(4, 4), g.pget(4, 5)), (1, 2));
    }

    #[test]
    fn src_bounds_checked() {
        let mem = [0u8; 10];
        assert!(Src::new(&mem, 4, 8, 4, 2).is_err());
        assert!(Src::new(&mem, 2, 8, 4, 2).is_ok());
        assert!(Src::new(&mem, 0, 4, 4, 5).is_ok());
    }
}
