//! A night: walking about in a dream, breath, plates and doors, lamps, and
//! writing by them. What the thing in the dream does is in `presence.rs`; how
//! one gets from tile to tile is in `world.rs`. No console calls, so this
//! builds natively and is tested.
//!
//! The rules the solver has to agree with:
//!
//! * You are on the tile your feet are on. You can be anywhere on it, and get
//!   to any tile that [`Place::steps`] says.
//! * A plate is down while you or it is on any tile with its number, and its
//!   doors are open while it is down. A door somebody is standing in stays.
//! * Words, the keepsake and the form are taken by walking on to them. A lamp
//!   is lit by standing on its tile or beside it, and is where you come back
//!   to. Standing there you can write, if you are lucid.
//! * A word can't be written if it wouldn't hold you where you stand, or it
//!   where it stands.
//! * Rewriting undoes whatever became of that blank, and only that one. Then
//!   the two react.

use crate::presence::*;
use crate::words::*;
use crate::world::*;

/// Half the width of anybody's feet.
pub const HALF: f32 = 5.0;
pub const WALK: f32 = 1.15;
pub const HURRY: f32 = 1.8;
pub const IN_SNOW: f32 = 0.6;
const CARRY: f32 = 1.7;
/// How long a press of Z waits for you to get there, if you were a step short.
pub const EAGER: i32 = 10;
/// Frames: three quarters of a minute.
pub const FRUITLESS: u32 = 45 * 60;
const FLY: f32 = 2.6;

/// How far light reaches, in tiles.
const LAMP_LIGHT: f32 = 4.0;
const EMBER_LIGHT: f32 = 2.6;

/// How far a step is heard, in pixels.
pub const HEARD_ON_FLOOR: f32 = 13.0;
pub const HEARD_HURRYING: f32 = 5.0 * TS;
pub const HEARD_ON_PAPER: f32 = 9.0 * TS;
const HEARD_GASP: f32 = 5.0 * TS;
/// The breath that being hunted leaves you.
const HUNTED: f32 = 0.2;

#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub dx: f32,
    pub dy: f32,
    /// Look, talk: just pressed.
    pub act: bool,
    /// Hold still and hold your breath.
    pub still: bool,
    pub hurry: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    /// A foot goes down. `on` is what the ground is made of, if a word made
    /// it; `reach` how far it is heard, in pixels.
    Step { x: f32, y: f32, on: Option<Matter>, reach: f32, hurry: bool },
    /// The wind takes you; it takes you over a drop; it puts you down.
    Carried,
    Flown,
    Landed,
    /// Lamp `n`, lit for the first time tonight.
    Lamp(u8),
    /// `map.things[i]`.
    Took(usize),
    /// Sign `n`.
    Read(u8),
    /// Plate `n`, and whether it is down.
    Plate(u8, bool),
    ItsDoor(i32, i32),
    ItSteps { x: f32, y: f32, wading: bool },
    /// It has seen or heard you, and is looking; it comes; it gives up.
    Noticed,
    Hunts,
    Lost,
    /// It has hold of you.
    Grabbed,
    /// You started to hold your breath; let it go; couldn't hold it any more.
    Held,
    Breathed,
    Gasped,
    /// The night is over: out of breath, or you met it.
    Caught,
    Met,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Caught,
    Met,
}

/// Why the pencil won't.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Refusal {
    /// It wouldn't hold you; it wouldn't hold it.
    Underfoot,
    UnderIt,
    /// Not by a lamp, or not lucid.
    NotHere,
    /// In ink.
    Inked,
}

/// Somebody walking about: you, in a dream, in the flat, on the street.
#[derive(Clone, Copy, Default, Debug)]
pub struct Walker {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// Facing, a unit vector.
    pub fx: f32,
    pub fy: f32,
    /// How far, ever: for the legs.
    pub walked: f32,
}

impl Walker {
    pub fn at(x: f32, y: f32) -> Walker {
        Walker { x, y, fy: 1.0, ..Walker::default() }
    }
    pub fn speed(&self) -> f32 {
        self.vx.hypot(self.vy)
    }
    fn fits(x: f32, y: f32, free: &dyn Fn(f32, f32) -> bool) -> bool {
        [(-HALF, -HALF), (HALF, -HALF), (-HALF, HALF), (HALF, HALF)].iter().all(|(a, b)| free(x + a, y + b))
    }

    /// Get up to speed in a few frames, and stop in fewer.
    pub fn walk(&mut self, dx: f32, dy: f32, speed: f32, free: &dyn Fn(f32, f32) -> bool) {
        let l = dx.hypot(dy);
        let (tx, ty) = if l > 0.0 { (dx / l * speed, dy / l * speed) } else { (0.0, 0.0) };
        let k = if l > 0.0 { 0.26 } else { 0.4 };
        self.vx += (tx - self.vx) * k;
        self.vy += (ty - self.vy) * k;
        if self.speed() < 0.05 {
            (self.vx, self.vy) = (0.0, 0.0);
        }
        if l > 0.0 {
            (self.fx, self.fy) = (dx / l, dy / l);
        }
        let from = (self.x, self.y);
        self.go(self.vx, self.vy, free);
        let went = (self.x - from.0).hypot(self.y - from.1);
        self.walked += went;
        // Pushing at a wall is standing still.
        if went < 0.05 {
            (self.vx, self.vy) = (0.0, 0.0);
        }
    }

    /// Move, each axis on its own. Where a corner is in the way but there is
    /// room just beside it, slide round it: openings are easy to go through
    /// without lining up.
    pub fn go(&mut self, mx: f32, my: f32, free: &dyn Fn(f32, f32) -> bool) {
        const REACH: i32 = 7;
        if mx != 0.0 {
            if Self::fits(self.x + mx, self.y, free) {
                self.x += mx;
            } else if my.abs() <= mx.abs() {
                let ahead = mx.signum();
                let way = (1..=REACH).flat_map(|r| [r as f32, -r as f32]).find(|&r| {
                    Self::fits(self.x + ahead, self.y + r, free) && Self::fits(self.x, self.y + r.signum(), free)
                });
                if let Some(r) = way.filter(|r| my == 0.0 || r.signum() == my.signum()) {
                    self.y += r.signum() * mx.abs().min(r.abs()).min(1.0);
                }
            }
        }
        if my != 0.0 {
            if Self::fits(self.x, self.y + my, free) {
                self.y += my;
            } else if mx.abs() <= my.abs() {
                let ahead = my.signum();
                let way = (1..=REACH).flat_map(|r| [r as f32, -r as f32]).find(|&r| {
                    Self::fits(self.x + r, self.y + ahead, free) && Self::fits(self.x + r.signum(), self.y, free)
                });
                if let Some(r) = way.filter(|r| mx == 0.0 || r.signum() == mx.signum()) {
                    self.x += r.signum() * my.abs().min(r.abs()).min(1.0);
                }
            }
        }
    }
}

/// How a night starts: all that is kept from the nights before it.
#[derive(Clone, Copy, Debug)]
pub struct Night {
    /// 0 the stairwell, 1-6 the dreams.
    pub place: usize,
    pub page: Page,
    /// The last lamp you were by.
    pub lamp: Option<u8>,
    /// Bit `i`: `map.things[i]` has been taken.
    pub taken: u32,
    /// You know you are asleep, and can write by a lamp.
    pub lucid: bool,
    /// You slept on it: see [`Map::shift`]. It doesn't hunt, either.
    pub shifted: bool,
    /// Finished before: nobody is there.
    pub empty: bool,
    /// Breath lasts twice as long.
    pub gentle: bool,
}

struct Flight {
    from: (f32, f32),
    to: (f32, f32),
    k: f32,
}

pub struct Sim {
    pub place: usize,
    pub inked: bool,
    pub at: Place,
    pub page: Page,
    pub you: Walker,
    pub tile: (i32, i32),
    pub it: Option<It>,
    /// 0 to 1.
    pub breath: f32,
    /// Holding still, holding it.
    pub holding: bool,
    /// Frames until you can again.
    winded: i32,
    pub hurrying: bool,
    pub carried: bool,
    flight: Option<Flight>,
    /// How far open the doors of plates 1-4 are, 0 to 1. Only for show:
    /// `at.doors` is what counts.
    pub doors: [f32; 4],
    pub down: u8,
    pub taken: u32,
    pub lamp: Option<u8>,
    /// Bit `n`: lamp `n` has been lit tonight.
    pub lit: u32,
    /// Which tiles have light on them.
    light: Vec<bool>,
    /// When you last crossed each tile of snow, for it to follow.
    pub tracks: Vec<u32>,
    pub lucid: bool,
    pub gentle: bool,
    shifted: bool,
    pub over: Option<End>,
    pub events: Vec<Event>,
    pub t: u32,
    grabbed: i32,
    since_step: f32,
    /// Frames for which a press of Z still counts.
    eager: i32,
    /// What had been taken when the night began, and the lamp.
    began: (u32, Option<u8>),
}

impl Sim {
    pub fn new(dream: &Dream, n: Night) -> Sim {
        let d = Dream { page: n.page, rows: dream.rows, words: dream.words, ..*dream };
        let mut map = Map::read(&d);
        if n.shifted {
            map.shift();
        }
        let tile = map.lamp(n.lamp);
        let (x, y) = middle(tile);
        let it = map.home.filter(|_| !n.empty && n.place != 0).map(|h| {
            // Having been slept on, it has stopped looking for you.
            let m = if n.shifted && n.page.it.hunts() { Manner::Waits } else { n.page.it };
            It::new(h, if n.shifted && n.place == 6 { Manner::Follows } else { m }, n.place == 6)
        });
        let mut s = Sim {
            place: n.place,
            inked: dream.inked,
            tracks: vec![0; map.tiles.len()],
            at: Place::new(map),
            page: n.page,
            you: Walker::at(x, y),
            tile,
            it,
            breath: 1.0,
            holding: false,
            winded: 0,
            hurrying: false,
            carried: false,
            flight: None,
            doors: [0.0; 4],
            down: 0,
            taken: n.taken,
            lamp: n.lamp,
            lit: n.lamp.map_or(0, |l| 1 << l),
            light: Vec::new(),
            lucid: n.lucid,
            gentle: n.gentle,
            shifted: n.shifted,
            over: None,
            events: Vec::new(),
            t: 0,
            grabbed: 0,
            since_step: 0.0,
            eager: 0,
            began: (n.taken, n.lamp),
        };
        s.relight();
        s
    }

    // ------------------------------------------------------------ what is so

    pub fn map(&self) -> &Map {
        &self.at.map
    }
    /// What you are standing on, if a word made it.
    pub fn under(&self) -> Option<Matter> {
        match self.at.map.ground(self.tile.0, self.tile.1) {
            Ground::Made(m) => Some(m),
            _ => None,
        }
    }
    pub fn flying(&self) -> bool {
        self.flight.is_some()
    }
    /// The lamp you are by.
    pub fn at_lamp(&self) -> Option<u8> {
        self.at.map.things.iter().find_map(|t| match t.kind {
            Kind::Lamp(n) if beside((t.x, t.y), self.tile) => Some(n),
            _ => None,
        })
    }
    /// Whether light falls on a tile: near a lamp, or embers, with nothing in
    /// the way. Everywhere else is shadow.
    pub fn lit_at(&self, x: i32, y: i32) -> bool {
        let m = &self.at.map;
        x >= 0 && y >= 0 && x < m.w && y < m.h && self.light[(y * m.w + x) as usize]
    }
    /// It can't tell you are here. In smoke, always (from more than a step
    /// off); in shadow, or by something that can't see, while you hold still.
    pub fn unseen(&self) -> bool {
        let blind = self.it.as_ref().is_some_and(|i| i.manner == Manner::Listens);
        self.under() == Some(Matter::Smoke) || self.holding && (blind || !self.lit_at(self.tile.0, self.tile.1))
    }
    /// How far you can see, 0 to 1: less in smoke, and less the nearer the
    /// drift is.
    pub fn sight(&self) -> f32 {
        let smoke = if self.under() == Some(Matter::Smoke) { 0.35 } else { 1.0 };
        let drift = match &self.it {
            Some(i) if i.drifts => (((i.x - self.you.x).hypot(i.y - self.you.y) - 10.0) / 150.0).clamp(0.2, 1.0),
            _ => 1.0,
        };
        smoke * drift
    }
    /// 0 safe, 1 it has you: for the sound.
    pub fn danger(&self) -> f32 {
        let Some(i) = &self.it else { return 0.0 };
        let near = (1.0 - (i.x - self.you.x).hypot(i.y - self.you.y) / 160.0).clamp(0.0, 1.0);
        if i.drifts { near } else { i.alert() * (0.4 + 0.6 * near) }
    }
    /// Whether Z would end it.
    pub fn can_meet(&self) -> bool {
        let Some(i) = &self.it else { return false };
        self.place != 6 && self.flight.is_none() && meeting(self.place, &self.at, i.manner, self.tile, i.tile)
    }
    /// A long night that came to nothing. It counts as a bad waking, for the
    /// hints: being lost isn't always being caught.
    pub fn fruitless(&self) -> bool {
        self.t > FRUITLESS && self.began == (self.taken, self.lamp)
    }
    /// The sign you are by.
    pub fn sign(&self) -> Option<u8> {
        self.at.map.things.iter().find_map(|t| match t.kind {
            Kind::Sign(n) if beside((t.x, t.y), self.tile) => Some(n),
            _ => None,
        })
    }
    /// Where the dream ends from here: it, or the place it leads.
    pub fn goal(&self) -> Option<(f32, f32)> {
        match (self.place, self.at.map.end(), &self.it) {
            (3 | 6, Some(e), _) => Some(middle(e)),
            (_, _, Some(i)) => Some((i.x, i.y)),
            (_, e, _) => e.map(middle),
        }
    }

    fn relight(&mut self) {
        let m = &self.at.map;
        let mut from: Vec<((i32, i32), f32)> = Vec::new();
        for t in &m.things {
            if matches!(t.kind, Kind::Lamp(_)) {
                from.push(((t.x, t.y), LAMP_LIGHT));
            }
        }
        let all = (0..m.h).flat_map(|y| (0..m.w).map(move |x| (x, y)));
        from.extend(all.filter(|&(x, y)| m.ground(x, y) == Ground::Made(Matter::Ember)).map(|t| (t, EMBER_LIGHT)));
        let mut light = vec![false; m.tiles.len()];
        for (t, r) in from {
            let n = r as i32;
            for y in (t.1 - n).max(0)..=(t.1 + n).min(m.h - 1) {
                for x in (t.0 - n).max(0)..=(t.0 + n).min(m.w - 1) {
                    let i = (y * m.w + x) as usize;
                    if !light[i] && ((x - t.0) as f32).hypot((y - t.1) as f32) <= r {
                        light[i] = self.at.sight(middle(t), middle((x, y)));
                    }
                }
            }
        }
        self.light = light;
    }

    // --------------------------------------------------------------- writing

    /// Write a word in a blank (0 and 1 are the ground, 2 what it does), by a
    /// lamp. Gives back the tiles that reacted, for showing.
    pub fn write(&mut self, blank: usize, w: Word) -> Result<Vec<(i32, i32)>, Refusal> {
        if !self.lucid || self.at_lamp().is_none() || self.flight.is_some() {
            return Err(Refusal::NotHere);
        }
        match w {
            Word::Manner(m) => {
                // It says what she does. Once she has gone home it can be
                // written that somebody copies: there is only you.
                if self.inked && !(self.it.is_none() && m == Manner::Copies) {
                    return Err(Refusal::Inked);
                }
                self.page.it = m;
                if let Some(i) = &mut self.it {
                    i.write(m);
                }
                Ok(Vec::new())
            }
            Word::Matter(m) => {
                let its = self.it.as_ref().filter(|i| !i.drifts).map(|i| i.tile);
                let done = rewrite(&mut self.at, blank as u8, m, self.tile, its)?;
                if blank == 0 {
                    self.page.a = m;
                } else {
                    self.page.b = m;
                }
                if let Some(i) = &mut self.it {
                    i.ground_changed(&self.at);
                }
                // An edge of you may be over what no longer holds you.
                let (cx, cy) = middle(self.tile);
                let room = TS / 2.0 - HALF - 0.01;
                self.you.x = self.you.x.clamp(cx - room, cx + room);
                self.you.y = self.you.y.clamp(cy - room, cy + room);
                self.tracks.iter_mut().for_each(|t| *t = 0);
                self.relight();
                Ok(done)
            }
        }
    }

    // ------------------------------------------------------------- the night

    pub fn update(&mut self, inp: Input) {
        self.events.clear();
        if self.over.is_some() {
            return;
        }
        self.t += 1;
        let noise = self.walk(&inp);
        self.plates();
        self.touch(&inp);
        self.presence(noise);
        self.breathe();
    }

    fn walk(&mut self, inp: &Input) -> Option<(f32, f32, f32)> {
        if let Some(f) = &mut self.flight {
            let l = (f.to.0 - f.from.0).hypot(f.to.1 - f.from.1);
            f.k = (f.k + FLY / l).min(1.0);
            self.you.x = f.from.0 + (f.to.0 - f.from.0) * f.k;
            self.you.y = f.from.1 + (f.to.1 - f.from.1) * f.k;
            let landed = f.k >= 1.0;
            self.moved();
            if landed {
                self.flight = None;
                self.events.push(Event::Landed);
            }
            return None;
        }
        let mut noise = None;
        // Holding still. It starts when the button does, and lasts while
        // there is breath.
        self.winded = (self.winded - 1).max(0);
        let was = self.holding;
        self.holding = inp.still && self.winded == 0 && (was || self.breath > 0.12);
        if self.holding && !was {
            self.events.push(Event::Held);
        }
        if was && !self.holding {
            self.events.push(Event::Breathed);
        }
        let (dx, dy) = if self.holding { (0.0, 0.0) } else { (inp.dx, inp.dy) };
        self.hurrying = inp.hurry && (dx, dy) != (0.0, 0.0);

        let at = &self.at;
        let free = |x: f32, y: f32| {
            let t = tile_at(x, y);
            // A door that you are in doesn't shut on you.
            at.holds(Feet::You, t.0, t.1) || t == self.tile
        };
        // The ground may have changed beside you, or a door shut at your back.
        // Whatever part of you is over it is eased back to where you stand.
        if !Walker::fits(self.you.x, self.you.y, &free) {
            let (cx, cy) = middle(self.tile);
            self.you.x += (cx - self.you.x).clamp(-1.2, 1.2);
            self.you.y += (cy - self.you.y).clamp(-1.2, 1.2);
        }
        let wind = at.downwind(Feet::You, self.tile.0, self.tile.1);
        let was_carried = self.carried;
        self.carried = wind.is_some();
        if let Some(s) = wind {
            if !was_carried {
                self.events.push(Event::Carried);
            }
            let (wx, wy) = (at.map.wind.0 as f32, at.map.wind.1 as f32);
            let (cx, cy) = middle(self.tile);
            // How far off the middle of the tile, along the wind and across.
            let (ox, oy) = (self.you.x - cx, self.you.y - cy);
            let along = ox * wx + oy * wy;
            // Stepping out: which way is held, across the wind?
            let side = if wx != 0.0 { (0.0, dy) } else { (dx, 0.0) };
            let out = (self.tile.0 + side.0.signum() as i32 * (side.0 != 0.0) as i32, self.tile.1 + side.1.signum() as i32 * (side.1 != 0.0) as i32);
            let steps_out = out != self.tile && at.holds(Feet::You, out.0, out.1) && !at.made_of(out.0, out.1, Matter::Wind);
            let (mut mx, mut my);
            if steps_out {
                let pull = (-along).clamp(-CARRY, CARRY);
                (mx, my) = (wx * pull, wy * pull);
                if along.abs() < 2.5 {
                    mx += side.0.signum() * (side.0 != 0.0) as i32 as f32 * WALK;
                    my += side.1.signum() * (side.1 != 0.0) as i32 as f32 * WALK;
                }
            } else {
                // To the middle of the lane, and on.
                let c = |o: f32| (-o).clamp(-1.0, 1.0);
                if wx != 0.0 {
                    (mx, my) = (wx * CARRY, c(oy));
                } else {
                    (mx, my) = (c(ox), wy * CARRY);
                }
                if s.how == How::Flown && along > -1.0 {
                    self.flight = Some(Flight { from: (self.you.x, self.you.y), to: middle((s.x, s.y)), k: 0.0 });
                    self.events.push(Event::Flown);
                    return None;
                }
            }
            self.you.go(mx, my, &free);
            (self.you.vx, self.you.vy) = (mx * 0.5, my * 0.5);
            (self.you.fx, self.you.fy) = (wx, wy);
        } else {
            let ground = match self.at.map.ground(self.tile.0, self.tile.1) {
                Ground::Made(m) => Some(m),
                _ => None,
            };
            let slow = if ground == Some(Matter::Snow) { IN_SNOW } else { 1.0 };
            let speed = if self.hurrying { HURRY } else { WALK } * slow;
            let before = self.you.walked;
            self.you.walk(dx, dy, speed, &free);
            self.since_step += self.you.walked - before;
            if self.since_step > if self.hurrying { 17.0 } else { 13.0 } {
                self.since_step = 0.0;
                let reach = match (ground, self.hurrying) {
                    (Some(Matter::Snow), _) => 0.0,
                    (Some(Matter::Paper), h) => HEARD_ON_PAPER * if h { 1.4 } else { 1.0 },
                    (_, true) => HEARD_HURRYING,
                    _ => HEARD_ON_FLOOR,
                };
                self.events.push(Event::Step { x: self.you.x, y: self.you.y, on: ground, reach, hurry: self.hurrying });
                noise = Some((self.you.x, self.you.y, reach));
            }
        }
        self.moved();
        noise
    }

    /// After moving: which tile that is, and what COPIES makes of it.
    fn moved(&mut self) {
        let t = tile_at(self.you.x, self.you.y);
        if t == self.tile {
            return;
        }
        let (dx, dy) = (t.0 - self.tile.0, t.1 - self.tile.1);
        if let Some(i) = self.it.as_mut().filter(|i| i.manner == Manner::Copies && !i.drifts) {
            i.steps.extend((0..dx.abs()).map(|_| (-dx.signum(), 0)));
            i.steps.extend((0..dy.abs()).map(|_| (0, -dy.signum())));
        }
        self.tile = t;
        if self.under() == Some(Matter::Snow) {
            let w = self.at.map.w;
            self.tracks[(t.1 * w + t.0) as usize] = self.t;
        }
    }

    fn plates(&mut self) {
        let m = &self.at.map;
        let on = |t: (i32, i32)| match m.tile(t.0, t.1) {
            Tile::Plate(n) => 1u8 << n,
            _ => 0,
        };
        let inside = |t: (i32, i32)| match m.tile(t.0, t.1) {
            Tile::Door(n) => 1u8 << n,
            _ => 0,
        };
        let you = if self.flight.is_some() { (-1, -1) } else { self.tile };
        // Nothing that drifts weighs anything.
        let it = self.it.as_ref().filter(|i| !i.drifts && !i.flying()).map_or((-1, -1), |i| i.tile);
        let down = on(you) | on(it);
        for n in 0..4 {
            if (down ^ self.down) >> n & 1 != 0 {
                self.events.push(Event::Plate(n, down >> n & 1 != 0));
            }
        }
        self.down = down;
        let doors = down | self.at.doors & (inside(you) | inside(it));
        if doors != self.at.doors {
            self.at.doors = doors;
            if let Some(i) = &mut self.it {
                i.ground_changed(&self.at);
            }
        }
        for n in 0..4 {
            let to = (doors >> n & 1) as f32;
            self.doors[n] += (to - self.doors[n]).clamp(-0.08, 0.08);
        }
    }

    /// Lamps, things lying about, things to read, and meeting it.
    fn touch(&mut self, inp: &Input) {
        self.eager = if inp.act { EAGER } else { self.eager - 1 };
        if self.flight.is_some() {
            return;
        }
        let act = self.eager > 0;
        if let Some(n) = self.at_lamp() {
            if self.lit >> n & 1 == 0 {
                self.lit |= 1 << n;
                self.events.push(Event::Lamp(n));
            }
            self.lamp = Some(n);
        }
        for (i, t) in self.at.map.things.iter().enumerate() {
            let takes = matches!(t.kind, Kind::Word(_) | Kind::Keepsake | Kind::Form);
            if takes && (t.x, t.y) == self.tile && self.taken >> i & 1 == 0 {
                self.taken |= 1 << i;
                self.events.push(Event::Took(i));
            }
        }
        let holding_at_the_top = self.place == 6
            && self.holding
            && self.it.as_ref().is_some_and(|i| {
                (i.x - self.you.x).hypot(i.y - self.you.y) < 18.0 && meeting(6, &self.at, i.manner, self.tile, i.tile)
            });
        // Her desk: being there is enough, if she hasn't been roused.
        let at_her_desk = self.place == 3 && self.can_meet() && self.it.as_ref().is_some_and(|i| i.mood == Mood::Still);
        if holding_at_the_top || at_her_desk || act && self.place != 3 && self.can_meet() {
            self.over = Some(End::Met);
            self.events.push(Event::Met);
        } else if act {
            if let Some(n) = self.sign() {
                self.eager = 0;
                self.events.push(Event::Read(n));
            }
        }
    }

    fn presence(&mut self, noise: Option<(f32, f32, f32)>) {
        let hidden = self.unseen() && (self.holding || self.under() == Some(Matter::Smoke));
        let lamp = self.at_lamp().is_some();
        let you = You {
            x: self.you.x,
            y: self.you.y,
            tile: self.tile,
            moving: self.you.speed() > 0.1 || self.carried || self.flight.is_some(),
            hurrying: self.hurrying,
            hidden,
            holding: self.holding,
            in_smoke: self.under() == Some(Matter::Smoke),
            at_lamp: lamp,
            noise: noise.filter(|n| n.2 > 0.0),
        };
        let home = self.at.map.home.unwrap_or(self.at.map.start);
        let Some(i) = &mut self.it else { return };
        i.update(&mut self.at, &you, home, &mut self.events);
        if i.mood == Mood::Hunt && i.manner == Manner::Chases && !i.moving() {
            i.follow_tracks(&self.at.map, &self.tracks);
        }
        let d = (i.x - self.you.x).hypot(i.y - self.you.y);
        self.grabbed = (self.grabbed - 1).max(0);
        // Hold still where it can't tell, and it passes you by.
        let touching = d < 13.0 && self.flight.is_none() && !(self.holding && hidden);
        if self.shifted || self.over.is_some() || !touching {
            return;
        }
        let gone = if i.drifts {
            // Sleep takes its time; and stopping is the way out of it.
            if self.holding || by_the_top(&self.at, self.tile) && meets_at_the_top(i.manner) { 0.0 } else { 1.0 / 110.0 }
        } else if i.manner.hunts() {
            1.0 / 36.0
        } else {
            0.0
        };
        if gone > 0.0 {
            self.breath -= gone * if self.gentle { 0.5 } else { 1.0 };
            if self.grabbed == 0 {
                self.events.push(Event::Grabbed);
                self.grabbed = 50;
            }
        }
    }

    /// Breath: holding it uses it, and so does being hunted, but never the last
    /// of it: you only wake if you are touched. It comes back, faster standing
    /// still, and fastest by a lamp.
    fn breathe(&mut self) {
        if self.over.is_some() {
            return;
        }
        let slow = if self.gentle { 0.5 } else { 1.0 };
        let hunted = self.it.as_ref().is_some_and(|i| !i.drifts && i.manner.hunts() && i.mood == Mood::Hunt);
        let lamp = self.at_lamp().is_some();
        let waiting_at_the_top =
            self.place == 6 && self.it.as_ref().is_some_and(|i| meets_at_the_top(i.manner)) && by_the_top(&self.at, self.tile);
        if self.holding {
            if !waiting_at_the_top {
                self.breath -= slow / 330.0;
            }
            // You can't hold it for ever. Nobody dies of it: you breathe, and
            // it is loud.
            if self.breath < 0.06 {
                self.holding = false;
                self.winded = 90;
                self.events.push(Event::Gasped);
                if let Some(i) = self.it.as_mut().filter(|i| i.manner == Manner::Listens) {
                    i.hear(self.you.x, self.you.y, HEARD_GASP, &mut self.events);
                }
            }
        } else if hunted && !lamp {
            let near = self.it.as_ref().map_or(0.0, |i| (1.0 - (i.x - self.you.x).hypot(i.y - self.you.y) / 96.0).max(0.0));
            self.breath = (self.breath - slow * (1.0 + near) / 1100.0).max(self.breath.min(HUNTED));
        } else {
            let still = self.you.speed() < 0.1;
            self.breath += if lamp { 1.0 / 80.0 } else if still { 1.0 / 240.0 } else { 1.0 / 400.0 };
        }
        self.breath = self.breath.min(1.0);
        if self.breath <= 0.0 {
            self.breath = 0.0;
            self.over = Some(End::Caught);
            self.events.push(Event::Caught);
        }
    }
}

/// Fill a blank and let the two react, unless it would drop somebody in it.
/// One rule, for the sim and the solver. If it is refused nothing changes.
pub fn rewrite(p: &mut Place, blank: u8, m: Matter, you: (i32, i32), it: Option<(i32, i32)>) -> Result<Vec<(i32, i32)>, Refusal> {
    let before = p.map.made.clone();
    p.map.make(blank, m);
    let done = p.map.react();
    if let Some(r) = refuses(p, you, it) {
        p.map.made = before;
        return Err(r);
    }
    Ok(done)
}
/// Why the ground as it is now couldn't have been written: it would be under
/// somebody it doesn't hold.
pub fn refuses(p: &Place, you: (i32, i32), it: Option<(i32, i32)>) -> Option<Refusal> {
    let drops = |who, t: (i32, i32)| !p.holds(who, t.0, t.1) && !matches!(p.map.tile(t.0, t.1), Tile::Door(_));
    if drops(Feet::You, you) {
        Some(Refusal::Underfoot)
    } else if it.is_some_and(|t| drops(Feet::Leading, t)) {
        Some(Refusal::UnderIt)
    } else {
        None
    }
}
