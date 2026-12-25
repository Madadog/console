//! The time of day and the weather of the open country. Both follow from the
//! run's ticks, the seed and the place alone, so there is nothing to keep, and
//! whoever wants to know can ask.

use crate::atlas::*;
use crate::gen::*;
use crate::ops::bumps;

/// Ticks in a day, and the hour at which a run begins.
pub const DAY: u32 = 9 * 60 * 60;
const MORNING: f32 = 8.0;
/// When the sun comes up, and when it is gone.
pub const DAWN: f32 = 5.5;
pub const DUSK: f32 = 20.5;

/// How long a spell of weather lasts, and how long one takes to come or go.
const LASTS: u32 = 75 * 60;
const TURNS: u32 = 12 * 60;
/// How far either side of the line between two lands is neither quite the one
/// nor the other, in cells.
const VERGE: f32 = 300.0;

/// The hour of the day, from 0 to 24.
pub fn hour(ticks: u32) -> f32 {
    (MORNING + (ticks % DAY) as f32 * 24.0 / DAY as f32) % 24.0
}

/// The first tick at which it is this late.
pub fn tick_at(hour: f32) -> u32 {
    ((hour - MORNING).rem_euclid(24.0) * DAY as f32 / 24.0) as u32
}

/// How many nights have gone by.
pub fn nights(ticks: u32) -> u32 {
    (ticks + DAY - tick_at(12.0)) / DAY
}

pub fn is_night(ticks: u32) -> bool {
    !(DAWN..DUSK).contains(&hour(ticks))
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Spell {
    Clear,
    Cloudy,
    Rain,
    /// Rain, wind and lightning.
    Storm,
    Snow,
    Fog,
    /// Pollen in the air by day, and fireflies at night.
    Motes,
    Heat,
    /// A sandstorm.
    Sand,
    /// Ash that falls, and embers.
    Ash,
}

pub const SPELLS: [Spell; 10] =
    [Spell::Clear, Spell::Cloudy, Spell::Rain, Spell::Storm, Spell::Snow, Spell::Fog, Spell::Motes, Spell::Heat, Spell::Sand, Spell::Ash];

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Weather {
    pub kind: Spell,
    /// How much of it there is, from 0 to 1. It is 0 whenever one kind gives
    /// way to another.
    pub strength: f32,
    /// From -1, a gale to the left, to 1, one to the right.
    pub wind: f32,
}

impl Weather {
    /// How hard it rains, from 0 to 1.
    pub fn rain(&self) -> f32 {
        if matches!(self.kind, Spell::Rain | Spell::Storm) { self.strength } else { 0.0 }
    }

    /// How much of the sky is behind clouds, from 0 to 1.
    pub fn cover(&self) -> f32 {
        self.strength * match self.kind {
            Spell::Clear | Spell::Heat => 0.0,
            Spell::Motes => 0.1,
            Spell::Cloudy | Spell::Fog | Spell::Snow | Spell::Sand | Spell::Ash => 0.8,
            Spell::Rain | Spell::Storm => 1.0,
        }
    }

    /// How much light it takes away.
    fn shade(&self) -> f32 {
        self.strength * match self.kind {
            Spell::Clear | Spell::Heat | Spell::Motes => 0.0,
            Spell::Fog | Spell::Snow => 0.1,
            Spell::Cloudy => 0.16,
            Spell::Rain | Spell::Sand | Spell::Ash => 0.28,
            Spell::Storm => 0.42,
        }
    }

    /// How hard it blows, on top of a breeze.
    fn blow(&self) -> f32 {
        self.strength * match self.kind {
            Spell::Sand => 1.0,
            Spell::Storm => 0.8,
            Spell::Snow => 0.45,
            Spell::Rain | Spell::Ash => 0.3,
            _ => 0.05,
        }
    }
}

/// What the weather of a land is like: how often each kind comes, in shares of
/// 100, and how strong it gets, at least and at most.
fn habits(l: Land) -> &'static [(Spell, u32, f32, f32)] {
    use Spell::*;
    match l {
        Land::Peaks => &[(Snow, 55, 0.35, 1.0), (Clear, 25, 0.0, 0.0), (Cloudy, 20, 0.4, 1.0)],
        Land::Barrows => &[(Fog, 45, 0.5, 1.0), (Cloudy, 25, 0.5, 1.0), (Rain, 15, 0.2, 0.5), (Clear, 15, 0.0, 0.0)],
        Land::Wood => &[(Motes, 40, 0.5, 1.0), (Rain, 30, 0.2, 0.5), (Fog, 15, 0.3, 0.6), (Clear, 15, 0.0, 0.0)],
        Land::Vale => &[(Clear, 45, 0.0, 0.0), (Rain, 30, 0.3, 0.8), (Cloudy, 25, 0.4, 0.9)],
        Land::Mire => &[(Rain, 30, 0.4, 1.0), (Storm, 30, 0.7, 1.0), (Fog, 30, 0.5, 1.0), (Cloudy, 10, 0.6, 1.0)],
        Land::Dunes => &[(Heat, 45, 0.5, 1.0), (Sand, 35, 0.5, 1.0), (Clear, 20, 0.0, 0.0)],
        Land::Cinders => &[(Ash, 75, 0.4, 1.0), (Cloudy, 25, 0.5, 1.0)],
    }
}

/// The weather in the middle of a land's `n`th spell: its kind, and how strong
/// that gets.
fn spell(seed: u32, land: i32, n: u32) -> (Spell, f32) {
    // A run begins on a fine day.
    if land == HOME && n < 2 {
        return (Spell::Clear, 0.0);
    }
    let r = hash(land, n as i32, seed ^ 0x3E17) >> 4;
    let all = habits(ALL_LANDS[land as usize]);
    let mut left = r % 100;
    for &(kind, share, least, most) in all {
        if left < share {
            return (kind, least + (most - least) * (r / 100 % 1000) as f32 / 999.0);
        }
        left -= share;
    }
    (all[0].0, all[0].2)
}

fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The weather in the midst of a land.
pub fn weather(seed: u32, land: i32, ticks: u32) -> Weather {
    // Not everywhere at once.
    let t = ticks + (hash(land, 1, seed ^ 0x5B) >> 4) % LASTS;
    let (n, at) = (t / LASTS, t % LASTS);
    let (kind, peak) = spell(seed, land, n);
    let side = |n: u32| {
        let (k, p) = spell(seed, land, n);
        if k == kind { (p + peak) / 2.0 } else { 0.0 }
    };
    let (next, turn) = if at < LASTS / 2 { (n.max(1) - 1, at) } else { (n + 1, LASTS - at) };
    let edge = if turn < TURNS { side(next) } else { peak };
    let strength = edge + (peak - edge) * smooth(turn as f32 / TURNS as f32);
    let mut w = Weather { kind, strength, wind: 0.0 };
    // A breeze that turns by and by, and gusts in bad weather, which always
    // comes from the same side.
    let sways = |step: i32, salt: u32| bumps(t as i32, step, seed ^ salt ^ land as u32) * 2.0 - 1.0;
    let way = if hash(land, kind as i32, seed ^ 0x99) & 8 == 0 { 1.0 } else { -1.0 };
    w.wind = (sways(1500, 0xB2) * 0.3 + w.blow() * (way * 0.75 + sways(170, 0x65) * 0.25)).clamp(-1.0, 1.0);
    w
}

/// The lands on either side of the nearest line between two, and how far over
/// from the one to the other a place is, from 0 to 1.
pub fn between(x: f32) -> (i32, i32, f32) {
    let wide = (WIDE * ROOM_W) as f32;
    let line = (x / wide).round();
    let t = smooth((x - line * wide) / (2.0 * VERGE) + 0.5);
    let land = |n: i32| n.clamp(0, LANDS - 1);
    (land(line as i32 - 1), land(line as i32), t)
}

/// The weather at a column of the world. It dies down on the way from one land
/// into the next.
pub fn over(seed: u32, x: f32, ticks: u32) -> Weather {
    let (a, b, t) = between(x);
    if t <= 0.0 || a == b {
        return weather(seed, a, ticks);
    }
    let (v, w) = (weather(seed, a, ticks), weather(seed, b, ticks));
    let (main, k) = if t < 0.5 { (v, 1.0 - 2.0 * t) } else { (w, 2.0 * t - 1.0) };
    Weather { strength: main.strength * k, wind: v.wind + (w.wind - v.wind) * t, ..main }
}

/// What goes by the clock: values at some hours, from 0 to 24. In between, it
/// is something in between.
pub fn by_hour<const C: usize>(keys: &[(f32, [f32; C])], hour: f32) -> [f32; C] {
    let i = keys.iter().position(|k| k.0 > hour).unwrap_or(keys.len() - 1).max(1);
    let ((h0, a), (h1, b)) = (keys[i - 1], keys[i]);
    let t = ((hour - h0) / (h1 - h0)).clamp(0.0, 1.0);
    std::array::from_fn(|c| a[c] + (b[c] - a[c]) * t)
}

/// The light that falls from a clear sky.
const LIGHT: [(f32, [f32; 3]); 10] = [
    (0.0, [0.21, 0.28, 0.48]),
    (4.6, [0.21, 0.28, 0.48]),
    (5.8, [0.55, 0.45, 0.52]),
    (7.2, [0.95, 0.83, 0.72]),
    (9.0, [1.0, 1.0, 0.98]),
    (16.5, [1.0, 1.0, 0.96]),
    (18.6, [1.0, 0.78, 0.56]),
    (20.0, [0.58, 0.4, 0.46]),
    (21.2, [0.21, 0.28, 0.48]),
    (24.0, [0.21, 0.28, 0.48]),
];

/// The light under the open sky, as the light map has it.
pub fn daylight(ticks: u32, w: &Weather) -> [f32; 3] {
    let tint = match w.kind {
        Spell::Sand => [1.0, 0.86, 0.62],
        Spell::Ash => [1.0, 0.82, 0.76],
        Spell::Rain | Spell::Storm => [0.9, 0.97, 1.0],
        _ => [1.0; 3],
    };
    let l = by_hour(&LIGHT, hour(ticks));
    std::array::from_fn(|c| l[c] * (1.0 - w.shade()) * (1.0 + (tint[c] - 1.0) * w.strength))
}
