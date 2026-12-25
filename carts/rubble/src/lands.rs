//! The land on top of it all: hills under an open sky, and in each land a way
//! down. The lie of the land follows from the seed and the place alone, so one
//! land runs on into the next.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::ops::*;
use crate::people::*;
use std::sync::Arc;
use Op::*;

/// Where the ground lies on the whole, in cells from the top of the world, and
/// how far down soil reaches.
const LEVEL: i32 = 660;
const SOIL: i32 = 26;
/// The row of rooms with the ways down in it.
const CELLAR: i32 = SKY - 1;
/// How far apart the way down and the waystone are.
const WALK: i32 = 300;

/// What a stretch of a land is given to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mark {
    /// The way down.
    Mouth,
    /// The waystone, and where one arrives.
    Stone,
    /// The village at home, round its waystone.
    Village,
}

/// A stretch of level ground with something on it: its middle and how high it
/// is, in the world's cells, and how far it goes either side.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Lot {
    pub what: Mark,
    pub x: i32,
    pub y: i32,
    pub half: i32,
}

/// What stands where in a land. The rest of it is wild. All of it keeps well
/// clear of the land's edges, where the ground has to meet the next one's.
pub(crate) fn lots(lay: &Lay) -> Vec<Lot> {
    let level = |x: i32| LEVEL - (bumps(x, 400, lay.world ^ 9) * 30.0) as i32;
    let lot = |what: Mark, x: i32, half: i32| Lot { what, x, y: level(x), half };
    let gate = lay.x * ROOM_W + lay.gate.col * ROOM_W + lay.gate.x;
    let stone = if lay.gate.col >= WIDE / 2 { gate - WALK } else { gate + WALK };
    let home = lay.tract.land == HOME;
    vec![lot(Mark::Mouth, gate, 60), if home { lot(Mark::Village, stone, 180) } else { lot(Mark::Stone, stone, 60) }]
}

/// The ground, as far as a room needs to know of it: where the room is in the
/// world, and where the ground is level.
#[derive(Clone, Debug)]
pub(crate) struct Ground {
    pub x: i32,
    pub y: i32,
    pub seed: u32,
    pub lots: Vec<Lot>,
}

impl Ground {
    /// The first row of ground in a column of the world.
    pub(crate) fn top(&self, x: i32) -> i32 {
        let hills = |x: i32| LEVEL - ((bumps(x, 210, self.seed) - 0.5) * 90.0 + (bumps(x, 60, self.seed ^ 1) - 0.5) * 26.0) as i32;
        let off = |l: &Lot| (l.x - x).abs() - l.half;
        let near = self.lots.iter().min_by_key(|l| off(l)).unwrap();
        let t = (off(near) as f32 / 50.0).clamp(0.0, 1.0);
        near.y + ((hills(x) - near.y) as f32 * t * t * (3.0 - 2.0 * t)) as i32
    }

    pub(crate) fn paint(&self, to: &mut Canvas) {
        for x in to.x..to.x + to.w {
            let top = self.top(self.x + x) - self.y;
            for y in to.y..to.y + to.h {
                let c = &mut to.px[((y - to.y) * to.w + x - to.x) as usize];
                *c = match y - top {
                    d if d < 0 => EMPTY,
                    0..2 => MOSS,
                    d if d < SOIL => CLAY,
                    _ => ROCK,
                };
            }
        }
    }
}

/// One land, laid out.
pub(crate) fn begin(lay: Lay, seed: u32, route: Route) -> Works {
    let (x0, y0, _, _) = lay.tract.bounds();
    let lots = lots(&lay);
    let (mouth, stone) = (lots[0], lots[1]);
    let ground = |x: i32, y: i32| Ground { x, y, seed: lay.world ^ 0x1A4D, lots: lots.clone() };
    let mut rooms: Vec<Room> = (0..lay.w * lay.h)
        .map(|i| {
            let (cx, cy) = (i % lay.w, i / lay.w);
            let (x, y) = (lay.x + cx, lay.y + cy);
            let sky = cy < CELLAR;
            let mut doors = 0;
            for (d, there) in [(LEFT, sky && x > 0), (RIGHT, sky && x < LANDS * WIDE - 1), (UP, sky && cy > 0), (DOWN, sky && cy < CELLAR - 1)] {
                doors |= if there { d } else { 0 };
            }
            Room { x, y, doors, open: doors, theme: Theme::Open, style: 0, dist: 0, on_path: false, pits: true, laden: true, ways: doors, closet: 0, high: 0, ops: vec![Op::Land(Arc::new(ground(x * ROOM_W, y * ROOM_H)))], things: Vec::new() }
        })
        .collect();
    let at = |x: i32, y: i32| ((y / ROOM_H) * lay.w + (x - x0) / ROOM_W) as usize;
    // A shaft from the grass down to a cellar, where the gate is.
    let exit = (CELLAR * lay.w + lay.gate.col) as usize;
    let (top, foot) = (mouth.y, y0 + CELLAR * ROOM_H + FLOOR);
    for i in [exit - lay.w as usize, exit] {
        let room = &mut rooms[i];
        let (gx, ry) = (lay.gate.x, room.y * ROOM_H);
        let mut cut = |x: i32, y: i32, w: i32, h: i32, m: Mat| room.ops.push(Rect(x, y - ry, w, h, m));
        cut(gx - HALF - 6, top - 4, 2 * HALF + 12, foot - 60 - top, STONE);
        cut(gx - HALF, top - 4, 2 * HALF, foot - top, EMPTY);
        cut(gx - 54, foot - 60, 108, 60, EMPTY);
        cut(gx - 60, foot, 120, 5, STONE);
        let mut y = foot - 24;
        while y > top - 10 {
            cut(gx - HALF + 4, y, 2 * HALF - 8, 3, GRATE);
            y -= 24;
        }
    }
    rooms[exit].theme = Theme::Exit;
    rooms[exit].doors = UP;
    rooms[exit - lay.w as usize].doors |= DOWN;
    rooms[exit].put(Thing::Torch, (lay.gate.x - 40).max(8), FLOOR - 34);
    let start = at(stone.x, stone.y - 8);
    let y = stone.y - rooms[start].y * ROOM_H;
    rooms[start].put(Thing::Site(SiteKind::Waystone), stone.x.rem_euclid(ROOM_W), y);
    let arrive = (stone.x + if stone.x < mouth.x { -26 } else { 26 }, stone.y);
    let mut f = Floor { route, depth: 0, seed, lay, w: lay.w, h: lay.h, rooms, start, exit, arrive, well: None, cracks: Vec::new(), secrets: Vec::new(), gaps: gaps(&lay), sealed: false };
    f.cut_gate();
    Works::new(f, Rng::new(seed), None)
}

/// Land runs on into land, and there is nothing over the sky.
fn gaps(lay: &Lay) -> Vec<(i32, i32, i32, i32)> {
    let (w, h) = (lay.w * ROOM_W, lay.h * ROOM_H);
    let mut v = vec![(5, 0, w - 10, 5)];
    if lay.tract.land > 0 {
        v.push((0, 0, 5, h - 5));
    }
    if lay.tract.land < LANDS - 1 {
        v.push((w - 5, 0, 5, h - 5));
    }
    v
}

/// Puts loose things where they fit.
pub(crate) fn settle(f: &mut Floor, _r: &mut Rng, i: usize) {
    crate::wilds::settle(f, i);
    let mut s = Scout::new(f, i);
    s.tidy(&mut f.rooms[i]);
}
