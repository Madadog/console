//! A text that is being edited: its lines, where the caret is, and how to undo.
//! Columns count letters, not bytes.

use std::ops::Range;

/// A line and a column.
pub type Pos = (usize, usize);

#[derive(Clone)]
struct Edit {
    at: Pos,
    removed: String,
    added: String,
    /// Edits with the same number are undone together.
    group: u32,
    caret: Pos,
}

pub struct Text {
    pub lines: Vec<String>,
    pub caret: Pos,
    /// The other end of what is selected.
    pub anchor: Option<Pos>,
    /// The column to keep to when going up and down.
    want: Option<usize>,
    done: Vec<Edit>,
    undone: Vec<Edit>,
    group: u32,
    /// Typing goes on from here, as one edit.
    typing: Option<Pos>,
    /// Counts changes.
    pub version: u64,
    /// The version that is on disk.
    saved: u64,
    /// The file ends its lines in the way of Windows.
    crlf: bool,
}

fn byte(s: &str, col: usize) -> usize {
    s.char_indices().nth(col).map_or(s.len(), |c| c.0)
}

fn len(s: &str) -> usize {
    s.chars().count()
}

/// Whether a letter can be in a name.
pub fn wordy(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

pub const TAB: usize = 4;

impl Text {
    pub fn new(s: &str) -> Text {
        let crlf = s.contains("\r\n");
        let lines = s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l).to_string()).collect();
        Text {
            lines,
            caret: (0, 0),
            anchor: None,
            want: None,
            done: Vec::new(),
            undone: Vec::new(),
            group: 0,
            typing: None,
            version: 0,
            saved: 0,
            crlf,
        }
    }

    pub fn text(&self) -> String {
        self.lines.join(if self.crlf { "\r\n" } else { "\n" })
    }

    pub fn dirty(&self) -> bool {
        self.version != self.saved
    }

    pub fn mark_saved(&mut self) {
        self.saved = self.version;
        self.typing = None;
    }

    pub fn clamp(&self, (l, c): Pos) -> Pos {
        let l = l.min(self.lines.len() - 1);
        (l, c.min(len(&self.lines[l])))
    }

    pub fn line_len(&self, l: usize) -> usize {
        len(&self.lines[l])
    }

    fn slice(&self, a: Pos, b: Pos) -> String {
        if a.0 == b.0 {
            let s = &self.lines[a.0];
            return s[byte(s, a.1)..byte(s, b.1)].to_string();
        }
        let first = &self.lines[a.0];
        let mut out = first[byte(first, a.1)..].to_string();
        for l in &self.lines[a.0 + 1..b.0] {
            out.push('\n');
            out.push_str(l);
        }
        let last = &self.lines[b.0];
        out.push('\n');
        out.push_str(&last[..byte(last, b.1)]);
        out
    }

    /// Where `s` ends if it starts at `a`.
    fn after(a: Pos, s: &str) -> Pos {
        match s.rsplit_once('\n') {
            Some((head, last)) => (a.0 + head.matches('\n').count() + 1, len(last)),
            None => (a.0, a.1 + len(s)),
        }
    }

    fn splice(&mut self, a: Pos, b: Pos, s: &str) {
        let head = self.lines[a.0][..byte(&self.lines[a.0], a.1)].to_string();
        let tail = self.lines[b.0][byte(&self.lines[b.0], b.1)..].to_string();
        let whole = format!("{head}{s}{tail}");
        self.lines.splice(a.0..=b.0, whole.split('\n').map(str::to_string));
        self.version += 1;
    }

    /// Puts `s` in the place of what is between two places. The caret is after it.
    pub fn replace(&mut self, a: Pos, b: Pos, s: &str) {
        let (a, b) = (self.clamp(a.min(b)), self.clamp(a.max(b)));
        let s = s.replace("\r\n", "\n");
        let edit = Edit { at: a, removed: self.slice(a, b), added: s.clone(), group: self.group, caret: self.caret };
        self.splice(a, b, &s);
        self.done.push(edit);
        self.undone.clear();
        self.caret = Text::after(a, &s);
        self.anchor = None;
        self.want = None;
    }

    /// What comes now is undone apart from what came before.
    pub fn step(&mut self) {
        self.group += 1;
        self.typing = None;
    }

    pub fn undo(&mut self, forward: bool) -> bool {
        self.typing = None;
        let (from, to) = if forward { (&mut self.undone, &mut self.done) } else { (&mut self.done, &mut self.undone) };
        let Some(group) = from.last().map(|e| e.group) else { return false };
        let mut edits = Vec::new();
        while from.last().is_some_and(|e| e.group == group) {
            let e = from.pop().unwrap();
            to.push(e.clone());
            edits.push(e);
        }
        for e in edits {
            let (gone, back) = if forward { (&e.removed, &e.added) } else { (&e.added, &e.removed) };
            self.splice(e.at, Text::after(e.at, gone), back);
            self.caret = if forward { Text::after(e.at, back) } else { e.caret };
        }
        (self.anchor, self.want) = (None, None);
        true
    }

    /// What is selected, from its start to its end.
    pub fn selection(&self) -> Option<(Pos, Pos)> {
        let a = self.anchor?;
        (a != self.caret).then(|| (a.min(self.caret), a.max(self.caret)))
    }

    pub fn selected(&self) -> Option<String> {
        self.selection().map(|(a, b)| self.slice(a, b))
    }

    /// Writes over what is selected.
    pub fn insert(&mut self, s: &str) {
        let (a, b) = self.selection().unwrap_or((self.caret, self.caret));
        self.replace(a, b, s);
    }

    /// A letter from the keyboard. Those in a row are one edit, up to a space.
    pub fn type_char(&mut self, c: char) {
        if self.typing != Some(self.caret) || self.anchor.is_some() || c == ' ' {
            self.step();
        }
        // A bracket that closes goes back to where its line belongs.
        if matches!(c, '}' | ')' | ']') && self.selection().is_none() {
            let (l, col) = self.caret;
            let line = &self.lines[l];
            if col > 0 && col == len(line) && line.chars().all(|c| c == ' ') {
                let to = self.opener(self.caret).map_or(col, |o| self.indent(o.0));
                if to < col {
                    self.replace((l, to), (l, col), "");
                }
            }
        }
        self.insert(c.encode_utf8(&mut [0; 4]));
        self.typing = Some(self.caret);
    }

    /// How far a line is indented.
    pub fn indent(&self, l: usize) -> usize {
        self.lines[l].chars().take_while(|c| *c == ' ' || *c == '\t').count()
    }

    /// The bracket that is still open before a place. Doesn't mind strings.
    fn opener(&self, (l, c): Pos) -> Option<Pos> {
        let mut depth = 0;
        for l in (0..=l).rev().take(400) {
            let line: Vec<char> = self.lines[l].chars().take(if l == self.caret.0 { c } else { usize::MAX }).collect();
            for (i, ch) in line.iter().enumerate().rev() {
                match ch {
                    '}' | ')' | ']' => depth += 1,
                    '{' | '(' | '[' if depth == 0 => return Some((l, i)),
                    '{' | '(' | '[' => depth -= 1,
                    _ => {}
                }
            }
        }
        None
    }

    /// The bracket that belongs to the one at or before the caret, and that one.
    pub fn brackets(&self) -> Option<(Pos, Pos)> {
        let (l, c) = self.caret;
        let at = |p: Pos| self.lines[p.0].chars().nth(p.1);
        let here = [Some((l, c)), c.checked_sub(1).map(|c| (l, c))];
        let p = here.into_iter().flatten().find(|p| at(*p).is_some_and(|c| "(){}[]".contains(c)))?;
        let open = at(p).is_some_and(|c| "({[".contains(c));
        let mut depth = 0;
        let span: Box<dyn Iterator<Item = usize>> = if open { Box::new(l..self.lines.len().min(l + 400)) } else { Box::new((l.saturating_sub(400)..=l).rev()) };
        for l in span {
            let mut line: Vec<(usize, char)> = self.lines[l].chars().enumerate().collect();
            if !open {
                line.reverse();
            }
            for (i, ch) in line {
                if l == p.0 && (open && i < p.1 || !open && i > p.1) {
                    continue;
                }
                match ch {
                    '(' | '{' | '[' => depth += 1,
                    ')' | '}' | ']' => depth -= 1,
                    _ => continue,
                }
                if depth == 0 {
                    return Some((p, (l, i)));
                }
            }
        }
        None
    }

    pub fn enter(&mut self) {
        self.step();
        if let Some((a, b)) = self.selection() {
            self.replace(a, b, "");
        }
        let (l, c) = self.caret;
        let line: Vec<char> = self.lines[l].chars().collect();
        let ind = self.indent(l).min(c);
        let before = line[..c].iter().rev().find(|c| !c.is_whitespace());
        let deeper = before.is_some_and(|c| "{([".contains(*c));
        let closes = line.get(c).is_some_and(|c| "})]".contains(*c));
        let pad = " ".repeat(ind);
        if deeper && closes {
            self.insert(&format!("\n{pad}    \n{pad}"));
            self.caret = (l + 1, ind + TAB);
        } else {
            self.insert(&format!("\n{pad}{}", if deeper { "    " } else { "" }));
        }
    }

    pub fn delete(&mut self, back: bool, word: bool) {
        if self.selection().is_none() {
            let from = self.caret;
            let (l, c) = from;
            let lead = back && !word && c > 0 && c <= self.indent(l) && self.lines[l].starts_with(' ');
            let to = if lead { (l, (c - 1) / TAB * TAB) } else { self.beside(from, back, word) };
            if to == from {
                return;
            }
            if self.typing != Some(from) {
                self.step();
            }
            self.anchor = Some(to);
        } else {
            self.step();
        }
        self.insert("");
        self.typing = Some(self.caret);
    }

    /// The place next to another, or a word further.
    fn beside(&self, (l, c): Pos, back: bool, word: bool) -> Pos {
        if back && c == 0 {
            return if l == 0 { (0, 0) } else { (l - 1, self.line_len(l - 1)) };
        }
        if !back && c == self.line_len(l) {
            return if l + 1 == self.lines.len() { (l, c) } else { (l + 1, 0) };
        }
        if !word {
            return (l, if back { c - 1 } else { c + 1 });
        }
        let line: Vec<char> = self.lines[l].chars().collect();
        let kind = |c: char| if c.is_whitespace() { 0 } else if wordy(c) { 1 } else { 2 };
        let mut c = c;
        if back {
            while c > 0 && kind(line[c - 1]) == 0 {
                c -= 1;
            }
            let k = line[..c].last().map(|c| kind(*c));
            while c > 0 && Some(kind(line[c - 1])) == k {
                c -= 1;
            }
        } else {
            let k = kind(line[c]);
            while c < line.len() && k != 0 && kind(line[c]) == k {
                c += 1;
            }
            while c < line.len() && kind(line[c]) == 0 {
                c += 1;
            }
        }
        (l, c)
    }

    /// Moves the caret. With `keep`, what it passes over is selected.
    pub fn go(&mut self, to: Pos, keep: bool) {
        if keep {
            self.anchor.get_or_insert(self.caret);
        } else {
            self.anchor = None;
        }
        self.caret = self.clamp(to);
        self.want = None;
    }

    pub fn go_beside(&mut self, back: bool, word: bool, keep: bool) {
        let to = match self.selection() {
            Some((a, b)) if !keep && !word => if back { a } else { b },
            _ => self.beside(self.caret, back, word),
        };
        self.go(to, keep);
    }

    pub fn go_lines(&mut self, by: isize, keep: bool) {
        let want = self.want.unwrap_or(self.see(self.caret));
        let l = self.caret.0 as isize + by;
        let to = if l < 0 {
            (0, 0)
        } else if l as usize >= self.lines.len() {
            (usize::MAX, usize::MAX)
        } else {
            (l as usize, self.unsee(l as usize, want))
        };
        self.go(to, keep);
        self.want = Some(want);
    }

    /// The start of the line, or of what is on it.
    pub fn go_home(&mut self, keep: bool) {
        let (l, c) = self.caret;
        let ind = self.indent(l);
        self.go((l, if c == ind { 0 } else { ind }), keep);
    }

    /// The column on the screen of a place in the text.
    pub fn see(&self, (l, c): Pos) -> usize {
        self.lines[l].chars().take(c).fold(0, |x, ch| if ch == '\t' { (x / TAB + 1) * TAB } else { x + 1 })
    }

    /// The place in line `l` that is at a column on the screen.
    pub fn unsee(&self, l: usize, want: usize) -> usize {
        let mut x = 0;
        for (i, ch) in self.lines[l].chars().enumerate() {
            let next = if ch == '\t' { (x / TAB + 1) * TAB } else { x + 1 };
            if next > want {
                return i;
            }
            x = next;
        }
        self.line_len(l)
    }

    /// The word around a place.
    pub fn word_at(&self, (l, c): Pos) -> Range<usize> {
        let line: Vec<char> = self.lines[l].chars().collect();
        let mut a = c.min(line.len());
        let mut b = a;
        while a > 0 && wordy(line[a - 1]) {
            a -= 1;
        }
        while b < line.len() && wordy(line[b]) {
            b += 1;
        }
        a..b
    }

    pub fn part(&self, l: usize, r: Range<usize>) -> String {
        self.lines[l].chars().skip(r.start).take(r.len()).collect()
    }

    /// The lines that are selected, or the one with the caret.
    fn chosen(&self) -> (usize, usize) {
        match self.selection() {
            // Not a line of which nothing is selected.
            Some((a, b)) => (a.0, if b.1 == 0 && b.0 > a.0 { b.0 - 1 } else { b.0 }),
            None => (self.caret.0, self.caret.0),
        }
    }

    /// Does something to each chosen line: put `Ok(text)` in front of it at a
    /// column, or take that many letters away there.
    fn each_line(&mut self, f: impl Fn(&Text, usize) -> Option<(usize, Result<String, usize>)>) {
        self.step();
        let (first, last) = self.chosen();
        let (mut caret, mut anchor) = (self.caret, self.anchor);
        for l in first..=last {
            let Some((c, what)) = f(self, l) else { continue };
            let by = match &what {
                Ok(s) => len(s) as isize,
                Err(n) => -(*n as isize),
            };
            match what {
                Ok(s) => self.replace((l, c), (l, c), &s),
                Err(n) => self.replace((l, c), (l, c + n), ""),
            }
            for p in [Some(&mut caret), anchor.as_mut()].into_iter().flatten() {
                if p.0 == l && p.1 >= c && !(p.1 == 0 && first != last) {
                    p.1 = (p.1 as isize + by).max(c as isize) as usize;
                }
            }
        }
        (self.caret, self.anchor) = (self.clamp(caret), anchor.map(|a| self.clamp(a)));
    }

    pub fn tab(&mut self, back: bool) {
        if back {
            self.each_line(|t, l| {
                let n = t.lines[l].chars().take(TAB).take_while(|c| *c == ' ').count();
                if t.lines[l].starts_with('\t') { Some((0, Err(1))) } else { (n > 0).then_some((0, Err(n))) }
            });
        } else if self.selection().is_some_and(|(a, b)| a.0 != b.0) {
            self.each_line(|t, l| (!t.lines[l].is_empty()).then(|| (0, Ok("    ".into()))));
        } else {
            self.step();
            let at = self.selection().map_or(self.caret, |s| s.0);
            self.insert(&" ".repeat(TAB - self.see(at) % TAB));
        }
    }

    /// Makes the chosen lines comments, or takes that back.
    pub fn comment(&mut self) {
        let (a, b) = self.chosen();
        let full: Vec<usize> = (a..=b).filter(|&l| !self.lines[l].trim().is_empty()).collect();
        let all = !full.is_empty() && full.iter().all(|&l| self.lines[l].trim_start().starts_with("//"));
        let ind = full.iter().map(|&l| self.indent(l)).min().unwrap_or(0);
        self.each_line(|t, l| {
            if t.lines[l].trim().is_empty() {
                None
            } else if all {
                Some((t.indent(l), Err(if t.lines[l].trim_start().starts_with("// ") { 3 } else { 2 })))
            } else {
                Some((ind, Ok("// ".into())))
            }
        });
    }

    /// Moves the chosen lines up or down by one.
    pub fn shift_lines(&mut self, up: bool) {
        let (a, b) = self.chosen();
        if up && a == 0 || !up && b + 1 >= self.lines.len() {
            return;
        }
        self.step();
        let (caret, anchor) = (self.caret, self.anchor);
        let (from, to) = if up { (a - 1, b) } else { (a, b + 1) };
        let mut lines = self.lines[from..=to].to_vec();
        if up { lines.rotate_left(1) } else { lines.rotate_right(1) }
        self.replace((from, 0), (to, usize::MAX), &lines.join("\n"));
        let by = |p: Pos| (if up { p.0 - 1 } else { p.0 + 1 }, p.1);
        (self.caret, self.anchor) = (self.clamp(by(caret)), anchor.map(|a| self.clamp(by(a))));
    }

    /// Writes the chosen lines once more, below.
    pub fn double(&mut self) {
        let (a, b) = self.chosen();
        self.step();
        let (caret, anchor) = (self.caret, self.anchor);
        let text = format!("\n{}", self.lines[a..=b].join("\n"));
        self.replace((b, usize::MAX), (b, usize::MAX), &text);
        let n = b + 1 - a;
        (self.caret, self.anchor) = ((caret.0 + n, caret.1), anchor.map(|p| (p.0 + n, p.1)));
    }

    /// Copies or cuts what is selected, or the whole line.
    pub fn take(&mut self, cut: bool) -> String {
        let (a, b) = self.selection().unwrap_or_else(|| {
            let l = self.caret.0;
            if l + 1 < self.lines.len() { ((l, 0), (l + 1, 0)) } else { ((l, 0), (l, self.line_len(l))) }
        });
        let s = self.slice(a, b);
        if cut {
            self.step();
            self.replace(a, b, "");
        }
        s
    }

    /// The next place where `what` is, from the caret on and round the end.
    /// Capitals only count if `what` has some.
    pub fn find(&self, what: &str, back: bool) -> Option<(Pos, Pos)> {
        if what.is_empty() {
            return None;
        }
        let exact = what.chars().any(char::is_uppercase);
        let fold = |c: char| if exact { c } else { c.to_ascii_lowercase() };
        let w: Vec<char> = what.chars().collect();
        let n = self.lines.len();
        let from = self.selection().map_or(self.caret, |s| if back { s.0 } else { (s.0 .0, s.0 .1 + 1) });
        for k in 0..=n {
            let l = if back { (from.0 + n - k) % n } else { (from.0 + k) % n };
            let line: Vec<char> = self.lines[l].chars().map(fold).collect();
            let hits = line.windows(w.len()).enumerate().filter(|(_, x)| *x == w).map(|(i, _)| i);
            let ok = |i: &usize| match k {
                0 => if back { *i < from.1 } else { *i >= from.1 },
                k if k == n => if back { *i >= from.1 } else { *i < from.1 },
                _ => true,
            };
            let hit = if back { hits.filter(ok).next_back() } else { hits.filter(ok).min() };
            if let Some(i) = hit {
                return Some(((l, i), (l, i + w.len())));
            }
        }
        None
    }

    /// Puts another version in its place, as one edit, with the caret staying.
    pub fn become_text(&mut self, s: &str) {
        let caret = self.caret;
        let new: Vec<&str> = s.split('\n').map(|l| l.strip_suffix('\r').unwrap_or(l)).collect();
        // Only what is different.
        let same = self.lines.iter().zip(&new).take_while(|(a, b)| a == *b).count();
        if same == new.len() && same == self.lines.len() {
            return;
        }
        let most = (self.lines.len() - same).min(new.len() - same);
        let tail = self.lines.iter().rev().zip(new.iter().rev()).take(most).take_while(|(a, b)| a == *b).count();
        self.step();
        let (a, b) = (same, self.lines.len() - tail);
        let part = new[same..new.len() - tail].join("\n");
        if b < self.lines.len() {
            self.replace((a, 0), (b, 0), &if new.len() - tail > same { part + "\n" } else { String::new() });
        } else if a > 0 {
            let end = (a - 1, usize::MAX);
            self.replace(end, (usize::MAX, usize::MAX), &if new.len() > same { format!("\n{part}") } else { String::new() });
        } else {
            self.replace((0, 0), (usize::MAX, usize::MAX), &part);
        }
        self.step();
        self.caret = self.clamp(caret);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(t: &mut Text, s: &str) {
        s.chars().for_each(|c| if c == '\n' { t.enter() } else { t.type_char(c) });
    }

    #[test]
    fn typing_indents_and_undoes_by_words() {
        let mut t = Text::new("");
        write(&mut t, "fn main() {\nlet x = 1;\n}");
        assert_eq!(t.text(), "fn main() {\n    let x = 1;\n}");
        let whole = t.text();
        for _ in 0..3 {
            assert!(t.undo(false));
        }
        assert!(t.text().len() < whole.len());
        while t.undo(false) {}
        assert_eq!((t.text().as_str(), t.dirty()), ("", true));
        while t.undo(true) {}
        assert_eq!(t.text(), whole);
        // Between brackets, Enter opens them up.
        let mut t = Text::new("f({})");
        t.go((0, 3), false);
        t.enter();
        assert_eq!((t.text().as_str(), t.caret), ("f({\n    \n})", (1, 4)));
        // Backspace takes a whole step of indentation.
        t.delete(true, false);
        assert_eq!(t.lines[1], "");
    }

    #[test]
    fn letters_that_take_several_bytes() {
        let mut t = Text::new("añb\nçd");
        t.go((0, 2), false);
        t.type_char('é');
        assert_eq!(t.lines[0], "añéb");
        t.go((1, 1), true);
        assert_eq!(t.selected().unwrap(), "b\nç");
        t.delete(true, false);
        assert_eq!(t.text(), "añéd");
        t.undo(false);
        assert_eq!(t.text(), "añéb\nçd");
        assert_eq!(t.find("d", false), Some(((1, 1), (1, 2))));
    }

    #[test]
    fn lines_as_a_whole() {
        let mut t = Text::new("a\n  b\n\nc");
        t.go((0, 0), false);
        t.go((3, 1), true);
        t.comment();
        assert_eq!(t.text(), "// a\n//   b\n\n// c");
        t.comment();
        assert_eq!(t.text(), "a\n  b\n\nc");
        t.tab(false);
        assert_eq!(t.text(), "    a\n      b\n\n    c");
        t.tab(true);
        assert_eq!(t.text(), "a\n  b\n\nc");
        t.go((0, 0), false);
        t.shift_lines(false);
        assert_eq!((t.text().as_str(), t.caret.0), ("  b\na\n\nc", 1));
        t.shift_lines(true);
        t.double();
        assert_eq!(t.text(), "a\na\n  b\n\nc");
        assert_eq!(t.take(true), "a\n");
        assert_eq!(t.text(), "a\n  b\n\nc");
    }

    #[test]
    fn finding_goes_round_and_other_versions_come_in() {
        let mut t = Text::new("one Two\ntwo\nthree");
        let mut at = Vec::new();
        for _ in 0..3 {
            let (a, b) = t.find("two", false).unwrap();
            at.push(a);
            t.go(a, false);
            t.go(b, true);
        }
        assert_eq!(at, [(0, 4), (1, 0), (0, 4)]);
        assert_eq!(t.find("two", true).unwrap().0, (1, 0));
        assert_eq!(t.find("Two", false).unwrap().0, (0, 4));
        assert_eq!(t.find("four", false), None);
        for new in ["one\ntwo\nthree", "zero\none\ntwo\nthree\n", "", "x", "x\ny", "x\nz\ny", "x\ny"] {
            let was = t.text();
            t.become_text(new);
            assert_eq!(t.text(), new);
            t.undo(false);
            assert_eq!(t.text(), was);
            t.undo(true);
            assert_eq!(t.text(), new);
        }
        let t = Text::new("a\r\nb\r\n");
        assert_eq!((t.lines.len(), t.text().as_str()), (3, "a\r\nb\r\n"));
        let mut t = Text::new("f(a, [b])");
        t.go((0, 1), false);
        assert_eq!(t.brackets(), Some(((0, 1), (0, 8))));
        t.go((0, 8), false);
        assert_eq!(t.brackets(), Some(((0, 8), (0, 1))));
    }
}
