//! The fourteenth of September: a room, one question, and a recording. No
//! console calls. It can't go wrong. The recording goes on for as long as you
//! hold your breath for it, and stops when you stop.

use crate::script::{self, Heard, Who};
use crate::score::{Note, TUNE};

/// Where each line of the tune begins, and its end.
pub const VERSES: [usize; 5] = [0, 6, 11, 17, 21];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    /// Things are being said, up to the question.
    Asked,
    /// It has been answered, one way or the other.
    Answered,
    Tape,
    /// It has all been heard. You can let go when you like.
    Heard,
    After,
    Over,
}

pub struct Hearing {
    pub part: Part,
    /// The thing on the tape that is being heard, and frames of it so far.
    pub at: usize,
    pub k: u32,
    pub listening: bool,
    /// A line of the tune to begin, for whoever plays it: which note.
    pub note: Option<Note>,
    next_note: (usize, u32),
    /// Frames of the tape gone by: how far along the trace is.
    pub heard: u32,
}

/// How long something on the tape goes on: long enough to be read twice.
pub fn lasts(h: &Heard) -> u32 {
    match h {
        Heard::Said(who, l) => (if *who == Who::None { 120 } else { 80 }) + l.len() as u32 * 4,
        Heard::Song { lines, .. } => TUNE[..VERSES[*lines]].iter().map(|n| n.1 as u32).sum::<u32>() + 60,
    }
}

impl Hearing {
    pub fn new() -> Hearing {
        Hearing { part: Part::Asked, at: 0, k: 0, listening: false, note: None, next_note: (0, 0), heard: 0 }
    }
    pub fn now(&self) -> &'static (&'static str, Heard) {
        &script::TAPE[self.at]
    }
    /// How loud it is just now, 0 to 1, for the trace.
    pub fn loud(&self) -> f32 {
        match &self.now().1 {
            _ if self.part != Part::Tape => 0.0,
            Heard::Said(Who::None, _) => 0.16,
            Heard::Said(who, l) => {
                let far = if *who == Who::Ellis && self.at < 8 { 0.3 } else { 0.75 };
                if self.k < 30 + l.len() as u32 * 3 { far } else { 0.08 }
            }
            Heard::Song { both, .. } => if *both { 1.0 } else { 0.6 },
        }
    }
    /// Whatever was being said has been said.
    pub fn said(&mut self) {
        self.part = match self.part {
            Part::Answered => Part::Tape,
            Part::After => Part::Over,
            p => p,
        };
    }
    pub fn answer(&mut self) {
        self.part = Part::Answered;
    }
    /// A frame, with X down or not.
    pub fn update(&mut self, held: bool) {
        self.note = None;
        self.listening = held && matches!(self.part, Part::Tape | Part::Heard);
        match self.part {
            Part::Tape if self.listening => {
                if let Heard::Song { lines, .. } = &self.now().1 {
                    let (n, wait) = self.next_note;
                    if wait > 0 {
                        self.next_note.1 -= 1;
                    } else if n < VERSES[*lines] {
                        self.note = Some(TUNE[n]);
                        self.next_note = (n + 1, TUNE[n].1 as u32 - 1);
                    }
                }
                self.k += 1;
                self.heard += 1;
                if self.k >= lasts(&self.now().1) {
                    if self.at + 1 < script::TAPE.len() {
                        (self.at, self.k, self.next_note) = (self.at + 1, 0, (0, 0));
                    } else {
                        self.part = Part::Heard;
                    }
                }
            }
            Part::Heard if !held => self.part = Part::After,
            _ => {}
        }
    }
}

impl Default for Hearing {
    fn default() -> Hearing {
        Hearing::new()
    }
}
