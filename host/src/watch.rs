//! Watching a replay in a window: a time line to go along, by keys or by mouse.
//!
//! A cart can only be run forwards, so going back means going to a moment that
//! was kept and running on from there. Another thread plays the replay ahead of
//! whoever watches, as fast as it goes, and keeps a moment every few seconds.

use crate::font::{self, FONT_MICRO};
use crate::input::key;
use crate::replay::{clock, Key, Player, Replay};
use crate::shell::Cart;
use crate::cart::Runtime;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Seconds between two moments, to begin with, and how many bytes they may
/// come to before every other one goes.
const EVERY: u32 = 5;
const ROOM: usize = 256 << 20;
const SPEEDS: [f64; 6] = [0.25, 0.5, 1.0, 2.0, 4.0, 8.0];
const NORMAL: usize = 2;
/// How long the time line stays after it was last used.
const LINGER: Duration = Duration::from_millis(2500);
/// How long looking for a place may take out of each frame.
pub const SLICE: Duration = Duration::from_millis(13);
/// Seconds that LEFT and RIGHT go, and with SHIFT.
const STEP: [f64; 2] = [5.0, 30.0];
/// The time line's height, without and with the line of help.
const TALL: [i32; 2] = [15, 23];
const EDGE: i32 = 4;
const HELP: &str = "SPACE PLAY  < > 5S  UP/DOWN SPEED  PGUP/PGDN MARKS  ENTER PLAY ON  ESC LIST";

pub struct Deck {
    /// Which replay it is about.
    pub path: PathBuf,
    /// Places to start from, in order.
    keys: Vec<Key>,
    ahead: Option<Receiver<Key>>,
    /// How far the other thread has got, and the frames between two moments.
    reached: Arc<AtomicU32>,
    every: Arc<AtomicU32>,
    speed: usize,
    /// The frame it is on its way to.
    goal: Option<u32>,
    used: Option<Instant>,
    held: u32,
    dragging: bool,
}

/// What the keys asked for that is not the deck's to do.
#[derive(Debug, PartialEq)]
pub enum Wish {
    None,
    Pause,
    /// To take over and play.
    Take,
    List,
}

impl Deck {
    pub fn new(cart: &Cart, film: &Player) -> Deck {
        let r = film.replay.clone();
        let every = Arc::new(AtomicU32::new(EVERY * r.start.fps));
        let reached = Arc::new(AtomicU32::new(0));
        let mut keys: Vec<Key> = film.key(&cart.rt).into_iter().collect();
        keys.extend(r.keys.iter().cloned());
        keys.sort_by_key(|k| k.frame);
        let mut d = Deck { path: r.path.clone(), keys, ahead: None, reached: reached.clone(), every: every.clone(), speed: NORMAL, goal: None, used: Some(Instant::now()), held: 0, dragging: false };
        let path = cart.path.clone();
        // With a little room, so that no more are made than get used.
        let (tx, rx) = sync_channel(2);
        d.ahead = Some(rx);
        std::thread::spawn(move || {
            let mut rt = Runtime::again(&path, &r);
            rt.console_mut().quiet = true;
            let mut p = Player::new(r);
            let mut next = 0;
            loop {
                if p.frame >= next {
                    let Ok(k) = p.key(&rt) else { return };
                    if tx.send(k).is_err() {
                        return; // nobody watches any more
                    }
                    next = p.frame + every.load(Ordering::Relaxed);
                }
                if rt.error.is_some() || !p.step(&mut rt) {
                    reached.store(u32::MAX, Ordering::Relaxed);
                    return;
                }
                rt.console_mut().audio.take();
                reached.store(p.frame, Ordering::Relaxed);
            }
        });
        d
    }

    /// Frames for each one that real time asks for.
    pub fn speed(&self) -> f64 {
        SPEEDS[self.speed]
    }

    pub fn seeking(&self) -> bool {
        self.goal.is_some()
    }

    /// Whether the time line is to be seen, and with it the pointer.
    pub fn shown(&self) -> bool {
        self.goal.is_some() || self.dragging || self.used.is_some_and(|t| t.elapsed() < LINGER)
    }

    pub fn show(&mut self) {
        self.used = Some(Instant::now());
    }

    /// Takes in what the other thread has kept.
    fn poll(&mut self) {
        let Some(rx) = &self.ahead else { return };
        while let Ok(k) = rx.try_recv() {
            let i = self.keys.partition_point(|o| o.frame < k.frame);
            if self.keys.get(i).is_none_or(|o| o.frame != k.frame) {
                self.keys.insert(i, k);
            }
        }
        if self.keys.iter().map(|k| k.now.size()).sum::<usize>() > ROOM {
            let mut n = 0;
            self.keys.retain(|_| {
                n += 1;
                n % 2 == 1
            });
            let e = self.every.load(Ordering::Relaxed);
            self.every.store(e.saturating_mul(2), Ordering::Relaxed);
        }
    }

    pub fn go(&mut self, frame: u32, r: &Replay) {
        self.goal = Some(frame.min(r.frames));
        self.show();
    }

    /// Reads the keys that go down, and those held. `screen` is how big the
    /// picture is and `mouse` where the pointer is on it.
    pub fn keys(&mut self, film: &Player, down: &[bool; 256], before: &[bool; 256], screen: (i32, i32), mouse: Option<(i32, i32)>, click: [bool; 2]) -> Wish {
        let r = &film.replay;
        let hit = |k: u8| down[k as usize] && !before[k as usize];
        let here = self.goal.unwrap_or(film.frame);
        let secs = |s: f64| (s * r.start.fps as f64) as i64;
        // Ctrl with a letter is the console's.
        if down[key::CTRL as usize] {
            return Wish::None;
        }
        let way = down[key::RIGHT as usize] as i64 - down[key::LEFT as usize] as i64;
        self.held = if way == 0 { 0 } else { self.held + 1 };
        if way != 0 && (self.held == 1 || self.held > 20 && self.held.is_multiple_of(6)) {
            let to = here as i64 + way * secs(STEP[down[key::SHIFT as usize] as usize]);
            self.go(to.max(0) as u32, r);
        }
        let marks = r.marks.iter().map(|m| m.0);
        if hit(key::PAGE_DOWN) {
            if let Some(m) = marks.clone().find(|m| *m > here) {
                self.go(m, r);
            }
        }
        if hit(key::PAGE_UP) {
            // A second past a mark, one still means the mark before it.
            self.go(marks.rev().find(|m| (*m as i64) < here as i64 - secs(1.0)).unwrap_or(0), r);
        }
        if hit(key::HOME) {
            self.go(0, r);
        }
        if hit(key::END) {
            self.go(r.frames, r);
        }
        let faster = hit(key::UP) as usize;
        if faster + hit(key::DOWN) as usize == 1 {
            self.speed = (self.speed + 2 * faster).saturating_sub(1).min(SPEEDS.len() - 1);
            self.show();
        }
        if let Some((x, y)) = mouse {
            let on = y >= screen.1 - TALL[1] && self.shown();
            self.dragging = click[0] && (self.dragging || on && !click[1]);
            if self.dragging {
                let k = (x - EDGE) as f64 / (screen.0 - 2 * EDGE).max(1) as f64;
                self.go((k.clamp(0.0, 1.0) * r.frames as f64) as u32, r);
            } else if click[0] && !click[1] {
                return Wish::Pause;
            }
        }
        if hit(key::ESCAPE) {
            Wish::List
        } else if hit(key::ENTER) {
            Wish::Take
        } else if hit(key::SPACE) {
            Wish::Pause
        } else {
            Wish::None
        }
    }

    /// Gets closer to where it is going, for as long as there is time.
    pub fn seek(&mut self, c: &mut Cart) {
        self.poll();
        let (Some(goal), Some(film)) = (self.goal, &mut c.film) else { return };
        self.show();
        let n = self.keys.partition_point(|k| k.frame <= goal);
        if let Some(k) = self.keys[..n].last().filter(|k| goal < film.frame || k.frame > film.frame) {
            if let Err(e) = film.jump(&mut c.rt, k) {
                eprintln!("lumen: can't go there: {e}");
                // Another build of the cart: it has to get there by itself.
                self.keys.retain(|k| k.frame == 0);
            }
        }
        let t = Instant::now();
        while film.frame < goal && t.elapsed() < SLICE {
            if !film.step(&mut c.rt) {
                break;
            }
            c.rt.console_mut().audio.take();
        }
        if film.frame >= goal || film.over() || n == 0 {
            self.goal = None;
        }
    }

    /// Draws the time line over the picture.
    pub fn draw(&self, film: &Player, paused: bool, buf: &mut [u32], w: i32, h: i32) {
        let r = &film.replay;
        let fps = r.start.fps;
        let help = paused && self.goal.is_none() && font::measure(FONT_MICRO, HELP).0 <= w - 2 * EDGE;
        let top = h - TALL[help as usize];
        for y in top.max(0)..h {
            for p in &mut buf[(y * w) as usize..((y + 1) * w) as usize] {
                *p = (*p >> 2 & 0x3F3F3F) + 0x06060C;
            }
        }
        let mut say = |x: i32, y: i32, s: &str, c: u32| font::draw_overlay(buf, w as usize, h as usize, x, y, s, c);
        let at = self.goal.unwrap_or(film.frame);
        let mut s = format!("{} / {}", clock(at, fps), clock(r.frames, fps));
        if self.speed != NORMAL {
            s += &format!("  X{}", SPEEDS[self.speed]);
        }
        say(EDGE, top + 2, &s, 0xFFF6E0);
        let right = if self.goal.is_some() {
            format!("ON THE WAY: {}", clock(film.frame, fps))
        } else {
            let last = r.marks.iter().enumerate().rev().find(|(_, m)| m.0 <= at);
            last.map_or(String::new(), |(n, m)| if m.1.is_empty() { format!("MARK {}", n + 1) } else { m.1.to_uppercase() })
        };
        let room = (w - 3 * EDGE - font::measure(FONT_MICRO, &s).0) / 4;
        let right: String = right.chars().take(room.max(0) as usize).collect();
        say(w - EDGE - font::measure(FONT_MICRO, &right).0, top + 2, &right, 0xFFD166);
        if help {
            say(EDGE, h - 8, HELP, 0x8A8FA8);
        }
        let x = |f: u32| EDGE + (f.min(r.frames) as i64 * (w - 2 * EDGE - 1) as i64 / r.frames.max(1) as i64) as i32;
        let mut bar = |a: i32, b: i32, up: i32, c: u32| {
            for y in (top + 10 - up).max(0)..(top + 12 + up).min(h) {
                for x in a.max(0)..(b + 1).min(w) {
                    buf[(y * w + x) as usize] = c;
                }
            }
        };
        bar(EDGE, w - EDGE - 1, 0, 0x33364E);
        bar(EDGE, x(self.reached.load(Ordering::Relaxed)), 0, 0x5A5E7C);
        bar(EDGE, x(film.frame), 0, 0x2E8BC0);
        for (f, _) in &r.marks {
            bar(x(*f), x(*f), 1, 0xFFD166);
        }
        bar(x(at) - 1, x(at) + 1, 1, 0xFFF6E0);
    }

    /// How much of the picture's foot it takes.
    pub fn tall(&self) -> i32 {
        TALL[1]
    }
}
