//! The game's rules: how things on foot move through a world of loose cells,
//! the three classes and their weapons, the foes, and a run down the floors.
//! Nothing here talks to the console, so all of it runs under test.

use crate::art;
use crate::cells::*;
use crate::gen::{Floor, Foe, Prop, Rng, Theme, Thing, FLOOR, ROOM_H, ROOM_W};
use crate::world::{Fx, Place, World, GRAVITY};
use rapier2d::prelude::Vector;

const DT: f32 = 1.0 / 60.0;
pub const LAST_FLOOR: i32 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Sword,
    Dagger,
    Hammer,
}

pub const CLASSES: [Class; 3] = [Class::Sword, Class::Dagger, Class::Hammer];

pub struct Stats {
    pub name: &'static str,
    pub blurb: &'static str,
    pub special: &'static str,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    /// How far the weapon reaches, and half the arc it sweeps.
    pub reach: f32,
    pub arc: f32,
    /// Ticks before the blow lands, while it does, and after.
    pub windup: i32,
    pub swing: i32,
    pub recover: i32,
    /// Hardest material a plain blow breaks.
    pub power: u8,
    pub shove: f32,
    pub air_jumps: i32,
    /// Ticks between specials.
    pub cooldown: i32,
}

impl Class {
    pub fn stats(self) -> &'static Stats {
        const S: [Stats; 3] = [
            Stats {
                name: "SWORD",
                blurb: "SLICES CRATES, BEAMS AND CHAINS CLEAN THROUGH",
                special: "CRESCENT: A FLYING CUT",
                hp: 100.0,
                speed: 98.0,
                damage: 15.0,
                reach: 25.0,
                arc: 1.25,
                windup: 4,
                swing: 7,
                recover: 9,
                power: 2,
                shove: 170.0,
                air_jumps: 0,
                cooldown: 150,
            },
            Stats {
                name: "DAGGER",
                blurb: "FAST AND LIGHT. TRIPLE DAMAGE FROM BEHIND",
                special: "SHADOWSTEP: DASH THROUGH FOES",
                hp: 75.0,
                speed: 116.0,
                damage: 7.0,
                reach: 17.0,
                arc: 0.8,
                windup: 1,
                swing: 4,
                recover: 5,
                power: 2,
                shove: 80.0,
                air_jumps: 1,
                cooldown: 80,
            },
            Stats {
                name: "HAMMER",
                blurb: "SLOW. CRACKS STONE AND SENDS BOULDERS FLYING",
                special: "QUAKE: SHATTER THE GROUND",
                hp: 135.0,
                speed: 84.0,
                damage: 32.0,
                reach: 24.0,
                arc: 1.4,
                windup: 13,
                swing: 6,
                recover: 15,
                power: 3,
                shove: 420.0,
                air_jumps: 0,
                cooldown: 230,
            },
        ];
        &S[self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boon {
    Vigor,
    Edge,
    Swift,
    Leech,
    Breaker,
    Feather,
    Focus,
    Ward,
}

pub const BOONS: [Boon; 8] =
    [Boon::Vigor, Boon::Edge, Boon::Swift, Boon::Leech, Boon::Breaker, Boon::Feather, Boon::Focus, Boon::Ward];

impl Boon {
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Boon::Vigor => ("VIGOR", "+25 HEALTH,\nAND HEAL 25"),
            Boon::Edge => ("EDGE", "+20% DAMAGE"),
            Boon::Swift => ("SWIFT", "+12% SPEED, ON\nFOOT AND IN HAND"),
            Boon::Leech => ("LEECH", "HEAL 4 FOR\nEVERY KILL"),
            Boon::Breaker => ("BREAKER", "BREAK HARDER THINGS,\nSHOVE 30% HARDER"),
            Boon::Feather => ("FEATHER", "+1 JUMP IN\nTHE AIR"),
            Boon::Focus => ("FOCUS", "SPECIAL IS BACK\n25% SOONER"),
            Boon::Ward => ("WARD", "FIRE, LAVA AND ACID\nHURT 60% LESS"),
        }
    }
}

/// What the player is asking for this tick.
#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    /// -1, 0 or 1.
    pub walk: i32,
    pub down: bool,
    pub jump: bool,
    pub jump_held: bool,
    pub attack: bool,
    pub special: bool,
    pub dodge: bool,
    pub enter: bool,
    /// Where the pointer is, in the world; without it blows go straight ahead.
    pub aim: Option<(f32, f32)>,
}

// ---------------------------------------------------------------------- actors

/// A box that walks: position is its top-left corner.
#[derive(Clone, Copy, Debug)]
pub struct Actor {
    pub x: f32,
    pub y: f32,
    pub w: i32,
    pub h: i32,
    pub vx: f32,
    pub vy: f32,
    /// Which way it faces, -1 or 1.
    pub face: f32,
    pub ground: bool,
    /// The side it is pressed against a wall on, or 0.
    pub wall: i32,
    /// The body it stands on.
    pub on: Option<u8>,
    /// The body it is walking into.
    pub push: Option<u8>,
    /// Dropping through a platform, and whatever lies on it.
    pub sink: bool,
    /// Bodies it overlaps, which don't block it until it is clear of them.
    inside: [Option<u8>; 4],
    /// Cells of liquid it is standing in, and of the worst thing among them.
    pub wet: i32,
    pub hot: i32,
    pub sour: i32,
}

impl Actor {
    /// Feet at (`x`, `y`).
    pub fn new(x: f32, y: f32, w: i32, h: i32) -> Actor {
        Actor {
            x: x - w as f32 / 2.0,
            y: y - h as f32,
            w,
            h,
            vx: 0.0,
            vy: 0.0,
            face: 1.0,
            ground: false,
            wall: 0,
            on: None,
            push: None,
            sink: false,
            inside: [None; 4],
            wet: 0,
            hot: 0,
            sour: 0,
        }
    }

    pub fn mid(&self) -> (f32, f32) {
        (self.x + self.w as f32 / 2.0, self.y + self.h as f32 / 2.0)
    }

    fn cell(&self) -> (i32, i32) {
        (self.x.floor() as i32, self.y.floor() as i32)
    }

    pub fn overlaps(&self, o: &Actor, m: f32) -> bool {
        self.x < o.x + o.w as f32 + m && o.x < self.x + self.w as f32 + m && self.y < o.y + o.h as f32 + m && o.y < self.y + self.h as f32 + m
    }

    /// Whether a cell stops this actor. Platforms only do from above.
    fn blocks(&self, g: &Grid, x: i32, y: i32) -> bool {
        let c = g.raw(x, y);
        let m = (c >> 8) as Mat;
        match info(m).kind {
            Kind::Solid => !is_platform(m),
            Kind::Powder => true,
            Kind::Body => !self.inside.contains(&Some(c as u8)),
            _ => false,
        }
    }

    /// Whether anything in the box `(x, y, w, h)` stops this actor.
    fn hits(&self, g: &Grid, x: i32, y: i32, w: i32, h: i32) -> bool {
        (y..y + h).any(|y| (x..x + w).any(|x| self.blocks(g, x, y)))
    }

    /// Whether there is something to stand on right below row `y`.
    fn footing(&self, g: &Grid, x: i32, y: i32, drop: bool) -> bool {
        if self.sink {
            return (x..x + self.w).any(|x| g.kind(x, y + 1) == Kind::Solid && !is_platform(g.mat(x, y + 1)));
        }
        (x..x + self.w).any(|x| {
            self.blocks(g, x, y + 1) || (!drop && is_platform(g.mat(x, y + 1)) && !is_platform(g.mat(x, y)))
        })
    }

    /// Whether there is a platform right underfoot, maybe under some rubble,
    /// and a way through it.
    fn over_platform(&self, g: &Grid) -> bool {
        let (x0, y0) = self.cell();
        let mut found = false;
        (x0..x0 + self.w).all(|x| {
            let under = (y0 + self.h..y0 + self.h + 14).map(|y| g.mat(x, y)).find(|&m| is_platform(m) || info(m).kind == Kind::Solid);
            found |= under.is_some_and(is_platform);
            under.is_none_or(is_platform)
        }) && found
    }

    /// Takes stock of the cells inside the box, clears loose ones out, and
    /// gets out of anything solid.
    fn settle(&mut self, w: &mut World) {
        let (x0, y0) = self.cell();
        (self.wet, self.hot, self.sour) = (0, 0, 0);
        self.inside = [None; 4];
        let mut bodies: [Option<(u8, i32)>; 4] = [None; 4];
        for y in y0..y0 + self.h {
            for x in x0..x0 + self.w {
                let c = w.grid.raw(x, y);
                let m = (c >> 8) as Mat;
                match info(m).kind {
                    Kind::Body => {
                        // Remember each body, and the highest it reaches.
                        for b in &mut bodies {
                            match b {
                                Some((s, top)) if *s == c as u8 => *top = (*top).min(y),
                                None => *b = Some((c as u8, y)),
                                _ => continue,
                            }
                            break;
                        }
                    }
                    Kind::Powder => {
                        // Kick it out to the nearer side.
                        w.grid.set(x, y, 0);
                        let side = if x * 2 < x0 * 2 + self.w { x0 - 1 } else { x0 + self.w };
                        let free = matches!(w.grid.kind(side, y - 2), Kind::Empty | Kind::Gas);
                        let to = if free { (side, y - 2) } else { (x, y0 - 1) };
                        w.throw(to.0, to.1, c, (side - x) as f32 * 9.0, -40.0);
                    }
                    Kind::Liquid => {
                        self.wet += 1;
                        self.hot += (m == LAVA) as i32 * 4;
                        self.sour += (m == ACID) as i32;
                    }
                    Kind::Gas => self.hot += (m == FIRE) as i32,
                    _ => {}
                }
            }
        }
        // Step up onto a body that rose under the feet; let any other pass.
        for (s, top) in bodies.into_iter().flatten() {
            let up = y0 + self.h - top;
            if up <= 4 && !self.sink && !self.hits(&w.grid, x0, y0 - up, self.w, self.h) {
                self.y -= up as f32;
            } else if let Some(free) = self.inside.iter_mut().find(|i| i.is_none()) {
                *free = Some(s);
            }
        }
        // Walls never move into anyone, but arrivals and pushes can.
        let (x0, y0) = self.cell();
        if self.hits(&w.grid, x0, y0, self.w, self.h) {
            'out: for d in 1..40 {
                for (dx, dy) in [(0, -1), (1, 0), (-1, 0), (0, 1), (1, -1), (-1, -1)] {
                    if !self.hits(&w.grid, x0 + dx * d, y0 + dy * d, self.w, self.h) {
                        self.x += (dx * d) as f32;
                        self.y += (dy * d) as f32;
                        break 'out;
                    }
                }
            }
        }
    }

    /// Moves by its velocity, one cell at a time, climbing small steps.
    fn go(&mut self, w: &World, drop: bool) {
        let g = &w.grid;
        let carried = self.on.map_or((0.0, 0.0), |s| w.velocity(s as usize));
        (self.wall, self.push) = (0, None);
        let was_ground = self.ground;
        // Across.
        let mut left = (self.vx + if self.ground { carried.0 } else { 0.0 }) * DT;
        while left != 0.0 {
            let step = left.clamp(-1.0, 1.0);
            left -= step;
            let nx = self.x + step;
            let (x0, y0) = self.cell();
            let to = nx.floor() as i32;
            if to != x0 {
                let edge = if to > x0 { to + self.w - 1 } else { to };
                let hit = (y0..y0 + self.h).find(|&y| self.blocks(g, edge, y));
                if let Some(hit) = hit {
                    let up = y0 + self.h - hit;
                    let climb = up <= 5 && !self.hits(g, to, y0 - up, self.w, self.h);
                    if !climb {
                        self.wall = if to > x0 { 1 } else { -1 };
                        self.push = (y0..y0 + self.h).find_map(|y| g.body(edge, y));
                        self.vx = 0.0;
                        break;
                    }
                    self.y -= up as f32;
                }
            }
            self.x = nx;
        }
        // Stick to ground that slopes away.
        if was_ground && self.vy >= 0.0 && !drop {
            let (x0, y0) = self.cell();
            let below = y0 + self.h - 1;
            if let Some(d) = (0..=4).find(|d| self.footing(g, x0, below + d, false)) {
                self.y = (y0 + d) as f32;
            }
        }
        // Down or up.
        self.ground = false;
        self.on = None;
        let mut left = self.vy * DT;
        loop {
            let (x0, y0) = self.cell();
            if left >= 0.0 && self.footing(g, x0, y0 + self.h - 1, drop) && self.y + left.min(1.0) >= y0 as f32 {
                self.y = y0 as f32;
                self.vy = 0.0;
                self.ground = true;
                self.on = (x0..x0 + self.w).find_map(|x| g.body(x, y0 + self.h));
                break;
            }
            if left == 0.0 {
                break;
            }
            let step = left.clamp(-1.0, 1.0);
            left -= step;
            let ny = self.y + step;
            if step < 0.0 && ny.floor() as i32 != y0 && self.hits(g, x0, y0 - 1, self.w, 1) {
                self.y = y0 as f32;
                self.vy = 0.0;
                break;
            }
            self.y = ny;
        }
    }

    fn fall(&mut self, scale: f32) {
        let (g, top): (f32, f32) = if self.wet > self.w * self.h / 3 { (0.35, 70.0) } else { (1.0, 380.0) };
        self.vy = (self.vy + GRAVITY * 1.15 * g * scale * DT).min(top.max(self.vy * 0.9));
    }
}

// ---------------------------------------------------------------------- player

/// A blow in progress.
#[derive(Clone, Copy, Debug)]
pub struct Swing {
    pub t: i32,
    pub angle: f32,
    /// 1 or -1: which way round it sweeps. Alternates.
    pub side: f32,
    /// Counts up through a combo.
    pub combo: i32,
}

pub struct Player {
    pub class: Class,
    pub a: Actor,
    pub hp: f32,
    pub max_hp: f32,
    pub gold: u32,
    pub boons: Vec<Boon>,
    pub swing: Option<Swing>,
    combo: (i32, i32),
    /// Ticks left of a dodge, and until the next.
    pub dodge: i32,
    dodge_wait: i32,
    /// Ticks left of a shadowstep, and its direction.
    pub step: i32,
    step_dir: (f32, f32),
    /// Falling into a quake.
    pub quake: bool,
    pub special_wait: i32,
    pub safe: i32,
    pub flash: i32,
    pub burning: i32,
    coyote: i32,
    want_jump: i32,
    air_jumps: i32,
    drop: i32,
    pub aim: f32,
    pub walk_t: f32,
    pub landed: i32,
}

impl Player {
    fn has(&self, b: Boon) -> i32 {
        self.boons.iter().filter(|x| **x == b).count() as i32
    }
    fn quick(&self) -> f32 {
        1.0 + 0.12 * self.has(Boon::Swift) as f32
    }
    pub fn power(&self) -> u8 {
        (self.class.stats().power + self.has(Boon::Breaker) as u8).min(4)
    }
    pub fn special_cooldown(&self) -> i32 {
        (self.class.stats().cooldown as f32 * 0.75f32.powi(self.has(Boon::Focus))) as i32
    }
    /// Windup, swing and recovery at the current speed.
    pub fn timing(&self) -> (i32, i32, i32) {
        let s = self.class.stats();
        let q = |t: i32| ((t as f32 / self.quick()).round() as i32).max(1);
        (q(s.windup), q(s.swing), q(s.recover))
    }
}

// ----------------------------------------------------------------------- foes

pub struct Mob {
    pub kind: Foe,
    pub a: Actor,
    pub hp: f32,
    pub max_hp: f32,
    /// What it is doing, and for how long it has.
    pub act: Act,
    pub t: i32,
    pub flash: i32,
    pub stun: i32,
    /// Has noticed the player.
    pub awake: bool,
    pub walk_t: f32,
    /// The last swing that hit it, so one blow lands once.
    hit_by: u32,
    crushed: i32,
    pub burning: i32,
    pick: u32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Roam,
    /// Winding up: the player's cue to move.
    Wind,
    Strike,
    Charge,
    Hurl,
}

struct Kit {
    w: i32,
    h: i32,
    hp: f32,
    speed: f32,
    touch: f32,
}

fn kit(f: Foe) -> Kit {
    let (w, h, hp, speed, touch) = match f {
        Foe::Slime => (11, 8, 26.0, 70.0, 8.0),
        Foe::Skeleton => (8, 14, 36.0, 44.0, 0.0),
        Foe::Bat => (9, 6, 14.0, 84.0, 7.0),
        Foe::Imp => (8, 13, 28.0, 52.0, 0.0),
        Foe::Brute => (13, 19, 105.0, 30.0, 0.0),
        Foe::Warden => (20, 29, 520.0, 42.0, 0.0),
    };
    Kit { w, h, hp, speed, touch }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ShotKind {
    /// The sword's flying cut.
    Crescent,
    /// An imp's fire.
    Fire,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub kind: ShotKind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: i32,
    id: u32,
}

/// Things for the sound and picture to react to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cue {
    Swing,
    Hit(f32, f32, f32),
    Kill(f32, f32),
    Hurt,
    Die,
    Jump,
    Land,
    Dodge,
    Special,
    Coin,
    Heal,
    Warn(f32, f32),
    Shoot,
    Quake(f32, f32),
    Descend,
    Won,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Play,
    /// Between floors, choosing one of three boons.
    Choose([Boon; 3]),
    Dead,
    Won,
}

pub struct Run {
    pub world: World,
    pub p: Player,
    pub mobs: Vec<Mob>,
    pub shots: Vec<Shot>,
    pub torches: Vec<(i32, i32)>,
    pub potions: Vec<Actor>,
    pub cues: Vec<Cue>,
    pub fx: Vec<Fx>,
    pub state: State,
    pub depth: i32,
    pub kills: u32,
    pub ticks: u32,
    pub seen: Vec<bool>,
    /// The middle of the screen, which the loaded window keeps to; without it,
    /// the player.
    pub view: Option<(f32, f32)>,
    /// Ticks to hold still for after a heavy hit.
    pub freeze: i32,
    seed: u32,
    rng: Rng,
    blows: u32,
}

/// The price of a draught between floors, and what it heals.
pub const DRAUGHT: (u32, f32) = (40, 40.0);

impl Run {
    pub fn new(seed: u32, class: Class) -> Run {
        let s = class.stats();
        let p = Player {
            class,
            a: Actor::new(0.0, 0.0, 8, 14),
            hp: s.hp,
            max_hp: s.hp,
            gold: 0,
            boons: Vec::new(),
            swing: None,
            combo: (0, 0),
            dodge: 0,
            dodge_wait: 0,
            step: 0,
            step_dir: (0.0, 0.0),
            quake: false,
            special_wait: 0,
            safe: 0,
            flash: 0,
            burning: 0,
            coyote: 0,
            want_jump: 0,
            air_jumps: 0,
            drop: 0,
            aim: 0.0,
            walk_t: 0.0,
            landed: 0,
        };
        let mut run = Run {
            world: World::new(Floor::new(seed, 1, false)),
            p,
            mobs: Vec::new(),
            shots: Vec::new(),
            torches: Vec::new(),
            potions: Vec::new(),
            cues: Vec::new(),
            fx: Vec::new(),
            state: State::Play,
            depth: 1,
            kills: 0,
            ticks: 0,
            seen: Vec::new(),
            view: None,
            freeze: 0,
            seed,
            rng: Rng::new(seed ^ 0xB00),
            blows: 0,
        };
        run.arrive();
        run
    }

    /// Puts the player and the foes on a fresh floor.
    fn arrive(&mut self) {
        let (x, y) = self.world.floor.start_pos();
        self.p.a = Actor::new(x as f32, y as f32, 8, 14);
        (self.p.swing, self.p.step, self.p.dodge, self.p.quake, self.p.burning) = (None, 0, 0, false, 0);
        self.p.safe = 60;
        self.mobs.clear();
        self.shots.clear();
        self.torches.clear();
        self.potions.clear();
        for room in &self.world.floor.rooms {
            for &(t, x, y) in &room.things {
                match t {
                    Thing::Foe(f) => {
                        let k = kit(f);
                        // Each floor down, foes have more health.
                        let hp = k.hp * if f == Foe::Warden { 1.0 } else { 1.0 + 0.22 * (self.depth - 1) as f32 };
                        self.mobs.push(Mob {
                            kind: f,
                            a: Actor::new(x as f32, y as f32, k.w, k.h),
                            hp,
                            max_hp: hp,
                            act: Act::Roam,
                            t: 0,
                            flash: 0,
                            stun: 0,
                            awake: false,
                            walk_t: 0.0,
                            hit_by: 0,
                            crushed: 0,
                            burning: 0,
                            pick: 0,
                        });
                    }
                    Thing::Torch => self.torches.push((x, y)),
                    Thing::Potion => self.potions.push(Actor::new(x as f32, y as f32, 6, 8)),
                    Thing::Prop(_) => {}
                }
            }
        }
        self.seen = vec![false; self.world.floor.rooms.len()];
        self.world.focus(x.max(192) as f32, y as f32);
        self.world.warp_pawn(x as f32, y as f32 - 8.0);
    }

    pub fn descend(&mut self) {
        self.depth += 1;
        self.world = World::new(Floor::new(self.seed, self.depth, self.depth == LAST_FLOOR));
        self.state = State::Play;
        self.arrive();
        self.cues.push(Cue::Descend);
    }

    /// Takes a boon and goes down a floor.
    pub fn choose(&mut self, i: usize) {
        let State::Choose(b) = self.state else { return };
        self.p.boons.push(b[i]);
        if b[i] == Boon::Vigor {
            self.p.max_hp += 25.0;
            self.p.hp += 25.0;
        }
        self.descend();
    }

    /// Buys a draught of health, between floors.
    pub fn buy_draught(&mut self) -> bool {
        let ok = matches!(self.state, State::Choose(_)) && self.p.gold >= DRAUGHT.0 && self.p.hp < self.p.max_hp;
        if ok {
            self.p.gold -= DRAUGHT.0;
            self.p.hp = (self.p.hp + DRAUGHT.1).min(self.p.max_hp);
            self.cues.push(Cue::Heal);
        }
        ok
    }

    /// Whether the way down is open: a warden bars the last one.
    pub fn exit_open(&self) -> bool {
        self.depth < LAST_FLOOR || !self.mobs.iter().any(|m| m.kind == Foe::Warden)
    }

    pub fn at_exit(&self) -> bool {
        let (x, y) = self.world.floor.exit_pos();
        let (px, py) = self.p.a.mid();
        (px - x as f32).abs() < 14.0 && (py - y as f32 + 8.0).abs() < 16.0
    }

    pub fn tick(&mut self, inp: &Input) {
        self.cues.clear();
        self.fx.clear();
        if self.freeze > 0 {
            self.freeze -= 1;
            // A press during the pause still counts.
            if inp.jump {
                self.p.want_jump = 8;
            }
            return;
        }
        match self.state {
            State::Play => {}
            State::Dead => {
                // The dust goes on settling.
                self.world.step();
                self.fx.append(&mut self.world.fx);
                return;
            }
            _ => return,
        }
        self.ticks += 1;
        self.player(inp);
        self.foes();
        self.fly();
        let (px, py) = self.p.a.mid();
        let (vx, vy) = self.view.unwrap_or((px, py));
        self.world.focus(vx, vy);
        self.world.set_pawn(px, py - 1.0);
        self.world.step();
        self.crush();
        self.hazards();
        self.fx.append(&mut self.world.fx);
        for i in 0..self.fx.len() {
            if let Fx::Boom(x, y, r) = self.fx[i] {
                self.blast(x, y, r);
            }
        }
        if let Some(i) = self.world.floor.room_at(px as i32, py as i32) {
            self.seen[i] = true;
        }
        self.potions.retain_mut(|a| {
            if !self.world.grid.inside(a.x as i32, a.y as i32) {
                return true;
            }
            a.settle(&mut self.world);
            a.fall(1.0);
            a.go(&self.world, false);
            let take = a.overlaps(&self.p.a, 1.0) && self.p.hp < self.p.max_hp;
            if take {
                self.p.hp = (self.p.hp + 35.0).min(self.p.max_hp);
                self.cues.push(Cue::Heal);
            }
            !take
        });
        self.bury();
        if self.p.hp <= 0.0 {
            self.p.hp = 0.0;
            self.state = State::Dead;
            self.cues.push(Cue::Die);
            let (vx, vy) = (self.p.a.vx, self.p.a.vy);
            let pic = art::player(self.p.class).swap_remove(0);
            self.remains(&pic, FLESH, self.p.a, self.p.a.face, 1.0, vx, vy);
        } else if inp.enter && self.at_exit() && self.exit_open() {
            if self.depth == LAST_FLOOR {
                self.state = State::Won;
                self.cues.push(Cue::Won);
            } else {
                self.state = State::Choose(self.offer());
            }
        }
    }

    fn offer(&mut self) -> [Boon; 3] {
        let mut pool = BOONS.to_vec();
        std::array::from_fn(|_| {
            let i = self.rng.range(0, pool.len() as i32 - 1) as usize;
            pool.swap_remove(i)
        })
    }

    // ---------------------------------------------------------------- player

    fn player(&mut self, inp: &Input) {
        let s = self.p.class.stats();
        let (mx, my) = self.p.a.mid();
        let coins = self.gather();
        self.p.a.settle(&mut self.world);
        if coins > 0 {
            self.p.gold += coins;
            self.cues.push(Cue::Coin);
        }
        let p = &mut self.p;
        for t in [&mut p.dodge_wait, &mut p.special_wait, &mut p.safe, &mut p.flash, &mut p.want_jump, &mut p.coyote, &mut p.drop, &mut p.landed, &mut p.combo.1] {
            *t = (*t - 1).max(0);
        }
        if p.swing.is_none() && p.step == 0 && p.dodge == 0 {
            if let Some((ax, ay)) = inp.aim {
                p.aim = (ay - my).atan2(ax - mx);
                p.a.face = if ax < mx { -1.0 } else { 1.0 };
            } else {
                if inp.walk != 0 {
                    p.a.face = inp.walk as f32;
                }
                let up = inp.down as i32 - (inp.jump_held && inp.walk == 0 && !p.a.ground) as i32;
                p.aim = (up as f32 * 0.9).atan2(1.0);
                if p.a.face < 0.0 {
                    p.aim = std::f32::consts::PI - p.aim;
                }
            }
        }

        // Walking.
        let swimming = p.a.wet > p.a.w * p.a.h / 3;
        let heavy = p.swing.is_some() && p.class == Class::Hammer && p.a.ground;
        let top = s.speed * (0.88 + 0.12 * p.quick()) * if swimming { 0.6 } else if heavy { 0.35 } else { 1.0 };
        let grip = if p.a.ground { 900.0 } else { 560.0 } * DT;
        let want = inp.walk as f32 * top;
        p.a.vx += (want - p.a.vx).clamp(-grip, grip);

        // Jumping: a little grace after leaving a ledge or pressing early.
        if inp.jump {
            p.want_jump = 8;
        }
        if p.a.ground {
            p.coyote = 7;
            p.air_jumps = s.air_jumps + p.has(Boon::Feather);
        }
        if inp.down && inp.jump && p.a.ground {
            p.drop = 9;
            p.want_jump = 0;
        }
        if inp.down && p.a.ground && inp.walk == 0 {
            p.drop = p.drop.max(5);
        }
        let leap = 250.0;
        if p.want_jump > 0 && p.step == 0 && !p.quake {
            let mut jumped = true;
            if p.coyote > 0 {
                p.a.vy = -leap;
            } else if swimming {
                p.a.vy = -130.0;
            } else if p.a.wall != 0 {
                p.a.vy = -leap;
                p.a.vx = -p.a.wall as f32 * 105.0;
            } else if p.air_jumps > 0 {
                p.air_jumps -= 1;
                p.a.vy = -leap * 0.92;
            } else {
                jumped = false;
            }
            if jumped {
                (p.want_jump, p.coyote) = (0, 0);
                p.a.ground = false;
                self.cues.push(Cue::Jump);
            }
        }
        if !inp.jump_held && p.a.vy < -90.0 && !swimming {
            p.a.vy *= 0.82;
        }

        // Dodging: a dash that nothing hurts.
        if inp.dodge && p.dodge_wait == 0 && p.step == 0 && !p.quake {
            p.dodge = 13;
            p.dodge_wait = 42;
            p.safe = p.safe.max(14);
            p.swing = None;
            let d = if inp.walk != 0 { inp.walk as f32 } else { p.a.face };
            p.a.face = d;
            p.step_dir = (d, 0.0);
            self.cues.push(Cue::Dodge);
        }
        if p.dodge > 0 {
            p.dodge -= 1;
            p.a.vx = p.step_dir.0 * 215.0;
        }

        if inp.special && p.special_wait == 0 && p.dodge == 0 && p.swing.is_none_or(|w| w.t > 4) {
            p.special_wait = p.special_cooldown();
            self.special();
        }
        self.blade(inp);

        let p = &mut self.p;
        if p.step > 0 {
            p.step -= 1;
            (p.a.vx, p.a.vy) = (p.step_dir.0 * 420.0, p.step_dir.1 * 420.0);
            if p.step == 0 {
                p.a.vx *= 0.3;
                p.a.vy *= 0.3;
            }
        } else {
            // Slide down walls slowly while pressing into them.
            let sliding = p.a.wall != 0 && p.a.wall == inp.walk && p.a.vy > 45.0 && p.a.push.is_none();
            p.a.fall(1.0);
            if sliding {
                p.a.vy = p.a.vy.min(60.0);
            }
        }
        let (vy, was) = (p.a.vy, p.a.ground);
        let shoving = p.a.vx;
        if p.drop == 0 {
            p.a.sink = false;
        } else if p.a.ground && p.a.over_platform(&self.world.grid) {
            p.a.sink = true;
        }
        p.a.go(&self.world, p.drop > 0 || p.quake);
        if p.a.ground && !was && vy > 90.0 {
            p.landed = 8;
            self.cues.push(Cue::Land);
        }
        p.walk_t += p.a.vx.abs() * DT;
        // Lean on whatever stands in the way.
        if let Some(b) = p.a.push {
            let (x, y) = p.a.mid();
            let v = self.world.velocity(b as usize).0;
            if (v * shoving.signum()) < 40.0 {
                self.world.shove(b as usize, x, y, shoving.signum() * 34.0, -6.0);
            }
        }
        if self.p.quake && self.p.a.ground {
            self.p.quake = false;
            self.quake();
        }
        if self.p.step > 0 {
            self.cut_through();
        }
    }

    /// Picks up the coins in reach.
    fn gather(&mut self) -> u32 {
        const REACH: i32 = 7;
        let (x0, y0) = self.p.a.cell();
        let mut n = 0;
        for y in y0 - 2..y0 + self.p.a.h + 5 {
            for x in x0 - REACH..x0 + self.p.a.w + REACH {
                if self.world.grid.mat(x, y) == COIN {
                    self.world.grid.set(x, y, 0);
                    n += 1;
                }
            }
        }
        n
    }

    fn special(&mut self) {
        self.cues.push(Cue::Special);
        self.blows += 1;
        let p = &mut self.p;
        let (x, y) = p.a.mid();
        let (c, s) = (p.aim.cos(), p.aim.sin());
        match p.class {
            Class::Sword => self.shots.push(Shot {
                kind: ShotKind::Crescent,
                x: x + c * 8.0,
                y: y + s * 8.0,
                vx: c * 300.0,
                vy: s * 300.0,
                life: 34,
                id: self.blows,
            }),
            Class::Dagger => {
                p.step = 11;
                p.step_dir = (c, s);
                p.safe = p.safe.max(16);
                p.swing = None;
            }
            Class::Hammer => {
                p.quake = true;
                p.swing = None;
                p.safe = p.safe.max(10);
                p.a.vy = if p.a.ground { -190.0 } else { p.a.vy.max(120.0) };
                p.a.ground = false;
            }
        }
    }

    /// The hammer comes down.
    fn quake(&mut self) {
        let (x, _) = self.p.a.mid();
        let y = self.p.a.y + self.p.a.h as f32;
        let power = self.p.power();
        self.cues.push(Cue::Quake(x, y));
        self.freeze = 4;
        for d in [-20.0, 0.0, 20.0] {
            self.world.shatter(x + d, y + 6.0, 13.0, power, d * 3.0, -120.0);
        }
        for s in 0..self.world.bodies.len() {
            let Some(b) = &self.world.bodies[s] else { continue };
            let (dx, dy) = (b.pose.x - x, b.pose.y - y);
            if dx.abs() < 62.0 && dy.abs() < 34.0 {
                self.world.shove(s, x, y, dx.signum() * 90.0, -330.0 * (1.0 - dx.abs() / 80.0));
                self.world.bodies[s].as_mut().unwrap().thrown = 90;
            }
        }
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let d = (mx - x).abs();
            if d < 60.0 && (my - y).abs() < 34.0 {
                let k = 1.0 - d / 90.0;
                self.strike(i, 1.5 * k, (mx - x).signum() * 160.0 * k, -230.0 * k, false);
            }
        }
    }

    /// A shadowstep cuts everyone it passes through.
    fn cut_through(&mut self) {
        let id = self.blows;
        for i in 0..self.mobs.len() {
            if self.mobs[i].hit_by != id && self.mobs[i].a.overlaps(&self.p.a, 6.0) {
                self.mobs[i].hit_by = id;
                let killed = self.strike(i, 2.4, self.p.step_dir.0 * 60.0, -40.0, true);
                if killed {
                    self.p.special_wait = 0;
                }
            }
        }
    }

    /// Starts, advances and lands blows with the weapon.
    fn blade(&mut self, inp: &Input) {
        let (windup, swing, recover) = self.p.timing();
        let p = &mut self.p;
        if p.dodge > 0 || p.step > 0 || p.quake {
            return;
        }
        if p.swing.is_none() && inp.attack {
            let combo = if p.combo.1 > 0 { (p.combo.0 + 1) % 3 } else { 0 };
            p.combo.0 = combo;
            let side = if combo % 2 == 0 { p.a.face } else { -p.a.face };
            p.swing = Some(Swing { t: 0, angle: p.aim, side, combo });
            self.blows += 1;
        }
        let Some(mut sw) = p.swing else { return };
        sw.t += 1;
        p.swing = Some(sw);
        if sw.t == windup {
            self.cues.push(Cue::Swing);
            // A small lunge into the blow.
            if p.a.ground {
                p.a.vx += sw.angle.cos() * 60.0;
            }
        }
        if sw.t >= windup && sw.t < windup + swing {
            self.land_blow(&sw);
        }
        if sw.t == windup + swing / 2 {
            self.bite(&sw);
        }
        if sw.t >= windup + swing + recover {
            self.p.combo.1 = 24;
            self.p.swing = None;
        }
    }

    /// Hurts the foes inside the arc.
    fn land_blow(&mut self, sw: &Swing) {
        let s = self.p.class.stats();
        let (x, y) = self.p.a.mid();
        let id = self.blows;
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            if m.hit_by == id {
                continue;
            }
            let (mx, my) = m.a.mid();
            let (dx, dy) = (mx - x, my - y);
            let size = (m.a.w.min(m.a.h)) as f32 / 2.0;
            let d = dx.hypot(dy);
            let off = angle_between(dy.atan2(dx), sw.angle);
            if d > s.reach + size + 3.0 || (off > s.arc && d > size + 6.0) || !self.clear_line(x, y, mx, my) {
                continue;
            }
            self.mobs[i].hit_by = id;
            let third = if sw.combo == 2 { 1.5 } else { 1.0 };
            let push = s.shove * 0.6 * third;
            let (c, si) = (sw.angle.cos(), sw.angle.sin());
            self.strike(i, third, c * push, si * push * 0.5 - 50.0, true);
        }
        // Shots can be batted away.
        self.shots.retain(|t| t.kind != ShotKind::Fire || (t.x - x).hypot(t.y - y) > s.reach + 3.0);
    }

    /// The weapon's effect on the world, once per blow.
    fn bite(&mut self, sw: &Swing) {
        let s = self.p.class.stats();
        let power = self.p.power();
        let shove = s.shove * (1.0 + 0.3 * self.p.has(Boon::Breaker) as f32) * if sw.combo == 2 { 1.3 } else { 1.0 };
        let (x, y) = self.p.a.mid();
        let (c, si) = (sw.angle.cos(), sw.angle.sin());
        // Bodies in reach get thrown.
        let mut hit: Vec<u8> = Vec::new();
        let mut touch = None;
        for k in -2..=2 {
            let a = sw.angle + k as f32 * s.arc * 0.35;
            let (c, si) = (a.cos(), a.sin());
            for r in 3..=s.reach as i32 {
                let (bx, by) = (x + c * r as f32, y + si * r as f32);
                match self.world.grid.kind(bx.floor() as i32, by.floor() as i32) {
                    Kind::Body => {
                        let b = self.world.grid.body(bx.floor() as i32, by.floor() as i32).unwrap();
                        if !hit.contains(&b) {
                            hit.push(b);
                            self.world.shove(b as usize, bx, by, c * shove, si * shove - shove * 0.25);
                            if let Some(b) = &mut self.world.bodies[b as usize] {
                                b.thrown = 90;
                            }
                        }
                    }
                    Kind::Solid if !is_platform(self.world.grid.mat(bx.floor() as i32, by.floor() as i32)) => {}
                    _ => continue,
                }
                if k == 0 && touch.is_none() {
                    touch = Some((bx, by));
                }
                break;
            }
        }
        let mut broken = 0;
        match self.p.class {
            Class::Hammer => {
                // Cracks whatever it meets first, or whatever it swings through.
                let (tx, ty) = touch.unwrap_or((x + c * s.reach * 0.8, y + si * s.reach * 0.8));
                broken = self.world.shatter(tx + c * 5.0, ty + si * 5.0, 12.0 + 2.0 * (sw.combo == 2) as i32 as f32, power, c * 60.0, si * 60.0 - 40.0);
            }
            Class::Sword | Class::Dagger => {
                // One clean line, tilted a little further on each blow.
                let a = sw.angle + sw.side * 0.12;
                let (c, si) = (a.cos(), a.sin());
                let far = s.reach + 3.0;
                let mut r = 4.0;
                while r < far {
                    let (bx, by) = (x + c * r, y + si * r);
                    for w in [-0.5, 0.5] {
                        broken += self.world.break_at((bx - si * w).floor() as i32, (by + c * w).floor() as i32, power, c * 40.0, si * 40.0 - 30.0) as u32;
                    }
                    r += 0.7;
                }
                if self.p.class == Class::Dagger {
                    if let Some((tx, ty)) = touch {
                        broken += self.world.carve(tx + c * 2.0, ty + si * 2.0, 2.4, power, c * 30.0, -30.0);
                    }
                }
                if broken > 3 {
                    self.world.fx.push(Fx::Crack(x + c * far, y + si * far, broken));
                }
            }
        }
        if (broken > 0 || !hit.is_empty()) && self.p.class == Class::Hammer {
            self.freeze = 3;
        }
    }

    /// Whether nothing solid lies between two points.
    fn clear_line(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let n = ((x1 - x0).abs().max((y1 - y0).abs()) / 2.0).ceil().max(1.0);
        (1..n as i32).all(|i| {
            let t = i as f32 / n;
            let m = self.world.grid.mat((x0 + (x1 - x0) * t).floor() as i32, (y0 + (y1 - y0) * t).floor() as i32);
            info(m).kind != Kind::Solid || is_platform(m)
        })
    }

    /// Hits a foe for `k` times the weapon's damage. Returns whether it died.
    fn strike(&mut self, i: usize, k: f32, vx: f32, vy: f32, weapon: bool) -> bool {
        let p = &self.p;
        let mut dmg = p.class.stats().damage * k * (1.0 + 0.2 * p.has(Boon::Edge) as f32);
        let m = &self.mobs[i];
        let behind = (m.a.mid().0 - p.a.mid().0) * m.a.face > 0.0;
        if weapon && p.class == Class::Dagger && (behind || !m.awake) {
            dmg *= 3.0;
        }
        self.freeze = self.freeze.max(if dmg > 28.0 { 4 } else { 2 });
        self.wound(i, dmg, vx, vy);
        self.mobs[i].hp <= 0.0
    }

    /// Takes health from a foe and knocks it about.
    fn wound(&mut self, i: usize, dmg: f32, vx: f32, vy: f32) {
        let m = &mut self.mobs[i];
        m.hp -= dmg;
        m.flash = 6;
        m.awake = true;
        let (x, y) = m.a.mid();
        let steady = match m.kind {
            Foe::Warden => 0.08,
            Foe::Brute => 0.4,
            _ => 1.0,
        };
        m.a.vx += vx * steady;
        m.a.vy = (m.a.vy + vy * steady).min(m.a.vy.max(0.0) + vy.abs());
        if steady == 1.0 {
            m.stun = 14;
            (m.act, m.t) = (Act::Roam, 0);
        }
        self.cues.push(Cue::Hit(x, y, dmg));
        let gore = match m.kind {
            Foe::Slime => ACID,
            Foe::Skeleton => ASH,
            _ => BLOOD,
        };
        let n = (dmg * 0.3).clamp(1.0, 9.0) as u32;
        self.world.spray(x, y, gore, if gore == ACID { n / 2 } else { n }, 90.0);
    }

    /// Clears away the dead, leaving their pieces as rigid bodies.
    fn bury(&mut self) {
        let mut i = 0;
        while i < self.mobs.len() {
            if self.mobs[i].hp > 0.0 {
                i += 1;
                continue;
            }
            let m = self.mobs.swap_remove(i);
            let (x, y) = m.a.mid();
            self.kills += 1;
            self.cues.push(Cue::Kill(x, y));
            let pic = art::foe(m.kind).swap_remove(0);
            let scale = if m.kind == Foe::Warden { 1.5 } else { 1.0 };
            self.remains(&pic, art::stuff(m.kind), m.a, m.a.face, scale, m.a.vx, m.a.vy);
            let coins = match m.kind {
                Foe::Warden => 120,
                Foe::Brute => 16,
                _ => 4 + self.rng.range(0, 4) as u32,
            };
            self.world.spray(x, y, COIN, coins, 110.0);
            let heal = 4.0 * self.p.has(Boon::Leech) as f32;
            if heal > 0.0 && self.p.hp > 0.0 {
                self.p.hp = (self.p.hp + heal).min(self.p.max_hp);
            }
            if self.rng.chance(9) {
                self.potions.push(Actor::new(x, y, 6, 8));
            }
        }
    }

    /// Turns a sprite into a body made of `m` and breaks it up.
    #[allow(clippy::too_many_arguments)]
    fn remains(&mut self, pic: &art::Pic, m: Mat, a: Actor, face: f32, scale: f32, vx: f32, vy: f32) {
        let (w, h) = ((pic.w as f32 * scale) as i32, (pic.h as f32 * scale) as i32);
        let cells: Vec<u16> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let sx = ((if face < 0.0 { w - 1 - x } else { x }) as f32 / scale) as i32;
                let c = pic.px[((y as f32 / scale) as i32 * pic.w + sx) as usize].to_le_bytes();
                // Keep the sprite's light and dark in the material's shades.
                let lum = (c[0] as u32 * 3 + c[1] as u32 * 5 + c[2] as u32 * 2) / 10;
                if c[3] == 0 { 0 } else { cell(m, (lum / 16) as u8) }
            })
            .collect();
        let (x, y) = (a.mid().0, a.y + a.h as f32 - h as f32 / 2.0);
        let spin = vx * 0.03;
        if let Some(s) = self.world.add_body(w, h, cells, Place::at(x, y), Vector::new(vx * 0.8, vy.min(0.0) - 70.0), spin, None) {
            self.world.shatter(x, y - 1.0, h as f32 * 0.42, 1, vx * 0.4, -60.0);
            if let Some(b) = &mut self.world.bodies[s] {
                b.thrown = 60;
            }
        }
    }

    fn hurt(&mut self, dmg: f32, vx: f32, vy: f32) {
        let p = &mut self.p;
        if p.safe > 0 || self.state != State::Play {
            return;
        }
        p.hp -= dmg;
        p.safe = 36;
        p.flash = 8;
        p.a.vx = vx;
        p.a.vy = vy;
        self.freeze = self.freeze.max(3);
        self.cues.push(Cue::Hurt);
        let (x, y) = p.a.mid();
        self.world.spray(x, y, BLOOD, 4, 80.0);
    }

    // ------------------------------------------------------------------ foes

    fn foes(&mut self) {
        let (px, py) = self.p.a.mid();
        for i in 0..self.mobs.len() {
            let a = &self.mobs[i].a;
            let (x, y) = a.mid();
            // Only foes in loaded chunks are up and about.
            if !self.world.grid.holds(a.x as i32, a.y as i32, a.x as i32 + a.w, a.y as i32 + a.h, 14) {
                continue;
            }
            let (dx, dy) = (px - x, py - y);
            let near = dx.abs() < 170.0 && dy.abs() < 80.0;
            if !self.mobs[i].awake && near && (self.ticks + i as u32).is_multiple_of(10) && self.clear_line(x, y, px, py) {
                self.mobs[i].awake = true;
            }
            let mut m = std::mem::replace(&mut self.mobs[i], blank());
            m.flash = (m.flash - 1).max(0);
            m.crushed = (m.crushed - 1).max(0);
            m.a.settle(&mut self.world);
            if m.stun > 0 {
                m.stun -= 1;
                if m.a.ground {
                    m.a.vx *= 0.86;
                }
            } else if m.awake {
                self.think(&mut m, dx, dy);
            } else {
                m.a.vx *= 0.8;
            }
            if m.kind == Foe::Bat {
                m.a.ground = false;
                if m.stun > 0 || !m.awake {
                    m.a.fall(if m.awake { 0.6 } else { 0.0 });
                }
            } else {
                m.a.fall(1.0);
            }
            m.a.go(&self.world, false);
            m.walk_t += m.a.vx.abs() * DT;
            if let Some(b) = m.a.push {
                let d = m.a.wall as f32;
                self.world.shove(b as usize, x, y, d * 14.0, 0.0);
            }
            let touch = kit(m.kind).touch;
            if touch > 0.0 && m.stun == 0 && m.awake && m.a.overlaps(&self.p.a, -1.0) {
                self.hurt(touch * self.sting(), dx.signum() * 130.0, -90.0);
            }
            self.mobs[i] = m;
        }
    }

    /// How much harder foes hit on this floor.
    fn sting(&self) -> f32 {
        1.0 + 0.15 * (self.depth - 1) as f32
    }

    fn think(&mut self, m: &mut Mob, dx: f32, dy: f32) {
        let k = kit(m.kind);
        m.t += 1;
        let d = dx.hypot(dy);
        let toward = if dx < 0.0 { -1.0 } else { 1.0 };
        if m.act == Act::Roam {
            m.a.face = toward;
        }
        match m.kind {
            Foe::Slime => {
                if m.a.ground {
                    m.a.vx *= 0.7;
                    if m.t > 48 + (m.pick % 30) as i32 {
                        m.t = 0;
                        m.pick = self.rng.next() >> 4;
                        m.a.vx = toward * k.speed * 1.2;
                        m.a.vy = -190.0;
                        m.a.ground = false;
                    }
                }
            }
            Foe::Bat => {
                // Circle above, then swoop.
                let swoop = m.t % 150 > 95;
                let (tx, ty) = if swoop { (dx, dy) } else { (dx + (m.t as f32 * 0.05).cos() * 46.0, dy - 34.0) };
                let n = tx.hypot(ty).max(1.0);
                let v = k.speed * if swoop { 1.5 } else { 1.0 };
                m.a.vx += (tx / n * v - m.a.vx) * 0.06;
                m.a.vy += (ty / n * v - m.a.vy) * 0.06;
            }
            Foe::Skeleton => match m.act {
                Act::Roam => {
                    if dx.abs() < 20.0 && dy.abs() < 16.0 && m.a.ground {
                        self.begin(m, Act::Wind);
                    } else {
                        self.walk(m, toward, k.speed);
                    }
                }
                Act::Wind => {
                    m.a.vx *= 0.8;
                    if m.t > 24 {
                        self.begin(m, Act::Strike);
                        m.a.vx = m.a.face * 110.0;
                    }
                }
                _ => {
                    m.a.vx *= 0.88;
                    if m.t <= 5 && dx.abs() < 24.0 && dx * m.a.face > -4.0 && dy.abs() < 16.0 {
                        self.hurt(12.0 * self.sting(), m.a.face * 130.0, -80.0);
                    }
                    if m.t > 34 {
                        self.begin(m, Act::Roam);
                    }
                }
            },
            Foe::Imp => match m.act {
                Act::Roam => {
                    let v = if d < 66.0 { -k.speed } else if d > 120.0 { k.speed } else { 0.0 };
                    self.walk(m, toward * v.signum(), v.abs());
                    m.a.face = toward;
                    let (x, y) = m.a.mid();
                    if m.t > 70 && d < 170.0 && self.clear_line(x, y, x + dx, y + dy) {
                        self.begin(m, Act::Wind);
                    }
                }
                Act::Wind => {
                    m.a.vx *= 0.8;
                    if m.t > 22 {
                        let (x, y) = m.a.mid();
                        // Lob it: aim above by as much as it will drop.
                        let t = (d / 190.0).max(0.1);
                        let (vx, vy) = (dx / t, dy / t - 0.5 * 220.0 * t);
                        self.shots.push(Shot { kind: ShotKind::Fire, x, y: y - 3.0, vx, vy, life: 150, id: 0 });
                        self.cues.push(Cue::Shoot);
                        self.begin(m, Act::Roam);
                    }
                }
                _ => self.begin(m, Act::Roam),
            },
            Foe::Brute => match m.act {
                Act::Roam => {
                    if dx.abs() < 28.0 && dy.abs() < 24.0 && m.a.ground {
                        self.begin(m, Act::Wind);
                    } else {
                        self.walk(m, toward, k.speed);
                    }
                }
                Act::Wind => {
                    m.a.vx *= 0.8;
                    if m.t > 34 {
                        self.begin(m, Act::Strike);
                        self.slam(m, 20.0, 12.0, 22.0);
                    }
                }
                _ => {
                    m.a.vx *= 0.8;
                    if m.t > 44 {
                        self.begin(m, Act::Roam);
                    }
                }
            },
            Foe::Warden => self.warden(m, dx, dy),
        }
    }

    fn begin(&mut self, m: &mut Mob, act: Act) {
        (m.act, m.t) = (act, 0);
        if act == Act::Wind {
            let (x, y) = m.a.mid();
            self.cues.push(Cue::Warn(x, y));
        }
    }

    /// Walks, and hops over whatever is in the way.
    fn walk(&mut self, m: &mut Mob, dir: f32, speed: f32) {
        if m.a.ground || m.a.wet > 0 {
            m.a.vx += (dir * speed - m.a.vx) * 0.2;
            if m.a.wall != 0 && speed > 0.0 {
                m.a.vy = -205.0;
                m.a.ground = false;
            }
        } else if m.a.vx.abs() < speed {
            m.a.vx += dir * 6.0;
        }
    }

    /// Two fists on the ground in front of a heavy foe.
    fn slam(&mut self, m: &Mob, reach: f32, r: f32, dmg: f32) {
        let (x, y) = (m.a.mid().0 + m.a.face * reach, m.a.y + m.a.h as f32);
        self.world.shatter(x, y + 2.0, r, 2, m.a.face * 60.0, -110.0);
        self.fx.push(Fx::Thud(x, y, 420.0));
        for s in 0..self.world.bodies.len() {
            let Some(b) = &self.world.bodies[s] else { continue };
            let (bx, by) = (b.pose.x - x, b.pose.y - y);
            if bx.hypot(by) < r + 20.0 {
                self.world.shove(s, x, y, m.a.face * 180.0, -200.0);
            }
        }
        let (px, py) = self.p.a.mid();
        if (px - x).abs() < r + 9.0 && (py - y).abs() < r + 14.0 {
            self.hurt(dmg * self.sting(), m.a.face * 200.0, -150.0);
        }
    }

    /// The boss: charges, slams, and throws boulders; faster when hurt.
    fn warden(&mut self, m: &mut Mob, dx: f32, dy: f32) {
        let rage = m.hp < m.max_hp * 0.5;
        let haste = if rage { 0.65 } else { 1.0 };
        let wait = |t: f32| (t * haste) as i32;
        let toward = if dx < 0.0 { -1.0 } else { 1.0 };
        match m.act {
            Act::Roam => {
                self.walk(m, toward, kit(Foe::Warden).speed);
                if m.t > wait(50.0) {
                    m.pick = if dx.abs() < 44.0 && dy.abs() < 50.0 { 0 } else { 1 + (self.rng.next() >> 4) % 2 };
                    self.begin(m, Act::Wind);
                }
            }
            Act::Wind => {
                m.a.vx *= 0.8;
                if m.t > wait(36.0) {
                    match m.pick {
                        0 => {
                            self.begin(m, Act::Strike);
                            self.slam(m, 26.0, 16.0, 24.0);
                            if rage {
                                let (x, y) = m.a.mid();
                                self.world.spray(x, y - 16.0, FIRE, 24, 200.0);
                            }
                        }
                        1 => self.begin(m, Act::Charge),
                        _ => self.begin(m, Act::Hurl),
                    }
                }
            }
            Act::Charge => {
                m.a.vx = m.a.face * 185.0;
                if m.a.overlaps(&self.p.a, 2.0) {
                    self.hurt(20.0 * self.sting(), m.a.face * 240.0, -160.0);
                }
                if m.a.wall != 0 && m.t > 3 || m.t > 70 {
                    if m.a.wall != 0 {
                        let (x, y) = m.a.mid();
                        self.world.shatter(x + m.a.face * 14.0, y, 15.0, 3, -m.a.face * 80.0, -60.0);
                        self.fx.push(Fx::Thud(x, y, 500.0));
                    }
                    self.begin(m, Act::Strike);
                }
            }
            Act::Hurl => {
                m.a.vx *= 0.8;
                if m.t == 6 || (rage && m.t == 26) {
                    let (w, h, cells) = crate::gen::prop_cells(Prop::Boulder, self.rng.next());
                    let (x, y) = m.a.mid();
                    let t = (dx.abs() / 230.0).clamp(0.35, 1.1);
                    let v = Vector::new(dx / t, dy / t - 0.5 * GRAVITY * t);
                    self.world.add_body(w, h, cells, Place::at(x, y - 26.0), v, m.a.face * 4.0, Some(Prop::Boulder));
                    self.cues.push(Cue::Shoot);
                }
                if m.t > wait(50.0) {
                    self.begin(m, Act::Roam);
                }
            }
            Act::Strike => {
                m.a.vx *= 0.85;
                if m.t > wait(46.0) {
                    self.begin(m, Act::Roam);
                }
            }
        }
    }

    // ---------------------------------------------------------- shots, bodies

    fn fly(&mut self) {
        let shots = std::mem::take(&mut self.shots);
        for mut s in shots {
            s.life -= 1;
            let n = 4;
            let mut gone = s.life <= 0;
            for _ in 0..n {
                s.x += s.vx * DT / n as f32;
                s.y += s.vy * DT / n as f32;
                let (cx, cy) = (s.x.floor() as i32, s.y.floor() as i32);
                match s.kind {
                    ShotKind::Crescent => {
                        gone |= self.crescent(&s);
                    }
                    ShotKind::Fire => {
                        s.vy += 220.0 * DT / n as f32;
                        let hit = (s.x - self.p.a.mid().0).abs() < 7.0 && (s.y - self.p.a.mid().1).abs() < 9.0;
                        if hit && self.p.safe == 0 {
                            self.hurt(10.0 * self.sting(), s.vx.signum() * 90.0, -70.0);
                            self.p.burning = self.p.burning.max(60);
                        }
                        let m = self.world.grid.mat(cx, cy);
                        if hit || (!matches!(info(m).kind, Kind::Empty | Kind::Gas) && !is_platform(m)) || info(m).burn > 0 {
                            // Splash fire just short of whatever it met.
                            let (bx, by) = (s.x - s.vx * DT, s.y - s.vy * DT);
                            self.world.spray(bx, by, FIRE, 16, 70.0);
                            if let Some(b) = self.world.grid.body(cx, cy) {
                                for _ in 0..4 {
                                    self.world.grid.events.push(Event::Heat(b, cx, cy));
                                }
                            }
                            gone = true;
                        }
                    }
                }
                if gone {
                    break;
                }
            }
            if !gone {
                self.shots.push(s);
            }
        }
    }

    /// Moves the flying cut's edge through the world. Returns whether it ends.
    fn crescent(&mut self, s: &Shot) -> bool {
        let v = s.vx.hypot(s.vy).max(1.0);
        let (c, si) = (s.vx / v, s.vy / v);
        let power = self.p.power();
        let mut blocked = false;
        for k in -9..=9 {
            // Bowed back towards the tips.
            let (k, back) = (k as f32, (k * k) as f32 * 0.06);
            let (x, y) = ((s.x - si * k - c * back).floor() as i32, (s.y + c * k - si * back).floor() as i32);
            let m = self.world.grid.mat(x, y);
            if k.abs() < 1.5 {
                if let Some(b) = self.world.grid.body(x, y) {
                    if self.world.bodies[b as usize].as_ref().is_some_and(|b| b.thrown < 80) {
                        self.world.shove(b as usize, x as f32, y as f32, c * 120.0, si * 120.0 - 40.0);
                        self.world.bodies[b as usize].as_mut().unwrap().thrown = 90;
                    }
                }
                self.world.break_at(x, y, power, c * 50.0, si * 50.0);
                blocked |= info(m).kind == Kind::Solid && info(m).hard > power && !is_platform(m);
            } else if is_platform(m) {
                self.world.break_at(x, y, 1, c * 50.0, si * 50.0);
            }
        }
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let size = self.mobs[i].a.w.max(self.mobs[i].a.h) as f32 / 2.0;
            if self.mobs[i].hit_by != s.id && (mx - s.x).hypot(my - s.y) < size + 7.0 {
                self.mobs[i].hit_by = s.id;
                self.strike(i, 1.9, c * 140.0, -70.0, false);
            }
        }
        blocked
    }

    /// Rubble hurts whoever it lands on.
    fn crush(&mut self) {
        // The heaviest blow a body moving through or against `a` deals it.
        let blow = |w: &World, a: &Actor, spare_thrown: bool| -> Option<(f32, u8, f32, f32)> {
            let (x0, y0) = a.cell();
            let mut best: Option<(f32, u8, f32, f32)> = None;
            let mut last = None;
            for y in y0 - 2..y0 + a.h + 1 {
                for x in x0 - 1..=x0 + a.w {
                    let Some(s) = w.grid.body(x, y) else { continue };
                    if last == Some(s) {
                        continue;
                    }
                    last = Some(s);
                    if spare_thrown && w.bodies[s as usize].as_ref().is_none_or(|b| b.thrown > 0) {
                        continue;
                    }
                    let (vx, vy) = w.velocity(s as usize);
                    let (rx, ry) = (vx - a.vx, vy - a.vy);
                    // Only what is moving towards them counts, and not what they run into.
                    let (cx, cy) = a.mid();
                    let toward = rx * (cx - x as f32) + ry * (cy - y as f32) > 0.0;
                    let speed = vx.hypot(vy).min(rx.hypot(ry));
                    if toward && speed > 95.0 {
                        let d = (speed - 75.0) * 0.17 * w.mass(s as usize).sqrt().min(2.6);
                        if best.is_none_or(|b| d > b.0) {
                            best = Some((d, s, vx, vy));
                        }
                    }
                }
            }
            best.filter(|b| b.0 > 2.0)
        };
        for i in 0..self.mobs.len() {
            let a = self.mobs[i].a;
            if self.mobs[i].crushed > 0 || !self.world.grid.holds(a.x as i32, a.y as i32, a.x as i32 + a.w, a.y as i32 + a.h, 4) {
                continue;
            }
            // The warden shrugs off its own boulders.
            if let Some((d, s, vx, vy)) = blow(&self.world, &a, false) {
                if self.mobs[i].kind == Foe::Warden && self.world.bodies[s as usize].as_ref().is_some_and(|b| b.thrown == 0 && b.prop == Some(Prop::Boulder)) {
                    continue;
                }
                self.mobs[i].crushed = 18;
                self.wound(i, d * 1.6, vx * 0.5, vy * 0.2 - 30.0);
                self.world.shove(s as usize, a.mid().0, a.mid().1, -vx * 0.4, -vy * 0.4);
            }
        }
        if self.p.safe == 0 {
            if let Some((d, s, vx, vy)) = blow(&self.world, &self.p.a, true) {
                self.hurt(d.min(40.0), vx.clamp(-160.0, 160.0), -60.0);
                self.world.shove(s as usize, self.p.a.mid().0, self.p.a.mid().1, -vx * 0.4, -vy * 0.4);
            }
        }
    }

    fn blast(&mut self, x: f32, y: f32, r: f32) {
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let d = (mx - x).hypot(my - y);
            if d < r * 1.5 {
                let k = 1.0 - d / (r * 1.8);
                self.wound(i, 60.0 * k, (mx - x).signum() * 220.0 * k, -200.0 * k);
            }
        }
        let (px, py) = self.p.a.mid();
        let d = (px - x).hypot(py - y);
        if d < r * 1.3 {
            let k = 1.0 - d / (r * 1.6);
            self.hurt(34.0 * k, (px - x).signum() * 240.0 * k, -200.0 * k);
        }
    }

    /// Fire, lava and acid.
    fn hazards(&mut self) {
        let ward = 0.4f32.powi(self.p.has(Boon::Ward));
        let p = &mut self.p;
        if p.a.hot > 0 && p.dodge == 0 && p.step == 0 {
            p.burning = p.burning.max(if p.a.hot > 12 { 90 } else { 40 });
        } else if p.a.wet > 6 && p.a.hot == 0 {
            p.burning = 0;
        }
        if p.burning > 0 {
            p.burning -= 1;
            let bite = if p.a.hot > 12 { 26.0 } else { 7.0 };
            p.hp -= bite * ward * DT;
            if self.ticks.is_multiple_of(5) {
                let (x, y) = p.a.mid();
                self.world.throw(x as i32, y as i32 - 5, cell(FIRE, 12), 0.0, -60.0);
            }
        }
        let p = &mut self.p;
        if p.a.sour > 0 {
            p.hp -= 5.0 * ward * DT * (p.a.sour as f32 / 20.0).clamp(0.4, 2.0);
        }
        for i in 0..self.mobs.len() {
            let m = &mut self.mobs[i];
            let immune = matches!(m.kind, Foe::Imp | Foe::Warden);
            if m.a.hot > 0 && !immune {
                m.burning = 80;
            } else if m.a.wet > 6 && m.a.hot == 0 {
                m.burning = 0;
            }
            if m.burning > 0 {
                m.burning -= 1;
                m.awake = true;
                m.hp -= if m.a.hot > 12 { 40.0 } else { 9.0 } * DT;
                let (x, y) = m.a.mid();
                if self.ticks.is_multiple_of(6) {
                    self.world.throw(x as i32, y as i32 - 5, cell(FIRE, 12), 0.0, -60.0);
                }
            }
            let m = &mut self.mobs[i];
            if m.a.sour > 0 && m.kind != Foe::Slime {
                m.hp -= 6.0 * DT;
            }
        }
    }

    /// The boss, once it has seen the player, while it is around.
    pub fn boss(&self) -> Option<&Mob> {
        let (x, y) = self.p.a.mid();
        self.mobs.iter().find(|m| m.kind == Foe::Warden && m.awake && (m.a.x - x).abs() < 300.0 && (m.a.y - y).abs() < 160.0)
    }

    /// The room the player is in.
    pub fn room(&self) -> Option<&crate::gen::Room> {
        let (x, y) = self.p.a.mid();
        self.world.floor.room_at(x as i32, y as i32).map(|i| &self.world.floor.rooms[i])
    }

    pub fn theme(&self) -> Theme {
        self.room().map_or(Theme::Start, |r| r.theme)
    }
}

/// Feet level of the room at `y`.
pub fn floor_of(y: f32) -> f32 {
    ((y as i32).div_euclid(ROOM_H) * ROOM_H + FLOOR) as f32
}

/// Left edge of the room at `x`.
pub fn left_of(x: f32) -> f32 {
    ((x as i32).div_euclid(ROOM_W) * ROOM_W) as f32
}

fn angle_between(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    d.min(std::f32::consts::TAU - d)
}

/// Stands in for a foe while its turn is worked out.
fn blank() -> Mob {
    Mob {
        kind: Foe::Slime,
        a: Actor::new(-9999.0, -9999.0, 1, 1),
        hp: 1.0,
        max_hp: 1.0,
        act: Act::Roam,
        t: 0,
        flash: 0,
        stun: 0,
        awake: false,
        walk_t: 0.0,
        hit_by: 0,
        crushed: 0,
        burning: 0,
        pick: 0,
    }
}
