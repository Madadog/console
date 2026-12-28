//! What the console is showing: the cart browser or a running cart.
//! Shared by the window and headless frontends.
//!
//! Esc in a cart opens the browser as an overlay on top of it, with the cart
//! frozen underneath. Esc again (or choosing the same cart) resumes it;
//! choosing another cart replaces it.

use crate::browser::{Action, Browser};
use crate::cart::{Options, Runtime};
use crate::gfx::Gfx;
use crate::input::{key, Input};
use crate::replay::{Player, Replay};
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

pub struct Shell {
    opts: Options,
    /// Present when amigo was started on a folder; carts then return to it.
    pub browser: Option<Browser>,
    pub cart: Option<Cart>,
    /// The browser is open over a paused cart.
    pub overlay: bool,
    pub quit: bool,
}

impl Shell {
    /// `target` is a cart file, a folder to browse, or `None` for the current folder.
    pub fn new(target: Option<&Path>, opts: Options) -> Shell {
        let mut sh = Shell { opts, browser: None, cart: None, overlay: false, quit: false };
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

    /// Plays a replay, into its own cart or into this one.
    pub fn replaying(cart: Option<&Path>, r: Replay, opts: Options) -> Shell {
        Shell { opts, browser: None, cart: Some(Cart::again(cart, r)), overlay: false, quit: false }
    }

    /// The replay that is on, and not behind the list.
    pub fn film(&self) -> Option<&Player> {
        self.cart.as_ref().filter(|_| !self.overlay)?.film.as_ref()
    }

    /// Whether the browser is what's on screen (alone, or over a cart).
    pub fn browsing(&self) -> bool {
        self.cart.is_none() || self.overlay
    }

    pub fn gfx(&self) -> &Gfx {
        if let (true, Some(b)) = (self.overlay, &self.browser) {
            return &b.gfx;
        }
        match (&self.cart, &self.browser) {
            (Some(c), _) => &c.rt.console().gfx,
            (None, Some(b)) => &b.gfx,
            (None, None) => unreachable!("shell has neither a cart nor a browser"),
        }
    }

    pub fn input_mut(&mut self) -> &mut Input {
        if self.overlay || self.cart.is_none() {
            if let Some(b) = &mut self.browser {
                return &mut b.input;
            }
        }
        match &mut self.cart {
            Some(c) => &mut c.rt.console_mut().input,
            None => unreachable!("shell has neither a cart nor a browser"),
        }
    }

    pub fn cart_path(&self) -> Option<&Path> {
        self.cart.as_ref().map(|c| c.path.as_path())
    }

    /// Window title for what is on screen.
    pub fn title(&self) -> String {
        match &self.cart {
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
        self.cart.as_mut().map_or_else(Vec::new, |c| c.rt.console_mut().audio.take())
    }

    /// Run one frame of whatever is on screen. Input must already be sampled.
    pub fn frame(&mut self) {
        if let (Some(c), false) = (&mut self.cart, self.overlay) {
            let esc = c.rt.console().input.keyp(key::ESCAPE as u32);
            // Esc first takes a grabbed pointer back; the cart sees the key
            // and that it lost the grab. Only a second Esc opens the browser.
            let input = &mut c.rt.console_mut().input;
            let back = esc && !std::mem::take(&mut input.grab);
            if self.browser.is_some() && c.rt.console().quit && c.film.is_none() {
                self.close_cart();
                return;
            }
            if self.browser.is_some() && back {
                self.open_overlay();
                return;
            }
            if let Some(f) = &mut c.film {
                f.step(&mut c.rt);
                return;
            }
            c.rt.frame();
            if c.rt.console().quit && self.browser.is_none() {
                self.quit = true;
            }
            return;
        }
        let Some(b) = &mut self.browser else { return };
        b.running = self.cart.as_ref().map(|c| c.file().to_path_buf());
        match b.frame() {
            Action::None => {}
            Action::Quit => self.quit = true,
            Action::Resume => self.resume(),
            Action::Launch(path) if self.cart.as_ref().is_some_and(|c| c.file() == path) => self.resume(),
            Action::Launch(path) => {
                self.cart = Some(if path.extension().is_some_and(|x| x == "replay") {
                    match Replay::open(&path) {
                        Ok(r) => Cart::again(None, r),
                        Err(e) => return b.say(e),
                    }
                } else {
                    let mut rt = Runtime::load(&path, &self.opts);
                    // Keys held while launching must not count as fresh presses in the cart.
                    rt.console_mut().input = b.input.clone();
                    Cart { rt, path, film: None }
                });
                self.overlay = false;
                b.backdrop = None;
            }
        }
    }

    /// Opens the list over a replay, even if there was none before.
    pub fn open_list(&mut self) {
        if let (None, Some(f)) = (&self.browser, self.film()) {
            // The folder that has the cart in it, and `replays`.
            let dir = f.replay.path.parent().map(|p| p.parent().filter(|_| p.ends_with("replays")).unwrap_or(p));
            let dir = dir.filter(|d| !d.as_os_str().is_empty()).unwrap_or(Path::new("."));
            self.browser = Some(Browser::new(dir, &self.opts));
        }
        self.open_overlay();
    }

    /// Open the browser over the running cart, which stops until resumed.
    pub fn open_overlay(&mut self) {
        let (Some(c), Some(b)) = (&mut self.cart, &mut self.browser) else { return };
        let input = &mut c.rt.console_mut().input;
        input.grab = false;
        b.input = input.clone();
        b.input.cursor = true;
        b.running = Some(c.file().to_path_buf());
        b.backdrop = Some(crate::browser::Shot::of(&c.rt.console().gfx, None));
        b.select_path(c.file());
        self.overlay = true;
    }

    /// Close the overlay and carry on with the cart.
    pub fn resume(&mut self) {
        let (Some(c), Some(b)) = (&mut self.cart, &mut self.browser) else { return };
        // The cart sees the keys as they are now, so the Esc that closed the
        // overlay isn't a fresh press in the cart.
        let input = &mut c.rt.console_mut().input;
        let cursor = input.cursor;
        *input = b.input.clone();
        input.cursor = cursor;
        input.grab = false;
        input.prev_keys = input.keys;
        input.prev_buttons = input.buttons;
        input.prev_mouse_buttons = input.mouse_buttons;
        b.backdrop = None;
        self.overlay = false;
    }

    fn close_cart(&mut self) {
        if let (Some(c), Some(b)) = (self.cart.take(), &mut self.browser) {
            b.input = c.rt.console().input.clone();
            b.input.grab = false;
            b.input.cursor = true;
            b.backdrop = None;
        }
        self.overlay = false;
    }

    /// Whether the running cart holds the pointer.
    pub fn grabbed(&self) -> bool {
        !self.overlay && self.cart.as_ref().is_some_and(|c| c.rt.console().input.grab)
    }

    /// Take the pointer back from the cart (the window lost it).
    pub fn release_grab(&mut self) {
        if let Some(c) = &mut self.cart {
            c.rt.console_mut().input.grab = false;
        }
    }

    /// F5: restart the cart, or rescan the browser's folder.
    pub fn reload(&mut self) {
        if self.overlay {
            if let Some(b) = &mut self.browser {
                b.rescan();
            }
            return;
        }
        if let Some(c) = &mut self.cart {
            let mut input = c.rt.console().input.clone();
            input.grab = false;
            input.cursor = true;
            c.rt = Runtime::load(&c.path, &self.opts);
            c.rt.console_mut().input = input;
        } else if let Some(b) = &mut self.browser {
            b.rescan();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::{BTN_A, BTN_DOWN};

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

        // Esc opens the browser over it; the cart stops.
        tap(&mut sh, Some(key::ESCAPE as u32), None);
        assert!(sh.browsing() && sh.overlay);
        assert!(sh.browser.as_ref().unwrap().backdrop.is_some());
        for _ in 0..10 {
            step(&mut sh, None, None);
        }
        assert_eq!(frame_no(&sh), ran, "the cart is frozen under the overlay");

        // Esc again resumes the same run, without the Esc reaching the cart.
        step(&mut sh, Some(key::ESCAPE as u32), None);
        assert!(!sh.overlay);
        assert!(!sh.cart.as_ref().unwrap().rt.console().input.keyp(key::ESCAPE as u32));
        step(&mut sh, None, None);
        assert_eq!(frame_no(&sh), ran + 1, "resumed where it stopped");
        assert!(!sh.overlay);

        // Choosing the paused cart resumes it too.
        tap(&mut sh, Some(key::ESCAPE as u32), None);
        tap(&mut sh, None, Some(BTN_A));
        assert!(!sh.overlay);
        assert_eq!(frame_no(&sh), ran + 2, "only the frame after resuming ran");

        // Choosing another cart replaces it.
        tap(&mut sh, Some(key::ESCAPE as u32), None);
        tap(&mut sh, None, Some(BTN_DOWN));
        tap(&mut sh, None, Some(BTN_A));
        assert!(!sh.overlay);
        assert_eq!(sh.cart_path(), Some(b.as_path()));
        assert!(frame_no(&sh) <= 1, "a fresh start");
        assert!(sh.browser.as_ref().unwrap().backdrop.is_none());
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
        tap(&mut sh, None, Some(BTN_DOWN));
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
