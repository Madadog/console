//! What the console is showing: the list of carts, a running cart, the pause
//! menu over it, or the workshop. Shared by the window and headless frontends.
//!
//! Esc in a cart opens the pause menu, with the cart frozen underneath. The list
//! can be opened over it from there; choosing the same cart resumes it, and
//! choosing another replaces it. A cart that was started from the workshop
//! goes back there instead.

use crate::browser::{Action, Browser, Shot};
use crate::cart::{Options, Runtime};
use crate::frontend::state_path;
use crate::gfx::Gfx;
use crate::input::{key, Input};
use crate::menu::{Choice, Menu};
use crate::replay::{Player, Replay};
use crate::settings::Settings;
use crate::studio::project::{self, Project};
use crate::studio::{self, Studio, Want};
use std::path::{Path, PathBuf};

pub struct Cart {
    pub rt: Runtime,
    pub path: PathBuf,
    /// The replay that is being played into it, if it is one.
    pub film: Option<Player>,
}

impl Cart {
    /// A cart started the way a replay was. `path` runs in place of its own.
    fn again(path: Option<&Path>, r: Replay) -> Cart {
        let path = path.map_or_else(|| r.cart(), Path::to_path_buf);
        Cart { rt: Runtime::again(&path, &r), path, film: Some(Player::new(r)) }
    }

    /// The file that was chosen for it: the cart, or the replay.
    fn file(&self) -> &Path {
        self.film.as_ref().map_or(&self.path, |f| &f.replay.path)
    }
}

/// What is on the screen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Front {
    Cart,
    Menu,
    List,
    Studio,
}

pub struct Shell {
    opts: Options,
    pub settings: Settings,
    /// Present when amigo was started on a folder, or since the list was asked
    /// for; carts then return to it.
    pub browser: Option<Browser>,
    pub cart: Option<Cart>,
    /// The browser is open over a paused cart.
    pub overlay: bool,
    /// The pause menu, which is open over the cart.
    pub menu: Option<Menu>,
    /// The workshop. With a cart, that is one it has started.
    pub studio: Option<Studio>,
    /// Whether Esc opens the pause menu also in a cart that was started alone.
    pub menus: bool,
    /// Whether to wait for what takes a while (runs without a window).
    pub patient: bool,
    /// How many carts were started, to notice when it's another one.
    pub launches: u32,
    /// What the menu wants of the frontend: names for `Frontend::action`.
    pub asks: Vec<&'static str>,
    pub quit: bool,
}

impl Shell {
    fn bare(opts: Options) -> Shell {
        Shell {
            opts,
            settings: Settings::default(),
            browser: None,
            cart: None,
            overlay: false,
            menu: None,
            studio: None,
            menus: false,
            patient: false,
            launches: 0,
            asks: Vec::new(),
            quit: false,
        }
    }

    /// `target` is a cart file, a folder to browse, or `None` for the current folder.
    pub fn new(target: Option<&Path>, opts: Options) -> Shell {
        let mut sh = Shell::bare(opts);
        match target {
            Some(p) if !p.is_dir() => sh.cart = Some(Cart { rt: Runtime::load(p, &opts), path: p.to_path_buf(), film: None }),
            Some(dir) => sh.browser = Some(Browser::new(dir, &opts)),
            None => {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                sh.browser = Some(Browser::new(&cwd, &opts));
            }
        }
        sh
    }

    /// Opens a source in the workshop: its folder, or a cart that has it nearby.
    pub fn editing(target: &Path, opts: Options, patient: bool) -> Result<Shell, String> {
        let mut sh = Shell { patient, ..Shell::bare(opts) };
        let (project, out) = if target.is_dir() {
            let p = Project::open(target).ok_or_else(|| format!("{}: there is no cart's source here (a Cargo.toml and src/)", target.display()))?;
            (p, None)
        } else {
            let p = nearby(target).ok_or_else(|| format!("{}: its source isn't near it. The list of carts can open what is inside of one", target.display()))?;
            (p, Some(target.to_path_buf()))
        };
        sh.open_studio(project, out, Input::default());
        Ok(sh)
    }

    /// Plays a replay, into its own cart or into this one.
    pub fn replaying(cart: Option<&Path>, r: Replay, opts: Options) -> Shell {
        Shell { cart: Some(Cart::again(cart, r)), ..Shell::bare(opts) }
    }

    pub fn front(&self) -> Front {
        if self.menu.is_some() {
            Front::Menu
        } else if self.overlay && self.browser.is_some() {
            Front::List
        } else if self.cart.is_some() {
            Front::Cart
        } else if self.studio.is_some() {
            Front::Studio
        } else {
            Front::List
        }
    }

    /// The replay that is on, and not behind the list.
    pub fn film(&self) -> Option<&Player> {
        self.cart.as_ref().filter(|_| self.front() == Front::Cart)?.film.as_ref()
    }

    /// Whether one of the console's own screens is up (alone, or over a cart).
    pub fn browsing(&self) -> bool {
        self.front() != Front::Cart
    }

    /// Whether keys are for writing, and not the console's.
    pub fn typing(&self) -> bool {
        match self.front() {
            Front::Studio => true,
            Front::List => self.browser.as_ref().is_some_and(Browser::typing),
            _ => false,
        }
    }

    pub fn gfx(&self) -> &Gfx {
        match (self.front(), &self.menu, &self.browser, &self.studio, &self.cart) {
            (Front::Menu, Some(m), ..) => &m.ui.gfx,
            (Front::List, _, Some(b), ..) => &b.ui.gfx,
            (Front::Studio, _, _, Some(s), _) => &s.ui.gfx,
            (Front::Cart, .., Some(c)) => &c.rt.console().gfx,
            _ => unreachable!("the shell has nothing to show"),
        }
    }

    pub fn input_mut(&mut self) -> &mut Input {
        match (self.front(), &mut self.menu, &mut self.browser, &mut self.studio, &mut self.cart) {
            (Front::Menu, Some(m), ..) => &mut m.ui.input,
            (Front::List, _, Some(b), ..) => &mut b.ui.input,
            (Front::Studio, _, _, Some(s), _) => &mut s.ui.input,
            (Front::Cart, .., Some(c)) => &mut c.rt.console_mut().input,
            _ => unreachable!("the shell has nothing to show"),
        }
    }

    /// The input as the next screen gets it: what is down now is no press there.
    fn handed(&mut self) -> Input {
        let mut i = self.input_mut().clone();
        (i.prev_keys, i.prev_buttons, i.prev_mouse_buttons) = (i.keys, i.buttons, i.mouse_buttons);
        i.typed.clear();
        i.wheel = 0;
        i.grab = false;
        i.cursor = true;
        i
    }

    pub fn cart_path(&self) -> Option<&Path> {
        self.cart.as_ref().map(|c| c.path.as_path())
    }

    /// Window title for what is on screen.
    pub fn title(&self) -> String {
        match &self.cart {
            _ if self.front() == Front::Studio => format!("Amigo — making {}", self.studio.as_ref().map_or("", |s| &s.project.name)),
            Some(c) if !self.overlay => format!("Amigo — {}", c.file().file_stem().unwrap_or_default().to_string_lossy()),
            _ => "Amigo — carts".into(),
        }
    }

    pub fn error(&self) -> Option<&String> {
        self.cart.as_ref().and_then(|c| c.rt.error.as_ref())
    }

    pub fn fuel_used(&self) -> u64 {
        self.cart.as_ref().map_or(0, |c| c.rt.fuel_used())
    }

    /// Seconds the cart has spent in `update` and in `draw`.
    pub fn spent(&self) -> [f64; 2] {
        self.cart.as_ref().map_or([0.0; 2], |c| c.rt.spent)
    }

    /// Fuel the cart has burnt in `update` and in `draw`.
    pub fn burnt(&self) -> [u64; 2] {
        self.cart.as_ref().map_or([0; 2], |c| c.rt.burnt)
    }

    /// Sound rendered since the last call (interleaved stereo, 48 kHz).
    pub fn take_audio(&mut self) -> Vec<f32> {
        match (self.front(), &mut self.studio, &mut self.cart) {
            (Front::Studio, Some(s), _) => s.chip.take(),
            (_, _, Some(c)) => c.rt.console_mut().audio.take(),
            _ => Vec::new(),
        }
    }

    /// Run one frame of whatever is on screen. Input must already be sampled.
    pub fn frame(&mut self) {
        match self.front() {
            Front::Cart => self.cart_frame(),
            Front::Menu => self.menu_frame(),
            Front::List => self.list_frame(),
            Front::Studio => {
                let Some(s) = &mut self.studio else { return };
                match s.frame() {
                    Want::Nothing => {}
                    Want::Leave => self.leave_studio(),
                    Want::Run(cart) => self.try_out(cart),
                }
            }
        }
    }

    fn cart_frame(&mut self) {
        let Some(c) = &mut self.cart else { return };
        let esc = c.rt.console().input.keyp(key::ESCAPE as u32);
        // Esc first takes a grabbed pointer back; the cart sees the key
        // and that it lost the grab. Only a second Esc opens the menu.
        let input = &mut c.rt.console_mut().input;
        let back = esc && !std::mem::take(&mut input.grab);
        let ended = c.rt.console().quit && c.film.is_none();
        if self.studio.is_some() {
            if back || ended {
                return self.back_to_studio();
            }
            // It may be building the next version of this cart.
            let s = self.studio.as_mut().unwrap();
            let building = s.building();
            match s.work() {
                Want::Run(cart) => return self.try_out(cart),
                _ if building && !s.building() => return self.back_to_studio(),
                _ => {}
            }
        } else if self.browser.is_some() && ended {
            return self.close_cart();
        } else if back && (self.menus || self.browser.is_some()) {
            if c.film.is_some() {
                self.open_overlay();
            } else {
                self.open_menu();
            }
            return;
        }
        let Some(c) = &mut self.cart else { return };
        if let Some(f) = &mut c.film {
            f.step(&mut c.rt);
            return;
        }
        c.rt.frame();
        if c.rt.console().quit && self.browser.is_none() && self.studio.is_none() {
            self.quit = true;
        }
        if let (Some(e), Some(s)) = (c.rt.error.clone(), &mut self.studio) {
            // A panic says where it was before it halts the cart.
            let log: Vec<&str> = c.rt.console().log.iter().map(String::as_str).collect();
            let said = log.iter().rposition(|l| l.starts_with("panic: ")).map_or(String::new(), |i| log[i..].join("\n"));
            s.halted(if said.is_empty() { &e } else { said.trim_start_matches("panic: ") });
            self.back_to_studio();
        }
    }

    fn menu_frame(&mut self) {
        let (Some(m), Some(c)) = (&mut self.menu, &self.cart) else { return };
        let Some(choice) = m.frame(&mut self.settings, |n| state_path(&c.path, n).exists()) else { return };
        match choice {
            Choice::Resume => self.resume(),
            Choice::Restart => {
                self.resume();
                self.restart();
            }
            Choice::Save => self.asks.push("save"),
            Choice::Load => {
                self.asks.push("load");
                if state_path(&c.path, self.settings.slot).exists() {
                    self.resume();
                }
            }
            Choice::Setting(_) => {}
            Choice::Edit => {
                let path = c.path.clone();
                match self.source(&path) {
                    Some(p) => {
                        let input = self.handed();
                        self.open_studio(p, Some(path), input);
                    }
                    None => {
                        self.open_list();
                        if let Some(b) = &mut self.browser {
                            b.ask_source(&path);
                        }
                    }
                }
            }
            Choice::List => self.open_list(),
            Choice::Quit => self.quit = true,
        }
    }

    fn list_frame(&mut self) {
        let Some(b) = &mut self.browser else { return };
        b.running = self.cart.as_ref().map(|c| c.file().to_path_buf());
        match b.frame(&mut self.settings) {
            Action::None => {}
            Action::Quit => self.quit = true,
            Action::Resume => self.resume(),
            Action::Launch(path) if self.cart.as_ref().is_some_and(|c| c.file() == path) => self.resume(),
            Action::Edit(project, out) => {
                let input = self.handed();
                self.open_studio(project, out, input);
            }
            Action::Launch(path) => {
                if path.extension().is_some_and(|x| x == "replay") {
                    match Replay::open(&path) {
                        Ok(r) => self.cart = Some(Cart::again(None, r)),
                        Err(e) => return b.say(e),
                    }
                } else {
                    self.start(path);
                }
                self.overlay = false;
                if let Some(b) = &mut self.browser {
                    b.backdrop = None;
                }
            }
        }
    }

    /// Starts a cart in place of what is on the screen.
    fn start(&mut self, path: PathBuf) {
        let input = self.handed();
        let opts = Options { record: self.opts.record && self.settings.record, ..self.opts };
        let mut rt = Runtime::load(&path, &opts);
        // Keys held while launching must not count as fresh presses in the
        // cart. Whether it shows the pointer or grabs it is what it said.
        let i = &mut rt.console_mut().input;
        *i = Input { grab: i.grab, cursor: i.cursor, ..input };
        self.settings.played(&path);
        self.cart = Some(Cart { rt, path, film: None });
        self.launches += 1;
    }

    /// The source of a cart, if it is around.
    fn source(&self, cart: &Path) -> Option<Project> {
        self.browser.as_ref().and_then(|b| b.source(cart).cloned()).or_else(|| nearby(cart))
    }

    fn open_studio(&mut self, project: Project, out: Option<PathBuf>, input: Input) {
        let mut s = Studio::open(project, out);
        s.patient = self.patient;
        s.ui.input = input;
        (self.cart, self.menu, self.overlay) = (None, None, false);
        if let Some(b) = &mut self.browser {
            b.backdrop = None;
        }
        self.studio = Some(s);
    }

    /// Runs what the workshop has built.
    fn try_out(&mut self, cart: PathBuf) {
        self.start(cart);
    }

    fn back_to_studio(&mut self) {
        let input = self.handed();
        self.cart = None;
        if let Some(s) = &mut self.studio {
            s.ui.input = input;
        }
    }

    fn leave_studio(&mut self) {
        let input = self.handed();
        let Some(s) = self.studio.take() else { return };
        let dir = s.project.dir.clone();
        drop(s); // writes what there is to write
        match &mut self.browser {
            Some(b) => b.rescan(),
            None => self.browser = Some(Browser::new(dir.parent().filter(|p| !p.as_os_str().is_empty()).unwrap_or(Path::new(".")), &self.opts)),
        }
        if let Some(b) = &mut self.browser {
            b.ui.input = input;
            b.select_project(&dir);
        }
    }

    /// Opens the pause menu over the running cart, which stops until resumed.
    pub fn open_menu(&mut self) {
        let input = self.handed();
        let Some(c) = &mut self.cart else { return };
        c.rt.console_mut().input.grab = false;
        let shot = Shot::of(&c.rt.console().gfx, None);
        let (path, name) = (c.path.clone(), c.path.file_stem().unwrap_or_default().to_string_lossy().into_owned());
        let edit = self.source(&path).is_some() || std::fs::read(&path).is_ok_and(|b| project::has_source(&b));
        self.menu = Some(Menu::new(&name, shot, input, edit, self.settings.can_fill));
    }

    /// Opens the list over a cart or a replay, even if there was none before.
    pub fn open_list(&mut self) {
        if let (None, Some(c)) = (&self.browser, &self.cart) {
            // The folder that has the cart in it, and `replays`.
            let dir = c.file().parent().map(|p| p.parent().filter(|_| p.ends_with("replays")).unwrap_or(p));
            let dir = dir.filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
            self.browser = Some(Browser::new(dir, &self.opts));
        }
        self.open_overlay();
    }

    /// Open the browser over the running cart, which stops until resumed.
    pub fn open_overlay(&mut self) {
        let input = self.handed();
        let (Some(c), Some(b)) = (&mut self.cart, &mut self.browser) else { return };
        c.rt.console_mut().input.grab = false;
        b.ui.input = input;
        b.running = Some(c.file().to_path_buf());
        b.backdrop = Some(Shot::of(&c.rt.console().gfx, None));
        b.select_path(c.file());
        self.overlay = true;
        self.menu = None;
    }

    /// Close the menu or the list and carry on with the cart.
    pub fn resume(&mut self) {
        // The cart sees the keys as they are now, so the Esc that closed the
        // menu isn't a fresh press in the cart.
        let input = self.handed();
        let Some(c) = &mut self.cart else { return };
        let i = &mut c.rt.console_mut().input;
        *i = Input { cursor: i.cursor, ..input };
        if let Some(b) = &mut self.browser {
            b.backdrop = None;
        }
        self.overlay = false;
        self.menu = None;
    }

    fn close_cart(&mut self) {
        let input = self.handed();
        self.cart = None;
        if let Some(b) = &mut self.browser {
            b.ui.input = input;
            b.backdrop = None;
        }
        self.overlay = false;
    }

    /// Whether the running cart holds the pointer.
    pub fn grabbed(&self) -> bool {
        self.front() == Front::Cart && self.cart.as_ref().is_some_and(|c| c.rt.console().input.grab)
    }

    /// Take the pointer back from the cart (the window lost it).
    pub fn release_grab(&mut self) {
        if let Some(c) = &mut self.cart {
            c.rt.console_mut().input.grab = false;
        }
    }

    /// F5: build and run what the workshop has, restart the cart, or rescan the
    /// list's folder. Says which it was.
    pub fn reload(&mut self) -> &'static str {
        if let Some(s) = &mut self.studio {
            s.run();
            return "";
        }
        if self.front() == Front::List {
            if let Some(b) = &mut self.browser {
                b.rescan();
            }
            return "RESCANNED";
        }
        if self.menu.is_some() {
            self.resume();
        }
        self.restart();
        "RELOADED"
    }

    /// Starts the cart again, from its file.
    pub fn restart(&mut self) {
        let Some(c) = &mut self.cart else { return };
        let mut input = c.rt.console().input.clone();
        input.grab = false;
        input.cursor = true;
        let opts = Options { record: self.opts.record && self.settings.record, ..self.opts };
        c.rt = Runtime::load(&c.path, &opts);
        c.rt.console_mut().input = input;
    }
}

/// The source of a cart that was opened by itself: in its own folder, or in the
/// one around the `target` that it was built into.
fn nearby(cart: &Path) -> Option<Project> {
    let cart = cart.canonicalize().ok()?;
    let around = cart.ancestors().skip(1).take(6);
    let dirs = around.enumerate().filter(|(i, d)| *i == 0 || d.join("Cargo.toml").exists());
    dirs.map(|(_, d)| project::scan(d)).find_map(|all| studio::source_of(&cart, &all).cloned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{BTN_A, BTN_DOWN, BTN_RIGHT, BTN_UP};

    /// One frame with `key` (a keyboard key) or `btn` (a button) held.
    fn step(sh: &mut Shell, key: Option<u32>, btn: Option<u32>) {
        let i = sh.input_mut();
        i.begin_frame();
        i.keys = [false; 256];
        i.buttons = 0;
        if let Some(k) = key {
            i.keys[k as usize] = true;
        }
        if let Some(b) = btn {
            i.buttons = 1 << b;
        }
        sh.frame();
    }

    fn tap(sh: &mut Shell, key: Option<u32>, btn: Option<u32>) {
        step(sh, key, btn);
        step(sh, None, None);
    }

    fn frame_no(sh: &Shell) -> u64 {
        sh.cart.as_ref().unwrap().rt.console().frame as u64
    }

    #[test]
    fn overlay_pauses_resumes_and_switches() {
        let dir = std::env::temp_dir().join(format!("amigo-shell-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a_one.wat"), dir.join("b_two.wat"));
        std::fs::write(&a, crate::cart::tests::STATEFUL).unwrap();
        std::fs::write(&b, crate::cart::tests::STATEFUL.replace("1023", "511")).unwrap();
        let opts = Options { seed: 1, fuel: 10_000_000, persist: false, record: false };
        let mut sh = Shell::new(Some(&dir), opts);
        sh.browser.as_mut().unwrap().wait_for_previews();

        // Launch the first cart and let it run.
        tap(&mut sh, None, Some(BTN_A));
        assert_eq!(sh.cart_path(), Some(a.as_path()));
        assert!(!sh.browsing());
        for _ in 0..10 {
            step(&mut sh, None, None);
        }
        let ran = frame_no(&sh);
        assert!(ran >= 10);

        // Esc opens the menu over it; the cart stops.
        tap(&mut sh, Some(key::ESCAPE as u32), None);
        assert_eq!(sh.front(), Front::Menu);
        for _ in 0..10 {
            step(&mut sh, None, None);
        }
        assert_eq!(frame_no(&sh), ran, "the cart is frozen under the menu");

        // Esc again resumes the same run, without the Esc reaching the cart.
        step(&mut sh, Some(key::ESCAPE as u32), None);
        assert_eq!(sh.front(), Front::Cart);
        assert!(!sh.cart.as_ref().unwrap().rt.console().input.keyp(key::ESCAPE as u32));
        step(&mut sh, None, None);
        assert_eq!(frame_no(&sh), ran + 1, "resumed where it stopped");

        // From there it's two up to the list. Choosing the paused cart there
        // resumes it too.
        let list = |sh: &mut Shell| {
            tap(sh, Some(key::ESCAPE as u32), None);
            tap(sh, None, Some(BTN_UP));
            tap(sh, None, Some(BTN_UP));
            tap(sh, None, Some(BTN_A));
            assert!(sh.front() == Front::List && sh.overlay);
            assert!(sh.browser.as_ref().unwrap().backdrop.is_some());
        };
        list(&mut sh);
        tap(&mut sh, None, Some(BTN_A));
        assert!(!sh.overlay);
        assert_eq!(frame_no(&sh), ran + 2, "only the frame after resuming ran");

        // Choosing another cart replaces it.
        list(&mut sh);
        tap(&mut sh, None, Some(BTN_RIGHT));
        tap(&mut sh, None, Some(BTN_A));
        assert!(!sh.overlay);
        assert_eq!(sh.cart_path(), Some(b.as_path()));
        assert!(frame_no(&sh) <= 1, "a fresh start");
        assert!(sh.browser.as_ref().unwrap().backdrop.is_none());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn the_workshop_is_entered_and_left() {
        let dir = std::env::temp_dir().join(format!("amigo-shell-w-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        let p = project::create(&dir, "one", &project::TEMPLATES[1]).unwrap();
        // In place of what a build would have made.
        std::fs::write(p.dir.join("one.wat"), crate::cart::tests::STATEFUL).unwrap();
        let opts = Options { seed: 1, fuel: 10_000_000, persist: false, record: false };
        let mut sh = Shell::new(Some(&dir), opts);
        sh.browser.as_mut().unwrap().wait_for_previews();

        // From the list, with E, which isn't written into the code.
        tap(&mut sh, Some(b'E' as u32), None);
        assert_eq!(sh.front(), Front::Studio);
        assert!(!sh.studio.as_ref().unwrap().dirty());
        // What is written there is saved on the way out.
        sh.input_mut().begin_frame();
        sh.input_mut().typed = "// Hi".chars().collect();
        sh.frame();
        assert!(sh.studio.as_ref().unwrap().dirty());
        // Esc first closes the suggestions, if there are any.
        for _ in 0..2 {
            if sh.front() == Front::Studio {
                tap(&mut sh, Some(key::ESCAPE as u32), None);
            }
        }
        assert_eq!(sh.front(), Front::List);
        assert!(std::fs::read_to_string(p.dir.join("src/lib.rs")).unwrap().starts_with("// Hi//!"));

        // From the pause menu: three up from the top.
        let b = sh.browser.as_mut().unwrap();
        b.wait_for_previews();
        b.page = crate::browser::CARTS;
        tap(&mut sh, None, Some(BTN_A));
        assert_eq!(sh.front(), Front::Cart);
        tap(&mut sh, Some(key::ESCAPE as u32), None);
        (0..3).for_each(|_| tap(&mut sh, None, Some(BTN_UP)));
        tap(&mut sh, None, Some(BTN_A));
        assert_eq!((sh.front(), sh.cart.is_some()), (Front::Studio, false));

        // Esc in a cart that it has started comes back to it, and so does a crash.
        sh.try_out(p.dir.join("one.wat"));
        step(&mut sh, None, None);
        assert_eq!(sh.front(), Front::Cart);
        tap(&mut sh, Some(key::ESCAPE as u32), None);
        assert_eq!(sh.front(), Front::Studio);
        let bad = p.dir.join("bad.wat");
        std::fs::write(&bad, r#"(module (func (export "update") unreachable))"#).unwrap();
        sh.try_out(bad);
        step(&mut sh, None, None);
        assert_eq!(sh.front(), Front::Studio);
        drop(sh);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn replays_are_found_watched_and_left() {
        let dir = std::env::temp_dir().join(format!("amigo-shell-r-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a_one.wat"), dir.join("b_two.wat"));
        std::fs::write(&a, crate::cart::tests::STATEFUL).unwrap();
        std::fs::write(&b, crate::cart::tests::STATEFUL.replace("1023", "511")).unwrap();
        let opts = Options { seed: 1, fuel: 10_000_000, persist: false, record: true };
        for (cart, frames) in [(&a, 400), (&b, 301), (&b, 420)] {
            let mut rt = Runtime::load(cart, &opts);
            (0..frames).for_each(|_| rt.frame());
        }
        let mut sh = Shell::new(Some(&dir), Options { record: false, ..opts });
        sh.browser.as_mut().unwrap().wait_for_previews();
        let on = |sh: &Shell| {
            let b = sh.browser.as_ref().unwrap();
            let p = &b.pages[b.page];
            p.entries[p.sel].name.clone()
        };

        // R on a cart goes to its newest replay, and back.
        tap(&mut sh, None, Some(BTN_RIGHT));
        assert_eq!(on(&sh), "b_two");
        tap(&mut sh, Some(b'R' as u32), None);
        assert_eq!(on(&sh), "b_two-2");
        let names: Vec<_> = sh.browser.as_ref().unwrap().pages[1].entries.iter().map(|e| e.name.as_str()).collect();
        assert_eq!(names, ["b_two-2", "b_two-1", "a_one-1"]);
        tap(&mut sh, Some(b'R' as u32), None);
        assert_eq!(on(&sh), "b_two");
        tap(&mut sh, Some(b'R' as u32), None);

        // It plays as it was recorded, whatever is pressed, and stops there.
        tap(&mut sh, None, Some(BTN_A));
        assert!(sh.film().is_some() && sh.title().contains("b_two-2"));
        for _ in 0..500 {
            step(&mut sh, None, Some(BTN_DOWN));
        }
        let film = sh.film().unwrap();
        assert_eq!((film.frame, film.over(), film.strayed), (420, true, None));

        // Esc leaves it for the list, with the highlight on it.
        tap(&mut sh, Some(key::ESCAPE as u32), None);
        assert!(sh.overlay && sh.film().is_none());
        assert_eq!(on(&sh), "b_two-2");
        tap(&mut sh, None, Some(BTN_DOWN));
        tap(&mut sh, None, Some(BTN_A));
        assert!(sh.title().contains("b_two-1"));
        assert!(!dir.join("replays/b_two-3.replay").exists(), "watching isn't recorded");
        std::fs::remove_dir_all(&dir).ok();
    }
}
