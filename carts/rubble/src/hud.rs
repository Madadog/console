//! Menus, cards and what is written over the picture.

use crate::atlas::Tract;
use crate::game::*;
use crate::gen::*;
use crate::gen::{DOWN, LEFT, RIGHT, UP};
use crate::ladder::{listed, CW, LIST, READ_Y, STEP};
use crate::icons::{rarity_color, Icon, GOLDEN};
use crate::sim::*;
use crate::specials::*;
use crate::together::{others, SEAT};
use core::fmt::Write;
use amigo_sdk::*;

/// Cards: their height, and how high up they start.
const CH: i32 = 115;
const CY: i32 = 33;
/// The title's row of classes.
const TILE: (i32, i32, i32) = (40, 44, 100);
/// The title's offer to go on with a run: how high up, and half how wide.
const AGAIN: (i32, i32) = (84, 112);
pub(crate) const INK: u32 = 0x140E1CFF;
const SKY: u32 = 0x7AC8FFFF;
/// Lesser text over the picture, where `DIM` would be lost.
const PALE: u32 = 0xC4BCD0FF;

/// Writes with a format string, centred.
macro_rules! centered {
    ($x:expr, $y:expr, $c:expr, $($t:tt)*) => {{
        let mut s = StrBuf::<128>::new();
        let _ = write!(s, $($t)*);
        text_centered(s.as_str(), $x, $y, $c);
    }};
}

/// The same, with a dark edge.
macro_rules! shadedf {
    ($x:expr, $y:expr, $c:expr, $($t:tt)*) => {{
        let mut s = StrBuf::<64>::new();
        let _ = write!(s, $($t)*);
        shaded(s.as_str(), $x, $y, $c);
    }};
}

impl Game {
    pub(crate) fn icon(&self, i: Icon, x: i32, y: i32, scale: f32, tint: u32) {
        image(&self.icons[i.at()]).draw_xf(&Xform::translate(0.0, 0.0).scale(scale, scale).then_translate(x as f32, y as f32), tint, 0);
    }

    /// Something to pick up, bobbing over a glow of its own colour.
    pub(crate) fn draw_loot(&self, run: &Run, what: &Loot, a: &Actor) {
        let y = a.y as i32 + (self.t / 20 % 2) as i32 - 1;
        let icon = match what {
            Loot::Potion => return image(&self.potion).draw(a.x as i32, y, 0),
            Loot::Keepsake => return self.draw_keepsake(run, a),
            Loot::Morsel => return image(&self.homely.morsel).draw(a.x as i32, a.y as i32 - 1, 0),
            Loot::Tool(t) => Icon::Tool(*t),
            Loot::Mod(m) => Icon::Mod(*m),
        };
        blend(Blend::Add);
        self.halo(a.x + 4.0, y as f32 + 3.0, 13.0, (icon.color() & !255) | if matches!(what, Loot::Mod(_)) { 150 } else { 80 });
        blend(Blend::Alpha);
        self.icon(icon, a.x as i32, y, 1.0, WHITE_TINT);
    }

    // ----------------------------------------------------------------- title

    pub(crate) fn draw_title(&self) {
        gradient(0, 0, W, H, rgb(24, 18, 34), rgb(52, 32, 42), true);
        blit_window(&self.sand, TX, TY, 0, 0, W, 92);
        font(FONT_MICRO, 1);
        if let Some(k) = self.kept.as_ref().map(|k| &k.who) {
            let on = on_again(mouse());
            rrectfill(W / 2 - AGAIN.1, AGAIN.0, AGAIN.1 * 2, 12, 3, if on { 0x3A2C4CFF } else { 0x211A2EFF });
            rrect(W / 2 - AGAIN.1, AGAIN.0, AGAIN.1 * 2, 12, 3, if on { GOLD } else { 0x6A5A80FF });
            centered!(W / 2, AGAIN.0 + 4, if on { GOLD } else { SKY }, "{}: GO ON AS {}, LEVEL {}, {}: {}", if self.pad { "X" } else { "C" }, k.class.stats().name, k.level, k.tract.place().name(), depth_name(k.tract.depth).as_str());
        } else {
            text_centered("A DUNGEON MADE OF SAND, WATER, FIRE AND THINGS THAT FALL", W / 2, 88, DIM);
        }
        self.draw_classes();
        if self.pad {
            text_centered("LEFT RIGHT: CHOOSE    A: GO DOWN    SELECT: WATCH A BOT PLAY", W / 2, 199, DIM);
        } else {
            text(HELP, W / 2 - (HELP.len() + WATCH.len()) as i32 * 2, 199, DIM);
            text(WATCH, watch_x(), 199, if on_watch(mouse()) { GOLD } else { SKY });
        }
        if self.best.depth > 0 {
            centered!(W / 2, 207, GOLD, "DEEPEST: LAYER {}   MOST GOLD: {}   ESCAPES: {}", self.best.depth, self.best.gold, self.best.wins);
        }
    }

    /// All the classes in a row, and the one in hand in detail.
    pub(crate) fn draw_classes(&self) {
        for (i, c) in CLASSES.iter().enumerate() {
            let on = i == self.pick;
            let (x, y) = tile(i);
            let (w, h, _) = TILE;
            rrectfill(x, y, w, h, 4, if on { 0x3A2C4CFF } else { 0x211A2EFF });
            rrect(x, y, w, h, 4, if on { GOLD } else { 0x4A4060FF });
            let bob = if on { math::sin(self.t as f32 * 0.12).abs() * 3.0 } else { 0.0 };
            let dull = if on { WHITE_TINT } else { 0x9090A0FF };
            let pic = &self.weapons[i];
            let turn = if on { 0.6 + math::sin(self.t as f32 * 0.07) * 0.35 } else { 0.6 };
            let m = Xform::translate(-pic.w as f32 / 2.0, -pic.h as f32 / 2.0).rotate(turn).then_translate(x as f32 + 30.0, y as f32 + 18.0);
            image(pic).draw_xf(&m, dull, 0);
            if *c == Class::Flail {
                let swing = if on { math::sin(self.t as f32 * 0.07 + 0.8) * 2.0 } else { 0.0 };
                self.draw_hanging(x as f32 + 33.0, y as f32 + 16.0, swing, dull);
            }
            let m = Xform::translate(-6.0, -14.0).scale(2.0, 2.0).then_translate(x as f32 + 14.0, y as f32 + 33.0 - bob);
            image(&self.players[i][0]).draw_xf(&m, dull, 0);
            text_centered(c.stats().name, x + w / 2, y + 36, if on { GOLD } else { DIM });
        }
        // The one in hand, in detail.
        let s = CLASSES[self.pick].stats();
        rrectfill(14, 148, W - 28, 47, 4, 0x1A1424FF);
        for (k, (name, v)) in [("HEALTH", s.hp / 90.0), ("DAMAGE", s.damage / 21.0), ("SPEED", (s.speed - 60.0) / 56.0), ("REACH", s.reach.sqrt() / 11.0), ("RATE", 12.0 / (s.windup + s.swing + s.recover) as f32)]
            .into_iter()
            .enumerate()
        {
            let y = 153 + k as i32 * 8;
            text(name, 20, y, DIM);
            rectfill(48, y + 1, 52, 3, INK);
            rectfill(48, y + 1, (v.clamp(0.06, 1.0) * 52.0) as i32, 3, GOLD);
        }
        let y = 153 + 8 * text_wrapped(s.blurb, 110, 153, 64, PAPER);
        let y = y + 3 + 8 * text_wrapped(s.special, 110, y + 3, 64, SKY);
        text!(110, y, DIM, "GROWS STRONGER AT LEVELS {}, {} AND {}", TIERS[1], TIERS[2], TIERS[3]);
    }

    /// Hides the game while the place it goes on at is made.
    pub(crate) fn draw_curtain(&self) {
        let at = match &self.screen {
            _ if self.works.is_some() || self.dawn.is_some() => self.going.as_ref().map_or(Tract::START, |k| k.tract),
            Screen::Run(run) if run.bound.is_some() => run.heading(),
            _ => return,
        };
        cls(0x0A0612FF);
        font(FONT_8X8, 1);
        text_centered(at.place().name(), W / 2, 98, PAPER);
        font(FONT_MICRO, 1);
        text_centered(depth_name(at.depth).as_str(), W / 2, 112, DIM);
    }

    /// Says that a bot is playing.
    pub(crate) fn draw_demo(&self) {
        let Some(Hand::Bot(_)) = self.demo else { return };
        font(FONT_MICRO, 1);
        let s = if self.pad { "DEMO: B TO LEAVE" } else { "DEMO: CLICK TO LEAVE" };
        // Clear of the player's health, and of the cards.
        let y = if matches!(&self.screen, Screen::Run(r) if r.state == State::Play && !self.paused) { 24 } else { 6 };
        let w = s.len() as i32 * 4 + 7;
        rectfill((W - w) / 2, y - 2, w, 9, 0x140E1CC0);
        text_centered(s, W / 2, y, if self.t / 40 % 2 == 0 { GOLD } else { PAPER });
    }

    // ------------------------------------------------------------- in a run

    pub(crate) fn draw_hud(&self) {
        camera(0, 0);
        let Screen::Run(run) = &self.screen else { return };
        let p = &run.p;
        font(FONT_MICRO, 1);
        if run.is_lost() || run.is_won() {
            return self.draw_end(run);
        }
        if run.bound.is_some() {
            return;
        }
        if !self.is_playing(run) {
            return self.draw_welcome(run);
        }
        match run.state {
            State::Play if self.paused => {
                rectfill(0, 0, W, H, 0x08040CD0);
                return self.draw_pause(run);
            }
            State::Down => return,
            State::Map => return self.draw_sheet(run),
            State::Play if self.map => return self.draw_sheet(run),
            State::Play => {}
            State::Choose(pick) => return self.draw_pick(run, &pick),
            State::Dead | State::Won => return self.draw_down(run),
        }
        // Health, and what ails the player.
        let w = (p.max_hp * 0.9).clamp(50.0, 150.0) as i32;
        rectfill(6, 6, w + 2, 9, INK);
        rectfill(7, 7, w, 7, 0x4A1C28FF);
        let full = |hp: f32| (hp / p.max_hp * w as f32).ceil().clamp(0.0, w as f32) as i32;
        rectfill(7, 7, full(self.feel.lag), 7, 0xF0A890FF);
        let low = p.hp < p.max_hp * 0.3 && self.t / 12 % 2 == 0;
        rectfill(7, 7, full(p.hp), 7, if low { PAPER } else { BLOOD_RED });
        text!(10, 8, if low { INK } else { PAPER }, "{}/{}", p.hp.ceil() as i32, p.max_hp as i32);
        let s = &p.status;
        let ails = [(s.burn, Effect::Burn), (s.chill.max(s.frozen), Effect::Chill), (s.poison, Effect::Poison), (s.shock, Effect::Shock), (s.bleed, Effect::Bleed)];
        for (k, (_, e)) in ails.into_iter().filter(|a| a.0 > 0).enumerate() {
            self.badge(Icon::Effect(e), w + 11 + k as i32 * 10, 6, WHITE_TINT);
        }
        // How far off the special is, and the next level.
        let full = p.special_cooldown().max(1);
        rectfill(6, 16, 62, 4, INK);
        rectfill(7, 17, 60 - 60 * p.special_wait.min(full) / full, 2, if self.feel.ready > 0 { 0xFFFFFFFF } else if p.special_wait == 0 { SKY } else { 0x3C5A80FF });
        // What it is called by now, and what that means, until the player knows.
        let ((name, what), lesson) = (p.class.tier_text(p.tier()), &self.feel.lesson);
        let mut x = 72;
        if p.class == Class::Staff {
            shaded(p.element.name(), x, 15, crate::player_view::element_color(p.element));
            x += text_width(p.element.name()) + 5;
        }
        if lesson.is_on() {
            rectfill(x - 2, 14, text_width(name) + text_width(what) + 11, 8, 0x140E1CC0);
            shaded(what, x + text_width(name) + 7, 15, PAPER);
        }
        let new = lesson.is_news() && self.t / 16 % 2 == 0;
        shaded(name, x, 15, if new { GOLD } else if p.special_wait == 0 { SKY } else { PALE });
        rectfill(6, 20, 62, 3, INK);
        rectfill(7, 20, (60 * p.xp / need(p.level)) as i32, 2, 0xB890F0FF);
        shaded("LV", 6, 25, PALE);
        shadedf!(16, 25, if p.shine > 0 { GOLD } else { PAPER }, "{}", p.level);
        shadedf!(28, 25, GOLD, "{} GOLD", p.gold);
        let (t, deep) = (run.tract(), depth_name(run.tract().depth));
        shaded(if t.depth == 0 { t.place().name() } else { deep.as_str() }, 6, 33, PALE);
        if p.picks > 0 {
            shadedf!(6, 41, if self.t / 24 % 3 > 0 { GOLD } else { PAPER }, "{} BOON{} WAIT{} AT A WAYSTONE", p.picks, if p.picks > 1 { "S" } else { "" }, if p.picks > 1 { "" } else { "S" });
        }
        // The tool in hand, and the one behind it.
        let mut y = if p.picks > 0 { 50 } else { 42 };
        if let Some(&(t, n)) = p.tools.first() {
            let ready = p.tool_wait == 0;
            rrectfill(6, y, 13, 13, 2, INK);
            rrect(6, y, 13, 13, 2, if ready { 0x6A6280FF } else { 0x3A3448FF });
            self.icon(Icon::Tool(t), 9, y + 3, 1.0, if ready { WHITE_TINT } else { 0x808080FF });
            if t != Tool::Grapple {
                shadedf!(21, y, PAPER, "X{}", n);
            }
            shaded(t.text().0, if t == Tool::Grapple { 21 } else { 33 }, y, PALE);
            let more = p.tools.len().min(9) as i32 - 1;
            rectfill(21, y + 6, more * 9, 9, 0x140E1CC0);
            for (k, &(t, _)) in p.tools.iter().skip(1).take(8).enumerate() {
                self.icon(Icon::Tool(t), 22 + k as i32 * 9, y + 7, 1.0, 0xA8A8A8FF);
            }
            y += 17;
        }
        self.draw_build(p, 6, y, 8);
        if !self.map {
            self.draw_map(run);
        }
        if let Some(m) = run.boss() {
            let reels = m.act == Act::Stagger && self.t / 6 % 2 == 0;
            shaded_centered(m.kind.name(), W / 2, 195);
            let full = |hp: f32| (hp.max(0.0) / m.max_hp * 198.0) as i32;
            rectfill(92, 203, 200, 6, INK);
            rectfill(93, 204, full(self.feel.boss_lag), 4, 0xF0A890FF);
            rectfill(93, 204, full(m.hp), 4, if reels { GOLD } else { BLOOD_RED });
            // Where it gets worse.
            for k in crate::bosses::PHASES {
                rectfill(93 + full(k * m.max_hp), 203, 1, 6, INK);
            }
        } else if let Some(t) = &run.trial {
            let mut s = StrBuf::<32>::new();
            let _ = if t.wave == 0 { write!(s, "THE TRIAL BEGINS") } else { write!(s, "WAVE {} OF {}", t.wave, WAVES) };
            shaded_centered(s.as_str(), W / 2, 203);
        } else if run.ticks < 900 && run.tract().depth == 0 && self.demo.is_none() {
            rectfill(0, 185, W, 31, 0x0A0612A0);
            self.draw_controls(188, PAPER);
        }
        self.draw_news(run, if run.boss().is_some() || run.ticks < 900 { 176 } else { 205 });
        self.draw_feel(run);
    }

    /// Which key does what, on whatever is in hand.
    fn draw_controls(&self, y: i32, c: u32) {
        let lines = if self.pad {
            [
                "PAD: WALK   A: JUMP, AGAIN OFF WALLS   DOWN: DROP   UP: CLIMB   Y: DODGE",
                "B: STRIKE   X: SPECIAL   DOWN AND X: USE TOOL   DOWN AND Y: NEXT TOOL",
                "START: TALK, USE PLACES, ELSEWHERE PAUSE   SELECT: MAP",
            ]
        } else {
            [
                "A D: WALK   SPACE: JUMP, AGAIN OFF WALLS   S: DROP   W: CLIMB   SHIFT: DODGE",
                "LEFT MOUSE: STRIKE   RIGHT MOUSE OR Q: SPECIAL   F: USE TOOL   R: NEXT TOOL",
                "E: TALK, USE PLACES   M: MAP   P: PAUSE",
            ]
        };
        for (k, l) in lines.into_iter().enumerate() {
            text_centered(l, W / 2, y + k as i32 * 8, c);
        }
    }

    fn draw_pause(&self, run: &Run) {
        let (p, secs) = (&run.p, run.ticks / 60);
        font(FONT_8X8, 1);
        text_centered(if self.leaving { "WRITING IT ALL DOWN" } else if run.party.is_on() { "THE OTHERS PLAY ON" } else { "PAUSED" }, W / 2, 16, PAPER);
        font(FONT_MICRO, 1);
        centered!(W / 2, 28, DIM, "{}, LEVEL {}   {}: {}   {} KILLS   {}:{:02}", p.class.stats().name, p.level, run.tract().place().name(), depth_name(run.tract().depth).as_str(), run.kills, secs / 60, secs % 60);
        let special = p.class.tiers()[p.tier()];
        match TIERS.get(p.tier() + 1) {
            Some(l) => centered!(W / 2, 35, SKY, "{}. {} AT LEVEL {}", special, NUMERALS[p.tier() + 1], l),
            None => _ = text_centered(special, W / 2, 35, SKY),
        }
        self.draw_list(p, READ_Y, self.read);
        self.draw_jobs(run, 151);
        match self.read.and_then(|k| p.carried().get(k).copied()) {
            Some(Carried::Special) => draw_tiers(p, 172),
            Some(c) => self.draw_carried(p, c, 175),
            None => self.draw_controls(176, DIM),
        }
        let (on, up, later) = if self.pad { ("START", "B", "Y") } else { ("P", "G", "L") };
        let read = if self.pad { "    PAD: READ WHAT YOU HAVE" } else { "    MOUSE OR W A S D: READ WHAT YOU HAVE" };
        if self.sure {
            centered!(W / 2, 204, BLOOD_RED, "{up} AGAIN: GIVE THIS RUN UP    {on}: GO ON");
        } else if net::me() > 0 {
            centered!(W / 2, 204, PAPER, "{on}: GO ON    CLOSE THE PAGE TO LEAVE{read}");
        } else if self.can_wait(run) {
            centered!(W / 2, 204, PAPER, "{on}: GO ON    {later}: LEAVE, AND GO ON LATER    {up}: GIVE UP{read}");
        } else {
            centered!(W / 2, 204, PAPER, "{on}: GO ON    {up}: GIVE UP{read}");
        }
    }

    /// An icon on a dark tile.
    fn badge(&self, i: Icon, x: i32, y: i32, tint: u32) {
        rectfill(x, y, 9, 9, 0x140E1CC0);
        self.icon(i, x + 1, y + 1, 1.0, tint);
    }

    /// Mods, with a pip for each level, and boons, with how many: `cols` to a
    /// row. Returns where it ends.
    fn draw_build(&self, p: &Player, x: i32, mut y: i32, cols: usize) -> i32 {
        for (k, r) in p.relics.iter().enumerate() {
            let (ix, iy) = (x + (k % cols) as i32 * 11, y + (k / cols) as i32 * 12);
            self.badge(Icon::Relic(*r), ix, iy, WHITE_TINT);
            rect(ix - 1, iy - 1, 11, 11, with_alpha(GOLDEN, 150));
        }
        y += p.relics.len().div_ceil(cols) as i32 * 12;
        let mut n = 0;
        for m in MODS.iter().filter(|m| p.fit(**m) > 0) {
            let (ix, iy) = (x + (n % cols) as i32 * 11, y + (n / cols) as i32 * 13);
            self.badge(Icon::Mod(*m), ix, iy, WHITE_TINT);
            for k in 0..p.fit(*m) {
                rectfill(ix + 1 + k * 3, iy + 9, 2, 2, Icon::Mod(*m).color());
            }
            n += 1;
        }
        y += n.div_ceil(cols) as i32 * 13;
        n = 0;
        for b in BOONS.iter().filter(|b| p.has(**b) > 0) {
            let (ix, iy) = (x + (n % cols) as i32 * 11, y + (n / cols) as i32 * 11);
            self.badge(Icon::Boon(*b), ix, iy, WHITE_TINT);
            let k = p.has(*b);
            if k > 1 {
                rectfill(ix + 6, iy + 4, 5, 6, INK);
                text!(ix + 7, iy + 5, PAPER, "{}", k);
            }
            n += 1;
        }
        y + n.div_ceil(cols) as i32 * 11
    }

    /// The build by name, in columns: for the pause and the end. One of them may
    /// be picked out.
    fn draw_list(&self, p: &Player, y0: i32, read: Option<usize>) {
        let all = p.carried();
        for (k, c) in all.iter().enumerate() {
            let (dx, y) = listed(k, all.len(), y0);
            let x = W / 2 + dx;
            let tint = if read == Some(k) {
                rectfill(x - 2, y - 2, LIST.0 - 2, LIST.1, 0x3A2C4CFF);
                GOLD
            } else {
                PAPER
            };
            let (icon, (name, _), times) = c.card(p);
            self.icon(icon, x, y, 1.0, WHITE_TINT);
            if times > 1 {
                text!(x + 10, y + 1, tint, "{} X{}", name, times);
            } else {
                text(name, x + 10, y + 1, tint);
            }
        }
    }

    /// What one thing that is carried does, and would do with more of it.
    fn draw_carried(&self, p: &Player, c: Carried, y: i32) {
        let (_, (name, what), times) = c.card(p);
        let rungs = c.ladder(p.class);
        match rungs.first().map_or(0, |r| r.at.len()) {
            0 => _ = text_centered(name, W / 2, y, GOLD),
            top => centered!(W / 2, y, GOLD, "{}, LEVEL {} OF {}", name, times, top),
        }
        text_centered(&what.replace('\n', " "), W / 2, y + 9, PALE);
        let gap = 14;
        let wide = rungs.iter().map(|r| r.width() + gap).sum::<i32>() - gap;
        let mut x = (W - wide) / 2;
        for r in &rungs {
            draw_rung(r, times as usize, false, x, y + 18);
            x += r.width() + gap;
        }
    }

    fn draw_end(&self, run: &Run) {
        let p = &run.p;
        let won = run.state == State::Won;
        // The dead get a moment to come to rest first.
        let over = self.over.saturating_sub(if won { 0 } else { 25 });
        rectfill(0, 0, W, H, rgba(8, 4, 12, (over * 3).min(200) as u8));
        if over <= 40 {
            return;
        }
        font(FONT_8X8, 2);
        text_centered(if won && run.deepest > LAST_FLOOR { "OUT, AT LAST" } else if won { "YOU GOT OUT" } else { "BURIED" }, W / 2, 18, if won { GOLD } else { BLOOD_RED });
        font(FONT_MICRO, 1);
        let secs = run.ticks / 60;
        let at = run.tract();
        if at.depth > 0 {
            centered!(W / 2, 42, PAPER, "{}, LEVEL {}, {} LAYERS UNDER {}", p.class.stats().name, p.level, at.depth, at.place().name());
        } else {
            centered!(W / 2, 42, PAPER, "{}, LEVEL {}, IN {}", p.class.stats().name, p.level, at.place().name());
        }
        centered!(W / 2, 51, DIM, "{} KILLS   {} GOLD   {}:{:02}", run.kills, p.gold, secs / 60, secs % 60);
        self.draw_list(p, 68, None);
        if self.over > 70 {
            let c = if self.t / 20 % 3 > 0 { PAPER } else { DIM };
            if let Some(Hand::Bot(_)) = self.demo {
                centered!(W / 2, 203, c, "NEXT: {}", CLASSES[(self.pick + 1) % CLASSES.len()].stats().name);
            } else if net::me() > 0 {
                text_centered("P1 GOES ON FROM HERE", W / 2, 203, c);
            } else if self.demo.is_none() {
                text_centered(if self.pad { "A: GO ON" } else { "CLICK OR ENTER: GO ON" }, W / 2, 203, c);
            }
        }
    }

    // ----------------------------------------------------------------- cards

    pub(crate) fn draw_pick(&self, run: &Run, pick: &Pick) {
        rectfill(0, 0, W, H, 0x0A0612E0);
        let site = if let Why::Site(s) = pick.why { Some(run.sites[s].kind) } else { None };
        let (head, sub) = match (pick.why, site) {
            (Why::End, _) => ("THE WAY OUT", "DAYLIGHT, OR WHAT LIES UNDER EVERYTHING"),
            (_, Some(SiteKind::Armory)) => ("ARMORY", "FIT ONE TO YOUR WEAPON"),
            (_, Some(SiteKind::Shrine)) => ("SHRINE", "IT GIVES, AND IT TAKES"),
            (_, Some(SiteKind::Shop)) => ("SHOP", "ALL SALES ARE FINAL"),
            (_, Some(SiteKind::Cache)) => ("CACHE", "TAKE ONE"),
            (_, Some(SiteKind::Trial)) => ("RELICS", "TAKE ONE. IT CHANGES THE RULES"),
            _ => ("A BOON", "YOU HAVE GROWN STRONGER"),
        };
        font(FONT_8X8, 1);
        text_centered(head, W / 2, 14, PAPER);
        font(FONT_MICRO, 1);
        if pick.why == Why::Boon && run.p.picks > 1 {
            centered!(W / 2, 25, GOLD, "{} TO CHOOSE", run.p.picks);
        } else {
            text_centered(sub, W / 2, 25, DIM);
        }
        for (i, c) in pick.cards.iter().enumerate().take(slots(pick) as usize) {
            let (x, y) = card(i, slots(pick));
            let on = i == self.choice;
            let Some(c) = c else {
                rrect(x, y, CW, CH, 4, 0x322A44FF);
                text_centered("SOLD", x + CW / 2, y + CH / 2 - 3, 0x5A5070FF);
                continue;
            };
            rrectfill(x, y, CW, CH, 4, if on { 0x3A2C4CFF } else { 0x211A2EFF });
            rrect(x, y, CW, CH, 4, if on { GOLD } else { 0x4A4060FF });
            self.draw_card(run, c, x, y, on);
            if *c == Card::Draught && run.p.hp >= run.p.max_hp {
                text_centered("YOU ARE NOT HURT", x + CW / 2, y + CH - 11, 0x7A5058FF);
            } else {
                self.draw_price(run, pick.prices[i], x + CW / 2, y + CH - 11);
            }
        }
        // What there is already, to choose by.
        let y = CY + CH + 4;
        self.draw_row(&run.p, y);
        let p = &run.p;
        centered!(W / 2, 188, PALE, "{} GOLD    {}/{} HEALTH    LEVEL {}", p.gold, p.hp.ceil() as i32, p.max_hp as i32, p.level);
        let take = if self.pad { "A" } else { "CLICK OR ENTER" };
        if self.demo.is_some() {
            let who = if let Some(Hand::Bot(_)) = self.demo { "THE BOT IS" } else { "" };
            centered!(W / 2, 206, DIM, "{who} CHOOSING");
        } else if site.is_some() {
            centered!(W / 2, 206, PAPER, "{take}: TAKE    {}: LEAVE", if self.pad { "B" } else { "E OR RIGHT MOUSE" });
        } else {
            let drink = if self.pad { "B" } else { "H" };
            match run.draught() {
                Ok(price) => centered!(W / 2, 197, GOLD, "{drink}: DRINK THE DRAUGHT, +{} HEALTH FOR {price} GOLD", DRAUGHT.1 as i32),
                Err(why) => centered!(W / 2, 197, DIM, "{why}"),
            }
            centered!(W / 2, 206, PAPER, "{take}: {}", if pick.why == Why::End { "SO BE IT" } else { "TAKE" });
        }
    }

    /// The build in one or two centred rows.
    fn draw_row(&self, p: &Player, y: i32) {
        let n = MODS.iter().filter(|m| p.fit(**m) > 0).count().max(BOONS.iter().filter(|b| p.has(**b) > 0).count());
        self.draw_build(p, W / 2 - n.min(30) as i32 * 11 / 2, y, 30);
    }

    fn draw_card(&self, run: &Run, c: &Card, x: i32, y: i32, on: bool) {
        let p = &run.p;
        let mid = x + CW / 2;
        let (icon, (name, what), rarity) = match c {
            Card::Boon(b) => (Icon::Boon(*b), b.text(), Some(b.rank().0)),
            Card::Mod(m) => (Icon::Mod(*m), m.text(), Some(m.rarity())),
            Card::Tool(t) => (Icon::Tool(*t), t.text(), None),
            Card::Draught => (Icon::Potion, ("DRAUGHT", "HEALS 40"), None),
            Card::Relic(r) => (Icon::Relic(*r), r.text(), None),
            Card::Out => (Icon::Sky, ("OUT", "HOME INTO THE LIGHT, WITH\nALL YOU CARRY"), None),
            Card::Deeper => (Icon::Stairs, ("NOT YET", "THE SHAFT GOES ON DOWN.\nIT ONLY GETS WORSE"), None),
        };
        let edge = rarity.map_or(icon.color(), rarity_color);
        rectfill(x + 10, y + 1, CW - 20, 1, edge);
        blend(Blend::Add);
        self.halo(mid as f32, y as f32 + 21.0, if on { 25.0 } else { 19.0 }, (icon.color() & !255) | 110);
        blend(Blend::Alpha);
        self.icon(icon, mid - 10, y + 10, 3.0, WHITE_TINT);
        text_centered(name, mid, y + 40, if on { GOLD } else { PAPER });
        // What kind of thing, and what it adds to.
        let mut s = StrBuf::<64>::new();
        let _ = match c {
            Card::Mod(m) if p.fit(*m) > 0 => write!(s, "{} MOD, LEVEL {} > {}", rarity.unwrap().name(), p.fit(*m), p.fit(*m) + 1),
            Card::Mod(_) => write!(s, "{} MOD", rarity.unwrap().name()),
            Card::Boon(b) if p.has(*b) > 0 => write!(s, "{}, {} OF {}", rarity.unwrap().name(), p.has(*b) + 1, b.rank().1),
            Card::Boon(_) => write!(s, "{}", rarity.unwrap().name()),
            Card::Tool(Tool::Grapple) => write!(s, "TOOL"),
            Card::Tool(t) => {
                let n = t.bundle() + p.has(Boon::Pockets);
                write!(s, "TOOL, {} USE{}", n, if n > 1 { "S" } else { "" })
            }
            Card::Relic(_) => write!(s, "RELIC"),
            Card::Out => write!(s, "A WIN"),
            Card::Deeper => write!(s, "LAYER {}", run.depth + 1),
            _ => Ok(()),
        };
        text_centered(s.as_str(), mid, y + 49, edge);
        for (k, l) in what.split('\n').enumerate() {
            text_centered(l, mid, y + 60 + k as i32 * 8, PALE);
        }
        // What it comes to at every level. The one it would bring the player to
        // only stands out on the card that is pointed at.
        let (rungs, have) = match c {
            Card::Boon(b) => (b.ladder(p.class), p.has(*b) as usize),
            Card::Mod(m) => (m.ladder(p.class), p.fit(*m) as usize),
            _ => return,
        };
        for (k, r) in rungs.iter().enumerate() {
            draw_rung(r, have, on, mid - r.width() / 2, y + 80 + k as i32 * 8);
        }
    }

    fn draw_price(&self, run: &Run, p: Price, x: i32, y: i32) {
        let c = |c: u32| if run.can_pay(p) { c } else { 0x7A5058FF };
        match p {
            Price::Free => {}
            Price::Gold(n) => centered!(x, y, c(GOLD), "{} GOLD", n),
            Price::Blood(n) => centered!(x, y, c(BLOOD_RED), "COSTS {} HEALTH", n),
            Price::Vigor(n) => centered!(x, y, c(BLOOD_RED), "-{} HEALTH FOR GOOD", n),
            Price::Curse => centered!(x, y, 0xD890FFFF, "FOES HIT 15% HARDER"),
        }
    }

    /// What E would do here, if anything.
    pub(crate) fn draw_prompt(&self, run: &Run) {
        if run.state != State::Play {
            return;
        }
        let key = if self.pad { "START" } else { "E" };
        // Kept on the screen.
        let say = |x: i32, y: i32, key: &str, what: &str| {
            let mut s = StrBuf::<64>::new();
            let _ = if key.is_empty() { write!(s, "{what}") } else { write!(s, "{key}: {what}") };
            let half = text_width(s.as_str()) / 2 + 3;
            let (x0, y0) = (self.cam.0 as i32, self.cam.1 as i32);
            let (x, y) = (x.clamp(x0 + half, x0 + W - half), y.max(y0 + 60));
            rectfill(x - half, y - 2, half * 2, 9, 0x140E1CC0);
            shaded_centered(s.as_str(), x, y);
        };
        if let Some(t) = run.fallen() {
            let (x, y) = run.whereabouts(t).0.a.mid();
            let help = run.help_of(t);
            let (x, y) = (x as i32, y as i32 - 38);
            say(x, y, "", if help > 0 { "HOLD ON" } else if self.pad { "HOLD START: BRING THEM BACK" } else { "HOLD E: BRING THEM BACK" });
        } else if let Some(s) = run.near_site().map(|i| &run.sites[i]) {
            let (key, what) = match s.kind {
                SiteKind::Armory => (key, "FIT A WEAPON MOD"),
                SiteKind::Shrine => (key, "KNEEL"),
                SiteKind::Shop => (key, "TRADE"),
                SiteKind::Fountain if run.p.hp >= run.p.max_hp => ("", "YOU ARE NOT HURT"),
                SiteKind::Fountain => (key, "DRINK"),
                SiteKind::Cache => (key, "TAKE A TOOL"),
                SiteKind::Trial if run.trial.is_some() => ("", "HOLD OUT"),
                SiteKind::Trial if run.trial_won() => (key, "TAKE A RELIC"),
                SiteKind::Trial => (key, "BEGIN THE TRIAL: 3 WAVES, THEN A RELIC"),
                SiteKind::Waystone if run.p.picks > 0 => (key, "CHOOSE A BOON"),
                SiteKind::Waystone if run.can_travel() => (key, "TRAVEL"),
                SiteKind::Waystone if run.here_lit() => ("", "WAKE ANOTHER TO TRAVEL"),
                SiteKind::Waystone => (key, "WAKE THE WAYSTONE"),
            };
            say(s.x, s.y - 44, key, what);
        } else if run.at_exit() {
            let (x, y) = run.world.floor.exit_pos();
            if !run.exit_open() {
                say(x, y - 46, "", "SEALED WHILE ITS KEEPER STANDS");
            } else if run.is_last() {
                say(x, y - 46, key, "THE WAY OUT");
            } else {
                say(x, y - 46, "", "DOWN: DROP THROUGH THE GRATE");
            }
        }
    }

    pub(crate) fn draw_map(&self, run: &Run) {
        let f = &run.world.floor;
        let (cw, ch) = (9, 6);
        let (x0, y0) = (W - 6 - f.w * (cw + 2), 6);
        let here = run.room().map(|r| (r.x, r.y));
        for (i, r) in f.rooms.iter().enumerate() {
            if !run.seen(i) || r.theme == Theme::Open {
                continue;
            }
            let (x, y) = (x0 + (r.x - f.lay.x) * (cw + 2), y0 + (r.y - f.lay.y) * (ch + 2));
            let c = match r.theme {
                Theme::Exit => 0x7A9AFFFF,
                Theme::Vault => GOLD,
                Theme::Trial => 0xC080FFFF,
                Theme::Start => 0xA8A0B8FF,
                _ => 0x6A6280FF,
            };
            rectfill(x, y, cw, ch, c);
            for (d, dx, dy, w, h) in [(LEFT, -1, 2, 1, 2), (RIGHT, cw, 2, 1, 2), (UP, 4, -1, 2, 1), (DOWN, 4, ch, 2, 1)] {
                if r.doors & d != 0 {
                    rectfill(x + dx, y + dy, w, h, c);
                }
            }
            for (seat, p) in others(run) {
                let (px, py) = p.a.cell();
                if f.room_at(px, py) == Some(i) {
                    rectfill(x + 1 + seat as i32 * 2, y + 4, 2, 2, SEAT[seat]);
                }
            }
            if here == Some((r.x, r.y)) && self.t / 16 % 3 > 0 {
                rectfill(x + 3, y + 2, 3, 2, PAPER);
            }
        }
        // Places seen and not yet used.
        for s in run.sites.iter().filter(|s| !s.used) {
            let Some(i) = f.room_at(s.x, s.y - 8).filter(|i| run.seen(*i) && f.rooms[*i].theme != Theme::Open) else { continue };
            let r = &f.rooms[i];
            rectfill(x0 + (r.x - f.lay.x) * (cw + 2) + 6, y0 + (r.y - f.lay.y) * (ch + 2) + 1, 2, 2, 0x80FFB0FF);
        }
    }
}

/// How far down that is, in words.
pub(crate) fn depth_name(depth: i32) -> StrBuf<32> {
    let mut s = StrBuf::<32>::new();
    let _ = match depth {
        0 => write!(s, "UNDER THE SKY"),
        d if d <= LAST_FLOOR => write!(s, "LAYER {d} OF {LAST_FLOOR}"),
        d => write!(s, "LAYER {d}"),
    };
    s
}

/// How many cards wide a choice is laid out.
pub fn slots(p: &Pick) -> i32 {
    if p.why == Why::End { 2 } else { 3 }
}

/// Top-left corner of card `i` of `n`.
pub fn card(i: usize, n: i32) -> (i32, i32) {
    (W / 2 - (n * (CW + 6) - 6) / 2 + i as i32 * (CW + 6), CY)
}

pub fn card_at((x, y): (i32, i32), n: i32) -> Option<usize> {
    (0..n as usize).find(|&i| {
        let (cx, cy) = card(i, n);
        x >= cx && y >= cy && x < cx + CW && y < cy + CH
    })
}

impl Carried {
    /// Its picture, its name and what it does, and how many there are.
    fn card(self, p: &Player) -> (Icon, (&'static str, &'static str), i32) {
        match self {
            Carried::Special => (Icon::Special, p.class.tier_text(p.tier()), 1),
            Carried::Relic(r) => (Icon::Relic(r), r.text(), 1),
            Carried::Mod(m) => (Icon::Mod(m), m.text(), p.fit(m)),
            Carried::Boon(b) => (Icon::Boon(b), b.text(), p.has(b)),
        }
    }

    fn ladder(self, class: Class) -> Vec<Rung> {
        match self {
            Carried::Special | Carried::Relic(_) => Vec::new(),
            Carried::Mod(m) => m.ladder(class),
            Carried::Boon(b) => b.ladder(class),
        }
    }
}

/// Every tier of the special, in the colours of `draw_rung`.
fn draw_tiers(p: &Player, y: i32) {
    let wide = (0..TIERS.len()).map(|k| text_width(p.class.tiers()[k])).max().unwrap_or(0) + 40;
    let x = (W - wide) / 2;
    for (k, l) in TIERS.iter().enumerate() {
        let y = y + k as i32 * 8;
        let c = if k == p.tier() { GOLD } else if k < p.tier() { PALE } else { 0x82789CFF };
        text!(x, y, c, "LEVEL {l}");
        text(p.class.tiers()[k], x + 40, y, c);
    }
}

/// What something comes to at every level: the one there is now in gold, those
/// yet to come dimmed, and the next in green if it is on offer.
fn draw_rung(r: &Rung, have: usize, next: bool, mut x: i32, y: i32) {
    text(r.what, x, y, PALE);
    x += text_width(r.what) + STEP;
    for (k, s) in r.row().enumerate() {
        let c = match k + 1 {
            n if n == have => GOLD,
            n if n < have => PALE,
            n if n == have + 1 && next => 0x8CF07CFF,
            _ => 0x82789CFF,
        };
        text(s, x, y, c);
        x += text_width(s) + STEP;
    }
}

/// Top-left corner of a class on the title screen.
fn tile(i: usize) -> (i32, i32) {
    let n = CLASSES.len() as i32;
    (W / 2 - (n * (TILE.0 + 2) - 2) / 2 + i as i32 * (TILE.0 + 2), TILE.2)
}

/// Whether the pointer is on the title's offer to go on.
pub fn on_again((x, y): (i32, i32)) -> bool {
    (x - W / 2).abs() < AGAIN.1 && y >= AGAIN.0 && y < AGAIN.0 + 12
}

const HELP: &str = "A D OR MOUSE: CHOOSE    CLICK OR ENTER: GO DOWN    ";
const WATCH: &str = "B: WATCH A BOT PLAY";

fn watch_x() -> i32 {
    W / 2 - (HELP.len() + WATCH.len()) as i32 * 2 + HELP.len() as i32 * 4
}

/// Whether the pointer is on the title's offer of a demo.
pub fn on_watch((x, y): (i32, i32)) -> bool {
    x >= watch_x() - 3 && x < watch_x() + WATCH.len() as i32 * 4 + 3 && (196..207).contains(&y)
}

pub fn tile_at((x, y): (i32, i32)) -> Option<usize> {
    (0..CLASSES.len()).find(|&i| {
        let (cx, cy) = tile(i);
        x >= cx && y >= cy && x < cx + TILE.0 && y < cy + TILE.1
    })
}

/// Text with a dark edge, readable over anything.
pub(crate) fn shaded(s: &str, x: i32, y: i32, c: u32) {
    text(s, x + 1, y + 1, INK);
    text(s, x, y, c);
}

pub(crate) fn shaded_centered(s: &str, x: i32, y: i32) {
    shaded(s, x - text_width(s) / 2, y, PAPER);
}

/// Splits text into lines of at most `cols` letters, and at line breaks.
pub(crate) fn wrap(s: &str, cols: usize, mut f: impl FnMut(&str, i32)) -> i32 {
    let mut n = 0;
    for part in s.split('\n') {
        let mut rest = part;
        while !rest.is_empty() {
            let cut = if rest.len() <= cols { rest.len() } else { rest[..=cols].rfind(' ').unwrap_or(cols) };
            f(&rest[..cut], n);
            rest = rest[cut..].trim_start();
            n += 1;
        }
    }
    n
}

/// Returns how many lines it took.
pub fn text_wrapped(s: &str, x: i32, y: i32, cols: usize, c: u32) -> i32 {
    wrap(s, cols, |l, n| {
        text(l, x, y + n * 8, c);
    })
}

/// The same, centred. Returns where it ends.
pub(crate) fn text_block(s: &str, x: i32, y: i32, cols: usize, c: u32) -> i32 {
    y + 8 * wrap(s, cols, |l, n| {
        text_centered(l, x, y + n * 8, c);
    })
}
