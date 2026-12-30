//! Finding the way on foot: where one can stand around the player, and which
//! way to go from each of those places to reach them.
//!
//! The loaded window is cut into columns 8 cells wide, and each column is a
//! list of `Spot`s: levels with something to stand on and room above it. A
//! search outward from the player then leaves every spot with its next step:
//! walk on, jump, or drop through. All foes share the one search. It is spread
//! over several ticks and done afresh about three times a second, so rubble
//! that moves is noticed soon enough.

use crate::actor::Actor;
use crate::cells::*;
use crate::world::GRAVITY;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// Cells to a column.
pub const COL: i32 = 8;
const COLS: usize = (RING / COL) as usize;
/// Spots to a column, at most: grated shafts have a level every 24 cells.
const DEEP: usize = 28;
const ALL: usize = COLS * DEEP;
/// Ticks from one search to the next.
const PERIOD: u32 = 20;
/// Columns looked over per tick.
const SLICE: usize = 8;
/// How much room tall foes need at the least.
const TALL: i32 = 21;
/// Highest ledge a foe jumps to, and the widest gap, in columns.
pub const LEAP: i32 = 44;
const GAP: i32 = 6;
/// What wading through a column of quicksand costs.
const MIRE: u16 = 40;
/// How fast it goes sideways in the air.
pub const LEAP_SPEED: f32 = 120.0;
/// Fall speed gained per second.
pub const PULL: f32 = GRAVITY * 1.15;

#[derive(Clone, Copy, Default, Debug)]
pub struct Spot {
    /// The row of the footing, and the highest free row above it.
    pub y: i32,
    pub top: i32,
    /// Something one can drop through.
    pub plat: bool,
    /// Under lava or deep acid.
    pub bad: bool,
    /// Under water.
    pub wet: bool,
    /// Under quicksand.
    pub mire: bool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Walk,
    Jump,
    Drop,
}

/// The next step of the way: how, and to where its feet go.
#[derive(Clone, Copy, Debug)]
pub struct Step {
    pub how: How,
    pub x: f32,
    pub y: f32,
    /// How far it still is, roughly in cells.
    pub far: u16,
}

/// The way to the player from everywhere, for foes of one height.
#[derive(Clone)]
struct Field {
    tall: i32,
    far: Box<[u16; ALL]>,
    next: Box<[(u16, How); ALL]>,
}

/// What someone's legs can do.
#[derive(Clone, Copy)]
struct Legs {
    tall: i32,
    /// The highest ledge they get up to, and how fast they are in the air.
    high: i32,
    speed: f32,
    /// The speed of a jump, if it is always the same.
    spring: Option<f32>,
}

/// What a search for a player's way needs to remember.
pub struct Route {
    far: Box<[u16; ALL]>,
    from: Box<[(u16, How); ALL]>,
    heap: BinaryHeap<Reverse<(u16, u16)>>,
}

impl Default for Route {
    fn default() -> Route {
        Route { far: boxed(u16::MAX), from: boxed((0, How::Walk)), heap: BinaryHeap::with_capacity(ALL) }
    }
}

#[derive(Clone)]
pub struct Nav {
    /// Which column of the world each one holds, and its spots, top to bottom.
    at: [i32; COLS],
    count: [u8; COLS],
    spots: Box<[Spot; ALL]>,
    fields: [Field; 2],
    clock: u32,
    corner: (i32, i32, i32),
    /// Columns to the window as it is.
    cols: i32,
    heap: BinaryHeap<Reverse<(u16, u16)>>,
}

/// What a cell is to someone on foot.
#[derive(Clone, Copy, PartialEq)]
enum Ground {
    Open,
    Hard,
    Plat,
    Lava,
    Acid,
    Water,
    Mire,
    /// A piece of rubble, or the plank of a bridge.
    Body,
}

const GROUND: [Ground; 256] = {
    let mut t = [Ground::Open; 256];
    let mut m = 0;
    while m < INFO.len() {
        t[m] = match INFO[m].kind {
            // Webs and creepers tear, or let go, and trees are walked past.
            Kind::Solid if m as Mat == WEB || m as Mat == VINE || is_plant(m as Mat) => Ground::Open,
            Kind::Solid if is_platform(m as Mat) => Ground::Plat,
            Kind::Solid | Kind::Powder => Ground::Hard,
            Kind::Body => Ground::Body,
            Kind::Liquid => match m as Mat {
                LAVA => Ground::Lava,
                ACID => Ground::Acid,
                QUICKSAND => Ground::Mire,
                _ => Ground::Water,
            },
            _ => Ground::Open,
        };
        m += 1;
    }
    t
};

/// The least that a step over so many columns costs, whatever it is.
fn at_least(gap: i32) -> u16 {
    if gap < 2 { 8 } else { (gap * COL) as u16 + 18 }
}

fn boxed<T: Copy, const K: usize>(v: T) -> Box<[T; K]> {
    vec![v; K].into_boxed_slice().try_into().ok().unwrap()
}

impl Default for Nav {
    fn default() -> Nav {
        let field = |tall| Field { tall, far: boxed(u16::MAX), next: boxed((0, How::Walk)) };
        Nav {
            at: [i32::MIN; COLS],
            count: [0; COLS],
            spots: boxed(Spot::default()),
            fields: [field(14), field(TALL)],
            clock: 0,
            corner: (i32::MIN, 0, 0),
            cols: COLS as i32,
            heap: BinaryHeap::with_capacity(ALL),
        }
    }
}

impl Nav {
    /// Looks over a few columns, and now and then finds the ways to a player
    /// with feet at (`x`, `y`). `big`: how
    /// tall the tallest is of those who need the way for tall foes, if anyone does.
    pub fn tick(&mut self, g: &Grid, x: f32, y: f32, big: Option<i32>) {
        self.cols = g.n / COL;
        let cols = self.cols as usize;
        let first = cols / SLICE;
        if self.corner != (g.x0, g.y0, g.n) {
            // The window slid: start over at once.
            self.corner = (g.x0, g.y0, g.n);
            self.at = [i32::MIN; COLS];
            for i in 0..cols {
                self.look(g, i);
            }
            self.clock = first as u32;
        } else if (self.clock as usize) < first {
            for i in 0..SLICE {
                self.look(g, self.clock as usize * SLICE + i);
            }
        }
        if self.clock == first as u32 {
            self.search(0, x, y);
        } else if let Some(tall) = big.filter(|_| self.clock == first as u32 + 1) {
            self.fields[1].tall = tall.max(TALL);
            self.search(1, x, y);
        }
        self.clock = (self.clock + 1) % PERIOD;
    }

    /// Lists the spots of the window's `i`th column.
    fn look(&mut self, g: &Grid, i: usize) {
        let bx = g.x0 / COL + i as i32;
        let slot = bx.rem_euclid(self.cols) as usize;
        self.at[slot] = bx;
        let xs = [1, 4, 6].map(|d| bx * COL + d);
        let mut n = 0;
        let mut top = g.y0;
        // Platforms count by their upper sides, or a shaft's rails would hide
        // the grates between them.
        let (mut was_plat, mut was_hard) = ([false; 3], true);
        let (mut lava, mut acid, mut water, mut mire) = (0, 0, 0, 0);
        for y in g.y0..=g.y0 + g.n {
            let (mut hard, mut plat, mut now) = (y == g.y0 + g.n, false, [false; 3]);
            let cells = xs.map(|x| GROUND[g.mat(x, y) as usize]);
            // Most of a column is one or the other.
            if cells == [Ground::Open; 3] && !hard {
                (was_plat, was_hard) = (now, false);
                continue;
            }
            if was_hard && cells == [Ground::Hard; 3] {
                (was_plat, top, lava, acid, water, mire) = (now, y + 1, 0, 0, 0, 0);
                continue;
            }
            for (k, c) in cells.into_iter().enumerate() {
                match c {
                    Ground::Open => {}
                    Ground::Plat => now[k] = true,
                    Ground::Body if g.carries(xs[k], y) => now[k] = true,
                    Ground::Body if g.body(xs[k], y).is_some_and(|s| g.limp[s as usize] || g.slight[s as usize]) => {}
                    // Neither crumbs nor a dusting are in anyone's way.
                    Ground::Hard if !was_hard && (g.nub(xs[k], y) || g.speck(xs[k], y).is_some() || g.dusting(xs[k], y) || g.strewn(xs[k], y)) => {}
                    Ground::Hard | Ground::Body => hard = true,
                    Ground::Lava => lava += 1,
                    Ground::Acid => acid += 1,
                    Ground::Water => water += 1,
                    Ground::Mire => mire += 1,
                }
                plat |= now[k] && !was_plat[k];
            }
            if (hard && !was_hard || plat && !hard && !was_hard) && y - top >= 12 && n < DEEP {
                self.spots[slot * DEEP + n] = Spot { y, top, plat: !hard, bad: lava > 0 || acid > 8, wet: water > 12, mire: mire > 12 };
                n += 1;
                // What lies on this level is no matter to those below.
                (lava, acid, water, mire) = (0, 0, 0, 0);
            }
            if hard {
                (top, lava, acid, water, mire) = (y + 1, 0, 0, 0, 0);
            }
            (was_plat, was_hard) = (now, hard);
        }
        self.count[slot] = n as u8;
    }

    /// The spots of the world's column `bx`, with the index of the first.
    fn column(&self, bx: i32) -> (usize, &[Spot]) {
        let slot = bx.rem_euclid(self.cols) as usize;
        let n = if self.at[slot] == bx { self.count[slot] as usize } else { 0 };
        (slot * DEEP, &self.spots[slot * DEEP..slot * DEEP + n])
    }

    /// The spot someone with feet at (`x`, `y`) stands on, or falls to.
    fn under(&self, x: f32, y: f32) -> Option<usize> {
        let bx = (x / COL as f32).floor() as i32;
        let find = |bx: i32, slack: f32| {
            let (base, s) = self.column(bx);
            let i = s.iter().position(|s| s.y as f32 >= y - 7.0)?;
            // Not through a ceiling, and not far below while a neighbour is near.
            (s[i].top as f32 <= y && s[i].y as f32 <= y + slack).then_some(base + i)
        };
        let side = if (x / COL as f32).fract() < 0.5 { -1 } else { 1 };
        find(bx, 10.0).or_else(|| find(bx + side, 10.0)).or_else(|| find(bx - side, 10.0)).or_else(|| find(bx, 400.0))
    }

    /// The spot someone with feet at (`x`, `y`) stands on, or falls to.
    pub fn spot(&self, x: f32, y: f32) -> Option<Spot> {
        self.under(x, y).map(|i| self.spots[i])
    }

    /// Whether column `bx` is free from row `a` down to row `b`.
    fn free(&self, bx: i32, a: i32, b: i32) -> bool {
        self.column(bx).1.iter().any(|s| s.top <= a && s.y >= b)
    }

    /// Whether there is level footing next to a spot, on side `d`.
    fn goes_on(&self, bx: i32, y: i32, d: i32) -> bool {
        self.column(bx + d).1.iter().any(|s| (s.y - y).abs() <= 8 && !s.bad)
    }

    /// Dijkstra's search, backwards from the player: for each spot reached,
    /// tries every spot one could have come from.
    fn search(&mut self, f: usize, x: f32, y: f32) {
        self.fields[f].far.fill(u16::MAX);
        let Some(goal) = self.under(x, y) else { return };
        let tall = self.fields[f].tall;
        self.fields[f].far[goal] = 0;
        self.heap.clear();
        self.heap.push(Reverse((0, goal as u16)));
        while let Some(Reverse((d, to))) = self.heap.pop() {
            let to = to as usize;
            if self.fields[f].far[to] < d {
                continue;
            }
            let b = self.spots[to];
            let bx = self.at[to / DEEP];
            for dc in -GAP..=GAP {
                let ax = bx + dc;
                let (base, n) = (ax.rem_euclid(self.cols) as usize * DEEP, self.column(ax).1.len());
                let least = d + at_least(dc.abs());
                for from in base..base + n {
                    // Most have a better way by now.
                    if self.fields[f].far[from] <= least {
                        continue;
                    }
                    let a = self.spots[from];
                    // Out of quicksand, but not in.
                    if from == to || a.bad || a.y - a.top < tall || b.mire && !a.mire {
                        continue;
                    }
                    let Some((how, cost)) = self.link(&a, ax, &b, bx, Legs { tall, high: LEAP, speed: LEAP_SPEED, spring: None }) else { continue };
                    let cost = d + cost + a.wet as u16 * 5 + a.mire as u16 * MIRE;
                    let field = &mut self.fields[f];
                    if cost < field.far[from] {
                        field.far[from] = cost;
                        field.next[from] = (to as u16, how);
                        self.heap.push(Reverse((cost, from as u16)));
                    }
                }
            }
        }
    }

    /// Whether one can get from spot `a` straight to spot `b`, how, and at
    /// what cost.
    fn link(&self, a: &Spot, ax: i32, b: &Spot, bx: i32, legs: Legs) -> Option<(How, u16)> {
        let Legs { tall, high, speed, spring } = legs;
        // How far up it goes.
        let up = a.y - b.y;
        if up > high || b.y - b.top < tall {
            return None;
        }
        match (bx - ax).abs() {
            0 if a.top != b.top => None,
            0 if up > 0 => b.plat.then_some((How::Jump, 12 + up as u16 / 3)),
            0 => {
                // Drops land on the next thing down.
                let next = self.column(ax).1.iter().find(|s| s.y > a.y)?;
                (a.plat && next.y == b.y).then_some((How::Drop, 8 + (-up) as u16 / 12))
            }
            1 if up.abs() <= 8 => Some((How::Walk, 8)),
            1 if up > 0 => (a.top <= b.y - tall && b.top <= b.y - tall).then_some((How::Jump, 14 + up as u16 / 3)),
            1 => {
                // Off a ledge: the first thing below catches it.
                let first = self.column(bx).1.iter().find(|s| s.y > a.y - 9)?;
                (first.y == b.y && b.top <= a.y - tall).then_some((How::Walk, 8 + (-up) as u16 / 12))
            }
            gap => {
                let d = (bx - ax).signum();
                if up < -70 || self.goes_on(ax, a.y, d) {
                    return None;
                }
                let high = a.y.min(b.y);
                let time = match spring {
                    Some(v) => (v + (v * v - 2.0 * PULL * up as f32).max(0.0).sqrt()) / PULL,
                    None => leap(up as f32).1,
                };
                if (gap * COL) as f32 > time * speed {
                    return None;
                }
                let roof = high - 10 - tall;
                let clear = a.top <= roof && b.top <= roof && (1..gap).all(|i| self.free(ax + d * i, roof, high - 2));
                clear.then_some((How::Jump, (gap * COL) as u16 + 18))
            }
        }
    }

    /// The next step for `a`, if there is a way.
    pub fn step(&self, a: &Actor) -> Option<Step> {
        let f = &self.fields[(a.h > 16) as usize];
        let (x, feet) = (a.mid().0, a.y + a.h as f32);
        let mut i = self.under(x, feet)?;
        if f.far[i] == u16::MAX || f.far[i] == 0 {
            return None;
        }
        let far = f.far[i];
        let (mut to, how) = f.next[i];
        // Look a few steps ahead, so that its course is smooth.
        let mut side = 0;
        for _ in 0..3 {
            let (n, h) = f.next[to as usize];
            let turn = self.at[to as usize / DEEP] - self.at[i / DEEP];
            if how != How::Walk || h != How::Walk || f.far[to as usize] == 0 || (side != 0 && turn != side) {
                break;
            }
            (i, to, side) = (to as usize, n, turn);
        }
        let s = &self.spots[to as usize];
        Some(Step { how, x: (self.at[to as usize / DEEP] * COL + COL / 2) as f32, y: s.y as f32, far })
    }

    /// The way for the player at `a` to the nearest spot that is a `goal`, or
    /// else to the one closest to `near`. Returns its first step, and whether
    /// it leads to a goal. `speed`: how fast they are in the air.
    pub fn route(&self, a: &Actor, speed: f32, goal: &dyn Fn(f32, f32) -> bool, near: (f32, f32), r: &mut Route) -> Option<(Step, bool)> {
        let start = self.under(a.mid().0, a.y + a.h as f32)?;
        let place = |i: usize| ((self.at[i / DEEP] * COL + COL / 2) as f32, self.spots[i].y as f32);
        r.far.fill(u16::MAX);
        r.far[start] = 0;
        r.heap.clear();
        r.heap.push(Reverse((0, start as u16)));
        let (mut end, mut best, mut found) = (start, f32::MAX, false);
        while let Some(Reverse((d, from))) = r.heap.pop() {
            let from = from as usize;
            if r.far[from] < d {
                continue;
            }
            let (x, y) = place(from);
            if goal(x, y) {
                (end, found) = (from, true);
                break;
            }
            let off = (x - near.0).hypot(y - near.1) + d as f32 * 0.05;
            if off < best {
                (end, best) = (from, off);
            }
            let (s, ax) = (self.spots[from], self.at[from / DEEP]);
            for bx in ax - GAP - 2..=ax + GAP + 2 {
                let (base, n) = (bx.rem_euclid(self.cols) as usize * DEEP, self.column(bx).1.len());
                let least = d + at_least((bx - ax).abs());
                for to in base..base + n {
                    if r.far[to] <= least {
                        continue;
                    }
                    let b = self.spots[to];
                    if to == from || b.bad {
                        continue;
                    }
                    let Some((how, cost)) = self.link(&s, ax, &b, bx, Legs { tall: a.h, high: 40, speed, spring: Some(250.0) }) else { continue };
                    let cost = d + cost + b.wet as u16 * 5 + b.mire as u16 * MIRE;
                    if cost < r.far[to] {
                        r.far[to] = cost;
                        r.from[to] = (from as u16, how);
                        r.heap.push(Reverse((cost, to as u16)));
                    }
                }
            }
        }
        if end == start {
            return None;
        }
        // Back to the first step, and the few after it.
        let mut steps = [(end, r.from[end].1); 4];
        let mut at = end;
        while at != start {
            steps.rotate_right(1);
            steps[0] = (at, r.from[at].1);
            at = r.from[at].0 as usize;
        }
        let (mut to, how) = steps[0];
        let side = self.at[to / DEEP] - self.at[start / DEEP];
        for &(n, h) in &steps[1..3] {
            if how != How::Walk || h != How::Walk || (self.at[n / DEEP] - self.at[to / DEEP]) * side <= 0 {
                break;
            }
            to = n;
        }
        let (x, y) = place(to);
        Some((Step { how, x, y, far: r.far[end] }, found))
    }

    /// Whether `a` can go `dist` cells to side `dir` without ending up in
    /// something deadly, or further down than `drop`.
    pub fn safe(&self, a: &Actor, dir: f32, dist: f32, drop: f32) -> bool {
        let (x, mut feet) = (a.mid().0, a.y + a.h as f32);
        let mut k = 6.0;
        while k < dist + 6.0 {
            if let Some(s) = self.spot(x + dir * k, feet) {
                if s.bad || s.mire && a.mire == 0 || s.y as f32 > feet + drop {
                    return false;
                }
                feet = feet.max(s.y as f32);
            }
            k += COL as f32;
        }
        true
    }
}

/// The speed upwards that a jump of `up` cells takes, and its time in the air.
pub fn leap(up: f32) -> (f32, f32) {
    let v = (2.0 * PULL * (up + 7.0).max(16.0)).sqrt();
    (v, (v + (v * v - 2.0 * PULL * up).max(0.0).sqrt()) / PULL)
}
