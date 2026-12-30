//! Textured, transformable shapes: images through an affine matrix, polygons
//! cut out of a texture, and textured triangle meshes.
//!
//! All three end in `Gfx::tex_fill`: an even-odd scanline fill in screen space
//! whose pixels look up the texture through an affine map. A pixel is covered
//! when its centre is inside, with half-open edges, so shapes that share an
//! edge tile without gaps or overlap, and an untransformed image lands on
//! exactly the pixels `blit` would give it.

use super::*;

/// Sample with bilinear filtering instead of nearest-neighbour.
pub const TEX_LINEAR: u32 = 8;
/// Tile the texture outside its rectangle instead of clamping to its edge.
pub const TEX_REPEAT: u32 = 16;

pub type Pt = (f32, f32);

/// An affine map `x' = a*x + c*y + tx`, `y' = b*x + d*y + ty`,
/// stored as `[a, b, c, d, tx, ty]`.
#[derive(Clone, Copy, Debug)]
pub struct Affine(pub [f32; 6]);

impl Affine {
    pub fn apply(&self, (x, y): Pt) -> Pt {
        let [a, b, c, d, tx, ty] = self.0;
        (a * x + c * y + tx, b * x + d * y + ty)
    }

    /// `None` if the map flattens everything onto a line, or isn't finite.
    pub fn inverse(&self) -> Option<Affine> {
        let [a, b, c, d, tx, ty] = self.0.map(|v| v as f64);
        let k = 1.0 / (a * d - b * c);
        let m = [d * k, -b * k, -c * k, a * k, (c * ty - d * tx) * k, (b * tx - a * ty) * k].map(|v| v as f32);
        m.iter().all(|v| v.is_finite()).then_some(Affine(m))
    }

    /// The map that takes each `from` corner to the matching `to` corner.
    fn between(from: [Pt; 3], to: [Pt; 3]) -> Option<Affine> {
        let basis = |p: [Pt; 3]| Affine([p[1].0 - p[0].0, p[1].1 - p[0].1, p[2].0 - p[0].0, p[2].1 - p[0].1, p[0].0, p[0].1]);
        let (inv, t) = (basis(from).inverse()?, basis(to));
        let origin = t.apply((inv.0[4], inv.0[5]));
        let [a, b, c, d, ..] = inv.0;
        let col = |x: f32, y: f32| (t.0[0] * x + t.0[2] * y, t.0[1] * x + t.0[3] * y);
        let (u, v) = (col(a, b), col(c, d));
        Some(Affine([u.0, u.1, v.0, v.1, origin.0, origin.1]))
    }
}

/// A rectangle of an image, and how to sample it.
#[derive(Clone, Copy)]
pub struct Tex<'a> {
    pub src: &'a Src<'a>,
    pub x: u32,
    pub y: u32,
    pub w: u32,
    pub h: u32,
    /// `FLIP_X`, `FLIP_Y`, `TEX_LINEAR` and `TEX_REPEAT`.
    pub flags: u32,
    /// `0xRRGGBBAA` multiplied into every texel.
    pub tint: u32,
}

impl Tex<'_> {
    /// Maps a texel coordinate into `0..n` by tiling or clamping.
    #[inline(always)]
    fn wrap(&self, v: i64, n: u32) -> u32 {
        if (v as u64) < n as u64 {
            v as u32
        } else if self.flags & TEX_REPEAT != 0 {
            v.rem_euclid(n as i64) as u32
        } else {
            v.clamp(0, n as i64 - 1) as u32
        }
    }

    /// Index into the image of texel (`u`, `v`) of the rectangle.
    #[inline(always)]
    fn index(&self, u: i64, v: i64) -> usize {
        let (mut u, mut v) = (self.wrap(u, self.w), self.wrap(v, self.h));
        if self.flags & FLIP_X != 0 {
            u = self.w - 1 - u;
        }
        if self.flags & FLIP_Y != 0 {
            v = self.h - 1 - v;
        }
        ((self.y + v) * self.src.stride + self.x + u) as usize
    }

    /// The colour at (`u`, `v`), in 16.16 fixed point, as `tex_fill` finds it.
    pub(super) fn texel(&self, g: &Gfx, u: i64, v: i64) -> u32 {
        let d = self.src.data;
        let at = |u, v| match self.src.bpp {
            32 => fetch_rgba(d, self.index(u, v)),
            bpp => g.lookup(fetch_index(d, bpp, self.index(u, v))),
        };
        let c = if self.flags & TEX_LINEAR != 0 { bilinear(u, v, at) } else { at(u >> 16, v >> 16) };
        tinter(self.tint)(c)
    }
}

impl Gfx {
    /// Draws the texture's rectangle with its top-left corner at the local
    /// origin, one unit per texel, through `m`.
    pub fn blit_xf(&mut self, tex: &Tex, m: &Affine) {
        let (w, h) = (tex.w as f32, tex.h as f32);
        self.tex_poly(tex, &[(0.0, 0.0), (w, 0.0), (w, h), (0.0, h)], m);
    }

    /// Cuts the polygon `pts` (in texel coordinates) out of the texture and
    /// draws it through `m`.
    pub fn tex_poly(&mut self, tex: &Tex, pts: &[Pt], m: &Affine) {
        let Some(inv) = m.inverse() else { return };
        let screen: Vec<Pt> = pts.iter().map(|&p| self.to_screen(m.apply(p))).collect();
        self.tex_fill(tex, &screen, &inv);
    }

    /// Draws triangles whose corners are `[x, y, u, v]`: a position in world
    /// space and the texel that lands there.
    pub fn tex_tris(&mut self, tex: &Tex, verts: &[[f32; 4]]) {
        for t in verts.chunks_exact(3) {
            let pos = [0, 1, 2].map(|i| (t[i][0], t[i][1]));
            let uv = [0, 1, 2].map(|i| (t[i][2], t[i][3]));
            if let Some(inv) = Affine::between(pos, uv) {
                let screen = pos.map(|p| self.to_screen(p));
                self.tex_fill(tex, &screen, &inv);
            }
        }
    }

    fn to_screen(&self, p: Pt) -> Pt {
        (p.0 - self.cam.0 as f32, p.1 - self.cam.1 as f32)
    }

    /// Fills the screen-space polygon; `inv` takes world space to texels.
    fn tex_fill(&mut self, tex: &Tex, pts: &[Pt], inv: &Affine) {
        if pts.len() < 3 || tex.w == 0 || tex.h == 0 || pts.iter().any(|p| !p.0.is_finite() || !p.1.is_finite()) {
            return;
        }
        let d = tex.src.data;
        // RGBA images that are only moved and scaled, on an RGBA screen: a row
        // of the screen reads a single row (or a pair) of the texture.
        if tex.src.bpp == 32 && self.mode == ColorMode::Rgba && tex.flags & FLIP_X == 0 {
            let du = fix(inv.0[0] as f64);
            let linear = tex.flags & TEX_LINEAR != 0;
            if fix(inv.0[1] as f64) == 0 && if linear { (1..=65536).contains(&du) } else { du == 65536 } {
                let mut line = std::mem::take(&mut self.line);
                self.rows(pts, inv, |g, r| {
                    line.clear();
                    if linear { tex.smooth_row(&r, &mut line) } else { tex.plain_row(&r, &mut line) }
                    let at = (r.y * g.w + r.x0) as usize;
                    // `Replace` copies clear pixels too; see `shade`.
                    composite(&mut g.rgba[at..at + line.len()], &line, g.blend);
                });
                self.line = line;
                return;
            }
        }
        match (tex.src.bpp, self.mode, tex.flags & TEX_LINEAR != 0) {
            // Palette indices straight onto an indexed screen: no colour maths.
            (bpp, ColorMode::Indexed, false) if bpp != 32 => self.scan(pts, inv, |g, i, _, _, u, v| {
                let c = fetch_index(d, bpp, tex.index(u >> 16, v >> 16)) as usize;
                if !g.transparent[c] {
                    g.idx[i] = g.draw_pal[c];
                }
            }),
            (32, _, false) => self.shade(tex, pts, inv, |_, u, v| fetch_rgba(d, tex.index(u >> 16, v >> 16))),
            (bpp, _, false) => self.shade(tex, pts, inv, |g, u, v| g.lookup(fetch_index(d, bpp, tex.index(u >> 16, v >> 16)))),
            (32, _, true) => self.shade(tex, pts, inv, |_, u, v| bilinear(u, v, |u, v| fetch_rgba(d, tex.index(u, v)))),
            (bpp, _, true) => {
                self.shade(tex, pts, inv, |g, u, v| bilinear(u, v, |u, v| g.lookup(fetch_index(d, bpp, tex.index(u, v)))))
            }
        }
    }

    /// Display colour of a palette index drawn as part of an image.
    #[inline(always)]
    pub(super) fn lookup(&self, c: u8) -> u32 {
        if self.transparent[c as usize] {
            0
        } else {
            (self.palette[self.draw_pal[c as usize] as usize] << 8) | 0xFF
        }
    }

    /// Tints and composites the colour `sample` gives for each pixel.
    #[inline(always)]
    fn shade(&mut self, tex: &Tex, pts: &[Pt], inv: &Affine, sample: impl Fn(&Gfx, i64, i64) -> u32) {
        // Clear pixels leave the screen alone even when replacing, except for
        // RGBA images, which `blit` copies alpha and all.
        let keep_clear = self.blend != Blend::Replace || tex.src.bpp != 32;
        let tinted = tinter(tex.tint);
        match self.mode {
            // A row of samples first, then all of it onto the screen at once.
            ColorMode::Rgba if self.blend != Blend::Replace || !keep_clear => {
                let mut line = std::mem::take(&mut self.line);
                self.rows(pts, inv, |g, r| {
                    line.clear();
                    line.extend((0..(r.x1 - r.x0) as i64).map(|i| tinted(sample(g, r.u + i * r.du, r.v + i * r.dv))));
                    let at = (r.y * g.w + r.x0) as usize;
                    composite(&mut g.rgba[at..at + line.len()], &line, g.blend);
                });
                self.line = line;
            }
            ColorMode::Rgba => {
                let mode = self.blend;
                self.scan(pts, inv, |g, i, _, _, u, v| {
                    let c = tinted(sample(g, u, v));
                    if c & 0xFF != 0 || !keep_clear {
                        g.rgba[i] = blend(mode, g.rgba[i], c);
                    }
                });
            }
            ColorMode::Indexed => self.scan(pts, inv, |g, i, x, y, u, v| {
                let c = tinted(sample(g, u, v));
                // Ordered-dither the alpha channel, as `blit` does.
                if c & 0xFF > BAYER4[(y & 3) as usize][(x & 3) as usize] as u32 * 16 + 8 {
                    g.idx[i] = g.nearest_index(c);
                }
            }),
        }
    }

    /// Calls `put(gfx, pixel index, x, y, u, v)` for every covered pixel, with
    /// the texel position of the pixel's centre in 16.16 fixed point.
    #[inline(always)]
    fn scan(&mut self, pts: &[Pt], inv: &Affine, mut put: impl FnMut(&mut Gfx, usize, i32, i32, i64, i64)) {
        self.rows(pts, inv, |g, r| {
            let base = (r.y * g.w) as usize;
            let (mut u, mut v) = (r.u, r.v);
            for x in r.x0..r.x1 {
                put(g, base + x as usize, x, r.y, u, v);
                u += r.du;
                v += r.dv;
            }
        });
    }

    /// Calls `run` for every stretch of covered pixels.
    #[inline(always)]
    fn rows(&mut self, pts: &[Pt], inv: &Affine, mut run: impl FnMut(&mut Gfx, Row)) {
        // First pixel whose centre is at or after `v`, kept inside `lo..=hi`.
        let first = |v: f32, lo: i32, hi: i32| (v - 0.5).ceil().clamp(lo as f32, hi as f32) as i32;
        let (cx0, cy0, cx1, cy1) = self.clip;
        let top = pts.iter().fold(f32::MAX, |m, p| m.min(p.1));
        let bottom = pts.iter().fold(f32::MIN, |m, p| m.max(p.1));
        let mut xs = [0f32; 16];
        let mut spill = Vec::new();
        for y in first(top, cy0, cy1)..first(bottom, cy0, cy1) {
            let yc = y as f32 + 0.5;
            let mut n = 0;
            spill.clear();
            let mut prev = pts[pts.len() - 1];
            for &p in pts {
                if (prev.1 <= yc) != (p.1 <= yc) {
                    // Walk each edge from its upper end, so both of the shapes
                    // that share it compute the same crossing.
                    let (a, b) = if prev.1 < p.1 { (prev, p) } else { (p, prev) };
                    let x = a.0 + (yc - a.1) / (b.1 - a.1) * (b.0 - a.0);
                    if n < xs.len() {
                        xs[n] = x;
                    } else {
                        if n == xs.len() {
                            spill.extend_from_slice(&xs);
                        }
                        spill.push(x);
                    }
                    n += 1;
                }
                prev = p;
            }
            let row = if n <= xs.len() { &mut xs[..n] } else { &mut spill[..] };
            row.sort_unstable_by(f32::total_cmp);
            for pair in row.chunks_exact(2) {
                let (x0, x1) = (first(pair[0], cx0, cx1), first(pair[1], cx0, cx1));
                if x0 >= x1 {
                    continue;
                }
                let [a, b, c, d, tx, ty] = inv.0.map(|v| v as f64);
                let (wx, wy) = ((x0 + self.cam.0) as f64 + 0.5, (y + self.cam.1) as f64 + 0.5);
                let (u, v) = (fix(a * wx + c * wy + tx), fix(b * wx + d * wy + ty));
                run(self, Row { y, x0, x1, u, v, du: fix(a), dv: fix(b) });
            }
        }
    }
}

/// Pixels `x0..x1` of screen row `y`: the texel under the first one's centre,
/// in 16.16 fixed point, and how far the texel moves per pixel.
struct Row {
    y: i32,
    x0: i32,
    x1: i32,
    u: i64,
    v: i64,
    du: i64,
    dv: i64,
}

/// To 16.16. The nudge keeps texel edges that land exactly on a pixel centre
/// from flickering with rounding.
#[inline(always)]
fn fix(v: f64) -> i64 {
    (v.clamp(-1e9, 1e9) * 65536.0 + 0.5).floor() as i64
}

/// Multiplies colours by `tint`.
#[inline(always)]
pub(super) fn tinter(tint: u32) -> impl Fn(u32) -> u32 {
    move |c| {
        if tint == u32::MAX {
            return c;
        }
        let mul = |s| div255_round(super::ch(c, s) * super::ch(tint, s));
        pack(mul(24), mul(16), mul(8), mul(0))
    }
}

/// Row at a time versions of what `Gfx::shade` samples, for textures that are
/// upright on the screen. They must give exactly the same pixels.
impl Tex<'_> {
    /// Nearest texels at one per pixel: stretches of the image as they are.
    fn plain_row(&self, r: &Row, out: &mut Vec<u32>) {
        let tinted = tinter(self.tint);
        let row = self.index(0, r.v >> 16);
        let (mut u, mut left) = (r.u >> 16, (r.x1 - r.x0) as i64);
        while left > 0 {
            let at = self.wrap(u, self.w) as i64;
            // Clamped texels past either edge come one by one.
            let n = if at == u || self.flags & TEX_REPEAT != 0 { left.min(self.w as i64 - at) } else { 1 };
            let from = row + at as usize;
            let px = &self.src.data[from * 4..(from + n as usize) * 4];
            out.extend(px.chunks_exact(4).map(|p| tinted(u32::from_be_bytes([p[0], p[1], p[2], p[3]]))));
            u += n;
            left -= n;
        }
    }

    /// Bilinear and enlarged: mix the two texel rows once per column, then
    /// slide along between columns.
    fn smooth_row(&self, r: &Row, out: &mut Vec<u32>) {
        let tinted = tinter(self.tint);
        let fetch = |u, v| fetch_rgba(self.src.data, self.index(u, v));
        let v = r.v - 0x8000;
        let (iv, fv) = (v >> 16, (v >> 8) as u32 & 0xFF);
        // Colours are weighted by alpha, as in `bilinear`.
        let column = |iu: i64| {
            let (a, b) = (fetch(iu, iv), fetch(iu, iv + 1));
            let (wa, wb) = ((a & 0xFF) * (256 - fv), (b & 0xFF) * fv);
            let sum = |s| super::ch(a, s) * wa + super::ch(b, s) * wb;
            // The one colour of what isn't clear, if there is just one.
            let hue = match (wa, wb) {
                (0, 0) => None,
                (_, 0) => Some(a >> 8),
                (0, _) => Some(b >> 8),
                _ => (a >> 8 == b >> 8).then_some(a >> 8),
            };
            Column { rgb: [sum(24), sum(16), sum(8)], a: wa + wb, hue }
        };
        let mut u = r.u - 0x8000;
        let mut left = (r.x1 - r.x0) as i64;
        let mut near = column(u >> 16);
        while left > 0 {
            let iu = u >> 16;
            let far = column(iu + 1);
            // Pixels until the next column.
            let n = ((((iu + 1) << 16) - u + r.du - 1) / r.du).min(left);
            // How far along the first is, and each after it. Both fit easily.
            let (f0, du) = ((u & 0xFFFF) as u32, r.du as u32);
            let part = |i: u32| (f0 + i * du) >> 8 & 0xFF;
            let (a, b) = (&near, &far);
            let alpha = |f: u32| a.a * (256 - f) + b.a * f;
            let hue = if a.a == 0 { b.hue } else if b.a == 0 || a.hue == b.hue { a.hue } else { None };
            const FULL: u32 = 255 * 256;
            if a.a == 0 && b.a == 0 {
                out.resize(out.len() + n as usize, 0);
            } else if let Some(hue) = hue {
                // Halos, smoke and the like: only how clear it is changes.
                out.extend((0..n as u32).map(|i| {
                    let sum = alpha(part(i));
                    let c = hue << 8 | (sum + 0x8000) >> 16;
                    tinted(if sum == 0 { 0 } else { c })
                }));
            } else if a.a == FULL && b.a == FULL {
                let (a, b) = (a.rgb.map(|c| c / 255), b.rgb.map(|c| c / 255));
                out.extend((0..n as u32).map(|i| {
                    let f = part(i);
                    let mix = |k: usize| (a[k] * (256 - f) + b[k] * f + 0x8000) >> 16;
                    tinted(mix(0) << 24 | mix(1) << 16 | mix(2) << 8 | 0xFF)
                }));
            } else {
                // The largest sum, 255 * 255 * 65536 and a half more of the
                // divisor, still fits in 32 bits.
                out.extend((0..n as u32).map(|i| {
                    let f = part(i);
                    let sum = alpha(f);
                    if sum == 0 {
                        return tinted(0);
                    }
                    let mix = |k: usize| (a.rgb[k] * (256 - f) + b.rgb[k] * f + sum / 2) / sum;
                    tinted(pack(mix(0), mix(1), mix(2), (sum + 0x8000) >> 16))
                }));
            }
            u += n * r.du;
            left -= n;
            near = far;
        }
    }
}

/// Two texels, one above the other, mixed: colours times alpha, and alpha.
struct Column {
    rgb: [u32; 3],
    a: u32,
    hue: Option<u32>,
}

#[inline(always)]
fn fetch_index(d: &[u8], bpp: u32, i: usize) -> u8 {
    match bpp {
        8 => d[i],
        4 => (d[i >> 1] >> if i & 1 == 0 { 4 } else { 0 }) & 0xF,
        2 => (d[i >> 2] >> (6 - 2 * (i & 3))) & 3,
        _ => (d[i >> 3] >> (7 - (i & 7))) & 1,
    }
}

#[inline(always)]
pub(super) fn fetch_rgba(d: &[u8], i: usize) -> u32 {
    let p = &d[i * 4..i * 4 + 4];
    u32::from_be_bytes([p[0], p[1], p[2], p[3]])
}

/// Mixes the four texels around (`u`, `v`), weighting colours by alpha so
/// clear texels don't darken an edge.
#[inline(always)]
fn bilinear(u: i64, v: i64, fetch: impl Fn(i64, i64) -> u32) -> u32 {
    let (u, v) = (u - 0x8000, v - 0x8000);
    let (iu, iv) = (u >> 16, v >> 16);
    let (fu, fv) = ((u >> 8) as u32 & 0xFF, (v >> 8) as u32 & 0xFF);
    let texels = [
        (fetch(iu, iv), (256 - fu) * (256 - fv)),
        (fetch(iu + 1, iv), fu * (256 - fv)),
        (fetch(iu, iv + 1), (256 - fu) * fv),
        (fetch(iu + 1, iv + 1), fu * fv),
    ];
    // All opaque, the common case: the alpha weights cancel out.
    if texels.iter().all(|t| t.0 & 0xFF == 0xFF) {
        let mix = |s| (texels.iter().map(|t| super::ch(t.0, s) * t.1).sum::<u32>() + 0x8000) >> 16;
        return pack(mix(24), mix(16), mix(8), 255);
    }
    let mut sum = [0u64; 4];
    for (c, w) in texels {
        let a = (c & 0xFF) as u64 * w as u64;
        sum[0] += super::ch(c, 24) as u64 * a;
        sum[1] += super::ch(c, 16) as u64 * a;
        sum[2] += super::ch(c, 8) as u64 * a;
        sum[3] += a;
    }
    let a = sum[3];
    if a == 0 {
        return 0;
    }
    let div = |s: u64| ((s + a / 2) / a) as u32;
    pack(div(sum[0]), div(sum[1]), div(sum[2]), ((a + 0x8000) >> 16) as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn noise(n: usize) -> Vec<u8> {
        let mut s = 0x1234_5678u32;
        (0..n)
            .map(|_| {
                s ^= s << 13;
                s ^= s >> 17;
                s ^= s << 5;
                (s >> 24) as u8
            })
            .collect()
    }

    fn whole<'a>(src: &'a Src<'a>, w: u32, h: u32, flags: u32) -> Tex<'a> {
        Tex { src, x: 0, y: 0, w, h, flags, tint: u32::MAX }
    }

    fn at(x: f32, y: f32) -> Affine {
        Affine([1.0, 0.0, 0.0, 1.0, x, y])
    }

    fn pixels(g: &Gfx) -> Vec<u32> {
        (0..g.h).flat_map(|y| (0..g.w).map(move |x| (x, y))).map(|(x, y)| g.pget(x, y)).collect()
    }

    /// With no rotation, every depth, mode, blend and flip agrees with `blit`.
    #[test]
    fn untransformed_matches_blit() {
        let mem = noise(20 * 14 * 4);
        for mode in [ColorMode::Indexed, ColorMode::Rgba] {
            for bpp in [1, 2, 4, 8, 32] {
                let src = Src::new(&mem, 0, bpp, 20, 14).unwrap();
                for (flags, blend, scale) in [(0, 1, 1), (FLIP_X, 0, 1), (FLIP_Y, 2, 2), (FLIP_X | FLIP_Y, 3, 3)] {
                    let mut a = Gfx::new(64, 48, mode);
                    a.cls(0x406080FF);
                    a.camera(3, -5);
                    a.clip(4, 6, 50, 30);
                    a.set_blend(blend);
                    a.pal(3, 9);
                    let mut b = Gfx::new(64, 48, mode);
                    b.load_state(&mut { crate::state::Dec::new(&saved(&a)) }).unwrap();
                    let s = scale as f32;
                    a.blit(&src, 2, 1, 15, 12, 9, 2, 15 * scale, 12 * scale, flags);
                    let tex = Tex { src: &src, x: 2, y: 1, w: 15, h: 12, flags, tint: u32::MAX };
                    b.blit_xf(&tex, &Affine([s, 0.0, 0.0, s, 9.0, 2.0]));
                    assert!(pixels(&a) == pixels(&b), "{mode:?} {bpp}bpp flags {flags} blend {blend}");
                }
            }
        }
    }

    fn saved(g: &Gfx) -> &'static [u8] {
        let mut e = crate::state::Enc::default();
        g.save_state(&mut e);
        e.buf.leak()
    }

    #[test]
    fn quarter_turn_matches_rot90() {
        let mem = noise(64);
        let src = Src::new(&mem, 0, 8, 8, 8).unwrap();
        let mut a = Gfx::new(32, 32, ColorMode::Indexed);
        a.blit(&src, 0, 0, 8, 8, 5, 6, 8, 8, ROT_90);
        let mut b = Gfx::new(32, 32, ColorMode::Indexed);
        b.blit_xf(&whole(&src, 8, 8, 0), &Affine([0.0, 1.0, -1.0, 0.0, 13.0, 6.0]));
        assert!(pixels(&a) == pixels(&b));
    }

    /// A rotated mesh covers each pixel once: translucent triangles that share
    /// edges leave neither gaps nor double-blended seams.
    #[test]
    fn meshes_tile_without_seams() {
        let mem = [255u8, 255, 255, 128];
        let src = Src::new(&mem, 0, 32, 1, 1).unwrap();
        let mut g = Gfx::new(96, 96, ColorMode::Rgba);
        g.cls(0x000000FF);
        let (s, c) = 0.6f32.sin_cos();
        let v = |i: i32, j: i32| {
            let (x, y) = (i as f32 * 9.3, j as f32 * 7.7);
            [48.0 + c * x - s * y, 48.0 + s * x + c * y, 0.5, 0.5]
        };
        let mut tris = Vec::new();
        for i in -3..3 {
            for j in -3..3 {
                let (a, b, c, d) = (v(i, j), v(i + 1, j), v(i + 1, j + 1), v(i, j + 1));
                tris.extend([a, b, c, a, c, d]);
            }
        }
        g.tex_tris(&whole(&src, 1, 1, 0), &tris);
        let mut covered = 0;
        for p in pixels(&g) {
            assert!(p == 0x000000FF || p >> 8 == 0x808080, "{p:#010x}");
            covered += (p != 0x000000FF) as i32;
        }
        let area = 6.0 * 9.3 * 6.0 * 7.7;
        assert!((covered as f32 - area).abs() < 40.0, "{covered} pixels for an area of {area}");
    }

    #[test]
    fn polygons_cut_the_texture_and_repeat_it() {
        let mem: Vec<u8> = (0..16).map(|i| i + 1).collect();
        let src = Src::new(&mem, 0, 8, 4, 4).unwrap();
        let mut g = Gfx::new(32, 32, ColorMode::Indexed);
        // A concave L, moved by (10, 10) and reaching past the 4x4 texture.
        let l = [(0.0, 0.0), (3.0, 0.0), (3.0, 6.0), (9.0, 6.0), (9.0, 9.0), (0.0, 9.0)];
        g.tex_poly(&whole(&src, 4, 4, TEX_REPEAT), &l, &at(10.0, 10.0));
        for y in 0..12 {
            for x in 0..12 {
                let inside = (x < 3 && y < 9) || (x < 9 && (6..9).contains(&y));
                let want = if inside { (y % 4 * 4 + x % 4 + 1) as u32 } else { 0 };
                assert_eq!(g.pget(10 + x, 10 + y), want, "{x},{y}");
            }
        }
        // Without REPEAT the edge texels stretch.
        g.cls(0);
        g.tex_poly(&whole(&src, 4, 4, 0), &l, &at(10.0, 10.0));
        assert_eq!(g.pget(18, 18), 16);
    }

    #[test]
    fn tint_and_linear() {
        let mem = [255u8, 0, 0, 255, 0, 0, 0, 0];
        let src = Src::new(&mem, 0, 32, 2, 1).unwrap();
        let mut g = Gfx::new(32, 16, ColorMode::Rgba);
        g.set_blend(0);
        g.blit_xf(&Tex { tint: 0x80FFFF80, ..whole(&src, 2, 1, 0) }, &at(0.0, 0.0));
        assert_eq!(g.pget(0, 0), 0x80000080);
        // Fades out to clear without going dark on the way.
        let m = Affine([8.0, 0.0, 0.0, 8.0, 0.0, 0.0]);
        g.blit_xf(&whole(&src, 2, 1, TEX_LINEAR), &m);
        let row: Vec<u32> = (0..16).map(|x| g.pget(x, 4)).collect();
        assert_eq!((row[0], row[15] & 0xFF), (0xFF0000FF, 0));
        assert!(row.windows(2).all(|p| p[1] & 0xFF <= p[0] & 0xFF), "{row:x?}");
        assert!(row.iter().all(|&p| p & 0xFF == 0 || p >> 8 == 0xFF0000), "{row:x?}");
    }

    /// The row at a time paths give what sampling pixel by pixel gives.
    #[test]
    fn upright_rows_match_single_pixels() {
        let mut mem = noise(24 * 10 * 4);
        // Mostly opaque, with some translucent texels.
        for (i, a) in mem.iter_mut().skip(3).step_by(4).enumerate() {
            if i % 24 < 16 || *a > 80 {
                *a = 255;
            }
        }
        rows_match_pixels(&mem);
        // White, and only more or less clear, with holes: halos.
        for p in mem.chunks_exact_mut(4) {
            p[..3].fill(255);
            p[3] = p[3].saturating_sub(100);
        }
        rows_match_pixels(&mem);
    }

    fn rows_match_pixels(mem: &[u8]) {
        let src = Src::new(mem, 0, 32, 24, 10).unwrap();
        for flags in [0, TEX_REPEAT, TEX_LINEAR, TEX_LINEAR | TEX_REPEAT, TEX_LINEAR | FLIP_Y] {
            for (blend, tint) in [(0, u32::MAX), (1, u32::MAX), (1, 0xC080FF90), (2, 0xFFFFFFFF), (3, u32::MAX), (3, 0xFFC0A0FF)] {
                for (k, x, y) in [(1.0, 5.0, 4.0), (1.0, -7.25, 3.5), (2.7, 1.3, -9.0), (8.0, -20.0, 2.0)] {
                    let tex = Tex { src: &src, x: 3, y: 1, w: 18, h: 7, flags, tint };
                    let m = Affine([k, 0.0, 0.0, k, x, y]);
                    let quad = [(-4.0, -3.0), (30.0, -3.0), (25.0, 12.0), (-4.0, 12.0)];
                    let draw = |fast: bool| {
                        let mut g = Gfx::new(80, 48, ColorMode::Rgba);
                        g.gradient(0, 0, 80, 48, 0x204060FF, 0xF0C080FF, false);
                        g.camera(2, -1);
                        g.clip(3, 2, 70, 44);
                        g.set_blend(blend);
                        if fast {
                            g.tex_poly(&tex, &quad, &m);
                        } else {
                            let screen: Vec<Pt> = quad.iter().map(|&p| g.to_screen(m.apply(p))).collect();
                            let inv = m.inverse().unwrap();
                            if flags & TEX_LINEAR != 0 {
                                g.shade(&tex, &screen, &inv, |_, u, v| bilinear(u, v, |u, v| fetch_rgba(mem, tex.index(u, v))));
                            } else {
                                g.shade(&tex, &screen, &inv, |_, u, v| fetch_rgba(mem, tex.index(u >> 16, v >> 16)));
                            }
                        }
                        pixels(&g)
                    };
                    assert!(draw(true) == draw(false), "flags {flags} blend {blend} tint {tint:x} scale {k}");
                }
            }
        }
    }

    #[test]
    fn hostile_input_is_harmless() {
        let mem = noise(64);
        let src = Src::new(&mem, 0, 8, 8, 8).unwrap();
        let mut g = Gfx::new(32, 32, ColorMode::Rgba);
        for flags in [0, TEX_REPEAT, TEX_LINEAR | TEX_REPEAT] {
            let tex = whole(&src, 8, 8, flags);
            for v in [0.0, f32::NAN, f32::INFINITY, 1e30, 1e-30, -1e9] {
                g.blit_xf(&tex, &Affine([v, 0.0, 0.0, 1.0, 3.0, 3.0]));
                g.blit_xf(&tex, &Affine([1.0, v, v, 1.0, v, -v]));
                g.tex_tris(&tex, &[[v, 0.0, 0.0, 0.0], [20.0, v, v, 0.0], [0.0, 20.0, 0.0, v]]);
            }
            g.tex_poly(&tex, &[], &at(0.0, 0.0));
            g.blit_xf(&whole(&src, 0, 8, flags), &at(0.0, 0.0));
        }
        // More crossings on one row than the fixed buffer holds.
        let comb: Vec<Pt> = (0..60).map(|i| (i as f32 * 0.5, if i & 1 == 0 { 0.0 } else { 20.0 })).collect();
        g.tex_poly(&whole(&src, 8, 8, 0), &comb, &at(0.0, 0.0));
    }
}
