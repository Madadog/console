//! Proofs about the maps. For somebody drawing one:
//!
//! ```text
//! cd carts && DREAM=1 cargo test -p dreamlog --release -j2 \
//!     --target x86_64-unknown-linux-gnu solver_report -- --nocapture
//! ```
//!
//! prints the shortest way through dream 1 and everything that is wrong with
//! it, in words, and fails if there is anything (leave `DREAM` out for all six; `NEEDED=1` adds which of the
//! words lying in it can't be done without, which is slow).
//!
//! The solver knows the rules in `world.rs`, `presence.rs` and `sim.rs` by
//! calling the same functions the simulation does. It moves a tile at a time,
//! and after each step lets the thing in the dream do all it is going to do
//! (come up behind, go on ahead) before the next. What it takes for granted:
//!
//! * While it CHASES or LISTENS, it is at its home, `P`, and you get about in
//!   spite of it. So a way through never needs you to lure it anywhere.
//! * In STACKS a fair way never treads on PAPER within earshot of her desk.
//! * On the HILL the drift doesn't stop you: you can always stop for it.
//! * You can wake whenever you like; then you are at the desk, may write any
//!   words you own, and start again from the last lamp, with everything in
//!   the dream back where it was except what you took.

use crate::days::known_before;
use crate::maps;
use crate::presence::*;
use crate::sim::{refuses, HEARD_ON_PAPER};
use crate::words::*;
use crate::world::*;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// What it costs, against a step: so that a "shortest" way is one with few
/// wakings and few words written.
const WAKE: u32 = 60;
const WRITE: u32 = 40;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct State {
    /// Which of the grounds seen so far; `DESK` when awake.
    ground: u16,
    it: Manner,
    /// 0 none, else one more than the lamp.
    lamp: u8,
    /// Bits of [`Solver::items`].
    taken: u8,
    its: u8,
    you: u16,
    at: u16,
}
const DESK: u16 = u16::MAX;

/// Hashing for keys that are already well mixed small numbers.
#[derive(Default)]
struct Quick(u64);
impl std::hash::Hasher for Quick {
    fn finish(&self) -> u64 {
        self.0 ^ self.0 >> 29
    }
    fn write(&mut self, b: &[u8]) {
        b.iter().for_each(|&b| self.write_u64(b as u64));
    }
    fn write_u64(&mut self, n: u64) {
        self.0 = (self.0.rotate_left(5) ^ n).wrapping_mul(0x9E37_79B9_7F4A_7C15);
    }
    fn write_u16(&mut self, n: u16) {
        self.write_u64(n as u64);
    }
    fn write_u8(&mut self, n: u8) {
        self.write_u64(n as u64);
    }
}
type Fast = std::hash::BuildHasherDefault<Quick>;

impl State {
    /// All of it in one number.
    fn key(&self, lamps: bool) -> u64 {
        let lamp = if lamps { self.lamp as u16 } else { 0 };
        [(self.at, 12), (self.you, 12), (self.ground, 16), (self.its as u16, 6), (self.taken as u16, 8), (lamp, 4), (self.it as u16, 3)]
            .iter()
            .fold(0, |k, &(v, bits)| k << bits | v as u64)
    }
}

/// What was done to get to a state.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Did {
    Began,
    Walked(How),
    Wrote(usize, Word),
    Woke,
    Slept(Page),
}

pub struct Solver {
    pub place: usize,
    dream: &'static Dream,
    owned: u16,
    lucid: bool,
    /// Without words: only the page it came with.
    as_dreamt: bool,
    /// Never step on this tile.
    shut: Option<(i32, i32)>,
    base: Place,
    w: i32,
    home: (i32, i32),
    /// Indices of `map.things` that can be taken.
    items: Vec<usize>,
    /// Which of them it is worth remembering were taken.
    heed: u8,
    /// By tile: the lamp you would be at (one more than its number, or 0), and
    /// the item there.
    lamp_by: Vec<u8>,
    item_at: Vec<u8>,
    grounds: Vec<Vec<Option<Matter>>>,
    /// The one `base.map` is now.
    now: u16,
    /// The two blanks touch somewhere, so what they are made of matters even
    /// where it makes no difference to walking.
    touching: bool,
    wrote: HashMap<(u16, u8, Matter), u16>,
    ids: HashMap<Vec<Option<Matter>>, u16>,
    seen: HashSet<u64, Fast>,
    /// `Place::steps_to`, by ground, doors, whose feet, and where to.
    ways: HashMap<(u16, u8, u8, u8, u16), Rc<Vec<u16>>, Fast>,
}

/// One leg of a way through: what to do next.
#[derive(Clone, PartialEq, Debug)]
pub enum Leg {
    /// Go to each of these tiles in turn.
    Go(Vec<Step>),
    Write(usize, Word),
    /// Wake, write this page, and sleep again.
    Sleep(Page),
}

pub struct Found {
    pub legs: Vec<Leg>,
    pub looked_at: usize,
}

impl Solver {
    pub fn new(place: usize) -> Solver {
        let dream = maps::dream(place);
        let map = Map::read(dream);
        let items: Vec<usize> = (0..map.things.len())
            .filter(|&i| matches!(map.things[i].kind, Kind::Word(_) | Kind::Keepsake | Kind::Form))
            .collect();
        assert!(items.len() <= 8, "dream {place}: more than 8 things to take");
        assert!(map.w * map.h <= 4096 && map.its.len() <= 6, "dream {place}: too big for the solver");
        let home = map.home.unwrap_or(map.start);
        let page = dream.page;
        let mut lamp_by = vec![0; (map.w * map.h) as usize];
        let mut item_at = lamp_by.clone();
        for y in 0..map.h {
            for x in 0..map.w {
                let i = (y * map.w + x) as usize;
                let lamp = map.things.iter().find_map(|t| match t.kind {
                    Kind::Lamp(n) if beside((t.x, t.y), (x, y)) => Some(n + 1),
                    _ => None,
                });
                lamp_by[i] = lamp.unwrap_or(0);
                item_at[i] = items.iter().enumerate().filter(|(_, &k)| (map.things[k].x, map.things[k].y) == (x, y)).fold(0, |m, (b, _)| m | 1 << b);
            }
        }
        let touching = (0..map.h).any(|y| {
            (0..map.w).any(|x| {
                let next = [map.tile(x + 1, y), map.tile(x, y + 1)];
                match map.tile(x, y) {
                    Tile::Blank(n) => next.contains(&Tile::Blank(1 - n)),
                    _ => false,
                }
            })
        });
        let own = Word::Matter(page.a).bit() | Word::Matter(page.b).bit() | Word::Manner(page.it).bit();
        Solver {
            place,
            dream,
            owned: known_before(place) | own,
            // Two dreams have to be behind you, in whichever order.
            lucid: place >= 4,
            as_dreamt: false,
            shut: None,
            w: map.w,
            home,
            items,
            base: Place::new(map),
            grounds: Vec::new(),
            wrote: HashMap::new(),
            ids: HashMap::new(),
            now: DESK,
            touching,
            lamp_by,
            item_at,
            heed: 0,
            seen: HashSet::default(),
            ways: HashMap::default(),
        }
    }

    fn id(&self, t: (i32, i32)) -> u16 {
        (t.1 * self.w + t.0) as u16
    }
    fn tile(&self, i: u16) -> (i32, i32) {
        (i as i32 % self.w, i as i32 / self.w)
    }
    /// The ground as it is now, by number. Grounds that nobody could tell apart
    /// by walking on them, now or after any more writing, are one: there are
    /// 64 ways to fill two blanks, and only a few that differ.
    fn ground(&mut self) -> u16 {
        use Matter::*;
        let later = self.lucid && self.touching;
        let loud = self.place == 3;
        for m in self.base.map.made.iter_mut() {
            *m = match *m {
                Some(Smoke) => None,
                // It burns to bare floor, which is no different to walk on.
                Some(Paper) if !loud => None,
                // It melts, if embers come near it.
                Some(Snow) if !later => None,
                // One burns and one doesn't, and one burns things.
                Some(Bramble | Ember) if !later => Some(Glass),
                m => m,
            };
        }
        let i = self.number();
        self.now = i;
        i
    }
    /// A ground, with a word written on it.
    fn written(&mut self, ground: u16, blank: u8, m: Matter) -> u16 {
        if let Some(&g) = self.wrote.get(&(ground, blank, m)) {
            return g;
        }
        self.base.map.made.clone_from(&self.grounds[ground as usize]);
        self.base.map.make(blank, m);
        self.base.map.react();
        let g = self.ground();
        self.wrote.insert((ground, blank, m), g);
        g
    }
    fn number(&mut self) -> u16 {
        let made = &self.base.map.made;
        if let Some(&i) = self.ids.get(made) {
            return i;
        }
        let i = self.grounds.len() as u16;
        self.grounds.push(made.clone());
        self.ids.insert(made.clone(), i);
        i
    }
    fn words(&self, taken: u8) -> u16 {
        self.items.iter().enumerate().filter(|(i, _)| taken >> i & 1 != 0).fold(self.owned, |o, (_, &t)| {
            match self.base.map.things[t].kind {
                Kind::Word(w) => o | w.bit(),
                _ => o,
            }
        })
    }

    /// Make `self.base` be the dream as it is in a state.
    fn set(&mut self, s: &State) {
        if self.now != s.ground {
            self.base.map.made.clone_from(&self.grounds[s.ground as usize]);
            self.now = s.ground;
        }
        self.base.its = s.its as u32;
        self.doors(self.tile(s.you), self.tile(s.at));
    }
    fn doors(&mut self, you: (i32, i32), it: (i32, i32)) {
        self.base.doors = 0;
        for t in [you, it] {
            if let Tile::Plate(n) = self.base.map.tile(t.0, t.1) {
                if t == you || self.place != 6 {
                    self.base.doors |= 1 << n;
                }
            }
        }
    }

    /// Let it do all it is going to while you stand where you are.
    fn settle(&mut self, s: &mut State) {
        if self.place == 6 {
            return;
        }
        let you = self.tile(s.you);
        let mut at = self.tile(s.at);
        for _ in 0..400 {
            self.doors(you, at);
            let feet = if s.it == Manner::Leads { Feet::Leading } else { Feet::Its };
            let next = self.base.downwind(feet, at.0, at.1).or_else(|| {
                let (p, ways) = (&self.base, &mut self.ways);
                It::wants(s.it, p, at, you, |who, to| {
                    let key = (s.ground, p.doors, s.its, who as u8, (to.1 * p.map.w + to.0) as u16);
                    ways.entry(key).or_insert_with(|| p.steps_to(who, to).into()).clone()
                })
            });
            let Some(n) = next else { break };
            at = (n.x, n.y);
            if let Some(i) = self.base.map.its.iter().position(|&d| d == at) {
                self.base.its |= 1 << i;
                s.its = self.base.its as u8;
            }
        }
        s.at = self.id(at);
        self.doors(you, at);
    }

    /// Where you have just come to: lamps, and things to pick up.
    fn arrive(&self, s: &mut State) {
        let at = s.you as usize;
        if self.lamp_by[at] > 0 {
            s.lamp = self.lamp_by[at];
        }
        s.taken |= self.item_at[at] & self.heed;
    }
    /// Only words that would be new are worth heeding, and what is wanted.
    fn want(&mut self, item: Option<usize>) {
        self.heed = 0;
        for (b, &i) in self.items.iter().enumerate() {
            let new = matches!(self.base.map.things[i].kind, Kind::Word(w) if self.owned & w.bit() == 0);
            if new || item == Some(b) {
                self.heed |= 1 << b;
            }
        }
    }
    /// The words for what it does that are worth trying: some come to the
    /// same thing, as far as getting anywhere goes.
    fn manners(&self, owned: u16) -> Vec<Manner> {
        let mut out: Vec<Manner> = Vec::new();
        for m in Manner::ALL.into_iter().filter(|m| owned & Word::Manner(*m).bit() != 0) {
            let same = |o: &Manner| match self.place {
                6 => meets_at_the_top(*o) == meets_at_the_top(m),
                _ => o.hunts() && m.hunts(),
            };
            if m == self.dream.page.it || !out.iter().chain([&self.dream.page.it]).any(same) {
                out.push(m);
            }
        }
        out
    }

    fn ends(&mut self, s: &State) -> bool {
        if s.ground == DESK {
            return false;
        }
        self.set(s);
        meeting(self.place, &self.base, s.it, self.tile(s.you), self.tile(s.at))
    }

    fn sleep(&mut self, lamp: u8, taken: u8, page: Page) -> State {
        self.now = DESK;
        let m = &mut self.base.map;
        m.make(0, page.a);
        m.make(1, page.b);
        m.react();
        let ground = self.ground();
        let you = self.base.map.lamp((lamp > 0).then(|| lamp - 1));
        let mut s = State { ground, it: page.it, lamp, taken, its: 0, you: self.id(you), at: self.id(self.home) };
        self.arrive(&mut s);
        s.lamp = lamp;
        self.set(&s);
        self.settle(&mut s);
        s
    }

    fn next(&mut self, s: State, out: &mut Vec<(State, Did, u32)>) {
        out.clear();
        if s.ground == DESK {
            let owned = self.words(s.taken);
            let first = self.dream.page;
            let has = |w: Word| owned & w.bit() != 0;
            for a in Matter::ALL.into_iter().filter(|&m| has(Word::Matter(m))) {
                for b in Matter::ALL.into_iter().filter(|&m| has(Word::Matter(m))) {
                    for it in self.manners(owned) {
                        if self.dream.inked && it != first.it {
                            continue;
                        }
                        let page = Page { a, b, it };
                        let n = (a != first.a) as u32 + (b != first.b) as u32 + (it != first.it) as u32;
                        if self.as_dreamt && n > 0 {
                            continue;
                        }
                        out.push((self.sleep(s.lamp, s.taken, page), Did::Slept(page), 1 + n * WRITE));
                    }
                }
            }
            return;
        }
        self.set(&s);
        let you = self.tile(s.you);
        for st in self.base.steps(Feet::You, you.0, you.1) {
            if self.shut == Some((st.x, st.y)) || self.too_loud(&s, (st.x, st.y)) {
                continue;
            }
            self.set(&s);
            let mut n = State { you: self.id((st.x, st.y)), ..s };
            if s.it == Manner::Copies && self.place != 6 {
                let (dx, dy) = (you.0 - st.x, you.1 - st.y);
                for _ in 0..dx.abs().max(dy.abs()) {
                    let at = self.tile(n.at);
                    self.doors((st.x, st.y), at);
                    let to = (at.0 + dx.signum(), at.1 + dy.signum());
                    if self.base.holds(Feet::Its, to.0, to.1) {
                        n.at = self.id(to);
                    }
                    self.settle(&mut n);
                }
            } else {
                self.settle(&mut n);
            }
            self.arrive(&mut n);
            out.push((n, Did::Walked(st.how), 1));
        }
        self.set(&s);
        // By a lamp, not going past one on the wind.
        let by = self.lamp_by[s.you as usize] > 0;
        if self.lucid && !self.as_dreamt && by && self.base.downwind(Feet::You, you.0, you.1).is_none() {
            let owned = self.words(s.taken);
            for w in self.manners(owned) {
                if self.dream.inked || w == s.it {
                    continue;
                }
                let mut n = State { it: w, ..s };
                if w.hunts() {
                    n.at = self.id(self.home);
                }
                self.set(&n);
                self.settle(&mut n);
                out.push((n, Did::Wrote(2, Word::Manner(w)), WRITE));
            }
            for blank in 0..2 {
                for m in Matter::ALL.into_iter().filter(|m| owned & Word::Matter(*m).bit() != 0) {
                    let ground = self.written(s.ground, blank as u8, m);
                    let mut n = State { ground, ..s };
                    self.set(&n);
                    let it = (self.place != 6).then(|| self.tile(s.at));
                    if refuses(&self.base, you, it).is_some() {
                        continue;
                    }
                    self.settle(&mut n);
                    out.push((n, Did::Wrote(blank, Word::Matter(m)), WRITE));
                }
            }
        }
        // Where one can write by lamps, waking is tried a night at a time: see
        // `search`.
        if !self.lucid {
            out.push((self.awake(s.lamp, s.taken), Did::Woke, WAKE));
        }
    }

    fn awake(&self, lamp: u8, taken: u8) -> State {
        State { ground: DESK, it: self.dream.page.it, lamp, taken, its: 0, you: 0, at: 0 }
    }

    /// STACKS: paper, where she would hear it.
    fn too_loud(&self, s: &State, t: (i32, i32)) -> bool {
        let far = ((t.0 - self.home.0) as f32).hypot((t.1 - self.home.1) as f32) * TS;
        self.place == 3 && s.it == Manner::Listens && far <= HEARD_ON_PAPER && self.base.made_of(t.0, t.1, Matter::Paper)
    }

    /// Look for a state that is `done`. When one can write by lamps, a night is
    /// searched to its end before waking is thought of; then the next night is
    /// started from each lamp that was come to in it. That keeps which lamp
    /// was last out of what has to be remembered.
    fn search(&mut self, from: State, mut done: impl FnMut(&mut Solver, &State) -> bool) -> Option<Found> {
        let mut nights = vec![(from, Vec::new())];
        let mut begun: HashSet<(u8, u8)> = HashSet::new();
        let mut looked_at = 0;
        let mut i = 0;
        while i < nights.len() {
            let (from, before) = nights[i].clone();
            i += 1;
            let mut lamps = Vec::new();
            let found = self.night(from, &mut done, &mut lamps);
            looked_at += self.seen.len();
            if let Some(legs) = found {
                return Some(Found { legs: [before, legs].concat(), looked_at });
            }
            for (lamp, taken, legs) in lamps {
                if self.lucid && !self.as_dreamt && begun.insert((lamp, taken)) {
                    nights.push((self.awake(lamp, taken), [before.clone(), legs].concat()));
                }
            }
        }
        None
    }

    /// Search outward from a state, cheapest first. Leaves the lamps it came
    /// to, with what had been taken by then and the way there.
    fn night(
        &mut self,
        from: State,
        done: &mut impl FnMut(&mut Solver, &State) -> bool,
        lamps: &mut Vec<(u8, u8, Vec<Leg>)>,
    ) -> Option<Vec<Leg>> {
        let by_lamp = !self.lucid;
        self.seen.clear();
        let mut lit: HashSet<(u8, u8)> = HashSet::new();
        let mut all: Vec<(State, u32, Did)> = vec![(from, 0, Did::Began)];
        // Everything at cost n is in line n.
        let mut lines: Vec<Vec<u32>> = vec![vec![0]];
        // Every state could wake; the desk only needs to be put down once.
        let mut woke: HashSet<u64, Fast> = HashSet::default();
        let mut out = Vec::new();
        let mut n = 0;
        while n < lines.len() {
            let mut k = 0;
            while k < lines[n].len() {
                let i = lines[n][k];
                k += 1;
                let s = all[i as usize].0;
                if !self.seen.insert(s.key(by_lamp)) {
                    continue;
                }
                if done(self, &s) {
                    return Some(self.legs(&all, i));
                }
                if self.lucid && s.lamp > 0 && s.ground != DESK && lit.insert((s.lamp, s.taken)) {
                    lamps.push((s.lamp, s.taken, self.legs(&all, i)));
                }
                assert!(self.seen.len() < 60_000_000, "dream {}: too much to search; fewer lamps or a smaller map", self.place);
                self.next(s, &mut out);
                for &(t, did, cost) in &out {
                    if self.seen.contains(&t.key(by_lamp)) || did == Did::Woke && !woke.insert(t.key(true)) {
                        continue;
                    }
                    let at = n + cost as usize;
                    if lines.len() <= at {
                        lines.resize(at + 1, Vec::new());
                    }
                    lines[at].push(all.len() as u32);
                    all.push((t, i, did));
                }
            }
            lines[n] = Vec::new();
            n += 1;
        }
        None
    }

    fn legs(&self, all: &[(State, u32, Did)], end: u32) -> Vec<Leg> {
        let mut back = vec![];
        let mut i = end;
        while !matches!(all[i as usize].2, Did::Began) {
            back.push(all[i as usize]);
            i = all[i as usize].1;
        }
        let mut legs: Vec<Leg> = Vec::new();
        for &(s, _, did) in back.iter().rev() {
            match did {
                Did::Walked(how) => {
                    let (x, y) = self.tile(s.you);
                    if !matches!(legs.last(), Some(Leg::Go(_))) {
                        legs.push(Leg::Go(Vec::new()));
                    }
                    let Some(Leg::Go(v)) = legs.last_mut() else { unreachable!() };
                    v.push(Step { x, y, how });
                }
                Did::Wrote(b, w) => legs.push(Leg::Write(b, w)),
                Did::Slept(p) => legs.push(Leg::Sleep(p)),
                Did::Woke | Did::Began => {}
            }
        }
        legs
    }

    fn first(&mut self) -> State {
        let page = self.dream.page;
        self.sleep(0, 0, page)
    }

    /// The shortest way to the end of the dream.
    pub fn solve(&mut self) -> Option<Found> {
        self.want(None);
        let from = self.first();
        self.search(from, |v, s| v.ends(s))
    }
    /// The shortest way to `map.things[i]`.
    pub fn fetch(&mut self, i: usize) -> Option<Found> {
        let bit = self.items.iter().position(|&k| k == i).expect("not a thing to take");
        self.want(Some(bit));
        let from = self.first();
        self.search(from, |_, s| s.taken >> bit & 1 != 0)
    }
    /// The same, starting some way into it: at a lamp, with some things
    /// already taken. This is for the bot, when it has been woken.
    pub fn solve_from(&mut self, lamp: Option<u8>, taken: u32, want: Option<usize>) -> Option<Found> {
        let bits = self.items.iter().enumerate().fold(0, |m, (b, &i)| m | (taken >> i as u32 & 1) << b) as u8;
        let from = State { ground: DESK, it: self.dream.page.it, lamp: lamp.map_or(0, |l| l + 1), taken: bits, its: 0, you: 0, at: 0 };
        let bit = want.map(|w| self.items.iter().position(|&k| k == w).unwrap());
        self.want(bit);
        self.search(from, |v, s| match bit {
            Some(b) => s.taken >> b & 1 != 0,
            None => v.ends(s),
        })
    }
    /// For the bot, which knows what it has.
    pub fn own(&mut self, words: u16) {
        self.owned |= words;
    }
    pub fn lucid(&mut self, yes: bool) {
        self.lucid = yes;
    }

    // ---------------------------------------------------------- in plain words

    fn name(&self, t: (i32, i32)) -> Option<String> {
        let m = &self.base.map;
        m.things
            .iter()
            .find(|k| (k.x, k.y) == t)
            .map(|k| match k.kind {
                Kind::Lamp(n) => format!("lamp {n}"),
                Kind::Word(w) => format!("the word {}", w.name()),
                Kind::Sign(n) => format!("sign {n}"),
                Kind::Keepsake => "the keepsake".into(),
                Kind::Form => "the form".into(),
                Kind::End => "E".into(),
            })
            .or(match m.tile(t.0, t.1) {
                Tile::Plate(n) => Some(format!("plate {}", n + 1)),
                Tile::Door(n) => Some(format!("door {}", n + 5)),
                Tile::ItsDoor => Some("door H".into()),
                _ => (m.home == Some(t)).then(|| "P".into()),
            })
    }

    pub fn tell(&self, legs: &[Leg]) -> String {
        let mut out = String::new();
        let page = |p: &Page| format!("a = {}, b = {}, it {}", p.a.name(), p.b.name(), p.it.name());
        out += &format!("  as dreamt: {}\n", page(&self.dream.page));
        for leg in legs {
            match leg {
                Leg::Go(steps) => {
                    out += &format!("  walk {} tiles", steps.len());
                    let mut last = String::new();
                    for (i, s) in steps.iter().enumerate() {
                        let flew = if s.how == How::Flown { Some("a drop".into()) } else { None };
                        let end = i + 1 == steps.len();
                        if let Some(n) = flew.or_else(|| self.name((s.x, s.y))).or(end.then(|| "a spot".into())).filter(|n| *n != last) {
                            out += &format!("{} {n} ({},{})", if last.is_empty() { ":" } else { "," }, s.x, s.y);
                            last = n;
                        }
                    }
                    out += "\n";
                }
                Leg::Write(b, w) => out += &format!("  at that lamp, write {} in {}\n", w.name(), ["a", "b", "it"][*b]),
                Leg::Sleep(p) => out += &format!("  wake; at the desk write: {}\n", page(p)),
            }
        }
        out
    }

    /// The map, with the last walk marked on it in `*`.
    fn picture(&self, marks: &HashSet<(i32, i32)>, with: char) -> String {
        let mut out = String::new();
        for (y, row) in self.dream.rows.iter().enumerate() {
            out += "    ";
            for (x, c) in row.chars().enumerate() {
                let plain = matches!(c, '.' | 'a' | 'b' | '%' | ':');
                out.push(if plain && marks.contains(&(x as i32, y as i32)) { with } else { c });
            }
            out.push('\n');
        }
        out
    }

    /// Everywhere that can be got to at all, for when it can't be finished.
    fn reach(&mut self) -> HashSet<(i32, i32)> {
        self.want(None);
        let mut been = HashSet::new();
        let from = self.first();
        self.search(from, |v, s| {
            if s.ground != DESK {
                been.insert(v.tile(s.you));
            }
            false
        });
        been
    }
}

/// Everything there is to say about a dream: what is wrong with it, and how
/// it is got through.
pub fn check(place: usize) -> (Vec<String>, String) {
    let mut wrong = Vec::new();
    let mut tell = String::new();
    let mut v = Solver::new(place);
    tell += &format!("DREAM {place}, {}\n", crate::script::PLACES[place]);
    let words: Vec<&str> = Matter::ALL
        .iter()
        .map(|&m| Word::Matter(m))
        .chain(Manner::ALL.iter().map(|&m| Word::Manner(m)))
        .filter(|w| v.owned & w.bit() != 0)
        .map(|w| w.name())
        .collect();
    tell += &format!("  you come with {}{}\n", words.join(" "), if v.lucid { ", and can write at lamps" } else { "" });
    for (what, there) in [("P", v.base.map.home.is_some()), ("k", v.base.map.things.iter().any(|t| t.kind == Kind::Keepsake))] {
        if !there {
            wrong.push(format!("there is no {what} on the map"));
        }
    }
    if matches!(place, 3 | 6) && v.base.map.end().is_none() {
        wrong.push("this dream ends at an E, and there is none".into());
    }

    // It can be finished.
    match v.solve() {
        Some(f) => {
            tell += &format!("  shortest way ({} states looked at):\n{}", f.looked_at, v.tell(&f.legs));
            if let Some(Leg::Go(last)) = f.legs.iter().rev().find(|l| matches!(l, Leg::Go(_))) {
                tell += &v.picture(&last.iter().map(|s| (s.x, s.y)).collect(), '*');
            }
        }
        None => {
            let been = v.reach();
            let m = &v.base.map;
            let mut missed: Vec<String> = m
                .things
                .iter()
                .filter(|t| !been.contains(&(t.x, t.y)))
                .filter_map(|t| v.name((t.x, t.y)))
                .collect();
            for n in 0..4u8 {
                let at: Vec<_> = (0..m.h).flat_map(|y| (0..m.w).map(move |x| (x, y))).filter(|&(x, y)| m.tile(x, y) == Tile::Plate(n)).collect();
                if !at.is_empty() && !at.iter().any(|t| been.contains(t)) {
                    missed.push(format!("plate {}", n + 1));
                }
            }
            wrong.push(format!(
                "it can't be finished, whatever is written. You can never get to: {}. Everywhere you can get to is marked ,\n{}",
                if missed.is_empty() { "(everything can be reached, so it must be what it does that is in the way: can you ever be beside it, in a manner that doesn't hunt?)".into() } else { missed.join(", ") },
                v.picture(&been, ',')
            ));
            return (wrong, tell);
        }
    }

    let clock = std::time::Instant::now();
    let slow = |what: &str| {
        if std::env::var("TIMES").is_ok() {
            println!("  {what} by {:.1} s", clock.elapsed().as_secs_f32());
        }
    };
    // Not as it was dreamt.
    v.as_dreamt = true;
    if let Some(f) = v.solve() {
        wrong.push(format!("it can be finished as it was dreamt, without writing anything:\n{}", v.tell(&f.legs)));
    }
    v.as_dreamt = false;

    slow("as dreamt");
    // From every lamp you could have got to, with only what you must have
    // taken by then.
    let lamps = v.base.map.things.iter().filter(|t| matches!(t.kind, Kind::Lamp(_))).count() as u8;
    v.want(None);
    for l in 1..=lamps {
        let mut bad: Vec<u8> = Vec::new();
        for taken in 0..1u16 << v.items.len() {
            let taken = taken as u8;
            if taken & !v.heed != 0 {
                continue;
            }
            // More words never hurt.
            if taken != 0 && !bad.iter().any(|b| b & taken == *b) {
                continue;
            }
            let from = State { ground: DESK, it: v.dream.page.it, lamp: l, taken, its: 0, you: 0, at: 0 };
            if v.search(from, |v, s| v.ends(s)).is_none() {
                bad.push(taken);
            } else if taken == 0 {
                break;
            }
        }
        if !bad.is_empty() {
            let from = v.first();
            if let Some(f) = v.search(from, |_, s| s.lamp == l && bad.contains(&s.taken)) {
                wrong.push(format!(
                    "you can get stuck: at lamp {} without enough words, waking and writing doesn't help. It happens like this:\n{}",
                    l - 1,
                    v.tell(&f.legs)
                ));
            }
        }
    }

    slow("lamps");
    // What is lying about in it.
    for i in v.items.clone() {
        let t = v.base.map.things[i];
        let name = v.name((t.x, t.y)).unwrap();
        slow(&name);
        match v.fetch(i) {
            Some(f) => {
                if t.kind == Kind::Keepsake {
                    tell += &format!("  the keepsake:\n{}", v.tell(&f.legs));
                }
            }
            None => wrong.push(format!("{name} at ({},{}) can't be got", t.x, t.y)),
        }
        // Proving a word is needed means looking everywhere, so only on request.
        if matches!(t.kind, Kind::Word(_)) && std::env::var("NEEDED").is_err() {
            continue;
        }
        v.shut = Some((t.x, t.y));
        let needed = v.solve().is_none();
        v.shut = None;
        if needed && t.kind == Kind::Keepsake {
            wrong.push("the keepsake is in the only way through: it is meant to be out of the way".into());
        }
        if t.kind == Kind::Form && !needed {
            wrong.push("the form can be missed: it should be in the only way to E".into());
        }
        if let Kind::Word(_) = t.kind {
            tell += &format!("  {name} is {}\n", if needed { "needed" } else { "not needed" });
        }
    }

    // Slept on, it must open.
    let mut p = Place::new(Map::read(v.dream));
    p.map.shift();
    let to = if matches!(place, 3 | 6) { p.map.end() } else { p.map.home };
    if let Some(to) = to {
        for l in std::iter::once(None).chain((0..lamps).map(Some)) {
            if p.way(Feet::You, p.map.lamp(l), to).is_none() {
                wrong.push(format!("slept on (both blanks, the drops and the doors bare floor), there is still no way from {} to where it ends", l.map_or("S".into(), |l| format!("lamp {l}"))));
            }
        }
    }
    (wrong, tell)
}

/// Each dream can be got through: see the top of this file.
#[test]
fn solver_report() {
    let which: Vec<usize> = match std::env::var("DREAM") {
        Ok(d) => vec![d.parse().expect("DREAM should be 1 to 6")],
        Err(_) => (1..=6).collect(),
    };
    let checks: Vec<_> = which
        .into_iter()
        .map(|d| {
            std::thread::spawn(move || {
                let t = std::time::Instant::now();
                let (wrong, tell) = check(d);
                let end = if wrong.is_empty() { "nothing wrong" } else { "needs work" };
                let bad: String = wrong.iter().map(|w| format!("  WRONG: {w}\n")).collect();
                println!("\n{tell}{bad}  {end} ({:.1} s)", t.elapsed().as_secs_f32());
                wrong.into_iter().map(|w| format!("dream {d}: {w}")).collect::<Vec<_>>()
            })
        })
        .collect();
    let wrong: Vec<String> = checks.into_iter().flat_map(|c| c.join().unwrap()).collect();
    assert!(wrong.is_empty(), "\n{}", wrong.join("\n"));
}
