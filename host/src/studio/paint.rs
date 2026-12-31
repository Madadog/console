//! The sprite editor.

use super::sheet::Sheet;
use super::{Cx, TOP};
use crate::input::{key, MOUSE_LEFT, MOUSE_RIGHT};
use crate::ui::{tone::*, Rect, Ui};

/// The sprite as it is drawn on, large.
const CANVAS: Rect = (6, TOP + 6, 192, 192);
/// The sheet, at twice its size, as much as fits.
const SHEET: Rect = (208, TOP + 6, 256, 128);
const BASE: Rect = (208, TOP + 141, 256, 12);
const ALL: Rect = (208, TOP + 156, 256, 64);
const UNDOS: usize = 100;

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Pen,
    Line,
    Box,
    Oval,
    Fill,
    Move,
}

pub struct Paint {
    tool: Tool,
    colour: u8,
    /// The top left cell of the sprite that is open, and how many cells it is
    /// wide and high.
    at: (i32, i32),
    span: i32,
    grid: bool,
    /// The first row of cells shown of the sheet.
    scroll: usize,
    undo: Vec<(i32, i32, Vec<u8>)>,
    redo: Vec<(i32, i32, Vec<u8>)>,
    /// While a stroke is on: what there was before it, where it began, and
    /// where it has got to.
    stroke: Option<(Vec<u8>, (i32, i32), (i32, i32), u8)>,
    clip: Option<(i32, Vec<u8>)>,
    frames: i32,
}

impl Default for Paint {
    fn default() -> Self {
        Paint {
            tool: Tool::Pen,
            colour: 7,
            at: (1, 0),
            span: 1,
            grid: true,
            scroll: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            stroke: None,
            clip: None,
            frames: 2,
        }
    }
}

/// Every pixel on the way from one to another.
pub fn line((x0, y0): (i32, i32), (x1, y1): (i32, i32), mut f: impl FnMut(i32, i32)) {
    let (dx, dy) = ((x1 - x0).abs(), -(y1 - y0).abs());
    let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
    let (mut x, mut y, mut e) = (x0, y0, dx + dy);
    loop {
        f(x, y);
        if (x, y) == (x1, y1) {
            return;
        }
        let e2 = e * 2;
        if e2 >= dy {
            e += dy;
            x += sx;
        }
        if e2 <= dx {
            e += dx;
            y += sy;
        }
    }
}

/// The inside, or the edge, of what fits between two corners.
fn shape(oval: bool, solid: bool, a: (i32, i32), b: (i32, i32), mut f: impl FnMut(i32, i32)) {
    let (x0, x1, y0, y1) = (a.0.min(b.0), a.0.max(b.0), a.1.min(b.1), a.1.max(b.1));
    let (rx, ry) = ((x1 - x0 + 1) as f32 / 2.0, (y1 - y0 + 1) as f32 / 2.0);
    let inside = |x: i32, y: i32| {
        let far = |v: i32, lo: i32, r: f32| ((v - lo) as f32 + 0.5 - r) / r;
        x >= x0 && x <= x1 && y >= y0 && y <= y1 && (!oval || far(x, x0, rx).powi(2) + far(y, y0, ry).powi(2) <= 1.0)
    };
    for y in y0..=y1 {
        for x in x0..=x1 {
            let edge = || ![(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)].iter().all(|p| inside(p.0, p.1));
            if inside(x, y) && (solid || edge()) {
                f(x, y);
            }
        }
    }
}

impl Paint {
    /// The number of the sprite that is open, as carts call it.
    pub fn number(&self, s: &Sheet, cell: i32) -> i32 {
        self.at.1 * (s.w / cell).max(1) + self.at.0
    }

    fn keep(&mut self, s: &Sheet) {
        self.undo.push((s.w, s.h, s.px.clone()));
        if self.undo.len() > UNDOS {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn back(&mut self, s: &mut Sheet, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some((w, h, px)) = from.pop() {
            to.push((s.w, s.h, std::mem::replace(&mut s.px, px)));
            (s.w, s.h) = (w, h);
            s.touch();
        }
    }

    /// Makes something else of the open sprite: what goes to (x, y) of it is
    /// what `f` finds in how it was. `n` is how many pixels wide it is.
    fn remake(&mut self, s: &mut Sheet, cell: i32, f: impl Fn(&dyn Fn(i32, i32) -> u8, i32, i32) -> u8) {
        self.keep(s);
        let n = self.span * cell;
        let (ox, oy) = (self.at.0 * cell, self.at.1 * cell);
        let was = s.px.clone();
        let w = s.w;
        let h = s.h;
        let old = |x: i32, y: i32| if ox + x < w && oy + y < h { was[((oy + y) * w + ox + x) as usize] } else { 0 };
        for y in 0..n {
            for x in 0..n {
                s.set(ox + x, oy + y, f(&old, x, y));
            }
        }
    }

    pub fn frame(&mut self, ui: &mut Ui, cx: &mut Cx, s: &mut Sheet) {
        let cell = *cx.cell;
        let (cols, rows) = ((s.w / cell).max(1), (s.h / cell).max(1));
        self.span = self.span.min((CANVAS.2 / cell).min(cols).min(rows)).max(1);
        self.at = (self.at.0.clamp(0, cols - self.span), self.at.1.clamp(0, rows - self.span));
        let n = self.span * cell;
        self.keys(ui, s, cell);
        self.canvas(ui, s, cell, n);
        self.sheet(ui, s, cell);
        self.palette(ui, s);
        self.buttons(ui, cx, s, cell, n);
    }

    fn keys(&mut self, ui: &mut Ui, s: &mut Sheet, cell: i32) {
        let n = self.span * cell;
        if ui.ctrl() {
            if ui.hit(b'Z') {
                self.back(s, ui.shift());
            } else if ui.hit(b'Y') {
                self.back(s, true);
            } else if ui.pressed(b'C') || ui.pressed(b'X') {
                let (ox, oy) = (self.at.0 * cell, self.at.1 * cell);
                self.clip = Some((n, (0..n * n).map(|i| s.get(ox + i % n, oy + i / n)).collect()));
                if ui.pressed(b'X') {
                    self.remake(s, cell, |_, _, _| 0);
                }
            } else if ui.pressed(b'V') {
                self.paste(s, cell);
            }
            return;
        }
        let step = |ui: &Ui, k: u8| ui.hit(k) as i32;
        let (dx, dy) = (step(ui, key::RIGHT) - step(ui, key::LEFT), step(ui, key::DOWN) - step(ui, key::UP));
        if (dx, dy) != (0, 0) {
            if ui.shift() {
                self.remake(s, cell, |old, x, y| old((x - dx).rem_euclid(n), (y - dy).rem_euclid(n)));
            } else {
                self.at = (self.at.0 + dx * self.span, self.at.1 + dy * self.span);
                let (cols, rows) = (s.w / cell, s.h / cell);
                self.at = (self.at.0.clamp(0, (cols - self.span).max(0)), self.at.1.clamp(0, (rows - self.span).max(0)));
                self.see(cell);
            }
        }
        for (k, t) in [(b'B', Tool::Pen), (b'L', Tool::Line), (b'R', Tool::Box), (b'O', Tool::Oval), (b'F', Tool::Fill), (b'M', Tool::Move)] {
            if ui.pressed(k) {
                self.tool = t;
            }
        }
        if ui.pressed(b'H') {
            self.remake(s, cell, |old, x, y| old(n - 1 - x, y));
        }
        if ui.pressed(b'V') {
            self.remake(s, cell, |old, x, y| old(x, n - 1 - y));
        }
        if ui.pressed(b'T') {
            self.remake(s, cell, |old, x, y| old(y, n - 1 - x));
        }
        if ui.pressed(b'G') {
            self.grid = !self.grid;
        }
        if ui.pressed(key::DELETE) || ui.pressed(key::BACKSPACE) {
            self.remake(s, cell, |_, _, _| 0);
        }
        let by = ui.hit(b']') as i32 - ui.hit(b'[') as i32;
        self.colour = (self.colour as i32 + by).rem_euclid(256) as u8;
    }

    fn paste(&mut self, s: &mut Sheet, cell: i32) {
        let Some((n, px)) = self.clip.take() else { return };
        self.keep(s);
        let (ox, oy) = (self.at.0 * cell, self.at.1 * cell);
        (0..n * n).for_each(|i| s.set(ox + i % n, oy + i / n, px[i as usize]));
        self.clip = Some((n, px));
    }

    /// Scrolls the sheet to the open sprite.
    fn see(&mut self, cell: i32) {
        let shown = (SHEET.3 / 2 / cell) as usize;
        let (a, b) = (self.at.1 as usize, (self.at.1 + self.span) as usize);
        self.scroll = self.scroll.min(a).max(b.saturating_sub(shown));
    }

    fn canvas(&mut self, ui: &mut Ui, s: &mut Sheet, cell: i32, n: i32) {
        let z = CANVAS.2 / n;
        let (ox, oy) = (self.at.0 * cell, self.at.1 * cell);
        let r = (CANVAS.0, CANVAS.1, z * n, z * n);
        let (mx, my) = ui.input.mouse;
        let at = ((mx - r.0).div_euclid(z), (my - r.1).div_euclid(z));

        // Drawing. The right button takes the colour from the picture.
        let inside = |(x, y): (i32, i32)| x >= 0 && y >= 0 && x < n && y < n;
        if ui.over(r) && ui.input.mouse_buttons & MOUSE_RIGHT != 0 {
            self.colour = s.get(ox + at.0, oy + at.1);
        }
        let hold = ui.drag(1, r, MOUSE_LEFT);
        if hold && self.stroke.is_none() {
            self.keep(s);
            self.stroke = Some((s.px.clone(), at, at, if ui.shift() && self.tool == Tool::Pen { 0 } else { self.colour }));
            if self.tool == Tool::Fill && inside(at) {
                self.flood(s, (ox, oy), n, at);
            }
        }
        let solid = ui.shift();
        if let Some((was, from, last, c)) = self.stroke.as_mut().filter(|_| hold) {
            let (from, c) = (*from, *c);
            let dot = |s: &mut Sheet, x: i32, y: i32| {
                if inside((x, y)) {
                    s.set(ox + x, oy + y, c);
                }
            };
            match self.tool {
                Tool::Pen => line(*last, at, |x, y| dot(s, x, y)),
                Tool::Fill => {}
                Tool::Line | Tool::Box | Tool::Oval if *last != at || from == at => {
                    s.px.copy_from_slice(was);
                    if self.tool == Tool::Line {
                        line(from, at, |x, y| dot(s, x, y));
                    } else {
                        shape(self.tool == Tool::Oval, solid, from, at, |x, y| dot(s, x, y));
                    }
                    s.touch();
                }
                Tool::Move if *last != at => {
                    let (dx, dy) = (at.0 - from.0, at.1 - from.1);
                    for i in 0..n * n {
                        let (x, y) = (i % n, i / n);
                        let (fx, fy) = ((x - dx).rem_euclid(n), (y - dy).rem_euclid(n));
                        s.set(ox + x, oy + y, was[((oy + fy) * s.w + ox + fx) as usize]);
                    }
                }
                _ => {}
            }
            *last = at;
        } else if self.stroke.take().is_some_and(|k| k.0 == s.px) {
            self.undo.pop(); // nothing came of it
        }

        // What it looks like, over a pattern where there is nothing.
        ui.fill((r.0 - 2, r.1 - 2, CANVAS.2 + 4, CANVAS.3 + 4), EDGE);
        ui.fill((r.0, r.1, CANVAS.2, CANVAS.3), DEEP);
        ui.gfx.set_pattern(0xCC33, None);
        ui.fill(r, 0x20222fff);
        ui.gfx.set_pattern(0, None);
        s.draw(&mut ui.gfx, (ox, oy, n, n), r);
        if self.grid && z >= 6 {
            for i in 1..n {
                let c = if i % 8 == 0 { 0xffffff40 } else if z >= 12 { 0xffffff12 } else { continue };
                ui.fill((r.0 + i * z, r.1, 1, r.3), c);
                ui.fill((r.0, r.1 + i * z, r.2, 1), c);
            }
        }
        if ui.over(r) {
            ui.frame((r.0 + at.0 * z, r.1 + at.1 * z, z, z), TEXT);
            ui.tip = Some(format!("{},{}   colour {}   right button takes the colour", at.0, at.1, s.get(ox + at.0, oy + at.1)));
        }
    }

    fn flood(&self, s: &mut Sheet, (ox, oy): (i32, i32), n: i32, at: (i32, i32)) {
        let old = s.get(ox + at.0, oy + at.1);
        if old == self.colour {
            return;
        }
        let mut todo = vec![at];
        while let Some((x, y)) = todo.pop() {
            if x < 0 || y < 0 || x >= n || y >= n || ox + x >= s.w || oy + y >= s.h || s.get(ox + x, oy + y) != old {
                continue;
            }
            s.set(ox + x, oy + y, self.colour);
            todo.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
    }

    fn sheet(&mut self, ui: &mut Ui, s: &mut Sheet, cell: i32) {
        let shown = (SHEET.3 / 2 / cell) as usize;
        let rows = (s.h / cell) as usize;
        if ui.over(SHEET) && ui.input.wheel != 0 {
            self.scroll = self.scroll.saturating_add_signed(-ui.input.wheel.signum() as isize * 2);
        }
        self.scroll = ui.scrollbar(2, (SHEET.0 + SHEET.2 + 2, SHEET.1, 6, SHEET.3), self.scroll, shown, rows);
        ui.fill((SHEET.0 - 1, SHEET.1 - 1, SHEET.2 + 2, SHEET.3 + 2), EDGE);
        ui.fill(SHEET, 0x000000ff);
        // Wider sheets are shown at their own size.
        let z = if s.w > 128 { 1 } else { 2 };
        let y0 = self.scroll as i32 * cell;
        s.draw(&mut ui.gfx, (0, y0, SHEET.2 / z, SHEET.3 / z), SHEET);
        let to = |x: i32, y: i32| (SHEET.0 + x * cell * z, SHEET.1 + (y * cell - y0) * z);
        if ui.over(SHEET) {
            let (mx, my) = ui.input.mouse;
            let c = ((mx - SHEET.0) / z / cell, ((my - SHEET.1) / z + y0) / cell);
            if c.0 < s.w / cell && c.1 < s.h / cell {
                ui.tip = Some(format!("Sprite {}", c.1 * (s.w / cell) + c.0));
                if ui.drag(3, SHEET, MOUSE_LEFT) {
                    self.at = (c.0.min((s.w / cell - self.span).max(0)), c.1.min((s.h / cell - self.span).max(0)));
                }
            }
        }
        let (x, y) = to(self.at.0, self.at.1);
        let w = self.span * cell * z;
        ui.gfx.clip(SHEET.0 - 1, SHEET.1 - 1, SHEET.2 + 2, SHEET.3 + 2);
        ui.frame((x - 1, y - 1, w + 2, w + 2), ACCENT);
        ui.gfx.noclip();
    }

    fn palette(&mut self, ui: &mut Ui, s: &Sheet) {
        for (r, across, n) in [(BASE, 16, 16), (ALL, 32, 256)] {
            let (w, h) = (r.2 / across, r.3 * across / n);
            for i in 0..n {
                let b = (r.0 + i % across * w, r.1 + i / across * h, w, h);
                ui.fill(b, s.colour(i as u8));
                if i == 0 {
                    // The one that isn't drawn.
                    ui.gfx.line(b.0, b.1 + b.3 - 1, b.0 + b.2 - 1, b.1, BAD);
                }
                if ui.over(b) {
                    ui.tip = Some(match i {
                        0 => "Colour 0: nothing, sprites are clear there".into(),
                        _ => format!("Colour {i}   #{:06x}", s.colours[i as usize]),
                    });
                    if ui.input.mouse_buttons & (MOUSE_LEFT | MOUSE_RIGHT) != 0 {
                        self.colour = i as u8;
                    }
                }
            }
            let i = self.colour as i32;
            if i < n {
                let b = (r.0 + i % across * w, r.1 + i / across * h, w, h);
                ui.frame((b.0 - 1, b.1 - 1, b.2 + 2, b.3 + 2), 0x000000ff);
                ui.frame(b, TEXT);
            }
        }
    }

    fn buttons(&mut self, ui: &mut Ui, cx: &mut Cx, s: &mut Sheet, cell: i32, n: i32) {
        let y = CANVAS.1 + CANVAS.3 + 6;
        let tools = [
            (Tool::Pen, "PEN", "Draw. With Shift, rub out (B)"),
            (Tool::Line, "LINE", "Draw a line (L)"),
            (Tool::Box, "BOX", "Draw a box, or a full one with Shift (R)"),
            (Tool::Oval, "OVAL", "Draw an oval, or a full one with Shift (O)"),
            (Tool::Fill, "FILL", "Fill everything of one colour that hangs together (F)"),
            (Tool::Move, "MOVE", "Move the picture. What leaves on one side comes back on the other (M, or Shift and the arrows)"),
        ];
        for (i, (t, name, tip)) in tools.into_iter().enumerate() {
            if ui.button_tip((6 + i as i32 * 32, y, 31, 11), name, self.tool == t, tip) {
                self.tool = t;
            }
        }
        let ops = [("FLIP", "Turn it round, left to right (H)"), ("TIP", "Turn it upside down (V)"), ("TURN", "Turn it by a quarter (T)"), ("CLEAR", "Empty it (Delete)"), ("COPY", "Ctrl+C"), ("PASTE", "Ctrl+V")];
        for (i, (name, tip)) in ops.into_iter().enumerate() {
            if ui.button_tip((6 + i as i32 * 32, y + 13, 31, 11), name, false, tip) {
                match i {
                    0 => self.remake(s, cell, |old, x, y| old(n - 1 - x, y)),
                    1 => self.remake(s, cell, |old, x, y| old(x, n - 1 - y)),
                    2 => self.remake(s, cell, |old, x, y| old(y, n - 1 - x)),
                    3 => self.remake(s, cell, |_, _, _| 0),
                    4 => {
                        let (ox, oy) = (self.at.0 * cell, self.at.1 * cell);
                        self.clip = Some((n, (0..n * n).map(|i| s.get(ox + i % n, oy + i / n)).collect()));
                        cx.say("Copied. Choose where it goes, then paste.");
                    }
                    _ => self.paste(s, cell),
                }
            }
        }
        let y = y + 27;
        ui.micro(6, y + 3, DIM, "SIZE");
        for (i, k) in [1, 2, 4].into_iter().enumerate() {
            let px = k * cell;
            if px <= 64 && ui.button_tip((26 + i as i32 * 20, y, 19, 11), &px.to_string(), self.span == k, "How much of the sheet to draw on at once") {
                self.span = k;
            }
        }
        if ui.button_tip((90, y, 27, 11), "GRID", self.grid, "Show the grid (G)") {
            self.grid = !self.grid;
        }
        ui.micro(122, y + 3, DIM, "CELLS");
        for (i, k) in [8, 16].into_iter().enumerate() {
            if ui.button_tip((146 + i as i32 * 26, y, 25, 11), &k.to_string(), cell == k, "The size that the cart gives to use_as_sheet") {
                let (x, y) = (self.at.0 * cell, self.at.1 * cell);
                *cx.cell = k;
                (self.at, self.span, self.scroll) = ((x / k, y / k), 1, 0);
            }
        }

        // The sprite and those after it, moving.
        let y = ALL.1 + ALL.3 + 4;
        ui.fill((208, y, 18, 18), 0x000000ff);
        let k = (ui.t / 8) as i32 % self.frames;
        let (fx, fy) = (self.at.0 + k * self.span, self.at.1);
        let fits = 16.min(n);
        if (fx + self.span) * cell <= s.w {
            s.draw(&mut ui.gfx, (fx * cell, fy * cell, n, n), (209 + (16 - fits) / 2, y + 1 + (16 - fits) / 2, fits, fits));
        }
        ui.micro(230, y + 2, DIM, "FRAMES");
        self.frames = (self.frames + ui.arrows((228, y + 9, 36, 9), &self.frames.to_string())).clamp(1, 8);
        let name = format!("SPR {}", self.number(s, cell));
        ui.title(276, y + 5, 1, TEXT, &name);
        let c = s.colour(self.colour);
        ui.fill((348, y + 3, 12, 12), c);
        ui.frame((348, y + 3, 12, 12), TEXT);
        ui.micro(364, y + 6, SOFT, &format!("COLOUR {}", self.colour));
        let taller = ui.button_tip((416, y + 4, 48, 11), "TALLER", false, "Add rows to the sheet, and with Shift take empty ones away");
        if taller {
            self.keep(s);
            if ui.shift() {
                let used = s.px.iter().rposition(|p| *p != 0).map_or(0, |i| i as i32 / s.w + 1);
                s.resize(s.w, (used.max(8) as u32).next_multiple_of(64) as i32);
            } else {
                s.resize(s.w, s.h + 64);
            }
            cx.say(format!("The sheet is {} by {} pixels now.", s.w, s.h));
        }
    }
}
