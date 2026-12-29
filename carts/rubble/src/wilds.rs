//! Who lives where in the open country. At first that follows from the seed
//! and the land alone: packs, herds and lone ones on the wild ground between
//! whatever people go there for. Later on others come along, one lot at a time
//! and never more than a land had at first, by night other ones than by day.

use crate::atlas::*;
use crate::gen::*;
use crate::lands::{lots, Lot, Mark};
use crate::ops::*;
use crate::sim::*;
use crate::sky::is_night;
use crate::{cells::*, haunts::MOUND};

/// A lot of them, how many there are, and how common they are.
pub(crate) struct Band {
    pub who: Foe,
    n: (i32, i32),
    pub weight: u32,
}

const fn band(who: Foe, least: i32, most: i32, weight: u32) -> Band {
    Band { who, n: (least, most), weight }
}

/// Who hunts in a land. The first of them is at home there, and always about.
pub(crate) fn hunters(land: Land) -> &'static [Band] {
    use Foe::*;
    match land {
        Land::Peaks => const { &[band(Troll, 1, 1, 4), band(Wolf, 2, 3, 4), band(Wolf, 4, 4, 1)] },
        Land::Barrows => const { &[band(Wight, 1, 1, 5), band(Crow, 3, 4, 3), band(Wolf, 2, 2, 1)] },
        Land::Wood => const { &[band(Wolf, 3, 3, 5), band(Boar, 1, 1, 3), band(Boar, 2, 2, 1)] },
        Land::Vale => const { &[band(Boar, 1, 1, 4), band(Crow, 2, 3, 3), band(Wolf, 2, 2, 1)] },
        Land::Mire => const { &[band(Lurker, 1, 1, 6), band(Slime, 2, 3, 2), band(Crow, 2, 3, 2)] },
        Land::Dunes => const { &[band(Skate, 1, 2, 6), band(Scarab, 4, 6, 2), band(Crow, 2, 3, 1)] },
        Land::Cinders => const { &[band(Wisp, 2, 3, 6), band(Imp, 1, 2, 2), band(Boar, 1, 1, 1)] },
    }
}

/// And who is hunted.
fn herds(land: Land) -> &'static [Band] {
    use Foe::*;
    match land {
        Land::Peaks => const { &[band(Hare, 1, 2, 3), band(Deer, 1, 2, 2), band(Bird, 2, 4, 2)] },
        Land::Barrows => const { &[band(Hare, 1, 3, 3), band(Bird, 2, 4, 2)] },
        Land::Wood => const { &[band(Deer, 2, 3, 4), band(Bird, 3, 5, 3), band(Hare, 1, 2, 1)] },
        Land::Vale => const { &[band(Deer, 2, 3, 3), band(Hare, 2, 3, 3), band(Bird, 3, 5, 3)] },
        Land::Mire => const { &[band(Bird, 3, 5, 4), band(Hare, 1, 1, 1)] },
        Land::Dunes => const { &[band(Hare, 1, 2, 3), band(Bird, 2, 3, 1)] },
        Land::Cinders => const { &[band(Hare, 1, 1, 2), band(Bird, 2, 3, 1)] },
    }
}

/// Who strays out of the way down into the daylight.
fn strays(land: Land) -> Foe {
    match land {
        Land::Peaks => Foe::Frost,
        Land::Barrows | Land::Vale => Foe::Skeleton,
        Land::Wood => Foe::Sporeling,
        Land::Mire => Foe::Slime,
        Land::Dunes => Foe::Husk,
        Land::Cinders => Foe::Imp,
    }
}

/// How far they keep from the places people go to, and from a way down.
const CLEAR: i32 = 205;
const DOOR: i32 = 120;
/// How far apart one lot is from the next, and how far from a land's edges.
const APART: i32 = 105;
const EDGE: i32 = 50;
/// Out of a hundred lots, how many hunt, at home and for each step in strength.
const HUNT: (usize, usize) = (55, 12);
/// Ticks between one chance for someone to come along and the next.
const WHILE: u32 = 1800;
/// How far off they come into view, or rather don't.
const OFFSTAGE: (i32, i32) = (218, 238);

/// Room to stand in, over the ground.
const HEAD: i32 = 15;

/// Whether a place in a land is wild, and not next to somewhere people go.
/// What people left long ago is wild again.
pub(crate) fn is_wild(lots: &[Lot], x: i32) -> bool {
    lots.iter().all(|l| {
        let off = (l.x - x).abs();
        match l.what {
            Mark::Stone | Mark::Village => off > CLEAR.max(l.half + 60),
            Mark::Mouth => off > DOOR,
            _ => l.what.dry() || off > l.half + 16,
        }
    })
}

/// Someone who lives in a land, and where along it.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) struct Dweller {
    pub who: Foe,
    pub elite: Option<Elite>,
    pub great: bool,
    pub x: i32,
}

/// Picks one of them by weight.
fn draw<'a>(from: &'a [Band], r: &mut Rng, fits: impl Fn(Foe) -> bool) -> Option<&'a Band> {
    let sum: u32 = from.iter().filter(|b| fits(b.who)).map(|b| b.weight).sum();
    let mut k = if sum == 0 { return None } else { r.range(0, sum as i32 - 1) as u32 };
    from.iter().filter(|b| fits(b.who)).find(|b| {
        let hit = k < b.weight;
        k = k.wrapping_sub(b.weight);
        hit
    })
}

/// Everyone who lives in a land when it is first seen.
pub(crate) fn dwellers(lay: &Lay) -> Vec<Dweller> {
    let (t, lots) = (lay.tract, lots(lay));
    let (x0, _, w, _) = t.bounds();
    let mut r = Rng::new(t.seed(lay.world) ^ 0x0F01C);
    let strong = strength(t);
    let mut all = Vec::new();
    let mut settle = |b: &Band, x: i32, r: &mut Rng| {
        for i in 0..r.range(b.n.0, b.n.1) {
            // Side by side, and the first may be one to look out for.
            let x = (x + (i + 1) / 2 * if i % 2 == 0 { 17 } else { -17 }).clamp(x0 + 20, x0 + w - 20);
            let grand = i == 0 && strong > 1 && matches!(b.who, Foe::Wolf | Foe::Boar | Foe::Troll) && r.chance(16);
            let elite = grand.then(|| [Elite::Swift, Elite::Armored, Elite::Vampiric][r.range(0, 2) as usize]);
            // Or a larger one, of whatever kind.
            let great = i == 0 && elite.is_none() && strong > 1 && crate::great::of(b.who).is_some() && r.chance(10 + 2 * strong as u32);
            if i == 0 || lots.iter().all(|l| l.what.dry() || (l.x - x).abs() > l.half + 8) {
                all.push(Dweller { who: b.who, elite, great, x });
            }
        }
    };
    // The places there are.
    let mut places: Vec<i32> = Vec::new();
    let mut x = x0 + EDGE + r.range(0, 60);
    while x < x0 + w - EDGE {
        if is_wild(&lots, x) {
            places.push(x);
        }
        x += APART + r.range(0, 40);
    }
    // Shuffled, so that the first of them can go to hunters.
    for i in (1..places.len()).rev() {
        places.swap(i, r.range(0, i as i32) as usize);
    }
    // A mound needs a place of its own.
    let bare = |x: i32| lots.iter().all(|l| (l.x - x).abs() > l.half + 2 * MOUND.0);
    if let Some(i) = places.iter().position(|&x| bare(x)) {
        places.swap(0, i);
    }
    let (hunters, herds) = (hunters(t.place()), herds(t.place()));
    let hunt = (places.len() * (HUNT.0 + HUNT.1 * (strong as usize - 1))).div_ceil(100);
    for (i, &x) in places.iter().enumerate() {
        let from = if i == 0 { &hunters[..1] } else if i < hunt { hunters } else { herds };
        if let Some(b) = draw(from, &mut r, |f| f != Foe::Wight || bare(x)) {
            settle(b, x, &mut r);
        }
    }
    // On the far side of the way down from the waystone, some that came up it.
    if let Some(m) = lots.iter().find(|l| l.what == Mark::Mouth) {
        let side = lots.iter().find(|l| matches!(l.what, Mark::Stone | Mark::Village)).map_or(1, |s| (m.x - s.x).signum());
        let x = m.x + side * (DOOR + r.range(8, 40));
        let n = r.range(0, 1 + (strong > 1) as i32);
        if is_wild(&lots, x) && x > x0 + 20 && x < x0 + w - 20 && n > 0 {
            settle(&band(strays(t.place()), n, n, 1), x, &mut r);
        }
    }
    // The mire's pools are where its own would lie in wait first of all.
    let calm = |x: i32| lots.iter().all(|l| !matches!(l.what, Mark::Stone | Mark::Village) || (l.x - x).abs() > CLEAR);
    for l in lots.iter().filter(|l| t.place() == Land::Mire && matches!(l.what, Mark::Pool | Mark::Boards)) {
        if calm(l.x) && (l.what == Mark::Boards || r.chance(45)) {
            all.push(Dweller { who: Foe::Lurker, elite: None, great: strong > 1 && r.chance(18), x: l.x + r.range(-l.half / 3, l.half / 3) });
        }
    }
    all
}

/// Puts those who live in a room's stretch of a land where they belong, with
/// a mound for whoever sleeps in one.
pub(crate) fn settle(f: &mut Floor, i: usize) {
    let Some(ground) = f.rooms[i].ops.iter().find_map(|o| if let Op::Land(g) = o { Some(g.clone()) } else { None }) else { return };
    let dwellers = dwellers(&f.lay);
    let room = &mut f.rooms[i];
    let (rx, ry) = (room.x * ROOM_W, room.y * ROOM_H);
    for mut d in dwellers {
        if matches!(d.who, Foe::Wight | Foe::Lurker) {
            // Those need level ground, for a mound or a pool.
            let slope = |x: i32| (ground.top(x - MOUND.0) - ground.top(x + MOUND.0)).abs();
            d.x = (-40..=40).step_by(4).map(|k| d.x + k).min_by_key(|&x| slope(x)).unwrap_or(d.x);
        }
        let top = [-MOUND.0, 0, MOUND.0].map(|k| ground.top(d.x + k));
        let top = if d.who == Foe::Wight { top[0].max(top[1]).max(top[2]) } else { top[1] };
        let (x, y) = (d.x - rx, top - ry);
        if d.who == Foe::Wight && (-40..ROOM_W + 40).contains(&x) && (0..ROOM_H + 30).contains(&y) {
            // Grass over earth, and a stone at its head.
            let stone = x - MOUND.0 - 5;
            let foot = ground.top(d.x - MOUND.0 - 3) - ry;
            room.ops.extend([
                Op::Rect(x - MOUND.0 + 1, y, 2 * MOUND.0 - 2, 6, CLAY),
                Op::Heap(x, y, MOUND.0, MOUND.1, MOSS),
                Op::Heap(x, y, MOUND.0 - 2, MOUND.1 - 2, CLAY),
                Op::Rect(stone, foot - 10, 5, 14, STONE),
                Op::Rect(stone + 1, foot - 11, 3, 1, STONE),
            ]);
        }
        // In the room its head is in.
        if (0..ROOM_W).contains(&x) && (HEAD..ROOM_H + HEAD).contains(&y) {
            let what = if d.great { Thing::Great(d.who) } else { d.elite.map_or(Thing::Foe(d.who), |e| Thing::Elite(d.who, e)) };
            room.put(what, x.clamp(6, ROOM_W - 6), y);
        }
    }
}

impl Run {
    /// Once in a while someone else comes into the land the player is in, out
    /// of sight. There are never more of them than there were at first, and a
    /// few more hunters by night. But whoever is wanted for a job comes along
    /// however many others there are.
    pub(crate) fn wander(&mut self) {
        let lay = self.world.floor.lay;
        if !self.ticks.is_multiple_of(WHILE) || lay.tract.depth > 0 || self.rng.chance(35) {
            return;
        }
        let (x0, y0, w, h) = lay.tract.bounds();
        let at_first = dwellers(&lay);
        let night = is_night(self.ticks);
        let here = |m: &&Mob| Tract::at(m.a.mid().0 as i32, m.a.mid().1 as i32) == Some(lay.tract);
        let (game, foes): (Vec<&Mob>, Vec<&Mob>) = self.mobs.iter().filter(here).partition(|m| m.kind.tame());
        let tame = at_first.iter().filter(|d| d.who.tame()).count();
        let (game, foes) = (game.len() < tame.max(3), foes.len() < at_first.len() - tame + if night { 3 } else { 0 });
        let land = lay.tract.place();
        const PACK: &[Band] = &[band(Foe::Wolf, 2, 3, 1)];
        let quarry = self.wanted();
        let from = match (night, game, foes) {
            _ if quarry.is_some() => hunters(land),
            // Packs go where it is neither too wet, too dry nor too hot.
            (true, _, true) if matches!(land, Land::Peaks | Land::Barrows | Land::Wood | Land::Vale) => PACK,
            (_, _, true) if !game || self.rng.chance(50) => hunters(land),
            (false, true, _) => herds(land),
            _ => return,
        };
        // A wight comes with its mound, or not at all.
        let Some((who, n)) = draw(from, &mut self.rng, |f| quarry.map_or(f != Foe::Wight, |q| f == q)).map(|b| (b.who, b.n)) else { return };
        let side = if self.rng.chance(50) { 1 } else { -1 };
        let (px, py) = self.p.a.mid();
        let x = px as i32 + side * self.rng.range(OFFSTAGE.0, OFFSTAGE.1);
        if x < x0 + 20 || x > x0 + w - 20 || !is_wild(&lots(&lay), x) {
            return;
        }
        for i in 0..self.rng.range(n.0, n.1) {
            let x = x as f32 - (side * i * 14) as f32;
            let g = &self.world.grid;
            let Some(y) = self.turf(x, py - 130.0, 0, 260).filter(|&y| y > y0 + 40 && y < y0 + h && g.holds(x as i32 - 10, y - 30, x as i32 + 10, y, 8)) else { continue };
            let large = i == 0 && self.grand_guest(strength(lay.tract));
            let make = if large { Mob::great } else { |k, d, x, y| Mob::new(k, None, d, x, y) };
            let mut m = make(who, strength(lay.tract), x, y as f32);
            // On a slope, the wide ones stand a little higher.
            let up = (1..8).find(|up| !m.a.hits(&self.world.grid, m.a.x as i32, m.a.y as i32 - up, m.a.w, m.a.h));
            let Some(up) = up.filter(|_| self.world.grid.mat(x as i32, y) != BEDROCK) else { continue };
            m.a.y -= (up - 1) as f32;
            // By night they come because someone is out there.
            m.awake = night && !who.tame();
            m.a.face = -side as f32;
            self.mobs.push(m);
        }
    }
}
