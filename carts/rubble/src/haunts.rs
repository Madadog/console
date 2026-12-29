//! What haunts the harder lands: skates under the dunes, wisps over the ash,
//! trolls in the snow, and wights in their mounds.

use crate::beasts::{soft, Cry, RISING};
use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::sky::is_night;
use crate::world::*;
use rapier2d::prelude::Vector;

/// Ticks a skate lies on hard ground before it can do anything about it.
const BEACHED: i32 = 120;
/// How far across the ball is that a troll makes.
const BALL: i32 = 10;
/// Ticks for which fire keeps a troll from healing, and any other blow, and how
/// much of its health comes back in a second.
const SEARED: f32 = 300.0;
const SORE: f32 = 80.0;
const MENDS: f32 = 0.025;
/// A mound's half width and height, and how many of its cells have to be there
/// for whoever lies in it to get up.
pub(crate) const MOUND: (i32, i32) = (15, 10);
pub(crate) const STANDS: usize = 90;
/// How far below the foot of its mound a wight's feet are while it lies there.
pub(crate) const LIES: f32 = 8.0;
/// How often a wight gets up again, and after how many ticks.
const RISES: u8 = 2;
const RESTS: i32 = 300;
/// Ticks it takes to dig itself out.
const DIGS: i32 = 54;

impl Run {
    // ------------------------------------------------------------------- skates

    /// Under it all goes, if the ground is soft enough.
    pub(crate) fn dive(&mut self, m: &mut Mob) -> bool {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        let deep = |d: f32| self.turf(x + d, feet, 10, 10).is_some_and(|t| (0..9).all(|k| soft(self.world.grid.mat((x + d) as i32, t + k))));
        if !m.a.ground || m.a.on.is_some() || ![-7.0, 0.0, 7.0].into_iter().all(deep) {
            return false;
        }
        self.kick_up(x, feet, 9);
        m.a.y = feet + 3.0;
        (m.a.vx, m.a.vy, m.leap, m.phase) = (0.0, 0.0, None, 1);
        self.begin(m, Act::Hide);
        true
    }

    /// A hump runs towards the player through the sand, stops and boils, and
    /// out it comes in an arc. On rock it only flops about.
    pub(crate) fn skate(&mut self, m: &mut Mob, l: &Look) {
        let (x, _) = m.a.mid();
        match m.act {
            Act::Hide => {
                let Some(top) = self.turf(x, m.a.y, 20, 20).filter(|&t| soft(self.world.grid.mat(x as i32, t + 6))) else {
                    // The sand was dug away around it.
                    return self.beach(m);
                };
                m.a.vy = (top as f32 + 3.0 - m.a.y).clamp(-2.0, 2.0) * 60.0;
                let way = if l.dx.abs() < 26.0 { m.a.face } else { l.toward };
                let ahead = self.turf(x + way * 14.0, m.a.y, 20, 20).is_some_and(|t| (2..9).all(|k| soft(self.world.grid.mat((x + way * 14.0) as i32, t + k))));
                m.a.face = way;
                m.a.vx += (if ahead { way * m.kit().speed * self.pace(m) } else { 0.0 } - m.a.vx) * 0.12;
                if self.ticks.is_multiple_of(3) && m.a.vx.abs() > 20.0 {
                    self.furrow(x - way * 6.0, top, 1, -60.0);
                }
                if m.wait == 0 && m.t > 30 && l.dx.abs() < 62.0 && l.dy.abs() < 60.0 && self.may_strike() {
                    self.begin(m, Act::Wind);
                }
            }
            Act::Wind if m.phase == 1 => {
                (m.a.vx, m.a.vy) = (m.a.vx * 0.7, 0.0);
                m.a.face = l.toward;
                if let Some(top) = self.turf(x, m.a.y, 20, 20).filter(|_| m.t % 3 == 0) {
                    let r = self.rng.range(-8, 8) as f32;
                    self.furrow(x + r, top, 1, -80.0);
                }
                if self.beat(m, 36) {
                    self.breach(m, l);
                }
            }
            // Stranded: a hop is all it can do.
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if self.beat(m, 30) {
                    self.begin(m, Act::Charge);
                    let far = l.dx.abs().clamp(12.0, 40.0);
                    if self.hunt.nav.safe(&m.a, l.toward, far, 60.0) {
                        (m.a.vx, m.a.vy, m.a.ground) = (l.toward * far * 2.6, -125.0, false);
                    }
                }
            }
            Act::Charge => {
                if m.a.overlaps(&self.p.a, 0.0) && self.maul(m, 10.0, m.a.vx * 0.6, -90.0) {
                    self.afflict_player(Effect::Poison, 80);
                }
                if m.a.ground && m.t > 5 {
                    if m.great {
                        self.ripple(x, m.a.y + m.a.h as f32, &[-1.0, 1.0], 22.0, 1);
                    }
                    // Flat on its belly, on whatever is there.
                    m.a.vx *= 0.3;
                    self.begin(m, Act::Back);
                }
            }
            Act::Back => {
                m.a.vx *= 0.8;
                if m.t > 30 {
                    m.wait = 80 + (m.pick % 50) as i32;
                    if !self.dive(m) {
                        self.beach(m);
                    }
                }
            }
            Act::Stagger => {
                m.a.vx *= 0.85;
                if self.beat(m, BEACHED) {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                m.a.vx *= 0.8;
                if m.a.ground && m.t > 24 && !self.dive(m) && l.sees && m.t > 40 {
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    /// Out of the ground, and over the player.
    fn breach(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        let aim = y + l.dy;
        if let Some(top) = self.turf(x, m.a.y, 20, 20) {
            for d in -8..9 {
                if d % 2 == 0 {
                    self.furrow(x + d as f32, top, 2, -150.0);
                }
            }
            m.a.y = (top - m.a.h - 2) as f32;
        }
        self.fx.push(Fx::Thud(x, m.a.y, 190.0));
        m.phase = 0;
        self.begin(m, Act::Charge);
        // Right at whoever stands there; it takes a step aside or a leap to miss.
        let t = (l.dx.abs() / 190.0).max(0.2);
        m.a.vx = l.dx.abs().max(30.0) * l.toward / t;
        m.a.vy = ((aim - m.a.mid().1) / t - 0.5 * GRAVITY * 1.15 * t).clamp(-330.0, -60.0);
        m.a.ground = false;
    }

    /// Nothing under it to swim in.
    fn beach(&mut self, m: &mut Mob) {
        m.phase = 0;
        self.begin(m, Act::Stagger);
    }

    /// Throws up the topmost `n` cells of a column. Turf only leaves some of
    /// what is under it.
    fn furrow(&mut self, x: f32, top: i32, n: i32, vy: f32) {
        for y in top..top + n {
            let (c, r) = (self.world.grid.raw(x as i32, y), self.world.grid.rand());
            let m = (c >> 8) as Mat;
            if !soft(m) {
                return;
            }
            let loose = info(m).kind == Kind::Powder;
            if loose {
                self.world.grid.set(x as i32, y, 0);
            } else if r & 3 != 0 {
                continue;
            }
            let c = if loose { c } else { cell(SAND, 6) };
            self.world.throw(x as i32, top - 1, c, (r >> 2 & 63) as f32 - 32.0, vy - (r >> 8 & 31) as f32);
        }
    }

    // -------------------------------------------------------------------- wisps

    /// Keeps so many cells over whatever is below.
    pub(crate) fn hover(&mut self, m: &mut Mob, high: f32) {
        let (x, y) = m.a.mid();
        let bob = (self.ticks as f32 * 0.06 + (m.pick & 63) as f32).sin() * 5.0;
        let want = self.turf(x, y - 6.0, 24, 70).map_or(30.0, |t| t as f32 - high + bob - y);
        m.a.vy += (want * 3.0).clamp(-70.0, 70.0) * 0.12;
    }

    /// Water, snow and cold put a wisp out. Returns whether they did.
    pub(crate) fn dampen(&mut self, m: &mut Mob) -> bool {
        let out = m.a.wet - m.a.mire > 3 || m.a.icy > 5 || m.status.chill > 0 || m.status.frozen > 0;
        if out {
            let (x, y) = m.a.mid();
            m.hp = 0.0;
            self.world.spray(x, y, STEAM, 14, 50.0);
            self.world.spray(x, y, ASH, 8, 40.0);
            self.cues.push(Cue::Hiss(x, y));
        }
        out
    }

    /// Drifts up, flares, and shoots across in a trail of fire. Whatever burns
    /// there burns, and it feeds on that.
    pub(crate) fn wisp(&mut self, m: &mut Mob, l: &Look) {
        if self.dampen(m) {
            return;
        }
        let speed = m.kit().speed * self.pace(m);
        let (x, y) = m.a.mid();
        if m.a.hot > 0 && m.hp > 0.0 {
            m.hp = (m.hp + m.max_hp * 0.2 * DT).min(m.max_hp);
        }
        match m.act {
            Act::Wind => {
                m.fly(-l.dx, -6.0, 14.0, 0.12);
                if m.t < 28 {
                    m.aim = self.lead(l, 0.3);
                }
                if self.beat(m, 38) {
                    let n = m.aim.0.hypot(m.aim.1).max(1.0);
                    (m.a.vx, m.a.vy) = (m.aim.0 / n * 210.0, m.aim.1 / n * 210.0);
                    self.begin(m, Act::Charge);
                    self.cry(Cry::Flare, x);
                }
            }
            Act::Charge => {
                if m.t % 2 == 0 {
                    let r = self.world.grid.rand();
                    self.world.throw(x as i32, y as i32 + 2, cell(FIRE, 10 + (r & 3) as u8), -m.a.vx * 0.2, 30.0 + (r >> 2 & 31) as f32);
                }
                if m.a.overlaps(&self.p.a, 1.0) && self.maul(m, 8.0, m.a.vx * 0.4, -60.0) {
                    self.afflict_player(Effect::Burn, 70);
                    m.t = m.t.max(30);
                }
                if m.t > 34 || m.a.wall != 0 || m.a.ground {
                    // A pyre throws off some of itself.
                    for i in 0..m.if_great(3, 0) {
                        self.shoot(m, ShotKind::Fire, x, y - 6.0, (i - 1) as f32 * 85.0, -140.0, 150, 6.0);
                    }
                    self.begin(m, Act::Strike);
                }
            }
            // Burnt low, for a while.
            Act::Strike => {
                m.a.vx *= 0.9;
                self.hover(m, 9.0);
                m.a.vy *= 0.9;
                if self.beat(m, 56) {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                let far = l.dx.abs() - 62.0;
                let side = if far > 0.0 { l.toward } else { -l.toward };
                m.a.vx += (side * speed * (far.abs() / 24.0).min(1.0) - m.a.vx) * 0.06;
                self.hover(m, 17.0);
                m.a.vy *= 0.9;
                if m.a.wall != 0 {
                    m.a.vy = -70.0;
                }
                if m.t > 80 && l.sees && l.d < 120.0 && self.may_strike() {
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    // ------------------------------------------------------------------- trolls

    /// Digs a ball out of the ground and throws it, or brings both fists down.
    /// Its wounds close while nothing burns them.
    pub(crate) fn troll(&mut self, m: &mut Mob, l: &Look) {
        // `aim.1`: for how long it still doesn't heal.
        m.aim.1 = if m.status.burn > 0 || m.a.hot > 0 { SEARED } else { (m.aim.1 - 1.0).max(if m.flash > 0 { SORE } else { 0.0 }) };
        if m.aim.1 == 0.0 && m.hp > 0.0 && m.hp < m.max_hp {
            m.hp = (m.hp + m.max_hp * MENDS * DT).min(m.max_hp);
        }
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.7;
                m.a.face = l.toward;
                if m.pick == 1 && m.t == 20 {
                    // It has its hands in the ground: what it digs is what it throws.
                    let (x, feet) = (m.a.mid().0 + m.a.face * 14.0, m.a.y + m.a.h as f32);
                    let stuff = self.scoop(x, feet);
                    m.aim.0 = stuff.map_or(0.0, |s| s as f32);
                    if stuff.is_none() {
                        return self.begin(m, Act::Strike);
                    }
                }
                if self.beat(m, if m.pick == 1 { 54 } else { 44 }) {
                    if m.pick == 1 {
                        self.pitch(m, l);
                    } else {
                        self.slam(m, 21.0, 15.0, 21.0);
                        if m.great {
                            self.ripple(m.a.mid().0, m.a.y + m.a.h as f32, &[-1.0, 1.0], 46.0, 3);
                        }
                    }
                    m.crushed = 30;
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => self.rest(m, 50),
            _ => {
                if l.dx.abs() < 32.0 && l.dy.abs() < 28.0 && m.a.ground {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if m.wait == 0 && l.sees && l.d > 56.0 && l.d < 200.0 && m.a.ground {
                    m.pick = 1;
                    m.wait = 210;
                    self.begin(m, Act::Wind);
                    let x = m.a.mid().0;
                    self.cry(Cry::Roar, x);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
        }
    }

    /// Scoops a hole into the ground. Hands back what most of it was.
    fn scoop(&mut self, x: f32, feet: f32) -> Option<Mat> {
        let mut count = [0usize; 256];
        for y in feet as i32 - 4..feet as i32 + 7 {
            for cx in x as i32 - 8..x as i32 + 9 {
                let (dx, dy) = ((cx as f32 - x) / 8.5, (y as f32 - feet) / 6.5);
                let m = self.world.grid.mat(cx, y);
                if dx * dx + dy * dy < 1.0 && (soft(m) || matches!(m, ICE | ROCK | STONE | SANDSTONE | BRICK)) {
                    self.world.grid.set(cx, y, 0);
                    count[m as usize] += 1;
                }
            }
        }
        let most = (0..256).max_by_key(|&m| count[m])?;
        (count.iter().sum::<usize>() > 24).then_some(match most as Mat {
            SNOW | ICE => ICE,
            CLAY | MOSS | SAND | ASH => CLAY,
            _ => STONE,
        })
    }

    /// Throws the ball. Hard packed snow is as good as ice.
    fn pitch(&mut self, m: &mut Mob, l: &Look) {
        let (stuff, salt) = (m.aim.0 as Mat, self.rng.next());
        let half = BALL as f32 / 2.0;
        let ball = (0..BALL * BALL).map(|i| {
            let (dx, dy) = ((i % BALL) as f32 + 0.5 - half, (i / BALL) as f32 + 0.5 - half);
            let r = dx.hypot(dy);
            let light = 11 - (dx + dy) as i32 / 2 + (hash(i % BALL, i / BALL, salt) & 3) as i32;
            if r < half { cell(stuff, light.clamp(3, 15) as u8) } else { 0 }
        });
        let (x, y) = (m.a.mid().0, m.a.y - 9.0);
        if let Some(s) = self.world.add_body(BALL, BALL, ball.collect(), Place::at(x, y), Vector::ZERO, m.a.face * 5.0, None) {
            let (dx, dy) = self.lead(l, 0.45);
            self.hurl(s, dx, dy + m.a.h as f32 / 2.0 + 9.0);
        }
    }

    // ------------------------------------------------------------------- wights

    /// How much of a mound is still there.
    fn mound(&self, (x, base): (f32, f32)) -> usize {
        let (x, base) = (x as i32, base as i32);
        let firm = |x: i32, y: i32| matches!(self.world.grid.kind(x, y), Kind::Solid | Kind::Powder);
        (base - MOUND.1..base).map(|y| (x - MOUND.0..=x + MOUND.0).filter(|&x| firm(x, y)).count()).sum()
    }

    /// Whether the sun is on it.
    fn sunlit(&self, m: &Mob) -> bool {
        let (x, y) = m.a.mid();
        self.tract().depth == 0 && !is_night(self.ticks) && self.ceiling(x, y, 80).is_none()
    }

    /// Down into its mound, if it stands on one. `aim` is where that is, at
    /// its foot.
    pub(crate) fn abed(&mut self, m: &mut Mob) {
        m.a.vx *= 0.8;
        if m.act == Act::Wind {
            return self.begin(m, Act::Roam);
        }
        if !m.a.ground {
            return;
        }
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        if m.aim == (0.0, 0.0) {
            m.aim = (x, feet + MOUND.1 as f32);
        }
        if self.mound(m.aim) >= STANDS && (x - m.aim.0).abs() < 8.0 {
            self.lie_down(m);
        } else if self.sunlit(m) {
            m.awake = true;
        }
    }

    fn lie_down(&mut self, m: &mut Mob) {
        m.a = Actor { face: m.a.face, ..Actor::new(m.aim.0, m.aim.1 + LIES, m.a.w, m.a.h) };
        self.begin(m, Act::Hide);
    }

    /// Lies in its mound until dark. Then it climbs out after whoever is near,
    /// cold enough to put out any fire around it. The sun burns it.
    pub(crate) fn wight(&mut self, m: &mut Mob, l: &Look) {
        if m.aim == (0.0, 0.0) {
            return self.abed(m);
        }
        let (x, y) = m.a.mid();
        let speed = m.kit().speed;
        if !matches!(m.act, Act::Hide) && m.pick != RISING && self.sunlit(m) {
            m.hp -= m.max_hp * 0.11 * DT;
            if self.ticks.is_multiple_of(4) {
                self.world.throw(x as i32, m.a.y as i32 + 2, cell(SMOKE, 8), 0.0, -40.0);
            }
            if m.act == Act::Roam && self.mound(m.aim) >= STANDS {
                self.begin(m, Act::Back);
            }
        }
        if self.ticks.is_multiple_of(12) && m.act != Act::Hide {
            self.snuff(x, y);
        }
        match m.act {
            Act::Hide => {
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                m.a.face = l.toward;
                let bare = self.mound(m.aim) < STANDS;
                if bare || self.dark() && m.wait == 0 && l.d < 120.0 {
                    m.pick = RISING;
                    self.begin(m, Act::Wind);
                    self.cry(Cry::Moan, x);
                }
            }
            Act::Wind if m.pick == RISING => {
                // Out of the ground, bit by bit.
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                let up = (LIES + MOUND.1 as f32) * (m.t as f32 / DIGS as f32).min(1.0);
                m.a.y = m.aim.1 + LIES - up - m.a.h as f32;
                if m.t % 4 == 0 {
                    let r = self.world.grid.rand();
                    self.world.throw(x as i32 + (r & 7) as i32 - 3, (m.aim.1 - MOUND.1 as f32) as i32 - 2, cell(SAND, (r >> 8) as u8 & 7), (r >> 3 & 63) as f32 - 32.0, -90.0);
                }
                if m.t >= DIGS {
                    if m.great {
                        self.court(m);
                    }
                    m.pick = 0;
                    self.begin(m, Act::Roam);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                if self.beat(m, 32) {
                    m.a.face = if l.d < 34.0 { l.toward } else { m.a.face };
                    self.begin(m, Act::Strike);
                    if self.hunt.nav.safe(&m.a, m.a.face, 24.0, 20.0) {
                        m.a.vx = m.a.face * 130.0;
                    }
                }
            }
            Act::Strike => {
                m.a.vx *= 0.88;
                if m.t <= 7 && self.in_front(m, 24.0, 17.0) && self.maul(m, 13.0, m.a.face * 130.0, -80.0) {
                    self.afflict_player(Effect::Chill, 80);
                }
                if self.beat(m, 38) {
                    self.begin(m, Act::Roam);
                }
            }
            // Home, before there is nothing left of it.
            Act::Back => {
                let off = m.aim.0 - x;
                if off.abs() < 6.0 && m.a.ground {
                    return self.lie_down(m);
                }
                self.stroll(m, off.signum(), speed * 1.3);
                m.a.face = off.signum();
                if m.t > 500 || self.mound(m.aim) < STANDS {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                if l.dx.abs() < 25.0 && l.dy.abs() < 18.0 && m.a.ground && self.may_strike() {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, speed);
                }
            }
        }
    }

    /// Fires around it go out.
    fn snuff(&mut self, x: f32, y: f32) {
        for cy in y as i32 - 26..y as i32 + 14 {
            for cx in x as i32 - 34..x as i32 + 35 {
                match self.world.grid.mat(cx, cy) {
                    FIRE => self.world.grid.set(cx, cy, cell(SMOKE, 6)),
                    EMBER => self.world.grid.set(cx, cy, cell(ASH, 6)),
                    _ => {}
                }
            }
        }
    }

    /// Cut down by night, a wight is back in its mound, and gets up again in a
    /// while. Hands back whoever stays dead: one whose mound was dug apart, or
    /// that burned, or that the sun got.
    pub(crate) fn regrave(&mut self, mut m: Mob) -> Option<Mob> {
        let over = m.kind != Foe::Wight || m.aim == (0.0, 0.0) || m.phase >= RISES || m.status.burn > 0 || m.a.hot > 0 || m.hp < -m.max_hp * 0.8;
        if over || self.sunlit(&m) || self.mound(m.aim) < STANDS {
            return Some(m);
        }
        self.clear_up(&mut m);
        if m.great {
            self.dismiss(&m);
        }
        let from = m.a.mid();
        self.world.spray(from.0, from.1, ASH, 26, 70.0);
        self.hunt.gleams.push((Gleam::Mend, from, (m.aim.0, m.aim.1 - 4.0), 40));
        self.cry(Cry::Moan, from.0);
        m.phase += 1;
        self.lie_down(&mut m);
        (m.hp, m.wait, m.awake, m.stun, m.status) = (m.max_hp * 0.6, RESTS, false, 0, Status::default());
        self.mobs.push(m);
        None
    }
}
