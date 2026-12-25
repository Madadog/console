//! What you have found, over every run: a page for each sort of thing, and a
//! bit for each thing on it. The save keeps the bits.

use crate::sim::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Entry {
    Skill(Skill),
    Rune(Rune),
    Word(Word),
    Relic(Relic),
    Foe(Kind),
    Boss(u8),
    Mark(Mark),
    Oath(Oath),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Skills,
    Runes,
    Words,
    Relics,
    Foes,
    Bosses,
    Marks,
    Oaths,
}

pub const NPAGES: usize = 8;
pub const PAGES: [Page; NPAGES] =
    [Page::Skills, Page::Runes, Page::Words, Page::Relics, Page::Foes, Page::Bosses, Page::Marks, Page::Oaths];

impl Page {
    pub fn name(self) -> &'static str {
        ["SKILLS", "RUNES", "WORDS", "RELICS", "FOES", "BOSSES", "MARKS", "OATHS"][self as usize]
    }
    pub fn entries(self) -> Vec<Entry> {
        match self {
            Page::Skills => SKILLS.iter().map(|&x| Entry::Skill(x)).collect(),
            Page::Runes => RUNES.iter().map(|&x| Entry::Rune(x)).collect(),
            Page::Words => WORDS.iter().map(|&x| Entry::Word(x)).collect(),
            Page::Relics => RELICS.iter().map(|&x| Entry::Relic(x)).collect(),
            Page::Foes => KINDS.iter().map(|&x| Entry::Foe(x)).collect(),
            Page::Bosses => (0..NBOSSES as u8).map(Entry::Boss).collect(),
            Page::Marks => MARKS.iter().map(|&x| Entry::Mark(x)).collect(),
            Page::Oaths => OATHS.iter().map(|&x| Entry::Oath(x)).collect(),
        }
    }
}

/// How many bits each page has in the save. There is room to spare on each,
/// so a page can grow without moving the ones after it.
const ROOM: usize = 32;
pub const CODEX_LEN: usize = NPAGES * ROOM / 8;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Codex {
    pub bits: [u8; CODEX_LEN],
}

impl Default for Codex {
    fn default() -> Codex {
        Codex { bits: [0; CODEX_LEN] }
    }
}

fn place(e: Entry) -> (usize, u8) {
    let (page, i) = match e {
        Entry::Skill(x) => (Page::Skills, x as usize),
        Entry::Rune(x) => (Page::Runes, x as usize),
        Entry::Word(x) => (Page::Words, x as usize),
        Entry::Relic(x) => (Page::Relics, x as usize),
        Entry::Foe(x) => (Page::Foes, KINDS.iter().position(|&k| k == x).unwrap_or(ROOM - 1)),
        Entry::Boss(x) => (Page::Bosses, x as usize),
        Entry::Mark(x) => (Page::Marks, x as usize),
        Entry::Oath(x) => (Page::Oaths, x as usize),
    };
    let bit = page as usize * ROOM + i;
    (bit / 8, 1 << (bit % 8))
}

impl Codex {
    pub fn has(&self, e: Entry) -> bool {
        let (byte, bit) = place(e);
        self.bits[byte] & bit != 0
    }
    /// Write it in; whether it was new.
    pub fn add(&mut self, e: Entry) -> bool {
        let new = !self.has(e);
        let (byte, bit) = place(e);
        self.bits[byte] |= bit;
        new
    }
    pub fn found(&self, page: Page) -> usize {
        page.entries().into_iter().filter(|&e| self.has(e)).count()
    }
    /// Everything found, and everything there is.
    pub fn total(&self) -> (usize, usize) {
        PAGES.iter().fold((0, 0), |(f, n), &p| (f + self.found(p), n + p.entries().len()))
    }

    /// Write in whatever a run is showing you now, and say what was new.
    pub fn look(&mut self, s: &Sim) -> Vec<Entry> {
        let mut out = Vec::new();
        let mut see = |e: Entry| {
            if self.add(e) {
                out.push(e);
            }
        };
        for (slot, sp) in s.slots.iter().zip(&s.specs) {
            see(Entry::Skill(slot.skill));
            RUNES.into_iter().filter(|&r| slot.rune(r) > 0).for_each(|r| see(Entry::Rune(r)));
            WORDS.into_iter().filter(|&w| sp.words[w as usize] > 0).for_each(|w| see(Entry::Word(w)));
        }
        RELICS.into_iter().filter(|&r| s.has_relic(r)).for_each(|r| see(Entry::Relic(r)));
        OATHS.into_iter().filter(|&o| s.sworn(o)).for_each(|o| see(Entry::Oath(o)));
        for e in s.enemies.iter().filter(|e| e.spawn <= 0.0) {
            see(if e.kind == Kind::Boss { Entry::Boss(e.variant) } else { Entry::Foe(e.kind) });
            if let Some(m) = e.mark {
                see(Entry::Mark(m));
            }
        }
        out
    }
}
