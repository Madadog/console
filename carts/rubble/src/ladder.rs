//! What boons and mods come to at each level, in numbers: what the game reckons
//! with, and the same as it is told on cards.

use crate::arms::*;
use crate::relics::Relic;

/// What `n` of a mod do. Everything here is used by the game itself, so that
/// what the cards say stays true.
pub mod fitted {
    use super::Mod;

    pub const LONG: f32 = 0.18;
    /// Damage, and how much slower blows are.
    pub const HEAVY: (f32, f32) = (0.24, 0.09);
    pub const QUICK: f32 = 0.14;
    /// When there is no health left at all.
    pub const BERSERK: f32 = 0.4;
    pub const KEEN: f32 = 0.1;
    /// How much sooner the poisoned are finished off, and how much later bosses.
    pub const REAPER: (f32, f32) = (1.6, 0.5);

    /// Ticks a blow makes its effect last, for a weapon of the usual dose.
    pub fn lasts(m: Mod, n: i32) -> f32 {
        let (base, more) = match m {
            Mod::Flaming => (60.0, 50.0),
            Mod::Frost => (45.0, 35.0),
            Mod::Venom => (80.0, 70.0),
            Mod::Serrated => (70.0, 50.0),
            Mod::Storm => (60.0, 30.0),
            _ => return 0.0,
        };
        base + more * n as f32
    }

    /// What the damage of what lingers is multiplied by.
    pub fn festers(n: i32) -> f32 {
        1.0 + 0.7 * (n - 1).max(0) as f32
    }

    /// How many foes a spark jumps on to, and what part of a blow it does.
    pub fn spark(n: i32) -> (i32, f32) {
        (n + 1, 0.25 + 0.1 * n as f32)
    }

    /// How far a third blow goes off, and what part of a blow it does.
    pub fn blasting(n: i32) -> (f32, f32) {
        (15.0 + 5.0 * n as f32, 0.5 + 0.25 * n as f32)
    }

    /// The same for the shards of the killed.
    pub fn shatter(n: i32) -> (f32, f32) {
        (24.0 + 8.0 * n as f32, 0.45 + 0.25 * n as f32)
    }

    /// What is left of a shot that went through someone.
    pub fn through(n: i32) -> f32 {
        0.45 + 0.1 * n as f32
    }

    /// How much further a mason throws.
    pub fn hurl(n: i32) -> f32 {
        1.0 + 0.1 * n as f32
    }

    /// What a good blow at the frozen is multiplied by.
    pub fn thaw(n: i32) -> f32 {
        2.0 + 0.5 * n as f32
    }

    pub fn echo(n: i32) -> f32 {
        0.2 + 0.15 * n as f32
    }

    /// How far a magnet pulls, and what it adds to the damage of rubble.
    pub fn magnet(n: i32) -> (i32, f32) {
        (22 + 12 * n, 0.25 * n as f32)
    }

    pub fn caustic(n: i32) -> f32 {
        0.12 * n as f32
    }

    /// The part of health under which foes are finished off.
    pub fn reaper(n: i32) -> f32 {
        0.06 + 0.06 * n as f32
    }

    /// The part of damage that heals, and the most of it for one blow.
    pub fn drinker(n: i32) -> (f32, f32) {
        (0.015 * n as f32, 2.0 + n as f32)
    }

    /// How far a hole goes, and how hard a thing it goes through.
    pub fn delving(n: i32) -> (f32, u8) {
        (2.5 + 1.8 * n as f32, if n > 2 { 4 } else { 3 })
    }

    /// Chances in 100 that coins come out.
    pub fn gilded(n: i32, dose: f32) -> u32 {
        (22.0 * n as f32 * dose) as u32
    }
}

/// One thing that grows with the level, and what it is at each, from the first.
pub struct Rung {
    pub what: &'static str,
    pub at: Vec<String>,
}

impl Rung {
    /// All levels in a row, where only the first needs its plus.
    pub fn row(&self) -> impl Iterator<Item = &str> {
        self.at.iter().enumerate().map(|(k, s)| if k == 0 { s } else { s.trim_start_matches('+') })
    }

    /// How wide it is on the screen, in letters 4 wide.
    pub fn width(&self) -> i32 {
        self.what.len() as i32 * 4 + self.row().map(|s| STEP + s.len() as i32 * 4).sum::<i32>()
    }
}

/// A number without needless noughts.
fn short(x: f32) -> String {
    let s = format!("{x:.2}");
    s.trim_end_matches('0').trim_end_matches('.').to_string()
}

fn more(x: f32) -> String {
    format!("{:+.0}%", x * 100.0)
}

fn part(x: f32) -> String {
    format!("{:.0}%", x * 100.0)
}

fn times(x: f32) -> String {
    format!("X{}", short(x))
}

fn secs(ticks: f32) -> String {
    format!("{}S", short((ticks / 6.0).round() / 10.0))
}

/// The toughest thing that gives way to so much power.
fn toughest(power: u8) -> String {
    ["SAND", "CLAY", "WOOD", "STONE", "IRON"][power.min(4) as usize].to_string()
}

fn rungs<const N: usize>(top: i32, of: [(&'static str, &dyn Fn(i32) -> String); N]) -> Vec<Rung> {
    of.into_iter().map(|(what, f)| Rung { what, at: (1..=top).map(f).collect() }).collect()
}

impl Boon {
    /// What it comes to each time it is taken, all told.
    pub fn ladder(self, class: Class) -> Vec<Rung> {
        let top = self.rank().1;
        let add = |what, k: f32| rungs(top, [(what, &|n| more(k * n as f32))]);
        let mason = class == Class::Mason;
        match self {
            Boon::Vigor => rungs(top, [("HEALTH", &|n| format!("+{}", worth::VIGOR * n as f32))]),
            Boon::Edge => add("DAMAGE", worth::EDGE),
            Boon::Swift => add("SPEED", worth::SWIFT),
            Boon::Leech => rungs(top, [("HEALTH A KILL", &|n| short(worth::LEECH * n as f32))]),
            Boon::Breaker => {
                // A mason tears out harder stuff than others would.
                let power = |n: i32| (class.stats().power + n as u8).min(4) + mason as u8;
                rungs(top, [("BREAKS", &|n| toughest(power(n))), ("SHOVE", &|n| more(worth::BREAKER * n as f32))])
            }
            Boon::Feather => rungs(top, [("JUMPS", &|n| format!("+{n}"))]),
            Boon::Focus => rungs(top, [("WAIT", &|n| more(worth::FOCUS.powi(n) - 1.0))]),
            Boon::Ward => rungs(top, [("HURT", &|n| more(worth::WARD.powi(n) - 1.0))]),
            Boon::Eye => rungs(top, [("CHANCE", &|n| more(worth::EYE * n as f32)), ("CRITS", &|n| times(GROWTH.crit_by + worth::EYE_BY * n as f32))]),
            Boon::Thorns => rungs(top, [("OF A BLOW", &|n| part(worth::THORNS * n as f32))]),
            Boon::Armour => rungs(top, [("HURT", &|n| more(worth::ARMOUR.powi(n) - 1.0))]),
            Boon::SecondWind => rungs(top, [("BACK TO HEALTH", &|_| part(worth::WIND))]),
            Boon::Dash => rungs(top, [("DODGES IN A ROW", &|n| format!("{}", n + 1))]),
            Boon::Pockets => rungs(top, [("USES", &|n| format!("+{n}"))]),
            Boon::Gilt => rungs(top, [("COINS FOR 1%", &|n| short(worth::GILT.0 / n as f32)), ("AT MOST", &|n| more(worth::GILT.1 * n as f32))]),
            Boon::Crusher => {
                let mut all = add("RUBBLE", worth::CRUSHER);
                if mason {
                    all.extend(add("YOUR BLOCKS", worth::CRUSHER * worth::BLOCKS));
                }
                all
            }
            Boon::FireHeart => rungs(top, [("HEALTH A SECOND", &|_| short(worth::HEART))]),
            Boon::Streak => rungs(top, [
                ("A KILL", &|n| more(worth::STREAK.0 * n as f32)),
                ("AT MOST", &|n| more(worth::STREAK.0 * (worth::STREAK.1 * n) as f32)),
            ]),
            Boon::Ghost => rungs(top, [("SAFE FOR", &|n| secs((worth::SAFE + worth::GHOST * n) as f32))]),
            Boon::Giant => add("DAMAGE", worth::GIANT),
            Boon::Luck => rungs(top, [
                ("EPIC CARDS", &|n| format!("{}%", worth::EPIC + worth::LUCK.0 * n)),
                ("DROPS", &|n| format!("+{}%", worth::LUCK.1 * n)),
            ]),
            Boon::Blight => add("DAMAGE", worth::BLIGHT),
            Boon::Sapper => add("SIZE", worth::SAPPER),
            Boon::Opener => add("DAMAGE", worth::OPENER),
            Boon::Diver => add("DAMAGE", worth::DIVER),
            Boon::Scholar => add("EXPERIENCE", worth::SCHOLAR),
            Boon::Regrowth => rungs(top, [("HEALTH A MINUTE", &|n| short(worth::REGROWTH * 60.0 * n as f32))]),
            Boon::Riposte => add("DAMAGE", worth::RIPOSTE),
        }
    }
}

impl Mod {
    /// What it comes to at each level, on the weapon of a class.
    pub fn ladder(self, class: Class) -> Vec<Rung> {
        let top = MOD_MAX;
        let dose = class.stats().dose;
        // As the game has it: whole ticks.
        let lasts = |n| secs((fitted::lasts(self, n) * dose).floor());
        let festers = |n| times(fitted::festers(n));
        match self {
            Mod::Flaming => rungs(top, [("BURNS", &lasts), ("DAMAGE", &festers)]),
            Mod::Frost => rungs(top, [("CHILLS", &lasts)]),
            Mod::Venom => rungs(top, [("A BLOW", &lasts), ("DAMAGE", &festers)]),
            Mod::Serrated => rungs(top, [("A BLOW", &lasts), ("DAMAGE", &festers)]),
            Mod::Storm => rungs(top, [
                ("JUMPS", &|n| format!("{}", fitted::spark(n).0)),
                ("OF A BLOW", &|n| part(fitted::spark(n).1)),
            ]),
            Mod::Blasting => rungs(top, [
                ("SIZE", &|n| short(fitted::blasting(n).0)),
                ("OF A BLOW", &|n| part(fitted::blasting(n).1)),
            ]),
            Mod::Long => match class {
                Class::Bow | Class::Staff => rungs(top, [
                    ("SPEED", &|n| more(fitted::LONG * n as f32)),
                    ("PAST A FOE", &|n| part(fitted::through(n))),
                ]),
                Class::Mason => rungs(top, [("REACH", &|n| more(fitted::LONG * n as f32)), ("THROW", &|n| more(fitted::hurl(n) - 1.0))]),
                _ => rungs(top, [("REACH", &|n| more(fitted::LONG * n as f32))]),
            },
            Mod::Heavy => rungs(top, [
                ("DAMAGE", &|n| more(fitted::HEAVY.0 * n as f32)),
                ("SPEED", &|n| more(1.0 / (1.0 + fitted::HEAVY.1 * n as f32) - 1.0)),
                ("FROZEN", &|n| times(fitted::thaw(n))),
            ]),
            Mod::Quick => rungs(top, [("SPEED", &|n| more(fitted::QUICK * n as f32))]),
            Mod::Echo => rungs(top, [("OF A BLOW", &|n| part(fitted::echo(n)))]),
            Mod::Magnet => rungs(top, [
                ("PULLS FROM", &|n| format!("{}", fitted::magnet(n).0)),
                ("RUBBLE", &|n| more(fitted::magnet(n).1)),
            ]),
            Mod::Caustic => rungs(top, [("DAMAGE", &|n| more(fitted::caustic(n))), ("ACID", &festers)]),
            Mod::Shatter => rungs(top, [
                ("SIZE", &|n| short(fitted::shatter(n).0)),
                ("OF A BLOW", &|n| part(fitted::shatter(n).1)),
            ]),
            Mod::Berserk => rungs(top, [("AT MOST", &|n| more(fitted::BERSERK * n as f32))]),
            Mod::Reaper => rungs(top, [
                ("UNDER", &|n| part(fitted::reaper(n))),
                ("POISONED", &|n| part(fitted::reaper(n) * fitted::REAPER.0)),
                ("BOSSES", &|n| part(fitted::reaper(n) * fitted::REAPER.1)),
            ]),
            Mod::Drinker => rungs(top, [
                ("HEALS", &|n| format!("{}%", short(fitted::drinker(n).0 * 100.0))),
                ("AT MOST", &|n| short(fitted::drinker(n).1)),
            ]),
            Mod::Forked => {
                let what = match class {
                    Class::Bow | Class::Staff => "EXTRA SHOTS",
                    Class::Mason => "EXTRA CHIPS",
                    _ => "FLYING CUTS",
                };
                rungs(top, [(what, &|n| format!("{n}"))])
            }
            Mod::Keen => rungs(top, [("CHANCE", &|n| more(fitted::KEEN * n as f32))]),
            Mod::Delving => rungs(top, [
                ("WIDTH", &|n| short((fitted::delving(n).0 * 2.0).round())),
                ("THROUGH", &|n| toughest(fitted::delving(n).1)),
            ]),
            Mod::Gilded => rungs(top, [("CHANCE", &|n| format!("{}%", fitted::gilded(n, dose).min(100)))]),
        }
    }
}

// ----------------------------------------------------- reading about the build

/// How wide a card is.
pub(crate) const CW: i32 = 116;
/// The gap between the levels of a rung.
pub(crate) const STEP: i32 = 4;
/// What is carried, by name: a column's width, and a row's height.
pub(crate) const LIST: (i32, i32) = (86, 11);
/// How high up the list is while the game is paused.
pub(crate) const READ_Y: i32 = 44;

/// Something in the build.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Carried {
    /// The class's special, at the tier it has reached.
    Special,
    Relic(Relic),
    Mod(Mod),
    Boon(Boon),
}

impl Player {
    /// The build, in the order that it is listed in.
    pub fn carried(&self) -> Vec<Carried> {
        let mods = MODS.into_iter().filter(|m| self.fit(*m) > 0).map(Carried::Mod);
        let boons = BOONS.into_iter().filter(|b| self.has(*b) > 0).map(Carried::Boon);
        let relics = self.relics.iter().copied().map(Carried::Relic);
        std::iter::once(Carried::Special).chain(relics).chain(mods).chain(boons).collect()
    }
}

/// How many rows a list of `n` has.
fn rows(n: usize) -> usize {
    n.div_ceil(4).max(10)
}

/// Where number `k` of a list of `n` goes, that starts at `y0`: across, from the
/// middle of the screen.
pub(crate) fn listed(k: usize, n: usize, y0: i32) -> (i32, i32) {
    let cols = n.div_ceil(rows(n)).max(1) as i32;
    (-cols * LIST.0 / 2 + (k / rows(n)) as i32 * LIST.0, y0 + (k % rows(n)) as i32 * LIST.1)
}

/// Which of `n` things listed on the pause is under the pointer, which is as
/// far across from the middle.
pub fn listed_at((x, y): (i32, i32), n: usize) -> Option<usize> {
    (0..n).find(|k| {
        let (lx, ly) = listed(*k, n, READ_Y);
        (lx - 2..lx + LIST.0 - 2).contains(&x) && (ly - 2..ly + LIST.1 - 2).contains(&y)
    })
}

/// The next to read of `n` things, going some way from one, or the first.
pub fn read_on(from: Option<usize>, n: usize, (dx, dy): (i32, i32)) -> Option<usize> {
    let Some(k) = from else { return (n > 0).then_some(0) };
    let to = k as i32 + dy + dx * rows(n) as i32;
    if (0..n as i32).contains(&to) { Some(to as usize) } else { from }
}
