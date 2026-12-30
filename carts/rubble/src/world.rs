//! The world around the player: the sand grid, the rigid bodies in it, and the
//! traffic between the two.
//!
//! A rigid body is a small picture made of materials. Rapier moves it; each
//! tick its cells are lifted out of the grid and stamped back at the new
//! place, so sand piles up on it, water flows around it, and fire and blades
//! reach its pixels. When pixels go missing it is split into the pieces that
//! still hold together. Solid cells work the other way round: a piece of the
//! walls that nothing holds up any more is lifted out as a new body.

use crate::fork::Physics;
use crate::atlas::Tract;
use crate::cells::*;
use crate::chains::*;
use crate::keep::{Past, Scars};
use crate::gen::{shaded, Floor, Prop, Thing, Works};
use crate::ragdoll::{Dolls, Limb};
use rapier2d::prelude::*;
use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const GRAVITY: f32 = 620.0;
const DT: f32 = 1.0 / 60.0;
/// Rapier's mass for one cell of density 1.
const CELL_MASS: f32 = 0.01;
/// Bodies loaded at once, at most.
pub const MAX_BODIES: usize = 180;
/// Pieces smaller than this crumble into loose cells.
const MIN_PIECE: usize = 14;
/// Pieces of so many cells are in nobody's way, nor are bigger ones of flesh or
/// slime. Others are, unless they are no thicker than this.
const SLIGHT: i32 = 40;
const MORSEL: i32 = 160;
const THIN: f32 = 5.5;
/// Of someone, smaller ones are still worth keeping.
const MIN_LIMB: usize = 4;
/// Solid pieces up to this many cells, and this wide, can come loose.
pub(crate) const MAX_PIECE: usize = 2600;
pub(crate) const MAX_SPAN: i32 = 120;
const MAX_PARTS: usize = 500;
/// A jolt that bursts the drums of a pillar: a fall from some four cells up.
const BURST: f32 = 66.0;
/// How deep loose stuff has to be to hold a body as well as it can, and how
/// well that is.
const DEEP: i32 = 8;
const SAND_LIFT: f32 = 8.0;
/// The fastest, in radians a second, that sand and water tip a body over, and
/// the share of its spin that they take away each tick.
const TIPPING: f32 = 2.5;
const RUB: f32 = 0.12;
/// How fast a belt runs under feet and bodies, in cells a second, and how hard
/// it pulls at a body each tick: harder than the ground holds on to it.
pub const BELT: f32 = 42.0;
const PULL: f32 = 15.0;

#[derive(Clone)]
pub struct Body {
    pub w: i32,
    pub h: i32,
    pub cells: Vec<u16>,
    /// The same, as pixels ready to draw.
    pub px: Vec<u32>,
    /// Centre of mass, in the picture. The rapier body's origin sits there.
    pub cx: f32,
    pub cy: f32,
    pub prop: Option<Prop>,
    pub(crate) rb: RigidBodyHandle,
    pub(crate) collider: ColliderHandle,
    pub(crate) stamped: Vec<(i32, i32)>,
    /// Where it was last stamped.
    pub pose: Place,
    /// Points just outside the outline that feel for water and sand.
    feelers: Vec<Vector>,
    /// Share of feelers that were in something, last time it was looked at.
    pub(crate) support: f32,
    density: f32,
    pub(crate) embers: u32,
    pub(crate) dirty: bool,
    pub(crate) cool: u8,
    pub(crate) before: Vector,
    /// Ticks for which it counts as thrown by the player.
    pub thrown: u16,
    /// Ticks since a player touched it: from then on it only moves because of
    /// them, and is no danger.
    pub(crate) met: u8,
    /// Part of a bridge: people pass up and down through it, and walk on it.
    pub plank: bool,
    /// Hangs on a chain, or is part of one.
    pub tied: bool,
    /// Falls upward: see `aloft.rs`.
    pub(crate) aloft: bool,
    /// Outside the window, and so held still.
    pub far: bool,
    /// What it was put there as, for as long as it is whole.
    pub(crate) origin: Option<Origin>,
    /// Ticks it has lain in one place, roughly, and where: see `settle.rs`.
    pub(crate) lain: u16,
    pub(crate) bed: Place,
    /// Part of someone who has gone limp: see `ragdoll.rs`.
    pub(crate) limb: Limb,
}

/// Where a loose thing was put when its part of the world was made, and as which
/// of the things there.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Origin {
    pub tract: Tract,
    pub n: usize,
    pub at: (f32, f32),
}

/// A chain or a bridge that was put up, and what it was then.
#[derive(Clone)]
pub(crate) struct Hung {
    pub what: (Thing, i32, i32),
    pub from: Origin,
    pub id: u32,
    pub links: usize,
}

/// A chunk's place, and its cells.
pub(crate) type Peek = ((i32, i32), Box<[u16; (CHUNK * CHUNK) as usize]>);

/// A position and a turn (as cosine and sine).
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Place {
    pub x: f32,
    pub y: f32,
    pub cos: f32,
    pub sin: f32,
}

impl Place {
    pub fn at(x: f32, y: f32) -> Place {
        Place { x, y, cos: 1.0, sin: 0.0 }
    }
    pub(crate) fn of(b: &RigidBody) -> Place {
        let (p, r) = (b.translation(), b.rotation().transform_vector(Vector::new(1.0, 0.0)));
        Place { x: p.x, y: p.y, cos: r.x, sin: r.y }
    }
    /// Local offset to world.
    pub fn out(&self, dx: f32, dy: f32) -> (f32, f32) {
        (self.x + self.cos * dx - self.sin * dy, self.y + self.sin * dx + self.cos * dy)
    }
    /// World to local offset.
    pub fn local(&self, x: f32, y: f32) -> (f32, f32) {
        let (dx, dy) = (x - self.x, y - self.y);
        (self.cos * dx + self.sin * dy, self.cos * dy - self.sin * dx)
    }
}

impl Body {
    pub(crate) fn solid(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && x < self.w && y < self.h && is_solid(self.cells[(y * self.w + x) as usize])
    }

    /// Half the size of its bounding box as it lies.
    pub(crate) fn reach(&self, p: &Place) -> (f32, f32) {
        let (ex, ey) = (self.cx.max(self.w as f32 - self.cx), self.cy.max(self.h as f32 - self.cy));
        (p.cos.abs() * ex + p.sin.abs() * ey, p.sin.abs() * ex + p.cos.abs() * ey)
    }

    /// The picture's pixel at a world cell, by the last stamp.
    fn pixel_at(&self, x: i32, y: i32) -> Option<usize> {
        let (lx, ly) = self.pose.local(x as f32 + 0.5, y as f32 + 0.5);
        let (px, py) = ((lx + self.cx).floor() as i32, (ly + self.cy).floor() as i32);
        (px >= 0 && py >= 0 && px < self.w && py < self.h).then(|| (py * self.w + px) as usize)
    }

    /// Parts its pillars from what lies on them: they only ever stood under it.
    fn unload(&mut self) {
        let mat = |b: &Body, i: usize| (b.cells[i] >> 8) as Mat;
        for i in self.w as usize..self.cells.len() {
            let over = i - self.w as usize;
            if mat(self, i) == PILLAR && mat(self, over) != PILLAR && is_solid(self.cells[over]) {
                self.set(i, 0);
                self.dirty = true;
            }
        }
    }

    pub(crate) fn set(&mut self, i: usize, c: u16) {
        self.cells[i] = c;
        self.px[i] = color((c >> 8) as Mat, c as u8);
    }

    /// Neither burning nor about to be mended.
    pub(crate) fn whole(&self) -> bool {
        self.embers == 0 && !self.dirty
    }

    /// Every cell it covers, and what lies there.
    pub(crate) fn lying(&self) -> Vec<(i32, i32, u16)> {
        let at = |&(x, y): &(i32, i32)| self.pixel_at(x, y).map(|i| (x, y, self.cells[i])).filter(|c| c.2 != 0);
        self.stamped.iter().filter_map(at).map(|(x, y, c)| (x, y, cell((c >> 8) as Mat, c as u8 & 15))).collect()
    }

    /// The same, with the colour of each.
    pub(crate) fn lying_px(&self) -> Vec<(i32, i32, u16, u32)> {
        self.stamped.iter().filter_map(|&(x, y)| self.pixel_at(x, y).map(|i| (x, y, self.cells[i], self.px[i]))).filter(|c| c.2 != 0).collect()
    }

    pub fn count(&self) -> usize {
        self.cells.iter().filter(|c| is_solid(**c)).count()
    }
}

fn is_solid(c: u16) -> bool {
    info((c >> 8) as Mat).kind == Kind::Solid
}

/// A body outside the loaded window.
#[derive(Clone)]
pub(crate) struct Dormant {
    pub(crate) place: Place,
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) cells: Vec<u16>,
    pub(crate) prop: Option<Prop>,
    /// Half its longest side, for deciding when it fits in the window.
    pub(crate) reach: i32,
    pub(crate) plank: bool,
    pub(crate) aloft: bool,
    pub(crate) origin: Option<Origin>,
}

/// A loose cell in flight.
#[derive(Clone, Copy)]
pub struct Part {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub c: u16,
    life: u16,
}

/// Cells of liquid that touch each other, and of the metal that touches them.
pub struct Pool {
    pub cells: Vec<(i32, i32)>,
    pub metal: Vec<(i32, i32)>,
}

impl Pool {
    pub fn all(self) -> Vec<(i32, i32)> {
        [self.cells, self.metal].concat()
    }

    /// Whether an actor stands in it, or right on it, or touches its metal.
    pub fn wets(&self, a: &crate::actor::Actor) -> bool {
        let (x, y) = a.cell();
        self.cells.iter().any(|&(cx, cy)| cx >= x && cx < x + a.w && cy >= y && cy <= y + a.h)
            || self.metal.iter().any(|&(cx, cy)| cx >= x - 1 && cx <= x + a.w && cy >= y - 1 && cy <= y + a.h)
    }
}

/// Something the player should hear or feel.
#[derive(Clone, Copy, Debug)]
pub enum Fx {
    /// A body landed hard: position and speed.
    Thud(f32, f32, f32),
    /// Something broke: position and how many cells.
    Crack(f32, f32, u32),
    /// An explosion: position and radius.
    Boom(f32, f32, f32),
}

#[derive(Default, Clone, Copy)]
struct TileState {
    built: bool,
    collider: Option<ColliderHandle>,
}

/// What the world keeps of a player: a stand-in that bumps into things, the
/// chain they hold, and what `hang.rs` has to remember.
#[derive(Clone)]
pub(crate) struct Stand {
    pub pawn: RigidBodyHandle,
    pub rider: Option<Rider>,
    pub no_grab: u8,
    pub last_hp: f32,
}

#[derive(Clone)]
pub struct World {
    pub grid: Grid,
    /// The part of the world the player is in, and those around it that are
    /// ready, or on their way: see `streams.rs`.
    pub floor: Floor,
    pub(crate) around: Vec<Floor>,
    pub(crate) works: Option<Works>,
    /// The seed the world is made from.
    pub(crate) seed: u32,
    /// Parts whose loose things were handed out, and those with an open gate.
    pub(crate) known: BTreeSet<Tract>,
    pub(crate) opened: BTreeSet<Tract>,
    /// Which chunk each slot of the window holds.
    held: Vec<Option<(i32, i32)>>,
    /// Chunks changed and then unloaded, and how chunks differ from the way they
    /// were made: see `keep.rs`.
    pub(crate) saved: BTreeMap<(i32, i32), Vec<u8>>,
    pub(crate) scars: Scars,
    /// What is known from an earlier session of parts not been to in this one.
    pub(crate) past: Past,
    pub phys: Physics,
    tiles: Vec<TileState>,
    pub bodies: Vec<Option<Box<Body>>>,
    pub(crate) dormant: Vec<Dormant>,
    pub parts: Vec<Part>,
    pub(crate) loose: VecDeque<(i32, i32)>,
    booms: Vec<(f32, f32, f32)>,
    pub fx: Vec<Fx>,
    /// A body that follows the player so that things slide off them.
    pub(crate) pawn: RigidBodyHandle,
    /// The chains, and the body that stands for the walls they hang from.
    pub chains: Vec<Chain>,
    pub(crate) chain_ids: u32,
    pub(crate) post: RigidBodyHandle,
    /// What hangs on chains outside the window.
    pub(crate) kin: Vec<Kin>,
    /// Whoever holds on to a chain.
    pub rider: Option<Rider>,
    /// The same of the other players: see `party.rs`.
    pub(crate) others: Vec<Stand>,
    /// Where the middle of the body being broken up was, in its picture.
    pub(crate) broken: (f32, f32),
    /// Ticks before a chain can be caught again, and the
    /// rider's health: see `hang.rs`.
    pub(crate) no_grab: u8,
    pub(crate) last_hp: f32,
    /// The tick from which nitre can go off again.
    nitre: u32,
    /// Water with a shock running through it: cells to draw sparks at, and
    /// ticks left.
    pub live: Vec<(i32, i32, u8)>,
    pub loaded_chunks: u32,
    /// Chains and bridges still to be hung, when their place is loaded.
    pub(crate) unhung: Vec<(Thing, i32, i32, Origin)>,
    pub(crate) hung: Vec<Hung>,
    /// Which loose things were still in their places in parts of the world that
    /// are too far off to be ready.
    pub(crate) left: BTreeMap<Tract, (Vec<bool>, Vec<bool>)>,
    /// Chunks outside the window that were looked at, or that are about to be
    /// needed: see `look` and `foresee`. Nothing changes them until they load.
    pub(crate) peeked: RefCell<Vec<Peek>>,
    /// A cell of each piece of rubble that lies on sand alone.
    pub(crate) perches: Vec<(i32, i32)>,
    /// The fallen.
    pub(crate) dolls: Dolls,
    /// What the window was last asked to surround.
    pub(crate) eye: (f32, f32),
    /// Whether everything has to wait for a part of the world to be ready.
    pub(crate) late: bool,
    /// Rooms made ready so far.
    pub(crate) laid: usize,
}

impl World {
    /// The world with this seed, from this part of it on.
    pub fn open(seed: u32, t: Tract) -> World {
        World::new(Floor::of(seed, t).finish())
    }

    /// The world that a floor is part of, or a floor by itself.
    pub fn new(floor: Floor) -> World {
        let mut w = World::bare(floor);
        w.hand_out();
        w
    }

    /// The same, before any loose things are in it.
    pub(crate) fn bare(floor: Floor) -> World {
        let mut phys = Physics(PhysicsWorld::new());
        phys.gravity = Vector::new(0.0, GRAVITY * floor.gravity());
        phys.integration_parameters.length_unit = 14.0;
        let pawn = new_pawn(&mut phys);
        let post = phys.insert_body(RigidBodyBuilder::fixed());
        let mut w = World {
            grid: Grid::new(),
            held: vec![None; (SLOTS * SLOTS) as usize],
            saved: BTreeMap::new(),
            scars: Scars::default(),
            past: Past::default(),
            around: Vec::new(),
            works: None,
            seed: floor.lay.world,
            known: BTreeSet::new(),
            opened: BTreeSet::new(),
            phys,
            tiles: vec![TileState::default(); (TILES * TILES) as usize],
            bodies: (0..MAX_BODIES).map(|_| None).collect(),
            dormant: Vec::new(),
            parts: Vec::new(),
            loose: VecDeque::new(),
            booms: Vec::new(),
            fx: Vec::new(),
            pawn,
            chains: Vec::new(),
            chain_ids: 0,
            post,
            kin: Vec::new(),
            rider: None,
            others: Vec::new(),
            broken: (0.0, 0.0),
            no_grab: 0,
            last_hp: 0.0,
            nitre: 0,
            live: Vec::new(),
            loaded_chunks: 0,
            unhung: Vec::new(),
            hung: Vec::new(),
            left: BTreeMap::new(),
            peeked: RefCell::default(),
            eye: (0.0, 0.0),
            late: false,
            laid: 0,
            perches: Vec::new(),
            dolls: Dolls::default(),
            floor,
        };
        w.grid.rng = w.floor.seed | 1;
        w
    }

    // ------------------------------------------------------------- streaming

    /// Slides the loaded window so that it surrounds (`x`, `y`).
    pub fn focus(&mut self, x: f32, y: f32) {
        let (nx, ny) = self.corner_for(x, y);
        let first = self.held.iter().all(|h| h.is_none());
        let was = std::mem::replace(&mut self.eye, (x, y));
        if (nx, ny) == (self.grid.x0, self.grid.y0) && !first {
            return self.foresee(x - was.0, y - was.1);
        }
        self.ready_around(nx, ny);
        let (n, slots) = (self.grid.n, self.grid.slots());
        let inside = |x0: i32, y0: i32, x1: i32, y1: i32| x0 >= nx && y0 >= ny && x1 < nx + n && y1 < ny + n;
        // Bodies leave first, so their cells don't get saved with a chunk.
        self.rest_dolls(nx, ny);
        for s in 0..self.bodies.len() {
            let Some(b) = self.bodies[s].as_ref().filter(|b| !b.tied) else { continue };
            let p = Place::of(&self.phys.bodies[b.rb]);
            let r = b.w.max(b.h);
            let (x, y) = (p.x as i32, p.y as i32);
            if !inside(x - r - 4, y - r - 4, x + r + 4, y + r + 4) {
                let d = self.put_away(s).unwrap();
                self.dormant.push(d);
            }
        }
        self.rest_chains(nx, ny);
        for cy in 0..slots {
            for cx in 0..slots {
                let at = (nx / CHUNK + cx, ny / CHUNK + cy);
                let slot = self.grid.slot(at.0 * CHUNK, at.1 * CHUNK);
                if self.held[slot] == Some(at) {
                    continue;
                }
                if let Some(old) = self.held[slot] {
                    self.unload(old);
                }
                self.held[slot] = Some(at);
                let peeked = self.peeked.get_mut();
                match peeked.iter().position(|p| p.0 == at) {
                    Some(k) => self.grid.load_chunk(at.0, at.1, &peeked.swap_remove(k).1),
                    None => {
                        let cells = self.fetch(at.0, at.1);
                        self.grid.load_chunk(at.0, at.1, &cells);
                    }
                }
                self.loaded_chunks += 1;
            }
        }
        (self.grid.x0, self.grid.y0) = (nx, ny);
        self.loose.retain(|&(x, y)| inside(x, y, x, y));
        self.parts.retain(|p| inside(p.x as i32, p.y as i32, p.x as i32, p.y as i32));
        for (t, x, y, from) in std::mem::take(&mut self.unhung) {
            // They needn't fit: what sticks out of the window is held still.
            let (w, up, h, bodies) = match t {
                Thing::Chain(len, _) => (0, 60, len + 40, 1),
                Thing::Tether(len, _) => (0, len + 40, 60, 1),
                Thing::Bridge(w) => (w, 8, 24, World::planks_for(w)),
                _ => continue,
            };
            let apart = x + w + 20 < nx || x - 20 >= nx + n || y + h < ny || y - up >= ny + n;
            if apart || self.bodies.iter().filter(|b| b.is_none()).count() < bodies {
                self.unhung.push((t, x, y, from));
                continue;
            }
            let ids = self.chain_ids;
            match t {
                Thing::Chain(len, load) => self.hang(x, y, len, load),
                Thing::Tether(len, p) => self.tether(x, y, len, p),
                _ => self.bridge(x, y, x + w, y),
            }
            if let Some(c) = self.chains.last().filter(|_| self.chain_ids > ids) {
                self.hung.push(Hung { what: (t, x, y), from, id: c.id, links: c.links.len() });
            }
        }
        // Those left far behind are of no more use.
        let near = |c: i32, n: i32| c >= n / CHUNK - 3 && c < n / CHUNK + slots + 3;
        self.peeked.get_mut().retain(|p| near(p.0 .0, nx) && near(p.0 .1, ny));
        self.rouse_chains();
        self.pin_far();
        self.rouse_dolls();
        let mut i = 0;
        while i < self.dormant.len() {
            let d = &self.dormant[i];
            let (x, y, r) = (d.place.x as i32, d.place.y as i32, d.reach + 12);
            if inside(x - r, y - r, x + r, y + r) && self.free_slot().is_some() {
                let d = self.dormant.swap_remove(i);
                self.bring_back(d);
            } else {
                i += 1;
            }
        }
    }

    /// Gets one chunk ready that the window will want if it goes on the way
    /// it is going, so that they needn't all be painted on the same tick.
    fn foresee(&mut self, dx: f32, dy: f32) {
        let (half, slots) = (self.grid.n / 2, self.grid.slots());
        let next = |v: f32, d: f32, at: i32| {
            let off = v as i32 - half - at;
            // It has a third of the way to go, or more, when this starts.
            if d > 0.0 && off > -8 { CHUNK } else if d < 0.0 && off < 8 { -CHUNK } else { 0 }
        };
        let (x0, y0) = (self.grid.x0, self.grid.y0);
        let (sx, sy) = (next(self.eye.0, dx, x0), next(self.eye.1, dy, y0));
        for (sx, sy) in [(sx, 0), (0, sy), (sx, sy)] {
            if sx == 0 && sy == 0 {
                continue;
            }
            let (cx, cy) = ((x0 + sx) / CHUNK, (y0 + sy) / CHUNK);
            for i in 0..slots * slots {
                let at = (cx + i % slots, cy + i / slots);
                let here = at.0 >= x0 / CHUNK && at.0 < x0 / CHUNK + slots && at.1 >= y0 / CHUNK && at.1 < y0 / CHUNK + slots;
                if !here && !self.peeked.get_mut().iter().any(|p| p.0 == at) {
                    let cells = Box::new(self.fetch(at.0, at.1));
                    return self.peeked.get_mut().push((at, cells));
                }
            }
        }
    }

    /// Where the window should start to surround a place.
    pub(crate) fn corner_for(&self, x: f32, y: f32) -> (i32, i32) {
        (corner(x, self.grid.x0, self.grid.n), corner(y, self.grid.y0, self.grid.n))
    }

    pub(crate) fn is_held(&self, at: (i32, i32)) -> bool {
        self.held[self.grid.slot(at.0 * CHUNK, at.1 * CHUNK)] == Some(at)
    }

    /// Takes a body out of the world, to be brought back later.
    pub(crate) fn put_away(&mut self, s: usize) -> Option<Dormant> {
        self.unstamp(s);
        let b = self.bodies[s].take()?;
        let old = self.phys.remove_body(b.rb)?;
        let place = Place::of(&old).or(b.pose);
        Some(Dormant { place, reach: b.w.max(b.h), w: b.w, h: b.h, cells: b.cells, prop: b.prop, plank: b.plank, aloft: b.aloft, origin: b.origin })
    }

    pub(crate) fn bring_back(&mut self, d: Dormant) -> Option<usize> {
        let s = self.add_body(d.w, d.h, d.cells, d.place, Vector::ZERO, 0.0, d.prop)?;
        if d.aloft {
            self.loft(s);
        }
        self.grid.lax[s] = d.plank;
        let b = self.bodies[s].as_mut().unwrap();
        (b.plank, b.origin) = (d.plank, d.origin);
        Some(s)
    }

    /// Puts every chunk away, for a window of another width.
    pub(crate) fn unload_all(&mut self, n: i32) {
        for slot in 0..self.held.len() {
            if let Some(old) = self.held[slot].take() {
                self.unload(old);
            }
        }
        self.grid.n = n;
        self.grid.forget();
    }

    fn unload(&mut self, (cx, cy): (i32, i32)) {
        if self.grid.is_touched(cx, cy) && self.floor_at(cx * CHUNK, cy * CHUNK).is_some() {
            self.saved.insert((cx, cy), self.grid.pack_chunk(cx, cy));
            self.scars.stale.insert((cx, cy));
        }
        for ty in 0..CHUNK / TILE {
            for tx in 0..CHUNK / TILE {
                let t = &mut self.tiles[self.grid.tile(cx * CHUNK + tx * TILE, cy * CHUNK + ty * TILE)];
                let old = std::mem::take(t);
                if let Some(c) = old.collider {
                    self.phys.remove_collider(c);
                }
            }
        }
    }

    /// A chunk's cells: as they were left, or freshly painted.
    pub(crate) fn fetch(&self, cx: i32, cy: i32) -> [u16; (CHUNK * CHUNK) as usize] {
        let mats = match self.saved.get(&(cx, cy)) {
            Some(rle) => {
                let mut m = [EMPTY; (CHUNK * CHUNK) as usize];
                let mut at = 0;
                for run in rle.chunks_exact(2) {
                    m[at..at + run[0] as usize].fill(run[1]);
                    at += run[0] as usize;
                }
                m
            }
            None => {
                let mut m = self.floor_at(cx * CHUNK, cy * CHUNK).map_or([BEDROCK; (CHUNK * CHUNK) as usize], |f| f.paint(cx, cy));
                self.scars.mark((cx, cy), &mut m);
                m
            }
        };
        shaded(&mats, cx, cy)
    }

    /// Bytes held for chunks that were changed and unloaded.
    pub fn saved_bytes(&self) -> usize {
        self.saved.values().map(|s| s.len()).sum()
    }

    // ---------------------------------------------------------------- bodies

    pub(crate) fn free_slot(&self) -> Option<usize> {
        self.bodies.iter().position(|b| b.is_none())
    }

    /// Adds a body whose centre of mass lies at `place`. Returns its slot.
    #[allow(clippy::too_many_arguments)]
    pub fn add_body(&mut self, w: i32, h: i32, cells: Vec<u16>, place: Place, vel: Vector, spin: f32, prop: Option<Prop>) -> Option<usize> {
        let slot = self.free_slot()?;
        let (mut mass, mut cx, mut cy) = (0.0, 0.0, 0.0);
        for (i, &c) in cells.iter().enumerate().filter(|(_, c)| **c != 0) {
            let d = info((c >> 8) as Mat).density;
            mass += d;
            cx += d * (i as i32 % w) as f32;
            cy += d * (i as i32 / w) as f32;
        }
        let n = cells.iter().filter(|c| **c != 0).count();
        if n == 0 || mass <= 0.0 {
            return None;
        }
        let (cx, cy) = (cx / mass + 0.5, cy / mass + 0.5);
        let shape = outline(&cells, w, h, cx, cy)?;
        let rb = self.phys.insert_body(
            RigidBodyBuilder::dynamic()
                .pose(pose(&place))
                .linvel(vel)
                .angvel(spin)
                .angular_damping(0.4)
                .soft_ccd_prediction(8.0)
                .user_data(slot as u128),
        );
        let slick = cells.iter().filter(|&&c| (c >> 8) as Mat == ICE).count() * 2 > n;
        let area = shape.mass_properties(1.0).mass().max(1.0);
        let collider = self.phys.insert_collider(
            ColliderBuilder::new(shape)
                .density(mass * CELL_MASS / area)
                .friction(if slick { 0.04 } else { 0.7 })
                .restitution(0.05)
                .collision_groups(groups(BODIES, Group::ALL)),
            Some(rb),
        );
        let px = cells.iter().map(|&c| color((c >> 8) as Mat, c as u8)).collect();
        let embers = cells.iter().filter(|&&c| (c >> 8) as Mat == EMBER).count() as u32;
        let drums = cells.iter().any(|&c| (c >> 8) as Mat == PILLAR);
        let mut b = Body {
            w,
            h,
            cells,
            px,
            cx,
            cy,
            prop,
            rb,
            collider,
            stamped: Vec::new(),
            pose: place,
            feelers: Vec::new(),
            support: 0.0,
            density: mass / n as f32,
            embers,
            dirty: false,
            // Pillars come apart at once, and burst again and again on their way down.
            cool: if drums { 4 } else { 20 },
            before: vel,
            thrown: 0,
            met: 0,
            plank: false,
            tied: false,
            aloft: false,
            far: false,
            origin: None,
            lain: 0,
            bed: place,
            limb: Limb::No,
        };
        if drums {
            b.unload();
        }
        (self.grid.lax[slot], self.grid.limp[slot]) = (false, false);
        let (thin, slight) = manner(&b);
        (self.grid.thin[slot], self.grid.slight[slot]) = (thin, slight);
        if thin {
            // Whoever walks through a board doesn't take it along.
            self.phys.colliders[collider].set_collision_groups(groups(BODIES, Group::ALL & !PAWN));
        }
        b.feelers = feelers(&b);
        self.bodies[slot] = Some(Box::new(b));
        self.stamp(slot);
        Some(slot)
    }

    pub fn velocity(&self, slot: usize) -> (f32, f32) {
        self.bodies[slot].as_ref().map_or((0.0, 0.0), |b| {
            let v = self.phys.bodies[b.rb].linvel();
            (v.x, v.y)
        })
    }

    /// Where a body is now, for drawing.
    pub fn place(&self, b: &Body) -> Place {
        Place::of(&self.phys.bodies[b.rb])
    }

    pub fn mass(&self, slot: usize) -> f32 {
        self.bodies[slot].as_ref().map_or(0.0, |b| self.phys.bodies[b.rb].mass())
    }

    /// Changes a body's velocity as a blow at (`x`, `y`) would. `dv` is the
    /// change a body of mass 1 gets; heavy ones move less, light ones no more
    /// than `dv`.
    pub fn shove(&mut self, slot: usize, x: f32, y: f32, dvx: f32, dvy: f32) {
        if let Some(b) = &mut self.bodies[slot] {
            let rb = &mut self.phys.bodies[b.rb];
            let j = rb.mass().min(1.0);
            // Hit near the middle, so blows throw more than they spin.
            let c = rb.translation();
            let p = Vector::new(c.x + (x - c.x) * 0.3, c.y + (y - c.y) * 0.3);
            rb.apply_impulse_at_point(Vector::new(dvx * j, dvy * j), p, true);
            b.cool = b.cool.max(6);
        }
    }

    /// Slides a body too heavy to shove along slowly, for whoever leans on it:
    /// nothing may block a doorway for good.
    pub fn budge(&mut self, slot: usize, dir: f32) {
        let Some(b) = &self.bodies[slot] else { return };
        let rb = &mut self.phys.bodies[b.rb];
        let v = rb.linvel();
        if v.x * dir < 26.0 && rb.mass() > 1.5 && !b.tied {
            rb.set_linvel(Vector::new(dir * 26.0, v.y), true);
        }
    }

    /// Keeps a body from breaking in its own fall, for this tick.
    pub fn steady(&mut self, slot: usize) {
        if let Some(b) = self.bodies[slot].as_mut().filter(|b| !b.dirty) {
            b.cool = b.cool.max(2);
        }
    }

    /// Room in the world for one more player.
    pub(crate) fn seat_other(&mut self) {
        let pawn = new_pawn(&mut self.phys);
        self.others.push(Stand { pawn, rider: None, no_grab: 0, last_hp: 0.0 });
    }

    /// Takes the `k`th of the others out of the world.
    pub(crate) fn unseat_other(&mut self, k: usize) {
        self.swap_stand(k);
        self.let_go();
        self.swap_stand(k);
        let o = self.others.remove(k);
        self.phys.remove_body(o.pawn);
    }

    /// Trades places between the player and the `k`th of the others.
    pub(crate) fn swap_stand(&mut self, k: usize) {
        use std::mem::swap;
        let o = &mut self.others[k];
        swap(&mut self.pawn, &mut o.pawn);
        swap(&mut self.rider, &mut o.rider);
        swap(&mut self.no_grab, &mut o.no_grab);
        swap(&mut self.last_hp, &mut o.last_hp);
    }

    pub fn set_pawn(&mut self, x: f32, y: f32) {
        self.phys.bodies[self.pawn].set_next_kinematic_translation(Vector::new(x, y));
    }

    pub fn warp_pawn(&mut self, x: f32, y: f32) {
        self.phys.bodies[self.pawn].set_translation(Vector::new(x, y), true);
    }

    pub(crate) fn unstamp(&mut self, slot: usize) {
        let Some(b) = &mut self.bodies[slot] else { return };
        for (x, y) in std::mem::take(&mut b.stamped) {
            if self.grid.body(x, y) == Some(slot as u8) {
                self.grid.set(x, y, 0);
            }
        }
    }

    /// Writes a body's cells into the grid where it now is, pushing loose
    /// cells out of the way.
    pub(crate) fn stamp(&mut self, slot: usize) {
        self.stamp_from(slot, &[]);
    }

    /// The same for a body that was at `old` until now.
    pub(crate) fn stamp_from(&mut self, slot: usize, old: &[(i32, i32)]) {
        let Some(mut b) = self.bodies[slot].take() else { return };
        let p = Place::of(&self.phys.bodies[b.rb]);
        b.pose = p;
        b.stamped.clear();
        let (rx, ry) = b.reach(&p);
        let mut ousted = Vec::new();
        let (left, right) = ((p.x - rx).floor() as i32 - 1, (p.x + rx).ceil() as i32 + 1);
        let wet = self.in_water(old);
        for y in (p.y - ry).floor() as i32..=(p.y + ry).ceil() as i32 {
            let (mut lx, mut ly) = p.local((p.x - rx).floor() + 0.5, y as f32 + 0.5);
            lx += b.cx;
            ly += b.cy;
            for x in (p.x - rx).floor() as i32..=(p.x + rx).ceil() as i32 {
                let (ix, iy) = (lx.floor() as i32, ly.floor() as i32);
                lx += p.cos;
                ly -= p.sin;
                if ix < 0 || iy < 0 || ix >= b.w || iy >= b.h || !is_dense(b.cells[(iy * b.w + ix) as usize]) || !self.grid.inside(x, y) {
                    continue;
                }
                let there = self.grid.raw(x, y);
                match info((there >> 8) as Mat).kind {
                    // Webs and leaves tear.
                    Kind::Solid if (there >> 8) as Mat == WEB || is_flimsy((there >> 8) as Mat) => {}
                    Kind::Solid | Kind::Body => continue,
                    Kind::Powder if !wet => self.displace(x, y, there, left, right),
                    Kind::Powder | Kind::Liquid => ousted.push((x, y, there)),
                    _ => {}
                }
                self.grid.stamp_body(x, y, slot as u8);
                b.stamped.push((x, y));
            }
        }
        self.bodies[slot] = Some(b);
        if !ousted.is_empty() {
            self.make_way(slot, ousted, old, left, right);
        }
    }

    /// Finds room for a loose cell that a body between columns `left` and
    /// `right` moved onto: on top of whatever lies beside the body, or else
    /// anywhere close.
    pub(crate) fn displace(&mut self, x: i32, y: i32, c: u16, left: i32, right: i32) {
        let sides = if x - left < right - x { [left, right] } else { [right, left] };
        for nx in sides {
            for ny in (y - 60..=y).rev() {
                match self.grid.kind(nx, ny) {
                    Kind::Empty | Kind::Gas => return self.grid.set(nx, ny, c),
                    Kind::Solid | Kind::Body => break,
                    _ => {}
                }
            }
        }
        for (dx, dy) in [(0, -1), (1, 0), (-1, 0)] {
            for i in 1..=44 {
                let (nx, ny) = (x + dx * i, y + dy * i);
                match self.grid.kind(nx, ny) {
                    Kind::Empty | Kind::Gas => return self.grid.set(nx, ny, c),
                    Kind::Solid => break,
                    _ => {}
                }
            }
        }
    }

    /// Water and sand hold bodies up and slow them down.
    fn buoyancy(&mut self) {
        let tick = self.grid.tick;
        for (s, b) in self.bodies.iter_mut().enumerate() {
            let Some(b) = b else { continue };
            let phys = &mut *self.phys;
            let rb = &mut phys.bodies[b.rb];
            let asleep = rb.is_sleeping();
            if b.feelers.is_empty() || (asleep && !(tick + s as u32).is_multiple_of(8)) {
                continue;
            }
            rb.reset_forces(false);
            rb.reset_torques(false);
            let p = Place::of(rb);
            let n = b.feelers.len() as f32;
            let g = rb.mass() * phys.gravity.y;
            let (mut touching, mut wet, mut lift, mut thick) = (0.0, 0.0, 0.0, 0.0);
            let mut hot = None;
            let mut ride = 0;
            let mut pushes = [(Vector::ZERO, 0.0); 12];
            for (i, f) in b.feelers.iter().enumerate() {
                let (x, y) = p.out(f.x, f.y);
                let (mut cx, mut cy) = (x.floor() as i32, y.floor() as i32);
                if self.grid.mat(cx, cy) == EMPTY {
                    // As it settles in, a body leaves a gap that sand has yet
                    // to run into.
                    let (x, y) = p.out(f.x + f.x.signum() * 1.5, f.y + f.y.signum() * 1.5);
                    (cx, cy) = (x.floor() as i32, y.floor() as i32);
                }
                let m = self.grid.mat(cx, cy);
                if y > p.y {
                    ride += belt(m);
                }
                let mut part = 1.0;
                let ratio = match info(m).kind {
                    // Drops in the air are not.
                    Kind::Liquid if !matches!(self.grid.kind(cx, cy + 1), Kind::Empty | Kind::Gas) => {
                        wet += 1.0;
                        thick += (m == QUICKSAND) as i32 as f32;
                        info(m).density / b.density
                    }
                    Kind::Powder => {
                        // The deeper it is, the firmer; the heavier the body,
                        // the further it sinks in.
                        part = self.grid.depth(cx, cy, DEEP) as f32 / DEEP as f32;
                        part * SAND_LIFT / b.density
                    }
                    _ => continue,
                };
                if part == 0.0 {
                    continue;
                }
                if m == LAVA {
                    hot = Some((x as i32, y as i32));
                }
                touching += part;
                lift += ratio / n;
                pushes[i] = (Vector::new(x, y), ratio / n);
            }
            if ride != 0 && !b.tied {
                let way = ride.signum() as f32;
                let v = rb.linvel();
                if asleep {
                    // Blocked, it lies there until the way is clear.
                    let (rx, ry) = b.reach(&p);
                    let clear = |k: f32| !matches!(self.grid.kind((p.x + way * (rx + 2.0)) as i32, (p.y + ry * k) as i32), Kind::Solid | Kind::Body);
                    if [-0.7, 0.0, 0.7].into_iter().all(clear) {
                        rb.wake_up(true);
                    }
                } else if v.x * way < BELT {
                    rb.set_linvel(Vector::new(v.x + way * (BELT - v.x * way).min(PULL), v.y), false);
                }
            }
            let support = touching / n;
            if asleep {
                if support < b.support - 0.15 {
                    rb.wake_up(true);
                }
                continue;
            }
            b.support = support;
            if touching == 0.0 {
                continue;
            }
            // Sand holds a body still; only liquid pushes one up.
            let sandy = 1.0 - wet / touching;
            let cap = if wet > 0.0 { f32::MAX } else { 1.0 };
            let k = g * (cap / lift).min(1.0);
            // Sand under most of a body keeps it level; under one end, tips it.
            let arm = pushes.iter().map(|(at, r)| r * (at.x - p.x)).sum::<f32>() / lift;
            let level = wet == 0.0 && arm.abs() < b.reach(&p).0 * 0.35;
            // What sand can't hold up, but lies still, lies on something else.
            let resting = wet == 0.0 && lift < 1.0 && rb.linvel().length() < 6.0;
            // What falls upward needs no help.
            if !resting && !b.aloft {
                // A force, which works against gravity all through the tick: an
                // impulse would let the body creep.
                rb.add_force(Vector::new(0.0, -lift * k), false);
                // What holds one side up tips the body over, but no faster than
                // things tip: whatever turned up on that side next would only
                // go on turning it, for good.
                let a = rb.angvel();
                let turn = if level { 0.0 } else { -arm * lift * k };
                let ease = if turn * a > 0.0 { (1.0 - a.abs() / TIPPING).max(0.0) } else { 1.0 };
                rb.add_torque(turn * ease, false);
            }
            // What is heavy ploughs on for longer, until it is all but still.
            let (v, a) = (rb.linvel(), rb.angvel());
            let grip = if v.length() < 25.0 { (support * 2.0).min(1.0) * 0.6 } else { support * (0.5 / b.density).min(0.3) };
            let slow = 1.0 - support * 0.05 - grip * sandy - thick / n * 0.22;
            rb.set_linvel(v * slow, false);
            // And it rubs off any spin, wherever it touches.
            rb.set_angvel(a * slow * (1.0 - (support * 3.0).min(1.0) * RUB), false);
            if let Some((x, y)) = hot {
                if tick.is_multiple_of(6) {
                    self.grid.events.push(Event::Heat(s as u8, x, y));
                }
            }
        }
    }

    // --------------------------------------------------------------- terrain

    /// Makes sure every body and link has colliders for the walls around it,
    /// and that they match the walls as they are now.
    fn terrain(&mut self) {
        for s in 0..self.bodies.len() {
            let Some(b) = self.bodies[s].as_ref().filter(|b| !b.far) else { continue };
            let rb = &self.phys.bodies[b.rb];
            let asleep = rb.is_sleeping();
            let p = Place::of(rb);
            let v = rb.linvel() * DT;
            let (rx, ry) = b.reach(&p);
            self.cover(p.x, p.y, rx + v.x.abs() + 4.0, ry + v.y.abs() + 4.0, asleep);
        }
        for c in 0..self.chains.len() {
            let turn = (self.grid.tick + c as u32).is_multiple_of(8);
            for l in 0..self.chains[c].links.len() {
                let l = &self.chains[c].links[l];
                let Some(rb) = self.phys.bodies.get(l.rb).filter(|_| l.slot.is_none()) else { continue };
                let asleep = rb.is_sleeping();
                if asleep && !turn {
                    continue;
                }
                let (p, v) = (rb.translation(), rb.linvel() * DT);
                self.cover(p.x, p.y, v.x.abs() + 5.0, v.y.abs() + 5.0, asleep);
            }
        }
        for k in 0..=self.others.len() {
            let rider = if k == 0 { &self.rider } else { &self.others[k - 1].rider };
            let Some((x, y, vx, vy)) = rider.as_ref().and_then(|r| self.at_rider(r)) else { continue };
            self.cover(x, y, (vx * DT).abs() + 6.0, (vy * DT).abs() + 6.0, false);
        }
    }

    /// Sees to the colliders of the walls in a box.
    fn cover(&mut self, x: f32, y: f32, rx: f32, ry: f32, asleep: bool) {
        let t = |v: f32| (v.floor() as i32).div_euclid(TILE);
        for ty in t(y - ry)..=t(y + ry) {
            for tx in t(x - rx)..=t(x + rx) {
                if !self.grid.inside(tx * TILE, ty * TILE) {
                    continue;
                }
                let i = self.grid.tile(tx * TILE, ty * TILE);
                let known = self.tiles[i].built;
                if (self.grid.stale[i] && known) || (!known && !asleep) {
                    self.build_tile(tx, ty, i);
                }
            }
        }
    }

    fn build_tile(&mut self, tx: i32, ty: i32, i: usize) {
        self.grid.stale[i] = false;
        // Removing the old collider also wakes whatever rested on it.
        if let Some(old) = std::mem::take(&mut self.tiles[i]).collider {
            self.phys.remove_collider(old);
        }
        self.tiles[i].built = true;
        let mut rows = self.grid.tile_mask(tx, ty).map(|r| r as u128);
        let boxes = rectangles(&mut rows);
        let Some(shape) = boxes_shape(&boxes, 0.0, 0.0) else { return };
        let at = Vector::new((tx * TILE) as f32, (ty * TILE) as f32);
        let c = ColliderBuilder::new(shape).translation(at).friction(0.7).collision_groups(groups(TERRAIN, Group::ALL));
        self.tiles[i].collider = Some(self.phys.insert_collider(c, None));
    }

    // -------------------------------------------------------------- breaking

    /// Breaks one cell if `power` is enough, throwing its debris along
    /// (`vx`, `vy`). Works on walls and bodies alike.
    pub fn break_at(&mut self, x: i32, y: i32, power: u8, vx: f32, vy: f32) -> bool {
        if power > 0 && self.cut_at(x, y) {
            self.break_cell(x, y, power, vx, vy);
            return true;
        }
        self.break_cell(x, y, power, vx, vy)
    }

    fn break_cell(&mut self, x: i32, y: i32, power: u8, vx: f32, vy: f32) -> bool {
        let c = self.grid.raw(x, y);
        let m = (c >> 8) as Mat;
        let broken = if m == BODY {
            let Some(b) = &mut self.bodies[c as u8 as usize] else { return false };
            // Whoever lives is hurt by blows, not cut up; nor are they cut twice.
            if matches!(b.limb, Limb::Live | Limb::Fresh(_)) {
                return false;
            }
            let Some(i) = b.pixel_at(x, y) else { return false };
            let was = (b.cells[i] >> 8) as Mat;
            if was == EMPTY || info(was).hard > power {
                return false;
            }
            let shade = b.cells[i] as u8;
            b.set(i, 0);
            b.dirty = true;
            b.cool = b.cool.min(1);
            if b.limb != Limb::No {
                self.nick(c as u8 as usize, x, y);
            }
            (was, shade)
        } else {
            if info(m).kind != Kind::Solid || info(m).hard > power {
                return false;
            }
            self.loose.push_back((x, y));
            (m, c as u8)
        };
        self.grid.set(x, y, 0);
        let debris = info(broken.0).debris;
        let r = self.grid.rand();
        // Sandstone is sand through and through.
        let r = if matches!(broken.0, SANDSTONE | PILLAR) { r & !1 } else { r };
        if broken.0 == FUNGUS && r & 6 == 0 {
            self.spray(x as f32, y as f32, SPORE, 3, 30.0);
        }
        if debris != EMPTY && r & 1 == 0 {
            let (jx, jy) = ((r >> 4 & 63) as f32 - 31.5, (r >> 10 & 63) as f32 - 50.0);
            self.throw(x, y, cell(debris, broken.1 & 15), vx + jx, vy + jy);
        }
        true
    }

    /// Breaks everything within `r` of a point.
    pub fn carve(&mut self, x: f32, y: f32, r: f32, power: u8, vx: f32, vy: f32) -> u32 {
        let mut n = 0;
        self.each_in(x, y, r, |w, cx, cy, _| n += w.break_at(cx, cy, power, vx, vy) as u32);
        n
    }

    fn each_in(&mut self, x: f32, y: f32, r: f32, mut f: impl FnMut(&mut World, i32, i32, f32)) {
        for cy in (y - r).floor() as i32..=(y + r).ceil() as i32 {
            for cx in (x - r).floor() as i32..=(x + r).ceil() as i32 {
                let d = (cx as f32 + 0.5 - x).hypot(cy as f32 + 0.5 - y);
                if d <= r {
                    f(self, cx, cy, d);
                }
            }
        }
    }

    /// Cracks what is within `r` of a point into chunks: breaks the borders of
    /// a Voronoi diagram, and the circle around it, and leaves the rest whole.
    pub fn shatter(&mut self, x: f32, y: f32, r: f32, power: u8, vx: f32, vy: f32) -> u32 {
        let n = (3.0 + r * 0.35).min(9.0) as usize;
        let mut seeds = [(0.0f32, 0.0f32); 9];
        for s in &mut seeds[..n] {
            let (a, d) = (self.grid.rand() as f32 * 0.001, (self.grid.rand() % 1000) as f32 / 1000.0);
            *s = (x + a.cos() * r * d, y + a.sin() * r * d);
        }
        let mut broken = 0;
        self.each_in(x, y, r, |w, cx, cy, d| {
            let (mut a, mut b) = (f32::MAX, f32::MAX);
            for s in &seeds[..n] {
                let d = (cx as f32 + 0.5 - s.0).hypot(cy as f32 + 0.5 - s.1);
                if d < a {
                    (a, b) = (d, a);
                } else if d < b {
                    b = d;
                }
            }
            if b - a < 1.3 || d > r - 1.2 {
                broken += w.break_at(cx, cy, power, vx, vy) as u32;
            }
        });
        if broken > 0 {
            self.fx.push(Fx::Crack(x, y, broken));
        }
        broken
    }

    /// Sets off an explosion at the end of this tick.
    pub fn explode(&mut self, x: f32, y: f32, r: f32) {
        if self.booms.len() < 6 {
            self.booms.push((x, y, r));
        }
    }

    fn boom(&mut self, x: f32, y: f32, r: f32) {
        self.fx.push(Fx::Boom(x, y, r));
        self.carve(x, y, r * 0.45, 3, 0.0, -60.0);
        self.shatter(x, y, r * 0.85, 3, 0.0, -60.0);
        self.each_in(x, y, r * 0.6, |w, cx, cy, _| {
            if w.grid.mat(cx, cy) == EMPTY && w.grid.rand() & 3 == 0 {
                w.grid.set_mat(cx, cy, FIRE);
            }
        });
        self.blast_chains(x, y, r);
        self.blast_dolls(x, y, r);
        for s in 0..self.bodies.len() {
            let Some(b) = &self.bodies[s] else { continue };
            let p = Place::of(&self.phys.bodies[b.rb]);
            let (dx, dy) = (p.x - x, p.y - y);
            let d = dx.hypot(dy).max(1.0);
            if d < r * 2.2 {
                let k = 420.0 * (1.0 - d / (r * 2.2));
                self.shove(s, x, y, dx / d * k, dy / d * k - k * 0.4);
            }
        }
    }

    /// Lets go of wall pieces that nothing holds up any more.
    fn detach(&mut self) {
        if self.loose.is_empty() {
            return;
        }
        self.grid.begin_search();
        // Searches that reach a big piece of wall are the slow ones; after a
        // few, leave the rest for the next tick.
        let mut anchored = 0;
        while let Some((x, y)) = self.loose.pop_front() {
            for (nx, ny) in [(x, y + 1), (x + 1, y), (x - 1, y), (x, y - 1)] {
                if self.loosen(nx, ny) {
                    continue;
                }
                // What burns goes in its own time.
                if self.grid.mat(nx, ny) != EMBER {
                    self.crumb(nx, ny);
                }
                let solid = self.grid.kind(nx, ny) == Kind::Solid;
                match self.grid.island(nx, ny, MAX_PIECE, MAX_SPAN) {
                    Some(cells) => self.uproot(&cells),
                    None => anchored += solid as u32,
                }
            }
            if anchored > 400 {
                break;
            }
        }
    }

    /// Knocks a crumb of wall to loose bits, if (`x`, `y`) is part of one.
    pub(crate) fn crumb(&mut self, x: i32, y: i32) {
        let Some((cells, n)) = self.grid.speck(x, y) else { return };
        for &(x, y) in &cells[..n] {
            let c = self.grid.raw(x, y);
            self.grid.set(x, y, 0);
            let to = info((c >> 8) as Mat).debris;
            let r = self.grid.rand();
            if to != EMPTY && r & 1 == 0 {
                self.throw(x, y, cell(to, c as u8 & 15), (r >> 3 & 63) as f32 - 32.0, -((r >> 9 & 63) as f32));
            }
        }
    }

    /// Turns cells of the grid into a body.
    pub(crate) fn uproot(&mut self, cells: &[(i32, i32)]) {
        if cells.is_empty() {
            return;
        }
        // Webs and lone vines just go.
        let soft = cells.iter().filter(|&&(x, y)| matches!(self.grid.mat(x, y), WEB | VINE)).count();
        if soft * 4 > cells.len() * 3 {
            return cells.iter().for_each(|&(x, y)| self.grid.set(x, y, 0));
        }
        // Gratings are bolted down, along with whatever they carry.
        if cells.iter().any(|&(x, y)| self.grid.mat(x, y) == GRATE) {
            return;
        }
        let x0 = cells.iter().map(|c| c.0).min().unwrap();
        let y0 = cells.iter().map(|c| c.1).min().unwrap();
        let w = cells.iter().map(|c| c.0).max().unwrap() - x0 + 1;
        let h = cells.iter().map(|c| c.1).max().unwrap() - y0 + 1;
        let mut pic = vec![0u16; (w * h) as usize];
        for &(x, y) in cells {
            pic[((y - y0) * w + x - x0) as usize] = self.grid.raw(x, y);
            self.grid.set(x, y, 0);
        }
        if cells.len() < MIN_PIECE || self.free_slot().is_none() {
            return self.crumble(&pic, w, &Place::at(x0 as f32, y0 as f32), 0.0, 0.0, Vector::ZERO);
        }
        let (cx, cy) = center(&pic, w);
        self.add_body(w, h, pic, Place::at(x0 as f32 + cx, y0 as f32 + cy), Vector::ZERO, 0.0, None);
    }

    /// Scatters a picture's cells as loose debris.
    pub(crate) fn crumble(&mut self, pic: &[u16], w: i32, p: &Place, cx: f32, cy: f32, v: Vector) {
        for (i, &c) in pic.iter().enumerate().filter(|(_, c)| **c != 0) {
            let (x, y) = p.out((i as i32 % w) as f32 + 0.5 - cx, (i as i32 / w) as f32 + 0.5 - cy);
            let m = (c >> 8) as Mat;
            let to = if info(m).kind == Kind::Solid { info(m).debris } else { m };
            let r = self.grid.rand();
            if to != EMPTY && (to == m || r & 1 == 0 || matches!(m, SANDSTONE | PILLAR)) {
                self.throw(x as i32, y as i32, cell(to, c as u8 & 15), v.x + (r >> 3 & 63) as f32 - 32.0, v.y - (r >> 9 & 63) as f32);
            }
        }
    }

    /// Rebuilds bodies that lost pixels, splitting the ones that came apart.
    fn mend(&mut self) {
        for s in 0..self.bodies.len() {
            let Some(b) = &mut self.bodies[s] else { continue };
            b.cool = b.cool.saturating_sub(1);
            b.thrown = b.thrown.saturating_sub(1);
            b.met = b.met.saturating_sub(1);
            if b.dirty && b.cool == 0 {
                self.split(s);
            }
        }
    }

    fn split(&mut self, s: usize) {
        self.unstamp(s);
        let b = self.bodies[s].take().unwrap();
        let place = b.pose;
        let old = self.phys.remove_body(b.rb).unwrap();
        // The body may have moved since its cells were hit; keep up with it.
        let place = Place::of(&old).or(place);
        self.broken = (b.cx, b.cy);
        if b.prop == Some(Prop::Keg) {
            if b.tied {
                self.retie(s as u8, |_, _| None);
            }
            return self.explode(place.x, place.y, 30.0);
        }
        let velocity = |x: f32, y: f32| old.velocity_at_point(Vector::new(x, y));
        // A breached container spills.
        let mut cells = b.cells;
        let spilled: Vec<u16> = cells.iter_mut().map(|c| if is_solid(*c) { 0 } else { std::mem::take(c) }).collect();
        self.crumble(&spilled, b.w, &place, b.cx, b.cy, old.linvel());

        let mut group = vec![0u16; cells.len()];
        let mut stack = Vec::new();
        let mut pieces = 0;
        // Where each piece went: its slot, and its corner in the old picture.
        let mut went: Vec<Option<(u8, i32, i32)>> = Vec::new();
        for start in 0..cells.len() {
            if cells[start] == 0 || group[start] != 0 {
                continue;
            }
            pieces += 1;
            group[start] = pieces;
            stack.push(start as i32);
            let (mut n, mut x0, mut y0, mut x1, mut y1) = (0, b.w, b.h, 0, 0);
            while let Some(i) = stack.pop() {
                n += 1;
                let (x, y) = (i % b.w, i / b.w);
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                for (nx, ny) in [(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)] {
                    let j = ny * b.w + nx;
                    if nx >= 0 && ny >= 0 && nx < b.w && ny < b.h && cells[j as usize] != 0 && group[j as usize] == 0 {
                        group[j as usize] = pieces;
                        stack.push(j);
                    }
                }
            }
            let (w, h) = (x1 - x0 + 1, y1 - y0 + 1);
            let mut pic = vec![0u16; (w * h) as usize];
            for y in 0..h {
                for x in 0..w {
                    let i = ((y0 + y) * b.w + x0 + x) as usize;
                    if group[i] == pieces {
                        pic[(y * w + x) as usize] = cells[i];
                    }
                }
            }
            let (cx, cy) = center(&pic, w);
            let (wx, wy) = place.out(x0 as f32 + cx - b.cx, y0 as f32 + cy - b.cy);
            let at = Place { x: wx, y: wy, ..place };
            let v = velocity(wx, wy);
            went.push(None);
            if n < (if b.limb == Limb::No { MIN_PIECE } else { MIN_LIMB }) || self.free_slot().is_none() {
                self.crumble(&pic, w, &at, cx, cy, v);
            } else if let Some(slot) = self.add_body(w, h, pic, at, v, old.angvel(), None) {
                let piece = self.bodies[slot].as_mut().unwrap();
                (piece.thrown, piece.plank) = (b.thrown, b.plank);
                if b.limb != Limb::No {
                    // Limbs keep the colours of whoever they were part of.
                    let from = |i: usize| (y0 + i as i32 / w) * b.w + x0 + i as i32 % w;
                    (0..piece.px.len()).filter(|&i| piece.cells[i] != 0).for_each(|i| piece.px[i] = b.px[from(i) as usize]);
                }
                self.grid.lax[slot] = b.plank;
                if b.aloft {
                    self.loft(slot);
                }
                *went.last_mut().unwrap() = Some((slot as u8, x0, y0));
            }
        }
        // Which piece still has cells near a point, and where that is in it.
        let find = |x: f32, y: f32| {
            let (cx, cy) = (x.floor() as i32, y.floor() as i32);
            let near = (0..49).map(|i| (i % 7 - 3, i / 7 - 3)).filter_map(|(dx, dy)| {
                let (x, y) = (cx + dx, cy + dy);
                let g = if x >= 0 && y >= 0 && x < b.w && y < b.h { group[(y * b.w + x) as usize] } else { 0 };
                (g > 0).then_some((dx * dx + dy * dy, g))
            });
            let (_, g) = near.min()?;
            let (slot, x0, y0) = went[g as usize - 1]?;
            Some((slot, x - x0 as f32, y - y0 as f32))
        };
        if b.tied {
            // A chain stays on the piece that still has cells at its hook.
            self.retie(s as u8, find);
        }
        if b.limb != Limb::No {
            let pieces: Vec<u8> = went.iter().flatten().map(|p| p.0).collect();
            self.regrow(b.rb, &pieces, find);
        }
    }

    // ------------------------------------------------------------------ fire

    fn events(&mut self) {
        for e in std::mem::take(&mut self.grid.events) {
            match e {
                Event::Lost(x, y) => self.loose.push_back((x, y)),
                Event::Heat(s, x, y) => {
                    let Some(b) = &mut self.bodies[s as usize] else { continue };
                    let Some(i) = b.pixel_at(x, y) else { continue };
                    let m = (b.cells[i] >> 8) as Mat;
                    if b.limb == Limb::Live {
                        continue;
                    }
                    if b.limb != Limb::No {
                        self.sear(s as usize, i, x, y);
                    }
                    let Some(b) = &mut self.bodies[s as usize] else { continue };
                    if m == KEG {
                        b.dirty = true;
                    } else if m == ICE {
                        b.set(i, 0);
                        b.dirty = true;
                        b.cool = b.cool.max(20);
                        self.throw(x, y, cell(WATER, 8), 0.0, -20.0);
                    } else if m == WEB {
                        b.set(i, 0);
                        b.dirty = true;
                    } else if info(m).burn > 0 && info(m).kind == Kind::Solid {
                        b.set(i, cell(EMBER, 9));
                        b.embers += 1;
                    }
                }
                Event::Blast(x, y) => {
                    // One burst at a time: a big heap goes off as a string of them.
                    if self.nitre < self.grid.tick {
                        self.nitre = self.grid.tick + 9;
                        self.each_in(x as f32, y as f32, 9.0, |w, x, y, _| {
                            if w.grid.mat(x, y) == NITRE {
                                w.grid.set_mat(x, y, FIRE);
                            }
                        });
                        self.explode(x as f32, y as f32, 17.0);
                    }
                }
                Event::Corrode(s, x, y) => {
                    self.break_at(x, y, 3, 0.0, 0.0);
                    if let Some(b) = &mut self.bodies[s as usize] {
                        b.cool = b.cool.max(15);
                    }
                }
            }
        }
    }

    fn burn_bodies(&mut self) {
        for s in 0..self.bodies.len() {
            if self.bodies[s].as_ref().is_none_or(|b| b.embers == 0) || !(self.grid.tick + s as u32).is_multiple_of(6) {
                continue;
            }
            let mut b = self.bodies[s].take().unwrap();
            let doused = b.support > 0.2 && {
                let f = b.feelers[(self.grid.rand() as usize) % b.feelers.len()];
                let (x, y) = b.pose.out(f.x, f.y);
                self.grid.mat(x as i32, y as i32) == WATER
            };
            // A brazier's coals last until it breaks.
            let keeps = b.prop == Some(Prop::Brazier);
            b.embers = 0;
            for i in 0..b.cells.len() {
                if (b.cells[i] >> 8) as Mat != EMBER {
                    continue;
                }
                let r = self.grid.rand();
                if doused || (!keeps && (r >> 4).is_multiple_of(45)) {
                    b.set(i, 0);
                    b.dirty = true;
                    b.cool = b.cool.max(18);
                    continue;
                }
                b.embers += 1;
                let (x, y) = (i as i32 % b.w, i as i32 / b.w);
                let (dx, dy) = [(0, -1), (1, 0), (-1, 0), (0, 1)][(r & 3) as usize];
                if b.solid(x + dx, y + dy) {
                    let j = ((y + dy) * b.w + x + dx) as usize;
                    if info((b.cells[j] >> 8) as Mat).burn > 0 && (r >> 10) & 3 == 0 {
                        b.set(j, cell(EMBER, (r >> 14) as u8 & 15));
                    }
                } else if (r >> 10) & 3 == 0 {
                    let (wx, wy) = b.pose.out((x + dx) as f32 + 0.5 - b.cx, (y + dy) as f32 + 0.5 - b.cy);
                    if self.grid.mat(wx as i32, wy as i32) == EMPTY {
                        self.grid.set_mat(wx as i32, wy as i32, FIRE);
                    }
                }
                b.set(i, cell(EMBER, (r >> 18) as u8 & 15));
            }
            self.bodies[s] = Some(b);
        }
    }

    // ------------------------------------------------------ frost and lightning

    /// Freezes what is within `r` of a point: water to ice, lava to rock.
    /// Returns how many cells it changed.
    pub fn freeze(&mut self, x: f32, y: f32, r: f32) -> u32 {
        let mut n = 0;
        self.each_in(x, y, r, |w, x, y, _| {
            let to = match w.grid.mat(x, y) {
                WATER | BLOOD => ICE,
                LAVA => OBSIDIAN,
                EMBER => ASH,
                FIRE => EMPTY,
                STEAM => SNOW,
                _ => return,
            };
            w.grid.set_mat(x, y, to);
            n += 1;
            // A sheet that touches no wall floats off as a floe.
            if (x + y * 7) % 13 == 0 {
                w.loose.push_back((x, y));
            }
        });
        self.frost_limbs(x, y, r);
        n
    }

    /// Whether a cell is ice, loose or part of a body.
    pub fn is_ice(&self, x: i32, y: i32) -> bool {
        match self.grid.mat(x, y) {
            ICE | DECK_ICE => true,
            BODY => self.grid.body(x, y).and_then(|s| self.bodies[s as usize].as_ref()).is_some_and(|b| b.pixel_at(x, y).is_some_and(|i| (b.cells[i] >> 8) as Mat == ICE)),
            _ => false,
        }
    }

    /// The liquid and metal that a shock at a point runs through.
    pub fn conduct(&mut self, x: f32, y: f32) -> Pool {
        let all = self.grid.conduct(x as i32, y as i32, 5000);
        let (metal, cells) = all.into_iter().partition(|&(x, y)| is_metal(self.grid.mat(x, y)));
        Pool { cells, metal }
    }

    /// Whether an actor stands on metal that carries a shock.
    pub(crate) fn on_metal(&self, a: &crate::actor::Actor) -> bool {
        let (x, y) = a.cell();
        (x..x + a.w).any(|x| is_metal(self.grid.mat(x, y + a.h)))
    }

    /// Like `conduct`, and lights the pool up for a moment.
    pub fn electrify(&mut self, x: f32, y: f32) -> Pool {
        let pool = self.conduct(x, y);
        for all in [&pool.cells, &pool.metal] {
            let n = if all.is_empty() { 0 } else { (4 + all.len() / 60).min(30) };
            for _ in 0..n {
                let (x, y) = all[self.grid.rand() as usize % all.len()];
                let t = 6 + (self.grid.rand() % 14) as u8;
                self.live.push((x, y, t));
            }
            self.live.truncate(120);
        }
        pool
    }

    // ------------------------------------------------------------- particles

    pub fn throw(&mut self, x: i32, y: i32, c: u16, vx: f32, vy: f32) {
        if self.parts.len() < MAX_PARTS {
            self.parts.push(Part { x: x as f32 + 0.5, y: y as f32 + 0.5, vx, vy, c, life: 300 });
        } else {
            self.settle(x, y, c);
        }
    }

    /// Throws `n` cells of a material out of a point.
    pub fn spray(&mut self, x: f32, y: f32, m: Mat, n: u32, speed: f32) {
        for _ in 0..n {
            let r = self.grid.rand();
            let (a, k) = ((r & 1023) as f32 * std::f32::consts::TAU / 1024.0, 0.3 + (r >> 10 & 255) as f32 / 365.0);
            self.throw(x as i32, y as i32, cell(m, (r >> 18) as u8 & 15), a.cos() * speed * k, a.sin() * speed * k - speed * 0.4);
        }
    }

    /// Leaves a loose cell in the grid, if there is room for it: what comes down
    /// in one of the fallen, on top of them.
    fn settle(&mut self, x: i32, mut y: i32, c: u16) {
        let k = info((c >> 8) as Mat).kind;
        for _ in 0..16 {
            if !self.limb_at(x, y) {
                break;
            }
            y -= 1;
        }
        if matches!(k, Kind::Powder | Kind::Liquid | Kind::Gas) && matches!(self.grid.kind(x, y), Kind::Empty | Kind::Gas) {
            self.grid.set(x, y, c);
        }
    }

    /// Whether something on its way out of a fallen body is still inside it.
    fn leaves(&self, x: f32, y: f32, nx: f32, ny: f32) -> bool {
        let limb = |x: f32, y: f32| self.limb_at(x.floor() as i32, y.floor() as i32);
        limb(nx, ny) && limb(x, y)
    }

    fn limb_at(&self, x: i32, y: i32) -> bool {
        self.grid.body(x, y).is_some_and(|s| self.grid.limp[s as usize])
    }

    fn fly(&mut self) {
        let mut i = 0;
        while i < self.parts.len() {
            let mut p = self.parts[i];
            p.vy += GRAVITY * 0.8 * DT;
            p.life -= 1;
            let (dx, dy) = (p.vx * DT, p.vy * DT);
            let steps = dx.abs().max(dy.abs()).ceil().clamp(1.0, 12.0);
            let mut done = p.life == 0;
            for _ in 0..steps as i32 {
                let (nx, ny) = (p.x + dx / steps, p.y + dy / steps);
                if !matches!(self.grid.kind(nx.floor() as i32, ny.floor() as i32), Kind::Empty | Kind::Gas) && !self.leaves(p.x, p.y, nx, ny) {
                    done = true;
                    break;
                }
                (p.x, p.y) = (nx, ny);
            }
            if done {
                self.settle(p.x.floor() as i32, p.y.floor() as i32, p.c);
                self.parts.swap_remove(i);
            } else {
                self.parts[i] = p;
                i += 1;
            }
        }
    }

    // ------------------------------------------------------------------ tick

    pub fn step(&mut self) {
        self.events();
        self.burn_bodies();
        self.mend();
        self.detach();
        self.terrain();
        self.buoyancy();
        for b in self.bodies.iter_mut().flatten() {
            b.before = self.phys.bodies[b.rb].linvel();
        }
        self.phys.step();
        self.mind_chains();
        self.mind_dolls();
        self.impacts();
        for s in 0..self.bodies.len() {
            let Some(b) = &self.bodies[s] else { continue };
            let p = Place::of(&self.phys.bodies[b.rb]);
            if !b.far && !self.grid.inside(p.x as i32, p.y as i32) {
                // Fell out of the window: wait there for it to come along.
                self.unstamp(s);
                self.pin_far();
                continue;
            }
            let d = (p.x - b.pose.x).abs().max((p.y - b.pose.y).abs()).max((p.sin - b.pose.sin).abs() * 12.0);
            if d > 0.25 {
                self.restamp(s);
            }
        }
        self.grid.step();
        self.grid.grow();
        self.live.retain_mut(|l| {
            l.2 -= 1;
            l.2 > 0
        });
        self.fly();
        for (x, y, r) in std::mem::take(&mut self.booms) {
            self.boom(x, y, r);
        }
    }

    /// Bodies that hit something hard enough break where they hit it.
    fn impacts(&mut self) {
        for s in 0..self.bodies.len() {
            let Some(b) = &mut self.bodies[s] else { continue };
            let rb = &self.phys.bodies[b.rb];
            if rb.is_sleeping() || b.cool > 0 {
                continue;
            }
            let (v0, v1) = (b.before, rb.linvel());
            let jolt = (v1 - v0 - self.phys.gravity * DT * b.pull()).length();
            let drums = jolt > BURST && b.cells.iter().any(|&c| (c >> 8) as Mat == PILLAR);
            if jolt < 110.0 && !drums {
                continue;
            }
            b.cool = 10;
            if b.limb != Limb::No {
                self.jolted(s, jolt);
                continue;
            }
            let speed = v0.length().max(1.0);
            let p = Place::of(rb);
            let (rx, ry) = b.reach(&p);
            // The side that was leading.
            let (hx, hy) = (p.x + v0.x / speed * rx * 0.8, p.y + v0.y / speed * ry * 0.8);
            self.fx.push(Fx::Thud(hx, hy, jolt));
            let hard = b.cells.iter().find(|c| is_solid(**c)).map_or(3, |&c| info((c >> 8) as Mat).hard);
            let limit = 120.0 + 75.0 * hard as f32;
            self.shed(s);
            let Some(b) = &mut self.bodies[s] else { continue };
            if b.prop == Some(Prop::Keg) && jolt > 300.0 {
                b.dirty = true;
                b.cool = 0;
            } else if drums {
                b.cool = 1;
                for (x, y) in self.stumps(s) {
                    self.shatter(x, y - 7.0, 10.0, hard, 0.0, -20.0);
                }
            } else if jolt > limit {
                b.cool = 1;
                self.shatter(hx, hy, (5.0 + (jolt - limit) * 0.05).min(16.0), hard, v1.x * 0.5, v1.y * 0.5);
            }
        }
    }

    /// Where the pillars in a body stand on something. Their drums lie loose on
    /// each other, and burst there when weight comes down on them.
    fn stumps(&self, slot: usize) -> Vec<(f32, f32)> {
        let Some(b) = &self.bodies[slot] else { return Vec::new() };
        // From, to and how far down.
        let mut v: Vec<(i32, i32, i32)> = Vec::new();
        for &(x, y) in &b.stamped {
            let drum = b.pixel_at(x, y).is_some_and(|i| (b.cells[i] >> 8) as Mat == PILLAR);
            let under = |d: i32| matches!(self.grid.kind(x, y + d), Kind::Solid | Kind::Powder | Kind::Body);
            if !drum || self.grid.body(x, y + 1) == Some(slot as u8) || !(1..4).any(under) {
                continue;
            }
            if let Some(f) = v.iter_mut().find(|f| x > f.1 - 12 && x < f.0 + 12) {
                *f = (f.0.min(x), f.1.max(x), f.2.max(y));
            } else if v.len() < 4 {
                v.push((x, x, y));
            }
        }
        v.iter().map(|f| ((f.0 + f.1) as f32 / 2.0, f.2 as f32)).collect()
    }

    pub fn stats(&self) -> (usize, usize) {
        let live = self.bodies.iter().flatten();
        (live.clone().count(), live.filter(|b| !self.phys.bodies[b.rb].is_sleeping()).count())
    }

    /// The colliders of a body, for the tests.
    pub fn collider_of(&self, slot: usize) -> Option<&Collider> {
        self.bodies[slot].as_ref().map(|b| &self.phys.colliders[b.collider])
    }
}

impl Place {
    /// `self`, which is where the body really is; the stamp's place is only
    /// used if physics lost it.
    fn or(self, stamp: Place) -> Place {
        if self.x.is_finite() && self.y.is_finite() { self } else { stamp }
    }
}

/// A stand-in for a player.
/// How a body is to people: whether it is something to stand on but not to run
/// into, as boards and thin pieces are, and whether it is too small for either.
fn manner(b: &Body) -> (bool, bool) {
    if !matches!(b.prop, None | Some(Prop::Plank)) {
        return (false, false);
    }
    let (mut n, mut wood, mut soft) = (0, 0, 0);
    let (mut xx, mut yy, mut xy) = (0.0, 0.0, 0.0);
    for (i, &c) in b.cells.iter().enumerate().filter(|(_, c)| is_solid(**c)) {
        let m = (c >> 8) as Mat;
        n += 1;
        wood += is_wooden(m) as i32;
        soft += matches!(m, FLESH | SLIME) as i32;
        let (x, y) = ((i as i32 % b.w) as f32 + 0.5 - b.cx, (i as i32 / b.w) as f32 + 0.5 - b.cy);
        (xx, yy, xy) = (xx + x * x, yy + y * y, xy + x * y);
    }
    if n <= SLIGHT || soft * 2 > n && n <= MORSEL {
        return (false, true);
    }
    // As thick as a bar that is as hard to turn about its length.
    let (half, off) = ((xx + yy) / 2.0, ((xx - yy) / 2.0).hypot(xy));
    let thick = (12.0 * (half - off).max(0.0) / n as f32 + 1.0).sqrt();
    (wood * 2 > n || thick <= THIN, false)
}

fn new_pawn(phys: &mut PhysicsWorld) -> RigidBodyHandle {
    let pawn = phys.insert_body(RigidBodyBuilder::kinematic_position_based());
    phys.insert_collider(ColliderBuilder::capsule_y(2.0, 2.5).friction(0.0).collision_groups(groups(PAWN, BODIES)), Some(pawn));
    pawn
}

/// Where a window of `n` cells should start, along one axis, to surround `v`,
/// given where it does now.
pub(crate) fn corner(v: f32, at: i32, n: i32) -> i32 {
    // A little slack, so pacing over a border doesn't reload it.
    let c = v as i32 - n / 2;
    if (c - at).abs() > CHUNK / 2 + 8 { (c + CHUNK / 2).div_euclid(CHUNK) * CHUNK } else { at }
}

pub(crate) fn pose(p: &Place) -> Pose {
    Pose::from_parts(Vector::new(p.x, p.y), Rotation::from_cos_sin_unchecked(p.cos, p.sin))
}

/// Centre of mass of a picture, in its own pixels.
pub(crate) fn center(pic: &[u16], w: i32) -> (f32, f32) {
    let (mut m, mut x, mut y) = (0.0, 0.0, 0.0);
    for (i, &c) in pic.iter().enumerate().filter(|(_, c)| **c != 0) {
        let d = info((c >> 8) as Mat).density;
        m += d;
        x += d * (i as i32 % w) as f32;
        y += d * (i as i32 / w) as f32;
    }
    if m == 0.0 { (0.0, 0.0) } else { (x / m + 0.5, y / m + 0.5) }
}

fn boxes_shape(boxes: &[(i32, i32, i32, i32)], cx: f32, cy: f32) -> Option<SharedShape> {
    let part = |&(x, y, w, h): &(i32, i32, i32, i32)| {
        let (hw, hh) = (w as f32 / 2.0, h as f32 / 2.0);
        (Pose::translation(x as f32 + hw - cx, y as f32 + hh - cy), SharedShape::cuboid(hw, hh))
    };
    (!boxes.is_empty()).then(|| SharedShape::compound(boxes.iter().map(part).collect()))
}

/// Whether a body's cell is there to be run into. Leaves, and vines that
/// hang from a branch, are only seen.
fn is_dense(c: u16) -> bool {
    let m = (c >> 8) as Mat;
    m != EMPTY && m != VINE && !is_flimsy(m)
}

/// The collision shape of a picture: its convex hull if it nearly fills it
/// (cheaper, and it rolls), otherwise rectangles that cover it exactly.
fn outline(cells: &[u16], w: i32, h: i32, cx: f32, cy: f32) -> Option<SharedShape> {
    let mut rows = vec![0u128; h as usize];
    let mut n = 0;
    for (i, _) in cells.iter().enumerate().filter(|(_, c)| is_dense(**c)) {
        rows[i / w as usize] |= 1 << (i % w as usize);
        n += 1;
    }
    let mut pts = Vec::with_capacity(rows.len() * 4);
    for (y, r) in rows.iter().enumerate().filter(|(_, r)| **r != 0) {
        let (a, b) = (r.trailing_zeros() as f32, 128.0 - r.leading_zeros() as f32);
        for (x, y) in [(a, y), (b, y), (a, y + 1), (b, y + 1)] {
            pts.push(Vector::new(x - cx, y as f32 - cy));
        }
    }
    let hull = hull(&mut pts);
    let area = (0..hull.len()).map(|i| hull[i].perp_dot(hull[(i + 1) % hull.len()])).sum::<f32>().abs() / 2.0;
    if n as f32 > area * 0.84 {
        if let Some(s) = SharedShape::convex_hull(&hull) {
            return Some(s);
        }
    }
    boxes_shape(&rectangles(&mut rows), cx, cy)
}

/// Convex hull by monotone chain, without points on its edges.
fn hull(pts: &mut Vec<Vector>) -> Vec<Vector> {
    pts.sort_unstable_by(|a, b| a.x.total_cmp(&b.x).then(a.y.total_cmp(&b.y)));
    pts.dedup();
    let mut out: Vec<Vector> = Vec::new();
    for pass in 0..2 {
        let base = out.len();
        for i in 0..pts.len() {
            let p = if pass == 0 { pts[i] } else { pts[pts.len() - 1 - i] };
            while out.len() >= base + 2 && (out[out.len() - 1] - out[out.len() - 2]).perp_dot(p - out[out.len() - 1]) <= 0.01 {
                out.pop();
            }
            out.push(p);
        }
        out.pop();
    }
    out
}

/// Twelve points around a body, just outside it.
fn feelers(b: &Body) -> Vec<Vector> {
    let far = b.w.max(b.h) as f32;
    (0..12)
        .filter_map(|i| {
            let (s, c) = (i as f32 * std::f32::consts::TAU / 12.0).sin_cos();
            let mut d = far;
            while d > 0.0 {
                if b.solid((b.cx + c * d).floor() as i32, (b.cy + s * d).floor() as i32) {
                    return Some(Vector::new(c * (d + 1.5), s * (d + 1.5)));
                }
                d -= 1.0;
            }
            None
        })
        .collect()
}
