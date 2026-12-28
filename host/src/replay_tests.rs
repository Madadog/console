use super::*;
use crate::cart::Options;

/// Everything a cart can be told goes into its screen: a hash of input, random
/// numbers, the clock and a counter in its save file.
const NOSY: &str = r#"(module
    (import "amigo" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
    (import "amigo" "random" (func $random (result i32)))
    (import "amigo" "time" (func $time (result f64)))
    (import "amigo" "key" (func $key (param i32) (result i32)))
    (import "amigo" "keyp" (func $keyp (param i32) (result i32)))
    (import "amigo" "btnp" (func $btnp (param i32) (result i32)))
    (import "amigo" "mouse_x" (func $mx (result i32)))
    (import "amigo" "mouse_y" (func $my (result i32)))
    (import "amigo" "mouse_buttons" (func $mb (result i32)))
    (import "amigo" "mouse_wheel" (func $wheel (result i32)))
    (import "amigo" "mouse_dx" (func $dx (result f32)))
    (import "amigo" "mouse_grab" (func $grab (param i32)))
    (import "amigo" "mouse_grabbed" (func $grabbed (result i32)))
    (import "amigo" "save" (func $save (param i32 i32) (result i32)))
    (import "amigo" "load" (func $load (param i32 i32) (result i32)))
    (import "amigo" "rectfill" (func $rectfill (param i32 i32 i32 i32 i32)))
    (memory (export "memory") 1)
    (global $h (mut i32) (i32.const 7))
    (func $mix (param i32) (global.set $h (i32.add (i32.mul (global.get $h) (i32.const 16777619)) (local.get 0))))
    (func (export "init")
        (drop (call $set_mode (i32.const 32) (i32.const 32) (i32.const 1)))
        (drop (call $load (i32.const 0) (i32.const 4))))
    (func (export "update")
        (call $mix (call $random))
        (call $mix (i32.trunc_f64_s (f64.mul (call $time) (f64.const 1000))))
        (call $mix (call $key (i32.const 65))) (call $mix (call $keyp (i32.const 65))) (call $mix (call $btnp (i32.const 1)))
        (call $mix (call $mx)) (call $mix (call $my)) (call $mix (call $mb)) (call $mix (call $wheel))
        (call $mix (i32.reinterpret_f32 (call $dx))) (call $mix (call $grabbed))
        (if (call $keyp (i32.const 71)) (then (call $grab (i32.const 1))))
        (if (call $keyp (i32.const 81)) (then (unreachable)))
        (if (call $keyp (i32.const 83)) (then
            (i32.store (i32.const 0) (i32.add (i32.load (i32.const 0)) (i32.const 1)))
            (drop (call $save (i32.const 0) (i32.const 4)))
            (drop (call $load (i32.const 4) (i32.const 4)))))
        (call $mix (i32.load (i32.const 0))) (call $mix (i32.load (i32.const 4))))
    (func (export "draw") (call $rectfill (i32.const 0) (i32.const 0) (i32.const 32) (i32.const 32) (i32.or (global.get $h) (i32.const 255)))))"#;

fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("amigo-replay-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("nosy.wat"), NOSY).unwrap();
    dir
}

fn begin(dir: &Path, seed: u64) -> Runtime {
    let rt = Runtime::load(&dir.join("nosy.wat"), &Options { fuel: 1_000_000, seed, persist: true, record: true });
    assert!(rt.error.is_none(), "{:?}", rt.error);
    rt
}

fn screen(rt: &Runtime) -> u64 {
    look(&rt.console().gfx)
}

/// Runs frames with all sorts of input, still for long whiles in between.
fn fidget(rt: &mut Runtime, frames: u32, dice: &mut u32) {
    for _ in 0..frames {
        *dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
        let r = *dice >> 8;
        let i = &mut rt.console_mut().input;
        i.begin_frame();
        if r % 400 < 60 {
            match r / 400 % 8 {
                0 => i.keys[b'A' as usize] ^= true,
                1 => i.keys[[b'S', b'G', b'X'][r as usize / 4000 % 3] as usize] ^= true,
                2 => i.buttons ^= 1 << (r / 4000 % 10),
                3 => i.mouse = ((r / 4000 % 900) as i32 - 300, -((r / 400_000) as i32)),
                4 => i.mouse_buttons ^= 1 << (r / 4000 % 3),
                5 => i.wheel = (r / 4000 % 7) as i32 - 3,
                6 => i.motion = (r as f32 * 0.37, -0.5),
                _ => (i.grab, i.mouse_inside) = (false, !i.mouse_inside),
            }
        }
        rt.frame();
    }
}

fn play(p: &mut Player, rt: &mut Runtime) {
    while p.step(rt) {}
}

#[test]
fn a_replay_runs_as_the_game_did() {
    let dir = folder("same");
    std::fs::write(dir.join("nosy.sav"), [9, 0, 0, 0]).unwrap();
    let mut rt = begin(&dir, 77);
    let mut dice = 5;
    fidget(&mut rt, 1000, &mut dice);
    let m = rt.mark("here").unwrap();
    assert_eq!((m.replay.as_str(), m.mark, m.frame, m.fps), ("nosy-1", 1, 1000, 60));
    let then = screen(&rt);
    // A state loaded on the way is part of it, and so is what follows.
    let state = rt.snapshot().unwrap();
    fidget(&mut rt, 333, &mut dice);
    rt.restore(&state).unwrap();
    fidget(&mut rt, 1234, &mut dice);
    let end = screen(&rt);
    drop(rt);
    let saved = std::fs::read(dir.join("nosy.sav")).unwrap();
    assert_ne!(saved, [9, 0, 0, 0], "it saved");

    let r = Replay::open(&dir.join("replays/nosy-1.replay")).unwrap();
    assert_eq!((r.frames, r.marks.clone()), (2567, vec![(1000, "here".to_string())]));
    assert_eq!((r.when("mark1"), r.when("0:02.5"), r.when("2s"), r.when("77")), (Ok(1000), Ok(150), Ok(120), Ok(77)));
    assert!(r.when("mark2").is_err() && r.when("soon").is_err());
    // The cart may change since: the replay has its own.
    std::fs::write(dir.join("nosy.wat"), "(module)").unwrap();
    let mut again = Runtime::again(&r.cart(), &r);
    let mut p = Player::new(r.clone());
    while p.frame < 1000 {
        assert!(p.step(&mut again));
    }
    assert_eq!(screen(&again), then);
    play(&mut p, &mut again);
    assert_eq!((screen(&again), p.frame, p.strayed), (end, 2567, None));
    assert_eq!(std::fs::read(dir.join("nosy.sav")).unwrap(), saved, "playing back leaves the save alone");

    // Something else is noticed.
    let mut other = r.clone();
    other.start.seed = 78;
    let mut rt = Runtime::again(&other.cart(), &other);
    let mut p = Player::new(other);
    play(&mut p, &mut rt);
    assert_eq!(p.strayed, Some(60));
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn a_run_cut_short_plays_up_to_there() {
    let dir = folder("cut");
    let mut rt = begin(&dir, 3);
    fidget(&mut rt, 900, &mut 11);
    drop(rt);
    let path = dir.join("replays/nosy-1.replay");
    let data = std::fs::read(&path).unwrap();
    let whole = Replay::parse(&path, &data).unwrap();
    assert_eq!(whole.frames, 900);
    for cut in [data.len() - 1, data.len() - 7, data.len() / 2, data.len() / 3] {
        let r = Replay::parse(&path, &data[..cut]).unwrap();
        assert!(r.frames <= 900 && r.frames > 0);
        let mut rt = Runtime::again(&whole.cart(), &r);
        let mut p = Player::new(r);
        play(&mut p, &mut rt);
        assert_eq!(p.strayed, None);
    }
    assert!(Replay::parse(&path, b"AMIGOST2").is_err());
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn crashes_are_kept_and_short_runs_are_not() {
    let dir = folder("crash");
    let mut rt = begin(&dir, 3);
    fidget(&mut rt, SHORT - 1, &mut 4);
    drop(rt);
    assert!(!dir.join("replays").exists());

    let mut rt = begin(&dir, 3);
    fidget(&mut rt, 20, &mut 4);
    rt.console_mut().input.begin_frame();
    rt.console_mut().input.keys[b'Q' as usize] = true;
    rt.frame();
    assert!(rt.error.is_some());
    // While the console is still running.
    let r = Replay::open(&dir.join("replays/nosy-1.replay")).unwrap();
    assert_eq!(r.frames, 21);
    let mut again = Runtime::again(&r.cart(), &r);
    play(&mut Player::new(r), &mut again);
    assert_eq!(again.error, rt.error);
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn old_replays_make_room_but_marked_ones_stay() {
    let dir = folder("tidy");
    for n in 1..=KEEP as u32 + 5 {
        // The first two are of an older build.
        std::fs::write(dir.join("nosy.wat"), if n <= 2 { NOSY.replace("16777619", "16777621") } else { NOSY.into() }).unwrap();
        let mut rt = begin(&dir, n as u64);
        fidget(&mut rt, SHORT, &mut 4);
        if n == 4 {
            rt.mark("keep");
        }
    }
    let left: Vec<u32> = numbered(&dir.join("replays"), "nosy").iter().map(|r| r.0).collect();
    let mut want: Vec<u32> = (6..=KEEP as u32 + 5).collect();
    want.insert(0, 4);
    assert_eq!(left.len(), KEEP + 1);
    assert_eq!(left, want);
    let carts = std::fs::read_dir(dir.join("replays")).unwrap().flatten().filter(|e| e.path().extension().is_some_and(|x| x == "cart")).count();
    assert_eq!(carts, 1, "the older build went with its replays");
    std::fs::remove_dir_all(&dir).ok();
}

#[test]
fn any_place_can_be_gone_to_and_played_on_from() {
    let dir = folder("jump");
    let mut rt = begin(&dir, 21);
    let mut dice = 9;
    fidget(&mut rt, 700, &mut dice);
    // The save goes back too.
    rt.console_mut().input.begin_frame();
    rt.console_mut().input.keys[b'S' as usize] ^= true;
    rt.frame();
    rt.mark("there").unwrap();
    let then = screen(&rt);
    fidget(&mut rt, 800, &mut dice);
    let end = screen(&rt);
    drop(rt);

    let r = Replay::open(&dir.join("replays/nosy-1.replay")).unwrap();
    assert_eq!((r.frames, r.keys.len(), r.keys[0].frame), (1501, 1, 701));
    let mut rt = Runtime::again(&r.cart(), &r);
    let mut p = Player::new(r.clone());
    // To the mark at once, without what came before it.
    p.jump(&mut rt, &r.keys[0]).unwrap();
    assert_eq!((p.frame, screen(&rt)), (701, then));
    play(&mut p, &mut rt);
    assert_eq!((p.frame, screen(&rt), p.strayed), (1501, end, None));

    // Moments kept on the way, some of them while nothing was pressed.
    let mut rt = Runtime::again(&r.cart(), &r);
    let mut p = Player::new(r.clone());
    let mut kept = vec![(p.key(&rt).unwrap(), screen(&rt))];
    while p.step(&mut rt) {
        if p.frame % 97 == 0 {
            kept.push((p.key(&rt).unwrap(), screen(&rt)));
        }
    }
    for i in [15, 0, 7, 3, 12] {
        let (k, look) = &kept[i];
        p.jump(&mut rt, k).unwrap();
        assert_eq!((p.frame as usize, screen(&rt)), (i * 97, *look));
        for _ in 0..200 {
            p.step(&mut rt);
        }
        assert_eq!(p.strayed, None);
    }
    play(&mut p, &mut rt);
    assert_eq!((screen(&rt), p.strayed), (end, None));

    // Another cart has no such place, and stays where it is.
    std::fs::write(dir.join("other.wat"), NOSY.replace("16777619", "16777621")).unwrap();
    let mut rt = Runtime::again(&dir.join("other.wat"), &r);
    let mut p = Player::new(r.clone());
    p.step(&mut rt);
    assert!(p.jump(&mut rt, &r.keys[0]).is_err());
    assert_eq!(p.frame, 1);
    std::fs::remove_dir_all(&dir).ok();
}
