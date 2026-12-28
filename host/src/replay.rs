//! Replays: everything a cart was told from outside, frame by frame, so that a
//! run can be played again exactly.
//!
//! A cart only gets to see its input, a seeded random number generator, a clock
//! that counts frames, and its save file. A replay holds the seed, the save as
//! it was at the start, and the input of each frame (with states loaded on the
//! way), next to a copy of the very cart it was made with.
//!
//! Windowed runs are recorded as they go: to `replays/NAME-N.replay` next to the
//! cart. The last few of each cart are kept, and all of those with marks. A mark
//! comes with the state the cart was in, so that it can be gone to at once.

use crate::cart::Runtime;
use crate::gfx::Gfx;
use crate::input::Input;
use crate::state::{Dec, Enc, R};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

/// From when the console was called Lumen; replays made since then start with it.
const MAGIC: &[u8; 8] = b"LUMENRP1";
/// Runs shorter than this many frames aren't kept, unless they have marks.
const SHORT: u32 = 300;
/// Frames between two checks of the screen, which is also how much a crash of
/// the console itself can lose.
const CHECK: u32 = 60;
/// Replays without marks that are kept for each cart.
const KEEP: usize = 30;

const IDLE: u8 = 0;
const FRAME: u8 = 1;
const STATE: u8 = 2;
const MARK: u8 = 3;
const SCREEN: u8 = 4;
const KEY: u8 = 5;

/// What went into a run besides the input.
#[derive(Clone, Debug, PartialEq)]
pub struct Start {
    pub hash: u64,
    pub seed: u64,
    pub fuel: u64,
    pub fps: u32,
    pub save: Option<Vec<u8>>,
}

// ------------------------------------------------------------------- the input

fn varint(e: &mut Enc, mut v: u32) {
    while v > 127 {
        e.u8(v as u8 | 128);
        v >>= 7;
    }
    e.u8(v as u8);
}

fn get_varint(d: &mut Dec) -> R<u32> {
    let mut v = 0;
    for i in 0..5 {
        let b = d.u8()?;
        v |= ((b & 127) as u32) << (7 * i);
        if b < 128 {
            return Ok(v);
        }
    }
    Err("replay is corrupt".into())
}

fn zigzag(v: i32) -> u32 {
    (v << 1 ^ v >> 31) as u32
}

fn unzigzag(v: u32) -> i32 {
    (v >> 1) as i32 ^ -((v & 1) as i32)
}

fn put_keys(e: &mut Enc, from: &[bool; 256], to: &[bool; 256]) {
    let turned: Vec<u8> = (0..256).filter(|&k| from[k] != to[k]).map(|k| k as u8).collect();
    varint(e, turned.len() as u32);
    e.buf.extend_from_slice(&turned);
}

fn get_keys(d: &mut Dec, keys: &mut [bool; 256]) -> R<()> {
    for _ in 0..get_varint(d)? {
        let k = d.u8()? as usize;
        keys[k] = !keys[k];
    }
    Ok(())
}

/// What a frame's input is if nothing happened since the last one.
fn expected(last: &Input) -> Input {
    let mut i = last.clone();
    i.begin_frame();
    i
}

/// Writes how `i` differs from `was`. Nothing, and `false`, if it doesn't.
fn put_input(e: &mut Enc, was: &Input, i: &Input) -> bool {
    let bits = |m: (f32, f32)| (m.0.to_bits(), m.1.to_bits());
    let differ = [
        i.keys != was.keys,
        i.buttons != was.buttons,
        i.mouse != was.mouse,
        i.mouse_buttons != was.mouse_buttons,
        i.wheel != was.wheel,
        bits(i.motion) != bits(was.motion),
        (i.mouse_inside, i.cursor, i.grab) != (was.mouse_inside, was.cursor, was.grab),
        // Seldom: on resuming from the browser, and after loading a state.
        i.prev_keys != was.prev_keys || i.prev_buttons != was.prev_buttons || i.prev_mouse_buttons != was.prev_mouse_buttons,
    ];
    let mask = differ.iter().enumerate().fold(0, |m, (n, d)| m | (*d as u8) << n);
    if mask == 0 {
        return false;
    }
    e.u8(FRAME);
    e.u8(mask);
    if differ[0] {
        put_keys(e, &was.keys, &i.keys);
    }
    if differ[1] {
        varint(e, i.buttons);
    }
    if differ[2] {
        varint(e, zigzag(i.mouse.0.wrapping_sub(was.mouse.0)));
        varint(e, zigzag(i.mouse.1.wrapping_sub(was.mouse.1)));
    }
    if differ[3] {
        varint(e, i.mouse_buttons);
    }
    if differ[4] {
        varint(e, zigzag(i.wheel));
    }
    if differ[5] {
        e.f32(i.motion.0);
        e.f32(i.motion.1);
    }
    if differ[6] {
        e.u8(i.mouse_inside as u8 | (i.cursor as u8) << 1 | (i.grab as u8) << 2);
    }
    if differ[7] {
        put_keys(e, &was.prev_keys, &i.prev_keys);
        varint(e, i.prev_buttons);
        varint(e, i.prev_mouse_buttons);
    }
    true
}

fn get_input(d: &mut Dec, mut i: Input) -> R<Input> {
    let mask = d.u8()?;
    let has = |n: u8| mask >> n & 1 == 1;
    if has(0) {
        get_keys(d, &mut i.keys)?;
    }
    if has(1) {
        i.buttons = get_varint(d)?;
    }
    if has(2) {
        i.mouse.0 = i.mouse.0.wrapping_add(unzigzag(get_varint(d)?));
        i.mouse.1 = i.mouse.1.wrapping_add(unzigzag(get_varint(d)?));
    }
    if has(3) {
        i.mouse_buttons = get_varint(d)?;
    }
    if has(4) {
        i.wheel = unzigzag(get_varint(d)?);
    }
    if has(5) {
        i.motion = (d.f32()?, d.f32()?);
    }
    if has(6) {
        let b = d.u8()?;
        (i.mouse_inside, i.cursor, i.grab) = (b & 1 != 0, b & 2 != 0, b & 4 != 0);
    }
    if has(7) {
        get_keys(d, &mut i.prev_keys)?;
        i.prev_buttons = get_varint(d)?;
        i.prev_mouse_buttons = get_varint(d)?;
    }
    Ok(i)
}

/// A number that tells one screen from another.
fn look(g: &Gfx) -> u64 {
    let mut rgb = Vec::new();
    g.to_rgb(&mut rgb);
    rgb.iter().fold(g.w as u64, |h, &p| (h ^ p as u64).wrapping_mul(0x100000001b3).rotate_left(23))
}

/// All that a cart was at some moment, packed: its state, and its save file.
#[derive(Clone)]
pub struct Moment(Vec<u8>);

impl Moment {
    pub fn of(rt: &Runtime) -> R<Moment> {
        let mut e = Enc::default();
        e.bool(rt.saved().is_some());
        e.bytes(rt.saved().as_deref().unwrap_or_default());
        e.buf.extend(rt.snapshot()?);
        // There is a frame to be ready in time.
        let mut z = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::fast());
        z.write_all(&e.buf).and_then(|()| z.finish()).map(Moment).map_err(|e| e.to_string())
    }

    pub fn size(&self) -> usize {
        self.0.len()
    }

    /// Puts the cart back to how it was then. Only for one that replays: its
    /// save file isn't on the disk.
    fn put_back(&self, rt: &mut Runtime) -> R<()> {
        let mut data = Vec::new();
        flate2::read::DeflateDecoder::new(&self.0[..]).read_to_end(&mut data).map_err(|e| e.to_string())?;
        let mut d = Dec::new(&data);
        let (has, save) = (d.bool()?, d.bytes()?.to_vec());
        rt.restore(d.rest())?;
        rt.set_saved(has.then_some(save));
        Ok(())
    }
}

// ------------------------------------------------------------------- recording

/// Where a mark went.
#[derive(Clone, Debug, PartialEq)]
pub struct Marked {
    pub replay: String,
    pub mark: u32,
    pub frame: u32,
    pub fps: u32,
}

pub struct Recorder {
    start: Start,
    cart: PathBuf,
    /// The cart's code, until it has been written down.
    code: Vec<u8>,
    enc: Enc,
    last: Input,
    idle: u32,
    pub frame: u32,
    marks: u32,
    file: Option<(std::fs::File, PathBuf)>,
    /// Writing failed: say so once, and leave it.
    off: bool,
}

impl Recorder {
    pub fn new(cart: &Path, code: Vec<u8>, start: Start) -> Recorder {
        Recorder {
            start,
            cart: cart.to_path_buf(),
            code,
            enc: Enc::default(),
            last: Input::default(),
            idle: 0,
            frame: 0,
            marks: 0,
            file: None,
            off: false,
        }
    }

    pub fn fps(&self) -> u32 {
        self.start.fps
    }

    /// The name of the replay, once it has one.
    pub fn name(&self) -> Option<String> {
        self.file.as_ref().map(|f| stem(&f.1))
    }

    /// Notes the input of the frame that is about to run.
    pub fn input(&mut self, i: &Input) {
        if self.off {
            return;
        }
        let was = expected(&self.last);
        let mut change = Enc::default();
        if put_input(&mut change, &was, i) {
            self.settle();
            self.enc.buf.extend_from_slice(&change.buf);
        } else {
            self.idle += 1;
        }
        self.last = i.clone();
        self.frame += 1;
    }

    /// Call after each frame.
    pub fn ran(&mut self, g: &Gfx) {
        if self.off || !self.frame.is_multiple_of(CHECK) {
            return;
        }
        self.settle();
        self.enc.u8(SCREEN);
        self.enc.u64(look(g));
        if self.frame >= SHORT || self.file.is_some() {
            self.flush();
        }
    }

    /// Notes that a save state was loaded.
    pub fn state(&mut self, data: &[u8]) {
        if !self.off {
            self.settle();
            self.enc.u8(STATE);
            self.enc.bytes(data);
        }
    }

    /// Marks the present moment, at which the cart was like this.
    pub fn mark(&mut self, what: &str, now: Option<Moment>) -> Option<Marked> {
        self.settle();
        self.enc.u8(MARK);
        self.enc.str(what);
        if let Some(now) = now {
            self.enc.u8(KEY);
            self.enc.bytes(&now.0);
        }
        self.marks += 1;
        self.flush();
        Some(Marked { replay: self.name()?, mark: self.marks, frame: self.frame, fps: self.start.fps })
    }

    fn settle(&mut self) {
        if self.idle > 0 {
            self.enc.u8(IDLE);
            varint(&mut self.enc, self.idle);
            self.idle = 0;
        }
    }

    /// Writes down what there is so far.
    pub fn flush(&mut self) {
        if self.off {
            return;
        }
        self.settle();
        if let Err(e) = self.write() {
            eprintln!("amigo: can't record a replay: {e}");
            self.off = true;
            self.enc.buf = Vec::new();
        }
    }

    fn write(&mut self) -> R<()> {
        if self.file.is_none() {
            self.file = Some(self.create()?);
        }
        let Some((f, _)) = &mut self.file else { return Ok(()) };
        f.write_all(&self.enc.buf).map_err(|e| e.to_string())?;
        self.enc.buf.clear();
        Ok(())
    }

    fn create(&mut self) -> R<(std::fs::File, PathBuf)> {
        let dir = self.cart.parent().unwrap_or(Path::new("")).join("replays");
        let name = stem(&self.cart);
        let fail = |e: std::io::Error| format!("{}: {e}", dir.display());
        std::fs::create_dir_all(&dir).map_err(fail)?;
        let code = code_path(&dir, &name, self.start.hash);
        if !code.exists() {
            // Under another name first, so that there is never half a cart.
            let part = dir.join(format!("{name}-{}.part", std::process::id()));
            std::fs::write(&part, &self.code).and_then(|()| std::fs::rename(&part, &code)).map_err(fail)?;
        }
        self.code = Vec::new();
        tidy(&dir, &name);
        let mut n = numbered(&dir, &name).last().map_or(1, |l| l.0 + 1);
        let (mut f, path) = loop {
            let path = dir.join(format!("{name}-{n}.replay"));
            match std::fs::OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(f) => break (f, path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => n += 1,
                Err(e) => return Err(fail(e)),
            }
        };
        let mut e = Enc::default();
        e.buf.extend_from_slice(MAGIC);
        let s = &self.start;
        e.str(&name);
        e.u64(s.hash);
        e.u64(s.seed);
        e.u64(s.fuel);
        e.u32(s.fps);
        e.bool(s.save.is_some());
        e.bytes(s.save.as_deref().unwrap_or_default());
        f.write_all(&e.buf).map_err(|e| e.to_string())?;
        Ok((f, path))
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        if self.file.is_some() || self.frame >= SHORT {
            self.flush();
        }
    }
}

fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}

/// Where the cart of a replay is kept. Not a `.wasm`, or the browser lists it.
fn code_path(dir: &Path, name: &str, hash: u64) -> PathBuf {
    dir.join(format!("{name}-{hash:016x}.cart"))
}

/// The replays of a cart in a folder, by number.
fn numbered(dir: &Path, name: &str) -> Vec<(u32, PathBuf)> {
    let mut found: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "replay"))
        .filter_map(|p| Some((stem(&p).strip_prefix(name)?.strip_prefix('-')?.parse().ok()?, p)))
        .collect();
    found.sort();
    found
}

/// Makes room for one more: drops the oldest replays that have no marks, and
/// the carts that no replay needs any more. Leaves alone what it can't read.
fn tidy(dir: &Path, name: &str) {
    let all: Vec<_> = numbered(dir, name).into_iter().map(|(_, p)| (Replay::open(&p), p)).collect();
    if all.iter().any(|(r, _)| r.is_err()) {
        return;
    }
    let plain: Vec<_> = all.iter().filter_map(|(r, p)| r.as_ref().ok().filter(|r| r.marks.is_empty()).map(|r| (r, p))).collect();
    let old = &plain[..(plain.len() + 1).saturating_sub(KEEP)];
    for (r, p) in old {
        let code = code_path(dir, name, r.start.hash);
        let gone = |q: &PathBuf| old.iter().any(|o| o.1 == q);
        if std::fs::remove_file(p).is_ok() && !all.iter().any(|(o, q)| !gone(q) && o.as_ref().is_ok_and(|o| o.start.hash == r.start.hash)) {
            std::fs::remove_file(code).ok();
        }
    }
}

// --------------------------------------------------------------------- playing

#[derive(Clone)]
enum Event {
    Idle(u32),
    Frame(Box<Input>),
    State(Vec<u8>),
    Screen(u64),
}

#[derive(Clone)]
pub struct Replay {
    pub name: String,
    pub path: PathBuf,
    pub start: Start,
    events: Vec<Event>,
    pub frames: u32,
    /// After how many frames, and what for.
    pub marks: Vec<(u32, String)>,
    /// Places to start from that came with it.
    pub keys: Vec<Key>,
}

/// A place in a replay to go on from.
#[derive(Clone)]
pub struct Key {
    pub frame: u32,
    at: usize,
    idle: u32,
    last: Input,
    strayed: Option<u32>,
    pub now: Moment,
}

impl Replay {
    pub fn open(path: &Path) -> R<Replay> {
        let data = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        Replay::parse(path, &data).map_err(|e| format!("{}: {e}", path.display()))
    }

    fn parse(path: &Path, data: &[u8]) -> R<Replay> {
        if data.get(..8) != Some(&MAGIC[..]) {
            return Err("not an Amigo replay".into());
        }
        let mut d = Dec::new(&data[8..]);
        let name = d.str()?;
        let (hash, seed, fuel, fps) = (d.u64()?, d.u64()?, d.u64()?, d.u32()?);
        let (has, save) = (d.bool()?, d.bytes()?.to_vec());
        let start = Start { hash, seed, fuel, fps: fps.max(1), save: has.then_some(save) };
        let mut r = Replay { name, path: path.to_path_buf(), start, events: Vec::new(), frames: 0, marks: Vec::new(), keys: Vec::new() };
        let mut last = Input::default();
        // A run that was cut short ends in the middle of something.
        while let Ok(tag) = d.u8() {
            let mut next = || -> R<Option<Event>> {
                Ok(Some(match tag {
                    IDLE => Event::Idle(get_varint(&mut d)?),
                    FRAME => Event::Frame(Box::new(get_input(&mut d, expected(&last))?)),
                    STATE => Event::State(d.bytes()?.to_vec()),
                    SCREEN => Event::Screen(d.u64()?),
                    MARK => {
                        r.marks.push((r.frames, d.str()?));
                        return Ok(None);
                    }
                    KEY => {
                        let now = Moment(d.bytes()?.to_vec());
                        r.keys.push(Key { frame: r.frames, at: r.events.len(), idle: 0, last: last.clone(), strayed: None, now });
                        return Ok(None);
                    }
                    _ => return Err("replay is corrupt".into()),
                }))
            };
            let event = match next() {
                Ok(Some(e)) => e,
                Ok(None) => continue,
                Err(_) if tag <= KEY => break,
                Err(e) => return Err(e),
            };
            match &event {
                Event::Idle(n) => {
                    r.frames += n;
                    last = expected(&last);
                    if *n > 1 {
                        last = expected(&last);
                    }
                }
                Event::Frame(i) => {
                    r.frames += 1;
                    last = (**i).clone();
                }
                _ => {}
            }
            r.events.push(event);
        }
        Ok(r)
    }

    /// The copy of the cart it was made with.
    pub fn cart(&self) -> PathBuf {
        code_path(self.path.parent().unwrap_or(Path::new("")), &self.name, self.start.hash)
    }

    /// A frame, from `900`, `1:02`, `62.5s` or `mark2`.
    pub fn when(&self, s: &str) -> R<u32> {
        let fps = self.start.fps as f64;
        if let Some(n) = s.strip_prefix("mark") {
            let n: usize = n.parse().map_err(|_| format!("'{s}' isn't a mark: say mark1, mark2..."))?;
            let m = n.checked_sub(1).and_then(|n| self.marks.get(n));
            return m.map(|m| m.0).ok_or(format!("{} has {} marks", stem(&self.path), self.marks.len()));
        }
        let bad = || format!("'{s}' isn't a time: say a frame, 1:02, 62.5s or mark1");
        let secs = |s: &str| s.parse::<f64>().ok().filter(|v| (0.0..1e6).contains(v)).ok_or_else(bad);
        if let Some((m, s)) = s.split_once(':') {
            return Ok(((secs(m)? * 60.0 + secs(s)?) * fps).round() as u32);
        }
        match s.strip_suffix('s') {
            Some(v) => Ok((secs(v)? * fps).round() as u32),
            None => s.parse().map_err(|_| bad()),
        }
    }

    /// A line or more about it.
    pub fn about(&self) -> String {
        let mut s = format!("{}: {}, {} frames", self.path.display(), clock(self.frames, self.start.fps), self.frames);
        for (n, (f, what)) in self.marks.iter().enumerate() {
            s += &format!("\n    mark{} at {} (frame {f}){}{what}", n + 1, clock(*f, self.start.fps), if what.is_empty() { "" } else { ": " });
        }
        s
    }
}

/// Frames as minutes and seconds.
pub fn clock(frames: u32, fps: u32) -> String {
    let t = frames as u64 * 10 / fps.max(1) as u64;
    format!("{}:{:02}.{}", t / 600, t / 10 % 60, t % 10)
}

/// Plays a replay into a cart started with [`Runtime::again`].
pub struct Player {
    pub replay: Replay,
    at: usize,
    idle: u32,
    last: Input,
    pub frame: u32,
    /// The first frame by which the screen was not as it had been.
    pub strayed: Option<u32>,
}

impl Player {
    pub fn new(replay: Replay) -> Player {
        Player { replay, at: 0, idle: 0, last: Input::default(), frame: 0, strayed: None }
    }

    /// Runs the next frame. False once there are none left.
    pub fn step(&mut self, rt: &mut Runtime) -> bool {
        while self.idle == 0 {
            let Some(e) = self.replay.events.get(self.at) else { return false };
            self.at += 1;
            match e {
                Event::Idle(n) => self.idle = *n,
                Event::Frame(i) => {
                    self.last = (**i).clone();
                    return self.run(rt);
                }
                Event::State(s) => {
                    if rt.restore(s).is_err() {
                        self.strayed.get_or_insert(self.frame);
                    }
                }
                Event::Screen(h) => {
                    if self.strayed.is_none() && look(&rt.console().gfx) != *h {
                        self.strayed = Some(self.frame);
                    }
                }
            }
        }
        self.idle -= 1;
        self.last = expected(&self.last);
        self.run(rt)
    }

    fn run(&mut self, rt: &mut Runtime) -> bool {
        rt.console_mut().input = self.last.clone();
        rt.frame();
        self.frame += 1;
        true
    }

    /// This place, to come back to.
    pub fn key(&self, rt: &Runtime) -> R<Key> {
        Ok(Key { frame: self.frame, at: self.at, idle: self.idle, last: self.last.clone(), strayed: self.strayed, now: Moment::of(rt)? })
    }

    /// Goes to another place. Stays where it was if the cart is not the one
    /// that was there.
    pub fn jump(&mut self, rt: &mut Runtime, k: &Key) -> R<()> {
        k.now.put_back(rt)?;
        (self.frame, self.at, self.idle, self.last) = (k.frame, k.at, k.idle, k.last.clone());
        // Going back undoes no straying before that.
        self.strayed = k.strayed.or(self.strayed.filter(|f| *f <= k.frame));
        Ok(())
    }

    /// Whether there are frames left.
    pub fn over(&self) -> bool {
        self.frame >= self.replay.frames
    }

    /// Whether all that was checked so far looked as it had, in words.
    pub fn verdict(&self) -> String {
        match self.strayed {
            None => "the same as when it was recorded".into(),
            Some(f) => format!("DIFFERENT from when it was recorded, by frame {f} ({})", clock(f, self.replay.start.fps)),
        }
    }
}

/// The replays in a folder and those below it, and when they were made, newest
/// last.
pub fn find(dir: &Path) -> Vec<(SystemTime, PathBuf)> {
    let mut found = Vec::new();
    let mut todo = vec![(dir.to_path_buf(), 0)];
    while let Some((d, deep)) = todo.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let (p, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                if deep < 5 && !name.starts_with('.') && name != "target" && name != "node_modules" {
                    todo.push((p, deep + 1));
                }
            } else if p.extension().is_some_and(|x| x == "replay") {
                found.push((e.metadata().and_then(|m| m.modified()).unwrap_or(SystemTime::UNIX_EPOCH), p));
            }
        }
    }
    found.sort();
    found
}

/// How long ago that was, in words.
pub fn ago(when: SystemTime) -> String {
    match when.elapsed().map_or(0, |t| t.as_secs() / 60) {
        m @ 0..120 => format!("{m} min ago"),
        m @ 120..2880 => format!("{} h ago", m / 60),
        m => format!("{} days ago", m / 1440),
    }
}

/// Prints what replays there are in a folder and those below it, newest last.
pub fn list(dir: &Path) -> R<()> {
    std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let found = find(dir);
    for (when, p) in &found {
        match Replay::open(p) {
            Ok(r) => println!("{}  {}", ago(*when), r.about()),
            Err(e) => println!("{e}"),
        }
    }
    if found.is_empty() {
        println!("no replays in {}", dir.display());
    }
    Ok(())
}

#[cfg(test)]
#[path = "replay_tests.rs"]
mod tests;
