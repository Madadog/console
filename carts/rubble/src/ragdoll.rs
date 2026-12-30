//! Bodies gone limp: the dead, and those knocked off their feet.
//!
//! A doll is a few limbs joined by hinges that turn only so far. The limbs are
//! rigid bodies like any other, made of cells, so they lie in the grid, sink,
//! melt and are cut like the rest; `figures.rs` says how a sprite is cut into
//! them, and `limp.rs` who goes limp and when.
//!
//! A doll always hangs together. What comes off it is a doll of its own, of one
//! limb perhaps, so that everything left of somebody is kept, counted and
//! cleared away here. Its hinges never point at nothing: `mind_dolls` forgets
//! those whose limbs are gone, and `regrow` puts them on what is left of a limb.
//!
//! People walk right through the fallen, who don't pile up on each other: no
//! doorway or shaft is ever stopped up by them.

use crate::cells::*;
use crate::chains::*;
use crate::figures::*;
use crate::world::*;
use rapier2d::prelude::*;

/// Dolls and limbs there can be at once, and slots that are always left for
/// rubble. The oldest crumble to make room.
const DOLLS: usize = 26;
const LIMBS: usize = 72;
const SPARE: usize = 40;
/// With more limbs than this, the oldest dolls stiffen into one piece each.
const LIMP: usize = 40;
/// Dolls kept outside the window.
const AWAY: usize = 40;
/// Ticks for which whoever just fell is not cut any further by the same blow.
const FRESH: u8 = 9;
/// Ticks for which a corpse that a foe hurled hurts whoever it hits.
const HURLED: u8 = 80;
/// Ticks from one look at where a doll lies to the next, and looks after which
/// one that has hardly moved is put to sleep.
const LOOK: u32 = 12;
const LOOKS: u8 = 4;
/// The fastest that a limb which lies still may turn.
const TREMBLE: f32 = 1.5;
/// How far two limbs come apart before the hinge gives, in cells, and for how
/// many ticks.
const GAP: f32 = 3.5;
const WORN: u8 = 5;
/// The fastest that anything sets a limb going.
const FASTEST: f32 = 420.0;

/// Whether a body is part of a doll.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) enum Limb {
    #[default]
    No,
    Dead,
    /// Just fallen, for so many more ticks.
    Fresh(u8),
    /// Of someone who will get up again: nothing cuts it.
    Live,
    /// Hurled by a foe, for so many more ticks: only then do limbs hurt.
    Hurled(u8),
}

impl Limb {
    /// Whether anyone may pick it up, or swallow it.
    pub(crate) fn free(self) -> bool {
        self != Limb::Live
    }

    /// Whether it does the player no harm.
    pub(crate) fn soft(self) -> bool {
        !matches!(self, Limb::No | Limb::Hurled(_))
    }
}

#[derive(Clone)]
struct Part {
    slot: u8,
    /// Tells the body from another one that took its slot.
    rb: RigidBodyHandle,
    /// Where it last was when somebody looked.
    mark: Place,
}

/// A hinge between two limbs, at a point in the picture of each.
#[derive(Clone)]
struct Hinge {
    a: usize,
    b: usize,
    pa: (f32, f32),
    pb: (f32, f32),
    bend: (f32, f32),
    joint: Option<ImpulseJointHandle>,
    worn: u8,
}

#[derive(Clone)]
pub(crate) struct Doll {
    pub(crate) id: u32,
    /// The trunk comes first.
    parts: Vec<Part>,
    hinges: Vec<Hinge>,
    live: bool,
    /// The change of speed its hinges bear.
    hold: f32,
    age: u32,
    still: u8,
    /// The hardest knock its trunk took since `take_jolt`.
    jolt: f32,
}

/// A doll outside the window.
#[derive(Clone)]
struct Away {
    id: u32,
    parts: Vec<(Dormant, Vec<u32>)>,
    hinges: Vec<Hinge>,
    hold: f32,
    age: u32,
}

#[derive(Clone, Default)]
pub(crate) struct Dolls {
    all: Vec<Doll>,
    away: Vec<Away>,
    ids: u32,
}

/// How a doll starts out.
pub(crate) struct Fall {
    /// The top left corner of its picture.
    pub(crate) corner: (f32, f32),
    pub(crate) v: Vector,
    pub(crate) spin: f32,
    pub(crate) hold: f32,
    pub(crate) live: bool,
}

/// Groups the `n` limbs that hinges hold together: a number for each.
fn families(n: usize, hinges: &[Hinge]) -> Vec<usize> {
    let mut kin: Vec<usize> = (0..n).collect();
    for h in hinges {
        let (from, to) = (kin[h.a].max(kin[h.b]), kin[h.a].min(kin[h.b]));
        kin.iter_mut().filter(|k| **k == from).for_each(|k| *k = to);
    }
    kin
}

impl World {
    // ----------------------------------------------------------- making one

    /// Lays out a doll. Nothing comes of it if there is no room for it.
    pub(crate) fn add_doll(&mut self, cuts: Vec<Cut>, knots: Vec<Knot>, how: &Fall) -> Option<u32> {
        self.make_room(cuts.len());
        if self.bodies.iter().filter(|b| b.is_none()).count() < cuts.len() + SPARE / 4 {
            return None;
        }
        let state = if how.live { Limb::Live } else { Limb::Fresh(FRESH) };
        let mid = |c: &Cut| {
            let (cx, cy) = center(&c.cells, c.w);
            (how.corner.0 + c.corner.0 as f32 + cx, how.corner.1 + c.corner.1 as f32 + cy)
        };
        let (tx, ty) = mid(cuts.first()?);
        let corners: Vec<(i32, i32)> = cuts.iter().map(|c| c.corner).collect();
        // Which part each cut became: a limb with nothing in it is none.
        let mut parts = Vec::new();
        let mut at = Vec::new();
        for c in cuts {
            let (x, y) = mid(&c);
            let v = how.v + Vector::new(-(y - ty), x - tx) * how.spin;
            let Some(s) = self.add_body(c.w, c.h, c.cells, Place::at(x, y), v, how.spin, None) else {
                at.push(None);
                continue;
            };
            at.push(Some(parts.len()));
            self.bodies[s].as_mut().unwrap().px = c.px;
            parts.push(self.as_part(s, state, parts.is_empty()));
        }
        if parts.is_empty() {
            return None;
        }
        let put = |i: usize, p: (f32, f32)| (p.0 - corners[i].0 as f32, p.1 - corners[i].1 as f32);
        let hinges = knots.iter().filter_map(|k| Some(Hinge { a: at[k.a]?, b: at[k.b]?, pa: put(k.a, k.at), pb: put(k.b, k.at), bend: k.bend, joint: None, worn: 0 }));
        let hinges = hinges.collect();
        self.dolls.ids += 1;
        let id = self.dolls.ids;
        self.dolls.all.push(Doll { id, parts, hinges, live: how.live, hold: how.hold, age: 0, still: 0, jolt: 0.0 });
        self.hinge(self.dolls.all.len() - 1);
        Some(id)
    }

    /// Makes a limb of a body.
    fn as_part(&mut self, s: usize, state: Limb, trunk: bool) -> Part {
        (self.grid.lax[s], self.grid.limp[s]) = (true, true);
        (self.grid.thin[s], self.grid.slight[s]) = (false, false);
        let b = self.bodies[s].as_mut().unwrap();
        b.limb = state;
        b.thrown = 60;
        b.cool = b.cool.min(4);
        let phys = &mut *self.phys;
        let rb = &mut phys.bodies[b.rb];
        drowse(rb, false);
        rb.set_linear_damping(0.1);
        if let Some(c) = phys.colliders.get_mut(b.collider) {
            c.set_collision_groups(groups(LIMB, TERRAIN | BODIES | PLANKS));
            if !trunk {
                // Heavier to turn than a sliver is, which keeps the solver calm.
                rb.set_additional_mass_properties(MassProperties::new(Vector::ZERO, 0.0, c.mass() * 5.0), true);
            }
        }
        Part { slot: s as u8, rb: b.rb, mark: b.pose }
    }

    /// Makes whatever hinges a doll lacks.
    fn hinge(&mut self, d: usize) {
        for h in &mut self.dolls.all[d].hinges {
            h.joint = h.joint.filter(|j| self.phys.impulse_joints.contains(*j));
        }
        for i in 0..self.dolls.all[d].hinges.len() {
            let doll = &self.dolls.all[d];
            let h = &doll.hinges[i];
            if h.joint.is_some() {
                continue;
            }
            let hook = |p: usize, at: (f32, f32)| self.bodies[doll.parts[p].slot as usize].as_ref().map(|b| (b.rb, Vector::new(at.0 - b.cx, at.1 - b.cy)));
            let (Some((a, pa)), Some((b, pb))) = (hook(h.a, h.pa), hook(h.b, h.pb)) else { continue };
            let joint = RevoluteJointBuilder::new().local_anchor1(pa).local_anchor2(pb).limits([h.bend.0, h.bend.1]).contacts_enabled(false);
            self.dolls.all[d].hinges[i].joint = Some(self.phys.insert_impulse_joint(a, b, joint));
        }
    }

    // ------------------------------------------------------------ asking after it

    fn doll(&self, id: u32) -> Option<&Doll> {
        self.dolls.all.iter().find(|d| d.id == id)
    }

    /// Where a doll's trunk is, how it is turned and how it moves.
    pub(crate) fn trunk(&self, id: u32) -> Option<(Place, Vector)> {
        let p = self.doll(id)?.parts.first()?;
        let rb = self.phys.bodies.get(p.rb)?;
        Some((Place::of(rb), rb.linvel()))
    }

    /// The hardest knock a doll's trunk took since this was last asked.
    pub(crate) fn take_jolt(&mut self, id: u32) -> f32 {
        self.dolls.all.iter_mut().find(|d| d.id == id).map_or(0.0, |d| std::mem::take(&mut d.jolt))
    }

    /// Dolls of those who live, and all limbs in the window; and how many of
    /// them hinges hold together, for the tests.
    pub(crate) fn dolls(&self) -> (usize, usize, usize) {
        let all = &self.dolls.all;
        (all.iter().filter(|d| d.live).count(), all.iter().map(|d| d.parts.len()).sum(), all.iter().map(|d| d.hinges.len()).sum())
    }

    /// Whether every hinge joins two limbs that are there, with a joint that
    /// is; and the most that any of them gapes.
    #[cfg(test)]
    pub(crate) fn dolls_whole(&self) -> (bool, f32) {
        let mut gap = 0.0f32;
        let ok = self.dolls.all.iter().all(|d| {
            d.parts.iter().all(|p| self.bodies[p.slot as usize].as_ref().is_some_and(|b| b.rb == p.rb && b.limb != Limb::No))
                && d.hinges.iter().all(|h| {
                    gap = gap.max(self.gape(d, h).unwrap_or(99.0));
                    h.joint.is_some_and(|j| self.phys.impulse_joints.contains(j))
                })
                && families(d.parts.len(), &d.hinges).iter().all(|k| *k == 0)
        });
        (ok && self.phys.impulse_joints().count() >= self.dolls.all.iter().map(|d| d.hinges.len()).sum(), gap)
    }

    /// Where a hinge of a doll is.
    #[cfg(test)]
    pub(crate) fn joint_at(&self, id: u32, i: usize) -> Option<(f32, f32)> {
        let d = self.doll(id)?;
        let h = d.hinges.get(i)?;
        let b = self.bodies[d.parts[h.a].slot as usize].as_ref()?;
        Some(b.pose.out(h.pa.0 - b.cx, h.pa.1 - b.cy))
    }

    /// How far apart the two sides of a hinge are.
    fn gape(&self, d: &Doll, h: &Hinge) -> Option<f32> {
        let end = |p: usize, at: (f32, f32)| {
            let b = self.bodies[d.parts[p].slot as usize].as_ref()?;
            Some(Place::of(self.phys.bodies.get(b.rb)?).out(at.0 - b.cx, at.1 - b.cy))
        };
        let (a, b) = (end(h.a, h.pa)?, end(h.b, h.pb)?);
        Some((a.0 - b.0).hypot(a.1 - b.1))
    }

    // ------------------------------------------------------------ handling it

    /// Changes how fast all of a doll goes.
    pub(crate) fn fling(&mut self, id: u32, dv: Vector) {
        let Some(d) = self.dolls.all.iter_mut().find(|d| d.id == id) else { return };
        d.still = 0;
        for p in &d.parts {
            if let Some(rb) = self.phys.bodies.get_mut(p.rb) {
                let v = rb.linvel() + dv;
                rb.set_linvel(v * (FASTEST / v.length().max(1.0)).min(1.0), true);
            }
        }
    }

    /// Sends everything that hangs on a limb off at `v`, as a foe throws it.
    /// Returns whether the body in that slot is a limb at all.
    pub(crate) fn hurl_doll(&mut self, slot: usize, v: Vector) -> bool {
        let Some(d) = self.dolls.all.iter_mut().find(|d| d.parts.iter().any(|p| p.slot as usize == slot)) else { return false };
        d.still = 0;
        for p in &d.parts {
            if let Some(b) = self.bodies[p.slot as usize].as_mut().filter(|b| b.rb == p.rb && b.limb.free()) {
                (b.limb, b.thrown) = (Limb::Hurled(HURLED), 0);
                self.phys.bodies[b.rb].set_linvel(v, true);
            }
        }
        true
    }

    /// Whoever was knocked down is dead, and what is left lies there for good.
    /// `turn` gives each cell another material, if they turned to something.
    pub(crate) fn let_die(&mut self, id: u32, hold: f32, turn: Option<&dyn Fn(i32, u16) -> u16>) {
        let Some(d) = self.dolls.all.iter_mut().find(|d| d.id == id) else { return };
        (d.live, d.hold, d.age) = (false, hold, 0);
        for p in &d.parts {
            let Some(b) = self.bodies[p.slot as usize].as_mut().filter(|b| b.rb == p.rb) else { continue };
            b.limb = Limb::Fresh(FRESH);
            for i in (0..b.cells.len()).filter(|_| turn.is_some()) {
                if b.cells[i] != 0 {
                    b.set(i, turn.unwrap()(i as i32, b.cells[i]));
                }
            }
        }
    }

    /// Takes a doll out of the world, limbs and all.
    pub(crate) fn drop_doll(&mut self, id: u32) {
        let Some(d) = self.dolls.all.iter().position(|d| d.id == id) else { return };
        self.take_down(d, false);
    }

    fn take_down(&mut self, d: usize, crumbs: bool) {
        for p in self.dolls.all.swap_remove(d).parts {
            let s = p.slot as usize;
            if self.bodies[s].as_ref().is_none_or(|b| b.rb != p.rb) {
                continue;
            }
            if let Some(d) = self.put_away(s) {
                // One cell in four is enough to show that something was there.
                let few: Vec<u16> = d.cells.iter().enumerate().map(|(i, &c)| if i % 4 == 0 { c } else { 0 }).collect();
                if crumbs {
                    let (cx, cy) = center(&d.cells, d.w);
                    self.crumble(&few, d.w, &d.place, cx, cy, Vector::ZERO);
                }
            }
        }
    }

    // ------------------------------------------------------------- tearing it

    /// Breaks hinge `i` of a doll. What came off flies up, and bleeds.
    fn tear(&mut self, d: usize, i: usize) {
        let h = self.dolls.all[d].hinges.swap_remove(i);
        if let Some(j) = h.joint {
            self.phys.remove_impulse_joint(j);
        }
        let limb = &self.dolls.all[d].parts[h.b];
        if let Some(b) = &self.bodies[limb.slot as usize] {
            let (x, y) = b.pose.out(h.pb.0 - b.cx, h.pb.1 - b.cy);
            let drips = b.cells.iter().find(|c| **c != 0).map_or(EMPTY, |&c| info((c >> 8) as Mat).debris);
            if drips != EMPTY {
                self.spray(x, y, drips, 4, 70.0);
            }
            self.fx.push(Fx::Crack(x, y, 5));
        }
        self.part_ways(d);
    }

    /// Tears each hinge of a doll with a chance of `odds`, and throws what
    /// comes off by `kick`.
    pub(crate) fn rip(&mut self, id: u32, kick: Vector, odds: f32) {
        let mut i = 0;
        while let Some(d) = self.dolls.all.iter().position(|d| d.id == id && i < d.hinges.len()) {
            if (self.grid.rand() & 1023) as f32 / 1024.0 < odds {
                self.tear_off(d, i, kick);
            } else {
                i += 1;
            }
        }
    }

    /// Takes one limb of a doll clean off.
    pub(crate) fn sever(&mut self, id: u32, kick: Vector) {
        let Some(d) = self.dolls.all.iter().position(|d| d.id == id && !d.hinges.is_empty()) else { return };
        let i = self.grid.rand() as usize % self.dolls.all[d].hinges.len();
        self.tear_off(d, i, kick);
    }

    /// Tears a hinge, and sends what hung on it spinning away.
    fn tear_off(&mut self, d: usize, i: usize, kick: Vector) {
        let doll = &self.dolls.all[d];
        let limb = doll.parts[doll.hinges[i].b].rb;
        self.tear(d, i);
        let r = self.grid.rand();
        if let Some(rb) = self.phys.bodies.get_mut(limb) {
            let (jx, jy) = ((r & 127) as f32 - 63.0, (r >> 7 & 63) as f32);
            rb.set_linvel(rb.linvel() + kick + Vector::new(jx, -jy), true);
            rb.set_angvel(rb.angvel() + jx * 0.12, true);
        }
    }

    /// A blast pulls limbs off those that lie near.
    pub(crate) fn blast_dolls(&mut self, x: f32, y: f32, r: f32) {
        let near = |w: &World, d: &Doll| {
            let b = w.bodies[d.parts.first()?.slot as usize].as_ref()?;
            let far = (b.pose.x - x).hypot(b.pose.y - y);
            (!d.live && far < r * 1.4).then_some((d.id, 0.8 * (1.0 - far / (r * 1.4))))
        };
        let hit: Vec<_> = self.dolls.all.iter().filter_map(|d| near(self, d)).collect();
        for (id, odds) in hit {
            self.rip(id, Vector::ZERO, odds);
        }
    }

    /// A blade or the like broke a cell of a limb: a hinge there goes too.
    pub(crate) fn nick(&mut self, slot: usize, x: i32, y: i32) {
        let Some(d) = self.dolls.all.iter().position(|d| d.parts.iter().any(|p| p.slot as usize == slot)) else { return };
        let doll = &self.dolls.all[d];
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        let cut = doll.hinges.iter().position(|h| {
            let (p, at) = if doll.parts[h.a].slot as usize == slot { (h.a, h.pa) } else { (h.b, h.pb) };
            doll.parts[p].slot as usize == slot && self.bodies[slot].as_ref().is_some_and(|b| {
                let (hx, hy) = b.pose.out(at.0 - b.cx, at.1 - b.cy);
                (hx - x).hypot(hy - y) < 1.4
            })
        });
        if let Some(i) = cut {
            self.tear(d, i);
        }
    }

    /// A limb was stopped short, or struck.
    pub(crate) fn jolted(&mut self, slot: usize, jolt: f32) {
        let Some(d) = self.dolls.all.iter().position(|d| d.parts.iter().any(|p| p.slot as usize == slot)) else { return };
        let doll = &mut self.dolls.all[d];
        let limb = doll.parts.iter().position(|p| p.slot as usize == slot).unwrap();
        if limb == 0 {
            doll.jolt = doll.jolt.max(jolt);
        }
        if limb == 0 && jolt > 130.0 {
            let p = self.bodies[slot].as_ref().map_or((0.0, 0.0), |b| (b.pose.x, b.pose.y));
            self.fx.push(Fx::Thud(p.0, p.1, jolt * 0.7));
        }
        if doll.live || jolt < doll.hold {
            return;
        }
        let own: Vec<usize> = (0..doll.hinges.len()).filter(|&i| doll.hinges[i].a == limb || doll.hinges[i].b == limb).collect();
        if !own.is_empty() {
            let i = own[self.grid.rand() as usize % own.len()];
            self.tear(d, i);
        }
    }

    /// Makes dolls of their own of what no longer hangs on the trunk.
    fn part_ways(&mut self, d: usize) {
        let kin = families(self.dolls.all[d].parts.len(), &self.dolls.all[d].hinges);
        if kin.iter().all(|k| *k == 0) {
            return;
        }
        let doll = &mut self.dolls.all[d];
        let (hold, age, live) = (doll.hold, doll.age, doll.live);
        let (parts, hinges) = (std::mem::take(&mut doll.parts), std::mem::take(&mut doll.hinges));
        // The family each limb goes with, and its place there.
        let mut out: Vec<(usize, Vec<Part>, Vec<Hinge>)> = Vec::new();
        let mut place = Vec::new();
        for (p, &k) in parts.into_iter().zip(&kin) {
            let f = out.iter().position(|o| o.0 == k).unwrap_or_else(|| {
                out.push((k, Vec::new(), Vec::new()));
                out.len() - 1
            });
            place.push(out[f].1.len());
            out[f].1.push(p);
        }
        for mut h in hinges {
            let f = out.iter().position(|o| o.0 == kin[h.a]).unwrap();
            (h.a, h.b) = (place[h.a], place[h.b]);
            out[f].2.push(h);
        }
        for (k, parts, hinges) in out {
            if k == 0 {
                (self.dolls.all[d].parts, self.dolls.all[d].hinges) = (parts, hinges);
            } else {
                self.dolls.ids += 1;
                self.dolls.all.push(Doll { id: self.dolls.ids, parts, hinges, live, hold, age, still: 0, jolt: 0.0 });
            }
        }
    }

    /// The body `old` was broken up into `pieces`, or only lost a few cells.
    /// `find` gives the slot and the picture point that a point in the old
    /// picture is now at.
    pub(crate) fn regrow(&mut self, old: RigidBodyHandle, pieces: &[u8], find: impl Fn(f32, f32) -> Option<(u8, f32, f32)>) {
        let Some(d) = self.dolls.all.iter().position(|d| d.parts.iter().any(|p| p.rb == old)) else { return };
        let i = self.dolls.all[d].parts.iter().position(|p| p.rb == old).unwrap();
        // The most of it stays the limb it was.
        let mut pieces = pieces.to_vec();
        pieces.sort_by_key(|&s| std::cmp::Reverse(self.bodies[s as usize].as_ref().map_or(0, |b| b.count())));
        let fresh: Vec<Part> = pieces.iter().enumerate().map(|(n, &s)| self.as_part(s as usize, Limb::Dead, i == 0 && n == 0)).collect();
        let doll = &mut self.dolls.all[d];
        let n = doll.parts.len();
        let index = |s: u8| pieces.iter().position(|p| *p == s).map(|k| if k == 0 { i } else { n + k - 1 });
        doll.hinges.retain_mut(|h| {
            for (limb, at) in [(&mut h.a, &mut h.pa), (&mut h.b, &mut h.pb)] {
                if *limb == i {
                    let Some((s, x, y)) = find(at.0, at.1) else { return false };
                    let Some(k) = index(s) else { return false };
                    (*limb, *at) = (k, (x, y));
                }
            }
            true
        });
        doll.still = 0;
        let mut fresh = fresh.into_iter();
        match fresh.next() {
            Some(p) => doll.parts[i] = p,
            None => return self.forget(d, &[i]),
        }
        self.dolls.all[d].parts.extend(fresh);
        self.hinge(d);
        self.part_ways(d);
    }

    /// Strikes limbs off a doll's list, with their hinges.
    fn forget(&mut self, d: usize, gone: &[usize]) {
        let doll = &mut self.dolls.all[d];
        doll.hinges.retain(|h| !gone.contains(&h.a) && !gone.contains(&h.b));
        let place = |i: usize| i - gone.iter().filter(|g| **g < i).count();
        for h in &mut doll.hinges {
            (h.a, h.b) = (place(h.a), place(h.b));
        }
        let mut i = 0;
        doll.parts.retain(|_| {
            i += 1;
            !gone.contains(&(i - 1))
        });
        if doll.parts.is_empty() {
            self.dolls.all.swap_remove(d);
        } else {
            self.part_ways(d);
        }
    }

    // ----------------------------------------------------------- fire and frost

    /// Flames lick at pixel `i` of a limb. Flesh and bone char, and what is
    /// charred burns away; the rest catches as it always does.
    pub(crate) fn sear(&mut self, s: usize, i: usize, x: i32, y: i32) {
        let r = self.grid.rand();
        let Some(b) = self.bodies[s].as_mut().filter(|b| b.limb != Limb::Live) else { return };
        let m = (b.cells[i] >> 8) as Mat;
        if !matches!(m, FLESH | BONE | SLIME) {
            return;
        }
        let dark = b.px[i] == CHAR;
        if !dark {
            b.px[i] = CHAR;
        } else if r.is_multiple_of(5) {
            b.set(i, cell(EMBER, 9));
            b.embers += 1;
        }
        if r >> 4 & 3 != 0 && self.grid.mat(x, y - 1) == EMPTY {
            self.grid.set_mat(x, y - 1, FIRE);
        }
    }

    /// A doll that burned is half charred, and smoulders in a few places.
    pub(crate) fn kindle(&mut self, id: u32) {
        let Some(d) = self.dolls.all.iter().find(|d| d.id == id) else { return };
        for p in &d.parts {
            let Some(b) = self.bodies[p.slot as usize].as_mut() else { continue };
            for i in 0..b.cells.len() {
                let r = self.grid.rand();
                if !matches!((b.cells[i] >> 8) as Mat, FLESH | BONE | LINEN | WOOD | FUNGUS) || r & 3 > 1 {
                    continue;
                }
                b.px[i] = CHAR;
                if r >> 2 & 15 == 0 {
                    b.set(i, cell(EMBER, 9));
                    b.embers += 1;
                }
            }
        }
    }

    /// Cold gets into the limbs around a point: they turn to ice, and go stiff
    /// as they lie.
    pub(crate) fn frost_limbs(&mut self, x: f32, y: f32, r: f32) {
        for d in 0..self.dolls.all.len() {
            if self.dolls.all[d].live {
                continue;
            }
            let mut stiff = Vec::new();
            for (i, p) in self.dolls.all[d].parts.iter().enumerate() {
                let Some(b) = self.bodies[p.slot as usize].as_mut().filter(|b| (b.pose.x - x).hypot(b.pose.y - y) < r + 2.0) else { continue };
                stiff.push(i);
                for i in 0..b.cells.len() {
                    if !matches!((b.cells[i] >> 8) as Mat, EMPTY | ICE) {
                        let was = b.px[i];
                        b.set(i, cell(ICE, (b.cells[i] as u8 & 15) / 2 + 5));
                        // It still shows through.
                        let mix = |k: u32| (((was >> k & 255) + 2 * (b.px[i] >> k & 255)) / 3) << k;
                        b.px[i] = mix(0) | mix(8) | mix(16) | 255 << 24;
                    }
                }
            }
            if stiff.is_empty() {
                continue;
            }
            let doll = &mut self.dolls.all[d];
            doll.hold = doll.hold.min(hold(ICE));
            for h in doll.hinges.iter_mut().filter(|h| stiff.contains(&h.a) || stiff.contains(&h.b)) {
                let turn = |p: usize| self.phys.bodies.get(doll.parts[p].rb).map_or(0.0, |rb| rb.rotation().angle());
                let a = turn(h.b) - turn(h.a);
                let a = a.sin().atan2(a.cos());
                h.bend = (a - 0.06, a + 0.06);
                if let Some(j) = h.joint.and_then(|j| self.phys.impulse_joints.get_mut(j, false)) {
                    j.data.set_limits(JointAxis::AngX, [h.bend.0, h.bend.1]);
                }
            }
        }
    }

    // ------------------------------------------------------------------ tick

    /// Keeps the dolls true to the world: called after the physics.
    pub(crate) fn mind_dolls(&mut self) {
        let tick = self.grid.tick;
        let mut d = 0;
        while d < self.dolls.all.len() {
            let doll = &mut self.dolls.all[d];
            doll.age += 1;
            // Swallowed, picked up, eaten away: whatever is gone is forgotten.
            let gone: Vec<usize> = (0..doll.parts.len()).filter(|&i| self.bodies[doll.parts[i].slot as usize].as_ref().is_none_or(|b| b.rb != doll.parts[i].rb)).collect();
            if !gone.is_empty() {
                self.forget(d, &gone);
                continue;
            }
            for p in &doll.parts {
                let b = self.bodies[p.slot as usize].as_mut().unwrap();
                b.limb = match b.limb {
                    Limb::Fresh(0) | Limb::Hurled(0) => Limb::Dead,
                    Limb::Fresh(n) => Limb::Fresh(n - 1),
                    Limb::Hurled(n) => Limb::Hurled(n - 1),
                    l => l,
                };
            }
            // A wedged limb can tremble for good, faster than the physics lets
            // anything sleep, whatever it was told.
            if doll.still == LOOKS {
                for p in &doll.parts {
                    if self.phys.bodies.get(p.rb).is_some_and(|b| !b.is_sleeping() && b.angvel().abs() > TREMBLE) {
                        let b = &mut self.phys.bodies[p.rb];
                        b.set_angvel(b.angvel().clamp(-TREMBLE, TREMBLE), false);
                    }
                }
            }
            if (tick + doll.id).is_multiple_of(LOOK) {
                self.rest_doll(d);
            }
            if self.dolls.all[d].still == 0 && !self.dolls.all[d].live {
                if let Some(i) = self.overstretched(d) {
                    self.tear(d, i);
                    continue;
                }
            }
            d += 1;
        }
        if tick.is_multiple_of(8) {
            self.make_room(0);
        }
    }

    /// A hinge that has gaped for too long.
    fn overstretched(&mut self, d: usize) -> Option<usize> {
        for i in 0..self.dolls.all[d].hinges.len() {
            let doll = &self.dolls.all[d];
            let wide = self.gape(doll, &doll.hinges[i]).is_some_and(|g| g > GAP);
            let h = &mut self.dolls.all[d].hinges[i];
            h.worn = if wide { h.worn + 1 } else { 0 };
            if h.worn > WORN {
                return Some(i);
            }
        }
        None
    }

    /// Lets a doll fall asleep that lies still, even if it trembles.
    fn rest_doll(&mut self, d: usize) {
        let doll = &mut self.dolls.all[d];
        let mut moved = 0.0f32;
        for p in &mut doll.parts {
            let at = self.phys.bodies.get(p.rb).map_or(p.mark, Place::of);
            moved = moved.max((at.x - p.mark.x).abs() + (at.y - p.mark.y).abs() + (at.sin - p.mark.sin).abs() * 2.0);
            p.mark = at;
        }
        let was = doll.still;
        doll.still = if moved < 0.8 { (was + 1).min(LOOKS) } else { 0 };
        if (was == LOOKS) != (doll.still == LOOKS) {
            for p in &doll.parts {
                if let Some(rb) = self.phys.bodies.get_mut(p.rb) {
                    drowse(rb, doll.still == LOOKS);
                }
            }
        }
    }

    /// Keeps to what there is room for, with `more` limbs on the way: the
    /// oldest that lie still stiffen, and the oldest of all crumble.
    fn make_room(&mut self, more: usize) {
        for _ in 0..12 {
            let (n, limbs) = (self.dolls.all.len(), self.dolls().1 + more);
            let tight = limbs > LIMBS || self.bodies.iter().filter(|b| b.is_none()).count() < SPARE + more;
            let oldest = |lying: bool| (0..n).filter(|&d| !self.dolls.all[d].live && (!lying || self.lies_still(d))).max_by_key(|&d| self.dolls.all[d].age);
            if n > DOLLS {
                let Some(d) = oldest(false) else { return };
                self.take_down(d, true);
            } else if let Some(d) = oldest(true).filter(|_| limbs > LIMP || tight) {
                self.stiffen(d);
            } else if let Some(d) = oldest(false).filter(|_| tight) {
                self.take_down(d, true);
            } else {
                return;
            }
        }
    }

    /// Whether a doll has several limbs, all of them at rest.
    fn lies_still(&self, d: usize) -> bool {
        let d = &self.dolls.all[d];
        let calm = |p: &Part| self.bodies[p.slot as usize].as_ref().is_some_and(|b| b.whole() && !b.far) && self.phys.bodies.get(p.rb).is_some_and(|rb| rb.is_sleeping());
        d.parts.len() > 1 && d.parts.iter().all(calm)
    }

    /// Makes one body of a doll, as it lies.
    fn stiffen(&mut self, d: usize) {
        let parts = &self.dolls.all[d].parts;
        let all: Vec<(i32, i32, u16, u32)> = parts.iter().filter_map(|p| self.bodies[p.slot as usize].as_ref()).flat_map(|b| b.lying_px()).collect();
        let (hold, age) = (self.dolls.all[d].hold, self.dolls.all[d].age);
        self.take_down(d, false);
        let (Some(x0), Some(y0)) = (all.iter().map(|c| c.0).min(), all.iter().map(|c| c.1).min()) else { return };
        let (w, h) = (all.iter().map(|c| c.0).max().unwrap() - x0 + 1, all.iter().map(|c| c.1).max().unwrap() - y0 + 1);
        if w > 120 || h > 120 {
            return;
        }
        let (mut cells, mut px) = (vec![0; (w * h) as usize], vec![0; (w * h) as usize]);
        for (x, y, c, p) in all {
            let i = ((y - y0) * w + x - x0) as usize;
            (cells[i], px[i]) = (c, p);
        }
        let (cx, cy) = center(&cells, w);
        if let Some(s) = self.add_body(w, h, cells, Place::at(x0 as f32 + cx, y0 as f32 + cy), Vector::ZERO, 0.0, None) {
            self.bodies[s].as_mut().unwrap().px = px;
            self.dolls.ids += 1;
            let part = self.as_part(s, Limb::Dead, true);
            self.dolls.all.push(Doll { id: self.dolls.ids, parts: vec![part], hinges: Vec::new(), live: false, hold, age, still: 0, jolt: 0.0 });
        }
    }

    // ------------------------------------------------------------- streaming

    /// Puts away the dolls that won't fit in the window that is to come. Those
    /// of the living are only given up: whoever it was stands up again.
    pub(crate) fn rest_dolls(&mut self, nx: i32, ny: i32) {
        let fits = |w: &World, p: &Part| {
            w.bodies[p.slot as usize].as_ref().is_some_and(|b| {
                let (at, r) = (Place::of(&w.phys.bodies[b.rb]), b.w.max(b.h) + 4);
                let (x, y) = (at.x as i32 - nx, at.y as i32 - ny);
                x >= r && y >= r && x + r < w.grid.n && y + r < w.grid.n
            })
        };
        for d in (0..self.dolls.all.len()).rev() {
            if self.dolls.all[d].parts.iter().all(|p| fits(self, p)) {
                continue;
            }
            if self.dolls.all[d].live {
                self.take_down(d, false);
                continue;
            }
            let doll = self.dolls.all.swap_remove(d);
            let mut parts = Vec::new();
            for p in &doll.parts {
                let px = self.bodies[p.slot as usize].as_ref().map(|b| b.px.clone());
                let Some((d, px)) = self.put_away(p.slot as usize).zip(px) else { continue };
                parts.push((d, px));
            }
            if parts.len() == doll.parts.len() {
                let hinges = doll.hinges.into_iter().map(|h| Hinge { joint: None, ..h }).collect();
                self.dolls.away.push(Away { id: doll.id, parts, hinges, hold: doll.hold, age: doll.age });
            }
        }
        let n = self.dolls.away.len();
        self.dolls.away.drain(..n.saturating_sub(AWAY));
    }

    /// Brings back the dolls that lie wholly inside the window.
    pub(crate) fn rouse_dolls(&mut self) {
        let mut i = 0;
        while i < self.dolls.away.len() {
            let a = &self.dolls.away[i];
            let fits = a.parts.iter().all(|(d, _)| self.grid.holds(d.place.x as i32, d.place.y as i32, d.place.x as i32, d.place.y as i32, d.reach + 12));
            if !fits || self.bodies.iter().filter(|b| b.is_none()).count() < a.parts.len() + SPARE / 4 {
                i += 1;
                continue;
            }
            let a = self.dolls.away.swap_remove(i);
            let mut parts = Vec::new();
            for (n, (d, px)) in a.parts.into_iter().enumerate() {
                if let Some(s) = self.bring_back(d) {
                    self.bodies[s].as_mut().unwrap().px = px;
                    parts.push(self.as_part(s, Limb::Dead, n == 0));
                }
            }
            self.dolls.all.push(Doll { id: a.id, parts, hinges: a.hinges, live: false, hold: a.hold, age: a.age, still: 0, jolt: 0.0 });
            self.hinge(self.dolls.all.len() - 1);
        }
    }
}

/// How slow a limb must be to fall asleep, and for how long, and what slows it
/// down. One that gets nowhere may tremble as much as it likes. It is the
/// physics that puts it to sleep, along with all it touches.
fn drowse(rb: &mut RigidBody, soon: bool) {
    let a = rb.activation_mut();
    (a.normalized_linear_threshold, a.angular_threshold, a.time_until_sleep) = if soon { (1.5, 9.0, 0.3) } else { (0.25, 1.0, 1.0) };
    rb.set_angular_damping(if soon { 20.0 } else { 2.0 });
}

/// The colour of what is burnt, as R, G, B, A bytes.
const CHAR: u32 = 0xFF1E_1A20;
