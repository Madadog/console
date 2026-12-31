//! Relics, as in RUBBLE: each one changes a rule. They are won in a trial, and
//! there is only one of each.

use crate::actor::*;
use crate::arms::Tool;
use crate::cells::*;
use crate::foes::Blow;
use crate::maths::*;
use crate::player::Hero;
use crate::run::*;
use crate::shots::Shell;
use crate::site::DT;
use crate::stuff::*;
use crate::tricks::{Decoy, Effect};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relic {
    /// The killed turn to gold.
    Midas,
    /// Water freezes underfoot, and lava sets.
    Tread,
    /// Walks into rock.
    Mole,
    /// Fire and lava do nothing; dodges leave flames.
    Salamander,
    /// Everyone else slows down after a blow lands.
    Hourglass,
    /// Specials cost health and not time.
    Pact,
    /// Shots bend away, coins come.
    Lodestone,
    /// Jumps in the air have no end.
    Cloud,
    /// Stone while standing still.
    Idol,
    /// The killed leave wisps that fight.
    Lantern,
    /// Coins take the blows.
    Purse,
    /// Dodges leave a decoy, which bursts.
    Shadow,
    /// Bombs come back.
    Horn,
}

pub const RELICS: [Relic; 13] = [
    Relic::Midas, Relic::Tread, Relic::Mole, Relic::Salamander, Relic::Hourglass, Relic::Pact, Relic::Lodestone, Relic::Cloud,
    Relic::Idol, Relic::Lantern, Relic::Purse, Relic::Shadow, Relic::Horn,
];

impl Relic {
    /// Its name, and what it does.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Relic::Midas => ("GOLDEN TOUCH", "THE KILLED TURN TO GOLD. BREAK THEM FOR COINS"),
            Relic::Tread => ("WINTER'S TREAD", "WATER FREEZES AND LAVA SETS UNDER YOUR FEET"),
            Relic::Mole => ("MOLE'S CLAWS", "WALK INTO ROCK, AND IT GIVES WAY"),
            Relic::Salamander => ("SALAMANDER", "FIRE AND LAVA DO NOTHING. DODGES LEAVE FLAMES"),
            Relic::Hourglass => ("HOURGLASS", "WHEN YOU ARE HIT, ALL YOUR FOES SLOW DOWN"),
            Relic::Pact => ("BLOOD PACT", "YOUR SPECIAL NEEDS NO REST. IT COSTS HEALTH"),
            Relic::Lodestone => ("LODESTONE", "SHOTS BEND AWAY FROM YOU. COINS COME TO YOU"),
            Relic::Cloud => ("BOTTLED CLOUD", "JUMP IN THE AIR WITHOUT END. BLOWS HURT 20% MORE"),
            Relic::Idol => ("STONE IDOL", "STAND STILL, AND YOU ARE STONE. MOVE, AND IT BURSTS"),
            Relic::Lantern => ("SOUL LANTERN", "THE KILLED LEAVE WISPS THAT GO FOR YOUR FOES"),
            Relic::Purse => ("HEAVY PURSE", "COINS TAKE BLOWS FOR YOU, 3 FOR EACH HEALTH"),
            Relic::Shadow => ("SECOND SHADOW", "A DODGE LEAVES A DECOY BEHIND, AND IT BURSTS"),
            Relic::Horn => ("POWDER HORN", "BOMBS COME BACK BY THEMSELVES. HAVE ONE"),
        }
    }
    pub fn rgb(self) -> u32 {
        match self {
            Relic::Midas | Relic::Purse => 0xF0C050,
            Relic::Tread | Relic::Cloud => 0xA8E4FF,
            Relic::Salamander | Relic::Pact => 0xFF7858,
            Relic::Lantern | Relic::Shadow => 0xC8A0FF,
            Relic::Idol | Relic::Mole => 0xD0C0A8,
            Relic::Hourglass | Relic::Horn => 0xF0C890,
            Relic::Lodestone => 0xF07890,
        }
    }
}

/// What relics keep track of.
#[derive(Default)]
pub struct Wonders {
    /// Ticks spent standing still.
    pub still: u32,
    /// Ticks left in which foes are slow.
    pub slow: u32,
    pub wisps: Vec<Wisp>,
    /// Ticks until the next bomb.
    powder: u32,
}

/// A small light that circles the player, then goes for someone.
#[derive(Clone, Copy)]
pub struct Wisp {
    pub p: V3,
    v: V3,
    pub t: u32,
    /// Has left the player.
    loose: bool,
    spent: bool,
}

/// Standing still this long turns to stone, for so long at a time.
pub const STILL: u32 = 40;
const STONED: u32 = 270;
/// How long a blow slows foes.
const SLOW: u32 = 150;
/// The share of all health that a special costs.
const BLOOD: f32 = 0.04;
/// Coins that one health is worth.
const COINS: f32 = 3.0;
const WISPS: usize = 6;
/// Ticks between bombs, and how many are carried at most that way.
const POWDER: (u32, u32) = (420, 3);
/// How long a shadow stands.
const SHADOW: u32 = 70;
/// How far a lodestone draws coins from.
pub const DRAWN: f32 = 90.0;

impl Hero {
    pub fn owns(&self, r: Relic) -> bool {
        self.relics & 1 << r as u32 != 0
    }
}

impl Run {
    /// Hands over a relic, and what comes with it.
    pub fn bestow(&mut self, r: Relic) {
        self.hero.relics |= 1 << r as u32;
        if r == Relic::Horn {
            self.hero.give(Tool::Bomb);
        }
        self.cue(Cue::Got(r.text().0));
    }

    /// Whether the player has turned to stone.
    pub fn stony(&self) -> bool {
        self.hero.owns(Relic::Idol) && (STILL..STILL + STONED).contains(&self.wonders.still)
    }

    /// Whether foes and what they shoot skip this tick.
    pub fn lags(&self) -> bool {
        self.tick % 3 != 0 && (self.wonders.slow > 0 || self.party.rest.iter().any(|o| o.wonders.slow > 0))
    }

    /// Before the player moves: what lies underfoot, in the way, and around.
    pub(crate) fn wonder(&mut self, i: &Input) {
        self.wonders.slow = self.wonders.slow.saturating_sub(1);
        if self.hero.relics == 0 {
            return;
        }
        if self.hero.owns(Relic::Tread) {
            self.tread();
        }
        if self.hero.owns(Relic::Mole) {
            self.burrow(i);
        }
        if self.hero.owns(Relic::Salamander) {
            self.arm.burn = 0;
            if self.arm.dash > 0 {
                let p = self.me.p - self.arm.way.flat() * 5.0 + V3::UP * 1.5;
                self.site.w.splash(p, 2.6, FIRE, 40);
            }
        }
        if self.hero.owns(Relic::Lodestone) {
            self.bend_shots();
        }
        if self.hero.owns(Relic::Idol) {
            self.stand(i);
        }
        if self.hero.owns(Relic::Lantern) {
            self.fly_wisps();
        }
        if self.hero.owns(Relic::Horn) {
            self.wonders.powder += 1;
            if self.wonders.powder >= POWDER.0 {
                self.wonders.powder = 0;
                match self.hero.tools.iter_mut().find(|t| t.0 == Tool::Bomb) {
                    Some(t) => t.1 = t.1.max((t.1 + 1).min(POWDER.1)),
                    None => self.hero.tools.push((Tool::Bomb, 1)),
                }
            }
        }
        if self.hero.owns(Relic::Pact) {
            // It only waits long enough not to go off twice.
            self.arm.cool = self.arm.cool.min(12);
        }
    }

    /// What a special costs whoever has made a pact; it never kills.
    pub(crate) fn bleed_for_special(&mut self) {
        if self.hero.owns(Relic::Pact) {
            let cost = self.hero.most() * BLOOD;
            self.hero.hp = (self.hero.hp - cost).max(self.hero.hp.min(1.0));
        }
    }

    /// Sets liquids just below the feet, sooner the faster they come down.
    fn tread(&mut self) {
        // Those who are in it already have to climb out first.
        if self.me.wet > 0.4 {
            return;
        }
        let [x, y, z] = cell(self.me.p + V3::UP * 0.5);
        let far = 2 + ((-self.me.v.y).max(0.0) * DT * 1.5) as i32;
        for dz in -6..=6 {
            for dx in -6..=6 {
                if dx * dx + dz * dz > 38 {
                    continue;
                }
                let Some(top) = (y - far..=y + 1).rev().find(|&y| is(self.site.w.get([x + dx, y, z + dz]), F_LIQUID)) else { continue };
                for y in top - 1..=top {
                    let q = [x + dx, y, z + dz];
                    match self.site.w.get(q) {
                        WATER | QUICKSAND => self.site.w.put(index(q), ICE, 0),
                        LAVA => self.site.w.put(index(q), OBSIDIAN, 0),
                        _ => {}
                    }
                }
            }
        }
    }

    /// Claws at the wall it walks into, high enough to walk on.
    fn burrow(&mut self, i: &Input) {
        let to = V3::looking(self.yaw, 0.0) * i.ahead + V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0) * i.side;
        if to.len2() < 0.2 || self.me.bumped.is_none() || self.tick % 5 != 0 {
            return;
        }
        // As tall as it is and a little more, and as wide.
        let (to, power) = (to.unit(), self.hero.power().clamp(3, 4));
        let aside = v3(-to.z, 0.0, to.x);
        let mut found: Vec<(usize, i32)> = Vec::new();
        for y in 0..17 {
            for s in -4..=4 {
                for k in 0..5 {
                    let q = cell(self.me.p + to * (self.me.r + k as f32) + aside * s as f32 + V3::UP * (y as f32 + 0.3));
                    let m = self.site.w.get(q);
                    if inside(q) && firm(m) && info(m).hard <= power && m != KEG && !found.iter().rev().take(60).any(|f| f.0 == index(q)) {
                        found.push((index(q), y));
                    }
                }
            }
        }
        // Not at what one could step on or jump over.
        if found.iter().filter(|f| f.1 > 5).count() < 8 {
            return;
        }
        let p = self.me.p + to * 5.0 + V3::UP * 8.0;
        self.site.stirs.push(crate::site::Stir::Broke(p, self.site.w.mat[found[0].0], found.len() as u32));
        for (i, _) in found {
            let m = self.site.w.mat[i];
            if matches!(m, GOLD | ORE) {
                (self.site.w.riches, self.site.w.vein) = (self.site.w.riches + 1, p);
            }
            self.site.w.take(i, AIR);
        }
        // And whatever loose thing is in the way.
        for b in self.site.bodies.list.iter_mut().filter(|b| b.near(p, 6.0)) {
            b.vel += to * 30.0;
        }
    }

    /// Turns shots that come close out of the way.
    fn bend_shots(&mut self) {
        let me = self.me.mid();
        for s in self.shots.iter_mut().filter(|s| !s.mine && s.stuck.is_none()) {
            let to = me - s.p;
            let ahead = to.dot(s.v);
            if to.len() > 48.0 || ahead <= 0.0 || s.kind == Shell::Bomb {
                continue;
            }
            // Away from the side the player is on; right at them, over them.
            let d = s.v.unit();
            let mut off = d * to.dot(d) - to;
            if off.len() < 1.0 {
                off = V3::UP;
            }
            s.v = (d + off.unit() * 0.13).unit() * s.v.len();
        }
    }

    /// Counts how long it stands still, and bursts out of the stone.
    fn stand(&mut self, i: &Input) {
        let busy = i.ahead != 0.0 || i.side != 0.0 || i.jump || i.strike || i.special || i.dodge || i.tool;
        let was = self.stony();
        self.wonders.still = if busy || !self.me.ground { 0 } else { self.wonders.still + 1 };
        let p = self.me.mid();
        if self.stony() {
            let a = &mut self.arm;
            a.safe = a.safe.max(2);
            (a.burn, a.chill, a.poison, a.bleed, a.frozen, a.web) = (0, 0, 0, 0, 0, 0);
            if !was {
                self.cue(Cue::Clang(p));
            }
        } else if was {
            self.arm.safe = self.arm.safe.max(16);
            let harm = self.might();
            self.burst(p, 30.0, harm, Effect::Bleed, None);
        }
    }

    /// One more wisp, from where someone died.
    pub(crate) fn kindle(&mut self, p: V3) {
        if self.hero.owns(Relic::Lantern) && self.wonders.wisps.len() < WISPS {
            self.wonders.wisps.push(Wisp { p, v: V3::UP * 40.0, t: 0, loose: false, spent: false });
        }
    }

    fn fly_wisps(&mut self) {
        let mut wisps = std::mem::take(&mut self.wonders.wisps);
        let me = self.me.mid();
        let n = wisps.len() as f32;
        // One at a time.
        let mut sent = false;
        for (k, w) in wisps.iter_mut().enumerate() {
            w.t += 1;
            let reach = if w.loose { 160.0 } else { 90.0 };
            let far = |f: &crate::foes::Foe| (f.a.mid() - w.p).len();
            let foe = (0..self.foes.len()).filter(|&i| {
                let f = &self.foes[i];
                f.awake && f.hp > 0.0 && !f.hidden() && far(f) < reach
            }).min_by(|&a, &b| far(&self.foes[a]).total_cmp(&far(&self.foes[b])));
            let to = match foe {
                Some(i) if w.loose || w.t > 80 && !sent && self.tick % 24 == 0 => {
                    (sent, w.loose) = (true, true);
                    self.foes[i].a.mid()
                }
                _ => {
                    w.loose = false;
                    let (s, c) = (self.tick as f32 * 0.045 + k as f32 / n * std::f32::consts::TAU).sin_cos();
                    me + v3(c * 11.0, 4.0 + (self.tick as f32 * 0.07 + k as f32).sin() * 2.0, s * 11.0)
                }
            };
            let d = to - w.p;
            let (v, turn) = if w.loose { (150.0, 0.14) } else { ((d.len() * 7.0).min(220.0), 0.3) };
            w.v += (d.unit() * v - w.v) * turn;
            w.p += w.v * DT;
            if let Some(i) = foe.filter(|&i| w.loose && self.foes[i].a.off(w.p) < 2.5) {
                w.spent = true;
                self.cue(Cue::Burst(w.p, 7.0, 0xA0D0FF));
                let harm = self.might() * 0.9;
                self.strike(i, harm, w.v * 0.3 + V3::UP * 20.0, Blow::Edge);
            }
        }
        wisps.retain(|w| !w.spent);
        self.wonders.wisps = wisps;
    }

    /// What is left of a blow, and what else it sets off.
    pub(crate) fn ward_off(&mut self, harm: f32) -> f32 {
        let mut harm = harm * if self.hero.owns(Relic::Cloud) { 1.2 } else { 1.0 };
        if self.hero.owns(Relic::Purse) {
            let paid = ((harm * COINS).ceil() as u32).min(self.hero.gold);
            self.hero.gold -= paid;
            harm -= paid as f32 / COINS;
            // Some of it falls out, to be picked up again.
            if paid / 4 > 0 {
                self.pay_out(self.me.mid(), paid / 4);
            }
        }
        if self.hero.owns(Relic::Hourglass) {
            self.wonders.slow = SLOW;
        }
        harm.max(0.0)
    }

    /// Leaves a shadow where a dodge began.
    pub(crate) fn cast_shadow(&mut self) {
        if self.hero.owns(Relic::Shadow) && self.tricks.decoy.is_none() {
            self.tricks.decoy = Some(Decoy { a: Actor::new(self.me.p, 3.0, 14.0), t: SHADOW, yaw: self.yaw, shadow: true });
        }
    }
}
