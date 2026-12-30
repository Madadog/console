//! The trial: its doors shut behind whoever begins it, foes come in waves,
//! and those who are left standing choose a relic.

use crate::cells::*;
use crate::gen::*;
use crate::people::CAST;
use crate::relics::RELICS;
use crate::rooms::*;
use crate::sim::*;

/// A trial under way.
#[derive(Clone)]
pub struct Trial {
    /// Its plinth's place, and the corner of its room.
    site: (i32, i32),
    x: i32,
    y: i32,
    pub wave: i32,
    /// Ticks into this wave, or until the next while it is negative.
    pub(crate) t: i32,
    pub coming: Vec<Arrival>,
    /// Boxes that shut the doors: x, y, width, height.
    seal: Vec<(i32, i32, i32, i32)>,
    /// Ticks the player has spent outside.
    away: i32,
}

/// Someone about to step out of the air, with their feet at a place.
#[derive(Clone, Copy)]
pub struct Arrival {
    foe: Foe,
    elite: Option<Elite>,
    great: bool,
    pub x: f32,
    pub y: f32,
    /// Ticks to go.
    pub t: i32,
}

pub const WAVES: i32 = 3;
/// Ticks of warning before someone appears, and between waves.
pub const HERALD: i32 = 54;
const PAUSE: i32 = 70;
/// A wave with someone in it who can't be got at is over after this long.
const LONG: i32 = 60 * 75;
/// How far into the room the shut doors reach, and how far under its floor the
/// one in the shaft is.
const SHUT: i32 = 12;
const SUNK: i32 = 5;
/// How long one may be gone.
const GONE: i32 = 240;

impl Trial {
    pub fn doors(&self) -> impl Iterator<Item = (i32, i32, i32, i32)> + '_ {
        self.seal.iter().copied()
    }

    /// Whether a place is in its room.
    pub fn holds(&self, (x, y): (f32, f32)) -> bool {
        x > self.x as f32 && x < (self.x + ROOM_W) as f32 && y > self.y as f32 && y < (self.y + ROOM_H) as f32
    }

    /// Whether a place is in its room and on this side of the doors that are
    /// shut. The walls go on for a little behind those, and so do the passages.
    pub fn within(&self, (x, y): (f32, f32)) -> bool {
        let (dx, dy) = (x - self.x as f32, y - self.y as f32);
        let beside = dx < SHUT as f32 || dx > (ROOM_W - SHUT) as f32 || dy < SHUT as f32;
        let below = dy > (FLOOR + SUNK) as f32 && self.seal.iter().any(|s| s.1 == self.y + FLOOR + SUNK && dx > SHAFT.0 as f32 && dx < SHAFT.1 as f32);
        self.holds((x, y)) && !beside && !below
    }

    /// The top left corner of its room.
    pub fn corner(&self) -> (i32, i32) {
        (self.x, self.y)
    }
}

/// Every cell of some boxes.
fn cells(v: &[(i32, i32, i32, i32)]) -> impl Iterator<Item = (i32, i32)> + '_ {
    v.iter().flat_map(|&(x, y, w, h)| (0..w * h).map(move |k| (x + k % w, y + k / w)))
}

impl Draft<'_> {
    pub(crate) fn trial(&mut self, k: i32, _halves: &[Span]) {
        let y0 = self.floor;
        // The plinth, clear of the shaft.
        self.rect(166, y0 - 4, 56, 4, STONE);
        self.rect(174, y0 - 9, 40, 5, STONE);
        self.put(Thing::Site(SiteKind::Trial), 194, y0 - 9);
        self.put(Thing::Torch, 172, 108);
        self.put(Thing::Torch, 216, 108);
        if k == 0 {
            // Weights to cut loose on whoever comes.
            for x in [38, 76, 176, 216] {
                self.weight(x);
            }
            self.shelf(14, 34, 118, STONE);
        } else {
            self.gallery(26, 62, 121);
            self.prop(Prop::Barrel, 40, 121);
            self.prop(Prop::Keg, 56, y0);
            self.lamp(58);
            self.lamp(194);
        }
    }
}

impl Run {
    /// Shuts the doors and calls the first wave.
    pub(crate) fn begin_trial(&mut self, site: usize) {
        if self.trial.is_some() {
            return;
        }
        let s = self.sites[site];
        let Some(i) = self.world.floor.room_at(s.x, s.y - 8) else { return };
        let room = &self.world.floor.rooms[i];
        let (x, y) = (room.x * ROOM_W, room.y * ROOM_H);
        let mut seal = Vec::new();
        let mut shut = |x0: i32, y0: i32, w: i32, h: i32| seal.push((x + x0, y + y0, w, h));
        if room.ways & LEFT != 0 {
            shut(SHUT - 7, DOOR_TOP, 7, FLOOR - DOOR_TOP);
        }
        if room.ways & RIGHT != 0 {
            shut(ROOM_W - SHUT, DOOR_TOP, 7, FLOOR - DOOR_TOP);
        }
        if room.doors & UP != 0 {
            shut(SHAFT.0, SHUT - 6, SHAFT.1 - SHAFT.0, 6);
        }
        if room.doors & DOWN != 0 {
            shut(SHAFT.0, FLOOR + SUNK, SHAFT.1 - SHAFT.0, 6);
        }
        self.trial = Some(Trial { site: (s.x, s.y), x, y, wave: 0, t: -PAUSE, coming: Vec::new(), seal, away: 0 });
        self.cues.push(Cue::Say("THE DOORS ARE SHUT. HOLD OUT"));
        self.cues.push(Cue::Quake(s.x as f32, s.y as f32));
        self.shut_doors();
    }

    /// Whether this floor's trial is won, and its relics wait.
    pub fn trial_won(&self) -> bool {
        self.sites.iter().any(|s| s.kind == SiteKind::Trial && s.offer.is_some())
    }

    /// Fills whatever is open in the doorways: nothing breaks it.
    fn shut_doors(&mut self) {
        let Some(t) = &self.trial else { return };
        for (x, y) in cells(&t.seal) {
            if !matches!(self.world.grid.kind(x, y), Kind::Solid | Kind::Body) {
                self.world.grid.set(x, y, cell(BEDROCK, 9 + ((x ^ y) & 3) as u8));
            }
        }
    }

    pub(crate) fn run_trial(&mut self) {
        let Some(mut t) = self.trial.take() else { return };
        // Whoever breaks out and stays away has lost.
        t.away = if t.within(self.p.a.mid()) { 0 } else { t.away + 1 };
        if t.away == 20 {
            self.cues.push(Cue::Say("GO BACK, OR THE TRIAL IS LOST"));
        }
        if t.away > GONE {
            self.cues.push(Cue::Say("THE TRIAL IS LOST"));
            if let Some(s) = self.sites.iter_mut().find(|s| (s.x, s.y) == t.site) {
                s.used = true;
            }
            return self.open_doors(&t.seal);
        }
        // Those of other rooms gather behind the doors, where nobody can get at
        // them. A husk that lies in a heap is not done yet.
        let left = self.mobs.iter().any(|m| m.hp > 0.0 && t.within(m.a.mid())) || self.hunt.heaps.iter().any(|h| t.within((h.x, h.y)));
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
            t.coming = self.wave(t.x, t.y, t.wave);
        } else if t.t > HERALD + 4 && t.coming.is_empty() && (!left || t.t > LONG) {
            if t.wave == WAVES {
                self.win_trial(t.site);
                return self.open_doors(&t.seal);
            }
            t.t = -PAUSE;
            self.cues.push(Cue::Say(if t.wave + 1 == WAVES { "ONE MORE, AND ONE OF THEM IS STRONG" } else { "MORE ARE COMING" }));
        }
        self.trial = Some(t);
        if self.ticks.is_multiple_of(8) {
            self.shut_doors();
        }
    }

    fn open_doors(&mut self, seal: &[(i32, i32, i32, i32)]) {
        for (x, y) in cells(seal) {
            if self.world.grid.mat(x, y) == BEDROCK {
                self.world.grid.set(x, y, 0);
                if (x + y) % 5 == 0 {
                    self.world.throw(x, y, cell(GRAVEL, 8), 0.0, -40.0);
                }
            }
        }
    }

    /// Lays out three relics on the plinth.
    fn win_trial(&mut self, at: (i32, i32)) {
        let Some(site) = self.sites.iter().position(|s| (s.x, s.y) == at) else { return };
        let mut pool: Vec<Relic> = RELICS.iter().copied().filter(|r| !self.p.owns(*r)).collect();
        let mut cards = [None; 3];
        for c in &mut cards {
            if !pool.is_empty() {
                *c = Some(Card::Relic(pool.swap_remove(self.rng.range(0, pool.len() as i32 - 1) as usize)));
            }
        }
        self.cues.push(Cue::Won);
        if cards == [None; 3] {
            // Every one is owned: a boon instead.
            self.p.picks += 1;
            self.sites[site].used = true;
            return self.cues.push(Cue::Say("NO RELICS LEFT: ONE MORE BOON INSTEAD"));
        }
        self.cues.push(Cue::Say("YOU HELD OUT. CHOOSE A RELIC"));
        self.sites[site].offer = Some(Pick { why: Why::Site(site), cards, prices: [Price::Free; 3] });
    }

    /// Who comes in a wave, and where.
    fn wave(&mut self, x: i32, y: i32, n: i32) -> Vec<Arrival> {
        let mut left = ((2.0 + 3.4 * self.depth as f32) * [0.8, 1.0, 0.9][n as usize - 1]) as i32;
        let mut all: Vec<Arrival> = Vec::new();
        // Not those who need a place of their own, or go through walls.
        let fits = |f: Foe| !matches!(f, Foe::Sentry | Foe::Burrower | Foe::Wraith | Foe::Spider);
        while left > 1 && all.len() < 6 {
            let weight = |c: &crate::people::Cast| if fits(c.foe) && c.from <= self.depth && c.cost <= left + 1 { c.weight[self.route.biome as usize] + 1 } else { 0 };
            let sum: u32 = CAST.iter().map(weight).sum();
            let mut k = self.rng.range(0, sum as i32 - 1) as u32;
            let Some(c) = CAST.iter().find(|c| {
                let w = weight(c);
                let hit = k < w;
                k = k.wrapping_sub(w);
                hit
            }) else {
                break;
            };
            // The last wave has someone to look out for.
            let first = n == WAVES && all.is_empty();
            let great = first && self.depth > 1 && crate::great::of(c.foe).is_some() && self.rng.chance(50);
            let k = if great { crate::great::of(c.foe).map_or((0, 0), |g| (g.w, g.h)) } else { (kit(c.foe).w, kit(c.foe).h) };
            let taken = |x: f32| all.iter().any(|a| (a.x - x).abs() < 16.0);
            let Some((ax, ay)) = (0..30).find_map(|_| self.landing(x, y, k).filter(|p| !taken(p.0))) else { break };
            let elite = (first && !great).then(|| ELITES[self.rng.range(0, ELITES.len() as i32 - 1) as usize]);
            left -= c.cost;
            // Scarabs come by the handful here too.
            for k in 0..if c.foe == Foe::Scarab { 3 } else { 1 } {
                let elite = elite.filter(|_| k == 0);
                all.push(Arrival { foe: c.foe, elite, great: great && k == 0, x: ax + [0.0, 7.0, -7.0][k], y: ay, t: HERALD + all.len() as i32 * 9 });
            }
        }
        for a in &all {
            self.cues.push(Cue::Warn(a.x, a.y));
        }
        all
    }

    /// Somewhere in the room with firm ground, a little way off the player.
    fn landing(&mut self, x: i32, y: i32, (w, h): (i32, i32)) -> Option<(f32, f32)> {
        let at = (x + self.rng.range(26, ROOM_W - 26)) as f32;
        if (at - self.p.a.mid().0).abs() < 36.0 {
            return None;
        }
        let (g, top) = (&self.world.grid, y + 44);
        // The lowest there is: up on a hanging block nobody could get at them.
        (top..y + FLOOR + 1).rev().find_map(|feet| {
            let a = Actor::new(at, feet as f32, w, h);
            let (x0, y0) = a.cell();
            (y0 > y + CEIL && !a.hits(g, x0, y0, a.w, a.h) && a.footing(g, x0, y0 + a.h - 1, false)).then_some((at, feet as f32))
        })
    }

    fn arrival(&mut self, a: &Arrival) {
        let mut m = if a.great { Mob::great(a.foe, self.depth, a.x, a.y) } else { Mob::new(a.foe, a.elite, self.depth, a.x, a.y) };
        (m.awake, m.wait) = (true, 30);
        m.a.face = (self.p.a.mid().0 - a.x).signum();
        self.world.spray(a.x, a.y - 8.0, SMOKE, 14, 60.0);
        self.cues.push(Cue::Burst(a.x, a.y - 8.0, 13.0, Harm::Shock));
        self.mobs.push(m);
    }
}
