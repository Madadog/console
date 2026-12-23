//! The log: two pages, pencil and ink. Also the title, which is its cover,
//! and the report, which is on the same desk.

pub mod icon;
mod papers;

pub use papers::*;

use crate::art::*;
use crate::script::{ENTRIES, LAST_LINE, LAST_WRITTEN};
use crate::words::*;
use lumen_sdk::math::{cos, sin};
use lumen_sdk::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hand {
    /// Reading: nothing is chosen.
    Reading,
    /// Choosing a blank (0 and 1 matter, 2 the manner).
    Blank(usize),
    /// Choosing a word for a blank. `word` counts through the owned words of
    /// that sort, in the order of `Matter::ALL` or `Manner::ALL`.
    Word { blank: usize, word: usize },
}

pub struct LogLook<'a> {
    /// 1-6 the dreams; 7 the last entry.
    pub entry: usize,
    /// Entries that have been dreamt, by bit; for the page tabs.
    pub known: u8,
    /// `None` is a blank with nothing in it yet.
    pub words: [Option<Word>; 3],
    /// What has been rubbed out of each blank, oldest first. It still shows.
    pub rubbed: [&'a [Word]; 3],
    /// The third blank is in ink and won't change.
    pub inked: bool,
    pub owned: u16,
    pub hand: Hand,
    /// A word being written: which blank, and 0 to 1 (rubbing out, then writing).
    pub writing: Option<(usize, f32)>,
    /// Lines on the right-hand page, and how much of the last has been inked, 0-1.
    pub facts: &'a [&'a str],
    pub inking: f32,
    /// In pencil in the margin: what a bad waking left, or a hint.
    pub margin: &'a str,
    pub hint: &'a str,
    /// What the pen says when it won't.
    pub refusal: &'a str,
    /// Reading it over before bed, 0 to 1.
    pub read_over: f32,
    /// The book opening, 0 to 1. At 1 it fills the screen.
    pub open: f32,
    /// Written at a lamp, in the dream: draw it over what is there.
    pub lucid: bool,
    /// The last entry: refused so many times that the page is rubbed through.
    pub hole: f32,
    /// How much of `script::LAST_WRITTEN` is on the right page, 0-1.
    pub probably: f32,
}

/// The two pages, and where writing starts on each.
const TOP: i32 = 5;
const HIGH: i32 = 170;
const MID: i32 = 160;
const PAGE: i32 = 150;
const LX: i32 = 22;
const RX: i32 = 170;
/// Between the ruled lines; writing sits on them.
const ROW: i32 = 12;
const FIRST: i32 = 21;
const COLS: usize = 16;
/// A blank is as wide as the longest word, so that nothing moves.
const BLANK: i32 = 60;

/// By day the page is paper and the pencil is grey. At a lamp, in the dream,
/// it is the dream's own dark, and the pencil is what light there is.
struct Tone {
    paper: u32,
    rule: u32,
    pencil: u32,
    ink: u32,
    faint: i32,
}

fn tone(look: &LogLook) -> Tone {
    if look.lucid {
        Tone { paper: al(hex(0x12101c), 232), rule: al(hex(0x6a7ab0), 46), pencil: hex(0xe4dfec), ink: hex(0xaebcf0), faint: 120 }
    } else {
        Tone { paper: PAPER, rule: al(hex(0x7a94c4), 92), pencil: hex(0x5a5560), ink: INK, faint: 105 }
    }
}

pub fn draw(look: &LogLook, t: u32) {
    camera(0, 0);
    let k = ease(look.open);
    if k <= 0.0 {
        return;
    }
    let tone = tone(look);
    rectfill(0, 0, W, H, al(hex(0x05040a), (k * if look.lucid { 90.0 } else { 190.0 }) as i32));
    if k < 1.0 {
        // It comes up off the desk, and opens on the way.
        let y = ((1.0 - k) * 150.0) as i32;
        let swing = (k * 2.0 - 1.0).clamp(-1.0, 1.0);
        let wide = (PAGE as f32 * swing.abs()) as i32;
        page(MID, TOP + y, PAGE, &tone);
        if swing < 0.0 {
            rectfill(MID, TOP + y, wide.max(2), HIGH, hex(0x2c3a5e));
        } else {
            page(MID - wide, TOP + y, wide, &tone);
        }
        return;
    }
    book(look, &tone);
    left_page(look, &tone, t);
    right_page(look, &tone);
    if let Hand::Word { blank, word } = look.hand {
        tray(look, blank, word, &tone, t);
    }
    if !look.refusal.is_empty() {
        refusal(look.refusal);
    }
}

fn page(x: i32, y: i32, w: i32, tone: &Tone) {
    if w <= 0 {
        return;
    }
    rectfill(x, y, w, HIGH, tone.paper);
    for i in 0..(HIGH - FIRST) / ROW + 1 {
        let ly = y + FIRST - TOP + 9 + i * ROW;
        if ly < y + HIGH {
            line(x, ly, x + w - 1, ly, tone.rule);
        }
    }
}

fn book(look: &LogLook, tone: &Tone) {
    if !look.lucid {
        // The boards, and the edges of the pages under these ones.
        rectfill(MID - PAGE - 5, TOP - 2, PAGE * 2 + 10, HIGH + 5, hex(0x2c3a5e));
        rect(MID - PAGE - 5, TOP - 2, PAGE * 2 + 10, HIGH + 5, hex(0x1a2440));
        for i in 0..3 {
            line(MID - PAGE - 3 + i, TOP + 1, MID - PAGE - 3 + i, TOP + HIGH, shade(PAPER_SHADE, 92 + i * 4));
            line(MID + PAGE + 2 - i, TOP + 1, MID + PAGE + 2 - i, TOP + HIGH, shade(PAPER_SHADE, 92 + i * 4));
        }
    }
    page(MID - PAGE, TOP, PAGE, tone);
    page(MID, TOP, PAGE, tone);
    // A red line for a margin, that nobody has kept to.
    let red = al(hex(0xd87a78), if look.lucid { 70 } else { 130 });
    line(LX - 5, TOP, LX - 5, TOP + HIGH - 1, red);
    line(RX - 4, TOP, RX - 4, TOP + HIGH - 1, red);
    // It doesn't lie quite flat.
    for i in 0..9 {
        let a = 40 - i * 4;
        line(MID - 1 - i, TOP, MID - 1 - i, TOP + HIGH - 1, al(hex(0x2a2030), a));
        line(MID + i, TOP, MID + i, TOP + HIGH - 1, al(hex(0x2a2030), a * 3 / 4));
    }
    // Tabs, for the ones that have been dreamt.
    for n in 1..7 {
        if look.known >> n & 1 != 0 {
            let on = n == look.entry;
            let (x, y) = (MID + PAGE + 2, TOP + 6 + (n as i32 - 1) * 26);
            let w = if on { 8 } else { 5 };
            rectfill(x, y, w, 20, shade(ACCENT[n], if on { 100 } else { 70 }));
            rect(x, y, w, 20, al(hex(0x1a1420), 120));
        }
    }
}

fn left_page(look: &LogLook, tone: &Tone, t: u32) {
    font(FONT_8X8, 1);
    let lines: &[&str] = match look.entry {
        n @ 1..=6 => ENTRIES[n],
        7 => &[LAST_LINE],
        _ => return,
    };
    let reading = look.read_over > 0.0;
    let total: usize = lines.iter().map(|l| l.split(' ').count()).sum();
    let mut said = 0;
    let mut blank = 0;
    let (mut x, mut y) = (LX, FIRST);
    for (i, l) in lines.iter().enumerate() {
        for w in l.split(' ') {
            let is_blank = w.starts_with('_');
            let wide = if is_blank { BLANK } else { text_width(w) };
            if x > LX && x + wide > MID - 6 {
                (x, y) = (LX, y + ROW);
            }
            // Reading it over, the words come up one at a time.
            let on = !reading || (said as f32) < look.read_over * total as f32;
            let c = al(tone.pencil, if on { 255 } else { tone.faint / 2 });
            if reading && on {
                rectfill(x - 2, y - 2, wide + 5, ROW - 1, al(JUMPER, 62));
            }
            if is_blank {
                write_blank(look, blank, x, y, on, tone, t);
                blank += 1;
                text(&w[1..], x + BLANK + 1, y, c);
            } else {
                // Not quite on the line, since it was four in the morning.
                let up = (hash(said as i32, look.entry as i32) % 3 == 0) as i32;
                text(w, x, y - up, c);
            }
            x += wide + 7;
            said += 1;
        }
        (x, y) = (LX, y + ROW + if i == 0 && lines.len() > 1 { 5 } else { 1 });
    }
    // Under it, small, in the margin: what a bad waking left.
    font(FONT_MICRO, 1);
    if !look.margin.is_empty() {
        let rows = wrap(look.margin, 31);
        let y = TOP + HIGH - 4 - rows.len() as i32 * 8;
        for (i, r) in rows.iter().enumerate() {
            text(r, LX - 1, y + i as i32 * 8, al(tone.pencil, 215));
        }
        scrawl(LX - 9, y, LX - 9, TOP + HIGH - 6, al(tone.pencil, 150), 4);
    }
    font(FONT_8X8, 1);
}

/// A blank: the word in it, and every word that was, since you can't rub
/// anything out altogether.
fn write_blank(look: &LogLook, n: usize, x: i32, y: i32, on: bool, tone: &Tone, t: u32) {
    let writing = look.writing.filter(|w| w.0 == n).map(|w| w.1);
    let ink = n == 2 && look.inked;
    let last = look.rubbed[n].len();
    if last > 0 {
        // Where the rubber has been.
        let worn = (24 + last as i32 * 9).min(80);
        for i in 0..5 {
            let j = (hash(i, n as i32 + 5) % 5) as i32;
            rectfill(x - 2 + j, y - 2 + i * 2, BLANK + 2 - j, 2, al(if look.lucid { hex(0x2c2838) } else { hex(0xf8f2e4) }, worn + 60));
        }
    }
    for (i, w) in look.rubbed[n].iter().enumerate() {
        let old = (last - i) as i32;
        let newest = i + 1 == last;
        let mut a = (66 - old * 9).max(20);
        if let (true, Some(k)) = (newest, writing) {
            a = 66 + ((1.0 - (k * 2.5).min(1.0)) * 180.0) as i32;
        }
        let (dx, dy) = ((hash(i as i32, 7) % 6) as i32 - 2, (hash(i as i32, 8) % 5) as i32 - 2);
        text(w.name(), x + 2 + if newest { 0 } else { dx }, y + if newest { 0 } else { dy }, al(tone.pencil, a));
    }
    if look.hole > 0.0 && look.entry == 7 {
        hole(x + BLANK / 2, y + 4, look.hole);
    }
    if let Some(w) = look.words[n].filter(|_| look.hole < 1.0) {
        let name = w.name();
        let shown = writing.map_or(name.len(), |k| (((k - 0.42) / 0.5).clamp(0.0, 1.0) * name.len() as f32 + 0.5) as usize);
        let s = &name[..shown.min(name.len())];
        let dark = if look.lucid { hex(0xffffff) } else { hex(0x1c1820) };
        let c = al(if ink { tone.ink } else { mix(tone.pencil, dark, 0.45) }, if on { 255 } else { 90 });
        // Gone over twice: it's the word that matters.
        text(s, x + 2, y, c);
        text(s, x + 3, y, al(c, (c & 255) as i32 / 2));
        match writing {
            Some(k) if k < 0.42 => {
                // The rubber, going back and forth, and what comes off it.
                let rx = x + 6 + ((sin(k * 60.0) * 0.5 + 0.5) * (BLANK - 14) as f32) as i32;
                polyfill(&[[rx, y + 2], [rx + 9, y - 4], [rx + 13, y + 1], [rx + 4, y + 8]], hex(0xd87a78));
                for i in 0..8 {
                    pset(x + (hash(i, 2) % 58) as i32, y + 9 + (hash(i, 3) % 4) as i32, al(hex(0xa07a80), 200));
                }
            }
            Some(_) => pencil(x + 3 + text_width(s), y + 5, t),
            None => {}
        }
    }
    // Under it: a line to write on. A box round it, if it is the one you're at.
    let here = match look.hand {
        Hand::Reading => false,
        Hand::Blank(b) => b == n,
        Hand::Word { blank, .. } => blank == n || look.entry == 7,
    };
    if ink {
        line(x, y + 9, x + BLANK, y + 9, tone.ink);
    } else {
        for i in 0..BLANK / 4 {
            line(x + i * 4, y + 9, x + i * 4 + 2, y + 9, al(tone.pencil, 190));
        }
    }
    if here && writing.is_none() {
        let c = if look.lucid { JUMPER } else { hex(0xc07a18) };
        scrawl_box(x - 2, y - 3, BLANK + 4, 14, al(c, 235), (t / 14) as i32);
        if matches!(look.hand, Hand::Blank(_)) {
            pencil(x - 3, y + 5, t);
        }
    }
}

/// Rubbed right through. What is behind the page is dark.
fn hole(x: i32, y: i32, k: f32) {
    for i in 0..26 {
        let a = i as f32 * 0.24;
        let r = 12.0 + chance(i, 5) * 16.0 * k;
        line(x, y, x + (cos(a) * r * 2.0) as i32, y + (sin(a) * r * 0.5) as i32, al(hex(0x8a8490), (k * 70.0) as i32));
    }
    if k < 0.5 {
        return;
    }
    let k = (k - 0.5) * 2.0;
    let mut edge = [[0i32; 2]; 18];
    for (i, p) in edge.iter_mut().enumerate() {
        let a = i as f32 / 18.0 * core::f32::consts::TAU;
        let r = 0.75 + chance(i as i32, 15) * 0.5;
        *p = [x + (cos(a) * 27.0 * r * k) as i32, y + (sin(a) * 9.0 * r * k) as i32];
    }
    polyfill(&edge, hex(0x0a0810));
    poly(&edge, hex(0xfcf6e8));
}

/// In ink: what happened. There isn't much on it, at first.
fn right_page(look: &LogLook, tone: &Tone) {
    font(FONT_8X8, 1);
    let mut y = FIRST;
    for (i, fact) in look.facts.iter().enumerate() {
        let k = if i + 1 == look.facts.len() { look.inking } else { 1.0 };
        inked(fact, k, y, tone.ink);
        y += wrap(fact, COLS).len() as i32 * ROW + 4;
    }
    if look.probably > 0.0 {
        inked(LAST_WRITTEN, look.probably, FIRST + ROW * 3, INK);
    }
    // Out of the way while there is a word to pick.
    if !look.hint.is_empty() && !matches!(look.hand, Hand::Word { .. }) {
        // On a slip, stuck in. Your own writing, from some better hour.
        font(FONT_MICRO, 1);
        let rows = wrap(look.hint, 28);
        let h = rows.len() as i32 * 8 + 11;
        let (x, y) = (RX + 4, FIRST + 3);
        let slip = [[x, y + 2], [x + 126, y], [x + 128, y + h], [x + 1, y + h + 2]];
        polyfill(&slip, hex(0xf4dc88));
        poly(&slip, al(hex(0x8a7430), 150));
        rectfill(x + 50, y - 3, 26, 7, al(hex(0xfaf6e4), 170));
        for (i, r) in rows.iter().enumerate() {
            text(r, x + 7, y + 8 + i as i32 * 8, hex(0x5a5038));
        }
        font(FONT_8X8, 1);
    }
}

/// A line on the right-hand page, with `k` of it written.
fn inked(s: &str, k: f32, y: i32, c: u32) {
    let mut left = (k * s.len() as f32 + 0.5) as usize;
    for (i, r) in wrap(s, COLS).iter().enumerate() {
        text(&r[..left.min(r.len())], RX, y + i as i32 * ROW, c);
        left = left.saturating_sub(r.len() + 1);
    }
}

/// The words you have, on a sheet laid over the other page, each with a small
/// drawing of what it does.
fn tray(look: &LogLook, blank: usize, word: usize, tone: &Tone, t: u32) {
    let has = |w: Word| look.owned & w.bit() != 0;
    let grounds: Vec<Word> = Matter::ALL.into_iter().map(Word::Matter).filter(|&w| has(w)).collect();
    let manners: Vec<Word> = Manner::ALL.into_iter().map(Word::Manner).filter(|&w| has(w)).collect();
    // The last entry takes any word at all, so there it is both.
    let both = look.entry == 7;
    let lists: Vec<&[Word]> = if both {
        vec![&grounds, &manners]
    } else if blank == 2 {
        vec![&manners]
    } else {
        vec![&grounds]
    };
    let rows = lists.iter().map(|l| l.len()).max().unwrap_or(0) as i32;
    let (gap, wide) = if both { (13, 134) } else { (18, 100) };
    let h = rows * gap + 12;
    let (x, y) = (if both { RX - 1 } else { RX + 16 }, if both { TOP + 6 } else { TOP + ((HIGH - h) / 2).max(4) });
    let sheet = if look.lucid { hex(0x1e1a2c) } else { hex(0xf8f2e2) };
    rectfill(x + 3, y + 3, wide, h, al(hex(0x05040a), 70));
    rectfill(x, y, wide, h, sheet);
    scrawl_box(x, y, wide, h, al(tone.pencil, 170), 3);
    let dark = if look.lucid { hex(0xffffff) } else { hex(0x1c1820) };
    for (c, list) in lists.iter().enumerate() {
        for (i, w) in list.iter().enumerate() {
            let (px, py) = (x + 9 + c as i32 * 66, y + 8 + i as i32 * gap);
            let on = i == word && (!both || (blank == 2) == (c == 1));
            let ink = if on { mix(tone.pencil, dark, 0.5) } else { al(tone.pencil, 170) };
            if on {
                rectfill(px - 5, py - 3, if both { 62 } else { 92 }, gap - 1, al(JUMPER, 90));
            }
            if both {
                font(FONT_MICRO, 1);
                text(w.name(), px, py + 1, ink);
                font(FONT_8X8, 1);
            } else {
                icon::draw(*w, px, py, ink, t, on);
                text(w.name(), px + 20, py + 2, ink);
            }
            if on {
                pencil(px - 6, py + if both { 4 } else { 7 }, t);
            }
        }
    }
}

/// What the pen says, when it won't.
fn refusal(s: &str) {
    font(FONT_8X8, 1);
    let rows = wrap(s, 30);
    let wide = rows.iter().map(|r| text_width(r)).max().unwrap_or(0) + 20;
    let h = rows.len() as i32 * 11 + 11;
    let (x, y) = ((W - wide) / 2, 136);
    rectfill(x + 2, y + 3, wide, h, al(hex(0x05040a), 90));
    rectfill(x, y, wide, h, INK);
    scrawl_box(x + 2, y + 2, wide - 4, h - 4, al(PAPER, 90), 6);
    for (i, r) in rows.iter().enumerate() {
        text_centered(r, W / 2, y + 7 + i as i32 * 11, PAPER);
    }
}
