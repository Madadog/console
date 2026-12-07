//! Sound chip: four voices, each a wavetable or noise oscillator, an ADSR
//! envelope, a resonant state-variable filter, volume and pan.
//!
//! Oscillators are band-limited. Both kinds produce a step signal (a wavetable
//! is played as a staircase, as on classic wave channels; noise is the output
//! of an LFSR), and every step is drawn as a band-limited step (BLEP): a
//! windowed-sinc step placed at the exact fractional time of the step. That
//! keeps the chip character while removing the aliasing a naive chip
//! produces. The price is `BLEP_HALF` samples of latency.

use std::f64::consts::PI;
use std::sync::OnceLock;

pub const RATE: u32 = 48_000;
pub const VOICES: usize = 4;
pub const MAX_WAVE: usize = 64;

/// Half the BLEP kernel length, in samples (also the added latency).
const BLEP_HALF: usize = 16;
const BLEP_TAPS: usize = 2 * BLEP_HALF;
/// Fractional-time resolution of the BLEP table.
const BLEP_PHASES: usize = 64;
const RING: usize = 64;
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
    pub ring: [f32; RING],
    pub n: usize,
}

impl Default for Blep {
    fn default() -> Self {
        Blep { ring: [0.0; RING], n: 0 }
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
        for i in 0..BLEP_TAPS {
            let r = a[i] + (b[i] - a[i]) * f;
            let idx = (self.n + RING + i - BLEP_HALF) % RING;
            self.ring[idx] += delta * r;
        }
    }

    /// Add the naive value of the current sample and return the finished
    /// sample from `BLEP_HALF` samples ago.
    fn push(&mut self, naive: f32) -> f32 {
        self.ring[self.n % RING] += naive;
        let out_idx = (self.n + RING - BLEP_HALF) % RING;
        let out = self.ring[out_idx];
        self.ring[out_idx] = 0.0;
        self.n = (self.n + 1) % RING;
        out
    }
}

// ------------------------------------------------------------- the voice

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    Wave,
    /// LFSR noise; `short` uses a 7-bit register for metallic, pitched noise.
    Noise { short: bool },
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

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Stage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
}

#[derive(Clone)]
pub struct Voice {
    // Registers the cart writes.
    pub source: Source,
    pub wave: [f32; MAX_WAVE],
    pub wave_len: usize,
    pub freq: f32,
    pub volume: f32,
    pub pan: f32,
    pub attack: f32,
    pub decay: f32,
    pub sustain: f32,
    pub release: f32,
    pub filter: FilterMode,
    pub cutoff: f32,
    pub resonance: f32,

    // Running state.
    pub phase: f64,
    pub lfsr: u16,
    pub level: f32,
    pub blep: Blep,
    pub stage: Stage,
    pub env: f32,
    pub release_from: f32,
    pub vol_now: f32,
    pub cutoff_now: f32,
    pub ic1: f32,
    pub ic2: f32,
    /// Samples since the voice last made sound (lets idle voices be skipped).
    pub quiet: u32,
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
            freq: 440.0,
            volume: 0.5,
            pan: 0.0,
            attack: 0.002,
            decay: 0.0,
            sustain: 1.0,
            release: 0.03,
            filter: FilterMode::Off,
            cutoff: 8000.0,
            resonance: 0.0,
            phase: 0.0,
            lfsr: 0x7fff,
            level: 0.0,
            blep: Blep::default(),
            stage: Stage::Idle,
            env: 0.0,
            release_from: 0.0,
            vol_now: 0.0,
            cutoff_now: 8000.0,
            ic1: 0.0,
            ic2: 0.0,
            quiet: u32::MAX,
        }
    }
}

impl Voice {
    pub fn note_on(&mut self) {
        self.stage = Stage::Attack;
        self.quiet = 0;
    }

    pub fn note_off(&mut self) {
        if self.stage != Stage::Idle {
            self.stage = Stage::Release;
            self.release_from = self.env;
        }
    }

    fn naive_value(&self) -> f32 {
        match self.source {
            Source::Wave => self.wave[(self.phase as usize) % self.wave_len.max(1)],
            Source::Noise { .. } => self.level,
        }
    }

    /// Advance the oscillator one sample, emitting band-limited steps.
    fn oscillate(&mut self) -> f32 {
        let rate = RATE as f64;
        match self.source {
            Source::Wave => {
                let n = self.wave_len.max(1);
                let f = (self.freq as f64).clamp(0.0, rate / 2.0);
                let steps = f * n as f64 / rate; // table steps per sample
                if steps > 0.0 {
                    let start = self.phase;
                    let end = start + steps;
                    let mut k = start.floor() + 1.0;
                    while k <= end {
                        let d = (k - start) / steps; // 0..1 through this sample
                        let from = self.wave[(k as usize - 1) % n];
                        let to = self.wave[k as usize % n];
                        if from != to {
                            self.blep.step((1.0 - d) as f32, to - from);
                        }
                        k += 1.0;
                    }
                    self.phase = end % n as f64;
                }
            }
            Source::Noise { short } => {
                let clocks = (self.freq as f64).clamp(0.0, MAX_NOISE_CLOCK) / rate;
                if clocks > 0.0 {
                    let start = self.phase;
                    let end = start + clocks;
                    let mut k = start.floor() + 1.0;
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
        }
        self.blep.push(self.naive_value())
    }

    fn envelope(&mut self) -> f32 {
        let dt = 1.0 / RATE as f32;
        match self.stage {
            Stage::Idle => self.env = 0.0,
            Stage::Attack => {
                self.env += if self.attack > dt { dt / self.attack } else { 1.0 };
                if self.env >= 1.0 {
                    self.env = 1.0;
                    self.stage = Stage::Decay;
                }
            }
            Stage::Decay => {
                let s = self.sustain.clamp(0.0, 1.0);
                self.env -= if self.decay > dt { (1.0 - s) * dt / self.decay } else { 1.0 };
                if self.env <= s {
                    self.env = s;
                    self.stage = Stage::Sustain;
                }
            }
            Stage::Sustain => self.env = self.sustain.clamp(0.0, 1.0),
            Stage::Release => {
                self.env -= if self.release > dt { self.release_from * dt / self.release } else { 1.0 };
                if self.env <= 0.0 {
                    self.env = 0.0;
                    self.stage = Stage::Idle;
                }
            }
        }
        self.env
    }

    /// Topology-preserving state-variable filter (Simper / Cytomic).
    fn filter(&mut self, x: f32) -> f32 {
        if self.filter == FilterMode::Off {
            return x;
        }
        let fc = self.cutoff_now.clamp(10.0, RATE as f32 * 0.45);
        let g = (std::f32::consts::PI * fc / RATE as f32).tan();
        let k = 2.0 - 1.96 * self.resonance.clamp(0.0, 1.0);
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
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

    /// One sample, or `None` when the voice is silent and settled.
    fn sample(&mut self) -> Option<f32> {
        let smooth = 1.0 - (-1.0 / (0.004 * RATE as f32)).exp();
        self.vol_now += (self.volume.clamp(0.0, 1.0) - self.vol_now) * smooth;
        self.cutoff_now += (self.cutoff - self.cutoff_now) * smooth;
        let env = self.envelope();
        let amp = env * self.vol_now;
        if amp.abs() < 1e-5 && self.stage == Stage::Idle {
            self.quiet = self.quiet.saturating_add(1);
            if self.quiet > RING as u32 * 4 {
                return None;
            }
        } else {
            self.quiet = 0;
        }
        let osc = self.oscillate();
        Some(self.filter(osc) * amp)
    }
}

// --------------------------------------------------------------- the chip

#[derive(Clone)]
pub struct Chip {
    pub voices: [Voice; VOICES],
    pub master: f32,
    /// DC blocker state per side.
    pub dc: [(f32, f32); 2],
    /// Frame pacing remainder, in units of 1/fps samples.
    pub carry: u64,
    /// Rendered interleaved stereo samples, drained by the frontend.
    pub out: Vec<f32>,
}

impl Default for Chip {
    fn default() -> Self {
        Chip { voices: Default::default(), master: 1.0, dc: [(0.0, 0.0); 2], carry: 0, out: Vec::new() }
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
        v.source = Source::Wave;
        v.phase %= v.wave_len as f64;
        true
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
        self.out.reserve(frames * 2);
        let hp = 1.0 - 2.0 * std::f32::consts::PI * 10.0 / RATE as f32;
        for _ in 0..frames {
            let (mut l, mut r) = (0.0f32, 0.0f32);
            for v in &mut self.voices {
                if let Some(s) = v.sample() {
                    let a = (v.pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
                    l += s * a.cos();
                    r += s * a.sin();
                }
            }
            for (side, x) in [l, r].into_iter().enumerate() {
                // DC blocker, then gain and a soft clip.
                let (px, py) = self.dc[side];
                let y = x - px + hp * py;
                self.dc[side] = (x, y);
                let g = y * 0.35 * self.master;
                self.out.push(g * soft_knee(g));
            }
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
        v.attack = 0.0;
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
        assert_eq!(c.voices[0].stage, Stage::Idle);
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

