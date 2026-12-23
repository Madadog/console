//! The words: what a dream can be made of, and what the thing in it can do.

/// What a part of a dream is made of.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Matter {
    Bramble,
    Water,
    Snow,
    Paper,
    Glass,
    Ember,
    Smoke,
    Wind,
}

/// What the thing in the dream does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
#[repr(u8)]
pub enum Manner {
    Chases,
    Listens,
    Waits,
    Follows,
    Leads,
    Copies,
}

impl Matter {
    pub const ALL: [Matter; 8] = [
        Matter::Bramble,
        Matter::Water,
        Matter::Snow,
        Matter::Paper,
        Matter::Glass,
        Matter::Ember,
        Matter::Smoke,
        Matter::Wind,
    ];
    pub fn name(self) -> &'static str {
        ["BRAMBLE", "WATER", "SNOW", "PAPER", "GLASS", "EMBER", "SMOKE", "WIND"][self as usize]
    }
    /// It would not hold you.
    pub fn stops_you(self) -> bool {
        matches!(self, Matter::Bramble | Matter::Water | Matter::Glass | Matter::Ember)
    }
    /// Water slows it but does not stop it.
    pub fn stops_it(self) -> bool {
        matches!(self, Matter::Bramble | Matter::Glass | Matter::Ember)
    }
    pub fn blocks_sight(self) -> bool {
        matches!(self, Matter::Bramble | Matter::Smoke)
    }
}

impl Manner {
    pub const ALL: [Manner; 6] =
        [Manner::Chases, Manner::Listens, Manner::Waits, Manner::Follows, Manner::Leads, Manner::Copies];
    pub fn name(self) -> &'static str {
        ["CHASES", "LISTENS", "WAITS", "FOLLOWS", "LEADS", "COPIES"][self as usize]
    }
    /// It would wake you if it reached you.
    pub fn hunts(self) -> bool {
        matches!(self, Manner::Chases | Manner::Listens)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Word {
    Matter(Matter),
    Manner(Manner),
}

impl Word {
    pub fn name(self) -> &'static str {
        match self {
            Word::Matter(m) => m.name(),
            Word::Manner(m) => m.name(),
        }
    }
    /// The word's bit in a set of words that are owned.
    pub fn bit(self) -> u16 {
        match self {
            Word::Matter(m) => 1 << m as u16,
            Word::Manner(m) => 1 << (8 + m as u16),
        }
    }
}

/// A pencil page: what blanks A and B are made of, and what it does.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Page {
    pub a: Matter,
    pub b: Matter,
    pub it: Manner,
}
