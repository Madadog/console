//! Drawing the flail's ball and chain, and what a mason holds.

use crate::cells::color;
use crate::flail::{Ball, Way, SHORT, TRACE};
use crate::game::*;
use crate::mason::{JAB, TROWEL};
use crate::sim::*;
use core::f32::consts::{FRAC_PI_2, PI, TAU};
use lumen_sdk::*;

/// The iron ball, lit from the upper left. Its spikes turn, and are drawn apart.
#[rustfmt::skip]
static BALL: [u32; 8 * 8] = iron(b"\
..oooo..\
.oLLood.\
oLWLoodd\
oLLooodd\
oooooddk\
ooooddkk\
.dodddk.\
..dddk..");

const fn iron(s: &[u8; 64]) -> [u32; 64] {
    let mut out = [0; 64];
    let mut i = 0;
    while i < s.len() {
        out[i] = texel(match s[i] {
            b'W' => 0xF4F8FFFF,
            b'L' => 0xB8C2D0FF,
            b'o' => 0x7E8798FF,
            b'd' => 0x525A6AFF,
            b'k' => 0x30343FFF,
            _ => 0,
        });
        i += 1;
    }
    out
}

/// A ghost's violet.
const GHOST: u32 = 0xB090FF00;

impl Game {
    /// The handle, pointing to where the chain goes. The rest is `draw_ball`'s.
    pub(crate) fn draw_flail(&self, run: &Run) {
        let b = &run.tricks.ball;
        let (x, y) = (b.tip.0 - math::cos(b.a) * 9.0, b.tip.1 - math::sin(b.a) * 9.0);
        self.held(&self.weapons[Class::Flail as usize], x, y, b.a, WHITE_TINT);
    }

    /// The ball, its chain, and the streak of it.
    pub(crate) fn draw_ball(&self, run: &Run) {
        let (p, b) = (&run.p, &run.tricks.ball);
        if p.class != Class::Flail || p.dodge > 0 && b.way == Way::Rest {
            return;
        }
        self.draw_trace(b, self.trail_tint(p));
        self.draw_links(b);
        self.draw_iron(b.x, b.y, b.roll, WHITE_TINT);
        if b.way == Way::Spin && b.wind >= 1.0 {
            // As fast as it gets: now is the time.
            blend(Blend::Add);
            let beat = 0.5 + 0.5 * math::sin(self.t as f32 * 0.5);
            self.halo(b.x, b.y, 9.0 + 3.0 * beat, (self.trail_tint(p) & !255) | (110.0 + 90.0 * beat) as u32);
            blend(Blend::Alpha);
        }
    }

    /// The ball on a short chain from (`x`, `y`), for the title.
    pub(crate) fn draw_hanging(&self, x: f32, y: f32, swing: f32, tint: u32) {
        for i in 0..3 {
            let k = i as f32 / 3.0;
            pset((x + swing * k) as i32, (y + 1.0 + 6.0 * k) as i32, if i % 2 == 0 { 0xC4CEDAFF } else { 0x7A8494FF });
        }
        self.draw_iron(x + swing, y + 11.0, swing * 0.3, tint);
    }

    /// A ball at a place, turned by `roll`.
    fn draw_iron(&self, x: f32, y: f32, roll: f32, tint: u32) {
        let mut spikes = [Point::default(); 12];
        for (i, s) in spikes.chunks_mut(2).enumerate() {
            let a = roll + i as f32 * TAU / 6.0;
            let (c, si) = (math::cos(a), math::sin(a));
            s[0] = Point { x: (x + c * 4.6).floor() as i32, y: (y + si * 4.6).floor() as i32, c: if si < 0.2 { 0xDCE4F0FF } else { 0x7E8798FF } };
            s[1] = Point { x: (x + c * 3.8).floor() as i32, y: (y + si * 3.8).floor() as i32, c: 0x8E98A8FF };
        }
        if tint == WHITE_TINT {
            points(&spikes);
        }
        let m = Xform::translate((x - 4.0).round(), (y - 4.0).round());
        Image::new(bytes(&BALL), 32, 8, 8).draw_xf(&m, tint, 0);
    }

    /// The chain: links from the handle to the ball, round the corners.
    fn draw_links(&self, b: &Ball) {
        let mut dots = [Point::default(); 160];
        let (mut n, mut at, mut i) = (0, b.tip, 0);
        let mut left = 0.0;
        // Let out in a hurry, it snakes.
        let wave = if b.bends.is_empty() && matches!(b.way, Way::Fly | Way::Hook) { 2.6 * (1.0 - b.t as f32 / 9.0).max(0.0) } else { 0.0 };
        for &to in b.bends.iter().rev().chain([&(b.x, b.y)]) {
            let (dx, dy) = (to.0 - at.0, to.1 - at.1);
            let d = dx.hypot(dy).max(0.01);
            let (c, s) = (dx / d, dy / d);
            while left < d && n + 5 <= dots.len() {
                let off = wave * math::sin(left * 0.35 + b.t as f32) * (left / d * PI).sin();
                let (x, y) = ((at.0 + c * left - s * off).floor() as i32, (at.1 + s * left + c * off).floor() as i32);
                // A link from the front, and one from the side.
                let link: &[(i32, i32, u32)] = if i % 2 == 0 { &[(0, 0, 0xC4CEDAFF), (1, 0, 0x8E98A8FF), (0, 1, 0x7A8494FF), (1, 1, 0x4C5462FF)] } else { &[(0, 0, 0x8E98A8FF), (1, 1, 0x3E444FFF)] };
                for &(lx, ly, c) in link {
                    dots[n] = Point { x: x + lx, y: y + ly, c };
                    n += 1;
                }
                i += 1;
                left += 2.4;
            }
            left -= d;
            at = to;
        }
        points(&dots[..n]);
    }

    /// The streak behind the ball: long and bright when it is fast.
    fn draw_trace(&self, b: &Ball, tint: u32) {
        let fast = ((b.speed() - 110.0) / 330.0).clamp(0.0, 1.0);
        if fast == 0.0 || !matches!(b.way, Way::Spin | Way::Tap | Way::Fly) {
            return;
        }
        let at = |i: usize| b.trace[i];
        let mut mesh = [Vertex::default(); (TRACE - 1) * 6];
        // The two sides of it at each place, wider towards the ball.
        let side = |i: usize| {
            let (a, c) = (at(i.saturating_sub(1)), at((i + 1).min(TRACE - 1)));
            let (dx, dy) = (a.0 - c.0, a.1 - c.1);
            let d = dx.hypot(dy).max(0.01);
            let u = 1.0 - i as f32 / (TRACE - 1) as f32;
            let half = 0.6 + 3.2 * u;
            let ((x, y), (ox, oy)) = (at(i), (-dy / d * half, dx / d * half));
            [Vertex { x: x + ox, y: y + oy, u: u * 16.0, v: 3.0 }, Vertex { x: x - ox, y: y - oy, u: u * 16.0, v: 4.0 }]
        };
        let mut last = side(0);
        for i in 1..TRACE {
            let next = side(i);
            mesh[(i - 1) * 6..i * 6].copy_from_slice(&[last[0], last[1], next[1], last[0], next[1], next[0]]);
            last = next;
        }
        blend(Blend::Add);
        image(&self.streak).draw_tris(&mesh, (tint & !255) | (60.0 + 150.0 * fast) as u32, TEX_LINEAR);
        blend(Blend::Alpha);
    }

    /// The trowel, which points at the block, and flicks after it.
    pub(crate) fn draw_mason(&self, run: &Run, hand: impl Fn(f32, f32) -> (f32, f32)) {
        let (p, yard) = (&run.p, &run.tricks.yard);
        let rest = if p.a.face < 0.0 { PI + 0.5 } else { -0.5 };
        let (a, out) = match (p.swing, &yard.block) {
            (Some(s), None) if yard.jab => {
                let t = s.t as f32 * p.haste() - JAB.0 as f32;
                let k = (t / JAB.1 as f32).clamp(-1.0, 1.0);
                if (0.0..JAB.1 as f32 + 3.0).contains(&t) {
                    self.trail(TROWEL.0, TROWEL.1, self.trail_tint(p), &s, p.a.mid(), k * 2.0 - 1.0);
                }
                (s.angle + s.side * TROWEL.1 * (k * 2.0 - 1.0).clamp(-1.2, 1.0), 3.0 + 3.0 * k.max(0.0))
            }
            (Some(_), Some(b)) => {
                let (x, y) = p.a.mid();
                ((b.y - y).atan2(b.x - x), 1.0)
            }
            (Some(s), None) => {
                let k = ((s.t - p.timing().0) as f32 / 8.0).min(1.0);
                // Back to rest by the short way round.
                let turn = (rest - s.angle + PI).rem_euclid(TAU) - PI;
                (s.angle + turn * k * k, 6.0 - 4.0 * k)
            }
            _ => (rest, 2.0),
        };
        let (x, y) = hand(a, out);
        self.held(&self.weapons[Class::Mason as usize], x, y, a, WHITE_TINT);
    }

    /// The block in a mason's hands.
    pub(crate) fn draw_block(&self, run: &Run) {
        let Some(b) = &run.tricks.yard.block else { return };
        let px: Vec<u32> = b.cells.iter().map(|&c| if c == 0 { 0 } else { color((c >> 8) as u8, c as u8) }).collect();
        // It tumbles out of its hole and is held level.
        let m = Xform::translate(-b.w as f32 / 2.0, -b.h as f32 / 2.0).rotate(b.turn).then_translate(b.x, b.y);
        Image::new(bytes(&px), 32, b.w, b.h).draw_xf(&m, WHITE_TINT, 0);
    }

    /// The ghost of a ball or a block, with blending set to add.
    pub(crate) fn draw_shade(&self, s: &Shot) {
        self.streak_behind(s, 26.0, 4.0, GHOST | 170);
        self.halo(s.x, s.y, 9.0, GHOST | 200);
        self.halo(s.x, s.y, 4.0, 0xFFFFFFA0);
    }
}

/// How far the ghost of a blow reaches, and how far round, if it is one that
/// sweeps.
pub(crate) fn ghost_sweep(run: &Run) -> Option<(f32, f32)> {
    let p = &run.p;
    match p.class {
        Class::Flail => (run.tricks.ball.wind == 0.0).then_some((SHORT, FRAC_PI_2)),
        Class::Mason => run.tricks.yard.jab.then_some(TROWEL),
        c => (!c.shoots()).then(|| (p.reach(), c.stats().arc.max(0.3))),
    }
}
