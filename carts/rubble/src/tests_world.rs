//! Tests of chains, bridges, holding on, and the materials.

use crate::cells::*;
use crate::chains::*;
use crate::gen::*;
use crate::sim::*;
use crate::tests::*;
use crate::world::*;
use rapier2d::prelude::Vector;

fn load_at(w: &World) -> (f32, f32) {
    let End::Body(s, ..) = w.chains[0].bottom else { panic!("no load") };
    let b = w.bodies[s as usize].as_ref().unwrap();
    let p = w.place(b);
    (p.x, p.y)
}

fn fill(w: &mut World, x0: i32, y0: i32, bw: i32, bh: i32, m: Mat) {
    for y in y0..y0 + bh {
        for x in x0..x0 + bw {
            w.grid.set(x, y, cell(m, 7));
        }
    }
}

// ---------------------------------------------------------------------- chains

#[test]
fn a_load_hangs_still_and_sleeps() {
    for load in [Load::Block(20, 14, STONE), Load::Block(44, 20, IRON), Load::Block(12, 12, WOOD), Load::Prop(Prop::Boulder), Load::Bare] {
        for len in [20, 50, 95] {
            let mut w = arena();
            w.hang(250, 20, len, load);
            let c = &w.chains[0];
            assert!((c.len() - len as f32).abs() < 0.1 && c.held());
            let before = if load == Load::Bare { c.point(999.0) } else { load_at(&w) };
            let mut worst = 0.0f32;
            for _ in 0..300 {
                w.step();
                worst = worst.max(w.chain_stats().1);
            }
            let after = if load == Load::Bare { w.chains[0].point(999.0) } else { load_at(&w) };
            assert!((after.1 - before.1).abs() < 2.0 && (after.0 - before.0).abs() < 1.0, "{load:?} on {len}: {before:?} to {after:?}");
            assert!(worst < 1.5, "{load:?} on {len}: joints {worst} apart");
            assert!(w.chain_stats().0, "{load:?} on {len} is asleep");
            assert_eq!(w.stats().1, 0);
        }
    }
}

#[test]
fn a_shoved_load_swings_and_settles() {
    let mut w = arena();
    w.hang(250, 20, 60, Load::Block(20, 14, STONE));
    steps(&mut w, 60);
    let (x, y) = load_at(&w);
    let End::Body(s, ..) = w.chains[0].bottom else { panic!() };
    w.shove(s as usize, x, y, 1100.0, 0.0);
    let (mut lo, mut hi, mut gap, mut low) = (x, x, 0.0f32, y);
    for _ in 0..240 {
        w.step();
        let p = load_at(&w);
        (lo, hi, low) = (lo.min(p.0), hi.max(p.0), low.max(p.1));
        gap = gap.max(w.chain_stats().1);
    }
    assert!(hi - x > 20.0 && x - lo > 8.0, "swings both ways: {lo} {x} {hi}");
    assert!(gap < 2.5 && low - y < 4.0, "joints {gap} apart, {} lower", low - y);
    steps(&mut w, 1500);
    assert!((load_at(&w).0 - x).abs() < 2.0 && w.chain_stats().0, "comes to rest");
    // Blasts reach links as well.
    w.explode(270.0, 60.0, 24.0);
    steps(&mut w, 3);
    assert!(!w.chain_stats().0);
}

#[test]
fn a_cut_link_drops_the_load() {
    let mut w = arena();
    fill(&mut w, 200, 20, 100, 150, STONE);
    w.hang(250, 170, 60, Load::Block(20, 14, STONE));
    steps(&mut w, 60);
    assert!(!w.break_at(262, 200, 2, 0.0, 0.0));
    assert!(w.break_at(250, 200, 1, 0.0, 0.0));
    steps(&mut w, 90);
    assert_eq!(w.chains.len(), 2);
    assert!(w.chains[0].held() && !w.chains[1].held());
    let y = |w: &World| w.bodies.iter().flatten().map(|b| w.place(b).y).fold(0.0, f32::max);
    assert!(y(&w) > 285.0, "the load is down, at {}", y(&w));
    assert!(w.chains[1].links.iter().all(|l| l.pos.y > 200.0 && l.pos.y < 300.0), "its chain lies with it");
    steps(&mut w, 1000);
    assert_eq!(w.chains.len(), 1, "litter goes");
    assert_eq!(w.stats().0, 1, "the load stays");
}

#[test]
fn broken_anchors_and_loads_let_go() {
    // The anchor's cell goes.
    let mut w = arena();
    fill(&mut w, 200, 20, 100, 12, STONE);
    w.hang(250, 32, 40, Load::Block(20, 14, STONE));
    steps(&mut w, 30);
    w.carve(250.5, 30.0, 3.0, 3, 0.0, 0.0);
    steps(&mut w, 90);
    assert!(w.chains.iter().all(|c| !c.held()));
    assert!(w.bodies.iter().flatten().any(|b| w.place(b).y > 280.0));

    // The anchor's piece of wall comes down whole, with the chain still on.
    let mut w = arena();
    fill(&mut w, 240, 20, 3, 20, STONE);
    fill(&mut w, 230, 40, 40, 10, STONE);
    w.hang(250, 50, 40, Load::Block(20, 14, STONE));
    steps(&mut w, 30);
    for x in 238..246 {
        w.break_at(x, 30, 3, 0.0, 0.0);
    }
    steps(&mut w, 4);
    assert!(matches!(w.chains[0].top, End::Body(..)), "{:?}", w.chains[0].top);
    steps(&mut w, 120);
    assert!(w.bodies.iter().flatten().all(|b| w.place(b).y > 230.0));

    // The load is cut in two: the half with the hook stays up.
    let mut w = arena();
    w.hang(250, 20, 60, Load::Block(20, 24, WOOD));
    steps(&mut w, 30);
    for x in 230..270 {
        w.break_at(x, 92, 2, 0.0, 0.0);
    }
    steps(&mut w, 120);
    assert!(w.stats().0 >= 2);
    assert!(matches!(w.chains[0].bottom, End::Body(..)));
    assert!(load_at(&w).1 < 100.0, "{:?}", load_at(&w));
    // Shattered, there is nothing left to hold.
    w.carve(250.0, 85.0, 20.0, 2, 0.0, 0.0);
    steps(&mut w, 60);
    assert_eq!(w.chains[0].bottom, End::Free);
}

#[test]
fn fire_and_lava_eat_through_chains() {
    let mut w = arena();
    w.hang(250, 20, 60, Load::Block(20, 14, STONE));
    for _ in 0..400 {
        for x in 246..256 {
            if w.grid.mat(x, 50) == EMPTY {
                w.grid.set_mat(x, 50, FIRE);
            }
        }
        w.step();
    }
    assert!(w.chains[0].bottom == End::Free, "burned through");
}

#[test]
fn chains_never_pass_through_walls() {
    let mut w = arena();
    fill(&mut w, 290, 20, 6, 160, STONE);
    w.hang(270, 20, 70, Load::Block(12, 12, IRON));
    steps(&mut w, 30);
    for _ in 0..10 {
        w.sway(270.0, 60.0, 60.0, 600.0, 0.0);
        steps(&mut w, 25);
        assert!(w.chains.iter().flat_map(|c| &c.links).all(|l| l.pos.x < 291.5));
    }
}

#[test]
fn chains_come_back_when_the_window_does() {
    let mut f = Floor::new(4, 2, FIRST);
    for r in &mut f.rooms {
        r.things.clear();
    }
    f.rooms[0].things.push((Thing::Chain(50, Load::Block(20, 14, STONE)), 150, 40));
    f.rooms[0].things.push((Thing::Chain(40, Load::Bare), 190, 40));
    f.rooms[0].things.push((Thing::Chain(40, Load::Block(16, 10, WOOD)), 210, 40));
    f.rooms[0].things.push((Thing::Bridge(90), 120, 60));
    let mut w = World::new(f);
    w.focus(256.0, 200.0);
    steps(&mut w, 100);
    let cut = w.chains[1].point(20.0);
    w.break_at(cut.0 as i32, cut.1 as i32, 1, 0.0, 0.0);
    steps(&mut w, 200);
    let tell = |w: &World| {
        let mut v: Vec<(u32, usize, i32, i32, bool)> = w.chains.iter().map(|c| (c.id, c.links.len(), c.links[0].pos.x as i32, c.links[0].pos.y as i32, c.held())).collect();
        v.sort();
        (v, w.stats().0)
    };
    let before = tell(&w);
    assert!(before.0.len() >= 4, "{before:?}");
    for x in [360.0, 460.0, 560.0, 700.0, 900.0, 1200.0] {
        w.focus(x, 200.0);
        steps(&mut w, 20);
    }
    assert!(w.chains.is_empty(), "all put away");
    for x in [900.0, 700.0, 560.0, 460.0, 360.0, 256.0] {
        w.focus(x, 200.0);
        steps(&mut w, 20);
    }
    let after = tell(&w);
    assert_eq!(before.0.len(), after.0.len());
    assert_eq!(before.1, after.1);
    for (a, b) in before.0.iter().zip(&after.0) {
        assert!(a.0 == b.0 && a.1 == b.1 && a.4 == b.4 && (a.2 - b.2).abs() < 3 && (a.3 - b.3).abs() < 3, "{a:?} {b:?}");
    }
}

#[test]
fn a_fallen_load_crushes() {
    let mut r = start(Class::Sword);
    foe(&mut r, -20.0);
    let (x, y) = r.mobs[0].a.mid();
    let hp = r.mobs[0].hp;
    r.mobs[0].status.frozen = 100;
    r.world.hang(x as i32, y as i32 - 100, 20, Load::Block(18, 14, STONE));
    let c = r.world.chains.last().unwrap().point(8.0);
    for i in 0..60 {
        if i == 3 {
            assert!(r.world.break_at(c.0 as i32, c.1 as i32, 1, 0.0, 0.0));
        }
        r.tick(&Input::default());
    }
    assert!(r.mobs.is_empty() || r.mobs[0].hp < hp - 8.0);
}

#[test]
fn too_heavy_a_load_snaps_its_chain() {
    let mut w = arena();
    w.hang(250, 20, 60, Load::Block(60, 30, STONE));
    steps(&mut w, 200);
    assert!(w.chains[0].held() && load_at(&w).1 < 120.0, "bears a big block");
    let mut w = arena();
    w.hang(250, 20, 60, Load::Block(70, 46, IRON));
    steps(&mut w, 200);
    assert!(w.chains.iter().all(|c| !c.held() || c.bottom == End::Free));
}

#[test]
fn a_long_board_tips_under_a_foot() {
    let mut r = alone(100.0);
    fill(&mut r.world, 249, 285, 3, 15, STONE);
    let s = block(&mut r.world, 250, 283, 70, 4, WOOD);
    hold(&mut r, Input::default(), 60);
    r.p.a = Actor::new(278.0, 270.0, 8, 14);
    hold(&mut r, Input::default(), 60);
    assert!(r.world.bodies[s].as_ref().unwrap().pose.sin > 0.2, "{:?}", r.world.bodies[s].as_ref().unwrap().pose);
}

// --------------------------------------------------------------------- bridges

/// The player alone in an empty box, standing at `x` on its floor.
fn alone(x: f32) -> Run {
    let mut r = on_floor(3, Class::Sword);
    r.mobs.clear();
    r.loot.clear();
    r.torches.clear();
    r.world = arena();
    r.p.a = Actor::new(x, 300.0, 8, 14);
    r.view = Some((256.0, 256.0));
    r
}

fn hold(r: &mut Run, i: Input, n: u32) {
    for _ in 0..n {
        r.tick(&i);
    }
}

#[test]
fn a_bridge_can_be_walked_over() {
    let mut r = alone(100.0);
    fill(&mut r.world, 20, 200, 130, 100, STONE);
    fill(&mut r.world, 330, 200, 162, 100, STONE);
    r.world.bridge(150, 200, 330, 200);
    assert_eq!(r.world.chains.len(), 1);
    r.p.a = Actor::new(120.0, 200.0, 8, 14);
    hold(&mut r, Input::default(), 240);
    assert!(r.world.chain_stats().0, "a bridge at rest sleeps");
    let sag = r.world.chains[0].links.iter().map(|l| l.pos.y).fold(0.0, f32::max);
    assert!((202.0..220.0).contains(&sag), "sags to {sag}");
    let mut t = 0;
    let (mut top, mut off) = (300.0f32, 0);
    while r.p.a.x < 340.0 && t < 260 {
        let y = r.p.a.y;
        r.tick(&Input { walk: 1, ..Default::default() });
        assert!((r.p.a.y - y).abs() < 6.0, "thrown about at {}: {y} to {}", r.p.a.x, r.p.a.y);
        off += !r.p.a.ground as i32;
        top = top.min(r.p.a.y);
        t += 1;
    }
    assert!(r.p.a.x >= 340.0, "stuck at {} {}", r.p.a.x, r.p.a.y);
    assert!(top > 170.0 && off < 25, "off the planks for {off} ticks");
    // Standing on it is steady too; and one can drop through.
    r.p.a = Actor::new(240.0, sag - 6.0, 8, 14);
    hold(&mut r, Input::default(), 200);
    let y = r.p.a.y;
    hold(&mut r, Input::default(), 60);
    assert!(r.p.a.ground && (r.p.a.y - y).abs() < 1.5, "{y} {}", r.p.a.y);
    hold(&mut r, Input { down: true, ..Default::default() }, 60);
    assert!(r.p.a.y > 270.0);
}

#[test]
fn a_bridge_cut_at_one_end_is_a_ladder() {
    let mut r = alone(100.0);
    fill(&mut r.world, 20, 150, 130, 150, STONE);
    fill(&mut r.world, 280, 150, 212, 150, STONE);
    r.world.bridge(150, 150, 280, 150);
    r.p.a = Actor::new(190.0, 300.0, 8, 14);
    hold(&mut r, Input::default(), 100);
    // Slice through a plank near the right end.
    for y in 140..175 {
        r.world.break_at(262, y, 2, 0.0, 0.0);
    }
    hold(&mut r, Input::default(), 500);
    let c = r.world.chains.iter().max_by_key(|c| c.links.len()).unwrap();
    let low = c.links.iter().map(|l| l.pos.y).fold(0.0, f32::max);
    assert!(low > 225.0, "hangs down to {low}");
    // And it can be climbed.
    let l = c.links.last().unwrap().pos;
    r.p.a = Actor::new(l.x, l.y + 8.0, 8, 14);
    hold(&mut r, Input { up: true, ..Default::default() }, 100);
    assert!(r.p.hang.is_some() && r.p.a.y < l.y - 40.0, "{:?} {} {}", r.p.hang, r.p.a.y, l.y);
}

// ------------------------------------------------------------------ hanging on

#[test]
fn the_player_climbs_swings_and_leaps() {
    let up = Input { up: true, jump_held: true, ..Default::default() };
    let mut r = alone(250.0);
    fill(&mut r.world, 150, 170, 200, 10, BEDROCK);
    r.world.hang(250, 180, 112, Load::Bare);
    hold(&mut r, Input::default(), 30);
    assert!(r.p.hang.is_none());
    // Whoever runs and jumps goes past it with the key held.
    r.p.a.x -= 30.0;
    r.tick(&Input { walk: 1, jump: true, jump_held: true, ..Default::default() });
    for _ in 0..50 {
        r.tick(&Input { walk: 1, jump_held: true, ..Default::default() });
        assert!(r.p.hang.is_none(), "caught on the way past");
    }
    r.p.a = Actor::new(250.0, 300.0, 8, 14);
    hold(&mut r, Input::default(), 80);
    assert!(r.p.hang.is_none() && r.p.a.ground);
    // Either key takes hold of it, and climbs.
    r.tick(&Input { jump: true, jump_held: true, ..Default::default() });
    assert!(r.p.hang.is_some(), "takes hold");
    let y = r.p.a.y;
    hold(&mut r, Input { jump_held: true, ..Default::default() }, 30);
    assert!(r.p.a.y < y - 15.0);
    let y = r.p.a.y;
    hold(&mut r, up, 100);
    assert!(r.p.a.y < y - 60.0, "climbs from {y} to {}", r.p.a.y);
    let y = r.p.a.y;
    hold(&mut r, Input::default(), 60);
    assert!((r.p.a.y - y).abs() < 3.0, "stays put");
    hold(&mut r, Input { down: true, ..Default::default() }, 25);
    assert!(r.p.a.y > y + 25.0);
    // Swinging in time builds up.
    let (mut lo, mut hi) = (999.0f32, 0.0f32);
    for _ in 0..500 {
        let v = r.p.a.vx;
        r.tick(&Input { walk: if v >= 0.0 { 1 } else { -1 }, ..Default::default() });
        let x = r.p.a.mid().0;
        (lo, hi) = (lo.min(x), hi.max(x));
    }
    assert!(hi - lo > 60.0, "swings {}", hi - lo);
    assert!(r.p.hang.is_some() && r.world.chain_stats().1 < 3.0);
    let mut t = 0;
    while r.p.a.vx < 70.0 && t < 300 {
        t += 1;
        r.tick(&Input { walk: 1, ..Default::default() });
    }
    let (x, y) = r.p.a.mid();
    r.tick(&Input { walk: 1, jump: true, jump_held: true, ..Default::default() });
    assert!(r.p.hang.is_none() && r.p.a.vy < -150.0 && r.p.a.vx > 100.0, "{} {}", r.p.a.vx, r.p.a.vy);
    hold(&mut r, Input { walk: 1, jump_held: true, ..Default::default() }, 20);
    assert!(r.p.a.mid().0 > x + 30.0 && r.p.a.mid().1 < y - 15.0);
}

#[test]
fn a_press_in_the_air_catches_and_down_lets_go() {
    for keys in [Input { jump: true, jump_held: true, walk: 1, ..Default::default() }, Input { jump: true, jump_held: true, up: true, ..Default::default() }] {
        let mut r = alone(200.0);
        fill(&mut r.world, 150, 170, 200, 10, BEDROCK);
        r.world.hang(250, 180, 112, Load::Bare);
        r.p.a = Actor::new(247.0, 250.0, 8, 14);
        r.p.a.vx = 60.0;
        r.tick(&keys);
        assert!(r.p.hang.is_some(), "caught");
        hold(&mut r, Input::default(), 5);
        r.tick(&Input { down: true, jump: true, jump_held: true, ..Default::default() });
        assert!(r.p.hang.is_none() && r.p.a.vy >= 0.0, "lets go without a leap");
        hold(&mut r, Input { down: true, jump_held: true, ..Default::default() }, 60);
        assert!(r.p.hang.is_none() && r.p.a.ground);
    }
    // From the top, straight up.
    let mut r = alone(250.0);
    fill(&mut r.world, 240, 170, 20, 10, BEAM);
    fill(&mut r.world, 240, 20, 3, 150, BEDROCK);
    r.world.hang(250, 180, 112, Load::Bare);
    hold(&mut r, Input { jump_held: true, ..Default::default() }, 140);
    r.tick(&Input { jump: true, jump_held: true, ..Default::default() });
    assert!(r.p.hang.is_none() && r.p.a.vy < -150.0);
    hold(&mut r, Input { walk: 1, jump_held: true, ..Default::default() }, 1);
    hold(&mut r, Input { jump_held: true, ..Default::default() }, 50);
    assert!(r.p.a.ground && r.p.a.y + 14.0 < 171.0, "on top of the beam: {}", r.p.a.y);
}

#[test]
fn a_blow_or_a_cut_ends_the_hold() {
    let up = Input { up: true, jump_held: true, ..Default::default() };
    let mut r = alone(250.0);
    fill(&mut r.world, 150, 170, 200, 10, BEDROCK);
    r.world.hang(250, 180, 112, Load::Bare);
    hold(&mut r, up, 60);
    assert!(r.p.hang.is_some());
    r.p.safe = 0;
    r.hurt(20.0, 90.0, -60.0);
    hold(&mut r, Input::default(), 6);
    assert!(r.p.hang.is_none());
    hold(&mut r, Input::default(), 90);
    hold(&mut r, up, 60);
    assert!(r.p.hang.is_some());
    let c = r.world.chains[0].point(8.0);
    r.world.cut_at(c.0 as i32, c.1 as i32);
    hold(&mut r, Input::default(), 90);
    assert!(r.p.a.ground, "falls with the chain");
    // It still works one-handed.
    let mut r = alone(250.0);
    fill(&mut r.world, 150, 170, 200, 10, BEDROCK);
    r.world.hang(250, 180, 112, Load::Bare);
    hold(&mut r, up, 60);
    let n = r.blows;
    hold(&mut r, Input { attack: true, aim: Some((300.0, 200.0)), ..Default::default() }, 10);
    assert!(r.blows > n && r.p.hang.is_some());
}

#[test]
fn hooks_bite_walls_and_drag_what_is_light() {
    let up_right = -std::f32::consts::FRAC_PI_4;
    let mut r = alone(200.0);
    fill(&mut r.world, 20, 20, 472, 200, STONE);
    hold(&mut r, Input::default(), 5);
    assert!(r.grapple(up_right));
    assert!(r.p.hang.is_some());
    let (mut far, x) = (0.0f32, r.p.a.mid().0);
    for _ in 0..70 {
        r.tick(&Input { walk: 1, ..Default::default() });
        far = far.max(r.p.a.mid().0 - x);
    }
    assert!(far > 50.0, "swings {far}");
    assert!(r.p.hang.is_some());
    r.tick(&Input { jump: true, walk: 1, ..Default::default() });
    assert!(r.p.hang.is_none());
    hold(&mut r, Input::default(), 80);
    assert!(r.world.chains.is_empty(), "the hook is gone");
    // Out of range.
    let mut r = alone(200.0);
    assert!(!r.grapple(-std::f32::consts::FRAC_PI_2));
    // A crate comes along; so does a foe.
    let s = r.world.add_body(12, 12, vec![cell(WOOD, 5); 144], Place::at(270.0, 292.0), Vector::ZERO, 0.0, Some(Prop::Crate)).unwrap();
    hold(&mut r, Input::default(), 5);
    assert!(r.grapple(0.0));
    hold(&mut r, Input::default(), 30);
    let x = r.world.place(r.world.bodies[s].as_ref().unwrap()).x;
    assert!(x < 245.0, "crate at {x}");
    foe(&mut r, -70.0);
    let x = r.mobs[0].a.x;
    assert!(r.grapple(std::f32::consts::PI));
    hold(&mut r, Input::default(), 15);
    assert!(r.mobs[0].a.x > x + 25.0);
}

#[test]
fn vines_can_be_climbed() {
    let mut r = alone(250.0);
    fill(&mut r.world, 248, 150, 4, 145, VINE);
    fill(&mut r.world, 240, 140, 20, 10, STONE);
    fill(&mut r.world, 20, 140, 220, 3, STONE);
    hold(&mut r, Input::default(), 5);
    assert!(r.p.a.ground && r.p.a.y > 284.0, "no standing on vines: {}", r.p.a.y);
    hold(&mut r, Input { up: true, ..Default::default() }, 100);
    assert!(r.p.a.y < 200.0, "{}", r.p.a.y);
    r.tick(&Input { jump: true, walk: 1, ..Default::default() });
    assert!(r.p.hang.is_none() && r.p.a.vy < 0.0);
}

// ------------------------------------------------------------------- materials

fn tank(w: &mut World, m: Mat) {
    fill(w, 198, 270, 2, 30, BEDROCK);
    fill(w, 260, 270, 2, 30, BEDROCK);
    fill(w, 200, 280, 60, 20, m);
}

#[test]
fn ice_and_snow_melt_and_water_freezes() {
    let mut w = arena();
    tank(&mut w, WATER);
    let n = w.freeze(230.0, 280.0, 12.0);
    assert!(n > 100 && count(&w.grid, ICE) == n as usize);
    steps(&mut w, 60);
    assert!(w.stats().0 >= 1, "a floe comes loose");
    let p = w.place(w.bodies.iter().flatten().next().unwrap());
    assert!(p.y < 292.0, "and floats, at {}", p.y);
    let mut w = arena();
    tank(&mut w, LAVA);
    assert!(w.freeze(230.0, 290.0, 8.0) > 100 && count(&w.grid, OBSIDIAN) > 100);

    let mut w = arena();
    fill(&mut w, 200, 290, 40, 10, ICE);
    fill(&mut w, 300, 290, 40, 10, SNOW);
    fill(&mut w, 200, 284, 40, 6, LAVA);
    for _ in 0..400 {
        for x in 300..340 {
            if w.grid.mat(x, 289) == EMPTY {
                w.grid.set_mat(x, 289, FIRE);
            }
        }
        w.step();
    }
    assert!(count(&w.grid, ICE) < 330 && count(&w.grid, SNOW) < 380, "{} {}", count(&w.grid, ICE), count(&w.grid, SNOW));
}

#[test]
fn ice_is_slippery_and_webs_hold() {
    let slide = |m: Mat| {
        let mut r = alone(100.0);
        fill(&mut r.world, 20, 296, 472, 4, m);
        r.p.a = Actor::new(100.0, 296.0, 8, 14);
        hold(&mut r, Input { walk: 1, ..Default::default() }, 90);
        let x = r.p.a.x;
        hold(&mut r, Input::default(), 60);
        r.p.a.x - x
    };
    assert!(slide(ICE) > slide(STONE) + 15.0, "{} {}", slide(ICE), slide(STONE));
    let mut r = alone(100.0);
    fill(&mut r.world, 110, 280, 300, 20, WEB);
    hold(&mut r, Input { walk: 1, ..Default::default() }, 90);
    assert!(r.p.a.x < 175.0, "{}", r.p.a.x);
    r.world.grid.set_mat(300, 279, FIRE);
    r.world.grid.set_mat(301, 280, FIRE);
    steps(&mut r.world, 300);
    assert!(count(&r.world.grid, WEB) < 300 && count(&r.world.grid, EMBER) == 0, "webs burn at once: {}", count(&r.world.grid, WEB));
}

#[test]
fn fungus_spores_and_poison() {
    let mut r = alone(230.0);
    fill(&mut r.world, 240, 280, 20, 20, FUNGUS);
    r.world.carve(245.0, 285.0, 6.0, 1, 0.0, 0.0);
    hold(&mut r, Input::default(), 30);
    assert!(count(&r.world.grid, SPORE) > 10);
    fill(&mut r.world, 215, 270, 25, 30, SPORE);
    hold(&mut r, Input::default(), 3);
    assert!(r.p.status.poison > 0);
    // The cloud thins out.
    r.world.carve(250.0, 290.0, 25.0, 3, 0.0, 0.0);
    steps(&mut r.world, 3000);
    assert!(count(&r.world.grid, SPORE) < 20, "{}", count(&r.world.grid, SPORE));
}

#[test]
fn nitre_goes_off_in_heaps_and_methane_flashes() {
    let mut w = arena();
    fill(&mut w, 200, 280, 60, 20, NITRE);
    for x in 230..236 {
        w.grid.set_mat(x, 279, FIRE);
    }
    let mut most = 0;
    let mut booms = 0;
    for _ in 0..400 {
        w.fx.clear();
        w.step();
        let n = w.fx.iter().filter(|f| matches!(f, Fx::Boom(..))).count();
        (most, booms) = (most.max(n), booms + n);
    }
    assert!((2..45).contains(&booms) && most == 1, "{booms} bursts, {most} at once");
    assert!(count(&w.grid, NITRE) < 200, "{}", count(&w.grid, NITRE));

    let mut w = arena();
    fill(&mut w, 150, 100, 150, 5, STONE);
    fill(&mut w, 150, 105, 5, 20, STONE);
    fill(&mut w, 295, 105, 5, 20, STONE);
    fill(&mut w, 200, 180, 40, 12, METHANE);
    steps(&mut w, 1500);
    let up = (0..150 * 24).filter(|i| w.grid.mat(150 + i % 150, 100 + i / 150) == METHANE).count();
    assert!(up > 430, "{up} of 480 cells gather under the slab");
    assert_eq!(w.grid.visited, 0, "and rest there");
    w.grid.set_mat(200, 107, FIRE);
    steps(&mut w, 200);
    assert!(count(&w.grid, METHANE) < 60);
}

#[test]
fn glass_and_ore_break_as_they_should() {
    let mut w = arena();
    fill(&mut w, 200, 290, 20, 10, GLASS);
    fill(&mut w, 300, 290, 20, 10, ORE);
    fill(&mut w, 400, 290, 20, 10, OBSIDIAN);
    assert!(w.carve(210.0, 295.0, 20.0, 1, 0.0, 0.0) == 200);
    assert!(w.carve(310.0, 295.0, 20.0, 2, 0.0, 0.0) == 0);
    assert!(w.carve(310.0, 295.0, 20.0, 3, 0.0, 0.0) == 200);
    assert!(w.carve(410.0, 295.0, 20.0, 3, 0.0, 0.0) == 0);
    steps(&mut w, 200);
    assert!(count(&w.grid, SAND) > 60 && count(&w.grid, COIN) > 60);
}

#[test]
fn shocks_run_through_water() {
    let mut w = arena();
    tank(&mut w, WATER);
    let pool = w.electrify(210.0, 275.0);
    assert_eq!(pool.cells.len(), 1200);
    assert!(!w.live.is_empty());
    assert!(pool.wets(&Actor::new(250.0, 296.0, 8, 14)));
    assert!(!pool.wets(&Actor::new(280.0, 300.0, 8, 14)));
    fill(&mut w, 229, 270, 2, 30, STONE);
    assert_eq!(w.conduct(210.0, 285.0).cells.len(), 29 * 20);
    assert!(w.conduct(400.0, 100.0).cells.is_empty());
}

// ----------------------------------------------------------------------- speed

#[test]
fn chains_are_cheap() {
    // Microseconds a step takes with this many chains: at rest, and with every
    // one of them swinging.
    let time = |chains: i32| {
        let mut w = World::new(Floor::new(4, 3, FIRST));
        w.focus(300.0, 256.0);
        steps(&mut w, 300);
        for i in 0..chains {
            w.hang(60 + i * 22, 40 + i % 3 * 8, 50, Load::Block(12, 10, STONE));
        }
        steps(&mut w, 900);
        // The best of ten goes, as other tests run at the same time.
        let clock = |w: &mut World, push: f32| {
            let go = |_| {
                w.sway(300.0, 60.0, 400.0, push, 0.0);
                let t = std::time::Instant::now();
                steps(w, 60);
                t.elapsed().as_secs_f64() * 1e6 / 60.0
            };
            (0..10).map(go).fold(f64::MAX, f64::min)
        };
        (clock(&mut w, 0.0), clock(&mut w, 60.0))
    };
    let (none, some) = (time(0), time(20));
    println!("a step takes {none:.0?} us without chains, {some:.0?} us with 20");
    assert!(some.0 < none.0 * 2.0 + 25.0, "at rest: {none:?} {some:?}");
    assert!(some.1 < 2000.0, "swinging: {none:?} {some:?}");
}

/// Everything at once, for a while, on many floors: nothing may panic, and no
/// chain may be left with a joint that came apart.
#[test]
fn chains_survive_rough_treatment() {
    for seed in 0..12 {
        let mut w = World::new(Floor::new(seed, 3, FIRST));
        let mut r = Rng::new(seed + 90);
        w.focus(300.0, 256.0);
        for i in 0..14 {
            let load = [Load::Bare, Load::Block(20, 14, STONE), Load::Prop(Prop::Keg), Load::Prop(Prop::Crate), Load::Block(40, 5, WOOD)][i as usize % 5];
            w.hang(70 + i * 30, r.range(30, 200), r.range(10, 90), load);
        }
        w.bridge(80, 130, 220, 130);
        w.bridge(280, 200, 400, 190);
        for t in 0..900 {
            let (x, y) = (r.range(60, 480) as f32, r.range(30, 320) as f32);
            match t % 40 {
                0 => w.explode(x, y, 26.0),
                10 => {
                    w.shatter(x, y, 14.0, 3, 50.0, 0.0);
                }
                20 => {
                    w.carve(x, y, 5.0, 2, 0.0, 0.0);
                }
                30 => w.focus(r.range(100, 1000) as f32, r.range(150, 500) as f32),
                _ => {}
            }
            w.step();
            assert!(w.stats().0 <= MAX_BODIES);
            assert!(w.chains.iter().flat_map(|c| &c.links).all(|l| l.pos.x.is_finite() && l.pos.y.is_finite()));
        }
    }
}

// ------------------------------------------------- falling through loose stuff

/// Drops a block of `bw` by `bw` cells from y = 60 and returns how long it
/// takes to y = 230, and how fast it is there. `sand` is called every tick.
fn drop_through(bw: i32, m: Mat, mut sand: impl FnMut(&mut World, u32)) -> (u32, f32) {
    let mut w = arena();
    let s = block(&mut w, 250, 60, bw, bw, m);
    for t in 0..400 {
        sand(&mut w, t);
        w.step();
        let Some(b) = w.bodies[s].as_ref() else { panic!("broke") };
        if w.place(b).y > 230.0 {
            return (t, w.velocity(s).1);
        }
    }
    (400, 0.0)
}

#[test]
fn loose_grains_do_not_slow_a_falling_body() {
    for (bw, m) in [(16, STONE), (16, WOOD), (6, STONE), (30, IRON)] {
        let clear = drop_through(bw, m, |_, _| ());
        // A curtain: every third cell of a band twice as wide, all the way.
        let curtain = |w: &mut World, t: u32| {
            for x in 220..280 {
                if t == 0 {
                    for y in 80..170 {
                        if (x * 7 + y * 5) % 3 == 0 && w.grid.mat(x, y) == EMPTY {
                            w.grid.set(x, y, cell(SAND, 7));
                        }
                    }
                }
            }
        };
        let thick = drop_through(bw, m, curtain);
        let sprayed = drop_through(bw, m, |w, t| {
            if t % 4 == 0 {
                let y = w.place(w.bodies.iter().flatten().next().unwrap()).y;
                w.spray(250.0, y + 24.0, GRAVEL, 14, 60.0);
            }
        });
        for (how, (t, v)) in [("curtain", thick), ("spray", sprayed)] {
            assert!(t <= clear.0 + clear.0 / 12 + 1 && v > clear.1 * 0.9, "{bw} of {m} through a {how}: {t} ticks at {v}, not {} at {}", clear.0, clear.1);
        }
    }
}

#[test]
fn a_thin_layer_does_not_soften_a_landing() {
    // How hard it lands: the loudest thud.
    let land = |deep: i32| {
        let mut w = arena();
        fill(&mut w, 200, 300 - deep, 100, deep, SAND);
        block(&mut w, 250, 80, 14, 14, IRON);
        let mut most = 0.0f32;
        for _ in 0..120 {
            w.step();
            for f in w.fx.drain(..) {
                if let Fx::Thud(_, _, v) = f {
                    most = most.max(v);
                }
            }
        }
        most
    };
    let (bare, thin, deep) = (land(0), land(3), land(60));
    assert!(thin > bare * 0.85, "{thin} on a thin layer, {bare} on none");
    assert!(deep < bare * 0.6, "{deep} in deep sand");
}

#[test]
fn deep_sand_catches_what_falls_and_holds_it() {
    for (bw, m) in [(16, STONE), (24, STONE), (16, IRON), (16, WOOD), (6, STONE)] {
        let mut w = arena();
        fill(&mut w, 20, 220, 472, 80, SAND);
        let s = block(&mut w, 250, 60, bw, bw, m);
        steps(&mut w, 240);
        let at = |w: &World| w.place(w.bodies[s].as_ref().unwrap());
        let a = at(&w);
        let half = bw as f32 / 2.0;
        // Its lower edge is in the sand, but far from the bottom.
        assert!(a.y + half > 224.0 && a.y + half < 285.0, "{bw} of {m} lies at {}", a.y + half);
        let mut worst = 0.0f32;
        for _ in 0..300 {
            w.step();
            let b = at(&w);
            worst = worst.max((b.x - a.x).hypot(b.y - a.y));
        }
        assert!(worst < 1.5, "{bw} of {m} moves by {worst}");
        assert!(w.phys.bodies[w.bodies[s].as_ref().unwrap().rb].is_sleeping(), "{bw} of {m} sleeps");
    }
}

#[test]
fn liquids_still_float_and_slow() {
    for (m, floats) in [(WOOD, true), (STONE, false)] {
        let mut w = arena();
        fill(&mut w, 20, 200, 472, 100, WATER);
        let s = block(&mut w, 250, 60, 16, 16, m);
        steps(&mut w, 400);
        let y = w.place(w.bodies[s].as_ref().unwrap()).y;
        assert_eq!(y < 215.0, floats, "{m} at {y}");
    }
}

#[test]
fn a_boulder_hurts_through_a_curtain_of_sand() {
    let hurt = |sand: bool| {
        let mut r = alone(250.0);
        (r.p.hp, r.p.max_hp, r.p.safe) = (1000.0, 1000.0, 0);
        block(&mut r.world, 250, 100, 16, 16, STONE);
        if sand {
            for i in 0..60 * 170 {
                if i % 3 == 0 {
                    r.world.grid.set(220 + i % 60, 110 + i / 60, cell(SAND, 7));
                }
            }
        }
        hold(&mut r, Input::default(), 90);
        1000.0 - r.p.hp
    };
    let (clear, through) = (hurt(false), hurt(true));
    assert!(clear > 5.0 && through > clear * 0.8, "{through} through sand, {clear} without");
}

// ------------------------------------------------------------ specks in the way

/// The player on the floor under a platform at y = 262, with `on` put on it.
fn boards(at: Mat, y: f32, on: impl Fn(&mut World)) -> Run {
    let mut r = alone(250.0);
    fill(&mut r.world, 200, 262, 100, 3, at);
    fill(&mut r.world, 200, 200, 1, 62, ROCK);
    on(&mut r.world);
    r.p.a = Actor::new(250.0, y, 8, 14);
    hold(&mut r, Input::default(), 5);
    r
}

fn specks(w: &mut World, m: Mat, deep: i32) {
    for x in (230..270).step_by(5) {
        fill(w, x, 262 - deep, 1, deep, m);
    }
}

#[test]
fn specks_never_stop_a_jump_up_through_a_platform() {
    for at in [BEAM, GRATE] {
        for (m, deep) in [(ROCK, 1), (IRON, 2), (SAND, 1), (COIN, 2), (GRAVEL, 1)] {
            let mut r = boards(at, 300.0, |w| specks(w, m, deep));
            hold(&mut r, Input { jump: true, jump_held: true, ..Default::default() }, 1);
            hold(&mut r, Input { jump_held: true, ..Default::default() }, 60);
            let feet = r.p.a.y + 14.0;
            assert!(feet <= 262.5 && r.p.a.ground, "{deep} of {m} on {at}: feet at {feet}");
        }
        // Stuck to the underside as well.
        let mut r = boards(at, 300.0, |w| {
            for x in (230..270).step_by(3) {
                w.grid.set(x, 265, cell(ROCK, 7));
            }
        });
        hold(&mut r, Input { jump: true, jump_held: true, ..Default::default() }, 1);
        hold(&mut r, Input { jump_held: true, ..Default::default() }, 60);
        assert!(r.p.a.y + 14.0 <= 262.5, "from below: feet at {}", r.p.a.y + 14.0);
    }
}

#[test]
fn specks_never_stop_a_drop_down_through_a_platform() {
    for at in [BEAM, GRATE] {
        for (m, deep) in [(ROCK, 1), (IRON, 2), (SAND, 2), (COIN, 1)] {
            for under in [false, true] {
                let mut r = boards(at, 258.0, |w| {
                    if under {
                        for x in (230..270).step_by(3) {
                            w.grid.set(x, 265, cell(m, 7));
                        }
                    } else {
                        specks(w, m, deep);
                    }
                });
                hold(&mut r, Input { down: true, ..Default::default() }, 45);
                let feet = r.p.a.y + 14.0;
                assert!(feet > 294.0, "{deep} of {m} on {at}, under: {under}: feet at {feet}");
            }
        }
    }
}

#[test]
fn specks_do_not_stop_a_walk() {
    let mut r = alone(200.0);
    for x in (220..300).step_by(12) {
        // Floating at the height of the chest, on a thread of web.
        fill(&mut r.world, x, 288, 1, 2, ROCK);
    }
    hold(&mut r, Input { walk: 1, ..Default::default() }, 90);
    assert!(r.p.a.x > 300.0, "at {}", r.p.a.x);
}

#[test]
fn thin_walls_floors_and_bodies_still_stop_everyone() {
    // A ceiling one cell thick.
    let mut r = alone(250.0);
    fill(&mut r.world, 200, 262, 100, 1, ROCK);
    fill(&mut r.world, 200, 262, 1, 38, ROCK);
    for _ in 0..4 {
        hold(&mut r, Input { jump: true, jump_held: true, ..Default::default() }, 1);
        hold(&mut r, Input { jump_held: true, ..Default::default() }, 50);
        assert!(r.p.a.y >= 263.0, "at {}", r.p.a.y);
    }
    // A wall one cell thick.
    hold(&mut r, Input { walk: -1, ..Default::default() }, 120);
    assert!(r.p.a.x >= 201.0, "at {}", r.p.a.x);
    // A floor one cell thick, with a platform right on top.
    let mut r = boards(BEAM, 262.0, |w| fill(w, 200, 265, 100, 1, ROCK));
    hold(&mut r, Input { down: true, jump: true, ..Default::default() }, 60);
    assert!(r.p.a.y + 14.0 <= 265.5, "at {}", r.p.a.y + 14.0);
    // Deep sand overhead is no way up.
    let mut r = boards(BEAM, 300.0, |w| fill(w, 201, 222, 99, 40, SAND));
    hold(&mut r, Input { jump: true, jump_held: true, ..Default::default() }, 1);
    hold(&mut r, Input { jump_held: true, ..Default::default() }, 60);
    assert!(r.p.a.y > 262.0, "at {}", r.p.a.y);
}

#[test]
fn breaking_leaves_no_specks_behind() {
    // Rock bolted to a grating, and to a beam that is held at its ends.
    for at in [GRATE, BEAM] {
        let mut w = arena();
        fill(&mut w, 20, 150, 472, 3, at);
        fill(&mut w, 200, 140, 100, 10, ROCK);
        for i in 0..30 {
            w.shatter(200.0 + i as f32 * 3.6, 144.0, 7.0, 3, 0.0, 0.0);
            steps(&mut w, 2);
        }
        steps(&mut w, 60);
        let mut left = 0;
        for y in 120..160 {
            for x in 190..310 {
                let lone = w.grid.mat(x, y) == ROCK && [(0, 1), (1, 0), (-1, 0), (0, -1)].iter().all(|(dx, dy)| w.grid.mat(x + dx, y + dy) != ROCK);
                left += lone as u32;
            }
        }
        assert_eq!(left, 0, "specks on {at}");
    }
}
/// However it lands, on however much sand.
#[test]
fn tumbling_bodies_come_to_rest_on_sand() {
    for (i, m) in [STONE, WOOD, IRON, STONE, BONE, STONE].into_iter().enumerate() {
        for deep in [4, 12, 40] {
            let mut w = arena();
            fill(&mut w, 20, 300 - deep, 472, deep, SAND);
            let a = 0.4 + i as f32 * 0.35;
            let place = Place { x: 250.0, y: 200.0, cos: a.cos(), sin: a.sin() };
            let s = w.add_body(12 + i as i32 * 3, 14, vec![cell(m, 5); (12 + i * 3) * 14], place, Vector::new(40.0, 0.0), 3.0, None).unwrap();
            steps(&mut w, 400);
            let at = |w: &World| w.place(w.bodies[s].as_ref().unwrap());
            let a = at(&w);
            steps(&mut w, 200);
            let b = at(&w);
            assert!((a.x - b.x).hypot(a.y - b.y) < 1.5, "{m} on {deep} deep: {a:?} to {b:?}");
            assert!(w.phys.bodies[w.bodies[s].as_ref().unwrap().rb].is_sleeping(), "{m} on {deep} deep sleeps");
        }
    }
}
