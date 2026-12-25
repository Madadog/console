//! Words: two runes on one skill that mean something together. A skill with
//! both of a pair has the word, as many times over as it has pairs.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Word {
    Pyre,
    Brittle,
    Storm,
    Harvest,
    Flurry,
    Quake,
    Canon,
    Swarm,
    Skewer,
    Miser,
    Steam,
    Accord,
}

pub const NWORDS: usize = 12;
pub const WORDS: [Word; NWORDS] = [
    Word::Pyre,
    Word::Brittle,
    Word::Storm,
    Word::Harvest,
    Word::Flurry,
    Word::Quake,
    Word::Canon,
    Word::Swarm,
    Word::Skewer,
    Word::Miser,
    Word::Steam,
    Word::Accord,
];

/// How much greatest health HARVEST can add in one run.
pub const HARVEST_MAX: f32 = 50.0;
/// How many hits may shake the floor in one step, however many land.
pub(super) const MAX_QUAKES: u32 = 10;

impl Word {
    pub fn name(self) -> &'static str {
        ["PYRE", "BRITTLE", "STORM", "HARVEST", "FLURRY", "QUAKE", "CANON", "SWARM", "SKEWER", "MISER", "STEAM", "ACCORD"]
            [self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "Foes it bursts leave the floor on fire.",
            "Crits on chilled foes freeze them solid.",
            "Every 4th cast calls lightning on foes.",
            "Its kills raise your greatest health, by up to 50.",
            "A cast may leave the skill ready at once.",
            "Its hits shake the foes standing near.",
            "Its echoes hit harder.",
            "Its shards hunt for foes.",
            "It hits harder for each foe it passes.",
            "The coins you carry add to its damage.",
            "Fire on frost bursts in a cloud of steam.",
            "Casts it links to hit harder.",
        ][self as usize]
    }
    /// The two runes that spell it.
    pub fn runes(self) -> (Rune, Rune) {
        [
            (Rune::Ember, Rune::Burst),
            (Rune::Frost, Rune::Sharp),
            (Rune::Volt, Rune::Surge),
            (Rune::Reap, Rune::Leech),
            (Rune::Haste, Rune::Fork),
            (Rune::Brutal, Rune::Swell),
            (Rune::Echo, Rune::Surge),
            (Rune::Seek, Rune::Split),
            (Rune::Pierce, Rune::Sharp),
            (Rune::Hoard, Rune::Brutal),
            (Rune::Ember, Rune::Frost),
            (Rune::Link, Rune::Hoard),
        ][self as usize]
    }
    pub fn fits(self, s: Skill) -> bool {
        let (a, b) = self.runes();
        a.fits(s) && b.fits(s)
    }
    /// How many times over the runes on a skill spell it.
    pub fn count(self, slot: &Slot) -> u32 {
        let (a, b) = self.runes();
        if self.fits(slot.skill) {
            slot.rune(a).min(slot.rune(b))
        } else {
            0
        }
    }
    /// The rune that goes with `r` in it, if `r` is one of its two.
    pub fn other(self, r: Rune) -> Option<Rune> {
        let (a, b) = self.runes();
        if r == a {
            Some(b)
        } else if r == b {
            Some(a)
        } else {
            None
        }
    }
}

/// The words one more `r` would put on this skill for the first time.
pub fn finishes(slot: &Slot, r: Rune) -> Vec<Word> {
    WORDS
        .iter()
        .copied()
        .filter(|w| w.fits(slot.skill) && slot.rune(r) == 0 && w.other(r).is_some_and(|o| slot.rune(o) > 0))
        .collect()
}

impl Sim {
    /// Put `n` of a rune on a slot, and say so if that spells a word.
    pub(super) fn set_rune(&mut self, slot: usize, r: Rune, n: u8) {
        let Some(s) = self.slots.get_mut(slot) else { return };
        let new = finishes(s, r);
        s.runes[r as usize] = s.runes[r as usize].saturating_add(n);
        for w in new {
            self.events.push(Ev::Word(slot, w));
        }
    }

    /// How strongly a slot has a word: 0 is not at all.
    pub fn word(&self, slot: u8, w: Word) -> u32 {
        self.specs.get(slot as usize).map_or(0, |s| s.words[w as usize] as u32)
    }

    /// STORM: lightning on the nearest few foes.
    pub(super) fn call_storm(&mut self, slot: u8) {
        let n = 1 + self.word(slot, Word::Storm);
        let Some(&sp) = self.specs.get(slot as usize) else { return };
        let mut struck: Vec<u32> = Vec::new();
        for _ in 0..n.min(8) {
            let Some(i) = self.nearest_enemy(self.player.pos, 230.0, &struck) else { break };
            struck.push(self.enemies[i].id);
            self.events.push(Ev::Strike(self.enemies[i].pos));
            self.hurt_enemy(i, sp.dmg * 1.4, Src { slot, depth: 8 }, V2::ZERO);
        }
    }

    /// BRITTLE: hold a foe where it stands, and call off what it was up to.
    /// Bosses and hives don't freeze, and nothing freezes twice in a row.
    pub(super) fn freeze(&mut self, i: usize, secs: f32) {
        let e = &mut self.enemies[i];
        let flying = e.kind == Kind::Hopper && e.state == 2;
        if matches!(e.kind, Kind::Boss | Kind::Hive) || e.thaw > 0.0 || flying || e.under || e.hp <= 0.0 {
            return;
        }
        e.frozen = if e.elite { secs * 0.5 } else { secs };
        e.thaw = e.frozen + 1.5;
        e.tell = 0.0;
        if e.kind != Kind::Angler {
            e.state = 0;
            e.t = e.t.max(0.5);
        }
        let (id, pos) = (e.id, e.pos);
        self.blasts.retain(|b| b.owner != id);
        self.events.push(Ev::Freeze(pos));
    }

    /// QUAKE: part of a hit, on everything near where it landed.
    pub(super) fn quake(&mut self, pos: V2, id: u32, dmg: f32, src: Src, area: f32) {
        if self.quakes >= MAX_QUAKES {
            return;
        }
        self.quakes += 1;
        self.events.push(Ev::Quake(pos, 28.0 * area));
        for j in 0..self.enemies.len() {
            let e = &self.enemies[j];
            if e.up() && e.id != id && e.pos.dist(pos) < e.r + 28.0 * area {
                self.hurt_enemy(j, dmg, Src { slot: src.slot, depth: 8 }, (e.pos - pos).norm() * 40.0);
            }
        }
    }

    /// Fire on the floor, from PYRE: it bites whatever stands in it.
    pub(super) fn update_fires(&mut self) {
        let mut i = 0;
        while i < self.fires.len() {
            let mut f = self.fires[i];
            f.life -= DT;
            f.tick -= DT;
            if f.tick <= 0.0 {
                f.tick = 0.3;
                for j in 0..self.enemies.len() {
                    if self.enemies[j].up() && self.enemies[j].pos.dist(f.pos) < self.enemies[j].r + f.r {
                        self.hurt_enemy(j, f.dmg, f.src, V2::ZERO);
                    }
                }
            }
            if f.life <= 0.0 {
                self.fires.swap_remove(i);
            } else {
                self.fires[i] = f;
                i += 1;
            }
        }
    }

    /// Hounds run at the nearest foe, through anything, and worry at it.
    pub(super) fn update_hounds(&mut self) {
        let pp = self.player.pos;
        let mut i = 0;
        while i < self.hounds.len() {
            let mut h = self.hounds[i];
            h.life -= DT;
            h.bite -= DT;
            let prey = self.nearest_enemy(h.pos, 420.0, &[]);
            let (to, near) = match prey {
                Some(j) => (self.enemies[j].pos, self.enemies[j].r + h.r + 2.0),
                // Nothing to hunt: at heel.
                None => (pp + V2::from_angle(self.stats.time * 1.5 + i as f32 * 2.1) * 20.0, 0.0),
            };
            let d = to - h.pos;
            let want = d.norm() * if prey.is_some() { 175.0 } else { (d.len() * 4.0).min(120.0) };
            h.vel += (want - h.vel) * 0.14;
            h.pos += h.vel * DT;
            if h.vel.len() > 8.0 {
                h.face = h.vel.norm();
            }
            if let Some(j) = prey.filter(|_| h.bite <= 0.0 && d.len() < near) {
                h.bite = 0.42;
                h.vel = d.norm() * -70.0;
                self.hurt_enemy(j, h.dmg, h.src, d.norm() * 25.0);
            }
            if h.life <= 0.0 {
                self.hounds.swap_remove(i);
            } else {
                self.hounds[i] = h;
                i += 1;
            }
        }
    }
}
