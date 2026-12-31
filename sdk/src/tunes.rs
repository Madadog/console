//! Sound effects and songs, as Amigo's workshop makes them, and how they are
//! played on the sound chip.
//!
//! The console plays them in the workshop with the same code, so this file only
//! needs `core`, and gets at the chip through [`Synth`].

/// Ready-made 32-sample wavetables.
pub mod waves {
    pub const SQUARE: [i8; 32] = pulse(16);
    pub const PULSE25: [i8; 32] = pulse(8);
    pub const PULSE12: [i8; 32] = pulse(4);
    pub const SAW: [i8; 32] = [
        -127, -119, -111, -102, -94, -86, -78, -70, -61, -53, -45, -37, -29, -20, -12, -4,
        4, 12, 20, 29, 37, 45, 53, 61, 70, 78, 86, 94, 102, 111, 119, 127,
    ];
    pub const TRIANGLE: [i8; 32] = [
        -127, -111, -95, -79, -64, -48, -32, -16, 0, 16, 32, 48, 64, 79, 95, 111,
        127, 111, 95, 79, 64, 48, 32, 16, 0, -16, -32, -48, -64, -79, -95, -111,
    ];
    pub const SINE: [i8; 32] = [
        0, 25, 49, 71, 90, 106, 117, 125, 127, 125, 117, 106, 90, 71, 49, 25,
        0, -25, -49, -71, -90, -106, -117, -125, -127, -125, -117, -106, -90, -71, -49, -25,
    ];

    /// A pulse that is high for `high` of 32 samples.
    pub const fn pulse(high: usize) -> [i8; 32] {
        let mut w = [-127i8; 32];
        let mut i = 0;
        while i < high && i < 32 {
            w[i] = 127;
            i += 1;
        }
        w
    }
}

/// Frequency of a MIDI note number; fractional notes bend the pitch.
pub fn note_hz(midi: f32) -> f32 {
    const SEMI: [f32; 13] = [
        1.0, 1.059_463_1, 1.122_462, 1.189_207_1, 1.259_921, 1.334_839_9, core::f32::consts::SQRT_2, 1.498_307_1,
        1.587_401_1, 1.681_792_8, 1.781_797_4, 1.887_748_6, 2.0,
    ];
    let x = midi - 69.0;
    let oct = if x >= 0.0 { (x / 12.0) as i32 } else { (x / 12.0) as i32 - 1 };
    let rem = x - oct as f32 * 12.0;
    let i = (rem as usize).min(11);
    let f = rem - i as f32;
    // Interpolate in the log domain closely enough: blend the ratios.
    let ratio = SEMI[i] * (1.0 + f * (SEMI[1] - 1.0));
    let mut hz = 440.0 * ratio;
    let mut o = oct;
    while o > 0 {
        hz *= 2.0;
        o -= 1;
    }
    while o < 0 {
        hz *= 0.5;
        o += 1;
    }
    hz
}

/// What a sound is made of: a number for each of these.
pub const WAVE: usize = 0;
/// In semitones, with middle C at 60.
pub const NOTE: usize = 1;
/// How many semitones it moves by the time it ends.
pub const SLIDE: usize = 2;
/// How many semitones it jumps half way through.
pub const HOP: usize = 3;
/// In sixtieths of a second, as are [`ATTACK`] and [`FADE`].
pub const LENGTH: usize = 4;
pub const ATTACK: usize = 5;
pub const FADE: usize = 6;
/// These are in percent.
pub const VOLUME: usize = 7;
pub const VIBRATO: usize = 8;
pub const TONE: usize = 9;
pub const DIRT: usize = 10;
pub const ECHO: usize = 11;

pub struct Knob {
    pub name: &'static str,
    pub min: i16,
    pub max: i16,
    pub start: i16,
}

const fn knob(name: &'static str, min: i16, max: i16, start: i16) -> Knob {
    Knob { name, min, max, start }
}

pub const KNOBS: [Knob; 12] = [
    knob("wave", 0, 7, 3),
    knob("note", 12, 108, 60),
    knob("slide", -48, 48, 0),
    knob("hop", -24, 24, 0),
    knob("length", 1, 240, 8),
    knob("attack", 0, 120, 0),
    knob("fade", 0, 240, 8),
    knob("volume", 0, 100, 60),
    knob("vibrato", 0, 100, 0),
    knob("tone", 0, 100, 100),
    knob("dirt", 0, 100, 0),
    knob("echo", 0, 100, 0),
];

pub const WAVE_NAMES: [&str; 8] = ["sine", "triangle", "saw", "square", "pulse", "thin", "noise", "metal"];

pub const NAME: usize = 12;
pub const SOUNDS: usize = 32;
pub const PATTERNS: usize = 32;
pub const STEPS: usize = 32;
pub const TRACKS: usize = 4;
pub const SONG: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Sound {
    /// Ends at the first 0. No name means that the slot is empty.
    pub name: [u8; NAME],
    pub knobs: [i16; KNOBS.len()],
}

impl Sound {
    pub const EMPTY: Sound = {
        let mut knobs = [0; KNOBS.len()];
        let mut i = 0;
        while i < KNOBS.len() {
            knobs[i] = KNOBS[i].start;
            i += 1;
        }
        Sound { name: [0; NAME], knobs }
    };

    pub fn name(&self) -> &str {
        let n = self.name.iter().position(|&c| c == 0).unwrap_or(NAME);
        core::str::from_utf8(&self.name[..n]).unwrap_or("")
    }
}

/// A note and a sound's number plus one; `[0, 0]` for none.
pub type Cell = [u8; 2];
pub type Pattern = [[Cell; TRACKS]; STEPS];

/// Everything in a sound file: 32 sounds, 32 patterns of four tracks, and the
/// order in which the song plays them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Tunes {
    pub sounds: [Sound; SOUNDS],
    pub patterns: [Pattern; PATTERNS],
    pub song: [u8; SONG],
    pub song_len: usize,
    /// Beats a minute, of four steps each.
    pub tempo: u16,
}

/// Reads words off a line.
struct Words<'a> {
    b: &'a [u8],
    at: usize,
}

impl Words<'_> {
    /// Where the next word on this line starts and ends.
    const fn next(&mut self) -> (usize, usize) {
        while self.at < self.b.len() && matches!(self.b[self.at], b' ' | b'\t' | b'\r') {
            self.at += 1;
        }
        let from = self.at;
        while self.at < self.b.len() && !matches!(self.b[self.at], b' ' | b'\t' | b'\r' | b'\n') {
            self.at += 1;
        }
        (from, self.at)
    }

    const fn is(&self, (from, to): (usize, usize), word: &str) -> bool {
        let w = word.as_bytes();
        let mut i = 0;
        while i < w.len() {
            if from + i >= to || self.b[from + i] != w[i] {
                return false;
            }
            i += 1;
        }
        to - from == w.len()
    }

    /// A whole number between `lo` and `hi`, or `None`.
    const fn number(&self, from: usize, to: usize, lo: i32, hi: i32) -> Option<i32> {
        let less = from < to && self.b[from] == b'-';
        let mut i = if less { from + 1 } else { from };
        if i >= to || to - i > 6 {
            return None;
        }
        let mut v = 0;
        while i < to {
            if !self.b[i].is_ascii_digit() {
                return None;
            }
            v = v * 10 + (self.b[i] - b'0') as i32;
            i += 1;
        }
        let v = if less { -v } else { v };
        if v < lo || v > hi { None } else { Some(v) }
    }

    const fn end(&mut self) {
        while self.at < self.b.len() && self.b[self.at] != b'\n' {
            self.at += 1;
        }
        self.at += 1;
    }
}

impl Tunes {
    pub const EMPTY: Tunes =
        Tunes { sounds: [Sound::EMPTY; SOUNDS], patterns: [[[[0; 2]; TRACKS]; STEPS]; PATTERNS], song: [0; SONG], song_len: 0, tempo: 120 };

    /// Reads a sound file. An error is the number of the line that is wrong.
    pub const fn parse(b: &[u8]) -> Result<Tunes, usize> {
        let mut t = Tunes::EMPTY;
        let mut w = Words { b, at: 0 };
        let (mut line, mut sounds) = (1, 0);
        // The pattern being read, and its next row.
        let (mut pattern, mut row) = (PATTERNS, STEPS);
        while w.at < b.len() {
            let first = w.next();
            if first.0 == first.1 || b[first.0] == b'#' || w.is(first, "amigo-sounds") {
                // Nothing on this line.
            } else if w.is(first, "sound") {
                if sounds == SOUNDS {
                    return Err(line);
                }
                let s = &mut t.sounds[sounds];
                let (from, to) = w.next();
                let mut i = from;
                while i < to && i - from < NAME {
                    if !(to - from == 1 && b[i] == b'-') {
                        s.name[i - from] = b[i];
                    }
                    i += 1;
                }
                let mut k = 0;
                while k < KNOBS.len() {
                    let (from, to) = w.next();
                    match w.number(from, to, KNOBS[k].min as i32, KNOBS[k].max as i32) {
                        Some(v) => s.knobs[k] = v as i16,
                        None => return Err(line),
                    }
                    k += 1;
                }
                sounds += 1;
            } else if w.is(first, "tempo") {
                let (from, to) = w.next();
                match w.number(from, to, 20, 400) {
                    Some(v) => t.tempo = v as u16,
                    None => return Err(line),
                }
            } else if w.is(first, "song") {
                t.song_len = 0;
                loop {
                    let (from, to) = w.next();
                    if from == to {
                        break;
                    }
                    match w.number(from, to, 0, PATTERNS as i32 - 1) {
                        Some(v) if t.song_len < SONG => t.song[t.song_len] = v as u8,
                        _ => return Err(line),
                    }
                    t.song_len += 1;
                }
            } else if w.is(first, "pattern") {
                let (from, to) = w.next();
                match w.number(from, to, 0, PATTERNS as i32 - 1) {
                    Some(v) => (pattern, row) = (v as usize, 0),
                    None => return Err(line),
                }
            } else if row < STEPS {
                let (mut cell, mut track) = (first, 0);
                while track < TRACKS {
                    let (from, to) = cell;
                    if !w.is(cell, ".") {
                        let mut mid = from;
                        while mid < to && b[mid] != b':' {
                            mid += 1;
                        }
                        let note = w.number(from, mid, 1, 127);
                        let sound = if mid < to { w.number(mid + 1, to, 0, SOUNDS as i32 - 1) } else { None };
                        match (note, sound) {
                            (Some(n), Some(s)) => t.patterns[pattern][row][track] = [n as u8, s as u8 + 1],
                            _ => return Err(line),
                        }
                    }
                    cell = w.next();
                    track += 1;
                }
                row += 1;
            } else {
                return Err(line);
            }
            w.end();
            line += 1;
        }
        Ok(t)
    }

    /// The number of the sound with this name.
    pub fn find(&self, name: &str) -> Option<usize> {
        self.sounds.iter().position(|s| s.name[0] != 0 && s.name() == name)
    }
}

/// What a sound needs of the chip. Carts have it from the console; the console
/// itself has the chip at hand.
pub trait Synth {
    fn reset(&mut self, ch: i32);
    fn wave(&mut self, ch: i32, table: &[i8]);
    fn noise(&mut self, ch: i32, short: bool);
    fn freq(&mut self, ch: i32, hz: f32);
    fn vol(&mut self, ch: i32, vol: f32);
    fn env(&mut self, ch: i32, attack: f32, decay: f32, sustain: f32, release: f32);
    /// The second envelope, falling to nothing in `secs`, moves the pitch.
    fn bend(&mut self, ch: i32, octaves: f32, secs: f32);
    /// A second step, this many semitones away. `hz` steps a second.
    fn hop(&mut self, ch: i32, semitones: i8, hz: f32);
    fn vibrato(&mut self, ch: i32, octaves: f32, hz: f32);
    fn lowpass(&mut self, ch: i32, hz: f32);
    fn drive(&mut self, ch: i32, amount: f32);
    fn send(&mut self, ch: i32, amount: f32);
    fn on_for(&mut self, ch: i32, secs: f32);
}

/// Plays a sound on a channel, on its own note or another.
pub fn strike(chip: &mut impl Synth, ch: i32, s: &Sound, note: Option<i32>) {
    let k = &s.knobs;
    let part = |i: usize| k[i] as f32 / 100.0;
    let secs = k[LENGTH] as f32 / 60.0;
    chip.reset(ch);
    // How often noise changes is what gives it a pitch, and that takes more.
    let up = match k[WAVE] {
        6 | 7 => 16.0,
        _ => 1.0,
    };
    match k[WAVE] {
        0 => chip.wave(ch, &waves::SINE),
        1 => chip.wave(ch, &waves::TRIANGLE),
        2 => chip.wave(ch, &waves::SAW),
        3 => chip.wave(ch, &waves::SQUARE),
        4 => chip.wave(ch, &waves::PULSE25),
        5 => chip.wave(ch, &waves::PULSE12),
        n => chip.noise(ch, n == 7),
    }
    let note = note.unwrap_or(k[NOTE] as i32) as f32;
    chip.freq(ch, note_hz(note + k[SLIDE] as f32) * up);
    if k[SLIDE] != 0 {
        chip.bend(ch, -(k[SLIDE] as f32) / 12.0, secs);
    }
    if k[HOP] != 0 {
        chip.hop(ch, k[HOP] as i8, 2.0 / secs);
    }
    if k[VIBRATO] != 0 {
        chip.vibrato(ch, part(VIBRATO) / 6.0, 6.0);
    }
    if k[TONE] < 100 {
        chip.lowpass(ch, note_hz(40.0 + k[TONE] as f32 * 0.95));
    }
    if k[DIRT] != 0 {
        chip.drive(ch, part(DIRT));
    }
    if k[ECHO] != 0 {
        chip.send(ch, part(ECHO) * 0.7);
    }
    chip.vol(ch, part(VOLUME));
    chip.env(ch, k[ATTACK] as f32 / 60.0, 0.0, 1.0, (k[FADE] as f32 / 60.0).max(0.004));
    chip.on_for(ch, secs);
}

/// Plays the patterns of a song one after the other, on channels 0 to 3.
#[derive(Clone, Copy, Debug, Default)]
pub struct Player {
    pub playing: bool,
    /// Where in the song it is, or which pattern it plays over and over.
    pub place: usize,
    pub alone: bool,
    /// The step that is sounding.
    pub step: usize,
    /// Seconds until the next.
    wait: f32,
    fresh: bool,
}

impl Player {
    pub const STOPPED: Player = Player { playing: false, place: 0, alone: false, step: 0, wait: 0.0, fresh: false };

    /// Starts the song, from one of its patterns, or a single pattern `alone`.
    pub fn start(&mut self, place: usize, alone: bool) {
        *self = Player { playing: true, place, alone, step: 0, wait: 0.0, fresh: true };
    }

    /// Which pattern is on.
    pub fn pattern(&self, t: &Tunes) -> usize {
        if self.alone { self.place % PATTERNS } else { t.song[self.place % SONG] as usize % PATTERNS }
    }

    /// Lets `dt` seconds go by.
    pub fn tick(&mut self, t: &Tunes, chip: &mut impl Synth, dt: f32) {
        if !self.playing || (!self.alone && t.song_len == 0) {
            return;
        }
        self.wait -= dt;
        // A little early rather than a whole frame late.
        while self.wait <= 0.0005 {
            if !core::mem::take(&mut self.fresh) {
                self.step += 1;
                if self.step == STEPS {
                    self.step = 0;
                    if !self.alone {
                        self.place = (self.place + 1) % t.song_len;
                    }
                }
            }
            self.wait += 15.0 / t.tempo.max(20) as f32;
            for (track, &[note, sound]) in t.patterns[self.pattern(t)][self.step].iter().enumerate() {
                if let Some(s) = (sound as usize).checked_sub(1).and_then(|n| t.sounds.get(n)) {
                    strike(chip, track as i32, s, Some(note as i32));
                }
            }
        }
    }
}
