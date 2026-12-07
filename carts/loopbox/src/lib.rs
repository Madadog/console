//! LOOPBOX: a four-track step sequencer played with the mouse.
//!
//! One track per sound channel: lead, bass and pad are wavetables, drums
//! switch between noise (hats, snare) and a swept sine (kick).
//!
//! Mouse: click or drag in the grid to place notes, right-drag erases, the
//! wheel over a note bends it up or down a step. Drag knobs vertically (or
//! use the wheel on them). Click a track to edit it, its M box to mute it.
//! Keys: Space play/stop, 1-4 pick a track, C clear the track.

use lumen_sdk::math::{cos, sin};
use lumen_sdk::snd::{self, waves};
use lumen_sdk::*;

const W: i32 = 320;
const H: i32 = 180;
const STEPS: usize = 16;
const ROWS: usize = 15;
const GX: i32 = 68;
const GY: i32 = 14;
const CW: i32 = 15;
const CH: i32 = 8;
const GH: i32 = CH * ROWS as i32;
const DRUM_ROWS: usize = 3;

/// Minor pentatonic: each grid row is the next note of the scale.
const SCALE: [u8; 5] = [0, 3, 5, 7, 10];
const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

const WAVES: [(&str, [i8; 32]); 5] = [
    ("SQUARE", waves::SQUARE),
    ("PULSE", waves::PULSE25),
    ("SAW", waves::SAW),
    ("TRI", waves::TRIANGLE),
    ("SINE", waves::SINE),
];
const FILTERS: [(&str, i32); 4] = [("LOW", snd::LOWPASS), ("BAND", snd::BANDPASS), ("HIGH", snd::HIGHPASS), ("OFF", snd::FILTER_OFF)];

const BG: u32 = col::cube(0, 0, 1);
const PANEL: u32 = col::cube(0, 0, 2);
const CELL: u32 = col::cube(1, 1, 2);
const CELL_BEAT: u32 = col::cube(1, 1, 3);
const INK: u32 = col::WHITE;
const DIM: u32 = col::GREY;

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Lead,
    Bass,
    Pad,
    Drums,
}

struct Track {
    name: &'static str,
    kind: Kind,
    color: u32,
    /// 0 = rest, otherwise a grid row (1 = lowest).
    steps: [u8; STEPS],
    wave: usize,
    filter: usize,
    /// Knobs, 0..1.
    cutoff: f32,
    res: f32,
    vol: f32,
    mute: bool,
    /// MIDI note of row 1.
    base: u8,
    /// Meter that jumps on each hit and decays.
    level: f32,
    /// Frames until the note is released.
    gate: i32,
}

#[derive(Clone, Copy, PartialEq)]
enum Knob {
    Cutoff,
    Res,
    Vol,
    Tempo,
}

const KNOBS: [(Knob, &str, i32); 4] = [(Knob::Cutoff, "CUTOFF", 96), (Knob::Res, "RES", 130), (Knob::Vol, "VOL", 164), (Knob::Tempo, "TEMPO", 290)];
const KNOB_Y: i32 = 156;
const KNOB_R: i32 = 9;

#[derive(Clone, Copy, PartialEq)]
enum Drag {
    None,
    Paint(u8),
    Erase,
    Knob(Knob, i32, f32),
}

struct Loopbox {
    tracks: [Track; 4],
    sel: usize,
    playing: bool,
    /// Tempo knob 0..1 -> 70..190 BPM.
    tempo: f32,
    step: usize,
    /// Frames into the current step.
    clock: f32,
    drag: Drag,
    kick: Option<f32>,
    dirty: bool,
}

fn bpm(t: f32) -> f32 {
    70.0 + t * 120.0
}

fn cutoff_hz(c: f32) -> f32 {
    // 80 Hz .. ~20 kHz, exponential.
    let mut hz = 80.0;
    let mut x = c * 8.0;
    while x >= 1.0 {
        hz *= 2.0;
        x -= 1.0;
    }
    hz * (1.0 + x * (1.0 + x * 0.5 * 0.69) * 0.69)
}

fn midi(base: u8, row: u8) -> u8 {
    let i = (row.max(1) - 1) as usize;
    base + 12 * (i / SCALE.len()) as u8 + SCALE[i % SCALE.len()]
}

fn inside(mx: i32, my: i32, x: i32, y: i32, w: i32, h: i32) -> bool {
    mx >= x && my >= y && mx < x + w && my < y + h
}

impl Loopbox {
    fn track_rows(&self, t: usize) -> usize {
        if self.tracks[t].kind == Kind::Drums {
            DRUM_ROWS
        } else {
            ROWS
        }
    }

    /// Grid cell under the pointer: (step, row).
    fn cell_at(&self, mx: i32, my: i32) -> Option<(usize, u8)> {
        if !inside(mx, my, GX, GY, CW * STEPS as i32, GH) {
            return None;
        }
        let rows = self.track_rows(self.sel) as i32;
        let rh = GH / rows;
        let row = rows - (my - GY) / rh;
        Some((((mx - GX) / CW) as usize, row.clamp(1, rows) as u8))
    }

    fn knob_at(&self, mx: i32, my: i32) -> Option<Knob> {
        KNOBS.iter().find(|(_, _, x)| (mx - x) * (mx - x) + (my - KNOB_Y) * (my - KNOB_Y) <= (KNOB_R + 3) * (KNOB_R + 3)).map(|k| k.0)
    }

    fn knob_value(&mut self, k: Knob) -> &mut f32 {
        let t = &mut self.tracks[self.sel];
        match k {
            Knob::Cutoff => &mut t.cutoff,
            Knob::Res => &mut t.res,
            Knob::Vol => &mut t.vol,
            Knob::Tempo => &mut self.tempo,
        }
    }

    fn setup_voices(&self) {
        for (ch, t) in self.tracks.iter().enumerate() {
            let ch = ch as i32;
            match t.kind {
                Kind::Lead => snd::env(ch, 0.004, 0.18, 0.45, 0.12),
                Kind::Bass => snd::env(ch, 0.002, 0.25, 0.6, 0.06),
                Kind::Pad => snd::env(ch, 0.12, 0.4, 0.7, 0.5),
                Kind::Drums => {}
            }
            if t.kind != Kind::Drums {
                snd::wave(ch, &WAVES[t.wave].1);
            }
        }
        snd::pan(0, 0.3);
        snd::pan(1, 0.0);
        snd::pan(2, -0.35);
        snd::pan(3, 0.1);
        snd::master(0.9);
    }

    fn trigger(&mut self, step: usize) {
        let frames_per_step = 3600.0 / (bpm(self.tempo) * 4.0);
        for ch in 0..4 {
            let t = &mut self.tracks[ch];
            let v = t.steps[step];
            if v == 0 || t.mute {
                continue;
            }
            let c = ch as i32;
            t.level = 1.0;
            match t.kind {
                Kind::Drums => match v {
                    1 => {
                        // Kick: a sine swept down from 150 Hz.
                        snd::wave(c, &waves::SINE);
                        snd::env(c, 0.001, 0.22, 0.0, 0.05);
                        snd::filter(c, snd::FILTER_OFF, 20000.0, 0.0);
                        self.kick = Some(0.0);
                        snd::freq(c, 150.0);
                        snd::on(c);
                    }
                    2 => {
                        snd::noise(c, false);
                        snd::env(c, 0.001, 0.14, 0.0, 0.08);
                        snd::filter(c, snd::BANDPASS, 1800.0, 0.25);
                        snd::freq(c, 6000.0);
                        snd::on(c);
                        self.kick = None;
                    }
                    _ => {
                        snd::noise(c, false);
                        snd::env(c, 0.001, 0.035, 0.0, 0.03);
                        snd::filter(c, snd::HIGHPASS, 7000.0, 0.1);
                        snd::freq(c, 16000.0);
                        snd::on(c);
                        self.kick = None;
                    }
                },
                kind => {
                    snd::note(c, midi(t.base, v) as f32);
                    let len = match kind {
                        Kind::Lead => 0.5,
                        Kind::Bass => 0.8,
                        _ => 0.95,
                    };
                    t.gate = (frames_per_step * len).max(1.0) as i32;
                }
            }
        }
    }

    fn save(&self) {
        let mut buf = [0u8; 4 * (STEPS + 6) + 1];
        let mut i = 0;
        for t in &self.tracks {
            buf[i..i + STEPS].copy_from_slice(&t.steps);
            i += STEPS;
            for v in [t.wave as u8, t.filter as u8, (t.cutoff * 255.0) as u8, (t.res * 255.0) as u8, (t.vol * 255.0) as u8, t.mute as u8] {
                buf[i] = v;
                i += 1;
            }
        }
        buf[i] = (self.tempo * 255.0) as u8;
        lumen_sdk::save(&buf);
    }

    fn load(&mut self) {
        let mut buf = [0u8; 4 * (STEPS + 6) + 1];
        if lumen_sdk::load(&mut buf) != Some(buf.len()) {
            return;
        }
        let mut i = 0;
        for t in self.tracks.iter_mut() {
            let rows = if t.kind == Kind::Drums { DRUM_ROWS } else { ROWS } as u8;
            for (s, &v) in t.steps.iter_mut().zip(&buf[i..i + STEPS]) {
                *s = v.min(rows);
            }
            i += STEPS;
            t.wave = (buf[i] as usize).min(WAVES.len() - 1);
            t.filter = (buf[i + 1] as usize).min(FILTERS.len() - 1);
            t.cutoff = buf[i + 2] as f32 / 255.0;
            t.res = buf[i + 3] as f32 / 255.0;
            t.vol = buf[i + 4] as f32 / 255.0;
            t.mute = buf[i + 5] != 0;
            i += 6;
        }
        self.tempo = buf[i] as f32 / 255.0;
    }

    fn mouse(&mut self) {
        let (mx, my) = mouse();
        let held = mouse_buttons();
        let pressed = mouse_pressed();
        let wheel = mouse_wheel();

        if pressed & MOUSE_LEFT != 0 {
            self.drag = Drag::None;
            // Track tabs (and their mute boxes).
            for i in 0..4 {
                let (x, y) = (4, GY + i as i32 * 31);
                if inside(mx, my, x + 46, y + 2, 9, 8) {
                    self.tracks[i].mute = !self.tracks[i].mute;
                    self.dirty = true;
                } else if inside(mx, my, x, y, 60, 28) {
                    self.sel = i;
                }
            }
            if let Some(k) = self.knob_at(mx, my) {
                let v = *self.knob_value(k);
                self.drag = Drag::Knob(k, my, v);
            } else if let Some((s, row)) = self.cell_at(mx, my) {
                let t = &self.tracks[self.sel];
                self.drag = if t.steps[s] == row { Drag::Erase } else { Drag::Paint(row) };
            }
            // Buttons.
            if inside(mx, my, 4, 144, 28, 12) {
                self.playing = !self.playing;
                self.clock = 0.0;
                self.step = 0;
            } else if inside(mx, my, 4, 160, 28, 12) {
                self.tracks[self.sel].steps = [0; STEPS];
                self.dirty = true;
            } else if inside(mx, my, 196, 144, 40, 12) && self.tracks[self.sel].kind != Kind::Drums {
                let t = &mut self.tracks[self.sel];
                t.wave = (t.wave + 1) % WAVES.len();
                snd::wave(self.sel as i32, &WAVES[t.wave].1);
                self.dirty = true;
            } else if inside(mx, my, 196, 160, 40, 12) && self.tracks[self.sel].kind != Kind::Drums {
                let t = &mut self.tracks[self.sel];
                t.filter = (t.filter + 1) % FILTERS.len();
                self.dirty = true;
            }
        }
        if held & MOUSE_RIGHT != 0 {
            if let Some((s, _)) = self.cell_at(mx, my) {
                self.drag = Drag::Erase;
                self.tracks[self.sel].steps[s] = 0;
                self.dirty = true;
            }
        }
        match self.drag {
            Drag::Paint(_) | Drag::Erase if held & (MOUSE_LEFT | MOUSE_RIGHT) != 0 => {
                if let Some((s, row)) = self.cell_at(mx, my) {
                    let new = if let Drag::Erase = self.drag { 0 } else { row };
                    let t = &mut self.tracks[self.sel];
                    // Painting follows the pointer's row; erasing clears whole columns.
                    if t.steps[s] != new {
                        t.steps[s] = new;
                        self.dirty = true;
                        if new != 0 && !self.playing {
                            // Audition the note.
                            let st = self.step;
                            let saved = self.tracks[self.sel].steps[st];
                            self.tracks[self.sel].steps[st] = new;
                            let others: [bool; 4] = core::array::from_fn(|i| self.tracks[i].mute);
                            for i in 0..4 {
                                self.tracks[i].mute = i != self.sel;
                            }
                            self.trigger(st);
                            for i in 0..4 {
                                self.tracks[i].mute = others[i];
                            }
                            self.tracks[self.sel].steps[st] = saved;
                        }
                    }
                }
            }
            Drag::Knob(k, y0, v0) if held & MOUSE_LEFT != 0 => {
                *self.knob_value(k) = (v0 + (y0 - my) as f32 / 70.0).clamp(0.0, 1.0);
                self.dirty = true;
            }
            _ => {}
        }
        if held == 0 {
            self.drag = Drag::None;
            if self.dirty {
                self.dirty = false;
                self.save();
            }
        }
        if wheel != 0 {
            if let Some(k) = self.knob_at(mx, my) {
                let v = self.knob_value(k);
                *v = (*v + wheel as f32 * 0.03).clamp(0.0, 1.0);
                self.dirty = true;
            } else if let Some((s, _)) = self.cell_at(mx, my) {
                let rows = self.track_rows(self.sel) as i32;
                let v = &mut self.tracks[self.sel].steps[s];
                if *v != 0 {
                    *v = (*v as i32 + wheel).clamp(1, rows) as u8;
                    self.dirty = true;
                }
            }
        }
    }

    fn draw_knob(&self, k: Knob, label: &str, x: i32) {
        let v = match k {
            Knob::Cutoff => self.tracks[self.sel].cutoff,
            Knob::Res => self.tracks[self.sel].res,
            Knob::Vol => self.tracks[self.sel].vol,
            Knob::Tempo => self.tempo,
        };
        let active = matches!(self.drag, Drag::Knob(d, _, _) if d == k);
        circfill(x, KNOB_Y, KNOB_R, if active { col::SLATE } else { CELL });
        circ(x, KNOB_Y, KNOB_R, CELL_BEAT);
        // 270 degrees of travel, from bottom-left to bottom-right.
        let a0 = 0.75 * core::f32::consts::PI;
        let steps = 24;
        for i in 0..=steps {
            let f = i as f32 / steps as f32;
            let a = a0 + f * 1.5 * core::f32::consts::PI;
            let c = if f <= v { self.tracks[self.sel].color } else { CELL };
            pset(x + (cos(a) * (KNOB_R + 2) as f32) as i32, KNOB_Y + (sin(a) * (KNOB_R + 2) as f32) as i32, c);
        }
        let a = a0 + v * 1.5 * core::f32::consts::PI;
        line(x, KNOB_Y, x + (cos(a) * (KNOB_R - 2) as f32) as i32, KNOB_Y + (sin(a) * (KNOB_R - 2) as f32) as i32, INK);
        text_centered(label, x, KNOB_Y + 13, DIM);
        let mut s = StrBuf::<16>::new();
        let _ = match k {
            Knob::Cutoff => core::fmt::Write::write_fmt(&mut s, format_args!("{}", cutoff_hz(v) as i32)),
            Knob::Tempo => core::fmt::Write::write_fmt(&mut s, format_args!("{}", bpm(v) as i32)),
            _ => core::fmt::Write::write_fmt(&mut s, format_args!("{}", (v * 100.0) as i32)),
        };
        text_centered(s.as_str(), x, KNOB_Y - 19, if active { INK } else { DIM });
    }

    fn button(&self, label: &str, x: i32, y: i32, w: i32, on: bool) {
        let (mx, my) = mouse();
        let hover = mouse_inside() && inside(mx, my, x, y, w, 12);
        rrectfill(x, y, w, 12, 2, if on { self.tracks[self.sel].color } else if hover { CELL_BEAT } else { CELL });
        text_centered(label, x + w / 2, y + 4, if on { col::BLACK } else { INK });
    }
}

impl Cart for Loopbox {
    fn init() -> Self {
        set_mode(W, H, Mode::Indexed);
        cursor(false);
        let track = |name, kind, color, base, wave, cutoff, vol| Track {
            name,
            kind,
            color,
            steps: [0; STEPS],
            wave,
            filter: 0,
            cutoff,
            res: 0.25,
            vol,
            mute: false,
            base,
            level: 0.0,
            gate: 0,
        };
        let mut lb = Loopbox {
            tracks: [
                track("LEAD", Kind::Lead, col::YELLOW, 57, 1, 0.75, 0.55),
                track("BASS", Kind::Bass, col::PINK, 33, 2, 0.45, 0.8),
                track("PAD", Kind::Pad, col::SKY, 45, 3, 0.6, 0.45),
                track("DRUMS", Kind::Drums, col::LIME, 0, 0, 1.0, 0.8),
            ],
            sel: 0,
            playing: true,
            tempo: 0.42,
            step: 0,
            clock: 0.0,
            drag: Drag::None,
            kick: None,
            dirty: false,
        };
        // A starting groove.
        lb.tracks[0].steps = [8, 0, 10, 0, 11, 0, 10, 8, 0, 7, 0, 8, 6, 0, 0, 0];
        lb.tracks[1].steps = [1, 0, 0, 1, 0, 0, 3, 0, 1, 0, 0, 1, 0, 4, 3, 0];
        lb.tracks[2].steps = [6, 0, 0, 0, 0, 0, 0, 0, 5, 0, 0, 0, 4, 0, 0, 0];
        lb.tracks[3].steps = [1, 3, 3, 3, 2, 3, 3, 1, 1, 3, 1, 3, 2, 3, 3, 3];
        lb.tracks[1].res = 0.55;
        lb.load();
        lb.setup_voices();
        lb
    }

    fn update(&mut self) {
        if keyp(keys::SPACE) {
            self.playing = !self.playing;
            self.clock = 0.0;
            self.step = 0;
        }
        for (i, k) in [b'1', b'2', b'3', b'4'].iter().enumerate() {
            if keyp(*k as u32) {
                self.sel = i;
            }
        }
        if keyp(b'C' as u32) {
            self.tracks[self.sel].steps = [0; STEPS];
            self.save();
        }
        self.mouse();

        for (ch, t) in self.tracks.iter_mut().enumerate() {
            let c = ch as i32;
            snd::vol(c, t.vol);
            if t.kind != Kind::Drums {
                snd::filter(c, FILTERS[t.filter].1, cutoff_hz(t.cutoff), t.res * 0.9);
            }
            if t.gate > 0 {
                t.gate -= 1;
                if t.gate == 0 {
                    snd::off(c);
                }
            }
            t.level *= 0.88;
        }
        if let Some(k) = &mut self.kick {
            *k += 1.0 / 60.0;
            // Exponential pitch drop: the "thump" of the kick.
            let e = 1.0 / (1.0 + *k * 40.0);
            snd::freq(3, 45.0 + 110.0 * e * e);
        }
        if self.playing {
            if self.clock == 0.0 {
                self.trigger(self.step);
            }
            self.clock += 1.0;
            if self.clock >= 3600.0 / (bpm(self.tempo) * 4.0) {
                self.clock = 0.0;
                self.step = (self.step + 1) % STEPS;
            }
        }
    }

    fn draw(&mut self) {
        cls(BG);
        font(FONT_MICRO, 1);
        let (mx, my) = mouse();
        let over = mouse_inside();
        let t = &self.tracks[self.sel];

        // Header.
        text("LOOPBOX", 4, 4, INK);
        text!(40, 4, DIM, "{} BPM", bpm(self.tempo) as i32);
        text("SPACE PLAY  1-4 TRACK  C CLEAR", 112, 4, DIM);

        // Track tabs.
        for (i, tr) in self.tracks.iter().enumerate() {
            let (x, y) = (4, GY + i as i32 * 31);
            let sel = i == self.sel;
            rrectfill(x, y, 60, 28, 3, if sel { PANEL } else { BG });
            rrect(x, y, 60, 28, 3, if sel { tr.color } else { CELL });
            text(tr.name, x + 4, y + 4, if tr.mute { DIM } else { tr.color });
            rect(x + 46, y + 2, 9, 8, DIM);
            if tr.mute {
                text("M", x + 49, y + 4, col::RED);
            }
            // Waveform sketch.
            if tr.kind == Kind::Drums {
                for k in 0..24 {
                    let n = ((k * 37 + i * 11) % 9) as i32 - 4;
                    pset(x + 4 + k as i32, y + 18 + n, DIM);
                }
            } else {
                let w = &WAVES[tr.wave].1;
                let mut prev = (0, 0);
                for k in 0..24usize {
                    let v = w[k * 32 / 24] as i32 * 5 / 127;
                    let p = (x + 4 + k as i32, y + 18 - v);
                    if k > 0 {
                        line(prev.0, prev.1, p.0, p.1, DIM);
                    }
                    prev = p;
                }
            }
            // Level meter.
            let lw = (tr.level * 24.0) as i32;
            rectfill(x + 32, y + 22, 24, 2, CELL);
            rectfill(x + 32, y + 22, lw, 2, tr.color);
        }

        // Grid.
        let rows = self.track_rows(self.sel) as i32;
        let rh = GH / rows;
        for s in 0..STEPS as i32 {
            for r in 0..rows {
                let row = (rows - r) as u8;
                let (x, y) = (GX + s * CW, GY + r * rh);
                let beat = s % 4 == 0;
                let root = t.kind != Kind::Drums && (row - 1) % 5 == 0;
                let c = if self.playing && s as usize == self.step {
                    col::SLATE
                } else if beat || root {
                    CELL_BEAT
                } else {
                    CELL
                };
                rectfill(x, y, CW - 1, rh - 1, c);
                if t.steps[s as usize] == row {
                    let lit = self.playing && s as usize == self.step;
                    rectfill(x, y, CW - 1, rh - 1, if lit { INK } else { t.color });
                }
            }
        }
        if t.kind == Kind::Drums {
            for (r, name) in ["HAT", "SNARE", "KICK"].iter().enumerate() {
                text(name, GX + 2, GY + r as i32 * rh + 2, DIM);
            }
        }
        // Ghost notes of the other tracks along the top edge, so the whole song is visible.
        for (i, tr) in self.tracks.iter().enumerate() {
            if i == self.sel {
                continue;
            }
            for s in 0..STEPS {
                if tr.steps[s] != 0 {
                    rectfill(GX + s as i32 * CW + 2 + i as i32 * 3, GY - 3, 2, 2, tr.color);
                }
            }
        }

        // Hovered note name.
        if over {
            if let Some((s, row)) = self.cell_at(mx, my) {
                rect(GX + s as i32 * CW - 1, GY + (rows - row as i32) * rh - 1, CW + 1, rh + 1, INK);
                if t.kind != Kind::Drums {
                    let m = midi(t.base, row);
                    text!(262, 4, INK, "{}{} STEP {}", NOTE_NAMES[(m % 12) as usize], m / 12 - 1, s + 1);
                }
            }
        }

        // Controls.
        self.button(if self.playing { "STOP" } else { "PLAY" }, 4, 144, 28, self.playing);
        self.button("CLEAR", 4, 160, 28, false);
        for (k, label, x) in KNOBS {
            self.draw_knob(k, label, x);
        }
        if t.kind != Kind::Drums {
            self.button(WAVES[t.wave].0, 196, 144, 40, false);
            self.button(FILTERS[t.filter].0, 196, 160, 40, false);
            text("WAVE", 240, 148, DIM);
            text("FILTER", 240, 164, DIM);
        }

        // Our own pointer (the host's is hidden with `cursor(false)`).
        if over {
            let c = if mouse_buttons() != 0 { t.color } else { INK };
            trifill(mx, my, mx, my + 7, mx + 5, my + 5, col::BLACK);
            tri(mx, my, mx, my + 7, mx + 5, my + 5, c);
        }
    }
}

cart!(Loopbox);
