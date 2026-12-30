//! Cards to choose from, places to use, loot to pick up.

use crate::gen::*;
use crate::sim::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Loot {
    Potion,
    Tool(Tool),
    Mod(Mod),
    /// Something to eat: heals a little.
    Morsel,
    /// What someone in the village lost.
    Keepsake,
}

#[derive(Clone, Copy, Debug)]
pub struct Site {
    pub kind: SiteKind,
    /// The middle of its bottom edge.
    pub x: i32,
    pub y: i32,
    pub used: bool,
    /// What it has on offer, once looked at.
    pub offer: Option<Pick>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Card {
    Boon(Boon),
    Mod(Mod),
    Tool(Tool),
    Relic(Relic),
    /// At the way out: up and away with what there is, or further down.
    Out,
    Deeper,
    /// Heals `DRAUGHT.1`.
    Draught,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Price {
    Free,
    Gold(u32),
    /// Health now, and health for good.
    Blood(i32),
    Vigor(i32),
    /// Foes hit 15% harder from here on.
    Curse,
}

/// Where the cards come from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Why {
    /// A boon that is owed, at a waystone.
    Boon,
    /// The way out is open.
    End,
    /// A site, by index.
    Site(usize),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Pick {
    pub why: Why,
    pub cards: [Option<Card>; 3],
    pub prices: [Price; 3],
}

impl Pick {
    fn free(why: Why, cards: [Option<Card>; 3]) -> Pick {
        Pick { why, cards, prices: [Price::Free; 3] }
    }
}

/// The price of a draught on the first floor, and what it heals.
pub const DRAUGHT: (u32, f32) = (30, 40.0);
/// The share of all health that a fountain gives back, and a shrine takes.
const FOUNTAIN: f32 = 0.4;
const BLOOD: f32 = 0.3;
const PIETY: i32 = 14;
/// What a morsel of game heals.
const MORSEL: f32 = 10.0;
/// What a mod and a boon cost on the first floor, by rarity.
const MOD_PRICE: [u32; 3] = [50, 70, 95];
/// Chances in 100 that an elite drops a mod, and a tool; and an ordinary foe a tool.
const DROPS: (u32, u32, u32) = (16, 34, 3);
/// On proud floors, where every foe is an elite, one in this many drops what an
/// elite does, and the rest what ordinary foes do. A cleared floor is then worth
/// little more than any other, besides its second armory.
const PROUD: i32 = 8;

impl Run {
    /// What something costs this far down.
    pub fn cost(&self, base: u32) -> u32 {
        (base as f32 * (1.0 + GROWTH.prices * (self.depth - 1) as f32)).round() as u32
    }

    /// Picks a rarity: rarer with luck, and never under `least`.
    fn rarity(&mut self, least: Rarity) -> Rarity {
        let luck = worth::LUCK.0 * self.p.has(Boon::Luck);
        let r = self.rng.range(0, 99) - luck;
        let got = if r < worth::EPIC { Rarity::Epic } else if r < 38 { Rarity::Rare } else { Rarity::Common };
        got.max(least)
    }

    /// One thing out of a list, of about the rarity that comes up.
    pub(crate) fn draw<T: Copy>(&mut self, pool: &mut Vec<T>, least: Rarity, of: impl Fn(T) -> Rarity) -> Option<T> {
        let want = self.rarity(least);
        // Nothing left of that kind: the next best, then whatever there is.
        for r in [want, Rarity::Rare, Rarity::Common, Rarity::Epic] {
            let n = pool.iter().filter(|x| of(**x) == r).count() as i32;
            if n > 0 {
                let k = self.rng.range(0, n - 1) as usize;
                let i = pool.iter().enumerate().filter(|(_, x)| of(**x) == r).nth(k).unwrap().0;
                return Some(pool.remove(i));
            }
        }
        None
    }

    fn boon_pool(&self) -> Vec<Boon> {
        BOONS.iter().copied().filter(|b| self.p.has(*b) < b.rank().1).collect()
    }

    pub(crate) fn mod_pool(&self) -> Vec<Mod> {
        MODS.iter().copied().filter(|m| self.p.fit(*m) < MOD_MAX).collect()
    }

    fn three<T: Copy>(&mut self, mut pool: Vec<T>, of: impl Fn(T) -> Rarity, card: impl Fn(T) -> Card) -> [Option<Card>; 3] {
        std::array::from_fn(|_| self.draw(&mut pool, Rarity::Common, &of).map(&card))
    }

    /// A tool that suits: no second grapple.
    pub(crate) fn some_tool(&mut self, but: &[Option<Card>]) -> Tool {
        let pool: Vec<Tool> = TOOLS
            .iter()
            .copied()
            .filter(|t| !but.contains(&Some(Card::Tool(*t))) && !(*t == Tool::Grapple && self.p.tools.iter().any(|x| x.0 == Tool::Grapple)))
            .collect();
        pool[self.rng.range(0, pool.len() as i32 - 1) as usize]
    }

    /// Under the king's throne, where the way out is.
    pub(crate) fn threshold(&mut self) {
        self.state = State::Choose(Pick::free(Why::End, [Some(Card::Out), Some(Card::Deeper), None]));
    }

    /// The next of the boons that are owed, or back to the game.
    pub(crate) fn next_boon(&mut self) {
        self.state = State::Play;
        if self.p.picks > 0 {
            let pick = self.owed.take().unwrap_or_else(|| {
                let pool = self.boon_pool();
                Pick::free(Why::Boon, self.three(pool, |b| b.rank().0, Card::Boon))
            });
            if pick.cards.iter().all(|c| c.is_none()) {
                // Out of boons altogether.
                self.p.picks = 0;
            } else {
                self.owed = Some(pick);
                self.state = State::Choose(pick);
            }
        }
    }

    pub fn can_pay(&self, p: Price) -> bool {
        match p {
            Price::Free | Price::Curse => true,
            Price::Gold(n) => self.p.gold >= n,
            Price::Blood(n) => self.p.hp > n as f32,
            Price::Vigor(n) => self.p.max_hp > n as f32 + 20.0,
        }
    }

    fn pay(&mut self, p: Price) {
        match p {
            Price::Free => {}
            Price::Gold(n) => self.p.gold -= n,
            Price::Blood(n) => self.p.hp -= n as f32,
            Price::Vigor(n) => {
                self.p.max_hp -= n as f32;
                self.p.hp = self.p.hp.min(self.p.max_hp);
            }
            Price::Curse => self.p.curses += 1,
        }
    }

    /// Takes card `i`, if there is one and the player can pay for it.
    /// Returns whether they did.
    pub fn choose(&mut self, i: usize) -> bool {
        let State::Choose(mut pick) = self.state else { return false };
        let Some(card) = pick.cards.get(i).copied().flatten() else { return false };
        if !self.can_pay(pick.prices[i]) || (card == Card::Draught && self.p.whole()) {
            return false;
        }
        self.pay(pick.prices[i]);
        match card {
            Card::Boon(b) => self.bless(b),
            Card::Mod(m) => self.fit(m),
            Card::Tool(t) => self.give(t),
            Card::Relic(r) => self.bestow(r),
            Card::Draught => self.p.heal(DRAUGHT.1),
            Card::Out => {
                self.state = State::Won;
                self.cues.push(Cue::Won);
                return true;
            }
            Card::Deeper => {}
        }
        match pick.why {
            Why::Boon => {
                self.p.picks -= 1;
                self.owed = None;
                self.next_boon();
            }
            Why::Site(s) if self.sites[s].kind == SiteKind::Shop => {
                // A shop stays open until it is sold out.
                pick.cards[i] = None;
                if pick.cards.iter().any(|c| c.is_some()) {
                    self.offer(s, pick);
                } else {
                    self.close(s);
                }
            }
            Why::Site(s) => self.close(s),
            Why::End => self.state = State::Play,
        }
        true
    }

    /// Walks away; what is on offer stays as it is.
    pub fn leave(&mut self) -> bool {
        let away = matches!(self.state, State::Choose(_) | State::Map);
        if away {
            self.state = State::Play;
        }
        away
    }

    fn offer(&mut self, s: usize, pick: Pick) {
        self.sites[s].offer = Some(pick);
        self.state = State::Choose(pick);
    }

    fn close(&mut self, s: usize) {
        self.sites[s].used = true;
        self.state = State::Play;
    }

    pub(crate) fn bless(&mut self, b: Boon) {
        self.p.boons.push(b);
        if b == Boon::Vigor {
            self.p.max_hp += worth::VIGOR;
            self.p.heal(worth::VIGOR);
        }
    }

    pub(crate) fn fit(&mut self, m: Mod) {
        if self.p.fit(m) < MOD_MAX {
            self.p.mods.push(m);
        }
    }

    /// What a draught costs at this waystone, if one is to be had: each has only
    /// one, and it is not for those who are as good as well.
    pub fn draught(&self) -> Result<u32, &'static str> {
        let State::Choose(Pick { why: Why::Boon | Why::End, .. }) = self.state else { return Err("") };
        let price = self.cost(DRAUGHT.0);
        if self.charts.get(&self.tract()).is_some_and(|c| c.drunk) {
            Err("THERE IS NO SECOND DRAUGHT HERE")
        } else if self.p.whole() {
            Err("YOU NEED NO DRAUGHT")
        } else if self.p.gold < price {
            Err("YOU CAN'T PAY FOR A DRAUGHT")
        } else {
            Ok(price)
        }
    }

    pub fn buy_draught(&mut self) -> bool {
        let price = self.draught();
        if let Ok(price) = price {
            let t = self.tract();
            if let Some(c) = self.charts.get_mut(&t) {
                c.drunk = true;
            }
            self.p.gold -= price;
            self.p.heal(DRAUGHT.1);
            self.cues.push(Cue::Heal);
        }
        price.is_ok()
    }

    /// The unused site in reach.
    pub fn near_site(&self) -> Option<usize> {
        let (px, py) = self.p.a.mid();
        self.sites.iter().position(|s| !s.used && (px - s.x as f32).abs() < 14.0 && (py - s.y as f32 + 8.0).abs() < 16.0)
    }

    /// Uses the site in reach. Returns whether there was one.
    pub(crate) fn use_site(&mut self) -> bool {
        let Some(s) = self.near_site() else { return false };
        let why = Why::Site(s);
        if let Some(pick) = self.sites[s].offer {
            // Others may have come or gone since, and it has another number.
            self.state = State::Choose(Pick { why, ..pick });
            return true;
        }
        let pick = match self.sites[s].kind {
            SiteKind::Fountain => {
                if self.p.whole() {
                    self.cues.push(Cue::Empty);
                    return true;
                }
                self.p.heal(self.p.max_hp * FOUNTAIN);
                self.sites[s].used = true;
                self.cues.push(Cue::Heal);
                return true;
            }
            SiteKind::Trial => {
                self.begin_trial(s);
                return true;
            }
            SiteKind::Waystone => {
                self.touch_stone();
                return true;
            }
            SiteKind::Armory => {
                let pool = self.mod_pool();
                Pick::free(why, self.three(pool, Mod::rarity, Card::Mod))
            }
            SiteKind::Cache => {
                let mut cards = [None; 3];
                for i in 0..3 {
                    cards[i] = Some(Card::Tool(self.some_tool(&cards)));
                }
                Pick::free(why, cards)
            }
            SiteKind::Shrine => {
                let (mut boons, mut mods) = (self.boon_pool(), self.mod_pool());
                let of = |b: Boon| b.rank().0;
                let cards = [
                    self.draw(&mut boons, Rarity::Rare, of).map(Card::Boon),
                    self.draw(&mut boons, Rarity::Epic, of).map(Card::Boon),
                    self.draw(&mut mods, Rarity::Rare, Mod::rarity).map(Card::Mod),
                ];
                Pick { why, cards, prices: [Price::Blood((self.p.max_hp * BLOOD) as i32), Price::Curse, Price::Vigor(PIETY)] }
            }
            SiteKind::Shop => {
                let mut mods = self.mod_pool();
                let m = self.draw(&mut mods, Rarity::Common, Mod::rarity);
                let t = self.some_tool(&[]);
                let price = |n: u32| Price::Gold(self.cost(n));
                Pick {
                    why,
                    cards: [Some(Card::Draught), Some(Card::Tool(t)), m.map(Card::Mod)],
                    prices: [price(DRAUGHT.0), price(t.price()), price(m.map_or(0, |m| MOD_PRICE[m.rarity() as usize]))],
                }
            }
        };
        if pick.cards.iter().all(|c| c.is_none()) {
            self.close(s);
        } else {
            self.offer(s, pick);
        }
        true
    }

    /// What the dead leave behind, besides coins: bosses a mod and a tool.
    pub(crate) fn drop_loot(&mut self, m: &Mob, x: f32, y: f32) {
        let luck = (worth::LUCK.1 * self.p.has(Boon::Luck)) as u32;
        let boss = m.kind.is_boss();
        let elite = m.elite.is_some() && (self.route.twist != Twist::Proud || self.rng.range(1, PROUD) == 1);
        let drop = |run: &mut Run, l: Loot, vx: f32| {
            let mut a = Actor::new(x, y, 8, 8);
            (a.vx, a.vy) = (vx, -120.0);
            run.loot.push((l, a));
        };
        if boss || (elite && self.rng.chance(DROPS.0 + luck)) {
            let mut pool = self.mod_pool();
            if let Some(m) = self.draw(&mut pool, if boss { Rarity::Rare } else { Rarity::Common }, Mod::rarity) {
                drop(self, Loot::Mod(m), -40.0);
            }
        }
        if boss || self.rng.chance(if elite { DROPS.1 } else { DROPS.2 } + luck) {
            let t = self.some_tool(&[]);
            drop(self, Loot::Tool(t), 40.0);
        }
    }

    /// Lets loot fall, and picks up what the player touches.
    pub(crate) fn collect(&mut self) {
        let mut loot = std::mem::take(&mut self.loot);
        loot.retain_mut(|(what, a)| {
            if !self.world.grid.inside(a.x as i32, a.y as i32) {
                return true;
            }
            self.face_near(a.x, a.y);
            a.settle(&mut self.world);
            a.fall(self.world.floor.gravity());
            a.go(&self.world, false);
            if a.ground {
                a.vx *= 0.8;
            }
            if !a.overlaps(&self.p.a, 1.0) {
                return true;
            }
            match *what {
                Loot::Potion if self.p.hp < self.p.max_hp => {
                    self.p.heal(35.0);
                    self.cues.push(Cue::Heal);
                }
                Loot::Morsel if self.p.hp < self.p.max_hp => {
                    self.p.heal(MORSEL);
                    self.cues.push(Cue::Heal);
                }
                Loot::Potion | Loot::Morsel => return true,
                Loot::Keepsake => self.found_it(),
                Loot::Tool(t) => {
                    self.give(t);
                    self.cues.push(Cue::Found(t.text().0));
                }
                Loot::Mod(m) => {
                    if self.p.fit(m) < MOD_MAX {
                        self.fit(m);
                        self.cues.push(Cue::Found(m.text().0));
                    } else {
                        // There is no room for more of it: worth its metal.
                        self.p.gold += 30;
                        self.cues.push(Cue::Coin);
                    }
                }
            }
            false
        });
        self.loot.append(&mut loot);
    }
}
