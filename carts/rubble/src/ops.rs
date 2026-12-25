//! The strokes a room is painted with. Each fills some cells of a picture that
//! covers part of the room: a chunk, or the whole of it.

use crate::cells::*;
use crate::gen::*;

/// Smooth 1D noise in 0..1, one bump about every `step` cells.
pub(crate) fn bumps(x: i32, step: i32, seed: u32) -> f32 {
    let (i, f) = (x.div_euclid(step), x.rem_euclid(step) as f32 / step as f32);
    let v = |i| (hash(i, 0, seed) & 1023) as f32 / 1023.0;
    let t = f * f * (3.0 - 2.0 * f);
    v(i) + (v(i + 1) - v(i)) * t
}

/// Smooth 2D noise in 0..1.
pub(crate) fn clouds(x: i32, y: i32, step: i32, seed: u32) -> f32 {
    let (i, fx) = (x.div_euclid(step), x.rem_euclid(step) as f32 / step as f32);
    let (j, fy) = (y.div_euclid(step), y.rem_euclid(step) as f32 / step as f32);
    let v = |i, j| (hash(i, j, seed) & 1023) as f32 / 1023.0;
    let top = v(i, j) + (v(i + 1, j) - v(i, j)) * fx;
    let low = v(i, j + 1) + (v(i + 1, j + 1) - v(i, j + 1)) * fx;
    top + (low - top) * fy
}

#[derive(Clone, Debug)]
pub(crate) enum Op {
    Rect(i32, i32, i32, i32, Mat),
    /// Like `Rect`, but only over empty cells.
    Fill(i32, i32, i32, i32, Mat),
    Ellipse(i32, i32, i32, i32, Mat),
    /// Hollows out one cell of the floor's grid as a cave, with an uneven
    /// floor and ceiling.
    Cave(Hollow),
    /// A heap standing on y: middle, y, half width, height.
    Heap(i32, i32, i32, i32, Mat),
    /// A spike hanging from y, or standing on it if its length is negative:
    /// middle, y, half width, length.
    Spike(i32, i32, i32, i32, Mat),
    /// A ramp standing on y: left edge, y, width, height. Rises to the right,
    /// or to the left if the height is negative.
    Slope(i32, i32, i32, i32, Mat),
    /// A spider's web: middle and radius.
    Web(i32, i32, i32),
    /// A hole with ragged sides: its middle, top, half width, height and seed.
    Tear(i32, i32, i32, i32, u32),
    /// Turns patches of one material in a box into another: box, from, to,
    /// percent, size of the patches, seed.
    Patch(i32, i32, i32, i32, Mat, Mat, u8, u8, u32),
    /// Open country: sky, and the ground under it.
    Land(std::sync::Arc<crate::lands::Ground>),
    /// A hollow in level ground, and what fills it: middle, y of its rim, half
    /// width, depth.
    Bowl(i32, i32, i32, i32, Mat),
    /// A trunk, a beam or a tunnel: something long, round at its ends.
    Limb(Bough),
    /// Leaves in a ragged round clump: middle, half its width and height, and a
    /// seed. They leave some of the wood in it to be seen.
    Crown(i32, i32, i32, i32, u32, Mat),
}

/// A stroke from one place to another, as thick at either end as it says.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Bough {
    pub from: (i32, i32),
    pub to: (i32, i32),
    /// Half its thickness at either end.
    pub thick: (f32, f32),
    /// By how much its sides go in and out.
    pub rough: f32,
    pub m: Mat,
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Hollow {
    pub x: i32,
    pub y: i32,
    pub seed: u32,
    /// What grows on its floor.
    pub skin: Mat,
    /// How high its floor rises in places.
    pub rough: i32,
    /// The sides without a wall, as door bits.
    pub open: u8,
}

/// Part of a room as it is painted: a box of cells and where it starts.
pub(crate) struct Canvas<'a> {
    pub px: &'a mut [Mat],
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Canvas<'_> {
    /// Runs `f` over the part of a box that lies on the canvas.
    #[inline(always)]
    fn each(&mut self, x: i32, y: i32, w: i32, h: i32, mut f: impl FnMut(i32, i32, &mut Mat)) {
        let (x0, x1) = ((x - self.x).max(0), (x + w - self.x).min(self.w));
        for yy in (y - self.y).max(0)..(y + h - self.y).min(self.h) {
            for xx in x0..x1 {
                f(xx + self.x, yy + self.y, &mut self.px[(yy * self.w + xx) as usize]);
            }
        }
    }
}

impl Op {
    /// The same stroke, moved.
    pub(crate) fn shift(self, dx: i32, dy: i32) -> Op {
        use Op::*;
        match self {
            Rect(x, y, w, h, m) => Rect(x + dx, y + dy, w, h, m),
            Fill(x, y, w, h, m) => Fill(x + dx, y + dy, w, h, m),
            Ellipse(x, y, w, h, m) => Ellipse(x + dx, y + dy, w, h, m),
            Cave(h) => Cave(Hollow { x: h.x + dx, y: h.y + dy, ..h }),
            Heap(x, y, w, h, m) => Heap(x + dx, y + dy, w, h, m),
            Spike(x, y, w, h, m) => Spike(x + dx, y + dy, w, h, m),
            Slope(x, y, w, h, m) => Slope(x + dx, y + dy, w, h, m),
            Web(x, y, r) => Web(x + dx, y + dy, r),
            Tear(x, y, half, h, seed) => Tear(x + dx, y + dy, half, h, seed),
            Patch(x, y, w, h, a, b, n, s, seed) => Patch(x + dx, y + dy, w, h, a, b, n, s, seed),
            Land(_) => self,
            Bowl(x, y, w, h, m) => Bowl(x + dx, y + dy, w, h, m),
            Limb(l) => Limb(Bough { from: (l.from.0 + dx, l.from.1 + dy), to: (l.to.0 + dx, l.to.1 + dy), ..l }),
            Crown(x, y, rx, ry, seed, m) => Crown(x + dx, y + dy, rx, ry, seed, m),
        }
    }

    /// The box it stays inside: x, y, width, height.
    pub(crate) fn bounds(&self) -> (i32, i32, i32, i32) {
        match *self {
            Op::Rect(x, y, w, h, _) | Op::Fill(x, y, w, h, _) | Op::Patch(x, y, w, h, ..) => (x, y, w, h),
            Op::Ellipse(x, y, rx, ry, _) => (x - rx, y - ry, rx * 2 + 1, ry * 2 + 1),
            Op::Heap(x, y, hw, h, _) => (x - hw, y - h, hw * 2, h),
            Op::Spike(x, y, hw, len, _) => (x - hw, y.min(y + len), hw * 2 + 1, len.abs()),
            Op::Slope(x, y, w, h, _) => (x, y - h.abs(), w, h.abs()),
            Op::Web(x, y, r) => (x - r, y - r, r * 2 + 1, r * 2 + 1),
            Op::Tear(x, y, half, h, _) => (x - half - 6, y, 2 * half + 12, h),
            Op::Cave(h) => (h.x, h.y, ROOM_W, ROOM_H),
            Op::Land(_) => (0, 0, ROOM_W, ROOM_H),
            Op::Bowl(x, y, hw, h, _) => (x - hw, y, hw * 2 + 1, h),
            Op::Limb(l) => {
                let r = (l.thick.0.max(l.thick.1) + l.rough).ceil() as i32;
                let (x, y) = (l.from.0.min(l.to.0) - r, l.from.1.min(l.to.1) - r);
                (x, y, (l.from.0 - l.to.0).abs() + 2 * r + 1, (l.from.1 - l.to.1).abs() + 2 * r + 1)
            }
            // Leaves stick out by a fifth.
            Op::Crown(x, y, rx, ry, ..) => (x - rx * 6 / 5, y - ry * 6 / 5, rx * 12 / 5 + 1, ry * 12 / 5 + 1),
        }
    }

    pub(crate) fn paint(&self, to: &mut Canvas) {
        let (bx, by, bw, bh) = self.bounds();
        match *self {
            // Whole rows at once: most of a room is these.
            Op::Rect(.., m) => {
                let (x0, x1) = ((bx - to.x).max(0), (bx + bw - to.x).min(to.w));
                for y in (by - to.y).max(0)..(by + bh - to.y).min(to.h) {
                    if x0 < x1 {
                        to.px[(y * to.w + x0) as usize..(y * to.w + x1) as usize].fill(m);
                    }
                }
            }
            Op::Fill(.., m) => to.each(bx, by, bw, bh, |_, _, c| {
                if *c == EMPTY {
                    *c = m
                }
            }),
            Op::Ellipse(cx, cy, rx, ry, m) => to.each(bx, by, bw, bh, |x, y, c| {
                let (dx, dy) = ((x - cx) as f32 / rx as f32, (y - cy) as f32 / ry as f32);
                if dx * dx + dy * dy <= 1.0 {
                    *c = m
                }
            }),
            Op::Heap(mx, y, hw, h, m) => to.each(bx, by, bw, bh, |x, yy, c| {
                let t = (x - mx) as f32 / hw as f32;
                if *c == EMPTY && (y - yy) as f32 <= h as f32 * (1.0 - t * t) {
                    *c = m
                }
            }),
            Op::Spike(mx, y, hw, len, m) => to.each(bx, by, bw, bh, |x, yy, c| {
                let along = if len > 0 { yy - y } else { y - 1 - yy };
                if (x - mx).abs() * len.abs() <= hw * (len.abs() - along) {
                    *c = m
                }
            }),
            Op::Slope(x, y, w, h, m) => to.each(bx, by, bw, bh, |xx, yy, c| {
                let t = if h > 0 { xx - x + 1 } else { x + w - xx };
                if *c == EMPTY && (y - yy) * w <= h.abs() * t {
                    *c = m
                }
            }),
            Op::Web(cx, cy, r) => to.each(bx, by, bw, bh, |x, y, c| {
                let (dx, dy) = ((x - cx) as f32, (y - cy) as f32);
                let d = dx.hypot(dy);
                if *c != EMPTY || d > r as f32 {
                    return;
                }
                // Eight spokes, with threads strung straight between them.
                let turn = dy.atan2(dx) * 8.0 / std::f32::consts::TAU;
                let off = (turn - turn.round()).abs();
                let ring = d * (1.0 - 0.3 * off);
                if off * d * 0.785 < 0.7 || ring % 7.0 < 1.0 {
                    *c = WEB
                }
            }),
            Op::Tear(x, y, half, _, seed) => to.each(bx, by, bw, bh, |xx, yy, c| {
                // Broken stone by stone, so its sides go in steps.
                let side = (xx > x) as u32;
                if (xx - x).abs() < half + (clouds(xx, (yy - y).div_euclid(5) * 5, 11, seed ^ side) * 9.0) as i32 - 2 {
                    *c = EMPTY
                }
            }),
            Op::Patch(x, y, .., from, m, pct, size, seed) => to.each(bx, by, bw, bh, |xx, yy, c| {
                if *c == from && clouds(xx - x, yy - y, size as i32, seed) * 0.8 + clouds(xx - x, yy - y, 3, seed ^ 9) * 0.2 < 0.2 + pct as f32 * 0.006 {
                    *c = m
                }
            }),
            Op::Land(ref g) => g.paint(to),
            Op::Bowl(mx, y, hw, h, m) => to.each(bx, by, bw, bh, |x, yy, c| {
                let t = (x - mx) as f32 / hw as f32;
                if ((yy - y) as f32) < h as f32 * (1.0 - t * t) {
                    *c = m
                }
            }),
            Op::Limb(l) => l.paint(to, (bx, by, bw, bh)),
            Op::Crown(cx, cy, rx, ry, seed, m) => to.each(bx, by, bw, bh, |x, y, c| {
                let (dx, dy) = ((x - cx) as f32 / rx as f32, (y - cy) as f32 / ry as f32);
                let d = dx * dx + dy * dy;
                // Only the rim is ragged, and only wood asks for more.
                if d > 1.44 || *c != EMPTY && *c != TRUNK {
                    return;
                }
                if d + if d > 0.5 { clouds(x - cx, y - cy, 6, seed) * 0.7 - 0.35 } else { 0.0 } < 1.0 && (*c == EMPTY || clouds(x - cx, y - cy, 5, seed ^ 3) > 0.45) {
                    *c = m
                }
            }),
            Op::Cave(h) => h.paint(to),
        }
    }
}

impl Bough {
    fn paint(&self, to: &mut Canvas, (bx, by, bw, bh): (i32, i32, i32, i32)) {
        let (dx, dy) = ((self.to.0 - self.from.0) as f32, (self.to.1 - self.from.1) as f32);
        let long = (dx * dx + dy * dy).max(1.0);
        to.each(bx, by, bw, bh, |x, y, c| {
            let (px, py) = ((x - self.from.0) as f32, (y - self.from.1) as f32);
            let t = ((px * dx + py * dy) / long).clamp(0.0, 1.0);
            let off = (px - dx * t).powi(2) + (py - dy * t).powi(2);
            let r = self.thick.0 + (self.thick.1 - self.thick.0) * t;
            // Most cells are well inside or well outside.
            let far = r + self.rough;
            if off <= r * r || off <= far * far && off <= (r + self.rough * clouds(x - self.from.0, y - self.from.1, 7, 5)).powi(2) {
                *c = self.m
            }
        });
    }
}

impl Hollow {
    fn paint(&self, to: &mut Canvas) {
        let (left, right) = (if self.open & LEFT != 0 { 0 } else { WALL }, if self.open & RIGHT != 0 { ROOM_W } else { ROOM_W - WALL });
        // The floor stays level at the doors and under the shaft.
        let calm = |x: i32| {
            let mut d = (x - 128).abs() - 24;
            if self.open & LEFT == 0 {
                d = d.min(x - WALL - 10);
            }
            if self.open & RIGHT == 0 {
                d = d.min(ROOM_W - WALL - 10 - x);
            }
            (d as f32 / 24.0).clamp(0.0, 1.0)
        };
        let (x0, x1) = ((self.x + left).max(to.x), (self.x + right).min(to.x + to.w));
        for wx in x0..x1 {
            let (x, n) = (wx - self.x, wx);
            let top = if self.open & UP != 0 { 0 } else { CEIL + (bumps(n, 22, self.seed) * 22.0 + bumps(n, 7, self.seed ^ 1) * 6.0) as i32 };
            let bottom = if self.open & DOWN != 0 { ROOM_H } else { FLOOR - ((bumps(n, 30, self.seed ^ 2) + bumps(n, 9, self.seed ^ 3) * 0.23) * self.rough as f32 * calm(x)) as i32 };
            let skin = bottom + 2 + (hash(n, 0, self.seed) & 1) as i32;
            for y in (self.y + top).max(to.y)..(self.y + skin.min(ROOM_H)).min(to.y + to.h) {
                let c = &mut to.px[((y - to.y) * to.w + wx - to.x) as usize];
                *c = if y - self.y < bottom { EMPTY } else { self.skin };
            }
        }
    }
}
