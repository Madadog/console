//! The codex: a page for each sort of thing, and everything you have found
//! so far on it.

use super::*;

/// The grid's corner, a cell's size, and how many go across.
const GRID: (i32, i32, i32, i32) = (16, 50, 35, 31);
const ACROSS: usize = 6;
/// The page's names along the top: the first one's left edge, and the step.
const TABS: (i32, i32, i32) = (16, 30, 44);

/// What the bosses are, in the order of `BOSSES`.
const BOSS_NOTES: [&str; NBOSSES] = [
    "Charges, and calls up its young. It ends the Fallows.",
    "Leaps on you, and lands in a ring of shots. It ends the Fallows.",
    "Lines up rays that turn. It ends the Kiln.",
    "Rains fire, and leaves a trail of it. It ends the Kiln.",
    "Does a bit of everything. It ends the Hollow.",
    "The bright one. Blinks and charges. It ends the Hollow, with its twin.",
    "The dark one. Spins curtains and rays. Left alone, it rages.",
    "Guards the Fallows, and breeds mites.",
    "Guards the Kiln. Charges, leaving fire.",
    "Guards the Hollow. Blinks, and fires rays.",
    "Guards the Silt. Dives after you, and breaks the floor open.",
    "Waits at the bottom, and answers every skill you carry with one of its own.",
];

/// What the codex says of a thing you have found: its name, its colour,
/// what it does, and a line underneath.
fn about(e: Entry) -> (&'static str, u32, String, String) {
    match e {
        Entry::Skill(k) => {
            (k.name(), skill_col(k), k.desc().into(), format!("{:.0} DAMAGE  EVERY {:.2}S", k.damage(), k.cooldown()))
        }
        Entry::Rune(r) => {
            let words: Vec<&str> = WORDS.iter().filter(|w| w.other(r).is_some()).map(|w| w.name()).collect();
            let foot = if words.is_empty() { String::new() } else { format!("IN {}", words.join(", ")) };
            (r.name(), rune_col(r), r.desc().into(), foot)
        }
        Entry::Word(w) => {
            let (a, b) = w.runes();
            (w.name(), GOLD, w.desc().into(), format!("{} + {}", a.name(), b.name()))
        }
        Entry::Relic(r) => (r.name(), RELIC_COL, r.desc().into(), "ONE OF A KIND".into()),
        Entry::Foe(k) => (k.name(), kind_col(k), k.desc().into(), String::new()),
        Entry::Boss(v) => (BOSSES[v as usize].name, boss_col(v), BOSS_NOTES[v as usize].into(), String::new()),
        Entry::Mark(m) => (m.name(), GOLD, m.desc().into(), "ON AN ELITE".into()),
        Entry::Oath(o) => (o.name(), room_col(RoomKind::Stranger), o.desc().into(), "SWORN TO THE STRANGER".into()),
    }
}

/// What it says of one you have not: for a word, half of it.
fn hint(e: Entry) -> String {
    match e {
        Entry::Word(w) => format!("{} and one other rune, on one skill.", w.runes().0.name()),
        Entry::Skill(_) | Entry::Rune(_) => "Not carried yet.".into(),
        Entry::Relic(_) => "Not taken yet.".into(),
        Entry::Oath(_) => "Not sworn yet.".into(),
        Entry::Foe(_) | Entry::Boss(_) | Entry::Mark(_) => "Not met yet.".into(),
    }
}

/// An entry's name, for a line in the corner.
pub(super) fn entry_name(e: Entry) -> &'static str {
    about(e).0
}

impl Game {
    pub(super) fn open_book(&mut self) {
        self.screen = Screen::Codex;
        self.entry = 0;
        self.t = 0.0;
        self.sfx.play(2, sfx::PICK);
    }

    pub(super) fn update_book(&mut self) {
        let n = PAGES[self.page].entries().len();
        let (page, entry) = (self.page, self.entry);
        let turn = |g: &mut Game, by: usize| {
            g.page = (g.page + by) % NPAGES;
            g.entry = 0;
        };
        if keyp(b'Q' as u32) {
            turn(self, NPAGES - 1);
        }
        if keyp(b'E' as u32) || keyp(keys::TAB) {
            turn(self, 1);
        }
        if btnp(RIGHT) || keyp(b'D' as u32) {
            // Past the last one is the next page.
            if entry + 1 < n {
                self.entry += 1;
            } else {
                turn(self, 1);
            }
        }
        if btnp(LEFT) || keyp(b'A' as u32) {
            if entry > 0 {
                self.entry -= 1;
            } else {
                turn(self, NPAGES - 1);
                self.entry = PAGES[self.page].entries().len() - 1;
            }
        }
        if (btnp(DOWN) || keyp(b'S' as u32)) && entry + ACROSS < n {
            self.entry += ACROSS;
        }
        if (btnp(UP) || keyp(b'W' as u32)) && entry >= ACROSS {
            self.entry -= ACROSS;
        }
        if self.mouse_active() {
            let (mx, my) = mouse();
            let click = mouse_pressed() & MOUSE_LEFT != 0;
            let (gx, gy, cw, ch) = GRID;
            if mx >= gx && mx < gx + cw * ACROSS as i32 && my >= gy {
                let i = ((my - gy) / ch) as usize * ACROSS + ((mx - gx) / cw) as usize;
                if i < PAGES[self.page].entries().len() {
                    self.entry = i;
                }
            }
            let (tx, ty, step) = TABS;
            if click && my >= ty - 3 && my < ty + 16 && mx >= tx && mx < tx + step * NPAGES as i32 {
                self.page = ((mx - tx) / step) as usize;
                self.entry = 0;
            }
        }
        if (page, entry) != (self.page, self.entry) {
            self.sfx.play(2, sfx::MOVE);
        }
        let back = keyp(keys::ESCAPE) || keyp(b'X' as u32) || keyp(b'Z' as u32) || keyp(keys::ENTER);
        if self.t > 0.3 && (back || mouse_pressed() & MOUSE_RIGHT != 0) {
            self.screen = Screen::Title;
            self.sfx.play(2, sfx::PICK);
        }
    }

    /// An entry's picture, `big` for the page's right side.
    fn draw_entry(&self, e: Entry, cx: i32, cy: i32, big: bool) {
        let col = about(e).1;
        match e {
            Entry::Skill(k) => icon_skill(k, cx, cy, if big { 2.0 } else { 1.0 }, col),
            Entry::Rune(r) => icon_rune(r, cx, cy, if big { 12 } else { 8 }),
            Entry::Word(w) => icon_word(w, cx, cy, if big { 12 } else { 8 }),
            Entry::Relic(r) => icon_relic(r, cx, cy, if big { 13 } else { 9 }, col),
            Entry::Mark(m) => icon_badge(m.name(), cx, cy, if big { 12 } else { 9 }, col),
            Entry::Oath(o) => icon_oath(o, cx, cy, if big { 12 } else { 9 }),
            Entry::Foe(_) | Entry::Boss(_) => {
                let i = match e {
                    Entry::Foe(k) => KINDS.iter().position(|&x| x == k).unwrap_or(0),
                    Entry::Boss(v) => NKINDS + v as usize,
                    _ => 0,
                };
                let Some(mut f) = self.specimens.get(i).copied() else { return };
                f.pos = v2(cx as f32, cy as f32);
                let look = V2::from_angle(self.t * 0.7 + i as f32) * 60.0;
                (f.facing, f.aim) = (look.norm(), look.norm());
                Self::draw_enemy(&f, self.t, f.pos + look, &[0x5FE3_FFFF, 0xFFD7_5AFF, 0xC58A_FFFF, 0xFF6A_3AFF]);
            }
        }
    }

    pub(super) fn draw_book(&mut self) {
        self.draw_backdrop();
        font(FONT_8X8, 2);
        Self::shadow_text("THE CODEX", 16, 8, CREAM);
        let (got, all) = self.codex.total();
        font(FONT_8X8, 1);
        let sum = format!("{got} OF {all}");
        Self::shadow_text(&sum, W - 16 - text_width(&sum), 12, GOLD);

        font(FONT_MICRO, 1);
        let (tx, ty, step) = TABS;
        for (i, p) in PAGES.iter().enumerate() {
            let (cx, on) = (tx + step / 2 + step * i as i32, i == self.page);
            if on {
                rrectfill(cx - step / 2 + 1, ty - 3, step - 2, 17, 2, 0x1A20_2CFF);
                rrect(cx - step / 2 + 1, ty - 3, step - 2, 17, 2, mix(GOLD, INK, 0.5));
            }
            let (found, of) = (self.codex.found(*p), p.entries().len());
            Self::centred(p.name(), cx, ty, if on { CREAM } else { DIM });
            Self::centred(&format!("{found}/{of}"), cx, ty + 7, if found == of { GOLD } else if on { XP_COL } else { 0x5A60_70FF });
        }

        let entries = PAGES[self.page].entries();
        let (gx, gy, cw, ch) = GRID;
        for (i, &e) in entries.iter().enumerate() {
            let (x, y) = (gx + (i % ACROSS) as i32 * cw, gy + (i / ACROSS) as i32 * ch);
            let (on, have) = (i == self.entry, self.codex.has(e));
            rrectfill(x, y, cw - 2, ch - 2, 3, if have { 0x1620_2AFF } else { 0x0C0F_16FF });
            if have {
                clip(x + 1, y + 1, cw - 4, ch - 4);
                self.draw_entry(e, x + cw / 2 - 1, y + ch / 2 - 1, false);
                noclip();
            } else {
                font(FONT_8X8, 1);
                Self::centred("?", x + cw / 2, y + ch / 2 - 5, 0x3A42_50FF);
            }
            rrect(x, y, cw - 2, ch - 2, 3, if on { GOLD } else if have { 0x3A46_56FF } else { 0x1C22_2CFF });
        }

        // The one picked, in full.
        let (x, y, w, h) = (234, GRID.1, W - 234 - 16, ch * 4 - 2);
        rrectfill(x, y, w, h, 4, 0x1014_1CF0);
        rrect(x, y, w, h, 4, 0x2A30_3CFF);
        if let Some(&e) = entries.get(self.entry) {
            let cx = x + w / 2;
            let have = self.codex.has(e);
            let (name, col, body, foot) = if have { about(e) } else { ("?", DIM, hint(e), String::new()) };
            if have {
                Self::glow(cx, y + 30, 20, col, 0.12);
                self.draw_entry(e, cx, y + 30, true);
            } else {
                font(FONT_8X8, 3);
                Self::centred("?", cx, y + 18, 0x3A42_50FF);
            }
            font(FONT_8X8, 1);
            if have {
                Self::centred(name, cx, y + 58, col);
            }
            font(FONT_MICRO, 1);
            let mut ly = y + 71;
            for l in wrap(&body.to_uppercase(), w - 12) {
                Self::centred(&l, cx, ly, if have { CREAM } else { DIM });
                ly += 7;
            }
            for (k, l) in wrap(&foot, w - 12).iter().rev().enumerate() {
                Self::centred(l, cx, y + h - 10 - 7 * k as i32, DIM);
            }
        }
        font(FONT_MICRO, 1);
        Self::centred("ARROWS: PICK    Q AND E: TURN THE PAGE    X: BACK", W / 2, H - 14, DIM);
    }
}
