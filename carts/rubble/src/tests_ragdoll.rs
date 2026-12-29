//! The fallen: how they drop, hold together, come apart and lie still.

use crate::art;
use crate::cells::*;
use crate::figures;
use crate::gen::*;
use crate::ragdoll::Limb;
use crate::sim::*;
use crate::tests_foes::*;
use rapier2d::prelude::Vector;

/// The foes that have a figure.
fn limbed() -> impl Iterator<Item = Foe> {
    FOES.into_iter().filter(|&f| figures::of(f, false).is_some())
}

/// A hall with the player out of the way.
fn quiet() -> Run {
    let mut r = hall();
    r.p.a = Actor::new(60.0, 300.0, 8, 14);
    r
}

fn run(r: &mut Run, n: u32) {
    for _ in 0..n {
        (r.freeze, r.p.hp) = (0, 1e6);
        r.tick(&Input::default());
    }
}

/// Someone who has just died of a blow, or of nothing much.
fn slain(r: &mut Run, kind: Foe, x: f32, blow: Option<(f32, f32, Blow)>) {
    let i = put(r, kind, None, x, 300.0);
    // Husks for good.
    r.mobs[i].phase = 1;
    match blow {
        Some((vx, vy, how)) => {
            r.mobs[i].hp = 1.0;
            r.wound_by(i, 8.0, vx, vy, how);
            r.mobs[i].hp = r.mobs[i].hp.min(0.0);
        }
        None => r.mobs[i].hp = 0.0,
    }
}

/// Bodies that are part of someone.
fn limbs(r: &Run) -> usize {
    r.world.bodies.iter().flatten().filter(|b| b.limb != Limb::No).count()
}

// ------------------------------------------------------------- holding together

#[test]
fn every_limb_of_every_figure_hangs_on_the_trunk() {
    let great = FOES.into_iter().filter_map(|k| Some((crate::great::of(k)?.name, figures::of(k, true)?, art::mob(k, true))));
    for (what, f, pic) in limbed().map(|k| (k.name(), figures::of(k, false).unwrap(), art::foe(k))).chain(great).chain(CLASSES.map(|c| ("PLAYER", &figures::PLAYER, art::player(c)))) {
        let pic = &pic[f.frame];
        for face in [1.0, -1.0] {
            let (cuts, knots) = f.cut(pic, face, 1.0, &|_, _, light| (cell(FLESH, light), true));
            let n: usize = cuts.iter().flat_map(|c| &c.cells).filter(|c| **c != 0).count();
            assert_eq!(n, pic.px.iter().filter(|p| **p >> 24 > 0).count(), "{what}: all of the picture, and no more");
            for (i, c) in cuts.iter().enumerate() {
                assert!(c.cells.iter().filter(|c| **c != 0).count() >= 3, "{what}: limb {i} is next to nothing");
            }
            for k in &knots {
                assert!(k.a < k.b && k.bend.0 <= 0.0 && k.bend.1 >= 0.0);
                for i in [k.a, k.b] {
                    let c = &cuts[i];
                    let near = (0..c.w * c.h).filter(|&i| c.cells[i as usize] != 0).map(|i| {
                        let (x, y) = ((c.corner.0 + i % c.w) as f32 + 0.5, (c.corner.1 + i / c.w) as f32 + 0.5);
                        (x - k.at.0).hypot(y - k.at.1)
                    });
                    assert!(near.fold(99.0, f32::min) < 2.6, "{what}: the joint of {} and {} is out of reach of {i}", k.a, k.b);
                }
            }
        }
    }
}

#[test]
fn limbs_stay_joined_when_someone_drops() {
    for kind in [Foe::Imp, Foe::Bomber, Foe::Shaman, Foe::Brute, Foe::Spider, Foe::Bat, Foe::Husk, Foe::Burrower, Foe::Sporeling] {
        let mut r = quiet();
        slain(&mut r, kind, 256.0, None);
        run(&mut r, 1);
        assert!(r.mobs.is_empty() && r.kills == 1);
        // A bomber's keg would spoil it.
        r.hunt.fuses.clear();
        let id = 1;
        let (_, _, hinges) = r.world.dolls();
        assert!(hinges > 0, "{kind:?}");
        let mut widest = 0.0f32;
        for _ in 0..240 {
            run(&mut r, 1);
            let (whole, gap) = r.world.dolls_whole();
            assert!(whole, "{kind:?}");
            widest = widest.max(gap);
        }
        assert_eq!(r.world.dolls().2, hinges, "{kind:?} fell to pieces");
        assert!(widest < 2.5, "{kind:?} gapes by {widest}");
        let (at, _) = r.world.trunk(id).unwrap();
        assert!((285.0..300.0).contains(&at.y) && (at.x - 256.0).abs() < 40.0, "{kind:?} lies at {} {}", at.x, at.y);
    }
}

#[test]
fn the_dead_go_the_way_they_were_struck() {
    for side in [-1.0, 1.0] {
        for kind in [Foe::Imp, Foe::Archer, Foe::Brute] {
            let mut r = quiet();
            slain(&mut r, kind, 256.0, Some((side * 200.0, -80.0, Blow::Blade)));
            run(&mut r, 120);
            let (at, _) = r.world.trunk(1).unwrap();
            assert!((at.x - 256.0) * side > 12.0, "{kind:?}: {}", at.x);
        }
    }
}

#[test]
fn a_corpse_tumbles_down_stairs() {
    let mut r = quiet();
    for i in 0..8 {
        fill(&mut r, 200 + i * 10, 236 + i * 8, 10, 64 - i * 8, STONE);
    }
    fill(&mut r, 160, 236, 40, 64, STONE);
    let i = put(&mut r, Foe::Imp, None, 196.0, 236.0);
    r.mobs[i].hp = 1.0;
    r.wound(i, 5.0, 190.0, -30.0);
    run(&mut r, 240);
    let (at, _) = r.world.trunk(1).unwrap();
    assert!(at.y > 258.0 && at.x > 215.0, "{} {}", at.x, at.y);
    assert!(r.world.dolls_whole().0);
}

// --------------------------------------------------------------- coming apart

#[test]
fn a_blade_through_a_joint_cuts_a_limb_off() {
    let mut r = quiet();
    slain(&mut r, Foe::Brute, 256.0, None);
    run(&mut r, 90);
    let (_, limbs, hinges) = r.world.dolls();
    // The Brute's neck: the first joint of the first doll.
    let (x, y) = r.world.joint_at(1, 0).unwrap();
    for (dx, dy) in [(0, 0), (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1)] {
        r.world.break_at(x as i32 + dx, y as i32 + dy, 1, 0.0, 0.0);
    }
    run(&mut r, 30);
    assert_eq!(r.world.dolls().2, hinges - 1);
    assert!(r.world.dolls().1 >= limbs && r.world.dolls_whole().0);
}

#[test]
fn blasts_tear_bodies_apart_and_clockwork_flies_to_pieces() {
    let torn = |kind: Foe, blow| {
        (0..6).map(|n| {
            let mut r = quiet();
            r.world.grid.tick += n * 7;
            for _ in 0..n * 3 {
                r.world.grid.rand();
            }
            slain(&mut r, kind, 256.0, blow);
            let all = figures::of(kind, false).unwrap().cut(&art::foe(kind)[figures::of(kind, false).unwrap().frame], 1.0, 1.0, &|_, _, _| (cell(FLESH, 0), true)).1.len();
            run(&mut r, 2);
            let left = r.world.dolls().2;
            run(&mut r, 100);
            assert!(r.world.dolls_whole().0);
            (all - left) as f32 / all as f32
        }).sum::<f32>() / 6.0
    };
    let boom = Some((180.0, -160.0, Blow::Boom));
    let (dropped, blasted) = (torn(Foe::Imp, None), torn(Foe::Imp, boom));
    assert!(dropped == 0.0 && blasted > 0.25, "{dropped} {blasted}");
    assert!(torn(Foe::Skeleton, None) > 0.05, "dry bones hold too well");
    for kind in [Foe::Hound, Foe::Sentry, Foe::Coil] {
        assert!(torn(kind, None) > 0.7, "{kind:?}");
    }
}

#[test]
fn joints_never_outlive_the_bodies_they_join() {
    let mut r = quiet();
    let kinds: Vec<Foe> = limbed().filter(|f| !f.is_boss()).collect();
    fill(&mut r, 300, 285, 60, 15, ACID);
    for t in 0..900u32 {
        if t % 25 == 0 {
            let n = t as usize / 25;
            slain(&mut r, kinds[n % kinds.len()], 120.0 + (n * 53 % 300) as f32, (n % 3 > 0).then_some((150.0, -120.0, if n % 3 == 1 { Blow::Boom } else { Blow::Blade })));
        }
        let rnd = r.world.grid.rand();
        let (x, y) = (110.0 + (rnd % 320) as f32, 296.0);
        match t % 45 {
            10 => r.world.explode(x, y, 14.0),
            // Something takes a body away, as gluttons and masons do.
            20 | 30 => {
                if let Some(s) = (0..r.world.bodies.len()).cycle().skip(rnd as usize % 90).take(180).find(|&s| r.world.bodies[s].is_some()) {
                    r.world.put_away(s);
                }
            }
            35 => _ = r.world.freeze(x, y, 12.0),
            40 => fill(&mut r, x as i32, 290, 6, 4, FIRE),
            n if n % 5 == 0 => {
                for i in 0..24 {
                    r.world.break_at(x as i32 + i / 4, 300 - i, 3, 30.0, 0.0);
                }
            }
            _ => {}
        }
        run(&mut r, 1);
        assert!(r.world.dolls_whole().0, "tick {t}");
    }
    assert!(r.kills > 30);
}

#[test]
fn a_corpse_can_burn_freeze_and_dissolve() {
    let mats = |r: &Run, m: Mat| r.world.bodies.iter().flatten().filter(|b| b.limb != Limb::No).flat_map(|b| &b.cells).filter(|c| (**c >> 8) as Mat == m).count();
    let lying = || {
        let mut r = quiet();
        slain(&mut r, Foe::Imp, 256.0, None);
        run(&mut r, 80);
        r
    };
    let mut r = lying();
    let whole = mats(&r, FLESH);
    r.world.freeze(256.0, 296.0, 24.0);
    assert!(mats(&r, ICE) > whole * 9 / 10 && r.world.dolls_whole().0);
    let mut r = lying();
    for _ in 0..40 {
        for i in 0..32 * 14 {
            let (x, y) = (240 + i % 32, 286 + i / 32);
            if r.world.grid.mat(x, y) == EMPTY {
                r.world.grid.set_mat(x, y, FIRE);
            }
        }
        run(&mut r, 8);
    }
    assert!(mats(&r, FLESH) < whole * 3 / 4, "burnt: {} of {whole}", mats(&r, FLESH));
    let mut r = lying();
    fill(&mut r, 235, 282, 42, 6, ACID);
    run(&mut r, 300);
    assert!(mats(&r, FLESH) < whole * 3 / 4, "dissolved: {} of {whole}", mats(&r, FLESH));
    assert!(r.world.dolls_whole().0);
}

// ------------------------------------------------------------------ keeping out of the way

#[test]
fn corpses_go_to_sleep() {
    for kind in limbed() {
        let mut r = quiet();
        for i in 0..if kind.is_boss() { 1 } else { 4 } {
            slain(&mut r, kind, 200.0 + 24.0 * i as f32, (i % 2 == 0).then_some((120.0, -60.0, Blow::Blade)));
        }
        run(&mut r, 2);
        r.hunt.fuses.clear();
        r.world.bodies.iter_mut().flatten().for_each(|b| b.prop = None);
        let still = (0..1200).find(|_| {
            run(&mut r, 1);
            r.world.stats().1 == 0
        });
        assert!(still.is_some_and(|t| t < 700), "{kind:?}: {:?} awake after {still:?}", r.world.stats());
    }
}

#[test]
fn a_doorway_stays_passable() {
    let mut r = hall();
    r.p.a = Actor::new(200.0, 300.0, 8, 14);
    // A corridor as low as they get, full of the biggest.
    fill(&mut r, 230, 200, 60, 80, BRICK);
    for (n, kind) in [Foe::Brute, Foe::Golem, Foe::Mimic, Foe::Brute, Foe::Guard, Foe::Golem].into_iter().enumerate() {
        slain(&mut r, kind, 238.0 + 9.0 * n as f32, None);
    }
    run(&mut r, 120);
    assert!(limbs(&r) > 15);
    for _ in 0..90 {
        r.p.hp = 1e6;
        r.tick(&Input { walk: 1, ..Default::default() });
    }
    assert!(r.p.a.x > 292.0, "stuck at {}", r.p.a.x);
}

#[test]
fn there_is_a_limit_to_the_dead() {
    let mut r = quiet();
    let mut most = 0;
    for n in 0..70 {
        slain(&mut r, [Foe::Brute, Foe::Archer, Foe::Imp, Foe::Skeleton][n % 4], 110.0 + (n * 41 % 330) as f32, None);
        run(&mut r, 6);
        most = most.max(limbs(&r));
        assert_eq!(r.world.dolls().1, limbs(&r));
    }
    assert!((40..=72).contains(&most), "{most} limbs");
    assert!(r.world.dolls_whole().0 && r.kills == 70);
    // The oldest have gone stiff by the time all lie still.
    run(&mut r, 400);
    assert!(limbs(&r) <= 45 && r.world.stats().1 == 0, "{} {:?}", limbs(&r), r.world.stats());
}

#[test]
fn a_corpse_outlives_a_walk_out_of_sight() {
    let mut r = Run::new(3, Class::Sword);
    r.mobs.clear();
    for _ in 0..70 {
        r.tick(&Input::default());
    }
    let (x, y) = r.p.a.mid();
    slain(&mut r, Foe::Imp, x, None);
    let n = r.mobs.len() - 1;
    r.mobs[n].a = Actor::new(x + 26.0, y + 7.0, 8, 13);
    for _ in 0..100 {
        r.tick(&Input::default());
    }
    let was = (r.world.dolls(), r.world.trunk(1).unwrap().0);
    assert!(was.0.1 > 5);
    let look = |r: &mut Run, to: (f32, f32)| {
        r.view = Some(to);
        for _ in 0..40 {
            r.mobs.clear();
            r.tick(&Input::default());
        }
    };
    let far = (x + if x < 1000.0 { 900.0 } else { -900.0 }, y);
    look(&mut r, far);
    assert_eq!(limbs(&r), r.world.dolls().1);
    assert!(r.world.trunk(1).is_none(), "far away, it is put away");
    look(&mut r, (x, y));
    let (at, _) = r.world.trunk(1).expect("lost on the way");
    assert!((at.x - was.1.x).abs() < 3.0 && (at.y - was.1.y).abs() < 3.0);
    assert_eq!((r.world.dolls().1, r.world.dolls().2), (was.0.1, was.0.2));
    assert!(r.world.dolls_whole().0);
}

#[test]
fn a_corpse_hurts_nobody_but_when_a_foe_hurls_it() {
    let hit = |hurled: bool| {
        let mut r = quiet();
        r.p.a = Actor::new(330.0, 300.0, 8, 14);
        slain(&mut r, Foe::Guard, 256.0, None);
        run(&mut r, 120);
        let s = r.world.bodies.iter().position(|b| b.as_ref().is_some_and(|b| b.limb != Limb::No && b.count() > 20)).unwrap();
        if hurled {
            r.hurl(s, 74.0, -4.0);
        } else {
            r.world.fling(1, Vector::new(300.0, -120.0));
        }
        (r.p.hp, r.p.safe) = (1e6, 0);
        for _ in 0..60 {
            r.tick(&Input::default());
        }
        1e6 - r.p.hp
    };
    assert_eq!(hit(false), 0.0);
    assert!(hit(true) > 3.0, "{}", hit(true));
}

// ----------------------------------------------------------------- the living

/// A foe that has just been blown off its feet.
fn toppled(kind: Foe) -> Run {
    let mut r = quiet();
    let i = put(&mut r, kind, None, 256.0, 300.0);
    (r.mobs[i].hp, r.mobs[i].max_hp) = (500.0, 500.0);
    r.wound_by(i, 80.0, 180.0, -160.0, Blow::Boom);
    r
}

#[test]
fn a_foe_knocked_down_gets_up_where_it_lies_with_the_health_it_had() {
    for kind in [Foe::Skeleton, Foe::Archer, Foe::Guard, Foe::Imp, Foe::Spider, Foe::Hound] {
        let mut r = toppled(kind);
        run(&mut r, 2);
        assert!(r.mobs[0].limp.lies() && limbs(&r) > 1, "{kind:?} stands");
        let mut lay = (0.0, 0.0);
        let up = (0..600).find(|_| {
            if let Some((at, _)) = r.world.trunk(1) {
                lay = (at.x, at.y);
            }
            run(&mut r, 1);
            assert!(r.world.dolls_whole().0);
            !r.mobs[0].limp.lies()
        });
        assert!(up.is_some_and(|t| t > 40 && t < 280), "{kind:?}: {up:?}");
        let m = &r.mobs[0];
        let (x, y) = m.a.mid();
        assert!((x - lay.0).abs() < 6.0 && (y - lay.1).abs() < 14.0, "{kind:?} lay at {lay:?} and stands at {x} {y}");
        assert!(m.hp > 380.0 && m.hp <= 420.0, "{kind:?}: {} left", m.hp);
        assert_eq!((limbs(&r), r.kills), (0, 0), "nothing of it lies about still");
        run(&mut r, 60);
        assert!(r.mobs[0].a.ground && !r.mobs[0].limp.lies(), "{kind:?}");
    }
}

#[test]
fn the_heavy_keep_their_feet() {
    for kind in [Foe::Brute, Foe::Golem, Foe::Mimic, Foe::Coil, Foe::Warden, Foe::Queen, Foe::King] {
        let mut r = toppled(kind);
        run(&mut r, 5);
        assert!(!r.mobs[0].limp.lies(), "{kind:?}");
    }
}

#[test]
fn whoever_is_thrown_against_a_wall_is_hurt_by_it() {
    let run_into = |wall: bool| {
        let mut r = quiet();
        if wall {
            fill(&mut r, 290, 200, 20, 100, STONE);
        }
        let i = put(&mut r, Foe::Imp, None, 262.0, 300.0);
        (r.mobs[i].hp, r.mobs[i].max_hp) = (500.0, 500.0);
        r.wound_by(i, 80.0, 400.0, -90.0, Blow::Boom);
        let hp = r.mobs[i].hp;
        run(&mut r, 14);
        hp - r.mobs[0].hp
    };
    let (open, wall) = (run_into(false), run_into(true));
    assert!(open < 1.0 && wall > 3.0, "{open} {wall}");
}

#[test]
fn one_that_dies_lying_down_counts_once_and_stays_down() {
    let mut r = toppled(Foe::Archer);
    run(&mut r, 30);
    assert!(r.mobs[0].limp.lies());
    r.wound(0, 1e3, 50.0, 0.0);
    run(&mut r, 300);
    assert!(r.mobs.is_empty() && r.kills == 1);
    assert!(limbs(&r) > 1 && r.world.dolls().0 == 0 && r.world.stats().1 == 0);
}

#[test]
fn a_husk_cut_down_while_it_lies_leaves_one_heap() {
    let mut r = toppled(Foe::Husk);
    run(&mut r, 30);
    let hp = r.mobs[0].hp;
    r.wound(0, hp + 1.0, 10.0, 0.0);
    run(&mut r, 3);
    assert!(r.mobs.is_empty() && r.hunt.heaps.len() == 1);
    assert_eq!(limbs(&r), 0);
}

// ----------------------------------------------------------------- the player

#[test]
fn the_player_drops_and_the_world_goes_on() {
    for class in CLASSES {
        let mut r = hall();
        r.p = Player::new(class);
        r.p.a = Actor::new(256.0, 300.0, 8, 14);
        r.p.hp = 5.0;
        r.hurt(50.0, 200.0, -140.0);
        for _ in 0..300 {
            r.tick(&Input::default());
        }
        assert_eq!(r.state, State::Dead);
        // Body and weapon, and the body where the player is.
        assert!(limbs(&r) == 7 && r.world.dolls().2 == 5, "{class:?}: {:?}", r.world.dolls());
        let (at, _) = r.world.trunk(r.laid.unwrap()).unwrap();
        assert!((r.p.a.mid().0 - at.x).abs() < 1.0 && at.x > 262.0 && at.y > 285.0, "{class:?}: {} {}", at.x, at.y);
        assert_eq!(r.world.stats().1, 0, "{class:?}");
    }
}

// ------------------------------------------------------------------- pictures

/// A strip of film: moments of a scene side by side, a row to each take.
struct Film {
    w: usize,
    h: usize,
    across: usize,
    px: Vec<[u8; 3]>,
}

impl Film {
    fn new(across: usize, down: usize, w: usize, h: usize) -> Film {
        Film { w, h, across, px: vec![[70, 62, 84]; across * down * w * h] }
    }

    /// Takes a picture of the world around (`cx`, `cy`).
    fn shoot(&mut self, r: &Run, col: usize, row: usize, cx: i32, cy: i32) {
        let (x0, y0) = (cx - self.w as i32 / 2, cy - self.h as i32 / 2);
        for i in 0..(self.w - 1) * (self.h - 1) {
            let (x, y) = ((i % (self.w - 1)) as i32, (i / (self.w - 1)) as i32);
            let c = r.world.grid.raw(x0 + x, y0 + y);
            let m = (c >> 8) as Mat;
            let mut p = if m == EMPTY || m == BODY { [44, 38, 54] } else { rgb(color(m, c as u8)) };
            for b in r.world.bodies.iter().flatten() {
                let at = r.world.place(b);
                let (dx, dy) = ((x0 + x) as f32 + 0.5 - at.x, (y0 + y) as f32 + 0.5 - at.y);
                let (u, v) = (dx * at.cos + dy * at.sin + b.cx, dy * at.cos - dx * at.sin + b.cy);
                if u >= 0.0 && v >= 0.0 && (u as i32) < b.w && (v as i32) < b.h && b.px[(v as i32 * b.w + u as i32) as usize] >> 24 > 0 {
                    p = rgb(b.px[(v as i32 * b.w + u as i32) as usize]);
                }
            }
            for m in r.mobs.iter().filter(|m| !m.limp.lies()) {
                p = sprite(&art::foe(m.kind)[0], &m.a, m.limp.lean(), x0 + x, y0 + y).unwrap_or(p);
            }
            if r.state == State::Play && r.p.hp < 1e5 {
                p = sprite(&art::player(r.p.class)[0], &r.p.a, 0.0, x0 + x, y0 + y).unwrap_or(p);
            }
            self.px[(row * self.h + y as usize) * self.across * self.w + col * self.w + x as usize] = p;
        }
    }

    fn save(&self, name: &str) {
        let Some(to) = std::env::var_os("FILMS") else { return };
        let mut ppm = format!("P6 {} {} 255\n", self.across * self.w, self.px.len() / self.across / self.w).into_bytes();
        ppm.extend(self.px.iter().flatten());
        std::fs::write(std::path::Path::new(&to).join(name).with_extension("ppm"), ppm).unwrap();
    }
}

fn rgb(c: u32) -> [u8; 3] {
    let c = c.to_le_bytes();
    [c[0], c[1], c[2]]
}

/// The colour of a sprite at a cell, if it covers that.
fn sprite(p: &art::Pic, a: &Actor, lean: f32, x: i32, y: i32) -> Option<[u8; 3]> {
    let (dx, dy) = (x as f32 + 0.5 - a.mid().0, y as f32 + 0.5 - a.y - a.h as f32);
    let (s, c) = lean.sin_cos();
    let (u, v) = ((dx * c + dy * s) * a.face + p.w as f32 / 2.0, dy * c - dx * s + p.h as f32);
    let inside = u >= 0.0 && v >= 0.0 && (u as i32) < p.w && (v as i32) < p.h;
    inside.then(|| p.px[(v as i32 * p.w + u as i32) as usize]).filter(|c| c >> 24 > 0).map(rgb)
}

const MOMENTS: [u32; 10] = [0, 4, 9, 15, 23, 33, 47, 66, 95, 150];

/// Films how each foe of a list takes something, into the folder $FILMS.
fn film(name: &str, cast: &[Foe], (w, h): (usize, usize), at: (f32, f32), set: impl Fn(&mut Run), deal: impl Fn(&mut Run, usize)) {
    let mut f = Film::new(MOMENTS.len(), cast.len(), w, h);
    for (row, &kind) in cast.iter().enumerate() {
        let mut r = hall();
        r.p.a = Actor::new(60.0, 300.0, 8, 14);
        set(&mut r);
        for _ in 0..30 {
            r.world.step();
        }
        let i = put(&mut r, kind, None, at.0, at.1);
        r.mobs[i].phase = 1;
        for t in 0..=MOMENTS[MOMENTS.len() - 1] {
            if let Some(col) = MOMENTS.iter().position(|m| *m == t) {
                // The camera goes along with the body.
                let (x, y) = r.world.trunk(1).map_or(at, |(p, _)| (p.x, p.y + 10.0));
                f.shoot(&r, col, row, x as i32, y as i32 - h as i32 / 4);
            }
            if t == 0 {
                deal(&mut r, i);
            }
            r.freeze = 0;
            r.tick(&Input::default());
        }
    }
    f.save(name);
}

/// Every way to go, on film: `--ignored`, with $FILMS set to a folder.
#[test]
#[ignore]
fn films() {
    use Foe::*;
    let people = [Archer, Skeleton, Guard, Imp, Bomber, Shaman, Frost, Husk, Spider, Brute];
    let others = [Bat, Sporeling, Golem, Burrower, Mimic, Sentry, Hound, Coil, Scarab, Slime];
    let bosses = [Warden, Queen, Smelter, King];
    let bare = |_: &mut Run| {};
    let kill = |vx: f32, vy: f32, over: f32, how: Blow| move |r: &mut Run, i: usize| {
        r.mobs[i].hp = 1.0;
        let hp = r.mobs[i].max_hp * over + 1.0;
        r.wound_by(i, hp, vx, vy, how);
        if r.mobs[i].hp > 0.0 {
            r.mobs[i].hp = 0.0;
        }
    };
    let steps = |r: &mut Run| {
        for i in 0..6 {
            fill(r, 236 + i * 9, 252 + i * 8, 9, 48 - i * 8, STONE);
        }
        fill(r, 200, 252, 36, 48, STONE);
    };
    film("blade", &people, (72, 40), (256.0, 300.0), bare, kill(170.0, -80.0, 0.2, Blow::Blade));
    film("blade2", &others, (72, 40), (256.0, 300.0), bare, kill(170.0, -80.0, 0.2, Blow::Blade));
    film("hammer", &people, (110, 60), (256.0, 300.0), bare, kill(420.0, -160.0, 0.7, Blow::Rubble));
    film("boom", &people, (110, 70), (256.0, 300.0), bare, kill(200.0, -190.0, 0.8, Blow::Boom));
    film("stairs", &people, (110, 90), (230.0, 252.0), steps, kill(220.0, -60.0, 0.1, Blow::Blade));
    film("poison", &people, (60, 40), (256.0, 300.0), bare, |r, i| r.mobs[i].hp = 0.0);
    film("fire", &people, (60, 40), (256.0, 300.0), bare, |r, i| (r.mobs[i].hp, r.mobs[i].status.burn) = (0.0, 100));
    film("water", &people, (72, 70), (256.0, 280.0), |r| fill(r, 200, 262, 120, 38, WATER), kill(100.0, -40.0, 0.1, Blow::Blade));
    film("bosses", &bosses, (110, 60), (256.0, 300.0), bare, kill(170.0, -80.0, 0.1, Blow::Blade));
    film("down", &people, (110, 60), (256.0, 300.0), bare, |r, i| {
        r.mobs[i].hp = 1e4;
        r.wound_by(i, r.mobs[i].max_hp * 0.3, 260.0, -200.0, Blow::Boom);
    });
    let mut f = Film::new(MOMENTS.len(), CLASSES.len(), 90, 60);
    for (row, class) in CLASSES.into_iter().enumerate() {
        let mut r = hall();
        r.p = Player::new(class);
        r.p.a = Actor::new(256.0, 300.0, 8, 14);
        r.p.a.face = if row % 2 == 0 { 1.0 } else { -1.0 };
        r.p.hp = 5.0;
        for t in 0..=150 {
            if let Some(col) = MOMENTS.iter().position(|m| *m == t) {
                let x = r.world.trunk(1).map_or(256.0, |(p, _)| p.x);
                f.shoot(&r, col, row, x as i32, 280);
            }
            if t == 0 {
                r.hurt(50.0, -160.0 * r.p.a.face, -120.0);
            }
            r.freeze = 0;
            r.tick(&Input::default());
        }
    }
    f.save("player");
}
