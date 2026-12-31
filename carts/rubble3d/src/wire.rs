//! What players who are together send one another: a few bytes for each tick,
//! and for the few things that aren't keys. Whatever comes in may be from
//! anybody, so nothing that makes no sense gets through.

use crate::arms::CLASSES;
use crate::party::SEATS;
use crate::run::Input;

/// Bytes in a packet.
pub const LONG: usize = 16;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Word {
    Keys(Input),
    /// Who they want to play as.
    Join(usize),
    /// By waystone to a land and how far down.
    Travel(usize, u32),
    Draught,
    /// The first player only: to go on once the last of them all is dead.
    Stay,
}

impl Word {
    pub fn pack(self) -> [u8; LONG] {
        let mut b = [0; LONG];
        match self {
            Word::Keys(i) => {
                let bits = [i.jump, i.dodge, i.strike, i.special, i.tool, i.swap, i.take, i.leave, i.hold, i.away, i.first];
                let bits = bits.iter().enumerate().fold(0u16, |n, (k, on)| n | (*on as u16) << k);
                b[1..3].copy_from_slice(&bits.to_le_bytes());
                b[3] = i.pick.map_or(0, |k| k as u8 + 1);
                b[4] = (i.ahead * 100.0) as i8 as u8;
                b[5] = (i.side * 100.0) as i8 as u8;
                b[8..12].copy_from_slice(&i.yaw.to_le_bytes());
                b[12..16].copy_from_slice(&i.pitch.to_le_bytes());
            }
            Word::Join(class) => (b[0], b[1]) = (1, class as u8),
            Word::Travel(land, depth) => {
                (b[0], b[1]) = (2, land as u8);
                b[4..8].copy_from_slice(&depth.to_le_bytes());
            }
            Word::Draught => b[0] = 3,
            Word::Stay => b[0] = 4,
        }
        b
    }

    pub fn unpack(b: &[u8]) -> Option<Word> {
        let b: &[u8; LONG] = b.try_into().ok()?;
        let float = |k: usize, most: f32| Some(f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]])).filter(|v| v.abs() < most).unwrap_or(0.0);
        Some(match b[0] {
            0 => {
                let bits = u16::from_le_bytes([b[1], b[2]]);
                let on = |k: u16| bits >> k & 1 != 0;
                let axis = |v: u8| (v as i8 as f32 / 100.0).clamp(-1.0, 1.0);
                Word::Keys(Input {
                    ahead: axis(b[4]), side: axis(b[5]), yaw: float(8, 1e5), pitch: float(12, 1.6),
                    jump: on(0), dodge: on(1), strike: on(2), special: on(3), tool: on(4), swap: on(5), take: on(6), leave: on(7), hold: on(8), away: on(9), first: on(10),
                    pick: (1..=3).contains(&b[3]).then(|| b[3] as usize - 1),
                })
            }
            1 if (b[1] as usize) < CLASSES.len() => Word::Join(b[1] as usize),
            2 if b[1] < 7 => Word::Travel(b[1] as usize, u32::from_le_bytes([b[4], b[5], b[6], b[7]])),
            3 => Word::Draught,
            4 => Word::Stay,
            _ => return None,
        })
    }
}

/// What everybody knows of whoever sits in a seat.
#[derive(Clone, Copy, Default)]
pub struct Chair {
    pub taken: bool,
    pub token: u32,
    /// The class they want to join as.
    pub wants: Option<usize>,
    /// What they press in this tick, and go on pressing until they say more.
    pub keys: Input,
    pub held: Input,
    /// Ticks since they last said anything.
    quiet: u32,
}

/// Ticks of silence before their hands are taken off the keys.
const LET_GO: u32 = 45;

impl Chair {
    pub fn sit(&mut self, token: u32) {
        *self = Chair { taken: true, token, keys: self.keys, held: self.held, ..Chair::default() };
    }

    /// The ticks that came in since the last one, as one. Usually that is one,
    /// but a line can stutter: no key press may be lost, and none happen twice.
    fn hear(&mut self, packets: impl Iterator<Item = Input>) {
        self.quiet += 1;
        if self.quiet > LET_GO {
            self.held = Input { yaw: self.held.yaw, pitch: self.held.pitch, first: self.held.first, ..Input::default() };
        }
        self.keys = self.held;
        for (n, i) in packets.enumerate() {
            let k = if n == 0 { Input::default() } else { self.keys };
            self.keys = Input {
                jump: k.jump | i.jump,
                dodge: k.dodge | i.dodge,
                strike: k.strike | i.strike,
                special: k.special | i.special,
                tool: k.tool | i.tool,
                swap: k.swap | i.swap,
                take: k.take | i.take,
                leave: k.leave | i.leave,
                pick: k.pick.or(i.pick),
                ..i
            };
            self.held = Input { tool: false, swap: false, take: false, leave: false, pick: None, ..i };
            self.quiet = 0;
        }
    }
}

/// What a seat's packets for a tick come to: its keys go to the chair, and the
/// rest is returned.
pub fn listen(chair: &mut Chair, bytes: &[u8]) -> Vec<Word> {
    let words = || bytes.chunks(LONG).filter_map(Word::unpack);
    chair.hear(words().filter_map(|w| if let Word::Keys(i) = w { Some(i) } else { None }));
    words().filter(|w| !matches!(w, Word::Keys(..))).collect()
}

const _: () = assert!(SEATS <= 8);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_packed_comes_out_the_same() {
        let input = Input { ahead: -1.0, side: 0.5, yaw: -3.5, pitch: 0.7, jump: true, hold: true, first: true, pick: Some(2), ..Input::default() };
        for w in [Word::Keys(input), Word::Keys(Input::default()), Word::Join(3), Word::Travel(6, 12), Word::Draught, Word::Stay] {
            assert_eq!(Word::unpack(&w.pack()), Some(w));
        }
    }

    #[test]
    fn nonsense_does_not_get_through() {
        assert_eq!(Word::unpack(&[1; 5]), None);
        assert_eq!(Word::unpack(&Word::Join(200).pack()), None);
        let mut b = Word::Keys(Input { yaw: f32::NAN, ..Input::default() }).pack();
        (b[3], b[4]) = (99, 128);
        let Some(Word::Keys(i)) = Word::unpack(&b) else { panic!() };
        assert_eq!((i.pick, i.ahead, i.yaw), (None, -1.0, 0.0));
    }

    #[test]
    fn a_line_that_stutters_loses_no_key_and_repeats_none() {
        let mut c = Chair::default();
        let take = Word::Keys(Input { ahead: 1.0, take: true, ..Input::default() }).pack();
        let walk = Word::Keys(Input { ahead: 1.0, ..Input::default() }).pack();
        listen(&mut c, &[take, walk].concat());
        assert!(c.keys.take && c.keys.ahead == 1.0);
        listen(&mut c, &[]);
        assert!(!c.keys.take && c.keys.ahead == 1.0);
        // Nobody walks on for ever once the line is dead.
        for _ in 0..LET_GO {
            listen(&mut c, &[]);
        }
        assert_eq!(c.keys, Input::default());
    }
}
