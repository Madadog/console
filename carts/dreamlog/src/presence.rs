//! The thing in the dream, and the six things it can do.
//!
//! It goes from the middle of one tile to the middle of the next, by the same
//! steps as everybody else ([`Place::steps`]), so that the solver can say where
//! it will stand. (What is drawn trails a little behind, which rounds the
//! corners off.)
//!
//! * **CHASES**. Sees [`SEES`] tiles in every direction, if nothing is in the
//!   way. It always stops and looks first ([`NOTICE`] frames), and it is slower
//!   than hurrying. When it loses you it goes to where it last saw you, follows
//!   your tracks if there is snow, looks about, and goes home. If there
//!   is no way to you, it runs level with you, on its side, and faces you.
//! * **LISTENS**. Blind. Turns its head at a noise, then goes to where the
//!   noise was. Hears each noise as far as the noise carries (`sim.rs`).
//! * **WAITS**. Stays on the tile it is on. The wind can still move it.
//! * **FOLLOWS**. Takes the shortest way to you, and stops [`BEHIND`] steps
//!   short. It comes that far even while you stand still. If there is no way,
//!   it walks level with you, on its side ([`Place::nearer`]).
//! * **LEADS**. Goes to where the map says `E`, opening `H` doors, and stands
//!   still while you are more than [`AHEAD`] tiles off.
//! * **COPIES**. For each tile you cross, it takes one step the opposite way,
//!   both east-west and north-south. If it can't, it misses that step.
//!
//! The first two hunt: if they touch you, breath goes fast. Not if you are
//! holding still where it can't tell you are there: then it passes you by.
//!
//! **THE DRIFT**, on the hill, is not on the tiles at all. It goes through
//! everything, at the same pace always: faster than you in snow, slower than
//! you on anything else. See [`It::drift`].

use crate::sim::Event;
use crate::words::*;
use crate::world::*;
use std::collections::VecDeque;

/// Tiles.
pub const SEES: f32 = 7.0;
pub const AHEAD: f32 = 5.0;
/// Steps.
pub const BEHIND: usize = 2;
/// Frames between noticing you and coming.
pub const NOTICE: i32 = 42;
const LOOKS: i32 = 120;

const CHASE: f32 = 1.3;
const SEARCH: f32 = 0.95;
const STROLL: f32 = 0.75;
const DRIFT: f32 = 0.9;

/// The hill's: see [`It::drift`].
pub const DRIFT_TOP: f32 = 3.2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mood {
    /// At home, or just being there.
    Still,
    /// It has seen or heard something, and is looking that way.
    Notice,
    Hunt,
    /// At the last place, looking about.
    Look,
    Home,
}

/// What it can know of you this frame.
#[derive(Clone, Copy, Debug)]
pub struct You {
    pub x: f32,
    pub y: f32,
    pub tile: (i32, i32),
    pub moving: bool,
    pub hurrying: bool,
    /// Holding still where it can't tell: see `Sim::unseen`.
    pub hidden: bool,
    /// Holding still at all.
    pub holding: bool,
    pub in_smoke: bool,
    /// By a lamp that is lit.
    pub at_lamp: bool,
    /// The loudest thing you did this frame: where, and how far it carries.
    pub noise: Option<(f32, f32, f32)>,
}

pub struct It {
    pub manner: Manner,
    pub drifts: bool,
    pub tile: (i32, i32),
    /// Where it is. What to draw is `show`.
    pub x: f32,
    pub y: f32,
    pub show: (f32, f32),
    pub facing: (f32, f32),
    /// How far it has walked, for its legs.
    pub walked: f32,
    pub mood: Mood,
    t: i32,
    /// Where it is going, when it hunts or looks.
    goal: (i32, i32),
    to: Option<Step>,
    /// For COPIES: steps still to take.
    pub steps: VecDeque<(i32, i32)>,
    lost: i32,
}

impl It {
    pub fn new(home: (i32, i32), manner: Manner, drifts: bool) -> It {
        let (x, y) = middle(home);
        It {
            manner,
            drifts,
            tile: home,
            x,
            y,
            show: (x, y),
            facing: (0.0, 1.0),
            walked: 0.0,
            mood: Mood::Still,
            t: 0,
            goal: home,
            to: None,
            steps: VecDeque::new(),
            lost: 0,
        }
    }

    /// 0 when it doesn't know about you, 1 when it is after you.
    pub fn alert(&self) -> f32 {
        match self.mood {
            _ if !self.manner.hunts() => 0.0,
            Mood::Still | Mood::Home => 0.0,
            Mood::Notice => (self.t as f32 / NOTICE as f32).min(1.0) * 0.8,
            Mood::Hunt => 1.0,
            Mood::Look => 0.5,
        }
    }
    pub fn flying(&self) -> bool {
        self.to.is_some_and(|s| s.how == How::Flown)
    }
    pub fn moving(&self) -> bool {
        self.to.is_some()
    }
    /// The way it is walking on, for the ground under it.
    pub fn feet(&self) -> Feet {
        if self.manner == Manner::Leads { Feet::Leading } else { Feet::Its }
    }

    /// A new word for what it does. It forgets what it was about.
    pub fn write(&mut self, m: Manner) {
        self.manner = m;
        self.mood = if m.hunts() { Mood::Home } else { Mood::Still };
        self.t = 0;
        self.steps.clear();
    }
    /// The ground changed: it may have been about to step on something that
    /// won't hold it now.
    pub fn ground_changed(&mut self, p: &Place) {
        if self.to.is_some_and(|s| !p.holds(self.feet(), s.x, s.y)) {
            self.to = None;
            (self.x, self.y) = middle(self.tile);
        }
    }

    fn off(&self, x: f32, y: f32) -> f32 {
        (self.x - x).hypot(self.y - y)
    }

    pub fn update(&mut self, p: &mut Place, you: &You, home: (i32, i32), out: &mut Vec<Event>) {
        if self.drifts {
            self.drift(p, you, out);
        } else {
            self.think(p, you, out);
            self.walk(p, you, home, out);
        }
        let k = if self.flying() { 0.6 } else { 0.22 };
        self.show.0 += (self.x - self.show.0) * k;
        self.show.1 += (self.y - self.show.1) * k;
    }

    /// Whether it can see you. In smoke you are only seen from right beside
    /// you; holding still in shadow you aren't seen at all, unless it was
    /// already close and coming.
    fn sees(&self, p: &Place, you: &You) -> bool {
        let d = self.off(you.x, you.y) / TS;
        if you.in_smoke && d > 1.2 || d > SEES || you.hidden && (self.mood != Mood::Hunt || d > 3.0) {
            return false;
        }
        p.sight((self.x, self.y), (you.x, you.y))
    }

    fn look_at(&mut self, x: f32, y: f32) {
        let d = self.off(x, y);
        if d > 1.0 {
            self.facing = ((x - self.x) / d, (y - self.y) / d);
        }
    }

    /// A noise from outside the usual way of hearing things: a gasp.
    pub fn hear(&mut self, x: f32, y: f32, reach: f32, out: &mut Vec<Event>) {
        if self.off(x, y) > reach {
            return;
        }
        self.goal = tile_at(x, y);
        self.lost = 0;
        if matches!(self.mood, Mood::Still | Mood::Home) {
            (self.mood, self.t) = (Mood::Notice, 0);
            out.push(Event::Noticed);
            self.look_at(x, y);
        } else if self.mood == Mood::Look {
            (self.mood, self.t) = (Mood::Hunt, 0);
        }
    }
    /// It has come to where it last saw you. If you went on through snow, it
    /// can see where: on to the next print newer than the one it is at.
    pub fn follow_tracks(&mut self, map: &Map, tracks: &[u32]) {
        if self.tile != self.goal {
            return;
        }
        let when = |x: i32, y: i32| {
            if x < 0 || y < 0 || x >= map.w || y >= map.h { 0 } else { tracks[(y * map.w + x) as usize] }
        };
        let here = when(self.tile.0, self.tile.1);
        let next = (-1..=1)
            .flat_map(|dy| (-1..=1).map(move |dx| (dx, dy)))
            .map(|(dx, dy)| (self.tile.0 + dx, self.tile.1 + dy))
            .filter(|&(x, y)| when(x, y) > here)
            .min_by_key(|&(x, y)| when(x, y));
        if let Some(t) = next {
            self.goal = t;
            self.lost = 0;
        }
    }

    /// Its mood, for the two that hunt.
    fn think(&mut self, p: &Place, you: &You, out: &mut Vec<Event>) {
        if !self.manner.hunts() {
            return;
        }
        self.t += 1;
        // What it has just learned: the tile to go to.
        let news = match self.manner {
            Manner::Chases => self.sees(p, you).then_some((you.tile, you.x, you.y)),
            _ => you
                .noise
                .filter(|&(x, y, reach)| self.off(x, y) <= reach)
                .map(|(x, y, _)| (tile_at(x, y), x, y)),
        };
        if let Some((tile, x, y)) = news {
            self.goal = tile;
            self.lost = 0;
            if matches!(self.mood, Mood::Still | Mood::Home) {
                (self.mood, self.t) = (Mood::Notice, 0);
                out.push(Event::Noticed);
            } else if self.mood == Mood::Look {
                (self.mood, self.t) = (Mood::Hunt, 0);
            }
            if self.mood == Mood::Notice {
                self.look_at(x, y);
            }
        } else {
            self.lost += 1;
        }
        match self.mood {
            Mood::Notice if self.t > NOTICE => {
                (self.mood, self.t) = (Mood::Hunt, 0);
                out.push(Event::Hunts);
            }
            Mood::Hunt if self.lost > 20 && self.tile == self.goal && self.to.is_none() => {
                (self.mood, self.t) = (Mood::Look, 0);
            }
            // It can't get there at all.
            Mood::Hunt if self.lost > 240 => (self.mood, self.t) = (Mood::Look, 0),
            Mood::Look => {
                let a = self.t as f32 * 0.05;
                self.facing = (a.cos(), a.sin());
                if self.t > LOOKS {
                    (self.mood, self.t) = (Mood::Home, 0);
                    out.push(Event::Lost);
                }
            }
            _ => {}
        }
    }

    /// The next step it wants, when it is standing on a tile, for the two that
    /// don't hunt and go somewhere. `steps_to` is [`Place::steps_to`], for a
    /// tile and whoever is walking. The solver calls this too.
    pub fn wants(
        manner: Manner,
        p: &Place,
        at: (i32, i32),
        you: (i32, i32),
        mut steps_to: impl FnMut(Feet, (i32, i32)) -> std::rc::Rc<Vec<u16>>,
    ) -> Option<Step> {
        match manner {
            Manner::Follows => {
                let field = steps_to(Feet::Its, you);
                match field[(at.1 * p.map.w + at.0) as usize] {
                    FAR => p.nearer(Feet::Its, at, you),
                    far if far as usize <= BEHIND => None,
                    _ => p.downhill(Feet::Its, at, &field),
                }
            }
            Manner::Leads => {
                let far = ((at.0 - you.0) as f32).hypot((at.1 - you.1) as f32);
                if far > AHEAD {
                    return None;
                }
                p.downhill(Feet::Leading, at, &steps_to(Feet::Leading, p.map.end()?))
            }
            _ => None,
        }
    }

    fn walk(&mut self, p: &mut Place, you: &You, home: (i32, i32), out: &mut Vec<Event>) {
        if self.to.is_none() {
            let feet = self.feet();
            let toward = |g| p.way(feet, self.tile, g).and_then(|w| w.first().copied());
            // The wind doesn't ask.
            self.to = p.downwind(feet, self.tile.0, self.tile.1).or_else(|| match self.manner {
                Manner::Chases | Manner::Listens => match self.mood {
                    Mood::Hunt => toward(self.goal).or_else(|| p.nearer(feet, self.tile, self.goal)),
                    Mood::Home => toward(home),
                    Mood::Still | Mood::Notice | Mood::Look => None,
                },
                Manner::Copies => {
                    let (dx, dy) = self.steps.pop_front()?;
                    let (x, y) = (self.tile.0 + dx, self.tile.1 + dy);
                    self.facing = (dx as f32, dy as f32);
                    p.holds(feet, x, y).then_some(Step { x, y, how: How::Walk })
                }
                m => It::wants(m, p, self.tile, you.tile, |who, to| p.steps_to(who, to).into()),
            });
            if self.mood == Mood::Home && self.to.is_none() {
                self.mood = Mood::Still;
            }
            if let Some(s) = self.to {
                if p.map.tile(s.x, s.y) == Tile::ItsDoor && !p.its_open(s.x, s.y) {
                    let i = p.map.its.iter().position(|&d| d == (s.x, s.y)).unwrap();
                    p.its |= 1 << i;
                    out.push(Event::ItsDoor(s.x, s.y));
                }
            } else if if self.manner.hunts() { self.mood == Mood::Hunt && self.lost == 0 } else { self.off(you.x, you.y) < 60.0 } {
                self.look_at(you.x, you.y);
            }
        }
        let Some(s) = self.to else { return };
        let wading = p.made_of(self.tile.0, self.tile.1, Matter::Water) || p.made_of(s.x, s.y, Matter::Water);
        let speed = match (s.how, self.manner, self.mood) {
            (How::Flown, ..) => 2.6,
            (How::Carried, ..) => 1.7,
            (_, Manner::Chases | Manner::Listens, Mood::Hunt) => CHASE,
            (_, Manner::Chases | Manner::Listens, Mood::Look) => SEARCH,
            (_, Manner::Chases | Manner::Listens, _) => STROLL,
            (_, Manner::Copies, _) => 1.2 + 0.4 * self.steps.len() as f32,
            _ if you.hurrying => 1.6,
            _ => 1.15,
        } * if wading { 0.45 } else { 1.0 };
        let (gx, gy) = middle((s.x, s.y));
        let d = self.off(gx, gy);
        if d > 0.5 {
            self.facing = ((gx - self.x) / d, (gy - self.y) / d);
        }
        let before = self.walked;
        self.walked += speed.min(d);
        if (before / 15.0).floor() != (self.walked / 15.0).floor() && s.how == How::Walk {
            out.push(Event::ItSteps { x: self.x, y: self.y, wading });
        }
        if d <= speed {
            (self.x, self.y) = (gx, gy);
            self.tile = (s.x, s.y);
            self.to = None;
        } else {
            self.x += (gx - self.x) / d * speed;
            self.y += (gy - self.y) / d * speed;
        }
    }

    /// The hill's. It is sleep, and it is met by stopping.
    ///
    /// * CHASES comes on whatever you do; FOLLOWS only while you move; LISTENS
    ///   goes to noises; LEADS goes to the top; COPIES goes opposite; WAITS
    ///   stays at the bottom.
    /// * Hold still and it draws off a little. It keeps further off a lamp.
    /// * Within [`DRIFT_TOP`] tiles of the top, hold still and it comes the
    ///   rest of the way, if it FOLLOWS, LEADS or COPIES; and that is meeting
    ///   it.
    fn drift(&mut self, p: &Place, you: &You, out: &mut Vec<Event>) {
        let d = self.off(you.x, you.y).max(0.01);
        let to_you = ((you.x - self.x) / d, (you.y - self.y) / d);
        let toward = |g: (f32, f32)| {
            let l = (g.0 - self.x).hypot(g.1 - self.y);
            if l < 2.0 { (0.0, 0.0) } else { ((g.0 - self.x) / l, (g.1 - self.y) / l) }
        };
        if let Some((x, y, _)) = you.noise.filter(|&(x, y, r)| self.off(x, y) < r * 1.5) {
            self.goal = tile_at(x, y);
        }
        let (mut dir, mut speed) = match self.manner {
            Manner::Chases => (to_you, DRIFT),
            Manner::Follows => (to_you, if you.moving { DRIFT } else { 0.0 }),
            Manner::Listens => (toward(middle(self.goal)), DRIFT),
            Manner::Leads => (p.map.end().map_or((0.0, 0.0), |e| toward(middle(e))), DRIFT),
            Manner::Copies => ((-to_you.0, -to_you.1), if you.moving && d < 120.0 { DRIFT * 0.5 } else { 0.0 }),
            Manner::Waits => ((0.0, 0.0), 0.0),
        };
        if by_the_top(p, you.tile) && meets_at_the_top(self.manner) {
            if you.holding {
                (dir, speed) = (to_you, DRIFT * 1.3);
            } else if d < 56.0 {
                speed = 0.0;
            }
        } else if you.holding && d < 72.0 || you.at_lamp && d < 88.0 {
            (dir, speed) = ((-to_you.0, -to_you.1), DRIFT * 0.6);
        }
        self.facing = to_you;
        let before = self.walked;
        self.walked += speed;
        if (before / 40.0).floor() != (self.walked / 40.0).floor() {
            out.push(Event::ItSteps { x: self.x, y: self.y, wading: false });
        }
        self.x += dir.0 * speed;
        self.y += dir.1 * speed;
        self.tile = tile_at(self.x, self.y);
    }
}

pub fn meets_at_the_top(m: Manner) -> bool {
    !m.hunts() && m != Manner::Waits
}
/// Near enough to the hill's `E`, with nothing between.
pub fn by_the_top(p: &Place, you: (i32, i32)) -> bool {
    p.map.end().is_some_and(|e| {
        ((e.0 - you.0) as f32).hypot((e.1 - you.1) as f32) <= DRIFT_TOP && p.sight(middle(e), middle(you))
    })
}

/// Whether standing here, with it there, ends the dream (the sim also wants a
/// press of Z, or on the hill, holding still). One rule, for the sim and the
/// solver.
///
/// * STACKS: standing on `E`, at her desk, whatever she does.
/// * HILL: [`by_the_top`], in a manner that will come to you.
/// * Elsewhere: beside it, or straight across one solid tile from it (a desk),
///   in a manner that doesn't hunt.
pub fn meeting(place: usize, p: &Place, m: Manner, you: (i32, i32), it: (i32, i32)) -> bool {
    match place {
        3 => p.map.end() == Some(you),
        6 => meets_at_the_top(m) && by_the_top(p, you),
        _ => {
            let (dx, dy) = (it.0 - you.0, it.1 - you.1);
            let across = (dx == 0 && dy.abs() == 2 || dy == 0 && dx.abs() == 2)
                && p.map.tile(you.0 + dx / 2, you.1 + dy / 2) == Tile::Solid;
            !m.hunts() && (beside(you, it) || across)
        }
    }
}
