//! The cells and everything that falls about among them, a tick at a time: what
//! loses its hold becomes bodies, bodies that land break or knock, and those
//! that lie still become cells again.

use crate::bodies::*;
use crate::cells::*;
use crate::maths::*;
use crate::stuff::*;

pub const DT: f32 = 1.0 / 60.0;

/// What happened, for whoever draws it and makes the noise.
#[derive(Clone, Copy, Debug)]
pub enum Stir {
    /// Something of this stuff broke, so many cells of it.
    Broke(V3, Mat, u32),
    /// A body landed: where, how heavy, how fast.
    Thud(V3, f32, f32, Mat),
    Blast(V3, f32),
    /// So many cells came loose.
    Loose(V3, usize),
    Splash(V3),
}

/// Something is about to go off.
#[derive(Clone, Copy, Debug)]
pub struct Boom {
    pub p: V3,
    pub r: f32,
    pub harm: f32,
    pub mine: bool,
    /// In which seat whoever set it off is.
    pub by: u8,
    pub wait: u32,
}

/// A blow goes on in what it broke loose.
#[derive(Clone, Copy)]
struct Shove {
    p: V3,
    r: f32,
    v: V3,
    left: u32,
    mine: bool,
}

pub struct Site {
    pub w: Cells,
    pub bodies: Bodies,
    pub crumbs: Vec<Crumb>,
    pub booms: Vec<Boom>,
    pub stirs: Vec<Stir>,
    shoves: Vec<Shove>,
    pub rng: Rng,
    turn: usize,
    /// Whose turn it is, by seat.
    pub by: u8,
}

/// How fast a piece of this stuff may be stopped before it breaks.
fn tough(m: Mat) -> f32 {
    match m {
        IRON | BLOCK | GOLD | CHAIN => 1e9,
        POT | GLASS | ICE => 28.0,
        BONE | CRYSTAL | CLAY | DIRT | MOSS | FUNGUS | GLOWCAP => 62.0,
        WOOD | BEAM | CRATE | BOX | SHELF | BARREL => 84.0,
        FLESH | SLIME => 150.0,
        BOULDER => 125.0,
        _ => 74.0,
    }
}

impl Site {
    pub fn new(w: Cells, seed: u64) -> Site {
        Site { w, bodies: Bodies::default(), crumbs: Vec::new(), booms: Vec::new(), stirs: Vec::new(), shoves: Vec::new(), rng: Rng::new(seed), turn: 0, by: 0 }
    }

    pub fn boom(&mut self, p: V3, r: f32, harm: f32, mine: bool, wait: u32) {
        self.booms.push(Boom { p, r, harm, mine, by: self.by, wait });
    }

    /// Whatever comes loose around here in the next few ticks flies off with `v`,
    /// and so does what already lies about.
    pub fn shove(&mut self, p: V3, r: f32, v: V3, mine: bool) {
        let s = Shove { p, r, v, left: 4, mine };
        for b in &mut self.bodies.list {
            throw(b, &s);
        }
        self.shoves.push(s);
    }

    /// Puts what stands about on its own, near `p`, to the test: a blow that
    /// doesn't break a crate still sends it off.
    pub fn knock(&mut self, p: V3, r: f32) {
        let mut found = Vec::new();
        Cells::ball(p, r, |i, _, _| found.push(i));
        for i in found {
            let m = self.w.mat[i];
            if is(m, F_SOLID) && info(m).group != 0 {
                self.w.doubt(i);
            }
        }
    }

    pub fn tick(&mut self) {
        self.w.step();
        for piece in self.w.come_loose() {
            if piece.len() < LEAST {
                for (c, m) in piece {
                    let d = info(m).debris;
                    if d == AIR || self.rng.chance(0.5) {
                        self.crumbs.push((m, middle(c), V3::ZERO));
                    } else {
                        self.w.set(c, d);
                    }
                }
                continue;
            }
            let mut b = Body::from_world(&piece);
            self.stirs.push(Stir::Loose(b.pos, b.cells.len()));
            for s in &self.shoves {
                throw(&mut b, s);
            }
            self.bodies.add(b);
        }
        self.shoves.iter_mut().for_each(|s| s.left -= 1);
        self.shoves.retain(|s| s.left > 0);
        self.light_kegs();
        self.bodies.step(&self.w, DT);
        self.land();
        self.scorch();
        for _ in 0..3 {
            for id in self.bodies.resting() {
                self.bodies.settle(&mut self.w, id);
            }
        }
    }

    fn light_kegs(&mut self) {
        for i in std::mem::take(&mut self.w.lit) {
            if self.w.mat[i as usize] != KEG {
                continue;
            }
            // The whole keg, and only that one.
            let mut all = vec![i as usize];
            self.w.put(i as usize, AIR, 0);
            let mut k = 0;
            let mut sum = V3::ZERO;
            while k < all.len() {
                sum += middle(place(all[k]));
                let c = place(all[k]);
                k += 1;
                for s in SIDES {
                    let n = [c[0] + s[0], c[1] + s[1], c[2] + s[2]];
                    if self.w.get(n) == KEG {
                        self.w.put(index(n), AIR, 0);
                        all.push(index(n));
                    }
                }
            }
            let wait = self.rng.int(2, 14) as u32;
            self.boom(sum * (1.0 / all.len() as f32), 15.0, 34.0, true, wait);
        }
    }

    fn land(&mut self) {
        for i in std::mem::take(&mut self.bodies.impacts) {
            let Some(b) = self.bodies.get(i.body) else { continue };
            let n = b.cells.len();
            if b.age % 4 == 0 || i.speed > 40.0 {
                self.stirs.push(Stir::Thud(i.at, i.mass, i.speed, i.mat));
            }
            if i.speed > 45.0 && b.ink.is_none() {
                // Lamps spill their flames.
                let lit: Vec<V3> = b.cells.iter().filter(|c| c.1 == TORCH).step_by(5).take(8).map(|&(c, _)| b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5))).collect();
                if !lit.is_empty() {
                    // Down to where it hit, as flames only go up from there.
                    self.w.splash(i.at, 4.5, FIRE, 120);
                }
                for p in lit {
                    self.w.splash(p, 2.2, FIRE, 70);
                }
            }
            let Some(b) = self.bodies.get(i.body) else { continue };
            if i.mat == KEG && i.speed > 55.0 {
                let p = b.pos;
                self.bodies.list.retain(|b| b.id != i.body);
                self.boom(p, 15.0, 34.0, true, 1);
                continue;
            }
            if i.speed < tough(i.mat) * self.rng.between(0.8, 1.3) || b.ink.is_some() {
                continue;
            }
            self.stirs.push(Stir::Broke(i.at, i.mat, n as u32));
            if n < 160 {
                // Small enough to be a heap of what it was.
                let Some(at) = self.bodies.list.iter().position(|b| b.id == i.body) else { continue };
                let b = self.bodies.list.swap_remove(at);
                for (k, &(c, m)) in b.cells.iter().enumerate() {
                    let p = b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5));
                    let d = info(m).debris;
                    if d != AIR && k % 2 == 0 && is(self.w.get(cell(p)), F_OPEN) {
                        self.w.set(cell(p), d);
                    } else if k % 3 == 1 {
                        self.crumbs.push((m, p, b.vel * 0.3));
                    }
                }
                continue;
            }
            let parts = 2 + self.rng.int(0, 2) as usize + n / 1600;
            let off = self.bodies.shatter(i.body, parts.min(9), i.at, &mut self.rng);
            self.shed(off);
            // Heavy things leave their mark.
            if i.mass > 1500.0 && i.speed > 70.0 {
                self.w.dig(i.at, (i.mass.cbrt() * 0.22).min(5.0), 2, &mut self.crumbs);
            }
        }
    }

    /// Some of what came off a body lies about as cells.
    pub fn shed(&mut self, off: Vec<Crumb>) {
        for (k, (m, p, v)) in off.into_iter().enumerate() {
            let d = info(m).debris;
            if d != AIR && k % 2 == 0 && is(self.w.get(cell(p)), F_OPEN) {
                self.w.set(cell(p), d);
            } else {
                self.crumbs.push((m, p, v));
            }
        }
    }

    /// What lies in flames or lava burns, one body each tick.
    fn scorch(&mut self) {
        if self.bodies.list.is_empty() {
            return;
        }
        self.turn = (self.turn + 1) % self.bodies.list.len();
        let b = &self.bodies.list[self.turn];
        let m = b.mostly();
        let keen = info(m).burn;
        if keen == 0 && m != ICE {
            return;
        }
        let id = b.id;
        for _ in 0..12 {
            let c = b.cells[self.rng.int(0, b.cells.len() as i32) as usize].0;
            let p = b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 - 0.8, c[2] as f32 + 0.5));
            if !matches!(self.w.get(cell(p)), FIRE | LAVA | EMBER) {
                continue;
            }
            if m == KEG {
                let p = b.pos;
                self.bodies.list.retain(|b| b.id != id);
                self.boom(p, 15.0, 34.0, true, 1);
            } else {
                self.bodies.cut(id, |q, _| (q - p).len2() < 7.0);
                self.w.splash(p, 2.4, if m == ICE { STEAM } else { FIRE }, 120);
            }
            return;
        }
    }

    /// Digs, and says so.
    pub fn dig(&mut self, p: V3, r: f32, power: u8) -> u32 {
        let m = self.w.cast(p - V3::UP * 0.1, V3::UP, 0.5).map_or(ROCK, |h| h.m);
        let n = self.w.dig(p, r, power, &mut self.crumbs);
        if n > 0 {
            self.stirs.push(Stir::Broke(p, m, n));
        }
        for b in self.bodies.list.iter().filter(|b| b.near(p, r)).map(|b| b.id).collect::<Vec<_>>() {
            let off = self.bodies.cut(b, |q, m| (q - p).len2() < r * r && info(m).hard <= power);
            for o in off.iter().filter(|o| matches!(o.0, GOLD | ORE | GILT)) {
                (self.w.riches, self.w.vein) = (self.w.riches + if o.0 == GOLD { 2 } else { 1 }, o.1);
            }
            self.shed(off);
        }
        n
    }

    /// Cuts along a plane, through walls and bodies.
    pub fn slice(&mut self, p: V3, d: V3, n: V3, reach: f32, power: u8) -> u32 {
        let k = self.w.slice(p, d, n, reach, power, &mut self.crumbs);
        for b in self.bodies.list.iter().filter(|b| b.near(p, reach) && if b.ink.is_some() { b.age > 9 } else { b.doll != 0 || !b.slight() }).map(|b| b.id).collect::<Vec<_>>() {
            let off = self.bodies.cut(b, |q, m| {
                let to = q - p;
                to.dot(n).abs() < 0.7 && to.len2() < reach * reach && to.dot(d) > 0.0 && sliced(m) && m != KEG
            });
            self.shed(off);
        }
        k
    }

    pub fn blast(&mut self, b: &Boom) {
        self.stirs.push(Stir::Blast(b.p, b.r));
        self.w.dig(b.p, b.r * 0.7, 3, &mut self.crumbs);
        self.w.splash(b.p, b.r * 0.5, FIRE, 34);
        self.knock(b.p, b.r);
        for o in self.bodies.list.iter().filter(|o| o.near(b.p, b.r * 0.7) && o.ink.is_none() && o.cells.len() > 300).map(|o| o.id).collect::<Vec<_>>() {
            let off = self.bodies.shatter(o, 4, b.p, &mut self.rng);
            self.shed(off);
        }
        let s = Shove { p: b.p, r: b.r * 1.5, v: V3::ZERO, left: 4, mine: b.mine };
        for o in &mut self.bodies.list {
            throw(o, &s);
        }
        self.shoves.push(s);
    }

    /// The first thing in the way of a ray: a wall or a body, which one, and how
    /// far.
    pub fn cast(&self, p: V3, d: V3, far: f32) -> Option<(Hit, Option<u32>)> {
        let a = self.w.cast(p, d, far);
        let b = self.bodies.cast(p, d, a.map_or(far, |h| h.t));
        b.map(|(id, h)| (h, Some(id))).or(a.map(|h| (h, None)))
    }
}

/// Lighter things fly further. A shove without a way of its own is a blast.
fn throw(b: &mut Body, s: &Shove) {
    let to = b.pos - s.p;
    let far = (to.len() - b.radius * 0.5).max(0.0);
    if far > s.r {
        return;
    }
    let light = (700.0 / b.mass.max(120.0)).sqrt().min(1.5);
    let v = if s.v == V3::ZERO { (to.unit() + V3::UP * 0.7) * (120.0 * (1.0 - far / s.r * 0.7)) } else { s.v };
    // Each only once.
    if b.vel.dot(v.unit()) < v.len() * light {
        b.vel += v * light;
        b.spin += v3(to.z, to.x, -to.y).unit() * (3.0 * light);
        b.mine |= s.mine;
        b.still = 0;
        b.struck.clear();
    }
}
