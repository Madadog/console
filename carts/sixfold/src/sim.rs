//! Game simulation: tiles, characters, physics and world rules.
//! Pure Rust with no console calls, so it also builds natively for tests.

pub const TILE: f32 = 8.0;
pub const PW: f32 = 6.0;
pub const PH: f32 = 7.0;
pub const RESPAWN_FRAMES: u32 = 45;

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
}

impl Tile {
    pub fn solid(self) -> bool {
        matches!(self, Tile::Solid | Tile::Brick)
    }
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
}

impl Level {
    /// Parse an ASCII map. Rows may be ragged; short rows are padded with air.
    ///
    /// `#` ground  `B` brick  `=` one-way platform  `^` spikes  `v` ceiling spikes
    /// `o` spring  `*` gem  `S` spawn  `C` checkpoint  `G` goal (2 tiles tall, bottom here)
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
        };
        for (y, row) in rows.iter().enumerate() {
            for (x, ch) in row.bytes().enumerate() {
                let (x, y) = (x as i32, y as i32);
                let t = match ch {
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
        }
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
        let run = if self.gliding { def.run * 1.3 } else { def.run };
        if self.wall_lock > 0 {
            self.wall_lock -= 1;
        } else if dir != 0.0 {
            let a = if self.on_ground { def.accel } else { def.accel * def.air_control };
            if self.vx * dir > run {
                // Moving faster than run speed (after a dash/swing): bleed off slowly.
                self.vx = approach(self.vx, dir * run, def.friction * 0.25);
            } else {
                self.vx = approach(self.vx, dir * run, a);
            }
        } else {
            let f = if self.on_ground { def.friction } else { def.friction * 0.3 };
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
        if self.on_ground && !was_ground {
            ev.push(Event::Land);
        }
        if self.on_ground {
            self.walk += self.vx.abs();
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
}

impl World {
    pub fn new(lvl: Level, ch: usize) -> World {
        let p = Player::new(lvl.spawn.0, lvl.spawn.1);
        let gems = vec![false; lvl.gems.len()];
        World { lvl, ch, p, gems, checkpoint: None, dead_t: 0, won: false, deaths: 0, frames: 0, events: Vec::new() }
    }

    pub fn def(&self) -> &'static CharDef {
        &CHARS[self.ch]
    }

    fn die(&mut self) {
        let (x, y) = self.p.center();
        self.events.push(Event::Died(x, y));
        self.dead_t = RESPAWN_FRAMES;
        self.deaths += 1;
        self.p.rope = None;
    }

    fn respawn(&mut self) {
        let (tx, ty) = match self.checkpoint {
            Some(i) => self.lvl.checkpoints[i],
            None => self.lvl.spawn,
        };
        self.p = Player::new(tx, ty);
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
        self.p.update(def, &self.lvl, inp, &mut self.events);

        let p = &self.p;
        let (px, py) = (p.x, p.y);
        // Hazards.
        let (c0, c1) = ((px / TILE).floor() as i32, ((px + PW - 0.001) / TILE).floor() as i32);
        let (r0, r1) = ((py / TILE).floor() as i32, ((py + PH - 0.001) / TILE).floor() as i32);
        let mut hurt = false;
        for ty in r0..=r1 {
            for tx in c0..=c1 {
                let (bx, by) = (tx as f32 * TILE, ty as f32 * TILE);
                hurt |= match self.lvl.tile(tx, ty) {
                    Tile::Spike => overlap(px, py, PW, PH, bx + 1.0, by + 3.0, 6.0, 5.0),
                    Tile::SpikeDown => overlap(px, py, PW, PH, bx + 1.0, by, 6.0, 5.0),
                    _ => false,
                };
            }
        }
        if hurt || py > self.lvl.px_h() + 16.0 || py < -64.0 {
            self.die();
            return;
        }
        // Pickups and triggers.
        for (i, &(gx, gy)) in self.lvl.gems.iter().enumerate() {
            if !self.gems[i] && overlap(px, py, PW, PH, gx as f32 * TILE + 1.0, gy as f32 * TILE + 1.0, 6.0, 6.0) {
                self.gems[i] = true;
                self.events.push(Event::Gem(i));
            }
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
}
