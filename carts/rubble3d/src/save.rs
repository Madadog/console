//! What is kept: settings, how deep one has come, and the run as it was not long
//! ago.

use crate::arms::*;
use crate::player::Hero;
use crate::realm::{Came, Chart};

const MARK: &[u8; 4] = b"RB35";
/// Before the village had anything to say.
const QUIET: &[u8; 4] = b"RB34";
/// Before there was anything above ground.
const BURIED: &[u8; 4] = b"RB33";
/// Before there were relics.
const PLAIN: &[u8; 4] = b"RB32";
/// Before there were mods and tools: six classes, twenty boons, and bombs.
const OLD: &[u8; 4] = b"RB31";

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
    /// The place it is in, as it was left: see `keep.rs`.
    pub place: Option<Vec<u8>>,
}

impl Default for Kept {
    fn default() -> Kept {
        Kept { speed: 1.0, upside: false, music: true, first: false, best: 0, wins: 0, class: 0, run: None, place: None }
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
            n(h.gold);
            n(h.curses);
            n(h.dues.to_bits());
            n(h.element as u32);
            n(h.kills);
            n(h.time);
            n(h.relics);
            h.boons.iter().chain(&h.mods).for_each(|&b| n(b as u32));
            n(h.tools.len() as u32);
            for &(t, k) in &h.tools {
                n(t as u32);
                n(k);
            }
            let (way, z) = match h.realm.came {
                Came::Down => (0, 0),
                Came::Stone => (1, 0),
                Came::West(z) => (2, z),
                Came::East(z) => (3, z),
            };
            n(way);
            n(z);
            n(h.realm.charts.len() as u32);
            for c in &h.realm.charts {
                n(c.land as u32 | (c.lit as u32) << 8 | (c.open as u32) << 9 | (c.drunk as u32) << 10 | (c.draught as u32) << 11);
                n(c.depth);
                n(c.chests);
                n(c.stalls);
                n(c.loot as u32);
                n((c.loot >> 32) as u32);
                c.gone.iter().for_each(|&g| n(g));
            }
            h.town.pack().into_iter().for_each(&mut n);
            if let Some(p) = self.place.as_ref().filter(|p| p.len() + out.len() <= 64 * 1024) {
                out.extend(p);
            }
        }
        out
    }

    pub fn read(b: &[u8]) -> Option<Kept> {
        let old = b.starts_with(OLD);
        let plain = b.starts_with(PLAIN);
        let buried = old || plain || b.starts_with(BURIED);
        let quiet = buried || b.starts_with(QUIET);
        let mut words = b.get(4..).filter(|_| quiet || b.starts_with(MARK))?.chunks_exact(4);
        let mut n = || words.next().map(|c| u32::from_le_bytes([c[0], c[1], c[2], c[3]]));
        let real = |v: u32| Some(f32::from_bits(v)).filter(|v| v.is_finite());
        let mut k = Kept { speed: real(n()?).unwrap_or(1.0).clamp(0.2, 3.0), ..Kept::default() };
        let flags = n()?;
        (k.upside, k.music, k.first) = (flags & 1 != 0, flags & 2 != 0, flags & 4 != 0);
        (k.best, k.wins) = (n()?, n()?);
        k.class = n()?.min(8);
        // The classes there were, by their numbers now.
        const WAS: [u32; 6] = [0, 1, 2, 4, 5, 6];
        if old {
            k.class = WAS[k.class.min(5) as usize];
        }
        if n()? == 1 {
            // A run that makes no sense is no run, and the rest still counts.
            k.run = (|| {
                let (seed, depth) = (n()?, n()?);
                let mut h = Hero::new(*CLASSES.get(if old { *WAS.get(n()? as usize)? } else { n()? } as usize)?);
                h.hp = real(n()?)?;
                h.level = n()?.clamp(1, 99);
                h.xp = real(n()?)?;
                h.owed = n()?.min(99);
                if old {
                    h.tools = vec![(Tool::Bomb, n()?.clamp(1, 99))];
                } else {
                    (h.gold, h.curses) = (n()?.min(1 << 24), n()?.min(99));
                    h.dues = real(n()?)?.clamp(0.0, 500.0);
                }
                h.element = *ELEMENTS.get(n()? as usize)?;
                (h.kills, h.time) = (n()?, n()?);
                if !old && !plain {
                    h.relics = n()? & ((1 << crate::relics::RELICS.len()) - 1);
                }
                if old {
                    use Boon::*;
                    for b in [Vigor, Edge, Swift, Leech, Breaker, Feather, Focus, Ward, Eye, Thorns, Armour, SecondWind, Crusher, FireHeart, Streak, Sapper] {
                        h.boons[b as usize] = n()?.min(b.rank().1 as u32) as u8;
                    }
                    for m in [Mod::Flaming, Mod::Frost, Mod::Blasting] {
                        h.mods[m as usize] = n()?.min(MOD_MAX as u32) as u8;
                    }
                    h.boons[Regrowth as usize] = n()?.min(Regrowth.rank().1 as u32) as u8;
                } else {
                    for (k, b) in h.boons.iter_mut().enumerate() {
                        *b = n()?.min(BOONS[k].rank().1 as u32) as u8;
                    }
                    for m in &mut h.mods {
                        *m = n()?.min(MOD_MAX as u32) as u8;
                    }
                    h.tools.clear();
                    for _ in 0..n()?.min(TOOLS.len() as u32) {
                        h.tools.push((*TOOLS.get(n()? as usize)?, n()?.clamp(1, 99)));
                    }
                }
                if !buried {
                    let (way, z) = (n()?, n()?.min(crate::cells::NZ as u32));
                    h.realm.came = [Came::Down, Came::Stone, Came::West(z), Came::East(z)][way.min(3) as usize];
                    for _ in 0..n()?.min(700) {
                        let (at, depth) = (n()?, n()?);
                        let mut c = Chart { land: (at & 7).min(6) as u8, depth, lit: at >> 8 & 1 != 0, open: at >> 9 & 1 != 0, drunk: at >> 10 & 1 != 0, draught: at >> 11 & 1 != 0, chests: n()?, stalls: n()?, ..Chart::default() };
                        c.loot = n()? as u64 | (n()? as u64) << 32;
                        for g in &mut c.gone {
                            *g = n()?;
                        }
                        h.realm.note(c);
                    }
                }
                if !quiet {
                    h.town = crate::town::Town::unpack(&mut n)?;
                }
                h.hp = h.hp.clamp(1.0, h.most());
                (0..1000).contains(&depth).then_some((seed, depth, h))
            })();
            // What is left is about the place.
            let left = words.len() * 4 + words.remainder().len();
            k.place = Some(b[b.len() - left..].to_vec()).filter(|p| !p.is_empty() && k.run.is_some());
        }
        Some(k)
    }
}
