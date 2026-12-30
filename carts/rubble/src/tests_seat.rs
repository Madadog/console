//! A seat to play from, a few ticks at a time, for whoever can't watch sixty
//! pictures a second: `rubble/play.sh` passes orders in and tells what came of
//! them. And a ledger of where health goes and comes from on each layer.

use crate::bot::Bot;
use crate::gen::{Theme, LAST_FLOOR};
use crate::sim::*;
use crate::tape::{Move, Scribe, Tape};
use std::fmt::Write as _;
use std::io::Write as _;

/// Ticks before someone at the seat gets out of a blow that is being wound up:
/// about as fast as people are. The big ones are waited for a little longer.
const REFLEX: i32 = 14;

struct Seat {
    r: Run,
    /// Writes it all down, to be watched in the cart.
    tape: Scribe,
    /// Walks and swings for the longer orders.
    b: Bot,
    t: u32,
    hits: Vec<String>,
    lost: f32,
    healed: f32,
    /// Whether to stop when a boss wakes up.
    wary: bool,
}

impl Seat {
    /// The nearest foe that is up and about: its place, how far, and its number.
    fn foe(&self) -> Option<(f32, f32, f32, usize)> {
        let (x, y) = self.r.p.a.mid();
        let up = self.r.mobs.iter().enumerate().filter(|(_, m)| m.awake && !m.kind.tame() && !m.hidden());
        up.map(|(i, m)| (m.a.mid().0, m.a.mid().1, (m.a.mid().0 - x).hypot(m.a.mid().1 - y), i)).min_by(|a, b| a.2.total_cmp(&b.2))
    }

    fn boss_up(&self) -> bool {
        self.r.boss().is_some_and(|m| m.awake)
    }

    fn step(&mut self, i: &Input) {
        let was = self.r.p.hp;
        self.tape.tick(&self.r, i);
        self.r.tick(i);
        self.t += 1;
        let d = self.r.p.hp - was;
        self.healed += d.max(0.0);
        self.lost += (-d).max(0.0);
        // Not what drips away, as from fire.
        if d < -1.0 {
            let by = self.foe().map_or("nobody near".into(), |f| format!("{} {:.0} off, {:?}", self.r.mobs[f.3].kind.name(), f.2, self.r.mobs[f.3].act));
            self.hits.push(format!("  HURT {:.0} ({by})\n", -d));
        }
    }

    /// How things stand. Places are as seen from the player.
    fn tell(&mut self) -> String {
        let (r, p) = (&self.r, &self.r.p);
        let (x, y) = p.a.mid();
        let near = |(a, b): (f32, f32)| ((a - x).abs() < 240.0 && (b - y).abs() < 140.0).then_some((a - x, b - y));
        let state = if let State::Choose(_) = r.state { "Choose".into() } else { format!("{:?}", r.state) };
        let mut o = format!("[{}s] {state} HP {:.0}/{:.0} gold {} level {} ({}/{}) picks {} kills {}\n", self.t / 60, p.hp, p.max_hp, p.gold, p.level, p.xp, need(p.level), p.picks, r.kills);
        let _ = writeln!(o, "  layer {} {:?} {:?} {:?} at {x:.0},{y:.0} ground {} dodge in {} special in {}", r.depth, r.route.biome, r.route.twist, r.theme(), p.a.ground, p.dodge_wait, p.special_wait);
        let _ = writeln!(o, "  boons {:?} mods {:?} tools {:?} relics {:?} curses {}", p.boons, p.mods, p.tools, p.relics, p.curses);
        if p.status != Status::default() {
            let _ = writeln!(o, "  {:?}", p.status);
        }
        o.extend(self.hits.drain(..));
        for m in r.mobs.iter().filter(|m| !m.kind.tame()) {
            let Some((dx, dy)) = near(m.a.mid()) else { continue };
            let _ = writeln!(o, "  {}{} {dx:+.0},{dy:+.0} hp {:.0}/{:.0} {} {:?} for {}", m.elite.map_or(String::new(), |e| format!("{} ", e.name())), m.kind.name(), m.hp, m.max_hp, if m.awake { "AWAKE" } else { "idle" }, m.act, m.t);
        }
        for s in r.sites.iter().filter(|s| !s.used) {
            if let Some((dx, dy)) = near((s.x as f32, s.y as f32)) {
                let _ = writeln!(o, "  site {:?} {dx:+.0},{dy:+.0}", s.kind);
            }
        }
        for l in &r.loot {
            if let Some((dx, dy)) = near(l.1.mid()) {
                let _ = writeln!(o, "  loot {:?} {dx:+.0},{dy:+.0}", l.0);
            }
        }
        if let Some(t) = &r.trial {
            let _ = writeln!(o, "  TRIAL wave {}, {} coming", t.wave, t.coming.len());
        }
        if let State::Choose(k) = r.state {
            for (n, (c, p)) in k.cards.iter().zip(k.prices).enumerate() {
                let _ = writeln!(o, "  card {} {c:?} for {p:?}", n + 1);
            }
        }
        let _ = writeln!(o, "  (lost {:.0} and healed {:.0} so far)", self.lost, self.healed);
        o
    }

    /// Gets out of the way with a person's reflexes.
    fn dodge(&self, i: &mut Input) {
        let p = &self.r.p;
        let (x, y) = p.a.mid();
        for m in self.r.mobs.iter().filter(|m| m.awake && m.stun == 0) {
            let (dx, dy) = (m.a.mid().0 - x, m.a.mid().1 - y);
            let big = m.kind.is_boss() || m.a.h > 16;
            let (near, lag) = if big { (60.0, REFLEX + 10) } else { (36.0, REFLEX) };
            let side = match m.act {
                Act::Wind if dx.abs() < near && dy.abs() < 40.0 && m.t > lag => -dx.signum(),
                Act::Strike if dx.abs() < 30.0 && dy.abs() < 26.0 && m.t < 6 => -dx.signum(),
                // Through a charge, not away from it.
                Act::Charge if dx.abs() < 45.0 && dy.abs() < 40.0 && dx * m.a.vx < 0.0 => dx.signum(),
                _ => continue,
            };
            i.walk = side as i32;
            if p.dodge_wait == 0 {
                (i.dodge, i.attack) = (true, false);
            }
        }
        for s in self.r.shots.iter().filter(|s| s.foe && s.id & BACK == 0) {
            let (dx, dy, v) = (x - s.x, y - s.y, s.vx.hypot(s.vy).max(1.0));
            let (ahead, off) = ((dx * s.vx + dy * s.vy) / v, (dx * s.vy - dy * s.vx).abs() / v);
            if ahead > 0.0 && ahead < v * 0.15 && off < 12.0 {
                if p.dodge_wait == 0 {
                    (i.dodge, i.walk) = (true, if s.vx > 0.0 { -1 } else { 1 });
                } else {
                    i.jump = p.a.ground;
                }
            }
        }
    }

    /// Walks on towards the way out, or to a place, until there is something to
    /// see to. Returns why it stopped.
    fn walk(&mut self, to: Option<(i32, i32)>, secs: i32) -> &'static str {
        self.b.told = to;
        let (hp, depth) = (self.r.p.hp, self.r.depth);
        let room = |s: &Seat| s.r.room().map(|r| (r.x, r.y));
        let from = room(self);
        let mut why = "time is up";
        for k in 0..secs * 60 {
            if self.r.state != State::Play {
                why = "there is a choice, or an end";
                break;
            }
            self.b.look_round(&self.r);
            let mut i = Input { jump_held: true, ..Default::default() };
            self.b.travel(&self.r, &mut i);
            (i.enter, i.special, i.tool) = (false, false, false);
            self.step(&i);
            let (x, y) = self.r.p.a.mid();
            if to.is_some_and(|(gx, gy)| (x - gx as f32).abs() < 9.0 && (y + 7.0 - gy as f32).abs() < 14.0) {
                why = "there";
            } else if self.wary && self.boss_up() {
                why = "a BOSS is up";
            } else if self.foe().is_some_and(|f| f.2 < 125.0 && self.r.clear_line(x, y, f.0, f.1)) {
                why = "a foe";
            } else if self.r.p.hp < hp - 1.0 {
                why = "hurt";
            } else if to.is_none() && k > 30 && self.r.p.a.ground && (self.r.depth != depth || room(self) != from && self.r.theme() != Theme::Open) {
                why = "another room";
            } else {
                continue;
            }
            break;
        }
        self.b.told = None;
        why
    }

    /// Fights until nobody is left near, or health is under `low`: with dodges,
    /// or just walking up and swinging.
    fn fight(&mut self, deft: bool, secs: i32, low: f32) -> &'static str {
        let mut calm = 0;
        for _ in 0..secs * 60 {
            let near = self.foe().is_some_and(|f| f.2 < if self.r.mobs[f.3].kind.is_boss() { 400.0 } else { 170.0 });
            calm = if near || self.r.trial.is_some() { 0 } else { calm + 1 };
            if self.r.state != State::Play {
                return "there is a choice, or an end";
            } else if self.r.p.hp < low {
                return "health is LOW";
            } else if calm > 40 {
                return "nobody is left";
            } else if self.wary && self.boss_up() {
                return "a BOSS is up";
            }
            self.b.look_round(&self.r);
            (self.b.stuck, self.b.sharp) = (0, false);
            let mut i = Input { jump_held: true, ..Default::default() };
            self.b.fight(&self.r, &mut i);
            if deft {
                self.dodge(&mut i);
            }
            self.step(&i);
        }
        "time is up"
    }

    /// Walks and fights by turns until there is something to decide, and tells
    /// of every scrap on the way.
    fn roam(&mut self, secs: i32, low: f32) -> String {
        let (end, depth, was) = (self.t + secs as u32 * 60, self.r.depth, self.r.near_site());
        self.wary = !self.boss_up();
        let mut log = String::new();
        let why = loop {
            let (hp, kills) = (self.r.p.hp, self.r.kills);
            // So that it stops at shrines and trials too.
            self.b.sharp = true;
            self.walk(None, 3);
            if self.foe().is_some_and(|f| f.2 < 170.0) {
                self.fight(true, 12, low);
            }
            self.b.sharp = true;
            if self.r.kills > kills || self.r.p.hp < hp - 5.0 {
                let _ = write!(log, "\n  {}s: {} kills, {hp:.0} to {:.0} HP", self.t / 60, self.r.kills - kills, self.r.p.hp);
            }
            let site = self.r.near_site().filter(|&k| Some(k) != was && self.b.wants(&self.r, k));
            break match site {
                _ if self.r.state != State::Play => "there is a choice, or an end".into(),
                _ if self.r.p.hp < low => "health is LOW".into(),
                _ if self.r.depth != depth => "another LAYER".into(),
                _ if self.wary && self.boss_up() => "a BOSS is up".into(),
                Some(k) => format!("at a {:?}", self.r.sites[k].kind),
                _ if self.t >= end => "time is up".into(),
                _ => continue,
            };
        };
        self.wary = false;
        why + &log
    }

    /// Holds keys down for some ticks, and stops early when someone near is
    /// `mind` ticks into a wind-up, or charges.
    fn hold(&mut self, keys: &str, ticks: i32, at: Option<(f32, f32)>, mind: Option<i32>) -> &'static str {
        let has = |c: char| keys.contains(c);
        for k in 0..ticks {
            let (x, y) = self.r.p.a.mid();
            let due = |m: &Mob| m.act == Act::Wind && Some(m.t) == mind && (m.a.mid().0 - x).hypot(m.a.mid().1 - y) < 90.0 || m.act == Act::Charge && m.t == 1;
            if self.r.state != State::Play {
                return "there is a choice, or an end";
            } else if k > 0 && mind.is_some() && self.r.mobs.iter().any(due) {
                return "WIND-UP";
            }
            let aim = at.map(|(dx, dy)| (x + dx, y + dy)).or(self.foe().map(|f| (f.0, f.1)));
            let now = |c: char| k == 0 && has(c);
            self.step(&Input {
                hold: false,
                walk: has('R') as i32 - has('L') as i32,
                up: has('U'),
                down: has('D'),
                jump: now('J'),
                jump_held: has('J'),
                attack: has('A'),
                special: now('S'),
                dodge: now('V'),
                tool: now('T'),
                swap: now('W'),
                enter: now('E'),
                aim,
            });
        }
        "done"
    }

    fn order(&mut self, line: &str) -> String {
        let mut w: Vec<&str> = line.split_whitespace().collect();
        let mind = w.last().and_then(|s| s.strip_prefix('w')).and_then(|s| s.parse().ok());
        w.truncate(w.len() - mind.is_some() as usize);
        let n = |k: usize, or: i32| w.get(k).and_then(|s| s.parse::<i32>().ok()).unwrap_or(or);
        let (x, y) = self.r.p.a.mid();
        let why: String = match w[0] {
            "roam" => self.roam(n(1, 60), n(2, 30) as f32),
            "on" => self.walk(None, n(1, 20)).into(),
            "go" => self.walk(Some((x as i32 + n(1, 0), y as i32 + n(2, 7))), n(3, 12)).into(),
            "fight" | "mash" => self.fight(w[0] == "fight", n(1, 10), n(2, 0) as f32).into(),
            "hold" => {
                let at = (w.len() > 4).then(|| (n(3, 0) as f32, n(4, 0) as f32));
                self.hold(w.get(1).unwrap_or(&""), n(2, 20), at, mind).into()
            }
            "use" => self.hold("E", 1, None, None).into(),
            "take" => {
                let card = n(1, 1).clamp(1, 9) as usize - 1;
                self.tape.take(card);
                if self.r.choose(card) { "taken" } else { "can't have that" }.into()
            }
            "draught" => {
                self.tape.draught();
                self.r.draught().map_or_else(|e| e.to_lowercase(), |_| if self.r.buy_draught() { "bought".into() } else { "no".into() })
            }
            "leave" => {
                self.tape.leave();
                if self.r.leave() { "left" } else { "nothing to leave" }.into()
            }
            "look" => {
                crate::tests_rooms::snap(&self.r, w[1], n(2, 384), n(3, 216));
                "drawn".into()
            }
            _ => "no such order".into(),
        };
        format!("> {line}: {why}\n{}", self.tell())
    }
}

/// Reads orders from `$SEAT/in` as they come, and answers in `$SEAT/out`, until
/// one says `quit`. What was pressed goes to `$SEAT/tape`. Not to be run by hand: see `rubble/play.sh`.
#[test]
#[ignore]
fn seat() {
    let env = |k: &str| std::env::var(k).ok();
    let Some(dir) = env("SEAT") else { return };
    let num = |k: &str| env(k).and_then(|s| s.parse().ok()).unwrap_or(0);
    let (seed, class) = (num("SEED"), num("CLASS") as usize % CLASSES.len());
    let mut s = Seat { r: Run::new(seed, CLASSES[class]), tape: Scribe::new(seed, class), b: Bot::new(false), t: 0, hits: Vec::new(), lost: 0.0, healed: 0.0, wary: false };
    let mut out = std::fs::File::create(format!("{dir}/out")).unwrap();
    writeln!(out, "{}#0", s.tell()).unwrap();
    let mut done = 0;
    loop {
        let text = std::fs::read_to_string(format!("{dir}/in")).unwrap_or_default();
        // A line still being written has no end yet.
        for l in text.split_inclusive('\n').filter(|l| l.ends_with('\n')).skip(done) {
            done += 1;
            match l.trim() {
                "quit" => return,
                "" => writeln!(out, "#{done}").unwrap(),
                l => {
                    let told = s.order(l);
                    std::fs::write(format!("{dir}/tape"), &s.tape.bytes).unwrap();
                    writeln!(out, "{told}#{done}").unwrap();
                }
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

/// A run that was written down goes the same way again, and says so if not.
#[test]
fn a_tape_plays_the_same_run_again() {
    let mut s = Seat { r: Run::new(9, CLASSES[1]), tape: Scribe::new(9, 1), b: Bot::new(true), t: 0, hits: Vec::new(), lost: 0.0, healed: 0.0, wary: false };
    s.r.p.picks = 1;
    for o in ["draught", "hold RJ 20 30 -4", "use", "take 2", "hold LA 25", "use", "leave", "roam 12"] {
        s.order(o);
    }
    let end = |r: &Run| (r.p.a.mid(), r.p.hp, r.ticks, r.p.boons.clone(), r.kills);
    let play = |bytes: &[u8]| {
        let mut t = Tape::new(bytes).unwrap();
        let mut r = Run::new(t.seed, CLASSES[t.class]);
        r.p.picks = 1;
        while let Some(i) = t.input(&mut r) {
            r.tick(&i);
        }
        (end(&r), t.at, t.strayed)
    };
    assert_eq!(play(&s.tape.bytes), (end(&s.r), s.t, None));
    assert!(s.t > 400);
    let moves: Vec<Move> = Tape::new(&s.tape.bytes).unwrap().collect();
    assert_eq!(moves.iter().filter(|m| matches!(m, Move::Tick(_))).count(), s.t as usize);
    assert!(moves.contains(&Move::Take(1)) && moves.contains(&Move::Draught) && moves.contains(&Move::Leave));
    // From another seed it is another run.
    let mut other = s.tape.bytes.clone();
    other[0] = 10;
    assert!(play(&other).2.is_some());
}

/// Where health goes and comes from on each layer, for tuning: `SEEDS` runs of
/// each class by sharp bots that can die. Health is in whole bars, for each run
/// that got to the layer.
#[test]
#[ignore]
fn ledger() {
    let seeds: u32 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(3);
    const RUNS: usize = 0;
    const DIED: usize = 1;
    const TICKS: usize = 2;
    const KILLS: usize = 3;
    /// Health as a share, summed up over the ticks.
    const HEALTH: usize = 4;
    const WAY: usize = 5;
    const BOSS: usize = 6;
    const HITS: usize = 7;
    const STRUCK: usize = 8;
    /// Then what cards, levels, potions and fountains heal, and all the rest,
    /// which comes of fighting.
    const HEALED: usize = 9;
    const GOLD: usize = 14;
    const LEVEL: usize = 15;
    let jobs = std::sync::Mutex::new((0..seeds * CLASSES.len() as u32).collect::<Vec<_>>());
    let all = std::sync::Mutex::new([[0.0f32; 16]; LAST_FLOOR as usize + 1]);
    let one = |seed: u32, class: Class| {
        let mut sum = [[0.0f32; 16]; LAST_FLOOR as usize + 1];
        let (mut r, mut b) = (Run::new(seed, class), Bot::new(true));
        let (mut on, mut depth) = (0, 0);
        // Those who get lost are left there.
        while !matches!(r.state, State::Dead | State::Won) && r.depth <= LAST_FLOOR && on < 60 * 200 {
            on = if r.depth == depth { on + 1 } else { 0 };
            depth = r.depth;
            let used = |r: &Run| r.sites.iter().filter(|s| s.used).count();
            let (hp, level, kills, sites) = (r.p.hp, r.p.level, r.kills, used(&r));
            let (at_boss, playing) = (r.boss().is_some_and(|m| m.awake), r.state == State::Play);
            b.play(&mut r);
            let row = &mut sum[depth as usize];
            (row[RUNS], row[GOLD], row[LEVEL]) = (1.0, r.p.gold as f32, r.p.level as f32);
            row[DIED] = (r.state == State::Dead) as i32 as f32;
            row[KILLS] += (r.kills - kills) as f32;
            if playing {
                row[TICKS] += 1.0;
                row[HEALTH] += hp / r.p.max_hp;
            }
            let bars = (r.p.hp - hp) / r.p.max_hp;
            if bars < 0.0 {
                row[if at_boss { BOSS } else { WAY }] -= bars;
                // The rest is fire, poison and the like.
                if r.p.hp - hp < -1.5 {
                    row[HITS] += 1.0;
                    row[STRUCK] -= bars;
                }
            } else {
                let from = if !playing {
                    0
                } else if r.p.level > level {
                    1
                } else if !r.cues.contains(&Cue::Heal) {
                    4
                } else if used(&r) == sites {
                    2
                } else {
                    3
                };
                row[HEALED + from] += bars;
            }
        }
        sum
    };
    std::thread::scope(|s| {
        for _ in 0..4 {
            s.spawn(|| {
                while let Some(j) = { let next = jobs.lock().unwrap().pop(); next } {
                    let sum = one(j / CLASSES.len() as u32 * 2 + 1, CLASSES[j as usize % CLASSES.len()]);
                    for (a, b) in all.lock().unwrap().iter_mut().flatten().zip(sum.iter().flatten()) {
                        *a += b;
                    }
                }
            });
        }
    });
    println!("layer  runs | died  secs   kept  |   way  boss      |   n  each  | levels  cards potions fountains blows |  gold level");
    for (depth, a) in all.lock().unwrap().iter().enumerate().filter(|(_, a)| a[RUNS] > 0.0) {
        let each = |k: usize| a[k] / a[RUNS];
        let healed = |k: usize| each(HEALED + k);
        println!(
            "{depth:5} {:5} | {:4} {:5.0}   {:3.0}%  | {:5.2} {:5.2}      | {:4.1} {:4.0}% | {:6.2} {:6.2} {:7.2} {:9.2} {:5.2} | {:5.0} {:5.1}  {:.0} kills",
            a[RUNS], a[DIED], each(TICKS) / 60.0, 100.0 * a[HEALTH] / a[TICKS], each(WAY), each(BOSS), each(HITS), 100.0 * a[STRUCK] / a[HITS].max(1.0),
            healed(1), healed(0), healed(2), healed(3), healed(4), each(GOLD), each(LEVEL), each(KILLS)
        );
    }
}
