// Tests index CHARS by character id on purpose.
#![allow(clippy::needless_range_loop)]

use crate::sim::*;

fn flat(w: usize) -> Level {
    let mut rows = vec![String::new(); 40];
    rows[38] = "#".repeat(w);
    rows[39] = "#".repeat(w);
    rows[37] = format!("{}S", " ".repeat(20));
    let rows: Vec<&'static str> = rows.into_iter().map(|s| &*Box::leak(s.into_boxed_str())).collect();
    Level::parse("flat", &rows)
}

/// Run `frames` of input produced by `f(frame, player)`; return the player track.
fn run(ch: usize, lvl: Level, frames: usize, mut f: impl FnMut(usize, &Player) -> Input) -> (World, Vec<(f32, f32)>) {
    let mut w = World::new(lvl, ch);
    let mut track = Vec::new();
    let mut prev = Input::default();
    for i in 0..frames {
        let mut inp = f(i, &w.p);
        inp.a_pressed = inp.a && !prev.a;
        inp.b_pressed = inp.b && !prev.b;
        prev = inp;
        w.step(&inp);
        track.push((w.p.x, w.p.y));
    }
    (w, track)
}

pub struct Reach {
    pub height: f32,
    pub gap: f32,
    pub special_height: f32,
}

pub fn measure(ch: usize) -> Reach {
    let settle = 20;
    // Standing full jump.
    let (_, t) = run(ch, flat(80), 200, |i, _| Input { a: i >= settle && i < settle + 60, ..Default::default() });
    let ground = t[settle - 1].1;
    let height = t.iter().map(|p| ground - p.1).fold(0.0, f32::max);
    // Running jump: accelerate, jump, measure horizontal distance until landing.
    let mut take = 0.0;
    let mut land = 0.0;
    let mut jumped = false;
    run(ch, flat(200), 400, |i, p| {
        let a = (80..140).contains(&i);
        if i == 80 { take = p.x; jumped = true }
        if jumped && i > 85 && p.on_ground && land == 0.0 { land = p.x }
        Input { right: true, a, ..Default::default() }
    });
    let gap = land - take;
    // Special-assisted height (tap B / double jump / glide-free etc. near apex).
    let (_, t) = run(ch, flat(80), 300, |i, _| match CHARS[ch].ability {
        Ability::DoubleJump => Input { a: (settle..settle + 14).contains(&i) || (settle + 16..settle + 60).contains(&i), ..Default::default() },
        Ability::Dash => Input { a: (settle..settle + 60).contains(&i), b: i == settle + 12, up: i >= settle + 10, ..Default::default() },
        _ => Input { a: (settle..settle + 60).contains(&i), ..Default::default() },
    });
    let special_height = t.iter().map(|p| ground - p.1).fold(0.0, f32::max);
    Reach { height, gap, special_height }
}

#[test]
fn capability_table() {
    for (i, c) in CHARS.iter().enumerate() {
        let r = measure(i);
        println!(
            "{:7} jump {:5.1}px ({:.1} tiles)  run-gap {:5.1}px ({:.1} tiles)  special-height {:5.1}px ({:.1} tiles)",
            c.name, r.height, r.height / 8.0, r.gap, r.gap / 8.0, r.special_height, r.special_height / 8.0
        );
        // Main-path design rules: 2-tile steps and 3-tile gaps must be easy for everyone.
        assert!(r.height > 2.0 * 8.0 + 6.0, "{} can't clear a 2-tile step", c.name);
        assert!(r.gap > 3.0 * 8.0 + 8.0, "{} can't clear a 3-tile gap", c.name);
    }
}

/// A deliberately dumb bot: run right, jump at walls, gaps and spikes. No specials.
/// If it can finish a level with a character, the main route needs nothing more.
fn bot_input(w: &World, hold: &mut u32) -> Input {
    let p = &w.p;
    let lvl = &w.lvl;
    let t = |x: f32, y: f32| lvl.tile((x / TILE).floor() as i32, (y / TILE).floor() as i32);
    let feet = p.y + PH;
    let front = p.x + PW;
    let wall_ahead = (0..3).any(|k| t(front + 5.0, feet - 1.0 - k as f32 * 8.0).solid());
    // Safe floor = the first non-empty tile within 5 rows below is solid or a platform.
    let no_floor = match (0..5).map(|k| t(front + 2.0, feet + 1.0 + k as f32 * 8.0)).find(|t| *t != Tile::Empty) {
        Some(tl) => !(tl.solid() || tl == Tile::OneWay),
        None => true,
    };
    let spike_ahead = (0..8).step_by(2).any(|d| {
        let tl = t(front + d as f32, feet - 1.0);
        tl == Tile::Spike || t(front + d as f32, feet + 1.0) == Tile::Spike
    });
    // Enemies on the ground ahead, and shots coming at us: jump them.
    let (cx, cy) = p.center();
    let foe_ahead = w.enemies.iter().any(|e| {
        let (ex, ey) = e.center();
        e.alive && !matches!(e.kind, Kind::Flyer | Kind::Shade) && (ey - cy).abs() < 10.0 && ex > cx && ex - cx < 24.0 + (-e.vx).max(0.0) * 20.0
    });
    let shot_ahead = w.bullets.iter().any(|b| (b.y - cy).abs() < 8.0 && b.x > cx && b.x - cx < 40.0 && b.vx < 0.0)
        || w.bullets.iter().any(|b| (b.y - cy).abs() < 8.0 && b.x < cx && cx - b.x < 10.0 && b.vx > 0.0);
    // A spiky walking away: wait for it to turn and come back.
    let spiky_leaving = w.enemies.iter().any(|e| {
        let (ex, ey) = e.center();
        e.alive && e.kind == Kind::Spiky && e.vx > 0.0 && (ey - cy).abs() < 3.0 && ex > cx && ex - cx < 48.0
    });
    if p.on_ground && spiky_leaving && *hold == 0 {
        return Input::default();
    }
    // A zapper ahead: wait until its beam is off with time to get through.
    let beam_ahead = (1..=7).any(|k| {
        let tx = ((front + 4.0) / TILE).floor() as i32 + k - 1;
        lvl.tile(tx, ((feet - 1.0) / TILE).floor() as i32) == Tile::Beam && beam_off_left(w.frames, tx) < 60
    });
    if p.on_ground && beam_ahead && *hold == 0 {
        return Input::default();
    }
    // Landed right in front of one: back off first.
    let too_close = w.enemies.iter().any(|e| {
        let (ex, ey) = e.center();
        e.alive && !matches!(e.kind, Kind::Flyer | Kind::Shade) && (ey - cy).abs() < 10.0 && ex > cx && ex - cx < 13.0
    });
    if p.on_ground && too_close && *hold == 0 {
        return Input { left: true, ..Default::default() };
    }
    if p.on_ground && (wall_ahead || no_floor || spike_ahead || foe_ahead || shot_ahead) && p.vy.abs() < 0.01 {
        if *hold > 0 {
            // Still holding from the last jump: release for a frame so the next press registers.
            *hold = 0;
            return Input { right: true, ..Default::default() };
        }
        *hold = 28;
    }
    // Hold jump only while rising (full-height jumps, but never glide).
    let a = *hold > 0 && (p.on_ground || p.vy * p.grav < 0.0);
    *hold = if a { hold.saturating_sub(1) } else { 0 };
    Input { right: true, a, ..Default::default() }
}

#[test]
fn bot_finishes_every_level_with_every_character() {
    let mut failures = Vec::new();
    for lv in 0..crate::levels::COUNT {
        for ch in 0..CHARS.len() {
            let mut w = World::new(crate::levels::load(lv), ch);
            let (mut hold, mut prev_a) = (0, false);
            let (mut best_x, mut stall) = (0.0f32, 0);
            while !w.won && w.frames < 60 * 180 {
                let mut inp = bot_input(&w, &mut hold);
                inp.a_pressed = inp.a && !prev_a;
                prev_a = inp.a;
                w.step(&inp);
                for e in &w.events {
                    if let Event::Died(x, y) = e {
                        println!("   {} {} died at tile ({:.1}, {:.1})", w.lvl.name, CHARS[ch].name, x / TILE, y / TILE);
                    }
                }
                if w.p.x > best_x + 1.0 {
                    best_x = w.p.x;
                    stall = 0;
                } else {
                    stall += 1;
                }
                if stall > 600 || w.deaths > 8 {
                    break;
                }
            }
            let name = CHARS[ch].name;
            println!(
                "{:7} {:7} won={} time={:5.1}s deaths={} stuck_at_tile={:.0}",
                w.lvl.name,
                name,
                w.won,
                w.frames as f32 / 60.0,
                w.deaths,
                w.p.x / TILE
            );
            // Even this bot earns a medal, and the fastest runner a silver one.
            let medal = crate::levels::medal(lv, w.frames);
            if w.won && (medal < 1 || (ch == ZIP && medal < 2) || w.deaths > 0) {
                failures.push(format!("{} / {}: medal {medal}, {} deaths", w.lvl.name, name, w.deaths));
            }
            if !w.won {
                failures.push(format!("{} / {} stuck near tile x={:.0} y={:.0}", w.lvl.name, name, w.p.x / TILE, w.p.y / TILE));
            }
        }
    }
    assert!(failures.is_empty(), "unfinished: {failures:#?}");
}

#[test]
fn levels_are_well_formed() {
    for lv in 0..crate::levels::COUNT {
        let l = crate::levels::load(lv);
        assert_eq!(l.gems.len(), 5, "{} should have 5 gems", l.name);
        assert!(l.checkpoints.windows(2).all(|c| c[0].0 < c[1].0), "{}: checkpoints out of order", l.name);
        let (gx, gy) = l.goal;
        assert!(l.tile(gx, gy + 1).solid(), "{}: goal must stand on ground", l.name);
        let (sx, sy) = l.spawn;
        assert!(l.tile(sx, sy + 1).solid(), "{}: spawn must stand on ground", l.name);
        for &(cx, cy) in &l.checkpoints {
            assert!(l.tile(cx, cy + 1).solid(), "{}: checkpoint at {cx} floats", l.name);
        }
    }
}

/// Debug aid: `TRACE=level,char,x0,x1 cargo test trace -- --nocapture`
#[test]
fn trace() {
    let Ok(spec) = std::env::var("TRACE") else { return };
    let v: Vec<f32> = spec.split(',').map(|s| s.parse().unwrap()).collect();
    let (lv, ch, x0, x1) = (v[0] as usize, v[1] as usize, v[2], v[3]);
    let mut w = World::new(crate::levels::load(lv), ch);
    let (mut hold, mut prev_a) = (0, false);
    let mut shown = 0;
    while !w.won && w.frames < 60 * 60 && shown < 400 {
        let mut inp = bot_input(&w, &mut hold);
        inp.a_pressed = inp.a && !prev_a;
        prev_a = inp.a;
        w.step(&inp);
        let tx = w.p.x / TILE;
        if tx >= x0 && tx <= x1 {
            shown += 1;
            println!(
                "f{:5} x={:6.2} y={:6.2} vx={:5.2} vy={:5.2} gnd={} a={} glide={} ev={:?}",
                w.frames, tx, w.p.y / TILE, w.p.vx, w.p.vy, w.p.on_ground as u8, inp.a as u8, w.p.gliding as u8, w.events
            );
        }
    }
}

/// Scripted proof that a gem can be collected: start standing on tile `start`,
/// then play `steps` of (frames, buttons) where buttons are letters from "LRUDAB".
struct Proof {
    level: usize,
    ch: usize,
    gem: (i32, i32),
    start: (i32, i32),
    steps: &'static [(u32, &'static str)],
}

fn run_proof(pr: &Proof) -> Result<u32, String> {
    let mut w = World::new(crate::levels::load(pr.level), pr.ch);
    let gi = w.lvl.gems.iter().position(|&g| g == pr.gem).ok_or("no gem at that tile")?;
    w.p = Player::new(pr.start.0, pr.start.1);
    let mut prev = Input::default();
    for &(n, keys) in pr.steps {
        for _ in 0..n {
            let i = Input::from_keys(keys, &prev);
            prev = i;
            w.step(&i);
            if std::env::var("PROOF_TRACE").is_ok() && w.frames.is_multiple_of(3) {
                println!("  f{:4} x={:6.2} y={:6.2} vx={:5.2} vy={:5.2} rope={:?}", w.frames, w.p.x / TILE, w.p.y / TILE, w.p.vx, w.p.vy, w.p.rope.map(|r| r.len as i32));
            }
            if w.gems[gi] {
                return Ok(w.frames);
            }
            if w.dead_t > 0 {
                return Err(format!("died at tile ({:.1}, {:.1})", w.p.x / TILE, w.p.y / TILE));
            }
        }
    }
    Err(format!("ended at tile ({:.1}, {:.1})", w.p.x / TILE, w.p.y / TILE))
}

const HOP: usize = 0;
const WISP: usize = 1;
const CLINK: usize = 2;
const ZIP: usize = 3;
const TUMBLE: usize = 4;
const HOOK: usize = 5;

static PROOFS: &[Proof] = &[
    // MEADOW
    Proof { level: 0, ch: HOP, gem: (50, 9), start: (50, 16), steps: &[(16, "A"), (2, ""), (40, "A")] },
    Proof { level: 0, ch: ZIP, gem: (50, 9), start: (50, 16), steps: &[(12, "A"), (30, "AUB")] },
    Proof { level: 0, ch: TUMBLE, gem: (71, 7), start: (63, 14), steps: &[(2, ""), (8, "A"), (10, "RA"), (20, ""), (8, "A"), (10, "RA"), (20, ""), (8, "A"), (10, "RA"), (20, ""), (8, "A"), (10, "RA"), (20, ""), (30, "A")] },
    Proof { level: 0, ch: CLINK, gem: (78, 2), start: (75, 16), steps: &[(12, "RA"), (300, "RU")] },
    Proof { level: 0, ch: WISP, gem: (131, 12), start: (110, 12), steps: &[(23, "R"), (200, "RA")] },
    Proof { level: 0, ch: ZIP, gem: (140, 13), start: (139, 21), steps: &[(4, "R"), (60, "")] },
    // CAVERN
    Proof { level: 1, ch: TUMBLE, gem: (17, 4), start: (17, 19), steps: &[(2, ""), (80, "B")] },
    Proof { level: 1, ch: TUMBLE, gem: (58, 13), start: (58, 19), steps: &[(2, ""), (40, "B")] },
    Proof { level: 1, ch: CLINK, gem: (76, 5), start: (76, 19), steps: &[(2, ""), (8, "A"), (300, "LAU")] },
    Proof { level: 1, ch: TUMBLE, gem: (108, 9), start: (108, 17), steps: &[(2, ""), (80, "B")] },
    Proof { level: 1, ch: TUMBLE, gem: (140, 4), start: (140, 18), steps: &[(2, ""), (80, "B")] },
    // SKYWAY
    Proof { level: 2, ch: HOP, gem: (38, 12), start: (38, 19), steps: &[(16, "A"), (2, ""), (40, "A")] },
    Proof { level: 2, ch: WISP, gem: (90, 13), start: (68, 12), steps: &[(10, "R"), (300, "RA")] },
    Proof { level: 2, ch: HOOK, gem: (115, 10), start: (112, 20), steps: &[(2, ""), (70, "UB"), (200, "RB")] },
    Proof { level: 2, ch: TUMBLE, gem: (148, 10), start: (146, 19), steps: &[(2, ""), (70, "B"), (30, "R")] },
    Proof { level: 2, ch: CLINK, gem: (170, 2), start: (167, 17), steps: &[(12, "RA"), (300, "RU")] },
    // FOUNDRY
    Proof { level: 3, ch: TUMBLE, gem: (33, 15), start: (33, 19), steps: &[(2, ""), (80, "B")] },
    Proof { level: 3, ch: CLINK, gem: (55, 13), start: (55, 19), steps: &[(2, ""), (14, "A"), (2, ""), (40, "A")] },
    Proof { level: 3, ch: CLINK, gem: (78, 3), start: (75, 18), steps: &[(12, "RA"), (300, "RU")] },
    Proof { level: 3, ch: WISP, gem: (92, 11), start: (91, 19), steps: &[(6, "R"), (80, "")] },
    Proof { level: 3, ch: HOP, gem: (140, 12), start: (140, 19), steps: &[(16, "A"), (2, ""), (40, "A")] },
    // GLACIER
    Proof { level: 4, ch: HOP, gem: (57, 18), start: (57, 21), steps: &[(2, ""), (20, "A")] },
    Proof { level: 4, ch: WISP, gem: (81, 8), start: (75, 20), steps: &[(172, ""), (60, "R")] },
    Proof { level: 4, ch: CLINK, gem: (109, 7), start: (106, 21), steps: &[(12, "RA"), (300, "RU")] },
    Proof { level: 4, ch: TUMBLE, gem: (146, 8), start: (146, 20), steps: &[(2, ""), (80, "B")] },
    Proof { level: 4, ch: CLINK, gem: (158, 14), start: (158, 20), steps: &[(2, ""), (14, "A"), (2, ""), (40, "A")] },
    // CITADEL
    Proof { level: 5, ch: TUMBLE, gem: (37, 15), start: (37, 19), steps: &[(2, ""), (80, "B")] },
    Proof { level: 5, ch: TUMBLE, gem: (49, 14), start: (49, 19), steps: &[(2, ""), (80, "B")] },
    Proof { level: 5, ch: CLINK, gem: (71, 4), start: (67, 19), steps: &[(12, "RA"), (300, "RU")] },
    Proof { level: 5, ch: TUMBLE, gem: (101, 10), start: (99, 19), steps: &[(2, ""), (40, "B"), (30, "R")] },
    Proof { level: 5, ch: HOP, gem: (116, 16), start: (116, 19), steps: &[(2, ""), (20, "A")] },
    // NEW-PROOFS
    // MARSH
    Proof { level: 6, ch: WISP, gem: (23, 13), start: (23, 19), steps: &[(200, "")] },
    Proof { level: 6, ch: TUMBLE, gem: (45, 15), start: (45, 19), steps: &[(2, ""), (80, "B")] },
    Proof { level: 6, ch: CLINK, gem: (74, 4), start: (71, 19), steps: &[(12, "RA"), (300, "RU")] },
    Proof { level: 6, ch: HOP, gem: (87, 7), start: (87, 14), steps: &[(16, "A"), (2, ""), (40, "A")] },
    Proof { level: 6, ch: CLINK, gem: (140, 13), start: (140, 19), steps: &[(2, ""), (14, "A"), (2, ""), (40, "A")] },
    // DUNES
    Proof { level: 7, ch: HOOK, gem: (25, 9), start: (22, 19), steps: &[(2, ""), (70, "UB"), (200, "RB")] },
    Proof { level: 7, ch: ZIP, gem: (66, 12), start: (66, 19), steps: &[(12, "A"), (30, "AUB")] },
    Proof { level: 7, ch: CLINK, gem: (92, 4), start: (89, 19), steps: &[(12, "RA"), (300, "RU")] },
    Proof { level: 7, ch: TUMBLE, gem: (130, 15), start: (130, 19), steps: &[(2, ""), (80, "B")] },
    Proof { level: 7, ch: ZIP, gem: (165, 12), start: (165, 19), steps: &[(72, ""), (12, "A"), (30, "AUB")] },
    // ZENITH
    Proof { level: 8, ch: TUMBLE, gem: (36, 15), start: (36, 19), steps: &[(2, ""), (80, "B")] },
    Proof { level: 8, ch: CLINK, gem: (76, 4), start: (73, 19), steps: &[(12, "RA"), (300, "RU")] },
    Proof { level: 8, ch: ZIP, gem: (82, 8), start: (82, 19), steps: &[(40, ""), (12, "UB")] },
    Proof { level: 8, ch: HOP, gem: (128, 12), start: (128, 19), steps: &[(16, "A"), (2, ""), (40, "A")] },
    Proof { level: 8, ch: HOOK, gem: (171, 9), start: (168, 19), steps: &[(2, ""), (70, "UB"), (200, "RB")] },
    // END-PROOFS
];

#[test]
fn every_gem_has_a_proof() {
    let mut problems = Vec::new();
    let only: Option<usize> = std::env::var("PROOF_ONLY").ok().and_then(|v| v.parse().ok());
    for (n, pr) in PROOFS.iter().enumerate() {
        if only.is_some_and(|o| o != n) {
            continue;
        }
        match run_proof(pr) {
            Ok(f) => println!("ok   {:7} {:6} gem {:?} in {f} frames", crate::levels::load(pr.level).name, CHARS[pr.ch].name, pr.gem),
            Err(e) => problems.push(format!("{} {} gem {:?}: {e}", crate::levels::load(pr.level).name, CHARS[pr.ch].name, pr.gem)),
        }
    }
    for lv in 0..crate::levels::COUNT {
        if only.is_some() {
            break;
        }
        for &g in &crate::levels::load(lv).gems {
            if !PROOFS.iter().any(|p| p.level == lv && p.gem == g) {
                problems.push(format!("level {lv} gem {g:?} has no proof"));
            }
        }
    }
    assert!(problems.is_empty(), "{problems:#?}");
}

#[test]
fn demos_show_their_ability() {
    for ch in 0..CHARS.len() {
        let mut w = World::new(crate::demo::stage(), ch);
        let s = crate::demo::script(ch);
        let (mut saw, mut min_y) = (false, f32::MAX);
        for i in s {
            w.step(&i);
            min_y = min_y.min(w.p.y);
            saw |= match CHARS[ch].ability {
                Ability::DoubleJump => w.events.contains(&Event::AirJump),
                Ability::Glide => w.p.gliding,
                Ability::WallClimb => w.p.clinging && w.p.y < 3.0 * TILE,
                Ability::Dash => w.events.contains(&Event::Dash),
                Ability::Flip => w.p.grav < 0.0 && w.p.on_ground,
                Ability::Grapple => w.p.rope.is_some(),
            };
            assert_eq!(w.deaths, 0, "{} died in its demo", CHARS[ch].name);
        }
        assert!(saw, "{} demo never shows its ability", CHARS[ch].name);
    }
}

/// Print the bot's run of `BOT=level,char` as lumen `--at` arguments starting at
/// frame `OFFSET`, to replay it through the real cart in headless mode.
#[test]
#[ignore]
fn bot_replay() {
    let spec = std::env::var("BOT").unwrap_or("0,0".into());
    let v: Vec<usize> = spec.split(',').map(|s| s.parse().unwrap()).collect();
    let offset: u32 = std::env::var("OFFSET").map_or(0, |s| s.parse().unwrap());
    let mut w = World::new(crate::levels::load(v[0]), v[1]);
    let (mut hold, mut prev_a) = (0, false);
    let mut frames = Vec::new();
    while !w.won && w.frames < 60 * 180 {
        let mut inp = bot_input(&w, &mut hold);
        inp.a_pressed = inp.a && !prev_a;
        prev_a = inp.a;
        frames.push(if inp.a { "RIGHT,A" } else { "RIGHT" });
        w.step(&inp);
    }
    let mut out = String::new();
    let mut i = 0;
    while i < frames.len() {
        let mut j = i;
        while j + 1 < frames.len() && frames[j + 1] == frames[i] {
            j += 1;
        }
        out += &format!(" --at {}-{}:{}", offset + i as u32, offset + j as u32, frames[i]);
        i = j + 1;
    }
    std::fs::write(std::env::var("BOT_OUT").unwrap(), out.trim()).unwrap();
    println!("{} frames", frames.len());
}

// ------------------------------------------------------ new mechanics

fn level(rows: &[&str]) -> Level {
    let rows: Vec<&'static str> = rows.iter().map(|s| &*Box::leak(s.to_string().into_boxed_str())).collect();
    let mut l = Level::parse("test", &rows);
    if !rows.iter().any(|r| r.contains('G')) {
        l.goal = (-50, -50);
    }
    l
}

/// Run `keys` (letters from "LRUDAB") for `n` frames.
fn hold(w: &mut World, keys: &str, n: u32, prev: &mut Input) {
    for _ in 0..n {
        let i = Input::from_keys(keys, prev);
        *prev = i;
        w.step(&i);
    }
}

#[test]
fn stomping_a_walker_bounces() {
    // Fall straight onto a walker.
    let mut w = World::new(level(&["", " S", "", "", "", "", "#w#", "###"]), HOP);
    w.p.x = w.enemies[0].x;
    let mut prev = Input::default();
    let mut stomped = false;
    for _ in 0..60 {
        hold(&mut w, "", 1, &mut prev);
        stomped |= w.events.iter().any(|e| matches!(e, Event::Stomp(..)));
        if stomped {
            assert!(w.p.vy < 0.0, "bounces up");
            break;
        }
    }
    assert!(stomped && !w.enemies[0].alive && w.deaths == 0);
}

#[test]
fn running_into_enemies_hurts_and_shields_save() {
    let map = ["", "", "S  +  w", "##########"];
    // Without the shield (stand still; the walker comes to us).
    let mut w = World::new(level(&["", "", "S  w", "##########"]), CLINK);
    let mut prev = Input::default();
    hold(&mut w, "", 200, &mut prev);
    assert!(w.deaths >= 1, "the walker kills");
    // With the shield.
    let mut w = World::new(level(&map), CLINK);
    hold(&mut w, "R", 20, &mut prev);
    assert!(w.p.shield);
    for _ in 0..200 {
        hold(&mut w, "", 1, &mut prev);
        if w.events.contains(&Event::Hurt) {
            break;
        }
    }
    hold(&mut w, "L", 40, &mut prev);
    assert_eq!(w.deaths, 0);
    assert!(!w.p.shield, "the shield took the hit");
}

#[test]
fn spiky_cannot_be_stomped_but_a_star_or_dash_knocks_out() {
    let mut w = World::new(level(&["", " S", "", "", "", "", " k", "####"]), HOP);
    w.p.x = w.enemies[0].x;
    let mut prev = Input::default();
    hold(&mut w, "", 40, &mut prev);
    assert_eq!(w.deaths, 1, "landing on a spiky hurts");

    let mut w = World::new(level(&["", " S", "", "", "", " !", " k", "####"]), HOP);
    w.p.x = w.enemies[0].x;
    hold(&mut w, "", 40, &mut prev);
    assert!(w.p.star_t > 0 && !w.enemies[0].alive && w.deaths == 0);

    let mut w = World::new(level(&["", "", "S   k", "########"]), ZIP);
    hold(&mut w, "", 2, &mut prev);
    hold(&mut w, "RB", 12, &mut prev);
    assert!(!w.enemies[0].alive && w.deaths == 0, "the dash goes through");
}

#[test]
fn orb_gives_an_extra_jump_and_grows_back() {
    // CLINK has no air jump of its own.
    let mut w = World::new(level(&["", "", "", "", "", "@", "", "S", "####"]), CLINK);
    let mut prev = Input::default();
    hold(&mut w, "", 2, &mut prev);
    hold(&mut w, "A", 12, &mut prev);
    assert!(w.items[0].taken, "picked up mid-jump");
    hold(&mut w, "", 2, &mut prev);
    hold(&mut w, "A", 1, &mut prev);
    assert!(w.events.contains(&Event::AirJump), "the orb's jump");
    hold(&mut w, "", ORB_REGROW as u32 + 5, &mut prev);
    assert!(!w.items[0].taken, "grew back");
}

#[test]
fn crumbling_blocks_fall_and_grow_back() {
    let mut w = World::new(level(&["", "", " S", " %%", "", "", "", "", "", "", "", "", "", "", "", "####"]), HOP);
    let mut prev = Input::default();
    hold(&mut w, "", 10, &mut prev);
    assert!(w.p.on_ground);
    hold(&mut w, "", CRUMBLE_FRAMES as u32 + 20, &mut prev);
    assert_eq!(w.lvl.tile(1, 3), Tile::Empty, "fell away");
    assert!(w.p.y > 4.0 * TILE, "the runner dropped");
    hold(&mut w, "", REGROW_FRAMES as u32 + 10, &mut prev);
    assert_eq!(w.lvl.tile(1, 3), Tile::Crumble, "grew back");
}

#[test]
fn belts_carry_and_ice_slides() {
    let mut prev = Input::default();
    let mut w = World::new(level(&["", "", "      S", ">>>>>>>>>>>>>>>>>>>"]), HOP);
    let x0 = w.p.x;
    hold(&mut w, "", 60, &mut prev);
    assert!(w.p.x > x0 + 30.0, "carried right");

    let stop = |ground: &str| {
        let mut w = World::new(level(&["", "", "S", ground]), HOP);
        let mut prev = Input::default();
        hold(&mut w, "R", 50, &mut prev);
        let x = w.p.x;
        hold(&mut w, "", 60, &mut prev);
        w.p.x - x
    };
    let (grass, ice) = (stop(&"#".repeat(60)), stop(&"~".repeat(60)));
    assert!(ice > grass * 4.0, "ice slides further: {ice} vs {grass}");
}

#[test]
fn platforms_carry_their_rider() {
    // A sideways platform in a pit; drop onto it.
    let mut w = World::new(level(&["", " S", "", "#MMM     #", "", "", "", "##########"]), HOP);
    w.p.x = 2.0 * TILE;
    let mut prev = Input::default();
    hold(&mut w, "", 20, &mut prev);
    assert!(w.p.riding.is_some(), "landed on it");
    let x = w.p.x;
    hold(&mut w, "", 40, &mut prev);
    assert!(w.p.x > x + 15.0 && w.p.riding.is_some(), "and rode it");
    // It turns at the wall and brings us back.
    hold(&mut w, "", 200, &mut prev);
    assert!(w.p.riding.is_some() && w.deaths == 0);

    // A lift.
    let mut w = World::new(level(&["", "", "", "", "", "", " S", "#HHH#", "#   #", "#####"]), HOP);
    hold(&mut w, "", 10, &mut prev);
    let y = w.p.y;
    hold(&mut w, "", 30, &mut prev);
    assert!(w.p.y < y - 10.0 && w.p.riding.is_some(), "lifted: {} -> {}", y, w.p.y);
}

#[test]
fn turrets_fire_at_the_runner() {
    let mut w = World::new(level(&["", "", "S           t", "##############"]), HOP);
    let mut prev = Input::default();
    let mut shot = false;
    for _ in 0..400 {
        hold(&mut w, "", 1, &mut prev);
        shot |= w.events.iter().any(|e| matches!(e, Event::Shoot(..)));
        if w.deaths > 0 {
            break;
        }
    }
    assert!(shot && w.deaths == 1, "a shot hit");
}

#[test]
fn boots_make_you_faster() {
    let top = |m: &str| {
        let mut w = World::new(level(&["", "", m, &"#".repeat(80)]), HOP);
        let mut prev = Input::default();
        hold(&mut w, "R", 60, &mut prev);
        w.p.vx
    };
    assert!(top("S&") > top("S ") * 1.3);
}

#[test]
fn deaths_reset_enemies_and_items() {
    let mut w = World::new(level(&["", "", "S +", "####  ", ""]), CLINK);
    let mut prev = Input::default();
    hold(&mut w, "R", 30, &mut prev);
    assert!(w.p.shield);
    // Walk off the edge.
    while w.deaths == 0 && w.frames < 400 {
        hold(&mut w, "R", 1, &mut prev);
    }
    assert_eq!(w.deaths, 1);
    hold(&mut w, "", RESPAWN_FRAMES + 2, &mut prev);
    assert!(!w.p.shield && !w.items[0].taken);
}
#[test]
fn fans_lift_and_wisp_rides_highest() {
    // Drop into a fan's column: the air carries the runner back up, and holds them there.
    let top = |ch: usize| {
        let mut rows = vec![""; 20];
        rows[18] = " S";
        rows[19] = "#F#";
        let mut w = World::new(level(&rows), ch);
        let mut prev = Input::default();
        let y0 = w.p.y;
        let mut top = y0;
        for _ in 0..300 {
            hold(&mut w, "", 1, &mut prev);
            top = top.min(w.p.y);
        }
        assert_eq!(w.deaths, 0);
        assert!(w.p.y < y0 - 5.0 * TILE, "{} still aloft", CHARS[ch].name);
        (y0 - top) / TILE
    };
    let (hop, wisp, zip) = (top(HOP), top(WISP), top(ZIP));
    assert!(hop > FAN_REACH as f32 - 1.0, "lifted {hop} tiles");
    assert!(wisp > hop && hop > zip, "the light float higher: {wisp} {hop} {zip}");
    // Nothing blows through a floor.
    let mut w = World::new(level(&["", "", " S", "###", "", "#F#"]), HOP);
    let mut prev = Input::default();
    hold(&mut w, "", 60, &mut prev);
    assert!(w.p.on_ground);
}

#[test]
fn beams_burn_only_while_on() {
    // Column 3 is on for the first ZAP_ON frames.
    let map = ["", "   |", "S  |", "########"];
    assert!(beam_on(0, 3) && !beam_on(ZAP_ON, 3) && beam_on(ZAP_PERIOD, 3));
    assert_eq!(beam_off_left(ZAP_ON, 3), ZAP_PERIOD - ZAP_ON);
    assert_ne!(beam_on(60, 3), beam_on(60, 4), "neighbours are out of step");
    let mut w = World::new(level(&map), HOP);
    let mut prev = Input::default();
    hold(&mut w, "R", 40, &mut prev);
    assert_eq!(w.deaths, 1, "walked into it");
    let mut w = World::new(level(&map), HOP);
    hold(&mut w, "", ZAP_ON + 2, &mut prev);
    hold(&mut w, "R", 40, &mut prev);
    assert!(w.deaths == 0 && w.p.x > 5.0 * TILE, "through while it was off");
    assert_eq!(w.lvl.beams, vec![(3, 1, 2)]);
}

#[test]
fn shades_haunt_a_spot() {
    let mut rows = vec![""; 16];
    rows[4] = "          s";
    rows[14] = "S";
    rows[15] = "#######################################################";
    let mut w = World::new(level(&rows), HOP);
    let mut prev = Input::default();
    let home = (w.enemies[0].x, w.enemies[0].y);
    hold(&mut w, "", 60, &mut prev);
    assert!(!w.enemies[0].awake() && w.enemies[0].x == home.0, "asleep while the runner is far off");
    // Come close: it wakes and drifts down, through the air, toward the runner.
    hold(&mut w, "R", 35, &mut prev);
    hold(&mut w, "", 60, &mut prev);
    assert!(w.enemies[0].awake() && w.enemies[0].y > home.1 + 15.0);
    // Run away: it gives up and goes home.
    hold(&mut w, "R", 200, &mut prev);
    assert!(!w.enemies[0].awake());
    hold(&mut w, "R", 200, &mut prev);
    assert!((w.enemies[0].y - home.1).abs() < 1.0 && w.deaths == 0);
    // Stand under it and it comes for you; it can't be stomped.
    let mut w = World::new(level(&rows), HOP);
    w.p.x = home.0;
    hold(&mut w, "", 400, &mut prev);
    assert_eq!(w.deaths, 1);
    // But a star sees it off.
    let mut w = World::new(level(&rows), HOP);
    w.p.x = home.0;
    w.p.star_t = STAR_FRAMES;
    hold(&mut w, "", 400, &mut prev);
    assert!(w.deaths == 0 && !w.enemies[0].alive);
}

#[test]
fn medals_follow_the_clock() {
    use crate::levels::{medal, medal_time, COUNT};
    for lv in 0..COUNT {
        assert!(medal_time(lv, 3) < medal_time(lv, 2) && medal_time(lv, 2) < medal_time(lv, 1));
        assert_eq!(medal(lv, 0), 0, "not cleared");
        assert_eq!(medal(lv, medal_time(lv, 3)), 3);
        assert_eq!(medal(lv, medal_time(lv, 3) + 1), 2);
        assert_eq!(medal(lv, medal_time(lv, 1) + 1), 0);
    }
}

/// Debug aid: `WHY=level` prints what killed the bot, for every runner.
#[test]
fn why() {
    let Ok(lv) = std::env::var("WHY") else { return };
    let lv: usize = lv.parse().unwrap();
    for ch in 0..CHARS.len() {
        let mut w = World::new(crate::levels::load(lv), ch);
        let (mut hold, mut prev_a) = (0, false);
        let mut last = Vec::new();
        while !w.won && w.frames < 60 * 90 && w.deaths < 3 {
            let mut inp = bot_input(&w, &mut hold);
            inp.a_pressed = inp.a && !prev_a;
            prev_a = inp.a;
            let before = (w.p.x, w.p.y, w.p.vx, w.p.vy);
            w.step(&inp);
            last.push(before);
            if last.len() > 40 {
                last.remove(0);
            }
            if let Some(Event::Died(x, y)) = w.events.iter().find(|e| matches!(e, Event::Died(..))) {
                let (x, y) = (*x, *y);
                let mut cause = String::new();
                for e in &w.enemies {
                    let (ex, ey) = e.center();
                    if e.alive && (ex - x).abs() < 12.0 && (ey - y).abs() < 12.0 {
                        cause += &format!("{:?}@({:.1},{:.1}) ", e.kind, ex / TILE, ey / TILE);
                    }
                }
                if y > w.lvl.px_h() {
                    cause += "fell ";
                }
                if cause.is_empty() {
                    cause = "spikes/shot?".into();
                }
                let (sx, sy, _, _) = last[0];
                println!("{:7} died at ({:.1},{:.1}) by {cause}  [40f ago at ({:.1},{:.1})]", CHARS[ch].name, x / TILE, y / TILE, sx / TILE, sy / TILE);
            }
        }
        println!("{:7} won={}", CHARS[ch].name, w.won);
    }
}
