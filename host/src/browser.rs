//! The console's home: every cart under a folder with a picture of it, the
//! replays, the sources that the workshop can open, and the settings. Shown when
//! amigo starts without a cart file, and over a paused cart.
//!
//! The pictures come from running each cart for a couple of seconds on a
//! background thread, with saving turned off. A replay that is highlighted plays
//! its beginning, sped up.

use crate::cart::{Options, Runtime};
use crate::gfx::{ColorMode, Gfx, Src};
use crate::input::{key, BTN_A, BTN_B, BTN_DOWN, BTN_LEFT, BTN_RIGHT, BTN_SELECT, BTN_START, BTN_UP};
use crate::replay::{ago, clock, find, Player, Replay};
use crate::settings::{Settings, ROWS as SETTINGS};
use crate::studio::project::{self, Project, TEMPLATES};
use crate::ui::{human_size, tone::*, truncate, wrap, Rect, Ui, H, W};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver};
use std::time::SystemTime;

/// Frames each cart runs before its preview is captured.
const PREVIEW_FRAMES: u32 = 120;
const MAX_DEPTH: usize = 4;
const SKIP_DIRS: [&str; 2] = ["target", "node_modules"];

/// The pages, in the order of their names at the top.
pub const CARTS: usize = 0;
pub const REPLAYS: usize = 1;
pub const MAKE: usize = 2;
pub const SET: usize = 3;
const TABS: [(&str, i32, i32); 4] = [("PLAY", 62, 34), ("REPLAYS", 98, 42), ("MAKE", 142, 34), ("SETTINGS", 178, 46)];

// Layout: what there is on the left, and more about one of it on the right.
const TOP: i32 = 18;
const FOOT: i32 = H - 11;
const LIST: Rect = (4, TOP + 3, 306, FOOT - TOP - 6);
const PANE_X: i32 = 320;
const PANE_W: i32 = 154;
const PICTURE: Rect = (PANE_X, TOP + 4, PANE_W, 87);
/// Pictures of carts: how large, how far apart, and how many beside each other.
const TILE: (i32, i32) = (94, 53);
const STEP: (i32, i32) = (101, 69);
const ACROSS: usize = 3;
const ROW: i32 = 12;
const HEADING: i32 = 13;

/// How much of a replay its preview shows, in seconds, one picture for each.
const REEL: u32 = 60;
/// Frames a replay is highlighted for before its preview begins, and those that
/// each picture stays once all are there.
const REST: u32 = 12;
const TURN: u32 = 10;
/// Frames that some of its marks are shown for, if there are too many.
const LEAF: u32 = 180;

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

    /// The same picture, made to fit into a size by taking averages.
    fn shrunk(&self, (bw, bh): (i32, i32)) -> Shot {
        let k = (bw as f32 / self.w as f32).min(bh as f32 / self.h as f32);
        if k >= 1.0 {
            return Shot { rgba: self.rgba.clone(), error: self.error.clone(), ..*self };
        }
        let (w, h) = (((self.w as f32 * k) as i32).max(1), ((self.h as f32 * k) as i32).max(1));
        let mut rgba = Vec::with_capacity((w * h * 4) as usize);
        for y in 0..h {
            let (y0, y1) = (y * self.h / h, ((y + 1) * self.h / h).max(y * self.h / h + 1));
            for x in 0..w {
                let (x0, x1) = (x * self.w / w, ((x + 1) * self.w / w).max(x * self.w / w + 1));
                let mut sum = [0u32; 3];
                for sy in y0..y1 {
                    for p in self.rgba[((sy * self.w + x0) * 4) as usize..((sy * self.w + x1) * 4) as usize].chunks(4) {
                        sum.iter_mut().zip(p).for_each(|(s, c)| *s += *c as u32);
                    }
                }
                let n = ((y1 - y0) * (x1 - x0)) as u32;
                rgba.extend([(sum[0] / n) as u8, (sum[1] / n) as u8, (sum[2] / n) as u8, 255]);
            }
        }
        Shot { w, h, mode: self.mode, rgba, error: None }
    }

    /// Draw scaled to fit the box, keeping the aspect ratio.
    pub fn draw_fit(&self, g: &mut Gfx, (bx, by, bw, bh): (i32, i32, i32, i32), fill: bool) {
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
    /// The screen itself, and small versions for the list and beside it.
    Ready { shot: Shot, tile: Shot, large: Shot },
}

impl Preview {
    fn of(shot: Shot) -> Preview {
        let (tile, large) = (shot.shrunk(TILE), shot.shrunk((PICTURE.2, PICTURE.3)));
        Preview::Ready { shot, tile, large }
    }
}

pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    /// Folder relative to the browser root ("." for the root itself).
    pub dir: String,
    pub size: u64,
    /// When the file was written.
    when: Option<SystemTime>,
    pub preview: Preview,
    /// What a replay is like. Carts have none.
    film: Option<Film>,
    /// How many replays there are of a cart.
    replays: usize,
    /// The source: of a cart, if it was found or is inside of it.
    source: Source,
}

#[derive(Clone, PartialEq)]
enum Source {
    None,
    Found(Project),
    Inside,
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
    /// Where everything is, from the top of the list.
    places: Vec<Rect>,
    /// Folders: how far down, and the first entry in each.
    headings: Vec<(i32, usize)>,
    tall: i32,
    /// How far down the list is scrolled.
    scroll: i32,
    /// What is looked for: only entries with this in their names are shown.
    find: String,
    hidden: Vec<Entry>,
}

#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Launch(PathBuf),
    /// Open this source in the workshop, building to this cart if there is one.
    Edit(Project, Option<PathBuf>),
    /// Close the overlay and go back to the running cart.
    Resume,
    Quit,
}

/// A question that is open over the page.
enum Ask {
    None,
    /// A new cart: its name, and which template.
    New { name: String, kind: usize, trouble: String },
    /// Whether to unpack the source inside of this cart.
    Unpack(PathBuf),
}

pub struct Browser {
    pub root: PathBuf,
    pub ui: Ui,
    pub pages: [Page; 3],
    /// Which of them is on, or the settings.
    pub page: usize,
    opts: Options,
    previews: Option<Receiver<(PathBuf, Shot, bool)>>,
    held: [u32; 4],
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
    projects: Vec<Project>,
    ask: Ask,
    /// The box for looking for something is being written in.
    finding: bool,
    setting: usize,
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
                source: Source::None,
                when: None,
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

impl Page {
    /// Shows these, with the highlight on the same file if it is still there.
    fn fill(&mut self, entries: Vec<Entry>, tiles: bool) {
        let keep = self.entries.get(self.sel).map(|e| e.path.clone());
        self.entries = entries;
        self.hidden.clear();
        self.sieve();
        self.sel = keep.and_then(|k| self.entries.iter().position(|e| e.path == k)).unwrap_or(0);
        self.scroll = 0;
        self.lay_out(tiles);
    }

    /// Puts aside what doesn't fit what is looked for.
    fn sieve(&mut self) {
        let want = self.find.to_lowercase();
        let all = std::mem::take(&mut self.entries);
        (self.entries, self.hidden) = all.into_iter().partition(|e| e.name.to_lowercase().contains(&want) || e.dir.to_lowercase().contains(&want));
    }

    /// Looks for something else. The order stays that of the paths.
    fn look_for(&mut self, tiles: bool, order: impl Fn(&Entry) -> usize) {
        let mut all = std::mem::take(&mut self.entries);
        all.append(&mut self.hidden);
        all.sort_by_key(order);
        self.entries = all;
        self.sieve();
        (self.sel, self.scroll) = (0, 0);
        self.lay_out(tiles);
    }

    fn lay_out(&mut self, tiles: bool) {
        (self.places, self.headings) = (Vec::new(), Vec::new());
        // Sources have a folder each, which is said beside them.
        let grouped = tiles || self.entries.iter().any(|e| e.film.is_some());
        let several = grouped && self.entries.windows(2).any(|e| e[0].dir != e[1].dir);
        let (mut y, mut col) = (2, 0);
        for (i, e) in self.entries.iter().enumerate() {
            if several && (i == 0 || self.entries[i - 1].dir != e.dir) {
                if col > 0 {
                    y += STEP.1;
                    col = 0;
                }
                self.headings.push((y, i));
                y += HEADING;
            }
            if tiles {
                self.places.push((2 + col as i32 * STEP.0, y, TILE.0 + 2, TILE.1 + 13));
                col += 1;
                if col == ACROSS {
                    (col, y) = (0, y + STEP.1);
                }
            } else {
                self.places.push((2, y, LIST.2 - 10, ROW - 1));
                y += ROW;
            }
        }
        self.tall = if col > 0 { y + STEP.1 } else { y };
        self.follow();
    }

    /// Scrolls so that the highlight can be seen, and the name of its folder if
    /// it is the first in there.
    fn follow(&mut self) {
        let Some(&(_, y, _, h)) = self.places.get(self.sel) else { return };
        let top = self.headings.iter().find(|x| x.1 == self.sel || self.places[x.1].1 == y).map_or(y, |x| x.0);
        self.scroll = self.scroll.min(top - 2).max(y + h + 3 - LIST.3).max(0);
    }

    /// The nearest one above or below, `n` rows on.
    fn beside(&self, up: bool, n: usize) -> usize {
        let mut at = self.sel;
        for _ in 0..n {
            let (x, y, ..) = self.places[at];
            let past = |r: &&(usize, &Rect)| if up { r.1 .1 < y } else { r.1 .1 > y };
            let next = self.places.iter().enumerate().filter(|r| past(&r)).min_by_key(|(_, r)| ((r.1 - y).abs(), (r.0 - x).abs()));
            let Some((i, _)) = next else { break };
            at = i;
        }
        at
    }

    /// Highlights the first one of which this is true. `false` if there is none.
    fn select(&mut self, wanted: impl Fn(&Entry) -> bool) -> bool {
        let i = self.entries.iter().position(wanted);
        self.sel = i.unwrap_or(self.sel);
        self.follow();
        i.is_some()
    }
}

/// The folder a cart is listed under. One that has a folder of its own, named
/// after it, is with those beside that.
fn folder(root: &Path, cart: &Path) -> String {
    let dir = cart.parent().unwrap_or(root);
    let own = dir != root && dir.file_name() == cart.file_stem();
    let dir = if own { dir.parent().unwrap_or(root) } else { dir };
    dir.strip_prefix(root).ok().map(|p| p.display().to_string()).filter(|d| !d.is_empty()).unwrap_or_else(|| ".".into())
}

/// A folder as it is shown: the one that was opened goes by its own name.
fn called(root: &Path, dir: &str) -> String {
    if dir != "." {
        return dir.to_string();
    }
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    root.file_name().map_or_else(|| "Here".into(), |n| n.to_string_lossy().into_owned())
}

impl Browser {
    pub fn new(root: &Path, opts: &Options) -> Browser {
        let mut b = Browser {
            root: root.to_path_buf(),
            ui: Ui::default(),
            pages: Default::default(),
            page: CARTS,
            opts: *opts,
            previews: None,
            held: [0; 4],
            rest: 0,
            reel: None,
            patient: false,
            note: None,
            running: None,
            backdrop: None,
            projects: Vec::new(),
            ask: Ask::None,
            finding: false,
            setting: 0,
        };
        b.rescan();
        b
    }

    /// Re-read the folder, keeping the selection on the same file if it is still there.
    pub fn rescan(&mut self) {
        let replays = scan_replays(&self.root, &self.pages[REPLAYS].entries);
        self.projects = project::scan(&self.root);
        // What hasn't changed keeps its picture.
        let mut old = std::mem::take(&mut self.pages[CARTS].entries);
        old.append(&mut self.pages[CARTS].hidden);
        let was = self.pages[CARTS].sel;
        let keep = old.get(was).map(|e| e.path.clone());
        let mut carts: Vec<Entry> = scan(&self.root)
            .into_iter()
            .map(|(path, size)| {
                let n = replays.iter().filter(|r| is_of(&r.path, &path)).count();
                let source = crate::studio::source_of(&path, &self.projects).map_or(Source::None, |p| Source::Found(p.clone()));
                let when = std::fs::metadata(&path).and_then(|m| m.modified()).ok();
                let mut e = Entry { name: stem(&path), dir: folder(&self.root, &path), size, when, preview: Preview::Pending, film: None, replays: n, source, path };
                if let Some(o) = old.iter_mut().find(|o| o.path == e.path && o.size == size && o.when == when) {
                    e.preview = std::mem::replace(&mut o.preview, Preview::Pending);
                    if o.source == Source::Inside && e.source == Source::None {
                        e.source = Source::Inside;
                    }
                }
                e
            })
            .collect();
        carts.sort_by(|a, b| a.dir.cmp(&b.dir).then(a.name.cmp(&b.name)));
        let first = keep.and_then(|k| carts.iter().position(|e| e.path == k)).unwrap_or(0);
        let made = self
            .projects
            .iter()
            .map(|p| Entry {
                path: p.dir.clone(),
                name: p.name.clone(),
                dir: p.dir.strip_prefix(&self.root).unwrap_or(&p.dir).display().to_string(),
                size: 0,
                when: None,
                preview: Preview::Pending,
                film: None,
                replays: 0,
                source: Source::Found(p.clone()),
            })
            .collect();

        // Capture previews in the background, highlighted cart first.
        let (before, after) = carts.split_at(first.min(carts.len()));
        let new = after.iter().chain(before).filter(|e| matches!(e.preview, Preview::Pending));
        let jobs: Vec<PathBuf> = new.map(|e| e.path.clone()).collect();
        self.pages[CARTS].find.clear();
        self.pages[CARTS].fill(carts, true);
        self.pages[CARTS].sel = first;
        self.pages[CARTS].follow();
        self.pages[REPLAYS].fill(replays, false);
        self.pages[MAKE].fill(made, false);
        self.reel = None;
        let (tx, rx) = channel();
        let opts = self.opts;
        std::thread::spawn(move || {
            for path in jobs {
                let inside = std::fs::read(&path).is_ok_and(|b| project::has_source(&b));
                let shot = capture(&path, &opts);
                if tx.send((path, shot, inside)).is_err() {
                    return; // the browser rescanned or closed
                }
            }
        });
        self.previews = Some(rx);
        if self.patient {
            self.poll(true);
        }
    }

    /// Looks again for replays: there is a new one whenever a cart was played.
    fn find_replays(&mut self) {
        let replays = scan_replays(&self.root, &self.pages[REPLAYS].entries);
        for c in &mut self.pages[CARTS].entries {
            c.replays = replays.iter().filter(|r| is_of(&r.path, &c.path)).count();
        }
        self.pages[REPLAYS].fill(replays, false);
    }

    fn poll(&mut self, block: bool) {
        let Some(rx) = &self.previews else { return };
        let page = &mut self.pages[CARTS];
        while let Some((path, shot, inside)) = if block { rx.recv().ok() } else { rx.try_recv().ok() } {
            if let Some(e) = page.entries.iter_mut().chain(&mut page.hidden).find(|e| e.path == path) {
                e.preview = Preview::of(shot);
                if inside && e.source == Source::None {
                    e.source = Source::Inside;
                }
            }
        }
    }

    /// Sees to the preview of the highlighted replay.
    fn turn_reel(&mut self) {
        let e = self.pages.get(self.page).and_then(|p| p.entries.get(p.sel));
        let Some(e) = e.filter(|e| e.film.as_ref().is_some_and(|f| f.bad.is_none())) else {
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
        let real = path.canonicalize().ok();
        for k in [CARTS, REPLAYS] {
            if self.pages[k].select(|e| e.path == path || real.is_some() && e.path.canonicalize().ok() == real) {
                self.page = k;
            }
        }
    }

    /// Highlights the source in `dir`, on the page for making carts.
    pub fn select_project(&mut self, dir: &Path) {
        self.pages[MAKE].select(|e| e.path == dir);
        self.page = MAKE;
    }

    /// The source that `cart` was built from, if it is around here.
    pub fn source(&self, cart: &Path) -> Option<&Project> {
        crate::studio::source_of(cart, &self.projects)
    }

    /// Asks whether to open the source that is inside of a cart.
    pub fn ask_source(&mut self, cart: &Path) {
        self.ask = Ask::Unpack(cart.to_path_buf());
    }

    /// Says something at the foot of the list for a while.
    pub fn say(&mut self, what: String) {
        self.note = Some((self.ui.t, what));
    }

    /// Whether letters are being written, rather than pressed as keys.
    pub fn typing(&self) -> bool {
        self.finding || matches!(self.ask, Ask::New { .. })
    }

    fn turn_to(&mut self, page: usize) {
        if page == REPLAYS && self.page != REPLAYS {
            self.find_replays();
        }
        self.finding = false;
        self.page = page;
    }

    /// Goes from a cart to its replays, if it has any, and back.
    fn turn_page(&mut self) {
        if self.page == REPLAYS {
            self.page = CARTS;
            return;
        }
        self.find_replays();
        let [carts, replays, _] = &mut self.pages;
        if let Some(c) = carts.entries.get(carts.sel) {
            // The one that is highlighted there may be of this cart already.
            let there = replays.entries.get(replays.sel).is_some_and(|e| is_of(&e.path, &c.path));
            if !there && !replays.select(|e| is_of(&e.path, &c.path)) {
                let s = format!("No replays of {} yet: every run of 5 seconds or more is recorded.", c.name);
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

    pub fn frame(&mut self, set: &mut Settings) -> Action {
        self.poll(false);
        self.ui.begin();
        let at = |b: &Browser| (b.page, b.pages.get(b.page).map(|p| p.sel));
        let was = at(self);
        self.draw_back();
        let mut action = Action::None;
        if matches!(self.ask, Ask::None) {
            action = self.keys(set);
        }
        self.rest = if was == at(self) { self.rest + 1 } else { 0 };
        self.turn_reel();
        let clicked = if self.page == SET { self.settings_page(set) } else { self.list_page() };
        if action == Action::None {
            action = clicked;
        }
        self.bars();
        let asked = self.ask_box();
        if asked != Action::None {
            action = asked;
        }
        if action != Action::None {
            self.reel = None;
        }
        action
    }

    /// What is highlighted, chosen.
    fn choose(&mut self) -> Action {
        let page = &self.pages[self.page];
        if self.page == MAKE && page.sel == page.entries.len() {
            self.ask = Ask::New { name: String::new(), kind: 1, trouble: String::new() };
            return Action::None;
        }
        match page.entries.get(page.sel) {
            Some(Entry { source: Source::Found(p), .. }) if self.page == MAKE => Action::Edit(p.clone(), self.cart_of(p)),
            Some(e) => Action::Launch(e.path.clone()),
            None => Action::None,
        }
    }

    /// The listed cart that was built from a source.
    pub fn cart_of(&self, p: &Project) -> Option<PathBuf> {
        let page = &self.pages[CARTS];
        page.entries.iter().chain(&page.hidden).find(|e| e.source == Source::Found(p.clone())).map(|e| e.path.clone())
    }

    /// Opens the source of the highlighted cart.
    fn edit(&mut self) -> Action {
        let page = &self.pages[self.page];
        let Some(e) = page.entries.get(page.sel) else { return Action::None };
        match &e.source {
            Source::Found(p) => {
                let cart = if self.page == CARTS { Some(e.path.clone()) } else { self.cart_of(p) };
                return Action::Edit(p.clone(), cart);
            }
            Source::Inside => self.ask = Ask::Unpack(e.path.clone()),
            Source::None => {
                let s = format!("The source of {} isn't in this folder, nor inside of the cart.", e.name);
                self.say(s);
            }
        }
        Action::None
    }

    fn keys(&mut self, set: &mut Settings) -> Action {
        let i = self.ui.input.clone();
        if self.finding {
            if i.keyp(key::ESCAPE as u32) || i.keyp(key::ENTER as u32) {
                self.finding = false;
                if i.keyp(key::ESCAPE as u32) {
                    self.look_for(String::new());
                }
            }
            return Action::None;
        }
        if i.keyp(key::ESCAPE as u32) || i.btnp(BTN_B) && !i.keyp(b'X' as u32) && self.running.is_some() {
            if self.running.is_some() {
                return Action::Resume;
            }
            if self.page != CARTS {
                self.page = CARTS;
                return Action::None;
            }
            if !self.pages[CARTS].find.is_empty() {
                self.look_for(String::new());
                return Action::None;
            }
            return Action::Quit;
        }
        if i.btnp(BTN_SELECT) {
            self.turn_to((self.page + if self.ui.shift() { 3 } else { 1 }) % 4);
            return Action::None;
        }
        let [up, down, left, right] = [BTN_UP, BTN_DOWN, BTN_LEFT, BTN_RIGHT].map(|b| i.btn(b));
        let (up, down) = (self.repeat(0, up), self.repeat(1, down));
        let (left, right) = (self.repeat(2, left), self.repeat(3, right));
        if self.page == SET {
            let n = SETTINGS.len();
            self.setting = (self.setting + if down { 1 } else if up { n - 1 } else { 0 }) % n;
            let by = (right || i.btnp(BTN_A) || i.btnp(BTN_START)) as i32 - left as i32;
            if by != 0 {
                set.nudge(self.setting, by);
            }
            return Action::None;
        }
        if i.keyp(b'/' as u32) || self.ui.chord(b'F') {
            self.finding = true;
            self.ui.input.typed.clear();
            return Action::None;
        }
        if i.keyp(b'R' as u32) && !self.ui.ctrl() && self.page != MAKE {
            self.turn_page();
            return Action::None;
        }
        if i.keyp(b'N' as u32) && !self.ui.ctrl() && self.page == MAKE {
            self.ask = Ask::New { name: String::new(), kind: 1, trouble: String::new() };
            self.ui.input.typed.clear();
            return Action::None;
        }
        // Making a new cart is an entry of its own, after the others.
        let n = self.pages[self.page].entries.len() + (self.page == MAKE) as usize;
        if n == 0 {
            return Action::None;
        }
        let page = &mut self.pages[self.page];
        let was = page.sel;
        let rows = if self.page == CARTS { 3 } else { 14 };
        if page.sel < page.entries.len() {
            if up || down {
                page.sel = page.beside(up, 1);
            }
            let (back, on) = (i.keyp(key::PAGE_UP as u32), i.keyp(key::PAGE_DOWN as u32));
            if back || on || self.page != CARTS && (left || right) {
                page.sel = page.beside(back || left, rows);
            }
        } else if up {
            page.sel = page.sel.saturating_sub(1);
        }
        if self.page == CARTS && (left || right) {
            page.sel = if left { page.sel.saturating_sub(1) } else { page.sel + 1 };
        }
        if self.page == MAKE && down && page.sel == was {
            page.sel += 1;
        }
        if i.keyp(key::HOME as u32) {
            page.sel = 0;
        }
        if i.keyp(key::END as u32) {
            page.sel = n - 1;
        }
        page.sel = page.sel.min(n - 1);
        if page.sel != was {
            page.follow();
        }
        if i.keyp(b'E' as u32) && !self.ui.ctrl() && self.page != REPLAYS {
            return self.edit();
        }
        if i.btnp(BTN_A) || i.btnp(BTN_START) {
            self.ui.input.typed.clear();
            return self.choose();
        }
        Action::None
    }

    fn look_for(&mut self, what: String) {
        let page = &mut self.pages[self.page];
        page.find = what;
        // As they were found: by their folders and names, and replays by age.
        let order: Vec<PathBuf> = {
            let mut all: Vec<&Entry> = page.entries.iter().chain(&page.hidden).collect();
            all.sort_by(|a, b| {
                let age = |e: &Entry| e.film.as_ref().map(|f| std::cmp::Reverse(f.when));
                a.dir.cmp(&b.dir).then(age(a).cmp(&age(b))).then(a.name.cmp(&b.name))
            });
            all.into_iter().map(|e| e.path.clone()).collect()
        };
        page.look_for(self.page == CARTS, |e| order.iter().position(|p| *p == e.path).unwrap_or(0));
    }

    // --------------------------------------------------------------- drawing

    fn draw_back(&mut self) {
        let ui = &mut self.ui;
        ui.gfx.cls(BG);
        // Over a paused cart: its frozen screen shows through, dimmed.
        if let Some(b) = &self.backdrop {
            b.draw_fit(&mut ui.gfx, (0, 0, W, H), true);
            ui.fill((0, 0, W, H), BG & !0xFF | 0xDC);
        }
    }

    fn bars(&mut self) {
        let ui = &mut self.ui;
        ui.fill((0, 0, W, TOP - 1), BAR);
        ui.fill((0, TOP - 1, W, 1), DEEP);
        ui.title(6, 5, 1, ACCENT, "AMIGO");
        let mut turn = None;
        for (k, (name, x, w)) in TABS.into_iter().enumerate() {
            if ui.button((x, 3, w, 12), name, k == self.page) {
                turn = Some(k);
            }
        }
        if let Some(p) = &self.running {
            let s = format!("{} IS PAUSED", truncate(&stem(p).to_uppercase(), 24));
            ui.micro_right(W - 6, 6, ACCENT, &s);
        } else {
            let n: Vec<String> = [(CARTS, "CART"), (REPLAYS, "REPLAY"), (MAKE, "SOURCE")]
                .iter()
                .filter(|k| k.0 == self.page)
                .map(|k| {
                    let n = self.pages[k.0].entries.len();
                    format!("{n} {}{}", k.1, if n == 1 { "" } else { "S" })
                })
                .collect();
            ui.micro_right(W - 6, 6, DIM, &n.concat());
        }
        if self.page != SET && (self.finding || !self.pages[self.page].find.is_empty()) {
            let mut s = self.pages[self.page].find.clone();
            if ui.click((236, 2, 130, 13)) {
                self.finding = true;
            }
            if ui.field((236, 2, 130, 13), &mut s, 24, self.finding) {
                self.look_for(s);
            }
        }

        let ui = &mut self.ui;
        ui.fill((0, FOOT + 1, W, H - FOOT - 1), BAR);
        let esc = if self.running.is_some() { "ESC RESUME   CTRL+Q QUIT" } else if self.page == CARTS { "ESC QUIT" } else { "ESC BACK" };
        let help = match self.page {
            CARTS => format!("Z PLAY   E EDIT   R REPLAYS   / FIND   TAB NEXT PAGE   F5 RESCAN   {esc}"),
            REPLAYS => format!("Z WATCH   R ITS CART   / FIND   TAB NEXT PAGE   F5 RESCAN   {esc}"),
            MAKE => format!("Z OPEN   N NEW CART   / FIND   TAB NEXT PAGE   F5 RESCAN   {esc}"),
            _ => format!("UP/DOWN CHOOSE   LEFT/RIGHT CHANGE   TAB NEXT PAGE   {esc}"),
        };
        match self.note.as_ref().filter(|n| ui.t - n.0 < 300) {
            Some((_, s)) => ui.text(4, FOOT + 3, ACCENT, &truncate(s, 78)),
            None => ui.micro(4, FOOT + 4, DIM, &help),
        };
        if let Some(k) = turn {
            if matches!(self.ask, Ask::None) {
                self.turn_to(k);
            }
        }
    }

    fn list_page(&mut self) -> Action {
        let open = matches!(self.ask, Ask::None);
        let k = self.page;
        if self.pages[k].entries.is_empty() && k != MAKE {
            return self.nothing_here();
        }
        let ui = &mut self.ui;
        let page = &mut self.pages[k];
        // One more row for a new cart.
        let extra = if k == MAKE { ROW + 6 } else { 0 };
        let tall = page.tall + extra;
        ui.panel((LIST.0 - 2, LIST.1 - 2, LIST.2 + 4, LIST.3 + 4), if self.backdrop.is_some() { PANEL & !0xFF | 0xC0 } else { PANEL });
        if ui.over(LIST) && open {
            page.scroll -= ui.input.wheel * 24;
        }
        page.scroll = page.scroll.clamp(0, (tall - LIST.3).max(0));
        page.scroll = ui.scrollbar(1, (LIST.0 + LIST.2 - 4, LIST.1, 5, LIST.3), page.scroll as usize, LIST.3 as usize, tall as usize) as i32;
        let mut action = Action::None;
        let mut chosen = false;
        ui.gfx.clip(LIST.0, LIST.1, LIST.2, LIST.3);
        let inside = ui.over(LIST) && open;
        let off = LIST.1 - page.scroll;
        for &(y, i) in &page.headings {
            let y = y + off;
            if y > LIST.1 - HEADING && y < LIST.1 + LIST.3 {
                let dir = truncate(&called(&self.root, &page.entries[i].dir), 50);
                let x = ui.micro(LIST.0 + 4, y + 4, ACCENT, &dir);
                ui.fill((x + 4, y + 6, LIST.0 + LIST.2 - 12 - x, 1), EDGE);
            }
        }
        for (i, e) in page.entries.iter().enumerate() {
            let (x, y, w, h) = page.places[i];
            let r = (LIST.0 + x, y + off, w, h);
            if r.1 + h < LIST.1 || r.1 > LIST.1 + LIST.3 {
                continue;
            }
            let on = i == page.sel;
            let hot = inside && ui.over(r);
            let running = self.running.as_ref().is_some_and(|p| *p == e.path);
            if k == CARTS {
                if on || hot {
                    ui.panel(r, if on { HILITE } else { EDGE });
                }
                let pic = (r.0 + 1, r.1 + 1, TILE.0, TILE.1);
                ui.fill(pic, 0x000000ff);
                match (&e.preview, &self.backdrop) {
                    (_, Some(b)) if running => b.draw_fit(&mut ui.gfx, pic, false),
                    (Preview::Ready { tile, .. }, _) => tile.draw_fit(&mut ui.gfx, pic, false),
                    _ => {
                        ui.micro(pic.0 + 38, pic.1 + 24, DIM, &"....."[..1 + (ui.t / 12 % 5) as usize]);
                    }
                }
                let bad = matches!(&e.preview, Preview::Ready { shot, .. } if shot.error.is_some());
                ui.text(r.0 + 3, r.1 + TILE.1 + 4, if bad { BAD } else if on { TEXT } else { SOFT }, &truncate(&e.name, 15));
                if running {
                    ui.fill((pic.0, pic.1 + pic.3 - 8, 27, 8), 0x000000c0);
                    ui.micro(pic.0 + 2, pic.1 + pic.3 - 6, ACCENT, "PAUSED");
                }
            } else {
                if on || hot {
                    ui.panel(r, if on { HILITE } else { EDGE });
                }
                ui.text(r.0 + 4, r.1 + 2, if on { TEXT } else { SOFT }, &truncate(&e.name, 24));
                let right = if running {
                    "PAUSED".to_string()
                } else if let Some(f) = &e.film {
                    let s = f.frames / f.fps.max(1);
                    let marks = if f.marks.is_empty() { String::new() } else { format!("{} MARK{}   ", f.marks.len(), if f.marks.len() == 1 { "" } else { "S" }) };
                    format!("{marks}{}   {}:{:02}", ago(f.when).to_uppercase(), s / 60, s % 60)
                } else {
                    truncate(&e.dir, 34)
                };
                ui.micro_right(r.0 + r.2 - 4, r.1 + 3, if running { ACCENT } else if on { TEXT } else { DIM }, &right);
            }
            if hot && ui.clicked {
                page.sel = i;
                chosen = ui.doubled;
            }
        }
        if k == MAKE {
            let i = page.entries.len();
            let r = (LIST.0 + 2, page.tall + off + 4, LIST.2 - 10, ROW + 1);
            let hot = inside && ui.over(r);
            ui.panel(r, if page.sel == i { HILITE } else if hot { EDGE } else { BAR });
            ui.text(r.0 + 4, r.1 + 3, ACCENT, "+ Make a new cart");
            if hot && ui.clicked {
                page.sel = i;
                chosen = true;
            }
        }
        ui.gfx.noclip();
        let pane = self.pane(open);
        if pane != Action::None {
            action = pane;
        }
        if chosen {
            action = self.choose();
        }
        action
    }

    /// More about what is highlighted.
    fn pane(&mut self, open: bool) -> Action {
        let k = self.page;
        let page = &self.pages[k];
        let ui = &mut self.ui;
        let (x, mut y) = (PANE_X, PICTURE.1);
        if self.backdrop.is_some() {
            ui.panel((x - 4, TOP + 1, PANE_W + 8, FOOT - TOP - 2), PANEL & !0xFF | 0xC0);
        }
        let Some(e) = page.entries.get(page.sel) else {
            // The entry for a new cart.
            ui.title(x, y + 2, 1, TEXT, "Your own cart");
            let text = "Start from a small game or from nothing, and change it here: the code, the sprites, the maps, the sounds and the music.\n\nBuilding it takes Rust, which is free: see rustup.rs. The other tools work without.";
            for (i, l) in wrap(text, 25).iter().enumerate() {
                ui.text(x, y + 16 + i as i32 * 10, SOFT, l);
            }
            if ui.button((x, FOOT - 20, 74, 15), "N  NEW CART", true) && open {
                self.ask = Ask::New { name: String::new(), kind: 1, trouble: String::new() };
            }
            return Action::None;
        };
        let running = self.running.as_ref().is_some_and(|p| *p == e.path);
        let mut want = None;
        // The picture: the paused cart shows where it is.
        let shown = if k == MAKE { self.pages[CARTS].entries.iter().find(|c| c.source == e.source) } else { Some(e) };
        if k != MAKE || shown.is_some() {
            let reel = self.reel.as_ref().filter(|r| r.path == e.path && !r.shots.is_empty());
            ui.frame((PICTURE.0 - 1, PICTURE.1 - 1, PICTURE.2 + 2, PICTURE.3 + 2), if ui.over(PICTURE) && open { ACCENT } else { EDGE });
            ui.fill(PICTURE, 0x000000ff);
            match (shown.map(|e| &e.preview), &self.backdrop, reel) {
                (_, Some(b), _) if running => b.draw_fit(&mut ui.gfx, PICTURE, false),
                _ if e.film.as_ref().is_some_and(|f| f.bad.is_some()) => {}
                (_, _, Some(r)) => {
                    // As it comes, then round and round.
                    let last = r.shots.len() - 1;
                    let i = if r.more.is_some() || self.patient { last } else { (ui.t / TURN) as usize % (last + 1) };
                    let (f, s) = &r.shots[i];
                    s.draw_fit(&mut ui.gfx, PICTURE, false);
                    let at = clock(*f, e.film.as_ref().map_or(60, |f| f.fps));
                    let w = at.len() as i32 * 4 + 3;
                    ui.fill((x + PANE_W - w, y + PICTURE.3 - 9, w, 9), 0x000000b0);
                    ui.micro(x + PANE_W - w + 2, y + PICTURE.3 - 7, TEXT, &at);
                }
                (Some(Preview::Ready { large, .. }), _, _) => large.draw_fit(&mut ui.gfx, PICTURE, false),
                _ => {
                    ui.micro(x + 60, y + 41, DIM, "STARTING");
                }
            }
            if ui.click(PICTURE) && open {
                want = Some(Action::Launch(shown.map_or(e.path.clone(), |e| e.path.clone())));
            }
            y += PICTURE.3 + 6;
        }
        ui.title(x, y, 1, TEXT, &truncate(&e.name, 19));
        y += 13;
        if k != MAKE {
            ui.micro(x, y, DIM, &format!("IN {}", truncate(&called(&self.root, &e.dir), 35)));
            y += 9;
        }
        if let Some(f) = &e.film {
            ui.text(x, y, SOFT, &clock(f.frames, f.fps));
            ui.micro_right(x + PANE_W, y + 1, DIM, &format!("{}   {}", ago(f.when).to_uppercase(), human_size(e.size)));
            y += 4;
            for line in f.bad.iter().flat_map(|b| wrap(b, 25)).take(4) {
                y += 9;
                ui.text(x, y, BAD, &line);
            }
            // The marks, some at a time if there are many.
            let n = f.marks.len();
            let mut rows = ((FOOT - 24 - y) / 7).max(2) as usize;
            let mut from = 0;
            if n > rows {
                rows -= 1;
                from = if self.patient { 0 } else { (ui.t / LEAF) as usize % n.div_ceil(rows) * rows };
                y += 7;
                ui.micro(x, y, DIM, &format!("MARKS {}-{} OF {n}", from + 1, (from + rows).min(n)));
            }
            for (i, (at, what)) in f.marks.iter().enumerate().skip(from).take(rows) {
                let what = if what.is_empty() { format!("MARK {}", i + 1) } else { what.to_uppercase() };
                let s = format!("{} {what}", clock(*at, f.fps).split('.').next().unwrap_or_default());
                y += 7;
                ui.micro(x, y, ACCENT, &truncate(&s, 38));
            }
        } else if k == CARTS {
            if let Preview::Ready { shot: s, .. } = &e.preview {
                let mode = if s.mode == ColorMode::Indexed { "256 colours" } else { "true colour" };
                ui.text(x, y, SOFT, &format!("{}x{}, {mode}", s.w, s.h));
                y += 10;
                if let Some(err) = &s.error {
                    for line in wrap(&format!("It halts: {err}"), 25).iter().take(4) {
                        ui.text(x, y, BAD, line);
                        y += 9;
                    }
                }
            }
            ui.text(x, y, SOFT, &human_size(e.size));
            y += 10;
            match &e.source {
                Source::Found(_) => ui.text(x, y, GOOD, "Its source is here"),
                Source::Inside => ui.text(x, y, GOOD, "Its source is inside"),
                Source::None => 0,
            };
        } else {
            for l in wrap(&e.dir, 25).iter().take(3) {
                ui.text(x, y, SOFT, l);
                y += 9;
            }
            if shown.is_none() {
                y += 4;
                ui.text(x, y, DIM, "Not built yet");
            }
        }

        // What can be done with it.
        let y = FOOT - 20;
        let mut act = None;
        let b = |ui: &mut Ui, x: i32, w: i32, s: &str, main: bool| ui.button((x, y, w, 15), s, main) && open;
        match k {
            CARTS => {
                if b(ui, x, 50, if running { "Z  RESUME" } else { "Z  PLAY" }, true) {
                    act = Some(0);
                }
                if e.source != Source::None && b(ui, x + 52, 44, "E  EDIT", false) {
                    act = Some(1);
                }
                if e.replays > 0 && b(ui, x + 98, 56, &format!("R  REPLAYS {}", e.replays).chars().take(13).collect::<String>(), false) {
                    act = Some(2);
                }
            }
            REPLAYS => {
                if b(ui, x, 60, if running { "Z  GO ON" } else { "Z  WATCH" }, true) {
                    act = Some(0);
                }
                if b(ui, x + 62, 60, "R  ITS CART", false) {
                    act = Some(2);
                }
            }
            _ => {
                if b(ui, x, 60, "Z  OPEN", true) {
                    act = Some(0);
                }
            }
        }
        match act {
            Some(0) => self.choose(),
            Some(1) => self.edit(),
            Some(_) => {
                self.turn_page();
                Action::None
            }
            None => want.unwrap_or(Action::None),
        }
    }

    fn nothing_here(&mut self) -> Action {
        let k = self.page;
        let ui = &mut self.ui;
        let root = truncate(&self.root.display().to_string(), 60);
        let find = &self.pages[k].find;
        let (title, lines) = if !find.is_empty() {
            ("Nothing with that name", ["Esc shows everything again.".to_string(), String::new()])
        } else if k == REPLAYS {
            ("No replays yet", ["Every run of 5 seconds or more is recorded,".to_string(), "to replays/ next to the cart.".into()])
        } else {
            ("No carts here", ["Looked for .wasm and .wat files under".to_string(), root])
        };
        let mid = |ui: &mut Ui, y: i32, c: u32, s: &str| ui.text((W - s.chars().count() as i32 * 6) / 2, y, c, s);
        ui.title((W - title.len() as i32 * 8) / 2, 86, 1, TEXT, title);
        mid(ui, 104, SOFT, &lines[0]);
        mid(ui, 114, SOFT, &lines[1]);
        if k == CARTS && self.pages[k].find.is_empty() {
            mid(ui, 134, DIM, "Open another folder with: amigo FOLDER");
            if ui.button((W / 2 - 60, 150, 120, 18), "MAKE YOUR OWN", true) {
                self.turn_to(MAKE);
                self.ask = Ask::New { name: String::new(), kind: 1, trouble: String::new() };
            }
        }
        Action::None
    }

    fn settings_page(&mut self, set: &mut Settings) -> Action {
        let ui = &mut self.ui;
        ui.panel((LIST.0 - 2, LIST.1 - 2, 214, LIST.3 + 4), PANEL);
        if let Some(i) = settings_rows(ui, set, (LIST.0 + 4, LIST.1 + 6), 202, Some(self.setting)) {
            self.setting = i;
        }
        for (i, l) in wrap(Settings::about(self.setting), 33).iter().enumerate() {
            ui.text(LIST.0 + 6, LIST.1 + 90 + i as i32 * 10, SOFT, l);
        }
        if !set.has_sound {
            ui.text(LIST.0 + 6, LIST.1 + 160, DIM, "There is no sound device.");
        }
        let x = 230;
        ui.panel((x - 6, LIST.1 - 2, W - x + 2, LIST.3 + 4), PANEL);
        ui.title(x, LIST.1 + 6, 1, TEXT, "Keys");
        let keys = [
            ("Arrows, or a stick", "Move"),
            ("Z or Space / X / A / S", "A / B / X / Y"),
            ("Enter / Tab", "Start / Select"),
            ("Esc, or Guide", "Pause: the menu"),
            ("F5", "Start again"),
            ("F6 / F7 / F8", "Save, load, slot"),
            ("F9", "Another screen"),
            ("F10", "How fast it runs"),
            ("F11", "Fullscreen"),
            ("F12", "Screenshot"),
            ("Ctrl+P / Ctrl+N", "Freeze, step"),
            ("Ctrl+B", "Mark this moment"),
            ("` held", "Fast forward"),
            ("Ctrl+Q", "Quit"),
        ];
        for (i, (k, what)) in keys.iter().enumerate() {
            let y = LIST.1 + 22 + i as i32 * 13;
            ui.text(x, y, ACCENT, k);
            ui.text(x + 140, y, SOFT, &truncate(what, 18));
        }
        ui.text(x, LIST.1 + 212, DIM, concat!("Amigo ", env!("CARGO_PKG_VERSION")));
        Action::None
    }

    // ------------------------------------------------------------- questions

    fn ask_box(&mut self) -> Action {
        if matches!(self.ask, Ask::None) {
            return Action::None;
        }
        self.ui.dim();
        let no = self.ui.pressed(key::ESCAPE);
        let yes = self.ui.pressed(key::ENTER);
        let ui = &mut self.ui;
        let mut close = no;
        let mut action = Action::None;
        match &mut self.ask {
            Ask::None => {}
            Ask::New { name, kind, trouble } => {
                let r = (60, 34, 360, 198);
                ui.panel((r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2), EDGE);
                ui.panel(r, PANEL);
                ui.title(r.0 + 10, r.1 + 9, 1, TEXT, "A new cart");
                ui.text(r.0 + 10, r.1 + 29, SOFT, "Name");
                // The name is that of a folder and of a crate, so it is made to fit.
                let mut s = name.clone();
                if ui.field((r.0 + 50, r.1 + 25, 190, 14), &mut s, 24, true) {
                    *name = s.to_lowercase().chars().map(|c| if c == ' ' { '-' } else { c }).collect();
                    trouble.clear();
                }
                let n = TEMPLATES.len();
                let by = ui.hit(key::RIGHT) as usize + ui.hit(key::DOWN) as usize + (ui.hit(key::LEFT) as usize + ui.hit(key::UP) as usize) * (n - 1);
                *kind = (*kind + by) % n;
                ui.text(r.0 + 10, r.1 + 50, SOFT, "Start from");
                for (i, t) in TEMPLATES.iter().enumerate() {
                    if ui.button((r.0 + 10 + i as i32 * 114, r.1 + 63, 110, 18), &t.name.to_uppercase(), *kind == i) {
                        *kind = i;
                    }
                }
                for (i, l) in wrap(TEMPLATES[*kind].about, 56).iter().enumerate() {
                    ui.text(r.0 + 10, r.1 + 90 + i as i32 * 10, SOFT, l);
                }
                let place = self.root.join(if name.is_empty() { "..." } else { name.as_str() });
                ui.text(r.0 + 10, r.1 + 136, DIM, &format!("Goes into {}", truncate(&place.display().to_string(), 46)));
                let bad = (!name.is_empty()).then(|| project::bad_name(name)).flatten();
                let said = if trouble.is_empty() { bad.unwrap_or_default().to_string() } else { trouble.clone() };
                ui.text(r.0 + 10, r.1 + 152, BAD, &truncate(&said, 56));
                let make = ui.button((r.0 + 10, r.1 + 172, 100, 16), "ENTER  MAKE IT", true) || yes;
                close |= ui.button((r.0 + 114, r.1 + 172, 80, 16), "ESC  CANCEL", false);
                if make && !close {
                    match project::create(&self.root, name, &TEMPLATES[*kind]) {
                        Ok(p) => {
                            action = Action::Edit(p, None);
                            close = true;
                        }
                        Err(e) => *trouble = e,
                    }
                }
            }
            Ask::Unpack(cart) => {
                let r = (80, 70, 320, 118);
                ui.panel((r.0 - 1, r.1 - 1, r.2 + 2, r.3 + 2), EDGE);
                ui.panel(r, PANEL);
                ui.title(r.0 + 10, r.1 + 9, 1, TEXT, "Open the source inside?");
                let text = format!(
                    "{} carries its source. It will be unpacked into a new folder here, and the cart stays as it is. Only code and assets come out, nothing that runs while building.",
                    stem(cart)
                );
                for (i, l) in wrap(&text, 50).iter().enumerate() {
                    ui.text(r.0 + 10, r.1 + 28 + i as i32 * 10, SOFT, l);
                }
                let go = ui.button((r.0 + 10, r.1 + 92, 100, 16), "ENTER  OPEN IT", true) || yes;
                close |= ui.button((r.0 + 114, r.1 + 92, 80, 16), "ESC  CANCEL", false);
                if go && !close {
                    close = true;
                    match project::unpack(&self.root, cart) {
                        Ok((p, more)) => {
                            if more {
                                self.note = Some((ui.t, "It used other crates too: they are in Cargo.theirs.toml.".into()));
                            }
                            action = Action::Edit(p, None);
                        }
                        Err(e) => self.note = Some((ui.t, e)),
                    }
                }
            }
        }
        if close {
            self.ask = Ask::None;
        }
        action
    }
}

/// The settings with their values, which can be clicked. Says which row the
/// pointer was used on. The pause menu has these too.
pub fn settings_rows(ui: &mut Ui, set: &mut Settings, (x, y): (i32, i32), w: i32, on: Option<usize>) -> Option<usize> {
    let mut used = None;
    for (i, name) in SETTINGS.iter().enumerate() {
        let r = (x - 2, y + i as i32 * 18 - 3, w + 4, 16);
        if on == Some(i) {
            ui.panel(r, HILITE);
        } else if ui.over(r) {
            ui.panel(r, EDGE);
        }
        ui.text(x + 4, r.1 + 5, TEXT, name);
        let by = ui.arrows((x + w - 94, r.1 + 2, 92, 12), &set.value(i));
        if by != 0 {
            set.nudge(i, by);
        }
        if ui.click(r) {
            used = Some(i);
        }
    }
    used
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("amigo-browser-{name}-{}", std::process::id()));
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
            r#"(module (import "amigo" "cls" (func $cls (param i32)))
                (memory (export "memory") 1)
                (func (export "draw") (call $cls (i32.const 4))))"#,
        )
        .unwrap();
        std::fs::write(d.join("broken.wasm"), b"not wasm").unwrap();
        let opts = Options { fuel: 1_000_000, seed: 1, persist: false, record: false };
        let mut b = Browser::new(&d, &opts);
        b.wait_for_previews();
        assert_eq!(b.pages[CARTS].entries.len(), 2);
        let Preview::Ready { shot: bad, .. } = &b.pages[CARTS].entries[0].preview else { panic!("no preview") };
        assert!(bad.error.is_some(), "broken cart should report an error");
        let Preview::Ready { shot: red, .. } = &b.pages[CARTS].entries[1].preview else { panic!("no preview") };
        assert!(red.error.is_none());
        assert_eq!(&red.rgba[..4], &[0xc6, 0x42, 0x4f, 255]);

        // DOWN selects the second cart, A launches it.
        let press = |b: &mut Browser, bit: u32| {
            b.ui.input.begin_frame();
            b.ui.input.buttons = 1 << bit;
            let a = b.frame(&mut Settings::default());
            b.ui.input.begin_frame();
            b.ui.input.buttons = 0;
            b.frame(&mut Settings::default());
            a
        };
        assert!(matches!(press(&mut b, BTN_RIGHT), Action::None));
        match press(&mut b, BTN_A) {
            Action::Launch(p) => assert_eq!(p.file_name().unwrap(), "red.wat"),
            _ => panic!("expected launch"),
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
