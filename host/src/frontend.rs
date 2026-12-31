//! Everything a windowed run does that doesn't depend on the window library:
//! frame pacing, hotkeys, pause / frame step / fast forward, save-state
//! slots, shader choice, hot reload, screenshots, the on-screen display and
//! audio output. A backend feeds it [`HostInput`] and presents [`Frontend::screen`].

use crate::cart::Options;
use crate::font;
use crate::input::{self, key};
use crate::post::{self, Shader};
use crate::replay::{clock, Replay};
use crate::settings::Settings;
use crate::shell::{Front, Shell};
use crate::watch::{Deck, Wish, SLICE};
use crate::Args;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

/// Fast-forward speed while the key is held.
pub const FF_SPEED: f64 = 4.0;
pub const SLOTS: u8 = 4;

/// Raw input from the backend, already translated to Amigo key codes.
#[derive(Clone)]
pub struct HostInput {
    pub keys: [bool; 256],
    /// Buttons held on gamepads: `1 << BTN_...`, and `1 << PAD_MENU`.
    pub pad: u32,
    /// Pointer position in window pixels, if it is over the window.
    pub mouse: Option<(f32, f32)>,
    pub mouse_buttons: u32,
    /// Wheel clicks since the last tick (positive = away from the user).
    pub wheel: i32,
    /// Letters typed since the last tick. The backend clears them after each.
    pub typed: Vec<char>,
    /// Drawable size of the window, in the same pixels as `mouse`.
    pub window: (f32, f32),
    /// Pointer motion since the last tick, in window pixels (raw device
    /// motion while the pointer is grabbed). The backend clears it after each tick.
    pub motion: (f32, f32),
}

impl Default for HostInput {
    fn default() -> Self {
        HostInput { keys: [false; 256], pad: 0, mouse: None, mouse_buttons: 0, wheel: 0, typed: Vec::new(), window: (1.0, 1.0), motion: (0.0, 0.0) }
    }
}

/// What a backend can do, for the parts of the frontend that care.
pub struct Caps {
    pub name: &'static str,
    pub shaders: &'static [Shader],
    pub default_shader: Shader,
    pub fullscreen: bool,
}

/// Keys the host keeps for itself; carts never see them.
fn host_key(k: usize) -> bool {
    (key::f(5) as usize..=key::f(12) as usize).contains(&k) || k == key::PAUSE as usize || k == key::BACKQUOTE as usize
}

/// The keys while a replay is watched, with a gamepad's buttons among them.
fn deck_keys(keys: &[bool; 256], pad: u32) -> [bool; 256] {
    let mut keys = *keys;
    for (bit, k) in [
        (input::BTN_LEFT, key::LEFT),
        (input::BTN_RIGHT, key::RIGHT),
        (input::BTN_UP, key::UP),
        (input::BTN_DOWN, key::DOWN),
        (input::BTN_A, key::SPACE),
        (input::BTN_B, key::ESCAPE),
        (input::BTN_START, key::ENTER),
        (input::PAD_MENU, key::ESCAPE),
    ] {
        keys[k as usize] |= pad & 1 << bit != 0;
    }
    keys
}

pub struct Frontend {
    pub shell: Shell,
    caps: Caps,
    watch: bool,
    shot_scale: u32,
    /// The console screen plus overlays, 0x00RRGGBB, `screen_w` x `screen_h`.
    pub screen: Vec<u32>,
    pub screen_w: usize,
    pub screen_h: usize,
    /// Letters that no frame has had yet.
    typed: Vec<char>,
    pub quit: bool,
    paused: bool,
    step: bool,
    fast: bool,
    osd: Option<(String, Instant)>,
    perf: bool,
    prev_keys: [bool; 256],
    prev_pad: u32,
    /// Console frames owed to real time.
    due: f64,
    last: Option<Instant>,
    /// The cart whose file is watched, as it was, and which start of one it was.
    watched: Option<(PathBuf, Option<SystemTime>, u32)>,
    watch_check: Instant,
    meter: (Instant, u32, f32),
    cart_ms: f32,
    /// The grab was active last tick (to announce how to release it).
    grab_hinted: bool,
    /// The time line of the replay that is on.
    deck: Option<Deck>,
    /// Where the pointer was, to notice when it moves.
    pointer: Option<(i32, i32)>,
    clicked: bool,
    #[cfg(feature = "audio")]
    audio: Option<crate::audio_out::AudioOut>,
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Starts a replay, and runs it up to `--from`.
fn open_replay(path: &Path, a: &Args, opts: Options) -> Result<Shell, String> {
    let r = Replay::open(path)?;
    eprintln!("amigo: {}", r.about());
    let from = a.from.as_ref().map_or(Ok(0), |f| r.when(f))?.min(r.frames);
    let near = r.keys.iter().rev().find(|k| k.frame <= from).cloned();
    let mut shell = Shell::replaying(a.cart.as_deref(), r, opts);
    if let Some((c, film)) = shell.cart.as_mut().and_then(|c| Some((&mut c.rt, c.film.as_mut()?))) {
        // Another build of the cart has to get there from the start.
        if let Some(k) = near {
            film.jump(c, &k).ok();
        }
        while film.frame < from && film.step(c) {
            c.console_mut().audio.take();
        }
    }
    Ok(shell)
}

/// `game.wasm` -> `game.state2`.
pub fn state_path(cart: &Path, slot: u8) -> PathBuf {
    cart.with_extension(format!("state{slot}"))
}

impl Frontend {
    pub fn new(a: &Args, caps: Caps) -> Result<Frontend, String> {
        let seed = a.seed.unwrap_or_else(|| {
            SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7)
        });
        let opts = Options { fuel: a.fuel, seed, persist: true, record: !a.no_record };
        let mut settings = a.settings.as_ref().map_or_else(Settings::default, |f| Settings::load(f, caps.default_shader));
        if a.settings.is_none() || !caps.shaders.contains(&settings.shader) {
            settings.shader = caps.default_shader;
        }
        (settings.shaders, settings.can_fill) = (caps.shaders, caps.fullscreen);
        settings.fullscreen &= caps.fullscreen;
        let opts = Options { record: opts.record && settings.record, ..opts };
        let mut shell = match (&a.replay, &a.edit) {
            (Some(p), _) => open_replay(p, a, opts)?,
            (None, Some(p)) => Shell::editing(p, opts, false)?,
            _ => Shell::new(a.cart.as_deref(), opts),
        };
        shell.menus = true;
        let mut osd = None;
        if let Some(s) = a.shader {
            if caps.shaders.contains(&s) {
                settings.shader = s;
            } else {
                osd = Some((format!("{} SHADER NEEDS THE GL BACKEND", s.name().to_uppercase()), Instant::now()));
            }
        }
        #[cfg(feature = "audio")]
        let audio = if a.mute {
            None
        } else {
            match crate::audio_out::AudioOut::new() {
                Ok(o) => Some(o),
                Err(e) => {
                    eprintln!("amigo: {e}; continuing without sound");
                    None
                }
            }
        };
        #[cfg(feature = "audio")]
        {
            settings.has_sound = audio.is_some();
        }
        // The list opens where one was last.
        if let (Some(b), Some(last)) = (&mut shell.browser, &settings.last) {
            b.select_path(last);
        }
        if let (Some(_), Some(p)) = (&shell.cart, &a.cart) {
            settings.played(p);
        }
        shell.settings = settings;
        let mut f = Frontend {
            shell,
            caps,
            watch: a.watch,
            shot_scale: a.shot_scale.unwrap_or(2),
            screen: Vec::new(),
            screen_w: 1,
            screen_h: 1,
            typed: Vec::new(),
            quit: false,
            paused: false,
            step: false,
            fast: false,
            osd,
            perf: false,
            prev_keys: [false; 256],
            prev_pad: 0,
            due: 0.0,
            last: None,
            watched: None,
            watch_check: Instant::now(),
            meter: (Instant::now(), 0, 0.0),
            cart_ms: 0.0,
            grab_hinted: false,
            deck: None,
            pointer: None,
            clicked: false,
            #[cfg(feature = "audio")]
            audio,
        };
        f.compose(&HostInput::default());
        Ok(f)
    }

    fn say(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        eprintln!("amigo: {}", msg.to_lowercase());
        self.osd = Some((msg, Instant::now()));
    }

    /// How large to open the window: as asked for, or about the same for every
    /// screen.
    pub fn window_scale(&self, a: &Args) -> usize {
        if a.scale > 0 { a.scale } else { (960 / self.screen_w.max(1)).clamp(1, 3) }
    }

    pub fn shader(&self) -> Shader {
        self.shell.settings.shader
    }

    /// Whether the window should fill the display.
    #[cfg_attr(not(feature = "gl"), allow(dead_code))]
    pub fn fullscreen(&self) -> bool {
        self.shell.settings.fullscreen
    }

    /// Console frames per second of whatever is on screen.
    pub fn fps(&self) -> u32 {
        match &self.shell.cart {
            Some(c) if !self.shell.browsing() => c.rt.console().fps.max(1),
            _ => 60,
        }
    }

    pub fn title(&self) -> String {
        let mut t = self.shell.title();
        if self.paused {
            t += " [paused]";
        } else if self.fast {
            t += " [fast]";
        }
        t
    }

    /// Whether the host pointer should be visible over the screen.
    pub fn cursor_visible(&self) -> bool {
        if self.shell.film().is_some() {
            return self.deck.as_ref().is_some_and(|d| d.shown());
        }
        !self.grab_active() && (self.shell.browsing() || self.shell.cart.as_ref().is_none_or(|c| c.rt.console().input.cursor))
    }

    /// Whether the backend should hold the pointer in the window: the cart
    /// asked for it and is running.
    pub fn grab_active(&self) -> bool {
        self.shell.grabbed() && !self.paused && self.shell.film().is_none()
    }

    /// The window lost the pointer (focus or minimise): the cart loses its grab.
    pub fn release_grab(&mut self) {
        self.shell.release_grab();
    }

    /// Frames for each one that real time asks for.
    fn speed(&self) -> f64 {
        let deck = self.deck.as_ref().filter(|_| self.shell.film().is_some()).map_or(1.0, Deck::speed);
        deck * if self.fast { FF_SPEED } else { 1.0 }
    }

    /// How long the backend may sleep before the next frame is due.
    pub fn until_next_frame(&self) -> Duration {
        if self.paused {
            return Duration::from_millis(8);
        }
        let secs = (1.0 - self.due).max(0.0) / (self.fps() as f64 * self.speed());
        Duration::from_secs_f64(secs.min(0.05))
    }

    /// Advance real time to `now`: handle hotkeys, run the console frames
    /// that are due, and rebuild [`Frontend::screen`].
    pub fn tick(&mut self, inp: &HostInput, now: Instant) {
        self.typed.extend(&inp.typed);
        let before = deck_keys(&self.prev_keys, self.prev_pad);
        self.hotkeys(inp);
        self.watch_replay(inp, &before);
        if self.quit || self.shell.quit {
            self.quit = true;
            return;
        }
        self.hot_reload(now);

        let fps = self.fps() as f64;
        let dt = self.last.map_or(1.0 / fps, |l| now.saturating_duration_since(l).as_secs_f64());
        self.last = Some(now);
        // Displays refresh at ~60 Hz with jitter; snap near-exact intervals so a
        // 60 fps cart runs exactly one frame per refresh instead of 0, 2, 1...
        let dt = if (dt * fps - 1.0).abs() < 0.06 { 1.0 / fps } else { dt };
        let speed = self.speed();
        let stepping = self.step;
        let frames = if self.paused {
            self.due = 0.0;
            std::mem::take(&mut self.step) as u32
        } else {
            self.due += dt * fps * speed;
            let n = self.due.floor();
            self.due -= n;
            // After a stall, don't try to catch up more than a few frames.
            n.min((2.0 * speed).max(3.0)) as u32
        };

        let began = Instant::now();
        for i in 0..frames {
            // A replay goes no faster than it can.
            if i > 0 && speed > 1.0 && self.shell.film().is_some() && began.elapsed() > SLICE {
                break;
            }
            let t0 = Instant::now();
            if !self.play_back() {
                if self.paused && !stepping {
                    break;
                }
                self.feed_input(inp, i == 0);
                self.shell.frame();
                for a in std::mem::take(&mut self.shell.asks) {
                    self.action(a);
                }
            }
            self.cart_ms = self.cart_ms * 0.9 + t0.elapsed().as_secs_f32() * 100.0;
            let samples = self.shell.take_audio();
            // While fast-forwarding, play one frame's sound per batch so pitch
            // is unchanged. In slow motion there isn't enough of it.
            if speed == 1.0 || speed > 1.0 && i == 0 {
                self.play(&samples);
            }
            self.meter.1 += 1;
        }
        if frames == 0 {
            // Keep mouse position fresh for the pointer even while paused.
            self.map_mouse(inp);
        }
        let el = self.meter.0.elapsed().as_secs_f32();
        if el >= 0.5 {
            self.meter = (Instant::now(), 0, self.meter.1 as f32 / el);
        }
        let grab = self.grab_active();
        if grab && !self.grab_hinted {
            self.say("ESC RELEASES THE MOUSE");
        }
        self.grab_hinted = grab;
        self.compose(inp);
    }

    /// Runs the next frame of a replay, if one is on. When it's over it stops
    /// there, and can be played on from.
    fn play_back(&mut self) -> bool {
        if self.shell.film().is_none() {
            return false;
        }
        let Some(c) = &mut self.shell.cart else { return false };
        let Some(film) = &mut c.film else { return false };
        if self.deck.as_ref().is_some_and(Deck::seeking) || film.step(&mut c.rt) {
            return true;
        }
        eprintln!("amigo: it looked {}", film.verdict());
        self.paused = true;
        if let Some(d) = &mut self.deck {
            d.show();
        }
        self.say("REPLAY OVER  (ENTER PLAYS ON FROM HERE, SPACE STARTS IT AGAIN)");
        true
    }

    /// The keys and the mouse while a replay is on, which are not the cart's.
    fn watch_replay(&mut self, inp: &HostInput, before: &[bool; 256]) {
        let mouse = self.point(inp);
        let moved = std::mem::replace(&mut self.pointer, mouse) != mouse && mouse.is_some();
        let click = inp.mouse_buttons & 1 != 0;
        let clicked = std::mem::replace(&mut self.clicked, click);
        let size = (self.shell.gfx().w, self.shell.gfx().h);
        let browsing = self.shell.overlay;
        let Some((c, film)) = self.shell.cart.as_ref().and_then(|c| Some((c, c.film.as_ref()?))) else {
            self.deck = None;
            return;
        };
        if browsing {
            return;
        }
        if self.deck.as_ref().is_none_or(|d| d.path != film.replay.path) {
            self.deck = Some(Deck::new(c, film));
        }
        let Some(deck) = &mut self.deck else { return };
        if moved {
            deck.show();
        }
        let over = film.over();
        #[cfg(feature = "audio")]
        let sought = deck.seeking();
        let wish = deck.keys(film, &deck_keys(&inp.keys, inp.pad), before, size, mouse, [click, clicked]);
        match wish {
            // From the end, it goes on from wherever one goes back to.
            Wish::None if over && deck.seeking() => self.paused = false,
            Wish::None => {}
            Wish::Pause if over => {
                deck.go(0, &film.replay);
                self.paused = false;
            }
            Wish::Pause => {
                self.paused = !self.paused;
                deck.show();
            }
            Wish::Take => return self.take_over(),
            Wish::List => return self.open_list(inp),
        }
        #[cfg(feature = "audio")]
        if let (Some(a), true) = (&self.audio, deck.seeking() && !sought) {
            a.clear();
        }
        if let Some(c) = &mut self.shell.cart {
            deck.seek(c);
        }
    }

    /// Ends a replay where it is, and lets whoever watched play on from there.
    fn take_over(&mut self) {
        let Some(c) = &mut self.shell.cart else { return };
        (c.film, self.deck, self.paused) = (None, None, false);
        // The key that said so is not a press in the cart.
        let i = &mut c.rt.console_mut().input;
        for (k, (to, &from)) in i.keys.iter_mut().zip(&self.prev_keys).enumerate() {
            *to = from && !host_key(k);
        }
        i.map_buttons();
        i.buttons |= self.prev_pad & input::PAD_MASK;
        i.grab = false;
        (i.prev_keys, i.prev_buttons, i.prev_mouse_buttons) = (i.keys, i.buttons, i.mouse_buttons);
        self.say("FROM HERE ON, IT IS YOU WHO PLAYS");
    }

    /// Opens the list over a replay.
    fn open_list(&mut self, inp: &HostInput) {
        self.paused = false;
        self.feed_input(inp, true);
        self.shell.open_list();
    }

    #[allow(unused_variables)]
    fn play(&mut self, samples: &[f32]) {
        #[cfg(feature = "audio")]
        if let Some(a) = &self.audio {
            // Loudness is felt as steps of a ratio, more or less.
            let v = (self.shell.settings.volume as f32 / 10.0).powi(2);
            a.push(&samples.iter().map(|s| s * v).collect::<Vec<_>>());
        }
    }

    fn hotkeys(&mut self, inp: &HostInput) {
        let pressed = |k: u8| inp.keys[k as usize] && !self.prev_keys[k as usize];
        let ctrl = inp.keys[key::CTRL as usize];
        // Which of them mean something here. The workshop has its own.
        let front = self.shell.front();
        let play = front == Front::Cart;
        let typing = self.shell.typing();
        if self.paused && play && self.shell.film().is_none() {
            // Esc in a frozen cart opens the menu like in any other.
            let esc = pressed(key::ESCAPE) || inp.pad & !self.prev_pad & 1 << input::PAD_MENU != 0;
            self.paused = !esc;
        }
        let mut actions = Vec::new();
        for (k, name) in [
            (key::f(5), "reload"),
            (key::f(6), "save"),
            (key::f(7), "load"),
            (key::f(8), "slot"),
            (key::f(9), "shader"),
            (key::f(10), "perf"),
            (key::f(11), "fullscreen"),
            (key::f(12), "shot"),
            (key::PAUSE, "pause"),
        ] {
            let here = match name {
                "pause" => play,
                "save" | "load" | "slot" => play || front == Front::Menu,
                "reload" => front != Front::List || !typing,
                _ => true,
            };
            if here && pressed(k) {
                actions.push(name);
            }
        }
        if play && ctrl && pressed(b'P') {
            actions.push("pause");
        }
        if play && ctrl && pressed(b'N') {
            actions.push("step");
        }
        if play && ctrl && pressed(b'B') {
            actions.push("mark");
        }
        if ctrl && pressed(b'Q') {
            actions.push("quit");
        }
        self.fast = play && inp.keys[key::BACKQUOTE as usize] && !self.paused;
        self.prev_keys = inp.keys;
        self.prev_pad = inp.pad;
        for a in actions {
            self.action(a);
        }
    }

    /// Run a host action by name (also used by tests).
    pub fn action(&mut self, a: &str) {
        match a {
            "quit" => self.quit = true,
            "reload" | "load" if self.shell.film().is_some() => self.say("NOT DURING A REPLAY"),
            "mark" => self.mark(""),
            "reload" => {
                let s = self.shell.reload();
                if let Some((p, t, _)) = &mut self.watched {
                    *t = mtime(p);
                }
                if !s.is_empty() {
                    self.say(s);
                }
            }
            "save" => self.save_state(),
            "load" => self.load_state(),
            "slot" => {
                let slot = self.shell.settings.slot % SLOTS + 1;
                self.shell.settings.slot = slot;
                let used = self.shell.cart_path().is_some_and(|p| state_path(p, slot).exists());
                self.say(format!("SLOT {}{}", slot, if used { "" } else { " (EMPTY)" }));
            }
            "shader" => {
                self.shell.settings.next_shader(1);
                self.shell.settings.save();
                self.say(format!("SHADER: {}", self.shader().name().to_uppercase()));
            }
            "perf" => self.perf = !self.perf,
            "fullscreen" => {
                if self.caps.fullscreen {
                    self.shell.settings.fullscreen = !self.shell.settings.fullscreen;
                    self.shell.settings.save();
                } else {
                    self.say(format!("NO FULLSCREEN ON {}", self.caps.name.to_uppercase()));
                }
            }
            "shot" => self.screenshot(),
            "pause" if self.shell.film().is_some_and(|f| f.over()) => self.take_over(),
            "pause" => {
                self.paused = !self.paused;
                self.say(if self.paused { "PAUSED  (CTRL+N STEPS)" } else { "RESUMED" });
            }
            "step" => {
                self.paused = true;
                self.step = true;
            }
            _ => {}
        }
    }

    /// Marks this moment in the replay, for finding it again.
    fn mark(&mut self, what: &str) {
        let m = self.shell.cart.as_mut().and_then(|c| c.rt.mark(what));
        self.say(match m {
            Some(m) => format!("{} MARK {} AT {}", m.replay.to_uppercase(), m.mark, clock(m.frame, m.fps)),
            None => "NOTHING IS BEING RECORDED".into(),
        });
    }

    fn save_state(&mut self) {
        let slot = self.shell.settings.slot;
        let Some(c) = &self.shell.cart else {
            return self.say("NO CART RUNNING");
        };
        let path = state_path(&c.path, slot);
        let r = c.rt.snapshot().and_then(|data| std::fs::write(&path, data).map_err(|e| e.to_string()));
        match r {
            Ok(()) => self.say(format!("SAVED SLOT {slot}")),
            Err(e) => self.say(format!("SAVE FAILED: {e}")),
        }
    }

    fn load_state(&mut self) {
        let slot = self.shell.settings.slot;
        let Some(c) = &mut self.shell.cart else {
            return self.say("NO CART RUNNING");
        };
        let path = state_path(&c.path, slot);
        let r = std::fs::read(&path).map_err(|_| format!("SLOT {slot} IS EMPTY")).and_then(|d| c.rt.restore(&d));
        match r {
            Ok(()) => {
                #[cfg(feature = "audio")]
                if let Some(a) = &self.audio {
                    a.clear();
                }
                self.say(format!("LOADED SLOT {slot}"));
            }
            Err(e) => self.say(e.to_uppercase()),
        }
    }

    fn screenshot(&mut self) {
        let ts = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        let base = self.shell.cart_path().map_or_else(|| PathBuf::from("amigo"), |p| p.to_path_buf());
        let stem = base.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
        let path = base.with_file_name(format!("{stem}-{ts}.png"));
        match crate::shot::save_png(self.shell.gfx(), &path, self.shot_scale) {
            Ok(()) => {
                let file = path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                let m = self.shell.cart.as_mut().and_then(|c| c.rt.mark(&file));
                let mark = m.map_or(String::new(), |m| format!("\n{} MARK {}", m.replay.to_uppercase(), m.mark));
                self.say(format!("SCREENSHOT {file}{mark}"));
            }
            Err(e) => self.say(format!("SCREENSHOT FAILED: {e}")),
        }
    }

    fn hot_reload(&mut self, now: Instant) {
        let n = self.shell.launches;
        let current = self.shell.cart_path().map(Path::to_path_buf);
        if self.watched.as_ref().map(|w| (&w.0, w.2)) != current.as_ref().map(|p| (p, n)) {
            self.watched = current.map(|p| {
                let t = mtime(&p);
                (p, t, n)
            });
        }
        if !self.watch || now.saturating_duration_since(self.watch_check) < Duration::from_millis(500) {
            return;
        }
        self.watch_check = now;
        let Some((p, t, _)) = &mut self.watched else { return };
        let new = mtime(p);
        // The workshop starts what it builds itself.
        if new != *t && self.shell.studio.is_none() && self.shell.film().is_none() {
            *t = new;
            if self.shell.menu.is_some() {
                self.shell.resume();
            }
            self.shell.restart();
            self.say("RELOADED");
        }
    }

    fn feed_input(&mut self, inp: &HostInput, first: bool) {
        let play = self.shell.front() == Front::Cart;
        let sh = &mut self.shell;
        let i = sh.input_mut();
        i.begin_frame();
        if first {
            i.typed = std::mem::take(&mut self.typed);
        }
        for (k, (dst, &src)) in i.keys.iter_mut().zip(&inp.keys).enumerate() {
            *dst = src && !host_key(k);
        }
        // Ctrl+B is a mark, and no key of the cart's.
        if play && i.keys[key::CTRL as usize] {
            i.keys[b'B' as usize] = false;
        }
        i.keys[key::ESCAPE as usize] |= inp.pad & 1 << input::PAD_MENU != 0;
        i.map_buttons();
        i.buttons |= inp.pad & input::PAD_MASK;
        i.mouse_buttons = inp.mouse_buttons;
        i.wheel = if first { inp.wheel } else { 0 };
        i.motion = if first { inp.motion } else { (0.0, 0.0) };
        self.map_mouse(inp);
    }

    /// Where the pointer is on the console's screen, or beside it.
    fn point(&self, inp: &HostInput) -> Option<(i32, i32)> {
        let (gw, gh) = (self.shell.gfx().w as f32, self.shell.gfx().h as f32);
        let (mx, my) = inp.mouse?;
        let (x, y, w, h) = post::fit(inp.window.0, inp.window.1, gw, gh);
        Some((((mx - x) / w * gw).floor() as i32, ((my - y) / h * gh).floor() as i32))
    }

    /// Convert the window-space pointer into console pixels.
    fn map_mouse(&mut self, inp: &HostInput) {
        let (gw, gh) = (self.shell.gfx().w, self.shell.gfx().h);
        let at = self.point(inp);
        let i = self.shell.input_mut();
        i.mouse = at.unwrap_or(i.mouse);
        i.mouse_inside = at.is_some_and(|(x, y)| x >= 0 && y >= 0 && x < gw && y < gh);
    }

    fn compose(&mut self, _inp: &HostInput) {
        let g = self.shell.gfx();
        let (w, h) = (g.w as usize, g.h as usize);
        let mode = if g.mode == crate::gfx::ColorMode::Indexed {
            "IDX"
        } else if g.mode_number() != crate::gfx::MODE_GL {
            "RGBA"
        } else if crate::gfx::card::plugged_in() {
            "GL"
        } else {
            "GL (IN SOFTWARE)"
        };
        g.to_rgb(&mut self.screen);
        self.screen_w = w;
        self.screen_h = h;
        let lh = font::metrics(font::FONT_MICRO).line_height;
        if self.perf {
            #[allow(unused_mut)]
            let mut audio = String::from("NO AUDIO");
            #[cfg(feature = "audio")]
            if let Some(a) = &self.audio {
                audio = format!("AUDIO {:.0}MS @{}", a.queued_ms(), a.device_rate);
            }
            let replay = self.replay_line();
            let text = format!(
                "{:.0} FPS  {:.1}MS\n{w}X{h} {mode}\nFUEL {}K\n{} {}\n{audio}{replay}",
                self.meter.2,
                self.cart_ms,
                self.shell.fuel_used() / 1000,
                self.caps.name.to_uppercase(),
                self.shader().name().to_uppercase(),
            );
            self.label(&text, 1, 1, 0x9be564);
        }
        let film = self.shell.film();
        let line = self.deck.as_ref().filter(|d| film.is_some() && d.shown() || film.is_some() && self.paused);
        if let (Some(d), Some(film)) = (line, film) {
            d.draw(film, self.paused, &mut self.screen, w as i32, h as i32);
        }
        let foot = line.map_or(0, Deck::tall);
        let playing = film.filter(|_| line.is_none()).map(|p| {
            let fps = p.replay.start.fps;
            format!("REPLAY {} / {}", clock(p.frame, fps), clock(p.replay.frames, fps))
        });
        let badge = if self.paused {
            Some("PAUSED".to_string())
        } else if self.fast {
            Some(">> X4".to_string())
        } else if self.shell.front() == Front::Cart && self.shell.studio.as_ref().is_some_and(|s| s.building()) {
            Some("BUILDING".to_string())
        } else {
            None
        };
        let badge = match (badge, playing) {
            (Some(b), Some(p)) => Some(format!("{b}  {p}")),
            (b, p) => b.or(p),
        };
        if let Some(b) = badge {
            let (tw, _) = font::measure(font::FONT_MICRO, &b);
            self.label(&b, w as i32 - tw - 2, 1, 0xffd166);
        }
        match self.osd.clone() {
            Some((msg, t)) if t.elapsed() < Duration::from_millis(2200) => {
                let lines = msg.lines().count().max(1) as i32;
                self.label(&msg, 1, h as i32 - lines * lh - 1 - foot, 0xffffff);
            }
            _ => self.osd = None,
        }
    }

    /// What is being recorded, and how far it has got.
    fn replay_line(&self) -> String {
        let Some(r) = self.shell.cart.as_ref().and_then(|c| c.rt.recorder()) else { return String::new() };
        format!("\n{} {}", r.name().unwrap_or("REPLAY".into()).to_uppercase(), clock(r.frame, r.fps()))
    }

    /// Draw `text` on a black box at (x, y) of the screen.
    fn label(&mut self, text: &str, x: i32, y: i32, color: u32) {
        let (w, h) = (self.screen_w, self.screen_h);
        let (tw, th) = font::measure(font::FONT_MICRO, text);
        for py in (y - 1).max(0)..(y + th + 1).min(h as i32) {
            for px in (x - 1).max(0)..(x + tw + 2).min(w as i32) {
                self.screen[py as usize * w + px as usize] = 0;
            }
        }
        font::draw_overlay(&mut self.screen, w, h, x, y, text, color);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn args(cart: &Path) -> Args {
        Args { cart: Some(cart.to_path_buf()), seed: Some(3), mute: true, fuel: 10_000_000, ..Default::default() }
    }

    fn caps() -> Caps {
        Caps { name: "test", shaders: &Shader::ALL, default_shader: Shader::Sharp, fullscreen: true }
    }

    /// Press and release `k` without letting time pass, so no frame runs.
    fn press(f: &mut Frontend, inp: &mut HostInput, t: &mut Instant, k: u8) {
        inp.keys[k as usize] = true;
        f.tick(inp, *t);
        inp.keys[k as usize] = false;
        f.tick(inp, *t);
    }

    #[test]
    fn pause_step_fast_forward_and_states() {
        let dir = std::env::temp_dir().join(format!("amigo-fe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cart = dir.join("counter.wat");
        std::fs::write(&cart, crate::cart::tests::STATEFUL).unwrap();
        let mut f = Frontend::new(&args(&cart), caps()).unwrap();
        let mut inp = HostInput { window: (640.0, 360.0), ..Default::default() };
        let mut t = Instant::now();
        let frame = |f: &Frontend| f.shell.cart.as_ref().unwrap().rt.console().frame;
        let pixels = |f: &Frontend| {
            let mut v = Vec::new();
            f.shell.gfx().to_rgb(&mut v);
            v
        };
        for _ in 0..10 {
            t += Duration::from_nanos(16_666_667);
            f.tick(&inp, t);
        }
        assert_eq!(frame(&f), 10, "one frame per 60 Hz tick");

        // Save, run on, load: back to the saved frame and screen.
        press(&mut f, &mut inp, &mut t, key::f(6));
        let saved = (frame(&f), pixels(&f));
        assert!(state_path(&cart, 1).exists());
        for _ in 0..7 {
            t += Duration::from_nanos(16_666_667);
            f.tick(&inp, t);
        }
        assert_ne!(frame(&f), saved.0);
        press(&mut f, &mut inp, &mut t, key::f(7));
        assert_eq!((frame(&f), pixels(&f)), saved);

        // Pause stops time; Ctrl+N steps exactly one frame.
        inp.keys[key::CTRL as usize] = true;
        press(&mut f, &mut inp, &mut t, b'P');
        let paused_at = frame(&f);
        for _ in 0..5 {
            t += Duration::from_millis(16);
            f.tick(&inp, t);
        }
        assert_eq!(frame(&f), paused_at);
        press(&mut f, &mut inp, &mut t, b'N');
        assert_eq!(frame(&f), paused_at + 1);
        press(&mut f, &mut inp, &mut t, b'P');
        inp.keys[key::CTRL as usize] = false;

        // Fast forward runs four frames per tick.
        let before = frame(&f);
        inp.keys[key::BACKQUOTE as usize] = true;
        for _ in 0..10 {
            t += Duration::from_nanos(16_666_667);
            f.tick(&inp, t);
        }
        inp.keys[key::BACKQUOTE as usize] = false;
        let ran = frame(&f) - before;
        assert!((38..=42).contains(&ran), "fast forward ran {ran} frames");
        // The cart never sees host keys.
        assert!(!f.shell.cart.as_ref().unwrap().rt.console().input.keys[key::BACKQUOTE as usize]);

        // Slots cycle 1..4.
        press(&mut f, &mut inp, &mut t, key::f(8));
        press(&mut f, &mut inp, &mut t, key::f(7));
        assert!(f.osd.as_ref().unwrap().0.contains("SLOT 2 IS EMPTY"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn plays_are_recorded_marked_and_played_back() {
        let dir = std::env::temp_dir().join(format!("amigo-fe-r-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cart = dir.join("counter.wat");
        std::fs::write(&cart, crate::cart::tests::STATEFUL).unwrap();
        let mut f = Frontend::new(&args(&cart), caps()).unwrap();
        let mut inp = HostInput { window: (640.0, 360.0), ..Default::default() };
        let mut t = Instant::now();
        let mut run = |f: &mut Frontend, inp: &HostInput, n: u32| {
            for _ in 0..n {
                t += Duration::from_nanos(16_666_667);
                f.tick(inp, t);
            }
        };
        run(&mut f, &inp, 100);
        // Ctrl+B marks the moment, and the cart hears nothing of the B.
        inp.keys[key::CTRL as usize] = true;
        inp.keys[b'B' as usize] = true;
        run(&mut f, &inp, 1);
        assert!(!f.shell.cart.as_ref().unwrap().rt.console().input.keys[b'B' as usize]);
        assert!(f.osd.as_ref().unwrap().0.contains("COUNTER-1 MARK 1 AT 0:01.6"), "{:?}", f.osd);
        inp.keys = [false; 256];
        run(&mut f, &inp, 50);
        let look = |f: &Frontend| {
            let mut v = Vec::new();
            f.shell.gfx().to_rgb(&mut v);
            (f.shell.cart.as_ref().unwrap().rt.console().frame, v)
        };
        let end = look(&f);
        drop(f);

        // From the mark on, in a window; then it stops, and can be played on.
        let a = Args { cart: None, replay: Some(dir.join("replays/counter-1.replay")), from: Some("mark1".into()), ..args(&cart) };
        let mut f = Frontend::new(&a, caps()).unwrap();
        assert_eq!(look(&f).0, 100);
        inp.keys[b'X' as usize] = true;
        run(&mut f, &inp, 51);
        assert_eq!(look(&f), end);
        run(&mut f, &inp, 20);
        assert_eq!(look(&f), end, "stopped where it ended");
        assert!(f.paused && f.shell.film().unwrap().over());
        f.action("pause");
        run(&mut f, &inp, 10);
        assert_eq!(look(&f).0, end.0 + 10);
        assert!(!dir.join("replays/counter-2.replay").exists());
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_replay_can_be_gone_along() {
        let dir = std::env::temp_dir().join(format!("amigo-fe-w-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let cart = dir.join("counter.wat");
        std::fs::write(&cart, crate::cart::tests::STATEFUL).unwrap();
        let look = |f: &Frontend| {
            let mut v = Vec::new();
            f.shell.gfx().to_rgb(&mut v);
            v
        };
        let mut looks = Vec::new();
        {
            let mut rt = crate::cart::Runtime::load(&cart, &Options { fuel: 10_000_000, seed: 3, persist: false, record: true });
            for n in 0..2400 {
                if n == 900 {
                    rt.mark("half way");
                }
                rt.console_mut().input.begin_frame();
                rt.console_mut().input.buttons = (n / 50 % 3) << 1;
                rt.frame();
                let mut v = Vec::new();
                rt.console().gfx.to_rgb(&mut v);
                looks.push(v);
            }
        }
        let a = Args { cart: None, replay: Some(dir.join("replays/counter-1.replay")), ..args(&cart) };
        let mut f = Frontend::new(&a, caps()).unwrap();
        let mut inp = HostInput { window: (640.0, 360.0), ..Default::default() };
        let mut t = Instant::now();
        let frame = |f: &Frontend| f.shell.film().unwrap().frame;
        let mut run = |f: &mut Frontend, inp: &HostInput, n: u32| {
            for _ in 0..n {
                t += Duration::from_nanos(16_666_667);
                f.tick(inp, t);
            }
        };
        run(&mut f, &inp, 100);
        assert_eq!(frame(&f), 100);
        // Pressing a key once, and what it comes to when it gets there. The
        // picture is that of the same frame when it was recorded.
        let mut hit = |f: &mut Frontend, k: u8| {
            inp.keys[k as usize] = true;
            run(f, &inp, 1);
            inp.keys[k as usize] = false;
            for _ in 0..5000 {
                if !f.deck.as_ref().is_some_and(|d| d.seeking()) {
                    break;
                }
                run(f, &inp, 1);
            }
            if let Some(p) = f.shell.film() {
                assert_eq!(p.strayed, None);
                assert!(p.frame == 0 || look(f) == looks[p.frame as usize - 1], "frame {}", p.frame);
            }
        };
        hit(&mut f, key::SPACE);
        assert!(f.paused);
        let here = frame(&f);
        hit(&mut f, key::RIGHT);
        assert_eq!(frame(&f), here + 300);
        hit(&mut f, key::LEFT);
        assert_eq!(frame(&f), here);
        hit(&mut f, key::PAGE_DOWN);
        assert_eq!(frame(&f), 900);
        hit(&mut f, key::PAGE_UP);
        assert_eq!(frame(&f), 0);
        hit(&mut f, key::END);
        assert_eq!(frame(&f), 2400);
        assert!(f.screen_h > 0 && f.paused);
        // Going back from the end sets it off again; and so does Space.
        hit(&mut f, key::LEFT);
        assert!(!f.paused && (2100..2110).contains(&frame(&f)), "{}", frame(&f));
        hit(&mut f, key::END);
        for _ in 0..3 {
            hit(&mut f, b'X');
        }
        assert!(f.paused && f.shell.film().unwrap().over());
        hit(&mut f, key::SPACE);
        assert!(!f.paused && frame(&f) < 5);
        // Twice as fast.
        hit(&mut f, key::UP);
        let at = frame(&f);
        for _ in 0..10 {
            hit(&mut f, b'X');
        }
        assert_eq!(frame(&f), at + 20);

        // Esc opens a list, which has it, and closes it.
        hit(&mut f, key::ESCAPE);
        hit(&mut f, b'X');
        assert!(f.shell.browsing() && f.shell.film().is_none());
        hit(&mut f, key::ESCAPE);
        assert!(f.shell.film().is_some());

        // Enter takes over, and the cart hears nothing of it.
        hit(&mut f, key::PAGE_DOWN);
        hit(&mut f, key::ENTER);
        assert!(f.shell.film().is_none() && f.deck.is_none());
        assert!(!f.shell.cart.as_ref().unwrap().rt.console().input.keyp(key::ENTER as u32));
        let n = f.shell.cart.as_ref().unwrap().rt.console().frame;
        assert!((900..910).contains(&n), "{n}");
        hit(&mut f, b'X');
        assert_eq!(f.shell.cart.as_ref().unwrap().rt.console().frame, n + 1);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn mouse_maps_through_the_letterbox() {
        let dir = std::env::temp_dir().join(format!("amigo-fe-m-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cart = dir.join("counter.wat");
        std::fs::write(&cart, crate::cart::tests::STATEFUL).unwrap();
        let mut f = Frontend::new(&args(&cart), caps()).unwrap();
        let (gw, gh) = (f.shell.gfx().w as f32, f.shell.gfx().h as f32);
        // A window twice as wide as the screen's aspect: bars left and right.
        let (ww, wh) = (gw * 4.0, gh * 2.0);
        let mut inp = HostInput { window: (ww, wh), mouse: Some((gw + 2.0 * 10.0 + 1.0, 2.0 * 7.0 + 1.0)), ..Default::default() };
        inp.mouse_buttons = 1;
        f.tick(&inp, Instant::now());
        let i = &f.shell.cart.as_ref().unwrap().rt.console().input;
        assert_eq!(i.mouse, (10, 7));
        assert!(i.mouse_inside);
        assert_eq!(i.mouse_pressed(), 1);
        inp.mouse = Some((5.0, 5.0));
        f.tick(&inp, Instant::now() + Duration::from_millis(17));
        let i = &f.shell.cart.as_ref().unwrap().rt.console().input;
        assert!(!i.mouse_inside);
        assert_eq!(i.mouse_pressed(), 0);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_gamepad_plays_beside_the_keyboard() {
        use crate::input::{BTN_A, BTN_RIGHT, BTN_START, PAD_MENU};
        let dir = std::env::temp_dir().join(format!("amigo-fe-p-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("counter.wat"), crate::cart::tests::STATEFUL).unwrap();
        let mut f = Frontend::new(&args(&dir), caps()).unwrap();
        f.shell.browser.as_mut().unwrap().wait_for_previews();
        let mut inp = HostInput { window: (640.0, 360.0), ..Default::default() };
        let mut t = Instant::now();
        let mut tick = |f: &mut Frontend, inp: &HostInput| {
            t += Duration::from_nanos(16_666_667);
            f.tick(inp, t);
        };
        let input = |f: &Frontend| f.shell.cart.as_ref().unwrap().rt.console().input.clone();

        // A in the list starts the cart, and isn't a fresh press there.
        inp.pad = 1 << BTN_A;
        tick(&mut f, &inp);
        assert!(!f.shell.browsing());
        tick(&mut f, &inp);
        assert!(input(&f).btn(BTN_A) && !input(&f).btnp(BTN_A));

        // Both at once, and each let go by itself.
        inp.pad = 1 << BTN_RIGHT;
        inp.keys[b'Z' as usize] = true;
        tick(&mut f, &inp);
        assert_eq!(input(&f).buttons, 1 << BTN_RIGHT | 1 << BTN_A);
        assert!(!input(&f).key(key::RIGHT as u32), "a pad is no keyboard");
        inp.keys[b'Z' as usize] = false;
        tick(&mut f, &inp);
        assert_eq!(input(&f).buttons, 1 << BTN_RIGHT);
        inp.pad = 0;
        tick(&mut f, &inp);
        assert_eq!(input(&f).buttons, 0);
        inp.pad = 1 << BTN_START;
        tick(&mut f, &inp);
        assert!(input(&f).btnp(BTN_START));

        // The menu button opens the menu and closes it, once for each press.
        for open in [true, false] {
            inp.pad = 1 << PAD_MENU;
            (0..5).for_each(|_| tick(&mut f, &inp));
            assert_eq!(f.shell.browsing(), open);
            assert_eq!(input(&f).buttons, 0, "carts don't get the bit");
            inp.pad = 0;
            tick(&mut f, &inp);
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn a_gamepad_goes_along_a_replay() {
        use crate::input::{BTN_A, BTN_B, BTN_RIGHT, BTN_START};
        let dir = std::env::temp_dir().join(format!("amigo-fe-pw-{}", std::process::id()));
        std::fs::remove_dir_all(&dir).ok();
        std::fs::create_dir_all(&dir).unwrap();
        let cart = dir.join("counter.wat");
        std::fs::write(&cart, crate::cart::tests::STATEFUL).unwrap();
        {
            let mut rt = crate::cart::Runtime::load(&cart, &Options { fuel: 10_000_000, seed: 3, persist: false, record: true });
            (0..1200).for_each(|_| rt.frame());
        }
        let mut f = Frontend::new(&args(&dir), caps()).unwrap();
        f.shell.browser.as_mut().unwrap().wait_for_previews();
        let mut inp = HostInput { window: (640.0, 360.0), ..Default::default() };
        let mut t = Instant::now();
        let mut hold = |f: &mut Frontend, pad: u32, n: u32| {
            inp.pad = pad;
            for _ in 0..n {
                t += Duration::from_nanos(16_666_667);
                f.tick(&inp, t);
            }
        };
        // Select turns to the replays and A starts one. Still held, it doesn't pause it.
        hold(&mut f, 1 << input::BTN_SELECT, 1);
        hold(&mut f, 0, 1);
        hold(&mut f, 1 << BTN_A, 5);
        assert!(f.shell.film().is_some() && !f.paused);
        hold(&mut f, 0, 1);
        hold(&mut f, 1 << BTN_A, 1);
        assert!(f.paused);
        hold(&mut f, 0, 1);
        let at = f.shell.film().unwrap().frame;
        hold(&mut f, 1 << BTN_RIGHT, 1);
        for _ in 0..2000 {
            hold(&mut f, 0, 1);
            if !f.deck.as_ref().unwrap().seeking() {
                break;
            }
        }
        assert_eq!(f.shell.film().unwrap().frame, at + 300, "five seconds on");

        // B goes back to the list, and Start plays on without pressing Start.
        hold(&mut f, 1 << BTN_B, 2);
        assert!(f.shell.overlay);
        hold(&mut f, 0, 1);
        hold(&mut f, 1 << BTN_A, 1);
        hold(&mut f, 0, 1);
        hold(&mut f, 1 << BTN_START, 1);
        assert!(f.shell.film().is_none() && !f.shell.overlay);
        let i = &f.shell.cart.as_ref().unwrap().rt.console().input;
        assert!(i.btn(BTN_START) && !i.btnp(BTN_START));
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod grab_tests {
    use super::*;

    /// Grabs the pointer at start and clears the screen to the colour index
    /// of this frame's horizontal motion.
    const GRABBER: &str = r#"(module
        (import "amigo" "mouse_grab" (func $grab (param i32)))
        (import "amigo" "mouse_dx" (func $dx (result f32)))
        (import "amigo" "cls" (func $cls (param i32)))
        (memory (export "memory") 1)
        (func (export "init") (call $grab (i32.const 1)))
        (func (export "update"))
        (func (export "draw") (call $cls (i32.trunc_f32_s (call $dx)))))"#;

    #[test]
    fn grab_reports_motion_and_esc_takes_the_pointer_back() {
        let dir = std::env::temp_dir().join(format!("amigo-fe-g-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let cart = dir.join("grab.wat");
        std::fs::write(&cart, GRABBER).unwrap();
        let a = Args { cart: Some(cart), seed: Some(3), mute: true, fuel: 10_000_000, ..Default::default() };
        let caps = Caps { name: "test", shaders: &Shader::ALL, default_shader: Shader::Sharp, fullscreen: true };
        let mut f = Frontend::new(&a, caps).unwrap();
        let mut t = Instant::now();
        let mut inp = HostInput { window: (640.0, 360.0), motion: (7.0, -2.0), ..Default::default() };
        let mut tick = |f: &mut Frontend, inp: &HostInput| {
            t += Duration::from_nanos(16_666_667);
            f.tick(inp, t);
        };
        tick(&mut f, &inp);
        assert!(f.grab_active());
        assert!(!f.cursor_visible(), "a grabbed pointer is hidden");
        assert_eq!(f.shell.gfx().pget(0, 0), 7, "the cart reads this tick's motion");

        // Pausing lets go of the pointer; resuming takes it again.
        f.action("pause");
        assert!(!f.grab_active());
        f.action("pause");
        assert!(f.grab_active());

        // Esc releases the grab but stays in the cart.
        inp.motion = (0.0, 0.0);
        inp.keys[key::ESCAPE as usize] = true;
        tick(&mut f, &inp);
        assert!(!f.grab_active());
        assert!(f.shell.cart.is_some());
        assert!(f.cursor_visible());

        // Losing the window drops it too.
        f.shell.cart.as_mut().unwrap().rt.console_mut().input.grab = true;
        f.release_grab();
        assert!(!f.grab_active());
        std::fs::remove_dir_all(&dir).ok();
    }
}
