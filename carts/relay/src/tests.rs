use crate::art::{self, Art, FRAMES, SHADES};
use crate::world::*;

fn all() -> Vec<Level> {
    LEVELS.iter().map(|d| Level::parse(d).unwrap()).collect()
}

#[test]
fn every_deck_parses_and_its_lift_is_reachable() {
    for (def, lv) in LEVELS.iter().zip(all()) {
        let mut flow = Vec::new();
        lv.flow(lv.start.0 as i32, lv.start.1 as i32, &mut flow);
        let pads: Vec<_> = (0..lv.w * lv.h).filter(|&i| lv.floors[i] == FLOOR_PAD).collect();
        assert!(!pads.is_empty(), "{}: no lift pad", def.name);
        assert!(pads.iter().all(|&i| flow[i] != u16::MAX), "{}: lift unreachable", def.name);
        for &(t, x, y) in &lv.spawns {
            assert!(flow[y as usize * lv.w + x as usize] != u16::MAX, "{}: {t:?} at {x},{y} unreachable", def.name);
        }
        // Every open cell can be walked to: no sealed pockets.
        for (i, (&wall, &steps)) in lv.walls.iter().zip(&flow).enumerate() {
            assert!(wall != 0 || steps != u16::MAX, "{}: cell {},{} sealed off", def.name, i % lv.w, i / lv.w);
        }
        // The lift door is next to the pad.
        assert!(lv.walls.contains(&WALL_LIFT), "{}: no lift door", def.name);
        if def.gate {
            assert!(lv.spawns.iter().any(|s| s.0 == Thing::Warden), "{}: gated deck without a warden", def.name);
        }
    }
}

#[test]
fn bad_maps_are_rejected() {
    let open = LevelDef { name: "t", angle: 0.0, gate: false, rows: &["###", "#P.", "###"] };
    assert!(Level::parse(&open).unwrap_err().contains("border"));
    let two = LevelDef { name: "t", angle: 0.0, gate: false, rows: &["####", "#PP#", "####"] };
    assert!(Level::parse(&two).unwrap_err().contains("start"));
    let ragged = LevelDef { name: "t", angle: 0.0, gate: false, rows: &["####", "#P#", "####"] };
    assert!(Level::parse(&ragged).unwrap_err().contains("wide"));
}

const ROOM: LevelDef = LevelDef {
    name: "room",
    angle: 0.0,
    gate: false,
    rows: &["########", "#......#", "#..P...#", "#......#", "#...%..#", "########"],
};

#[test]
fn rays_hit_the_right_wall_at_the_right_distance() {
    let lv = Level::parse(&ROOM).unwrap();
    let (x, y) = lv.start; // 3.5, 2.5
    let east = lv.cast(x, y, 1.0, 0.0);
    assert!((east.dist - 3.5).abs() < 1e-4, "{east:?}");
    assert_eq!((east.cell, east.side, east.tex), ((7, 2), 0, WALL_HULL));
    assert!((east.u - 0.5).abs() < 1e-4);
    let north = lv.cast(x, y, 0.0, -1.0);
    assert!((north.dist - 1.5).abs() < 1e-4 && north.side == 1);
    // Diagonal down-right meets the pipe wall at (4, 4).
    let diag = lv.cast(x, y, 0.6, 1.0);
    assert_eq!(diag.tex, WALL_PIPES);
    // A camera ray (dir + plane * k) to the same flat wall reports the same
    // perpendicular depth as the straight one: no fisheye.
    let skew = lv.cast(x, y, 1.0, 0.5);
    assert!((skew.dist - 3.5).abs() < 1e-4, "{skew:?}");
    assert!(lv.sees(1.5, 1.5, 6.5, 1.5));
    assert!(!lv.sees(3.5, 3.5, 5.5, 4.5), "the pipe blocks the view");
}

#[test]
fn sliding_never_enters_walls() {
    let lv = Level::parse(&ROOM).unwrap();
    let r = 0.24;
    let (mut x, mut y) = lv.start;
    // Run hard into the east wall, then along it.
    for _ in 0..200 {
        (x, y) = lv.slide(x, y, 0.3, 0.07, r);
        assert!(!lv.blocked(x, y, r));
    }
    assert!((x - (7.0 - r)).abs() < 0.2, "x = {x}");
    assert!(y > 3.5, "slid along the wall: y = {y}");
    // A huge step can't tunnel.
    let (nx, _) = lv.slide(1.5, 1.5, -50.0, 0.0, r);
    assert!(nx >= 1.0 + r - 1e-3);
}

#[test]
fn flow_counts_steps_around_walls() {
    let lv = Level::parse(&ROOM).unwrap();
    let mut f = Vec::new();
    lv.flow(3, 4, &mut f);
    let at = |x: usize, y: usize| f[y * lv.w + x];
    assert_eq!(at(3, 4), 0);
    assert_eq!(at(5, 4), 4, "around the pipe");
    assert_eq!(at(0, 0), u16::MAX);
}

#[test]
fn ray_circle_hits() {
    assert!((ray_circle(0.0, 0.0, 1.0, 0.0, 5.0, 0.0, 0.5).unwrap() - 4.5).abs() < 1e-5);
    assert!(ray_circle(0.0, 0.0, 1.0, 0.0, 5.0, 0.6, 0.5).is_none());
    assert!(ray_circle(0.0, 0.0, 1.0, 0.0, -5.0, 0.0, 0.5).is_none(), "behind");
}

#[test]
fn art_bakes_every_frame_and_fog_level() {
    let a = Art::new();
    assert_eq!(a.sprites.frames, FRAMES);
    // Sprites have transparent corners and a solid middle.
    for f in [art::DRONE, art::CRAWLER, art::WARDEN, art::MEDKIT] {
        assert_eq!(a.sprites.pixel(f, 0, 0) & 0xFF, 0, "frame {f} corner");
        assert!((0..32).any(|y| a.sprites.pixel(f, 16, y) & 0xFF == 0xFF), "frame {f} middle");
    }
    // Fog darkens towards the fog colour and keeps alpha.
    let c = art::rgb(200, 100, 50);
    assert_eq!(art::fogged(c, 0), c);
    let far = art::fogged(c, SHADES - 1);
    assert!((far >> 24) < 12 && (far & 0xFF) == 0xFF);
    let _ = a.walls.ptr(WALL_TYPES, SHADES - 1);
}
