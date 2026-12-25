//! The music, as notes. A theme for each act, laid down in layers: the calm
//! of an open room is an arpeggio over long bass notes, a fight brings in
//! the drums and gets the bass moving, and a boss gets the tune on top. The
//! layers share one clock, so they come and go without missing a beat.
//!
//! Nothing here makes a sound: `music.rs` plays what this says.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    /// The menus: the first act's theme, tune and all, without the drums.
    Title,
    Calm,
    Fight,
    Boss,
}

/// Who plays a note.
pub const BASS: usize = 0;
pub const ARP: usize = 1;
pub const LEAD: usize = 2;
pub const DRUM: usize = 3;
pub const PARTS: usize = 4;

/// A note starting on a step: its pitch in MIDI (for a drum, which drum),
/// how many steps it lasts, and how loud it is, 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Note {
    pub midi: f32,
    pub steps: f32,
    pub vol: f32,
}

pub const KICK: f32 = 0.0;
pub const SNARE: f32 = 1.0;
pub const HAT: f32 = 2.0;

/// Sixteenths in a bar, and bars in a theme.
pub const BAR: usize = 16;
pub const BARS: usize = 8;
pub const LOOP: usize = BAR * BARS;

pub struct Theme {
    pub bpm: f32,
    /// The MIDI note of the scale's first degree, for the tune.
    root: f32,
    scale: [u8; 7],
    /// The degree each bar's chord is built on.
    pub chords: [u8; BARS],
    /// The tune, in eighths: `1` to `7` are degrees of the scale, `a` to `g`
    /// the same an octave down, `A` to `G` an octave up, `-` holds and `.`
    /// rests.
    pub tune: &'static str,
    /// Which note of the chord the arpeggio plays on each sixteenth.
    arp: [u8; BAR],
    /// A sixteenth each: `x` the root, `o` its octave, `5` its fifth.
    bass: &'static str,
    bass_boss: &'static str,
    /// A sixteenth each: `k`ick, `s`nare, `h`at.
    drums: &'static str,
    drums_boss: &'static str,
}

pub const THEMES: [Theme; 4] = [
    // The Fallows: D dorian, an easy walk.
    Theme {
        bpm: 104.0,
        root: 62.0,
        scale: [0, 2, 3, 5, 7, 9, 10],
        chords: [1, 7, 4, 1, 1, 3, 7, 4],
        tune: "1-3-5-432---4-2-4-6-5-4-3-1-....5-A-7-5-7-5-3-5-4-2-g-2-4---6-2-",
        arp: [0, 1, 2, 3, 2, 1, 0, 1, 2, 3, 2, 1, 0, 1, 2, 1],
        bass: "x..x..x.x..x..o.",
        bass_boss: "x.xox.xox.xox5xo",
        drums: "k.h.s.h.k.k.s.h.",
        drums_boss: "k.hks.hhk.k.s.hs",
    },
    // The Kiln: A phrygian, all hammers.
    Theme {
        bpm: 122.0,
        root: 57.0,
        scale: [0, 1, 3, 5, 7, 8, 10],
        chords: [1, 2, 1, 7, 6, 7, 1, 1],
        tune: "1.1.2.1.2.2.4.2.5-4-2-1-g---....6-5-3-1-7-5-4-2-5-4-2-3-1---....",
        arp: [0, 0, 2, 0, 1, 0, 2, 0, 3, 0, 2, 0, 1, 0, 2, 1],
        bass: "x.xx.xx.x.xx.xo.",
        bass_boss: "xxoxxxoxxxoxxx5o",
        drums: "k..hs..hk.k.s..h",
        drums_boss: "k.khs.khk.kks.ss",
    },
    // The Hollow: C sharp minor, half asleep.
    Theme {
        bpm: 92.0,
        root: 61.0,
        scale: [0, 2, 3, 5, 7, 8, 10],
        chords: [1, 6, 3, 5, 1, 4, 6, 7],
        tune: "5---3---1---6---5---7---5---2---3-2-1---4-3-1---6-5-3-1-2---g---",
        arp: [0, 9, 2, 9, 1, 9, 3, 9, 2, 9, 1, 9, 3, 9, 2, 9],
        bass: "x.....x.o.....x.",
        bass_boss: "x..xx..ox..xx.5.",
        drums: "k...h...s...h.h.",
        drums_boss: "k.h.h.k.s.h.k.hs",
    },
    // The Silt: F lydian, in threes, like something swimming.
    Theme {
        bpm: 86.0,
        root: 65.0,
        scale: [0, 2, 4, 6, 7, 9, 11],
        chords: [1, 2, 1, 7, 6, 3, 2, 1],
        tune: "1--5--7-4--6--4-3--7--5-2-----..6--A--6-5--3--7-4--2--6-5-------",
        arp: [0, 1, 2, 0, 1, 2, 0, 1, 2, 3, 2, 1, 3, 2, 1, 2],
        bass: "x..x..x..x..x.o.",
        bass_boss: "x.xo.xx.xo.xx.5o",
        drums: "k..h..k..h..s.h.",
        drums_boss: "k.hk.hs.hk.hs.kh",
    },
];

impl Theme {
    pub fn steps_per_second(&self) -> f32 {
        self.bpm * 4.0 / 60.0
    }
    /// The MIDI note of a degree of the scale, 1 its first, over octaves.
    fn degree(&self, d: i32) -> f32 {
        let i = d - 1;
        self.root + self.scale[i.rem_euclid(7) as usize] as f32 + 12.0 * i.div_euclid(7) as f32
    }
    /// The degree of the tune starting on this eighth, and how many eighths
    /// it is held.
    pub fn sung(&self, eighth: usize) -> Option<(i32, u32)> {
        let t = self.tune.as_bytes();
        let d = match t[eighth] {
            c @ b'1'..=b'7' => (c - b'0') as i32,
            c @ b'a'..=b'g' => (c - b'a') as i32 - 6,
            c @ b'A'..=b'G' => (c - b'A') as i32 + 8,
            _ => return None,
        };
        let held = t[eighth + 1..].iter().take_while(|&&c| c == b'-').count() as u32;
        Some((d, held + 1))
    }
}

/// What each part starts on this step of the theme.
pub fn step(theme: &Theme, mood: Mood, step: usize) -> [Option<Note>; PARTS] {
    let step = step % LOOP;
    let (bar, at) = (step / BAR, step % BAR);
    let chord = theme.chords[bar] as i32;
    let mut out = [None; PARTS];

    // Two octaves under the tune, and never up among it.
    let low = |d: i32| {
        let n = theme.degree(d) - 24.0;
        if n > 47.0 { n - 12.0 } else { n }
    };
    let line = match mood {
        Mood::Title | Mood::Calm => b"x...............",
        Mood::Fight => theme.bass.as_bytes(),
        Mood::Boss => theme.bass_boss.as_bytes(),
    };
    let long = matches!(mood, Mood::Title | Mood::Calm);
    out[BASS] = match line[at] {
        b'x' => Some(low(chord)),
        b'o' => Some(low(chord) + 12.0),
        b'5' => Some(low(chord + 4)),
        _ => None,
    }
    .map(|midi| Note { midi, steps: if long { 13.0 } else { 1.6 }, vol: if long { 0.7 } else { 1.0 } });

    // In a fight every sixteenth; at rest every other, and softer.
    let k = theme.arp[at];
    if k < 9 && (matches!(mood, Mood::Fight | Mood::Boss) || at.is_multiple_of(2)) {
        let midi = theme.degree(chord + [0, 2, 4, 7][k as usize]);
        let vol = if long { 0.75 } else { 0.6 } * if at.is_multiple_of(4) { 1.0 } else { 0.75 };
        out[ARP] = Some(Note { midi: if midi > 79.0 { midi - 12.0 } else { midi }, steps: if long { 2.5 } else { 1.2 }, vol });
    }

    if matches!(mood, Mood::Title | Mood::Boss) && at.is_multiple_of(2) {
        if let Some((d, held)) = theme.sung(step / 2) {
            let up = if mood == Mood::Boss { 12.0 } else { 0.0 };
            out[LEAD] = Some(Note { midi: theme.degree(d) + up, steps: held as f32 * 2.0 - 0.4, vol: 1.0 });
        }
    }

    let beat = match mood {
        Mood::Title | Mood::Calm => None,
        Mood::Fight => Some(theme.drums),
        Mood::Boss => Some(theme.drums_boss),
    };
    out[DRUM] = beat.and_then(|b| match b.as_bytes()[at] {
        b'k' => Some(Note { midi: KICK, steps: 1.0, vol: 1.0 }),
        b's' => Some(Note { midi: SNARE, steps: 1.0, vol: 0.8 }),
        b'h' => Some(Note { midi: HAT, steps: 0.5, vol: 0.4 }),
        _ => None,
    });
    out
}
