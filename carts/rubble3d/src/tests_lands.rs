//! The open country: what each of the seven lands has to have.

use crate::arms::*;
use crate::atlas::*;
use crate::cells::*;
use crate::gen::*;
use crate::maths::*;
use crate::player::*;
use crate::realm::*;
use crate::run::*;
use crate::stalls::*;
use crate::stuff::*;

/// A land by its number in one of the worlds.
pub fn country(world: u32, land: usize) -> Run {
    Run::at(Hero::new(Class::Sword), 0, within(world, land))
}

/// Everything one needs is there, and can be walked to.
fn walks(land: usize) {
    for world in 1..3 {
        let r = country(world, land);
        let g = r.layer.ground.as_ref().unwrap();
        let name = ALL[land].name();
        let stone = r.stalls.iter().find(|s| s.kind == StallKind::Waystone).expect(name);
        assert!((stone.p - r.me.p).len() < 40.0, "{name}: one arrives at the stone");
        assert!(r.site.w.free(r.me.p + v3(-3.0, 0.1, -3.0), r.me.p + v3(3.0, 14.0, 3.0)), "{name}: room to stand");
        assert!(g.lots.len() >= 5, "{name}: {} places", g.lots.len());
        let mut nav = r.nav.clone();
        let exit = r.layer.exit;
        // To the edge of the pit, and to either side as far as one may go.
        nav.flood_to(&r.site.w, r.me.p, 60000, None);
        let near = |p: V3, far: f32| (0..400).any(|k| {
            let (a, d) = (k as f32 * 2.4, far * (k as f32 / 400.0).sqrt());
            let q = v3(p.x + a.cos() * d, 0.0, p.z + a.sin() * d);
            q.x > 3.0 && q.x < NX as f32 - 3.0 && stand(&r.site.w, g, q, 3.0, 14.0).is_some_and(|q| nav.far(q).is_some())
        });
        assert!(near(exit + v3(0.0, 0.0, 26.0), 16.0), "{name} {world}: no way to the pit");
        for right in [false, true] {
            if g.goes_on(right) {
                assert!((0..12).any(|k| near(v3(if right { NX as f32 - 13.0 } else { 13.0 }, 0.0, 40.0 + k as f32 * 36.0), 14.0)), "{name} {world}: no way on");
            }
        }
        // And down it goes.
        assert!((1..g.lots[1].y).all(|y| r.site.w.get([exit.x as i32, y, exit.z as i32]) == AIR), "{name}: the pit is stopped up");
        // What stands about stands on something, with room for whoever uses it.
        for s in &r.stalls {
            assert!(r.site.w.solid(s.p - V3::UP * 0.6), "{name} {world}: {:?} at {:?} hangs in the air", s.kind, s.p);
        }
        // Whoever lies in the ground is meant to.
        for f in r.foes.iter().filter(|f| !f.hidden() && f.kind != crate::kinds::Kind::Lurker) {
            let (p, k) = (f.a.p, f.a.r);
            assert!(r.site.w.free(p + v3(-k, 0.2, -k), p + v3(k, f.a.h, k)), "{name} {world}: {:?} at {p:?} is stuck", f.kind);
        }
    }
}

#[test]
fn the_peaks_can_be_walked() { walks(0) }
#[test]
fn the_barrows_can_be_walked() { walks(1) }
#[test]
fn the_wood_can_be_walked() { walks(2) }
#[test]
fn the_vale_can_be_walked() { walks(3) }
#[test]
fn the_mire_can_be_walked() { walks(4) }
#[test]
fn the_dunes_can_be_walked() { walks(5) }
#[test]
fn the_cinders_can_be_walked() { walks(6) }

/// How much of a place there is: whoever and whatever.
fn tally(r: &Run) -> (usize, usize, usize) {
    (r.foes.len(), r.chests.iter().filter(|c| !c.1).count(), r.drops.len())
}

#[test]
fn what_is_gone_stays_gone() {
    let mut r = country(1, 2);
    let (n, _, lies) = tally(&r);
    assert!(n > 2 && r.chests.len() > 2 && !r.lit);
    r.foes[1].hp = 0.0;
    let dead = (r.foes[1].id, r.foes[1].kind);
    r.foes.remove(1);
    r.chests[2].1 = true;
    let stone = r.stalls.iter().position(|s| s.kind == StallKind::Waystone).unwrap();
    r.browse(stone);
    assert!(r.lit && r.cards.is_none() && !r.stalls[stone].used, "it wakes, and is there for good");
    r.hero.gold = 100;
    r.hero.hp = 20.0;
    assert!(r.buy_draught() && r.hero.gold < 100 && r.hero.hp > 50.0);
    assert!(!r.buy_draught(), "there is no second");
    // Off over the border, and back on foot.
    r.leave();
    let mut h = r.hero.clone();
    h.realm.came = Came::West(200);
    let mut next = Run::at(h, 0, within(r.seed, 3));
    assert!(next.me.p.x < 40.0 && (next.me.p.z - 200.0).abs() < 60.0, "{:?}", next.me.p);
    assert!(next.lit, "there is always a way home");
    next.leave();
    let mut h = next.hero.clone();
    assert_eq!(h.realm.lit(), [(2, 0), (3, 0)]);
    h.realm.came = Came::East(180);
    let back = Run::at(h, 0, r.seed);
    assert!(back.me.p.x > NX as f32 - 40.0);
    assert_eq!(tally(&back), (n - 1, back.chests.len() - 1, lies));
    assert!(back.foes.iter().all(|f| f.id != dead.0), "{:?} is back", dead.1);
    assert!(back.lit && back.chests[2].1 && back.draught);
    // A realm outlives being written down.
    let mut k = crate::save::Kept { run: Some((back.seed, 0, back.hero.clone())), ..Default::default() };
    k.run.as_mut().unwrap().2.realm.came = Came::East(33);
    assert_eq!(crate::save::Kept::read(&k.write()).unwrap(), k);
}

#[test]
fn a_keeper_stays_dead_and_the_way_open() {
    let mut r = Run::at(Hero::new(Class::Hammer), 1, 5);
    assert!(r.sealed && r.foes.iter().any(|f| f.kind.boss()));
    let stone = r.stalls.iter().find(|s| s.kind == StallKind::Waystone).expect("a waystone on every layer").p;
    r.foes.retain(|f| !f.kind.boss());
    r.sealed = false;
    r.leave();
    let mut h = r.hero.clone();
    h.realm.came = Came::Stone;
    let r = Run::at(h, 1, 5);
    assert!(!r.sealed && r.foes.iter().all(|f| !f.kind.boss()));
    assert!((r.me.p - stone).len() < 20.0, "one comes out at the stone");
    let e = r.layer.exit;
    assert!((1..e.y as i32).all(|y| r.site.w.get([e.x as i32, y, e.z as i32]) == AIR));
}

#[test]
fn over_the_edge_is_the_next_land() {
    let mut r = country(1, 3);
    r.foes.clear();
    let g = r.layer.ground.clone().unwrap();
    let p = (0..60).find_map(|k| stand(&r.site.w, &g, v3(14.0, 0.0, 60.0 + k as f32 * 6.0), 3.5, 14.0)).unwrap();
    r.me.p = p;
    let west = v3(-1.0, 0.0, 0.0).yaw();
    for t in 0..90 {
        r.tick(&Input { ahead: 1.0, yaw: west, jump: t % 30 < 10, ..Input::default() });
        if r.phase != Phase::Play {
            break;
        }
    }
    assert_eq!(r.phase, Phase::Over(-1), "{:?}", r.me.p);
    // And at the end of the world there is none.
    let g = country(1, 0).layer.ground.unwrap();
    assert!(!g.goes_on(false) && g.goes_on(true));
}

#[test]
fn rain_puts_out_fires_and_lightning_lights_them() {
    let mut r = country(1, 3);
    r.foes.clear();
    let g = r.layer.ground.clone().unwrap();
    let p = (0..60).find_map(|k| stand(&r.site.w, &g, v3(600.0, 0.0, 60.0 + k as f32 * 6.0), 3.5, 14.0).filter(|&p| r.exposed(p + V3::UP))).unwrap();
    r.me.p = p + v3(5.0, 1.0, 0.0);
    let hp = r.hero.hp;
    r.thunderbolt(p);
    assert!(r.hero.hp < hp && r.cues.iter().any(|c| matches!(c, Cue::Bolt(_))));
    assert!(r.site.w.mat.contains(&FIRE));
    // Under a roof one is safe from both.
    assert!(!r.exposed(v3(p.x, 5.0, p.z)));
    use crate::sky::*;
    let wet = (0..DAY * 6).step_by(600).find(|&t| weather(r.seed, t).rain() > 0.6).expect("it rains in the Vale at times");
    r.hero.time = wet;
    let i = Input::default();
    for _ in 0..240 {
        r.tick(&i);
    }
    assert!(!r.site.w.gas.iter().any(|&i| r.site.w.mat[i as usize] == FIRE), "it should be out");
}

#[test]
fn the_sky_lights_what_is_open() {
    use crate::light::*;
    let r = country(1, 3);
    let mut l = Light::under_the_sky();
    (0..CHUNKS).for_each(|k| l.look(&r.site.w, k));
    while !l.settled() {
        l.work(4000);
    }
    let g = r.layer.ground.as_ref().unwrap();
    // Out in the open, with nothing near.
    let (x, z) = (0..400).map(|k| (60 + k % 20 * 30, 60 + k / 20 * 18)).find(|&(x, z)| g.is_wild(x as f32, z as f32, 20.0) && (0..49).all(|k| r.exposed(v3((x + k % 7 * 8 - 24) as f32, g.top(x + k % 7 * 8 - 24, z + k / 7 * 8 - 24) as f32 + 8.0, (z + k / 7 * 8 - 24) as f32)))).unwrap();
    let p = v3(x as f32, g.top(x, z) as f32, z as f32);
    let out = l.both(p, V3::UP).1;
    let deep = l.both(v3(x as f32, 8.0, z as f32), V3::UP).1;
    assert!(out > 0.4 && deep < 0.01, "{out} {deep}");
    // It falls into a hole that is dug, and is gone again once that is shut.
    let mut w = r.site.w;
    let c = [x, g.top(x, z), z];
    let shaft = |w: &mut Cells, m: Mat| {
        for y in c[1] - 24..c[1] + 2 {
            for b in z - 8..z + 8 {
                for a in x - 8..x + 8 {
                    w.set([a, y, b], m);
                }
            }
        }
    };
    let low = v3(x as f32, (c[1] - 22) as f32, z as f32);
    for (m, bright) in [(AIR, true), (STONE, false)] {
        shaft(&mut w, m);
        (0..CHUNKS).for_each(|k| l.look(&w, k));
        while !l.settled() {
            l.work(4000);
        }
        let s = l.both(low, V3::UP).1;
        assert_eq!(s > 0.3, bright, "{s}");
    }
}

#[test]
fn nothing_slides_off_one_edge_and_onto_the_other() {
    for land in [0, 5, 6] {
        let mut r = country(7, land);
        (0..120).for_each(|_| r.site.w.step());
        let g = r.layer.ground.as_ref().unwrap();
        for z in 0..NZ as i32 {
            for x in 0..NX as i32 {
                if x == 0 || z == 0 || x == NX as i32 - 1 || z == NZ as i32 - 1 {
                    let up = (g.top(x, z) + 8..NY as i32).find(|&y| is(r.site.w.get([x, y, z]), F_POWDER));
                    assert!(up.is_none(), "{:?}: something at {x} {up:?} {z}, over {}", ALL[land], g.top(x, z));
                }
            }
        }
    }
}
