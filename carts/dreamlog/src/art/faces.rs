//! Faces, near enough to know somebody by: the small ones beside what they
//! say, and the same people half-length for a meeting, with what they carry.
//!
//! Both come from [`sitter`], painted through a [`Brush`] at two sizes. The
//! middle of a head is (0, 0), and a head is twenty wide.

use super::*;

/// Paints on a picture at a size, from a middle.
struct Brush {
    pic: Pic,
    at: (f32, f32),
    size: f32,
}

type P = (f32, f32);

impl Brush {
    fn new(w: i32, h: i32, at: (f32, f32), size: f32) -> Brush {
        Brush { pic: Pic::new(w, h), at, size }
    }
    fn to(&self, p: P) -> P {
        (self.at.0 + p.0 * self.size, self.at.1 + p.1 * self.size)
    }
    /// A filled oval with a darker edge.
    fn oval(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: u32) {
        let (cx, cy) = self.to((x, y));
        let (rx, ry) = (rx * self.size, ry * self.size);
        let edge = shade(c, 62);
        for j in floor(cy - ry)..=floor(cy + ry) + 1 {
            for i in floor(cx - rx)..=floor(cx + rx) + 1 {
                let (u, v) = (i as f32 + 0.5 - cx, j as f32 + 0.5 - cy);
                let d = (u / rx).hypot(v / ry);
                if d <= 1.0 {
                    let near = (1.0 - d) * rx.min(ry);
                    self.pic.over(i, j, if near < 0.9 && rx.min(ry) > 2.5 { edge } else { c });
                }
            }
        }
    }
    /// The same without an edge.
    fn blot(&mut self, x: f32, y: f32, rx: f32, ry: f32, c: u32) {
        let (cx, cy) = self.to((x, y));
        self.pic.ellipse(cx, cy, rx * self.size, ry * self.size, c);
    }
    fn stroke(&mut self, p: P, q: P, c: u32) {
        let (a, b) = (self.to(p), self.to(q));
        self.pic.line(a.0, a.1, b.0, b.1, c);
    }
    /// A stroke with some width to it.
    fn bar(&mut self, p: P, q: P, w: f32, c: u32) {
        let (dx, dy) = (q.0 - p.0, q.1 - p.1);
        let k = w / 2.0 / dx.hypot(dy).max(0.01);
        let (nx, ny) = (-dy * k, dx * k);
        self.shape(&[(p.0 + nx, p.1 + ny), (q.0 + nx, q.1 + ny), (q.0 - nx, q.1 - ny), (p.0 - nx, p.1 - ny)], c);
    }
    /// Any flat shape, with a darker edge.
    fn shape(&mut self, pts: &[P], c: u32) {
        let p: Vec<P> = pts.iter().map(|&p| self.to(p)).collect();
        let top = p.iter().fold(f32::MAX, |a, p| a.min(p.1));
        let foot = p.iter().fold(f32::MIN, |a, p| a.max(p.1));
        for j in floor(top).max(0)..=floor(foot).min(self.pic.h - 1) {
            let y = j as f32 + 0.5;
            let mut cuts: Vec<f32> = Vec::new();
            for i in 0..p.len() {
                let (a, b) = (p[i], p[(i + 1) % p.len()]);
                if (a.1 <= y) != (b.1 <= y) {
                    cuts.push(a.0 + (y - a.1) / (b.1 - a.1) * (b.0 - a.0));
                }
            }
            cuts.sort_by(f32::total_cmp);
            for pair in cuts.chunks_exact(2) {
                for i in floor(pair[0] + 0.5)..=floor(pair[1] - 0.5) {
                    self.pic.over(i, j, c);
                }
            }
        }
        for i in 0..p.len() {
            let (a, b) = (p[i], p[(i + 1) % p.len()]);
            self.pic.line(a.0, a.1, b.0, b.1, shade(c, 62));
        }
    }
    /// A hand round something: a palm, and fingers across it.
    fn fist(&mut self, x: f32, y: f32, c: u32) {
        self.oval(x, y, 4.6, 3.8, c);
        for i in 0..3 {
            let o = -2.0 + i as f32 * 2.0;
            self.stroke((x + o, y - 2.4), (x + o + 0.4, y + 1.6), shade(c, 70));
        }
    }
    /// Light from the upper left, and pencil in the shadows.
    fn light(mut self) -> (Pic, Pic) {
        let (cx, cy) = self.at;
        for y in 0..self.pic.h {
            for x in 0..self.pic.w {
                let c = self.pic.get(x, y);
                if c & 255 == 0 {
                    continue;
                }
                let far = ((x as f32 - cx) * 0.9 + (y as f32 - cy) * 0.35) / (self.size * 24.0);
                let hatch = far > 0.12 && (x + y) % 3 == 0;
                let k = 104 - (far.clamp(-0.2, 1.0) * 26.0) as i32 - if hatch { 13 } else { 0 };
                self.pic.set(x, y, shade(c, k));
            }
        }
        let edge = self.pic.outline(LEAD);
        (self.pic, edge)
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Dress {
    Plain,
    Carrying,
    Out,
}

struct Face {
    skin: u32,
    hair: u32,
    /// 0 open, 1 shut.
    lids: f32,
    look: P,
    /// Up at the inner end is worry, down is cross.
    brow: f32,
    /// How much further up one of them is than the other.
    wry: f32,
    /// Corners up or down; and how open.
    mouth: f32,
    gasp: f32,
    /// Lines: 0 none, 1 all of them.
    old: f32,
}

fn features(b: &mut Brush, f: &Face) {
    let line = shade(f.skin, 52);
    let warm = mix(f.skin, hex(0xc4584c), 0.3);
    b.oval(-9.8, 1.0, 2.0, 3.2, f.skin);
    b.oval(9.8, 1.0, 2.0, 3.2, f.skin);
    b.shape(
        &[(-9.6, -6.0), (-6.0, -12.0), (6.0, -12.0), (9.6, -6.0), (9.4, 4.0), (6.4, 10.0), (2.4, 13.0), (-2.4, 13.0), (-6.4, 10.0), (-9.4, 4.0)],
        f.skin,
    );
    b.blot(-6.0, 5.0, 2.3, 1.7, al(warm, 120));
    b.blot(6.0, 5.0, 2.3, 1.7, al(warm, 120));
    let ink = hex(0x241c28);
    for s in [-1.0, 1.0] {
        let x = s * 4.3;
        if f.lids > 0.9 {
            b.stroke((x - 2.4, 0.6), (x, 1.3), ink);
            b.stroke((x, 1.3), (x + 2.4, 0.6), ink);
        } else {
            let tall = 1.9 * (1.0 - f.lids * 0.75);
            b.blot(x, 0.6 + f.lids * 0.7, 2.6, tall, hex(0xf6f0e8));
            b.blot(x + f.look.0, 0.6 + f.lids * 0.7 + f.look.1, 1.25, tall.min(1.5), ink);
            b.stroke((x - 2.7, 0.5 - tall + f.lids), (x + 2.7, 0.5 - tall + f.lids), ink);
        }
        // Tired: under the eyes.
        b.stroke((x - 1.8, 3.4), (x + 1.2, 3.6), al(line, 110));
        let (inner, outer) = (x - s * 2.4, x + s * 2.8);
        let up = if s > 0.0 { f.wry } else { 0.0 };
        b.bar((outer, -3.4 - up), (inner, -3.6 - f.brow * 1.7 - up), 1.1, shade(f.hair, 72));
    }
    // One line for a nose, and the shadow beside it.
    b.stroke((0.6, 0.6), (1.8, 5.2), line);
    b.stroke((1.8, 5.2), (-0.6, 5.7), line);
    if f.gasp > 0.0 {
        b.blot(0.0, 9.0, 2.2, 1.0 + f.gasp * 1.6, hex(0x5a2428));
    } else {
        let y = 8.8;
        b.stroke((-3.0, y - f.mouth), (0.0, y), line);
        b.stroke((0.0, y), (3.0, y - f.mouth), line);
    }
    if f.old > 0.0 {
        let a = |k: f32| al(line, (k * f.old) as i32);
        b.stroke((-3.6, 6.4), (-5.0, 9.4), a(130.0));
        b.stroke((3.6, 6.4), (5.0, 9.4), a(130.0));
        b.stroke((-5.0, -7.6), (5.0, -7.9), a(90.0));
        b.stroke((-4.0, -9.4), (4.0, -9.6), a(60.0));
    }
}

/// Shoulders and chest: 40 across.
fn chest(b: &mut Brush, skin: u32, coat: u32, wide: f32) {
    b.shape(&[(-4.4, 9.0), (4.4, 9.0), (5.0, 19.0), (-5.0, 19.0)], shade(skin, 84));
    b.shape(&[(-5.0, 16.0), (5.0, 16.0), (wide - 3.0, 20.0), (wide, 27.0), (wide + 3.0, 92.0), (-wide - 3.0, 92.0), (-wide, 27.0), (3.0 - wide, 20.0)], coat);
}

/// Somebody, from the waist up. `hands` adds what they are carrying.
///
/// `Dress::Out` is a Friday in May: no winter coat, and no running.
fn sitter(b: &mut Brush, p: Person, dress: Dress) {
    let hands = dress == Dress::Carrying;
    let out = dress == Dress::Out;
    let c = hex;
    let face = |skin, hair| Face { skin: hex(skin), hair: hex(hair), lids: 0.15, look: (0.0, 0.0), brow: 0.0, wry: 0.0, mouth: 0.0, gasp: 0.0, old: 0.0 };
    match p {
        Person::Ellis | Person::Foreman => {
            let asleep = p == Person::Foreman;
            let f = Face {
                lids: if asleep { 1.0 } else { 0.4 },
                brow: if asleep { 0.0 } else { 0.7 },
                mouth: if asleep { -0.3 } else { 0.2 },
                ..face(if asleep { 0xd8b494 } else { 0xf0c8a0 }, 0x4a3530)
            };
            b.oval(0.0, -3.0, 12.0, 12.5, f.hair);
            if asleep {
                chest(b, f.skin, c(0x2c3a5e), 20.0);
                b.shape(&[(-6.0, 16.0), (0.0, 28.0), (6.0, 16.0)], c(0xd4d8e2));
                b.shape(&[(-1.6, 19.0), (1.6, 19.0), (2.4, 34.0), (0.0, 38.0), (-2.4, 34.0)], c(0x8a2c34));
                b.shape(&[(-21.0, 36.0), (21.0, 36.0), (21.4, 41.0), (-21.4, 41.0)], c(0xc8d858));
                b.shape(&[(10.0, 27.0), (17.0, 27.0), (17.0, 31.0), (10.0, 31.0)], c(0xe8e4d8));
            } else {
                chest(b, f.skin, JUMPER, 19.0);
                b.shape(&[(-6.0, 15.0), (6.0, 15.0), (7.0, 19.5), (-7.0, 19.5)], shade(JUMPER, 84));
                for i in -5..6 {
                    b.stroke((i as f32 * 3.4, 26.0), (i as f32 * 3.6, 60.0), al(shade(JUMPER, 70), 70));
                }
            }
            features(b, &f);
            // A fringe that wants cutting.
            b.shape(&[(-11.0, 0.0), (-11.5, -8.0), (-6.0, -14.0), (3.0, -15.5), (10.0, -11.0), (11.0, -1.0), (8.6, -6.0), (5.0, -5.4), (2.0, -8.0), (-2.0, -4.8), (-6.0, -6.6)], f.hair);
            b.stroke((-4.0, -12.0), (3.0, -13.0), mix(f.hair, c(0xffffff), 0.25));
            b.stroke((2.0, -15.0), (6.0, -18.0), f.hair);
            if hands && asleep {
                // The handle, and the hand on it, fast asleep.
                b.bar((-38.0, 58.0), (-16.0, 40.0), 5.0, c(0x9a94a0));
                b.oval(-39.0, 58.0, 9.0, 9.0, c(0x6a6470));
                b.bar((-20.0, 27.0), (-26.0, 38.0), 9.0, c(0x26334f));
                b.bar((-26.0, 38.0), (-19.0, 42.0), 8.0, c(0x26334f));
                b.oval(-15.0, 39.0, 6.0, 5.0, c(0xd84430));
                b.fist(-16.0, 37.0, c(0xb08a58));
                b.shape(&[(-23.0, 38.0), (-20.0, 34.0), (-17.0, 43.0), (-21.0, 45.0)], c(0x94703f));
            }
        }
        Person::Kofi => {
            let f = Face { lids: 0.3, brow: 0.3, mouth: 0.5, old: 1.0, ..face(0x7a4e36, 0xd8d4d0) };
            b.oval(0.0, 1.0, 11.4, 10.0, f.hair);
            chest(b, f.skin, c(0x5e6a44), 21.0);
            b.shape(&[(-5.0, 17.0), (0.0, 26.0), (5.0, 17.0)], c(0xc8b088));
            b.shape(&[(-20.0, 24.0), (-6.0, 17.0), (-2.0, 92.0), (-23.0, 92.0)], c(0x8a6a48));
            b.shape(&[(20.0, 24.0), (6.0, 17.0), (2.0, 92.0), (23.0, 92.0)], c(0x7e5f40));
            features(b, &f);
            // Moustache, and a day's beard. The cap.
            b.shape(&[(-4.6, 8.0), (0.0, 6.0), (4.6, 8.0), (3.0, 8.8), (-3.0, 8.8)], f.hair);
            for i in -6..7 {
                let x = i as f32 * 1.1;
                b.blot(x, 12.2 - x * x * 0.075 + (i & 1) as f32 * 0.7, 0.6, 0.6, al(f.hair, 64));
            }
            b.shape(&[(-12.0, -6.0), (-10.0, -13.5), (0.0, -16.0), (10.0, -13.5), (12.0, -6.0), (0.0, -8.0)], c(0x6a6250));
            b.shape(&[(-13.0, -5.0), (-10.0, -8.0), (0.0, -9.0), (10.0, -8.0), (13.0, -5.0), (0.0, -6.0)], c(0x4e4838));
            if hands {
                // The spade, the way you'd hold a rail on a tram.
                b.bar((27.0, 14.0), (27.0, 70.0), 3.4, c(0xb08858));
                b.bar((20.0, 13.0), (34.0, 13.0), 4.0, c(0xc89c68));
                b.bar((20.0, 28.0), (31.0, 46.0), 9.0, c(0x7e5f40));
                b.bar((-19.0, 28.0), (-16.0, 52.0), 9.0, c(0x8a6a48));
                b.bar((-16.0, 50.0), (20.0, 34.0), 8.0, c(0x8a6a48));
                b.fist(27.0, 41.0, f.skin);
                b.fist(26.0, 30.0, f.skin);
                // The key, on its label.
                b.stroke((23.0, 34.0), (17.0, 45.0), c(0xe8dcc0));
                b.shape(&[(11.0, 45.0), (20.0, 43.0), (22.0, 50.0), (13.0, 52.0)], PAPER);
                b.stroke((13.0, 48.0), (19.0, 46.6), INK);
            }
        }
        Person::Jo => {
            // Looking past you, at the doors.
            let f = if out {
                Face { lids: 0.25, brow: 0.2, mouth: -0.2, ..face(0xf2cdb0, 0xa8502e) }
            } else {
                Face { lids: 0.0, look: (1.1, -0.1), brow: 0.8, gasp: 0.7, ..face(0xf2cdb0, 0xa8502e) }
            };
            b.shape(&[(-9.0, -8.0), (-15.0, -4.0), (-19.0, 8.0), (-16.0, 14.0), (-12.0, 6.0), (-8.0, 2.0)], shade(f.hair, 84));
            b.oval(0.0, -2.0, 12.0, 12.5, f.hair);
            if out {
                // A denim jacket, and her arms crossed.
                chest(b, f.skin, c(0x5a7aa0), 18.0);
                b.shape(&[(-7.0, 17.0), (0.0, 30.0), (7.0, 17.0), (6.0, 92.0), (-6.0, 92.0)], c(0xe8dcc8));
                b.bar((-19.0, 30.0), (-14.0, 44.0), 9.0, c(0x5a7aa0));
                b.bar((19.0, 30.0), (14.0, 44.0), 9.0, c(0x4e6c90));
                b.bar((-16.0, 45.0), (12.0, 40.0), 8.0, c(0x5a7aa0));
                b.bar((16.0, 45.0), (-10.0, 43.0), 8.0, c(0x4e6c90));
                b.oval(-12.0, 42.0, 4.0, 3.4, f.skin);
            } else {
                chest(b, f.skin, c(0x9aa0b0), 18.0);
                b.shape(&[(-11.0, 19.0), (-6.0, 17.0), (0.0, 24.0), (6.0, 17.0), (11.0, 19.0), (13.0, 92.0), (-13.0, 92.0)], c(0x2f9c94));
                b.shape(&[(4.0, 30.0), (11.0, 30.0), (11.0, 35.0), (4.0, 35.0)], c(0xf4f0e8));
            }
            features(b, &f);
            b.shape(&[(-10.6, -1.0), (-11.0, -8.0), (-5.0, -14.0), (5.0, -14.0), (11.0, -8.0), (10.6, -1.0), (7.0, -8.0), (-2.0, -10.0), (-8.0, -6.0)], f.hair);
            b.stroke((-5.0, -11.6), (4.0, -12.4), mix(f.hair, c(0xffffff), 0.3));
            // Loose from running.
            b.stroke((8.0, -8.0), (13.0, 2.0), f.hair);
            b.stroke((-7.0, -8.0), (-10.0, 5.0), f.hair);
            if hands {
                // Both arms full: shopping, and a bag that's too small to be hers.
                b.bar((-17.0, 26.0), (-26.0, 46.0), 8.0, c(0x9aa0b0));
                b.shape(&[(-36.0, 48.0), (-20.0, 47.0), (-18.0, 72.0), (-39.0, 72.0)], c(0xe8e4d8));
                b.fist(-27.0, 47.0, f.skin);
                b.shape(&[(13.0, 38.0), (30.0, 36.0), (33.0, 58.0), (15.0, 60.0)], c(0xd8503c));
                b.shape(&[(16.0, 47.0), (30.0, 45.6), (31.0, 54.0), (17.0, 55.4)], c(0xb83c30));
                b.blot(23.0, 42.0, 2.4, 2.4, c(0xf4d870));
                b.bar((17.0, 26.0), (25.0, 38.0), 8.0, c(0x8a90a0));
                b.bar((25.0, 38.0), (10.0, 40.0), 7.0, c(0x9aa0b0));
                b.fist(7.0, 40.0, f.skin);
                // The ticket.
                b.shape(&[(-4.0, 32.0), (5.0, 34.0), (3.0, 42.0), (-6.0, 40.0)], c(0xf4e8c0));
                b.stroke((-2.0, 35.6), (3.0, 36.6), c(0xc05040));
                b.stroke((-3.0, 38.0), (1.6, 39.0), INK);
            }
        }
        Person::Ida => {
            // Fifty-nine, and quicker than you. She looks at you over her
            // glasses as if you'd said something nearly funny; on the page
            // she's reading, somebody has.
            let f = Face {
                lids: if hands { 0.6 } else { 0.2 },
                look: if hands { (0.0, 0.7) } else { (0.5, -0.3) },
                brow: -0.3,
                // One eyebrow is further up than the other. It usually is.
                wry: 1.5,
                mouth: 0.9,
                old: 0.35,
                ..face(0xeec4a6, 0x6e5a58)
            };
            // Cut to the jaw, and going grey from the front.
            b.shape(&[(-11.4, 6.0), (-13.4, -3.0), (-9.0, -14.0), (8.0, -14.6), (13.4, -4.0), (11.6, 6.0), (8.0, 8.0), (-8.0, 8.0)], shade(f.hair, 84));
            chest(b, f.skin, c(0x8c3450), 18.0);
            b.shape(&[(-7.0, 17.0), (0.0, 34.0), (7.0, 17.0), (6.0, 92.0), (-6.0, 92.0)], c(0x2c3048));
            for s in [-1.0, 1.0f32] {
                b.stroke((s * 7.4, 18.0), (s * 2.0, 34.0), c(0x5c2036));
            }
            // A scarf, knotted anyhow, the colour of a tram.
            b.shape(&[(-8.0, 14.6), (0.0, 18.6), (8.0, 14.6), (9.0, 19.6), (0.0, 25.0), (-9.0, 19.6)], c(0x2f9a8c));
            b.shape(&[(1.0, 22.0), (6.0, 21.0), (9.0, 34.0), (4.0, 35.0)], c(0x28877c));
            b.stroke((-6.0, 17.6), (0.0, 21.6), c(0xf0d890));
            b.stroke((0.0, 21.6), (6.0, 17.6), c(0xf0d890));
            features(b, &f);
            b.stroke((3.0, 7.9), (4.2, 7.0), shade(f.skin, 52));
            // Glasses, well down her nose.
            for s in [-1.0, 1.0f32] {
                let (x, y) = (s * 4.2, 3.2);
                for (p, q) in [((-3.0, -1.2), (3.0, -1.2)), ((3.0, -1.2), (2.4, 1.6)), ((2.4, 1.6), (-2.4, 1.6)), ((-2.4, 1.6), (-3.0, -1.2))] {
                    b.stroke((x + p.0, y + p.1), (x + q.0, y + q.1), c(0x7a2840));
                }
                b.stroke((s * 7.2, 2.0), (s * 9.8, 0.2), c(0x7a2840));
                b.blot(s * 10.4, 5.4, 1.0, 1.4, c(0xe8c860));
            }
            b.shape(&[(-11.4, 3.0), (-11.4, -8.0), (-6.0, -14.8), (5.0, -15.4), (11.4, -8.0), (11.4, 2.0), (9.0, -4.0), (4.0, -9.4), (-4.0, -7.0), (-8.6, -3.0)], f.hair);
            for (p, q) in [((4.0, -14.0), (-3.0, -7.8)), ((5.0, -13.8), (-1.0, -8.2)), ((5.6, -13.4), (1.0, -8.8)), ((6.4, -13.0), (10.4, -4.0)), ((-8.0, -11.0), (-10.4, -2.0))] {
                b.stroke(p, q, c(0xcac2c6));
            }
            if hands {
                // The book; the bus ticket; the letter by her hand.
                b.bar((-17.0, 27.0), (-22.0, 44.0), 8.0, c(0x8c3450));
                b.bar((17.0, 27.0), (22.0, 44.0), 8.0, c(0x7a2c46));
                b.shape(&[(-60.0, 54.0), (60.0, 54.0), (66.0, 70.0), (-66.0, 70.0)], c(0x9c6c40));
                b.shape(&[(-19.0, 52.0), (-17.0, 40.0), (0.0, 43.0), (17.0, 40.0), (19.0, 52.0), (0.0, 55.0)], c(0x3c5a4a));
                b.shape(&[(-17.0, 50.6), (-15.6, 38.6), (0.0, 42.0), (0.0, 53.4)], c(0xf4ecd8));
                b.shape(&[(17.0, 50.6), (15.6, 38.6), (0.0, 42.0), (0.0, 53.4)], c(0xe8dec8));
                for i in 0..4 {
                    let y = 42.6 + i as f32 * 2.4;
                    b.stroke((-13.6, y - 0.8), (-2.4, y + 1.4), al(INK, 110));
                    b.stroke((13.6, y - 0.8), (2.4, y + 1.4), al(INK, 110));
                }
                b.shape(&[(4.0, 38.0), (8.0, 37.4), (8.6, 48.0), (4.6, 48.6)], c(0xd8a848));
                b.fist(-18.0, 48.0, f.skin);
                b.fist(12.0, 46.0, f.skin);
                b.shape(&[(28.0, 56.0), (46.0, 55.0), (50.0, 64.0), (30.0, 65.0)], PAPER);
                for i in 0..3 {
                    b.stroke((31.0, 58.0 + i as f32 * 2.2), (45.0, 57.4 + i as f32 * 2.2), al(INK, 150));
                }
                // The lamp.
                b.bar((-42.0, 55.0), (-42.0, 30.0), 1.8, c(0xd8b060));
                b.oval(-42.0, 56.0, 7.0, 2.4, c(0xb89040));
                b.shape(&[(-52.0, 31.0), (-32.0, 31.0), (-36.0, 20.0), (-48.0, 20.0)], c(0x4aa868));
                b.shape(&[(-51.0, 30.6), (-33.0, 30.6), (-33.0, 33.0), (-51.0, 33.0)], c(0xfdf6d0));
            }
        }
        Person::Priya => {
            let f = Face { lids: 0.05, look: (-0.9, 0.2), brow: 0.6, gasp: 0.3, ..face(0xb07848, 0x1e1a26) };
            b.oval(0.0, -15.0, 6.0, 5.0, f.hair);
            b.oval(0.0, -2.6, 11.4, 12.0, f.hair);
            chest(b, f.skin, f.skin, 17.0);
            b.shape(&[(-9.0, 26.0), (-7.0, 20.0), (0.0, 27.0), (7.0, 20.0), (9.0, 26.0), (15.0, 92.0), (-15.0, 92.0)], c(0xd84a44));
            // The towel, and the whistle on its string.
            b.shape(&[(-6.0, 15.0), (-19.0, 20.0), (-24.0, 44.0), (-13.0, 46.0), (-9.0, 24.0)], c(0xe8eef0));
            b.shape(&[(6.0, 15.0), (19.0, 20.0), (24.0, 44.0), (13.0, 46.0), (9.0, 24.0)], c(0xd8e0e4));
            b.shape(&[(-23.0, 36.0), (-13.4, 38.0), (-13.6, 41.0), (-23.4, 39.0)], c(0x4ab0c0));
            b.shape(&[(23.0, 36.0), (13.4, 38.0), (13.6, 41.0), (23.4, 39.0)], c(0x4ab0c0));
            features(b, &f);
            b.shape(&[(-10.6, -2.0), (-9.0, -11.0), (0.0, -14.0), (9.0, -11.0), (10.6, -2.0), (6.0, -9.6), (-6.0, -9.6)], f.hair);
            // Wet through.
            b.stroke((-9.0, -3.0), (-9.6, 7.0), f.hair);
            b.stroke((9.0, -3.0), (10.0, 5.0), f.hair);
            b.stroke((-4.0, -12.0), (3.0, -12.4), c(0x5a6078));
            if hands {
                b.stroke((-6.0, 19.0), (0.0, 36.0), c(0x241c28));
                b.stroke((6.0, 19.0), (0.0, 36.0), c(0x241c28));
                b.oval(1.4, 38.0, 3.4, 2.8, c(0xd0d4dc));
                b.shape(&[(-5.0, 35.6), (0.0, 35.6), (0.0, 38.0), (-5.0, 38.0)], c(0xe0e4ec));
                // Four fingers up. Four, and me.
                b.bar((21.0, 40.0), (29.0, 30.0), 7.0, f.skin);
                b.oval(30.0, 24.0, 5.0, 5.4, f.skin);
                for i in 0..4 {
                    let x = 26.4 + i as f32 * 2.5;
                    b.bar((x, 21.0), (x - 0.8 + i as f32 * 0.5, 12.0 + (i == 0 || i == 3) as i32 as f32 * 1.6), 2.3, f.skin);
                }
                b.bar((26.4, 26.0), (31.0, 25.0), 2.2, shade(f.skin, 90));
            }
        }
        Person::Callum => {
            let f = Face { brow: if out { -0.2 } else { -0.8 }, mouth: if out { 0.0 } else { -0.7 }, lids: 0.05, ..face(0xf4d0b4, 0xa8502e) };
            b.oval(0.0, if out { -2.4 } else { 0.0 }, 11.4, if out { 11.6 } else { 10.6 }, f.hair);
            chest(b, f.skin, if out { c(0x3e6a58) } else { c(0xc8443c) }, 15.0);
            if out {
                // A school jumper, with the collar one side in and one side out.
                b.shape(&[(-6.0, 15.0), (0.0, 23.0), (6.0, 15.0), (3.0, 14.0), (-3.0, 14.0)], c(0xf0f0f0));
                b.shape(&[(6.0, 15.0), (10.0, 20.0), (3.0, 22.0)], c(0xf0f0f0));
                b.blot(8.0, 31.0, 2.6, 2.6, c(0xe8c860));
            } else {
                b.stroke((0.0, 19.0), (0.0, 64.0), c(0x7a2420));
                b.shape(&[(-9.0, 14.0), (9.0, 14.0), (10.0, 20.0), (-10.0, 20.0)], c(0x3e6ab8));
                b.shape(&[(3.0, 19.0), (8.0, 19.0), (9.0, 32.0), (4.0, 32.0)], c(0x35599c));
            }
            features(b, &f);
            for i in 0..3 {
                b.blot(-5.4 + i as f32 * 1.6, 4.0 + (i % 2) as f32, 0.5, 0.5, c(0xc08058));
                b.blot(3.0 + i as f32 * 1.6, 4.6 - (i % 2) as f32, 0.5, 0.5, c(0xc08058));
            }
            if out {
                b.shape(&[(-11.0, 0.0), (-11.4, -8.0), (-5.0, -14.0), (5.0, -14.6), (11.0, -8.0), (11.0, 0.0), (8.0, -6.4), (4.0, -5.0), (0.0, -7.0), (-5.0, -5.4), (-8.4, -6.0)], f.hair);
                b.stroke((-2.0, -14.0), (-5.0, -18.0), f.hair);
                b.stroke((-1.0, -14.0), (-2.0, -18.6), f.hair);
            } else {
                b.oval(0.0, -17.6, 4.0, 3.6, c(0xf0ece0));
                b.shape(&[(-11.0, -4.0), (-10.0, -12.0), (-4.0, -16.0), (4.0, -16.0), (10.0, -12.0), (11.0, -4.0)], c(0x3e6ab8));
                b.shape(&[(-12.0, -3.4), (-11.4, -8.0), (11.4, -8.0), (12.0, -3.4)], c(0xf0ece0));
            }
            if hands {
                // The sledge, up on its end, taller than it needs to be.
                b.shape(&[(24.0, 92.0), (24.0, 12.0), (28.0, 5.0), (40.0, 5.0), (44.0, 12.0), (44.0, 92.0)], c(0xe87838));
                b.shape(&[(28.0, 92.0), (28.0, 16.0), (40.0, 16.0), (40.0, 92.0)], c(0xd06428));
                b.bar((-14.0, 27.0), (-18.0, 46.0), 8.0, c(0xc8443c));
                b.bar((14.0, 27.0), (23.0, 38.0), 8.0, c(0xb03a34));
                b.fist(25.0, 38.0, c(0x3e6ab8));
                b.fist(-17.0, 49.0, f.skin);
                // The rope, held out.
                b.stroke((33.0, 12.0), (12.0, 30.0), c(0xe8e0d0));
                b.stroke((12.0, 30.0), (-6.0, 44.0), c(0xe8e0d0));
                b.stroke((-6.0, 44.0), (-17.0, 49.0), c(0xe8e0d0));
                b.stroke((-17.0, 52.0), (-24.0, 62.0), c(0xe8e0d0));
            }
        }
    }
}

pub const FACE_W: i32 = 46;
pub const FACE_H: i32 = 46;

/// What stands for somebody only ever heard: a telephone, a door.
fn heard(who: crate::script::Who) -> Pic {
    let mut b = Brush::new(FACE_W, FACE_H, (23.0, 23.0), 1.0);
    if who == crate::script::Who::Adeyemi {
        // 4B, shut. A light under it, and somebody standing there.
        b.shape(&[(-15.0, -22.0), (15.0, -22.0), (15.0, 23.0), (-15.0, 23.0)], hex(0x4a6a5a));
        b.shape(&[(-11.0, -17.0), (11.0, -17.0), (11.0, -1.0), (-11.0, -1.0)], hex(0x3e5c4e));
        b.shape(&[(-11.0, 4.0), (11.0, 4.0), (11.0, 16.0), (-11.0, 16.0)], hex(0x3e5c4e));
        b.oval(0.0, -9.0, 3.0, 3.0, hex(0xe8c870));
        b.blot(0.0, -9.0, 1.4, 1.4, hex(0x1c1820));
        b.blot(12.4, 1.6, 1.6, 1.6, hex(0xe8c870));
        b.shape(&[(-14.0, 20.0), (14.0, 20.0), (14.0, 22.4), (-14.0, 22.4)], hex(0xffe8a0));
        b.shape(&[(-6.0, 20.0), (-2.0, 20.0), (-2.0, 22.4), (-6.0, 22.4)], hex(0x3a3028));
        b.shape(&[(2.0, 20.0), (6.0, 20.0), (6.0, 22.4), (2.0, 22.4)], hex(0x3a3028));
    } else if who == crate::script::Who::Coroner {
        let f = Face { skin: hex(0xc89a78), hair: hex(0x8a8688), lids: 0.35, look: (0.0, 0.0), brow: 0.2, wry: 0.0, mouth: 0.15, gasp: 0.0, old: 0.7 };
        b.oval(0.0, -2.0, 12.0, 12.0, f.hair);
        chest(&mut b, f.skin, hex(0x4a4a58), 19.0);
        b.shape(&[(-5.0, 15.0), (0.0, 26.0), (5.0, 15.0)], hex(0xe8e4d8));
        features(&mut b, &f);
        b.shape(&[(-11.0, 0.0), (-11.0, -9.0), (-2.0, -14.5), (9.0, -11.5), (11.0, -1.0), (7.0, -7.0), (-3.0, -8.5), (-8.0, -5.0)], f.hair);
        // Glasses, on their way down.
        for x in [-4.4, 4.4] {
            b.stroke((x - 3.0, 0.4), (x + 3.0, 0.4), hex(0x2a2430));
            b.stroke((x - 3.0, 3.6), (x + 3.0, 3.6), hex(0x2a2430));
            b.stroke((x - 3.0, 0.4), (x - 3.0, 3.6), hex(0x2a2430));
            b.stroke((x + 3.0, 0.4), (x + 3.0, 3.6), hex(0x2a2430));
        }
    } else {
        let c = if who == crate::script::Who::Joan { hex(0x5a6a94) } else { hex(0x5aa89c) };
        b.bar((-11.0, 7.0), (9.0, -9.0), 6.5, c);
        b.oval(-13.0, 7.0, 7.5, 6.5, c);
        b.oval(10.0, -11.0, 7.5, 6.5, c);
        for i in 0..3 {
            for j in 0..2 {
                b.blot(-15.0 + i as f32 * 2.4, 6.0 + j as f32 * 2.6, 0.7, 0.7, hex(0x1c1820));
                b.blot(8.0 + i as f32 * 2.4, -12.0 + j as f32 * 2.6, 0.7, 0.7, hex(0x1c1820));
            }
        }
        // The lead, in coils.
        let mut last = (-15.0, 13.0);
        for i in 1..34 {
            let a = i as f32 * 0.9;
            let p = (-15.0 + i as f32 * 0.95 + 2.2 * math::cos(a), 17.0 + 2.6 * math::sin(a));
            b.stroke(last, p, shade(c, 76));
            last = p;
        }
    }
    b.light().0
}

/// A small face for the text box, painted the first time.
pub fn face(who: crate::script::Who) -> Option<&'static Pic> {
    use crate::script::Who;
    static mut FACES: [Option<Pic>; 12] = [const { None }; 12];
    if matches!(who, Who::None | Who::Paper) {
        return None;
    }
    // SAFETY: as in `people.rs`: one thread, and no picture is painted twice.
    #[allow(static_mut_refs)]
    let slot = unsafe { &mut (*core::ptr::addr_of_mut!(FACES))[who as usize] };
    Some(slot.get_or_insert_with(|| {
        let p = match who {
            Who::Ellis => Person::Ellis,
            Who::Jo => Person::Jo,
            Who::Callum => Person::Callum,
            Who::Kofi => Person::Kofi,
            Who::Priya => Person::Priya,
            Who::Ida => Person::Ida,
            _ => return heard(who),
        };
        let mut b = Brush::new(FACE_W, FACE_H, (23.0, 22.0), 1.1);
        sitter(&mut b, p, Dress::Plain);
        b.light().0
    }))
}

pub const HALF_W: i32 = 240;
pub const HALF_H: i32 = 132;

/// Somebody half-length with their hands full, and their pencil edge. Only
/// the last one asked for is kept: they are big, and you meet them one a dream.
pub fn half_length(p: Person) -> &'static (Pic, Pic) {
    static mut LAST: Option<(Person, (Pic, Pic))> = None;
    // SAFETY: as above.
    #[allow(static_mut_refs)]
    let last = unsafe { &mut *core::ptr::addr_of_mut!(LAST) };
    if last.as_ref().is_none_or(|l| l.0 != p) {
        let mut b = Brush::new(HALF_W, HALF_H, (120.0, 40.0), 1.8);
        sitter(&mut b, p, Dress::Carrying);
        *last = Some((p, b.light()));
    }
    &last.as_ref().unwrap().1
}

/// Jo or Callum at the door, in May. Painted once, for one scene.
pub fn visitor(p: Person) -> &'static (Pic, Pic) {
    static mut TWO: [Option<(Pic, Pic)>; 2] = [const { None }; 2];
    // SAFETY: as above.
    #[allow(static_mut_refs)]
    let slot = unsafe { &mut (*core::ptr::addr_of_mut!(TWO))[(p == Person::Callum) as usize] };
    slot.get_or_insert_with(|| {
        // He's ten: a smaller size of person, and lower down.
        let size = if p == Person::Callum { 1.55 } else { 1.85 };
        let mut b = Brush::new(100, H, (50.0, 44.0), size);
        sitter(&mut b, p, Dress::Out);
        b.light()
    })
}

/// Ellis from behind, all of them, at doors and on stairs.
pub fn from_behind(sitting: bool) -> &'static (Pic, Pic) {
    static mut TWO: [Option<(Pic, Pic)>; 2] = [const { None }; 2];
    // SAFETY: as above.
    #[allow(static_mut_refs)]
    let slot = unsafe { &mut (*core::ptr::addr_of_mut!(TWO))[sitting as usize] };
    slot.get_or_insert_with(|| {
        let mut b = Brush::new(80, 100, (40.0, 20.0), 1.05);
        let c = hex;
        let (hair, skin, blue) = (c(0x4a3530), c(0xf0c8a0), c(0x56607c));
        if sitting {
            // On the top step: a back, and knees either side of it.
            b.shape(&[(-19.0, 52.0), (-14.0, 42.0), (14.0, 42.0), (19.0, 52.0), (17.0, 60.0), (-17.0, 60.0)], blue);
        } else {
            b.shape(&[(-12.0, 44.0), (-1.0, 44.0), (-2.0, 72.0), (-10.0, 72.0)], blue);
            b.shape(&[(1.0, 44.0), (12.0, 44.0), (10.0, 72.0), (2.0, 72.0)], shade(blue, 90));
            b.shape(&[(-11.0, 71.0), (-1.4, 71.0), (-1.4, 75.0), (-12.0, 75.0)], c(0x33303c));
            b.shape(&[(1.4, 71.0), (11.0, 71.0), (12.0, 75.0), (1.4, 75.0)], c(0x33303c));
        }
        b.shape(&[(-4.0, 9.0), (4.0, 9.0), (5.0, 17.0), (-5.0, 17.0)], shade(skin, 88));
        // Arms: down, or round the knees.
        for s in [-1.0, 1.0f32] {
            if sitting {
                b.bar((s * 14.0, 21.0), (s * 19.0, 42.0), 8.0, shade(JUMPER, 88));
            } else {
                b.bar((s * 14.0, 21.0), (s * 17.0, 41.0), 7.4, shade(JUMPER, 88));
                b.oval(s * 17.4, 44.0, 3.4, 3.6, skin);
            }
        }
        b.shape(&[(-5.0, 15.6), (5.0, 15.6), (14.0, 19.0), (15.0, 28.0), (14.0, 48.0), (-14.0, 48.0), (-15.0, 28.0), (-14.0, 19.0)], JUMPER);
        b.shape(&[(-14.0, 44.6), (14.0, 44.6), (14.0, 48.0), (-14.0, 48.0)], shade(JUMPER, 84));
        for i in -3..4 {
            b.stroke((i as f32 * 3.6, 24.0), (i as f32 * 3.8, 43.0), al(shade(JUMPER, 70), 70));
        }
        b.oval(-10.4, 1.4, 1.8, 3.0, skin);
        b.oval(10.4, 1.4, 1.8, 3.0, skin);
        b.shape(&[(-10.6, 4.0), (-11.4, -6.0), (-6.0, -13.0), (2.0, -14.6), (9.0, -11.0), (11.4, -4.0), (10.6, 5.0), (6.0, 11.0), (2.0, 9.6), (-1.0, 12.0), (-5.0, 10.0)], hair);
        b.stroke((1.0, -14.0), (5.0, -18.0), hair);
        b.stroke((2.0, -14.0), (7.0, -16.0), hair);
        b.stroke((-5.0, -9.0), (2.0, -10.6), mix(hair, c(0xffffff), 0.25));
        b.stroke((-3.0, -4.0), (-5.0, 6.0), shade(hair, 74));
        b.stroke((3.0, -5.0), (4.0, 7.0), shade(hair, 74));
        b.light()
    })
}
