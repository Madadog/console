//! A run through the seven floors: the player, blows, songs, shots, blasts, what
//! falls on whom, and what is lying about.
//!
//! Nothing here calls the console. What should be seen or heard is left in
//! `cues`.

use crate::actor::*;
use crate::bodies::*;
use crate::cells::*;
use crate::foes::{self, Act, Foe};
use crate::gen::{self, *};
use crate::hero::*;
use crate::items::{self, make, Gift, Item};
use crate::maths::*;
use crate::nav::*;
use crate::stuff::*;
use crate::themes::*;

pub const DT: f32 = 1.0 / 60.0;
pub const GROUND_F: f32 = GROUND as f32;
pub const EYE: f32 = 6.3;
/// How far one can reach with a hand, or a voice.
const HANDS: f32 = 8.0;
const VOICE: f32 = 60.0;

/// What the player asks for in a tick.
#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    /// To the right and ahead, -1 to 1.
    pub side: f32,
    pub ahead: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub strike: bool,
    /// Pressed this tick.
    pub sing: bool,
    pub dodge: bool,
    pub drink: bool,
    pub act: bool,
    /// Turns a found thing into coins.
    pub scrap: bool,
    /// Which song to have ready, from 1.
    pub song: usize,
    pub turn_song: i32,
    /// Which boon to take, from 1; or in a shop, which thing to buy.
    pub choose: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hurt {
    Blow,
    Shot,
    Fire,
    Crush,
    Song,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShotKind {
    Arrow,
    Bolt,
    Seeker,
    Tone,
    Ember,
    Frost,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub p: V3,
    pub v: V3,
    pub kind: ShotKind,
    pub hurts: f32,
    pub mine: bool,
    pub life: u32,
}

/// A wave running out along the floor. One can jump over it.
#[derive(Clone, Copy, Debug)]
pub struct Ring {
    pub at: V3,
    pub r: f32,
    pub far: f32,
    pub hurts: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Loot {
    Coin(u32),
    Heart(f32),
    Breath(f32),
    Flask,
    Gear(Item),
}

#[derive(Clone, Debug)]
pub struct Drop {
    pub p: V3,
    pub v: V3,
    pub what: Loot,
    pub age: u32,
}

/// Something that happened, to be shown and sounded.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    Swing(items::Kind),
    Shoot(V3, ShotKind),
    Struck(V3, f32, bool),
    Slain(V3, foes::Kind, bool),
    Broke(V3, u8, u32),
    Blast(V3, f32),
    Thud(V3, f32),
    Knock(V3, u8, f32),
    Sing(V3),
    Sang(Song, V3),
    NoBreath,
    Hurt(f32),
    Died,
    Level(u32),
    Got(Loot),
    Drank,
    Chime(usize, V3),
    Gate,
    Alert(V3, foes::Kind),
    Roar(V3, Move),
    Swipe(V3),
    Fuse(V3),
    Hop(V3),
    Splash(V3),
    Sizzle(V3),
    Catch(V3),
    Step,
    Jump,
    Land(f32),
    Dodge,
    Opened(V3),
    Bought,
    Poor,
    Prayed,
    Won(usize),
    Learned(Song),
    Floor(usize),
    Say(V3, &'static str),
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Play,
    /// Choosing a boon. The world waits.
    Choose([Boon; 3]),
    Dead(u32),
    /// Fading down to the next floor.
    Down(u32),
    Done,
}

pub struct Run {
    pub seed: u64,
    pub n: usize,
    pub tick: u32,
    pub world: World,
    pub bodies: Bodies,
    pub rooms: Vec<Room>,
    /// What stands about, and whether it was used.
    pub things: Vec<(Thing, V3, bool)>,
    pub lamps: Vec<(V3, u32)>,
    pub gate: Vec<usize>,
    pub gate_at: V3,
    guardian_at: V3,
    pub hero: Hero,
    pub me: Actor,
    pub yaw: f32,
    pub pitch: f32,
    pub foes: Vec<Foe>,
    pub shots: Vec<Shot>,
    pub rings: Vec<Ring>,
    /// Where the roof is about to come down, and in how many ticks.
    pub falls: Vec<(u32, V3)>,
    pub drops: Vec<Drop>,
    pub shop: Vec<(Loot, u32)>,
    pub ground: Ground,
    pub flow: Flow,
    pub cues: Vec<Cue>,
    pub rng: Rng,
    pub phase: Phase,
    pub noise: Option<(V3, f32)>,
    /// Tiles that have been seen.
    pub known: Vec<bool>,
    pub song: usize,
    /// The body that is held, and whether it was ever near.
    pub held: Option<u32>,
    /// Ticks since the last blow began, and until the next may.
    pub swing: u32,
    pub ready: f32,
    landed: bool,
    pub sung: u32,
    pub dodge: u32,
    pub dodge_wait: u32,
    dodge_way: V3,
    pub safe: u32,
    pub burning: u32,
    mending: f32,
    pub flash: u32,
    pub shake: f32,
    pub boss: Option<u32>,
    pub won: bool,
    next_id: u32,
    air: u32,
    stride: f32,
    jumped: u32,
    /// Boons that are still to be chosen.
    pub owed: u32,
}

impl Run {
    pub fn new(seed: u64, hero: Hero, n: usize) -> Run {
        let f = gen::floor(n, seed);
        let ground = Ground::new(&f.world);
        let mut r = Run {
            seed,
            n,
            tick: 0,
            world: f.world,
            bodies: Bodies::default(),
            rooms: f.rooms,
            things: f.things.iter().map(|t| (t.0, t.1, false)).collect(),
            lamps: f.lamps,
            gate: f.gate,
            gate_at: f.gate_at,
            guardian_at: f.guardian,
            hero,
            me: Actor::new(f.start, 1.3, 6.9),
            yaw: f.yaw,
            pitch: 0.0,
            foes: Vec::new(),
            shots: Vec::new(),
            rings: Vec::new(),
            falls: Vec::new(),
            drops: Vec::new(),
            shop: Vec::new(),
            ground,
            flow: Flow::default(),
            cues: vec![Cue::Floor(n)],
            rng: Rng::new(seed ^ 0x51_7E + n as u64 * 977),
            phase: Phase::Play,
            noise: None,
            known: vec![false; LAYER],
            song: 0,
            held: None,
            swing: 99,
            ready: 0.0,
            landed: true,
            sung: 0,
            dodge: 0,
            dodge_wait: 0,
            dodge_way: V3::ZERO,
            safe: 90,
            burning: 0,
            mending: 0.0,
            flash: 0,
            shake: 0.0,
            boss: None,
            won: false,
            next_id: 1,
            air: 0,
            stride: 0.0,
            jumped: 99,
            owed: 0,
        };
        for (kind, p) in f.foes {
            let elite = r.rng.chance(0.05 + 0.015 * n as f32);
            r.spawn(kind, p, elite, false);
        }
        for k in 0..4 {
            let what = match k {
                0 => Loot::Flask,
                1 => Loot::Gear(Item::find(&mut r.rng, n, 0.15, Some(items::Kind::Charm))),
                2 => Loot::Gear(Item::find(&mut r.rng, n, 0.15, Some(items::Kind::Armour))),
                _ => Loot::Gear(Item::find(&mut r.rng, n, 0.15, Some(r.hero.weapon()))),
            };
            let price = match &what {
                Loot::Gear(i) => i.price(),
                _ => 14 + 5 * n as u32,
            };
            r.shop.push((what, price));
        }
        r.flow.fill(&r.ground, r.me.p, 60);
        r
    }

    /// The same floor from its start, after a death, or the next one.
    pub fn again(&self, n: usize) -> Run {
        let mut hero = self.hero.clone();
        hero.rest();
        let mut r = Run::new(self.seed, hero, n);
        r.song = self.song;
        r.owed = self.owed;
        r
    }

    pub fn spawn(&mut self, kind: foes::Kind, p: V3, elite: bool, awake: bool) {
        self.next_id += 1;
        let mut f = Foe::new(self.next_id, kind, p, self.n, elite);
        if awake {
            f.act = Act::Rest;
        }
        self.foes.push(f);
    }

    pub fn eye(&self) -> V3 {
        self.me.p + v3(0.0, EYE, 0.0)
    }

    pub fn aim(&self) -> V3 {
        V3::looking(self.yaw, self.pitch)
    }

    pub fn theme(&self) -> &'static Theme {
        &THEMES[self.n]
    }

    pub fn chimes_left(&self) -> usize {
        self.things.iter().filter(|t| matches!(t.0, Thing::Chime(_)) && !t.2).count()
    }

    // ---------------------------------------------------------------- a tick

    pub fn tick(&mut self, i: &Input) {
        self.cues.clear();
        self.shake *= 0.9;
        match self.phase {
            Phase::Choose(offer) => {
                if (1..=3).contains(&i.choose) {
                    self.hero.take(offer[i.choose - 1]);
                    self.owed = self.owed.saturating_sub(1);
                    self.phase = Phase::Play;
                }
                return;
            }
            Phase::Dead(t) => {
                self.phase = Phase::Dead(t + 1);
                self.go_on();
                return;
            }
            Phase::Down(t) => {
                self.phase = Phase::Down(t + 1);
                return;
            }
            Phase::Done => return,
            Phase::Play => {}
        }
        if self.owed > 0 && self.safe == 0 && self.held.is_none() && self.dodge == 0 {
            self.phase = Phase::Choose(self.hero.offer(&mut self.rng));
            return;
        }
        self.tick += 1;
        self.hero.ticks += 1;
        self.player(i);
        self.go_on();
    }

    /// Everything but the player.
    fn go_on(&mut self) {
        if !matches!(self.phase, Phase::Play) {
            self.tick += 1;
        }
        if self.tick % 2 == 0 {
            self.world.step();
        }
        self.happen();
        self.collapse();
        self.bodies.step(&mut self.world, DT);
        self.land();
        self.fly();
        self.waves();
        // Each foe is taken out while it acts, and sees the others.
        let mut k = 0;
        while k < self.foes.len() {
            let mut f = self.foes.swap_remove(k);
            self.foe(&mut f);
            if f.hp <= 0.0 || f.dead {
                self.slay(&f);
                continue;
            }
            self.foes.push(f);
            let last = self.foes.len() - 1;
            self.foes.swap(k, last);
            k += 1;
        }
        self.noise = None;
        self.gather();
        self.ground.look(&self.world, 4);
        if self.tick % 18 == 0 {
            self.flow.fill(&self.ground, self.me.p, 46);
        }
        if self.tick % 12 == 0 {
            self.explore();
        }
        if self.tick % 30 == 0 {
            let w = &self.world;
            self.lamps.retain(|l| w.at(l.0) == LAMP);
        }
    }

    fn explore(&mut self) {
        let (tx, tz) = ((self.me.p.x * 0.5) as i32, (self.me.p.z * 0.5) as i32);
        for dz in -12i32..=12 {
            for dx in -12i32..=12 {
                let (x, z) = (tx + dx, tz + dz);
                if dx * dx + dz * dz < 150 && x >= 0 && z >= 0 && x < NX as i32 && z < NZ as i32 {
                    let t = z as usize * NX + x as usize;
                    if !self.known[t] && self.flow.dist[t] < 30 {
                        self.known[t] = true;
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ the player

    fn player(&mut self, i: &Input) {
        self.yaw = i.yaw;
        self.pitch = i.pitch.clamp(-1.5, 1.5);
        for t in [&mut self.safe, &mut self.sung, &mut self.dodge, &mut self.dodge_wait, &mut self.flash] {
            *t = t.saturating_sub(1);
        }
        self.jumped = self.jumped.saturating_add(1);
        self.ready = (self.ready - 1.0).max(0.0);
        self.hero.breath = (self.hero.breath + self.hero.breathing()).min(self.hero.most_breath());
        if self.mending > 0.0 {
            let k = self.mending.min(self.hero.most_hp() * 0.0022);
            self.mending -= k;
            self.hero.hp = (self.hero.hp + k).min(self.hero.most_hp());
        }

        let (ahead, side) = (V3::looking(self.yaw, 0.0), V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0));
        let way = (ahead * i.ahead + side * i.side).at_most(1.0);
        let mut speed = self.hero.speed();
        if self.held.is_some() {
            speed *= 0.85;
        }
        let mut want = way * speed;
        if i.dodge && self.dodge_wait == 0 {
            self.dodge = 12;
            self.dodge_wait = (52.0 / (1.0 + 0.25 * self.hero.boon(Boon::Feet))) as u32;
            self.safe = self.safe.max(13);
            self.dodge_way = if way.len2() > 0.01 { way.unit() } else { -ahead };
            self.cues.push(Cue::Dodge);
        }
        if self.dodge > 0 {
            want = self.dodge_way * 58.0;
        }
        self.air = if self.me.ground { 0 } else { self.air + 1 };
        let swims = self.me.wet > 0.6;
        if i.jump && (self.air < 7 || swims) && self.jumped > 14 {
            self.me.v.y = if swims { 13.0 } else { 21.5 + 1.8 * self.hero.boon(Boon::Feet) };
            self.me.ground = false;
            self.jumped = 0;
            self.cues.push(Cue::Jump);
        }
        let fell = -self.me.v.y;
        let was = self.me.ground;
        let grip = if self.dodge > 0 { 0.6 } else if self.me.ground { 0.24 } else { 0.09 };
        self.me.walk(&self.world, &mut self.bodies, want, grip, DT);
        if self.me.ground && !was {
            if fell > 14.0 {
                self.cues.push(Cue::Land(fell));
            }
            if fell > 46.0 {
                self.hurt((fell - 40.0) * 0.8, None, Hurt::Crush);
            }
        }
        if self.me.ground {
            self.stride += self.me.v.flat().len() * DT;
            if self.stride > 6.5 {
                self.stride = 0.0;
                self.cues.push(Cue::Step);
            }
        }
        self.ails();

        if i.drink && self.hero.flasks > 0 && self.hero.hp < self.hero.most_hp() - 1.0 {
            self.hero.flasks -= 1;
            self.mending += self.hero.flask();
            self.cues.push(Cue::Drank);
        }
        if (1..=self.hero.songs).contains(&i.song) {
            self.song = i.song - 1;
        }
        if i.turn_song != 0 {
            self.song = (self.song as i32 + i.turn_song).rem_euclid(self.hero.songs as i32) as usize;
        }
        self.swing = self.swing.saturating_add(1);
        if let Some(id) = self.held {
            self.carry(id);
            if (i.sing || i.strike) && self.sung == 0 {
                self.throw(id);
                self.ready = 14.0;
            }
        } else {
            if i.strike && self.ready <= 0.0 {
                self.ready = self.hero.pace();
                self.swing = 0;
                self.landed = false;
                self.cues.push(Cue::Swing(self.hero.weapon()));
            }
            if i.sing && self.sung == 0 {
                self.sing();
            }
        }
        if !self.landed && self.swing >= make(self.hero.weapon()).lands {
            self.landed = true;
            self.blow();
        }
        self.touch(i);
    }

    fn ails(&mut self) {
        if self.tick % 15 != 0 {
            return;
        }
        if self.me.touches(&self.world, LAVA) {
            self.burning = 120;
            self.hurt(9.0 + 2.0 * self.n as f32, None, Hurt::Fire);
        } else if self.me.touches(&self.world, FIRE) {
            self.burning = self.burning.max(75);
        }
        if self.me.liquid == WATER {
            self.burning = 0;
        }
        if self.burning > 0 {
            self.burning = self.burning.saturating_sub(15);
            self.hurt(2.0 + 0.6 * self.n as f32, None, Hurt::Fire);
        }
        if self.me.stuck {
            // Buried. One claws one's way out, and it hurts.
            self.hurt(3.0, None, Hurt::Crush);
            let p = self.me.p;
            for y in [1.5, 4.5, 7.0] {
                self.smash(p + v3(0.0, y, 0.0), 2.4, 9.0, true);
            }
        }
    }

    /// Hurts the player. False if that did nothing.
    pub fn hurt(&mut self, much: f32, from: Option<V3>, how: Hurt) -> bool {
        let lasting = how == Hurt::Fire;
        if self.phase != Phase::Play || self.safe > 0 && !lasting || self.won {
            return false;
        }
        let much = much * if lasting { 1.0 } else { self.hero.through() };
        self.hero.hp -= much;
        self.flash = 14;
        if !lasting {
            self.safe = 16;
            self.shake = self.shake.max((much * 0.05).min(1.2));
        }
        if let Some(p) = from {
            self.me.v += (self.me.p - p).flat().unit() * 13.0;
        }
        self.cues.push(Cue::Hurt(much));
        if self.hero.hp <= 0.0 {
            self.hero.hp = 0.0;
            self.hero.deaths += 1;
            self.hero.coins -= self.hero.coins / 3;
            self.phase = Phase::Dead(0);
            self.let_go();
            self.cues.push(Cue::Died);
        }
        true
    }

    fn crit(&mut self, much: f32) -> (f32, bool) {
        if self.rng.chance(self.hero.luck()) { (much * 2.0, true) } else { (much, false) }
    }

    fn blow(&mut self) {
        let k = self.hero.weapon();
        let m = make(k);
        let (eye, aim) = (self.eye(), self.aim());
        let much = self.hero.blow() * self.rng.between(0.88, 1.12);
        match k {
            items::Kind::Bow => {
                let from = eye + aim * 1.2 + V3::looking(self.yaw + 1.57, 0.0) * 0.6 - v3(0.0, 0.5, 0.0);
                let at = eye + aim * self.look(aim, 90.0);
                return self.shoot(from, (at - from).unit() * 88.0, ShotKind::Arrow, much, true);
            }
            items::Kind::Fork => {
                let from = eye + aim * 1.4 + V3::looking(self.yaw + 1.57, 0.0) * 1.1 - v3(0.0, 1.0, 0.0);
                let at = eye + aim * self.look(aim, 90.0);
                return self.shoot(from, (at - from).unit() * 66.0, ShotKind::Tone, much, true);
            }
            _ => {}
        }
        self.noise = Some((eye, 24.0));
        let mut hit = false;
        let mut foes = std::mem::take(&mut self.foes);
        for f in &mut foes {
            // To the nearest point of it.
            let y = eye.y.clamp(f.a.p.y, f.a.p.y + f.a.h);
            let to = v3(f.a.p.x, y, f.a.p.z) - eye;
            let far = to.len() - f.a.r;
            if far < m.reach && (to.unit().dot(aim) > m.wide || far < 1.5) && self.world.sees(eye, eye + to.unit() * far.max(0.0)) {
                let (much, twice) = self.crit(much);
                self.hit_foe(f, much, Hurt::Blow, aim.flat().unit() * m.shove + v3(0.0, m.shove * 0.25, 0.0));
                self.cues.push(Cue::Struck(f.a.p + v3(0.0, f.a.h * 0.7, 0.0), much, twice));
                self.on_hit(f);
                hit = true;
            }
        }
        self.foes = foes;
        let t = self.look(aim, m.reach + 1.0);
        if t <= m.reach && (!hit || k != items::Kind::Sword) {
            let at = eye + aim * (t + m.bite * 0.35);
            let bite = m.bite * self.hero.bite().sqrt();
            self.smash(at, bite, m.force * self.hero.bite(), true);
            if let Some((id, _)) = self.bodies.cast(eye, aim, m.reach) {
                if let Some(b) = self.bodies.get(id) {
                    b.push(at, aim * (m.shove * 5.0).min(b.mass * 30.0));
                    b.thrown = true;
                }
            }
            if k == items::Kind::Maul {
                self.shake = self.shake.max(0.35);
            }
        }
    }

    /// What a weapon does besides.
    fn on_hit(&mut self, f: &mut Foe) {
        if self.rng.chance(self.hero.gift(Gift::Burning) / 100.0) {
            f.burning = f.burning.max(180);
        }
        if self.rng.chance(self.hero.gift(Gift::Chilling) / 100.0) {
            f.cold = f.cold.max(150);
        }
    }

    /// How far one can see in a direction, up to `far`.
    pub fn look(&self, d: V3, far: f32) -> f32 {
        let eye = self.eye();
        let w = self.world.cast(eye, d, far).unwrap_or(far);
        self.bodies.cast(eye, d, w).map_or(w, |b| b.1)
    }

    /// Hurts a foe and throws it about.
    pub fn hit_foe(&mut self, f: &mut Foe, much: f32, how: Hurt, push: V3) {
        let mut much = much;
        let boss = f.kind == foes::Kind::Guardian;
        if f.act == Act::Sleep {
            f.act = Act::Hunt;
            f.t = 0;
            // They are caught unawares.
            much *= if boss { 1.0 } else { 1.5 };
        }
        if f.act == Act::Dazed {
            much *= 1.5;
        }
        // Stone minds stone more than blades.
        if f.kind == foes::Kind::Golem {
            much *= match how {
                Hurt::Crush => 1.6,
                Hurt::Shot | Hurt::Fire => 0.6,
                _ => 0.85,
            };
        }
        f.hp -= much;
        f.squashed = how == Hurt::Crush;
        if how != Hurt::Fire {
            f.flash = 7;
            let light = 2.2 / f.a.r / if boss { 6.0 } else if f.elite { 1.6 } else { 1.0 };
            f.a.v += push * light;
            if push.len() * light > 16.0 && !boss && f.act != Act::Strike {
                f.act = Act::Dazed;
                f.t = foes::kit(f.kind).rest.saturating_sub(26);
            }
        }
        if matches!(how, Hurt::Blow | Hurt::Shot) {
            self.hero.hp = (self.hero.hp + much * self.hero.leech()).min(self.hero.most_hp());
        }
    }

    fn slay(&mut self, f: &Foe) {
        let k = foes::kit(f.kind);
        let at = f.a.mid();
        self.cues.push(Cue::Slain(at, f.kind, f.elite));
        if self.boss == Some(f.id) {
            return self.win(at);
        }
        self.hero.kills += 1;
        self.hero.crushed += f.squashed as u32;
        let mut xp = k.xp as f32 * (1.0 + 0.42 * self.n as f32) * if f.elite { 2.5 } else { 1.0 };
        if f.squashed {
            xp *= 1.25;
            self.cues.push(Cue::Say(at, "CRUSHED"));
        }
        self.gain(xp as u32);
        if f.kind == foes::Kind::Blob && !f.small && f.a.r > 1.0 {
            for s in [-1.0, 1.0] {
                self.spawn(foes::Kind::Blob, f.a.p + v3(s * 1.2, 0.5, 0.0), false, true);
                if let Some(b) = self.foes.last_mut() {
                    (b.small, b.most) = (true, b.most * 0.4);
                    b.hp = b.most;
                    (b.a.r, b.a.h, b.hurts) = (b.a.r * 0.65, b.a.h * 0.65, b.hurts * 0.6);
                    b.a.v = v3(s * 14.0, 12.0, 0.0);
                }
            }
            return;
        }
        let greed = 1.0 + self.hero.gift(Gift::Greed) / 100.0;
        if !f.small && self.rng.chance(0.75) {
            let c = (self.rng.between(2.0, 6.0) * (1.0 + 0.4 * self.n as f32) * greed) as u32;
            self.leave(at, Loot::Coin(c.max(1)));
        }
        let r = self.rng.f();
        if r < 0.15 {
            self.leave(at, Loot::Heart(12.0 + 4.0 * self.n as f32));
        } else if r < 0.27 {
            self.leave(at, Loot::Breath(16.0));
        } else if r < 0.31 {
            self.leave(at, Loot::Flask);
        }
        if self.rng.chance(if f.elite { 1.0 } else { 0.055 }) {
            let i = Item::find(&mut self.rng, self.n, if f.elite { 0.12 } else { 0.0 }, None);
            self.leave(at, Loot::Gear(i));
        }
    }

    pub fn gain(&mut self, xp: u32) {
        self.hero.xp += xp;
        while self.hero.xp >= self.hero.next_level() {
            self.hero.xp -= self.hero.next_level();
            let (hp, br) = (self.hero.most_hp(), self.hero.most_breath());
            self.hero.level += 1;
            self.hero.hp += self.hero.most_hp() - hp;
            self.hero.breath += self.hero.most_breath() - br;
            self.owed += 1;
            self.cues.push(Cue::Level(self.hero.level));
        }
    }

    pub fn leave(&mut self, at: V3, what: Loot) {
        let v = v3(self.rng.between(-7.0, 7.0), self.rng.between(10.0, 16.0), self.rng.between(-7.0, 7.0));
        self.drops.push(Drop { p: at, v, what, age: 0 });
    }

    fn win(&mut self, at: V3) {
        self.won = true;
        self.boss = None;
        self.shots.clear();
        self.rings.clear();
        self.falls.clear();
        // The rest have had enough.
        self.foes.retain(|f| f.act == Act::Sleep);
        self.gain(60 + 50 * self.n as u32);
        for _ in 0..5 {
            let c = self.rng.int(6, 14) as u32 * (1 + self.n as u32 / 2);
            self.leave(at, Loot::Coin(c));
        }
        let kind = [None, Some(items::Kind::Armour), Some(self.hero.weapon())][self.rng.int(0, 3) as usize];
        let i = Item::find(&mut self.rng, self.n, 0.4, kind);
        self.leave(at, Loot::Gear(i));
        self.leave(at, Loot::Flask);
        self.cues.push(Cue::Won(self.n));
        if self.hero.songs < SONGS.len() && self.n + 3 > self.hero.songs {
            self.hero.songs += 1;
            self.cues.push(Cue::Learned(SONGS[self.hero.songs - 1]));
        }
    }

    // ----------------------------------------------------------------- songs

    fn sing(&mut self) {
        let s = SONGS[self.song.min(self.hero.songs - 1)];
        if self.hero.breath < s.cost() {
            self.sung = 12;
            self.cues.push(Cue::NoBreath);
            return;
        }
        let (eye, aim) = (self.eye(), self.aim());
        let power = self.hero.song_power();
        let at = eye + aim * self.look(aim, VOICE);
        let from = eye + aim * 1.6 - v3(0.0, 0.6, 0.0);
        let done = match s {
            Song::Shove => {
                self.shove(eye, aim, 24.0, 0.55, 15.0 * power, 52.0);
                true
            }
            Song::Grip => self.grip(eye, aim),
            Song::Ember => {
                self.shoot(from, (at - from).unit() * 62.0, ShotKind::Ember, 28.0 * power, true);
                true
            }
            Song::Frost => {
                self.shoot(from, (at - from).unit() * 72.0, ShotKind::Frost, 20.0 * power, true);
                true
            }
            Song::Mend => {
                self.mending += self.hero.most_hp() * 0.3 + 10.0 * power;
                true
            }
            Song::Rampart => self.rampart(at),
            Song::Downfall => self.downfall(at),
            Song::Octave => {
                let p = self.me.mid();
                for k in 0..8 {
                    let a = k as f32 * 0.785;
                    self.cues.push(Cue::Blast(p + v3(a.cos(), 0.2, a.sin()) * 9.0, 5.0));
                }
                self.shove(eye, V3::ZERO, 34.0, -2.0, 95.0 * power, 60.0);
                let d = v3(aim.x, 0.0, aim.z).unit();
                self.smash(p + d * 11.0, 7.0, 3.6, true);
                self.shake = 1.5;
                true
            }
        };
        if done {
            self.hero.breath -= s.cost();
            self.sung = s.rest();
            self.cues.push(Cue::Sang(s, at));
            self.noise = Some((eye, 34.0));
        }
    }

    /// A push from `from`, on all in the direction `aim` (all around if none).
    fn shove(&mut self, from: V3, aim: V3, far: f32, wide: f32, much: f32, force: f32) {
        let mut foes = std::mem::take(&mut self.foes);
        for f in &mut foes {
            let to = f.a.mid() - from;
            let d = to.len();
            if d < far + f.a.r && (to.unit().dot(aim) > wide || d < 4.0) && self.world.sees(from, f.a.mid()) {
                let k = 1.0 - 0.5 * d / far;
                self.hit_foe(f, much * k, Hurt::Song, (to.flat().unit() + v3(0.0, 0.45, 0.0)) * (force * k));
                self.cues.push(Cue::Struck(f.a.mid(), much * k, false));
            }
        }
        self.foes = foes;
        for b in &mut self.bodies.list {
            let to = b.pos - from;
            let d = to.len();
            if d < far + b.radius && to.unit().dot(aim) > wide {
                let k = (1.0 - 0.5 * d / far).max(0.2);
                let speed = (force * 1.1 * (90.0 / b.mass).min(1.0).sqrt()) * k;
                b.push(b.pos + v3(0.0, 0.6, 0.0), (to.unit() + v3(0.0, 0.25, 0.0)) * (speed * b.mass));
                b.thrown = true;
            }
        }
        for s in &mut self.shots {
            if !s.mine && (s.p - from).len() < far && (s.p - from).unit().dot(aim) > wide {
                s.v = (s.p - from).unit() * s.v.len();
                s.mine = true;
            }
        }
        // Loose stuff goes flying.
        if aim != V3::ZERO {
            for k in 1..4 {
                self.smash(from + aim * (k as f32 * 4.0) , 2.6, 0.45, true);
            }
        }
    }

    fn grip(&mut self, eye: V3, aim: V3) -> bool {
        let far = 30.0;
        let wall = self.world.cast(eye, aim, far);
        if let Some((id, t)) = self.bodies.cast(eye, aim, wall.unwrap_or(far)) {
            if let Some(b) = self.bodies.get(id) {
                if b.mass < 900.0 {
                    b.gripped = true;
                    b.asleep = false;
                    self.held = Some(id);
                    self.cues.push(Cue::Say(eye + aim * t, "GOT IT"));
                    return true;
                }
            }
        }
        let Some(t) = wall else { return false };
        let at = eye + aim * (t + 1.4);
        let force = 2.9 * self.hero.bite();
        let piece: Vec<(usize, u8)> = World::ball(at, 3.1).into_iter().map(|i| (i, self.world.mat[i])).filter(|&(i, m)| {
            solid(m) && m != BEDROCK && of(m).hard <= force && World::within(i)
        }).collect();
        if piece.len() < 6 {
            self.cues.push(Cue::Say(at, "TOO HARD"));
            return false;
        }
        for &(i, _) in &piece {
            self.world.set(i, AIR);
        }
        self.bodies.stir(at, 4.0);
        let m = piece[0].1;
        let mut b = Body::from_world(&piece);
        b.gripped = true;
        self.held = Some(self.bodies.add(b));
        self.hero.broken += piece.len() as u32;
        self.cues.push(Cue::Broke(at, m, piece.len() as u32));
        true
    }

    /// Keeps what is held in front of the player.
    fn carry(&mut self, id: u32) {
        let (eye, aim) = (self.eye(), self.aim());
        let Some(b) = self.bodies.get(id) else {
            self.held = None;
            return;
        };
        let at = eye + aim * (b.radius + 5.0) + v3(0.0, 0.5, 0.0);
        let to = at - b.pos;
        b.vel = (to * 9.0).at_most(70.0);
        b.spin = b.spin * 0.9;
        b.asleep = false;
        b.gripped = true;
        if to.len() > 40.0 {
            self.let_go();
        }
    }

    fn let_go(&mut self) {
        if let Some(b) = self.held.take().and_then(|id| self.bodies.get(id)) {
            b.gripped = false;
        }
    }

    fn throw(&mut self, id: u32) {
        let (eye, aim) = (self.eye(), self.aim());
        let at = eye + aim * self.look_past(aim, id);
        let mass = self.bodies.get(id).map_or(1.0, |b| b.mass);
        let speed = 74.0 * (160.0 / mass).min(1.0).powf(0.3);
        let spin = self.rng.ball() * 5.0;
        self.let_go();
        if let Some(b) = self.bodies.get(id) {
            b.vel = (at - b.pos).unit() * speed + v3(0.0, 3.0, 0.0);
            b.spin = spin;
            b.thrown = true;
            b.spent = 0;
        }
        self.sung = 14;
        self.cues.push(Cue::Sang(Song::Shove, at));
    }

    fn look_past(&self, d: V3, _held: u32) -> f32 {
        self.world.cast(self.eye(), d, 80.0).unwrap_or(80.0).max(12.0)
    }

    fn rampart(&mut self, at: V3) -> bool {
        let top = Ground::look_down(&self.world, at);
        let Some(y) = top else { return false };
        let (n, s) = (V3::looking(self.yaw, 0.0), V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0));
        let mid = v3(at.x, y, at.z);
        let m = if self.theme().wall == ICE { ICE } else { STONE };
        let mut any = 0;
        for i in World::ball(mid + v3(0.0, 4.0, 0.0), 10.0) {
            let d = middle(i) - mid;
            let tall = 9.0 - (d.dot(s) * 0.16).powi(2) * 4.0;
            if d.dot(n).abs() < 1.5 && d.dot(s).abs() < 8.0 && d.y < tall && d.y > -2.0 && !solid(self.world.mat[i]) {
                let p = middle(i);
                let me = (p - self.me.p).flat().len() < 2.6 && p.y < self.me.p.y + 8.0;
                if !me {
                    self.world.set(i, m);
                    any += 1;
                }
            }
        }
        // Whoever stood there goes up with it.
        let mut foes = std::mem::take(&mut self.foes);
        for f in &mut foes {
            let d = f.a.p - mid;
            if d.dot(n).abs() < 2.0 + f.a.r && d.dot(s).abs() < 9.0 && d.y.abs() < 8.0 {
                f.a.p.y += 6.0;
                self.hit_foe(f, 14.0 * self.hero.song_power(), Hurt::Crush, v3(0.0, 24.0, 0.0));
            }
        }
        self.foes = foes;
        any > 0
    }

    /// Cuts a piece of the roof loose over a place.
    fn downfall(&mut self, at: V3) -> bool {
        let base = v3(at.x, at.y.max(GROUND_F) + 2.0, at.z) - self.aim().flat() * 0.8;
        let Some(up) = self.world.cast(base, V3::UP, 40.0) else { return false };
        let roof = base + v3(0.0, up, 0.0);
        if up < 5.0 {
            return false;
        }
        let r = 4.6;
        let piece: Vec<(usize, u8)> = World::ball(roof + v3(0.0, 1.2, 0.0), r).into_iter().map(|i| (i, self.world.mat[i])).filter(|&(_, m)| solid(m) && m != BEDROCK).collect();
        // A roof that can't be broken still has something to give.
        let piece = if piece.len() >= 12 { piece } else {
            let m = self.theme().wall;
            World::ball(roof - v3(0.0, 4.5, 0.0), 3.6).into_iter().filter(|&i| thin(self.world.mat[i])).map(|i| (i, m)).collect()
        };
        if piece.len() < 6 {
            return false;
        }
        for &(i, _) in &piece {
            self.world.set(i, AIR);
        }
        let m = piece[0].1;
        let mut b = Body::from_world(&piece);
        b.vel = v3(0.0, -26.0, 0.0);
        b.thrown = true;
        self.bodies.add(b);
        self.hero.broken += piece.len() as u32;
        self.cues.push(Cue::Broke(roof, m, 20));
        true
    }

    // ------------------------------------------------------------- the world

    /// Breaks what is there, and whatever bodies are.
    pub fn smash(&mut self, p: V3, r: f32, force: f32, mine: bool) {
        let gone = self.world.carve(p, r, force);
        if !gone.is_empty() {
            self.bodies.stir(p, r);
            let mut n = [0u32; KINDS];
            gone.iter().for_each(|g| n[g.0 as usize] += 1);
            for m in 1..KINDS {
                if n[m] > 0 {
                    let at = gone.iter().find(|g| g.0 == m as u8).map_or(p, |g| middle(g.1));
                    self.cues.push(Cue::Broke(at, m as u8, n[m]));
                }
            }
            if n[ORE as usize] > 0 {
                let c = (n[ORE as usize] as f32 * (1.0 + 0.3 * self.n as f32)).ceil() as u32;
                self.leave(p, Loot::Coin(c));
            }
            if mine {
                self.hero.broken += gone.len() as u32;
            }
        }
        let near: Vec<u32> = self.bodies.list.iter().filter(|b| !b.gripped && (b.pos - p).len() < b.radius + r).map(|b| b.id).collect();
        for id in near {
            let off = self.bodies.cut(id, p, r, force);
            if let Some(&(m, at)) = off.first() {
                self.cues.push(Cue::Broke(at, m, off.len() as u32));
                for &(m, at) in &off {
                    if m == KEG {
                        self.world.stirs.push(Stir::Blast(at));
                    }
                }
            }
        }
    }

    pub fn blast(&mut self, p: V3, r: f32, force: f32, hurts: f32, mine: bool) {
        self.cues.push(Cue::Blast(p, r));
        self.noise = Some((p, 60.0));
        self.shake = self.shake.max((1.6 - (p - self.me.p).len() * 0.02).clamp(0.0, 1.4));
        self.smash(p, r, force, mine);
        for _ in 0..(r * 2.0) as i32 {
            let q = p + self.rng.ball() * (r * 0.9);
            if let Some(i) = self.world.cell_of(q) {
                if self.world.mat[i] == AIR {
                    self.world.set(i, FIRE);
                }
            }
        }
        let far = r * 2.0;
        let fade = |d: f32| (1.15 - d / far).clamp(0.0, 1.0);
        let mut foes = std::mem::take(&mut self.foes);
        for f in &mut foes {
            let to = f.a.mid() - p;
            let k = fade(to.len() - f.a.r);
            if k > 0.0 {
                self.hit_foe(f, hurts * k * if mine { 1.0 } else { 1.4 }, Hurt::Crush, (to.unit() + v3(0.0, 0.5, 0.0)) * (40.0 * k));
                self.cues.push(Cue::Struck(f.a.mid(), hurts * k, false));
            }
        }
        self.foes = foes;
        let to = self.me.mid() - p;
        let k = fade(to.len());
        if k > 0.0 {
            // One's own work is easier to brace for.
            if self.hurt(hurts * k * if mine { 0.35 } else { 0.8 }, None, Hurt::Crush) {
                self.me.v += (to.unit() + v3(0.0, 0.4, 0.0)) * (24.0 * k);
            }
        }
        for b in &mut self.bodies.list {
            let to = b.pos - p;
            let k = (1.2 - (to.len() - b.radius * 0.5).max(0.0) / far).clamp(0.0, 1.0);
            if k > 0.0 {
                let speed = 46.0 * k * (110.0 / b.mass).min(1.0).sqrt();
                b.push(b.pos - to.unit() * (b.radius * 0.4), (to.unit() + v3(0.0, 0.5, 0.0)) * (speed * b.mass * 0.7));
                b.thrown |= mine;
            }
        }
    }

    /// Acts on what the cells did by themselves.
    fn happen(&mut self) {
        let mut stirs = std::mem::take(&mut self.world.stirs);
        let mut blasts: Vec<V3> = Vec::new();
        for s in stirs.drain(..) {
            match s {
                // A keg is several cells, and goes off once.
                Stir::Blast(p) => {
                    if blasts.iter().all(|b| (*b - p).len() > 5.0) && blasts.len() < 3 {
                        blasts.push(p);
                    }
                }
                Stir::Sizzle(p) => self.cues.push(Cue::Sizzle(p)),
                Stir::Catch(p) => self.cues.push(Cue::Catch(p)),
            }
        }
        for p in blasts {
            // The rest of the keg goes with it.
            for i in World::ball(p, 4.5) {
                if self.world.mat[i] == KEG {
                    self.world.set(i, FIRE);
                }
            }
            self.blast(p, 6.0, 2.6, 34.0 + 13.0 * self.n as f32, true);
        }
    }

    /// Whatever nothing holds up any more comes down.
    fn collapse(&mut self) {
        for piece in self.world.fallen(MOST) {
            if piece.len() < 4 {
                for &(i, m) in &piece {
                    self.cues.push(Cue::Broke(middle(i), m, 1));
                    let c = of(m).crumbs;
                    if c != AIR {
                        self.world.set(i, c);
                    }
                }
                continue;
            }
            let mut b = Body::from_world(&piece);
            b.thrown = true;
            self.cues.push(Cue::Knock(b.pos, b.mostly(), 0.5));
            self.bodies.add(b);
        }
    }

    /// What bodies do to whatever they come down on.
    fn land(&mut self) {
        let hits = std::mem::take(&mut self.bodies.impacts);
        for h in &hits {
            self.cues.push(Cue::Knock(h.at, h.mat, (h.speed / 40.0).min(1.0) * (h.mass / 80.0).min(1.0).sqrt()));
            let Some(b) = self.bodies.get(h.body) else { continue };
            if b.gripped {
                continue;
            }
            let hard = h.speed * h.mass.sqrt();
            if h.speed > 17.0 && hard > 120.0 {
                let r = (hard / 170.0).clamp(1.2, 3.4);
                let brittle = of(h.mat).brittle;
                self.shake = self.shake.max((hard / 700.0).min(0.9) * (1.0 - (h.at - self.me.p).len() / 60.0).max(0.0));
                self.smash(h.at, if brittle { r } else { r * 0.7 }, if brittle { 2.0 } else { 1.3 }, false);
            }
        }
        self.bodies.impacts = hits;

        let mut foes = std::mem::take(&mut self.foes);
        for k in 0..self.bodies.list.len() {
            let b = &self.bodies.list[k];
            if b.asleep || b.spent > 0 || b.vel.len() < 11.0 || b.gripped {
                continue;
            }
            let (thrown, vel, mass) = (b.thrown, b.vel, b.mass);
            let much = |v: V3| ((vel - v).len() * mass.sqrt() * 0.16).min(150.0);
            let mut done = false;
            for f in &mut foes {
                if f.kind == foes::Kind::Guardian && !thrown || !Run::struck(&self.bodies.list[k], &f.a) {
                    continue;
                }
                let m = much(f.a.v) * if thrown { self.hero.crush() } else { 1.0 };
                self.hit_foe(f, m, Hurt::Crush, vel * 0.55);
                self.cues.push(Cue::Struck(f.a.mid(), m, m > 40.0));
                done = true;
            }
            // What one threw oneself leaves the hand first.
            let mine = thrown && self.bodies.list[k].age < 20;
            if !mine && Run::struck(&self.bodies.list[k], &self.me) {
                let m = (much(self.me.v) * 0.42).min(self.hero.most_hp() * 0.45);
                if self.hurt(m, None, Hurt::Crush) {
                    self.me.v += vel * 0.3;
                }
                done = true;
            }
            if done {
                let b = &mut self.bodies.list[k];
                b.vel = b.vel * 0.7;
                b.spent = 16;
            }
        }
        self.foes = foes;
    }

    /// Whether a body touches somebody.
    fn struck(b: &Body, a: &Actor) -> bool {
        if (b.pos - a.mid()).len() > b.radius + a.h * 0.5 + a.r {
            return false;
        }
        (0..4).any(|k| {
            let at = a.p + v3(0.0, a.h * (k as f32 * 0.3 + 0.08), 0.0);
            // The point of the post that is nearest to the body.
            let d = b.pos - at;
            b.at(at + d.at_most(a.r + 0.9)) != AIR || b.at(at) != AIR
        })
    }

    pub fn shoot(&mut self, p: V3, v: V3, kind: ShotKind, hurts: f32, mine: bool) {
        self.cues.push(Cue::Shoot(p, kind));
        self.shots.push(Shot { p, v, kind, hurts, mine, life: 220 });
    }

    fn fly(&mut self) {
        let mut shots = std::mem::take(&mut self.shots);
        shots.retain_mut(|s| self.fly_one(s));
        // Some may have been let off meanwhile.
        shots.append(&mut self.shots);
        self.shots = shots;
    }

    fn fly_one(&mut self, s: &mut Shot) -> bool {
        s.life -= 1;
        if s.life == 0 {
            return false;
        }
        match s.kind {
            ShotKind::Arrow => s.v.y -= 20.0 * DT,
            ShotKind::Seeker => {
                let speed = s.v.len();
                let to = if s.mine { s.v } else { self.me.mid() - s.p };
                s.v = s.v.mix(to.unit() * speed, 0.035).unit() * (speed + 0.12);
            }
            _ => {}
        }
        let step = s.v * DT;
        let n = (step.len() / 0.7).ceil().max(1.0);
        for _ in 0..n as i32 {
            s.p += step * (1.0 / n);
            if s.mine {
                if let Some(k) = self.foes.iter().position(|f| {
                    let y = s.p.y.clamp(f.a.p.y, f.a.p.y + f.a.h);
                    (s.p - v3(f.a.p.x, y, f.a.p.z)).len() < f.a.r + 0.7
                }) {
                    let mut f = self.foes.swap_remove(k);
                    let (much, twice) = self.crit(s.hurts);
                    let push = make(self.hero.weapon()).shove;
                    self.hit_foe(&mut f, much, Hurt::Shot, s.v.unit() * push);
                    self.cues.push(Cue::Struck(s.p, much, twice));
                    self.on_hit(&mut f);
                    self.foes.push(f);
                    self.burst(s);
                    return false;
                }
            } else if self.phase == Phase::Play {
                let y = s.p.y.clamp(self.me.p.y, self.me.p.y + self.me.h);
                if (s.p - v3(self.me.p.x, y, self.me.p.z)).len() < self.me.r + 0.3 {
                    if self.dodge > 0 {
                        continue;
                    }
                    self.hurt(s.hurts, Some(s.p - s.v), Hurt::Shot);
                    self.burst(s);
                    return false;
                }
            }
            if self.world.firm_at(s.p) || self.bodies.over(s.p).is_some_and(|b| !b.gripped) {
                self.burst(s);
                return false;
            }
            // A burning arrow is what an arrow through a flame is.
            if s.kind == ShotKind::Arrow && self.world.at(s.p) == FIRE {
                s.kind = ShotKind::Ember;
                s.hurts *= 1.3;
            }
            if s.kind == ShotKind::Ember && matches!(self.world.at(s.p), GAS | OIL) {
                self.burst(s);
                return false;
            }
        }
        true
    }

    /// Where a shot ends.
    fn burst(&mut self, s: &Shot) {
        match s.kind {
            ShotKind::Ember => self.blast(s.p - s.v.unit(), 4.0, 1.4, s.hurts, s.mine),
            ShotKind::Frost => {
                for i in World::ball(s.p, 6.0) {
                    match self.world.mat[i] {
                        WATER => self.world.set(i, ICE),
                        LAVA => self.world.set(i, OBSIDIAN),
                        FIRE => self.world.set(i, AIR),
                        _ => {}
                    }
                }
                for f in self.foes.iter_mut().filter(|f| (f.a.mid() - s.p).len() < 9.0 + f.a.r) {
                    f.cold = f.cold.max(if f.kind == foes::Kind::Guardian { 90 } else { 240 });
                    f.burning = 0;
                }
                self.cues.push(Cue::Broke(s.p, ICE, 14));
            }
            _ => {
                let m = make(self.hero.weapon());
                let (r, force) = if s.mine { (m.bite, m.force * self.hero.bite()) } else { (1.0, 0.8) };
                self.smash(s.p + s.v.unit() * 0.5, r, force, s.mine);
                if let Some(id) = self.bodies.over(s.p).map(|b| b.id) {
                    if let Some(b) = self.bodies.get(id) {
                        b.push(s.p, s.v.unit() * 60.0);
                        b.thrown |= s.mine;
                    }
                }
            }
        }
    }

    fn waves(&mut self) {
        let mut rings = std::mem::take(&mut self.rings);
        rings.retain_mut(|r| {
            r.r += 0.62;
            let d = (self.me.p - r.at).flat().len();
            if (d - r.r).abs() < 1.3 && self.me.p.y < r.at.y + 2.4 && self.hurt(r.hurts, Some(r.at), Hurt::Blow) {
                self.me.v.y = 14.0;
                self.me.ground = false;
            }
            r.r < r.far
        });
        self.rings = rings;
        let mut falls = std::mem::take(&mut self.falls);
        falls.retain_mut(|(t, p)| {
            *t -= 1;
            if *t > 0 {
                return true;
            }
            let m = if self.theme().wall == ICE { ICE } else { CRYSTAL };
            let top = *p + v3(0.0, 22.0, 0.0);
            let len = 9.0;
            let piece: Vec<(usize, u8)> = World::ball(top, 6.0).into_iter().filter(|&i| {
                let d = middle(i) - top;
                thin(self.world.mat[i]) && d.flat().len() < (d.y + len * 0.5) / len * 2.4
            }).map(|i| (i, m)).collect();
            if piece.len() >= 4 {
                let mut b = Body::from_world(&piece);
                b.vel = v3(0.0, -40.0, 0.0);
                self.bodies.add(b);
            }
            false
        });
        self.falls = falls;
    }

    // --------------------------------------------------- things to be found

    fn gather(&mut self) {
        let mut drops = std::mem::take(&mut self.drops);
        drops.retain_mut(|d| {
            d.age += 1;
            let to = self.me.mid() - d.p;
            let gear = matches!(d.what, Loot::Gear(_));
            let full = d.what == Loot::Flask && self.hero.flasks >= MOST_FLASKS;
            if !gear && !full && d.age > 24 && to.len() < 13.0 && self.phase == Phase::Play {
                d.v = to.unit() * 46.0;
                d.p += d.v * DT;
            } else {
                d.v.y -= 40.0 * DT;
                let next = d.p + d.v * DT;
                if self.world.firm_at(next) {
                    d.v = v3(d.v.x * 0.5, if d.v.y < -4.0 { d.v.y * -0.35 } else { 0.0 }, d.v.z * 0.5);
                    if self.world.firm_at(d.p) {
                        d.p.y += 0.3;
                    }
                } else {
                    d.p = next;
                }
            }
            if gear || full || to.len() > 2.6 + self.me.r || d.age < 12 {
                return true;
            }
            self.get(d.what.clone());
            false
        });
        drops.append(&mut self.drops);
        self.drops = drops;
    }

    fn get(&mut self, l: Loot) {
        match &l {
            Loot::Coin(n) => self.hero.coins += n,
            Loot::Heart(n) => self.hero.hp = (self.hero.hp + n).min(self.hero.most_hp()),
            Loot::Breath(n) => self.hero.breath = (self.hero.breath + n).min(self.hero.most_breath()),
            Loot::Flask => self.hero.flasks = (self.hero.flasks + 1).min(MOST_FLASKS),
            Loot::Gear(i) => {
                if let Some(old) = self.hero.wear(i.clone()) {
                    let at = self.me.mid() + V3::looking(self.yaw, 0.0) * 3.0;
                    self.drops.push(Drop { p: at, v: v3(0.0, 8.0, 0.0), what: Loot::Gear(old), age: 0 });
                }
            }
        }
        self.cues.push(Cue::Got(l));
    }

    /// What lies in front of the player to be picked up.
    pub fn faced(&self) -> Option<usize> {
        let eye = self.eye();
        let aim = self.aim();
        let near = |p: V3| (p - self.me.p).len();
        (0..self.drops.len())
            .filter(|&k| matches!(self.drops[k].what, Loot::Gear(_)) && self.drops[k].age > 20 && near(self.drops[k].p) < HANDS)
            .max_by(|&a, &b| {
                let s = |k: usize| (self.drops[k].p - eye).unit().dot(aim);
                s(a).total_cmp(&s(b))
            })
    }

    /// Whatever stands within reach and has not been used.
    pub fn beside(&self) -> Option<usize> {
        (0..self.things.len()).find(|&k| {
            let (t, p, used) = self.things[k];
            !used && (p - self.me.p).len() < HANDS && (t != Thing::Stairs || self.won)
        })
    }

    fn touch(&mut self, i: &Input) {
        // The guardian wakes when its hall is entered.
        if self.boss.is_none() && !self.won && self.chimes_left() == 0 {
            let hall = self.rooms.last().cloned();
            if hall.is_some_and(|h| h.holds(self.me.p) && self.me.p.z < h.z + h.d - 5.0) {
                self.spawn(foes::Kind::Guardian, self.guardian_at, false, true);
                self.boss = self.foes.last().map(|f| f.id);
                self.cues.push(Cue::Roar(self.guardian_at, Move::Slam));
            }
        }
        // A chime rings when one walks up to it or hits it.
        for k in 0..self.things.len() {
            let (Thing::Chime(n), p, false) = self.things[k] else { continue };
            let struck = self.swing == 6 && (p - self.me.p).flat().len() < 12.0;
            if struck || (p - self.me.p).flat().len() < 4.5 && (p.y - self.me.p.y).abs() < 9.0 {
                self.things[k].2 = true;
                self.cues.push(Cue::Chime(n, p));
                self.gain(10 + 6 * self.n as u32);
                self.leave(p + v3(0.0, 4.0, 0.0), Loot::Breath(25.0));
                self.noise = Some((p, 50.0));
                if self.chimes_left() == 0 {
                    self.cues.push(Cue::Gate);
                    for i in std::mem::take(&mut self.gate) {
                        self.world.mat[i] = STONE;
                        self.world.set(i, AIR);
                    }
                    self.world.loose.clear();
                }
            }
        }
        let gear = self.faced();
        if let (Some(k), true) = (gear, i.act || i.scrap) {
            let d = self.drops.swap_remove(k);
            if i.act {
                self.get(d.what);
            } else if let Loot::Gear(it) = d.what {
                self.get(Loot::Coin(it.price() / 4));
            }
            return;
        }
        let Some(k) = self.beside() else { return };
        let (t, p, _) = self.things[k];
        match t {
            Thing::Shop if (1..=self.shop.len()).contains(&i.choose) => {
                let (what, price) = self.shop[i.choose - 1].clone();
                if self.hero.coins < price || what == Loot::Flask && self.hero.flasks >= MOST_FLASKS {
                    self.cues.push(Cue::Poor);
                    return;
                }
                self.hero.coins -= price;
                self.cues.push(Cue::Bought);
                self.get(what.clone());
                if what == Loot::Flask {
                    self.shop[i.choose - 1].1 += 8;
                } else {
                    self.shop.remove(i.choose - 1);
                }
            }
            _ if !i.act => {}
            Thing::Chest | Thing::Coffer => {
                self.things[k].2 = true;
                self.cues.push(Cue::Opened(p));
                let good = t == Thing::Coffer;
                let c = self.rng.int(5, 12) as u32 * (2 + self.n as u32) / 2;
                self.leave(p + v3(0.0, 3.0, 0.0), Loot::Coin(c));
                if good || self.rng.chance(0.6) {
                    let kind = if self.rng.chance(0.35) { Some(self.hero.weapon()) } else { None };
                    let it = Item::find(&mut self.rng, self.n, if good { 0.4 } else { 0.08 }, kind);
                    self.leave(p + v3(0.0, 3.0, 0.0), Loot::Gear(it));
                }
                if self.rng.chance(0.45) {
                    self.leave(p + v3(0.0, 3.0, 0.0), Loot::Flask);
                }
            }
            Thing::Shrine => {
                self.things[k].2 = true;
                self.hero.rest();
                self.owed += 1;
                self.cues.push(Cue::Prayed);
            }
            Thing::Stairs => {
                self.phase = if self.n + 1 >= FLOORS { Phase::Done } else { Phase::Down(0) };
            }
            _ => {}
        }
    }
}

impl Ground {
    /// The top of the ground at or below a place.
    pub fn look_down(w: &World, p: V3) -> Option<f32> {
        let mut y = p.y + 0.5;
        // Out of the wall that was looked at.
        for _ in 0..12 {
            if w.firm_at(v3(p.x, y, p.z)) {
                y += 0.5;
            }
        }
        while y > 3.0 {
            if w.firm_at(v3(p.x, y, p.z)) {
                return Some(y);
            }
            y -= 0.5;
        }
        None
    }
}
