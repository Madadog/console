//! What lingers: burning, chill and frost, poison, shock and bleeding, on the
//! player and on foes alike, and the hazards that cause them.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Burn,
    /// Slows. Enough of it freezes solid.
    Chill,
    Poison,
    /// Hurts more, and jumps between the wet.
    Shock,
    /// Worse when moving.
    Bleed,
}

/// Ticks left of each.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Status {
    pub burn: i32,
    pub chill: i32,
    pub poison: i32,
    pub shock: i32,
    pub bleed: i32,
    /// Can't move or act; the next good blow does double.
    pub frozen: i32,
}

/// Chill enough to freeze, and the longest any effect lasts.
const FREEZE: i32 = 240;
const LONGEST: i32 = 900;
/// Cells of liquid that put out someone on fire: more than a puddle of blood.
const WETTED: i32 = 20;

impl Status {
    /// Nothing ails them.
    pub fn is_well(&self) -> bool {
        [self.burn, self.chill, self.poison, self.shock, self.bleed, self.frozen] == [0; 6]
    }

    /// How fast it lets one move.
    pub fn pace(&self) -> f32 {
        if self.frozen > 0 { 0.0 } else if self.chill > 0 { 0.6 } else { 1.0 }
    }

    /// Burning is kept at the longest dose; everything else adds up.
    fn add(&mut self, e: Effect, n: i32, freeze: i32) {
        let t = match e {
            Effect::Burn => {
                self.chill = 0;
                self.burn = self.burn.max(n);
                return;
            }
            Effect::Chill => &mut self.chill,
            Effect::Poison => &mut self.poison,
            Effect::Shock => &mut self.shock,
            Effect::Bleed => &mut self.bleed,
        };
        *t = (*t + n).min(LONGEST);
        if e == Effect::Chill {
            self.burn = 0;
            if self.chill >= FREEZE && self.frozen == 0 {
                (self.chill, self.frozen) = (0, freeze);
            }
        }
    }

    fn tick(&mut self) {
        for t in [&mut self.burn, &mut self.chill, &mut self.poison, &mut self.shock, &mut self.bleed, &mut self.frozen] {
            *t = (*t - 1).max(0);
        }
    }
}

/// What poison and bleeding cost in a second.
fn seeping(s: &Status, vx: f32, venom: f32, cut: f32) -> f32 {
    (s.poison > 0) as i32 as f32 * 5.0 * venom + (s.bleed > 0) as i32 as f32 * if vx.abs() > 20.0 { 9.0 } else { 4.0 } * cut
}

/// Whether a foe shrugs an effect off.
pub fn immune(f: Foe, e: Effect) -> bool {
    match e {
        Effect::Burn => matches!(f, Foe::Imp | Foe::Warden | Foe::Smelter | Foe::Golem | Foe::Sentry | Foe::Hound | Foe::Coil | Foe::Engine | Foe::Wisp),
        Effect::Chill => matches!(f, Foe::Frost),
        Effect::Poison => matches!(f, Foe::Skeleton | Foe::Archer | Foe::Golem | Foe::Wraith | Foe::Sporeling | Foe::Guard | Foe::King | Foe::Sentry | Foe::Hound | Foe::Coil | Foe::Husk | Foe::Dervish | Foe::Engine | Foe::Wisp | Foe::Wight | Foe::Gravecaller),
        Effect::Bleed => matches!(f, Foe::Skeleton | Foe::Archer | Foe::Golem | Foe::Wraith | Foe::Slime | Foe::Queen | Foe::Sentry | Foe::Hound | Foe::Coil | Foe::Husk | Foe::Dervish | Foe::Glutton | Foe::Engine | Foe::Wisp | Foe::Wight | Foe::Gravecaller),
        Effect::Shock => false,
    }
}

impl Run {
    /// Puts `n` ticks of an effect on a foe.
    pub fn afflict(&mut self, i: usize, e: Effect, n: i32) {
        let m = &mut self.mobs[i];
        let elite = matches!((m.elite, e), (Some(Elite::Molten), Effect::Burn) | (Some(Elite::Frosted), Effect::Chill));
        if !immune(m.kind, e) && !elite {
            m.awake = true;
            // Bosses only freeze for a moment.
            m.status.add(e, n, if m.kind.is_boss() { 30 } else { 100 });
        }
    }

    /// Puts `n` ticks of an effect on the player.
    pub fn afflict_player(&mut self, e: Effect, n: i32) {
        self.p.status.add(e, n, 45);
    }

    /// Fire, lava, acid, spores and cold.
    pub(crate) fn hazards(&mut self) {
        self.hazards_of_player();
        self.hazards_of_foes();
    }

    pub(crate) fn hazards_of_player(&mut self) {
        // A staff's own stuff is easier on whoever carries one.
        let ward = worth::WARD.powi(self.p.has(Boon::Ward)) * if self.p.class == Class::Staff { 0.35 } else { 1.0 };
        let p = &self.p;
        if p.a.hot > 0 && p.dodge == 0 && p.step == 0 {
            self.afflict_player(Effect::Burn, if self.p.a.hot > 12 { 90 } else { 40 });
        } else if p.a.wet > WETTED && p.a.hot == 0 {
            self.p.status.burn = 0;
        }
        if self.p.a.foul > 3 && self.p.status.poison < 120 {
            self.afflict_player(Effect::Poison, 4);
        }
        let p = &mut self.p;
        if p.owns(Relic::Salamander) {
            p.status.burn = 0;
            if p.a.hot > 0 && p.has(Boon::FireHeart) > 0 {
                p.heal(worth::HEART * DT);
            }
        }
        if p.status.burn > 0 {
            // A heart of fire feeds on flames, but not on lava.
            if p.a.hot <= 12 && p.has(Boon::FireHeart) > 0 {
                p.heal(worth::HEART * DT);
            } else {
                p.hp -= if p.a.hot > 12 { 26.0 } else { 7.0 } * ward * DT;
            }
            if self.ticks.is_multiple_of(5) {
                let (x, y) = p.a.mid();
                self.world.throw(x as i32, y as i32 - 5, cell(FIRE, 12), 0.0, -60.0);
            }
        }
        let p = &mut self.p;
        if p.a.sour > 0 {
            // Whoever fights with it knows how to step around it.
            let used = if p.fit(Mod::Caustic) > 0 { 0.4 } else { 1.0 };
            p.hp -= 5.0 * used * ward * DT * (p.a.sour as f32 / 20.0).clamp(0.4, 2.0);
        }
    }

    pub(crate) fn hazards_of_foes(&mut self) {
        let (burning, sour) = (self.blight(Mod::Flaming), self.blight(Mod::Caustic));
        let scale = ruin(self.depth);
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            let a = m.a;
            if a.hot > 0 {
                self.afflict(i, Effect::Burn, 80);
            } else if a.wet > WETTED {
                self.mobs[i].status.burn = 0;
            }
            if a.foul > 3 && self.mobs[i].status.poison < 120 {
                self.afflict(i, Effect::Poison, 4);
            }
            let m = &mut self.mobs[i];
            if m.status.burn > 0 {
                m.hp -= if m.a.hot > 12 { 40.0 } else { 8.0 } * burning * scale * DT;
                let (x, y) = m.a.mid();
                if self.ticks.is_multiple_of(6) {
                    self.world.throw(x as i32, y as i32 - 5, cell(FIRE, 12), 0.0, -60.0);
                }
            }
            let m = &mut self.mobs[i];
            if a.sour > 0 && !matches!(m.kind, Foe::Slime | Foe::Spider | Foe::Queen | Foe::Glutton) {
                m.hp -= 6.0 * sour * scale * DT;
            }
        }
    }

    /// Runs the effects that are not fire.
    pub(crate) fn afflictions(&mut self) {
        self.ail_player();
        self.ail_foes();
    }

    pub(crate) fn ail_player(&mut self) {
        let p = &mut self.p;
        p.hp -= seeping(&p.status, p.a.vx, 1.0, 1.0) * 0.6 * DT;
        p.status.tick();
    }

    /// How much worse some mod makes what ails the foes: whoever has the most of
    /// it counts.
    fn blight(&self, m: Mod) -> f32 {
        self.turns().map(|t| self.whereabouts(t).0.blight(m)).fold(1.0, f32::max)
    }

    pub(crate) fn ail_foes(&mut self) {
        let (fire, venom, cut) = (self.blight(Mod::Flaming), self.blight(Mod::Venom), self.blight(Mod::Serrated));
        // Twice a second, say what it all comes to.
        let tell = self.ticks.is_multiple_of(30);
        let scale = ruin(self.depth);
        for m in &mut self.mobs {
            let k = scale * if m.kind.is_boss() { 1.5 } else { 1.0 };
            m.hp -= seeping(&m.status, m.a.vx, venom, cut) * k * DT;
            if tell {
                let s = m.status;
                let (n, harm) = if s.burn > 0 { (4.0 * fire, Harm::Fire) } else if s.poison > 0 { (2.5 * venom, Harm::Poison) } else if s.bleed > 0 { (2.0 * cut, Harm::Bleed) } else { (0.0, Harm::Plain) };
                if n > 0.0 {
                    let (x, y) = m.a.mid();
                    self.cues.push(Cue::Drip(x, y, n * scale, harm));
                }
            }
            m.status.tick();
        }
    }
}
