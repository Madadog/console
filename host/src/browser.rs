//! Built-in cart browser, shown when lumen starts without a cart file, and
//! as an overlay over a paused cart when Esc is pressed in it.
//!
//! Lists every `.wasm` and `.wat` file under a folder and shows a live preview
//! of the highlighted cart. Previews come from running each cart for a couple
//! of seconds on a background thread, with saving turned off.
//!
//! A second page lists the replays found there, by cart, newest first; one that
//! is highlighted plays its beginning in the preview, sped up.

use crate::cart::{Options, Runtime};
use crate::font::FONT_MICRO;
use crate::gfx::{ColorMode, Gfx, Src};
use crate::input::{key, Input, BTN_A, BTN_DOWN, BTN_LEFT, BTN_RIGHT, BTN_SELECT, BTN_START, BTN_UP};
use crate::replay::{ago, clock, find, Player, Replay};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::SystemTime;

pub const W: i32 = 320;
pub const H: i32 = 180;
/// Frames each cart runs before its preview is captured.
const PREVIEW_FRAMES: u32 = 120;
const MAX_DEPTH: usize = 4;
const SKIP_DIRS: [&str; 2] = ["target", "node_modules"];

// Layout.
const LIST_X: i32 = 4;
const LIST_Y: i32 = 18;
const LIST_W: i32 = 152;
const ROW_H: i32 = 11;
const ROWS: usize = ((H - LIST_Y - 12) / ROW_H) as usize;
const PANE_X: i32 = 162;
const THUMB: (i32, i32, i32, i32) = (PANE_X, LIST_Y, 154, 87);

/// The pages, and where their names are in the bar at the top.
const CARTS: usize = 0;
const REPLAYS: usize = 1;
const TABS: [(&str, i32, i32); 2] = [("CARTS", 50, 20), ("REPLAYS", 80, 28)];
/// How much of a replay its preview shows, in seconds, one picture for each.
const REEL: u32 = 60;
/// Frames a replay is highlighted for before its preview begins, and those that
/// each picture stays once all are there.
const REST: u32 = 12;
const TURN: u32 = 10;
/// Frames that some of its marks are shown for, if there are too many.
const LEAF: u32 = 180;

// Colours (0xRRGGBBAA).
const BG: u32 = 0x1a1c2cff;
const BAR: u32 = 0x2b2e48ff;
const PANEL: u32 = 0x24263aff;
const EDGE: u32 = 0x4a4e69ff;
const HILITE: u32 = 0x2e8bc0ff;
const TEXT: u32 = 0xfff6e0ff;
const DIM: u32 = 0x8a8fa8ff;
const ACCENT: u32 = 0xffd166ff;
const BAD: u32 = 0xc6424fff;

/// A captured preview frame.
pub struct Shot {
    pub w: i32,
    pub h: i32,
    pub mode: ColorMode,
    /// R,G,B,A bytes.
    pub rgba: Vec<u8>,
    /// Set when the cart halted while the preview ran.
    pub error: Option<String>,
}

impl Shot {
    /// The current screen of `g`.
    pub fn of(g: &Gfx, error: Option<String>) -> Shot {
        let mut rgb = Vec::new();
        g.to_rgb(&mut rgb);
        let rgba = rgb.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8, 255]).collect();
        Shot { w: g.w, h: g.h, mode: g.mode, rgba, error }
    }

    /// Draw scaled to fit the box, keeping the aspect ratio.
    fn draw_fit(&self, g: &mut Gfx, (bx, by, bw, bh): (i32, i32, i32, i32), fill: bool) {
        let fit = (bw as f32 / self.w as f32).min(bh as f32 / self.h as f32);
        let scale = if fill { (bw as f32 / self.w as f32).max(bh as f32 / self.h as f32) } else { fit };
        let (dw, dh) = ((self.w as f32 * scale) as i32, (self.h as f32 * scale) as i32);
        if let Ok(src) = Src::new(&self.rgba, 0, 32, self.w as u32, self.h as u32) {
            g.blit(&src, 0, 0, self.w as u32, self.h as u32, bx + (bw - dw) / 2, by + (bh - dh) / 2, dw, dh, 0);
        }
    }
}

pub enum Preview {
    Pending,
    Ready(Shot),
}

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    /// Folder relative to the browser root ("." for the root itself).
    pub dir: String,
    pub size: u64,
    pub preview: Preview,
    /// What a replay is like. Carts have none.
    film: Option<Film>,
    /// How many replays there are of a cart.
    replays: usize,
}

/// What the list says of a replay.
#[derive(Clone)]
struct Film {
    when: SystemTime,
    frames: u32,
    fps: u32,
    marks: Vec<(u32, String)>,
    cart: String,
    /// Why it can't be played.
    bad: Option<String>,
}

/// The highlighted replay's preview.
struct Reel {
    path: PathBuf,
    more: Option<Receiver<(u32, Shot)>>,
    shots: Vec<(u32, Shot)>,
}

/// One list, and where one is in it.
#[derive(Default)]
pub struct Page {
    pub entries: Vec<Entry>,
    pub sel: usize,
    rows: Vec<Row>,
    /// First visible row.
    scroll: usize,
}

/// A line of the list: a folder heading or a cart (index into `entries`).
#[derive(Clone, Copy, PartialEq, Debug)]
enum Row {
    Folder(usize),
    Cart(usize),
}

pub enum Action {
    None,
    Launch(PathBuf),
    /// Close the overlay and go back to the running cart.
    Resume,
    Quit,
}

pub struct Browser {
    pub root: PathBuf,
    pub gfx: Gfx,
    pub input: Input,
    pub pages: [Page; 2],
    /// Which of them is on.
    pub page: usize,
    opts: Options,
    previews: Option<Receiver<(usize, Shot)>>,
    t: u32,
    held: [u32; 2],
    prev_mouse: u32,
    last_click: Option<(u32, usize)>,
    /// How long the highlight has been where it is.
    rest: u32,
    reel: Option<Reel>,
    /// Whether previews are waited for.
    patient: bool,
    /// Something that went wrong, and when.
    note: Option<(u32, String)>,
    /// The cart paused under the overlay, if any.
    pub running: Option<PathBuf>,
    /// Its frozen screen, drawn behind the overlay.
    pub backdrop: Option<Shot>,
}

/// Every cart under `root`, sorted by folder then name. Skips hidden folders
/// and build output.
pub fn scan(root: &Path) -> Vec<(PathBuf, u64)> {
    fn visit(dir: &Path, depth: usize, out: &mut Vec<(PathBuf, u64)>) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            let Ok(meta) = e.metadata() else { continue };
            if meta.is_dir() {
                if depth < MAX_DEPTH && !name.starts_with('.') && !SKIP_DIRS.contains(&name.as_str()) {
                    visit(&path, depth + 1, out);
                }
            } else if matches!(path.extension().and_then(|x| x.to_str()), Some("wasm" | "wat")) {
                out.push((path, meta.len()));
            }
        }
    }
    let mut out = Vec::new();
    visit(root, 0, &mut out);
    out.sort_by(|a, b| (a.0.parent(), a.0.file_name()).cmp(&(b.0.parent(), b.0.file_name())));
    out
}

/// The replays under `root`, those of a cart together, newest first. Those that
/// are `known` and haven't changed aren't read again.
fn scan_replays(root: &Path, known: &[Entry]) -> Vec<Entry> {
    let mut all: Vec<Entry> = find(root)
        .into_iter()
        .map(|(when, path)| {
            let size = std::fs::metadata(&path).map_or(0, |m| m.len());
            let same = known.iter().find(|e| e.path == path && e.size == size);
            let film = same.and_then(|e| e.film.clone()).filter(|f| f.when == when && f.bad.is_none());
            let film = film.unwrap_or_else(|| match Replay::open(&path) {
                Ok(r) => {
                    let bad = (!r.cart().exists()).then(|| "ITS COPY OF THE CART IS GONE".to_string());
                    Film { when, frames: r.frames, fps: r.start.fps, marks: r.marks, cart: r.name, bad }
                }
                Err(e) => Film { when, frames: 0, fps: 60, marks: Vec::new(), cart: "?".into(), bad: Some(e) },
            });
            let folder = path.parent().filter(|p| p.file_name().is_some_and(|n| n == "replays")).and_then(Path::parent).or(path.parent());
            let folder = folder.and_then(|p| p.strip_prefix(root).ok()).unwrap_or(Path::new(""));
            Entry {
                name: stem(&path),
                dir: folder.join(&film.cart).display().to_string(),
                size,
                preview: Preview::Pending,
                film: Some(film),
                replays: 0,
                path,
            }
        })
        .collect();
    all.reverse();
    // Carts in the order of their newest.
    let order: Vec<String> = all.iter().map(|e| e.dir.clone()).collect();
    all.sort_by_key(|e| order.iter().position(|d| *d == e.dir));
    all
}

fn stem(p: &Path) -> String {
    p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default()
}

/// Whether a replay is one of this cart.
fn is_of(replay: &Path, cart: &Path) -> bool {
    let dir = cart.parent().unwrap_or(Path::new("")).join("replays");
    replay.parent() == Some(&dir) && stem(replay).rsplit_once('-').is_some_and(|(n, _)| n == stem(cart))
}

/// Plays the first minute of a replay, and sends a picture for every second.
fn project(path: PathBuf) -> Receiver<(u32, Shot)> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let Ok(r) = Replay::open(&path) else { return };
        let mut rt = Runtime::again(&r.cart(), &r);
        rt.console_mut().quiet = true;
        let fps = r.start.fps;
        let mut p = Player::new(r);
        while p.frame < REEL * fps && rt.error.is_none() && p.step(&mut rt) {
            rt.console_mut().audio.take();
            if (p.frame.is_multiple_of(fps) || p.over()) && tx.send((p.frame, Shot::of(&rt.console().gfx, None))).is_err() {
                return; // something else is highlighted by now
            }
        }
    });
    rx
}

/// Run a cart headlessly and capture its screen.
pub fn capture(path: &Path, opts: &Options) -> Shot {
    let opts = Options { seed: 1, persist: false, record: false, ..*opts };
    let mut rt = Runtime::load(path, &opts);
    for _ in 0..PREVIEW_FRAMES {
        if rt.error.is_some() || rt.console().quit {
            break;
        }
        rt.console_mut().input.begin_frame();
        rt.frame();
    }
    Shot::of(&rt.console().gfx, rt.error.clone())
}

fn human_size(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1_048_576 => format!("{:.1} KB", n as f64 / 1024.0),
        _ => format!("{:.1} MB", n as f64 / 1_048_576.0),
    }
}

/// Wrap `s` at `cols` characters, breaking long words.
fn wrap(s: &str, cols: usize) -> Vec<String> {
    let mut lines = Vec::new();
    for para in s.lines() {
        let mut cur = String::new();
        for word in para.split_whitespace() {
            if !cur.is_empty() && cur.len() + 1 + word.len() > cols {
                lines.push(std::mem::take(&mut cur));
            }
            if !cur.is_empty() {
                cur.push(' ');
            }
            cur.push_str(word);
            while cur.len() > cols {
                let rest = cur.split_off(cols);
                lines.push(std::mem::replace(&mut cur, rest));
            }
        }
        lines.push(cur);
    }
    lines
}

fn truncate(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        s.chars().take(n.saturating_sub(1)).chain(std::iter::once('~')).collect()
    }
}

impl Page {
    /// Shows these, with the highlight on the same file if it is still there.
    fn fill(&mut self, entries: Vec<Entry>) {
        let keep = self.entries.get(self.sel).map(|e| e.path.clone());
        self.entries = entries;
        self.rows.clear();
        for (i, e) in self.entries.iter().enumerate() {
            if i == 0 || self.entries[i - 1].dir != e.dir {
                self.rows.push(Row::Folder(i));
            }
            self.rows.push(Row::Cart(i));
        }
        self.sel = keep.and_then(|k| self.entries.iter().position(|e| e.path == k)).unwrap_or(0);
        self.scroll = 0;
        self.follow();
    }

    /// Scroll so the selected cart, and its folder heading when it is the
    /// folder's first cart, are visible.
    fn follow(&mut self) {
        let Some(row) = self.rows.iter().position(|r| *r == Row::Cart(self.sel)) else { return };
        let top = if row > 0 && matches!(self.rows[row - 1], Row::Folder(_)) { row - 1 } else { row };
        if top < self.scroll {
            self.scroll = top;
        } else if row >= self.scroll + ROWS {
            self.scroll = row + 1 - ROWS;
        }
    }

    /// Highlights the first one of which this is true. `false` if there is none.
    fn select(&mut self, wanted: impl Fn(&Entry) -> bool) -> bool {
        let i = self.entries.iter().position(wanted);
        self.sel = i.unwrap_or(self.sel);
        self.follow();
        i.is_some()
    }
}

impl Browser {
    pub fn new(root: &Path, opts: &Options) -> Browser {
        let mut b = Browser {
            root: root.to_path_buf(),
            gfx: Gfx::new(W, H, ColorMode::Rgba),
            input: Input::default(),
            pages: Default::default(),
            page: CARTS,
            opts: *opts,
            previews: None,
            t: 0,
            held: [0; 2],
            prev_mouse: 0,
            last_click: None,
            rest: 0,
            reel: None,
            patient: false,
            note: None,
            running: None,
            backdrop: None,
        };
        b.rescan();
        b
    }

    /// Re-read the folder, keeping the selection on the same file if it is still there.
    pub fn rescan(&mut self) {
        let replays = scan_replays(&self.root, &self.pages[REPLAYS].entries);
        let carts = scan(&self.root)
            .into_iter()
            .map(|(path, size)| {
                let dir = path
                    .parent()
                    .and_then(|p| p.strip_prefix(&self.root).ok())
                    .map(|p| p.display().to_string())
                    .filter(|d| !d.is_empty())
                    .unwrap_or_else(|| ".".into());
                let n = replays.iter().filter(|r| is_of(&r.path, &path)).count();
                Entry { name: stem(&path), dir, size, preview: Preview::Pending, film: None, replays: n, path }
            })
            .collect();
        self.pages[CARTS].fill(carts);
        self.pages[REPLAYS].fill(replays);
        self.reel = None;

        // Capture previews in the background, highlighted cart first.
        let page = &self.pages[CARTS];
        let mut jobs: Vec<(usize, PathBuf)> = page.entries.iter().map(|e| e.path.clone()).enumerate().collect();
        let first = page.sel.min(jobs.len());
        jobs.rotate_left(first);
        let (tx, rx) = channel();
        let opts = self.opts;
        std::thread::spawn(move || {
            for (i, path) in jobs {
                if tx.send((i, capture(&path, &opts))).is_err() {
                    return; // the browser rescanned or closed
                }
            }
        });
        self.previews = Some(rx);
    }

    /// Looks again for replays: there is a new one whenever a cart was played.
    fn find_replays(&mut self) {
        let replays = scan_replays(&self.root, &self.pages[REPLAYS].entries);
        for c in &mut self.pages[CARTS].entries {
            c.replays = replays.iter().filter(|r| is_of(&r.path, &c.path)).count();
        }
        self.pages[REPLAYS].fill(replays);
    }

    fn poll(&mut self, block: bool) {
        if let Some(rx) = &self.previews {
            while let Some((i, shot)) = if block { rx.recv().ok() } else { rx.try_recv().ok() } {
                if let Some(e) = self.pages[CARTS].entries.get_mut(i) {
                    e.preview = Preview::Ready(shot);
                }
            }
        }
    }

    /// Sees to the preview of the highlighted replay.
    fn turn_reel(&mut self) {
        let Page { entries, sel, .. } = &self.pages[self.page];
        let Some(e) = entries.get(*sel).filter(|e| e.film.as_ref().is_some_and(|f| f.bad.is_none())) else {
            self.reel = None;
            return;
        };
        if self.reel.as_ref().is_none_or(|r| r.path != e.path) {
            self.reel = None;
            if self.rest < REST || self.running.as_ref() == Some(&e.path) {
                return;
            }
            self.reel = Some(Reel { path: e.path.clone(), more: Some(project(e.path.clone())), shots: Vec::new() });
        }
        let Some(r) = &mut self.reel else { return };
        while let Some(rx) = &r.more {
            match if self.patient { rx.recv().map_err(Into::into) } else { rx.try_recv() } {
                Ok(shot) => r.shots.push(shot),
                Err(std::sync::mpsc::TryRecvError::Empty) => break,
                Err(_) => r.more = None,
            }
        }
    }

    /// Highlight the cart or replay at `path`, if it is listed.
    pub fn select_path(&mut self, path: &Path) {
        self.find_replays();
        for k in [CARTS, REPLAYS] {
            if self.pages[k].select(|e| e.path == path) {
                self.page = k;
            }
        }
    }

    /// Says something at the foot of the list for a while.
    pub fn say(&mut self, what: String) {
        self.note = Some((self.t, what));
    }

    /// Goes to the other page: from a cart, to its replays if it has any.
    fn turn_page(&mut self, own: bool) {
        if self.page == REPLAYS {
            self.page = CARTS;
            return;
        }
        self.find_replays();
        let [carts, replays] = &mut self.pages;
        if let Some(c) = carts.entries.get(carts.sel) {
            // The one that is highlighted there may be of this cart already.
            let there = replays.entries.get(replays.sel).is_some_and(|e| is_of(&e.path, &c.path));
            if !there && !replays.select(|e| is_of(&e.path, &c.path)) && own {
                let s = format!("NO REPLAYS OF {} YET: EVERY RUN OF 5 SECONDS OR MORE IS RECORDED", c.name.to_uppercase());
                return self.say(s);
            }
        }
        self.page = REPLAYS;
    }

    /// Wait for every preview (used by headless runs so screenshots are repeatable).
    pub fn wait_for_previews(&mut self) {
        self.patient = true;
        self.poll(true);
    }

    /// True on the first frame a button is held, then repeating.
    fn repeat(&mut self, slot: usize, down: bool) -> bool {
        self.held[slot] = if down { self.held[slot] + 1 } else { 0 };
        let h = self.held[slot];
        h == 1 || (h > 18 && h.is_multiple_of(4))
    }

    pub fn frame(&mut self) -> Action {
        self.t += 1;
        self.poll(false);
        let was = (self.page, self.pages[self.page].sel);
        let action = self.update();
        self.rest = if was == (self.page, self.pages[self.page].sel) { self.rest + 1 } else { 0 };
        self.turn_reel();
        self.draw();
        if !matches!(action, Action::None) {
            self.reel = None;
        }
        action
    }

    fn update(&mut self) -> Action {
        let i = self.input.clone();
        if i.keyp(key::ESCAPE as u32) {
            if self.running.is_none() && self.page == REPLAYS {
                self.page = CARTS;
                return Action::None;
            }
            return if self.running.is_some() { Action::Resume } else { Action::Quit };
        }
        let clicked = i.mouse_buttons & 1 != 0 && self.prev_mouse & 1 == 0;
        self.prev_mouse = i.mouse_buttons;
        let (mx, my) = i.mouse;
        let tab = TABS.iter().position(|t| clicked && my < 13 && (t.1 - 5..t.1 + t.2 + 5).contains(&mx));
        if i.btnp(BTN_SELECT) || tab.is_some_and(|t| t != self.page) {
            self.turn_page(false);
            return Action::None;
        }
        if i.keyp(b'R' as u32) {
            self.turn_page(true);
            return Action::None;
        }
        let n = self.pages[self.page].entries.len();
        if n == 0 {
            return Action::None;
        }
        let mut sel = self.pages[self.page].sel as i64;
        if self.repeat(0, i.btn(BTN_UP)) {
            sel -= 1;
        }
        if self.repeat(1, i.btn(BTN_DOWN)) {
            sel += 1;
        }
        if i.btnp(BTN_LEFT) || i.keyp(key::PAGE_UP as u32) {
            sel -= ROWS as i64;
        }
        if i.btnp(BTN_RIGHT) || i.keyp(key::PAGE_DOWN as u32) {
            sel += ROWS as i64;
        }
        if i.keyp(key::HOME as u32) {
            sel = 0;
        }
        if i.keyp(key::END as u32) {
            sel = n as i64 - 1;
        }
        sel -= i.wheel as i64;
        let page = &mut self.pages[self.page];
        page.sel = sel.clamp(0, n as i64 - 1) as usize;

        // Mouse: click selects, double-click (or a click on the preview) plays.
        if clicked {
            let (tx, ty, tw, th) = THUMB;
            if (LIST_X..LIST_X + LIST_W).contains(&mx) && my >= LIST_Y {
                let line = ((my - LIST_Y) / ROW_H) as usize;
                if let (true, Some(&Row::Cart(row))) = (line < ROWS, page.rows.get(page.scroll + line)) {
                    let double = matches!(self.last_click, Some((t, r)) if r == row && self.t - t < 20);
                    page.sel = row;
                    self.last_click = Some((self.t, row));
                    if double {
                        return Action::Launch(page.entries[row].path.clone());
                    }
                }
            } else if (tx..tx + tw).contains(&mx) && (ty..ty + th).contains(&my) {
                return Action::Launch(page.entries[page.sel].path.clone());
            }
        }
        page.follow();

        if i.btnp(BTN_A) || i.btnp(BTN_START) {
            return Action::Launch(page.entries[page.sel].path.clone());
        }
        Action::None
    }

    fn draw(&mut self) {
        let t = self.t;
        let films = self.page == REPLAYS;
        let Page { entries, sel, rows, scroll } = &self.pages[self.page];
        let (sel, scroll) = (*sel, *scroll);
        let g = &mut self.gfx;
        g.reset_state();
        g.cls(BG);
        // Over a paused cart: its frozen screen shows through, dimmed.
        if let Some(b) = &self.backdrop {
            b.draw_fit(g, (0, 0, W, H), true);
            g.rectfill(0, 0, W, H, BG & !0xFF | 0xD8);
        }

        // Header.
        g.rectfill(0, 0, W, 13, BAR);
        g.set_font(0, 1);
        g.text("LUMEN", 5, 3, 0x000000ff);
        g.text("LUMEN", 4, 2, ACCENT);
        g.set_font(FONT_MICRO as i32, 1);
        for (k, (name, x, w)) in TABS.into_iter().enumerate() {
            let on = k == self.page;
            if on {
                g.rectfill(x - 4, 2, w + 7, 11, if self.backdrop.is_some() { EDGE } else { BG });
            }
            g.text(name, x, 4, if on { TEXT } else { DIM });
        }
        if let Some(p) = &self.running {
            g.text(&format!("{} PAUSED", truncate(&stem(p).to_uppercase(), 24)), 124, 4, ACCENT);
        }
        let what = if films { "REPLAY" } else { "CART" };
        let count = match entries.len() {
            1 => format!("1 {what}"),
            n => format!("{n} {what}S"),
        };
        g.text(&count, W - 4 - g.text_width(&count), 4, DIM);

        // Footer.
        g.rectfill(0, H - 10, W, 10, BAR);
        let help = match (films, self.running.is_some()) {
            (false, true) => "UP/DOWN CHOOSE  Z/ENTER PLAY  TAB/R REPLAYS  ESC RESUME  F5 RESCAN  CTRL+Q QUIT",
            (false, false) => "UP/DOWN CHOOSE  Z/ENTER PLAY  TAB/R REPLAYS  F5 RESCAN  ESC QUIT",
            (true, true) => "UP/DOWN CHOOSE  Z/ENTER WATCH  TAB/R CARTS  ESC RESUME  F5 RESCAN  CTRL+Q QUIT",
            (true, false) => "UP/DOWN CHOOSE  Z/ENTER WATCH  TAB/R/ESC CARTS  F5 RESCAN",
        };
        match self.note.as_ref().filter(|n| t - n.0 < 240) {
            Some((_, s)) => g.text(&truncate(s, 78), 4, H - 7, ACCENT),
            None => g.text(help, 4, H - 7, DIM),
        };

        if entries.is_empty() {
            g.set_font(0, 1);
            let msg = if films { "NO REPLAYS YET" } else { "NO CARTS FOUND" };
            g.text(msg, W / 2 - g.text_width(msg) / 2, 60, TEXT);
            g.set_font(FONT_MICRO as i32, 1);
            let root = truncate(&self.root.display().to_string(), 70);
            let lines = if films {
                ["EVERY RUN OF 5 SECONDS OR MORE IS RECORDED,".into(), "TO REPLAYS/ NEXT TO THE CART.".to_string()]
            } else {
                [format!("LOOKED FOR .WASM AND .WAT FILES UNDER {root}"), "BUILD THE EXAMPLES WITH CARTS/BUILD.SH, OR RUN: LUMEN <FOLDER>".into()]
            };
            for (k, line) in lines.iter().enumerate() {
                g.text(line, W / 2 - g.text_width(line) / 2, 80 + k as i32 * 9, DIM);
            }
            return;
        }

        // List.
        g.rrectfill(LIST_X - 2, LIST_Y - 2, LIST_W + 4, ROWS as i32 * ROW_H + 3, 2, PANEL);
        for line in 0..ROWS {
            let Some(&r) = rows.get(scroll + line) else { break };
            let y = LIST_Y + line as i32 * ROW_H;
            let idx = match r {
                Row::Folder(i) => {
                    g.set_font(FONT_MICRO as i32, 1);
                    let dir = truncate(&entries[i].dir, 36);
                    g.text(&dir, LIST_X + 1, y + 4, ACCENT);
                    let x = LIST_X + 4 + g.text_width(&dir);
                    g.line(x, y + 6, LIST_X + LIST_W - 2, y + 6, EDGE);
                    continue;
                }
                Row::Cart(i) => i,
            };
            let e = &entries[idx];
            let on = idx == sel;
            if on {
                g.rrectfill(LIST_X - 1, y, LIST_W + 2, ROW_H - 1, 2, HILITE);
            }
            g.set_font(0, 1);
            g.text(&truncate(&e.name, 15), LIST_X + 4, y + 1, if on { TEXT } else { 0xc8cad8ff });
            g.set_font(FONT_MICRO as i32, 1);
            let running = self.running.as_ref().is_some_and(|p| *p == e.path);
            if running {
                g.text("PAUSED", LIST_X + LIST_W - 26, y + 2, ACCENT);
            } else if let Some(f) = &e.film {
                let s = f.frames / f.fps.max(1);
                let long = format!("{}:{:02}", s / 60, s % 60);
                g.text(&long, LIST_X + LIST_W - 2 - g.text_width(&long), y + 2, if on { TEXT } else { DIM });
            } else {
                let tag = if e.path.extension().is_some_and(|x| x == "wat") { "WAT" } else { "" };
                g.text(tag, LIST_X + LIST_W - 14, y + 2, if on { TEXT } else { DIM });
            }
        }
        // Scrollbar.
        let n = rows.len();
        if n > ROWS {
            let track = ROWS as i32 * ROW_H;
            let h = (track * ROWS as i32 / n as i32).max(6);
            let y = LIST_Y + (track - h) * scroll as i32 / (n - ROWS) as i32;
            g.rectfill(LIST_X + LIST_W + 3, y, 2, h, EDGE);
        }

        // Preview, fitted to the box keeping its aspect ratio. The paused
        // cart shows where it is, not its start-up preview.
        let running = self.running.as_ref().is_some_and(|p| *p == entries[sel].path);
        let e = &entries[sel];
        let reel = self.reel.as_ref().filter(|r| r.path == e.path && !r.shots.is_empty());
        let (bx, by, bw, bh) = THUMB;
        g.rectfill(bx, by, bw, bh, 0x000000ff);
        match (&e.preview, &self.backdrop, reel) {
            (_, Some(b), _) if running => b.draw_fit(g, THUMB, false),
            _ if e.film.as_ref().is_some_and(|f| f.bad.is_some()) => {}
            (_, _, Some(r)) => {
                // As it comes, then round and round.
                let last = r.shots.len() - 1;
                let k = if r.more.is_some() || self.patient { last } else { (t / TURN) as usize % (last + 1) };
                let (f, s) = &r.shots[k];
                s.draw_fit(g, THUMB, false);
                let at = clock(*f, e.film.as_ref().map_or(60, |f| f.fps));
                let w = g.text_width(&at);
                g.rectfill(bx + bw - w - 4, by + bh - 9, w + 4, 9, 0x000000b0);
                g.text(&at, bx + bw - w - 2, by + bh - 7, TEXT);
            }
            (Preview::Ready(s), _, _) => s.draw_fit(g, THUMB, false),
            (Preview::Pending, _, _) => {
                let dots = &"..."[..(t / 15 % 4) as usize];
                g.text(&format!("STARTING{dots}"), bx + bw / 2 - 18, by + bh / 2 - 2, DIM);
            }
        }
        g.rect(bx - 1, by - 1, bw + 2, bh + 2, EDGE);

        // Details.
        let mut y = by + bh + 5;
        g.set_font(0, 1);
        g.text(&truncate(&e.name, 19), bx, y, TEXT);
        y += 11;
        g.set_font(FONT_MICRO as i32, 1);
        g.text(&truncate(&e.dir, 38), bx, y, DIM);
        y += 8;
        let size = human_size(e.size);
        if let Some(f) = &e.film {
            g.text(&format!("{}   {}   {size}", clock(f.frames, f.fps), ago(f.when).to_uppercase()), bx, y, DIM);
            y += 3;
            for line in f.bad.iter().flat_map(|b| wrap(b, 38)).take(4) {
                y += 7;
                g.text(&line, bx, y, BAD);
            }
            // The marks, some at a time if there are many.
            let n = f.marks.len();
            let mut rows = ((H - 16 - y) / 7).max(2) as usize;
            let mut from = 0;
            if n > rows {
                rows -= 1;
                from = if self.patient { 0 } else { (t / LEAF) as usize % n.div_ceil(rows) * rows };
                y += 7;
                g.text(&format!("MARKS {}-{} OF {n}", from + 1, (from + rows).min(n)), bx, y, DIM);
            }
            for (k, (at, what)) in f.marks.iter().enumerate().skip(from).take(rows) {
                let what = if what.is_empty() { format!("MARK {}", k + 1) } else { what.to_uppercase() };
                let s = format!("{} {what}", clock(*at, f.fps).split('.').next().unwrap_or_default());
                y += 7;
                g.text(&truncate(&s, 38), bx, y, ACCENT);
            }
        } else {
            match &e.preview {
                Preview::Ready(s) => {
                    let mode = if s.mode == ColorMode::Indexed { "INDEXED" } else { "RGBA" };
                    g.text(&format!("{}X{} {mode}   {size}", s.w, s.h), bx, y, DIM);
                    if let Some(err) = &s.error {
                        for line in wrap(&format!("HALTED: {err}"), 38).iter().take(3) {
                            y += 7;
                            g.text(line, bx, y, BAD);
                        }
                    }
                }
                Preview::Pending => {
                    g.text(&size, bx, y, DIM);
                }
            }
        }
        if e.replays > 0 {
            let s = format!("R  {} REPLAY{}", e.replays, if e.replays == 1 { "" } else { "S" });
            g.text(&s, bx, H - 20, ACCENT);
        }
        let play = if running { "Z RESUME" } else if films { "Z WATCH" } else { "Z PLAY" };
        if (t / 30).is_multiple_of(2) {
            g.text(play, bx + bw - g.text_width(play), by + bh + 7, ACCENT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("lumen-browser-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn scan_finds_carts_and_skips_build_output() {
        let d = tmp("scan");
        for f in ["b.wasm", "a.wat", "notes.txt", "sub/c.wasm", "target/x.wasm", ".hidden/y.wasm", "a.sav"] {
            let p = d.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, b"").unwrap();
        }
        let names: Vec<String> =
            scan(&d).iter().map(|(p, _)| p.strip_prefix(&d).unwrap().display().to_string()).collect();
        assert_eq!(names, ["a.wat", "b.wasm", "sub/c.wasm"]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn previews_and_launch() {
        let d = tmp("launch");
        std::fs::write(
            d.join("red.wat"),
            r#"(module (import "lumen" "cls" (func $cls (param i32)))
                (memory (export "memory") 1)
                (func (export "draw") (call $cls (i32.const 4))))"#,
        )
        .unwrap();
        std::fs::write(d.join("broken.wasm"), b"not wasm").unwrap();
        let opts = Options { fuel: 1_000_000, seed: 1, persist: false, record: false };
        let mut b = Browser::new(&d, &opts);
        b.wait_for_previews();
        assert_eq!(b.pages[CARTS].entries.len(), 2);
        let Preview::Ready(bad) = &b.pages[CARTS].entries[0].preview else { panic!("no preview") };
        assert!(bad.error.is_some(), "broken cart should report an error");
        let Preview::Ready(red) = &b.pages[CARTS].entries[1].preview else { panic!("no preview") };
        assert!(red.error.is_none());
        assert_eq!(&red.rgba[..4], &[0xc6, 0x42, 0x4f, 255]);

        // DOWN selects the second cart, A launches it.
        let press = |b: &mut Browser, bit: u32| {
            b.input.begin_frame();
            b.input.buttons = 1 << bit;
            let a = b.frame();
            b.input.begin_frame();
            b.input.buttons = 0;
            b.frame();
            a
        };
        assert!(matches!(press(&mut b, BTN_DOWN), Action::None));
        match press(&mut b, BTN_A) {
            Action::Launch(p) => assert_eq!(p.file_name().unwrap(), "red.wat"),
            _ => panic!("expected launch"),
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
