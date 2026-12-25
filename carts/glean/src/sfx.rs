//! Sound: channel 0 is your casting, 1 hits and kills, 2 pickups and the
//! interface, 3 the enemy: warnings, their shots, blasts. The music has the
//! other four. A patch only cuts
//! off a sound of the same or lower rank, so the fight's chatter can't
//! swallow a level-up or a warning.

use lumen_sdk::snd::{self, waves};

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

// Casting, in the order of `sim::SKILLS`.
pub const CASTS: [Patch; 14] = [
    Patch { filter: (snd::LOWPASS, 5200.0, 0.3), ..sweep(P25, 1300.0, 520.0, 5, 0.22) },
    Patch { filter: (snd::BANDPASS, 2600.0, 0.5), rank: 2, ..sweep(SAW, 1900.0, 300.0, 14, 0.34) },
    Patch { filter: (snd::HIGHPASS, 1800.0, 0.4), rank: 2, ..sweep(NOISE, 9000.0, 3000.0, 8, 0.3) },
    Patch { rank: 2, ..sweep(TRI, 300.0, 180.0, 6, 0.4) },
    Patch { env: (0.001, 0.25, 0.0, 0.1), rank: 2, ..sweep(SINE, 140.0, 620.0, 16, 0.5) },
    Patch { rank: 2, ..arp(P12, &[76, 83, 88], 3, 0.24) },
    Patch { rank: 2, ..sweep(SINE, 1400.0, 300.0, 26, 0.3) },
    Patch { filter: (snd::BANDPASS, 1800.0, 0.3), rank: 2, ..sweep(NOISE, 2000.0, 7000.0, 9, 0.4) },
    Patch { filter: (snd::BANDPASS, 3200.0, 0.5), rank: 2, ..sweep(SAW, 700.0, 1500.0, 12, 0.28) },
    Patch { rank: 2, ..arp(TRI, &[55, 62, 67], 3, 0.4) },
    Patch { env: (0.02, 0.3, 0.0, 0.1), filter: (snd::LOWPASS, 1400.0, 0.5), rank: 2, ..sweep(SAW, 420.0, 90.0, 22, 0.36) },
    Patch { filter: (snd::HIGHPASS, 1200.0, 0.3), rank: 2, ..sweep(NOISE, 6000.0, 1800.0, 7, 0.34) },
    Patch { filter: (snd::BANDPASS, 1100.0, 0.4), rank: 2, ..sweep(NOISE, 900.0, 5200.0, 18, 0.46) },
    Patch { env: (0.02, 0.2, 0.3, 0.1), filter: (snd::LOWPASS, 1300.0, 0.6), rank: 2, ..sweep(SAW, 130.0, 260.0, 18, 0.42) },
];

pub const HIT: Patch = Patch { env: (0.001, 0.03, 0.0, 0.02), ..sweep(SQ, 420.0, 260.0, 3, 0.16) };
pub const CRIT: Patch = Patch { rank: 2, ..sweep(P25, 1500.0, 900.0, 5, 0.26) };
pub const KILL: Patch =
    Patch { env: (0.001, 0.14, 0.0, 0.05), filter: (snd::LOWPASS, 3000.0, 0.2), rank: 2, ..sweep(NOISE, 3600.0, 500.0, 9, 0.36) };
pub const KILL_BIG: Patch =
    Patch { env: (0.001, 0.4, 0.0, 0.1), filter: (snd::LOWPASS, 2000.0, 0.3), rank: 3, ..sweep(NOISE, 3000.0, 120.0, 26, 0.6) };
pub const BOOM: Patch =
    Patch { env: (0.001, 0.22, 0.0, 0.08), filter: (snd::LOWPASS, 1500.0, 0.3), rank: 2, ..sweep(NOISE, 2400.0, 200.0, 14, 0.5) };
pub const BOSS_DIE: Patch =
    Patch { env: (0.001, 1.2, 0.0, 0.3), filter: (snd::LOWPASS, 1600.0, 0.4), rank: 5, ..sweep(NOISE, 2600.0, 60.0, 80, 0.8) };

pub const XP: Patch = Patch { env: (0.001, 0.04, 0.0, 0.03), ..sweep(TRI, 880.0, 1320.0, 4, 0.2) };
pub const HEAL: Patch = Patch { rank: 2, ..arp(TRI, &[72, 79], 3, 0.4) };
pub const LEVEL: Patch = Patch { rank: 4, ..arp(SQ, &[67, 72, 76, 79, 84], 4, 0.26) };
pub const CACHE: Patch = Patch { rank: 4, ..arp(TRI, &[60, 67, 72, 76, 79], 4, 0.5) };
pub const CLEAR: Patch = Patch { rank: 3, ..arp(TRI, &[72, 76, 79, 84], 5, 0.45) };
pub const PICK: Patch = Patch { rank: 5, ..arp(P25, &[72, 79, 84, 91], 3, 0.3) };
pub const MOVE: Patch = Patch { rank: 5, ..sweep(TRI, 660.0, 660.0, 3, 0.3) };
pub const GATE: Patch = Patch { rank: 4, ..sweep(SINE, 160.0, 880.0, 28, 0.45) };
pub const WIN: Patch = Patch { rank: 6, ..arp(TRI, &[60, 64, 67, 72, 76, 79, 84, 88, 91], 7, 0.6) };

pub const WARN: Patch = Patch { rank: 2, ..sweep(SQ, 220.0, 440.0, 8, 0.22) };
pub const ESHOT: Patch = Patch { filter: (snd::LOWPASS, 2200.0, 0.4), ..sweep(SQ, 520.0, 240.0, 6, 0.16) };
pub const THREAT: Patch =
    Patch { env: (0.001, 0.3, 0.0, 0.1), filter: (snd::LOWPASS, 1100.0, 0.4), rank: 3, ..sweep(NOISE, 1800.0, 150.0, 18, 0.6) };
pub const HURT: Patch = Patch { filter: (snd::LOWPASS, 1800.0, 0.3), rank: 4, ..sweep(SAW, 330.0, 100.0, 12, 0.5) };
// The abilities, in the order of `sim::ABILITIES`.
pub const ABILITIES: [Patch; 6] = [
    DODGE,
    Patch { filter: (snd::BANDPASS, 2600.0, 0.4), rank: 2, ..sweep(SINE, 2400.0, 500.0, 8, 0.32) },
    Patch { rank: 2, ..arp(TRI, &[79, 86, 91], 2, 0.34) },
    Patch { env: (0.001, 0.2, 0.0, 0.08), filter: (snd::LOWPASS, 1600.0, 0.4), rank: 2, ..sweep(NOISE, 700.0, 120.0, 12, 0.5) },
    Patch { rank: 2, ..sweep(P25, 300.0, 1100.0, 9, 0.2) },
    Patch { env: (0.01, 0.6, 0.0, 0.2), filter: (snd::LOWPASS, 2400.0, 0.5), rank: 3, ..sweep(SINE, 1100.0, 110.0, 40, 0.45) },
];
pub const DODGE: Patch = Patch { filter: (snd::BANDPASS, 2400.0, 0.2), rank: 2, ..sweep(NOISE, 1200.0, 5000.0, 7, 0.22) };
pub const REFLECT: Patch = Patch { rank: 2, ..sweep(SQ, 1500.0, 2600.0, 4, 0.2) };
pub const BOSS: Patch = Patch { filter: (snd::LOWPASS, 900.0, 0.6), rank: 5, ..arp(SAW, &[38, 41, 38, 33], 9, 0.55) };
pub const DEATH: Patch = Patch { env: (0.001, 0.8, 0.2, 0.4), rank: 6, ..sweep(SQ, 420.0, 40.0, 70, 0.4) };
pub const EBEAM: Patch = Patch { filter: (snd::BANDPASS, 2000.0, 0.6), rank: 3, ..sweep(SAW, 2400.0, 500.0, 12, 0.4) };
pub const BLOCK: Patch = Patch { rank: 4, ..arp(P25, &[84, 91], 2, 0.3) };
/// A rune has spelled a word.
pub const WORD: Patch = Patch { rank: 5, ..arp(TRI, &[67, 74, 79, 86, 91], 3, 0.5) };
/// Lightning out of nowhere.
pub const STRIKE: Patch =
    Patch { env: (0.001, 0.18, 0.0, 0.08), filter: (snd::HIGHPASS, 900.0, 0.3), rank: 3, ..sweep(NOISE, 9000.0, 900.0, 12, 0.42) };
pub const FREEZE: Patch = Patch { rank: 2, ..arp(P12, &[96, 91, 98], 2, 0.2) };
pub const QUAKE: Patch = Patch { filter: (snd::LOWPASS, 700.0, 0.3), ..sweep(NOISE, 1200.0, 200.0, 6, 0.36) };
/// A blow that glanced off a shell, and the shell giving way.
pub const TINK: Patch = Patch { env: (0.001, 0.04, 0.0, 0.03), ..sweep(P12, 2500.0, 2100.0, 3, 0.16) };
pub const CRACK: Patch = Patch { filter: (snd::HIGHPASS, 1500.0, 0.3), rank: 3, ..sweep(NOISE, 7000.0, 2200.0, 10, 0.42) };
pub const RISE: Patch = Patch { filter: (snd::LOWPASS, 1000.0, 0.5), rank: 3, ..sweep(SAW, 70.0, 260.0, 22, 0.46) };
pub const RIFT: Patch = Patch { rank: 3, ..sweep(SINE, 260.0, 1500.0, 12, 0.38) };
pub const VOW: Patch = Patch { rank: 5, ..arp(TRI, &[64, 71, 76, 83, 88], 5, 0.5) };
pub const VOW_BROKEN: Patch = Patch { filter: (snd::LOWPASS, 1600.0, 0.3), rank: 4, ..arp(SAW, &[52, 51, 45], 6, 0.4) };
pub const OATH: Patch = Patch { filter: (snd::LOWPASS, 1100.0, 0.5), rank: 5, ..arp(SAW, &[45, 52, 57, 45], 9, 0.5) };
pub const REROLL: Patch = Patch { rank: 5, ..arp(SQ, &[84, 79, 86, 81], 2, 0.22) };
pub const FORGE: Patch = Patch { env: (0.001, 0.35, 0.0, 0.2), rank: 5, ..arp(P12, &[88, 88, 95], 7, 0.36) };
/// The last boss goes under, and what it gleaned comes up.
pub const TURN: Patch = Patch { env: (0.01, 1.0, 0.3, 0.3), filter: (snd::LOWPASS, 1500.0, 0.6), rank: 5, ..sweep(SAW, 320.0, 38.0, 60, 0.6) };
pub const REVIVE: Patch = Patch { rank: 6, ..arp(SQ, &[55, 62, 67, 74, 79], 4, 0.4) };

#[derive(Clone, Copy, Default)]
struct Voice {
    patch: Option<Patch>,
    t: u32,
    /// Semitones added to an arpeggio, or a pitch factor for sweeps.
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
            (p.f0 + (p.f1 - p.f0) * f) * (1.0 + v.bend * 0.06)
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

    pub fn hush(&mut self) {
        for ch in 0..4 {
            self.voices[ch].patch = None;
            snd::off(ch as i32);
        }
    }
}
pub const COIN: Patch = Patch { env: (0.001, 0.04, 0.0, 0.03), ..sweep(SQ, 1320.0, 1760.0, 3, 0.12) };
pub const BUY: Patch = Patch { rank: 4, ..arp(SQ, &[76, 83, 88], 3, 0.3) };
