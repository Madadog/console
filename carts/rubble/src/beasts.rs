//! The beasts of the open country: wolves, boars, crows and what lies in the
//! bog, and the game that runs from all of them.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::world::Fx;
use crate::haunts::LIES;
use crate::sky::is_night;

/// How far from the player a pack keeps while it waits for its turn.
const RING: f32 = 46.0;
/// How near to a fire a wolf goes.
const SCORCH: f32 = 46.0;
/// How far a lurker's tongue reaches, and how fast.
pub(crate) const TONGUE: f32 = 92.0;
const FLICK: f32 = 6.5;
/// Half the width of the pool it lies in, and how deep that is.
const POOL: (i32, i32) = (15, 13);
/// The most coins a crow gets away with.
const PURSE: u32 = 12;
/// How near anyone may come to a deer, a hare or a bird.
const SHY: f32 = 96.0;

/// What a creature is heard to do.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Cry {
    Howl,
    Snort,
    Caw,
    Croak,
    Flare,
    Roar,
    Moan,
    Wings,
    /// The sound of a job paid for.
    Paid,
    /// The stroke of a hammer.
    Hammer,
    /// Someone in the village, by number.
    Talk(u8),
}

impl Foe {
    /// Lives under the open sky.
    pub fn wild(self) -> bool {
        self.tame() || matches!(self, Foe::Wolf | Foe::Boar | Foe::Crow | Foe::Lurker | Foe::Skate | Foe::Wisp | Foe::Troll | Foe::Wight)
    }
    /// Runs from everyone and harms nobody.
    pub fn tame(self) -> bool {
        matches!(self, Foe::Deer | Foe::Hare | Foe::Bird)
    }
}

impl Mob {
    /// In the ground, but with enough of it out to be hit.
    pub(crate) fn sunk(&self) -> bool {
        match self.kind {
            Foe::Lurker => self.phase == 1,
            Foe::Skate => self.act == Act::Wind && self.phase == 1,
            Foe::Wight => self.act == Act::Wind && self.pick == RISING,
            _ => false,
        }
    }

    /// Share of its weight that isn't borne by wings, or by hot air.
    pub(crate) fn wing(&self) -> f32 {
        let down = self.stun > 0 || self.status.frozen > 0;
        let up = match self.kind {
            Foe::Crow => self.awake,
            Foe::Bird => self.act == Act::Back,
            _ => true,
        };
        if down { 0.6 } else if up { 0.0 } else { 1.0 }
    }

    /// Bends its flight towards (`dx`, `dy`) from here.
    pub(crate) fn fly(&mut self, dx: f32, dy: f32, v: f32, k: f32) {
        let n = dx.hypot(dy).max(1.0);
        self.a.vx += (dx / n * v - self.a.vx) * k;
        self.a.vy += (dy / n * v - self.a.vy) * k;
    }
}

/// What a wight's `pick` is while it digs itself out.
pub(crate) const RISING: u32 = 9;

/// Ground that a snout, a fin or a spade gets through.
pub(crate) fn soft(m: Mat) -> bool {
    matches!(m, MOSS | CLAY | SAND | GRAVEL | ASH | SNOW)
}

/// Whether one can lie in it.
fn muddy(m: Mat) -> bool {
    matches!(m, QUICKSAND | WATER)
}

impl Run {
    /// Whether it is night where the player is: it always is, underground.
    pub(crate) fn dark(&self) -> bool {
        self.tract().depth > 0 || is_night(self.ticks)
    }

    pub(crate) fn cry(&mut self, what: Cry, x: f32) {
        self.cues.push(Cue::Cry(what, x));
    }

    /// The first row of ground at a column, near a height: whatever carries
    /// someone, with nothing on it.
    pub(crate) fn turf(&self, x: f32, y: f32, up: i32, down: i32) -> Option<i32> {
        let firm = |y: i32| matches!(self.world.grid.kind(x as i32, y), Kind::Solid | Kind::Powder) && !is_platform(self.world.grid.mat(x as i32, y));
        let y = y as i32;
        (y - up..y + down).find(|&y| firm(y)).filter(|&t| t > y - up)
    }

    /// Those of the open country who have noticed nobody.
    pub(crate) fn idle(&mut self, m: &mut Mob, l: &Look) {
        m.t += 1;
        match m.kind {
            Foe::Wolf => self.prowl(m),
            Foe::Deer | Foe::Hare | Foe::Bird => self.graze(m, l),
            Foe::Lurker | Foe::Skate | Foe::Wight if m.act == Act::Hide => {
                (m.a.vx, m.a.vy) = (0.0, 0.0);
                if m.kind != Foe::Wight {
                    m.phase = 1;
                } else if m.aim == (0.0, 0.0) {
                    m.aim = (m.a.mid().0, m.a.y + m.a.h as f32 - LIES);
                }
            }
            Foe::Lurker => {
                m.a.vx *= 0.8;
                if m.a.ground && m.t > 20 {
                    self.wallow(m);
                }
            }
            Foe::Skate => {
                m.a.vx *= 0.8;
                self.dive(m);
            }
            Foe::Wight => self.abed(m),
            Foe::Wisp => {
                (m.a.vx, m.a.vy) = (m.a.vx * 0.9, m.a.vy * 0.8);
                self.hover(m, 13.0);
                self.dampen(m);
            }
            Foe::Crow => {
                // It hops about, looking for something that shines.
                m.act = Act::Roam;
                m.a.vx *= 0.8;
                if m.a.ground && !is_night(self.ticks) && self.rng.chance(1) {
                    m.a.face = if self.rng.chance(50) { 1.0 } else { -1.0 };
                    (m.a.vx, m.a.vy) = (m.a.face * 34.0, -60.0);
                }
            }
            _ => self.amble(m, 0.4),
        }
    }

    /// Up and down, with a rest at either end.
    fn amble(&mut self, m: &mut Mob, k: f32) {
        m.act = Act::Roam;
        let beat = (self.ticks + (m.pick & 255) * 3) % 520;
        let dir = if beat < 110 { 1.0 } else if (260..370).contains(&beat) { -1.0 } else { 0.0 };
        if dir != 0.0 && m.a.ground && m.a.wall == 0 && self.hunt.nav.safe(&m.a, dir, 12.0, 16.0) {
            m.a.face = dir;
            m.a.vx += (dir * m.kit().speed * k - m.a.vx) * 0.12;
        } else {
            m.a.vx *= 0.8;
        }
    }

    // ------------------------------------------------------------------ wolves

    /// Something burning near a wolf, or near where it means to go.
    fn blaze(&self, m: &Mob, l: &Look) -> Option<f32> {
        let g = &self.world.grid;
        let (x, y) = m.a.mid();
        let ahead = x + l.dx.clamp(-60.0, 60.0);
        let (x0, x1) = (x.min(ahead) as i32 - 20, x.max(ahead) as i32 + 20);
        let hot = |x: i32, y: i32| matches!(g.mat(x, y), FIRE | EMBER | LAVA);
        (y as i32 - 18..y as i32 + 10).step_by(2).find_map(|cy| (x0..x1).step_by(2).find(|&cx| hot(cx + (cy & 2) / 2, cy))).map(|cx| cx as f32)
    }

    /// Spreads out to either side of the player, and leaps once someone stands
    /// on the other. By night it is quicker. It won't go near a fire.
    pub(crate) fn wolf(&mut self, m: &mut Mob, l: &Look) {
        let dark = self.dark();
        let speed = m.kit().speed * if dark { 1.15 } else { 1.0 };
        let (px, _) = self.quarry();
        let x = m.a.mid().0;
        if m.phase == 0 {
            m.phase = 1;
            self.howl(m);
        }
        // `aim`: where it saw a fire, and for how long it minds.
        m.aim.1 = (m.aim.1 - 1.0).max(0.0);
        if (self.ticks + (m.pick & 7)).is_multiple_of(8) {
            if let Some(fx) = self.blaze(m, l) {
                m.aim = (fx, 40.0);
            }
        }
        let afraid = m.aim.1 > 0.0;
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if afraid {
                    self.begin(m, Act::Back);
                } else if self.beat(m, if dark { 24 } else { 30 }) {
                    self.begin(m, Act::Charge);
                    let far = l.dx.abs().clamp(26.0, 62.0);
                    if self.hunt.nav.safe(&m.a, l.toward, far, 60.0) {
                        (m.a.vx, m.a.vy) = (l.toward * far * 3.4, -120.0 + l.dy.clamp(-24.0, 0.0) * 3.0);
                        m.a.ground = false;
                    }
                }
            }
            Act::Charge => {
                let bit = m.a.overlaps(&self.p.a, 1.0) && self.maul(m, if dark { 10.0 } else { 8.0 }, m.a.vx * 0.6, -70.0);
                if bit || m.a.ground && m.t > 5 {
                    m.a.vx *= 0.4;
                    m.wait = 46 + (m.pick % 40) as i32;
                    self.begin(m, Act::Back);
                }
            }
            Act::Back => {
                // Away again, before anyone can answer.
                let from = if afraid { m.aim.0 - x } else { l.dx };
                self.stroll(m, -from.signum(), speed);
                m.a.face = -from.signum();
                if m.t > 26 {
                    self.begin(m, Act::Roam);
                }
            }
            _ if afraid => {
                let off = m.aim.0 - x;
                let away = if off < 0.0 { 1.0 } else { -1.0 };
                if off.abs() < SCORCH {
                    self.stroll(m, away, speed * 0.8);
                } else {
                    self.stroll(m, 0.0, speed);
                }
                m.a.face = l.toward;
            }
            _ => {
                let near = |o: &&Mob| o.kind == Foe::Wolf && o.awake && o.hp > 0.0 && (o.a.mid().0 - px).abs() < 170.0;
                let side = |o: &Mob| (o.a.mid().0 - px).signum() == -l.toward;
                let (same, across): (Vec<&Mob>, Vec<&Mob>) = self.mobs.iter().filter(near).partition(|o| side(o));
                let first = same.iter().all(|o| (o.a.mid().0 - px).abs() >= l.dx.abs());
                let (alone, crowded) = (same.is_empty() && across.is_empty(), same.len() > across.len());
                let flanked = !across.is_empty() || alone || m.t > 170;
                let level = l.dy.abs() < 30.0;
                if crowded && first && level && m.a.ground && l.dx.abs() < 64.0 && self.hunt.nav.safe(&m.a, l.toward, l.dx.abs() + RING, 40.0) {
                    // Over them, to the other side.
                    let feet = m.a.y + m.a.h as f32;
                    return self.jump_to(m, px + l.toward * RING, feet - 16.0);
                }
                if flanked && level && l.sees && m.wait == 0 && m.a.ground && l.dx.abs() < 66.0 && self.may_strike() {
                    return self.begin(m, Act::Wind);
                }
                if m.leap.is_some() {
                    return;
                }
                if l.dx.abs() < RING - 14.0 && level && m.a.ground {
                    self.stroll(m, -l.toward, speed * 0.7);
                } else if l.dx.abs() > RING + 10.0 || !level || crowded && first {
                    self.chase(m, l, speed);
                } else {
                    self.stroll(m, 0.0, speed);
                }
            }
        }
    }

    /// The whole pack hears it.
    fn howl(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        self.cry(Cry::Howl, x);
        for o in self.mobs.iter_mut().filter(|o| o.kind == Foe::Wolf) {
            let (ox, oy) = o.a.mid();
            if (ox - x).abs() < 220.0 && (oy - y).abs() < 100.0 {
                (o.awake, o.phase) = (true, 1);
                o.haste = m.if_great(260, o.haste);
            }
        }
    }

    /// While there is nobody about, a wolf goes after whatever game is.
    fn prowl(&mut self, m: &mut Mob) {
        m.phase = 0;
        let (x, y) = m.a.mid();
        let near = |o: &Mob| (o.a.mid().0 - x).abs() + (o.a.mid().1 - y).abs() * 2.0;
        let prey = (0..self.mobs.len()).filter(|&i| self.mobs[i].kind.tame() && self.mobs[i].hp > 0.0 && near(&self.mobs[i]) < 150.0);
        let prey = prey.min_by_key(|&i| near(&self.mobs[i]) as i32);
        match prey {
            _ if m.wait > 0 || !m.a.ground => m.a.vx *= if m.a.ground { 0.8 } else { 1.0 },
            Some(i) => {
                let o = &mut self.mobs[i];
                let dx = o.a.mid().0 - x;
                if m.a.overlaps(&o.a, 3.0) {
                    // Eaten, and nothing left of it for anyone else.
                    (o.hp, o.phase) = (0.0, 1);
                    m.hp = (m.hp + m.max_hp * 0.3).min(m.max_hp);
                    m.wait = 240;
                    return;
                }
                m.a.face = dx.signum();
                if dx.abs() < 44.0 && self.hunt.nav.safe(&m.a, m.a.face, dx.abs(), 40.0) {
                    (m.a.vx, m.a.vy, m.a.ground) = (dx.signum() * 190.0, -90.0, false);
                } else {
                    self.stroll(m, dx.signum(), m.kit().speed);
                }
            }
            None => self.amble(m, 0.4),
        }
    }

    // ------------------------------------------------------------------- boars

    /// Paws the ground, then runs straight on, turf flying. Rock and wood stop
    /// it, and it takes a while to get over that.
    pub(crate) fn boar(&mut self, m: &mut Mob, l: &Look) {
        let (x, y) = m.a.mid();
        let feet = m.a.y + m.a.h as f32;
        match m.act {
            Act::Wind => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if m.t % 9 == 1 {
                    self.world.break_at((x - m.a.face * 6.0) as i32, feet as i32, 2, -m.a.face * 70.0, -60.0);
                }
                if self.beat(m, 38) {
                    self.begin(m, Act::Charge);
                    self.cry(Cry::Snort, x);
                }
            }
            Act::Charge => {
                let f = m.a.face;
                m.a.vx += (f * 220.0 * self.pace(m).min(1.2) - m.a.vx) * 0.14;
                if m.a.ground && m.t % 2 == 0 {
                    self.plough(x - f * 7.0, feet, f);
                }
                if m.a.overlaps(&self.p.a, 1.0) {
                    self.maul(m, 15.0, f * 210.0, -190.0);
                }
                if m.t > 2 && m.a.wall as f32 == f {
                    let bx = x + f * (m.a.w as f32 / 2.0 + 1.0);
                    let lump = m.a.push.and_then(|b| self.world.bodies[b as usize].as_ref()?.cells.iter().find(|c| **c != 0).copied());
                    let hard = lump.is_some_and(|c| !soft((c >> 8) as Mat)) || (0..m.a.h).any(|d| {
                        let c = self.world.grid.mat(bx as i32, m.a.y as i32 + d);
                        info(c).kind == Kind::Solid && !is_platform(c) && !soft(c)
                    });
                    if !hard {
                        // Through earth it goes.
                        self.world.carve(bx + f * 3.0, y, 8.0, 2, f * 90.0, -120.0);
                        m.a.vx = f * 130.0;
                        return;
                    }
                    self.world.shatter(bx, y, 9.0, 2, f * 80.0, -60.0);
                    if let Some(b) = m.a.push {
                        self.world.shove(b as usize, x, y, f * 170.0, -60.0);
                    }
                    self.fx.push(Fx::Thud(bx, y, 380.0));
                    m.hp -= m.max_hp * 0.08;
                    (m.a.vx, m.a.vy, m.flash) = (-f * 60.0, -70.0, 6);
                    return self.begin(m, Act::Stagger);
                }
                if m.t > 80 || m.t > 20 && (l.dx * f) < -70.0 || !self.hunt.nav.safe(&m.a, f, 16.0, 90.0) {
                    self.begin(m, Act::Strike);
                }
            }
            // Skids to a halt, and looks round for them.
            Act::Strike => self.rest(m, 34),
            Act::Stagger => self.rest(m, m.if_great(65, 120)),
            _ => {
                let clear = l.dy.abs() < 30.0 && l.sees && m.a.ground && m.t > 40;
                if clear && l.d < 190.0 && self.hunt.nav.safe(&m.a, l.toward, 30.0, 60.0) && self.may_strike() {
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
        }
    }

    /// Turns up the topmost cells of soft ground, for a furrow.
    fn plough(&mut self, x: f32, feet: f32, f: f32) {
        let x = x as i32;
        let Some(top) = (feet as i32 - 2..feet as i32 + 3).find(|&y| self.world.grid.mat(x, y) != EMPTY) else { return };
        if !soft(self.world.grid.mat(x, top)) {
            return;
        }
        let c = self.world.grid.raw(x, top);
        self.world.grid.set(x, top, 0);
        let r = self.world.grid.rand();
        self.world.throw(x, top - 2, c, -f * (30.0 + (r & 63) as f32), -70.0 - (r >> 6 & 63) as f32);
    }

    // ------------------------------------------------------------------- crows

    /// Circles, calls, and swoops. What it gets hold of it makes off with, and
    /// coins that lie about are as good as those in a pocket.
    pub(crate) fn crow(&mut self, m: &mut Mob, l: &Look) {
        let laden = !m.load.is_empty();
        let speed = m.kit().speed * self.pace(m);
        let (x, y) = m.a.mid();
        m.a.face = if m.a.vx < 0.0 { -1.0 } else { 1.0 };
        match m.act {
            Act::Wind => {
                m.fly(-l.dx, -l.dy - 26.0, 24.0, 0.12);
                m.a.face = l.toward;
                if self.beat(m, 26) {
                    m.aim = self.lead(l, 0.25);
                    self.begin(m, Act::Charge);
                }
            }
            Act::Charge => {
                m.fly(m.aim.0, m.aim.1, 215.0, 0.2);
                if m.a.overlaps(&self.p.a, 1.0) {
                    if self.maul(m, 3.0, m.a.vx * 0.4, -40.0) {
                        self.rob(m);
                    }
                    self.begin(m, Act::Back);
                } else if m.t > 34 || m.a.wall != 0 || m.a.ground {
                    self.begin(m, if m.t > 6 { Act::Roam } else { Act::Back });
                }
            }
            Act::Back => {
                // Gold is heavy: it doesn't get away as fast as it came.
                let v = if laden { speed * 0.85 } else { speed * 1.3 };
                let up = if self.ceiling(x, y, 30).is_some() { 10.0 } else if m.t < 50 { -60.0 } else { -8.0 + (m.t as f32 * 0.09).sin() * 20.0 };
                m.fly(-l.toward * 60.0, up, v, 0.09);
                if m.a.wall != 0 {
                    m.a.vy = -110.0;
                }
                if !laden && m.t > 90 {
                    self.begin(m, Act::Roam);
                } else if l.d > 215.0 {
                    // Far enough: it comes down, and looks at what it has.
                    self.begin(m, Act::Roam);
                    (m.awake, m.lost) = (false, 0);
                }
            }
            _ if laden => self.begin(m, Act::Back),
            _ => {
                if (self.ticks + (m.pick & 15)).is_multiple_of(16) {
                    // `phase`: whether it has seen something shine.
                    m.phase = 0;
                    if let Some((cx, cy)) = self.glint(x, y) {
                        (m.aim, m.phase) = ((cx as f32, cy as f32), 1);
                    }
                }
                if m.phase == 1 {
                    let (dx, dy) = (m.aim.0 - x, m.aim.1 - 3.0 - y);
                    m.fly(dx, dy, speed * 1.2, 0.12);
                    if dx.hypot(dy) < 9.0 {
                        self.pick_up(m);
                    }
                    return;
                }
                if l.sees {
                    let a = self.ticks as f32 * 0.04 + (m.pick & 63) as f32;
                    m.fly(l.dx + a.cos() * 58.0, l.dy - 44.0 + (a * 1.7).sin() * 10.0, speed, 0.06);
                    if m.t > 90 + (m.pick % 70) as i32 && l.d < 100.0 && self.may_strike() {
                        self.begin(m, Act::Wind);
                        self.cry(Cry::Caw, x);
                    }
                } else {
                    m.fly(l.dx, l.dy - 40.0, speed, 0.05);
                }
            }
        }
    }

    /// Coins lying near a place, but not at the player's feet.
    fn glint(&self, x: f32, y: f32) -> Option<(i32, i32)> {
        let (px, py) = self.p.a.mid();
        let g = &self.world.grid;
        let far = |cx: i32, cy: i32| (cx as f32 - px).hypot(cy as f32 - py) > 34.0;
        (y as i32 - 10..y as i32 + 60).find_map(|cy| (x as i32 - 60..x as i32 + 60).find(|&cx| g.mat(cx, cy) == COIN && far(cx, cy)).map(|cx| (cx, cy)))
    }

    /// Takes the coins around its beak.
    fn pick_up(&mut self, m: &mut Mob) {
        let (cx, cy) = (m.aim.0 as i32, m.aim.1 as i32);
        for y in cy - 4..cy + 5 {
            for x in cx - 5..cx + 6 {
                if self.world.grid.mat(x, y) == COIN && m.load.len() < PURSE as usize {
                    m.load.push(self.world.grid.raw(x, y));
                    self.world.grid.set(x, y, 0);
                }
            }
        }
        m.phase = 0;
        self.cues.push(Cue::Coin);
    }

    /// Takes coins out of the player's pocket.
    fn rob(&mut self, m: &mut Mob) {
        let k = m.if_great(2, 1);
        let n = (k * (4 + 2 * self.depth as u32).min(PURSE)).min(self.p.gold);
        self.p.gold -= n;
        for _ in 0..n {
            m.load.push(cell(COIN, (self.rng.next() >> 7) as u8 & 15));
        }
        if n > 0 {
            self.cues.push(Cue::Coin);
            self.cues.push(Cue::Say(m.if_great("THE VULTURE HAS YOUR GOLD", "THE CROW HAS YOUR GOLD")));
        }
    }

    /// A crow that dies drops what it took.
    pub(crate) fn let_go(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        for &c in &m.load {
            let r = self.world.grid.rand();
            self.world.throw(x as i32, y as i32 - 9, c, (r & 127) as f32 - 64.0, -30.0 - (r >> 7 & 63) as f32);
        }
    }

    // ---------------------------------------------------------- what lies in wait

    /// The row where a pool of mud or water begins at a column.
    fn mudline(&self, x: f32, y: f32) -> Option<i32> {
        let g = &self.world.grid;
        (y as i32 - 12..y as i32 + 14).find(|&y| muddy(g.mat(x as i32, y)))
    }

    /// Wallows in soft ground until it is mud, and goes under. Returns whether
    /// there was a place for it.
    pub(crate) fn wallow(&mut self, m: &mut Mob) -> bool {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        if muddy(self.world.grid.mat(x as i32, feet as i32 - 3)) && muddy(self.world.grid.mat(x as i32, feet as i32 + 3)) {
            // There is a pool here to begin with.
            m.phase = 1;
            self.begin(m, Act::Hide);
            return true;
        }
        let rim = |d: i32| self.turf(x + d as f32, feet, 14, 14);
        let (Some(a), Some(b)) = (rim(-POOL.0), rim(POOL.0)) else { return false };
        // Level with the lower bank, or it would run off.
        let level = a.max(b);
        let deep = |d: i32| (POOL.1 as f32 * (1.0 - (d as f32 / POOL.0 as f32).powi(2))) as i32;
        let g = &self.world.grid;
        let good = |d: i32| (level..level + deep(d)).all(|y| soft(g.mat(x as i32 + d, y)));
        if (a - b).abs() > 8 || !(1 - POOL.0..POOL.0).all(good) {
            return false;
        }
        for d in 1 - POOL.0..POOL.0 {
            let cx = x as i32 + d;
            for y in level - 14..level + deep(d) {
                if y >= level {
                    let shade = (hash(cx, y, 3) & 7) as u8;
                    self.world.grid.set(cx, y, cell(QUICKSAND, shade));
                } else if soft(self.world.grid.mat(cx, y)) {
                    self.world.grid.set(cx, y, 0);
                }
            }
        }
        self.world.spray(x, level as f32 - 2.0, QUICKSAND, 10, 80.0);
        (m.phase, m.a.y, m.a.vx, m.a.vy, m.leap) = (1, level as f32 + 1.0, 0.0, 0.0, None);
        self.begin(m, Act::Hide);
        true
    }

    /// Lies in its pool with its eyes out. Its tongue catches whoever comes
    /// near and draws them in, unless they dodge, hit it, or get behind
    /// something solid.
    pub(crate) fn lurker(&mut self, m: &mut Mob, l: &Look) {
        let ((x, _), tongue) = (m.a.mid(), TONGUE * m.reach());
        if m.phase == 1 {
            (m.a.vx, m.a.vy) = (m.a.vx * 0.8, 0.0);
            let Some(level) = self.mudline(x, m.a.y + 4.0) else {
                // Its pool is gone: dried up, frozen, or blown away.
                m.phase = 0;
                self.p.a.web = 0;
                return self.begin(m, Act::Stagger);
            };
            let out = if m.act == Act::Hide { 1.0 } else { -6.0 };
            m.a.y += (level as f32 + out - m.a.y).clamp(-1.0, 1.0);
        } else {
            m.a.vx *= if m.act == Act::Roam { 1.0 } else { 0.8 };
        }
        let mouth = (m.a.mid().0 + m.a.face * m.if_great(9.0, 5.0), m.a.y + m.if_great(5.0, 3.0));
        let (px, py) = self.p.a.mid();
        let (dx, dy) = (px - mouth.0, py - mouth.1);
        match m.act {
            Act::Hide => {
                m.a.face = l.toward;
                if (self.ticks + (m.pick & 31)).is_multiple_of(40) && l.d < 150.0 {
                    self.world.throw(x as i32 + (m.pick as i32 & 7) - 3, m.a.y as i32 - 3, cell(QUICKSAND, 9), 0.0, -40.0);
                }
                let level = m.a.y as i32 + 3;
                if l.dx.abs() > 30.0 && muddy(self.world.grid.mat((x + l.toward * 12.0) as i32, level)) {
                    m.a.vx = l.toward * m.kit().speed;
                }
                if m.wait == 0 && l.d < tongue - 8.0 && l.dy.abs() < 60.0 && self.may_strike() {
                    self.begin(m, Act::Wind);
                    self.cry(Cry::Croak, x);
                }
            }
            Act::Wind => {
                m.a.face = l.toward;
                if m.t < 26 {
                    m.aim = (dy.atan2(dx), 0.0);
                }
                if self.beat(m, 36) {
                    self.begin(m, Act::Strike);
                }
            }
            Act::Strike => {
                let (c, s) = (m.aim.0.cos(), m.aim.0.sin());
                for _ in 0..3 {
                    m.aim.1 += FLICK / 3.0;
                    let tip = (mouth.0 + c * m.aim.1, mouth.1 + s * m.aim.1);
                    let p = &self.p.a;
                    if tip.0 > p.x - 3.0 && tip.0 < p.x + p.w as f32 + 3.0 && tip.1 > p.y - 3.0 && tip.1 < p.y + p.h as f32 + 3.0 {
                        let caught = self.lure.is_none() && self.maul(m, 5.0, -c * 60.0, -40.0);
                        return self.begin(m, if caught { Act::Hurl } else { Act::Back });
                    }
                    if m.aim.1 > tongue || matches!(self.world.grid.kind(tip.0 as i32, tip.1 as i32), Kind::Solid | Kind::Powder | Kind::Body) && m.aim.1 > 7.0 {
                        return self.begin(m, Act::Back);
                    }
                }
            }
            // It has hold of them.
            Act::Hurl => {
                m.a.face = l.toward;
                m.aim = (dy.atan2(dx), dx.hypot(dy));
                let free = self.p.dodge > 0 || m.aim.1 > tongue + 24.0 || !self.clear_line(mouth.0, mouth.1, px, py) || self.lure.is_some() || m.t > 260;
                if free {
                    return self.begin(m, Act::Back);
                }
                let p = &mut self.p.a;
                let pull = 78.0 - (m.t as f32 * 0.4).min(30.0);
                p.vx += (-dx.signum() * pull - p.vx) * 0.32;
                if m.aim.1 > 22.0 {
                    p.x -= dx.signum() * 0.35;
                }
                if m.aim.1 < 24.0 {
                    let beat = m.t % 50;
                    if beat == 26 {
                        self.cues.push(Cue::Warn(mouth.0, mouth.1));
                    }
                    if beat == 49 {
                        self.maul(m, 7.0, 0.0, 0.0);
                    }
                }
            }
            Act::Back => {
                m.aim.1 -= FLICK * 1.4;
                if m.aim.1 <= 4.0 {
                    m.aim.1 = 0.0;
                    m.wait = 90 + (m.pick % 40) as i32;
                    if m.phase == 1 {
                        self.begin(m, Act::Hide);
                    } else if !self.wallow(m) {
                        self.begin(m, Act::Roam);
                    }
                }
            }
            Act::Stagger => self.rest(m, 80),
            _ => {
                m.aim.1 = 0.0;
                if m.a.ground && m.t > 90 && m.t % 30 == 0 && self.wallow(m) {
                    return;
                }
                if m.wait == 0 && m.t > 30 && l.d < tongue - 8.0 && l.sees && m.a.ground {
                    self.begin(m, Act::Wind);
                } else {
                    self.chase(m, l, m.kit().speed);
                }
            }
        }
    }

    // -------------------------------------------------------------------- game

    /// The side danger comes from, if it is near: the player, or a hunter.
    fn peril(&self, m: &Mob, l: &Look) -> Option<f32> {
        let (x, y) = m.a.mid();
        let wary = if m.kind == Foe::Deer { SHY } else { SHY * 0.62 };
        if l.d < wary && l.dy.abs() < 60.0 {
            return Some(l.toward);
        }
        let hunter = |o: &&Mob| o.hp > 0.0 && matches!(o.kind, Foe::Wolf | Foe::Boar | Foe::Troll) && (o.a.mid().1 - y).abs() < 50.0 && (o.a.mid().0 - x).abs() < wary * 0.8;
        self.mobs.iter().find(hunter).map(|o| if o.a.mid().0 < x { -1.0 } else { 1.0 })
    }

    fn graze(&mut self, m: &mut Mob, l: &Look) {
        if m.act == Act::Back || self.peril(m, l).is_some() {
            return self.shy(m, l);
        }
        match m.kind {
            Foe::Deer => self.amble(m, 0.16),
            // By hops, with a look round after each.
            _ => {
                m.a.vx *= 0.8;
                if m.a.ground && self.rng.chance(2) {
                    m.a.face = if self.rng.chance(70) { m.a.face } else { -m.a.face };
                    let v = if m.kind == Foe::Hare { (46.0, -70.0) } else { (24.0, -40.0) };
                    if self.hunt.nav.safe(&m.a, m.a.face, 14.0, 20.0) {
                        (m.a.vx, m.a.vy, m.a.ground) = (m.a.face * v.0, v.1, false);
                    }
                }
            }
        }
    }

    /// Stands stock still while someone is in sight, and bolts when they come
    /// nearer.
    pub(crate) fn shy(&mut self, m: &mut Mob, l: &Look) {
        let speed = m.kit().speed;
        if m.act != Act::Back {
            m.a.vx *= if m.a.ground { 0.8 } else { 1.0 };
            m.a.face = if m.awake { l.toward } else { m.a.face };
            if let Some(from) = self.peril(m, l) {
                (m.act, m.t, m.a.face) = (Act::Back, 0, -from);
                if m.kind == Foe::Bird {
                    self.cry(Cry::Wings, m.a.mid().0);
                }
            } else if l.d > 170.0 {
                m.awake = false;
            }
            return;
        }
        let peril = self.peril(m, l);
        if let Some(from) = peril.filter(|_| m.t % 20 == 0) {
            m.a.face = -from;
        }
        match m.kind {
            Foe::Bird => {
                // Up and away, and down again somewhere else.
                let (x, y) = m.a.mid();
                let high = m.t < 80 + (m.pick % 60) as i32 || peril.is_some();
                let dy = if self.ceiling(x, y, 20).is_some() { 30.0 } else if high { -46.0 + (m.pick % 17) as f32 } else { 40.0 };
                m.fly(m.a.face * 60.0, dy, speed * if m.t < 30 { 1.3 } else { 1.0 }, 0.12);
                if m.a.wall != 0 {
                    m.a.face = -m.a.face;
                }
                if !high && self.turf(x, y, 2, 6).is_some() {
                    (m.act, m.t, m.awake) = (Act::Roam, 0, false);
                }
                return;
            }
            Foe::Hare if m.a.ground => {
                (m.a.vx, m.a.vy, m.a.ground) = (m.a.face * speed, -62.0 - (m.pick >> 3 & 31) as f32, false);
                m.pick = self.rng.next() >> 4;
            }
            Foe::Hare => {}
            _ => {
                // It leaps now and then, for no reason but that it can.
                if self.stroll(m, m.a.face, speed) && m.a.ground && m.t % 38 == 12 {
                    (m.a.vy, m.a.ground) = (-150.0, false);
                }
            }
        }
        if m.a.ground && (m.a.wall as f32 == m.a.face || !self.hunt.nav.safe(&m.a, m.a.face, 20.0, 60.0)) {
            // No way on: past them, then.
            m.a.face = -m.a.face;
            (m.a.vx, m.a.vy, m.a.ground) = (m.a.face * speed, -170.0, false);
        }
        if m.t > 70 && peril.is_none() {
            (m.act, m.t, m.awake) = (Act::Roam, 0, false);
        }
    }

    /// What a deer, a hare or a bird leaves whoever shot it: something to eat.
    /// Wolves leave nothing.
    pub(crate) fn game(&mut self, m: &Mob) {
        if m.phase == 1 {
            return;
        }
        let (x, y) = m.a.mid();
        self.cues.push(Cue::Kill(x, y));
        self.lay_out(m);
        let n = match m.kind {
            Foe::Deer => 2,
            Foe::Hare => 1,
            _ => self.rng.chance(50) as i32,
        };
        for i in 0..n {
            let mut a = Actor::new(x, y + 3.0, 7, 6);
            (a.vx, a.vy) = (i as f32 * 50.0 - 25.0, -90.0);
            self.loot.push((Loot::Morsel, a));
        }
    }
}
