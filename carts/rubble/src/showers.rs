//! What the weather does to the open country. Of what falls from the sky, a few
//! cells are real: rain leaves puddles and puts out fires, snow, ash and sand
//! lie about thinly, and lightning strikes whatever sticks out. What the weather
//! leaves is marked as fleeting: it goes again by itself, and is gone once
//! nobody looks, so it never piles up.

use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::lands::Ground;
use crate::ops::Op;
use crate::sim::*;
use crate::sky::{self, *};
use crate::world::World;

/// Rows at the window's edge that rest.
const REST: i32 = 10;
/// Nothing that falls gets further down a hole than this.
const HOLE: i32 = 14;
/// How deep puddles, snow and dust get where they fall.
const PUDDLE: i32 = 3;
const DRIFT: i32 = 3;
/// Ticks between one block's turns to be rained on, and how many blocks at most
/// are looked at in a tick.
const TURN: u32 = 8;
const LOOKS: usize = 12;
/// Ticks from the first crackle to the bolt, how far to either side of the
/// middle of the screen it may be, and how far around that it feels for
/// something high.
pub const CHARGING: i32 = 85;
const AIM: i32 = 170;
const FEEL: i32 = 72;
/// How far from where it strikes a bolt still hurts.
pub const SCORCH: f32 = 16.0;

/// The ground of the land around a column, as its rooms are painted with it.
pub(crate) fn ground(w: &World, x: i32) -> Option<&Ground> {
    let land = Tract { land: x.div_euclid(WIDE * ROOM_W), depth: 0 };
    let f = w.floors().find(|f| !f.lay.lone && f.lay.tract == land)?;
    f.rooms.iter().flat_map(|r| &r.ops).find_map(|o| match o {
        Op::Land(g) => Some(&**g),
        _ => None,
    })
}

impl Run {
    /// The weather in the middle of the screen.
    pub fn sky(&self) -> Weather {
        sky::over(self.seed, self.world.eye.0, self.ticks)
    }

    /// Whether the window reaches up into the open.
    fn in_the_open(&self) -> bool {
        !self.world.floor.lay.lone && self.world.grid.y0 < SKY * ROOM_H
    }

    /// Once a tick: what falls, blows and strikes near the window.
    pub(crate) fn open_air(&mut self) {
        self.world.grid.wind = (0, 0);
        if !self.in_the_open() {
            return;
        }
        let now = self.sky();
        self.clear_away(&now);
        let x = self.world.eye.0 as i32;
        let Some(still) = ground(&self.world, x).map(|g| g.top(x)) else { return };
        self.world.grid.wind = ((now.wind * 7.0) as i32, still);
        let k = now.strength;
        match now.kind {
            Spell::Rain | Spell::Storm => {
                self.quench(k);
                self.rain_down(k);
                if now.kind == Spell::Storm {
                    self.brew(k);
                }
            }
            Spell::Snow => self.dust_over(SNOW, k * 0.6, now.wind),
            Spell::Sand => self.dust_over(SAND, k * 0.6, now.wind),
            Spell::Ash => {
                self.dust_over(ASH, k * 0.25, now.wind);
                self.drop_ember(k);
            }
            _ => {}
        }
    }

    /// A number that follows from the tick alone.
    fn sky_luck(&self, salt: i32) -> u32 {
        hash(self.ticks as i32, salt, self.seed ^ 0x3A17) >> 4
    }

    /// Some column of the window.
    fn any_column(&self, salt: i32) -> i32 {
        self.world.grid.x0 + REST + (self.sky_luck(salt) % (self.world.grid.n - 2 * REST) as u32) as i32
    }

    /// What something that falls from the sky comes upon first in a column.
    /// None if that is out of sight, or far down a hole.
    fn first_hit(&self, x: i32) -> Option<i32> {
        let g = &self.world.grid;
        let (y0, top) = (g.y0 + REST, ground(&self.world, x)?.top(x));
        if y0 > top - REST {
            return None;
        }
        (y0..(top + HOLE).min(g.y0 + g.n - REST)).find(|&y| !matches!(g.kind(x, y), Kind::Empty | Kind::Gas) || g.mat(x, y) == FIRE)
    }

    /// Whether nothing is between a place and the sky.
    fn exposed(&self, x: f32, y: f32) -> bool {
        let g = &self.world.grid;
        let clear = |y: i32| matches!(g.kind(x as i32, y), Kind::Empty | Kind::Gas);
        self.first_hit(x as i32).is_some() && (g.y0 + REST..y as i32 - 1).all(clear)
    }

    /// Goes over the window a row at a time, and takes away some of what the
    /// weather has left there: the sooner, the less there is more of it to come.
    fn clear_away(&mut self, now: &Weather) {
        let g = &mut self.world.grid;
        let y = g.y0 + (self.ticks % g.n as u32) as i32;
        for x in g.x0..g.x0 + g.n {
            let c = g.raw(x, y);
            let m = (c >> 8) as Mat;
            if c & FLEETING == 0 || m == BODY {
                continue;
            }
            let one_in = match m {
                WATER if now.rain() > 0.0 => 6,
                WATER if now.kind != Spell::Heat => 3,
                SNOW if now.kind == Spell::Snow => 30,
                ASH if now.kind == Spell::Ash => 20,
                SNOW | ASH => 6,
                SAND => 4,
                _ => 1,
            };
            if g.rand().is_multiple_of(one_in) {
                g.set(x, y, 0);
            }
        }
    }

    /// Leaves a cell of what falls on top of a column.
    fn let_lie(&mut self, x: i32, y: i32, m: Mat) {
        let g = &mut self.world.grid;
        if g.kind(x, y - 1) == Kind::Empty {
            let c = cell(m, (g.rand() & 15) as u8) | FLEETING;
            g.set(x, y - 1, c);
        }
    }

    /// Now and then a drop that stays.
    fn rain_down(&mut self, k: f32) {
        if self.sky_luck(1) % 600 < (k * 100.0) as u32 {
            let x = self.any_column(2);
            let Some(y) = self.first_hit(x) else { return };
            let g = &mut self.world.grid;
            match g.mat(x, y) {
                WATER if (1..=PUDDLE).all(|i| g.mat(x, y + i) == WATER) => {}
                LAVA => g.set_mat(x, y - 1, STEAM),
                SNOW => g.set(x, y, 0),
                _ => self.let_lie(x, y, WATER),
            }
        }
        // Whoever burns out there is soon put out.
        if k > 0.2 {
            self.each_up(|r| r.rained_on());
            for i in 0..self.mobs.len() {
                let (x, y) = self.mobs[i].a.mid();
                if self.mobs[i].status.burn > 0 && self.exposed(x, y) {
                    self.mobs[i].status.burn = self.damp(x, y, self.mobs[i].status.burn);
                }
            }
        }
    }

    fn rained_on(&mut self) {
        let (x, y) = self.p.a.mid();
        if self.p.status.burn > 0 && self.exposed(x, y) {
            self.p.status.burn = self.damp(x, y, self.p.status.burn);
        }
    }

    /// How long someone goes on burning whom the rain falls on. At last it puts
    /// out the flames around them too, which would light them again.
    fn damp(&mut self, x: f32, y: f32, burn: i32) -> i32 {
        if burn > 45 {
            return burn - 3;
        }
        let g = &mut self.world.grid;
        for (dx, dy) in (0..14 * 26).map(|i| (i % 14 - 7, i / 14 - 16)) {
            if g.mat(x as i32 + dx, y as i32 + dy) == FIRE {
                g.set_mat(x as i32 + dx, y as i32 + dy, EMPTY);
            }
        }
        0
    }

    /// Rain finds what burns under the open sky, some blocks of the window at a
    /// time.
    fn quench(&mut self, k: f32) {
        let g = &self.world.grid;
        let wide = g.n / BLOCK;
        let share = (wide * wide) as u32 / TURN;
        let from = self.ticks % TURN * share;
        let glows = |b: &i32| g.glow[0][g.block_at(b % wide * BLOCK, b / wide * BLOCK)] > 0;
        let hot: Vec<i32> = (from as i32..(from + share) as i32).filter(glows).take(LOOKS).collect();
        for b in hot {
            let x = self.world.grid.x0 + (b % wide * BLOCK - self.world.grid.x0).rem_euclid(wide * BLOCK);
            for n in 0..3 {
                let r = self.sky_luck(b * 4 + n);
                let x = x + (r % BLOCK as u32) as i32;
                let Some(y) = self.first_hit(x).filter(|_| r >> 8 & 255 < (k * 400.0) as u32) else { continue };
                // It soaks in a little.
                for y in y..y + 4 {
                    let g = &mut self.world.grid;
                    match g.mat(x, y) {
                        FIRE => g.set_mat(x, y, if r >> 16 & 3 == 0 { STEAM } else { EMPTY }),
                        EMBER => {
                            g.set_mat(x, y, ASH);
                            g.events.push(Event::Lost(x, y));
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// Snow, sand and ash that lie down, and get blown on by a strong wind.
    fn dust_over(&mut self, m: Mat, k: f32, wind: f32) {
        if self.sky_luck(1) % 100 < (k * 100.0) as u32 {
            let x = self.any_column(2);
            let Some(y) = self.first_hit(x) else { return };
            let g = &self.world.grid;
            let deep = (0..DRIFT).take_while(|i| g.mat(x, y + i) == m).count() as i32;
            if deep < DRIFT && !matches!(info(g.mat(x, y)).kind, Kind::Liquid | Kind::Gas) {
                self.let_lie(x, y, m);
            }
        }
        if wind.abs() > 0.4 && self.sky_luck(3) % 100 < (k * 80.0) as u32 {
            let x = self.any_column(4);
            if let Some(y) = self.first_hit(x).filter(|&y| self.world.grid.mat(x, y) == m) {
                let r = self.sky_luck(5);
                let c = cell(m, (r & 15) as u8) | FLEETING;
                self.world.throw(x, y - 2, c, wind * (120.0 + (r >> 4 & 63) as f32), -30.0 - (r >> 10 & 31) as f32);
            }
        }
    }

    /// An ember that is still hot when it lands, on ground that does not burn,
    /// and never close to anyone.
    fn drop_ember(&mut self, k: f32) {
        if self.sky_luck(6) % 1000 > (k * 14.0) as u32 {
            return;
        }
        let x = self.any_column(7);
        let near = |a: &Actor| (a.mid().0 - x as f32).abs() < 40.0;
        if near(&self.p.a) || self.mobs.iter().any(|m| near(&m.a)) {
            return;
        }
        if let Some(y) = self.first_hit(x).filter(|&y| info(self.world.grid.mat(x, y)).burn == 0) {
            self.world.grid.set_mat(x, y - 1, FIRE);
        }
    }

    // ------------------------------------------------------------- lightning

    /// Now and then a storm picks the highest thing around to strike.
    fn brew(&mut self, k: f32) {
        let r = self.sky_luck(8);
        let busy = self.hunt.omens.iter().any(|o| o.0 == Omen::Bolt);
        if k < 0.45 || !self.ticks.is_multiple_of(60) || busy || r % 100 > (k * 17.0) as u32 {
            return;
        }
        let at = self.world.eye.0 as i32 + (r >> 8) as i32 % (2 * AIM + 1) - AIM;
        let mut best: Option<(i32, i32)> = None;
        let mut try_at = |x: i32, y: i32| {
            if best.is_none_or(|b| y < b.1) {
                best = Some((x, y));
            }
        };
        for x in (at - FEEL..=at + FEEL).step_by(3) {
            if let Some(y) = self.first_hit(x) {
                try_at(x, y);
            }
        }
        // On open ground, that may well be somebody's head.
        for a in self.mobs.iter().map(|m| &m.a).chain([&self.p.a]) {
            let (x, _) = a.mid();
            if (x as i32 - at).abs() <= FEEL && self.exposed(x, a.y) {
                try_at(x as i32, a.y as i32);
            }
        }
        if let Some((x, y)) = best {
            self.hunt.omens.push((Omen::Bolt, x as f32, y as f32, CHARGING));
            self.cues.push(Cue::Hum(x as f32, y as f32));
        }
    }

    /// Lightning comes down in a column: it cracks and lights what it hits,
    /// and runs on through water and metal.
    pub(crate) fn thunderbolt(&mut self, x: f32, y: f32) {
        let y = self.first_hit(x as i32).map_or(y, |y| y as f32);
        self.cues.push(Cue::Bolt(x, y));
        self.world.shatter(x, y + 1.0, 6.0, 2, 0.0, -110.0);
        self.ignite(x, y, 5.0, 5);
        for i in 0..self.mobs.len() {
            let a = self.mobs[i].a;
            let (mx, my) = a.mid();
            if (mx - x).abs() < SCORCH + a.w as f32 / 2.0 && (my - y).abs() < SCORCH + a.h as f32 {
                self.cues.push(Cue::As(Harm::Shock));
                self.wound_by(i, 34.0 * ruin(self.depth), (mx - x).signum() * 90.0, -120.0, Blow::Spark);
                self.afflict(i, Effect::Shock, 120);
            }
        }
        let (px, py) = self.p.a.mid();
        if (px - x).abs() < SCORCH && (py - y).abs() < SCORCH + 14.0 {
            let was = self.p.hp;
            self.hurt(12.0 * self.sting(), (px - x).signum() * 130.0, -130.0);
            if self.p.hp < was {
                self.afflict_player(Effect::Shock, 90);
            }
        }
        self.discharge(x, y, 7.0, 90);
    }
}
