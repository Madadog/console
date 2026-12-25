//! What is kept between sessions, as bytes: the best of all runs, and the run
//! under way as it was not long ago. What became of the world is written in
//! `keep.rs`.

use crate::atlas::*;
use crate::gen::*;
use crate::keep::*;
use crate::relics::RELICS;
use crate::sim::*;
use crate::squeeze::*;
use crate::world::World;

/// The furthest anyone got.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Best {
    pub depth: u32,
    pub gold: u32,
    pub wins: u32,
}

/// A run, wherever it had got to.
#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub class: Class,
    pub seed: u32,
    /// The middle of the player, and the part of the world that is in.
    pub at: (f32, f32),
    pub tract: Tract,
    pub deepest: i32,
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
    /// The rest of the world: see `keep.rs`.
    pub(crate) world: Vec<Piece>,
}

/// How long a file may be.
pub const ROOM: usize = 64 * 1024;
/// The kinds of pieces that aren't about the world: the end, and the player.
const END: u8 = 0;
const ME: u8 = 200;

/// The file's tag, and the older one that only had the best in it.
const TAG: &[u8; 4] = b"RBL2";
const OLD: &[u8; 4] = b"RBL1";
/// Goes up when things move in the lists that runs refer to: a run from
/// before that can't be read.
const RUN: u32 = 2;

impl Best {
    /// Counts in what a finished run got to.
    pub fn count(&mut self, run: &Run) {
        self.depth = self.depth.max(run.deepest as u32);
        self.gold = self.gold.max(run.p.gold);
        self.wins += (run.state == State::Won) as u32;
    }
}

pub(crate) struct Out(pub Vec<u8>);

impl Out {
    pub(crate) fn n(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    pub(crate) fn short(&mut self, v: usize) {
        self.0.extend((v.min(0xFFFF) as u16).to_le_bytes());
    }
    pub(crate) fn tract(&mut self, t: Tract) {
        self.0.push(t.land as u8);
        self.short(t.depth as usize);
    }
    pub(crate) fn bits(&mut self, v: &[bool]) {
        self.short(v.len());
        self.0.extend(v.chunks(8).map(|c| c.iter().enumerate().fold(0, |b, (i, on)| b | (*on as u8) << i)));
    }
    /// Where something is in the list of its kind.
    pub(crate) fn at<T: PartialEq>(&mut self, all: &[T], x: &T) {
        self.0.push(all.iter().position(|y| y == x).unwrap_or(255) as u8);
    }
    fn list<T: PartialEq>(&mut self, all: &[T], v: &[T]) {
        self.0.push(v.len().min(255) as u8);
        for x in v.iter().take(255) {
            self.at(all, x);
        }
    }
}

pub(crate) struct In<'a>(pub &'a [u8]);

impl<'a> In<'a> {
    pub(crate) fn take(&mut self, n: usize) -> Option<&'a [u8]> {
        let (b, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(b)
    }
    pub(crate) fn short(&mut self) -> Option<u16> {
        self.take(2).map(|b| u16::from_le_bytes([b[0], b[1]]))
    }
    pub(crate) fn tract(&mut self) -> Option<Tract> {
        let (land, depth) = (self.byte()? as i32, self.short()? as i32);
        Tract::new(land, depth).filter(|t| t.depth < 1000)
    }
    pub(crate) fn bits(&mut self) -> Option<Vec<bool>> {
        let n = self.short()? as usize;
        let b = self.take(n.div_ceil(8))?;
        Some((0..n).map(|i| b[i / 8] >> (i % 8) & 1 != 0).collect())
    }
    pub(crate) fn byte(&mut self) -> Option<u8> {
        let (&b, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(b)
    }
    pub(crate) fn n(&mut self) -> Option<u32> {
        let (b, rest) = self.0.split_first_chunk::<4>()?;
        self.0 = rest;
        Some(u32::from_le_bytes(*b))
    }
    pub(crate) fn f(&mut self) -> Option<f32> {
        self.n().map(f32::from_bits).filter(|v| v.is_finite())
    }
    pub(crate) fn at<T: Copy>(&mut self, all: &[T]) -> Option<T> {
        all.get(self.byte()? as usize).copied()
    }
    fn list<T: Copy>(&mut self, all: &[T]) -> Option<Vec<T>> {
        (0..self.byte()?).map(|_| self.at(all)).collect()
    }
}

impl Kept {
    /// Notes a run. `World::jot` has to be done with the world by then.
    pub fn of(run: &Run) -> Kept {
        let p = &run.p;
        Kept {
            class: p.class,
            seed: run.seed,
            at: run.p.a.mid(),
            tract: run.tract(),
            deepest: run.deepest,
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
            world: run.write_world(),
        }
    }

    /// The part of the world it is in, to be made bit by bit.
    pub fn place(&self) -> Works {
        Floor::of(self.seed, self.tract)
    }

    /// The world as it was left.
    pub fn world(&self, floor: Floor) -> World {
        World::recall(floor, read_world(&self.world, self.seed))
    }

    /// Goes on from here.
    pub fn resume(&self, mut world: World) -> Run {
        let (charts, town) = (std::mem::take(&mut world.past.charts), world.past.town.take());
        let mut run = Run::bare(world, self.class);
        (run.charts, run.deepest, run.town) = (charts, self.deepest, town.unwrap_or_default());
        run.arrive_at((self.at.0, self.at.1 + 7.0), self.at);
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
    let mut p = Packer::new(best, run);
    while p.go_on(usize::MAX) {}
    p.finish()
}

/// Packs a run a little at a time, since that is slow.
pub struct Packer {
    head: Vec<u8>,
    run: Option<(Squeeze, std::collections::VecDeque<Piece>)>,
}

impl Packer {
    pub fn new(best: &Best, run: Option<&Kept>) -> Packer {
        let mut head = Out(TAG.to_vec());
        for v in [best.depth, best.gold, best.wins] {
            head.n(v);
        }
        let run = run.map(|k| (Squeeze::new(), std::iter::once((ME, write_me(k))).chain(k.world.iter().cloned()).collect()));
        Packer { head: head.0, run }
    }

    /// Packs about so many bytes more. `false` once there are none, or no more
    /// would fit.
    pub fn go_on(&mut self, bytes: usize) -> bool {
        let Some((s, left)) = &mut self.run else { return false };
        let mut n = 0;
        while n < bytes {
            let Some((kind, b)) = left.pop_front() else { return false };
            // A piece may come out a little longer than it went in.
            if b.len() > 0xFFFF || self.head.len() + 8 + s.len() + b.len() + b.len() / 16 + 32 > ROOM {
                left.clear();
                return false;
            }
            let len = (b.len() as u16).to_le_bytes();
            s.put(&[kind, len[0], len[1]]);
            s.put(&b);
            n += b.len();
        }
        true
    }

    pub fn finish(self) -> Vec<u8> {
        let mut o = Out(self.head);
        if let Some((mut s, _)) = self.run {
            s.put(&[END, 0, 0]);
            let b = s.finish();
            o.n(RUN);
            // A file that was cut short or bent is no use.
            o.n(seal(&b));
            o.0.extend(b);
        }
        o.0
    }
}

/// The player, and where they are.
fn write_me(k: &Kept) -> Vec<u8> {
    let mut o = Out(Vec::new());
    o.at(&CLASSES, &k.class);
    o.tract(k.tract);
    o.at(&ELEMENTS, &k.element);
    for v in [k.at.0.to_bits(), k.at.1.to_bits(), k.seed, k.deepest as u32, k.level as u32, k.rng, k.kills, k.ticks, k.hp.to_bits(), k.max_hp.to_bits(), k.gold, k.xp, k.picks as u32, k.curses as u32] {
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

/// A number that changes with any of the bytes.
fn seal(b: &[u8]) -> u32 {
    b.iter().fold(0x811C_9DC5, |h, c| (h ^ *c as u32).wrapping_mul(0x0100_0193))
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
    if i.n()? != RUN || i.n()? != seal(i.0) {
        return None;
    }
    let mut s = Swell::new(i.0);
    let mut pieces = Vec::new();
    while !s.is_empty() || pieces.is_empty() {
        s.piece();
        let (kind, len) = (s.byte(), u16::from_le_bytes([s.byte(), s.byte()]));
        if kind == END {
            break;
        }
        s.piece();
        pieces.push((kind, (0..len).map(|_| s.byte()).collect::<Vec<u8>>()));
    }
    let me = pieces.iter().position(|p| p.0 == ME)?;
    let me = pieces.remove(me).1;
    let i = &mut In(&me);
    let k = Kept {
        class: i.at(&CLASSES)?,
        tract: i.tract()?,
        element: i.at(&ELEMENTS)?,
        at: (i.f()?, i.f()?),
        seed: i.n()?,
        deepest: i.n()? as i32,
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
        world: pieces,
    };
    // An xorshift never leaves zero, and the player has to be where they say.
    let there = Tract::at(k.at.0 as i32, k.at.1 as i32) == Some(k.tract);
    (k.hp > 0.0 && k.rng != 0 && k.deepest >= 0 && k.level > 0 && there).then_some(k)
}
