//! Drawing chains, hooks, the ropes between planks, and sparks in water.

use crate::chains::{Chain, End, LINK};
use crate::game::*;
use crate::sim::*;
use crate::world::Place;
use lumen_sdk::*;

/// A link seen from the front, one from the side, the plate a chain hangs
/// from, and a grappling hook, side by side.
const ATLAS: (i32, i32) = (24, 8);
#[rustfmt::skip]
static PARTS: [u32; 24 * 8] = parts(b"\
.oLo..o..ddddddd........\
oL.do.L..dLoooLd...L....\
L...o.L..ddoLodd...o....\
L...o.L...dL.od..L.o.L..\
o...d.o...o...d..o.o.o..\
o...d.o...Lo.od..do.od..\
od.od.d....oLd....dod...\
.odd..d............d....");
const FACE: Part = Part { x: 0, w: 5 };
const EDGE: Part = Part { x: 6, w: 1 };
const PLATE: Part = Part { x: 9, w: 7 };
const HOOK: Part = Part { x: 17, w: 5 };

#[derive(Clone, Copy)]
struct Part {
    x: i32,
    w: i32,
}

const fn parts(s: &[u8; 24 * 8]) -> [u32; 24 * 8] {
    let mut out = [0; 24 * 8];
    let mut i = 0;
    while i < s.len() {
        out[i] = texel(match s[i] {
            b'L' => 0xB4BECAFF,
            b'o' => 0x7C8794FF,
            b'd' => 0x3E444FFF,
            _ => 0,
        });
        i += 1;
    }
    out
}

/// Pictures gathered up to be drawn at one go.
struct Batch {
    v: [Vertex; 6 * 64],
    n: usize,
}

impl Batch {
    /// One part of the atlas, its middle at a place, `k` times as long.
    fn add(&mut self, p: Part, at: &Place, k: f32, tint: u32) {
        if self.n + 6 > self.v.len() {
            self.flush(tint);
        }
        let (w, h) = (p.w as f32 / 2.0, ATLAS.1 as f32 / 2.0);
        let corner = |sx: f32, sy: f32| {
            let (x, y) = at.out(w * sx, h * sy * k);
            Vertex { x, y, u: p.x as f32 + w + w * sx, v: h + h * sy }
        };
        let (a, b, c, d) = (corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0));
        self.v[self.n..self.n + 6].copy_from_slice(&[a, b, c, a, c, d]);
        self.n += 6;
    }

    fn flush(&mut self, tint: u32) {
        if self.n > 0 {
            Image::new(bytes(&PARTS), 32, ATLAS.0, ATLAS.1).draw_tris(&self.v[..self.n], tint, 0);
        }
        self.n = 0;
    }
}

impl Game {
    /// Every chain in sight. The camera is on the world.
    pub(crate) fn draw_chains(&self, run: &Run) {
        let mut b = Batch { v: [Vertex::default(); 6 * 64], n: 0 };
        let seen = |x: f32, y: f32| x > self.cam.0 - 24.0 && x < self.cam.0 + W as f32 + 24.0 && y > self.cam.1 - 24.0 && y < self.cam.1 + H as f32 + 24.0;
        for c in &run.world.chains {
            if !c.links.iter().any(|l| seen(l.pos.x, l.pos.y)) {
                continue;
            }
            // What lies about fades away in the end.
            let tint = if !c.held() && c.life < 60 { WHITE_TINT & !0xFF | (c.life as u32 * 255 / 60) } else { WHITE_TINT };
            for (i, l) in c.links.iter().enumerate() {
                if l.slot.is_none() {
                    let part = if (i + c.id as usize) % 2 == 0 { FACE } else { EDGE };
                    b.add(part, &l.pos, l.long() / LINK, tint);
                }
            }
            self.ends(&mut b, c, tint);
            b.flush(tint);
            self.lashings(c);
        }
        for &(x, y, t) in &run.world.live {
            self.spark(x, y, t);
        }
    }

    /// The plate or the hook a chain hangs from.
    fn ends(&self, b: &mut Batch, c: &Chain, tint: u32) {
        let (Some(first), Some(last)) = (c.links.first(), c.links.last()) else { return };
        if c.hook {
            // Its prongs point away from the chain.
            let (x, y) = first.ends().0;
            let p = first.pos;
            b.add(HOOK, &Place { x, y, cos: -p.cos, sin: -p.sin }, 1.0, tint);
            return;
        }
        for (e, l, first) in [(c.top, first, true), (c.bottom, last, false)] {
            if let End::Wall(x, y, cx, cy) = e {
                if l.slot.is_some() {
                    continue;
                }
                // The plate lies flat on the cell that holds it.
                let (dx, dy) = (x - cx as f32 - 0.5, y - cy as f32 - 0.5);
                let at = if dy > 0.4 && first { Place::at(x, y + 2.0) } else { Place { x: x + dx * 4.0, y, cos: 0.0, sin: -dx.signum() } };
                b.add(PLATE, &at, 1.0, tint);
            }
        }
    }

    /// Short ropes where one plank meets the next.
    fn lashings(&self, c: &Chain) {
        for w in c.links.windows(2) {
            if w[0].slot.is_some() && w[1].slot.is_some() {
                let ((ax, ay), (bx, by)) = (w[0].ends().1, w[1].ends().0);
                let (x, y) = ((ax + bx) / 2.0, (ay + by) / 2.0);
                rectfill(x.floor() as i32 - 1, y.floor() as i32 - 1, 3, 1, 0xC9B07CFF);
                pset(x.floor() as i32, y.floor() as i32, 0x7E6A44FF);
            }
        }
    }

    /// A crackle in a pool that carries a shock.
    fn spark(&self, x: i32, y: i32, t: u8) {
        let mut r = crate::gen::hash(x, y, self.t / 2);
        let (mut x, mut y) = (x, y);
        for i in 0..3 {
            let (nx, ny) = (x + (r & 7) as i32 - 3, y + (r >> 3 & 7) as i32 - 3);
            line(x, y, nx, ny, if i == 1 { 0xFFFFFFFF } else if t > 5 { 0x9FE8FFFF } else { 0x5A9BE8FF });
            (x, y) = (nx, ny);
            r >>= 6;
        }
    }
}
