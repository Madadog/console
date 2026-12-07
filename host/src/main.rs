//! Lumen — a small fantasy console that runs WebAssembly carts.

// Drawing calls naturally take many coordinates.
#![allow(clippy::too_many_arguments)]
// Keyboard mapping and overlays are only used by the window frontend.
#![cfg_attr(not(feature = "window"), allow(dead_code))]

mod audio;
mod browser;
mod cart;
mod font;
mod gfx;
mod input;
mod shell;
mod shot;
mod state;
#[cfg(feature = "window")]
mod window;

use std::path::PathBuf;
use std::process::ExitCode;

const USAGE: &str = "\
lumen — a fantasy console for WebAssembly carts

USAGE:
    lumen [OPTIONS] [CART.wasm | CART.wat | FOLDER]

With no cart, lumen opens a cart browser on the current folder (or on FOLDER),
listing every .wasm and .wat file below it. Esc in a cart returns to the list.

OPTIONS:
    --scale N           initial window scale (default 3)
    --fuel N            instruction budget per callback (default 500000000)
    --seed N            random seed (default: time-based; 1 in headless mode)
    --no-watch          don't reload the cart when the file changes
    --headless          run without a window
    --frames N          frames to run in headless mode (default 60)
    --screenshot FILE   headless: save a PNG of the final frame
    --shot-scale N      integer upscale for screenshots (default 1 headless, 2 in window)
    --hold BUTTONS      headless: buttons held all run, e.g. RIGHT,A
    --at N[-M]:BUTTONS  headless: press buttons on frame N (or frames N..=M);
                        repeatable, e.g. --at 10:A --at 40-90:RIGHT,A
    -h, --help          show this help

KEYS (window):
    arrows        d-pad          Z / Space   A        X   B
    A             X              S           Y
    Enter         START          Tab         SELECT
    F5 reload cart / rescan   F10 perf overlay   F12 screenshot
    Esc back to the browser   Ctrl+Q quit
";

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
}

fn parse_args() -> Result<Args, String> {
    let mut it = std::env::args().skip(1);
    let mut a = Args {
        cart: None,
        scale: 3,
        fuel: 500_000_000,
        seed: None,
        watch: true,
        headless: false,
        frames: 60,
        screenshot: None,
        shot_scale: None,
        hold: 0,
        at: Vec::new(),
    };
    let mut cart = None;
    fn num<T: std::str::FromStr>(flag: &str, v: Option<String>) -> Result<T, String> {
        let v = v.ok_or_else(|| format!("{flag} needs a value"))?;
        v.replace('_', "").parse().map_err(|_| format!("{flag}: invalid number '{v}'"))
    }
    while let Some(arg) = it.next() {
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
            "--frames" => a.frames = num(&arg, it.next())?,
            "--screenshot" => a.screenshot = Some(it.next().ok_or("--screenshot needs a path")?.into()),
            "--shot-scale" => a.shot_scale = Some(num::<u32>(&arg, it.next())?.clamp(1, 16)),
            "--hold" => a.hold = input::parse_buttons(&it.next().ok_or("--hold needs buttons")?)?,
            "--at" => a.at.push(parse_at(&it.next().ok_or("--at needs FRAME:BUTTONS")?)?),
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
    Ok(a)
}

/// Parse `N:BUTTONS` or `N-M:BUTTONS`.
fn parse_at(s: &str) -> Result<(u32, u32, u32), String> {
    let (frames, buttons) = s.split_once(':').ok_or_else(|| format!("--at: expected FRAME:BUTTONS, got '{s}'"))?;
    let frame = |f: &str| f.trim().parse::<u32>().map_err(|_| format!("--at: invalid frame '{f}'"));
    let (lo, hi) = match frames.split_once('-') {
        Some((lo, hi)) => (frame(lo)?, frame(hi)?),
        None => (frame(frames)?, frame(frames)?),
    };
    Ok((lo, hi, input::parse_buttons(buttons)?))
}

fn run_headless(a: &Args) -> Result<(), String> {
    let opts = cart::Options { fuel: a.fuel, seed: a.seed.unwrap_or(1), persist: true };
    let mut sh = shell::Shell::new(a.cart.as_deref(), opts);
    if let Some(b) = &mut sh.browser {
        b.wait_for_previews();
    }
    for f in 0..a.frames {
        if sh.error().is_some() || sh.quit {
            break;
        }
        let inp = sh.input_mut();
        inp.begin_frame();
        inp.buttons = a.at.iter().filter(|(lo, hi, _)| (*lo..=*hi).contains(&f)).fold(a.hold, |m, at| m | at.2);
        sh.frame();
    }
    let g = sh.gfx();
    if let Some(path) = &a.screenshot {
        shot::save_png(g, path, a.shot_scale.unwrap_or(1))?;
        eprintln!("lumen: wrote {}", path.display());
    }
    let what = sh.cart_path().map_or("browser".to_string(), |p| p.display().to_string());
    eprintln!("lumen: {what}, {}x{} {:?}, last callback used {} fuel", g.w, g.h, g.mode, sh.fuel_used());
    match sh.error() {
        Some(e) => Err(e.clone()),
        None => Ok(()),
    }
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("lumen: {e}\n\n{USAGE}");
            return ExitCode::from(2);
        }
    };
    let result = if args.headless {
        run_headless(&args)
    } else {
        #[cfg(feature = "window")]
        {
            window::run(&args)
        }
        #[cfg(not(feature = "window"))]
        {
            Err("built without the `window` feature; use --headless".to_string())
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("lumen: {e}");
            ExitCode::FAILURE
        }
    }
}
