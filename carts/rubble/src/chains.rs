//! Chains, bridges of planks, and what hangs from them.
//!
//! A chain is a row of small rapier bodies joined end to end, from its top
//! (hooked into a wall, or onto a body) to its bottom (a load, or nothing).
//! Iron links are not in the grid: blades and flames find them by position.
//! The planks of a bridge are links too, but those are bodies like any other,
//! with cells, so they can be walked on, cut and burned.
//!
//! Joints never point at nothing. Whatever breaks a link, a load or a wall
//! goes through `part` or `retie`, which leave whole, shorter chains behind.

use crate::cells::*;
use crate::gen::{prop_cells, shade, Load};
use crate::world::*;
use rapier2d::prelude::*;

/// How long a link is, from joint to joint, or nearly.
pub const LINK: f32 = 5.5;
const LINK_MASS: f32 = 0.2;
/// A plank's cells, and the length it takes up in a bridge.
const PLANK: (i32, i32) = (13, 3);
const PLANK_LEN: f32 = 14.0;
/// Ticks that a chain which hangs from nothing lies about for.
const LITTER: u16 = 900;
/// Heat a link stands before it gives way. Fire adds 1 every fourth tick.
const MELT: u8 = 45;
/// The pull a chain bears for good, that of 60 times a stone cube of 6 by 6,
/// and the jerk that snaps it at once.
const STRAIN: f32 = 37_000.0;
const JERK: f32 = 120_000.0;
/// Mass of whoever hangs on a chain, and of anyone standing on a bridge.
const RIDER_MASS: f32 = 3.0;
const FOOT_MASS: f32 = 0.9;
/// How far off a body feet may be that stand on it.
const ASTRIDE: f32 = 8.0;

// What bumps into what: links and riders only into walls, and planks not into
// the player's stand-in, who walks on them by the grid.
pub(crate) const TERRAIN: Group = Group::GROUP_1;
pub(crate) const BODIES: Group = Group::GROUP_2;
const LINKS: Group = Group::GROUP_3;
pub(crate) const PAWN: Group = Group::GROUP_4;
pub(crate) const PLANKS: Group = Group::GROUP_5;
/// The limbs of the fallen, which pass through each other.
pub(crate) const LIMB: Group = Group::GROUP_6;

pub(crate) fn groups(is: Group, meets: Group) -> InteractionGroups {
    InteractionGroups::new(is, meets, InteractionTestMode::And)
}

/// What one end of a chain is fixed to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum End {
    Free,
    /// A point in the world, and the cell that holds it.
    Wall(f32, f32, i32, i32),
    /// A body's slot, and a point in its picture.
    Body(u8, f32, f32),
}

#[derive(Clone)]
pub struct Link {
    pub(crate) rb: RigidBodyHandle,
    /// The body it is, if it is a plank.
    pub slot: Option<u8>,
    /// Where it is joined to the one above and the one below, from its middle.
    a: (f32, f32),
    b: (f32, f32),
    pub pos: Place,
    heat: u8,
    /// Out of the window, and so held still.
    far: bool,
}

impl Link {
    pub fn long(&self) -> f32 {
        (self.a.0 - self.b.0).hypot(self.a.1 - self.b.1)
    }
    /// The point a share `t` of the way down it.
    fn along(&self, t: f32) -> (f32, f32) {
        let (a, b) = (self.a, self.b);
        self.pos.out(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t)
    }
    /// Its two joints, in the world.
    pub fn ends(&self) -> ((f32, f32), (f32, f32)) {
        (self.along(0.0), self.along(1.0))
    }
    /// Distance from a point, and how far down the link the nearest spot is.
    fn near(&self, x: f32, y: f32) -> (f32, f32) {
        let ((ax, ay), (bx, by)) = self.ends();
        let (dx, dy) = (bx - ax, by - ay);
        let t = (((x - ax) * dx + (y - ay) * dy) / (dx * dx + dy * dy).max(0.01)).clamp(0.0, 1.0);
        ((x - ax - dx * t).hypot(y - ay - dy * t), t)
    }
}

#[derive(Clone)]
pub struct Chain {
    /// Stays the same for as long as the top part of it exists.
    pub id: u32,
    pub links: Vec<Link>,
    pub top: End,
    pub bottom: End,
    /// One above each link, and one below the last.
    joints: Vec<Option<ImpulseJointHandle>>,
    /// Keeps the load from stretching the chain.
    rope: Option<ImpulseJointHandle>,
    /// Ticks left, once nothing holds it.
    pub life: u16,
    /// Thrown by the player.
    pub hook: bool,
    /// Its links fall upward: see `aloft.rs`.
    pub(crate) aloft: bool,
    strain: u8,
    /// The box it lies in.
    lo: (f32, f32),
    hi: (f32, f32),
}

impl Chain {
    pub fn len(&self) -> f32 {
        self.links.iter().map(|l| l.long()).sum()
    }
    pub fn is_empty(&self) -> bool {
        self.links.is_empty()
    }
    /// Which link lies `at` cells down, and how far down that link.
    pub fn locate(&self, at: f32) -> (usize, f32) {
        let mut left = at.max(0.0);
        for (i, l) in self.links.iter().enumerate() {
            let n = l.long();
            if left <= n || i + 1 == self.links.len() {
                return (i, (left / n).min(1.0));
            }
            left -= n;
        }
        (0, 0.0)
    }
    /// The place `at` cells down.
    pub fn point(&self, at: f32) -> (f32, f32) {
        let (i, t) = self.locate(at);
        self.links.get(i).map_or((0.0, 0.0), |l| l.along(t))
    }
    pub fn held(&self) -> bool {
        matches!(self.top, End::Wall(..)) || matches!(self.bottom, End::Wall(..))
    }
    fn is_iron(&self) -> bool {
        self.links.iter().all(|l| l.slot.is_none())
    }
    fn bound(&mut self) {
        let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
        for l in &self.links {
            let (x, y) = (l.pos.x, l.pos.y);
            lo = (lo.0.min(x), lo.1.min(y));
            hi = (hi.0.max(x), hi.1.max(y));
        }
        let m = 8.0;
        (self.lo, self.hi) = ((lo.0 - m, lo.1 - m), (hi.0 + m, hi.1 + m));
    }
    fn meets(&self, x: f32, y: f32, r: f32) -> bool {
        x + r > self.lo.0 && x - r < self.hi.0 && y + r > self.lo.1 && y - r < self.hi.1
    }
    /// Slots of the bodies it is made of or joined to.
    fn slots(&self) -> impl Iterator<Item = u8> + '_ {
        let end = |e: &End| if let End::Body(s, ..) = *e { Some(s) } else { None };
        [end(&self.top), end(&self.bottom)].into_iter().flatten().chain(self.links.iter().filter_map(|l| l.slot))
    }
    fn map_slots(&mut self, f: impl Fn(u8) -> Option<u8>) {
        for e in [&mut self.top, &mut self.bottom] {
            if let End::Body(s, ..) = e {
                match f(*s) {
                    Some(n) => *s = n,
                    None => *e = End::Free,
                }
            }
        }
        for l in &mut self.links {
            l.slot = l.slot.and_then(&f);
        }
    }
}

/// Whoever holds on to a chain: a body of its own, joined to a link.
#[derive(Clone)]
pub struct Rider {
    rb: RigidBodyHandle,
    joint: Option<ImpulseJointHandle>,
    link: usize,
    pub chain: u32,
    /// How far down the chain the hands are.
    pub at: f32,
    /// How far the middle of the body still is from the hands' place.
    off: (f32, f32),
    /// The chain it held is gone from its hands.
    pub lost: bool,
}

/// Chains and bodies that hang together, out of the window.
#[derive(Clone)]
pub(crate) struct Kin {
    bodies: Vec<Dormant>,
    chains: Vec<Chain>,
    lo: (f32, f32),
    hi: (f32, f32),
}

impl World {
    // --------------------------------------------------------------- hanging

    /// The material anywhere on the floor, loaded or not. Chunks it had to
    /// paint for that are kept until the window next moves, since painting one
    /// is slow and looks come in crowds.
    pub(crate) fn look(&self, x: i32, y: i32) -> Mat {
        if self.grid.inside(x, y) {
            return self.grid.mat(x, y);
        }
        let at = (x.div_euclid(CHUNK), y.div_euclid(CHUNK));
        let mut seen = self.peeked.borrow_mut();
        let k = seen.iter().position(|p| p.0 == at).unwrap_or_else(|| {
            seen.push((at, Box::new(self.fetch(at.0, at.1))));
            seen.len() - 1
        });
        (seen[k].1[(y.rem_euclid(CHUNK) * CHUNK + x.rem_euclid(CHUNK)) as usize] >> 8) as Mat
    }

    pub(crate) fn new_chain(&mut self, links: Vec<Link>, top: End, bottom: End) -> Chain {
        self.chain_ids += 1;
        let joints = vec![None; links.len() + 1];
        let mut c = Chain { id: self.chain_ids, links, top, bottom, joints, rope: None, life: LITTER, hook: false, aloft: false, strain: 0, lo: (0.0, 0.0), hi: (0.0, 0.0) };
        c.bound();
        c
    }

    /// `n` iron links in a straight line between two points.
    pub(crate) fn iron(x0: f32, y0: f32, x1: f32, y1: f32, n: usize) -> Vec<Link> {
        let (dx, dy) = ((x1 - x0) / n as f32, (y1 - y0) / n as f32);
        let len = dx.hypot(dy).max(0.5);
        (0..n)
            .map(|i| {
                let k = i as f32 + 0.5;
                // A link's own y runs down the chain.
                let pos = Place { x: x0 + dx * k, y: y0 + dy * k, cos: dy / len, sin: -dx / len };
                Link { rb: RigidBodyHandle::invalid(), slot: None, a: (0.0, -len / 2.0), b: (0.0, len / 2.0), pos, heat: 0, far: false }
            })
            .collect()
    }

    /// Hangs a chain of `len` cells from a point, with something at its end.
    /// If the ceiling is a little higher or lower there, it hangs from that,
    /// and if the load wouldn't fit under it the chain is shorter.
    pub fn hang(&mut self, x: i32, y: i32, len: i32, load: Load) {
        let firm = |w: &World, x: i32, y: i32| is_firm(w.look(x, y));
        // The first open cell under something solid.
        let mut top = y;
        if firm(self, x, y) {
            top = (y..y + 60).find(|&y| !firm(self, x, y)).unwrap_or(y);
        } else if let Some(up) = (y - 60..y).rev().find(|&y| firm(self, x, y)) {
            top = up + 1;
        }
        let picture = match load {
            Load::Bare => None,
            Load::Prop(p) => Some((prop_cells(p, (x * 31 + y) as u32), Some(p))),
            Load::Block(w, h, m) => Some(((w, h, (0..w * h).map(|i| cell(m, shade(m, x + i % w, y + i / w))).collect()), None)),
        };
        let (lw, lh) = picture.as_ref().map_or((3, 0), |p| (p.0 .0, p.0 .1));
        // How far down it is clear, for the chain, and then for the load.
        let bottom = (top..y + len + lh + 1)
            .find(|&yy| firm(self, x, yy) || (yy > top + 5 && yy > y + len - 6 && (1..=lw / 2).any(|d| firm(self, x - d, yy) || firm(self, x + d, yy))))
            .unwrap_or(y + len + lh + 1);
        let len = ((y + len).min(bottom - lh - 1) - top).max(5) as f32;
        let n = (len / LINK).round().max(1.0) as usize;
        let (tx, ty) = (x as f32 + 0.5, top as f32);
        let links = World::iron(tx, ty, tx, ty + len, n);
        let mut end = End::Free;
        if let Some(((w, h, cells), prop)) = picture {
            // Hooked in above its centre of mass, at the first cell there.
            let (cx, cy) = center(&cells, w);
            let py = (0..h).find(|py| cells[(py * w + cx as i32) as usize] != 0).unwrap_or(0) as f32;
            if let Some(s) = self.add_body(w, h, cells, Place::at(tx, ty + len + cy - py), Vector::ZERO, 0.0, prop) {
                end = End::Body(s as u8, cx, py);
            }
        }
        let c = self.new_chain(links, End::Wall(tx, ty, x, top - 1), end);
        self.rig(c);
    }

    /// Hangs a bridge of planks between two points: the planks' tops lie at
    /// these heights, sagging a little in between. Each end is fixed to the
    /// nearest solid cell.
    pub fn bridge(&mut self, x0: i32, y0: i32, x1: i32, y1: i32) {
        let post = |w: &World, x: i32, y: i32, side: i32| {
            for r in 0..14 {
                for (dx, dy) in [(r, 0), (r, 1), (r, 2), (r, -1), (-r, 0), (r / 2, r), (0, r), (r / 2, -r), (0, -r)] {
                    let (cx, cy) = (x + dx * side, y + 1 + dy);
                    if is_firm(w.look(cx, cy)) {
                        return End::Wall((cx + (side < 0) as i32) as f32, cy as f32 + 0.5, cx, cy);
                    }
                }
            }
            End::Free
        };
        let (left, right) = (post(self, x0 - 1, y0, -1), post(self, x1, y1, 1));
        let at = |e: End, x: i32, y: i32| if let End::Wall(x, y, ..) = e { (x, y) } else { (x as f32, y as f32 + 1.5) };
        let ((ax, ay), (bx, by)) = (at(left, x0, y0), at(right, x1, y1));
        let span = (bx - ax).hypot(by - ay);
        let total = span * 1.012;
        let n = ((total - 7.0) / PLANK_LEN).floor().max(1.0) as usize;
        let iron = ((total - n as f32 * PLANK_LEN) / 2.0).max(2.0);
        let sag = (0.375 * span * (total - span)).sqrt();
        let curve = |u: f32| (ax + (bx - ax) * u, ay + (by - ay) * u + 4.0 * sag * u * (1.0 - u));
        // Walks along the curve, putting a joint every link's length.
        let (mut u, mut from) = (0.0, (ax, ay));
        let mut links = Vec::with_capacity(n + 2);
        for i in 0..n + 2 {
            let len = if i == 0 || i == n + 1 { iron } else { PLANK_LEN };
            let mut to = from;
            while u < 1.1 && (to.0 - from.0).hypot(to.1 - from.1) < len {
                u += 0.2 / span;
                to = curve(u);
            }
            if i == 0 || i == n + 1 {
                links.extend(World::iron(from.0, from.1, to.0, to.1, 1));
            } else {
                let (w, h) = PLANK;
                let cells = (0..w * h)
                    .map(|k| {
                        let (px, py) = (k % w, k / w);
                        let nail = (px == 1 || px == w - 2) && py == 0;
                        cell(WOOD, if nail { 1 } else { (12 - py * 4 - (px == w - 1) as i32 * 4 + (i as i32 + px / 3) % 3) as u8 })
                    })
                    .collect();
                let (dx, dy) = ((to.0 - from.0) / len, (to.1 - from.1) / len);
                let pos = Place { x: (from.0 + to.0) / 2.0, y: (from.1 + to.1) / 2.0, cos: dx, sin: dy };
                let Some(s) = self.add_body(w, h, cells, pos, Vector::ZERO, 0.0, None) else { break };
                self.make_plank(s);
                let half = PLANK_LEN / 2.0;
                links.push(Link { rb: self.bodies[s].as_ref().unwrap().rb, slot: Some(s as u8), a: (-half, 0.0), b: (half, 0.0), pos, heat: 0, far: false });
            }
            from = to;
        }
        let whole = links.len() == n + 2;
        let c = self.new_chain(links, left, if whole { right } else { End::Free });
        self.rig(c);
    }

    /// Bodies a bridge or a load needs, so that it isn't hung without room.
    pub(crate) fn planks_for(span: i32) -> usize {
        (span as f32 / PLANK_LEN) as usize + 1
    }

    /// Sets up a body as part of a bridge.
    fn make_plank(&mut self, s: usize) {
        let Some(b) = &mut self.bodies[s] else { return };
        b.plank = true;
        self.grid.lax[s] = true;
        if let Some(c) = self.phys.colliders.get_mut(b.collider) {
            c.set_collision_groups(groups(PLANKS, TERRAIN | BODIES | LIMB));
        }
        if let Some(rb) = self.phys.bodies.get_mut(b.rb) {
            rb.set_linear_damping(1.4);
            rb.set_angular_damping(2.5);
            rb.activation_mut().normalized_linear_threshold = 0.12;
            rb.activation_mut().angular_threshold = 0.8;
        }
    }

    // --------------------------------------------------------------- joining

    /// Makes the links and joints a chain lacks, and adds it to the world.
    pub(crate) fn rig(&mut self, mut c: Chain) {
        for l in &mut c.links {
            if let Some(s) = l.slot {
                l.rb = self.bodies[s as usize].as_ref().map_or(RigidBodyHandle::invalid(), |b| b.rb);
            } else if !self.phys.bodies.contains(l.rb) {
                let half = l.long() / 2.0;
                let mut rb = RigidBodyBuilder::dynamic()
                    .pose(pose(&l.pos))
                    .gravity_scale(if c.aloft { -1.0 } else { 1.0 })
                    .linear_damping(0.5)
                    .angular_damping(3.0)
                    .additional_solver_iterations(4)
                    .soft_ccd_prediction(5.0)
                    // Heavier to turn than it would be, which keeps the solver calm.
                    .additional_mass_properties(MassProperties::new(Vector::ZERO, LINK_MASS, LINK_MASS * 3.0))
                    .build();
                rb.activation_mut().normalized_linear_threshold = 0.25;
                rb.activation_mut().angular_threshold = 1.0;
                l.rb = self.phys.insert_body(rb);
                let shape = ColliderBuilder::capsule_y((half - 1.2).max(0.1), 1.1).density(0.0).friction(0.4);
                self.phys.insert_collider(shape.collision_groups(groups(LINKS, TERRAIN)), Some(l.rb));
                l.far = false;
            }
        }
        self.chains.push(c);
        self.join(self.chains.len() - 1);
        self.mark_ties();
    }

    /// What a joint would hold at one side: `None` is the wall, or nothing.
    fn grip_of(&self, e: End) -> Option<(RigidBodyHandle, Vector)> {
        match e {
            End::Free => None,
            End::Wall(x, y, ..) => Some((self.post, Vector::new(x, y))),
            End::Body(s, px, py) => self.bodies[s as usize].as_ref().map(|b| (b.rb, Vector::new(px - b.cx, py - b.cy))),
        }
    }

    /// Makes whatever joints of a chain are missing.
    fn join(&mut self, ci: usize) {
        let n = self.chains[ci].links.len();
        for j in 0..=n {
            let c = &self.chains[ci];
            if c.joints[j].is_some_and(|h| self.phys.impulse_joints.contains(h)) {
                continue;
            }
            let v = |p: (f32, f32)| Vector::new(p.0, p.1);
            let above = if j == 0 { self.grip_of(c.top) } else { Some((c.links[j - 1].rb, v(c.links[j - 1].b))) };
            let below = if j == n { self.grip_of(c.bottom) } else { Some((c.links[j].rb, v(c.links[j].a))) };
            self.chains[ci].joints[j] = match (above, below) {
                (Some((a, pa)), Some((b, pb))) if self.phys.bodies.contains(a) && self.phys.bodies.contains(b) => {
                    let joint = RevoluteJointBuilder::new().local_anchor1(pa).local_anchor2(pb).contacts_enabled(false);
                    Some(self.phys.insert_impulse_joint(a, b, joint))
                }
                _ => None,
            };
        }
        let c = &self.chains[ci];
        if c.rope.is_none_or(|h| !self.phys.impulse_joints.contains(h)) && c.links.len() > 1 && c.is_iron() && matches!(c.bottom, End::Body(..)) {
            if let (Some((a, pa)), Some((b, pb))) = (self.grip_of(c.top), self.grip_of(c.bottom)) {
                let joint = RopeJointBuilder::new(c.len() + 0.3).local_anchor1(pa).local_anchor2(pb);
                self.chains[ci].rope = Some(self.phys.insert_impulse_joint(a, b, joint));
            }
        }
    }

    /// Notes which bodies hang on something.
    fn mark_ties(&mut self) {
        let was: Vec<bool> = self.bodies.iter().map(|b| b.as_ref().is_some_and(|b| b.tied)).collect();
        for b in self.bodies.iter_mut().flatten() {
            b.tied = false;
        }
        for c in &self.chains {
            for s in c.slots() {
                if let Some(b) = &mut self.bodies[s as usize] {
                    b.tied = true;
                }
            }
        }
        for (b, was) in self.bodies.iter().zip(was).filter_map(|(b, w)| Some((b.as_ref()?, w))) {
            // What hangs slows down a little by itself, so that it comes to rest.
            if b.tied != was && !b.plank {
                let rb = &mut self.phys.bodies[b.rb];
                rb.set_linear_damping(if b.tied { 0.4 } else { 0.0 });
                rb.activation_mut().normalized_linear_threshold = if b.tied { 0.25 } else { 0.05 };
            }
        }
    }

    fn unjoin(&mut self, h: Option<ImpulseJointHandle>) {
        if let Some(h) = h {
            self.phys.remove_impulse_joint(h);
        }
    }

    /// Takes links `from..to` out of a chain, with the joints around them;
    /// what is left above and below goes its own way.
    fn part(&mut self, ci: usize, from: usize, to: usize) {
        let id = self.chain_ids + 1;
        self.chain_ids = id;
        let c = &mut self.chains[ci];
        let old = c.id;
        let cut = (c.links[..from].iter().map(|l| l.long()).sum::<f32>(), c.links[..to].iter().map(|l| l.long()).sum::<f32>());
        let mut dead: Vec<_> = c.joints[from..=to].to_vec();
        dead.push(c.rope.take());
        let joints = std::iter::once(None).chain(c.joints.drain(to + 1..)).collect();
        c.joints.truncate(from);
        c.joints.push(None);
        let links: Vec<Link> = c.links.drain(to..).collect();
        let gone: Vec<Link> = c.links.drain(from..).collect();
        let bottom = std::mem::replace(&mut c.bottom, End::Free);
        c.bound();
        let mut lower = Chain { id, links, top: End::Free, bottom, joints, rope: None, life: LITTER, hook: c.hook, aloft: c.aloft, strain: 0, lo: (0.0, 0.0), hi: (0.0, 0.0) };
        lower.bound();
        for h in dead {
            self.unjoin(h);
        }
        for l in gone.iter().filter(|l| l.slot.is_none()) {
            self.phys.remove_body(l.rb);
        }
        // Wake both halves: nothing else tells them that they came apart.
        for l in self.chains[ci].links.iter().chain(&lower.links) {
            self.phys.wake_up(l.rb, true);
        }
        if let End::Body(s, ..) = lower.bottom {
            if let Some(b) = &self.bodies[s as usize] {
                self.phys.wake_up(b.rb, true);
            }
        }
        for r in riders(&mut self.rider, &mut self.others).filter(|r| r.chain == old) {
            if r.at >= cut.1 && !lower.links.is_empty() {
                (r.chain, r.at, r.link) = (id, r.at - cut.1, r.link.saturating_sub(to));
            } else if r.at > cut.0 || cut.0 == 0.0 {
                r.lost = true;
            }
        }
        self.chains.push(lower);
        self.prune();
        self.mark_ties();
    }

    /// Forgets chains with nothing left of them.
    fn prune(&mut self) {
        self.chains.retain(|c| !c.links.is_empty());
    }

    /// The body in slot `s` was broken up or taken away. `find` gives the slot
    /// and the picture point that a point in the old picture is now at.
    pub(crate) fn retie(&mut self, s: u8, find: impl Fn(f32, f32) -> Option<(u8, f32, f32)>) {
        let moved = |e: End| match e {
            End::Body(b, x, y) if b == s => find(x, y).map_or(End::Free, |(b, x, y)| End::Body(b, x, y)),
            e => e,
        };
        // Each chain once: a piece may have taken over the same slot.
        let ids: Vec<u32> = self.chains.iter().filter(|c| c.slots().any(|x| x == s)).map(|c| c.id).collect();
        for id in ids {
            let Some(ci) = self.chains.iter().position(|c| c.id == id) else { continue };
            let c = &mut self.chains[ci];
            let i = c.links.iter().position(|l| l.slot == Some(s));
            // Its joints went with the body.
            (c.top, c.bottom) = (moved(c.top), moved(c.bottom));
            let Some(i) = i else { continue };
            let (l, was) = (&c.links[i], self.broken);
            let find = |p: (f32, f32)| find(p.0 + was.0, p.1 + was.1);
            let (above, below) = (find(l.a), find(l.b));
            match (above, below) {
                (Some((new, ax, ay)), Some((other, bx, by))) if new == other => {
                    let b = self.bodies[new as usize].as_ref().unwrap();
                    let l = &mut c.links[i];
                    (l.slot, l.rb) = (Some(new), b.rb);
                    (l.a, l.b) = ((ax - b.cx, ay - b.cy), (bx - b.cx, by - b.cy));
                    self.make_plank(new as usize);
                    for r in riders(&mut self.rider, &mut self.others).filter(|r| r.chain == id) {
                        r.link = usize::MAX;
                    }
                }
                _ => {
                    // Broken in two: each part of the bridge keeps its half.
                    let end = |e: Option<(u8, f32, f32)>| e.map_or(End::Free, |(b, x, y)| End::Body(b, x, y));
                    let lower = self.chain_ids + 1;
                    self.part(ci, i, i + 1);
                    if let Some(c) = self.chains.iter_mut().find(|c| c.id == lower) {
                        c.top = end(below);
                    }
                    if let Some(c) = self.chains.iter_mut().find(|c| c.id == id) {
                        c.bottom = end(above);
                    }
                }
            }
        }
        for ci in 0..self.chains.len() {
            self.join(ci);
        }
        self.mark_ties();
    }

    // --------------------------------------------------------------- cutting

    /// Cuts the link, or the joint between two planks, at a cell. Returns
    /// whether there was one.
    pub fn cut_at(&mut self, x: i32, y: i32) -> bool {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        for ci in 0..self.chains.len() {
            if !self.chains[ci].meets(x, y, 1.0) {
                continue;
            }
            for i in 0..self.chains[ci].links.len() {
                let l = &self.chains[ci].links[i];
                let (d, t) = l.near(x, y);
                let iron = l.slot.is_none();
                if d < 1.3 && (iron || !(0.02..=0.98).contains(&t)) {
                    if iron {
                        self.part(ci, i, i + 1);
                    } else {
                        let j = i + (t > 0.5) as usize;
                        self.part(ci, j, j);
                    }
                    self.fx.push(Fx::Crack(x, y, 4));
                    return true;
                }
            }
        }
        false
    }

    /// Pushes the links within `r` of a point.
    pub fn sway(&mut self, x: f32, y: f32, r: f32, vx: f32, vy: f32) {
        for c in self.chains.iter().filter(|c| c.meets(x, y, r)) {
            for l in c.links.iter().filter(|l| l.slot.is_none() && (l.pos.x - x).hypot(l.pos.y - y) < r) {
                if let Some(rb) = self.phys.bodies.get_mut(l.rb) {
                    rb.set_linvel(rb.linvel() + Vector::new(vx, vy), true);
                }
            }
        }
    }

    /// Throws links about, away from a blast.
    pub(crate) fn blast_chains(&mut self, x: f32, y: f32, r: f32) {
        for l in self.chains.iter().flat_map(|c| &c.links).filter(|l| l.slot.is_none()) {
            let (dx, dy) = (l.pos.x - x, l.pos.y - y);
            let d = dx.hypot(dy).max(1.0);
            if d < r * 2.2 {
                let k = 380.0 * (1.0 - d / (r * 2.2)) / d;
                if let Some(rb) = self.phys.bodies.get_mut(l.rb) {
                    rb.set_linvel(rb.linvel() + Vector::new(dx * k, dy * k), true);
                }
            }
        }
    }

    /// Presses down on the body in `slot` with a person's weight, if it hangs
    /// on something or is long enough to tip.
    pub fn weigh(&mut self, slot: usize, x: f32, y: f32) {
        let Some(b) = &self.bodies[slot] else { return };
        let (rx, ry) = b.reach(&b.pose);
        if (x - b.pose.x).abs() > rx + ASTRIDE || (y - b.pose.y).abs() > ry + ASTRIDE {
            // Whoever it is stands somewhere else.
            return;
        }
        if b.tied || b.w.max(b.h) >= 26 {
            if let Some(rb) = self.phys.bodies.get_mut(b.rb) {
                rb.apply_impulse_at_point(Vector::new(0.0, FOOT_MASS * GRAVITY / 60.0), Vector::new(x, y), true);
            }
        }
    }

    // ------------------------------------------------------------------ tick

    /// Keeps the chains true to the world: called after the physics.
    pub(crate) fn mind_chains(&mut self) {
        let tick = self.grid.tick;
        let mut ci = 0;
        'next: while ci < self.chains.len() {
            let c = &mut self.chains[ci];
            let awake = c.links.iter().any(|l| self.phys.bodies.get(l.rb).is_some_and(|b| !b.is_sleeping()));
            if awake {
                for l in &mut c.links {
                    if let Some(b) = self.phys.bodies.get(l.rb) {
                        l.pos = Place::of(b);
                    }
                }
                c.bound();
            }
            // Does what holds it still hold?
            let holder = |e: End, w: &World| match e {
                End::Wall(x, y, cx, cy) => match w.grid.kind(cx, cy) {
                    Kind::Solid => None,
                    // The wall came loose, and takes the chain along.
                    Kind::Body => {
                        let s = w.grid.body(cx, cy).unwrap();
                        let b = w.bodies[s as usize].as_ref()?;
                        let (lx, ly) = b.pose.local(x, y);
                        Some(End::Body(s, lx + b.cx, ly + b.cy))
                    }
                    _ => Some(End::Free),
                },
                _ => None,
            };
            let (top, bottom) = (self.chains[ci].top, self.chains[ci].bottom);
            let (a, b) = (holder(top, self), holder(bottom, self));
            if a.is_some() || b.is_some() {
                let n = self.chains[ci].links.len();
                for (new, j) in [(a, 0), (b, n)] {
                    let Some(new) = new else { continue };
                    let h = self.chains[ci].joints[j].take();
                    self.unjoin(h);
                    if j == 0 { self.chains[ci].top = new } else { self.chains[ci].bottom = new }
                }
                let h = self.chains[ci].rope.take();
                self.unjoin(h);
                for l in &self.chains[ci].links {
                    self.phys.wake_up(l.rb, true);
                }
                self.join(ci);
                self.mark_ties();
            }
            // Fire, lava and acid.
            if (tick + ci as u32).is_multiple_of(4) {
                for i in 0..self.chains[ci].links.len() {
                    let l = &mut self.chains[ci].links[i];
                    if l.slot.is_some() {
                        continue;
                    }
                    let (x, y) = (l.pos.x.floor() as i32, l.pos.y.floor() as i32);
                    let sore = [(0, 0), (-2, 0), (2, 0)].iter().map(|d| match self.grid.mat(x + d.0, y + d.1) {
                        LAVA => 6,
                        ACID => 4,
                        FIRE | EMBER => 1,
                        _ => 0,
                    });
                    l.heat = match sore.max().unwrap() {
                        0 => l.heat.saturating_sub(1),
                        n => l.heat.saturating_add(n),
                    };
                    if l.heat > MELT {
                        self.part(ci, i, i + 1);
                        self.fx.push(Fx::Crack(x as f32, y as f32, 4));
                        continue 'next;
                    }
                }
            }
            if awake {
                if let Some(j) = self.torn(ci) {
                    self.part(ci, j, j);
                    continue;
                }
            }
            let id = self.chains[ci].id;
            let ridden = riders(&mut self.rider, &mut self.others).any(|r| !r.lost && r.chain == id);
            let c = &mut self.chains[ci];
            if !c.held() && !ridden {
                c.life = c.life.saturating_sub(1);
                if c.life == 0 {
                    let c = self.chains.swap_remove(ci);
                    for l in c.links.iter().filter(|l| l.slot.is_none()) {
                        self.phys.remove_body(l.rb);
                    }
                    for h in c.joints.into_iter().chain([c.rope]) {
                        self.unjoin(h);
                    }
                    self.mark_ties();
                    continue;
                }
            }
            ci += 1;
        }
    }

    /// The joint that a chain should come apart at, if it was pulled too far
    /// for a few ticks on end.
    fn torn(&mut self, ci: usize) -> Option<usize> {
        let c = &self.chains[ci];
        let gap = (1..c.links.len()).find(|&j| {
            let (a, b) = (c.links[j - 1].along(1.0), c.links[j].along(0.0));
            (a.0 - b.0).hypot(a.1 - b.1) > 5.0
        });
        // The pull on the load, from how its speed changed.
        let pull = if let (End::Body(s, ..), true) = (c.bottom, c.is_iron() && c.held()) {
            self.bodies[s as usize].as_ref().map_or(0.0, |b| {
                let rb = &self.phys.bodies[b.rb];
                rb.mass() * ((rb.linvel() - b.before) * 60.0 - Vector::new(0.0, GRAVITY * b.pull())).length()
            })
        } else {
            0.0
        };
        let bad = gap.or((pull > STRAIN).then_some(0));
        let c = &mut self.chains[ci];
        c.strain = if bad.is_some() { c.strain + 1 } else { 0 };
        bad.filter(|_| c.strain > if gap.is_some() { 5 } else { 40 } || pull > JERK)
    }

    // ------------------------------------------------------------- streaming

    /// Puts away whatever hangs together wholly outside the window that is to
    /// come. What sticks out of it stays, and is held still outside.
    pub(crate) fn rest_chains(&mut self, nx: i32, ny: i32) {
        // Which family each chain and each body belongs to.
        let mut kin: Vec<usize> = (0..self.chains.len()).collect();
        let mut owner = [usize::MAX; MAX_BODIES];
        for ci in 0..self.chains.len() {
            for s in self.chains[ci].slots() {
                let (from, to) = (kin[ci], owner[s as usize]);
                if to == usize::MAX {
                    owner[s as usize] = from;
                } else if from != to {
                    kin.iter_mut().chain(&mut owner).filter(|k| **k == from).for_each(|k| *k = to);
                }
            }
        }
        for f in 0..self.chains.len() {
            let (mut lo, mut hi) = ((f32::MAX, f32::MAX), (f32::MIN, f32::MIN));
            let mut grow = |x0: f32, y0: f32, x1: f32, y1: f32| {
                lo = (lo.0.min(x0), lo.1.min(y0));
                hi = (hi.0.max(x1), hi.1.max(y1));
            };
            for (c, _) in self.chains.iter().zip(&kin).filter(|(_, k)| **k == f) {
                grow(c.lo.0, c.lo.1, c.hi.0, c.hi.1);
            }
            for b in (0..MAX_BODIES).filter(|&s| owner[s] == f).filter_map(|s| self.bodies[s].as_ref()) {
                let r = b.w.max(b.h) as f32;
                grow(b.pose.x - r, b.pose.y - r, b.pose.x + r, b.pose.y + r);
            }
            if lo.0 > hi.0 || touches(lo, hi, nx, ny, self.grid.n) {
                continue;
            }
            let mut set = Kin { bodies: Vec::new(), chains: Vec::new(), lo, hi };
            let mut index = [None; MAX_BODIES];
            for s in (0..MAX_BODIES).filter(|&s| owner[s] == f) {
                if let Some(d) = self.put_away(s) {
                    index[s] = Some(set.bodies.len() as u8);
                    set.bodies.push(d);
                }
            }
            for ci in (0..kin.len()).rev().filter(|&ci| kin[ci] == f).collect::<Vec<_>>() {
                let mut c = self.chains.remove(ci);
                kin.remove(ci);
                for l in c.links.iter_mut().filter(|l| l.slot.is_none()) {
                    self.phys.remove_body(l.rb);
                    l.rb = RigidBodyHandle::invalid();
                }
                for j in c.joints.iter_mut().chain([&mut c.rope]) {
                    if let Some(h) = j.take() {
                        self.phys.remove_impulse_joint(h);
                    }
                }
                c.map_slots(|s| index[s as usize]);
                set.chains.push(c);
            }
            self.kin.push(set);
        }
    }

    /// Brings back what reaches into the window now.
    pub(crate) fn rouse_chains(&mut self) {
        let mut i = 0;
        while i < self.kin.len() {
            let k = &self.kin[i];
            let room = self.bodies.iter().filter(|b| b.is_none()).count();
            if !touches(k.lo, k.hi, self.grid.x0, self.grid.y0, self.grid.n) || room < k.bodies.len() {
                i += 1;
                continue;
            }
            let k = self.kin.swap_remove(i);
            let slots: Vec<Option<u8>> = k.bodies.into_iter().map(|d| self.bring_back(d).map(|s| s as u8)).collect();
            for mut c in k.chains {
                c.map_slots(|s| slots[s as usize]);
                for s in c.links.iter().filter_map(|l| l.slot).collect::<Vec<_>>() {
                    self.make_plank(s as usize);
                }
                self.rig(c);
            }
        }
    }

    /// Holds still what lies outside the window, and lets go of the rest.
    pub(crate) fn pin_far(&mut self) {
        let hold = |rb: &mut RigidBody, far: bool| {
            if far {
                rb.set_linvel(Vector::ZERO, false);
                rb.set_angvel(0.0, false);
            }
            rb.set_body_type(if far { RigidBodyType::Fixed } else { RigidBodyType::Dynamic }, true);
        };
        for s in 0..self.bodies.len() {
            let Some(b) = &mut self.bodies[s] else { continue };
            let p = Place::of(&self.phys.bodies[b.rb]);
            let (rx, ry) = b.reach(&p);
            let far = !self.grid.holds((p.x - rx) as i32, (p.y - ry) as i32, (p.x + rx) as i32, (p.y + ry) as i32, 3);
            if far != b.far {
                b.far = far;
                hold(&mut self.phys.bodies[b.rb], far);
            }
            // Its cells may have been loaded over.
            if b.tied {
                self.unstamp(s);
                self.stamp(s);
            }
        }
        for l in self.chains.iter_mut().flat_map(|c| &mut c.links).filter(|l| l.slot.is_none()) {
            let (x, y) = (l.pos.x as i32, l.pos.y as i32);
            let far = !self.grid.holds(x, y, x, y, 6);
            if far != l.far {
                l.far = far;
                hold(&mut self.phys.bodies[l.rb], far);
            }
        }
    }

    // --------------------------------------------------------------- holding

    pub fn chain(&self, id: u32) -> Option<&Chain> {
        self.chains.iter().find(|c| c.id == id)
    }

    /// The nearest place to hold on to within `r` of a point: a chain, and how
    /// far down it.
    pub fn handhold(&self, x: f32, y: f32, r: f32) -> Option<(u32, f32)> {
        let mut best = None;
        let mut near = r;
        for c in self.chains.iter().filter(|c| c.meets(x, y, r)) {
            let mut at = 0.0;
            for l in &c.links {
                let (d, t) = l.near(x, y);
                // A plank only serves once the bridge hangs down.
                let steep = l.slot.is_none() && c.is_iron() || l.slot.is_some() && l.pos.sin.abs() > 0.75;
                if d < near && steep {
                    (near, best) = (d, Some((c.id, at + l.long() * t)));
                }
                at += l.long();
            }
        }
        best
    }

    /// Joins a rider in the middle of (`x`, `y`) to a chain.
    pub(crate) fn grab(&mut self, chain: u32, at: f32, (x, y): (f32, f32), (vx, vy): (f32, f32)) {
        self.let_go();
        let Some(c) = self.chain(chain) else { return };
        let (hx, hy) = c.point(at);
        let rb = RigidBodyBuilder::dynamic()
            .translation(Vector::new(x, y))
            .linvel(Vector::new(vx, vy))
            .lock_rotations()
            .linear_damping(0.1)
            .can_sleep(false)
            .additional_solver_iterations(4)
            .additional_mass(RIDER_MASS);
        let rb = self.phys.insert_body(rb);
        self.phys.insert_collider(ColliderBuilder::ball(3.5).density(0.0).friction(0.0).collision_groups(groups(LINKS, TERRAIN)), Some(rb));
        self.rider = Some(Rider { rb, joint: None, link: usize::MAX, chain, at, off: (x - hx, y - hy), lost: false });
        self.seat();
        self.pawn_solid(false);
    }

    /// Keeps the rider's joint where its hands are.
    pub(crate) fn seat(&mut self) {
        let Some(r) = &mut self.rider else { return };
        let Some(c) = self.chains.iter().find(|c| c.id == r.chain) else {
            r.lost = true;
            return;
        };
        // It draws itself in until the chain runs through its hands.
        let d = r.off.0.hypot(r.off.1);
        let k = (1.0 - 1.2 / d.max(1.2)).max(0.0);
        r.off = (r.off.0 * k, r.off.1 * k);
        let (i, t) = c.locate(r.at);
        let l = &c.links[i];
        let on = Vector::new(l.a.0 + (l.b.0 - l.a.0) * t, l.a.1 + (l.b.1 - l.a.1) * t);
        let mine = Vector::new(-r.off.0, -r.off.1);
        let live = r.joint.filter(|h| r.link == i && self.phys.impulse_joints.contains(*h));
        if let Some(j) = live.and_then(|h| self.phys.impulse_joints.get_mut(h, true)) {
            j.data.set_local_anchor1(on);
            j.data.set_local_anchor2(mine);
        } else {
            if let Some(h) = r.joint.take() {
                self.phys.remove_impulse_joint(h);
            }
            let joint = RevoluteJointBuilder::new().local_anchor1(on).local_anchor2(mine);
            r.joint = Some(self.phys.insert_impulse_joint(l.rb, r.rb, joint));
            r.link = i;
        }
    }

    /// The rider's middle and speed.
    pub(crate) fn rider_at(&self) -> Option<(f32, f32, f32, f32)> {
        self.at_rider(self.rider.as_ref()?)
    }

    pub(crate) fn at_rider(&self, r: &Rider) -> Option<(f32, f32, f32, f32)> {
        let rb = self.phys.bodies.get(r.rb)?;
        let (p, v) = (rb.translation(), rb.linvel());
        Some((p.x, p.y, v.x, v.y))
    }

    /// Pushes the rider, and the chain with it.
    pub(crate) fn push_rider(&mut self, dvx: f32, dvy: f32) {
        if let Some(rb) = self.rider.as_ref().and_then(|r| self.phys.bodies.get_mut(r.rb)) {
            rb.set_linvel(rb.linvel() + Vector::new(dvx, dvy), true);
        }
    }

    /// Puts the rider where its owner turned out to be able to go.
    pub(crate) fn place_rider(&mut self, x: f32, y: f32) {
        if let Some(rb) = self.rider.as_ref().and_then(|r| self.phys.bodies.get_mut(r.rb)) {
            rb.set_translation(Vector::new(x, y), true);
        }
    }

    pub(crate) fn let_go(&mut self) {
        let Some(r) = self.rider.take() else { return };
        self.phys.remove_body(r.rb);
        self.pawn_solid(true);
        // A thrown hook comes loose with its owner.
        if let Some(ci) = self.chains.iter().position(|c| c.id == r.chain && c.hook) {
            let c = &mut self.chains[ci];
            c.life = 50;
            (c.top, c.bottom) = (End::Free, End::Free);
            let (a, b) = (c.joints[0].take(), c.joints.last_mut().unwrap().take());
            self.unjoin(a);
            self.unjoin(b);
        }
    }

    /// Whether the player's stand-in bumps into things.
    pub(crate) fn pawn_solid(&mut self, on: bool) {
        let c = self.phys.bodies[self.pawn].colliders()[0];
        self.phys.colliders[c].set_collision_groups(groups(PAWN, if on { BODIES } else { Group::NONE }));
    }

    /// A chain from a hook in something to a point. Returns its id.
    pub(crate) fn hook(&mut self, to: End, x: f32, y: f32) -> Option<u32> {
        let (hx, hy) = match to {
            End::Wall(x, y, ..) => (x, y),
            End::Body(s, px, py) => {
                let b = self.bodies[s as usize].as_ref()?;
                b.pose.out(px - b.cx, py - b.cy)
            }
            End::Free => return None,
        };
        let n = ((x - hx).hypot(y - hy) / LINK).round().max(2.0) as usize;
        let mut c = self.new_chain(World::iron(hx, hy, x, y, n), to, End::Free);
        c.hook = true;
        let id = c.id;
        self.rig(c);
        Some(id)
    }

    /// Whether every link of every chain is asleep, and the most any joint
    /// has come apart, for the tests.
    pub fn chain_stats(&self) -> (bool, f32) {
        let links = || self.chains.iter().flat_map(|c| &c.links);
        let still = links().all(|l| self.phys.bodies.get(l.rb).is_some_and(|b| b.is_sleeping()));
        let gap = self.chains.iter().flat_map(|c| c.links.windows(2)).map(|w| {
            let (a, b) = (w[0].along(1.0), w[1].along(0.0));
            (a.0 - b.0).hypot(a.1 - b.1)
        });
        (still, gap.fold(0.0, f32::max))
    }
}

/// Everyone who holds on to a chain.
fn riders<'a>(first: &'a mut Option<Rider>, others: &'a mut [Stand]) -> impl Iterator<Item = &'a mut Rider> {
    first.iter_mut().chain(others.iter_mut().filter_map(|o| o.rider.as_mut()))
}

/// Whether a box reaches into the window at (`nx`, `ny`).
fn touches(lo: (f32, f32), hi: (f32, f32), nx: i32, ny: i32, n: i32) -> bool {
    let n = n as f32;
    hi.0 > nx as f32 && lo.0 < nx as f32 + n && hi.1 > ny as f32 && lo.1 < ny as f32 + n
}

/// Whether a material can carry a chain.
pub(crate) fn is_firm(m: Mat) -> bool {
    info(m).kind == Kind::Solid && !matches!(m, WEB | VINE) && !is_flimsy(m)
}
