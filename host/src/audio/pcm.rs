//! Sample memory: short recordings a cart uploads into numbered slots, for
//! any channel to play.

/// How many samples can be loaded at once.
pub const SLOTS: usize = 64;
/// Sample memory in bytes, shared by all slots: 47 s of 8-bit sound at 11 kHz.
pub const SAMPLE_RAM: usize = 512 * 1024;

pub const PCM_8BIT: i32 = 0;
pub const PCM_4BIT: i32 = 1;

#[derive(Clone)]
pub struct Sample {
    pub format: i32,
    /// The bytes as uploaded: what counts against the budget and is saved.
    pub raw: Vec<u8>,
    pub pcm: Vec<i16>,
}

#[derive(Clone)]
pub struct Bank {
    pub slots: Vec<Option<Sample>>,
}

impl Default for Bank {
    fn default() -> Self {
        Bank { slots: vec![None; SLOTS] }
    }
}

impl Bank {
    pub fn used(&self) -> usize {
        self.slots.iter().flatten().map(|s| s.raw.len()).sum()
    }

    pub fn get(&self, slot: usize) -> Option<&Sample> {
        self.slots.get(slot)?.as_ref()
    }

    /// Fill a slot, replacing what was there. No bytes frees it.
    pub fn load(&mut self, slot: i32, raw: &[u8], format: i32) -> Result<(), String> {
        let used = self.used();
        let Some(place) = usize::try_from(slot).ok().and_then(|s| self.slots.get_mut(s)) else {
            return Err(format!("no sample slot {slot} (they are 0-{})", SLOTS - 1));
        };
        if raw.is_empty() {
            *place = None;
            return Ok(());
        }
        let room = SAMPLE_RAM - (used - place.as_ref().map_or(0, |s| s.raw.len()));
        if raw.len() > room {
            return Err(format!("no room for a sample of {} bytes ({room} of {SAMPLE_RAM} free)", raw.len()));
        }
        let pcm = match format {
            PCM_8BIT => raw.iter().map(|&b| (b as i8 as i16) << 8).collect(),
            PCM_4BIT => unpack4(raw),
            _ => return Err(format!("no sample format {format}")),
        };
        *place = Some(Sample { format, raw: raw.to_vec(), pcm });
        Ok(())
    }
}

/// Decode IMA ADPCM: 4 bits a sample, low nibble first, no header.
fn unpack4(raw: &[u8]) -> Vec<i16> {
    const MOVE: [i32; 8] = [-1, -1, -1, -1, 2, 4, 6, 8];
    let (mut at, mut index) = (0i32, 0i32);
    raw.iter()
        .flat_map(|b| [b & 15, b >> 4])
        .map(|code| {
            let step = STEPS[index as usize] as i32;
            let mut d = step >> 3;
            for (bit, part) in [(4, step), (2, step >> 1), (1, step >> 2)] {
                if code & bit != 0 {
                    d += part;
                }
            }
            at = (if code & 8 != 0 { at - d } else { at + d }).clamp(-32768, 32767);
            index = (index + MOVE[(code & 7) as usize]).clamp(0, 88);
            at as i16
        })
        .collect()
}

#[rustfmt::skip]
const STEPS: [i16; 89] = [
    7, 8, 9, 10, 11, 12, 13, 14, 16, 17, 19, 21, 23, 25, 28, 31, 34, 37, 41, 45, 50, 55, 60, 66,
    73, 80, 88, 97, 107, 118, 130, 143, 157, 173, 190, 209, 230, 253, 279, 307, 337, 371, 408,
    449, 494, 544, 598, 658, 724, 796, 876, 963, 1060, 1166, 1282, 1411, 1552, 1707, 1878, 2066,
    2272, 2499, 2749, 3024, 3327, 3660, 4026, 4428, 4871, 5358, 5894, 6484, 7132, 7845, 8630,
    9493, 10442, 11487, 12635, 13899, 15289, 16818, 18500, 20350, 22385, 24623, 27086, 29794, 32767,
];

/// Interpolate between pixels of sound instead of holding each one.
pub const SMOOTH: i32 = 1;
pub const LOOP: i32 = 2;
/// Loop there and back rather than round.
pub const PINGPONG: i32 = 4;
/// Play as if the sample had been stored backwards.
pub const REVERSE: i32 = 8;

/// How one channel plays a sample.
#[derive(Clone)]
pub struct Player {
    pub slot: usize,
    /// Samples per cycle of the note, so that `freq` can mean pitch.
    pub cycle: f32,
    pub flags: i32,
    pub from: u32,
    pub to: u32,
    pub offset: u32,

    /// Samples played since the start, not folded back into the loop.
    pub pos: f64,
    /// Samples since a one-shot ran out.
    pub ended: u32,
}

impl Default for Player {
    fn default() -> Self {
        Player { slot: 0, cycle: 1.0, flags: 0, from: 0, to: u32::MAX, offset: 0, pos: 0.0, ended: 0 }
    }
}

impl Player {
    /// Loop between two points, or with nothing between them don't.
    pub fn set_loop(&mut self, from: i32, to: i32) {
        (self.from, self.to) = (from.max(0) as u32, to.max(0) as u32);
        if self.to > self.from {
            self.flags |= LOOP;
        } else {
            self.flags &= !(LOOP | PINGPONG);
        }
    }

    fn region(&self, len: usize) -> Option<(i64, i64)> {
        let (a, b) = (self.from as i64, (self.to as i64).min(len as i64));
        (self.flags & LOOP != 0 && b > a).then_some((a, b))
    }

    /// Which of the recording's samples is the `k`th to be heard.
    fn place(&self, len: usize, k: i64) -> i64 {
        let Some((a, b)) = self.region(len).filter(|&(_, b)| k >= b) else { return k };
        let n = b - a;
        let trip = if self.flags & PINGPONG != 0 { 2 * n } else { n };
        let mut j = k - a;
        if j >= 4 * trip {
            j %= trip;
        }
        while j >= trip {
            j -= trip;
        }
        if j < n { a + j } else { b - 1 - (j - n) }
    }

    /// The sound `k` samples into the note, 0 outside the recording.
    pub fn at(&self, pcm: &[i16], k: i64) -> f32 {
        let k = self.place(pcm.len(), k);
        let k = if self.flags & REVERSE != 0 { pcm.len() as i64 - 1 - k } else { k };
        usize::try_from(k).ok().and_then(|k| pcm.get(k)).map_or(0.0, |&s| s as f32 / 32768.0)
    }

    /// Like `at`, between samples: a cubic through the four nearest.
    pub fn between(&self, pcm: &[i16], pos: f64) -> f32 {
        let k = super::floor(pos);
        let t = (pos - k as f64) as f32;
        let [a, b, c, d] = std::array::from_fn(|i| self.at(pcm, k + i as i64 - 1));
        let (c1, c2, c3) = (0.5 * (c - a), a - 2.5 * b + 2.0 * c - 0.5 * d, 0.5 * (d - a) + 1.5 * (b - c));
        ((c3 * t + c2) * t + c1) * t + b
    }

    /// Move on by `step` samples.
    pub fn advance(&mut self, len: usize, step: f64) {
        self.pos += step;
        match self.region(len) {
            Some((a, b)) => {
                // Drop whole trips there and back, which sound no different.
                let trip = 2.0 * (b - a) as f64;
                if self.pos >= b as f64 + trip {
                    self.pos -= ((self.pos - b as f64) / trip).floor() * trip;
                }
                self.ended = 0;
            }
            None if self.pos >= len as f64 => self.ended += 1,
            None => self.ended = 0,
        }
    }
}
