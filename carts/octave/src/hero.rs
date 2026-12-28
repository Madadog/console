//! Whoever goes down there: numbers, songs, and what a level brings.

use crate::items::*;
use crate::maths::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Song {
    Shove,
    Grip,
    Ember,
    Frost,
    Mend,
    Rampart,
    Downfall,
    Octave,
}

pub const SONGS: [Song; 8] = [Song::Shove, Song::Grip, Song::Ember, Song::Frost, Song::Mend, Song::Rampart, Song::Downfall, Song::Octave];

impl Song {
    pub fn name(self) -> &'static str {
        ["SHOVE", "GRIP", "EMBER", "FROST", "MEND", "RAMPART", "DOWNFALL", "OCTAVE"][self as usize]
    }
    pub fn says(self) -> &'static str {
        [
            "THROWS BACK WHATEVER IS IN FRONT OF YOU",
            "TEARS OUT A PIECE OF WALL, OR TAKES HOLD OF A LOOSE ONE. SING AGAIN TO THROW IT",
            "A BALL OF FIRE THAT GOES OFF",
            "CHILLS, TURNS WATER TO ICE AND LAVA TO STONE",
            "HEALS YOU OVER A FEW BREATHS",
            "RAISES A WALL WHERE YOU LOOK",
            "BRINGS THE ROOF DOWN WHERE YOU LOOK",
            "ALL EIGHT NOTES AT ONCE",
        ][self as usize]
    }
    pub fn cost(self) -> f32 {
        [9.0, 10.0, 15.0, 13.0, 26.0, 18.0, 24.0, 60.0][self as usize]
    }
    /// Ticks until the next song.
    pub fn rest(self) -> u32 {
        [32, 14, 30, 24, 60, 40, 60, 120][self as usize]
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Calling {
    Warden,
    Delver,
    Hunter,
    Singer,
}

pub const CALLINGS: [Calling; 4] = [Calling::Warden, Calling::Delver, Calling::Hunter, Calling::Singer];

impl Calling {
    pub fn name(self) -> &'static str {
        ["WARDEN", "DELVER", "HUNTER", "SINGER"][self as usize]
    }
    pub fn says(self) -> &'static str {
        [
            "SWORD AND MAIL. HARD TO KILL",
            "A MAUL THAT GOES THROUGH WALLS, AND WHAT IS BEHIND THEM",
            "A BOW, QUICK FEET AND A KEEN EYE",
            "A TUNING FORK, AND BREATH FOR MANY SONGS",
        ][self as usize]
    }
}

/// What a new level offers: three of these to choose from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boon {
    Might,
    Grace,
    Wit,
    Skin,
    Lungs,
    Breaker,
    Crusher,
    Thirst,
    Feet,
    Throat,
    Eye,
    Flask,
}

pub const BOONS: [Boon; 12] = {
    use Boon::*;
    [Might, Grace, Wit, Skin, Lungs, Breaker, Crusher, Thirst, Feet, Throat, Eye, Flask]
};

impl Boon {
    pub fn name(self) -> &'static str {
        ["MIGHT", "GRACE", "WIT", "THICK SKIN", "DEEP LUNGS", "STONEBREAKER", "WEIGHT", "THIRST", "LIGHT FEET", "TRUE PITCH", "KEEN EYE", "DEEP FLASKS"][self as usize]
    }
    pub fn says(self) -> &'static str {
        [
            "+3 MIGHT: BLOWS, LIFE",
            "+3 GRACE: SPEED, SHOTS, LUCK",
            "+3 WIT: SONGS, BREATH",
            "-6% DAMAGE TAKEN",
            "BREATH COMES BACK 30% QUICKER",
            "YOU BREAK 30% MORE",
            "WHAT FALLS AND FLIES HITS 35% HARDER",
            "3% OF DAMAGE HEALS",
            "DODGE 25% SOONER, JUMP HIGHER",
            "SONGS DO 20% MORE",
            "+8% TO HIT TWICE AS HARD",
            "FLASKS HEAL HALF AS MUCH AGAIN",
        ][self as usize]
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hero {
    pub calling: Calling,
    pub hp: f32,
    pub breath: f32,
    pub level: u32,
    pub xp: u32,
    pub might: f32,
    pub grace: f32,
    pub wit: f32,
    pub boons: [u8; BOONS.len()],
    pub gear: [Option<Item>; 3],
    pub coins: u32,
    pub flasks: u32,
    /// How many of the eight songs are known.
    pub songs: usize,
    pub kills: u32,
    pub crushed: u32,
    pub deaths: u32,
    pub broken: u32,
    pub ticks: u32,
}

pub const MOST_FLASKS: u32 = 6;

impl Hero {
    pub fn new(calling: Calling) -> Hero {
        let ([might, grace, wit], kind) = match calling {
            Calling::Warden => ([8.0, 4.0, 3.0], Kind::Sword),
            Calling::Delver => ([9.0, 3.0, 3.0], Kind::Maul),
            Calling::Hunter => ([4.0, 8.0, 4.0], Kind::Bow),
            Calling::Singer => ([3.0, 4.0, 9.0], Kind::Fork),
        };
        let mut h = Hero {
            calling,
            hp: 1.0,
            breath: 1.0,
            level: 1,
            xp: 0,
            might,
            grace,
            wit,
            boons: [0; BOONS.len()],
            gear: [Some(Item::plain(kind)), (calling == Calling::Warden).then(|| Item::plain(Kind::Armour)), None],
            coins: 0,
            flasks: 2,
            songs: 2,
            kills: 0,
            crushed: 0,
            deaths: 0,
            broken: 0,
            ticks: 0,
        };
        h.rest();
        h
    }

    pub fn rest(&mut self) {
        self.hp = self.most_hp();
        self.breath = self.most_breath();
    }

    pub fn gift(&self, g: Gift) -> f32 {
        self.gear.iter().flatten().map(|i| i.has(g)).sum()
    }
    pub fn boon(&self, b: Boon) -> f32 {
        self.boons[b as usize] as f32
    }
    pub fn full_might(&self) -> f32 {
        self.might + self.gift(Gift::Might)
    }
    pub fn full_grace(&self) -> f32 {
        self.grace + self.gift(Gift::Grace)
    }
    pub fn full_wit(&self) -> f32 {
        self.wit + self.gift(Gift::Wit)
    }
    pub fn most_hp(&self) -> f32 {
        58.0 + 5.0 * self.full_might() + 7.0 * self.level as f32 + self.gift(Gift::Life)
    }
    pub fn most_breath(&self) -> f32 {
        36.0 + 4.0 * self.full_wit() + 2.0 * self.level as f32 + self.gift(Gift::Breath)
    }
    /// Per tick.
    pub fn breathing(&self) -> f32 {
        (4.0 + 0.32 * self.full_wit()) * (1.0 + 0.3 * self.boon(Boon::Lungs)) / 60.0
    }
    /// Steps per second, and how much higher than usual a jump is.
    pub fn speed(&self) -> f32 {
        21.0 + 0.22 * self.full_grace().min(40.0)
    }
    pub fn weapon(&self) -> Kind {
        self.gear[0].as_ref().map_or(Kind::Sword, |w| w.kind)
    }
    pub fn blow(&self) -> f32 {
        let w = self.gear[0].as_ref().map_or(6.0, |w| w.power());
        let by = match self.weapon() {
            Kind::Bow => self.full_grace(),
            Kind::Fork => self.full_wit(),
            Kind::Pick => (self.full_might() + self.full_grace()) * 0.5,
            _ => self.full_might(),
        };
        w * (1.0 + 0.055 * by)
    }
    pub fn pace(&self) -> f32 {
        make(self.weapon()).pace / (1.0 + self.gift(Gift::Swift) / 100.0 + 0.008 * self.full_grace())
    }
    pub fn bite(&self) -> f32 {
        1.0 + 0.3 * self.boon(Boon::Breaker) + self.gift(Gift::Breaking) / 100.0 + 0.006 * self.full_might()
    }
    pub fn song_power(&self) -> f32 {
        (1.0 + 0.06 * self.full_wit() + 0.09 * self.level as f32) * (1.0 + 0.2 * self.boon(Boon::Throat))
    }
    pub fn crush(&self) -> f32 {
        1.0 + 0.35 * self.boon(Boon::Crusher) + self.gift(Gift::Crushing) / 100.0 + 0.05 * self.level as f32
    }
    pub fn luck(&self) -> f32 {
        (0.04 + 0.006 * self.full_grace() + 0.08 * self.boon(Boon::Eye) + self.gift(Gift::Keen) / 100.0).min(0.75)
    }
    pub fn leech(&self) -> f32 {
        (0.03 * self.boon(Boon::Thirst) + self.gift(Gift::Leech) / 100.0).min(0.2)
    }
    /// The share of damage that gets through.
    pub fn through(&self) -> f32 {
        let mail = self.gear[1].as_ref().map_or(0.0, |a| a.power()) / 100.0;
        let skin = 0.94f32.powf(self.boon(Boon::Skin));
        ((1.0 - mail) * skin * (1.0 - self.gift(Gift::Guard) / 100.0)).max(0.25)
    }
    pub fn flask(&self) -> f32 {
        self.most_hp() * 0.42 * (1.0 + 0.5 * self.boon(Boon::Flask))
    }
    pub fn next_level(&self) -> u32 {
        let l = self.level as f32;
        (26.0 * l.powf(1.45) + 14.0) as u32
    }

    pub fn offer(&self, r: &mut Rng) -> [Boon; 3] {
        // One of the three plain ones, and two of the others.
        let a = BOONS[r.int(0, 3) as usize];
        let b = BOONS[r.int(3, 12) as usize];
        loop {
            let c = BOONS[r.int(0, 12) as usize];
            if c != a && c != b {
                return [a, b, c];
            }
        }
    }

    pub fn take(&mut self, b: Boon) {
        let (hp, br) = (self.most_hp(), self.most_breath());
        match b {
            Boon::Might => self.might += 3.0,
            Boon::Grace => self.grace += 3.0,
            Boon::Wit => self.wit += 3.0,
            b => self.boons[b as usize] += 1,
        }
        self.hp += self.most_hp() - hp;
        self.breath += self.most_breath() - br;
    }

    /// Puts it on, and returns what was there.
    pub fn wear(&mut self, i: Item) -> Option<Item> {
        let old = self.gear[i.kind.slot()].replace(i);
        self.hp = self.hp.min(self.most_hp());
        self.breath = self.breath.min(self.most_breath());
        old
    }
}
