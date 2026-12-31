//! Makes bytes fewer: every bit is guessed from those before it, and the better
//! the guess, the less room it takes. It comes in pieces, and a piece's bytes
//! are taken to be pairs, each byte much like the one two before it.

/// How likely each bit is to be set, for every byte that can come before it.
struct Guess {
    odds: Vec<u16>,
    /// The two bytes before, and whether the next is a pair's first.
    before: [u8; 2],
    first: bool,
}

impl Guess {
    fn new() -> Guess {
        Guess { odds: vec![1 << 15; 512 * 256], before: [0; 2], first: true }
    }

    fn piece(&mut self) {
        (self.before, self.first) = ([0; 2], true);
    }

    /// Where the guesses for the next byte begin.
    fn row(&self) -> usize {
        // A pair's second byte goes with its first.
        (self.before[self.first as usize] as usize + self.first as usize * 256) * 256
    }

    fn seen(&mut self, b: u8) {
        (self.before, self.first) = ([b, self.before[0]], !self.first);
    }

    fn learn(&mut self, i: usize, bit: bool) {
        let p = &mut self.odds[i];
        if bit { *p += (65535 - *p) >> 4 } else { *p -= *p >> 4 }
    }

    /// Splits what is left of the range in two.
    fn split(&self, i: usize, (lo, hi): (u32, u32)) -> u32 {
        let odds = (self.odds[i] >> 4).clamp(1, 4094) as u32;
        lo + ((hi - lo) >> 12) * odds
    }
}

pub struct Squeeze {
    guess: Guess,
    range: (u32, u32),
    out: Vec<u8>,
}

impl Squeeze {
    pub fn new() -> Squeeze {
        Squeeze { guess: Guess::new(), range: (0, u32::MAX), out: Vec::new() }
    }

    /// How many bytes it has come to so far.
    pub fn len(&self) -> usize {
        self.out.len() + 4
    }

    pub fn put(&mut self, piece: &[u8]) {
        self.guess.piece();
        for &b in piece {
            let (row, mut node) = (self.guess.row(), 1);
            for k in (0..8).rev() {
                let bit = b >> k & 1 != 0;
                let mid = self.guess.split(row + node, self.range);
                if bit { self.range.1 = mid } else { self.range.0 = mid + 1 }
                self.guess.learn(row + node, bit);
                node = node * 2 + bit as usize;
                while (self.range.0 ^ self.range.1) >> 24 == 0 {
                    self.out.push((self.range.1 >> 24) as u8);
                    self.range = (self.range.0 << 8, self.range.1 << 8 | 255);
                }
            }
            self.guess.seen(b);
        }
    }

    pub fn finish(mut self) -> Vec<u8> {
        self.out.extend(self.range.0.to_be_bytes());
        self.out
    }
}

/// The way back.
pub struct Swell {
    guess: Guess,
    range: (u32, u32),
    at: u32,
    from: Vec<u8>,
    /// How many of those bytes were looked at.
    read: usize,
}

impl Swell {
    pub fn new(from: Vec<u8>) -> Swell {
        let mut s = Swell { guess: Guess::new(), range: (0, u32::MAX), at: 0, from, read: 0 };
        for _ in 0..4 {
            s.pull();
        }
        s
    }

    fn pull(&mut self) {
        let b = self.from.get(self.read).copied().unwrap_or(0);
        (self.at, self.read) = (self.at << 8 | b as u32, self.read + 1);
    }

    pub fn piece(&mut self) {
        self.guess.piece();
    }

    /// The next byte of this piece.
    pub fn byte(&mut self) -> u8 {
        let (row, mut node) = (self.guess.row(), 1);
        while node < 256 {
            let mid = self.guess.split(row + node, self.range);
            let bit = self.at <= mid;
            if bit { self.range.1 = mid } else { self.range.0 = mid + 1 }
            self.guess.learn(row + node, bit);
            node = node * 2 + bit as usize;
            while (self.range.0 ^ self.range.1) >> 24 == 0 {
                self.range = (self.range.0 << 8, self.range.1 << 8 | 255);
                self.pull();
            }
        }
        self.guess.seen(node as u8);
        node as u8
    }

    pub fn is_empty(&self) -> bool {
        self.read >= self.from.len()
    }
}
