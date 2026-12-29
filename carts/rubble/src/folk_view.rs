//! Drawing the people of the village, what they say, and the jobs one has.

use crate::actor::Actor;
use crate::art::Pic;
use crate::art_folk::*;
use crate::folk::*;
use crate::game::*;
use crate::hud::{shaded, wrap};
use crate::mend::STROKE;
use crate::sim::*;
use crate::town::*;
use crate::sky::is_night;
use amigo_sdk::*;

/// Name and trade.
const NAMES: [(&str, &str); FOLK] = [("HESTER", "KEEPS THE BOARD"), ("BRAM", "SMITH"), ("TILDA", "HERBS AND BROTH"), ("OSRIC", "DUG HERE ONCE"), ("PIP", "NINE YEARS OLD")];
/// Letters to a line of speech, and ticks for each to come out.
const COLS: usize = 36;
const DARK: u32 = 0x140E1CF0;
/// Ticks that the news of a job stays up.
const NEWS: i32 = 240;

/// Pictures of whoever and whatever belongs to the village.
pub(crate) struct Homely {
    folk: Vec<Vec<Pic>>,
    lost: Vec<Pic>,
    pub morsel: Pic,
}

impl Homely {
    pub(crate) fn new() -> Homely {
        Homely { folk: (0..FOLK).map(villager).collect(), lost: (0..LOST.len()).map(lost).collect(), morsel: morsel() }
    }
}

/// Where the lamp hangs that someone holds at night.
fn lamp(run: &Run, v: &Villager) -> Option<(f32, f32)> {
    (late(v.who) && !v.inside && is_night(run.ticks)).then(|| (v.a.mid().0 + v.a.face * 6.0, v.a.y + 8.0))
}

/// A ladder that stands at a place, so high.
fn ladder(x: i32, foot: i32, high: i32) {
    for k in 0..high / 5 {
        rectfill(x - 3, foot - 4 - k * 5, 7, 1, 0x8A5C38FF);
    }
    for x in [x - 4, x + 4] {
        rectfill(x, foot - high, 1, high, 0x5E3E26FF);
    }
}

/// A hammer in someone's hand, `t` ticks into a stroke: slowly up, and down
/// at once.
fn hammer(x: f32, y: f32, face: f32, t: i32) {
    let k = ((STROKE - t) as f32 / 5.0).min((t - 3).max(0) as f32 / 12.0).min(1.0);
    let a = 0.4 - 1.9 * k;
    let (c, s) = (math::cos(a) * face, math::sin(a));
    let (tx, ty) = (x + c * 6.0, y + s * 6.0);
    line(x as i32, y as i32, tx as i32, ty as i32, 0x8A5C38FF);
    line((tx + s * 1.6 * face) as i32, (ty - c * 1.6 * face) as i32, (tx - s * 1.6 * face) as i32, (ty + c * 1.6 * face) as i32, 0xA3A6B0FF);
}

/// What gives light in the open country.
pub(crate) fn lit_country(run: &Run, add: &mut dyn FnMut(f32, f32, [f32; 3])) {
    for m in run.mobs.iter() {
        if let Some(c) = crate::wild_view::glow_of(m) {
            add(m.a.mid().0, m.a.mid().1, c);
        }
    }
    for (x, y) in run.folk.there.iter().filter_map(|v| lamp(run, v)) {
        add(x, y - 4.0, [1.15, 0.85, 0.5]);
    }
}

impl Game {
    pub(crate) fn draw_folk(&self, run: &Run) {
        for v in run.folk.there.iter().filter(|v| !v.inside) {
            let pics = &self.homely.folk[v.who];
            let walking = v.a.vx.abs() > 5.0;
            let p = &pics[if walking { 1 + (v.walk_t / 7.0) as usize % 2 } else { 0 }];
            let (fx, fy) = (v.a.mid().0, v.a.y + v.a.h as f32);
            if v.up > 0.0 {
                ladder(fx as i32, (fy + v.up) as i32, v.ladder as i32 + 8);
            }
            // They breathe, and shake with fear.
            let up = 1.0 + math::sin(self.t as f32 * 0.06 + v.who as f32 * 1.7) * 0.02;
            let shiver = if v.scared > 0 { math::sin(self.t as f32 * 1.4) * 0.7 } else { 0.0 };
            let m = Xform::translate(-p.w as f32 / 2.0, -p.h as f32).scale(v.a.face, up).rotate(v.a.vx * 0.0012).then_translate(fx + shiver, fy);
            image(p).draw_xf(&m, WHITE_TINT, 0);
            if let Some(c) = v.chore.filter(|c| c.t > 0) {
                hammer(fx + v.a.face * 4.0, v.a.y + 8.0, v.a.face, c.t % STROKE);
            }
            if let Some((x, y)) = lamp(run, v) {
                let (x, y) = (x as i32, y as i32);
                rectfill(x - 1, y - 1, 3, 1, 0x3E3A48FF);
                rectfill(x - 1, y, 3, 3, 0xFFD35AFF);
                pset(x, y + 1, 0xFFFFFFFF);
                rectfill(x - 1, y + 3, 3, 1, 0x3E3A48FF);
            }
        }
    }

    pub(crate) fn draw_keepsake(&self, run: &Run, a: &Actor) {
        let y = a.y + math::sin(self.t as f32 * 0.07) * 1.5 - 1.5;
        blend(Blend::Add);
        self.halo(a.mid().0, y + 4.0, 16.0, 0xFFE08070);
        blend(Blend::Alpha);
        if let Some(p) = run.town.lost_here(run.tract().land).map(|k| &self.homely.lost[k]) {
            image(p).draw(a.mid().0 as i32 - p.w / 2, y as i32, 0);
        }
    }

    /// The speech box over whoever talks, or that one can talk to them.
    pub(crate) fn draw_speech(&self, run: &Run) {
        if run.state != State::Play {
            return;
        }
        let (cx, cy) = (self.cam.0 as i32, self.cam.1 as i32);
        // Whoever has work or pay for the player.
        if let Some(v) = run.folk.there.iter().find(|v| v.who == HESTER && !v.inside) {
            let pays = run.town.jobs.iter().flatten().any(|j| j.is_done());
            if pays && run.folk.said.is_none() {
                let (x, y) = (v.a.mid().0 as i32, v.a.y as i32 - 13 + (self.t / 20 % 2) as i32);
                shaded("!", x - 1, y, GOLD);
            }
        }
        let Some((v, s)) = run.folk.said.as_ref().and_then(|s| Some((run.folk.there.iter().find(|v| v.who == s.who)?, s))) else {
            if let Some(v) = run.near_folk().filter(|_| run.near_site().is_none()) {
                let what = if self.pad { "START: TALK" } else { "E: TALK" };
                let (half, x, y) = (text_width(what) / 2, v.a.mid().0 as i32, v.a.y as i32 - 12);
                rectfill(x - half - 3, y - 2, half * 2 + 6, 9, 0x140E1CC0);
                shaded(what, x - half, y, PAPER);
            }
            return;
        };
        let (name, trade) = NAMES[v.who];
        let mut wide = text_width(name) + 8 + text_width(trade);
        let lines = wrap(&s.text, COLS, |l, _| wide = wide.max(text_width(l)));
        let tall = 13 + lines * 8 + if s.deal.is_some() { 9 } else { 0 };
        let w = wide + 10;
        let x0 = (v.a.mid().0 as i32 - w / 2).clamp(cx + 4, cx + W - 4 - w);
        let y0 = (v.a.y as i32 - 10 - tall).max(cy + 50);
        rrectfill(x0, y0, w, tall, 3, DARK);
        rrect(x0, y0, w, tall, 3, 0x6A5A80FF);
        let tip = (v.a.mid().0 as i32).clamp(x0 + 6, x0 + w - 7);
        trifill(tip - 4, y0 + tall - 1, tip + 4, y0 + tall - 1, tip, y0 + tall + 4, 0x6A5A80FF);
        trifill(tip - 3, y0 + tall - 2, tip + 3, y0 + tall - 2, tip, y0 + tall + 2, DARK);
        text(name, x0 + 5, y0 + 4, GOLD);
        text(trade, x0 + 5 + text_width(name) + 6, y0 + 4, 0x8A7EA0FF);
        // Letter by letter.
        let mut left = s.t as usize * 2;
        wrap(&s.text, COLS, |l, n| {
            text(&l[..left.min(l.len())], x0 + 5, y0 + 12 + n * 8, PAPER);
            left = left.saturating_sub(l.len());
        });
        if s.deal.is_some() && left > 0 {
            let c = if self.t % 40 < 20 { GOLD } else { PAPER };
            let yes = if self.pad { "START: YES" } else { "E: YES" };
            text(yes, x0 + w - 5 - text_width(yes), y0 + tall - 9, c);
        }
    }

    /// A line of the jobs one has, at the foot of the screen, when one gets on.
    pub(crate) fn draw_news(&self, run: &Run, y: i32) {
        let Some((j, t)) = run.folk.news.filter(|n| n.1 < NEWS) else { return };
        let brief = j.brief();
        let y = y + (8 - t).max(0) + (t + 12 - NEWS).max(0);
        let w = text_width(&brief) + 16;
        rrectfill(4, y - 3, w, 11, 2, DARK);
        rect(7, y - 1, 6, 6, if j.is_done() { GOLD } else { 0x8A7EA0FF });
        if j.is_done() {
            line(8, y + 1, 9, y + 3, GOLD);
            line(9, y + 3, 13, y - 2, GOLD);
        }
        text(&brief, 16, y, if j.is_done() || t < 30 { GOLD } else { PAPER });
    }

    /// The jobs one has, for the pause.
    pub(crate) fn draw_jobs(&self, run: &Run, y: i32) {
        for (k, j) in run.town.jobs.iter().flatten().enumerate() {
            let brief = j.brief();
            text(&brief, W / 2 - text_width(&brief) / 2, y + k as i32 * 7, if j.is_done() { GOLD } else { 0xC0B8CCFF });
        }
    }
}
