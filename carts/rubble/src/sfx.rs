//! Sound: channel 0 is the player, 1 hits and foes, 2 pickups and menus, 3
//! the rubble itself. A patch only cuts off one of the same or lower rank.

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

pub const SWINGS: [Patch; 3] = [
    Patch { filter: (snd::BANDPASS, 2600.0, 0.3), ..sweep(NOISE, 3000.0, 8000.0, 6, 0.26) },
    Patch { filter: (snd::BANDPASS, 4200.0, 0.3), ..sweep(NOISE, 6000.0, 11000.0, 4, 0.2) },
    Patch { filter: (snd::BANDPASS, 900.0, 0.4), ..sweep(NOISE, 1200.0, 3600.0, 10, 0.4) },
];
pub const SPECIALS: [Patch; 3] = [
    Patch { filter: (snd::BANDPASS, 3200.0, 0.5), rank: 3, ..sweep(SAW, 1500.0, 500.0, 14, 0.34) },
    Patch { filter: (snd::BANDPASS, 2000.0, 0.5), rank: 3, ..sweep(NOISE, 1200.0, 9000.0, 10, 0.4) },
    Patch { rank: 3, ..sweep(SINE, 160.0, 420.0, 16, 0.5) },
];
pub const JUMP: Patch = sweep(TRI, 260.0, 440.0, 6, 0.24);
pub const LAND: Patch = Patch { env: (0.001, 0.05, 0.0, 0.03), filter: (snd::LOWPASS, 700.0, 0.2), ..sweep(NOISE, 900.0, 300.0, 4, 0.3) };
pub const DODGE: Patch = Patch { filter: (snd::BANDPASS, 2400.0, 0.2), rank: 2, ..sweep(NOISE, 1200.0, 5000.0, 7, 0.22) };
pub const HURT: Patch = Patch { filter: (snd::LOWPASS, 1800.0, 0.3), rank: 4, ..sweep(SAW, 330.0, 100.0, 12, 0.5) };
pub const DEATH: Patch = Patch { env: (0.001, 0.8, 0.2, 0.4), rank: 6, ..sweep(SQ, 420.0, 40.0, 70, 0.4) };

pub const HIT: Patch = Patch { env: (0.001, 0.05, 0.0, 0.02), filter: (snd::LOWPASS, 2600.0, 0.3), ..sweep(NOISE, 4200.0, 900.0, 5, 0.42) };
pub const KILL: Patch = Patch { env: (0.001, 0.2, 0.0, 0.05), filter: (snd::LOWPASS, 2200.0, 0.3), rank: 2, ..sweep(NOISE, 3000.0, 300.0, 13, 0.5) };
pub const WARN: Patch = Patch { rank: 2, ..sweep(P25, 220.0, 440.0, 8, 0.2) };
pub const SHOOT: Patch = Patch { filter: (snd::LOWPASS, 1800.0, 0.4), rank: 2, ..sweep(NOISE, 900.0, 3800.0, 12, 0.3) };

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
}
