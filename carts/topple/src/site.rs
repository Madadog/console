//! The world and everything that falls about in it, a tick at a time: what
//! gives way becomes bodies, and bodies that land break what they land on.

use crate::bodies::*;
use crate::loads::*;
use crate::maths::*;
use crate::shapes::*;
use crate::stuff::*;
use crate::world::*;

/// Things that happened, for the rest of the game to act on, show and sound.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stir {
    /// So many cells of some stuff broke.
    Broke(V3, u8, u32),
    /// Something of this mass landed at this speed.
    Thud(V3, f32, f32),
    Blast(V3, f32),
    Creak(V3),
    /// A piece of so many cells came loose.
    Loose(V3, u32),
    /// A whole layer gave way.
    Gave(V3),
    Catch(V3),
}

pub struct Site {
    pub world: World,
    pub loads: Loads,
    pub bodies: Bodies,
    /// What burns, and for how long yet.
    pub fires: Vec<(Cell, u32)>,
    pub crumbs: Vec<Crumb>,
    pub stirs: Vec<Stir>,
    /// The ground shakes this hard, and this way.
    pub sway: V3,
    pub tick: u32,
    /// Kegs that a blast or fire has reached: where, and ticks to go.
    bangs: Vec<(V3, u32)>,
    /// Which way the last layer that gave leaned.
    lean: (i32, V3),
}

/// The most fires at a time.
const FIRES: usize = 160;

impl Site {
    pub fn new(world: World, loads: Loads) -> Site {
        Site {
            world,
            loads,
            bodies: Bodies::default(),
            fires: Vec::new(),
            crumbs: Vec::new(),
            stirs: Vec::new(),
            sway: V3::ZERO,
            tick: 0,
            bangs: Vec::new(),
            lean: (0, V3::ZERO),
        }
    }

    /// Whether something solid is here, of the world or of a body.
    pub fn solid(&self, p: V3) -> bool {
        self.world.solid(p) || self.bodies.over(p).is_some()
    }

    /// The first thing in the way, and the body it is part of.
    pub fn cast(&self, p: V3, d: V3, far: f32) -> Option<(Hit, Option<u32>)> {
        let w = self.world.cast(p, d, far);
        let b = self.bodies.cast(p, d, w.map_or(far, |h| h.t));
        b.map(|(id, h)| (h, Some(id))).or(w.map(|h| (h, None)))
    }

    pub fn step(&mut self, dt: f32, keep_out: impl Fn(V3) -> bool) {
        self.tick += 1;
        self.bodies.step(&mut self.world, dt);
        self.land();
        if self.tick % 6 == 0 {
            self.give_way();
        }
        self.burn();
        let mut now = Vec::new();
        self.bangs.retain_mut(|b| {
            b.1 -= 1;
            if b.1 == 0 {
                now.push(b.0);
            }
            b.1 > 0
        });
        for p in now {
            self.blast(p, 3.3, 95.0, false);
        }
        if self.tick % 20 == 0 {
            if let Some(id) = self.bodies.surplus() {
                self.bodies.settle(&mut self.world, id, keep_out);
            }
        }
    }

    /// Takes a cell out of the world, and says so.
    pub fn smash(&mut self, c: Cell, v: V3) {
        let (m, _) = self.world.get(c);
        if m <= HEART {
            return;
        }
        self.world.set(c, AIR, CUBE);
        self.crumb((m, middle(c), v));
        if m == POWDER {
            self.bangs.push((middle(c), 5));
        }
    }

    fn crumb(&mut self, c: Crumb) {
        if self.crumbs.len() < 500 {
            self.crumbs.push(c);
        }
        if c.0 == POWDER && self.bangs.iter().all(|b| (b.0 - c.1).len2() > 0.1) {
            self.bangs.push((c.1, 7));
        }
    }

    /// A blow to everything within `r`. What it can't break it cracks.
    pub fn strike(&mut self, p: V3, r: f32, force: f32, v: V3) -> u32 {
        let (lo, hi) = (cell(p - v3(r, r, r)), cell(p + v3(r, r, r)));
        let mut n = 0;
        let mut most = AIR;
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    let c = [x, y, z];
                    let m = self.world.at(c);
                    let d = (middle(c) - p).len();
                    if m <= HEART || d > r + 0.3 {
                        continue;
                    }
                    let much = force * (1.0 - 0.6 * d / (r + 0.3)) / of(m).hard;
                    if self.world.wear(c, much) {
                        self.smash(c, v + (middle(c) - p).unit() * 3.0);
                        n += 1;
                        most = m;
                    }
                }
            }
        }
        if n > 0 {
            self.stirs.push(Stir::Broke(p, most, n));
            self.bodies.stir(p, r);
        }
        n
    }

    /// The same to a body.
    pub fn strike_body(&mut self, id: u32, p: V3, r: f32, force: f32) -> u32 {
        let off = self.bodies.cut(id, |q, m| {
            let d = (q - p).len();
            d <= r + 0.3 && force * (1.0 - 0.6 * d / (r + 0.3)) >= of(m).hard
        });
        let n = off.len() as u32;
        if let Some(&(m, _, _)) = off.first() {
            self.stirs.push(Stir::Broke(p, m, n));
        }
        off.into_iter().for_each(|c| self.crumb(c));
        n
    }

    pub fn blast(&mut self, p: V3, r: f32, force: f32, mine: bool) {
        self.stirs.push(Stir::Blast(p, r));
        self.strike(p, r, force, V3::ZERO);
        let near: Vec<u32> = self.bodies.list.iter().filter(|b| (b.pos - p).len() < b.radius + r).map(|b| b.id).collect();
        for id in near {
            self.strike_body(id, p, r * 0.8, force);
        }
        for b in &mut self.bodies.list {
            let to = b.pos - p;
            let d = to.len();
            if d < r * 2.5 + b.radius {
                let k = 60.0 * (1.0 - d / (r * 2.5 + b.radius));
                b.mine |= mine;
                b.push(p.mix(b.pos, 0.6), (to.unit() + v3(0.0, 0.4, 0.0)) * (k * b.mass.min(40.0) * 0.12));
            }
        }
        for _ in 0..4 {
            let q = p + self.world.rng.ball() * (r + 0.8);
            self.light(cell(q));
        }
        self.bodies.stir(p, r * 2.0);
    }

    /// Sets fire to a cell, if it burns.
    pub fn light(&mut self, c: Cell) -> bool {
        let m = self.world.at(c);
        if !of(m).burns || self.fires.len() >= FIRES || self.fires.iter().any(|f| f.0 == c) {
            return false;
        }
        let t = self.world.rng.int(260, 520) as u32;
        self.fires.push((c, t));
        self.stirs.push(Stir::Catch(middle(c)));
        true
    }

    fn burn(&mut self) {
        let mut gone = Vec::new();
        let mut spread = Vec::new();
        for f in &mut self.fires {
            if !of(self.world.at(f.0)).burns {
                f.1 = 0;
                continue;
            }
            f.1 -= 1;
            if f.1 == 0 {
                gone.push(f.0);
            } else if self.world.rng.chance(0.0024) {
                let s = SIDES[self.world.rng.int(0, 6) as usize];
                spread.push([f.0[0] + s[0], f.0[1] + s[1], f.0[2] + s[2]]);
            }
        }
        self.fires.retain(|f| f.1 > 0);
        for c in gone {
            self.smash(c, V3::ZERO);
            self.bodies.stir(middle(c), 1.0);
        }
        for c in spread {
            self.light(c);
        }
    }

    /// What nothing holds falls, and what is pressed too hard cracks.
    fn give_way(&mut self) {
        let f = self.loads.look(&mut self.world, self.sway);
        for (c, much) in f.crushed {
            let luck = self.world.rng.between(0.02, 0.16);
            if self.world.wear(c, luck * (0.4 + much).min(2.0)) {
                self.smash(c, V3::ZERO);
            }
        }
        for c in f.severed {
            self.smash(c, V3::ZERO);
        }
        for (y, lean) in f.gave {
            self.lean = (y, lean);
            self.stirs.push(Stir::Gave(v3(MID, y as f32, MID)));
        }
        if let Some(c) = f.creak {
            self.stirs.push(Stir::Creak(middle(c)));
        }
        for piece in f.loose {
            self.let_go(&piece);
        }
    }

    /// Cuts a piece out of the world: from now on it is a body, or crumbs.
    pub fn let_go(&mut self, piece: &[Cell]) -> Option<u32> {
        if piece.len() < LEAST {
            piece.iter().for_each(|&c| self.smash(c, V3::ZERO));
            return None;
        }
        let mut b = Body::from_world(&self.world, piece);
        let low = piece.iter().map(|c| c[1]).min().unwrap_or(0);
        if piece.len() > 150 && low >= self.lean.0 {
            // It goes over to the side it was leaning.
            let way = self.lean.1;
            b.spin = V3::UP.cross(way.at_most(1.0)) * 0.16;
            b.vel = way.at_most(1.0) * 0.8;
        }
        for &c in piece {
            self.world.set(c, AIR, CUBE);
        }
        self.fires.retain(|f| self.world.at(f.0) != AIR);
        self.stirs.push(Stir::Loose(b.pos, piece.len() as u32));
        Some(self.bodies.add(b))
    }

    /// What landed breaks, and breaks what it landed on.
    fn land(&mut self) {
        let hits = std::mem::take(&mut self.bodies.impacts);
        let mut split = Vec::new();
        for h in &hits {
            if h.first && h.speed > 3.0 {
                self.stirs.push(Stir::Thud(h.at, h.mass, h.speed));
            }
            if h.speed < 3.5 {
                continue;
            }
            let size = h.mass.cbrt();
            let r = (0.35 + size * h.speed * 0.022).min(3.4);
            let force = h.speed * (1.6 + size * 0.75);
            match h.on {
                Some(id) => {
                    self.strike_body(id, h.at, r * 0.8, force);
                }
                None => {
                    self.strike(h.at - h.n * 0.4, r, force, V3::ZERO);
                }
            }
            self.strike_body(h.body, h.at, r * 0.6, force * 0.8);
            let whole = self.bodies.get(h.body).map_or(0, |b| b.cells.len());
            if h.first && h.speed > if whole > 800 { 4.0 } else { 5.5 } {
                split.push((h.body, h.at));
            }
        }
        for (id, at) in split {
            let Some(b) = self.bodies.get(id) else { continue };
            let n = b.cells.len();
            if n > 50 && self.bodies.list.len() < 60 {
                let mut rng = self.world.rng.clone();
                self.bodies.shatter(id, (n / 110).clamp(2, 7), at, &mut rng).into_iter().for_each(|c| self.crumb(c));
                self.world.rng = rng;
            }
        }
        self.bodies.impacts = hits;
        // Too much to keep track of: the smallest goes to dust.
        while self.bodies.list.len() > 70 {
            let least = (0..self.bodies.list.len()).min_by_key(|&i| self.bodies.list[i].cells.len()).unwrap_or(0);
            let b = self.bodies.list.swap_remove(least);
            for &(c, m, _) in &b.cells {
                let p = b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5));
                self.crumb((m, p, b.moving(p)));
            }
        }
    }
}
