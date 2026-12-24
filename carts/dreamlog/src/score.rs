//! What is played, without the playing: the chord, the tune, a figure for
//! each of the people, and how a heart and a breath go. No console calls.
//!
//! Everything is made of the five notes of the chord. C is the one that
//! explains the other four, so nothing here rests on a low C until the last
//! dream is done.

use crate::script::Who;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Where {
    #[default]
    Title,
    /// The flat, by the light: 0 evening, 1 4:04, 2 day, 3 the false morning,
    /// 4 June.
    Flat(u8),
    /// Nights going by on black.
    Black,
    /// 0 the stairwell, 1-6 the dreams.
    Dream(usize),
    /// After the crash: near silence.
    Curve,
    Street,
    Credits,
    /// Under the dreams: 0 the lower ground, 1 the exchange, 2 the form.
    Under(usize),
    /// A room with the doors shut.
    Hearing,
}

/// What goes on until it is told not to.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Loop {
    #[default]
    Nothing,
    Rain,
    Room,
    /// The street, through a shut window.
    Day,
    June,
    Stairs,
    Plot,
    Wires,
    Stacks,
    Pool,
    Works,
    Hill,
    Radio,
    Tram,
    Water,
    Embers,
    Wind,
}

impl Loop {
    /// How loud it is with its channel all the way up, in LUFS: measured, for
    /// the ones that places have.
    pub fn full(self) -> f32 {
        match self {
            Loop::Rain => -29.2,
            Loop::Room => -25.3,
            Loop::Day => -24.0,
            Loop::June => -17.3,
            Loop::Stairs => -24.0,
            Loop::Plot => -21.4,
            Loop::Wires => -19.0,
            Loop::Stacks => -24.8,
            Loop::Pool => -27.8,
            Loop::Works => -25.0,
            Loop::Hill => -22.4,
            _ => 0.0,
        }
    }
}

/// What a place sounds like with nobody in it, and how loud that is, in LUFS.
/// The flat has to be nearly as loud as the dreams. If it isn't, the player
/// turns it up there, and then falls asleep.
pub fn place(at: Where, told: usize, staying: bool, evening: f32) -> (Loop, f32) {
    match at {
        Where::Title => (Loop::Rain, -32.0),
        Where::Flat(0) => (Loop::Rain, -31.0),
        Where::Flat(1) => (Loop::Room, -32.5),
        Where::Flat(2) => (Loop::Day, -31.0),
        // A lovely morning, and hardly any street.
        Where::Flat(3) => (Loop::June, -42.0),
        Where::Black => (Loop::Nothing, 0.0),
        Where::Flat(_) => (Loop::June, -32.0),
        Where::Dream(0) => (Loop::Stairs, -33.0),
        Where::Dream(1) => (Loop::Plot, -31.0),
        Where::Dream(2) => (Loop::Wires, -31.0),
        Where::Dream(3) => (Loop::Stacks, -33.5),
        Where::Dream(4) => (Loop::Pool, -32.5),
        Where::Dream(5) => (Loop::Works, -31.5),
        Where::Dream(_) => (Loop::Hill, -31.0),
        // Snow turning to rain, once the lights are on.
        Where::Curve if told > 0 => (Loop::Rain, if staying { -47.0 } else { -43.0 }),
        Where::Curve => (Loop::Nothing, 0.0),
        Where::Street => (Loop::June, -31.5 - 3.0 * evening),
        Where::Credits => (Loop::June, -37.0),
        Where::Under(0) => (Loop::Stairs, -34.0),
        Where::Under(1) => (Loop::Wires, -34.0),
        Where::Under(_) => (Loop::Stacks, -34.0),
        // The hiss is the recording's: the room itself is only quiet.
        Where::Hearing => (Loop::Room, if staying { -36.0 } else { -46.0 }),
    }
}

/// How somebody talks: how high, how round (a filter), whether it's down a
/// telephone, and how loud that comes out with the channel all the way up.
pub struct Voice {
    pub hz: f32,
    pub cut: f32,
    pub phone: bool,
    pub full: f32,
}

/// Everybody is as loud as everybody else.
pub const SPEECH: f32 = -26.5;

pub fn voice(who: Who) -> Option<Voice> {
    let v = |hz, cut, full| Some(Voice { hz, cut, phone: false, full });
    match who {
        Who::None | Who::Paper => None,
        Who::Ellis => v(165.0, 900.0, -18.4),
        Who::Fran => Some(Voice { hz: 232.0, cut: 700.0, phone: true, full: -25.7 }),
        Who::Joan => Some(Voice { hz: 208.0, cut: 640.0, phone: true, full: -25.9 }),
        Who::Adeyemi => v(196.0, 620.0, -19.0),
        Who::Jo => v(247.0, 1500.0, -18.2),
        Who::Callum => v(330.0, 1900.0, -18.3),
        Who::Kofi => v(104.0, 700.0, -18.9),
        Who::Priya => v(262.0, 1200.0, -18.5),
        Who::Ida => v(220.0, 2300.0, -18.1),
        Who::Coroner => v(185.0, 1000.0, -18.5),
    }
}

/// How far up the piano's channels are: for the page being read over, for a
/// note just found, left on in the corner, and at the end.
pub const READING: f32 = 0.95;
pub const FOUND: f32 = 0.85;
pub const IDLE: f32 = 0.45;
pub const ENDING: f32 = 0.62;

pub fn amp(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

/// A key on the piano (60 is middle C; 0 is a rest), how many frames until
/// the next, and how hard, 0 to 100.
pub type Note = (u8, u16, u8);

/// E, G, A, D, C, and last a low C under all of them.
pub const CHORD: [u8; 6] = [64, 67, 69, 74, 72, 48];

/// The chord as the radio plays it with `n` notes found: rolled, slowly, in
/// the order they came, so that each time it stops one note further on.
///
/// E and G at the bottom are a minor third, and four notes are sad: E minor
/// with somebody missing. The fifth is C, in the gap between A and D, and the
/// same E and G turn out to have been the top of C major; but with E still
/// under it, it hangs, like the music in a lift. The sixth puts C underneath.
pub fn roll(n: usize, first: bool) -> &'static [Note] {
    const FOUND: [Note; 5] = [(64, 40, 80), (67, 40, 66), (69, 40, 62), (74, 44, 70), (72, 44, 74)];
    /// The low one arrives late, and then nothing is added to it.
    const LAST: [Note; 6] = [(64, 40, 70), (67, 40, 60), (69, 40, 56), (74, 44, 62), (72, 58, 66), (48, 60, 100)];
    /// Afterwards it is simply there, and the others are on top of it.
    const REST: [Note; 6] = [(48, 46, 76), (64, 34, 62), (67, 34, 56), (69, 34, 54), (72, 38, 60), (74, 40, 58)];
    match n {
        0..=5 => &FOUND[..n],
        _ if first => &LAST,
        _ => &REST,
    }
}

/// What Ida was singing, or Ellis was. Four lines. In a dream it is never
/// got further than the second, which stops on D.
pub const TUNE: [Note; 21] = [
    (55, 34, 62), (57, 34, 68), (60, 78, 80), (62, 40, 82), (60, 36, 74), (57, 96, 70),
    (55, 34, 62), (57, 36, 66), (55, 36, 64), (52, 60, 62), (50, 120, 60),
    (52, 36, 62), (55, 36, 70), (57, 80, 78), (55, 38, 72), (52, 38, 66), (50, 96, 62),
    (52, 40, 62), (55, 44, 64), (50, 56, 58), (48, 170, 66),
];
/// Where it breaks off, for somebody falling asleep, and in the library.
pub const TUNE_DROPS: usize = 5;
pub const TUNE_STOPS: usize = 11;

/// The figure of whoever is in dream `n`. It is the same one while they hunt:
/// only what plays it changes.
pub fn figure(n: usize, seen: bool) -> &'static [Note] {
    match n {
        // Kofi: in with the spade, lift; in with the spade, and tamp it down.
        1 => &[(45, 30, 80), (52, 34, 64), (45, 30, 74), (52, 26, 60), (50, 64, 66)],
        // Jo: running for it, and then running for it again.
        2 => &[(64, 10, 58), (67, 10, 64), (69, 10, 70), (74, 30, 78), (64, 10, 60), (67, 10, 66), (69, 10, 72), (74, 60, 84)],
        // Ida: a tune.
        3 => &TUNE[..TUNE_STOPS],
        // Priya: four, and me.
        4 => &[(67, 26, 66), (67, 26, 64), (67, 26, 66), (67, 26, 64), (69, 74, 78)],
        // Ellis: the second line of the tune, backwards, like a man in a mirror.
        5 => &[(50, 38, 66), (52, 38, 62), (55, 38, 66), (57, 38, 62), (55, 76, 64)],
        // Callum: down the stairs, and jump the last three.
        6 if seen => &[(76, 9, 66), (74, 9, 62), (69, 32, 74), (76, 9, 66), (74, 9, 62), (67, 48, 78)],
        // Sleep: the same tune again, and it doesn't get to the end of a line.
        6 => &TUNE[..TUNE_DROPS],
        _ => &[],
    }
}

/// How long a list of notes takes, in frames.
#[cfg(test)]
pub fn frames(v: &[Note]) -> u32 {
    v.iter().map(|n| n.1 as u32).sum()
}

/// How a body is doing: frames from one beat (or one breath) to the next, and
/// how loud. `None` when there's no reason to notice it.
pub fn heart(breath: f32, danger: f32) -> Option<(u32, f32)> {
    let hard = (1.0 - breath).max(danger * 0.85).clamp(0.0, 1.0);
    (hard > 0.12).then(|| ((64.0 - 34.0 * hard) as u32, 0.25 + 0.75 * hard))
}
/// In or out: each is one.
pub fn breathing(breath: f32, always: f32) -> Option<(u32, f32)> {
    let hard = (1.0 - breath).clamp(0.0, 1.0).max(always);
    (hard > 0.18).then(|| ((100.0 - 66.0 * hard) as u32, hard))
}

/// How clearly the radio has the name of dream `slot + 1`, 0 or 1.
pub fn clear(done: u8, slot: usize) -> bool {
    done & 1 << (slot + 1) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How well each of the twelve notes would do as the root of these, going
    /// by which of its overtones they are (after Parncutt).
    fn roots(notes: &[u8]) -> Vec<(u32, u8)> {
        let low = *notes.iter().min().unwrap() % 12;
        let mut v: Vec<(u32, u8)> = (0..12u8)
            .map(|r| {
                let has = |above: u8| notes.iter().any(|n| n % 12 == (r + above) % 12);
                let fits = [(0, 10), (7, 5), (4, 3), (10, 2), (2, 1)].iter().filter(|f| has(f.0)).map(|f| f.1).sum::<u32>();
                (fits + if r == low { 4 } else { 0 }, r)
            })
            .collect();
        v.sort_by(|a, b| b.cmp(a));
        v
    }

    #[test]
    fn four_notes_have_no_home_and_the_fifth_is_it() {
        const C: u8 = 0;
        const G: u8 = 7;
        for n in 2..=4 {
            let v = roots(&CHORD[..n]);
            assert!(v.iter().position(|r| r.1 == C).unwrap() > 0, "{n} notes sound like C already");
        }
        // Four: two or more places it could be, and none much better.
        let four = roots(&CHORD[..4]);
        assert!(four[0].0 - four[2].0 <= 2, "{four:?}");
        // Minor third at the bottom, and no major third on it: sad.
        let above = |r: u8| CHORD[..4].iter().map(|n| (n - r) % 12).collect::<Vec<_>>();
        assert!(above(64).contains(&3) && !above(64).contains(&4));
        // Hum the missing one and it is the major third of something...
        assert!((CHORD[4] % 12) == C && (64 - 60) % 12 == 4 && CHORD[1] % 12 == G);
        // ...and as good a home as any, though E is still at the bottom.
        let five = roots(&CHORD[..5]);
        assert!(five[0].1 == C && five[0].0 - five[1].0 <= 3, "{five:?}");
        // Six: nothing else comes close.
        let six = roots(&CHORD);
        assert!(six[0].1 == C && six[0].0 - six[1].0 >= 5, "{six:?}");
    }

    #[test]
    fn each_roll_goes_one_note_further() {
        for n in 1..=6 {
            let r = roll(n, true);
            assert_eq!(r.iter().map(|x| x.0).collect::<Vec<_>>(), CHORD[..n]);
            let mut again: Vec<u8> = roll(n, false).iter().map(|x| x.0).collect();
            assert_eq!(again[0], if n == 6 { 48 } else { 64 });
            again.sort();
            let mut all = CHORD[..n].to_vec();
            all.sort();
            assert_eq!(again, all);
        }
        assert!(roll(0, true).is_empty());
    }

    #[test]
    fn everything_is_made_of_the_chord() {
        let has = |n: &Note| n.0 == 0 || CHORD.iter().any(|c| c % 12 == n.0 % 12);
        assert!(TUNE.iter().all(has));
        for n in 1..7 {
            for seen in [false, true] {
                let f = figure(n, seen);
                assert!(!f.is_empty() && f.iter().all(has));
                // Nobody gives away the ending.
                assert!(f.last().unwrap().0 % 12 != 0 || (n == 6 && !seen), "dream {n} comes to rest on C");
                assert!(f.iter().all(|x| x.0 != 48 && x.0 != 36), "dream {n} has the low C");
            }
        }
        // The last line does, and only it.
        assert_eq!(TUNE[20].0, 48);
        assert!(TUNE[..20].iter().all(|n| n.0 != 48));
        assert_eq!(TUNE[TUNE_STOPS - 1].0 % 12, 2);
    }

    #[test]
    fn a_body_goes_faster_as_the_breath_goes() {
        assert_eq!(heart(1.0, 0.0), None);
        assert_eq!(breathing(1.0, 0.0), None);
        let mut last = (u32::MAX, 0.0);
        for i in (0..8).rev() {
            let now = heart(i as f32 / 10.0, 0.0).unwrap();
            assert!(now.0 <= last.0 && now.1 >= last.1);
            last = now;
        }
        // 60 to 125 a minute: a fright, not a machine.
        assert!(heart(0.0, 1.0).unwrap().0 >= 29);
        assert!(breathing(1.0, 0.25).is_some());
    }

    #[test]
    fn a_figure_is_short_enough_to_be_known_by() {
        for n in [1, 2, 4, 5, 6] {
            assert!(frames(figure(n, true)) < 260);
        }
        assert!(frames(&TUNE) > 1000);
    }

    const PLACES: [Where; 18] = [
        Where::Title, Where::Flat(0), Where::Flat(1), Where::Flat(2), Where::Flat(4), Where::Dream(0), Where::Dream(1),
        Where::Dream(2), Where::Dream(3), Where::Dream(4), Where::Dream(5), Where::Dream(6), Where::Street, Where::Credits,
        Where::Under(0), Where::Under(1), Where::Under(2), Where::Hearing,
    ];
    /// The piano with its channel all the way up, and the low C: measured.
    const PIANO: f32 = -23.6;
    const PIANO_LOW: f32 = -21.6;

    #[test]
    fn nobody_has_to_reach_for_the_volume_on_falling_asleep() {
        let loud = |at| place(at, 0, false, 0.0).1;
        for d in 1..7 {
            for at in PLACES.into_iter().filter(|a| matches!(a, Where::Title | Where::Flat(_))) {
                assert!(loud(Where::Dream(d)) - loud(at) <= 4.0, "{at:?} is too quiet for dream {d}");
            }
        }
    }

    #[test]
    fn every_channel_can_be_turned_up_that_far() {
        for at in PLACES {
            let (l, lufs) = place(at, 0, false, 0.0);
            assert!(l.full() < 0.0, "{l:?} was never measured");
            assert!(amp(lufs - l.full()) <= 1.0, "{at:?}");
        }
        for who in [Who::Ellis, Who::Fran, Who::Adeyemi, Who::Joan, Who::Jo, Who::Callum, Who::Kofi, Who::Priya, Who::Ida, Who::Coroner] {
            assert!(amp(SPEECH - voice(who).unwrap().full) <= 1.0, "{who:?}");
        }
    }

    #[test]
    fn talk_is_over_the_room_and_not_far_over() {
        for at in [Where::Flat(0), Where::Flat(1), Where::Flat(2), Where::Flat(4), Where::Street] {
            let over = SPEECH - place(at, 0, false, 0.0).1;
            assert!((4.0..9.0).contains(&over), "{at:?}: {over}");
        }
    }

    #[test]
    fn the_piano_doesn_t_come_out_of_nothing() {
        let least = |at| place(at, 0, false, 1.0).1 - 2.0;
        let over = |at, up: f32, notes: &[Note]| {
            for &(midi, _, hard) in notes {
                let full = if midi < 56 { PIANO_LOW } else { PIANO };
                let rise = full + 20.0 * (up * hard as f32 / 100.0).log10() - least(at);
                assert!(rise < 14.0, "{at:?}, key {midi}: {rise}");
            }
        };
        for n in 1..=6 {
            for first in [false, true] {
                for at in [Where::Title, Where::Flat(0), Where::Flat(1), Where::Flat(2)] {
                    over(at, IDLE, roll(n, first));
                }
                over(Where::Flat(0), READING, roll(n, first));
                over(Where::Flat(0), FOUND, roll(n, first));
            }
        }
        over(Where::Street, IDLE + (READING - IDLE) * 0.45, roll(6, false));
        over(Where::Credits, ENDING, &TUNE);
        over(Where::Credits, ENDING, roll(6, false));
    }
}
