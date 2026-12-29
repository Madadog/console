//! Who goes limp, and when: the dead, whoever a hard blow or a long fall knocks
//! off their feet, and the player at the end.
//!
//! The bodies themselves are the business of `ragdoll.rs`. A foe that is only
//! knocked down keeps its health, its bar and its troubles: its box goes along
//! with the trunk of the doll, and where that comes to rest it gets up.

use crate::actor::*;
use crate::arms::Class;
use crate::cells::*;
use crate::figures::{self, hold, Figure};
use crate::foes::*;
use crate::gen::Foe;
use crate::ragdoll::Fall;
use crate::relics::Relic;
use crate::sim::*;
use crate::{art, art_foes};
use rapier2d::prelude::Vector;

/// How fast a blow must send a foe for it to lose its footing, and a fall.
const THROWN: f32 = 300.0;
const FELL: f32 = 350.0;
/// How many may lie knocked down at once, and how long each then stays up.
const DOWN: usize = 5;
const WARY: i32 = 300;
/// Ticks for which a foe lies at least, for which it must have lain still, and
/// after which it gets up even if it never does.
const LIES: i32 = 45;
const STILL: i32 = 20;
const LONG: i32 = 260;
/// Ticks that getting up takes.
const RISE: i32 = 16;
/// The jolt from which being thrown about hurts.
const BUMP: f32 = 190.0;
/// Ticks for which a blow is what somebody dies of.
const LATELY: u32 = 4;

/// The last blow a foe took.
#[derive(Clone, Copy, Debug)]
struct Struck {
    v: (f32, f32),
    how: Blow,
    at: u32,
}

/// How a foe stands: on its feet, or with a doll to show for it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Limp {
    /// Its doll, while it lies.
    doll: Option<u32>,
    struck: Option<Struck>,
    /// Ticks it has lain, and lain still.
    down: i32,
    still: i32,
    /// Ticks before it can be knocked down again.
    wary: i32,
    /// Ticks until it is up again, and how it lay.
    rise: i32,
    tilt: f32,
    /// How fast it went when last seen: what differs from that is a push.
    v: (f32, f32),
}

impl Limp {
    /// Whether a doll lies there in its place.
    pub(crate) fn lies(&self) -> bool {
        self.doll.is_some()
    }

    /// How far it still leans while it gets up.
    pub fn lean(&self) -> f32 {
        let k = self.rise as f32 / RISE as f32;
        self.tilt * k * k
    }
}

impl Mob {
    /// Those a blow can knock off their feet: light, with limbs, and with
    /// nothing better to do in the air.
    fn topples(&self) -> bool {
        let steady = matches!(self.kind, Foe::Bat | Foe::Burrower | Foe::Scarab | Foe::Crow | Foe::Bird | Foe::Skate) || self.kind.is_boss();
        !steady && self.kit().sway / self.size >= 0.6 && !self.hidden() && !self.ghost() && self.status.frozen == 0 && figures::of(self.kind, self.great).is_some()
    }
}

impl Run {
    // ------------------------------------------------------------ knocked down

    /// A foe was struck. A blast takes its legs from under it.
    pub(crate) fn knock(&mut self, i: usize, dmg: f32, v: (f32, f32), how: Blow) {
        let m = &mut self.mobs[i];
        m.limp.struck = Some(Struck { v, how, at: self.ticks });
        if how == Blow::Boom && dmg > m.max_hp * 0.15 {
            self.topple(i);
        }
    }

    /// Whether a foe lies about, and can do nothing: called once a tick for
    /// each. It is on the way down, along with its doll, or gets up.
    pub(crate) fn lies(&mut self, i: usize) -> bool {
        let m = &mut self.mobs[i];
        m.limp.wary = (m.limp.wary - 1).max(0);
        m.limp.rise = (m.limp.rise - 1).max(0);
        if m.limp.doll.is_none() {
            let since = m.limp.struck.map_or(u32::MAX, |s| self.ticks.wrapping_sub(s.at));
            let thrown = m.stun > 0 && since < 60 && m.a.vx.hypot(m.a.vy) > THROWN;
            let falls = since < 120 && m.a.vy > FELL;
            if !thrown && !falls {
                return false;
            }
            self.topple(i);
        }
        let Some((id, (at, v))) = self.mobs[i].limp.doll.and_then(|id| Some((id, self.world.trunk(id)?))) else {
            // Its doll was left behind, or there never was one.
            self.mobs[i].limp.doll = None;
            return false;
        };
        let m = &mut self.mobs[i];
        for t in [&mut m.flash, &mut m.crushed, &mut m.flinch, &mut m.wait, &mut m.haste] {
            *t = (*t - 1).max(0);
        }
        let push = Vector::new(m.a.vx - m.limp.v.0, m.a.vy - m.limp.v.1);
        if push.length() > 1.0 {
            self.world.fling(id, push);
        }
        // Its box stands on whatever the trunk lies on.
        let was = m.a;
        (m.a.x, m.a.y) = (at.x - m.a.w as f32 / 2.0, at.y + 3.0 - m.a.h as f32);
        (m.a.vx, m.a.vy) = (v.x + push.x, v.y + push.y);
        m.a.settle(&mut self.world);
        let (x, y) = m.a.cell();
        let room = !m.a.hits(&self.world.grid, x, y, m.a.w, m.a.h);
        if !room {
            (m.a.x, m.a.y) = (was.x, was.y);
        }
        (m.a.ground, m.a.wall, m.a.on, m.a.push) = (false, 0, None, None);
        let l = &mut m.limp;
        l.v = (m.a.vx, m.a.vy);
        l.down += 1;
        l.still = if v.length() < 16.0 { l.still + 1 } else { 0 };
        let rested = l.down > LIES && l.still > STILL || l.down > LONG;
        if rested && room && m.hp > 0.0 && m.status.frozen == 0 {
            self.world.drop_doll(id);
            // Heads up is no lean at all, and it gets up the shorter way.
            let tilt = at.sin.atan2(at.cos);
            m.limp = Limp { wary: WARY, rise: RISE, tilt, ..Limp::default() };
            (m.a.vx, m.a.vy, m.stun) = (0.0, 0.0, RISE);
            return true;
        }
        let jolt = self.world.take_jolt(id);
        if jolt > BUMP {
            let dmg = ((jolt - BUMP) * 0.05).min(12.0) * ruin(self.depth);
            self.wound_by(i, dmg, 0.0, 0.0, Blow::Rubble);
        }
        true
    }

    /// Takes a foe off its feet, if it is one that can be.
    fn topple(&mut self, i: usize) {
        let m = &self.mobs[i];
        let l = &m.limp;
        if m.hp <= 0.0 || l.lies() || l.wary > 0 || l.rise > 0 || !m.topples() || self.world.dolls().0 >= DOWN {
            return;
        }
        let v = (m.a.vx, m.a.vy.min(FELL));
        let Some(id) = self.doll_of(i, v) else { return };
        let m = &mut self.mobs[i];
        (m.act, m.t, m.leap, m.stun) = (Act::Roam, 0, None, 0);
        m.limp = Limp { doll: Some(id), v: (m.a.vx, m.a.vy), struck: m.limp.struck, ..Limp::default() };
    }

    fn doll_of(&mut self, i: usize, v: (f32, f32)) -> Option<u32> {
        let m = &self.mobs[i];
        let (kind, great, a, size) = (m.kind, m.great, m.a, m.size);
        let f = figures::of(kind, great)?;
        self.cast(f, &art::mob(kind, great)[f.frame], &a, size, art::stuff(kind), v, true)
    }

    /// A doll of a picture, standing where its box is, on its way at `v`.
    #[allow(clippy::too_many_arguments)]
    fn cast(&mut self, f: &Figure, pic: &art::Pic, a: &Actor, scale: f32, m: Mat, v: (f32, f32), live: bool) -> Option<u32> {
        let (w, h) = ((pic.w as f32 * scale) as i32, (pic.h as f32 * scale) as i32);
        let gold = m == BRASS && self.p.owns(Relic::Midas);
        let (cuts, knots) = f.cut(pic, a.face, scale, &|x, y, light| (if gold { gilt(x, y, light) } else { cell(m, light) }, !gold && m != ICE));
        // Struck above the middle, they go over backwards; and whoever just
        // drops tips over their toes or their heels.
        let r = self.world.grid.rand();
        let tip = (4.6 + (r & 127) as f32 * 0.012) * if r & 128 == 0 { 1.0 } else { -1.0 };
        let (spin, vx) = if v.0.abs() < 40.0 { (tip, v.0 + tip * h as f32 * 0.4) } else { ((v.0 * 0.024).clamp(-7.0, 7.0), v.0) };
        let corner = ((a.mid().0 - w as f32 / 2.0).round(), (a.y + a.h as f32 - h as f32).round());
        self.world.add_doll(cuts, knots, &Fall { corner, v: Vector::new(vx, v.1), spin, hold: hold(m), live })
    }

    /// Clears away the doll of a foe that has something else in its place.
    pub(crate) fn clear_up(&mut self, m: &mut Mob) {
        if let Some(id) = m.limp.doll.take() {
            self.world.drop_doll(id);
        }
    }

    // -------------------------------------------------------------- the dead

    /// What is left of a foe that died: it drops as it stood, goes the way it
    /// was struck, and comes apart as hard as it was hit.
    pub(crate) fn lay_out(&mut self, m: &Mob) {
        let frozen = m.status.frozen > 0;
        let stuff = if frozen { ICE } else if self.p.owns(Relic::Midas) { BRASS } else { art::stuff(m.kind) };
        let struck = m.limp.struck.filter(|s| self.ticks.wrapping_sub(s.at) < LATELY);
        // How much more it got than it could take.
        let over = (-m.hp / m.max_hp).max(0.0);
        let burst = over > 1.6 && struck.is_some_and(|s| s.how != Blow::Blade || blunt(self.p.class));
        let figure = figures::of(m.kind, m.great).filter(|_| !frozen && !burst);
        if figure.is_none() || m.dust() {
            if let Some(id) = m.limp.doll {
                self.world.drop_doll(id);
            }
            if !m.dust() {
                self.remains(&art::mob(m.kind, m.great).swap_remove(0), stuff, m.a, m.a.face, m.size, m.a.vx, m.a.vy);
            }
            return;
        }
        let f = figure.unwrap();
        // The heavy hardly budge while they stand, but all of them drop.
        let blow = struck.map_or((0.0, 0.0), |s| s.v);
        let lift = if struck.is_some() { -35.0 } else { 0.0 };
        let v = (m.a.vx * 0.65 + blow.0 * 0.15, m.a.vy.min(120.0) * 0.6 + blow.1.min(0.0) * 0.15 + lift);
        let id = match m.limp.doll.filter(|id| self.world.trunk(*id).is_some()) {
            Some(id) => {
                let gold = |i: i32, c: u16| gilt(i, i / 7, c as u8 & 15);
                self.world.let_die(id, hold(stuff), if stuff == BRASS && self.p.owns(Relic::Midas) { Some(&gold) } else { None });
                id
            }
            None => {
                let Some(id) = self.cast(f, &art::mob(m.kind, m.great)[f.frame], &m.a, m.size, stuff, v, false) else { return };
                id
            }
        };
        self.drop_gear(m, v);
        if m.status.burn > 0 || m.a.hot > 0 {
            self.world.kindle(id);
        }
        self.rend(id, stuff, struck, over);
    }

    /// Pulls a corpse about as the blow that made it would. Dry bones come
    /// apart easily, and clockwork flies to pieces: whole, no blade could clear
    /// it away.
    fn rend(&mut self, id: u32, stuff: Mat, struck: Option<Struck>, over: f32) {
        let loose = match stuff {
            m if is_metal(m) => 1.0,
            BONE => 0.22,
            STONE | WOOD => 0.35,
            _ => 0.0,
        };
        let Some(s) = struck else { return self.world.rip(id, Vector::ZERO, loose) };
        let blunt = blunt(self.p.class);
        let tear = match s.how {
            Blow::Boom => 0.35 + 0.4 * over,
            Blow::Rubble => 0.12 + 0.4 * over,
            Blow::Blade if blunt => 0.1 + 0.5 * over,
            Blow::Blade => 0.3 * over,
            Blow::Spark => 0.0,
        };
        let kick = Vector::new(s.v.0, s.v.1) * 0.35;
        self.world.rip(id, kick, loose + tear);
        // An edge takes one limb clean off, now and then.
        let edge = match self.p.class {
            Class::Sword => 45,
            Class::Pick | Class::Mason => 30,
            Class::Dagger | Class::Spear => 25,
            _ => 8,
        };
        if s.how == Blow::Blade && !blunt && self.world.grid.rand() % 100 < edge {
            self.world.sever(id, kick);
        }
    }

    /// Whatever a foe had in its hands falls next to it.
    fn drop_gear(&mut self, m: &Mob, v: (f32, f32)) {
        let gear = |i: usize| art_foes::gear().into_iter().nth(i).unwrap();
        let k = m.reach();
        let (pic, scale) = match m.kind {
            Foe::Skeleton => (art::weapon(Class::Sword), k),
            Foe::Brute => (art::weapon(Class::Hammer), k),
            Foe::Warden => (art::weapon(Class::Hammer), 1.6),
            Foe::Archer => (gear(0), k),
            Foe::Guard => (gear(1), k),
            Foe::Shaman => (gear(2), k),
            Foe::Wight if m.great => (art::weapon(Class::Sword), k),
            Foe::Frost => (gear(3), k),
            Foe::King => (gear(4), 1.0),
            Foe::Reaver => (gear(6), 1.15),
            Foe::Gravecaller => (gear(7), 1.0),
            _ => return,
        };
        let metal = matches!(m.kind, Foe::Skeleton | Foe::Wight | Foe::Warden | Foe::Brute | Foe::King | Foe::Reaver);
        self.let_fall(&pic, &m.a, scale, if metal { IRON } else { WOOD }, v);
    }

    /// Something slips out of the hand of whoever stands at `a`.
    fn let_fall(&mut self, pic: &art::Pic, a: &Actor, scale: f32, m: Mat, v: (f32, f32)) {
        let (x, y) = a.mid();
        let hand = Actor::new(x + a.face * (a.w as f32 / 2.0 + 1.0), a.y + a.h as f32 * 0.8, pic.w, pic.h);
        let hand = Actor { face: a.face, y: hand.y.min(y + 6.0 - pic.h as f32 / 2.0), ..hand };
        self.cast(&figures::THING, pic, &hand, scale, m, (v.0 * 0.6 + a.face * 30.0, v.1 * 0.6 - 60.0), false);
    }

    // ------------------------------------------------------------- the player

    /// The player drops, and what they held with them.
    pub(crate) fn fall(&mut self) {
        let a = self.p.a;
        // Nobody stands there any more, or hangs on a chain.
        self.world.let_go();
        self.world.pawn_solid(false);
        let v = (a.vx.clamp(-260.0, 260.0), a.vy.clamp(-200.0, 200.0) - 30.0);
        let pic = art::player(self.p.class).swap_remove(0);
        self.laid = self.cast(&figures::PLAYER, &pic, &a, 1.0, FLESH, v, false);
        match self.laid {
            Some(id) if self.p.status.burn > 0 || a.hot > 0 => self.world.kindle(id),
            Some(_) => {}
            None => self.remains(&pic, FLESH, a, a.face, 1.0, v.0, v.1),
        }
        let m = if matches!(self.p.class, Class::Bow | Class::Staff) { WOOD } else { IRON };
        self.let_fall(&art::weapon(self.p.class), &a, 1.0, m, v);
    }

    /// The world goes on without the player, whose place is wherever their body
    /// gets to.
    pub(crate) fn mourn(&mut self) {
        let Some((at, _)) = self.laid.and_then(|id| self.world.trunk(id)) else { return };
        let a = &mut self.p.a;
        (a.x, a.y) = (at.x - a.w as f32 / 2.0, at.y - a.h as f32 / 2.0);
        let (x, y) = self.view.unwrap_or(a.mid());
        if self.world.ready_for(x, y) {
            self.world.focus(x, y);
        }
    }
}

/// Whether what a class strikes with breaks, and doesn't cut.
fn blunt(c: Class) -> bool {
    matches!(c, Class::Hammer | Class::Flail | Class::Staff)
}

/// A cell of someone turned to gold: some of it is the real thing.
pub(crate) fn gilt(x: i32, y: i32, light: u8) -> u16 {
    cell(if (x * 7 + y) % 9 == 0 { ORE } else { BRASS }, light)
}
