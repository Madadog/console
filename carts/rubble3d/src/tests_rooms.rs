//! Machines, twists, and the rooms of the dungeon kinds.

use crate::arms::*;
use crate::dens::*;
use crate::foes::Kind;
use crate::gen::{den, Room};
use crate::player::Hero;
use crate::machines::*;
use crate::maths::*;
use crate::run::*;
use crate::stuff::*;
use crate::tests::*;

/// A field with a roof and one machine, and the player at `me`.
fn with(what: Gadget, p: V3, d: V3, me: V3) -> Run {
    let mut r = field(Class::Sword);
    fill(&mut r.site.w, [40, 60, 40], [160, 70, 160], BRICK);
    r.site.w.begin();
    r.me.p = me;
    r.machines = vec![Machine::new(what, p, d)];
    r
}

/// Every machine that hurts shows it first, hurts who stays, and not who is
/// well away from it.
#[test]
fn machines_warn_then_hurt() {
    let up = V3::UP;
    let x = v3(1.0, 0.0, 0.0);
    for (what, p, d) in [
        (Gadget::Press(38), v3(100.0, 60.0, 100.0), up),
        (Gadget::Vent, v3(100.0, 10.0, 100.0), up),
        (Gadget::Darts, v3(62.0, 18.0, 100.0), x),
        (Gadget::Dynamo, v3(88.0, 10.0, 100.0), up),
    ] {
        for (away, me) in [(false, v3(100.0, 10.0, 100.0)), (true, v3(100.0, 10.0, 170.0))] {
            let mut r = with(what, p, d, me);
            fill(&mut r.site.w, [54, 10, 90], [61, 30, 110], BRICK);
            fill(&mut r.site.w, [80, 8, 80], [120, 10, 120], IRON);
            r.site.w.begin();
            let (mut warned, mut hurt) = (None, None);
            for t in 0..700 {
                r.hero.hp = 500.0;
                r.me.p = if away { me } else { v3(me.x, r.me.p.y, me.z) };
                r.tick(&Input::default());
                if r.machines[0].beat == Beat::Warn && warned.is_none() {
                    warned = Some(t);
                }
                if r.hero.hp < 500.0 && hurt.is_none() {
                    hurt = Some(t);
                }
            }
            assert!(!r.machines[0].broken, "{what:?}");
            if away {
                assert_eq!(hurt, None, "{what:?} hurts from afar");
            } else {
                let (w, h) = (warned.unwrap_or_else(|| panic!("{what:?} never warned")), hurt.unwrap_or_else(|| panic!("{what:?} never hurt")));
                assert!(h >= w + 20, "{what:?} warned at {w}, hurt at {h}");
            }
        }
    }
}

/// Foes suffer from machines too, belts take one along, spouts pour, and a
/// machine whose hold is gone stops.
#[test]
fn machines_do_their_work() {
    let mut r = with(Gadget::Press(38), v3(100.0, 60.0, 100.0), V3::UP, v3(100.0, 10.0, 140.0));
    r.spawn(Kind::Skeleton, v3(100.0, 10.0, 100.0));
    let mut least = f32::MAX;
    for _ in 0..400 {
        r.hero.hp = 500.0;
        if let Some(f) = r.foes.first_mut() {
            f.a.p = v3(100.0, f.a.p.y, 100.0);
        }
        r.tick(&Input::default());
        least = least.min(r.foes.first().map_or(0.0, |f| f.hp / f.most));
    }
    assert!(least < 0.6, "{least}");

    let mut r = with(Gadget::Belt(30), v3(100.0, 10.0, 100.0), v3(1.0, 0.0, 0.0), v3(80.0, 10.0, 100.0));
    (0..60).for_each(|_| r.tick(&Input::default()));
    assert!(r.me.p.x > 90.0, "{:?}", r.me.p);

    let mut r = with(Gadget::Spout(SAND), v3(100.0, 59.0, 100.0), V3::UP, v3(100.0, 10.0, 130.0));
    (0..300).for_each(|_| r.tick(&Input::default()));
    assert!(r.site.w.mat.iter().filter(|&&m| m == SAND).count() > 300);
    fill(&mut r.site.w, [90, 59, 90], [110, 70, 110], AIR);
    (0..40).for_each(|_| r.tick(&Input::default()));
    assert!(r.machines[0].broken);
}

fn twisted(t: Twist) -> Run {
    let mut r = field(Class::Sword);
    r.layer.twist = t;
    r.site.bodies.ease = 1.0 - t.falls();
    r
}

#[test]
fn twists_do_as_they_say() {
    // Feather: higher, and longer in the air.
    let jump = |t: Twist| {
        let mut r = twisted(t);
        let from = r.me.p.y;
        let mut top = 0.0f32;
        for k in 0..120 {
            r.tick(&Input { jump: (5..45).contains(&k), ..Default::default() });
            top = top.max(r.me.p.y - from);
        }
        top
    };
    let (plain, feather) = (jump(Twist::Plain), jump(Twist::Feather));
    assert!(plain > 5.0 && feather > plain * 1.4, "{plain} {feather}");

    // Tremors: something falls, and it is said first.
    let mut r = twisted(Twist::Quake);
    let (mut said, mut fell) = (false, 0);
    for _ in 0..1100 {
        r.hero.hp = 500.0;
        r.tick(&Input::default());
        said |= r.cues.iter().any(|c| matches!(c, Cue::Say(_)));
        r.cues.clear();
        fell = fell.max(r.omens.len());
    }
    assert!(said && fell >= 5, "{said} {fell}");
}

/// A tide comes in where the player is, and is gone at the end.
#[test]
fn tides_come_and_go() {
    let mut r = Run::at(Hero::new(Class::Sword), 3, 5);
    r.layer.twist = Twist::Flood;
    let wet = |r: &Run| r.site.w.mat.iter().filter(|&&m| m == WATER).count() as i64;
    let mut most = 0;
    let before = wet(&r);
    for t in 0..1600 {
        r.hero.hp = 500.0;
        r.foes.clear();
        r.tick(&Input::default());
        if t % 200 == 0 {
            most = most.max(wet(&r) - before);
        }
    }
    let left = wet(&r) - before;
    assert!(most > 20_000, "{most}");
    assert!(left < most / 4, "{left} of {most} left");
}

/// Every kind of dungeon turns up, and so do the rooms and twists there are.
#[test]
fn dungeons_have_rooms_of_their_own() {
    let mut names = std::collections::BTreeSet::new();
    let mut twists = std::collections::BTreeSet::new();
    let mut own: Vec<Room> = Vec::new();
    for seed in 0..400 {
        for depth in 1..=7 {
            let d = den(depth, seed);
            names.insert(d.name);
            twists.insert(Twist::of(depth, seed).text().0);
            let mut rng = Rng::new(seed as u64);
            for _ in 0..4 {
                let k = d.room(&mut rng, &[Room::Hall]);
                if !own.contains(&k) {
                    own.push(k);
                }
            }
            assert!(depth > 1 || d.own.is_empty(), "the first layer is plain");
        }
    }
    assert_eq!(names.len(), 28, "{names:?}");
    assert_eq!(twists.len(), 9);
use Room::*;
    for k in [
        Gaol, Barracks, Gallows, Tower, Seam, Geode, Aqueduct, Sanctum, Silo, Caldera, Niches, Nave, Crevasse, Glacier, Court, Roots, Comb, Nest, Clock, Works, Dynamo, Pyramid,
        Tomb, Street, Colonnade,
    ] {
        assert!(own.contains(&k), "{k:?} never comes");
    }
}
