//! Sound. Channels 0 and 1 carry effects (yours, the world's); channel 2
//! plays a slow, sparse tune in the scale of the place and channel 3 holds a
//! drone under it.

use lumen_sdk::snd::{self, waves};
use lumen_sdk::{random, rnd};

#[derive(Clone, Copy)]
pub struct Patch {
    ch: i32,
    wave: Option<&'static [i8; 32]>,
    f0: f32,
    f1: f32,
    len: u32,
    arp: &'static [u8],
    env: (f32, f32, f32, f32),
    vol: f32,
    cut: f32,
}

const fn sweep(ch: i32, wave: Option<&'static [i8; 32]>, f0: f32, f1: f32, len: u32, vol: f32) -> Patch {
    Patch { ch, wave, f0, f1, len, arp: &[], env: (0.002, 0.08, 0.5, 0.08), vol, cut: 5000.0 }
}
const fn arp(ch: i32, wave: &'static [i8; 32], notes: &'static [u8], rate: u32, vol: f32) -> Patch {
    Patch { ch, wave: Some(wave), f0: 0.0, f1: 0.0, len: rate, arp: notes, env: (0.004, 0.2, 0.5, 0.3), vol, cut: 6000.0 }
}

const TRI: Option<&[i8; 32]> = Some(&waves::TRIANGLE);
const SIN: Option<&[i8; 32]> = Some(&waves::SINE);
const P25: Option<&[i8; 32]> = Some(&waves::PULSE25);

pub const SWING: Patch = Patch { cut: 3500.0, ..sweep(0, None, 9000.0, 2500.0, 7, 0.3) };
pub const CUT: Patch = Patch { cut: 1800.0, ..sweep(1, None, 3000.0, 900.0, 8, 0.35) };
pub const DASH: Patch = Patch { cut: 2400.0, ..sweep(0, None, 2000.0, 9000.0, 12, 0.3) };
pub const FALL: Patch = sweep(0, TRI, 520.0, 90.0, 26, 0.4);
pub const SHOOT: Patch = sweep(0, P25, 700.0, 260.0, 10, 0.2);
pub const MELT: Patch = Patch { cut: 6000.0, env: (0.01, 0.5, 0.0, 0.2), ..sweep(1, None, 12000.0, 3000.0, 30, 0.25) };
pub const HUSH_ON: Patch = Patch { cut: 1200.0, env: (0.2, 0.6, 0.3, 0.5), ..sweep(0, None, 800.0, 5000.0, 50, 0.3) };
pub const HUSH_OFF: Patch = Patch { cut: 1200.0, env: (0.05, 0.3, 0.0, 0.2), ..sweep(0, None, 4000.0, 600.0, 20, 0.2) };
pub const HURT: Patch = sweep(0, P25, 300.0, 110.0, 16, 0.3);
pub const HIT: Patch = sweep(1, TRI, 900.0, 400.0, 5, 0.4);
pub const DIE: Patch = Patch { cut: 2500.0, ..sweep(1, None, 5000.0, 400.0, 16, 0.35) };
pub const WINDUP: Patch = sweep(1, SIN, 180.0, 520.0, 24, 0.3);
pub const FOE_SHOT: Patch = sweep(1, TRI, 520.0, 300.0, 8, 0.25);
pub const ABILITY: Patch = arp(1, &waves::TRIANGLE, &[57, 64, 69, 72, 76, 81], 9, 0.45);
pub const KEEPSAKE: Patch = arp(1, &waves::SINE, &[72, 79, 84], 8, 0.4);
pub const HEAL: Patch = arp(1, &waves::SINE, &[76, 83], 5, 0.3);
pub const PORTAL: Patch = Patch { env: (0.1, 0.5, 0.2, 0.6), ..sweep(1, SIN, 220.0, 440.0, 40, 0.3) };
pub const SEALED: Patch = sweep(1, TRI, 140.0, 110.0, 14, 0.4);
pub const BLIP: Patch = sweep(0, SIN, 660.0, 660.0, 3, 0.2);
pub const WAKE: Patch = arp(1, &waves::TRIANGLE, &[64, 60, 55, 52], 10, 0.35);
pub const MORNING: Patch = arp(1, &waves::SINE, &[60, 64, 67, 72, 76, 79, 84], 12, 0.4);

/// Root note and scale of each place's tune.
const TUNES: [(u8, [u8; 5]); 9] = [
    (45, [0, 3, 7, 10, 12]),
    (50, [0, 2, 7, 9, 12]),
    (43, [0, 5, 7, 10, 12]),
    (41, [0, 3, 5, 8, 12]),
    (48, [0, 4, 7, 11, 14]),
    (40, [0, 1, 7, 8, 12]),
    (52, [0, 2, 4, 7, 11]),
    (38, [0, 7, 12, 14, 19]),
    (36, [0, 1, 6, 7, 13]),
];

#[derive(Default)]
pub struct Sfx {
    playing: [Option<(Patch, u32)>; 2],
    place: Option<(usize, bool)>,
    next_note: u32,
    pub t: u32,
}

impl Sfx {
    pub fn play(&mut self, p: Patch) {
        self.playing[p.ch as usize] = Some((p, 0));
    }

    /// Call once a frame with where the player is, and whether it is day.
    pub fn update(&mut self, area: usize, day: bool) {
        self.t += 1;
        for slot in &mut self.playing {
            let Some((p, t)) = slot else { continue };
            let total = if p.arp.is_empty() { p.len } else { p.len * p.arp.len() as u32 };
            if *t == 0 {
                match p.wave {
                    Some(w) => {
                        snd::wave(p.ch, w);
                    }
                    None => snd::noise(p.ch, false),
                }
                snd::env(p.ch, p.env.0, p.env.1, p.env.2, p.env.3);
                snd::filter(p.ch, snd::LOWPASS, p.cut, 0.15);
                snd::vol(p.ch, p.vol);
            }
            if p.arp.is_empty() {
                let k = *t as f32 / p.len.max(1) as f32;
                snd::freq(p.ch, p.f0 + (p.f1 - p.f0) * k);
                if *t == 0 {
                    snd::on(p.ch);
                }
            } else if *t % p.len == 0 && *t < total {
                snd::note(p.ch, p.arp[(*t / p.len) as usize] as f32);
            }
            *t += 1;
            if *t > total {
                snd::off(p.ch);
                *slot = None;
            }
        }

        let (root, scale) = TUNES[area.min(8)];
        let root = root as f32 + if day { 12.0 } else { 0.0 };
        if self.place != Some((area, day)) {
            self.place = Some((area, day));
            snd::wave(3, &waves::TRIANGLE);
            snd::env(3, 1.5, 0.5, 1.0, 1.5);
            snd::vol(3, if day { 0.05 } else { 0.14 });
            snd::note(3, root - 12.0);
            self.next_note = self.t + 60;
        }
        // The drone breathes.
        let lfo = lumen_sdk::math::sin(self.t as f32 * 0.011);
        snd::filter(3, snd::LOWPASS, 320.0 + 160.0 * lfo, 0.4);
        if self.t >= self.next_note {
            self.next_note = self.t + 50 + random() % if day { 60 } else { 190 };
            let step = scale[random() as usize % 5] as f32 + if rnd() < 0.3 { 12.0 } else { 0.0 };
            snd::wave(2, &waves::SINE);
            snd::env(2, 0.25, 1.2, 0.0, 1.0);
            snd::filter(2, snd::LOWPASS, 2200.0, 0.1);
            snd::vol(2, 0.16);
            snd::pan(2, rnd() * 1.2 - 0.6);
            snd::note(2, root + 24.0 + step);
        }
    }
}
