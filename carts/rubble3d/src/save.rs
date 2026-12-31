//! What is kept: settings, how deep one has come, and the run at the start of
//! the layer it is in.

use crate::arms::*;
use crate::player::Hero;

const MARK: &[u8; 4] = b"RB32";

#[derive(Clone, Debug, PartialEq)]
pub struct Kept {
    /// How fast the head turns.
    pub speed: f32,
    pub upside: bool,
    pub music: bool,
    pub first: bool,
    /// The deepest layer, and how often the Hollow King fell.
    pub best: u32,
    pub wins: u32,
    /// Who was last chosen.
    pub class: u32,
    pub run: Option<(u32, u32, Hero)>,
}

impl Default for Kept {
    fn default() -> Kept {
        Kept { speed: 1.0, upside: false, music: true, first: false, best: 0, wins: 0, class: 0, run: None }
    }
}

impl Kept {
    pub fn write(&self) -> Vec<u8> {
        let mut out = MARK.to_vec();
        let mut n = |v: u32| out.extend(v.to_le_bytes());
        n(self.speed.to_bits());
        n(self.upside as u32 | (self.music as u32) << 1 | (self.first as u32) << 2);
        n(self.best);
        n(self.wins);
        n(self.class);
        n(self.run.is_some() as u32);
        if let Some((seed, depth, h)) = &self.run {
            n(*seed);
            n(*depth);
            n(h.class as u32);
            n(h.hp.to_bits());
            n(h.level);
            n(h.xp.to_bits());
            n(h.owed);
            n(h.bombs);
            n(h.element as u32);
            n(h.kills);
            n(h.time);
            for b in h.boons {
                n(b as u32);
            }
        }
        out
    }

    pub fn read(b: &[u8]) -> Option<Kept> {
        let mut words = b.strip_prefix(MARK)?.chunks_exact(4).map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        let mut n = || words.next();
        let real = |v: u32| Some(f32::from_bits(v)).filter(|v| v.is_finite());
        let mut k = Kept { speed: real(n()?).unwrap_or(1.0).clamp(0.2, 3.0), ..Kept::default() };
        let flags = n()?;
        (k.upside, k.music, k.first) = (flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
        (k.best, k.wins) = (n()?, n()?);
        k.class = n()?.min(5);
        if n()? == 1 {
            // A run that makes no sense is no run, and the rest still counts.
            k.run = (|| {
                let (seed, depth) = (n()?, n()?);
                let mut h = Hero::new(*CLASSES.get(n()? as usize)?);
                h.hp = real(n()?)?;
                h.level = n()?.clamp(1, 99);
                h.xp = real(n()?)?;
                (h.owed, h.bombs) = (n()?.min(99), n()?.min(99));
                h.element = *ELEMENTS.get(n()? as usize)?;
                (h.kills, h.time) = (n()?, n()?);
                for b in &mut h.boons {
                    *b = n()?.min(9) as u8;
                }
                h.hp = h.hp.clamp(1.0, h.most());
                (1..1000).contains(&depth).then_some((seed, depth, h))
            })();
        }
        Some(k)
    }
}
