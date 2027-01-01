//! What a new cart starts with: a few sprites, a level, sounds and a song.

use super::sheet::Sheet;
use crate::tunes::{Sound, Tunes, SONG};

/// Sprites and where they go in the sheet, in the base palette's colours.
#[rustfmt::skip]
const SPRITES: [(usize, &str); 22] = [
    (1, "..5555.. .555555. .57e7e.. .577777. ..cccc.. .7cccc7. ..bbbb.. ..e..e.."),
    (2, "..5555.. .555555. .57e7e.. .577777. ..cccc7. .7cccc.. ..bbbbe. ..e....."),
    (3, "..5555.. .555555. .57e7e.. .577777. .7cccc.. ..cccc7. .ebbbb.. .....e.."),
    (4, "..5555.. .555555. .57e7e.7 .5777777 7.cccc.. .7cccc.. ..bbbbe. ..e....."),
    (5, "...66... ..6776.. .677566. .675566. .675566. .665566. ..6666.. ...66..."),
    (6, "...66... ...76... ..6766.. ..6756.. ..6756.. ..6656.. ...66... ...66..."),
    (7, "........ ...7.... .7...7.. ....6... ..6..... .7..6.7. ....7... ........"),
    (8, "........ ........ ..9999.. .988889. 98788789 98888889 98888889 .999999."),
    (9, "........ ........ ........ ..9999.. .988889. 98788789 98888889 99999999"),
    (16, "88888888 98989889 99999999 39933993 33333333 33533333 33333353 33333333"),
    (17, "33333333 33353333 33333333 53333333 33333533 33333333 33533333 33333335"),
    (18, "ddddddde deeeeeee deeeeeee eeeeeeee dddedddd eeeedeee eeeedeee eeeeeeee"),
    (19, "........ ........ ...7.... ...d...7 7..d...d d.ddd.dd d.dedddd ddeededd"),
    (20, "..74444. ..744444 ..74444. ..7..... ..7..... ..7..... ..7..... .ddd...."),
    (21, "........ ..777... .77777.. 77777777 7777777d .dddddd. ........ ........"),
    (32, "...77... ...77... ..7cc7.. ..7cc7.. .77bb77. 7e7777e7 7.4664.7 ...66..."),
    (33, "...77... ...77... ..7cc7.. ..7cc7.. .77bb77. 7e7777e7 7.4664.7 ...4...."),
    (34, "...66... ...77... ...77... ...66... ...55... ........ ........ ........"),
    (35, "........ ..cccc.. .c7cccc. 2ffffff2 f6f66f6f .222222. ..2..2.. ........"),
    (36, "........ ..cccc.. .c7cccc. 2ffffff2 6f6ff6f6 .222222. .2....2. ........"),
    (37, "........ ..5..5.. .567765. ..7777.. ..7777.. .567765. ..5..5.. ........"),
    (38, "5..4...5 .4....4. ...55... 4.5..5.4 ..5..5.. ...55..4 .4...... 5...4..5"),
];

pub fn sheet() -> Sheet {
    let mut s = Sheet::new(128, 128);
    for (n, art) in SPRITES {
        for (i, c) in art.chars().filter(|c| *c != ' ').enumerate() {
            let c = if c == '.' { 0 } else { c.to_digit(16).unwrap_or(0) as u8 };
            s.set((n % 16 * 8 + i % 8) as i32, (n / 16 * 8 + i / 8) as i32, c);
        }
    }
    s
}

/// A level of 80 by 23 tiles: ground with gaps in it, platforms and coins.
pub fn level() -> (i32, i32, Vec<u8>) {
    let (w, h) = (80, 23);
    let mut t = vec![0u8; (w * h) as usize];
    let mut set = |x: i32, y: i32, v: u8| {
        if (0..w).contains(&x) && (0..h).contains(&y) {
            t[(y * w + x) as usize] = v;
        }
    };
    let gaps = [(18, 21), (37, 41), (58, 61)];
    for x in 0..w {
        if gaps.iter().any(|g| (g.0..g.1).contains(&x)) {
            continue;
        }
        let top = if (26..34).contains(&x) { 17 } else if (64..72).contains(&x) { 18 } else { 19 };
        set(x, top, 16);
        (top + 1..h).for_each(|y| set(x, y, 17));
    }
    for (x, y, long) in [(9, 15, 5), (17, 13, 5), (30, 12, 4), (36, 14, 6), (45, 14, 4), (51, 11, 5), (57, 15, 5)] {
        for i in 0..long {
            set(x + i, y, 18);
            set(x + i, y - 2, if i % 2 == 0 { 5 } else { 0 });
        }
    }
    [(23, 18), (24, 18), (48, 18), (49, 18), (55, 18)].iter().for_each(|&(x, y)| set(x, y, 19));
    [(6, 4), (22, 6), (43, 3), (63, 5)].iter().for_each(|&(x, y)| set(x, y, 21));
    (3..8).for_each(|i| set(64 + i, 16, 5));
    set(76, 18, 20);
    (w, h, t)
}

pub fn sound(name: &str, knobs: [i16; 12]) -> Sound {
    let mut s = Sound { knobs, ..Sound::EMPTY };
    for (to, c) in s.name.iter_mut().zip(name.bytes()) {
        *to = c;
    }
    s
}

pub fn tunes() -> Tunes {
    let mut t = Tunes::EMPTY;
    //             wave note slide hop len att fade vol vib tone dirt echo
    for (i, (name, k)) in [
        ("jump", [4, 58, 14, 0, 9, 0, 8, 45, 0, 90, 0, 0]),
        ("coin", [3, 83, 0, 5, 8, 0, 18, 40, 0, 95, 0, 20]),
        ("hurt", [2, 55, -20, 0, 14, 0, 12, 60, 40, 80, 40, 0]),
        ("shoot", [5, 88, -30, 0, 8, 0, 5, 35, 0, 90, 0, 0]),
        ("boom", [6, 66, -36, 0, 10, 0, 28, 70, 0, 80, 40, 10]),
        ("power", [3, 60, 12, 12, 30, 0, 20, 45, 40, 90, 0, 40]),
        ("blip", [3, 72, 0, 0, 2, 0, 3, 35, 0, 100, 0, 0]),
        ("bass", [1, 36, 0, 0, 9, 0, 8, 75, 0, 100, 10, 0]),
        ("lead", [4, 72, 0, 0, 7, 0, 14, 26, 12, 75, 0, 35]),
        ("hat", [6, 108, 0, 0, 1, 0, 3, 22, 0, 100, 0, 0]),
        ("snare", [6, 84, -12, 0, 3, 0, 8, 38, 0, 90, 0, 0]),
        ("kick", [0, 50, -26, 0, 5, 0, 5, 85, 0, 100, 10, 0]),
    ]
    .into_iter()
    .enumerate()
    {
        t.sounds[i] = sound(name, k);
    }
    // Two bars of four chords: bass, tune, and a beat.
    let chords = [45, 41, 48, 43];
    let tune = [
        [76, 0, 72, 0, 69, 0, 72, 76, 77, 0, 76, 0, 72, 0, 69, 0, 79, 0, 76, 0, 72, 0, 76, 79, 74, 0, 71, 0, 67, 0, 71, 0],
        [81, 0, 0, 76, 0, 0, 72, 0, 77, 0, 0, 72, 0, 0, 69, 0, 76, 0, 79, 0, 84, 0, 79, 0, 83, 0, 79, 0, 74, 0, 0, 0],
    ];
    for (p, tune) in tune.iter().enumerate() {
        for (i, row) in t.patterns[p].iter_mut().enumerate() {
            if i % 4 == 0 || i % 8 == 6 {
                row[0] = [chords[i / 8] - 12 + if i % 8 == 6 { 12 } else { 0 }, 8];
            }
            if tune[i] != 0 {
                row[1] = [tune[i], 9];
            }
            row[2] = match i % 8 {
                0 => [50, 12],
                4 => [84, 11],
                _ if i % 2 == 0 => [108, 10],
                _ => [0; 2],
            };
        }
    }
    t.song = [0; SONG];
    t.song[..4].copy_from_slice(&[0, 0, 1, 0]);
    (t.song_len, t.tempo) = (3, 112);
    t
}
