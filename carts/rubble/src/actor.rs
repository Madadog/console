//! How things on foot move through a world of loose cells.

use crate::cells::*;
use crate::world::{World, BELT, GRAVITY};

pub const DT: f32 = 1.0 / 60.0;
/// How fast quicksand takes one down, in cells a second.
const SWALLOW: f32 = 11.0;
/// How far aside the edge of a ceiling moves whoever jumps against it, and that
/// of a ledge whoever falls on it, and how deep it has to be beside that.
const LIP: i32 = 3;
const EDGE: i32 = 2;
const DEEP: i32 = 6;

/// A box that walks: position is its top-left corner.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub x: f32,
    pub y: f32,
    pub w: i32,
    pub h: i32,
    pub vx: f32,
    pub vy: f32,
    /// Which way it faces, -1 or 1.
    pub face: f32,
    pub ground: bool,
    /// The side it is pressed against a wall on, or 0.
    pub wall: i32,
    /// The body it stands on.
    pub on: Option<u8>,
    /// The body it is walking into.
    pub push: Option<u8>,
    /// Dropping through a platform, and whatever lies on it.
    pub sink: bool,
    /// Bodies it overlaps, which don't block it until it is clear of them.
    pub inside: [Option<u8>; 4],
    /// Cells of liquid it is standing in, and of the worst thing among them.
    pub wet: i32,
    pub hot: i32,
    pub sour: i32,
    /// Cells of web, of poisonous gas, and of snow and ice it is in or on.
    pub web: i32,
    pub foul: i32,
    pub icy: i32,
    /// Cells of quicksand it is in.
    pub mire: i32,
    /// Ticks that it has overlapped some body for.
    pub lodged: i32,
}

impl Actor {
    /// Feet at (`x`, `y`).
    pub fn new(x: f32, y: f32, w: i32, h: i32) -> Actor {
        Actor {
            x: x - w as f32 / 2.0,
            y: y - h as f32,
            w,
            h,
            vx: 0.0,
            vy: 0.0,
            face: 1.0,
            ground: false,
            wall: 0,
            on: None,
            push: None,
            sink: false,
            inside: [None; 4],
            wet: 0,
            hot: 0,
            sour: 0,
            web: 0,
            foul: 0,
            icy: 0,
            mire: 0,
            lodged: 0,
        }
    }

    pub fn mid(&self) -> (f32, f32) {
        (self.x + self.w as f32 / 2.0, self.y + self.h as f32 / 2.0)
    }

    pub(crate) fn cell(&self) -> (i32, i32) {
        (self.x.floor() as i32, self.y.floor() as i32)
    }

    pub fn overlaps(&self, o: &Actor, m: f32) -> bool {
        self.x < o.x + o.w as f32 + m && o.x < self.x + self.w as f32 + m && self.y < o.y + o.h as f32 + m && o.y < self.y + self.h as f32 + m
    }

    /// Whether a cell stops this actor. Platforms only do from above.
    pub(crate) fn blocks(&self, g: &Grid, x: i32, y: i32) -> bool {
        let c = g.raw(x, y);
        let m = (c >> 8) as Mat;
        match info(m).kind {
            Kind::Solid => !is_platform(m) && !g.nub(x, y) && g.speck(x, y).is_none(),
            Kind::Powder => g.rests(x, y) && !g.strewn(x, y),
            Kind::Body => !g.yields(c as u8) && !self.inside.contains(&Some(c as u8)),
            _ => false,
        }
    }

    /// Whether a cell stops this actor from going up or aside: loose stuff has
    /// to be heaped up for that.
    fn bars(&self, g: &Grid, x: i32, y: i32) -> bool {
        self.blocks(g, x, y) && (g.kind(x, y) != Kind::Powder || g.packed(x, y))
    }

    /// Whether anything keeps the whole of it from being at a place.
    fn barred(&self, g: &Grid, x: i32, y: i32) -> bool {
        (y..y + self.h).any(|y| (x..x + self.w).any(|x| self.bars(g, x, y)))
    }

    /// Whether anything in the box `(x, y, w, h)` stops this actor.
    pub(crate) fn hits(&self, g: &Grid, x: i32, y: i32, w: i32, h: i32) -> bool {
        (y..y + h).any(|y| (x..x + w).any(|x| self.blocks(g, x, y)))
    }

    /// Whether something in row `y` stops this actor's head.
    fn bumps(&self, g: &Grid, x: i32, y: i32) -> bool {
        (x..x + self.w).any(|x| self.bars(g, x, y) && !g.dusting(x, y))
    }

    /// How far aside its head gets past what is right above it, if a little is
    /// enough. Not much against the way it is going.
    fn past_the_lip(&self, g: &Grid, x: i32, y: i32) -> Option<i32> {
        let way = if self.vx < 0.0 { -1 } else { 1 };
        let clear = |d: i32| !self.bumps(g, x + d, y - 1) && (1..=d.abs()).all(|i| !self.barred(g, x + d.signum() * i, y));
        (1..=LIP).flat_map(|d| [d * way, -d * way]).filter(|d| d * way > 0 || self.vx.abs() < 20.0 || d.abs() == 1).find(|&d| clear(d))
    }

    /// How far aside it slips when it comes down on no more than the edge of
    /// something, with nothing else near to stand on.
    fn off_the_edge(&self, g: &Grid, x: i32, y: i32, drop: bool) -> Option<i32> {
        let feet = |x: i32, y: i32| self.footing(g, x, y + self.h - 1, drop);
        [1, -1].into_iter().find_map(|way| {
            // Whoever is on their way onto it gets there.
            if self.vx * way as f32 <= -12.0 {
                return None;
            }
            let d = (1..=EDGE).find(|d| !feet(x + d * way, y))? * way;
            ((0..=DEEP).all(|k| !feet(x + d, y + k)) && (1..=d.abs()).all(|i| !self.barred(g, x + way * i, y))).then_some(d)
        })
    }

    /// Whether there is something to stand on right below row `y`.
    pub(crate) fn footing(&self, g: &Grid, x: i32, y: i32, drop: bool) -> bool {
        if self.sink {
            return (x..x + self.w).any(|x| g.kind(x, y + 1) == Kind::Solid && self.blocks(g, x, y + 1));
        }
        (x..x + self.w).any(|x| {
            self.blocks(g, x, y + 1) || (!drop && g.carries(x, y + 1) && !g.carries(x, y))
        })
    }

    /// Whether there is a platform right underfoot, maybe under some rubble,
    /// and a way through it.
    pub(crate) fn over_platform(&self, g: &Grid) -> bool {
        let (x0, y0) = self.cell();
        let mut found = false;
        (x0..x0 + self.w).all(|x| {
            let under = (y0 + self.h..y0 + self.h + 14).find(|&y| g.carries(x, y) || g.kind(x, y) == Kind::Solid && g.speck(x, y).is_none());
            found |= under.is_some_and(|y| g.carries(x, y));
            under.is_none_or(|y| g.carries(x, y) || is_platform(g.mat(x, y)))
        }) && found
    }

    /// Takes stock of the cells inside the box, clears loose ones out, and
    /// gets out of anything solid.
    pub(crate) fn settle(&mut self, w: &mut World) {
        let (x0, y0) = self.cell();
        (self.wet, self.hot, self.sour) = (0, 0, 0);
        (self.web, self.foul, self.icy, self.mire) = (0, 0, 0, 0);
        self.inside = [None; 4];
        let mut bodies: [Option<(u8, i32)>; 4] = [None; 4];
        for y in y0..y0 + self.h {
            for x in x0..x0 + self.w {
                let c = w.grid.raw(x, y);
                let m = (c >> 8) as Mat;
                match info(m).kind {
                    Kind::Body if w.grid.limp[c as u8 as usize] || w.grid.slight[c as u8 as usize] && !w.grid.lax[c as u8 as usize] => {}
                    Kind::Body => {
                        // Remember each body, and the highest it reaches.
                        for b in &mut bodies {
                            match b {
                                Some((s, top)) if *s == c as u8 => *top = (*top).min(y),
                                None => *b = Some((c as u8, y)),
                                _ => continue,
                            }
                            break;
                        }
                    }
                    Kind::Powder => {
                        self.icy += (m == SNOW) as i32;
                        // Kick it out to the nearer side.
                        w.grid.set(x, y, 0);
                        let side = if x * 2 < x0 * 2 + self.w { x0 - 1 } else { x0 + self.w };
                        // Under water the two trade places.
                        let there = w.grid.raw(side, y);
                        if info((there >> 8) as Mat).kind == Kind::Liquid {
                            w.grid.set(side, y, c);
                            w.grid.set(x, y, there);
                            continue;
                        }
                        let free = matches!(w.grid.kind(side, y - 2), Kind::Empty | Kind::Gas);
                        let to = if free { (side, y - 2) } else { (x, y0 - 1) };
                        w.throw(to.0, to.1, c, (side - x) as f32 * 9.0, -40.0);
                    }
                    Kind::Liquid => {
                        self.wet += 1;
                        self.hot += (m == LAVA) as i32 * 4;
                        self.sour += (m == ACID) as i32;
                        self.mire += (m == QUICKSAND) as i32;
                    }
                    Kind::Gas => {
                        self.hot += (m == FIRE) as i32;
                        self.foul += (m == SPORE) as i32;
                    }
                    Kind::Solid if !is_platform(m) => w.crumb(x, y),
                    Kind::Solid => self.web += (m == WEB) as i32,
                    _ => {}
                }
            }
        }
        // Ice underfoot.
        if self.ground {
            self.icy += (x0..x0 + self.w).filter(|&x| w.is_ice(x, y0 + self.h)).count() as i32;
        }
        // Step up onto a body that rose under the feet; let any other pass.
        for (s, top) in bodies.into_iter().flatten() {
            let up = y0 + self.h - top;
            let lax = w.grid.yields(s);
            if up <= 4 && !self.sink && !(lax && self.vy < 0.0) && !self.hits(&w.grid, x0, y0 - up, self.w, self.h) {
                self.y -= up as f32;
            } else if lax {
                // Bridges are passed through.
            } else if let Some(free) = self.inside.iter_mut().find(|i| i.is_none()) {
                *free = Some(s);
            }
        }
        self.lodged = if self.inside[0].is_some() { self.lodged + 1 } else { 0 };
        // Walls never move into anyone, but arrivals and pushes can.
        let (x0, y0) = self.cell();
        if self.hits(&w.grid, x0, y0, self.w, self.h) {
            'out: for d in 1..40 {
                for (dx, dy) in [(0, -1), (1, 0), (-1, 0), (0, 1), (1, -1), (-1, -1)] {
                    if !self.hits(&w.grid, x0 + dx * d, y0 + dy * d, self.w, self.h) {
                        self.x += (dx * d) as f32;
                        self.y += (dy * d) as f32;
                        break 'out;
                    }
                }
            }
        }
    }

    /// How well its feet hold: 1 on most ground, little on ice.
    pub fn grip(&self) -> f32 {
        if self.ground && self.icy * 2 > self.w { 0.14 } else { 1.0 }
    }

    /// How much of its speed webs and quicksand leave it.
    fn drag(&self) -> f32 {
        let sunk = self.mire as f32 / (self.w * self.h) as f32;
        (1.0 - 0.7 * (self.web as f32 / 24.0).min(1.0)) * (1.0 - 0.75 * sunk)
    }

    /// Whether quicksand has hold of it.
    pub fn mired(&self) -> bool {
        self.mire * 4 > self.w * self.h
    }

    /// How fast the belt underfoot takes it along. Whoever walks against a belt
    /// leans into it, and gets on however slow they are.
    fn belted(&self, g: &Grid) -> f32 {
        let (x0, y0) = self.cell();
        let n: i32 = (x0..x0 + self.w).map(|x| belt(g.mat(x, y0 + self.h))).sum();
        let v = BELT * n as f32 / self.w as f32;
        if v * self.vx < 0.0 { v.clamp(-self.vx.abs() * 0.5, self.vx.abs() * 0.5) } else { v }
    }

    /// Moves by its velocity, one cell at a time, climbing small steps.
    pub(crate) fn go(&mut self, w: &World, drop: bool) {
        let g = &w.grid;
        if self.web > 0 {
            self.vy = self.vy.min(380.0 * self.drag());
        }
        let carried = self.on.map_or((0.0, 0.0), |s| w.velocity(s as usize));
        (self.wall, self.push) = (0, None);
        let was_ground = self.ground;
        // Across.
        let along = if self.ground { carried.0 + self.belted(g) } else { 0.0 };
        let mut left = (self.vx * self.drag() + along) * DT;
        while left != 0.0 {
            let step = left.clamp(-1.0, 1.0);
            left -= step;
            let nx = self.x + step;
            let (x0, y0) = self.cell();
            let to = nx.floor() as i32;
            if to != x0 {
                let edge = if to > x0 { to + self.w - 1 } else { to };
                let feet = y0 + self.h;
                let bar = (y0..feet).find(|&y| self.bars(g, edge, y));
                // Over what is low, and through what is loose and higher.
                let up = bar.map_or_else(|| (1..=6).take_while(|d| self.blocks(g, edge, feet - d)).count() as i32, |y| feet - y);
                let climb = up <= 5 && !self.barred(g, to, y0 - up);
                if up > 0 && (climb || bar.is_some()) {
                    if !climb {
                        self.wall = if to > x0 { 1 } else { -1 };
                        // Carried into something is not leaning on it.
                        if self.vx * step > 0.0 {
                            self.push = (y0..y0 + self.h).find_map(|y| g.body(edge, y));
                        }
                        self.vx = 0.0;
                        break;
                    }
                    self.y -= up as f32;
                }
            }
            self.x = nx;
        }
        // Walk up ramps of planks, which nothing stops them walking into.
        if was_ground && self.vy >= 0.0 && self.vx != 0.0 && !drop && !self.sink {
            let (x0, y0) = self.cell();
            let feet = y0 + self.h - 1;
            let lead = if self.vx > 0.0 { x0 + self.w - 1 } else { x0 };
            let deck = |y: i32| is_platform(g.mat(lead, y)) && !is_plant(g.mat(lead, y));
            let top = |y: i32| deck(y + 1) && !deck(y);
            if let Some(up) = (1..=3).find(|up| top(feet - up) && !self.hits(g, x0, y0 - up, self.w, self.h)) {
                self.y -= up as f32;
            }
        }
        // Stick to ground that slopes away.
        if was_ground && self.vy >= 0.0 && !drop {
            let (x0, y0) = self.cell();
            let below = y0 + self.h - 1;
            if let Some(d) = (0..=4).find(|d| self.footing(g, x0, below + d, false)) {
                self.y = (y0 + d) as f32;
            }
        }
        // Down or up.
        self.ground = false;
        self.on = None;
        let mut left = self.vy * self.drag() * DT;
        loop {
            let (x0, y0) = self.cell();
            if left >= 0.0 && self.footing(g, x0, y0 + self.h - 1, drop) && self.y + left.min(1.0) >= y0 as f32 {
                if let Some(d) = self.off_the_edge(g, x0, y0, drop).filter(|_| !was_ground && self.vy > 0.0) {
                    self.x = (x0 + d) as f32 + if d < 0 { 0.9 } else { 0.0 };
                    continue;
                }
                self.y = y0 as f32;
                self.vy = 0.0;
                self.ground = true;
                self.on = (x0..x0 + self.w).find_map(|x| g.body(x, y0 + self.h));
                break;
            }
            if left == 0.0 {
                break;
            }
            let step = left.clamp(-1.0, 1.0);
            left -= step;
            let ny = self.y + step;
            if step < 0.0 && ny.floor() as i32 != y0 && self.bumps(g, x0, y0 - 1) {
                if let Some(d) = self.past_the_lip(g, x0, y0) {
                    self.x = (x0 + d) as f32 + if d < 0 { 0.9 } else { 0.0 };
                    self.y = ny;
                    continue;
                }
                self.y = y0 as f32;
                self.vy = 0.0;
                break;
            }
            self.y = ny;
        }
    }

    pub(crate) fn fall(&mut self, scale: f32) {
        // Quicksand swallows slowly, and any jump out of it is soon spent.
        if self.mired() && scale > 0.0 {
            self.vy += (SWALLOW - self.vy) * 0.18;
            return;
        }
        let (g, top): (f32, f32) = if self.wet > self.w * self.h / 3 { (0.35, 70.0) } else { (1.0, 380.0) };
        self.vy = (self.vy + GRAVITY * 1.15 * g * scale * DT).min(top.max(self.vy * 0.9));
    }
}
