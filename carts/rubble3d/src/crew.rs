//! What those do who don't simply walk up and hit: spiders on the ceiling,
//! wraiths in the walls, burrowers under the floor and all the rest. How a foe
//! decides and moves in general is in `foes.rs`.

use crate::cells::*;
use crate::figure::Pose;
use crate::foes::{Kind, *};
use crate::maths::*;
use crate::run::*;
use crate::shots::*;
use crate::stuff::*;
use crate::tricks::{freeze, Effect};

/// Ticks a hound runs before its spring is spent, and for which it winds it.
const SPRING: u32 = 330;
const WINDING: u32 = 120;
/// How low a sentry hangs from its chain, above the floor.
const HANGS: f32 = 34.0;
/// How far a coil's charge jumps.
const JUMPS: f32 = 40.0;

impl Foe {
    /// Whether it wakes, for those who don't go by what they see.
    pub(crate) fn wakes(&self, to: V3, sees: bool) -> Option<bool> {
        let far = to.len();
        match self.kind {
            // Looks like any other chest until somebody is next to it.
            Kind::Mimic => Some(far < 19.0),
            Kind::Burrower => Some(far < 85.0 && to.y.abs() < 50.0),
            Kind::Scarab => Some(far < 46.0 && to.y.abs() < 24.0),
            k if k.tame() || k == Kind::Wight => Some(false),
            Kind::Skate => Some(far < 85.0 && to.y.abs() < 40.0),
            Kind::Lurker => Some(sees && far < 95.0),
            Kind::Crow => Some(sees && far < 85.0),
            Kind::Spider => Some(sees && far < 150.0 && to.flat().len() < 80.0 || far < 20.0),
            Kind::Worm | Kind::Engine | Kind::Queen | Kind::Glutton => Some(far < 150.0 && to.y.abs() < 90.0 && (sees || self.kind == Kind::Worm)),
            _ => None,
        }
    }

    /// How much of it can be seen, of 255.
    pub fn faint(&self) -> u32 {
        match (self.kind, self.state) {
            (Kind::Stalker, State::Go) if self.flash == 0 => if self.awake { 44 } else { 90 },
            (Kind::Stalker, State::Wind(_)) => 150,
            (Kind::Wraith, State::Rest | State::Dazed) => 255,
            (Kind::Wraith, State::Go) => 110,
            (Kind::Wraith, _) => 190,
            _ => 255,
        }
    }

    /// Of a husk that should be dead: whether it only falls in a heap.
    pub(crate) fn gets_up(&mut self, harm: f32) -> bool {
        if self.kind != Kind::Husk || self.phase > self.if_great(1, 0) || self.burn + self.raw + self.frozen > 0 || harm > self.most * 0.5 {
            return false;
        }
        self.phase += 1;
        self.hp = self.most * 0.3;
        self.poison = 0;
        self.to(State::Do(Move::Heap), 170);
        true
    }

    pub(crate) fn pose_crew(&self, mut q: Pose, k: f32) -> Pose {
        let t = self.t as f32;
        let sway = (self.turn as f32 * 0.07 + self.id as f32).sin();
        match self.kind {
            Kind::Spider | Kind::Queen | Kind::Scarab => q.flap = (self.walk * 5.0).sin() * 0.25,
            Kind::Wraith => {
                q.at.y += sway;
                (q.right, q.left, q.wrist) = (0.9 + sway * 0.1, 0.9 - sway * 0.1, 0.0);
            }
            Kind::Gazer => (q.at.y, q.look) = (q.at.y + sway, 0.0),
            Kind::Mimic => {
                if !self.awake {
                    q.at.y -= 2.0;
                } else {
                    q.look = 0.45 + 0.25 * (t * 0.3).sin();
                }
            }
            Kind::Shaman | Kind::Gravecaller => (q.right, q.wrist) = (0.8, 0.8),
            Kind::Dervish => q.yaw += self.turn as f32 * if self.awake { 0.22 } else { 0.02 },
            Kind::Husk => (q.right, q.left) = (1.4, 1.3),
            Kind::Stalker | Kind::Reaver => (q.right, q.left, q.lean) = (0.5, 0.5, q.lean + 0.15),
            Kind::Glutton => {}
            _ => q.right = 0.3,
        }
        if self.mode == Mode::Hang && self.kind != Kind::Sentry {
            // Upside down.
            q.roll = std::f32::consts::PI;
            q.at.y += self.a.h;
        }
        match self.state {
            State::Wind(m) => {
                let e = (k * 1.6).min(1.0);
                match m {
                    Move::Flop | Move::Surge | Move::Leap | Move::Pounce => q.stretch = 1.0 - 0.35 * e,
                    Move::Gulp | Move::Spit if self.kind == Kind::Glutton => (q.stretch, q.look) = (1.0 + 0.2 * e, 0.8 * e),
                    Move::Hit if matches!(self.kind, Kind::Mimic | Kind::Hound) => (q.look, q.lean) = (1.0 * e, -0.2 * e),
                    Move::Ram | Move::Rush => (q.lean, q.look) = (0.3 * e, -0.3 * e),
                    Move::Slash(n) => (q.right, q.left, q.across) = (1.4 + 0.6 * e, if n % 2 == 0 { 2.0 * e } else { 0.6 }, -1.3 * e),
                    Move::Stab(_) => (q.right, q.wrist, q.lean) = (1.0 - 1.3 * e, 1.57, 0.2),
                    Move::Rear => q.lean = -0.4 * e,
                    Move::Jolt | Move::Spores => q.stretch = 1.0 + 0.12 * (t * 0.9).sin() * e,
                    _ => (q.right, q.left, q.lean) = (0.4 + 2.3 * e, 2.6 * e, -0.15 * e),
                }
            }
            State::Do(m) => match m {
                Move::Heap => {
                    // Down it went, and up it comes.
                    q.stretch = 0.32 + 0.68 * ((k - 0.7) / 0.3).max(0.0);
                    (q.right, q.left, q.look) = (0.0, 0.0, -0.8 * (1.0 - k));
                }
                Move::Hit if matches!(self.kind, Kind::Mimic | Kind::Hound | Kind::Spider | Kind::Queen) => (q.lean, q.look) = (0.3, 0.0),
                Move::Slash(_) => (q.right, q.left, q.across, q.lean) = (1.6, 1.2, -1.3 + 2.6 * k, 0.4),
                Move::Stab(_) => (q.right, q.wrist, q.lean) = (1.57, 1.57, 0.4),
                Move::Flop | Move::Leap | Move::Pounce => q.stretch = 1.15,
                Move::Ram | Move::Rush => q.lean = 0.35,
                Move::Beam | Move::Vent => {}
                _ => (q.right, q.left, q.lean) = (1.2, 1.2, 0.3),
            },
            State::Rest => q.lean += 0.25 * (1.0 - k),
            State::Dazed => (q.roll, q.look) = (q.roll + (t * 0.35).sin() * 0.15, -0.5),
            State::Go => {}
        }
        if self.kind == Kind::Link {
            let d = if self.at.len2() > 1.0 { self.at.unit() } else { V3::UP };
            (q.yaw, q.lean, q.size) = (d.yaw(), -d.y.clamp(-1.0, 1.0).asin(), 1.0 - 0.05 * self.tally as f32);
        }
        if self.kind == Kind::Worm {
            // It looks where it goes.
            let d = if self.a.v.len2() > 900.0 { self.a.v.unit() } else { V3::looking(self.yaw, 0.3) };
            (q.yaw, q.lean) = (d.yaw(), -d.y.asin());
        }
        q
    }
}

impl Run {
    /// How many times the harm a blow does for where it lands and when.
    pub(crate) fn plates(&self, i: usize, v: V3, by: Blow) -> f32 {
        let f = &self.foes[i];
        let mut k = if f.elite == Some(Elite::Armored) && by != Blow::Spark { 0.65 } else { 1.0 };
        if f.kind == Kind::Scarab && f.great && !matches!(f.state, State::Rest | State::Dazed) {
            k *= 0.5;
        }
        let spent = matches!(f.state, State::Rest | State::Dazed);
        k * match f.kind {
            Kind::Juggernaut if f.state == State::Dazed => 2.0,
            Kind::Juggernaut if by != Blow::Spark && f.ahead().dot(v.flat().unit()) < -0.3 => 0.3,
            Kind::Worm => self.through.unwrap_or(if spent { 1.0 } else { 0.35 }),
            Kind::Engine if f.state == State::Do(Move::Vent) => 1.5,
            Kind::Engine => 0.35,
            Kind::Queen if f.state == State::Dazed => 1.3,
            // Dried out by fire, and swollen in water.
            Kind::Glutton => if f.burn > 0 { 1.3 } else if f.a.wet > 0.3 { 0.7 } else { 1.0 },
            _ => 1.0,
        }
    }

    pub fn links(&self) -> u32 {
        self.foes.iter().filter(|f| f.kind == Kind::Link).count() as u32
    }

    /// What the marked ones leave where they go.
    pub(crate) fn leaves_marks(&mut self, f: &Foe) {
        if !f.awake || f.hidden() {
            return;
        }
        match f.elite {
            Some(Elite::Molten) if f.turn % 9 == 0 && f.mode == Mode::Walk => self.site.w.splash(f.a.p + V3::UP, 1.6, FIRE, 90),
            Some(Elite::Frosted) if f.turn % 6 == 0 && f.a.wet > 0.0 => freeze(&mut self.site.w, f.a.p + V3::UP * 2.0, 6.0),
            _ => {}
        }
    }

    /// What somebody leaves behind who died, besides bones.
    pub(crate) fn passing(&mut self, i: usize) {
        let f = &self.foes[i];
        let (kind, great, elite, p, most, state) = (f.kind, f.great, f.elite, f.a.mid(), f.most, f.state);
        let feet = f.a.p;
        let r = f.a.r;
        let again = |run: &mut Run, k: Kind, hp: f32| {
            for side in [-1.0, 1.0] {
                let way = V3::looking(run.yaw + 1.57, 0.0) * side;
                run.spawn(k, feet + V3::UP * 0.2 + way * (r * 0.4));
                let o = run.fresh.last_mut().unwrap();
                (o.hp, o.most, o.awake, o.raised) = (hp, hp, true, true);
                o.phase = (k == Kind::Husk) as u32;
                o.go_by(if k.flies() { o.mode } else { Mode::Walk });
                o.a.v = way * 50.0 + V3::UP * 40.0;
                o.to(State::Dazed, 24);
            }
        };
        if elite == Some(Elite::Splitting) {
            again(self, kind, most * 0.4);
        } else if great && kind == Kind::Slime {
            again(self, kind, most * 0.3);
        } else if great && kind == Kind::Sporeling {
            again(self, kind, kind.kit().hp * toughness(self.strong));
        }
        match elite {
            Some(Elite::Volatile) => self.omens.push(Omen { p, t: 32, what: Portent::Burst }),
            Some(Elite::Molten) => self.site.w.splash(p - V3::UP * 3.0, 3.0, LAVA, 150),
            Some(Elite::Frosted) => {
                self.site.w.splash(p, 4.0, SNOW, 120);
                freeze(&mut self.site.w, p, 9.0);
            }
            _ => {}
        }
        match kind {
            Kind::Sporeling => self.spores(p, if great { 30.0 } else { 20.0 }),
            Kind::Frost => self.site.w.splash(p, 3.5, SNOW, 120),
            Kind::Mimic => self.pay_out(p, if great { 40 } else { 18 }),
            Kind::Dervish => self.site.w.splash(p, 4.0, SAND, 150),
            Kind::Hound | Kind::Sentry | Kind::Coil => self.cue(Cue::Burst(p, 9.0, 0xFFE080)),
            Kind::Bomber if great && state != State::Do(Move::Fuse) => {
                for k in [-1.0, 1.0] {
                    self.site.boom(p + V3::looking(self.yaw + 1.57, 0.0) * (k * 12.0), 15.0, 22.0 * sting(self.strong), true, 50);
                }
            }
            Kind::Gravecaller => {
                for o in self.foes.iter_mut().filter(|o| o.raised && matches!(o.kind, Kind::Skeleton | Kind::Archer)) {
                    (o.hp, o.gone) = (0.0, true);
                }
            }
            Kind::Worm => {
                for k in 0..self.foes.len() {
                    if self.foes[k].kind == Kind::Link {
                        let q = self.foes[k].a.mid();
                        let (fig, pose) = (crate::figure::foe(Kind::Link), self.foes[k].pose());
                        self.foes[k].gone = true;
                        self.go_limp(&fig, &pose, V3::UP * 30.0, false, false);
                        self.site.w.splash(q, 2.5, BLOOD, 80);
                    }
                }
            }
            Kind::Queen => self.foes.iter_mut().filter(|o| o.kind == Kind::Egg).for_each(|o| o.gone = true),
            Kind::Glutton => self.site.w.splash(p, 9.0, ACID, 110),
            Kind::Engine => {
                self.site.boom(p, 24.0, 10.0, true, 10);
                self.site.boom(p + V3::UP * 14.0, 20.0, 10.0, true, 26);
            }
            _ => {}
        }
        if kind.boss() {
            self.omens.clear();
            self.shots.retain(|s| s.mine);
        }
    }

    /// Poison in the air, all round a place.
    pub(crate) fn spores(&mut self, p: V3, r: f32) {
        self.cue(Cue::Burst(p, r, 0xB8D848));
        if self.me.off(p) < r * 0.8 && self.site.w.sees(p, self.me.mid()) {
            self.ail_me(Effect::Poison, 100);
        }
        // They burn like anything.
        if (0..24).any(|_| self.site.w.get(cell(p + self.rng.ball() * r)) == FIRE) {
            self.site.w.splash(p, r * 0.4, FIRE, 80);
        }
    }

    /// Lumps of the ceiling on whoever is hunted.
    pub(crate) fn bring_down(&mut self, n: u32) {
        let at = self.prey().0;
        for k in 0..n {
            let o = if k == 0 { V3::ZERO } else { self.rng.ball().flat() * 40.0 };
            self.omens.push(Omen { p: at + o, t: 36 + k * 11, what: Portent::Fall });
        }
    }

    /// The ground jumps, further and further along a line.
    pub(crate) fn ripple(&mut self, from: V3, way: V3, n: u32) {
        for k in 0..n {
            let p = from + way * (18.0 + 15.0 * k as f32) + V3::UP * 6.0;
            let Some(h) = self.site.w.cast(p, -V3::UP, 24.0) else { break };
            self.omens.push(Omen { p: p + V3::UP * (0.3 - h.t), t: 14 + 9 * k, what: Portent::Jolt });
        }
    }

    fn winds(&mut self, f: &mut Foe, m: Move, t: u32) {
        f.to(State::Wind(m), t);
        f.at = self.prey().1;
        self.cue(Cue::Wind(f.a.mid(), f.kind));
    }

    /// What only lies there: a piece of the worm, or an egg.
    pub(crate) fn lies(&mut self, f: &mut Foe) -> bool {
        if f.kind == Kind::Link {
            // As far behind the head as it is down the line.
            let Some(&(p, d)) = self.trail.get((f.tally as usize + 1) * 9) else { return false };
            f.a.v = d;
            f.a.p = p;
            f.yaw = d.yaw();
            f.at = d;
            let under = p.y + f.a.h < f.home.y + 1.0;
            f.go_by(if under { Mode::Under } else { Mode::Drift });
            if !under && d.len() > 40.0 && self.me.off(f.a.mid()) < f.a.r && self.hurt(self.grade(f.kind.kit().dmg), Some(f.a.mid()), "THE WORM") {
                self.me.v += d.flat().unit() * 40.0 + V3::UP * 40.0;
            }
            return false;
        }
        f.stretch = 1.0 + 0.06 * (f.t as f32 * 0.02 * (1.0 + f.t as f32 * 0.01)).sin();
        let near = crate::actor::Near::new(&self.site.w, &self.site.bodies.list, f.a.mid(), 12.0);
        f.a.go(&near, self.falls(), crate::site::DT);
        if f.t > 300 {
            f.gone = true;
            self.site.w.splash(f.a.mid(), 2.5, ACID, 60);
            let p = f.a.p;
            for k in 0..2 {
                self.spawn(Kind::Spider, p + v3(k as f32 * 4.0 - 2.0, 0.3, 0.0));
                let s = self.fresh.last_mut().unwrap();
                s.go_by(Mode::Walk);
                (s.awake, s.raised) = (true, true);
                (s.hp, s.most) = (s.hp * 0.5, s.most * 0.5);
            }
            self.cue(Cue::Wake(p, Kind::Spider));
        }
        false
    }

    /// A husk in its heap.
    pub(crate) fn heaps(&mut self, f: &mut Foe) {
        f.a.v = v3(0.0, f.a.v.y, 0.0);
        if f.burn > 0 {
            f.hp = 0.5;
            f.burn = f.burn.max(40);
        }
        if f.t >= f.lasts {
            f.hp = f.most * 0.5;
            f.to(State::Rest, 20);
            self.cue(Cue::Wake(f.a.mid(), f.kind));
        }
    }

    /// Where those want to go who don't walk like the others.
    pub(crate) fn crew_goes(&mut self, f: &mut Foe, to: V3, far: f32, sees: bool) -> Option<(V3, f32)> {
        let flat = to.flat();
        let l = flat.len();
        match (f.kind, f.mode) {
            (Kind::Engine, _) => Some((V3::ZERO, to.yaw())),
            (Kind::Worm, _) => Some((v3(flat.x, (f.home.y - 18.0 - f.a.p.y) * 4.0, flat.z) * (1.0 / l.max(30.0)), to.yaw())),
            (Kind::Queen, Mode::Hang) => Some((flat.unit() * (l / 20.0).min(1.0) * 1.4, to.yaw())),
            (Kind::Glutton, _) => Some((V3::ZERO, to.yaw())),
            (Kind::Sentry, Mode::Hang) => {
                // On a chain from the ceiling, as low as it can be hit.
                let low = self.site.w.cast(f.a.p, -V3::UP, 200.0).map_or(0.0, |h| h.t);
                f.home.y = self.site.w.cast(f.a.p + V3::UP * f.a.h, V3::UP, 200.0).map_or(f.a.p.y, |h| f.a.p.y + f.a.h + h.t);
                let by = ((low - HANGS) * 0.08).clamp(-1.0, 1.0);
                if f.hp < f.most * 0.6 || f.shock > 20 || f.home.y - f.a.p.y > 190.0 {
                    f.go_by(Mode::Walk);
                    self.cue(Cue::Clang(f.a.mid()));
                }
                f.a.p.y -= by * 0.6;
                Some((V3::ZERO, to.yaw()))
            }
            (Kind::Spider, Mode::Hang) => {
                let w = if sees || l < 90.0 { flat.unit() * (l / 12.0).min(1.0) * 1.3 } else { V3::ZERO };
                Some((w, to.yaw()))
            }
            (Kind::Wraith, _) => {
                let side = flat.unit().cross(V3::UP) * ((f.turn as f32 * 0.013 + f.id as f32).sin() * 0.7);
                let up = V3::UP * ((self.prey().0.y + 2.0 - f.a.p.y) * 0.05).clamp(-1.0, 1.0);
                Some(((flat.unit() * ((l - 34.0) * 0.05).clamp(-1.0, 1.0) + side + up).at_most(1.0), to.yaw()))
            }
            (Kind::Gazer, _) => {
                let side = flat.unit().cross(V3::UP) * ((f.turn as f32 * 0.008 + f.id as f32).sin() * 0.8);
                let up = V3::UP * ((self.prey().0.y + 26.0 - f.a.p.y) * 0.05).clamp(-1.0, 1.0);
                let mut w = (flat.unit() * ((l - 68.0) * 0.04).clamp(-1.0, 1.0) + side + up).at_most(1.0);
                if !sees {
                    w = self.nav.next(f.a.p - V3::UP * 10.0).map_or(V3::ZERO, |(p, _)| (p + V3::UP * 16.0 - f.a.p).at_most(1.0));
                }
                Some((w, to.yaw()))
            }
            (Kind::Burrower | Kind::Scarab, Mode::Under) => {
                let deep = self.prey().0.y - f.a.h - 4.0;
                let w = v3(flat.x, 0.0, flat.z).unit() * (l / 8.0).min(1.0) * 1.25 + V3::UP * ((deep - f.a.p.y) * 0.1).clamp(-1.0, 1.0);
                if f.turn % 10 == 0 && l < 90.0 {
                    // One sees where it is by what jumps above it.
                    let top = v3(f.a.p.x, self.prey().0.y + 3.0, f.a.p.z);
                    if let Some(h) = self.site.w.cast(top, -V3::UP, 12.0) {
                        self.cue(Cue::Burst(top + V3::UP * (0.6 - h.t), 3.0, 0x8A7A60));
                    }
                }
                Some((w, to.yaw()))
            }
            (Kind::Dervish, _) if f.a.wet < 0.3 && sees && far < 34.0 => {
                // Round and round.
                let side = flat.unit().cross(V3::UP) * if f.id % 2 == 0 { 0.8 } else { -0.8 };
                Some((side + flat.unit() * ((l - 24.0) * 0.05).clamp(-0.6, 0.6), to.yaw()))
            }
            (Kind::Hound, _) if f.tally > (SPRING as f32 * f.if_great(1.7, 1.0)) as u32 => Some((V3::ZERO, f.yaw)),
            _ => None,
        }
    }

    /// Whether one of them does something now.
    pub(crate) fn crew_decides(&mut self, f: &mut Foe, to: V3, far: f32, off: f32, close: bool, sees: bool) {
        let kit = f.kit();
        let rng = self.rng.f();
        let (feet, _) = self.prey();
        let flat = to.flat().len();
        let near = close && off < kit.reach * 0.75;
        match f.kind {
            Kind::Spider if f.mode == Mode::Hang => {
                if flat < 9.0 && f.since > 40 && sees {
                    f.go_by(Mode::Fly);
                    self.winds(f, Move::Drop, 16);
                } else if sees && f.wait == 0 {
                    f.wait = 130 + (rng * 80.0) as u32;
                    self.winds(f, Move::Web, 30);
                }
            }
            Kind::Spider => {
                if near {
                    self.winds(f, Move::Hit, kit.wind);
                } else if sees && close && far > 20.0 && far < 46.0 && f.wait == 0 && f.a.ground {
                    f.wait = 110 + (rng * 60.0) as u32;
                    self.winds(f, Move::Leap, 18);
                } else if sees && far > 40.0 && far < 120.0 && f.wait == 0 {
                    f.wait = 150 + (rng * 80.0) as u32;
                    self.winds(f, Move::Web, 26);
                } else if f.since > 520 && rng < 0.02 && !f.raised {
                    // Back up to where it came from.
                    if self.site.w.cast(f.a.p + V3::UP * f.a.h, V3::UP, 150.0).is_some() {
                        f.go_by(Mode::Hang);
                    }
                }
            }
            Kind::Wraith => {
                if far < 58.0 && f.wait == 0 {
                    f.wait = 120 + (rng * 60.0) as u32;
                    self.winds(f, Move::Dash, kit.wind);
                }
            }
            Kind::Burrower | Kind::Scarab if f.mode == Mode::Under => {
                let small = f.kind == Kind::Scarab;
                if flat < if small { 26.0 } else { 7.0 } && f.since > 40 && self.me.ground {
                    f.at = v3(if small { f.a.p.x } else { feet.x }, feet.y, if small { f.a.p.z } else { feet.z });
                    f.to(State::Wind(Move::Erupt), if small { 10 + f.id % 20 } else { 32 });
                    self.cue(Cue::Wind(f.at, f.kind));
                }
            }
            Kind::Burrower => {
                if near {
                    self.winds(f, Move::Hit, kit.wind);
                } else if f.since > 150 && f.a.ground && rng < 0.03 {
                    self.cue(Cue::Tear(f.a.p));
                    f.go_by(Mode::Under);
                }
            }
            Kind::Mimic | Kind::Husk | Kind::Scarab => {
                if near {
                    self.winds(f, Move::Hit, kit.wind);
                }
            }
            Kind::Shaman => {
                if sees && far < kit.reach && f.wait == 0 {
                    f.wait = 130 + (rng * 50.0) as u32;
                    // `tally` is set by whoever is hurt nearby.
                    let m = if self.hurting.iter().any(|&(p, id)| id != f.id && (p - f.a.p).len() < 95.0) { Move::Heal } else { Move::Orb };
                    self.winds(f, m, if m == Move::Heal { 44 } else { kit.wind });
                }
            }
            Kind::Frost => {
                if sees && far < f.if_great(32.0, 25.0) && f.wait < 60 {
                    f.wait = 110;
                    self.winds(f, Move::Nova, 36);
                } else if sees && far < kit.reach && f.wait == 0 {
                    f.wait = 120 + (rng * 50.0) as u32;
                    self.winds(f, Move::Shards, kit.wind);
                }
            }
            Kind::Sporeling => {
                if sees && far < f.if_great(32.0, 23.0) {
                    self.winds(f, Move::Spores, kit.wind);
                }
            }
            Kind::Sentry => {
                if sees && far < kit.reach && f.wait == 0 {
                    f.wait = 110 + (rng * 50.0) as u32;
                    self.winds(f, Move::Darts, kit.wind);
                }
            }
            Kind::Hound => {
                f.tally += 1;
                let spring = (SPRING as f32 * f.if_great(1.7, 1.0)) as u32;
                if f.shock > 130 {
                    // It runs away with itself.
                    f.hp = 0.0;
                    f.gone = true;
                    self.site.boom(f.a.mid(), 14.0, 20.0, true, 1);
                    self.cue(Cue::Slain(f.a.mid(), f.kind));
                } else if f.tally > spring {
                    if f.tally % 14 == 0 {
                        self.cue(Cue::Swap);
                    }
                    if f.tally > spring + WINDING {
                        f.tally = 0;
                    }
                } else if near {
                    self.winds(f, Move::Hit, 20);
                } else if close && far > 22.0 && far < 85.0 && f.wait == 0 && f.a.ground {
                    f.wait = 120 + (rng * 50.0) as u32;
                    self.winds(f, Move::Ram, kit.wind);
                }
            }
            Kind::Coil => {
                if sees && off < kit.reach * 0.7 {
                    self.winds(f, Move::Jolt, kit.wind);
                }
            }
            Kind::Dervish => {
                if f.a.wet > 0.3 {
                    if near {
                        self.winds(f, Move::Hit, 30);
                    }
                } else if sees && f.wait == 0 && far < 110.0 {
                    f.wait = 100 + (rng * 50.0) as u32;
                    self.winds(f, if far < 44.0 { Move::Gust } else { Move::Clods }, kit.wind);
                }
            }
            Kind::Reaver => {
                if near {
                    self.winds(f, Move::Slash(2), kit.wind);
                } else if close && far > 36.0 && far < 90.0 && f.wait == 0 && f.a.ground {
                    f.wait = 190;
                    self.winds(f, Move::Pounce, 30);
                }
            }
            Kind::Gazer => {
                if sees && far < kit.reach && f.wait == 0 {
                    f.wait = 170;
                    self.winds(f, Move::Beam, kit.wind);
                }
            }
            Kind::Gravecaller => {
                if sees && far < 24.0 && f.wait < 100 {
                    // Not there any more.
                    let a = self.rng.between(0.0, 6.28);
                    let p = feet + v3(a.cos(), 0.0, a.sin()) * 66.0 + V3::UP * 2.0;
                    if self.site.w.free(p - v3(4.0, 0.0, 4.0), p + v3(4.0, 17.0, 4.0)) && self.site.w.cast(p, -V3::UP, 8.0).is_some() {
                        self.cue(Cue::Fizz(f.a.mid()));
                        f.a.p = p;
                        f.wait = 110;
                        self.cue(Cue::Fizz(p + V3::UP * 8.0));
                    }
                } else if sees && f.wait == 0 && far < kit.reach {
                    f.wait = 200;
                    let raised = self.places_raised;
                    self.winds(f, if raised < 4 { Move::Raise } else { Move::Tremor }, if raised < 4 { 48 } else { 34 });
                }
            }
            Kind::Juggernaut => {
                if near {
                    self.winds(f, Move::Stomp, kit.wind);
                } else if sees && far > 40.0 && far < 150.0 && f.wait == 0 && to.y.abs() < 20.0 {
                    f.wait = 260;
                    self.winds(f, Move::Rush, 48);
                }
            }
            Kind::Stalker => {
                if near {
                    self.winds(f, Move::Stab(1), kit.wind);
                }
            }
            Kind::Glutton | Kind::Queen | Kind::Worm | Kind::Engine => self.lords_decide(f, to, far, off, sees),
            _ => {}
        }
    }

    /// The moment it lands or flies off.
    pub(crate) fn crew_does(&mut self, f: &mut Foe, m: Move, harm: f32) {
        let kit = f.kit();
        let (feet, me) = self.prey();
        let ahead = f.ahead();
        match m {
            Move::Drop => {
                f.a.v = V3::UP * -30.0;
                f.to(State::Do(Move::Drop), 200);
            }
            Move::Leap => {
                f.a.v = lob(f.a.p, f.at - V3::UP * 5.0, 95.0, 1.0);
                f.a.ground = false;
                f.to(State::Do(Move::Leap), 70);
            }
            Move::Web => {
                f.to(State::Rest, 24);
                let from = f.a.mid() + (me - f.a.mid()).unit() * (f.a.r + 1.0);
                let v = (me + self.me.v.flat() * 0.15 - from).unit() * 118.0;
                for k in f.if_great(-1..=1, 0..=0) {
                    self.shoot(from, turn(v, k as f32 * 0.2), Shell::Web, harm * 0.35, false);
                }
            }
            Move::Dash => {
                f.a.v = (f.at - f.a.mid()).unit() * 150.0;
                f.to(State::Do(Move::Dash), 34);
                self.cue(Cue::Dash);
            }
            Move::Erupt => {
                let small = f.kind == Kind::Scarab;
                let top = f.at + V3::UP * 9.0;
                let y = self.site.w.cast(top, -V3::UP, 40.0).map_or(f.at.y, |h| top.y - h.t);
                f.a.p = v3(f.at.x, y + 0.2, f.at.z);
                f.go_by(Mode::Walk);
                self.cue(Cue::Tear(f.a.p));
                if !small {
                    self.site.dig(f.a.p - V3::UP * 2.0, f.if_great(8.0, 5.0), 3);
                    self.site.shove(f.a.p, 12.0, V3::UP * 80.0, false);
                    self.cue(Cue::Slam(f.a.p));
                    if self.me.off(f.a.p) < f.if_great(12.0, 8.0) && self.maul(f, harm * 1.2) {
                        self.me.v.y = 82.0;
                        self.me.ground = false;
                    }
                }
                f.a.v = V3::UP * if small { 34.0 } else { 62.0 };
                f.to(State::Rest, if small { 14 } else { 30 });
            }
            Move::Heal => {
                f.to(State::Rest, 30);
                self.cue(Cue::Burst(f.a.mid(), 26.0, 0x60F090));
                self.mends.push((f.a.p, f.id, f.if_great(0.45, 0.3)));
            }
            Move::Orb => {
                f.to(State::Rest, 26);
                let from = f.head() + ahead * 5.0;
                for k in f.if_great(-1..=1, 0..=0).step_by(f.if_great(2, 1)) {
                    self.shoot(from, turn((me - from).unit() * 58.0, k as f32 * 0.5), Shell::Orb, harm, false);
                }
            }
            Move::Shards => {
                f.to(State::Rest, 26);
                let from = f.head() + ahead * 5.0;
                for k in f.if_great(-2..=2, -1..=1) {
                    self.shoot(from, turn((me - from).unit() * 135.0, k as f32 * 0.16), Shell::Shard, harm * 0.8, false);
                }
            }
            Move::Nova => {
                f.to(State::Rest, 40);
                let r = f.if_great(38.0, 28.0);
                self.cue(Cue::Burst(f.a.mid(), r, 0xB0E8FF));
                self.cue(Cue::Fizz(f.a.mid()));
                freeze(&mut self.site.w, f.a.p, r * 0.6);
                if self.me.off(f.a.mid()) < r && self.site.w.sees(f.head(), self.me.mid()) && self.maul(f, harm) {
                    self.ail_me(Effect::Chill, 170);
                }
            }
            Move::Spores => {
                f.to(State::Rest, 46);
                let r = f.if_great(34.0, 24.0);
                self.spores(f.a.mid() + V3::UP * 4.0, r);
                if self.me.off(f.a.mid()) < r * 0.8 {
                    self.maul(f, harm);
                }
            }
            Move::Darts => {
                f.to(State::Rest, 20);
                let from = f.a.mid() + (me - f.a.mid()).unit() * (f.a.r + 2.0);
                let n = f.if_great(2, 1);
                for k in -n..=n {
                    self.shoot(from, turn((me - from).unit() * 165.0, k as f32 * 0.1), Shell::Dart, harm, false);
                }
            }
            Move::Ram => {
                f.at = (f.at - f.a.mid()).flat().unit();
                f.to(State::Do(Move::Ram), 46);
                self.cue(Cue::Dash);
            }
            Move::Jolt => {
                f.to(State::Rest, 50);
                let r = if f.great { JUMPS * 1.4 } else { JUMPS };
                let from = f.head() + V3::UP * 2.0;
                self.cue(Cue::Burst(from, 8.0, 0x90D0FF));
                for _ in 0..5 {
                    let d = self.rng.ball().unit();
                    let t = self.site.w.cast(from, d, r * 0.8).map_or(r * 0.6, |h| h.t);
                    self.cue(Cue::Arc(from, from + d * t));
                }
                // Through water it goes any distance.
                let wet = self.me.wet > 0.05 && f.a.wet > 0.0 && self.me.liquid == WATER;
                if (self.me.off(from) < r && self.site.w.sees(from, self.me.mid()) || wet) && self.maul(f, harm) {
                    self.cue(Cue::Arc(from, self.me.mid()));
                    self.arm.chill = self.arm.chill.max(40);
                }
            }
            Move::Gust => {
                f.to(State::Rest, 30);
                let to = (me - f.a.mid()).flat().unit();
                let there = (me - f.a.mid()).len() < f.if_great(66.0, 48.0) && self.site.w.sees(f.head(), self.me.mid());
                for k in 0..4 {
                    let p = f.a.mid() + to * (8.0 + 9.0 * k as f32);
                    self.site.w.splash(p, 2.6, SAND, 34);
                    self.cue(Cue::Burst(p, 5.0 + 2.0 * k as f32, 0xD8B878));
                }
                self.site.shove(f.a.mid() + to * 20.0, 24.0, to * 90.0, false);
                if there {
                    self.me.v += to * 90.0 + V3::UP * 25.0;
                    self.maul(f, harm * 0.7);
                }
            }
            Move::Clods => {
                f.to(State::Rest, 30);
                let from = f.head() + V3::UP * 5.0;
                for k in f.if_great(-2..=2, -1..=1) {
                    let v = lob(from, me + self.me.v.flat() * 0.4, 110.0, 0.8);
                    self.shoot(from, turn(v, k as f32 * 0.18), Shell::Clod, harm * 0.8, false);
                }
            }
            Move::Slash(n) => {
                f.to(State::Do(Move::Slash(n)), 9);
                f.a.v += ahead * 48.0;
                self.cue(Cue::Swing(crate::arms::Class::Sword));
                self.site.slice(f.a.mid(), ahead, V3::UP, kit.reach + 2.0, 2);
                let k = if n == 0 { 1.5 } else { 1.0 };
                self.reaches(f, kit.reach, 1.0, harm * k, kit.by);
            }
            Move::Pounce if f.kind == Kind::Reaver => {
                f.a.v = lob(f.a.p, feet, 105.0, 1.0);
                f.a.ground = false;
                f.to(State::Do(Move::Pounce), 120);
            }
            Move::Beam => {
                f.at = (f.at - f.a.mid()).unit();
                f.to(State::Do(Move::Beam), 46);
                self.cue(Cue::Roar(f.a.mid(), f.kind));
            }
            Move::Tremor => {
                f.to(State::Rest, 36);
                let to = (feet - f.a.p).flat();
                let n = (to.len() / 15.0) as u32 + 2;
                for k in [-0.35, 0.0, 0.35] {
                    self.ripple(f.a.p, turn(to.unit(), k), n.min(9));
                }
            }
            Move::Stomp => {
                f.to(State::Rest, 44);
                let p = f.a.p + ahead * 8.0;
                self.cue(Cue::Slam(p));
                self.shake += 2.5;
                self.site.dig(p, 8.0, 3);
                self.site.knock(p, 26.0);
                self.site.shove(p, 28.0, V3::UP * 60.0, false);
                if self.me.ground && (self.me.p - p).len() < 27.0 && self.maul(f, harm) {
                    self.me.v.y = 62.0;
                }
            }
            Move::Rush => {
                f.at = (f.at - f.a.mid()).flat().unit();
                f.tally = 0;
                f.to(State::Do(Move::Rush), 100);
                self.cue(Cue::Roar(f.a.mid(), f.kind));
            }
            Move::Stab(n) => {
                f.to(State::Do(Move::Stab(n)), 8);
                f.a.v += ahead * 40.0;
                self.cue(Cue::Swing(crate::arms::Class::Spear));
                self.reaches(f, kit.reach, 0.8, harm, kit.by);
                if f.hit {
                    self.ail_me(Effect::Bleed, 90);
                }
            }
            _ => self.lords_do(f, m, harm),
        }
    }

    /// While it goes on.
    pub(crate) fn crew_doing(&mut self, f: &mut Foe, m: Move, harm: f32, wish: &mut V3) {
        match m {
            Move::Drop => {
                f.a.v = v3(f.a.v.x * 0.9, (f.a.v.y - 2.0).max(-88.0), f.a.v.z * 0.9);
                if !f.hit && self.me.off(f.a.mid()) < f.a.r + 1.0 && self.maul(f, harm * 1.3) {
                    f.hit = true;
                    self.ail_me(Effect::Poison, f.if_great(200, 100));
                }
                let floor = self.site.w.solid(f.a.p - V3::UP * 1.5);
                if floor || f.t >= f.lasts || f.a.landed > 0.0 {
                    f.go_by(Mode::Walk);
                    f.to(State::Rest, 26);
                }
            }
            Move::Leap => {
                if !f.hit && self.me.off(f.a.mid()) < f.a.r + 1.5 && self.maul(f, harm) {
                    f.hit = true;
                    self.ail_me(Effect::Poison, f.if_great(200, 100));
                    f.a.v = f.a.v * -0.4 + V3::UP * 20.0;
                }
                if f.a.ground && f.t > 4 || f.t >= f.lasts {
                    f.to(State::Rest, 24);
                }
            }
            Move::Dash => {
                if !f.hit && self.me.off(f.a.mid()) < f.a.r + 2.0 && self.maul(f, harm) {
                    f.hit = true;
                    self.ail_me(Effect::Chill, 70);
                    if f.great {
                        // It takes you along.
                        self.me.v += f.a.v * 0.8;
                    }
                }
                f.a.v = f.a.v * 0.985;
                if f.t >= f.lasts {
                    // Spent, and as solid as anybody for a while.
                    let inside = self.site.w.solid(f.a.mid());
                    f.a.v = if inside { -f.a.v * 0.6 } else { f.a.v * 0.2 };
                    if inside && f.t < f.lasts + 40 {
                        return;
                    }
                    f.a.v = V3::ZERO;
                    f.to(State::Rest, 78);
                }
            }
            Move::Ram => {
                *wish = f.at * 2.4;
                f.yaw = f.at.yaw();
                let p = f.a.mid() + f.at * (f.a.r + 1.0);
                if !f.hit && self.me.off(p) < 4.0 && self.maul(f, harm) {
                    f.hit = true;
                    self.me.v += f.at * 70.0 + V3::UP * 30.0;
                }
                if f.a.bumped.is_some() && f.t > 5 {
                    self.site.knock(p, 7.0);
                    self.site.shove(p, 9.0, f.at * 80.0, false);
                    self.cue(Cue::Clang(p));
                    f.to(State::Dazed, 60);
                } else if f.t >= f.lasts {
                    f.to(State::Rest, 22);
                }
            }
            Move::Slash(n) => {
                if f.t >= f.lasts {
                    if n > 0 {
                        self.winds(f, Move::Slash(n - 1), if n == 1 { 24 } else { 15 });
                    } else {
                        f.to(State::Rest, 46);
                    }
                }
            }
            Move::Pounce if f.kind == Kind::Reaver => {
                if f.a.ground && f.t > 4 || f.t >= f.lasts {
                    self.cue(Cue::Slam(f.a.p));
                    self.site.dig(f.a.p, 5.0, 2);
                    if self.me.off(f.a.p) < 13.0 && self.maul(f, harm) {
                        self.me.v.y = 50.0;
                    }
                    let way = f.ahead();
                    for a in [0.0, 2.1, -2.1] {
                        self.ripple(f.a.p, turn(way, a), 3);
                    }
                    f.to(State::Rest, 40);
                }
            }
            Move::Beam => {
                // It turns after you, slower than you run.
                let from = f.a.mid();
                let want = (self.prey().1 - from).unit();
                f.at = f.at.mix(want, 0.022).unit();
                f.yaw = f.at.yaw();
                let hit = self.site.w.cast(from + f.at * f.a.r, f.at, 170.0).map_or(170.0, |h| h.t);
                if f.t % 5 == 0 && hit < 169.0 {
                    let p = from + f.at * (f.a.r + hit);
                    self.site.dig(p, 4.0, 3);
                    self.site.w.splash(p, 2.0, FIRE, 60);
                }
                if !f.hit && self.me.ray(from, f.at, 1.5).is_some_and(|t| t < hit + f.a.r) && self.maul(f, harm) {
                    f.hit = true;
                    self.ail_me(Effect::Burn, 60);
                }
                if f.t >= f.lasts {
                    f.to(State::Rest, 80);
                }
            }
            Move::Rush => {
                *wish = f.at * 4.4;
                f.yaw = f.at.yaw();
                let p = f.a.p + V3::UP * 11.0 + f.at * (f.a.r + 2.0);
                if !f.hit && self.me.off(p) < 8.0 && self.maul(f, harm * 1.4) {
                    f.hit = true;
                    self.me.v += f.at * 100.0 + V3::UP * 45.0;
                }
                if f.t % 4 == 0 {
                    self.site.shove(p, 14.0, f.at * 120.0, false);
                    self.site.knock(p, 12.0);
                }
                if f.a.bumped.is_some() && f.t > 6 && f.t % 4 == 0 {
                    // Through it, and the next, up to five.
                    f.tally += 1;
                    self.site.dig(p, 13.0, 3);
                    self.site.dig(p + V3::UP * 8.0, 12.0, 3);
                    self.shake += 2.0;
                    self.cue(Cue::Slam(p));
                }
                if f.tally >= 5 || f.t >= f.lasts {
                    f.to(State::Dazed, if f.tally > 0 { 120 } else { 40 });
                }
            }
            Move::Stab(n) => {
                if f.t >= f.lasts {
                    if n > 0 {
                        self.winds(f, Move::Stab(n - 1), 14);
                    } else {
                        f.to(State::Rest, 40);
                    }
                }
            }
            Move::Heap => {}
            _ => self.lords_go_on(f, m, harm, wish),
        }
    }
}
