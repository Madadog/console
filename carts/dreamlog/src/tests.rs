//! The rules, one at a time on small maps; the save; and the whole game,
//! played by the bot. What is proved about the real maps is in `solve.rs`.

use crate::bot::Bot;
use crate::days::*;
use crate::maps::{self, FlatSpot};
use crate::presence::*;
use crate::script;
use crate::sim::*;
use crate::words::*;
use crate::world::*;

fn dream(rows: &'static [&'static str], a: Matter, b: Matter, it: Manner) -> Dream {
    Dream { page: Page { a, b, it }, inked: false, wind: (1, 0), words: &[Word::Matter(Matter::Snow)], rows }
}
fn night(d: &Dream) -> Night {
    Night { place: 1, page: d.page, lamp: None, taken: 0, lucid: true, shifted: false, empty: false, gentle: false }
}
fn asleep(rows: &'static [&'static str], a: Matter, b: Matter, it: Manner) -> Sim {
    let d = dream(rows, a, b, it);
    Sim::new(&d, night(&d))
}
/// Hold the same buttons for a while; everything that happened.
fn hold(s: &mut Sim, frames: u32, i: Input) -> Vec<Event> {
    (0..frames)
        .flat_map(|_| {
            s.update(i);
            s.events.clone()
        })
        .collect()
}
const STILL: Input = Input { dx: 0.0, dy: 0.0, act: false, still: false, hurry: false };
const EAST: Input = Input { dx: 1.0, ..STILL };
const WEST: Input = Input { dx: -1.0, ..STILL };
const HUSH: Input = Input { still: true, ..STILL };

// ---------------------------------------------------------------- the ground

#[test]
fn what_would_not_hold_you_stops_you() {
    for (m, stops) in [
        (Matter::Bramble, true),
        (Matter::Water, true),
        (Matter::Glass, true),
        (Matter::Ember, true),
        (Matter::Snow, false),
        (Matter::Paper, false),
        (Matter::Smoke, false),
        (Matter::Wind, false),
    ] {
        let mut s = asleep(&["#########", "#S.a....#", "#########"], m, Matter::Snow, Manner::Waits);
        hold(&mut s, 400, EAST);
        assert_eq!(s.tile.0 < 3, stops, "{m:?} at {:?}", s.tile);
    }
}

#[test]
fn snow_is_slow_and_silent_and_paper_is_loud() {
    let far = |m, i: Input| {
        let mut s = asleep(&["############", "#Saaaaaaaaa#", "############"], m, Matter::Snow, Manner::Waits);
        let loudest = hold(&mut s, 90, i).iter().fold(0.0f32, |l, e| if let Event::Step { reach, .. } = e { l.max(*reach) } else { l });
        (s.you.x, loudest)
    };
    let (snow, hush) = far(Matter::Snow, EAST);
    let (paper, loud) = far(Matter::Paper, EAST);
    let (hurry, _) = far(Matter::Paper, Input { hurry: true, ..EAST });
    assert!(snow < paper && paper < hurry);
    assert_eq!(hush, 0.0);
    assert!(loud >= 9.0 * TS);
}

#[test]
fn wind_carries_you_the_way_it_blows_and_over_drops() {
    let mut s = asleep(&["############", "#Saa::::...#", "############"], Matter::Wind, Matter::Snow, Manner::Waits);
    let mut e = hold(&mut s, 20, EAST);
    e.extend(hold(&mut s, 200, STILL));
    assert!(e.contains(&Event::Carried));
    assert!(e.contains(&Event::Flown) && e.contains(&Event::Landed));
    assert_eq!(s.tile, (8, 1), "set down on the first ground after the drop");
    // And there is no going back against it.
    hold(&mut s, 200, WEST);
    assert_eq!(s.tile, (8, 1));
}

#[test]
fn wind_with_nowhere_to_take_you_has_dropped() {
    let mut s = asleep(&["#######", "#Saa###", "#..#..#", "#######"], Matter::Wind, Matter::Snow, Manner::Waits);
    hold(&mut s, 120, EAST);
    assert_eq!(s.tile, (3, 1));
    // The end of the lane walks like floor, though the one before it doesn't.
    hold(&mut s, 120, WEST);
    assert_eq!(s.tile, (3, 1), "back on to the wind, and it brings you back");
}

#[test]
fn you_can_step_out_of_the_wind_sideways() {
    let mut s = asleep(&["############", "#Saaaaaaaaa#", "#####.######", "############"], Matter::Wind, Matter::Snow, Manner::Waits);
    hold(&mut s, 30, EAST);
    hold(&mut s, 200, Input { dy: 1.0, ..STILL });
    assert_eq!(s.tile, (5, 2));
}

#[test]
fn corners_are_easy_to_go_round() {
    // Pushing east along a wall, a little off the line of a gap one tile
    // wide, gets you through it.
    for off in -7..=7 {
        let mut s = asleep(&["#######", "#..#..#", "#S....#", "#..#..#", "#######"], Matter::Snow, Matter::Snow, Manner::Waits);
        s.you.y += off as f32;
        hold(&mut s, 120, EAST);
        assert!(s.tile.0 >= 4, "{off} pixels off the line stops at {:?}", s.tile);
    }
}

#[test]
fn a_plate_holds_its_doors_open_and_it_can_be_the_one_on_it() {
    let mut s = asleep(&["##########", "#S1..5...#", "##########"], Matter::Snow, Matter::Snow, Manner::Waits);
    hold(&mut s, 14, EAST);
    assert_eq!((s.tile.0, s.at.doors), (2, 1));
    hold(&mut s, 200, EAST);
    assert_eq!(s.tile.0, 4, "it shuts when you step off");
    let mut s = asleep(&["##########", "#S...5...#", "###P######", "##########"], Matter::Snow, Matter::Snow, Manner::Waits);
    hold(&mut s, 200, EAST);
    assert_eq!(s.tile.0, 4, "nobody on a plate");
    let mut s = asleep(&["##########", "#S...5...#", "#######1##", "##########"], Matter::Snow, Matter::Snow, Manner::Waits);
    s.it = Some(It::new((7, 2), Manner::Waits, false));
    hold(&mut s, 200, EAST);
    assert_eq!(s.tile.0, 8, "it weighs as much as you do");
}

#[test]
fn a_door_that_shuts_at_your_back_lets_go_of_you() {
    let mut s = asleep(&["##########", "#S.5.....#", "#######1##", "##########"], Matter::Snow, Matter::Snow, Manner::Waits);
    s.it = Some(It::new((7, 2), Manner::Waits, false));
    while s.tile.0 < 4 {
        s.update(EAST);
    }
    s.it = None;
    hold(&mut s, 60, EAST);
    assert!(s.at.doors == 0 && s.tile.0 > 4, "stuck at {:?}", s.you.x);
}

// ----------------------------------------------------------------- writing

#[test]
fn a_word_goes_in_only_by_a_lamp_and_only_if_it_would_hold_you() {
    let rows: &[&str] = &["#########", "#SaL.bbP#", "#########"];
    let mut s = asleep(rows, Matter::Paper, Matter::Snow, Manner::Waits);
    assert_eq!(s.write(0, Word::Matter(Matter::Water)), Err(Refusal::NotHere));
    hold(&mut s, 14, EAST);
    assert_eq!(s.tile, (2, 1));
    let before = s.map().made.clone();
    assert_eq!(s.write(0, Word::Matter(Matter::Water)), Err(Refusal::Underfoot));
    assert_eq!(s.map().made, before, "a refusal changes nothing");
    assert!(s.write(0, Word::Matter(Matter::Snow)).is_ok());
    assert!(s.write(1, Word::Matter(Matter::Ember)).is_ok());
    s.lucid = false;
    assert_eq!(s.write(1, Word::Matter(Matter::Snow)), Err(Refusal::NotHere));
}

#[test]
fn what_burnt_stays_burnt_until_it_is_written_again() {
    let mut s = asleep(&["#########", "#SL.aabb#", "#########"], Matter::Bramble, Matter::Snow, Manner::Waits);
    let burnt = s.write(1, Word::Matter(Matter::Ember)).unwrap();
    assert_eq!(burnt.len(), 2);
    s.write(1, Word::Matter(Matter::Glass)).unwrap();
    assert_eq!(s.map().ground(4, 1), Ground::Floor);
    s.write(0, Word::Matter(Matter::Bramble)).unwrap();
    assert_eq!(s.map().ground(4, 1), Ground::Made(Matter::Bramble));
}

// ------------------------------------------------------------- the presence

const ROOM: &[&str] = &["##############", "#S..........P#", "#............#", "##############"];

#[test]
fn it_looks_before_it_comes_and_hurrying_is_faster() {
    let mut s = asleep(&["##############", "#S.....P.....#", "#............#", "##############"], Matter::Snow, Matter::Snow, Manner::Chases);
    let mut frames = 0;
    let mut noticed = None;
    let came = loop {
        s.update(STILL);
        frames += 1;
        if s.events.contains(&Event::Noticed) {
            noticed = Some(frames);
        }
        if s.events.contains(&Event::Hunts) {
            break frames;
        }
        assert!(frames < 600);
    };
    assert!(came - noticed.expect("it should look first") >= NOTICE);
}

#[test]
fn being_caught_takes_as_long_as_staying_put_does() {
    let mut s = asleep(&["##########", "#S....P..#", "##########"], Matter::Snow, Matter::Snow, Manner::Chases);
    let e = hold(&mut s, 1200, STILL);
    let grabbed = e.iter().position(|e| *e == Event::Grabbed);
    assert!(grabbed.is_some() && s.over == Some(End::Caught));
}

#[test]
fn held_still_in_shadow_it_passes_you_by() {
    let rows: &[&str] = &["##################", "#S...#...........#", "#....#..........P#", "#................#", "##################"];
    let mut s = asleep(rows, Matter::Snow, Matter::Snow, Manner::Chases);
    // It is on its way to where it last saw you, and you are there, holding
    // your breath.
    let i = s.it.as_mut().unwrap();
    i.mood = Mood::Hunt;
    let mut held = 0;
    while s.breath > 0.1 && s.over.is_none() && held < 280 {
        s.update(HUSH);
        held += 1;
    }
    assert_eq!(s.over, None);
    assert!(s.unseen());
}

#[test]
fn what_listens_goes_to_noise_and_nowhere_else() {
    let mut s = asleep(ROOM, Matter::Snow, Matter::Snow, Manner::Listens);
    let home = s.it.as_ref().unwrap().tile;
    hold(&mut s, 60, EAST);
    assert_eq!(s.it.as_ref().unwrap().tile, home, "walking on floor is quiet");
    let mut s = asleep(&["##############", "#Saaaaaa....P#", "#............#", "##############"], Matter::Paper, Matter::Snow, Manner::Listens);
    let e = hold(&mut s, 200, EAST);
    assert!(e.contains(&Event::Noticed), "and paper isn't");
}

#[test]
fn what_copies_steps_the_other_way() {
    let mut s = asleep(&["###########", "#S........#", "#.........#", "#....P....#", "###########"], Matter::Snow, Matter::Snow, Manner::Copies);
    hold(&mut s, 60, EAST);
    let gone = s.tile.0 - 1;
    hold(&mut s, 120, STILL);
    assert_eq!(s.it.as_ref().unwrap().tile, (5 - gone, 3));
    hold(&mut s, 20, Input { dy: 1.0, ..STILL });
    hold(&mut s, 60, STILL);
    assert_eq!(s.it.as_ref().unwrap().tile, (5 - gone, 2));
}

#[test]
fn what_follows_stops_two_steps_behind_and_can_be_met() {
    let mut s = asleep(ROOM, Matter::Snow, Matter::Snow, Manner::Follows);
    hold(&mut s, 900, STILL);
    let it = s.it.as_ref().unwrap().tile;
    assert_eq!((it.0 - s.tile.0).abs() + (it.1 - s.tile.1).abs(), BEHIND as i32);
    assert!(s.over.is_none() && s.breath == 1.0);
    hold(&mut s, 14, EAST);
    s.update(Input { act: true, ..STILL });
    assert_eq!(s.over, Some(End::Met));
}

#[test]
fn what_leads_opens_its_doors_and_waits_for_you() {
    let mut s = asleep(&["####################", "#S..P..H..........E#", "####################"], Matter::Snow, Matter::Snow, Manner::Leads);
    hold(&mut s, 600, STILL);
    let there = s.it.as_ref().unwrap().tile.0;
    assert!(there < 9, "it shouldn't go on without you: {there}");
    hold(&mut s, 900, EAST);
    assert_eq!(s.it.as_ref().unwrap().tile, (18, 1));
    assert!(s.at.its_open(7, 1));
}

#[test]
fn the_drift_catches_you_going_and_is_met_by_stopping() {
    // Snow all the way, then the top.
    let d = Dream { page: Page { a: Matter::Snow, b: Matter::Snow, it: Manner::Follows }, ..dream(&[
        "########################################",
        "#PSaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa.E#",
        "########################################",
    ], Matter::Snow, Matter::Snow, Manner::Follows) };
    let mut s = Sim::new(&d, Night { place: 6, ..night(&d) });
    hold(&mut s, 3000, EAST);
    assert_eq!(s.over, Some(End::Caught), "you can't outrun it");
    let mut s = Sim::new(&d, Night { place: 6, ..night(&d) });
    for _ in 0..9000 {
        let near = s.it.as_ref().map_or(99.0, |i| (i.x - s.you.x).hypot(i.y - s.you.y));
        let stop = near < 40.0 || s.holding && near < 64.0 || by_the_top(&s.at, s.tile);
        s.update(if stop { HUSH } else { EAST });
        if s.over.is_some() {
            break;
        }
    }
    assert_eq!(s.over, Some(End::Met), "breath {}, at {:?}", s.breath, s.tile);
}

#[test]
fn breath_runs_out_with_a_gasp_and_not_with_an_ending() {
    let mut s = asleep(ROOM, Matter::Snow, Matter::Snow, Manner::Waits);
    let e = hold(&mut s, 700, HUSH);
    assert!(e.contains(&Event::Gasped) && s.over.is_none());
    let long = |gentle| {
        let d = dream(ROOM, Matter::Snow, Matter::Snow, Manner::Waits);
        let mut s = Sim::new(&d, Night { gentle, ..night(&d) });
        (0..).find(|_| {
            s.update(HUSH);
            s.events.contains(&Event::Gasped)
        })
    };
    assert!(long(true).unwrap() > long(false).unwrap() * 19 / 10, "gentle is twice as long");
}

// ------------------------------------------------------------------ the maps

#[test]
fn the_maps_have_what_the_story_needs() {
    for n in 0..8 {
        let d = maps::dream(n);
        let m = Map::read(d);
        assert!(m.things.len() <= 32, "dream {n}: more things than there are bits for");
        let signs = m.things.iter().filter(|t| matches!(t.kind, Kind::Sign(_))).count();
        let written = if n == 0 { script::STAIRWELL_SIGNS.len() } else if n < 7 { script::SIGNS[n].len() } else { signs };
        assert_eq!(signs, written, "dream {n}: signs on the map, and in the script");
        assert_eq!(m.things.iter().filter(|t| matches!(t.kind, Kind::Word(_))).count(), d.words.len(), "dream {n}: words");
        assert_eq!(m.things.iter().filter(|t| t.kind == Kind::Keepsake).count(), (1..7).contains(&n) as usize, "dream {n}: keepsakes");
        assert_eq!(m.things.iter().filter(|t| t.kind == Kind::Form).count(), (n == 3) as usize);
    }
    let stairs = Place::new(Map::read(maps::dream(0)));
    for w in maps::WAYS {
        assert!(stairs.way(Feet::You, stairs.map.start, w).is_some(), "no way down to {w:?}");
    }
    assert!(maps::dream(3).inked);
}

#[test]
fn everything_in_the_flat_can_be_walked_to() {
    let (x0, y0, x1, y1) = maps::FLAT_FLOOR;
    let free = |x: f32, y: f32| {
        let (x, y) = (x as i32, y as i32);
        x >= x0 && x < x1 && y >= y0 && y < y1
            && !maps::FLAT.iter().any(|s| x >= s.solid.0 && x < s.solid.0 + s.solid.2 && y >= s.solid.1 && y < s.solid.1 + s.solid.3)
    };
    let fits = |x: i32, y: i32| [(-5, -5), (5, -5), (-5, 5), (5, 5)].iter().all(|(a, b)| free((x + a) as f32, (y + b) as f32));
    let start = maps::FLAT_WAKE;
    assert!(fits(start.0, start.1), "you wake up inside something");
    let mut been = std::collections::HashSet::from([start]);
    let mut todo = vec![start];
    while let Some((x, y)) = todo.pop() {
        for p in [(x + 1, y), (x - 1, y), (x, y + 1), (x, y - 1)] {
            if fits(p.0, p.1) && been.insert(p) {
                todo.push(p);
            }
        }
    }
    for s in maps::FLAT {
        let near = been.iter().any(|p| (p.0 - s.stand.0).pow(2) + (p.1 - s.stand.1).pow(2) < 100);
        assert!(near, "{:?} is out of reach", s.what);
    }
}

// ------------------------------------------------------------------ the days

#[test]
fn a_save_from_the_old_game_is_known_and_not_read() {
    assert_eq!(Save::from_bytes(&[0xD7, 63, 63, 0x7e, 1]), Found::Old);
    assert_eq!(Save::from_bytes(&[0xD7]), Found::Old);
    assert_eq!(Save::from_bytes(&[]), Found::Nothing);
}

#[test]
fn a_damaged_save_is_never_mistaken_for_a_good_one() {
    let mut s = Save { chapter: 3, order: [1, 3, 2, 0, 0, 0], owned: 0x3ff, ..Save::default() };
    s.rubbed[2][1][0] = Some(Word::Matter(Matter::Ember));
    let b = s.to_bytes();
    assert_eq!(b.len(), SAVE_LEN);
    assert_eq!(Save::from_bytes(&b), Found::Good(Box::new(s)));
    for n in 1..b.len() {
        assert_eq!(Save::from_bytes(&b[..n]), Found::Bad, "cut off at {n}");
    }
    for i in 0..b.len() {
        for flip in [1u8, 0x80, 0xff] {
            let mut c = b.clone();
            c[i] ^= flip;
            assert!(!matches!(Save::from_bytes(&c), Found::Good(_)), "byte {i} changed by {flip}");
        }
    }
    assert_eq!(Save::from_bytes(&[b.clone(), vec![0]].concat()), Found::Bad);
}

#[test]
fn a_save_that_adds_up_but_makes_no_sense_is_refused() {
    let odd: Vec<(&str, Save)> = vec![
        ("a chapter with no dreams behind it", Save { chapter: 3, ..Save::default() }),
        ("the same dream twice", Save { chapter: 2, order: [1, 1, 0, 0, 0, 0], ..Save::default() }),
        ("a beat that isn't there", Save { beat: 9, ..Save::default() }),
        ("a chapter that isn't there", Save { chapter: 10, order: [1, 2, 3, 4, 5, 6], ..Save::default() }),
        ("too much door", Save { door: 8, ..Save::default() }),
        ("asleep in a place that isn't there", Save { asleep: 9, ..Save::default() }),
    ];
    for (what, s) in odd {
        assert_eq!(Save::from_bytes(&s.to_bytes()), Found::Bad, "{what}");
    }
}

#[test]
fn the_pen_refuses_to_change_her() {
    let mut d = Days::new(Save { owned: 0xffff, ..Save::default() });
    let before = d.save.pages[3];
    for m in Manner::ALL {
        assert_eq!(d.write(3, 2, Word::Manner(m)), Err(script::IDA_REFUSES[m as usize]));
    }
    assert_eq!(d.save.pages[3], before);
}

#[test]
fn a_page_has_to_be_read_over_before_bed() {
    let mut d = Days::new(Save::default());
    assert_eq!(d.bed(), Ok(1), "the first night there is nothing to read");
    d.sleep(1);
    d.wake(true);
    assert_eq!(d.bed(), Err(script::BED));
    d.read_over(1);
    assert_eq!(d.bed(), Ok(1));
    d.write(1, 0, Word::Matter(Matter::Snow)).unwrap();
    assert_eq!(d.bed(), Err(script::BED), "it was changed since");
}

#[test]
fn hints_come_after_two_bad_wakings_and_a_way_out_after_four() {
    let mut d = Days::new(Save::default());
    for bad in 1..=4 {
        d.sleep(1);
        let said = d.wake(true);
        assert_eq!(said.is_empty(), bad > 1, "the first waking is told, once");
        assert_eq!(d.margin(1), script::MARGINS[1]);
        // Without the word the hints are about, they say where it is.
        d.save.owned &= !Word::Matter(Matter::Snow).bit();
        assert_eq!(d.hint(1), if bad < 2 { "" } else { script::FIND_SNOW });
        d.save.owned |= Word::Matter(Matter::Snow).bit();
        assert_eq!(d.hint(1), ["", "", script::HINTS[1][0], script::HINTS[1][0], script::HINTS[1][1]][bad]);
        assert_eq!(d.offers(1), bad == 4);
    }
    d.sleep_on_it(1);
    assert!(d.sleep(1).shifted && !d.offers(1));
}

#[test]
fn slept_on_every_dream_can_be_walked_to_its_end() {
    for n in 1..=6 {
        let d = maps::dream(n);
        let mut s = Sim::new(d, Night { place: n, shifted: true, ..night(d) });
        let it = s.it.as_ref().unwrap();
        assert!(!it.manner.hunts() || n == 3, "dream {n}");
        let to = if matches!(n, 3 | 6) { s.map().end().unwrap() } else { it.tile };
        let way = s.at.way(Feet::You, s.tile, to).unwrap_or_else(|| panic!("dream {n}: no way"));
        for step in way {
            let (gx, gy) = middle((step.x, step.y));
            for _ in 0..60 {
                let axis = |d: f32| if d.abs() < 1.5 { 0.0 } else { d.signum() };
                s.update(Input { dx: axis(gx - s.you.x), dy: axis(gy - s.you.y), act: true, ..STILL });
                if s.over.is_some() || s.tile == (step.x, step.y) {
                    break;
                }
            }
        }
        hold(&mut s, 1200, HUSH);
        assert_eq!(s.over, Some(End::Met), "dream {n}, at {:?}", s.tile);
    }
}

#[test]
fn the_door_goes_up_and_comes_down_and_is_quicker_each_time() {
    let mut long = Vec::new();
    for tries in 1..=8 {
        let mut n = Nerve::new(tries - 1, tries);
        let mut top = (0.0, 0);
        let mut t = 0;
        let mut last = 0.0;
        while !n.stay() {
            t += 1;
            assert!((n.level - last).abs() < 0.04, "it comes and goes smoothly");
            last = n.level;
            if n.level > top.0 {
                top = (n.level, t);
            }
        }
        assert!(top.0 > 0.95 && top.1 < t / 2, "it rises first, and takes longer to go");
        assert!(n.level < 0.05);
        long.push(t);
    }
    assert!(long.windows(2).all(|w| w[1] < w[0]), "{long:?}");
    assert!(long[0] < 60 * 12);
}

#[test]
fn one_step_of_the_door_a_day_until_the_last_day() {
    let mut d = Days::new(Save::default());
    assert_eq!(d.door(), Ok(0));
    d.door_step();
    assert_eq!(d.door(), Err(script::DOOR_NOT_YET));
    d.sleep(1);
    d.finish(1);
    assert_eq!(d.door(), Ok(1), "another day");
    (d.save.chapter, d.save.order) = (8, [1, 2, 3, 4, 5, 6]);
    while d.door().is_ok() {
        d.door_step();
    }
    assert_eq!(d.save.door as usize, script::DOOR_STEPS.len());
}

#[test]
fn everything_in_the_flat_has_something_to_say_on_every_day() {
    for chapter in 0..=9 {
        let mut order = [0; 6];
        for (n, o) in order.iter_mut().enumerate().take(chapter.min(6)) {
            *o = n as u8 + 1;
        }
        let d = Days::new(Save { chapter: chapter as u8, order, ..Save::default() });
        for s in maps::FLAT {
            let ours = matches!(s.what, FlatSpot::Bed | FlatSpot::Desk | FlatSpot::Door | FlatSpot::Keepsakes);
            assert_eq!(d.look(s.what).is_empty(), ours, "{:?} in chapter {chapter}", s.what);
        }
    }
}

#[test]
fn the_pencil_does_nothing_at_the_curve_but_on_the_hill() {
    let mut c = Curve::new();
    assert_eq!(c.pencil(Matter::Snow), Err(script::CURVE_INK));
    c.task = Task::Away;
    assert!(c.pencil(Matter::Snow).is_ok());
    c.task = Task::Ida;
    assert_eq!(c.pencil(Matter::Snow), Err(script::CURVE_INK));
}

// -------------------------------------------------------------- all of it

fn told(b: &Bot) -> String {
    format!(
        "{} nights, {} min of play, caught {:?}, least breath {:?}",
        b.nights,
        b.frames / 3600,
        &b.caught[1..],
        b.worst[1..].iter().map(|w| (w * 100.0) as i32).collect::<Vec<_>>()
    )
}

#[test]
fn the_whole_of_it_can_be_played_to_the_last_line() {
    let mut b = Bot::new(false, false);
    b.play();
    println!("{}", told(&b));
    assert_eq!(b.days.save.order, [1, 2, 3, 4, 5, 6]);
    for beat in ["FalseMorning", "Ask", "LastEntry", "Report", "Written", "Crash", "Curve", "Door", "Street", "LastLine", "Credits"] {
        assert_eq!(b.been.iter().filter(|x| *x == beat).count(), 1, "{beat}, once");
    }
}

#[test]
fn and_the_other_way_round_with_every_keepsake() {
    let mut b = Bot::new(true, true);
    b.play();
    println!("{}", told(&b));
    assert_eq!(b.days.save.order, [1, 3, 2, 5, 4, 6]);
    assert!((1..7).all(|n| b.days.save.keepsake(n)));
}

/// Of the tiles you can get to in a dream as it was dreamt, those where it
/// would see you from its place.
fn seen_from_home(n: usize) -> Vec<(i32, i32)> {
    let d = maps::dream(n);
    let p = Place::new(Map::read(d));
    let home = p.map.home.unwrap();
    let mut been = vec![p.map.start];
    let mut i = 0;
    while i < been.len() {
        for s in p.steps(Feet::You, been[i].0, been[i].1) {
            if !been.contains(&(s.x, s.y)) {
                been.push((s.x, s.y));
            }
        }
        i += 1;
    }
    let near = |t: &(i32, i32)| ((t.0 - home.0) as f32).hypot((t.1 - home.1) as f32) <= SEES;
    been.into_iter().filter(|t| near(t) && p.sight(middle(home), middle(*t))).collect()
}

/// Walk to a tile. False if the night ended first.
fn go(s: &mut Sim, to: (i32, i32), hurry: bool) -> bool {
    for step in s.at.way(Feet::You, s.tile, to).expect("a way there") {
        let (gx, gy) = middle((step.x, step.y));
        for _ in 0..90 {
            let axis = |d: f32| if d.abs() < 1.5 { 0.0 } else { d.signum() };
            s.update(Input { dx: axis(gx - s.you.x), dy: axis(gy - s.you.y), hurry, ..STILL });
            if s.tile == (step.x, step.y) || s.over.is_some() {
                break;
            }
        }
    }
    s.over.is_none()
}

#[test]
fn on_the_first_night_the_keeper_catches_you_or_you_get_away() {
    let d = maps::dream(1);
    let seen = seen_from_home(1);
    let at = *seen.iter().max_by_key(|t| t.0).expect("he should see you somewhere, on the first night");
    let first = Night { place: 1, lucid: false, ..night(d) };
    // Look at him for as long as he looks at you.
    let mut s = Sim::new(d, first);
    assert!(go(&mut s, at, false));
    let e = hold(&mut s, 1500, STILL);
    assert!(e.contains(&Event::Grabbed) && s.over == Some(End::Caught));
    // Run, as soon as he comes.
    let mut s = Sim::new(d, first);
    assert!(go(&mut s, at, false));
    while s.it.as_ref().unwrap().mood != Mood::Hunt {
        s.update(STILL);
        assert!(s.over.is_none());
    }
    let start = s.map().start;
    assert!(go(&mut s, start, true), "there should be time to run");
    assert!(hold(&mut s, 900, HUSH).contains(&Event::Lost) || s.over.is_none());
}

#[test]
fn a_long_night_that_comes_to_nothing_counts_as_a_bad_one() {
    let rows = &["##########", "#S..w....#", "##########"];
    let mut s = asleep(rows, Matter::Snow, Matter::Snow, Manner::Waits);
    hold(&mut s, FRUITLESS, STILL);
    assert!(!s.fruitless(), "not yet");
    hold(&mut s, 1, STILL);
    assert!(s.fruitless());
    hold(&mut s, 60, EAST);
    assert!(!s.fruitless(), "a word was found");
}

#[test]
fn a_press_a_step_too_soon_still_counts_and_only_once() {
    let rows = &["##########", "#S....s..#", "##########"];
    let mut s = asleep(rows, Matter::Snow, Matter::Snow, Manner::Waits);
    while s.you.x < 4.7 * TS {
        s.update(EAST);
    }
    assert!(s.sign().is_none());
    s.update(Input { act: true, ..EAST });
    let e = hold(&mut s, 60, EAST);
    assert_eq!(e.iter().filter(|e| matches!(e, Event::Read(0))).count(), 1);
    // But not from the other end of the room.
    let mut s = asleep(rows, Matter::Snow, Matter::Snow, Manner::Waits);
    s.update(Input { act: true, ..EAST });
    assert!(!hold(&mut s, 200, EAST).iter().any(|e| matches!(e, Event::Read(_))));
}

#[test]
fn with_no_way_to_you_it_keeps_level_whether_it_hunts_or_follows() {
    let rows = &["#....................#", "#.P..................#", "#::::::::::::::::::::#", "#.S..................#", "#....................#"];
    for m in [Manner::Chases, Manner::Follows] {
        let mut s = asleep(rows, Matter::Snow, Matter::Snow, m);
        let e = hold(&mut s, 300, EAST);
        let at = s.it.as_ref().unwrap();
        assert!((at.tile.0 - s.tile.0).abs() <= 1 && at.tile.1 == 1, "{m:?}: it is at {:?}, you at {:?}", at.tile, s.tile);
        hold(&mut s, 60, STILL);
        assert!(s.it.as_ref().unwrap().facing.1 > 0.9, "{m:?} should face you");
        // However long it looks at you, it can't wake you from there.
        let e = [e, hold(&mut s, 3000, STILL)].concat();
        assert!(!e.contains(&Event::Grabbed) && s.over.is_none());
    }
}

#[test]
fn on_the_first_night_the_conductor_runs_level_with_you_and_cannot_reach_you() {
    let d = maps::dream(2);
    let mut s = Sim::new(d, Night { place: 2, lucid: false, ..night(d) });
    let home = s.it.as_ref().unwrap().tile;
    let into = Input { dy: -1.0, ..STILL };
    let mut e = Vec::new();
    while !s.carried {
        e.extend(hold(&mut s, 1, into));
    }
    let mut ran = 0;
    for _ in 0..1200 {
        e.extend(hold(&mut s, 1, STILL));
        ran = ran.max(s.it.as_ref().unwrap().tile.0 - home.0);
    }
    assert!(e.contains(&Event::Noticed) && e.contains(&Event::Hunts), "she should see you go by");
    assert!(ran >= 8, "she should run for it, not {ran} tiles");
    assert!(!e.contains(&Event::Grabbed) && s.over.is_none());
}

#[test]
fn when_it_is_over_every_door_is_open_and_nobody_is_there() {
    let mut b = Bot::new(false, false);
    b.play();
    let mut d = Days::new(b.days.save.clone());
    assert!(d.bed().is_ok());
    for n in 1..=6 {
        assert!(d.save.open(n));
        let mut s = Sim::new(maps::dream(n), d.sleep(n));
        assert!(s.it.is_none(), "dream {n}");
        assert!(hold(&mut s, 600, EAST).iter().all(|e| !matches!(e, Event::Caught | Event::Met)));
        d.wake(false);
        assert!(matches!(Save::from_bytes(&d.save.to_bytes()), Found::Good(_)) && d.save.chapter == 9);
    }
}

#[test]
fn a_game_put_down_in_the_middle_of_a_dream_is_picked_up_there() {
    let mut d = Days::new(Save::default());
    let mut s = Sim::new(maps::dream(1), d.sleep(1));
    let word = s.map().things.iter().find(|t| matches!(t.kind, Kind::Word(_))).map(|t| (t.x, t.y)).unwrap();
    if s.at.way(Feet::You, s.tile, word).is_some() {
        go(&mut s, word, true);
        d.keep(&s);
    }
    let Found::Good(back) = Save::from_bytes(&d.save.to_bytes()) else { panic!("it should load") };
    let mut again = Days::new(*back);
    assert_eq!(again.save.asleep, 2, "asleep, in dream 1");
    let s2 = Sim::new(maps::dream(1), again.sleep(1));
    assert_eq!((s2.lamp, s2.taken), (s.lamp, s.taken));
    assert_eq!(again.save.owned, d.save.owned);
}

// ------------------------------------------------- what isn't in the log

/// Everything dreamt, and nothing found.
fn june() -> Save {
    Save { chapter: 9, order: [1, 2, 3, 4, 5, 6], owned: 0xffff, known: 0x7e, noted: true, ..Save::default() }
}

#[test]
fn a_save_with_nothing_found_in_it_is_the_same_as_it_always_was() {
    // They are kept in bytes that used to be written as nothing.
    let none = june().to_bytes();
    let some = Save { beaten: 5, under: 2, reached: [4, 2, 0], oath: 1, ..june() };
    let b = some.to_bytes();
    assert_eq!(none.len(), b.len());
    assert!(none.iter().zip(&b).take(SAVE_LEN - 2).all(|(n, s)| n == s || *n == 0));
    assert_eq!(Save::from_bytes(&b), Found::Good(Box::new(some)));
}

#[test]
fn nothing_is_found_too_soon_or_twice() {
    let mut d = Days::new(Save::default());
    assert!((0..3).all(|n| !d.can_find(n)), "not before you know a dream for one");
    d.save = june();
    assert!((0..3).all(|n| d.can_find(n)));
    d.save.beaten = 2;
    assert_eq!([0, 1, 2].map(|n| d.can_find(n)), [true, false, true]);
}

#[test]
fn the_way_down_is_somewhere_you_can_stand() {
    let s = Sim::new(maps::dream(0), Days::new(june()).sleep(0));
    let (w, h) = (s.map().w, s.map().h);
    let by: Vec<_> = (0..w * h).map(|i| (i % w, i / w)).filter(|&t| maps::by_the_drop(t) && s.at.way(Feet::You, s.tile, t).is_some()).collect();
    assert!(by.len() > 8, "{by:?}");
    assert!(!maps::by_the_drop(s.tile), "but not where you come in");
}

#[test]
fn the_form_comes_back_when_it_is_all_to_do_with_copies() {
    let mut d = Days::new(june());
    let taken = 1 << form_in_stacks();
    assert!(d.in_triplicate(IN_TRIPLICATE, taken));
    assert!(!d.in_triplicate(IN_TRIPLICATE, 0), "it has to have been taken");
    assert!(!d.in_triplicate(maps::dream(3).page, taken));
    d.save.beaten = 4;
    assert!(!d.in_triplicate(IN_TRIPLICATE, taken));

    // It can be written by a lamp once she has gone, and never while she's there.
    for empty in [false, true] {
        let mut s = Sim::new(maps::dream(3), Night { place: 3, page: maps::dream(3).page, lamp: Some(0), taken: 0, lucid: true, shifted: false, empty, gentle: false });
        assert!(s.at_lamp().is_some());
        for m in Manner::ALL {
            assert_eq!(s.write(2, Word::Manner(m)).is_ok(), empty && m == Manner::Copies, "{m:?}, empty {empty}");
        }
        if empty {
            for blank in 0..2 {
                assert!(s.page.a == Matter::Paper && blank == 0 || s.write(blank, Word::Matter(Matter::Paper)).is_ok());
            }
            assert_eq!(s.page, IN_TRIPLICATE);
            assert!(s.at.way(Feet::You, s.tile, maps::the_form()).is_some(), "and be walked to");
        }
    }
}

#[test]
fn all_three_in_any_order_and_then_there_is_september() {
    for order in [[0, 1, 2], [2, 1, 0], [1, 0, 2]] {
        let mut d = Days::new(june());
        for (i, n) in order.into_iter().enumerate() {
            assert!(d.can_find(n) && d.save.chapter == 9);
            let deep = d.go_under(n);
            assert_eq!((deep.which, deep.room), (n, 0));
            assert!(matches!(Save::from_bytes(&d.save.to_bytes()), Found::Good(_)));
            assert_eq!(d.come_up(Some(n)), i == 2);
        }
        let mut been = Vec::new();
        while d.save.chapter == 10 {
            been.push(d.beat());
            assert_eq!(Save::from_bytes(&d.save.to_bytes()), Found::Good(Box::new(d.save.clone())));
            d.next();
        }
        assert!(been.contains(&Beat::BackCover) && been.contains(&Beat::Hearing) && been.last() == Some(&Beat::LastCredits));
        assert!(d.save.chapter == 11 && matches!(d.beat(), Beat::Home(_)));
        assert!((0..3).all(|n| !d.can_find(n)));
    }
}

#[test]
fn found_early_they_wait_for_the_credits() {
    let mut b = Bot::new(false, false);
    b.days.save.beaten = 7;
    b.play();
    assert_eq!(b.been.last().map(String::as_str), Some("Credits"));
    assert_eq!(b.days.save.chapter, 10, "the ending there always was, and then the other");
    // Without them there is only June.
    let mut b = Bot::new(false, false);
    b.days.save.beaten = 3;
    b.play();
    assert_eq!(b.days.save.chapter, 9);
}

#[test]
fn coming_back_up_keeps_how_far_down_you_had_got() {
    let mut d = Days::new(june());
    let mut deep = d.go_under(1);
    deep.room = 2;
    d.got_to(&deep);
    d.come_up(None);
    assert_eq!((d.save.under, d.save.beaten), (0, 0));
    assert_eq!(d.go_under(1).room, 2);
    // The last of them is always begun at its beginning.
    deep.room = 6;
    d.got_to(&deep);
    assert_eq!(d.go_under(1).room, 4);
}

#[test]
fn the_recording_goes_on_only_while_you_hold_your_breath() {
    use crate::hearing::*;
    let mut h = Hearing::new();
    h.said();
    h.answer();
    h.said();
    assert_eq!(h.part, Part::Tape);
    for _ in 0..600 {
        h.update(false);
    }
    assert_eq!((h.at, h.k), (0, 0), "nobody is made to hear it");
    let (mut frames, mut sung) = (0, 0);
    while h.part == Part::Tape {
        // Letting go as often as you like loses nothing.
        h.update(frames % 7 != 0);
        frames += 1;
        sung += h.note.is_some() as usize;
        assert!(frames < 60 * 60 * 6, "it ends");
    }
    let songs: usize = script::TAPE.iter().map(|t| if let script::Heard::Song { lines, .. } = t.1 { VERSES[lines] } else { 0 }).sum();
    assert_eq!(sung, songs);
    h.update(true);
    assert_eq!(h.part, Part::Heard, "you let go when you like");
    h.update(false);
    h.said();
    assert_eq!(h.part, Part::Over);
}
