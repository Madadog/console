//! Sound. `game.rs` says what happened ([`Sfx::play`]) and, once a frame, how
//! things are ([`Sfx::scene`]); everything about how that sounds is in here.
//!
//! What is played is in `score.rs`, and what plays it in `samples.rs`.
//!
//! The channels, and in brackets the rank of each thing. A thing that starts
//! can cut off what is on its channel only if its rank is as high; otherwise it
//! isn't heard. A loop has no rank, and comes back.
//!
//! | | In the flat | In a dream | THE CURVE | The street |
//! |---|---|---|---|---|
//! | 0 | narration, paper (0), talk (1), the pen (2) | + your breath (1) | talk, breath, the pen | talk |
//! | 1 | feet (0), hands (1-2) | feet (0), what the ground does (3), being grabbed (5) | feet | feet, the post box |
//! | 2 | clock (0), phone, knock (4) | its feet (1), doors (2-3), its attention (3), caught (5) | the crew (3) | birds (0), the tram's bell (3) |
//! | 3 | piano (1) | piano (1), from where you're going | singing (2) | piano (1) |
//! | 4 | piano (1) | water, embers, wind nearby: a loop | | piano (1) |
//! | 5 | piano (1) | whoever is there (1) | | piano (1), the low C |
//! | 6 | the room: a loop | the place: a loop | rain: a loop | the air: a loop |
//! | 7 | radio: a loop; or your heart (1) | your heart (1) | | the tram: a loop |
//!
//! Under the dreams it is as in a dream, and what lives there has 5 (1). The
//! recording is on 0 (talk) and 3 and 5 (singing).
//!
//! While a page is read over, the chord has 1 to 5 and 7, a channel for every
//! note, and the radio keeps out of it.
//!
//! Channels 1 to 6 have their knob on their filter, so that holding your
//! breath shuts the world out with one number.

use crate::samples::{self, BREATH, BREATH_OUT, EMBER, NAMES, NAME_LEN, PIANO, PIANO_LOW, RAIN, RATE, ROOM, TRAM, VOICE, WATER};
use crate::score::{self, amp, Loop, Note, TUNE};
use crate::script::Who;
use crate::words::Matter;
use lumen_sdk::snd::{self, waves};

pub use crate::score::Where;

/// Something that happens once.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cue {
    // The page.
    /// A letter of somebody's line.
    Letter(Who),
    /// Moving between choices; making one; not being let.
    Move,
    Choose,
    Refuse,
    PageTurn,
    BookOpen,
    BookShut,
    /// A pencil word rubbed out and another written; a word in ink.
    Pencil,
    Ink,
    Paper,
    // The flat.
    PhoneRings,
    PhoneDown,
    Knock,
    ClockTick,
    /// Bed; a waking at 4:04, with the heart going or not.
    Sleep,
    Wake { caught: bool },
    HandOnDoor,
    /// Step 0-6 of the door has been done.
    DoorStep(usize),
    // The dreams.
    Step { on: Option<Matter>, hurry: bool },
    /// Its step: how near, 0 far to 1 beside you, and which side, -1 to 1.
    ItsStep { near: f32, pan: f32, wading: bool, place: usize },
    Carried,
    Flown,
    Landed,
    Lamp,
    TakeWord,
    TakeKeepsake,
    PlateDown,
    PlateUp,
    DoorOpens,
    DoorShuts,
    ItsDoor,
    /// The ground becomes this.
    Ground(Matter),
    /// Tiles burn, melt, or hiss out.
    Burns,
    Melts,
    Drowns,
    Noticed,
    Hunts,
    Lost,
    Grabbed,
    BreathHeld,
    BreathOut,
    Gasp,
    Caught,
    Met(usize),
    // The end.
    Crash,
    Crew,
    Post,
    TramBell,
    TramDoors,
    // Under.
    /// The timer's light, on or off.
    Switch(bool),
    /// Somebody, or their coat, going down.
    Falls,
    /// A cord: 0 picked up, 1 plugged in, 2 let go, 3 cut.
    Plug(u8),
    /// It isn't engaged any more.
    DialTone,
    /// A sheet torn across.
    Tears,
    /// A note of the tune, by one of them or both.
    Sung { midi: u8, frames: u16, both: bool },
}

/// How things are, this frame.
#[derive(Clone, Copy, Debug, Default)]
pub struct SoundScene {
    pub at: Where,
    /// 0 to 1, and whether it is being held.
    pub breath: f32,
    pub holding: bool,
    /// 0 safe, 1 it has you.
    pub danger: f32,
    /// A hand on the door: 0, up to 1 at the height of it.
    pub panic: f32,
    /// How many notes of the chord there are, 0-6: E G A D C, and a low C.
    pub chord: usize,
    /// How loud the chord is wanted: 1 when a page is being read over, and in
    /// a rewritten dream, how near where you need to go is.
    pub radio: f32,
    pub radio_pan: f32,
    /// How near the thing in the dream is, 0-1.
    pub it_near: f32,
    /// How far you can see, 0-1.
    pub sight: f32,
    /// Somebody is talking, or a page is open: keep down.
    pub hushed: bool,
    /// Walking up to the evening at the end, 0-1.
    pub evening: f32,
    /// Bit n: dream n is finished. (Whose name the radio has got to.)
    pub done: u8,
    /// What the page's two blanks are made of now; how near the nearest tile
    /// of each is, 0-1; and which side, -1 to 1.
    pub made: [Option<Matter>; 2],
    pub made_near: [f32; 2],
    pub made_pan: [f32; 2],
    /// It is hunting now.
    pub hunted: bool,
    /// THE CURVE: paragraph 96 is on the page, and nothing is to be heard.
    pub silence: bool,
    /// THE CURVE: how many paragraphs have been told, and whether Ellis is
    /// sitting with Ida.
    pub told: usize,
    pub staying: bool,
    /// Holding your breath by the radio: 0, up to 1 when it comes clear.
    pub tuned: f32,
    /// The street's tram: how near, 0-1, and which side.
    pub tram: Option<(f32, f32)>,
}

/// What plays.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Src {
    Sine,
    Thump,
    Triangle,
    Square,
    Saw,
    /// Noise at this many steps a second, which is how bright it is.
    Noise(f32),
    /// One of `samples`. Those with a pitch take the note's; the rest are
    /// played as fast as they were made, times this.
    Tuned(usize),
    Tape(usize, f32),
}
use Src::*;

/// What an LFO does to a channel: pitch (in octaves, and coming in late),
/// level, and cutoff (octaves); and another, as fast as sound, that rings it
/// like bad metal (how fast, how much).
#[derive(Clone, Copy, PartialEq)]
struct Sway {
    lfo: (i32, f32),
    pitch: f32,
    level: f32,
    cutoff: f32,
    ring: (f32, f32),
}
const STILL: Sway = Sway { lfo: (snd::SINE, 1.0), pitch: 0.0, level: 0.0, cutoff: 0.0, ring: (100.0, 0.0) };

/// A sound that starts, and ends.
#[derive(Clone, Copy)]
struct Hit {
    src: Src,
    hz: f32,
    /// Where the pitch goes, if it isn't 0, by the end.
    to: f32,
    /// How long it is held; then it lets go.
    secs: f32,
    env: (f32, f32, f32, f32),
    filter: (i32, f32, f32),
    vol: f32,
    /// To the echo.
    send: f32,
    /// Overload, and crush.
    dirt: (f32, f32),
    sway: Sway,
    /// Where on the tape it starts.
    from: usize,
    /// It can only be cut off by something of this rank or above.
    rank: u8,
}

const HIT: Hit = Hit {
    src: Triangle,
    hz: 440.0,
    to: 0.0,
    secs: 0.03,
    env: (0.004, 0.08, 0.0, 0.05),
    filter: (snd::LOWPASS, 3000.0, 0.1),
    vol: 0.2,
    send: 0.1,
    dirt: (0.0, 0.0),
    sway: STILL,
    from: 0,
    rank: 1,
};

/// A puff of noise around a pitch: most of what hands and feet do.
const fn puff(cut: f32, secs: f32, vol: f32) -> Hit {
    Hit { src: Noise(24_000.0), secs, env: (0.004, secs, 0.0, 0.03), filter: (snd::BANDPASS, cut, 0.15), vol, ..HIT }
}
/// A sine with a little of the next three over it. The bottom of a thud is
/// under what a laptop can play, and those aren't.
const THUMP: [i8; 32] = [0, 54, 97, 121, 127, 119, 104, 91, 82, 78, 76, 71, 62, 49, 34, 17, 0, -17, -34, -49, -62, -71, -76, -78, -82, -91, -104, -119, -127, -121, -97, -54];

/// Something with weight, landing.
const fn thud(hz: f32, vol: f32) -> Hit {
    Hit { src: Thump, hz, to: hz * 0.6, secs: 0.09, env: (0.006, 0.13, 0.0, 0.06), filter: (snd::LOWPASS, 900.0, 0.0), vol, ..HIT }
}
/// A piano key, let go at once.
const fn key(hz: f32, vol: f32) -> Hit {
    Hit { src: Tuned(PIANO), hz, secs: 1.2, env: (0.001, 1.8, 0.0, 0.5), filter: (snd::LOWPASS, 2600.0, 0.0), vol, send: 0.4, rank: 2, ..HIT }
}

/// What plays, its filter, how the filter wanders (how often, how many
/// octaves), and its share of the echo.
fn sounds(l: Loop) -> (Src, (i32, f32, f32), (f32, f32), f32) {
    const AIR: Src = Noise(20_000.0);
    match l {
        Loop::Nothing => (AIR, (snd::LOWPASS, 20.0, 0.0), (0.0, 0.0), 0.0),
        Loop::Rain => (Tape(RAIN, 1.0), (snd::LOWPASS, 3200.0, 0.0), (0.10, 0.25), 0.12),
        Loop::Room => (Tape(ROOM, 1.0), (snd::LOWPASS, 1500.0, 0.0), (0.05, 0.1), 0.0),
        Loop::Day => (AIR, (snd::LOWPASS, 420.0, 0.1), (0.13, 0.5), 0.0),
        Loop::June => (AIR, (snd::BANDPASS, 1500.0, 0.0), (0.11, 0.6), 0.0),
        Loop::Stairs => (Tape(ROOM, 1.0), (snd::LOWPASS, 700.0, 0.2), (0.07, 0.4), 0.5),
        Loop::Plot => (AIR, (snd::BANDPASS, 480.0, 0.25), (0.12, 0.8), 0.15),
        Loop::Wires => (AIR, (snd::BANDPASS, 820.0, 0.62), (0.17, 0.9), 0.3),
        Loop::Stacks => (Tape(ROOM, 1.0), (snd::LOWPASS, 2000.0, 0.0), (0.05, 0.3), 0.3),
        Loop::Pool => (Tape(WATER, 0.7), (snd::LOWPASS, 1500.0, 0.0), (0.08, 0.4), 0.7),
        Loop::Works => (AIR, (snd::LOWPASS, 260.0, 0.35), (0.09, 0.7), 0.35),
        Loop::Hill => (AIR, (snd::LOWPASS, 520.0, 0.35), (0.10, 1.0), 0.2),
        Loop::Radio => (Tape(NAMES, 1.0), (snd::BANDPASS, 1500.0, 0.2), (0.0, 0.0), 0.15),
        Loop::Tram => (Tape(TRAM, 0.8), (snd::LOWPASS, 1400.0, 0.0), (0.0, 0.0), 0.15),
        Loop::Water => (Tape(WATER, 1.0), (snd::LOWPASS, 2600.0, 0.0), (0.0, 0.0), 0.2),
        Loop::Embers => (Tape(EMBER, 1.0), (snd::BANDPASS, 1900.0, 0.0), (0.0, 0.0), 0.1),
        Loop::Wind => (AIR, (snd::BANDPASS, 1100.0, 0.45), (0.45, 0.8), 0.15),
    }
}

/// A channel with a loop on it: what is playing, how loud it is, and which
/// side it is on.
#[derive(Clone, Copy, Default)]
struct Bed {
    now: Loop,
    level: f32,
    pan: f32,
}

/// Somewhere in a list of notes.
#[derive(Clone, Copy, Default)]
struct Reader {
    at: usize,
    wait: u32,
}

impl Reader {
    /// The note to play this frame, if there is one, and whether it is the
    /// last. `slow` stretches it, and `gap` is the rest before it goes round.
    fn turn(&mut self, notes: &[Note], slow: f32, gap: u32) -> Option<(Note, bool)> {
        if self.wait > 0 {
            self.wait -= 1;
            return None;
        }
        // The list may have changed for a shorter one.
        let at = if self.at < notes.len() { self.at } else { 0 };
        let n = *notes.get(at)?;
        self.at = at + 1;
        self.wait = (n.1 as f32 * slow) as u32;
        let last = self.at == notes.len();
        if last {
            self.at = 0;
            self.wait += gap;
        }
        Some((n, last))
    }
    fn rest(&mut self, wait: u32) {
        *self = Reader { at: 0, wait };
    }
}

const TALK: usize = 0;
const HANDS: usize = 1;
const THERE: usize = 2;
const PIANO_1: usize = 3;
const NEAR: usize = 4;
const WHO: usize = 5;
const PLACE: usize = 6;
const HEART: usize = 7;

/// Feet, hands and doors are turned up by this. What there is most of, the
/// places, the talk and the piano, has its loudness in `score.rs`.
const LOUD: f32 = 1.7;
/// By now you can hear what room you are in.
const SETTLED: u32 = 90;

#[derive(Default)]
pub struct Sfx {
    t: u32,
    was: SoundScene,
    /// Frames until each channel is free, and the rank of what is on it.
    held: [(u32, u8); 8],
    /// What is about to happen: in how many frames, and where.
    soon: Vec<(u32, usize, Hit, f32)>,
    beds: [Bed; 8],
    /// The channels whose LFOs are doing something.
    swaying: [bool; 8],
    /// How shut out the world is, and what the chip has been told.
    shut: f32,
    told_shut: f32,

    piano: Reader,
    /// Whose turn it is of the piano's channels.
    hand: usize,
    /// There is a note that hasn't been heard yet.
    found: bool,
    /// The low C has been heard to arrive.
    landed: bool,
    figure: Reader,
    /// You have seen who it is, tonight.
    met: bool,
    /// Which side it was when it last took a step.
    its_side: f32,
    singing: Reader,
    verse: u32,
    /// Where the radio is in its list.
    list: u32,

    heart: u32,
    /// The second half of a beat.
    dub: bool,
    breath: u32,
    inward: bool,
    /// Woken by it: goes away by itself.
    fright: f32,
    rings: u32,
    birds: u32,
    letters: u32,
    quiet: bool,
    /// Frames since this place was come to.
    here: u32,
}

/// Numbers that needn't be the same each time.
fn some(from: u32, to: u32) -> u32 {
    from + (lumen_sdk::random() as u32) % (to - from).max(1)
}

impl Sfx {
    // ------------------------------------------------------------ the chip

    fn ready(&self, slot: usize) -> bool {
        self.t as usize > slot + 1
    }

    /// Choose what a channel plays, and its pitch. False if it isn't made yet.
    fn source(&self, ch: usize, src: Src, hz: f32, from: usize) -> bool {
        let c = ch as i32;
        if matches!(src, Tuned(s) | Tape(s, _) if !self.ready(s)) {
            return false;
        }
        match src {
            Sine => snd::wave(c, &waves::SINE),
            Thump => snd::wave(c, &THUMP),
            Triangle => snd::wave(c, &waves::TRIANGLE),
            Square => snd::wave(c, &waves::PULSE25),
            Saw => snd::wave(c, &waves::SAW),
            Noise(_) => {
                snd::noise(c, false);
                true
            }
            Tuned(s) => {
                let flags = if s == VOICE { snd::SMOOTH | snd::LOOP } else { snd::SMOOTH };
                snd::instrument(c, s as i32, RATE[s].0, RATE[s].1, flags)
            }
            Tape(s, _) => snd::pcm(c, s as i32, if s == BREATH { snd::SMOOTH } else { snd::SMOOTH | snd::LOOP }),
        };
        if let Tape(..) = src {
            snd::offset(c, from as i32);
        }
        snd::freq(
            c,
            match src {
                Noise(f) => f,
                Tape(s, speed) => RATE[s].0 * speed,
                _ => hz,
            },
        );
        true
    }

    fn sway(&mut self, ch: usize, s: Sway) {
        if s == STILL && !self.swaying[ch] {
            return;
        }
        self.swaying[ch] = s != STILL;
        let c = ch as i32;
        snd::lfo(c, 0, s.lfo.0, s.lfo.1, -1.0);
        snd::lfo(c, 1, snd::SINE, s.ring.0, -1.0);
        snd::env2(c, 0.5, 0.0, 1.0, 0.3);
        snd::patch(c, snd::LFO_A.times(snd::ENV2), snd::TO_PITCH, s.pitch);
        snd::patch(c, snd::LFO_A, snd::TO_LEVEL, s.level);
        snd::patch(c, snd::LFO_A, snd::TO_CUTOFF, s.cutoff);
        snd::patch(c, snd::LFO_B, snd::TO_RING, s.ring.1);
    }

    /// Play `h`, unless something that matters more is on the channel.
    fn hit(&mut self, ch: usize, h: Hit, pan: f32) {
        if self.quiet || (self.held[ch].0 > 0 && self.held[ch].1 > h.rank) {
            return;
        }
        let c = ch as i32;
        snd::glide(c, 0.0);
        if !self.source(ch, h.src, h.hz, h.from) {
            return;
        }
        if h.to > 0.0 {
            snd::slide(c, h.hz, h.to, h.secs);
        }
        self.sway(ch, h.sway);
        snd::env(c, h.env.0, h.env.1, h.env.2, h.env.3);
        snd::filter(c, h.filter.0, h.filter.1, h.filter.2);
        snd::dirt(c, h.dirt.0, h.dirt.1);
        snd::send(c, h.send);
        snd::vol(c, h.vol * LOUD);
        snd::pan(c, pan);
        snd::on_for(c, h.secs);
        self.held[ch] = ((h.secs * 60.0) as u32 + 1, h.rank);
    }

    /// How long a bell or a knock should wait, so that it doesn't come out of
    /// nothing: until the room can be heard.
    fn settle(&self) -> u32 {
        SETTLED.saturating_sub(self.here)
    }

    /// The same, in a while.
    fn then(&mut self, frames: u32, ch: usize, h: Hit, pan: f32) {
        self.soon.push((frames, ch, h, pan));
    }

    /// Keep a loop going on a channel at about this loudness. Another loop
    /// waits for the first to die down.
    fn bed(&mut self, ch: usize, what: Loop, loud: f32, pan: f32) {
        // Six times a second is often enough to turn a knob.
        if self.t % 10 != ch as u32 {
            return;
        }
        let c = ch as i32;
        let b = self.beds[ch];
        let mut n = b;
        if what != b.now && b.level <= 0.03 {
            // A note may still be dying away on it.
            if self.held[ch].0 > 0 && self.held[ch].1 > 0 {
                return;
            }
            if b.now != Loop::Nothing {
                snd::off(c);
            }
            n = Bed { now: what, level: 0.0, pan };
            if what != Loop::Nothing {
                let (src, filter, wander, send) = sounds(what);
                snd::glide(c, 0.0);
                if !self.source(ch, src, 0.0, 0) {
                    return;
                }
                self.sway(ch, Sway { lfo: (snd::DRIFT, wander.0), cutoff: wander.1, ..STILL });
                snd::filter(c, filter.0, filter.1, filter.2);
                snd::dirt(c, 0.0, 0.0);
                snd::send(c, send);
                snd::env(c, 0.6, 0.0, 1.0, 0.4);
                snd::vol(c, 0.0);
                snd::pan(c, pan);
                snd::on(c);
            }
        } else {
            // A second to change; less, if something else is to come after.
            let (gone, by) = if what == b.now { (loud - b.level, 0.22) } else { (-b.level, 0.5) };
            n.level = b.level + if gone.abs() < 0.004 { gone } else { gone * by };
            n.pan += (pan - n.pan) * 0.4;
            if n.level != b.level {
                snd::vol(c, n.level);
            }
            if (n.pan - b.pan).abs() > 0.01 {
                snd::pan(c, n.pan);
            }
        }
        self.beds[ch] = n;
    }

    /// Whatever loop is on this channel, it is wanted for something else.
    fn take(&mut self, ch: usize) {
        if self.beds[ch].now != Loop::Nothing {
            self.beds[ch] = Bed::default();
            snd::off(ch as i32);
        }
    }

    // ---------------------------------------------------------- the cues

    pub fn play(&mut self, c: Cue) {
        match c {
            Cue::Letter(who) => self.letter(who),
            Cue::Move => self.hit(TALK, puff(1900.0, 0.018, 0.16), 0.0),
            Cue::Choose => self.hit(TALK, puff(1200.0, 0.035, 0.34), 0.0),
            // The pen stops, and is lifted.
            Cue::Refuse => {
                self.hit(TALK, Hit { rank: 2, ..puff(420.0, 0.07, 0.46) }, 0.0);
                self.then(9, TALK, puff(1500.0, 0.02, 0.12), 0.0);
            }
            Cue::PageTurn => self.page(0.26, 0.19),
            Cue::BookOpen => {
                self.hit(HANDS, Hit { rank: 2, ..puff(260.0, 0.08, 0.50) }, 0.0);
                self.page(0.20, 0.14);
            }
            Cue::BookShut => self.hit(TALK, Hit { rank: 2, ..puff(200.0, 0.10, 0.75) }, 0.0),
            Cue::Paper => self.page(0.16, 0.12),
            // Rubbed out, and then written: strokes, not all as long.
            Cue::Pencil => {
                for (at, cut, secs) in [(0, 900.0, 0.06), (7, 980.0, 0.06), (14, 900.0, 0.05)] {
                    self.then(at, TALK, Hit { src: Noise(9000.0), rank: 2, ..puff(cut, secs, 0.20) }, 0.0);
                }
                for (at, cut, secs) in [(28, 3100.0, 0.05), (34, 2700.0, 0.09), (43, 3300.0, 0.04), (49, 2900.0, 0.07)] {
                    self.then(at, TALK, Hit { src: Noise(15_000.0), rank: 2, ..puff(cut, secs, 0.17) }, 0.0);
                }
            }
            // A nib is smoother, and doesn't go back.
            Cue::Ink => {
                for (at, cut, secs) in [(0, 4200.0, 0.10), (12, 4600.0, 0.16), (27, 4000.0, 0.12)] {
                    self.then(at, TALK, Hit { env: (0.03, secs, 0.0, 0.05), rank: 2, ..puff(cut, secs, 0.15) }, 0.0);
                }
            }

            // Two gongs and a clapper, across the room.
            Cue::PhoneRings | Cue::Knock if self.soon.iter().any(|x| x.2.rank == 4) => {}
            Cue::PhoneRings => {
                // The first ring is the softest.
                let vol = [0.12, 0.17, 0.20][self.rings.min(2) as usize];
                self.rings += 1;
                let h = Hit {
                    src: Sine,
                    hz: 1180.0,
                    secs: 0.40,
                    env: (0.05, 0.0, 1.0, 0.3),
                    filter: (snd::LOWPASS, 3000.0, 0.1),
                    vol,
                    send: 0.25,
                    sway: Sway { lfo: (snd::TRIANGLE, 21.0), level: 0.45, ring: (1180.0 * 0.27, 0.45), ..STILL },
                    rank: 4,
                    ..HIT
                };
                let wait = self.settle();
                self.then(wait, THERE, h, 0.35);
                self.then(wait + 36, THERE, h, 0.35);
            }
            Cue::PhoneDown => {
                self.rings = 0;
                self.soon.retain(|s| s.1 != THERE);
                snd::off(THERE as i32);
                self.hit(HANDS, puff(700.0, 0.03, 0.44), 0.3);
                self.then(7, HANDS, puff(480.0, 0.05, 0.42), 0.3);
            }
            // Knuckles on wood. "Not the hard kind."
            Cue::Knock => {
                let wait = self.settle();
                // The first time it might have been nothing.
                let sure = [0.55, 0.8, 1.0][self.rings.min(2) as usize];
                self.rings += 1;
                for (at, vol) in [(0, 0.26), (12, 0.32), (25, 0.28)] {
                    self.then(wait + at, THERE, Hit { src: Triangle, send: 0.3, rank: 4, ..thud(190.0, vol * sure) }, -0.35);
                }
            }
            Cue::ClockTick => {
                let tock = self.t / 60 % 2 == 0;
                self.hit(THERE, Hit { rank: 0, ..puff(if tock { 2100.0 } else { 2700.0 }, 0.012, 0.085) }, 0.2);
            }
            // Springs, and a blanket.
            Cue::Sleep => {
                self.hit(HANDS, Hit { env: (0.02, 0.15, 0.0, 0.08), ..thud(95.0, 0.17) }, 0.0);
                self.then(10, HANDS, Hit { env: (0.15, 0.4, 0.0, 0.3), rank: 2, ..puff(700.0, 0.4, 0.18) }, 0.0);
            }
            Cue::Wake { caught } => {
                self.fright = if caught { 1.0 } else { 0.35 };
                (self.breath, self.inward) = (0, true);
            }
            Cue::HandOnDoor => self.hit(HANDS, puff(330.0, 0.07, 0.50), -0.2),
            Cue::DoorStep(n) => self.door_step(n),

            Cue::Step { on, hurry } => self.step(on, if hurry { 1.7 } else { 1.0 }),
            Cue::ItsStep { near, pan, wading, place } => {
                self.its_side = pan;
                self.its_step(near, pan, wading, place);
            }
            Cue::Carried => self.hit(HANDS, Hit { env: (0.12, 0.5, 0.0, 0.4), rank: 2, ..puff(700.0, 0.4, 0.26) }, 0.0),
            Cue::Flown => {
                let h = Hit { src: Noise(14_000.0), env: (0.25, 0.5, 0.2, 0.5), rank: 3, ..puff(1200.0, 0.7, 0.26) };
                self.hit(HANDS, h, 0.0);
            }
            Cue::Landed => self.hit(HANDS, Hit { rank: 3, ..thud(110.0, 0.27) }, 0.0),

            // A lamp comes on, softly, on one of the notes.
            Cue::Lamp => self.hit(HANDS, Hit { env: (0.10, 1.4, 0.0, 0.6), ..key(note(69.0), 0.26) }, 0.0),
            Cue::TakeWord => {
                self.hit(HANDS, key(note(76.0), 0.36), 0.0);
                self.then(9, HANDS, key(note(81.0), 0.34), 0.0);
            }
            // A musical box that needs winding.
            Cue::TakeKeepsake => {
                for (at, midi) in [(0, 79.05), (14, 76.05), (30, 74.0), (52, 81.0)] {
                    let h = Hit { src: Triangle, env: (0.002, 0.9, 0.0, 0.4), filter: (snd::LOWPASS, 3600.0, 0.0), ..key(note(midi), 0.13) };
                    self.then(at, HANDS, h, 0.0);
                }
            }
            Cue::PlateDown => self.hit(HANDS, Hit { send: 0.5, rank: 2, ..thud(82.0, 0.32) }, 0.0),
            Cue::PlateUp => self.hit(HANDS, Hit { send: 0.4, to: 120.0, rank: 2, ..thud(74.0, 0.24) }, 0.0),
            Cue::DoorOpens => self.door(110.0, 175.0, 1.0),
            Cue::DoorShuts => {
                self.door(170.0, 110.0, 1.0);
                self.then(18, THERE, Hit { send: 0.4, rank: 3, ..thud(90.0, 0.34) }, 0.0);
            }
            Cue::ItsDoor => {
                let near = 0.25 + 0.75 * self.was.it_near;
                self.door(75.0, 110.0, near);
                self.then(18, THERE, Hit { send: 0.4, rank: 3, ..thud(74.0, 0.34 * near) }, self.its_side);
            }
            Cue::Ground(m) => self.ground(m),
            Cue::Burns => {
                let h = Hit { src: Tape(EMBER, 1.3), env: (0.15, 0.9, 0.0, 0.5), filter: (snd::BANDPASS, 1700.0, 0.0), secs: 1.0, vol: 1.0, rank: 3, ..HIT };
                self.hit(HANDS, h, 0.0);
            }
            Cue::Melts => self.hit(HANDS, Hit { src: Tape(WATER, 1.5), env: (0.2, 0.8, 0.0, 0.4), secs: 0.9, vol: 0.40, rank: 3, ..HIT }, 0.0),
            Cue::Drowns => {
                let h = Hit { env: (0.05, 0.9, 0.0, 0.5), filter: (snd::HIGHPASS, 2600.0, 0.0), rank: 3, ..puff(2600.0, 0.9, 0.07) };
                self.hit(HANDS, h, 0.0);
            }

            // Its attention is a string drawn tight: no louder, only thinner.
            Cue::Noticed => {
                let h = Hit { src: Saw, hz: note(62.0), to: note(63.0), secs: 0.5, env: (0.18, 0.5, 0.3, 0.5), filter: (snd::BANDPASS, 1500.0, 0.5), vol: 0.15, send: 0.4, rank: 3, ..HIT };
                self.hit(THERE, h, self.its_side);
                self.figure.rest(100);
            }
            Cue::Hunts => {
                let h = Hit { src: Saw, hz: note(38.0), to: note(39.0), secs: 0.9, env: (0.30, 0.8, 0.2, 0.8), filter: (snd::LOWPASS, 520.0, 0.5), vol: 0.20, send: 0.4, dirt: (0.35, 0.15), rank: 3, ..HIT };
                self.hit(THERE, h, self.its_side);
                self.figure.rest(40);
            }
            // And let go: the note goes back where it came from.
            Cue::Lost => {
                let h = Hit { src: Triangle, hz: note(51.0), to: note(50.0), secs: 0.7, env: (0.15, 0.7, 0.2, 0.9), filter: (snd::LOWPASS, 900.0, 0.1), vol: 0.20, send: 0.5, rank: 3, ..HIT };
                self.hit(THERE, h, self.its_side);
                self.figure.rest(150);
            }
            Cue::Grabbed => {
                self.hit(HANDS, Hit { env: (0.018, 0.25, 0.0, 0.2), secs: 0.2, rank: 5, ..thud(120.0, 0.28) }, self.its_side * 0.5);
                self.breathe(true, 0.8, 1.5);
            }
            Cue::BreathHeld => self.breathe(true, 0.5, 1.7),
            Cue::BreathOut => self.breathe(false, 0.6, 1.0),
            Cue::Gasp => {
                self.breathe(true, 0.95, 1.8);
                self.breath = 34;
            }
            // Down a drain, not far away.
            Cue::Caught => {
                let h = Hit { src: Thump, hz: 110.0, to: 41.0, secs: 1.1, env: (0.12, 1.0, 0.3, 0.6), filter: (snd::LOWPASS, 500.0, 0.2), vol: 0.19, send: 0.5, rank: 5, ..HIT };
                self.hit(THERE, h, 0.0);
                self.figure.rest(u32::MAX);
            }
            Cue::Met(_) => {
                self.met = true;
                self.figure.rest(30);
            }

            // There is no sound for it.
            Cue::Crash => self.stop(),
            // Up at the road: an engine left running.
            Cue::Crew => {
                let h = Hit { src: Tape(TRAM, 1.6), secs: 3.0, env: (1.8, 0.0, 1.0, 2.0), filter: (snd::LOWPASS, 600.0, 0.1), vol: 0.55, send: 0.3, rank: 3, ..HIT };
                self.hit(THERE, h, 0.5);
            }
            Cue::Post => {
                self.hit(HANDS, puff(1400.0, 0.05, 0.24), 0.1);
                self.then(8, HANDS, Hit { rank: 2, ..puff(330.0, 0.08, 0.34) }, 0.1);
            }
            // Two, on a gong that has been hit for forty years.
            Cue::TramBell => {
                for (at, vol) in [(0, 0.10), (26, 0.14)] {
                    let h = Hit { src: Sine, hz: 1046.5, secs: 0.8, env: (0.012, 1.4, 0.0, 0.8), filter: (snd::LOWPASS, 5000.0, 0.0), vol, send: 0.3, rank: 3, ..HIT };
                    self.then(at, THERE, h, 0.3);
                }
            }
            Cue::TramDoors => {
                self.hit(THERE, Hit { env: (0.05, 0.4, 0.0, 0.2), rank: 3, ..puff(2100.0, 0.4, 0.17) }, 0.0);
                self.then(26, THERE, Hit { rank: 3, ..thud(130.0, 0.26) }, 0.0);
            }

            // A relay, and the tube after it.
            Cue::Switch(on) => {
                self.hit(HANDS, Hit { rank: 3, send: 0.5, ..thud(if on { 150.0 } else { 96.0 }, 0.30) }, 0.0);
                if on {
                    for at in [6, 11] {
                        self.then(at, HANDS, Hit { rank: 3, send: 0.4, ..puff(3000.0, 0.02, 0.13) }, 0.0);
                    }
                }
            }
            Cue::Falls => {
                self.hit(THERE, Hit { env: (0.05, 0.9, 0.0, 0.3), rank: 4, send: 0.6, src: Triangle, hz: note(57.0), to: note(36.0), secs: 0.8, vol: 0.2, ..HIT }, 0.0);
                for (at, vol) in [(46, 0.34), (58, 0.2), (66, 0.12)] {
                    self.then(at, THERE, Hit { rank: 4, send: 0.7, ..thud(70.0, vol) }, 0.0);
                }
            }
            Cue::Plug(0) => self.hit(HANDS, Hit { rank: 2, ..puff(2400.0, 0.03, 0.24) }, 0.0),
            Cue::Plug(1) => {
                self.hit(HANDS, Hit { rank: 3, ..thud(210.0, 0.30) }, 0.0);
                self.then(5, HANDS, key(note(69.0), 0.24), 0.0);
                self.then(13, HANDS, key(note(74.0), 0.22), 0.0);
            }
            Cue::Plug(2) => self.hit(HANDS, Hit { rank: 2, env: (0.004, 0.2, 0.0, 0.05), ..puff(900.0, 0.18, 0.20) }, 0.0),
            Cue::Plug(_) => self.hit(HANDS, Hit { rank: 4, src: Saw, hz: 700.0, to: 90.0, secs: 0.22, vol: 0.12, dirt: (0.5, 0.3), ..HIT }, 0.0),
            Cue::DialTone => {
                let h = Hit { src: Sine, hz: note(67.0), secs: 1.6, env: (0.3, 0.0, 1.0, 1.0), filter: (snd::LOWPASS, 1800.0, 0.0), vol: 0.10, send: 0.3, rank: 4, ..HIT };
                self.hit(WHO, h, 0.0);
                self.hit(NEAR, Hit { hz: note(72.0), ..h }, 0.0);
            }
            Cue::Tears => {
                self.hit(HANDS, Hit { rank: 3, env: (0.02, 0.22, 0.0, 0.05), ..puff(2600.0, 0.2, 0.30) }, 0.0);
                self.then(10, HANDS, Hit { rank: 3, ..puff(1700.0, 0.12, 0.24) }, 0.0);
            }
            Cue::Sung { midi, frames, both } => {
                // She is small, and near the radio, and there is a lot of hiss.
                let h = Hit {
                    src: Tuned(VOICE),
                    hz: note(midi as f32 + 12.0),
                    secs: frames as f32 / 60.0 * 0.93,
                    env: (0.10, 0.0, 1.0, 0.25),
                    filter: (snd::BANDPASS, 1300.0, 0.1),
                    vol: 0.34,
                    send: 0.15,
                    sway: Sway { lfo: (snd::SINE, 5.0), pitch: 0.03, ..STILL },
                    rank: 2,
                    ..HIT
                };
                self.hit(PIANO_1, h, -0.1);
                if both {
                    // And a bit behind, and not quite there.
                    self.then(5, WHO, Hit { hz: note(midi as f32 - 0.12), vol: 0.30, filter: (snd::BANDPASS, 800.0, 0.1), ..h }, 0.15);
                }
            }
        }
    }

    /// Everybody talks in their own place, with their own mouth. Paper has
    /// neither: it is somebody's pen, dry.
    fn letter(&mut self, who: Who) {
        self.letters = self.letters.wrapping_add(1);
        let Some(v) = score::voice(who) else {
            let h = if who == Who::Paper { Hit { env: (0.002, 0.02, 0.0, 0.01), ..puff(4300.0, 0.015, 0.10) } } else { puff(1000.0, 0.012, 0.13) };
            return self.hit(TALK, Hit { rank: 0, ..h }, 0.0);
        };
        // Up and down as talk goes, without going anywhere.
        let step = [0.0, 2.0, -1.0, 1.0, -2.0, 0.0, 3.0, -1.0, -3.0][self.letters as usize % 9];
        let h = Hit {
            src: Tuned(VOICE),
            hz: v.hz * semitones(step),
            secs: 0.045,
            env: (0.008, 0.0, 1.0, 0.035),
            filter: (if v.phone { snd::BANDPASS } else { snd::LOWPASS }, v.cut, 0.15),
            vol: amp(score::SPEECH - v.full) / LOUD,
            send: 0.06,
            dirt: (0.0, if v.phone { 0.3 } else { 0.0 }),
            ..HIT
        };
        self.hit(TALK, h, if v.phone { 0.12 } else { 0.0 });
    }

    /// A sheet lifted, and let fall.
    fn page(&mut self, secs: f32, vol: f32) {
        self.then(2, TALK, Hit { env: (secs * 0.45, secs * 0.6, 0.0, 0.06), ..puff(2300.0, secs, vol) }, 0.0);
        self.then(4 + (secs * 60.0) as u32, TALK, puff(1300.0, 0.05, vol * 0.7), 0.0);
    }

    fn door_step(&mut self, n: usize) {
        let list: &[(u32, Hit)] = match n {
            0 => &[(0, puff(500.0, 0.16, 0.24)), (16, thud(120.0, 0.25))],
            // A chain, swinging a bit.
            1 => &[(0, puff(3600.0, 0.03, 0.17)), (7, puff(4100.0, 0.03, 0.14)), (19, puff(3700.0, 0.02, 0.10)), (34, puff(3900.0, 0.02, 0.07))],
            2 => &[(0, puff(1500.0, 0.03, 0.30))],
            3 => &[(0, puff(1700.0, 0.02, 0.24)), (6, thud(150.0, 0.28))],
            4 => &[(0, puff(600.0, 0.05, 0.42)), (22, puff(600.0, 0.05, 0.36))],
            5 => &[(0, puff(420.0, 0.06, 0.48)), (20, puff(420.0, 0.06, 0.42)), (40, puff(420.0, 0.06, 0.36))],
            // Outside.
            _ => &[(0, puff(900.0, 0.05, 0.34))],
        };
        for &(at, h) in list {
            self.then(at, HANDS, Hit { rank: 2, send: 0.3, ..h }, -0.2);
        }
    }

    /// Wood or iron, leaning on a hinge.
    fn door(&mut self, from: f32, to: f32, near: f32) {
        let h = Hit { src: Saw, hz: from, to, secs: 0.30, env: (0.08, 0.3, 0.0, 0.15), filter: (snd::BANDPASS, 640.0, 0.4), vol: 0.22 * near, send: 0.4, rank: 2, ..HIT };
        self.hit(THERE, h, 0.0);
    }

    /// Ground has just turned into this.
    fn ground(&mut self, m: Matter) {
        let h = match m {
            Matter::Bramble => puff(700.0, 0.0, 0.26),
            Matter::Water => Hit { src: Tape(WATER, 1.2), vol: 0.42, ..HIT },
            Matter::Snow => Hit { src: Noise(10_000.0), ..puff(500.0, 0.0, 0.24) },
            Matter::Paper => puff(2600.0, 0.0, 0.17),
            // A wet finger on the rim, on one of the notes.
            Matter::Glass => Hit { src: Sine, hz: note(86.0), vol: 0.10, ..HIT },
            Matter::Ember => Hit { src: Tape(EMBER, 0.9), filter: (snd::BANDPASS, 1400.0, 0.0), vol: 1.0, ..HIT },
            Matter::Smoke => puff(330.0, 0.0, 0.26),
            Matter::Wind => Hit { filter: (snd::BANDPASS, 1000.0, 0.5), ..puff(1000.0, 0.0, 0.24) },
        };
        self.then(20, HANDS, Hit { env: (0.25, 0.8, 0.0, 0.5), secs: 0.9, send: 0.4, rank: 3, ..h }, 0.0);
        // Twigs, after the rest of it.
        if m == Matter::Bramble {
            for (at, cut) in [(30, 1900.0), (41, 1500.0), (57, 2300.0)] {
                self.then(at, THERE, puff(cut, 0.02, 0.16), 0.0);
            }
        }
    }

    /// A foot. Paper is the loudest, and hurrying louder than not, because
    /// that is how far they carry to something that listens.
    fn step(&mut self, on: Option<Matter>, hard: f32) {
        let floor = match self.was.at {
            Where::Dream(1) => puff(420.0, 0.04, 0.17),
            Where::Dream(2) | Where::Street => puff(760.0, 0.035, 0.24),
            Where::Dream(3) | Where::Flat(_) => puff(330.0, 0.035, 0.17),
            // Tiles, wet.
            Where::Dream(4) => Hit { send: 0.55, ..puff(1300.0, 0.03, 0.13) },
            // Iron plates.
            Where::Dream(5) => Hit { filter: (snd::BANDPASS, 560.0, 0.6), send: 0.35, ..puff(560.0, 0.05, 0.17) },
            Where::Dream(0) => Hit { send: 0.6, ..puff(640.0, 0.03, 0.14) },
            _ => puff(480.0, 0.035, 0.15),
        };
        let mut h = match on {
            None => floor,
            Some(Matter::Snow) => Hit { src: Noise(7000.0), ..puff(800.0, 0.05, 0.12) },
            Some(Matter::Paper) => puff(3000.0, 0.07, 0.25),
            Some(Matter::Smoke) => Hit { env: (0.02, 0.06, 0.0, 0.05), ..puff(260.0, 0.05, 0.30) },
            Some(Matter::Wind) => Hit { env: (0.03, 0.08, 0.0, 0.08), ..puff(1100.0, 0.07, 0.17) },
            Some(Matter::Water) => Hit { src: Tape(WATER, 2.2), filter: (snd::LOWPASS, 2200.0, 0.0), env: (0.02, 0.16, 0.0, 0.1), secs: 0.12, vol: 0.34, ..HIT },
            Some(Matter::Glass) => Hit { src: Sine, hz: 2300.0, vol: 0.08, ..HIT },
            Some(Matter::Bramble) => puff(1700.0, 0.05, 0.18),
            Some(Matter::Ember) => Hit { src: Noise(6000.0), ..puff(1500.0, 0.05, 0.17) },
        };
        // No two are the same.
        h.vol *= hard * (0.85 + some(0, 30) as f32 * 0.01);
        h.filter.1 *= 0.92 + some(0, 16) as f32 * 0.01;
        h.rank = 0;
        self.hit(HANDS, h, 0.0);
        // Snow packs: a short creak, and a softer one.
        if on == Some(Matter::Snow) {
            self.then(5, HANDS, Hit { vol: h.vol * 0.6, filter: (snd::BANDPASS, 1150.0, 0.2), ..h }, 0.0);
        }
    }

    /// Theirs. You can tell who by the shoes.
    fn its_step(&mut self, near: f32, pan: f32, wading: bool, place: usize) {
        let h = match place {
            _ if wading => Hit { src: Tape(WATER, 1.8), env: (0.03, 0.25, 0.0, 0.15), secs: 0.2, vol: 0.55, ..HIT },
            // Boots; work shoes; soft soles on lino; bare feet, wet; your own.
            1 => thud(92.0, 0.42),
            2 => puff(950.0, 0.03, 0.34),
            3 => puff(300.0, 0.06, 0.34),
            4 => Hit { send: 0.5, ..puff(1500.0, 0.035, 0.32) },
            5 => Hit { filter: (snd::BANDPASS, 520.0, 0.62), send: 0.4, ..puff(520.0, 0.06, 0.42) },
            // Snow doesn't walk. It settles.
            _ => Hit { env: (0.10, 0.2, 0.0, 0.2), ..puff(420.0, 0.2, 0.30) },
        };
        // Farther is duller as well as fainter.
        let vol = h.vol * (0.08 + 0.92 * near * near);
        self.hit(THERE, Hit { vol, filter: (h.filter.0, h.filter.1 * (0.45 + 0.55 * near), h.filter.2), ..h }, pan);
    }

    /// In or out, how loud (0-1), and how fast. The two are end to end on one
    /// tape.
    fn breathe(&mut self, inward: bool, loud: f32, fast: f32) {
        let (from, len) = if inward { (0, BREATH_OUT) } else { (BREATH_OUT, 12_500) };
        let speed = fast.powf(0.35);
        let whole = len as f32 / RATE[BREATH].0 / speed;
        let secs = (whole / fast.max(1.0)).min(whole - 0.12);
        let h = Hit {
            src: Tape(BREATH, speed),
            from,
            secs,
            env: (0.03, 0.0, 1.0, 0.1),
            filter: (snd::LOWPASS, 1400.0 + 2600.0 * loud, 0.0),
            vol: 0.10 + 0.34 * loud,
            send: 0.12,
            ..HIT
        };
        self.hit(TALK, h, 0.0);
    }

    /// Everything, now, and nothing after it.
    fn stop(&mut self) {
        for ch in 0..8 {
            snd::env(ch, 0.005, 0.0, 1.0, 0.12);
            snd::off(ch);
            snd::send(ch, 0.0);
        }
        snd::echo(0.05, 0.0, 1200.0, 0.0, 0.0);
        self.soon.clear();
        self.beds = Default::default();
        self.held = Default::default();
    }

    // ------------------------------------------------------- once a frame

    /// Once a frame, whatever is going on.
    pub fn scene(&mut self, s: &SoundScene) {
        self.t += 1;
        self.here = self.here.saturating_add(1);
        // The recordings, one a frame.
        let slot = self.t as usize - 1;
        if slot < samples::COUNT {
            if slot == 0 {
                snd::reset(-1);
                snd::master(1.0);
                for ch in HANDS..HEART {
                    snd::patch(ch as i32, snd::KNOB, snd::TO_CUTOFF, -2.6);
                }
            }
            snd::sample(slot as i32, &samples::make(slot));
            return;
        }
        if s.silence != self.quiet {
            if s.silence {
                self.stop();
            } else {
                echo(s.at);
            }
            self.quiet = s.silence;
        }
        if s.at != self.was.at || self.t as usize == samples::COUNT + 1 {
            self.arrive(s);
        }
        for h in &mut self.held {
            h.0 = h.0.saturating_sub(1);
        }
        let mut i = 0;
        while i < self.soon.len() {
            if self.soon[i].0 == 0 {
                let (_, ch, h, pan) = self.soon.remove(i);
                self.hit(ch, h, pan);
            } else {
                self.soon[i].0 -= 1;
                i += 1;
            }
        }
        if !s.silence {
            self.shut_out(s);
            self.places(s);
            self.radio(s);
            self.chord(s);
            self.whoever(s);
            self.body(s);
            self.sing(s);
            self.under(s);
            self.june(s);
        }
        self.was = *s;
    }

    fn arrive(&mut self, s: &SoundScene) {
        // In the silence there isn't even an echo of what was before it.
        if !s.silence {
            echo(s.at);
        }
        // A night's facts, and the note that came with them.
        self.found |= s.chord > self.was.chord && matches!(self.was.at, Where::Dream(_));
        self.piano.rest(match s.at {
            Where::Credits => 190,
            _ if self.found => 70,
            _ => 140,
        });
        // Rung or knocked on the way in.
        for x in self.soon.iter_mut().filter(|x| x.2.rank == 4) {
            x.0 += SETTLED;
        }
        self.here = 0;
        self.figure.rest(120);
        self.singing.rest(100);
        (self.verse, self.met, self.rings, self.its_side) = (0, false, 0, 0.0);
        self.take(NEAR);
        for ch in [PIANO_1, NEAR, WHO] {
            snd::off(ch as i32);
        }
    }

    /// Holding your breath, or not being able to see, shuts the world out.
    fn shut_out(&mut self, s: &SoundScene) {
        let dream = matches!(s.at, Where::Dream(_));
        let want = if s.holding && dream { 1.0 } else { (1.0 - s.sight).clamp(0.0, 1.0) * 0.5 };
        self.shut += (want - self.shut) * 0.12;
        if (self.shut - self.told_shut).abs() > 0.02 {
            self.told_shut = self.shut;
            for ch in HANDS..HEART {
                snd::knob(ch as i32, self.shut);
            }
        }
    }

    fn places(&mut self, s: &SoundScene) {
        // Down for talk, and for whoever it turns out to be.
        let hush = match s.at {
            Where::Dream(_) if s.hushed || self.met => 0.55,
            _ if s.hushed => 0.85,
            _ => 1.0,
        };
        let (what, lufs) = score::place(s.at, s.told, s.staying, s.evening);
        self.bed(PLACE, what, amp(lufs - what.full()) * hush, 0.0);

        // What the page has put here, if it is a thing that makes a sound.
        if !matches!(s.at, Where::Dream(_)) {
            return;
        }
        let mut best = (self.beds[NEAR].now, 0.0, self.beds[NEAR].pan);
        for i in 0..2 {
            let (what, loud) = match s.made[i] {
                Some(Matter::Water) => (Loop::Water, 0.46),
                Some(Matter::Ember) => (Loop::Embers, 1.0),
                Some(Matter::Wind) => (Loop::Wind, 0.20),
                _ => continue,
            };
            let loud = loud * s.made_near[i] * s.made_near[i];
            // Stay with the one there is, unless the other is a good deal nearer.
            let ours = if what == self.beds[NEAR].now { 1.4 } else { 1.0 };
            if loud * ours > best.1 {
                best = (what, loud, s.made_pan[i] * 0.7);
            }
        }
        self.bed(NEAR, best.0, best.1 * hush, best.2);
    }

    /// Between stations, somebody is reading a list.
    fn radio(&mut self, s: &SoundScene) {
        let loud = match s.at {
            Where::Title => 0.26,
            // It has found the station.
            _ if s.radio >= 1.0 => 0.0,
            Where::Flat(0) => 0.40,
            Where::Flat(1) => 0.28,
            Where::Flat(2) => 0.20,
            _ => 0.0,
        };
        if loud == 0.0 || self.found || s.panic > 0.05 || self.fright > 0.1 {
            // It is your heart that has the channel then.
            if self.beds[HEART].now == Loop::Radio {
                self.take(HEART);
                self.heart = 25;
            }
            return;
        }
        let was = self.beds[HEART].now;
        // Listened to, it leans in.
        self.bed(HEART, Loop::Radio, loud * (1.0 + 1.2 * s.tuned) * if s.hushed { 0.5 } else { 1.0 }, 0.45 * (1.0 - s.tuned));
        if self.beds[HEART].now != Loop::Radio {
            return;
        }
        if was != Loop::Radio {
            self.list = 0;
        }
        // The names you have dreamt come clear, each for as long as it takes.
        const NAME: u32 = (NAME_LEN as f32 / RATE[NAMES].0 * 60.0) as u32;
        if self.list % NAME == 0 {
            let clear = score::clear(s.done, (self.list / NAME) as usize % 6);
            let (cut, res) = if clear { (900.0, 0.05) } else { (2300.0, 0.35) };
            snd::filter(HEART as i32, snd::BANDPASS, cut, res);
        }
        self.list += 1;
    }

    /// The chord, as far as it goes.
    fn chord(&mut self, s: &SoundScene) {
        let n = if s.at == Where::Title { s.chord.max(1) } else { s.chord };
        let reading = s.radio >= 1.0;
        let dream = matches!(s.at, Where::Dream(_));
        // Which channels it has (the last is the low one's), how loud, how
        // slow, and how long it rests.
        const ALL: [usize; 6] = [PIANO_1, NEAR, THERE, HANDS, HEART, WHO];
        const SOME: [usize; 3] = [PIANO_1, NEAR, WHO];
        let (chs, loud, slow, gap): (&[usize], f32, f32, u32) = match s.at {
            // Reading takes under four seconds, and the last note comes as it
            // finishes.
            _ if reading => (&ALL, score::READING, if n == 6 { 0.9 } else { 1.0 }, 110),
            // There is one more than there was.
            Where::Flat(_) if self.found => (&ALL, score::FOUND, 1.0, 420),
            Where::Title => (&SOME, score::IDLE, 1.6, 300),
            Where::Flat(0..=2) if s.panic < 0.05 => (&SOME, score::IDLE, 1.5, 800 - 60 * n as u32),
            Where::Dream(1..=6) if s.radio > 0.02 => (&[PIANO_1], score::READING * s.radio, 1.9, 200),
            Where::Street if s.evening > 0.25 => (&[PIANO_1, NEAR, THERE, WHO], score::IDLE + (score::READING - score::IDLE) * s.evening * 0.45, 1.7, 260),
            Where::Credits => (&ALL, score::ENDING, 1.6, 420),
            _ => return,
        };
        if n == 0 {
            return;
        }
        if reading && self.was.radio < 1.0 {
            self.piano.rest(12);
        } else if !reading && self.was.radio >= 1.0 {
            // Let it ring.
            self.piano.rest(420);
        }
        let pan = if dream { s.radio_pan } else if reading { 0.18 } else { 0.45 };
        // At the very end, the tune first.
        let tune = s.at == Where::Credits && self.verse == 0;
        let notes = if tune { &TUNE[..] } else { score::roll(n, !self.landed) };
        let Some(((midi, _, hard), last)) = self.piano.turn(notes, if tune { 1.0 } else { slow }, gap) else { return };
        if tune && last {
            self.verse = 1;
        }
        // The low one has a channel of its own, to ring on under the rest.
        let low = midi <= 48;
        let ch = if low {
            chs[chs.len() - 1]
        } else {
            self.hand += 1;
            chs[self.hand % (chs.len() - 1).max(1)]
        };
        let vol = loud * hard as f32 / 100.0;
        let h = Hit {
            src: Tuned(if midi < 56 { PIANO_LOW } else { PIANO }),
            hz: note(midi as f32),
            secs: 3.6,
            env: (0.001, 0.0, 1.0, 0.7),
            // Softly is also darkly.
            filter: (snd::LOWPASS, 900.0 + 3000.0 * vol.min(0.85), 0.0),
            vol: vol / LOUD,
            send: if dream { 0.7 } else { 0.35 },
            ..HIT
        };
        self.hit(ch, h, pan);
        if last && !tune {
            self.found = false;
            self.landed |= low;
        }
    }

    /// Whoever else is in the dream, by the figure they have. While they hunt
    /// it is played on bad metal; once you have seen them, it is just theirs.
    fn whoever(&mut self, s: &SoundScene) {
        let Where::Dream(n) = s.at else { return };
        if n == 0 || (s.it_near <= 0.0 && s.danger <= 0.0 && !self.met) {
            return;
        }
        let seen = self.met || s.done & 1 << n != 0;
        let d = if seen { 0.0 } else { s.danger };
        // She stops singing, to listen.
        if n == 3 && s.hunted {
            self.figure.rest(150);
        }
        let slow = if self.met { 1.0 } else { 1.45 - 0.55 * d };
        let gap = (230.0 - 170.0 * d) as u32 + some(0, 60);
        let Some(((midi, frames, hard), _)) = self.figure.turn(score::figure(n, seen), slow, gap) else { return };
        let near = if self.met { 1.0 } else { s.it_near.max(s.danger * 0.6) };
        let secs = frames as f32 / 60.0 * slow;
        // The nearer it is to having you, the worse the metal.
        let bad = if seen { 0.0 } else { 0.12 + 0.6 * d };
        let hz = note(midi as f32 - 0.35 * bad);
        let mut h = Hit {
            hz,
            secs: secs * 0.95,
            env: (0.05, 0.2, 0.7, 0.3),
            filter: (snd::LOWPASS, 1500.0 * (1.0 - 0.45 * bad), 0.1),
            vol: hard as f32 / 100.0 * (0.09 + if self.met { 0.33 } else { 0.27 } * near),
            send: 0.45,
            dirt: (0.3 * bad, 0.25 * bad),
            sway: Sway { lfo: (snd::SINE, 4.8), ring: (hz * 1.414, bad * if n == 6 { 0.2 } else { 0.8 }), ..STILL },
            ..HIT
        };
        match n {
            // Ida, Ellis and sleep all have the tune, and sing it.
            3 | 5 => (h.src, h.env, h.sway.pitch) = (Tuned(VOICE), (0.14, 0.0, 1.0, 0.22), 0.02),
            6 if !seen => (h.src, h.env, h.sway.pitch) = (Tuned(VOICE), (0.20, 0.0, 1.0, 0.30), 0.02),
            // A whistle, with a pea in it.
            4 => (h.src, h.sway.lfo.1, h.sway.level, h.vol) = (Sine, 13.0, if seen { 0.3 } else { 0.0 }, h.vol * 0.65),
            // Kofi is at the bottom of the piano, and Callum at the top.
            1 if seen => (h.src, h.env, h.secs) = (Tuned(PIANO_LOW), (0.001, 0.0, 1.0, 0.5), secs.max(0.5)),
            _ if seen => (h.src, h.env, h.secs) = (Tuned(PIANO), (0.001, 0.0, 1.0, 0.5), secs.max(0.5)),
            2 => h.src = Square,
            _ => {}
        }
        self.hit(WHO, h, self.its_side * if self.met { 0.2 } else { 0.7 });
    }

    /// Your own heart and breath.
    fn body(&mut self, s: &SoundScene) {
        self.fright = (self.fright - 1.0 / 420.0).max(0.0);
        let dream = matches!(s.at, Where::Dream(_));
        let (breath, danger) = match s.at {
            Where::Dream(_) => (s.breath, s.danger),
            Where::Flat(_) => (1.0 - s.panic.max(self.fright * 0.9), 0.0),
            // Snow. My own breath.
            Where::Curve if s.told == 4 => (1.0, 0.0),
            _ => return,
        };
        // Talking stops the dream, and seeing who it is stops the fright.
        let paused = dream && (s.hushed || self.met);
        self.heart = self.heart.saturating_sub(1);
        self.breath = self.breath.saturating_sub(1);
        if paused {
            return;
        }
        if let Some((every, loud)) = score::heart(breath, danger).filter(|_| self.heart == 0 && self.beds[HEART].now == Loop::Nothing) {
            let (hz, vol) = if self.dub { (68.0, 0.38) } else { (80.0, 0.52) };
            let vol = vol * loud * if s.holding { 1.0 } else { 0.75 };
            let h = Hit { send: 0.0, filter: (snd::LOWPASS, 520.0, 0.0), env: (0.012, 0.12, 0.0, 0.06), ..thud(hz, vol) };
            self.hit(HEART, h, 0.0);
            self.heart = if self.dub { every - every / 3 } else { every / 3 };
            self.dub = !self.dub;
        }
        // In the snow there is always some of it.
        let always = match s.at {
            Where::Curve => 0.5,
            Where::Dream(6) => 0.25,
            _ => 0.0,
        };
        if let Some((every, hard)) = score::breathing(breath, always).filter(|_| self.breath == 0 && !(s.holding && dream)) {
            self.breathe(self.inward, hard * 0.75, 0.8 + 1.1 * hard);
            self.inward = !self.inward;
            self.breath = every;
        }
    }

    /// One of you.
    fn sing(&mut self, s: &SoundScene) {
        // Whoever it is finishes the line.
        if s.at != Where::Curve || (!s.staying && [0, 5, 11, 17].contains(&self.singing.at)) {
            return;
        }
        let Some(((midi, frames, hard), last)) = self.singing.turn(&TUNE, 1.25, 260) else { return };
        // From the road at first, and then nearer.
        let near = (0.05 * self.singing.at as f32 + self.verse as f32 * 0.5).min(1.0);
        let h = Hit {
            src: Tuned(VOICE),
            hz: note(midi as f32),
            secs: frames as f32 / 60.0 * 1.25 * 0.93,
            env: (0.16, 0.0, 1.0, 0.30),
            filter: (snd::LOWPASS, 700.0 + 900.0 * near, 0.0),
            vol: hard as f32 / 100.0 * (0.08 + 0.28 * near),
            send: 0.65 - 0.3 * near,
            sway: Sway { lfo: (snd::SINE, 4.7), pitch: 0.02, ..STILL },
            rank: 2,
            ..HIT
        };
        self.hit(PIANO_1, h, 0.0);
        self.verse += last as u32;
    }

    /// Whatever lives under there: nothing but a beat, until it is near.
    fn under(&mut self, s: &SoundScene) {
        let Where::Under(n) = s.at else { return };
        if s.it_near <= 0.0 {
            return;
        }
        let near = s.it_near;
        match n {
            // It has the caretaker's keys on it, and goes down as it comes.
            0 if s.hunted => {
                let fast = (34.0 - 16.0 * near) as u32;
                if self.t.is_multiple_of(fast) {
                    let midi = [62, 60, 57, 55][(self.t / fast) as usize % 4];
                    self.hit(WHO, Hit { src: Tuned(PIANO_LOW), hz: note(midi as f32 - 12.0), secs: 0.3, env: (0.001, 0.5, 0.0, 0.2), vol: 0.12 + 0.24 * near, send: 0.4, ..HIT }, 0.0);
                }
            }
            0 => {
                // A tube, humming to itself.
                if self.t.is_multiple_of(96) {
                    self.hit(WHO, Hit { src: Triangle, hz: note(43.0), secs: 1.4, env: (0.2, 0.0, 1.0, 0.3), filter: (snd::LOWPASS, 420.0, 0.1), vol: 0.10, ..HIT }, 0.0);
                }
            }
            // On for as long as it's off.
            1 => {
                if self.t.is_multiple_of(44) {
                    let h = Hit { src: Sine, hz: note(67.0), secs: 0.34, env: (0.01, 0.0, 1.0, 0.03), filter: (snd::LOWPASS, 1500.0, 0.0), vol: 0.03 + 0.10 * near, send: 0.2, dirt: (0.2, 0.2), ..HIT };
                    self.hit(WHO, h, 0.0);
                }
            }
            // A typewriter, that stops when it looks up at you.
            _ => {
                let gap = if s.hunted { 7 } else { 11 };
                if self.t.is_multiple_of(gap) && hashed(self.t / gap) % 5 != 0 {
                    self.hit(WHO, Hit { send: 0.15, ..puff(if s.hunted { 2300.0 } else { 1700.0 }, 0.02, 0.08 + 0.20 * near) }, 0.0);
                }
                if self.t.is_multiple_of(gap * 24) {
                    self.hit(NEAR, Hit { src: Sine, hz: note(88.0), secs: 0.4, env: (0.004, 0.7, 0.0, 0.3), filter: (snd::LOWPASS, 5000.0, 0.0), vol: 0.07, ..HIT }, 0.2);
                }
            }
        }
    }

    /// The tram, and birds.
    fn june(&mut self, s: &SoundScene) {
        match s.tram {
            Some((near, pan)) if s.at == Where::Street => self.bed(HEART, Loop::Tram, 0.95 * near * near, pan * 0.8),
            _ if self.beds[HEART].now == Loop::Tram => self.bed(HEART, Loop::Nothing, 0.0, 0.0),
            _ => {}
        }
        let many = match s.at {
            Where::Street => 1.0 - 0.75 * s.evening,
            Where::Flat(4) => 0.6,
            Where::Flat(2) => 0.25,
            // The same bird, saying the same thing, to the frame.
            Where::Flat(3) => {
                if self.t % 150 == 0 {
                    self.bird(0, 0.065, 0.2);
                }
                return;
            }
            _ => return,
        };
        self.birds = self.birds.saturating_sub(1);
        if self.birds == 0 && s.radio < 1.0 {
            let far = if s.hushed { 0.6 } else { 1.0 } * if s.at == Where::Street { 1.0 } else { 0.55 };
            self.bird(some(0, 4), (0.05 + 0.005 * some(0, 10) as f32) * far, some(0, 160) as f32 / 100.0 - 0.8);
            self.birds = (some(90, 330) as f32 / many) as u32;
        }
    }

    /// A phrase of whistles: when, from what, to what, and for how long.
    fn bird(&mut self, which: u32, vol: f32, pan: f32) {
        const PHRASES: [&[(u32, f32, f32, f32)]; 4] = [
            &[(0, 2100.0, 2350.0, 0.16), (13, 2700.0, 2200.0, 0.12), (24, 1900.0, 2000.0, 0.22)],
            &[(0, 3300.0, 3900.0, 0.06), (7, 3300.0, 3900.0, 0.06), (14, 3300.0, 3900.0, 0.06), (21, 3300.0, 3900.0, 0.06)],
            &[(0, 2500.0, 2050.0, 0.20), (18, 2050.0, 2100.0, 0.25)],
            &[(0, 1750.0, 2600.0, 0.10), (9, 2400.0, 1900.0, 0.18), (24, 3100.0, 3500.0, 0.05), (29, 3500.0, 3000.0, 0.07)],
        ];
        for &(at, hz, to, secs) in PHRASES[which as usize % 4] {
            let h = Hit { src: Sine, hz, to, secs, env: (0.02, 0.0, 1.0, 0.05), filter: (snd::LOWPASS, 5000.0, 0.0), vol, send: 0.25, rank: 0, ..HIT };
            self.then(at, THERE, h, pan);
        }
    }
}

fn hashed(n: u32) -> u32 {
    n.wrapping_mul(0x9E37_79B9) >> 13
}

/// The room everything is in: a flat, a stairwell, a pool.
fn echo(at: Where) {
    let (time, back, tone, wobble, smear) = match at {
        Where::Flat(_) => (0.05, 0.35, 2600.0, 0.05, 1.0),
        Where::Dream(0) => (0.19, 0.60, 1700.0, 0.35, 0.9),
        Where::Dream(3) => (0.11, 0.55, 2200.0, 0.25, 1.0),
        Where::Dream(4) => (0.16, 0.76, 2400.0, 0.30, 1.0),
        Where::Dream(5) => (0.14, 0.68, 1300.0, 0.30, 1.0),
        Where::Dream(_) => (0.33, 0.50, 1500.0, 0.50, 0.6),
        Where::Curve => (0.10, 0.62, 1800.0, 0.10, 1.0),
        Where::Street => (0.08, 0.30, 3000.0, 0.0, 0.8),
        Where::Under(0) => (0.23, 0.72, 1300.0, 0.30, 0.9),
        Where::Under(1) => (0.09, 0.50, 2600.0, 0.10, 1.0),
        Where::Under(_) => (0.04, 0.30, 3000.0, 0.0, 1.0),
        Where::Hearing => (0.07, 0.45, 2200.0, 0.0, 1.0),
        _ => (0.13, 0.70, 2200.0, 0.10, 1.0),
    };
    snd::echo(time, back, tone, wobble, smear);
}

fn note(midi: f32) -> f32 {
    snd::note_hz(midi)
}
fn semitones(n: f32) -> f32 {
    snd::note_hz(69.0 + n) / 440.0
}
