//! LOWER GROUND. The stairwell's light, further down. It goes off if you stand
//! still, and comes on when you wave an arm (Z). With it on, some of the floor
//! is there; with it off, some other.
//!
//! What lives here is a coat. It only comes on in the dark; in the light it is
//! a coat. It can't fall over an edge, but what it is standing on can go.

use super::*;
use crate::sim::{HURRY, WALK};

/// `#` wall, `:` nothing, `.` floor, `o` there in the light, `x` there in the
/// dark, `S` start, `E` the way on, `K` a coat.
pub const ROOMS: &[Rows] = &[
    [
        "####################",
        "#::::::::::::::::::#",
        "#::::::::::::::::::#",
        "#....::::::::::....#",
        "#....::::::::::....#",
        "#.S..xxxxxxxxxx..E.#",
        "#....::::::::::....#",
        "#....::::::::::....#",
        "#::::::::::::::::::#",
        "#::::::::::::::::::#",
        "####################",
    ],
    // On, off, on again. Each has a way that goes nowhere.
    [
        "####################",
        "#::::::::..::::::::#",
        "#:::ooooo..ooo:::::#",
        "#:::o::::..::o:xxxx#",
        "#...o::::xx::o:x:::#",
        "#S..xxx::x:::::x..E#",
        "#...::x::x::::::o..#",
        "#:::::x::x::::::o::#",
        "#:::::x::..oooooo::#",
        "#:::::x::..xxx:::::#",
        "####################",
    ],
    // From here on it is on a timer as well, and you have to hurry.
    [
        "####################",
        "#ooooo::::::ooooooo#",
        "#o:::o::::::o:::::o#",
        "#o:::ooooooo.:::::o#",
        "#..:::::::::x:::::o#",
        "#S.:::::::::x:::...#",
        "#..:::::::::x:::...#",
        "#x::::::::..x::::x:#",
        "#xxxxxxxxx..:::::x:#",
        "#:::::::::::::..Ex:#",
        "####################",
    ],
    // One coat, on a ring. Nothing here will drop it but the last bridge.
    [
        "####################",
        "#::::::::::::::::::#",
        "#::::.........:::::#",
        "#::::.#######.:::::#",
        "#....K#######.xxx..#",
        "#.S...#######.xxx.E#",
        "#....K#######.xxx..#",
        "#::::.#######.:::::#",
        "#::::.........:::::#",
        "#::::::::::::::::::#",
        "####################",
    ],
    // THE CARETAKER.
    [
        "####################",
        "#::::::::::::::::::#",
        "#.....oooooooo.....#",
        "#.....::::::::.....#",
        "#.....::::::::.....#",
        "#.S...xxxxxxxx...K.#",
        "#.....::::::::.....#",
        "#.....::::::::.....#",
        "#.....oooooooo.....#",
        "#::::::::::::::::::#",
        "####################",
    ],
    // It has learnt to look first: it won't come over the dark while you stand
    // there waiting for it to.
    [
        "####################",
        "#......xx::xx......#",
        "#.####.::::::.####.#",
        "#.####.::::::.####.#",
        "#.####.::::::.####.#",
        "#.S.....xxxx.....K.#",
        "#.####.::::::.####.#",
        "#.####.::::::.####.#",
        "#.####.::::::.####.#",
        "#......xxxxxx......#",
        "####################",
    ],
    // Two.
    [
        "####################",
        "#K....xx....xx....K#",
        "#.###.::.##.::.###.#",
        "#.###.::.##.::.###.#",
        "#.###.::.##.::.###.#",
        "#.....xx.##.xx.....#",
        "#.###.::.##.::.###.#",
        "#.###.::.##.::.###.#",
        "#.###.::.##.::.###.#",
        "#.....xx..S.xx.....#",
        "####################",
    ],
];

/// Standing still for this long puts the light out.
pub const SETTLES: u32 = 66;
/// How long it takes a coat to go down, and to be sure that it has.
pub const FALLS: u32 = 74;
const REACH: f32 = 11.0;

/// By room: how long the light lasts however much you move (0: as long as you
/// do), how fast a coat is, and whether it looks before it steps.
const HOW: [(u32, f32, bool); 7] = [
    (0, 0.0, false),
    (0, 0.0, false),
    (190, 0.0, false),
    (0, 0.8, false),
    (0, 0.72, false),
    (200, 0.95, true),
    (170, 0.92, true),
];

#[derive(Clone, Debug)]
pub struct Coat {
    pub body: Mover,
    /// Frames since the floor went from under it, or 0.
    pub falls: u32,
}

#[derive(Clone, Debug)]
pub struct Dark {
    pub room: Room,
    pub you: Walker,
    pub lit: bool,
    /// Frames you have stood still for, and since the light last changed.
    pub still: u32,
    pub since: u32,
    pub coats: Vec<Coat>,
    /// Frames of light that are left, if it is on a timer as well.
    pub left: Option<u32>,
    lasts: u32,
    speed: f32,
    wary: bool,
    boss: bool,
}

pub fn holds(c: u8, lit: bool) -> bool {
    match c {
        b'#' | b':' => false,
        b'o' => lit,
        b'x' => !lit,
        _ => true,
    }
}

/// Well enough on its tile for the tiles round it not to matter.
fn settle(p: &mut f32) {
    let mid = (*p / TS).floor() * TS + TS / 2.0;
    *p = p.clamp(mid - 2.9, mid + 2.9);
}

impl Dark {
    pub fn new(room: Room, n: usize, gentle: bool) -> Dark {
        let (lasts, speed, wary) = HOW[n];
        let lasts = if gentle { lasts * 3 / 2 } else { lasts };
        let (x, y) = middle(room.find(b'S'));
        Dark {
            coats: room.all(b'K').into_iter().map(|k| Coat { body: Mover::on(k), falls: 0 }).collect(),
            room,
            you: Walker::at(x, y),
            lit: true,
            still: 0,
            since: 1000,
            left: (lasts > 0).then_some(lasts),
            lasts,
            speed: speed * if gentle { 0.8 } else { 1.0 },
            wary,
            boss: n >= BEFORE[0],
        }
    }
    pub fn tile(&self) -> (i32, i32) {
        at(self.you.x, self.you.y)
    }
    /// 0 to 1: how near the light is to going off.
    pub fn going(&self) -> f32 {
        if !self.lit {
            return 0.0;
        }
        let still = self.still as f32 / SETTLES as f32;
        still.max(self.left.map_or(0.0, |l| 1.0 - l as f32 / 60.0)).clamp(0.0, 1.0)
    }

    /// The light goes on or off, and the floor with it. False if yours did.
    fn turn(&mut self, lit: bool, ev: &mut Vec<Event>) -> bool {
        (self.lit, self.since, self.still) = (lit, 0, 0);
        self.left = (self.lasts > 0 && lit).then_some(self.lasts);
        ev.push(if lit { Event::LightOn } else { Event::LightOff });
        for c in self.coats.iter_mut().filter(|c| c.falls == 0) {
            let (x, y) = c.body.tile();
            if !holds(self.room.get(x, y), lit) {
                c.falls = 1;
                ev.push(Event::ItFalls);
            }
        }
        let (x, y) = self.tile();
        settle(&mut self.you.x);
        settle(&mut self.you.y);
        (self.you.vx, self.you.vy) = (0.0, 0.0);
        holds(self.room.get(x, y), lit)
    }

    pub fn update(&mut self, inp: Input, ev: &mut Vec<Event>) -> Now {
        self.since += 1;
        let before = self.you.walked;
        let speed = if inp.hurry { HURRY } else { WALK };
        let (room, lit) = (&self.room, self.lit);
        let (dx, dy) = if inp.still { (0.0, 0.0) } else { (inp.dx, inp.dy) };
        self.you.walk(dx, dy, speed, &|x, y| {
            let t = at(x, y);
            holds(room.get(t.0, t.1), lit)
        });
        if stepped(before, self.you.walked) {
            ev.push(Event::Step);
        }
        self.still = if self.you.speed() > 0.05 { 0 } else { self.still + 1 };
        if let Some(l) = &mut self.left {
            *l -= 1;
        }
        let stays = if !self.lit && inp.act {
            self.turn(true, ev)
        } else if self.lit && (self.still >= SETTLES || self.left == Some(0)) {
            self.turn(false, ev)
        } else {
            true
        };
        if !stays {
            ev.push(Event::Fell);
            return Now::Lost;
        }
        if self.coats(ev) {
            ev.push(Event::Caught);
            return Now::Lost;
        }
        let (x, y) = self.tile();
        let done = if self.boss { self.coats.iter().all(|c| c.falls > FALLS) } else { self.room.get(x, y) == b'E' };
        if done { Now::Through } else { Now::On }
    }

    /// Whatever they do in the dark. True if one of them has you.
    fn coats(&mut self, ev: &mut Vec<Event>) -> bool {
        let to = self.tile();
        let you = (self.you.x, self.you.y);
        let standing = self.still > 6;
        let mut got = false;
        for c in &mut self.coats {
            if c.falls > 0 {
                c.falls += 1;
                continue;
            }
            // It takes a moment to be anything but a coat.
            if self.lit || self.since < 16 || self.speed == 0.0 {
                continue;
            }
            let room = &self.room;
            let next = c.body.next(to, &|x, y| holds(room.get(x, y), false));
            let me = c.body.tile();
            let edge = self.wary && standing && room.get(next.0, next.1) == b'x' && room.get(me.0, me.1) != b'x';
            let was = c.body.walked;
            c.body.go(if next == me && me == to { you } else if edge { middle(me) } else { middle(next) }, self.speed);
            if stepped(was, c.body.walked) {
                ev.push(Event::Step);
            }
            got |= (c.body.x - you.0).hypot(c.body.y - you.1) < REACH;
        }
        got
    }
}
