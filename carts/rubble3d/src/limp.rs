//! Who goes limp, and when: the dead, and whoever a blast, a hard blow or a long
//! fall knocks off their feet.
//!
//! A doll is the parts of a figure as bodies, joined by hinges that turn only so
//! far (`bodies.rs`). A foe that is only knocked down keeps its health and its
//! troubles: it goes along with the trunk of its doll, and gets up where that
//! comes to rest.

use crate::actor::*;
use crate::bodies::*;
use crate::figure::{self, Figure, Role};
use crate::foes::*;
use crate::foes::Kind;
use crate::maths::*;
use crate::run::*;
use crate::stuff::*;

/// How fast a blow must send a foe for it to lose its footing, and a fall.
const THROWN: f32 = 88.0;
const FELL: f32 = 105.0;
/// How many may lie knocked down at once, and how long each then stays up.
const DOWN: usize = 5;
const WARY: u32 = 300;
/// Ticks for which a foe lies at least, for which it must have lain still, and
/// after which it gets up even if it never does.
const LIES: u32 = 45;
const STILL: u32 = 18;
const LONG: u32 = 240;
/// Ticks that getting up takes.
pub const RISE: u32 = 18;
/// The jolt from which being thrown about hurts.
const BUMP: f32 = 85.0;
/// Limbs there can be at once. The oldest crumble to make room.
const LIMBS: usize = 64;

/// How a foe stands: on its feet, or with a doll to show for it.
#[derive(Clone, Copy, Default, Debug)]
pub struct Limp {
    /// The number of its doll, and the trunk of that, while it lies.
    pub doll: u32,
    trunk: u32,
    /// When it was last struck, how hard for what it can take, and with what.
    pub struck: u32,
    pub hard: f32,
    pub by: Option<Blow>,
    down: u32,
    still: u32,
    wary: u32,
    pub rise: u32,
    /// How fast it went when last seen: what differs from that is a push.
    v: V3,
}

impl Limp {
    pub fn lies(&self) -> bool {
        self.doll != 0
    }
    /// How far it still leans while it gets up.
    pub fn lean(&self) -> f32 {
        let k = self.rise as f32 / RISE as f32;
        1.4 * k * k
    }
}

impl Foe {
    /// Those a blow can knock off their feet: light, and with limbs.
    fn topples(&self) -> bool {
        let steady = self.kind.boss() || self.kind.thing() || self.great || self.kit().weight >= 2.5
            || matches!(self.kind, Kind::Bat | Kind::Slime | Kind::Glutton | Kind::Wisp | Kind::Burrower | Kind::Scarab | Kind::Crow | Kind::Skate | Kind::Link | Kind::Sentry | Kind::Mimic | Kind::Gazer);
        !steady && !self.hidden() && self.mode != Mode::Drift && self.frozen == 0 && self.hp > 0.0 && !matches!(self.state, State::Do(Move::Heap) | State::Wind(Move::Fuse))
    }
}

/// How far each part turns.
fn bend(r: Role) -> f32 {
    match r {
        Role::Head => 0.8,
        Role::ArmL | Role::ArmR => 2.2,
        Role::LegL | Role::LegR => 1.25,
        Role::WingL | Role::WingR => 1.6,
        Role::Cape => 0.9,
        Role::Held | Role::Shield => 0.5,
        Role::Trunk => 0.3,
    }
}

/// A part as a body, in cells as large as those of the world. What it holds may
/// be finer than that, and great ones coarser.
fn limb(part: &figure::Part, k: f32, dye: impl Fn(u32) -> (Mat, u32)) -> Option<Body> {
    let [nx, ny, nz] = part.size;
    let size = part.size.map(|n| ((n as f32 * k).round() as usize).max(1));
    let from = |v: usize, n: usize| (((v as f32 + 0.5) / k) as usize).min(n - 1);
    let (mut cells, mut ink) = (Vec::new(), Vec::new());
    for y in 0..size[1] {
        for z in 0..size[2] {
            for x in 0..size[0] {
                let c = part.vox[(from(y, ny) * nz + from(z, nz)) * nx + from(x, nx)];
                if c != 0 {
                    let (m, c) = dye(c);
                    cells.push(([x as i16, y as i16, z as i16], m));
                    ink.push(c);
                }
            }
        }
    }
    (cells.len() > 3).then(|| Body::inked(cells, &ink))
}

impl Run {
    /// Somebody becomes a doll. Says its number, and which body is the trunk.
    pub fn go_limp(&mut self, fig: &Figure, pose: &figure::Pose, v: V3, gilt: bool, live: bool) -> Option<(u32, u32)> {
        let list = &mut self.site.bodies;
        while list.list.iter().filter(|b| b.ink.is_some()).count() + fig.parts.len() > LIMBS {
            // The oldest of the dead make room.
            let Some(old) = list.list.iter().filter(|b| b.ink.is_some() && !b.live).max_by_key(|b| b.age) else { return None };
            let (id, doll) = (old.id, old.doll);
            list.list.retain(|b| b.id != id && (doll == 0 || b.doll != doll));
        }
        let doll = list.doll();
        let root = fig.parts.iter().position(|p| p.role == Role::Trunk).unwrap_or(0);
        let mut ids: Vec<Option<(u32, Role)>> = Vec::new();
        let mut made = Vec::new();
        for (part, (turn, at)) in fig.parts.iter().zip(fig.stand(pose)) {
            let k = part.scale * pose.size;
            let body = limb(part, k, |c| if gilt { (GILT, gild(c)) } else { (fig.mat, c) });
            // Where it is joined to the rest.
            let joint = at + turn.apply(part.pivot);
            let Some(mut b) = body else {
                ids.push(None);
                continue;
            };
            b.rot = M3([turn.0[0].unit(), turn.0[1].unit(), turn.0[2].unit()]);
            b.pos = at + b.rot.apply(b.com);
            b.vel = v + self.rng.ball() * 5.0;
            b.spin = self.rng.ball() * 2.0;
            (b.doll, b.live) = (doll, live);
            let id = self.site.bodies.add(b);
            ids.push(Some((id, part.role)));
            made.push((id, part.role, joint));
        }
        let trunk = ids.get(root).copied().flatten().or(made.first().map(|m| (m.0, m.1)))?.0;
        let arm = |r: Role| made.iter().find(|m| m.1 == r).map_or(trunk, |m| m.0);
        for &(id, role, joint) in &made {
            if id == trunk {
                continue;
            }
            let to = match role {
                Role::Held => arm(Role::ArmR),
                Role::Shield => arm(Role::ArmL),
                _ => trunk,
            };
            let list = &self.site.bodies;
            let (Some(a), Some(b)) = (list.get(to), list.get(id)) else { continue };
            let rest = if matches!(role, Role::Held | Role::Shield) { a.rot.transposed().then_first(&b.rot) } else { M3::ONE };
            let h = Hinge { a: Some(to), b: id, pa: a.inward(joint), pb: b.inward(joint), rest, bend: bend(role), worn: 0 };
            self.site.bodies.hinges.push(h);
        }
        Some((doll, trunk))
    }

    /// What is left of a foe that was killed. What it lay there as goes on.
    pub(crate) fn leave_doll(&mut self, i: usize, v: V3, gilt: bool) {
        let l = self.foes[i].limp;
        let doll = if l.lies() {
            for b in self.site.bodies.list.iter_mut().filter(|b| b.doll == l.doll) {
                b.live = false;
                b.age = 0;
                b.vel += v * 0.6;
            }
            self.foes[i].limp.doll = 0;
            l.doll
        } else {
            let (fig, pose) = (figure::foe(self.foes[i].kind), self.foes[i].pose());
            let Some((doll, trunk)) = self.go_limp(&fig, &pose, v, gilt, false) else { return };
            if let Some(b) = self.site.bodies.get_mut(trunk) {
                // It goes over, rather than straight down.
                b.spin += V3::UP.cross(v).at_most(3.0) * 1.2;
            }
            doll
        };
        // A hard enough end takes some of it off.
        let l = self.foes[i].limp;
        let torn = match l.by {
            Some(Blow::Boom) => 0.55,
            Some(Blow::Blade) if l.hard > 0.5 => 0.35,
            Some(Blow::Rubble) if l.hard > 0.6 => 0.3,
            _ if l.hard > 1.2 => 0.3,
            _ => 0.0,
        };
        let held: Vec<u32> = self.site.bodies.list.iter().filter(|b| b.doll == doll).map(|b| b.id).collect();
        let rng = &mut self.rng;
        let mut off = Vec::new();
        self.site.bodies.hinges.retain(|h| {
            // What was in hand is let go of.
            let of = held.contains(&h.b);
            let keep = !of || h.bend != 0.5 && !rng.chance(torn);
            if of && !keep {
                off.push(h.b);
            }
            keep
        });
        for id in off {
            let kick = self.rng.ball() * 26.0 + V3::UP * 24.0;
            if let Some(b) = self.site.bodies.get_mut(id) {
                b.vel += kick;
            }
        }
    }

    /// Knocks a foe off its feet.
    pub(crate) fn topple(&mut self, f: &mut Foe) {
        if f.limp.lies() || f.limp.wary > 0 || !f.topples() || self.downed >= DOWN {
            return;
        }
        let fig = figure::foe(f.kind);
        if fig.parts.len() < 3 {
            return;
        }
        if let Some((doll, trunk)) = self.go_limp(&fig, &f.pose(), f.a.v, false, true) {
            self.downed += 1;
            if let Some(b) = self.site.bodies.get_mut(trunk) {
                b.spin += V3::UP.cross(f.a.v).at_most(4.0);
            }
            if f.mode == Mode::Hang || f.mode == Mode::Fly {
                f.to(State::Dazed, 60);
            }
            f.limp = Limp { doll, trunk, v: f.a.v, ..f.limp };
            (f.limp.down, f.limp.still) = (0, 0);
        }
    }

    /// Whether a foe lies about, and can do nothing: called once a tick for each.
    pub(crate) fn sprawls(&mut self, f: &mut Foe) -> bool {
        f.limp.wary = f.limp.wary.saturating_sub(1);
        f.limp.rise = f.limp.rise.saturating_sub(1);
        if !f.limp.lies() {
            let since = self.tick.wrapping_sub(f.limp.struck);
            let lately = f.limp.struck > 0 && since < 40;
            let thrown = lately && f.a.v.len() > THROWN;
            let blown = lately && since < 3 && f.limp.by == Some(Blow::Boom) && f.limp.hard > 0.15;
            if thrown || blown || f.mode == Mode::Walk && f.a.v.y < -FELL {
                self.topple(f);
            }
        }
        if !f.limp.lies() {
            return false;
        }
        let push = f.a.v - f.limp.v;
        let Some(b) = self.site.bodies.get_mut(f.limp.trunk) else {
            f.limp.doll = 0;
            return false;
        };
        let (at, v) = (b.pos, b.vel);
        let jolt = (v - f.limp.v).len();
        if push.len2() > 1.0 {
            for b in self.site.bodies.list.iter_mut().filter(|b| b.doll == f.limp.doll) {
                b.vel += push * if b.id == f.limp.trunk { 1.0 } else { 0.8 };
                b.still = 0;
            }
        }
        let l = &mut f.limp;
        l.v = v + push;
        l.down += 1;
        l.still = if v.len() < 9.0 { l.still + 1 } else { 0 };
        f.a.v = l.v;
        f.a.ground = false;
        let (up, down, still) = (l.v.y, l.down, l.still);
        if jolt > BUMP && down > 2 {
            // Where it lands, it lands hard.
            let harm = (jolt - BUMP * 0.7) * 0.35 * brunt(self.strong);
            f.hp = (f.hp - harm).max(0.5);
        }
        // It is wherever the trunk lies.
        let near = Near::new(&self.site.w, &self.site.bodies.list, at, f.a.h + 8.0);
        let mut to = v3(at.x, at.y - f.a.h * 0.2, at.z);
        for k in 0..8 {
            if f.a.fits(&near, to) {
                f.a.p = to;
                break;
            }
            to.y = (at.y - f.a.h * 0.2).floor() + 0.01 + k as f32;
        }
        if f.a.p.y < -8.0 || down < LIES || (still < STILL || up.abs() > 20.0) && down < LONG {
            return true;
        }
        self.gets_on(f);
        true
    }

    /// It gets up again.
    pub(crate) fn gets_on(&mut self, f: &mut Foe) {
        let doll = f.limp.doll;
        self.site.bodies.list.retain(|b| b.doll != doll);
        f.limp = Limp { wary: WARY, rise: RISE, ..Limp::default() };
        f.a.v = V3::ZERO;
        f.to(State::Dazed, RISE);
        if matches!(f.mode, Mode::Hang) {
            f.go_by(Mode::Walk);
        }
        f.a.flies = f.mode != Mode::Walk;
    }

    /// Dolls of those who are no longer there to get up are left for dead.
    pub(crate) fn mind_dolls(&mut self) {
        self.downed = self.foes.iter().filter(|f| f.limp.lies()).count();
        let foes = &self.foes;
        for b in self.site.bodies.list.iter_mut().filter(|b| b.live) {
            b.live = foes.iter().any(|f| f.limp.doll == b.doll);
        }
    }
}
