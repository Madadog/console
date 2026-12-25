//! Rooms that deal with you rather than fight you: the forge, the stranger
//! and what they swear you to, and trials, fought under a vow. And turning
//! down the cards you are dealt, for a price.

use super::*;

/// Sworn to the stranger, for the rest of the run: a gift and its price.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Oath {
    Hunger,
    Quarry,
    Stone,
    Fever,
    Avarice,
    Drove,
}

pub const NOATHS: usize = 6;
pub const OATHS: [Oath; NOATHS] = [Oath::Hunger, Oath::Quarry, Oath::Stone, Oath::Fever, Oath::Avarice, Oath::Drove];

/// What the stranger gives whoever swears nothing.
pub const WALK_ON_COINS: u32 = 10;
/// What a blow costs a sworn miser.
const SPILL: u32 = 4;

impl Oath {
    pub fn name(self) -> &'static str {
        ["HUNGER", "QUARRY", "STONE", "FEVER", "AVARICE", "DROVE"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "+35% damage. Foes leave no healing.",
            "Elites drop far more shards. There are twice as many.",
            "+80 health. You walk 15% slower.",
            "Skills ready 25% faster. You take 25% more damage.",
            "Coins pay double. Each blow you take spills 4.",
            "Motes are worth half as much again. Fights bring one more wave.",
        ][self as usize]
    }
}

/// What a trial asks. Kept to the end it pays; broken, it is only a fight.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Vow {
    Untouched,
    Swift,
    Grounded,
}

pub const VOWS: [Vow; 3] = [Vow::Untouched, Vow::Swift, Vow::Grounded];

/// How long a SWIFT trial gives you.
pub const SWIFT_T: f32 = 26.0;
/// What a kept vow pays, with a cache of two picks.
const VOW_COINS: u32 = 14;

impl Vow {
    pub fn name(self) -> &'static str {
        ["UNTOUCHED", "SWIFT", "GROUNDED"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        ["TAKE NO HIT", "WIN BEFORE THE TIME IS UP", "DO NOT USE YOUR ABILITY"][self as usize]
    }
}

/// A trial being fought.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Trial {
    pub vow: Vow,
    pub broken: bool,
    /// Seconds left, for the vow that has a clock.
    pub t: f32,
}

impl Sim {
    pub fn sworn(&self, o: Oath) -> bool {
        self.oaths[o as usize]
    }

    /// Swear one, and take what comes with it at once.
    pub(super) fn swear(&mut self, o: Oath) {
        if self.sworn(o) {
            return;
        }
        self.oaths[o as usize] = true;
        if o == Oath::Stone {
            self.player.max_hp += 80.0;
            self.player.hp += 80.0;
        }
        self.events.push(Ev::Oath(o));
    }

    /// A sworn miser loses coins with every blow.
    pub(super) fn spill(&mut self) {
        if self.sworn(Oath::Avarice) {
            self.coins = self.coins.saturating_sub(SPILL);
        }
    }

    /// The stranger's offer: two oaths you have not sworn, or walk on.
    pub(super) fn roll_oaths(&mut self) -> Vec<Opt> {
        let mut pool: Vec<Oath> = OATHS.iter().copied().filter(|&o| !self.sworn(o)).collect();
        let mut out = Vec::new();
        while out.len() < 2 && !pool.is_empty() {
            let i = self.rng.range(0, pool.len() as i32) as usize;
            out.push(Opt::Oath(pool.swap_remove(i)));
        }
        out.push(Opt::Refuse);
        out
    }

    /// The forge works on what you already have: a skill beaten into
    /// another with its runes still on it, the runes of one kind doubled,
    /// and the rune that finishes a word.
    pub(super) fn stock_forge(&mut self, i: usize) {
        let mut items = Vec::new();
        // Only into a skill that every rune on it still works on.
        let mut pool = Vec::new();
        for (k, slot) in self.slots.iter().enumerate() {
            for s in SKILLS {
                if !self.has_skill(s) && RUNES.iter().all(|&r| slot.rune(r) == 0 || r.fits(s)) {
                    pool.push((k, s));
                }
            }
        }
        if !pool.is_empty() {
            let (k, s) = pool[self.rng.range(0, pool.len() as i32) as usize];
            items.push((Item::Opt(Opt::Reforge(k, s)), 22));
        }
        let mut pool = Vec::new();
        for (k, slot) in self.slots.iter().enumerate() {
            pool.extend(RUNES.iter().filter(|&&r| slot.rune(r) > 0).map(|&r| (k, r, slot.rune(r))));
        }
        if !pool.is_empty() {
            let (k, r, n) = pool[self.rng.range(0, pool.len() as i32) as usize];
            items.push((Item::Opt(Opt::Twin(k, r)), 22 + 6 * n.min(8)));
        }
        let mut pool = Vec::new();
        for (k, slot) in self.slots.iter().enumerate() {
            pool.extend(
                RUNES.iter().filter(|&&r| (r != Rune::Link || self.slots.len() > 1) && !finishes(slot, r).is_empty()).map(|&r| (k, r)),
            );
        }
        if !pool.is_empty() {
            let (k, r) = pool[self.rng.range(0, pool.len() as i32) as usize];
            items.push((Item::Opt(Opt::Rune(k, r)), 34));
        } else {
            // Nothing half said: a rank instead.
            if let Some(k) = (0..self.slots.len()).filter(|&k| self.slots[k].rank < MAX_RANK).min_by_key(|&k| self.slots[k].rank) {
                items.push((Item::Opt(Opt::Rank(k)), 28));
            }
        }
        self.shelve(i, items, false);
    }

    /// Take up the vow of the trial just walked into.
    pub(super) fn take_vow(&mut self, vow: Vow) {
        self.trial = Some(Trial { vow, broken: false, t: SWIFT_T + 6.0 * act_of(self.depth) as f32 });
    }

    pub(super) fn break_vow(&mut self, by: Vow) {
        if let Some(t) = self.trial.as_mut().filter(|t| t.vow == by && !t.broken) {
            t.broken = true;
            self.events.push(Ev::Vow(false));
        }
    }

    /// The clock of a trial that has one.
    pub(super) fn update_trial(&mut self) {
        if self.phase != Phase::Fight {
            return;
        }
        if let Some(t) = self.trial.as_mut().filter(|t| t.vow == Vow::Swift && !t.broken) {
            t.t = (t.t - DT).max(0.0);
            if t.t <= 0.0 {
                self.break_vow(Vow::Swift);
            }
        }
    }

    /// The trial's fight is won: whether the vow was kept, and what it pays.
    pub(super) fn end_trial(&mut self) -> u32 {
        match self.trial.take() {
            Some(t) if !t.broken => {
                self.events.push(Ev::Vow(true));
                VOW_COINS
            }
            Some(_) => {
                // No cache for a broken word.
                self.rooms[self.room].looted = true;
                6
            }
            None => 6,
        }
    }

    /// What it costs to be dealt other cards, if this choice allows it: more
    /// each time on a floor, and more for relics.
    pub fn reroll_cost(&self) -> Option<u32> {
        let c = self.choice.as_ref()?;
        let base = 6 + 4 * self.rerolls;
        match c.kind {
            ChoiceKind::Cache | ChoiceKind::Level | ChoiceKind::Spring => Some(base),
            ChoiceKind::Relic => Some(base * 3),
            ChoiceKind::Start | ChoiceKind::Stranger => None,
        }
    }

    /// Pay to be dealt other cards. Whether it happened.
    pub fn reroll(&mut self) -> bool {
        let Some(cost) = self.reroll_cost().filter(|&c| c <= self.coins) else { return false };
        let Some(old) = self.choice.take() else { return false };
        let kind = old.kind;
        // Other cards: a few goes at a hand that isn't the same one.
        let mut opts = Vec::new();
        for _ in 0..8 {
            opts = match kind {
                ChoiceKind::Cache => self.roll_cache(),
                ChoiceKind::Relic => self.roll_relics(),
                _ => self.roll_boons(),
            };
            if opts.iter().any(|o| !old.opts.contains(o)) {
                break;
            }
        }
        if opts.is_empty() {
            self.choice = Some(old);
            return false;
        }
        self.coins -= cost;
        self.rerolls += 1;
        self.choice = Some(Choice { opts, ..old });
        self.events.push(Ev::Reroll);
        true
    }
}
