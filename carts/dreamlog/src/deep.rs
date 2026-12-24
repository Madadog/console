//! What is under the dreams: three places that aren't in the log, how each is
//! found, and what is at the bottom of it. No console calls.
//!
//! A pencil doesn't work down here. Each place has a rule of its own instead:
//!
//! * LOWER GROUND ([`dark`]): the light goes off if you stand still. Some of
//!   the floor is only there with it on, and some only with it off.
//! * THE EXCHANGE ([`line`]): you pay out a cord behind you, and nothing gets
//!   over a cord, you included.
//! * TRIPLICATE ([`copies`]): hand a sheet in and it is all done again, with
//!   you in it as you were.
//!
//! A place is a list of rooms, one screen each. The last three are whatever
//! lives there, and it has to be beaten in all three. You don't wake from
//! here, it's too far down: a room lost is begun again; and one of the last
//! three, all three (unless it is gentle).

pub mod copies;
pub mod dark;
pub mod line;

use crate::sim::{Input, Walker};
use crate::world::{middle, TS};

pub const RW: i32 = 20;
pub const RH: i32 = 11;
/// Rooms before the last three.
pub const BEFORE: [usize; 3] = [4, 4, 4];
/// Frames from losing a room to being back at the start of it.
pub const AGAIN: u32 = 56;

/// How long you have to stand in the stairwell, by the drop; and with your
/// breath held, at the radio. Frames.
pub const DOWN_AFTER: i32 = 17 * 60;
pub const TUNED_AFTER: i32 = 13 * 60;

pub type Rows = [&'static str; RH as usize];

/// A screen of tiles, as it was typed.
#[derive(Clone, Debug)]
pub struct Room {
    cells: [u8; (RW * RH) as usize],
}

impl Room {
    pub fn read(rows: &Rows) -> Room {
        let mut cells = [b'#'; (RW * RH) as usize];
        for (y, r) in rows.iter().enumerate() {
            assert!(r.len() == RW as usize, "a row of {}: {r}", r.len());
            cells[y * RW as usize..][..RW as usize].copy_from_slice(r.as_bytes());
        }
        Room { cells }
    }
    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= RW || y >= RH { b'#' } else { self.cells[(y * RW + x) as usize] }
    }
    pub fn all(&self, c: u8) -> Vec<(i32, i32)> {
        (0..RW * RH).filter(|&i| self.cells[i as usize] == c).map(|i| (i % RW, i / RW)).collect()
    }
    pub fn find(&self, c: u8) -> (i32, i32) {
        *self.all(c).first().unwrap_or_else(|| panic!("no {} in the room", c as char))
    }
}

pub fn at(x: f32, y: f32) -> (i32, i32) {
    ((x / TS).floor() as i32, (y / TS).floor() as i32)
}
pub fn index(t: (i32, i32)) -> usize {
    (t.1 * RW + t.0) as usize
}

/// How many steps every tile is from `to`, over tiles that are `free`.
pub fn field(to: (i32, i32), free: &dyn Fn(i32, i32) -> bool) -> [u16; (RW * RH) as usize] {
    let mut far = [u16::MAX; (RW * RH) as usize];
    let mut next = vec![to];
    far[index(to)] = 0;
    let mut i = 0;
    while i < next.len() {
        let (x, y) = next[i];
        i += 1;
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let t = (x + dx, y + dy);
            if t.0 >= 0 && t.1 >= 0 && t.0 < RW && t.1 < RH && far[index(t)] == u16::MAX && free(t.0, t.1) {
                far[index(t)] = far[index((x, y))] + 1;
                next.push(t);
            }
        }
    }
    far
}

/// Something that goes after somebody by the shortest way, along the middles
/// of tiles.
#[derive(Clone, Copy, Debug, Default)]
pub struct Mover {
    pub x: f32,
    pub y: f32,
    pub fx: f32,
    pub fy: f32,
    pub walked: f32,
}

impl Mover {
    pub fn on(t: (i32, i32)) -> Mover {
        let (x, y) = middle(t);
        Mover { x, y, fy: 1.0, ..Mover::default() }
    }
    pub fn tile(&self) -> (i32, i32) {
        at(self.x, self.y)
    }
    /// The next tile on the way to `to`, or toward as near as it can get.
    pub fn next(&self, to: (i32, i32), free: &dyn Fn(i32, i32) -> bool) -> (i32, i32) {
        let me = self.tile();
        let reach = field(me, free);
        let mut goal = to;
        if reach[index(to)] == u16::MAX {
            let far = |t: (i32, i32)| (t.0 - to.0).pow(2) + (t.1 - to.1).pow(2);
            let near = (0..RW * RH).filter(|&i| reach[i as usize] != u16::MAX).map(|i| (i % RW, i / RW));
            goal = near.min_by_key(|&t| (far(t), reach[index(t)])).unwrap_or(me);
        }
        if goal == me {
            return me;
        }
        let back = field(goal, free);
        let mut best = (back[index(me)], me);
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            let t = (me.0 + dx, me.1 + dy);
            if t.0 >= 0 && t.1 >= 0 && t.0 < RW && t.1 < RH && back[index(t)] < best.0 {
                best = (back[index(t)], t);
            }
        }
        best.1
    }
    pub fn go(&mut self, to: (f32, f32), speed: f32) {
        let (dx, dy) = (to.0 - self.x, to.1 - self.y);
        let d = dx.hypot(dy);
        if d > 0.01 {
            let k = speed.min(d) / d;
            (self.fx, self.fy) = (dx / d, dy / d);
            self.x += dx * k;
            self.y += dy * k;
            self.walked += speed.min(d);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Step,
    /// Another room.
    Room,
    // LOWER GROUND
    LightOff,
    LightOn,
    /// A coat goes down.
    ItFalls,
    /// The floor went.
    Fell,
    // THE EXCHANGE
    /// A cord picked up off jack; plugged in; let go; as long as it gets.
    PickUp,
    PlugIn,
    LetGo,
    Taut,
    /// It has touched the cord.
    Cut,
    // TRIPLICATE
    HandIn,
    /// Torn up, to be done again; all of them.
    TornUp,
    Plate(bool),
    /// Somebody has been struck out: you, or one of the copies.
    Struck(bool),
    Signed,
    /// It has you.
    Caught,
    /// It is beaten.
    Beaten,
}

/// How a frame leaves things.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Now {
    On,
    Through,
    Lost,
}

#[derive(Clone)]
pub enum Area {
    Dark(dark::Dark),
    Line(line::Exchange),
    Copies(copies::Copies),
}

/// Being down there.
#[derive(Clone)]
pub struct Deep {
    /// 0 LOWER GROUND, 1 THE EXCHANGE, 2 TRIPLICATE.
    pub which: usize,
    pub room: usize,
    pub area: Area,
    pub gentle: bool,
    /// Frames since the room was lost, or 0.
    pub lost: u32,
    pub beaten: bool,
    pub events: Vec<Event>,
    /// Frames in this room.
    pub t: u32,
    /// Times this room has been lost in a row.
    pub tries: u32,
}

pub fn rooms(which: usize) -> &'static [Rows] {
    [dark::ROOMS, line::ROOMS, copies::ROOMS][which]
}

fn load(which: usize, room: usize, gentle: bool) -> Area {
    let r = Room::read(&rooms(which)[room]);
    match which {
        0 => Area::Dark(dark::Dark::new(r, room, gentle)),
        1 => Area::Line(line::Exchange::new(r, room, gentle)),
        _ => Area::Copies(copies::Copies::new(r, room, gentle)),
    }
}

impl Deep {
    pub fn new(which: usize, room: usize, gentle: bool) -> Deep {
        let room = room.min(rooms(which).len() - 1);
        Deep { which, room, area: load(which, room, gentle), gentle, lost: 0, beaten: false, events: Vec::new(), t: 0, tries: 0 }
    }
    pub fn you(&self) -> &Walker {
        match &self.area {
            Area::Dark(a) => &a.you,
            Area::Line(a) => &a.you,
            Area::Copies(a) => &a.you,
        }
    }
    /// One of the last three.
    pub fn boss(&self) -> bool {
        self.room >= BEFORE[self.which]
    }
    pub fn update(&mut self, inp: Input) {
        self.events.clear();
        if self.beaten {
            return;
        }
        if self.lost > 0 {
            self.lost += 1;
            if self.lost > AGAIN {
                self.tries += 1;
                if self.boss() && !self.gentle {
                    self.room = BEFORE[self.which];
                }
                self.begin();
            }
            return;
        }
        self.t += 1;
        let now = match &mut self.area {
            Area::Dark(a) => a.update(inp, &mut self.events),
            Area::Line(a) => a.update(inp, &mut self.events),
            Area::Copies(a) => a.update(inp, &mut self.events),
        };
        match now {
            Now::On => {}
            Now::Lost => self.lost = 1,
            Now::Through if self.room + 1 == rooms(self.which).len() => {
                self.beaten = true;
                self.events.push(Event::Beaten);
            }
            Now::Through => {
                self.room += 1;
                self.tries = 0;
                self.begin();
                self.events.push(Event::Room);
            }
        }
    }
    fn begin(&mut self) {
        (self.lost, self.t) = (0, 0);
        self.area = load(self.which, self.room, self.gentle);
    }
}

/// A foot goes down every so many pixels.
pub(crate) fn stepped(before: f32, now: f32) -> bool {
    (before / 14.0) as i32 != (now / 14.0) as i32
}

#[cfg(test)]
mod tests;
