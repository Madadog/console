//! What the village keeps count of: the jobs on its board, how keen the smith
//! has made a weapon, and who was talked to.

use crate::arms::Rarity;
use crate::atlas::*;
use crate::cells::*;
use crate::foes::{Kind, KINDS};
use crate::gen::{stand, Ground};
use crate::maths::*;
use crate::run::*;
use crate::stalls::*;
use crate::stuff::*;
use crate::wilds::hunters;

/// How many jobs one can have at a time.
pub const JOBS: usize = 3;
/// How much harder a weapon hits with each step at the smith's, and what each
/// costs.
const KEENER: f32 = 0.06;
pub const HONING: [u32; 5] = [60, 110, 180, 270, 380];
/// How near someone who is wanted counts as being about.
const SIGHT: f32 = 150.0;
/// How far from its place something lost may lie before it turns up again.
const ASTRAY: f32 = 60.0;

/// What there is to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    /// Bring down so many of a kind in a land.
    Cull(Kind, usize),
    /// Bring down whoever bars the first way on under a land.
    Keeper(usize),
    /// Wake a land's waystone.
    Light(usize),
    /// Get this far down.
    Reach(u32),
    /// Bring back what someone lost: in which land, and where in it.
    Fetch(usize, u16, u16),
}

/// What there is for it besides gold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum More {
    Nothing,
    Mod,
    Tool,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Job {
    pub task: Task,
    pub done: u32,
    pub need: u32,
    pub gold: u32,
    pub more: More,
}

/// All that is kept of the village.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Town {
    pub jobs: [Option<Job>; JOBS],
    /// Jobs offered so far, and paid for.
    pub offered: u32,
    pub paid: u32,
    /// Steps taken at the smith's.
    pub honed: u32,
    /// How often each of them was talked to.
    pub chats: [u8; crate::folk::FOLK],
    /// The tick from which there is broth again.
    pub broth: u32,
}

/// What people lose. Which it is goes by where it lies.
pub const LOST: [&str; 5] = ["HESTER'S KETTLE", "BRAM'S GOOD TONGS", "TILDA'S BASKET", "OSRIC'S LAMP", "PIP'S KITE"];

fn lost(x: u16) -> &'static str {
    LOST[x as usize % LOST.len()]
}

/// More than one of them.
fn many(f: Kind) -> &'static str {
    match f {
        Kind::Wolf => "WOLVES",
        Kind::Boar => "BOARS",
        Kind::Crow => "CROWS",
        Kind::Lurker => "BOG LURKERS",
        Kind::Skate => "DUNE SKATES",
        Kind::Wisp => "ASH WISPS",
        Kind::Troll => "TROLLS",
        Kind::Slime => "SLIMES",
        Kind::Scarab => "SCARABS",
        Kind::Imp => "IMPS",
        f => f.kit().name,
    }
}

/// How many of a kind make a job.
fn enough(f: Kind) -> u32 {
    match f {
        Kind::Troll => 1,
        Kind::Boar | Kind::Lurker | Kind::Skate => 2,
        Kind::Wisp | Kind::Imp => 3,
        Kind::Scarab => 6,
        _ => 4,
    }
}

fn land(i: usize) -> &'static str {
    ALL[i].name()
}

impl Job {
    pub fn is_done(&self) -> bool {
        self.done >= self.need
    }

    /// In full, as the board has it.
    pub fn text(&self) -> String {
        match self.task {
            Task::Cull(f, l) if self.need == 1 => format!("BRING DOWN A {} IN {}", f.kit().name, land(l)),
            Task::Cull(f, l) => format!("BRING DOWN {} {} IN {}", self.need, many(f), land(l)),
            Task::Keeper(l) => format!("BRING DOWN THE KEEPER UNDER {}", land(l)),
            Task::Light(l) => format!("WAKE THE WAYSTONE OF {}", land(l)),
            Task::Reach(d) => format!("GET DOWN TO LAYER {d}"),
            Task::Fetch(l, x, _) => format!("BRING BACK {}, LOST IN {}", lost(x), land(l)),
        }
    }

    /// In a few words, with how far it has got.
    pub fn brief(&self) -> String {
        match self.task {
            Task::Fetch(_, x, _) if self.is_done() => format!("{}: TAKE IT HOME", lost(x)),
            _ if self.is_done() => "JOB DONE: PAY WAITS AT HOME".to_string(),
            Task::Cull(f, l) => format!("{} IN {}: {}/{}", if self.need == 1 { f.kit().name } else { many(f) }, land(l), self.done, self.need),
            _ => self.text(),
        }
    }

    pub fn pay(&self) -> String {
        let more = match self.more {
            More::Nothing => "",
            More::Mod => " AND A WEAPON MOD",
            More::Tool => " AND A TOOL",
        };
        format!("{} GOLD{more}", self.gold)
    }
}

impl Town {
    /// As numbers, to be kept.
    pub fn pack(&self) -> Vec<u32> {
        let mut to = Vec::new();
        for j in &self.jobs {
            let Some(j) = j else {
                to.push(0);
                continue;
            };
            let (n, a, b, c) = match j.task {
                Task::Cull(f, l) => (1, l as u32, f as u32, 0),
                Task::Keeper(l) => (2, l as u32, 0, 0),
                Task::Light(l) => (3, l as u32, 0, 0),
                Task::Reach(d) => (4, d, 0, 0),
                Task::Fetch(l, x, z) => (5, l as u32, x as u32, z as u32),
            };
            to.extend([n, a, b, c, j.more as u32, j.done, j.need, j.gold]);
        }
        to.extend([self.offered, self.paid, self.honed, self.broth]);
        to.extend(self.chats.map(|c| c as u32));
        to
    }

    /// Reads what `pack` wrote. Nothing, if that isn't what it is.
    pub fn unpack(mut n: impl FnMut() -> Option<u32>) -> Option<Town> {
        let mut t = Town::default();
        for j in &mut t.jobs {
            let kind = n()?;
            if kind == 0 {
                continue;
            }
            let (a, b, c) = (n()?, n()?, n()?);
            let l = a as usize;
            if kind != 4 && l >= LANDS {
                return None;
            }
            let task = match kind {
                1 => Task::Cull(*KINDS.get(b as usize)?, l),
                2 => Task::Keeper(l),
                3 => Task::Light(l),
                4 => Task::Reach(a),
                5 => Task::Fetch(l, b as u16, c as u16),
                _ => return None,
            };
            let more = *[More::Nothing, More::Mod, More::Tool].get(n()? as usize)?;
            *j = Some(Job { task, more, done: n()?, need: n()?, gold: n()? });
        }
        (t.offered, t.paid, t.honed, t.broth) = (n()?, n()?, n()?.min(HONING.len() as u32), n()?);
        for c in &mut t.chats {
            *c = n()? as u8;
        }
        Some(t)
    }

    /// What the smith's work makes of a blow.
    pub fn keen(&self) -> f32 {
        1.0 + KEENER * self.honed as f32
    }

    /// What the next step at the smith's costs, if there is one.
    pub fn next_edge(&self) -> Option<u32> {
        HONING.get(self.honed as usize).copied()
    }
}

// ------------------------------------------------------------------- in a run

impl Run {
    /// Whether whoever keeps the way down from here or there is dead.
    pub(crate) fn is_open(&self, land: usize, depth: u32) -> bool {
        if (land, depth) == (number(self.seed), self.depth) { !self.sealed } else { self.hero.realm.find(land, depth).is_some_and(|c| c.open) }
    }
    pub(crate) fn is_lit(&self, land: usize) -> bool {
        if (land, 0) == (number(self.seed), self.depth) { self.lit } else { self.hero.realm.find(land, 0).is_some_and(|c| c.lit) }
    }
    /// The deepest layer one has been to.
    pub(crate) fn deepest(&self) -> u32 {
        self.hero.realm.charts.iter().map(|c| c.depth).fold(self.depth, u32::max)
    }

    /// The job that comes up next. What it is follows from the seed and how
    /// many there were, passing over what is done already or can't be.
    pub(crate) fn next_task(&self) -> Option<Job> {
        let mut r = Rng::new((world(self.seed) as u64) << 32 | (self.hero.town.offered as u64) << 8 | 0xB5);
        (0..24).find_map(|_| self.roll_job(&mut r))
    }

    fn roll_job(&self, r: &mut Rng) -> Option<Job> {
        let town = &self.hero.town;
        // Close to home at first.
        let reach = (1 + town.paid as i32 / 2).min(HOME as i32);
        let l = (HOME as i32 + r.int(-reach, reach + 1)) as usize;
        let far = l.abs_diff(HOME) as u32;
        let (task, need, gold, more) = match r.int(0, 100) {
            0..=44 => {
                // Whoever is common there. Wights are not: they stay dead.
                let common: Vec<Kind> = hunters(ALL[l]).iter().filter(|b| b.weight > 2 && b.who != Kind::Wight).map(|b| b.who).collect();
                let f = r.pick(&common);
                let n = enough(f);
                (Task::Cull(f, l), n, 26 + n * 6 + 12 * far, if r.chance(0.2) { More::Tool } else { More::Nothing })
            }
            45..=59 if !self.is_open(l, 1) => (Task::Keeper(l), 1, 60 + 20 * far, More::Mod),
            60..=73 if !self.is_lit(l) => (Task::Light(l), 1, 24 + 16 * far, More::Nothing),
            74..=84 => {
                let d = self.deepest() + r.int(1, 3) as u32;
                (Task::Reach(d), 1, 30 + 18 * d, More::Tool)
            }
            85..=99 => {
                let g = Ground::of(within(self.seed, l));
                let (x, z) = (0..12).map(|_| (r.int(80, NX as i32 - 80), r.int(60, NZ as i32 - 60))).find(|&(x, z)| g.is_wild(x as f32, z as f32, 40.0))?;
                (Task::Fetch(l, x as u16, z as u16), 1, 34 + 14 * far, More::Nothing)
            }
            _ => return None,
        };
        let same = |j: &Job| std::mem::discriminant(&j.task) == std::mem::discriminant(&task) && (j.task == task || !matches!(task, Task::Cull(..) | Task::Light(_)));
        (!town.jobs.iter().flatten().any(same)).then_some(Job { task, done: 0, need, gold, more })
    }

    /// Someone fell: that may have been a job.
    pub(crate) fn count_kill(&mut self, k: Kind) {
        if self.above() {
            let here = number(self.seed);
            self.advance(|task| task == Task::Cull(k, here));
        }
    }

    /// Whoever is wanted in this land for a job, of whom there is nobody near:
    /// others may have taken their place, or they are where nobody gets to.
    pub(crate) fn wanted(&self) -> Option<Kind> {
        let here = number(self.seed);
        self.hero.town.jobs.iter().flatten().filter(|j| !j.is_done()).find_map(|j| {
            let Task::Cull(f, l) = j.task else { return None };
            let there: Vec<f32> = self.foes.iter().filter(|m| m.kind == f).map(|m| (m.a.p - self.me.p).len()).collect();
            (self.above() && l == here && there.len() < 2 * j.need as usize + 2 && there.iter().all(|d| *d > SIGHT)).then_some(f)
        })
    }

    /// One step on with whichever open jobs it counts for.
    fn advance(&mut self, counts: impl Fn(Task) -> bool) {
        for k in 0..JOBS {
            let Some(j) = &mut self.hero.town.jobs[k] else { continue };
            if j.is_done() || !counts(j.task) {
                continue;
            }
            j.done += 1;
            let j = *j;
            self.folk.news = Some((j, 0));
            if j.is_done() {
                self.cue(Cue::Say("A JOB IS DONE. THE VILLAGE PAYS"));
            }
        }
    }

    /// Notices the jobs that are not about bringing someone down, and lays out
    /// what is to be found.
    pub(crate) fn mind_jobs(&mut self) {
        if self.tick % 20 != 1 {
            return;
        }
        let mut sought = false;
        for k in 0..JOBS {
            let Some(j) = self.hero.town.jobs[k].filter(|j| !j.is_done()) else { continue };
            let done = match j.task {
                Task::Keeper(l) => self.is_open(l, 1),
                Task::Light(l) => self.is_lit(l),
                Task::Reach(d) => self.deepest() >= d,
                Task::Fetch(l, x, z) => {
                    if self.above() && l == number(self.seed) {
                        sought = true;
                        self.lay_out(x as f32, z as f32);
                    }
                    false
                }
                Task::Cull(..) => false,
            };
            if done {
                self.advance(|t| t == j.task);
            }
        }
        if !sought {
            self.drops.retain(|d| d.what != Loot::Keepsake);
        }
    }

    /// Puts what was lost where it lies, on open ground. If it has got to where
    /// nobody could get it back, it turns up again.
    fn lay_out(&mut self, x: f32, z: f32) {
        let w = &self.site.w;
        let lies = self.drops.iter().find(|d| d.what == Loot::Keepsake).map(|d| (d.p.x - x).hypot(d.p.z - z) < ASTRAY && !w.solid(d.p) && w.get(cell(d.p)) != LAVA);
        let Some(g) = self.layer.ground.as_ref().filter(|_| lies != Some(true)) else { return };
        let dry = |p: &V3| (0..8).all(|k| info(w.get(cell(*p + V3::UP * (k as f32 + 0.5)))).kind != crate::stuff::Kind::Liquid);
        let round = |k: i32| {
            let (a, d) = (k as f32 * 2.4, (k as f32).sqrt() * 4.0);
            v3(x + a.cos() * d, 0.0, z + a.sin() * d)
        };
        // Where all of it was dug up, or is under water, anywhere will do.
        let spot = (0..200).find_map(|k| stand(w, g, round(k), 3.0, 14.0).filter(dry)).unwrap_or_else(|| {
            let top = g.top(x as i32, z as i32) as f32 + 60.0;
            let h = w.cast(v3(x, top, z), -V3::UP, 200.0);
            v3(x, top - h.map_or(60.0, |h| h.t) + 1.0, z)
        });
        self.drops.retain(|d| d.what != Loot::Keepsake);
        self.drops.push(Drop { p: spot + V3::UP * 2.0, v: V3::ZERO, age: 0, what: Loot::Keepsake, lies: true, nr: 0 });
    }

    /// Picked up what someone lost.
    pub(crate) fn found_it(&mut self) {
        let here = number(self.seed);
        self.advance(|t| matches!(t, Task::Fetch(l, ..) if l == here));
    }

    /// Pays for a job that is done, with whatever was promised.
    pub(crate) fn settle_up(&mut self) -> Option<Job> {
        let k = self.hero.town.jobs.iter().position(|j| j.is_some_and(|j| j.is_done()))?;
        let j = self.hero.town.jobs[k].take()?;
        self.hero.town.paid += 1;
        self.hero.gold += j.gold;
        let p = self.head() + self.look().flat().unit() * 8.0;
        let what = match j.more {
            More::Nothing => None,
            More::Tool => Some(Loot::Tool(self.some_tool(&[]))),
            More::Mod => self.some_mod(Rarity::Rare).map(Loot::Mod),
        };
        if let Some(what) = what {
            self.spill(p, what);
        }
        self.cue(Cue::Paid);
        Some(j)
    }

    /// One step at the smith's, for its price.
    pub(crate) fn hone(&mut self) -> bool {
        let Some(price) = self.hero.town.next_edge().filter(|c| *c <= self.hero.gold) else { return false };
        self.hero.gold -= price;
        self.hero.town.honed += 1;
        self.cue(Cue::Hammer(self.me.mid()));
        true
    }
}
