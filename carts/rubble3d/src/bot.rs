//! Plays by itself: behind the title, and to find out how hard it is.

use crate::arms::*;
use crate::cells::Grid;
use crate::foes::{Kind, Move, State};
use crate::maths::*;
use crate::nav::*;
use crate::player::{Act, Hero};
use crate::run::*;
use crate::stalls::*;

#[derive(Default)]
pub struct Bot {
    pub nav: Nav,
    pub goal: Option<V3>,
    think: u32,
    last: V3,
    pub still: u32,
    /// Chests it couldn't get to.
    skip: Vec<V3>,
    side: f32,
    drew: u32,
    /// Ticks spent on this goal, how near it has come, and when that was.
    spent: u32,
    best: u16,
    since: u32,
    /// Ticks for which it just goes somewhere, hacking away.
    wild: u32,
    whim: f32,
    /// Whether it knows its way about.
    woken: bool,
}

impl Bot {
    pub fn play(&mut self, r: &mut Run) -> Input {
        let me = r.me.p;
        let mut i = Input { yaw: r.yaw, pitch: r.pitch, ..Input::default() };
        if let Some(p) = &r.cards {
            // The first it can pay for, and no bargains.
            let fine = |k: &usize| p.cards[*k].is_some() && r.can_pay(p.prices[*k]) && !matches!(p.prices[*k], Price::Blood(_) | Price::Vigor(_)) && (p.cards[*k] != Some(Card::Draught) || r.hero.hp < r.hero.most() * 0.6);
            i.pick = (0..3).find(fine);
            i.leave = i.pick.is_none();
            return i;
        }
        if r.phase != Phase::Play {
            return i;
        }
        if !self.woken {
            self.nav = r.nav.clone();
            self.woken = true;
            return i;
        }
        let full = r.hero.hp / r.hero.most();
        self.think = self.think.saturating_sub(1);
        self.spent += 1;
        if self.think == 0 {
            self.think = 30;
            let far = |p: V3| (p - me).len();
            let mut goals: Vec<V3> = Vec::new();
            goals.extend(r.drops.iter().filter(|h| (full < 0.9 || h.what != Loot::Heart) && far(h.p) < if h.what == Loot::Heart { 50.0 } else { 30.0 }).map(|h| h.p));
            if let (Some(p), true, false) = (r.layer.shrine, full < 0.45, r.drunk) {
                goals.push(p);
            }
            if let Some(t) = &r.trial {
                // No way out until it is over.
                goals.push(t.room.mid() + v3(24.0, 0.0, 0.0));
            }
            let mut chests: Vec<V3> = r.chests.iter().filter(|c| !c.1).map(|c| c.0).collect();
            chests.extend(r.stalls.iter().filter(|s| !s.used && s.kind != StallKind::Waystone && (s.offer.is_none() || matches!(s.kind, StallKind::Armory | StallKind::Trial)) && (s.kind != StallKind::Shop || r.hero.gold > 60)).map(|s| s.p));
            // The nearest, but once it goes for one it stays with that.
            let far = |p: V3| if self.goal == Some(p) { 0.0 } else { far(p) };
            chests.sort_by(|a, b| far(*a).total_cmp(&far(*b)));
            goals.extend(chests);
            if let Some(b) = r.foes.iter().find(|f| f.kind.boss()) {
                goals.push(b.a.p);
            }
            goals.push(r.layer.exit);
            let goal = goals.into_iter().find(|g| !self.skip.contains(g)).unwrap_or(r.layer.exit);
            if self.goal != Some(goal) {
                self.spent = 0;
                (self.best, self.since) = (u16::MAX, 0);
            }
            if self.spent > 2400 && goal != r.layer.exit && r.trial.is_none() {
                self.skip.push(goal);
            }
            self.goal = Some(goal);
            self.nav.flood_to(&r.site.w, goal, 4000, Some(me));
            self.side = if r.rng.chance(0.5) { 1.0 } else { -1.0 };
            if self.nav.far(me).is_none() && r.me.ground && goal != r.layer.exit && self.spent > 90 && r.trial.is_none() {
                self.skip.push(goal);
            }
        }
        let goal = self.goal.unwrap_or(r.layer.exit);
        let mut way = V3::ZERO;
        let near = if goal == r.layer.exit { 31.0 } else { 9.0 };
        if (goal - me).flat().len() < near && (goal.y - me.y).abs() < 12.0 {
            // Over the edge of the pit, or up to the chest.
            way = (goal - me).flat().unit();
            i.take = r.tick % 10 == 0 && r.reach().is_some();
        } else if let Some((p, jump)) = self.nav.next(me) {
            way = (p - me).flat().unit();
            i.jump = jump && r.me.bumped.is_some() || jump && r.tick % 12 < 5;
        } else {
            way += (goal - me).flat().unit();
        }
        // No nearer for a while: another chest then, or through the wall.
        let far = self.nav.far(me).unwrap_or(u16::MAX - 1);
        self.since += 1;
        if far < self.best {
            (self.best, self.since) = (far, 0);
        }
        if self.since > 420 {
            self.since = 0;
            self.best = u16::MAX;
            if goal != r.layer.exit && r.trial.is_none() && r.foes.iter().all(|f| !f.kind.boss() || !f.awake) {
                self.skip.push(goal);
            }
            self.wild = 100;
            self.whim = r.rng.between(-3.1, 3.1);
        }
        if self.wild > 0 {
            self.wild -= 1;
            way = V3::looking(self.whim, 0.0);
        }
        // The tool that is of use in a fight, or against a wall.
        i.swap = r.tick % 90 == 0 && !matches!(r.hero.tool(), Some(Tool::Bomb));
        if r.hero.owed > 0 && r.reach().is_none() && r.tick % 30 == 0 {
            i.take = true;
        }
        let mut look = way.yaw();
        let mut pitch = -0.15;
        let moved = (me - self.last).len() > 0.2;
        self.last = me;
        self.still = if moved { self.still.saturating_sub(3) } else { self.still + 1 };
        // --------------------------------------------------------------- fighting
        let class = r.hero.class;
        let s = class.stats();
        let head = r.head();
        let foe = r.foes.iter()
            .filter(|f| f.hp > 0.0 && (f.awake || class.shoots()) && (f.a.mid() - head).len() < if class.shoots() { 120.0 } else { 58.0 })
            .filter(|f| class.shoots() || (f.a.p.y - me.y).abs() < 22.0)
            .filter(|f| r.site.w.sees(head, f.a.mid()))
            .min_by(|a, b| (a.a.mid() - me).len2().total_cmp(&(b.a.mid() - me).len2()));
        if let Some(f) = foe {
            let off = f.a.off(me + V3::UP * 9.0);
            let to = (f.a.p - me).flat().unit();
            let lead = if class.shoots() { f.a.v * (off / 230.0) } else { V3::ZERO };
            let d = f.a.mid() + lead - r.eye();
            look = d.yaw();
            pitch = d.unit().y.asin();
            let wound = matches!(f.state, State::Wind(m) if m != Move::Shoot && f.lasts - f.t < 12);
            let side = to.cross(V3::UP) * self.side;
            let fits = if matches!(class, Class::Flail | Class::Mason) { 34.0 } else if class.shoots() { 45.0 } else { s.reach * 0.75 };
            way = if off > fits {
                if class.shoots() { side * 0.6 } else if f.kind == Kind::Bat { to * 0.4 } else { to }
            } else if off < fits * 0.6 {
                side * 0.7 - to * 0.7
            } else {
                side * 0.7
            };
            // Neither into the pit nor into what burns.
            let at = me + way * 9.0 + V3::UP * 3.0;
            if r.site.w.cast(at, -V3::UP, 26.0).is_none_or(|h| h.m == crate::stuff::LAVA) {
                way = -way;
            }
            i.dodge = wound && off < f.kit().reach + 5.0 && r.rng.chance(0.09);
            let facing = turn_to(r.yaw, look).abs() < 0.3;
            if class == Class::Flail && off < 17.0 {
                i.strike = facing && r.tick % 16 < 8;
            } else if matches!(class, Class::Bow | Class::Flail) {
                self.drew += 1;
                i.strike = facing && self.drew % 34 < 30;
            } else {
                i.strike = facing && (class.shoots() || off < s.reach) && (r.arm.act == Act::Ready || r.tick % 9 < 6);
            }
            i.special = facing && !(class == Class::Mason && off < 14.0) && off < if class.shoots() { 100.0 } else { 28.0 } && r.tick % 50 == 0 && class != Class::Hammer || class == Class::Hammer && off < 22.0 && r.tick % 50 == 0;
            i.tool = facing && r.hero.tool().is_some_and(|t| matches!(t, Tool::Bomb | Tool::Rift | Tool::FrostFlask | Tool::AcidVial | Tool::Decoy)) && off > 25.0 && off < 60.0 && r.rng.chance(if f.kind.boss() { 0.01 } else { 0.002 });
            i.jump |= r.me.bumped.is_some() && r.tick % 20 < 8;
        }
        if (self.still > 50 || self.wild > 0) && foe.is_none() {
            // Something in the way: through it, or over it.
            pitch = [-0.2, 0.25, -0.7][self.still as usize / 60 % 3];
            i.strike = self.still % 12 < 6;
            i.jump = self.still % 40 < 12;
            if (self.still > 150 || self.wild == 50) && matches!(r.hero.tool(), Some(Tool::Bomb | Tool::Drill)) {
                i.tool = true;
                self.still = 60;
            }
            if self.still % 90 > 60 {
                way = way.cross(V3::UP) * self.side;
            }
        }
        i.jump |= r.me.wet > 0.4;
        let k = if foe.is_some() { 0.16 } else { 0.1 };
        i.yaw = r.yaw + turn_to(r.yaw, look).clamp(-k, k);
        i.pitch = r.pitch + (pitch - r.pitch).clamp(-0.08, 0.08);
        let (a, b) = (V3::looking(i.yaw, 0.0), V3::looking(i.yaw + std::f32::consts::FRAC_PI_2, 0.0));
        (i.ahead, i.side) = (way.dot(a), way.dot(b));
        i
    }
}

/// Somebody as strong as one is by a depth.
pub fn veteran(depth: u32, seed: u32) -> Hero {
    let mut h = Hero::new(CLASSES[(seed >> 8) as usize % 9]);
    // As strong as one is by then.
    h.level = 1 + (depth - 1) * 3;
    let mut rng = Rng::new(seed as u64);
    for _ in 0..(depth - 1) * 5 {
        let b = rng.pick(&BOONS);
        if h.boons[b as usize] < b.rank().1 {
            h.boons[b as usize] += 1;
        }
        if h.mods.iter().sum::<u8>() < depth as u8 * 2 {
            h.mods[rng.pick(&MODS) as usize] += 1;
        }
    }
    h.mods.iter_mut().for_each(|m| *m = (*m).min(MOD_MAX));
    for _ in 0..depth.min(3) {
        h.give(rng.pick(&TOOLS));
    }
    h.hp = h.most();
    h
}
