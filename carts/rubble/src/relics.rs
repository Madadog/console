//! Relics: each one changes a rule. They are won in a trial, and there is only
//! one of each.

use crate::cells::*;
use crate::sim::*;
use crate::world::Fx;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Relic {
    /// The killed turn to gold.
    Midas,
    /// Water freezes underfoot, and lava sets.
    Tread,
    /// Walks into rock.
    Mole,
    /// Fire and lava do nothing; dodges leave flames.
    Salamander,
    /// Everyone else slows down after a blow lands.
    Hourglass,
    /// Specials cost health and not time.
    Pact,
    /// Shots bend away, coins come.
    Lodestone,
    /// Jumps in the air have no end.
    Cloud,
    /// Stone while standing still.
    Idol,
    /// The killed leave wisps that fight.
    Lantern,
    /// Coins take the blows.
    Purse,
    /// Dodges leave a decoy, which bursts.
    Shadow,
    /// Bombs come back.
    Horn,
}

pub const RELICS: [Relic; 13] = [
    Relic::Midas, Relic::Tread, Relic::Mole, Relic::Salamander, Relic::Hourglass, Relic::Pact, Relic::Lodestone, Relic::Cloud,
    Relic::Idol, Relic::Lantern, Relic::Purse, Relic::Shadow, Relic::Horn,
];

impl Relic {
    /// Its name, and what it does.
    pub fn text(self) -> (&'static str, &'static str) {
        match self {
            Relic::Midas => ("GOLDEN TOUCH", "THE KILLED TURN TO GOLD.\nBREAK THEM FOR COINS"),
            Relic::Tread => ("WINTER'S TREAD", "WATER FREEZES AND LAVA\nSETS UNDER YOUR FEET"),
            Relic::Mole => ("MOLE'S CLAWS", "WALK INTO ROCK,\nAND IT GIVES WAY"),
            Relic::Salamander => ("SALAMANDER", "FIRE AND LAVA DO NOTHING.\nDODGES LEAVE FLAMES"),
            Relic::Hourglass => ("HOURGLASS", "WHEN YOU ARE HIT, ALL\nYOUR FOES SLOW DOWN"),
            Relic::Pact => ("BLOOD PACT", "YOUR SPECIAL NEEDS NO\nREST. IT COSTS HEALTH"),
            Relic::Lodestone => ("LODESTONE", "SHOTS BEND AWAY FROM\nYOU. COINS COME TO YOU"),
            Relic::Cloud => ("BOTTLED CLOUD", "JUMP IN THE AIR WITHOUT\nEND. BLOWS HURT 20% MORE"),
            Relic::Idol => ("STONE IDOL", "STAND STILL, AND YOU ARE\nSTONE. MOVE, AND IT BURSTS"),
            Relic::Lantern => ("SOUL LANTERN", "THE KILLED LEAVE WISPS\nTHAT GO FOR YOUR FOES"),
            Relic::Purse => ("HEAVY PURSE", "COINS TAKE BLOWS FOR YOU,\n3 FOR EACH HEALTH"),
            Relic::Shadow => ("SECOND SHADOW", "A DODGE LEAVES A DECOY\nBEHIND, AND IT BURSTS"),
            Relic::Horn => ("POWDER HORN", "BOMBS COME BACK BY\nTHEMSELVES. HAVE ONE"),
        }
    }
}

/// What relics keep track of, from one floor to the next as well.
#[derive(Clone, Default)]
pub struct Wonders {
    /// Ticks spent standing still.
    pub still: i32,
    /// Ticks left in which foes are slow.
    pub slow: i32,
    pub wisps: Vec<Wisp>,
    /// Ticks until the next bomb.
    powder: i32,
}

/// A small light that circles the player, then goes for someone.
#[derive(Clone, Copy)]
pub struct Wisp {
    pub x: f32,
    pub y: f32,
    vx: f32,
    vy: f32,
    pub t: i32,
    /// Has left the player.
    loose: bool,
}

/// Standing still this long turns to stone, for so long at a time.
pub const STILL: i32 = 40;
const STONED: i32 = 270;
/// How long a blow slows foes, and how many of their ticks they lose in three.
const SLOW: i32 = 150;
/// The share of all health that a special costs.
const BLOOD: f32 = 0.04;
/// Coins that one health is worth.
const COINS: f32 = 3.0;
const WISPS: usize = 6;
/// Ticks between bombs, and how many are carried at most that way.
const POWDER: (i32, i32) = (420, 3);
/// How long a shadow stands.
const SHADOW: i32 = 70;

impl Player {
    pub fn owns(&self, r: Relic) -> bool {
        self.relics.contains(&r)
    }

    /// Whether it has turned to stone.
    pub fn stony(&self) -> bool {
        self.owns(Relic::Idol) && (STILL..STILL + STONED).contains(&self.wonders.still)
    }
}

impl Run {
    /// Hands over a relic, and what comes with it.
    pub(crate) fn bestow(&mut self, r: Relic) {
        if !self.p.owns(r) {
            self.p.relics.push(r);
        }
        if r == Relic::Horn {
            self.give(Tool::Bomb);
        }
    }

    /// Whether foes and what they shoot skip this tick.
    pub(crate) fn lags(&self) -> bool {
        self.turns().any(|t| self.whereabouts(t).0.wonders.slow > 0) && !self.ticks.is_multiple_of(3)
    }

    /// Before the player moves: what lies underfoot, in the way, and around.
    pub(crate) fn wonders(&mut self, inp: &Input) {
        self.p.wonders.slow = (self.p.wonders.slow - 1).max(0);
        if self.p.relics.is_empty() {
            return;
        }
        if self.p.owns(Relic::Tread) && !inp.down {
            self.tread();
        }
        if self.p.owns(Relic::Mole) {
            self.burrow(inp);
        }
        if self.p.owns(Relic::Salamander) {
            self.p.status.burn = 0;
            if self.p.dodge > 0 {
                let (x, feet) = (self.p.a.mid().0, self.p.a.y + self.p.a.h as f32);
                self.ignite(x - self.p.step_dir.0 * 7.0, feet - 2.0, 3.0, 3);
            }
        }
        if self.p.owns(Relic::Cloud) {
            self.p.air_jumps = self.p.air_jumps.max(1);
        }
        if self.p.owns(Relic::Lodestone) {
            self.bend_shots();
            self.call_coins();
        }
        if self.p.owns(Relic::Idol) {
            self.stand(inp);
        }
        if self.p.owns(Relic::Lantern) {
            self.fly_wisps();
        }
        if self.p.owns(Relic::Horn) {
            self.p.wonders.powder += 1;
            if self.p.wonders.powder >= POWDER.0 {
                self.p.wonders.powder = 0;
                match self.p.tools.iter_mut().find(|t| t.0 == Tool::Bomb) {
                    Some(t) => t.1 = t.1.max((t.1 + 1).min(POWDER.1)),
                    None => self.p.tools.push((Tool::Bomb, 1)),
                }
            }
        }
        if self.p.owns(Relic::Pact) {
            // It only waits long enough not to go off twice.
            self.p.special_wait = self.p.special_wait.min(12);
        }
    }

    /// What a special costs whoever has made a pact; it never kills.
    pub(crate) fn bleed_for_special(&mut self) {
        if self.p.owns(Relic::Pact) {
            let p = &mut self.p;
            p.hp = (p.hp - p.max_hp * BLOOD).max(p.hp.min(1.0));
        }
    }

    /// Sets liquids just below the feet, sooner the faster they come down.
    fn tread(&mut self) {
        let a = &self.p.a;
        let (x0, y0) = a.cell();
        let feet = y0 + a.h;
        // Those who are in it already have to climb out first.
        if a.wet > a.w * 3 {
            return;
        }
        let far = 2 + (a.vy.max(0.0) * DT * 1.5) as i32;
        for x in x0 - 3..x0 + a.w + 3 {
            let Some(y) = (feet - 2..feet + far).find(|&y| self.world.grid.kind(x, y) == Kind::Liquid) else { continue };
            for y in y..y + 2 {
                match self.world.grid.mat(x, y) {
                    WATER | QUICKSAND => self.world.grid.set_mat(x, y, ICE),
                    LAVA => self.world.grid.set_mat(x, y, OBSIDIAN),
                    _ => {}
                }
            }
        }
    }

    /// Claws at the wall it walks into, high enough to walk on.
    fn burrow(&mut self, inp: &Input) {
        let a = &self.p.a;
        if inp.walk == 0 || !self.ticks.is_multiple_of(5) {
            return;
        }
        // Something too high to step on, right in front.
        let (x0, y0) = a.cell();
        let edge = if inp.walk > 0 { x0 + a.w } else { x0 - 2 };
        let rock = |x: i32, y: i32| self.world.grid.kind(x, y) == Kind::Solid && !is_platform(self.world.grid.mat(x, y));
        if !(y0..y0 + a.h - 5).any(|y| rock(edge, y) || rock(edge + 1, y)) {
            return;
        }
        // As tall as it is, and a little more, with square corners.
        let (feet, tall) = (y0 + a.h, a.h + 4);
        let first = if inp.walk > 0 { edge } else { edge - 3 };
        let power = self.p.power().clamp(3, 4);
        let mut n = 0;
        for k in 0..5 * tall {
            n += self.bore((first + k % 5) as f32 + 0.5, (feet - 1 - k / 5) as f32 + 0.5, 0.5, power);
        }
        if n > 3 {
            self.world.fx.push(Fx::Crack((first + 2) as f32, (feet - tall / 2) as f32, n));
        }
    }

    /// Turns shots that come close out of the way.
    fn bend_shots(&mut self) {
        let (x, y) = self.p.a.mid();
        for s in self.shots.iter_mut().filter(|s| s.foe && s.id & (BACK | STUCK) == 0) {
            let (dx, dy) = (x - s.x, y - s.y);
            let ahead = dx * s.vx + dy * s.vy;
            if dx.hypot(dy) > 52.0 || ahead <= 0.0 {
                continue;
            }
            // Away from the side the player is on; right at them, upwards.
            let off = s.vx * dy - s.vy * dx;
            let turn = if off.abs() < 1.0 { -s.vx.signum() } else { -off.signum() } * 0.13;
            let (c, si) = (turn.cos(), turn.sin());
            (s.vx, s.vy) = (s.vx * c - s.vy * si, s.vx * si + s.vy * c);
        }
    }

    /// Loose coins hop towards the player, a few at a time.
    fn call_coins(&mut self) {
        let (x, y) = self.p.a.mid();
        for _ in 0..90 {
            let n = self.world.grid.rand();
            let (cx, cy) = (x as i32 + (n % 161) as i32 - 80, y as i32 + (n >> 9 & 127) as i32 - 63);
            if self.world.grid.mat(cx, cy) == COIN && self.world.parts.len() < 400 {
                let c = self.world.grid.raw(cx, cy);
                self.world.grid.set(cx, cy, 0);
                self.world.throw(cx, cy - 1, c, (x - cx as f32) / 0.35, (y - cy as f32) / 0.35 - 80.0);
            }
        }
    }

    /// Counts how long it stands still, and bursts out of the stone.
    fn stand(&mut self, inp: &Input) {
        let busy = inp.walk != 0 || inp.jump || inp.attack || inp.special || inp.dodge || inp.tool || inp.down;
        let was = self.p.stony();
        let p = &mut self.p;
        p.wonders.still = if busy || !p.a.ground || p.swing.is_some() { 0 } else { p.wonders.still + 1 };
        if self.p.stony() {
            self.p.safe = self.p.safe.max(2);
            self.p.status = Status::default();
            if !was {
                let (x, y) = self.p.a.mid();
                self.cues.push(Cue::Stick(x, y));
            }
        } else if was {
            let (x, y) = self.p.a.mid();
            self.world.spray(x, y, GRAVEL, 16, 170.0);
            self.p.safe = self.p.safe.max(16);
            self.burst(x, y, 34.0, 1.0, Harm::Plain, None);
        }
    }

    /// One more wisp, from where someone died.
    pub(crate) fn kindle(&mut self, x: f32, y: f32) {
        if self.p.owns(Relic::Lantern) && self.p.wonders.wisps.len() < WISPS {
            self.p.wonders.wisps.push(Wisp { x, y, vx: 0.0, vy: -60.0, t: 0, loose: false });
        }
    }

    fn fly_wisps(&mut self) {
        let mut wisps = std::mem::take(&mut self.p.wonders.wisps);
        let (px, py) = self.p.a.mid();
        let n = wisps.len() as f32;
        // One at a time.
        let mut sent = false;
        for (k, w) in wisps.iter_mut().enumerate() {
            w.t += 1;
            let near = |m: &Mob| (m.a.mid().0 - w.x).hypot(m.a.mid().1 - w.y);
            let foe = (0..self.mobs.len())
                .filter(|&i| self.mobs[i].awake && self.mobs[i].hp > 0.0 && !self.mobs[i].hidden() && near(&self.mobs[i]) < if w.loose { 220.0 } else { 120.0 })
                .min_by(|a, b| near(&self.mobs[*a]).total_cmp(&near(&self.mobs[*b])));
            let to = match foe {
                Some(i) if w.loose || w.t > 80 && !sent && self.ticks.is_multiple_of(24) => {
                    (sent, w.loose) = (true, true);
                    self.mobs[i].a.mid()
                }
                _ => {
                    w.loose = false;
                    let a = self.ticks as f32 * 0.045 + k as f32 / n * std::f32::consts::TAU;
                    (px + a.cos() * 17.0, py - 5.0 + a.sin() * 9.0)
                }
            };
            let (dx, dy) = (to.0 - w.x, to.1 - w.y);
            let d = dx.hypot(dy).max(1.0);
            let v = if w.loose { 230.0 } else { (d * 7.0).min(320.0) };
            let turn = if w.loose { 0.14 } else { 0.3 };
            w.vx += (dx / d * v - w.vx) * turn;
            w.vy += (dy / d * v - w.vy) * turn;
            (w.x, w.y) = (w.x + w.vx * DT, w.y + w.vy * DT);
            if let Some(i) = foe.filter(|&i| w.loose && near_box(&self.mobs[i].a, w.x, w.y)) {
                w.t = -1;
                self.cues.push(Cue::Burst(w.x, w.y, 12.0, Harm::Shock));
                self.smite(i, 0.9, w.vx * 0.4, -40.0, false, Harm::Shock);
            }
        }
        wisps.retain(|w| w.t >= 0);
        self.p.wonders.wisps = wisps;
    }

    /// What is left of a blow, and what else it sets off.
    pub(crate) fn ward_off(&mut self, dmg: f32) -> f32 {
        let mut dmg = dmg * if self.p.owns(Relic::Cloud) { 1.2 } else { 1.0 };
        if self.p.owns(Relic::Purse) {
            let paid = ((dmg * COINS).ceil() as u32).min(self.p.gold);
            self.p.gold -= paid;
            dmg -= paid as f32 / COINS;
            // Some of it falls out, to be picked up again.
            let (x, y) = self.p.a.mid();
            self.world.spray(x, y - 4.0, COIN, paid / 4, 130.0);
        }
        if self.p.owns(Relic::Hourglass) {
            self.p.wonders.slow = SLOW;
        }
        dmg.max(0.0)
    }

    /// Leaves a shadow where a dodge began.
    pub(crate) fn cast_shadow(&mut self) {
        if self.p.owns(Relic::Shadow) && self.tricks.decoy.is_none() {
            let a = &self.p.a;
            let mut d = Actor::new(a.mid().0, a.y + a.h as f32, 8, 14);
            d.face = a.face;
            self.tricks.decoy = Some(Decoy { a: d, t: SHADOW });
        }
    }
}

fn near_box(a: &Actor, x: f32, y: f32) -> bool {
    x > a.x - 3.0 && x < a.x + a.w as f32 + 3.0 && y > a.y - 3.0 && y < a.y + a.h as f32 + 3.0
}
