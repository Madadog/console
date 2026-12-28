//! What the village keeps count of: the jobs on its board, how keen the smith
//! has made a weapon, and who was talked to.

use crate::atlas::*;
use crate::beasts::Cry;
use crate::cells::{Kind, LAVA};
use crate::gen::*;
use crate::lands::{lots, wilds_of, Ground};
use crate::sim::*;
use crate::wilds::{hunters, is_wild};

/// How many jobs one can have at a time.
pub const JOBS: usize = 3;
/// How much harder a weapon hits with each step at the smith's, and what each
/// costs.
const KEENER: f32 = 0.06;
pub const HONING: [u32; 5] = [60, 110, 180, 270, 380];
/// How far from its place something lost may lie, if there is no open ground
/// nearer; how much sky that takes, and how uneven it may be.
const ASTRAY: i32 = 160;
const OPEN: i32 = 100;
const LEVEL: i32 = 14;
/// How deep it may sink from there before it turns up again on top.
const SUNK: i32 = 60;
/// How near someone who is wanted counts as being about.
const SIGHT: f32 = 300.0;

/// What there is to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    /// Bring down so many of a kind in a land.
    Cull(Foe, i32),
    /// Bring down whoever bars the first way on under a land.
    Keeper(i32),
    /// Wake a land's waystone.
    Light(i32),
    /// Get this far down.
    Reach(i32),
    /// Bring back what someone lost: in which land, and where along it.
    Fetch(i32, i32),
}

/// What there is for it besides gold.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Extra {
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
    pub extra: Extra,
}

/// All that is kept of the village.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Town {
    pub jobs: [Option<Job>; JOBS],
    /// Jobs offered so far, and paid for.
    pub offered: u32,
    pub paid: u32,
    /// Steps taken at the smith's.
    pub honed: u8,
    /// How often each of them was talked to.
    pub chats: [u8; crate::folk::FOLK],
    /// The tick from which there is broth again.
    pub broth: u32,
}

/// What people lose. Which it is goes by where it lies.
pub const LOST: [&str; 5] = ["HESTER'S KETTLE", "BRAM'S GOOD TONGS", "TILDA'S BASKET", "OSRIC'S LAMP", "PIP'S KITE"];

/// More than one of them.
fn many(f: Foe) -> &'static str {
    match f {
        Foe::Wolf => "WOLVES",
        Foe::Boar => "BOARS",
        Foe::Crow => "CROWS",
        Foe::Lurker => "BOG LURKERS",
        Foe::Skate => "DUNE SKATES",
        Foe::Wisp => "ASH WISPS",
        Foe::Troll => "TROLLS",
        Foe::Slime => "SLIMES",
        Foe::Scarab => "SCARABS",
        Foe::Imp => "IMPS",
        f => f.name(),
    }
}

/// How many of a kind make a job.
fn enough(f: Foe) -> u32 {
    match f {
        Foe::Troll => 1,
        Foe::Boar | Foe::Lurker | Foe::Skate => 2,
        Foe::Wisp | Foe::Imp => 3,
        Foe::Scarab => 6,
        _ => 4,
    }
}

fn land(i: i32) -> &'static str {
    ALL_LANDS[i as usize].name()
}

impl Job {
    pub fn is_done(&self) -> bool {
        self.done >= self.need
    }

    /// In full, as the board has it.
    pub fn text(&self) -> String {
        match self.task {
            Task::Cull(f, l) if self.need == 1 => format!("BRING DOWN A {} IN {}", f.name(), land(l)),
            Task::Cull(f, l) => format!("BRING DOWN {} {} IN {}", self.need, many(f), land(l)),
            Task::Keeper(l) => format!("BRING DOWN THE KEEPER UNDER {}", land(l)),
            Task::Light(l) => format!("WAKE THE WAYSTONE OF {}", land(l)),
            Task::Reach(d) => format!("GET DOWN TO LAYER {d}"),
            Task::Fetch(l, x) => format!("BRING BACK {}, LOST IN {}", LOST[x as usize % LOST.len()], land(l)),
        }
    }

    /// In a few words, with how far it has got.
    pub fn brief(&self) -> String {
        if self.is_done() {
            return match self.task {
                Task::Fetch(_, x) => format!("{}: TAKE IT HOME", LOST[x as usize % LOST.len()]),
                _ => "JOB DONE: PAY WAITS AT HOME".to_string(),
            };
        }
        match self.task {
            Task::Cull(f, l) => format!("{} IN {}: {}/{}", if self.need == 1 { f.name() } else { many(f) }, land(l), self.done, self.need),
            _ => self.text(),
        }
    }

    pub fn pay(&self) -> String {
        let more = match self.extra {
            Extra::Nothing => "",
            Extra::Mod => " AND A WEAPON MOD",
            Extra::Tool => " AND A TOOL",
        };
        format!("{} GOLD{more}", self.gold)
    }
}

// --------------------------------------------------------------- to and from bytes

struct Read<'a>(&'a [u8]);

impl Read<'_> {
    fn byte(&mut self) -> Option<u8> {
        let (b, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*b)
    }
    fn word(&mut self) -> Option<u32> {
        Some(u32::from_le_bytes([self.byte()?, self.byte()?, self.byte()?, self.byte()?]))
    }
    fn land(&mut self) -> Option<i32> {
        self.byte().map(|l| l as i32).filter(|l| *l < LANDS)
    }
}

impl Town {
    pub fn pack(&self) -> Vec<u8> {
        let mut to = Vec::new();
        for j in &self.jobs {
            let Some(j) = j else {
                to.push(0);
                continue;
            };
            match j.task {
                Task::Cull(f, l) => to.extend([1, l as u8, FOES.iter().position(|k| *k == f).unwrap_or(0) as u8]),
                Task::Keeper(l) => to.extend([2, l as u8]),
                Task::Light(l) => to.extend([3, l as u8]),
                Task::Reach(d) => to.extend([4, d as u8]),
                Task::Fetch(l, x) => {
                    to.extend([5, l as u8]);
                    to.extend(x.to_le_bytes());
                }
            }
            to.push(j.extra as u8);
            for n in [j.done, j.need, j.gold] {
                to.extend(n.to_le_bytes());
            }
        }
        to.push(self.honed);
        to.extend(self.chats);
        for n in [self.offered, self.paid, self.broth] {
            to.extend(n.to_le_bytes());
        }
        to
    }

    /// Reads what `pack` wrote. Nothing, if that isn't what it is.
    pub fn unpack(from: &[u8]) -> Option<Town> {
        let mut r = Read(from);
        let mut t = Town::default();
        for j in &mut t.jobs {
            let task = match r.byte()? {
                0 => continue,
                1 => {
                    let l = r.land()?;
                    Task::Cull(*FOES.get(r.byte()? as usize)?, l)
                }
                2 => Task::Keeper(r.land()?),
                3 => Task::Light(r.land()?),
                4 => Task::Reach(r.byte()? as i32),
                5 => {
                    let l = r.land()?;
                    let x = r.word()? as i32;
                    let (x0, _, w, _) = (Tract { land: l, depth: 0 }).bounds();
                    Task::Fetch(l, Some(x).filter(|x| (x0..x0 + w).contains(x))?)
                }
                _ => return None,
            };
            let extra = match r.byte()? {
                0 => Extra::Nothing,
                1 => Extra::Mod,
                2 => Extra::Tool,
                _ => return None,
            };
            *j = Some(Job { task, extra, done: r.word()?, need: r.word()?, gold: r.word()? });
        }
        t.honed = r.byte().filter(|n| *n as usize <= HONING.len())?;
        for c in &mut t.chats {
            *c = r.byte()?;
        }
        (t.offered, t.paid, t.broth) = (r.word()?, r.word()?, r.word()?);
        r.0.is_empty().then_some(t)
    }

    /// Which of the things that were lost lies in this land.
    pub fn lost_here(&self, land: i32) -> Option<usize> {
        self.jobs.iter().flatten().find_map(|j| match j.task {
            Task::Fetch(l, x) if l == land => Some(x as usize % LOST.len()),
            _ => None,
        })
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
    /// The job that comes up next. What it is follows from the seed and how
    /// many there were, passing over what is done already or can't be.
    pub(crate) fn next_task(&self) -> Option<Job> {
        let mut r = Rng::new(hash(self.town.offered as i32, 17, self.seed ^ 0x10B5));
        (0..24).find_map(|_| self.roll_job(&mut r))
    }

    fn roll_job(&self, r: &mut Rng) -> Option<Job> {
        // Close to home at first.
        let reach = (1 + self.town.paid as i32 / 2).min(HOME);
        let l = HOME + r.range(-reach, reach);
        let far = (l - HOME).unsigned_abs();
        let place = Tract { land: l, depth: 0 };
        let charted = |t: Tract| self.charts.get(&t);
        let (task, need, gold, extra) = match r.range(0, 99) {
            0..=44 => {
                // Whoever is common there. Wights are not: they stay dead.
                let common: Vec<Foe> = hunters(place.place()).iter().filter(|b| b.weight > 2 && b.who != Foe::Wight).map(|b| b.who).collect();
                let f = common[r.range(0, common.len() as i32 - 1) as usize];
                let n = enough(f);
                (Task::Cull(f, l), n, 26 + n * 6 + 12 * far, if r.chance(20) { Extra::Tool } else { Extra::Nothing })
            }
            45..=59 => {
                let first = place.beside(0, 1).filter(|t| t.keeper(self.seed).is_some() && charted(*t).is_none_or(|c| !c.open))?;
                debug_assert!(first.depth == 1);
                (Task::Keeper(l), 1, 60 + 20 * far, Extra::Mod)
            }
            60..=73 if charted(place).is_none_or(|c| !c.lit) => (Task::Light(l), 1, 24 + 16 * far, Extra::Nothing),
            74..=84 => {
                let d = self.deepest + r.range(1, 2);
                (Task::Reach(d), 1, 30 + 18 * d as u32, Extra::Tool)
            }
            85..=99 => {
                let lay = Lay::of(self.seed, place);
                let (from, to) = wilds_of(place);
                let lots = lots(&lay);
                let x = (0..12).map(|_| r.range(from, to)).find(|&x| is_wild(&lots, x))?;
                (Task::Fetch(l, x), 1, 34 + 14 * far, Extra::Nothing)
            }
            _ => return None,
        };
        let same = |j: &Job| std::mem::discriminant(&j.task) == std::mem::discriminant(&task) && (j.task == task || !matches!(task, Task::Cull(..) | Task::Light(_)));
        (!self.town.jobs.iter().flatten().any(same)).then_some(Job { task, done: 0, need, gold, extra })
    }

    /// Someone fell: that may have been a job.
    pub(crate) fn tally(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        let Some(t) = Tract::at(x as i32, y as i32).filter(|t| t.depth == 0 && !self.world.floor.lay.lone) else { return };
        self.advance(|task| task == Task::Cull(m.kind, t.land));
    }

    /// Whoever is wanted in this land for a job, of whom there is nobody near:
    /// others may have taken their place, or they are where nobody gets to.
    pub(crate) fn wanted(&self) -> Option<Foe> {
        let t = self.tract();
        let x = self.p.a.mid().0;
        self.town.jobs.iter().flatten().filter(|j| !j.is_done()).find_map(|j| {
            let Task::Cull(f, l) = j.task else { return None };
            if t != (Tract { land: l, depth: 0 }) {
                return None;
            }
            let there: Vec<f32> = self.mobs.iter().filter(|m| m.kind == f).map(|m| m.a.mid()).filter(|a| Tract::at(a.0 as i32, a.1 as i32) == Some(t)).map(|a| (a.0 - x).abs()).collect();
            (there.len() < 2 * j.need as usize + 2 && there.iter().all(|d| *d > SIGHT)).then_some(f)
        })
    }

    /// One step on with whichever open jobs it counts for.
    fn advance(&mut self, counts: impl Fn(Task) -> bool) {
        for j in self.town.jobs.iter_mut().flatten().filter(|j| !j.is_done() && counts(j.task)) {
            j.done += 1;
            self.folk.news = Some((*j, 0));
            if j.is_done() {
                self.cues.push(Cue::Say("A JOB IS DONE. THE VILLAGE PAYS"));
            }
        }
    }

    /// Notices the jobs that are not about bringing someone down, and lays out
    /// what is to be found.
    pub(crate) fn mind_jobs(&mut self) {
        if !self.ticks.is_multiple_of(20) || self.world.floor.lay.lone {
            return;
        }
        let (here, seed) = (self.tract(), self.seed);
        for k in 0..JOBS {
            let Some(j) = self.town.jobs[k].filter(|j| !j.is_done()) else { continue };
            let done = match j.task {
                Task::Keeper(l) => self.charts.get(&Tract { land: l, depth: 1 }).is_some_and(|c| c.open && Tract { land: l, depth: 1 }.keeper(seed).is_some()),
                Task::Light(l) => self.charts.get(&Tract { land: l, depth: 0 }).is_some_and(|c| c.lit),
                Task::Reach(d) => self.deepest >= d,
                Task::Fetch(l, x) => {
                    if here == (Tract { land: l, depth: 0 }) {
                        self.lose(x);
                    }
                    false
                }
                Task::Cull(..) => false,
            };
            if done {
                self.advance(|t| t == j.task);
            }
        }
        // Nobody misses it any more.
        if !self.town.jobs.iter().flatten().any(|j| !j.is_done() && matches!(j.task, Task::Fetch(..))) {
            self.loot.retain(|l| l.0 != Loot::Keepsake);
        }
    }

    /// Puts what was lost where it lies, once that part of the land is there:
    /// on open ground, and not on a roof or in a cave. If it has got to where
    /// nobody could get it back, it turns up again.
    fn lose(&mut self, x: i32) {
        let lay = self.world.floor.lay;
        let (from, to) = wilds_of(lay.tract);
        let x = x.clamp(from, to);
        if (self.p.a.mid().0 - x as f32).abs() >= 200.0 {
            return;
        }
        let ground = Ground::of(&lay);
        let g = &self.world.grid;
        let held = |x: i32| g.holds(x, ground.top(x) - OPEN, x, ground.top(x) + SUNK, 12);
        if !held(x) {
            return;
        }
        let sound = |a: &Actor| {
            let ((mx, my), (x0, y0)) = (a.mid(), a.cell());
            let deep = y0 + a.h - ground.top(mx as i32);
            (mx as i32 - x).abs() < ASTRAY + 40 && deep < SUNK && g.mat(mx as i32, my as i32) != LAVA && !a.hits(g, x0, y0, a.w, a.h)
        };
        let lies = self.loot.iter().filter(|l| l.0 == Loot::Keepsake).map(|l| sound(&l.1)).max();
        if lies == Some(true) {
            return;
        }
        let columns = || (0..=ASTRAY / 4).flat_map(|k| [x + k * 4, x - k * 4]).filter(|&x| (from..=to).contains(&x) && held(x));
        let dry = |x: i32, y: i32| (1..9).all(|k| g.kind(x, y - k) != Kind::Liquid);
        let open = |x: i32| self.turf(x as f32, (ground.top(x) - OPEN) as f32, 0, OPEN + LEVEL).filter(|&y| y > ground.top(x) - LEVEL && dry(x, y));
        // Where all of it was dug up, or is under water, anywhere will do.
        let any = |x: i32| self.turf(x as f32, (ground.top(x) - OPEN) as f32, 0, OPEN + SUNK).filter(|&y| g.mat(x, y - 1) != LAVA);
        let find = |fits: &dyn Fn(i32) -> Option<i32>| columns().find_map(|x| fits(x).map(|y| (x, y)));
        let Some((x, y)) = find(&open).or_else(|| find(&any).filter(|_| lies.is_none())) else { return };
        self.loot.retain(|l| l.0 != Loot::Keepsake);
        self.loot.push((Loot::Keepsake, Actor::new(x as f32, y as f32, 9, 8)));
    }

    /// Picked up what someone lost.
    pub(crate) fn found_it(&mut self) {
        let land = self.tract().land;
        self.advance(|t| matches!(t, Task::Fetch(l, _) if l == land));
    }

    /// Pays for a job that is done, with whatever was promised.
    pub(crate) fn pay_out(&mut self) -> Option<Job> {
        let k = self.town.jobs.iter().position(|j| j.is_some_and(|j| j.is_done()))?;
        let j = self.town.jobs[k].take()?;
        self.town.paid += 1;
        self.p.gold += j.gold;
        let (x, y) = self.p.a.mid();
        let what = match j.extra {
            Extra::Nothing => None,
            Extra::Tool => Some(Loot::Tool(self.some_tool(&[]))),
            Extra::Mod => {
                let mut pool = self.mod_pool();
                self.draw(&mut pool, Rarity::Rare, Mod::rarity).map(Loot::Mod)
            }
        };
        if let Some(what) = what {
            let mut a = Actor::new(x + self.p.a.face * 14.0, y - 4.0, 8, 8);
            a.vy = -110.0;
            self.loot.push((what, a));
        }
        self.cues.push(Cue::Cry(Cry::Paid, x));
        Some(j)
    }

    /// One step at the smith's, for its price.
    pub(crate) fn hone(&mut self) -> bool {
        let Some(price) = self.town.next_edge().filter(|c| *c <= self.p.gold) else { return false };
        self.p.gold -= price;
        self.town.honed += 1;
        self.cues.push(Cue::Clink);
        true
    }
}
