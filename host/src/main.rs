//! Amigo — a small fantasy console that runs WebAssembly carts.

// Drawing calls naturally take many coordinates.
#![allow(clippy::too_many_arguments)]
// Without a window backend, the frontend and overlays go unused.
#![cfg_attr(not(any(feature = "gl", feature = "minifb")), allow(dead_code))]

#[path = "../../sdk/src/assets.rs"]
#[allow(dead_code)]
mod assets;
mod audio;
#[cfg(feature = "audio")]
mod audio_out;
#[cfg(feature = "gl")]
mod backend_gl;
#[cfg(feature = "gl")]
mod card_gl;
#[cfg(feature = "minifb")]
mod backend_minifb;
mod bench;
mod browser;
mod cart;
mod font;
mod frontend;
#[cfg(feature = "gamepad")]
mod gamepad;
mod gfx;
mod input;
mod lint;
mod menu;
mod post;
mod replay;
mod settings;
mod shell;
mod shot;
mod state;
mod studio;
#[path = "../../sdk/src/tunes.rs"]
#[allow(dead_code)]
mod tunes;
mod ui;
mod video;
mod watch;
mod wav;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
amigo — a fantasy console for WebAssembly carts

USAGE:
    amigo [OPTIONS] [CART.wasm | CART.wat | FOLDER]

With no cart, amigo shows every .wasm and .wat file below the current folder (or
FOLDER), to play, and every cart's source, to open in the workshop. Esc in a cart
opens the menu over it; Esc again resumes the cart.

OPTIONS:
    --backend NAME      window backend: gl or minifb (default: the first built in)
    --shader NAME       nearest, sharp, scanlines, lcd or crt (gl: all; minifb:
                        all but sharp). F9 cycles through them.
    --mute              no sound
    --scale N           initial window scale (default: what makes it about 960 wide)
    --fuel N            instruction budget per callback (default 500000000)
    --seed N            random seed (default: time-based; 1 in headless mode)
    --no-watch          don't reload the cart when the file changes
    --store-compiled    keep carts on disk as they were compiled, so that big ones
                        start faster the next time
    --edit WHAT         open the workshop on a cart's source: its folder, or a
                        cart that has it nearby
    --headless          run without a window
    --frames N          frames to run in headless mode (default 60)
    --screenshot FILE   headless: save a PNG of the final frame
    --shot-scale N      integer upscale for screenshots (default 1 headless, 2 in window)
    --hold BUTTONS      headless: buttons held all run, e.g. RIGHT,A
    --at N[-M]:BUTTONS  headless: press buttons on frame N (or frames N..=M);
                        repeatable, e.g. --at 10:A --at 40-90:RIGHT,A
    --mouse N[-M]:X,Y[:LRM]
                        headless: put the pointer at X,Y on frames N..=M,
                        holding the given buttons; repeatable
    --key N[-M]:KEYS    headless: hold keyboard keys on frames N..=M, e.g.
                        --key 5-60:W,SHIFT (letters, digits, SPACE, ENTER,
                        ESC, TAB, SHIFT, CTRL, ALT, UP, DOWN, LEFT, RIGHT,
                        BACKSPACE, DELETE, HOME, END, PGUP, PGDN, F1 to F12)
    --type N:TEXT       headless: type TEXT into the console's own screens, a
                        letter a frame from frame N on
    --mouse-move N[-M]:DX,DY
                        headless: move the pointer by DX,DY on each of frames
                        N..=M (what a grabbing cart reads); repeatable
    --wav FILE          headless: record the sound to a 48 kHz stereo WAV
    --replay FILE       play a recorded run back, in the very cart it was made
                        with (or in CART, to see what a change does to it).
                        With --headless: all of it, at once, and says whether
                        it looked the same
    --from WHEN         start from there: a frame (900), a time (1:02 or 62.5s)
    --until WHEN        or a mark (mark1); headless: and stop there
    --sheet FILE        headless replay: save a PNG of 24 moments between the two
    --video FILE        headless replay: save it as an MP4, with a chapter for each
                        mark (needs ffmpeg; --shot-scale makes it bigger)
    --replays           list the replays in FOLDER, with their marks
    --no-record         don't record a replay of this run
    --record            headless: record one
    --mark-traces       with that: mark each moment the cart traces something
    --bench [FILTER]    time every drawing primitive in both colour modes; with
                        a CART or FOLDER, also whole carts: the mean frame and
                        the slowest hundredth of --frames N (default 300)
    --lint              look over a CART, or every cart in FOLDER, for sound the
                        eight-channel chip has changed or could do better: plays
                        20 seconds (or --frames N) with buttons pressed at random
                        (or as --at and the rest say). Fails only if a cart is
                        broken.
    -h, --help          show this help

KEYS (window):
    arrows        d-pad          Z / Space   A        X   B
    A             X              S           Y
    Enter         START          Tab         SELECT
    F5  reload cart / rescan     F6  save state      F7  load state
    F8  next state slot (1-4)    F9  next shader     F10 perf overlay
    F11 fullscreen (gl)          F12 screenshot      hold ` fast forward
    Ctrl+B  mark this moment in the replay, which is always being recorded
        (to replays/ next to the cart; F12 marks it too)
    Ctrl+P / Pause  freeze       Ctrl+N  step one frame
    Esc releases a grabbed mouse, then opens the menu over the cart
        (Esc again resumes it)
    Ctrl+Q quit

KEYS (list of carts):
    Z / Enter  play     E  open in the workshop     R  its replays
    Tab  next page      /  find by name             F5 look again

KEYS (workshop):
    F1 code   F2 sprites   F3 map   F4 sounds, and again for the song
    F5 or Ctrl+R  save, build and run; then Esc comes back
    Ctrl+B  only build     Ctrl+S  save     Ctrl+Z / Ctrl+Y  undo, redo

KEYS (watching a replay):
    Left / Right    5 seconds back or on (with Shift, 30)
    PgUp / PgDn     mark before / after   Home / End  start / end
    Up / Down       speed, 1/4 to 8 times
    Space, or click pause                 the time line can be dragged
    Enter           play on from here     Esc         back to the list
";

/// Window backends compiled into this build, in order of preference.
const BACKENDS: &[&str] = &[
    #[cfg(feature = "gl")]
    "gl",
    #[cfg(feature = "minifb")]
    "minifb",
];

/// A scripted pointer for headless runs.
pub struct MouseAt {
    pub first: u32,
    pub last: u32,
    pub x: i32,
    pub y: i32,
    pub buttons: u32,
}

#[derive(Default)]
pub struct Args {
    /// A cart file, a folder to browse, or `None` to browse the current folder.
    pub cart: Option<PathBuf>,
    pub scale: usize,
    pub fuel: u64,
    pub seed: Option<u64>,
    pub watch: bool,
    pub headless: bool,
    pub frames: u32,
    pub screenshot: Option<PathBuf>,
    pub shot_scale: Option<u32>,
    pub hold: u32,
    /// Scripted presses for headless runs: (first frame, last frame, buttons).
    pub at: Vec<(u32, u32, u32)>,
    pub mouse: Vec<MouseAt>,
    /// Scripted keys for headless runs: (first frame, last frame, key codes).
    pub keys: Vec<(u32, u32, Vec<u8>)>,
    /// Scripted pointer motion for headless runs: (first frame, last frame, dx, dy).
    pub motion: Vec<(u32, u32, f32, f32)>,
    pub wav: Option<PathBuf>,
    pub video: Option<PathBuf>,
    pub backend: Option<String>,
    pub shader: Option<post::Shader>,
    pub mute: bool,
    pub bench: Option<String>,
    pub lint: bool,
    /// A replay to play back, and which part of it.
    pub replay: Option<PathBuf>,
    pub from: Option<String>,
    pub until: Option<String>,
    pub sheet: Option<PathBuf>,
    pub replays: bool,
    pub no_record: bool,
    pub store_compiled: bool,
    pub record: bool,
    pub mark_traces: bool,
    /// Open the source of this in the workshop.
    pub edit: Option<PathBuf>,
    /// Text typed in headless runs: from which frame, a letter on each.
    pub typed: Vec<(u32, String)>,
    /// Where what the player has set is kept, in a window.
    pub settings: Option<PathBuf>,
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut a = Args { fuel: 500_000_000, watch: true, frames: 60, ..Default::default() };
    let mut cart = None;
    let mut frames = None;
    fn num<T: std::str::FromStr>(flag: &str, v: Option<String>) -> Result<T, String> {
        let v = v.ok_or_else(|| format!("{flag} needs a value"))?;
        v.replace('_', "").parse().map_err(|_| format!("{flag}: invalid number '{v}'"))
    }
    let mut rest: Vec<String> = Vec::new();
    while let Some(arg) = rest.pop().or_else(|| it.next()) {
        match arg.as_str() {
            "-h" | "--help" => {
                print!("{USAGE}");
                std::process::exit(0);
            }
            "--scale" => a.scale = num::<usize>(&arg, it.next())?.clamp(1, 16),
            "--fuel" => a.fuel = num(&arg, it.next())?,
            "--seed" => a.seed = Some(num(&arg, it.next())?),
            "--no-watch" => a.watch = false,
            "--headless" => a.headless = true,
            "--frames" => frames = Some(num(&arg, it.next())?),
            "--screenshot" => a.screenshot = Some(it.next().ok_or("--screenshot needs a path")?.into()),
            "--shot-scale" => a.shot_scale = Some(num::<u32>(&arg, it.next())?.clamp(1, 16)),
            "--hold" => a.hold = input::parse_buttons(&it.next().ok_or("--hold needs buttons")?)?,
            "--at" => a.at.push(parse_at(&it.next().ok_or("--at needs FRAME:BUTTONS")?)?),
            "--mouse" => a.mouse.push(parse_mouse(&it.next().ok_or("--mouse needs FRAME:X,Y")?)?),
            "--key" => a.keys.push(parse_keys(&it.next().ok_or("--key needs FRAME:KEYS")?)?),
            "--mouse-move" => a.motion.push(parse_motion(&it.next().ok_or("--mouse-move needs FRAME:DX,DY")?)?),
            "--video" => a.video = Some(it.next().ok_or("--video needs a path")?.into()),
            "--wav" => a.wav = Some(it.next().ok_or("--wav needs a path")?.into()),
            "--mute" => a.mute = true,
            "--lint" => a.lint = true,
            "--replay" => a.replay = Some(it.next().ok_or("--replay needs a file")?.into()),
            "--from" => a.from = Some(it.next().ok_or("--from needs a frame, time or mark")?),
            "--until" => a.until = Some(it.next().ok_or("--until needs a frame, time or mark")?),
            "--sheet" => a.sheet = Some(it.next().ok_or("--sheet needs a path")?.into()),
            "--replays" => a.replays = true,
            "--store-compiled" => a.store_compiled = true,
            "--no-record" => a.no_record = true,
            "--record" => a.record = true,
            "--edit" => a.edit = Some(it.next().ok_or("--edit needs a folder or a cart")?.into()),
            "--type" => {
                let v = it.next().ok_or("--type needs FRAME:TEXT")?;
                let (f, text) = v.split_once(':').ok_or_else(|| format!("--type: expected FRAME:TEXT, got '{v}'"))?;
                a.typed.push((parse_frames("--type", f)?.0, text.to_string()));
            }
            "--mark-traces" => a.mark_traces = true,
            "--bench" => {
                a.bench = Some(String::new());
                // An optional filter word follows, unless it is a path.
                if let Some(f) = it.next() {
                    if f.starts_with('-') || std::path::Path::new(&f).exists() {
                        rest.push(f);
                    } else {
                        a.bench = Some(f);
                    }
                }
            }
            "--backend" => {
                let b = it.next().ok_or("--backend needs a name")?;
                if !BACKENDS.contains(&b.as_str()) {
                    return Err(format!("backend '{b}' is not in this build (have: {})", BACKENDS.join(", ")));
                }
                a.backend = Some(b);
            }
            "--shader" => {
                let s = it.next().ok_or("--shader needs a name")?;
                a.shader = Some(post::Shader::from_name(&s).ok_or_else(|| {
                    let names: Vec<_> = post::Shader::ALL.iter().map(|s| s.name()).collect();
                    format!("unknown shader '{s}' (expected one of {})", names.join(", "))
                })?);
            }
            s if s.starts_with('-') => return Err(format!("unknown option {s}")),
            _ if cart.is_none() => cart = Some(PathBuf::from(arg)),
            _ => return Err(format!("unexpected argument {arg}")),
        }
    }
    if let Some(c) = &cart {
        if !c.exists() {
            return Err(format!("{}: no such file or folder", c.display()));
        }
    }
    a.cart = cart;
    a.frames = frames.unwrap_or(if a.lint { 1200 } else if a.bench.is_some() { 300 } else { 60 });
    Ok(a)
}

/// Parse `N` or `N-M` into a frame range.
fn parse_frames(flag: &str, frames: &str) -> Result<(u32, u32), String> {
    let frame = |f: &str| f.trim().parse::<u32>().map_err(|_| format!("{flag}: invalid frame '{f}'"));
    Ok(match frames.split_once('-') {
        Some((lo, hi)) => (frame(lo)?, frame(hi)?),
        None => (frame(frames)?, frame(frames)?),
    })
}

/// Parse `N:BUTTONS` or `N-M:BUTTONS`.
fn parse_at(s: &str) -> Result<(u32, u32, u32), String> {
    let (frames, buttons) = s.split_once(':').ok_or_else(|| format!("--at: expected FRAME:BUTTONS, got '{s}'"))?;
    let (lo, hi) = parse_frames("--at", frames)?;
    Ok((lo, hi, input::parse_buttons(buttons)?))
}

/// Parse `N[-M]:KEY,KEY`.
fn parse_keys(s: &str) -> Result<(u32, u32, Vec<u8>), String> {
    use input::key;
    let (frames, names) = s.split_once(':').ok_or_else(|| format!("--key: expected FRAME:KEYS, got '{s}'"))?;
    let (lo, hi) = parse_frames("--key", frames)?;
    let mut keys = Vec::new();
    for n in names.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let up = n.to_ascii_uppercase();
        keys.push(match up.as_str() {
            "SPACE" => key::SPACE,
            "ENTER" => key::ENTER,
            "ESC" | "ESCAPE" => key::ESCAPE,
            "TAB" => key::TAB,
            "SHIFT" => key::SHIFT,
            "CTRL" => key::CTRL,
            "ALT" => key::ALT,
            "UP" => key::UP,
            "DOWN" => key::DOWN,
            "LEFT" => key::LEFT,
            "RIGHT" => key::RIGHT,
            "BACKSPACE" => key::BACKSPACE,
            "DELETE" => key::DELETE,
            "HOME" => key::HOME,
            "END" => key::END,
            "PGUP" => key::PAGE_UP,
            "PGDN" => key::PAGE_DOWN,
            c if c.len() > 1 && c.starts_with('F') && c[1..].parse::<u8>().is_ok_and(|n| (1..=12).contains(&n)) => key::f(c[1..].parse().unwrap()),
            c if c.len() == 1 && "/[]-=.,;".contains(c) => c.as_bytes()[0],
            c if c.len() == 1 && c.as_bytes()[0].is_ascii_alphanumeric() => c.as_bytes()[0],
            _ => return Err(format!("--key: unknown key '{n}'")),
        });
    }
    Ok((lo, hi, keys))
}

/// Parse `N[-M]:DX,DY`.
fn parse_motion(s: &str) -> Result<(u32, u32, f32, f32), String> {
    let (frames, d) = s.split_once(':').ok_or_else(|| format!("--mouse-move: expected FRAME:DX,DY, got '{s}'"))?;
    let (lo, hi) = parse_frames("--mouse-move", frames)?;
    let (dx, dy) = d.split_once(',').ok_or_else(|| format!("--mouse-move: expected DX,DY, got '{d}'"))?;
    let v = |c: &str| c.trim().parse::<f32>().map_err(|_| format!("--mouse-move: invalid number '{c}'"));
    Ok((lo, hi, v(dx)?, v(dy)?))
}

/// Parse `N[-M]:X,Y[:BUTTONS]`.
fn parse_mouse(s: &str) -> Result<MouseAt, String> {
    let mut parts = s.splitn(3, ':');
    let frames = parts.next().unwrap_or_default();
    let pos = parts.next().ok_or_else(|| format!("--mouse: expected FRAME:X,Y, got '{s}'"))?;
    let (first, last) = parse_frames("--mouse", frames)?;
    let (x, y) = pos.split_once(',').ok_or_else(|| format!("--mouse: expected X,Y, got '{pos}'"))?;
    let coord = |c: &str| c.trim().parse::<i32>().map_err(|_| format!("--mouse: invalid coordinate '{c}'"));
    let buttons = input::parse_mouse_buttons(parts.next().unwrap_or(""))?;
    Ok(MouseAt { first, last, x: coord(x)?, y: coord(y)?, buttons })
}

/// The input that `--at`, `--hold`, `--mouse` and the rest ask for on frame `f`.
fn scripted(a: &Args, f: u32, inp: &mut input::Input) {
    inp.buttons = a.at.iter().filter(|(lo, hi, _)| (*lo..=*hi).contains(&f)).fold(a.hold, |m, at| m | at.2);
    inp.mouse_buttons = 0;
    inp.mouse_inside = false;
    inp.keys = [false; 256];
    for (_, _, keys) in a.keys.iter().filter(|k| (k.0..=k.1).contains(&f)) {
        for &k in keys {
            inp.keys[k as usize] = true;
        }
    }
    for (first, text) in &a.typed {
        inp.typed.extend(f.checked_sub(*first).and_then(|i| text.chars().nth(i as usize)));
    }
    for m in a.mouse.iter().filter(|m| (m.first..=m.last).contains(&f)) {
        inp.mouse = (m.x, m.y);
        inp.mouse_inside = true;
        inp.mouse_buttons |= m.buttons;
    }
    for &(_, _, dx, dy) in a.motion.iter().filter(|m| (m.0..=m.1).contains(&f)) {
        inp.motion.0 += dx;
        inp.motion.1 += dy;
    }
}

fn run_headless(a: &Args) -> Result<(), String> {
    let opts = cart::Options { fuel: a.fuel, seed: a.seed.unwrap_or(1), persist: true, record: a.record };
    let mut sh = match &a.edit {
        Some(p) => shell::Shell::editing(p, opts, true)?,
        None => shell::Shell::new(a.cart.as_deref(), opts),
    };
    sh.patient = true;
    if let Some(b) = &mut sh.browser {
        b.wait_for_previews();
    }
    let mut sound = Vec::new();
    let mut warm = [0.0; 2];
    // Seconds in the cart, and which frame; the first has setting up to do.
    let mut slowest = (0.0, 0);
    // The most fuel an update and a draw burnt, and on which frame.
    let mut most = [(0, 0); 2];
    for f in 0..a.frames {
        if f == a.frames / 2 {
            warm = sh.spent();
        }
        if sh.error().is_some() || sh.quit {
            break;
        }
        // On the console's own screens keys are buttons too, as in a window.
        let ours = sh.browsing();
        let inp = sh.input_mut();
        inp.begin_frame();
        scripted(a, f, inp);
        if ours {
            let held = inp.buttons;
            inp.map_buttons();
            inp.buttons |= held;
        }
        // The one key of the console's own that does more than to show something.
        if inp.keyp(input::key::f(5) as u32) && sh.browser.is_some() | sh.studio.is_some() {
            sh.reload();
        }
        let (before, burnt) = (sh.spent(), sh.burnt());
        let traced = sh.cart.as_ref().map_or(0, |c| c.rt.console().traced);
        sh.frame();
        if let (true, Some(c)) = (a.mark_traces, &mut sh.cart) {
            let log = &c.rt.console().log;
            let new = c.rt.console().traced.saturating_sub(traced).min(log.len());
            for line in log.range(log.len() - new..).cloned().collect::<Vec<_>>() {
                c.rt.mark(&line);
            }
        }
        let took: f64 = sh.spent().iter().zip(before).map(|(a, b)| a - b).sum();
        if f > 0 && took > slowest.0 {
            slowest = (took, f);
        }
        for i in 0..2 {
            let used = sh.burnt()[i].saturating_sub(burnt[i]);
            if f > 0 && used > most[i].0 {
                most[i] = (used, f);
            }
        }
        let s = sh.take_audio();
        if a.wav.is_some() {
            sound.extend(s);
        }
    }
    if let Some(path) = &a.wav {
        wav::write(path, &sound)?;
        eprintln!("amigo: wrote {} ({:.2} s of sound)", path.display(), sound.len() as f32 / 2.0 / audio::RATE as f32);
    }
    let half = (a.frames - a.frames / 2).max(1) as f64 / 1000.0;
    let [update, draw] = std::array::from_fn(|i| (sh.spent()[i] - warm[i]) / half);
    let g = sh.gfx();
    if let Some(path) = &a.screenshot {
        shot::save_png(g, path, a.shot_scale.unwrap_or(1))?;
        eprintln!("amigo: wrote {}", path.display());
    }
    let what = sh.cart_path().map_or_else(|| format!("{:?}", sh.front()).to_lowercase(), |p| p.display().to_string());
    eprintln!("amigo: {what}, {}x{} {:?}, last callback used {} fuel", g.w, g.h, g.mode, sh.fuel_used());
    eprintln!("amigo: update {update:.2} ms, draw {draw:.2} ms per frame, over the last half; slowest frame {:.1} ms (number {})", slowest.0 * 1000.0, slowest.1);
    let [(update, at), (draw, on)] = most;
    let mean = sh.burnt().map(|b| b / a.frames.max(1) as u64 / 1000);
    eprintln!("amigo: fuel per frame: update {}K, at most {}K (number {at}); draw {}K, at most {}K (number {on})", mean[0], update / 1000, mean[1], draw / 1000);
    match sh.error() {
        Some(e) => Err(e.clone()),
        None => Ok(()),
    }
}

/// Moments on a sheet: this many across, and in all.
const ACROSS: u32 = 4;
const MOMENTS: u32 = 24;

/// Plays a replay as fast as it goes, and shows or tells what was asked for.
fn run_replay(a: &Args, path: &std::path::Path) -> Result<(), String> {
    let r = replay::Replay::open(path)?;
    println!("{}", r.about());
    let when = |w: &Option<String>, or: u32| w.as_ref().map_or(Ok(or), |w| r.when(w)).map(|f| f.min(r.frames));
    let (from, until) = (when(&a.from, 0)?, when(&a.until, r.frames)?);
    if from > until {
        return Err("--from is after --until".into());
    }
    let cart = a.cart.clone().unwrap_or_else(|| r.cart());
    let mut rt = cart::Runtime::again(&cart, &r);
    let fps = r.start.fps;
    let mut p = replay::Player::new(r);
    // The frames after which to look, evenly spread, from the first to the last.
    let moments: Vec<u32> = (0..MOMENTS).map(|i| from + ((until - from) as u64 * i as u64 / (MOMENTS as u64 - 1)) as u32).collect();
    let mut shots: Vec<(u32, Vec<u32>, usize, usize)> = Vec::new();
    let mut sound = Vec::new();
    let mut video = a.video.as_ref().map(|f| video::Video::new(f, fps, a.shot_scale.unwrap_or(1)));
    loop {
        if a.sheet.is_some() && moments.contains(&p.frame) {
            let g = &rt.console().gfx;
            let mut rgb = Vec::new();
            g.to_rgb(&mut rgb);
            font::draw_overlay(&mut rgb, g.w as usize, g.h as usize, 2, g.h - 8, &format!("{} ({})", replay::clock(p.frame, fps), p.frame), 0xffffff);
            shots.push((p.frame, rgb, g.w as usize, g.h as usize));
        }
        if p.frame >= until || rt.error.is_some() || !p.step(&mut rt) {
            break;
        }
        let s = rt.console_mut().audio.take();
        if (a.wav.is_some() || video.is_some()) && p.frame > from {
            sound.extend(s);
        }
        if let Some(v) = video.as_mut().filter(|_| p.frame > from) {
            v.frame(&rt.console().gfx)?;
        }
    }
    // The check of the last frame comes after it.
    if until == p.replay.frames && rt.error.is_none() {
        p.step(&mut rt);
    }
    println!("stopped after frame {} ({}); it looked {}", p.frame, replay::clock(p.frame, fps), p.verdict());
    if let Some(path) = &a.screenshot {
        shot::save_png(&rt.console().gfx, path, a.shot_scale.unwrap_or(1))?;
        println!("wrote {}", path.display());
    }
    if let Some(path) = &a.wav {
        wav::write(path, &sound)?;
        println!("wrote {} ({:.2} s of sound)", path.display(), sound.len() as f32 / 2.0 / audio::RATE as f32);
    }
    if let Some(v) = video {
        let there = p.replay.marks.iter().filter(|m| (from..until).contains(&m.0));
        v.finish(&sound, until - from, &there.map(|m| (m.0 - from, m.1.clone())).collect::<Vec<_>>())?;
        println!("wrote {}", a.video.as_ref().unwrap().display());
    }
    if let Some(path) = &a.sheet {
        let (w, h) = shots.iter().fold((1, 1), |(w, h), s| (w.max(s.2 + 2), h.max(s.3 + 2)));
        let across = ACROSS as usize;
        let mut sheet = vec![0x404040; w * across * h * shots.len().div_ceil(across)];
        for (i, (_, rgb, sw, _)) in shots.iter().enumerate() {
            for (y, row) in rgb.chunks(*sw).enumerate() {
                let at = (i / across * h + y) * w * across + i % across * w;
                sheet[at..at + sw].copy_from_slice(row);
            }
        }
        let tall = sheet.len() / (w * across);
        shot::save_rgb(&sheet, (w * across) as u32, tall as u32, path, 1)?;
        println!("wrote {}", path.display());
    }
    match &rt.error {
        Some(e) => Err(format!("the cart halted: {e}")),
        None => Ok(()),
    }
}

fn run_window(a: &Args) -> Result<(), String> {
    let backend = a.backend.as_deref().or(BACKENDS.first().copied());
    match backend {
        #[cfg(feature = "gl")]
        Some("gl") => backend_gl::run(a),
        #[cfg(feature = "minifb")]
        Some("minifb") => backend_minifb::run(a),
        _ => Err("built without a window backend (features `gl` or `minifb`); use --headless".to_string()),
    }
}

fn main() -> ExitCode {
    let mut args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("amigo: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    cart::STORE_COMPILED.store(args.store_compiled, std::sync::atomic::Ordering::Relaxed);
    let result = if args.replays {
        replay::list(args.cart.as_deref().unwrap_or(std::path::Path::new(".")))
    } else if let (Some(r), true) = (&args.replay, args.headless) {
        run_replay(&args, r)
    } else if args.lint {
        let cart = args.cart.as_deref().unwrap_or(std::path::Path::new("."));
        let own = args.hold != 0 || !(args.at.is_empty() && args.mouse.is_empty() && args.keys.is_empty() && args.motion.is_empty());
        let script = |f: u32, i: &mut input::Input| scripted(&args, f, i);
        lint::run(cart, args.fuel, args.frames, if own { Some(&script) } else { None })
    } else if let Some(f) = &args.bench {
        bench::run((!f.is_empty()).then_some(f.as_str()), args.cart.as_deref(), 1.0, args.frames, args.seed.unwrap_or(1))
    } else if args.headless {
        run_headless(&args)
    } else {
        args.settings = settings::place();
        run_window(&args)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("amigo: {e}");
            ExitCode::FAILURE
        }
    }
}
