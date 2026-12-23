//! A tape echo that channels send to. The repeats go round a stereo loop,
//! losing treble and picking up wobble each time; `smear` blurs them until
//! they are a room instead.

/// The tape: 1.36 s at 48 kHz, a power of two so positions wrap cheaply.
pub const TAPE: usize = 1 << 16;
pub const MAX_TIME: f32 = 1.3;
/// Lengths of the four blurring all-pass filters per side. They share no
/// factors, so their echoes don't pile up into a note.
pub const BLUR: [[usize; 4]; 2] = [[113, 337, 877, 1559], [127, 373, 941, 1709]];
/// Room for one side's filters, laid end to end.
pub const BLUR_LEN: usize = 127 + 373 + 941 + 1709;
const RATE: f32 = super::RATE as f32;

#[derive(Clone)]
pub struct Echo {
    pub time: f32,
    pub feedback: f32,
    pub tone: f32,
    pub wobble: f32,
    pub smear: f32,

    /// The tape is 16-bit, rounded towards zero, so repeats die away to true
    /// silence instead of lingering as numbers too small to hear.
    pub tape: [Vec<i16>; 2],
    pub blur: [Vec<f32>; 2],
    pub spots: [[u32; 4]; 2],
    pub head: u32,
    /// Delay in samples right now; it glides to `time` like a motor would.
    pub delay: f32,
    pub low: [f32; 2],
    pub rumble: [f32; 2],
    pub wow: u32,
    pub flutter: u32,
    /// Samples of silence left before the tape can stop; 0 when stopped.
    pub awake: u32,
    /// Worked out from `tone` and `smear` by `set`.
    damp: f32,
    turn: (f32, f32),
}

impl Default for Echo {
    fn default() -> Self {
        let mut e = Echo {
            time: 0.3,
            feedback: 0.4,
            tone: 3000.0,
            wobble: 0.2,
            smear: 0.0,
            tape: [Vec::new(), Vec::new()],
            blur: [Vec::new(), Vec::new()],
            spots: [[0; 4]; 2],
            head: 0,
            delay: 0.3 * RATE,
            low: [0.0; 2],
            rumble: [0.0; 2],
            wow: 0,
            flutter: 0,
            awake: 0,
            damp: 0.0,
            turn: (0.0, 1.0),
        };
        e.set(e.time, e.feedback, e.tone, e.wobble, e.smear);
        e
    }
}

/// Soft limit at ±1, close to `tanh`.
pub fn saturate(x: f32) -> f32 {
    let x = x.clamp(-3.0, 3.0);
    x * (27.0 + x * x) / (27.0 + 9.0 * x * x)
}

impl Echo {
    pub fn set(&mut self, time: f32, feedback: f32, tone: f32, wobble: f32, smear: f32) {
        self.time = time.clamp(0.005, MAX_TIME);
        // Past 1 the loop howls; the tape's saturation keeps that bounded.
        self.feedback = feedback.clamp(0.0, 1.2);
        self.tone = tone.clamp(100.0, 20_000.0);
        self.wobble = wobble.clamp(0.0, 1.0);
        self.smear = smear.clamp(0.0, 1.0);
        self.damp = 1.0 - (-2.0 * std::f32::consts::PI * self.tone / RATE).exp();
        self.turn = (self.smear * 0.6).sin_cos();
        if self.awake == 0 {
            self.delay = self.time * RATE;
        }
    }

    /// Silence the tape without touching its settings.
    pub fn wipe(&mut self) {
        let e = std::mem::take(self);
        self.set(e.time, e.feedback, e.tone, e.wobble, e.smear);
    }

    /// One sample in, the repeats out. Costs nothing while there are none.
    pub fn process(&mut self, dry: [f32; 2]) -> [f32; 2] {
        if dry != [0.0; 2] {
            if self.awake == 0 {
                self.tape.iter_mut().for_each(|t| t.resize(TAPE, 0));
                self.blur.iter_mut().for_each(|b| b.resize(BLUR_LEN, 0.0));
            }
            self.awake = TAPE as u32 + 1;
        } else if self.awake == 0 {
            return [0.0; 2];
        }
        self.delay += (self.time * RATE - self.delay) * (1.0 / (0.12 * RATE));
        self.wow = self.wow.wrapping_add((0.7 / RATE * 4294967296.0) as u32);
        self.flutter = self.flutter.wrapping_add((6.3 / RATE * 4294967296.0) as u32);
        let sway = super::modular::sine(self.wow) + 0.22 * super::modular::sine(self.flutter);
        let back = (self.delay + sway * self.wobble * 0.0025 * RATE).clamp(1.0, TAPE as f32 - 2.0);
        let (whole, part) = (back as usize, back.fract());
        let head = self.head as usize;
        let mut wet = [0.0; 2];
        for (side, wet) in wet.iter_mut().enumerate() {
            let tape = &self.tape[side];
            let read = |d: usize| tape[(head + TAPE - d) % TAPE] as f32 / 32768.0;
            let x = read(whole) + (read(whole + 1) - read(whole)) * part;
            self.low[side] = settle(self.low[side] + (x - self.low[side]) * self.damp);
            // Take out what would build up below hearing.
            self.rumble[side] = settle(self.rumble[side] + (self.low[side] - self.rumble[side]) * 0.012);
            *wet = self.low[side] - self.rumble[side];
        }
        if self.smear > 0.0 {
            let g = 0.65 * self.smear;
            for (side, w) in wet.iter_mut().enumerate() {
                let mut base = 0;
                for (len, spot) in BLUR[side].into_iter().zip(&mut self.spots[side]) {
                    let cell = &mut self.blur[side][base + *spot as usize];
                    let y = *cell - g * *w;
                    *cell = settle(*w + g * y);
                    *w = y;
                    *spot = if *spot + 1 == len as u32 { 0 } else { *spot + 1 };
                    base += len;
                }
            }
            // Turn the sides into each other, which loses no energy.
            let (s, c) = self.turn;
            wet = [wet[0] * c - wet[1] * s, wet[0] * s + wet[1] * c];
        }
        let mut quiet = true;
        for side in 0..2 {
            let v = (saturate(dry[side] + wet[side] * self.feedback) * 32767.0) as i16;
            quiet &= v == 0;
            self.tape[side][head] = v;
        }
        self.head = ((head + 1) % TAPE) as u32;
        self.awake = if quiet { self.awake - 1 } else { TAPE as u32 + 1 };
        if self.awake == 0 {
            self.wipe();
        }
        wet
    }
}

/// Zero once it is far too quiet to hear: tiny floats are slow to work with.
pub fn settle(x: f32) -> f32 {
    if x.abs() < 1e-9 { 0.0 } else { x }
}
