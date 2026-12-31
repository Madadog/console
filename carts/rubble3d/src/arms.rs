//! What the player carries: classes and boons, and how strong they make them.
//! The numbers are here; what they do is in `player.rs` and `run.rs`.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Class {
    Sword,
    Dagger,
    Hammer,
    Bow,
    Staff,
    Pick,
}

pub const CLASSES: [Class; 6] = [Class::Sword, Class::Dagger, Class::Hammer, Class::Bow, Class::Staff, Class::Pick];

pub struct Stats {
    pub name: &'static str,
    pub blurb: &'static str,
    pub special: &'static str,
    pub hp: f32,
    pub speed: f32,
    pub damage: f32,
    /// How far the weapon reaches, and half the arc it sweeps.
    pub reach: f32,
    pub arc: f32,
    /// Ticks before the blow lands, while it does, and after.
    pub windup: u32,
    pub swing: u32,
    pub recover: u32,
    /// Hardest stuff a plain blow breaks.
    pub power: u8,
    pub shove: f32,
    pub air_jumps: i32,
    /// Ticks between specials.
    pub cooldown: u32,
}

impl Class {
    pub fn stats(self) -> &'static Stats {
        const S: [Stats; 6] = [
            Stats {
                name: "SWORD", blurb: "SLICES CRATES, BEAMS AND CHAINS CLEAN THROUGH", special: "CRESCENT: A FLYING CUT",
                hp: 65.0, speed: 86.0, damage: 10.0, reach: 25.0, arc: 1.1, windup: 4, swing: 7, recover: 9, power: 2, shove: 90.0, air_jumps: 0, cooldown: 150,
            },
            Stats {
                name: "DAGGER", blurb: "QUICK. TRIPLE DAMAGE FROM BEHIND, AND A SECOND JUMP", special: "SHADOWSTEP: THROUGH FOES, AND DAZE THEM",
                hp: 56.0, speed: 101.0, damage: 5.6, reach: 18.0, arc: 0.8, windup: 1, swing: 4, recover: 5, power: 2, shove: 40.0, air_jumps: 1, cooldown: 90,
            },
            Stats {
                name: "HAMMER", blurb: "SLOW. CRACKS STONE AND SENDS BOULDERS FLYING", special: "QUAKE: SHATTER THE GROUND AROUND YOU",
                hp: 95.0, speed: 76.0, damage: 23.0, reach: 25.0, arc: 1.2, windup: 13, swing: 6, recover: 15, power: 3, shove: 230.0, air_jumps: 0, cooldown: 230,
            },
            Stats {
                name: "BOW", blurb: "HOLD TO DRAW. ARROWS DROP, CUT CHAINS AND CATCH FIRE", special: "RAIN: ARROWS FALL WHERE YOU AIM",
                hp: 54.0, speed: 91.0, damage: 13.0, reach: 300.0, arc: 0.1, windup: 24, swing: 2, recover: 7, power: 2, shove: 50.0, air_jumps: 0, cooldown: 210,
            },
            Stats {
                name: "STAFF", blurb: "BOLTS OF FIRE, FROST, ACID OR SAND, WHICH STAY BEHIND", special: "POUR: A STREAM OF IT, THEN THE NEXT ELEMENT",
                hp: 50.0, speed: 84.0, damage: 9.5, reach: 260.0, arc: 0.1, windup: 7, swing: 2, recover: 14, power: 1, shove: 60.0, air_jumps: 0, cooldown: 200,
            },
            Stats {
                name: "PICK", blurb: "WEAK, BUT EATS THROUGH ROCK. STARTS WITH MORE BOMBS", special: "DRILL: DASH THROUGH ROCK AND FOES",
                hp: 76.0, speed: 86.0, damage: 8.4, reach: 23.0, arc: 0.9, windup: 4, swing: 5, recover: 8, power: 3, shove: 80.0, air_jumps: 0, cooldown: 130,
            },
        ];
        &S[self as usize]
    }
    pub fn shoots(self) -> bool {
        matches!(self, Class::Bow | Class::Staff)
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Element {
    Fire,
    Frost,
    Acid,
    Sand,
}

pub const ELEMENTS: [Element; 4] = [Element::Fire, Element::Frost, Element::Acid, Element::Sand];

impl Element {
    pub fn next(self) -> Element {
        ELEMENTS[(self as usize + 1) % 4]
    }
    pub fn name(self) -> &'static str {
        ["FIRE", "FROST", "ACID", "SAND"][self as usize]
    }
    pub fn rgb(self) -> u32 {
        [0xFF8030, 0x90D8FF, 0xA0F050, 0xE8C880][self as usize]
    }
}

/// Damage is multiplied by this at each level, and health grows by so much.
pub const DAMAGE: f32 = 1.07;
pub const HEALTH: f32 = 6.0;
/// The share of all health that a new level heals.
pub const HEAL: f32 = 0.3;

/// Experience it takes to go up from `level`.
pub fn need(level: u32) -> f32 {
    let n = (level - 1) as f32;
    160.0 + 65.0 * n + 14.0 * n * n
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Boon {
    Vigor,
    Edge,
    Swift,
    Leech,
    Breaker,
    Feather,
    Focus,
    Ward,
    Eye,
    Thorns,
    Armour,
    SecondWind,
    Avalanche,
    FireHeart,
    Bloodlust,
    Sapper,
    Flaming,
    Frost,
    Blasting,
    Regrowth,
}

pub const BOONS: [Boon; 20] = [
    Boon::Vigor, Boon::Edge, Boon::Swift, Boon::Leech, Boon::Breaker, Boon::Feather, Boon::Focus, Boon::Ward, Boon::Eye, Boon::Thorns,
    Boon::Armour, Boon::SecondWind, Boon::Avalanche, Boon::FireHeart, Boon::Bloodlust, Boon::Sapper, Boon::Flaming, Boon::Frost, Boon::Blasting, Boon::Regrowth,
];

impl Boon {
    /// Its name, what it is, and how often it can be taken.
    pub fn text(self) -> (&'static str, &'static str, u8) {
        match self {
            Boon::Vigor => ("VIGOR", "MORE HEALTH", 4),
            Boon::Edge => ("EDGE", "YOU HIT HARDER", 4),
            Boon::Swift => ("SWIFT", "FASTER, ON FOOT AND IN HAND", 3),
            Boon::Leech => ("LEECH", "EVERY KILL HEALS YOU", 3),
            Boon::Breaker => ("BREAKER", "BREAK HARDER THINGS AND WIDER HOLES", 2),
            Boon::Feather => ("FEATHER", "MORE JUMPS IN THE AIR", 2),
            Boon::Focus => ("FOCUS", "YOUR SPECIAL IS BACK SOONER", 3),
            Boon::Ward => ("WARD", "FIRE, LAVA AND ACID HURT YOU LESS", 2),
            Boon::Eye => ("KEEN EYE", "SOME BLOWS HURT TWICE AS MUCH", 3),
            Boon::Thorns => ("THORNS", "WHOEVER HITS YOU IS HURT BACK", 3),
            Boon::Armour => ("ARMOUR", "BLOWS HURT YOU LESS", 3),
            Boon::SecondWind => ("SECOND WIND", "ONCE A LAYER, DEATH IS PUT OFF", 1),
            Boon::Avalanche => ("AVALANCHE", "RUBBLE HURTS FOES MORE", 3),
            Boon::FireHeart => ("FIRE HEART", "FLAMES HEAL YOU. LAVA STILL WILL NOT", 1),
            Boon::Bloodlust => ("BLOODLUST", "EACH KILL ADDS DAMAGE FOR 10 SECONDS", 3),
            Boon::Sapper => ("SAPPER", "BIGGER BLASTS, AND YOURS HARDLY HURT YOU", 2),
            Boon::Flaming => ("FLAMING", "YOUR BLOWS SET FOES ALIGHT", 3),
            Boon::Frost => ("FROST", "YOUR BLOWS SLOW FOES DOWN", 3),
            Boon::Blasting => ("BLASTING", "EVERY THIRD BLOW GOES OFF", 3),
            Boon::Regrowth => ("REGROWTH", "HEALTH COMES BACK SLOWLY", 3),
        }
    }

    /// What `n` of it come to. The rules go by the same numbers.
    pub fn comes_to(self, n: u8) -> String {
        let k = n as f32;
        let part = |x: f32| format!("{:+.0}%", x * 100.0);
        match self {
            Boon::Vigor => format!("+{} HEALTH", 20 * n),
            Boon::Edge => part(worth::EDGE * k),
            Boon::Swift => part(worth::SWIFT * k),
            Boon::Leech => format!("{} A KILL", worth::LEECH * k),
            Boon::Breaker => format!("{}, {} WIDER", ["STONE", "IRON"][(n > 1) as usize], part(0.2 * k)),
            Boon::Feather => format!("{n} MORE"),
            Boon::Focus => format!("{} WAIT", part(worth::FOCUS.powi(n as i32) - 1.0)),
            Boon::Ward => part(worth::WARD.powi(n as i32) - 1.0),
            Boon::Eye => format!("{:.0}% OF BLOWS", 100.0 * (0.04 + worth::EYE * k)),
            Boon::Thorns => format!("{:.0}% OF IT", worth::THORNS * k * 100.0),
            Boon::Armour => part(worth::ARMOUR.powi(n as i32) - 1.0),
            Boon::SecondWind => format!("BACK TO {:.0}%", worth::WIND * 100.0),
            Boon::Avalanche => part(worth::CRUSH * k),
            Boon::FireHeart => format!("{} A SECOND", worth::HEART),
            Boon::Bloodlust => format!("{} EACH, TO {}", part(worth::LUST * k), part(worth::LUST * k * 8.0)),
            Boon::Sapper => format!("{} SIZE", part(worth::SAPPER * k)),
            Boon::Flaming => format!("{} SECONDS", 1 + n),
            Boon::Frost => format!("{} SECONDS", 1 + n),
            Boon::Blasting => format!("{:.0}% OF THE BLOW", 100.0 * (0.4 + 0.3 * k)),
            Boon::Regrowth => format!("{:.1} A SECOND", worth::REGROWTH * k),
        }
    }
}

pub mod worth {
    pub const EDGE: f32 = 0.18;
    pub const SWIFT: f32 = 0.1;
    pub const LEECH: f32 = 1.5;
    pub const FOCUS: f32 = 0.75;
    pub const WARD: f32 = 0.45;
    pub const EYE: f32 = 0.1;
    pub const THORNS: f32 = 1.0;
    pub const ARMOUR: f32 = 0.87;
    pub const WIND: f32 = 0.4;
    pub const CRUSH: f32 = 0.6;
    pub const HEART: f32 = 5.0;
    pub const LUST: f32 = 0.06;
    pub const SAPPER: f32 = 0.35;
    pub const REGROWTH: f32 = 0.2;
}
