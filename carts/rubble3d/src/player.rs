//! The player: moving, striking, and each class's special.

use crate::actor::*;
use crate::arms::*;
use crate::bodies::GRAVITY;
use crate::cells::*;
use crate::figure;
use crate::foes::Blow;
use crate::maths::*;
use crate::run::*;
use crate::shots::*;
use crate::site::DT;
use crate::stuff::*;

const JUMP: f32 = 66.0;
/// Ticks of a dodge, for most of which nothing hurts, and between two of them.
const DASH: u32 = 15;
const REST: u32 = 42;
/// Ticks for which nobody who was hit is hit again.
const SAFE: u32 = 36;
/// How fast one lands before it hurts.
const FALL: f32 = 195.0;

/// What a player is and carries from layer to layer.
#[derive(Clone, Debug, PartialEq)]
pub struct Hero {
    pub class: Class,
    pub hp: f32,
    pub level: u32,
    pub xp: f32,
    pub boons: [u8; BOONS.len()],
    /// Boons one may still choose.
    pub owed: u32,
    pub bombs: u32,
    pub element: Element,
    pub kills: u32,
    pub time: u32,
    /// The second wind of this layer is spent.
    pub winded: bool,
}

impl Hero {
    pub fn new(class: Class) -> Hero {
        Hero {
            class, hp: class.stats().hp, level: 1, xp: 0.0, boons: [0; BOONS.len()], owed: 0,
            bombs: if class == Class::Pick { 5 } else { 2 }, element: Element::Fire, kills: 0, time: 0, winded: false,
        }
    }
    pub fn boon(&self, b: Boon) -> f32 {
        self.boons[b as usize] as f32
    }
    pub fn most(&self) -> f32 {
        self.class.stats().hp + HEALTH * (self.level - 1) as f32 + 20.0 * self.boon(Boon::Vigor)
    }
    fn swift(&self) -> f32 {
        1.0 + worth::SWIFT * self.boon(Boon::Swift)
    }
    pub fn cooldown(&self) -> u32 {
        (self.class.stats().cooldown as f32 * worth::FOCUS.powi(self.boons[Boon::Focus as usize] as i32)) as u32
    }
    fn power(&self) -> u8 {
        (self.class.stats().power + self.boons[Boon::Breaker as usize]).min(4)
    }
    fn wide(&self) -> f32 {
        1.0 + 0.2 * self.boon(Boon::Breaker)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Act {
    #[default]
    Ready,
    Wind,
    Swing,
    Recover,
}

/// What the player is about.
#[derive(Clone, Debug, Default)]
pub struct Arm {
    pub act: Act,
    pub t: u32,
    /// Which way the blade goes: it alternates.
    pub back: bool,
    /// How far a bow is drawn, 0 to 1.
    pub draw: f32,
    /// Ticks until the special is ready, and what is left of one that goes on.
    pub cool: u32,
    pub special: u32,
    pub way: V3,
    pub dash: u32,
    pub rest: u32,
    pub safe: u32,
    pub burn: u32,
    pub flash: u32,
    pub blows: u32,
    /// Ticks for which each kill of a streak still counts.
    pub streak: Vec<u32>,
    jumps: i32,
    coyote: u32,
    want: u32,
    held: bool,
    walled: (u32, V3),
    /// How far through a stride.
    pub walk: f32,
    pub pace: f32,
    /// No blow just after a menu.
    pub quiet: u32,
    was_special: bool,
}

impl Run {
    pub fn act(&mut self, i: &Input) {
        let s = self.hero.class.stats();
        let a = &mut self.arm;
        for t in [&mut a.cool, &mut a.rest, &mut a.safe, &mut a.flash, &mut a.coyote, &mut a.want, &mut a.quiet, &mut a.walled.0] {
            *t = t.saturating_sub(1);
        }
        a.streak.iter_mut().for_each(|t| *t -= 1);
        a.streak.retain(|&t| t > 0);
        let look = V3::looking(self.yaw, 0.0);
        let right = V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0);
        let wish = (look * i.ahead + right * i.side).at_most(1.0);
        // --------------------------------------------------------------- moving
        if i.jump && !a.held {
            a.want = 8;
        }
        let let_go = a.held && !i.jump;
        a.held = i.jump;
        if self.me.ground {
            a.coyote = 7;
            a.jumps = s.air_jumps + self.hero.boons[Boon::Feather as usize] as i32;
        }
        if let Some(n) = self.me.bumped {
            a.walled = (8, n);
        }
        let swims = self.me.wet > 0.5;
        let mut jumped = false;
        if a.want > 0 {
            if a.coyote > 0 {
                self.me.v.y = JUMP;
                jumped = true;
            } else if a.walled.0 > 0 && !swims {
                self.me.v = a.walled.1 * 62.0 + V3::UP * (JUMP * 0.95);
                a.walled.0 = 0;
                jumped = true;
            } else if a.jumps > 0 && !swims {
                a.jumps -= 1;
                self.me.v.y = JUMP * 0.95;
                jumped = true;
            }
            if jumped {
                (a.want, a.coyote) = (0, 0);
                self.me.ground = false;
                self.cues.push(Cue::Jump);
            }
        }
        if let_go && self.me.v.y > 26.0 && !jumped {
            self.me.v.y *= 0.55;
        }
        if i.dodge && a.rest == 0 && a.dash == 0 {
            a.dash = DASH;
            a.rest = REST;
            a.way = if wish.len2() > 0.1 { wish.unit() } else { look };
            self.cues.push(Cue::Dash);
        }
        let busy = match a.act {
            Act::Wind if self.hero.class == Class::Hammer => 0.55,
            Act::Wind | Act::Swing => 0.8,
            _ => 1.0,
        };
        let slow = if a.draw > 0.1 { 0.6 } else { 1.0 } * if swims { 0.62 } else if self.me.wet > 0.1 { 0.8 } else { 1.0 };
        let to = wish * (s.speed * self.hero.swift() * busy * slow);
        let grip = if self.me.ground { 0.24 } else { 0.075 };
        if a.dash > 0 {
            a.dash -= 1;
            let v = a.way * if a.dash > 3 { 185.0 } else { 100.0 };
            (self.me.v.x, self.me.v.z) = (v.x, v.z);
            self.me.v.y = self.me.v.y.max(-20.0);
        } else {
            self.me.v.x += (to.x - self.me.v.x) * grip;
            self.me.v.z += (to.z - self.me.v.z) * grip;
        }
        let mut gravity = GRAVITY;
        if self.me.wet > 0.35 {
            gravity *= 0.25;
            self.me.v.y *= 0.93;
            if i.jump {
                self.me.v.y = (self.me.v.y + 5.0).min(38.0);
                // Out over the edge.
                if self.me.bumped.is_some() && self.me.wet < 0.85 {
                    self.me.v.y = 58.0;
                }
            }
        }
        let near = Near::new(&self.site.w, &self.site.bodies.list, self.me.mid(), 24.0);
        // Pulls itself up what it nearly got over.
        if !self.me.ground && self.me.bumped.is_some() && wish.len2() > 0.2 && self.me.v.y < 34.0 && self.me.v.y > -70.0 {
            let to = self.me.p + wish.unit() * 2.0;
            if let Some(up) = (1..=9).find(|&u| self.me.fits(&near, to + V3::UP * u as f32)) {
                self.me.v.y = (2.0 * GRAVITY * (up as f32 + 1.0)).sqrt();
            }
        }
        self.me.go(&near, gravity, DT);
        self.lag = (self.lag + self.me.lift) * 0.78;
        let landed = self.me.landed;
        let speed = self.me.v.flat().len();
        let a = &mut self.arm;
        a.pace += ((speed / 60.0).min(1.1) * self.me.ground as u32 as f32 - a.pace) * 0.2;
        let was = a.walk;
        a.walk += speed * DT * 0.17;
        if self.me.ground && (was / 3.14159) as u32 != (a.walk / 3.14159) as u32 {
            self.cues.push(Cue::Step);
        }
        if landed > 40.0 && self.me.wet < 0.3 {
            self.cues.push(Cue::Land(landed));
            // The way in is a long way down, and a soft one.
            if landed > FALL && self.tick > 200 {
                self.hurt((landed - FALL) * 0.4 + 4.0, None, "A LONG FALL");
            }
        }
        self.suffer();
        if self.phase != Phase::Play {
            return;
        }
        // ------------------------------------------------------------- striking
        self.wield(i);
        self.special(i);
        if i.bomb {
            if self.hero.bombs > 0 {
                self.hero.bombs -= 1;
                let v = self.look() * 118.0 + V3::UP * 26.0 + self.me.v.flat() * 0.4;
                let harm = 34.0 * (1.0 + 0.05 * self.hero.level as f32);
                self.shoot(self.head() + self.look() * 3.0, v, Shell::Bomb, harm, true);
            } else {
                self.cue(Cue::Not);
            }
        }
    }

    /// What lava, fire and acid do, and what heals by itself.
    fn suffer(&mut self) {
        let ward = worth::WARD.powi(self.hero.boons[Boon::Ward as usize] as i32);
        // Whoever throws the stuff about is used to it.
        let used = if self.hero.class == Class::Staff { 0.4 } else { 1.0 };
        let k = sting(self.depth).sqrt() * ward * used;
        let (mut fire, mut acid) = (0, 0);
        for y in 0..5 {
            for (x, z) in [(0.0, 0.0), (0.9, 0.9), (-0.9, 0.9), (0.9, -0.9), (-0.9, -0.9)] {
                match self.site.w.get(cell(self.me.p + v3(x * self.me.r, y as f32 * 2.9 + 0.3, z * self.me.r))) {
                    FIRE => fire += 1,
                    ACID => acid += 1,
                    _ => {}
                }
            }
        }
        let every = self.tick % 20 == 0;
        if self.me.liquid == LAVA {
            self.me.v.y = self.me.v.y.max(-8.0);
            self.arm.burn = 90;
            if every {
                self.sear(9.0 * k, "LAVA");
            }
        } else if self.me.wet > 0.3 {
            self.arm.burn = 0;
        } else if fire > 1 && self.arm.dash == 0 {
            self.arm.burn = self.arm.burn.max(45);
        }
        if acid > 1 && every {
            self.sear(4.0 * k, "ACID");
        }
        if self.arm.burn > 0 {
            self.arm.burn -= 1;
            if every {
                if self.hero.boon(Boon::FireHeart) > 0.0 && self.me.liquid != LAVA {
                    self.heal(worth::HEART / 3.0);
                } else {
                    self.sear(2.2 * k, "FIRE");
                }
            }
        }
        if self.tick % 60 == 0 && self.hero.boon(Boon::Regrowth) > 0.0 {
            self.hero.hp = (self.hero.hp + worth::REGROWTH * self.hero.boon(Boon::Regrowth)).min(self.hero.most());
        }
    }

    /// Hurt by what one stands in: no armour, and no respite after it.
    fn sear(&mut self, harm: f32, why: &'static str) {
        if self.phase == Phase::Play {
            self.arm.flash = 8;
            self.lose(harm, why);
        }
    }

    /// Hurts the player, unless they are safe just now.
    pub fn hurt(&mut self, harm: f32, from: Option<V3>, why: &'static str) -> bool {
        if self.phase != Phase::Play || self.arm.safe > 0 || self.arm.dash > 3 || harm <= 0.0 {
            return false;
        }
        let harm = harm * worth::ARMOUR.powi(self.hero.boons[Boon::Armour as usize] as i32);
        self.arm.safe = SAFE;
        self.arm.flash = 14;
        self.shake += (harm * 0.09).min(2.5);
        if let Some(p) = from {
            let away = (self.me.mid() - p).flat().unit();
            self.me.v += away * 34.0;
        }
        self.lose(harm, why);
        true
    }

    fn lose(&mut self, harm: f32, why: &'static str) {
        self.hero.hp -= harm;
        self.cue(Cue::Hurt(harm));
        if self.hero.hp > 0.0 {
            return;
        }
        if self.hero.boon(Boon::SecondWind) > 0.0 && !self.hero.winded {
            self.hero.winded = true;
            self.hero.hp = self.hero.most() * worth::WIND;
            self.arm.safe = 120;
            return self.cue(Cue::Got("SECOND WIND"));
        }
        self.hero.hp = 0.0;
        self.why = why;
        self.phase = Phase::Dead(0);
        self.cue(Cue::Died);
        let fig = figure::hero(self.hero.class);
        let pose = self.stance();
        self.come_apart(&fig, &pose, self.me.v * 0.7);
    }

    // ------------------------------------------------------------------ weapons

    /// How much a blow does before it lands on anybody.
    pub fn might(&self) -> f32 {
        let h = &self.hero;
        let lust = (self.arm.streak.len().min(8) as f32) * worth::LUST * h.boon(Boon::Bloodlust);
        h.class.stats().damage * DAMAGE.powi(h.level as i32 - 1) * (1.0 + worth::EDGE * h.boon(Boon::Edge) + lust)
    }

    fn wield(&mut self, i: &Input) {
        let s = self.hero.class.stats();
        let fast = self.hero.swift();
        let ticks = |t: u32| (t as f32 / fast).round().max(1.0) as u32;
        let strike = i.strike && self.arm.quiet == 0;
        self.arm.t += 1;
        if self.hero.class == Class::Bow {
            // Drawn for as long as it is held.
            if self.arm.act == Act::Recover {
                if self.arm.t > ticks(s.recover) {
                    self.arm.act = Act::Ready;
                }
                return;
            }
            if strike {
                self.arm.draw = (self.arm.draw + fast / s.windup as f32).min(1.0);
            } else if self.arm.draw > 0.0 {
                let k = self.arm.draw;
                self.arm.draw = 0.0;
                if k > 0.25 {
                    let harm = self.might() * (0.35 + 0.9 * k * k);
                    self.loose(Shell::Arrow, 120.0 + 230.0 * k, harm);
                    (self.arm.act, self.arm.t) = (Act::Recover, 0);
                }
            }
            return;
        }
        match self.arm.act {
            Act::Ready => {
                if strike {
                    (self.arm.act, self.arm.t) = (Act::Wind, 0);
                }
            }
            Act::Wind => {
                if self.arm.t >= ticks(s.windup) {
                    (self.arm.act, self.arm.t) = (Act::Swing, 0);
                    self.arm.back = !self.arm.back;
                    self.cue(Cue::Swing(self.hero.class));
                    self.blow();
                }
            }
            Act::Swing => {
                if self.arm.t >= s.swing {
                    (self.arm.act, self.arm.t) = (Act::Recover, 0);
                }
            }
            Act::Recover => {
                if self.arm.t >= ticks(s.recover) {
                    (self.arm.act, self.arm.t) = (Act::Ready, 0);
                }
            }
        }
    }

    /// Where the hands are.
    fn hand(&self) -> V3 {
        self.me.p + V3::UP * 9.5
    }

    /// From the hands to what is aimed at.
    fn way(&self) -> V3 {
        let (at, _) = self.aim();
        let to = at - self.hand();
        if to.len() > 9.0 { to.unit() } else { self.look() }
    }

    fn loose(&mut self, kind: Shell, speed: f32, harm: f32) {
        let from = self.hand() + V3::UP * 1.5;
        let (at, _) = self.aim();
        let to = at - from;
        let d = if to.len() > 9.0 { to.unit() } else { self.look() };
        let mut v = d * speed;
        if kind == Shell::Arrow {
            // Held a little high, as an archer would.
            v.y += 0.5 * GRAVITY * 0.35 * (to.len().min(220.0) / speed) * 0.85;
        }
        let from = if self.site.w.sees(from, from + d * 3.0) { from + d * 3.0 } else { from };
        self.shoot(from, v, kind, harm, true);
    }

    fn blow(&mut self) {
        let class = self.hero.class;
        let s = class.stats();
        self.arm.blows += 1;
        let harm = self.might();
        if class == Class::Staff {
            let e = self.hero.element;
            return self.loose(Shell::Bolt(e), 185.0, harm);
        }
        let (hand, d) = (self.hand(), self.way());
        let hits = self.sweep(hand, d, s.reach, s.arc, harm, s.shove);
        // And what isn't anybody.
        let power = self.hero.power();
        let wide = self.hero.wide();
        let wall = self.site.cast(hand - d * 2.0, d, s.reach + 2.0).map(|h| h.0);
        match class {
            Class::Sword | Class::Dagger => {
                let side = d.cross(V3::UP).unit();
                let n = side.cross(d).unit();
                // Now rising, now falling.
                let lean = if self.arm.back { 0.35 } else { -0.35 };
                let n = (n + side * lean).unit();
                self.site.slice(hand, d, n, s.reach, 2);
                if power > 2 {
                    if let Some(h) = wall {
                        self.site.dig(hand + d * h.t, 2.6 * wide, power);
                    }
                }
            }
            Class::Hammer => {
                if let Some(h) = wall {
                    let p = hand + d * (h.t - 1.0);
                    self.site.dig(p, 6.2 * wide, power);
                    self.shake += 0.8;
                }
            }
            Class::Pick => {
                if let Some(h) = wall {
                    self.site.dig(hand + d * h.t, 5.8 * wide, power);
                    // High enough to walk on into.
                    self.site.dig(hand + d * h.t - V3::UP * 4.0, 5.0 * wide, power);
                }
            }
            _ => {}
        }
        if let Some(h) = wall {
            let p = hand + d * (h.t - 2.0);
            self.site.shove(p + d * 2.0, 9.0, (d + V3::UP * 0.25) * s.shove, true);
            self.site.knock(p + d * 2.5, 3.5);
            if info(h.m).hard > power && hits == 0 {
                self.cue(Cue::Clang(p));
            }
        }
        if self.hero.boon(Boon::Blasting) > 0.0 && self.arm.blows % 3 == 0 && (hits > 0 || wall.is_some()) {
            let at = wall.map_or(s.reach * 0.7, |h| h.t.min(s.reach * 0.7));
            let k = 0.4 + 0.3 * self.hero.boon(Boon::Blasting);
            self.site.boom(hand + d * at, 10.0, harm * k, true, 1);
        }
        if hits > 0 {
            self.pause = if class == Class::Hammer { 4 } else { 2 };
        }
    }

    /// Hits everybody in reach and within an arc. Returns how many.
    pub fn sweep(&mut self, p: V3, d: V3, reach: f32, arc: f32, harm: f32, shove: f32) -> u32 {
        let mut hits = 0;
        for i in 0..self.foes.len() {
            let f = &self.foes[i];
            if f.hp <= 0.0 || f.a.off(p) > reach {
                continue;
            }
            let to = f.a.mid() - p;
            // The nearer, the more of the arc it fills.
            let slack = (f.a.r.max(f.a.h * 0.4) / to.len().max(1.0)).atan();
            let turn = to.unit().dot(d).clamp(-1.0, 1.0).acos();
            if turn > arc + slack && f.a.ray(p, d, 1.5).is_none_or(|t| t > reach) || !self.site.w.sees(p, f.a.mid()) && !self.site.w.sees(p, f.a.p + V3::UP * (f.a.h * 0.9)) {
                continue;
            }
            let mut harm = harm;
            if self.hero.class == Class::Dagger && V3::looking(f.yaw, 0.0).dot(to.flat().unit()) > 0.3 {
                harm *= 3.0;
            }
            let v = (to.flat().unit() + V3::UP * 0.25) * shove;
            self.strike(i, harm, v, Blow::Blade);
            hits += 1;
        }
        hits
    }

    // ------------------------------------------------------------------ specials

    fn special(&mut self, i: &Input) {
        let press = i.special && !self.arm.was_special && self.arm.quiet == 0;
        self.arm.was_special = i.special;
        let class = self.hero.class;
        if press && self.arm.cool == 0 && self.arm.special == 0 {
            self.arm.cool = self.hero.cooldown();
            let harm = self.might();
            let d = self.way();
            match class {
                Class::Sword => {
                    self.shoot(self.hand() + d * 4.0, d * 210.0, Shell::Crescent, harm * 1.5, true);
                }
                Class::Dagger => {
                    self.arm.special = 13;
                    self.arm.way = if self.me.ground { v3(d.x, d.y.max(0.0), d.z).unit() } else { d };
                    self.cue(Cue::Dash);
                }
                Class::Hammer => {
                    self.me.v.y = if self.me.ground { 38.0 } else { -60.0 };
                    self.arm.special = 60;
                }
                Class::Bow => {
                    let (at, _) = self.aim();
                    let at = at + V3::UP * 2.0;
                    let top = self.site.w.cast(at, V3::UP, 48.0).map_or(48.0, |h| h.t - 2.0).max(4.0);
                    for _ in 0..11 {
                        let o = self.rng.ball() * 11.0;
                        let p = at + v3(o.x, top - self.rng.between(0.0, 3.0), o.z);
                        if !self.site.w.solid(p) {
                            let v = v3(o.z * 0.6, -self.rng.between(90.0, 170.0), o.x * 0.6);
                            self.shoot(p, v, Shell::Arrow, harm * 0.7, true);
                        }
                    }
                }
                Class::Staff => self.arm.special = 44,
                Class::Pick => {
                    self.arm.special = 20;
                    self.arm.way = d;
                    self.cue(Cue::Dash);
                }
            }
        } else if press && class == Class::Staff && self.arm.special == 0 {
            // Without a stream, there is still the choice of what comes next.
            self.hero.element = self.hero.element.next();
            self.cue(Cue::Got(self.hero.element.name()));
        }
        if self.arm.special == 0 {
            return;
        }
        self.arm.special -= 1;
        let left = self.arm.special;
        let harm = self.might();
        match class {
            Class::Dagger | Class::Pick => {
                let d = self.arm.way;
                self.me.v = d * if class == Class::Pick { 125.0 } else { 215.0 };
                self.arm.safe = self.arm.safe.max(6);
                if class == Class::Pick {
                    let p = self.me.mid() + d * 6.0;
                    let r = 8.6 * self.hero.wide().sqrt();
                    self.site.dig(p, r, self.hero.power().max(3));
                    self.site.dig(p - V3::UP * 1.0, r, self.hero.power().max(3));
                    self.site.shove(p, 9.0, d * 90.0, true);
                }
                if left % 4 == 0 {
                    for k in 0..self.foes.len() {
                        if self.foes[k].a.off(self.me.mid()) < 9.0 {
                            self.strike(k, harm * if class == Class::Pick { 0.8 } else { 0.5 }, d * 40.0, Blow::Blade);
                            if k < self.foes.len() {
                                self.foes[k].stun(if class == Class::Pick { 20 } else { 75 });
                                if class == Class::Dagger {
                                    self.foes[k].yaw = self.yaw;
                                }
                            }
                        }
                    }
                }
                if left == 0 {
                    self.me.v = self.me.v * 0.3;
                }
            }
            Class::Hammer => {
                if self.me.ground && left < 56 || left == 0 {
                    self.arm.special = 0;
                    let p = self.me.p;
                    self.cue(Cue::Slam(p));
                    self.shake += 2.6;
                    for k in 0..9 {
                        let a = k as f32 * 0.7;
                        let o = v3(a.cos(), 0.0, a.sin()) * (9.0 + (k % 3) as f32 * 5.0);
                        self.site.dig(p + o - V3::UP * 1.0, 3.2, 3);
                    }
                    self.site.knock(p + V3::UP * 4.0, 24.0);
                    self.site.shove(p, 26.0, V3::UP * 85.0, true);
                    for k in 0..self.foes.len() {
                        let f = &self.foes[k];
                        if f.a.off(p) < 27.0 {
                            let v = (f.a.mid() - p).flat().unit() * 70.0 + V3::UP * 75.0;
                            self.strike(k, harm * 1.1, v, Blow::Blade);
                            if k < self.foes.len() {
                                self.foes[k].stun(45);
                            }
                        }
                    }
                }
            }
            Class::Staff => {
                if left % 3 == 0 {
                    let e = self.hero.element;
                    let d = self.way();
                    let spread = self.rng.ball() * 9.0;
                    self.shoot(self.hand() + d * 4.0, d * 130.0 + spread + V3::UP * 8.0, Shell::Bolt(e), harm * 0.42, true);
                }
                if left == 0 {
                    self.hero.element = self.hero.element.next();
                    self.cue(Cue::Got(self.hero.element.name()));
                }
            }
            _ => {}
        }
    }

    // --------------------------------------------------------------- how it looks

    pub fn stance(&self) -> figure::Pose {
        let s = self.hero.class.stats();
        let a = &self.arm;
        let mut q = figure::Pose::at(self.me.p - V3::UP * self.lag, self.yaw);
        q.walk = a.walk * 3.0;
        q.pace = a.pace;
        q.look = self.pitch * 0.6;
        q.lean = a.pace * 0.14;
        if !self.me.ground {
            (q.walk, q.pace) = (0.9, 0.8);
            q.left = 0.5;
        }
        if a.dash > 0 {
            q.lean = 0.75;
        }
        let up = 1.45 + self.pitch;
        match self.hero.class {
            Class::Bow => {
                let k = a.draw;
                if k > 0.0 || a.act == Act::Recover {
                    q.right = up;
                    q.left = up - 0.1;
                    q.wrist = 1.57;
                    q.across = 0.2 * k;
                }
            }
            Class::Staff => {
                q.wrist = 1.35;
                q.right = 0.55;
                match a.act {
                    Act::Wind => q.right = up + 0.7,
                    Act::Swing | Act::Recover => q.right = up - (a.t as f32 / 20.0).min(1.0) * 0.5,
                    Act::Ready => {}
                }
                if a.special > 0 {
                    q.right = up;
                }
            }
            c => {
                let k = a.t as f32;
                let over = matches!(c, Class::Hammer | Class::Pick);
                match a.act {
                    Act::Wind => {
                        let k = k / s.windup as f32;
                        if over { (q.right, q.wrist) = (0.4 + 2.5 * k, 1.2) } else { (q.right, q.across, q.wrist) = (1.3, if a.back { 1.1 } else { -1.1 } * k, 0.6) }
                    }
                    Act::Swing => {
                        let k = (k / s.swing as f32).min(1.0);
                        if over { (q.right, q.wrist, q.lean) = (2.9 - 2.4 * k + self.pitch * 0.5, 1.2, 0.35 * k) } else {
                            let from = if a.back { -1.3 } else { 1.3 };
                            (q.right, q.across, q.wrist) = (up, from - 2.0 * from * k, 0.2);
                        }
                    }
                    Act::Recover => {
                        let k = 1.0 - k / s.recover as f32;
                        if over { (q.right, q.wrist, q.lean) = (0.5, 1.2, 0.35 * k) } else {
                            let from = if a.back { 1.3 } else { -1.3 };
                            (q.right, q.across, q.wrist) = (0.3 + 1.0 * k, from * k, 1.2 - k);
                        }
                    }
                    Act::Ready => (q.right, q.wrist) = (0.35, 1.0),
                }
                if a.special > 0 {
                    (q.right, q.wrist, q.lean) = (if c == Class::Hammer { 2.9 } else { 1.5 }, 0.3, if c == Class::Hammer { 0.0 } else { 0.8 });
                }
            }
        }
        q
    }
}
