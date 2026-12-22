//! The rules: walking, the six abilities, foes, and going from place to
//! place. No console calls, so this builds natively and is tested.

use crate::world::*;

#[derive(Clone, Copy, Default)]
pub struct Input {
    pub dx: f32,
    pub dy: f32,
    /// Use what is in front of you, or swing the shears.
    pub act: bool,
    pub dash: bool,
    pub shoot: bool,
    pub hush: bool,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Event {
    Swing,
    Cut(f32, f32),
    Dash,
    Fall,
    Shoot,
    Melt(f32, f32),
    HushOn,
    HushOff,
    Hurt,
    FoeHit(f32, f32),
    FoeDie(f32, f32, FoeKind),
    FoeShot,
    Windup,
    Ability(u8),
    Keepsake,
    Heal,
    Use(Kind),
    /// Walked into something an ability you lack would get you past.
    Blocked(Tile),
    /// A stairwell door to a place not yet reached on foot.
    Sealed,
    Died,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Travel {
    Area { to: usize, from: usize },
    Wake,
    Sleep,
    Hall,
    Morning,
    Street,
}

/// What is kept between sessions.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct Progress {
    pub abil: u8,
    pub keeps: u8,
    /// Bit `n`: area `n` has been walked into.
    pub visited: u8,
    pub ended: bool,
}

impl Progress {
    pub fn to_bytes(self) -> [u8; 5] {
        [0xD7, self.abil, self.keeps, self.visited, self.ended as u8]
    }
    pub fn from_bytes(b: &[u8]) -> Option<Progress> {
        (b.len() >= 5 && b[0] == 0xD7).then(|| Progress {
            abil: b[1] & ALL,
            keeps: b[2] & ALL,
            visited: b[3],
            ended: b[4] != 0,
        })
    }
}

#[derive(Clone, Copy, Default)]
pub struct Player {
    pub x: f32,
    pub y: f32,
    /// Facing, a unit vector.
    pub fx: f32,
    pub fy: f32,
    pub hp: i32,
    pub inv: i32,
    pub swing: i32,
    pub dash: i32,
    pub dash_cd: i32,
    extra: i32,
    ddx: f32,
    ddy: f32,
    from: (f32, f32),
    pub shoot_cd: i32,
    pub hush: i32,
    pub hush_cd: i32,
    pub stun: i32,
    /// Distance walked, for the legs.
    pub walk: f32,
}

#[derive(Clone, Copy)]
pub struct Foe {
    pub kind: FoeKind,
    pub x: f32,
    pub y: f32,
    pub hp: i32,
    pub max: i32,
    pub r: f32,
    pub state: u8,
    pub t: i32,
    pub n: u32,
    pub vx: f32,
    pub vy: f32,
    pub hit: i32,
}

#[derive(Clone, Copy)]
pub struct Shot {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: i32,
    pub mine: bool,
}

pub const HALF: f32 = 5.0;
pub const HUSH_TIME: i32 = 110;

pub struct Sim {
    pub area: usize,
    pub map: Map,
    pub things: Vec<Thing>,
    pub foes: Vec<Foe>,
    pub shots: Vec<Shot>,
    /// Motes a foe leaves: x, y, frames left. Each mends a heart.
    pub motes: Vec<(f32, f32, i32)>,
    pub p: Player,
    pub prog: Progress,
    pub events: Vec<Event>,
    /// A journey waiting on [`Sim::travel`]; nothing moves until it is taken.
    pub pending: Option<Travel>,
    /// Nothing can hurt the player (for the test bot).
    pub god: bool,
    pub t: u32,
    lock: bool,
    rng: Rng,
}

impl Sim {
    pub fn new(prog: Progress) -> Sim {
        let mut s = Sim {
            area: APT,
            map: Map::new(1, 1),
            things: Vec::new(),
            foes: Vec::new(),
            shots: Vec::new(),
            motes: Vec::new(),
            p: Player { fy: 1.0, ..Player::default() },
            prog,
            events: Vec::new(),
            pending: None,
            god: false,
            t: 0,
            lock: false,
            rng: Rng(0xC0FF_EE11),
        };
        s.enter(APT, None);
        s
    }

    pub fn has(&self, a: u8) -> bool {
        self.prog.abil & a != 0
    }
    pub fn max_hp(&self) -> i32 {
        4 + self.prog.keeps.count_ones() as i32
    }
    /// The flat by daylight, after the door.
    pub fn morning(&self) -> bool {
        self.area == APT && self.prog.ended
    }
    pub fn guardian(&self) -> Option<&Foe> {
        self.foes.iter().find(|f| matches!(f.kind, FoeKind::Guardian | FoeKind::Door))
    }

    fn enter(&mut self, area: usize, from: Option<usize>) {
        let b = build(area);
        self.area = area;
        self.map = b.map;
        self.things = b.things;
        self.shots.clear();
        self.motes.clear();
        self.foes.clear();
        for (kind, x, y) in b.spawns {
            if kind == FoeKind::Guardian && self.has(1 << (area - 1)) {
                continue;
            }
            let (hp, r) = match kind {
                FoeKind::Moth => (2, 4.0),
                FoeKind::Lunger => (3, 6.0),
                FoeKind::Spitter => (2, 6.0),
                FoeKind::Guardian => (10 + 3 * area as i32, 11.0),
                FoeKind::Door => (44, 15.0),
            };
            self.foes.push(Foe { kind, x, y, hp, max: hp, r, state: 0, t: 0, n: 0, vx: 0.0, vy: 0.0, hit: 0 });
        }
        let keeps = self.prog.keeps;
        self.things.retain(|t| !matches!(t.kind, Kind::Keepsake(i) if keeps & (1 << i) != 0));
        let at = from.and_then(|f| self.things.iter().find(|t| t.kind == Kind::Portal(f)));
        let (x, y) = at.map_or(b.start, |t| (t.x, t.y));
        let keep = self.p;
        self.p = Player { x, y, fx: 0.0, fy: 1.0, hp: keep.hp, ..Player::default() };
        self.p.from = (x, y);
        if area == APT || area == HUB || self.p.hp <= 0 {
            self.p.hp = self.max_hp();
        }
        if (1..=6).contains(&area) {
            self.prog.visited |= 1 << area;
        }
        self.lock = true;
    }

    /// Make the pending journey. Returns it, so the caller can mark it.
    pub fn travel(&mut self) -> Option<Travel> {
        let t = self.pending.take()?;
        match t {
            Travel::Area { to, from } => self.enter(to, Some(from)),
            Travel::Wake | Travel::Morning => self.enter(APT, None),
            Travel::Sleep => self.enter(HUB, None),
            Travel::Hall => self.enter(HALL, None),
            Travel::Street => {}
        }
        Some(t)
    }

    /// Wake up from anywhere in a dream.
    pub fn wake(&mut self) {
        if self.area != APT && self.pending.is_none() {
            self.pending = Some(Travel::Wake);
        }
    }

    fn stand(&self, t: Tile) -> bool {
        match t {
            Tile::Floor => true,
            Tile::Gap => self.p.dash > 0,
            Tile::Dark => self.has(LAMP),
            Tile::Water => self.has(FLOAT),
            Tile::Grate => self.p.hush > 0,
            _ => false,
        }
    }
    fn corners(x: f32, y: f32, h: f32) -> [(f32, f32); 4] {
        [(x - h, y - h), (x + h, y - h), (x - h, y + h), (x + h, y + h)]
    }
    fn fits(&self, x: f32, y: f32) -> bool {
        Self::corners(x, y, HALF).iter().all(|&(cx, cy)| self.stand(self.map.at(cx, cy)))
    }
    /// Whether the player is standing on any of `t`.
    pub fn over(&self, t: Tile) -> bool {
        Self::corners(self.p.x, self.p.y, HALF).iter().any(|&(cx, cy)| self.map.at(cx, cy) == t)
    }
    /// Move by an amount, each axis on its own. True if something stopped it.
    /// Walking straight at the lip of an opening slides you round into it.
    fn step(&mut self, mx: f32, my: f32) -> bool {
        let mut blocked = false;
        if mx != 0.0 {
            if self.fits(self.p.x + mx, self.p.y) {
                self.p.x += mx;
            } else if my == 0.0 && self.p.dash == 0 {
                let slide = [1.0, -1.0].into_iter().find(|s| self.fits(self.p.x + mx, self.p.y + s * 6.0) && self.fits(self.p.x, self.p.y + s));
                match slide {
                    Some(s) => self.p.y += s,
                    None => blocked = true,
                }
            } else {
                blocked = true;
            }
        }
        if my != 0.0 {
            if self.fits(self.p.x, self.p.y + my) {
                self.p.y += my;
            } else if mx == 0.0 && self.p.dash == 0 {
                let slide = [1.0, -1.0].into_iter().find(|s| self.fits(self.p.x + s * 6.0, self.p.y + my) && self.fits(self.p.x + s, self.p.y));
                match slide {
                    Some(s) => self.p.x += s,
                    None => blocked = true,
                }
            } else {
                blocked = true;
            }
        }
        blocked
    }

    pub fn update(&mut self, inp: Input) {
        self.events.clear();
        if self.pending.is_some() {
            return;
        }
        self.t += 1;
        self.player(inp);
        self.touch();
        self.foes_update();
        self.shots_update();
        self.reap();
        let (px, py, full) = (self.p.x, self.p.y, self.p.hp >= self.max_hp());
        let mut healed = 0;
        self.motes.retain_mut(|m| {
            m.2 -= 1;
            if !full && healed == 0 && (m.0 - px).abs() < 9.0 && (m.1 - py).abs() < 9.0 {
                healed += 1;
                return false;
            }
            m.2 > 0
        });
        if healed > 0 {
            self.p.hp += 1;
            self.events.push(Event::Heal);
        }
        if self.p.hp <= 0 && self.pending.is_none() {
            self.events.push(Event::Died);
            self.pending = Some(Travel::Wake);
        }
    }

    fn player(&mut self, inp: Input) {
        let dream = self.area != APT;
        let p = &mut self.p;
        for t in [&mut p.inv, &mut p.dash_cd, &mut p.shoot_cd, &mut p.hush_cd, &mut p.stun, &mut p.swing] {
            *t = (*t - 1).max(0);
        }
        let (mut dx, mut dy) = (inp.dx, inp.dy);
        if p.stun > 0 {
            (dx, dy) = (0.0, 0.0);
        }
        let len = (dx * dx + dy * dy).sqrt();
        let moving = len > 0.0;
        if moving {
            (dx, dy) = (dx / len, dy / len);
            if p.dash == 0 && p.swing == 0 {
                (p.fx, p.fy) = (dx, dy);
            }
        }
        let free = p.stun == 0;

        if inp.act && free {
            if let Some(kind) = self.usable() {
                self.use_thing(kind);
            } else if dream && self.has(SHEARS) && self.p.swing == 0 && self.p.hush == 0 {
                self.p.swing = 16;
                self.events.push(Event::Swing);
            }
        }
        if self.p.swing == 11 {
            self.slash();
        }
        if inp.shoot && free && dream && self.has(EMBER) && self.p.shoot_cd == 0 && self.p.hush == 0 {
            let p = &mut self.p;
            p.shoot_cd = 34;
            let s = Shot { x: p.x + p.fx * 7.0, y: p.y + p.fy * 7.0, vx: p.fx * 3.6, vy: p.fy * 3.6, life: 42, mine: true };
            self.shots.push(s);
            self.events.push(Event::Shoot);
        }
        if inp.hush && free && dream && self.has(HUSH) && self.p.hush == 0 && self.p.hush_cd == 0 {
            self.p.hush = HUSH_TIME;
            self.events.push(Event::HushOn);
        }
        if self.p.hush > 0 {
            self.p.hush -= 1;
            if self.p.hush == 0 {
                // It doesn't let go of you halfway through a grate.
                if self.over(Tile::Grate) {
                    self.p.hush = 1;
                } else {
                    self.p.hush_cd = 110;
                    self.events.push(Event::HushOff);
                }
            }
        }
        if inp.dash && free && dream && self.has(STRIDE) && self.p.dash == 0 && self.p.dash_cd == 0 {
            let p = &mut self.p;
            p.dash = 14;
            p.extra = 0;
            (p.ddx, p.ddy) = (p.fx, p.fy);
            p.from = (p.x, p.y);
            self.events.push(Event::Dash);
        }

        if self.p.dash > 0 {
            let (mx, my) = (self.p.ddx * 4.0, self.p.ddy * 4.0);
            self.step(mx, my);
            self.p.dash -= 1;
            if self.p.dash == 0 {
                if self.over(Tile::Gap) {
                    if self.p.extra < 8 {
                        // Carry a little further to the far edge.
                        self.p.extra += 1;
                        self.p.dash = 1;
                    } else {
                        (self.p.x, self.p.y) = self.p.from;
                        self.p.stun = 24;
                        self.events.push(Event::Fall);
                    }
                }
                if self.p.dash == 0 {
                    self.p.dash_cd = 22;
                }
            }
        } else if moving {
            let mut sp = if dream { 1.5 } else { 1.0 };
            if self.over(Tile::Water) {
                sp *= 0.7;
            }
            let blocked = self.step(dx * sp, dy * sp);
            self.p.walk += sp;
            if blocked {
                let t = self.map.at(self.p.x + dx * 12.0, self.p.y + dy * 12.0);
                if t.needs().is_some_and(|n| n != 0) && !self.stand(t) {
                    self.events.push(Event::Blocked(t));
                }
            }
        }
    }

    /// The thing within reach that the action button would use.
    pub fn usable(&self) -> Option<Kind> {
        let mut best: Option<(f32, Kind)> = None;
        for t in &self.things {
            if matches!(t.kind, Kind::Shrine(_) | Kind::Keepsake(_) | Kind::Portal(_) | Kind::Echo(_)) {
                continue;
            }
            let d = (t.x - self.p.x).hypot(t.y - self.p.y);
            if d < 27.0 && best.is_none_or(|b| d < b.0) {
                best = Some((d, t.kind));
            }
        }
        best.map(|b| b.1)
    }

    fn use_thing(&mut self, kind: Kind) {
        self.events.push(Event::Use(kind));
        match kind {
            Kind::Bed => self.pending = Some(Travel::Sleep),
            Kind::Landing => self.pending = Some(Travel::Wake),
            Kind::Door if self.prog.ended => self.pending = Some(Travel::Street),
            Kind::Door if self.prog.abil == ALL => self.pending = Some(Travel::Hall),
            _ => {}
        }
    }

    fn slash(&mut self) {
        let (px, py, fx, fy) = (self.p.x, self.p.y, self.p.fx, self.p.fy);
        for i in 0..self.foes.len() {
            let f = self.foes[i];
            let (dx, dy) = (f.x - px, f.y - py);
            let d = dx.hypot(dy).max(0.01);
            if d < 22.0 + f.r && (d < 10.0 || (dx * fx + dy * fy) / d > 0.15) {
                self.hurt_foe(i, 1, fx, fy);
            }
        }
        for (a, b) in [(12.0, 0.0), (22.0, 0.0), (13.0, -8.0), (13.0, 8.0), (23.0, -8.0), (23.0, 8.0)] {
            let (x, y) = (px + fx * a - fy * b, py + fy * a + fx * b);
            if self.map.at(x, y) == Tile::Bramble {
                let (tx, ty) = ((x / TS).floor() as i32, (y / TS).floor() as i32);
                self.map.set(tx, ty, Tile::Floor);
                self.events.push(Event::Cut(tx as f32 * TS + 8.0, ty as f32 * TS + 8.0));
            }
        }
    }

    fn hurt_foe(&mut self, i: usize, dmg: i32, kx: f32, ky: f32) {
        let f = &mut self.foes[i];
        f.hp -= dmg;
        f.hit = 8;
        let (x, y, kind) = (f.x, f.y, f.kind);
        self.events.push(Event::FoeHit(x, y));
        if !matches!(kind, FoeKind::Guardian | FoeKind::Door | FoeKind::Spitter) {
            let mut f = self.foes[i];
            self.foe_move(&mut f, kx * 7.0, ky * 7.0);
            self.foes[i] = f;
        }
    }

    fn reap(&mut self) {
        let mut i = 0;
        while i < self.foes.len() {
            let f = self.foes[i];
            if f.hp > 0 {
                i += 1;
                continue;
            }
            self.foes.swap_remove(i);
            self.events.push(Event::FoeDie(f.x, f.y, f.kind));
            match f.kind {
                FoeKind::Door => {
                    self.prog.ended = true;
                    self.pending = Some(Travel::Morning);
                }
                FoeKind::Guardian => self.shots.clear(),
                _ => {
                    if self.rng.f() < 0.35 {
                        self.motes.push((f.x, f.y, 600));
                    }
                }
            }
        }
    }

    fn touch(&mut self) {
        let (px, py) = (self.p.x, self.p.y);
        let near = |t: &Thing, r: f32| (t.x - px).hypot(t.y - py) < r;
        if !self.things.iter().any(|t| matches!(t.kind, Kind::Portal(_)) && near(t, 15.0)) {
            self.lock = false;
        }
        let guarded = self.guardian().is_some();
        for i in 0..self.things.len() {
            let t = self.things[i];
            match t.kind {
                Kind::Portal(to) if near(&t, 9.0) && !self.lock => {
                    if self.area == HUB && to != 1 && self.prog.visited & (1 << to) == 0 {
                        self.lock = true;
                        self.events.push(Event::Sealed);
                    } else {
                        self.pending = Some(Travel::Area { to, from: self.area });
                    }
                }
                Kind::Shrine(a) if near(&t, 12.0) && !guarded && !self.has(1 << a) => {
                    self.prog.abil |= 1 << a;
                    self.p.hp = self.max_hp();
                    self.events.push(Event::Ability(a));
                }
                Kind::Keepsake(k) if near(&t, 12.0) && self.prog.keeps & (1 << k) == 0 => {
                    self.prog.keeps |= 1 << k;
                    self.p.hp = self.max_hp();
                    self.events.push(Event::Keepsake);
                }
                _ => {}
            }
        }
        let keeps = self.prog.keeps;
        self.things.retain(|t| !matches!(t.kind, Kind::Keepsake(i) if keeps & (1 << i) != 0));
    }

    fn foe_move(&self, f: &mut Foe, mx: f32, my: f32) -> bool {
        let fly = f.kind == FoeKind::Moth;
        let ok = |x: f32, y: f32| {
            Self::corners(x, y, f.r.min(6.0)).iter().all(|&(cx, cy)| match self.map.at(cx, cy) {
                Tile::Floor | Tile::Dark => true,
                Tile::Gap | Tile::Water => fly,
                _ => false,
            })
        };
        let mut blocked = false;
        if ok(f.x + mx, f.y) {
            f.x += mx;
        } else {
            blocked = true;
        }
        if ok(f.x, f.y + my) {
            f.y += my;
        } else {
            blocked = true;
        }
        blocked
    }

    fn hurt(&mut self, kx: f32, ky: f32) {
        if self.god || self.p.inv > 0 || self.p.hush > 0 || self.p.dash > 0 {
            return;
        }
        self.p.hp -= 1;
        self.p.inv = 70;
        self.p.swing = 0;
        self.events.push(Event::Hurt);
        self.step(kx * 8.0, 0.0);
        self.step(0.0, ky * 8.0);
    }

    fn foes_update(&mut self) {
        let mut foes = std::mem::take(&mut self.foes);
        let (px, py) = (self.p.x, self.p.y);
        let seen = self.p.hush == 0;
        let area = self.area;
        let mut born: Vec<Foe> = Vec::new();
        let mut touched = None;
        let count = foes.len();
        for f in foes.iter_mut() {
            f.hit = (f.hit - 1).max(0);
            let (dx, dy) = (px - f.x, py - f.y);
            let d = dx.hypot(dy).max(0.01);
            let (ux, uy) = (dx / d, dy / d);
            let mut fire: Vec<(f32, f32, f32)> = Vec::new(); // direction, speed
            let ring = |n: u32, sp: f32, off: f32, fire: &mut Vec<(f32, f32, f32)>| {
                for k in 0..n {
                    let a = off + k as f32 * std::f32::consts::TAU / n as f32;
                    fire.push((a.cos(), a.sin(), sp));
                }
            };
            let fan = |n: i32, spread: f32, sp: f32, fire: &mut Vec<(f32, f32, f32)>| {
                for k in 0..n {
                    let a = (k - n / 2) as f32 * spread;
                    let (s, c) = a.sin_cos();
                    fire.push((ux * c - uy * s, ux * s + uy * c, sp));
                }
            };
            match f.kind {
                FoeKind::Moth => {
                    if seen && d < 120.0 {
                        f.vx += ux * 0.05;
                        f.vy += uy * 0.05;
                    } else {
                        f.vx += (self.rng.f() - 0.5) * 0.08;
                        f.vy += (self.rng.f() - 0.5) * 0.08;
                    }
                    let v = f.vx.hypot(f.vy);
                    if v > 0.75 {
                        f.vx *= 0.75 / v;
                        f.vy *= 0.75 / v;
                    }
                    let (vx, vy) = (f.vx, f.vy);
                    if self.foe_move(f, vx, vy) {
                        f.vx *= -0.5;
                        f.vy *= -0.5;
                    }
                }
                FoeKind::Lunger => match f.state {
                    0 => {
                        if seen && d < 130.0 {
                            self.foe_move(f, ux * 0.55, uy * 0.55);
                            if d < 60.0 {
                                f.state = 1;
                                f.t = 28;
                                self.events.push(Event::Windup);
                            }
                        }
                    }
                    1 => {
                        (f.vx, f.vy) = (ux * 3.2, uy * 3.2);
                        f.t -= 1;
                        if f.t <= 0 {
                            f.state = 2;
                            f.t = 16;
                        }
                    }
                    2 => {
                        let (vx, vy) = (f.vx, f.vy);
                        self.foe_move(f, vx, vy);
                        f.t -= 1;
                        if f.t <= 0 {
                            f.state = 3;
                            f.t = 45;
                        }
                    }
                    _ => {
                        f.t -= 1;
                        if f.t <= 0 {
                            f.state = 0;
                        }
                    }
                },
                FoeKind::Spitter => {
                    f.t += 1;
                    if !(seen && d < 150.0) {
                        f.t = f.t.min(60);
                    }
                    if f.t >= 110 {
                        f.t = 0;
                        fire.push((ux, uy, 1.4));
                    }
                }
                FoeKind::Guardian => match f.state {
                    0 => {
                        if seen {
                            let sp = 0.45 + 0.04 * area as f32;
                            self.foe_move(f, ux * sp, uy * sp);
                        }
                        f.t += 1;
                        if f.t >= 90 {
                            f.state = 1;
                            f.t = 30;
                            self.events.push(Event::Windup);
                        }
                    }
                    1 => {
                        f.t -= 1;
                        if f.t <= 0 {
                            let k = f.n % if area >= 4 { 3 } else { 2 };
                            f.n += 1;
                            match k {
                                0 => {
                                    (f.vx, f.vy) = (ux * 3.4, uy * 3.4);
                                    f.state = 2;
                                    f.t = 22;
                                }
                                1 => {
                                    ring(8 + area as u32, 1.5, f.n as f32 * 0.4, &mut fire);
                                    f.state = 0;
                                    f.t = 0;
                                }
                                _ => {
                                    f.state = 3;
                                    f.t = 36;
                                }
                            }
                        }
                    }
                    2 => {
                        let (vx, vy) = (f.vx, f.vy);
                        self.foe_move(f, vx, vy);
                        f.t -= 1;
                        if f.t <= 0 {
                            f.state = 0;
                            f.t = 30;
                        }
                    }
                    _ => {
                        if f.t % 12 == 0 {
                            fan(5, 0.26, 1.7, &mut fire);
                        }
                        f.t -= 1;
                        if f.t <= 0 {
                            f.state = 0;
                            f.t = 0;
                        }
                    }
                },
                FoeKind::Door => {
                    let period = if f.hp * 2 < f.max { 100 } else { 140 };
                    f.t += 1;
                    f.state = (f.t >= period - 30) as u8;
                    if f.t == period - 30 {
                        self.events.push(Event::Windup);
                    }
                    if f.t >= period && d < 260.0 {
                        f.t = 0;
                        match f.n % 4 {
                            0 => fan(7, 0.22, 1.6, &mut fire),
                            1 => ring(14, 1.3, f.n as f32 * 0.3, &mut fire),
                            2 if count + born.len() < 6 => {
                                for sx in [-34.0, 34.0] {
                                    born.push(Foe {
                                        kind: FoeKind::Moth,
                                        x: f.x + sx,
                                        y: f.y + 26.0,
                                        hp: 2,
                                        max: 2,
                                        r: 4.0,
                                        state: 0,
                                        t: 0,
                                        n: 0,
                                        vx: 0.0,
                                        vy: 0.0,
                                        hit: 0,
                                    });
                                }
                            }
                            2 => fan(9, 0.3, 1.4, &mut fire),
                            _ => {
                                ring(10, 1.2, 0.0, &mut fire);
                                ring(10, 1.9, 0.31, &mut fire);
                            }
                        }
                        f.n += 1;
                    } else if f.t >= period {
                        f.t = 0;
                    }
                }
            }
            if !fire.is_empty() {
                self.events.push(Event::FoeShot);
            }
            for (vx, vy, sp) in fire {
                self.shots.push(Shot { x: f.x, y: f.y, vx: vx * sp, vy: vy * sp, life: 260, mine: false });
            }
            if d < f.r + 5.0 && seen {
                touched = Some((ux, uy));
            }
        }
        foes.extend(born);
        self.foes = foes;
        if let Some((ux, uy)) = touched {
            self.hurt(ux, uy);
        }
    }

    fn shots_update(&mut self) {
        let mut shots = std::mem::take(&mut self.shots);
        let mut struck = None;
        shots.retain_mut(|s| {
            s.x += s.vx;
            s.y += s.vy;
            s.life -= 1;
            if s.life <= 0 {
                return false;
            }
            let t = self.map.at(s.x, s.y);
            match t {
                Tile::Wall | Tile::Void => return false,
                Tile::Bramble | Tile::Ice => {
                    if s.mine {
                        self.clear_from(s.x, s.y, t);
                    }
                    return false;
                }
                _ => {}
            }
            if s.mine {
                for i in 0..self.foes.len() {
                    let f = self.foes[i];
                    if f.hp > 0 && (f.x - s.x).hypot(f.y - s.y) < f.r + 3.0 {
                        let v = s.vx.hypot(s.vy).max(0.01);
                        self.hurt_foe(i, 2, s.vx / v, s.vy / v);
                        return false;
                    }
                }
            } else if (self.p.x - s.x).hypot(self.p.y - s.y) < 6.0 && self.p.hush == 0 && self.p.dash == 0 {
                if self.p.inv == 0 {
                    struck = Some((s.vx.signum(), s.vy.signum()));
                    return false;
                }
            }
            true
        });
        self.shots = shots;
        if let Some((kx, ky)) = struck {
            self.hurt(kx * 0.5, ky * 0.5);
        }
    }

    /// An ember takes the whole of what it lands on: ice melts, brambles burn.
    fn clear_from(&mut self, x: f32, y: f32, kind: Tile) {
        let mut stack = vec![((x / TS).floor() as i32, (y / TS).floor() as i32)];
        let mut n = 0;
        while let Some((tx, ty)) = stack.pop() {
            if self.map.get(tx, ty) != kind || n >= 48 {
                continue;
            }
            n += 1;
            self.map.set(tx, ty, Tile::Floor);
            let c = (tx as f32 * TS + 8.0, ty as f32 * TS + 8.0);
            self.events.push(if kind == Tile::Ice { Event::Melt(c.0, c.1) } else { Event::Cut(c.0, c.1) });
            stack.extend([(tx + 1, ty), (tx - 1, ty), (tx, ty + 1), (tx, ty - 1)]);
        }
    }
}
