//! The great ones: a larger and stronger one of nearly every foe. They think
//! as their lesser kin do (`wits.rs` and the rest), with numbers and a trick of
//! their own from here. Their pictures are in `art_great.rs`.

use crate::cells::*;
use crate::gen::*;
use crate::sim::*;
use crate::sky::is_night;

/// What makes one of them more than its kin.
pub struct Great {
    pub name: &'static str,
    pub w: i32,
    pub h: i32,
    /// How many times the health, the damage and the speed it has.
    pub hp: f32,
    pub bite: f32,
    pub speed: f32,
}

/// Share of a shove that they feel, of what their kin do: nothing stops them
/// short, or takes them off their feet.
const STEADY: f32 = 0.35;
/// How much further they reach.
pub(crate) const REACH: f32 = 1.4;

/// The great one of a kind, if there is one.
pub fn of(f: Foe) -> Option<Great> {
    let (name, w, h, hp, bite, speed) = match f {
        Foe::Slime => ("GRAVE OOZE", 22, 14, 2.6, 1.3, 0.95),
        Foe::Skeleton => ("BONE CHAMPION", 12, 21, 2.6, 1.3, 0.95),
        Foe::Bat => ("BLOOD BAT", 15, 9, 3.2, 1.5, 0.95),
        Foe::Imp => ("FIEND", 12, 20, 2.6, 1.2, 0.9),
        Foe::Brute => ("ETTIN", 18, 25, 2.0, 1.15, 0.9),
        Foe::Archer => ("DEADEYE", 11, 20, 2.6, 1.2, 0.95),
        Foe::Spider => ("WIDOW", 19, 12, 2.8, 1.3, 0.95),
        Foe::Bomber => ("SAPPER", 12, 19, 2.6, 1.2, 0.9),
        Foe::Wraith => ("DREAD", 15, 21, 2.6, 1.3, 0.95),
        Foe::Golem => ("COLOSSUS", 19, 25, 2.0, 1.15, 0.9),
        Foe::Burrower => ("GREAT BORER", 19, 13, 2.4, 1.3, 0.95),
        Foe::Mimic => ("STRONGBOX", 22, 17, 2.2, 1.2, 0.95),
        Foe::Guard => ("PALADIN", 13, 22, 2.3, 1.3, 0.9),
        Foe::Shaman => ("HIGH SHAMAN", 12, 20, 2.6, 1.2, 0.95),
        Foe::Frost => ("WINTER QUEEN", 12, 21, 2.6, 1.2, 0.95),
        Foe::Sporeling => ("ELDERCAP", 16, 21, 2.6, 1.3, 0.9),
        Foe::Sentry => ("BALLISTA", 15, 12, 2.6, 1.2, 1.0),
        Foe::Hound => ("CLOCKWORK LION", 20, 16, 2.4, 1.3, 0.95),
        Foe::Coil => ("STORM COIL", 14, 24, 2.2, 1.25, 0.9),
        Foe::Scarab => ("SCARAB KING", 15, 9, 6.0, 2.0, 0.85),
        Foe::Husk => ("PHARAOH", 12, 21, 2.2, 1.3, 1.05),
        Foe::Dervish => ("SANDSTORM", 15, 24, 2.3, 1.3, 0.95),
        Foe::Wolf => ("DIRE WOLF", 21, 14, 2.8, 1.35, 0.95),
        Foe::Boar => ("GREAT TUSKER", 25, 17, 2.4, 1.25, 0.95),
        Foe::Crow => ("VULTURE", 13, 10, 4.0, 2.0, 0.95),
        Foe::Lurker => ("MIRE MAW", 24, 13, 2.4, 1.3, 1.0),
        Foe::Skate => ("DUNE SHARK", 25, 9, 2.6, 1.3, 1.05),
        Foe::Wisp => ("PYRE", 12, 15, 3.0, 1.3, 0.95),
        Foe::Troll => ("FROST GIANT", 19, 31, 2.0, 1.15, 0.95),
        Foe::Wight => ("BARROW KING", 13, 22, 2.4, 1.25, 1.0),
        _ => return None,
    };
    Some(Great { name, w, h, hp, bite, speed })
}

/// How likely one that could be a great one is, in percent: none on the first
/// floor, and more of them the further down.
pub fn odds(twist: Twist, depth: i32) -> u32 {
    match twist {
        // Everyone there has a mark of their own already.
        Twist::Proud => 0,
        _ if depth < 2 => 0,
        _ => (4 * depth as u32).min(32),
    }
}

impl Mob {
    /// Feet at (`x`, `y`), and no mark on it: that would be too much. An
    /// ordinary one, where there is no great one of its kind.
    pub fn great(kind: Foe, depth: i32, x: f32, y: f32) -> Mob {
        let mut m = Mob::new(kind, None, depth, x, y);
        if of(kind).is_none() {
            return m;
        }
        (m.great, m.size) = (true, 1.0);
        let k = m.kit();
        m.max_hp = k.hp * toughness(depth);
        m.hp = m.max_hp;
        m.a = Actor::new(x, y, k.w, k.h);
        m
    }

    /// Its numbers.
    pub fn kit(&self) -> Kit {
        let k = kit(self.kind);
        match self.grand() {
            Some(g) => Kit { w: g.w, h: g.h, hp: k.hp * g.hp, speed: k.speed * g.speed, sway: k.sway * STEADY, ..k },
            None => k,
        }
    }

    pub(crate) fn grand(&self) -> Option<Great> {
        if self.great { of(self.kind) } else { None }
    }

    pub fn name(&self) -> &'static str {
        self.grand().map_or(self.kind.name(), |g| g.name)
    }

    /// How many times the damage of its kind it does.
    pub(crate) fn bite(&self) -> f32 {
        self.grand().map_or(1.0, |g| g.bite)
    }

    /// How much further than its kind it reaches, and is drawn holding things.
    pub(crate) fn reach(&self) -> f32 {
        if self.great { REACH } else { 1.0 }
    }

    /// Either of two, for a great one and any other.
    pub(crate) fn if_great<T>(&self, great: T, other: T) -> T {
        if self.great { great } else { other }
    }
}

impl Run {
    /// The ground jumps along both sides of a heavy blow at (`x`, `feet`), or
    /// only on the side it faces.
    pub(crate) fn ripple(&mut self, x: f32, feet: f32, sides: &[f32], from: f32, n: i32) {
        for side in sides {
            for i in 0..n {
                let ox = x + side * (from + 17.0 * i as f32);
                let Some(s) = self.hunt.nav.spot(ox, feet - 2.0).filter(|s| (s.y as f32 - feet).abs() < 12.0 && !s.bad) else { break };
                self.hunt.omens.push((Omen::Shock, ox, s.y as f32, 9 + 9 * i));
            }
        }
    }

    /// Lumps of the ceiling come down on whoever is after it.
    pub(crate) fn bring_down(&mut self) {
        let (px, py) = self.quarry();
        for (i, dx) in [0.0, -26.0, 26.0].into_iter().enumerate() {
            if let Some(y) = self.ceiling(px + dx, py, 120) {
                self.hunt.omens.push((Omen::Fall, px + dx, y as f32 + 1.0, 34 + 10 * i as i32));
            }
        }
    }

    /// Someone small comes along with a great one, or out of it.
    fn brood(&mut self, kind: Foe, x: f32, feet: f32, side: f32) -> &mut Mob {
        let mut o = Mob::new(kind, None, self.depth, x, feet);
        let k = o.kit();
        o.size = 1.0;
        o.a = Actor::new(x, feet, k.w, k.h);
        o.max_hp = k.hp * toughness(self.depth) * tamed(self.route.twist).0;
        (o.hp, o.awake) = (o.max_hp, true);
        (o.a.vx, o.a.vy, o.stun, o.flinch) = (side * 80.0, -120.0, 14, 40);
        self.mobs.push(o);
        self.mobs.last_mut().unwrap()
    }

    /// What a great one leaves, besides what its kin would.
    pub(crate) fn great_passing(&mut self, m: &Mob) {
        let ((x, y), feet) = (m.a.mid(), m.a.y + m.a.h as f32);
        match m.kind {
            // Two large ones, which are two small ones each.
            Foe::Slime => {
                for side in [-1.0, 1.0] {
                    let hp = m.max_hp * 0.3;
                    let o = self.brood(Foe::Slime, x + side * 5.0, feet, side);
                    let k = kit(Foe::Slime);
                    o.size = 1.5;
                    o.a = Actor { vx: o.a.vx, vy: o.a.vy, ..Actor::new(x + side * 5.0, feet, k.w * 3 / 2, k.h * 3 / 2) };
                    (o.hp, o.max_hp) = (hp, hp);
                }
            }
            Foe::Sporeling => {
                for side in [-1.0, 1.0] {
                    self.brood(Foe::Sporeling, x + side * 5.0, feet, side);
                }
            }
            // The rest of what it carried.
            Foe::Bomber if m.act != Act::Charge => {
                self.lit_keg(x - 7.0, y - 6.0, -70.0, -120.0, 84);
                self.lit_keg(x + 7.0, y - 6.0, 70.0, -120.0, 98);
            }
            Foe::Mimic => self.world.spray(x, y, COIN, 24, 150.0),
            Foe::Wight => self.dismiss(m),
            _ => {}
        }
    }

    /// Those buried with a king get up with him.
    pub(crate) fn court(&mut self, m: &Mob) {
        let (x, feet) = (m.a.mid().0, m.a.y + m.a.h as f32);
        for side in [-1.0, 1.0] {
            let at = x + side * 22.0;
            let Some(top) = self.turf(at, feet, 16, 16) else { continue };
            let a = Actor::new(at, top as f32, kit(Foe::Skeleton).w, kit(Foe::Skeleton).h);
            if a.hits(&self.world.grid, a.x as i32, a.y as i32, a.w, a.h) {
                continue;
            }
            self.world.spray(at, top as f32 - 3.0, ASH, 12, 80.0);
            // Bones that hold together no longer than he does.
            self.brood(Foe::Skeleton, at, top as f32, 0.0).thrall = true;
        }
    }

    /// Those that came up with a king lie down when he does.
    pub(crate) fn dismiss(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        for o in self.mobs.iter_mut().filter(|o| o.thrall && o.kind == Foe::Skeleton) {
            let (ox, oy) = o.a.mid();
            if (ox - x).hypot(oy - y) < 300.0 {
                o.hp = 0.0;
            }
        }
    }

    /// Whether a land has a great one in store tonight: only the wilder ones,
    /// and sooner by night.
    pub(crate) fn grand_guest(&mut self, strong: i32) -> bool {
        strong > 1 && self.rng.chance(if is_night(self.ticks) { 22 } else { 12 })
    }
}
