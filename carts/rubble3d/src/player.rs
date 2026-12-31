//! The player: moving, striking, and each class's special.

use crate::actor::*;
use crate::arms::*;
use crate::ladder::fitted;
use crate::relics::Relic;
use crate::specials::*;
use crate::tricks::*;
use crate::bodies::GRAVITY;
use crate::cells::*;
use crate::figure;
use crate::foes::Blow;
use crate::maths::*;
use crate::run::*;
use crate::shots::*;
use crate::site::DT;
use crate::stuff::*;

pub(crate) const JUMP: f32 = 66.0;
/// Ticks of a dodge, for most of which nothing hurts, and between two of them.
const DASH: u32 = 15;
const REST: u32 = 42;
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
    /// What is fitted to the weapon, and how often.
    pub mods: [u8; MODS.len()],
    /// Tools and how many of each; the first is in hand.
    pub tools: Vec<(Tool, u32)>,
    /// Boons one may still choose.
    pub owed: u32,
    pub gold: u32,
    /// Bargains struck: foes hit harder for each, and health given for good.
    pub curses: u32,
    pub dues: f32,
    pub element: Element,
    pub kills: u32,
    pub time: u32,
    /// The second wind of this layer is spent.
    pub winded: bool,
    /// Which relics are owned, a bit for each.
    pub relics: u32,
    /// Where one has been, and what is gone there.
    pub realm: crate::realm::Realm,
    /// What the village thinks one is worth, and has to do.
    pub town: crate::town::Town,
}

impl Hero {
    pub fn new(class: Class) -> Hero {
        Hero {
            class, hp: class.stats().hp, level: 1, xp: 0.0, boons: [0; BOONS.len()], mods: [0; MODS.len()],
            tools: vec![(Tool::Bomb, if class == Class::Pick { 5 } else { 2 })],
            owed: 0, gold: 0, curses: 0, dues: 0.0, element: Element::Fire, kills: 0, time: 0, winded: false, relics: 0, realm: Default::default(), town: Default::default(),
        }
    }
    pub fn boon(&self, b: Boon) -> f32 {
        self.boons[b as usize] as f32
    }
    pub fn has(&self, b: Boon) -> i32 {
        self.boons[b as usize] as i32
    }
    /// How often a mod is fitted.
    pub fn fit(&self, m: Mod) -> i32 {
        self.mods[m as usize] as i32
    }
    pub fn tool(&self) -> Option<Tool> {
        self.tools.first().map(|t| t.0)
    }
    /// How many of a tool there are.
    pub fn count(&self, t: Tool) -> u32 {
        self.tools.iter().find(|x| x.0 == t).map_or(0, |x| x.1)
    }
    pub fn give(&mut self, t: Tool) {
        let n = if t == Tool::Grapple { 1 } else { t.bundle() + self.has(Boon::Pockets) as u32 };
        match self.tools.iter_mut().find(|x| x.0 == t) {
            Some(_) if t == Tool::Grapple => {}
            Some(x) => x.1 = (x.1 + n).min(99),
            None => self.tools.push((t, n)),
        }
    }
    pub fn most(&self) -> f32 {
        (self.class.stats().hp + HEALTH * (self.level - 1) as f32 + worth::VIGOR * self.boon(Boon::Vigor) - self.dues).max(10.0)
    }
    fn swift(&self) -> f32 {
        1.0 + worth::SWIFT * self.boon(Boon::Swift)
    }
    /// How much faster than usual blows are.
    pub fn haste(&self) -> f32 {
        self.swift() * (1.0 + fitted::QUICK * self.fit(Mod::Quick) as f32) / (1.0 + fitted::HEAVY.1 * self.fit(Mod::Heavy) as f32)
    }
    pub fn reach(&self) -> f32 {
        self.class.stats().reach * self.long()
    }
    pub fn long(&self) -> f32 {
        1.0 + fitted::LONG * self.fit(Mod::Long) as f32
    }
    pub fn tier(&self) -> usize {
        tier(self.level)
    }
    pub fn cooldown(&self) -> u32 {
        (self.class.stats().cooldown as f32 * worth::FOCUS.powi(self.has(Boon::Focus))) as u32
    }
    pub fn power(&self) -> u8 {
        (self.class.stats().power + self.boons[Boon::Breaker as usize]).min(4)
    }
    fn wide(&self) -> f32 {
        1.0 + 0.2 * self.boon(Boon::Breaker)
    }
    fn shove(&self) -> f32 {
        self.class.stats().shove * (1.0 + worth::BREAKER * self.boon(Boon::Breaker))
    }
    /// What the level alone multiplies damage by.
    pub fn grown(&self) -> f32 {
        DAMAGE.powi(self.level as i32 - 1)
    }
    /// Chance of a critical hit, and what one multiplies damage by.
    pub fn crit(&self) -> (f32, f32) {
        let eye = self.boon(Boon::Eye);
        (CRIT.0 + worth::EYE * eye + fitted::KEEN * self.fit(Mod::Keen) as f32, CRIT.1 + worth::EYE_BY * eye)
    }
    /// How much more what lingers hurts foes: more for each level past the first
    /// of the mod that causes it.
    pub fn blight(&self, m: Mod) -> f32 {
        (1.0 + worth::BLIGHT * self.boon(Boon::Blight)) * fitted::festers(self.fit(m))
    }
    /// How much more falling and flying rubble hurts them.
    pub fn crusher(&self) -> f32 {
        1.0 + worth::CRUSHER * self.boon(Boon::Crusher) + fitted::magnet(self.fit(Mod::Magnet)).1
    }
    /// How much bigger blasts are.
    pub fn sapper(&self) -> f32 {
        1.0 + worth::SAPPER * self.boon(Boon::Sapper)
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
    /// Ticks left of what else ails one: `Effect` says what each does.
    pub chill: u32,
    pub poison: u32,
    pub bleed: u32,
    pub frozen: u32,
    /// Ticks for which a web sticks to one.
    pub web: u32,
    pub flash: u32,
    pub blows: u32,
    /// Ticks for which each kill of a streak still counts.
    pub streak: Vec<u32>,
    jumps: i32,
    coyote: u32,
    want: u32,
    pub(crate) held: bool,
    walled: (u32, V3),
    /// How far through a stride.
    pub walk: f32,
    pub pace: f32,
    /// No blow just after a menu.
    pub quiet: u32,
    was_special: bool,
    /// Jumped this tick.
    leapt: bool,
    /// Dodges left before a rest, and ticks since the last one.
    spare: u32,
    since: u32,
    /// Ticks in which a riposte still counts, and until a tool can be used again.
    pub riposte: u32,
    pub tool_wait: u32,
    pub lesson: Lesson,
    /// Whoever was hit by the special that goes on.
    pub been: Vec<u32>,
}

impl Arm {
    pub fn jumped(&self) -> bool {
        self.leapt || self.held && self.want > 0
    }
    /// Has taken hold of something: no jump is left over from before.
    pub(crate) fn catches(&mut self) {
        (self.want, self.coyote, self.held) = (0, 0, true);
    }
    pub(crate) fn jumps_again(&mut self, n: i32) {
        self.jumps = n;
    }
    pub(crate) fn sprung(&mut self) {
        (self.want, self.coyote, self.leapt) = (0, 0, true);
    }
}

/// Where somebody will be once all they pressed has come round, for showing it
/// to them at once. See `Run::foresee`.
pub struct Ahead {
    pub me: Actor,
    pub arm: Arm,
    pub lag: f32,
    /// Where they were just before the last of it.
    pub before: V3,
}

impl Run {
    /// Tries out some more keys of whoever's turn it is, as far as only how they
    /// move themselves matters, and leaves everything as it was.
    pub fn foresee<'a>(&mut self, keys: impl Iterator<Item = &'a Input>) -> Option<Ahead> {
        if self.phase != Phase::Play || self.tricks.grip.is_some() || self.tricks.hook.is_some() {
            return None;
        }
        let was = (self.me.clone(), self.arm.clone(), self.lag, self.yaw, self.cues.len());
        let mut before = self.me.p;
        for i in keys {
            before = self.me.p;
            let none = Input { yaw: i.yaw, pitch: i.pitch, ..Input::default() };
            let i = if i.away || self.cards.is_some() { &none } else { i };
            self.yaw = i.yaw;
            let (wish, look) = self.sets_out(i);
            self.moves(i, wish, look, false);
            if self.arm.frozen == 0 {
                self.motions(i);
            }
        }
        self.cues.truncate(was.4);
        self.yaw = was.3;
        let me = std::mem::replace(&mut self.me, was.0);
        let arm = std::mem::replace(&mut self.arm, was.1);
        let lag = std::mem::replace(&mut self.lag, was.2);
        Some(Ahead { me, arm, lag, before })
    }

    /// Shows them there, until it is called again with the same.
    pub fn trade_ahead(&mut self, a: &mut Ahead) {
        std::mem::swap(&mut self.me, &mut a.me);
        std::mem::swap(&mut self.arm, &mut a.arm);
        std::mem::swap(&mut self.lag, &mut a.lag);
    }

    /// `wield` without anything that comes of it.
    fn motions(&mut self, i: &Input) {
        if self.tricks.lance.is_some() || matches!(self.hero.class, Class::Flail | Class::Mason) {
            return;
        }
        let s = self.hero.class.stats();
        let fast = self.hero.haste();
        let ticks = |t: u32| (t as f32 / fast).round().max(1.0) as u32;
        let strike = i.strike && self.arm.quiet == 0;
        let a = &mut self.arm;
        a.t += 1;
        if self.hero.class == Class::Bow && a.act != Act::Recover {
            if strike {
                a.draw = (a.draw + fast / s.windup as f32).min(1.0);
            } else if a.draw > 0.0 {
                a.draw = 0.0;
                (a.act, a.t) = (Act::Recover, 0);
            }
            return;
        }
        match a.act {
            Act::Ready if strike => (a.act, a.t) = (Act::Wind, 0),
            Act::Wind if a.t >= ticks(s.windup) => {
                (a.act, a.t) = (Act::Swing, 0);
                a.back = !a.back;
            }
            Act::Swing if a.t >= s.swing => (a.act, a.t) = (Act::Recover, 0),
            Act::Recover if a.t >= ticks(s.recover) => (a.act, a.t) = (Act::Ready, 0),
            _ => {}
        }
    }

    pub fn act(&mut self, i: &Input) {
        let (wish, look) = self.sets_out(i);
        if !self.hanging(i, wish) {
            self.moves(i, wish, look, true);
        }
        self.suffer();
        if self.phase != Phase::Play {
            return;
        }
        // ------------------------------------------------------------- striking
        if self.arm.frozen == 0 {
            self.wield(i);
            self.special(i);
        }
        let used = i.special && self.arm.cool + 1 >= self.hero.cooldown();
        let tier = self.hero.tier();
        self.arm.lesson.go_on(tier, used);
        if i.swap && self.hero.tools.len() > 1 {
            self.hero.tools.rotate_left(1);
            self.cue(Cue::Swap);
        }
        if i.tool {
            self.use_tool();
        }
    }

    /// Counts down whatever goes on, and says where one wants to go, and which
    /// way one looks.
    fn sets_out(&mut self, i: &Input) -> (V3, V3) {
        let a = &mut self.arm;
        for t in [&mut a.cool, &mut a.rest, &mut a.safe, &mut a.flash, &mut a.coyote, &mut a.want, &mut a.quiet, &mut a.walled.0, &mut a.riposte, &mut a.tool_wait, &mut a.chill, &mut a.poison, &mut a.bleed, &mut a.frozen, &mut a.web] {
            *t = t.saturating_sub(1);
        }
        a.since += 1;
        a.leapt = false;
        if a.since > REST + DASH {
            a.spare = self.hero.has(Boon::Dash) as u32;
        }
        a.streak.iter_mut().for_each(|t| *t -= 1);
        a.streak.retain(|&t| t > 0);
        let look = V3::looking(self.yaw, 0.0);
        let right = V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0);
        ((look * i.ahead + right * i.side).at_most(1.0), look)
    }

    /// On the feet, in the air and through water. Not `real`: only to see where
    /// that would lead.
    fn moves(&mut self, i: &Input, wish: V3, look: V3, real: bool) {
        let s = self.hero.class.stats();
        let a = &mut self.arm;
        if i.jump && !a.held {
            a.want = 8;
        }
        let let_go = a.held && !i.jump;
        a.held = i.jump;
        if self.me.ground {
            a.coyote = 7;
            a.jumps = s.air_jumps + self.hero.boons[Boon::Feather as usize] as i32;
        }
        if self.hero.owns(Relic::Cloud) {
            a.jumps = a.jumps.max(1);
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
                a.leapt = true;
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
            a.rest = if a.spare > 0 { DASH + 4 } else { REST };
            a.spare = a.spare.saturating_sub(1);
            a.since = 0;
            a.riposte = 80;
            a.way = if wish.len2() > 0.1 { wish.unit() } else { look };
            self.cues.push(Cue::Dash);
            if real {
                self.cast_shadow();
            }
        }
        let a = &mut self.arm;
        let busy = match a.act {
            Act::Wind if self.hero.class == Class::Hammer => 0.55,
            Act::Wind | Act::Swing => 0.8,
            _ => 1.0,
        };
        let slow = if a.draw > 0.1 { 0.6 } else { 1.0 } * if a.frozen > 0 { 0.0 } else if a.web > 0 { 0.45 } else if a.chill > 0 { 0.6 } else { 1.0 } * if swims { 0.62 } else if self.me.wet > 0.1 { 0.8 } else { 1.0 };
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
        let mut gravity = self.falls();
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
        if real {
            self.brush();
            self.reel();
        }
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
            if real && landed > FALL && self.tick > 200 {
                self.hurt((landed - FALL) * 0.4 + 4.0, None, "A LONG FALL");
            }
        }
    }

    /// What lava, fire and acid do, and what heals by itself.
    fn suffer(&mut self) {
        let ward = worth::WARD.powi(self.hero.boons[Boon::Ward as usize] as i32);
        // Whoever throws the stuff about is used to it.
        let used = if self.hero.class == Class::Staff { 0.4 } else { 1.0 };
        let sour = if self.hero.fit(Mod::Caustic) > 0 { 0.4 } else { 1.0 };
        let k = sting(self.strong).sqrt() * ward * used;
        let cold = self.hero.owns(Relic::Salamander);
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
            self.arm.burn = if cold { 0 } else { 90 };
            self.arm.web = 0;
            if every && !cold {
                self.sear(5.5 * k, "LAVA");
            }
        } else if self.me.wet > 0.3 {
            self.arm.burn = 0;
        } else if fire > 1 && self.arm.dash == 0 && !cold {
            self.arm.burn = self.arm.burn.max(45);
        }
        if acid > 1 && every {
            self.sear(4.0 * k * sour, "ACID");
        }
        if self.arm.burn > 0 {
            self.arm.burn -= 1;
            if every {
                if self.hero.boon(Boon::FireHeart) > 0.0 && self.me.liquid != LAVA {
                    self.heal(worth::HEART / 3.0);
                } else {
                    self.sear(1.8 * k, "FIRE");
                }
            }
        }
        if self.arm.poison > 0 && every {
            self.sear(1.0 * k, "POISON");
        }
        if self.arm.bleed > 0 && every {
            self.sear(if self.me.v.flat().len() > 12.0 { 1.8 } else { 0.8 } * k, "A WOUND");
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
        let harm = harm * self.layer.twist.foes().1 * worth::ARMOUR.powi(self.hero.has(Boon::Armour)) * (1.0 + crate::stalls::CURSE * self.hero.curses as f32);
        let harm = self.ward_off(harm);
        self.arm.safe = (worth::SAFE + worth::GHOST * self.hero.has(Boon::Ghost)) as u32;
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
        let left = self.go_limp(&fig, &pose, self.me.v * 0.7, false, false);
        self.lay_down(left.map(|l| l.1));
    }

    // ------------------------------------------------------------------ weapons

    /// How much a blow does before it lands on anybody.
    pub fn might(&self) -> f32 {
        let h = &self.hero;
        let lust = (self.arm.streak.len() as f32).min(worth::STREAK.1 as f32) * worth::STREAK.0 * h.boon(Boon::Streak);
        let rich = (h.gold as f32 / worth::GILT.0 / 100.0).min(worth::GILT.1) * h.boon(Boon::Gilt);
        let lost = (1.0 - h.hp / h.most()).clamp(0.0, 1.0);
        h.class.stats().damage * h.grown() * h.town.keen()
            * (1.0 + worth::EDGE * h.boon(Boon::Edge))
            * (1.0 + rich)
            * (1.0 + lust)
            * (1.0 + fitted::HEAVY.0 * h.fit(Mod::Heavy) as f32)
            * (1.0 + fitted::BERSERK * h.fit(Mod::Berserk) as f32 * lost)
            * if self.me.ground { 1.0 } else { 1.0 + worth::DIVER * h.boon(Boon::Diver) }
    }

    fn wield(&mut self, i: &Input) {
        let s = self.hero.class.stats();
        let fast = self.hero.haste();
        let ticks = |t: u32| (t as f32 / fast).round().max(1.0) as u32;
        let strike = i.strike && self.arm.quiet == 0;
        self.arm.t += 1;
        if self.tricks.lance.is_some() {
            // Nothing in hand: a blow calls it back.
            if strike && self.tricks.lance.as_ref().is_some_and(|l| l.t > 12) {
                self.recall();
            }
            self.arm.act = Act::Ready;
            return;
        }
        if self.hero.class == Class::Flail && self.arm.act == Act::Ready {
            return self.whirl(strike, fast);
        }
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
                    self.arm.blows += 1;
                    self.loose_all(Shell::Arrow, 120.0 + 230.0 * k, harm);
                    (self.arm.act, self.arm.t) = (Act::Recover, 0);
                }
            }
            return;
        }
        match self.arm.act {
            Act::Ready => {
                if strike {
                    (self.arm.act, self.arm.t) = (Act::Wind, 0);
                    if self.hero.class == Class::Mason {
                        self.tear();
                    }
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
    pub fn hand(&self) -> V3 {
        self.me.p + V3::UP * 9.5
    }

    /// From the hands to what is aimed at.
    pub fn way(&self) -> V3 {
        let (at, _) = self.aim();
        let to = at - self.hand();
        if to.len() > 9.0 { to.unit() } else { self.look() }
    }

    /// A shot, and those that a forked weapon adds, to either side in turn.
    fn loose_all(&mut self, kind: Shell, speed: f32, harm: f32) {
        self.loose(kind, speed * self.hero.long(), harm, 0.0);
        for k in 1..=self.hero.fit(Mod::Forked) {
            let side = if k % 2 == 1 { 1.0 } else { -1.0 } * ((k + 1) / 2) as f32 * 0.09;
            self.loose(kind, speed * self.hero.long(), harm * 0.6, side);
        }
        let (hand, d) = (self.hand(), self.way());
        self.echo(hand, d);
        self.attract(hand + d * 30.0);
    }

    pub fn loose(&mut self, kind: Shell, speed: f32, harm: f32, aside: f32) {
        let from = self.hand() + V3::UP * 1.5;
        let (at, _) = self.aim();
        let to = at - from;
        let d = if to.len() > 9.0 { to.unit() } else { self.look() };
        let d = (d + d.cross(V3::UP).unit() * aside).unit();
        let mut v = d * speed;
        if kind == Shell::Arrow {
            // Held a little high, as an archer would.
            v.y += 0.5 * GRAVITY * 0.35 * (to.len().min(220.0) / speed) * 0.85;
        }
        let from = if self.site.w.sees(from, from + d * 3.0) { from + d * 3.0 } else { from };
        let n = self.hero.fit(Mod::Long);
        self.shoot(from, v, kind, harm, true);
        if n > 0 {
            if let Some(s) = self.shots.last_mut() {
                s.keep = fitted::through(n);
            }
        }
    }

    fn blow(&mut self) {
        let class = self.hero.class;
        self.arm.blows += 1;
        let harm = self.might();
        if class == Class::Staff {
            return self.loose_all(Shell::Bolt(self.hero.element), 185.0, harm);
        }
        if class == Class::Mason && self.hurl(harm) {
            return;
        }
        let (hand, d) = (self.hand(), self.way());
        self.attract(hand + d * 14.0);
        let hits = self.lash(hand, d, harm);
        for k in 0..self.hero.fit(Mod::Forked) {
            // Small flying cuts.
            let side = d.cross(V3::UP).unit() * ((k + 1) as f32 * 0.5).floor() * if k % 2 == 0 { 0.22 } else { -0.22 };
            self.shoot(hand + d * 5.0, (d + side).unit() * 200.0, Shell::Crescent, harm * 0.45, true);
            if let Some(s) = self.shots.last_mut() {
                (s.lasts, s.wide) = (13, 3.0);
            }
        }
        self.echo(hand, d);
        if hits > 0 {
            self.pause = if class == Class::Hammer { 4 } else { 2 };
        }
    }

    /// A blow with what is in hand, on whoever and whatever is there.
    pub fn lash(&mut self, hand: V3, d: V3, harm: f32) -> u32 {
        let class = self.hero.class;
        let s = class.stats();
        // A flail that is only swung, and a trowel.
        let (reach, arc) = match class {
            Class::Flail => (crate::tricks::SHORT * self.hero.long(), s.arc),
            Class::Mason => (crate::tricks::TROWEL * self.hero.long(), s.arc),
            _ => (self.hero.reach(), s.arc),
        };
        let shove = self.hero.shove();
        let hits = self.sweep(hand, d, reach, arc, harm, shove);
        // And what isn't anybody.
        let power = self.hero.power();
        let wide = self.hero.wide();
        let wall = self.site.cast(hand - d * 2.0, d, reach + 2.0).map(|h| h.0);
        match class {
            Class::Sword | Class::Dagger => {
                let side = d.cross(V3::UP).unit();
                let n = side.cross(d).unit();
                // Now rising, now falling.
                let lean = if self.arm.back { 0.35 } else { -0.35 };
                let n = (n + side * lean).unit();
                self.site.slice(hand, d, n, reach, 2);
                if power > 2 {
                    if let Some(h) = wall {
                        self.site.dig(hand + d * h.t, 2.6 * wide, power);
                    }
                }
            }
            Class::Spear | Class::Mason => {
                if let Some(h) = wall {
                    self.site.dig(hand + d * h.t, 2.6 * wide, power);
                }
            }
            Class::Hammer | Class::Flail => {
                if let Some(h) = wall {
                    let p = hand + d * (h.t - 1.0);
                    self.site.dig(p, if class == Class::Hammer { 6.2 } else { 3.6 } * wide, power.min(if class == Class::Hammer { 4 } else { 2 }));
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
            self.site.shove(p + d * 2.0, 9.0, (d + V3::UP * 0.25) * shove, true);
            self.site.knock(p + d * 2.5, 3.5);
            if info(h.m).hard > power && hits == 0 {
                self.cue(Cue::Clang(p));
            }
        }
        if hits > 0 || wall.is_some() {
            let at = wall.map_or(reach * 0.7, |h| h.t.min(reach * 0.7 + 4.0));
            self.mark(hand + d * at, d, harm, wall.is_some());
        }
        hits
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
        let tier = self.hero.tier();
        if press && self.tricks.lance.is_some() {
            return self.recall();
        }
        if press && self.arm.cool == 0 && self.arm.special == 0 {
            self.arm.cool = self.hero.cooldown();
            self.arm.been.clear();
            self.bleed_for_special();
            let harm = self.might();
            let d = self.way();
            match class {
                Class::Sword => {
                    let (lasts, wide, k, keep) = CRESCENT[tier];
                    self.shoot(self.hand() + d * 4.0, d * 210.0, Shell::Crescent, harm * k, true);
                    if let Some(s) = self.shots.last_mut() {
                        (s.lasts, s.wide, s.keep) = (lasts, wide, keep);
                    }
                }
                Class::Dagger => {
                    self.arm.special = SHADOWSTEP[tier].0;
                    self.arm.way = if self.me.ground { v3(d.x, d.y.max(0.0), d.z).unit() } else { d };
                    self.cue(Cue::Dash);
                }
                Class::Hammer => {
                    self.me.v.y = if self.me.ground { 38.0 } else { -60.0 };
                    self.arm.special = 60;
                }
                Class::Spear => self.throw_lance(),
                Class::Bow => {
                    let at = self.aim().0;
                    self.rain(at);
                    if tier == 3 {
                        self.tricks.after = Some((LATER, After::Rain(at)));
                    }
                }
                Class::Staff => self.arm.special = POUR[tier].0,
                Class::Pick => {
                    self.arm.special = DRILL[tier].0;
                    self.arm.way = d;
                    self.cue(Cue::Dash);
                }
                Class::Flail => self.haul(d),
                Class::Mason => {
                    if !self.raise_wall() {
                        self.arm.cool = 12;
                        self.cue(Cue::Not);
                    }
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
                let picks = class == Class::Pick;
                self.me.v = d * if picks { 125.0 } else { 215.0 };
                self.arm.safe = self.arm.safe.max(6);
                if picks {
                    let p = self.me.mid() + d * 6.0;
                    let r = 8.6 * self.hero.wide().sqrt();
                    self.site.dig(p, r, self.hero.power().max(3));
                    self.site.dig(p - V3::UP * 1.0, r, self.hero.power().max(3));
                    self.site.shove(p, 9.0, d * 90.0, true);
                }
                for k in 0..self.foes.len() {
                    let f = &self.foes[k];
                    if f.hp <= 0.0 || f.a.off(self.me.mid()) > 9.0 || self.arm.been.contains(&f.id) {
                        continue;
                    }
                    self.arm.been.push(f.id);
                    let by = if picks { DRILL[tier].1 } else { SHADOWSTEP[tier].1 };
                    if picks {
                        self.foes[k].stun(if tier > 1 { 60 } else { 20 });
                    } else {
                        self.foes[k].stun(SHADOWSTEP[tier].2);
                        self.foes[k].yaw = self.yaw;
                        if tier > 1 {
                            self.foes[k].ail(Effect::Bleed, 180);
                        }
                    }
                    self.strike(k, harm * by, d * 40.0, Blow::Blade);
                    if !picks && self.foes[k].hp <= 0.0 {
                        // A kill readies it again.
                        self.arm.cool = 0;
                    }
                }
                if left == 0 {
                    self.me.v = self.me.v * 0.3;
                    if picks && tier == 3 {
                        let p = self.me.mid() + d * 8.0;
                        self.burst(p, 15.0 * self.hero.sapper(), harm * 1.5, Effect::Burn, None);
                    }
                    if !picks && tier == 3 {
                        for id in std::mem::take(&mut self.arm.been) {
                            if let Some(k) = self.foes.iter().position(|f| f.id == id) {
                                let p = self.foes[k].a.mid();
                                self.cue(Cue::Slash(p));
                                self.strike(k, harm * PARTING * 3.0, V3::ZERO, Blow::Edge);
                            }
                        }
                    }
                }
            }
            Class::Hammer => {
                if self.me.ground && left < 56 || left == 0 {
                    self.arm.special = 0;
                    let p = self.me.p;
                    self.heave(p, 1.0);
                    if tier == 3 {
                        self.tricks.after = Some((LATER, After::Quake(p)));
                    }
                }
            }
            Class::Staff => {
                if left % 3 == 0 {
                    let (_, speed, k) = POUR[tier];
                    let e = self.hero.element;
                    let d = self.way();
                    let spread = self.rng.ball() * 9.0;
                    self.shoot(self.hand() + d * 4.0, d * speed + spread + V3::UP * 8.0, Shell::Bolt(e), harm * k, true);
                }
                if left == 0 || tier == 3 && left == POUR[3].0 / 2 {
                    self.hero.element = self.hero.element.next();
                    self.cue(Cue::Got(self.hero.element.name()));
                }
            }
            _ => {}
        }
    }

    /// The ground heaves around a place.
    pub fn heave(&mut self, p: V3, k: f32) {
        let (reach, hard, stun) = QUAKE[self.hero.tier()];
        let harm = self.might() * hard * k;
        self.cue(Cue::Slam(p));
        self.shake += 2.6 * k;
        let n = (reach * 0.4) as i32;
        for k in 0..n {
            let a = k as f32 * 0.7;
            let o = v3(a.cos(), 0.0, a.sin()) * (9.0 + (k % 3) as f32 * reach * 0.2);
            self.site.dig(p + o - V3::UP * 1.0, 3.2, 3);
        }
        self.site.knock(p + V3::UP * 4.0, reach - 3.0);
        self.site.shove(p, reach, V3::UP * 85.0, true);
        for k in 0..self.foes.len() {
            let f = &self.foes[k];
            let far = f.a.off(p);
            if far < reach && f.hp > 0.0 {
                let v = (f.a.mid() - p).flat().unit() * 70.0 + V3::UP * 75.0;
                self.foes[k].stun(stun.max(20));
                self.strike(k, harm * (1.0 - 0.4 * far / reach), v, Blow::Blade);
            }
        }
    }

    /// Arrows fall on a place.
    pub fn rain(&mut self, at: V3) {
        let tier = self.hero.tier();
        let harm = self.might() * 0.75;
        let (n, wide) = RAIN[tier];
        let at = at + V3::UP * 2.0;
        let top = self.site.w.cast(at, V3::UP, 48.0).map_or(48.0, |h| h.t - 2.0).max(4.0);
        for k in 0..n {
            let o = self.rng.ball() * wide;
            let p = at + v3(o.x, top - self.rng.between(0.0, 3.0), o.z);
            if !self.site.w.solid(p) {
                let v = v3(o.z * 0.6, -self.rng.between(90.0, 170.0), o.x * 0.6);
                self.shoot(p, v, Shell::Arrow, harm, true);
                if let Some(s) = self.shots.last_mut() {
                    s.lit = tier > 1 && k % 2 == 0;
                }
            }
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
        if self.hangs() {
            // Hand over hand.
            let k = (a.walk * 2.0).sin() * 0.25;
            (q.right, q.left, q.lean, q.walk, q.pace) = (2.75 + k, 2.75 - k, 0.0, 0.5, 0.3);
            if a.act == Act::Ready {
                return q;
            }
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
            Class::Spear => {
                // The spear is level, or upright at rest.
                let k = a.t as f32;
                let level = |right: f32| (right, 1.57 + self.pitch - right);
                (q.right, q.wrist) = match a.act {
                    Act::Wind => level(1.4 - 1.2 * (k / s.windup as f32).min(1.0)),
                    Act::Swing => level(1.5 + self.pitch),
                    Act::Recover => level(1.5 + self.pitch - 0.9 * (k / s.recover as f32).min(1.0)),
                    Act::Ready => (0.5, 2.3),
                };
                if matches!(a.act, Act::Swing) {
                    q.lean = 0.3;
                }
                if self.tricks.lance.is_some() {
                    (q.right, q.lean) = (if self.tricks.lance.as_ref().is_some_and(|l| l.t < 14 && l.way == Thrown::Fly) { 1.3 } else { 0.3 }, 0.1);
                }
            }
            Class::Flail => {
                (q.right, q.wrist) = match (self.tricks.ball.way, a.act) {
                    (Swung::Spin, _) => (2.7, 0.6),
                    (Swung::Fly | Swung::Hook, _) => (up, 0.0),
                    (Swung::Reel(_) | Swung::Pull | Swung::Home, _) => (up - 0.5, 0.5),
                    (_, Act::Wind) => (2.4, 0.8),
                    (_, Act::Swing) => (2.4 - 1.6 * (a.t as f32 / s.swing as f32).min(1.0), 0.1),
                    (_, Act::Recover) => (0.8, 0.3),
                    _ => (0.45, 0.9),
                };
            }
            Class::Mason => {
                (q.right, q.left, q.wrist) = match a.act {
                    Act::Wind => (2.7, 2.7, 1.2),
                    Act::Swing => (1.6, 1.6, 0.6),
                    Act::Recover => (1.0 - 0.6 * (a.t as f32 / s.recover as f32).min(1.0), 0.5, 0.8),
                    Act::Ready => (0.35, 0.0, 1.0),
                };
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
