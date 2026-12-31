//! What a run remembers of the places it has been to: whoever is dead there
//! stays dead, and what is taken stays taken. Each place is made again from
//! its seed when one comes back, so what was dug and broken there is whole.

use crate::atlas::{self, *};
use crate::run::*;
use crate::stalls::*;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Chart {
    pub land: u8,
    pub depth: u32,
    /// Its waystone is lit, and one can go there from any other.
    pub lit: bool,
    /// Whoever kept the way down is dead.
    pub open: bool,
    /// The spring is drunk, and the draught at the waystone.
    pub drunk: bool,
    pub draught: bool,
    /// Chests, stalls and what lay about: a bit for each that is used up.
    pub chests: u32,
    pub stalls: u32,
    pub loot: u64,
    /// And for each of those who lived there at first and don't any more.
    pub gone: [u32; GONE],
}

/// So many times 32 are remembered.
pub const GONE: usize = 5;

/// How one comes to a place.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub enum Came {
    /// To where it begins: out of the sky, down here.
    #[default]
    Down,
    /// By waystone.
    Stone,
    /// On foot, over the border to the west or to the east, at some `z`.
    West(u32),
    East(u32),
}

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Realm {
    pub charts: Vec<Chart>,
    pub came: Came,
}

impl Realm {
    pub fn find(&self, land: usize, depth: u32) -> Option<&Chart> {
        self.charts.iter().find(|c| c.land as usize == land && c.depth == depth)
    }

    /// Notes a place, in place of what was noted before.
    pub fn note(&mut self, c: Chart) {
        self.charts.retain(|o| (o.land, o.depth) != (c.land, c.depth));
        self.charts.push(c);
        // From west to east, and down each.
        self.charts.sort_by_key(|c| (c.land, c.depth));
    }

    /// The places one can go to by waystone. There is always a way home.
    pub fn lit(&self) -> Vec<(usize, u32)> {
        let mut all: Vec<(usize, u32)> = self.charts.iter().filter(|c| c.lit).map(|c| (c.land as usize, c.depth)).collect();
        if !all.contains(&(HOME, 0)) {
            all.push((HOME, 0));
            all.sort();
        }
        all
    }
}

fn bit(k: usize, of: u32) -> bool {
    k < 32 && of >> k & 1 != 0
}

impl Run {
    /// What there is to remember of this place.
    pub fn chart(&self) -> Chart {
        let mut c = Chart { land: number(self.seed) as u8, depth: self.depth, lit: self.lit, open: !self.sealed, drunk: self.drunk, draught: self.draught, ..Chart::default() };
        for (k, _) in self.chests.iter().enumerate().take(32).filter(|c| c.1 .1) {
            c.chests |= 1 << k;
        }
        for (k, _) in self.stalls.iter().enumerate().take(32).filter(|s| s.1.used) {
            c.stalls |= 1 << k;
        }
        for k in 0..self.layer.loot.len().min(64) {
            if !self.drops.iter().any(|d| d.nr == k as u32 + 1) {
                c.loot |= 1 << k;
            }
        }
        for id in 1..self.first_id.min(GONE as u32 * 32) {
            if !self.foes.iter().chain(&self.fresh).any(|f| f.id == id && f.hp > 0.0) {
                c.gone[id as usize / 32] |= 1 << (id % 32);
            }
        }
        c
    }

    /// Off to somewhere else: what is here is noted.
    pub fn leave(&mut self) {
        let c = self.chart();
        self.hero.realm.note(c);
    }

    /// Takes away what was gone already when one was last here.
    pub(crate) fn remember(&mut self) {
        let here = number(self.seed);
        let Some(c) = self.hero.realm.find(here, self.depth).cloned() else {
            self.lit = self.depth == 0 && here == HOME;
            return;
        };
        (self.lit, self.drunk, self.draught) = (c.lit, c.drunk, c.draught);
        self.chests.iter_mut().enumerate().for_each(|(k, o)| o.1 = bit(k, c.chests));
        self.stalls.iter_mut().enumerate().for_each(|(k, s)| s.used = bit(k, c.stalls));
        self.drops.retain(|d| d.nr == 0 || d.nr > 64 || c.loot >> (d.nr - 1) & 1 == 0);
        self.foes.retain(|f| f.id as usize >= GONE * 32 || !bit(f.id as usize % 32, c.gone[f.id as usize / 32]));
        if c.open && self.sealed {
            self.foes.retain(|f| !f.kind.boss());
            self.unseal();
        }
    }

    /// What a draught costs at this waystone, or why there is none.
    pub fn draught_price(&self) -> Result<u32, &'static str> {
        let price = self.cost(DRAUGHT.0);
        if self.draught {
            Err("THERE IS NO SECOND DRAUGHT HERE")
        } else if self.hero.hp >= self.hero.most() {
            Err("YOU NEED NO DRAUGHT")
        } else if self.hero.gold < price {
            Err("YOU CAN'T PAY FOR A DRAUGHT")
        } else {
            Ok(price)
        }
    }

    pub fn buy_draught(&mut self) -> bool {
        let Ok(price) = self.draught_price() else { return false };
        self.hero.gold -= price;
        self.draught = true;
        self.heal(DRAUGHT.1);
        true
    }

    /// Lays a hand on the waystone.
    pub(crate) fn touch_stone(&mut self) {
        if !self.lit {
            self.lit = true;
            self.cue(Cue::Say("THE WAYSTONE WAKES"));
        }
        self.cue(Cue::Stone);
    }

    /// Whether this is under the open sky.
    pub fn above(&self) -> bool {
        self.depth == 0
    }

    pub fn title(&self) -> String {
        atlas::title(self.depth, self.seed)
    }
}
