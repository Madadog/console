//! What the console is showing: the cart browser or a running cart.
//! Shared by the window and headless frontends.

use crate::browser::{Action, Browser};
use crate::cart::{Options, Runtime};
use crate::gfx::Gfx;
use crate::input::{key, Input};
use std::path::{Path, PathBuf};

pub struct Cart {
    pub rt: Runtime,
    pub path: PathBuf,
}

pub struct Shell {
    opts: Options,
    /// Present when lumen was started on a folder; carts then return to it.
    pub browser: Option<Browser>,
    pub cart: Option<Cart>,
    pub quit: bool,
}

impl Shell {
    /// `target` is a cart file, a folder to browse, or `None` for the current folder.
    pub fn new(target: Option<&Path>, opts: Options) -> Shell {
        let mut sh = Shell { opts, browser: None, cart: None, quit: false };
        match target {
            Some(p) if !p.is_dir() => sh.cart = Some(Cart { rt: Runtime::load(p, &opts), path: p.to_path_buf() }),
            Some(dir) => sh.browser = Some(Browser::new(dir, &opts)),
            None => {
                let cwd = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
                sh.browser = Some(Browser::new(&cwd, &opts));
            }
        }
        sh
    }

    pub fn gfx(&self) -> &Gfx {
        match (&self.cart, &self.browser) {
            (Some(c), _) => &c.rt.console().gfx,
            (None, Some(b)) => &b.gfx,
            (None, None) => unreachable!("shell has neither a cart nor a browser"),
        }
    }

    pub fn input_mut(&mut self) -> &mut Input {
        match (&mut self.cart, &mut self.browser) {
            (Some(c), _) => &mut c.rt.console_mut().input,
            (None, Some(b)) => &mut b.input,
            (None, None) => unreachable!("shell has neither a cart nor a browser"),
        }
    }

    pub fn cart_path(&self) -> Option<&Path> {
        self.cart.as_ref().map(|c| c.path.as_path())
    }

    /// Window title for what is on screen.
    pub fn title(&self) -> String {
        match &self.cart {
            Some(c) => format!("Lumen — {}", c.path.file_stem().unwrap_or_default().to_string_lossy()),
            None => "Lumen — carts".into(),
        }
    }

    pub fn error(&self) -> Option<&String> {
        self.cart.as_ref().and_then(|c| c.rt.error.as_ref())
    }

    pub fn fuel_used(&self) -> u64 {
        self.cart.as_ref().map_or(0, |c| c.rt.fuel_used())
    }

    /// Sound rendered since the last call (interleaved stereo, 48 kHz).
    pub fn take_audio(&mut self) -> Vec<f32> {
        self.cart.as_mut().map_or_else(Vec::new, |c| c.rt.console_mut().audio.take())
    }

    /// Run one frame of whatever is on screen. Input must already be sampled.
    pub fn frame(&mut self) {
        if let Some(c) = &mut self.cart {
            let esc = c.rt.console().input.keyp(key::ESCAPE as u32);
            // Esc first takes a grabbed pointer back; the cart sees the key
            // and that it lost the grab. Only a second Esc leaves the cart.
            let input = &mut c.rt.console_mut().input;
            let back = esc && !std::mem::take(&mut input.grab);
            if self.browser.is_some() && (back || c.rt.console().quit) {
                self.close_cart();
                return;
            }
            c.rt.frame();
            if c.rt.console().quit && self.browser.is_none() {
                self.quit = true;
            }
            return;
        }
        let Some(b) = &mut self.browser else { return };
        match b.frame() {
            Action::None => {}
            Action::Quit => self.quit = true,
            Action::Launch(path) => {
                let mut rt = Runtime::load(&path, &self.opts);
                // Keys held while launching must not count as fresh presses in the cart.
                rt.console_mut().input = b.input.clone();
                self.cart = Some(Cart { rt, path });
            }
        }
    }

    fn close_cart(&mut self) {
        if let (Some(c), Some(b)) = (self.cart.take(), &mut self.browser) {
            b.input = c.rt.console().input.clone();
            b.input.grab = false;
            b.input.cursor = true;
        }
    }

    /// Whether the running cart holds the pointer.
    pub fn grabbed(&self) -> bool {
        self.cart.as_ref().is_some_and(|c| c.rt.console().input.grab)
    }

    /// Take the pointer back from the cart (the window lost it).
    pub fn release_grab(&mut self) {
        if let Some(c) = &mut self.cart {
            c.rt.console_mut().input.grab = false;
        }
    }

    /// F5: restart the cart, or rescan the browser's folder.
    pub fn reload(&mut self) {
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
