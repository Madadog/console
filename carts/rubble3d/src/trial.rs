//! The trial, as in RUBBLE: its doors shut behind whoever begins it, foes come in
//! waves, and whoever is left standing chooses a relic.

use crate::cells::*;
use crate::foes::Foe;
use crate::gen::{biome, spot, Place};
use crate::kinds::{Elite, Kind, ELITES};
use crate::maths::*;
use crate::relics::*;
use crate::run::*;
use crate::stalls::*;
use crate::stuff::*;

pub struct Trial {
    stall: usize,
    pub room: Place,
    pub wave: u32,
    /// Ticks into this wave, or until the next while it is negative.
    pub t: i32,
    coming: Vec<Arrival>,
    /// The cells that shut the doors.
    gates: Vec<u32>,
    /// Ticks the player has spent outside.
    away: u32,
}

/// Someone about to step out of the air.
struct Arrival {
    kind: Kind,
    elite: Option<Elite>,
    great: bool,
    p: V3,
    t: u32,
}

pub const WAVES: u32 = 3;
/// Ticks of warning before someone appears, and between waves.
const HERALD: u32 = 54;
const PAUSE: i32 = 70;
/// A wave with someone in it who can't be got at is over after this long.
const LONG: i32 = 60 * 75;
/// How long one may be gone.
const GONE: u32 = 240;

/// What somebody counts for in a wave.
fn cost(k: Kind) -> i32 {
    (k.kit().hp / 26.0).ceil() as i32
}

impl Run {
    /// Shuts the doors and calls the first wave.
    pub fn begin_trial(&mut self, stall: usize) {
        if self.trial.is_some() {
            return;
        }
        let p = self.stalls[stall].p;
        let Some(&room) = self.layer.rooms.iter().find(|r| r.holds(p)) else { return };
        let mut gates = Vec::new();
        // Whatever is open in the walls, where the ways come in.
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            for d in 0..5 {
                for s in -26..=26 {
                    let (x, z) = if dx != 0 { (room.cx + dx * (room.hx + d), room.cz + s) } else { (room.cx + s, room.cz + dz * (room.hz + d)) };
                    for y in room.f - 1..room.f + 50 {
                        if inside([x, y, z]) && !is(self.site.w.get([x, y, z]), F_SOLID) {
                            gates.push(index([x, y, z]) as u32);
                        }
                    }
                }
            }
        }
        self.trial = Some(Trial { stall, room, wave: 0, t: -PAUSE, coming: Vec::new(), gates, away: 0 });
        self.cue(Cue::Say("THE DOORS ARE SHUT. HOLD OUT"));
        self.cue(Cue::Slam(p));
        self.shut_doors();
    }

    fn shut_doors(&mut self) {
        let Some(t) = &self.trial else { return };
        for &i in &t.gates {
            if !is(self.site.w.mat[i as usize], F_SOLID) {
                self.site.w.put(i as usize, BEDROCK, 0);
            }
        }
    }

    fn open_doors(&mut self, gates: &[u32]) {
        for &i in gates {
            if self.site.w.mat[i as usize] == BEDROCK {
                self.site.w.put(i as usize, AIR, 0);
            }
        }
    }

    pub(crate) fn run_trial(&mut self) {
        let Some(mut t) = self.trial.take() else { return };
        // Whoever breaks out and stays away has lost.
        t.away = if self.bodies_up().any(|a| t.room.holds(a.p)) { 0 } else { t.away + 1 };
        if t.away == 20 {
            self.cue(Cue::Say("GO BACK, OR THE TRIAL IS LOST"));
        }
        if t.away > GONE {
            self.cue(Cue::Say("THE TRIAL IS LOST"));
            self.stalls[t.stall].used = true;
            return self.open_doors(&t.gates);
        }
        let left = self.foes.iter().any(|f| f.hp > 0.0 && t.room.holds(f.a.p));
        t.t += 1;
        for a in &mut t.coming {
            a.t -= 1;
            if a.t == 0 {
                self.arrival(a);
            }
        }
        t.coming.retain(|a| a.t > 0);
        if t.t == 0 {
            t.wave += 1;
            t.coming = self.wave(&t.room, t.wave);
        } else if t.t > HERALD as i32 + 4 && t.coming.is_empty() && self.fresh.is_empty() && (!left || t.t > LONG) {
            if t.wave == WAVES {
                self.win_trial(t.stall);
                return self.open_doors(&t.gates);
            }
            t.t = -PAUSE;
            self.cue(Cue::Say(if t.wave + 1 == WAVES { "ONE MORE, AND ONE OF THEM IS STRONG" } else { "MORE ARE COMING" }));
        }
        self.trial = Some(t);
        if self.tick % 8 == 0 {
            self.shut_doors();
        }
    }

    /// Lays out three relics on the plinth.
    fn win_trial(&mut self, stall: usize) {
        let mut pool: Vec<Relic> = RELICS.iter().copied().filter(|r| !self.hero.owns(*r)).collect();
        let cards: [Option<Card>; 3] = std::array::from_fn(|_| (!pool.is_empty()).then(|| Card::Relic(pool.swap_remove(self.rng.int(0, pool.len() as i32) as usize))));
        self.cue(Cue::Unsealed);
        if cards == [None; 3] {
            // Every one is owned: a boon instead.
            self.hero.owed += 1;
            self.stalls[stall].used = true;
            return self.cue(Cue::Say("NO RELICS LEFT: ONE MORE BOON INSTEAD"));
        }
        self.cue(Cue::Say("YOU HELD OUT. CHOOSE A RELIC"));
        self.stalls[stall].offer = Some(Pick { why: Why::Stall(stall), cards, prices: [Price::Free; 3] });
    }

    /// Who comes in a wave, and where.
    fn wave(&mut self, room: &Place, n: u32) -> Vec<Arrival> {
        let mut left = ((2.0 + 3.4 * self.strong as f32) * [0.8, 1.0, 0.9][n as usize - 1]) as i32;
        let mut all: Vec<Arrival> = Vec::new();
        // Not those who need a place of their own, or go through walls.
        let pool: Vec<Kind> = biome(self.depth, self.seed).foes.iter().copied().filter(|k| !matches!(k, Kind::Sentry | Kind::Burrower | Kind::Wraith | Kind::Spider)).collect();
        while left > 0 && all.len() < 6 {
            let fits: Vec<Kind> = pool.iter().copied().filter(|&k| cost(k) <= left + 1).collect();
            if fits.is_empty() {
                break;
            }
            let kind = self.rng.pick(&fits);
            // The last wave has someone to look out for.
            let first = n == WAVES && all.is_empty();
            let great = first && self.strong > 1 && kind.great().is_some() && self.rng.chance(0.5);
            let kit = crate::kinds::kit_of(kind, great);
            let me = self.me.p;
            let Some(p) = (0..12).find_map(|_| spot(&self.site.w, &mut self.rng, room, kit.r + 0.5, kit.h).filter(|&p| (p - me).len() > 30.0 && all.iter().all(|a| (a.p - p).len() > 16.0))) else { break };
            let elite = (first && !great).then(|| self.rng.pick(&ELITES));
            left -= cost(kind);
            let t = HERALD + all.len() as u32 * 9;
            all.push(Arrival { kind, elite, great, p, t });
            if kind == Kind::Scarab {
                // These come by the handful here too.
                for x in [-7.0, 7.0] {
                    all.push(Arrival { kind, elite: None, great: false, p: p + v3(x, 0.0, 0.0), t: t + 4 });
                }
            }
        }
        for a in &all {
            self.omens.push(Omen { p: a.p, t: a.t, what: Portent::Mark });
        }
        all
    }

    fn arrival(&mut self, a: &Arrival) {
        self.spawn(a.kind, a.p);
        let to = self.me.mid() - a.p;
        let f: &mut Foe = self.fresh.iter_mut().rev().find(|f| f.kind == a.kind).unwrap();
        if a.great {
            f.grow();
        } else if let Some(e) = a.elite {
            f.set_apart(e);
        }
        (f.awake, f.wait, f.yaw) = (true, 30, to.yaw());
        self.cue(Cue::Burst(a.p + V3::UP * 6.0, 10.0, 0xC0A0FF));
    }
}
