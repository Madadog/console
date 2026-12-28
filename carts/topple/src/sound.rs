//! Sounds and music. Channels 0 to 3 are the music, 4 to 7 whatever happens.
//!
//! The tune has the tower's strain in it: the harder its worst layer is
//! pressed, the faster and the thicker it gets.

use crate::legs::Move;
use crate::maths::*;
use crate::run::*;
use crate::site::Stir;
use crate::stuff::*;
use amigo_sdk::snd::{self, waves};

pub struct Sound {
    next: i32,
    tick: u32,
    step: u32,
    strain: f32,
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

/// Dorian, on D.
const SCALE: [f32; 7] = [0.0, 2.0, 3.0, 5.0, 7.0, 9.0, 10.0];
const ROOT: f32 = 38.0;
const BARS: [usize; 8] = [0, 0, 5, 3, 0, 0, 6, 4];

impl Sound {
    pub fn new() -> Sound {
        snd::reset(-1);
        snd::echo(0.27, 0.36, 3000.0, 0.1, 0.5);
        Sound { next: 0, tick: 0, step: 0, strain: 0.0, rng: Rng::new(3), music: true, was: false, hush: 0, late: Vec::new(), said: 0 }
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
        ((1.0 - to.len() / 48.0).max(0.0).powi(2), (to.unit().dot(e.side) * 0.7).clamp(-0.8, 0.8))
    }

    pub fn cue(&mut self, r: &Run, c: &Cue) {
        let e = Ear { at: r.eye(), side: V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0) };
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
                    let v = v * (0.16 + (n as f32 * 0.02).min(0.25));
                    match m {
                        GLASS | LAMP => self.tone(&waves::TRIANGLE, v, 0.2, 2900.0 * k, 1700.0, pan),
                        PLANK | BEAM | CRATE | SHELF | LOG | PROP | POWDER => {
                            self.hiss(v, 0.09, 1700.0 * k, 600.0, pan);
                            self.tone(&waves::SQUARE, v * 0.4, 0.05, 240.0 * k, 110.0, pan);
                        }
                        IRON | GOLD => self.tone(&waves::PULSE12, v * 0.6, 0.25, 780.0 * k, 740.0, pan),
                        _ => self.hiss(v, 0.2, 1900.0 * k, 350.0, pan),
                    }
                }
                Stir::Thud(p, m, speed) => {
                    let (v, pan) = Sound::heard(&e, p);
                    let n = (m.cbrt() * speed * 0.012).min(1.0);
                    self.tone(&waves::SINE, v * n * 0.8, 0.25 + n * 0.5, 130.0 - n * 60.0, 28.0, pan);
                    self.hiss(v * n * 0.5, 0.2 + n * 0.5, 1100.0, 160.0, pan);
                }
                Stir::Blast(p, _) => {
                    let (v, pan) = Sound::heard(&e, p);
                    self.hiss(0.65 * v, 0.9, 1700.0, 110.0, pan);
                    self.tone(&waves::SINE, 0.55 * v, 0.6, 115.0, 26.0, pan);
                }
                Stir::Creak(p) if self.rng.chance(0.35) => {
                    let (v, pan) = Sound::heard(&e, p);
                    let f = self.rng.between(70.0, 160.0);
                    let to = f * self.rng.between(0.7, 1.35);
                    self.tone(&waves::SAW, 0.12 * v.max(0.3), 0.35, f, to, pan);
                }
                Stir::Loose(p, n) if n > 40 => {
                    let (v, pan) = Sound::heard(&e, p);
                    self.hiss((0.2 + n as f32 * 0.0003).min(0.6) * v.max(0.25), 1.2, 700.0, 90.0, pan);
                }
                Stir::Gave(_) => {
                    self.hiss(0.6, 1.8, 1400.0, 60.0, 0.0);
                    self.tone(&waves::SAW, 0.3, 1.2, 70.0, 24.0, 0.0);
                }
                Stir::Catch(p) if self.rng.chance(0.3) => {
                    let (v, pan) = Sound::heard(&e, p);
                    self.hiss(0.14 * v, 0.3, 3000.0, 6000.0, pan);
                }
                _ => {}
            },
            Cue::Did(m) => match m {
                Move::Jump => self.tone(&waves::SINE, 0.09, 0.1, 190.0, 330.0, 0.0),
                Move::WallJump => {
                    self.tone(&waves::SINE, 0.12, 0.12, 240.0, 480.0, 0.0);
                    self.hiss(0.1, 0.06, 1500.0, 700.0, 0.0);
                }
                Move::WallRun => self.hiss(0.12, 0.2, 1200.0, 2200.0, 0.0),
                Move::Climb => self.hiss(0.09, 0.16, 900.0, 500.0, 0.0),
                Move::Slide => self.hiss(0.16, 0.45, 2600.0, 900.0, 0.0),
                Move::Land(v) => {
                    self.hiss((v * 0.016).min(0.35), 0.1, 900.0, 220.0, 0.0);
                    self.tone(&waves::SINE, (v * 0.014).min(0.35), 0.12, 120.0, 50.0, 0.0);
                }
                Move::Roll => self.hiss(0.2, 0.3, 1200.0, 500.0, 0.0),
                Move::Hook(p) => {
                    let (v, pan) = Sound::heard(&e, p);
                    self.hiss(0.16, 0.12, 5000.0, 2500.0, 0.0);
                    self.tone(&waves::PULSE12, 0.16 * v.max(0.4), 0.1, 1400.0 * k, 1300.0, pan);
                }
                Move::Miss => self.hiss(0.1, 0.12, 4000.0, 1500.0, 0.0),
                Move::Glide => self.hiss(0.08, 0.3, 900.0, 1600.0, 0.0),
                Move::Step => self.hiss(0.06, 0.05, 1000.0 * k, 400.0, 0.0),
            },
            Cue::Swing => self.hiss(0.15, 0.13, 3400.0 * k, 900.0, 0.1),
            Cue::Hit(p, foe) => {
                let (_, pan) = Sound::heard(&e, p);
                if foe {
                    self.tone(&waves::SQUARE, 0.2, 0.1, 300.0 * k, 70.0, pan);
                } else {
                    self.tone(&waves::TRIANGLE, 0.2, 0.08, 420.0 * k, 150.0, pan);
                }
                self.hiss(0.18, 0.07, 2400.0, 700.0, pan);
            }
            Cue::Slain(p, _) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::SAW, 0.18 * v, 0.3, 420.0 * k, 60.0, pan);
            }
            Cue::Hurt(_) => {
                self.tone(&waves::SAW, 0.24, 0.18, 200.0 * k, 80.0, 0.0);
                self.hiss(0.2, 0.1, 1600.0, 400.0, 0.0);
            }
            Cue::Died => {
                self.hush = 300;
                for (i, n) in [12.0, 10.0, 7.0, 3.0, 0.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 14, ROOT + 12.0 + n, 0.3));
                }
            }
            Cue::Won => {
                self.hush = 420;
                for (i, n) in [0.0, 3.0, 7.0, 12.0, 14.0, 19.0, 24.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 9, ROOT + 24.0 + n, 0.28));
                }
            }
            Cue::Got(..) => {
                for (i, n) in [0.0, 7.0, 12.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 6, ROOT + 36.0 + n, 0.22));
                }
            }
            Cue::Snort(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.35 * v, 0.35, 700.0, 1600.0, pan);
                self.tone(&waves::SAW, 0.25 * v, 0.4, 90.0, 130.0, pan);
            }
            Cue::Bite(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::PULSE25, 0.16 * v, 0.08, 700.0 * k, 300.0, pan);
            }
            Cue::Gnaw(p) if self.rng.chance(0.5) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.12 * v, 0.05, 2600.0 * k, 1400.0, pan);
            }
            Cue::Fuse(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.24 * v, 0.4, 5000.0, 10_000.0, pan);
            }
            Cue::Crash(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.4 * v, 0.4, 2000.0, 200.0, pan);
            }
            Cue::Throw(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.hiss(0.18 * v, 0.2, 1500.0, 3200.0, pan);
            }
            Cue::Roar(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::SAW, 0.4 * v.max(0.35), 1.2, 84.0, 46.0, pan);
                self.hiss(0.3, 1.0, 500.0, 160.0, pan);
            }
            Cue::Stomp(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::SINE, 0.4 * v.max(0.12), 0.25, 70.0, 30.0, pan);
            }
            Cue::Heave(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::SAW, 0.25 * v.max(0.2), 0.9, 50.0, 105.0, pan);
            }
            Cue::Slam(p) => {
                let (v, pan) = Sound::heard(&e, p);
                let v = v.max(0.3);
                self.hiss(0.55 * v, 0.7, 1500.0, 110.0, pan);
                self.tone(&waves::SINE, 0.6 * v, 0.5, 95.0, 27.0, pan);
            }
            Cue::Clang(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::PULSE12, 0.2 * v.max(0.2), 0.5, 240.0 * k, 200.0, pan);
            }
            Cue::Felled(_) => {
                self.hiss(0.6, 1.6, 900.0, 70.0, 0.0);
                self.tone(&waves::SAW, 0.4, 1.5, 90.0, 22.0, 0.0);
            }
            Cue::Whistle(p) => {
                let (v, pan) = Sound::heard(&e, p);
                self.tone(&waves::SINE, 0.16 * v.max(0.35), 2.0, 2300.0, 500.0, pan);
            }
            Cue::Quake => self.hiss(0.5, 3.2, 170.0, 90.0, 0.0),
            Cue::Propped(p) => {
                let (_, pan) = Sound::heard(&e, p);
                self.tone(&waves::TRIANGLE, 0.25, 0.1, 260.0, 520.0, pan);
                self.hiss(0.2, 0.08, 1500.0, 700.0, pan);
            }
            Cue::Pound(_) => {
                self.tone(&waves::SINE, 0.5, 0.35, 140.0, 30.0, 0.0);
                self.hiss(0.35, 0.25, 1600.0, 250.0, 0.0);
            }
            Cue::None => self.tone(&waves::SQUARE, 0.08, 0.12, 130.0, 110.0, 0.0),
            _ => {}
        }
    }

    pub fn menu(&mut self, high: bool) {
        self.tone(&waves::TRIANGLE, 0.14, 0.08, if high { 880.0 } else { 590.0 }, if high { 1180.0 } else { 600.0 }, 0.0);
    }

    /// The tune, a tick of it. `strain` is that of the tower, 0 to 1 and up.
    pub fn tick(&mut self, n: usize, strain: f32) {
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
        self.strain += (strain.min(1.2) - self.strain) * 0.01;
        let k = ((self.strain - 0.45) * 2.0).clamp(0.0, 1.0);
        let beat = 8 - (k * 2.4) as u32;
        if self.tick % beat != 0 {
            return;
        }
        self.step += 1;
        let s = self.step;
        let up = (n as f32 * 5.0) % 7.0 - 3.0;
        let bar = BARS[(s / 16 % 8) as usize];
        let note = |d: usize| ROOT + up + SCALE[d % 7] + (d / 7) as f32 * 12.0;
        // A bass that pushes.
        let b = s % 16;
        if matches!(b, 0 | 3 | 6 | 8 | 11 | 14) || k > 0.5 && b % 2 == 0 {
            snd::vol(0, 0.2 + k * 0.07);
            snd::note_for(0, note(bar) + if b == 6 || b == 14 { 12.0 } else { 0.0 }, 0.12);
        }
        // Broken chords above, with holes that fill up.
        let h = hash(s as i32 % 32, (s / 64) as i32, n as i32);
        if s % 2 == 0 || k > 0.35 {
            let d = bar + [0, 2, 4, 7, 9, 7, 4, 2][(s / if k > 0.35 { 1 } else { 2 } % 8) as usize];
            snd::vol(1, 0.07 + k * 0.05 + (h & 3) as f32 * 0.008);
            snd::pan(1, if s % 4 < 2 { -0.35 } else { 0.35 });
            snd::note_for(1, note(d) + 24.0, 0.09);
        }
        // A slow tune over that.
        if s % 8 == 0 && h % 3 != 0 {
            let d = bar + [0, 4, 2, 6, 7, 4][(h >> 4) as usize % 6];
            snd::vol(2, 0.1);
            snd::note_for(2, note(d) + 24.0, 0.5);
        }
        let kick = b == 0 || b == 8 || k > 0.3 && b == 10;
        let snare = b == 4 || b == 12;
        let hat = s % 2 == 0 || k > 0.6;
        if kick || snare || hat {
            snd::vol(3, if kick { 0.3 } else if snare { 0.16 } else { 0.05 });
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
