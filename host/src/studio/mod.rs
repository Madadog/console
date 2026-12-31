//! The workshop: where carts are written and changed, without leaving the
//! console. The tools work for everybody; building takes Rust.

pub mod cargo;
mod code;
mod disk;
mod paint;
pub mod project;
mod rust;
mod sheet;
mod sound;
mod starter;
mod text;
mod tiles;
mod tunes_file;

use crate::audio::Chip;
use crate::input::key;
use crate::ui::{human_size, tone::*, truncate, wrap, Ui, H, W};
use cargo::{Job, Kit, Problem};
use code::Code;
use disk::write_whole;
use paint::Paint;
use project::Project;
use sheet::Sheet;
use sound::{Bank, Tones};
use std::path::{Path, PathBuf};
use std::sync::mpsc::Receiver;
use tiles::{Map, Tiles};

/// The tools have what is between the bar at the top and the one at the foot.
pub const TOP: i32 = 14;
pub const FOOT: i32 = H - 10;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Tool {
    Code,
    Sprites,
    Map,
    Sounds,
    Song,
    Cart,
}

const TOOLS: [(Tool, &str, &str); 6] = [
    (Tool::Code, "CODE", "Write what the cart does (F1)"),
    (Tool::Sprites, "SPRITES", "Draw (F2)"),
    (Tool::Map, "MAP", "Lay out levels (F3)"),
    (Tool::Sounds, "SOUNDS", "Make sound effects (F4)"),
    (Tool::Song, "SONG", "Write music (F4 again)"),
    (Tool::Cart, "CART", "Building, sharing, and what is in the cart"),
];

/// What the tools get to see of the workshop, and can ask of it.
pub struct Cx<'a> {
    pub project: &'a Project,
    pub problems: &'a [Problem],
    pub chip: &'a mut Chip,
    /// How wide and high sprites and tiles are.
    pub cell: &'a mut i32,
    /// The tool made use of Esc, or of Enter in its place.
    pub escaped: bool,
    /// Keys to show at the foot.
    pub hint: Option<String>,
    note: Option<String>,
}

impl Cx<'_> {
    pub fn say(&mut self, s: impl Into<String>) {
        self.note = Some(s.into());
    }
}

/// What the workshop wants of the rest of the console.
#[derive(Debug, PartialEq)]
pub enum Want {
    Nothing,
    /// Back to the list.
    Leave,
    Run(PathBuf),
}

/// An asset that is open, or why it isn't.
enum Asset<T> {
    None,
    Open(T),
    Bad(String),
}

impl<T> Asset<T> {
    fn of(path: Option<PathBuf>, open: impl Fn(PathBuf) -> Result<T, String>) -> Asset<T> {
        match path.map(open) {
            None => Asset::None,
            Some(Ok(t)) => Asset::Open(t),
            Some(Err(e)) => Asset::Bad(e),
        }
    }

    fn get(&mut self) -> Option<&mut T> {
        if let Asset::Open(t) = self { Some(t) } else { None }
    }
}

/// Files of one kind, and which of them is open.
struct Shelf<T> {
    paths: Vec<PathBuf>,
    cur: usize,
    asset: Asset<T>,
}

impl<T> Shelf<T> {
    fn new(paths: Vec<PathBuf>, open: impl Fn(PathBuf) -> Result<T, String>) -> Shelf<T> {
        let asset = Asset::of(paths.first().cloned(), open);
        Shelf { paths, cur: 0, asset }
    }

    /// What the open one is called, if there are others.
    fn name(&self) -> Option<String> {
        let p = self.paths.get(self.cur).filter(|_| self.paths.len() > 1)?;
        Some(p.file_stem().unwrap_or_default().to_string_lossy().into_owned())
    }

    fn turn(&mut self, by: i32, open: impl Fn(PathBuf) -> Result<T, String>) {
        self.cur = (self.cur as i32 + by).rem_euclid(self.paths.len() as i32) as usize;
        self.asset = Asset::of(self.paths.get(self.cur).cloned(), open);
    }
}

pub struct Studio {
    pub ui: Ui,
    pub project: Project,
    pub tool: Tool,
    code: Code,
    paint: Paint,
    tiles: Tiles,
    tones: Tones,
    sheets: Shelf<Sheet>,
    maps: Shelf<Map>,
    banks: Shelf<Bank>,
    cell: i32,
    pub chip: Chip,
    pub kit: Kit,
    looking: Option<Receiver<Kit>>,
    job: Option<Job>,
    /// The job is rustup's, not a build.
    adding: bool,
    /// What to do when the build is there.
    after: After,
    problems: Vec<Problem>,
    log: Vec<String>,
    log_top: usize,
    /// Something to say, whether it is bad, and since when.
    note: Option<(String, bool, u32)>,
    /// Where its cart goes.
    pub out: PathBuf,
    /// Whether to wait for things that take a while (runs without a window).
    pub patient: bool,
    /// The cart was built since it was opened, and how that went.
    built: Option<Result<f32, String>>,
}

#[derive(Clone, Copy, PartialEq)]
enum After {
    Run,
    Stop,
    Share { source: bool },
}

impl Drop for Studio {
    /// Nothing that was made is lost, however the console ends.
    fn drop(&mut self) {
        if self.dirty() {
            if let Err(e) = self.save() {
                eprintln!("amigo: {e}");
            }
        }
    }
}

impl Studio {
    /// Opens a cart's source. `out` is the cart it was opened from, if any.
    pub fn open(project: Project, out: Option<PathBuf>) -> Studio {
        let code = Code::open(&project);
        // How large its sprites are, by what it says itself.
        let cell = code.sources().find_map(|s| {
            let at = s.find("use_as_sheet(")? + 13;
            s[at..].split(|c: char| !c.is_ascii_digit()).next()?.parse::<i32>().ok()
        });
        let is_sound = |p: &PathBuf| std::fs::read(p).is_ok_and(|b| b.starts_with(b"amigo-sounds"));
        let banks = project.files("assets", &[".txt"]).into_iter().filter(is_sound).collect();
        let looking = Some(cargo::look_later(&project.dir));
        Studio {
            ui: Ui::default(),
            tool: Tool::Code,
            code,
            paint: Paint::default(),
            tiles: Tiles::default(),
            tones: Tones::default(),
            sheets: Shelf::new(project.files("assets", &[".bmp"]), Sheet::open),
            maps: Shelf::new(project.files("assets", &[".csv"]), Map::open),
            banks: Shelf::new(banks, Bank::open),
            cell: cell.filter(|c| [8, 16].contains(c)).unwrap_or(8),
            chip: Chip::default(),
            kit: Kit::Looking,
            looking,
            job: None,
            adding: false,
            after: After::Stop,
            problems: Vec::new(),
            log: Vec::new(),
            log_top: 0,
            note: None,
            out: out.unwrap_or_else(|| project.cart()),
            patient: false,
            built: None,
            project,
        }
    }

    pub fn dirty(&self) -> bool {
        self.code.dirty()
            || matches!(&self.sheets.asset, Asset::Open(s) if s.dirty)
            || matches!(&self.maps.asset, Asset::Open(m) if m.dirty)
            || matches!(&self.banks.asset, Asset::Open(b) if b.dirty)
    }

    pub fn building(&self) -> bool {
        self.job.is_some()
    }

    fn say(&mut self, s: impl Into<String>, bad: bool) {
        self.note = Some((s.into(), bad, self.ui.t));
    }

    /// Writes everything that has changed.
    pub fn save(&mut self) -> Result<(), String> {
        let mut kept = self.code.save()?;
        if let Some(s) = self.sheets.asset.get().filter(|s| s.dirty) {
            kept.extend(s.save()?);
        }
        if let Some(m) = self.maps.asset.get().filter(|m| m.dirty) {
            kept.extend(m.save()?);
        }
        if let Some(b) = self.banks.asset.get().filter(|b| b.dirty) {
            kept.extend(b.save()?);
        }
        if let Some(p) = kept.first() {
            let s = format!("Another program had changed it too: that version is in {}", self.project.short(p));
            self.say(s, true);
        }
        Ok(())
    }

    fn save_and_say(&mut self) -> bool {
        match self.save() {
            Ok(()) => true,
            Err(e) => {
                self.say(e, true);
                false
            }
        }
    }

    /// Saves, builds and then runs the cart.
    pub fn run(&mut self) {
        self.build(After::Run);
    }

    fn build(&mut self, after: After) {
        self.wait_for_kit();
        if !self.save_and_say() {
            return;
        }
        match &self.kit {
            Kit::Ready(_) => {}
            Kit::Looking => return self.say("Still looking for Rust. Try again in a moment.", false),
            _ => {
                self.tool = Tool::Cart;
                return self.say("Building carts takes Rust: see here.", true);
            }
        }
        self.job = None; // stops one that is on
        self.problems.clear();
        self.after = after;
        match Job::build(&self.project.dir, &self.project.crate_name()) {
            Ok(j) => (self.job, self.adding) = (Some(j), false),
            Err(e) => self.say(e, true),
        }
    }

    fn wait_for_kit(&mut self) {
        if let Some(rx) = &self.looking {
            let got = if self.patient { rx.recv().ok() } else { rx.try_recv().ok() };
            if let Some(k) = got {
                (self.kit, self.looking) = (k, None);
            }
        }
    }

    /// Goes on with whatever is running in the background. The workshop needn't
    /// be on the screen for that.
    pub fn work(&mut self) -> Want {
        self.wait_for_kit();
        let Some(job) = &mut self.job else { return Want::Nothing };
        let Some(done) = job.poll(self.patient) else { return Want::Nothing };
        let job = self.job.take().unwrap();
        let secs = job.began.elapsed().as_secs_f32();
        self.log = job.log.clone();
        self.log_top = 0;
        if self.adding {
            self.looking = Some(cargo::look_later(&self.project.dir));
            self.kit = Kit::Looking;
            match done {
                Ok(_) => self.say("Added. Carts can be built now.", false),
                Err(e) => self.say(format!("rustup: {e}"), true),
            }
            return Want::Nothing;
        }
        self.problems = job.problems.clone();
        let made = match done {
            Ok(Some(made)) => made,
            Ok(None) => return self.failed("The build made no cart. Is crate-type \"cdylib\" in its Cargo.toml?".into()),
            Err(e) => return self.failed(e),
        };
        let wasm = match std::fs::read(&made).map_err(|e| format!("{}: {e}", made.display())) {
            Ok(b) => b,
            Err(e) => return self.failed(e),
        };
        self.built = Some(Ok(secs));
        let shared = match self.after {
            After::Share { source: true } => Some(project::pack(&self.project, &wasm)),
            After::Share { source: false } => Some(Ok(project::strip(&wasm))),
            _ => None,
        };
        if let Some(b) = shared {
            let to = self.project.dir.join("share").join(format!("{}.wasm", self.project.name));
            match b.and_then(|b| write_whole(&to, &b).map(|_| b.len())) {
                Ok(n) => self.say(format!("Wrote {}, {}. Amigo plays it anywhere.", to.display(), human_size(n as u64)), false),
                Err(e) => self.say(e, true),
            }
            return Want::Nothing;
        }
        if let Err(e) = write_whole(&self.out, &wasm) {
            return self.failed(e);
        }
        let warnings = self.problems.len();
        self.say(
            match warnings {
                0 => format!("Built in {secs:.1} seconds, {}.", human_size(wasm.len() as u64)),
                n => format!("Built in {secs:.1} seconds, with {n} warning{}.", if n == 1 { "" } else { "s" }),
            },
            false,
        );
        if self.after == After::Run { Want::Run(self.out.clone()) } else { Want::Nothing }
    }

    fn failed(&mut self, why: String) -> Want {
        self.built = Some(Err(why.clone()));
        if let Some(p) = self.problems.iter().find(|p| p.error).cloned() {
            if self.code.show(&p.file, p.line, p.col) {
                self.tool = Tool::Code;
            }
            self.say(why, true);
        } else {
            // Something about the project, not about a line of it.
            self.tool = Tool::Cart;
            self.say(why, true);
        }
        Want::Nothing
    }

    /// The cart was running and has halted. If it says where in the source that
    /// was, the editor goes there.
    pub fn halted(&mut self, error: &str) {
        let place = error.match_indices("src/").find_map(|(i, _)| {
            let mut parts = error[i..].split(|c: char| c == ':' || c.is_whitespace());
            let file = parts.next().filter(|f| f.ends_with(".rs"))?;
            let line = parts.next()?.parse::<usize>().ok()?;
            let col = parts.next().and_then(|c| c.parse::<usize>().ok()).unwrap_or(1);
            let file = self.project.dir.join(file);
            file.exists().then(|| (file, line.saturating_sub(1), col.saturating_sub(1)))
        });
        // A panic says the place first, which the editor shows anyway.
        let first = error.lines().find(|l| !l.trim().is_empty() && !l.starts_with("panicked at")).unwrap_or(error);
        self.say(format!("It halted: {first}"), true);
        self.log = error.lines().map(str::to_string).collect();
        self.log_top = 0;
        if let Some((file, line, col)) = place {
            self.problems.push(Problem { error: true, file: file.clone(), line, col, end: col + 1, message: format!("It halted here: {first}") });
            self.code.show(&file, line, col);
            self.tool = Tool::Code;
        }
    }

    // -------------------------------------------------------------- the screen

    pub fn frame(&mut self) -> Want {
        self.ui.begin();
        // Files that other programs change come in once a second.
        if self.ui.t.is_multiple_of(60) {
            self.refresh();
        }
        let mut want = self.work();
        if want != Want::Nothing {
            return want;
        }
        let ctrl = self.ui.ctrl();
        if ctrl && self.ui.pressed(b'S') && self.save_and_say() && self.note.as_ref().is_none_or(|n| n.2 != self.ui.t) {
            self.say("Saved.", false);
        }
        if ctrl && self.ui.pressed(b'R') {
            self.run();
        }
        if ctrl && self.ui.pressed(b'B') {
            self.build(After::Stop);
        }
        for (i, t) in [Tool::Code, Tool::Sprites, Tool::Map, Tool::Sounds].into_iter().enumerate() {
            if self.ui.pressed(key::f(i as u8 + 1)) {
                self.turn_to(if t == Tool::Sounds && self.tool == Tool::Sounds { Tool::Song } else { t });
            }
        }
        self.ui.gfx.cls(BG);
        let mut cx = Cx {
            project: &self.project,
            problems: &self.problems,
            chip: &mut self.chip,
            cell: &mut self.cell,
            escaped: false,
            hint: None,
            note: None,
        };
        let ui = &mut self.ui;
        let mut missing = None;
        match self.tool {
            Tool::Code => self.code.frame(ui, &mut cx),
            Tool::Sprites => match &mut self.sheets.asset {
                Asset::Open(s) => self.paint.frame(ui, &mut cx, s),
                Asset::Bad(e) => missing = Some(Some(e.clone())),
                Asset::None => missing = Some(None),
            },
            Tool::Map => match (&mut self.maps.asset, &mut self.sheets.asset) {
                (Asset::Open(m), Asset::Open(s)) => self.tiles.frame(ui, &mut cx, m, s),
                (Asset::Bad(e), _) | (_, Asset::Bad(e)) => missing = Some(Some(e.clone())),
                _ => missing = Some(None),
            },
            Tool::Sounds | Tool::Song => match &mut self.banks.asset {
                Asset::Open(b) if self.tool == Tool::Sounds => self.tones.sounds(ui, &mut cx, b),
                Asset::Open(b) => self.tones.song(ui, &mut cx, b),
                Asset::Bad(e) => missing = Some(Some(e.clone())),
                Asset::None => missing = Some(None),
            },
            Tool::Cart => {}
        }
        let (escaped, hint, note) = (cx.escaped, cx.hint.take(), cx.note.take());
        if let Some(n) = note {
            self.say(n, false);
        }
        if let Some(why) = missing {
            self.nothing_there(why);
        }
        if self.tool == Tool::Cart {
            self.cart_page();
        }
        if let Asset::Open(b) = &self.banks.asset {
            self.tones.player.tick(&b.tunes, &mut self.chip, 1.0 / 60.0);
        }
        self.chip.render_frame(60);

        want = self.bars(hint);
        if self.ui.pressed(key::ESCAPE) && !escaped {
            want = Want::Leave;
        }
        if want == Want::Leave && !self.save_and_say() {
            want = Want::Nothing;
        }
        if want == Want::Leave {
            self.job = None;
        }
        want
    }

    pub fn turn_to(&mut self, t: Tool) {
        if self.tool == Tool::Song && t != Tool::Song {
            self.tones.player.playing = false;
        }
        self.tool = t;
    }

    fn refresh(&mut self) {
        let mut said = self.code.refresh();
        let mut take = |name: String, r: Option<Result<(), String>>| match r {
            Some(Ok(())) => said = Some(format!("{name} was changed by another program.")),
            Some(Err(e)) => said = Some(e),
            None => {}
        };
        if let Some(s) = self.sheets.asset.get() {
            take(s.disk.name(), s.refresh());
        }
        if let Some(m) = self.maps.asset.get() {
            take(m.disk.name(), m.refresh());
        }
        if let Some(b) = self.banks.asset.get() {
            take(b.disk.name(), b.refresh());
        }
        if let Some(s) = said {
            self.say(s, false);
        }
    }

    fn bars(&mut self, hint: Option<String>) -> Want {
        let mut want = Want::Nothing;
        let star = self.dirty();
        let ui = &mut self.ui;
        ui.fill((0, 0, W, TOP), BAR);
        if ui.button_tip((2, 2, 25, 10), "< ALL", false, "Back to all carts. Everything is saved (Esc)") {
            want = Want::Leave;
        }
        ui.text(32, 4, ACCENT, &format!("{}{}", truncate(&self.project.name, 16), if star { "*" } else { "" }));
        let mut turn = None;
        let mut x = 140;
        for (t, name, tip) in TOOLS {
            let w = name.len() as i32 * 4 + 9;
            if ui.button_tip((x, 2, w, 12), name, self.tool == t, tip) {
                turn = Some(t);
            }
            x += w + 2;
        }
        let run = (W - 66, 2, 64, 10);
        let mut go = false;
        if let Some(j) = &self.job {
            let secs = j.began.elapsed().as_secs();
            ui.panel(run, 0x7a6224ff);
            // A bar that goes to and fro: cargo doesn't say how far it is.
            let at = (ui.t as i32 % 104 - 52).abs();
            ui.fill((run.0 + at, run.1 + 9, 12, 1), ACCENT);
            ui.micro(run.0 + 4, run.1 + 3, TEXT, &format!("{} {secs}S", if self.adding { "ADDING" } else { "BUILDING" }));
        } else {
            let hot = ui.over(run);
            ui.panel(run, if hot { 0x4a9a55ff } else { 0x2f7a4aff });
            ui.micro(run.0 + 17, run.1 + 3, TEXT, "RUN  F5");
            if hot {
                ui.tip = Some("Save, build and run the cart (F5 or Ctrl+R)".into());
            }
            go = ui.click(run);
        }
        // Which of several files of this kind is open.
        let several = match self.tool {
            Tool::Sprites => self.sheets.name(),
            Tool::Map => self.maps.name(),
            Tool::Sounds | Tool::Song => self.banks.name(),
            _ => None,
        };
        if let Some(name) = several {
            let by = ui.arrows((x + 4, 2, W - 70 - x - 6, 10), &truncate(&name, 12).to_uppercase());
            if by != 0 && self.save_and_say() {
                match self.tool {
                    Tool::Sprites => (self.sheets.turn(by, Sheet::open), self.paint = Paint::default()).0,
                    Tool::Map => (self.maps.turn(by, Map::open), self.tiles = Tiles::default()).0,
                    _ => (self.banks.turn(by, Bank::open), self.tones = Tones::default()).0,
                }
            }
        }
        if go {
            self.run();
        }
        if let Some(t) = turn {
            self.turn_to(t);
        }

        let ui = &mut self.ui;
        ui.fill((0, FOOT, W, H - FOOT), BAR);
        let long = |n: &(String, bool, u32)| if n.1 { 900 } else { 300 };
        let note = self.note.clone().filter(|n| ui.t - n.2 < long(n));
        if let Some((s, bad, _)) = note {
            ui.fill((0, FOOT, W, H - FOOT), if bad { 0x7a2e3aff } else { BAR });
            ui.text(4, FOOT + 2, if bad { TEXT } else { GOOD }, &truncate(&s, 78));
        } else if let Some(t) = ui.tip.clone() {
            ui.text(4, FOOT + 2, SOFT, &truncate(&t, 78));
        } else {
            let s = hint.unwrap_or_else(|| {
                match self.tool {
                    Tool::Code => "F1 CODE   F2 SPRITES   F3 MAP   F4 SOUNDS, SONG   F5 RUN   ESC ALL CARTS",
                    Tool::Sprites => "ARROWS OTHER SPRITE   CTRL+Z UNDO   [ ] COLOUR   F1 CODE   F5 RUN   ESC ALL CARTS",
                    Tool::Map => "ARROWS OR MIDDLE BUTTON MOVE   WHEEL ZOOMS   CTRL+Z UNDO   F5 RUN   ESC ALL CARTS",
                    Tool::Sounds => "SPACE PLAYS   UP/DOWN OTHER SOUND   CTRL+Z UNDO   F4 SONG   F5 RUN   ESC ALL CARTS",
                    _ => "CTRL+B BUILD   F5 RUN   ESC ALL CARTS",
                }
                .into()
            });
            ui.micro(4, FOOT + 3, DIM, &s);
        }
        want
    }

    /// In place of a tool that has no file to work on.
    fn nothing_there(&mut self, why: Option<String>) {
        let ui = &mut self.ui;
        if let Some(e) = why {
            ui.title(30, 60, 1, BAD, "This file can't be opened");
            for (i, l) in wrap(&e, 68).iter().enumerate() {
                ui.text(30, 80 + i as i32 * 10, SOFT, l);
            }
            return;
        }
        // A map needs sprites to be made of.
        let (kind, file, line) = match self.tool {
            Tool::Map if matches!(self.sheets.asset, Asset::Open(_)) => ("map", "map.csv", "static MAP: TileMap = include_map!(\"../assets/map.csv\");"),
            Tool::Sprites | Tool::Map => ("sprite sheet", "sprites.bmp", "static SPRITES: Image = include_sheet!(\"../assets/sprites.bmp\");"),
            _ => ("sounds", "sounds.txt", "static TUNES: Tunes = include_tunes!(\"../assets/sounds.txt\");"),
        };
        ui.title(30, 60, 1, TEXT, &format!("This cart has no {kind} yet"));
        ui.text(30, 80, SOFT, &format!("Make assets/{file}, and have the cart include it with:"));
        ui.text(30, 94, ACCENT, line);
        ui.text(30, 108, DIM, "(That needs an SDK that knows how, such as the copy new carts get.)");
        if !ui.button((30, 126, 120, 16), "MAKE IT", false) {
            return;
        }
        let path = self.project.dir.join("assets").join(file);
        let made = match kind {
            "map" => write_whole(&path, tiles::csv(40, &[0; 40 * 23]).as_bytes()),
            "sprite sheet" => write_whole(&path, &Sheet::new(128, 128).bmp()),
            _ => write_whole(&path, tunes_file::write(&starter::tunes()).as_bytes()),
        };
        if let Err(e) = made {
            return self.say(e, true);
        }
        match kind {
            "map" => self.maps = Shelf::new(vec![path], Map::open),
            "sprite sheet" => self.sheets = Shelf::new(vec![path], Sheet::open),
            _ => self.banks = Shelf::new(vec![path], Bank::open),
        }
        self.code.add_static(line);
        self.say(format!("Made assets/{file}, and added a line to lib.rs that includes it."), false);
    }

    // ----------------------------------------------------------------- the cart

    fn cart_page(&mut self) {
        let ui = &mut self.ui;
        let (mut build, mut again, mut add, mut sdk, mut rust_help) = (None, false, false, false, false);
        ui.panel((4, TOP + 4, 232, FOOT - TOP - 8), PANEL);
        ui.title(10, TOP + 10, 1, TEXT, &truncate(&self.project.name, 26));
        let shown = self.project.dir.canonicalize().unwrap_or(self.project.dir.clone()).display().to_string();
        for (i, l) in wrap(&shown, 54).iter().take(2).enumerate() {
            ui.micro(10, TOP + 23 + i as i32 * 7, DIM, l);
        }

        // Rust.
        let y = TOP + 42;
        match &self.kit {
            Kit::Looking => {
                ui.text(10, y, DIM, "Looking for Rust...");
            }
            Kit::Ready(v) => {
                ui.text(10, y, GOOD, &format!("Rust {v} is ready."));
            }
            Kit::Missing => {
                ui.text(10, y, BAD, "Rust isn't installed.");
                for (i, l) in ["Get it from rustup.rs, which is free, then", "look again. Everything here but building", "works without it."].iter().enumerate() {
                    ui.text(10, y + 11 + i as i32 * 9, SOFT, l);
                }
                again = ui.button((10, y + 41, 70, 12), "LOOK AGAIN", false);
            }
            Kit::NoTarget { rustup } => {
                ui.text(10, y, ACCENT, "Rust can't build for WebAssembly yet.");
                if *rustup {
                    ui.text(10, y + 11, SOFT, "One download of about 20 MB adds that:");
                    ui.micro(10, y + 22, DIM, &format!("RUSTUP TARGET ADD {}", cargo::TARGET));
                    add = self.job.is_none() && ui.button((10, y + 31, 70, 12), "ADD IT", false);
                } else {
                    ui.text(10, y + 11, SOFT, "Rust didn't come from rustup here. The");
                    ui.text(10, y + 20, SOFT, "package for this is often called");
                    ui.text(10, y + 29, SOFT, "rust-std-wasm32-unknown-unknown.");
                    again = ui.button((10, y + 41, 70, 12), "LOOK AGAIN", false);
                }
            }
        }
        rust_help |= matches!(self.kit, Kit::Missing | Kit::NoTarget { .. });

        // Building.
        let y = if rust_help { TOP + 100 } else { TOP + 58 };
        if ui.button_tip((10, y, 70, 14), "RUN", false, "Save, build and run the cart (F5)") {
            build = Some(After::Run);
        }
        if ui.button_tip((82, y, 70, 14), "ONLY BUILD", false, "Save and build, and stay here (Ctrl+B)") {
            build = Some(After::Stop);
        }
        match (&self.built, std::fs::metadata(&self.out)) {
            (Some(Err(_)), _) => ui.text(10, y + 19, BAD, "The last build failed."),
            (_, Ok(m)) => ui.text(10, y + 19, SOFT, &format!("The cart is {}.", human_size(m.len()))),
            _ => ui.text(10, y + 19, DIM, "It hasn't been built yet."),
        };

        // Sharing.
        let y = y + 44;
        ui.text(10, y, TEXT, "Give it to others");
        ui.text(10, y + 11, SOFT, "One file that Amigo plays, in share/.");
        ui.text(10, y + 20, SOFT, "With its source inside, they can open");
        ui.text(10, y + 29, SOFT, "it here too, and change it.");
        if ui.button_tip((10, y + 42, 106, 14), "WITH ITS SOURCE", false, "Everything in src/ and assets/, and Cargo.toml, goes into the file") {
            build = Some(After::Share { source: true });
        }
        if ui.button_tip((118, y + 42, 106, 14), "ONLY THE CART", false, "Nobody can open it in the workshop") {
            build = Some(After::Share { source: false });
        }

        // The SDK.
        let y = y + 74;
        if y + 24 < FOOT {
            match self.project.own_sdk() {
                Some(true) => ui.text(10, y, DIM, "Its copy of the SDK is up to date."),
                Some(false) => {
                    ui.text(10, y, SOFT, "Its copy of the SDK isn't this console's.");
                    sdk = ui.button_tip((10, y + 11, 106, 12), "WRITE OVER IT", false, "Replaces the folder sdk/ of this cart");
                    0
                }
                None => ui.text(10, y, DIM, "It uses an SDK from elsewhere."),
            };
        }

        // What was said.
        let r = (240, TOP + 4, W - 244, FOOT - TOP - 8);
        ui.panel(r, DEEP);
        let log: &[String] = self.job.as_ref().map_or(&self.log, |j| &j.log);
        let lines: Vec<(u32, String)> = log
            .iter()
            .flat_map(|l| {
                let c = if l.starts_with("error") { BAD } else if l.starts_with("warning") { ACCENT } else { SOFT };
                // Spaces matter here, so it's cut rather than wrapped at words.
                let l: Vec<char> = l.replace('\t', "    ").chars().collect();
                if l.is_empty() { vec![(c, String::new())] } else { l.chunks(37).map(|p| (c, p.iter().collect())).collect() }
            })
            .collect();
        let rows = ((r.3 - 6) / 9) as usize;
        if ui.over(r) {
            self.log_top = self.log_top.saturating_add_signed(-ui.input.wheel as isize * 3);
        }
        if self.job.is_some() {
            self.log_top = lines.len().saturating_sub(rows);
        }
        self.log_top = ui.scrollbar(40, (r.0 + r.2 - 6, r.1 + 2, 6, r.3 - 4), self.log_top, rows, lines.len());
        if lines.is_empty() {
            ui.text(r.0 + 6, r.1 + 5, DIM, "What Rust says goes here.");
        }
        for (i, (c, l)) in lines.iter().skip(self.log_top).take(rows).enumerate() {
            ui.text(r.0 + 5, r.1 + 4 + i as i32 * 9, *c, l);
        }

        if again {
            (self.kit, self.looking) = (Kit::Looking, Some(cargo::look_later(&self.project.dir)));
        }
        if add {
            match Job::add_target() {
                Ok(j) => (self.job, self.adding) = (Some(j), true),
                Err(e) => self.say(e, true),
            }
        }
        if sdk {
            match self.project.write_sdk() {
                Ok(()) => self.say("The SDK is this console's now.", false),
                Err(e) => self.say(e, true),
            }
        }
        if let Some(a) = build {
            self.build(a);
        }
    }
}

/// The source that a cart was built from, if it is among these.
pub fn source_of<'a>(cart: &Path, all: &'a [Project]) -> Option<&'a Project> {
    let near = |p: &Project| {
        let (a, b) = (p.dir.canonicalize().unwrap_or_default(), cart.canonicalize().unwrap_or_default());
        a.components().zip(b.components()).take_while(|(a, b)| a == b).count()
    };
    all.iter().filter(|p| p.is_cart(cart)).max_by_key(|p| near(p))
}
