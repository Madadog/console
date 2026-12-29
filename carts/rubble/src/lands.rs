//! The land on top of it all: hills under an open sky, and in each land a way
//! down. The lie of the land follows from the seed and the place alone, so one
//! land runs on into the next.
//!
//! This file says what lies where. `soils.rs` has the ground itself, `marks.rs`
//! what stands on it, `mouths.rs` the ways down, `village.rs` the village,
//! `plants.rs` what grows wild and `delves.rs` what is hidden underneath.

use crate::atlas::*;
use crate::cells::*;
use crate::foes::kit;
use crate::gen::*;
use crate::ops::*;
use crate::soils::{self, DEEP, MIX, SPAN};
use crate::props::prop_size;
use crate::yard::Yard;
use std::sync::Arc;

/// The row of rooms with the ways down in it.
const CELLAR: i32 = SKY - 1;
/// How far apart the way down and the waystone are.
const WALK: i32 = 300;
/// How far a level stretch takes to go over into the hills, and the least room
/// there is between two of them.
const FADE: i32 = 50;
const APART: i32 = 40;
/// Room kept free at a land's sides, and at the cliffs.
const SIDE: i32 = MIX + FADE;
const CLIFFS: i32 = 200;

/// What a stretch of a land is given to.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Mark {
    /// The way down.
    Mouth,
    /// The waystone, and where one arrives.
    Stone,
    /// The village at home, round its waystone.
    Village,
    // The peaks: a frozen lake, a hunter's camp, a gorge and an old watchtower.
    Tarn,
    Camp,
    Gorge,
    Watch,
    // The barrows: a grave with a crypt under it, a ring of stones, a chapel
    // without a roof, and rows of graves.
    Crypt,
    Circle,
    Chapel,
    Graves,
    // Gloamwood: a hut on stilts, toadstools as high as a house, a fallen giant
    // and a den under the roots.
    Hut,
    Toadstools,
    Fallen,
    Den,
    // The vale: a windmill, a farm, a brook with a bridge over it.
    Mill,
    Farm,
    Brook,
    // The mire: a wreck, a walk of boards, a hall that sank.
    Wreck,
    Boards,
    Drowned,
    // The dunes: an oasis, a temple's pillars, the ribs of something huge, and
    // a caravan at rest.
    Oasis,
    Temple,
    Ribs,
    Caravan,
    // The cinders: a causeway over lava, a spire of glass, a mine head and a
    // smithy.
    Causeway,
    Spire,
    Mine,
    Smithy,
    /// Water, or whatever a land has in its place.
    Pool,
}

impl Mark {
    /// How far it goes to either side.
    fn half(self) -> i32 {
        match self {
            Mark::Mouth | Mark::Stone | Mark::Fallen | Mark::Hut => 60,
            Mark::Village => 180,
            Mark::Tarn | Mark::Oasis | Mark::Temple | Mark::Causeway => 86,
            Mark::Camp | Mark::Den | Mark::Spire | Mark::Smithy => 56,
            Mark::Gorge | Mark::Wreck | Mark::Drowned | Mark::Ribs => 80,
            Mark::Watch | Mark::Mill => 44,
            Mark::Crypt | Mark::Circle | Mark::Chapel | Mark::Caravan => 72,
            Mark::Graves | Mark::Toadstools | Mark::Brook | Mark::Mine => 64,
            Mark::Farm | Mark::Boards => 96,
            Mark::Pool => 42,
        }
    }

    /// Whether it goes far down, too.
    pub(crate) fn deep(self) -> bool {
        matches!(self, Mark::Mouth | Mark::Gorge | Mark::Crypt | Mark::Chapel | Mark::Den | Mark::Drowned | Mark::Temple | Mark::Ribs | Mark::Causeway | Mark::Mine)
    }

    /// Whether one can roam about on it.
    pub(crate) fn dry(self) -> bool {
        !self.deep() && !matches!(self, Mark::Stone | Mark::Village | Mark::Tarn | Mark::Oasis | Mark::Brook | Mark::Boards | Mark::Pool | Mark::Wreck)
    }

    /// Whether grass grows there as anywhere else.
    fn grassy(self) -> bool {
        !matches!(self, Mark::Mouth | Mark::Village | Mark::Crypt)
    }
}

/// The places a land may have, and how many pools at most.
fn marks_of(land: Land) -> ([Mark; 4], usize) {
    match land {
        Land::Peaks => ([Mark::Tarn, Mark::Camp, Mark::Gorge, Mark::Watch], 1),
        Land::Barrows => ([Mark::Crypt, Mark::Circle, Mark::Chapel, Mark::Graves], 0),
        Land::Wood => ([Mark::Hut, Mark::Toadstools, Mark::Fallen, Mark::Den], 1),
        Land::Vale => ([Mark::Mill, Mark::Farm, Mark::Brook, Mark::Pool], 2),
        Land::Mire => ([Mark::Wreck, Mark::Boards, Mark::Drowned, Mark::Pool], 5),
        Land::Dunes => ([Mark::Oasis, Mark::Temple, Mark::Ribs, Mark::Caravan], 0),
        Land::Cinders => ([Mark::Causeway, Mark::Spire, Mark::Mine, Mark::Smithy], 3),
    }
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

impl Lot {
    /// The seed of whatever is made up there.
    pub(crate) fn seed(&self, world: u32) -> u32 {
        hash(self.x, self.what as i32, world ^ 0x107)
    }
}

/// The seed of the hills.
fn hills(world: u32) -> u32 {
    world ^ 0x1A4D
}

/// What stands where in a land. The rest of it is wild. All of it keeps well
/// clear of the land's edges, where the ground has to meet the next one's.
pub(crate) fn lots(lay: &Lay) -> Vec<Lot> {
    let lot = |what: Mark, x: i32| {
        Lot { what, x, y: soils::plain(x, what.half(), hills(lay.world)), half: what.half() }
    };
    let (x0, gate) = (lay.x * ROOM_W, (lay.x + lay.gate.col) * ROOM_W + lay.gate.x);
    let stone = if lay.gate.col >= WIDE / 2 { gate - WALK } else { gate + WALK };
    let mut v = vec![lot(Mark::Mouth, gate), lot(if lay.tract.land == HOME { Mark::Village } else { Mark::Stone }, stone)];
    // The places go wherever there is room for them, in any order, and then the
    // pools.
    let mut r = Rng::new(hash(lay.tract.land, 9, lay.world ^ 0x107));
    let (from, to) = (x0 + if lay.tract.land == 0 { CLIFFS } else { SIDE }, x0 + SPAN - if lay.tract.land == LANDS - 1 { CLIFFS } else { SIDE });
    let (mut marks, pools) = marks_of(lay.tract.place());
    for i in (1..marks.len()).rev() {
        marks.swap(i, r.range(0, i as i32) as usize);
    }
    for what in marks.into_iter().chain(std::iter::repeat_n(Mark::Pool, pools)) {
        let need = 2 * (what.half() + APART);
        let mut taken: Vec<(i32, i32)> = v.iter().map(|l| (l.x - l.half, l.x + l.half)).collect();
        taken.extend([(from - APART, from - APART), (to + APART, to + APART)]);
        taken.sort_unstable();
        let gaps: Vec<(i32, i32)> = taken.windows(2).map(|w| (w[0].1, w[1].0)).filter(|g| g.1 - g.0 >= need).collect();
        if gaps.is_empty() {
            continue;
        }
        let g = gaps[r.range(0, gaps.len() as i32 - 1) as usize];
        let spare = g.1 - g.0 - need;
        v.push(lot(what, g.0 + need / 2 + r.range(0, spare)));
    }
    v
}

/// From where to where something may lie about in a land: not up the cliffs at
/// the world's ends.
pub(crate) fn wilds_of(t: Tract) -> (i32, i32) {
    let (x0, _, w, _) = t.bounds();
    (x0 + if t.land == 0 { CLIFFS } else { 60 }, x0 + w - if t.land == LANDS - 1 { CLIFFS } else { 60 })
}

/// Where villagers may stand: in the world's cells, at foot height.
pub(crate) fn doorsteps(lay: &Lay) -> Vec<(i32, i32)> {
    village(lay).map_or(Vec::new(), |l| crate::village::doorsteps(&l, lay.world))
}

/// The village's ground, if it is in this land.
pub(crate) fn village(lay: &Lay) -> Option<Lot> {
    lots(lay).into_iter().find(|l| l.what == Mark::Village)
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
    /// The ground of a whole land.
    pub(crate) fn of(lay: &Lay) -> Ground {
        Ground { x: 0, y: 0, seed: hills(lay.world), lots: lots(lay) }
    }

    /// The first row of ground in a column of the world.
    pub(crate) fn top(&self, x: i32) -> i32 {
        // Level ground counts for less and less past its ends.
        let (mut sum, mut all) = (0.0, 0.0);
        for l in &self.lots {
            let off = (l.x - x).abs() - l.half;
            if off <= 0 {
                return l.y;
            }
            if off < FADE {
                let t = 1.0 - off as f32 / FADE as f32;
                let k = t * t * (3.0 - 2.0 * t);
                (sum, all) = (sum + k * l.y as f32, all + k);
            }
        }
        if all >= 1.0 {
            return (sum / all) as i32;
        }
        let wild = soils::wild(x, self.seed);
        if all == 0.0 { wild } else { (sum + (1.0 - all) * wild as f32) as i32 }
    }

    /// Whether grass grows in a column.
    fn grassy(&self, x: i32) -> bool {
        self.lots.iter().all(|l| l.what.grassy() || (l.x - x).abs() > l.half - 8)
    }

    pub(crate) fn paint(&self, to: &mut Canvas) {
        to.px.fill(EMPTY);
        let mut was = self.top(self.x + to.x - 1);
        let mut top = self.top(self.x + to.x);
        for i in 0..to.w {
            let x = self.x + to.x + i;
            let next = self.top(x + 1);
            let lies = (was - top).abs() <= 1 && (next - top).abs() <= 1;
            let mut put = |y: i32, m: Mat| {
                let y = y - self.y - to.y;
                if (0..to.h).contains(&y) {
                    to.px[(y * to.w + i) as usize] = m;
                }
            };
            let (y0, y1) = (self.y + to.y, self.y + to.y + to.h);
            if top < y1 + 12 && self.grassy(x) {
                let (tall, tip) = soils::blades(x, self.seed);
                (top - tall..top).for_each(|y| put(y, GRASS));
                if tip != GRASS {
                    put(top - tall, tip);
                }
            }
            for y in top.max(y0)..y1.min(top + DEEP) {
                put(y, soils::soil(x, y, y - top, lies, self.seed));
            }
            for y in (top + DEEP).max(y0)..y1 {
                put(y, ROCK);
            }
            (was, top) = (top, next);
        }
    }
}

/// One land, laid out.
pub(crate) fn begin(lay: Lay, seed: u32, route: Route) -> Works {
    let (x0, y0, w, _) = lay.tract.bounds();
    let all = Ground::of(&lay);
    let (mouth, stone) = (all.lots[0], all.lots[1]);
    let ground = |x: i32, y: i32| Ground { x, y, ..all.clone() };
    // Where there is air between two rooms.
    let tops: Vec<i32> = (0..=lay.w * 4).map(|i| all.top(x0 + (i * ROOM_W / 4).min(w - 1))).collect();
    let mut rooms: Vec<Room> = (0..lay.w * lay.h)
        .map(|i| {
            let (cx, cy) = (i % lay.w, i / lay.w);
            let (x, y) = (lay.x + cx, lay.y + cy);
            let air = |k: i32, y: i32| tops[k as usize] > y;
            let mut doors = 0;
            for (d, there) in [
                (LEFT, x > 0 && air(cx * 4, y * ROOM_H + 24)),
                (RIGHT, x < LANDS * WIDE - 1 && air(cx * 4 + 4, y * ROOM_H + 24)),
                (UP, cy > 0 && (0..5).any(|k| air(cx * 4 + k, y * ROOM_H))),
                (DOWN, (0..5).any(|k| air(cx * 4 + k, (y + 1) * ROOM_H))),
            ] {
                doors |= if there { d } else { 0 };
            }
            Room { x, y, doors, open: doors, theme: Theme::Open, style: 0, dist: 0, on_path: false, pits: true, laden: true, ways: doors, closet: 0, high: 0, ops: vec![Op::Land(Arc::new(ground(x * ROOM_W, y * ROOM_H)))], things: Vec::new() }
        })
        .collect();
    let at = |x: i32, y: i32| ((y / ROOM_H) * lay.w + (x - x0) / ROOM_W) as usize;
    let exit = (CELLAR * lay.w + lay.gate.col) as usize;
    rooms[exit].theme = Theme::Exit;
    // Down the shaft from wherever its top is.
    for cy in (mouth.y - 8) / ROOM_H..CELLAR {
        rooms[(cy * lay.w + lay.gate.col) as usize].doors |= DOWN;
        rooms[((cy + 1) * lay.w + lay.gate.col) as usize].doors |= UP;
    }
    let mut yard = Yard::new(lay, &all);
    crate::delves::dig(&mut yard);
    crate::plants::sow(&mut yard);
    crate::mouths::open(&mut yard, &mouth, y0 + CELLAR * ROOM_H + FLOOR);
    for l in &all.lots[1..] {
        crate::marks::build(&mut yard, l);
    }
    // Room for villagers.
    let steps = doorsteps(&lay);
    yard.things.retain(|t| !matches!(t.0, Thing::Prop(_)) || steps.iter().all(|s| (s.0 - t.1).abs() > 14 || (s.1 - t.2).abs() > 30));
    let backs = yard.deal(&mut rooms);
    let start = at(stone.x, stone.y - 8);
    let arrive = (stone.x + if stone.x < mouth.x { -26 } else { 26 }, stone.y);
    let mut f = Floor { route, den: &DENS[route.biome as usize][0], depth: 0, seed, lay, w: lay.w, h: lay.h, rooms, start, exit, arrive, well: None, cracks: Vec::new(), secrets: Vec::new(), gaps: gaps(&lay), sealed: false, backs };
    f.cut_gate();
    f.seep();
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

/// The cells of a box, wherever in the land it lies.
fn glance(f: &Floor, x: i32, y: i32, w: i32, h: i32) -> Vec<Mat> {
    let mut all = vec![ROCK; (w * h) as usize];
    let mut y0 = y;
    while y0 < y + h {
        let y1 = (y + h).min((y0.div_euclid(ROOM_H) + 1) * ROOM_H);
        let mut x0 = x;
        while x0 < x + w {
            let x1 = (x + w).min((x0.div_euclid(ROOM_W) + 1) * ROOM_W);
            if let Some(i) = f.room_at(x0, y0) {
                let mut px = vec![ROCK; ((x1 - x0) * (y1 - y0)) as usize];
                f.paint_room(i, &mut Canvas { px: &mut px, x: x0.rem_euclid(ROOM_W), y: y0.rem_euclid(ROOM_H), w: x1 - x0, h: y1 - y0 }, false);
                for (k, row) in px.chunks_exact((x1 - x0) as usize).enumerate() {
                    let at = ((y0 - y + k as i32) * w + x0 - x) as usize;
                    all[at..at + row.len()].copy_from_slice(row);
                }
            }
            x0 = x1;
        }
        y0 = y1;
    }
    all
}

/// Moves in whoever lives there, and puts loose things where they fit: up out
/// of whatever is in their way, and off each other.
pub(crate) fn settle(f: &mut Floor, i: usize) {
    crate::wilds::settle(f, i);
    /// How far up a thing may be moved.
    const UP: i32 = 24;
    let mut taken: Vec<(i32, i32, i32, i32)> = Vec::new();
    let ground = f.rooms[i].ops.iter().find_map(|o| if let Op::Land(g) = o { Some(g.clone()) } else { None });
    let mut things = std::mem::take(&mut f.rooms[i].things);
    things.retain_mut(|(t, x, y)| {
        let (w, h) = match t {
            Thing::Prop(p) => prop_size(*p),
            Thing::Site(_) | Thing::Tool(_) | Thing::Potion => (8, 12),
            // Those sleep in the ground, or in what is on it.
            Thing::Foe(Foe::Wight | Foe::Lurker) | Thing::Elite(Foe::Wight | Foe::Lurker, _) | Thing::Great(Foe::Wight | Foe::Lurker) => return true,
            Thing::Foe(k) | Thing::Elite(k, _) => (kit(*k).w, kit(*k).h),
            Thing::Great(k) => crate::great::of(*k).map_or((0, 0), |g| (g.w, g.h)),
            _ => return true,
        };
        let room_at = |x: i32, y: i32| {
            let (x0, y0) = (x - w / 2, y - h - UP);
            let cells = glance(f, x0, y0, w, h + UP);
            let blocked = |up: i32| {
                let from = (UP - up) * w;
                cells[from as usize..(from + w * h) as usize].iter().any(|&m| matches!(info(m).kind, Kind::Solid | Kind::Powder) && !is_platform(m))
                    || taken.iter().any(|b| x0 < b.0 + b.2 && b.0 < x0 + w && y - up - h < b.1 + b.3 && b.1 < y - up)
            };
            (0..=UP).find(|&up| !blocked(up)).map(|up| (x, y - up))
        };
        if let (Thing::Foe(_) | Thing::Elite(..) | Thing::Great(_), Some(g)) = (&t, &ground) {
            // Those can stand a bit to the side as well.
            let along = [0, -14, 14, -28, 28, -42, 42].into_iter().map(|dx| *x + dx).find_map(|to| room_at(to, *y + g.top(to) - g.top(*x)));
            (*x, *y) = along.unwrap_or((*x, *y));
            return along.is_some();
        }
        let Some(at) = room_at(*x, *y) else { return false };
        (*x, *y) = at;
        taken.push((*x - w / 2, *y - h, w, h));
        true
    });
    f.rooms[i].things = things;
}
