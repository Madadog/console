//! A plain player made of rules of thumb. The tests use it to play whole
//! runs, and the title screen's demo (B) lets you watch it.

use crate::sim::*;

/// A plain player: holds every skill down, backs away from whatever is
/// close, sidesteps shots and warnings, takes caches and gates.
pub fn input(s: &Sim) -> Input {
    let p = s.player.pos;
    let mut inp = Input { cast: [true; MAX_SLOTS], ..Default::default() };
    let mut go = V2::ZERO;
    match s.phase {
        Phase::Cleared => go = walk_to(s, centre()),
        Phase::Gate => {
            // Hurt, it takes the spring if there is one; else whichever is nearer.
            let hurt = s.player.hp < s.player.max_hp * 0.5;
            let gate = s
                .gates
                .iter()
                .min_by(|a, b| {
                    let cost = |g: &(V2, RoomKind)| if hurt && g.1 == RoomKind::Rest { -1e4 } else { g.0.dist(p) };
                    cost(a).total_cmp(&cost(b))
                })
                .map_or(gate_point(), |g| g.0);
            go = walk_to(s, gate);
        }
        _ => {
            for e in &s.enemies {
                let d = p - e.pos;
                let l = d.len().max(1.0);
                let near = match e.kind {
                    Kind::Boss => 110.0,
                    Kind::Spitter | Kind::Weaver | Kind::Lancer => 30.0,
                    Kind::Hive => 24.0,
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
                // Out of a lancer's line, and through the flash if it can't get out.
                if e.kind == Kind::Lancer && e.tell > 0.0 && seg_dist(p, e.pos, e.pos + e.aim * e.reach) < 16.0 {
                    let side = e.aim.perp();
                    go += side * (if side.dot(p - e.pos) >= 0.0 { 4.0 } else { -4.0 });
                    inp.dodge |= e.tell < 0.1;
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
            let nearest = s.enemies.iter().map(|e| e.pos).min_by(|a, b| a.dist(p).total_cmp(&b.dist(p)));
            match nearest.filter(|at| at.dist(p) > 40.0 && go.len() < 0.5) {
                Some(at) => go = walk_to(s, at),
                None => go += (centre() - p) * (1.0 / 180.0),
            }
        }
    }
    let go = go.norm();
    inp.mx = go.x;
    inp.my = go.y;
    inp
}

/// The way to walk to `to` around the pillars: a flood fill back from it.
fn walk_to(s: &Sim, to: V2) -> V2 {
    let cell = |p: V2| (p.y / TILE) as usize * RW + (p.x / TILE) as usize;
    let (from, goal) = (cell(s.player.pos), cell(to));
    if from == goal {
        return (to - s.player.pos).norm();
    }
    let mut dist = [u16::MAX; RW * RH];
    let mut queue = std::collections::VecDeque::from([goal]);
    dist[goal] = 0;
    while let Some(i) = queue.pop_front() {
        for j in [i + 1, i - 1, i + RW, i - RW] {
            if s.tiles[j] == 0 && dist[j] == u16::MAX {
                dist[j] = dist[i] + 1;
                queue.push_back(j);
            }
        }
    }
    let next = [from + 1, from - 1, from + RW, from - RW].into_iter().min_by_key(|&j| dist[j]).unwrap();
    (tile_centre(next % RW, next / RW) - s.player.pos).norm()
}

