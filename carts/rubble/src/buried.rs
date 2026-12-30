//! The buried city's foes: scarabs by the dozen, husks that get up again, and
//! a dervish that flings about whatever lies loose.

use crate::art_buried::heap;
use crate::cells::*;
use crate::gen::*;
use crate::ragdoll::Limb;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;

/// How near a scarab in the sand lets someone come, and a husk in its coffin.
pub(crate) const LURK: f32 = 56.0;
pub(crate) const WAKES: f32 = 50.0;
/// Ticks a coffin rattles before it breaks open.
const CREAK: i32 = 56;
/// Ticks a cut down husk lies there, and for how many of them it twitches.
const LIES: i32 = 320;
pub(crate) const TWITCH: i32 = 80;
/// How far around a heap its pieces still belong to it.
const PIECES: f32 = 26.0;
/// How often a husk pushes at what lies on it before it gives up.
const TRIES: i32 = 6;
/// The most grains a dervish holds, and what it takes to throw some.
pub(crate) const LOAD: usize = 96;
const ENOUGH: usize = 30;
const LUMP: usize = 45;

/// What is left of a husk that will get up again.
#[derive(Clone)]
pub struct Heap {
    pub x: f32,
    pub y: f32,
    /// Ticks to go.
    pub t: i32,
    /// Cells of linen it takes to rise, about half of what there was.
    need: usize,
    /// How often it tried to get up under something.
    tries: i32,
    mob: Mob,
}

impl Mob {
    /// How near someone has to come to be felt by one that cannot see.
    pub(crate) fn senses(&self) -> Option<f32> {
        match self.kind {
            _ if self.act != Act::Hide => None,
            Foe::Burrower => Some(150.0),
            Foe::Scarab => Some(LURK),
            Foe::Husk => Some(WAKES),
            Foe::Lurker | Foe::Skate | Foe::Wight => Some(150.0),
            _ => None,
        }
    }

    /// Whether no body is left of it: a dervish is sand and wind, and a husk's
    /// heap has been burned or broken up by then.
    pub(crate) fn dust(&self) -> bool {
        matches!(self.kind, Foe::Dervish | Foe::Wisp) || self.kind == Foe::Husk && self.phase == 2
    }

    /// The share of a blow that gets through the sand a dervish has around it.
    pub(crate) fn padding(&self) -> f32 {
        1.0 - 0.6 * self.load.len() as f32 / LOAD as f32
    }
}

fn loose(m: Mat) -> bool {
    info(m).kind == Kind::Powder && m != COIN
}

/// Shuts the husks that lie where a coffin stands up in it.
pub(crate) fn entomb<'a>(mobs: &mut [Mob], things: impl Iterator<Item = &'a (Thing, i32, i32)> + Clone) {
    for m in mobs.iter_mut().filter(|m| m.kind == Foe::Husk && !m.great) {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        let near = |t: &(Thing, i32, i32)| matches!(t.0, Thing::Prop(Prop::Sarcophagus)) && (t.1 as f32 - x).abs() < 4.0 && (t.2 as f32 - feet).abs() < 12.0;
        if things.clone().any(near) {
            m.act = Act::Hide;
            m.a.y -= 8.0;
        }
    }
}

impl Run {
    // ----------------------------------------------------------------- scarabs

    /// Rears up, leaps, bites and is gone; where there is sand it digs in.
    pub(crate) fn scarab(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed;
        let (x, y) = m.a.mid();
        match m.act {
            Act::Hide => {
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                m.a.face = l.toward;
                let bare = !loose(self.world.grid.mat(x as i32, y as i32));
                if bare || m.t > 40 && l.d < LURK && l.dy.abs() < 34.0 {
                    self.dig_out(m);
                } else if l.d < 130.0 && (self.ticks + (m.pick & 63)).is_multiple_of(64) {
                    self.kick_up(x, y, 1);
                }
            }
            Act::Roam => {
                if m.a.ground && m.wait == 0 && l.dx.abs() < 40.0 && l.dy.abs() < 24.0 && self.may_strike() {
                    self.begin(m, Act::Wind);
                } else if m.wait > 0 && l.d < 60.0 {
                    self.stroll(m, -l.toward, speed);
                    m.a.face = -l.toward;
                } else {
                    self.chase(m, l, speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.7;
                m.a.face = l.toward;
                if self.beat(m, 22) {
                    self.begin(m, Act::Charge);
                    let far = l.dx.abs().clamp(16.0, 48.0);
                    if self.hunt.nav.safe(&m.a, l.toward, far, 60.0) {
                        (m.a.vx, m.a.vy) = (l.toward * far * 3.6, -115.0 + l.dy.clamp(-24.0, 0.0) * 3.0);
                        m.a.ground = false;
                    }
                }
            }
            Act::Charge => {
                if m.a.overlaps(&self.p.a, 1.0) && self.maul(m, 4.0, m.a.vx * 0.5, -60.0) || m.a.ground && m.t > 4 {
                    m.wait = 80 + (m.pick % 50) as i32;
                    self.begin(m, Act::Back);
                }
            }
            _ => {
                if self.stroll(m, -l.toward, speed * 1.2) {
                    m.a.face = -l.toward;
                }
                if m.t > 14 && l.d > 40.0 && self.dig_in(m) {
                    return;
                }
                if m.t > 50 {
                    self.begin(m, Act::Roam);
                }
            }
        }
    }

    /// Into the sand, if it stands on enough of it.
    pub(crate) fn dig_in(&mut self, m: &mut Mob) -> bool {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        let deep = |x: f32| (0..7).all(|d| loose(self.world.grid.mat(x as i32, feet as i32 + d)));
        if !m.a.ground || m.a.on.is_some() || ![-2.0, 2.0].iter().all(|d| deep(x + d)) {
            return false;
        }
        self.kick_up(x, feet, 5);
        m.a.y += m.a.h as f32 + 1.0;
        (m.a.vx, m.a.vy, m.leap) = (0.0, 0.0, None);
        self.begin(m, Act::Hide);
        true
    }

    fn dig_out(&mut self, m: &mut Mob) {
        let x = m.a.mid().0;
        let top = (0..24).map(|d| m.a.y as i32 - d).find(|&y| !loose(self.world.grid.mat(x as i32, y))).unwrap_or(m.a.y as i32);
        self.kick_up(x, top as f32 + 1.0, 8);
        m.a.y = (top + 1 - m.a.h) as f32;
        (m.a.vx, m.a.vy, m.a.ground) = (0.0, -95.0, false);
        m.wait = 0;
        self.begin(m, Act::Roam);
    }

    /// Kicks up the topmost grains around a place in the sand.
    pub(crate) fn kick_up(&mut self, x: f32, y: f32, n: i32) {
        for i in 0..n {
            let (cx, r) = (x as i32 + i - n / 2, self.world.grid.rand());
            let Some(cy) = (0..24).map(|d| y as i32 + 3 - d).find(|&cy| loose(self.world.grid.mat(cx, cy)) && self.world.grid.kind(cx, cy - 1) == Kind::Empty) else { continue };
            let c = self.world.grid.raw(cx, cy);
            self.world.grid.set(cx, cy, 0);
            self.world.throw(cx, cy - 1, c, (r & 63) as f32 - 32.0, -50.0 - (r >> 6 & 63) as f32);
        }
    }

    /// Sand coming down on something as small as a scarab is as good as rubble.
    pub(crate) fn pelted(&mut self, m: &mut Mob) {
        let (x0, y0) = m.a.cell();
        let n = (0..m.a.w * m.a.h).filter(|i| loose(self.world.grid.mat(x0 + i % m.a.w, y0 + i / m.a.w))).count();
        if n > m.if_great(40, 7) && m.act != Act::Hide {
            m.hp -= n as f32 * 0.25 * ruin(self.depth);
            (m.flash, m.stun) = (4, m.stun.max(8));
        }
    }

    // ------------------------------------------------------------------- husks

    /// Shuffles up, reaches out and holds on, and claws whoever doesn't get
    /// loose in time.
    pub(crate) fn husk(&mut self, m: &mut Mob, l: &Look) {
        if m.act == Act::Hide {
            return self.coffin(m, l);
        }
        let speed = m.kit().speed * if m.status.burn > 0 { 1.7 } else { 1.0 };
        if m.status.burn > 0 && m.a.wet == 0 {
            // Dry linen: once it is alight it burns to the end, and runs.
            m.status.burn = m.status.burn.max(30);
            m.hp -= 9.0 * ruin(self.depth) * DT;
            if self.ticks.is_multiple_of(7) {
                self.world.throw(m.a.mid().0 as i32, m.a.y as i32 + 3, cell(FIRE, 12), -m.a.vx, -50.0);
            }
        }
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, 30) {
                    m.a.face = if l.d < 34.0 { l.toward } else { m.a.face };
                    self.begin(m, Act::Strike);
                    if self.hunt.nav.safe(&m.a, m.a.face, 20.0, 20.0) {
                        m.a.vx = m.a.face * 115.0;
                    }
                }
            }
            Act::Strike => {
                m.a.vx *= 0.9;
                if m.t <= 9 && self.in_front(m, 18.0, 15.0) && self.maul(m, 7.0, 0.0, 0.0) {
                    return self.begin(m, Act::Hurl);
                }
                if self.beat(m, 40) {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Hurl => {
                // It has hold of them: a dodge, a blow or a leap breaks it.
                m.a.vx *= 0.8;
                let p = &mut self.p;
                if p.dodge > 0 || l.dx.abs() > 24.0 || l.dy.abs() > 18.0 || self.lure.is_some() {
                    m.wait = 50;
                    return self.begin(m, Act::Roam);
                }
                p.a.vx = p.a.vx.clamp(-16.0, 16.0);
                if m.t == 14 {
                    self.cues.push(Cue::Warn(m.a.mid().0, m.a.y));
                }
                if self.beat(m, 42) {
                    self.maul(m, 11.0, m.a.face * 150.0, -90.0);
                    m.wait = 40;
                    self.begin(m, Act::Roam);
                }
            }
            // Getting up.
            Act::Back => self.rest(m, 40),
            _ if l.dx.abs() < 25.0 && l.dy.abs() < 16.0 && m.a.ground => {
                m.a.vx *= 0.8;
                if m.wait == 0 && self.may_strike() {
                    self.begin(m, Act::Wind);
                }
            }
            _ => self.chase(m, l, speed),
        }
    }

    /// Lies still until someone comes near. Then the coffin rattles, and bursts.
    fn coffin(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        (m.a.vx, m.a.vy) = (0.0, 0.0);
        let shut = self.coffin_at(x, y);
        if let Some(s) = shut {
            let p = self.world.bodies[s].as_ref().unwrap().pose;
            (m.a.x, m.a.y) = (p.x - m.a.w as f32 / 2.0, p.y - m.a.h as f32 / 2.0);
            if m.t == 1 && (l.d > WAKES || l.dy.abs() > 30.0) {
                m.t = 0;
                return;
            }
            if m.t == 1 {
                self.cues.push(Cue::Warn(x, y));
            }
            if m.t % 14 == 2 {
                let side = if m.t % 28 == 2 { 1.0 } else { -1.0 };
                let k = self.world.mass(s);
                self.world.shove(s, p.x, p.y - 12.0, side * 26.0 * k, -18.0 * k);
                self.world.spray(p.x + side * 6.0, p.y - 10.0, SAND, 3, 40.0);
                self.fx.push(Fx::Crack(p.x, p.y, 8));
            }
            if m.t < CREAK {
                return;
            }
            self.world.shatter(p.x, p.y, 19.0, 2, l.toward * 90.0, -60.0);
            self.world.shatter(p.x, p.y, 15.0, 2, l.toward * 90.0, -60.0);
        }
        m.a.face = l.toward;
        (m.awake, m.stun) = (true, 18);
        self.begin(m, Act::Roam);
    }

    fn coffin_at(&self, x: f32, y: f32) -> Option<usize> {
        let s = self.world.grid.body(x as i32, y as i32)? as usize;
        self.world.bodies[s].as_ref().filter(|b| b.prop == Some(Prop::Sarcophagus)).map(|_| s)
    }

    /// A husk that was only cut down slumps into a heap, and gets up again
    /// once. Hands back whoever is dead for good: also a husk that was on fire,
    /// frozen through, in acid, or hit so hard that nothing is left of it.
    pub(crate) fn slump(&mut self, mut m: Mob) -> Option<Mob> {
        let spent = m.phase > 0 || m.status.burn > 0 || m.status.frozen > 0 || m.a.hot > 0 || m.a.sour > 0 || m.hp < -0.5 * m.max_hp;
        if m.kind != Foe::Husk || spent {
            return Some(m);
        }
        let (w, h, cells) = heap(m.a.face < 0.0);
        let need = linen(&cells) * 11 / 20;
        let (x, y) = (m.a.mid().0, m.a.y + (m.a.h - h) as f32 + h as f32 / 2.0);
        if self.world.add_body(w, h, cells, Place::at(x, y), Vector::new(m.a.vx * 0.4, -30.0), 0.0, None).is_none() {
            return Some(m);
        }
        self.clear_up(&mut m);
        self.world.spray(x, y - 4.0, SAND, 8, 70.0);
        self.fx.push(Fx::Crack(x, y, 12));
        self.hunt.heaps.push(Heap { x, y, t: LIES, need, tries: 0, mob: m });
        None
    }

    /// Looks after the heaps: some get up, and some never will.
    pub(crate) fn mind_heaps(&mut self) {
        let mut heaps = std::mem::take(&mut self.hunt.heaps);
        heaps.retain_mut(|h| self.mind_heap(h));
        self.hunt.heaps.append(&mut heaps);
    }

    fn mind_heap(&mut self, h: &mut Heap) -> bool {
        let (hx, hy) = (h.x as i32, h.y as i32);
        if !self.world.grid.holds(hx, hy, hx, hy, 40) {
            return true;
        }
        h.t -= 1;
        if h.t % 4 != 0 {
            return true;
        }
        // Not the limbs of others who fell there.
        let near = |b: &Body| b.limb == Limb::No && (b.pose.x - h.x).hypot(b.pose.y - h.y) < PIECES;
        let mut pieces = Vec::new();
        let (mut n, mut alight, mut sx, mut sy) = (0, false, 0.0, 0.0);
        for (s, b) in self.world.bodies.iter().enumerate() {
            let Some(b) = b.as_ref().filter(|b| b.w * b.h < 400 && near(b)) else { continue };
            let k = linen(&b.cells);
            if k > 0 {
                alight |= b.cells.iter().any(|c| (c >> 8) as Mat == EMBER);
                (n, sx, sy) = (n + k, sx + b.pose.x * k as f32, sy + b.pose.y * k as f32);
                pieces.push(s);
            }
        }
        if n < h.need || alight || h.tries == TRIES {
            // This was the last of it. Dry linen burns to the end.
            let mut m = std::mem::take(&mut h.mob);
            (m.phase, m.hp) = (2, 0.0);
            (m.a.x, m.a.y) = (h.x - m.a.w as f32 / 2.0, h.y - m.a.h as f32 + 3.0);
            self.mobs.push(m);
            return false;
        }
        (h.x, h.y) = (sx / n as f32, sy / n as f32);
        if h.t == TWITCH {
            self.cues.push(Cue::Warn(h.x, h.y));
        }
        if h.t > 0 && h.t < TWITCH && h.t % 16 == 0 {
            for &s in &pieces {
                let k = self.world.mass(s);
                let side = if (h.t / 16 + s as i32) % 2 == 0 { 1.0 } else { -1.0 };
                self.world.shove(s, h.x + side * 5.0, h.y, side * 12.0 * k, -55.0 * k);
            }
            self.world.spray(h.x, h.y - 3.0, SAND, 2, 50.0);
        }
        if h.t > 0 {
            return true;
        }
        let mut m = std::mem::take(&mut h.mob);
        let feet = h.y.ceil() + 3.0;
        let a = Actor::new(h.x, feet, m.a.w, m.a.h);
        let (x0, y0) = a.cell();
        let g = &self.world.grid;
        let theirs = |x: i32, y: i32| g.body(x, y).is_some_and(|s| !g.limp[s as usize] && !pieces.contains(&(s as usize)));
        let under = |x: i32, y: i32| theirs(x, y) || g.kind(x, y) == Kind::Solid && !is_platform(g.mat(x, y));
        if (0..a.w * (a.h - 5)).any(|i| under(x0 + i % a.w, y0 + i / a.w)) {
            // Something lies on top of it: a push from below.
            let mut on: Vec<usize> = (0..a.w * (a.h - 5)).filter_map(|i| g.body(x0 + i % a.w, y0 + i / a.w)).map(|s| s as usize).filter(|s| !pieces.contains(s)).collect();
            on.dedup();
            for s in on {
                self.world.shove(s, h.x, h.y - 8.0, 30.0 * m.a.face, -90.0);
            }
            (h.mob, h.t, h.tries) = (m, 40, h.tries + 1);
            return true;
        }
        for s in pieces {
            self.world.take_away(s);
        }
        self.world.spray(h.x, h.y - 6.0, SAND, 10, 80.0);
        m.a = Actor { face: m.a.face, ..a };
        // A pharaoh gets up twice: `poise` says whether it has once.
        m.phase = if m.great && m.poise == 0.0 { 0 } else { 1 };
        m.poise = 1.0;
        (m.hp, m.awake) = (m.max_hp * 0.6, true);
        (m.flash, m.stun, m.leap, m.lost) = (0, 0, None, 0);
        m.status = Status::default();
        self.begin(&mut m, Act::Back);
        self.mobs.push(m);
        false
    }

    // --------------------------------------------------------------- the dervish

    /// Takes up whatever lies loose, and flings it: in a spray at those near
    /// by, as a lump at those further off. With nothing to hold it is only wind.
    pub(crate) fn dervish(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed;
        let (x, y) = m.a.mid();
        if m.a.wet - m.a.mire > 5 && m.act != Act::Stagger {
            self.drench(m);
        }
        if m.act == Act::Roam {
            self.whip_up(m);
        }
        m.size = 0.8 + 0.5 * m.load.len() as f32 / LOAD as f32;
        match m.act {
            Act::Roam => {
                let ready = m.wait == 0 && self.may_strike();
                if ready && l.sees && m.load.len() >= LUMP + 10 && (60.0..170.0).contains(&l.d) {
                    m.pick = 1;
                    self.begin(m, Act::Wind);
                } else if ready && l.sees && m.load.len() >= ENOUGH && l.d < 76.0 {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if ready && m.load.len() < ENOUGH && l.dx.abs() < 34.0 && l.dy.abs() < 18.0 && m.a.ground {
                    m.pick = 2;
                    self.begin(m, Act::Wind);
                } else {
                    self.sweep(m, l, speed);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.85;
                m.a.face = l.toward;
                if self.beat(m, if m.pick == 1 { 38 } else { 30 }) {
                    m.aim = self.lead(l, 0.25);
                    self.begin(m, if m.pick == 2 { Act::Charge } else { Act::Hurl });
                }
            }
            Act::Hurl if m.pick == 1 => {
                if m.t == 1 || m.great && m.t == 14 && m.load.len() >= LUMP {
                    self.cast_lump(m);
                }
                m.wait = 90;
                self.rest(m, 26);
            }
            Act::Hurl => {
                m.a.vx *= 0.85;
                self.blow_sand(m);
                if m.load.is_empty() || m.t > 26 {
                    m.wait = 70;
                    self.begin(m, Act::Roam);
                }
            }
            Act::Charge => {
                let on = self.hunt.nav.safe(&m.a, m.a.face, 14.0, 20.0);
                m.a.vx = if on { m.a.face * 165.0 } else { 0.0 };
                if m.a.overlaps(&self.p.a, 2.0) && self.maul(m, 6.0, m.a.face * 170.0, -110.0) || m.t > 18 || m.a.wall != 0 {
                    m.wait = 80;
                    self.begin(m, Act::Roam);
                }
            }
            _ => self.rest(m, 120),
        }
        if m.act != Act::Stagger && self.ticks.is_multiple_of(9) && m.a.ground {
            // Dust in its wake.
            self.kick_up(x - m.a.face * 6.0, y + m.a.h as f32 / 2.0, 1);
        }
    }

    /// Goes for loose stuff when it holds too little, and else for the player.
    fn sweep(&mut self, m: &mut Mob, l: &Look, speed: f32) {
        // It fills up while nobody is about.
        let most = if l.d > 120.0 { LOAD * 3 / 4 } else { ENOUGH };
        if m.load.len() >= most {
            return self.keep_off(m, l, 34.0, 110.0, speed);
        }
        let (x, feet) = (m.a.mid().0 as i32, (m.a.y + m.a.h as f32) as i32);
        if self.ticks.is_multiple_of(16) {
            let g = &self.world.grid;
            let heap = |x: i32| (feet - 9..feet + 5).filter(|&y| loose(g.mat(x, y))).count() > 1;
            let found = (1..14).flat_map(|i| [i * 7, -i * 7]).find(|d| heap(x + d) && heap(x + d + d.signum()));
            m.aim = found.map_or((0.0, 0.0), |d| ((x + d) as f32, 1.0));
        }
        if m.aim.1 == 1.0 && m.leap.is_none() {
            let d = m.aim.0 - x as f32;
            self.stroll(m, if d.abs() < 4.0 { 0.0 } else { d.signum() }, speed);
        } else {
            self.chase(m, l, speed);
        }
    }

    /// Lifts the topmost grains around it, and keeps those that reach it.
    fn whip_up(&mut self, m: &mut Mob) {
        let (x, y) = m.a.mid();
        if m.load.len() < LOAD {
            for _ in 0..12 {
                let r = self.world.grid.rand();
                let (cx, cy) = (x as i32 + (r & 63) as i32 - 32, y as i32 + 14 - (r >> 6) as i32 % 30);
                let c = self.world.grid.raw(cx, cy);
                if loose((c >> 8) as Mat) && matches!(self.world.grid.kind(cx, cy - 1), Kind::Empty | Kind::Gas) {
                    self.world.grid.set(cx, cy, 0);
                    self.world.throw(cx, cy - 1, c, (x - cx as f32) * 4.5, -70.0 - (cy as f32 - y).max(0.0) * 4.0);
                }
            }
        }
        if m.flash == 0 {
            self.world.catch_loose(x, y, 11.0, LOAD, &mut m.load);
        }
    }

    /// Water makes mud of it: down comes all it held.
    fn drench(&mut self, m: &mut Mob) {
        let (x, y) = m.a.mid();
        for (i, c) in std::mem::take(&mut m.load).into_iter().enumerate() {
            let r = self.world.grid.rand();
            let c = if i % 3 == 0 && (c >> 8) as Mat == SAND { cell(QUICKSAND, c as u8 & 15) } else { c };
            let side = if r & 1 == 0 { -1 } else { 1 };
            self.world.let_drop(x as i32 + side * (m.a.w / 2 + 2 + (r >> 1 & 7) as i32), y as i32 + (r >> 4 & 15) as i32 - 10, c);
        }
        self.fx.push(Fx::Thud(x, y + 8.0, 160.0));
        self.begin(m, Act::Stagger);
    }

    /// Sand in the face: hurts little and shoves a lot.
    fn blow_sand(&mut self, m: &mut Mob) {
        let (x, y) = m.a.mid();
        let n = m.aim.0.hypot(m.aim.1).max(1.0);
        let (c, s) = (m.aim.0 / n, m.aim.1 / n);
        for _ in 0..3 {
            let Some(grain) = m.load.pop() else { break };
            let r = self.world.grid.rand();
            let (v, side) = (230.0 + (r & 63) as f32, (r >> 6 & 127) as f32 - 63.0);
            self.world.throw((x + c * 9.0) as i32, (y + s * 9.0) as i32 - 2, grain, c * v - s * side, s * v + c * side - 30.0);
        }
        let (px, py) = self.p.a.mid();
        let (dx, dy) = (px - x, py - y);
        let (along, across) = (dx * c + dy * s, (dy * c - dx * s).abs());
        if m.t > 3 && (0.0..84.0).contains(&along) && across < 9.0 + along * 0.22 && self.clear_line(x, y, px, py) {
            self.maul(m, 8.0, c * 190.0, -70.0);
        }
    }

    /// Presses half of what it holds into a lump, and throws that.
    fn cast_lump(&mut self, m: &mut Mob) {
        let (x, y) = m.a.mid();
        let held = m.load.split_off(m.load.len().saturating_sub(LUMP));
        let gravel = held.iter().filter(|&&c| (c >> 8) as Mat == GRAVEL).count() * 2 > held.len();
        let (w, stuff) = (8, if gravel { STONE } else { SANDSTONE });
        // Round, as far as the grains go.
        let mut at: Vec<i32> = (0..w * w).collect();
        at.sort_by_key(|i| (2 * (i % w) + 1 - w).pow(2) + (2 * (i / w) + 1 - w).pow(2));
        let mut cells = vec![0; (w * w) as usize];
        for (&i, c) in at.iter().zip(&held) {
            cells[i as usize] = cell(stuff, (*c as u8 & 15) / 2 + 4);
        }
        let from = (x + m.a.face * 10.0, y - 6.0);
        if let Some(s) = self.world.add_body(w, w, cells, Place::at(from.0, from.1), Vector::ZERO, m.a.face * 6.0, None) {
            self.hurl(s, x + m.aim.0 - from.0, y + m.aim.1 - from.1);
        }
    }

    /// A blow knocks some of what it holds out of it.
    pub(crate) fn shed(&mut self, i: usize, dmg: f32, vx: f32) {
        let m = &mut self.mobs[i];
        let (x, y) = m.a.mid();
        let n = (4 + (dmg * 0.6) as usize).min(m.load.len());
        for c in m.load.split_off(m.load.len() - n) {
            let r = self.world.grid.rand();
            self.world.throw(x as i32, y as i32, c, vx * 0.6 + (r & 127) as f32 - 63.0, -40.0 - (r >> 7 & 127) as f32);
        }
    }

    /// The last of a dervish: everything it held.
    pub(crate) fn spill(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        self.world.spray(x, y, SAND, 24, 90.0);
        for &c in &m.load {
            let r = self.world.grid.rand();
            self.world.let_drop(x as i32 + (r & 7) as i32 - 3, y as i32 + 6 - (r >> 3 & 15) as i32, c);
        }
    }
}

fn linen(cells: &[u16]) -> usize {
    cells.iter().filter(|&&c| (c >> 8) as Mat == LINEN).count()
}

impl World {
    /// Gives up a body, cells and all.
    fn take_away(&mut self, s: usize) {
        self.unstamp(s);
        if let Some(b) = self.bodies[s].take() {
            self.phys.remove_body(b.rb);
        }
    }

    /// Leaves a loose cell at a place, or in the first free one above it.
    fn let_drop(&mut self, x: i32, y: i32, c: u16) {
        let free = |y: &i32| matches!(self.grid.kind(x, *y), Kind::Empty | Kind::Gas);
        if let Some(y) = (0..40).map(|d| y - d).find(free) {
            self.grid.set(x, y, c);
        }
    }

    /// Takes the powder that flies within `r` of a point out of the air, until
    /// `into` holds `most`.
    fn catch_loose(&mut self, x: f32, y: f32, r: f32, most: usize, into: &mut Vec<u16>) {
        self.parts.retain(|p| {
            let caught = into.len() < most && loose((p.c >> 8) as Mat) && (p.x - x).hypot(p.y - y) < r;
            if caught {
                into.push(p.c);
            }
            !caught
        });
    }
}
