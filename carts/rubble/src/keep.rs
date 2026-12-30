//! The world as it was left, as bytes. It can be made afresh from the seed, so
//! only what is different is written: how chunks were scarred, who is still
//! about and what is left lying. It comes as pieces, those that matter most
//! first, since a file has little room: where there is too much, the parts
//! furthest from the player are left out, and so heal.

use crate::atlas::*;
use crate::cells::*;
use crate::chains::End;
use crate::gen::*;
use crate::props::prop_cells;
use crate::ragdoll::Limb;
use crate::save::{In, Out};
use crate::sim::*;
use crate::town::Town;
use crate::world::*;
use std::collections::{BTreeMap, BTreeSet};
use std::f32::consts::TAU;

type Chunk = (i32, i32);

/// Something about the world: what kind of thing, and its bytes.
pub(crate) type Piece = (u8, Vec<u8>);
const CHART: u8 = 1;
const NOTE: u8 = 2;
const STRAY: u8 = 3;
const SCAR: u8 = 4;
const TOWN: u8 = 5;

/// Loose things are put back this many steps to a cell.
const FINE: f32 = 16.0;

/// Stands for a cell that is as it was made.
const SAME: u8 = 255;

/// How chunks differ from the way they were made.
#[derive(Clone, Default)]
pub(crate) struct Scars {
    pub of: BTreeMap<Chunk, Vec<u8>>,
    /// Chunks that were unloaded and not looked at since.
    pub stale: BTreeSet<Chunk>,
    /// How far a look at everything that is loaded has got.
    at: i32,
}

impl Scars {
    /// Puts them on a chunk that was just made.
    pub(crate) fn mark(&self, at: Chunk, cells: &mut [Mat]) {
        let Some(runs) = self.of.get(&at) else { return };
        let mut i = 0;
        for run in runs.chunks_exact(2) {
            let end = (i + run[1] as usize).min(cells.len());
            if run[0] != SAME {
                // Whatever the file says, a body's cells are not its to give.
                let m = if (run[0] as usize) < INFO.len() && run[0] != BODY { run[0] } else { EMPTY };
                cells[i..end].fill(m);
            }
            i = end;
        }
    }
}

/// The changes from one picture to another: a cell and how many of it, over and
/// over, with `SAME` where there are none.
fn differ(made: &[Mat], now: impl Iterator<Item = Mat>) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for (&was, m) in made.iter().zip(now) {
        // What will be gone in a moment is.
        let m = if matches!(m, BODY | FIRE | SMOKE | STEAM) && was != m { EMPTY } else { m };
        let c = if m == was { SAME } else { m };
        match out.len() {
            n if n > 0 && out[n - 2] == c && out[n - 1] < 255 => out[n - 1] += 1,
            _ => out.extend([c, 1]),
        }
    }
    while out.len() > 1 && out[out.len() - 2] == SAME {
        out.truncate(out.len() - 2);
    }
    out
}

/// What is known of a part of the world that nobody has been near since the run
/// was taken up again. Its loose things are wanted before its people are.
#[derive(Clone, Default)]
pub(crate) struct Note {
    /// Which props and which chains are where they were put.
    pub things: Option<(Vec<bool>, Vec<bool>)>,
    folk: Option<Vec<u8>>,
}

/// Everything a file says of the world. Some of it waits until the part it is
/// about is ready.
#[derive(Clone, Default)]
pub struct Past {
    pub(crate) notes: BTreeMap<Tract, Note>,
    opened: BTreeSet<Tract>,
    bodies: Vec<Dormant>,
    scars: BTreeMap<Chunk, Vec<u8>>,
    pub(crate) charts: BTreeMap<Tract, Chart>,
    pub(crate) town: Option<Town>,
}

impl World {
    /// Goes on looking for scars, one chunk at a time: first where nobody is,
    /// then in all that is loaded. `true` once that is done, and all is known.
    pub fn jot(&mut self) -> bool {
        if self.jot_stale() {
            return false;
        }
        let slots = self.grid.slots();
        while self.scars.at < slots * slots {
            let i = self.scars.at;
            self.scars.at += 1;
            let at = (self.grid.x0 / CHUNK + i % slots, self.grid.y0 / CHUNK + i / slots);
            if self.is_held(at) && self.grid.is_touched(at.0, at.1) {
                self.scar(at);
                return false;
            }
        }
        self.scars.at = 0;
        true
    }

    /// Looks at one chunk that was unloaded, if there is one.
    pub(crate) fn jot_stale(&mut self) -> bool {
        let Some(at) = self.scars.stale.pop_first() else { return false };
        self.scar(at);
        true
    }

    fn scar(&mut self, at: Chunk) {
        let (x0, y0) = (at.0 * CHUNK, at.1 * CHUNK);
        let Some(f) = self.floor_at(x0, y0) else { return };
        let made = f.paint(at.0, at.1);
        let runs = if self.is_held(at) {
            differ(&made, (0..CHUNK * CHUNK).map(|i| self.grid.lasting(x0 + i % CHUNK, y0 + i / CHUNK)))
        } else if let Some(rle) = self.saved.get(&at) {
            differ(&made, rle.chunks_exact(2).flat_map(|r| std::iter::repeat_n(r[1], r[0] as usize)))
        } else {
            return;
        };
        if runs.is_empty() {
            self.scars.of.remove(&at);
        } else {
            self.scars.of.insert(at, runs);
        }
    }

    /// Whether a chain that was put up is all there, and which bodies it has.
    fn whole(&self, h: &Hung) -> Option<Vec<usize>> {
        let c = self.chains.iter().find(|c| c.id == h.id && c.links.len() == h.links)?;
        let mut slots: Vec<usize> = c.links.iter().filter_map(|l| l.slot).map(|s| s as usize).collect();
        match (c.bottom, h.what.0) {
            (End::Body(s, ..), _) => slots.push(s as usize),
            (End::Free, Thing::Chain(_, load)) if load != Load::Bare => return None,
            (End::Free, Thing::Tether(..)) => return None,
            _ => {}
        }
        Some(slots)
    }

    /// Which loose things of a part of the world are still where they were put.
    pub(crate) fn things(&self, f: &Floor) -> (Vec<bool>, Vec<bool>) {
        let t = f.lay.tract;
        let all = f.rooms.iter().flat_map(|r| &r.things);
        let mut props = vec![false; all.clone().filter(|t| matches!(t.0, Thing::Prop(_) | Thing::Upended(_))).count()];
        let mut chains = vec![false; all.filter(|t| matches!(t.0, Thing::Chain(..) | Thing::Tether(..) | Thing::Bridge(_))).count()];
        let asleep = self.dormant.iter().filter_map(|d| at_home(d.origin, &d.place));
        let awake = self.bodies.iter().flatten().filter_map(|b| at_home(b.origin, &b.pose));
        for o in asleep.chain(awake).filter(|o| o.tract == t) {
            if let Some(p) = props.get_mut(o.n) {
                *p = true;
            }
        }
        let hung = self.hung.iter().filter(|h| self.whole(h).is_some()).map(|h| h.from);
        for o in self.unhung.iter().map(|u| u.3).chain(hung).filter(|o| o.tract == t) {
            if let Some(c) = chains.get_mut(o.n) {
                *c = true;
            }
        }
        (props, chains)
    }

    /// Everything loose that was moved, broken off or torn down, and the part of
    /// the world it is in.
    fn strays(&self) -> Vec<(Tract, Vec<u8>)> {
        let kept: BTreeSet<usize> = self.hung.iter().filter_map(|h| self.whole(h)).flatten().collect();
        let asleep = self.dormant.iter().map(|d| (d.origin, d.place, d.prop, (d.plank, d.aloft), d.w, d.h, &d.cells));
        // The fallen don't outlast a session: they only hang together as dolls.
        let awake = self.bodies.iter().enumerate().filter(|(s, b)| !kept.contains(s) && b.as_ref().is_some_and(|b| b.limb == Limb::No));
        let awake = awake.filter_map(|(_, b)| b.as_ref()).map(|b| (b.origin, b.pose, b.prop, (b.plank, b.aloft), b.w, b.h, &b.cells));
        let mut out = Vec::new();
        for (origin, p, prop, (plank, aloft), w, h, cells) in asleep.chain(awake) {
            let Some(t) = Tract::at(p.x as i32, p.y as i32).filter(|_| at_home(origin, &p).is_none() && w < 255 && h < 255) else { continue };
            let mut o = Out(Vec::new());
            let (x0, y0, ..) = t.bounds();
            o.tract(t);
            o.short(((p.x - x0 as f32) * FINE) as usize);
            o.short(((p.y - y0 as f32) * FINE) as usize);
            o.short((p.sin.atan2(p.cos).rem_euclid(TAU) / TAU * 65535.0) as usize);
            o.0.push(plank as u8 | (aloft as u8) << 1);
            match prop {
                Some(p) => o.at(&PROPS, &p),
                None => {
                    o.0.extend([SAME, w as u8, h as u8]);
                    let mut runs: Vec<u8> = Vec::new();
                    for c in cells {
                        let m = (c >> 8) as Mat;
                        match runs.len() {
                            n if n > 0 && runs[n - 2] == m && runs[n - 1] < 255 => runs[n - 1] += 1,
                            _ => runs.extend([m, 1]),
                        }
                    }
                    o.short(runs.len());
                    o.0.extend(runs);
                }
            }
            out.push((t, o.0));
        }
        out
    }

    /// The world that this floor is a part of, as it was left.
    pub(crate) fn recall(floor: Floor, mut past: Past) -> World {
        let mut w = World::bare(floor);
        w.floor.sealed &= !past.opened.contains(&w.floor.lay.tract);
        w.opened.append(&mut past.opened);
        w.scars.of.append(&mut past.scars);
        w.dormant.append(&mut past.bodies);
        w.past = past;
        w.hand_out();
        w
    }
}

/// A thing that is whole, and where it was put.
fn at_home(o: Option<Origin>, p: &Place) -> Option<Origin> {
    o.filter(|o| (p.x - o.at.0).abs() < 3.0 && (p.y - o.at.1).abs() < 3.0 && p.cos.abs() > 0.97)
}

// ----------------------------------------------------------------- the people

fn put_card(o: &mut Out, c: &Card) {
    match c {
        Card::Boon(b) => (o.0.push(1), o.at(&BOONS, b)).1,
        Card::Mod(m) => (o.0.push(2), o.at(&MODS, m)).1,
        Card::Tool(t) => (o.0.push(3), o.at(&TOOLS, t)).1,
        Card::Relic(r) => (o.0.push(4), o.at(&RELICS, r)).1,
        Card::Draught => o.0.push(5),
        // These two are only ever offered on the spot.
        Card::Out | Card::Deeper => o.0.push(0),
    }
}

fn get_card(i: &mut In) -> Option<Option<Card>> {
    Some(Some(match i.byte()? {
        1 => Card::Boon(i.at(&BOONS)?),
        2 => Card::Mod(i.at(&MODS)?),
        3 => Card::Tool(i.at(&TOOLS)?),
        4 => Card::Relic(i.at(&RELICS)?),
        5 => Card::Draught,
        _ => return Some(None),
    }))
}

fn put_price(o: &mut Out, p: &Price) {
    let (what, n) = match *p {
        Price::Free => (0, 0),
        Price::Gold(n) => (1, n),
        Price::Blood(n) => (2, n as u32),
        Price::Vigor(n) => (3, n as u32),
        Price::Curse => (4, 0),
    };
    o.0.push(what);
    o.short(n as usize);
}

fn get_price(i: &mut In) -> Option<Price> {
    let (what, n) = (i.byte()?, i.short()? as u32);
    Some(match what {
        0 => Price::Free,
        1 => Price::Gold(n),
        2 => Price::Blood(n as i32),
        3 => Price::Vigor(n as i32),
        _ => Price::Curse,
    })
}

fn put_loot(o: &mut Out, l: &Loot) {
    match l {
        Loot::Potion => o.0.extend([0, 0]),
        Loot::Tool(t) => (o.0.push(1), o.at(&TOOLS, t)).1,
        Loot::Mod(m) => (o.0.push(2), o.at(&MODS, m)).1,
        Loot::Morsel => o.0.push(3),
        // Laid out again for whoever is after it: see `town.rs`.
        Loot::Keepsake => {}
    }
}

fn get_loot(i: &mut In) -> Option<Loot> {
    Some(match i.byte()? {
        1 => Loot::Tool(i.at(&TOOLS)?),
        2 => Loot::Mod(i.at(&MODS)?),
        3 => Loot::Morsel,
        _ => (i.byte()?, Loot::Potion).1,
    })
}

/// What a file says of a part of the world, in the order it is written in.
struct Folk {
    keeper: bool,
    machines: Vec<(bool, i32)>,
    sites: Vec<(bool, Option<Pick>)>,
    loot: Vec<(Loot, Actor)>,
    mobs: Vec<Mob>,
}

impl Folk {
    fn read(i: &mut In, t: Tract) -> Option<Folk> {
        let (x0, y0, _, _) = t.bounds();
        let place = |i: &mut In| Some(((x0 + i.short()? as i32) as f32, (y0 + i.short()? as i32) as f32));
        let keeper = i.byte()? != 0;
        let machines = (0..i.byte()?).map(|_| Some((i.byte()? != 0, i.short()? as i32))).collect::<Option<_>>()?;
        let mut sites = Vec::new();
        for k in 0..i.byte()? {
            let what = i.byte()?;
            let mut pick = Pick { why: Why::Site(k as usize), cards: [None; 3], prices: [Price::Free; 3] };
            if what & 2 != 0 {
                for n in 0..3 {
                    (pick.cards[n], pick.prices[n]) = (get_card(i)?, get_price(i)?);
                }
            }
            sites.push((what & 1 != 0, Some(pick).filter(|p| what & 2 != 0 && p.cards.iter().any(|c| c.is_some()))));
        }
        let mut loot = Vec::new();
        for _ in 0..i.byte()? {
            let l = get_loot(i)?;
            let (x, y) = place(i)?;
            loot.push((l, Actor::new(x, y, if l == Loot::Potion { 6 } else { 8 }, 8)));
        }
        let mut mobs = Vec::new();
        for _ in 0..i.short()? {
            let (kind, flags) = (i.at(&FOES)?, i.byte()?);
            let elite = if flags & 1 != 0 { Some(i.at(&ELITES)?) } else { None };
            let (size, at) = (i.byte()? as f32 / 16.0, place(i)?);
            let max_hp = i.short()? as f32;
            let hp = if flags & 4 != 0 { i.short()? as f32 } else { max_hp };
            let mut m = Mob::again(kind, elite, flags & 8 != 0, size.clamp(0.5, 3.0), at, (hp.max(1.0), max_hp.max(1.0)));
            if flags & 2 != 0 {
                m.act = Act::Hide;
            }
            mobs.push(m);
        }
        Some(Folk { keeper, machines, sites, loot, mobs })
    }
}

impl Run {
    /// Whether now is a good time to write everything down: what a fight with a
    /// keeper or a trial is up to is not kept.
    pub fn at_peace(&self) -> bool {
        self.state == State::Play && self.p.hp > 0.0 && self.trial.is_none() && !self.world.floor.lay.lone && !self.mobs.iter().any(|m| m.kind.is_boss() && m.awake)
    }

    /// Everyone and everything in a part of the world, as bytes.
    fn folk(&self, t: Tract) -> Option<Vec<u8>> {
        let (x0, y0, w, h) = t.bounds();
        let within = |x: f32, y: f32| x >= x0 as f32 && y >= y0 as f32 && x < (x0 + w) as f32 && y < (y0 + h) as f32;
        let none = Nook::default();
        // Those about are all in one heap; the others are sorted already.
        let live = self.live.contains(&t);
        let n = if live { &none } else { self.away.get(&t)? };
        let feet = |a: &Actor| (a.mid().0, a.y + a.h as f32);
        let mine = |a: &Actor| live && within(feet(a).0, feet(a).1 - 2.0);
        let mut o = Out(Vec::new());
        let place = |o: &mut Out, (x, y): (f32, f32)| {
            o.short((x - x0 as f32).max(0.0) as usize);
            o.short((y - y0 as f32).max(0.0) as usize);
        };
        let keeper = t.keeper(self.world.seed);
        o.0.push(self.mobs.iter().chain(&n.mobs).any(|m| m.kind.is_boss() && Some(m.kind) == keeper) as u8);
        let machines: Vec<_> = self.machines.iter().filter(|m| live && within(m.x as f32, m.y as f32 - 1.0)).chain(&n.machines).collect();
        o.0.push(machines.len() as u8);
        for m in machines {
            let (built, out) = m.wear();
            o.0.push(built as u8);
            o.short(out.max(0) as usize);
        }
        let sites: Vec<_> = self.sites.iter().filter(|s| live && within(s.x as f32, s.y as f32 - 1.0)).chain(&n.sites).collect();
        o.0.push(sites.len() as u8);
        for s in sites {
            o.0.push(s.used as u8 | (s.offer.is_some() as u8) << 1);
            for k in 0..if s.offer.is_some() { 3 } else { 0 } {
                let p = s.offer.unwrap();
                match &p.cards[k] {
                    Some(c) => put_card(&mut o, c),
                    None => o.0.push(0),
                }
                put_price(&mut o, &p.prices[k]);
            }
        }
        let loot: Vec<_> = self.loot.iter().filter(|l| mine(&l.1)).chain(&n.loot).filter(|l| l.0 != Loot::Keepsake).take(255).collect();
        o.0.push(loot.len() as u8);
        for (l, a) in loot {
            put_loot(&mut o, l);
            place(&mut o, feet(a));
        }
        let mobs: Vec<_> = self.mobs.iter().filter(|m| mine(&m.a)).chain(&n.mobs).filter(|m| !m.kind.is_boss() && !m.thrall && m.hp > 0.0).collect();
        o.short(mobs.len());
        for m in mobs {
            o.at(&FOES, &m.kind);
            o.0.push(m.elite.is_some() as u8 | ((m.act == Act::Hide) as u8) << 1 | ((m.hp < m.max_hp) as u8) << 2 | (m.great as u8) << 3);
            if let Some(e) = &m.elite {
                o.at(&ELITES, e);
            }
            o.0.push((m.size * 16.0) as u8);
            place(&mut o, feet(&m.a));
            o.short(m.max_hp.ceil() as usize);
            if m.hp < m.max_hp {
                o.short(m.hp.ceil() as usize);
            }
        }
        Some(o.0)
    }

    /// Whoever was in a part of the world when it was written down, given who
    /// was there to begin with.
    pub(crate) fn remember(&mut self, t: Tract, stock: Nook) -> Nook {
        let bytes = self.world.past.notes.get_mut(&t).and_then(|n| n.folk.take());
        self.world.past.notes.remove(&t);
        let Some(f) = bytes.and_then(|b| Folk::read(&mut In(&b), t)) else { return stock };
        let mut n = Nook { mobs: f.mobs, loot: f.loot, ..stock };
        // A keeper starts over.
        n.mobs.extend(stock.mobs.into_iter().filter(|m| f.keeper && m.kind.is_boss()));
        for (m, w) in n.machines.iter_mut().zip(f.machines) {
            m.worn(w);
        }
        for (s, (used, offer)) in n.sites.iter_mut().zip(f.sites) {
            (s.used, s.offer) = (used, offer);
        }
        n
    }

    /// All there is to know of the world, the most important first.
    pub(crate) fn write_world(&self) -> Vec<Piece> {
        let me = self.p.a.mid();
        let (px, py) = (me.0 as i32, me.1 as i32);
        // The map comes before all else, for the waystones on it.
        let mut out: Vec<Piece> = self.charts.iter().map(|(t, c)| (CHART, write_chart(t, c, self.world.opened.contains(t)))).collect();
        out.push((TOWN, self.town.pack()));
        let all: BTreeSet<Tract> = self.world.known.iter().chain(self.world.past.notes.keys()).copied().collect();
        let mut near: Vec<Tract> = all.into_iter().collect();
        near.sort_by_key(|t| t.off(px, py, px, py));
        let mut strays = self.world.strays();
        let off = |c: &Chunk| (c.0 * CHUNK + CHUNK / 2 - px).abs().max((c.1 * CHUNK + CHUNK / 2 - py).abs());
        let mut scars: Vec<_> = self.world.scars.of.iter().map(|(c, runs)| (Tract::at(c.0 * CHUNK, c.1 * CHUNK), off(c), c, runs)).collect();
        scars.sort_by_key(|s| s.1);
        for t in near {
            let Some(note) = self.write_note(t) else { continue };
            out.push((NOTE, note));
            out.extend(strays.extract_if(.., |s| s.0 == t).map(|s| (STRAY, s.1)));
            for (_, _, c, runs) in scars.iter().filter(|s| s.0 == Some(t)) {
                let mut o = Out(Vec::with_capacity(runs.len() + 4));
                o.short(c.0 as usize);
                o.short(c.1 as usize);
                o.0.extend(*runs);
                out.push((SCAR, o.0));
            }
        }
        out
    }

    /// What takes how much room, in words.
    #[cfg(test)]
    pub(crate) fn weigh(&self) -> String {
        let all = self.write_world();
        let of = |k: u8| all.iter().filter(|p| p.0 == k).fold((0, 0), |(n, b), p| (n + 1, b + p.1.len()));
        format!("charts {:?} notes {:?} strays {:?} scars {:?}", of(CHART), of(NOTE), of(STRAY), of(SCAR))
    }

    fn write_note(&self, t: Tract) -> Option<Vec<u8>> {
        let past = self.world.past.notes.get(&t);
        let things = match past.and_then(|n| n.things.clone()) {
            Some(things) => things,
            // Parts too far off to be ready have left what they had behind.
            None => self.world.floors().find(|f| f.lay.tract == t).map(|f| self.world.things(f)).or_else(|| self.world.left.get(&t).cloned())?,
        };
        let folk = past.and_then(|n| n.folk.clone()).or_else(|| self.folk(t));
        let mut o = Out(Vec::new());
        o.tract(t);
        o.bits(&things.0);
        o.bits(&things.1);
        o.0.push(folk.is_some() as u8);
        o.0.extend(folk.unwrap_or_default());
        Some(o.0)
    }
}

fn write_chart(t: &Tract, c: &Chart, opened: bool) -> Vec<u8> {
    let mut o = Out(Vec::new());
    let (x0, y0, _, _) = t.bounds();
    o.tract(*t);
    o.0.push(c.lit as u8 | (c.open as u8) << 1 | (opened as u8) << 2 | (c.drunk as u8) << 3);
    o.short((c.stone.0 - x0).max(0) as usize);
    o.short((c.stone.1 - y0).max(0) as usize);
    o.bits(&c.plots.iter().map(|p| p.seen).collect::<Vec<_>>());
    for p in c.plots.iter().filter(|p| p.seen) {
        o.at(&SPOTS, &p.spot);
        o.0.push(p.doors & 15 | (p.open & 15) << 4);
        match &p.mark {
            Some(k) => o.at(&SITES, k),
            None => o.0.push(SAME),
        }
    }
    o.0
}

fn read_chart(i: &mut In, seed: u32) -> Option<(Tract, Chart, bool)> {
    let t = i.tract()?;
    let (x0, y0, _, _) = t.bounds();
    let flags = i.byte()?;
    let stone = (x0 + i.short()? as i32, y0 + i.short()? as i32);
    let seen = i.bits()?;
    if seen.len() != (WIDE * rows(t.depth)) as usize {
        return None;
    }
    let mut plots = vec![Plot::default(); seen.len()];
    for (p, _) in plots.iter_mut().zip(&seen).filter(|(_, s)| **s) {
        let (spot, doors, mark) = (i.at(&SPOTS)?, i.byte()?, i.byte()?);
        *p = Plot { spot, doors: doors & 15, open: doors >> 4, seen: true, mark: SITES.get(mark as usize).copied() };
    }
    Some((t, Chart { route: t.route(seed), plots, lit: flags & 1 != 0, stone, open: flags & 2 != 0, drunk: flags & 8 != 0 }, flags & 4 != 0))
}

fn read_stray(i: &mut In) -> Option<Dormant> {
    let (x0, y0, ..) = i.tract()?.bounds();
    let (x, y) = (x0 as f32 + i.short()? as f32 / FINE, y0 as f32 + i.short()? as f32 / FINE);
    let (sin, cos) = (i.short()? as f32 / 65535.0 * TAU).sin_cos();
    let place = Place { x, y, cos, sin };
    let kind = i.byte()?;
    let (plank, aloft) = (kind & 1 != 0, kind & 2 != 0);
    let what = i.byte()?;
    let (prop, w, h, cells) = if what == SAME {
        let (w, h) = (i.byte()? as i32, i.byte()? as i32);
        let mut cells = Vec::with_capacity((w * h) as usize);
        for _ in 0..i.short()? / 2 {
            let (m, n) = (i.byte()?, i.byte()?);
            for _ in 0..n {
                let k = cells.len() as i32;
                let solid = (m as usize) < INFO.len() && m != EMPTY && m != BODY;
                cells.push(if solid { cell(m, shade(m, k % w.max(1), k / w.max(1))) } else { 0 });
            }
        }
        if cells.len() as i32 != w * h || cells.iter().all(|c| *c == 0) {
            return None;
        }
        (None, w, h, cells)
    } else {
        let p = *PROPS.get(what as usize)?;
        let (w, h, cells) = prop_cells(p, 0);
        (Some(p), w, h, cells)
    };
    Some(Dormant { place, w, h, cells, prop, reach: w.max(h), plank, aloft, origin: None })
}

/// Reads as much as makes sense.
pub(crate) fn read_world(pieces: &[Piece], seed: u32) -> Past {
    let mut p = Past::default();
    for (kind, bytes) in pieces {
        let _ = read_piece(&mut p, *kind, &mut In(bytes), seed);
    }
    p
}

fn read_piece(p: &mut Past, kind: u8, i: &mut In, seed: u32) -> Option<()> {
    match kind {
        CHART => {
            let (t, c, opened) = read_chart(i, seed)?;
            if opened {
                p.opened.insert(t);
            }
            p.charts.insert(t, c);
        }
        NOTE => {
            let t = i.tract()?;
            let things = (i.bits()?, i.bits()?);
            let folk = (i.byte()? != 0).then(|| i.0.to_vec());
            p.notes.insert(t, Note { things: Some(things), folk });
        }
        TOWN => p.town = Town::unpack(i.0),
        STRAY => p.bodies.push(read_stray(i)?),
        SCAR => drop(p.scars.insert((i.short()? as i32, i.short()? as i32), i.0.to_vec())),
        _ => {}
    }
    Some(())
}
