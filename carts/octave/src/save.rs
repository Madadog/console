//! What is kept: who the player is, and at the top of which floor.

use crate::hero::*;
use crate::items::*;

const MARK: &[u8; 4] = b"OCT1";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Settings {
    pub speed: f32,
    pub upside: bool,
    pub music: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings { speed: 1.0, upside: false, music: true }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    pub settings: Settings,
    /// How many times the dungeon was finished.
    pub wins: u32,
    pub run: Option<(u64, usize, usize, Hero)>,
}

impl Default for Kept {
    fn default() -> Kept {
        Kept { settings: Settings::default(), wins: 0, run: None }
    }
}

struct Out(Vec<u8>);

impl Out {
    fn n(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }
    fn f(&mut self, v: f32) {
        self.n(v.to_bits());
    }
}

struct In<'a>(&'a [u8]);

impl In<'_> {
    fn n(&mut self) -> Option<u32> {
        let (a, b) = self.0.split_first_chunk::<4>()?;
        self.0 = b;
        Some(u32::from_le_bytes(*a))
    }
    fn f(&mut self) -> Option<f32> {
        self.n().map(f32::from_bits).filter(|v| v.is_finite())
    }
    /// A number below `most`.
    fn under(&mut self, most: usize) -> Option<usize> {
        self.n().map(|v| v as usize).filter(|&v| v < most)
    }
}

impl Kept {
    pub fn write(&self) -> Vec<u8> {
        let mut o = Out(MARK.to_vec());
        o.f(self.settings.speed);
        o.n(self.settings.upside as u32 | (self.settings.music as u32) << 1);
        o.n(self.wins);
        let Some((seed, floor, song, h)) = &self.run else {
            o.n(0);
            return o.0;
        };
        o.n(1);
        o.n(*seed as u32);
        o.n((*seed >> 32) as u32);
        o.n(*floor as u32);
        o.n(*song as u32);
        o.n(h.calling as u32);
        for v in [h.hp, h.breath, h.might, h.grace, h.wit] {
            o.f(v);
        }
        for v in [h.level, h.xp, h.coins, h.flasks, h.songs as u32, h.kills, h.crushed, h.deaths, h.broken, h.ticks] {
            o.n(v);
        }
        h.boons.iter().for_each(|&b| o.n(b as u32));
        for g in &h.gear {
            let Some(i) = g else {
                o.n(0);
                continue;
            };
            o.n(1 + i.kind as u32);
            o.n(i.rank as u32);
            o.n(i.level as u32);
            o.n(i.gifts.len() as u32);
            for (g, v) in &i.gifts {
                o.n(*g as u32);
                o.f(*v);
            }
        }
        o.0
    }

    pub fn read(b: &[u8]) -> Option<Kept> {
        let mut i = In(b.strip_prefix(MARK)?);
        let speed = i.f()?.clamp(0.1, 5.0);
        let bits = i.n()?;
        let settings = Settings { speed, upside: bits & 1 != 0, music: bits & 2 != 0 };
        let wins = i.n()?;
        let run = if i.n()? == 1 { Some(Kept::run(&mut i)?) } else { None };
        Some(Kept { settings, wins, run })
    }

    fn run(i: &mut In) -> Option<(u64, usize, usize, Hero)> {
        let seed = i.n()? as u64 | (i.n()? as u64) << 32;
        let floor = i.under(crate::themes::FLOORS)?;
        let song = i.under(SONGS.len())?;
        let mut h = Hero::new(CALLINGS[i.under(CALLINGS.len())?]);
        for v in [&mut h.hp, &mut h.breath, &mut h.might, &mut h.grace, &mut h.wit] {
            *v = i.f()?;
        }
        for v in [&mut h.level, &mut h.xp, &mut h.coins, &mut h.flasks] {
            *v = i.n()?;
        }
        h.songs = i.under(SONGS.len() + 1)?.max(2);
        for v in [&mut h.kills, &mut h.crushed, &mut h.deaths, &mut h.broken, &mut h.ticks] {
            *v = i.n()?;
        }
        h.level = h.level.clamp(1, 999);
        for b in &mut h.boons {
            *b = i.under(256)? as u8;
        }
        for g in &mut h.gear {
            let k = i.under(KINDS.len() + 1)?;
            *g = if k == 0 { None } else {
                let (kind, rank, level) = (KINDS[k - 1], i.under(4)? as u8, i.under(256)? as u8);
                let n = i.under(16)?;
                let gifts = (0..n).map(|_| Some((GIFTS[i.under(GIFTS.len())?], i.f()?))).collect::<Option<Vec<_>>>()?;
                Some(Item { kind, rank, level, gifts })
            };
        }
        Some((seed, floor, song.min(h.songs - 1), h))
    }
}
