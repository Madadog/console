//! The code editor.

use super::cargo::{tidy, Problem};
use super::disk::{write_whole, Disk};
use super::rust::{colour, look_up, sdk, Within};
use super::text::{wordy, Text};
use super::{Cx, FOOT, TOP};
use crate::input::{key, MOUSE_LEFT};
use crate::ui::{copy, paste, tone::*, truncate, wrap, Rect, Ui, W};
use std::path::{Path, PathBuf};

const GUTTER: i32 = 26;
const LINE: i32 = 9;
const LETTER: i32 = 6;
/// The first line of code, and the two lines at the bottom that explain.
const CODE_Y: i32 = TOP + 13;
const HELP_Y: i32 = FOOT - 21;
const ROWS: usize = ((HELP_Y - CODE_Y) / LINE) as usize;
const COLS: usize = ((W - GUTTER - 4) / LETTER) as usize;

struct Doc {
    disk: Disk,
    text: Text,
    /// The first line and column that are shown.
    top: usize,
    left: usize,
    /// What each line starts in the middle of, as of a version of the text.
    states: Vec<Within>,
    coloured: Option<u64>,
}

impl Doc {
    fn open(path: PathBuf) -> Result<Doc, String> {
        let mut disk = Disk::new(path);
        let b = disk.read()?;
        let text = String::from_utf8(b).map_err(|_| format!("{} isn't text", disk.name()))?;
        Ok(Doc { disk, text: Text::new(&text), top: 0, left: 0, states: Vec::new(), coloured: None })
    }

    /// Scrolls so that the caret can be seen.
    fn follow(&mut self) {
        let (l, x) = (self.text.caret.0, self.text.see(self.text.caret));
        self.top = self.top.clamp((l + 3).saturating_sub(ROWS), l.saturating_sub(2).max((l + 3).saturating_sub(ROWS)));
        self.left = if x < COLS { 0 } else { self.left.clamp((x + 8).saturating_sub(COLS), x.saturating_sub(4)) };
    }
}

/// What is open at the bottom or on top of the code.
#[derive(PartialEq, Clone, Copy)]
enum Ask {
    Nothing,
    Files,
    New,
    Find,
    Replace,
    Line,
}

/// Names that what is being typed may become.
struct Popup {
    from: usize,
    names: Vec<(String, Option<String>)>,
    sel: usize,
}

pub struct Code {
    docs: Vec<Doc>,
    cur: usize,
    ask: Ask,
    /// What is being written in the box that is open.
    line: String,
    find: String,
    swap: String,
    /// Whether the second box is being written in.
    second: bool,
    pick: usize,
    popup: Option<Popup>,
    /// A drag of the mouse selects.
    dragging: bool,
}

impl Code {
    pub fn open(p: &super::project::Project) -> Code {
        let docs = p.sources().into_iter().filter(|f| f.exists()).filter_map(|f| Doc::open(f).map_err(|e| eprintln!("amigo: {e}")).ok()).collect();
        Code {
            docs,
            cur: 0,
            ask: Ask::Nothing,
            line: String::new(),
            find: String::new(),
            swap: String::new(),
            second: false,
            pick: 0,
            popup: None,
            dragging: false,
        }
    }

    pub fn dirty(&self) -> bool {
        self.docs.iter().any(|d| d.text.dirty())
    }

    /// Everything that is open, for looking through.
    pub fn sources(&self) -> impl Iterator<Item = String> + '_ {
        self.docs.iter().map(|d| d.text.text())
    }

    pub fn save(&mut self) -> Result<Vec<PathBuf>, String> {
        let mut kept = Vec::new();
        for d in self.docs.iter_mut().filter(|d| d.text.dirty()) {
            kept.extend(d.disk.write(d.text.text().as_bytes())?);
            d.text.mark_saved();
        }
        Ok(kept)
    }

    /// Takes in what other programs have written.
    pub fn refresh(&mut self) -> Option<String> {
        let mut said = None;
        for d in self.docs.iter_mut().filter(|d| !d.text.dirty()) {
            if let Some(s) = d.disk.news().and_then(|b| String::from_utf8(b).ok()) {
                d.text.become_text(&s);
                d.text.mark_saved();
                said = Some(format!("{} was changed by another program.", d.disk.name()));
            }
        }
        said
    }

    /// Goes to a place in a file, opening it if need be.
    pub fn show(&mut self, file: &Path, line: usize, col: usize) -> bool {
        let same = |a: &Path| a == file || a.canonicalize().ok().is_some_and(|a| file.canonicalize().is_ok_and(|b| a == b));
        let i = match self.docs.iter().position(|d| same(&d.disk.path)) {
            Some(i) => i,
            None => match Doc::open(file.to_path_buf()) {
                Ok(d) => {
                    self.docs.push(d);
                    self.docs.len() - 1
                }
                Err(_) => return false,
            },
        };
        self.cur = i;
        let d = &mut self.docs[i];
        d.text.go((line, col), false);
        d.top = line.saturating_sub(ROWS / 3);
        self.ask = Ask::Nothing;
        true
    }

    /// Puts a line of code on the clipboard's place: after the last `use`.
    pub fn add_static(&mut self, code: &str) {
        let Some(d) = self.docs.first_mut() else { return };
        let t = &mut d.text;
        let top = |l: &String| l.starts_with("use ") || l.starts_with("static ") || l.starts_with("mod ");
        let at = t.lines.iter().rposition(top).map_or(0, |l| l + 1);
        let caret = t.caret;
        t.step();
        let gap = if at > 0 && t.lines[at - 1].starts_with("use ") { "\n" } else { "" };
        t.replace((at, 0), (at, 0), &format!("{gap}{code}\n"));
        t.step();
        t.caret = t.clamp((caret.0 + if caret.0 >= at { 1 + gap.len() } else { 0 }, caret.1));
    }

    /// Goes to the next problem after the caret, or the first.
    fn next_problem(&mut self, problems: &[Problem]) {
        let Some(d) = self.docs.get(self.cur) else { return };
        let here = problems.iter().position(|p| p.file == d.disk.path && (p.line, p.col) == d.text.caret);
        let next = here.map_or(0, |i| (i + 1) % problems.len());
        if let Some(p) = problems.get(next) {
            self.show(&p.file.clone(), p.line, p.col);
        }
    }

    fn open_ask(&mut self, a: Ask) {
        self.ask = if self.ask == a { Ask::Nothing } else { a };
        self.line.clear();
        self.pick = 0;
        self.second = false;
        self.popup = None;
        if let (Ask::Find | Ask::Replace, Some(d)) = (self.ask, self.docs.get(self.cur)) {
            if let Some(s) = d.text.selected().filter(|s| !s.contains('\n')) {
                self.find = s;
            }
        }
    }

    pub fn frame(&mut self, ui: &mut Ui, cx: &mut Cx) {
        if self.docs.is_empty() {
            ui.text(20, 60, TEXT, "There is no source here that can be read.");
            return;
        }
        // Boxes that are open have the keyboard.
        let ctrl = ui.ctrl() && !ui.down(key::ALT);
        for (k, a) in [(b'P', Ask::Files), (b'F', Ask::Find), (b'H', Ask::Replace), (b'L', Ask::Line)] {
            if ctrl && ui.pressed(k) {
                self.open_ask(a);
                ui.input.typed.clear();
            }
        }
        if ctrl && ui.pressed(b'E') {
            self.next_problem(cx.problems);
        }
        if self.ask == Ask::Nothing {
            self.keys(ui, cx);
        }
        self.pointer(ui);
        self.draw(ui, cx);
        self.top_bar(ui, cx);
        self.boxes(ui, cx);
    }

    // ----------------------------------------------------------------- input

    fn keys(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let d = &mut self.docs[self.cur];
        let t = &mut d.text;
        let (ctrl, shift, alt) = (ui.ctrl(), ui.shift(), ui.down(key::ALT));
        let was = (t.caret, t.version, t.anchor);
        let mut typed = false;

        // The list of names comes first.
        if let Some(p) = &mut self.popup {
            if ui.hit(key::DOWN) || ui.hit(key::UP) {
                let n = p.names.len();
                p.sel = if ui.hit(key::DOWN) { (p.sel + 1) % n } else { (p.sel + n - 1) % n };
                return;
            }
            if ui.pressed(key::TAB) && !shift {
                let (l, c) = t.caret;
                let name = p.names[p.sel].0.clone();
                let end = t.word_at((l, c)).end;
                t.step();
                t.replace((l, p.from), (l, end), &name);
                self.popup = None;
                d.follow();
                return;
            }
            if ui.pressed(key::ESCAPE) {
                self.popup = None;
                cx.escaped = true;
                return;
            }
        }

        if ctrl && !alt {
            if ui.hit(b'Z') {
                t.undo(shift);
            } else if ui.hit(b'Y') {
                t.undo(true);
            } else if ui.pressed(b'A') {
                t.go((0, 0), false);
                t.go((usize::MAX, usize::MAX), true);
            } else if ui.pressed(b'C') {
                copy(&t.take(false));
            } else if ui.pressed(b'X') {
                copy(&t.take(true));
            } else if ui.hit(b'V') {
                t.step();
                t.insert(&paste());
                t.step();
            } else if ui.hit(b'D') {
                t.double();
            } else if ui.pressed(b'/') {
                t.comment();
            } else if ui.pressed(b'T') {
                match tidy(&t.text()) {
                    Some(s) => t.become_text(&s),
                    None => cx.say("rustfmt can't set this right: is there a mistake in it, or no rustfmt?"),
                }
            } else if ui.pressed(b'G') {
                self.definition();
                return;
            }
        } else {
            for c in std::mem::take(&mut ui.input.typed) {
                t.type_char(c);
                typed = true;
            }
        }
        if ui.hit(key::ENTER) {
            t.enter();
        } else if ui.hit(key::TAB) {
            t.tab(shift);
        } else if ui.hit(key::BACKSPACE) {
            t.delete(true, ctrl);
            typed = self.popup.is_some();
        } else if ui.hit(key::DELETE) {
            t.delete(false, ctrl);
        } else if ui.hit(key::LEFT) {
            t.go_beside(true, ctrl, shift);
        } else if ui.hit(key::RIGHT) {
            t.go_beside(false, ctrl, shift);
        } else if ui.hit(key::UP) || ui.hit(key::DOWN) {
            let up = ui.hit(key::UP);
            if alt { t.shift_lines(up) } else { t.go_lines(if up { -1 } else { 1 }, shift) }
        } else if ui.hit(key::PAGE_UP) || ui.hit(key::PAGE_DOWN) {
            let by = ROWS as isize - 2;
            t.go_lines(if ui.hit(key::PAGE_UP) { -by } else { by }, shift);
        } else if ui.pressed(key::HOME) {
            if ctrl { t.go((0, 0), shift) } else { t.go_home(shift) }
        } else if ui.pressed(key::END) {
            let l = if ctrl { usize::MAX } else { t.caret.0 };
            t.go((l, usize::MAX), shift);
        }
        if (t.caret, t.version, t.anchor) != was {
            d.follow();
            self.popup = None;
            if typed {
                self.suggest();
            }
        }
    }

    /// Looks for names that start like what is before the caret.
    fn suggest(&mut self) {
        let d = &self.docs[self.cur];
        let (l, c) = d.text.caret;
        let word = d.text.word_at((l, c));
        let start = d.text.part(l, word.start..c);
        let before = d.text.part(l, 0..word.start);
        let path = before.strip_suffix("::").map(|p| p.rsplit(|c| !wordy(c)).next().unwrap_or_default().to_string());
        let enough = if path.is_some() { 1 } else { 2 };
        // Not in a comment, nor for numbers.
        let commented = before.contains("//");
        if word.end != c || start.chars().count() < enough || commented || start.starts_with(|c: char| c.is_ascii_digit()) {
            return;
        }
        let method = before.ends_with('.') && !before.ends_with("..");
        let mut names: Vec<(String, Option<String>)> = Vec::new();
        for i in sdk() {
            let fits = match &path {
                Some(p) => i.module.rsplit("::").next() == Some(p) && i.of.is_empty() || i.of == *p,
                None if method => !i.of.is_empty(),
                None => i.module.is_empty() && i.of.is_empty(),
            };
            if fits && i.name.starts_with(&start) && i.name != start && !names.iter().any(|n| n.0 == i.name) {
                names.push((i.name.clone(), Some(i.sig.clone())));
            }
        }
        // Modules of the SDK, and the words of the source itself.
        if path.is_none() && !method {
            for m in ["col", "snd", "keys", "math", "net", "res", "d3"].iter().filter(|m| m.starts_with(&start) && **m != start) {
                names.push((m.to_string(), Some(format!("mod {m}"))));
            }
        }
        let mut own = std::collections::BTreeSet::new();
        for d in &self.docs {
            for line in &d.text.lines {
                own.extend(line.split(|c| !wordy(c)).filter(|w| w.starts_with(&start) && w.len() > start.len() && w.len() > 3));
            }
        }
        let known: Vec<String> = names.iter().map(|n| n.0.clone()).collect();
        names.extend(own.into_iter().filter(|w| !known.iter().any(|n| n == w)).map(|w| (w.to_string(), None)));
        names.sort_by_key(|n| n.0.len());
        names.truncate(8);
        if !names.is_empty() {
            self.popup = Some(Popup { from: word.start, names, sel: 0 });
        }
    }

    /// Goes to where the name at the caret is declared, in this cart.
    fn definition(&mut self) {
        let d = &self.docs[self.cur];
        let w = d.text.word_at(d.text.caret);
        let name = d.text.part(d.text.caret.0, w);
        if name.is_empty() {
            return;
        }
        for (i, d) in self.docs.iter().enumerate() {
            for (l, line) in d.text.lines.iter().enumerate() {
                for word in ["fn", "struct", "enum", "const", "static", "trait", "type", "mod", "macro_rules!", "static mut", "union"] {
                    let start = format!("{word} {name}");
                    let Some(at) = line.find(&start) else { continue };
                    let clear = !line[at + start.len()..].starts_with(wordy) && !line[..at].ends_with(wordy) && !line[..at].contains("//");
                    if clear {
                        let col = line[..at].chars().count() + word.len() + 1;
                        let path = self.docs[i].disk.path.clone();
                        self.show(&path, l, col);
                        return;
                    }
                }
            }
        }
    }

    fn pointer(&mut self, ui: &mut Ui) {
        let area: Rect = (0, CODE_Y, W - 5, ROWS as i32 * LINE);
        let d = &mut self.docs[self.cur];
        if ui.over((0, CODE_Y, W, ROWS as i32 * LINE)) && ui.input.wheel != 0 && self.ask != Ask::Files {
            let to = d.top as i32 - ui.input.wheel * 3;
            d.top = to.clamp(0, d.text.lines.len() as i32 - 1) as usize;
        }
        if self.ask == Ask::Files || self.ask == Ask::New {
            return;
        }
        let (mx, my) = ui.input.mouse;
        let l = (d.top as i32 + (my - CODE_Y).div_euclid(LINE)).clamp(0, d.text.lines.len() as i32 - 1) as usize;
        let x = ((mx - GUTTER + LETTER / 2).div_euclid(LETTER) + d.left as i32).max(0) as usize;
        let at = (l, d.text.unsee(l, x));
        if ui.click(area) {
            self.popup = None;
            self.ask = Ask::Nothing;
            if ui.ctrl() {
                d.text.go(at, false);
                return self.definition();
            }
            d.text.go(at, ui.shift());
            self.dragging = !ui.doubled;
            if ui.doubled {
                let w = d.text.word_at(at);
                d.text.go((l, w.start), false);
                d.text.go((l, w.end), true);
            }
        } else if self.dragging && ui.input.mouse_buttons & MOUSE_LEFT != 0 {
            if at != d.text.caret {
                d.text.go(at, true);
                if !(CODE_Y..HELP_Y).contains(&my) {
                    d.follow();
                }
            }
        } else {
            self.dragging = false;
        }
    }

    // --------------------------------------------------------------- drawing

    fn draw(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let d = &mut self.docs[self.cur];
        let rust = d.disk.path.extension().is_some_and(|x| x == "rs");
        let mut cols = Vec::new();
        if d.coloured != Some(d.text.version) {
            d.states.clear();
            let mut w = Within::Code;
            for l in &d.text.lines {
                d.states.push(w);
                if rust {
                    w = colour(l, w, &mut cols);
                }
            }
            d.coloured = Some(d.text.version);
        }
        d.top = ui.scrollbar(1, (W - 5, CODE_Y, 5, ROWS as i32 * LINE), d.top, ROWS, d.text.lines.len() + ROWS / 2).min(d.text.lines.len() - 1);
        ui.fill((0, CODE_Y - 1, GUTTER - 3, HELP_Y - CODE_Y + 1), DEEP);
        let sel = d.text.selection();
        let pair = d.text.brackets();
        let find = matches!(self.ask, Ask::Find | Ask::Replace) && !self.find.is_empty();
        for r in 0..ROWS {
            let l = d.top + r;
            let Some(line) = d.text.lines.get(l) else { break };
            let y = CODE_Y + r as i32 * LINE;
            let here = l == d.text.caret.0;
            let to_x = |see: usize| GUTTER + (see as i32 - d.left as i32) * LETTER;
            if here && sel.is_none() {
                ui.fill((GUTTER - 3, y - 1, W, LINE), PANEL);
            }
            // What is selected, and what is looked for.
            let mark = |ui: &mut Ui, a: usize, b: usize, c: u32| {
                let (x0, x1) = (to_x(d.text.see((l, a))).max(GUTTER - 1), to_x(d.text.see((l, b))));
                ui.fill((x0, y - 1, (x1 - x0).max(0), LINE), c);
            };
            if find {
                let low = self.find.to_lowercase();
                let exact = self.find.chars().any(char::is_uppercase);
                let hay = if exact { line.clone() } else { line.to_ascii_lowercase() };
                for (i, m) in hay.match_indices(if exact { &self.find } else { &low }) {
                    let a = line[..i].chars().count();
                    mark(ui, a, a + m.chars().count(), 0x6b5a2aff);
                }
            }
            if let Some((a, b)) = sel.filter(|(a, b)| a.0 <= l && l <= b.0) {
                let from = if a.0 == l { a.1 } else { 0 };
                let to = if b.0 == l { b.1 } else { d.text.line_len(l) };
                mark(ui, from, to, 0x2f5f86ff);
                if b.0 != l {
                    // The end of the line too.
                    let x = to_x(d.text.see((l, to))).max(GUTTER - 1);
                    ui.fill((x, y - 1, 3, LINE), 0x2f5f86ff);
                }
            }
            for p in pair.iter().flat_map(|p| [p.0, p.1]).filter(|p| p.0 == l) {
                mark(ui, p.1, p.1 + 1, EDGE);
            }
            if rust {
                colour(line, d.states[l], &mut cols);
            } else {
                cols.clear();
                cols.resize(line.chars().count(), if line.trim_start().starts_with('#') { DIM } else if line.starts_with('[') { SKY } else { TEXT });
            }
            // Runs of one colour at a time.
            let mut see = 0;
            let (mut run, mut run_x, mut run_c) = (String::new(), 0, 0);
            for (i, ch) in line.chars().enumerate() {
                let next = if ch == '\t' { (see / super::text::TAB + 1) * super::text::TAB } else { see + 1 };
                if see >= d.left && see < d.left + COLS + 1 {
                    if cols[i] != run_c || run.is_empty() {
                        if !run.is_empty() {
                            ui.text(run_x, y, run_c, &run);
                            run.clear();
                        }
                        (run_x, run_c) = (to_x(see), cols[i]);
                    }
                    (see..next).for_each(|_| run.push(if ch == '\t' { ' ' } else { ch }));
                }
                see = next;
            }
            if !run.is_empty() {
                ui.text(run_x, y, run_c, &run);
            }
            // The gutter, with what the compiler said.
            let bad = cx.problems.iter().filter(|p| p.line == l && p.file == d.disk.path);
            let worst = bad.clone().find(|p| p.error).or(bad.clone().next());
            if let Some(p) = worst {
                ui.fill((0, y - 1, GUTTER - 3, LINE), if p.error { 0x8c2f3bff } else { 0x7a6224ff });
            }
            for p in bad {
                let end = p.end.min(line.chars().count()).max(p.col + 1);
                let (x0, x1) = (to_x(d.text.see((l, p.col))), to_x(d.text.see((l, end))).max(to_x(p.col + 1)));
                for x in x0.max(GUTTER)..x1 {
                    ui.gfx.pset(x, y + 7 + (x / 2) % 2, if p.error { BAD } else { ACCENT });
                }
            }
            let n = (l + 1).to_string();
            ui.micro_right(GUTTER - 6, y + 1, if here { TEXT } else if worst.is_some() { SOFT } else { 0x5a5e7cff }, &n);
            if here && self.ask == Ask::Nothing && ((ui.t / 24).is_multiple_of(2) || self.dragging) {
                let x = to_x(d.text.see(d.text.caret));
                ui.fill((x - 1, y - 1, 1, LINE), ACCENT);
            }
        }
        self.help(ui, cx);
        self.draw_popup(ui);
    }

    /// The two lines at the bottom: what is wrong on this line, or what the
    /// function being called wants.
    fn help(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui.fill((0, HELP_Y, W, FOOT - HELP_Y), BAR);
        let d = &self.docs[self.cur];
        let t = &d.text;
        let here = |p: &&Problem| p.file == d.disk.path && p.line == t.caret.0;
        if let Some(p) = cx.problems.iter().find(|p| here(p) && p.error).or(cx.problems.iter().find(here)) {
            for (i, l) in wrap(&p.message, 78).iter().take(2).enumerate() {
                ui.text(4, HELP_Y + 2 + i as i32 * LINE, if p.error { BAD } else { ACCENT }, l);
            }
            return;
        }
        // The word at the caret, or the call that the caret is in.
        let known = |at: (usize, usize)| {
            let w = t.word_at(at);
            look_up(&t.part(at.0, w.clone()), &t.part(at.0, 0..w.start))
        };
        let (l, c) = t.caret;
        let mut item = known((l, c));
        if item.is_none() {
            let line: Vec<char> = t.lines[l].chars().take(c).collect();
            let mut depth = 0;
            for (i, ch) in line.iter().enumerate().rev() {
                match ch {
                    ')' => depth += 1,
                    '(' if depth > 0 => depth -= 1,
                    '(' => {
                        item = known((l, i.saturating_sub(if i > 0 && line[i - 1] == '!' { 2 } else { 0 })));
                        break;
                    }
                    _ => {}
                }
            }
        }
        if let Some(i) = item {
            let sig = if i.module.is_empty() { i.sig.clone() } else { format!("{}  in {}", i.sig, i.module) };
            ui.text(4, HELP_Y + 2, SKY, &truncate(&sig, 78));
            ui.text(4, HELP_Y + 2 + LINE, SOFT, &truncate(&i.about, 78));
        } else {
            let keys = if (ui.t / 600).is_multiple_of(2) {
                ["F5 RUN    CTRL+S SAVE    CTRL+P FILES    CTRL+F FIND    CTRL+H REPLACE    CTRL+L LINE", "CTRL+E NEXT PROBLEM    CTRL+T TIDY UP    CTRL+/ COMMENT    CTRL+G DECLARATION"]
            } else {
                ["CTRL+Z UNDO    CTRL+Y REDO    CTRL+D DOUBLE THE LINE    ALT+UP/DOWN MOVE THE LINE", "WHAT THE CONSOLE HAS IS EXPLAINED HERE WHEN THE CARET IS ON IT, SUCH AS ON CIRCFILL"]
            };
            ui.micro(4, HELP_Y + 4, DIM, keys[0]);
            ui.micro(4, HELP_Y + 13, DIM, keys[1]);
        }
    }

    fn draw_popup(&mut self, ui: &mut Ui) {
        let Some(p) = &self.popup else { return };
        let d = &self.docs[self.cur];
        let (l, _) = d.text.caret;
        let x = GUTTER + (d.text.see((l, p.from)) as i32 - d.left as i32) * LETTER;
        let row = (l as i32 - d.top as i32) * LINE + CODE_Y;
        let n = p.names.len() as i32;
        let w = p.names.iter().map(|n| n.0.chars().count()).max().unwrap_or(0) as i32 * LETTER + 6;
        let h = n * LINE + 3;
        let y = if row + LINE + h > HELP_Y { row - h - 1 } else { row + LINE };
        let x = x.min(W - w - 4);
        ui.fill((x - 3, y, w, h), BAR);
        ui.frame((x - 3, y, w, h), EDGE);
        let names = p.names.clone();
        for (i, (name, sig)) in names.iter().enumerate() {
            let at = y + 2 + i as i32 * LINE;
            if i == p.sel {
                ui.fill((x - 2, at - 1, w - 2, LINE), HILITE);
            }
            ui.text(x, at, if sig.is_some() { TEXT } else { SOFT }, name);
        }
        // What it is goes to the bottom.
        ui.fill((0, HELP_Y, W, FOOT - HELP_Y), BAR);
        if let Some(sig) = &names[p.sel].1 {
            ui.text(4, HELP_Y + 2, SKY, &truncate(sig, 78));
        }
        ui.micro(4, HELP_Y + 13, DIM, "TAB TAKES IT    UP/DOWN OTHERS    ESC CLOSES");
    }

    fn top_bar(&mut self, ui: &mut Ui, cx: &mut Cx) {
        ui.fill((0, TOP, W, 11), PANEL);
        let d = &self.docs[self.cur];
        let name = format!("{}{}", cx.project.short(&d.disk.path), if d.text.dirty() { " *" } else { "" });
        let w = name.chars().count() as i32 * 4 + 14;
        if ui.button_tip((2, TOP + 1, w, 9), &name, self.ask == Ask::Files, "All files of this cart (Ctrl+P)") {
            self.open_ask(Ask::Files);
        }
        let caret = self.docs[self.cur].text.caret;
        ui.micro_right(W - 4, TOP + 3, DIM, &format!("{}:{}", caret.0 + 1, caret.1 + 1));
        let errors = cx.problems.iter().filter(|p| p.error).count();
        let warnings = cx.problems.len() - errors;
        if !cx.problems.is_empty() {
            let mut s = Vec::new();
            for (n, what) in [(errors, "ERROR"), (warnings, "WARNING")] {
                if n > 0 {
                    s.push(format!("{n} {what}{}", if n == 1 { "" } else { "S" }));
                }
            }
            let s = s.join(", ");
            let w = s.len() as i32 * 4 + 8;
            if ui.button_tip((W - 44 - w, TOP + 1, w, 9), &s, errors > 0, "Go to the next one (Ctrl+E)") {
                self.next_problem(cx.problems);
            }
        }
    }

    // ----------------------------------------------------------------- boxes

    fn boxes(&mut self, ui: &mut Ui, cx: &mut Cx) {
        let enter = ui.pressed(key::ENTER);
        if self.ask != Ask::Nothing && ui.pressed(key::ESCAPE) {
            self.ask = Ask::Nothing;
            cx.escaped = true;
        }
        match self.ask {
            Ask::Nothing => {}
            Ask::Line => {
                ui.panel((W / 2 - 80, TOP + 14, 160, 18), BAR);
                ui.micro(W / 2 - 74, TOP + 21, SOFT, "GO TO LINE");
                ui.field((W / 2 - 28, TOP + 17, 104, 12), &mut self.line, 7, true);
                if enter {
                    if let Ok(n) = self.line.trim().parse::<usize>() {
                        let path = self.docs[self.cur].disk.path.clone();
                        self.show(&path, n.saturating_sub(1), 0);
                    }
                    self.ask = Ask::Nothing;
                }
            }
            Ask::Find | Ask::Replace => self.find_box(ui, cx, enter),
            Ask::Files => self.files_box(ui, cx, enter),
            Ask::New => {
                ui.panel((W / 2 - 110, TOP + 14, 220, 30), BAR);
                ui.micro(W / 2 - 104, TOP + 18, SOFT, "NEW SOURCE FILE IN SRC/, WITHOUT .RS");
                ui.field((W / 2 - 104, TOP + 27, 208, 12), &mut self.line, 30, true);
                if enter {
                    self.new_file(cx);
                }
            }
        }
    }

    fn new_file(&mut self, cx: &mut Cx) {
        let name = self.line.trim().trim_end_matches(".rs").to_string();
        let good = name.starts_with(|c: char| c.is_ascii_lowercase()) && name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !good || ["main", "lib", "mod"].contains(&name.as_str()) {
            return cx.say("Small letters, digits and _ only, please.");
        }
        let path = cx.project.dir.join("src").join(format!("{name}.rs"));
        if !path.exists() {
            if let Err(e) = write_whole(&path, b"use amigo_sdk::*;\n\n") {
                return cx.say(e);
            }
            // It is part of the cart once lib.rs says so.
            self.add_static(&format!("mod {name};"));
            cx.say(format!("Made src/{name}.rs, and added \"mod {name};\" to lib.rs."));
        }
        self.show(&path, 2, 0);
    }

    fn files_box(&mut self, ui: &mut Ui, cx: &mut Cx, enter: bool) {
        const TALL: usize = 16;
        let mut all: Vec<(String, PathBuf)> = cx.project.sources().into_iter().map(|p| (cx.project.short(&p), p)).collect();
        for d in &self.docs {
            if !all.iter().any(|f| f.1 == d.disk.path) {
                all.push((cx.project.short(&d.disk.path), d.disk.path.clone()));
            }
        }
        let want = self.line.to_lowercase();
        all.retain(|f| f.0.to_lowercase().contains(&want));
        self.pick = self.pick.min(all.len());
        let from = self.pick.saturating_sub(TALL - 1);
        let r = (2, TOP + 11, 230, 30 + TALL.min(all.len() + 1) as i32 * 10);
        ui.panel(r, BAR);
        if ui.field((r.0 + 4, r.1 + 4, r.2 - 8, 12), &mut self.line, 40, true) {
            self.pick = 0;
        }
        if ui.hit(key::DOWN) {
            self.pick = (self.pick + 1).min(all.len());
        }
        if ui.hit(key::UP) {
            self.pick = self.pick.saturating_sub(1);
        }
        let mut chosen = enter.then_some(self.pick);
        for i in from..(all.len() + 1).min(from + TALL) {
            let at = (r.0 + 4, r.1 + 20 + (i - from) as i32 * 10, r.2 - 8, 10);
            if ui.over(at) && (ui.clicked || ui.input.motion != (0.0, 0.0)) {
                self.pick = i;
            }
            if i == self.pick {
                ui.fill(at, HILITE);
            }
            match all.get(i) {
                Some((name, p)) => {
                    let star = self.docs.iter().any(|d| d.disk.path == *p && d.text.dirty());
                    ui.text(at.0 + 3, at.1 + 1, TEXT, &truncate(&format!("{name}{}", if star { " *" } else { "" }), 36));
                }
                None => {
                    ui.text(at.0 + 3, at.1 + 1, ACCENT, "+ new file");
                }
            }
            if ui.click(at) {
                chosen = Some(i);
            }
        }
        if let Some(i) = chosen {
            match all.get(i) {
                Some((_, p)) => {
                    let open = self.docs.iter().position(|d| d.disk.path == *p);
                    match open {
                        // Back to where one was in it.
                        Some(i) => (self.cur, self.ask) = (i, Ask::Nothing),
                        None => drop(self.show(p, 0, 0)),
                    }
                }
                None => self.open_ask(Ask::New),
            }
        } else if ui.clicked && !ui.over(r) && !ui.over((0, TOP, 200, 11)) {
            self.ask = Ask::Nothing;
        }
    }

    fn find_box(&mut self, ui: &mut Ui, cx: &mut Cx, enter: bool) {
        let both = self.ask == Ask::Replace;
        let r = (W - 226, TOP + 14, 218, if both { 33 } else { 18 });
        ui.panel(r, BAR);
        ui.micro(r.0 + 5, r.1 + 7, SOFT, "FIND");
        if ui.click((r.0 + 40, r.1 + 3, 174, 12)) {
            self.second = false;
        }
        let changed = ui.field((r.0 + 40, r.1 + 3, 174, 12), &mut self.find, 60, !self.second);
        if both {
            ui.micro(r.0 + 5, r.1 + 22, SOFT, "REPLACE");
            if ui.click((r.0 + 40, r.1 + 18, 174, 12)) {
                self.second = true;
            }
            ui.field((r.0 + 40, r.1 + 18, 174, 12), &mut self.swap, 60, self.second);
            if ui.pressed(key::TAB) {
                self.second = !self.second;
            }
        }
        let d = &mut self.docs[self.cur];
        let go = |d: &mut Doc, back: bool| {
            let Some((a, b)) = d.text.find(&self.find, back) else { return false };
            d.text.go(a, false);
            d.text.go(b, true);
            d.follow();
            true
        };
        let on_it = |d: &Doc| {
            d.text.selected().is_some_and(|s| s == self.find || !self.find.chars().any(char::is_uppercase) && s.to_ascii_lowercase() == self.find)
        };
        if changed {
            // From the start of what was found so far.
            let from = d.text.selection().map_or(d.text.caret, |s| s.0);
            d.text.go(from, false);
            go(d, false);
        } else if enter && self.second && ui.ctrl() {
            d.text.step();
            let (mut n, mut last) = (0, None);
            d.text.go((0, 0), false);
            while let Some((a, b)) = d.text.find(&self.find, false).filter(|f| last.is_none_or(|l| f.0 >= l)) {
                d.text.replace(a, b, &self.swap);
                last = Some(d.text.caret);
                n += 1;
                // What comes in may have what is looked for in it.
                if n > 100_000 {
                    break;
                }
            }
            d.text.step();
            cx.say(format!("Replaced {n}."));
        } else if enter && self.second {
            if on_it(d) {
                d.text.step();
                d.text.insert(&self.swap);
                d.text.step();
            }
            go(d, false);
        } else if enter && !self.find.is_empty() && !go(d, ui.shift()) {
            cx.say("It isn't in this file.");
        }
        if both {
            cx.hint = Some("ENTER REPLACES AND GOES ON    CTRL+ENTER ALL OF THEM    TAB THE OTHER BOX    ESC CLOSES".into());
        } else {
            cx.hint = Some("ENTER NEXT    SHIFT+ENTER BEFORE    ESC CLOSES".into());
        }
    }
}
