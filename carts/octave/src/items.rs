//! What one carries: weapons, armour and charms, and what is special about them.

use crate::maths::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Sword,
    Maul,
    Pick,
    Bow,
    Fork,
    Armour,
    Charm,
}

pub const KINDS: [Kind; 7] = [Kind::Sword, Kind::Maul, Kind::Pick, Kind::Bow, Kind::Fork, Kind::Armour, Kind::Charm];

/// How a weapon is used.
pub struct Make {
    pub name: &'static str,
    pub damage: f32,
    /// Ticks from one blow to the next, and into it that it lands.
    pub pace: f32,
    pub lands: u32,
    pub reach: f32,
    /// What it breaks: how wide, and how hard.
    pub bite: f32,
    pub force: f32,
    pub shove: f32,
    /// Cosine of how far to the side it still hits.
    pub wide: f32,
}

pub fn make(k: Kind) -> &'static Make {
    const fn m(name: &'static str, damage: f32, pace: f32, lands: u32, reach: f32, bite: f32, force: f32, shove: f32, wide: f32) -> Make {
        Make { name, damage, pace, lands, reach, bite, force, shove, wide }
    }
    static SWORD: Make = m("SWORD", 13.0, 24.0, 6, 9.0, 1.6, 1.3, 10.0, 0.45);
    static MAUL: Make = m("MAUL", 25.0, 46.0, 14, 9.0, 3.2, 3.8, 30.0, 0.55);
    static PICK: Make = m("PICK", 9.0, 18.0, 5, 8.5, 2.7, 4.6, 6.0, 0.75);
    static BOW: Make = m("BOW", 15.0, 32.0, 4, 0.0, 1.0, 0.9, 12.0, 1.0);
    static FORK: Make = m("TUNING FORK", 9.0, 17.0, 3, 0.0, 1.3, 1.2, 5.0, 1.0);
    match k {
        Kind::Sword => &SWORD,
        Kind::Maul => &MAUL,
        Kind::Pick => &PICK,
        Kind::Bow => &BOW,
        _ => &FORK,
    }
}

impl Kind {
    pub fn weapon(self) -> bool {
        !matches!(self, Kind::Armour | Kind::Charm)
    }
    pub fn slot(self) -> usize {
        match self {
            Kind::Armour => 1,
            Kind::Charm => 2,
            _ => 0,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Kind::Armour => "MAIL",
            Kind::Charm => "CHARM",
            k => make(k).name,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Gift {
    Might,
    Grace,
    Wit,
    Life,
    Breath,
    Leech,
    Swift,
    Keen,
    Burning,
    Chilling,
    Breaking,
    Crushing,
    Greed,
    Guard,
}

pub const GIFTS: [Gift; 14] = {
    use Gift::*;
    [Might, Grace, Wit, Life, Breath, Leech, Swift, Keen, Burning, Chilling, Breaking, Crushing, Greed, Guard]
};

impl Gift {
    /// What it adds at its least, and the word for a thing that has it.
    fn worth(self) -> (f32, &'static str) {
        match self {
            Gift::Might => (2.0, "MIGHTY"),
            Gift::Grace => (2.0, "NIMBLE"),
            Gift::Wit => (2.0, "WISE"),
            Gift::Life => (14.0, "HALE"),
            Gift::Breath => (12.0, "DEEP"),
            Gift::Leech => (3.0, "THIRSTY"),
            Gift::Swift => (8.0, "SWIFT"),
            Gift::Keen => (6.0, "KEEN"),
            Gift::Burning => (20.0, "BURNING"),
            Gift::Chilling => (20.0, "FROZEN"),
            Gift::Breaking => (18.0, "BREAKING"),
            Gift::Crushing => (20.0, "FALLING"),
            Gift::Greed => (20.0, "GILDED"),
            Gift::Guard => (4.0, "STOUT"),
        }
    }
    pub fn says(self, v: f32) -> String {
        match self {
            Gift::Might => format!("+{v:.0} MIGHT"),
            Gift::Grace => format!("+{v:.0} GRACE"),
            Gift::Wit => format!("+{v:.0} WIT"),
            Gift::Life => format!("+{v:.0} LIFE"),
            Gift::Breath => format!("+{v:.0} BREATH"),
            Gift::Leech => format!("{v:.0}% OF DAMAGE HEALS"),
            Gift::Swift => format!("+{v:.0}% SPEED OF BLOWS"),
            Gift::Keen => format!("+{v:.0}% CHANCE TO HIT TWICE AS HARD"),
            Gift::Burning => format!("{v:.0}% TO SET ALIGHT"),
            Gift::Chilling => format!("{v:.0}% TO CHILL"),
            Gift::Breaking => format!("+{v:.0}% TO WHAT IT BREAKS"),
            Gift::Crushing => format!("+{v:.0}% FROM WHAT FALLS"),
            Gift::Greed => format!("+{v:.0}% COINS"),
            Gift::Guard => format!("-{v:.0}% DAMAGE TAKEN"),
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    pub kind: Kind,
    /// 0 plain, 1 fine, 2 rare, 3 one of a kind.
    pub rank: u8,
    /// The floor it is from: 1 up.
    pub level: u8,
    pub gifts: Vec<(Gift, f32)>,
}

pub const RANKS: [(&str, u32); 4] = [("", 0xC8C8D0), ("FINE", 0x70C8FF), ("RARE", 0xFFD050), ("FABLED", 0xFF80C8)];

impl Item {
    pub fn plain(kind: Kind) -> Item {
        Item { kind, rank: 0, level: 1, gifts: Vec::new() }
    }

    pub fn find(r: &mut Rng, floor: usize, luck: f32, kind: Option<Kind>) -> Item {
        let kind = kind.unwrap_or_else(|| r.pick(&KINDS));
        let k = r.f() - luck;
        let rank = if k < 0.03 { 3 } else if k < 0.18 { 2 } else if k < 0.55 { 1 } else { 0 };
        let level = floor as u8 + 1;
        let mut gifts: Vec<(Gift, f32)> = Vec::new();
        let many = rank + (kind == Kind::Charm) as i32;
        let mut tries = 0;
        while gifts.len() < many as usize && tries < 80 {
            tries += 1;
            let g = r.pick(&GIFTS);
            let of_weapon = matches!(g, Gift::Burning | Gift::Chilling | Gift::Breaking | Gift::Swift);
            if gifts.iter().any(|h| h.0 == g) || of_weapon && !kind.weapon() {
                continue;
            }
            let grows = match g {
                Gift::Life | Gift::Breath | Gift::Might | Gift::Grace | Gift::Wit => 1.0 + 0.22 * floor as f32,
                _ => 1.0 + 0.08 * floor as f32,
            };
            gifts.push((g, (g.worth().0 * grows * r.between(0.9, 1.5)).round().max(1.0)));
        }
        Item { kind, rank: rank as u8, level, gifts }
    }

    pub fn name(&self) -> String {
        let what = self.kind.name();
        match self.gifts.first() {
            Some(g) if self.rank == 3 => format!("FABLED {} {what}", g.0.worth().1),
            Some(g) => format!("{} {what}", g.0.worth().1),
            None => format!("PLAIN {what}"),
        }
    }

    /// Damage of a weapon, or the share of it that armour keeps off.
    pub fn power(&self) -> f32 {
        let better = 1.0 + 0.24 * (self.level as f32 - 1.0) + 0.09 * self.rank as f32;
        match self.kind {
            Kind::Armour => (7.0 + 3.2 * (self.level as f32 - 1.0) + 2.5 * self.rank as f32).min(45.0),
            Kind::Charm => 0.0,
            k => make(k).damage * better,
        }
    }

    pub fn has(&self, g: Gift) -> f32 {
        self.gifts.iter().filter(|h| h.0 == g).map(|h| h.1).sum()
    }

    pub fn price(&self) -> u32 {
        18 + 14 * self.level as u32 + 26 * self.rank as u32 * (1 + self.level as u32 / 2)
    }

    /// How good it is, roughly: for the bot, and for a hint on the screen.
    pub fn score(&self) -> f32 {
        let base = match self.kind {
            Kind::Armour => self.power() * 2.0,
            Kind::Charm => 0.0,
            k => self.power() / make(k).pace * 60.0,
        };
        base + self.gifts.iter().map(|g| 9.0 * g.1 / g.0.worth().0).sum::<f32>()
    }
}
