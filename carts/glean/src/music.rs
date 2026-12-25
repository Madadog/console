//! Plays the score on channels 4 to 7, under the effects on 0 to 3. It is
//! told each frame which theme and mood the game is in, and changes over on
//! the beat.

use crate::score::{self, Mood, ARP, BASS, DRUM, HAT, KICK, LEAD, LOOP, PARTS, THEMES};
use lumen_sdk::snd::{self, waves};

/// The first of its channels: one for each part, in the score's order.
const CH: i32 = 4;
const FRAME: f32 = 1.0 / 60.0;

/// How a part sounds: its wave, the low-pass over it, its envelope and level.
struct Voice {
    wave: &'static [i8; 32],
    cutoff: f32,
    env: (f32, f32, f32, f32),
    vol: f32,
    send: f32,
}

const fn voice(wave: &'static [i8; 32], cutoff: f32, env: (f32, f32, f32, f32), vol: f32, send: f32) -> Voice {
    Voice { wave, cutoff, env, vol, send }
}

/// The bass, arpeggio and lead of each act.
const BANDS: [[Voice; 3]; 4] = [
    // Reeds and wood.
    [
        voice(&waves::TRIANGLE, 900.0, (0.006, 0.3, 0.6, 0.12), 0.42, 0.0),
        voice(&waves::PULSE25, 2200.0, (0.002, 0.16, 0.12, 0.1), 0.11, 0.35),
        voice(&waves::SQUARE, 2600.0, (0.02, 0.2, 0.7, 0.12), 0.11, 0.3),
    ],
    // Iron and coal.
    [
        voice(&waves::SAW, 520.0, (0.003, 0.18, 0.5, 0.06), 0.34, 0.0),
        voice(&waves::SQUARE, 1300.0, (0.001, 0.09, 0.05, 0.05), 0.12, 0.2),
        voice(&waves::SAW, 2100.0, (0.008, 0.2, 0.65, 0.08), 0.13, 0.25),
    ],
    // Glass and draughts.
    [
        voice(&waves::SINE, 1200.0, (0.02, 0.5, 0.7, 0.3), 0.46, 0.1),
        voice(&waves::TRIANGLE, 3000.0, (0.002, 0.3, 0.1, 0.25), 0.19, 0.55),
        voice(&waves::PULSE12, 2400.0, (0.04, 0.3, 0.6, 0.25), 0.12, 0.5),
    ],
    // Deep water.
    [
        voice(&waves::TRIANGLE, 600.0, (0.03, 0.4, 0.7, 0.2), 0.44, 0.1),
        voice(&waves::SINE, 3600.0, (0.004, 0.24, 0.2, 0.3), 0.2, 0.6),
        voice(&waves::TRIANGLE, 2600.0, (0.05, 0.3, 0.75, 0.25), 0.2, 0.5),
    ],
];

pub struct Music {
    /// Turned off by the player.
    pub off: bool,
    /// What is playing: a theme and its mood.
    now: Option<(usize, Mood)>,
    step: usize,
    /// Steps until the next one.
    wait: f32,
    /// 1 when the sound is open, less behind a menu.
    open: f32,
}

impl Default for Music {
    fn default() -> Music {
        Music { off: false, now: None, step: 0, wait: 0.0, open: 1.0 }
    }
}

impl Music {
    /// One frame. `want` is the theme and mood to play, or nothing; `behind`
    /// is whether a menu stands in front of the game.
    pub fn tick(&mut self, want: Option<(usize, Mood)>, behind: bool) {
        let want = want.filter(|_| !self.off);
        let Some((theme, mood)) = want else {
            if self.now.take().is_some() {
                (0..PARTS as i32).for_each(|k| snd::off(CH + k));
            }
            return;
        };
        match self.now {
            Some((t, _)) if t == theme => {}
            _ => self.start(theme, mood),
        }
        let to = if behind { 0.28 } else { 1.0 };
        if (self.open - to).abs() > 0.01 {
            self.open += (to - self.open) * 0.12;
            for (k, v) in BANDS[theme].iter().enumerate() {
                snd::filter(CH + k as i32, snd::LOWPASS, v.cutoff * self.open, 0.15);
            }
        }
        self.wait -= FRAME * THEMES[theme].steps_per_second();
        while self.wait <= 0.0 {
            self.wait += 1.0;
            // A mood waits for the beat.
            if self.step.is_multiple_of(4) {
                self.now = Some((theme, mood));
            }
            self.play(theme);
            self.step = (self.step + 1) % LOOP;
        }
    }

    fn start(&mut self, theme: usize, mood: Mood) {
        self.now = Some((theme, mood));
        (self.step, self.wait) = (0, 0.0);
        for (k, v) in BANDS[theme].iter().enumerate() {
            let c = CH + k as i32;
            snd::reset(c);
            snd::wave(c, v.wave);
            snd::env(c, v.env.0, v.env.1, v.env.2, v.env.3);
            snd::filter(c, snd::LOWPASS, v.cutoff * self.open, 0.15);
            snd::send(c, v.send);
        }
        // The arpeggio a little left, the tune a little right, and the tune
        // sings.
        snd::pan(CH + ARP as i32, -0.3);
        snd::pan(CH + LEAD as i32, 0.2);
        snd::lfo(CH + LEAD as i32, 0, snd::SINE, 5.2, 0.0);
        snd::patch(CH + LEAD as i32, snd::LFO_A, snd::TO_PITCH, 0.12 / 12.0);
        snd::reset(CH + DRUM as i32);
        // Repeats three steps behind.
        snd::echo(3.0 / THEMES[theme].steps_per_second(), 0.36, 2400.0, 0.12, 0.15);
    }

    fn play(&mut self, theme: usize) {
        let Some((_, mood)) = self.now else { return };
        let notes = score::step(&THEMES[theme], mood, self.step);
        let secs = 1.0 / THEMES[theme].steps_per_second();
        for part in [BASS, ARP, LEAD] {
            if let Some(n) = notes[part] {
                let c = CH + part as i32;
                snd::vol(c, BANDS[theme][part].vol * n.vol);
                snd::note_for(c, n.midi, n.steps * secs);
            }
        }
        if let Some(n) = notes[DRUM] {
            let c = CH + DRUM as i32;
            snd::vol(c, 0.34 * n.vol);
            if n.midi == KICK {
                snd::wave(c, &waves::SINE);
                snd::filter(c, snd::FILTER_OFF, 0.0, 0.0);
                snd::env(c, 0.001, 0.17, 0.0, 0.03);
                snd::slide(c, 170.0, 44.0, 0.08);
            } else {
                let hat = n.midi == HAT;
                snd::noise(c, false);
                snd::filter(c, if hat { snd::HIGHPASS } else { snd::BANDPASS }, if hat { 6500.0 } else { 1900.0 }, 0.2);
                snd::env(c, 0.001, if hat { 0.035 } else { 0.13 }, 0.0, 0.03);
                snd::freq(c, if hat { 14000.0 } else { 6000.0 });
            }
            snd::on_for(c, 0.1);
        }
    }
}
