//! What mods, tools and the stranger weapons do: what lingers on a foe after a
//! blow, sparks and bursts, the flail's ball, the spear on its way, the mason's
//! blocks and walls, and everything that is thrown or planted.

use crate::actor::*;
use crate::arms::*;
use crate::bodies::*;
use crate::cells::*;
use crate::foes::*;
use crate::ladder::fitted;
use crate::maths::*;
use crate::player::*;
use crate::run::*;
use crate::shots::*;
use crate::site::DT;
use crate::specials::*;
use crate::stuff::*;

/// What lingers after a blow, or from what one stands in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Burn,
    /// Slows. Enough of it freezes solid.
    Chill,
    Poison,
    /// Hurts more, and jumps between the wet.
    Shock,
    /// Worse when moving.
    Bleed,
    /// Eaten by acid: blows hurt more.
    Raw,
}

impl Effect {
    pub fn rgb(self) -> u32 {
        match self {
            Effect::Burn => 0xFF8030,
            Effect::Chill => 0x90D8FF,
            Effect::Poison => 0xB070E0,
            Effect::Shock => 0xD0F0FF,
            Effect::Bleed => 0xFF5060,
            Effect::Raw => 0xA0F050,
        }
    }
}

/// The second half of a special, still to come.
#[derive(Clone, Copy, Debug)]
pub enum After {
    Quake(V3),
    Rain(V3),
}

/// Things under way that belong to the player.
#[derive(Default)]
pub struct Tricks {
    pub after: Option<(u32, After)>,
    /// A ghost of a blow: in how many ticks, from where and which way.
    echo: Option<(u32, V3, V3)>,
    pub ball: Ball,
    pub lance: Option<Lance>,
    /// The block in the mason's hands, by number.
    pub block: Option<u32>,
    pub walls: Vec<Rampart>,
    pub hook: Option<Hook>,
    /// What the player hangs on to, how long before that may be again, and the
    /// health there was a tick ago.
    pub grip: Option<crate::hang::Grip>,
    pub no_grip: u32,
    pub had: f32,
    pub rifts: Vec<Rift>,
    pub decoy: Option<Decoy>,
}

/// The flail's ball.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Swung {
    /// Hangs from the hand.
    #[default]
    Rest,
    Spin,
    Fly,
    /// Out to bite into something.
    Hook,
    /// Has bitten into a foe who comes along, or into what doesn't.
    Reel(u32),
    Pull,
    Home,
}

#[derive(Default)]
pub struct Ball {
    pub way: Swung,
    pub p: V3,
    pub v: V3,
    /// How far spun up it is, 0 to 1, and its place on the circle.
    pub wind: f32,
    pub turn: f32,
    pub t: u32,
    hit: Vec<u32>,
}

/// The spear, away from the hand.
pub struct Lance {
    pub p: V3,
    pub d: V3,
    pub t: u32,
    pub way: Thrown,
    hit: Vec<u32>,
    /// Those it took along.
    pub pinned: Vec<u32>,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Thrown {
    Fly,
    Stuck,
    Back,
}

/// A wall that rises, or stands.
pub struct Rampart {
    at: V3,
    d: V3,
    stuff: Mat,
    up: i32,
    hit: Vec<u32>,
}

/// A hook that has bitten, and pulls its owner along.
pub struct Hook {
    pub p: V3,
    pub t: u32,
}

pub struct Rift {
    pub p: V3,
    pub t: u32,
}

pub struct Decoy {
    pub a: Actor,
    pub t: u32,
    pub yaw: f32,
    /// What a dodge left: it goes off at the end.
    pub shadow: bool,
}

/// How far a quick swing of the flail reaches, and a trowel.
pub const SHORT: f32 = 24.0;
pub const TROWEL: f32 = 20.0;
/// Ticks between a blow and its ghost.
const ECHO: u32 = 12;
/// How far a spark jumps, and how far through the wet.
const SPARK: (f32, f32) = (40.0, 80.0);
/// Ticks of whirling until the ball goes as fast as it can, and until letting go
/// is a throw and no longer a tap.
const WHIRL: f32 = 50.0;
const TAP: u32 = 10;
/// How far out it goes round, and how fast it is let go: at first, and at full
/// spin.
const ORBIT: f32 = 14.0;
const SPEED: (f32, f32) = (140.0, 310.0);
const HAULING: f32 = 330.0;
const LANCE: f32 = 270.0;
/// A wall: half as wide as it is, half as thick, and how high.
const WALL: (f32, f32, i32) = (13.0, 2.6, 30);
/// Ticks that a decoy lasts, a rift pulls and a drill flies.
const LASTS: u32 = 420;
pub const PULL: u32 = 80;

impl Run {
    pub fn trick(&mut self) {
        if let Some((t, what)) = self.tricks.after {
            self.tricks.after = (t > 1).then_some((t - 1, what));
            if t == 1 {
                match what {
                    After::Quake(p) => self.heave(p, 0.7),
                    After::Rain(p) => self.rain(p),
                }
            }
        }
        if let Some((t, p, d)) = self.tricks.echo {
            self.tricks.echo = (t > 1).then_some((t - 1, p, d));
            if t == 1 {
                self.haunt(p, d);
            }
        }
        self.ball();
        self.lance();
        self.hold_block();
        self.rise();
        self.pull_rifts();
        self.lure();
    }

    // -------------------------------------------------------------------- mods

    /// What boons and mods make of a blow with the weapon, and whether it hits
    /// twice as hard.
    pub fn reckon(&mut self, i: usize, harm: f32) -> (f32, bool) {
        let mut harm = harm;
        let whole = harm;
        let h = &self.hero;
        let f = &self.foes[i];
        if f.hp >= f.most {
            harm *= 1.0 + worth::OPENER * h.boon(Boon::Opener);
        }
        if self.arm.riposte > 0 && h.has(Boon::Riposte) > 0 {
            self.arm.riposte = 0;
            harm *= 1.0 + worth::RIPOSTE * h.boon(Boon::Riposte);
        }
        let (chance, by) = h.crit();
        let twice = self.rng.chance(chance);
        if twice {
            harm *= by;
        }
        // Ice cracks; a heavy weapon blows it apart.
        if self.foes[i].frozen > 0 && whole >= 0.5 * self.might() {
            self.foes[i].frozen = 0;
            let heft = self.hero.fit(Mod::Heavy);
            harm *= fitted::thaw(heft);
            let p = self.foes[i].a.mid();
            self.site.w.splash(p, 3.0, SNOW, 90);
            if heft > 0 {
                let id = self.foes[i].id;
                self.burst(p, 13.0 + 4.0 * heft as f32, whole * (0.5 + 0.25 * heft as f32), Effect::Chill, Some(id));
            }
        }
        (harm, twice)
    }

    /// What the mods do to a foe that was hit for `dealt`.
    pub fn imbue(&mut self, i: usize, dealt: f32) {
        if self.hero.mods == [0; MODS.len()] {
            return;
        }
        let dose = self.hero.class.stats().dose;
        let p = self.foes[i].a.mid();
        for (m, e) in [(Mod::Flaming, Effect::Burn), (Mod::Frost, Effect::Chill), (Mod::Venom, Effect::Poison), (Mod::Serrated, Effect::Bleed), (Mod::Storm, Effect::Shock)] {
            let n = self.hero.fit(m);
            if n > 0 {
                self.foes[i].ail(e, (fitted::lasts(m, n) * dose) as u32);
            }
        }
        let n = self.hero.fit(Mod::Storm);
        if n > 0 {
            let (jumps, k) = fitted::spark(n);
            self.arc(i, jumps, k * self.might());
        }
        let n = self.hero.fit(Mod::Caustic);
        if n > 0 {
            self.site.w.splash(p, 2.2, ACID, 40 * n as u32);
            self.foes[i].hp -= dealt * fitted::caustic(n);
        }
        let n = self.hero.fit(Mod::Drinker);
        if n > 0 && self.hero.hp > 0.0 {
            let (k, most) = fitted::drinker(n);
            self.hero.hp = (self.hero.hp + (dealt * k).min(most)).min(self.hero.most());
        }
        let n = self.hero.fit(Mod::Gilded);
        if n > 0 && self.rng.int(0, 100) < fitted::gilded(n, dose) as i32 {
            self.pay_out(p, 1 + self.strong / 3);
        }
        let n = self.hero.fit(Mod::Reaper);
        let f = &mut self.foes[i];
        if n > 0 && f.hp > 0.0 {
            let sick = f.poison > 0;
            let k = fitted::reaper(n) * if f.kind.boss() { fitted::REAPER.1 } else { 1.0 } * if sick { fitted::REAPER.0 } else { 1.0 };
            if f.hp < f.most * k {
                let left = f.hp;
                f.hp = 0.0;
                self.cue(Cue::Slash(p));
                self.cue(Cue::Hit(p + V3::UP * 4.0, left, true));
                if sick {
                    // The sickness goes on to whoever is near.
                    for f in &mut self.foes {
                        if f.hp > 0.0 && (f.a.mid() - p).len() < 40.0 {
                            f.ail(Effect::Poison, 240);
                        }
                    }
                }
            }
        }
    }

    /// A spark jumps on from foe `i` to `n` more, one after the other.
    fn arc(&mut self, i: usize, n: i32, harm: f32) {
        let mut at = i;
        let mut been = vec![i];
        for _ in 0..n {
            let (p, wet) = (self.foes[at].a.mid(), self.foes[at].a.wet > 0.1);
            let next = (0..self.foes.len())
                .filter(|j| !been.contains(j) && self.foes[*j].hp > 0.0)
                .map(|j| (j, (self.foes[j].a.mid() - p).len(), wet || self.foes[j].a.wet > 0.1))
                .filter(|&(_, d, wet)| d < if wet { SPARK.1 } else { SPARK.0 })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((j, _, wet)) = next else { return };
            let to = self.foes[j].a.mid();
            self.cue(Cue::Arc(p, to));
            self.foes[j].ail(Effect::Shock, 90);
            self.strike(j, if wet { harm * 1.5 } else { harm }, V3::ZERO, Blow::Edge);
            been.push(j);
            at = j;
        }
    }

    /// What the mods do to the world where a blow or a shot lands.
    pub fn mark(&mut self, p: V3, d: V3, harm: f32, wall: bool) {
        if self.hero.mods == [0; MODS.len()] {
            return;
        }
        let n = self.hero.fit(Mod::Flaming);
        if n > 0 {
            heat(&mut self.site.w, p, 3.0 + n as f32);
            self.site.w.splash(p, 2.0, FIRE, 30 * n as u32);
        }
        let n = self.hero.fit(Mod::Frost);
        if n > 0 {
            freeze(&mut self.site.w, p, 3.5 + 2.0 * n as f32);
        }
        let n = self.hero.fit(Mod::Caustic);
        if n > 0 {
            self.site.w.splash(p - d * 1.5, 1.8, ACID, 25 * n as u32);
        }
        let n = self.hero.fit(Mod::Delving);
        if n > 0 && wall {
            let (r, power) = fitted::delving(n);
            self.site.dig(p + d * r * 0.6, r * 1.4, power.max(self.hero.power()));
        }
        let n = self.hero.fit(Mod::Blasting);
        if n > 0 && self.arm.blows % 3 == 0 {
            let (r, k) = fitted::blasting(n);
            self.burst(p, r * self.hero.sapper(), harm * k, Effect::Burn, None);
        }
    }

    /// A blast of the player's own making: hurts foes, throws and cracks what is
    /// around, and spares the player. `spare` is a foe that has had enough.
    pub fn burst(&mut self, p: V3, r: f32, harm: f32, e: Effect, spare: Option<u32>) {
        self.cue(Cue::Burst(p, r, e.rgb()));
        self.site.dig(p, r * 0.4, self.hero.power().min(3));
        if e == Effect::Burn {
            heat(&mut self.site.w, p, r * 0.5);
            self.site.w.splash(p, r * 0.4, FIRE, 40);
        }
        self.site.shove(p, r * 1.2, V3::ZERO, true);
        for j in 0..self.foes.len() {
            let f = &self.foes[j];
            let far = f.a.off(p) / r;
            if far > 1.0 || f.hp <= 0.0 || Some(f.id) == spare {
                continue;
            }
            let v = ((f.a.mid() - p).unit() + V3::UP * 0.6) * (80.0 * (1.0 - 0.6 * far));
            self.foes[j].ail(e, 60);
            self.strike(j, harm * (1.0 - 0.45 * far), v, Blow::Edge);
        }
    }

    /// How much further than others one draws what lies about.
    pub fn pulls(&self) -> f32 {
        let n = self.hero.fit(Mod::Magnet);
        if n > 0 { fitted::magnet(n).0 as f32 } else { 0.0 }
    }

    /// A magnet pulls rubble into the path of the blow.
    pub fn attract(&mut self, to: V3) {
        let n = self.hero.fit(Mod::Magnet);
        if n == 0 {
            return;
        }
        let r = fitted::magnet(n).0 as f32 * 1.6;
        for b in &mut self.site.bodies.list {
            let d = to - b.pos;
            if !b.held && b.ink.is_none() && d.len() > 6.0 && d.len() < r {
                b.vel += d.unit() * (45.0 + 18.0 * n as f32) + V3::UP * 26.0;
                b.mine = true;
                b.still = 0;
                b.struck.clear();
                b.met = 30;
            }
        }
    }

    /// Notes a blow for its ghost to repeat.
    pub fn echo(&mut self, p: V3, d: V3) {
        if self.hero.fit(Mod::Echo) > 0 {
            self.tricks.echo = Some((ECHO, p, d));
        }
    }

    fn haunt(&mut self, p: V3, d: V3) {
        let harm = self.might() * fitted::echo(self.hero.fit(Mod::Echo));
        self.cue(Cue::Ghost(p, d));
        match self.hero.class {
            Class::Bow => self.shoot(p + d * 3.0, d * 300.0, Shell::Arrow, harm, true),
            Class::Staff => {
                let e = self.hero.element;
                self.shoot(p + d * 3.0, d * 185.0, Shell::Bolt(e), harm, true);
            }
            c => {
                let reach = if matches!(c, Class::Flail | Class::Mason) { 26.0 } else { self.hero.reach() };
                for i in 0..self.foes.len() {
                    let f = &self.foes[i];
                    let to = f.a.mid() - p;
                    if f.hp > 0.0 && f.a.off(p) < reach && to.unit().dot(d) > 0.5 {
                        self.strike(i, harm, d * 20.0, Blow::Edge);
                    }
                }
            }
        }
    }

    /// The killed burst into shards.
    pub fn splinter(&mut self, p: V3) {
        let n = self.hero.fit(Mod::Shatter);
        if n > 0 {
            let (r, k) = fitted::shatter(n);
            let harm = self.might() * k;
            self.burst(p, r, harm, Effect::Bleed, None);
        }
    }

    // --------------------------------------------------------------- the flail

    /// Holding whirls the ball round, and letting go lets it fly.
    pub fn whirl(&mut self, strike: bool, fast: f32) {
        match self.tricks.ball.way {
            Swung::Rest if strike => {
                let b = &mut self.tricks.ball;
                (b.way, b.t, b.wind) = (Swung::Spin, 0, 0.0);
                b.hit.clear();
            }
            Swung::Spin if strike => {
                let b = &mut self.tricks.ball;
                b.wind = (b.wind + fast / WHIRL).min(1.0);
            }
            Swung::Spin => {
                if self.tricks.ball.t < TAP {
                    self.tricks.ball.way = Swung::Rest;
                    (self.arm.act, self.arm.t) = (Act::Wind, 0);
                    return;
                }
                let d = self.way();
                let from = self.hand() + d * 5.0;
                self.arm.blows += 1;
                let b = &mut self.tricks.ball;
                let k = b.wind;
                (b.way, b.t) = (Swung::Fly, 0);
                b.p = from;
                b.v = d * (SPEED.0 + (SPEED.1 - SPEED.0) * k);
                b.hit.clear();
                self.cue(Cue::Swing(Class::Flail));
                for n in 0..self.hero.fit(Mod::Forked) {
                    let side = d.cross(V3::UP).unit() * if n % 2 == 0 { 0.2 } else { -0.2 } * (n / 2 + 1) as f32;
                    let harm = self.might() * 0.45;
                    self.shoot(from, (d + side).unit() * 200.0, Shell::Crescent, harm, true);
                    if let Some(s) = self.shots.last_mut() {
                        (s.lasts, s.wide) = (16, 3.0);
                    }
                }
                self.echo(from, d);
                self.attract(from + d * 30.0);
            }
            _ => {}
        }
    }

    pub fn haul(&mut self, d: V3) {
        let from = self.hand() + d * 4.0;
        let b = &mut self.tricks.ball;
        (b.way, b.t, b.p, b.v) = (Swung::Hook, 0, from, d * HAULING);
        b.hit.clear();
        self.cue(Cue::Swing(Class::Flail));
    }

    fn ball(&mut self) {
        if self.hero.class != Class::Flail {
            return;
        }
        let hand = self.hand() + V3::UP * 1.0;
        let right = V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0);
        let far = self.hero.reach() * 1.25;
        let tier = self.hero.tier();
        let harm = self.might();
        self.tricks.ball.t += 1;
        let (way, t, k) = (self.tricks.ball.way, self.tricks.ball.t, self.tricks.ball.wind);
        match way {
            Swung::Rest => {
                let b = &mut self.tricks.ball;
                b.p += (hand + right * 4.0 - V3::UP * 7.0 - b.p) * 0.5;
                b.wind = 0.0;
            }
            Swung::Spin => {
                let b = &mut self.tricks.ball;
                b.turn += 0.16 + 0.24 * k;
                let at = v3(b.turn.cos() * ORBIT, 3.0 + 3.0 * k, b.turn.sin() * ORBIT);
                b.p = hand + at;
                if t % 14 == 0 {
                    b.hit.clear();
                }
                let p = b.p;
                for i in 0..self.foes.len() {
                    let f = &self.foes[i];
                    if f.hp > 0.0 && f.a.off(p) < 4.5 && !self.tricks.ball.hit.contains(&f.id) {
                        self.tricks.ball.hit.push(f.id);
                        let v = (f.a.mid() - hand).flat().unit() * 70.0;
                        self.strike(i, harm * (0.25 + 0.3 * k), v, Blow::Blade);
                    }
                }
            }
            Swung::Fly | Swung::Hook => {
                let speed = self.tricks.ball.v.len();
                let d = self.tricks.ball.v.unit();
                let hook = way == Swung::Hook;
                let most = if hook { self.hero.reach() * HAUL[tier].0 } else { far };
                let steps = (speed * DT / 3.0).ceil().max(1.0) as i32;
                for _ in 0..steps {
                    let p = self.tricks.ball.p + d * (speed * DT / steps as f32);
                    for i in 0..self.foes.len() {
                        let f = &self.foes[i];
                        if f.hp <= 0.0 || f.a.off(p) > 3.5 || self.tricks.ball.hit.contains(&f.id) {
                            continue;
                        }
                        let (id, light) = (f.id, f.kit().weight < 2.5);
                        self.tricks.ball.hit.push(id);
                        if hook {
                            self.strike(i, harm * HAUL[tier].1, V3::ZERO, Blow::Blade);
                            self.foes[i].stun(40);
                            let b = &mut self.tricks.ball;
                            (b.way, b.t, b.p) = (if light { Swung::Reel(id) } else { Swung::Pull }, 0, p);
                            return;
                        }
                        // The faster, the harder, and by far.
                        let heft = 0.35 + 2.3 * (speed / SPEED.1).min(1.15).powi(3);
                        self.strike(i, harm * heft, d * (60.0 + 120.0 * k), Blow::Blade);
                        self.mark(p, d, harm * heft, false);
                        self.pause = self.pause.max(2);
                        self.tricks.ball.v = self.tricks.ball.v * 0.85;
                    }
                    let hit = self.site.cast(p - d * 2.0, d, 4.5).map(|h| h.0);
                    if let Some(h) = hit {
                        if hook {
                            let b = &mut self.tricks.ball;
                            (b.way, b.t, b.p) = (Swung::Pull, 0, p);
                            self.cue(Cue::Clang(p));
                            return;
                        }
                        // What it is fast enough for it goes through.
                        let power = if speed > 240.0 { self.hero.power() } else if speed > 160.0 { 2 } else { 1 };
                        self.site.shove(p, 9.0, d * (speed * 0.7), true);
                        self.site.knock(p, 6.0);
                        let n = self.site.dig(p + d * 1.5, 4.8, power);
                        if self.tricks.ball.hit.last() != Some(&0) {
                            self.tricks.ball.hit.push(0);
                            self.mark(p, d, harm, true);
                        }
                        self.tricks.ball.v = self.tricks.ball.v * if n > 0 { 0.8 } else { 0.0 };
                        self.shake += 0.5;
                        if n == 0 {
                            if info(h.m).hard > power {
                                self.cue(Cue::Clang(p));
                            }
                            self.tricks.ball.way = Swung::Home;
                            return;
                        }
                    }
                    self.tricks.ball.p = p;
                }
                let b = &mut self.tricks.ball;
                if !hook {
                    b.v.y -= GRAVITY * 0.35 * DT;
                }
                if (b.p - hand).len() > most || b.v.len() < 60.0 || b.t > 60 {
                    (b.way, b.t) = (Swung::Home, 0);
                }
            }
            Swung::Reel(id) => {
                let to = hand;
                let Some(i) = self.foes.iter().position(|f| f.id == id && f.hp > 0.0) else {
                    self.tricks.ball.way = Swung::Home;
                    return;
                };
                let f = &mut self.foes[i];
                let d = to - f.a.mid();
                f.a.v = d.unit() * 190.0 + V3::UP * 12.0;
                f.a.ground = false;
                f.stun(20);
                self.tricks.ball.p = f.a.mid();
                if d.len() < 15.0 || t > 45 {
                    f.a.v = f.a.v * 0.1;
                    self.tricks.ball.way = Swung::Home;
                    if tier > 1 {
                        self.strike(i, harm * 1.2, V3::UP * 30.0, Blow::Blade);
                    }
                    self.slam_round(tier, harm);
                }
            }
            Swung::Pull => {
                let d = self.tricks.ball.p - self.me.mid();
                self.me.v = d.unit() * 190.0 + V3::UP * 14.0;
                self.arm.safe = self.arm.safe.max(6);
                if d.len() < 14.0 || t > 45 || t > 6 && self.me.bumped.is_some() {
                    self.me.v = self.me.v * 0.25 + V3::UP * 34.0;
                    self.tricks.ball.way = Swung::Home;
                    if tier > 1 {
                        self.sweep(self.me.mid(), d.unit(), 22.0, 1.2, harm * 1.2, 60.0);
                    }
                    self.slam_round(tier, harm);
                }
            }
            Swung::Home => {
                let b = &mut self.tricks.ball;
                let d = hand - b.p;
                b.v = d.unit() * 300.0;
                b.p += b.v * DT;
                if d.len() < 7.0 || t > 50 {
                    b.way = Swung::Rest;
                }
            }
        }
    }

    fn slam_round(&mut self, tier: usize, harm: f32) {
        if tier < 3 {
            return;
        }
        let p = self.me.p;
        self.cue(Cue::Slam(p));
        self.site.knock(p, 20.0);
        for k in 0..self.foes.len() {
            if self.foes[k].hp > 0.0 && self.foes[k].a.off(p) < 24.0 {
                let v = (self.foes[k].a.mid() - p).flat().unit() * 70.0 + V3::UP * 50.0;
                self.strike(k, harm * 1.2, v, Blow::Blade);
            }
        }
    }

    // --------------------------------------------------------------- the spear

    pub fn throw_lance(&mut self) {
        let d = self.way();
        self.cue(Cue::Swing(Class::Spear));
        self.arm.blows += 1;
        self.tricks.lance = Some(Lance { p: self.hand() + d * 3.0, d, t: 0, way: Thrown::Fly, hit: Vec::new(), pinned: Vec::new() });
    }

    pub fn recall(&mut self) {
        if let Some(l) = &mut self.tricks.lance {
            if l.way != Thrown::Back {
                (l.way, l.t) = (Thrown::Back, 0);
                l.hit.clear();
            }
        }
    }

    fn lance(&mut self) {
        let Some(mut l) = self.tricks.lance.take() else { return };
        let tier = self.hero.tier();
        let (lasts, out, back, pin) = THROW[tier];
        let harm = self.might();
        l.t += 1;
        match l.way {
            Thrown::Fly => {
                let step = LANCE * DT;
                let wall = self.site.cast(l.p, l.d, step + 9.0).map(|h| h.0);
                for i in 0..self.foes.len() {
                    let f = &self.foes[i];
                    if f.hp <= 0.0 || l.hit.contains(&f.id) || f.a.ray(l.p - l.d * 6.0, l.d, 1.2).is_none_or(|t| t > step + 14.0) {
                        continue;
                    }
                    let (id, light) = (f.id, f.kit().weight < 2.5);
                    l.hit.push(id);
                    self.strike(i, harm * out, l.d * 40.0, Blow::Blade);
                    self.mark(l.p, l.d, harm * out, false);
                    if light && self.foes[i].hp > 0.0 {
                        self.foes[i].stun(pin);
                        l.pinned.push(id);
                    }
                    if tier == 0 && !light {
                        l.t = lasts;
                    }
                }
                l.p += l.d * step.min(wall.as_ref().map_or(step, |h| (h.t - 7.0).max(0.0)));
                self.carry(&l, l.d * (LANCE * 0.96));
                if let Some(h) = wall {
                    let p = l.p + l.d * 8.0;
                    self.site.slice(l.p, l.d, l.d.cross(V3::UP).unit(), 11.0, 2);
                    self.site.shove(p, 6.0, l.d * 90.0, true);
                    self.site.knock(p, 4.0);
                    self.mark(p, l.d, harm, true);
                    self.cue(Cue::Clang(p));
                    if !sliced(h.m) {
                        (l.way, l.t) = (Thrown::Stuck, 0);
                    }
                } else if l.t > lasts {
                    // Out of breath: it comes back by itself.
                    (l.way, l.t) = (Thrown::Back, 0);
                    l.hit.clear();
                }
            }
            Thrown::Stuck => {
                self.carry(&l, V3::ZERO);
                if l.t > pin || (l.p - self.me.mid()).len() > 260.0 {
                    (l.way, l.t) = (Thrown::Back, 0);
                    l.hit.clear();
                }
            }
            Thrown::Back => {
                let to = self.hand() - l.p;
                l.d = -to.unit();
                let was = l.p;
                l.p += to.unit() * (LANCE * 1.2 * DT).min(to.len());
                if tier == 3 {
                    self.carry(&l, to.unit() * 170.0 + V3::UP * 10.0);
                } else {
                    l.pinned.clear();
                }
                for i in 0..self.foes.len() {
                    let f = &self.foes[i];
                    if f.hp > 0.0 && !l.hit.contains(&f.id) && f.a.ray(was, to.unit(), 2.5).is_some_and(|t| t < LANCE * DT * 1.2 + 4.0) {
                        l.hit.push(f.id);
                        self.strike(i, harm * back, to.unit() * 50.0, Blow::Blade);
                    }
                }
                if to.len() < 9.0 || l.t > 240 {
                    self.cue(Cue::Swap);
                    return;
                }
            }
        }
        self.tricks.lance = Some(l);
    }

    /// Those on the spear go where it goes.
    fn carry(&mut self, l: &Lance, v: V3) {
        for f in self.foes.iter_mut().filter(|f| l.pinned.contains(&f.id)) {
            f.a.v = v + V3::UP * (GRAVITY * DT);
            f.stun(12);
        }
    }

    // --------------------------------------------------------------- the mason

    /// Tears a block out of what is aimed at, or out of the floor.
    pub fn tear(&mut self) {
        let hand = self.hand();
        // Whoever is close gets the trowel.
        if self.foes.iter().any(|f| f.hp > 0.0 && f.awake && f.a.off(hand) < 13.0) {
            return;
        }
        let d = self.way();
        let power = (self.hero.power() + 1).min(4);
        let reach = self.hero.reach();
        let hit = self.site.cast(hand, d, reach).map(|(h, b)| (hand + d * h.t, b));
        let mut b = None;
        if let Some((_, Some(id))) = hit {
            // What lies about loose is as good.
            if self.site.bodies.get(id).is_some_and(|b| b.radius < 9.5 && b.ink.is_none()) {
                self.tricks.block = Some(id);
                if let Some(b) = self.site.bodies.get_mut(id) {
                    b.held = true;
                }
                return self.cue(Cue::Tear(hand + d * 8.0));
            }
        } else if let Some((p, None)) = hit {
            b = self.cut_out(cell(p + d * 3.0), [3, 3, 3], power);
        }
        if b.is_none() && self.me.ground {
            let p = self.me.p + V3::looking(self.yaw, 0.0) * 9.0;
            let c = cell(p);
            if (6..12).all(|k| self.site.w.solid(p - V3::UP * k as f32)) {
                b = self.cut_out([c[0], c[1] - 2, c[2]], [4, 1, 4], power);
            }
        }
        let cells = b.unwrap_or_else(|| (0..64).map(|k| ([k % 4, k / 16, k / 4 % 4], CLAY)).collect());
        // As a cube, whatever it was.
        let side = (cells.len() as f32).cbrt().ceil() as i16;
        let cells = cells.iter().enumerate().map(|(k, c)| ([k as i16 % side, k as i16 / (side * side), k as i16 / side % side], c.1)).collect();
        let mut b = Body::new(cells);
        b.held = true;
        b.mine = true;
        b.pos = hand + V3::UP * 9.0;
        self.tricks.block = Some(self.site.bodies.add(b));
        self.cue(Cue::Tear(hand + d * 8.0));
    }

    /// Takes the cells of a box that give way, if there are enough of them.
    fn cut_out(&mut self, c: Cell, r: [i32; 3], power: u8) -> Option<Vec<(Cell, Mat)>> {
        let w = &mut self.site.w;
        let mut out = Vec::new();
        for y in -r[1]..=r[1] {
            for z in -r[2]..=r[2] {
                for x in -r[0]..=r[0] {
                    let q = [c[0] + x, c[1] + y, c[2] + z];
                    let m = w.get(q);
                    if firm(m) && info(m).hard <= power && m != KEG && inside(q) {
                        out.push((q, pressed(m)));
                    }
                }
            }
        }
        if out.len() < 90 {
            return None;
        }
        for &(q, _) in &out {
            w.take(index(q), AIR);
        }
        self.site.stirs.push(crate::site::Stir::Broke(middle(c), out[0].1, out.len() as u32));
        Some(out)
    }

    fn hold_block(&mut self) {
        let Some(id) = self.tricks.block else { return };
        let at = self.hand() + V3::looking(self.yaw, 0.0) * 5.0 + V3::UP * 8.0;
        let waits = matches!(self.arm.act, Act::Wind);
        let Some(b) = self.site.bodies.get_mut(id) else {
            self.tricks.block = None;
            return;
        };
        if waits {
            b.pos += (at - b.pos) * 0.35;
            (b.vel, b.still, b.met) = (V3::ZERO, 0, 30);
        } else {
            b.held = false;
            self.tricks.block = None;
        }
    }

    /// Throws what is in hand. False if there is nothing.
    pub fn hurl(&mut self, harm: f32) -> bool {
        let Some(id) = self.tricks.block.take() else { return false };
        let from = self.hand() + V3::UP * 6.0;
        let at = self.aim().0;
        let far = fitted::hurl(self.hero.fit(Mod::Long));
        let v = lob(from, at, 190.0 * far, 1.0).at_most(225.0);
        let more = 1.0 + worth::CRUSHER * worth::BLOCKS * self.hero.boon(Boon::Crusher);
        let Some(b) = self.site.bodies.get_mut(id) else { return false };
        b.held = false;
        b.pos = from + v.unit() * 5.0;
        b.vel = v;
        b.spin = v3(v.z, 0.0, -v.x).unit() * -5.0;
        b.mine = true;
        b.met = 60;
        b.struck.clear();
        let n = b.cells.len() as f32;
        let each = b.cells.iter().map(|c| 0.42 + 0.14 * info(c.1).hard.min(4) as f32 + 0.14 * info(c.1).density).sum::<f32>() / n;
        b.hurl = harm * each * (n / 260.0).cbrt().clamp(0.6, 1.25) * more;
        let d = v.unit();
        for k in 0..self.hero.fit(Mod::Forked) {
            // Chips off it.
            let mut c = ball(2, GRAVELSTONE);
            c.pos = from + d * 9.0 + self.rng.ball() * 3.0;
            c.vel = (d + d.cross(V3::UP).unit() * if k % 2 == 0 { 0.16 } else { -0.16 }) * v.len();
            c.mine = true;
            c.met = 60;
            c.hurl = harm * 0.4;
            self.site.bodies.add(c);
        }
        self.echo(self.hand(), d);
        self.attract(at);
        true
    }

    /// Raises a wall where one aims.
    pub fn raise_wall(&mut self) -> bool {
        let hand = self.hand();
        let d = self.way();
        let t = self.site.cast(hand, d, 90.0).map_or(90.0, |h| h.0.t - 2.5);
        // Under the first one in the way, if there is one.
        let foe = self.foes.iter().filter(|f| f.hp > 0.0).filter_map(|f| f.a.ray(hand, d, 1.5).map(|n| n + f.a.r)).min_by(f32::total_cmp);
        let over = hand + d * foe.map_or(t, |n| n.min(t));
        let Some(h) = self.site.w.cast(over, -V3::UP, 60.0) else { return false };
        let at = v3(over.x, over.y - h.t, over.z);
        let ground = self.site.w.get(cell(at - V3::UP * 0.5));
        let i = info(ground);
        let stuff = if is(ground, F_SOLID) && i.hard < 9 && i.group == 0 && i.burn == 0 { ground } else { STONE };
        let tier = self.hero.tier();
        while self.tricks.walls.len() >= RAMPART[tier].0 {
            let old = self.tricks.walls.remove(0);
            self.raze(&old);
            if tier == 3 {
                let harm = self.might() * 1.6;
                self.burst(old.at + V3::UP * 12.0, 22.0, harm, Effect::Shock, None);
            }
        }
        self.cue(Cue::Slam(at));
        self.tricks.walls.push(Rampart { at, d: V3::looking(self.yaw, 0.0), stuff, up: 0, hit: Vec::new() });
        true
    }

    fn raze(&mut self, r: &Rampart) {
        for y in 0..r.up {
            for c in r.row(y) {
                let i = index(c);
                if self.site.w.mat[i] == r.stuff {
                    let to = if hash(c[0], c[1], c[2]) % 5 == 0 { info(r.stuff).debris } else { AIR };
                    self.site.w.take(i, to);
                }
            }
        }
    }

    /// Walls come up three rows a tick, and lift whoever stands there.
    fn rise(&mut self) {
        let mut all = std::mem::take(&mut self.tricks.walls);
        let (_, k, v) = RAMPART[self.hero.tier()];
        let harm = self.might() * k;
        for r in all.iter_mut().filter(|r| r.up < WALL.2) {
            let top = r.at.y + r.up as f32;
            for i in 0..self.foes.len() {
                let f = &mut self.foes[i];
                if f.hp > 0.0 && r.holds(f.a.p, f.a.r) && f.a.p.y < top + 7.0 && f.a.p.y > r.at.y - 4.0 {
                    f.a.p.y = f.a.p.y.max(top + 3.1);
                    f.a.v.y = f.a.v.y.max(v / f.kit().weight.sqrt());
                    f.a.ground = false;
                    if !r.hit.contains(&f.id) {
                        r.hit.push(f.id);
                        f.stun(30);
                        self.strike(i, harm, V3::UP * 20.0, Blow::Blade);
                    }
                }
            }
            if r.holds(self.me.p, self.me.r) && self.me.p.y < top + 7.0 && self.me.p.y > r.at.y - 4.0 {
                self.me.p.y = self.me.p.y.max(top + 3.1);
                self.me.v.y = self.me.v.y.max(80.0);
                self.me.ground = false;
            }
            for _ in 0..3 {
                let mut went = false;
                for c in r.row(r.up) {
                    let m = self.site.w.get(c);
                    if inside(c) && !is(m, F_SOLID) {
                        self.site.w.set(c, r.stuff);
                        went = true;
                    }
                }
                r.up = if went { r.up + 1 } else { WALL.2 };
            }
        }
        self.tricks.walls = all;
    }

    // ------------------------------------------------------------------- tools

    /// Uses the tool in hand.
    pub fn use_tool(&mut self) {
        let Some(&(t, n)) = self.hero.tools.first() else { return self.cue(Cue::Not) };
        if self.arm.tool_wait > 0 || self.arm.special > 0 {
            return;
        }
        self.arm.tool_wait = t.rest();
        let from = self.head() + self.look() * 3.0;
        let at = self.aim().0;
        let worked = match t {
            Tool::Grapple => {
                self.grapple();
                return;
            }
            Tool::Bomb => {
                let v = self.look() * 118.0 + V3::UP * 26.0 + self.me.v.flat() * 0.4;
                let harm = 34.0 * (1.0 + 0.05 * self.hero.level as f32);
                self.shoot(from, v, Shell::Bomb, harm, true);
                true
            }
            Tool::Planks => self.lay_planks(),
            Tool::Drill => {
                let harm = self.might();
                let d = self.way();
                self.shoot(from, d * 62.0, Shell::Borer, harm, true);
                true
            }
            Tool::Decoy => {
                let mut a = Actor::new(self.me.p + V3::UP * 1.0, 3.0, 14.0);
                a.v = self.look().flat() * 70.0 + V3::UP * 35.0;
                self.tricks.decoy = Some(Decoy { a, t: LASTS, yaw: self.yaw, shadow: false });
                true
            }
            _ => {
                let v = lob(from, at, if t == Tool::Blink { 190.0 } else { 150.0 }, 0.8).at_most(260.0);
                self.shoot(from, v, Shell::Flask(t), 0.0, true);
                true
            }
        };
        if !worked {
            return self.cue(Cue::Not);
        }
        if n > 1 {
            self.hero.tools[0].1 -= 1;
        } else {
            self.hero.tools.remove(0);
        }
    }

    /// A hook on a rope. What is light comes along, and to the rest one goes.
    fn grapple(&mut self) {
        if self.tricks.hook.take().is_some() {
            return;
        }
        let hand = self.hand();
        let d = self.way();
        let far = 150.0;
        let wall = self.site.cast(hand, d, far);
        let near = wall.as_ref().map_or(far, |h| h.0.t);
        let foe = (0..self.foes.len()).filter(|&i| self.foes[i].hp > 0.0).filter_map(|i| self.foes[i].a.ray(hand, d, 1.5).map(|t| (t, i))).filter(|t| t.0 < near).min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((t, i)) = foe {
            let f = &mut self.foes[i];
            self.cues.push(Cue::Arc(hand, hand + d * t));
            if f.kit().weight < 2.5 {
                f.a.v = d * -(t * 2.4).min(190.0) + V3::UP * 30.0;
                f.a.ground = false;
                f.stun(40);
                return;
            }
        } else if let Some(doll) = wall.as_ref().filter(|w| w.0.m == CHAIN && w.1.is_none()).and_then(|w| self.site.swing(w.0.c)) {
            // Swings a chain over, to be caught.
            for b in self.site.bodies.list.iter_mut().filter(|b| b.doll == doll) {
                b.vel += d * -(near * 1.1).min(90.0);
            }
            self.cues.push(Cue::Arc(hand, hand + d * near));
            return;
        } else if let Some((_, Some(id))) = wall {
            if let Some(b) = self.site.bodies.get_mut(id).filter(|b| b.mass < 1500.0) {
                b.vel = d * -(near * 2.2).min(170.0) + V3::UP * 34.0;
                (b.still, b.met, b.mine) = (0, 60, true);
                self.cues.push(Cue::Arc(hand, hand + d * near));
                return;
            }
        } else if wall.is_none() {
            return self.cue(Cue::Not);
        }
        self.tricks.hook = Some(Hook { p: hand + d * near, t: 0 });
        self.cue(Cue::Clang(hand + d * near));
    }

    /// Pulls whoever hangs on a hook, until they are there or let go.
    pub fn reel(&mut self) {
        let Some(h) = &mut self.tricks.hook else { return };
        h.t += 1;
        let (p, t) = (h.p, h.t);
        let to = p - self.me.mid();
        let gone = !self.site.w.solid(p + to.unit() * 1.5) && self.site.bodies.list.iter().all(|b| !b.near(p, 3.0));
        if to.len() < 11.0 || t > 150 || gone || t > 12 && self.arm.jumped() || t > 16 && self.me.bumped.is_some() {
            // A little hop at the end, to get over an edge.
            self.me.v = self.me.v * 0.35 + V3::UP * 52.0;
            self.tricks.hook = None;
            return;
        }
        let k = (t as f32 / 14.0).min(1.0);
        self.me.v += (to.unit() * (165.0 * k) - self.me.v) * 0.3;
    }

    /// Lays beams from the feet towards where one aims: a bridge, or a ramp.
    fn lay_planks(&mut self) -> bool {
        let d = V3::looking(self.yaw, 0.0);
        let side = v3(-d.z, 0.0, d.x);
        let slope = self.pitch.tan().clamp(-0.6, 1.15);
        let slope = if slope.abs() < 0.12 { 0.0 } else { slope };
        let from = v3(self.me.p.x, self.me.p.y.floor(), self.me.p.z);
        let mut n = 0;
        'on: for k in 3..76 * 2 {
            let k = k as f32 * 0.5;
            let mut blocked = 0;
            for s in -7..=7 {
                let y = if slope == 0.0 { -1.0 } else { slope * k };
                let c = cell(from + d * k + side * (s as f32 * 0.5) + V3::UP * (y + 0.5));
                for up in 0..2 {
                    let c = [c[0], c[1] - up, c[2]];
                    let m = self.site.w.get(c);
                    if is(m, F_OPEN) || is(m, F_LIQUID) {
                        self.site.w.set(c, BEAM);
                        n += 1;
                    } else if is(m, F_SOLID) && m != BEAM {
                        blocked += 1;
                    }
                }
            }
            // Past the edge one stands on, it ends at the first wall.
            if k > 24.0 && blocked > 16 {
                break 'on;
            }
        }
        n > 40
    }

    /// A flask breaks, maybe on a foe.
    pub fn smash(&mut self, t: Tool, p: V3, on: Option<usize>) {
        match t {
            Tool::OilFlask => {
                self.site.w.splash(p, 6.5, OIL, 210);
                self.cue(Cue::Burst(p, 7.0, 0x504038));
            }
            Tool::AcidVial => {
                self.site.w.splash(p, 5.2, ACID, 200);
                self.cue(Cue::Burst(p, 8.0, Effect::Raw.rgb()));
                self.spatter(p, 14.0, 1.0, Effect::Raw, 240);
            }
            Tool::FrostFlask => {
                freeze(&mut self.site.w, p, 20.0);
                self.site.w.splash(p, 5.0, SNOW, 90);
                self.cue(Cue::Burst(p, 22.0, Effect::Chill.rgb()));
                self.spatter(p, 25.0, 0.5, Effect::Chill, 300);
            }
            Tool::Blink => self.blink(p, on),
            Tool::Rift => self.tricks.rifts.push(Rift { p, t: PULL }),
            _ => {}
        }
    }

    fn spatter(&mut self, p: V3, r: f32, k: f32, e: Effect, n: u32) {
        let harm = self.might() * k;
        for i in 0..self.foes.len() {
            if self.foes[i].hp > 0.0 && self.foes[i].a.off(p) < r {
                self.foes[i].ail(e, n);
                self.strike(i, harm, V3::ZERO, Blow::Edge);
            }
        }
    }

    /// Puts the player where the stone landed, and whoever it hit where the
    /// player was.
    fn blink(&mut self, p: V3, on: Option<usize>) {
        let from = self.me.p;
        let near = Near::new(&self.site.w, &self.site.bodies.list, p, 50.0);
        let aim = on.map_or(p, |i| self.foes[i].a.p);
        let spot = (0..14).find_map(|k| {
            let k = k as f32;
            [V3::ZERO, V3::UP * -4.0, V3::UP, v3(1.0, 0.3, 0.0), v3(-1.0, 0.3, 0.0), v3(0.0, 0.3, 1.0), v3(0.0, 0.3, -1.0)].iter().map(|&d| aim + d * k).find(|&q| self.me.fits(&near, q))
        });
        let Some(to) = spot else { return self.cue(Cue::Not) };
        if let Some(i) = on.filter(|&i| !self.foes[i].kind.boss()) {
            self.foes[i].a.p = from + V3::UP * 0.1;
            self.foes[i].stun(50);
        }
        self.cue(Cue::Arc(self.me.mid(), to + V3::UP * 7.0));
        (self.me.p, self.me.v) = (to, V3::ZERO);
        self.arm.safe = self.arm.safe.max(20);
        self.cue(Cue::Burst(to + V3::UP * 7.0, 9.0, 0xC0A0FF));
    }

    fn pull_rifts(&mut self) {
        let mut all = std::mem::take(&mut self.tricks.rifts);
        all.retain_mut(|r| {
            r.t -= 1;
            for b in &mut self.site.bodies.list {
                let d = r.p - b.pos;
                if !b.held && d.len() < 64.0 && d.len() > 3.0 {
                    b.vel += d.unit() * 13.0 + V3::UP * 2.0;
                    (b.still, b.mine, b.met) = (0, true, 30);
                }
            }
            for f in &mut self.foes {
                let d = r.p - f.a.mid();
                if d.len() < 64.0 && f.hp > 0.0 {
                    let heavy = f.kit().weight >= 2.5;
                    f.a.v += (d.unit() * (d.len() * 4.0).min(80.0) - f.a.v) * if heavy { 0.05 } else { 0.2 };
                    if !heavy {
                        f.a.ground = false;
                        f.stun(6);
                    }
                }
            }
            for _ in 0..24 {
                // Loose cells, a few at a time.
                let o = self.rng.ball() * 38.0;
                let i = index(cell(r.p + o).map(|v| v.max(1)));
                if i < self.site.w.mat.len() && is(self.site.w.mat[i], F_POWDER | F_LIQUID) && self.site.w.mat[i] != LAVA {
                    let m = self.site.w.mat[i];
                    self.site.w.put(i, AIR, 0);
                    self.site.crumbs.push((m, r.p + o, o * -2.0));
                }
            }
            if r.t == 0 {
                let harm = self.might() * 3.0;
                self.burst(r.p, 26.0 * self.hero.sapper(), harm, Effect::Shock, None);
            }
            r.t > 0
        });
        self.tricks.rifts.append(&mut all);
    }

    fn lure(&mut self) {
        let Some(mut d) = self.tricks.decoy.take() else { return };
        d.t -= 1;
        let near = Near::new(&self.site.w, &self.site.bodies.list, d.a.mid(), 24.0);
        if d.a.ground {
            d.a.v = d.a.v * 0.8;
        }
        d.a.go(&near, self.falls(), DT);
        if d.t > 0 {
            self.tricks.decoy = Some(d);
        } else {
            self.cue(Cue::Burst(d.a.mid(), 8.0, 0x808090));
            if d.shadow {
                let harm = self.might() * 1.2;
                self.burst(d.a.mid(), 24.0, harm, Effect::Shock, None);
            }
        }
    }

    /// Whom foes go for: where their feet are, and the middle of them.
    pub fn prey(&self) -> (V3, V3) {
        self.tricks.decoy.as_ref().map_or((self.me.p, self.me.mid()), |d| (d.a.p, d.a.mid()))
    }
}

/// What a mason's blocks shed.
const GRAVELSTONE: Mat = BOULDER;

/// What loose stuff becomes when it is pressed into a block.
fn pressed(m: Mat) -> Mat {
    match m {
        SAND => CLAY,
        SNOW => ICE,
        SPLINT => WOOD,
        ASH => CLAY,
        LOAM => DIRT,
        GRAVEL => ROCK,
        m => m,
    }
}

impl Rampart {
    /// Whether somebody of this width stands in it.
    fn holds(&self, p: V3, r: f32) -> bool {
        let o = (p - self.at).flat();
        o.dot(self.d).abs() < WALL.1 + r && o.dot(v3(-self.d.z, 0.0, self.d.x)).abs() < WALL.0 + r * 0.5
    }
    /// The cells of one row of it.
    fn row(&self, y: i32) -> Vec<Cell> {
        let c = cell(self.at + V3::UP * 0.1);
        let k = WALL.0 as i32 + 1;
        let mut out = Vec::new();
        for z in -k..=k {
            for x in -k..=k {
                let q = [c[0] + x, c[1] + y, c[2] + z];
                let o = (middle(q) - self.at).flat();
                if inside(q) && o.dot(self.d).abs() <= WALL.1 && o.dot(v3(-self.d.z, 0.0, self.d.x)).abs() <= WALL.0 {
                    out.push(q);
                }
            }
        }
        out
    }
}

/// Turns water to ice, lava to stone, and puts out what burns.
pub fn freeze(w: &mut Cells, p: V3, r: f32) {
    let mut all = Vec::new();
    Cells::ball(p, r, |i, _, _| all.push(i));
    for i in all {
        match w.mat[i] {
            WATER | BLOOD => w.put(i, ICE, 0),
            LAVA => w.put(i, OBSIDIAN, 0),
            FIRE => w.put(i, AIR, 0),
            EMBER => w.put(i, WOOD, 0),
            _ => {}
        }
    }
}
