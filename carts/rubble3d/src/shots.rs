//! What flies and isn't rubble: arrows, bolts, bombs.

use crate::arms::*;
use crate::bodies::GRAVITY;
use crate::cells::*;
use crate::foes::Blow;
use crate::maths::*;
use crate::run::*;
use crate::site::DT;
use crate::stuff::*;
use crate::tricks::Effect;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell {
    Arrow,
    Bolt(Element),
    Crescent,
    Bomb,
    /// A flask or a stone that does what the tool says where it lands.
    Flask(Tool),
    /// Bores a tunnel.
    Borer,
    /// An imp's fire, a smelter's slag and a king's bones.
    Fire,
    Slag,
    Bone,
    /// A spider's web, a ball of lightning or a curse that follows, ice, acid, a
    /// sentry's darts and a lump of sand.
    Web,
    Orb,
    Shard,
    Spit,
    Dart,
    Clod,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub p: V3,
    pub v: V3,
    pub kind: Shell,
    pub mine: bool,
    /// In which seat whoever let it fly is.
    pub by: usize,
    pub harm: f32,
    pub age: u32,
    /// An arrow that went through a flame.
    pub lit: bool,
    pub hit: Vec<u32>,
    /// Ticks since it stuck in something.
    pub stuck: Option<u32>,
    /// What is left of it past somebody it hit, ticks it flies, and how wide it is.
    pub keep: f32,
    pub lasts: u32,
    pub wide: f32,
}

impl Shell {
    fn falls(self) -> f32 {
        match self {
            Shell::Arrow => 0.35,
            Shell::Bomb | Shell::Slag | Shell::Flask(_) | Shell::Spit | Shell::Clod => 0.8,
            Shell::Fire => 0.45,
            Shell::Bolt(Element::Sand) => 0.3,
            _ => 0.0,
        }
    }
    fn lasts(self) -> u32 {
        match self {
            Shell::Crescent => 26,
            Shell::Bomb => 95,
            Shell::Borer => 84,
            _ => 240,
        }
    }
}

/// How to throw something so that it comes down at `to`.
pub fn lob(from: V3, to: V3, speed: f32, falls: f32) -> V3 {
    let d = to - from;
    let t = (d.len() / speed).max(0.25);
    d * (1.0 / t) + V3::UP * (0.5 * GRAVITY * falls * t)
}

impl Run {
    pub fn shoot(&mut self, p: V3, v: V3, kind: Shell, harm: f32, mine: bool) {
        let wide = match kind {
            Shell::Crescent => 5.0,
            Shell::Arrow | Shell::Dart => 0.8,
            Shell::Web | Shell::Orb => 2.4,
            _ => 1.6,
        };
        self.shots.push(Shot { p, v, kind, mine, by: self.party.seat, harm, age: 0, lit: false, hit: Vec::new(), stuck: None, keep: 0.0, lasts: kind.lasts(), wide });
        self.cue(Cue::Shoot(p, kind));
    }

    pub fn shots_fly(&mut self) {
        let mut all = std::mem::take(&mut self.shots);
        all.retain_mut(|s| {
            if s.mine { self.face_seat(s.by) } else { self.face_near(s.p) }
            self.flies(s)
        });
        self.face_lead();
        self.shots.append(&mut all);
        let n = self.shots.len();
        if n > 160 {
            self.shots.drain(..n - 160);
        }
    }

    fn flies(&mut self, s: &mut Shot) -> bool {
        if !s.mine && self.lags() {
            return true;
        }
        s.age += 1;
        if let Some(t) = &mut s.stuck {
            *t += 1;
            // Out of what isn't there any more.
            return *t < 900 && self.site.w.solid(s.p + s.v.unit() * 1.5);
        }
        if s.kind == Shell::Bomb && s.age >= s.lasts {
            self.site.boom(s.p, 17.0, s.harm, s.mine, 1);
            return false;
        }
        if s.age > s.lasts || s.p.y < -10.0 {
            return false;
        }
        s.v.y -= self.falls() * s.kind.falls() * DT;
        if s.kind == Shell::Orb {
            // It comes after you, but not round corners.
            let to = (self.prey().1 - s.p).unit() * s.v.len();
            s.v = s.v.mix(to, 0.02).unit() * s.v.len();
        }
        let d = s.v.unit();
        let step = s.v.len() * DT;
        let here = self.site.w.get(cell(s.p));
        if s.kind == Shell::Arrow && matches!(here, FIRE | LAVA | EMBER) {
            s.lit = true;
        }
        if is(here, F_LIQUID) {
            s.v = s.v * 0.9;
        }
        let wide = s.wide;
        if s.kind == Shell::Borer {
            return self.bores(s, d, step);
        }
        let wall = self.site.cast(s.p, d, step);
        let far = wall.as_ref().map_or(step, |w| w.0.t);
        if s.kind == Shell::Bomb {
            if s.age > 4 && s.mine && self.foes.iter().any(|f| f.hp > 0.0 && f.a.off(s.p) < 2.5) {
                s.age = s.age.max(s.lasts - 3);
            }
            if let Some((h, _)) = wall {
                let n = h.n;
                // It hardly bounces: it is wanted where it was thrown.
                s.v = (s.v - n * (s.v.dot(n) * if n.y > 0.5 { 1.2 } else { 1.0 })) * 0.6;
                s.p += d * (far - 0.3).max(0.0);
            } else {
                s.p += d * step;
            }
            return true;
        }
        // Whoever is in the way.
        if s.mine {
            for i in 0..self.foes.len() {
                let f = &self.foes[i];
                if f.hp <= 0.0 || f.hidden() || s.hit.contains(&f.id) || f.a.ray(s.p, d, wide).is_none_or(|t| t > far + 1.0) {
                    continue;
                }
                s.hit.push(f.id);
                if let Shell::Flask(t) = s.kind {
                    self.smash(t, s.p, Some(i));
                    return false;
                }
                let push = d * 50.0;
                let hurt = self.strike(i, s.harm, push, Blow::Shot);
                if s.lit {
                    self.foes[i].burn = 150;
                }
                if hurt && s.kind != Shell::Crescent {
                    self.mark(s.p, d, s.harm, false);
                }
                if let Shell::Bolt(e) = s.kind {
                    let f = &mut self.foes[i];
                    match e {
                        Element::Fire => f.ail(Effect::Burn, 130),
                        Element::Frost => f.ail(Effect::Chill, 110),
                        Element::Acid => f.ail(Effect::Raw, 200),
                        Element::Sand => f.stun(26),
                    }
                    if s.keep == 0.0 {
                        self.spend(s, s.p, d);
                    }
                }
                s.harm *= s.keep;
                if !hurt || s.keep == 0.0 {
                    return false;
                }
            }
        } else if self.phase == Phase::Play && self.me.ray(s.p, d, wide * 0.6).is_some_and(|t| t <= far + 1.0) {
            let (who, burns) = match s.kind {
                Shell::Fire => ("AN IMP'S FIRE", true),
                Shell::Slag => ("THE SMELTER'S SLAG", true),
                Shell::Bone => ("THE KING'S BONES", false),
                Shell::Web => ("A WEB", false),
                Shell::Orb => ("A SPARK", false),
                Shell::Shard => ("ICE", false),
                Shell::Spit => ("ACID", false),
                Shell::Dart => ("A DART", false),
                Shell::Clod => ("A LUMP OF SAND", false),
                _ => ("AN ARROW", s.lit),
            };
            if self.arm.dash == 0 {
                if self.hurt(s.harm, Some(s.p - d * 10.0), who) {
                    match s.kind {
                        _ if burns => self.ail_me(Effect::Burn, 70),
                        Shell::Web => self.arm.web = 130,
                        Shell::Shard => self.ail_me(Effect::Chill, 60),
                        Shell::Clod => self.me.v += d.flat() * 60.0,
                        _ => {}
                    }
                }
                self.spend(s, s.p, d);
                return false;
            }
        }
        if s.kind == Shell::Crescent {
            // Goes through all that a blade does.
            let side = d.cross(V3::UP).unit();
            self.site.slice(s.p, d, side.cross(d).unit(), s.wide + 3.0, 2);
        }
        if let Some((h, _)) = wall {
            s.p += d * (far - 0.4).max(0.0);
            if let Shell::Flask(t) = s.kind {
                self.smash(t, s.p, None);
                return false;
            }
            if s.mine {
                self.mark(s.p, d, s.harm, true);
            }
            if s.kind == Shell::Arrow {
                if sliced(h.m) || h.m == GLASS || h.m == POT {
                    // Cuts what is thin, sends off what stands loose.
                    self.site.dig(s.p + d * 1.4, 1.7, 2);
                    self.site.shove(s.p + d * 3.0, 5.0, d * 35.0, s.mine);
                    self.site.knock(s.p + d * 2.0, 2.5);
                    if s.lit {
                        self.site.w.splash(s.p, 2.2, FIRE, 200);
                    }
                    return false;
                }
                s.stuck = Some(0);
                self.cue(Cue::Fizz(s.p));
                return true;
            }
            self.spend(s, s.p, d);
            return false;
        }
        s.p += d * step;
        true
    }

    /// A drill goes through rock, high enough to walk in after it.
    fn bores(&mut self, s: &mut Shot, d: V3, step: f32) -> bool {
        s.p += d * step;
        if s.age % 3 == 0 {
            self.site.dig(s.p + d * 3.0, 7.6, 3);
            self.site.dig(s.p + d * 3.0 - V3::UP * 5.0, 7.0, 3);
            self.site.shove(s.p + d * 4.0, 9.0, d * 60.0, true);
        }
        for i in 0..self.foes.len() {
            let f = &self.foes[i];
            if f.hp > 0.0 && f.a.off(s.p) < 6.0 && !s.hit.contains(&f.id) {
                s.hit.push(f.id);
                self.strike(i, s.harm * 1.5, d * 60.0, Blow::Edge);
            }
        }
        true
    }

    /// What a shot leaves where it ends.
    fn spend(&mut self, s: &Shot, p: V3, d: V3) {
        let w = &mut self.site.w;
        match s.kind {
            Shell::Bolt(Element::Fire) => {
                w.splash(p, 4.2, FIRE, 150);
                heat(w, p, 4.8);
            }
            Shell::Fire => {
                w.splash(p, 3.6, FIRE, 130);
                heat(w, p, 4.2);
            }
            Shell::Bolt(Element::Frost) => {
                crate::tricks::freeze(w, p, 7.0);
                w.splash(p, 2.6, SNOW, 110);
            }
            Shell::Bolt(Element::Acid) => w.splash(p, 3.0, ACID, 160),
            Shell::Bolt(Element::Sand) => w.splash(p, 3.6, SAND, 190),
            Shell::Slag => {
                w.splash(p, 2.6, LAVA, 200);
                heat(w, p, 5.0);
            }
            Shell::Spit => w.splash(p, 2.4, ACID, 130),
            Shell::Clod => w.splash(p, 2.6, SAND, 170),
            Shell::Shard => w.splash(p, 1.6, SNOW, 90),
            Shell::Bone => {
                self.site.dig(p + d * 1.5, 2.2, 2);
            }
            _ => {}
        }
        self.cue(Cue::Fizz(p));
    }
}

/// Sets alight what can burn.
pub fn heat(w: &mut Cells, p: V3, r: f32) {
    let mut all = Vec::new();
    Cells::ball(p, r, |i, _, _| all.push(i));
    for i in all {
        w.ignite(i, 130);
    }
}
