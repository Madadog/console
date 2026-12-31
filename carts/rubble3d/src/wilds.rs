//! Who lives in the open country: wolves, boars and crows, what lies in the bog
//! and under the dunes, trolls, wights in their mounds, and the game that runs
//! from all of them. `lands.rs` puts them there; here is what they do.

use crate::atlas::*;
use crate::bodies::Body;
use crate::cells::*;
use crate::figure::Pose;
use crate::foes::{Kind, *};
use crate::gen::{stand, Ground};
use crate::maths::*;
use crate::run::*;
use crate::shots::*;
use crate::site::*;
use crate::stalls::Loot;
use crate::stuff::*;
use crate::tricks::Effect;

/// How far from the player a pack keeps while it waits for its turn.
const RING: f32 = 40.0;
/// How near to a fire a wolf goes, and for how long it minds one.
const SCORCH: f32 = 34.0;
const MINDS: u32 = 50;
/// How far a lurker's tongue reaches, and how fast.
pub const TONGUE: f32 = 72.0;
const FLICK: f32 = 4.5;
/// How wide and deep the pool is that it lies in.
pub const POOL: (i32, i32) = (14, 10);
/// The most coins a crow gets away with.
const PURSE: u32 = 12;
/// How near anyone may come to a deer; the others mind less.
const SHY: f32 = 74.0;
/// Ticks a skate lies on hard ground before it can do anything about it.
const BEACHED: u32 = 120;
/// Ticks for which fire keeps a troll from healing, and any other blow, and how
/// much of its health comes back in a second.
const SEARED: u32 = 300;
const SORE: u32 = 80;
const MENDS: f32 = 0.025;
/// How wide and high a mound is, and which share of it has to be there for
/// whoever lies in it to get up.
pub const MOUND: (i32, i32) = (15, 11);
const STANDS: f32 = 0.55;
/// How often a wight gets up again, and after how many ticks.
const RISES: u32 = 2;
const RESTS: u32 = 300;
/// Ticks between one chance for someone to come along and the next.
const WHILE: u32 = 1800;

impl Kind {
    /// Lives under the open sky.
    pub fn wild(self) -> bool {
        self.tame() || matches!(self, Kind::Wolf | Kind::Boar | Kind::Crow | Kind::Lurker | Kind::Skate | Kind::Wisp | Kind::Troll | Kind::Wight)
    }
    /// Runs from everyone and harms nobody.
    pub fn tame(self) -> bool {
        matches!(self, Kind::Deer | Kind::Hare | Kind::Bird)
    }
}

/// Ground that a snout, a fin or a spade gets through.
pub fn yields(m: Mat) -> bool {
    matches!(m, TURF | MOSS | DIRT | LOAM | CLAY | SAND | GRAVEL | ASH | SNOW)
}

/// A lot of them, how many there are, and how common they are.
#[derive(Clone, Copy)]
pub struct Band {
    pub who: Kind,
    pub n: (i32, i32),
    pub weight: i32,
}

const fn band(who: Kind, least: i32, most: i32, weight: i32) -> Band {
    Band { who, n: (least, most), weight }
}

/// Who hunts in a land. The first of them is at home there, and always about.
pub fn hunters(l: Land) -> &'static [Band] {
    use Kind::*;
    match l {
        Land::Peaks => const { &[band(Troll, 1, 1, 4), band(Wolf, 2, 3, 4), band(Wolf, 4, 4, 1)] },
        Land::Barrows => const { &[band(Wight, 1, 1, 5), band(Crow, 3, 4, 3), band(Wolf, 2, 2, 1)] },
        Land::Wood => const { &[band(Wolf, 3, 3, 5), band(Boar, 1, 1, 3), band(Boar, 2, 2, 1)] },
        Land::Vale => const { &[band(Boar, 1, 1, 4), band(Crow, 2, 3, 3), band(Wolf, 2, 2, 1)] },
        Land::Mire => const { &[band(Lurker, 1, 1, 6), band(Slime, 2, 3, 2), band(Crow, 2, 3, 2)] },
        Land::Dunes => const { &[band(Skate, 1, 2, 6), band(Scarab, 4, 6, 2), band(Crow, 2, 3, 1)] },
        Land::Cinders => const { &[band(Wisp, 2, 3, 6), band(Imp, 1, 2, 2), band(Boar, 1, 1, 1)] },
    }
}

/// And who is hunted.
pub fn herds(l: Land) -> &'static [Band] {
    use Kind::*;
    match l {
        Land::Peaks => const { &[band(Hare, 1, 2, 3), band(Deer, 1, 2, 2), band(Bird, 2, 4, 2)] },
        Land::Barrows => const { &[band(Hare, 1, 3, 3), band(Bird, 2, 4, 2)] },
        Land::Wood => const { &[band(Deer, 2, 3, 4), band(Bird, 3, 5, 3), band(Hare, 1, 2, 1)] },
        Land::Vale => const { &[band(Deer, 2, 3, 3), band(Hare, 2, 3, 3), band(Bird, 3, 5, 3)] },
        Land::Mire => const { &[band(Bird, 3, 5, 4), band(Hare, 1, 1, 1)] },
        Land::Dunes => const { &[band(Hare, 1, 2, 3), band(Bird, 2, 3, 1)] },
        Land::Cinders => const { &[band(Hare, 1, 1, 2), band(Bird, 2, 3, 1)] },
    }
}

/// Picks one of them by weight.
pub fn draw(from: &[Band], r: &mut Rng, fits: impl Fn(Kind) -> bool) -> Option<Band> {
    let sum: i32 = from.iter().filter(|b| fits(b.who)).map(|b| b.weight).sum();
    let mut k = if sum == 0 { return None } else { r.int(0, sum) };
    from.iter().filter(|b| fits(b.who)).copied().find(|b| {
        k -= b.weight;
        k < 0
    })
}

/// Who is where at first, each with the middle of where it lives.
pub fn dwellers(g: &Ground, seed: u32) -> Vec<(Kind, f32, f32)> {
    let mut r = Rng::new(seed as u64 * 53 + 0xF01C);
    let strong = strength(0, seed) as usize;
    let mut spots: Vec<(f32, f32)> = Vec::new();
    for _ in 0..90 {
        let (x, z) = (r.between(60.0, NX as f32 - 60.0), r.between(50.0, NZ as f32 - 50.0));
        if spots.len() < 13 && g.is_wild(x, z, 66.0) && spots.iter().all(|s| (s.0 - x).hypot(s.1 - z) > 84.0) {
            spots.push((x, z));
        }
    }
    // A mound or a pool needs level ground: whoever is at home here has the
    // best of it.
    let slope = |&(x, z): &(f32, f32)| {
        let all = [(0, 0), (13, 0), (-13, 0), (0, 13), (0, -13)].map(|(a, b)| g.top(x as i32 + a, z as i32 + b));
        all.iter().max().unwrap() - all.iter().min().unwrap()
    };
    if let Some(k) = (0..spots.len()).min_by_key(|&k| slope(&spots[k])) {
        spots.swap(0, k);
    }
    let hunt = (spots.len() * (45 + 12 * (strong - 1))).div_ceil(100);
    let mut all = Vec::new();
    for (i, s) in spots.iter().enumerate() {
        let from = if i == 0 { &hunters(g.land)[..1] } else if i < hunt { hunters(g.land) } else { herds(g.land) };
        let Some(b) = draw(from, &mut r, |k| !matches!(k, Kind::Wight | Kind::Lurker) || slope(s) < 10) else { continue };
        for k in 0..r.int(b.n.0, b.n.1 + 1) {
            let (a, d) = (k as f32 * 2.4 + s.0, if k == 0 { 0.0 } else { 15.0 });
            all.push((b.who, s.0 + a.cos() * d, s.1 + a.sin() * d));
        }
    }
    all
}

impl Foe {
    /// Lies in the ground with only a little of it out: not worth walking.
    pub fn sunk(&self) -> bool {
        self.kind == Kind::Lurker && self.phase == 1
    }

    pub(crate) fn wild_pose(&self, mut q: Pose, k: f32) -> Pose {
        let t = self.t as f32;
        let sway = (self.turn as f32 * 0.07 + self.id as f32).sin();
        let e = (k * 1.6).min(1.0);
        match self.kind {
            // Heads down, grazing, or up when somebody is about.
            Kind::Deer => q.look = if self.awake || self.pace > 0.5 { 0.1 } else { -0.9 + 0.3 * (sway * 0.5) },
            Kind::Hare | Kind::Bird => q.look = 0.15 * sway,
            Kind::Crow => q.look = if self.awake { 0.0 } else { -0.5 * sway.max(0.0) },
            Kind::Wisp => {
                q.at.y += sway;
                q.stretch = 1.0 + 0.08 * (self.turn as f32 * 0.31).sin();
            }
            Kind::Wolf | Kind::Boar => q.look = -0.15,
            Kind::Troll => (q.right, q.left) = (0.25, 0.25),
            Kind::Wight => (q.right, q.wrist, q.left) = (0.5, 1.2, 0.9),
            _ => {}
        }
        if matches!(self.kind, Kind::Crow | Kind::Bird) {
            q.flap = if self.mode == Mode::Fly { (self.turn as f32 * if self.kind == Kind::Bird { 0.9 } else { 0.45 }).sin() * 0.9 } else { -1.3 };
        }
        match self.state {
            State::Wind(m) => match (self.kind, m) {
                (Kind::Wolf, _) => (q.stretch, q.look) = (1.0 - 0.25 * e, 0.2),
                (Kind::Boar, _) => (q.look, q.lean) = (-0.6 * e, 0.06 * (t * 0.7).sin()),
                (Kind::Lurker, _) => (q.look, q.stretch) = (0.7 * e, 1.0 + 0.15 * e),
                (Kind::Crow, _) => q.lean = -0.5 * e,
                (Kind::Wisp, _) => q.stretch = 1.0 + 0.4 * e,
                (Kind::Troll, Move::Throw) => (q.right, q.left, q.lean) = if k < 0.45 { (0.5, 0.5, 0.6) } else { (2.9, 2.9, -0.1) },
                (Kind::Wight, Move::Erupt) => (q.right, q.left, q.look) = (2.4 * e, 2.6 * e, 0.4),
                _ => (q.right, q.left, q.lean) = (0.4 + 2.4 * e, 2.6 * e, -0.15 * e),
            },
            State::Do(m) => match (self.kind, m) {
                (Kind::Lurker, _) => q.look = 0.6,
                (Kind::Crow, _) => q.lean = 0.5,
                (Kind::Skate, _) => q.lean = -(self.a.v.y * 0.012).clamp(-0.8, 0.8),
                (Kind::Boar, _) => q.look = -0.5,
                (Kind::Wolf, _) => (q.stretch, q.lean) = (1.05, -(self.a.v.y * 0.008).clamp(-0.5, 0.5)),
                (Kind::Wisp, _) => q.lean = 0.8,
                _ => (q.right, q.left, q.lean) = (0.7, 0.7, 0.4),
            },
            State::Rest => q.lean += 0.2 * (1.0 - k),
            State::Dazed => (q.roll, q.look) = ((t * 0.3).sin() * 0.2, -0.4),
            State::Go => {}
        }
        q
    }
}

impl Run {
    /// How high the ground is at a place, looking from so far above it down to so
    /// far below, and what it is of.
    fn soil(&self, p: V3, up: f32, down: f32) -> Option<(f32, Mat)> {
        let h = self.site.w.cast(p + V3::UP * up, -V3::UP, up + down)?;
        (h.t > 0.0).then(|| (p.y + up - h.t, self.site.w.get(h.c)))
    }

    /// Whether the sun or the sky is on it.
    fn sunlit(&self, p: V3) -> bool {
        self.above() && !self.dark() && self.exposed(p)
    }

    /// A step on open ground, but not over an edge. What is in the way is
    /// jumped.
    fn treads(&self, f: &mut Foe, wish: V3) -> V3 {
        let d = wish.flat().unit();
        if !f.a.ground || wish.len2() < 0.01 {
            return wish;
        }
        let hot = (0..9).any(|k| matches!(self.site.w.get(cell(f.a.p + d * (f.a.r + 6.0) - V3::UP * (k as f32 * 2.0 - 4.0))), LAVA | EMBER | FIRE));
        if hot || (0..4).all(|k| !self.site.w.solid(f.a.p + d * (f.a.r + 4.0) - V3::UP * (k as f32 * 4.0 + 1.0))) && self.soil(f.a.p + d * (f.a.r + 6.0), 6.0, 26.0).is_none() {
            return V3::ZERO;
        }
        if f.a.bumped.is_some() && f.mode == Mode::Walk {
            f.a.v.y = 62.0;
            f.a.ground = false;
        }
        wish
    }

    /// Where something burns near a wolf, or near where it means to go.
    fn blaze(&self, p: V3, to: V3) -> Option<V3> {
        let mid = p + to.at_most(16.0);
        (-3..6).flat_map(|y| (-10..11).flat_map(move |z| (-10..11).map(move |x| v3(x as f32 * 2.0, y as f32, z as f32 * 2.0))))
            .map(|o| mid + o).find(|&q| matches!(self.site.w.get(cell(q)), FIRE | EMBER | LAVA))
    }

    /// Who of them counts for whom, before they have their turn.
    pub(crate) fn herd(&mut self) {
        let live = |f: &&Foe| f.hp > 0.0 && !f.gone && f.kind.wild();
        let of = |fits: &dyn Fn(&Foe) -> bool| self.foes.iter().filter(live).filter(|f| fits(f)).map(|f| (f.a.p, f.id)).collect::<Vec<_>>();
        let game = of(&|f| f.kind.tame());
        let fangs = of(&|f| matches!(f.kind, Kind::Wolf | Kind::Boar | Kind::Troll));
        let pack = of(&|f| f.kind == Kind::Wolf && f.awake);
        (self.game, self.fangs, self.pack) = (game, fangs, pack);
    }

    /// Whoever was caught by a wolf is gone, with nothing left of it.
    pub(crate) fn fed(&mut self) {
        for id in std::mem::take(&mut self.eaten) {
            if let Some(f) = self.foes.iter_mut().find(|f| f.id == id) {
                (f.hp, f.gone) = (0.0, true);
                let p = f.a.mid();
                self.site.w.splash(p, 2.0, BLOOD, 80);
            }
        }
    }

    // ----------------------------------------------------------- at leisure

    /// Those who have noticed nobody.
    pub(crate) fn idles(&mut self, f: &mut Foe, to: V3, far: f32) -> (V3, f32) {
        let still = (V3::ZERO, f.yaw);
        match f.kind {
            Kind::Deer | Kind::Hare | Kind::Bird => {
                if let Some(from) = self.peril(f, to, far) {
                    (f.awake, f.t, f.mark) = (true, 0, from);
                    if f.kind == Kind::Bird {
                        f.go_by(Mode::Fly);
                        self.cue(Cue::Fizz(f.a.mid()));
                    }
                    return still;
                }
                if f.kind != Kind::Deer {
                    // By hops, with a look round after each.
                    if f.a.ground && self.rng.chance(0.02) {
                        if self.rng.chance(0.4) {
                            f.yaw += self.rng.between(-1.5, 1.5);
                        }
                        let k = if f.kind == Kind::Hare { (26.0, 34.0) } else { (12.0, 20.0) };
                        let d = f.ahead();
                        if self.treads(f, d).len2() > 0.0 {
                            f.a.v = d * k.0 + V3::UP * k.1;
                            f.a.ground = false;
                        }
                    }
                    return (f.ahead() * if f.a.ground { 0.0 } else { 0.4 }, f.yaw);
                }
                self.ambles(f, 0.16)
            }
            Kind::Wolf => {
                f.mood = f.mood.saturating_sub(1);
                let prey = self.game.iter().filter(|g| (g.0 - f.a.p).len() < 85.0).min_by(|a, b| (a.0 - f.a.p).len2().total_cmp(&(b.0 - f.a.p).len2())).copied();
                let Some((p, id)) = prey.filter(|_| f.mood == 0) else { return self.ambles(f, 0.4) };
                let d = p - f.a.p;
                if d.len() < f.a.r + 5.0 {
                    self.eaten.push(id);
                    f.hp = (f.hp + f.most * 0.3).min(f.most);
                    f.mood = 240;
                }
                (self.treads(f, d.flat().unit()), d.yaw())
            }
            Kind::Lurker => {
                self.lies_in_mud(f);
                still
            }
            Kind::Skate => {
                self.swims(f, V3::ZERO);
                still
            }
            Kind::Wight => self.abed(f, far),
            Kind::Wisp => {
                self.dampen(f);
                (self.hover(f, 11.0), f.yaw + 0.01)
            }
            Kind::Crow => {
                if f.mode == Mode::Fly && f.a.ground {
                    f.go_by(Mode::Walk);
                } else if f.mode == Mode::Fly {
                    return (V3::UP * -0.6 + f.ahead() * 0.4, f.yaw);
                }
                if f.a.ground && self.rng.chance(0.012) && !self.dark() {
                    f.yaw += self.rng.between(-2.0, 2.0);
                    f.a.v = f.ahead() * 18.0 + V3::UP * 30.0;
                    f.a.ground = false;
                }
                (f.ahead() * if f.a.ground { 0.0 } else { 0.3 }, f.yaw)
            }
            _ => self.ambles(f, 0.4),
        }
    }

    /// Here and there, with a rest between.
    fn ambles(&mut self, f: &mut Foe, k: f32) -> (V3, f32) {
        let beat = (f.turn + f.id * 97) % 420;
        if beat == 0 {
            // Back towards where it lives, if that is far.
            let home = (f.home - f.a.p).flat();
            f.mark = if home.len() > 60.0 { home.unit() } else { V3::looking(self.rng.between(-3.1, 3.1), 0.0) };
        }
        if beat > 130 || f.mark.flat().len2() < 0.1 {
            return (V3::ZERO, f.yaw);
        }
        let d = f.mark.flat().unit();
        (self.treads(f, d * k), d.yaw())
    }

    /// Where danger comes from, if it is near: the player, or a hunter.
    fn peril(&self, f: &Foe, to: V3, far: f32) -> Option<V3> {
        let wary = if f.kind == Kind::Deer { SHY } else { SHY * 0.62 };
        if far < wary && to.y.abs() < 40.0 {
            return Some(f.a.mid() + to);
        }
        self.fangs.iter().find(|o| (o.0 - f.a.p).len() < wary * 0.7).map(|o| o.0)
    }

    // ------------------------------------------------------- once they have

    /// Where those want to go who are awake. Whoever simply comes nearer gets
    /// nothing from here.
    pub(crate) fn wild_goes(&mut self, f: &mut Foe, to: V3, far: f32, sees: bool) -> Option<(V3, f32)> {
        let flat = to.flat();
        let d = flat.unit();
        match f.kind {
            Kind::Deer | Kind::Hare | Kind::Bird => {
                let peril = self.peril(f, to, far);
                if let Some(from) = peril.filter(|_| f.t % 20 == 0) {
                    f.mark = from;
                }
                let mut away = (f.a.p - f.mark).flat().unit();
                if away.len2() < 0.1 {
                    away = f.ahead();
                }
                // Not all of a herd the same way, nor into a corner.
                away = turn(away, ((f.id * 7 % 11) as f32 - 5.0) * 0.12);
                let (x, z) = (f.a.p.x, f.a.p.z);
                let mid = v3(NX as f32 * 0.5 - x, 0.0, NZ as f32 * 0.5 - z).unit();
                if x < 34.0 || z < 34.0 || x > NX as f32 - 34.0 || z > NZ as f32 - 34.0 {
                    away = (away * 0.5 + mid).unit();
                }
                if f.kind == Kind::Bird {
                    let high = f.t < 80 + f.id * 13 % 60 || peril.is_some();
                    if f.a.ground && f.t > 60 && !high {
                        f.go_by(Mode::Walk);
                        f.awake = false;
                        f.to(State::Go, 0);
                    }
                    let up = if high && f.a.p.y < self.soil(f.a.p, 0.0, 90.0).map_or(f.a.p.y, |s| s.0) + 60.0 { 0.8 } else if high { 0.0 } else { -0.7 };
                    return Some((away * 0.9 + V3::UP * up, away.yaw()));
                }
                if f.t > 70 && peril.is_none() {
                    f.awake = false;
                    f.to(State::Go, 0);
                }
                if f.a.ground && (f.kind == Kind::Hare && f.t % 3 == 0 || f.kind == Kind::Deer && f.t % 38 == 12) {
                    f.a.v.y = if f.kind == Kind::Hare { 30.0 } else { 58.0 };
                    f.a.ground = false;
                }
                let mut w = self.treads(f, away);
                if w.len2() == 0.0 {
                    // No way on: along the edge, then.
                    w = self.treads(f, turn(away, 1.3));
                }
                Some((w, away.yaw()))
            }
            Kind::Wolf => self.stalks(f, to, sees),
            Kind::Crow => Some(self.circles(f, to, far, sees)),
            Kind::Lurker if f.phase == 1 => Some((V3::ZERO, to.yaw())),
            Kind::Lurker => {
                if f.a.ground && f.t % 30 == 29 && self.wallow(f) {
                    return Some((V3::ZERO, to.yaw()));
                }
                None
            }
            Kind::Skate if f.mode == Mode::Under => Some((self.swims(f, if flat.len() > 16.0 { d } else { f.ahead() }), to.yaw())),
            Kind::Skate => {
                if f.a.ground && f.t > 24 {
                    self.dives(f);
                }
                Some((V3::ZERO, to.yaw()))
            }
            Kind::Wisp => {
                let side = d.cross(V3::UP) * ((f.turn as f32 * 0.01 + f.id as f32).sin() * 0.5);
                let w = d * ((flat.len() - 46.0) / 16.0).clamp(-1.0, 1.0) + side;
                Some((w + self.hover(f, 15.0), to.yaw()))
            }
            Kind::Troll => None,
            Kind::Wight => {
                if self.sunlit(f.a.mid()) && self.mound(f.home) >= STANDS {
                    // Home, before there is nothing left of it.
                    let h = (f.home - f.a.p).flat();
                    if h.len() < 9.0 {
                        self.lie_down(f);
                        return Some((V3::ZERO, f.yaw));
                    }
                    return Some((self.treads(f, h.unit() * 1.3), h.yaw()));
                }
                None
            }
            _ => None,
        }
    }

    /// Whoever is always doing something besides: healing, burning in the sun,
    /// going out. Each tick, whatever else it is at.
    pub(crate) fn wild_ticks(&mut self, f: &mut Foe) {
        match f.kind {
            Kind::Wisp => {
                if !self.dampen(f) && self.site.w.get(cell(f.a.mid())) == FIRE {
                    f.hp = (f.hp + f.most * 0.2 * DT).min(f.most);
                }
            }
            Kind::Troll => {
                // `mood`: for how long it still doesn't heal.
                f.mood = if f.burn > 0 { SEARED } else { f.mood.saturating_sub(1).max(if f.flash > 0 { SORE } else { 0 }) };
                if f.mood == 0 && f.hp > 0.0 {
                    f.hp = (f.hp + f.most * MENDS * DT).min(f.most);
                }
            }
            Kind::Wight if f.mode != Mode::Under => {
                if self.sunlit(f.a.mid()) {
                    f.hp -= f.most * 0.11 * DT;
                    if f.turn % 6 == 0 {
                        self.site.w.splash(f.a.mid(), 1.5, SMOKE, 60);
                    }
                    if f.hp <= 0.0 {
                        self.fallen.push(f.id);
                    }
                }
                if f.turn % 12 == 0 {
                    // Cold enough to put out any fire around it.
                    let mut out = Vec::new();
                    Cells::ball(f.a.mid(), 22.0, |i, _, _| out.push(i));
                    for i in out {
                        match self.site.w.mat[i] {
                            FIRE => self.site.w.put(i, SMOKE, 60),
                            EMBER => self.site.w.put(i, ASH, 0),
                            _ => {}
                        }
                    }
                }
            }
            _ => {}
        }
    }

    // ------------------------------------------------------------------ wolves

    /// Spreads out all round the player. It won't go near a fire.
    fn stalks(&mut self, f: &mut Foe, to: V3, sees: bool) -> Option<(V3, f32)> {
        let flat = to.flat();
        let (d, l) = (flat.unit(), flat.len());
        f.mood = f.mood.saturating_sub(1);
        if f.turn % 8 == f.id % 8 {
            if let Some(p) = self.blaze(f.a.p, flat) {
                (f.mark, f.mood) = (p, MINDS);
            }
        }
        let fast = if self.dark() { 1.15 } else { 1.0 };
        if f.mood > 0 {
            let off = (f.a.p - f.mark).flat();
            return Some((if off.len() < SCORCH { self.treads(f, off.unit() * 0.8) } else { V3::ZERO }, to.yaw()));
        }
        // Away again, before anyone can answer.
        if f.tally > 0 {
            f.tally -= 1;
            return Some((self.treads(f, -d * fast), (-d).yaw()));
        }
        if !sees || to.y.abs() > 24.0 || l > RING * 2.2 {
            return None;
        }
        // Each a side of its own.
        let n = self.pack.len().max(1);
        let k = self.pack.iter().filter(|p| p.1 < f.id).count();
        let lead = self.pack.iter().min_by_key(|p| p.1).map_or(0.0, |p| (p.0 - self.prey().0).yaw());
        let spot = self.prey().0 + V3::looking(lead + k as f32 * std::f32::consts::TAU / n as f32, 0.0) * RING;
        let w = (spot - f.a.p).flat();
        // Round them, not through them.
        let round = if w.unit().dot(d) > 0.5 && l < RING * 1.3 { w.unit() - d * 0.9 } else { w.unit() };
        Some((self.treads(f, round.unit() * ((w.len() - 4.0) / 8.0).clamp(0.0, fast)), to.yaw()))
    }

    /// Whether another of the pack is on the far side of the player.
    fn flanked(&self, f: &Foe, to: V3) -> bool {
        let me = self.prey().0;
        self.pack.len() < 2 || self.pack.iter().any(|p| p.1 != f.id && (p.0 - me).flat().len() < 90.0 && (p.0 - me).flat().unit().dot(to.flat().unit()) > 0.1)
    }

    // ------------------------------------------------------------------- crows

    /// Circles, calls, and swoops. What it gets hold of it makes off with, and
    /// coins that lie about are as good as those in a pocket.
    fn circles(&mut self, f: &mut Foe, to: V3, far: f32, sees: bool) -> (V3, f32) {
        if f.mode != Mode::Fly {
            f.go_by(Mode::Fly);
        }
        let d = to.flat().unit();
        let face = |w: V3| if w.flat().len2() > 0.01 { w.yaw() } else { to.yaw() };
        if f.load > 0 || f.tally > 0 {
            f.tally = f.tally.saturating_sub(1);
            // Gold is heavy: it doesn't get away as fast as it came.
            let up = if f.since % 400 < 60 { 0.7 } else { 0.05 };
            let w = -d * if f.load > 0 { 0.85 } else { 1.2 } + V3::UP * up;
            if f.load > 0 && far > 150.0 {
                // Far enough: it comes down, and looks at what it has.
                f.awake = false;
            }
            return (w, face(w));
        }
        if f.turn % 16 == f.id % 16 {
            let me = self.me.p;
            let shiny = self.drops.iter().filter(|c| matches!(c.what, Loot::Coins(_)) && (c.p - me).len() > 26.0 && (c.p - f.a.p).len() < 60.0);
            f.mark = shiny.min_by(|a, b| (a.p - f.a.p).len2().total_cmp(&(b.p - f.a.p).len2())).map_or(V3::ZERO, |c| c.p);
        }
        if f.mark.len2() > 0.0 {
            let w = f.mark + V3::UP * 2.0 - f.a.p;
            if w.len() < 7.0 {
                let at = f.mark;
                f.mark = V3::ZERO;
                if let Some(k) = self.drops.iter().position(|c| matches!(c.what, Loot::Coins(_)) && (c.p - at).len() < 6.0) {
                    if let Loot::Coins(n) = self.drops.swap_remove(k).what {
                        f.load += n;
                        self.cue(Cue::Coin);
                    }
                }
            }
            return (w.unit() * 1.2, face(w));
        }
        let a = f.turn as f32 * 0.03 + f.id as f32 * 1.7;
        let spot = self.prey().0 + if sees { v3(a.cos() * 40.0, 40.0 + (a * 1.7).sin() * 7.0, a.sin() * 40.0) } else { V3::UP * 46.0 };
        let w = ((spot - f.a.p) * 0.06).at_most(1.0);
        (w, face(w))
    }

    /// Takes coins out of the player's pocket.
    fn rob(&mut self, f: &mut Foe) {
        let n = (f.if_great(2, 1) * (4 + 2 * self.strong).min(PURSE)).min(self.hero.gold);
        self.hero.gold -= n;
        f.load += n;
        if n > 0 {
            self.cue(Cue::Coin);
            self.cue(Cue::Say(f.if_great("THE VULTURE HAS YOUR GOLD", "THE CROW HAS YOUR GOLD")));
        }
    }

    // ---------------------------------------------------------- what lies in wait

    /// Keeps to its pool, with its eyes out. If that is gone, so is its peace.
    fn lies_in_mud(&mut self, f: &mut Foe) {
        if f.phase == 0 {
            if f.a.ground || f.a.wet > 0.0 {
                self.wallow(f);
            }
            return;
        }
        f.a.v = V3::ZERO;
        let c = cell(f.home);
        let muddy = |y: i32| matches!(self.site.w.get([c[0], y, c[2]]), QUICKSAND | WATER);
        let Some(top) = (c[1] - 9..c[1] + 6).rev().find(|&y| muddy(y)) else {
            // Dried up, frozen, or blown away.
            f.phase = 0;
            f.a.p.y = self.soil(f.home, 12.0, 24.0).map_or(f.home.y, |s| s.0) + 0.1;
            return f.to(State::Dazed, 80);
        };
        let out = if matches!(f.state, State::Go) { 2.5 } else { 6.0 };
        let want = top as f32 + 1.0 + out - f.a.h;
        f.a.p = v3(f.home.x, f.a.p.y + (want - f.a.p.y).clamp(-0.5, 0.5), f.home.z);
    }

    /// Wallows in soft ground until it is mud, and goes under. Returns whether
    /// there was a place for it.
    fn wallow(&mut self, f: &mut Foe) -> bool {
        let here = cell(f.a.p + V3::UP * 1.0);
        if matches!(self.site.w.get(here), QUICKSAND | WATER) {
            (f.phase, f.home) = (1, f.a.p + V3::UP * 2.0);
            f.a.v = V3::ZERO;
            return true;
        }
        let Some((y, _)) = self.soil(f.a.p, 4.0, 10.0) else { return false };
        let c = [here[0], y.round() as i32, here[2]];
        let at = |x: i32, z: i32, k: i32| self.site.w.get([c[0] + x, c[1] - k, c[2] + z]);
        let good = (-2..3).all(|z| (-2..3).all(|x| (2..7).all(|k| yields(at(x * 6, z * 6, k))) && at(x * 6, z * 6, -4) == AIR));
        if !good {
            return false;
        }
        pool(&mut self.site.w, c, 11, 8);
        self.cue(Cue::Burst(f.a.p, 12.0, 0x6A5A3A));
        (f.phase, f.home) = (1, low(c));
        f.a.v = V3::ZERO;
        true
    }

    /// Through the sand, just under the top of it. Hands back where to.
    fn swims(&mut self, f: &mut Foe, way: V3) -> V3 {
        let p = v3(f.a.p.x, f.a.p.y + f.a.h, f.a.p.z);
        let Some((top, _)) = self.soil(p, 16.0, 20.0).filter(|s| yields(s.1)) else {
            // The sand was dug away around it.
            f.a.p.y = self.soil(p, 16.0, 40.0).map_or(f.a.p.y, |s| s.0 + 0.3);
            f.go_by(Mode::Walk);
            f.to(State::Dazed, BEACHED);
            return V3::ZERO;
        };
        f.a.p.y += (top - f.a.h - 0.5 - f.a.p.y).clamp(-1.0, 1.0);
        let ahead = self.soil(p + way * 12.0, 16.0, 20.0).is_some_and(|s| yields(s.1) && yields(self.site.w.get(cell(v3(p.x + way.x * 12.0, s.0 - 5.0, p.z + way.z * 12.0)))));
        if way.len2() > 0.0 && ahead && f.turn % 6 == 0 {
            // A hump runs through the sand.
            self.cue(Cue::Burst(v3(p.x, top + 1.0, p.z), 4.0, 0xD8B878));
        }
        if ahead { way } else { V3::ZERO }
    }

    /// Under it all goes, if the ground is soft enough.
    fn dives(&mut self, f: &mut Foe) -> bool {
        let deep = [(0.0, 0.0), (5.0, 0.0), (-5.0, 0.0), (0.0, 5.0), (0.0, -5.0)].iter().all(|&(x, z)| (1..7).all(|k| yields(self.site.w.get(cell(f.a.p + v3(x, 0.5 - k as f32, z))))));
        if !deep {
            return false;
        }
        self.cue(Cue::Tear(f.a.p));
        f.go_by(Mode::Under);
        f.a.p.y -= f.a.h;
        f.a.v = V3::ZERO;
        f.to(State::Go, 0);
        true
    }

    // -------------------------------------------------------------------- wisps

    /// Keeps so many cells over whatever is below.
    fn hover(&self, f: &Foe, high: f32) -> V3 {
        let want = self.soil(f.a.p, 0.0, 60.0).map_or(f.a.p.y - 10.0, |s| s.0 + high + (f.turn as f32 * 0.06 + f.id as f32).sin() * 3.0);
        V3::UP * ((want - f.a.p.y) * 0.12).clamp(-1.0, 1.0)
    }

    /// Water, snow and cold put a wisp out. Returns whether they did.
    fn dampen(&mut self, f: &mut Foe) -> bool {
        let at = |k: f32| self.site.w.get(cell(f.a.p + V3::UP * (f.a.h * k)));
        let snowy = [0.1, 0.5, 0.9].iter().any(|&k| matches!(at(k), SNOW | WATER)) || self.air.rain() > 0.4 && self.above() && f.turn % 60 == 0 && self.exposed(f.a.mid()) && self.rng.chance(0.05);
        let out = f.a.wet > 0.2 && f.a.liquid != LAVA || snowy || f.chill > 0 || f.frozen > 0;
        if out && f.hp > 0.0 && !self.fallen.contains(&f.id) {
            f.hp = 0.0;
            self.site.w.splash(f.a.mid(), 3.5, STEAM, 120);
            self.fallen.push(f.id);
        }
        out
    }

    // ------------------------------------------------------------------- wights

    /// Which share of a mound is still there.
    fn mound(&self, foot: V3) -> f32 {
        let c = cell(foot);
        let (mut there, mut all) = (0, 0);
        for y in 0..MOUND.1 {
            for z in (-MOUND.0..=MOUND.0).step_by(3) {
                for x in (-MOUND.0..=MOUND.0).step_by(3) {
                    if in_mound(x, y, z) {
                        all += 1;
                        there += firm(self.site.w.get([c[0] + x, c[1] + y, c[2] + z])) as i32;
                    }
                }
            }
        }
        there as f32 / all as f32
    }

    /// In its mound until dark, or until somebody digs it up.
    fn abed(&mut self, f: &mut Foe, far: f32) -> (V3, f32) {
        if f.mode != Mode::Under {
            // Up, and with nobody about: it goes back.
            let h = (f.home - f.a.p).flat();
            if f.a.ground && h.len() < 9.0 && self.mound(f.home) >= STANDS {
                self.lie_down(f);
            } else if self.sunlit(f.a.mid()) {
                f.awake = true;
            }
            return (self.treads(f, h.unit() * if h.len() > 8.0 { 0.8 } else { 0.0 }), f.yaw);
        }
        f.a.v = V3::ZERO;
        if f.wait == 0 && f.turn % 8 == 0 && (self.dark() || self.depth > 0) && far < 88.0 || f.turn % 16 == 0 && self.mound(f.home) < STANDS {
            f.awake = true;
            f.to(State::Wind(Move::Erupt), 54);
            self.cue(Cue::Wake(f.home + V3::UP * 8.0, f.kind));
        }
        (V3::ZERO, f.yaw)
    }

    fn lie_down(&mut self, f: &mut Foe) {
        f.go_by(Mode::Under);
        f.a.p = f.home - V3::UP * 10.0;
        f.a.v = V3::ZERO;
        f.awake = false;
        f.wait = f.wait.max(60);
        f.to(State::Go, 0);
    }

    /// Cut down by night, a wight is back in its mound, and gets up again in a
    /// while. Not one whose mound was dug apart, or that burned, or that the sun
    /// got.
    pub(crate) fn regraves(&mut self, i: usize, harm: f32) -> bool {
        let f = &self.foes[i];
        if f.kind != Kind::Wight || f.phase >= RISES || f.burn + f.raw > 0 || harm > f.most * 0.8 || self.sunlit(f.a.mid()) || self.mound(f.home) < STANDS {
            return false;
        }
        let from = f.a.mid();
        self.site.w.splash(from, 3.0, ASH, 120);
        self.cue(Cue::Burst(from, 9.0, 0x90B0A0));
        let mut all = std::mem::take(&mut self.foes);
        let f = &mut all[i];
        self.lie_down(f);
        (f.hp, f.wait, f.phase, f.chill, f.poison) = (f.most * 0.6, RESTS, f.phase + 1, 0, 0);
        self.foes = all;
        true
    }

    // ------------------------------------------------------------------- blows

    fn winds_up(&mut self, f: &mut Foe, m: Move, t: u32) {
        f.to(State::Wind(m), t);
        f.at = self.prey().1;
        self.cue(Cue::Wind(f.a.mid(), f.kind));
    }

    /// Whether one of them does something now.
    pub(crate) fn wild_decides(&mut self, f: &mut Foe, to: V3, far: f32, off: f32, close: bool, sees: bool) {
        let kit = f.kit();
        let flat = to.flat().len();
        let room = self.winding < 2;
        let rng = self.rng.f();
        match f.kind {
            Kind::Wolf => {
                let dark = self.dark();
                if f.mood == 0 && f.tally == 0 && f.wait == 0 && sees && f.a.ground && flat < 52.0 && to.y.abs() < 20.0 && room && (self.flanked(f, to) || f.t > 170) {
                    self.winding += 1;
                    self.winds_up(f, Move::Leap, if dark { 24 } else { 30 });
                }
            }
            Kind::Boar => {
                if sees && f.a.ground && f.t > 40 && f.wait == 0 && flat < 120.0 && to.y.abs() < 20.0 && room {
                    self.winds_up(f, Move::Ram, 38);
                }
            }
            Kind::Crow => {
                if sees && f.load == 0 && f.tally == 0 && f.wait == 0 && far < 75.0 && f.mark.len2() == 0.0 && room {
                    f.wait = 100 + (rng * 80.0) as u32;
                    self.winds_up(f, Move::Dash, 26);
                }
            }
            Kind::Lurker => {
                // Without a pool, only once it has looked for a place to make one.
                if f.wait == 0 && sees && (f.phase == 1 || f.t > 70) && far < TONGUE * f.if_great(1.3, 1.0) - 6.0 && f.t > 20 {
                    f.wait = 100 + (rng * 40.0) as u32;
                    self.winds_up(f, Move::Web, 36);
                }
            }
            Kind::Skate if f.mode == Mode::Under => {
                if f.wait == 0 && f.t > 30 && flat < 44.0 && to.y.abs() < 36.0 && room {
                    self.winds_up(f, Move::Breach, 36);
                }
            }
            Kind::Skate => {
                if f.a.ground && f.t > 40 && sees && flat < 60.0 {
                    self.winds_up(f, Move::Flop, 30);
                }
            }
            Kind::Wisp => {
                if sees && f.t > 60 && f.wait == 0 && far < 80.0 && room {
                    f.wait = 60 + (rng * 40.0) as u32;
                    self.winds_up(f, Move::Flames, 38);
                }
            }
            Kind::Troll => {
                if close && off < kit.reach * 0.75 {
                    self.winding += 1;
                    self.winds_up(f, Move::Slam, 44);
                } else if f.wait == 0 && sees && far > 40.0 && far < 140.0 && f.a.ground {
                    f.wait = 210;
                    self.winds_up(f, Move::Throw, 54);
                    self.cue(Cue::Roar(f.a.mid(), f.kind));
                }
            }
            Kind::Wight => {
                if close && off < kit.reach * 0.75 {
                    self.winding += 1;
                    self.winds_up(f, Move::Hit, 32);
                }
            }
            _ => {}
        }
    }

    /// What goes on while one of them raises its arm. Returns whether that is
    /// off.
    pub(crate) fn wild_winds(&mut self, f: &mut Foe, m: Move) {
        match (f.kind, m) {
            (Kind::Troll, Move::Throw) if f.t == 22 => {
                // It has its hands in the ground: what it digs is what it throws.
                let p = f.a.p + f.ahead() * 13.0;
                let mut n = [0u32; 3];
                Cells::ball(p, 6.0, |i, _, _| match self.site.w.mat[i] {
                    SNOW | FIRN | ICE => n[0] += 1,
                    TURF | MOSS | DIRT | LOAM | CLAY | SAND | ASH => n[1] += 1,
                    ROCK | STONE | SANDROCK | BASALT | BRICK => n[2] += 1,
                    _ => {}
                });
                let most = (0..3).max_by_key(|&k| n[k]).unwrap();
                if n.iter().sum::<u32>() < 90 {
                    return f.to(State::Rest, 30);
                }
                f.load = most as u32 + 1;
                self.site.dig(p, 6.0, 3);
                self.cue(Cue::Tear(p));
            }
            (Kind::Boar, _) if f.t % 9 == 1 => self.cue(Cue::Burst(f.a.p - f.ahead() * 4.0, 4.0, 0x7A6040)),
            (Kind::Skate, Move::Breach) if f.t % 6 == 0 => {
                if let Some((y, _)) = self.soil(f.a.p + V3::UP * f.a.h, 14.0, 14.0) {
                    let o = self.rng.ball().flat() * 7.0;
                    self.cue(Cue::Burst(v3(f.a.p.x + o.x, y + 1.0, f.a.p.z + o.z), 4.0, 0xD8B878));
                }
                f.a.v = V3::ZERO;
            }
            (Kind::Wight, Move::Erupt) => {
                // Out of the ground, bit by bit.
                f.go_by(Mode::Drift);
                let top = self.soil(f.home, MOUND.1 as f32 + 8.0, 10.0).map_or(f.home.y, |s| s.0);
                let k = f.t as f32 / f.lasts as f32;
                f.a.v = V3::ZERO;
                f.a.p = v3(f.home.x, top - f.a.h * (1.0 - k) + 0.2, f.home.z);
                if f.t % 8 == 0 {
                    self.cue(Cue::Burst(v3(f.home.x, top + 1.0, f.home.z), 5.0, 0x5A6A48));
                }
            }
            _ => {}
        }
    }

    pub(crate) fn wild_does(&mut self, f: &mut Foe, m: Move, harm: f32) {
        let me = self.prey().1;
        let to = me - f.a.mid();
        let d = to.flat().unit();
        let kit = f.kit();
        match m {
            Move::Leap => {
                f.to(State::Do(m), 60);
                let far = to.flat().len().clamp(18.0, 50.0);
                f.a.v = d * (far * 2.3) + V3::UP * (52.0 + to.y.clamp(0.0, 14.0) * 2.0);
                f.a.ground = false;
            }
            Move::Ram => {
                f.at = (f.at - f.a.mid()).flat().unit();
                f.to(State::Do(m), 90);
                self.cue(Cue::Roar(f.a.mid(), f.kind));
            }
            Move::Dash => {
                let lead = self.me.v.flat() * 0.25;
                f.at = (me + lead - f.a.mid()).unit();
                f.to(State::Do(m), if f.kind == Kind::Crow { 50 } else { 34 });
                f.a.v = f.at * 110.0;
            }
            Move::Flames => {
                f.at = (f.at + self.me.v.flat() * 0.2 - f.a.mid()).unit();
                f.to(State::Do(m), 38);
                f.a.v = f.at * 112.0;
                self.cue(Cue::Shoot(f.a.mid(), Shell::Fire));
            }
            Move::Web => {
                f.at = (f.at - self.mouth(f)).unit();
                f.tally = 0;
                f.to(State::Do(m), 60);
                self.cue(Cue::Shoot(f.a.mid(), Shell::Web));
            }
            Move::Breach => {
                // Out of the ground, right at whoever stands there; it takes a
                // step aside or a leap to miss.
                let top = self.soil(f.a.p + V3::UP * f.a.h, 14.0, 14.0).map_or(f.a.p.y + f.a.h, |s| s.0);
                self.site.dig(v3(f.a.p.x, top, f.a.p.z), 6.0, 1);
                f.a.p.y = top + 1.0;
                f.go_by(Mode::Walk);
                f.a.ground = false;
                f.a.v = lob(f.a.p, me, 90.0, 1.0).at_most(135.0);
                f.a.v.y = f.a.v.y.max(46.0);
                f.to(State::Do(m), 90);
                self.cue(Cue::Slam(f.a.p));
            }
            Move::Flop => {
                f.a.v = d * to.flat().len().clamp(10.0, 30.0) * 1.9 + V3::UP * 56.0;
                f.a.ground = false;
                f.to(State::Do(m), 90);
            }
            Move::Slam => {
                f.to(State::Rest, 50);
                let p = f.a.p + f.ahead() * 14.0;
                self.cue(Cue::Slam(p));
                self.shake += 2.0 * (1.0 - (p - self.me.p).len() / 90.0).max(0.0);
                self.site.dig(p, 7.0, 3);
                self.site.knock(p, 15.0);
                self.site.shove(p, 18.0, f.ahead() * 60.0 + V3::UP * 50.0, false);
                self.reaches(f, kit.reach, 0.95, harm, kit.by);
                if f.great {
                    let a = f.ahead();
                    self.ripple(f.a.p, a, 5);
                    self.ripple(f.a.p, turn(a, 0.7), 4);
                    self.ripple(f.a.p, turn(a, -0.7), 4);
                }
            }
            Move::Throw => {
                f.to(State::Rest, 50);
                let stuff = match std::mem::take(&mut f.load) {
                    1 => ICE,
                    2 => CLAY,
                    _ => STONE,
                };
                let from = f.a.p + V3::UP * (f.a.h + 7.0) + f.ahead() * 3.0;
                if self.site.w.solid(from) {
                    return;
                }
                let mut b: Body = ball(f.if_great(5, 4), stuff);
                b.pos = from;
                b.vel = lob(from, me + self.me.v.flat() * 0.35, 118.0, 1.0);
                b.spin = self.rng.ball() * 5.0;
                b.thrown = 1.0;
                b.struck.push(f.id);
                self.site.bodies.add(b);
            }
            Move::Erupt => {
                f.go_by(Mode::Walk);
                f.a.p.y += 0.6;
                f.a.v = V3::UP * 20.0;
                f.to(State::Go, 0);
                if f.great {
                    // Its court comes with it.
                    for k in [-1.0, 1.0] {
                        let p = f.a.p + turn(f.ahead(), 1.57 * k) * 20.0;
                        let Some((y, _)) = self.soil(p, 12.0, 30.0) else { continue };
                        self.spawn(Kind::Skeleton, v3(p.x, y + 0.2, p.z));
                        let s = self.fresh.last_mut().unwrap();
                        (s.awake, s.raised, s.hp, s.most) = (true, true, s.hp * 0.6, s.most * 0.6);
                    }
                }
            }
            Move::Hit => {
                f.to(State::Do(m), 10);
                self.cue(Cue::Slam(f.a.mid() + f.ahead() * 8.0));
                f.a.v += f.ahead() * 60.0;
            }
            _ => f.to(State::Rest, 20),
        }
    }

    /// Where a lurker's tongue comes from.
    pub fn mouth(&self, f: &Foe) -> V3 {
        f.a.p + V3::UP * (f.a.h * 0.7) + f.ahead() * f.a.r
    }

    /// While it goes on.
    pub(crate) fn wild_doing(&mut self, f: &mut Foe, m: Move, harm: f32, wish: &mut V3) {
        let touch = self.me.off(f.a.mid()) < f.a.r + 2.0;
        match (f.kind, m) {
            (Kind::Wolf, _) => {
                let harm = harm * if self.dark() { 1.25 } else { 1.0 };
                let bit = !f.hit && touch && self.maul(f, harm);
                f.hit |= bit;
                if bit || f.a.ground && f.t > 5 || f.t >= f.lasts {
                    f.wait = 46 + f.id * 17 % 40;
                    f.tally = 34;
                    f.a.v = f.a.v * 0.4;
                    f.to(State::Go, 0);
                }
            }
            (Kind::Boar, _) => {
                *wish = f.at * 3.0;
                f.yaw = f.at.yaw();
                if f.t % 2 == 0 && f.a.ground {
                    // Turf flies.
                    let i = cell(f.a.p - f.at * 5.0 - V3::UP * 0.5);
                    if yields(self.site.w.get(i)) {
                        self.site.w.set(i, AIR);
                    }
                    if f.t % 6 == 0 {
                        self.cue(Cue::Burst(f.a.p, 4.0, 0x7A6040));
                    }
                }
                if !f.hit && touch && self.maul(f, harm) {
                    f.hit = true;
                    self.me.v += f.at * 95.0 + V3::UP * 62.0;
                }
                let p = f.a.mid() + f.at * (f.a.r + 2.5);
                if f.a.bumped.is_some() && f.t > 3 {
                    let hard = [0.15, 0.5, 0.85].iter().any(|k| {
                        let m = self.site.w.get(cell(f.a.p + V3::UP * (f.a.h * k + 1.0) + f.at * (f.a.r + 1.5)));
                        firm(m) && !yields(m)
                    }) || self.site.cast(f.a.mid(), f.at, f.a.r + 4.0).is_some_and(|h| h.1.is_some());
                    if !hard {
                        // Through earth it goes.
                        self.site.dig(p, 8.0, 2);
                        return;
                    }
                    self.site.dig(p, 8.0, 2);
                    self.site.knock(p, 14.0);
                    self.site.shove(p, 13.0, f.at * 110.0, false);
                    self.shake += 1.5;
                    self.cue(Cue::Slam(p));
                    f.hp = (f.hp - f.most * 0.08).max(1.0);
                    f.a.v = f.at * -40.0 + V3::UP * 40.0;
                    f.wait = 40;
                    f.to(State::Dazed, f.if_great(65, 120));
                } else if f.t >= f.lasts || f.t > 20 && (self.me.p - f.a.p).flat().dot(f.at) < -45.0 {
                    f.wait = 40;
                    f.to(State::Rest, 34);
                }
            }
            (Kind::Crow, _) => {
                *wish = f.at * 2.0;
                if touch {
                    if self.maul(f, harm) {
                        self.rob(f);
                    }
                    f.tally = 90;
                    f.to(State::Go, 0);
                } else if f.t >= f.lasts || f.a.bumped.is_some() || f.a.ground {
                    f.tally = 30;
                    f.to(State::Go, 0);
                }
            }
            (Kind::Wisp, _) => {
                *wish = f.at * 3.3;
                if f.t % 2 == 0 {
                    self.site.w.splash(f.a.mid(), 1.3, FIRE, 90);
                }
                if !f.hit && touch && self.maul(f, harm) {
                    f.hit = true;
                    self.ail_me(Effect::Burn, 70);
                }
                if f.t >= f.lasts || f.a.bumped.is_some() || f.hit {
                    // A pyre throws off some of itself.
                    if f.great {
                        for k in 0..3 {
                            let a = k as f32 * 2.1 + f.yaw;
                            self.shoot(f.a.mid(), v3(a.cos() * 45.0, 70.0, a.sin() * 45.0), Shell::Fire, harm * 0.7, false);
                        }
                    }
                    f.to(State::Rest, 56);
                }
            }
            (Kind::Skate, _) => {
                if !f.hit && touch && self.maul(f, harm) {
                    f.hit = true;
                    self.ail_me(Effect::Poison, 80);
                }
                if f.a.ground && f.t > 5 || f.t >= f.lasts {
                    if f.great {
                        for k in 0..4 {
                            let a = turn(f.ahead(), k as f32 * 1.57);
                            self.ripple(f.a.p, a, 2);
                        }
                    }
                    // Flat on its belly, on whatever is there.
                    f.wait = 80 + f.id * 13 % 50;
                    f.to(State::Rest, 30);
                }
            }
            (Kind::Lurker, Move::Web) => {
                let (from, long) = (self.mouth(f), TONGUE * f.if_great(1.3, 1.0));
                for _ in 0..3 {
                    // `tally`: how far out it is, in tenths.
                    f.tally += (FLICK * 10.0 / 3.0) as u32;
                    let tip = from + f.at * (f.tally as f32 * 0.1);
                    if self.me.off(tip) < 2.5 {
                        let caught = self.tricks.decoy.is_none() && self.maul(f, harm);
                        return f.to(if caught { State::Do(Move::Gulp) } else { State::Rest }, if caught { 260 } else { 26 });
                    }
                    if f.tally as f32 * 0.1 > long || self.site.w.solid(tip) && f.tally > 50 {
                        return f.to(State::Rest, 26);
                    }
                }
            }
            // It has hold of them.
            (Kind::Lurker, _) => {
                let from = self.mouth(f);
                let to = self.me.mid() - from;
                let l = to.len();
                f.tally = (l * 10.0) as u32;
                f.yaw = to.yaw();
                let free = self.arm.dash > 0 || l > TONGUE * 1.5 || self.tricks.decoy.is_some() || f.t >= f.lasts || !self.site.w.sees(from, self.me.mid());
                if free {
                    return f.to(State::Rest, 26);
                }
                let pull = 46.0 - (f.t as f32 * 0.2).min(18.0);
                if l > 12.0 {
                    let d = to.unit();
                    self.me.v.x += (-d.x * pull - self.me.v.x) * 0.3;
                    self.me.v.z += (-d.z * pull - self.me.v.z) * 0.3;
                }
                if l < 17.0 {
                    if f.t % 50 == 26 {
                        self.cue(Cue::Wind(from, f.kind));
                    }
                    if f.t % 50 == 49 {
                        self.maul(f, harm * 1.4);
                    }
                }
            }
            (Kind::Wight, _) => {
                if !f.hit && f.t <= 7 {
                    let kit = f.kit();
                    self.reaches(f, kit.reach, 0.95, harm, kit.by);
                    if f.hit {
                        self.ail_me(Effect::Chill, 80);
                    }
                }
                if f.t >= f.lasts {
                    f.to(State::Rest, 32);
                }
            }
            _ => {
                if f.t >= f.lasts {
                    f.to(State::Rest, 20);
                }
            }
        }
    }

    /// Those who move by themselves, or not at all. Returns whether that was all
    /// there is to do about it.
    pub(crate) fn wild_holds(&mut self, f: &mut Foe) -> bool {
        if f.kind == Kind::Lurker && f.phase == 1 && f.awake {
            self.lies_in_mud(f);
        }
        f.sunk()
    }

    /// What a deer, a hare or a bird leaves whoever shot it: something to eat.
    pub(crate) fn feast(&mut self, k: Kind, p: V3) {
        let n = match k {
            Kind::Deer => 2,
            Kind::Hare => 1,
            _ => self.rng.chance(0.5) as i32,
        };
        for _ in 0..n {
            self.spill(p, Loot::Morsel);
        }
    }

    /// Once in a while someone else comes into the land the player is in, out
    /// of sight. There are never more of them than there were at first, and a
    /// few more hunters by night. But whoever is wanted for a job comes along
    /// however many others there are.
    pub(crate) fn wander(&mut self) {
        if !self.above() || self.tick == 0 || self.tick % WHILE != 0 || self.rng.chance(0.35) {
            return;
        }
        let Some(g) = &self.layer.ground else { return };
        let land = g.land;
        let at_first = dwellers(g, self.seed);
        let night = self.dark();
        let tame = at_first.iter().filter(|d| d.0.tame()).count();
        let (game, foes) = (self.foes.iter().filter(|f| f.kind.tame()).count(), self.foes.iter().filter(|f| !f.kind.tame()).count());
        let (game, foes) = (game < tame.max(3), foes < at_first.len() - tame + if night { 3 } else { 0 });
        const PACK: &[Band] = &[band(Kind::Wolf, 2, 3, 1)];
        let quarry = self.wanted();
        let from = match (night, game, foes) {
            _ if quarry.is_some() => hunters(land),
            // Packs go where it is neither too wet, too dry nor too hot.
            (true, _, true) if matches!(land, Land::Peaks | Land::Barrows | Land::Wood | Land::Vale) => PACK,
            (_, _, true) if !game || self.rng.chance(0.5) => hunters(land),
            (false, true, _) => herds(land),
            _ => return,
        };
        let Some(b) = draw(from, &mut self.rng, |k| quarry.map_or(k != Kind::Wight, |q| k == q)) else { return };
        for _ in 0..12 {
            let (a, far) = (self.rng.between(0.0, 6.28), self.rng.between(130.0, 190.0));
            let p = self.me.p + v3(a.cos() * far, 0.0, a.sin() * far);
            if self.comes(b, p, night) {
                return;
            }
        }
    }

    /// Puts a lot of them somewhere wild where nobody looks.
    fn comes(&mut self, b: Band, p: V3, night: bool) -> bool {
        let Some(g) = &self.layer.ground else { return false };
        let kit = b.who.kit();
        if p.x < 40.0 || p.z < 40.0 || p.x > NX as f32 - 40.0 || p.z > NZ as f32 - 40.0 || !g.is_wild(p.x, p.z, 66.0) {
            return false;
        }
        let ahead = self.look().flat().unit().dot((p - self.me.p).flat().unit()) > 0.4;
        let n = self.rng.int(b.n.0, b.n.1 + 1);
        let spots: Vec<V3> = (0..n).filter_map(|k| stand(&self.site.w, g, p + v3((k % 2) as f32 * 14.0, 0.0, (k / 2) as f32 * 14.0), kit.r + 0.5, kit.h)).collect();
        if spots.is_empty() || ahead && self.site.w.sees(self.head(), spots[0] + V3::UP * 9.0) {
            return false;
        }
        let grand = self.strong > 1 && self.rng.chance(0.1);
        for (k, &p) in spots.iter().enumerate() {
            self.spawn(b.who, p);
            let f = self.fresh.last_mut().unwrap();
            // By night they come because someone is out there.
            f.awake = night && !b.who.tame();
            let big = crate::kinds::kit_of(b.who, true);
            if k == 0 && grand && self.site.w.free(p + v3(-big.r, 0.2, -big.r), p + v3(big.r, big.h, big.r)) {
                f.grow();
            }
        }
        true
    }
}

/// Whether a cell, from the middle of its foot, belongs to a mound.
pub fn in_mound(x: i32, y: i32, z: i32) -> bool {
    let (r, h) = (MOUND.0 as f32 + 0.5, MOUND.1 as f32);
    let d = (x as f32 / r).powi(2) + (z as f32 / r).powi(2);
    d < 1.0 && (y as f32) < h * (1.0 - d).sqrt()
}

/// Turns a bowl of ground into mud, level with `c`.
pub fn pool(w: &mut Cells, c: Cell, wide: i32, deep: i32) {
    for z in -wide..=wide {
        for x in -wide..=wide {
            let d = (x * x + z * z) as f32 / (wide * wide) as f32;
            if d >= 1.0 {
                continue;
            }
            for y in -((deep as f32 * (1.0 - d)) as i32).max(1)..9 {
                let at = [c[0] + x, c[1] + y, c[2] + z];
                if y < 0 && firm(w.get(at)) {
                    w.set(at, QUICKSAND);
                } else if y >= 0 && w.get(at) != AIR {
                    w.set(at, AIR);
                }
            }
        }
    }
}
