//! TRIPLICATE. White, pink, yellow. What you do is taken down; hand the sheet
//! in (Z) and the room is as it was, with the last one of you in it, doing it
//! again. Three sheets to a set, so two copies and you. X tears up the sheet
//! you are on. Nothing runs until you do.
//!
//! What lives here has a red pen. It goes for whoever is moving, nearest
//! first, and strikes them out. In the box you are in order, and it can't
//! touch you: so it wants all three boxes, all at once.

use super::*;
use crate::sim::{HURRY, WALK};

/// `#` wall, `.` floor, `1`-`4` plates, `5`-`8` their doors, `S`, `E`, `X` a
/// box, `K` the one with the pen.
pub const ROOMS: &[Rows] = &[
    [
        "####################",
        "####################",
        "####################",
        "##.....####......###",
        "##.....####......###",
        "##.S......5....E.###",
        "##.....####......###",
        "##.....####......###",
        "##..1..#############",
        "####################",
        "####################",
    ],
    // One for the first door, one through it for the second.
    [
        "####################",
        "#......#.....#.....#",
        "#......#.....#.....#",
        "#..1...#..2..#.....#",
        "#......#.....#.....#",
        "#.S....5.....6...E.#",
        "#......#.....#.....#",
        "#......#.....#.....#",
        "#......#.....#.....#",
        "#......#.....#.....#",
        "####################",
    ],
    // Three doors and only two copies: one of them has to do two jobs.
    [
        "####################",
        "#...1..............#",
        "#.######.#########.#",
        "#.######.#...3...#.#",
        "#.######.#.#####.#.#",
        "#.S......5.......#.#",
        "#.######.#.#######.#",
        "#.######.#.6......7#",
        "#.######.#.#######.#",
        "#...2....#.#.....E.#",
        "####################",
    ],
    // Two plates on this side of the door and one on the other: whoever goes
    // first has to do one, and then the other, and leave the next one time.
    [
        "####################",
        "#......#...........#",
        "#.1....#....2......#",
        "#......5...........#",
        "#......#...........#",
        "#.S....#############",
        "#......6.....7.....#",
        "#......#.....#...E.#",
        "#.3....#.....#.....#",
        "#......#.....#.....#",
        "####################",
    ],
    // THE EXAMINER.
    [
        "####################",
        "#..................#",
        "#.X..............X.#",
        "#.....###..###.....#",
        "#.....#......#.....#",
        "#.........K........#",
        "#.....#......#.....#",
        "#.....###..###.....#",
        "#........S.........#",
        "#........X.........#",
        "####################",
    ],
    [
        "####################",
        "#X......#..#......X#",
        "#.......#..#.......#",
        "#..##...#..#...##..#",
        "#..##..........##..#",
        "#........KX........#",
        "#..##..........##..#",
        "#..##...#..#...##..#",
        "#.......#..#.......#",
        "#..S....#..#.......#",
        "####################",
    ],
    [
        "####################",
        "#X..#..........#..X#",
        "#...#..........#...#",
        "#......######......#",
        "#......#.X..#......#",
        "#...#..#....#..#...#",
        "#...#...K......#...#",
        "#...#..######..#...#",
        "#..................#",
        "#...#....S.....#...#",
        "####################",
    ],
];

/// The longest a sheet can be: there are only so many lines on it.
pub const LONGEST: usize = 20 * 60;
/// Frames that all three have to be in their boxes.
pub const TO_SIGN: u32 = 50;
/// Sheets that can be struck out before the whole thing is sent back.
pub const STRIKES: u32 = 5;
const REACH: f32 = 12.0;

/// How fast it goes, by room.
const SPEED: [f32; 7] = [0.0, 0.0, 0.0, 0.0, 1.45, 1.6, 1.7];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark {
    pub x: f32,
    pub y: f32,
    pub fx: f32,
    pub fy: f32,
    pub walked: f32,
}

#[derive(Clone, Debug)]
pub struct Copy {
    pub way: std::rc::Rc<Vec<Mark>>,
    /// Struck out at this frame of it.
    pub struck: Option<usize>,
}

impl Copy {
    /// Where it is, `t` frames in: where it stopped, once it has.
    pub fn at(&self, t: usize) -> Mark {
        self.way[self.struck.unwrap_or(t).min(t).min(self.way.len() - 1)]
    }
}

#[derive(Clone, Debug)]
pub struct Copies {
    pub room: Room,
    pub you: Walker,
    pub copies: Vec<Copy>,
    /// This sheet so far.
    sheet: Vec<Mark>,
    /// Frames since anybody moved off: 0 until you do.
    pub clock: usize,
    /// Plates that are down, by bit.
    pub down: u8,
    pub pen: Option<Mover>,
    /// Whom it is after: 0-1 a copy, 2 you.
    pub after: Option<usize>,
    /// Frames since each of the three last moved.
    rest: [u32; 3],
    speed: f32,
    pub signing: u32,
    pub strikes: u32,
    pub gentle: bool,
    /// Frames since something was handed in or torn up, for the view.
    pub since: u32,
}

impl Copies {
    pub fn new(room: Room, n: usize, gentle: bool) -> Copies {
        let mut c = Copies {
            you: Walker::default(),
            copies: Vec::new(),
            sheet: Vec::new(),
            clock: 0,
            down: 0,
            pen: None,
            after: None,
            rest: [0; 3],
            speed: SPEED[n] * if gentle { 0.85 } else { 1.0 },
            signing: 0,
            strikes: 0,
            gentle,
            since: 1000,
            room,
        };
        c.rewind();
        c
    }
    /// Everything back where it was, and the copies about to go again.
    fn rewind(&mut self) {
        let (x, y) = middle(self.room.find(b'S'));
        self.you = Walker::at(x, y);
        self.pen = self.room.all(b'K').first().map(|&k| Mover::on(k));
        (self.after, self.rest) = (None, [99; 3]);
        (self.clock, self.down, self.signing, self.since) = (0, 0, 0, 0);
        self.sheet = vec![self.mark()];
        for c in &mut self.copies {
            c.struck = None;
        }
    }
    fn mark(&self) -> Mark {
        let y = &self.you;
        Mark { x: y.x, y: y.y, fx: y.fx, fy: y.fy, walked: y.walked }
    }
    pub fn tile(&self) -> (i32, i32) {
        at(self.you.x, self.you.y)
    }
    /// Which sheet of the set you are on, 0-2.
    pub fn number(&self) -> usize {
        self.copies.len()
    }
    pub fn boxes(&self) -> Vec<(i32, i32)> {
        self.room.all(b'X')
    }
    /// Where all of them are: the copies that haven't been struck out, and you.
    pub fn everyone(&self) -> [Option<(f32, f32)>; 3] {
        let mut v = [None; 3];
        for (i, c) in self.copies.iter().enumerate().filter(|c| c.1.struck.is_none()) {
            let m = c.at(self.clock);
            v[i] = Some((m.x, m.y));
        }
        v[2] = Some((self.you.x, self.you.y));
        v
    }
    pub fn open(&self, door: u8) -> bool {
        self.down >> (door - b'5') & 1 != 0
    }

    pub fn update(&mut self, inp: Input, ev: &mut Vec<Event>) -> Now {
        self.since += 1;
        if inp.act && self.clock > 0 {
            if self.copies.len() < 2 {
                self.copies.push(Copy { way: std::rc::Rc::new(std::mem::take(&mut self.sheet)), struck: None });
                ev.push(Event::HandIn);
            } else {
                // That is the set. Another.
                self.copies.clear();
                ev.push(Event::TornUp);
            }
            self.rewind();
            return Now::On;
        }
        if inp.still {
            if self.clock > 0 && self.since > 20 {
                ev.push(Event::TornUp);
                self.rewind();
            }
            return Now::On;
        }
        if self.clock == 0 && inp.dx == 0.0 && inp.dy == 0.0 {
            return Now::On;
        }
        let before = (self.you.walked, self.everyone());
        self.clock += 1;
        let (room, down) = (&self.room, self.down);
        let you = (self.you.x, self.you.y);
        let on = |x: f32, y: f32| at(x, y);
        self.you.walk(inp.dx, inp.dy, if inp.hurry { HURRY } else { WALK }, &|x, y| {
            let t = on(x, y);
            match room.get(t.0, t.1) {
                b'#' => false,
                // A door doesn't shut on anybody.
                d @ b'5'..=b'8' => down >> (d - b'5') & 1 != 0 || over(you, t),
                _ => true,
            }
        });
        if self.sheet.len() < LONGEST {
            self.sheet.push(self.mark());
        }
        if stepped(before.0, self.you.walked) {
            ev.push(Event::Step);
        }
        let now = self.everyone();
        for i in 0..3 {
            let moved = matches!((before.1[i], now[i]), (Some(a), Some(b)) if (a.0 - b.0).hypot(a.1 - b.1) > 0.05);
            self.rest[i] = if moved { 0 } else { self.rest[i] + 1 };
        }
        self.plates(&now, ev);
        if self.examine(&now, ev) {
            self.strikes += 1;
            if self.strikes >= STRIKES && !self.gentle {
                ev.push(Event::Caught);
                return Now::Lost;
            }
            self.rewind();
            return Now::On;
        }
        let boxes = self.boxes();
        if boxes.is_empty() {
            let t = self.tile();
            return if self.room.get(t.0, t.1) == b'E' { Now::Through } else { Now::On };
        }
        let in_order = boxes.iter().all(|&b| self.everyone().iter().flatten().any(|p| at(p.0, p.1) == b));
        self.signing = if in_order { self.signing + 1 } else { 0 };
        if self.signing == TO_SIGN {
            ev.push(Event::Signed);
        }
        if self.signing > TO_SIGN + 40 { Now::Through } else { Now::On }
    }

    fn plates(&mut self, now: &[Option<(f32, f32)>; 3], ev: &mut Vec<Event>) {
        let was = self.down;
        self.down = 0;
        for p in now.iter().flatten() {
            let t = at(p.0, p.1);
            if let c @ b'1'..=b'4' = self.room.get(t.0, t.1) {
                self.down |= 1 << (c - b'1');
            }
        }
        for n in 0..4 {
            if (was ^ self.down) >> n & 1 != 0 {
                ev.push(Event::Plate(self.down >> n & 1 != 0));
            }
        }
    }

    /// The one with the pen. True if it has struck you out.
    fn examine(&mut self, now: &[Option<(f32, f32)>; 3], ev: &mut Vec<Event>) -> bool {
        let Some(mut pen) = self.pen else { return false };
        if self.signing >= TO_SIGN {
            return false;
        }
        let room = self.room.clone();
        let free = |x: i32, y: i32| !matches!(room.get(x, y), b'#' | b'5'..=b'8');
        let boxed = |p: (f32, f32)| {
            let t = at(p.0, p.1);
            room.get(t.0, t.1) == b'X'
        };
        let far = |p: (f32, f32)| (p.0 - pen.x).hypot(p.1 - pen.y);
        // It keeps to whoever it is after until they have stood still a while,
        // or are in order.
        self.after = self.after.filter(|&i| now[i].is_some_and(|p| !boxed(p)) && self.rest[i] < 40);
        if self.after.is_none() {
            self.after = (0..3)
                .filter(|&i| self.rest[i] < 4 && now[i].is_some_and(|p| !boxed(p) && sees(&room, (pen.x, pen.y), p)))
                .min_by(|&a, &b| far(now[a].unwrap()).total_cmp(&far(now[b].unwrap())));
        }
        let was = pen.walked;
        let mut you = false;
        match self.after.and_then(|i| now[i].map(|p| (i, p))) {
            Some((i, p)) => {
                let to = at(p.0, p.1);
                let next = pen.next(to, &free);
                pen.go(if next == to || pen.tile() == to { p } else { middle(next) }, self.speed);
                if (pen.x - p.0).hypot(pen.y - p.1) < REACH {
                    ev.push(Event::Struck(i == 2));
                    you = i == 2;
                    if let Some(c) = self.copies.get_mut(i) {
                        c.struck = Some(self.clock);
                    }
                    self.after = None;
                }
            }
            None => {
                let home = room.find(b'K');
                let next = pen.next(home, &free);
                pen.go(middle(next), self.speed * 0.7);
            }
        }
        if stepped(was, pen.walked) {
            ev.push(Event::Step);
        }
        self.pen = Some(pen);
        you
    }
}

fn over(p: (f32, f32), t: (i32, i32)) -> bool {
    let (x, y) = middle(t);
    (p.0 - x).abs() < TS / 2.0 + 5.0 && (p.1 - y).abs() < TS / 2.0 + 5.0
}

fn sees(room: &Room, a: (f32, f32), b: (f32, f32)) -> bool {
    let n = ((a.0 - b.0).hypot(a.1 - b.1) / 5.0) as i32 + 1;
    (0..=n).all(|i| {
        let k = i as f32 / n as f32;
        let t = at(a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
        room.get(t.0, t.1) != b'#'
    })
}
