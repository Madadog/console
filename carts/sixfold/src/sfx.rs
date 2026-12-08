//! Sound effects: short patches with a pitch sweep or an arpeggio, one per
//! channel at a time. Channel 0: the runner's moves. Channel 1: pickups and
//! menus. Channel 2: noise (landings, dashes, deaths).

use crate::sim::{Event, Power};
use lumen_sdk::snd::{self, waves};

#[derive(Clone, Copy)]
enum Src {
    Wave(&'static [i8; 32]),
    Noise,
}

#[derive(Clone, Copy)]
struct Patch {
    src: Src,
    /// Start and end frequency (Hz) of a linear sweep, ignored with `arp`.
    f0: f32,
    f1: f32,
    /// Length in frames; the note is released at the end.
    len: u32,
    /// MIDI notes stepped through every `rate` frames.
    arp: &'static [u8],
    rate: u32,
    env: (f32, f32, f32, f32),
    vol: f32,
    filter: (i32, f32),
}

const fn sweep(src: Src, f0: f32, f1: f32, len: u32, vol: f32) -> Patch {
    Patch { src, f0, f1, len, arp: &[], rate: 1, env: (0.001, 0.06, 0.5, 0.04), vol, filter: (snd::LOWPASS, 6000.0) }
}

const fn arp(src: Src, notes: &'static [u8], rate: u32, vol: f32) -> Patch {
    Patch {
        src,
        f0: 0.0,
        f1: 0.0,
        len: notes.len() as u32 * rate + rate,
        arp: notes,
        rate,
        env: (0.001, 0.12, 0.45, 0.12),
        vol,
        filter: (snd::LOWPASS, 7000.0),
    }
}

const SQ: Src = Src::Wave(&waves::SQUARE);
const P25: Src = Src::Wave(&waves::PULSE25);
const P12: Src = Src::Wave(&waves::PULSE12);
const TRI: Src = Src::Wave(&waves::TRIANGLE);
const SAW: Src = Src::Wave(&waves::SAW);

const JUMP: Patch = sweep(P25, 280.0, 640.0, 7, 0.35);
const AIR_JUMP: Patch = sweep(P12, 520.0, 1150.0, 8, 0.3);
const WALL_JUMP: Patch = sweep(SQ, 380.0, 760.0, 6, 0.3);
const FLIP: Patch = sweep(TRI, 900.0, 260.0, 10, 0.5);
const GRAPPLE: Patch = sweep(SAW, 1500.0, 1000.0, 4, 0.25);
const GRAPPLE_MISS: Patch = sweep(SAW, 220.0, 140.0, 6, 0.2);
const SPRING: Patch = sweep(TRI, 180.0, 1000.0, 14, 0.55);
const DIE_TONE: Patch = sweep(SQ, 420.0, 70.0, 28, 0.3);
const LAND: Patch = Patch { env: (0.001, 0.03, 0.0, 0.02), filter: (snd::LOWPASS, 900.0), ..sweep(Src::Noise, 2000.0, 800.0, 3, 0.35) };
const DASH: Patch = Patch { filter: (snd::BANDPASS, 2200.0), ..sweep(Src::Noise, 9000.0, 1500.0, 12, 0.4) };
const DIE_NOISE: Patch = Patch { env: (0.001, 0.4, 0.0, 0.1), filter: (snd::LOWPASS, 1800.0), ..sweep(Src::Noise, 6000.0, 300.0, 30, 0.55) };
const GEM: Patch = arp(P25, &[84, 88, 91, 96], 3, 0.3);
const CHECKPOINT: Patch = arp(TRI, &[72, 79, 84], 4, 0.5);
const GOAL: Patch = arp(SQ, &[72, 76, 79, 84, 79, 84, 88], 5, 0.25);
const MENU_MOVE: Patch = sweep(TRI, 880.0, 880.0, 3, 0.35);
const MENU_OK: Patch = arp(P25, &[79, 86], 3, 0.25);
const MENU_BACK: Patch = arp(P25, &[74, 67], 3, 0.2);
const PAUSE: Patch = arp(TRI, &[76, 71], 3, 0.4);
const STOMP: Patch = sweep(SQ, 700.0, 180.0, 7, 0.4);
const KILL: Patch = sweep(SAW, 1200.0, 300.0, 9, 0.3);
const HURT: Patch = sweep(P12, 500.0, 150.0, 16, 0.35);
const POWER: Patch = arp(P12, &[72, 76, 79, 84, 88], 2, 0.3);
const ORB: Patch = arp(TRI, &[84, 91, 96], 2, 0.45);
const SHIELD: Patch = arp(TRI, &[67, 74, 79, 86], 3, 0.45);
const STAR: Patch = arp(SQ, &[72, 79, 76, 84, 79, 88, 84, 91], 2, 0.2);
const CRACK: Patch = Patch { env: (0.001, 0.02, 0.0, 0.02), filter: (snd::HIGHPASS, 3000.0), ..sweep(Src::Noise, 6000.0, 6000.0, 2, 0.2) };
const CRUMBLE: Patch = Patch { env: (0.001, 0.15, 0.0, 0.05), filter: (snd::LOWPASS, 1200.0), ..sweep(Src::Noise, 3000.0, 600.0, 10, 0.4) };
const SHOOT: Patch = Patch { env: (0.001, 0.05, 0.0, 0.03), filter: (snd::BANDPASS, 1400.0), ..sweep(Src::Noise, 4000.0, 1000.0, 5, 0.3) };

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
    fn play(&mut self, ch: usize, p: Patch) {
        let c = ch as i32;
        match p.src {
            Src::Wave(w) => {
                snd::wave(c, w);
            }
            Src::Noise => snd::noise(c, false),
        }
        snd::env(c, p.env.0, p.env.1, p.env.2, p.env.3);
        snd::filter(c, p.filter.0, p.filter.1, 0.15);
        snd::vol(c, (p.vol * 1.8).min(1.0));
        self.voices[ch] = Voice { patch: Some(p), t: 0 };
        self.set_pitch(ch);
        snd::on(c);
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

    /// Advance sweeps by one frame.
    pub fn tick(&mut self) {
        for ch in 0..self.voices.len() {
            let v = &mut self.voices[ch];
            let Some(p) = v.patch else { continue };
            v.t += 1;
            if v.t >= p.len {
                v.patch = None;
                snd::off(ch as i32);
            } else {
                // Retrigger each arpeggio note so it plucks.
                let pluck = !p.arp.is_empty() && v.t.is_multiple_of(p.rate);
                self.set_pitch(ch);
                if pluck {
                    snd::on(ch as i32);
                }
            }
        }
    }

    /// Sounds for one frame of simulation events.
    pub fn events(&mut self, events: &[Event]) {
        for e in events {
            match e {
                Event::Jump => self.play(0, JUMP),
                Event::AirJump => self.play(0, AIR_JUMP),
                Event::WallJump => self.play(0, WALL_JUMP),
                Event::Flip => self.play(0, FLIP),
                Event::Grapple => self.play(0, GRAPPLE),
                Event::GrappleMiss => self.play(0, GRAPPLE_MISS),
                Event::Spring => self.play(0, SPRING),
                Event::Dash => self.play(2, DASH),
                Event::Land => {
                    // Don't cut off a dash or death with a landing thud.
                    if self.voices[2].patch.is_none() {
                        self.play(2, LAND)
                    }
                }
                Event::Gem(_) => self.play(1, GEM),
                Event::Checkpoint(_) => self.play(1, CHECKPOINT),
                Event::Died(..) => {
                    self.play(0, DIE_TONE);
                    self.play(2, DIE_NOISE);
                }
                Event::Goal => self.play(1, GOAL),
                Event::Stomp(..) => self.play(0, STOMP),
                Event::Kill(..) => self.play(2, KILL),
                Event::Hurt => {
                    self.play(0, HURT);
                    self.play(2, CRUMBLE);
                }
                Event::Power(k) => self.play(
                    1,
                    match k {
                        Power::Orb => ORB,
                        Power::Shield => SHIELD,
                        Power::Star => STAR,
                        Power::Boots => POWER,
                    },
                ),
                Event::Crack(..) => {
                    if self.voices[2].patch.is_none() {
                        self.play(2, CRACK)
                    }
                }
                Event::Crumble(..) => self.play(2, CRUMBLE),
                // Shots are frequent: don't cut anything off for them.
                Event::Shoot(..) => {
                    if self.voices[2].patch.is_none() {
                        self.play(2, SHOOT)
                    }
                }
            }
        }
    }

    pub fn menu_move(&mut self) {
        self.play(1, MENU_MOVE);
    }
    pub fn menu_ok(&mut self) {
        self.play(1, MENU_OK);
    }
    pub fn menu_back(&mut self) {
        self.play(1, MENU_BACK);
    }
    pub fn pause(&mut self) {
        self.play(1, PAUSE);
    }
}
