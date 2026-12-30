//! The glutton: a slime as big as a cart. It sucks in rubble, water and kegs,
//! which can be seen inside it, and spits them back; whatever is lit goes off
//! in there. Fire dries it out, water swells it, and it comes apart into
//! smaller ones as it is worn down.

use crate::bosses::PHASES;
use crate::cells::*;
use crate::gen::*;
use crate::nav::How;
use crate::sim::*;
use crate::world::*;
use rapier2d::prelude::Vector;

pub(crate) const FLOP: u32 = 0;
pub(crate) const GULP: u32 = 1;
pub(crate) const SPIT: u32 = 2;
const DROOL: u32 = 3;
pub(crate) const SURGE: u32 = 4;

/// How big it is in each phase, next to how it was born.
const SIZES: [f32; PHASES.len() + 1] = [1.0, 0.86, 0.74];
/// The most rubble it holds, and the most loose cells.
const FULL: usize = 4;
const GRIT: usize = 170;
/// The longest side of what goes down its throat.
const THROAT: i32 = 24;
/// Ticks before its juices get at the powder in a keg.
const DIGEST: i32 = 96;
/// What a keg going off in there costs it, as a share of its health.
const BURST: f32 = 0.16;

/// Something it has swallowed.
#[derive(Clone)]
pub struct Morsel {
    pub w: i32,
    pub h: i32,
    pub cells: Vec<u16>,
    /// The same, ready to draw.
    pub px: Vec<u32>,
    prop: Option<Prop>,
    /// Ticks before it goes off, if it is a keg.
    pub fuse: Option<i32>,
}

#[derive(Clone, Default)]
pub struct Belly {
    pub lumps: Vec<Morsel>,
    /// Loose cells.
    pub grit: Vec<u16>,
    /// From -1, dried out, over 0, as it was born, to 1, swollen with water.
    pub wet: f32,
    /// How many times it has come apart.
    split: u8,
}

impl Belly {
    /// What of a blow gets through: dry, it cracks; full of water, it gives.
    pub(crate) fn hide(&self) -> f32 {
        1.0 - self.wet * if self.wet < 0.0 { 0.45 } else { 0.2 }
    }
}

impl Mob {
    /// Where a glutton's mouth is.
    pub(crate) fn maw(&self) -> (f32, f32) {
        let (x, y) = self.a.mid();
        (x + self.a.face * (self.a.w as f32 / 2.0 - 2.0), y + 3.0 * self.size)
    }
}

impl Run {
    /// Hops after the player, falls on them, sucks in what lies about and
    /// spits it back, drools acid, and slides along the floor.
    pub(crate) fn glutton(&mut self, m: &mut Mob, l: &Look) {
        let late = m.phase > 0;
        let haste = [1.0, 0.86, 0.74][m.phase.min(2) as usize] * (1.0 + 0.12 * self.hunt.belly.wet);
        self.digest(m);
        if m.phase > self.hunt.belly.split {
            self.come_apart(m);
        }
        match m.act {
            Act::Roam => self.waddle(m, l, haste),
            Act::Wind => {
                m.a.vx *= 0.75;
                if m.pick != SURGE || m.t < 22 {
                    m.a.face = l.toward;
                }
                if (m.t as f32) < haste * [36.0, 30.0, 38.0, 32.0, 36.0][m.pick.min(4) as usize] {
                    return;
                }
                match m.pick {
                    FLOP => {
                        m.aim = (m.a.mid().0 + l.dx, 0.0);
                        self.jump_to(m, m.aim.0, m.a.y + m.a.h as f32 - 40.0);
                        m.a.vy = -335.0;
                        self.cues.push(Cue::Jump);
                        self.begin(m, Act::Charge);
                    }
                    SURGE => self.begin(m, Act::Charge),
                    DROOL => {
                        for k in 0..if late { 5 } else { 3 } {
                            let t = 0.7 + 0.11 * k as f32;
                            let to = l.dx + (k as f32 - 1.0) * 24.0;
                            let (x, y) = m.maw();
                            self.shoot(m, ShotKind::Spit, x, y - 4.0, to / t, l.dy / t - 160.0 * t, 200, 8.0);
                        }
                        self.begin(m, Act::Strike);
                    }
                    _ => self.begin(m, Act::Hurl),
                }
            }
            Act::Charge if m.pick == FLOP => {
                if m.a.vy > 60.0 && m.a.overlaps(&self.p.a, 0.0) {
                    self.maul(m, 11.0, l.toward * 150.0, -120.0);
                }
                if m.a.ground && m.t > 6 {
                    self.splat(m, late);
                }
            }
            Act::Charge => {
                // Flat along the floor, over whoever stands there.
                m.a.vx = m.a.face * (185.0 + 20.0 * m.phase as f32) * (1.0 - (m.t as f32 / 60.0).powi(3)).max(0.1);
                if m.t % 5 == 0 {
                    let (x, y) = (m.a.mid().0 - m.a.face * m.a.w as f32 / 2.0, m.a.y + m.a.h as f32);
                    self.world.throw(x as i32, y as i32 - 3, cell(ACID, 9), -m.a.face * 20.0, -30.0);
                }
                if m.a.overlaps(&self.p.a, 1.0) {
                    self.maul(m, 11.0, m.a.face * 190.0, -150.0);
                }
                if m.t > 46 || m.a.wall != 0 && m.t > 4 {
                    self.begin(m, Act::Strike);
                    m.t = if m.a.wall != 0 { -30 } else { -12 };
                }
            }
            Act::Hurl if m.pick == GULP => self.gulp(m, l),
            Act::Hurl => {
                m.a.vx *= 0.8;
                m.a.face = l.toward;
                if m.t % 24 == 4 && (m.t / 24 > 1 + m.phase as i32 || !self.spit(m, l)) {
                    self.begin(m, Act::Strike);
                }
            }
            Act::Stagger => {
                if m.t == 1 {
                    // It coughs up what it had.
                    while self.cough(m, 0.0, -150.0).is_some() {}
                }
                self.rest(m, 95);
            }
            _ => self.rest(m, if late { 44 } else { 54 }),
        }
    }

    /// Hops, and now and then thinks of something else to do.
    fn waddle(&mut self, m: &mut Mob, l: &Look, haste: f32) {
        if !m.a.ground {
            if m.a.vy > 60.0 && m.a.overlaps(&self.p.a, -2.0) {
                self.maul(m, 4.0, l.toward * 130.0, -90.0);
            }
            return;
        }
        if m.t == 1 {
            self.fx.push(Fx::Thud(m.a.mid().0, m.a.y + m.a.h as f32, 150.0));
        }
        m.a.vx *= 0.7;
        m.a.face = l.toward;
        if (m.t as f32) < 26.0 * haste {
            return;
        }
        // `poise` counts the hops since it last did anything else.
        let near = l.dx.abs() < 150.0 && l.dy.abs() < 90.0;
        if near && m.poise >= if m.phase > 0 { 1.0 } else { 2.0 } || m.poise >= 4.0 {
            m.poise = 0.0;
            let belly = &self.hunt.belly;
            let laden = belly.lumps.len() + belly.grit.len() / 50;
            let n = if laden >= 2 || laden > 0 && (self.rng.next() >> 4).is_multiple_of(2) {
                SPIT
            } else if m.pick != GULP && self.morsels(m) > 0 {
                GULP
            } else if l.dx.abs() < 60.0 {
                self.one_of(m, if m.phase > 0 { &[FLOP, SURGE, DROOL] } else { &[FLOP, FLOP, SURGE, GULP] })
            } else {
                self.one_of(m, &[FLOP, DROOL, SURGE, GULP])
            };
            return self.plan(m, n);
        }
        m.poise += 1.0;
        m.t = 0;
        let step = if l.dx.abs() < 70.0 && l.dy.abs() < 30.0 { None } else { self.hunt.nav.step(&m.a) };
        match step {
            Some(s) if s.how == How::Jump => return self.jump_to(m, s.x, s.y),
            Some(s) if s.how == How::Drop => {
                m.sink = 10;
                return;
            }
            _ => {}
        }
        let toward = step.map_or(l.toward, |s| (s.x - m.a.mid().0).signum());
        if self.hunt.nav.safe(&m.a, toward, 48.0, 400.0) {
            m.a.vx = toward * (l.dx.abs() * 1.6).clamp(40.0, 96.0 / haste) * self.pace(m).max(0.5);
        }
        (m.a.vy, m.a.ground) = (-185.0, false);
        self.reshape(m);
    }

    /// Lands on its belly: the floor jumps to either side.
    fn splat(&mut self, m: &mut Mob, late: bool) {
        m.leap = None;
        let (x, y, face) = (m.a.mid().0, m.a.y + m.a.h as f32, m.a.face);
        self.slam(m, 0.0, 20.0 * m.size, 12.0);
        m.a.face = face;
        self.cues.push(Cue::Quake(x, y));
        self.world.spray(x, y - 4.0, ACID, 6, 120.0);
        for side in [-1.0, 1.0] {
            for k in 1..if late { 4 } else { 2 } {
                self.hunt.omens.push((Omen::Shock, x + side * (14.0 + 24.0 * k as f32), y, k * 9));
            }
        }
        self.begin(m, Act::Strike);
        m.t = -16;
    }

    // -------------------------------------------------------------- its belly

    /// Bodies in front of it that it could swallow.
    fn morsels(&self, m: &Mob) -> usize {
        let (x, y) = m.maw();
        (0..self.world.bodies.len()).filter(|&s| self.sucks(m, x, y, s).is_some()).count()
    }

    /// How far the body in slot `s` is from its mouth, if it draws it in.
    fn sucks(&self, m: &Mob, x: f32, y: f32, s: usize) -> Option<f32> {
        let b = self.world.bodies[s].as_ref().filter(|b| !b.tied && !b.far && b.limb.free() && b.w.max(b.h) <= THROAT)?;
        let (dx, dy) = ((b.pose.x - x) * m.a.face, b.pose.y - y);
        let d = dx.hypot(dy);
        (dx > -10.0 && d < 125.0 && dy.abs() < 16.0 + 0.4 * d).then_some(d)
    }

    /// Draws everything in front of it into its mouth: rubble, loose cells,
    /// its own young, and the player.
    fn gulp(&mut self, m: &mut Mob, l: &Look) {
        m.a.vx *= 0.8;
        let (x, y) = m.maw();
        let f = m.a.face;
        for s in 0..self.world.bodies.len() {
            let Some(d) = self.sucks(m, x, y, s) else { continue };
            let p = self.world.bodies[s].as_ref().unwrap().pose;
            if d < 15.0 * m.size + 4.0 && self.hunt.belly.lumps.len() < FULL {
                self.swallow(s);
                continue;
            }
            // Off the ground a little, and no faster than it can take them.
            let (vx, vy) = self.world.velocity(s);
            let k = self.world.mass(s).max(1.0);
            let (to, up) = ((x - p.x) / d.max(1.0) * 76.0, (y - p.y) / d.max(1.0) * 76.0);
            self.world.shove(s, p.x, p.y, ((to - vx) * k).clamp(-40.0 * k, 40.0 * k), ((up - vy).clamp(-26.0, 0.0) - 6.0) * k);
        }
        // Loose cells, off the top of whatever lies there.
        for _ in 0..12 {
            let d = 4.0 + (self.world.grid.rand() & 63) as f32 * 1.4;
            let (cx, top) = ((x + f * d) as i32, (y - 6.0 - d * 0.3) as i32);
            let g = &self.world.grid;
            let Some(cy) = (top..y as i32 + 16).find(|&r| !matches!(g.kind(cx, r), Kind::Empty | Kind::Gas)) else { continue };
            let c = g.raw(cx, cy);
            if matches!(g.kind(cx, cy), Kind::Powder | Kind::Liquid) && (c >> 8) as Mat != LAVA && self.world.parts.len() < 300 {
                self.world.grid.set(cx, cy, 0);
                let t = d / 190.0 + 0.05;
                self.world.throw(cx, cy, c, (x - cx as f32) / t, (y - cy as f32) / t - 0.4 * GRAVITY * t);
            }
        }
        let belly = &mut self.hunt.belly;
        self.world.parts.retain(|p| {
            let near = (p.x - x).abs() < 8.0 && (p.y - y).abs() < 9.0;
            if near && matches!((p.c >> 8) as Mat, WATER | BLOOD) {
                belly.wet = (belly.wet + 0.006).min(1.0);
            } else if near && belly.grit.len() < GRIT && info((p.c >> 8) as Mat).kind == Kind::Powder {
                belly.grit.push(p.c);
            }
            !near
        });
        // Its young go back where they came from.
        for o in self.mobs.iter_mut().filter(|o| o.thrall && !o.link() && o.hp > 0.0) {
            let (ox, oy) = o.a.mid();
            let d = (ox - x).hypot(oy - y);
            if (ox - x) * f > -8.0 && d < 100.0 && (oy - y).abs() < 30.0 {
                o.a.vx += ((x - ox).signum() * 120.0 - o.a.vx) * 0.12;
                if d < 14.0 {
                    o.hp = 0.0;
                    m.hp = (m.hp + m.max_hp * 0.03).min(m.max_hp);
                }
            }
        }
        // The player can walk against it, but not stand.
        let (px, py) = self.p.a.mid();
        let d = (px - x) * f;
        if d > -8.0 && d < 115.0 && (py - y).abs() < 14.0 + 0.3 * d && !self.tricks.fooled && self.clear_line(x, y, px, py) {
            self.p.a.vx -= f * (13.0 - d * 0.06);
            if d < 9.0 && (py - y).abs() < 15.0 {
                self.maul(m, 8.0, f * 230.0, -170.0);
                return self.begin(m, Act::Strike);
            }
        }
        if m.t > 82 || self.hunt.belly.lumps.len() == FULL {
            m.a.face = l.toward;
            self.begin(m, Act::Strike);
        }
    }

    /// Takes a body out of the world, into its belly.
    fn swallow(&mut self, s: usize) {
        let mut fuse = None;
        self.hunt.fuses.retain(|f| {
            fuse = fuse.or((f.0 as usize == s).then_some(f.1));
            f.0 as usize != s
        });
        self.tricks.fuses.retain(|f| {
            fuse = fuse.or((f.0 == s).then_some(f.1));
            f.0 != s
        });
        let Some(b) = &self.world.bodies[s] else { return };
        let (px, keg) = (b.px.clone(), b.prop == Some(Prop::Keg));
        if let Some(d) = self.world.put_away(s) {
            let (x, y) = (d.place.x, d.place.y);
            self.hunt.belly.lumps.push(Morsel { w: d.w, h: d.h, cells: d.cells, px, prop: d.prop, fuse: if keg { fuse.or(Some(DIGEST)) } else { None } });
            self.cues.push(Cue::Gulp(x, y));
        }
    }

    /// What goes on in there: fuses burn, and fire and water do their work.
    fn digest(&mut self, m: &mut Mob) {
        let belly = &mut self.hunt.belly;
        let burning = m.a.hot > 0 || m.status.burn > 0;
        if burning {
            belly.wet = (belly.wet - 0.009).max(-1.0);
            m.hp -= 9.0 * DT * brunt(self.depth);
            if self.ticks.is_multiple_of(7) && belly.wet > -1.0 {
                self.world.throw(m.a.mid().0 as i32, m.a.y as i32 - 2, cell(STEAM, 9), 0.0, -40.0);
            }
        } else if m.a.wet > 24 && m.a.sour == 0 && belly.wet < 1.0 {
            // It drinks what it stands in.
            let (x, y) = m.a.cell();
            for _ in 0..5 {
                let r = self.world.grid.rand() as i32;
                let (cx, cy) = (x + r % m.a.w, y + (r >> 8) % m.a.h);
                if self.world.grid.mat(cx, cy) == WATER {
                    self.world.grid.set(cx, cy, 0);
                    self.hunt.belly.wet += 0.004;
                }
            }
        } else {
            belly.wet *= 0.9995;
        }
        let mut lit = 0;
        self.hunt.belly.lumps.retain_mut(|b| {
            let out = b.fuse.as_mut().is_some_and(|t| {
                *t -= 1;
                *t <= 0
            });
            lit += out as i32;
            !out
        });
        for _ in 0..lit {
            self.belch(m);
        }
    }

    /// A keg goes off inside it.
    fn belch(&mut self, m: &mut Mob) {
        let (x, y) = m.a.mid();
        let dmg = m.max_hp * BURST;
        m.hp -= dmg;
        m.flash = 10;
        self.cues.extend([Cue::As(Harm::Fire), Cue::Hit(x, y, dmg), Cue::Quake(x, y), Cue::Burst(x, y, 20.0, Harm::Fire)]);
        self.freeze = self.freeze.max(5);
        self.world.spray(x, m.a.y, ACID, 16, 190.0);
        self.world.spray(x, m.a.y, FIRE, 16, 150.0);
        self.world.spray(x, m.a.y, SMOKE, 12, 90.0);
        // `begin` starts at 0, and its first tick coughs the rest up.
        self.begin(m, Act::Stagger);
    }

    /// Brings up the last thing it swallowed, at this speed. Returns its slot.
    fn cough(&mut self, m: &Mob, vx: f32, vy: f32) -> Option<usize> {
        let b = self.hunt.belly.lumps.pop()?;
        let (x, y) = m.maw();
        let (keg, fuse) = (b.prop == Some(Prop::Keg), b.fuse);
        let s = self.world.add_body(b.w, b.h, b.cells, Place::at(x, y - 4.0), Vector::new(vx, vy), vx * 0.03, b.prop)?;
        if let Some(t) = fuse.filter(|_| keg) {
            // It has been burning in there, and goes on.
            if b.w == 8 { self.tricks.fuses.push((s, t)) } else { self.hunt.fuses.push((s as u8, t)) }
        }
        Some(s)
    }

    /// Spits one thing at the player, or all the grit at once. Returns
    /// whether there was anything.
    fn spit(&mut self, m: &mut Mob, l: &Look) -> bool {
        let (x, y) = m.maw();
        let (tx, ty) = (l.dx + m.a.mid().0 - x, l.dy + m.a.mid().1 - y);
        // In an arc, so that whoever sees it coming can walk out from under.
        let t = (tx.abs() / [170.0, 195.0, 220.0][m.phase.min(2) as usize]).clamp(0.55, 1.15);
        let pull = GRAVITY * self.world.floor.gravity();
        if self.cough(m, tx / t, (ty + 4.0) / t - 0.5 * pull * t).is_some() {
            self.cues.push(Cue::Shoot);
            return true;
        }
        let n = self.hunt.belly.grit.len();
        if n < 45 {
            return false;
        }
        self.cues.push(Cue::Shoot);
        let a = (ty - 6.0).atan2(tx);
        for c in self.hunt.belly.grit.split_off(n.saturating_sub(90)) {
            let r = self.world.grid.rand();
            let (a, v) = (a + ((r & 255) as f32 / 255.0 - 0.5) * 0.5, 190.0 + (r >> 8 & 127) as f32);
            self.world.throw(x as i32, y as i32, c, a.cos() * v, a.sin() * v - 30.0);
        }
        if tx * m.a.face < 74.0 && ty.abs() < 10.0 + 0.35 * tx.abs() {
            self.maul(m, 4.0, m.a.face * 170.0, -90.0);
        }
        true
    }

    // --------------------------------------------------------------- its size

    /// Makes it as big as it is now, on the spot where it stands.
    fn reshape(&mut self, m: &mut Mob) {
        m.size = SIZES[m.phase.min(2) as usize] * (1.0 + 0.13 * self.hunt.belly.wet);
        let k = m.kit();
        let (w, h) = ((k.w as f32 * m.size) as i32, (k.h as f32 * m.size) as i32);
        m.a.x += (m.a.w - w) as f32 / 2.0;
        m.a.y += (m.a.h - h) as f32;
        (m.a.w, m.a.h) = (w, h);
    }

    /// Smaller ones come off it.
    fn come_apart(&mut self, m: &mut Mob) {
        self.hunt.belly.split = m.phase;
        self.reshape(m);
        let (x, y) = m.a.mid();
        self.world.spray(x, y, ACID, 14, 150.0);
        for k in 0..m.phase as i32 {
            let side = if k % 2 == 0 { 1.0 } else { -1.0 };
            let mut o = Mob::new(Foe::Slime, None, self.depth, x + side * 6.0, m.a.y + m.a.h as f32 - 2.0);
            (o.size, o.a.w, o.a.h) = (1.0, kit(Foe::Slime).w, kit(Foe::Slime).h);
            o.max_hp = kit(Foe::Slime).hp * toughness(self.depth) * 0.7;
            (o.hp, o.awake, o.thrall, o.stun) = (o.max_hp, true, true, 20);
            (o.a.vx, o.a.vy) = (side * (110.0 + 20.0 * k as f32), -190.0);
            self.mobs.push(o);
        }
    }

    /// Everything it had inside comes out.
    pub(crate) fn burst_glutton(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        let mut side = 60.0;
        while self.cough(m, side, -170.0).is_some() {
            side = -side;
        }
        for c in std::mem::take(&mut self.hunt.belly.grit) {
            let r = self.world.grid.rand();
            self.world.throw(x as i32, y as i32, c, (r & 255) as f32 - 127.0, -((r >> 8 & 127) as f32) - 40.0);
        }
        self.world.spray(x, y, ACID, 40, 170.0);
    }
}
