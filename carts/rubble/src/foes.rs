//! The foes: their bodies and numbers, how they notice, move and get hurt.
//! What each kind does is in `wits.rs`, and the bosses' in `bosses.rs`.

use crate::cells::*;
use crate::gen::*;
use crate::nav::*;
use crate::sim::*;
use crate::bosses::smelter_armour;
use crate::engine::Plant;
use crate::glutton::Belly;
use crate::limp::Limp;
use crate::worm::Worm;
use crate::world::*;

// ---------------------------------------------------------------- the numbers

/// How many times their base health foes have at a depth.
pub fn toughness(depth: i32) -> f32 {
    1.15 * 1.36f32.powi(depth - 1)
}

/// How much more health a boss has this far past the floor it belongs to.
pub fn seasoned(f: Foe, depth: i32) -> f32 {
    let home = match f {
        Foe::Warden | Foe::Glutton => 1,
        Foe::Queen | Foe::Worm => 3,
        Foe::Smelter | Foe::Engine => 5,
        _ => LAST_FLOOR,
    };
    (toughness(depth) / toughness(home)).max(1.0)
}

/// How many times their base damage foes do at a depth. It grows faster from the
/// fourth on, where players have a build and more health. By the seventh the
/// heaviest blows come to most of what health there is, but not to all of it.
pub fn sting(depth: i32) -> f32 {
    1.6 * 1.215f32.powi(depth - 1) * (1.0 + 0.25 * (depth - 3).max(0) as f32)
}

/// How much rubble, blasts, fire and poison are worth against foes, so that
/// they keep up with most of their health.
pub fn brunt(depth: i32) -> f32 {
    1.3f32.powi(depth - 1)
}

/// The part of it that a floor gives to rubble, blasts, fire and the like. The
/// rest comes with the player's level.
pub fn ruin(depth: i32) -> f32 {
    brunt(depth).sqrt()
}

/// What a floor's twist does to its foes' health and damage.
pub fn tamed(t: Twist) -> (f32, f32) {
    match t {
        Twist::Swarm => (0.55, 0.75),
        Twist::Proud => (0.8, 0.9),
        _ => (1.0, 1.0),
    }
}

/// How much more health elites have.
fn elite_health(e: Elite) -> f32 {
    match e {
        Elite::Swift | Elite::Splitting => 1.5,
        Elite::Volatile => 1.3,
        _ => 2.0,
    }
}

pub struct Kit {
    pub w: i32,
    pub h: i32,
    pub hp: f32,
    pub speed: f32,
    /// What it does to whoever bumps into it.
    pub touch: f32,
    /// Share of a shove it feels. The lighter ones are stopped short by blows.
    pub sway: f32,
}

/// Before `toughness` and `sting`; bosses' health is as it stands here.
pub fn kit(f: Foe) -> Kit {
    let (w, h, hp, speed, touch, sway) = match f {
        Foe::Slime => (11, 8, 26.0, 70.0, 8.0, 1.0),
        Foe::Skeleton => (8, 14, 36.0, 50.0, 0.0, 1.0),
        Foe::Bat => (9, 6, 14.0, 88.0, 7.0, 1.0),
        Foe::Imp => (8, 13, 28.0, 54.0, 0.0, 1.0),
        Foe::Brute => (13, 19, 105.0, 34.0, 0.0, 0.4),
        Foe::Archer => (8, 14, 26.0, 48.0, 0.0, 1.0),
        Foe::Spider => (12, 8, 22.0, 66.0, 0.0, 1.0),
        Foe::Bomber => (8, 13, 24.0, 58.0, 0.0, 1.0),
        Foe::Wraith => (10, 14, 30.0, 50.0, 0.0, 0.7),
        Foe::Golem => (14, 19, 80.0, 25.0, 0.0, 0.12),
        Foe::Burrower => (12, 9, 40.0, 60.0, 0.0, 0.7),
        Foe::Mimic => (18, 12, 70.0, 74.0, 0.0, 0.5),
        Foe::Guard => (9, 15, 46.0, 38.0, 0.0, 0.6),
        Foe::Shaman => (8, 14, 28.0, 46.0, 0.0, 1.0),
        Foe::Frost => (8, 14, 30.0, 44.0, 0.0, 1.0),
        Foe::Sporeling => (10, 13, 32.0, 32.0, 0.0, 0.8),
        Foe::Sentry => (10, 8, 26.0, 0.0, 0.0, 0.3),
        Foe::Hound => (14, 9, 36.0, 96.0, 0.0, 0.7),
        Foe::Coil => (10, 15, 58.0, 34.0, 0.0, 0.35),
        Foe::Scarab => (8, 5, 9.0, 82.0, 0.0, 1.0),
        Foe::Husk => (8, 14, 38.0, 34.0, 0.0, 0.9),
        Foe::Dervish => (10, 16, 38.0, 74.0, 0.0, 0.5),
        Foe::Warden => (20, 29, 620.0, 40.0, 0.0, 0.05),
        Foe::Queen => (30, 18, 2300.0, 58.0, 0.0, 0.05),
        Foe::Smelter => (24, 34, 4200.0, 30.0, 0.0, 0.02),
        Foe::King => (14, 27, 15000.0, 52.0, 0.0, 0.05),
        Foe::Glutton => (30, 22, 660.0, 46.0, 0.0, 0.05),
        Foe::Worm => (18, 16, 2300.0, 90.0, 0.0, 0.03),
        Foe::Engine => (46, 48, 4200.0, 0.0, 0.0, 0.0),
        Foe::Wolf => (15, 9, 26.0, 104.0, 0.0, 0.9),
        Foe::Boar => (17, 11, 64.0, 42.0, 0.0, 0.45),
        Foe::Crow => (9, 6, 8.0, 96.0, 0.0, 1.0),
        Foe::Lurker => (16, 9, 46.0, 24.0, 0.0, 0.6),
        Foe::Skate => (18, 6, 34.0, 84.0, 0.0, 0.8),
        Foe::Wisp => (8, 9, 18.0, 54.0, 0.0, 1.0),
        Foe::Troll => (15, 26, 130.0, 27.0, 0.0, 0.2),
        Foe::Wight => (9, 16, 42.0, 40.0, 0.0, 0.7),
        Foe::Deer => (15, 14, 20.0, 150.0, 0.0, 1.0),
        Foe::Hare => (7, 5, 5.0, 128.0, 0.0, 1.0),
        Foe::Bird => (5, 4, 3.0, 80.0, 0.0, 1.0),
        Foe::Reaver => (10, 19, 105.0, 62.0, 0.0, 0.35),
        Foe::Gazer => (15, 14, 60.0, 62.0, 0.0, 0.5),
        Foe::Gravecaller => (9, 16, 62.0, 46.0, 0.0, 0.7),
        Foe::Juggernaut => (22, 24, 200.0, 32.0, 0.0, 0.08),
        Foe::Stalker => (9, 15, 50.0, 92.0, 0.0, 0.8),
    };
    Kit { w, h, hp, speed, touch, sway }
}

impl Foe {
    pub fn name(self) -> &'static str {
        match self {
            Foe::Slime => "SLIME",
            Foe::Skeleton => "SKELETON",
            Foe::Bat => "BAT",
            Foe::Imp => "IMP",
            Foe::Brute => "BRUTE",
            Foe::Archer => "ARCHER",
            Foe::Spider => "SPIDER",
            Foe::Bomber => "BOMBER",
            Foe::Wraith => "WRAITH",
            Foe::Golem => "GOLEM",
            Foe::Burrower => "BURROWER",
            Foe::Mimic => "MIMIC",
            Foe::Guard => "GUARD",
            Foe::Shaman => "SHAMAN",
            Foe::Frost => "FROST WITCH",
            Foe::Sporeling => "SPORELING",
            Foe::Sentry => "SENTRY",
            Foe::Hound => "CLOCKWORK HOUND",
            Foe::Coil => "WALKING COIL",
            Foe::Scarab => "SCARAB",
            Foe::Husk => "HUSK",
            Foe::Dervish => "DERVISH",
            Foe::Warden => "THE WARDEN",
            Foe::Queen => "THE BROOD QUEEN",
            Foe::Smelter => "THE SMELTER",
            Foe::King => "THE HOLLOW KING",
            Foe::Glutton => "THE GLUTTON",
            Foe::Worm => "THE WORM",
            Foe::Engine => "THE ENGINE",
            Foe::Wolf => "WOLF",
            Foe::Boar => "BOAR",
            Foe::Crow => "CROW",
            Foe::Lurker => "BOG LURKER",
            Foe::Skate => "DUNE SKATE",
            Foe::Wisp => "ASH WISP",
            Foe::Troll => "TROLL",
            Foe::Wight => "BARROW WIGHT",
            Foe::Deer => "DEER",
            Foe::Hare => "HARE",
            Foe::Bird => "BIRD",
            Foe::Reaver => "REAVER",
            Foe::Gazer => "GAZER",
            Foe::Gravecaller => "GRAVECALLER",
            Foe::Juggernaut => "JUGGERNAUT",
            Foe::Stalker => "STALKER",
        }
    }
}

impl Elite {
    pub fn name(self) -> &'static str {
        match self {
            Elite::Swift => "SWIFT",
            Elite::Armored => "ARMORED",
            Elite::Molten => "MOLTEN",
            Elite::Volatile => "VOLATILE",
            Elite::Vampiric => "VAMPIRIC",
            Elite::Frosted => "FROSTED",
            Elite::Splitting => "SPLITTING",
        }
    }
}

// ------------------------------------------------------------------ the bodies

#[derive(Clone)]
pub struct Mob {
    pub kind: Foe,
    pub a: Actor,
    pub hp: f32,
    pub max_hp: f32,
    /// What it is doing, and for how long it has.
    pub act: Act,
    pub t: i32,
    pub flash: i32,
    pub stun: i32,
    /// Has noticed the player.
    pub awake: bool,
    pub walk_t: f32,
    /// The last few blows that hit it, so each lands once.
    pub hit_by: [u32; 5],
    pub crushed: i32,
    pub status: Status,
    pub elite: Option<Elite>,
    /// A larger one, with a trick of its own: see `great.rs`.
    pub great: bool,
    /// Which of its attacks it is at, or a bit of chance.
    pub pick: u32,
    /// How big it is drawn, and was born: large slimes are 1.5.
    pub size: f32,
    /// Ticks since it last saw the player.
    pub lost: i32,
    /// Ticks for which a blow doesn't stop it short again.
    pub flinch: i32,
    /// Ticks before its next trick, and of a shaman's haste.
    pub wait: i32,
    pub haste: i32,
    /// What its shield has taken, or its armour can still take.
    pub poise: f32,
    /// Something to remember: where it aims, hangs from, or landed.
    pub aim: (f32, f32),
    /// Where a jump is to land, while in the air.
    pub leap: Option<f32>,
    /// Ticks of dropping through a platform.
    pub sink: i32,
    /// Where it was when it last got anywhere, and how long ago.
    mark: (f32, f32),
    stuck: i32,
    /// Bosses: how far gone the fight is, from 0.
    pub phase: u8,
    /// Called up by a boss; it goes when they go.
    pub thrall: bool,
    /// The loose stuff a dervish holds.
    pub load: Vec<u16>,
    /// Whether it is on its feet: see `limp.rs`.
    pub limp: Limp,
    /// The seat of whoever struck it last.
    pub by: usize,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Act {
    Roam,
    /// Winding up: the player's cue to move.
    Wind,
    Strike,
    Charge,
    Hurl,
    /// Giving ground, or climbing, or digging in.
    Back,
    /// Out of reach: on the ceiling, underground, or shut like a chest.
    Hide,
    /// Open to blows.
    Stagger,
}

/// What hurts a foe.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Blow {
    /// A weapon or a shot.
    Blade,
    Rubble,
    Boom,
    /// A spark from another foe.
    Spark,
}

/// Something about to happen at a place.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Omen {
    /// A piece of the ceiling comes down.
    Fall,
    /// An explosion of this size.
    Burst(f32),
    /// The floor jumps, and whoever stands there with it.
    Shock,
    /// Lightning strikes.
    Bolt,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Gleam {
    /// A shock passing from one to another.
    Spark,
    /// A shaman's help.
    Mend,
    /// A ring of cold, growing to this size.
    Ring(f32),
    /// A gazer's stare.
    Stare,
}

/// What foes share: the way to the player, and things they have set going.
#[derive(Clone, Default)]
pub struct Hunt {
    pub nav: Nav,
    /// Lit kegs: the body, and ticks to go.
    pub fuses: Vec<(u8, i32)>,
    /// Eggs: the body, ticks to go, and its size when it was laid.
    pub eggs: Vec<(u8, i32, usize)>,
    /// What is about to happen, where, and in how many ticks.
    pub omens: Vec<(Omen, f32, f32, i32)>,
    /// Light for the picture: from, to, ticks left.
    pub gleams: Vec<(Gleam, (f32, f32), (f32, f32), i32)>,
    /// How many are about to strike.
    winding: i32,
    /// Husks that will get up again.
    pub heaps: Vec<crate::buried::Heap>,
    /// What the glutton has swallowed.
    pub belly: Belly,
    pub worm: Worm,
    pub plant: Plant,
}

/// How things stand between a foe and the player.
#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub dx: f32,
    pub dy: f32,
    pub d: f32,
    /// The side the player is on.
    pub toward: f32,
    pub sees: bool,
}

impl Mob {
    pub fn was_hit(&self, blow: u32) -> bool {
        self.hit_by.contains(&blow)
    }
    pub fn note_hit(&mut self, blow: u32) {
        self.hit_by.rotate_right(1);
        self.hit_by[0] = blow;
    }

    /// Feet at (`x`, `y`).
    pub fn new(kind: Foe, elite: Option<Elite>, depth: i32, x: f32, y: f32) -> Mob {
        let k = kit(kind);
        // Further down, some slimes are big ones.
        let big = kind == Foe::Slime && hash(x as i32, y as i32, depth as u32) % 100 < 14 * depth as u32;
        let size = if big { 1.5 } else { 1.0 };
        let hp = k.hp * if kind.is_boss() { seasoned(kind, depth) } else { toughness(depth) } * elite.map_or(1.0, elite_health) * if big { 1.8 } else { 1.0 };
        let mut m = Mob { kind, elite, hp, max_hp: hp, size, ..blank() };
        m.a = Actor::new(x, y, (k.w as f32 * size) as i32, (k.h as f32 * size) as i32);
        m.pick = hash(x as i32, y as i32, 5) >> 4;
        if elite == Some(Elite::Armored) {
            m.poise = hp * 0.35;
        }
        if kind == Foe::Mimic {
            m.act = Act::Hide;
        }
        m
    }

    /// One that was there before: how big it is, where its feet are, and what
    /// is left of its health.
    pub(crate) fn again(kind: Foe, elite: Option<Elite>, great: bool, size: f32, (x, feet): (f32, f32), (hp, max_hp): (f32, f32)) -> Mob {
        let mut m = Mob { kind, elite, great, hp, max_hp, size, ..blank() };
        let k = m.kit();
        m.a = Actor::new(x, feet, (k.w as f32 * size) as i32, (k.h as f32 * size) as i32);
        m.pick = hash(x as i32, feet as i32, 5) >> 4;
        m
    }

    /// Out of reach of blows.
    pub fn hidden(&self) -> bool {
        matches!(self.kind, Foe::Burrower | Foe::Scarab | Foe::Husk | Foe::Lurker | Foe::Skate | Foe::Wight) && self.act == Act::Hide || self.kind == Foe::King && self.act == Act::Back
    }

    /// Goes through walls.
    pub fn ghost(&self) -> bool {
        matches!(self.kind, Foe::Wraith | Foe::Worm) || self.hidden() || self.sunk() || (self.kind == Foe::Burrower && (self.act == Act::Wind && self.pick == 9 || self.act == Act::Back))
    }

    /// Whether it is too heavy to be carried off by a spear.
    pub fn heavy(&self) -> bool {
        self.kind.is_boss() || self.great || matches!(self.kind, Foe::Brute | Foe::Golem | Foe::Reaver | Foe::Juggernaut)
    }

    /// Less than half there: a wraith that isn't striking.
    pub fn faint(&self) -> bool {
        self.kind == Foe::Wraith && matches!(self.act, Act::Roam | Act::Back)
    }

    /// Holds its shield up in front.
    pub fn shielded(&self) -> bool {
        self.kind == Foe::Guard && self.stun == 0 && self.status.frozen == 0 && matches!(self.act, Act::Roam | Act::Wind | Act::Charge)
    }

    /// Share of gravity it feels.
    fn weight(&self) -> f32 {
        match self.kind {
            Foe::Bat => if self.stun > 0 || self.status.frozen > 0 { 0.6 } else { 0.0 },
            Foe::Spider | Foe::Queen if matches!(self.act, Act::Hide | Act::Back) || self.act == Act::Wind && self.pick >= 8 => 0.0,
            Foe::Sentry if self.hung() => 0.0,
            Foe::Crow | Foe::Bird | Foe::Wisp => self.wing(),
            // It comes down when it is spent, and only then.
            Foe::Gazer => if self.act == Act::Stagger || self.stun > 0 || self.status.frozen > 0 { 0.35 } else { 0.0 },
            Foe::Warden if self.act == Act::Charge && self.pick == 3 => 0.75,
            _ => 1.0,
        }
    }
}

impl Default for Mob {
    fn default() -> Mob {
        blank()
    }
}

/// Stands in for a foe while its turn is worked out.
fn blank() -> Mob {
    Mob {
        kind: Foe::Slime,
        a: Actor::new(-9999.0, -9999.0, 1, 1),
        hp: 1.0,
        max_hp: 1.0,
        act: Act::Roam,
        t: 0,
        flash: 0,
        stun: 0,
        awake: false,
        walk_t: 0.0,
        hit_by: [0; 5],
        crushed: 0,
        status: Status::default(),
        elite: None,
        great: false,
        pick: 0,
        size: 1.0,
        lost: 0,
        flinch: 0,
        wait: 0,
        haste: 0,
        poise: 0.0,
        aim: (0.0, 0.0),
        leap: None,
        sink: 0,
        mark: (0.0, 0.0),
        stuck: 0,
        phase: 0,
        thrall: false,
        load: Vec::new(),
        limp: Limp::default(),
        by: 0,
    }
}

impl Run {
    // ----------------------------------------------------------- once per tick

    pub(crate) fn foes(&mut self) {
        let (px, py) = self.quarry();
        let big = self.mobs.iter().filter(|m| m.awake && m.a.h > 16).map(|m| m.if_great(m.a.h, 0)).max();
        if self.party.is_on() {
            self.each(|r| {
                let (px, py) = r.quarry();
                r.hunt.nav.tick(&r.world.grid, px, py + 7.0, big);
            });
        } else {
            self.hunt.nav.tick(&self.world.grid, px, py + 7.0, big);
        }
        self.hunt.winding = self.mobs.iter().filter(|m| m.act == Act::Wind).count() as i32;
        self.portents();
        if self.ticks.is_multiple_of(60) {
            self.call_back(px, py);
        }
        // Time runs slower for them.
        if self.lags() {
            return;
        }
        for i in 0..self.mobs.len() {
            if self.mobs[i].link() || self.lies(i) {
                continue;
            }
            let (px, py) = if self.party.is_on() {
                let (x, y) = self.mobs[i].a.mid();
                self.face_near(x, y);
                self.quarry()
            } else {
                (px, py)
            };
            let a = &self.mobs[i].a;
            // Only foes in loaded chunks are up and about.
            if !self.world.grid.holds(a.x as i32, a.y as i32, a.x as i32 + a.w, a.y as i32 + a.h, 14) {
                // What it stood on may be put away, and its slot go to another.
                self.mobs[i].a.on = None;
                continue;
            }
            if (self.ticks + i as u32).is_multiple_of(10) {
                self.notice(i, px, py);
            }
            let mut m = std::mem::take(&mut self.mobs[i]);
            // Blows at a decoy miss whoever is not standing by it.
            self.tricks.fooled = self.lure.is_some() && !m.a.overlaps(&self.p.a, 16.0);
            self.turn(&mut m, px, py);
            self.tricks.fooled = false;
            self.mobs[i] = m;
        }
    }

    /// A boss that was left behind outside its hall goes back there: lost
    /// somewhere on the floor, it would keep the way out shut.
    fn call_back(&mut self, px: f32, py: f32) {
        let far = |m: &Mob| !self.world.grid.holds(m.a.x as i32, m.a.y as i32, m.a.x as i32 + m.a.w, m.a.y as i32 + m.a.h, 14);
        // The worm and the engine never leave.
        let Some(i) = self.mobs.iter().position(|m| m.kind.is_boss() && m.awake && !m.thrall && !matches!(m.kind, Foe::Worm | Foe::Engine) && far(m)) else { return };
        let m = &mut self.mobs[i];
        let Some(home) = self.world.floors().find(|f| f.boss() == Some(m.kind)) else { return };
        let near = |t: &&(Thing, i32, i32)| (px - t.1 as f32).abs() < 150.0 && (py - t.2 as f32).abs() < 100.0;
        if !home.rooms.iter().flat_map(|r| &r.things).filter(|t| matches!(t.0, Thing::Foe(f) if f == m.kind)).any(|t| near(&t)) {
            crate::realm::send_home(m, home);
        }
    }

    /// What foes are after: the player, or a lure.
    pub(crate) fn quarry(&self) -> (f32, f32) {
        self.lure.unwrap_or(self.p.a.mid())
    }

    /// Whether a foe sees the player; it gives up some time after it last did.
    pub(crate) fn notice(&mut self, i: usize, px: f32, py: f32) {
        let m = &self.mobs[i];
        let (x, y) = m.a.mid();
        let far = if m.awake { 260.0 } else if self.route.twist == Twist::Dark { 90.0 } else { 185.0 };
        let near = (px - x).abs() < far && (py - y).abs() < far * 0.6;
        // Those underground feel steps instead.
        let sees = near && m.senses().map_or_else(|| self.clear_line(x, y, px, py), |far| (px - x).hypot(py - y) < far);
        let m = &mut self.mobs[i];
        if m.awake {
            m.lost = if sees { 0 } else { m.lost + 10 };
            // By ear, it follows for a while.
            if m.lost > 420 && !m.kind.is_boss() && (px - x).hypot(py - y) > 70.0 && m.act == Act::Roam {
                m.awake = false;
                m.lost = 0;
            }
        } else if sees && m.kind != Foe::Mimic {
            m.awake = true;
            if m.kind.tame() {
                return;
            }
            // It calls the others around it.
            for o in &mut self.mobs {
                let (ox, oy) = o.a.mid();
                o.awake |= o.kind != Foe::Mimic && (ox - x).abs() < 70.0 && (oy - y).abs() < 30.0;
            }
        }
    }

    /// One foe's tick.
    fn turn(&mut self, m: &mut Mob, px: f32, py: f32) {
        for t in [&mut m.flash, &mut m.crushed, &mut m.flinch, &mut m.wait, &mut m.haste, &mut m.sink] {
            *t = (*t - 1).max(0);
        }
        let ghost = m.ghost();
        if ghost {
            (m.a.wet, m.a.hot, m.a.sour, m.a.web, m.a.foul, m.a.icy, m.a.mire) = (0, 0, 0, 0, 0, 0, 0);
            (m.a.ground, m.a.wall, m.a.on) = (false, 0, None);
        } else {
            if m.kind == Foe::Scarab {
                self.pelted(m);
            }
            m.a.settle(&mut self.world);
        }
        let (x, y) = m.a.mid();
        let (dx, dy) = (px - x, py - y);
        let look = Look { dx, dy, d: dx.hypot(dy), toward: if dx < 0.0 { -1.0 } else { 1.0 }, sees: m.lost < 20 };
        if m.status.frozen > 0 {
            if m.act == Act::Hide && m.kind != Foe::Mimic {
                (m.act, m.t) = (Act::Roam, 0);
            }
            m.a.vx *= if m.a.ground { 0.92 } else { 1.0 };
        } else if m.stun > 0 {
            m.stun -= 1;
            if m.a.ground {
                m.a.vx *= 0.86;
            }
        } else if m.awake {
            self.think(m, &look);
        } else {
            self.doze(m, &look);
        }
        self.elite_tick(m);
        if m.kind.is_boss() {
            self.boss_tick(m);
        }
        // Steer a jump to where it was aimed.
        if let Some(to) = m.leap {
            if m.a.ground && m.a.vy >= 0.0 {
                m.leap = None;
            } else {
                let want = ((to - x) * 7.0).clamp(-LEAP_SPEED, LEAP_SPEED);
                m.a.vx += (want - m.a.vx).clamp(-14.0, 14.0);
            }
        }
        if m.ghost() {
            // It stays in the loaded part of the floor the player is on.
            let (g, (fx, fy, w, h)) = (&self.world.grid, self.world.floor.bounds());
            let (x0, y0) = (g.x0.max(fx) + 16, g.y0.max(fy) + 16);
            let (x1, y1) = ((g.x0 + g.n).min(fx + w) - 16 - m.a.w, (g.y0 + g.n).min(fy + h) - 10 - m.a.h);
            m.a.x = (m.a.x + m.a.vx * DT).clamp(x0 as f32, x1 as f32);
            m.a.y = (m.a.y + m.a.vy * DT).clamp(y0 as f32, y1 as f32);
        } else {
            let k = m.weight();
            if k > 0.0 {
                m.a.fall(k);
            } else {
                m.a.ground = false;
            }
            m.a.sink = m.sink > 0;
            // Webs drag at all but those who spin them.
            if matches!(m.kind, Foe::Spider | Foe::Queen) {
                m.a.web = 0;
            }
            m.a.go(&self.world, m.sink > 0);
            if let Some(b) = m.a.push {
                self.world.shove(b as usize, x, y, m.a.wall as f32 * 14.0, 0.0);
            }
        }
        m.walk_t += m.a.vx.abs() * DT;
        let touch = m.kit().touch;
        let burns = matches!(m.elite, Some(Elite::Molten | Elite::Frosted));
        if (touch > 0.0 || burns) && m.stun == 0 && m.awake && m.status.frozen == 0 && !m.ghost() && m.a.overlaps(&self.p.a, -1.0) {
            let bit = self.maul(m, touch.max(4.0), look.toward * 130.0, -90.0);
            if bit && m.great && m.kind == Foe::Bat {
                m.hp = (m.hp + m.max_hp * 0.25).min(m.max_hp);
            }
        }
    }

    /// Whoever hasn't noticed anything: some pace up and down.
    fn doze(&mut self, m: &mut Mob, l: &Look) {
        match m.kind {
            Foe::Spider if m.act != Act::Hide => self.perch(m),
            Foe::Worm => self.worm_tick(m),
            Foe::Engine => self.engine_tick(m),
            Foe::Spider => (m.a.vx, m.a.vy) = (0.0, 0.0),
            Foe::Sentry => {
                self.mount(m);
                m.a.vx = 0.0;
                m.a.vy = if m.hung() { 0.0 } else { m.a.vy };
            }
            Foe::Mimic => {
                m.a.vx *= 0.8;
                if l.dx.abs() < 24.0 && l.dy.abs() < 20.0 && l.sees && self.lure.is_none() {
                    m.awake = true;
                    self.begin(m, Act::Wind);
                }
            }
            Foe::Burrower if m.act != Act::Hide && m.a.ground => {
                // Lies in wait under the floor.
                let (x, y) = (m.a.mid().0, m.a.y + m.a.h as f32);
                if [2.0, 16.0].iter().all(|d| self.earthy(x, y + d)) {
                    m.a.y += 16.0;
                    m.act = Act::Hide;
                }
            }
            Foe::Scarab | Foe::Husk if m.act == Act::Hide => (m.a.vx, m.a.vy) = (0.0, 0.0),
            Foe::Scarab => {
                m.a.vx *= 0.8;
                self.dig_in(m);
            }
            Foe::Burrower | Foe::Wraith => {
                m.a.vx = 0.0;
                if m.kind == Foe::Wraith {
                    m.a.vy = (self.ticks as f32 * 0.05).sin() * 3.0;
                } else if m.act == Act::Hide {
                    m.a.vy = 0.0;
                }
            }
            Foe::Gazer => {
                m.a.vx *= 0.9;
                m.a.vy = (self.ticks as f32 * 0.04 + (m.pick & 31) as f32).sin() * 5.0;
            }
            Foe::Reaver | Foe::Stalker | Foe::Gravecaller | Foe::Skeleton | Foe::Archer | Foe::Guard | Foe::Imp | Foe::Bomber | Foe::Sporeling | Foe::Husk | Foe::Dervish => {
                m.act = Act::Roam;
                let beat = (self.ticks + (m.pick & 255)) % 420;
                let dir = if beat < 90 { 1.0 } else if (210..300).contains(&beat) { -1.0 } else { 0.0 };
                if dir != 0.0 && m.a.ground && m.a.wall == 0 && self.hunt.nav.safe(&m.a, dir, 10.0, 12.0) {
                    m.a.face = dir;
                    m.a.vx += (dir * m.kit().speed * 0.4 - m.a.vx) * 0.2;
                } else {
                    m.a.vx *= 0.8;
                }
            }
            k if k.wild() => self.idle(m, l),
            _ => m.a.vx *= 0.8,
        }
    }

    // ---------------------------------------------------------------- striking

    /// How much harder foes hit on this floor.
    pub(crate) fn sting(&self) -> f32 {
        sting(self.depth) * tamed(self.route.twist).1
    }

    pub(crate) fn begin(&mut self, m: &mut Mob, act: Act) {
        (m.act, m.t) = (act, 0);
        if act == Act::Wind {
            let (x, y) = m.a.mid();
            self.hunt.winding += 1;
            self.cues.push(Cue::Warn(x, y));
        }
    }

    /// Whether it is its turn to strike: never more than a few at once, and one
    /// more of them for every two floors down.
    pub(crate) fn may_strike(&self) -> bool {
        self.hunt.winding < 3 + (self.depth - 1).max(0) / 2
    }

    /// Ticks something takes a foe that is quick or slow at the moment.
    pub(crate) fn beat(&self, m: &Mob, t: i32) -> bool {
        m.t as f32 * self.pace(m).clamp(0.6, 1.35) > t as f32
    }

    /// How fast a foe is now: effects and haste.
    pub(crate) fn pace(&self, m: &Mob) -> f32 {
        let swift = if m.elite == Some(Elite::Swift) { 1.5 } else { 1.0 };
        m.status.pace() * swift * if m.haste > 0 { 1.4 } else { 1.0 }
    }

    /// Hurts the player for `dmg` times this floor's `sting`, with whatever an
    /// elite adds. Returns whether it got through.
    pub(crate) fn maul(&mut self, m: &mut Mob, dmg: f32, vx: f32, vy: f32) -> bool {
        let was = self.p.hp;
        self.hurt(dmg * m.bite() * self.sting(), vx, vy);
        let hit = self.p.hp < was;
        if hit {
            match m.elite {
                Some(Elite::Molten) => self.afflict_player(Effect::Burn, 90),
                Some(Elite::Frosted) => self.afflict_player(Effect::Chill, 110),
                Some(Elite::Vampiric) => m.hp = (m.hp + m.max_hp * 0.2).min(m.max_hp),
                _ => {}
            }
        }
        hit
    }

    /// Whether the player is within a box in front of a foe: how far ahead,
    /// and how far up or down.
    pub(crate) fn in_front(&self, m: &Mob, reach: f32, tall: f32) -> bool {
        let ((x, y), (px, py)) = (m.a.mid(), self.p.a.mid());
        let (d, reach, tall) = ((px - x) * m.a.face, reach * m.reach(), tall * m.reach());
        d > -6.0 && d < reach + m.a.w as f32 / 2.0 && (py - y).abs() < tall
    }

    /// Two fists on the ground in front of a heavy foe.
    pub(crate) fn slam(&mut self, m: &mut Mob, reach: f32, r: f32, dmg: f32) {
        let (reach, r) = (reach * m.reach(), r * m.if_great(1.2, 1.0));
        let (x, y) = (m.a.mid().0 + m.a.face * reach, m.a.y + m.a.h as f32);
        self.world.shatter(x, y + 2.0, r, 2, m.a.face * 60.0, -110.0);
        self.fx.push(Fx::Thud(x, y, 420.0));
        for s in 0..self.world.bodies.len() {
            let Some(b) = &self.world.bodies[s] else { continue };
            let (bx, by) = (b.pose.x - x, b.pose.y - y);
            if bx.hypot(by) < r + 20.0 {
                self.world.shove(s, x, y, m.a.face * 180.0, -200.0);
            }
        }
        let (px, py) = self.p.a.mid();
        if (px - x).abs() < r + 9.0 && (py - y).abs() < r + 14.0 {
            self.maul(m, dmg, m.a.face * 200.0, -150.0);
        }
    }

    // ---------------------------------------------------------------- movement

    /// Walks to one side, unless that way lies something deadly. Returns
    /// whether it does.
    pub(crate) fn stroll(&mut self, m: &mut Mob, dir: f32, speed: f32) -> bool {
        let speed = speed * self.pace(m);
        let deep = m.a.wet > m.a.w * m.a.h / 3;
        if !m.a.ground && !deep {
            if m.a.vx * dir < speed {
                m.a.vx += dir * 6.0;
            }
            return true;
        }
        if dir != 0.0 && !self.hunt.nav.safe(&m.a, dir, 10.0 + m.a.vx.abs() * 0.08, 400.0) {
            m.a.vx *= 0.6;
            return false;
        }
        m.a.vx += (dir * speed - m.a.vx) * 0.2 * m.a.grip();
        if m.a.wall as f32 == dir && dir != 0.0 {
            m.a.vy = -205.0;
            m.a.ground = false;
            m.stuck += 20;
        } else if deep && (m.a.mire == 0 || (self.ticks + (m.pick & 63)) % 48 < 20) {
            // Out of quicksand it struggles by fits and starts.
            m.a.vy = m.a.vy.min(-30.0);
        }
        true
    }

    /// Jumps so as to land with its feet at (`x`, `y`).
    pub(crate) fn jump_to(&mut self, m: &mut Mob, x: f32, y: f32) {
        let up = m.a.y + m.a.h as f32 - y;
        let (v, t) = leap(up);
        m.a.vy = -v;
        m.a.vx = ((x - m.a.mid().0) / t).clamp(-LEAP_SPEED, LEAP_SPEED);
        m.a.ground = false;
        m.leap = Some(x);
    }

    /// Goes after the player by the way that `nav` found, and round others.
    pub(crate) fn chase(&mut self, m: &mut Mob, l: &Look, speed: f32) {
        if m.leap.is_some() {
            return;
        }
        let (x, y) = m.a.mid();
        let level = (l.dy + 7.0 - m.a.h as f32 / 2.0).abs() < 9.0;
        // Getting nowhere, for all its hopping: break through.
        if (x - m.mark.0).abs() > 9.0 || (y - m.mark.1).abs() > 50.0 {
            (m.mark, m.stuck) = ((x, y), 0);
        } else if l.d > 26.0 && m.a.ground {
            m.stuck += 1;
        }
        if m.stuck > 60 {
            m.stuck = 30;
            self.bash(m);
        }
        if level && l.dx.abs() < 48.0 {
            return self.close_in(m, l, speed);
        }
        let deep = m.a.wet > m.a.w * m.a.h / 3;
        if !m.a.ground && !deep {
            return;
        }
        let dir = |to: f32| if (to - x).abs() < 1.5 { 0.0 } else { (to - x).signum() };
        match self.hunt.nav.step(&m.a) {
            Some(s) => {
                if s.how != How::Walk || (s.x - x).abs() > 4.0 {
                    m.a.face = if (s.x - x).abs() > 5.0 { (s.x - x).signum() } else { m.a.face };
                }
                match s.how {
                    How::Walk => _ = self.stroll(m, dir(s.x), speed),
                    How::Jump if deep && !m.a.ground => {
                        m.a.vy = m.a.vy.min(-120.0);
                        if m.a.wall != 0 {
                            m.a.vy = -190.0;
                        }
                        self.stroll(m, dir(s.x), speed);
                    }
                    How::Jump => self.jump_to(m, s.x, s.y),
                    How::Drop if m.a.over_platform(&self.world.grid) => m.sink = 10,
                    // Not wholly over it yet.
                    How::Drop => _ = self.stroll(m, dir(s.x), speed * 0.6),
                }
            }
            None if l.dx.abs() > 6.0 => _ = self.stroll(m, l.toward, speed),
            None => m.a.vx *= 0.8,
        }
    }

    /// The last few steps to the player: not on top of each other, and the
    /// third in a row jumps over to the other side.
    pub(crate) fn close_in(&mut self, m: &mut Mob, l: &Look, speed: f32) {
        let (x, y) = m.a.mid();
        let (px, _) = self.quarry();
        let (mut ahead, mut push) = (0, 0.0);
        for o in self.mobs.iter().filter(|o| o.awake && o.a.h > 9 && (o.a.mid().1 - y).abs() < 12.0) {
            let ox = o.a.mid().0;
            ahead += ((ox - px) * (x - px) > 0.0 && (ox - px).abs() < l.dx.abs()) as i32;
            if (ox - x).abs() < 8.0 {
                push += if ox < x { 1.0 } else { -1.0 };
            }
        }
        m.a.face = l.toward;
        if ahead >= 2 && m.a.ground && l.dx.abs() > 14.0 && self.hunt.nav.safe(&m.a, l.toward, l.dx.abs() + 26.0, 20.0) {
            return self.jump_to(m, px + l.toward * 24.0, m.a.y + m.a.h as f32 - 12.0);
        }
        let hold = ahead >= 1 && l.dx.abs() < 24.0;
        self.stroll(m, if hold { 0.0 } else { l.toward }, speed);
        if push != 0.0 && m.a.ground && self.hunt.nav.safe(&m.a, push, 8.0, 12.0) {
            m.a.vx += push * 5.0;
        }
    }

    /// Strikes at what is in the way: crates, planks, and for the strong, walls.
    pub(crate) fn bash(&mut self, m: &mut Mob) {
        let (x, y) = m.a.mid();
        let strong = m.kit().sway < 0.5 && m.a.h > 9;
        let (bx, r) = (x + m.a.face * (m.a.w as f32 / 2.0 + 5.0), if strong { 15.0 } else { 9.0 });
        if self.world.shatter(bx, y, r, if strong { 3 } else { 2 }, m.a.face * 60.0, -60.0) == 0 {
            // Then maybe it is something overhead.
            self.world.shatter(x, m.a.y - 4.0, r, 2, 0.0, 40.0);
        }
        if let Some(b) = m.a.push {
            self.world.shove(b as usize, bx, y, m.a.face * 160.0, -90.0);
        }
    }

    // ------------------------------------------------------------ getting hurt

    /// Takes health from a foe and knocks it about.
    pub(crate) fn wound_by(&mut self, i: usize, mut dmg: f32, vx: f32, vy: f32, how: Blow) {
        let (py, power) = (self.p.a.mid().1, self.p.power());
        let scale = brunt(self.depth);
        let seat = self.party.seat;
        let m = &mut self.mobs[i];
        m.by = seat;
        if m.hidden() && how != Blow::Boom {
            return;
        }
        m.awake = true;
        let (x, y) = m.a.mid();
        let blunt = matches!(how, Blow::Rubble | Blow::Boom);
        let heavy = blunt || (how == Blow::Blade && (power >= 3 || dmg > 32.0 * scale));
        // Shields stop what comes from the front, until they are beaten down.
        if m.shielded() && how == Blow::Blade && vx * m.a.face < 0.0 && py > m.a.y - 3.0 {
            m.poise += dmg + if heavy { 22.0 * scale } else { 0.0 };
            m.a.vx += vx * 0.25;
            self.cues.push(Cue::Block(x + m.a.face * 6.0, y));
            if m.poise > m.if_great(64.0, 34.0) * scale {
                m.poise = 0.0;
                (m.act, m.t) = (Act::Stagger, 0);
            }
            return;
        }
        if m.kind == Foe::Juggernaut && how == Blow::Blade && vx * m.a.face < 0.0 && m.act != Act::Stagger && m.status.frozen == 0 {
            self.cues.push(Cue::Block(x + m.a.face * 10.0, y));
        }
        dmg *= match m.kind {
            Foe::Golem if blunt => 1.8,
            Foe::Golem if !heavy => 0.3,
            Foe::Mimic if m.act == Act::Hide => 1.5,
            Foe::Wraith if m.faint() && !blunt => 0.25,
            Foe::Juggernaut => m.plating(vx, blunt),
            _ if m.act == Act::Stagger => 2.0,
            Foe::Dervish => m.padding(),
            // Its shell turns blades, unless it is on its way or on its heels.
            Foe::Scarab if m.great && !heavy && matches!(m.act, Act::Roam | Act::Wind) => 0.5,
            _ => 1.0,
        };
        if m.kind == Foe::Smelter {
            dmg *= smelter_armour(m, blunt);
        }
        if m.kind == Foe::Glutton {
            dmg *= self.hunt.belly.hide();
        }
        if m.kind == Foe::Worm {
            dmg *= m.worm_hide(self.hunt.worm.dir, vx, vy, blunt);
        }
        if m.kind == Foe::Engine {
            dmg *= m.plates(blunt);
        }
        if m.elite == Some(Elite::Armored) && m.poise > 0.0 {
            m.poise -= if heavy { dmg * 2.0 } else { dmg };
            dmg *= 0.45;
        }
        if m.status.shock > 0 {
            dmg *= 1.3;
        }
        let mut shattered = false;
        if m.status.frozen > 0 && dmg > 4.0 && how != Blow::Spark {
            dmg *= 2.0;
            shattered = true;
            // The dead stay ice.
            if m.hp > dmg {
                m.status.frozen = 0;
            }
        }
        m.hp -= dmg;
        m.flash = 6;
        let sway = m.kit().sway / m.size;
        m.a.vx += vx * sway;
        m.a.vy = (m.a.vy + vy * sway).min(m.a.vy.max(0.0) + vy.abs());
        // Quick blows stop it short now and then, big ones always.
        if sway >= 0.6 && how != Blow::Spark && (m.flinch == 0 || dmg > m.max_hp * 0.3) {
            m.stun = 14;
            m.flinch = 44;
            // One that is already reeling goes on reeling.
            if m.act != Act::Stagger {
                (m.act, m.t, m.leap) = (Act::Roam, 0, None);
            }
        }
        if m.kind == Foe::Mimic && m.act == Act::Hide {
            (m.act, m.t) = (Act::Roam, 0);
        }
        if m.kind == Foe::Gazer && matches!(m.act, Act::Wind | Act::Hurl) && how != Blow::Spark && dmg > m.max_hp * 0.12 {
            // Right in the eye.
            (m.act, m.t) = (Act::Stagger, 0);
        }
        if m.kind.is_boss() && blunt && dmg > m.max_hp * if m.agape() { 0.01 } else { 0.04 } && m.act != Act::Stagger && m.flinch == 0 && m.a.ground {
            // Rubble on the head: a moment's opening.
            (m.act, m.t, m.pick, m.flinch) = (Act::Stagger, 0, 0, 400);
        }
        let shocked = m.status.shock > 0;
        let wet = m.a.wet > 4 || shocked && self.world.on_metal(&m.a);
        let gore = gore(m.kind);
        self.cues.push(Cue::Hit(x, y, dmg));
        let n = (dmg / scale * 0.3).clamp(1.0, 9.0) as u32;
        self.world.spray(x, y, if shattered { SNOW } else { gore }, if gore == ACID { n / 2 } else { n }, 90.0);
        if shocked && how != Blow::Spark {
            self.spark(i, dmg * 0.35, wet);
        }
        if self.mobs[i].kind == Foe::Dervish {
            self.shed(i, dmg / scale, vx);
        }
        self.knock(i, dmg, (vx, vy), how);
    }

    /// A shocked foe passes the blow on to those near it, and further through
    /// water and metal.
    pub(crate) fn spark(&mut self, i: usize, dmg: f32, wet: bool) {
        let (x, y) = self.mobs[i].a.mid();
        let mut n = 0;
        // Through the pool it stands in, or else through the air.
        let pool = wet.then(|| self.world.electrify(x, y + self.mobs[i].a.h as f32 / 2.0 - 1.0));
        for j in 0..self.mobs.len() {
            let o = &self.mobs[j];
            let (ox, oy) = o.a.mid();
            let near = (ox - x).hypot(oy - y) < 46.0 || pool.as_ref().is_some_and(|p| p.wets(&o.a));
            if j == i || o.hp <= 0.0 || !near || n == 4 {
                continue;
            }
            n += 1;
            self.hunt.gleams.push((Gleam::Spark, (x, y), (ox, oy), 8));
            self.wound_by(j, dmg, 0.0, -20.0, Blow::Spark);
            self.afflict(j, Effect::Shock, 50);
        }
    }

    // ------------------------------------------------------------------ elites

    /// Molten ones drip fire; frosted ones leave rime.
    fn elite_tick(&mut self, m: &mut Mob) {
        let (x, y) = (m.a.mid().0, m.a.y + m.a.h as f32);
        match m.elite {
            Some(Elite::Molten) if m.awake && self.ticks.is_multiple_of(9) && !m.ghost() => {
                self.world.throw(x as i32, y as i32 - 3, cell(FIRE, 12), -m.a.vx * 0.3, -30.0);
            }
            Some(Elite::Frosted) if m.a.wet > 0 && self.ticks.is_multiple_of(4) => self.freeze_water(x, y, 9),
            _ => {}
        }
    }

    /// Turns water within `r` of a point to ice.
    pub(crate) fn freeze_water(&mut self, x: f32, y: f32, r: i32) {
        self.world.freeze(x, y, r as f32);
    }

    /// What a foe leaves behind when it dies, besides its bones.
    pub(crate) fn passing(&mut self, m: &Mob) {
        let (x, y) = m.a.mid();
        let feet = m.a.y + m.a.h as f32;
        let halves = m.kind == Foe::Slime && m.size > 1.0 || m.elite == Some(Elite::Splitting);
        if halves {
            for side in [-1.0, 1.0] {
                let mut o = Mob::new(m.kind, None, self.depth, x + side * 4.0, feet);
                o.size = 1.0;
                o.a = Actor::new(x + side * 4.0, feet, m.kit().w, m.kit().h);
                o.max_hp = m.max_hp * 0.4;
                (o.hp, o.awake, o.act) = (o.max_hp, true, Act::Roam);
                (o.a.vx, o.a.vy, o.stun, o.flinch) = (side * 90.0, -120.0, 14, 40);
                // Husks have got up once by now.
                o.phase = if m.kind == Foe::Husk { 1 } else { m.phase };
                self.mobs.push(o);
            }
        }
        match m.elite {
            Some(Elite::Volatile) => self.hunt.omens.push((Omen::Burst(28.0), x, y, 32)),
            Some(Elite::Molten) => self.world.spray(x, y, LAVA, 14, 60.0),
            Some(Elite::Frosted) => {
                self.world.spray(x, y, SNOW, 24, 110.0);
                self.freeze_water(x, y, 16);
            }
            _ => {}
        }
        match m.kind {
            Foe::Sporeling => self.world.spray(x, y, SPORE, 60, 90.0),
            Foe::Frost => self.world.spray(x, y, SNOW, 16, 90.0),
            Foe::Mimic => self.world.spray(x, y, COIN, 26, 130.0),
            Foe::Dervish => self.spill(m),
            Foe::Crow => self.let_go(m),
            Foe::Gravecaller => self.lay_to_rest(),
            Foe::Bomber if m.act != Act::Charge => self.lit_keg(x, y - 4.0, 0.0, -90.0, 70),
            Foe::Glutton => self.burst_glutton(m),
            Foe::Engine => self.burst_engine(m),
            _ => {}
        }
        if m.great {
            self.great_passing(m);
        }
        if m.kind.is_boss() {
            self.hunt.omens.clear();
            self.hunt.eggs.clear();
            self.shots.retain(|s| !s.foe);
            // The worm's tail goes with the worm, and with nobody else.
            for o in self.mobs.iter_mut().filter(|o| o.thrall && o.link() == (m.kind == Foe::Worm)) {
                o.hp = 0.0;
            }
        }
    }

    // ----------------------------------------------------------- set in motion

    /// Counts down fuses, eggs and omens.
    fn portents(&mut self) {
        self.hunt.gleams.retain_mut(|g| {
            g.3 -= 1;
            g.3 > 0
        });
        let mut fuses = std::mem::take(&mut self.hunt.fuses);
        fuses.retain_mut(|(s, t)| {
            let Some(b) = self.world.bodies[*s as usize].as_ref().filter(|b| b.prop == Some(Prop::Keg)) else { return false };
            *t -= 1;
            // One batted back goes off on the first foe it meets.
            let (x, y) = (b.pose.x, b.pose.y);
            let met = b.thrown > 0 && *t % 2 == 0 && self.mobs.iter().any(|m| !m.ghost() && (m.a.mid().0 - x).abs() < m.a.w as f32 / 2.0 + 8.0 && (m.a.mid().1 - y).abs() < m.a.h as f32 / 2.0 + 8.0);
            if *t <= 0 || met {
                self.world.grid.events.push(Event::Heat(*s, x as i32, y as i32));
            }
            *t > -20
        });
        self.hunt.fuses = fuses;
        let mut eggs = std::mem::take(&mut self.hunt.eggs);
        eggs.retain_mut(|(s, t, n)| {
            let Some(b) = self.world.bodies[*s as usize].as_ref().filter(|b| b.count() * 10 > *n * 8 && b.w == EGG.0) else { return false };
            *t -= 1;
            if *t > 0 {
                return true;
            }
            let (x, y) = (b.pose.x, b.pose.y);
            self.world.shatter(x, y, 9.0, 2, 0.0, -80.0);
            let mut m = Mob::new(Foe::Spider, None, self.depth, x, y + 4.0);
            m.max_hp *= 0.5;
            (m.hp, m.awake, m.thrall, m.wait) = (m.max_hp, true, true, 120);
            self.mobs.push(m);
            false
        });
        self.hunt.eggs = eggs;
        let mut omens = std::mem::take(&mut self.hunt.omens);
        omens.retain_mut(|(o, x, y, t)| {
            *t -= 1;
            if *t > 0 {
                return true;
            }
            self.face_near(*x, *y);
            match *o {
                Omen::Burst(r) => self.world.explode(*x, *y, r),
                Omen::Fall => self.cave_in(*x, *y),
                Omen::Bolt => self.thunderbolt(*x, *y),
                Omen::Shock => {
                    self.world.shatter(*x, *y + 3.0, 7.0, 2, 0.0, -140.0);
                    self.fx.push(Fx::Thud(*x, *y, 260.0));
                    let (px, feet) = (self.p.a.mid().0, self.p.a.y + self.p.a.h as f32);
                    if (px - *x).abs() < 13.0 && (feet - *y).abs() < 9.0 {
                        self.hurt(9.0 * self.sting(), (px - *x).signum() * 60.0, -170.0);
                    }
                }
            }
            false
        });
        self.hunt.omens.append(&mut omens);
    }

    /// The first solid row above a point, if it is near.
    pub(crate) fn ceiling(&self, x: f32, y: f32, far: i32) -> Option<i32> {
        let (x, y) = (x as i32, y as i32);
        (1..far).map(|d| y - d).find(|&y| {
            let m = self.world.grid.mat(x, y);
            info(m).kind == Kind::Solid && !is_platform(m)
        })
    }

    /// Drops a lump of the ceiling.
    pub(crate) fn cave_in(&mut self, x: f32, y: f32) {
        let (w, h) = (13 + (self.rng.next() >> 5) as i32 % 6, 11);
        let salt = self.rng.next();
        let round = |i: i32| {
            let (dx, dy) = ((2 * (i % w) + 1 - w) as f32 / w as f32, (2 * (i / w) + 1 - h) as f32 / h as f32);
            dx.abs().powi(3) + dy.abs().powi(3) < 0.8 + (hash(i % w / 3, i / w / 3, salt) & 3) as f32 * 0.08
        };
        let cells = (0..w * h).map(|i| if round(i) { cell(STONE, 5 + (hash(i % w, i / w, salt) & 7) as u8) } else { 0 }).collect();
        self.world.carve(x, y - 1.0, 5.0, 3, 0.0, 30.0);
        self.world.add_body(w, h, cells, Place::at(x, y + 7.0), rapier2d::prelude::Vector::new(0.0, 60.0), 0.4, None);
    }

    /// Throws a keg with its fuse lit.
    pub(crate) fn lit_keg(&mut self, x: f32, y: f32, vx: f32, vy: f32, fuse: i32) {
        let (w, h, cells) = prop_cells(Prop::Keg, 3);
        if let Some(s) = self.world.add_body(w, h, cells, Place::at(x, y), rapier2d::prelude::Vector::new(vx, vy), vx * 0.03, Some(Prop::Keg)) {
            self.hunt.fuses.push((s as u8, fuse));
        }
    }

    /// The boss, once it has seen the player, while it is around.
    pub fn boss(&self) -> Option<&Mob> {
        let (x, y) = self.p.a.mid();
        self.mobs.iter().find(|m| m.kind.is_boss() && !m.thrall && m.awake && (m.a.x - x).abs() < 480.0 && (m.a.y - y).abs() < 180.0)
    }
}

/// An egg's width and height.
pub(crate) const EGG: (i32, i32) = (9, 11);

/// What a foe bleeds.
fn gore(f: Foe) -> Mat {
    match f {
        Foe::Slime | Foe::Spider | Foe::Queen | Foe::Glutton => ACID,
        Foe::Skeleton | Foe::Archer | Foe::Guard | Foe::Wraith | Foe::King | Foe::Wisp | Foe::Wight | Foe::Gravecaller => ASH,
        Foe::Golem | Foe::Smelter | Foe::Sentry | Foe::Hound | Foe::Coil | Foe::Engine => GRAVEL,
        Foe::Husk | Foe::Dervish => SAND,
        Foe::Mimic => SPLINT,
        Foe::Frost => SNOW,
        Foe::Sporeling => SPORE,
        _ => BLOOD,
    }
}
