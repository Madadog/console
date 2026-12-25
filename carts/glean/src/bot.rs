//! A player made of rules of thumb and a short look ahead. The tests use it
//! to play whole runs, and the main menu's demo (B) lets you watch it.

use crate::sim::*;

/// Holds every skill down, and in a fight weighs a few moments ahead where
/// each way it could walk (or use its ability) would leave it: clear of
/// shots, blasts, beams and lunges, out of the pack, out of the corners,
/// and near enough to hit back. Between fights it takes caches and walks the floor:
/// every room, the shop when it can pay, then the stairs.
pub fn input(s: &Sim) -> Input {
    let mut inp = Input { cast: [true; MAX_SLOTS], ..Default::default() };
    let go = match s.phase {
        Phase::Cleared => walk_to(s, centre()),
        Phase::Open => {
            inp.warp = warp(s);
            walk_to(s, errand(s))
        }
        _ => {
            let (go, ability) = fight(s);
            inp.ability = ability;
            go
        }
    };
    // Nothing to hit: hands off, or a rush carries it off the shop's shelf.
    if s.enemies.is_empty() {
        inp.cast = [false; MAX_SLOTS];
    }
    let go = go.norm();
    inp.mx = go.x;
    inp.my = go.y;
    inp
}

// ------------------------------------------------------------------ fights

/// How far ahead a fight is weighed, in slices of this many seconds.
const SLICE: f32 = 0.1;
const SLICES: usize = 6;
const LOOK: f32 = SLICE * SLICES as f32;
/// How many ways it might walk, or use its ability.
const WAYS: usize = 16;
/// How many foes' bodies it weighs, nearest first.
const MAX_BODIES: usize = 24;
/// The berth it likes to give anything that hurts, past touching it.
const BERTH: f32 = 4.0;
/// How far a knock carries a foe, for each pixel a second it is knocked at:
/// its knockback fades by 0.86 a frame.
const KNOCK_CARRY: f32 = DT / (1.0 - 0.86);

/// Something that hurts if the player is in the wrong place at the wrong time.
#[derive(Clone, Copy)]
enum Threat {
    /// A shot flying straight on, until it breaks on a wall at `till`.
    Shot { pos: V2, vel: V2, reach: f32, till: f32, dmg: f32 },
    /// A marked spot that goes off `at` seconds from now.
    Blast { pos: V2, reach: f32, at: f32, dmg: f32 },
    /// A foe that hurts to touch. It stands still until `wake`, then walks
    /// at the player at `speed`, unless it is lunging.
    Body { pos: V2, reach: f32, wake: f32, speed: f32, lunge: Option<Lunge>, dmg: f32 },
    /// `rays` beams spread evenly from `aim`, firing `at` seconds from now.
    /// Until `lock` seconds before they fire, they turn to follow the player.
    Beam { from: V2, aim: V2, rays: u8, at: f32, lock: f32, dmg: f32 },
}

/// A straight rush along `dir` at `dash`, from `at` seconds from now until
/// `till`. Before it the foe holds still.
#[derive(Clone, Copy)]
struct Lunge {
    dir: V2,
    at: f32,
    dash: f32,
    till: f32,
}

/// The room as it would be if the ability went off now.
#[derive(Clone, Copy, PartialEq)]
enum After {
    Nothing,
    /// The foes near are thrown back and the shots near are gone.
    Shove,
    /// Nothing moves, nothing goes off and nothing hurts, for a while.
    Still,
}

/// How much further than walking the ability could take the player while
/// the bot looks ahead.
fn escape(s: &Sim) -> f32 {
    match s.ability {
        Ability::Roll => ROLL_T * ROLL_SPEED,
        Ability::Blink => BLINK_RANGE,
        Ability::Sprint => s.base_walk() * (SPRINT_SPEED - 1.0) * LOOK,
        Ability::Ward | Ability::Shove | Ability::Still => 0.0,
    }
}

/// Everything near enough to matter while the bot looks ahead, `after` the
/// ability if it is used now. Touching `brave`, a foe it means to walk
/// right up to, counts for a quarter.
fn threats(s: &Sim, brave: Option<u32>, after: After) -> Vec<Threat> {
    let p = s.player.pos;
    // As far as the player could walk while it looks ahead, and get away.
    let run = s.walk_speed() * LOOK;
    let flee = run + escape(s);
    let scale = s.dmg_mult();
    let mut out = Vec::new();
    let mut bodies = Vec::new();
    for sh in &s.eshots {
        if sh.pos.dist(p) > sh.vel.len() * LOOK + flee + BERTH + 8.0 {
            continue;
        }
        let mut till = sh.life.min(LOOK);
        for k in 1..=SLICES {
            let q = sh.pos + sh.vel * (k as f32 * SLICE);
            if s.solid(q.x, q.y) {
                till = till.min(k as f32 * SLICE);
                break;
            }
        }
        // Only if its line comes near enough to be walked into.
        let reach = sh.r + PLAYER_R - 1.5;
        match after {
            After::Shove if sh.pos.dist(p) < SHOVE_R => {}
            // It hangs where it is.
            _ if after == After::Still || s.still_t > 0.0 => {
                if sh.pos.dist(p) < reach + run + BERTH {
                    out.push(Threat::Shot { pos: sh.pos, vel: V2::ZERO, reach, till: LOOK, dmg: sh.dmg });
                }
            }
            _ if seg_dist(p, sh.pos, sh.pos + sh.vel * till) < reach + flee + BERTH => {
                out.push(Threat::Shot { pos: sh.pos, vel: sh.vel, reach, till, dmg: sh.dmg });
            }
            _ => {}
        }
    }
    // While the room is still, nothing in it counts down.
    let wait = if after == After::Still { STILL_T } else { s.still_t };
    for b in &s.blasts {
        if b.hostile && b.pos.dist(p) < b.r + run + 20.0 {
            out.push(Threat::Blast { pos: b.pos, reach: b.r + PLAYER_R - 2.0, at: b.delay.max(0.0) + wait, dmg: b.dmg });
        }
    }
    for e in &s.enemies {
        // Under the floor, only the spot where it comes up matters, and
        // that is marked.
        if e.under {
            continue;
        }
        let elite = if e.elite { 1.3 } else { 1.0 };
        let mut touch = e.kind.touch() * scale * elite * if Some(e.id) == brave { 0.25 } else { 1.0 };
        let mut reach = e.r + PLAYER_R - 1.0;
        let (mut pos, mut wake, mut speed, mut lunge) = (e.pos, e.spawn.max(e.frozen).max(0.0), s.foe_speed(e), None);
        let rush = |at: f32, dash: f32, dur: f32| Some(Lunge { dir: e.aim, at: at + wait, dash, till: at + wait + dur });
        let charge = if e.chill_t > 0.0 { 232.0 } else { 290.0 } * s.pace();
        match e.kind {
            // Lines up a beam, then fires; the line shows before it does.
            Kind::Lancer if e.tell > 0.0 => {
                out.push(Threat::Beam { from: e.pos, aim: e.aim, rays: 1, at: e.tell + wait, lock: 0.35, dmg: 15.0 * scale * elite });
                speed = 0.0;
            }
            // Over everything while it leaps; the landing is marked.
            Kind::Boss if e.lift > 0.0 => continue,
            Kind::Boss if e.rays > 0 => {
                out.push(Threat::Beam { from: e.pos, aim: e.aim, rays: e.rays, at: e.tell + wait, lock: 0.4, dmg: 16.0 * scale });
                speed = 0.0;
            }
            // A charge: still while it winds up, then straight along its aim.
            Kind::Boss if e.tell > 0.0 => lunge = rush(e.tell, charge, 0.45),
            // Charging now: in the middle of a move, still on the clock, and
            // heading the way it aimed.
            Kind::Boss if e.state == 1 && e.t > 0.0 && e.facing.dot(e.aim) > 0.99 => lunge = rush(0.0, charge, e.t),
            Kind::Dart if e.tell > 0.0 => lunge = rush(e.tell, 300.0 * s.pace(), 0.3),
            Kind::Dart if e.state == 2 => lunge = rush(0.0, 300.0 * s.pace(), e.t.max(0.0)),
            Kind::Hopper if e.state == 2 => continue,
            // Gone from here, and beside the player when the marked spot goes.
            Kind::Blinker if e.state == 1 => (pos, wake) = (e.goal, e.t.max(0.0) + wait),
            // It goes off when it is close, and the blast is marked: keep it
            // off, but not at any price.
            Kind::Bomber if e.state == 0 => (reach, touch) = (26.0, 6.0 * scale),
            Kind::Bomber | Kind::Hive => continue,
            // They keep their distance rather than close in.
            Kind::Spitter | Kind::Weaver | Kind::Lancer | Kind::Mortar | Kind::Siren => speed = 0.0,
            Kind::Crab if e.state != 0 => speed = 0.0,
            Kind::Hopper | Kind::Brute if e.state == 1 => speed = 0.0,
            _ => {}
        }
        if lunge.is_some() {
            speed = 0.0;
        }
        // Thrown back, and a moment getting over it.
        if after == After::Shove && pos.dist(p) < SHOVE_R + e.r && e.spawn <= 0.0 {
            let away = if pos.dist(p) > 0.5 { (pos - p).norm() } else { s.player.face };
            pos += away * (SHOVE_KNOCK * heft(e) * KNOCK_CARRY);
            wake = wake.max(0.2);
        }
        // Still: where it stands is all it does, and touching it is nothing.
        if after == After::Still || s.still_t > 0.0 {
            wake = wake.max(if after == After::Still { STILL_T } else { s.still_t });
        }
        let far = lunge.map_or(0.0, |l| l.dash * (l.till - l.at)) + speed * LOOK;
        if pos.dist(p) < far + run + reach + 40.0 {
            bodies.push((pos.dist(p), Threat::Body { pos, reach, wake, speed, lunge, dmg: touch }));
        }
    }
    // In a horde, the nearest of them are the ones that matter.
    if bodies.len() > MAX_BODIES {
        bodies.sort_by(|a, b| a.0.total_cmp(&b.0));
        bodies.truncate(MAX_BODIES);
    }
    out.extend(bodies.into_iter().map(|b| b.1));
    out
}

/// Where the player would be at the end of each slice, setting off from
/// `from` along `dir` at `speed`, rolling for the first `roll` seconds.
fn path(s: &Sim, from: V2, dir: V2, speed: f32, roll: f32) -> [V2; SLICES + 1] {
    let mut at = [from; SLICES + 1];
    let plain = speed / s.footing(from);
    for k in 0..SLICES {
        let t = k as f32 * SLICE;
        let dash = (roll - t).clamp(0.0, SLICE);
        // The floor slows it here and carries it there, and sirens draw it.
        let walk = dir * (plain * s.footing(at[k])) + s.drift(at[k]) + s.pull;
        let step = dir * (dash * ROLL_SPEED) + walk * (SLICE - dash);
        // Near enough to the real slide, at a fraction of the cost: in
        // short steps, the whole step, else along one wall or the other,
        // else stuck.
        let n = (step.len() / 10.0).ceil().max(1.0);
        let step = step * (1.0 / n);
        let mut here = at[k];
        for _ in 0..n as usize {
            here = [here + step, here + v2(step.x, 0.0), here + v2(0.0, step.y)]
                .into_iter()
                .find(|&q| !s.blocked(q, PLAYER_R))
                .unwrap_or(here);
        }
        if k == 0 || s.ground_at(at[k]) != RIFT {
            here = s.rift(here).unwrap_or(here);
        }
        at[k + 1] = here;
    }
    at
}

/// The player's place at time `t`, between the slices.
fn place(path: &[V2; SLICES + 1], t: f32) -> V2 {
    let f = (t / SLICE).clamp(0.0, SLICES as f32);
    let k = (f as usize).min(SLICES - 1);
    path[k] + (path[k + 1] - path[k]) * (f - k as f32)
}

/// Over the slice from `t0`, two things move straight from `a` (relative
/// to each other) by `d`: how close they come after `safe`, and when.
fn closest(a: V2, d: V2, t0: f32, safe: f32) -> (f32, f32) {
    let lo = ((safe - t0) / SLICE).max(0.0);
    if lo >= 1.0 {
        return (f32::MAX, t0);
    }
    let dd = d.dot(d);
    let f = if dd > 1e-6 { (-a.dot(d) / dd).clamp(lo, 1.0) } else { lo };
    ((a + d * f).len(), t0 + f * SLICE)
}

/// How bad a way out is: the harm it walks into, weighted by how sure that
/// is, a little for each near miss, and where it leaves the player.
struct Cost {
    /// Hurt in the next moment, if it went this way.
    soon: f32,
    total: f32,
    /// Until when nothing can hurt the player.
    safe: f32,
}

impl Cost {
    /// A blow of `dmg` that misses by `gap` (less than 0 is a hit) at `t`.
    fn harm(&mut self, t: f32, gap: f32, dmg: f32) {
        // A hit while nothing can hurt us is no hit.
        if t < self.safe {
            return;
        }
        if gap < 0.0 {
            let sure = (1.0 - 0.4 * t / LOOK).max(0.4);
            self.total += dmg * sure;
            if t < 0.3 {
                self.soon += dmg;
            }
        } else if gap < BERTH {
            self.total += dmg * 0.2 * (1.0 - gap / BERTH);
        }
    }
}

fn weigh(s: &Sim, threats: &[Threat], path: &[V2; SLICES + 1], safe: f32) -> Cost {
    let mut c = Cost { soon: 0.0, total: 0.0, safe };
    let end = path[SLICES];
    for th in threats {
        match *th {
            Threat::Shot { pos, vel, reach, till, dmg } => {
                let mut best = (f32::MAX, 0.0);
                for k in 0..SLICES {
                    let t = k as f32 * SLICE;
                    if t >= till {
                        break;
                    }
                    let (gap, at) = closest(pos + vel * t - path[k], vel * SLICE - (path[k + 1] - path[k]), t, c.safe);
                    if gap - reach < best.0 {
                        best = (gap - reach, at);
                    }
                    if best.0 < 0.0 {
                        break;
                    }
                }
                c.harm(best.1, best.0, dmg);
            }
            Threat::Blast { pos, reach, at, dmg } => {
                if at <= LOOK {
                    c.harm(at, place(path, at).dist(pos) - reach, dmg);
                } else {
                    // It goes off later: would there be time to get out?
                    let out = reach + BERTH - end.dist(pos);
                    if out > 0.0 && out > (at - LOOK) * s.walk_speed() * 0.8 {
                        c.harm(LOOK, -1.0, dmg * 0.6);
                    }
                }
            }
            Threat::Body { pos, reach, wake, speed, lunge, dmg } => {
                let mut e = pos;
                let mut best = (f32::MAX, 0.0);
                // A lunge can land after the look ahead ends: follow it
                // through, standing where the path ends.
                let slices = lunge.map_or(SLICES, |l| ((l.till / SLICE).ceil() as usize).max(SLICES));
                for k in 0..slices {
                    let (t0, t1) = (k as f32 * SLICE, (k + 1) as f32 * SLICE);
                    let (here, there) = (path[k.min(SLICES)], path[(k + 1).min(SLICES)]);
                    let next = match lunge {
                        Some(l) => pos + l.dir * (l.dash * (t1.clamp(l.at, l.till) - l.at)),
                        None if t1 > wake => {
                            let to = here - e;
                            let go = speed * (t1 - t0.max(wake));
                            e + to.norm() * go.min(to.len())
                        }
                        None => e,
                    };
                    let (gap, at) = closest(e - here, (next - e) - (there - here), t0, c.safe.max(wake));
                    if gap - reach < best.0 {
                        best = (gap - reach, at);
                    }
                    e = next;
                }
                c.harm(best.1, best.0, dmg);
                // Ending up in the thick of them is how a swarm wears you down.
                let d = e.dist(end) - reach;
                if d < 40.0 && dmg > 0.0 {
                    let f = 1.0 - d.max(0.0) / 40.0;
                    c.total += dmg * 0.35 * f * f;
                }
            }
            Threat::Beam { from, aim, rays, at, lock, dmg } => {
                if at > LOOK {
                    continue;
                }
                // It follows the player until it locks.
                let aim = if at > lock { (place(path, at - lock) - from).norm() } else { aim };
                let p = place(path, at);
                let mut gap = f32::MAX;
                for k in 0..rays.max(1) {
                    let d = aim.rot(core::f32::consts::TAU * k as f32 / rays.max(1) as f32);
                    // Only find where a wall cuts it short if it could reach.
                    let mut g = seg_dist(p, from, from + d * 420.0) - (3.0 + PLAYER_R);
                    if g < BERTH {
                        g = seg_dist(p, from, from + d * s.ray(from, d, 420.0)) - (3.0 + PLAYER_R);
                    }
                    gap = gap.min(g);
                }
                c.harm(at, gap, dmg);
            }
        }
    }
    // Out of the corners, where there is nowhere left to go, when there is
    // anything to get away from.
    if threats.is_empty() {
        return c;
    }
    for k in 0..8 {
        let d = V2::from_angle(core::f32::consts::TAU * k as f32 / 8.0);
        for (r, w) in [(16.0, 0.5), (32.0, 0.25)] {
            let q = end + d * r;
            if s.solid(q.x, q.y) {
                c.total += w;
            }
        }
    }
    c
}

/// How far from the player it can stand and still have most of what it does
/// to foes land.
fn reach(s: &Sim) -> f32 {
    // Each skill's reach, and roughly what it deals in a second.
    let mut all: Vec<(f32, f32)> = Vec::new();
    for (slot, sp) in s.slots.iter().zip(&s.specs) {
        let (far, hits) = match slot.skill {
            Skill::Bolt | Skill::Lance | Skill::Chain | Skill::Meteor => (170.0, 1.0),
            Skill::Vortex | Skill::Totem => (170.0, 8.0),
            Skill::Hound => (170.0, 14.0),
            Skill::Spire => (130.0, 1.0),
            Skill::Glaive => (110.0, 2.0),
            Skill::Scatter => (85.0, 4.0),
            Skill::Rush => (85.0, 1.0),
            Skill::Nova => (46.0 * sp.area, 1.0),
            Skill::Orbit => (30.0 * sp.area, 10.0),
            // It waits where it is dropped, for a foe to come.
            Skill::Mine => (0.0, 1.0),
        };
        all.push((far, hits * sp.dmg / sp.cd));
    }
    all.sort_by(|a, b| b.0.total_cmp(&a.0));
    let half = all.iter().map(|x| x.1).sum::<f32>() * 0.5;
    let mut sum = 0.0;
    for (far, dealt) in all {
        sum += dealt;
        // A mine by itself is laid on the way past.
        if sum >= half && far > 0.0 {
            return far;
        }
    }
    0.0
}

/// Which way to go in a fight, and whether to use the ability.
fn fight(s: &Sim) -> (V2, bool) {
    let p = s.player.pos;
    let Some(near) = s.enemies.iter().min_by(|a, b| a.pos.dist(p).total_cmp(&b.pos.dist(p))) else {
        // Between waves: wait in the middle.
        return ((centre() - p) * (1.0 / 40.0), false);
    };
    // Where it would like to stand: near enough to hit back, but not in
    // reach. When nothing it has has landed for a while, it closes in,
    // touch or no touch: some foes keep away, and a mine must be walked in.
    // If that does no good either, it draws the foe after it for a while
    // (over its mines, say), then closes in again.
    let press = s.lull > 6.0;
    let lure = press && near.kind != Kind::Hive && ((s.lull - 6.0) / 5.0) as u32 % 2 == 1;
    let press = press && !lure;
    let brave = press.then_some(near.id);
    let threats = threats(s, brave, After::Nothing);
    let reach = reach(s);
    let keep = match near.kind {
        _ if press => 0.0,
        _ if lure => 400.0,
        Kind::Boss if near.mini() => (reach * 0.8).clamp(25.0, 70.0),
        Kind::Boss => (reach * 0.8).clamp(25.0, 90.0),
        Kind::Spitter | Kind::Weaver | Kind::Lancer | Kind::Mortar | Kind::Hive | Kind::Siren => 0.0,
        _ => (reach * 0.7).clamp(20.0, 50.0),
    };
    let gap = near.pos.dist(p);
    let toward = if gap > keep + 10.0 {
        walk_to(s, near.pos)
    } else if gap < keep - 10.0 {
        (p - near.pos).norm()
    } else {
        V2::ZERO
    };
    let pull = if press || lure { 6.0 } else { 2.5 };
    let speed = s.walk_speed();
    // On plain floor, or getting out of brambles would look like progress.
    let stride = speed / s.footing(p) * LOOK;
    let safe = s.player.inv;
    let mut best = (f32::MAX, V2::ZERO, 0.0);
    for k in 0..=WAYS {
        let dir = way(k);
        let path = path(s, p, dir, speed, 0.0);
        let c = weigh(s, &threats, &path, safe);
        let mut total = c.total;
        if toward != V2::ZERO {
            // By the ground it would gain, so walking into a pillar earns nothing.
            let gain = (path[SLICES] - p).dot(toward) / stride;
            total += pull * (1.0 - gain) * 0.5;
        }
        // A little loyalty to the way it was going, so it doesn't dither.
        total += 0.3 * (1.0 - dir.dot(s.player.face)) * 0.5;
        if total < best.0 {
            best = (total, dir, c.soon);
        }
    }
    // A vow not to use it is kept until keeping it looks like dying.
    let vow = s.trial.is_some_and(|t| t.vow == Vow::Grounded && !t.broken) && s.player.hp > s.player.max_hp * 0.35;
    let ready = !vow && s.player.ability_cd <= 0.0 && s.player.dodge_t <= 0.0 && s.player.rush.is_none();
    if ready && best.2 > 0.0 {
        if let Some(dir) = ability_way(s, brave, &threats, best.0) {
            return (dir, true);
        }
    }
    (best.1, false)
}

/// The `k`th of the ways it might go; the last is standing still.
fn way(k: usize) -> V2 {
    if k == WAYS {
        V2::ZERO
    } else {
        V2::from_angle(core::f32::consts::TAU * k as f32 / WAYS as f32)
    }
}

/// Which way to use the ability, if harm is coming and it beats the best
/// walk (which would cost `walk` against the threats `now`) by enough to be
/// worth spending.
fn ability_way(s: &Sim, brave: Option<u32>, now: &[Threat], walk: f32) -> Option<V2> {
    let p = s.player.pos;
    let (safe, base) = (s.player.inv, s.base_walk());
    // How much better it must be, and the ways worth trying: those that
    // move need somewhere to move to.
    let (margin, moves) = match s.ability {
        Ability::Roll | Ability::Blink | Ability::Sprint => (1.0, true),
        Ability::Ward | Ability::Shove => (1.5, false),
        Ability::Still => (3.0, false),
    };
    let after = match s.ability {
        Ability::Shove => Some(threats(s, brave, After::Shove)),
        Ability::Still => Some(threats(s, brave, After::Still)),
        _ => None,
    };
    let threats = after.as_deref().unwrap_or(now);
    let mut best = (f32::MAX, V2::ZERO);
    for k in 0..=WAYS {
        let dir = way(k);
        if moves && k == WAYS {
            continue;
        }
        let (path, safe) = match s.ability {
            Ability::Roll => (path(s, p, dir, base, ROLL_T), safe.max(ROLL_SAFE)),
            Ability::Blink => (path(s, s.blink_to(p, dir), dir, base, 0.0), safe.max(BLINK_SAFE)),
            Ability::Sprint => (path(s, p, dir, base * SPRINT_SPEED, 0.0), safe),
            Ability::Ward => (path(s, p, dir, base * WARD_SLOW, 0.0), safe.max(WARD_T)),
            Ability::Shove => (path(s, p, dir, base, 0.0), safe.max(SHOVE_SAFE)),
            Ability::Still => (path(s, p, dir, base, 0.0), safe),
        };
        let c = weigh(s, threats, &path, safe);
        if c.total < best.0 {
            best = (c.total, dir);
        }
    }
    (best.0 + margin < walk).then_some(best.1)
}

/// Where to go when there is nothing to fight.
/// The room to step straight to, once there is nothing left to find on
/// foot: a shop it can pay, else the stairs.
pub fn warp(s: &Sim) -> Option<u8> {
    let wanted = |w: &Ware| s.for_sale(w) && !w.blood && w.price <= s.coins && (w.item != Item::Heal || s.player.hp < s.player.max_hp * 0.7);
    if s.phase != Phase::Open || s.rooms[s.room].wares.iter().any(wanted) || route(s, |r| !r.seen).is_some() {
        return None;
    }
    let shop = s.rooms.iter().position(|r| r.wares.iter().any(wanted));
    let to = shop.or(s.rooms.iter().position(|r| r.exit))?;
    s.can_warp(to).then_some(to as u8)
}

fn errand(s: &Sim) -> V2 {
    let p = s.player.pos;
    let wanted = |w: &&Ware| s.for_sale(w) && !w.blood && w.price <= s.coins && (w.item != Item::Heal || s.player.hp < s.player.max_hp * 0.7);
    // Here and able to pay: buy.
    if let Some(w) = s.rooms[s.room].wares.iter().filter(wanted).min_by(|a, b| a.pos.dist(p).total_cmp(&b.pos.dist(p))) {
        return w.pos;
    }
    // See every room, nearest first; then back to a shop it can now pay.
    if let Some(d) = route(s, |r| !r.seen) {
        return door_point(d);
    }
    if let Some(d) = route(s, |r| r.wares.iter().any(|w| wanted(&w))) {
        return door_point(d);
    }
    match s.stairs() {
        Some(st) => st,
        None => route(s, |r| r.exit).map_or(centre(), door_point),
    }
}

/// The first door on the shortest way from here to a room that fits.
fn route(s: &Sim, want: impl Fn(&Room) -> bool) -> Option<usize> {
    let mut first = vec![None; s.rooms.len()];
    let mut seen = vec![false; s.rooms.len()];
    let mut queue = std::collections::VecDeque::from([s.room]);
    seen[s.room] = true;
    while let Some(i) = queue.pop_front() {
        if i != s.room && want(&s.rooms[i]) {
            return first[i];
        }
        for d in 0..4 {
            if let Some(j) = s.rooms[i].doors[d].map(usize::from) {
                if !seen[j] {
                    seen[j] = true;
                    first[j] = if i == s.room { Some(d) } else { first[i] };
                    queue.push_back(j);
                }
            }
        }
    }
    None
}

/// The way to walk to `to` around the pillars: a flood fill back from it,
/// as far as where the player stands.
fn walk_to(s: &Sim, to: V2) -> V2 {
    let cell = |p: V2| ((p.y / TILE) as usize).min(RH - 1) * RW + ((p.x / TILE) as usize).min(RW - 1);
    let (from, goal) = (cell(s.player.pos), cell(to));
    // Round a rift: it would only have to walk back.
    let rift = |a: V2, b: V2| {
        let n = (a.dist(b) / 6.0) as usize + 1;
        (0..=n).any(|k| s.ground_at(a + (b - a) * (k as f32 / n as f32)) == RIFT)
    };
    let past = !rift(s.player.pos, to);
    if from == goal || (past && s.clear_path(s.player.pos, to, PLAYER_R)) {
        return (to - s.player.pos).norm();
    }
    let around = |i: usize| {
        let (x, y) = (i % RW, i / RW);
        [(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))].map(|(x, y)| (x < RW && y < RH).then(|| y * RW + x))
    };
    let mut dist = [u16::MAX; RW * RH];
    let mut queue = [0u16; RW * RH];
    let (mut head, mut tail) = (0, 1);
    queue[0] = goal as u16;
    dist[goal] = 0;
    'fill: while head < tail {
        let i = queue[head] as usize;
        head += 1;
        for j in around(i).into_iter().flatten() {
            if s.tiles[j] == 0 && dist[j] == u16::MAX && (s.ground[j] != RIFT || j == from) {
                dist[j] = dist[i] + 1;
                queue[tail] = j as u16;
                tail += 1;
                if j == from {
                    break 'fill;
                }
            }
        }
    }
    // As far along that way as it can go straight, so that of two ways as
    // short as each other it keeps to the one it is on.
    let centre_of = |i: usize| tile_centre(i % RW, i / RW);
    let mut aim = None;
    let mut here = from;
    while let Some(next) = around(here).into_iter().flatten().filter(|&j| dist[j] < dist[here]).min_by_key(|&j| dist[j]) {
        let c = centre_of(next);
        if aim.is_some() && (rift(s.player.pos, c) || !s.clear_path(s.player.pos, c, PLAYER_R)) {
            break;
        }
        aim = Some(c);
        here = next;
    }
    (aim.unwrap_or(to) - s.player.pos).norm()
}
