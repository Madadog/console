//! A run's way through the world: going from one part of it into the next,
//! what each part keeps while nobody is there, the chart of what was seen, and
//! the waystones.

use std::collections::btree_map::Entry;
use crate::atlas::*;
use crate::engine::Plant;
use crate::gen::*;
use crate::glutton::Belly;
use crate::sim::*;
use crate::worm::Worm;

/// Who and what is in a part of the world, while the player is far away.
#[derive(Clone, Default)]
pub struct Nook {
    pub mobs: Vec<Mob>,
    pub loot: Vec<(Loot, Actor)>,
    pub sites: Vec<Site>,
    pub machines: Vec<Machine>,
    pub torches: Vec<(i32, i32)>,
    /// What its keeper was up to.
    pub(crate) lair: Option<Box<(Belly, Worm, Plant)>>,
}

/// What a room is to someone who looks for the way.
#[derive(Clone, Copy, PartialEq, Eq, Default, Debug)]
pub enum Spot {
    #[default]
    Plain,
    Open,
    Stone,
    Gate,
    Lair,
    Vault,
    Trial,
}

pub const SPOTS: [Spot; 7] = [Spot::Plain, Spot::Open, Spot::Stone, Spot::Gate, Spot::Lair, Spot::Vault, Spot::Trial];

/// A room on the map.
#[derive(Clone, Copy, PartialEq, Default, Debug)]
pub struct Plot {
    pub spot: Spot,
    pub doors: u8,
    pub open: u8,
    pub seen: bool,
    /// Something to use there.
    pub mark: Option<SiteKind>,
}

impl Plot {
    fn of(r: &Room) -> Plot {
        let spot = match r.theme {
            Theme::Open => Spot::Open,
            Theme::Start => Spot::Stone,
            Theme::Exit => Spot::Gate,
            Theme::Arena => Spot::Lair,
            Theme::Vault => Spot::Vault,
            Theme::Trial => Spot::Trial,
            _ => Spot::Plain,
        };
        Plot { spot, doors: r.doors, open: r.open, seen: false, mark: None }
    }
}

/// A part of the world that the player has been to, for the map.
#[derive(Clone, PartialEq, Debug)]
pub struct Chart {
    pub route: Route,
    pub plots: Vec<Plot>,
    /// Its waystone is lit, and so can be travelled to.
    pub lit: bool,
    pub stone: (i32, i32),
    /// Its keeper is beaten, or there never was one.
    pub open: bool,
    /// The draught there was at its waystone is drunk.
    pub drunk: bool,
}

impl Chart {
    pub fn of(f: &Floor) -> Chart {
        let plots = f.rooms.iter().map(Plot::of).collect();
        // The one at home is awake from the start: there is always a way back.
        let lit = !f.lay.lone && f.lay.tract == Tract::START;
        Chart { route: f.route, plots, lit, stone: f.start_pos(), open: !f.sealed, drunk: false }
    }
}

/// How close to the window something wakes up, and how far off it is put away.
const WAKE: i32 = 80;
const AWAY: i32 = 260;

/// How strong whoever lives in a part of the world is, as a floor's number.
pub fn strength(t: Tract) -> i32 {
    if t.depth > 0 { t.depth } else { 1 + (t.land - HOME).abs() / 2 }
}

fn feet(m: &Mob) -> (i32, i32) {
    (m.a.mid().0 as i32, (m.a.y + m.a.h as f32) as i32 - 2)
}

impl Run {
    pub fn tract(&self) -> Tract {
        self.world.floor.lay.tract
    }

    /// Everything that a part of the world has in it at first.
    fn stock(&self, f: &Floor) -> Nook {
        let (mut n, depth) = (Nook::default(), if f.lay.lone { f.depth } else { strength(f.lay.tract) });
        let things = f.rooms.iter().flat_map(|r| &r.things);
        for &(t, x, y) in things.clone() {
            let (fx, fy) = (x as f32, y as f32);
            match t {
                // A keeper that was beaten stays so.
                Thing::Foe(k) if Some(k) == f.boss() && self.world.opened.contains(&f.lay.tract) => {}
                Thing::Foe(k) => n.mobs.push(Mob::new(k, None, depth, fx, fy)),
                Thing::Elite(k, e) => n.mobs.push(Mob::new(k, Some(e), depth, fx, fy)),
                Thing::Great(k) => n.mobs.push(Mob::great(k, depth, fx, fy)),
                Thing::Site(kind) => n.sites.push(Site { kind, x, y, used: false, offer: None }),
                Thing::Tool(t) => n.loot.push((Loot::Tool(t), Actor::new(fx, fy, 8, 8))),
                Thing::Torch => n.torches.push((x, y)),
                Thing::Potion => n.loot.push((Loot::Potion, Actor::new(fx, fy, 6, 8))),
                Thing::Gadget(what) => n.machines.push(Machine::new(what, x, y)),
                // The world has these.
                Thing::Prop(_) | Thing::Upended(_) | Thing::Chain(..) | Thing::Tether(..) | Thing::Bridge(_) => {}
            }
        }
        crate::buried::entomb(&mut n.mobs, things);
        let weak = tamed(f.route.twist).0;
        for m in n.mobs.iter_mut().filter(|m| !m.kind.is_boss()) {
            m.max_hp *= weak;
            m.hp = m.max_hp;
        }
        n
    }

    /// Brings a part of the world to life: as it was left, or as it is made.
    pub(crate) fn rouse(&mut self, t: Tract) {
        let Some(f) = self.world.floors().find(|f| f.lay.tract == t) else { return };
        let keeper = f.boss();
        // Two of a kind don't share a den: the one further off goes first.
        if let Some(other) = self.live.iter().copied().find(|o| keeper.is_some() && o.keeper(self.world.seed) == keeper) {
            self.lull(other);
        }
        let Some(f) = self.world.floors().find(|f| f.lay.tract == t) else { return };
        let mut n = match self.away.remove(&t) {
            Some(n) => n,
            None => {
                let stock = self.stock(f);
                self.remember(t, stock)
            }
        };
        self.swap_den(keeper, &mut n.lair.take().unwrap_or_default());
        self.mobs.append(&mut n.mobs);
        self.loot.append(&mut n.loot);
        self.sites.append(&mut n.sites);
        self.machines.append(&mut n.machines);
        self.torches.append(&mut n.torches);
        self.live.push(t);
    }

    /// Puts away everyone and everything in a part of the world. Its keeper
    /// goes back to its hall.
    fn lull(&mut self, t: Tract) {
        let (x0, y0, w, h) = t.bounds();
        let within = |(x, y): (i32, i32)| x >= x0 && y >= y0 && x < x0 + w && y < y0 + h;
        let keeper = t.keeper(self.world.seed);
        let mut n = Nook::default();
        fn take<T>(from: &mut Vec<T>, to: &mut Vec<T>, goes: impl Fn(&T) -> bool) {
            let (mut out, stays): (Vec<T>, Vec<T>) = std::mem::take(from).into_iter().partition(goes);
            to.append(&mut out);
            *from = stays;
        }
        take(&mut self.mobs, &mut n.mobs, |m| if m.kind.is_boss() { Some(m.kind) == keeper } else { within(feet(m)) });
        take(&mut self.loot, &mut n.loot, |l| within((l.1.mid().0 as i32, l.1.mid().1 as i32)));
        take(&mut self.sites, &mut n.sites, |s| within((s.x, s.y - 1)));
        take(&mut self.machines, &mut n.machines, |m| within((m.x, m.y - 1)));
        take(&mut self.torches, &mut n.torches, |p| within(*p));
        if let Some(f) = self.world.floors().find(|f| f.lay.tract == t) {
            for m in &mut n.mobs {
                send_home(m, f);
            }
        }
        if keeper.is_some() {
            let mut lair = Box::default();
            self.swap_den(keeper, &mut lair);
            n.lair = Some(lair);
        }
        self.away.insert(t, n);
        self.live.retain(|l| *l != t);
    }

    /// Changes what a keeper is up to for something else. Only its own: the
    /// keeper next door may well be awake.
    fn swap_den(&mut self, keeper: Option<Foe>, lair: &mut (Belly, Worm, Plant)) {
        use std::mem::swap;
        match keeper {
            Some(Foe::Glutton) => swap(&mut self.hunt.belly, &mut lair.0),
            Some(Foe::Worm) => swap(&mut self.hunt.worm, &mut lair.1),
            Some(Foe::Engine) => swap(&mut self.hunt.plant, &mut lair.2),
            _ => {}
        }
    }

    /// Once a tick: wakes what the window comes near, and puts away what it
    /// left behind; notices where the player has got to.
    pub(crate) fn roam(&mut self) {
        let (x, y) = self.p.a.mid();
        if self.world.cross(x as i32, y as i32) || self.strayed() {
            self.enter();
        }
        let g = &self.world.grid;
        let (x0, y0) = (g.x0, g.y0);
        if !self.world.floor.lay.lone {
            let off = |t: Tract| t.off(x0, y0, x0 + g.n, y0 + g.n);
            let wakes = self.world.floors().map(|f| f.lay.tract).find(|t| !self.live.contains(t) && off(*t) <= WAKE);
            let sleeps = self.live.iter().copied().find(|t| off(*t) > AWAY);
            if let Some(t) = sleeps {
                self.lull(t);
            } else if let Some(t) = wakes {
                self.rouse(t);
            }
            self.world.tend();
        }
        if self.ticks.is_multiple_of(15) {
            self.mind_gate();
            self.mind_chart();
        }
        self.look_about();
    }

    /// Notes the room the player is in, and the part of the world.
    pub(crate) fn look_about(&mut self) {
        if self.strayed() {
            self.enter();
        }
        let (x, y) = self.p.a.mid();
        if let Some(i) = self.world.floor.room_at(x as i32, y as i32) {
            if let Some(c) = self.charts.get_mut(&self.world.floor.lay.tract) {
                let new = !std::mem::replace(&mut c.plots[i].seen, true);
                let room = &self.world.floor.rooms[i];
                if new && room.theme == Theme::Rare {
                    self.cues.push(Cue::Say(crate::rares::RARES[room.style as usize].text()));
                }
            }
        }
    }

    /// The player has come into another part of the world.
    pub(crate) fn enter(&mut self) {
        let f = &self.world.floor;
        let t = f.lay.tract;
        self.depth = if f.lay.lone { f.depth } else { strength(t) };
        self.route = f.route;
        let new = Chart::of(f);
        match self.charts.entry(t) {
            Entry::Vacant(e) => drop(e.insert(new)),
            // A file says nothing of rooms that nobody has seen.
            Entry::Occupied(mut e) => {
                for (old, new) in e.get_mut().plots.iter_mut().zip(new.plots).filter(|(old, _)| !old.seen) {
                    *old = new;
                }
            }
        }
        (self.tricks.clock, self.tricks.poured) = (0, 0);
        // Further down than ever: that is worth a boon.
        if t.depth > self.deepest {
            let n = t.depth - self.deepest.max(1);
            self.each(|r| r.p.picks += n);
            self.deepest = t.depth;
        }
        self.note_place();
        self.cues.push(Cue::Enter);
    }

    /// Notes on the map what there is to use in rooms that were seen.
    fn mind_chart(&mut self) {
        let f = &self.world.floor;
        let Some(c) = self.charts.get_mut(&f.lay.tract) else { return };
        for (i, p) in c.plots.iter_mut().enumerate().filter(|(_, p)| p.seen) {
            let here = |s: &&Site| !s.used && s.kind != SiteKind::Waystone && f.room_at(s.x, s.y - 8) == Some(i);
            p.mark = self.sites.iter().find(here).map(|s| s.kind);
        }
    }

    /// Opens the way down once its keeper is no more.
    fn mind_gate(&mut self) {
        let f = &self.world.floor;
        let t = f.lay.tract;
        if f.sealed && (f.lay.lone || self.live.contains(&t)) && !self.guarded() {
            self.world.unseal(t);
            if let Some(c) = self.charts.get_mut(&t) {
                c.open = true;
            }
            let (x, y) = self.world.floor.exit_pos();
            self.cues.push(Cue::Quake(x as f32, y as f32));
        } else {
            self.world.clear_seals();
        }
    }

    /// Whether the way down is open: a keeper bars some.
    pub fn exit_open(&self) -> bool {
        !self.world.floor.sealed || !self.guarded()
    }

    /// Whether this part's keeper is still about. Next door there may be
    /// another, of another kind.
    fn guarded(&self) -> bool {
        let f = &self.world.floor;
        self.mobs.iter().any(|m| if f.lay.lone { m.kind.is_boss() } else { Some(m.kind) == f.boss() })
    }

    /// Whether this is where the way out of the dungeon is.
    pub fn is_last(&self) -> bool {
        self.world.floor.boss() == Some(Foe::King)
    }

    pub fn at_exit(&self) -> bool {
        let (x, y) = self.world.floor.exit_pos();
        let (px, py) = self.p.a.mid();
        // Rubble may lie in the doorway: on top of it or right beside it will do.
        (px - x as f32).abs() < 26.0 && (-44.0..16.0).contains(&(py - y as f32 + 8.0))
    }

    /// Which rooms of the part the player is in were seen.
    pub fn seen(&self, room: usize) -> bool {
        self.charts.get(&self.tract()).is_some_and(|c| c.plots[room].seen)
    }

    /// Whether the waystone of the part around a place is lit.
    pub fn lit_at(&self, x: i32, y: i32) -> bool {
        Tract::at(x, y - 1).and_then(|t| self.charts.get(&t)).is_some_and(|c| c.lit)
    }

    pub fn here_lit(&self) -> bool {
        self.charts.get(&self.tract()).is_some_and(|c| c.lit)
    }

    /// Whether there is another waystone to go to.
    pub fn can_travel(&self) -> bool {
        self.here_lit() && self.charts.values().filter(|c| c.lit).count() > 1
    }

    /// Where the player is off to, or is.
    pub fn heading(&self) -> Tract {
        self.bound.and_then(|(x, y)| Tract::at(x, y - 1)).unwrap_or(self.tract())
    }

    /// Uses a waystone: the boons that are owed, or the way to another.
    pub(crate) fn touch_stone(&mut self) {
        if let Some(c) = self.charts.get_mut(&self.world.floor.lay.tract) {
            if !c.lit {
                c.lit = true;
                self.cues.push(Cue::Say("THE WAYSTONE WAKES"));
            }
        }
        self.cues.push(Cue::Stone);
        if self.p.picks > 0 {
            self.next_boon();
        } else if self.can_travel() {
            self.state = State::Map;
        }
    }

    /// Off to another waystone that is lit. The game goes on there once
    /// `dig` says so.
    pub fn travel(&mut self, t: Tract) -> bool {
        let to = self.charts.get(&t).filter(|c| c.lit).map(|c| c.stone);
        let Some((x, y)) = to.filter(|_| self.state == State::Map) else { return false };
        self.bound = Some((x, y));
        self.state = State::Down;
        if !self.patient {
            while !self.dig() {}
        }
        true
    }

    /// Goes on with the way to a waystone. `true` once the player is there.
    pub fn dig(&mut self) -> bool {
        let Some((x, y)) = self.bound else { return true };
        if !self.world.prepare(x as f32, y as f32) {
            return false;
        }
        self.bound = None;
        self.state = State::Play;
        self.shots.clear();
        (self.p.swing, self.p.step, self.p.dodge, self.p.quake, self.p.hang) = (None, 0, 0, false, None);
        self.drop_ball();
        self.drop_block();
        self.p.a = Actor { face: self.p.a.face, ..Actor::new(x as f32, y as f32, 8, 14) };
        self.p.safe = 60;
        self.view = None;
        self.land();
        true
    }

    /// Settles in wherever the player was put.
    pub(crate) fn land(&mut self) {
        let (x, y) = self.p.a.mid();
        self.world.focus(x, y);
        self.world.warp_pawn(x, y - 1.0);
        if self.world.cross(x as i32, y as i32) {
            self.enter();
        }
        // What is left behind first, so that nobody is anywhere twice.
        for t in self.live.clone() {
            let g = &self.world.grid;
            if t.off(g.x0, g.y0, g.x0 + g.n, g.y0 + g.n) > WAKE {
                self.lull(t);
            }
        }
        for _ in 0..4 {
            self.roam();
        }
    }
}

/// Puts a boss that strayed back where it belongs. The worm and the engine
/// never leave.
pub(crate) fn send_home(m: &mut Mob, f: &Floor) {
    if !m.kind.is_boss() || m.thrall || !m.awake || matches!(m.kind, Foe::Worm | Foe::Engine) {
        return;
    }
    let mut things = f.rooms.iter().flat_map(|r| &r.things);
    let Some(&(_, x, y)) = things.find(|t| matches!(t.0, Thing::Foe(k) if k == m.kind)) else { return };
    m.a = Actor { face: m.a.face, ..Actor::new(x as f32, y as f32, m.a.w, m.a.h) };
    (m.awake, m.act, m.leap, m.stun, m.lost, m.pick) = (false, Act::Roam, None, 0, 0, 0);
}
