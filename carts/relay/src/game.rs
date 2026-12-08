//! The game: player, enemies, weapons, the raycasting renderer and the HUD.

use crate::art::{self, rgb, Art, SHADES, SPR, TEX};
use crate::sfx::{self, Sfx};
use crate::world::{ray_circle, Hit, Level, Thing, FLOOR_GRATE, FLOOR_PAD, LEVELS};
use lumen_sdk::*;

pub const W: i32 = 320;
pub const H: i32 = 180;
/// tan(horizontal FOV / 2): about 74 degrees across.
const PLANE: f32 = 0.75;
const PROJ: f32 = W as f32 / 2.0 / PLANE;
const DT: f32 = 1.0 / 60.0;
const PLAYER_R: f32 = 0.3;
const MAX_HEALTH: i32 = 100;
const MAX_SHELLS: i32 = 40;
const MAX_CELLS: i32 = 200;
const PITCH_MAX: f32 = 70.0;

#[derive(Clone, Copy, PartialEq)]
enum Ammo {
    None,
    Shells,
    Cells,
}

struct WeaponDef {
    name: &'static str,
    cooldown: f32,
    pellets: u32,
    spread: f32,
    damage: i32,
    ammo: Ammo,
    kick: f32,
    sound: sfx::Patch,
}

const WEAPONS: [WeaponDef; 3] = [
    WeaponDef { name: "PULSE PISTOL", cooldown: 0.3, pellets: 1, spread: 0.008, damage: 2, ammo: Ammo::None, kick: 0.5, sound: sfx::PISTOL },
    WeaponDef { name: "SCATTERGUN", cooldown: 0.85, pellets: 8, spread: 0.11, damage: 1, ammo: Ammo::Shells, kick: 1.0, sound: sfx::SCATTER },
    WeaponDef { name: "ARC RIFLE", cooldown: 0.085, pellets: 1, spread: 0.03, damage: 1, ammo: Ammo::Cells, kick: 0.25, sound: sfx::RIFLE },
];

#[derive(Clone, Copy)]
struct Loadout {
    health: i32,
    shells: i32,
    cells: i32,
    has: [bool; 3],
    weapon: usize,
}

impl Loadout {
    const NEW: Loadout = Loadout { health: MAX_HEALTH, shells: 0, cells: 0, has: [true, false, false], weapon: 0 };
}

struct Player {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    angle: f32,
    /// Vertical look, as a horizon offset in pixels.
    pitch: f32,
    gear: Loadout,
    cooldown: f32,
    kick: f32,
    flash: f32,
    hurt: f32,
    walk: f32,
    swap: f32,
}

#[derive(Clone, Copy, PartialEq)]
enum MobState {
    Idle,
    Chase,
    Pain,
    Dead,
}

struct Mob {
    kind: Thing,
    x: f32,
    y: f32,
    hp: i32,
    state: MobState,
    timer: f32,
    cd: f32,
    anim: f32,
    attack: f32,
    strafe: f32,
}

impl Mob {
    fn radius(&self) -> f32 {
        if self.kind == Thing::Warden { 0.42 } else { 0.3 }
    }
    fn speed(&self) -> f32 {
        match self.kind {
            Thing::Drone => 1.5,
            Thing::Crawler => 3.1,
            _ => 1.0,
        }
    }
    fn alive(&self) -> bool {
        self.state != MobState::Dead
    }
}

struct Item {
    kind: Thing,
    x: f32,
    y: f32,
    taken: bool,
}

struct Orb {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    damage: i32,
    life: f32,
}

/// A short-lived flash in the world: shot impacts and orb bursts.
struct Fx {
    x: f32,
    y: f32,
    z: f32,
    t: f32,
    frame: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Title,
    Play,
    Cleared,
    Dead,
    Won,
}

struct Camera {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    px: f32,
    py: f32,
    horizon: f32,
    eye: f32,
}

/// Something to draw in the world, far to near.
struct Billboard {
    depth: f32,
    sx: f32,
    frame: usize,
    size: f32,
    z: f32,
    bright: bool,
}

pub struct Game {
    art: Art,
    sfx: Sfx,
    deck: usize,
    lv: Level,
    flow: Vec<u16>,
    flow_from: (i32, i32),
    p: Player,
    start_gear: Loadout,
    mobs: Vec<Mob>,
    items: Vec<Item>,
    orbs: Vec<Orb>,
    fx: Vec<Fx>,
    mode: Mode,
    mode_t: f32,
    level_t: f32,
    total_t: f32,
    kills: u32,
    total_kills: u32,
    msg: &'static str,
    msg_t: f32,
    sens: i32,
    invert: bool,
    show_map: bool,
    /// Don't fire until the button that grabbed the mouse is let go.
    fire_lock: bool,
    zbuf: [f32; W as usize],
    hits: Vec<Hit>,
    tops: [f32; W as usize],
    bots: [f32; W as usize],
    boards: Vec<Billboard>,
    /// The frame, built floor and ceiling first (bytes R,G,B,A).
    fb: Vec<u32>,
    floor_kinds: Vec<u8>,
    ceil_kinds: Vec<u8>,
}

fn sin(x: f32) -> f32 {
    x.sin()
}
fn cos(x: f32) -> f32 {
    x.cos()
}

/// Fog level for something `d` tiles away.
fn shade_at(d: f32) -> usize {
    ((d - 1.2) * 0.95).clamp(0.0, (SHADES - 1) as f32) as usize
}

fn rnd_f() -> f32 {
    rnd()
}

impl Game {
    pub fn new() -> Game {
        let mut g = Game {
            art: Art::new(),
            sfx: Sfx::default(),
            deck: 0,
            lv: Level::parse(&LEVELS[0]).expect("level"),
            flow: Vec::new(),
            flow_from: (-1, -1),
            p: Player {
                x: 0.0,
                y: 0.0,
                vx: 0.0,
                vy: 0.0,
                angle: 0.0,
                pitch: 0.0,
                gear: Loadout::NEW,
                cooldown: 0.0,
                kick: 0.0,
                flash: 0.0,
                hurt: 0.0,
                walk: 0.0,
                swap: 0.0,
            },
            start_gear: Loadout::NEW,
            mobs: Vec::new(),
            items: Vec::new(),
            orbs: Vec::new(),
            fx: Vec::new(),
            mode: Mode::Title,
            mode_t: 0.0,
            level_t: 0.0,
            total_t: 0.0,
            kills: 0,
            total_kills: 0,
            msg: "",
            msg_t: 0.0,
            sens: 5,
            invert: false,
            show_map: false,
            fire_lock: false,
            zbuf: [0.0; W as usize],
            hits: Vec::with_capacity(W as usize),
            tops: [0.0; W as usize],
            bots: [0.0; W as usize],
            boards: Vec::new(),
            fb: vec![0; (W * H) as usize],
            floor_kinds: Vec::new(),
            ceil_kinds: Vec::new(),
        };
        let mut buf = [0u8; 2];
        if load(&mut buf) == Some(2) {
            g.sens = (buf[0] as i32).clamp(1, 10);
            g.invert = buf[1] != 0;
        }
        g.enter(0, Loadout::NEW);
        g
    }

    fn save_settings(&self) {
        save(&[self.sens as u8, self.invert as u8]);
    }

    /// Start deck `n` with `gear`.
    fn enter(&mut self, n: usize, gear: Loadout) {
        self.deck = n;
        self.lv = Level::parse(&LEVELS[n]).expect("level");
        self.p.x = self.lv.start.0;
        self.p.y = self.lv.start.1;
        self.p.vx = 0.0;
        self.p.vy = 0.0;
        self.p.angle = LEVELS[n].angle;
        self.p.pitch = 0.0;
        self.p.gear = gear;
        self.p.cooldown = 0.0;
        self.p.hurt = 0.0;
        self.p.flash = 0.0;
        self.start_gear = gear;
        self.mobs.clear();
        self.items.clear();
        self.orbs.clear();
        self.fx.clear();
        for &(kind, x, y) in &self.lv.spawns {
            if kind.is_mob() {
                let hp = match kind {
                    Thing::Drone => 4,
                    Thing::Crawler => 3,
                    _ => 40,
                };
                let strafe = if random() & 1 == 0 { 1.0 } else { -1.0 };
                self.mobs.push(Mob { kind, x, y, hp, state: MobState::Idle, timer: 0.0, cd: 1.0, anim: rnd_f() * 4.0, attack: 0.0, strafe });
            } else {
                self.items.push(Item { kind, x, y, taken: false });
            }
        }
        self.total_kills = self.mobs.len() as u32;
        let lv = &self.lv;
        self.floor_kinds = (0..lv.w * lv.h)
            .map(|i| {
                let (x, y) = ((i % lv.w) as i32, (i / lv.w) as i32);
                let near_pad = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|&(dx, dy)| lv.floor(x + dx, y + dy) == FLOOR_PAD);
                match lv.floor(x, y) {
                    FLOOR_PAD => art::FLAT_PAD,
                    FLOOR_GRATE => art::FLAT_GRATE,
                    _ if near_pad => art::FLAT_TRIM,
                    _ => art::FLAT_FLOOR,
                }
            })
            .collect();
        self.ceil_kinds = (0..lv.w * lv.h)
            .map(|i| {
                let (x, y) = ((i % lv.w) as i32, (i / lv.w) as i32);
                if (x + y * 2) % 4 == 0 && y % 2 == 1 { art::FLAT_LIGHT } else { art::FLAT_CEIL }
            })
            .collect();
        self.kills = 0;
        self.level_t = 0.0;
        self.flow_from = (-1, -1);
        self.say(LEVELS[n].name);
    }

    fn say(&mut self, m: &'static str) {
        self.msg = m;
        self.msg_t = 2.5;
    }

    fn set_mode(&mut self, m: Mode) {
        self.mode = m;
        self.mode_t = 0.0;
    }

    /// Click, Enter or the A button.
    fn confirm() -> bool {
        mouse_pressed() & MOUSE_LEFT != 0 || keyp(keys::ENTER) || btnp(BTN_A)
    }

    // ------------------------------------------------------------- update

    pub fn update(&mut self) {
        self.sfx.tick();
        self.mode_t += DT;
        self.msg_t -= DT;
        if mouse_buttons() & MOUSE_LEFT == 0 {
            self.fire_lock = false;
        }
        match self.mode {
            Mode::Title => {
                // Attract mode: drift around the first deck.
                self.p.angle += DT * 0.15;
                if Self::confirm() {
                    self.fire_lock = true;
                    self.sfx.play(2, sfx::CLICK);
                    self.enter(0, Loadout::NEW);
                    self.total_t = 0.0;
                    self.set_mode(Mode::Play);
                    self.sfx.hum(0);
                    mouse_grab(true);
                }
            }
            Mode::Play => {
                if !mouse_grabbed() {
                    self.paused();
                } else {
                    self.play();
                }
            }
            Mode::Cleared | Mode::Dead => {
                self.p.hurt = (self.p.hurt - DT).max(0.0);
                if self.mode_t > 1.0 && Self::confirm() {
                    self.fire_lock = true;
                    mouse_grab(true);
                    if self.mode == Mode::Dead {
                        let gear = self.start_gear;
                        self.enter(self.deck, gear);
                        self.set_mode(Mode::Play);
                        self.sfx.hum(self.deck);
                    } else if self.deck + 1 < LEVELS.len() {
                        let mut gear = self.p.gear;
                        gear.health = gear.health.max(60);
                        self.enter(self.deck + 1, gear);
                        self.set_mode(Mode::Play);
                        self.sfx.hum(self.deck);
                    } else {
                        self.set_mode(Mode::Won);
                        mouse_grab(false);
                    }
                }
            }
            Mode::Won => {
                self.p.angle += DT * 0.1;
                if self.mode_t > 1.0 && Self::confirm() {
                    self.fire_lock = true;
                    self.enter(0, Loadout::NEW);
                    self.set_mode(Mode::Title);
                }
            }
        }
    }

    /// The mouse was let go: settings until the player clicks back in.
    fn paused(&mut self) {
        if keyp(b'-' as u32) || keyp(keys::LEFT) {
            self.sens = (self.sens - 1).max(1);
            self.sfx.play(2, sfx::CLICK);
            self.save_settings();
        }
        if keyp(b'=' as u32) || keyp(keys::RIGHT) {
            self.sens = (self.sens + 1).min(10);
            self.sfx.play(2, sfx::CLICK);
            self.save_settings();
        }
        if keyp(b'I' as u32) {
            self.invert = !self.invert;
            self.sfx.play(2, sfx::CLICK);
            self.save_settings();
        }
        if keyp(b'T' as u32) {
            self.sfx.hum_off();
            self.enter(0, Loadout::NEW);
            self.set_mode(Mode::Title);
            return;
        }
        if Self::confirm() {
            self.fire_lock = true;
            mouse_grab(true);
        }
    }

    fn play(&mut self) {
        self.level_t += DT;
        self.total_t += DT;
        self.look_and_move();
        self.weapons();
        self.pickups();
        self.think();
        self.move_orbs();
        self.fx.retain_mut(|f| {
            f.t -= DT;
            f.t > 0.0
        });
        let p = &mut self.p;
        p.hurt = (p.hurt - DT * 1.5).max(0.0);
        p.flash = (p.flash - DT * 12.0).max(0.0);
        p.kick = (p.kick - DT * 5.0).max(0.0);
        p.swap = (p.swap - DT * 4.0).max(0.0);
        if keyp(keys::TAB) {
            self.show_map = !self.show_map;
        }

        if self.lv.floor(self.p.x as i32, self.p.y as i32) == FLOOR_PAD {
            let warden = self.mobs.iter().any(|m| m.kind == Thing::Warden && m.alive());
            if LEVELS[self.deck].gate && warden {
                if self.msg_t < 0.0 {
                    self.say("LIFT LOCKED: DESTROY THE WARDEN");
                    self.sfx.play(2, sfx::LOCKED);
                }
            } else {
                self.set_mode(Mode::Cleared);
                self.sfx.hum_off();
                self.sfx.play(2, sfx::CLEAR);
            }
        }
    }

    fn look_and_move(&mut self) {
        let p = &mut self.p;
        let (mdx, mdy) = mouse_delta();
        let turn = 0.0004 * self.sens as f32;
        p.angle += mdx * turn;
        let flip = if self.invert { -1.0 } else { 1.0 };
        p.pitch = (p.pitch - mdy * turn * PROJ * flip).clamp(-PITCH_MAX, PITCH_MAX);
        // Keyboard look for those without a mouse.
        if key(keys::LEFT) {
            p.angle -= 2.6 * DT;
        }
        if key(keys::RIGHT) {
            p.angle += 2.6 * DT;
        }
        if key(keys::PAGE_UP) {
            p.pitch = (p.pitch + 120.0 * DT).min(PITCH_MAX);
        }
        if key(keys::PAGE_DOWN) {
            p.pitch = (p.pitch - 120.0 * DT).max(-PITCH_MAX);
        }
        if key(keys::END) {
            p.pitch *= 0.8;
        }
        let (dx, dy) = (cos(p.angle), sin(p.angle));
        let mut fwd: f32 = 0.0;
        let mut side: f32 = 0.0;
        if key(b'W' as u32) || key(keys::UP) {
            fwd += 1.0;
        }
        if key(b'S' as u32) || key(keys::DOWN) {
            fwd -= 1.0;
        }
        if key(b'D' as u32) {
            side += 1.0;
        }
        if key(b'A' as u32) {
            side -= 1.0;
        }
        let len = (fwd * fwd + side * side).sqrt();
        let speed = if key(keys::SHIFT) { 5.0 } else { 3.2 };
        let (mut tx, mut ty) = (0.0, 0.0);
        if len > 0.0 {
            tx = (dx * fwd - dy * side) / len * speed;
            ty = (dy * fwd + dx * side) / len * speed;
        }
        let k = (14.0 * DT).min(1.0);
        p.vx += (tx - p.vx) * k;
        p.vy += (ty - p.vy) * k;
        let (nx, ny) = self.lv.slide(p.x, p.y, p.vx * DT, p.vy * DT, PLAYER_R);
        let moved = ((nx - p.x).powi(2) + (ny - p.y).powi(2)).sqrt();
        p.x = nx;
        p.y = ny;
        p.walk += moved * 2.2;
    }

    fn weapons(&mut self) {
        let g = &mut self.p.gear;
        let mut want = None;
        for (i, k) in b"123".iter().enumerate() {
            if keyp(*k as u32) {
                want = Some(i);
            }
        }
        let wheel = mouse_wheel();
        let cycle = if keyp(b'Q' as u32) || wheel < 0 { 1 } else if wheel > 0 { 2 } else { 0 };
        if cycle != 0 {
            let mut w = g.weapon;
            for _ in 0..3 {
                w = (w + cycle) % 3;
                if g.has[w] {
                    break;
                }
            }
            want = Some(w);
        }
        if let Some(w) = want {
            if g.has[w] && w != g.weapon {
                g.weapon = w;
                self.p.swap = 1.0;
                self.p.cooldown = self.p.cooldown.max(0.2);
                self.sfx.play(0, sfx::SWITCH);
            }
        }

        self.p.cooldown -= DT;
        let trigger = (mouse_buttons() & MOUSE_LEFT != 0 && !self.fire_lock) || key(keys::CTRL) || btn(BTN_A);
        if !trigger || self.p.cooldown > 0.0 {
            return;
        }
        let w = &WEAPONS[self.p.gear.weapon];
        let g = &mut self.p.gear;
        let ammo = match w.ammo {
            Ammo::None => None,
            Ammo::Shells => Some(&mut g.shells),
            Ammo::Cells => Some(&mut g.cells),
        };
        if let Some(a) = ammo {
            if *a <= 0 {
                self.p.cooldown = 0.4;
                self.sfx.play(0, sfx::EMPTY);
                // Fall back to the pistol.
                g.weapon = 0;
                self.p.swap = 1.0;
                return;
            }
            *a -= 1;
        }
        self.p.cooldown = w.cooldown;
        self.p.kick = w.kick;
        self.p.flash = 1.0;
        self.sfx.play(0, w.sound);
        for i in 0..w.pellets {
            let even = if w.pellets > 1 { (i as f32 / (w.pellets - 1) as f32) * 2.0 - 1.0 } else { 0.0 };
            let a = self.p.angle + (even * 0.8 + (rnd_f() - 0.5) * 0.6) * w.spread;
            self.hitscan(cos(a), sin(a), w.damage);
        }
        self.alert_near(11);
    }

    /// Fire one ray from the player along unit (dx, dy).
    fn hitscan(&mut self, dx: f32, dy: f32, damage: i32) {
        let (ox, oy) = (self.p.x, self.p.y);
        let wall = self.lv.cast(ox, oy, dx, dy).dist;
        let mut best: Option<(usize, f32)> = None;
        for (i, m) in self.mobs.iter().enumerate() {
            if !m.alive() {
                continue;
            }
            if let Some(d) = ray_circle(ox, oy, dx, dy, m.x, m.y, m.radius()) {
                if d < wall && best.is_none_or(|b| d < b.1) {
                    best = Some((i, d));
                }
            }
        }
        // Where the shot lands vertically follows the view's pitch.
        let z_at = |d: f32| (0.5 + self.p.pitch / PROJ * d).clamp(0.05, 0.95);
        match best {
            Some((i, d)) => {
                let z = if self.mobs[i].kind == Thing::Drone { 0.55 } else { z_at(d).min(0.6) };
                self.fx.push(Fx { x: ox + dx * (d - 0.05), y: oy + dy * (d - 0.05), z, t: 0.12, frame: art::PUFF });
                self.hurt_mob(i, damage);
            }
            None => {
                let d = wall - 0.04;
                self.fx.push(Fx { x: ox + dx * d, y: oy + dy * d, z: z_at(wall), t: 0.1, frame: art::SPARK });
            }
        }
    }

    fn hurt_mob(&mut self, i: usize, damage: i32) {
        let pan = self.pan_of(self.mobs[i].x, self.mobs[i].y);
        let m = &mut self.mobs[i];
        m.hp -= damage;
        if m.state == MobState::Idle {
            m.state = MobState::Chase;
        }
        if m.hp <= 0 {
            m.state = MobState::Dead;
            m.timer = 0.0;
            self.kills += 1;
            self.sfx.play_at(1, sfx::MOB_DIE, pan, 1.0);
            // Drones drop what they carry.
            if m.kind == Thing::Drone && random().is_multiple_of(3) {
                self.items.push(Item { kind: Thing::Cells, x: m.x, y: m.y, taken: false });
            }
        } else {
            let stagger = match m.kind {
                Thing::Warden => random().is_multiple_of(6),
                _ => true,
            };
            if stagger {
                m.state = MobState::Pain;
                m.timer = 0.18;
            }
            if !self.sfx.busy(1) {
                self.sfx.play_at(1, sfx::MOB_PAIN, pan, 0.8);
            }
        }
    }

    /// Wake every enemy within `steps` cells' walk of the player.
    fn alert_near(&mut self, steps: u16) {
        self.update_flow();
        for m in &mut self.mobs {
            if m.state == MobState::Idle {
                let i = (m.y as usize) * self.lv.w + m.x as usize;
                if self.flow.get(i).is_some_and(|&d| d <= steps) {
                    m.state = MobState::Chase;
                }
            }
        }
    }

    fn update_flow(&mut self) {
        let cell = (self.p.x as i32, self.p.y as i32);
        if cell != self.flow_from {
            self.flow_from = cell;
            self.lv.flow(cell.0, cell.1, &mut self.flow);
        }
    }

    fn pickups(&mut self) {
        let (px, py) = (self.p.x, self.p.y);
        for i in 0..self.items.len() {
            let it = &self.items[i];
            if it.taken || (it.x - px).powi(2) + (it.y - py).powi(2) > 0.5 * 0.5 {
                continue;
            }
            let g = &mut self.p.gear;
            let (msg, weapon) = match it.kind {
                Thing::Medkit if g.health < MAX_HEALTH => {
                    g.health = (g.health + 30).min(MAX_HEALTH);
                    ("+30 INTEGRITY", false)
                }
                Thing::Shells if g.shells < MAX_SHELLS => {
                    g.shells = (g.shells + 8).min(MAX_SHELLS);
                    ("+8 SHELLS", false)
                }
                Thing::Cells if g.cells < MAX_CELLS => {
                    g.cells = (g.cells + 40).min(MAX_CELLS);
                    ("+40 CELLS", false)
                }
                Thing::Scattergun => {
                    g.has[1] = true;
                    g.shells = (g.shells + 10).min(MAX_SHELLS);
                    g.weapon = 1;
                    ("SCATTERGUN  [2]", true)
                }
                Thing::Rifle => {
                    g.has[2] = true;
                    g.cells = (g.cells + 60).min(MAX_CELLS);
                    g.weapon = 2;
                    ("ARC RIFLE  [3]", true)
                }
                _ => continue,
            };
            self.items[i].taken = true;
            if weapon {
                self.p.swap = 1.0;
            }
            self.say(msg);
            self.sfx.play(2, if weapon { sfx::WEAPON } else { sfx::PICKUP });
        }
    }

    /// Stereo position of a point relative to the view, -1..1.
    fn pan_of(&self, x: f32, y: f32) -> f32 {
        let (rx, ry) = (x - self.p.x, y - self.p.y);
        let d = (rx * rx + ry * ry).sqrt().max(0.01);
        let right = (-sin(self.p.angle) * rx + cos(self.p.angle) * ry) / d;
        right * 0.8
    }

    fn gain_of(&self, x: f32, y: f32) -> f32 {
        let d = ((x - self.p.x).powi(2) + (y - self.p.y).powi(2)).sqrt();
        (1.4 / (1.0 + d * 0.15)).min(1.0)
    }

    fn think(&mut self) {
        self.update_flow();
        let (px, py) = (self.p.x, self.p.y);
        let mut bites = 0;
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            if !m.alive() {
                self.mobs[i].timer += DT;
                continue;
            }
            let (dx, dy) = (px - m.x, py - m.y);
            let dist = (dx * dx + dy * dy).sqrt().max(0.001);
            let sees = dist < 16.0 && self.lv.sees(m.x, m.y, px, py);
            let (pan, gain) = (self.pan_of(m.x, m.y), self.gain_of(m.x, m.y));

            let m = &mut self.mobs[i];
            m.anim += DT;
            m.attack = (m.attack - DT).max(0.0);
            m.cd -= DT;
            match m.state {
                MobState::Idle => {
                    if sees && dist < 13.0 {
                        m.state = MobState::Chase;
                        m.cd = 0.6 + rnd_f() * 0.6;
                        let p = match m.kind {
                            Thing::Drone => sfx::ALERT_DRONE,
                            Thing::Crawler => sfx::ALERT_CRAWLER,
                            _ => sfx::ALERT_WARDEN,
                        };
                        self.sfx.play_at(1, p, pan, gain);
                    }
                    continue;
                }
                MobState::Pain => {
                    m.timer -= DT;
                    if m.timer <= 0.0 {
                        m.state = MobState::Chase;
                    }
                    continue;
                }
                _ => {}
            }

            // Attack.
            let (ux, uy) = (dx / dist, dy / dist);
            match m.kind {
                Thing::Drone if sees && dist < 11.0 && m.cd <= 0.0 => {
                    m.cd = 1.5 + rnd_f() * 1.3;
                    m.attack = 0.35;
                    self.orbs.push(Orb { x: m.x + ux * 0.35, y: m.y + uy * 0.35, vx: ux * 5.0, vy: uy * 5.0, damage: 8, life: 4.0 });
                    self.sfx.play_at(1, sfx::ORB, pan, gain);
                }
                Thing::Crawler if dist < 0.85 && m.cd <= 0.0 => {
                    m.cd = 0.8;
                    m.attack = 0.3;
                    self.sfx.play_at(1, sfx::BITE, pan, gain);
                    bites += 9;
                }
                Thing::Warden if sees && dist < 16.0 && m.cd <= 0.0 => {
                    m.cd = 1.7 + rnd_f() * 0.6;
                    m.attack = 0.5;
                    for k in [-1.0f32, 0.0, 1.0] {
                        let a = uy.atan2(ux) + k * 0.16;
                        let (c, s) = (cos(a), sin(a));
                        self.orbs.push(Orb { x: m.x + c * 0.5, y: m.y + s * 0.5, vx: c * 6.0, vy: s * 6.0, damage: 12, life: 4.0 });
                    }
                    self.sfx.play_at(1, sfx::WARDEN_FIRE, pan, gain);
                }
                _ => {}
            }
            let m = &mut self.mobs[i];
            if m.attack > 0.0 && m.kind != Thing::Crawler {
                continue;
            }

            // Move: straight at the player when in view, else down the flow field.
            let (mut mx, mut my) = (0.0, 0.0);
            if sees {
                match m.kind {
                    Thing::Drone if dist < 3.5 => (mx, my) = (-ux, -uy),
                    Thing::Drone if dist < 8.0 => {
                        if random().is_multiple_of(120) {
                            m.strafe = -m.strafe;
                        }
                        (mx, my) = (-uy * m.strafe, ux * m.strafe);
                    }
                    Thing::Warden if dist < 4.5 => {}
                    Thing::Crawler if dist < 0.6 => {}
                    _ => (mx, my) = (ux, uy),
                }
            } else {
                let (cx, cy) = (m.x as i32, m.y as i32);
                let w = self.lv.w;
                let at = |x: i32, y: i32| self.flow.get(y as usize * w + x as usize).copied().unwrap_or(u16::MAX);
                let mut best = (at(cx, cy), cx, cy);
                for (nx, ny) in [(cx + 1, cy), (cx - 1, cy), (cx, cy + 1), (cx, cy - 1)] {
                    let d = at(nx, ny);
                    if d < best.0 {
                        best = (d, nx, ny);
                    }
                }
                if best.0 != u16::MAX {
                    let (tx, ty) = (best.1 as f32 + 0.5 - m.x, best.2 as f32 + 0.5 - m.y);
                    let l = (tx * tx + ty * ty).sqrt();
                    if l > 0.05 {
                        (mx, my) = (tx / l, ty / l);
                    }
                }
            }
            let step = m.speed() * DT;
            let r = m.radius();
            let (nx, ny) = self.lv.slide(m.x, m.y, mx * step, my * step, r);
            let m = &mut self.mobs[i];
            m.x = nx;
            m.y = ny;
        }

        if bites > 0 {
            self.damage(bites);
        }

        // Keep enemies from stacking up, and off the player.
        for i in 0..self.mobs.len() {
            if !self.mobs[i].alive() {
                continue;
            }
            for j in i + 1..self.mobs.len() {
                if !self.mobs[j].alive() {
                    continue;
                }
                let (a, b) = (&self.mobs[i], &self.mobs[j]);
                let (dx, dy) = (b.x - a.x, b.y - a.y);
                let min = a.radius() + b.radius();
                let d2 = dx * dx + dy * dy;
                if d2 < min * min && d2 > 1e-6 {
                    let d = d2.sqrt();
                    let push = (min - d) * 0.5 / d;
                    let (ax, ay, ar) = (a.x, a.y, a.radius());
                    let (bx, by, br) = (b.x, b.y, b.radius());
                    let na = self.lv.slide(ax, ay, -dx * push, -dy * push, ar);
                    let nb = self.lv.slide(bx, by, dx * push, dy * push, br);
                    (self.mobs[i].x, self.mobs[i].y) = na;
                    (self.mobs[j].x, self.mobs[j].y) = nb;
                }
            }
            let m = &self.mobs[i];
            let (dx, dy) = (m.x - px, m.y - py);
            let min = m.radius() + PLAYER_R;
            let d2 = dx * dx + dy * dy;
            if d2 < min * min && d2 > 1e-6 {
                let d = d2.sqrt();
                let push = (min - d) / d;
                let (x, y, r) = (m.x, m.y, m.radius());
                (self.mobs[i].x, self.mobs[i].y) = self.lv.slide(x, y, dx * push, dy * push, r);
            }
        }
    }

    fn move_orbs(&mut self) {
        let (px, py) = (self.p.x, self.p.y);
        let mut hits = 0;
        let lv = &self.lv;
        let fx = &mut self.fx;
        self.orbs.retain_mut(|o| {
            o.x += o.vx * DT;
            o.y += o.vy * DT;
            o.life -= DT;
            if lv.solid(o.x, o.y) || o.life <= 0.0 {
                fx.push(Fx { x: o.x - o.vx * DT, y: o.y - o.vy * DT, z: 0.5, t: 0.15, frame: art::PUFF });
                return false;
            }
            if (o.x - px).powi(2) + (o.y - py).powi(2) < 0.32 * 0.32 {
                hits += o.damage;
                return false;
            }
            true
        });
        if hits > 0 {
            self.damage(hits);
        }
    }

    fn damage(&mut self, n: i32) {
        if self.mode != Mode::Play {
            return;
        }
        let g = &mut self.p.gear;
        g.health -= n;
        self.p.hurt = (self.p.hurt + n as f32 / 20.0 + 0.3).min(1.0);
        if g.health <= 0 {
            g.health = 0;
            self.set_mode(Mode::Dead);
            self.sfx.hum_off();
            self.sfx.play(2, sfx::DEATH);
        } else {
            self.sfx.play(2, sfx::HURT);
        }
    }

    // --------------------------------------------------------------- draw

    fn camera(&self) -> Camera {
        let (dx, dy) = (cos(self.p.angle), sin(self.p.angle));
        let bob = if self.mode == Mode::Play { sin(self.p.walk) * 0.018 } else { 0.0 };
        let eye = match self.mode {
            Mode::Dead => (0.5 - self.mode_t * 0.5).max(0.12),
            _ => 0.5 + bob,
        };
        Camera { x: self.p.x, y: self.p.y, dx, dy, px: -dy * PLANE, py: dx * PLANE, horizon: H as f32 / 2.0 + self.p.pitch, eye }
    }

    pub fn draw(&mut self) {
        let cam = self.camera();
        self.render(&cam);
        match self.mode {
            Mode::Title => self.draw_title(),
            Mode::Play => {
                self.draw_weapon();
                self.draw_hud();
                if !mouse_grabbed() {
                    self.draw_pause();
                }
            }
            Mode::Cleared => {
                self.draw_hud();
                self.draw_cleared();
            }
            Mode::Dead => {
                self.draw_hud();
                self.draw_dead();
            }
            Mode::Won => self.draw_won(),
        }
    }

    fn render(&mut self, c: &Camera) {
        // Walls first, into the depth buffer, so the floor and ceiling can
        // skip rows the walls cover entirely.
        self.hits.clear();
        let mut min_bot = f32::MAX;
        let mut max_top = f32::MIN;
        for x in 0..W as usize {
            let k = 2.0 * (x as f32 + 0.5) / W as f32 - 1.0;
            let hit = self.lv.cast(c.x, c.y, c.dx + c.px * k, c.dy + c.py * k);
            let d = hit.dist.max(0.02);
            let line = PROJ / d;
            let top = c.horizon - line * (1.0 - c.eye);
            let bot = c.horizon + line * c.eye;
            self.zbuf[x] = d;
            self.tops[x] = top;
            self.bots[x] = bot;
            min_bot = min_bot.min(bot);
            max_top = max_top.max(top);
            self.hits.push(hit);
        }
        self.planes(c, min_bot, max_top);
        for x in 0..W as usize {
            let hit = self.hits[x];
            let s = (shade_at(self.zbuf[x]) + hit.side as usize * 2).min(SHADES - 1);
            let u = ((hit.u * TEX as f32) as i32).clamp(0, TEX as i32 - 1);
            let top = self.tops[x].round() as i32;
            let h = (self.bots[x].round() as i32 - top).max(1);
            let ptr = self.art.walls.ptr(hit.tex as usize, s);
            unsafe { sys::blit_ex(ptr, 32, TEX as i32, u, 0, 1, TEX as i32, x as i32, top, 1, h, 0) };
        }
        self.draw_billboards(c);
    }

    /// Floor and ceiling, a pixel at a time, into the frame buffer. Rows
    /// that walls cover entirely are skipped (`min_bot`, `max_top`).
    fn planes(&mut self, c: &Camera, min_bot: f32, max_top: f32) {
        const T: usize = TEX * TEX;
        let tex = self.art.flats.raw();
        let frames = self.art.flats.frames;
        let fog = art::fogged(rgb(0, 0, 0), SHADES - 1).to_be();
        let (w, h) = (self.lv.w, self.lv.h);
        for y in 0..H {
            let yc = y as f32 + 0.5;
            let (dist, kinds) = if yc < c.horizon {
                if y as f32 >= max_top {
                    continue;
                }
                ((1.0 - c.eye) * PROJ / (c.horizon - yc), &self.ceil_kinds)
            } else {
                if (y + 1) as f32 <= min_bot {
                    continue;
                }
                (c.eye * PROJ / (yc - c.horizon), &self.floor_kinds)
            };
            let row = &mut self.fb[(y * W) as usize..((y + 1) * W) as usize];
            let s = shade_at(dist);
            if s >= SHADES - 1 {
                row.fill(fog);
                continue;
            }
            // Glowing flats (lights, the lift pad) fade much less.
            let base = s * frames * T;
            let glow = (s / 3) * frames * T;
            // Walk across the row in 16.16 fixed point.
            let sx = dist * 2.0 * c.px / W as f32;
            let sy = dist * 2.0 * c.py / W as f32;
            let mut fx = ((c.x + dist * (c.dx - c.px) + sx * 0.5) * 65536.0) as i32;
            let mut fy = ((c.y + dist * (c.dy - c.py) + sy * 0.5) * 65536.0) as i32;
            let (dfx, dfy) = ((sx * 65536.0) as i32, (sy * 65536.0) as i32);
            for px in row.iter_mut() {
                let (cx, cy) = ((fx >> 16) as usize, (fy >> 16) as usize);
                *px = if cx < w && cy < h {
                    let k = kinds[cy * w + cx];
                    let b = if k >= art::FLAT_EMISSIVE { glow } else { base };
                    let t = (((fy >> 10) & 63) * 64 + ((fx >> 10) & 63)) as usize;
                    tex[b + k as usize * T + t]
                } else {
                    fog
                };
                fx = fx.wrapping_add(dfx);
                fy = fy.wrapping_add(dfy);
            }
        }
        unsafe { sys::fb_write(self.fb.as_ptr() as *const u8) };
    }

    fn draw_billboards(&mut self, c: &Camera) {
        let mut boards = std::mem::take(&mut self.boards);
        boards.clear();
        let mut add = |x: f32, y: f32, frame: usize, size: f32, z: f32, bright: bool| {
            let (rx, ry) = (x - c.x, y - c.y);
            let depth = c.dx * rx + c.dy * ry;
            if depth < 0.12 {
                return;
            }
            let side = (c.dx * ry - c.dy * rx) / PLANE;
            boards.push(Billboard { depth, sx: W as f32 / 2.0 * (1.0 + side / depth), frame, size, z, bright });
        };
        let t = self.level_t;
        for m in &self.mobs {
            let walk = (m.anim * if m.kind == Thing::Crawler { 8.0 } else { 3.0 }) as usize % 2;
            let (base, size, z) = match m.kind {
                Thing::Drone => (art::DRONE, 0.62, 0.32 + sin(m.anim * 2.0) * 0.04),
                Thing::Crawler => (art::CRAWLER, 0.6, 0.0),
                _ => (art::WARDEN, 1.25, 0.0),
            };
            let frame = match m.state {
                MobState::Dead => base + 4,
                MobState::Pain => base + 3,
                _ if m.attack > 0.0 => base + 2,
                MobState::Idle if m.kind != Thing::Drone => base,
                _ => base + walk,
            };
            let z = if m.state == MobState::Dead { 0.0 } else { z };
            add(m.x, m.y, frame, size, z, false);
        }
        for it in self.items.iter().filter(|i| !i.taken) {
            let frame = match it.kind {
                Thing::Medkit => art::MEDKIT,
                Thing::Shells => art::SHELLS,
                Thing::Cells => art::CELLS,
                Thing::Scattergun => art::SCATTER,
                _ => art::RIFLE,
            };
            add(it.x, it.y, frame, 0.5, 0.02 + (sin(t * 3.0 + it.x) * 0.5 + 0.5) * 0.03, false);
        }
        for o in &self.orbs {
            add(o.x, o.y, art::ORB, 0.4, 0.3, true);
        }
        for f in &self.fx {
            // Shrink impacts right in front of the camera so they don't fill the screen.
            let d = ((f.x - c.x).powi(2) + (f.y - c.y).powi(2)).sqrt();
            let size = 0.35 * (d / 1.2).clamp(0.3, 1.0);
            add(f.x, f.y, f.frame, size, f.z - size / 2.0, true);
        }
        boards.sort_by(|a, b| b.depth.partial_cmp(&a.depth).unwrap_or(core::cmp::Ordering::Equal));
        for b in &boards {
            let px = PROJ * b.size / b.depth;
            let w = px.round().max(1.0) as i32;
            let left = (b.sx - px / 2.0).round() as i32;
            let bottom = c.horizon + PROJ * (c.eye - b.z) / b.depth;
            let top = (bottom - px).round() as i32;
            let s = if b.bright { 0 } else { shade_at(b.depth) };
            let ptr = self.art.sprites.ptr(b.frame, s);
            if b.bright {
                blend(Blend::Add);
            }
            let (x0, x1) = (left.max(0), (left + w).min(W));
            let mut x = x0;
            while x < x1 {
                if b.depth >= self.zbuf[x as usize] {
                    x += 1;
                    continue;
                }
                // One blit per column the sprite is visible in.
                let u = ((x - left) * SPR as i32 / w).clamp(0, SPR as i32 - 1);
                unsafe { sys::blit_ex(ptr, 32, SPR as i32, u, 0, 1, SPR as i32, x, top, 1, w, 0) };
                x += 1;
            }
            if b.bright {
                blend(Blend::Alpha);
            }
        }
        self.boards = boards;
    }

    fn draw_weapon(&self) {
        let p = &self.p;
        let moving = (p.vx * p.vx + p.vy * p.vy).sqrt() / 3.2;
        let bx = (sin(p.walk * 0.5) * 6.0 * moving) as i32;
        let by = ((cos(p.walk) * 0.5 + 0.5) * 4.0 * moving) as i32 + (p.kick * 8.0) as i32 + (p.swap * 40.0) as i32;
        let cx = W / 2 + 46 + bx;
        let base = H + by;
        let steel = rgb(84, 90, 102);
        let dark = rgb(40, 43, 50);
        let hi = rgb(150, 158, 172);
        let muzzle = match p.gear.weapon {
            0 => {
                // Seen from behind and to the right: it narrows towards the muzzle.
                polyfill(&[[cx - 4, base], [cx + 26, base], [cx + 18, base - 30], [cx + 2, base - 30]], dark);
                polyfill(&[[cx - 12, base - 26], [cx + 22, base - 26], [cx + 12, base - 62], [cx - 6, base - 62]], steel);
                polyfill(&[[cx - 6, base - 62], [cx + 12, base - 62], [cx + 9, base - 72], [cx - 3, base - 72]], hi);
                polyfill(&[[cx - 10, base - 34], [cx + 20, base - 34], [cx + 18, base - 40], [cx - 8, base - 40]], rgb(60, 200, 255));
                rectfill(cx - 1, base - 76, 8, 5, rgb(30, 34, 40));
                rectfill(cx + 1, base - 75, 4, 3, rgb(140, 230, 255));
                line(cx - 6, base - 61, cx - 11, base - 27, rgb(120, 128, 140));
                (cx + 3, base - 76)
            }
            1 => {
                polyfill(&[[cx - 14, base], [cx + 22, base], [cx + 12, base - 40], [cx - 6, base - 40]], rgb(110, 66, 32));
                rrectfill(cx - 14, base - 58, 28, 22, 3, steel);
                rectfill(cx - 12, base - 56, 24, 2, hi);
                rrectfill(cx - 11, base - 82, 10, 26, 2, dark);
                rrectfill(cx + 1, base - 82, 10, 26, 2, dark);
                rectfill(cx - 9, base - 82, 6, 2, rgb(10, 10, 12));
                rectfill(cx + 3, base - 82, 6, 2, rgb(10, 10, 12));
                (cx, base - 86)
            }
            _ => {
                rrectfill(cx - 12, base - 50, 24, 50, 3, dark);
                rrectfill(cx - 9, base - 88, 18, 40, 2, steel);
                rectfill(cx - 7, base - 86, 14, 2, hi);
                let glow = if p.flash > 0.0 { rgb(200, 250, 255) } else { rgb(60, 200, 255) };
                for k in 0..4 {
                    rectfill(cx - 10, base - 80 + k * 8, 20, 3, glow);
                }
                (cx, base - 92)
            }
        };
        if p.flash > 0.0 {
            blend(Blend::Add);
            let r = (p.flash * 10.0) as i32 + 3;
            let col = if p.gear.weapon == 2 { rgba(80, 200, 255, 200) } else { rgba(255, 170, 60, 220) };
            circfill(muzzle.0, muzzle.1, r, col);
            circfill(muzzle.0, muzzle.1, r / 2, rgba(255, 255, 230, 255));
            blend(Blend::Alpha);
        }
    }

    fn draw_hud(&self) {
        let g = &self.p.gear;
        // Crosshair.
        let (cx, cy) = (W / 2, H / 2);
        let ch = rgba(255, 255, 255, 190);
        rectfill(cx - 6, cy, 4, 1, ch);
        rectfill(cx + 3, cy, 4, 1, ch);
        rectfill(cx, cy - 6, 1, 4, ch);
        rectfill(cx, cy + 3, 1, 4, ch);

        if self.p.hurt > 0.0 {
            let a = (self.p.hurt * 140.0) as u8;
            rectfill(0, 0, W, H, rgba(200, 20, 20, a / 2));
            for k in 0..6 {
                let a = (a as i32 * (6 - k) / 6) as u8;
                rect(k, k, W - 2 * k, H - 2 * k, rgba(255, 30, 30, a));
            }
        }

        // Health.
        let hc = if g.health > 50 {
            rgb(120, 240, 160)
        } else if g.health > 25 {
            rgb(250, 200, 60)
        } else if frame() % 30 < 15 {
            rgb(255, 70, 60)
        } else {
            rgb(160, 40, 40)
        };
        rrectfill(4, H - 22, 74, 18, 3, rgba(0, 0, 0, 150));
        rectfill(9, H - 16, 7, 3, hc);
        rectfill(11, H - 18, 3, 7, hc);
        font(FONT_8X8, 1);
        text!(20, H - 17, hc, "{:>3}", g.health);
        rectfill(46, H - 15, 28, 4, rgba(255, 255, 255, 40));
        rectfill(46, H - 15, (28 * g.health / MAX_HEALTH).max(0), 4, hc);

        // Weapon and ammo.
        let w = &WEAPONS[g.weapon];
        rrectfill(W - 96, H - 22, 92, 18, 3, rgba(0, 0, 0, 150));
        font(FONT_MICRO, 1);
        text(w.name, W - 92, H - 20, rgb(170, 180, 200));
        for k in 0..3 {
            let col = if k == g.weapon {
                rgb(255, 255, 255)
            } else if g.has[k] {
                rgb(110, 120, 140)
            } else {
                rgb(45, 50, 60)
            };
            text!(W - 30 + k as i32 * 8, H - 20, col, "{}", k + 1);
        }
        font(FONT_8X8, 1);
        match w.ammo {
            Ammo::None => text("--", W - 92, H - 13, rgb(170, 180, 200)),
            Ammo::Shells => text!(W - 92, H - 13, if g.shells > 0 { rgb(255, 180, 90) } else { rgb(255, 70, 60) }, "{}", g.shells),
            Ammo::Cells => text!(W - 92, H - 13, if g.cells > 0 { rgb(120, 210, 255) } else { rgb(255, 70, 60) }, "{}", g.cells),
        };

        // Kills and message.
        font(FONT_MICRO, 1);
        text!(W - 58, 4, rgb(170, 180, 200), "KILLS {}/{}", self.kills, self.total_kills);
        if self.msg_t > 0.0 && self.mode == Mode::Play {
            let a = (self.msg_t.min(1.0) * 255.0) as u8;
            font(FONT_8X8, 1);
            let tw = text_width(self.msg);
            rectfill(W / 2 - tw / 2 - 3, 21, tw + 6, 12, rgba(0, 0, 0, a / 2));
            text(self.msg, W / 2 - tw / 2, 23, rgba(255, 240, 200, a));
        }
        font(FONT_8X8, 1);
        if self.show_map {
            self.draw_map();
        }
    }

    fn draw_map(&self) {
        let s = 3;
        let (ox, oy) = (4, 4);
        rectfill(ox - 1, oy - 1, self.lv.w as i32 * s + 2, self.lv.h as i32 * s + 2, rgba(0, 0, 0, 160));
        for y in 0..self.lv.h as i32 {
            for x in 0..self.lv.w as i32 {
                let w = self.lv.wall(x, y);
                if w != 0 {
                    rectfill(ox + x * s, oy + y * s, s, s, rgba(120, 130, 150, 200));
                } else if self.lv.floor(x, y) == FLOOR_PAD {
                    rectfill(ox + x * s, oy + y * s, s, s, rgba(80, 230, 140, 220));
                }
            }
        }
        for m in self.mobs.iter().filter(|m| m.alive() && m.state != MobState::Idle) {
            rectfill(ox + (m.x * s as f32) as i32 - 1, oy + (m.y * s as f32) as i32 - 1, 2, 2, rgb(255, 80, 70));
        }
        let (px, py) = (ox as f32 + self.p.x * s as f32, oy as f32 + self.p.y * s as f32);
        line(px as i32, py as i32, (px + cos(self.p.angle) * 6.0) as i32, (py + sin(self.p.angle) * 6.0) as i32, rgb(255, 255, 255));
        rectfill(px as i32 - 1, py as i32 - 1, 3, 3, rgb(255, 230, 120));
    }

    fn panel(&self, h: i32) -> i32 {
        rectfill(0, 0, W, H, rgba(0, 0, 0, 130));
        let y = (H - h) / 2;
        rrectfill(40, y, W - 80, h, 4, rgba(8, 10, 18, 220));
        rrect(40, y, W - 80, h, 4, rgba(120, 140, 180, 160));
        y
    }

    fn draw_pause(&self) {
        let y = self.panel(96);
        font(FONT_8X8, 2);
        text_centered("PAUSED", W / 2, y + 8, rgb(255, 255, 255));
        font(FONT_8X8, 1);
        let blink = frame() % 60 < 40;
        if blink {
            text_centered("CLICK TO RESUME", W / 2, y + 30, rgb(120, 240, 170));
        }
        font(FONT_MICRO, 1);
        text!(64, y + 48, rgb(200, 210, 230), "MOUSE SPEED  < {} >     - / =", self.sens);
        text!(64, y + 58, rgb(200, 210, 230), "INVERT LOOK  {}            I", if self.invert { "ON " } else { "OFF" });
        text("T  QUIT TO TITLE", 64, y + 68, rgb(200, 210, 230));
        text("ESC AGAIN  LEAVE THE CART", 64, y + 78, rgb(130, 140, 160));
        font(FONT_8X8, 1);
    }

    fn draw_cleared(&self) {
        let y = self.panel(84);
        font(FONT_8X8, 2);
        text_centered("DECK CLEARED", W / 2, y + 8, rgb(120, 255, 170));
        font(FONT_8X8, 1);
        text_centered(LEVELS[self.deck].name, W / 2, y + 30, rgb(200, 210, 230));
        let secs = self.level_t as u32;
        text!(84, y + 46, rgb(255, 255, 255), "KILLS   {}/{}", self.kills, self.total_kills);
        text!(84, y + 56, rgb(255, 255, 255), "TIME    {}:{:02}", secs / 60, secs % 60);
        if self.mode_t > 1.0 {
            font(FONT_MICRO, 1);
            let next = if self.deck + 1 < LEVELS.len() { "CLICK TO TAKE THE LIFT DOWN" } else { "CLICK TO SHUT DOWN THE CORE" };
            text_centered(next, W / 2, y + 72, rgb(150, 160, 190));
            font(FONT_8X8, 1);
        }
    }

    fn draw_dead(&self) {
        let a = (self.mode_t * 200.0).min(150.0) as u8;
        rectfill(0, 0, W, H, rgba(90, 0, 0, a));
        font(FONT_8X8, 2);
        text_centered("SIGNAL LOST", W / 2, 66, rgb(255, 90, 80));
        font(FONT_8X8, 1);
        if self.mode_t > 1.0 {
            text_centered("CLICK TO TRY THE DECK AGAIN", W / 2, 96, rgb(255, 210, 200));
        }
    }

    fn draw_title(&self) {
        gradient(0, 0, W, H, rgba(0, 0, 0, 120), rgba(0, 0, 0, 230), true);
        font(FONT_8X8, 5);
        text_centered("RELAY", W / 2 + 2, 30, rgb(20, 60, 40));
        text_centered("RELAY", W / 2, 28, rgb(120, 255, 170));
        font(FONT_8X8, 1);
        text_centered("THE STATION HAS GONE QUIET.", W / 2, 76, rgb(200, 210, 230));
        text_centered("GO DOWN THREE DECKS AND FIND OUT WHY.", W / 2, 88, rgb(200, 210, 230));
        if frame() % 60 < 40 {
            text_centered("CLICK TO START", W / 2, 112, rgb(255, 255, 255));
        }
        font(FONT_MICRO, 1);
        let c = rgb(130, 140, 170);
        text_centered("WASD MOVE   MOUSE LOOK   CLICK FIRE   SHIFT RUN", W / 2, 138, c);
        text_centered("1 2 3 / WHEEL / Q WEAPONS   TAB MAP   ESC PAUSE", W / 2, 148, c);
        text_centered("NO MOUSE? ARROWS TURN, CTRL OR SPACE FIRES", W / 2, 158, c);
        font(FONT_8X8, 1);
    }

    fn draw_won(&self) {
        gradient(0, 0, W, H, rgba(0, 0, 0, 100), rgba(0, 20, 10, 230), true);
        font(FONT_8X8, 3);
        text_centered("CORE OFFLINE", W / 2, 40, rgb(120, 255, 170));
        font(FONT_8X8, 1);
        text_centered("THE RELAY IS QUIET AGAIN. FOR GOOD.", W / 2, 76, rgb(200, 210, 230));
        let secs = self.total_t as u32;
        text!(W / 2 - 56, 100, rgb(255, 255, 255), "TOTAL TIME {}:{:02}", secs / 60, secs % 60);
        if self.mode_t > 1.0 && frame() % 60 < 40 {
            text_centered("CLICK FOR THE TITLE", W / 2, 130, rgb(255, 255, 255));
        }
    }
}
