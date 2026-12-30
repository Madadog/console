//! How each class's special grows: four tiers, reached by level. The numbers
//! and words are here; what they do is in `player.rs`, `volley.rs`, `flail.rs`
//! and `mason.rs`.

use crate::sim::*;

/// The levels at which a special reaches each of its tiers.
pub const TIERS: [i32; 4] = [1, 4, 8, 13];
pub const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

/// The sword's flying cut: how long it flies, how far it reaches to either
/// side, how hard it hits, and what each foe it goes through leaves of it.
pub struct Crescent {
    pub life: i32,
    pub half: i32,
    pub dmg: f32,
    pub keep: f32,
}

pub const CRESCENT: [Crescent; 4] = [
    Crescent { life: 13, half: 6, dmg: 1.5, keep: 0.0 },
    Crescent { life: 20, half: 7, dmg: 1.7, keep: 0.65 },
    Crescent { life: 27, half: 9, dmg: 1.9, keep: 1.0 },
    Crescent { life: 36, half: 12, dmg: 2.2, keep: 1.0 },
];

/// The shadowstep: ticks it lasts, how hard it cuts, and how long those it went
/// through stand dazed, with their backs open.
pub struct Shadowstep {
    pub ticks: i32,
    pub dmg: f32,
    pub daze: i32,
}

pub const SHADOWSTEP: [Shadowstep; 4] = [
    Shadowstep { ticks: 11, dmg: 2.4, daze: 26 },
    Shadowstep { ticks: 13, dmg: 2.7, daze: 36 },
    Shadowstep { ticks: 13, dmg: 3.0, daze: 44 },
    Shadowstep { ticks: 15, dmg: 3.0, daze: 50 },
];
/// How hard the fourth tier's second cut is; it comes from behind.
pub const PARTING: f32 = 0.6;

/// The quake: how far it reaches, how hard it hits right there, and how long it
/// stuns.
pub struct Quake {
    pub reach: f32,
    pub dmg: f32,
    pub stun: i32,
}

pub const QUAKE: [Quake; 4] = [
    Quake { reach: 46.0, dmg: 2.0, stun: 0 },
    Quake { reach: 60.0, dmg: 2.1, stun: 0 },
    Quake { reach: 72.0, dmg: 2.2, stun: 40 },
    Quake { reach: 84.0, dmg: 2.3, stun: 40 },
];

/// The thrown spear: how long it flies, how hard it hits on its way out and
/// back, and for how long it pins.
pub struct Throw {
    pub life: i32,
    pub dmg: f32,
    pub back: f32,
    pub pin: i32,
}

pub const THROW: [Throw; 4] = [
    Throw { life: 20, dmg: 1.6, back: 0.7, pin: 90 },
    Throw { life: 28, dmg: 1.9, back: 1.0, pin: 130 },
    Throw { life: 36, dmg: 2.1, back: 1.8, pin: 190 },
    Throw { life: 44, dmg: 2.4, back: 2.0, pin: 190 },
];

/// The rain: how many arrows, and how far apart the outermost fall.
pub const RAIN: [(i32, u32); 4] = [(7, 42), (10, 46), (12, 50), (12, 50)];

/// The stream: ticks it lasts, how far it hits, and how hard each time.
pub const POUR: [(i32, f32, f32); 4] = [(36, 80.0, 0.45), (44, 95.0, 0.5), (50, 110.0, 0.65), (100, 110.0, 0.7)];

/// The drill: ticks it lasts, and how hard it hits.
pub const DRILL: [(i32, f32); 4] = [(15, 1.8), (20, 2.2), (26, 2.6), (30, 2.8)];

/// The haul: how far in lengths of the chain, and how hard it bites.
pub const HAUL: [(f32, f32); 4] = [(1.35, 1.0), (1.6, 1.15), (1.8, 1.25), (2.0, 1.4)];

/// The wall: how many stand, how hard one hits whoever it throws up, and how
/// fast that is.
pub const RAMPART: [(usize, f32, f32); 4] = [(1, 1.1, 240.0), (2, 1.3, 260.0), (3, 1.5, 290.0), (3, 1.7, 290.0)];

/// The second half of a special, still to come.
#[derive(Clone, Copy, Debug)]
pub enum After {
    /// The ground heaves once more.
    Quake(f32, f32),
    /// More arrows, around the same place.
    Rain(f32, f32),
}

/// Ticks until then.
pub const LATER: i32 = 22;

impl Class {
    /// What its special does that it did not before, for each tier.
    pub fn tiers(self) -> [&'static str; 4] {
        match self {
            Class::Sword => [
                "CRESCENT I: A SHORT FLYING CUT, SPENT ON THE FIRST FOE",
                "CRESCENT II: GOES ON THROUGH FOES, WEAKER EACH TIME",
                "CRESCENT III: FLIES FAR, AND NO FOE WEAKENS IT",
                "CRESCENT IV: WIDE, AND ACROSS THE ROOM",
            ],
            Class::Dagger => [
                "SHADOWSTEP I: THROUGH FOES, WHO STAND DAZED",
                "SHADOWSTEP II: FURTHER, AND THEY ARE DAZED FOR LONGER",
                "SHADOWSTEP III: LEAVES THEM BLEEDING",
                "SHADOWSTEP IV: CUTS EVERYONE AGAIN, FROM BEHIND",
            ],
            Class::Hammer => [
                "QUAKE I: SHATTERS THE GROUND RIGHT AROUND YOU",
                "QUAKE II: REACHES FURTHER",
                "QUAKE III: STUNS WHOEVER IT SHAKES",
                "QUAKE IV: THE GROUND HEAVES A SECOND TIME",
            ],
            Class::Spear => [
                "THROW I: TAKES ONE FOE ALONG, AND PINS THEM",
                "THROW II: FLIES FURTHER, THROUGH EVERYONE",
                "THROW III: PINS FOR LONGER, AND HITS HARD COMING BACK",
                "THROW IV: BRINGS THE PINNED BACK WITH IT",
            ],
            Class::Bow => [
                "RAIN I: SEVEN ARROWS",
                "RAIN II: TEN ARROWS",
                "RAIN III: TWELVE ARROWS, AND EVERY OTHER ONE BURNS",
                "RAIN IV: IT RAINS TWICE",
            ],
            Class::Staff => [
                "POUR I: A SHORT STREAM",
                "POUR II: LONGER, AND IT REACHES FURTHER",
                "POUR III: HITS MUCH HARDER",
                "POUR IV: THE NEXT ELEMENT FOLLOWS AT ONCE",
            ],
            Class::Pick => [
                "DRILL I: A SHORT DASH THROUGH ROCK AND FOES",
                "DRILL II: GOES FURTHER",
                "DRILL III: FURTHER STILL, AND STUNS",
                "DRILL IV: ENDS IN A BLAST",
            ],
            Class::Flail => [
                "HAUL I: BITES AND YANKS",
                "HAUL II: REACHES FURTHER",
                "HAUL III: WHOEVER IS PULLED IN IS STRUCK AS THEY LAND",
                "HAUL IV: ENDS IN A SLAM THAT HITS EVERYONE AROUND",
            ],
            Class::Mason => [
                "WALL I: ONE STANDS AT A TIME",
                "WALL II: TWO STAND, AND HIT HARDER",
                "WALL III: THREE STAND, AND THROW HIGHER",
                "WALL IV: THE OLDEST BURSTS AS IT MAKES WAY",
            ],
        }
    }
}

impl Class {
    /// What its special is called at a tier, and what it does there that it did
    /// not before.
    pub fn tier_text(self, k: usize) -> (&'static str, &'static str) {
        let s = self.tiers()[k];
        s.split_once(": ").unwrap_or((s, ""))
    }
}

/// Telling a player what their special does now: it stays next to the special's
/// bar until they have used it a few times.
#[derive(Clone, Copy, Default, Debug)]
pub struct Lesson {
    tier: usize,
    uses: i32,
    ticks: i32,
}

/// How often one has to use it, and how long the words stay at least and at
/// most, in ticks.
const USES: i32 = 3;
const READ: (i32, i32) = (480, 3600);

impl Lesson {
    /// Another tick, at the end of which the special is at this tier.
    pub fn go_on(&mut self, tier: usize, used: bool) {
        if tier != self.tier {
            *self = Lesson { tier, ..Lesson::default() };
        }
        self.ticks = (self.ticks + 1).min(READ.1);
        self.uses += used as i32;
    }

    pub fn is_on(&self) -> bool {
        self.ticks < READ.0 || self.uses < USES && self.ticks < READ.1
    }

    /// Whether it has only just begun.
    pub fn is_news(&self) -> bool {
        self.ticks < READ.0
    }
}

impl Player {
    /// How far its special has come, from 0 to 3.
    pub fn tier(&self) -> usize {
        TIERS.iter().rposition(|l| self.level >= *l).unwrap_or(0)
    }
}

impl Run {
    /// What follows a special of the fourth tier.
    pub(crate) fn follow_up(&mut self) {
        let Some((t, what)) = self.tricks.after else { return };
        if t > 1 {
            self.tricks.after = Some((t - 1, what));
            return;
        }
        self.tricks.after = None;
        match what {
            After::Quake(x, y) => self.heave(x, y, 0.7),
            After::Rain(x, y) => self.volley(x, y),
        }
    }
}
