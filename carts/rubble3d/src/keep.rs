//! The place one is in, as it was left, as bytes. It can be made afresh from the
//! seed, so only what is different is written: who is still about and how they
//! fare, what lies about, and how the world was scarred. A file has little room:
//! where there is too much, the scars furthest from the player are left out, and
//! so heal.

use crate::arms::*;
use crate::cells::*;
use crate::foes::{KINDS, *};
use crate::maths::*;
use crate::relics::RELICS;
use crate::run::*;
use crate::squeeze::*;
use crate::stalls::*;
use crate::stuff::*;
use std::collections::BTreeMap;

/// How long the bytes may be. The rest of a file is for the hero.
pub const ROOM: usize = 56 * 1024;
/// Goes up when things move in the lists that the bytes refer to.
const SORT: u8 = 1;
/// Stands for a cell that is as it was made.
const SAME: u8 = 255;
/// Cells of things that are falling just now, at most.
const LOOSE: usize = 60_000;

/// How chunks were before anything happened in them.
#[derive(Default)]
pub struct Scars {
    /// Where in `all` each is, from 1 on.
    of: Vec<u32>,
    all: Vec<Mat>,
    over: bool,
}

/// So many chunks are remembered.
const MOST: usize = 3000;

impl Scars {
    pub fn begin(&mut self) {
        self.of = vec![0; CHUNKS];
        self.all = Vec::new();
        self.over = false;
    }
    pub fn stop(&mut self) {
        *self = Scars::default();
    }
    /// Something is about to change in this chunk.
    #[inline]
    pub fn note(&mut self, mat: &[Mat], k: usize) {
        if self.of.get(k) == Some(&0) {
            self.copy(mat, k);
        }
    }
    /// Whether some of what happened is not remembered.
    pub fn too_many(&self) -> bool {
        self.over || self.of.is_empty()
    }
    /// Puts everything back. The picture is not up to date in these chunks and
    /// those next to them.
    pub fn undo(&mut self, mat: &mut [Mat], mut seen: impl FnMut(usize)) {
        for k in self.all() {
            for (r, was) in rows(k).zip(self.was(k).unwrap().chunks_exact(16)) {
                mat[r].copy_from_slice(was);
            }
            let (x, z, y) = (k % CX, k / CX % CZ, k / (CX * CZ));
            seen(k);
            if x > 0 { seen(k - 1) }
            if x < CX - 1 { seen(k + 1) }
            if z > 0 { seen(k - CX) }
            if z < CZ - 1 { seen(k + CX) }
            if y > 0 { seen(k - CX * CZ) }
            if y < CY - 1 { seen(k + CX * CZ) }
        }
    }
    #[cold]
    fn copy(&mut self, mat: &[Mat], k: usize) {
        if self.all.len() >= MOST * 4096 {
            self.over = true;
            return;
        }
        rows(k).for_each(|r| self.all.extend_from_slice(&mat[r]));
        self.of[k] = (self.all.len() / 4096) as u32;
    }
    fn was(&self, k: usize) -> Option<&[Mat]> {
        let n = *self.of.get(k)? as usize;
        (n > 0).then(|| &self.all[(n - 1) * 4096..n * 4096])
    }
    fn all(&self) -> impl Iterator<Item = usize> + '_ {
        self.of.iter().enumerate().filter(|n| *n.1 > 0).map(|n| n.0)
    }
}

/// The rows of a chunk, 16 cells each, from the bottom up.
fn rows(k: usize) -> impl Iterator<Item = std::ops::Range<usize>> {
    let c = chunk_at(k);
    (0..256).map(move |n| {
        let i = index([c[0], c[1] + n / 16, c[2] + n % 16]);
        i..i + 16
    })
}

/// The changes from one picture to another: a cell and how many of it, over and
/// over, with `SAME` where there are none.
fn differ(was: &[Mat], now: &[Mat]) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    for (&was, &m) in was.iter().zip(now) {
        // What will be gone in a moment is.
        let m = if m != was && is(m, F_GAS) && m != METHANE { AIR } else { m };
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

// ---------------------------------------------------------------- small things

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn b(&mut self, v: u8) {
        self.0.push(v);
    }
    fn h(&mut self, v: u32) {
        self.0.extend((v.min(65535) as u16).to_le_bytes());
    }
    fn n(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn f(&mut self, v: f32) {
        self.n(v.to_bits());
    }
    /// A place in the world, to a hundredth of a cell or so.
    fn p(&mut self, p: V3) {
        for v in p.arr() {
            self.h(((v + 40.0) * 64.0).max(0.0) as u32);
        }
    }
    fn card(&mut self, c: Option<Card>) {
        let (a, b) = match c {
            None => (0, 0),
            Some(Card::Boon(b)) => (1, b as u8),
            Some(Card::Mod(m)) => (2, m as u8),
            Some(Card::Tool(t)) => (3, t as u8),
            Some(Card::Relic(r)) => (4, r as u8),
            Some(Card::Draught) => (5, 0),
        };
        self.b(a);
        self.b(b);
    }
    fn price(&mut self, p: Price) {
        let (a, n) = match p {
            Price::Free => (0, 0),
            Price::Gold(n) => (1, n),
            Price::Blood(n) => (2, n),
            Price::Vigor(n) => (3, n),
            Price::Curse => (4, 0),
        };
        self.b(a);
        self.n(n);
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn take<const N: usize>(&mut self) -> Option<[u8; N]> {
        let (a, b) = self.0.split_first_chunk::<N>()?;
        self.0 = b;
        Some(*a)
    }
    fn b(&mut self) -> Option<u8> {
        self.take::<1>().map(|b| b[0])
    }
    fn h(&mut self) -> Option<u32> {
        self.take().map(|b| u16::from_le_bytes(b) as u32)
    }
    fn n(&mut self) -> Option<u32> {
        self.take().map(u32::from_le_bytes)
    }
    fn f(&mut self) -> Option<f32> {
        self.n().map(f32::from_bits).filter(|v| v.is_finite())
    }
    fn p(&mut self) -> Option<V3> {
        let mut v = || self.h().map(|v| v as f32 / 64.0 - 40.0);
        Some(v3(v()?, v()?, v()?))
    }
    fn card(&mut self) -> Option<Option<Card>> {
        let (a, b) = (self.b()?, self.b()? as usize);
        Some(match a {
            0 => None,
            1 => Some(Card::Boon(*BOONS.get(b)?)),
            2 => Some(Card::Mod(*MODS.get(b)?)),
            3 => Some(Card::Tool(*TOOLS.get(b)?)),
            4 => Some(Card::Relic(*RELICS.get(b)?)),
            5 => Some(Card::Draught),
            _ => return None,
        })
    }
    fn price(&mut self) -> Option<Price> {
        let (a, n) = (self.b()?, self.n()?);
        Some(match a {
            0 => Price::Free,
            1 => Price::Gold(n),
            2 => Price::Blood(n),
            3 => Price::Vigor(n),
            4 => Price::Curse,
            _ => return None,
        })
    }
}

const MODES: [Mode; 5] = [Mode::Walk, Mode::Fly, Mode::Hang, Mode::Drift, Mode::Under];

fn put_foe(o: &mut Out, f: &Foe) {
    o.h(f.id);
    o.b(f.kind as u8);
    o.b(f.awake as u8 | (f.great as u8) << 1 | (f.raised as u8) << 2 | f.elite.map_or(0, |e| e as u8 + 1) << 3);
    o.p(f.a.p);
    o.b(((f.yaw / std::f32::consts::TAU).rem_euclid(1.0) * 255.0) as u8);
    o.f(f.hp);
    o.f(f.most);
    o.p(f.home);
    o.b(MODES.iter().position(|m| *m == f.mode).unwrap_or(0) as u8);
    for v in [f.phase, f.tally, f.load, f.mood, f.burn, f.wait] {
        o.h(v);
    }
}

fn get_foe(i: &mut In, strong: u32) -> Option<Foe> {
    let id = i.h()?;
    let kind = *KINDS.get(i.b()? as usize)?;
    let flags = i.b()?;
    let p = i.p()?;
    let yaw = i.b()? as f32 / 255.0 * std::f32::consts::TAU;
    let mut f = Foe::new(kind, p, yaw, id, strong);
    if flags & 2 != 0 {
        f.grow();
    }
    (f.awake, f.raised) = (flags & 1 != 0, flags & 4 != 0);
    f.elite = match flags >> 3 {
        0 => None,
        n => Some(*ELITES.get(n as usize - 1)?),
    };
    (f.hp, f.most) = (i.f()?, i.f()?);
    f.home = i.p()?;
    f.go_by(*MODES.get(i.b()? as usize)?);
    (f.phase, f.tally, f.load, f.mood, f.burn, f.wait) = (i.h()?, i.h()?, i.h()?, i.h()?, i.h()?, i.h()?);
    (f.hp > 0.0 && f.most > 0.0).then_some(f)
}

/// Whether somebody is still just as they were when the place was made.
fn asleep(r: &Run, f: &Foe) -> bool {
    f.id < r.first_id && !f.awake && f.hp >= f.most && f.burn == 0 && (f.a.p - f.home).len() < 3.0 && !f.kind.wild()
}

// -------------------------------------------------------------------- writing

/// Writes a place down, a bit at a time.
pub struct Packer {
    out: Squeeze,
    /// Chunks to look at, the nearest last.
    todo: Vec<usize>,
    /// What is falling just now, as cells where it is.
    loose: BTreeMap<usize, Vec<(u16, Mat)>>,
    full: bool,
    room: usize,
}

impl Run {
    /// Whether this is a moment that one could come back to.
    pub fn at_peace(&self) -> bool {
        self.phase == Phase::Play && self.trial.is_none() && self.hero.hp > 0.0
    }
}

impl Packer {
    pub fn new(r: &Run) -> Packer {
        Packer::within(r, ROOM)
    }

    /// In so many bytes.
    pub fn within(r: &Run, room: usize) -> Packer {
        let (loose, doubts) = in_the_air(&r.site);
        let mut out = Squeeze::new();
        piece(&mut out, &state(r, &doubts));
        let me = r.me.p;
        let mut todo: Vec<(f32, usize)> = r.site.w.scars.all().chain(loose.keys().copied()).map(|k| ((low(chunk_at(k)) + v3(8.0, 8.0, 8.0) - me).len2(), k)).collect();
        todo.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        todo.dedup_by_key(|t| t.1);
        Packer { out, todo: todo.into_iter().map(|t| t.1).collect(), loose, full: false, room }
    }

    /// Goes on with so many chunks. True once all is written.
    pub fn go_on(&mut self, w: &Cells, n: usize) -> bool {
        for _ in 0..n {
            let Some(k) = self.todo.pop().filter(|_| !self.full) else { return true };
            let mut now: Vec<Mat> = Vec::with_capacity(4096);
            rows(k).for_each(|r| now.extend_from_slice(&w.mat[r]));
            let was = w.scars.was(k).map(|w| w.to_vec()).unwrap_or_else(|| now.clone());
            for &(i, m) in self.loose.get(&k).into_iter().flatten() {
                now[i as usize] = m;
            }
            let d = differ(&was, &now);
            if !d.is_empty() {
                let mut p = (k as u16).to_le_bytes().to_vec();
                p.extend(d);
                piece(&mut self.out, &p);
            }
            // No piece is ever longer than what is spared here.
            self.full = self.out.len() > self.room - 9000;
        }
        self.todo.is_empty() || self.full
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.put(&[0, 0, 0, 0]);
        let mut b = self.out.finish();
        let s = seal(&b);
        b.extend(s.to_le_bytes());
        b
    }
}

fn piece(out: &mut Squeeze, p: &[u8]) {
    out.put(&(p.len() as u32).to_le_bytes());
    out.put(p);
}

fn seal(b: &[u8]) -> u32 {
    b.iter().fold(0x811C_9DC5, |h, &b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// The cells of what is falling or swinging, by chunk, and one of each that has
/// nothing to hold it.
fn in_the_air(s: &crate::site::Site) -> (BTreeMap<usize, Vec<(u16, Mat)>>, Vec<u32>) {
    let mut by: BTreeMap<usize, Vec<(u16, Mat)>> = BTreeMap::new();
    let mut doubts = Vec::new();
    let mut n = 0;
    let mut put = |c: Cell, m: Mat| {
        if !inside(c) || is(s.w.mat[index(c)], F_SOLID) {
            return false;
        }
        let at = ((c[1] & 15) * 256 + (c[2] & 15) * 16 + (c[0] & 15)) as u16;
        by.entry(chunk_of(index(c))).or_default().push((at, m));
        true
    };
    for b in s.bodies.list.iter().filter(|b| b.ink.is_none() && !b.held) {
        n += b.cells.len();
        if n > LOOSE {
            break;
        }
        // A chain hangs again as it did.
        let hangs = b.doll != 0 && s.bodies.linked(b.id).iter().any(|&id| s.bodies.hinges.iter().any(|h| h.b == id && h.a.is_none()));
        if hangs {
            b.cells.iter().for_each(|&(c, m)| {
                put(c.map(|v| v as i32), m);
            });
            continue;
        }
        let r = b.radius.ceil() as i32;
        let mid = cell(b.pos);
        let mut some = None;
        for y in -r..=r {
            for z in -r..=r {
                for x in -r..=r {
                    let c = [mid[0] + x, mid[1] + y, mid[2] + z];
                    let m = b.get(cell(b.inward(middle(c))));
                    if m != AIR && put(c, m) {
                        some = Some(index(c) as u32);
                    }
                }
            }
        }
        doubts.extend(some);
    }
    (by, doubts)
}

/// Everything but the cells.
fn state(r: &Run, doubts: &[u32]) -> Vec<u8> {
    let mut o = Out::default();
    o.b(SORT);
    o.p(r.me.p);
    o.f(r.yaw);
    o.f(r.pitch);
    o.n(r.rng.0 as u32);
    o.n((r.rng.0 >> 32) as u32);
    o.n(r.next_id);
    o.b(r.hero.winded as u8 | (r.sealed as u8) << 1);
    let t = r.tide.unwrap_or([-1; 3]);
    t.iter().for_each(|&v| o.n(v as u32));
    // The boons that are owed, once looked at, and what is on offer.
    o.b(r.owed.is_some() as u8);
    if let Some(c) = r.owed {
        c.iter().for_each(|&c| o.card(c));
    }
    o.b(r.stalls.len() as u8);
    for s in &r.stalls {
        o.b(s.used as u8 | (s.offer.is_some() as u8) << 1);
        if let Some(q) = &s.offer {
            q.cards.iter().for_each(|&c| o.card(c));
            q.prices.iter().for_each(|&p| o.price(p));
        }
    }
    o.b(r.machines.len() as u8);
    for m in &r.machines {
        o.b(m.broken as u8);
        o.f(m.out);
    }
    o.h(r.drops.len() as u32);
    for d in r.drops.iter().take(65535) {
        let (a, n) = match d.what {
            Loot::Heart => (0, 0),
            Loot::Morsel => (1, 0),
            Loot::Keepsake => (2, 0),
            Loot::Coins(n) => (3, n),
            Loot::Tool(t) => (4, t as u32),
            Loot::Mod(m) => (5, m as u32),
        };
        o.b(a | (d.lies as u8) << 3);
        o.n(n);
        o.p(d.p);
        o.h(d.nr);
        o.h(d.age);
    }
    let there: Vec<&Foe> = r.foes.iter().chain(&r.fresh).filter(|f| !f.gone && f.hp > 0.0).collect();
    let (still, up): (Vec<&Foe>, Vec<&Foe>) = there.into_iter().partition(|f| asleep(r, f));
    o.h(still.len() as u32);
    still.iter().for_each(|f| o.h(f.id));
    o.h(up.len() as u32);
    up.iter().for_each(|f| put_foe(&mut o, f));
    o.h(doubts.len() as u32);
    doubts.iter().for_each(|&d| o.n(d));
    o.0
}

// -------------------------------------------------------------------- reading

/// What a file says of a place.
pub struct Past {
    state: Vec<u8>,
    scars: Vec<(usize, Vec<u8>)>,
}

impl Past {
    pub fn open(b: &[u8]) -> Option<Past> {
        let (b, s) = b.split_last_chunk::<4>()?;
        if seal(b) != u32::from_le_bytes(*s) {
            return None;
        }
        let mut from = Swell::new(b.to_vec());
        let mut all: Vec<Vec<u8>> = Vec::new();
        loop {
            from.piece();
            let n = u32::from_le_bytes(std::array::from_fn(|_| from.byte())) as usize;
            if n == 0 {
                break;
            }
            if n > 1 << 18 || all.len() > CHUNKS || from.is_empty() && all.is_empty() {
                return None;
            }
            from.piece();
            all.push((0..n).map(|_| from.byte()).collect());
        }
        let mut all = all.into_iter();
        let state = all.next().filter(|s| s[0] == SORT)?;
        let scars = all.filter(|p| p.len() > 2).map(|p| (u16::from_le_bytes([p[0], p[1]]) as usize, p[2..].to_vec())).filter(|p| p.0 < CHUNKS).collect();
        Some(Past { state, scars })
    }

    /// Puts the scars on a world that was just made.
    pub fn mark(&self, w: &mut Cells) {
        for (k, runs) in &self.scars {
            let c = chunk_at(*k);
            let mut i = 0;
            for run in runs.chunks_exact(2) {
                let end = (i + run[1] as i32).min(4096);
                if run[0] != SAME && (run[0] as usize) < KINDS_OF {
                    for n in i..end {
                        let c = [c[0] + n % 16, c[1] + n / 256, c[2] + n / 16 % 16];
                        w.put(index(c), run[0], 60);
                    }
                }
                i = end;
            }
        }
    }

    /// Everybody and everything is where it was left. False if that makes no
    /// sense: then the place is as it was made.
    pub fn recall(&self, r: &mut Run) -> bool {
        self.try_recall(r).is_some()
    }

    fn try_recall(&self, r: &mut Run) -> Option<()> {
        let mut i = In(&self.state);
        i.b()?;
        let (p, yaw, pitch) = (i.p()?, i.f()?, i.f()?);
        let rng = i.n()? as u64 | (i.n()? as u64) << 32;
        let next = i.n()?;
        let flags = i.b()?;
        let tide = [i.n()? as i32, i.n()? as i32, i.n()? as i32];
        let cards = |i: &mut In| Some([i.card()?, i.card()?, i.card()?]);
        let owed = if i.b()? == 1 { Some(cards(&mut i)?) } else { None };
        if i.b()? as usize != r.stalls.len() {
            return None;
        }
        let mut stalls = Vec::new();
        for k in 0..r.stalls.len() {
            let f = i.b()?;
            let offer = if f & 2 != 0 { Some(Pick { why: Why::Stall(k), cards: cards(&mut i)?, prices: [i.price()?, i.price()?, i.price()?] }) } else { None };
            stalls.push((f & 1 != 0, offer));
        }
        if i.b()? as usize != r.machines.len() {
            return None;
        }
        let mut machines = Vec::new();
        for _ in 0..r.machines.len() {
            machines.push((i.b()? != 0, i.f()?));
        }
        let mut drops = Vec::new();
        for _ in 0..i.h()? {
            let a = i.b()?;
            let n = i.n()?;
            let what = match a & 7 {
                0 => Loot::Heart,
                1 => Loot::Morsel,
                2 => Loot::Keepsake,
                3 => Loot::Coins(n),
                4 => Loot::Tool(*TOOLS.get(n as usize)?),
                _ => Loot::Mod(*MODS.get(n as usize)?),
            };
            drops.push(Drop { p: i.p()?, v: V3::ZERO, what, lies: a & 8 != 0, nr: i.h()?, age: i.h()? });
        }
        let still: Vec<u32> = (0..i.h()?).map(|_| i.h()).collect::<Option<_>>()?;
        let up: Vec<Foe> = (0..i.h()?).map(|_| get_foe(&mut i, r.strong)).collect::<Option<_>>()?;
        let doubts: Vec<u32> = (0..i.h()?).map(|_| i.n()).collect::<Option<_>>()?;
        // All of it can be read, so none of it is done by halves.
        r.me.p = p;
        (r.yaw, r.pitch) = (yaw, pitch);
        r.rng = Rng(rng | 1);
        r.next_id = next.max(r.next_id);
        r.hero.winded = flags & 1 != 0;
        if flags & 2 == 0 && r.sealed {
            r.unseal();
        }
        r.tide = (tide[1] >= 0).then_some(tide);
        r.owed = owed;
        for (s, (used, offer)) in r.stalls.iter_mut().zip(stalls) {
            (s.used, s.offer) = (used, offer);
        }
        for (m, (broken, out)) in r.machines.iter_mut().zip(machines) {
            (m.broken, m.out) = (broken, out);
        }
        r.drops = drops;
        r.foes.retain(|f| still.contains(&f.id));
        r.foes.extend(up);
        r.foes.sort_by_key(|f| f.id);
        r.told = true;
        for d in doubts.into_iter().filter(|&d| (d as usize) < CELLS) {
            r.site.w.doubt(d as usize);
        }
        Some(())
    }
}

/// How many stuffs there are.
const KINDS_OF: usize = crate::stuff::KINDS;
