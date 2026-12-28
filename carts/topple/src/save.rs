//! What is kept: how far one has come, the best of each tower, and settings.

use crate::gen::TOWERS;

const MARK: &[u8; 4] = b"TOP1";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Kept {
    /// How fast the head turns.
    pub speed: f32,
    pub upside: bool,
    pub music: bool,
    /// How many towers are open.
    pub open: usize,
    /// The best score and the shortest time, in ticks, of each; 0 for none.
    pub best: [(u32, u32); TOWERS],
}

impl Default for Kept {
    fn default() -> Kept {
        Kept { speed: 1.0, upside: false, music: true, open: 1, best: [(0, 0); TOWERS] }
    }
}

impl Kept {
    pub fn write(&self) -> Vec<u8> {
        let mut out = MARK.to_vec();
        let mut n = |v: u32| out.extend(v.to_le_bytes());
        n(self.speed.to_bits());
        n(self.upside as u32 | (self.music as u32) << 1);
        n(self.open as u32);
        for (s, t) in self.best {
            n(s);
            n(t);
        }
        out
    }

    pub fn read(b: &[u8]) -> Option<Kept> {
        let mut words = b.strip_prefix(MARK)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        let mut k = Kept { speed: f32::from_bits(words.next()?).clamp(0.2, 3.0), ..Kept::default() };
        if !k.speed.is_finite() {
            k.speed = 1.0;
        }
        let flags = words.next()?;
        (k.upside, k.music) = (flags & 1 != 0, flags & 2 != 0);
        k.open = (words.next()? as usize).clamp(1, TOWERS);
        for b in &mut k.best {
            *b = (words.next()?, words.next()?);
        }
        Some(k)
    }

    /// Notes a tower that was got out of. True if that is a new best.
    pub fn note(&mut self, n: usize, score: u32, time: u32) -> bool {
        self.open = self.open.max((n + 2).min(TOWERS));
        let b = &mut self.best[n];
        let better = score > b.0;
        b.0 = b.0.max(score);
        b.1 = if b.1 == 0 { time } else { b.1.min(time) };
        better
    }
}
