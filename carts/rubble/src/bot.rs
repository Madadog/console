//! A player made of rules: it plays the demo on the title screen, and the
//! tests measure the game with it.
//!
//! It finds its way with the foes' map of where one can stand (`nav.rs`), room
//! by room towards the stairs. A sharp one fights the way the game wants to be
//! fought: it backs out of blows that are being wound up, goes through charges,
//! and strikes whoever is open. A careless one walks up and swings.

use crate::atlas::Tract;
use crate::cells::*;
use crate::flail::Way;
use crate::gen::*;
use crate::nav::{How, Route as Search, Step};
use crate::sim::*;

pub struct Bot {
    pub sharp: bool,
    /// Goes on down past the way out.
    pub deeper: bool,
    /// Where it was told to go, before anything else.
    pub told: Option<(i32, i32)>,
    pub(crate) t: u32,
    search: Search,
    pub(crate) step: Option<Step>,
    /// Where it last got anywhere, and how long ago.
    pub(crate) mark: (f32, f32),
    pub(crate) stuck: u32,
    /// Ways between rooms that it could not get through.
    shut: Vec<(usize, usize)>,
    /// Places it has been to, or given up on.
    pub(crate) done: Vec<(i32, i32)>,
    pub(crate) errand: Option<((i32, i32), u32)>,
    /// The room it is making for, and since when.
    bound: Option<(usize, u32)>,
    /// Which way that is, for when there is no telling how to get there.
    ahead: f32,
    place: Option<Tract>,
    /// Ticks in the air, and left of climbing.
    aloft: u32,
    climb: u32,
    /// All awake foes' health when last a blow landed, and how long ago; then
    /// how long it still has no eye for them.
    bout: (f32, u32, u32),
}

/// What to do with the cards on offer.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Take(usize),
    Leave,
}

impl Bot {
    pub fn new(sharp: bool) -> Bot {
        Bot { sharp, deeper: false, told: None, t: 0, search: Search::default(), step: None, mark: (0.0, 0.0), stuck: 0, shut: Vec::new(), done: Vec::new(), errand: None, bound: None, ahead: 0.0, place: None, aloft: 0, climb: 0, bout: (0.0, 0, 0) }
    }

    /// What it is up to, in words.
    pub fn tell(&self) -> String {
        format!("step {:?} stuck {} errand {:?} shut {:?}", self.step, self.stuck, self.errand, self.shut)
    }

    /// Notes where it is, and whether it is getting anywhere.
    pub(crate) fn look_round(&mut self, r: &Run) {
        self.t += 1;
        if self.place != Some(r.tract()) {
            self.place = Some(r.tract());
            (self.step, self.errand, self.bound, self.stuck) = (None, None, None, 0);
            self.shut.clear();
            self.done.clear();
        }
        let (x, y) = r.p.a.mid();
        if (x - self.mark.0).abs() > 14.0 || (r.p.a.ground && (y - self.mark.1).abs() > 20.0) {
            (self.mark, self.stuck) = ((x, y), 0);
        }
        self.stuck += 1;
    }

    /// Its next move.
    pub fn think(&mut self, r: &Run) -> Input {
        self.look_round(r);
        let mut i = Input { jump_held: true, ..Default::default() };
        if self.fight(r, &mut i) {
            // Fighting on the spot is not being stuck.
            self.stuck = self.stuck.min(200);
        } else {
            self.travel(r, &mut i);
        }
        if self.sharp {
            self.evade(r, &mut i);
        }
        if (r.p.a.hot > 0 || r.p.a.wet > 40) && self.t.is_multiple_of(9) {
            i.jump = true;
        }
        i
    }

    // ------------------------------------------------------------- getting on

    pub(crate) fn travel(&mut self, r: &Run, i: &mut Input) {
        if let Some(t) = &r.trial {
            // Shut in: up to whoever keeps away, or nothing to do but wait.
            (self.errand, self.bound) = (None, None);
            let near = |m: &Mob| (m.a.mid().0 - r.p.a.mid().0).hypot(m.a.mid().1 - r.p.a.mid().1) as i32;
            if self.t.is_multiple_of(8) {
                self.step = r.mobs.iter().filter(|m| m.awake && t.within(m.a.mid())).min_by_key(|m| near(m)).and_then(|m| {
                    let (gx, gy) = (m.a.mid().0, m.a.y + m.a.h as f32);
                    r.hunt.nav.route(&r.p.a, r.p.class.stats().speed * 0.92, &|x, y| (x - gx).abs() < 20.0 && (y - gy).abs() < 24.0, (gx, gy), &mut self.search).map(|w| w.0)
                });
            }
            match self.step {
                Some(s) => self.follow(r, s, i),
                None => self.stuck = 0,
            }
            return;
        }
        let f = &r.world.floor;
        let (x, y) = r.p.a.mid();
        let here = f.room_at(x as i32, y as i32).unwrap_or(f.start);
        // Not in the middle of a jump.
        let landed = r.p.a.ground && self.aloft > 0;
        self.aloft = if r.p.a.ground { 0 } else { self.aloft + 1 };
        if landed || self.t.is_multiple_of(8) && (self.aloft == 0 || self.aloft > 50) || self.step.is_none() {
            self.plan(r, here);
        }
        if let Some(s) = self.step {
            self.follow(r, s, i);
        }
        i.enter = self.t.is_multiple_of(6) && (r.at_exit() && r.exit_open() && r.is_last() && !self.deeper || r.near_site().is_some_and(|k| self.wants(r, k)));
        // A grate is missing overhead: up by the rail.
        let up = self.step.is_none_or(|s| s.how == How::Jump && s.y < y);
        if self.climb == 0 && up && self.stuck % 160 == 60 {
            self.climb = 100;
        }
        if self.climb > 0 {
            self.climb -= 1;
            let g = &r.world.grid;
            let rail = |d: i32| (0..12).all(|k| g.mat(x as i32 + d, y as i32 - 6 + k) == GRATE);
            if let Some(d) = (0..26).flat_map(|d| [d, -d]).find(|&d| rail(d)) {
                *i = Input { walk: if d.abs() > 4 && r.p.hang.is_none() { d.signum() } else { 0 }, up: true, jump_held: true, ..Default::default() };
                i.jump = self.climb == 1;
                return;
            }
            self.climb = 0;
        }
        // No way from here that it knows of, as on a heap of debris: just on.
        if self.step.is_none() && self.stuck > 30 && self.ahead.abs() > 6.0 {
            i.walk = self.ahead.signum() as i32;
        }
        // Or down, if that is where it goes: debris hides a grating from the map.
        let below = self.bound.is_some_and(|(n, _)| f.rooms[n].y > f.rooms[here].y);
        if self.step.is_none_or(|s| s.how == How::Walk && (s.x - x).abs() < 6.0) && below && self.stuck > 12 && r.p.a.over_platform(&r.world.grid) {
            (i.walk, i.down) = (0, true);
            return;
        }
        // Something is in the way: jump at it, hack at it, then try elsewhere.
        if self.stuck > 70 {
            i.jump |= r.p.a.ground && self.t.is_multiple_of(26);
            i.attack = self.t % 60 < 40;
            let dir = self.step.map_or(r.p.a.face, |s| s.x - x);
            let up = self.step.is_some_and(|s| s.y < y - 14.0);
            i.aim = Some((x + dir.signum() * 14.0, y + if up { -14.0 } else { (self.stuck / 40 % 3) as f32 * 7.0 - 5.0 }));
            i.special = self.stuck > 200 && self.t.is_multiple_of(50);
        }
        if self.stuck > 420 {
            i.walk = if self.t / 50 % 2 == 0 { 1 } else { -1 };
            i.tool = self.t.is_multiple_of(90);
            if self.stuck.is_multiple_of(420) {
                if let Some(n) = self.next_room(r, here) {
                    self.shut.push((here, n));
                }
            }
        }
    }

    /// Picks what to make for, and finds the first step there.
    fn plan(&mut self, r: &Run, here: usize) {
        let f = &r.world.floor;
        if let Some((at, since)) = self.errand {
            let gone = !r.sites.iter().any(|s| (s.x, s.y) == at && self.calls(r, s)) && !r.loot.iter().any(|l| (l.1.mid().0 as i32 - at.0).abs() < 12 && (l.1.mid().1 as i32 - at.1).abs() < 20);
            if gone || self.t - since > 540 {
                self.done.push(at);
                self.errand = None;
            }
        }
        if self.errand.is_none() {
            self.errand = self.wish(r, here).map(|p| (p, self.t));
        }
        let mut goal = self.told.or(self.errand.map(|e| e.0));
        let down = here == f.exit && r.exit_open();
        if goal.is_none() && down && r.is_last() && !self.deeper {
            goal = Some(f.exit_pos());
        }
        if let (None, false) = (goal, r.exit_open()) {
            let near = f.rooms[here].theme == Theme::Arena || here == f.exit;
            goal = r.mobs.iter().find(|m| near && m.kind.is_boss()).map(|m| (m.a.mid().0 as i32, (m.a.y + m.a.h as f32) as i32));
        }
        let speed = r.p.class.stats().speed * 0.92;
        let nav = &r.hunt.nav;
        let found = if let Some((gx, gy)) = goal {
            let (gx, gy) = (gx as f32, gy as f32);
            nav.route(&r.p.a, speed, &|x, y| (x - gx).abs() < 9.0 && (y - gy).abs() < 16.0, (gx, gy), &mut self.search)
        } else if down {
            // Through the gate, into whatever is under it.
            let (gx, gy) = f.exit_pos();
            let (gx, under) = (gx as f32, (gy - FLOOR + ROOM_H) as f32);
            nav.route(&r.p.a, speed, &|x, y| (x - gx).abs() < 100.0 && y > under + 24.0, (gx, under + 60.0), &mut self.search)
        } else if let Some(n) = self.towards(r, here) {
            let (x0, y0) = ((f.rooms[n].x * ROOM_W) as f32, (f.rooms[n].y * ROOM_H) as f32);
            let inside = |x: f32, y: f32| x > x0 + 20.0 && x < x0 + ROOM_W as f32 - 20.0 && y > y0 + 24.0 && y < y0 + ROOM_H as f32 - 4.0;
            // The middle of the side they share.
            let h = &f.rooms[here];
            let side = ((f.rooms[n].x + h.x + 1) * ROOM_W / 2, if f.rooms[n].y == h.y { h.y * ROOM_H + FLOOR } else { h.y.max(f.rooms[n].y) * ROOM_H });
            nav.route(&r.p.a, speed, &inside, (side.0 as f32, side.1 as f32), &mut self.search)
        } else {
            None
        };
        self.ahead = goal.map(|g| g.0 as f32).or(self.bound.map(|(n, _)| (f.rooms[n].x * ROOM_W + ROOM_W / 2) as f32)).map_or(0.0, |to| to - r.p.a.mid().0);
        let there = goal.is_some_and(|(gx, gy)| (r.p.a.mid().0 - gx as f32).abs() < 12.0 && (r.p.a.y + r.p.a.h as f32 - gy as f32).abs() < 20.0);
        // A prize it fought for is worth digging its way out to.
        let won = r.trial_won() && self.errand.is_some_and(|e| r.sites.iter().any(|s| s.kind == SiteKind::Trial && (s.x, s.y) == e.0));
        if let (Some(e), Some((_, false)) | None, false, false) = (self.errand, &found, there, won) {
            // Not within reach.
            self.done.push(e.0);
            self.errand = None;
        }
        self.step = found.map(|f| f.0);
    }

    /// Whether to use a place it stands at. A trial only if it came for that.
    pub(crate) fn wants(&self, r: &Run, k: usize) -> bool {
        let s = &r.sites[k];
        self.calls(r, s) && !self.done.contains(&(s.x, s.y)) && (s.kind != SiteKind::Trial || self.errand.is_some_and(|e| e.0 == (s.x, s.y)))
    }

    /// Whether a place has something for it now.
    fn calls(&self, r: &Run, s: &Site) -> bool {
        let hurt = r.p.hp < r.p.max_hp * 0.7;
        !s.used && match s.kind {
            SiteKind::Fountain => hurt,
            SiteKind::Shop => r.p.gold > 40,
            SiteKind::Shrine => self.sharp && !hurt,
            SiteKind::Trial => self.sharp && (r.p.hp > r.p.max_hp * 0.8 || r.trial_won()),
            SiteKind::Waystone => r.p.picks > 0 || !r.charts.get(&r.tract()).is_some_and(|c| c.lit),
            _ => true,
        }
    }

    /// Something in this room worth a detour.
    fn wish(&self, r: &Run, here: usize) -> Option<(i32, i32)> {
        let f = &r.world.floor;
        let hurt = r.p.hp < r.p.max_hp * 0.7;
        let sites = r.sites.iter().filter(|s| self.calls(r, s));
        let loot = r.loot.iter().filter(|l| !matches!(l.0, Loot::Potion | Loot::Morsel) || hurt).map(|l| (l.1.mid().0 as i32, (l.1.y + l.1.h as f32) as i32));
        let me = r.p.a.mid();
        let far = |p: &(i32, i32)| ((p.0 as f32 - me.0).abs() + (p.1 as f32 - me.1).abs()) as i32;
        // Loot gets knocked about; places stay put.
        let sites = sites.map(|s| (s.x, s.y)).filter(|p| !self.done.contains(p));
        let loot = loot.filter(|p| !self.done.iter().any(|d| (d.0 - p.0).abs() < 14 && (d.1 - p.1).abs() < 24));
        sites.chain(loot).filter(|p| f.room_at(p.0, p.1 - 4) == Some(here)).min_by_key(far)
    }

    /// The next room on the way to the stairs.
    pub(crate) fn next_room(&self, r: &Run, here: usize) -> Option<usize> {
        let f = &r.world.floor;
        let mut dist = vec![u32::MAX; f.rooms.len()];
        dist[f.exit] = 0;
        let near = |at: usize| {
            let room = &f.rooms[at];
            [(LEFT, -1, 0), (RIGHT, 1, 0), (UP, 0, -1), (DOWN, 0, 1)].into_iter().filter(move |d| room.doors & d.0 != 0).filter_map(move |(_, dx, dy)| f.room_at((room.x + dx) * ROOM_W + 8, (room.y + dy) * ROOM_H + 8))
        };
        let cost = |a: usize, b: usize| 1 + 12 * self.shut.iter().filter(|s| **s == (a, b)).count() as u32;
        // Few enough rooms to settle by going over them again and again.
        for _ in 0..f.rooms.len() {
            for a in 0..f.rooms.len() {
                for b in near(a) {
                    dist[a] = dist[a].min(dist[b].saturating_add(cost(a, b)));
                }
            }
        }
        near(here).filter(|&b| dist[b] < u32::MAX && here != f.exit).min_by_key(|&b| dist[b] + cost(here, b))
    }

    /// The room to make for: the same one until it gets there, or takes too
    /// long.
    fn towards(&mut self, r: &Run, here: usize) -> Option<usize> {
        if self.bound.is_none_or(|(n, since)| n == here || self.t - since > 900 || self.stuck > 419) {
            self.bound = self.next_room(r, here).map(|n| (n, self.t));
        }
        self.bound.map(|b| b.0)
    }

    pub(crate) fn follow(&self, r: &Run, s: Step, i: &mut Input) {
        let a = &r.p.a;
        let (x, feet) = (a.mid().0, a.y + a.h as f32);
        let dx = s.x - x;
        let g = &r.world.grid;
        // On a lip too narrow for the map: step off it.
        if a.ground && r.hunt.nav.spot(x, feet).is_none_or(|s| s.y as f32 > feet + 9.0) {
            let drop = |side: i32| (4..14).filter(|d| g.kind(x as i32 + side * d, feet as i32 + 2) == Kind::Empty).count();
            i.walk = if drop(1) > drop(-1) { 1 } else { -1 };
            return;
        }
        let slack = if s.how == How::Walk { 1.5 } else { 3.0 };
        if dx.abs() > slack {
            i.walk = dx.signum() as i32;
        }
        match s.how {
            // Beside or on top of the way down.
            How::Walk if s.y > feet + 9.0 && self.stuck > 20 => i.down = self.t % 40 < 20,
            How::Walk => i.jump = a.ground && a.wall != 0 && a.wall == i.walk && self.stuck > 12,
            How::Jump => {
                i.jump = (a.ground || a.wet > 40) && feet > s.y + 3.0 || a.ground && dx.abs() > 12.0;
                // Long ones from the very edge.
                let edge = (3..6).all(|d| matches!(g.kind(x as i32 + i.walk * d, feet as i32 + 2), Kind::Empty | Kind::Gas | Kind::Liquid));
                i.jump &= self.t.is_multiple_of(3) && (dx.abs() < 40.0 || edge || self.stuck > 40);
            }
            How::Drop => i.down = dx.abs() < 6.0,
        }
        if i.down || (!a.ground && a.wall != 0 && a.wall == i.walk && feet < s.y - 6.0) {
            // Down, and not clinging to the wall on the way.
            i.walk = 0;
        }
    }

    // --------------------------------------------------------------- fighting

    /// Goes for the nearest foe. Returns whether there is one to fight.
    pub(crate) fn fight(&mut self, r: &Run, i: &mut Input) -> bool {
        let p = &r.p;
        let (x, y) = p.a.mid();
        let shoots = p.class.shoots();
        let (flail, mason) = (p.class == Class::Flail, p.class == Class::Mason);
        let far = if flail { 120.0 } else if shoots { 150.0 } else { 105.0 };
        let gap = |m: &Mob| (m.a.mid().0 - x).hypot((m.a.mid().1 - y) * 1.4);
        let foe = r.mobs.iter().filter(|m| m.awake && !m.kind.tame() && m.act != Act::Hide && gap(m) < if m.kind.is_boss() { 400.0 } else { far });
        let foe = foe.filter(|m| gap(m) < 24.0 || r.clear_line(x, y, m.a.mid().0, m.a.mid().1)).min_by_key(|m| gap(m) as i32);
        let Some(m) = foe else { return false };
        // Some can't be got at, up on a ledge or behind a grate.
        if self.bout.2 > 0 {
            self.bout.2 -= 1;
            return false;
        }
        let left: f32 = r.mobs.iter().filter(|m| m.awake && !m.kind.tame()).map(|m| m.hp).sum();
        self.bout = if left == self.bout.0 { (left, self.bout.1 + 1, 0) } else { (left, 0, 0) };
        if self.bout.1 > 420 && !m.kind.is_boss() {
            self.bout = (left, 0, 480);
        }
        // Chasing what it cannot get to: go on.
        if self.stuck > 199 && self.t / 200 % 2 == 0 {
            return false;
        }
        let (mx, my) = m.a.mid();
        let (dx, dy) = (mx - x, my - y);
        let (d, side) = (dx.hypot(dy), if dx < 0.0 { -1 } else { 1 });
        let body = m.a.w.max(m.a.h) as f32 / 2.0;
        let reach = if mason { 115.0 } else if shoots && !flail { 130.0 } else { p.reach() + body - 4.0 };
        i.aim = Some((mx, my));
        i.attack = if flail { self.whirls(r, d - body, reach) } else { d < reach };
        i.special = d < 70.0 && dy.abs() < 24.0 && self.t.is_multiple_of(4);
        // Up to them, or for those who shoot, not too close.
        let open = m.stun > 0 || matches!(m.act, Act::Stagger) || m.status.frozen > 0;
        let keep = if flail { 44.0 } else if mason { 60.0 } else if shoots { 70.0 } else if self.sharp && m.kind.is_boss() && !open && m.act != Act::Strike { 62.0 } else { reach * 0.7 };
        let level = dy.abs() < 26.0;
        if d > keep + 8.0 {
            if level && r.hunt.nav.safe(&p.a, side as f32, 14.0, 40.0) {
                i.walk = side;
            } else {
                let (gx, gy) = (mx, m.a.y + m.a.h as f32);
                if self.t.is_multiple_of(8) || self.step.is_none() {
                    let speed = p.class.stats().speed * 0.92;
                    let way = r.hunt.nav.route(&p.a, speed, &|x, y| (x - gx).abs() < 12.0 && (y - gy).abs() < 20.0, (gx, gy), &mut self.search);
                    self.step = way.map(|w| w.0);
                }
                if let Some(s) = self.step {
                    self.follow(r, s, i);
                }
            }
        } else if self.sharp && d < keep - 12.0 && r.hunt.nav.safe(&p.a, -side as f32, 20.0, 40.0) {
            i.walk = -side;
        }
        if dy < -20.0 && dx.abs() < 40.0 && p.a.ground {
            i.jump = self.t.is_multiple_of(20);
        }
        if p.a.wall != 0 && p.a.wall == i.walk && p.a.ground {
            i.jump |= self.t.is_multiple_of(10);
        }
        if self.sharp {
            self.throw(r, m, d, i);
        }
        true
    }

    /// Whether to go on whirling a flail: until it is fast and they are within
    /// reach, or not at all with someone right here.
    fn whirls(&self, r: &Run, d: f32, reach: f32) -> bool {
        let b = &r.tricks.ball;
        let enough = if d < 14.0 { 0.0 } else if d < 30.0 { 0.55 } else { 0.95 };
        !(b.way == Way::Spin && d < reach * 0.9 && b.wind >= enough)
    }

    /// Tools: for a crowd, or for someone worth it.
    fn throw(&self, r: &Run, m: &Mob, d: f32, i: &mut Input) {
        let Some(&(tool, _)) = r.p.tools.first() else { return };
        let good = |t: Tool| matches!(t, Tool::Bomb | Tool::OilFlask | Tool::FrostFlask | Tool::AcidVial | Tool::Rift | Tool::Decoy);
        if !good(tool) {
            i.swap = r.p.tools.iter().any(|t| good(t.0)) && self.t.is_multiple_of(10);
            return;
        }
        let (mx, my) = m.a.mid();
        let crowd = r.mobs.iter().filter(|o| o.awake && (o.a.mid().0 - mx).hypot(o.a.mid().1 - my) < 34.0).count();
        let worth = crowd >= 3 || m.kind.is_boss() || m.elite.is_some() || m.great || r.p.hp < r.p.max_hp * 0.35;
        i.tool = worth && (48.0..115.0).contains(&d) && self.t.is_multiple_of(12);
    }

    /// Gets out of the way of what is coming.
    pub(crate) fn evade(&mut self, r: &Run, i: &mut Input) {
        let p = &r.p;
        let (x, y) = p.a.mid();
        let safe = |side: f32| r.hunt.nav.safe(&p.a, side, 26.0, 40.0);
        let flee = |from: f32, now: bool, i: &mut Input| {
            let away = if x < from { -1.0 } else { 1.0 };
            // With a wall behind, through them and out the other side.
            let side = if safe(away) && p.a.wall as f32 != away { away } else { -away };
            i.walk = side as i32;
            i.down = false;
            i.dodge = now && p.dodge_wait == 0 && safe(side);
            // No time to finish a blow.
            i.attack &= p.swing.is_some();
        };
        for m in r.mobs.iter().filter(|m| m.awake && m.stun == 0) {
            let (mx, my) = m.a.mid();
            let (dx, dy) = ((mx - x).abs(), (my - y).abs());
            let big = m.kind.is_boss() || m.a.h > 16;
            let near = if m.kind == Foe::Engine { 80.0 } else if big { 58.0 } else { 34.0 };
            match m.act {
                Act::Wind if dx < near && dy < 40.0 => flee(mx, m.t > if big { 24 } else { 14 }, i),
                Act::Strike if dx < 26.0 && dy < 26.0 && m.t < 6 => flee(mx, true, i),
                // Through a charge, or over it.
                Act::Charge if dx < 64.0 && dy < 50.0 && (mx - x) * m.a.vx < 0.0 => {
                    if p.dodge_wait == 0 && dx < 40.0 {
                        (i.walk, i.dodge) = (if mx < x { -1 } else { 1 }, true);
                    } else if dx < 46.0 {
                        i.jump = p.a.ground;
                    }
                }
                _ => {}
            }
        }
        for s in r.shots.iter().filter(|s| s.foe && s.id & BACK == 0) {
            let (dx, dy) = (x - s.x, y - s.y);
            let v = s.vx.hypot(s.vy).max(1.0);
            let ahead = (dx * s.vx + dy * s.vy) / v;
            let off = (dx * s.vy - dy * s.vx).abs() / v;
            if ahead > 0.0 && ahead < v * 0.2 && off < 12.0 {
                if p.dodge_wait == 0 {
                    (i.dodge, i.walk) = (true, if s.vx > 0.0 { -1 } else { 1 });
                } else {
                    i.jump = p.a.ground;
                }
            }
        }
        // Boulders and the like, on their way here.
        for (k, b) in r.world.bodies.iter().enumerate() {
            let Some(b) = b else { continue };
            let (dx, dy) = (x - b.pose.x, y - b.pose.y);
            if b.thrown > 0 || b.limb.soft() || dx.hypot(dy) > 80.0 || r.world.mass(k) < 0.4 {
                continue;
            }
            let (vx, vy) = r.world.velocity(k);
            let v = vx.hypot(vy);
            if v < 110.0 {
                continue;
            }
            let (ahead, off) = ((dx * vx + dy * vy) / v, (dx * vy - dy * vx).abs() / v);
            if ahead > 0.0 && ahead < v * 0.3 && off < 18.0 {
                flee(b.pose.x, ahead < v * 0.16, i);
            }
        }
        if let Some((ox, t)) = r.hunt.plant.threat(x, y) {
            flee(ox, t < 8, i);
        }
        if r.hunt.plant.burns(x + i.walk as f32 * 15.0, y) {
            i.walk = 0;
        }
        for &(what, ox, oy, t) in &r.hunt.omens {
            if (oy - y).abs() < 60.0 || matches!(what, Omen::Fall) {
                match what {
                    Omen::Shock if (ox - x).abs() < 26.0 && t < 8 => i.jump = p.a.ground,
                    Omen::Fall if (ox - x).abs() < 22.0 => flee(ox, t < 6, i),
                    Omen::Burst(size) if (ox - x).abs() < size + 16.0 => flee(ox, t < 14, i),
                    Omen::Bolt if (ox - x).abs() < 40.0 => flee(ox, t < 6, i),
                    _ => {}
                }
            }
        }
    }

    // --------------------------------------------------------------- choosing

    /// Which card to take. A careless one takes the first it can have.
    pub fn choose(&mut self, r: &Run) -> Choice {
        let State::Choose(pick) = r.state else { return Choice::Leave };
        let hurt = r.p.hp < r.p.max_hp * 0.55;
        let worth = |c: Card| match c {
            Card::Draught if hurt => 9,
            Card::Draught => 0,
            _ if !self.sharp => 4,
            Card::Boon(Boon::Edge | Boon::Vigor | Boon::Armour | Boon::SecondWind | Boon::Leech | Boon::Eye) => 8,
            Card::Boon(Boon::Regrowth | Boon::Swift | Boon::Streak | Boon::Riposte) => 6,
            Card::Boon(_) => 4,
            Card::Mod(m) => 6 + (r.p.fit(m) > 0) as i32,
            Card::Tool(_) => 3,
            Card::Relic(_) | Card::Out => 9,
            Card::Deeper => 1,
        };
        let price = |p: Price| match p {
            Price::Blood(_) if hurt => 9,
            Price::Curse | Price::Vigor(_) => 9,
            _ => 0,
        };
        let best = (0..3).rev().filter_map(|k| pick.cards[k].map(|c| (k, worth(c) - price(pick.prices[k])))).filter(|&(k, w)| w > 0 && r.can_pay(pick.prices[k])).max_by_key(|b| b.1);
        if let Why::Site(s) = pick.why {
            // Whatever it takes, once is enough.
            self.done.push((r.sites[s].x, r.sites[s].y));
            self.errand = None;
        }
        match (best, pick.why) {
            (Some((k, _)), _) => Choice::Take(k),
            (None, Why::Site(_)) => Choice::Leave,
            (None, _) => Choice::Take(0),
        }
    }

    /// Plays one tick, choices and all.
    pub fn play(&mut self, r: &mut Run) {
        match r.state {
            State::Play => {
                let i = self.think(r);
                r.tick(&i);
            }
            State::Choose(_) => {
                if match self.choose(r) {
                    Choice::Take(k) => !r.choose(k),
                    Choice::Leave => true,
                } && !r.leave()
                {
                    r.choose(0);
                }
            }
            State::Map => {
                r.leave();
            }
            _ => {}
        }
    }
}
