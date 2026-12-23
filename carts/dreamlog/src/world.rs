//! The places, as read from the maps in `maps.rs`, and what happens where two
//! kinds of ground touch.
//!
//! The map format, one character to a 16-pixel tile:
//!
//! ```text
//!  ' ' nothing       '#' wall          '.' floor       ':' a drop
//!  'a' 'b'  ground made of the word in blank A or B
//!  '1'-'4'  a plate; '5'-'8' the door that plate 1-4 holds open
//!  'H' a door only it can open (it stays open behind it)
//!  '+' something solid belonging to the place; '%' something you can walk on
//!  'S' where you come in    'L' a lamp
//!  'P' where it starts, and goes home to    'E' where it leads
//!  'w' a word, 's' a sign (each in the order the dream lists them)
//!  'k' the keepsake         'f' the blank form (STACKS)
//! ```
//!
//! Things stand on floor.

use crate::words::*;

pub const TS: f32 = 16.0;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Void,
    Wall,
    Floor,
    Drop,
    /// Blank A is 0, B is 1.
    Blank(u8),
    /// 0-3.
    Plate(u8),
    Door(u8),
    ItsDoor,
    Solid,
    Soft,
}

/// What is underfoot, once words and reactions are taken into account.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ground {
    None,
    Wall,
    Floor,
    Drop,
    Made(Matter),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Lamp(u8),
    /// The word, and whether it has been taken is up to the caller.
    Word(Word),
    Sign(u8),
    Keepsake,
    Form,
    /// Where it leads.
    End,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Thing {
    pub kind: Kind,
    pub x: i32,
    pub y: i32,
}

/// One dream as it is written in `maps.rs`.
pub struct Dream {
    pub page: Page,
    /// The manner is in ink: the pen refuses to change it.
    pub inked: bool,
    /// The way the wind blows here.
    pub wind: (i32, i32),
    /// The words lying about, in reading order of the `w`s.
    pub words: &'static [Word],
    pub rows: &'static [&'static str],
}

pub struct Map {
    pub w: i32,
    pub h: i32,
    pub tiles: Vec<Tile>,
    /// What each blank tile is made of now; `None` is bare floor.
    pub made: Vec<Option<Matter>>,
    pub things: Vec<Thing>,
    pub start: (i32, i32),
    pub home: Option<(i32, i32)>,
    pub wind: (i32, i32),
    /// The `H` doors, in reading order.
    pub its: Vec<(i32, i32)>,
}

const NEXT: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

impl Map {
    pub fn read(d: &Dream) -> Map {
        let h = d.rows.len() as i32;
        let w = d.rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
        let mut m = Map {
            w,
            h,
            tiles: vec![Tile::Void; (w * h) as usize],
            made: vec![None; (w * h) as usize],
            things: Vec::new(),
            start: (0, 0),
            home: None,
            wind: d.wind,
            its: Vec::new(),
        };
        let (mut lamps, mut signs, mut words) = (0, 0, 0);
        for (y, row) in d.rows.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                let (x, y) = (x as i32, y as i32);
                let mut put = |kind| m.things.push(Thing { kind, x, y });
                let tile = match ch {
                    b' ' => Tile::Void,
                    b'#' => Tile::Wall,
                    b':' => Tile::Drop,
                    b'a' | b'b' => Tile::Blank(ch - b'a'),
                    b'1'..=b'4' => Tile::Plate(ch - b'1'),
                    b'5'..=b'8' => Tile::Door(ch - b'5'),
                    b'H' => {
                        m.its.push((x, y));
                        Tile::ItsDoor
                    }
                    b'+' => Tile::Solid,
                    b'%' => Tile::Soft,
                    b'S' => {
                        m.start = (x, y);
                        Tile::Floor
                    }
                    b'P' => {
                        m.home = Some((x, y));
                        Tile::Floor
                    }
                    b'L' => {
                        put(Kind::Lamp(lamps));
                        lamps += 1;
                        Tile::Floor
                    }
                    b's' => {
                        put(Kind::Sign(signs));
                        signs += 1;
                        Tile::Floor
                    }
                    b'w' => {
                        put(Kind::Word(d.words[words]));
                        words += 1;
                        Tile::Floor
                    }
                    b'k' => {
                        put(Kind::Keepsake);
                        Tile::Floor
                    }
                    b'f' => {
                        put(Kind::Form);
                        Tile::Floor
                    }
                    b'E' => {
                        put(Kind::End);
                        Tile::Floor
                    }
                    b'.' => Tile::Floor,
                    _ => panic!("'{}' at {x},{y} is not in the map format", ch as char),
                };
                m.tiles[(y * w + x) as usize] = tile;
            }
        }
        m.make(0, d.page.a);
        m.make(1, d.page.b);
        m.react();
        m
    }

    /// Where it leads, if the map says.
    pub fn end(&self) -> Option<(i32, i32)> {
        self.things.iter().find(|t| t.kind == Kind::End).map(|t| (t.x, t.y))
    }
    /// Lamp `n`, or where you come in.
    pub fn lamp(&self, n: Option<u8>) -> (i32, i32) {
        let at = n.and_then(|n| self.things.iter().find(|t| t.kind == Kind::Lamp(n)));
        at.map_or(self.start, |t| (t.x, t.y))
    }

    /// Something shifted: both blanks, every drop and every door become bare
    /// floor. This is what sleeping on it does, after four bad wakings.
    pub fn shift(&mut self) {
        self.made.iter_mut().for_each(|m| *m = None);
        for t in &mut self.tiles {
            if matches!(t, Tile::Drop | Tile::Door(_) | Tile::ItsDoor) {
                *t = Tile::Floor;
            }
        }
    }

    fn at(&self, x: i32, y: i32) -> Option<usize> {
        (x >= 0 && y >= 0 && x < self.w && y < self.h).then(|| (y * self.w + x) as usize)
    }
    pub fn tile(&self, x: i32, y: i32) -> Tile {
        self.at(x, y).map_or(Tile::Void, |i| self.tiles[i])
    }
    pub fn ground(&self, x: i32, y: i32) -> Ground {
        match self.tile(x, y) {
            Tile::Void => Ground::None,
            Tile::Wall | Tile::Solid => Ground::Wall,
            Tile::Drop => Ground::Drop,
            Tile::Blank(_) => self.made[self.at(x, y).unwrap()].map_or(Ground::Floor, Ground::Made),
            // Whether a door is open is the caller's business.
            Tile::Floor | Tile::Soft | Tile::Plate(_) | Tile::Door(_) | Tile::ItsDoor => Ground::Floor,
        }
    }

    /// Fill a blank with a word, undoing whatever became of it. Call
    /// [`Map::react`] once all the blanks are as they should be.
    pub fn make(&mut self, blank: u8, m: Matter) {
        for (t, made) in self.tiles.iter().zip(&mut self.made) {
            if *t == Tile::Blank(blank) {
                *made = Some(m);
            }
        }
    }

    /// Where the two blanks touch, one may act on the other. Ember burns
    /// through a whole patch of bramble or paper, melts a whole patch of snow,
    /// and is put out by water, a tile at a time. Returns the tiles that
    /// changed, nearest first, so that it can be shown spreading.
    pub fn react(&mut self) -> Vec<(i32, i32)> {
        let mut out: Vec<(i32, i32)> = Vec::new();
        let touches = |m: &Map, x: i32, y: i32, what: Matter| {
            NEXT.iter().any(|(dx, dy)| m.ground(x + dx, y + dy) == Ground::Made(what))
        };
        let all: Vec<(i32, i32)> = (0..self.h).flat_map(|y| (0..self.w).map(move |x| (x, y))).collect();
        // Water first, so that wet embers light nothing.
        let wet: Vec<_> = all
            .iter()
            .copied()
            .filter(|&(x, y)| self.ground(x, y) == Ground::Made(Matter::Ember) && touches(self, x, y, Matter::Water))
            .collect();
        for &(x, y) in &wet {
            let i = self.at(x, y).unwrap();
            self.made[i] = Some(Matter::Smoke);
        }
        out.extend(wet);
        for (from, to) in
            [(Matter::Bramble, None), (Matter::Paper, None), (Matter::Snow, Some(Matter::Water))]
        {
            let mut edge: Vec<_> = all
                .iter()
                .copied()
                .filter(|&(x, y)| self.ground(x, y) == Ground::Made(from) && touches(self, x, y, Matter::Ember))
                .collect();
            while !edge.is_empty() {
                let mut next = Vec::new();
                for (x, y) in edge {
                    if self.ground(x, y) != Ground::Made(from) {
                        continue;
                    }
                    let i = self.at(x, y).unwrap();
                    self.made[i] = to;
                    out.push((x, y));
                    next.extend(NEXT.iter().map(|(dx, dy)| (x + dx, y + dy)));
                }
                edge = next;
            }
        }
        out
    }
}

// ---------------------------------------------------------- getting about in it

/// Who is walking: what holds one doesn't always hold the other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Feet {
    You,
    Its,
    /// It, showing the way: the `H` doors open for it.
    Leading,
}

/// How a step from tile to tile is made.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum How {
    Walk,
    /// The wind takes you one tile on.
    Carried,
    /// The wind takes you over a drop, to the first ground past it.
    Flown,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Step {
    pub x: i32,
    pub y: i32,
    pub how: How,
}

/// No way there, in [`Place::steps_to`].
pub const FAR: u16 = u16::MAX;

/// A map with its doors as they stand. The rules for getting from one tile to
/// the next are here and nowhere else: the simulation walks by them, the
/// presence finds its way by them and the solver searches with them.
///
/// * What stops you, and what stops it, is in `words.rs`. A door is ground
///   while it is open. Drops stop everybody on foot.
/// * **Wind** takes whoever is on it to the next tile the way it blows, down
///   the middle of the lane. If that tile is a drop, it flies them in a
///   straight line to the first tile that isn't one. All they can do about it
///   is step out sideways, on to ground that isn't wind.
/// * If the wind can't take you on (a wall, a shut door, nothing to land on)
///   it has dropped there, and that tile walks like floor.
pub struct Place {
    pub map: Map,
    /// Bit `n`: the doors of plate `n` are open.
    pub doors: u8,
    /// Bit `n`: `map.its[n]` has been opened.
    pub its: u32,
}

impl Place {
    pub fn new(map: Map) -> Place {
        Place { map, doors: 0, its: 0 }
    }

    pub fn holds(&self, who: Feet, x: i32, y: i32) -> bool {
        match self.map.tile(x, y) {
            Tile::Door(n) => self.doors >> n & 1 != 0,
            Tile::ItsDoor => who == Feet::Leading || self.its_open(x, y),
            _ => match self.map.ground(x, y) {
                Ground::Floor => true,
                Ground::Made(m) if who == Feet::You => !m.stops_you(),
                Ground::Made(m) => !m.stops_it(),
                Ground::None | Ground::Wall | Ground::Drop => false,
            },
        }
    }
    pub fn its_open(&self, x: i32, y: i32) -> bool {
        self.map.its.iter().position(|&p| p == (x, y)).is_some_and(|i| self.its >> i & 1 != 0)
    }
    pub fn made_of(&self, x: i32, y: i32, m: Matter) -> bool {
        self.map.ground(x, y) == Ground::Made(m)
    }

    /// Where the wind would take somebody standing here, if it can.
    pub fn downwind(&self, who: Feet, x: i32, y: i32) -> Option<Step> {
        let (wx, wy) = self.map.wind;
        if !self.made_of(x, y, Matter::Wind) || (wx, wy) == (0, 0) {
            return None;
        }
        let (mut nx, mut ny) = (x + wx, y + wy);
        let mut how = How::Carried;
        while self.map.ground(nx, ny) == Ground::Drop {
            (nx, ny, how) = (nx + wx, ny + wy, How::Flown);
        }
        self.holds(who, nx, ny).then_some(Step { x: nx, y: ny, how })
    }

    /// Every step that can be made from a tile, always in the same order, so
    /// that a shortest way is always the same shortest way.
    pub fn steps(&self, who: Feet, x: i32, y: i32) -> impl Iterator<Item = Step> {
        let wind = self.downwind(who, x, y);
        let mut out = [wind, None, None, None, None];
        for (i, (dx, dy)) in NEXT.into_iter().enumerate() {
            let (nx, ny) = (x + dx, y + dy);
            let sideways = dx * self.map.wind.0 + dy * self.map.wind.1 == 0;
            let free = wind.is_none() || sideways && !self.made_of(nx, ny, Matter::Wind);
            if free && self.holds(who, nx, ny) {
                out[i + 1] = Some(Step { x: nx, y: ny, how: How::Walk });
            }
        }
        out.into_iter().flatten()
    }

    /// How many steps it is from each tile to one of them; [`FAR`] where there
    /// is no way.
    pub fn steps_to(&self, who: Feet, to: (i32, i32)) -> Vec<u16> {
        let (w, h) = (self.map.w, self.map.h);
        let mut out = vec![FAR; (w * h) as usize];
        if to.0 < 0 || to.1 < 0 || to.0 >= w || to.1 >= h {
            return out;
        }
        // The wind only goes one way, so this has to be worked out backwards.
        let mut back: Vec<[u16; 6]> = vec![[FAR; 6]; out.len()];
        let mut flown: Vec<(u16, u16)> = Vec::new();
        for y in 0..h {
            for x in 0..w {
                let from = (y * w + x) as u16;
                if !self.holds(who, x, y) {
                    continue;
                }
                for s in self.steps(who, x, y) {
                    let into = &mut back[(s.y * w + s.x) as usize];
                    match into.iter_mut().find(|f| **f == FAR) {
                        Some(f) if s.how != How::Flown => *f = from,
                        _ => flown.push(((s.y * w + s.x) as u16, from)),
                    }
                }
            }
        }
        flown.sort_unstable();
        let first = (to.1 * w + to.0) as u16;
        out[first as usize] = 0;
        let mut queue = vec![first];
        let mut at = 0;
        while at < queue.len() {
            let i = queue[at];
            at += 1;
            let near = back[i as usize].into_iter().filter(|&f| f != FAR);
            let over = flown[flown.partition_point(|f| f.0 < i)..].iter().take_while(|f| f.0 == i).map(|f| f.1);
            for f in near.chain(over) {
                if out[f as usize] == FAR {
                    out[f as usize] = out[i as usize] + 1;
                    queue.push(f);
                }
            }
        }
        out
    }
    /// The first step of a shortest way, by the numbers above. Of several, the
    /// first in the order of [`Place::steps`].
    pub fn downhill(&self, who: Feet, from: (i32, i32), steps_to: &[u16]) -> Option<Step> {
        let far = |x: i32, y: i32| steps_to[(y * self.map.w + x) as usize];
        let here = far(from.0, from.1);
        let ok = here != FAR && here != 0;
        self.steps(who, from.0, from.1).find(|s| ok && far(s.x, s.y) + 1 == here)
    }
    /// A shortest way from one tile to another, without the first tile.
    /// `None` if there isn't one.
    pub fn way(&self, who: Feet, from: (i32, i32), to: (i32, i32)) -> Option<Vec<Step>> {
        let field = self.steps_to(who, to);
        let mut at = from;
        let mut out = Vec::new();
        while at != to {
            let s = self.downhill(who, at, &field)?;
            at = (s.x, s.y);
            out.push(s);
        }
        Some(out)
    }

    /// For when there is no way: the step that gets nearest in a straight line,
    /// if any gets nearer. Along the edge of what is between, that is walking
    /// level with them.
    pub fn nearer(&self, who: Feet, from: (i32, i32), to: (i32, i32)) -> Option<Step> {
        let far = |x: i32, y: i32| (x - to.0).pow(2) + (y - to.1).pow(2);
        let near = self.steps(who, from.0, from.1).min_by_key(|s| far(s.x, s.y))?;
        (far(near.x, near.y) < far(from.0, from.1)).then_some(near)
    }

    /// Whether light and sight pass a tile.
    pub fn clear(&self, x: i32, y: i32) -> bool {
        match self.map.tile(x, y) {
            Tile::Door(n) => self.doors >> n & 1 != 0,
            Tile::ItsDoor => self.its_open(x, y),
            _ => match self.map.ground(x, y) {
                Ground::Made(m) => !m.blocks_sight(),
                Ground::Floor | Ground::Drop => true,
                Ground::None | Ground::Wall => false,
            },
        }
    }
    /// Whether anything is in the way between two points, in pixels. The
    /// tiles they are on don't count.
    pub fn sight(&self, a: (f32, f32), b: (f32, f32)) -> bool {
        let n = ((a.0 - b.0).hypot(a.1 - b.1) / 4.0).ceil().max(1.0) as i32;
        let (ta, tb) = (tile_at(a.0, a.1), tile_at(b.0, b.1));
        (1..n).all(|i| {
            let k = i as f32 / n as f32;
            let t = tile_at(a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k);
            t == ta || t == tb || self.clear(t.0, t.1)
        })
    }
}

/// The tile a point is on.
pub fn tile_at(x: f32, y: f32) -> (i32, i32) {
    ((x / TS).floor() as i32, (y / TS).floor() as i32)
}
/// The middle of a tile.
pub fn middle(t: (i32, i32)) -> (f32, f32) {
    ((t.0 as f32 + 0.5) * TS, (t.1 as f32 + 0.5) * TS)
}
/// Side by side, or the same tile.
pub fn beside(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() + (a.1 - b.1).abs() <= 1
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(s: &'static [&'static str], a: Matter, b: Matter) -> Map {
        let d = Dream { page: Page { a, b, it: Manner::Waits }, inked: false, wind: (1, 0), words: &[], rows: s };
        Map::read(&d)
    }

    #[test]
    fn ember_burns_melts_and_drowns() {
        let m = row(&["aaab"], Matter::Paper, Matter::Ember);
        assert_eq!(m.ground(0, 0), Ground::Floor);
        assert_eq!(m.ground(3, 0), Ground::Made(Matter::Ember));
        let m = row(&["aaab"], Matter::Snow, Matter::Ember);
        assert_eq!(m.ground(0, 0), Ground::Made(Matter::Water));
        let m = row(&["aabb"], Matter::Water, Matter::Ember);
        assert_eq!(m.ground(2, 0), Ground::Made(Matter::Smoke));
        assert_eq!(m.ground(3, 0), Ground::Made(Matter::Ember));
        let m = row(&["a.b"], Matter::Paper, Matter::Ember);
        assert_eq!(m.ground(0, 0), Ground::Made(Matter::Paper), "fire doesn't jump a gap");
    }
}
