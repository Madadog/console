//! What those look like who live in the open: parts of cells, like all in
//! `figure.rs`.

use crate::cast::{blob, four, robed};
use crate::figure::*;
use crate::foes::Kind;
use crate::stuff::*;

const GREY: u32 = 0x6E7484;
const BRISTLE: u32 = 0x5A4030;
const COAL: u32 = 0x2A2834;
const MUD: u32 = 0x5C6A3A;
const DUNE: u32 = 0xC09A60;
const FAWN: u32 = 0xA87848;
const HAREY: u32 = 0xB49A78;
const HIDE: u32 = 0x7A94A0;
const GRAVE: u32 = 0x4A5A58;

/// Two wings, each made with its root on the left; `at` is where that is.
fn wings(out: &mut Vec<Part>, make: impl Fn() -> Make, at: [f32; 3], root: f32) {
    let wide = make().size()[0];
    out.push(make().turned().part(Role::WingL, [wide as f32, 0.5, root], [-at[0], at[1], at[2]]));
    out.push(make().part(Role::WingR, [0.0, 0.5, root], at));
}

pub fn beast(k: Kind) -> Figure {
    let fig = |parts: Vec<Part>, mat: Mat| Figure { parts, mat };
    match k {
        Kind::Wolf => {
            let body = Make::new(5, 5, 12).b([0, 1, 0], [5, 5, 6], GREY).b([1, 0, 0], [4, 5, 12], GREY).b([0, 1, 6], [5, 4, 12], dim(GREY, 0.9)).b([1, 4, 0], [4, 5, 11], dim(GREY, 0.65)).b([1, 0, 0], [4, 1, 9], 0xB8B4B0);
            let head = Make::new(5, 7, 8).b([0, 0, 3], [5, 5, 8], GREY).b([1, 0, 0], [4, 2, 3], 0xB8B4B0).b([1, 2, 1], [4, 3, 3], GREY).dot(2, 2, 0, INK).b([0, 5, 6], [1, 7, 8], dim(GREY, 0.65)).b([4, 5, 6], [5, 7, 8], dim(GREY, 0.65)).dot(0, 3, 3, 0xFFD040).dot(4, 3, 3, 0xFFD040).b([1, 4, 4], [4, 5, 8], dim(GREY, 0.7)).dot(1, 0, 0, BONES).dot(3, 0, 0, BONES);
            let tail = Make::new(2, 2, 7).b([0, 0, 0], [2, 2, 6], dim(GREY, 0.8)).b([0, 0, 5], [2, 2, 7], 0xB8B4B0);
            let mut p = vec![body.part(Role::Trunk, [2.5, 0.0, 6.0], [0.0, 4.0, 0.0]), head.part(Role::Head, [2.5, 1.0, 7.5], [0.0, 6.5, -5.0]), tail.part(Role::Cape, [1.0, 1.5, 0.0], [0.0, 8.0, 5.5])];
            four(&mut p, [1, 5, 2], (1.8, 4.2), dim(GREY, 0.85), 0xB8B4B0);
            fig(p, FLESH)
        }
        Kind::Boar => {
            let body = Make::new(7, 8, 13).b([0, 1, 1], [7, 6, 12], BRISTLE).b([1, 0, 0], [6, 7, 13], BRISTLE).b([3, 7, 0], [4, 8, 10], INK).b([2, 6, 0], [5, 7, 11], dim(BRISTLE, 0.6));
            let head = Make::new(7, 6, 8).b([1, 0, 3], [6, 6, 8], dim(BRISTLE, 0.9)).b([2, 0, 0], [5, 3, 3], 0xA87868).dot(2, 1, 0, INK).dot(4, 1, 0, INK).b([1, 1, 1], [2, 4, 2], BONES).b([5, 1, 1], [6, 4, 2], BONES).dot(1, 4, 3, 0xFF5040).dot(5, 4, 3, 0xFF5040).b([0, 5, 6], [1, 6, 8], BRISTLE).b([6, 5, 6], [7, 6, 8], BRISTLE);
            let tail = Make::new(1, 1, 3).b([0, 0, 0], [1, 1, 3], 0xA87868);
            let mut p = vec![body.part(Role::Trunk, [3.5, 0.0, 6.5], [0.0, 3.0, 0.5]), head.part(Role::Head, [3.5, 2.5, 7.5], [0.0, 6.0, -5.5]), tail.part(Role::Cape, [0.5, 0.5, 0.0], [0.0, 8.0, 6.5])];
            four(&mut p, [2, 4, 2], (2.4, 4.5), dim(BRISTLE, 0.7), INK);
            fig(p, FLESH)
        }
        Kind::Crow | Kind::Bird => {
            let crow = k == Kind::Crow;
            let (c, beak) = if crow { (COAL, 0x8A8478) } else { (0xC87848, 0xF0B040) };
            let s = if crow { 1.0 } else { 0.62 };
            let body = Make::new(4, 4, 9).b([0, 0, 1], [4, 4, 6], c).b([1, 1, 5], [3, 3, 9], dim(c, 0.8)).b([1, 0, 1], [3, 1, 5], if crow { dim(c, 1.4) } else { 0xF0E0C8 });
            let head = Make::new(3, 3, 5).b([0, 0, 2], [3, 3, 5], c).b([1, 0, 0], [2, 1, 2], beak).dot(0, 1, 2, 0xF0F0F0).dot(2, 1, 2, 0xF0F0F0);
            let wing = || Make::new(7, 1, 6).b([0, 0, 0], [5, 1, 5], dim(c, 0.9)).b([4, 0, 1], [7, 1, 6], dim(c, 0.7)).gone([5, 0, 3], [6, 1, 4]).gone([5, 0, 5], [6, 1, 6]);
            let mut p = vec![body.part(Role::Trunk, [2.0, 0.0, 4.0], [0.0, 1.6, 0.0]), head.part(Role::Head, [1.5, 0.0, 4.5], [0.0, 4.4, -2.0])];
            wings(&mut p, wing, [1.8, 5.2, -0.5], 2.0);
            four(&mut p, [1, 2, 1], (0.8, 0.0), beak, beak);
            for q in &mut p {
                (q.scale, q.joint) = (s, q.joint * s);
            }
            fig(p, FLESH)
        }
        Kind::Lurker => {
            // Mostly mouth.
            let body = blob(13, 8, 13, |_, x, y, z| if y < 2 { 0xA8A070 } else if (x * 5 + z * 3 + y) % 9 == 0 { dim(MUD, 0.6) } else { MUD });
            let head = Make::new(13, 4, 9).b([1, 0, 0], [12, 2, 9], MUD).b([2, 2, 2], [11, 3, 9], dim(MUD, 0.85)).b([1, 0, 0], [12, 1, 1], 0xC05A68).b([2, 2, 1], [5, 4, 4], MUD).b([8, 2, 1], [11, 4, 4], MUD).b([2, 3, 1], [5, 4, 2], 0xF0D040).b([8, 3, 1], [11, 4, 2], 0xF0D040).dot(3, 3, 1, INK).dot(9, 3, 1, INK);
            let mut p = vec![body.part(Role::Trunk, [6.5, 0.0, 6.5], [0.0, 0.5, 0.0]), head.part(Role::Head, [6.5, 0.0, 8.5], [0.0, 5.0, 2.0])];
            four(&mut p, [3, 2, 4], (5.5, 3.5), dim(MUD, 0.8), dim(MUD, 0.6));
            fig(p, FLESH)
        }
        Kind::Skate => {
            let body = Make::new(7, 4, 12).b([0, 1, 1], [7, 3, 9], DUNE).b([1, 0, 0], [6, 4, 10], DUNE).b([2, 0, 9], [5, 3, 12], DUNE).b([1, 0, 1], [6, 1, 9], 0xE8D8B0).b([3, 3, 1], [4, 4, 10], dim(DUNE, 0.6)).dot(1, 3, 1, INK).dot(5, 3, 1, INK).b([2, 0, 0], [5, 1, 1], INK);
            let fin = Make::new(1, 5, 5).b([0, 0, 0], [1, 2, 5], dim(DUNE, 0.7)).b([0, 2, 1], [1, 4, 5], dim(DUNE, 0.7)).b([0, 4, 3], [1, 5, 5], dim(DUNE, 0.7));
            let tail = Make::new(1, 1, 12).b([0, 0, 0], [1, 1, 10], dim(DUNE, 0.75)).b([0, 0, 9], [1, 1, 12], 0xB8D848);
            let wing = || Make::new(7, 1, 9).b([0, 0, 0], [3, 1, 9], DUNE).b([3, 0, 2], [5, 1, 8], dim(DUNE, 0.9)).b([5, 0, 4], [7, 1, 7], dim(DUNE, 0.7));
            let mut p = vec![body.part(Role::Trunk, [3.5, 0.0, 6.0], [0.0, 0.5, 0.0]), fin.part(Role::Head, [0.5, 0.0, 2.5], [0.0, 4.2, 0.0]), tail.part(Role::Cape, [0.5, 0.5, 0.0], [0.0, 2.0, 5.5])];
            wings(&mut p, wing, [3.0, 1.8, 0.0], 4.5);
            fig(p, FLESH)
        }
        Kind::Wisp => {
            let core = blob(6, 7, 6, |d, _, y, _| if d < 0.35 { 0xFFF4C0 } else if y > 4 { 0xFF7018 } else { 0xFFB030 });
            let tongue = Make::new(3, 6, 3).b([0, 0, 0], [3, 2, 3], 0xFF9020).b([1, 2, 0], [3, 4, 2], 0xFF6010).b([1, 4, 1], [2, 6, 2], 0xC83008);
            let face = Make::new(4, 2, 1).b([0, 0, 0], [1, 2, 1], INK).b([3, 0, 0], [4, 2, 1], INK);
            fig(vec![core.part(Role::Trunk, [3.0, 0.0, 3.0], [0.0, 0.5, 0.0]), tongue.part(Role::Cape, [1.5, 0.0, 1.5], [0.0, 6.5, 0.0]), face.part(Role::Head, [2.0, 0.0, 0.5], [0.0, 3.5, -3.0])], ASH)
        }
        Kind::Troll => {
            let b = Build { leg: [4, 8, 4], trunk: [11, 11, 7], arm: [4, 13, 4], head: [6, 6, 6] };
            let head = Make::new(6, 7, 7).b([0, 0, 1], [6, 6, 7], HIDE).b([2, 1, 0], [4, 4, 1], dim(HIDE, 0.8)).dot(1, 4, 1, 0xF0E060).dot(4, 4, 1, 0xF0E060).b([0, 5, 1], [6, 7, 7], 0xE0ECF4).b([0, 1, 1], [1, 3, 2], BONES).b([5, 1, 1], [6, 3, 2], BONES);
            let trunk = Make::new(11, 11, 7).b([0, 3, 0], [11, 11, 7], HIDE).b([1, 0, 0], [10, 4, 6], HIDE).b([3, 1, 0], [8, 8, 1], 0xA8BCC0).b([0, 8, 1], [11, 11, 7], 0xE0ECF4).b([1, 0, 0], [10, 2, 6], LEATHER);
            fig(folk(&b, dim(HIDE, 0.85), dim(HIDE, 0.6), trunk, HIDE, dim(HIDE, 0.6), head), FLESH)
        }
        Kind::Wight => {
            let b = Build { leg: [1, 6, 1], trunk: [6, 5, 3], arm: [1, 6, 1], head: [5, 5, 5] };
            let head = Make::new(5, 8, 5).b([0, 1, 0], [5, 5, 5], 0x9AA890).b([1, 0, 0], [4, 1, 4], 0x7A8870).b([1, 2, 0], [2, 4, 1], INK).b([3, 2, 0], [4, 4, 1], INK).dot(1, 3, 0, 0x70FFD0).dot(3, 3, 0, 0x70FFD0).b([0, 5, 0], [5, 6, 5], BRASS).dot(0, 6, 0, BRASS).dot(2, 6, 0, BRASS).dot(4, 6, 0, BRASS).dot(0, 6, 4, BRASS).dot(4, 6, 4, BRASS).gone([1, 5, 1], [4, 6, 4]);
            let trunk = Make::new(6, 5, 3).b([0, 0, 0], [6, 5, 3], GRAVE).b([2, 1, 0], [4, 5, 1], 0x9AA890).b([0, 4, 0], [6, 5, 3], BRASS);
            let mut p = robed(&b, dim(GRAVE, 0.85), dim(GRAVE, 0.5), trunk, 0x9AA890, 0x7A8870, head);
            p.push(Make::new(5, 20, 1).b([1, 4, 0], [4, 19, 1], 0x7A9A90).b([2, 4, 0], [3, 20, 1], 0xB8F0E0).b([0, 3, 0], [5, 4, 1], BRASS).b([2, 0, 0], [3, 3, 1], LEATHER).small(0.8, Role::Held, [2.5, 1.5, 0.5], grip(&b)));
            fig(p, BONE)
        }
        Kind::Deer => {
            let body = Make::new(5, 5, 12).b([0, 1, 0], [5, 5, 12], FAWN).b([1, 0, 1], [4, 1, 11], 0xE8D8B8).b([1, 1, 11], [4, 4, 12], 0xF0E8D8).dot(1, 4, 7, 0xE8D8B8).dot(3, 4, 5, 0xE8D8B8).dot(3, 4, 9, 0xE8D8B8).dot(1, 4, 3, 0xE8D8B8);
            let head = Make::new(9, 14, 8).b([3, 0, 5], [6, 6, 8], FAWN).b([3, 5, 2], [6, 9, 7], FAWN).b([3, 5, 0], [6, 7, 2], dim(FAWN, 0.8)).dot(4, 6, 0, INK).dot(3, 7, 2, INK).dot(5, 7, 2, INK)
                .b([2, 8, 5], [3, 9, 7], FAWN).b([6, 8, 5], [7, 9, 7], FAWN).b([2, 9, 6], [3, 12, 7], BONES).b([6, 9, 6], [7, 12, 7], BONES).b([1, 11, 6], [2, 14, 7], BONES).b([7, 11, 6], [8, 14, 7], BONES).b([2, 11, 4], [3, 12, 6], BONES).b([6, 11, 4], [7, 12, 6], BONES);
            let mut p = vec![body.part(Role::Trunk, [2.5, 0.0, 6.0], [0.0, 6.5, 0.0]), head.part(Role::Head, [4.5, 1.0, 7.0], [0.0, 9.5, -4.8])];
            four(&mut p, [1, 7, 1], (1.7, 4.8), dim(FAWN, 0.85), INK);
            fig(p, FLESH)
        }
        Kind::Hare => {
            let body = Make::new(4, 4, 6).b([0, 0, 0], [4, 3, 6], HAREY).b([0, 3, 2], [4, 4, 6], HAREY).b([1, 1, 5], [3, 3, 6], 0xF8F4EC);
            let head = Make::new(3, 7, 4).b([0, 0, 0], [3, 3, 4], HAREY).dot(1, 1, 0, 0xD88878).dot(0, 2, 0, INK).dot(2, 2, 0, INK).b([0, 3, 2], [1, 7, 3], HAREY).b([2, 3, 2], [3, 7, 3], HAREY);
            let mut p = vec![body.small(0.85, Role::Trunk, [2.0, 0.0, 3.0], [0.0, 0.8, 0.3]), head.small(0.85, Role::Head, [1.5, 0.0, 3.0], [0.0, 2.8, -1.8])];
            four(&mut p, [1, 1, 2], (1.2, 1.6), dim(HAREY, 0.8), dim(HAREY, 0.8));
            fig(p, FLESH)
        }
        _ => unreachable!(),
    }
}
