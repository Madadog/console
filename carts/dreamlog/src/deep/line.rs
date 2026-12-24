//! THE EXCHANGE. Jacks, in pairs. Pick a cord up at one (Z), and it pays out
//! behind you; walk to the other, and it plugs itself in. Nobody can cross a
//! cord. Back the way you came takes it up again; X lets it go; Z at either
//! end pulls it out.
//!
//! What lives here is a tone. It goes about the floor, and what it hits goes
//! dead. A cord that has been plugged in it can't cross: so give it less and
//! less room, until it has to hold.

use super::*;
use crate::sim::{HURRY, WALK};

/// `#` wall, `.` floor, `a`-`d` jacks in pairs, `j` a jack that goes with any
/// other `j`, `D` shut until every pair is through, `S`, `E`, `T` a tone.
pub const ROOMS: &[Rows] = &[
    [
        "####################",
        "####################",
        "######......########",
        "######.####.########",
        "#...a#.####.a...####",
        "#.S..........#..D.E#",
        "#...##.####....#####",
        "######.####.########",
        "######......########",
        "####################",
        "####################",
    ],
    // The straight way for the one is across the only way for the other.
    [
        "####################",
        "#..b..........a.####",
        "#.####.####.###.####",
        "#.####.####.###.####",
        "#.####.####.###.####",
        "#.S.........b.#.D.E#",
        "#.####a####.###.####",
        "#.####.####.###.####",
        "#.####.####.###.####",
        "#...............####",
        "####################",
    ],
    [
        "####################",
        "#...............####",
        "#.###.#.###.#.#.####",
        "#.###.#.###.#.#.####",
        "#....c..c...#.#.####",
        "#.S.#####.....#.D.E#",
        "#.#.#####.###.#.####",
        "#a#.......###.b.####",
        "#b#.###.#.###a#.####",
        "#.......#.......####",
        "####################",
    ],
    // There is only so much cord.
    [
        "####################",
        "#..a.c......b.b.####",
        "#.##.##.###.###.####",
        "#.##.##.###.###.####",
        "#...............####",
        "#.S.##d####.##..D.E#",
        "#..d##.####.##..####",
        "#........a...c..####",
        "#.##.##.###.###.####",
        "#...............####",
        "####################",
    ],
    // THE ENGAGED TONE.
    [
        "####################",
        "#jjj#jjj#jjj#jjj#jj#",
        "#..................#",
        "#j................j#",
        "#..................#",
        "#jS......T........j#",
        "#..................#",
        "#j................j#",
        "#..................#",
        "#jjj#jjj#jjj#jjj#jj#",
        "####################",
    ],
    [
        "####################",
        "###j####j####j###j##",
        "#..................#",
        "#j......##........j#",
        "#..................#",
        "#jS.....T..........#",
        "#..................#",
        "#j........##......j#",
        "#..................#",
        "###j####j####j###j##",
        "####################",
    ],
    [
        "####################",
        "##j#####j##j#####j##",
        "#..................#",
        "#j................j#",
        "#..................#",
        "#jS....T....T......#",
        "#..................#",
        "#j................j#",
        "#..................#",
        "##j#####j##j#####j##",
        "####################",
    ],
];

/// By room: how much cord there is, how fast a tone goes, how it turns toward
/// you, and how few tiles hold it.
const HOW: [(usize, f32, f32, usize); 7] = [
    (30, 0.0, 0.0, 0),
    (34, 0.0, 0.0, 0),
    (26, 0.0, 0.0, 0),
    (22, 0.0, 0.0, 0),
    (22, 1.0, 0.0, 40),
    (22, 1.2, 0.004, 24),
    (22, 1.1, 0.005, 44),
];
const REACH: f32 = 10.0;
/// How long it holds before it is let go of.
pub const HELD: u32 = 80;

#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// It has no room left.
    pub held: bool,
}

#[derive(Clone, Debug)]
pub struct Cord {
    pub way: Vec<(i32, i32)>,
    pub kind: u8,
}

#[derive(Clone, Debug)]
pub struct Exchange {
    pub room: Room,
    pub you: Walker,
    /// Plugged in.
    pub cords: Vec<Cord>,
    /// The one in your hand, from its jack to the tile you are on.
    pub trailing: Option<Cord>,
    pub most: usize,
    pub tones: Vec<Tone>,
    turn: f32,
    pub few: usize,
    /// Frames since every tone was held.
    pub held: u32,
    /// Tiles the tones have between them.
    pub space: usize,
    /// Told that it is taut, and hasn't moved since.
    taut: bool,
}

fn jack(c: u8) -> bool {
    matches!(c, b'a'..=b'd' | b'j')
}

impl Exchange {
    pub fn new(room: Room, n: usize, gentle: bool) -> Exchange {
        let (most, speed, turn, few) = HOW[n];
        let speed = speed * if gentle { 0.75 } else { 1.0 };
        let (x, y) = middle(room.find(b'S'));
        let tones = room.all(b'T').into_iter().enumerate().map(|(i, t)| {
            let (x, y) = middle(t);
            let a = if i % 2 == 0 { 0.62f32 } else { 3.9 };
            Tone { x, y, vx: a.cos() * speed, vy: a.sin() * speed, held: false }
        });
        let mut e = Exchange {
            tones: tones.collect(),
            you: Walker::at(x, y),
            cords: Vec::new(),
            trailing: None,
            most,
            turn,
            few: if gentle { few * 4 / 3 } else { few },
            held: 0,
            space: 0,
            taut: false,
            room,
        };
        e.space = e.spaces();
        e
    }
    pub fn tile(&self) -> (i32, i32) {
        at(self.you.x, self.you.y)
    }
    /// A plugged cord is on it.
    pub fn laid(&self, t: (i32, i32)) -> bool {
        self.cords.iter().any(|c| c.way.contains(&t))
    }
    pub fn plugged(&self) -> bool {
        (b'a'..=b'd').all(|k| self.room.all(k).is_empty() || self.cords.iter().any(|c| c.kind == k))
    }
    fn solid(&self, x: i32, y: i32) -> bool {
        match self.room.get(x, y) {
            b'#' => true,
            b'D' => !self.plugged(),
            _ => false,
        }
    }
    /// Where a tone can go: the open floor, up to a cord.
    fn toned(&self, x: i32, y: i32) -> bool {
        matches!(self.room.get(x, y), b'.' | b'S' | b'T') && !self.laid((x, y))
    }
    /// Counts up the floor each tone has, and marks those that have too
    /// little. Gives the most that any has.
    fn spaces(&mut self) -> usize {
        let mut most = 0;
        for i in 0..self.tones.len() {
            let t = at(self.tones[i].x, self.tones[i].y);
            let n = field(t, &|x, y| self.toned(x, y)).iter().filter(|&&d| d != u16::MAX).count();
            self.tones[i].held = n <= self.few;
            most = most.max(n);
        }
        most
    }
    /// Whether you may step from one tile to the next with things as they are.
    fn lets(&self, from: (i32, i32), to: (i32, i32)) -> bool {
        let c = self.room.get(to.0, to.1);
        let Some(t) = &self.trailing else {
            // At a jack you can get round the end of a cord, to either side.
            return !self.laid(to) || jack(c) || jack(self.room.get(from.0, from.1));
        };
        if t.way.len() >= 2 && t.way[t.way.len() - 2] == to {
            return true;
        }
        !self.laid(to) && !t.way.contains(&to) && t.way.len() < self.most && (!jack(c) || c == t.kind)
    }

    pub fn update(&mut self, inp: Input, ev: &mut Vec<Event>) -> Now {
        if self.held > 0 {
            self.held += 1;
            return if self.held > HELD { Now::Through } else { Now::On };
        }
        let before = self.you;
        let from = self.tile();
        let speed = if inp.hurry { HURRY } else { WALK };
        let mut you = self.you;
        you.walk(inp.dx, inp.dy, speed, &|x, y| {
            let t = at(x, y);
            !self.solid(t.0, t.1)
        });
        // A cord is thin: it is where your feet are that counts. So try both
        // ways, and then each.
        let ok = |w: &Walker, me: &Exchange| {
            let to = at(w.x, w.y);
            to == from || (to.0 - from.0).abs() + (to.1 - from.1).abs() == 1 && me.lets(from, to)
        };
        if !ok(&you, self) {
            let (x, y) = (Walker { y: before.y, vy: 0.0, ..you }, Walker { x: before.x, vx: 0.0, ..you });
            let stop = Walker { x: before.x, y: before.y, vx: 0.0, vy: 0.0, walked: before.walked, ..you };
            if let Some(t) = &self.trailing {
                let to = at(you.x, you.y);
                if t.way.len() >= self.most && !self.taut && !t.way.contains(&to) {
                    self.taut = true;
                    ev.push(Event::Taut);
                }
            }
            you = if inp.dx != 0.0 && ok(&x, self) { x } else if inp.dy != 0.0 && ok(&y, self) { y } else { stop };
        }
        self.you = you;
        if stepped(before.walked, self.you.walked) {
            ev.push(Event::Step);
        }
        let to = self.tile();
        if to != from {
            self.taut = false;
            self.pay_out(to, ev);
        }
        if inp.still && self.trailing.take().is_some() {
            ev.push(Event::LetGo);
        }
        if inp.act {
            self.hand(ev);
        }
        if self.tones(ev) {
            return Now::Lost;
        }
        if !self.tones.is_empty() {
            self.space = self.spaces();
            if self.tones.iter().all(|t| t.held) {
                self.held = 1;
                ev.push(Event::Signed);
            }
            return Now::On;
        }
        if self.room.get(to.0, to.1) == b'E' { Now::Through } else { Now::On }
    }

    /// You are on another tile, with a cord in your hand or not.
    fn pay_out(&mut self, to: (i32, i32), ev: &mut Vec<Event>) {
        let Some(t) = &mut self.trailing else { return };
        let n = t.way.len();
        if n >= 2 && t.way[n - 2] == to {
            t.way.pop();
            return;
        }
        t.way.push(to);
        let c = self.room.get(to.0, to.1);
        if jack(c) && c == t.kind {
            let cord = self.trailing.take().unwrap();
            self.cords.push(cord);
            ev.push(Event::PlugIn);
        }
    }

    /// Z: at a jack, take the cord up, or pull out what is in it.
    fn hand(&mut self, ev: &mut Vec<Event>) {
        let me = self.tile();
        let c = self.room.get(me.0, me.1);
        if self.trailing.is_some() {
            return;
        }
        if jack(c) && !self.laid(me) {
            self.trailing = Some(Cord { way: vec![me], kind: c });
            ev.push(Event::PickUp);
        } else if let Some(i) = self.to_pull() {
            self.cords.remove(i);
            ev.push(Event::LetGo);
        }
    }

    /// The cord you could pull out from here: one with an end within reach.
    pub fn to_pull(&self) -> Option<usize> {
        let me = self.tile();
        let near = |t: &(i32, i32)| (t.0 - me.0).abs().max((t.1 - me.1).abs()) <= 1;
        self.cords.iter().position(|k| near(&k.way[0]) || k.way.last().is_some_and(near))
    }

    /// True if one of them has touched you or the cord in your hand.
    fn tones(&mut self, ev: &mut Vec<Event>) -> bool {
        let you = (self.you.x, self.you.y);
        let safe = jack(self.room.get(self.tile().0, self.tile().1));
        for i in 0..self.tones.len() {
            let mut t = self.tones[i];
            if t.held {
                continue;
            }
            if self.turn > 0.0 && !safe {
                // It leans toward whoever is on the line.
                let speed = t.vx.hypot(t.vy);
                let (dx, dy) = (you.0 - t.x, you.1 - t.y);
                let side = (t.vx * dy - t.vy * dx).signum() * self.turn;
                let (c, s) = (side.cos(), side.sin());
                (t.vx, t.vy) = (t.vx * c - t.vy * s, t.vx * s + t.vy * c);
                let k = speed / t.vx.hypot(t.vy);
                (t.vx, t.vy) = (t.vx * k, t.vy * k);
            }
            let free = |x: f32, y: f32| {
                let p = at(x, y);
                self.toned(p.0, p.1)
            };
            const R: f32 = 4.0;
            if !free(t.x + t.vx + R * t.vx.signum(), t.y) {
                t.vx = -t.vx;
            } else {
                t.x += t.vx;
            }
            if !free(t.x, t.y + t.vy + R * t.vy.signum()) {
                t.vy = -t.vy;
            } else {
                t.y += t.vy;
            }
            self.tones[i] = t;
            let on = at(t.x, t.y);
            if self.trailing.as_ref().is_some_and(|c| c.way.contains(&on)) {
                ev.extend([Event::Cut, Event::Caught]);
                return true;
            }
            if !safe && (t.x - you.0).hypot(t.y - you.1) < REACH {
                ev.push(Event::Caught);
                return true;
            }
        }
        false
    }
}
