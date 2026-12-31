//! Hanging on: chains that swing, those that don't, and vines.
//!
//! A chain is cells like any other until somebody takes hold of it, or walks
//! into it. If it hangs free it then becomes a few bodies in a row, with what
//! hangs from it at the end, and goes back into the world where it comes to rest.

use crate::actor::Near;
use crate::arms::Boon;
use crate::bodies::*;
use crate::cells::*;
use crate::maths::*;
use crate::player::JUMP;
use crate::run::*;
use crate::site::*;
use crate::stuff::*;

/// Cells a second.
const CLIMB: f32 = 36.0;
const SLIDE: f32 = 62.0;
/// How far from the shoulders a hold may be to be caught.
const REACH: f32 = 6.5;
/// How hard one can throw one's weight about, with the swing and against it.
const PUMP: f32 = 58.0;
const LEAN: f32 = 20.0;
/// What the player weighs on a chain.
const WEIGHT: f32 = 420.0;
/// How long a part of a chain is, how short one doesn't swing, and how much
/// may hang from one.
const PART: i32 = 18;
const SHORT: i32 = 12;
const LOAD: usize = 3000;
/// How high above the feet the hands are.
const HANDS: f32 = 11.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Grip {
    /// On a chain that swings: which, and how high up where it hung at rest.
    Swing(u32, f32),
    /// On what doesn't.
    Still,
}

fn holds(m: Mat) -> bool {
    m == CHAIN || m == VINE
}

impl Site {
    /// Makes a chain that hangs free into bodies. Says its number.
    pub fn swing(&mut self, c: Cell) -> Option<u32> {
        if self.w.get(c) != CHAIN {
            return None;
        }
        let around = |c: Cell| SIDES.map(|d| [c[0] + d[0], c[1] + d[1], c[2] + d[2]]);
        let mut chain = vec![c];
        let mut k = 0;
        let mut ends = Vec::new();
        while k < chain.len() {
            for n in around(chain[k]) {
                let m = self.w.get(n);
                if m == CHAIN {
                    if !chain.contains(&n) {
                        chain.push(n);
                    }
                } else if is(m, F_SOLID) && info(m).group == 0 {
                    ends.push((chain[k][1], n));
                }
            }
            k += 1;
            if chain.len() > 900 {
                return None;
            }
        }
        let (lo, hi) = (chain.iter().map(|c| c[1]).min()?, chain.iter().map(|c| c[1]).max()?);
        // It is held somewhere in its upper half, and what it touches further
        // down either hangs from it or keeps it from swinging.
        let half = (lo + hi) / 2;
        let from = ends.iter().filter(|e| e.0 > half).map(|e| e.0).min()?;
        if from - lo < SHORT {
            return None;
        }
        let mut load: Vec<Cell> = Vec::new();
        for (_, n) in ends.iter().filter(|e| e.0 <= half) {
            if !load.contains(n) {
                load.push(*n);
            }
        }
        let mut seen: std::collections::BTreeSet<usize> = load.iter().map(|&c| index(c)).collect();
        let mut k = 0;
        while k < load.len() {
            for n in around(load[k]) {
                let m = self.w.get(n);
                if !is(m, F_SOLID) || info(m).group != 0 || m == CHAIN && chain.contains(&n) || seen.contains(&index(n)) {
                    continue;
                }
                if m == CHAIN || !inside(n) {
                    // It hangs from more than one.
                    return None;
                }
                seen.insert(index(n));
                load.push(n);
            }
            k += 1;
            if load.len() > LOAD {
                return None;
            }
        }
        chain.retain(|c| c[1] < from);
        // Under a great weight it is all one, or it would only stretch.
        let parts = if load.len() > 260 { 1 } else { ((from - lo) / PART).clamp(1, 5) };
        let long = (from - lo + parts - 1) / parts;
        let doll = self.bodies.doll();
        let mut last: Option<u32> = None;
        for k in 0..parts {
            let (top, end) = (from - k * long, from - (k + 1) * long);
            let mut piece: Vec<(Cell, Mat)> = chain.iter().filter(|c| c[1] < top && (c[1] >= end || k == parts - 1)).map(|&c| (c, CHAIN)).collect();
            if k == parts - 1 {
                piece.extend(load.iter().map(|&c| (c, self.w.get(c))));
            }
            if piece.is_empty() {
                continue;
            }
            for (c, _) in &piece {
                self.w.put(index(*c), AIR, 0);
            }
            // It is joined in the middle of the links there.
            let row: Vec<&Cell> = chain.iter().filter(|c| c[1] == top - 1).collect();
            let n = row.len().max(1) as f32;
            let mid = row.iter().fold(V3::ZERO, |a, c| a + middle(**c)) * (1.0 / n);
            let at = v3(mid.x, top as f32, mid.z);
            let mut b = Body::from_world(&piece);
            b.doll = doll;
            b.met = 60;
            let id = self.bodies.add(b);
            self.bodies.hinges.push(Hinge { a: last, b: id, pa: at, pb: at, rest: M3::ONE, bend: 9.0, worn: 0 });
            last = Some(id);
        }
        Some(doll)
    }

    /// Where a swinging chain is at a height it had at rest, and the body there.
    fn link(&self, doll: u32, y: f32) -> Option<(usize, V3)> {
        let mut best: Option<(f32, usize, V3)> = None;
        for (k, b) in self.bodies.list.iter().enumerate().filter(|b| b.1.doll == doll) {
            // Where the links are in it, next to that height.
            let (mut lo, mut hi, mut mid, mut n) = (f32::MAX, f32::MIN, V3::ZERO, 0.0);
            for (c, m) in &b.cells {
                if *m == CHAIN {
                    let h = c[1] as f32;
                    (lo, hi) = (lo.min(h), hi.max(h + 1.0));
                    if (h - y).abs() < 2.0 {
                        mid += v3(c[0] as f32 + 0.5, 0.0, c[2] as f32 + 0.5);
                        n += 1.0;
                    }
                }
            }
            let off = (lo - y).max(y - hi).max(0.0);
            if n > 0.0 && off < best.as_ref().map_or(3.0, |b| b.0) {
                best = Some((off, k, v3(mid.x / n, y.clamp(lo, hi), mid.z / n)));
            }
        }
        best.map(|b| (b.1, b.2))
    }

    /// The link nearest to a point: of which chain, and how high up it.
    fn links_near(&self, p: V3, far: f32) -> Option<(u32, f32)> {
        let mut best = (far * far, None);
        for b in self.bodies.list.iter().filter(|b| b.doll != 0 && b.ink.is_none() && b.near(p, far)) {
            for (c, m) in &b.cells {
                let d = (b.outward(v3(c[0] as f32 + 0.5, c[1] as f32 + 0.5, c[2] as f32 + 0.5)) - p).len2();
                if *m == CHAIN && d < best.0 {
                    best = (d, Some((b.doll, c[1] as f32 + 0.5)));
                }
            }
        }
        best.1.filter(|b| self.bodies.hinges.iter().any(|h| self.bodies.get(h.b).is_some_and(|o| o.doll == b.0)))
    }

    /// What one can hold on to near a point, and the way there.
    fn hold(&self, p: V3, far: f32) -> Option<(Cell, V3)> {
        let c = cell(p);
        let r = far.ceil() as i32;
        let mut best = (far * far, None);
        for y in -3..=3 {
            for z in -r..=r {
                for x in -r..=r {
                    let n = [c[0] + x, c[1] + y, c[2] + z];
                    if holds(self.w.get(n)) {
                        let to = middle(n) - p;
                        let d = to.flat().len2() + to.y * to.y * 0.1;
                        if d < best.0 {
                            best = (d, Some((n, to)));
                        }
                    }
                }
            }
        }
        best.1
    }
}

impl Run {
    pub fn hangs(&self) -> bool {
        self.tricks.grip.is_some()
    }

    /// Lets go of whatever the player holds.
    pub fn let_go(&mut self) {
        if self.tricks.grip.take().is_some() {
            self.tricks.no_grip = 14;
        }
    }

    /// Takes hold of chains and vines, climbs and swings. Returns whether that
    /// is how the player gets about this tick.
    pub(crate) fn hanging(&mut self, i: &Input, wish: V3) -> bool {
        self.tricks.no_grip = self.tricks.no_grip.saturating_sub(1);
        let press = i.jump && !self.arm.held;
        let had = self.tricks.had;
        self.tricks.had = self.hero.hp;
        if self.arm.frozen > 0 || self.arm.dash > 0 || self.tricks.hook.is_some() || self.phase != Phase::Play {
            self.let_go();
            return false;
        }
        let fresh = self.tricks.grip.is_none();
        if fresh {
            // A press in the air takes hold of whatever is there. Whoever runs
            // goes past with the key held; whoever stands or falls catches on.
            let idle = i.jump && wish.len2() < 0.04 && (self.me.ground || self.me.v.y > -200.0 && self.me.v.y < 12.0);
            if self.tricks.no_grip > 0 || i.ahead < -0.3 || !(press && !self.me.ground || idle) || !self.catch() {
                return false;
            }
            self.arm.catches();
            self.arm.jumps_again(self.hero.class.stats().air_jumps + self.hero.boons[Boon::Feather as usize] as i32);
        }
        // A hard knock breaks the hold, and so does a dodge.
        let knocked = had - self.hero.hp > (self.hero.most() * 0.12).max(9.0);
        self.arm.held = i.jump;
        let back = i.ahead < -0.4 && i.side.abs() < 0.4;
        let leap = press && !fresh && !back && wish.len2() > 0.1;
        if knocked || i.dodge || leap || press && !fresh && back {
            self.let_go();
            if leap || i.dodge {
                let v = self.me.v;
                self.me.v = (v * 1.15 + wish * 42.0).at_most(170.0);
                self.me.v.y = v.y.clamp(0.0, 40.0) + if leap { JUMP * 0.88 } else { 20.0 };
                self.arm.sprung();
                if leap {
                    self.cue(Cue::Jump);
                }
            }
            self.me.ground = false;
            // A dodge goes on as one.
            return leap;
        }
        let on = match self.tricks.grip {
            Some(Grip::Swing(doll, y)) => self.swings(doll, y, i, wish, back),
            Some(Grip::Still) => self.clings(i, wish, back),
            None => false,
        };
        if !on {
            self.let_go();
        }
        true
    }

    fn catch(&mut self) -> bool {
        let hands = self.me.p + V3::UP * HANDS;
        let near = self.site.links_near(hands, REACH + 2.0);
        self.tricks.grip = if let Some((doll, y)) = near {
            Some(Grip::Swing(doll, y))
        } else if let Some((c, _)) = self.site.hold(hands, REACH) {
            let y = c[1] as f32 + 0.5;
            Some(match self.site.swing(c) {
                Some(doll) => {
                    // It takes up the speed of whoever comes flying.
                    if let Some((k, at)) = self.site.link(doll, y) {
                        let b = &mut self.site.bodies.list[k];
                        let at = b.outward(at);
                        b.push(at, self.me.v.flat() * WEIGHT * 0.6);
                    }
                    Grip::Swing(doll, y)
                }
                None => Grip::Still,
            })
        } else {
            None
        };
        if self.tricks.grip.is_some() {
            self.cue(Cue::Step);
        }
        self.tricks.grip.is_some()
    }

    fn swings(&mut self, doll: u32, y: f32, i: &Input, wish: V3, back: bool) -> bool {
        let mut to = y;
        if back {
            to -= SLIDE * DT;
        } else if i.jump {
            to += CLIMB * DT;
        }
        let Some((k, at)) = self.site.link(doll, to).or_else(|| (to > y).then(|| self.site.link(doll, y)).flatten()) else { return false };
        // The head stays under whatever it hangs from.
        let y = at.y;
        let b = &mut self.site.bodies.list[k];
        b.still = 0;
        let p = b.outward(at);
        let v = b.moving(p);
        let mut j = V3::UP * (-GRAVITY * WEIGHT * DT);
        if wish.len2() > 0.04 && !back {
            // Pushing along with the swing builds it up.
            let k = if v.dot(wish) > 4.0 { PUMP } else { LEAN };
            j += wish * (k * DT * (WEIGHT + b.mass * 0.5));
        }
        b.push(p, j);
        self.tricks.grip = Some(Grip::Swing(doll, y));
        // Whatever hangs below is no danger to whoever holds the chain.
        for b in self.site.bodies.list.iter_mut().filter(|b| b.doll == doll) {
            b.met = 30;
            b.mine = true;
            b.still = 0;
        }
        let side = V3::looking(self.yaw, 0.0) * -1.6;
        let goal = p - V3::UP * HANDS + side;
        self.me.v = ((goal - self.me.p) * (1.0 / DT)).at_most(320.0);
        let site = &self.site;
        let mut near = Near::new(&site.w, &site.bodies.list, self.me.mid(), 24.0);
        near.b.retain(|b| b.doll != doll);
        self.me.go(&near, 0.0, DT);
        self.lag *= 0.78;
        let off = goal - self.me.p;
        if off.len() > 15.0 {
            return false;
        }
        if off.len() > 2.5 {
            // The chain has to mind the walls that the player is up against.
            let b = &mut self.site.bodies.list[k];
            let j = off * (-9.0 * WEIGHT * DT);
            b.push(p, j);
            if off.y > 2.0 {
                self.tricks.grip = Some(Grip::Swing(doll, y - off.y.min(CLIMB * DT * 2.0)));
            }
        }
        let landed = self.me.ground;
        self.me.v = v;
        self.me.ground = landed;
        !(landed && (back || wish.len2() > 0.1 && !i.jump))
    }

    fn clings(&mut self, i: &Input, wish: V3, back: bool) -> bool {
        let hands = self.me.p + V3::UP * HANDS;
        let Some((_, to)) = self.site.hold(hands, REACH + 1.5) else {
            // Over the top, if there is one.
            if self.me.v.y > 0.0 {
                self.me.v = wish * 30.0 + V3::UP * 58.0;
            }
            return false;
        };
        let up = if back { -SLIDE } else if i.jump { CLIMB } else { 0.0 };
        let mut v = V3::ZERO;
        if to.flat().len() > self.me.r + 1.6 {
            v = to.flat().unit() * 26.0;
        }
        if !back {
            // Along it, but not away from it.
            let along = wish - to.flat().unit() * wish.dot(to.flat().unit()).min(0.0);
            v += along * 24.0;
        }
        v.y = up;
        self.me.v = v;
        let site = &self.site;
        let near = Near::new(&site.w, &site.bodies.list, self.me.mid(), 24.0);
        self.me.go(&near, 0.0, DT);
        self.lag *= 0.78;
        self.arm.walk += up.abs() * DT * 0.12;
        self.me.v.y = up;
        !(self.me.ground && (back || wish.len2() > 0.1 && !i.jump))
    }

    /// A chain one walks into gives way.
    pub(crate) fn brush(&mut self) {
        let Some(n) = self.me.bumped else { return };
        let p = self.me.p - n * (self.me.r + 1.0);
        for y in [2.5, 7.5, 12.5] {
            for s in [0.0, 1.8, -1.8] {
                let c = cell(p + V3::UP * y + v3(n.z, 0.0, n.x) * s);
                if self.site.w.get(c) == CHAIN {
                    if let Some(doll) = self.site.swing(c) {
                        if let Some((k, at)) = self.site.link(doll, c[1] as f32) {
                            let b = &mut self.site.bodies.list[k];
                            let at = b.outward(at);
                            b.push(at, n * (-24.0 * b.mass));
                        }
                    }
                    return;
                }
            }
        }
    }
}
