//! What the console's own screens are made of: the list of carts, the pause
//! menu and the workshop. Each frame draws everything and answers to the
//! pointer and the keys as it goes, so there is nothing to keep in step.

use crate::font::{FONT_8X8, FONT_MICRO, FONT_SMALL};
use crate::gfx::{ColorMode, Gfx};
use crate::input::{Input, MOUSE_LEFT};
use std::sync::{Mutex, OnceLock};

pub const W: i32 = 480;
pub const H: i32 = 270;

/// Colours (0xRRGGBBAA), out of the console's base palette and near it.
pub mod tone {
    pub const BG: u32 = 0x1a1c2cff;
    pub const DEEP: u32 = 0x12131fff;
    pub const BAR: u32 = 0x2b2e48ff;
    pub const PANEL: u32 = 0x24263aff;
    pub const EDGE: u32 = 0x4a4e69ff;
    pub const HILITE: u32 = 0x2e8bc0ff;
    pub const TEXT: u32 = 0xfff6e0ff;
    pub const SOFT: u32 = 0xc8cad8ff;
    pub const DIM: u32 = 0x8a8fa8ff;
    pub const ACCENT: u32 = 0xffd166ff;
    pub const GOOD: u32 = 0x9be564ff;
    pub const BAD: u32 = 0xf0707cff;
    pub const PINK: u32 = 0xf28fb5ff;
    pub const SKY: u32 = 0x6ecbf5ff;
    pub const ORANGE: u32 = 0xf08a4bff;
}
use tone::*;

pub type Rect = (i32, i32, i32, i32);

pub fn within((x, y, w, h): Rect, (px, py): (i32, i32)) -> bool {
    px >= x && py >= y && px < x + w && py < y + h
}

/// Frames a key is held for before it repeats, and between repeats.
const HOLD: u16 = 18;
const AGAIN: u16 = 2;
/// In place of how long: since before this screen was there.
const STALE: u16 = u16::MAX;
/// Frames within which a second click makes it a double click.
const DOUBLE: u32 = 20;

pub struct Ui {
    pub gfx: Gfx,
    pub input: Input,
    /// Frames so far.
    pub t: u32,
    held: [u16; 256],
    /// What the pointer has hold of since the button went down.
    grip: Option<u32>,
    last_click: (u32, (i32, i32)),
    /// The left button went down this frame, once or for the second time.
    pub clicked: bool,
    pub doubled: bool,
    /// What the thing under the pointer does.
    pub tip: Option<String>,
}

impl Default for Ui {
    fn default() -> Ui {
        Ui {
            gfx: Gfx::new(W, H, ColorMode::Rgba),
            input: Input::default(),
            t: 100,
            held: [0; 256],
            grip: None,
            last_click: (0, (0, 0)),
            clicked: false,
            doubled: false,
            tip: None,
        }
    }
}

impl Ui {
    /// Call at the start of every frame, with the input sampled.
    pub fn begin(&mut self) {
        self.t += 1;
        for (h, &k) in self.held.iter_mut().zip(&self.input.keys) {
            *h = match *h {
                _ if !k => 0,
                STALE => STALE,
                h => (h + 1).min(STALE - 1),
            };
        }
        // Keys that were down when this screen came up are no presses, nor do
        // they repeat.
        for (h, (&k, &p)) in self.held.iter_mut().zip(self.input.keys.iter().zip(&self.input.prev_keys)) {
            if k && p && *h == 1 {
                *h = STALE;
            }
        }
        self.clicked = self.input.mouse_pressed() & MOUSE_LEFT != 0;
        self.doubled = false;
        if self.clicked {
            let (at, (x, y)) = self.last_click;
            let (mx, my) = self.input.mouse;
            self.doubled = self.t - at < DOUBLE && (mx - x).abs() < 4 && (my - y).abs() < 4;
            self.last_click = (if self.doubled { 0 } else { self.t }, self.input.mouse);
        }
        if self.input.mouse_buttons == 0 {
            self.grip = None;
        }
        self.tip = None;
        self.gfx.reset_state();
    }

    /// Whether a key was pressed, or is held for long enough to repeat.
    pub fn hit(&self, k: u8) -> bool {
        let h = self.held[k as usize];
        h == 1 || h != STALE && h > HOLD && (h - HOLD).is_multiple_of(AGAIN)
    }

    pub fn down(&self, k: u8) -> bool {
        self.input.key(k as u32)
    }

    pub fn pressed(&self, k: u8) -> bool {
        self.input.keyp(k as u32)
    }

    pub fn ctrl(&self) -> bool {
        self.down(crate::input::key::CTRL)
    }

    pub fn shift(&self) -> bool {
        self.down(crate::input::key::SHIFT)
    }

    /// Ctrl and a letter.
    pub fn chord(&self, k: u8) -> bool {
        self.ctrl() && self.hit(k)
    }

    pub fn over(&self, r: Rect) -> bool {
        within(r, self.input.mouse)
    }

    pub fn click(&self, r: Rect) -> bool {
        self.clicked && self.over(r)
    }

    /// Takes hold of something when it is clicked, and says whether the pointer
    /// still has it, however far away it has gone.
    pub fn drag(&mut self, id: u32, r: Rect, buttons: u32) -> bool {
        if self.input.mouse_pressed() & buttons != 0 && self.over(r) && self.grip.is_none() {
            self.grip = Some(id);
        }
        self.grip == Some(id)
    }

    // --------------------------------------------------------------- drawing

    /// Letters of both cases. Returns where they end.
    pub fn text(&mut self, x: i32, y: i32, c: u32, s: &str) -> i32 {
        self.gfx.set_font(FONT_SMALL as i32, 1);
        self.gfx.text(s, x, y, c)
    }

    /// Small capitals.
    pub fn micro(&mut self, x: i32, y: i32, c: u32, s: &str) -> i32 {
        self.gfx.set_font(FONT_MICRO as i32, 1);
        self.gfx.text(s, x, y, c)
    }

    pub fn micro_right(&mut self, x: i32, y: i32, c: u32, s: &str) {
        self.micro(x - s.chars().count() as i32 * 4 + 1, y, c, s);
    }

    pub fn title(&mut self, x: i32, y: i32, scale: i32, c: u32, s: &str) -> i32 {
        self.gfx.set_font(FONT_8X8 as i32, scale);
        self.gfx.text(s, x + scale, y + scale, 0x000000ff);
        self.gfx.text(s, x, y, c)
    }

    pub fn fill(&mut self, (x, y, w, h): Rect, c: u32) {
        self.gfx.rectfill(x, y, w, h, c);
    }

    pub fn frame(&mut self, (x, y, w, h): Rect, c: u32) {
        self.gfx.rect(x, y, w, h, c);
    }

    pub fn panel(&mut self, (x, y, w, h): Rect, c: u32) {
        self.gfx.rrectfill(x, y, w, h, 2, c);
    }

    /// A button with small capitals on it. `on` for the one that is chosen.
    pub fn button(&mut self, r: Rect, label: &str, on: bool) -> bool {
        let hot = self.over(r);
        self.panel(r, if on { HILITE } else if hot { EDGE } else { BAR });
        let w = label.chars().count() as i32 * 4 - 1;
        self.micro(r.0 + (r.2 - w) / 2, r.1 + (r.3 - 5) / 2, if on || hot { TEXT } else { SOFT }, label);
        self.click(r)
    }

    /// The same, saying what it is for at the foot of the screen.
    pub fn button_tip(&mut self, r: Rect, label: &str, on: bool, tip: &str) -> bool {
        if self.over(r) {
            self.tip = Some(tip.to_string());
        }
        self.button(r, label, on)
    }

    /// Two arrows around a value. -1, 0 or 1 for the one that was clicked.
    pub fn arrows(&mut self, (x, y, w, h): Rect, value: &str) -> i32 {
        let n = self.button((x, y, 9, h), "<", false) as i32;
        let p = self.button((x + w - 9, y, 9, h), ">", false) as i32;
        self.panel((x + 10, y, w - 20, h), DEEP);
        let tw = value.chars().count() as i32 * 4 - 1;
        self.micro(x + (w - tw) / 2, y + (h - 5) / 2, TEXT, value);
        p - n
    }

    /// A bar that can be dragged. `centre` for values that go both ways.
    pub fn slider(&mut self, id: u32, r: Rect, v: i32, (lo, hi): (i32, i32)) -> i32 {
        let (x, y, w, h) = r;
        let to_x = |v: i32| (v - lo) * (w - 1) / (hi - lo).max(1);
        let mut out = v;
        if self.drag(id, r, MOUSE_LEFT) {
            let at = (self.input.mouse.0 - x).clamp(0, w - 1);
            out = lo + (at * (hi - lo) + (w - 1) / 2) / (w - 1);
        } else if self.over(r) && self.input.wheel != 0 {
            out = (v + self.input.wheel.signum()).clamp(lo, hi);
        }
        let hot = self.over(r) || self.grip == Some(id);
        self.fill((x, y, w, h), DEEP);
        let (from, to) = (to_x(0.clamp(lo, hi)), to_x(out));
        self.fill((x + from.min(to), y + 1, (from - to).abs() + 1, h - 2), if hot { SKY } else { HILITE });
        self.fill((x + to - 1, y, 3, h), if hot { TEXT } else { SOFT });
        out
    }

    /// A line of text being written. Takes what was typed when it has `focus`.
    pub fn field(&mut self, r: Rect, s: &mut String, max: usize, focus: bool) -> bool {
        let was = s.len();
        let mut changed = false;
        if focus {
            for c in std::mem::take(&mut self.input.typed) {
                if s.chars().count() < max {
                    s.push(c);
                    changed = true;
                }
            }
            if self.hit(crate::input::key::BACKSPACE) {
                s.pop();
            }
            if self.chord(b'V') {
                let room = max.saturating_sub(s.chars().count());
                s.extend(paste().chars().filter(|c| !c.is_control()).take(room));
            }
        }
        self.fill(r, DEEP);
        self.frame(r, if focus { HILITE } else { EDGE });
        let fits = ((r.2 - 8) / 6) as usize;
        let n = s.chars().count();
        let shown: String = s.chars().skip(n.saturating_sub(fits)).collect();
        let end = self.text(r.0 + 3, r.1 + (r.3 - 7) / 2, TEXT, &shown);
        if focus && (self.t / 20).is_multiple_of(2) {
            self.fill((end, r.1 + 2, 1, r.3 - 4), ACCENT);
        }
        changed || s.len() != was
    }

    /// A bar along the right of something that is longer than it shows. Returns
    /// where it was dragged to.
    pub fn scrollbar(&mut self, id: u32, r: Rect, at: usize, shown: usize, all: usize) -> usize {
        if all <= shown {
            return 0;
        }
        let (x, y, w, h) = r;
        let tall = (h * shown as i32 / all as i32).max(8);
        let room = (all - shown) as i32;
        let mut at = at.min(all - shown);
        if self.drag(id, r, MOUSE_LEFT) {
            let to = (self.input.mouse.1 - y - tall / 2).clamp(0, h - tall);
            at = (to * room / (h - tall).max(1)) as usize;
        }
        let hot = self.over(r) || self.grip == Some(id);
        self.fill((x + w - 2, y + (h - tall) * at as i32 / room, 2, tall), if hot { SOFT } else { EDGE });
        at
    }

    /// Dims everything drawn so far, for something to go on top.
    pub fn dim(&mut self) {
        self.fill((0, 0, W, H), 0x12131fb8);
    }
}

// ------------------------------------------------------------------ clipboard

/// How to get at the system's clipboard, for backends that can.
pub static SYSTEM: OnceLock<(fn() -> Option<String>, fn(&str))> = OnceLock::new();
/// What was copied last, for those that can't.
static OWN: Mutex<String> = Mutex::new(String::new());

pub fn copy(s: &str) {
    *OWN.lock().unwrap() = s.to_string();
    if let Some((_, set)) = SYSTEM.get() {
        set(s);
    }
}

pub fn paste() -> String {
    let own = OWN.lock().unwrap().clone();
    SYSTEM.get().and_then(|(get, _)| get()).filter(|s| !s.is_empty()).unwrap_or(own)
}

// ----------------------------------------------------------------------- words

/// Cuts a text off after `n` letters, and shows that it did.
pub fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n.saturating_sub(1)).chain(std::iter::once('~')).collect()
    }
}

/// Wrap `s` at `cols` characters, breaking long words.
pub fn wrap(s: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.lines() {
        let mut cur = String::new();
        let mut n = 0;
        for word in para.split_whitespace() {
            let long = word.chars().count();
            if n > 0 && n + 1 + long > cols {
                lines.push(std::mem::take(&mut cur));
                n = 0;
            }
            if n > 0 {
                cur.push(' ');
                n += 1;
            }
            for c in word.chars() {
                if n == cols {
                    lines.push(std::mem::take(&mut cur));
                    n = 0;
                }
                cur.push(c);
                n += 1;
            }
        }
        lines.push(cur);
    }
    lines
}

pub fn human_size(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{:.1} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}
