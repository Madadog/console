//! The patchable half of a channel: things that move (two LFOs, a spare
//! envelope, a step sequencer, a knob, noise, other channels) and the cords
//! that carry their movement to the things worth moving.

use super::VOICES;

pub const LFOS: usize = 2;
/// Cords that can be plugged into one channel.
pub const CORDS: usize = 8;
pub const MAX_STEPS: usize = 32;
/// A sequencer step that lets go of the note.
pub const REST: i8 = -128;
pub const SEQ_LOOP: i32 = 1;
/// Strike the envelopes again on every step.
pub const SEQ_PLUCK: i32 = 2;

/// What a cord can carry. A second source times the first goes in the next
/// byte up, plus one: `a | (b + 1) << 8`.
pub mod src {
    pub const LFO_A: usize = 0;
    pub const LFO_B: usize = 1;
    pub const ENV: usize = 2;
    pub const ENV2: usize = 3;
    pub const SEQ: usize = 4;
    pub const KNOB: usize = 5;
    pub const PITCH: usize = 6;
    pub const RAND: usize = 7;
    pub const NOISE: usize = 8;
    /// Channel n's sound, before its volume and pan.
    pub const CHANNEL: usize = 16;
    /// Channel n's envelope.
    pub const ENV_OF: usize = 24;
    pub const COUNT: usize = 32;
}

/// Where a cord can go.
pub mod dst {
    /// In octaves.
    pub const PITCH: usize = 0;
    /// In cycles, or whole samples for a sample: FM as digital synths do it.
    pub const PHASE: usize = 1;
    pub const SHAPE: usize = 2;
    pub const LEVEL: usize = 3;
    pub const RING: usize = 4;
    pub const PAN: usize = 5;
    /// In octaves.
    pub const CUTOFF: usize = 6;
    pub const RESONANCE: usize = 7;
    pub const DRIVE: usize = 8;
    pub const CRUSH: usize = 9;
    pub const SEND: usize = 10;
    /// Speed of LFO A, in octaves.
    pub const LFO_RATE: usize = 11;
    pub const COUNT: usize = 12;
}

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Stage {
    #[default]
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

/// An ADSR envelope.
#[derive(Clone, Copy)]
pub struct Env {
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub stage: Stage,
    pub now: f32,
    pub release_from: f32,
}

impl Default for Env {
    fn default() -> Self {
        Env { attack: 0.002, decay: 0.0, sustain: 1.0, release: 0.03, stage: Stage::Idle, now: 0.0, release_from: 0.0 }
    }
}

impl Env {
    pub fn set(&mut self, a: f32, d: f32, s: f32, r: f32) {
        [self.attack, self.decay, self.release] = [a, d, r].map(|x| x.clamp(0.0, 30.0));
        self.sustain = s.clamp(0.0, 1.0);
    }

    pub fn on(&mut self) {
        self.stage = Stage::Attack;
    }

    pub fn off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            self.release_from = self.now;
        }
    }

    /// Move on by some samples, at most a stage at a time.
    pub fn step(&mut self, samples: u32) -> f32 {
        let dt = samples as f32 / super::RATE as f32;
        match self.stage {
            Stage::Idle => self.now = 0.0,
            Stage::Attack => {
                self.now += if self.attack > dt { dt / self.attack } else { 1.0 };
                if self.now >= 1.0 {
                    self.now = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let s = self.sustain.clamp(0.0, 1.0);
                self.now -= if self.decay > dt { (1.0 - s) * dt / self.decay } else { 1.0 };
                if self.now <= s {
                    self.now = s;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.now = self.sustain.clamp(0.0, 1.0),
            Stage::Release => {
                self.now -= if self.release > dt { self.release_from * dt / self.release } else { 1.0 };
                if self.now <= 0.0 {
                    self.now = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.now
    }
}

/// `sin(2π · phase/2³²)`, within 0.001.
pub fn sine(phase: u32) -> f32 {
    let x = phase as i32 as f32 / 2147483648.0;
    let y = 4.0 * x * (1.0 - x.abs());
    0.225 * (y * y.abs() - y) + y
}

/// 2 to the `x`, within a millionth, for -40 to 40.
pub fn exp2(x: f32) -> f32 {
    let x = x.clamp(-40.0, 40.0);
    let whole = x as i32 - (x < 0.0) as i32;
    let f = x - whole as f32;
    let p = 1.0 + f * (std::f32::consts::LN_2 + f * (0.240_226_5 + f * (0.055_504_1 + f * (0.009_618_1 + f * (0.001_333_4 + f * 0.000_154_7)))));
    p * f32::from_bits(((whole + 127) as u32) << 23)
}

/// A step that would click takes this long instead, in seconds.
const SLEW: f32 = 0.001;

#[derive(Clone, Copy, Default)]
pub struct Lfo {
    pub shape: i32,
    pub hz: f32,
    /// Where in the cycle a note starts it; negative leaves it running.
    pub start: f32,
    pub phase: u32,
    /// The random shapes' last value and next.
    pub from: f32,
    pub to: f32,
}

impl Lfo {
    pub fn strike(&mut self, rng: &mut u32) {
        if self.start >= 0.0 {
            self.phase = (self.start.fract() as f64 * 4294967296.0) as u32;
            self.from = self.to;
            self.to = random(rng);
        }
    }

    pub fn value(&self) -> f32 {
        let x = self.phase as f32 / 4294967296.0;
        let triangle = if x < 0.25 {
            4.0 * x
        } else if x < 0.75 {
            2.0 - 4.0 * x
        } else {
            4.0 * x - 4.0
        };
        match self.shape {
            1 => triangle,
            2 => 2.0 * x - 1.0,
            3 => 1.0 - 2.0 * x,
            4 => (triangle / (2.0 * self.hz * SLEW).clamp(1e-6, 0.25)).clamp(-1.0, 1.0),
            5 => self.from + (self.to - self.from) * (x / (self.hz * SLEW).clamp(1e-6, 0.5)).min(1.0),
            6 => self.from + (self.to - self.from) * x * x * (3.0 - 2.0 * x),
            _ => sine(self.phase),
        }
    }

    /// Move on by some samples, `faster` times as fast as set.
    pub fn advance(&mut self, samples: u32, faster: f32, rng: &mut u32) {
        // No more than half a cycle at once, or it would seem to go backwards.
        let turn = (self.hz * faster * samples as f32 / super::RATE as f32).min(0.5);
        let (next, wrapped) = self.phase.overflowing_add((turn * 4294967296.0) as u32);
        self.phase = next;
        if wrapped {
            self.from = self.to;
            self.to = random(rng);
        }
    }
}

/// The next number in -1..1 from a xorshift generator.
pub fn random(rng: &mut u32) -> f32 {
    *rng ^= *rng << 13;
    *rng ^= *rng >> 17;
    *rng ^= *rng << 5;
    *rng as i32 as f32 / 2147483648.0
}

#[derive(Clone, Copy, Default)]
pub struct Seq {
    pub steps: [i8; MAX_STEPS],
    pub len: usize,
    pub hz: f32,
    pub flags: i32,
    pub at: usize,
    pub phase: u32,
    pub running: bool,
    /// The last step that wasn't a rest, in octaves.
    pub value: f32,
}

/// What a sequencer wants done to the note.
pub enum Beat {
    None,
    Strike,
    Rest,
    End,
}

impl Seq {
    /// Go to the first step.
    pub fn restart(&mut self) {
        self.running = self.len > 0;
        (self.at, self.phase) = (0, 0);
        self.read();
    }

    fn read(&mut self) -> Beat {
        match self.steps[self.at] {
            REST => Beat::Rest,
            s => {
                self.value = s as f32 / 12.0;
                Beat::Strike
            }
        }
    }

    pub fn advance(&mut self) -> Beat {
        let (next, wrapped) = self.phase.overflowing_add((self.hz * (4294967296.0 / super::RATE as f32)) as u32);
        self.phase = next;
        if !wrapped {
            return Beat::None;
        }
        self.at += 1;
        if self.at >= self.len {
            self.at = 0;
            if self.flags & SEQ_LOOP == 0 {
                self.running = false;
                return Beat::End;
            }
        }
        let beat = self.read();
        if self.flags & SEQ_PLUCK != 0 { beat } else { Beat::None }
    }
}

#[derive(Clone, Copy, Default)]
pub struct Cord {
    pub src: i32,
    pub dst: i32,
    pub amount: f32,
}

impl Cord {
    /// The two sources multiplied together; the second may be missing.
    pub fn sources(&self) -> (usize, Option<usize>) {
        ((self.src & 0xFF) as usize, ((self.src >> 8) as usize).checked_sub(1))
    }

    pub fn valid(&self) -> bool {
        let real = |s: usize| s <= src::NOISE || (src::CHANNEL..src::CHANNEL + VOICES).contains(&s) || (src::ENV_OF..src::COUNT).contains(&s);
        let (a, b) = self.sources();
        self.src >= 0 && real(a) && b.is_none_or(real) && (0..dst::COUNT as i32).contains(&self.dst)
    }
}

/// All the cords into one channel.
#[derive(Clone, Copy, Default)]
pub struct Patch {
    pub cords: [Cord; CORDS],
    pub len: usize,
    /// One bit for each source any cord uses, so the rest need no working out.
    pub uses: u32,
    /// And one for each destination.
    pub reaches: u32,
}

impl Patch {
    /// Plug in a cord, change the amount of one, or with 0 pull it out.
    pub fn plug(&mut self, cord: Cord) -> bool {
        if !cord.valid() {
            return false;
        }
        let same = self.cords[..self.len].iter().position(|c| (c.src, c.dst) == (cord.src, cord.dst));
        match same {
            Some(i) if cord.amount == 0.0 => {
                self.cords.copy_within(i + 1..self.len, i);
                self.len -= 1;
            }
            Some(i) => self.cords[i] = cord,
            None if cord.amount == 0.0 => {}
            None if self.len == CORDS => return false,
            None => {
                self.cords[self.len] = cord;
                self.len += 1;
            }
        }
        self.uses = self.cords[..self.len].iter().fold(0, |m, c| {
            let (a, b) = c.sources();
            m | 1 << a | b.map_or(0, |b| 1 << b)
        });
        self.reaches = self.cords[..self.len].iter().fold(0, |m, c| m | 1 << c.dst);
        true
    }
}
