//! How each class's special grows: four tiers, reached by level. The numbers
//! and words are here; what they do is in `player.rs` and `tricks.rs`.

use crate::arms::*;

/// The levels at which a special reaches each of its tiers.
pub const TIERS: [u32; 4] = [1, 4, 8, 13];
pub const NUMERALS: [&str; 4] = ["I", "II", "III", "IV"];

/// How far a special has come at a level, from 0 to 3.
pub fn tier(level: u32) -> usize {
    TIERS.iter().rposition(|l| level >= *l).unwrap_or(0)
}

/// The sword's flying cut: ticks it flies, how far it reaches to either side,
/// how hard it hits, and what each foe it goes through leaves of it.
pub const CRESCENT: [(u32, f32, f32, f32); 4] = [(16, 5.0, 1.5, 0.0), (24, 6.0, 1.7, 0.65), (32, 8.0, 1.9, 1.0), (46, 12.0, 2.2, 1.0)];

/// The shadowstep: ticks it lasts, how hard it cuts, and how long those it went
/// through stand dazed, with their backs open.
pub const SHADOWSTEP: [(u32, f32, u32); 4] = [(12, 1.6, 60), (15, 1.8, 80), (15, 2.1, 95), (17, 2.2, 105)];
/// How hard the fourth tier's second cut is; it comes from behind.
pub const PARTING: f32 = 0.6;

/// The quake: how far it reaches, how hard it hits right there, and for how long
/// it stuns.
pub const QUAKE: [(f32, f32, u32); 4] = [(24.0, 1.2, 14), (31.0, 1.3, 14), (37.0, 1.45, 60), (43.0, 1.55, 60)];

/// The thrown spear: ticks it flies, how hard it hits on its way out and back,
/// and for how long it pins.
pub const THROW: [(u32, f32, f32, u32); 4] = [(20, 1.6, 0.7, 90), (28, 1.9, 1.0, 130), (36, 2.1, 1.8, 190), (44, 2.4, 2.0, 190)];

/// The rain: how many arrows, and how far apart the outermost fall.
pub const RAIN: [(u32, f32); 4] = [(9, 10.0), (12, 11.0), (15, 12.0), (15, 12.0)];

/// The stream: ticks it lasts, how fast it goes, and how hard each drop hits.
pub const POUR: [(u32, f32, f32); 4] = [(36, 120.0, 0.4), (44, 140.0, 0.44), (50, 160.0, 0.6), (100, 160.0, 0.62)];

/// The drill: ticks it lasts, and how hard it hits.
pub const DRILL: [(u32, f32); 4] = [(16, 1.6), (21, 1.9), (27, 2.2), (31, 2.4)];

/// The haul: how far in lengths of the chain, and how hard it bites.
pub const HAUL: [(f32, f32); 4] = [(1.35, 1.0), (1.6, 1.15), (1.8, 1.25), (2.0, 1.4)];

/// The wall: how many stand, how hard one hits whoever it throws up, and how
/// fast that is.
pub const RAMPART: [(usize, f32, f32); 4] = [(1, 1.1, 90.0), (2, 1.3, 98.0), (3, 1.5, 110.0), (3, 1.7, 110.0)];

/// Ticks until the second half of a special.
pub const LATER: u32 = 22;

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
                "RAIN I: NINE ARROWS",
                "RAIN II: TWELVE ARROWS",
                "RAIN III: FIFTEEN ARROWS, AND EVERY OTHER ONE BURNS",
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
