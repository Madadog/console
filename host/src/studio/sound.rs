//! The editors for sounds and for songs. Both are in one file.

use super::disk::Disk;
use super::tunes_file;
use super::{Cx, FOOT, TOP};
use crate::audio::modular::Cord;
use crate::audio::{Chip, FilterMode, Source, RATE};
use crate::input::{key, MOUSE_RIGHT};
use crate::tunes::{strike, Pattern, Player, Sound, Synth, Tunes, KNOBS, NAME, NOTE, PATTERNS, SONG, SOUNDS, STEPS, TRACKS, WAVE, WAVE_NAMES};
use crate::ui::{tone::*, truncate, Ui};
use std::path::PathBuf;

/// The chip here in the console, as a cart would have it.
impl Synth for Chip {
    fn reset(&mut self, ch: i32) {
        Chip::reset(self, ch);
    }
    fn wave(&mut self, ch: i32, table: &[i8]) {
        let bytes: Vec<u8> = table.iter().map(|s| *s as u8).collect();
        self.set_wave(ch, &bytes);
    }
    fn noise(&mut self, ch: i32, short: bool) {
        self.voices[ch as usize].set_source(Source::Noise { short });
    }
    fn freq(&mut self, ch: i32, hz: f32) {
        self.voices[ch as usize].set_freq(hz);
    }
    fn vol(&mut self, ch: i32, vol: f32) {
        self.voices[ch as usize].volume = vol;
    }
    fn env(&mut self, ch: i32, attack: f32, decay: f32, sustain: f32, release: f32) {
        self.voices[ch as usize].env.set(attack, decay, sustain, release);
    }
    fn bend(&mut self, ch: i32, octaves: f32, secs: f32) {
        let v = &mut self.voices[ch as usize];
        v.env2.set(0.0, secs, 0.0, 0.0);
        v.plug(Cord { src: 3, dst: 0, amount: octaves });
    }
    fn hop(&mut self, ch: i32, semitones: i8, hz: f32) {
        self.set_seq(ch, &[0, semitones as u8], hz, 0);
        self.voices[ch as usize].plug(Cord { src: 4, dst: 0, amount: 1.0 });
    }
    fn vibrato(&mut self, ch: i32, octaves: f32, hz: f32) {
        let v = &mut self.voices[ch as usize];
        (v.lfo[0].shape, v.lfo[0].hz, v.lfo[0].start) = (0, hz, 0.0);
        v.plug(Cord { src: 0, dst: 0, amount: octaves });
    }
    fn lowpass(&mut self, ch: i32, hz: f32) {
        let v = &mut self.voices[ch as usize];
        (v.filter, v.cutoff, v.resonance) = (FilterMode::from_i32(1), hz.clamp(10.0, 24_000.0), 0.1);
    }
    fn drive(&mut self, ch: i32, amount: f32) {
        self.voices[ch as usize].drive = amount;
    }
    fn send(&mut self, ch: i32, amount: f32) {
        self.voices[ch as usize].send = amount;
    }
    fn on_for(&mut self, ch: i32, secs: f32) {
        let v = &mut self.voices[ch as usize];
        v.note_on();
        v.gate = (secs * RATE as f32) as u32 + 1;
    }
}

pub struct Bank {
    pub disk: Disk,
    pub tunes: Box<Tunes>,
    pub dirty: bool,
}

impl Bank {
    pub fn new(tunes: Tunes) -> Bank {
        Bank { disk: Disk::new(PathBuf::new()), tunes: Box::new(tunes), dirty: false }
    }

    pub fn open(path: PathBuf) -> Result<Bank, String> {
        let mut b = Bank::new(Tunes::EMPTY);
        b.disk = Disk::new(path);
        let text = b.disk.read()?;
        b.take(&text)?;
        Ok(b)
    }

    fn take(&mut self, b: &[u8]) -> Result<(), String> {
        *self.tunes = Tunes::parse(b).map_err(|l| format!("{}: line {l} can't be read", self.disk.name()))?;
        self.dirty = false;
        Ok(())
    }

    pub fn refresh(&mut self) -> Option<Result<(), String>> {
        if self.dirty {
            return None;
        }
        let b = self.disk.news()?;
        Some(self.take(&b))
    }

    pub fn save(&mut self) -> Result<Option<PathBuf>, String> {
        let kept = self.disk.write(tunes_file::write(&self.tunes).as_bytes())?;
        self.dirty = false;
        Ok(kept)
    }
}

/// Kinds of sounds, to start from.
const MAKERS: [(&str, &str); 9] = [
    ("COIN", "Something picked up"),
    ("JUMP", "A jump"),
    ("SHOOT", "A shot"),
    ("BOOM", "Something blowing up"),
    ("HURT", "A blow"),
    ("POWER", "Something good"),
    ("BLIP", "A button of a menu"),
    ("ANY", "Anything at all"),
    ("VARY", "The same, a little different"),
];

pub struct Tones {
    sel: usize,
    /// The channel that plays sounds here, away from the song's.
    pub player: Player,
    naming: bool,
    undo: Vec<Box<Tunes>>,
    redo: Vec<Box<Tunes>>,
    /// What there was before the slider that is being dragged.
    before: Option<Box<Tunes>>,
    rng: u32,
    /// How loud the sound is as it goes on, for the picture, and of what.
    shape: Vec<(f32, f32)>,
    shape_of: Option<Sound>,
    copied: Option<Sound>,
    // The song.
    pattern: usize,
    cursor: (usize, usize),
    octave: i32,
    place: usize,
    clip: Option<Pattern>,
}

impl Default for Tones {
    fn default() -> Self {
        Tones {
            sel: 0,
            player: Player::STOPPED,
            naming: false,
            undo: Vec::new(),
            redo: Vec::new(),
            before: None,
            rng: 0x1234_5678,
            shape: Vec::new(),
            shape_of: None,
            copied: None,
            pattern: 0,
            cursor: (0, 0),
            octave: 5,
            place: 0,
            clip: None,
        }
    }
}

/// The semitone above C that a key plays, as on a piano: two rows of letters,
/// with the black keys above.
fn piano(ui: &Ui) -> Option<i32> {
    const KEYS: [(u8, i32); 29] = [
        (b'Z', 0), (b'S', 1), (b'X', 2), (b'D', 3), (b'C', 4), (b'V', 5), (b'G', 6), (b'B', 7), (b'H', 8), (b'N', 9), (b'J', 10), (b'M', 11),
        (b'Q', 12), (b'2', 13), (b'W', 14), (b'3', 15), (b'E', 16), (b'R', 17), (b'5', 18), (b'T', 19), (b'6', 20), (b'Y', 21), (b'7', 22), (b'U', 23),
        (b'I', 24), (b'9', 25), (b'O', 26), (b'0', 27), (b'P', 28),
    ];
    KEYS.iter().find(|k| ui.pressed(k.0)).map(|k| k.1)
}

fn note_name(n: i32) -> String {
    let names = ["C-", "C#", "D-", "D#", "E-", "F-", "F#", "G-", "G#", "A-", "A#", "B-"];
    format!("{}{}", names[n.rem_euclid(12) as usize], n / 12 - 1)
}

impl Tones {
    fn keep(&mut self, b: &mut Bank) {
        self.undo.push(b.tunes.clone());
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
        b.dirty = true;
    }

    fn back(&mut self, b: &mut Bank, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some(t) = from.pop() {
            to.push(std::mem::replace(&mut b.tunes, t));
            b.dirty = true;
        }
    }

    fn undo_keys(&mut self, ui: &Ui, b: &mut Bank) {
        if ui.chord(b'Z') {
            self.back(b, ui.shift());
        } else if ui.chord(b'Y') {
            self.back(b, true);
        }
    }

    fn rnd(&mut self, lo: i32, hi: i32) -> i16 {
        self.rng ^= self.rng << 13;
        self.rng ^= self.rng >> 17;
        self.rng ^= self.rng << 5;
        (lo + (self.rng >> 8) as i32 % (hi - lo + 1)) as i16
    }

    fn make(&mut self, kind: usize, was: &Sound) -> [i16; 12] {
        let mut r = |lo, hi| self.rnd(lo, hi);
        // wave note slide hop length attack fade volume vibrato tone dirt echo
        match kind {
            0 => [r(3, 5), r(72, 90), 0, [5, 7, 12][r(0, 2) as usize], r(6, 12), 0, r(10, 24), 40, 0, 95, 0, r(0, 30)],
            1 => [r(2, 5), r(48, 64), r(8, 22), 0, r(7, 14), 0, r(5, 12), 45, 0, r(75, 100), 0, 0],
            2 => [r(2, 6), r(78, 100), -r(16, 44), 0, r(5, 12), 0, r(3, 9), 38, 0, r(80, 100), r(0, 20), 0],
            3 => [r(6, 7), r(54, 76), -r(10, 44), 0, r(6, 20), 0, r(16, 60), 70, 0, r(60, 95), r(10, 70), r(0, 25)],
            4 => [r(2, 7), r(48, 66), -r(8, 30), 0, r(6, 14), 0, r(6, 14), 60, r(0, 50), r(65, 95), r(20, 70), 0],
            5 => [r(1, 5), r(54, 72), r(5, 16), [0, 7, 12][r(0, 2) as usize], r(20, 45), r(0, 4), r(12, 40), 45, r(10, 60), r(80, 100), 0, r(20, 60)],
            6 => [r(0, 5), r(66, 90), 0, [0, 0, 4, 7][r(0, 3) as usize], r(1, 4), 0, r(1, 5), 38, 0, 100, 0, 0],
            7 => std::array::from_fn(|i| match i {
                4 => r(2, 40),
                5 => r(0, 1) * r(0, 20),
                6 => r(0, 60),
                7 => 50,
                8 | 10 | 11 => r(0, 1) * r(0, 80),
                9 => r(50, 100),
                3 => r(0, 1) * r(-12, 12),
                _ => r(KNOBS[i].min as i32, KNOBS[i].max as i32),
            }),
            _ => std::array::from_fn(|i| {
                let k = &KNOBS[i];
                let by = (k.max - k.min) as i32 / 16;
                // What isn't there stays away, and so do the wave and the volume.
                let still = matches!(i, 0 | 7) || was.knobs[i] == 0 && i != 2;
                if still { was.knobs[i] } else { (was.knobs[i] + r(-by, by)).clamp(k.min, k.max) }
            }),
        }
    }

    /// Plays a sound on the channel kept for that.
    fn hear(&self, cx: &mut Cx, s: &Sound, note: Option<i32>) {
        strike(cx.chip, 6, s, note);
    }

    // ---------------------------------------------------------------- sounds

    pub fn sounds(&mut self, ui: &mut Ui, cx: &mut Cx, b: &mut Bank) {
        self.undo_keys(ui, b);
        // The list.
        ui.fill((3, TOP + 4, 100, FOOT - TOP - 8), PANEL);
        for i in 0..SOUNDS {
            let r = (4, TOP + 6 + i as i32 * 7, 98, 7);
            let on = i == self.sel;
            if on {
                ui.fill(r, HILITE);
            } else if ui.over(r) {
                ui.fill(r, EDGE);
            }
            let s = &b.tunes.sounds[i];
            let name = if s.name[0] == 0 { "-".to_string() } else { s.name().to_string() };
            let c = if on { TEXT } else if s.name[0] == 0 { 0x5a5e7cff } else { SOFT };
            ui.micro(8, r.1 + 1, if on { TEXT } else { DIM }, &format!("{i:>2}"));
            ui.micro(22, r.1 + 1, c, &name);
            if ui.click(r) {
                (self.sel, self.naming) = (i, false);
                if b.tunes.sounds[i].name[0] != 0 {
                    self.hear(cx, &b.tunes.sounds[i], None);
                }
            }
        }
        if !self.naming && !ui.ctrl() {
            let by = ui.hit(key::DOWN) as i32 - ui.hit(key::UP) as i32;
            if by != 0 {
                self.sel = (self.sel as i32 + by).rem_euclid(SOUNDS as i32) as usize;
                if b.tunes.sounds[self.sel].name[0] != 0 {
                    self.hear(cx, &b.tunes.sounds[self.sel], None);
                }
            }
        }

        // The name.
        let x = 112;
        ui.text(x, TOP + 9, DIM, "name");
        let mut name = b.tunes.sounds[self.sel].name().to_string();
        let r = (x + 50, TOP + 6, 90, 13);
        if ui.clicked {
            self.naming = ui.over(r);
        }
        if self.naming && (ui.pressed(key::ENTER) || ui.pressed(key::ESCAPE)) {
            self.naming = false;
            cx.escaped = true;
        }
        if ui.field(r, &mut name, NAME, self.naming) {
            // Only what the file and Rust's strings take without trouble.
            let clean: Vec<u8> = name.to_lowercase().bytes().map(|c| if c == b' ' || c == b'-' { b'_' } else { c }).filter(|c| c.is_ascii_alphanumeric() || *c == b'_').collect();
            self.keep(b);
            let to = &mut b.tunes.sounds[self.sel].name;
            *to = [0; NAME];
            to[..clean.len()].copy_from_slice(&clean);
        }
        let s = b.tunes.sounds[self.sel];
        if s.name[0] != 0 {
            ui.text(x + 148, TOP + 9, GOOD, &format!("TUNES.play(\"{}\")", s.name()));
        } else {
            ui.text(x + 148, TOP + 9, DIM, "Empty. Pick a kind below to fill it.");
        }

        // Kinds.
        for (i, (what, tip)) in MAKERS.iter().enumerate() {
            let r = (x + i as i32 * 40, TOP + 25, 38, 13);
            if ui.button_tip(r, what, false, tip) {
                self.keep(b);
                let knobs = self.make(i, &s);
                let to = &mut b.tunes.sounds[self.sel];
                to.knobs = knobs;
                if to.name[0] == 0 {
                    // A name that isn't taken yet.
                    let base = if i < 7 { what.to_lowercase() } else { "sound".into() };
                    let name = std::iter::once(base.clone()).chain((2..).map(|n| format!("{base}{n}"))).find(|n| b.tunes.find(n).is_none()).unwrap_or(base);
                    b.tunes.sounds[self.sel].name[..name.len()].copy_from_slice(name.as_bytes());
                }
                self.hear(cx, &b.tunes.sounds[self.sel], None);
            }
        }

        // The knobs.
        let mut changed = false;
        for (i, k) in KNOBS.iter().enumerate() {
            let y = TOP + 46 + i as i32 * 13;
            let v = b.tunes.sounds[self.sel].knobs[i];
            ui.text(x, y + 1, SOFT, k.name);
            let r = (x + 50, y, 180, 9);
            let shown = match i {
                WAVE => WAVE_NAMES[v as usize].to_string(),
                NOTE => note_name(v as i32),
                4..=6 => format!("{:.2} s", v as f32 / 60.0),
                2 | 3 => format!("{v:+} semitones"),
                _ => format!("{v}%"),
            };
            let new = if i == WAVE {
                (v as i32 + ui.arrows((r.0, y - 1, r.2, 11), &shown.to_uppercase())).rem_euclid(8)
            } else {
                ui.text(x + 236, y + 1, if v == k.start { DIM } else { TEXT }, &shown);
                ui.slider(20 + i as u32, r, v as i32, (k.min as i32, k.max as i32))
            } as i16;
            if ui.over((x, y - 2, 290, 12)) {
                ui.tip = Some(
                    [
                        "The shape of the wave, which gives it its colour. Noise and metal have no clear note",
                        "How high it starts. Songs play it on other notes",
                        "Where it goes from there, by the end of its length",
                        "A second note, half way through, as in the sound of a coin",
                        "How long it is held, before it fades",
                        "How long it takes to come in",
                        "How long it takes to go",
                        "How loud it is",
                        "How much it wavers",
                        "How bright it is",
                        "How rough it is",
                        "How much of it echoes",
                    ][i]
                        .into(),
                );
            }
            if new != v {
                if self.before.is_none() {
                    self.before = Some(b.tunes.clone());
                }
                b.tunes.sounds[self.sel].knobs[i] = new;
                b.dirty = true;
                changed = true;
            }
        }
        // It is heard when the slider is let go, and is one step to undo.
        if self.before.is_some() && ui.input.mouse_buttons == 0 && !changed || changed && ui.input.mouse_buttons == 0 {
            if let Some(was) = self.before.take() {
                self.undo.push(was);
                self.redo.clear();
            }
            self.hear(cx, &b.tunes.sounds[self.sel], None);
        }

        // What it looks like.
        let s = b.tunes.sounds[self.sel];
        if self.shape_of.is_none_or(|o| o.knobs != s.knobs) && self.before.is_none() {
            self.shape = picture(&s);
            self.shape_of = Some(s);
        }
        let r = (x + 50, TOP + 204, 180, 34);
        ui.fill(r, DEEP);
        for (i, (lo, hi)) in self.shape.iter().enumerate().take(r.2 as usize) {
            let y = |v: f32| r.1 + r.3 / 2 - (v.clamp(-1.0, 1.0) * (r.3 / 2 - 1) as f32) as i32;
            ui.fill((r.0 + i as i32, y(*hi), 1, y(*lo) - y(*hi) + 1), SKY);
        }
        ui.micro(x, r.1 + 14, DIM, "1.5 SECONDS");

        if ui.button_tip((x + 238, TOP + 204, 40, 15), "PLAY", false, "Hear it (Space). The letters play it as a piano does") || !self.naming && ui.pressed(key::SPACE) {
            self.hear(cx, &s, None);
        }
        if ui.button_tip((x + 280, TOP + 204, 36, 15), "COPY", false, "Remember this sound") {
            self.copied = Some(s);
        }
        if ui.button_tip((x + 318, TOP + 204, 38, 15), "PASTE", false, "Put the one that was copied here") {
            if let Some(c) = self.copied {
                self.keep(b);
                let mut name = c.name;
                if b.tunes.find(c.name()).is_some() {
                    let short = &c.name()[..c.name().len().min(NAME - 2)];
                    let new = (2..100).map(|n| format!("{short}{n}")).find(|n| b.tunes.find(n).is_none() && n.len() <= NAME);
                    name = [0; NAME];
                    new.unwrap_or_default().bytes().zip(&mut name).for_each(|(c, to)| *to = c);
                }
                b.tunes.sounds[self.sel] = Sound { name, ..c };
            }
        }
        if ui.button_tip((x + 238, TOP + 222, 118, 15), "EMPTY THIS SLOT", false, "Songs that use it will be silent there") {
            self.keep(b);
            b.tunes.sounds[self.sel] = Sound::EMPTY;
        }
        if let (Some(n), false) = (piano(ui), self.naming || ui.ctrl()) {
            self.hear(cx, &s, Some((self.octave * 12 + n).min(127)));
        }
    }

    // ------------------------------------------------------------------ song

    pub fn song(&mut self, ui: &mut Ui, cx: &mut Cx, b: &mut Bank) {
        self.undo_keys(ui, b);
        let on = self.player.playing.then(|| (self.player.pattern(&b.tunes), self.player.step));
        self.song_keys(ui, cx, b);
        self.grid(ui, cx, b, on);

        let x = 226;
        // The order of the patterns.
        ui.micro(x, TOP + 6, DIM, "THE SONG, PATTERN BY PATTERN");
        for i in 0..SONG {
            let r = (x + i as i32 % 16 * 15, TOP + 14 + i as i32 / 16 * 11, 14, 10);
            let used = i < b.tunes.song_len;
            let playing = self.player.playing && !self.player.alone && self.player.place == i;
            let c = if playing { 0x3f7a3fff } else if i == self.place { HILITE } else if used { BAR } else { DEEP };
            ui.fill(r, c);
            if used {
                ui.micro(r.0 + 3, r.1 + 3, TEXT, &format!("{:>2}", b.tunes.song[i]));
            }
            if ui.click(r) {
                self.place = i.min(b.tunes.song_len);
                if used {
                    self.pattern = b.tunes.song[i] as usize;
                }
            }
        }
        let y = TOP + 61;
        let add = ui.button_tip((x, y, 60, 12), "PUT IN", false, "Put the open pattern into the song, at the chosen place");
        if add && b.tunes.song_len < SONG {
            self.keep(b);
            let at = self.place.min(b.tunes.song_len);
            b.tunes.song.copy_within(at..SONG - 1, at + 1);
            b.tunes.song[at] = self.pattern as u8;
            b.tunes.song_len += 1;
            self.place = at + 1;
        }
        if ui.button_tip((x + 62, y, 60, 12), "TAKE OUT", false, "Take the chosen place out of the song") && self.place < b.tunes.song_len {
            self.keep(b);
            b.tunes.song.copy_within(self.place + 1..SONG, self.place);
            b.tunes.song_len -= 1;
        }
        ui.micro(x + 134, y + 4, DIM, "TEMPO");
        let by = ui.arrows((x + 158, y, 80, 12), &format!("{} BPM", b.tunes.tempo)) * if ui.shift() { 10 } else { 1 };
        if by != 0 {
            self.keep(b);
            b.tunes.tempo = (b.tunes.tempo as i32 + by).clamp(20, 400) as u16;
        }

        // Playing.
        let y = TOP + 79;
        if ui.button_tip((x, y, 78, 14), "PLAY PATTERN", self.player.playing && self.player.alone, "Over and over (Space)") {
            self.start(true);
        }
        if ui.button_tip((x + 80, y, 78, 14), "PLAY SONG", self.player.playing && !self.player.alone, "From the chosen place (Enter)") {
            self.start(false);
        }
        if ui.button_tip((x + 160, y, 78, 14), "STOP", false, "Space or Enter again") {
            self.stop(cx);
        }

        // The pattern.
        let y = TOP + 99;
        ui.micro(x, y + 4, DIM, "PATTERN");
        let by = ui.arrows((x + 32, y, 46, 12), &self.pattern.to_string());
        self.pattern = (self.pattern as i32 + by).rem_euclid(PATTERNS as i32) as usize;
        if ui.button_tip((x + 80, y, 38, 12), "COPY", false, "Remember this pattern") {
            self.clip = Some(b.tunes.patterns[self.pattern]);
        }
        if ui.button_tip((x + 120, y, 38, 12), "PASTE", false, "Write the one that was copied over this one") {
            if let Some(p) = self.clip {
                self.keep(b);
                b.tunes.patterns[self.pattern] = p;
            }
        }
        if ui.button_tip((x + 160, y, 38, 12), "CLEAR", false, "Empty this pattern") {
            self.keep(b);
            b.tunes.patterns[self.pattern] = [[[0; 2]; TRACKS]; STEPS];
        }
        ui.micro(x + 32, y + 18, DIM, "OCTAVE");
        self.octave = (self.octave + ui.arrows((x + 58, y + 15, 38, 11), &(self.octave - 1).to_string())).clamp(1, 8);

        // Which sound notes are written with.
        let y = TOP + 131;
        ui.micro(x, y, DIM, "WRITE WITH");
        for i in 0..SOUNDS {
            let r = (x + i as i32 / 11 * 80, y + 8 + i as i32 % 11 * 8, 78, 8);
            let s = &b.tunes.sounds[i];
            if i == self.sel {
                ui.fill(r, HILITE);
            } else if ui.over(r) {
                ui.fill(r, EDGE);
            }
            let name = if s.name[0] == 0 { "-" } else { s.name() };
            ui.micro(r.0 + 2, r.1 + 2, if s.name[0] == 0 && i != self.sel { 0x5a5e7cff } else { SOFT }, &format!("{i:>2} {name}"));
            if ui.click(r) {
                self.sel = i;
                strike(cx.chip, 6, &b.tunes.sounds[i], Some(self.octave * 12));
            }
        }
        cx.hint = Some("Z S X D C.. AND Q 2 W 3 E.. WRITE NOTES    DEL RUBS OUT    [ ] OCTAVE    WHEEL MOVES A NOTE    SPACE PLAYS".into());
        if let Some((p, _)) = on.filter(|_| !self.player.alone) {
            // The pattern on show goes along with the song.
            self.pattern = p;
        }
    }

    fn start(&mut self, alone: bool) {
        self.player.start(if alone { self.pattern } else { self.place }, alone);
    }

    pub fn stop(&mut self, cx: &mut Cx) {
        self.player.playing = false;
        (0..TRACKS as i32).for_each(|c| cx.chip.voices[c as usize].note_off());
    }

    fn song_keys(&mut self, ui: &mut Ui, cx: &mut Cx, b: &mut Bank) {
        if ui.ctrl() {
            return;
        }
        for (k, alone) in [(key::SPACE, true), (key::ENTER, false)] {
            if ui.pressed(k) {
                if self.player.playing {
                    self.stop(cx);
                } else {
                    if self.place >= b.tunes.song_len {
                        self.place = 0;
                    }
                    self.start(alone);
                }
            }
        }
        let d = |k: u8| ui.hit(k) as i32;
        let (step, track) = &mut self.cursor;
        let page = d(key::PAGE_DOWN) - d(key::PAGE_UP);
        *step = (*step as i32 + d(key::DOWN) - d(key::UP) + page * 8).rem_euclid(STEPS as i32) as usize;
        *track = (*track as i32 + d(key::RIGHT) - d(key::LEFT)).rem_euclid(TRACKS as i32) as usize;
        if ui.pressed(key::HOME) {
            *step = 0;
        }
        if ui.pressed(key::END) {
            *step = STEPS - 1;
        }
        self.octave = (self.octave + d(b']') - d(b'[')).clamp(1, 8);
        let (step, track) = self.cursor;
        if ui.hit(key::DELETE) || ui.hit(key::BACKSPACE) {
            self.keep(b);
            b.tunes.patterns[self.pattern][step][track] = [0; 2];
            self.cursor.0 = (step + 1) % STEPS;
        } else if let Some(n) = piano(ui) {
            let n = (self.octave * 12 + n).min(127);
            self.keep(b);
            b.tunes.patterns[self.pattern][step][track] = [n as u8, self.sel as u8 + 1];
            strike(cx.chip, 6, &b.tunes.sounds[self.sel], Some(n));
            self.cursor.0 = (step + 1) % STEPS;
        }
    }

    fn grid(&mut self, ui: &mut Ui, cx: &mut Cx, b: &mut Bank, on: Option<(usize, usize)>) {
        let (x0, y0) = (4, TOP + 12);
        ui.fill((x0 - 1, TOP + 3, 216, FOOT - TOP - 5), PANEL);
        for t in 0..TRACKS {
            ui.micro(x0 + 20 + t as i32 * 49, TOP + 5, DIM, &format!("TRACK {}", t + 1));
        }
        for i in 0..STEPS {
            let y = y0 + i as i32 * 7;
            if on == Some((self.pattern, i)) {
                ui.fill((x0, y, 214, 7), 0x3f7a3fff);
            } else if i % 4 == 0 {
                ui.fill((x0, y, 214, 7), if i % 16 == 0 { 0x3a3e5cff } else { BAR });
            }
            ui.micro(x0 + 3, y + 1, if i % 4 == 0 { SOFT } else { 0x5a5e7cff }, &format!("{i:>2}"));
            for t in 0..TRACKS {
                let r = (x0 + 17 + t as i32 * 49, y, 48, 7);
                let [note, sound] = b.tunes.patterns[self.pattern][i][t];
                if self.cursor == (i, t) {
                    ui.fill(r, HILITE);
                } else if ui.over(r) {
                    ui.fill(r, EDGE);
                }
                if sound == 0 {
                    ui.micro(r.0 + 2, y + 1, 0x4a4e69ff, "---");
                } else {
                    let name = b.tunes.sounds.get(sound as usize - 1).map_or("?", |s| if s.name[0] == 0 { "?" } else { s.name() }).to_string();
                    ui.micro(r.0 + 2, y + 1, TEXT, &note_name(note as i32));
                    ui.micro(r.0 + 18, y + 1, [SKY, ACCENT, PINK, GOOD][t], &truncate(&name, 7));
                }
                if !ui.over(r) {
                    continue;
                }
                if ui.clicked {
                    self.cursor = (i, t);
                    if ui.doubled && sound != 0 {
                        self.sel = sound as usize - 1;
                    }
                } else if ui.input.mouse_pressed() & MOUSE_RIGHT != 0 && sound != 0 {
                    self.keep(b);
                    b.tunes.patterns[self.pattern][i][t] = [0; 2];
                } else if ui.input.wheel != 0 {
                    // Up from nothing writes a note.
                    self.keep(b);
                    let by = ui.input.wheel.signum() * if ui.shift() { 12 } else { 1 };
                    let (n, s) = if sound == 0 { (self.octave * 12, self.sel as u8 + 1) } else { ((note as i32 + by).clamp(12, 119), sound) };
                    b.tunes.patterns[self.pattern][i][t] = [n as u8, s];
                    if let Some(s) = b.tunes.sounds.get(s as usize - 1) {
                        strike(cx.chip, 6, s, Some(n));
                    }
                }
            }
        }
    }
}

/// How far a sound swings in each hundredth part of a second and a half.
fn picture(s: &Sound) -> Vec<(f32, f32)> {
    let mut chip = Chip::default();
    strike(&mut chip, 0, s, None);
    chip.render(RATE as usize * 3 / 2);
    let out = chip.take();
    out.chunks(out.len() / 180).map(|c| c.iter().fold((0.0f32, 0.0f32), |(lo, hi), v| (lo.min(*v), hi.max(*v)))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_of_sound_can_be_heard_and_kept() {
        let mut t = Tones::default();
        for kind in 0..MAKERS.len() {
            for _ in 0..20 {
                let was = Sound { knobs: t.make(2, &Sound::EMPTY), ..Sound::EMPTY };
                let s = Sound { knobs: t.make(kind, &was), ..Sound::EMPTY };
                assert!(s.knobs.iter().zip(&KNOBS).all(|(v, k)| (k.min..=k.max).contains(v)), "{kind}: {:?}", s.knobs);
                let loud = picture(&s).iter().map(|p| p.1 - p.0).fold(0.0, f32::max);
                assert!(loud > 0.02, "{kind}: {:?} is silent", s.knobs);
            }
        }
    }

    #[test]
    fn a_song_plays_in_time_and_goes_round() {
        let t = super::super::starter::tunes();
        let (mut chip, mut p) = (Chip::default(), Player::STOPPED);
        p.start(0, false);
        let mut steps = Vec::new();
        for _ in 0..60 * 14 {
            p.tick(&t, &mut chip, 1.0 / 60.0);
            chip.render_frame(60);
            if steps.last() != Some(&(p.place, p.step)) {
                steps.push((p.place, p.step));
            }
        }
        // 112 beats a minute, of four steps each.
        let want = 14.0 * 112.0 / 60.0 * 4.0;
        assert!((steps.len() as f32 - want).abs() < 2.0, "{} steps", steps.len());
        assert_eq!((steps[31], steps[32], steps[96]), ((0, 31), (1, 0), (0, 0)));
        assert!(chip.take().iter().any(|s| s.abs() > 0.1));
    }
}
