//! How the sprites come apart into limbs: which pixels of a picture are whose,
//! where the limbs are joined, and how far each can bend.
//!
//! A figure is cut out of one picture of a foe, which faces right. Whatever no
//! limb claims is the trunk. Those that aren't here have no limbs to speak of,
//! and burst.

use crate::art::Pic;
use crate::cells::*;
use crate::gen::Foe;

/// Limb 0 is the trunk; these are the others, from 1.
pub(crate) struct Part {
    /// Boxes of the picture: left, top, width and height. A pixel belongs to
    /// the first limb with a box around it.
    of: &'static [(i32, i32, i32, i32)],
    /// The limb it hangs on, and where in the picture.
    on: usize,
    at: (f32, f32),
    /// How far it turns against the clock and with it, in radians.
    bend: (f32, f32),
}

pub(crate) struct Figure {
    /// Which of the foe's pictures.
    pub(crate) frame: usize,
    parts: &'static [Part],
}

/// A limb cut out, with its corner in the picture and the sprite's colours.
pub(crate) struct Cut {
    pub(crate) w: i32,
    pub(crate) h: i32,
    pub(crate) cells: Vec<u16>,
    pub(crate) px: Vec<u32>,
    pub(crate) corner: (i32, i32),
}

/// Two limbs, the place in the picture that joins them, and its bend.
pub(crate) struct Knot {
    pub(crate) a: usize,
    pub(crate) b: usize,
    pub(crate) at: (f32, f32),
    pub(crate) bend: (f32, f32),
}

const NECK: (f32, f32) = (-0.5, 0.6);
const ARM: (f32, f32) = (-2.9, 1.3);
const LEG: (f32, f32) = (-0.9, 0.6);
const FREE: (f32, f32) = (-1.9, 1.9);
const STIFF: (f32, f32) = (-0.45, 0.45);

const fn limb(of: &'static [(i32, i32, i32, i32)], at: (f32, f32), bend: (f32, f32)) -> Part {
    Part { of, on: 0, at, bend }
}

const fn figure(parts: &'static [Part]) -> Figure {
    Figure { frame: 0, parts }
}

/// Something in one piece.
pub(crate) static THING: Figure = figure(&[]);

/// The player, whatever they wear.
pub(crate) static PLAYER: Figure = figure(&[
    limb(&[(0, 0, 12, 5)], (6.0, 5.0), NECK),
    limb(&[(0, 5, 4, 4)], (3.5, 6.0), ARM),
    limb(&[(8, 5, 4, 4)], (8.5, 6.0), ARM),
    limb(&[(0, 10, 6, 4)], (5.0, 10.0), LEG),
    limb(&[(6, 10, 6, 4)], (7.0, 10.0), LEG),
]);

/// What a foe's picture is cut into, if it has limbs.
pub(crate) fn of(f: Foe, great: bool) -> Option<&'static Figure> {
    if great {
        return great_of(f);
    }
    static SKELETON: Figure = figure(&[
        limb(&[(0, 0, 12, 5)], (6.5, 5.0), NECK),
        limb(&[(0, 6, 4, 4)], (3.0, 7.0), ARM),
        limb(&[(9, 6, 3, 4), (8, 6, 1, 1)], (9.0, 7.0), ARM),
        limb(&[(0, 10, 6, 4)], (5.0, 10.0), LEG),
        limb(&[(6, 10, 6, 4)], (7.0, 10.0), LEG),
    ]);
    static ARCHER: Figure = figure(&[
        limb(&[(0, 0, 12, 6)], (6.0, 6.5), NECK),
        limb(&[(0, 7, 3, 3)], (3.0, 7.5), ARM),
        limb(&[(8, 7, 4, 3)], (8.0, 7.5), ARM),
        limb(&[(0, 10, 6, 4)], (5.0, 10.0), LEG),
        limb(&[(6, 10, 6, 4)], (7.0, 10.0), LEG),
    ]);
    static HUSK: Figure = figure(&[
        limb(&[(0, 0, 12, 4)], (6.0, 4.5), NECK),
        limb(&[(0, 5, 3, 5)], (3.0, 6.0), ARM),
        limb(&[(9, 5, 3, 5)], (9.0, 6.5), ARM),
        limb(&[(0, 10, 6, 4)], (5.0, 10.0), LEG),
        limb(&[(6, 10, 6, 4)], (7.0, 10.0), LEG),
    ]);
    static GUARD: Figure = figure(&[
        limb(&[(0, 0, 12, 7)], (6.5, 7.0), NECK),
        limb(&[(0, 7, 3, 4)], (3.0, 8.0), ARM),
        limb(&[(9, 7, 3, 4)], (9.0, 8.0), ARM),
        limb(&[(0, 12, 7, 3)], (5.0, 12.0), LEG),
        limb(&[(7, 12, 5, 3)], (8.0, 12.0), LEG),
    ]);
    // Its horns go with the head; the last is its tail.
    static IMP: Figure = figure(&[
        limb(&[(0, 0, 12, 6)], (5.5, 6.0), NECK),
        limb(&[(0, 6, 3, 4)], (2.5, 7.0), ARM),
        limb(&[(7, 6, 2, 4)], (7.5, 7.0), ARM),
        limb(&[(0, 10, 5, 3)], (4.0, 10.0), LEG),
        limb(&[(5, 10, 4, 3)], (6.5, 10.0), LEG),
        limb(&[(9, 8, 3, 4)], (7.5, 10.5), FREE),
    ]);
    static BOMBER: Figure = figure(&[
        limb(&[(0, 0, 12, 7)], (6.0, 7.0), NECK),
        limb(&[(0, 7, 4, 3)], (3.5, 7.5), ARM),
        limb(&[(8, 7, 4, 3)], (8.5, 7.5), ARM),
        limb(&[(0, 10, 6, 3)], (5.0, 10.0), LEG),
        limb(&[(6, 10, 6, 3)], (7.0, 10.0), LEG),
    ]);
    static BRUTE: Figure = figure(&[
        limb(&[(0, 0, 18, 5)], (8.0, 5.0), NECK),
        limb(&[(0, 5, 4, 9)], (3.0, 7.0), ARM),
        limb(&[(12, 5, 6, 9)], (12.5, 7.0), ARM),
        limb(&[(0, 15, 8, 4)], (5.5, 15.0), LEG),
        limb(&[(8, 15, 10, 4)], (10.5, 15.0), LEG),
    ]);
    // A mask as big as the rest, and feet under a robe.
    static SHAMAN: Figure = figure(&[
        limb(&[(0, 0, 12, 8)], (6.0, 8.0), NECK),
        limb(&[(0, 8, 3, 3)], (2.5, 9.0), ARM),
        limb(&[(9, 8, 3, 3)], (9.0, 9.0), ARM),
        limb(&[(0, 12, 6, 3)], (4.5, 12.0), LEG),
        limb(&[(6, 12, 6, 3)], (7.5, 12.0), LEG),
    ]);
    // Her skirt swings in two halves.
    static FROST: Figure = figure(&[
        limb(&[(0, 0, 12, 8)], (6.0, 8.0), NECK),
        limb(&[(0, 8, 3, 3)], (2.5, 9.0), ARM),
        limb(&[(9, 8, 3, 3)], (9.0, 9.0), ARM),
        limb(&[(0, 12, 6, 3)], (4.0, 12.0), LEG),
        limb(&[(6, 12, 6, 3)], (7.5, 12.0), LEG),
    ]);
    // The cap is the most of it: the stalk hangs on that.
    static SPORELING: Figure = figure(&[limb(&[(0, 8, 16, 6)], (7.5, 8.5), (-0.9, 0.9))]);
    // Head, and two bunches of legs in front and behind, over and under.
    static SPIDER: Figure = figure(&[
        limb(&[(10, 4, 6, 4)], (10.5, 6.0), NECK),
        limb(&[(0, 0, 8, 2), (0, 2, 3, 6)], (4.0, 4.0), FREE),
        limb(&[(9, 0, 7, 2), (11, 2, 5, 2)], (10.0, 3.5), FREE),
        limb(&[(0, 8, 7, 2)], (5.0, 7.5), FREE),
        limb(&[(7, 8, 9, 2)], (9.5, 7.5), FREE),
    ]);
    static BAT: Figure = figure(&[limb(&[(0, 0, 4, 5)], (4.0, 3.0), FREE), limb(&[(8, 0, 4, 5)], (8.0, 3.0), FREE)]);
    static GOLEM: Figure = figure(&[
        limb(&[(0, 0, 18, 4)], (8.5, 4.0), NECK),
        limb(&[(0, 4, 4, 10)], (3.5, 6.0), ARM),
        limb(&[(12, 4, 6, 10)], (12.5, 6.0), ARM),
        limb(&[(0, 15, 8, 4)], (6.0, 15.0), LEG),
        limb(&[(8, 15, 10, 4)], (10.5, 15.0), LEG),
    ]);
    // Head, middle and tail end of a grub.
    static BURROWER: Figure = figure(&[limb(&[(11, 0, 5, 11)], (11.0, 7.0), (-0.8, 0.8)), limb(&[(0, 0, 6, 11)], (6.0, 7.0), (-0.8, 0.8))]);
    // Its lid.
    static MIMIC: Figure = Figure { frame: 1, parts: &[limb(&[(0, 0, 20, 7)], (3.0, 7.5), (-0.9, 0.35))] };
    // On the legs it has for the floor.
    static SENTRY: Figure = Figure { frame: 1, parts: &[limb(&[(0, 5, 4, 4)], (3.0, 6.0), LEG), limb(&[(7, 5, 3, 4), (6, 7, 1, 2)], (7.0, 6.0), LEG)] };
    static HOUND: Figure = figure(&[
        limb(&[(12, 0, 6, 6)], (12.0, 4.5), NECK),
        limb(&[(0, 0, 3, 4)], (3.0, 3.5), FREE),
        limb(&[(0, 8, 5, 4)], (3.5, 8.5), LEG),
        limb(&[(11, 8, 7, 4)], (13.0, 8.5), LEG),
    ]);
    // A ball on a stack of windings, on a barrel that walks.
    static COIL: Figure = figure(&[
        limb(&[(0, 4, 12, 6)], (6.0, 10.0), STIFF),
        Part { of: &[(0, 0, 12, 4)], on: 1, at: (6.0, 4.0), bend: STIFF },
        limb(&[(0, 15, 6, 3)], (4.5, 15.0), LEG),
        limb(&[(6, 15, 6, 3)], (7.5, 15.0), LEG),
    ]);
    static WARDEN: Figure = figure(&[
        limb(&[(9, 0, 11, 10)], (14.5, 10.0), NECK),
        limb(&[(0, 8, 7, 8)], (6.5, 12.0), ARM),
        limb(&[(21, 8, 7, 8)], (21.0, 12.0), ARM),
        Part { of: &[(0, 16, 7, 6)], on: 2, at: (2.5, 16.0), bend: (-1.9, 0.2) },
        Part { of: &[(21, 16, 7, 6)], on: 3, at: (24.5, 16.0), bend: (-1.9, 0.2) },
        limb(&[(0, 23, 14, 7)], (10.5, 23.0), LEG),
        limb(&[(14, 23, 14, 7)], (17.5, 23.0), LEG),
    ]);
    static QUEEN: Figure = figure(&[
        limb(&[(27, 0, 13, 13)], (27.0, 8.0), NECK),
        limb(&[(0, 13, 10, 7)], (6.0, 13.0), FREE),
        limb(&[(10, 13, 9, 7)], (13.0, 13.0), FREE),
        limb(&[(19, 13, 9, 7)], (22.0, 12.0), FREE),
        limb(&[(28, 13, 12, 7)], (27.5, 12.5), FREE),
    ]);
    static SMELTER: Figure = figure(&[
        limb(&[(12, 0, 11, 7)], (17.0, 7.0), NECK),
        limb(&[(0, 6, 10, 19)], (9.5, 10.0), ARM),
        limb(&[(25, 6, 11, 19)], (25.0, 10.0), ARM),
        limb(&[(0, 25, 18, 9)], (13.0, 25.0), LEG),
        limb(&[(18, 25, 18, 9)], (22.5, 25.0), LEG),
    ]);
    // Crown and skull, sleeves, and the hem of a robe.
    static KING: Figure = figure(&[
        limb(&[(0, 0, 22, 12)], (12.0, 12.0), NECK),
        limb(&[(0, 12, 6, 10)], (6.0, 14.0), ARM),
        limb(&[(17, 12, 5, 10)], (17.0, 14.0), ARM),
        limb(&[(0, 23, 11, 8)], (8.5, 23.0), LEG),
        limb(&[(11, 23, 11, 8)], (13.5, 23.0), LEG),
    ]);
    // Head, tail, and a pair of legs at either end.
    static WOLF: Figure = figure(&[
        limb(&[(13, 0, 7, 6)], (14.0, 5.5), NECK),
        limb(&[(0, 3, 4, 4)], (3.5, 6.0), FREE),
        limb(&[(0, 10, 8, 2)], (5.0, 9.5), LEG),
        limb(&[(9, 10, 8, 2)], (12.5, 9.5), LEG),
    ]);
    static BOAR: Figure = figure(&[
        limb(&[(15, 1, 7, 9)], (15.0, 6.5), STIFF),
        limb(&[(0, 10, 8, 3)], (4.0, 10.0), LEG),
        limb(&[(11, 10, 7, 3)], (13.5, 10.0), LEG),
    ]);
    static CROW: Figure = Figure { frame: 2, parts: &[limb(&[(9, 0, 5, 4)], (10.0, 4.0), NECK), limb(&[(0, 4, 5, 3)], (5.0, 5.0), FREE)] };
    static LURKER: Figure = figure(&[
        limb(&[(15, 2, 7, 7)], (15.0, 7.0), (-0.3, 0.5)),
        limb(&[(0, 10, 5, 2)], (3.0, 10.0), LEG),
        limb(&[(13, 10, 6, 2)], (15.0, 10.0), LEG),
    ]);
    static SKATE: Figure = figure(&[limb(&[(0, 3, 5, 2)], (5.0, 4.5), FREE), limb(&[(18, 3, 8, 4)], (18.0, 4.5), (-0.8, 0.8))]);
    static TROLL: Figure = figure(&[
        limb(&[(7, 1, 13, 7)], (13.0, 8.0), NECK),
        limb(&[(0, 12, 5, 11), (5, 18, 1, 3)], (4.0, 13.0), ARM),
        limb(&[(19, 12, 9, 11)], (19.5, 13.0), ARM),
        limb(&[(5, 21, 8, 5)], (9.5, 21.0), LEG),
        limb(&[(13, 21, 9, 5)], (15.5, 21.0), LEG),
    ]);
    static WIGHT: Figure = figure(&[
        limb(&[(0, 0, 16, 8)], (7.5, 8.0), NECK),
        limb(&[(0, 11, 4, 5)], (3.5, 11.0), ARM),
        limb(&[(12, 10, 4, 5)], (12.0, 11.0), ARM),
        limb(&[(0, 16, 8, 4)], (6.0, 16.0), LEG),
        limb(&[(8, 16, 8, 4)], (9.5, 16.0), LEG),
    ]);
    static DEER: Figure = figure(&[
        limb(&[(11, 0, 11, 8)], (12.5, 8.0), (-1.0, 1.2)),
        limb(&[(0, 14, 7, 5)], (4.0, 13.5), LEG),
        limb(&[(9, 14, 7, 5)], (11.5, 13.5), LEG),
    ]);
    static REAVER: Figure = figure(&[
        limb(&[(0, 0, 16, 8)], (7.5, 8.0), NECK),
        limb(&[(0, 8, 4, 5)], (3.5, 9.5), ARM),
        limb(&[(10, 8, 6, 5)], (10.0, 9.5), ARM),
        limb(&[(0, 15, 8, 5)], (5.5, 15.5), LEG),
        limb(&[(8, 15, 8, 5)], (8.5, 15.5), LEG),
    ]);
    // Antlers and hood, sleeves, and a hem in two halves.
    static GRAVECALLER: Figure = figure(&[
        limb(&[(0, 0, 14, 9)], (7.0, 9.0), NECK),
        limb(&[(0, 10, 3, 4)], (2.5, 10.5), ARM),
        limb(&[(10, 10, 4, 4)], (10.5, 10.5), ARM),
        limb(&[(0, 15, 7, 3)], (5.0, 14.5), LEG),
        limb(&[(7, 15, 7, 3)], (8.5, 14.5), LEG),
    ]);
    static STALKER: Figure = figure(&[
        limb(&[(0, 0, 14, 5)], (6.0, 5.0), NECK),
        limb(&[(0, 6, 3, 5)], (3.0, 6.5), ARM),
        limb(&[(9, 6, 5, 4)], (9.0, 6.5), ARM),
        limb(&[(0, 12, 6, 4)], (4.5, 12.0), LEG),
        limb(&[(6, 12, 8, 4)], (7.5, 12.0), LEG),
    ]);
    static JUGGERNAUT: Figure = figure(&[
        limb(&[(21, 0, 11, 19)], (21.0, 12.0), STIFF),
        limb(&[(0, 19, 13, 8)], (8.0, 19.0), LEG),
        limb(&[(13, 19, 19, 8)], (19.0, 19.0), LEG),
    ]);
    static HARE: Figure = figure(&[limb(&[(6, 0, 6, 5)], (7.0, 5.5), NECK)]);
    Some(match f {
        Foe::Skeleton => &SKELETON,
        Foe::Archer => &ARCHER,
        Foe::Husk => &HUSK,
        Foe::Guard => &GUARD,
        Foe::Imp => &IMP,
        Foe::Bomber => &BOMBER,
        Foe::Brute => &BRUTE,
        Foe::Shaman => &SHAMAN,
        Foe::Frost => &FROST,
        Foe::Sporeling => &SPORELING,
        Foe::Spider => &SPIDER,
        Foe::Bat => &BAT,
        Foe::Golem => &GOLEM,
        Foe::Burrower => &BURROWER,
        Foe::Mimic => &MIMIC,
        Foe::Sentry => &SENTRY,
        Foe::Hound => &HOUND,
        Foe::Coil => &COIL,
        Foe::Scarab | Foe::Bird => &THING,
        Foe::Wolf => &WOLF,
        Foe::Boar => &BOAR,
        Foe::Crow => &CROW,
        Foe::Lurker => &LURKER,
        Foe::Skate => &SKATE,
        Foe::Troll => &TROLL,
        Foe::Wight => &WIGHT,
        Foe::Deer => &DEER,
        Foe::Hare => &HARE,
        Foe::Reaver => &REAVER,
        Foe::Gravecaller => &GRAVECALLER,
        Foe::Stalker => &STALKER,
        Foe::Juggernaut => &JUGGERNAUT,
        Foe::Warden => &WARDEN,
        Foe::Queen => &QUEEN,
        Foe::Smelter => &SMELTER,
        Foe::King => &KING,
        _ => return None,
    })
}

/// The same for the great ones, whose pictures are in `art_great.rs`.
fn great_of(f: Foe) -> Option<&'static Figure> {
    static SKELETON: Figure = figure(&[
        limb(&[(0, 0, 16, 9)], (8.5, 9.5), NECK),
        limb(&[(0, 9, 5, 8)], (4.5, 11.0), ARM),
        limb(&[(12, 9, 4, 8)], (12.0, 11.0), ARM),
        limb(&[(0, 17, 8, 5)], (6.5, 17.0), LEG),
        limb(&[(8, 17, 8, 5)], (10.0, 17.0), LEG),
    ]);
    static ARCHER: Figure = figure(&[
        limb(&[(0, 0, 14, 11)], (8.0, 11.0), NECK),
        limb(&[(0, 12, 4, 6)], (3.5, 13.0), ARM),
        limb(&[(10, 12, 4, 5)], (10.0, 13.0), ARM),
        limb(&[(0, 18, 8, 5)], (6.5, 18.0), LEG),
        limb(&[(8, 18, 6, 5)], (9.0, 18.0), LEG),
    ]);
    static HUSK: Figure = figure(&[
        limb(&[(0, 0, 16, 10)], (8.0, 10.0), NECK),
        limb(&[(0, 10, 4, 8)], (3.5, 12.0), ARM),
        limb(&[(12, 10, 4, 8)], (12.0, 12.0), ARM),
        limb(&[(0, 18, 7, 5)], (5.5, 18.0), LEG),
        limb(&[(7, 18, 9, 5)], (9.0, 18.0), LEG),
    ]);
    static GUARD: Figure = figure(&[
        limb(&[(0, 0, 16, 11)], (8.5, 11.0), NECK),
        limb(&[(0, 11, 5, 8)], (4.5, 13.0), ARM),
        limb(&[(12, 11, 4, 8)], (12.0, 13.0), ARM),
        limb(&[(0, 19, 8, 5)], (6.0, 19.0), LEG),
        limb(&[(8, 19, 8, 5)], (10.0, 19.0), LEG),
    ]);
    // Its arms take the wings with them; the last is its tail, on a leg.
    static IMP: Figure = figure(&[
        limb(&[(3, 0, 12, 9)], (8.5, 9.0), NECK),
        limb(&[(0, 5, 5, 12)], (4.5, 11.0), ARM),
        limb(&[(13, 5, 5, 9), (13, 14, 3, 3)], (13.0, 11.0), ARM),
        limb(&[(0, 17, 9, 5)], (7.0, 17.0), LEG),
        limb(&[(9, 17, 5, 5)], (10.0, 17.0), LEG),
        Part { of: &[(14, 14, 7, 8)], on: 5, at: (13.5, 20.5), bend: FREE },
    ]);
    static BOMBER: Figure = figure(&[
        limb(&[(3, 0, 14, 10)], (8.0, 10.0), NECK),
        limb(&[(13, 10, 4, 5)], (13.5, 11.5), ARM),
        limb(&[(0, 17, 9, 4)], (6.5, 17.0), LEG),
        limb(&[(9, 17, 8, 4)], (10.5, 17.0), LEG),
    ]);
    // One head and the other.
    static BRUTE: Figure = figure(&[
        limb(&[(5, 0, 8, 5)], (8.5, 5.5), NECK),
        limb(&[(13, 0, 8, 7)], (16.0, 7.0), NECK),
        limb(&[(0, 8, 5, 13)], (4.5, 11.0), ARM),
        limb(&[(20, 8, 4, 13)], (20.0, 11.0), ARM),
        limb(&[(0, 21, 13, 6)], (9.0, 21.0), LEG),
        limb(&[(13, 21, 11, 6)], (16.0, 21.0), LEG),
    ]);
    static SHAMAN: Figure = figure(&[
        limb(&[(0, 0, 16, 12)], (8.0, 12.0), NECK),
        limb(&[(0, 13, 4, 4)], (3.5, 14.0), ARM),
        limb(&[(12, 13, 4, 4)], (12.0, 14.0), ARM),
        limb(&[(0, 20, 8, 3)], (5.5, 20.0), LEG),
        limb(&[(8, 20, 8, 3)], (10.5, 20.0), LEG),
    ]);
    static FROST: Figure = figure(&[
        limb(&[(0, 0, 16, 12)], (7.5, 12.0), NECK),
        limb(&[(0, 12, 3, 5)], (2.5, 13.5), ARM),
        limb(&[(12, 12, 4, 5)], (12.0, 13.5), ARM),
        limb(&[(0, 19, 8, 5)], (5.0, 19.0), LEG),
        limb(&[(8, 19, 8, 5)], (10.0, 19.0), LEG),
    ]);
    static SPORELING: Figure = figure(&[limb(&[(0, 12, 25, 12)], (12.0, 12.0), (-0.9, 0.9))]);
    static SPIDER: Figure = figure(&[
        limb(&[(19, 4, 7, 8)], (19.0, 7.0), NECK),
        limb(&[(0, 0, 8, 3), (0, 3, 5, 12)], (5.0, 7.0), FREE),
        limb(&[(16, 0, 10, 3), (19, 3, 7, 1)], (17.5, 2.5), FREE),
        limb(&[(5, 11, 4, 4)], (6.5, 10.5), FREE),
        limb(&[(14, 12, 12, 3)], (15.0, 11.5), FREE),
    ]);
    static BAT: Figure = figure(&[limb(&[(0, 0, 8, 9)], (8.0, 6.0), FREE), limb(&[(17, 0, 8, 9)], (17.0, 6.0), FREE)]);
    static GOLEM: Figure = figure(&[
        limb(&[(7, 0, 10, 5)], (12.0, 5.0), NECK),
        limb(&[(0, 7, 5, 13)], (4.5, 9.5), ARM),
        limb(&[(20, 7, 5, 13)], (20.0, 9.5), ARM),
        limb(&[(0, 20, 12, 6)], (9.0, 20.0), LEG),
        limb(&[(12, 20, 13, 6)], (14.5, 20.0), LEG),
    ]);
    static BURROWER: Figure = figure(&[limb(&[(19, 0, 7, 15)], (19.0, 9.0), (-0.8, 0.8)), limb(&[(0, 0, 9, 15)], (9.0, 9.0), (-0.8, 0.8))]);
    static MIMIC: Figure = Figure { frame: 1, parts: &[limb(&[(0, 0, 26, 8)], (3.0, 8.0), (-0.9, 0.35))] };
    static SENTRY: Figure = Figure { frame: 1, parts: &[limb(&[(0, 8, 3, 5), (3, 9, 2, 4)], (3.0, 8.5), LEG), limb(&[(13, 8, 3, 5), (11, 9, 2, 4)], (13.0, 8.5), LEG)] };
    static HOUND: Figure = figure(&[
        limb(&[(14, 0, 11, 12)], (14.0, 7.0), NECK),
        limb(&[(0, 0, 3, 6)], (3.0, 6.0), FREE),
        limb(&[(0, 14, 6, 5)], (4.5, 14.0), LEG),
        limb(&[(13, 14, 12, 5)], (15.0, 14.0), LEG),
    ]);
    static COIL: Figure = figure(&[
        limb(&[(0, 6, 16, 10)], (7.5, 16.0), STIFF),
        Part { of: &[(0, 0, 16, 6)], on: 1, at: (7.5, 6.0), bend: STIFF },
        limb(&[(0, 25, 8, 3)], (5.0, 25.0), LEG),
        limb(&[(8, 25, 8, 3)], (10.5, 25.0), LEG),
    ]);
    static WOLF: Figure = figure(&[
        limb(&[(17, 0, 11, 9)], (17.5, 7.5), NECK),
        limb(&[(0, 5, 4, 4)], (4.0, 8.5), FREE),
        limb(&[(0, 13, 9, 5)], (5.0, 13.0), LEG),
        limb(&[(13, 13, 8, 5)], (16.0, 13.0), LEG),
    ]);
    static BOAR: Figure = figure(&[
        limb(&[(22, 4, 11, 12)], (22.0, 11.0), STIFF),
        limb(&[(0, 16, 9, 5)], (5.0, 16.0), LEG),
        limb(&[(15, 16, 8, 5)], (18.0, 16.0), LEG),
    ]);
    static CROW: Figure = Figure { frame: 2, parts: &[limb(&[(12, 0, 8, 6)], (13.0, 6.0), NECK), limb(&[(0, 9, 4, 3)], (4.0, 9.5), FREE)] };
    static LURKER: Figure = figure(&[
        limb(&[(18, 4, 14, 9)], (18.0, 9.0), (-0.3, 0.5)),
        limb(&[(0, 13, 7, 3)], (4.0, 12.5), LEG),
        limb(&[(17, 14, 11, 2)], (21.0, 13.5), LEG),
    ]);
    static SKATE: Figure = figure(&[limb(&[(0, 3, 5, 9)], (5.0, 7.0), FREE), limb(&[(23, 3, 11, 10)], (23.0, 8.0), (-0.8, 0.8))]);
    static TROLL: Figure = figure(&[
        limb(&[(11, 0, 13, 13)], (16.0, 13.0), NECK),
        limb(&[(0, 14, 4, 13)], (3.5, 15.0), ARM),
        limb(&[(23, 14, 5, 13)], (23.0, 15.0), ARM),
        limb(&[(5, 26, 8, 6)], (8.0, 26.0), LEG),
        limb(&[(15, 26, 8, 6)], (19.5, 26.0), LEG),
    ]);
    static WIGHT: Figure = figure(&[
        limb(&[(0, 0, 18, 12)], (9.0, 12.0), NECK),
        limb(&[(0, 12, 5, 10)], (4.5, 14.0), ARM),
        limb(&[(13, 12, 5, 8)], (13.0, 14.0), ARM),
        limb(&[(0, 22, 9, 5)], (7.0, 22.0), LEG),
        limb(&[(9, 22, 9, 5)], (11.0, 22.0), LEG),
    ]);
    Some(match f {
        Foe::Skeleton => &SKELETON,
        Foe::Archer => &ARCHER,
        Foe::Husk => &HUSK,
        Foe::Guard => &GUARD,
        Foe::Imp => &IMP,
        Foe::Bomber => &BOMBER,
        Foe::Brute => &BRUTE,
        Foe::Shaman => &SHAMAN,
        Foe::Frost => &FROST,
        Foe::Sporeling => &SPORELING,
        Foe::Spider => &SPIDER,
        Foe::Bat => &BAT,
        Foe::Golem => &GOLEM,
        Foe::Burrower => &BURROWER,
        Foe::Mimic => &MIMIC,
        Foe::Sentry => &SENTRY,
        Foe::Hound => &HOUND,
        Foe::Coil => &COIL,
        Foe::Wolf => &WOLF,
        Foe::Boar => &BOAR,
        Foe::Crow => &CROW,
        Foe::Lurker => &LURKER,
        Foe::Skate => &SKATE,
        Foe::Troll => &TROLL,
        Foe::Wight => &WIGHT,
        Foe::Scarab => &THING,
        _ => return None,
    })
}

impl Figure {
    /// The limb that a pixel of the picture belongs to.
    fn whose(&self, x: i32, y: i32) -> usize {
        let within = |b: &(i32, i32, i32, i32)| x >= b.0 && y >= b.1 && x < b.0 + b.2 && y < b.1 + b.3;
        self.parts.iter().position(|p| p.of.iter().any(within)).map_or(0, |i| i + 1)
    }

    /// Cuts a picture up, `scale` times as big and facing `face`. `stuff` gives
    /// the cell for a place and the light of its pixel, and whether it keeps
    /// the sprite's colour.
    pub(crate) fn cut(&self, pic: &Pic, face: f32, scale: f32, stuff: &dyn Fn(i32, i32, u8) -> (u16, bool)) -> (Vec<Cut>, Vec<Knot>) {
        let (w, h) = ((pic.w as f32 * scale) as i32, (pic.h as f32 * scale) as i32);
        let from = |x: i32, y: i32| ((((if face < 0.0 { w - 1 - x } else { x }) as f32 / scale) as i32).min(pic.w - 1), ((y as f32 / scale) as i32).min(pic.h - 1));
        let mut whose = vec![usize::MAX; (w * h) as usize];
        let mut boxes = vec![(w, h, -1, -1); self.parts.len() + 1];
        for i in 0..w * h {
            let (x, y) = (i % w, i / w);
            let (sx, sy) = from(x, y);
            if pic.px[(sy * pic.w + sx) as usize] >> 24 == 0 {
                continue;
            }
            let k = self.whose(sx, sy);
            whose[i as usize] = k;
            let b = &mut boxes[k];
            *b = (b.0.min(x), b.1.min(y), b.2.max(x), b.3.max(y));
        }
        let cuts = boxes.iter().enumerate().map(|(k, &(x0, y0, x1, y1))| {
            let (cw, ch) = ((x1 - x0 + 1).max(0), (y1 - y0 + 1).max(0));
            let mut c = Cut { w: cw, h: ch, cells: vec![0; (cw * ch) as usize], px: vec![0; (cw * ch) as usize], corner: (x0, y0) };
            for i in 0..cw * ch {
                let (x, y) = (x0 + i % cw, y0 + i / cw);
                if whose[(y * w + x) as usize] != k {
                    continue;
                }
                let (sx, sy) = from(x, y);
                let p = pic.px[(sy * pic.w + sx) as usize];
                let rgb = p.to_le_bytes();
                let light = (rgb[0] as u32 * 3 + rgb[1] as u32 * 5 + rgb[2] as u32 * 2) / 160;
                let (cell, kept) = stuff(x, y, light as u8);
                c.cells[i as usize] = cell;
                c.px[i as usize] = if kept { p } else { color((cell >> 8) as Mat, cell as u8) };
            }
            c
        });
        let knots = self.parts.iter().enumerate().map(|(i, p)| {
            let (x, y) = (p.at.0 * scale, p.at.1 * scale);
            let (at, bend) = if face < 0.0 { ((w as f32 - x, y), (-p.bend.1, -p.bend.0)) } else { ((x, y), p.bend) };
            Knot { a: p.on, b: i + 1, at, bend }
        });
        (cuts.collect(), knots.collect())
    }
}

/// How sudden a change of speed the joints of something made of this bear.
/// Dry bones come apart at a knock, and what was bolted together at a tap.
pub(crate) fn hold(m: Mat) -> f32 {
    match m {
        BRASS | COPPER | IRON | ORE => 90.0,
        BONE => 175.0,
        STONE | ICE => 190.0,
        LINEN | FUNGUS | WOOD | SANDSTONE => 300.0,
        _ => 460.0,
    }
}
