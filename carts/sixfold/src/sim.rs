//! Game simulation: tiles, characters, physics and world rules.
//! Pure Rust with no console calls, so it also builds natively for tests.

pub const TILE: f32 = 8.0;
pub const PW: f32 = 6.0;
pub const PH: f32 = 7.0;
pub const RESPAWN_FRAMES: u32 = 45;
/// Enemy hitbox size.
pub const EW: f32 = 7.0;
pub const EH: f32 = 7.0;
/// Moving platform thickness.
pub const PLAT_H: f32 = 5.0;
/// Frames a crumbling block shakes before it falls, and stays gone.
pub const CRUMBLE_FRAMES: i32 = 26;
pub const REGROW_FRAMES: i32 = 180;
pub const ORB_REGROW: u16 = 150;
pub const BOOTS_FRAMES: u16 = 600;
/// How far walkers and spikies stray from where they start.
pub const PATROL: f32 = 4.0 * TILE;
pub const STAR_FRAMES: u16 = 420;
const BELT_SPEED: f32 = 0.8;
/// How many tiles of air above a fan it blows through.
pub const FAN_REACH: i32 = 9;
const FAN_LIFT: f32 = 0.5;
const FAN_MAX: f32 = 2.2;
/// A zapper's beam is on for the first `ZAP_ON` frames of every `ZAP_PERIOD`.
pub const ZAP_PERIOD: u32 = 160;
pub const ZAP_ON: u32 = 70;
/// How close a runner must come to a shade's haunt to wake it, and how far
/// from the haunt it will follow.
pub const SHADE_WAKE: f32 = 100.0;
pub const SHADE_LEASH: f32 = 130.0;
const SHADE_SPEED: f32 = 0.42;

/// Whether the beam in column `tx` is on at `frame`. Neighbouring columns
/// are out of step.
pub fn beam_on(frame: u32, tx: i32) -> bool {
    beam_phase(frame, tx) < ZAP_ON
}

/// Frames until the beam in column `tx` next comes on (0 while it is on).
pub fn beam_off_left(frame: u32, tx: i32) -> u32 {
    let ph = beam_phase(frame, tx);
    if ph < ZAP_ON { 0 } else { ZAP_PERIOD - ph }
}

fn beam_phase(frame: u32, tx: i32) -> u32 {
    (frame + tx.rem_euclid(3) as u32 * 53) % ZAP_PERIOD
}

// ------------------------------------------------------------------ level

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tile {
    Empty,
    Solid,
    Brick,
    OneWay,
    Spike,
    SpikeDown,
    Spring,
    /// Solid until stood on; then shakes, falls, and grows back.
    Crumble,
    /// Conveyor belts carry whatever stands on them.
    BeltL,
    BeltR,
    /// Slippery ground.
    Ice,
    /// Invisible: turns moving platforms and walkers around.
    Stop,
    /// A solid block that blows a column of air upward.
    Fan,
    /// Part of a zapper's beam: deadly while it is on.
    Beam,
}

impl Tile {
    pub fn solid(self) -> bool {
        matches!(self, Tile::Solid | Tile::Brick | Tile::Crumble | Tile::BeltL | Tile::BeltR | Tile::Ice | Tile::Fan)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    /// Patrols a ledge; stomp it.
    Walker,
    /// Patrols too, but its back hurts: jump over it.
    Spiky,
    /// Swoops back and forth in the air, through walls.
    Flyer,
    /// Sits still, facing left, and fires at a runner in front of it.
    Turret,
    /// Haunts a spot: drifts through walls after a runner who comes near,
    /// and goes home when they get away. Can't be stomped.
    Shade,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Power {
    /// Takes one hit.
    Shield,
    /// One extra mid-air jump (and a fresh dash). Grows back.
    Orb,
    /// Run faster for a while.
    Boots,
    /// Untouchable for a while; enemies touched are knocked out.
    Star,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Axis {
    X,
    Y,
}

pub struct Level {
    pub name: &'static str,
    pub w: i32,
    pub h: i32,
    tiles: Vec<Tile>,
    pub spawn: (i32, i32),
    pub gems: Vec<(i32, i32)>,
    pub checkpoints: Vec<(i32, i32)>,
    pub goal: (i32, i32),
    pub enemies: Vec<(Kind, i32, i32)>,
    pub items: Vec<(Power, i32, i32)>,
    /// Left tile, row, width in tiles, direction of travel.
    pub platforms: Vec<(i32, i32, i32, Axis)>,
    /// Every crumbling block, for drawing.
    pub crumbles: Vec<(i32, i32)>,
    pub fans: Vec<(i32, i32)>,
    /// Zapper beams: column, top row, bottom row.
    pub beams: Vec<(i32, i32, i32)>,
}

impl Level {
    /// Parse an ASCII map. Rows may be ragged; short rows are padded with air.
    ///
    /// `#` ground  `B` brick  `=` one-way platform  `^` spikes  `v` ceiling spikes
    /// `o` spring  `*` gem  `S` spawn  `C` checkpoint  `G` goal (2 tiles tall, bottom here)
    /// `%` crumbling block  `<` `>` conveyor belts  `~` ice  `:` platform stop
    /// `w` walker  `k` spiky  `f` flyer  `t` turret  `s` shade
    /// `F` fan (blows upward)  `|` zapper beam
    /// `+` shield  `@` orb  `&` boots  `!` star
    /// `MMM` platform moving sideways, `HHH` platform moving up and down
    pub fn parse(name: &'static str, rows: &[&str]) -> Level {
        let h = rows.len() as i32;
        let w = rows.iter().map(|r| r.len()).max().unwrap_or(0) as i32;
        let mut lvl = Level {
            name,
            w,
            h,
            tiles: vec![Tile::Empty; (w * h) as usize],
            spawn: (1, 1),
            gems: Vec::new(),
            checkpoints: Vec::new(),
            goal: (w - 2, 1),
            enemies: Vec::new(),
            items: Vec::new(),
            platforms: Vec::new(),
            crumbles: Vec::new(),
            fans: Vec::new(),
            beams: Vec::new(),
        };
        for (y, row) in rows.iter().enumerate() {
            let bytes = row.as_bytes();
            for (x, ch) in row.bytes().enumerate() {
                let (x, y) = (x as i32, y as i32);
                let enemy = match ch {
                    b'w' => Some(Kind::Walker),
                    b'k' => Some(Kind::Spiky),
                    b'f' => Some(Kind::Flyer),
                    b't' => Some(Kind::Turret),
                    b's' => Some(Kind::Shade),
                    _ => None,
                };
                if let Some(k) = enemy {
                    lvl.enemies.push((k, x, y));
                }
                let item = match ch {
                    b'+' => Some(Power::Shield),
                    b'@' => Some(Power::Orb),
                    b'&' => Some(Power::Boots),
                    b'!' => Some(Power::Star),
                    _ => None,
                };
                if let Some(it) = item {
                    lvl.items.push((it, x, y));
                }
                if (ch == b'M' || ch == b'H') && (x == 0 || bytes[x as usize - 1] != ch) {
                    let len = bytes[x as usize..].iter().take_while(|&&c| c == ch).count() as i32;
                    lvl.platforms.push((x, y, len, if ch == b'M' { Axis::X } else { Axis::Y }));
                }
                if ch == b'%' {
                    lvl.crumbles.push((x, y));
                }
                if ch == b'F' {
                    lvl.fans.push((x, y));
                }
                if ch == b'|' {
                    match lvl.beams.iter_mut().find(|b| b.0 == x && b.2 == y - 1) {
                        Some(b) => b.2 = y,
                        None => lvl.beams.push((x, y, y)),
                    }
                }
                let t = match ch {
                    b'%' => Tile::Crumble,
                    b'<' => Tile::BeltL,
                    b'>' => Tile::BeltR,
                    b'~' => Tile::Ice,
                    b':' => Tile::Stop,
                    b'F' => Tile::Fan,
                    b'|' => Tile::Beam,
                    b'#' => Tile::Solid,
                    b'B' => Tile::Brick,
                    b'=' => Tile::OneWay,
                    b'^' => Tile::Spike,
                    b'v' => Tile::SpikeDown,
                    b'o' => Tile::Spring,
                    b'*' => {
                        lvl.gems.push((x, y));
                        Tile::Empty
                    }
                    b'S' => {
                        lvl.spawn = (x, y);
                        Tile::Empty
                    }
                    b'C' => {
                        lvl.checkpoints.push((x, y));
                        Tile::Empty
                    }
                    b'G' => {
                        lvl.goal = (x, y);
                        Tile::Empty
                    }
                    _ => Tile::Empty,
                };
                lvl.tiles[(y * w + x) as usize] = t;
            }
        }
        // Checkpoints activate left to right.
        lvl.checkpoints.sort();
        lvl
    }

    /// Outside the map: walls on the sides, open air above and below.
    pub fn tile(&self, tx: i32, ty: i32) -> Tile {
        if tx < 0 || tx >= self.w {
            return Tile::Solid;
        }
        if ty < 0 || ty >= self.h {
            return Tile::Empty;
        }
        self.tiles[(ty * self.w + tx) as usize]
    }

    pub fn set(&mut self, tx: i32, ty: i32, t: Tile) {
        if (0..self.w).contains(&tx) && (0..self.h).contains(&ty) {
            self.tiles[(ty * self.w + tx) as usize] = t;
        }
    }

    /// The tile at a pixel.
    pub fn at(&self, x: f32, y: f32) -> Tile {
        self.tile((x / TILE).floor() as i32, (y / TILE).floor() as i32)
    }

    /// Does the box touch a solid tile?
    pub fn hits(&self, x: f32, y: f32, w: f32, h: f32, also: Tile) -> bool {
        let (c0, c1) = ((x / TILE).floor() as i32, ((x + w - 0.001) / TILE).floor() as i32);
        let (r0, r1) = ((y / TILE).floor() as i32, ((y + h - 0.001) / TILE).floor() as i32);
        (r0..=r1).any(|ty| (c0..=c1).any(|tx| {
            let t = self.tile(tx, ty);
            t.solid() || t == also
        }))
    }

    /// Is this point in the air blown up by a fan below it?
    pub fn draft(&self, x: f32, y: f32) -> bool {
        let (tx, ty) = ((x / TILE).floor() as i32, (y / TILE).floor() as i32);
        for k in 0..=FAN_REACH {
            match self.tile(tx, ty + k) {
                Tile::Fan => return true,
                Tile::Empty | Tile::Stop | Tile::Beam | Tile::OneWay => {}
                _ => return false,
            }
        }
        false
    }

    pub fn px_w(&self) -> f32 {
        self.w as f32 * TILE
    }

    pub fn px_h(&self) -> f32 {
        self.h as f32 * TILE
    }
}

// ------------------------------------------------------------- characters

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Ability {
    DoubleJump,
    Glide,
    WallClimb,
    Dash,
    Flip,
    Grapple,
}

pub struct CharDef {
    pub name: &'static str,
    pub title: &'static str,
    pub how: &'static str,
    pub ability: Ability,
    pub run: f32,
    pub accel: f32,
    pub friction: f32,
    pub air_control: f32,
    pub gravity: f32,
    pub jump: f32,
    pub max_fall: f32,
}

pub static CHARS: [CharDef; 6] = [
    CharDef {
        name: "HOP",
        title: "THE DOUBLE JUMPER",
        how: "PRESS JUMP AGAIN IN MID-AIR",
        ability: Ability::DoubleJump,
        run: 1.6,
        accel: 0.25,
        friction: 0.3,
        air_control: 0.8,
        gravity: 0.25,
        jump: 4.2,
        max_fall: 4.5,
    },
    CharDef {
        name: "WISP",
        title: "THE GLIDER",
        how: "HOLD JUMP WHILE FALLING TO GLIDE",
        ability: Ability::Glide,
        run: 1.3,
        accel: 0.15,
        friction: 0.12,
        air_control: 1.0,
        gravity: 0.16,
        jump: 3.2,
        max_fall: 3.0,
    },
    CharDef {
        name: "CLINK",
        title: "THE WALL CLIMBER",
        how: "HUG WALLS. UP CLIMBS, JUMP KICKS OFF",
        ability: Ability::WallClimb,
        run: 1.4,
        accel: 0.3,
        friction: 0.35,
        air_control: 0.9,
        gravity: 0.25,
        jump: 3.8,
        max_fall: 4.5,
    },
    CharDef {
        name: "ZIP",
        title: "THE DASHER",
        how: "X: DASH IN ANY DIRECTION, ONCE PER JUMP",
        ability: Ability::Dash,
        run: 2.2,
        accel: 0.2,
        friction: 0.12,
        air_control: 0.7,
        gravity: 0.3,
        jump: 3.9,
        max_fall: 5.0,
    },
    CharDef {
        name: "TUMBLE",
        title: "THE GRAVITY FLIPPER",
        how: "X ON A SURFACE: FLIP GRAVITY",
        ability: Ability::Flip,
        run: 1.5,
        accel: 0.25,
        friction: 0.3,
        air_control: 0.8,
        gravity: 0.25,
        jump: 3.6,
        max_fall: 4.5,
    },
    CharDef {
        name: "HOOK",
        title: "THE GRAPPLER",
        how: "HOLD X: GRAPPLE (UP AIMS HIGH)",
        ability: Ability::Grapple,
        run: 1.4,
        accel: 0.2,
        friction: 0.25,
        air_control: 0.8,
        gravity: 0.28,
        jump: 3.9,
        max_fall: 4.8,
    },
];

// ------------------------------------------------------------------ input

#[derive(Clone, Copy, Default, Debug)]
pub struct Input {
    pub left: bool,
    pub right: bool,
    pub up: bool,
    pub down: bool,
    /// Jump (held / pressed this frame).
    pub a: bool,
    pub a_pressed: bool,
    /// Special (held / pressed this frame).
    pub b: bool,
    pub b_pressed: bool,
}

impl Input {
    /// Build input from button letters "LRUDAB"; edges are computed against `prev`.
    pub fn from_keys(keys: &str, prev: &Input) -> Input {
        let mut i = Input {
            left: keys.contains('L'),
            right: keys.contains('R'),
            up: keys.contains('U'),
            down: keys.contains('D'),
            a: keys.contains('A'),
            b: keys.contains('B'),
            ..Default::default()
        };
        i.a_pressed = i.a && !prev.a;
        i.b_pressed = i.b && !prev.b;
        i
    }
}

/// A looping scripted input sequence of (frames, buttons).
pub struct Script {
    steps: &'static [(u32, &'static str)],
    step: usize,
    left: u32,
    prev: Input,
}

impl Script {
    pub fn new(steps: &'static [(u32, &'static str)]) -> Script {
        Script { steps, step: 0, left: steps.first().map_or(0, |s| s.0), prev: Input::default() }
    }
}

impl Iterator for Script {
    type Item = Input;

    /// Next input, or `None` once the script has finished.
    fn next(&mut self) -> Option<Input> {
        while self.left == 0 {
            self.step += 1;
            self.left = self.steps.get(self.step)?.0;
        }
        self.left -= 1;
        let i = Input::from_keys(self.steps[self.step].1, &self.prev);
        self.prev = i;
        Some(i)
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Jump,
    AirJump,
    WallJump,
    Land,
    Dash,
    Flip,
    Grapple,
    GrappleMiss,
    Spring,
    Gem(usize),
    Checkpoint(usize),
    Died(f32, f32),
    Goal,
    /// An enemy jumped on, at its centre.
    Stomp(f32, f32),
    /// An enemy knocked out by a dash or a star.
    Kill(f32, f32),
    /// The shield took a hit.
    Hurt,
    Power(Power),
    /// A block starts to crumble / falls away.
    Crack(i32, i32),
    Crumble(i32, i32),
    /// A turret fired.
    Shoot(f32, f32),
}

// ----------------------------------------------------------------- player

#[derive(Clone, Copy, Debug)]
pub struct Rope {
    pub ax: f32,
    pub ay: f32,
    pub len: f32,
}

#[derive(Clone, Debug)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    /// +1 = normal gravity, -1 = upside down.
    pub grav: f32,
    pub on_ground: bool,
    pub facing: f32,
    coyote: u8,
    jump_buf: u8,
    boosted: bool,
    air_jumps: u8,
    pub gliding: bool,
    pub clinging: bool,
    pub wall: i8,
    wall_lock: u8,
    pub dash_t: u8,
    can_dash: bool,
    dash_v: (f32, f32),
    drop_t: u8,
    pub rope: Option<Rope>,
    /// Frames left to draw a missed grapple and where it ended.
    pub miss: (u8, f32, f32),
    pub walk: f32,
    pub shield: bool,
    pub boots_t: u16,
    pub star_t: u16,
    /// Frames of mercy after the shield breaks.
    pub hurt_t: u8,
    /// Index of the moving platform being stood on.
    pub riding: Option<usize>,
    pub on_ice: bool,
}

impl Player {
    /// Stand on top of tile row `ty` + 1 (i.e. feet at the bottom of tile `(tx, ty)`).
    pub fn new(tx: i32, ty: i32) -> Player {
        Player {
            x: tx as f32 * TILE + 1.0,
            y: (ty + 1) as f32 * TILE - PH,
            vx: 0.0,
            vy: 0.0,
            grav: 1.0,
            on_ground: false,
            facing: 1.0,
            coyote: 0,
            jump_buf: 0,
            boosted: false,
            air_jumps: 0,
            gliding: false,
            clinging: false,
            wall: 0,
            wall_lock: 0,
            dash_t: 0,
            can_dash: true,
            dash_v: (0.0, 0.0),
            drop_t: 0,
            rope: None,
            miss: (0, 0.0, 0.0),
            walk: 0.0,
            shield: false,
            boots_t: 0,
            star_t: 0,
            hurt_t: 0,
            riding: None,
            on_ice: false,
        }
    }

    /// Bounce off an enemy: a high bounce while jump is held. Like a
    /// spring, it gives back air jumps and the dash.
    pub fn bounce(&mut self, def: &CharDef, held: bool) {
        self.vy = -(if held { def.jump * 1.05 } else { 3.2 }) * self.grav;
        self.boosted = true;
        self.on_ground = false;
        self.riding = None;
        self.can_dash = true;
        self.dash_t = 0;
        self.air_jumps = self.air_jumps.max(if def.ability == Ability::DoubleJump { 1 } else { 0 });
    }

    /// An orb: one more jump in the air, and the dash back.
    pub fn refill(&mut self) {
        self.air_jumps = self.air_jumps.max(1);
        self.can_dash = true;
    }

    /// Whether the runner is invulnerable right now.
    pub fn safe(&self) -> bool {
        self.star_t > 0 || self.hurt_t > 0
    }

    /// Whether touching an enemy knocks it out.
    pub fn deadly(&self) -> bool {
        self.star_t > 0 || self.dash_t > 0
    }

    /// Land on a moving platform whose surface is at `y`.
    fn land_on(&mut self, y: f32, i: usize) {
        self.y = if self.grav > 0.0 { y - PH } else { y };
        self.vy = 0.0;
        self.on_ground = true;
        self.riding = Some(i);
    }

    /// The tile under the runner's feet (in the gravity direction), below its centre.
    fn floor_tile(&self, lvl: &Level) -> Tile {
        let feet = if self.grav > 0.0 { self.y + PH + 0.5 } else { self.y - 0.5 };
        let mid = lvl.at(self.x + PW / 2.0, feet);
        if mid.solid() {
            return mid;
        }
        let l = lvl.at(self.x, feet);
        if l.solid() { l } else { lvl.at(self.x + PW - 0.001, feet) }
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + PW / 2.0, self.y + PH / 2.0)
    }

    fn rows(&self) -> (i32, i32) {
        ((self.y / TILE).floor() as i32, ((self.y + PH - 0.001) / TILE).floor() as i32)
    }

    fn cols(&self) -> (i32, i32) {
        ((self.x / TILE).floor() as i32, ((self.x + PW - 0.001) / TILE).floor() as i32)
    }

    fn move_x(&mut self, lvl: &Level, dx: f32) -> bool {
        self.x += dx;
        let (r0, r1) = self.rows();
        if dx > 0.0 {
            let tx = ((self.x + PW - 0.001) / TILE).floor() as i32;
            if (r0..=r1).any(|ty| lvl.tile(tx, ty).solid()) {
                self.x = tx as f32 * TILE - PW;
                return true;
            }
        } else if dx < 0.0 {
            let tx = (self.x / TILE).floor() as i32;
            if (r0..=r1).any(|ty| lvl.tile(tx, ty).solid()) {
                self.x = (tx + 1) as f32 * TILE;
                return true;
            }
        }
        false
    }

    fn move_y(&mut self, lvl: &Level, dy: f32) -> bool {
        let (prev_top, prev_bottom) = (self.y, self.y + PH);
        self.y += dy;
        let (c0, c1) = self.cols();
        let oneway_ok = self.drop_t == 0;
        if dy > 0.0 {
            let ty = ((self.y + PH - 0.001) / TILE).floor() as i32;
            let top = ty as f32 * TILE;
            let hit = (c0..=c1).any(|tx| {
                let t = lvl.tile(tx, ty);
                t.solid() || (t == Tile::OneWay && oneway_ok && self.grav > 0.0 && prev_bottom <= top + 0.01)
            });
            if hit {
                self.y = top - PH;
                return true;
            }
        } else if dy < 0.0 {
            let ty = (self.y / TILE).floor() as i32;
            let bottom = (ty + 1) as f32 * TILE;
            let hit = (c0..=c1).any(|tx| {
                let t = lvl.tile(tx, ty);
                t.solid() || (t == Tile::OneWay && oneway_ok && self.grav < 0.0 && prev_top >= bottom - 0.01)
            });
            if hit {
                self.y = bottom;
                return true;
            }
        }
        false
    }

    /// Standing on something in the current gravity direction?
    fn surface(&self, lvl: &Level) -> bool {
        let (c0, c1) = self.cols();
        if self.grav > 0.0 {
            let feet = self.y + PH;
            let ty = ((feet + 0.5) / TILE).floor() as i32;
            (c0..=c1).any(|tx| {
                let t = lvl.tile(tx, ty);
                t.solid() || (t == Tile::OneWay && self.drop_t == 0 && (feet - ty as f32 * TILE).abs() < 0.5)
            })
        } else {
            let head = self.y;
            let ty = ((head - 0.5) / TILE).floor() as i32;
            (c0..=c1).any(|tx| {
                let t = lvl.tile(tx, ty);
                t.solid() || (t == Tile::OneWay && self.drop_t == 0 && (head - (ty + 1) as f32 * TILE).abs() < 0.5)
            })
        }
    }

    fn wall_dir(&self, lvl: &Level) -> i8 {
        let (r0, r1) = self.rows();
        let left = ((self.x - 0.5) / TILE).floor() as i32;
        let right = ((self.x + PW + 0.5) / TILE).floor() as i32;
        if (r0..=r1).any(|ty| lvl.tile(right, ty).solid()) {
            1
        } else if (r0..=r1).any(|ty| lvl.tile(left, ty).solid()) {
            -1
        } else {
            0
        }
    }

    fn fire_grapple(&mut self, lvl: &Level, up: bool, ev: &mut Vec<Event>) {
        let (cx, cy) = self.center();
        let (dx, dy) = if up { (0.0, -1.0) } else { (self.facing * 0.6, -0.8) };
        let dy = dy * self.grav;
        let mut d = 4.0;
        while d <= 128.0 {
            let (px, py) = (cx + dx * d, cy + dy * d);
            if lvl.tile((px / TILE).floor() as i32, (py / TILE).floor() as i32).solid() {
                self.rope = Some(Rope { ax: px, ay: py, len: d.max(10.0) });
                ev.push(Event::Grapple);
                return;
            }
            d += 2.0;
        }
        self.miss = (8, cx + dx * 128.0, cy + dy * 128.0);
        ev.push(Event::GrappleMiss);
    }

    pub fn update(&mut self, def: &CharDef, lvl: &Level, inp: &Input, ev: &mut Vec<Event>) {
        let ab = def.ability;
        let was_ground = self.on_ground;
        let dir = (inp.right as i32 - inp.left as i32) as f32;

        // Timers.
        if self.on_ground {
            self.coyote = 6;
            self.air_jumps = if ab == Ability::DoubleJump { 1 } else { 0 };
            if self.dash_t == 0 {
                self.can_dash = true;
            }
            self.boosted = false;
        } else {
            self.coyote = self.coyote.saturating_sub(1);
        }
        self.jump_buf = if inp.a_pressed { 6 } else { self.jump_buf.saturating_sub(1) };
        self.drop_t = self.drop_t.saturating_sub(1);
        self.miss.0 = self.miss.0.saturating_sub(1);
        self.boots_t = self.boots_t.saturating_sub(1);
        self.star_t = self.star_t.saturating_sub(1);
        self.hurt_t = self.hurt_t.saturating_sub(1);
        if dir != 0.0 && self.wall_lock == 0 {
            self.facing = dir;
        }

        // Specials triggered by B.
        match ab {
            Ability::Grapple => {
                if inp.b_pressed && self.rope.is_none() {
                    self.fire_grapple(lvl, inp.up, ev);
                }
                if self.rope.is_some() && !inp.b {
                    self.rope = None;
                }
            }
            Ability::Dash => {
                if inp.b_pressed && self.can_dash && self.dash_t == 0 {
                    let (mut dx, dy) = (dir, (inp.down as i32 - inp.up as i32) as f32);
                    if dx == 0.0 && dy == 0.0 {
                        dx = self.facing;
                    }
                    let n = (dx * dx + dy * dy).sqrt();
                    self.dash_v = (dx / n * 4.2, dy / n * 4.2);
                    self.dash_t = 10;
                    self.can_dash = false;
                    ev.push(Event::Dash);
                }
            }
            Ability::Flip
                if inp.b_pressed && self.on_ground => {
                    self.grav = -self.grav;
                    self.vy = 0.0;
                    self.on_ground = false;
                    self.coyote = 0;
                    ev.push(Event::Flip);
                }
            _ => {}
        }

        // Dashing overrides everything else.
        if self.dash_t > 0 {
            self.dash_t -= 1;
            (self.vx, self.vy) = self.dash_v;
            if self.dash_t == 0 {
                self.vx *= 0.6;
                self.vy *= 0.35;
            }
            if self.move_x(lvl, self.vx) {
                self.vx = 0.0;
            }
            if self.move_y(lvl, self.vy) {
                self.vy = 0.0;
            }
            self.finish(def, lvl, was_ground, ev);
            return;
        }

        // Rope swing.
        if let Some(mut rope) = self.rope {
            if inp.a_pressed {
                self.rope = None;
                self.vy -= 2.0 * self.grav;
                self.jump_buf = 0;
                ev.push(Event::Jump);
            } else {
                self.vx += dir * 0.12;
                self.vy += def.gravity * self.grav;
                if inp.up {
                    rope.len = (rope.len - 1.0).max(10.0);
                }
                if inp.down {
                    rope.len = (rope.len + 1.2).min(128.0);
                }
                let (cx, cy) = self.center();
                let (mut nx, mut ny) = (cx + self.vx, cy + self.vy);
                let (dx, dy) = (nx - rope.ax, ny - rope.ay);
                let dist = (dx * dx + dy * dy).sqrt();
                if dist > rope.len {
                    nx = rope.ax + dx / dist * rope.len;
                    ny = rope.ay + dy / dist * rope.len;
                }
                self.vx = (nx - cx).clamp(-4.5, 4.5);
                self.vy = (ny - cy).clamp(-5.0, 5.0);
                self.rope = Some(rope);
                if self.move_x(lvl, self.vx) {
                    self.vx = 0.0;
                }
                if self.move_y(lvl, self.vy) {
                    self.vy = 0.0;
                }
                self.finish(def, lvl, was_ground, ev);
                return;
            }
        }

        // Horizontal movement.
        let mut run = if self.gliding { def.run * 1.3 } else { def.run };
        let mut accel = def.accel;
        if self.boots_t > 0 {
            run *= 1.4;
            accel *= 1.4;
        }
        let ice = self.on_ground && self.on_ice;
        if self.wall_lock > 0 {
            self.wall_lock -= 1;
        } else if dir != 0.0 {
            let a = if ice {
                accel * 0.2
            } else if self.on_ground {
                accel
            } else {
                accel * def.air_control
            };
            if self.vx * dir > run {
                // Moving faster than run speed (after a dash/swing): bleed off slowly.
                self.vx = approach(self.vx, dir * run, def.friction * 0.25);
            } else {
                self.vx = approach(self.vx, dir * run, a);
            }
        } else {
            let f = if ice {
                0.015
            } else if self.on_ground {
                def.friction
            } else {
                def.friction * 0.3
            };
            self.vx = approach(self.vx, 0.0, f);
        }

        // Wall cling.
        self.wall = self.wall_dir(lvl);
        let toward = dir != 0.0 && dir as i8 == self.wall;
        self.clinging = ab == Ability::WallClimb
            && !self.on_ground
            && self.wall != 0
            && (toward || (self.clinging && dir as i8 != -self.wall));

        // Drop through one-way platforms.
        if inp.down && inp.a_pressed && self.on_ground && self.grav > 0.0 {
            let (c0, c1) = self.cols();
            let ty = ((self.y + PH + 0.5) / TILE).floor() as i32;
            if (c0..=c1).all(|tx| lvl.tile(tx, ty) == Tile::OneWay) {
                self.drop_t = 10;
                self.jump_buf = 0;
                self.on_ground = false;
            }
        }

        // Jumping.
        if self.jump_buf > 0 {
            if self.on_ground || self.coyote > 0 {
                self.vy = -def.jump * self.grav;
                self.jump_buf = 0;
                self.coyote = 0;
                self.on_ground = false;
                ev.push(Event::Jump);
            } else if self.clinging {
                self.vx = -(self.wall as f32) * 2.2;
                self.vy = -def.jump * 0.95;
                self.wall_lock = 10;
                self.facing = -(self.wall as f32);
                self.clinging = false;
                self.jump_buf = 0;
                ev.push(Event::WallJump);
            } else if self.air_jumps > 0 {
                self.vy = -def.jump * 0.9 * self.grav;
                self.air_jumps -= 1;
                self.jump_buf = 0;
                self.boosted = false;
                ev.push(Event::AirJump);
            }
        }

        // Short hop when jump is released early.
        let rising = -self.vy * self.grav;
        if !inp.a && !self.boosted && rising > def.jump * 0.45 {
            self.vy = -def.jump * 0.45 * self.grav;
        }

        // Gravity, cling and glide.
        if self.clinging {
            self.vy = if inp.up {
                -0.9
            } else if inp.down {
                1.6
            } else {
                (self.vy + def.gravity).min(0.5)
            };
        } else {
            self.vy += def.gravity * self.grav;
            let (cx, cy) = self.center();
            if lvl.draft(cx, cy) {
                // A fan's air carries the runner up, whatever they hold.
                self.vy = (self.vy - FAN_LIFT).max(-FAN_MAX);
                self.boosted = true;
            }
        }
        let falling = self.vy * self.grav > 0.0;
        self.gliding = ab == Ability::Glide && inp.a && falling && !self.on_ground;
        let cap = if self.gliding { 0.45 } else { def.max_fall };
        if self.vy * self.grav > cap {
            self.vy = cap * self.grav;
        }

        if self.move_x(lvl, self.vx) {
            self.vx = 0.0;
        }
        if self.move_y(lvl, self.vy) {
            self.vy = 0.0;
        }
        self.finish(def, lvl, was_ground, ev);
    }

    fn finish(&mut self, def: &CharDef, lvl: &Level, was_ground: bool, ev: &mut Vec<Event>) {
        self.on_ground = self.surface(lvl) && self.vy * self.grav >= 0.0;
        if self.on_ground {
            // Landing exactly on a tile edge: the move didn't collide, but we're down.
            self.vy = 0.0;
        }
        if self.on_ground && !was_ground && self.riding.is_none() {
            ev.push(Event::Land);
        }
        self.riding = None;
        self.on_ice = false;
        if self.on_ground {
            self.walk += self.vx.abs();
            match self.floor_tile(lvl) {
                Tile::Ice => self.on_ice = true,
                Tile::BeltL => {
                    self.move_x(lvl, -BELT_SPEED);
                }
                Tile::BeltR => {
                    self.move_x(lvl, BELT_SPEED);
                }
                _ => {}
            }
        }
        // Springs: a sensor on the lower half of the tile, launches upward.
        if self.grav > 0.0 && self.vy >= 0.0 {
            let (c0, c1) = self.cols();
            let (r0, r1) = self.rows();
            let hit = (r0..=r1).any(|ty| {
                (c0..=c1).any(|tx| lvl.tile(tx, ty) == Tile::Spring && self.y + PH > ty as f32 * TILE + 4.0)
            });
            if hit {
                self.vy = -6.0;
                self.boosted = true;
                self.on_ground = false;
                self.can_dash = true;
                self.air_jumps = if def.ability == Ability::DoubleJump { 1 } else { 0 };
                ev.push(Event::Spring);
            }
        }
        // Keep inside the level horizontally.
        self.x = self.x.clamp(0.0, lvl.px_w() - PW);
    }
}

fn approach(v: f32, target: f32, step: f32) -> f32 {
    if v < target {
        (v + step).min(target)
    } else {
        (v - step).max(target)
    }
}

#[allow(clippy::too_many_arguments)]
fn overlap(ax: f32, ay: f32, aw: f32, ah: f32, bx: f32, by: f32, bw: f32, bh: f32) -> bool {
    ax < bx + bw && bx < ax + aw && ay < by + bh && by < ay + ah
}

// ---------------------------------------------------------------- enemies

#[derive(Clone, Debug)]
pub struct Enemy {
    pub kind: Kind,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    home: (f32, f32),
    pub t: u32,
    pub alive: bool,
    /// Frames since it was knocked out (for the squash animation).
    pub dead_t: u8,
    pub face: f32,
}

impl Enemy {
    fn new(kind: Kind, tx: i32, ty: i32, i: usize) -> Enemy {
        let (x, y) = (tx as f32 * TILE + 0.5, (ty + 1) as f32 * TILE - EH);
        let vx = match kind {
            Kind::Walker => -0.45,
            Kind::Spiky => -0.3,
            _ => 0.0,
        };
        // Stagger timers so neighbours don't move in step.
        let t = i as u32 * 37;
        Enemy { kind, x, y, vx, vy: 0.0, home: (x, y), t, alive: true, dead_t: 0, face: -1.0 }
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + EW / 2.0, self.y + EH / 2.0)
    }

    /// A shade that has noticed the runner.
    pub fn awake(&self) -> bool {
        self.kind == Kind::Shade && self.vy > 0.0
    }

    /// Can it be jumped on?
    pub fn stompable(&self) -> bool {
        !matches!(self.kind, Kind::Spiky | Kind::Shade)
    }

    fn update(&mut self, lvl: &Level, target: (f32, f32), shots: &mut Vec<Bullet>, ev: &mut Vec<Event>) {
        self.t += 1;
        if !self.alive {
            self.dead_t = self.dead_t.saturating_add(1);
            return;
        }
        match self.kind {
            Kind::Walker | Kind::Spiky => {
                self.vy = (self.vy + 0.25).min(4.0);
                let ny = self.y + self.vy;
                if lvl.hits(self.x, ny, EW, EH, Tile::Empty) {
                    // Settle onto the floor (or under a ceiling).
                    self.y = if self.vy > 0.0 { ((ny + EH) / TILE).floor() * TILE - EH } else { self.y };
                    self.vy = 0.0;
                } else {
                    self.y = ny;
                }
                let grounded = self.vy == 0.0;
                let nx = self.x + self.vx;
                let front = if self.vx > 0.0 { nx + EW + 0.5 } else { nx - 0.5 };
                let far = (nx - self.home.0).abs() > PATROL && (nx - self.home.0).signum() == self.vx.signum();
                let wall = far || lvl.hits(nx, self.y, EW, EH, Tile::Stop);
                let ledge = grounded && !lvl.at(front, self.y + EH + 1.0).solid() && lvl.at(front, self.y + EH + 1.0) != Tile::OneWay;
                let spikes = matches!(lvl.at(front, self.y + EH - 1.0), Tile::Spike);
                if wall || ledge || spikes {
                    self.vx = -self.vx;
                } else {
                    self.x = nx;
                }
                self.face = self.vx.signum();
                if self.y > lvl.px_h() + 16.0 {
                    self.alive = false;
                }
            }
            Kind::Flyer => {
                let t = self.t as f32;
                let nx = self.home.0 + crate::sim::sin(t * 0.017) * 30.0;
                self.face = if nx > self.x { 1.0 } else { -1.0 };
                self.x = nx;
                self.y = self.home.1 + crate::sim::sin(t * 0.07) * 5.0;
            }
            Kind::Shade => {
                let (dx, dy) = (target.0 - self.home.0 - EW / 2.0, target.1 - self.home.1 - EH / 2.0);
                let near = (dx * dx + dy * dy).sqrt();
                // `vy` doubles as "awake".
                if near < SHADE_WAKE {
                    self.vy = 1.0;
                } else if near > SHADE_LEASH {
                    self.vy = 0.0;
                }
                let (cx, cy) = self.center();
                let (gx, gy) = if self.vy > 0.0 { target } else { (self.home.0 + EW / 2.0, self.home.1 + EH / 2.0) };
                let (dx, dy) = (gx - cx, gy - cy);
                let d = (dx * dx + dy * dy).sqrt();
                if d > SHADE_SPEED {
                    self.x += dx / d * SHADE_SPEED;
                    self.y += dy / d * SHADE_SPEED;
                    if dx.abs() > 0.5 {
                        self.face = dx.signum();
                    }
                }
            }
            Kind::Turret => {
                let (cx, cy) = self.center();
                // Fixed facing (toward where runners come from): only fires ahead.
                let (dx, dy) = (target.0 - cx, target.1 - cy);
                let ahead = dx * self.face > 0.0;
                if self.t.is_multiple_of(100) && ahead && dx.abs() < 180.0 && dy.abs() < 48.0 {
                    let x = cx + self.face * 4.0;
                    shots.push(Bullet { x, y: cy - 1.0, vx: self.face * 1.25, life: 260 });
                    ev.push(Event::Shoot(x, cy - 1.0));
                }
            }
        }
    }
}

/// A turret's shot: flies straight until it hits something.
#[derive(Clone, Copy, Debug)]
pub struct Bullet {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    life: u16,
}

pub const BULLET_R: f32 = 2.0;

/// A power-up in the level.
#[derive(Clone, Copy, Debug)]
pub struct Item {
    pub kind: Power,
    pub x: f32,
    pub y: f32,
    pub taken: bool,
    /// Frames until a taken orb grows back.
    pub regrow: u16,
}

#[derive(Clone, Copy, Debug)]
pub struct Platform {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub vx: f32,
    pub vy: f32,
}

impl Platform {
    fn new(&(tx, ty, len, axis): &(i32, i32, i32, Axis)) -> Platform {
        let (vx, vy) = match axis {
            Axis::X => (0.6, 0.0),
            Axis::Y => (0.0, -0.6),
        };
        Platform { x: tx as f32 * TILE, y: ty as f32 * TILE + 1.0, w: len as f32 * TILE, vx, vy }
    }

    /// Move, turning at walls and stops; returns how far it went.
    fn step(&mut self, lvl: &Level) -> (f32, f32) {
        let (nx, ny) = (self.x + self.vx, self.y + self.vy);
        if lvl.hits(nx, ny, self.w, PLAT_H, Tile::Stop) || ny < 0.0 || ny > lvl.px_h() - PLAT_H {
            self.vx = -self.vx;
            self.vy = -self.vy;
            return (0.0, 0.0);
        }
        let d = (nx - self.x, ny - self.y);
        (self.x, self.y) = (nx, ny);
        d
    }
}

/// A crumbling block that has been stepped on.
#[derive(Clone, Copy, Debug)]
pub struct Crumbling {
    pub tx: i32,
    pub ty: i32,
    /// Counts down to the fall, then (negative) to growing back.
    pub t: i32,
}

/// Plain sine, so the simulation needs no libm (the cart is `no_std`-ish).
pub fn sin(x: f32) -> f32 {
    use core::f32::consts::{PI, TAU};
    let mut x = x % TAU;
    if x > PI {
        x -= TAU;
    } else if x < -PI {
        x += TAU;
    }
    // Bhaskara-style parabola, refined.
    let y = 4.0 / PI * x - 4.0 / (PI * PI) * x * x.abs();
    0.225 * (y * y.abs() - y) + y
}

// ------------------------------------------------------------------ world

pub struct World {
    pub lvl: Level,
    pub ch: usize,
    pub p: Player,
    pub gems: Vec<bool>,
    pub checkpoint: Option<usize>,
    pub dead_t: u32,
    pub won: bool,
    pub deaths: u32,
    pub frames: u32,
    pub events: Vec<Event>,
    pub enemies: Vec<Enemy>,
    pub bullets: Vec<Bullet>,
    pub items: Vec<Item>,
    pub platforms: Vec<Platform>,
    pub crumbling: Vec<Crumbling>,
    pub kills: u32,
}

impl World {
    pub fn new(lvl: Level, ch: usize) -> World {
        let p = Player::new(lvl.spawn.0, lvl.spawn.1);
        let gems = vec![false; lvl.gems.len()];
        let mut w = World {
            lvl,
            ch,
            p,
            gems,
            checkpoint: None,
            dead_t: 0,
            won: false,
            deaths: 0,
            frames: 0,
            events: Vec::new(),
            enemies: Vec::new(),
            bullets: Vec::new(),
            items: Vec::new(),
            platforms: Vec::new(),
            crumbling: Vec::new(),
            kills: 0,
        };
        w.reset_things();
        w
    }

    pub fn def(&self) -> &'static CharDef {
        &CHARS[self.ch]
    }

    /// Put enemies, power-ups, platforms and blocks back where they started.
    fn reset_things(&mut self) {
        let l = &self.lvl;
        self.enemies = l.enemies.iter().enumerate().map(|(i, &(k, x, y))| Enemy::new(k, x, y, i)).collect();
        self.items = l
            .items
            .iter()
            .map(|&(kind, x, y)| Item { kind, x: x as f32 * TILE, y: y as f32 * TILE, taken: false, regrow: 0 })
            .collect();
        self.platforms = l.platforms.iter().map(Platform::new).collect();
        self.bullets.clear();
        for c in self.crumbling.drain(..) {
            self.lvl.set(c.tx, c.ty, Tile::Crumble);
        }
    }

    fn die(&mut self) {
        let (x, y) = self.p.center();
        self.events.push(Event::Died(x, y));
        self.dead_t = RESPAWN_FRAMES;
        self.deaths += 1;
        self.p.rope = None;
    }

    /// A hit: the shield takes it if there is one.
    fn hurt(&mut self, from_x: f32) {
        if self.p.safe() {
            return;
        }
        if self.p.shield {
            self.p.shield = false;
            self.p.hurt_t = 90;
            self.p.rope = None;
            let away = if self.p.center().0 < from_x { -1.0 } else { 1.0 };
            self.p.vx = away * 2.0;
            self.p.vy = -2.6 * self.p.grav;
            self.events.push(Event::Hurt);
        } else {
            self.die();
        }
    }

    fn respawn(&mut self) {
        let (tx, ty) = match self.checkpoint {
            Some(i) => self.lvl.checkpoints[i],
            None => self.lvl.spawn,
        };
        self.p = Player::new(tx, ty);
        self.reset_things();
    }

    pub fn step(&mut self, inp: &Input) {
        self.events.clear();
        if self.won {
            return;
        }
        self.frames += 1;
        if self.dead_t > 0 {
            self.dead_t -= 1;
            if self.dead_t == 0 {
                self.respawn();
            }
            return;
        }
        let def = &CHARS[self.ch];

        // Platforms move first and carry their rider.
        let riding = self.p.riding;
        let mut moved = vec![(0.0, 0.0); self.platforms.len()];
        for (i, pl) in self.platforms.iter_mut().enumerate() {
            moved[i] = pl.step(&self.lvl);
        }
        if let Some(i) = riding {
            let (dx, dy) = moved[i];
            self.p.move_x(&self.lvl, dx);
            self.p.move_y(&self.lvl, dy);
        }
        let (prev_top, prev_bottom) = (self.p.y, self.p.y + PH);
        self.p.update(def, &self.lvl, inp, &mut self.events);
        self.land_on_platforms(riding, prev_top, prev_bottom);

        self.crumble();
        self.update_enemies(inp);
        if self.dead_t > 0 {
            return;
        }

        let p = &self.p;
        let (px, py) = (p.x, p.y);
        // Hazards.
        let (c0, c1) = ((px / TILE).floor() as i32, ((px + PW - 0.001) / TILE).floor() as i32);
        let (r0, r1) = ((py / TILE).floor() as i32, ((py + PH - 0.001) / TILE).floor() as i32);
        let mut hurt = None;
        let mut zapped = false;
        for ty in r0..=r1 {
            for tx in c0..=c1 {
                let (bx, by) = (tx as f32 * TILE, ty as f32 * TILE);
                let hit = match self.lvl.tile(tx, ty) {
                    Tile::Spike => overlap(px, py, PW, PH, bx + 1.0, by + 3.0, 6.0, 5.0),
                    Tile::SpikeDown => overlap(px, py, PW, PH, bx + 1.0, by, 6.0, 5.0),
                    Tile::Beam if beam_on(self.frames, tx) => {
                        zapped |= overlap(px, py, PW, PH, bx + 2.0, by, 4.0, 8.0);
                        false
                    }
                    _ => false,
                };
                if hit {
                    hurt = Some(bx + 4.0);
                }
            }
        }
        if py > self.lvl.px_h() + 16.0 || py < -64.0 {
            self.die();
            return;
        }
        if zapped && hurt.is_none() {
            // The shield takes one burn and throws the runner clear.
            self.hurt(self.p.center().0);
            if self.dead_t > 0 {
                return;
            }
        }
        if let Some(x) = hurt {
            if !self.p.safe() && !self.p.shield {
                self.die();
                return;
            }
            // Spikes bounce a shielded (or starry) runner back out.
            if !self.p.safe() {
                self.hurt(x);
            }
            self.p.vy = -3.0 * self.p.grav;
            self.p.boosted = true;
        }
        let p = &self.p;
        let (px, py) = (p.x, p.y);
        // Pickups and triggers.
        for (i, &(gx, gy)) in self.lvl.gems.iter().enumerate() {
            if !self.gems[i] && overlap(px, py, PW, PH, gx as f32 * TILE + 1.0, gy as f32 * TILE + 1.0, 6.0, 6.0) {
                self.gems[i] = true;
                self.events.push(Event::Gem(i));
            }
        }
        for it in &mut self.items {
            if it.taken {
                if it.regrow > 0 {
                    it.regrow -= 1;
                    if it.regrow == 0 {
                        it.taken = false;
                    }
                }
                continue;
            }
            if !overlap(px, py, PW, PH, it.x + 1.0, it.y + 1.0, 6.0, 6.0) {
                continue;
            }
            match it.kind {
                // An orb only goes when it would help: in the air.
                Power::Orb if self.p.on_ground => continue,
                Power::Orb => {
                    self.p.refill();
                    it.regrow = ORB_REGROW;
                }
                Power::Shield => self.p.shield = true,
                Power::Boots => self.p.boots_t = BOOTS_FRAMES,
                Power::Star => self.p.star_t = STAR_FRAMES,
            }
            it.taken = true;
            self.events.push(Event::Power(it.kind));
        }
        for (i, &(cx, cy)) in self.lvl.checkpoints.iter().enumerate() {
            if self.checkpoint.is_none_or(|c| c < i)
                && overlap(px, py, PW, PH, cx as f32 * TILE, cy as f32 * TILE - 8.0, 8.0, 16.0)
            {
                self.checkpoint = Some(i);
                self.events.push(Event::Checkpoint(i));
            }
        }
        let (gx, gy) = self.lvl.goal;
        if overlap(px, py, PW, PH, gx as f32 * TILE, (gy - 1) as f32 * TILE, 8.0, 16.0) {
            self.won = true;
            self.events.push(Event::Goal);
        }
    }

    /// Catch a runner falling onto a platform's surface this frame.
    fn land_on_platforms(&mut self, was: Option<usize>, prev_top: f32, prev_bottom: f32) {
        let p = &mut self.p;
        if p.dash_t > 0 && p.vy * p.grav < 0.0 {
            return;
        }
        for (i, pl) in self.platforms.iter().enumerate() {
            if !(p.x + PW > pl.x && p.x < pl.x + pl.w) {
                continue;
            }
            let land = if p.grav > 0.0 {
                p.vy >= 0.0 && prev_bottom <= pl.y + 0.6 + pl.vy.max(0.0) && p.y + PH >= pl.y
            } else {
                let bottom = pl.y + PLAT_H;
                p.vy <= 0.0 && prev_top >= bottom - 0.6 + pl.vy.min(0.0) && p.y <= bottom
            };
            if land {
                let surface = if p.grav > 0.0 { pl.y } else { pl.y + PLAT_H };
                p.land_on(surface, i);
                if was.is_none() {
                    self.events.push(Event::Land);
                }
                p.walk += p.vx.abs();
                return;
            }
        }
    }

    /// Blocks under the runner start to shake; shaking ones fall; fallen ones grow back.
    fn crumble(&mut self) {
        let p = &self.p;
        if p.on_ground && p.riding.is_none() {
            let feet = if p.grav > 0.0 { p.y + PH + 0.5 } else { p.y - 0.5 };
            let ty = (feet / TILE).floor() as i32;
            let (c0, c1) = ((p.x / TILE).floor() as i32, ((p.x + PW - 0.001) / TILE).floor() as i32);
            for tx in c0..=c1 {
                if self.lvl.tile(tx, ty) == Tile::Crumble && !self.crumbling.iter().any(|c| c.tx == tx && c.ty == ty) {
                    self.crumbling.push(Crumbling { tx, ty, t: CRUMBLE_FRAMES });
                    self.events.push(Event::Crack(tx, ty));
                }
            }
        }
        let (px, py) = (self.p.x, self.p.y);
        let mut i = 0;
        while i < self.crumbling.len() {
            let c = &mut self.crumbling[i];
            if c.t > 0 {
                c.t -= 1;
                if c.t == 0 {
                    self.lvl.set(c.tx, c.ty, Tile::Empty);
                    c.t = -REGROW_FRAMES;
                    self.events.push(Event::Crumble(c.tx, c.ty));
                }
            } else {
                c.t += 1;
            }
            if c.t == 0 {
                let (bx, by) = (c.tx as f32 * TILE, c.ty as f32 * TILE);
                // Don't grow back inside the runner.
                if overlap(px, py, PW, PH, bx, by, TILE, TILE) {
                    c.t = -1;
                } else {
                    self.lvl.set(c.tx, c.ty, Tile::Crumble);
                    self.crumbling.swap_remove(i);
                    continue;
                }
            }
            i += 1;
        }
    }

    fn update_enemies(&mut self, inp: &Input) {
        let target = self.p.center();
        for e in &mut self.enemies {
            e.update(&self.lvl, target, &mut self.bullets, &mut self.events);
        }
        for b in &mut self.bullets {
            b.x += b.vx;
            b.life = b.life.saturating_sub(1);
            if self.lvl.at(b.x, b.y).solid() {
                b.life = 0;
            }
        }
        let def = &CHARS[self.ch];
        let p = &self.p;
        let (px, py) = (p.x, p.y);
        // Shots.
        let mut hit_by = None;
        for b in &mut self.bullets {
            if b.life > 0 && overlap(px, py, PW, PH, b.x - BULLET_R, b.y - BULLET_R, BULLET_R * 2.0, BULLET_R * 2.0) {
                b.life = 0;
                if !p.deadly() {
                    hit_by = Some(b.x);
                }
            }
        }
        self.bullets.retain(|b| b.life > 0);
        // Bodies.
        for i in 0..self.enemies.len() {
            let e = &self.enemies[i];
            if !e.alive || !overlap(px + 0.5, py + 0.5, PW - 1.0, PH - 1.0, e.x, e.y, EW, EH) {
                continue;
            }
            let (ex, ey) = e.center();
            let p = &self.p;
            // Feet first (head first upside down), coming down onto it.
            let stomp = e.stompable()
                && if p.grav > 0.0 {
                    p.vy > 0.0 && p.y + PH - p.vy <= e.y + 3.5
                } else {
                    p.vy < 0.0 && p.y - p.vy >= e.y + EH - 3.5
                };
            if p.deadly() {
                self.enemies[i].alive = false;
                self.kills += 1;
                self.events.push(Event::Kill(ex, ey));
            } else if stomp {
                self.enemies[i].alive = false;
                self.kills += 1;
                self.p.bounce(def, inp.a);
                self.events.push(Event::Stomp(ex, ey));
            } else {
                hit_by = Some(ex);
            }
        }
        if let Some(x) = hit_by {
            self.hurt(x);
        }
    }
}
