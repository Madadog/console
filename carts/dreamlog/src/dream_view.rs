//! The dreams and the stairwell, drawn.
//!
//! Each frame goes: the ground, what words have made of it, whatever stands on
//! it in order of depth, smoke; then the light, multiplied over all of that;
//! then the pencil, which light doesn't touch; then what shines.

mod ground;
mod hilltop;
mod meeting;
mod presence;
mod props;
mod things;

pub use meeting::draw_meeting;
pub use things::small;

use crate::art::*;
use crate::maps::{self, Prop};
use crate::script::{PLACES, PRESENCES};
use crate::words::*;
use crate::world::*;
use ground::Stage;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

/// What the thing in the dream looks like just now.
#[derive(Clone, Copy, Debug)]
pub struct ItLook {
    pub body: Body,
    pub manner: Manner,
    /// 0 unaware of you, 1 after you.
    pub alert: f32,
    /// It is up to its knees in water.
    pub wading: bool,
}

/// Everything about a dream that shows.
pub struct DreamLook<'a> {
    /// 0 the stairwell, 1-6 the dreams.
    pub place: usize,
    pub map: &'a Map,
    pub page: Page,
    pub ellis: Body,
    /// 0 to 1.
    pub breath: f32,
    /// It can't see you: held still in shadow, or in smoke.
    pub unseen: bool,
    pub it: Option<ItLook>,
    /// Lamps that have been lit, by number, and the last one.
    pub lit: u32,
    pub last_lamp: Option<u8>,
    /// Bit i: `map.things[i]` has been taken.
    pub taken: u32,
    /// How far open the doors of plates 1-4 are, 0 to 1.
    pub doors: [f32; 4],
    /// The `H` doors it has opened.
    pub its_doors: &'a [(i32, i32)],
    /// Stairwell: how many of its doors are there (1-6).
    pub ways: u8,
}

struct Part {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: i32,
    c: u32,
}

struct Ripple {
    x: f32,
    y: f32,
    reach: f32,
    age: i32,
}

/// A tile being redrawn: what it was, and when its turn comes.
struct Fresh {
    x: i32,
    y: i32,
    was: Option<Matter>,
    /// Counts up to 0, then through the redrawing.
    age: i32,
    burnt: bool,
}
/// When a tile has been rubbed out, pencilled in, and coloured.
const RUB: i32 = 9;
const SKETCH: i32 = 24;
const COLOUR: i32 = 40;

struct Track {
    x: f32,
    y: f32,
    side: bool,
    up: bool,
    age: i32,
    big: bool,
}

/// Things that move and fade and don't matter to the rules. `game.rs` tells
/// it what happened; it does the rest.
#[derive(Default)]
pub struct Fx {
    /// Pixels, for the camera. Dies away on its own.
    pub shake: f32,
    parts: Vec<Part>,
    ripples: Vec<Ripple>,
    fresh: Vec<Fresh>,
    tracks: Vec<Track>,
    last_step: f32,
    its_step: f32,
    /// Frames since you moved: the stairwell's light is on a timer.
    still: i32,
    torn: i32,
}

impl Fx {
    /// Once a frame. `look` is for tracks in snow, wind, sparks and the like.
    pub fn update(&mut self, look: &DreamLook) {
        let e = &look.ellis;
        self.still = if e.step != self.last_step { 0 } else { self.still + 1 };
        self.shake *= 0.86;
        self.torn = (self.torn - 1).max(0);
        // Footprints, every nine pixels, in what would keep them.
        let tracks = &mut self.tracks;
        let mut print = |b: &Body, last: &mut f32, big: bool| {
            let n = (b.step / 9.0) as i32;
            if n != (*last / 9.0) as i32 {
                let (x, y) = (floor(b.x / TS), floor(b.y / TS));
                if look.map.ground(x, y) == Ground::Made(Matter::Snow) {
                    let up = matches!(b.facing, Facing::Up | Facing::Down);
                    tracks.push(Track { x: b.x, y: b.y, side: n % 2 == 0, up, age: 0, big });
                }
            }
            *last = b.step;
        };
        print(e, &mut self.last_step, false);
        if let Some(it) = &look.it {
            print(&it.body, &mut self.its_step, true);
        }
        self.tracks.iter_mut().for_each(|t| t.age += 1);
        if self.tracks.len() > 220 {
            self.tracks.remove(0);
        }
        for f in &mut self.fresh {
            f.age += 1;
            if f.burnt && f.age == 6 {
                for i in 0..3 {
                    let r = chance(f.x * 7 + i, f.y);
                    self.parts.push(Part {
                        x: f.x as f32 * TS + 2.0 + r * 12.0,
                        y: f.y as f32 * TS + 8.0,
                        vx: (r - 0.5) * 0.5,
                        vy: -0.6 - r * 0.6,
                        life: 26 + (r * 24.0) as i32,
                        c: if i == 0 { hex(0xffd070) } else { hex(0xff7a30) },
                    });
                }
            }
        }
        self.fresh.retain(|f| f.age < COLOUR);
        self.ripples.iter_mut().for_each(|r| r.age += 1);
        self.ripples.retain(|r| r.age < 40);
        for p in &mut self.parts {
            p.x += p.vx;
            p.y += p.vy;
            p.vx *= 0.96;
            p.vy *= 0.96;
            p.life -= 1;
        }
        self.parts.retain(|p| p.life > 0);
    }
    /// A new dream: forget everything.
    pub fn clear(&mut self) {
        *self = Fx::default();
    }
    /// Call after rewriting or reacting. `before` is `map.made` as it was,
    /// `from` where the change starts, in pixels, `reacted` what
    /// `Map::react` returned. The ground redraws itself outward from there.
    pub fn redraw(&mut self, before: &[Option<Matter>], map: &Map, from: (f32, f32), reacted: &[(i32, i32)]) {
        for y in 0..map.h {
            for x in 0..map.w {
                let i = (y * map.w + x) as usize;
                if before.get(i) == Some(&map.made[i]) {
                    continue;
                }
                let d = (x as f32 * TS + 8.0 - from.0).hypot(y as f32 * TS + 8.0 - from.1);
                let mut wait = (d / 7.0) as i32 + (hash(x, y) % 5) as i32;
                // What one kind does to the other comes after, tile by tile.
                let n = reacted.iter().position(|&p| p == (x, y));
                if let Some(n) = n {
                    wait += 20 + (n as i32 / 2).min(120);
                }
                let was = before.get(i).copied().flatten();
                self.fresh.retain(|f| (f.x, f.y) != (x, y));
                self.fresh.push(Fresh { x, y, was, age: -wait, burnt: n.is_some() && map.made[i].is_none() });
            }
        }
    }
    /// A noise, as a ring: how far it carries, in pixels.
    pub fn ripple(&mut self, x: f32, y: f32, reach: f32) {
        self.ripples.push(Ripple { x, y, reach, age: 0 });
    }
    /// Something picked up, a lamp lit: a small bright scatter.
    pub fn spark(&mut self, x: f32, y: f32) {
        for i in 0..12 {
            let a = i as f32 * core::f32::consts::FRAC_PI_6 + rnd() * 0.4;
            let v = 0.5 + rnd() * 1.1;
            let life = 18 + rnd_range(0, 16);
            self.parts.push(Part { x, y, vx: cos(a) * v, vy: sin(a) * v - 0.4, life, c: hex(0xfff0c0) });
        }
    }
    /// It reached you. The page tears.
    pub fn caught(&mut self) {
        self.shake = 7.0;
        self.torn = 40;
    }
}

static mut STAGE: Option<Stage> = None;

#[allow(static_mut_refs)]
fn stage(place: usize) -> &'static mut Stage {
    // SAFETY: a cart is one thread, and each frame lets go of it.
    let s = unsafe { &mut *core::ptr::addr_of_mut!(STAGE) };
    if s.as_ref().is_none_or(|g| g.place() != place) {
        *s = Some(Stage::new(place));
    }
    s.as_mut().unwrap()
}

/// Something standing up, for drawing in order of depth.
#[derive(Clone, Copy)]
enum Upright {
    Prop(usize),
    Thing(usize),
    Solid(i32, i32),
    Ellis,
    It,
}

/// `cam` is the top left of the screen, in pixels.
pub fn draw(look: &DreamLook, fx: &Fx, cam: (i32, i32), t: u32) {
    let g = stage(look.place);
    let jolt = |k: i32| {
        let r = (hash(t as i32, k) % 100) as f32 / 50.0 - 1.0;
        if fx.shake > 0.5 { (r * fx.shake) as i32 } else { 0 }
    };
    let cam = (cam.0 + jolt(1), cam.1 + jolt(2));
    let m = look.map;
    let on_screen = |x: i32, y: i32, w: i32, h: i32| {
        x + w > cam.0 - 24 && x < cam.0 + W + 24 && y + h > cam.1 - 24 && y < cam.1 + H + 40
    };

    cls(NIGHT);
    // The page this is all drawn on: ruled, as the log is.
    for i in 0..13 {
        let y = i * 16 - cam.1.rem_euclid(16) + 15;
        line(0, y, W, y, al(hex(0x5a6a9a), 26));
    }
    camera(cam.0, cam.1);
    g.draw_place(m, cam);
    hilltop::draw(look, cam, t);
    let fresh = |x: i32, y: i32| fx.fresh.iter().any(|f| f.x == x && f.y == y);
    g.draw_made(m, cam, t, &fresh);
    for f in &fx.fresh {
        if !on_screen(f.x * 16, f.y * 16, 16, 16) {
            continue;
        }
        if let (Some(was), true) = (f.was, f.age < RUB) {
            g.draw_one(was, f.x, f.y, t, 255 - f.age.max(0) * 255 / RUB);
        }
        if let (Ground::Made(now), true) = (m.ground(f.x, f.y), f.age >= SKETCH) {
            g.draw_one(now, f.x, f.y, t, (f.age - SKETCH) * 255 / (COLOUR - SKETCH));
        }
    }
    for k in &fx.tracks {
        let (dx, dy) = if k.up { (if k.side { 3 } else { -3 }, 0) } else { (0, if k.side { 1 } else { -2 }) };
        let (x, y) = (k.x as i32 + dx, k.y as i32 + dy);
        let c = al(if k.big { hex(0x4a5878) } else { hex(0x7088b0) }, 170 - k.age / 6);
        let (w, h) = if k.up { (2, 3) } else { (3, 2) };
        rectfill(x - 1, y - 1, w, h, c);
    }
    things::flat(look, cam, Pass::Colour, t);
    if look.place == 0 {
        things::ways(look, Pass::Colour, t);
    }

    // What stands up, nearest last.
    let mut order: Vec<(i32, Upright)> = Vec::new();
    let props = maps::PROPS[look.place];
    for (i, p) in props.iter().enumerate() {
        if on_screen(p.1 * 16, p.2 * 16 - 32, p.3 * 16, p.4 * 16 + 32) {
            let low = matches!(p.0, Prop::Mould | Prop::Board);
            order.push((if low { i32::MIN } else { (p.2 + p.4) * 16 - 2 }, Upright::Prop(i)));
        }
    }
    for (i, th) in m.things.iter().enumerate() {
        if on_screen(th.x * 16, th.y * 16 - 16, 16, 32) && look.taken & (1 << i) == 0 {
            order.push((th.y * 16 + 12, Upright::Thing(i)));
        }
    }
    let part_of_one =
        |x: i32, y: i32| props.iter().any(|p| (p.1..p.1 + p.3).contains(&x) && (p.2..p.2 + p.4).contains(&y));
    for y in cam.1.div_euclid(16)..cam.1.div_euclid(16) + 13 {
        for x in cam.0.div_euclid(16)..cam.0.div_euclid(16) + 21 {
            if m.tile(x, y) == Tile::Solid && !part_of_one(x, y) {
                order.push((y * 16 + 14, Upright::Solid(x, y)));
            }
        }
    }
    order.push((look.ellis.y as i32, Upright::Ellis));
    if let Some(it) = &look.it {
        order.push((it.body.y as i32, Upright::It));
    }
    order.sort_by_key(|o| o.0);
    let uprights = |pass: Pass| {
        for (_, u) in &order {
            match *u {
                Upright::Prop(i) => props::prop(look, i, pass, t),
                Upright::Thing(i) => things::thing(look, i, pass, t),
                Upright::Solid(x, y) => props::solid(look.place, x, y, pass, t),
                Upright::Ellis => {
                    let a = if look.unseen && pass == Pass::Colour { 110 } else { 255 };
                    draw_person(Person::Ellis, &look.ellis, pass, a, t)
                }
                Upright::It => {
                    if let Some(it) = &look.it {
                        presence::draw(look, it, pass, t);
                    }
                }
            }
        }
    };
    uprights(Pass::Colour);
    g.draw_smoke(m, cam, t, (look.ellis.x, look.ellis.y - 8.0));

    light(look, fx, cam, t);

    camera(cam.0, cam.1);
    // You again, half as strong, over the dark: the jumper can always be found.
    if !look.unseen {
        draw_person(Person::Ellis, &look.ellis, Pass::Colour, 105, t);
    }
    g.draw_pencil(m, cam);
    g.draw_curls(m, cam, t, (look.ellis.x, look.ellis.y - 8.0));
    things::flat(look, cam, Pass::Pencil, t);
    if look.place == 0 {
        things::ways(look, Pass::Pencil, t);
    }
    uprights(Pass::Pencil);
    for f in &fx.fresh {
        if on_screen(f.x * 16, f.y * 16, 16, 16) && (0..COLOUR).contains(&f.age) {
            sketch(f);
        }
    }
    if look.place == 6 {
        hilltop::below(look, cam, t);
    }
    shine(look, fx, cam, t);
    weather(look, cam, t);
    camera(0, 0);
    if fx.torn > 0 {
        tear(fx.torn);
    }
}

/// A tile while it is being rewritten: rubbed, then drawn, then coloured.
fn sketch(f: &Fresh) {
    let (x, y) = (f.x * 16, f.y * 16);
    if f.age < RUB {
        // Rubber going back and forth.
        let k = f.age * 16 / RUB;
        for i in 0..4 {
            line(x, y + i * 4 + 1, x + k, y + i * 4 + 3, al(hex(0xe8dcd0), 70));
        }
        return;
    }
    // Strokes go in one at a time and stay until the colour has covered them.
    let done = ((f.age - RUB) * 8 / (SKETCH - RUB)).min(8);
    let a = if f.age > SKETCH { 170 * (COLOUR - f.age) / (COLOUR - SKETCH) } else { 170 };
    for i in 0..done {
        // Across the tile at a slant: from the left and bottom, to the top and right.
        let o = i * 4 + (hash(f.x + i, f.y) % 2) as i32;
        let (x0, y0) = if o < 16 { (x, y + o) } else { (x + o - 15, y + 15) };
        let (x1, y1) = if o < 16 { (x + o, y) } else { (x + 15, y + o - 15) };
        line(x0, y0, x1, y1, al(LEAD, a));
    }
}

// ------------------------------------------------------------------ the light

/// Works out how light it is, and lays that over the picture.
fn light(look: &DreamLook, fx: &Fx, cam: (i32, i32), t: u32) {
    let m = look.map;
    let ember = 0.95 + 0.12 * sin(t as f32 * 0.07);
    let mut give = Light::new(cam, |x, y| match m.ground(x, y) {
        Ground::Wall | Ground::None => 0.55,
        Ground::Made(Matter::Bramble) => 0.68,
        Ground::Made(Matter::Smoke) => 0.7,
        Ground::Made(Matter::Snow) => 0.86,
        Ground::Made(Matter::Ember) => 0.8,
        _ => 0.82,
    });
    let (x0, y0) = (cam.0.div_euclid(16) - 1, cam.1.div_euclid(16) - 1);
    for y in y0..y0 + 15 {
        for x in x0..x0 + 24 {
            // Every other tile of it: their light runs together.
            if (x + y) % 2 == 0 && m.ground(x, y) == Ground::Made(Matter::Ember) {
                give.lamp(x as f32 * TS + 8.0, y as f32 * TS + 8.0, hex(0xff6420), 1.2 * ember);
            }
        }
    }
    let mut lamp = |x: f32, y: f32, c: u32, k: f32| give.lamp(x, y, c, k);
    let accent = ACCENT[look.place];
    let warm = mix(accent, hex(0xffffff), 0.62);
    for (i, th) in m.things.iter().enumerate() {
        let (x, y) = (th.x as f32 * TS + 8.0, th.y as f32 * TS + 6.0);
        if look.taken & (1 << i) != 0 {
            continue;
        }
        match th.kind {
            Kind::Lamp(n) if look.lit & (1 << n) != 0 => {
                let flick = 1.0 + 0.05 * sin(t as f32 * 0.21 + n as f32) + 0.03 * sin(t as f32 * 0.57);
                lamp(x, y, warm, 1.75 * flick);
            }
            Kind::Lamp(_) => lamp(x, y, warm, 0.6),
            Kind::Word(_) => lamp(x, y, accent, 0.8 + 0.12 * sin(t as f32 * 0.05)),
            Kind::Keepsake => lamp(x, y, hex(0xffe8b0), 0.75),
            Kind::Form => lamp(x, y, hex(0xffffff), 0.8),
            // The window, and what falls out of it on to the snow.
            Kind::Sign(1) if look.place == 6 => {
                lamp(x, y - 14.0, hex(0xffd890), 2.0);
                lamp(x, y + 14.0, hex(0xffc070), 1.5);
            }
            Kind::End => lamp(x, y, warm, if look.place == 3 { 1.5 } else { 0.8 }),
            _ => {}
        }
    }
    props::lights(look, &mut lamp, t);
    hilltop::lights(look, cam, &mut lamp);
    // You: enough to see your own hands by. Less, holding still in the dark.
    lamp(look.ellis.x, look.ellis.y - 6.0, hex(0xffe6bc), if look.unseen { 0.4 } else { 0.95 });
    if let Some(it) = &look.it {
        if it.alert > 0.1 {
            lamp(it.body.x, it.body.y - 8.0, accent, 0.7 * it.alert);
        } else if !it.manner.hunts() {
            lamp(it.body.x, it.body.y - 8.0, warm, 0.9);
        }
    }
    let mut dusk = ground::paint_of(look.place).dusk;
    if look.place == 0 {
        // The timer light: it goes off if nobody moves.
        let on = 1.0 - ease((fx.still - 260) as f32 / 14.0);
        let buzz = if fx.still > 240 && fx.still / 3 % 2 == 0 { 0.7 } else { 1.0 };
        dusk = mix(hex(0x1a1826), hex(0xa09a92), on * buzz);
    }
    give.lay(cam, dusk);
}

/// What gives light is drawn again, brighter: lamps, sparks, noises, breath.
fn shine(look: &DreamLook, fx: &Fx, cam: (i32, i32), t: u32) {
    things::shine(look, t);
    for r in &fx.ripples {
        let k = r.age as f32 / 40.0;
        let reach = (r.reach * ease(k * 1.15)) as i32;
        let far = r.reach > 40.0;
        let a = ((1.0 - k) * if far { 105.0 } else { 40.0 }) as i32;
        circ(r.x as i32, r.y as i32, reach, al(LEAD, a));
        if far && reach > 3 {
            circ(r.x as i32, r.y as i32, reach - 3, al(LEAD, a / 2));
        }
    }
    let mut dots: Vec<Point> =
        fx.parts.iter().map(|p| Point { x: p.x as i32, y: p.y as i32, c: al(p.c, p.life * 14) }).collect();
    // Embers throw sparks.
    let (x0, y0) = (cam.0.div_euclid(16), cam.1.div_euclid(16));
    for y in y0..y0 + 12 {
        for x in x0..x0 + 21 {
            if look.map.ground(x, y) == Ground::Made(Matter::Ember) && hash(x, y).is_multiple_of(5) {
                let h = (hash(x, y) >> 8 & 0xffff) as i32;
                let k = (t as i32 + h).rem_euclid(110);
                if k < 50 {
                    let sway = (sin(k as f32 * 0.14 + h as f32) * 3.0) as i32;
                    dots.push(Point { x: x * 16 + h % 16 + sway, y: y * 16 + 8 - k / 2, c: al(hex(0xffb050), 255 - k * 5) });
                }
            }
        }
    }
    points(&dots);
    if fx.torn == 0 {
        breath(look, t);
    }
}

/// Breath, as a ring drawn round you by hand: it only shows when some is gone.
fn breath(look: &DreamLook, t: u32) {
    let holding = look.ellis.pose == Pose::Hold;
    if look.breath > 0.995 && !holding {
        return;
    }
    let (cx, cy) = (look.ellis.x, look.ellis.y - 11.0);
    let low = look.breath < 0.3;
    let r = 17.0 + if holding { 0.0 } else { 0.8 * sin(t as f32 * if low { 0.3 } else { 0.1 }) };
    let n = 30;
    let full = (look.breath * n as f32 + 0.5) as i32;
    let c = if low { hex(0xffb09a) } else { hex(0xdfe8f4) };
    // Hardly there while there is plenty left, so that it says something when
    // it brightens.
    let bright = if holding { 1.0 } else { ((1.0 - look.breath) * 1.9).clamp(0.22, 1.0) };
    let mut last = None;
    for i in 0..=n {
        let a = i as f32 / n as f32 * core::f32::consts::TAU - core::f32::consts::FRAC_PI_2;
        let wob = (hash(i % n, t as i32 / 11) % 10) as f32 * 0.09;
        let p = ((cx + cos(a) * (r + wob)) as i32, (cy + sin(a) * (r + wob)) as i32);
        if let Some((lx, ly)) = last {
            line(lx, ly, p.0, p.1, al(c, ((if i <= full { 210.0 } else { 34.0 }) * bright) as i32));
        }
        last = Some(p);
    }
}

/// Rain, snow, dust, moths: each place's air.
fn weather(look: &DreamLook, cam: (i32, i32), t: u32) {
    let time = t as f32;
    let t = t as i32;
    // A field of them that repeats just past the screen, fixed to the ground.
    let near = |i: i32, sx: i32, sy: i32| {
        let x = ((hash(i, 1) & 0xffff) as i32 + sx - cam.0).rem_euclid(W + 40) - 20;
        let y = ((hash(i, 2) & 0xffff) as i32 + sy - cam.1).rem_euclid(H + 40) - 20;
        (x + cam.0, y + cam.1)
    };
    let mut dots: Vec<Point> = Vec::new();
    match look.place {
        1 => {
            // Moths, going nowhere.
            for i in 0..14 {
                let k = time * 0.02 + i as f32 * 2.1;
                let (x, y) = near(i, (sin(k) * 26.0) as i32, (cos(k * 1.7) * 14.0) as i32);
                if (t / 4 + i) % 3 != 0 {
                    dots.push(Point { x, y, c: al(hex(0xf4e8b8), 120) });
                }
            }
        }
        2 => {
            for i in 0..46 {
                let fall = t * (5 + i % 3);
                let (x, y) = near(i, -fall / 4, fall);
                line(x, y, x - 1, y + 5, al(hex(0x9ab0d8), 46 + i % 3 * 14));
            }
        }
        0 | 3 => {
            for i in 0..22 {
                let k = time * 0.006 + i as f32;
                let (x, y) = near(i, (sin(k) * 40.0) as i32, t / 9 + i);
                dots.push(Point { x, y, c: al(hex(0xf0dcb0), 34 + i % 4 * 14) });
            }
        }
        4 => {
            // Light off water: on the walls, on everything.
            for i in 0..9 {
                let k = time * 0.012 + i as f32 * 1.7;
                let (x, y) = near(i, (sin(k) * 22.0) as i32, (cos(k * 0.8) * 16.0) as i32);
                let w = 9 + (sin(k * 2.0) * 5.0) as i32;
                line(x, y, x + w, y + 2, al(hex(0x8ff0f4), 20));
                line(x + w, y + 2, x + w + 7, y - 1, al(hex(0x8ff0f4), 16));
            }
        }
        5 => {
            for i in 0..20 {
                let k = time * 0.03 + i as f32;
                let (x, y) = near(i, (sin(k) * 9.0) as i32, -t * (1 + i % 2) / 2);
                dots.push(Point { x, y, c: al(hex(0xff8a40), 60 + (hash(i, t / 6) % 120) as i32) });
            }
        }
        6 => {
            for i in 0..90 {
                let deep = 1 + i % 3;
                let sway = (sin(time * 0.02 + i as f32) * 6.0) as i32;
                let (x, y) = near(i, t * deep / 3 + sway, t * deep / 2);
                let c = al(hex(0xe8f0ff), 60 + deep * 50);
                dots.push(Point { x, y, c });
                if deep == 3 {
                    dots.push(Point { x: x + 1, y, c });
                }
            }
        }
        _ => {}
    }
    points(&dots);
}

/// The page torn across: what being caught looks like, and all that it does.
fn tear(k: i32) {
    let wide = (40 - k).min(16) * 14;
    let mut edge = [[0i32; 2]; 24];
    for i in 0..12 {
        let x = i * W / 11;
        let mid = H / 2 + (i - 5) * 5;
        let jag = |seed: i32| (hash(i, seed) % 15) as i32 - 7;
        edge[i as usize] = [x, mid + jag(77) - wide / 2];
        edge[23 - i as usize] = [x, mid + jag(78) + wide / 2];
    }
    polyfill(&edge, NIGHT);
    for w in edge[..12].windows(2).chain(edge[12..].windows(2)) {
        line(w[0][0], w[0][1], w[1][0], w[1][1], hex(0xe8e0d0));
    }
}

/// The place's name as you arrive. `age` in frames.
pub fn draw_arrival(place: usize, age: i32) {
    let k = if age < 30 { age * 255 / 30 } else { 255 - (age - 130) * 5 };
    if k <= 0 {
        return;
    }
    let k = k.min(255);
    let name = PLACES[place];
    font(FONT_8X8, 1);
    let w = text_width(name);
    let (x, y) = (W / 2 - w / 2, 30);
    let shown = (age / 3).clamp(0, name.len() as i32) as usize;
    label(&name[..shown], x, y, al(PAPER, k));
    let long = (w + 16) * age.min(45) / 45;
    scrawl(x - 8, y + 12, x - 8 + long, y + 12, al(ACCENT[place], k), place as i32 * 9);
    let who = PRESENCES[place];
    if !who.is_empty() && age > 45 {
        font(FONT_MICRO, 1);
        let wide = text_width(who);
        label_small(who, W / 2 - wide / 2, y + 18, al(mix(LEAD, PAPER, 0.5), k));
    }
}
