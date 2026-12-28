//! Who lives down there, and what they do about visitors.

use crate::actor::*;
use crate::bodies::Body;
use crate::cells::*;
use crate::gen::GROUND;
use crate::maths::*;
use crate::nav::FAR;
use crate::run::*;
use crate::stuff::*;
use crate::themes::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Crawler,
    Husk,
    Archer,
    Blob,
    Wisp,
    /// Runs up to you and goes off.
    Bomber,
    Golem,
    /// Keeps away, and sings: shots that follow, and a shield for the rest.
    Cantor,
    Guardian,
}

pub struct Kit {
    pub name: &'static str,
    pub hp: f32,
    pub hurts: f32,
    pub speed: f32,
    pub r: f32,
    pub h: f32,
    pub xp: u32,
    /// How near it comes to strike.
    pub reach: f32,
    /// Ticks it winds up, so that one can get out of the way.
    pub wind: u32,
    pub rest: u32,
    pub flies: bool,
}

pub fn kit(k: Kind) -> &'static Kit {
    const fn n(name: &'static str, hp: f32, hurts: f32, speed: f32, r: f32, h: f32, xp: u32, reach: f32, wind: u32, rest: u32, flies: bool) -> Kit {
        Kit { name, hp, hurts, speed, r, h, xp, reach, wind, rest, flies }
    }
    static ALL: [Kit; 9] = [
        n("CRAWLER", 24.0, 8.0, 17.0, 1.4, 2.8, 5, 6.0, 20, 34, false),
        n("HUSK", 42.0, 13.0, 11.5, 1.4, 6.8, 8, 7.0, 32, 44, false),
        n("ARCHER", 28.0, 11.0, 11.0, 1.3, 6.6, 8, 40.0, 42, 70, false),
        n("BLOB", 34.0, 9.0, 12.0, 1.9, 3.6, 7, 5.5, 16, 40, false),
        n("WISP", 20.0, 9.0, 13.0, 1.2, 2.6, 8, 34.0, 34, 64, true),
        n("BOMBER", 22.0, 30.0, 18.5, 1.5, 3.8, 8, 6.0, 36, 10, false),
        n("GOLEM", 110.0, 24.0, 8.0, 2.4, 9.4, 18, 9.0, 46, 60, false),
        n("CANTOR", 44.0, 13.0, 10.0, 1.3, 7.2, 14, 42.0, 50, 80, false),
        n("GUARDIAN", 1050.0, 22.0, 13.0, 3.6, 13.0, 90, 11.0, 38, 34, false),
    ];
    &ALL[k as usize]
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Sleep,
    Hunt,
    Wind,
    Strike,
    Rest,
    /// Knocked silly.
    Dazed,
}

#[derive(Clone, Debug)]
pub struct Foe {
    pub id: u32,
    pub kind: Kind,
    pub a: Actor,
    pub yaw: f32,
    pub hp: f32,
    pub most: f32,
    pub act: Act,
    pub t: u32,
    pub hurts: f32,
    /// Ticks it burns, is cold, and shows that it was hit.
    pub burning: u32,
    pub cold: u32,
    pub flash: u32,
    pub elite: bool,
    /// Half a blob.
    pub small: bool,
    /// What a guardian is up to.
    pub pick: usize,
    pub aim: V3,
    /// Which way round it goes.
    pub side: f32,
    pub seen: u32,
    pub stride: f32,
    pub dead: bool,
    /// Killed by something heavy.
    pub squashed: bool,
}

impl Foe {
    pub fn new(id: u32, kind: Kind, p: V3, floor: usize, elite: bool) -> Foe {
        let k = kit(kind);
        let boss = kind == Kind::Guardian;
        let hp = k.hp * (1.0 + 0.55 * floor as f32 + 0.07 * (floor * floor) as f32) * if elite { 2.2 } else { 1.0 };
        let grown = if elite { 1.25 } else { 1.0 };
        Foe {
            id,
            kind,
            a: Actor::new(p + v3(0.0, if k.flies { 7.0 } else { 0.0 }, 0.0), k.r * grown, k.h * grown),
            yaw: 0.0,
            hp,
            most: hp,
            act: Act::Sleep,
            t: 0,
            hurts: k.hurts * (0.85 + 0.3 * floor as f32) * if elite { 1.35 } else { 1.0 } * if boss { 1.0 + 0.02 * floor as f32 } else { 1.0 },
            burning: 0,
            cold: 0,
            flash: 0,
            elite,
            small: false,
            pick: 0,
            aim: V3::ZERO,
            side: if id % 2 == 0 { 1.0 } else { -1.0 },
            seen: 0,
            stride: 0.0,
            dead: false,
            squashed: false,
        }
    }

    pub fn eye(&self) -> V3 {
        self.a.p + v3(0.0, self.a.h * 0.8, 0.0)
    }

    fn act(&mut self, a: Act) {
        self.act = a;
        self.t = 0;
    }
}

impl Run {
    /// One tick of one foe. It is out of the list while it acts.
    pub fn foe(&mut self, f: &mut Foe) {
        let k = kit(f.kind);
        f.t += 1;
        f.flash = f.flash.saturating_sub(1);
        f.cold = f.cold.saturating_sub(1);
        let hero = self.me.p;
        let to = hero - f.a.p;
        let dist = to.flat().len();
        let near = dist < 66.0;
        if f.act == Act::Sleep {
            // Far from everything nothing needs to move.
            if near && (self.tick + f.id) % 10 == 0 && dist < 48.0 && self.world.sees(f.eye(), self.eye()) || self.noise.is_some_and(|n| (n.0 - f.a.p).len() < n.1) {
                f.act(Act::Hunt);
                f.t = 1;
                self.cues.push(Cue::Alert(f.a.mid(), f.kind));
            } else if near {
                f.a.walk(&self.world, &mut self.bodies, V3::ZERO, 0.2, DT);
                if k.flies {
                    f.a.p.y = f.a.p.y.max(GROUND_F + 4.0);
                }
            }
            return self.foe_ails(f);
        }
        if !near && f.kind != Kind::Guardian {
            f.act(Act::Sleep);
            return;
        }
        let sees = self.world.sees(f.eye(), self.eye());
        f.seen = if sees { 0 } else { f.seen + 1 };
        let slow = if f.cold > 0 { 0.45 } else { 1.0 };
        let mut want = V3::ZERO;
        if matches!(f.act, Act::Hunt | Act::Wind) {
            let d = turn_to(f.yaw, to.yaw());
            f.yaw += d.clamp(-0.13, 0.13) * slow;
        }
        if f.kind == Kind::Guardian {
            want = self.guardian(f, to, dist);
        } else {
            match f.act {
                Act::Hunt => {
                    let far = matches!(f.kind, Kind::Archer | Kind::Wisp | Kind::Cantor);
                    let direct = sees && (dist < 26.0 || k.flies) && (to.y.abs() < 4.0 || k.flies);
                    let way = if direct { to.flat().unit() } else { self.flow.way(&self.ground, f.a.p) };
                    want = way * k.speed;
                    if far && sees {
                        let round = v3(-to.z, 0.0, to.x).unit() * f.side;
                        want = if dist < 17.0 { to.flat().unit() * -k.speed } else if dist < k.reach * 0.75 { round * (k.speed * 0.5) } else { want };
                        if f.a.bumped {
                            f.side = -f.side;
                        }
                    }
                    if f.kind == Kind::Blob {
                        // In hops.
                        if f.a.ground && f.t % 38 == 0 {
                            f.a.v.y = 15.0;
                            self.cues.push(Cue::Hop(f.a.p));
                        }
                        if f.a.ground {
                            want = V3::ZERO;
                        }
                    } else if f.a.bumped && f.a.ground && f.t % 20 == 0 && !far {
                        f.a.v.y = 14.0;
                    }
                    let close = dist < k.reach + self.me.r && (to.y.abs() < 7.0 || far);
                    if close && (sees || dist < 6.0) && f.t > k.rest / 2 {
                        f.act(Act::Wind);
                        if f.kind == Kind::Bomber {
                            self.cues.push(Cue::Fuse(f.a.mid()));
                        }
                    }
                }
                Act::Wind => {
                    if f.kind == Kind::Crawler && f.t + 6 > k.wind {
                        f.aim = to.unit();
                    }
                    if f.kind == Kind::Bomber {
                        want = to.flat().unit() * k.speed * 0.6;
                    }
                    let wind = (k.wind as f32 / slow) as u32;
                    if f.t >= wind {
                        f.aim = (self.me.mid() - f.eye()).unit();
                        f.act(Act::Strike);
                        self.strike(f, to, dist);
                    }
                }
                Act::Strike => {
                    if f.kind == Kind::Crawler && f.t < 14 {
                        want = f.aim.flat() * 40.0;
                        if dist < 3.4 && to.y.abs() < 4.0 && self.hurt(f.hurts, Some(f.a.p), Hurt::Blow) {
                            f.t = 14;
                        }
                    }
                    if f.t > 14 {
                        f.act(Act::Rest);
                    }
                }
                Act::Rest | Act::Dazed => {
                    if f.t > k.rest {
                        f.act(Act::Hunt);
                    }
                }
                Act::Sleep => {}
            }
        }
        want = want * slow;
        // They don't stand in each other.
        for o in &self.foes {
            let d = (f.a.p - o.a.p).flat();
            let gap = f.a.r + o.a.r;
            if d.len2() < gap * gap && d.len2() > 1e-4 && (f.a.p.y - o.a.p.y).abs() < 6.0 {
                want += d.unit() * 9.0;
            }
        }
        if k.flies {
            let up = (hero.y + 7.5 + ((self.tick + f.id * 40) as f32 * 0.05).sin() * 2.0 - f.a.p.y).clamp(-8.0, 8.0);
            f.a.fly(&self.world, &mut self.bodies, v3(want.x, up, want.z), 0.08, DT);
        } else {
            let grip = if f.act == Act::Dazed || f.act == Act::Rest && f.kind != Kind::Guardian { 0.09 } else if f.a.ground { 0.25 } else { 0.05 };
            f.a.walk(&self.world, &mut self.bodies, want, grip, DT);
        }
        f.stride += f.a.v.flat().len() * DT;
        self.foe_ails(f);
        self.elbow(f);
    }

    /// Nobody stands inside anybody. One can roll past, though.
    fn elbow(&mut self, f: &mut Foe) {
        let to = (self.me.p - f.a.p).flat();
        let big = f.kind == Kind::Guardian;
        let near = f.a.r + self.me.r + if big { 3.2 } else { 1.0 } - to.len();
        if near <= 0.0 || self.dodge > 0 || f.act == Act::Sleep || (self.me.p.y - f.a.p.y).abs() > f.a.h {
            return;
        }
        let way = to.unit() * near.min(2.0);
        self.me.v += way * if big { 5.0 } else { 1.5 };
        if !big {
            f.a.v += way * -3.0;
        }
    }

    /// Fire, lava and being buried hurt foes as well.
    fn foe_ails(&mut self, f: &mut Foe) {
        if (self.tick + f.id) % 12 != 0 {
            return;
        }
        let w = &self.world;
        let boss = f.kind == Kind::Guardian;
        if f.a.touches(w, LAVA) {
            f.burning = 150;
            self.hit_foe(f, if boss { 8.0 } else { 16.0 }, Hurt::Fire, V3::ZERO);
        } else if f.a.touches(w, FIRE) && f.kind != Kind::Guardian {
            f.burning = f.burning.max(120);
        }
        if f.a.liquid == WATER {
            f.burning = 0;
        }
        if f.burning > 0 {
            f.burning = f.burning.saturating_sub(12);
            let k = 1.4 + 0.55 * self.n as f32;
            self.hit_foe(f, if f.cold > 0 { k * 0.5 } else { k }, Hurt::Fire, V3::ZERO);
        }
        if f.a.stuck {
            self.hit_foe(f, 5.0 + 2.0 * self.n as f32, Hurt::Crush, V3::ZERO);
        }
    }

    fn strike(&mut self, f: &mut Foe, to: V3, dist: f32) {
        let k = kit(f.kind);
        let reach = k.reach + self.me.r + 1.0;
        let ahead = to.flat().unit().dot(V3::looking(f.yaw, 0.0)) > 0.4;
        match f.kind {
            Kind::Crawler => {
                f.a.v.y = 9.0;
                f.a.ground = false;
            }
            Kind::Husk | Kind::Blob => {
                if dist < reach && ahead && to.y.abs() < 7.0 {
                    self.hurt(f.hurts, Some(f.a.p), Hurt::Blow);
                }
                self.cues.push(Cue::Swipe(f.eye() + V3::looking(f.yaw, 0.0) * 3.0));
            }
            Kind::Golem => {
                let at = f.a.p + V3::looking(f.yaw, 0.0) * 6.0;
                if (self.me.p - at).flat().len() < 7.5 && to.y.abs() < 9.0 {
                    self.hurt(f.hurts, Some(f.a.p), Hurt::Blow);
                }
                self.smash(at + v3(0.0, 0.5, 0.0), 3.2, 2.2, false);
                self.cues.push(Cue::Thud(at, 1.0));
            }
            Kind::Bomber => {
                f.hp = 0.0;
                f.dead = true;
                self.blast(f.a.mid(), 5.5, 2.4, f.hurts, false);
            }
            Kind::Archer => {
                let from = f.eye();
                // A little ahead of where you are going.
                let t = dist / 62.0;
                let at = self.me.mid() + self.me.v.flat() * (t * 0.6) + v3(0.0, 0.5 * 20.0 * t * t, 0.0);
                self.shoot(from, (at - from).unit() * 62.0, ShotKind::Arrow, f.hurts, false);
            }
            Kind::Wisp => {
                let from = f.a.mid();
                self.shoot(from, (self.me.mid() - from).unit() * 34.0, ShotKind::Bolt, f.hurts, false);
            }
            Kind::Cantor => {
                let from = f.eye();
                let aim = (self.me.mid() - from).unit();
                let side = v3(-aim.z, 0.0, aim.x);
                for s in [-1.0, 0.0, 1.0] {
                    self.shoot(from, (aim + side * (s * 0.5) + v3(0.0, 0.25, 0.0)).unit() * 24.0, ShotKind::Seeker, f.hurts, false);
                }
                for o in self.foes.iter_mut().filter(|o| (o.a.p - f.a.p).len() < 30.0 && o.hp > 0.0) {
                    o.hp = (o.hp + o.most * 0.12).min(o.most);
                }
                self.cues.push(Cue::Sing(from));
            }
            Kind::Guardian => {}
        }
    }

    // ------------------------------------------------------------ guardians

    /// What a guardian does. Returns where it wants to go.
    fn guardian(&mut self, f: &mut Foe, to: V3, dist: f32) -> V3 {
        let theme = &THEMES[self.n];
        let k = kit(f.kind);
        // It gets angry.
        let haste = if f.hp < f.most * 0.45 { 0.72 } else { 1.0 };
        let after = |t: f32| f.t as f32 > t * haste;
        let ahead = to.flat().unit();
        let m = theme.moves[f.pick % theme.moves.len()];
        match f.act {
            Act::Hunt => {
                if dist < k.reach && f.t > 26 && ahead.dot(V3::looking(f.yaw, 0.0)) > 0.5 {
                    // Close by, it just hits.
                    f.act(Act::Rest);
                    self.cues.push(Cue::Swipe(f.eye() + ahead * 5.0));
                    let at = f.a.p + ahead * 7.0;
                    self.smash(at + v3(0.0, 2.0, 0.0), 3.6, 2.6, false);
                    if dist < k.reach && to.y < 10.0 {
                        self.hurt(f.hurts * 0.8, Some(f.a.p), Hurt::Blow);
                    }
                    return V3::ZERO;
                }
                if after(74.0) {
                    let n = theme.moves.len();
                    f.pick = (f.pick + 1 + self.rng.int(0, n as i32 - 1) as usize) % n;
                    f.act(Act::Wind);
                    f.aim = self.me.p;
                    self.cues.push(Cue::Roar(f.eye(), theme.moves[f.pick]));
                }
                let way = if f.seen < 30 { ahead } else { self.flow.way(&self.ground, f.a.p) };
                way * (k.speed * if haste < 1.0 { 1.35 } else { 1.0 })
            }
            Act::Wind => {
                if after(k.wind as f32) {
                    f.act(Act::Strike);
                    f.aim = self.me.p;
                    match m {
                        Move::Slam => {
                            // Lands in a second or so where you were.
                            let d = self.me.p - f.a.p;
                            f.a.v = v3(d.x, 0.0, d.z).at_most(34.0) * 1.05 + v3(0.0, 21.0, 0.0);
                            f.a.ground = false;
                        }
                        Move::Charge => f.aim = ahead,
                        Move::Hurl => self.hurl(f),
                        _ => {}
                    }
                }
                V3::ZERO
            }
            Act::Strike => match m {
                Move::Slam => {
                    if f.a.ground && f.t > 8 {
                        let p = f.a.p;
                        self.smash(p, 6.0, 1.8, false);
                        self.rings.push(Ring { at: p + v3(0.0, 0.5, 0.0), r: 4.0, far: 34.0, hurts: f.hurts });
                        self.cues.push(Cue::Thud(p, 3.0));
                        f.act(Act::Rest);
                    }
                    f.a.v.flat() * 1.2
                }
                Move::Charge => {
                    let ahead = f.a.mid() + f.aim * (f.a.r + 1.0);
                    for y in [-4.0, 0.0, 4.0] {
                        self.smash(ahead + v3(0.0, y, 0.0), 3.4, 3.5, false);
                    }
                    if dist < f.a.r + 3.0 && self.hurt(f.hurts * 1.2, Some(f.a.p), Hurt::Blow) {
                        self.me.v += f.aim * 34.0 + v3(0.0, 10.0, 0.0);
                    }
                    if f.a.bumped && f.t > 10 && f.a.v.flat().len() < 16.0 {
                        // Into the wall.
                        f.act(Act::Dazed);
                        self.cues.push(Cue::Thud(f.a.mid(), 3.0));
                        self.cues.push(Cue::Say(f.eye(), "DAZED"));
                        return V3::ZERO;
                    }
                    if f.t > 80 {
                        f.act(Act::Rest);
                    }
                    f.aim * 46.0
                }
                Move::Volley => {
                    if f.t % 18 == 1 {
                        let from = f.eye();
                        let aim = (self.me.mid() - from).unit();
                        let side = v3(-aim.z, 0.0, aim.x);
                        let n = 3 + self.n as i32 / 2;
                        for i in -n / 2..=n / 2 {
                            self.shoot(from, (aim + side * (i as f32 * 0.16)).unit() * 38.0, ShotKind::Bolt, f.hurts * 0.6, false);
                        }
                    }
                    if f.t > 56 {
                        f.act(Act::Rest);
                    }
                    V3::ZERO
                }
                Move::Summon => {
                    if f.t == 1 && self.foes.len() < 5 {
                        for i in 0..2 + self.n as i32 / 3 {
                            let a = i as f32 * 2.1 + self.tick as f32;
                            let p = f.a.p + v3(a.cos(), 0.0, a.sin()) * 8.0;
                            let kind = theme.foes[self.rng.int(0, theme.foes.len() as i32) as usize].0;
                            let kind = if kind == Kind::Golem { Kind::Husk } else { kind };
                            self.spawn(kind, v3(p.x, GROUND_F, p.z), false, true);
                        }
                    }
                    if f.t > 30 {
                        f.act(Act::Rest);
                    }
                    V3::ZERO
                }
                Move::Rain => {
                    if f.t % 16 == 1 {
                        let off = self.rng.ball().flat() * if f.t < 4 { 0.0 } else { 9.0 };
                        let at = self.me.p + self.me.v.flat() * 0.5 + off;
                        self.falls.push((34, v3(at.x, GROUND_F, at.z)));
                    }
                    if f.t > 90 {
                        f.act(Act::Rest);
                    }
                    V3::ZERO
                }
                Move::Pour => {
                    // Up to the knees, but it isn't to drown the hall.
                    let l = crate::cells::LAYER;
                    let much = || self.world.mat[GROUND as usize * l..(GROUND as usize + 16) * l].iter().filter(|&&m| m == theme.pool).count();
                    if f.t % 14 == 1 && much() < if theme.pool == LAVA { 700 } else { 1600 } {
                        let at = self.me.p + self.rng.ball().flat() * 8.0 + v3(0.0, 15.0, 0.0);
                        for i in World::ball(at, if theme.pool == LAVA { 2.2 } else { 3.6 }) {
                            if self.world.mat[i] == AIR {
                                self.world.set(i, theme.pool);
                            }
                        }
                        self.cues.push(Cue::Splash(at));
                    }
                    if f.t > 60 {
                        f.act(Act::Rest);
                        // Whoever is in the wet, or in the sand, has a shot coming.
                        let from = f.eye();
                        self.shoot(from, (self.me.mid() - from).unit() * 44.0, ShotKind::Bolt, f.hurts, false);
                    }
                    V3::ZERO
                }
                Move::Hurl => {
                    if f.t > 20 {
                        f.act(Act::Rest);
                    }
                    V3::ZERO
                }
            },
            Act::Rest => {
                if after(k.rest as f32) {
                    f.act(Act::Hunt);
                }
                V3::ZERO
            }
            Act::Dazed => {
                if f.t > 130 {
                    f.act(Act::Hunt);
                }
                V3::ZERO
            }
            Act::Sleep => V3::ZERO,
        }
    }

    /// Throws a block of what the hall is built of.
    fn hurl(&mut self, f: &Foe) {
        let m = THEMES[self.n].wall;
        let from = f.a.p + v3(0.0, f.a.h + 3.0, 0.0);
        let piece: Vec<(usize, u8)> = World::ball(from, 2.9).into_iter().map(|i| (i, m)).collect();
        if piece.len() < 4 {
            return;
        }
        let mut b = Body::from_world(&piece);
        let to = self.me.p + v3(0.0, 2.0, 0.0) + self.me.v.flat() * 0.4 - from;
        let t = (to.flat().len() / 46.0).max(0.35);
        b.vel = v3(to.x / t, to.y / t + 0.5 * crate::bodies::GRAVITY * t, to.z / t);
        b.spin = self.rng.ball() * 5.0;
        self.bodies.add(b);
        self.cues.push(Cue::Swipe(from));
    }

    /// Whether somebody could walk up to here from where the player is.
    pub fn reached(&self, p: V3) -> bool {
        self.flow.at(p) != FAR
    }
}
