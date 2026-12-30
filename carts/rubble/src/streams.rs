//! The world beyond the loaded window. The player is in one part of it; those
//! around that are made in the background, a room at a time, so that nobody
//! has to wait on the way from one to the next.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::world::*;

/// How far around the window everything has to be ready: what hangs on chains
/// is looked at from this far.
const MARGIN: i32 = 3 * CHUNK;

/// Rooms to settle in one tick at most when the window waits for them. More of
/// them could take longer than a frame has.
const AT_ONCE: usize = 4;
/// How far the window's middle may be from what is looked at, while it waits:
/// what is on the screen still has to be in it.
const SLACK: (f32, f32) = (56.0, 120.0);

/// The parts of the world around a place, and the one it is in.
fn near(x: i32, y: i32) -> impl Iterator<Item = Tract> {
    let at = Tract::at(x, y.max(0));
    (0..9).filter_map(move |k| at?.beside(k % 3 - 1, k / 3 - 1))
}

impl World {
    /// The part that a place is in, if it is ready.
    pub fn floor_at(&self, x: i32, y: i32) -> Option<&Floor> {
        self.floors().find(|f| f.holds(x, y))
    }

    /// Everything that is ready, the part the player is in first.
    pub fn floors(&self) -> impl Iterator<Item = &Floor> {
        std::iter::once(&self.floor).chain(&self.around)
    }

    pub(crate) fn has(&self, t: Tract) -> bool {
        self.floors().any(|f| f.lay.tract == t)
    }

    /// Puts the loose things of the part the player is in where they belong,
    /// the first time.
    pub(crate) fn hand_out(&mut self) {
        let tract = self.floor.lay.tract;
        if !self.known.insert(tract) {
            return;
        }
        // Those that were there before may have been moved, or be no more.
        let past = self.past.notes.get_mut(&tract).and_then(|n| n.things.take());
        let (props, chains) = past.unwrap_or_default();
        let gone = |there: &[bool], n: usize| there.get(n) == Some(&false);
        let (mut np, mut nc) = (0, 0);
        for (i, room) in self.floor.rooms.iter().enumerate() {
            for (k, t) in room.things.iter().enumerate() {
                let at = (t.1 as f32, t.2 as f32);
                if matches!(t.0, Thing::Chain(..) | Thing::Tether(..) | Thing::Bridge(_)) {
                    if !gone(&chains, nc) {
                        self.unhung.push((t.0, t.1, t.2, Origin { tract, n: nc, at }));
                    }
                    nc += 1;
                }
                if let Thing::Prop(p) | Thing::Upended(p) = t.0 {
                    if !gone(&props, np) {
                        let (pw, ph, cells) = prop_cells(p, (i * 31 + k) as u32);
                        let aloft = matches!(t.0, Thing::Upended(_));
                        let place = if aloft { World::upended(at.0, at.1, pw, ph, &cells) } else { Place::at(at.0, at.1 - ph as f32 / 2.0) };
                        let origin = Some(Origin { tract, n: np, at: (place.x, place.y) });
                        self.dormant.push(Dormant { place, w: pw, h: ph, cells, prop: Some(p), reach: pw.max(ph), plank: false, aloft, origin });
                    }
                    np += 1;
                }
            }
        }
    }

    /// Adds a part that is done to those around.
    fn take_in(&mut self, mut f: Floor) {
        f.sealed &= !self.opened.contains(&f.lay.tract);
        std::mem::swap(&mut self.floor, &mut f);
        self.hand_out();
        std::mem::swap(&mut self.floor, &mut f);
        self.around.push(f);
    }

    /// Sees to it that a part is ready, however long it takes.
    fn need(&mut self, t: Tract) {
        if self.has(t) {
            return;
        }
        let works = self.works.take_if(|w| w.tract() == t).unwrap_or_else(|| Floor::of(self.seed, t));
        let f = works.finish();
        self.laid += f.rooms.len();
        self.take_in(f);
    }

    /// The parts that a window with this corner is close to.
    fn touching(&self, nx: i32, ny: i32) -> Vec<Tract> {
        if self.floor.lay.lone {
            return Vec::new();
        }
        let n = self.grid.n;
        near(nx + n / 2, ny + n / 2).filter(|t| t.off(nx, ny, nx + n, ny + n) <= MARGIN).collect()
    }

    /// Before the window moves there: everything around it is made, if it
    /// wasn't.
    pub(crate) fn ready_around(&mut self, nx: i32, ny: i32) {
        for t in self.touching(nx, ny) {
            self.need(t);
        }
    }

    /// Whether the window can move to surround a place. If it can't yet, this
    /// gets on with what is missing, and `late` says whether that can wait.
    pub(crate) fn ready_for(&mut self, x: f32, y: f32) -> bool {
        let (nx, ny) = self.corner_for(x, y);
        self.late = false;
        if (nx, ny) == (self.grid.x0, self.grid.y0) {
            return true;
        }
        let missing = |w: &World| w.touching(nx, ny).into_iter().filter(|t| !w.has(*t)).collect::<Vec<_>>();
        for _ in 0..AT_ONCE {
            let Some(t) = self.first_of(&missing(self), nx, ny) else { break };
            self.further(t);
        }
        let ready = missing(self).is_empty();
        let half = self.grid.n as f32 / 2.0;
        let off = (x - self.grid.x0 as f32 - half, y - self.grid.y0 as f32 - half);
        self.late = !ready && (off.0.abs() > SLACK.0 || off.1.abs() > SLACK.1);
        ready
    }

    /// Gets a place ready bit by bit: what is around it, then the picture of
    /// it. `true` once the window can go there without a hitch.
    pub fn prepare(&mut self, x: f32, y: f32) -> bool {
        let n = self.grid.n;
        let (nx, ny) = (corner(x, 0, n), corner(y, 0, n));
        if let Some(t) = self.touching(nx, ny).into_iter().find(|t| !self.has(*t)) {
            self.further(t);
            return false;
        }
        let mut left = 4;
        let slots = self.grid.slots();
        for i in 0..slots * slots {
            let at = (nx / CHUNK + i % slots, ny / CHUNK + i / slots);
            if self.is_held(at) || self.peeked.get_mut().iter().any(|p| p.0 == at) {
                continue;
            }
            if left == 0 {
                return false;
            }
            left -= 1;
            let cells = Box::new(self.fetch(at.0, at.1));
            self.peeked.get_mut().push((at, cells));
        }
        true
    }

    /// Which of these to go on with, for a window with this corner: the one that
    /// was begun, or else the closest.
    fn first_of(&self, missing: &[Tract], nx: i32, ny: i32) -> Option<Tract> {
        let begun = self.works.as_ref().map(|w| w.tract()).filter(|t| missing.contains(t));
        let n = self.grid.n;
        begun.or_else(|| missing.iter().copied().min_by_key(|t| t.off(nx, ny, nx + n, ny + n)))
    }

    /// Goes on with a part: one more room, or whatever comes first.
    fn further(&mut self, t: Tract) {
        self.laid += 1;
        match &mut self.works {
            Some(w) if w.tract() == t => {
                if !w.go_on() {
                    let f = self.works.take().unwrap().finish();
                    self.take_in(f);
                }
            }
            _ => self.works = Some(Floor::of(self.seed, t)),
        }
    }

    /// Goes on with whatever is closest and not ready, and forgets what is far
    /// away: it can be made again.
    pub fn tend(&mut self) {
        if self.floor.lay.lone {
            return;
        }
        let (x0, y0) = (self.grid.x0, self.grid.y0);
        let n = self.grid.n;
        let off = |t: &Tract| t.off(x0, y0, x0 + n, y0 + n);
        let (x, y) = (self.eye.0 as i32, self.eye.1 as i32);
        let missing: Vec<Tract> = near(x, y).filter(|t| !self.has(*t)).collect();
        if let Some(t) = self.first_of(&missing, x0, y0) {
            self.further(t);
            if off(&t) < MARGIN + 2 * CHUNK {
                self.further(t);
            }
        } else if let Some(t) = Tract::at(x, y.max(0)).and_then(|t| t.beside(0, 2)).filter(|t| !self.has(*t)) {
            // One may well fall straight through the next one.
            self.further(t);
        }
        self.jot_stale();
        let here = self.floor.lay.tract;
        let far = |f: &Floor| {
            let t = f.lay.tract;
            (t.land - here.land).abs() > 1 || !(-1..=2).contains(&(t.depth - here.depth))
        };
        // Not before it is known what became of it.
        let left = |w: &World, f: &Floor| far(f) && off(&f.lay.tract) > 2 * MARGIN && !w.scars.stale.iter().any(|c| f.holds(c.0 * CHUNK, c.1 * CHUNK));
        if let Some(i) = self.around.iter().position(|f| left(self, f)) {
            let things = self.things(&self.around[i]);
            let f = self.around.swap_remove(i);
            self.left.insert(f.lay.tract, things);
        }
    }

    /// Makes the part that a place is in the current one. Returns whether it
    /// wasn't.
    pub fn cross(&mut self, x: i32, y: i32) -> bool {
        if self.floor.holds(x, y) {
            return false;
        }
        let Some(i) = self.around.iter().position(|f| f.holds(x, y)) else { return false };
        std::mem::swap(&mut self.floor, &mut self.around[i]);
        self.phys.gravity.y = GRAVITY * self.floor.gravity();
        true
    }

    /// Opens the way down out of a part, for good.
    pub(crate) fn unseal(&mut self, t: Tract) {
        self.opened.insert(t);
        for f in std::iter::once(&mut self.floor).chain(&mut self.around).filter(|f| f.lay.tract == t) {
            f.sealed = false;
        }
        self.clear_seals();
    }

    /// Takes away what is left of open seals, where they are loaded: the
    /// chunk may have been kept from before.
    pub(crate) fn clear_seals(&mut self) {
        for k in 0..=self.around.len() {
            let f = if k == 0 { &self.floor } else { &self.around[k - 1] };
            if f.sealed || f.boss().is_none() {
                continue;
            }
            let (x, y, w, h) = f.seal();
            for (x, y) in (0..w * h).map(|i| (x + i % w, y + i / w)) {
                if self.grid.mat(x, y) == BEDROCK && self.grid.inside(x, y) {
                    self.grid.set(x, y, 0);
                    if (x + y) % 5 == 0 {
                        self.throw(x, y, cell(GRAVEL, 8), 0.0, -60.0);
                    }
                }
            }
        }
    }
}
