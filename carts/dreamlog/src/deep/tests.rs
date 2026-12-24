//! Each room is played by a search through the simulation itself. What it
//! finds is a list of buttons, frame by frame: so a room it gets through can
//! be got through, and the same list played again must do it again.

use super::*;
use std::collections::{BinaryHeap, HashMap, HashSet};

const NOTHING: Input = Input { dx: 0.0, dy: 0.0, act: false, still: false, hurry: false };
const Z: Input = Input { act: true, ..NOTHING };
const WAYS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Somebody at the buttons, and everything they have pressed.
#[derive(Clone)]
pub struct Hands {
    pub deep: Deep,
    pub pressed: Vec<Input>,
    room: usize,
}

impl Hands {
    pub fn new(which: usize, room: usize, gentle: bool) -> Hands {
        Hands { deep: Deep::new(which, room, gentle), pressed: Vec::new(), room }
    }
    fn press(&mut self, i: Input) -> &mut Self {
        if !self.over() {
            self.deep.update(i);
            self.pressed.push(i);
        }
        self
    }
    fn wait(&mut self, n: usize) -> &mut Self {
        (0..n).for_each(|_| {
            self.press(NOTHING);
        });
        self
    }
    fn through(&self) -> bool {
        self.deep.beaten || self.deep.room > self.room
    }
    fn over(&self) -> bool {
        self.through() || self.deep.lost > 0
    }
    fn tile(&self) -> (i32, i32) {
        at(self.deep.you().x, self.deep.you().y)
    }
    /// Walk to the middle of a tile beside you. False if you can't.
    fn step(&mut self, to: (i32, i32), hurry: bool) -> bool {
        let (x, y) = middle(to);
        for _ in 0..40 {
            let you = self.deep.you();
            let axis = |d: f32| if d.abs() < 1.6 { 0.0 } else { d.signum() };
            let (dx, dy) = (axis(x - you.x), axis(y - you.y));
            if (dx, dy) == (0.0, 0.0) || self.over() {
                break;
            }
            self.press(Input { dx, dy, hurry, ..NOTHING });
        }
        self.tile() == to && !self.over()
    }
    fn walk(&mut self, way: &[(i32, i32)], hurry: bool) -> bool {
        way.iter().all(|&t| self.step(t, hurry))
    }
}

/// The shortest way over tiles that are free, not counting where you are.
fn path(from: (i32, i32), to: (i32, i32), free: &dyn Fn(i32, i32) -> bool) -> Option<Vec<(i32, i32)>> {
    let far = field(to, &|x, y| (x, y) == from || free(x, y));
    let mut me = from;
    let mut way = Vec::new();
    if far[index(from)] == u16::MAX {
        return None;
    }
    while me != to {
        me = WAYS.iter().map(|d| (me.0 + d.0, me.1 + d.1)).filter(|t| t.0 >= 0 && t.1 >= 0 && t.0 < RW && t.1 < RH).min_by_key(|&t| far[index(t)])?;
        way.push(me);
    }
    Some(way)
}

/// Every room at once.
fn each(rooms: std::ops::Range<usize>, f: impl Fn(usize) + Sync) {
    std::thread::scope(|s| rooms.for_each(|r| { let f = &f; s.spawn(move || f(r)); }));
}

/// The same every time.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

// ------------------------------------------------------------- LOWER GROUND

fn dark(h: &Hands) -> &dark::Dark {
    let Area::Dark(d) = &h.deep.area else { panic!() };
    d
}

/// Every state is as good as another with everybody on the same tiles and
/// about as long to go; the quickest way to each goes on.
fn in_the_dark(room: usize) -> Option<Hands> {
    /// What it took to get here from the one before.
    struct From {
        before: usize,
        pressed: Vec<Input>,
    }
    type Key = ((i32, i32), bool, Option<u32>, u32, Vec<(bool, (i32, i32))>);
    let key = |d: &dark::Dark| -> Key {
        let coats = d.coats.iter().map(|c| (c.falls > 0, if c.falls > 0 { (0, 0) } else { ((c.body.x / 10.0) as i32, (c.body.y / 10.0) as i32) })).collect();
        (d.tile(), d.lit, d.left.map(|l| l / 20), if d.lit { d.still / 22 } else { (d.still > 6) as u32 + (d.since > 16) as u32 * 2 }, coats)
    };
    let mut seen: HashSet<Key> = HashSet::new();
    let mut from: Vec<From> = vec![From { before: 0, pressed: vec![] }];
    let mut open: HashMap<usize, Hands> = HashMap::from([(0, Hands::new(0, room, false))]);
    let mut heap = BinaryHeap::from([(0i64, 0usize)]);
    while let Some((cost, i)) = heap.pop() {
        let h = open.remove(&i).unwrap();
        if !seen.insert(key(dark(&h))) {
            continue;
        }
        let me = h.tile();
        let mut next = Vec::new();
        for (dx, dy) in WAYS {
            for hurry in [false, true] {
                let mut n = h.clone();
                if n.step((me.0 + dx, me.1 + dy), hurry) || n.through() {
                    next.push(n);
                }
            }
        }
        let mut n = h.clone();
        n.wait(30);
        next.push(n);
        // Only a press that does something: a button has to come up first.
        if !dark(&h).lit {
            let mut n = h.clone();
            n.press(Z);
            next.push(n);
        }
        for mut n in next {
            if n.deep.lost > 0 || !n.through() && seen.contains(&key(dark(&n))) {
                continue;
            }
            let pressed = std::mem::take(&mut n.pressed);
            let cost = cost - pressed.len() as i64;
            let done = n.through();
            from.push(From { before: i, pressed });
            if done {
                let mut way = vec![];
                let mut at = from.len() - 1;
                while at != 0 {
                    way.push(at);
                    at = from[at].before;
                }
                let mut again = Hands::new(0, room, false);
                for i in way.into_iter().rev().flat_map(|i| from[i].pressed.clone()) {
                    again.press(i);
                }
                assert!(again.through(), "the same buttons should do the same");
                return Some(again);
            }
            heap.push((cost, from.len() - 1));
            open.insert(from.len() - 1, n);
        }
    }
    let mut tiles: Vec<_> = seen.iter().map(|k| k.0).collect();
    tiles.sort();
    tiles.dedup();
    println!("dark {room}: only ever got to {tiles:?}");
    None
}

fn changes(h: &Hands, which: usize, room: usize) -> usize {
    let mut d = Deep::new(which, room, false);
    h.pressed.iter().map(|&i| { d.update(i); d.events.iter().filter(|e| matches!(e, Event::LightOn | Event::LightOff)).count() }).sum()
}

#[test]
fn lower_ground_can_be_got_through() {
    each(0..dark::ROOMS.len(), |room| {
        let h = in_the_dark(room);
        match &h {
            Some(h) => println!("dark {room}: {:.1}s, {} changes of light", h.pressed.len() as f32 / 60.0, changes(h, 0, room)),
            None => println!("dark {room}: NO WAY"),
        }
        assert!(h.is_some(), "room {room}");
    });
}

// ------------------------------------------------------------- THE EXCHANGE

/// Whether you can step on to a tile with nothing in your hand.
fn goes(e: &line::Exchange, from: (i32, i32), t: (i32, i32)) -> bool {
    let jack = |t: (i32, i32)| matches!(e.room.get(t.0, t.1), b'a'..=b'd' | b'j');
    let c = e.room.get(t.0, t.1);
    c != b'#' && (c != b'D' || e.plugged()) && (!e.laid(t) || jack(t) || jack(from) && (t.0 - from.0).abs() + (t.1 - from.1).abs() == 1)
}

fn line(h: &Hands) -> &line::Exchange {
    let Area::Line(e) = &h.deep.area else { panic!() };
    e
}

/// Every way from one tile to another of at most so many steps that touches
/// nothing twice, shortest first.
fn ways(from: (i32, i32), to: (i32, i32), most: usize, free: &dyn Fn(i32, i32) -> bool) -> Vec<Vec<(i32, i32)>> {
    fn go(way: &mut Vec<(i32, i32)>, to: (i32, i32), most: usize, far: &[u16], free: &dyn Fn(i32, i32) -> bool, out: &mut Vec<Vec<(i32, i32)>>) {
        let me = *way.last().unwrap();
        if me == to {
            out.push(way.clone());
            return;
        }
        for (dx, dy) in WAYS {
            let t = (me.0 + dx, me.1 + dy);
            if t.0 >= 0 && t.1 >= 0 && t.0 < RW && t.1 < RH && far[index(t)] != u16::MAX && way.len() + far[index(t)] as usize + 1 <= most && !way.contains(&t) && (t == to || free(t.0, t.1)) && out.len() < 3000 {
                way.push(t);
                go(way, to, most, far, free, out);
                way.pop();
            }
        }
    }
    let far = field(to, &|x, y| (x, y) == from || free(x, y));
    let mut out = Vec::new();
    go(&mut vec![from], to, most, &far, free, &mut out);
    out.sort_by_key(|w| w.len());
    out
}

/// Plug them in, in any order and by any way that leaves the rest possible.
/// `straight` always takes the shortest way there is.
fn plugged(h: &Hands, straight: bool, tried: &mut usize) -> Option<Hands> {
    let e = line(h);
    let floor = |x: i32, y: i32| matches!(e.room.get(x, y), b'.' | b'S' | b'E') || e.room.get(x, y) == b'D' && e.plugged();
    let any = |x: i32, y: i32| goes(e, h.tile(), (x, y));
    if e.plugged() {
        let mut n = h.clone();
        let way = path(n.tile(), e.room.find(b'E'), &any)?;
        n.walk(&way, false);
        return n.through().then_some(n);
    }
    *tried += 1;
    if *tried > 4000 {
        return None;
    }
    for kind in b'a'..=b'd' {
        let ends = e.room.all(kind);
        if ends.is_empty() || e.cords.iter().any(|c| c.kind == kind) {
            continue;
        }
        for (from, to) in [(ends[0], ends[1]), (ends[1], ends[0])] {
            let Some(there) = path(h.tile(), from, &any) else { continue };
            let clear = |x: i32, y: i32| floor(x, y) && !e.laid((x, y));
            for way in ways(from, to, e.most, &clear).into_iter().take(if straight { 1 } else { 60 }) {
                let mut n = h.clone();
                if n.walk(&there, false) && n.press(Z).walk(&way[1..], false) && line(&n).cords.len() == e.cords.len() + 1 {
                    if let Some(done) = plugged(&n, straight, tried) {
                        return Some(done);
                    }
                }
            }
        }
    }
    None
}

/// Lays a cord, wherever and whenever it can be done and leaves them less.
fn laid(h: &Hands, room: usize) -> usize {
    let mut d = Deep::new(1, room, h.deep.gentle);
    h.pressed.iter().map(|&i| { d.update(i); d.events.contains(&Event::PlugIn) as usize }).sum()
}

fn held(room: usize, seed: u64, gentle: bool) -> Option<Hands> {
    let mut dice = Dice(seed * 7919 + 11);
    let mut h = Hands::new(1, room, gentle);
    let mut fails = 0;
    while !h.through() {
        let e = line(&h).clone();
        let free = |x: i32, y: i32| matches!(e.room.get(x, y), b'.' | b'S' | b'T') && !e.laid((x, y));
        let jacks: Vec<_> = e.room.all(b'j').into_iter().filter(|&j| !e.laid(j)).collect();
        let mut best: Option<(usize, Hands)> = None;
        for _ in 0..60 {
            let (a, b) = (jacks[dice.roll(jacks.len())], jacks[dice.roll(jacks.len())]);
            let mut n = h.clone();
            n.wait(dice.roll(8) * 12);
            let any = |x: i32, y: i32| goes(&e, n.tile(), (x, y));
            let Some(there) = path(n.tile(), a, &any).filter(|_| a != b) else { continue };
            if !n.walk(&there, true) {
                continue;
            }
            n.press(Z).wait(dice.roll(4) * 15);
            let Some(way) = path(a, b, &free).filter(|w| w.len() < e.most) else { continue };
            n.walk(&way, true);
            n.wait(1);
            if line(&n).held > 0 {
                n.wait(line::HELD as usize + 2);
            }
            if n.deep.lost > 0 || !n.through() && line(&n).cords.len() == e.cords.len() {
                continue;
            }
            let left = if n.through() { 0 } else { line(&n).space };
            if left < e.space && best.as_ref().is_none_or(|b| left < b.0) {
                best = Some((left, n));
            }
        }
        match best {
            Some((_, n)) => h = n,
            None => {
                fails += 1;
                h.wait(25);
                if fails > 12 || h.deep.lost > 0 {
                    return None;
                }
            }
        }
    }
    Some(h)
}

#[test]
fn the_exchange_can_be_got_through() {
    for room in 0..BEFORE[1] {
        let h = plugged(&Hands::new(1, room, false), false, &mut 0);
        println!("line {room}: {:?}s; straight {}", h.as_ref().map(|h| h.pressed.len() as f32 / 60.0), plugged(&Hands::new(1, room, false), true, &mut 0).is_some());
        assert!(h.is_some(), "room {room}");
    }
    each(BEFORE[1]..line::ROOMS.len(), |room| {
        let done: Vec<_> = (1..=6).filter_map(|s| held(room, s, false)).collect();
        println!("line {room}: {} of 6, {:?}", done.len(), done.iter().map(|h| (h.pressed.len() / 60, laid(h, room))).collect::<Vec<_>>());
        assert!(!done.is_empty(), "room {room}");
    });
}

// --------------------------------------------------------------- TRIPLICATE

fn copies(h: &Hands) -> &copies::Copies {
    let Area::Copies(c) = &h.deep.area else { panic!() };
    c
}

/// One sheet: these places in turn, with a wait at each.
fn sheet(h: &mut Hands, stops: &[((i32, i32), usize)]) -> bool {
    for &(to, wait) in stops {
        // Doors open and shut, so look again at every tile.
        for _ in 0..90 {
            let c = copies(h).clone();
            if h.tile() == to || h.over() {
                break;
            }
            let free = |x: i32, y: i32| match c.room.get(x, y) {
                b'#' => false,
                d @ b'5'..=b'8' => c.open(d),
                _ => true,
            };
            match path(h.tile(), to, &free) {
                Some(w) => { h.step(w[0], true); }
                None if c.clock == 0 => {
                    // Nothing runs until you do.
                    h.press(Input { dy: -1.0, ..NOTHING });
                }
                None => { h.wait(12); }
            }
        }
        if h.tile() != to && !h.over() {
            return false;
        }
        h.wait(wait);
    }
    true
}

fn in_triplicate(room: usize, tries: usize, gentle: bool) -> Option<Hands> {
    let mut dice = Dice(room as u64 + 5);
    let start = Hands::new(2, room, gentle);
    let r = copies(&start).room.clone();
    let plates: Vec<_> = (b'1'..=b'4').flat_map(|p| r.all(p)).collect();
    let boxes = r.all(b'X');
    let floor: Vec<_> = r.all(b'.');
    for _ in 0..tries {
        let mut h = start.clone();
        if boxes.is_empty() {
            for n in 0..3 {
                let mut stops: Vec<_> = (0..1 + dice.roll(2)).map(|_| (plates[dice.roll(plates.len())], dice.roll(6) * 60)).collect();
                if n == 2 {
                    stops = if dice.roll(2) == 0 { vec![] } else { vec![stops[0]] };
                    stops.push((r.find(b'E'), 0));
                }
                if !sheet(&mut h, &stops) {
                    break;
                }
                if h.through() {
                    return Some(h);
                }
                h.press(Z);
            }
        } else {
            let mut order = boxes.clone();
            for i in 0..3 {
                order.swap(i, dice.roll(3));
            }
            for b in order {
                let mut stops = Vec::new();
                if dice.roll(3) > 0 {
                    stops.push((floor[dice.roll(floor.len())], dice.roll(3) * 20));
                }
                stops.push((b, 0));
                if !sheet(&mut h, &stops) {
                    break;
                }
                if copies(&h).number() < 2 {
                    h.press(Z);
                } else {
                    h.wait(copies::TO_SIGN as usize + 400);
                }
            }
            if h.through() {
                return Some(h);
            }
        }
    }
    None
}

#[test]
fn triplicate_can_be_got_through() {
    each(0..copies::ROOMS.len(), |room| {
        let h = in_triplicate(room, 20_000, false);
        println!("copies {room}: {:?}s", h.as_ref().map(|h| h.pressed.len() as f32 / 60.0));
        assert!(h.is_some(), "room {room}");
    });
}

/// Not a test: looks for places to put the jacks where taking the shortest
/// way each time doesn't work and something else does.
/// `cargo test -p dreamlog --release jacks -- --ignored --nocapture`
#[test]
#[ignore]
fn jacks() {
    let sets: [(Rows, usize, &[u8]); 2] = [
                (line::ROOMS[2], 26, b"abc"),
        (line::ROOMS[3], 22, b"abcd"),
    ];
    each(0..2, |n| {
        let (rows, _, kinds) = sets[n];
        let mut dice = Dice(n as u64 * 31 + 77);
        let bare: Vec<String> = rows.iter().map(|r| r.replace(['a', 'b', 'c', 'd'], ".")).collect();
        let r = Room::read(&std::array::from_fn(|i| &*bare[i].clone().leak()));
        // At the ends of things: with a wall on at least two sides.
        let spots: Vec<_> = r.all(b'.').into_iter().filter(|t| t.0 < 15 && WAYS.iter().filter(|d| r.get(t.0 + d.0, t.1 + d.1) == b'#').count() >= 1).collect();
        let mut found: Vec<(usize, Vec<String>)> = vec![];
        let from = std::time::Instant::now();
        while from.elapsed().as_secs() < 40 {
            let mut g: Vec<Vec<u8>> = bare.iter().map(|r| r.clone().into_bytes()).collect();
            for &k in kinds {
                for _ in 0..2 {
                    let t = spots[dice.roll(spots.len())];
                    g[t.1 as usize][t.0 as usize] = k;
                }
            }
            if kinds.iter().any(|k| g.iter().flatten().filter(|c| *c == k).count() != 2) {
                continue;
            }
            let rows: Vec<String> = g.into_iter().map(|r| String::from_utf8(r).unwrap()).collect();
            let mut h = Hands::new(1, n + 2, false);
            let made = Room::read(&std::array::from_fn(|i| &*rows[i].clone().leak()));
            h.deep.area = Area::Line(line::Exchange::new(made, n + 2, false));
            if plugged(&h, true, &mut 0).is_some() {
                continue;
            }
            let mut tried = 0;
            if plugged(&h, false, &mut tried).is_some() {
                found.push((tried, rows));
            }
        }
        found.sort_by_key(|f| std::cmp::Reverse(f.0));
        for (t, rows) in found.iter().take(3) {
            println!("set {n} of {}: tried {t}\n{}", found.len(), rows.join("\n"));
        }
    });
}

/// Not a test: writes down the buttons that get through each room, for a
/// program that plays the cart from outside. `DEEP_OUT` says where.
#[test]
#[ignore]
fn write_down_the_buttons() {
    let out = std::env::var("DEEP_OUT").expect("DEEP_OUT");
    let put = |which: usize, room: usize, h: Hands| {
        let line = |i: &Input| {
            let on = |b: bool, bit: u32| if b { bit } else { 0 };
            on(i.dx < 0.0, 1) | on(i.dx > 0.0, 2) | on(i.dy < 0.0, 4) | on(i.dy > 0.0, 8) | on(i.act, 16) | on(i.still, 32) | on(i.hurry, 64)
        };
        let s: Vec<String> = h.pressed.iter().map(|i| line(i).to_string()).collect();
        std::fs::write(format!("{out}/{which}-{room}.txt"), s.join("\n")).unwrap();
    };
    each(0..7, |room| {
        put(0, room, in_the_dark(room).unwrap());
        let start = Hands::new(1, room, false);
        put(1, room, if room < BEFORE[1] { plugged(&start, false, &mut 0).unwrap() } else { (1..=6).find_map(|s| held(room, s, false)).unwrap() });
        put(2, room, in_triplicate(room, 20_000, false).unwrap());
    });
}

/// Not knowing what to do: walk about, a bit at a time, never pressing.
#[test]
fn each_of_them_can_beat_you_and_what_it_costs() {
    for which in 0..3 {
        for gentle in [false, true] {
            let mut d = Deep::new(which, 5, gentle);
            let mut dice = Dice(7);
            let (mut dx, mut dy) = (0.0, 0.0);
            let mut frames = 0;
            // Gently, the last one crosses you out for as long as it likes.
            let never = which == 2 && gentle;
            while d.tries == 0 && !(never && frames == 60 * 60) {
                if frames % 40 == 0 {
                    (dx, dy) = [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0), (0.0, 0.0)][dice.roll(5)];
                }
                // A cord in the hand is what the second goes for, and only a
                // handed-in sheet makes the third anybody to look for.
                let act = which > 0 && frames % 97 == 0;
                d.update(Input { dx, dy, act, still: false, hurry: false });
                assert!(!d.beaten, "{which} beaten by accident");
                frames += 1;
                assert!(frames < 60 * 240, "{which}, gentle {gentle}: nothing happens to you");
            }
            println!("{which} gentle {gentle}: lost after {}s", frames / 60);
            assert_eq!(d.room, if gentle { 5 } else { BEFORE[which] });
        }
    }
}
