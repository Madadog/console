//! A run as a list of what the player did, so that one played from the shell
//! (`play.sh`) can be watched: a cart built with the feature `tape` plays the
//! file that `RUBBLE_TAPE` names, and nothing else.

use crate::sim::*;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Move {
    Tick(Input),
    Take(usize),
    Draught,
    Leave,
    /// How things stood: health, and where the player was. Now and then, to
    /// tell whether it goes the same way again.
    Check([f32; 3]),
}

/// Ticks from one check to the next.
const CHECK: u32 = 300;
/// What a move is, in its upper bits; below them is the number of a card.
const TAKE: u16 = 1 << 13;
const DRAUGHT: u16 = 2 << 13;
const LEAVE: u16 = 3 << 13;
const STOOD: u16 = 4 << 13;
const AIMED: u16 = 1 << 12;

/// Writes a run down.
pub struct Scribe {
    pub bytes: Vec<u8>,
    ticks: u32,
}

impl Scribe {
    pub fn new(seed: u32, class: usize) -> Scribe {
        let mut s = Scribe { bytes: seed.to_le_bytes().into(), ticks: 0 };
        s.bytes.push(class as u8);
        s
    }

    fn put(&mut self, word: u16, reals: &[f32]) {
        self.bytes.extend(word.to_le_bytes());
        self.bytes.extend(reals.iter().flat_map(|v| v.to_le_bytes()));
    }

    /// Call before each tick.
    pub fn tick(&mut self, r: &Run, i: &Input) {
        if self.ticks.is_multiple_of(CHECK) {
            self.put(STOOD, &stood(r));
        }
        self.ticks += 1;
        let keys = [i.down, i.jump, i.jump_held, i.attack, i.special, i.dodge, i.enter, i.up, i.tool, i.swap];
        let word = keys.iter().enumerate().fold((i.walk + 1) as u16, |w, (n, k)| w | (*k as u16) << (n + 2));
        match i.aim {
            Some((x, y)) => self.put(word | AIMED, &[x, y]),
            None => self.put(word, &[]),
        }
    }

    pub fn take(&mut self, card: usize) {
        self.put(TAKE | card as u16, &[]);
    }

    pub fn draught(&mut self) {
        self.put(DRAUGHT, &[]);
    }

    pub fn leave(&mut self) {
        self.put(LEAVE, &[]);
    }
}

fn stood(r: &Run) -> [f32; 3] {
    [r.p.hp, r.p.a.mid().0, r.p.a.mid().1]
}

/// Plays a run that was written down.
#[derive(Clone)]
pub struct Tape<'a> {
    pub seed: u32,
    pub class: usize,
    rest: &'a [u8],
    /// Ticks played.
    pub at: u32,
    /// The first tick by which it had gone another way.
    pub strayed: Option<u32>,
}

impl<'a> Tape<'a> {
    pub fn new(bytes: &'a [u8]) -> Option<Tape<'a>> {
        let (seed, rest) = bytes.split_first_chunk()?;
        let (&class, rest) = rest.split_first()?;
        Some(Tape { seed: u32::from_le_bytes(*seed), class: class as usize % CLASSES.len(), rest, at: 0, strayed: None })
    }

    /// The next move, which stays the next.
    pub fn peek(&self) -> Option<Move> {
        self.clone().next()
    }

    /// Makes the moves that are no ticks up to the next one that is, and returns
    /// what was pressed then. `None` once it is over.
    pub fn input(&mut self, r: &mut Run) -> Option<Input> {
        loop {
            match self.next()? {
                Move::Tick(i) => {
                    self.at += 1;
                    return Some(i);
                }
                m => self.make(m, r),
            }
        }
    }

    /// Makes a move that is no tick.
    pub fn make(&mut self, m: Move, r: &mut Run) {
        match m {
            Move::Take(k) => _ = r.choose(k),
            Move::Draught => _ = r.buy_draught(),
            Move::Leave => _ = r.leave(),
            Move::Check(was) if stood(r) != was => _ = self.strayed.get_or_insert(self.at),
            _ => {}
        }
    }
}

impl Iterator for Tape<'_> {
    type Item = Move;

    fn next(&mut self) -> Option<Move> {
        let (word, mut rest) = self.rest.split_first_chunk()?;
        let word = u16::from_le_bytes(*word);
        let mut real = || {
            let (v, r) = rest.split_first_chunk()?;
            rest = r;
            Some(f32::from_le_bytes(*v))
        };
        let on = |n: u16| word >> (n + 2) & 1 == 1;
        let m = match word & !(TAKE - 1) {
            0 => Move::Tick(Input {
                hold: false,
                walk: (word & 3) as i32 - 1,
                down: on(0),
                jump: on(1),
                jump_held: on(2),
                attack: on(3),
                special: on(4),
                dodge: on(5),
                enter: on(6),
                up: on(7),
                tool: on(8),
                swap: on(9),
                aim: if word & AIMED != 0 { Some((real()?, real()?)) } else { None },
            }),
            TAKE => Move::Take((word & (TAKE - 1)) as usize),
            DRAUGHT => Move::Draught,
            LEAVE => Move::Leave,
            _ => Move::Check([real()?, real()?, real()?]),
        };
        self.rest = rest;
        Some(m)
    }
}
