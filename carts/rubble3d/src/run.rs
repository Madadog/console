//! A run: the player, who else is there, and the rules between them.

use crate::actor::*;
use crate::arms::*;
use crate::atlas::strength;
use crate::realm::Came;
use crate::sky::Weather;
use crate::bodies::*;
use crate::cells::*;
use crate::figure::{self, Figure};
use crate::foes::{Kind, *};
use crate::gen::*;
use crate::machines::Machine;
use crate::relics::Wonders;
use crate::trial::Trial;
use crate::maths::*;
use crate::nav::Nav;
use crate::player::*;
use crate::shots::*;
use crate::site::*;
use crate::stalls::*;
use crate::stuff::*;
use crate::tricks::*;

/// What somebody wants the player to do.
#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub ahead: f32,
    pub side: f32,
    pub yaw: f32,
    pub pitch: f32,
    pub jump: bool,
    pub dodge: bool,
    pub strike: bool,
    pub special: bool,
    /// Uses the tool in hand, or takes the next one out.
    pub tool: bool,
    pub swap: bool,
    pub take: bool,
    /// Walks away from the cards.
    pub leave: bool,
    /// Which of the cards on the table.
    pub pick: Option<usize>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Phase {
    Play,
    Dead(u32),
    /// Fell through to the next layer, and nothing more happens here.
    Down,
    /// Over the border to the land on that side, 1 for the east.
    Over(i32),
    /// The Hollow King is dead: one may leave.
    Won(u32),
}

/// What happened, for whoever draws it and makes the noise.
#[derive(Clone, Copy, Debug)]
pub enum Cue {
    Stir(Stir),
    Swing(Class),
    Shoot(V3, Shell),
    /// Somebody was hit: where, how hard, and whether twice as hard.
    Hit(V3, f32, bool),
    /// A blow met a shield or a wall that is too hard.
    Clang(V3),
    Hurt(f32),
    Slain(V3, Kind),
    Jump,
    Land(f32),
    Dash,
    Step,
    Level,
    Got(&'static str),
    Heal(f32),
    Chest(V3),
    Wake(V3, Kind),
    Wind(V3, Kind),
    Roar(V3, Kind),
    Slam(V3),
    Fizz(V3),
    Drink,
    Died,
    Unsealed,
    /// A special does more now, and what.
    Tier(&'static str),
    /// A spark from one place to another, a burst of some size and colour, a
    /// cut out of nowhere, and the ghost of a blow.
    Arc(V3, V3),
    Burst(V3, f32, u32),
    Slash(V3),
    Ghost(V3, V3),
    /// A block is torn out.
    Tear(V3),
    Swap,
    Coin,
    Not,
    /// A machine is about to go off.
    Hiss(V3),
    /// Lightning struck here.
    Bolt(V3),
    /// Somebody in the village speaks, or hammers at something.
    Talk(usize, V3),
    Hammer(V3),
    /// A job is paid for.
    Paid,
    /// A hand on the waystone.
    Stone,
    /// Something there is to say about a place.
    Say(&'static str),
}

/// What is about to happen somewhere.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Portent {
    /// A lump of the ceiling comes down.
    Fall,
    /// The ground jumps.
    Jolt,
    /// A block of iron comes down.
    Press,
    /// It goes off.
    Burst,
    /// Only shows where.
    Mark,
    /// Lightning.
    Bolt,
}

/// A place where something happens soon.
pub struct Omen {
    pub p: V3,
    pub t: u32,
    pub what: Portent,
}

pub struct Run {
    pub site: Site,
    pub layer: Layer,
    pub depth: u32,
    /// How strong whoever lives here is, as a layer's number.
    pub strong: u32,
    pub seed: u32,
    pub hero: Hero,
    pub me: Actor,
    pub yaw: f32,
    pub pitch: f32,
    /// Seen from one's own eyes, and not from behind.
    pub first: bool,
    /// How far the eye lags behind steps, and how far it is from the head.
    pub lag: f32,
    pub zoom: f32,
    pub arm: Arm,
    pub foes: Vec<Foe>,
    /// Those who joined while the others had their turn.
    pub fresh: Vec<Foe>,
    pub shots: Vec<Shot>,
    pub drops: Vec<Drop>,
    pub stalls: Vec<Stall>,
    pub tricks: Tricks,
    pub omens: Vec<Omen>,
    pub machines: Vec<Machine>,
    pub wonders: Wonders,
    pub trial: Option<Trial>,
    /// Whether what is out of the ordinary here has been said.
    pub told: bool,
    /// Where the tide came up last: the middle, and its floor.
    pub(crate) tide: Option<Cell>,
    pub chests: Vec<(V3, bool)>,
    pub drunk: bool,
    /// Its waystone is awake, and the draught there is drunk.
    pub lit: bool,
    pub draught: bool,
    /// The number of the first who wasn't here from the start.
    pub(crate) first_id: u32,
    /// The weather, up there.
    pub air: Weather,
    pub cards: Option<Pick>,
    /// The boons that are owed, once they were looked at.
    pub owed: Option<[Option<Card>; 3]>,
    pub phase: Phase,
    pub nav: Nav,
    pub tick: u32,
    pub cues: Vec<Cue>,
    pub shake: f32,
    /// Who did it.
    pub why: &'static str,
    pub rng: Rng,
    pub next_id: u32,
    /// How many are about to strike.
    pub winding: u32,
    /// Ticks for which the world holds its breath after a good hit.
    pub pause: u32,
    pub sealed: bool,
    /// How much of a blow gets through to the worm by way of a piece of it.
    pub(crate) through: Option<f32>,
    /// Where the worm's head has been, and how fast.
    pub trail: std::collections::VecDeque<(V3, V3)>,
    /// Whoever is hurt and could be healed, and who heals: where, not whom, and
    /// what share.
    pub(crate) hurting: Vec<(V3, u32)>,
    pub(crate) mends: Vec<(V3, u32, f32)>,
    /// How many were raised or hatched by somebody.
    pub(crate) places_raised: usize,
    pub(crate) places_brood: usize,
    /// Where game is, whoever hunts it, and the wolves that are awake; who was
    /// eaten this tick, and who died of something else than a blow.
    pub(crate) game: Vec<(V3, u32)>,
    pub(crate) fangs: Vec<(V3, u32)>,
    pub(crate) pack: Vec<(V3, u32)>,
    pub(crate) eaten: Vec<u32>,
    pub(crate) fallen: Vec<u32>,
    /// The people of the village.
    pub folk: crate::folk::Folk,
}

/// How much more health foes have at a depth, and how much harder they hit.
pub fn toughness(depth: u32) -> f32 {
    1.15 * 1.3f32.powi(depth as i32 - 1)
}
pub fn sting(depth: u32) -> f32 {
    1.2 * 1.2f32.powi(depth as i32 - 1)
}
/// What rubble, blasts and fire are worth against foes, to keep up with that.
pub fn brunt(depth: u32) -> f32 {
    1.24f32.powi(depth as i32 - 1)
}

impl Run {
    pub fn new(class: Class, seed: u32) -> Run {
        Run::at(Hero::new(class), 1, seed)
    }

    /// No layer yet, only a place for one.
    pub fn nowhere() -> Run {
        let layer = Layer::none();
        Run::within(Hero::new(Class::Sword), 1, 0, (Cells::none(), layer))
    }

    pub fn at(hero: Hero, depth: u32, seed: u32) -> Run {
        Run::within(hero, depth, seed, build(depth, seed))
    }

    pub fn within(mut hero: Hero, depth: u32, seed: u32, (w, mut layer): (Cells, Layer)) -> Run {
        hero.winded = false;
        let me = Actor::new(layer.spawn, 3.0, 14.0);
        let to = layer.exit - layer.spawn;
        let mut r = Run {
            site: Site::new(w, seed as u64 + depth as u64),
            chests: layer.chests.iter().map(|&p| (p, false)).collect(),
            sealed: layer.boss.is_some(),
            depth,
            strong: strength(depth, seed),
            seed,
            hero,
            me,
            yaw: to.yaw(),
            pitch: -0.2,
            first: false,
            lag: 0.0,
            zoom: 10.0,
            arm: Arm::default(),
            foes: Vec::new(),
            fresh: Vec::new(),
            shots: Vec::new(),
            drops: layer.loot.iter().enumerate().map(|(k, &(what, p))| Drop { p, v: V3::ZERO, age: 0, what, lies: true, nr: k as u32 + 1 }).collect(),
            stalls: layer.stalls.iter().map(|&(kind, p)| Stall { kind, p, used: false, offer: None }).collect(),
            tricks: Tricks::default(),
            omens: Vec::new(),
            tide: None,
            machines: layer.gadgets.iter().map(|&(g, p, d)| Machine::new(g, p, d)).collect(),
            wonders: Wonders::default(),
            trial: None,
            told: false,
            drunk: false,
            lit: false,
            draught: false,
            first_id: 1,
            air: crate::sky::weather(seed, 0),
            cards: None,
            owed: None,
            phase: Phase::Play,
            nav: std::mem::take(&mut layer.nav),
            tick: 0,
            cues: Vec::new(),
            shake: 0.0,
            why: "",
            rng: Rng::new(seed as u64 * 7 + depth as u64),
            next_id: 1,
            winding: 0,
            pause: 0,
            layer,
            through: None,
            trail: Default::default(),
            hurting: Vec::new(),
            mends: Vec::new(),
            places_raised: 0,
            places_brood: 0,
            game: Vec::new(),
            fangs: Vec::new(),
            pack: Vec::new(),
            eaten: Vec::new(),
            fallen: Vec::new(),
            folk: Default::default(),
        };
        r.site.bodies.ease = 1.0 - r.layer.twist.falls();
        let (great, elite) = r.layer.twist.odds(odds(depth));
        let mut luck = Rng::new(seed as u64 * 31 + depth as u64 * 7 + 5);
        for (k, p) in r.layer.foes.clone() {
            r.spawn(k, p);
            let (roll, mark) = (luck.f() * 100.0, luck.pick(&ELITES));
            let f = r.fresh.last_mut().unwrap();
            let far = depth == 0 && r.strong > 1;
            if roll < if far && k.wild() { 8.0 + r.strong as f32 } else { great * 0.6 } && k.great().is_some() {
                if f.hidden() || k == Kind::Lurker || r.site.w.free(p - v3(kit_of(k, true).r, -0.1, kit_of(k, true).r), p + v3(kit_of(k, true).r, kit_of(k, true).h, kit_of(k, true).r)) {
                    f.grow();
                }
            } else if far && matches!(k, Kind::Wolf | Kind::Boar | Kind::Troll) && roll > 92.0 {
                f.set_apart(luck.pick(&[Elite::Swift, Elite::Armored, Elite::Vampiric]));
            } else if roll > 100.0 - elite {
                f.set_apart(mark);
            }
        }
        for (k, e, p) in r.layer.elites.clone() {
            r.spawn(k, p);
            r.fresh.last_mut().unwrap().set_apart(e);
        }
        if let Some((k, p)) = r.layer.boss {
            r.spawn(k, p);
        }
        r.foes.append(&mut r.fresh);
        r.first_id = r.next_id;
        r.remember();
        r.arrive();
        r
    }

    /// Puts the player where they come from.
    fn arrive(&mut self) {
        let came = std::mem::take(&mut self.hero.realm.came);
        let (w, h) = (&self.site.w, self.me.h);
        let free = |p: V3| w.free(p + v3(-3.5, 0.1, -3.5), p + v3(3.5, h, 3.5));
        let to = match (came, &self.layer.ground) {
            (Came::Stone, _) => {
                let Some(s) = self.stalls.iter().find(|s| s.kind == StallKind::Waystone) else { return };
                let round = (0..16).map(|k| k as f32 * 0.7854).map(|a| s.p + v3(a.sin(), 0.05, a.cos()) * 13.0 + V3::UP * 0.3);
                round.into_iter().find(|&p| free(p) && w.solid(p - V3::UP * 1.5))
            }
            (Came::West(z) | Came::East(z), Some(g)) => {
                let x = if matches!(came, Came::West(_)) { 14.0 } else { NX as f32 - 14.0 };
                (0..40).map(|k| z as f32 + if k % 2 == 0 { k } else { -k } as f32 * 3.0).find_map(|z| stand(w, g, v3(x, 0.0, z), 3.5, h))
            }
            _ => None,
        };
        if let Some(p) = to {
            self.me.p = p;
            if let Came::West(_) | Came::East(_) = came {
                self.yaw = v3(if p.x < 100.0 { 1.0 } else { -1.0 }, 0.0, 0.0).yaw();
            }
        }
    }

    pub fn spawn(&mut self, k: Kind, p: V3) {
        let id = self.next_id;
        self.next_id += 1;
        let yaw = self.rng.between(-3.1, 3.1);
        let mut f = Foe::new(k, p, yaw, id, self.strong);
        if !k.boss() {
            f.most *= self.layer.twist.foes().0;
            f.hp = f.most;
        }
        self.fresh.push(f);
        if k == Kind::Worm {
            for n in 0..crate::lords::PIECES {
                self.spawn(Kind::Link, p);
                self.fresh.last_mut().unwrap().tally = n;
            }
        }
    }

    /// How fast things fall here.
    pub fn falls(&self) -> f32 {
        GRAVITY * (1.0 - self.site.bodies.ease)
    }

    pub fn head(&self) -> V3 {
        self.me.p + V3::UP * (self.me.h - 1.6 - self.lag)
    }
    pub fn look(&self) -> V3 {
        V3::looking(self.yaw, self.pitch)
    }

    /// Where the picture is taken from: behind the right shoulder, or nearer if
    /// there is a wall in the way.
    pub fn eye(&self) -> V3 {
        if self.first {
            return self.head();
        }
        let (way, _) = self.back();
        self.head() + way * self.zoom
    }

    /// Which way the eye is from the head, and how far at most.
    fn back(&self) -> (V3, f32) {
        let d = self.look();
        let right = V3::looking(self.yaw + std::f32::consts::FRAC_PI_2, 0.0);
        let to = right * 8.5 + right.cross(d) * 6.5 - d * 40.0;
        let l = to.len();
        (to * (1.0 / l), l)
    }

    /// How much of that is open. Not by what a hair is caught on: by what is in
    /// the way of all of a small ball.
    fn room(&self) -> f32 {
        let (way, l) = self.back();
        let head = self.head();
        let right = way.cross(V3::UP).unit();
        let near = [V3::ZERO, right * 1.3, right * -1.3, V3::UP * 1.3, V3::UP * -1.3];
        near.iter().map(|&o| self.site.w.cast(head + o * 0.6, way, l + 1.5).map_or(l, |h| (h.t - 1.5).max(0.0))).fold(l, f32::min)
    }

    /// What is under the cross in the middle: where it is, and whoever that is.
    pub fn aim(&self) -> (V3, Option<u32>) {
        let (eye, d) = (self.eye(), self.look());
        // Nothing that is behind the player.
        let from = eye + d * (self.head() - eye).dot(d).max(0.0);
        let mut far = self.site.cast(from, d, 400.0).map_or(400.0, |h| h.0.t);
        let mut who = None;
        for f in &self.foes {
            if let Some(t) = f.a.ray(from, d, 0.8) {
                if t < far && f.hp > 0.0 && !f.hidden() {
                    far = t;
                    who = Some(f.id);
                }
            }
        }
        (from + d * far, who)
    }

    pub fn cue(&mut self, c: Cue) {
        self.cues.push(c);
    }

    pub fn boss(&self) -> Option<&Foe> {
        self.foes.iter().find(|f| f.kind.boss() && f.awake)
    }

    pub fn tick(&mut self, i: &Input) {
        self.cues.clear();
        self.shake *= 0.9;
        if self.pause > 0 {
            self.pause -= 1;
            return;
        }
        match &mut self.phase {
            Phase::Down | Phase::Over(_) => return,
            Phase::Won(t) | Phase::Dead(t) => *t += 1,
            Phase::Play => {}
        }
        self.tick += 1;
        self.hero.time += 1;
        if self.cards.is_some() {
            // Whoever chooses is let alone: nothing moves.
            if let Some(k) = i.pick {
                self.choose(k);
            } else if i.leave {
                self.cards = None;
                self.arm.quiet = 12;
            }
            return;
        }
        (self.yaw, self.pitch) = (i.yaw, i.pitch);
        self.site.tick();
        self.booms();
        if self.phase == Phase::Play {
            self.wonder(i);
            self.act(i);
            self.trick();
        }
        // At once out of a wall, and at leisure away from it.
        let room = self.room();
        self.zoom = if room < self.zoom { room } else { self.zoom + (room - self.zoom) * 0.09 };
        self.crush();
        if self.tick % 14 == 1 {
            let p = self.prey().0;
            self.nav.flood(&self.site.w, p, 64);
        }
        if !self.told && self.tick % 10 == 0 {
            if let Some(r) = self.layer.rooms.iter().find(|r| r.rare.is_some() && r.holds(self.me.p)).and_then(|r| r.rare) {
                self.told = true;
                self.cue(Cue::Say(r.text()));
            }
        }
        self.twist();
        self.airs();
        self.machines_run();
        self.trails();
        if !self.lags() {
            self.foes_act();
        }
        self.wander();
        self.mind_folk();
        self.mind_jobs();
        self.shots_fly();
        if self.phase == Phase::Play {
            self.run_trial();
        }
        self.gather(i);
        self.omens();
        self.keep_open();
        for s in std::mem::take(&mut self.site.stirs) {
            if let Stir::Blast(p, r) = s {
                self.shake += (1.0 - (p - self.me.p).len() / 160.0).max(0.0) * r * 0.16;
            }
            if let Stir::Thud(p, m, v, _) = s {
                self.shake += (1.0 - (p - self.me.p).len() / 100.0).max(0.0).powi(2) * (m * v / 160_000.0).min(2.0);
            }
            self.cues.push(Cue::Stir(s));
        }
        self.shake = self.shake.min(5.0);
        // Out through the bottom.
        if self.me.p.y < -6.0 && self.phase == Phase::Play {
            self.phase = Phase::Down;
        }
        if self.above() && self.phase == Phase::Play {
            let east = self.me.p.x > NX as f32 - 4.6;
            if (east || self.me.p.x < 4.6) && self.layer.ground.as_ref().is_some_and(|g| g.goes_on(east)) {
                self.phase = Phase::Over(if east { 1 } else { -1 });
            }
        }
    }

    /// Nothing lodges in the way down: what comes to rest there crumbles.
    fn keep_open(&mut self) {
        let e = self.layer.exit;
        if self.sealed || self.tick % 30 != 0 || (e - self.me.p).len() > 90.0 {
            return;
        }
        let c = cell(e);
        for y in 1..c[1] + 12 {
            for z in -15..=15i32 {
                for x in -15..=15i32 {
                    let i = index([c[0] + x, y, c[2] + z]);
                    if x * x + z * z <= 240 && firm(self.site.w.mat[i]) {
                        self.site.w.put(i, AIR, 0);
                    }
                }
            }
        }
    }

    fn booms(&mut self) {
        let mut now = Vec::new();
        self.site.booms.retain_mut(|b| {
            b.wait = b.wait.saturating_sub(1);
            if b.wait == 0 {
                now.push(*b);
            }
            b.wait > 0
        });
        for mut b in now {
            if b.mine {
                b.r *= self.hero.sapper();
            }
            self.site.blast(&b);
            let k = brunt(self.strong);
            for i in 0..self.foes.len() {
                let f = &self.foes[i];
                let far = f.a.off(b.p) / b.r;
                if far < 1.0 {
                    let to = (f.a.mid() - b.p).unit() + V3::UP * 0.5;
                    self.strike(i, b.harm * k * (1.0 - far * 0.5), to * 130.0, Blow::Boom);
                }
            }
            let far = self.me.off(b.p) / b.r;
            if far < 1.0 {
                let less = if b.mine { 0.35 * 0.3f32.powi(self.hero.boons[Boon::Sapper as usize] as i32) } else { 0.8 };
                let to = (self.me.mid() - b.p).unit() + V3::UP * 0.6;
                self.me.v += to * (110.0 * (1.0 - far * 0.6));
                self.hurt(b.harm * less * (1.0 - far * 0.5), Some(b.p), "A BLAST");
            }
        }
    }

    /// Bodies that fall on somebody, or are flung at them.
    fn crush(&mut self) {
        let mut hits = Vec::new();
        let mut thrown = Vec::new();
        let more = self.hero.crusher();
        let k = brunt(self.strong);
        for b in &mut self.site.bodies.list {
            let speed = b.vel.len();
            if b.held {
                continue;
            }
            if b.hurl > 0.0 {
                // Thrown as a weapon: the first it meets has all of it.
                if let Some((i, f)) = self.foes.iter().enumerate().find(|(_, f)| f.hp > 0.0 && f.a.off(b.pos) < b.radius * 0.8 + 1.5) {
                    b.struck.push(f.id);
                    thrown.push((i, b.hurl, b.vel * 0.45, b.id));
                    b.hurl = 0.0;
                }
                continue;
            }
            // What one walks into or stands on isn't what hurts.
            if speed < 34.0 {
                if self.me.off(b.pos) < b.radius + 1.0 {
                    b.met = 20;
                }
                continue;
            }
            if b.mass < 45.0 || b.ink.is_some() {
                continue;
            }
            let harm = b.mass.sqrt() * speed * 0.0105 * b.thrown;
            for (i, f) in self.foes.iter().enumerate() {
                if b.struck.contains(&f.id) || f.hp <= 0.0 || (f.a.mid() - b.pos).len() > b.radius + f.a.h * 0.6 {
                    continue;
                }
                if meets(b, &f.a) && b.vel.dot(f.a.mid() - b.pos) > 0.0 {
                    b.struck.push(f.id);
                    hits.push((i, (harm * more * k).min(400.0 * k), b.vel * 0.4));
                }
            }
            if b.met == 0 && !b.struck.contains(&0) && (self.me.mid() - b.pos).len() < b.radius + 9.0 && meets(b, &self.me) && b.vel.dot(self.me.mid() - b.pos) > 0.0 {
                b.struck.push(0);
                let harm = (harm * if b.mine { 0.3 } else { 0.55 }).min(28.0 * sting(self.strong));
                hits.push((usize::MAX, harm, b.vel * 0.3));
            }
        }
        for (i, harm, v, id) in thrown {
            let p = self.foes[i].a.mid();
            self.strike(i, harm, v, Blow::Shot);
            self.mark(p, v.unit(), harm, false);
            // And it breaks on them.
            let off = self.site.bodies.shatter(id, 4, p, &mut self.rng);
            self.site.shed(off);
        }
        for (i, harm, v) in hits {
            if i == usize::MAX {
                if harm > 2.0 {
                    self.hurt(harm, Some(self.me.mid() - v), "FALLING RUBBLE");
                    self.me.v += v;
                }
            } else if i < self.foes.len() {
                self.strike(i, harm, v, Blow::Rubble);
            }
        }
    }

    fn omens(&mut self) {
        let mut due = Vec::new();
        self.omens.retain_mut(|o| {
            o.t -= 1;
            if o.t == 0 {
                due.push((o.p, o.what));
            }
            o.t > 0
        });
        for (p, what) in due {
            match what {
                Portent::Mark => continue,
                Portent::Bolt => {
                    self.thunderbolt(p);
                    continue;
                }
                Portent::Burst => {
                    self.site.boom(p, 17.0, 16.0 * sting(self.strong), false, 1);
                    continue;
                }
                Portent::Jolt => {
                    self.cue(Cue::Burst(p + V3::UP * 2.0, 6.0, 0xA89880));
                    self.site.knock(p, 7.0);
                    self.site.shove(p, 8.0, V3::UP * 60.0, false);
                    let d = self.me.p - p;
                    if self.me.ground && d.flat().len() < 9.0 && d.y.abs() < 7.0 && self.hurt(7.0 * sting(self.strong), Some(p), "A TREMOR") {
                        self.me.v.y = 48.0;
                    }
                    continue;
                }
                Portent::Press => {
                    let Some(h) = self.site.w.cast(p + V3::UP * 4.0, V3::UP, 200.0) else { continue };
                    let mut cells = Vec::new();
                    for y in 0..9i16 {
                        for z in 0..15i16 {
                            for x in 0..15i16 {
                                if y == 0 || y == 8 || x == 0 || x == 14 || z == 0 || z == 14 || (x + z) % 5 == 0 {
                                    cells.push(([x, y, z], BLOCK));
                                }
                            }
                        }
                    }
                    let mut b = Body::new(cells);
                    b.pos = p + V3::UP * (h.t.min(110.0) - 4.0);
                    b.vel = V3::UP * -110.0;
                    b.thrown = 0.4;
                    self.site.bodies.add(b);
                    continue;
                }
                Portent::Fall => {}
            }
            // A lump of whatever the ceiling is made of.
            let Some(h) = self.site.w.cast(p + V3::UP * 4.0, V3::UP, 90.0) else { continue };
            let r = self.rng.int(3, 5);
            let mut b = ball(r, BOULDER);
            b.pos = low(h.c) - V3::UP * (r as f32 + 1.0);
            b.vel = V3::UP * -30.0;
            b.spin = self.rng.ball() * 3.0;
            b.thrown = 0.8;
            self.site.bodies.add(b);
            self.site.w.dig(low(h.c), 4.0, 3, &mut self.site.crumbs);
        }
    }

    /// What lies about, chests, the spring, and what is owed.
    fn gather(&mut self, i: &Input) {
        self.drops_fall();
        if self.site.w.riches >= 14 {
            let (n, p) = (self.site.w.riches / 14, self.site.w.vein);
            self.site.w.riches %= 14;
            self.pay_out(p, n);
        }
        if self.tick % 2 == 0 {
            // What stands about goes down with the floor.
            let w = &self.site.w;
            let bare = |p: V3| [(0.0, 0.0), (3.0, 2.0), (-3.0, 2.0), (3.0, -2.0), (-3.0, -2.0)].iter().all(|&(x, z)| !w.solid(p + v3(x, -0.6, z)));
            for p in self.chests.iter_mut().map(|c| &mut c.0).chain(self.stalls.iter_mut().map(|s| &mut s.p)) {
                if p.y > 2.0 && bare(*p) {
                    p.y -= 1.0;
                }
            }
        }
        if self.phase != Phase::Play {
            return;
        }
        if i.take {
            if let Some(k) = self.reach() {
                self.open(k);
            } else if self.hero.owed > 0 {
                self.deal();
            }
        }
    }

    /// What there is to take or use right here.
    pub fn reach(&self) -> Option<Use> {
        let near = |p: V3, r: f32| (p - self.me.p).len() < r;
        if let Some(k) = self.chests.iter().position(|c| !c.1 && near(c.0, 13.0)) {
            return Some(Use::Chest(k));
        }
        if let Some(who) = self.near_folk() {
            return Some(Use::Folk(who));
        }
        if let Some(k) = self.stalls.iter().position(|s| !s.used && near(s.p, 17.0) && (s.kind != StallKind::Trial || self.trial.is_none())) {
            return Some(Use::Stall(k));
        }
        if !self.drunk && self.layer.shrine.is_some_and(|p| near(p, 26.0)) {
            return Some(Use::Spring);
        }
        None
    }

    fn open(&mut self, u: Use) {
        match u {
            Use::Folk(who) => self.talk(who),
            Use::Chest(k) => {
                self.chests[k].1 = true;
                let p = self.chests[k].0;
                self.cue(Cue::Chest(p));
                // The first holds a boon, the others what one runs out of.
                let up = p + V3::UP * 6.0;
                let coins = (12.0 * (1.0 + 0.18 * (self.strong - 1) as f32) * self.rng.between(0.7, 1.4)) as u32;
                self.pay_out(up, coins);
                if k == 0 && (self.depth > 0 || self.strong > 2) {
                    self.hero.owed += 1;
                    self.deal();
                } else {
                    let t = if k == 1 { Tool::Bomb } else { self.some_tool(&[]) };
                    self.spill(up, Loot::Tool(t));
                    self.spill(up, Loot::Heart);
                    if self.rng.int(0, 100) < 15 + worth::LUCK.1 * self.hero.has(Boon::Luck) {
                        if let Some(m) = self.some_mod(Rarity::Common) {
                            self.spill(up, Loot::Mod(m));
                        }
                    }
                }
            }
            Use::Stall(k) => self.browse(k),
            Use::Spring => {
                self.drunk = true;
                self.heal(self.hero.most() * 0.6);
                self.cue(Cue::Drink);
            }
        }
    }

    pub fn heal(&mut self, by: f32) {
        let was = self.hero.hp;
        self.hero.hp = (was + by).min(self.hero.most());
        if self.hero.hp > was + 0.9 {
            self.cue(Cue::Heal(self.hero.hp - was));
        }
    }

    /// Parts of whoever died, as bodies.
    pub fn come_apart(&mut self, fig: &Figure, pose: &figure::Pose, v: V3, gilt: bool) {
        if self.site.bodies.list.len() > 70 {
            return;
        }
        for (part, (turn, at)) in fig.parts.iter().zip(fig.stand(pose)) {
            if part.scale < 1.0 {
                continue;
            }
            let [nx, ny, nz] = part.size;
            let (mut cells, mut ink) = (Vec::new(), Vec::new());
            for y in 0..ny {
                for z in 0..nz {
                    for x in 0..nx {
                        let c = part.vox[(y * nz + z) * nx + x];
                        if c != 0 {
                            cells.push(([x as i16, y as i16, z as i16], if gilt { GILT } else { fig.mat }));
                            ink.push(if gilt { gild(c) } else { c });
                        }
                    }
                }
            }
            if cells.len() < 5 {
                continue;
            }
            let mut b = Body::inked(cells, &ink);
            b.rot = M3([turn.0[0].unit(), turn.0[1].unit(), turn.0[2].unit()]);
            b.pos = at + turn.apply(b.com);
            b.vel = v + self.rng.ball() * 28.0 + V3::UP * 22.0;
            b.spin = self.rng.ball() * 7.0;
            self.site.bodies.add(b);
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Use {
    /// Has a word with someone.
    Folk(usize),
    Chest(usize),
    Stall(usize),
    Spring,
}

/// The same, but as if it were made of gold.
fn gild(c: u32) -> u32 {
    let lum = ((c >> 16 & 255) * 3 + (c >> 8 & 255) * 5 + (c & 255)) / 9;
    crate::art::mix(0x8A5A10, 0xFFE890, lum as f32 / 255.0)
}

/// Whether a body is where somebody is.
fn meets(b: &Body, a: &Actor) -> bool {
    let lo = a.lo();
    for y in 0..4 {
        for (x, z) in [(0.5, 0.5), (0.0, 0.0), (1.0, 0.0), (0.0, 1.0), (1.0, 1.0)] {
            if b.has(lo + v3(x * a.r * 2.0, (y as f32 + 0.3) * a.h * 0.26, z * a.r * 2.0)) {
                return true;
            }
        }
    }
    // Or the other way about, for what is small.
    a.off(b.pos) < 1.5
}
