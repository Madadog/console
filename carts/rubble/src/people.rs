//! Who lives where: looks a finished room over, puts loose things where they
//! fit, and spends a budget of foes on it.

use crate::cells::*;
use crate::foes::kit;
use crate::gen::*;
use crate::great;
use crate::ops::*;

/// A finished room as painted, for finding places in it.
pub(crate) struct Scout {
    px: Vec<Mat>,
    /// Which of them stop someone walking.
    firm: Vec<bool>,
    /// Cells that can be got to from a door without breaking anything.
    open: Vec<bool>,
    x: i32,
    y: i32,
    /// Where the player arrives, from the corner of this room.
    start: (i32, i32),
    /// How far in from the left the way down is.
    gate: i32,
}

const AREA: usize = (ROOM_W * ROOM_H) as usize;

/// Somewhere to stand, by the middle of the bottom edge.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spot {
    pub x: i32,
    pub y: i32,
}

impl Scout {
    pub(crate) fn new(f: &Floor, i: usize) -> Scout {
        let mut px = vec![ROCK; AREA];
        f.paint_room(i, &mut Canvas { px: &mut px, x: 0, y: 0, w: ROOM_W, h: ROOM_H }, false);
        let room = &f.rooms[i];
        let stops: [bool; 256] = std::array::from_fn(|m| INFO.get(m).is_some_and(|i| matches!(i.kind, Kind::Solid | Kind::Powder | Kind::Body)) && !is_platform(m as Mat));
        let firm = px.iter().map(|&m| stops[m as usize]).collect();
        let mut s = Scout { px, firm, open: vec![false; AREA], x: room.x * ROOM_W, y: room.y * ROOM_H, start: (0, 0), gate: f.lay.gate.x };
        let (sx, sy) = f.start_pos();
        s.start = (sx - s.x, sy - s.y);
        // Flood from the doors and the open sides.
        let mut stack = Vec::new();
        for (d, x, y) in [(LEFT, 0, FLOOR - 8), (RIGHT, ROOM_W - 1, FLOOR - 8), (UP, 128, 0), (DOWN, 128, ROOM_H - 1)] {
            if (room.doors | room.open) & d != 0 {
                stack.push((x, y));
            }
        }
        while let Some((x, y)) = stack.pop() {
            let row = (y * ROOM_W) as usize;
            let free = |s: &Scout, x: i32| (0..ROOM_W).contains(&x) && !s.open[row + x as usize] && !s.firm[row + x as usize];
            if !free(&s, x) {
                continue;
            }
            // Take the whole run, then look for runs above and below it.
            let (mut a, mut b) = (x, x);
            while free(&s, a - 1) {
                a -= 1;
            }
            while free(&s, b + 1) {
                b += 1;
            }
            s.open[row + a as usize..=row + b as usize].fill(true);
            for ny in [y - 1, y + 1] {
                if !(0..ROOM_H).contains(&ny) {
                    continue;
                }
                let next = (ny * ROOM_W) as usize;
                let mut was = false;
                for x in a..=b {
                    let i = next + x as usize;
                    let is = !s.open[i] && !s.firm[i];
                    if is && !was {
                        stack.push((x, ny));
                    }
                    was = is;
                }
            }
        }
        s
    }

    /// The material at a place in the room; rock outside it.
    pub(crate) fn mat(&self, x: i32, y: i32) -> Mat {
        if (0..ROOM_W).contains(&x) && (0..ROOM_H).contains(&y) { self.px[(y * ROOM_W + x) as usize] } else { ROCK }
    }

    fn blocks(&self, x: i32, y: i32) -> bool {
        !(0..ROOM_W).contains(&x) || !(0..ROOM_H).contains(&y) || self.firm[(y * ROOM_W + x) as usize]
    }

    /// Notes that a loose thing takes up a box.
    fn mark(&mut self, x: i32, y: i32, w: i32, h: i32) {
        for y in y.max(0)..(y + h).min(ROOM_H) {
            for x in x.max(0)..(x + w).min(ROOM_W) {
                let i = (y * ROOM_W + x) as usize;
                (self.px[i], self.firm[i]) = (BODY, true);
            }
        }
    }

    /// Whether a box is free of anything solid.
    fn clear(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        (y..y + h).all(|y| (x..x + w).all(|x| !self.blocks(x, y)))
    }

    pub(crate) fn is_open(&self, x: i32, y: i32) -> bool {
        (0..ROOM_W).contains(&x) && (0..ROOM_H).contains(&y) && self.open[(y * ROOM_W + x) as usize]
    }

    /// Fits loose things to the room as it came out: props out of walls and
    /// off each other, chains from the ceiling that is there, and short
    /// enough to walk under.
    pub(crate) fn tidy(&mut self, room: &mut Room) {
        let mut things = std::mem::take(&mut room.things);
        // More than this many bodies would crowd the physics.
        let mut bodies = 0;
        things.retain_mut(|(t, wx, wy)| {
            let (x, y) = (*wx - self.x, *wy - self.y);
            match t {
                Thing::Prop(p) => {
                    let (w, h) = prop_size(*p);
                    let left = (x - w / 2).clamp(6, ROOM_W - 6 - w);
                    let Some(up) = (0..46).find(|up| self.clear(left, y - h - up, w, h)) else { return false };
                    bodies += 1;
                    if bodies > 9 && *p != Prop::Chest {
                        return false;
                    }
                    let top = y - h - up;
                    self.mark(left, top, w, h);
                    (*wx, *wy) = (self.x + left + w / 2, self.y + y - up);
                    true
                }
                Thing::Chain(len, load) => {
                    let (w, h) = match *load {
                        Load::Bare => (3, 0),
                        Load::Prop(p) => prop_size(p),
                        Load::Block(w, h, _) => (w, h),
                    };
                    // The ceiling right above, or below if this is inside it.
                    let holds = |s: &Scout, y: i32| info(s.mat(x, y)).kind == Kind::Solid && !matches!(s.mat(x, y), VINE | WEB) && !is_flimsy(s.mat(x, y));
                    let mut y = y;
                    while y < ROOM_H - 60 && holds(self, y) {
                        y += 1;
                    }
                    while y > 0 && !holds(self, y - 1) {
                        y -= 1;
                    }
                    if y < 8 {
                        return false;
                    }
                    // Down to whatever is under it. In a shaft without a
                    // floor it goes as far as it was made for.
                    let end = if room.open & DOWN != 0 { ROOM_H } else { FLOOR };
                    let free = |x: i32| (y..end).take_while(|&y| !self.blocks(x, y) && info(self.mat(x, y)).kind != Kind::Liquid).count() as i32;
                    let mut room_below = free(x).min(free(x - w / 2 + 1).max(1)).min(free(x + w / 2 - 1).max(1));
                    if y + room_below >= ROOM_H {
                        room_below = 999;
                    }
                    // Head room under a load; bare ones hang within reach.
                    let spare = if *load == Load::Bare { 16 } else { 26 };
                    *len = (*len).min(room_below - h - spare);
                    if *len < if *load == Load::Bare { 30 } else { 6 } {
                        return false;
                    }
                    if *load != Load::Bare {
                        bodies += 1;
                        self.mark(x - w / 2, y + *len, w, h);
                    }
                    *wy = self.y + y;
                    true
                }
                Thing::Upended(p) => {
                    let (w, h) = prop_size(*p);
                    let Some(down) = (0..46).find(|d| self.clear(x - w / 2, y + d, w, h)) else { return false };
                    bodies += 1;
                    self.mark(x - w / 2, y + down, w, h);
                    *wy = self.y + y + down;
                    true
                }
                Thing::Tether(len, p) => {
                    let (w, h) = prop_size(*p);
                    if !self.clear(x - w / 2, y - *len - h, w, *len + h - 2) {
                        return false;
                    }
                    bodies += 1;
                    self.mark(x - w / 2, y - *len - h, w, h);
                    true
                }
                Thing::Foe(_) | Thing::Site(_) | Thing::Tool(_) | Thing::Potion => {
                    let Some(up) = (0..46).find(|up| self.clear(x - 4, y - 12 - up, 8, 12)) else { return false };
                    *wy = self.y + y - up;
                    true
                }
                Thing::Torch => !self.blocks(x, y),
                _ => true,
            }
        });
        room.things = things;
    }

    /// Places to stand for something this big, that can be got to, away from
    /// liquids, doors and the shaft.
    pub(crate) fn spots(&self, room: &Room, w: i32, h: i32) -> Vec<Spot> {
        let mut v = Vec::new();
        for x in (20..ROOM_W - 16).step_by(6) {
            if room.doors & !room.open & LEFT != 0 && x < 52 || room.doors & !room.open & RIGHT != 0 && x > ROOM_W - 52 {
                continue;
            }
            if (room.doors | room.open) & (UP | DOWN) != 0 && (100..156).contains(&x) {
                continue;
            }
            // Nor under a press, or over a vent.
            if room.things.iter().any(|t| matches!(t.0, Thing::Gadget(_)) && (t.1 - self.x - x).abs() < 20) {
                continue;
            }
            for y in 30..FLOOR + 26 {
                let firm = |x: i32| self.blocks(x, y) && self.mat(x, y) != BODY || is_platform(self.mat(x, y)) && self.mat(x, y) != WEB && !is_plant(self.mat(x, y)) && !is_platform(self.mat(x, y - 1));
                if !firm(x) || self.blocks(x, y - 1) || !self.is_open(x, y - 2) {
                    continue;
                }
                let wet = |x: i32, y: i32| info(self.mat(x, y)).kind == Kind::Liquid;
                // Slopes are fine: a few cells of ground may stick into the box.
                if firm(x - w / 3) || firm(x + w / 3) || self.blocks(x - w / 3, y - 3) || self.blocks(x + w / 3, y - 3) {
                    if self.clear(x - w / 2, y - h, w, h - 5) && !wet(x, y - 1) && !wet(x, y - h) && !wet(x - w / 2, y - 1) && !wet(x + w / 2, y - 1) {
                        v.push(Spot { x, y });
                    }
                }
            }
        }
        v
    }

    /// Whether the ground is firm and flat for `half` cells to either side.
    fn level(&self, x: i32, y: i32, half: i32) -> bool {
        (x - half..=x + half).all(|x| self.blocks(x, y) && !self.blocks(x, y - 1))
    }

    /// Bits of ceiling with a drop below them.
    fn ceilings(&self, room: &Room) -> Vec<Spot> {
        let mut v = Vec::new();
        for x in (24..ROOM_W - 20).step_by(6) {
            if (room.doors | room.open) & UP != 0 && (96..160).contains(&x) {
                continue;
            }
            if let Some(y) = (14..100).find(|&y| self.mat(x, y) == EMPTY && self.blocks(x, y - 1)) {
                if self.is_open(x, y + 2) && self.clear(x - 7, y + 6, 14, 40) {
                    v.push(Spot { x, y });
                }
            }
        }
        v
    }
}

/// What a foe costs, the first floor it is met on, and how common it is in
/// each biome, in the order of `BIOMES`. One slime is worth two.
pub struct Cast {
    pub foe: Foe,
    pub cost: i32,
    pub from: i32,
    pub weight: [u32; 9],
}

const fn cast(foe: Foe, cost: i32, from: i32, weight: [u32; 9]) -> Cast {
    Cast { foe, cost, from, weight }
}

pub const CAST: [Cast; 26] = [
    //                                keep cave sunk fire bone ice fungal clock buried
    cast(Foe::Slime,     2, 1, [5, 3, 8, 1, 0, 3, 6, 1, 0]),
    cast(Foe::Skeleton,  3, 1, [8, 2, 4, 4, 8, 4, 1, 2, 4]),
    cast(Foe::Bat,       2, 1, [5, 8, 3, 3, 5, 4, 4, 2, 3]),
    cast(Foe::Archer,    4, 1, [4, 1, 3, 3, 5, 4, 0, 3, 3]),
    cast(Foe::Spider,    4, 1, [2, 8, 2, 0, 4, 1, 5, 2, 3]),
    cast(Foe::Imp,       4, 2, [2, 1, 0, 8, 1, 0, 1, 2, 0]),
    cast(Foe::Brute,     7, 2, [4, 3, 3, 4, 2, 4, 3, 3, 2]),
    cast(Foe::Guard,     6, 2, [5, 1, 4, 3, 3, 3, 0, 4, 3]),
    cast(Foe::Bomber,    5, 2, [2, 3, 0, 7, 0, 1, 2, 4, 1]),
    cast(Foe::Sporeling, 3, 2, [0, 2, 2, 0, 0, 0, 10, 0, 0]),
    cast(Foe::Frost,     5, 2, [0, 0, 2, 0, 0, 9, 0, 0, 0]),
    cast(Foe::Burrower,  5, 3, [0, 7, 1, 1, 2, 3, 4, 0, 3]),
    cast(Foe::Wraith,    6, 3, [2, 0, 3, 0, 9, 2, 1, 0, 3]),
    cast(Foe::Shaman,    6, 3, [2, 2, 3, 2, 3, 2, 3, 1, 3]),
    cast(Foe::Golem,     9, 4, [2, 4, 2, 5, 2, 4, 1, 6, 3]),
    cast(Foe::Sentry,    4, 1, [0, 0, 0, 2, 0, 0, 0, 8, 0]),
    cast(Foe::Hound,     4, 1, [0, 0, 0, 1, 0, 0, 0, 8, 0]),
    cast(Foe::Coil,      6, 2, [0, 0, 1, 0, 0, 0, 0, 7, 0]),
    cast(Foe::Scarab,    4, 1, [0, 1, 0, 0, 1, 0, 0, 0, 9]),
    cast(Foe::Husk,      4, 1, [0, 0, 0, 0, 2, 0, 0, 0, 8]),
    cast(Foe::Dervish,   6, 2, [0, 0, 0, 0, 0, 0, 0, 0, 6]),
    // Below the King.
    cast(Foe::Reaver,     11, 8, [6, 3, 4, 5, 4, 4, 2, 3, 4]),
    cast(Foe::Gazer,      10, 8, [3, 5, 5, 3, 4, 5, 5, 4, 3]),
    cast(Foe::Gravecaller, 11, 8, [4, 2, 4, 2, 8, 4, 3, 1, 6]),
    cast(Foe::Juggernaut, 15, 8, [4, 4, 2, 6, 3, 3, 2, 7, 3]),
    cast(Foe::Stalker,     9, 8, [3, 6, 4, 3, 3, 4, 6, 2, 4]),
];

/// Who is more at home in some rooms than in the rest of the floor.
fn at_home(t: Theme) -> Option<Foe> {
    Some(match t {
        Theme::Nest => Foe::Spider,
        Theme::Crypt => Foe::Skeleton,
        Theme::Vault | Theme::Armory => Foe::Guard,
        Theme::Forge => Foe::Imp,
        Theme::Magazine => Foe::Bomber,
        Theme::Fungus | Theme::Bog => Foe::Sporeling,
        Theme::Glacier => Foe::Frost,
        Theme::Mine => Foe::Burrower,
        Theme::Quarry => Foe::Golem,
        Theme::Chasm => Foe::Bat,
        Theme::Barracks => Foe::Archer,
        Theme::Library => Foe::Shaman,
        Theme::Flooded | Theme::Cistern => Foe::Slime,
        Theme::Works => Foe::Hound,
        Theme::Boiler => Foe::Sentry,
        Theme::Dynamo => Foe::Coil,
        Theme::Tomb => Foe::Husk,
        Theme::Sinkhole => Foe::Scarab,
        Theme::Colonnade => Foe::Dervish,
        Theme::Gaol => Foe::Guard,
        Theme::Tower => Foe::Archer,
        Theme::Seam => Foe::Burrower,
        Theme::Geode => Foe::Golem,
        Theme::Aqueduct | Theme::Sanctum => Foe::Slime,
        Theme::Silo => Foe::Bomber,
        Theme::Caldera => Foe::Imp,
        Theme::Niches => Foe::Skeleton,
        Theme::Nave => Foe::Wraith,
        Theme::Crevasse | Theme::Court => Foe::Frost,
        Theme::Roots => Foe::Sporeling,
        Theme::Comb => Foe::Spider,
        Theme::Clock => Foe::Sentry,
        Theme::Assembly => Foe::Hound,
        Theme::Pyramid | Theme::Street => Foe::Husk,
        _ => return None,
    })
}

/// Points of foes for a room: by floor, by how far in it lies, and by what
/// it is for.
pub fn budget(room: &Room, route: Route, depth: i32) -> i32 {
    let share = match room.theme {
        Theme::Start | Theme::Shop | Theme::Shrine | Theme::Arena | Theme::Trial | Theme::Open => return 0,
        Theme::Vault | Theme::Armory => 1.2,
        Theme::Rare => crate::rares::RARES[room.style as usize].foes(),
        Theme::Barracks | Theme::Nest => 1.25,
        // There is more to climb and to fall into in these, so fewer foes will do
        // until the player has some gear.
        t if depth < 4 && (Theme::Gaol as u8..=Theme::Street as u8).contains(&(t as u8)) => if room.open != 0 { 0.55 } else { 0.7 },
        // A hall is up to six rooms in one.
        Theme::Vast => 0.6,
        // The two halves of a big room are filled one by one.
        _ if room.open != 0 => 0.8,
        _ => 1.0,
    };
    let points = 3.0 + 4.2 * depth as f32 + 0.6 * room.dist.min(6) as f32;
    (points * share * route.twist.foe_number()) as i32
}

/// How likely a foe is to be an elite, in percent. Below the King no more so
/// than on his floor: what they drop would soon make up for all that is new.
pub fn elites(route: Route, depth: i32) -> u32 {
    let depth = depth.min(LAST_FLOOR);
    match route.twist {
        Twist::Proud => 100,
        _ if depth < 2 => 0,
        Twist::Rich => 10 + 6 * depth as u32,
        _ => 3 + 3 * depth as u32,
    }
}

/// Moves in the foes, and leaves a few things lying about.
pub(crate) fn people(r: &mut Rng, room: &mut Room, s: &mut Scout, route: Route, depth: i32, boss: bool, before_boss: bool) {
    let twist = route.twist;
    let any = |r: &mut Rng, v: &[Spot]| (!v.is_empty()).then(|| v[r.range(0, v.len() as i32 - 1) as usize]);
    if before_boss {
        // Something to drink before what comes next.
        let v: Vec<Spot> = s.spots(room, 26, 26).into_iter().filter(|p| s.level(p.x, p.y, 13)).collect();
        let low: Vec<Spot> = v.iter().copied().filter(|p| p.y > FLOOR - 12).collect();
        match any(r, &low).or_else(|| any(r, &v)) {
            Some(p) => room.put(Thing::Site(SiteKind::Fountain), p.x, p.y),
            None => room.put(Thing::Potion, 128, FLOOR - 20),
        }
    }
    if matches!(room.theme, Theme::Arena) || room.theme == Theme::Exit && boss {
        return;
    }
    // Nothing so high up that a chain is the only way to it.
    let small: Vec<Spot> = s.spots(room, 12, 16).into_iter().filter(|p| p.y > 78).collect();
    let (high, low): (Vec<Spot>, Vec<Spot>) = small.iter().partition(|p| p.y < 132);
    if room.theme != Theme::Start {
        if r.chance(18) {
            if let Some(p) = any(r, &small) {
                room.put(Thing::Potion, p.x, p.y);
            }
        }
        // About two tools a floor, sooner up high than underfoot.
        if r.chance(if room.on_path { 7 } else { 15 }) {
            if let Some(p) = any(r, &high).or_else(|| any(r, &low)) {
                room.put(Thing::Tool(any_tool(r)), p.x, p.y);
            }
        }
    }
    let mut left = budget(room, route, depth);
    let (sx, sy) = s.start;
    // Nobody waits in a coffin or a cell right by the start.
    let (x0, y0) = (s.x + sx, s.y + sy);
    room.things.retain(|t| !matches!(t.0, Thing::Foe(k) if k != Foe::Mimic && !k.is_boss()) || (t.1 - x0).abs() > 130 || (t.2 - y0).abs() > 90);
    if left == 0 {
        return;
    }
    let elite = |r: &mut Rng, f: Foe| {
        if r.chance(elites(route, depth)) { Thing::Elite(f, ELITES[r.range(0, ELITES.len() as i32 - 1) as usize]) } else { Thing::Foe(f) }
    };
    // Some chests have teeth.
    if depth > 1 && room.theme != Theme::Rare {
        for t in &mut room.things {
            let by_start = (t.1 - s.x - sx).abs() < 200 && (t.2 - s.y - sy).abs() < 90;
            if matches!(t.0, Thing::Prop(Prop::Chest)) && !by_start && r.chance(if room.theme == Theme::Vault { 15 } else { 30 }) {
                let (x, y) = (t.1 - s.x, t.2 - s.y);
                let large = r.chance(great::odds(twist, depth)) && s.clear(x - 12, y - 20, 24, 19);
                (t.0, left) = if large { (Thing::Great(Foe::Mimic), left - 6) } else { (Thing::Foe(Foe::Mimic), left - 3) };
            }
        }
    }
    if room.theme == Theme::Exit {
        // Someone minds the stairs.
        let f = if depth < 3 { Foe::Brute } else { Foe::Guard };
        let (x, g) = (if s.gate < 128 { 80 } else { 176 }, great::of(f).unwrap());
        let large = r.chance(2 * great::odds(twist, depth)) && s.clear(x - g.w / 2 - 1, FLOOR - g.h - 1, g.w + 2, g.h - 4);
        room.put(if large { Thing::Great(f) } else { elite(r, f) }, x, FLOOR);
        left -= if large { 9 } else { 5 };
    }
    let big = s.spots(room, 18, 28);
    let roof = s.ceilings(room);
    let (wide, tall) = if depth > LAST_FLOOR { (s.spots(room, 26, 28), s.spots(room, 14, 20)) } else { (Vec::new(), Vec::new()) };
    let home = at_home(room.theme);
    let mut taken: Vec<Spot> = Vec::new();
    // On the first floor there are never more than three of them.
    let most = if depth == 1 { 3 } else { 12 };
    for _ in 0..24 {
        if left < 2 || taken.len() >= most {
            break;
        }
        let weight = |c: &Cast| {
            if c.from > depth || c.cost > left + 1 {
                return 0;
            }
            // Those met first turn up less further down.
            let stale = if c.cost < 4 && depth > 3 { 2 } else { 1 };
            // Below the King, the others give way to these.
            let keen = if c.from > LAST_FLOOR { 3 } else { 1 };
            c.weight[route.biome as usize] * 2 * keen / stale + if home == Some(c.foe) { 9 } else { 0 }
        };
        let all: u32 = CAST.iter().map(weight).sum();
        if all == 0 {
            break;
        }
        let mut n = r.range(0, all as i32 - 1) as u32;
        let c = CAST.iter().find(|c| {
            let w = weight(c);
            let hit = n < w;
            n = n.wrapping_sub(if hit { 0 } else { w });
            hit
        });
        let Some(c) = c else { break };
        let k = kit(c.foe);
        // Now and then a larger one, for as much as two of the others.
        let large = great::of(c.foe).filter(|_| c.cost * 2 <= left + 2 && r.chance(great::odds(twist, depth)));
        // Everyone where they are at their best.
        let far = |p: &Spot| ((p.x - sx).abs() > 130 || (p.y - sy).abs() > 90) && taken.iter().all(|t| (t.x - p.x).abs() > 14 || (t.y - p.y).abs() > 30);
        let pick = |r: &mut Rng, v: &[Spot]| {
            let v: Vec<Spot> = v.iter().copied().filter(|p| far(p)).collect();
            any(r, &v)
        };
        let at = match c.foe {
            _ if let Some(g) = &large => match c.foe {
                Foe::Bat | Foe::Wraith => {
                    let p = Spot { x: r.range(44, 212), y: r.range(60, 104) };
                    (s.is_open(p.x, p.y) && s.clear(p.x - 13, p.y - g.h - 3, 26, g.h + 8) && far(&p)).then_some(p)
                }
                Foe::Spider | Foe::Sentry => pick(r, &roof).map(|p| Spot { x: p.x, y: p.y + g.h + 1 }).filter(|p| s.clear(p.x - g.w / 2 - 1, p.y - g.h + 3, g.w + 2, g.h)),
                _ => {
                    let v: Vec<Spot> = s.spots(room, g.w + 5, g.h + 3).into_iter().filter(|p| p.y > 78).collect();
                    pick(r, &v)
                }
            },
            Foe::Bat | Foe::Wraith | Foe::Gazer => {
                let p = Spot { x: r.range(40, 216), y: r.range(56, 100) };
                (s.is_open(p.x, p.y) && s.clear(p.x - 8, p.y - 16, 16, 20) && far(&p)).then_some(p)
            }
            Foe::Spider | Foe::Sentry => pick(r, &roof).map(|p| Spot { x: p.x, y: p.y + k.h + 1 }),
            Foe::Archer | Foe::Shaman => pick(r, &high).or_else(|| pick(r, &low)),
            Foe::Burrower => pick(r, &low),
            Foe::Guard => {
                // By a door, if there is one.
                let v: Vec<Spot> = big.iter().copied().filter(|p| p.y > 132 && (p.x < 76 || p.x > 180)).collect();
                pick(r, &v).or_else(|| pick(r, &big))
            }
            Foe::Brute | Foe::Golem | Foe::Reaver => pick(r, &big),
            Foe::Juggernaut => pick(r, &wide),
            Foe::Gravecaller => pick(r, &tall),
            _ => pick(r, &small),
        };
        let Some(p) = at else {
            // No place for one of these; try someone else.
            continue;
        };
        // Scarabs come by the handful: where the rest of them could go.
        let near: Vec<Spot> = small.iter().copied().filter(|q| c.foe == Foe::Scarab && q.x != p.x && (q.x - p.x).abs() < 44 && (q.y - p.y).abs() < 24 && far(q)).collect();
        taken.push(p);
        let t = if large.is_some() { Thing::Great(c.foe) } else { elite(r, c.foe) };
        left -= if matches!(t, Thing::Elite(..) | Thing::Great(_)) && twist != Twist::Proud { c.cost * 2 } else { c.cost };
        room.put(t, p.x, p.y);
        if c.foe == Foe::Scarab {
            for i in 0..r.range(2, 4) {
                let q = any(r, &near).unwrap_or(Spot { x: p.x + i * 4 - 4, y: p.y });
                room.put(Thing::Foe(c.foe), q.x, q.y);
            }
        }
    }
}
