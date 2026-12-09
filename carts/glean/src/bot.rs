//! A plain player made of rules of thumb. The tests use it to play whole
//! runs, and the title screen's demo (B) lets you watch it.

use crate::sim::*;

/// A plain player: holds every skill down, backs away from whatever is
/// close, sidesteps shots and warnings, takes caches, and between fights
/// walks the floor: every room, the shop when it can pay, then the stairs.
pub fn input(s: &Sim) -> Input {
    let p = s.player.pos;
    let mut inp = Input { cast: [true; MAX_SLOTS], ..Default::default() };
    let mut go = V2::ZERO;
    match s.phase {
        Phase::Cleared => go = walk_to(s, centre()),
        Phase::Open => {
            inp.warp = warp(s);
            go = walk_to(s, errand(s));
        }
        _ => {
            for e in &s.enemies {
                let d = p - e.pos;
                let l = d.len().max(1.0);
                let near = match e.kind {
                    Kind::Boss if e.mini() => 80.0,
                    Kind::Boss => 110.0,
                    Kind::Spitter | Kind::Weaver | Kind::Lancer | Kind::Mortar => 30.0,
                    // It can't come to you, and mines and novas must reach it.
                    Kind::Hive => 0.0,
                    _ => 70.0,
                };
                if l < near {
                    go += d.norm() * ((near - l) / near * 3.0);
                    // Circle, but turn about now and then: a steady orbit
                    // would lead the pack round and round its own mines.
                    let side = if ((s.stats.time / 2.5) as u32).is_multiple_of(3) { -0.6 } else { 0.6 };
                    go += d.norm().perp() * side;
                }
            }
            for e in &s.enemies {
                // Out of a marked line (a lancer's, a boss's rays or its
                // charge), and through the flash if it can't get out.
                if e.tell <= 0.0 || !matches!(e.kind, Kind::Lancer | Kind::Boss) {
                    continue;
                }
                let n = e.rays.max(1);
                for k in 0..n {
                    let aim = e.aim.rot(core::f32::consts::TAU * k as f32 / n as f32);
                    let reach = if e.rays > 0 { 420.0 } else { e.reach };
                    if seg_dist(p, e.pos, e.pos + aim * reach) < 16.0 {
                        let side = aim.perp();
                        go += side * (if side.dot(p - e.pos) >= 0.0 { 4.0 } else { -4.0 });
                        inp.dodge |= e.tell < 0.1;
                    }
                }
            }
            for sh in &s.eshots {
                let d = p - sh.pos;
                if d.len() < 46.0 && sh.vel.dot(d) > 0.0 {
                    let side = sh.vel.norm().perp();
                    go += side * (if side.dot(d) >= 0.0 { 2.5 } else { -2.5 });
                }
            }
            for b in &s.blasts {
                if b.hostile && p.dist(b.pos) < b.r + 14.0 {
                    go += (p - b.pos).norm() * 6.0;
                    inp.dodge |= b.delay < 0.3;
                }
            }
            // With nothing pressing, go and find the fight; otherwise stay
            // out of corners by drifting to the middle.
            let nearest = s.enemies.iter().min_by(|a, b| a.pos.dist(p).total_cmp(&b.pos.dist(p)));
            let reach = if nearest.is_some_and(|e| e.kind == Kind::Hive) { 14.0 } else { 40.0 };
            // Nothing it has reaches from here: stop dancing and close in.
            let press = s.lull > 6.0;
            if press {
                go = V2::ZERO;
            }
            let reach = if press { 12.0 } else { reach };
            match nearest.map(|e| e.pos).filter(|at| at.dist(p) > reach && go.len() < 0.5) {
                Some(at) => go = walk_to(s, at),
                None => go += (centre() - p) * (1.0 / 180.0),
            }
        }
    }
    // Nothing to hit: hands off, or a rush carries it off the shop's shelf.
    if s.enemies.is_empty() {
        inp.cast = [false; MAX_SLOTS];
    }
    let go = go.norm();
    inp.mx = go.x;
    inp.my = go.y;
    inp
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

/// The way to walk to `to` around the pillars: a flood fill back from it.
fn walk_to(s: &Sim, to: V2) -> V2 {
    let cell = |p: V2| ((p.y / TILE) as usize).min(RH - 1) * RW + ((p.x / TILE) as usize).min(RW - 1);
    let (from, goal) = (cell(s.player.pos), cell(to));
    if from == goal {
        return (to - s.player.pos).norm();
    }
    let around = |i: usize| {
        let (x, y) = (i % RW, i / RW);
        [(x + 1, y), (x.wrapping_sub(1), y), (x, y + 1), (x, y.wrapping_sub(1))]
            .into_iter()
            .filter(|&(x, y)| x < RW && y < RH)
            .map(|(x, y)| y * RW + x)
    };
    let mut dist = [u16::MAX; RW * RH];
    let mut queue = std::collections::VecDeque::from([goal]);
    dist[goal] = 0;
    while let Some(i) = queue.pop_front() {
        for j in around(i) {
            if s.tiles[j] == 0 && dist[j] == u16::MAX {
                dist[j] = dist[i] + 1;
                queue.push_back(j);
            }
        }
    }
    match around(from).min_by_key(|&j| dist[j]) {
        Some(next) if dist[next] != u16::MAX => (tile_centre(next % RW, next / RW) - s.player.pos).norm(),
        _ => (to - s.player.pos).norm(),
    }
}
