//! Cards to choose from, the places that offer them, and what lies about to be
//! picked up.

use crate::arms::*;
use crate::cells::Grid;
use crate::maths::*;
use crate::relics::{Relic, DRAWN};
use crate::run::*;
use crate::site::DT;

/// What somebody or something leaves behind.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loot {
    Heart,
    /// Something to eat, from what one has hunted.
    Morsel,
    /// What someone in the village lost.
    Keepsake,
    Coins(u32),
    Tool(Tool),
    Mod(Mod),
}

pub struct Drop {
    pub p: V3,
    pub v: V3,
    pub age: u32,
    pub what: Loot,
    /// It has been there all along, and stays.
    pub lies: bool,
    /// Its number among what was there from the start, from 1 on.
    pub nr: u32,
}

/// Something fixed that has cards on offer.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum StallKind {
    /// One mod of three for the weapon.
    Armory,
    /// A boon, for blood.
    Altar,
    /// Goods for coins.
    Shop,
    /// One tool of three.
    Cache,
    /// Three waves of foes, and then one relic of three.
    Trial,
    /// Leads to every other one that is lit.
    Waystone,
}

pub const STALLS: [StallKind; 6] = [StallKind::Armory, StallKind::Altar, StallKind::Shop, StallKind::Cache, StallKind::Trial, StallKind::Waystone];

impl StallKind {
    /// What it is, and what one does with it.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            StallKind::Armory => ("ARMORY", "CHOOSE A MOD"),
            StallKind::Altar => ("BLOOD ALTAR", "MAKE A BARGAIN"),
            StallKind::Shop => ("PEDLAR", "SEE THE GOODS"),
            StallKind::Cache => ("TOOL CACHE", "CHOOSE A TOOL"),
            StallKind::Trial => ("TRIAL", "SHUT THE DOORS AND FIGHT FOR A RELIC"),
            StallKind::Waystone => ("WAYSTONE", "TRAVEL, OR DRINK"),
        }
    }
    pub fn rgb(self) -> u32 {
        match self {
            StallKind::Armory => 0x90C8FF,
            StallKind::Altar => 0xFF5048,
            StallKind::Shop => 0xFFD060,
            StallKind::Cache => 0x90E090,
            StallKind::Trial => 0xC8A0FF,
            StallKind::Waystone => 0x80F0E0,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Stall {
    pub kind: StallKind,
    pub p: V3,
    pub used: bool,
    /// What it has, once looked at.
    pub offer: Option<Pick>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Card {
    Boon(Boon),
    Mod(Mod),
    Tool(Tool),
    Relic(Relic),
    /// Heals `DRAUGHT.1`.
    Draught,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Price {
    Free,
    Gold(u32),
    /// Health now, and health for good.
    Blood(u32),
    Vigor(u32),
    /// Foes hit 15% harder from here on.
    Curse,
}

/// Where the cards come from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// A boon that is owed.
    Boon,
    Stall(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pick {
    pub why: Why,
    pub cards: [Option<Card>; 3],
    pub prices: [Price; 3],
}

/// The price of a draught on the first layer, and what it heals.
pub const DRAUGHT: (u32, f32) = (30, 40.0);
/// The share of all health that an altar takes, or how much of it for good.
const BLOOD: f32 = 0.3;
const PIETY: u32 = 14;
/// What a mod costs on the first layer, by rarity.
const MOD_PRICE: [u32; 3] = [50, 70, 95];
/// Prices go up by this share of themselves for each layer down.
const PRICES: f32 = 0.22;
/// How much harder foes hit for each bargain of that kind.
pub const CURSE: f32 = 0.15;

impl Run {
    /// What something costs this far down.
    pub fn cost(&self, base: u32) -> u32 {
        (base as f32 * (1.0 + PRICES * (self.strong - 1) as f32)).round() as u32
    }

    /// Picks a rarity: rarer with luck, and never under `least`.
    fn rarity(&mut self, least: Rarity) -> Rarity {
        let r = self.rng.int(0, 100) - worth::LUCK.0 * self.hero.has(Boon::Luck);
        let got = if r < worth::EPIC { Rarity::Epic } else if r < 38 { Rarity::Rare } else { Rarity::Common };
        got.max(least)
    }

    /// One thing out of a list, of about the rarity that comes up.
    fn draw<T: Copy>(&mut self, pool: &mut Vec<T>, least: Rarity, of: impl Fn(T) -> Rarity) -> Option<T> {
        let want = self.rarity(least);
        // Nothing left of that kind: the next best, then whatever there is.
        for r in [want, Rarity::Rare, Rarity::Common, Rarity::Epic] {
            let those: Vec<usize> = (0..pool.len()).filter(|&i| of(pool[i]) == r).collect();
            if !those.is_empty() {
                return Some(pool.remove(self.rng.pick(&those)));
            }
        }
        None
    }

    fn boon_pool(&self) -> Vec<Boon> {
        BOONS.iter().copied().filter(|b| self.hero.boons[*b as usize] < b.rank().1).collect()
    }
    fn mod_pool(&self) -> Vec<Mod> {
        MODS.iter().copied().filter(|m| self.hero.mods[*m as usize] < MOD_MAX).collect()
    }

    /// A mod that still fits, of at least some rarity.
    pub fn some_mod(&mut self, least: Rarity) -> Option<Mod> {
        let mut pool = self.mod_pool();
        self.draw(&mut pool, least, Mod::rarity)
    }

    /// A tool that suits: no second grapple.
    pub fn some_tool(&mut self, but: &[Option<Card>]) -> Tool {
        let has = self.hero.tools.iter().any(|t| t.0 == Tool::Grapple);
        let pool: Vec<Tool> = TOOLS.iter().copied().filter(|t| !but.contains(&Some(Card::Tool(*t))) && !(*t == Tool::Grapple && has)).collect();
        self.rng.pick(&pool)
    }

    /// Three boons to choose from. The same three wait if one walks away.
    pub fn deal(&mut self) {
        let cards = match self.owed {
            Some(c) => c,
            None => {
                let mut pool = self.boon_pool();
                std::array::from_fn(|_| self.draw(&mut pool, Rarity::Common, |b| b.rank().0).map(Card::Boon))
            }
        };
        if cards == [None; 3] {
            // Out of boons altogether.
            self.hero.owed = 0;
            return;
        }
        self.owed = Some(cards);
        self.cards = Some(Pick { why: Why::Boon, cards, prices: [Price::Free; 3] });
    }

    pub fn can_pay(&self, p: Price) -> bool {
        let h = &self.hero;
        match p {
            Price::Free | Price::Curse => true,
            Price::Gold(n) => h.gold >= n,
            Price::Blood(n) => h.hp > n as f32,
            Price::Vigor(n) => h.most() > n as f32 + 20.0,
        }
    }

    fn pay(&mut self, p: Price) {
        let h = &mut self.hero;
        match p {
            Price::Free => {}
            Price::Gold(n) => h.gold -= n,
            Price::Blood(n) => h.hp -= n as f32,
            Price::Vigor(n) => {
                h.dues += n as f32;
                h.hp = h.hp.min(h.most());
            }
            Price::Curse => h.curses += 1,
        }
    }

    /// Takes a card, if it is there and can be paid for.
    pub fn choose(&mut self, i: usize) -> bool {
        let Some(mut pick) = self.cards else { return false };
        let Some(card) = pick.cards.get(i).copied().flatten() else { return false };
        if !self.can_pay(pick.prices[i]) || card == Card::Draught && self.hero.hp >= self.hero.most() {
            self.cue(Cue::Not);
            return false;
        }
        self.pay(pick.prices[i]);
        self.arm.quiet = 12;
        match card {
            Card::Boon(b) => {
                let n = &mut self.hero.boons[b as usize];
                *n = (*n + 1).min(b.rank().1);
                if b == Boon::Vigor {
                    self.hero.hp += worth::VIGOR;
                }
                self.cue(Cue::Got(b.text().0));
            }
            Card::Mod(m) => self.fit(m),
            Card::Tool(t) => self.give(t),
            Card::Relic(r) => self.bestow(r),
            Card::Draught => self.heal(DRAUGHT.1),
        }
        self.cards = None;
        match pick.why {
            Why::Boon => {
                self.hero.owed = self.hero.owed.saturating_sub(1);
                self.owed = None;
                if self.hero.owed > 0 {
                    self.deal();
                }
            }
            Why::Stall(s) if self.stalls[s].kind == StallKind::Shop => {
                // A shop stays open until it is sold out.
                pick.cards[i] = None;
                self.stalls[s].offer = Some(pick);
                if pick.cards == [None; 3] { self.stalls[s].used = true } else { self.cards = Some(pick) }
            }
            Why::Stall(s) => self.stalls[s].used = true,
        }
        true
    }

    /// Fits a mod to the weapon.
    pub fn fit(&mut self, m: Mod) {
        let n = &mut self.hero.mods[m as usize];
        *n = (*n + 1).min(MOD_MAX);
        self.cue(Cue::Got(m.text().0));
    }

    /// Hands over the usual bundle of a tool.
    pub fn give(&mut self, t: Tool) {
        self.hero.give(t);
        self.cue(Cue::Got(t.text().0));
    }

    /// Looks at what a stall has.
    pub fn browse(&mut self, s: usize) {
        if let Some(p) = self.stalls[s].offer {
            self.cards = Some(p);
            return;
        }
        if self.stalls[s].kind == StallKind::Waystone {
            return self.touch_stone();
        }
        if self.stalls[s].kind == StallKind::Trial {
            return self.begin_trial(s);
        }
        let gold = |n: u32| Price::Gold(n);
        let mut mods = self.mod_pool();
        let (cards, prices) = match self.stalls[s].kind {
            StallKind::Armory => (std::array::from_fn(|_| self.draw(&mut mods, Rarity::Common, Mod::rarity).map(Card::Mod)), [Price::Free; 3]),
            StallKind::Cache => {
                let mut cards = [None; 3];
                for i in 0..3 {
                    cards[i] = Some(Card::Tool(self.some_tool(&cards)));
                }
                (cards, [Price::Free; 3])
            }
            StallKind::Trial | StallKind::Waystone => return,
            StallKind::Altar => {
                let mut boons = self.boon_pool();
                let of = |b: Boon| b.rank().0;
                let cards = [
                    self.draw(&mut boons, Rarity::Rare, of).map(Card::Boon),
                    self.draw(&mut boons, Rarity::Epic, of).map(Card::Boon),
                    self.draw(&mut mods, Rarity::Rare, Mod::rarity).map(Card::Mod),
                ];
                (cards, [Price::Blood((self.hero.most() * BLOOD) as u32), Price::Curse, Price::Vigor(PIETY)])
            }
            StallKind::Shop => {
                let m = self.draw(&mut mods, Rarity::Common, Mod::rarity);
                let t = self.some_tool(&[]);
                let price = m.map_or(0, |m| MOD_PRICE[m.rarity() as usize]);
                ([Some(Card::Draught), Some(Card::Tool(t)), m.map(Card::Mod)], [gold(self.cost(DRAUGHT.0)), gold(self.cost(t.price())), gold(self.cost(price))])
            }
        };
        if cards == [None; 3] {
            self.stalls[s].used = true;
            return;
        }
        let pick = Pick { why: Why::Stall(s), cards, prices };
        self.stalls[s].offer = Some(pick);
        self.cards = Some(pick);
    }

    /// Leaves something lying about.
    pub fn spill(&mut self, p: V3, what: Loot) {
        let v = self.rng.ball().flat() * 26.0 + V3::UP * self.rng.between(38.0, 60.0);
        self.drops.push(Drop { p, v, age: 0, what, lies: false, nr: 0 });
    }
    /// So many coins, in a few heaps.
    pub fn pay_out(&mut self, p: V3, n: u32) {
        let mut left = n;
        while left > 0 {
            let k = left.min((n / 5).max(2));
            self.spill(p, Loot::Coins(k));
            left -= k;
        }
    }

    /// What lies about is drawn to whoever comes near.
    pub fn drops_fall(&mut self) {
        let falls = self.falls();
        // Everyone who could have it: from how far, coins from how much further,
        // and whether hearts are no use to them.
        let mut all = Vec::new();
        self.each(|r| {
            if r.is_up(r.turn()) {
                all.push((r.party.seat, r.me.mid(), 26.0 + r.pulls(), if r.hero.owns(Relic::Lodestone) { DRAWN } else { 0.0 }, r.hero.hp >= r.hero.most()));
            }
        });
        let w = &self.site.w;
        let mut got = Vec::new();
        self.drops.retain_mut(|d| {
            d.age += 1;
            let (food, coin) = (matches!(d.what, Loot::Heart | Loot::Morsel), matches!(d.what, Loot::Coins(_)));
            let to = all.iter().filter(|a| d.age > 24 && !(food && a.4)).map(|a| (a.0, a.1 - d.p, a.2 + if coin { a.3 } else { 0.0 })).min_by(|a, b| a.1.len2().total_cmp(&b.1.len2()));
            let (seat, to, far) = to.unwrap_or((0, V3::UP * 1e6, 0.0));
            if to.len() < far {
                d.v = to.unit() * 95.0;
            } else {
                d.v.y -= falls * DT;
            }
            let p = d.p + d.v * DT;
            if w.solid(p) {
                d.v = v3(d.v.x * 0.5, d.v.y.abs() * 0.35, d.v.z * 0.5);
            } else {
                d.p = p;
            }
            if to.len() < 7.0 {
                got.push((seat, d.what));
                return false;
            }
            // Mods stay; one shouldn't lose those by being slow.
            (d.lies || d.age < 3600 || matches!(d.what, Loot::Mod(_))) && d.p.y > -10.0
        });
        for (seat, g) in got {
            self.face_seat(seat);
            match g {
                Loot::Heart => self.heal(self.hero.most() * 0.12),
                Loot::Morsel => self.heal(10.0),
                Loot::Keepsake => {
                    self.found_it();
                    self.cue(Cue::Coin);
                }
                Loot::Coins(n) => {
                    self.hero.gold += n;
                    self.cue(Cue::Coin);
                }
                Loot::Tool(t) => self.give(t),
                Loot::Mod(m) => self.fit(m),
            }
        }
        self.face_lead();
    }
}
