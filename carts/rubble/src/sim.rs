//! The game's rules: how things on foot move through a world of loose cells,
//! the three classes and their weapons, the foes, and a run down the floors.
//! Nothing here talks to the console, so all of it runs under test.

use crate::art;
use crate::cells::*;
use crate::gen::*;
use crate::world::*;
pub use crate::{actor::*, arms::*, foe_shots::*, foes::*, hang::*, machines::*, mods::*, relics::*, shots::*, sites::*, status::*, trial::*};
use rapier2d::prelude::Vector;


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
    /// Holding up: climb, or take hold of a chain.
    pub up: bool,
    /// Use the tool in hand; take out the next one.
    pub tool: bool,
    pub swap: bool,
    /// Where the pointer is, in the world; without it blows go straight ahead.
    pub aim: Option<(f32, f32)>,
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
    /// A blow stopped by a shield.
    Block(f32, f32),
    Descend,
    Won,
    /// The next `Hit` is of this kind.
    As(Harm),
    /// Fire, poison and the like took their share.
    Drip(f32, f32, f32, Harm),
    /// A spark from one place to another.
    Arc(f32, f32, f32, f32),
    Burst(f32, f32, f32, Harm),
    /// A blow's ghost follows it.
    Echo(Swing),
    Cast(Element),
    /// The flail's ball comes round: how far spun up it is, out of 1.
    Whirl(f32),
    /// Something sticks in a wall; the spear is back in the hand.
    Stick(f32, f32),
    Clink,
    Level,
    /// Picked up, or happened: its name.
    Found(&'static str),
    Tool(Tool),
    Swap,
    /// Nothing to use, or it did not work.
    Empty,
    /// Something the player should know.
    Say(&'static str),
    /// Steam, a trap or a spring being wound, and a charge building up.
    Hiss(f32, f32),
    Click(f32, f32),
    Hum(f32, f32),
    /// Something was swallowed whole.
    Gulp(f32, f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Play,
    /// The game waits while the player picks a card.
    Choose(Pick),
    /// On the stairs, while the next floor is made: see `Run::dig`.
    Down,
    Dead,
    Won,
}

pub struct Run {
    pub world: World,
    /// Makes new floors bit by bit, with `dig`, and not all at once.
    pub patient: bool,
    works: Option<Works>,
    pub p: Player,
    pub mobs: Vec<Mob>,
    /// What the foes share: the way to the player, fuses, eggs, omens.
    pub hunt: Hunt,
    pub shots: Vec<Shot>,
    pub torches: Vec<(i32, i32)>,
    /// Things lying about to be picked up.
    pub loot: Vec<(Loot, Actor)>,
    pub sites: Vec<Site>,
    /// Pistons, vents, dart traps, dynamos and spouts.
    pub machines: Vec<Machine>,
    pub route: Route,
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
    pub seed: u32,
    pub rng: Rng,
    pub blows: u32,
    pub tricks: Tricks,
    /// Where foes think the player is, while a decoy stands.
    pub lure: Option<(f32, f32)>,
    pub trial: Option<Trial>,
}


impl Run {
    pub fn new(seed: u32, class: Class) -> Run {
        Run::on(Floor::new(seed, 1, FIRST), class)
    }

    /// The first floor of a run, to be made bit by bit.
    pub fn first(seed: u32) -> Works {
        Floor::begin(seed, 1, FIRST)
    }

    /// A run that starts on this floor.
    pub fn on(floor: Floor, class: Class) -> Run {
        let (seed, depth, route) = (floor.seed, floor.depth, floor.route);
        let mut run = Run {
            world: World::new(floor),
            patient: false,
            works: None,
            p: Player::new(class),
            mobs: Vec::new(),
            hunt: Hunt::default(),
            shots: Vec::new(),
            torches: Vec::new(),
            loot: Vec::new(),
            sites: Vec::new(),
            machines: Vec::new(),
            route,
            cues: Vec::new(),
            fx: Vec::new(),
            state: State::Play,
            depth,
            kills: 0,
            ticks: 0,
            seen: Vec::new(),
            view: None,
            freeze: 0,
            seed,
            rng: Rng::new(seed ^ 0xB00),
            blows: 0,
            tricks: Tricks::default(),
            lure: None,
            trial: None,
        };
        run.arrive();
        run
    }

    /// Puts the player and the foes on a fresh floor.
    pub(crate) fn arrive(&mut self) {
        let (x, y) = self.world.floor.start_pos();
        self.p.a = Actor::new(x as f32, y as f32, 8, 14);
        (self.p.swing, self.p.step, self.p.dodge, self.p.quake) = (None, 0, 0, false);
        self.p.status = Status::default();
        self.p.hang = None;
        self.p.safe = 60;
        self.mobs.clear();
        self.shots.clear();
        self.hunt = Hunt::default();
        self.torches.clear();
        self.loot.clear();
        self.sites.clear();
        self.machines.clear();
        (self.tricks, self.lure, self.trial) = (Tricks::default(), None, None);
        self.p.wonders = Wonders::default();
        (self.p.echo, self.p.pour, self.p.winded) = (None, 0, false);
        for room in &self.world.floor.rooms {
            for &(t, x, y) in &room.things {
                match t {
                    Thing::Foe(f) => self.mobs.push(Mob::new(f, None, self.depth, x as f32, y as f32)),
                    Thing::Elite(f, e) => self.mobs.push(Mob::new(f, Some(e), self.depth, x as f32, y as f32)),
                    Thing::Site(kind) => self.sites.push(Site { kind, x, y, used: false }),
                    Thing::Tool(t) => self.loot.push((Loot::Tool(t), Actor::new(x as f32, y as f32, 8, 8))),
                    Thing::Torch => self.torches.push((x, y)),
                    Thing::Potion => self.loot.push((Loot::Potion, Actor::new(x as f32, y as f32, 6, 8))),
                    Thing::Gadget(what) => self.machines.push(Machine::new(what, x, y)),
                    // The world has these.
                    Thing::Prop(_) | Thing::Chain(..) | Thing::Bridge(_) => {}
                }
            }
        }
        self.entomb();
        let weak = tamed(self.route.twist).0;
        for m in self.mobs.iter_mut().filter(|m| !m.kind.is_boss()) {
            m.max_hp *= weak;
            m.hp = m.max_hp;
        }
        self.seen = vec![false; self.world.floor.rooms.len()];
        let (vx, vy) = self.world.floor.first_view();
        self.world.focus(vx, vy);
        self.world.warp_pawn(x as f32, y as f32 - 8.0);
    }

    pub fn descend(&mut self, route: Route) {
        self.route = route;
        self.depth += 1;
        self.works = Some(Floor::begin(self.seed, self.depth, route));
        self.state = State::Down;
        if !self.patient {
            while !self.dig() {}
        }
    }

    /// Goes on with the next floor. `true` once the player stands on it.
    pub fn dig(&mut self) -> bool {
        let Some(works) = &mut self.works else { return true };
        if !works.go_on() {
            return false;
        }
        self.world = World::new(self.works.take().unwrap().finish());
        self.state = State::Play;
        self.arrive();
        self.cues.push(Cue::Descend);
        true
    }

    /// Whether the way down is open: a warden bars the last one.
    pub fn exit_open(&self) -> bool {
        !self.mobs.iter().any(|m| m.kind.is_boss())
    }

    pub fn at_exit(&self) -> bool {
        let (x, y) = self.world.floor.exit_pos();
        let (px, py) = self.p.a.mid();
        // Rubble may lie in the doorway: on top of it or right beside it will do.
        (px - x as f32).abs() < 19.0 && (-44.0..16.0).contains(&(py - y as f32 + 8.0))
    }

    /// Whether the hidden well is in reach.
    pub fn at_well(&self) -> bool {
        let (px, py) = self.p.a.mid();
        self.world.floor.well.is_some_and(|(x, y)| (px - x as f32).abs() < 16.0 && (py - y as f32 + 8.0).abs() < 16.0)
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
        self.run_machines();
        self.run_trial();
        self.weather();
        self.tricks();
        let (px, py) = self.p.a.mid();
        let (vx, vy) = self.view.unwrap_or((px, py));
        self.world.focus(vx, vy);
        self.world.set_pawn(px, py - 1.0);
        self.world.step();
        self.crush();
        self.hazards();
        self.afflictions();
        self.fx.append(&mut self.world.fx);
        for i in 0..self.fx.len() {
            if let Fx::Boom(x, y, r) = self.fx[i] {
                self.blast(x, y, r);
            }
        }
        if let Some(i) = self.world.floor.room_at(px as i32, py as i32) {
            self.seen[i] = true;
        }
        self.collect();
        self.bury();
        self.settle();
        if self.p.hp <= 0.0 && !self.second_wind() {
            self.p.hp = 0.0;
            self.state = State::Dead;
            self.cues.push(Cue::Die);
            self.drop_ball();
            self.drop_block();
            let (vx, vy) = (self.p.a.vx, self.p.a.vy);
            let pic = art::player(self.p.class).swap_remove(0);
            self.remains(&pic, FLESH, self.p.a, self.p.a.face, 1.0, vx, vy);
        } else if inp.enter && self.use_site() {
        } else if inp.enter && self.at_well() {
            // Straight down, with no boon, to somewhere rich.
            let biome = BIOMES[self.rng.range(0, BIOMES.len() as i32 - 1) as usize];
            self.descend(Route { biome, twist: Twist::Rich });
        } else if inp.enter && self.at_exit() && self.exit_open() {
            if self.depth >= LAST_FLOOR {
                self.threshold();
            } else {
                self.stairs();
            }
        }
    }

    /// Takes health from a foe and knocks it about.
    pub(crate) fn wound(&mut self, i: usize, dmg: f32, vx: f32, vy: f32) {
        self.wound_by(i, dmg, vx, vy, Blow::Blade);
    }

    /// Clears away the dead, leaving their pieces as rigid bodies.
    pub(crate) fn bury(&mut self) {
        self.mind_heaps();
        let mut i = 0;
        while i < self.mobs.len() {
            if self.mobs[i].hp > 0.0 {
                i += 1;
                continue;
            }
            let m = self.mobs.swap_remove(i);
            let Some(m) = self.slump(m) else { continue };
            if m.link() {
                self.burst_link(&m);
                continue;
            }
            let (x, y) = m.a.mid();
            self.kills += 1;
            self.cues.push(Cue::Kill(x, y));
            let pic = art::foe(m.kind).swap_remove(0);
            let stuff = if m.status.frozen > 0 { ICE } else if self.p.owns(Relic::Midas) { BRASS } else { art::stuff(m.kind) };
            if !m.dust() {
                self.remains(&pic, stuff, m.a, m.a.face, m.size, m.a.vx, m.a.vy);
            }
            self.fell(&m);
            self.passing(&m);
            // Of those that come by the handful, one has little on it.
            let tiny = m.kind == Foe::Scarab;
            let coins = if m.kind.is_boss() { 120 } else if tiny { 1 } else { 2 + (kit(m.kind).hp / 12.0) as u32 + self.rng.range(0, 3) as u32 } * if m.elite.is_some() { 2 } else { 1 };
            self.world.spray(x, y, COIN, coins, 110.0);
            let heal = worth::LEECH * self.p.has(Boon::Leech) as f32;
            if heal > 0.0 && self.p.hp > 0.0 {
                self.p.heal(heal);
            }
            if self.rng.chance(if tiny { 2 } else { 9 }) {
                self.loot.push((Loot::Potion, Actor::new(x, y, 6, 8)));
            }
        }
    }

    /// Turns a sprite into a body made of `m` and breaks it up.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn remains(&mut self, pic: &art::Pic, m: Mat, a: Actor, face: f32, scale: f32, vx: f32, vy: f32) {
        let (w, h) = ((pic.w as f32 * scale) as i32, (pic.h as f32 * scale) as i32);
        let cells: Vec<u16> = (0..w * h)
            .map(|i| {
                let (x, y) = (i % w, i / w);
                let sx = ((if face < 0.0 { w - 1 - x } else { x }) as f32 / scale) as i32;
                let c = pic.px[((y as f32 / scale) as i32 * pic.w + sx) as usize].to_le_bytes();
                // Keep the sprite's light and dark in the material's shades.
                let lum = (c[0] as u32 * 3 + c[1] as u32 * 5 + c[2] as u32 * 2) / 10;
                // What is turned to gold has some real gold in it.
                let m = if m == BRASS && (i * 7 + y) % 9 == 0 && self.p.owns(Relic::Midas) { ORE } else { m };
                if c[3] == 0 { 0 } else { cell(m, (lum / 16) as u8) }
            })
            .collect();
        let (x, y) = (a.mid().0, a.y + a.h as f32 - h as f32 / 2.0);
        let spin = vx * 0.03;
        if let Some(s) = self.world.add_body(w, h, cells, Place::at(x, y), Vector::new(vx * 0.8, vy.min(0.0) - 70.0), spin, None) {
            // Clockwork flies apart: whole, no blade could clear it out of a doorway.
            let (r, power) = if is_metal(m) { (0.75, info(m).hard) } else { (0.42, 1) };
            self.world.shatter(x, y - 1.0, h as f32 * r, power, vx * 0.4, -60.0);
            if let Some(b) = &mut self.world.bodies[s] {
                b.thrown = 60;
            }
        }
    }

    pub(crate) fn hurt(&mut self, dmg: f32, vx: f32, vy: f32) {
        let p = &mut self.p;
        if p.safe > 0 || self.state != State::Play || self.tricks.fooled {
            return;
        }
        // Shocked, everyone takes more: foes do too.
        let dmg = self.brace(dmg) * if self.p.status.shock > 0 { 1.3 } else { 1.0 };
        let p = &mut self.p;
        p.hp -= dmg;
        p.safe = 36 + worth::GHOST * p.has(Boon::Ghost);
        p.flash = 8;
        p.a.vx = vx;
        p.a.vy = vy;
        self.freeze = self.freeze.max(3);
        self.cues.push(Cue::Hurt);
        let (x, y) = p.a.mid();
        self.world.spray(x, y, BLOOD, 4, 80.0);
    }

    /// Rubble hurts whoever it lands on.
    pub(crate) fn crush(&mut self) {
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
                    let (mut vx, mut vy) = w.velocity(s as usize);
                    // What lands on the player has been stopped by now: go by
                    // how fast it came.
                    if let Some(v) = w.bodies[s as usize].as_ref().map(|b| b.before).filter(|v| spare_thrown && v.length() > vx.hypot(vy)) {
                        (vx, vy) = (v.x, v.y);
                    }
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
            let away = self.mobs[i].ghost() && (self.mobs[i].kind != Foe::Worm || self.hunt.worm.covers(a.mid().1));
            if self.mobs[i].crushed > 0 || away || !self.world.grid.holds(a.x as i32, a.y as i32, a.x as i32 + a.w, a.y as i32 + a.h, 4) {
                continue;
            }
            // The warden shrugs off its own boulders.
            if let Some((d, s, vx, vy)) = blow(&self.world, &a, false) {
                if self.mobs[i].kind == Foe::Warden && self.world.bodies[s as usize].as_ref().is_some_and(|b| b.thrown == 0 && b.prop == Some(Prop::Boulder)) {
                    continue;
                }
                self.mobs[i].crushed = 18;
                self.wound_by(i, d * 1.6 * self.p.crusher() * ruin(self.depth), vx * 0.5, vy * 0.2 - 30.0, Blow::Rubble);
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

    pub(crate) fn blast(&mut self, x: f32, y: f32, r: f32) {
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let d = (mx - x).hypot(my - y);
            if d < r * 1.5 {
                let k = 1.0 - d / (r * 1.8);
                self.wound_by(i, 45.0 * k * self.p.might() * ruin(self.depth), (mx - x).signum() * 220.0 * k, -200.0 * k, Blow::Boom);
            }
        }
        let (px, py) = self.p.a.mid();
        let d = (px - x).hypot(py - y);
        if d < r * 1.3 {
            let k = 1.0 - d / (r * 1.6);
            self.hurt(34.0 * k * if self.p.has(Boon::Sapper) > 0 { 0.3 } else { 1.0 }, (px - x).signum() * 240.0 * k, -200.0 * k);
        }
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

pub fn angle_between(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(std::f32::consts::TAU);
    d.min(std::f32::consts::TAU - d)
}
