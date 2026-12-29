//! Sound: channel 0 is the player, 1 hits and foes, 2 pickups and menus, 3
//! the rubble itself. A patch only cuts off one of the same or lower rank.
//! Channel 4 is the weather's, see `weather_view.rs`, and 5 to 7 belong to the
//! places, see `ambience.rs`.

use crate::beasts::Cry;
use amigo_sdk::snd::{self, waves};

#[derive(Clone, Copy)]
enum Src {
    Wave(&'static [i8; 32]),
    Noise,
}

#[derive(Clone, Copy)]
pub struct Patch {
    src: Src,
    f0: f32,
    f1: f32,
    len: u32,
    arp: &'static [u8],
    rate: u32,
    env: (f32, f32, f32, f32),
    vol: f32,
    filter: (i32, f32, f32),
    rank: u8,
}

const fn sweep(src: Src, f0: f32, f1: f32, len: u32, vol: f32) -> Patch {
    Patch {
        src,
        f0,
        f1,
        len,
        arp: &[],
        rate: 1,
        env: (0.001, 0.08, 0.5, 0.05),
        vol,
        filter: (snd::LOWPASS, 7000.0, 0.1),
        rank: 1,
    }
}

const fn arp(src: Src, notes: &'static [u8], rate: u32, vol: f32) -> Patch {
    Patch {
        src,
        f0: 0.0,
        f1: 0.0,
        len: notes.len() as u32 * rate + rate,
        arp: notes,
        rate,
        env: (0.001, 0.12, 0.45, 0.1),
        vol,
        filter: (snd::LOWPASS, 7000.0, 0.1),
        rank: 2,
    }
}

const SQ: Src = Src::Wave(&waves::SQUARE);
const P25: Src = Src::Wave(&waves::PULSE25);
const P12: Src = Src::Wave(&waves::PULSE12);
const TRI: Src = Src::Wave(&waves::TRIANGLE);
const SAW: Src = Src::Wave(&waves::SAW);
const SINE: Src = Src::Wave(&waves::SINE);
const NOISE: Src = Src::Noise;

pub const SWINGS: [Patch; 9] = [
    Patch { filter: (snd::BANDPASS, 2600.0, 0.3), ..sweep(NOISE, 3000.0, 8000.0, 6, 0.26) },
    Patch { filter: (snd::BANDPASS, 4200.0, 0.3), ..sweep(NOISE, 6000.0, 11000.0, 4, 0.2) },
    Patch { filter: (snd::BANDPASS, 900.0, 0.4), ..sweep(NOISE, 1200.0, 3600.0, 10, 0.4) },
    Patch { filter: (snd::BANDPASS, 3400.0, 0.4), ..sweep(NOISE, 2200.0, 9000.0, 5, 0.26) },
    Patch { env: (0.001, 0.09, 0.0, 0.04), ..sweep(TRI, 520.0, 170.0, 7, 0.34) },
    Patch { ..sweep(SINE, 420.0, 760.0, 7, 0.3) },
    Patch { filter: (snd::BANDPASS, 1800.0, 0.4), ..sweep(NOISE, 2400.0, 5200.0, 6, 0.28) },
    Patch { filter: (snd::BANDPASS, 1200.0, 0.5), ..sweep(NOISE, 1500.0, 4200.0, 9, 0.36) },
    Patch { filter: (snd::LOWPASS, 1500.0, 0.3), ..sweep(NOISE, 800.0, 2600.0, 8, 0.34) },
];
pub const SPECIALS: [Patch; 9] = [
    Patch { filter: (snd::BANDPASS, 3200.0, 0.5), rank: 3, ..sweep(SAW, 1500.0, 500.0, 14, 0.34) },
    Patch { filter: (snd::BANDPASS, 2000.0, 0.5), rank: 3, ..sweep(NOISE, 1200.0, 9000.0, 10, 0.4) },
    Patch { rank: 3, ..sweep(SINE, 160.0, 420.0, 16, 0.5) },
    Patch { filter: (snd::BANDPASS, 2600.0, 0.4), rank: 3, ..sweep(NOISE, 9000.0, 2000.0, 12, 0.42) },
    Patch { rank: 3, ..arp(TRI, &[55, 60, 67, 62, 55], 2, 0.34) },
    Patch { filter: (snd::LOWPASS, 2600.0, 0.4), rank: 3, ..sweep(NOISE, 700.0, 3200.0, 34, 0.34) },
    Patch { filter: (snd::LOWPASS, 1500.0, 0.6), rank: 3, ..sweep(SAW, 90.0, 160.0, 22, 0.4) },
    Patch { filter: (snd::BANDPASS, 2200.0, 0.6), rank: 3, ..sweep(SAW, 620.0, 180.0, 14, 0.34) },
    Patch { filter: (snd::LOWPASS, 900.0, 0.4), rank: 3, ..sweep(NOISE, 300.0, 1400.0, 24, 0.5) },
];
/// A flail's ball coming round: higher the faster it goes.
pub const WHIRL: Patch = Patch { env: (0.02, 0.09, 0.0, 0.04), filter: (snd::BANDPASS, 1000.0, 0.5), ..sweep(NOISE, 900.0, 2400.0, 9, 0.2) };
/// A bolt of each element leaving the staff.
pub const CASTS: [Patch; 4] = [
    Patch { filter: (snd::LOWPASS, 2400.0, 0.3), ..sweep(NOISE, 1200.0, 4200.0, 9, 0.32) },
    Patch { env: (0.001, 0.1, 0.0, 0.05), ..sweep(SQ, 1900.0, 1300.0, 7, 0.13) },
    Patch { filter: (snd::BANDPASS, 900.0, 0.6), ..sweep(SAW, 240.0, 620.0, 8, 0.28) },
    Patch { filter: (snd::BANDPASS, 1100.0, 0.2), ..sweep(NOISE, 2600.0, 1200.0, 9, 0.32) },
];
/// Things bursting, by what they are made of: fire, frost, shock and the rest.
pub const BURSTS: [Patch; 4] = [
    Patch { env: (0.001, 0.3, 0.0, 0.1), filter: (snd::LOWPASS, 1200.0, 0.4), rank: 2, ..sweep(NOISE, 3000.0, 200.0, 18, 0.6) },
    Patch { env: (0.001, 0.12, 0.0, 0.1), rank: 2, ..arp(SQ, &[96, 91, 98], 2, 0.13) },
    Patch { filter: (snd::BANDPASS, 3000.0, 0.6), rank: 2, ..sweep(SAW, 2400.0, 300.0, 10, 0.3) },
    Patch { filter: (snd::LOWPASS, 1700.0, 0.3), rank: 1, ..sweep(NOISE, 1600.0, 500.0, 8, 0.36) },
];
pub const ZAP: Patch = Patch { filter: (snd::BANDPASS, 4200.0, 0.6), rank: 2, ..sweep(SAW, 3200.0, 700.0, 6, 0.24) };
pub const CRIT: Patch = Patch { env: (0.001, 0.09, 0.0, 0.03), rank: 2, ..sweep(SQ, 900.0, 240.0, 6, 0.26) };
pub const STICK: Patch = Patch { env: (0.001, 0.05, 0.0, 0.02), ..sweep(TRI, 340.0, 120.0, 4, 0.4) };
pub const CLINK: Patch = Patch { env: (0.001, 0.06, 0.0, 0.03), ..sweep(SQ, 1500.0, 2100.0, 4, 0.12) };
pub const LEVEL: Patch = Patch { rank: 5, ..arp(TRI, &[60, 67, 72, 76, 84], 4, 0.5) };
pub const FOUND: Patch = Patch { rank: 4, ..arp(P25, &[67, 74, 79], 3, 0.28) };
pub const TOSS: Patch = Patch { filter: (snd::BANDPASS, 1600.0, 0.2), rank: 2, ..sweep(NOISE, 1200.0, 3000.0, 7, 0.28) };
pub const WARP: Patch = Patch { rank: 3, ..sweep(SINE, 300.0, 1500.0, 12, 0.36) };
pub const GULP: Patch = Patch { env: (0.001, 0.14, 0.0, 0.05), filter: (snd::LOWPASS, 900.0, 0.6), rank: 2, ..sweep(SAW, 260.0, 70.0, 11, 0.42) };
pub const JUMP: Patch = sweep(TRI, 260.0, 440.0, 6, 0.24);
pub const LAND: Patch = Patch { env: (0.001, 0.05, 0.0, 0.03), filter: (snd::LOWPASS, 700.0, 0.2), ..sweep(NOISE, 900.0, 300.0, 4, 0.3) };
pub const DODGE: Patch = Patch { filter: (snd::BANDPASS, 2400.0, 0.2), rank: 2, ..sweep(NOISE, 1200.0, 5000.0, 7, 0.22) };
pub const HURT: Patch = Patch { filter: (snd::LOWPASS, 1800.0, 0.3), rank: 4, ..sweep(SAW, 330.0, 100.0, 12, 0.5) };
pub const DEATH: Patch = Patch { env: (0.001, 0.8, 0.2, 0.4), rank: 6, ..sweep(SQ, 420.0, 40.0, 70, 0.4) };

pub const HIT: Patch = Patch { env: (0.001, 0.05, 0.0, 0.02), filter: (snd::LOWPASS, 2600.0, 0.3), ..sweep(NOISE, 4200.0, 900.0, 5, 0.42) };
pub const KILL: Patch = Patch { env: (0.001, 0.2, 0.0, 0.05), filter: (snd::LOWPASS, 2200.0, 0.3), rank: 2, ..sweep(NOISE, 3000.0, 300.0, 13, 0.5) };
pub const WARN: Patch = Patch { rank: 2, ..sweep(P25, 220.0, 440.0, 8, 0.2) };
pub const SHOOT: Patch = Patch { filter: (snd::LOWPASS, 1800.0, 0.4), rank: 2, ..sweep(NOISE, 900.0, 3800.0, 12, 0.3) };

pub const BLOCK: Patch = Patch { env: (0.001, 0.09, 0.0, 0.03), filter: (snd::BANDPASS, 3200.0, 0.6), rank: 2, ..sweep(SQ, 1250.0, 980.0, 6, 0.22) };
/// A boss wakes, grows worse, and reels; and what it guarded opens.
pub const BOSS: Patch = Patch { env: (0.002, 0.3, 0.3, 0.2), filter: (snd::LOWPASS, 1400.0, 0.3), rank: 5, ..arp(SAW, &[36, 36, 39, 38, 36], 8, 0.4) };
pub const ROAR: Patch = Patch { env: (0.01, 0.5, 0.2, 0.2), filter: (snd::LOWPASS, 1100.0, 0.5), rank: 5, ..sweep(SAW, 150.0, 55.0, 34, 0.45) };
pub const REEL: Patch = Patch { rank: 3, ..arp(TRI, &[79, 76, 72, 67], 3, 0.3) };
pub const OPEN: Patch = Patch { rank: 5, ..arp(TRI, &[55, 62, 67, 71, 74, 79], 5, 0.45) };
/// The heart, when there is little health left. Gives way to anything.
pub const PULSE: Patch = Patch { env: (0.002, 0.12, 0.0, 0.05), filter: (snd::LOWPASS, 400.0, 0.2), rank: 0, ..sweep(SINE, 78.0, 46.0, 9, 0.4) };

/// What the clockworks say before they go off.
pub const HISS: Patch = Patch { env: (0.02, 0.4, 0.2, 0.2), filter: (snd::BANDPASS, 5200.0, 0.2), rank: 0, ..sweep(NOISE, 7000.0, 11000.0, 26, 0.2) };
pub const CLICK: Patch = Patch { env: (0.001, 0.03, 0.0, 0.02), rank: 2, ..arp(SQ, &[88, 76], 2, 0.16) };
pub const HUM: Patch = Patch { env: (0.2, 0.6, 0.6, 0.1), filter: (snd::LOWPASS, 1300.0, 0.6), rank: 1, ..sweep(SAW, 55.0, 220.0, 70, 0.2) };

pub const COIN: Patch = Patch { env: (0.001, 0.04, 0.0, 0.03), ..sweep(SQ, 1320.0, 1760.0, 3, 0.12) };
pub const HEAL: Patch = Patch { rank: 2, ..arp(TRI, &[72, 79, 84], 3, 0.4) };
pub const MOVE: Patch = Patch { rank: 5, ..sweep(TRI, 660.0, 660.0, 3, 0.3) };
pub const PICK: Patch = Patch { rank: 5, ..arp(P12, &[72, 79, 84, 91], 3, 0.3) };
pub const NO: Patch = Patch { rank: 5, ..sweep(SQ, 180.0, 140.0, 8, 0.2) };
pub const DESCEND: Patch = Patch { rank: 4, ..sweep(SINE, 700.0, 120.0, 40, 0.45) };
pub const WIN: Patch = Patch { rank: 6, ..arp(TRI, &[60, 64, 67, 72, 76, 79, 84, 88, 91], 7, 0.6) };

pub const THUD: Patch = Patch { env: (0.001, 0.14, 0.0, 0.05), filter: (snd::LOWPASS, 420.0, 0.4), ..sweep(NOISE, 1400.0, 200.0, 9, 0.6) };
pub const CRACK: Patch = Patch { env: (0.001, 0.12, 0.0, 0.05), filter: (snd::BANDPASS, 1500.0, 0.3), rank: 2, ..sweep(NOISE, 5200.0, 700.0, 10, 0.6) };
pub const BOOM: Patch = Patch { env: (0.001, 0.7, 0.0, 0.2), filter: (snd::LOWPASS, 900.0, 0.4), rank: 4, ..sweep(NOISE, 2600.0, 90.0, 40, 0.9) };

/// Voices of the open country: high and long, low and short.
const HOWL: Patch = Patch { env: (0.05, 0.5, 0.5, 0.3), filter: (snd::LOWPASS, 1500.0, 0.5), rank: 3, ..arp(TRI, &[62, 66, 69, 69, 69, 68, 66, 62], 7, 0.32) };
const SNORT: Patch = Patch { env: (0.002, 0.16, 0.2, 0.08), filter: (snd::BANDPASS, 700.0, 0.6), rank: 2, ..sweep(SAW, 170.0, 70.0, 16, 0.4) };
const CAW: Patch = Patch { env: (0.002, 0.08, 0.1, 0.04), filter: (snd::BANDPASS, 1900.0, 0.7), rank: 2, ..arp(SAW, &[69, 66, 1, 69, 65], 4, 0.26) };
const CROAK: Patch = Patch { env: (0.002, 0.2, 0.3, 0.08), filter: (snd::LOWPASS, 800.0, 0.7), rank: 2, ..arp(SAW, &[38, 1, 38, 1, 40, 1, 41], 2, 0.4) };
const FLARE: Patch = Patch { env: (0.01, 0.3, 0.1, 0.1), filter: (snd::BANDPASS, 1500.0, 0.4), rank: 2, ..sweep(NOISE, 900.0, 5200.0, 16, 0.36) };
const MOAN: Patch = Patch { env: (0.08, 0.6, 0.4, 0.3), filter: (snd::LOWPASS, 900.0, 0.6), rank: 2, ..sweep(SAW, 82.0, 124.0, 44, 0.26) };
const WINGS: Patch = Patch { env: (0.004, 0.05, 0.0, 0.03), filter: (snd::BANDPASS, 2400.0, 0.2), rank: 1, ..arp(NOISE, &[90, 1, 94, 1, 96, 1, 98], 2, 0.16) };
const PAID: Patch = Patch { rank: 4, ..arp(TRI, &[67, 72, 76, 79, 76, 79, 84], 4, 0.4) };
const HAMMER: Patch = Patch { env: (0.001, 0.05, 0.0, 0.03), filter: (snd::BANDPASS, 1300.0, 0.5), rank: 0, ..sweep(SQ, 420.0, 190.0, 4, 0.14) };
/// Those of the village, by number.
const TALK: [Patch; 5] = [
    Patch { env: (0.002, 0.05, 0.1, 0.03), ..arp(P25, &[66, 64, 69, 66], 4, 0.16) },
    Patch { env: (0.002, 0.05, 0.1, 0.03), ..arp(P25, &[47, 45, 47, 43], 5, 0.22) },
    Patch { env: (0.002, 0.05, 0.1, 0.03), ..arp(TRI, &[71, 74, 71, 76], 4, 0.24) },
    Patch { env: (0.002, 0.05, 0.1, 0.03), ..arp(P12, &[52, 50, 54, 48], 5, 0.2) },
    Patch { env: (0.002, 0.04, 0.1, 0.02), ..arp(P25, &[78, 81, 78, 83], 3, 0.15) },
];

pub fn cry(c: Cry) -> Patch {
    match c {
        Cry::Howl => HOWL,
        Cry::Snort => SNORT,
        Cry::Caw => CAW,
        Cry::Croak => CROAK,
        Cry::Flare => FLARE,
        Cry::Roar => ROAR,
        Cry::Moan => MOAN,
        Cry::Wings => WINGS,
        Cry::Paid => PAID,
        Cry::Hammer => HAMMER,
        Cry::Talk(who) => TALK[who as usize % TALK.len()],
    }
}

#[derive(Clone, Copy, Default)]
struct Voice {
    patch: Option<Patch>,
    t: u32,
    /// Semitones added to an arpeggio, or a pitch factor for sweeps, which
    /// stops well above nothing however big the bang.
    bend: f32,
}

#[derive(Default)]
pub struct Sfx {
    voices: [Voice; 4],
}

impl Sfx {
    /// Play `p` on channel `ch`, unless something of higher rank is sounding there.
    pub fn play_bent(&mut self, ch: usize, p: Patch, bend: f32, pan: f32) {
        if let Some(cur) = self.voices[ch].patch {
            if cur.rank > p.rank {
                return;
            }
        }
        let c = ch as i32;
        match p.src {
            Src::Wave(w) => {
                snd::wave(c, w);
            }
            Src::Noise => snd::noise(c, false),
        }
        snd::env(c, p.env.0, p.env.1, p.env.2, p.env.3);
        snd::filter(c, p.filter.0, p.filter.1, p.filter.2);
        snd::vol(c, p.vol.min(1.0));
        snd::pan(c, pan.clamp(-1.0, 1.0));
        self.voices[ch] = Voice { patch: Some(p), t: 0, bend };
        self.set_pitch(ch);
        snd::on(c);
    }

    pub fn play(&mut self, ch: usize, p: Patch) {
        self.play_bent(ch, p, 0.0, 0.0);
    }

    fn set_pitch(&self, ch: usize) {
        let v = &self.voices[ch];
        let Some(p) = v.patch else { return };
        let hz = if p.arp.is_empty() {
            let f = (v.t as f32 / p.len.max(1) as f32).min(1.0);
            (p.f0 + (p.f1 - p.f0) * f) * (1.0 + v.bend * 0.06).max(0.3)
        } else {
            let i = ((v.t / p.rate) as usize).min(p.arp.len() - 1);
            snd::note_hz(p.arp[i] as f32 + v.bend)
        };
        snd::freq(ch as i32, hz);
    }

    pub fn tick(&mut self) {
        for ch in 0..self.voices.len() {
            let v = &mut self.voices[ch];
            let Some(p) = v.patch else { continue };
            v.t += 1;
            if v.t >= p.len {
                v.patch = None;
                snd::off(ch as i32);
            } else {
                let pluck = !p.arp.is_empty() && v.t.is_multiple_of(p.rate);
                self.set_pitch(ch);
                if pluck {
                    snd::on(ch as i32);
                }
            }
        }
    }
}
