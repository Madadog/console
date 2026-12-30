//! The game's rules: a run through the world, tick by tick, and what the player
//! and everyone else in it may do.
//! Nothing here talks to the console, so all of it runs under test.

use crate::art;
use crate::atlas::Tract;
use crate::cells::*;
use crate::gen::*;
use crate::limp::gilt;
use crate::world::*;
pub use crate::{actor::*, arms::*, foe_shots::*, foes::*, hang::*, ladder::*, machines::*, mods::*, realm::*, relics::*, shots::*, sites::*, status::*, stuck::*, trial::*};
use rapier2d::prelude::Vector;
use std::collections::BTreeMap;

/// What the player is asking for this tick.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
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
    /// Still holding that: raises a fallen friend.
    pub hold: bool,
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
    /// Into another part of the world.
    Enter,
    /// A waystone was touched.
    Stone,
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
    /// The same, but it is nobody else's business.
    Own(&'static str),
    /// Steam, a trap or a spring being wound, and a charge building up.
    Hiss(f32, f32),
    Click(f32, f32),
    Hum(f32, f32),
    /// Something was swallowed whole.
    Gulp(f32, f32),
    /// Lightning strikes here.
    Bolt(f32, f32),
    /// A beast's call, or a villager's voice, and where along the world.
    Cry(crate::beasts::Cry, f32),
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum State {
    Play,
    /// The game waits while the player picks a card.
    Choose(Pick),
    /// At a waystone, with the map open: see `Run::travel`.
    Map,
    /// On the way to another waystone: see `Run::dig`.
    Down,
    Dead,
    Won,
}

#[derive(Clone)]
pub struct Run {
    pub world: World,
    /// Makes the way to another waystone bit by bit, with `dig`, and not all at
    /// once.
    pub patient: bool,
    /// Where that is.
    pub(crate) bound: Option<(i32, i32)>,
    /// The parts of the world where things happen, and what the others keep.
    pub(crate) live: Vec<Tract>,
    pub(crate) away: BTreeMap<Tract, Nook>,
    /// What is known of the world.
    pub charts: BTreeMap<Tract, Chart>,
    pub deepest: i32,
    /// The boon now on offer.
    pub(crate) owed: Option<Pick>,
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
    /// The player's body, once they are dead.
    pub(crate) laid: Option<u32>,
    /// Those of the village, and what is kept of their business.
    pub folk: crate::folk::Folk,
    pub town: crate::town::Town,
    /// Whoever else is playing.
    pub party: crate::party::Party,
}


/// Ticks for which a body a player touched is no danger to them, and after which
/// one that is stuck in them is let through.
const MET: u8 = 20;
const LODGED: i32 = 12;

impl Run {
    /// A run from its beginning, at home and in daylight.
    pub fn new(seed: u32, class: Class) -> Run {
        Run::start(World::open(seed, Tract::START), class)
    }

    /// A run on a floor by itself.
    pub fn on(floor: Floor, class: Class) -> Run {
        Run::start(World::new(floor), class)
    }

    /// A run that begins where one arrives in this part of the world.
    pub fn start(world: World, class: Class) -> Run {
        let mut r = Run::bare(world, class);
        r.arrive();
        r
    }

    /// A run with nobody in the world yet.
    pub(crate) fn bare(world: World, class: Class) -> Run {
        let f = &world.floor;
        let (seed, depth, route) = (world.seed, f.depth, f.route);
        Run {
            world,
            patient: false,
            bound: None,
            live: Vec::new(),
            away: BTreeMap::new(),
            charts: BTreeMap::new(),
            deepest: depth,
            owed: None,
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
            view: None,
            freeze: 0,
            seed,
            rng: Rng::new(seed ^ 0xB00),
            blows: 0,
            tricks: Tricks::default(),
            lure: None,
            trial: None,
            laid: None,
            folk: Default::default(),
            town: Default::default(),
            party: Default::default(),
        }
    }

    /// Puts the player where one arrives in the part of the world that is
    /// there, and everyone else where they belong.
    pub(crate) fn arrive(&mut self) {
        let (x, y) = self.world.floor.start_pos();
        self.arrive_at((x as f32, y as f32), self.world.floor.first_view());
    }

    /// The same, with these feet and the window round this place.
    pub(crate) fn arrive_at(&mut self, (x, y): (f32, f32), view: (f32, f32)) {
        self.p.a = Actor::new(x, y, 8, 14);
        self.p.safe = 60;
        self.mobs.clear();
        self.torches.clear();
        self.loot.clear();
        self.sites.clear();
        self.machines.clear();
        self.live.clear();
        self.away.clear();
        self.hunt = Hunt::default();
        self.tricks = Tricks { ball: crate::flail::Ball::at(self.p.a.mid()), ..Tricks::default() };
        self.world.focus(view.0, view.1);
        self.world.warp_pawn(x, y - 8.0);
        self.enter();
        self.rouse(self.tract());
        self.cues.clear();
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
                self.mourn();
                self.fx.append(&mut self.world.fx);
                return;
            }
            _ => return,
        }
        let (vx, vy) = self.view.unwrap_or(self.p.a.mid());
        if self.world.late && !self.world.ready_for(vx, vy) {
            // Nothing moves until there is something to move into.
            return;
        }
        self.ticks += 1;
        self.player(inp);
        self.foes();
        self.fly();
        self.run_machines();
        self.run_trial();
        self.weather();
        self.open_air();
        self.tricks();
        let (px, py) = self.p.a.mid();
        let (vx, vy) = self.view.unwrap_or((px, py));
        if self.world.ready_for(vx, vy) {
            self.world.focus(vx, vy);
        }
        self.world.set_pawn(px, py - 1.0);
        self.shake_off();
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
        self.roam();
        self.wander();
        self.mind_folk();
        self.mind_jobs();
        self.collect();
        self.bury();
        self.settle();
        if self.p.hp <= 0.0 && !self.second_wind() {
            self.die();
        } else if inp.enter {
            self.use_what_is_here();
        }
    }

    pub(crate) fn die(&mut self) {
        self.p.hp = 0.0;
        self.state = State::Dead;
        self.cues.push(Cue::Die);
        self.drop_ball();
        self.drop_block();
        self.fall();
    }

    /// A place, someone to talk to, or the way out.
    pub(crate) fn use_what_is_here(&mut self) {
        if !self.use_site() && !self.talk() && self.at_exit() && self.exit_open() && self.is_last() {
            self.threshold();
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
            // It counts for whoever struck it last.
            self.face_seat(m.by);
            let Some(m) = self.slump(m).and_then(|m| self.regrave(m)) else { continue };
            if m.link() {
                self.burst_link(&m);
                continue;
            }
            if m.kind.tame() {
                self.game(&m);
                continue;
            }
            let (x, y) = m.a.mid();
            if m.raised() {
                self.cues.push(Cue::Kill(x, y));
                self.lay_out(&m);
                continue;
            }
            self.kills += 1;
            self.cues.push(Cue::Kill(x, y));
            self.lay_out(&m);
            self.fell(&m);
            self.tally(&m);
            self.passing(&m);
            // Of those that come by the handful, one has little on it.
            let tiny = m.kind == Foe::Scarab;
            let coins = if m.kind.is_boss() { 120 } else if tiny { 1 } else { 2 + (m.kit().hp / 12.0) as u32 + self.rng.range(0, 3) as u32 } * if m.elite.is_some() { 2 } else { 1 };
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
                match c[3] {
                    0 => 0,
                    _ if m == BRASS && self.p.owns(Relic::Midas) => gilt(i, y, (lum / 16) as u8),
                    _ => cell(m, (lum / 16) as u8),
                }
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
        p.safe = worth::SAFE + worth::GHOST * p.has(Boon::Ghost);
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
        self.crush_foes();
        self.crush_player();
    }

    /// What got stuck in the player stays behind and doesn't go where they go.
    pub(crate) fn shake_off(&mut self) {
        if self.p.hang.is_none() {
            self.world.pawn_solid(self.p.a.lodged < LODGED);
        }
    }

    /// The heaviest blow a body moving through or against `a` deals it: how
    /// hard, the body, and how fast it was.
    fn blow(w: &World, a: &Actor, spare_thrown: bool) -> Option<(f32, u8, f32, f32)> {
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
                if spare_thrown && w.bodies[s as usize].as_ref().is_none_or(|b| b.thrown > 0 || b.met > 0 || b.limb.soft()) {
                    continue;
                }
                let (mut vx, mut vy) = w.velocity(s as usize);
                // What lands on the player has been stopped by now, and what
                // they landed on has been knocked away: go by how it came.
                if let Some(v) = w.bodies[s as usize].as_ref().map(|b| b.before).filter(|_| spare_thrown) {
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
    }

    pub(crate) fn crush_foes(&mut self) {
        for i in 0..self.mobs.len() {
            let a = self.mobs[i].a;
            let away = self.mobs[i].ghost() && (self.mobs[i].kind != Foe::Worm || self.hunt.worm.covers(a.mid().1));
            if self.mobs[i].crushed > 0 || self.mobs[i].limp.lies() || away || !self.world.grid.holds(a.x as i32, a.y as i32, a.x as i32 + a.w, a.y as i32 + a.h, 4) {
                continue;
            }
            // The warden shrugs off its own boulders.
            if let Some((d, s, vx, vy)) = Run::blow(&self.world, &a, false) {
                if self.mobs[i].kind == Foe::Warden && self.world.bodies[s as usize].as_ref().is_some_and(|b| b.thrown == 0 && b.prop == Some(Prop::Boulder)) {
                    continue;
                }
                self.mobs[i].crushed = 18;
                self.wound_by(i, d * 1.6 * self.p.crusher() * ruin(self.depth), vx * 0.5, vy * 0.2 - 30.0, Blow::Rubble);
                self.world.shove(s as usize, a.mid().0, a.mid().1, -vx * 0.4, -vy * 0.4);
            }
        }
    }

    pub(crate) fn crush_player(&mut self) {
        let blow = Run::blow(&self.world, &self.p.a, true);
        // From now on it is they who push it about.
        let (x0, y0) = self.p.a.cell();
        for i in 0..(self.p.a.w + 4) * (self.p.a.h + 4) {
            let at = (x0 - 2 + i % (self.p.a.w + 4), y0 - 2 + i / (self.p.a.w + 4));
            if let Some(b) = self.world.grid.body(at.0, at.1).and_then(|s| self.world.bodies[s as usize].as_mut()) {
                b.met = MET;
            }
        }
        if self.p.safe == 0 {
            if let Some((d, s, vx, vy)) = blow {
                self.hurt(d.min(40.0), vx.clamp(-160.0, 160.0), -60.0);
                self.world.shove(s as usize, self.p.a.mid().0, self.p.a.mid().1, -vx * 0.4, -vy * 0.4);
            }
        }
    }

    pub(crate) fn blast(&mut self, x: f32, y: f32, r: f32) {
        self.blast_foes(x, y, r);
        self.blast_player(x, y, r);
    }

    pub(crate) fn blast_foes(&mut self, x: f32, y: f32, r: f32) {
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let d = (mx - x).hypot(my - y);
            if d < r * 1.5 {
                let k = 1.0 - d / (r * 1.8);
                self.wound_by(i, 45.0 * k * self.p.might() * ruin(self.depth), (mx - x).signum() * 220.0 * k, -200.0 * k, Blow::Boom);
            }
        }
    }

    pub(crate) fn blast_player(&mut self, x: f32, y: f32, r: f32) {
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
