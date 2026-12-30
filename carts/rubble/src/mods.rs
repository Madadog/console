//! How hard a blow lands, and what the boons and the mods on the weapon make
//! of it.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::specials::*;
use crate::world::*;

/// Things under way that belong to the player: what tools and mods left
/// behind, and what is still flying back.
#[derive(Clone, Default)]
pub struct Tricks {
    pub lance: Option<Lance>,
    /// Arrows left sticking in walls: position, angle, age.
    pub stuck: Vec<(f32, f32, f32, i32)>,
    /// Bombs: the body, and ticks left on the fuse.
    pub fuses: Vec<(usize, i32)>,
    pub rifts: Vec<Rift>,
    pub decoy: Option<Decoy>,
    /// Damage to give back to whoever stands closest.
    pub thorn: f32,
    /// The mob now being thought for goes for the decoy, not the player.
    pub fooled: bool,
    /// Ticks on this floor, and cells of water that its tide has let in.
    pub clock: i32,
    pub poured: i32,
    /// The flail's ball, and what the mason has at work.
    pub ball: crate::flail::Ball,
    pub yard: crate::mason::Yard,
    /// What of a special is still to come, and in how many ticks.
    pub after: Option<(i32, After)>,
}

/// The spear, away from the hand and stuck in something.
#[derive(Clone)]
pub struct Lance {
    pub x: f32,
    pub y: f32,
    pub a: f32,
    pub t: i32,
    /// The blow that threw it, which marks the foes it pins.
    pub id: u32,
    /// The step it makes: cells to be cleared when it leaves.
    pub step: Vec<(i32, i32)>,
    /// The body it holds against the wall.
    pub body: Option<u8>,
}

#[derive(Clone, Copy)]
pub struct Rift {
    pub x: f32,
    pub y: f32,
    pub t: i32,
}

#[derive(Clone)]
pub struct Decoy {
    pub a: Actor,
    pub t: i32,
}

/// Ticks between a blow and its ghost.
const ECHO: i32 = 12;
/// How far a spark jumps, and how far through the wet.
const SPARK: (f32, f32) = (52.0, 104.0);

impl Run {
    /// Hits a foe for `k` times the weapon's damage; `weapon` if with the
    /// weapon itself, so that its mods come into play. Returns whether it died.
    pub(crate) fn strike(&mut self, i: usize, k: f32, vx: f32, vy: f32, weapon: bool) -> bool {
        self.smite(i, k, vx, vy, weapon, Harm::Plain)
    }

    pub(crate) fn smite(&mut self, i: usize, k: f32, vx: f32, vy: f32, weapon: bool, harm: Harm) -> bool {
        self.smite_by(i, k, vx, vy, weapon, harm, Blow::Blade)
    }

    /// The same, with something blunt perhaps.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn smite_by(&mut self, i: usize, k: f32, vx: f32, vy: f32, weapon: bool, harm: Harm, how: Blow) -> bool {
        if self.mobs[i].hp <= 0.0 {
            return false;
        }
        let (dmg, crit) = self.reckon(i, k, weapon);
        self.freeze = self.freeze.max(if dmg > 0.12 * self.mobs[i].max_hp && dmg > 20.0 { 4 } else { 2 });
        self.cues.push(Cue::As(if crit { Harm::Crit } else { harm }));
        let hp = self.mobs[i].hp;
        self.wound_by(i, dmg, vx, vy, how);
        // Ice that bursts hits those around, and one that is shocked passes it
        // back: it may be dead before the blow lands.
        let dealt = (hp - self.mobs[i].hp).clamp(0.0, hp.max(0.0));
        if weapon {
            self.imbue(i, dealt);
            self.sting_back(i);
        }
        self.mobs[i].hp <= 0.0
    }

    /// The damage of a blow at foe `i`, and whether it is a critical one.
    fn reckon(&mut self, i: usize, k: f32, weapon: bool) -> (f32, bool) {
        let p = &mut self.p;
        let m = &mut self.mobs[i];
        let mut dmg = p.class.stats().damage * k * p.force() * self.town.keen();
        let behind = (m.a.mid().0 - p.a.mid().0) * m.a.face > 0.0;
        if weapon && p.class == Class::Dagger && (behind || !m.awake) {
            dmg *= 3.0;
        }
        if m.status.shock > 0 {
            dmg *= 1.2;
        }
        if m.elite.is_some() || m.heavy() {
            dmg *= 1.0 + worth::GIANT * p.has(Boon::Giant) as f32;
        }
        if m.hp >= m.max_hp {
            dmg *= 1.0 + worth::OPENER * p.has(Boon::Opener) as f32;
        }
        if !weapon {
            return (dmg, false);
        }
        if p.riposte > 0 {
            p.riposte = 0;
            dmg *= 1.0 + worth::RIPOSTE * p.has(Boon::Riposte) as f32;
        }
        let (chance, by) = p.crit();
        let crit = (self.rng.next() >> 3) % 1000 < (chance * 1000.0) as u32;
        if crit {
            dmg *= by;
        }
        // Ice cracks; a heavy weapon blows it apart.
        if m.status.frozen > 0 && k >= 0.5 {
            m.status.frozen = 0;
            let heft = p.fit(Mod::Heavy);
            dmg *= fitted::thaw(heft);
            let (x, y) = m.a.mid();
            self.world.spray(x, y, SNOW, 10, 130.0);
            if heft > 0 {
                self.burst(x, y, 22.0 + 6.0 * heft as f32, 0.5 + 0.25 * heft as f32, Harm::Frost, Some(i));
            }
        }
        (dmg, crit)
    }

    /// What the mods do to a foe that was hit for `dealt`.
    fn imbue(&mut self, i: usize, dealt: f32) {
        if self.p.mods.is_empty() {
            return;
        }
        let dose = self.p.class.stats().dose;
        let (x, y) = self.mobs[i].a.mid();
        for (m, e) in [
            (Mod::Flaming, Effect::Burn),
            (Mod::Frost, Effect::Chill),
            (Mod::Venom, Effect::Poison),
            (Mod::Serrated, Effect::Bleed),
            (Mod::Storm, Effect::Shock),
        ] {
            let n = self.p.fit(m);
            if n > 0 {
                self.afflict(i, e, (fitted::lasts(m, n) * dose) as i32);
            }
        }
        let n = self.p.fit(Mod::Storm);
        if n > 0 {
            let (jumps, k) = fitted::spark(n);
            self.arc(i, jumps, k);
        }
        let n = self.p.fit(Mod::Caustic);
        if n > 0 {
            self.world.spray(x, y, ACID, (3.0 * n as f32 * dose).ceil() as u32, 80.0);
            self.cues.push(Cue::As(Harm::Acid));
            self.wound(i, dealt * fitted::caustic(n), 0.0, 0.0);
        }
        let n = self.p.fit(Mod::Drinker);
        if n > 0 && self.p.hp > 0.0 {
            let (k, most) = fitted::drinker(n);
            self.p.heal((dealt * k).min(most));
        }
        let n = self.p.fit(Mod::Gilded);
        if n > 0 && self.rng.chance(fitted::gilded(n, dose)) {
            self.world.spray(x, y, COIN, 1 + self.depth as u32 / 3, 100.0);
        }
        let n = self.p.fit(Mod::Reaper);
        let m = &mut self.mobs[i];
        if n > 0 && m.hp > 0.0 {
            let sick = m.status.poison > 0;
            let k = fitted::reaper(n) * if m.kind.is_boss() { fitted::REAPER.1 } else { 1.0 } * if sick { fitted::REAPER.0 } else { 1.0 };
            if m.hp < m.max_hp * k {
                self.cues.push(Cue::As(Harm::Crit));
                self.cues.push(Cue::Hit(x, y - 4.0, m.hp));
                m.hp = 0.0;
                if sick {
                    // The sickness goes on to whoever is near.
                    self.world.spray(x, y, SPORE, 12, 60.0);
                    for j in 0..self.mobs.len() {
                        let (mx, my) = self.mobs[j].a.mid();
                        if j != i && (mx - x).hypot(my - y) < 60.0 {
                            self.afflict(j, Effect::Poison, 240);
                        }
                    }
                }
            }
        }
    }

    /// A spark jumps on from foe `i` to `n` more, one after the other.
    fn arc(&mut self, i: usize, n: i32, k: f32) {
        let mut at = i;
        let mut been = [usize::MAX; 6];
        been[0] = i;
        for hop in 1..=n.min(5) as usize {
            let (x, y) = self.mobs[at].a.mid();
            let wet = self.mobs[at].a.wet > 0;
            let next = (0..self.mobs.len())
                .filter(|j| !been.contains(j) && self.mobs[*j].hp > 0.0)
                .map(|j| {
                    let (mx, my) = self.mobs[j].a.mid();
                    (j, (mx - x).hypot(my - y), wet || self.mobs[j].a.wet > 0)
                })
                .filter(|&(_, d, wet)| d < if wet { SPARK.1 } else { SPARK.0 })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let Some((j, _, wet)) = next else { return };
            let to = self.mobs[j].a.mid();
            self.cues.push(Cue::Arc(x, y, to.0, to.1));
            self.smite(j, if wet { k * 1.5 } else { k }, 0.0, -20.0, false, Harm::Shock);
            self.afflict(j, Effect::Shock, 90);
            been[hop] = j;
            at = j;
        }
    }

    /// What the mods do to the world where a blow or a shot lands.
    pub(crate) fn mark(&mut self, x: f32, y: f32, c: f32, si: f32) {
        self.p.count += 1;
        if self.p.mods.is_empty() {
            return;
        }
        let n = self.p.fit(Mod::Flaming);
        if n > 0 {
            self.ignite(x, y, 4.0 + 2.0 * n as f32, 2 * n);
        }
        let n = self.p.fit(Mod::Frost);
        if n > 0 {
            self.world.freeze(x, y, 5.0 + 4.0 * n as f32);
        }
        let n = self.p.fit(Mod::Storm);
        if n > 0 {
            self.earth(x + c * 2.0, y + si * 2.0, 5.0 * n as f32);
        }
        let n = self.p.fit(Mod::Caustic);
        if n > 0 {
            self.world.spray(x - c * 2.0, y - si * 2.0, ACID, n as u32, 40.0);
        }
        let n = self.p.fit(Mod::Delving);
        if n > 0 {
            let (r, power) = fitted::delving(n);
            self.bore(x + c * 2.0, y + si * 2.0, r, power);
        }
        let n = self.p.fit(Mod::Blasting);
        if n > 0 && self.p.count.is_multiple_of(3) {
            let (r, k) = fitted::blasting(n);
            self.burst(x, y, r * self.p.sapper(), k, Harm::Fire, None);
        }
    }

    /// Sets fire to whatever burns around a point, and leaves `n` flames.
    pub(crate) fn ignite(&mut self, x: f32, y: f32, r: f32, n: i32) {
        let ri = r as i32;
        let mut left = n;
        for dy in -ri..=ri {
            for dx in -ri..=ri {
                if dx * dx + dy * dy > ri * ri {
                    continue;
                }
                let (cx, cy) = (x as i32 + dx, y as i32 + dy);
                let m = self.world.grid.mat(cx, cy);
                match info(m).kind {
                    Kind::Body => {
                        if (dx + dy) & 1 == 0 {
                            let b = self.world.grid.body(cx, cy).unwrap();
                            self.world.grid.events.push(Event::Heat(b, cx, cy));
                        }
                    }
                    Kind::Solid if info(m).burn > 0 => self.world.grid.set_mat(cx, cy, EMBER),
                    _ if info(m).burn > 0 => self.world.grid.set_mat(cx, cy, FIRE),
                    Kind::Empty if left > 0 && (dx * 3 + dy) & 3 == 0 => {
                        left -= 1;
                        self.world.grid.set_mat(cx, cy, FIRE);
                    }
                    _ => {}
                }
            }
        }
    }

    /// A blast of the player's own making: hurts foes, throws and cracks what
    /// is around, and spares the player. `spare` is a foe that has had enough.
    pub(crate) fn burst(&mut self, x: f32, y: f32, r: f32, k: f32, harm: Harm, spare: Option<usize>) {
        self.cues.push(Cue::Burst(x, y, r, harm));
        let power = self.p.power().min(3);
        self.world.shatter(x, y, r * 0.6, power, 0.0, -50.0);
        if harm == Harm::Fire {
            self.ignite(x, y, r * 0.5, 14);
        }
        for s in 0..self.world.bodies.len() {
            let Some(b) = &self.world.bodies[s] else { continue };
            let (dx, dy) = (b.pose.x - x, b.pose.y - y);
            let d = dx.hypot(dy).max(1.0);
            if d < r * 1.6 {
                let v = 260.0 * (1.0 - d / (r * 1.7));
                self.world.shove(s, x, y, dx / d * v, dy / d * v - v * 0.4);
                self.world.bodies[s].as_mut().unwrap().thrown = 90;
            }
        }
        for j in 0..self.mobs.len() {
            let (mx, my) = self.mobs[j].a.mid();
            let d = (mx - x).hypot(my - y);
            if Some(j) != spare && d < r + self.mobs[j].a.w as f32 / 2.0 {
                let v = 1.0 - d / (r * 2.2);
                self.smite(j, k * v, (mx - x).signum() * 150.0 * v, -130.0 * v, false, harm);
            }
        }
    }

    /// Clears a round hole in walls, leaving little rubble in it. Returns how
    /// many cells went.
    pub(crate) fn bore(&mut self, x: f32, y: f32, r: f32, power: u8) -> u32 {
        let mut n = 0;
        for cy in (y - r).floor() as i32..=(y + r).ceil() as i32 {
            for cx in (x - r).floor() as i32..=(x + r).ceil() as i32 {
                if (cx as f32 + 0.5 - x).hypot(cy as f32 + 0.5 - y) > r {
                    continue;
                }
                let c = self.world.grid.raw(cx, cy);
                let m = (c >> 8) as Mat;
                match info(m).kind {
                    // Bodies only lose what is right in the middle.
                    Kind::Body if (cx as f32 + 0.5 - x).hypot(cy as f32 + 0.5 - y) < r * 0.5 => n += self.world.break_at(cx, cy, power, 0.0, -30.0) as u32,
                    Kind::Powder if m != COIN => self.world.grid.set(cx, cy, 0),
                    Kind::Solid if info(m).hard <= power => {
                        n += 1;
                        self.world.grid.set(cx, cy, 0);
                        self.world.grid.events.push(Event::Lost(cx, cy));
                        let r = self.world.grid.rand();
                        let to = info(m).debris;
                        // Ore always pays; the rest is mostly ground to dust.
                        if to != EMPTY && r.is_multiple_of(if to == COIN { 3 } else { 9 }) {
                            self.world.throw(cx, cy, cell(to, c as u8 & 15), (r >> 4 & 63) as f32 - 31.5, (r >> 10 & 63) as f32 - 70.0);
                        }
                    }
                    _ => {}
                }
            }
        }
        if n > 3 {
            self.world.fx.push(Fx::Crack(x, y, n));
        }
        n
    }

    /// A magnet pulls coins to the hand and rubble into the path of the blow.
    pub(crate) fn attract(&mut self, tx: f32, ty: f32) {
        let n = self.p.fit(Mod::Magnet);
        if n == 0 {
            return;
        }
        let (px, py) = self.p.a.mid();
        let r = fitted::magnet(n).0;
        for y in py as i32 - r..py as i32 + r {
            for x in px as i32 - r..px as i32 + r {
                if self.world.grid.mat(x, y) == COIN {
                    let c = self.world.grid.raw(x, y);
                    self.world.grid.set(x, y, 0);
                    // Thrown so as to come down in the player's hand.
                    self.world.throw(x, y - 1, c, (px - x as f32) / 0.3, (py - y as f32) / 0.3 - 75.0);
                }
            }
        }
        for s in 0..self.world.bodies.len() {
            let Some(b) = &self.world.bodies[s] else { continue };
            let (x, y) = (b.pose.x, b.pose.y);
            let (dx, dy) = (tx - x, ty - y);
            let d = dx.hypot(dy);
            if d > 8.0 && d < r as f32 * 1.4 {
                let v = 70.0 + 30.0 * n as f32;
                self.world.shove(s, x, y, dx / d * v, dy / d * v - 40.0);
                self.world.bodies[s].as_mut().unwrap().thrown = 60;
            }
        }
    }

    /// Notes a blow for its ghost to repeat.
    pub(crate) fn echo(&mut self, sw: &Swing) {
        if self.p.fit(Mod::Echo) > 0 {
            self.p.echo = Some((ECHO, *sw));
        }
    }

    /// How hard ghosts of blows land.
    pub(crate) fn ghostly(&self) -> f32 {
        fitted::echo(self.p.fit(Mod::Echo))
    }

    /// What a blow by a foe costs the player, once armour and curses are
    /// counted. Notes what thorns give back.
    pub(crate) fn brace(&mut self, dmg: f32) -> f32 {
        let p = &self.p;
        let dmg = dmg * worth::ARMOUR.powi(p.has(Boon::Armour)) * (1.0 + 0.15 * p.curses as f32);
        self.tricks.thorn += worth::THORNS * p.has(Boon::Thorns) as f32;
        self.ward_off(dmg)
    }

    /// Whether death is put off this once.
    pub(crate) fn second_wind(&mut self) -> bool {
        if self.p.has(Boon::SecondWind) == 0 || self.p.winded {
            return false;
        }
        let p = &mut self.p;
        p.winded = true;
        p.hp = p.max_hp * worth::WIND;
        p.status = Status::default();
        p.safe = 110;
        p.shine = 40;
        let (x, y) = p.a.mid();
        self.cues.push(Cue::Found("SECOND WIND"));
        self.burst(x, y, 40.0, 1.0, Harm::Frost, None);
        true
    }

    /// Everything of the player's that goes on by itself.
    pub(crate) fn tricks(&mut self) {
        let p = &mut self.p;
        for t in [&mut p.tool_wait, &mut p.streak.1, &mut p.riposte, &mut p.shine] {
            *t = (*t - 1).max(0);
        }
        if p.streak.1 == 0 {
            p.streak.0 = 0;
        }
        let grow = worth::REGROWTH * p.has(Boon::Regrowth) as f32 * DT;
        if p.hp > 0.0 {
            p.heal(grow);
        }
        if let Some((t, sw)) = p.echo {
            p.echo = (t > 1).then_some((t - 1, sw));
            if t == 1 {
                self.haunt(&sw);
            }
        }
        if self.tricks.thorn > 0.0 {
            let k = std::mem::take(&mut self.tricks.thorn);
            let (x, y) = self.p.a.mid();
            let d = |m: &Mob| (m.a.mid().0 - x).hypot(m.a.mid().1 - y);
            let near = (0..self.mobs.len()).filter(|i| d(&self.mobs[*i]) < 60.0).min_by(|a, b| d(&self.mobs[*a]).total_cmp(&d(&self.mobs[*b])));
            if let Some(i) = near {
                self.smite(i, k, (self.mobs[i].a.mid().0 - x).signum() * 120.0, -60.0, false, Harm::Bleed);
            }
        }
        for s in &mut self.tricks.stuck {
            s.3 += 1;
        }
        self.tricks.stuck.retain(|s| s.3 < 260);
        self.hold_lance();
        self.follow_up();
        self.swing_ball();
        self.masonry();
        self.run_tools();
    }

    // ------------------------------------------------------------- growing

    /// Experience for a kill.
    pub fn worth(&self, m: &Mob) -> f32 {
        let g = &GROWTH;
        m.kit().hp.min(g.cap) * g.worth
            * (1.0 + g.depth * (self.depth - 1) as f32)
            * if m.elite.is_some() { g.elite } else { 1.0 }
            * (1.0 + worth::SCHOLAR * self.p.has(Boon::Scholar) as f32)
    }

    pub(crate) fn learn(&mut self, n: u32) {
        self.p.xp += n;
        while self.p.xp >= need(self.p.level) {
            let p = &mut self.p;
            p.xp -= need(p.level);
            p.level += 1;
            p.picks += 1;
            p.max_hp += GROWTH.health;
            let n = GROWTH.health + p.max_hp * GROWTH.heal;
            if p.hp > 0.0 {
                p.heal(n);
            }
            p.shine = 60;
            self.cues.push(Cue::Level);
            if let Some(k) = TIERS.iter().position(|l| *l == p.level) {
                self.cues.push(Cue::Own(p.class.tiers()[k]));
            }
        }
    }

    /// A foe died: growing stronger, and what follows from boons and mods.
    pub(crate) fn fell(&mut self, m: &Mob) {
        // Everyone learns from it.
        self.each(|r| r.learn(r.worth(m).round() as u32));
        let (x, y) = m.a.mid();
        let p = &mut self.p;
        p.streak = ((p.streak.0 + 1).min(worth::STREAK.1), 360);
        let n = p.fit(Mod::Shatter);
        if n > 0 {
            self.world.spray(x, y, art_stuff_dust(m.kind), 6 + 4 * n as u32, 190.0);
            let (r, k) = fitted::shatter(n);
            self.burst(x, y, r, k, Harm::Bleed, None);
        }
        self.drop_loot(m, x, y);
        self.kindle(x, y);
    }
}

/// What the shards of a foe look like.
fn art_stuff_dust(f: Foe) -> Mat {
    match info(crate::art::stuff(f)).debris {
        ACID | EMPTY => ASH,
        m => m,
    }
}
