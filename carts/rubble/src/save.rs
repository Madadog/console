//! What is kept between sessions, as bytes: the best of all runs, and the run
//! under way as it was on arriving at its floor.

use crate::atlas::*;
use crate::gen::*;
use crate::world::World;
use crate::relics::RELICS;
use crate::sim::*;

/// The furthest anyone got.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Best {
    pub depth: u32,
    pub gold: u32,
    pub wins: u32,
}

/// A run, on the first step of a floor. The floor itself follows from the seed.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub class: Class,
    pub seed: u32,
    /// The part of the world it is in.
    pub tract: Tract,
    pub depth: i32,
    pub route: Route,
    pub level: i32,
    rng: u32,
    kills: u32,
    ticks: u32,
    hp: f32,
    max_hp: f32,
    gold: u32,
    xp: u32,
    picks: i32,
    curses: i32,
    element: Element,
    boons: Vec<Boon>,
    mods: Vec<Mod>,
    relics: Vec<Relic>,
    tools: Vec<(Tool, i32)>,
}

/// The file's tag, and the older one that only had the best in it.
const TAG: &[u8; 4] = b"RBL2";
const OLD: &[u8; 4] = b"RBL1";
/// Goes up when things move in the lists that runs refer to: a run from
/// before that can't be read.
const RUN: u32 = 1;

impl Best {
    /// Counts in what a finished run got to.
    pub fn count(&mut self, run: &Run) {
        self.depth = self.depth.max(run.depth as u32);
        self.gold = self.gold.max(run.p.gold);
        self.wins += (run.state == State::Won) as u32;
    }
}

struct Out(Vec<u8>);

impl Out {
    fn n(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    /// Where something is in the list of its kind.
    fn at<T: PartialEq>(&mut self, all: &[T], x: &T) {
        self.0.push(all.iter().position(|y| y == x).unwrap_or(255) as u8);
    }
    fn list<T: PartialEq>(&mut self, all: &[T], v: &[T]) {
        self.0.push(v.len().min(255) as u8);
        for x in v.iter().take(255) {
            self.at(all, x);
        }
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (&b, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(b)
    }
    fn n(&mut self) -> Option<u32> {
        let (b, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*b))
    }
    fn f(&mut self) -> Option<f32> {
        self.n().map(f32::from_bits).filter(|v| v.is_finite())
    }
    fn at<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        all.get(self.byte()? as usize).copied()
    }
    fn list<T: Copy>(&mut self, all: &[T]) -> Option<Vec<T>> {
        (0..self.byte()?).map(|_| self.at(all)).collect()
    }
}

impl Kept {
    /// Notes a run that has just arrived somewhere.
    pub fn of(run: &Run) -> Kept {
        let p = &run.p;
        Kept {
            class: p.class,
            seed: run.seed,
            tract: run.tract(),
            depth: run.depth,
            route: run.route,
            level: p.level,
            rng: run.rng.0,
            kills: run.kills,
            ticks: run.ticks,
            hp: p.hp,
            max_hp: p.max_hp,
            gold: p.gold,
            xp: p.xp,
            picks: p.picks,
            curses: p.curses,
            element: p.element,
            boons: p.boons.clone(),
            mods: p.mods.clone(),
            relics: p.relics.clone(),
            tools: p.tools.clone(),
        }
    }

    /// The part of the world it is in, to be made bit by bit.
    pub fn place(&self) -> Works {
        Floor::of(self.seed, Tract::START)
    }

    /// The world as it was left.
    pub fn world(&self, floor: Floor) -> World {
        World::new(floor)
    }

    /// Where the player is.
    pub fn at(&self) -> (f32, f32) {
        (0.0, 0.0)
    }

    /// Goes on from here.
    pub fn resume(&self, world: World) -> Run {
        let mut run = Run::start(world, self.class);
        (run.rng, run.kills, run.ticks) = (Rng(self.rng), self.kills, self.ticks);
        let p = &mut run.p;
        (p.hp, p.max_hp, p.gold) = (self.hp, self.max_hp, self.gold);
        (p.level, p.xp, p.picks, p.curses, p.element) = (self.level, self.xp, self.picks, self.curses, self.element);
        (p.boons, p.mods, p.relics, p.tools) = (self.boons.clone(), self.mods.clone(), self.relics.clone(), self.tools.clone());
        run
    }
}

/// Everything as bytes.
pub fn pack(best: &Best, run: Option<&Kept>) -> Vec<u8> {
    let mut o = Out(TAG.to_vec());
    for v in [best.depth, best.gold, best.wins] {
        o.n(v);
    }
    let Some(k) = run else { return o.0 };
    o.n(RUN);
    o.at(&CLASSES, &k.class);
    o.at(&BIOMES, &k.route.biome);
    o.at(&TWISTS, &k.route.twist);
    o.at(&ELEMENTS, &k.element);
    for v in [k.seed, k.depth as u32, k.level as u32, k.rng, k.kills, k.ticks, k.hp.to_bits(), k.max_hp.to_bits(), k.gold, k.xp, k.picks as u32, k.curses as u32] {
        o.n(v);
    }
    o.list(&BOONS, &k.boons);
    o.list(&MODS, &k.mods);
    o.list(&RELICS, &k.relics);
    o.0.push(k.tools.len() as u8);
    for (t, n) in &k.tools {
        o.at(&TOOLS, t);
        o.n(*n as u32);
    }
    o.0
}

/// And back. What can't be read is left out.
pub fn unpack(b: &[u8]) -> (Best, Option<Kept>) {
    if b.len() < 16 || (&b[..4] != TAG && &b[..4] != OLD) {
        return (Best::default(), None);
    }
    let mut i = In(&b[4..]);
    let mut n = || i.n().unwrap_or(0);
    let best = Best { depth: n(), gold: n(), wins: n() };
    let run = if &b[..4] == TAG { read_run(&mut i) } else { None };
    (best, run)
}

fn read_run(i: &mut In) -> Option<Kept> {
    if i.n()? != RUN {
        return None;
    }
    let k = Kept {
        class: i.at(&CLASSES)?,
        route: Route { biome: i.at(&BIOMES)?, twist: i.at(&TWISTS)? },
        element: i.at(&ELEMENTS)?,
        seed: i.n()?,
        tract: Tract::START,
        depth: i.n()? as i32,
        level: i.n()? as i32,
        rng: i.n()?,
        kills: i.n()?,
        ticks: i.n()?,
        hp: i.f()?,
        max_hp: i.f()?,
        gold: i.n()?,
        xp: i.n()?,
        picks: i.n()? as i32,
        curses: i.n()? as i32,
        boons: i.list(&BOONS)?,
        mods: i.list(&MODS)?,
        relics: i.list(&RELICS)?,
        tools: (0..i.byte()?).map(|_| Some((i.at(&TOOLS)?, i.n()? as i32))).collect::<Option<_>>()?,
    };
    // An xorshift never leaves zero, and a floor has to have a number.
    (k.hp > 0.0 && k.rng != 0 && (1..1000).contains(&k.depth) && k.level > 0).then_some(k)
}
