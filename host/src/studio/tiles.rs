//! The map editor.

use super::disk::Disk;
use super::sheet::Sheet;
use super::{Cx, FOOT, TOP};
use crate::assets::{csv_size, csv_tiles};
use crate::input::{key, MOUSE_LEFT, MOUSE_MIDDLE, MOUSE_RIGHT};
use crate::ui::{tone::*, Rect, Ui};
use std::path::PathBuf;

const VIEW: Rect = (4, TOP + 4, 334, FOOT - TOP - 8);
const PICK: Rect = (346, TOP + 5, 128, 128);
/// The largest map: as many cells as the reader takes without a pause.
const MOST: i32 = 1 << 16;

pub struct Map {
    pub disk: Disk,
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<u8>,
    pub dirty: bool,
}

/// The text of a map file.
pub fn csv(w: i32, tiles: &[u8]) -> String {
    let mut s = String::with_capacity(tiles.len() * 3);
    for row in tiles.chunks(w as usize) {
        s.push_str(&row.iter().map(u8::to_string).collect::<Vec<_>>().join(","));
        s.push('\n');
    }
    s
}

impl Map {
    pub fn new(w: i32, h: i32) -> Map {
        Map { disk: Disk::new(PathBuf::new()), w, h, tiles: vec![0; (w * h) as usize], dirty: false }
    }

    pub fn open(path: PathBuf) -> Result<Map, String> {
        let mut m = Map::new(1, 1);
        m.disk = Disk::new(path);
        let b = m.disk.read()?;
        m.take(&b)?;
        Ok(m)
    }

    fn take(&mut self, b: &[u8]) -> Result<(), String> {
        let why = |e: &str| format!("{}: {e}", self.disk.name());
        let (w, h) = csv_size(b).map_err(why)?;
        if w.saturating_mul(h) > MOST {
            return Err(why("the map is too large"));
        }
        // The reader stops a build at such numbers, and would stop the console.
        let high = b.split(|c| !c.is_ascii_digit()).any(|n| n.len() > 3 || std::str::from_utf8(n).ok().and_then(|n| n.parse::<u32>().ok()).is_some_and(|n| n > 255));
        if high {
            return Err(why("a map can only use tiles 0 to 255"));
        }
        let all: Box<[u8; MOST as usize]> = Box::new(csv_tiles(b));
        (self.w, self.h, self.tiles) = (w, h, all[..(w * h) as usize].to_vec());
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
        let kept = self.disk.write(csv(self.w, &self.tiles).as_bytes())?;
        self.dirty = false;
        Ok(kept)
    }

    pub fn get(&self, x: i32, y: i32) -> Option<u8> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| self.tiles[(y * self.w + x) as usize])
    }

    fn set(&mut self, x: i32, y: i32, t: u8) {
        if self.get(x, y).is_some_and(|was| was != t) {
            self.tiles[(y * self.w + x) as usize] = t;
            self.dirty = true;
        }
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        let (w, h) = (w.clamp(1, 1024), h.clamp(1, 1024));
        if w * h > MOST {
            return;
        }
        let tiles = (0..w * h).map(|i| self.get(i % w, i / w).unwrap_or(0)).collect();
        (self.w, self.h, self.tiles, self.dirty) = (w, h, tiles, true);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Tool {
    Stamp,
    Box,
    Fill,
    Pan,
}

pub struct Tiles {
    tool: Tool,
    /// Tiles to put down, and how many of them make a row.
    stamp: (i32, Vec<u8>),
    /// Where they are in the sheet, if they came from there.
    from: Option<Rect>,
    /// The cell where the choice of tiles began.
    took: Option<(i32, i32)>,
    /// Where a box has got to.
    reach: Option<(i32, i32)>,
    /// The corner of the view, in pixels of the map.
    cam: (i32, i32),
    zoom: i32,
    grid: bool,
    scroll: usize,
    undo: Vec<(i32, i32, Vec<u8>)>,
    redo: Vec<(i32, i32, Vec<u8>)>,
    stroke: Option<(i32, i32)>,
    last: (i32, i32),
}

impl Default for Tiles {
    fn default() -> Self {
        Tiles {
            tool: Tool::Stamp,
            stamp: (1, vec![16]),
            from: Some((0, 1, 1, 1)),
            took: None,
            reach: None,
            cam: (0, 0),
            zoom: 1,
            grid: true,
            scroll: 0,
            undo: Vec::new(),
            redo: Vec::new(),
            stroke: None,
            last: (0, 0),
        }
    }
}

impl Tiles {
    fn keep(&mut self, m: &Map) {
        self.undo.push((m.w, m.h, m.tiles.clone()));
        if self.undo.len() > 100 {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    fn back(&mut self, m: &mut Map, forward: bool) {
        let (from, to) = if forward { (&mut self.redo, &mut self.undo) } else { (&mut self.undo, &mut self.redo) };
        if let Some((w, h, t)) = from.pop() {
            to.push((m.w, m.h, std::mem::replace(&mut m.tiles, t)));
            (m.w, m.h, m.dirty) = (w, h, true);
        }
    }

    /// The tile of the stamp for a cell, if the stamp's corner is at `at`.
    fn stamped(&self, at: (i32, i32), x: i32, y: i32) -> u8 {
        let (w, t) = (self.stamp.0, &self.stamp.1);
        let h = t.len() as i32 / w;
        t[((y - at.1).rem_euclid(h) * w + (x - at.0).rem_euclid(w)) as usize]
    }

    fn put(&self, m: &mut Map, at: (i32, i32)) {
        let w = self.stamp.0;
        for (i, &t) in self.stamp.1.iter().enumerate() {
            m.set(at.0 + i as i32 % w, at.1 + i as i32 / w, t);
        }
    }

    pub fn frame(&mut self, ui: &mut Ui, cx: &mut Cx, m: &mut Map, s: &mut Sheet) {
        let cell = *cx.cell;
        self.keys(ui, m);
        self.view(ui, m, s, cell);
        self.picker(ui, s, cell);
        self.buttons(ui, cx, m, s, cell);
    }

    fn keys(&mut self, ui: &mut Ui, m: &mut Map) {
        if ui.ctrl() {
            if ui.hit(b'Z') {
                self.back(m, ui.shift());
            } else if ui.hit(b'Y') {
                self.back(m, true);
            }
            return;
        }
        let d = |k: u8| ui.down(k) as i32 * if ui.shift() { 12 } else { 4 };
        self.cam.0 += d(key::RIGHT) - d(key::LEFT);
        self.cam.1 += d(key::DOWN) - d(key::UP);
        for (k, t) in [(b'B', Tool::Stamp), (b'R', Tool::Box), (b'F', Tool::Fill), (b'M', Tool::Pan)] {
            if ui.pressed(k) {
                self.tool = t;
            }
        }
        if ui.pressed(b'G') {
            self.grid = !self.grid;
        }
        if ui.pressed(b'E') {
            (self.stamp, self.from) = ((1, vec![0]), None);
        }
    }

    fn view(&mut self, ui: &mut Ui, m: &mut Map, s: &mut Sheet, cell: i32) {
        let (mx, my) = ui.input.mouse;
        let over = ui.over(VIEW);
        if over && ui.input.wheel != 0 {
            // What is under the pointer stays there.
            let p = ((mx - VIEW.0) / self.zoom + self.cam.0, (my - VIEW.1) / self.zoom + self.cam.1);
            self.zoom = (self.zoom + ui.input.wheel.signum()).clamp(1, 4);
            self.cam = (p.0 - (mx - VIEW.0) / self.zoom, p.1 - (my - VIEW.1) / self.zoom);
        }
        let pan = ui.drag(10, VIEW, if self.tool == Tool::Pan || ui.down(key::SPACE) { MOUSE_LEFT | MOUSE_MIDDLE } else { MOUSE_MIDDLE });
        if pan {
            self.cam.0 -= (mx - self.last.0) / self.zoom;
            self.cam.1 -= (my - self.last.1) / self.zoom;
            // What a whole pixel of the map hasn't been made of yet is kept.
            self.last = (mx - (mx - self.last.0) % self.zoom, my - (my - self.last.1) % self.zoom);
        } else {
            self.last = (mx, my);
        }
        // Some of the map stays in view.
        let room = (VIEW.2 / self.zoom, VIEW.3 / self.zoom);
        let hold = |c: i32, all: i32, room: i32| c.clamp(-room / 4, (all - room * 3 / 4).max(-room / 4));
        self.cam = (hold(self.cam.0, m.w * cell, room.0), hold(self.cam.1, m.h * cell, room.1));

        let z = self.zoom * cell;
        let (cam, zoom) = (self.cam, self.zoom);
        let to = |x: i32, y: i32| (VIEW.0 + (x * cell - cam.0) * zoom, VIEW.1 + (y * cell - cam.1) * zoom);
        let at = (((mx - VIEW.0) / self.zoom + self.cam.0).div_euclid(cell), ((my - VIEW.1) / self.zoom + self.cam.1).div_euclid(cell));

        // The right button takes the tile that is there.
        if over && ui.input.mouse_buttons & MOUSE_RIGHT != 0 {
            if let Some(t) = m.get(at.0, at.1) {
                let cols = (s.w / cell).max(1);
                self.stamp = (1, vec![t]);
                self.from = Some((t as i32 % cols, t as i32 / cols, 1, 1));
            }
        }
        let hold = !pan && ui.drag(11, VIEW, MOUSE_LEFT);
        let mut boxed = None;
        if hold {
            if self.stroke.is_none() {
                self.keep(m);
                self.stroke = Some(at);
                if self.tool == Tool::Fill {
                    self.flood(m, at);
                }
            }
            let began = self.stroke.unwrap_or(at);
            match self.tool {
                Tool::Stamp => {
                    // In steps of the stamp, so that it doesn't write over itself.
                    let (w, h) = (self.stamp.0, self.stamp.1.len() as i32 / self.stamp.0);
                    let snap = |v: i32, from: i32, n: i32| from + (v - from).div_euclid(n) * n;
                    self.put(m, (snap(at.0, began.0, w), snap(at.1, began.1, h)));
                }
                Tool::Box => boxed = Some((began.0.min(at.0), began.1.min(at.1), began.0.max(at.0), began.1.max(at.1))),
                _ => {}
            }
            self.reach = Some(at);
        } else if let Some(began) = self.stroke.take() {
            if let (Tool::Box, Some(end)) = (self.tool, self.reach.take()) {
                let (x0, y0) = (began.0.min(end.0), began.1.min(end.1));
                for y in y0..=began.1.max(end.1) {
                    for x in x0..=began.0.max(end.0) {
                        m.set(x, y, self.stamped((x0, y0), x, y));
                    }
                }
            }
            if self.undo.last().is_some_and(|u| u.2 == m.tiles) {
                self.undo.pop();
            }
        }

        ui.fill((VIEW.0 - 1, VIEW.1 - 1, VIEW.2 + 2, VIEW.3 + 2), EDGE);
        ui.fill(VIEW, DEEP);
        ui.gfx.clip(VIEW.0, VIEW.1, VIEW.2, VIEW.3);
        let (x, y) = to(0, 0);
        ui.fill((x, y, m.w * z, m.h * z), 0x000000ff);
        let cols = (s.w / cell).max(1);
        let first = (self.cam.0.div_euclid(cell).max(0), self.cam.1.div_euclid(cell).max(0));
        let last = ((first.0 + room.0 / cell + 2).min(m.w), (first.1 + room.1 / cell + 2).min(m.h));
        for y in first.1..last.1 {
            for x in first.0..last.0 {
                let t = m.tiles[(y * m.w + x) as usize] as i32;
                if t != 0 {
                    let (px, py) = to(x, y);
                    s.draw(&mut ui.gfx, (t % cols * cell, t / cols * cell, cell, cell), (px, py, z, z));
                }
            }
        }
        if self.grid {
            for x in first.0..=last.0 {
                let strong = x % 10 == 0;
                if strong || self.zoom > 1 || cell > 8 {
                    ui.fill((to(x, 0).0, y.max(VIEW.1), 1, (m.h * z).min(VIEW.3)), if strong { 0xffffff30 } else { 0xffffff12 });
                }
            }
            for r in first.1..=last.1 {
                let strong = r % 10 == 0;
                if strong || self.zoom > 1 || cell > 8 {
                    ui.fill((x.max(VIEW.0), to(0, r).1, (m.w * z).min(VIEW.2), 1), if strong { 0xffffff30 } else { 0xffffff12 });
                }
            }
        }
        // What a click would do.
        if let Some((x0, y0, x1, y1)) = boxed {
            let (px, py) = to(x0, y0);
            ui.frame((px, py, (x1 - x0 + 1) * z, (y1 - y0 + 1) * z), ACCENT);
        } else if over && !pan && self.tool != Tool::Pan {
            let (w, h) = if self.tool == Tool::Stamp { (self.stamp.0, self.stamp.1.len() as i32 / self.stamp.0) } else { (1, 1) };
            let (px, py) = to(at.0, at.1);
            ui.frame((px, py, w * z, h * z), TEXT);
        }
        ui.gfx.noclip();
        if over {
            ui.tip = Some(match m.get(at.0, at.1) {
                Some(t) => format!("Column {}, row {}: tile {t}. The right button takes it, the wheel zooms, the middle button moves", at.0, at.1),
                None => "Outside of the map".into(),
            });
        }
    }

    fn flood(&self, m: &mut Map, at: (i32, i32)) {
        let Some(old) = m.get(at.0, at.1) else { return };
        let mut seen = vec![false; m.tiles.len()];
        let mut todo = vec![at];
        while let Some((x, y)) = todo.pop() {
            let i = (y * m.w + x) as usize;
            if m.get(x, y) != Some(old) || seen[i] {
                continue;
            }
            seen[i] = true;
            todo.extend([(x - 1, y), (x + 1, y), (x, y - 1), (x, y + 1)]);
        }
        for i in (0..seen.len()).filter(|i| seen[*i]) {
            let (x, y) = (i as i32 % m.w, i as i32 / m.w);
            m.set(x, y, self.stamped(at, x, y));
        }
    }

    fn picker(&mut self, ui: &mut Ui, s: &mut Sheet, cell: i32) {
        // A map has numbers up to 255, so more of the sheet is no use.
        let cols = (s.w / cell).max(1);
        let rows = (s.h / cell).min((256 + cols - 1) / cols);
        let shown = PICK.3 / cell;
        if ui.over(PICK) && ui.input.wheel != 0 {
            self.scroll = self.scroll.saturating_add_signed(-ui.input.wheel.signum() as isize);
        }
        self.scroll = ui.scrollbar(12, (PICK.0 + PICK.2 - 1, PICK.1, 6, PICK.3), self.scroll, shown as usize, rows as usize);
        let y0 = self.scroll as i32;
        ui.fill((PICK.0 - 1, PICK.1 - 1, PICK.2 + 2, PICK.3 + 2), EDGE);
        ui.fill(PICK, 0x000000ff);
        s.draw(&mut ui.gfx, (0, y0 * cell, PICK.2, PICK.3.min((rows - y0) * cell)), (PICK.0, PICK.1, PICK.2, PICK.3.min((rows - y0) * cell)));
        let (mx, my) = ui.input.mouse;
        let at = (((mx - PICK.0) / cell).clamp(0, cols.min(PICK.2 / cell) - 1), ((my - PICK.1) / cell + y0).clamp(0, rows - 1));
        if ui.over(PICK) {
            ui.tip = Some(format!("Tile {}. Drag to take several at once", at.1 * cols + at.0));
        }
        if ui.drag(13, PICK, MOUSE_LEFT) {
            let from = *self.took.get_or_insert(at);
            let r = (from.0.min(at.0), from.1.min(at.1), (from.0 - at.0).abs() + 1, (from.1 - at.1).abs() + 1);
            self.from = Some(r);
            self.stamp = (r.2, (0..r.2 * r.3).map(|i| ((r.1 + i / r.2) * cols + r.0 + i % r.2).min(255) as u8).collect());
            if self.tool == Tool::Pan {
                self.tool = Tool::Stamp;
            }
        } else {
            self.took = None;
        }
        if let Some((x, y, w, h)) = self.from {
            ui.gfx.clip(PICK.0 - 1, PICK.1 - 1, PICK.2 + 2, PICK.3 + 2);
            ui.frame((PICK.0 + x * cell - 1, PICK.1 + (y - y0) * cell - 1, w * cell + 2, h * cell + 2), ACCENT);
            ui.gfx.noclip();
        }
    }

    fn buttons(&mut self, ui: &mut Ui, cx: &mut Cx, m: &mut Map, s: &mut Sheet, cell: i32) {
        let (x, y) = (PICK.0, PICK.1 + PICK.3 + 6);
        let tools = [
            (Tool::Stamp, "STAMP", "Put the chosen tiles down (B)"),
            (Tool::Box, "BOX", "Fill a box with them (R)"),
            (Tool::Fill, "FILL", "Fill everything of one tile that hangs together (F)"),
            (Tool::Pan, "MOVE", "Move the view (M, or Space, the arrows, or the middle button)"),
        ];
        for (i, (t, name, tip)) in tools.into_iter().enumerate() {
            if ui.button_tip((x + i as i32 * 32, y, 31, 12), name, self.tool == t, tip) {
                self.tool = t;
            }
        }
        let rub = self.from.is_none() && self.stamp.1 == [0];
        if ui.button_tip((x, y + 15, 40, 12), "RUB OUT", rub, "Put down nothing (E)") {
            (self.stamp, self.from) = ((1, vec![0]), None);
        }
        if ui.button_tip((x + 42, y + 15, 27, 12), "GRID", self.grid, "Show the grid: every tenth line is stronger (G)") {
            self.grid = !self.grid;
        }
        for (i, k) in [8, 16].into_iter().enumerate() {
            if ui.button_tip((x + 78 + i as i32 * 25, y + 15, 24, 12), &format!("{k}PX"), cell == k, "The size that the cart gives to use_as_sheet") {
                *cx.cell = k;
                (self.from, self.scroll) = (None, 0);
            }
        }
        let y = y + 34;
        ui.micro(x, y + 3, DIM, "WIDE");
        let by = if ui.shift() { 10 } else { 1 };
        let w = ui.arrows((x + 20, y, 42, 11), &m.w.to_string());
        ui.micro(x + 67, y + 3, DIM, "HIGH");
        let h = ui.arrows((x + 86, y, 42, 11), &m.h.to_string());
        if (w, h) != (0, 0) {
            self.keep(m);
            m.resize(m.w + w * by, m.h + h * by);
        }
        ui.micro(x, y + 15, DIM, "SHIFT: BY TEN AT A TIME");
        // What is chosen, large.
        let y = y + 26;
        ui.fill((x, y, 40, 40), 0x000000ff);
        ui.frame((x, y, 40, 40), EDGE);
        let (sw, sh) = (self.stamp.0, self.stamp.1.len() as i32 / self.stamp.0);
        let z = (38 / sw.max(sh)).max(1);
        ui.gfx.clip(x + 1, y + 1, 38, 38);
        for (i, &t) in self.stamp.1.iter().enumerate().filter(|t| *t.1 != 0) {
            let cols = (s.w / cell).max(1);
            let (i, t) = (i as i32, t as i32);
            s.draw(&mut ui.gfx, (t % cols * cell, t / cols * cell, cell, cell), (x + 1 + i % sw * z, y + 1 + i / sw * z, z, z));
        }
        ui.gfx.noclip();
        let what = if self.stamp.1 == [0] { "NOTHING".to_string() } else if self.stamp.1.len() == 1 { format!("TILE {}", self.stamp.1[0]) } else { format!("{sw} BY {sh}") };
        ui.micro(x + 46, y + 4, TEXT, &what);
        ui.micro(x + 46, y + 13, DIM, "0 IS NOTHING, AND");
        ui.micro(x + 46, y + 20, DIM, "ISN'T DRAWN");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_come_back_as_they_were() {
        let dir = std::env::temp_dir().join(format!("amigo-map-{}", std::process::id()));
        let mut m = Map::new(7, 3);
        (0..21).for_each(|i| m.set(i % 7, i / 7, (i * 12) as u8));
        m.disk = Disk::new(dir.join("m.csv"));
        m.save().unwrap();
        let r = Map::open(dir.join("m.csv")).unwrap();
        assert_eq!((r.w, r.h, r.tiles), (7, 3, m.tiles));
        // As Tiled writes them, and what isn't a map.
        for (text, want) in [
            ("1,-1,3\r\n4,5,6\r\n", Ok((3, 2, vec![1, 0, 3, 4, 5, 6]))),
            ("1, 2\n\n3, 4", Ok((2, 2, vec![1, 2, 3, 4]))),
            ("1,2\n3", Err("the rows aren't equally long")),
            ("1,256", Err("a map can only use tiles 0 to 255")),
            ("99999999999999", Err("a map can only use tiles 0 to 255")),
            ("a,b", Err("something that isn't a number")),
            ("\n", Err("the map is empty")),
        ] {
            std::fs::write(dir.join("m.csv"), text).unwrap();
            let got = Map::open(dir.join("m.csv")).map(|m| (m.w, m.h, m.tiles));
            assert_eq!(got, want.map_err(|e| format!("m.csv: {e}")), "{text}");
        }
        std::fs::remove_dir_all(&dir).ok();
    }
}
