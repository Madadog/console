//! Those who live below the Hollow King, and only there. Each of them asks for
//! something else: to count a reaver's cuts, to break a gazer's stare, to get
//! at a gravecaller behind its dead, to go round a juggernaut, and to keep an
//! eye on what a stalker stirs up.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::Fx;

/// A reaver's blows: three cuts one after another, and a leap.
const LEAP: u32 = 7;
/// Ticks for which a gazer takes aim, from which it no longer follows, and for
/// which it stares.
pub(crate) const AIMS: i32 = 50;
pub(crate) const LOCKS: i32 = 36;
pub(crate) const STARES: i32 = 46;
/// How far a stare reaches, and how fast it turns, in radians a tick.
const FAR: f32 = 230.0;
const TURNS: f32 = 0.011;
/// What a gravecaller does: raise the dead, or send a tremor along the floor.
pub(crate) const CALL: u32 = 0;
const MARCH: u32 = 1;
/// How many of its dead may be about, and how one of those is told (`phase`).
const DEAD: usize = 4;
pub(crate) const RAISED: u8 = 9;
/// Ticks for which it fades, and between two such steps.
pub(crate) const FADES: i32 = 14;
const STEPS: f32 = 260.0;
/// A juggernaut's blows, and how many walls it gets through at one go.
const STOMP: u32 = 0;
const RUSH: u32 = 1;
const WALLS: u32 = 5;
/// The share of a blow that gets through its plates.
const PLATES: f32 = 0.3;

impl Foe {
    /// Lives only below the last floor.
    pub fn is_fiend(self) -> bool {
        matches!(self, Foe::Reaver | Foe::Gazer | Foe::Gravecaller | Foe::Juggernaut | Foe::Stalker)
    }
}

impl Mob {
    /// Hardly to be seen: a stalker that is neither striking nor hurt nor wet.
    pub fn veiled(&self) -> bool {
        self.kind == Foe::Stalker && matches!(self.act, Act::Roam | Act::Back) && self.flinch == 0 && self.stun == 0 && self.a.wet == 0 && self.a.hot == 0 && self.status.is_well() && !self.limp.lies()
    }

    /// The dead that a gravecaller got up. There is nothing to be had of them.
    pub fn raised(&self) -> bool {
        self.thrall && self.phase == RAISED
    }

    /// The part of a blow from one side that a juggernaut feels: little of
    /// what meets its plates, and all the rest.
    pub(crate) fn plating(&self, vx: f32, blunt: bool) -> f32 {
        let open = self.act == Act::Stagger || self.status.frozen > 0;
        match (open, blunt) {
            (true, _) => 2.0,
            (_, true) => 1.3,
            _ if vx * self.a.face < 0.0 => PLATES,
            _ => 1.25,
        }
    }
}

impl Run {
    // ----------------------------------------------------------------- reaver

    /// Two cuts and a heavy third, and then it is out of breath. From further
    /// off it leaps, and the floor jumps on both sides of where it lands.
    pub(crate) fn reaver(&mut self, m: &mut Mob, l: &Look) {
        match m.act {
            Act::Roam => {
                if l.dx.abs() < 30.0 && l.dy.abs() < 24.0 && m.a.ground && self.may_strike() {
                    m.pick = 0;
                    self.begin(m, Act::Wind);
                } else if m.wait == 0 && l.sees && m.a.ground && (56.0..120.0).contains(&l.dx.abs()) && l.dy.abs() < 60.0 && self.may_strike() {
                    m.pick = LEAP;
                    m.wait = 200;
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, kit(m.kind).speed);
                }
            }
            Act::Wind if m.pick == LEAP => {
                m.a.vx *= 0.7;
                m.a.face = l.toward;
                if self.beat(m, 30) {
                    let (x, _) = m.a.mid();
                    let to = (l.dx + self.p.a.vx * 0.4).clamp(-105.0, 105.0);
                    m.leap = Some(x + to);
                    (m.a.vx, m.a.vy, m.a.ground) = (to.signum() * 110.0, -275.0, false);
                    self.begin(m, Act::Charge);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                // It turns between two cuts, but not in the middle of one.
                if m.t < 8 {
                    m.a.face = l.toward;
                }
                if self.beat(m, [26, 15, 24][m.pick.min(2) as usize]) {
                    self.begin(m, Act::Strike);
                    if self.hunt.nav.safe(&m.a, m.a.face, 26.0, 20.0) {
                        m.a.vx = m.a.face * if m.pick == 2 { 190.0 } else { 140.0 };
                    }
                }
            }
            Act::Charge => {
                if m.t > 4 && m.a.ground {
                    self.slam(m, 4.0, 15.0, 20.0);
                    self.tremble(m.a.mid().0, m.a.y + m.a.h as f32, &[-1.0, 1.0], 3);
                    m.pick = LEAP;
                    self.begin(m, Act::Stagger);
                } else if m.t > 150 {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Strike => {
                m.a.vx *= 0.86;
                let last = m.pick >= 2;
                if m.t <= 6 && self.in_front(m, if last { 30.0 } else { 25.0 }, 19.0) {
                    self.maul(m, if last { 19.0 } else { 12.0 }, m.a.face * if last { 200.0 } else { 90.0 }, -80.0);
                }
                if self.beat(m, 13) {
                    if last {
                        self.begin(m, Act::Stagger);
                    } else {
                        m.pick += 1;
                        self.begin(m, Act::Wind);
                    }
                }
            }
            _ => self.rest(m, if m.pick == LEAP { 40 } else { 54 }),
        }
    }

    /// Sends the floor jumping away from a place, `n` steps to each side.
    fn tremble(&mut self, x: f32, feet: f32, sides: &[f32], n: i32) {
        for side in sides {
            let mut y = feet;
            for i in 1..=n {
                let to = x + side * (6.0 + 19.0 * i as f32);
                // Along the floor, over steps but not down a hole.
                let Some(s) = self.hunt.nav.spot(to, y - 4.0).filter(|s| (s.y as f32 - y).abs() < 14.0) else { break };
                y = s.y as f32;
                self.hunt.omens.push((Omen::Shock, to, y, 10 + 8 * i));
            }
        }
    }

    // ------------------------------------------------------------------ gazer

    /// Hangs in the air out of reach, takes its time to aim, and then stares:
    /// the stare turns after its victim, and eats into rock. A good blow
    /// breaks it, and once it has stared it sinks down, spent.
    pub(crate) fn gazer(&mut self, m: &mut Mob, l: &Look) {
        let speed = kit(m.kind).speed * self.pace(m);
        let fly = |m: &mut Mob, tx: f32, ty: f32, v: f32, k: f32| {
            let n = tx.hypot(ty).max(1.0);
            let v = v.min(n * 2.0);
            m.a.vx += (tx / n * v - m.a.vx) * k;
            m.a.vy += (ty / n * v - m.a.vy) * k;
        };
        match m.act {
            Act::Wind => {
                fly(m, 0.0, 0.0, 0.0, 0.1);
                if m.t < LOCKS {
                    m.a.face = l.toward;
                    m.aim.0 = l.dy.atan2(l.dx);
                }
                if self.beat(m, AIMS) {
                    self.begin(m, Act::Hurl);
                }
            }
            Act::Hurl => {
                fly(m, 0.0, 0.0, 0.0, 0.1);
                self.stare(m, l);
                if m.t > STARES {
                    self.begin(m, Act::Stagger);
                }
            }
            Act::Stagger => {
                m.a.vx *= 0.94;
                if self.beat(m, 80) {
                    m.wait = 60;
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                if !l.sees {
                    let (x, y) = m.a.mid();
                    return match self.hunt.nav.step(&m.a) {
                        Some(s) => fly(m, s.x - x, s.y - 26.0 - y, speed, 0.08),
                        None => fly(m, l.dx, l.dy, speed, 0.05),
                    };
                }
                // Each has its own height and distance, and sways there.
                let sway = (self.ticks as f32 * 0.03 + (m.pick & 63) as f32).sin();
                let off = 84.0 + (m.pick & 31) as f32;
                fly(m, l.dx - l.toward * off, l.dy - 46.0 + sway * 12.0, speed, 0.05);
                if m.t > 70 && m.wait == 0 && l.d < 170.0 && self.may_strike() {
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    /// One tick of a stare: out to the first thing in its way, which it burns.
    fn stare(&mut self, m: &mut Mob, l: &Look) {
        let mut turn = l.dy.atan2(l.dx) - m.aim.0;
        turn -= (turn / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        m.aim.0 += turn.clamp(-TURNS, TURNS);
        let (c, s) = (m.aim.0.cos(), m.aim.0.sin());
        m.a.face = if c < 0.0 { -1.0 } else { 1.0 };
        let (x, y) = m.a.mid();
        let mut r = m.a.w as f32 / 2.0;
        while r < FAR {
            let (ex, ey) = (x + c * r, y + s * r);
            let hit = self.world.grid.mat(ex as i32, ey as i32);
            if matches!(info(hit).kind, Kind::Solid | Kind::Powder | Kind::Body) && !is_platform(hit) {
                // It takes a while to get through a wall.
                if m.t % 3 == 0 {
                    self.world.carve(ex + c * 2.0, ey + s * 2.0, 4.0, 3, -c * 50.0, -40.0);
                }
                break;
            }
            r += 2.0;
        }
        self.hunt.gleams.push((Gleam::Stare, (x, y), (x + c * r, y + s * r), 2));
        // How far along it the player is, and how far off.
        let (along, off) = (l.dx * c + l.dy * s, (l.dy * c - l.dx * s).abs());
        if along > 0.0 && along < r + 6.0 && off < 8.0 {
            self.maul(m, 15.0, c * 90.0, -60.0);
        }
    }

    // ------------------------------------------------------------ gravecaller

    /// Stays behind its dead, sends tremors along the floor, and steps away
    /// through the dark when someone gets at it.
    pub(crate) fn gravecaller(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        let feet = m.a.y + m.a.h as f32;
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if self.beat(m, if m.pick == CALL { 48 } else { 34 }) {
                    if m.pick == CALL {
                        m.wait = 420;
                        self.raise(m);
                    } else {
                        self.tremble(x, feet, &[l.toward], 8);
                    }
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => self.rest(m, 40),
            Act::Back => {
                m.a.vx *= 0.7;
                if m.t == FADES {
                    // Sooner past them than further back.
                    let ways = [l.toward * 130.0, l.toward * 100.0, -l.toward * 90.0, -l.toward * 60.0];
                    let to = ways.into_iter().find_map(|d| {
                        let to = x + l.dx * (d * l.toward > 0.0) as i32 as f32 * 0.5 + d;
                        let s = self.hunt.nav.spot(to, feet - 6.0).filter(|s| !s.bad && (s.y as f32 - feet).abs() < 60.0)?;
                        let a = Actor::new(to, s.y as f32, m.a.w, m.a.h);
                        (!a.hits(&self.world.grid, a.x as i32, a.y as i32, a.w, a.h)).then_some((a.x, a.y))
                    });
                    self.world.spray(x, y, ASH, 14, 80.0);
                    if let Some(to) = to {
                        (m.a.x, m.a.y, m.a.vx, m.a.vy) = (to.0, to.1, 0.0, 0.0);
                        self.world.spray(m.a.mid().0, m.a.mid().1, ASH, 10, 60.0);
                    }
                }
                if m.t > 2 * FADES {
                    self.begin(m, Act::Roam);
                    m.t = 30;
                }
            }
            _ => {
                if l.d < 44.0 && m.a.ground && self.ticks as f32 > m.aim.0 {
                    m.aim.0 = self.ticks as f32 + STEPS;
                    return self.begin(m, Act::Back);
                }
                self.keep_off(m, l, 88.0, 165.0, kit(m.kind).speed);
                if m.t < 50 || !m.a.ground || !l.sees || l.d > 210.0 {
                    return;
                }
                let dead = self.mobs.iter().filter(|o| o.raised() && o.hp > 0.0).count();
                if m.wait == 0 && dead + 2 <= DEAD {
                    m.pick = CALL;
                    self.begin(m, Act::Wind);
                } else if m.t > 110 && l.dy.abs() < 40.0 && self.may_strike() {
                    m.pick = MARCH;
                    self.begin(m, Act::Wind);
                }
            }
        }
    }

    /// Gets two or three of the dead up, in front of whoever calls them.
    fn raise(&mut self, m: &Mob) {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        for (i, d) in [22.0, 44.0, -20.0].into_iter().enumerate() {
            let bx = x + m.a.face * d;
            let Some(s) = self.hunt.nav.spot(bx, feet - 4.0).filter(|s| !s.bad && (s.y as f32 - feet).abs() < 30.0) else { continue };
            let kind = if i == 2 { Foe::Archer } else { Foe::Skeleton };
            let mut o = Mob::new(kind, None, self.depth, bx, s.y as f32);
            if o.a.hits(&self.world.grid, o.a.x as i32, o.a.y as i32, o.a.w, o.a.h) {
                continue;
            }
            o.max_hp *= 0.5;
            (o.hp, o.awake, o.thrall, o.stun, o.phase) = (o.max_hp, true, true, 36, RAISED);
            self.world.spray(bx, s.y as f32 - 6.0, ASH, 12, 90.0);
            self.mobs.push(o);
        }
        self.cues.push(Cue::Quake(x, feet));
    }

    /// Without anyone left to call them, the dead lie down again.
    pub(crate) fn lay_to_rest(&mut self) {
        if !self.mobs.iter().any(|o| o.kind == Foe::Gravecaller && o.hp > 0.0) {
            for o in self.mobs.iter_mut().filter(|o| o.raised()) {
                o.hp = 0.0;
            }
        }
    }

    // ------------------------------------------------------------- juggernaut

    /// Plates in front and nothing behind. It goes through walls, but not all
    /// of them: lead it into enough, or into one that holds, and it reels.
    pub(crate) fn juggernaut(&mut self, m: &mut Mob, l: &Look) {
        let (x, _) = m.a.mid();
        let feet = m.a.y + m.a.h as f32;
        match m.act {
            Act::Roam => {
                // Slow to turn: that is how to get round it.
                let was = m.a.face;
                if l.dx.abs() < 34.0 && l.dy.abs() < 30.0 && m.a.ground && m.t > 24 {
                    m.pick = STOMP;
                    return self.begin(m, Act::Wind);
                }
                if m.wait == 0 && l.sees && m.a.ground && m.t > 40 && l.d > 60.0 && l.d < 230.0 && l.dy.abs() < 40.0 && was == l.toward && self.may_strike() {
                    m.pick = RUSH;
                    m.wait = 260;
                    return self.begin(m, Act::Wind);
                }
                self.chase(m, l, kit(m.kind).speed);
                if m.t % 34 != 0 {
                    m.a.face = was;
                } else if l.sees {
                    m.a.face = l.toward;
                }
            }
            Act::Wind => {
                m.a.vx *= 0.7;
                if m.pick == RUSH && m.t % 11 == 1 {
                    // It scrapes the floor.
                    self.world.spray(x - m.a.face * 9.0, feet - 1.0, GRAVEL, 3, 70.0);
                }
                if self.beat(m, if m.pick == RUSH { 48 } else { 38 }) {
                    if m.pick == RUSH {
                        m.pick = RUSH + 1;
                        return self.begin(m, Act::Charge);
                    }
                    self.slam(m, 10.0, 19.0, 22.0);
                    self.tremble(x, feet, &[-1.0, 1.0], 3);
                    m.crushed = 40;
                    self.begin(m, Act::Strike);
                }
            }
            Act::Charge => self.rush(m, l),
            Act::Strike => self.rest(m, 44),
            _ => self.rest(m, 110),
        }
    }

    fn rush(&mut self, m: &mut Mob, l: &Look) {
        let f = m.a.face;
        let (x, y) = m.a.mid();
        m.crushed = 20;
        m.a.vx += (f * 205.0 * self.pace(m).min(1.2) - m.a.vx) * 0.1;
        if m.a.overlaps(&self.p.a, 2.0) {
            self.maul(m, 26.0, f * 250.0, -190.0);
        }
        if m.t > 3 && m.a.wall as f32 == f {
            let bx = x + f * (m.a.w as f32 / 2.0 + 5.0);
            if let Some(b) = m.a.push {
                self.world.shove(b as usize, x, y, f * 260.0, -120.0);
            }
            // The whole height of it, and what is left standing after that, or
            // it would catch on the rest.
            for d in [-8.0, 4.0] {
                self.world.shatter(bx, y + d, 14.0, 3, f * 110.0, -70.0);
                self.world.carve(bx - f * 2.0, y + d, 9.0, 3, f * 90.0, -60.0);
            }
            let holds = (0..m.a.h * 6).any(|i| {
                let c = self.world.grid.mat((bx - f * (i % 6) as f32) as i32, m.a.y as i32 + i / 6);
                info(c).kind == Kind::Solid && info(c).hard > 3
            });
            self.fx.push(Fx::Thud(bx, y, 420.0));
            m.pick += 1;
            if holds || m.pick > RUSH + WALLS {
                self.cues.push(Cue::Quake(bx, y));
                (m.a.vx, m.a.vy, m.flash) = (-f * 60.0, -70.0, 6);
                return self.begin(m, Act::Stagger);
            }
            // The way through it is not known to be one yet.
            m.flinch = 30;
            m.a.vx = f * 120.0;
        }
        // Past them it slides on a bit, and it does look where the floor ends.
        // Whatever is behind a wall it finds out when it gets there.
        let ahead = |d: i32| info(self.world.grid.mat((x + f * (m.a.w as f32 / 2.0 + d as f32)) as i32, y as i32)).kind == Kind::Solid;
        let wall = (0..5).any(|i| ahead(i * 5));
        if m.t > 110 || m.t > 20 && l.dx * f < -50.0 || m.a.ground && !wall && m.flinch == 0 && !self.hunt.nav.safe(&m.a, f, 14.0, 70.0) {
            self.begin(m, Act::Strike);
        }
    }

    // ---------------------------------------------------------------- stalker

    /// Comes up unseen, stabs twice, and is gone again. Blows, water and fire
    /// show where it is, and so does what stirs around its feet.
    pub(crate) fn stalker(&mut self, m: &mut Mob, l: &Look) {
        let speed = kit(m.kind).speed;
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.75;
                if m.t < 14 {
                    m.a.face = l.toward;
                }
                if self.beat(m, 24) {
                    self.begin(m, Act::Strike);
                    if self.hunt.nav.safe(&m.a, m.a.face, 34.0, 24.0) {
                        m.a.vx = m.a.face * 210.0;
                    }
                }
            }
            Act::Strike => {
                m.a.vx *= 0.88;
                if m.t == 13 {
                    m.a.face = l.toward;
                    m.a.vx = m.a.face * 110.0;
                }
                if (m.t <= 6 || (14..20).contains(&m.t)) && self.in_front(m, 19.0, 16.0) && self.maul(m, 11.0, m.a.face * 60.0, -50.0) {
                    self.afflict_player(Effect::Bleed, 80);
                }
                if self.beat(m, 46) {
                    if m.a.ground && self.hunt.nav.safe(&m.a, -l.toward, 60.0, 60.0) {
                        (m.a.vx, m.a.vy, m.a.ground) = (-l.toward * 165.0, -170.0, false);
                    }
                    m.wait = 90 + (self.rng.next() >> 4) as i32 % 70;
                    self.begin(m, Act::Back);
                }
            }
            Act::Back => {
                // Round about, until it is time for another go.
                self.keep_off(m, l, 74.0, 130.0, speed);
                if m.wait == 0 || m.t > 240 {
                    self.begin(m, Act::Roam);
                }
            }
            _ => {
                if l.dx.abs() < 42.0 && l.dy.abs() < 20.0 && m.a.ground && l.sees && self.may_strike() {
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, speed);
                }
            }
        }
    }
}
