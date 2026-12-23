//! Sound chip: eight voices, each a wavetable, noise or a recording, through
//! crush and drive, a resonant state-variable filter, an ADSR envelope,
//! volume and pan, and from there to the mix and a shared tape echo. Cords
//! from modulators or other voices can move most of it (`modular.rs`).
//!
//! Oscillators are band-limited. Both kinds produce a step signal (a wavetable
//! is played as a staircase, as on classic wave channels; noise is the output
//! of an LFSR), and every step is drawn as a band-limited step (BLEP): a
//! windowed-sinc step placed at the exact fractional time of the step. That
//! keeps the chip character while removing the aliasing a naive chip
//! produces. The price is `BLEP_HALF` samples of latency.

use std::f64::consts::PI;
use std::sync::OnceLock;

pub mod echo;
pub mod modular;
pub mod pcm;

use echo::{saturate, settle, Echo};
use modular::{dst, exp2, random, sine, src, Beat, Cord, Env, CORDS, Lfo, Patch, Seq, Stage, LFOS, MAX_STEPS};
use pcm::{Bank, Player};

pub const RATE: u32 = 48_000;
pub const VOICES: usize = 8;
pub const MAX_WAVE: usize = 64;

/// Half the BLEP kernel length, in samples (also the added latency).
const BLEP_HALF: usize = 16;
pub const BLEP_TAPS: usize = 2 * BLEP_HALF;
const BLEP_BUF: usize = 256;
/// Fractional-time resolution of the BLEP table.
const BLEP_PHASES: usize = 64;
/// How long a silent voice is run on for, to let its last steps out.
const SETTLE: u32 = 256;
/// Noise clocks faster than this are capped: beyond it noise is white anyway.
const MAX_NOISE_CLOCK: f64 = 4.0 * RATE as f64;

// ------------------------------------------------------------------ BLEP

/// Residual of a band-limited unit step against the naive step, tabulated as
/// `[phase][tap]`: the correction to add `tap - BLEP_HALF + phase/PHASES`
/// samples after a step.
fn blep_table() -> &'static [[f32; BLEP_TAPS]] {
    static TABLE: OnceLock<Vec<[f32; BLEP_TAPS]>> = OnceLock::new();
    TABLE.get_or_init(|| {
        // Kaiser-windowed sinc low-pass. With 32 taps and beta 8 the stopband
        // starts near Nyquist and sits below -80 dB.
        let half = BLEP_HALF as f64;
        let cutoff = 0.42; // cycles per sample
        let beta = 8.0;
        let i0 = |x: f64| {
            let (mut sum, mut term, mut k) = (1.0, 1.0, 1.0);
            while term > 1e-12 * sum {
                term *= (x / (2.0 * k)) * (x / (2.0 * k));
                sum += term;
                k += 1.0;
            }
            sum
        };
        let h = |t: f64| {
            if t.abs() >= half {
                return 0.0;
            }
            let x = 2.0 * cutoff * t;
            let sinc = if x.abs() < 1e-9 { 1.0 } else { (PI * x).sin() / (PI * x) };
            let r = t / half;
            sinc * i0(beta * (1.0 - r * r).sqrt()) / i0(beta)
        };
        // Integrate h on a fine grid to get the band-limited step.
        let sub = 512;
        let n = 2 * BLEP_HALF * sub;
        let mut integral = vec![0.0f64; n + 1];
        for k in 0..n {
            let t0 = -half + k as f64 / sub as f64;
            let t1 = t0 + 1.0 / sub as f64;
            integral[k + 1] = integral[k] + (h(t0) + 4.0 * h((t0 + t1) / 2.0) + h(t1)) / (6.0 * sub as f64);
        }
        let total = integral[n];
        let step = |x: f64| {
            let pos = ((x + half) * sub as f64).clamp(0.0, n as f64);
            let k = (pos as usize).min(n - 1);
            let f = pos - k as f64;
            (integral[k] * (1.0 - f) + integral[k + 1] * f) / total
        };
        (0..=BLEP_PHASES)
            .map(|p| {
                let u = p as f64 / BLEP_PHASES as f64;
                let mut row = [0.0f32; BLEP_TAPS];
                for (i, r) in row.iter_mut().enumerate() {
                    let x = i as f64 - half + u;
                    // Decide by tap, not by x: at u = 1 the tap before the
                    // step has x = 0 but must still take the left-hand limit,
                    // or interpolation across rows would jump by a whole step.
                    let naive = if i >= BLEP_HALF { 1.0 } else { 0.0 };
                    *r = (step(x) - naive) as f32;
                }
                row
            })
            .collect()
    })
}

/// Turns a step signal into a band-limited one, `BLEP_HALF` samples late.
#[derive(Clone)]
pub struct Blep {
    /// Samples being put together: those from `BLEP_HALF` before `n`, which
    /// is the next to be pushed, to `BLEP_HALF` after. They move along the
    /// buffer, and back to its start when they reach the end.
    buf: [f32; BLEP_BUF],
    n: usize,
}

impl Default for Blep {
    fn default() -> Self {
        Blep { buf: [0.0; BLEP_BUF], n: BLEP_HALF }
    }
}

impl Blep {
    /// A step of height `delta` that happened `u` samples (0..1) before the
    /// sample about to be pushed.
    fn step(&mut self, u: f32, delta: f32) {
        let t = blep_table();
        let pos = u.clamp(0.0, 1.0) * BLEP_PHASES as f32;
        let p = (pos as usize).min(BLEP_PHASES - 1);
        let f = pos - p as f32;
        let (a, b) = (&t[p], &t[p + 1]);
        let Some(live) = self.buf[self.n - BLEP_HALF..].first_chunk_mut::<BLEP_TAPS>() else { return };
        for i in 0..BLEP_TAPS {
            live[i] += delta * (a[i] + (b[i] - a[i]) * f);
        }
    }

    /// Add the naive value of the current sample and return the finished
    /// sample from `BLEP_HALF` samples ago.
    fn push(&mut self, naive: f32) -> f32 {
        self.buf[self.n] += naive;
        let out = self.buf[self.n - BLEP_HALF];
        self.n += 1;
        if self.n + BLEP_HALF > BLEP_BUF {
            let live = self.live();
            *self = Blep::new(live);
        }
        out
    }

    /// The samples being put together, for save states.
    pub fn live(&self) -> [f32; BLEP_TAPS] {
        std::array::from_fn(|i| self.buf.get(self.n - BLEP_HALF + i).copied().unwrap_or(0.0))
    }

    pub fn new(live: [f32; BLEP_TAPS]) -> Blep {
        let mut b = Blep::default();
        b.buf[..BLEP_TAPS].copy_from_slice(&live);
        b
    }
}

// ------------------------------------------------------------- the voice

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Wave,
    /// LFSR noise; `short` uses a 7-bit register for metallic, pitched noise.
    Noise { short: bool },
    /// A recording from sample memory, as `Voice::player` has it.
    Sample,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FilterMode {
    Off = 0,
    Low = 1,
    High = 2,
    Band = 3,
    Notch = 4,
}

impl FilterMode {
    pub fn from_i32(m: i32) -> FilterMode {
        match m {
            1 => FilterMode::Low,
            2 => FilterMode::High,
            3 => FilterMode::Band,
            4 => FilterMode::Notch,
            _ => FilterMode::Off,
        }
    }
}

/// Pitch on its way from one frequency to the next.
#[derive(Clone, Copy, Default)]
pub struct Glide {
    pub secs: f32,
    pub now: f64,
    /// Factor per sample, so the slide is even to the ear, and samples to go.
    pub ratio: f64,
    pub left: u32,
}

/// Where the bent oscillator left off.
#[derive(Clone, Copy, Default)]
pub struct Bent {
    /// Phase offset and the middle of the cycle, then the place in the table
    /// they came to: how many whole turns, which cell, and what it held.
    pub push: f64,
    pub mid: f64,
    pub turn: i64,
    pub cell: usize,
    pub value: f32,
}

#[derive(Clone)]
pub struct Voice {
    // Registers the cart writes.
    pub source: Source,
    pub wave: [f32; MAX_WAVE],
    pub wave_len: usize,
    pub player: Player,
    pub freq: f32,
    pub volume: f32,
    pub pan: f32,
    pub filter: FilterMode,
    pub cutoff: f32,
    pub resonance: f32,
    pub shape: f32,
    pub drive: f32,
    pub crush: f32,
    pub send: f32,
    pub patch: Patch,
    pub moves: Moves,

    // Things that run, with their registers.
    pub env: Env,
    pub env2: Env,
    pub lfo: [Lfo; LFOS],
    pub seq: Seq,
    pub glide: Glide,
    /// The knob, and where its smoothing has got to.
    pub knob: (f32, f32),
    /// Samples until the note lets go by itself, or 0.
    pub gate: u32,

    // Running state.
    pub phase: f64,
    pub lfsr: u16,
    pub level: f32,
    pub blep: Blep,
    pub vol_now: f32,
    pub cutoff_now: f32,
    pub send_now: f32,
    pub ic1: f32,
    pub ic2: f32,
    /// Samples since the voice last made sound (lets idle voices be skipped).
    pub quiet: u32,
    pub bent: Option<Bent>,
    /// The recording has been sent back to its start; its last value, and
    /// the difference that leaves, which fades so it doesn't click.
    pub struck: bool,
    pub last: f32,
    pub tail: f32,
    /// The value the crusher holds, and how far through holding it.
    pub held: (f32, f32),
    pub rng: u32,
    /// A random number for each note.
    pub chance: f32,
    /// What the voice last put in the mix, and the loudest since the frame began.
    pub mixed: [f32; 2],
    pub peak: f32,

    // Results kept from the last sample: argument, then value.
    pan_gain: (f32, f32, f32),
    tuned: ((f32, f32), f32, [f32; 3]),
    /// Crush, and the speed and levels it comes to.
    grain: (f32, f32, f32),
}

impl Default for Voice {
    fn default() -> Self {
        let mut wave = [0.0; MAX_WAVE];
        // Default wave: a 50% square.
        for (i, w) in wave.iter_mut().take(32).enumerate() {
            *w = if i < 16 { 1.0 } else { -1.0 };
        }
        Voice {
            source: Source::Wave,
            wave,
            wave_len: 32,
            player: Player::default(),
            freq: 440.0,
            volume: 0.5,
            pan: 0.0,
            filter: FilterMode::Off,
            cutoff: 8000.0,
            resonance: 0.0,
            shape: 0.0,
            drive: 0.0,
            crush: 0.0,
            send: 0.0,
            patch: Patch::default(),
            moves: Moves::default(),
            env: Env::default(),
            env2: Env::default(),
            lfo: [Lfo { hz: 5.0, ..Lfo::default() }; LFOS],
            seq: Seq::default(),
            glide: Glide::default(),
            knob: (0.0, 0.0),
            gate: 0,
            phase: 0.0,
            lfsr: 0x7fff,
            level: 0.0,
            blep: Blep::default(),
            vol_now: 0.0,
            cutoff_now: 8000.0,
            send_now: 0.0,
            ic1: 0.0,
            ic2: 0.0,
            quiet: u32::MAX,
            bent: None,
            struck: false,
            last: 0.0,
            tail: 0.0,
            held: (0.0, 1.0),
            rng: 0x02F6_E2B1,
            chance: 0.0,
            mixed: [0.0; 2],
            peak: 0.0,
            pan_gain: (f32::NAN, 0.0, 0.0),
            tuned: ((f32::NAN, 0.0), 0.0, [0.0; 3]),
            grain: (f32::NAN, 0.0, 0.0),
        }
    }
}

/// Cords from slow sources are worked out once in this many samples, and
/// followed in a straight line between.
const PLAN: u32 = 8;
/// The fastest LFO that will do for, in Hz.
const SLOW: f32 = 40.0;

/// How far each destination is moved: something to add, or for those in
/// octaves and for ringing, to multiply by.
type Bends = [f32; dst::COUNT];
const STILL: Bends = {
    let mut to = [0.0; dst::COUNT];
    (to[dst::RING], to[dst::PITCH], to[dst::CUTOFF], to[dst::LFO_RATE]) = (1.0, 1.0, 1.0, 1.0);
    to
};

/// The slow cords' sums on their way to the next plan.
#[derive(Clone, Copy)]
pub struct Moves {
    pub now: Bends,
    pub step: Bends,
    /// The slow and the fast together.
    pub sum: Bends,
    /// Samples to the next plan; more than `PLAN` for a new note, which
    /// starts where it should be rather than on its way there.
    pub tick: u32,
    /// Bit for each cord whose source is too fast to plan.
    pub fast: u32,
    pub hiss: f32,
}

impl Default for Moves {
    fn default() -> Self {
        Moves { now: STILL, sum: STILL, step: [0.0; dst::COUNT], tick: PLAN + 1, fast: 0, hiss: 0.0 }
    }
}

/// What the channels can hear of each other: sound and envelope. A channel
/// hears those before it as they are now, and the rest a sample late.
#[derive(Clone, Copy, Default)]
pub struct Bus {
    pub sound: [f32; VOICES],
    pub env: [f32; VOICES],
}

/// How far a sample may move through a wave or recording in one go before
/// its steps are too many to be worth drawing one by one.
const MAX_CELLS_A_SAMPLE: i64 = 16;
/// How many of those steps get drawn. By the time a wave takes more than
/// this each sample it is too high for the rest to be heard, so they are
/// drawn as one.
const MAX_DRAWN: usize = 5;

/// `x.floor()`, without the library call it takes on older processors.
fn floor(x: f64) -> i64 {
    let k = x as i64;
    if (k as f64) > x { k - 1 } else { k }
}

/// `x % n`, quicker for the usual case of no more than one turn too many.
fn wrap(x: f64, n: f64) -> f64 {
    if x < n {
        x
    } else if x < 2.0 * n {
        x - n
    } else {
        x % n
    }
}

impl Voice {
    /// Change what the channel plays; its position carries on.
    pub fn set_source(&mut self, source: Source) {
        if self.source != source {
            self.source = source;
            self.bent = None;
            (self.last, self.tail) = (0.0, 0.0);
        }
    }

    /// Start the note, to be held until `note_off`.
    pub fn note_on(&mut self) {
        self.gate = 0;
        self.seq.restart();
        self.strike();
    }

    /// Start whatever a note starts: envelopes, LFOs, the recording.
    fn strike(&mut self) {
        if !self.busy() {
            self.moves.tick = PLAN + 1;
        }
        self.env.on();
        self.env2.on();
        self.quiet = 0;
        self.chance = random(&mut self.rng);
        for lfo in &mut self.lfo {
            lfo.strike(&mut self.rng);
        }
        self.struck = true;
        self.player.pos = self.player.offset as f64;
        self.player.ended = 0;
    }

    pub fn note_off(&mut self) {
        self.seq.running = false;
        self.rest();
    }

    fn rest(&mut self) {
        self.env.off();
        self.env2.off();
    }

    pub fn set_freq(&mut self, hz: f32) {
        let g = &mut self.glide;
        if g.secs > 0.0 && hz > 0.0 && g.now > 0.0 {
            // Setting the same pitch again must not start the slide over.
            if hz != self.freq {
                g.left = (g.secs * RATE as f32) as u32 + 1;
                g.ratio = (hz as f64 / g.now).powf(1.0 / g.left as f64);
            }
        } else {
            g.now = hz as f64;
            g.left = 0;
        }
        self.freq = hz;
    }

    /// The knob is smoothed while the channel sounds, and just set if not.
    pub fn set_knob(&mut self, value: f32) {
        self.knob.0 = value;
        if !self.busy() {
            self.knob.1 = value;
        }
    }

    /// Whether the note is on and not yet let go.
    pub fn held_down(&self) -> bool {
        !matches!(self.env.stage, Stage::Idle | Stage::Release)
    }

    /// Whether the note is still sounding, or about to.
    pub fn busy(&self) -> bool {
        self.env.stage != Stage::Idle
    }

    fn naive_value(&self) -> f32 {
        match self.source {
            Source::Wave => {
                let (k, n) = (self.phase as usize, self.wave_len.max(1));
                self.wave[if k < n { k } else { k % n }]
            }
            _ => self.level,
        }
    }

    /// Advance the oscillator one sample at `freq`, emitting band-limited steps.
    fn oscillate(&mut self, freq: f32) -> f32 {
        let rate = RATE as f64;
        match self.source {
            Source::Wave => {
                let n = self.wave_len.max(1);
                let f = (freq as f64).clamp(0.0, rate / 2.0);
                let steps = f * n as f64 / rate; // table steps per sample
                if steps > 0.0 {
                    let start = self.phase;
                    let end = start + steps;
                    let mut cell = start as usize;
                    let mut k = cell as f64 + 1.0;
                    while cell >= n {
                        cell -= n;
                    }
                    while k <= end {
                        let d = (k - start) / steps; // 0..1 through this sample
                        let next = if cell + 1 == n { 0 } else { cell + 1 };
                        let (from, to) = (self.wave[cell], self.wave[next]);
                        if from != to {
                            self.blep.step((1.0 - d) as f32, to - from);
                        }
                        cell = next;
                        k += 1.0;
                    }
                    self.phase = wrap(end, n as f64);
                }
            }
            Source::Noise { short } => {
                let clocks = (freq as f64).clamp(0.0, MAX_NOISE_CLOCK) / rate;
                if clocks > 0.0 {
                    let start = self.phase;
                    let end = start + clocks;
                    let mut k = start as i64 as f64 + 1.0;
                    while k <= end {
                        let bit = (self.lfsr ^ (self.lfsr >> 1)) & 1;
                        self.lfsr = (self.lfsr >> 1) | (bit << 14);
                        if short {
                            self.lfsr = (self.lfsr & !0x40) | (bit << 6);
                        }
                        let new = if self.lfsr & 1 == 0 { 1.0 } else { -1.0 };
                        if new != self.level {
                            let d = (k - start) / clocks;
                            self.blep.step((1.0 - d) as f32, new - self.level);
                            self.level = new;
                        }
                        k += 1.0;
                    }
                    self.phase = end.fract();
                }
            }
            Source::Sample => {}
        }
        self.blep.push(self.naive_value())
    }

    /// A wavetable with its phase pushed about (`push`, in cycles) and its
    /// middle moved (`shape`): the first half of the table is squeezed into
    /// less of the cycle or spread over more. Moves either way through the
    /// table, still in band-limited steps.
    fn oscillate_bent(&mut self, freq: f32, push: f32, shape: f32) -> f32 {
        let n = self.wave_len.max(1);
        let size = n as f64;
        let each = 1.0 / size;
        let mid = 0.5 + 0.48 * shape.clamp(-1.0, 1.0) as f64;
        let push = push as f64 * size;
        // A position is a whole number of turns and a cell of the table;
        // `edge` says where in the turn a cell starts, once bent.
        let both = 0.5 / (mid * (1.0 - mid));
        let (narrow, wide) = (both * (1.0 - mid), both * mid);
        let cell = |p: f64| {
            let turn = floor(p * each);
            let x = p * each - turn as f64;
            let bent = if x < mid { x * narrow } else { 0.5 + (x - mid) * wide };
            (turn, ((bent * size) as usize).min(n - 1))
        };
        let edge = |i: usize| {
            let x = i as f64 * each;
            if x < 0.5 { x * 2.0 * mid } else { mid + (x - 0.5) * 2.0 * (1.0 - mid) }
        };
        let wave = &self.wave;
        let steps = (freq as f64).clamp(0.0, RATE as f64 / 2.0) * size * (1.0 / RATE as f64);
        let start = self.phase + self.bent.map_or(push, |b| b.push);
        let (from, to) = (start, self.phase + steps + push);
        let ((mut turn, mut i), last) = match self.bent {
            Some(b) if b.mid == mid && b.cell < n => ((b.turn, b.cell), cell(to)),
            _ => (cell(from), cell(to)),
        };
        // Moving the middle can change the value without moving the phase.
        if let Some(b) = self.bent.filter(|b| b.value != wave[i]) {
            self.blep.step(1.0, wave[i] - b.value);
        }
        let mut left = (last.0 - turn) * n as i64 + last.1 as i64 - i as i64;
        if left.abs() > MAX_CELLS_A_SAMPLE {
            self.blep.step(0.5, wave[last.1] - wave[i]);
            left = 0;
        }
        let mut drawn = 0;
        while left != 0 {
            // Going up crosses into the next cell; going down, out of this one.
            let up = left > 0;
            let here = wave[i];
            let crossed = if up { (turn + (i + 1 == n) as i64, if i + 1 == n { 0 } else { i + 1 }) } else { (turn, i) };
            if up {
                (turn, i) = crossed;
            } else {
                (turn, i) = if i == 0 { (turn - 1, n - 1) } else { (turn, i - 1) };
            }
            if wave[i] != here {
                let at = ((crossed.0 as f64 + edge(crossed.1)) * size - from) / (to - from);
                let late = 1.0 - at.clamp(0.0, 1.0) as f32;
                drawn += 1;
                if drawn == MAX_DRAWN {
                    self.blep.step(late * 0.5, wave[last.1] - here);
                    break;
                }
                self.blep.step(late, wave[i] - here);
            }
            left -= if up { 1 } else { -1 };
        }
        let value = wave[last.1];
        let end = self.phase + steps;
        self.phase = wrap(end, size);
        let turn = last.0 - (self.phase != end) as i64;
        self.bent = Some(Bent { push, mid, value, turn, cell: last.1 });
        self.blep.push(value)
    }

    /// A recording, `push` of its length away from where it should be.
    fn play_sample(&mut self, bank: &Bank, freq: f32, push: f32) -> f32 {
        let pcm = bank.get(self.player.slot).map_or(&[][..], |s| &s.pcm);
        let len = pcm.len();
        let step = (freq as f64 * self.player.cycle as f64 / RATE as f64).clamp(0.0, 64.0);
        let p = &mut self.player;
        let push = push as f64 * len as f64;
        let was_push = self.bent.map_or(push, |b| b.push);
        let (from, to) = (p.pos + was_push, p.pos + step + push);
        let now = if p.flags & pcm::SMOOTH != 0 {
            p.between(pcm, from)
        } else {
            let (mut k, last) = (floor(from), floor(to));
            let mut here = p.at(pcm, k);
            if (last - k).abs() > MAX_CELLS_A_SAMPLE {
                self.blep.step(0.5, p.at(pcm, last) - here);
                (k, here) = (last, p.at(pcm, last));
            }
            let mut drawn = 0;
            while k != last {
                let next = if last > k { k + 1 } else { k - 1 };
                let there = p.at(pcm, next);
                if there != here {
                    let at = (k.max(next) as f64 - from) / (to - from);
                    let late = 1.0 - at.clamp(0.0, 1.0) as f32;
                    drawn += 1;
                    if drawn == MAX_DRAWN {
                        let end = p.at(pcm, last);
                        self.blep.step(late * 0.5, end - here);
                        here = end;
                        break;
                    }
                    self.blep.step(late, there - here);
                }
                (k, here) = (next, there);
            }
            here
        };
        self.bent = Some(Bent { push, ..Bent::default() });
        p.advance(len, step);
        // Let the filter ring a little, then give the channel up.
        if p.ended > RATE / 20 {
            self.env.stage = Stage::Idle;
            self.env2.stage = Stage::Idle;
            self.seq.running = false;
        }
        if std::mem::take(&mut self.struck) && self.last != 0.0 {
            self.tail = self.last - now;
        }
        self.last = now + self.tail;
        self.tail = settle(self.tail * 0.985);
        self.blep.push(self.last)
    }

    /// Topology-preserving state-variable filter (Simper / Cytomic).
    /// `moving` settles for a close `tan`, as the cutoff changes every sample.
    fn filter(&mut self, x: f32, cutoff: f32, resonance: f32, moving: bool) -> f32 {
        if self.filter == FilterMode::Off {
            return x;
        }
        if moving || self.tuned.0 != (cutoff, resonance) {
            let fc = cutoff.clamp(10.0, RATE as f32 * 0.45);
            let w = std::f32::consts::PI * fc / RATE as f32;
            let g = if moving {
                let w2 = w * w;
                w * (945.0 - 105.0 * w2 + w2 * w2) / (945.0 - 420.0 * w2 + 15.0 * w2 * w2)
            } else {
                w.tan()
            };
            let k = 2.0 - 1.96 * resonance.clamp(0.0, 1.0);
            let a1 = 1.0 / (1.0 + g * (g + k));
            self.tuned = ((if moving { f32::NAN } else { cutoff }, resonance), k, [a1, g * a1, g * (g * a1)]);
        }
        let (_, k, [a1, a2, a3]) = self.tuned;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        match self.filter {
            FilterMode::Low => v2,
            FilterMode::Band => v1,
            FilterMode::High => x - k * v1 - v2,
            FilterMode::Notch => x - k * v1,
            FilterMode::Off => x,
        }
    }

    /// Cheap electronics: fewer samples and fewer bits, then a loud amplifier.
    fn dirty(&mut self, mut x: f32, crush: f32, drive: f32) -> f32 {
        if crush > 0.0 {
            if self.grain.0 != crush {
                let c = crush.min(1.0);
                self.grain = (crush, exp2(-5.0 * c), exp2(11.0 - 9.5 * c));
            }
            let (_, speed, levels) = self.grain;
            self.held.1 += speed;
            if self.held.1 >= 1.0 {
                self.held.1 -= 1.0;
                self.held.0 = (x * levels + 0.5f32.copysign(x)) as i32 as f32 / levels;
            }
            x = self.held.0;
        }
        if drive > 0.0 {
            let drive = drive.min(1.0);
            let gain = 1.0 + 24.0 * drive * drive;
            let loud = saturate(x * gain) / saturate(gain);
            x += (loud - x) * (4.0 * drive).min(1.0);
        }
        x
    }

    /// What a cord's source is up to. Channel numbers are checked by `plug`.
    fn source(&self, s: usize, bus: &Bus) -> f32 {
        match s {
            src::LFO_A => self.lfo[0].value(),
            src::LFO_B => self.lfo[1].value(),
            src::ENV => self.env.now,
            src::ENV2 => self.env2.now,
            src::SEQ => self.seq.value,
            src::KNOB => self.knob.1,
            src::PITCH => (self.freq.max(1.0) / 261.625_57).log2(),
            src::RAND => self.chance,
            src::NOISE => self.moves.hiss,
            _ if s >= src::ENV_OF => bus.env[(s - src::ENV_OF) % VOICES],
            _ => bus.sound[s % VOICES],
        }
    }

    fn carry(&self, cord: &Cord, bus: &Bus, to: &mut Bends) {
        let (a, b) = cord.sources();
        let x = self.source(a, bus) * b.map_or(1.0, |b| self.source(b, bus));
        let to = &mut to[cord.dst as usize];
        match cord.dst as usize {
            dst::RING => {
                let a = cord.amount.clamp(-1.0, 1.0);
                *to *= 1.0 - a.abs() + a * x;
            }
            dst::PITCH | dst::CUTOFF | dst::LFO_RATE => *to = (*to * exp2(cord.amount * x)).clamp(1e-6, 1e6),
            _ => *to += cord.amount * x,
        }
    }

    /// Whether a source moves too fast for `PLAN` samples at a time.
    fn fast(&self, s: usize) -> bool {
        match s {
            src::LFO_A | src::LFO_B => self.lfo[s].hz > SLOW,
            src::NOISE => true,
            _ => (src::CHANNEL..src::ENV_OF).contains(&s),
        }
    }

    /// Run the modulators, and set out for where the slow ones now want to be.
    fn plan(&mut self, bus: &Bus) {
        let speed = self.moves.now[dst::LFO_RATE];
        for (i, lfo) in self.lfo.iter_mut().enumerate().filter(|(_, l)| l.hz <= SLOW) {
            lfo.advance(PLAN, if i == 0 { speed } else { 1.0 }, &mut self.rng);
        }
        self.env2.step(PLAN);
        self.knob.1 += (self.knob.0 - self.knob.1) * 0.016;
        let mut to = STILL;
        self.moves.fast = 0;
        for i in 0..self.patch.len {
            let cord = self.patch.cords[i];
            let (a, b) = cord.sources();
            if self.fast(a) || b.is_some_and(|b| self.fast(b)) {
                self.moves.fast |= 1 << i;
            } else {
                self.carry(&cord, bus, &mut to);
            }
        }
        if self.moves.tick > PLAN {
            self.moves.now = to;
        }
        for (step, (to, now)) in self.moves.step.iter_mut().zip(to.iter().zip(&self.moves.now)) {
            *step = (to - now) / PLAN as f32;
        }
        self.moves.tick = PLAN;
    }

    /// Sum up what is patched in by destination.
    fn modulate(&mut self, bus: &Bus) {
        if self.moves.tick == 0 || self.moves.tick > PLAN {
            self.plan(bus);
        }
        self.moves.tick -= 1;
        for (now, step) in self.moves.now.iter_mut().zip(&self.moves.step) {
            *now += step;
        }
        let mut to = self.moves.now;
        if self.moves.fast != 0 {
            if self.patch.uses & (1 << src::NOISE) != 0 {
                self.moves.hiss = random(&mut self.rng);
            }
            let mut left = self.moves.fast;
            while left != 0 {
                self.carry(&self.patch.cords[left.trailing_zeros() as usize % CORDS], bus, &mut to);
                left &= left - 1;
            }
            if self.patch.uses & (1 << src::LFO_A | 1 << src::LFO_B) != 0 {
                for (i, lfo) in self.lfo.iter_mut().enumerate().filter(|(_, l)| l.hz > SLOW) {
                    lfo.advance(1, if i == 0 { to[dst::LFO_RATE] } else { 1.0 }, &mut self.rng);
                }
            }
        }
        self.moves.sum = to;
    }

    /// Plug in a cord, or pull it out.
    pub fn plug(&mut self, cord: Cord) -> bool {
        let ok = self.patch.plug(cord);
        if self.patch.len == 0 {
            self.moves = Moves::default();
        }
        ok
    }

    /// Where a glide has got to.
    fn pitch(&mut self) -> f32 {
        let g = &mut self.glide;
        if g.left == 0 {
            return self.freq;
        }
        g.left -= 1;
        g.now = if g.left == 0 { self.freq as f64 } else { g.now * g.ratio };
        g.now as f32
    }

    /// One sample, or `None` when the voice is silent and settled. `me` is
    /// the channel's number.
    fn sample(&mut self, me: usize, bus: &mut Bus, bank: &Bank) -> Option<f32> {
        let smooth = 1.0 - (-1.0 / (0.004 * RATE as f32)).exp();
        self.vol_now += (self.volume.clamp(0.0, 1.0) - self.vol_now) * smooth;
        self.cutoff_now += (self.cutoff - self.cutoff_now) * smooth;
        if self.gate > 0 {
            self.gate -= 1;
            if self.gate == 0 {
                self.note_off();
            }
        }
        if self.seq.running {
            match self.seq.advance() {
                Beat::None => {}
                Beat::Strike => self.strike(),
                Beat::Rest => self.rest(),
                Beat::End => self.note_off(),
            }
        }
        let env = self.env.step(1);
        let amp = env * self.vol_now;
        bus.env[me] = env;
        if amp.abs() < 1e-5 && self.env.stage == Stage::Idle {
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet > SETTLE {
                bus.sound[me] = 0.0;
                self.last = 0.0;
                return None;
            }
        } else {
            self.quiet = 0;
        }
        if self.patch.len > 0 {
            self.modulate(bus);
        }
        // With no cords this adds nothing, and multiplies by one.
        let m = self.moves.sum;
        let reaches = |d: usize| self.patch.reaches & (1 << d) != 0;
        let (turning, moving, swaying) = (reaches(dst::PITCH), reaches(dst::CUTOFF), reaches(dst::PAN));

        let mut freq = self.pitch();
        if turning {
            freq = (freq * m[dst::PITCH]).min(4e6);
        }
        let push = m[dst::PHASE].clamp(-64.0, 64.0);
        let shape = self.shape + m[dst::SHAPE];
        let plain = push == 0.0 && shape == 0.0;
        let mut x = match self.source {
            Source::Sample => self.play_sample(bank, freq, push),
            // Unbending ends in the oscillator that isn't bent, once there.
            Source::Wave if !plain || self.bent.is_some_and(|b| b.push != 0.0 || b.mid != 0.5) => self.oscillate_bent(freq, push, shape),
            _ => {
                self.bent = None;
                self.oscillate(freq)
            }
        };
        let (crush, drive) = (self.crush + m[dst::CRUSH], self.drive + m[dst::DRIVE]);
        if crush > 0.0 || drive > 0.0 {
            x = self.dirty(x, crush, drive);
        }
        let x = self.filter(x, self.cutoff_now * m[dst::CUTOFF], self.resonance + m[dst::RESONANCE], moving);
        let gain = (1.0 + m[dst::LEVEL]).clamp(0.0, 2.0) * m[dst::RING].clamp(-4.0, 4.0);
        bus.sound[me] = (x * env * gain).clamp(-4.0, 4.0);

        let s = x * (amp * gain);
        let pan = (self.pan + m[dst::PAN]).clamp(-1.0, 1.0);
        if swaying {
            let turn = ((pan + 1.0) * 536870912.0) as u32;
            self.pan_gain = (f32::NAN, sine(turn + (1 << 30)), sine(turn));
        } else if self.pan_gain.0 != pan {
            let a = (pan + 1.0) * std::f32::consts::FRAC_PI_4;
            self.pan_gain = (pan, a.cos(), a.sin());
        }
        self.mixed = [s * self.pan_gain.1, s * self.pan_gain.2];
        self.peak = self.peak.max(s.abs());
        let send = (self.send + m[dst::SEND]).clamp(0.0, 1.0);
        if self.send_now != send {
            self.send_now = settle(self.send_now + (send - self.send_now) * smooth);
        }
        Some(s)
    }
}

// --------------------------------------------------------------- the chip

#[derive(Clone)]
pub struct Chip {
    pub voices: [Voice; VOICES],
    pub bus: Bus,
    pub bank: Bank,
    pub echo: Echo,
    pub master: f32,
    /// DC blocker state per side.
    pub dc: [(f32, f32); 2],
    /// What channels cut off by a reset leave to fade, per side.
    pub cut: [f32; 2],
    /// Frame pacing remainder, in units of 1/fps samples.
    pub carry: u64,
    /// Rendered interleaved stereo samples, drained by the frontend.
    pub out: Vec<f32>,
}

impl Default for Chip {
    fn default() -> Self {
        let mut voices: [Voice; VOICES] = Default::default();
        // Each channel draws its own random numbers.
        for (i, v) in voices.iter_mut().enumerate() {
            v.rng = v.rng.wrapping_add((i as u32).wrapping_mul(0x9E37_79B9));
        }
        Chip {
            voices,
            bus: Bus::default(),
            bank: Bank::default(),
            echo: Echo::default(),
            master: 1.0,
            dc: [(0.0, 0.0); 2],
            cut: [0.0; 2],
            carry: 0,
            out: Vec::new(),
        }
    }
}

impl Chip {
    pub fn voice(&mut self, ch: i32) -> Option<&mut Voice> {
        self.voices.get_mut(ch as usize)
    }

    /// Set a voice's wavetable from signed 8-bit samples.
    pub fn set_wave(&mut self, ch: i32, samples: &[u8]) -> bool {
        let Some(v) = self.voice(ch) else { return false };
        if samples.is_empty() || samples.len() > MAX_WAVE {
            return false;
        }
        for (w, &s) in v.wave.iter_mut().zip(samples) {
            *w = s as i8 as f32 / 127.0;
        }
        v.wave_len = samples.len();
        v.set_source(Source::Wave);
        v.phase %= v.wave_len as f64;
        true
    }

    /// Point a channel at a sample, to be played whole from the start.
    /// `cycle` is how many samples one cycle of the recorded note takes.
    pub fn set_sample(&mut self, ch: i32, slot: i32, cycle: f32, flags: i32) -> bool {
        let Some(slot) = usize::try_from(slot).ok().filter(|&s| self.bank.get(s).is_some()) else { return false };
        let Some(v) = self.voice(ch) else { return false };
        let p = &mut v.player;
        *p = Player {
            slot,
            cycle: if cycle > 0.0 { cycle.min(1e6) } else { 1.0 },
            flags: if flags & pcm::PINGPONG != 0 { flags | pcm::LOOP } else { flags },
            pos: p.pos,
            ended: p.ended,
            ..Player::default()
        };
        v.set_source(Source::Sample);
        true
    }

    /// Give a channel a row of steps in semitones, from its next note on.
    pub fn set_seq(&mut self, ch: i32, steps: &[u8], hz: f32, flags: i32) -> bool {
        let Some(v) = self.voice(ch) else { return false };
        if steps.len() > MAX_STEPS {
            return false;
        }
        v.seq = Seq { len: steps.len(), hz: hz.clamp(0.0, 1000.0), flags, ..Seq::default() };
        for (to, &s) in v.seq.steps.iter_mut().zip(steps) {
            *to = s as i8;
        }
        true
    }

    /// Put a channel back as it was at boot, silent, without a click.
    pub fn reset(&mut self, ch: i32) {
        let Some(v) = self.voice(ch) else { return };
        let mixed = if v.quiet > SETTLE { [0.0; 2] } else { v.mixed };
        *v = Voice { rng: v.rng, ..Voice::default() };
        for (cut, m) in self.cut.iter_mut().zip(mixed) {
            *cut += m;
        }
        self.bus.sound[ch as usize] = 0.0;
        self.bus.env[ch as usize] = 0.0;
    }

    /// Render one video frame's worth of audio at `fps`.
    pub fn render_frame(&mut self, fps: u32) {
        let fps = fps.max(1) as u64;
        self.carry += RATE as u64;
        let n = self.carry / fps;
        self.carry %= fps;
        self.render(n as usize);
    }

    pub fn render(&mut self, frames: usize) {
        let start = self.out.len();
        self.out.reserve(frames * 2);
        let wired = self.voices.iter().any(|v| v.patch.len > 0);
        for v in &mut self.voices {
            v.peak = 0.0;
            // Silent channels are ordinary once they modulate others, and
            // numbers on their way to nothing are slow. Without any of this
            // they are left alone, to keep old carts exactly as they were.
            if wired || v.source == Source::Sample {
                v.vol_now = settle(v.vol_now);
                (v.ic1, v.ic2) = (settle(v.ic1), settle(v.ic2));
            }
        }
        // The output once it has stopped changing. The DC blocker never quite
        // reaches 0, and working out the same tiny number over and over is slow.
        let mut still: Option<[f32; 2]> = None;
        let hp = 1.0 - 2.0 * std::f32::consts::PI * 10.0 / RATE as f32;
        for _ in 0..frames {
            let mut mix = [0.0f32; 2];
            let mut send = [0.0f32; 2];
            for (i, v) in self.voices.iter_mut().enumerate() {
                if v.sample(i, &mut self.bus, &self.bank).is_some() {
                    for side in 0..2 {
                        mix[side] += v.mixed[side];
                        send[side] += v.mixed[side] * v.send_now;
                    }
                }
            }
            let wet = self.echo.process(send);
            if let Some(same) = still.filter(|_| mix == [0.0; 2] && wet == [0.0; 2] && self.cut == [0.0; 2]) {
                self.out.extend_from_slice(&same);
                continue;
            }
            let was = self.dc;
            for (side, x) in mix.into_iter().enumerate() {
                let mut x = x;
                if wet[side] != 0.0 {
                    x += wet[side];
                }
                if self.cut[side] != 0.0 {
                    x += self.cut[side];
                    self.cut[side] = settle(self.cut[side] * 0.985);
                }
                // DC blocker, then gain and a soft clip.
                let (px, py) = self.dc[side];
                let y = x - px + hp * py;
                self.dc[side] = (x, y);
                let g = y * 0.35 * self.master;
                self.out.push(g * soft_knee(g));
            }
            let bits = |dc: [(f32, f32); 2]| dc.map(|(x, y)| (x.to_bits(), y.to_bits()));
            still = (mix == [0.0; 2] && bits(was) == bits(self.dc)).then(|| {
                let n = self.out.len();
                [self.out[n - 2], self.out[n - 1]]
            });
        }
        self.check(start);
    }

    /// Nothing a cart can ask for makes a number that isn't one; a damaged
    /// save state might. Should one get in, drop everything it has spread to.
    fn check(&mut self, start: usize) {
        if self.dc.iter().all(|d| d.0.is_finite() && d.1.is_finite()) {
            return;
        }
        self.out[start..].fill(0.0);
        self.dc = Default::default();
        self.cut = Default::default();
        self.bus = Bus::default();
        self.echo.wipe();
        for v in &mut self.voices {
            (v.ic1, v.ic2, v.blep) = (0.0, 0.0, Blep::default());
            (v.last, v.tail, v.held) = (0.0, 0.0, (0.0, 1.0));
            (v.vol_now, v.cutoff_now, v.bent) = (v.volume, v.cutoff, None);
            v.glide.left = 0;
        }
    }

    pub fn take(&mut self) -> Vec<f32> {
        std::mem::take(&mut self.out)
    }
}

/// Unity below |x| = 0.8, easing so the output never exceeds 1.
fn soft_knee(x: f32) -> f32 {
    let a = x.abs();
    if a <= 0.8 {
        1.0
    } else {
        (0.8 + 0.2 * ((a - 0.8) / 0.2).tanh()) / a
    }
}

// ------------------------------------------------------------------ tests

#[cfg(test)]
mod tests {
    use super::*;

    /// Fraction of energy that is not at a harmonic of `f`, in dB.
    fn alias_db(samples: &[f32], f: f64) -> f64 {
        let n = samples.len();
        let (mut harm, mut total) = (0.0, 0.0);
        for bin in 1..n / 2 {
            let w = 2.0 * PI * bin as f64 / n as f64;
            let (mut re, mut im) = (0.0, 0.0);
            for (i, &s) in samples.iter().enumerate() {
                re += s as f64 * (w * i as f64).cos();
                im -= s as f64 * (w * i as f64).sin();
            }
            let e = re * re + im * im;
            total += e;
            let hz = bin as f64 * RATE as f64 / n as f64;
            if ((hz / f) - (hz / f).round()).abs() < 1e-6 {
                harm += e;
            }
        }
        10.0 * ((total - harm).max(1e-30) / total).log10()
    }

    fn square_tone(freq: f32) -> Chip {
        let mut c = Chip::default();
        let v = &mut c.voices[0];
        v.freq = freq;
        v.volume = 1.0;
        v.vol_now = 1.0;
        v.env.attack = 0.0;
        v.note_on();
        c
    }

    fn left(c: &Chip) -> Vec<f32> {
        c.out.iter().step_by(2).copied().collect()
    }

    #[test]
    fn square_is_band_limited() {
        // 3.3 kHz: the 8th harmonic is already above Nyquist, so a naive
        // square aliases badly. Harmonics land exactly on DFT bins over 1600
        // samples, and the period is not a whole number of samples, so the
        // aliases fall between harmonics where they can be measured.
        let mut c = square_tone(3300.0);
        c.render(4800);
        c.out.clear();
        c.render(1600);
        let db = alias_db(&left(&c), 3300.0);
        assert!(db < -60.0, "aliasing at {db:.1} dB");

        // The same tone sampled naively, for comparison.
        let naive: Vec<f32> = (0..1600).map(|i| if (i as f64 * 3300.0 / RATE as f64).fract() < 0.5 { 1.0 } else { -1.0 }).collect();
        let naive_db = alias_db(&naive, 3300.0);
        println!("aliasing: band-limited {db:.1} dB, naive {naive_db:.1} dB");
        assert!(naive_db > -30.0, "naive square should alias: {naive_db:.1} dB");
    }

    #[test]
    fn bent_waves_are_band_limited() {
        for (name, sine) in [("square", false), ("sine", true)] {
            let mut c = square_tone(3300.0);
            if sine {
                let wave: Vec<u8> = (0..32).map(|i| ((i as f64 / 16.0 * PI).sin() * 127.0) as i8 as u8).collect();
                c.set_wave(0, &wave);
            }
            c.voices[0].shape = 0.4;
            c.render(4800);
            c.out.clear();
            c.render(1600);
            let db = alias_db(&left(&c), 3300.0);
            println!("bent {name}: aliasing {db:.1} dB");
            assert!(db < -45.0, "{name}: aliasing at {db:.1} dB");
        }
    }

    #[test]
    fn noise_is_bounded_and_noisy() {
        let mut c = Chip::default();
        let v = &mut c.voices[1];
        v.source = Source::Noise { short: false };
        v.freq = 100_000.0;
        v.volume = 1.0;
        v.note_on();
        c.render(RATE as usize / 10);
        let s = left(&c);
        let max = s.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        let mean_sq = s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32;
        assert!(max <= 1.0 && mean_sq > 0.001, "max {max} rms² {mean_sq}");
    }

    #[test]
    fn lowpass_attenuates() {
        let level = |mode: FilterMode| {
            let mut c = square_tone(2000.0);
            c.voices[0].filter = mode;
            c.voices[0].cutoff = 300.0;
            c.voices[0].cutoff_now = 300.0;
            c.render(4800);
            let s = left(&c);
            (s[2400..].iter().map(|x| x * x).sum::<f32>() / 2400.0).sqrt()
        };
        let (open, low) = (level(FilterMode::Off), level(FilterMode::Low));
        assert!(low < open * 0.2, "lowpass {low} vs open {open}");
    }

    #[test]
    fn envelope_releases_to_silence() {
        let mut c = square_tone(440.0);
        c.render(2400);
        c.voices[0].note_off();
        c.render(4800);
        let s = left(&c);
        let tail = &s[s.len() - 480..];
        assert!(tail.iter().all(|x| x.abs() < 1e-3));
        assert_eq!(c.voices[0].env.stage, Stage::Idle);
    }

    /// A chip with one held channel, set up by `f`.
    fn playing(f: impl FnOnce(&mut Chip)) -> Chip {
        let mut c = square_tone(440.0);
        c.set_wave(0, &sine());
        f(&mut c);
        c
    }

    fn sine() -> Vec<u8> {
        (0..64).map(|i| ((i as f64 / 32.0 * PI).sin() * 127.0).round() as i8 as u8).collect()
    }

    fn plug(c: &mut Chip, ch: usize, src: usize, dst: usize, amount: f32) {
        assert!(c.voices[ch].plug(Cord { src: src as i32, dst: dst as i32, amount }));
    }

    fn rms(s: &[f32]) -> f32 {
        (s.iter().map(|x| x * x).sum::<f32>() / s.len() as f32).sqrt()
    }

    /// Pitch by counting upward zero crossings, over `secs` from now; 0 if
    /// it is as good as silent.
    fn hear_pitch(c: &mut Chip, secs: f32) -> f32 {
        c.out.clear();
        c.render((secs * RATE as f32) as usize);
        let s = left(c);
        let ups: Vec<f32> = (1..s.len()).filter(|&i| s[i - 1] < 0.0 && s[i] >= 0.0).map(|i| i as f32 + s[i - 1] / (s[i - 1] - s[i])).collect();
        if rms(&s) < 0.01 || ups.len() < 2 { 0.0 } else { (ups.len() - 1) as f32 * RATE as f32 / (ups[ups.len() - 1] - ups[0]) }
    }

    #[test]
    fn samples_play_as_notes_and_as_recordings() {
        // One cycle of the sample is 64 samples long.
        for flags in [pcm::LOOP, pcm::LOOP | pcm::SMOOTH, pcm::LOOP | pcm::SMOOTH | pcm::REVERSE] {
            let mut c = playing(|c| {
                c.bank.load(3, &sine().repeat(4), pcm::PCM_8BIT).unwrap();
                assert!(c.set_sample(0, 3, 64.0, flags));
            });
            c.render(4800);
            let hz = hear_pitch(&mut c, 0.2);
            assert!((hz - 440.0).abs() < 0.5, "{hz} Hz with flags {flags}");
            // Or as a recording, played at 32000 samples a second.
            c.set_sample(0, 3, 0.0, flags);
            c.voices[0].set_freq(32_000.0);
            let hz = hear_pitch(&mut c, 0.2);
            assert!((hz - 500.0).abs() < 0.5, "{hz} Hz with flags {flags}");
        }
    }

    #[test]
    fn loops_go_round_there_and_back_and_backwards() {
        let pcm: Vec<i16> = (0..10).map(|i| i * 1000).collect();
        let heard = |flags: i32, from: i32, to: i32| -> Vec<i32> {
            let mut p = Player { flags, ..Player::default() };
            if to > 0 {
                p.set_loop(from, to);
            }
            (-1..14).map(|k| (p.at(&pcm, k) * 32.768).round() as i32).collect()
        };
        assert_eq!(heard(0, 0, 0), [0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0, 0]);
        assert_eq!(heard(pcm::LOOP, 0, 0), [0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 1, 2, 3]);
        assert_eq!(heard(0, 2, 5), [0, 0, 1, 2, 3, 4, 2, 3, 4, 2, 3, 4, 2, 3, 4]);
        assert_eq!(heard(pcm::PINGPONG, 2, 5), [0, 0, 1, 2, 3, 4, 4, 3, 2, 2, 3, 4, 4, 3, 2]);
        assert_eq!(heard(pcm::REVERSE, 0, 0), [0, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 0, 0, 0, 0]);
        // An end past the end of the sample is the end of the sample.
        assert_eq!(heard(0, 8, 99), [0, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 8, 9, 8, 9]);
    }

    #[test]
    fn a_recording_that_runs_out_frees_its_channel() {
        let mut c = playing(|c| {
            c.bank.load(0, &[100; 1000], pcm::PCM_8BIT).unwrap();
            c.set_sample(0, 0, 1.0, 0);
            c.voices[0].set_freq(8000.0);
        });
        c.render(4800);
        assert!(c.voices[0].busy());
        c.render(9600);
        assert!(!c.voices[0].busy());
        // So does one whose slot was emptied under it.
        c.set_sample(0, 0, 1.0, pcm::LOOP);
        c.voices[0].note_on();
        c.render(9600);
        assert!(c.voices[0].busy());
        c.bank.load(0, &[], 0).unwrap();
        c.render(9600);
        assert!(!c.voices[0].busy());
    }

    #[test]
    fn sample_memory_is_shared_and_can_be_had_back() {
        let mut b = Bank::default();
        let half = vec![1; pcm::SAMPLE_RAM / 2];
        b.load(0, &half, pcm::PCM_8BIT).unwrap();
        b.load(63, &half, pcm::PCM_4BIT).unwrap();
        assert_eq!(b.slots[63].as_ref().unwrap().pcm.len(), pcm::SAMPLE_RAM);
        b.load(1, &[1], pcm::PCM_8BIT).expect_err("full");
        // Replacing a sample counts its own space as free.
        b.load(0, &half, pcm::PCM_8BIT).unwrap();
        b.load(63, &[], 0).unwrap();
        b.load(1, &[1], pcm::PCM_8BIT).unwrap();
        for (slot, format) in [(-1, 0), (64, 0), (i32::MAX, 0), (2, 7), (2, -1)] {
            b.load(slot, &[1], format).expect_err("no such slot or format");
        }
    }

    #[test]
    fn four_bit_samples_come_back_close() {
        const N: usize = 4000;
        let tone: Vec<i8> = (0..N).map(|i| ((i as f64 * 0.07).sin() * 90.0 + (i as f64 * 0.31).sin() * 30.0) as i8).collect();
        let packed = lumen_sdk::snd::pack4::<{ N / 2 }>(&tone);
        let mut b = Bank::default();
        b.load(0, &packed, pcm::PCM_4BIT).unwrap();
        let back = &b.slots[0].as_ref().unwrap().pcm;
        assert_eq!(back.len(), N);
        // Give the step size a moment to find the loudness.
        let pairs = || tone.iter().zip(back).skip(50);
        let noise: f64 = pairs().map(|(&a, &b)| (a as f64 - b as f64 / 256.0).powi(2)).sum();
        let sound: f64 = pairs().map(|(&a, _)| (a as f64).powi(2)).sum();
        let db = 10.0 * (noise / sound).log10();
        assert!(db < -28.0, "noise at {db:.1} dB");
    }

    #[test]
    fn a_glide_arrives_on_time() {
        let mut c = playing(|c| {
            let v = &mut c.voices[0];
            v.set_freq(200.0);
            v.glide.secs = 0.5;
            v.set_freq(800.0);
        });
        // Half way there is an octave, not half the hertz.
        c.render(RATE as usize / 4 - 480);
        let half = hear_pitch(&mut c, 0.02);
        assert!((half - 400.0).abs() < 12.0, "{half} Hz");
        // Being told again where to go doesn't hold it up.
        c.voices[0].set_freq(800.0);
        c.render(RATE as usize / 4);
        let end = hear_pitch(&mut c, 0.05);
        assert!((end - 800.0).abs() < 1.0, "{end} Hz");
    }

    #[test]
    fn cords_move_pitch_and_come_out_again() {
        let mut c = playing(|c| {
            c.voices[0].set_knob(1.0);
            plug(c, 0, src::KNOB, dst::PITCH, 1.0);
        });
        c.render(4800);
        let up = hear_pitch(&mut c, 0.1);
        assert!((up - 880.0).abs() < 1.0, "{up} Hz");
        // The same cord again is a new amount, not a second cord.
        plug(&mut c, 0, src::KNOB, dst::PITCH, -1.0);
        c.render(4800);
        let down = hear_pitch(&mut c, 0.1);
        assert!((down - 220.0).abs() < 1.0, "{down} Hz");
        plug(&mut c, 0, src::KNOB, dst::PITCH, 0.0);
        assert_eq!(c.voices[0].patch.len, 0);
        c.render(4800);
        let back = hear_pitch(&mut c, 0.1);
        assert!((back - 440.0).abs() < 1.0, "{back} Hz");
    }

    #[test]
    fn a_channel_takes_eight_cords_and_no_nonsense() {
        let mut v = Voice::default();
        for dst in 0..CORDS as i32 {
            assert!(v.plug(Cord { src: 0, dst, amount: 1.0 }));
        }
        assert!(!v.plug(Cord { src: 1, dst: 0, amount: 1.0 }));
        assert!(v.plug(Cord { src: 0, dst: 3, amount: 0.0 }));
        assert!(v.plug(Cord { src: 1 | 25 << 8, dst: 0, amount: 1.0 }));
        for (src, dst) in [(-1, 0), (9, 0), (15, 0), (32, 0), (0, -1), (0, 12), (10 << 8, 0), (i32::MAX, 0), (i32::MIN, i32::MIN)] {
            assert!(!v.plug(Cord { src, dst, amount: 1.0 }), "{src} to {dst}");
        }
    }

    #[test]
    fn another_channel_can_ring_push_and_duck() {
        let other = |c: &mut Chip| {
            c.set_wave(1, &sine());
            let v = &mut c.voices[1];
            v.set_freq(660.0);
            v.volume = 0.0;
            v.vol_now = 0.0;
            v.note_on();
        };
        // How much there is at one frequency.
        let at = |c: &mut Chip, hz: f64| {
            c.render(4800);
            c.out.clear();
            c.render(4800);
            let (mut re, mut im) = (0.0, 0.0);
            for (i, s) in left(c).into_iter().enumerate() {
                let w = 2.0 * PI * hz * i as f64 / RATE as f64;
                re += s as f64 * w.cos();
                im += s as f64 * w.sin();
            }
            re.hypot(im) / 2400.0
        };
        // Ringing leaves only the sum and the difference.
        let mut c = playing(other);
        plug(&mut c, 0, src::CHANNEL + 1, dst::RING, 1.0);
        let (sum, diff, dry) = (at(&mut c, 1100.0), at(&mut c, 220.0), at(&mut c, 440.0));
        assert!(sum > 0.05 && diff > 0.05 && dry < 0.002, "{sum} {diff} {dry}");
        // Pushing the phase about adds them to it.
        let mut c = playing(other);
        plug(&mut c, 0, src::CHANNEL + 1, dst::PHASE, 0.2);
        let (sum, wide, dry) = (at(&mut c, 1100.0), at(&mut c, 1760.0), at(&mut c, 440.0));
        assert!(sum > 0.05 && wide > 0.02 && dry > 0.05, "{sum} {wide} {dry}");
        // Its envelope can hold this one down, until it lets go.
        let mut c = playing(other);
        plug(&mut c, 0, src::ENV_OF + 1, dst::LEVEL, -1.0);
        assert!(at(&mut c, 440.0) < 0.001);
        c.voices[1].note_off();
        c.render(4800);
        assert!(at(&mut c, 440.0) > 0.2);
    }

    #[test]
    fn a_sequence_steps_plucks_rests_and_ends() {
        let mut c = playing(|c| {
            assert!(c.set_seq(0, &[0, 12, modular::REST as u8, 24], 10.0, modular::SEQ_PLUCK));
            plug(c, 0, src::SEQ, dst::PITCH, 1.0);
            c.voices[0].env.release = 0.002;
            c.voices[0].note_on();
        });
        let mut heard = Vec::new();
        for _ in 0..5 {
            c.render(RATE as usize / 40);
            heard.push(hear_pitch(&mut c, 0.05).round());
            c.render(RATE as usize / 40);
        }
        for (got, want) in heard.iter().zip([440.0, 880.0, 0.0, 1760.0, 0.0f32]) {
            assert!((got - want).abs() < 3.0, "{heard:?}");
        }
        assert!(!c.voices[0].busy());
        assert!(!c.set_seq(0, &[0; 33], 10.0, 0), "too long");
    }

    #[test]
    fn repeats_die_away_to_nothing() {
        let mut c = playing(|c| {
            c.echo.set(0.1, 0.5, 4000.0, 0.3, 0.0);
            c.voices[0].send = 1.0;
        });
        c.render(2400);
        c.voices[0].note_off();
        c.render(7200);
        // From 0.1 s after the note comes its echo.
        c.out.clear();
        c.render(2400);
        assert!(rms(&left(&c)) > 0.01);
        c.render(RATE as usize * 6);
        assert_eq!(c.echo.awake, 0, "the tape has stopped");
    }

    #[test]
    fn the_echo_can_howl_but_not_run_away() {
        for smear in [0.0, 1.0] {
            let mut c = playing(|c| {
                c.echo.set(0.05, 1.2, 20_000.0, 1.0, smear);
                c.voices[0].send = 1.0;
            });
            c.render(RATE as usize * 4);
            c.out.clear();
            c.render(RATE as usize);
            assert!(c.out.iter().all(|x| x.abs() <= 1.0));
            assert!(rms(&left(&c)) > 0.05, "and it should howl");
        }
    }

    #[test]
    fn a_reset_is_silent_soon_and_does_not_click() {
        let mut c = playing(|c| {
            c.voices[0].set_freq(100.0);
            plug(c, 0, src::LFO_A, dst::PAN, 1.0);
        });
        c.render(2405);
        c.reset(0);
        c.render(4800);
        let s = left(&c);
        let jump = (1..s.len()).map(|i| (s[i] - s[i - 1]).abs()).fold(0.0, f32::max);
        assert!(jump < 0.02, "jumps by {jump}");
        assert!(s[2405 + 1000..].iter().all(|x| x.abs() < 0.02));
        assert_eq!(c.voices[0].patch.len, 0);
    }

    #[test]
    fn a_note_can_let_go_by_itself() {
        let mut c = playing(|c| c.voices[0].gate = 4800);
        c.render(4700);
        assert!(c.voices[0].held_down());
        c.render(200);
        assert!(!c.voices[0].held_down() && c.voices[0].busy());
    }

    #[test]
    fn the_sdk_and_the_console_agree_on_numbers() {
        use lumen_sdk::snd;
        assert_eq!(snd::CHANNELS as usize, VOICES);
        let sources = [
            (snd::LFO_A, src::LFO_A),
            (snd::LFO_B, src::LFO_B),
            (snd::ENV, src::ENV),
            (snd::ENV2, src::ENV2),
            (snd::SEQ, src::SEQ),
            (snd::KNOB, src::KNOB),
            (snd::PITCH, src::PITCH),
            (snd::RAND, src::RAND),
            (snd::NOISE, src::NOISE),
            (snd::channel(7), src::CHANNEL + 7),
            (snd::env_of(7), src::ENV_OF + 7),
        ];
        for (theirs, ours) in sources {
            assert_eq!(theirs.0 as usize, ours);
            let both = Cord { src: snd::SEQ.times(theirs).0, ..Cord::default() };
            assert_eq!(both.sources(), (src::SEQ, Some(ours)));
        }
        let places = [
            (snd::TO_PITCH, dst::PITCH),
            (snd::TO_PHASE, dst::PHASE),
            (snd::TO_SHAPE, dst::SHAPE),
            (snd::TO_LEVEL, dst::LEVEL),
            (snd::TO_RING, dst::RING),
            (snd::TO_PAN, dst::PAN),
            (snd::TO_CUTOFF, dst::CUTOFF),
            (snd::TO_RESONANCE, dst::RESONANCE),
            (snd::TO_DRIVE, dst::DRIVE),
            (snd::TO_CRUSH, dst::CRUSH),
            (snd::TO_SEND, dst::SEND),
            (snd::TO_LFO_A, dst::LFO_RATE),
        ];
        assert!(places.iter().all(|(theirs, ours)| theirs.0 as usize == *ours));
        assert_eq!([snd::SMOOTH, snd::LOOP, snd::PINGPONG, snd::REVERSE], [pcm::SMOOTH, pcm::LOOP, pcm::PINGPONG, pcm::REVERSE]);
        assert_eq!([snd::SEQ_LOOP, snd::SEQ_PLUCK], [modular::SEQ_LOOP, modular::SEQ_PLUCK]);
        assert_eq!(snd::REST, modular::REST);
    }

    #[test]
    fn frame_pacing_is_exact() {
        let mut c = Chip::default();
        for _ in 0..60 {
            c.render_frame(60);
        }
        assert_eq!(c.out.len(), RATE as usize * 2);
        let mut c = Chip::default();
        for _ in 0..7 {
            c.render_frame(7);
        }
        assert_eq!(c.out.len(), RATE as usize * 2);
    }
}

