//! What players who are together send one another: a few bytes for each tick,
//! and for each card taken. Whatever comes in may be from anybody, so nothing
//! that makes no sense gets through.

use crate::atlas::Tract;
use crate::party::{Deed, SEATS};
use crate::sim::*;

/// Bytes in a packet.
pub const LONG: usize = 12;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Word {
    /// A tick's keys, and whether they are reading a map or their pack.
    Keys(Input, bool),
    /// Who they want to play as.
    Join(usize),
    Do(Deed),
    /// The first player only: to leave the run for later, to give it up, and to
    /// be done with looking at how it ended.
    Later,
    GiveUp,
    Done,
}

impl Word {
    pub fn pack(self) -> [u8; LONG] {
        let mut b = [0; LONG];
        match self {
            Word::Keys(i, away) => {
                let bits = [i.down, i.jump, i.jump_held, i.attack, i.special, i.dodge, i.enter, i.hold, i.up, i.tool, i.swap, i.aim.is_some(), away];
                let bits = bits.iter().enumerate().fold(0u16, |n, (k, on)| n | (*on as u16) << k);
                b[1..3].copy_from_slice(&bits.to_le_bytes());
                b[3] = (i.walk + 1) as u8;
                let (x, y) = i.aim.unwrap_or_default();
                b[4..8].copy_from_slice(&x.to_le_bytes());
                b[8..12].copy_from_slice(&y.to_le_bytes());
            }
            Word::Join(class) => (b[0], b[1]) = (1, class as u8),
            Word::Do(Deed::Take(i)) => (b[0], b[1]) = (2, i as u8),
            Word::Do(Deed::Leave) => b[0] = 3,
            Word::Do(Deed::Draught) => b[0] = 4,
            Word::Do(Deed::Travel(t)) => (b[0], b[1], b[2]) = (5, t.land as u8, t.depth as u8),
            Word::Later => b[0] = 6,
            Word::GiveUp => b[0] = 7,
            Word::Done => b[0] = 8,
        }
        b
    }

    pub fn unpack(b: &[u8]) -> Option<Word> {
        let b: &[u8; LONG] = b.try_into().ok()?;
        let float = |k: usize| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]);
        Some(match b[0] {
            0 => {
                let bits = u16::from_le_bytes([b[1], b[2]]);
                let on = |k: u16| bits >> k & 1 != 0;
                let (x, y) = (float(4), float(8));
                let input = Input {
                    walk: (b[3].min(2)) as i32 - 1,
                    down: on(0),
                    jump: on(1),
                    jump_held: on(2),
                    attack: on(3),
                    special: on(4),
                    dodge: on(5),
                    enter: on(6),
                    hold: on(7),
                    up: on(8),
                    tool: on(9),
                    swap: on(10),
                    aim: (on(11) && x.abs() < 1e6 && y.abs() < 1e6).then_some((x, y)),
                };
                Word::Keys(input, on(12))
            }
            1 if (b[1] as usize) < CLASSES.len() => Word::Join(b[1] as usize),
            2 if b[1] < 3 => Word::Do(Deed::Take(b[1] as usize)),
            3 => Word::Do(Deed::Leave),
            4 => Word::Do(Deed::Draught),
            5 => Word::Do(Deed::Travel(Tract { land: b[1] as i32, depth: b[2] as i32 })),
            6 => Word::Later,
            7 => Word::GiveUp,
            8 => Word::Done,
            _ => return None,
        })
    }
}

/// What everybody knows of whoever sits in a seat.
#[derive(Clone, Copy, Default)]
pub struct Chair {
    pub taken: bool,
    pub token: u32,
    /// The class they last played, and the one they are about to join as.
    pub class: Option<usize>,
    pub wants: Option<usize>,
    /// Reading a map or their pack.
    pub away: bool,
    /// What they press in this tick, and go on pressing until they say more.
    pub keys: Input,
    held: Input,
    /// Ticks since they last said anything.
    quiet: u32,
}

/// Ticks of silence before their hands are taken off the keys.
const LET_GO: u32 = 45;

impl Chair {
    pub fn sit(&mut self, token: u32) {
        let class = self.class.filter(|_| self.token == token);
        *self = Chair { taken: true, token, class, ..Chair::default() };
    }

    /// The ticks that came in since the last one, as one. Usually that is one,
    /// but a line can stutter: no key press may be lost, and none happen twice.
    pub fn hear(&mut self, packets: impl Iterator<Item = (Input, bool)>) {
        self.quiet += 1;
        if self.quiet > LET_GO {
            self.held = Input::default();
        }
        self.keys = self.held;
        for (n, (i, away)) in packets.enumerate() {
            let k = if n == 0 { Input::default() } else { self.keys };
            self.keys = Input {
                walk: i.walk,
                aim: i.aim,
                down: i.down,
                hold: i.hold,
                up: i.up,
                jump_held: k.jump_held | i.jump_held,
                attack: k.attack | i.attack,
                jump: k.jump | i.jump,
                special: k.special | i.special,
                dodge: k.dodge | i.dodge,
                enter: k.enter | i.enter,
                tool: k.tool | i.tool,
                swap: k.swap | i.swap,
            };
            self.held = Input { jump: false, special: false, dodge: false, enter: false, tool: false, swap: false, ..i };
            (self.away, self.quiet) = (away, 0);
        }
    }
}

/// What a seat's packets for a tick come to: its keys go to the chair, and the
/// rest is returned.
pub fn listen(chair: &mut Chair, bytes: &[u8]) -> Vec<Word> {
    let words = || bytes.chunks(LONG).filter_map(Word::unpack);
    chair.hear(words().filter_map(|w| if let Word::Keys(i, away) = w { Some((i, away)) } else { None }));
    words().filter(|w| !matches!(w, Word::Keys(..))).collect()
}

const _: () = assert!(SEATS <= 8);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_comes_out_the_same() {
        let input = Input { walk: -1, jump: true, hold: true, swap: true, aim: Some((-3.5, 900.25)), ..Input::default() };
        let words = [
            Word::Keys(input, true),
            Word::Keys(Input::default(), false),
            Word::Join(3),
            Word::Do(Deed::Take(2)),
            Word::Do(Deed::Leave),
            Word::Do(Deed::Draught),
            Word::Do(Deed::Travel(Tract { land: 4, depth: 7 })),
            Word::Later,
            Word::GiveUp,
            Word::Done,
        ];
        for w in words {
            assert_eq!(Word::unpack(&w.pack()), Some(w));
        }
    }

    #[test]
    fn nonsense_does_not_get_through() {
        assert_eq!(Word::unpack(&[1; 5]), None);
        assert_eq!(Word::unpack(&Word::Join(200).pack()), None);
        assert_eq!(Word::unpack(&Word::Do(Deed::Take(9)).pack()), None);
        let mut b = Word::Keys(Input { aim: Some((f32::NAN, 1.0)), ..Input::default() }, false).pack();
        b[3] = 255;
        let Some(Word::Keys(i, _)) = Word::unpack(&b) else { panic!() };
        assert_eq!((i.walk, i.aim), (1, None));
    }

    #[test]
    fn a_line_that_stutters_loses_no_key_and_repeats_none() {
        let mut c = Chair::default();
        let jump = Word::Keys(Input { walk: 1, jump: true, jump_held: true, ..Input::default() }, false).pack();
        let walk = Word::Keys(Input { walk: 1, ..Input::default() }, false).pack();
        listen(&mut c, &[jump, walk].concat());
        assert!(c.keys.jump && c.keys.walk == 1);
        listen(&mut c, &[]);
        assert!(!c.keys.jump && !c.keys.jump_held && c.keys.walk == 1);
        // Nobody walks on for ever once the line is dead.
        for _ in 0..LET_GO {
            listen(&mut c, &[]);
        }
        assert_eq!(c.keys, Input::default());
    }
}
