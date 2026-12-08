//! Sound: channel 0 is the player's weapon, 1 the enemies (panned to where
//! they are), 2 pickups, pain and the interface, 3 the station's hum.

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
}

const fn sweep(src: Src, f0: f32, f1: f32, len: u32, vol: f32) -> Patch {
    Patch { src, f0, f1, len, arp: &[], rate: 1, env: (0.001, 0.08, 0.5, 0.05), vol, filter: (snd::LOWPASS, 7000.0, 0.1) }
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
    }
}

const SQ: Src = Src::Wave(&waves::SQUARE);
const P25: Src = Src::Wave(&waves::PULSE25);
const P12: Src = Src::Wave(&waves::PULSE12);
const TRI: Src = Src::Wave(&waves::TRIANGLE);
const SAW: Src = Src::Wave(&waves::SAW);
const NOISE: Src = Src::Noise;

pub const PISTOL: Patch = Patch { filter: (snd::LOWPASS, 4200.0, 0.3), ..sweep(P25, 1500.0, 240.0, 7, 0.45) };
pub const SCATTER: Patch =
    Patch { env: (0.001, 0.3, 0.0, 0.1), filter: (snd::LOWPASS, 2600.0, 0.2), ..sweep(NOISE, 5000.0, 500.0, 18, 0.75) };
pub const RIFLE: Patch = Patch { filter: (snd::BANDPASS, 2400.0, 0.4), ..sweep(SAW, 1100.0, 520.0, 4, 0.4) };
pub const EMPTY: Patch = Patch { env: (0.001, 0.02, 0.0, 0.02), ..sweep(TRI, 220.0, 180.0, 3, 0.4) };
pub const SWITCH: Patch = arp(P12, &[64, 71], 2, 0.25);
pub const ORB: Patch = sweep(TRI, 260.0, 980.0, 12, 0.5);
pub const WARDEN_FIRE: Patch = Patch { filter: (snd::LOWPASS, 1200.0, 0.5), ..sweep(SQ, 160.0, 70.0, 20, 0.5) };
pub const BITE: Patch = Patch { filter: (snd::BANDPASS, 1400.0, 0.5), ..sweep(NOISE, 3000.0, 900.0, 6, 0.55) };
pub const ALERT_DRONE: Patch = arp(SQ, &[81, 76], 4, 0.22);
pub const ALERT_CRAWLER: Patch = Patch { filter: (snd::BANDPASS, 3000.0, 0.6), ..sweep(NOISE, 6000.0, 2500.0, 10, 0.4) };
pub const ALERT_WARDEN: Patch = Patch { filter: (snd::LOWPASS, 900.0, 0.6), ..arp(SAW, &[40, 43, 40], 7, 0.55) };
pub const MOB_PAIN: Patch = sweep(SQ, 700.0, 330.0, 5, 0.25);
pub const MOB_DIE: Patch =
    Patch { env: (0.001, 0.45, 0.0, 0.1), filter: (snd::LOWPASS, 2200.0, 0.2), ..sweep(NOISE, 4200.0, 180.0, 28, 0.6) };
pub const HURT: Patch = Patch { filter: (snd::LOWPASS, 1800.0, 0.3), ..sweep(SAW, 320.0, 110.0, 10, 0.5) };
pub const PICKUP: Patch = arp(TRI, &[72, 76, 79], 3, 0.5);
pub const WEAPON: Patch = arp(SQ, &[67, 71, 74, 79], 3, 0.25);
pub const CLEAR: Patch = arp(TRI, &[60, 64, 67, 72, 76, 79, 84], 6, 0.6);
pub const DEATH: Patch = Patch { env: (0.001, 0.8, 0.2, 0.4), ..sweep(SQ, 420.0, 40.0, 70, 0.4) };
pub const LOCKED: Patch = arp(SQ, &[55, 54], 6, 0.3);
pub const CLICK: Patch = sweep(TRI, 880.0, 880.0, 3, 0.35);

#[derive(Clone, Copy, Default)]
struct Voice {
    patch: Option<Patch>,
    t: u32,
}

#[derive(Default)]
pub struct Sfx {
    voices: [Voice; 3],
}

impl Sfx {
    /// Play `p` on channel `ch`, panned (-1..1) and scaled by `gain`.
    pub fn play_at(&mut self, ch: usize, p: Patch, pan: f32, gain: f32) {
        let c = ch as i32;
        match p.src {
            Src::Wave(w) => {
                snd::wave(c, w);
            }
            Src::Noise => snd::noise(c, false),
        }
        snd::env(c, p.env.0, p.env.1, p.env.2, p.env.3);
        snd::filter(c, p.filter.0, p.filter.1, p.filter.2);
        snd::vol(c, (p.vol * gain).min(1.0));
        snd::pan(c, pan.clamp(-1.0, 1.0));
        self.voices[ch] = Voice { patch: Some(p), t: 0 };
        self.set_pitch(ch);
        snd::on(c);
    }

    pub fn play(&mut self, ch: usize, p: Patch) {
        self.play_at(ch, p, 0.0, 1.0);
    }

    /// Whether channel `ch` is still sounding a patch.
    pub fn busy(&self, ch: usize) -> bool {
        self.voices[ch].patch.is_some()
    }

    fn set_pitch(&self, ch: usize) {
        let v = &self.voices[ch];
        let Some(p) = v.patch else { return };
        let hz = if p.arp.is_empty() {
            let f = (v.t as f32 / p.len.max(1) as f32).min(1.0);
            p.f0 + (p.f1 - p.f0) * f
        } else {
            let i = ((v.t / p.rate) as usize).min(p.arp.len() - 1);
            snd::note_hz(p.arp[i] as f32)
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

    /// The station's low hum, on channel 3, until [`Sfx::hum_off`].
    pub fn hum(&mut self, deck: usize) {
        snd::wave(3, &waves::SAW);
        snd::env(3, 0.8, 0.1, 1.0, 0.6);
        snd::filter(3, snd::LOWPASS, 150.0 + deck as f32 * 40.0, 0.55);
        snd::vol(3, 0.3);
        snd::pan(3, 0.0);
        snd::freq(3, [41.2, 43.65, 38.9][deck % 3]);
        snd::on(3);
    }

    pub fn hum_off(&mut self) {
        snd::off(3);
    }
}
