//! Who is against the player: what they are, how they get about and what they do
//! when they arrive. Every blow is announced by a pose held for a while.

use crate::actor::*;
use crate::arms::*;
use crate::bodies::*;
use crate::cells::*;
use crate::figure::{self, Pose};
use crate::gen::{LAST, PIT};
use crate::limp::Limp;
use crate::maths::*;
use crate::relics::Relic;
use crate::run::*;
use crate::shots::*;
use crate::site::*;
use crate::stuff::*;
use crate::stalls::Loot;
use crate::tricks::Effect;
pub use crate::kinds::{kit_of, odds, Elite, Kind, Kit, ELITES, FIENDS, KINDS};

/// What somebody is hurt by.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blow {
    Blade,
    Shot,
    Boom,
    Rubble,
    /// What follows from a blow, or is no weapon: sparks, bursts, echoes.
    Edge,
    /// Fire, acid and thorns, which push nobody.
    Spark,
}

/// What it is about to do, or does.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Move {
    Hit,
    Shoot,
    Hop,
    Fuse,
    Throw,
    Charge,
    Slam,
    Ring,
    Globs,
    Cut(u8),
    Raise,
    Fan,
    // The others': see `crew.rs`.
    Leap,
    Web,
    Drop,
    Dash,
    Erupt,
    Heal,
    Orb,
    Shards,
    Nova,
    Spores,
    Darts,
    Ram,
    Jolt,
    Gust,
    Clods,
    Slash(u8),
    Pounce,
    Beam,
    Tremor,
    Stomp,
    Rush,
    Stab(u8),
    /// A husk in a heap, about to get up again.
    Heap,
    // And those of the greatest: see `lords.rs`.
    Flop,
    Gulp,
    Spit,
    Surge,
    Lay,
    Climb,
    Breach,
    Rear,
    Press,
    Flames,
    Gears,
    Sparks,
    Hounds,
    Vent,
}

/// How it gets about just now.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Walk,
    Fly,
    /// Along the ceiling.
    Hang,
    /// Through walls as well.
    Drift,
    /// Below the floor, where nothing reaches it.
    Under,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Go,
    Wind(Move),
    Do(Move),
    Rest,
    Dazed,
}

pub struct Foe {
    pub id: u32,
    pub kind: Kind,
    pub a: Actor,
    pub yaw: f32,
    pub hp: f32,
    pub most: f32,
    pub awake: bool,
    pub state: State,
    /// Ticks spent in this state, and how many it lasts.
    pub t: u32,
    pub lasts: u32,
    /// Ticks for which it burns, is slowed, is raw from acid, and shows a hit.
    pub burn: u32,
    pub chill: u32,
    pub raw: u32,
    pub poison: u32,
    pub shock: u32,
    pub bleed: u32,
    /// Ticks for which it can't do anything, and the next good blow does double.
    pub frozen: u32,
    pub flash: u32,
    /// Until it may shoot or do something great again.
    pub wait: u32,
    pub walk: f32,
    pub pace: f32,
    pub stretch: f32,
    /// Which way a charge goes, or where something is aimed at.
    pub at: V3,
    /// Already hit somebody with this blow.
    pub(crate) hit: bool,
    pub(crate) turn: u32,
    /// When it last saw the player.
    pub(crate) seen: u32,
    pub phase: u32,
    pub great: bool,
    pub elite: Option<Elite>,
    pub mode: Mode,
    /// Ticks for which it is faster than usual.
    pub haste: u32,
    /// Counts whatever its kind counts, and ticks since it last changed that.
    pub tally: u32,
    pub since: u32,
    /// Where it came into the world.
    pub home: V3,
    /// Who was raised by somebody and is worth nothing.
    pub raised: bool,
    pub gone: bool,
    /// The tick in which a press last came down on it.
    pub pressed: u32,
    /// Of those in the open country: how long something is on its mind, what it
    /// carries, and a place it thinks of.
    pub mood: u32,
    pub load: u32,
    pub mark: V3,
    pub limp: Limp,
}

impl Foe {
    pub fn new(kind: Kind, p: V3, yaw: f32, id: u32, depth: u32) -> Foe {
        let k = kind.kit();
        let mut a = Actor::new(p, k.r, k.h);
        let mode = match kind {
            Kind::Wraith | Kind::Link => Mode::Drift,
            Kind::Spider | Kind::Sentry => Mode::Hang,
            Kind::Burrower | Kind::Scarab | Kind::Worm | Kind::Wight | Kind::Skate => Mode::Under,
            k if k.flies() => Mode::Fly,
            _ => Mode::Walk,
        };
        a.flies = mode != Mode::Walk;
        // Later visits by the same three are tougher by the layer, as all are.
        let most = k.hp * toughness(depth);
        Foe {
            id, kind, a, yaw, hp: most, most, awake: false, state: State::Go, t: 0, lasts: 0, burn: 0, chill: 0, raw: 0, poison: 0, shock: 0, bleed: 0, frozen: 0, flash: 0,
            wait: 60 + id * 17 % 80, walk: id as f32, pace: 0.0, stretch: 1.0, at: V3::ZERO, hit: false, turn: id, seen: 0, phase: 0, raised: false, gone: false,
            great: false, elite: None, mode, haste: 0, tally: 0, since: 0, home: p, pressed: 0, mood: 0, load: 0, mark: V3::ZERO, limp: Limp::default(),
        }
    }

    /// A great one of its kind, if there is one.
    pub fn grow(&mut self) {
        if self.kind.great().is_none() {
            return;
        }
        let was = self.kit().hp;
        self.great = true;
        let k = self.kit();
        self.most *= k.hp / was;
        self.hp = self.most;
        (self.a.r, self.a.h) = (k.r, k.h);
    }

    pub fn set_apart(&mut self, e: Elite) {
        self.elite = Some(e);
        self.most *= e.health();
        self.hp = self.most;
    }

    /// Its numbers.
    pub fn kit(&self) -> Kit {
        kit_of(self.kind, self.great)
    }

    /// Either of two, for a great one and any other.
    pub(crate) fn if_great<T>(&self, great: T, other: T) -> T {
        if self.great { great } else { other }
    }

    /// Whether a press has only just hit it.
    pub fn crushed(&self, tick: u32) -> bool {
        self.pressed > 0 && tick < self.pressed + 24
    }

    /// Nobody sees it, and nothing gets at it.
    pub fn hidden(&self) -> bool {
        self.mode == Mode::Under
    }

    pub(crate) fn go_by(&mut self, m: Mode) {
        self.mode = m;
        self.a.flies = m != Mode::Walk;
        self.since = 0;
    }

    /// Does what it does over again in this many ticks.
    fn heavy(&self) -> bool {
        self.great || self.kit().weight >= 3.0
    }

    /// Out of what it was doing, for a while. Great ones shrug that off.
    pub fn stun(&mut self, n: u32) {
        if self.kind.boss() || self.kind.thing() || self.hp <= 0.0 || matches!(self.state, State::Do(Move::Heap)) {
            return;
        }
        let n = if self.heavy() { n / 2 } else { n };
        if self.mode == Mode::Hang && self.kind != Kind::Sentry {
            self.go_by(Mode::Walk);
        }
        if self.state != State::Dazed || self.lasts - self.t < n {
            self.to(State::Dazed, n);
        }
    }

    /// Puts `n` ticks of what lingers on it. Burning is kept at the longest dose;
    /// everything else adds up.
    pub fn ail(&mut self, e: Effect, n: u32) {
        if self.kind.immune(e) || self.hp <= 0.0 {
            return;
        }
        let most = 900;
        match e {
            Effect::Burn => {
                self.chill = 0;
                self.burn = self.burn.max(n);
            }
            Effect::Chill => {
                self.burn = 0;
                self.chill = (self.chill + n).min(most);
                if self.chill >= 240 && self.frozen == 0 {
                    // Bosses only freeze for a moment.
                    (self.chill, self.frozen) = (60, if self.kind.boss() { 30 } else { 100 });
                }
            }
            Effect::Poison => self.poison = (self.poison + n).min(most),
            Effect::Shock => self.shock = (self.shock + n).min(most),
            Effect::Bleed => self.bleed = (self.bleed + n).min(most),
            Effect::Raw => self.raw = self.raw.max(n),
        }
    }

    pub(crate) fn to(&mut self, s: State, lasts: u32) {
        (self.state, self.t, self.lasts, self.hit) = (s, 0, lasts, false);
    }

    pub(crate) fn head(&self) -> V3 {
        self.a.p + V3::UP * (self.a.h * 0.85)
    }

    pub(crate) fn ahead(&self) -> V3 {
        V3::looking(self.yaw, 0.0)
    }

    /// Whether its shield is up and faces what comes with `v`.
    fn shields(&self, v: V3) -> bool {
        self.kind == Kind::Guard && !matches!(self.state, State::Dazed | State::Do(_) | State::Rest) && self.ahead().dot(v.flat().unit()) < -0.35
    }

    pub fn pose(&self) -> Pose {
        let mut q = self.stands();
        q.roll += self.limp.lean();
        q
    }

    fn stands(&self) -> Pose {
        let mut q = Pose::at(self.a.p, self.yaw);
        q.walk = self.walk;
        q.pace = self.pace;
        q.stretch = self.stretch;
        q.size = self.kit().r / self.kind.kit().r;
        q.lean = self.pace * 0.12;
        let k = if self.lasts > 0 { (self.t as f32 / self.lasts as f32).min(1.0) } else { 0.0 };
        match self.kind {
            Kind::Bat => q.flap = (self.walk * 3.0).sin() * 0.8,
            Kind::Slime | Kind::Golem | Kind::Brute | Kind::Smelter | Kind::Warden => {}
            Kind::Archer => (q.right, q.wrist) = (0.7, 1.57),
            Kind::Guard => (q.right, q.left, q.wrist) = (0.9, 0.75, 0.75),
            Kind::Bomber | Kind::Imp | Kind::Skeleton | Kind::King => q.right = 0.4,
            k0 if k0.wild() => return self.wild_pose(q, k),
            _ => return self.pose_crew(q, k),
        }
        match self.state {
            State::Wind(m) => {
                let e = (k * 1.6).min(1.0);
                match (self.kind, m) {
                    (Kind::Slime, _) => q.stretch = 1.0 - 0.45 * e,
                    (Kind::Bat, _) => q.lean = -0.6 * e,
                    (Kind::Archer, _) => (q.right, q.left) = (1.5, 1.45),
                    (Kind::Guard, _) => (q.right, q.left, q.lean) = (0.3 + e, 0.4, -0.25 * e),
                    (Kind::Bomber, _) => {
                        (q.right, q.left) = (2.8, 2.8);
                        q.stretch = 1.0 + 0.12 * (self.t as f32 * 0.9).sin();
                    }
                    (_, Move::Charge) => (q.lean, q.right, q.wrist) = (0.7 * e, 1.4, 0.0),
                    (_, Move::Hit | Move::Cut(_)) if matches!(self.kind, Kind::Warden | Kind::King) => (q.right, q.across, q.wrist) = (1.4, -1.6 * e, 0.4),
                    (_, Move::Raise | Move::Globs | Move::Fan | Move::Ring | Move::Slam) => {
                        (q.right, q.left, q.lean) = (0.4 + 2.5 * e, 2.9 * e, -0.2 * e);
                        q.wrist = 0.3;
                    }
                    (Kind::Brute | Kind::Golem | Kind::Smelter, _) => (q.right, q.left, q.lean) = (2.9 * e, 2.9 * e, -0.2 * e),
                    _ => (q.right, q.wrist, q.lean) = (0.4 + 2.4 * e, 1.0, -0.15 * e),
                }
            }
            State::Do(m) => match (self.kind, m) {
                (Kind::Slime, _) => q.stretch = 1.25,
                (_, Move::Charge) => (q.lean, q.right, q.wrist) = (0.6, 1.4, 0.0),
                (_, Move::Hit | Move::Cut(_)) if matches!(self.kind, Kind::Warden | Kind::King) => (q.right, q.across, q.wrist) = (1.4, -1.6 + 3.2 * k, 0.1),
                (Kind::Guard, _) => (q.right, q.wrist, q.lean) = (1.5, 0.1, 0.35),
                (Kind::Archer, _) => (q.right, q.left) = (1.5, 0.6),
                _ => (q.right, q.left, q.lean) = (0.6, 0.6, 0.45),
            },
            State::Rest => q.lean += 0.35 * (1.0 - k),
            State::Dazed => {
                q.roll = (self.t as f32 * 0.35).sin() * 0.15;
                q.look = -0.5;
                (q.right, q.left) = (0.2, 0.0);
            }
            State::Go => {}
        }
        q
    }
}

impl Run {
    pub(crate) fn grade(&self, of: f32) -> f32 {
        of * sting(self.strong)
    }

    /// Hurts a foe. False if nothing came of it.
    pub fn strike(&mut self, i: usize, harm: f32, v: V3, by: Blow) -> bool {
        if self.foes[i].kind == Kind::Link {
            // Hard all along, but for the end of its tail.
            let soft = self.foes[i].tally + 1 >= self.links();
            let Some(head) = self.foes.iter().position(|f| f.kind == Kind::Worm) else { return false };
            self.foes[i].flash = 6;
            self.through = Some(if soft { 1.0 } else { 0.3 });
            let hurt = self.strike(head, harm, V3::ZERO, by);
            self.through = None;
            return hurt;
        }
        let f = &mut self.foes[i];
        if f.hp <= 0.0 || harm <= 0.0 || f.hidden() && self.through.is_none() || f.gone {
            return false;
        }
        let mine = matches!(by, Blow::Blade | Blow::Shot);
        if mine && f.awake && f.shields(v) && self.hero.class != Class::Hammer {
            let p = f.a.mid() + f.ahead() * 5.0;
            f.a.v += v * 0.25;
            self.cue(Cue::Clang(p));
            return false;
        }
        let mut harm = harm;
        let mut twice = false;
        if mine {
            // From behind their backs.
            if !f.awake {
                harm *= 1.5;
            }
            (harm, twice) = self.reckon(i, harm);
        }
        let f = &mut self.foes[i];
        if by != Blow::Spark {
            if f.shock > 0 {
                harm *= 1.2;
            }
            if f.kind.boss() || f.kit().weight >= 3.0 {
                harm *= 1.0 + worth::GIANT * self.hero.boon(Boon::Giant);
            }
        }
        harm *= match (f.kind, by) {
            (Kind::Golem, Blow::Blade | Blow::Shot) if self.hero.class != Class::Hammer && self.hero.class != Class::Pick => 0.6,
            (Kind::Golem | Kind::Juggernaut, Blow::Rubble) => 1.7,
            (Kind::Smelter, Blow::Spark) if f.poison + f.bleed == 0 => 0.0,
            // Glowing, it shrugs off half. Wet or worn out, it doesn't.
            (Kind::Smelter, _) if f.chill == 0 && !matches!(f.state, State::Rest | State::Dazed) => 0.6,
            _ => 1.0,
        };
        harm *= self.plates(i, v, by);
        let f = &mut self.foes[i];
        if f.kind.boss() && matches!(by, Blow::Rubble | Blow::Boom) {
            // So that one roof isn't all it takes.
            harm = harm.min(f.most * 0.12);
        }
        if f.raw > 0 {
            harm *= 1.3;
        }
        if harm <= 0.0 {
            return false;
        }
        let waked = !f.awake;
        f.awake = true;
        let had = f.hp;
        f.hp -= harm;
        if f.hp <= 0.0 && f.gets_up(harm) {
            self.cue(Cue::Wind(self.foes[i].a.mid(), Kind::Husk));
            return true;
        }
        if self.foes[i].hp <= 0.0 && self.regraves(i, harm) {
            return true;
        }
        let f = &mut self.foes[i];
        f.flash = 6;
        let heavy = f.kit().weight;
        if by != Blow::Spark {
            f.a.v += v * (0.8 / heavy);
            if f.a.v.y > 20.0 {
                f.a.ground = false;
            }
            (f.limp.struck, f.limp.hard, f.limp.by) = (self.tick, harm / f.most, Some(by));
            // A blow that takes a good share of it stops what it was doing.
            if harm > f.most * 0.16 / heavy.max(1.0).sqrt() && !f.heavy() && f.kind != Kind::Bomber || harm > f.most * 0.3 {
                f.stun(18);
            }
        }
        if mine {
            self.imbue(i, harm.min(had));
        }
        let f = &self.foes[i];
        let (p, dead) = (f.a.mid(), f.hp <= 0.0);
        if by != Blow::Spark || harm > 1.0 {
            self.cue(Cue::Hit(p, harm, twice));
        }
        if waked {
            self.rouse(p, i);
        }
        if dead {
            self.slay(i, v);
        } else if self.foes[i].kind == Kind::Slime && by == Blow::Blade {
            self.site.w.splash(p, 1.6, ACID, 60);
        }
        true
    }

    /// One noticed, and so do those next to it.
    fn rouse(&mut self, p: V3, i: usize) {
        let k = self.foes[i].kind;
        if k.tame() {
            return;
        }
        self.cue(if k.boss() { Cue::Roar(p, k) } else { Cue::Wake(p, k) });
        for f in &mut self.foes {
            // A whole pack hears a howl.
            let far = if k == Kind::Wolf && f.kind == k { 120.0 } else { 42.0 };
            if !f.awake && !f.kind.boss() && !f.kind.tame() && f.kind != Kind::Wight && (f.a.mid() - p).len() < far && (far > 100.0 || self.site.w.sees(p, f.a.mid())) {
                f.awake = true;
            }
        }
    }

    pub(crate) fn slay(&mut self, i: usize, v: V3) {
        let f = &mut self.foes[i];
        f.gone = true;
        let (p, kind, raised, most) = (f.a.mid(), f.kind, f.raised, f.most);
        let v = f.a.v * 0.5 + v * 0.4;
        self.cue(Cue::Slain(p, kind));
        self.passing(i);
        let fig = figure::foe(kind);
        if kind == Kind::Wisp {
            self.site.w.splash(p, 3.0, ASH, 60);
        } else if kind == Kind::Slime || kind == Kind::Glutton {
            self.site.w.splash(p, 3.4, ACID, 150);
        } else {
            let gilt = self.hero.owns(Relic::Midas) && !raised;
            self.leave_doll(i, v.at_most(150.0), gilt);
            if matches!(kind, Kind::Imp) {
                self.site.w.splash(p, 3.0, FIRE, 140);
            } else if fig.mat == FLESH {
                self.site.w.splash(p, 2.6, BLOOD, 90);
            }
        }
        if kind == Kind::Bomber && self.foes[i].state != State::Do(Move::Fuse) {
            // What it carried is still lit.
            self.site.boom(p, 16.0, 26.0 * sting(self.strong), true, 26);
        }
        self.splinter(p);
        if kind.thing() {
            return;
        }
        if self.foes[i].load > 0 && kind == Kind::Crow {
            // It drops what it took.
            let n = self.foes[i].load;
            self.pay_out(p, n);
        }
        self.count_kill(kind);
        if kind.tame() {
            return self.feast(kind, p);
        }
        self.hero.kills += 1;
        self.kindle(p);
        if self.hero.boon(Boon::Leech) > 0.0 && !raised {
            self.hero.hp = (self.hero.hp + worth::LEECH * self.hero.boon(Boon::Leech)).min(self.hero.most());
        }
        self.arm.streak.push(360);
        if !raised {
            self.all_learn(most.min(220.0) * (1.0 + 0.25 * (self.strong - 1) as f32) / toughness(self.strong).max(1.0));
            self.leave_behind(i, p);
        }
        if kind.boss() {
            self.open_way();
            for f in &mut self.foes {
                if f.raised {
                    f.hp = 0.0;
                    f.gone = true;
                }
            }
            // Everybody has a boon for it.
            self.each(|r| {
                r.shake += 4.0;
                r.hero.owed += 1;
            });
            if kind == Kind::King && self.depth == LAST {
                self.phase = Phase::Won(0);
            }
        }
    }

    /// What the dead leave: hearts, coins, now and then a tool, and bosses a mod.
    fn leave_behind(&mut self, i: usize, p: V3) {
        let f = &self.foes[i];
        let (kind, great, elite) = (f.kind, f.great, f.elite.is_some());
        let luck = worth::LUCK.1 as f32 * 0.01 * self.hero.boon(Boon::Luck);
        let boss = kind.boss();
        for _ in 0..if boss { 5 } else { self.rng.chance(0.22 + luck) as i32 } {
            self.spill(p, Loot::Heart);
        }
        let worth = if boss { 60.0 } else { 2.0 + kit_of(kind, great).hp * 0.05 } * if elite || kind == Kind::Mimic { 2.5 } else { 1.0 } * (1.0 + 0.18 * (self.strong - 1) as f32);
        let coins = (worth * self.rng.between(0.5, 1.3)) as u32;
        if boss || great || elite || self.rng.chance(0.6 + luck) {
            self.pay_out(p, coins.max(1));
        }
        if boss || elite && self.rng.chance(0.45 + luck) {
            if let Some(m) = self.some_mod(if boss { Rarity::Rare } else { Rarity::Common }) {
                self.spill(p, Loot::Mod(m));
            }
        }
        if boss || self.rng.chance(if elite || great { 0.3 } else { 0.03 } + luck) {
            let t = self.some_tool(&[]);
            self.spill(p, Loot::Tool(t));
        }
    }

    pub(crate) fn learn(&mut self, xp: f32) {
        self.hero.xp += xp * (1.0 + worth::SCHOLAR * self.hero.boon(Boon::Scholar));
        while self.hero.xp >= need(self.hero.level) {
            self.hero.xp -= need(self.hero.level);
            self.hero.level += 1;
            self.hero.owed += 1;
            self.heal(self.hero.most() * HEAL);
            self.cue(Cue::Level);
            if crate::specials::TIERS[1..].contains(&self.hero.level) {
                self.cue(Cue::Tier(self.hero.class.tiers()[self.hero.tier()]));
            }
        }
    }

    /// Opens the way down.
    fn open_way(&mut self) {
        self.unseal();
        self.cue(Cue::Unsealed);
    }

    /// Opens the way down.
    pub(crate) fn unseal(&mut self) {
        self.sealed = false;
        let c = cell(self.layer.exit);
        let r = PIT as i32 + 2;
        for y in 1..c[1] + 3 {
            for z in c[2] - r..=c[2] + r {
                for x in c[0] - r..=c[0] + r {
                    if self.site.w.get([x, y, z]) == SEAL {
                        self.site.w.put(index([x, y, z]), AIR, 0);
                    }
                }
            }
        }
    }

    pub fn foes_act(&mut self) {
        self.winding = self.foes.iter().filter(|f| matches!(f.state, State::Wind(Move::Hit) | State::Do(Move::Hit))).count() as u32;
        self.hurting = self.foes.iter().filter(|f| f.hp < f.most * 0.75 && f.awake && !f.kind.boss() && !f.kind.thing()).map(|f| (f.a.p, f.id)).collect();
        self.places_raised = self.foes.iter().filter(|f| f.raised).count();
        self.places_brood = self.foes.iter().filter(|f| matches!(f.kind, Kind::Spider | Kind::Egg)).count();
        self.herd();
        let mut all = std::mem::take(&mut self.foes);
        let places: Vec<(V3, f32, u32)> = all.iter().map(|f| (f.a.p, f.a.r, f.id)).collect();
        // One at a time, with the others out of the way: nobody here hurts
        // another but by what falls, burns or goes off.
        let mut roused = Vec::new();
        for f in &mut all {
            self.face_near(f.a.mid());
            if self.acts(f, &places) {
                roused.push(f.id);
            }
        }
        for (p, id, share) in std::mem::take(&mut self.mends) {
            for f in all.iter_mut().filter(|f| f.id != id && f.hp > 0.0 && !f.kind.thing() && (f.a.p - p).len() < 95.0) {
                let k = if f.kind.boss() { 0.04 } else { share };
                f.hp = (f.hp + f.most * k).min(f.most);
                f.haste = 300;
                self.cues.push(Cue::Burst(f.a.mid(), 6.0, 0x60F090));
            }
        }
        self.face_lead();
        all.append(&mut self.fresh);
        self.foes = all;
        self.fed();
        for id in std::mem::take(&mut self.fallen) {
            if let Some(i) = self.foes.iter().position(|f| f.id == id && !f.gone) {
                self.slay(i, V3::ZERO);
            }
        }
        for id in roused {
            if let Some(i) = self.foes.iter().position(|f| f.id == id) {
                self.rouse(self.foes[i].a.mid(), i);
            }
        }
        self.suffering();
        self.face_lead();
        self.foes.retain(|f| !f.gone);
        self.mind_dolls();
    }

    /// What burning, acid and lava do to them.
    fn suffering(&mut self) {
        let k = brunt(self.strong);
        for i in 0..self.foes.len() {
            let f = &mut self.foes[i];
            for t in [&mut f.chill, &mut f.raw, &mut f.flash, &mut f.poison, &mut f.shock, &mut f.bleed, &mut f.frozen] {
                *t = t.saturating_sub(1);
            }
            let f = &mut self.foes[i];
            f.haste = f.haste.saturating_sub(1);
            if f.hidden() || f.kind == Kind::Link || f.mode == Mode::Drift && f.kind == Kind::Worm {
                (f.burn, f.poison) = (0, 0);
                continue;
            }
            if f.a.p.y < -8.0 {
                f.gone = true;
                f.hp = 0.0;
                continue;
            }
            // Each looks at where it stands four times a second.
            if (self.tick + f.id) % 15 != 0 {
                f.burn = f.burn.saturating_sub(1);
                continue;
            }
            let at = f.a.mid();
            self.face_near(at);
            let f = &mut self.foes[i];
            let hot = f.kind.immune(Effect::Burn) || f.elite == Some(Elite::Molten);
            let imp = matches!(f.kind, Kind::Imp | Kind::Smelter);
            let mut harm = 0.0;
            let w = &self.site.w;
            let (mut fire, mut acid) = (false, false);
            for (x, y, z) in [(0.0, 0.05, 0.0), (0.0, 0.4, 0.0), (0.8, 0.2, 0.8), (-0.8, 0.2, 0.8), (0.8, 0.2, -0.8), (-0.8, 0.2, -0.8)] {
                let m = w.get(cell(f.a.p + v3(x * f.a.r, y * f.a.h, z * f.a.r)));
                fire |= m == FIRE;
                acid |= m == ACID;
            }
            if f.a.liquid == LAVA && !hot {
                harm += 11.0;
                f.burn = 120;
            } else if f.a.wet > 0.3 && f.a.liquid != LAVA {
                f.burn = 0;
                if imp {
                    f.chill = 60;
                    harm += 1.5;
                }
            } else if fire && !hot {
                f.burn = f.burn.max(90);
            }
            if acid && !f.kind.immune(Effect::Raw) {
                harm += 1.6;
                f.raw = f.raw.max(90);
            }
            let h = &self.hero;
            if f.poison > 0 {
                harm += 1.25 * h.blight(Mod::Venom);
            }
            if f.bleed > 0 {
                harm += if f.a.v.flat().len() > 10.0 { 2.2 } else { 1.0 } * h.blight(Mod::Serrated);
            }
            if f.burn > 0 && !hot {
                harm += 1.5 * h.blight(Mod::Flaming);
                f.burn -= 1;
            }
            if f.a.stuck > 40 && matches!(f.mode, Mode::Walk | Mode::Fly) && !f.kind.thing() {
                harm += 3.0;
            }
            if harm > 0.0 {
                self.strike(i, harm * k, V3::ZERO, Blow::Spark);
            }
        }
    }

    /// Returns true if it has just noticed the player.
    fn acts(&mut self, f: &mut Foe, places: &[(V3, f32, u32)]) -> bool {
        if f.gone {
            return false;
        }
        let kit = f.kit();
        let (feet, me) = self.prey();
        let to = me - f.a.mid();
        let far = to.len();
        f.t += 1;
        f.turn += 1;
        f.wait = f.wait.saturating_sub(1);
        f.since += 1;
        if f.kind.thing() {
            return self.lies(f);
        }
        if self.sprawls(f) {
            return false;
        }
        let still = f.a.ground || f.mode != Mode::Walk;
        let alive = self.phase == Phase::Play;
        // Those who are far off don't do anything until something moves them.
        let near = f.kind.wild() && far < 270.0;
        if !f.awake && f.turn % 8 != 0 && still && !near {
            return false;
        }
        let sees = if f.turn % 8 == 0 {
            let s = alive && far < if self.layer.twist == crate::dens::Twist::Dark && !f.awake { 95.0 } else { 200.0 } && self.site.w.sees(f.head(), feet + V3::UP * 11.0);
            if s {
                f.seen = f.turn;
            }
            s
        } else {
            f.turn - f.seen < 8 && f.seen > 0
        };
        let mut noticed = false;
        if !f.awake && alive {
            let ahead = f.mode == Mode::Hang || f.ahead().dot(to.flat().unit()) > -0.2;
            let wakes = f.wakes(to, sees);
            if wakes.unwrap_or(sees && (far < 105.0 && ahead || far < 36.0) || far < 16.0 && f.kind != Kind::Bat) {
                f.awake = true;
                noticed = true;
                f.wait = f.wait.max(40);
            }
        }
        if !f.awake && (f.mode != Mode::Walk || f.a.ground && self.site.w.solid(f.a.p - V3::UP * 0.6)) {
            if !near {
                return noticed;
            }
        }
        if f.kind.wild() {
            self.wild_ticks(f);
        }
        let slow = if f.chill > 0 { 0.5 } else { 1.0 } * if f.a.wet > 0.4 { 0.6 } else { 1.0 }
            * if f.elite == Some(Elite::Swift) { 1.45 } else { 1.0 } * if f.haste > 0 { 1.4 } else { 1.0 };
        self.leaves_marks(f);
        // Chilled ones are slower in all they do.
        if f.chill > 0 && f.turn % 2 == 0 && !matches!(f.state, State::Dazed) {
            f.t -= 1;
        }
        let mut wish = V3::ZERO;
        let mut face = f.yaw;
        if f.frozen > 0 {
            f.t -= 1;
            f.a.v = v3(0.0, f.a.v.y, 0.0);
        } else if let State::Do(Move::Heap) = f.state {
            self.heaps(f);
        } else if near && !f.awake && matches!(f.state, State::Go) {
            (wish, face) = self.idles(f, to, far);
        } else if f.awake && alive {
            match f.state {
                State::Go => {
                    (wish, face) = self.goes(f, to, far, sees, places);
                    self.decides(f, to, far, sees);
                }
                State::Wind(m) => {
                    // It follows with its eyes for the first part, so stepping
                    // aside late enough is always an answer.
                    if f.t * 10 < f.lasts * 7 {
                        face = to.yaw();
                        f.at = me;
                    }
                    if f.kind.wild() {
                        self.wild_winds(f, m);
                    }
                    if m == Move::Fuse {
                        wish = to.flat().unit() * 0.75;
                    }
                    if f.t >= f.lasts && matches!(f.state, State::Wind(_)) {
                        self.does(f, m);
                    }
                }
                State::Do(m) => self.doing(f, m, &mut wish),
                State::Rest | State::Dazed => {
                    if f.t >= f.lasts {
                        f.to(State::Go, 0);
                    }
                }
            }
        }
        let turn = if f.kind.boss() { 0.09 } else { 0.14 } * slow;
        f.yaw += turn_to(f.yaw, face).clamp(-turn, turn);
        // --------------------------------------------------------------- moving
        if self.wild_holds(f) {
            return noticed;
        }
        let near = Near::new(&self.site.w, &self.site.bodies.list, f.a.mid(), f.a.h + 8.0);
        let mut gravity = self.falls();
        if matches!(f.mode, Mode::Drift | Mode::Under) {
            // Nothing is in its way.
            if !matches!(f.state, State::Do(_)) {
                f.a.v += (wish * (kit.speed * slow) - f.a.v) * 0.08;
            }
            f.a.p += f.a.v * DT;
            f.walk += 0.1;
            return noticed;
        } else if f.mode == Mode::Hang {
            let v = wish * (kit.speed * slow);
            f.a.v += (v3(v.x, 50.0, v.z) - f.a.v) * 0.15;
            gravity = 0.0;
            f.walk += f.a.v.flat().len() * DT * 0.3;
        } else if f.mode == Mode::Fly {
            let v = wish * (kit.speed * slow);
            if !matches!(f.state, State::Dazed | State::Do(Move::Hop | Move::Drop | Move::Flop)) {
                f.a.v += (v - f.a.v) * 0.08;
            }
            gravity = if f.state == State::Dazed { GRAVITY * 0.5 } else { 0.0 };
            f.walk += 0.16;
        } else {
            let v = wish * (kit.speed * slow);
            let grip = if f.a.ground { 0.18 } else { 0.03 };
            f.a.v.x += (v.x - f.a.v.x) * grip;
            f.a.v.z += (v.z - f.a.v.z) * grip;
            if f.a.wet > 0.5 && f.a.liquid != LAVA {
                gravity *= 0.2;
                f.a.v.y = f.a.v.y * 0.92 + 1.6;
            }
            let speed = f.a.v.flat().len();
            f.walk += speed * DT * (2.4 / f.a.h.max(8.0)).max(0.1);
            f.pace += ((speed / 40.0).min(1.0) * f.a.ground as u32 as f32 - f.pace) * 0.2;
        }
        if f.kind == Kind::Engine {
            f.a.v = v3(0.0, f.a.v.y, 0.0);
        }
        f.a.go(&near, gravity, DT);
        if f.a.landed > 150.0 {
            // They fall as hard as anybody.
            let harm = (f.a.landed - 120.0) * 0.5 * brunt(self.strong);
            f.hp = (f.hp - harm).max(0.5);
        }
        if f.kind == Kind::Slime {
            let to = if f.a.ground { 1.0 } else { 1.0 + (f.a.v.y / 200.0).clamp(-0.1, 0.3) };
            f.stretch += (to - f.stretch) * 0.3;
            if f.a.landed > 30.0 {
                f.stretch = 0.6;
            }
        }
        // Great ones go through what is in their way.
        if f.a.bumped.is_some() && f.awake && (f.kind.boss() || f.kind == Kind::Brute || f.kind == Kind::Juggernaut) && f.turn % 10 == 0 && wish.len2() > 0.1 {
            let p = f.a.mid() + wish.unit() * f.a.r;
            self.site.dig(p, f.a.r + 3.0, if f.kind.boss() { 3 } else { 2 });
            self.site.shove(p, f.a.r + 5.0, wish.unit() * 60.0, false);
        }
        noticed
    }

    /// Where it wants to go and where it looks.
    fn goes(&mut self, f: &mut Foe, to: V3, far: f32, sees: bool, places: &[(V3, f32, u32)]) -> (V3, f32) {
        let flat = to.flat();
        let mut wish;
        if f.kind.wild() {
            if let Some(own) = self.wild_goes(f, to, far, sees) {
                return own;
            }
        }
        if let Some(own) = self.crew_goes(f, to, far, sees) {
            return own;
        }
        if f.kind == Kind::Bat {
            // Round about, a little above.
            let side = flat.unit().cross(V3::UP) * ((f.turn as f32 * 0.02 + f.id as f32).sin() * 1.2);
            let up = V3::UP * ((self.me.p.y + 15.0 - f.a.p.y) * 0.06 + (f.turn as f32 * 0.09).sin() * 0.4);
            wish = (flat.unit() * ((flat.len() - 24.0) * 0.06).clamp(-1.0, 1.0) + side + up).at_most(1.0);
            if !sees {
                if let Some((p, _)) = self.nav.next(f.a.p - V3::UP * 6.0) {
                    wish = (p + V3::UP * 9.0 - f.a.p).at_most(1.0);
                } else {
                    wish = V3::ZERO;
                }
            }
            return (wish, to.yaw());
        }
        let keeps = match f.kind {
            Kind::Archer => 62.0,
            Kind::Imp => 48.0,
            Kind::Shaman | Kind::Gravecaller => 66.0,
            Kind::Frost => 54.0,
            _ => 0.0,
        };
        let mut face = to.yaw();
        let reach = f.kit().reach;
        let near = if keeps > 0.0 { keeps } else { reach.min(26.0) * 0.62 + f.a.r };
        if sees && to.y.abs() < 14.0 && far < near {
            wish = if keeps > 0.0 && far < keeps * 0.6 { -flat.unit() * 0.8 } else { V3::ZERO };
            // Not backwards over an edge.
            if wish.len2() > 0.0 && !self.site.w.solid(f.a.p + wish.unit() * 6.0 - V3::UP * 5.0) {
                wish = V3::ZERO;
            }
        } else if let Some((p, jump)) = self.nav.next(f.a.p) {
            wish = (p - f.a.p).flat().unit();
            if !sees {
                face = wish.yaw();
            }
            if (jump || f.a.bumped.is_some()) && f.a.ground && f.kind != Kind::Slime {
                let up = (p.y - f.a.p.y).max(6.0).min(16.0);
                f.a.v.y = (2.0 * GRAVITY * (up + 2.5)).sqrt();
                f.a.ground = false;
            }
        } else if sees {
            wish = flat.unit();
            // No way over there, so not over the edge either.
            if f.a.ground && !(0..5).any(|k| self.site.w.solid(f.a.p + wish * (f.a.r + 4.0) - V3::UP * (k as f32 * 4.0 + 1.0))) {
                wish = V3::ZERO;
            }
        } else {
            wish = V3::ZERO;
        }
        // Room for the others.
        for &(p, r, id) in places {
            let d = (f.a.p - p).flat();
            let l = d.len();
            if id != f.id && l < f.a.r + r + 2.0 && (p.y - f.a.p.y).abs() < 14.0 {
                wish += d.unit() * 0.7;
            }
        }
        (wish.at_most(1.0), face)
    }

    /// Whether it does something now.
    fn decides(&mut self, f: &mut Foe, to: V3, far: f32, sees: bool) {
        let kit = f.kit();
        let off = if self.tricks.decoy.is_some() { (far - 3.0).max(0.0) } else { self.me.off(f.a.mid()) } - f.a.r;
        let level = to.y.abs() < kit.h * 0.7 + 7.0;
        let wind = |f: &mut Foe, run: &mut Run, m: Move, t: u32| {
            f.to(State::Wind(m), t);
            f.at = run.prey().1;
            run.cue(Cue::Wind(f.a.mid(), f.kind));
        };
        // Whoever is slowly followed by many should not be hit by all at once.
        let room = self.winding < 2;
        if f.kind.wild() {
            return self.wild_decides(f, to, far, off, level && sees && room, sees);
        }
        let rng = self.rng.f();
        match f.kind {
            Kind::Slime => {
                if f.a.ground && f.t > 22 {
                    let m = if sees && far < 48.0 && room { 18 } else { 9 };
                    f.to(State::Wind(Move::Hop), m);
                }
            }
            Kind::Bat => {
                if sees && far < 42.0 && f.wait == 0 {
                    f.wait = 100 + (rng * 60.0) as u32;
                    wind(f, self, Move::Hop, kit.wind);
                }
            }
            Kind::Archer | Kind::Imp => {
                if sees && far < kit.reach && f.wait == 0 {
                    f.wait = 105 + (rng * 60.0) as u32;
                    wind(f, self, Move::Shoot, kit.wind);
                }
            }
            Kind::Bomber => {
                if sees && far < 24.0 {
                    wind(f, self, Move::Fuse, 46);
                }
            }
            Kind::Skeleton | Kind::Guard | Kind::Brute => {
                if off < kit.reach * 0.75 && level && sees && room {
                    self.winding += 1;
                    wind(f, self, Move::Hit, kit.wind);
                }
            }
            Kind::Golem => {
                if off < kit.reach * 0.75 && level && sees && room {
                    self.winding += 1;
                    wind(f, self, Move::Hit, kit.wind);
                } else if sees && far > 36.0 && far < 140.0 && f.wait == 0 {
                    f.wait = 200;
                    wind(f, self, Move::Throw, 48);
                }
            }
            Kind::Warden | Kind::Smelter | Kind::King => {
                let hurt = f.hp / f.most;
                let phase = (hurt < 0.66) as u32 + (hurt < 0.33) as u32;
                if phase > f.phase {
                    f.phase = phase;
                    f.wait = 0;
                    self.cue(Cue::Roar(f.a.mid(), f.kind));
                }
                let haste = 1.0 - 0.13 * phase as f32;
                let t = |n: u32| (n as f32 * haste) as u32;
                if off < kit.reach * 0.7 && level && sees && rng < 0.75 {
                    let m = if f.kind == Kind::King { Move::Cut(phase as u8) } else { Move::Hit };
                    return wind(f, self, m, t(kit.wind));
                }
                if f.wait > 0 || !sees {
                    return;
                }
                f.wait = t(150 + (rng * 70.0) as u32);
                let pick = self.rng.int(0, 3);
                let m = match (f.kind, pick) {
                    (Kind::Warden, 0) | (Kind::Warden, 1) if far > 30.0 => Move::Charge,
                    (Kind::Warden, _) => Move::Slam,
                    (Kind::Smelter, 0) => Move::Ring,
                    (Kind::Smelter, 1) if far < 50.0 => Move::Slam,
                    (Kind::Smelter, _) => Move::Globs,
                    (_, 0) if self.foes.len() < 40 && phase > 0 => Move::Raise,
                    (_, 1) => Move::Cut(phase as u8),
                    _ => Move::Fan,
                };
                wind(f, self, m, t(48));
            }
            _ => self.crew_decides(f, to, far, off, level && sees && room, sees),
        }
    }

    /// The moment a blow lands or something flies off.
    fn does(&mut self, f: &mut Foe, m: Move) {
        let kit = f.kit();
        let me = self.prey().1;
        let harm = self.grade(kit.dmg);
        let ahead = f.ahead();
        if f.kind.wild() {
            return self.wild_does(f, m, harm);
        }
        match m {
            Move::Hit => {
                f.to(State::Do(Move::Hit), if f.kind.boss() { 12 } else { 8 });
                self.cue(Cue::Slam(f.a.mid() + ahead * kit.reach * 0.6));
                self.reaches(f, kit.reach, 0.95, harm, kit.by);
                let p = f.a.p + ahead * (kit.reach * 0.75);
                match f.kind {
                    Kind::Skeleton => {
                        self.site.dig(f.a.mid() + ahead * 13.0, 2.2, 1);
                    }
                    Kind::Warden | Kind::King | Kind::Smelter | Kind::Glutton => {
                        let mid = f.a.p + V3::UP * 11.0;
                        self.site.slice(mid, ahead, V3::UP, kit.reach + 4.0, 2);
                        self.site.shove(mid + ahead * 16.0, 16.0, ahead * 90.0, false);
                    }
                    // Craters.
                    Kind::Brute | Kind::Golem => {
                        self.site.dig(p + V3::UP, 6.0, 3);
                        self.site.knock(p, 12.0);
                        self.site.shove(p, 13.0, ahead * 60.0 + V3::UP * 50.0, false);
                        self.shake += 1.2 * (1.0 - (p - me).len() / 90.0).max(0.0);
                        if f.great && f.kind == Kind::Golem {
                            self.bring_down(3);
                        } else if f.great {
                            self.ripple(f.a.p, ahead, 4);
                        }
                    }
                    _ => {}
                }
            }
            Move::Shoot => {
                f.to(State::Rest, 24);
                let from = f.a.p + V3::UP * 10.0 + ahead * 4.0;
                // Where the player will be, more or less.
                let lead = self.me.v.flat() * ((me - from).len() / 190.0 * self.rng.between(0.2, 0.8));
                // Great ones send three at once.
                for k in f.if_great(-1..=1, 0..=0) {
                    let v = if f.kind == Kind::Archer { lob(from, me + lead, 185.0, 0.35) } else { lob(from, me + lead * 0.8, 120.0, 0.45) };
                    let v = turn(v, k as f32 * 0.14);
                    self.shoot(from, v, if f.kind == Kind::Archer { Shell::Arrow } else { Shell::Fire }, harm, false);
                }
            }
            Move::Hop => {
                f.to(State::Do(Move::Hop), 70);
                if f.kind == Kind::Bat {
                    f.a.v = (f.at + V3::UP * 2.0 - f.a.mid()).unit() * 118.0;
                    f.lasts = 34;
                } else {
                    let to = match self.nav.next(f.a.p) {
                        Some((p, _)) if (f.at - f.a.p).len() > 40.0 => p - f.a.p,
                        _ => f.at - f.a.p,
                    };
                    f.a.v = to.flat().unit() * 62.0 + V3::UP * 58.0;
                    f.a.ground = false;
                    self.cue(Cue::Wind(f.a.p, Kind::Slime));
                }
            }
            Move::Fuse => {
                f.state = State::Do(Move::Fuse);
                f.hp = 0.0;
                f.gone = true;
                self.site.boom(f.a.mid(), 19.0, harm, false, 1);
                self.cue(Cue::Slain(f.a.mid(), f.kind));
            }
            Move::Throw => {
                f.to(State::Rest, 40);
                let from = f.a.p + V3::UP * 30.0;
                if self.site.w.solid(from) {
                    return;
                }
                let mut b = ball(3, BOULDER);
                b.pos = from;
                b.vel = lob(from, me + self.me.v.flat() * 0.3, 112.0, 1.0);
                b.spin = self.rng.ball() * 4.0;
                b.thrown = 1.0;
                b.struck.push(f.id);
                self.site.bodies.add(b);
            }
            Move::Charge => {
                f.at = (f.at - f.a.mid()).flat().unit();
                f.to(State::Do(Move::Charge), 90);
                self.cue(Cue::Roar(f.a.mid(), f.kind));
            }
            Move::Slam => {
                f.to(State::Rest, 46);
                let p = f.a.p + ahead * 9.0;
                self.cue(Cue::Slam(p));
                self.shake += 3.0;
                self.site.dig(p, 8.0, 3);
                self.site.knock(p, 34.0);
                self.site.shove(p, 34.0, V3::UP * 60.0, false);
                // Whoever isn't in the air feels it.
                if self.me.ground && (self.me.p - p).len() < 36.0 && self.maul(f, harm) {
                    self.me.v.y = 60.0;
                }
                let n = 4 + f.phase * 2;
                for k in 0..n {
                    let o = if k == 0 { V3::ZERO } else { self.rng.ball().flat() * 42.0 };
                    self.omens.push(Omen { p: self.me.p + o, t: 34 + k * 11, what: Portent::Fall });
                }
            }
            Move::Ring => {
                f.to(State::Do(Move::Ring), 60);
                self.cue(Cue::Slam(f.a.p));
                self.shake += 2.0;
            }
            Move::Globs => {
                f.to(State::Rest, 50);
                let from = f.a.p + V3::UP * 34.0;
                let n = 4 + 2 * f.phase;
                for k in 0..n {
                    let o = if k == 0 { V3::ZERO } else { self.rng.ball().flat() * 30.0 };
                    self.shoot(from, lob(from, self.me.p + o, 85.0, 0.8), Shell::Slag, harm * 0.7, false);
                }
            }
            Move::Cut(left) => {
                f.to(State::Do(Move::Cut(left)), 12);
                self.cue(Cue::Swing(Class::Sword));
                // A step nearer first, and then all in that plane is in two.
                f.a.v += ahead * 70.0;
                let d = (me - f.head()).unit();
                let side = d.cross(V3::UP).unit();
                let up = side.cross(d).unit();
                let n = (up + side * self.rng.between(-0.8, 0.8)).unit();
                self.site.slice(f.a.p + V3::UP * 13.0, d, n, 46.0, 3);
                self.site.shove(f.a.p + V3::UP * 13.0 + ahead * 24.0, 24.0, ahead * 55.0, false);
                self.reaches(f, kit.reach, 0.9, harm, kit.by);
            }
            Move::Raise => {
                f.to(State::Rest, 40);
                let n = 2 + f.phase.min(2);
                let there = self.foes.len() + self.fresh.len();
                for k in 0..n {
                    let a = k as f32 * std::f32::consts::TAU / n as f32;
                    let p = f.a.p + v3(a.cos(), 0.0, a.sin()) * 22.0;
                    let Some(h) = self.site.w.cast(p + V3::UP * 12.0, -V3::UP, 30.0) else { continue };
                    let p = v3(p.x, p.y + 12.0 - h.t + 0.1, p.z);
                    let k = if self.rng.chance(0.3) { Kind::Archer } else { Kind::Skeleton };
                    if there > 44 || !self.site.w.free(p - v3(3.0, 0.0, 3.0), p + v3(3.0, 14.0, 3.0)) {
                        continue;
                    }
                    self.spawn(k, p);
                    let s = self.fresh.last_mut().unwrap();
                    s.awake = true;
                    s.raised = true;
                    s.hp *= 0.5;
                    s.most *= 0.5;
                    self.cue(Cue::Wake(p, k));
                }
            }
            Move::Fan => {
                f.to(State::Rest, 34);
                let from = f.head() + ahead * 5.0;
                let d = (me - from).unit();
                let n = 3 + f.phase as i32;
                for k in -n..=n {
                    let yaw = d.yaw() + k as f32 * 0.15;
                    self.shoot(from, V3::looking(yaw, d.y.asin()) * 135.0, Shell::Bone, harm * 0.6, false);
                }
                // And it isn't where it was.
                let a = self.rng.between(0.0, 6.28);
                let p = self.me.p + v3(a.cos(), 0.0, a.sin()) * 44.0 + V3::UP * 3.0;
                if f.phase > 0 && self.site.w.free(p - v3(5.0, 0.0, 5.0), p + v3(5.0, 30.0, 5.0)) && self.site.w.cast(p, -V3::UP, 12.0).is_some() && self.site.w.sees(p + V3::UP * 8.0, me) {
                    self.cue(Cue::Fizz(f.a.mid()));
                    f.a.p = p;
                    self.cue(Cue::Fizz(p + V3::UP * 12.0));
                }
            }
            _ => self.crew_does(f, m, harm),
        }
    }

    /// While it goes on.
    fn doing(&mut self, f: &mut Foe, m: Move, wish: &mut V3) {
        let kit = f.kit();
        let harm = self.grade(kit.dmg);
        if f.kind.wild() {
            return self.wild_doing(f, m, harm, wish);
        }
        match m {
            Move::Hop => {
                if !f.hit && self.me.off(f.a.mid()) < f.a.r + 1.5 && f.t > 2 && self.maul(f, harm) {
                    f.hit = true;
                    f.a.v = f.a.v * -0.4 + V3::UP * 20.0;
                }
                if f.a.ground && f.t > 4 || f.t >= f.lasts {
                    let rest = if f.kind == Kind::Bat { 30 } else { 14 };
                    f.to(State::Rest, rest);
                }
            }
            Move::Charge => {
                *wish = f.at * 3.3;
                f.yaw = f.at.yaw();
                let p = f.a.p + V3::UP * 12.0 + f.at * (f.a.r + 2.0);
                if !f.hit && self.me.off(p) < 8.0 && self.maul(f, harm * 1.2) {
                    f.hit = true;
                    self.me.v += f.at * 90.0 + V3::UP * 40.0;
                }
                if f.t % 5 == 0 {
                    self.site.shove(p, 13.0, f.at * 110.0, false);
                    self.site.knock(p, 11.0);
                }
                if f.a.bumped.is_some() && f.t > 8 {
                    // Into the wall, and that hurts it too.
                    self.site.dig(p, 12.0, 3);
                    self.site.knock(p, 18.0);
                    self.shake += 3.0;
                    self.cue(Cue::Slam(p));
                    f.hp = (f.hp - f.most * 0.03).max(1.0);
                    f.to(State::Dazed, 110);
                } else if f.t >= f.lasts {
                    f.to(State::Rest, 30);
                }
            }
            Move::Ring => {
                // Outward along the ground, and one jumps over it.
                let r = 8.0 + f.t as f32 * 1.35;
                for k in 0..26 {
                    let a = k as f32 * std::f32::consts::TAU / 26.0 + f.t as f32;
                    let p = f.a.p + v3(a.cos() * r, 1.5, a.sin() * r);
                    if self.site.w.free(p, p + v3(0.1, 0.1, 0.1)) {
                        self.site.w.splash(p, 1.4, FIRE, 120);
                    }
                }
                let far = (self.me.p - f.a.p).flat().len();
                if !f.hit && (far - r).abs() < 4.0 && (-6.0..6.0).contains(&(self.me.p.y - f.a.p.y)) && self.hurt(harm * 0.8, Some(f.a.mid()), kit.by) {
                    f.hit = true;
                    self.arm.burn = self.arm.burn.max(60);
                }
                if f.t >= f.lasts {
                    f.to(State::Rest, 40);
                }
            }
            Move::Cut(left) => {
                if f.t >= f.lasts {
                    if left > 0 {
                        f.to(State::Wind(Move::Cut(left - 1)), 20);
                        f.at = self.me.mid();
                    } else {
                        f.to(State::Rest, 48);
                    }
                }
            }
            Move::Hit => {
                if f.t >= f.lasts {
                    // The great ones of the dead swing twice.
                    if f.great && f.kind == Kind::Skeleton && f.tally == 0 {
                        f.tally = 1;
                        f.to(State::Wind(Move::Hit), 16);
                        return;
                    }
                    f.tally = 0;
                    let rest = if f.kind.boss() { 44 } else { 24 + kit.wind / 2 };
                    f.to(State::Rest, rest);
                }
            }
            _ => self.crew_doing(f, m, harm, wish),
        }
    }

    /// Hits the player if they are in front and near enough.
    pub(crate) fn reaches(&mut self, f: &mut Foe, reach: f32, arc: f32, harm: f32, by: &'static str) {
        let from = v3(f.a.p.x, self.me.mid().y.clamp(f.a.p.y, f.a.p.y + f.a.h), f.a.p.z);
        let to = self.me.mid() - f.a.mid();
        let slack = (self.me.r / to.flat().len().max(1.0)).atan();
        if self.me.off(from) > reach || f.ahead().dot(to.flat().unit()).clamp(-1.0, 1.0).acos() > arc + slack || !self.site.w.sees(f.head(), self.me.mid()) {
            return;
        }
        let _ = by;
        if self.maul(f, harm) {
            f.hit = true;
            self.me.v += f.ahead() * (30.0 * f.kind.kit().weight.min(9.0).sqrt()) + V3::UP * 20.0;
        }
    }

    /// Hurts the player, with whatever sets this one apart.
    pub(crate) fn maul(&mut self, f: &mut Foe, harm: f32) -> bool {
        let kit = f.kit();
        if !self.hurt(harm, Some(f.a.mid()), kit.by) {
            return false;
        }
        match f.elite {
            Some(Elite::Molten) => self.ail_me(Effect::Burn, 90),
            Some(Elite::Frosted) => self.ail_me(Effect::Chill, 100),
            Some(Elite::Vampiric) => f.hp = (f.hp + f.most * 0.2).min(f.most),
            _ => {}
        }
        if f.great && f.kind == Kind::Bat {
            f.hp = (f.hp + f.most * 0.2).min(f.most);
        }
        self.sting_back_to(f, harm);
        true
    }

    /// Something that lingers, on the player.
    pub fn ail_me(&mut self, e: Effect, n: u32) {
        let a = &mut self.arm;
        let t = match e {
            Effect::Burn => &mut a.burn,
            Effect::Chill => &mut a.chill,
            Effect::Poison => &mut a.poison,
            Effect::Bleed => &mut a.bleed,
            Effect::Shock | Effect::Raw => return,
        };
        *t = (*t).max(n);
    }

    /// Thorns, on one who isn't in the list just now.
    fn sting_back_to(&mut self, f: &mut Foe, harm: f32) {
        let _ = harm;
        let k = worth::THORNS * self.hero.boon(Boon::Thorns) * self.might();
        if k > 0.0 {
            // Never the last of it: that is for a blow.
            f.hp = (f.hp - k).max(0.5);
            f.flash = 6;
        }
    }
}

/// The same way, turned about the upright.
pub fn turn(v: V3, by: f32) -> V3 {
    let (s, c) = by.sin_cos();
    v3(v.x * c - v.z * s, v.y, v.x * s + v.z * c)
}

/// A round lump of something.
pub fn ball(r: i32, m: Mat) -> Body {
    let mut cells = Vec::new();
    for y in -r..=r {
        for z in -r..=r {
            for x in -r..=r {
                if x * x + y * y + z * z <= r * r + 1 {
                    cells.push(([x as i16, y as i16, z as i16], m));
                }
            }
        }
    }
    Body::new(cells)
}
