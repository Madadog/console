//! What flies and isn't rubble: arrows, bolts, bombs.

use crate::arms::*;
use crate::bodies::GRAVITY;
use crate::cells::*;
use crate::foes::Blow;
use crate::maths::*;
use crate::run::*;
use crate::site::DT;
use crate::stuff::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shell {
    Arrow,
    Bolt(Element),
    Crescent,
    Bomb,
    /// An imp's fire, a smelter's slag and a king's bones.
    Fire,
    Slag,
    Bone,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub p: V3,
    pub v: V3,
    pub kind: Shell,
    pub mine: bool,
    pub harm: f32,
    pub age: u32,
    /// An arrow that went through a flame.
    pub lit: bool,
    pub hit: Vec<u32>,
    /// Ticks since it stuck in something.
    pub stuck: Option<u32>,
}

impl Shell {
    fn falls(self) -> f32 {
        match self {
            Shell::Arrow => 0.35,
            Shell::Bomb | Shell::Slag => 0.8,
            Shell::Fire => 0.45,
            Shell::Bolt(Element::Sand) => 0.3,
            _ => 0.0,
        }
    }
    fn lasts(self) -> u32 {
        match self {
            Shell::Crescent => 26,
            Shell::Bomb => 95,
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
        self.shots.push(Shot { p, v, kind, mine, harm, age: 0, lit: false, hit: Vec::new(), stuck: None });
        self.cue(Cue::Shoot(p, kind));
    }

    pub fn shots_fly(&mut self) {
        let mut all = std::mem::take(&mut self.shots);
        all.retain_mut(|s| self.flies(s));
        self.shots.append(&mut all);
        let n = self.shots.len();
        if n > 160 {
            self.shots.drain(..n - 160);
        }
    }

    fn flies(&mut self, s: &mut Shot) -> bool {
        s.age += 1;
        if let Some(t) = &mut s.stuck {
            *t += 1;
            // Out of what isn't there any more.
            return *t < 900 && self.site.w.solid(s.p + s.v.unit() * 1.5);
        }
        if s.kind == Shell::Bomb && s.age >= s.kind.lasts() {
            self.site.boom(s.p, 17.0, s.harm, s.mine, 1);
            return false;
        }
        if s.age > s.kind.lasts() || s.p.y < -10.0 {
            return false;
        }
        s.v.y -= GRAVITY * s.kind.falls() * DT;
        let d = s.v.unit();
        let step = s.v.len() * DT;
        let here = self.site.w.get(cell(s.p));
        if s.kind == Shell::Arrow && matches!(here, FIRE | LAVA | EMBER) {
            s.lit = true;
        }
        if is(here, F_LIQUID) {
            s.v = s.v * 0.9;
        }
        let wide = match s.kind {
            Shell::Crescent => 5.0,
            Shell::Arrow => 0.8,
            _ => 1.6,
        };
        let wall = self.site.cast(s.p, d, step);
        let far = wall.as_ref().map_or(step, |w| w.0.t);
        if s.kind == Shell::Bomb {
            if s.age > 4 && s.mine && self.foes.iter().any(|f| f.hp > 0.0 && f.a.off(s.p) < 2.5) {
                s.age = s.age.max(s.kind.lasts() - 3);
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
                if f.hp <= 0.0 || s.hit.contains(&f.id) || f.a.ray(s.p, d, wide).is_none_or(|t| t > far + 1.0) {
                    continue;
                }
                s.hit.push(f.id);
                let push = d * 50.0;
                let hurt = self.strike(i, s.harm, push, Blow::Shot);
                if s.lit {
                    self.foes[i].burn = 150;
                }
                match s.kind {
                    Shell::Crescent if hurt => {}
                    Shell::Bolt(e) => {
                        let f = &mut self.foes[i];
                        match e {
                            Element::Fire => f.burn = f.burn.max(130),
                            Element::Frost => f.chill = f.chill.max(170),
                            Element::Acid => f.raw = 200,
                            Element::Sand => f.stun(26),
                        }
                        self.spend(s, s.p, d);
                        return false;
                    }
                    _ => return false,
                }
            }
        } else if self.phase == Phase::Play && self.me.ray(s.p, d, wide * 0.6).is_some_and(|t| t <= far + 1.0) {
            let (who, burns) = match s.kind {
                Shell::Fire => ("AN IMP'S FIRE", true),
                Shell::Slag => ("THE SMELTER'S SLAG", true),
                Shell::Bone => ("THE KING'S BONES", false),
                _ => ("AN ARROW", s.lit),
            };
            if self.arm.dash == 0 {
                if self.hurt(s.harm, Some(s.p - d * 10.0), who) && burns {
                    self.arm.burn = self.arm.burn.max(70);
                }
                self.spend(s, s.p, d);
                return false;
            }
        }
        if s.kind == Shell::Crescent {
            // Goes through all that a blade does.
            let side = d.cross(V3::UP).unit();
            self.site.slice(s.p, d, side.cross(d).unit(), 8.0, 2);
        }
        if let Some((h, _)) = wall {
            s.p += d * (far - 0.4).max(0.0);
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
                let mut wet = Vec::new();
                Cells::ball(p, 7.0, |i, _, _| wet.push(i));
                for i in wet {
                    match w.mat[i] {
                        WATER | BLOOD => w.put(i, ICE, 0),
                        LAVA => w.put(i, OBSIDIAN, 0),
                        FIRE => w.put(i, AIR, 0),
                        EMBER => w.put(i, WOOD, 0),
                        _ => {}
                    }
                }
                w.splash(p, 2.6, SNOW, 110);
            }
            Shell::Bolt(Element::Acid) => w.splash(p, 3.0, ACID, 160),
            Shell::Bolt(Element::Sand) => w.splash(p, 3.6, SAND, 190),
            Shell::Slag => {
                w.splash(p, 2.6, LAVA, 200);
                heat(w, p, 5.0);
            }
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
