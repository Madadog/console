//! The Lumen video chip: an indexed (8-bit palette) or RGBA (32-bit) framebuffer
//! at a resolution chosen by the cart, plus the drawing pipeline.
//!
//! Colour values passed to drawing functions are interpreted per mode:
//! * Indexed: the low 8 bits are a palette index (remapped through `pal`).
//! * RGBA: `0xRRGGBBAA`, composited with the current blend mode.

use crate::font;
use std::collections::HashMap;

pub const MIN_DIM: i32 = 16;
pub const MAX_W: i32 = 1280;
pub const MAX_H: i32 = 720;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorMode {
    Indexed = 0,
    Rgba = 1,
}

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

    #[inline]
    fn fetch(&self, x: u32, y: u32) -> u32 {
        let i = (y * self.stride + x) as usize;
        let d = self.data;
        match self.bpp {
            1 => ((d[i >> 3] >> (7 - (i & 7))) & 1) as u32,
            2 => ((d[i >> 2] >> (6 - 2 * (i & 3))) & 3) as u32,
            4 => ((d[i >> 1] >> if i & 1 == 0 { 4 } else { 0 }) & 0xF) as u32,
            8 => d[i] as u32,
            _ => u32::from_be_bytes([d[i * 4], d[i * 4 + 1], d[i * 4 + 2], d[i * 4 + 3]]),
        }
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
    nearest: HashMap<u32, u8>,
}

impl Gfx {
    pub fn new(w: i32, h: i32, mode: ColorMode) -> Gfx {
        let mut g = Gfx {
            w: 0,
            h: 0,
            mode,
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
            nearest: HashMap::new(),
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
        e.u8(self.mode as u8);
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
        let mode = if d.u8()? == 1 { ColorMode::Rgba } else { ColorMode::Indexed };
        self.set_mode(w, h, mode)?;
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

    /// World-space plot without the fill pattern (text, images).
    #[inline]
    fn plot_np(&mut self, x: i32, y: i32, c: u32) {
        let (x, y) = (x - self.cam.0, y - self.cam.1);
        if self.in_clip(x, y) {
            self.put(x, y, c);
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
        if self.pattern == 0 && self.mode == ColorMode::Indexed {
            let v = self.draw_pal[(c & 0xFF) as usize];
            let row = (y * self.w) as usize;
            self.idx[row + a as usize..=row + b as usize].fill(v);
            return;
        }
        for x in a..=b {
            if let Some(c) = self.pattern_color(x, y, c) {
                self.put(x, y, c);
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

    /// First-quadrant outline points of an ellipse (both axis scans, so no gaps).
    fn quadrant(rx: i32, ry: i32) -> Vec<(i32, i32)> {
        let mut pts = Vec::new();
        if rx == 0 || ry == 0 {
            for x in 0..=rx {
                pts.push((x, 0));
            }
            for y in 0..=ry {
                pts.push((0, y));
            }
            return pts;
        }
        let (fx, fy) = (rx as f32, ry as f32);
        for x in 0..=rx {
            let t = x as f32 / fx;
            pts.push((x, (fy * (1.0 - t * t).max(0.0).sqrt()).round() as i32));
        }
        for y in 0..=ry {
            let t = y as f32 / fy;
            pts.push(((fx * (1.0 - t * t).max(0.0).sqrt()).round() as i32, y));
        }
        pts
    }

    /// Per-row half widths (index = |dy|) derived from the quadrant outline.
    fn row_extents(rx: i32, ry: i32) -> Vec<i32> {
        let mut rows = vec![-1; ry as usize + 1];
        for (x, y) in Self::quadrant(rx, ry) {
            let r = &mut rows[y as usize];
            *r = (*r).max(x);
        }
        rows
    }

    pub fn ellipse(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: u32) {
        if rx < 0 || ry < 0 {
            return;
        }
        let mut pts = Vec::new();
        for (x, y) in Self::quadrant(rx, ry) {
            pts.extend_from_slice(&[(cx + x, cy + y), (cx - x, cy + y), (cx + x, cy - y), (cx - x, cy - y)]);
        }
        self.plot_points(&mut pts, c);
    }

    pub fn ellipsefill(&mut self, cx: i32, cy: i32, rx: i32, ry: i32, c: u32) {
        if rx < 0 || ry < 0 {
            return;
        }
        let rows = Self::row_extents(rx, ry);
        for (dy, &hw) in rows.iter().enumerate() {
            let dy = dy as i32;
            self.span(cx - hw, cx + hw, cy + dy, c);
            if dy != 0 {
                self.span(cx - hw, cx + hw, cy - dy, c);
            }
        }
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
        for (px, py) in Self::quadrant(r, r) {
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
        let rows = Self::row_extents(r, r);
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
        for yy in y..y + h {
            for xx in x..x + w {
                let i = if vertical { yy - y } else { xx - x };
                let t = if len > 1 { i as f32 / (len - 1) as f32 } else { 0.0 };
                let col = match self.mode {
                    ColorMode::Rgba => lerp_rgba(c0, c1, t),
                    ColorMode::Indexed => {
                        let (sx, sy) = (xx - self.cam.0, yy - self.cam.1);
                        let threshold = (BAYER4[(sy & 3) as usize][(sx & 3) as usize] as f32 + 0.5) / 16.0;
                        if t > threshold { c1 } else { c0 }
                    }
                };
                self.plot_np(xx, yy, col);
            }
        }
    }

    // ------------------------------------------------------------------- text

    /// Draws text, returns the x position after the last character.
    pub fn text(&mut self, s: &str, x: i32, y: i32, c: u32) -> i32 {
        let m = font::metrics(self.font);
        let scale = self.font_scale;
        let (mut cx, mut cy) = (x, y);
        for ch in s.chars() {
            if ch == '\n' {
                cx = x;
                cy += m.line_height * scale;
                continue;
            }
            let font = self.font;
            let mut pts: Vec<(i32, i32)> = Vec::new();
            font::for_each_pixel(font, ch, |px, py| pts.push((px, py)));
            for (px, py) in pts {
                for sy in 0..scale {
                    for sx in 0..scale {
                        self.plot_np(cx + px * scale + sx, cy + py * scale + sy, c);
                    }
                }
            }
            cx += m.advance * scale;
        }
        cx
    }

    pub fn text_width(&self, s: &str) -> i32 {
        font::measure(self.font, s).0 * self.font_scale
    }

    // ----------------------------------------------------------------- images

    /// Draw a source value (palette index or RGBA, depending on `bpp`).
    #[inline]
    fn put_src(&mut self, x: i32, y: i32, v: u32, rgba_src: bool) {
        if rgba_src {
            match self.mode {
                ColorMode::Rgba => {
                    let i = (y * self.w + x) as usize;
                    self.rgba[i] = blend(self.blend, self.rgba[i], v);
                }
                ColorMode::Indexed => {
                    // Ordered-dither the alpha channel so soft edges survive quantisation.
                    let threshold = BAYER4[(y & 3) as usize][(x & 3) as usize] as u32 * 16 + 8;
                    if v & 0xFF > threshold {
                        let n = self.nearest_index(v);
                        self.idx[(y * self.w + x) as usize] = n;
                    }
                }
            }
        } else {
            if self.transparent[v as usize] {
                return;
            }
            let c = self.draw_pal[v as usize];
            let i = (y * self.w + x) as usize;
            match self.mode {
                ColorMode::Indexed => self.idx[i] = c,
                ColorMode::Rgba => {
                    self.rgba[i] = blend(self.blend, self.rgba[i], (self.palette[c as usize] << 8) | 0xFF)
                }
            }
        }
    }

    fn nearest_index(&mut self, rgba: u32) -> u8 {
        let key = rgba | 0xFF;
        if let Some(&n) = self.nearest.get(&key) {
            return n;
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
        if self.nearest.len() > 65536 {
            self.nearest.clear();
        }
        self.nearest.insert(key, best.1);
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
        let rgba_src = src.bpp == 32;
        let (x0, y0) = (dx - self.cam.0, dy - self.cam.1);
        let lx0 = (self.clip.0 - x0).max(0);
        let ly0 = (self.clip.1 - y0).max(0);
        let lx1 = (self.clip.2 - x0).min(dw);
        let ly1 = (self.clip.3 - y0).min(dh);
        for ly in ly0..ly1 {
            let mut oy = (ly as u64 * oh as u64 / dh as u64) as u32;
            if flags & FLIP_Y != 0 {
                oy = oh - 1 - oy;
            }
            for lx in lx0..lx1 {
                let mut ox = (lx as u64 * ow as u64 / dw as u64) as u32;
                if flags & FLIP_X != 0 {
                    ox = ow - 1 - ox;
                }
                let (px, py) = if rot { (oy, sh - 1 - ox) } else { (ox, oy) };
                let v = src.fetch(sx + px, sy + py);
                self.put_src(x0 + lx, y0 + ly, v, rgba_src);
            }
        }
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
    // 0-15: Lumen's base palette.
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
            let mix = |s| (ch(src, s) * sa + ch(dst, s) * ia + 127) / 255;
            let da = dst & 0xFF;
            pack(mix(24), mix(16), mix(8), sa + (da * ia + 127) / 255)
        }
        Blend::Add => {
            let add = |s| ch(dst, s) + (ch(src, s) * sa + 127) / 255;
            pack(add(24), add(16), add(8), dst & 0xFF)
        }
        Blend::Multiply => {
            let mul = |s| {
                let m = ch(dst, s) * ch(src, s) / 255;
                (m * sa + ch(dst, s) * (255 - sa) + 127) / 255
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
