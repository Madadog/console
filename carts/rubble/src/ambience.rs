//! What a place sounds like when nothing happens: a low note that never quite
//! ends, small noises of its own, and now and then a few notes of a tune.
//! Channels 5, 6 and 7, all through the echo, and all quiet.

use crate::atlas::Land;
use crate::gen::{hash, Biome};
use lumen_sdk::snd::{self, waves};

/// Where one is, as far as the ear can tell.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Place {
    Under(Biome),
    /// Open country, and whether it is night.
    Open(Land, bool),
    /// The hall of a keeper that is awake.
    Fight(Biome),
}

const BED: i32 = 5;
const BITS: i32 = 6;
const TUNE: i32 = 7;

/// Frames between one place going quiet and the next beginning.
const HUSH: u32 = 90;

#[derive(Default)]
pub struct Ambience {
    place: Option<Place>,
    ready: bool,
    t: u32,
    /// Frames until the bed starts, the next noise, and the next note.
    bed: u32,
    bit: u32,
    note: u32,
    /// How many noises and notes there were, and where in its scale the tune is.
    bits: u32,
    notes: u32,
    at: i32,
}

/// What a tune is made of: its lowest note, the steps above that, and its
/// sound.
struct Mode {
    root: f32,
    steps: &'static [i32],
    wave: &'static [i8; 32],
    vol: f32,
}

const fn mode(root: f32, steps: &'static [i32], wave: &'static [i8; 32], vol: f32) -> Mode {
    Mode { root, steps, wave, vol }
}

fn mode_of(p: Place) -> Mode {
    match p {
        Place::Under(b) | Place::Fight(b) => match b {
            Biome::Keep => mode(45.0, &[0, 3, 7, 10, 12, 15], &waves::TRIANGLE, 0.11),
            Biome::Caverns => mode(43.0, &[0, 4, 6, 7, 11, 14], &waves::SINE, 0.13),
            Biome::Sunken => mode(41.0, &[0, 2, 5, 7, 9, 12], &waves::SINE, 0.14),
            Biome::Foundry => mode(40.0, &[0, 1, 5, 7, 8, 12], &waves::TRIANGLE, 0.11),
            Biome::Ossuary => mode(44.0, &[0, 3, 6, 9, 12], &waves::SINE, 0.13),
            Biome::Glacial => mode(57.0, &[0, 2, 4, 7, 11, 14], &waves::SINE, 0.09),
            Biome::Fungal => mode(46.0, &[0, 2, 4, 6, 8, 10], &waves::TRIANGLE, 0.1),
            Biome::Clockworks => mode(50.0, &[0, 3, 5, 7, 10, 12], &waves::PULSE12, 0.045),
            Biome::Buried => mode(45.0, &[0, 1, 4, 5, 7, 8, 12], &waves::TRIANGLE, 0.11),
        },
        Place::Open(land, _) => match land {
            Land::Peaks => mode(55.0, &[0, 2, 7, 9, 12, 14], &waves::SINE, 0.1),
            Land::Barrows => mode(45.0, &[0, 2, 3, 7, 8, 12], &waves::TRIANGLE, 0.1),
            Land::Wood => mode(48.0, &[0, 2, 3, 7, 9, 12], &waves::TRIANGLE, 0.1),
            Land::Vale => mode(50.0, &[0, 2, 4, 7, 9, 12, 14], &waves::TRIANGLE, 0.11),
            Land::Mire => mode(43.0, &[0, 3, 5, 6, 10, 12], &waves::SINE, 0.13),
            Land::Dunes => mode(47.0, &[0, 1, 4, 5, 7, 8, 12], &waves::TRIANGLE, 0.1),
            Land::Cinders => mode(41.0, &[0, 1, 5, 7, 8, 12], &waves::TRIANGLE, 0.11),
        },
    }
}

impl Ambience {
    fn roll(&self, what: i32) -> u32 {
        hash(self.t as i32, what, 0xA3B1) >> 7
    }

    /// Another frame somewhere, or nowhere.
    pub fn tick(&mut self, place: Option<Place>) {
        self.t += 1;
        if !self.ready {
            self.ready = true;
            // Long, dull repeats: a big room of stone.
            snd::echo(0.31, 0.52, 1700.0, 0.15, 0.7);
            for (ch, send) in [(BED, 0.15), (BITS, 0.7), (TUNE, 0.65)] {
                snd::send(ch, send);
            }
        }
        if place != self.place {
            snd::off(BED);
            self.place = place;
            (self.bed, self.bit, self.note) = (HUSH, HUSH + 60, HUSH + 200 + self.roll(0) % 300);
        }
        let Some(p) = place else { return };
        self.bed = self.bed.saturating_sub(1);
        if self.bed == 1 {
            self.lay(p);
        }
        self.bit = self.bit.saturating_sub(1);
        if self.bit == 0 {
            self.bit = self.noise(p);
            self.bits += 1;
        }
        self.note = self.note.saturating_sub(1);
        if self.note == 0 {
            self.note = self.sing(p);
            self.notes += 1;
        }
    }

    /// The low note under everything.
    fn lay(&self, p: Place) {
        let low = mode_of(p).root - 12.0;
        snd::patch(BED, snd::LFO_A, snd::TO_LEVEL, 0.0);
        match p {
            Place::Open(..) => {
                // Only a breath: the weather has most to say up here.
                snd::noise(BED, false);
                snd::filter(BED, snd::BANDPASS, 420.0, 0.35);
                snd::freq(BED, 9000.0);
                snd::vol(BED, 0.035);
                snd::lfo(BED, 0, snd::DRIFT, 0.13, 0.0);
                snd::patch(BED, snd::LFO_A, snd::TO_CUTOFF, 0.9);
            }
            Place::Fight(_) => {
                snd::wave(BED, &waves::SAW);
                snd::filter(BED, snd::LOWPASS, 210.0, 0.3);
                snd::freq(BED, snd::note_hz(low - 1.0));
                snd::vol(BED, 0.2);
                // A heart that beats.
                snd::lfo(BED, 0, snd::FALL, 2.1, 0.0);
                snd::patch(BED, snd::LFO_A, snd::TO_LEVEL, 0.55);
                snd::patch(BED, snd::LFO_A, snd::TO_CUTOFF, 0.6);
            }
            Place::Under(b) => {
                let (wave, cut, vol) = match b {
                    Biome::Foundry | Biome::Clockworks => (&waves::SAW, 150.0, 0.16),
                    Biome::Glacial => (&waves::SINE, 700.0, 0.09),
                    _ => (&waves::TRIANGLE, 230.0, 0.15),
                };
                snd::wave(BED, wave);
                snd::filter(BED, snd::LOWPASS, cut, 0.2);
                snd::freq(BED, snd::note_hz(low));
                snd::vol(BED, vol);
                snd::lfo(BED, 0, snd::DRIFT, 0.11, 0.0);
                snd::patch(BED, snd::LFO_A, snd::TO_CUTOFF, 0.7);
            }
        }
        snd::env(BED, 2.5, 0.0, 1.0, 1.2);
        snd::on(BED);
    }

    /// Makes one of a place's small noises, and says when the next is due.
    fn noise(&mut self, p: Place) -> u32 {
        let r = self.roll(1);
        snd::pan(BITS, (r % 200) as f32 / 125.0 - 0.8);
        let bend = 0.85 + (r >> 8 & 63) as f32 / 200.0;
        // A tone that slides: from, to, for how long, how loud.
        let blip = |f0: f32, f1: f32, secs: f32, vol: f32| {
            snd::wave(BITS, &waves::SINE);
            snd::filter(BITS, snd::FILTER_OFF, 0.0, 0.0);
            snd::env(BITS, 0.002, secs, 0.0, 0.05);
            snd::vol(BITS, vol);
            snd::slide(BITS, f0 * bend, f1 * bend, secs);
            snd::on_for(BITS, secs);
        };
        // A breath of noise: kind of filter, where, how sharp, and its shape.
        let hiss = |mode: i32, at: f32, sharp: f32, env: (f32, f32), vol: f32| {
            snd::noise(BITS, false);
            snd::filter(BITS, mode, at * bend, sharp);
            snd::freq(BITS, 11000.0);
            snd::env(BITS, env.0, env.1, 0.0, 0.2);
            snd::vol(BITS, vol);
            snd::on_for(BITS, env.0 + env.1);
        };
        let soon = |lo: u32, more: u32| lo + (r >> 3) % more;
        match p {
            Place::Fight(_) => return 600,
            Place::Under(b) => match b {
                Biome::Keep => {
                    // Something heavy is put down, a long way off.
                    hiss(snd::LOWPASS, 240.0, 0.4, (0.004, 0.35), 0.3);
                    soon(500, 700)
                }
                Biome::Caverns => {
                    blip(1100.0, 1900.0, 0.05, 0.1);
                    soon(120, 420)
                }
                Biome::Sunken => {
                    if r.is_multiple_of(3) { blip(260.0, 520.0, 0.09, 0.14) } else { blip(800.0, 1500.0, 0.05, 0.11) }
                    soon(60, 240)
                }
                Biome::Foundry => {
                    snd::noise(BITS, true);
                    snd::filter(BITS, snd::BANDPASS, 1500.0 * bend, 0.7);
                    snd::freq(BITS, 5200.0 * bend);
                    snd::env(BITS, 0.001, 0.3, 0.0, 0.1);
                    snd::vol(BITS, 0.12);
                    snd::on_for(BITS, 0.3);
                    // Two blows, and a rest.
                    if self.bits.is_multiple_of(2) { 34 } else { soon(260, 500) }
                }
                Biome::Ossuary => {
                    hiss(snd::BANDPASS, 850.0, 0.7, (0.9, 1.3), 0.16);
                    soon(420, 700)
                }
                Biome::Glacial => {
                    if r.is_multiple_of(4) { hiss(snd::BANDPASS, 4200.0, 0.5, (0.001, 0.06), 0.16) } else { blip(2600.0, 2580.0, 0.5, 0.045) }
                    soon(180, 480)
                }
                Biome::Fungal => {
                    blip(170.0, 430.0, 0.08, 0.17);
                    if r.is_multiple_of(3) { 9 } else { soon(130, 420) }
                }
                Biome::Clockworks => {
                    let high = self.bits.is_multiple_of(2);
                    snd::pan(BITS, if high { 0.25 } else { -0.25 });
                    hiss(snd::BANDPASS, if high { 3600.0 } else { 2700.0 }, 0.8, (0.001, 0.025), 0.14);
                    30
                }
                Biome::Buried => {
                    // Sand runs down somewhere.
                    hiss(snd::HIGHPASS, 5200.0, 0.1, (0.5, 1.2), 0.05);
                    soon(300, 600)
                }
            },
            Place::Open(land, true) => match land {
                // Too cold, or too hot, for crickets.
                Land::Peaks | Land::Cinders => 900,
                _ => {
                    blip(4300.0, 4250.0, 0.03, 0.035);
                    // Three chirps, and a rest.
                    if self.bits % 3 < 2 { 5 } else { soon(40, 60) }
                }
            },
            Place::Open(land, false) => match land {
                Land::Peaks | Land::Dunes | Land::Cinders | Land::Barrows => 900,
                Land::Mire => {
                    blip(150.0, 260.0, 0.12, 0.13);
                    soon(200, 500)
                }
                Land::Wood | Land::Vale => {
                    let up = r.is_multiple_of(2);
                    blip(if up { 2300.0 } else { 3100.0 }, if up { 3000.0 } else { 2500.0 }, 0.07, 0.05);
                    if self.bits % 4 < 3 { 8 + r % 7 } else { soon(240, 600) }
                }
            },
        }
    }

    /// Sings the next note of the place's tune, and says when another is due.
    fn sing(&mut self, p: Place) -> u32 {
        if matches!(p, Place::Fight(_)) {
            return 300;
        }
        let (m, r) = (mode_of(p), self.roll(2));
        // It wanders by a step or two, and turns back at either end.
        let n = m.steps.len() as i32;
        self.at = (self.at + [-2, -1, 1, 2, 1, -1, 3][(r % 7) as usize]).clamp(0, n - 1);
        let night = matches!(p, Place::Open(_, true));
        snd::wave(TUNE, m.wave);
        snd::filter(TUNE, snd::LOWPASS, 1500.0, 0.1);
        snd::env(TUNE, 0.25, 0.9, 0.35, 2.6);
        snd::vol(TUNE, m.vol * if night { 0.7 } else { 1.0 });
        snd::pan(TUNE, (r >> 9 & 63) as f32 / 90.0 - 0.35);
        snd::note_for(TUNE, m.root + 12.0 + m.steps[self.at as usize] as f32, 1.1);
        // Phrases of three to six notes, with long silences between them.
        let phrase = 3 + (hash(self.notes as i32 / 7, 1, 77) >> 9) % 4;
        if self.notes % 7 < phrase { 55 + r % 3 * 28 } else { 420 + r % 700 }
    }
}
