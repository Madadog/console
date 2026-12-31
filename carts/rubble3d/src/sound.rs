//! Sounds and music. Channels 0 to 3 are the music, 4 to 7 whatever happens.
//!
//! While nobody is about the tune is hardly there: a drone and a few drops of
//! it. The more of them are awake, the more of it is played.

use crate::arms::*;
use crate::maths::*;
use crate::run::*;
use crate::shots::Shell;
use crate::site::Stir;
use crate::stuff::*;
use amigo_sdk::snd::{self, waves};

pub struct Sound {
    next: i32,
    tick: u32,
    step: u32,
    heat: f32,
    rng: Rng,
    pub music: bool,
    was: bool,
    hush: u32,
    late: Vec<(u32, f32, f32)>,
    /// How much has been said this tick, so that a collapse isn't a hundred
    /// sounds at once.
    said: u32,
}

struct Ear {
    at: V3,
    side: V3,
}

/// Phrygian, on D: a half step above the root, for the damp.
const SCALE: [f32; 7] = [0.0, 1.0, 3.0, 5.0, 7.0, 8.0, 10.0];
const ROOT: f32 = 38.0;
const BARS: [usize; 8] = [0, 0, 1, 0, 5, 4, 1, 0];

impl Sound {
    pub fn new() -> Sound {
        snd::reset(-1);
        snd::echo(0.31, 0.42, 2400.0, 0.12, 0.6);
        Sound { next: 0, tick: 0, step: 0, heat: 0.0, rng: Rng::new(3), music: true, was: false, hush: 0, late: Vec::new(), said: 0 }
    }

    fn ch(&mut self) -> i32 {
        for k in 0..4 {
            let c = 4 + (self.next + k) % 4;
            if !snd::busy(c) {
                self.next = c - 4 + 1;
                snd::reset(c);
                return c;
            }
        }
        self.next = (self.next + 1) % 4;
        let c = 4 + self.next;
        snd::reset(c);
        c
    }

    fn hiss(&mut self, vol: f32, secs: f32, from: f32, to: f32, pan: f32) {
        if vol < 0.02 {
            return;
        }
        let c = self.ch();
        snd::noise(c, false);
        snd::env(c, 0.002, secs, 0.0, 0.05);
        snd::filter(c, snd::LOWPASS, from.max(to) * 0.5, 0.2);
        snd::vol(c, vol);
        snd::pan(c, pan);
        snd::slide(c, from, to, secs);
        snd::on_for(c, secs);
    }

    fn tone(&mut self, wave: &[i8], vol: f32, secs: f32, from: f32, to: f32, pan: f32) {
        if vol < 0.02 {
            return;
        }
        let c = self.ch();
        snd::wave(c, wave);
        snd::env(c, 0.003, secs, 0.0, 0.05);
        snd::vol(c, vol);
        snd::pan(c, pan);
        snd::slide(c, from, to, secs);
        snd::on_for(c, secs);
    }

    fn bell(&mut self, midi: f32, vol: f32, pan: f32) {
        let c = self.ch();
        snd::wave(c, &waves::SINE);
        snd::env(c, 0.002, 1.1, 0.0, 0.3);
        snd::vol(c, vol);
        snd::pan(c, pan);
        snd::shape(c, 0.3);
        snd::send(c, 0.4);
        snd::note_for(c, midi, 1.1);
    }

    fn heard(e: &Ear, p: V3) -> (f32, f32) {
        let to = p - e.at;
        ((1.0 - to.len() / 210.0).max(0.0).powi(2), (to.unit().dot(e.side) * 0.7).clamp(-0.8, 0.8))
    }

    pub fn cue(&mut self, r: &Run, c: &Cue) {
        let e = Ear { at: r.head(), side: V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0) };
        let k = self.rng.between(0.92, 1.08);
        if matches!(c, Cue::Stir(_)) {
            self.said += 1;
            if self.said > 3 {
                return;
            }
        }
        match *c {
            Cue::Stir(s) => match s {
                Stir::Broke(p, m, n) => {
                    let (v, pan) = Sound::heard(&e, p);
                    let v = v * (0.14 + (n as f32 * 0.0012).min(0.26));
                    match m {
                        GLASS | CRYSTAL | ICE => self.tone(&waves::TRIANGLE, v, 0.2, 2900.0 * k, 1700.0, pan),
                        WOOD | BEAM | CRATE | BOX | SHELF | BARREL | KEG => {
                            self.hiss(v, 0.09, 1700.0 * k, 600.0, pan);
                            self.tone(&waves::SQUARE, v * 0.4, 0.05, 240.0 * k, 110.0, pan);
                        }
                        POT | BONE => self.tone(&waves::TRIANGLE, v, 0.09, 900.0 * k, 420.0, pan),
                        IRON | GOLD | CHAIN | BLOCK => self.tone(&waves::PULSE12, v * 0.6, 0.25, 780.0 * k, 740.0, pan),
                        _ => self.hiss(v, 0.2, 1900.0 * k, 350.0, pan),
                    }
                }
                Stir::Thud(p, m, speed, _) => {
                    let (v, pan) = Sound::heard(&e, p);
                    let n = (m.cbrt() * speed * 0.0008).min(1.0);
                    self.tone(&waves::SINE, v * n * 0.8, 0.2 + n * 0.5, 140.0 - n * 70.0, 28.0, pan);
                    self.hiss(v * n * 0.5, 0.12 + n * 0.5, 1100.0, 160.0, pan);
                }
                Stir::Blast(p, _) => {
                    let (v, pan) = Sound::heard(&e, p);
                    let v = v.max(0.08);
                    self.hiss(0.65 * v, 0.9, 1700.0, 110.0, pan);
                    self.tone(&waves::SINE, 0.55 * v, 0.6, 115.0, 26.0, pan);
                }
                Stir::Loose(p, n) if n > 400 => {
                    let (v, pan) = Sound::heard(&e, p);
                    self.hiss((0.15 + n as f32 * 0.00004).min(0.5) * v, 1.0, 700.0, 90.0, pan);
                }
                Stir::Splash(p) => {
                    let (v, pan) = Sound::heard(&e, p);
                    self.hiss(0.2 * v, 0.25, 900.0 * k, 2400.0, pan);
                }
                _ => {}
            },
            Cue::Swing(c) => match c {
                Class::Hammer => self.hiss(0.2, 0.22, 1500.0 * k, 500.0, 0.05),
                Class::Dagger => self.hiss(0.12, 0.07, 5200.0 * k, 2400.0, 0.05),
                Class::Staff => {}
                Class::Flail | Class::Mason => self.hiss(0.18, 0.2, 2200.0 * k, 700.0, 0.05),
                Class::Spear => self.hiss(0.15, 0.09, 4600.0 * k, 1600.0, 0.05),
                _ => self.hiss(0.15, 0.13, 3600.0 * k, 1100.0, 0.05),
            },
            Cue::Shoot(p, s) => {
                let (v, pan) = Sound::heard(&e, p);
                match s {
                    Shell::Arrow => {
                        self.tone(&waves::TRIANGLE, 0.22 * v, 0.08, 320.0 * k, 140.0, pan);
                        self.hiss(0.14 * v, 0.12, 2600.0, 4200.0, pan);
                    }
                    Shell::Bolt(e) => {
                        let f = [300.0, 900.0, 220.0, 420.0][e as usize] * k;
                        self.tone(if e == Element::Frost { &waves::TRIANGLE } else { &waves::PULSE25 }, 0.17 * v, 0.16, f, f * 2.1, pan);
                        self.hiss(0.12 * v, 0.2, 1800.0, 900.0, pan);
                    }
                    Shell::Crescent => {
                        self.hiss(0.26, 0.3, 5200.0, 1400.0, 0.0);
                        self.tone(&waves::SINE, 0.2, 0.25, 700.0, 1300.0, 0.0);
                    }
                    Shell::Flask(_) => self.hiss(0.1 * v, 0.15, 1500.0, 2600.0, pan),
                    Shell::Borer => self.tone(&waves::SAW, 0.2 * v, 0.9, 90.0 * k, 150.0, pan),
                    Shell::Bomb => self.hiss(0.16 * v, 0.3, 5000.0, 9000.0, pan),
                    _ => {
                        self.tone(&waves::SAW, 0.16 * v, 0.2, 180.0 * k, 420.0, pan);
                        self.hiss(0.14 * v, 0.3, 900.0, 1900.0, pan);
                    }
                }
            }
            Cue::Hit(p, n, twice) => {
                let (v, pan) = Sound::heard(&e, p);
                let v = v.max(0.3) * (0.6 + (n / 40.0).min(0.5));
                self.tone(&waves::SQUARE, 0.24 * v, 0.1, if twice { 520.0 } else { 300.0 } * k, 70.0, pan);
                self.hiss(0.22 * v, 0.07, 2600.0, 700.0, pan);
            }
            Cue::Clang(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::PULSE12, 0.2 * v, 0.3, 940.0 * k, 900.0, pan);
                self.hiss(0.1 * v, 0.05, 6000.0, 4000.0, pan);
            }
            Cue::Hurt(n) => {
                let v = (0.4 + n / 16.0).min(1.0);
                self.tone(&waves::SAW, 0.26 * v, 0.18, 200.0 * k, 80.0, 0.0);
                self.hiss(0.2 * v, 0.1, 1600.0, 400.0, 0.0);
            }
            Cue::Slain(p, kind) => {
                let (v, pan) = Sound::heard(&e, p);
                let f = 520.0 - kind.kit().h * 12.0;
                self.tone(&waves::SAW, 0.2 * v, 0.3, f.max(120.0) * k, 60.0, pan);
                if kind.boss() {
                    self.hush = 300;
                    for (i, n) in [0.0, 7.0, 12.0, 15.0, 19.0, 24.0].into_iter().enumerate() {
                        self.late.push((30 + i as u32 * 9, ROOT + 24.0 + n, 0.28));
                    }
                }
            }
            Cue::Jump => self.tone(&waves::SINE, 0.09, 0.1, 190.0 * k, 330.0, 0.0),
            Cue::Land(v) => {
                self.hiss((v * 0.002).min(0.3), 0.1, 900.0, 220.0, 0.0);
                self.tone(&waves::SINE, (v * 0.002).min(0.3), 0.12, 120.0, 50.0, 0.0);
            }
            Cue::Dash => self.hiss(0.18, 0.2, 1100.0, 3200.0, 0.0),
            Cue::Step => self.hiss(0.05, 0.05, 1000.0 * k, 400.0, 0.0),
            Cue::Level => {
                for (i, n) in [0.0, 5.0, 7.0, 12.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 5, ROOT + 36.0 + n, 0.22));
                }
            }
            Cue::Got(_) => {
                for (i, n) in [7.0, 12.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 6, ROOT + 36.0 + n, 0.2));
                }
            }
            Cue::Heal(_) | Cue::Drink => self.tone(&waves::TRIANGLE, 0.16, 0.18, 520.0, 1040.0, 0.0),
            Cue::Chest(p) => {
                let (_, pan) = Sound::heard(&e, p);
                self.tone(&waves::SQUARE, 0.12, 0.12, 180.0, 90.0, pan);
                for (i, n) in [0.0, 7.0, 12.0, 19.0].into_iter().enumerate() {
                    self.late.push((6 + i as u32 * 6, ROOT + 36.0 + n, 0.22));
                }
            }
            Cue::Wake(p, kind) => {
                let (v, pan) = Sound::heard(&e, p);
                let f = 620.0 - kind.kit().h * 18.0;
                self.tone(&waves::SAW, 0.18 * v, 0.2, f.max(90.0) * k, f.max(90.0) * 1.5, pan);
            }
            Cue::Wind(p, kind) => {
                let (v, pan) = Sound::heard(&e, p);
                let f = if kind.boss() { 90.0 } else { 260.0 };
                self.tone(&waves::TRIANGLE, 0.16 * v, 0.3, f * k, f * 1.7, pan);
            }
            Cue::Roar(p, _) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::SAW, 0.4 * v.max(0.35), 1.2, 84.0 * k, 46.0, pan);
                self.hiss(0.3, 1.0, 500.0, 160.0, pan);
            }
            Cue::Slam(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.4 * v, 0.35, 1500.0, 110.0, pan);
                self.tone(&waves::SINE, 0.5 * v, 0.3, 95.0, 27.0, pan);
            }
            Cue::Fizz(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.13 * v, 0.1, 3200.0 * k, 1200.0, pan);
            }
            Cue::Tier(_) => {
                for (i, n) in [12.0, 15.0, 19.0, 24.0].into_iter().enumerate() {
                    self.late.push((20 + i as u32 * 6, ROOT + 36.0 + n, 0.2));
                }
            }
            Cue::Coin => {
                let n = self.rng.pick(&[0.0, 7.0, 12.0]);
                self.bell(ROOT + 48.0 + n, 0.09, 0.0);
            }
            Cue::Swap => self.tone(&waves::SQUARE, 0.09, 0.06, 360.0 * k, 520.0, 0.0),
            Cue::Arc(p, _) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::SAW, 0.14 * v, 0.1, 1900.0 * k, 500.0, pan);
                self.hiss(0.13 * v, 0.08, 7000.0, 3000.0, pan);
            }
            Cue::Burst(p, ..) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.26 * v, 0.3, 3400.0 * k, 500.0, pan);
                self.tone(&waves::TRIANGLE, 0.14 * v, 0.2, 700.0 * k, 240.0, pan);
            }
            Cue::Slash(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.18 * v, 0.1, 6200.0 * k, 1800.0, pan);
            }
            Cue::Ghost(..) => self.tone(&waves::SINE, 0.08, 0.14, 620.0 * k, 380.0, 0.0),
            Cue::Tear(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.3 * v, 0.2, 1500.0 * k, 260.0, pan);
                self.tone(&waves::SINE, 0.22 * v, 0.14, 130.0, 60.0, pan);
            }
            Cue::Died => {
                self.hush = 300;
                for (i, n) in [12.0, 10.0, 8.0, 3.0, 1.0, 0.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 14, ROOT + 12.0 + n, 0.3));
                }
            }
            Cue::Unsealed => self.hiss(0.4, 1.4, 300.0, 3200.0, 0.0),
            Cue::Hiss(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(v * 0.3, 0.5, 5200.0 * k, 3800.0, pan);
            }
            Cue::Say(_) => {}
            Cue::Bolt(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.2 + v * 0.5, 0.12, 9000.0, 3000.0, pan);
                self.hiss(0.3 + v * 0.4, 2.2, 420.0, 90.0, pan * 0.5);
            }
            Cue::Talk(who, p) => {
                // Each has a voice, of a few notes.
                let (v, pan) = Sound::heard(&e, p);
                let low = [330.0, 170.0, 390.0, 210.0, 560.0][who % 5];
                for i in 0..4 {
                    let f = low * self.rng.between(0.85, 1.2);
                    self.late.push((i * 5, 69.0 + 12.0 * (f / 440.0f32).log2(), 0.1 * v));
                }
                self.tone(&waves::TRIANGLE, 0.16 * v, 0.12, low, low * 0.85, pan);
            }
            Cue::Hammer(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.16 * v, 0.05, 2600.0 * k, 700.0, pan);
                self.tone(&waves::SINE, 0.2 * v, 0.09, 420.0 * k, 260.0, pan);
            }
            Cue::Paid => {
                for (i, n) in [0.0, 4.0, 7.0, 12.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 6, ROOT + 36.0 + n, 0.18));
                }
            }
            Cue::Stone => {
                self.bell(62.0, 0.2, -0.2);
                self.late.push((7, 69.0, 0.18));
                self.late.push((15, 74.0, 0.16));
            }
            Cue::Not => self.tone(&waves::SQUARE, 0.08, 0.12, 130.0, 110.0, 0.0),
        }
    }

    pub fn menu(&mut self, high: bool) {
        self.tone(&waves::TRIANGLE, 0.14, 0.08, if high { 880.0 } else { 590.0 }, if high { 1180.0 } else { 600.0 }, 0.0);
    }

    /// The tune, a tick of it. `heat` is how much is going on, 0 to 1.
    pub fn tick(&mut self, depth: u32, heat: f32, boss: bool) {
        self.tick += 1;
        self.said = 0;
        let mut now = Vec::new();
        self.late.retain_mut(|l| {
            if l.0 == 0 {
                now.push((l.1, l.2));
                return false;
            }
            l.0 -= 1;
            true
        });
        for (n, v) in now {
            self.bell(n, v, 0.0);
        }
        self.hush = self.hush.saturating_sub(1);
        if !self.music || self.hush > 0 {
            if self.was {
                (0..4).for_each(snd::off);
                self.was = false;
            }
            return;
        }
        if !self.was {
            self.was = true;
            self.setup();
        }
        self.heat += (heat - self.heat) * if heat > self.heat { 0.02 } else { 0.004 };
        let k = self.heat;
        if self.tick % if boss { 6 } else { 7 } != 0 {
            return;
        }
        self.step += 1;
        let s = self.step;
        let up = (depth as f32 * 5.0) % 7.0 - 3.0;
        let bar = BARS[(s / 32 % 8) as usize];
        let note = |d: usize| ROOT + up + SCALE[d % 7] + (d / 7) as f32 * 12.0;
        let b = s % 16;
        let h = hash(s as i32 % 64, (s / 128) as i32, depth as i32);
        // A drone, which becomes a bass that runs.
        if k < 0.2 {
            if s % 32 == 0 {
                snd::vol(0, 0.13);
                snd::note_for(0, note(bar) - 12.0, 3.0);
            }
        } else if matches!(b, 0 | 3 | 6 | 8 | 11 | 14) || k > 0.7 && b % 2 == 0 {
            snd::vol(0, 0.13 + k * 0.08);
            snd::note_for(0, note(bar) + if b == 6 || b == 14 { 12.0 } else { 0.0 }, 0.12);
        }
        // Drops, which become an arpeggio.
        if k < 0.2 && s % 4 == 0 && h % 5 == 0 || k >= 0.2 && (s % 2 == 0 || k > 0.6) {
            let d = if k < 0.2 { [4, 7, 9, 11][(h >> 6) as usize % 4] } else { [0, 2, 4, 7, 5, 4, 2, 1][(s / 2 % 8) as usize] };
            snd::vol(1, 0.06 + k * 0.04 + (h & 3) as f32 * 0.008);
            snd::pan(1, if h & 16 == 0 { -0.4 } else { 0.4 });
            snd::note_for(1, note(bar + d) + 24.0, 0.09);
        }
        if s % 16 == 0 && h % 3 != 0 {
            let d = bar + [0, 4, 2, 1, 7, 5][(h >> 4) as usize % 6];
            snd::vol(2, 0.08);
            snd::note_for(2, note(d) + 24.0, 0.8);
        }
        if k < 0.2 {
            return;
        }
        let kick = b == 0 || b == 8 || k > 0.5 && (b == 10 || b == 3);
        let snare = b == 4 || b == 12 || boss && b == 15;
        let hat = s % 2 == 0 && k > 0.4;
        if kick || snare || hat {
            let v = 0.6 + k * 0.5;
            snd::vol(3, v * if kick { 0.28 } else if snare { 0.15 } else { 0.05 });
            snd::filter(3, if kick { snd::LOWPASS } else if snare { snd::BANDPASS } else { snd::HIGHPASS }, if kick { 260.0 } else if snare { 1800.0 } else { 7000.0 }, 0.2);
            let (a, z) = if kick { (1400.0, 180.0) } else if snare { (6000.0, 2500.0) } else { (12_000.0, 9000.0) };
            snd::slide(3, a, z, 0.08);
            snd::on_for(3, if snare { 0.08 } else { 0.04 });
        }
    }

    fn setup(&mut self) {
        for c in 0..4 {
            snd::reset(c);
        }
        snd::wave(0, &waves::SAW);
        snd::env(0, 0.004, 0.16, 0.25, 0.06);
        snd::filter(0, snd::LOWPASS, 480.0, 0.35);
        snd::wave(1, &waves::PULSE25);
        snd::env(1, 0.002, 0.12, 0.0, 0.08);
        snd::filter(1, snd::LOWPASS, 2400.0, 0.1);
        snd::send(1, 0.45);
        snd::wave(2, &waves::TRIANGLE);
        snd::env(2, 0.02, 0.5, 0.4, 0.3);
        snd::send(2, 0.5);
        snd::noise(3, false);
        snd::env(3, 0.001, 0.08, 0.0, 0.03);
        self.step = 127;
    }
}
