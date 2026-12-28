//! Sounds and music. Channels 0 to 3 are the music, 4 to 7 whatever happens.
//!
//! The dungeon keeps the seven notes of a scale, one to a floor. The tune has
//! only those that were won so far, so it begins on one note, and the whole
//! scale is not heard until the last guardian has fallen.

use crate::gen::CHIMES;
use crate::hero::Song;
use crate::items;
use crate::maths::*;
use crate::run::*;
use crate::stuff::*;
use crate::themes::*;
use amigo_sdk::snd::{self, waves};

/// Steps of the scale, in semitones: do re mi fa sol la ti, and do again.
pub const SCALE: [f32; 8] = [0.0, 2.0, 4.0, 5.0, 7.0, 9.0, 11.0, 12.0];

pub struct Sound {
    next: i32,
    tick: u32,
    step: u32,
    busy: f32,
    rng: Rng,
    pub music: bool,
    was: bool,
    /// Ticks left of a fanfare, which hushes the tune.
    hush: u32,
    late: Vec<(u32, f32, f32)>,
}

struct Ear {
    at: V3,
    side: V3,
}

impl Sound {
    pub fn new() -> Sound {
        snd::reset(-1);
        snd::echo(0.31, 0.42, 2600.0, 0.15, 0.6);
        Sound { next: 0, tick: 0, step: 0, busy: 0.0, rng: Rng::new(3), music: true, was: false, hush: 0, late: Vec::new() }
    }

    /// The next channel for a sound: one that is quiet, or the oldest.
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

    /// A hiss: how loud, how long, from which pitch down to which.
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
        snd::env(c, 0.002, 1.6, 0.0, 0.4);
        snd::vol(c, vol);
        snd::pan(c, pan);
        snd::shape(c, 0.25);
        snd::send(c, 0.5);
        snd::lfo(c, 0, snd::SINE, snd::note_hz(midi) * 2.76, 0.0);
        snd::patch(c, snd::LFO_A.times(snd::ENV), snd::TO_PHASE, 0.16);
        snd::note_for(c, midi, 1.6);
    }

    /// How loud something is from here, and on which side.
    fn heard(e: &Ear, p: V3) -> (f32, f32) {
        let to = p - e.at;
        let d = to.len();
        ((1.0 - d / 90.0).max(0.0).powi(2), (to.unit().dot(e.side) * 0.7).clamp(-0.8, 0.8))
    }

    pub fn cue(&mut self, r: &Run, c: &Cue) {
        let e = Ear { at: r.eye(), side: V3::looking(r.yaw + std::f32::consts::FRAC_PI_2, 0.0) };
        let root = r.theme().midi;
        let k = self.rng.between(0.92, 1.08);
        match c {
            Cue::Swing(items::Kind::Bow) => self.hiss(0.16, 0.08, 9000.0 * k, 3000.0, 0.1),
            Cue::Swing(items::Kind::Fork) => {
                let n = SCALE[self.rng.int(0, r.n as i32 + 1) as usize];
                self.bell(root + 24.0 + n, 0.16, 0.1);
            }
            Cue::Swing(items::Kind::Maul) => self.hiss(0.2, 0.24, 2600.0 * k, 700.0, 0.1),
            Cue::Swing(_) => self.hiss(0.17, 0.13, 6000.0 * k, 1800.0, 0.1),
            Cue::Shoot(p, s) if !matches!(s, ShotKind::Tone) => {
                let (v, pan) = Sound::heard(&e, *p);
                match s {
                    ShotKind::Ember => self.hiss(0.3 * v, 0.35, 4000.0, 900.0, pan),
                    ShotKind::Frost => self.tone(&waves::TRIANGLE, 0.2 * v, 0.3, 1900.0 * k, 700.0, pan),
                    ShotKind::Arrow => self.hiss(0.2 * v, 0.1, 9000.0 * k, 4000.0, pan),
                    _ => self.tone(&waves::PULSE25, 0.12 * v, 0.2, 700.0 * k, 280.0, pan),
                }
            }
            Cue::Struck(p, much, twice) if *much >= 1.0 => {
                let (v, pan) = Sound::heard(&e, *p);
                self.tone(&waves::SQUARE, 0.17 * v, 0.09, if *twice { 520.0 } else { 260.0 } * k, 70.0, pan);
            }
            Cue::Slain(p, _, _) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.hiss(0.3 * v, 0.3, 3400.0 * k, 500.0, pan);
                self.tone(&waves::SAW, 0.12 * v, 0.3, 300.0 * k, 50.0, pan);
            }
            Cue::Broke(p, m, n) => {
                let (v, pan) = Sound::heard(&e, *p);
                let v = v * (0.12 + (*n as f32 * 0.012).min(0.2));
                match *m {
                    ICE | CRYSTAL | LAMP => self.tone(&waves::TRIANGLE, v, 0.2, 2600.0 * k, 1500.0, pan),
                    WOOD | FUNGUS | KEG => self.hiss(v, 0.09, 1500.0 * k, 600.0, pan),
                    IRON => self.tone(&waves::PULSE12, v * 0.6, 0.25, 780.0 * k, 740.0, pan),
                    _ => self.hiss(v, 0.16, 2100.0 * k, 500.0, pan),
                }
            }
            Cue::Blast(p, _) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.hiss(0.6 * v, 0.8, 1600.0, 120.0, pan);
                self.tone(&waves::SINE, 0.5 * v, 0.5, 110.0, 28.0, pan);
            }
            Cue::Thud(p, n) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.tone(&waves::SINE, (0.3 + 0.1 * n) * v, 0.35, 120.0, 32.0, pan);
                self.hiss(0.2 * v, 0.2, 900.0, 200.0, pan);
            }
            Cue::Knock(p, m, n) => {
                let (v, pan) = Sound::heard(&e, *p);
                let v = v * n * 0.5;
                if *m == IRON {
                    let up = self.rng.f() * 3.0;
                    self.bell(43.0 + up, v, pan);
                } else {
                    self.tone(&waves::SINE, v, 0.2, 150.0 * k, 45.0, pan);
                    self.hiss(v * 0.6, 0.15, 1400.0 * k, 300.0, pan);
                }
            }
            Cue::Sang(s, _) => {
                // Each song has the note of its place in the scale.
                let n = SCALE[*s as usize];
                self.bell(root + 12.0 + n, 0.28, -0.1);
                match s {
                    Song::Shove => self.hiss(0.35, 0.3, 1800.0, 300.0, 0.0),
                    Song::Octave => {
                        for (i, n) in SCALE.iter().enumerate() {
                            self.late.push((i as u32 * 4, root + 12.0 + n, 0.3));
                        }
                    }
                    _ => {}
                }
            }
            Cue::NoBreath | Cue::Poor => self.tone(&waves::SQUARE, 0.08, 0.12, 130.0, 110.0, 0.0),
            Cue::Hurt(_) => {
                self.tone(&waves::SAW, 0.25, 0.18, 190.0 * k, 80.0, 0.0);
                self.hiss(0.2, 0.1, 1600.0, 400.0, 0.0);
            }
            Cue::Died => {
                self.hush = 240;
                for (i, n) in [12.0, 11.0, 7.0, 3.0, 0.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 16, root + n, 0.3));
                }
            }
            Cue::Level(_) => {
                for (i, n) in [0.0, 4.0, 7.0, 12.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 6, root + 24.0 + n, 0.22));
                }
            }
            Cue::Got(Loot::Coin(_)) => self.tone(&waves::SQUARE, 0.07, 0.09, 1250.0 * k, 1700.0, 0.0),
            Cue::Got(Loot::Gear(_)) | Cue::Bought => {
                self.bell(root + 24.0, 0.18, 0.0);
                self.late.push((6, root + 31.0, 0.18));
            }
            Cue::Got(_) => self.tone(&waves::TRIANGLE, 0.16, 0.14, 600.0, 1000.0, 0.0),
            Cue::Drank => self.tone(&waves::SINE, 0.25, 0.3, 300.0, 620.0, 0.0),
            Cue::Chime(_, p) => {
                let (_, pan) = Sound::heard(&e, *p);
                let i = CHIMES - r.chimes_left();
                self.bell(root + 12.0 + [0.0, 0.0, 7.0, 12.0][i.min(3)], 0.42, pan);
                self.late.push((14, root + 24.0, 0.2));
            }
            Cue::Gate => {
                self.late.push((40, root - 12.0, 0.45));
                self.late.push((52, root, 0.35));
                self.hiss(0.3, 0.9, 700.0, 200.0, 0.0);
            }
            Cue::Alert(p, _) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.tone(&waves::PULSE12, 0.09 * v, 0.14, 420.0 * k, 610.0 * k, pan);
            }
            Cue::Roar(p, _) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.tone(&waves::SAW, 0.3 * v, 0.7, 98.0, 58.0, pan);
                self.bell(root - 12.0, 0.4 * v, pan);
            }
            Cue::Swipe(p) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.hiss(0.16 * v, 0.14, 3800.0 * k, 1200.0, pan);
            }
            Cue::Fuse(p) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.hiss(0.22 * v, 0.6, 5000.0, 10_000.0, pan);
            }
            Cue::Sing(p) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.bell(root + 18.0, 0.22 * v, pan);
            }
            Cue::Hop(p) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.tone(&waves::SINE, 0.12 * v, 0.16, 160.0 * k, 330.0, pan);
            }
            Cue::Splash(p) | Cue::Sizzle(p) if self.rng.chance(0.4) => {
                let (v, pan) = Sound::heard(&e, *p);
                self.hiss(0.1 * v, 0.25, 7000.0, 3000.0, pan);
            }
            Cue::Step => self.hiss(0.045, 0.05, 900.0 * k, 400.0, 0.0),
            Cue::Jump => self.tone(&waves::SINE, 0.08, 0.1, 180.0, 300.0, 0.0),
            Cue::Land(v) => self.hiss((v * 0.005).min(0.25), 0.1, 800.0, 200.0, 0.0),
            Cue::Dodge => self.hiss(0.14, 0.2, 2500.0, 900.0, 0.0),
            Cue::Opened(_) | Cue::Prayed => {
                for (i, n) in [0.0, 7.0, 12.0].into_iter().enumerate() {
                    self.late.push((i as u32 * 7, root + 24.0 + n, 0.2));
                }
            }
            Cue::Won(n) => {
                // The scale, as far as it is known now.
                self.hush = 300;
                for i in 0..=(*n + 1).min(7) {
                    self.late.push((40 + i as u32 * 12, 60.0 + SCALE[i.min(if *n == 6 { 7 } else { *n })], 0.34));
                }
            }
            _ => {}
        }
    }

    pub fn menu(&mut self, high: bool) {
        self.tone(&waves::TRIANGLE, 0.14, 0.08, if high { 880.0 } else { 590.0 }, if high { 1180.0 } else { 600.0 }, 0.0);
    }

    /// The tune, a tick of it. `floor` is where the player is, and `fight` how
    /// much is going on, 0 to 1.
    pub fn tick(&mut self, floor: usize, fight: f32, hurry: bool) {
        self.tick += 1;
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
        self.busy += (fight - self.busy) * 0.01;
        let beat = if hurry { 9 } else { 13 - (self.busy * 3.0) as u32 };
        if self.tick % beat != 0 {
            return;
        }
        self.step += 1;
        let t = &THEMES[floor];
        let s = self.step;
        let known = floor + 1;
        let bar = s / 16;
        // The drone: the floor's own note, with its fifth above now and then.
        if s % 32 == 0 {
            snd::note(0, t.midi - if bar % 4 == 3 { 5.0 } else { 0.0 });
        }
        // The bass walks among the notes that are known.
        let pulse = if hurry { 2 } else { 4 };
        if s % pulse == 0 && (self.busy > 0.12 || s % 16 == 0 || hurry) {
            let h = hash((s / pulse % 8) as i32, (bar / 2) as i32, floor as i32);
            let n = if s % 16 == 0 { 0.0 } else { SCALE[h as usize % known] };
            snd::vol(1, 0.12 + self.busy * 0.12);
            snd::note_for(1, 36.0 + n + if h >> 9 & 3 == 0 { 12.0 } else { 0.0 }, 0.16);
        }
        // The tune: the same few bars come round again.
        let h = hash((s % 16) as i32, (bar % 4 / 2) as i32 + (bar / 8 % 3) as i32 * 7, floor as i32 + 11);
        let rare = if self.busy > 0.3 { 2 } else { 3 };
        if h % rare == 0 && s % 2 == 0 {
            let n = SCALE[(h >> 5) as usize % known];
            let up = [0.0, 12.0, 12.0, 24.0][(h >> 11) as usize & 3];
            snd::vol(2, 0.09 + (h >> 16 & 7) as f32 * 0.008);
            snd::pan(2, ((h >> 20 & 15) as f32 / 15.0 - 0.5) * 0.8);
            snd::note_for(2, 60.0 + n + up, 0.3);
        }
        // A drum, when it gets busy.
        if self.busy > 0.2 || hurry {
            let kick = s % 8 == 0 || s % 16 == 10;
            let hat = s % 4 == 2;
            if kick || hat {
                snd::vol(3, (if kick { 0.22 } else { 0.07 }) * (0.5 + self.busy * 0.6).min(1.0));
                snd::filter(3, if kick { snd::LOWPASS } else { snd::HIGHPASS }, if kick { 300.0 } else { 6000.0 }, 0.2);
                snd::slide(3, if kick { 1500.0 } else { 12_000.0 }, if kick { 200.0 } else { 9000.0 }, 0.08);
                snd::on_for(3, 0.05);
            }
        }
    }

    fn setup(&mut self) {
        for c in 0..4 {
            snd::reset(c);
        }
        snd::wave(0, &waves::TRIANGLE);
        snd::env(0, 1.4, 1.0, 0.7, 2.5);
        snd::vol(0, 0.13);
        snd::filter(0, snd::LOWPASS, 700.0, 0.1);
        snd::lfo(0, 0, snd::SINE, 0.13, -1.0);
        snd::patch(0, snd::LFO_A, snd::TO_CUTOFF, 0.7);
        snd::send(0, 0.4);
        snd::wave(1, &waves::PULSE25);
        snd::env(1, 0.004, 0.2, 0.3, 0.12);
        snd::filter(1, snd::LOWPASS, 520.0, 0.3);
        snd::wave(2, &waves::SINE);
        snd::env(2, 0.003, 0.9, 0.0, 0.5);
        snd::shape(2, 0.3);
        snd::send(2, 0.6);
        snd::noise(3, false);
        snd::env(3, 0.001, 0.08, 0.0, 0.03);
        self.step = 31;
    }
}
