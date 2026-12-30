//! What the game says back: sounds, shakes, numbers, dust, banners and warnings
//! for what happened, and whether hands are on the keys or on a pad.

use crate::game::*;
use crate::gen::{Foe, LAST_FLOOR};
use crate::hud::shaded;
use crate::icons::Icon;
use crate::sfx;
use crate::sim::*;
use crate::specials::Lesson;
use crate::world::Fx;
use amigo_sdk::*;
use std::collections::VecDeque;

/// Something to tell the player.
#[derive(Clone, Copy, PartialEq)]
pub enum Say {
    Text(&'static str),
    /// Picked up, or happened: the name of a mod, tool or boon.
    Found(&'static str),
}

/// A name across the screen: a new floor's, or a boss's.
#[derive(Clone, Copy, PartialEq)]
pub enum Banner {
    Floor,
    Boss(Foe),
}

struct Puff {
    x: f32,
    y: f32,
    n: i32,
    t: i32,
}

/// What was so a tick ago, and what is still being shown because of it.
#[derive(Default)]
pub struct Feel {
    /// How fast the player was falling before this tick.
    pub falling: f32,
    hp: f32,
    /// Small losses and gains not yet told.
    owed: f32,
    /// The bars' pale ends, which follow the health down.
    pub lag: f32,
    pub boss_lag: f32,
    /// Ticks left of a red edge after a blow, and of the special's gleam.
    pub hurt: i32,
    pub ready: i32,
    waited: i32,
    /// What the special does by now, until the player knows.
    pub lesson: Lesson,
    /// The boss met on this floor, its phase, and whether it is reeling.
    boss: Option<(Foe, i32, bool)>,
    beaten: bool,
    pub banner: Option<(Banner, i32)>,
    says: VecDeque<(Say, i32)>,
    dust: Vec<Puff>,
}

/// How long a banner stays, and a message with none behind it.
const BANNER: i32 = 130;
const SAY: i32 = 100;

impl Feel {
    /// Arriving on a floor.
    pub fn on(run: &Run) -> Feel {
        Feel { hp: run.p.hp, lag: run.p.hp, waited: run.p.special_wait, banner: Some((Banner::Floor, 0)), ..Feel::default() }
    }

    /// With what was told of the special before.
    pub fn knowing(self, lesson: Lesson) -> Feel {
        Feel { lesson, ..self }
    }

    pub fn tell(&mut self, s: Say) {
        if self.says.iter().any(|q| q.0 == s) {
            return;
        }
        if self.says.len() > 3 {
            self.says.pop_front();
        }
        self.says.push_back((s, 0));
    }

    /// Kicks up `n` specks of dust.
    pub fn puff(&mut self, x: f32, y: f32, n: i32) {
        if self.dust.len() < 12 {
            self.dust.push(Puff { x, y, n, t: 0 });
        }
    }
}

impl Game {
    /// Sounds, shakes and numbers for what happened this tick.
    pub(crate) fn react(&mut self) {
        let Screen::Run(run) = &self.screen else { return };
        self.shake *= 0.86;
        self.sky.tick();
        let mid = self.cam.0 + W as f32 / 2.0;
        let pan = |x: f32| ((x - mid) / 220.0).clamp(-0.8, 0.8);
        let me = run.party.seat;
        let mut harm = Harm::Plain;
        for (i, c) in run.cues.iter().enumerate() {
            let who = run.party.whose(i);
            if who != me {
                match c {
                    Cue::Die => self.feel.tell(Say::Text(crate::together::IS_DOWN[who])),
                    c if is_private(c) => continue,
                    _ => {}
                }
            }
            if who == me && self.table.ahead.was_heard(c) {
                continue;
            }
            let class = run.turn_of(who).map_or(run.p.class, |t| run.whereabouts(t).0.class) as usize;
            match *c {
                Cue::Swing => self.sfx.play(0, sfx::SWINGS[class]),
                Cue::As(h) => harm = h,
                Cue::Special => self.sfx.play(0, sfx::SPECIALS[class]),
                Cue::Hit(x, y, d) => {
                    let hit = if harm == Harm::Crit { sfx::CRIT } else { sfx::HIT };
                    self.sfx.play_bent(1, hit, (-d * 0.1).max(-6.0), pan(x));
                    let whole = d.round().max(1.0) as i32;
                    // Several of a kind at one spot add up; others step aside.
                    let near = |p: &Pop| p.t < 12 && (p.x - x).abs() < 16.0 && (p.y - y).abs() < 24.0;
                    let n = self.pops.iter().filter(|p| near(p)).count() as f32;
                    match self.pops.iter_mut().find(|p| near(p) && !p.mine && p.harm == harm) {
                        Some(p) => (p.n, p.t) = (p.n + whole, p.t.min(4)),
                        None => self.pops.push(Pop { x: x + n * 9.0 - 3.0, y: y - 8.0 - n * 3.0, n: whole, t: 0, harm, mine: false }),
                    }
                    harm = Harm::Plain;
                    self.shake = self.shake.max((d * 0.08).min(3.0));
                }
                Cue::Kill(x, _) => self.sfx.play_bent(1, sfx::KILL, 0.0, pan(x)),
                Cue::Hurt => {
                    self.sfx.play(0, sfx::HURT);
                    self.shake = self.shake.max(4.0);
                }
                Cue::Die => self.sfx.play(0, sfx::DEATH),
                Cue::Jump => self.sfx.play(0, sfx::JUMP),
                Cue::Land => {
                    // The further the fall, the heavier the landing.
                    let hard = ((self.feel.falling - 150.0) / 230.0).clamp(0.0, 1.0);
                    self.sfx.play_bent(0, sfx::LAND, -5.0 * hard, 0.0);
                    self.shake = self.shake.max(hard * 2.5);
                    let a = &run.p.a;
                    self.feel.puff(a.mid().0, a.y + a.h as f32, 3 + (hard * 5.0) as i32);
                }
                Cue::Dodge => self.sfx.play(0, sfx::DODGE),
                Cue::Coin => self.sfx.play_bent(2, sfx::COIN, (self.t % 5) as f32, 0.0),
                Cue::Heal => self.sfx.play(2, sfx::HEAL),
                Cue::Warn(x, _) => self.sfx.play_bent(1, sfx::WARN, 0.0, pan(x)),
                Cue::Shoot => self.sfx.play(1, sfx::SHOOT),
                Cue::Quake(x, y) => {
                    self.sfx.play_bent(3, sfx::BOOM, 0.0, pan(x));
                    self.shake = 7.0;
                    self.feel.puff(x, y + 12.0, 12);
                }
                Cue::Block(x, _) => {
                    self.sfx.play_bent(1, sfx::BLOCK, 0.0, pan(x));
                    self.flashes.push(Flash { what: *c, t: 0, life: 7 });
                }
                Cue::Enter => {
                    self.feel.banner = Some((Banner::Floor, 0));
                    if run.p.a.vy > 60.0 && run.tract().depth > 0 {
                        self.sfx.play(1, sfx::DESCEND);
                    }
                }
                Cue::Stone => self.sfx.play(2, sfx::PICK),
                Cue::Won => self.sfx.play(2, sfx::WIN),
                Cue::Drip(x, y, d, harm) => self.pops.push(Pop { x: x + 4.0, y: y - 4.0, n: d.round().max(1.0) as i32, t: 10, harm, mine: false }),
                Cue::Arc(x, ..) => {
                    self.sfx.play_bent(3, sfx::ZAP, (self.t % 5) as f32, pan(x));
                    self.flashes.push(Flash { what: *c, t: 0, life: 9 });
                }
                Cue::Burst(x, _, r, h) => {
                    let which = match h {
                        Harm::Fire => 0,
                        Harm::Frost => 1,
                        Harm::Shock => 2,
                        _ => 3,
                    };
                    let big = r > 13.0;
                    let p = sfx::BURSTS[which];
                    self.sfx.play_bent(if big { 3 } else { 1 }, p, if big { -r * 0.08 } else { 3.0 }, pan(x));
                    self.shake = self.shake.max((r - 13.0).max(0.0) * 0.1);
                    self.flashes.push(Flash { what: *c, t: 0, life: if big { 14 } else { 8 } });
                }
                Cue::Echo(_) => {
                    self.sfx.play_bent(0, sfx::SWINGS[class], 5.0, 0.0);
                    self.flashes.push(Flash { what: *c, t: 0, life: 8 });
                }
                Cue::Cast(e) => self.sfx.play(0, sfx::CASTS[e as usize]),
                Cue::Whirl(k) => self.sfx.play_bent(0, sfx::WHIRL, k * 12.0 - 4.0, 0.0),
                Cue::Stick(x, _) => self.sfx.play_bent(1, sfx::STICK, 0.0, pan(x)),
                Cue::Clink | Cue::Swap => self.sfx.play(0, sfx::CLINK),
                Cue::Level => {
                    self.sfx.play(2, sfx::LEVEL);
                    self.feel.tell(Say::Text("LEVEL UP: ONE MORE BOON AT A WAYSTONE"));
                }
                Cue::Found(name) => {
                    self.sfx.play(2, sfx::FOUND);
                    self.feel.tell(Say::Found(name));
                }
                Cue::Tool(Tool::Blink) => self.sfx.play(0, sfx::WARP),
                Cue::Tool(_) => self.sfx.play(0, sfx::TOSS),
                Cue::Empty => self.sfx.play(2, sfx::NO),
                Cue::Say(s) | Cue::Own(s) => {
                    self.sfx.play(2, sfx::REEL);
                    self.feel.tell(Say::Text(s));
                }
                Cue::Hiss(x, _) => self.sfx.play_bent(3, sfx::HISS, 0.0, pan(x)),
                Cue::Click(x, _) => self.sfx.play_bent(1, sfx::CLICK, 0.0, pan(x)),
                Cue::Hum(x, _) => self.sfx.play_bent(3, sfx::HUM, 0.0, pan(x)),
                Cue::Bolt(x, y) => {
                    self.sfx.play_bent(1, sfx::ZAP, -6.0, pan(x));
                    self.sfx.play_bent(3, sfx::BOOM, 0.0, pan(x));
                    self.shake = 7.0;
                    (self.sky.flash, self.sky.bolt) = (1.0, Some((x, y, 0)));
                }
                Cue::Gulp(x, _) => self.sfx.play_bent(1, sfx::GULP, 0.0, pan(x)),
                Cue::Cry(c, x) => self.sfx.play_bent(1, sfx::cry(c), 0.0, pan(x)),
            }
        }
        let near = |x: f32, y: f32| (x - mid).abs() < 260.0 && (y - self.cam.1 - 108.0).abs() < 170.0;
        for f in &run.fx {
            match *f {
                Fx::Thud(x, y, v) => {
                    if near(x, y) {
                        self.sfx.play_bent(3, sfx::THUD, -v * 0.01, pan(x));
                        self.shake = self.shake.max(((v - 100.0) * 0.008).min(5.0));
                        if v > 170.0 {
                            self.feel.puff(x, y, (v * 0.02).min(9.0) as i32);
                        }
                    }
                }
                Fx::Crack(x, y, n) if near(x, y) => {
                    self.sfx.play_bent(3, sfx::CRACK, -(n as f32) * 0.04, pan(x));
                    self.shake = self.shake.max((n as f32 * 0.03).min(3.0));
                }
                Fx::Crack(..) => {}
                Fx::Boom(x, _, _) => {
                    self.sfx.play_bent(3, sfx::BOOM, 0.0, pan(x));
                    self.shake = 8.0;
                }
            }
        }
        self.notice();
        for p in &mut self.pops {
            p.t += 1;
        }
        self.pops.retain(|p| p.t < 36);
        for f in &mut self.flashes {
            f.t += 1;
        }
        self.flashes.retain(|f| f.t < f.life);
    }

    /// What changed since the last tick, whoever did it.
    fn notice(&mut self) {
        let Screen::Run(run) = &self.screen else { return };
        let (p, f) = (&run.p, &mut self.feel);
        if run.state == State::Play {
            // Blows are told at once; what burns and heals slowly, by the half second.
            let d = p.hp - f.hp;
            f.owed += d;
            let slow = self.t.is_multiple_of(30) && (f.owed <= -1.0 || f.owed >= 3.0);
            if d.abs() >= 2.0 || slow {
                let (x, y) = p.a.mid();
                self.pops.push(Pop { x: x - 5.0, y: y - 16.0, n: f.owed.round() as i32, t: 0, harm: Harm::Plain, mine: true });
                f.owed = 0.0;
            }
            if d <= -2.0 {
                f.hurt = 12;
            }
            // A pulse, when there is not much left.
            if p.hp < p.max_hp * 0.25 && self.t.is_multiple_of(50) {
                self.sfx.play(2, sfx::PULSE);
            }
            if p.special_wait == 0 && f.waited > 0 {
                f.ready = 16;
            }
            f.lesson.go_on(p.tier(), p.special_wait > f.waited);
            f.waited = p.special_wait;
        }
        f.hp = p.hp;
        f.lag = (f.lag - p.max_hp * 0.008).max(p.hp);
        (f.hurt, f.ready) = ((f.hurt - 1).max(0), (f.ready - 1).max(0));
        if let Some(m) = run.boss() {
            let now = (m.kind, m.phase as i32, m.act == Act::Stagger);
            match f.boss {
                None => {
                    f.banner = Some((Banner::Boss(m.kind), 0));
                    f.boss_lag = m.hp;
                    self.sfx.play(2, sfx::BOSS);
                }
                Some((_, phase, _)) if now.1 > phase => self.sfx.play(2, sfx::ROAR),
                Some((_, _, false)) if now.2 => self.sfx.play(2, sfx::REEL),
                _ => {}
            }
            f.boss = Some(now);
            f.boss_lag = (f.boss_lag - m.max_hp * 0.004).max(m.hp);
        } else if f.boss.is_some() && !f.beaten && run.exit_open() {
            f.beaten = true;
            f.tell(Say::Text(if run.is_last() { "THE WAY OUT IS OPEN" } else { "THE WAY DOWN IS OPEN" }));
            self.sfx.play(2, sfx::OPEN);
        }
        f.banner = f.banner.and_then(|(b, t)| (t < BANNER).then_some((b, t + 1)));
        // With more to say, each gets less time.
        let long = if f.says.len() > 1 { SAY / 2 } else { SAY };
        if let Some(s) = f.says.front_mut() {
            s.1 += 1;
            if s.1 > long {
                f.says.pop_front();
            }
        }
        for d in &mut f.dust {
            d.t += 1;
        }
        f.dust.retain(|d| d.t < 18);
    }

    /// Tells a pad from the keys that stand in for its buttons.
    pub(crate) fn watch_hands(&mut self) {
        const KEYS: [(u32, [u32; 2]); 10] = [
            (LEFT, [keys::LEFT, 0]),
            (RIGHT, [keys::RIGHT, 0]),
            (UP, [keys::UP, 0]),
            (DOWN, [keys::DOWN, 0]),
            (BTN_A, [b'Z' as u32, keys::SPACE]),
            (BTN_B, [b'X' as u32, 0]),
            (BTN_X, [b'A' as u32, 0]),
            (BTN_Y, [b'S' as u32, 0]),
            (START, [keys::ENTER, 0]),
            (SELECT, [keys::TAB, 0]),
        ];
        let typed = |k: &[u32; 2]| k.iter().any(|&k| k != 0 && key(k));
        if KEYS.iter().any(|(b, k)| btnp(*b) && !typed(k)) {
            self.pad = true;
        } else if mouse_pressed() != 0 || KEYS.iter().any(|(_, k)| typed(k)) || (b'A'..=b'Z').any(|k| keyp(k as u32)) {
            self.pad = false;
        }
    }

    // ------------------------------------------------------------------ draw

    pub(crate) fn draw_dust(&self) {
        for (k, d) in self.feel.dust.iter().enumerate() {
            let fade = (170 - d.t * 9) as u8;
            for i in 0..d.n {
                let r = crate::gen::hash(i, k as i32, d.x as u32);
                let far = (1.0 - (1.0 - d.t as f32 / 18.0).powi(2)) * (5.0 + (r & 15) as f32 * (0.5 + d.n as f32 * 0.09));
                let side = if i % 2 == 0 { far } else { -far };
                let up = 1.0 + (r >> 8 & 7) as f32 * d.t as f32 * 0.07;
                rectfill((d.x + side) as i32, (d.y - up) as i32, 1 + (r >> 12 & 1) as i32, 1, with_alpha(0xB8AC9CFF, fade));
            }
        }
    }

    /// Health and names over the foes' heads, clear of the darkness and of
    /// each other.
    pub(crate) fn draw_tags(&self, run: &Run, cx: i32, cy: i32) {
        font(FONT_MICRO, 1);
        let mut taken = [(0i32, 0i32, 0i32); 12];
        let mut n = 0;
        for m in &run.mobs {
            let (x, y) = ((m.a.x + m.a.w as f32 / 2.0) as i32, m.a.y as i32);
            let secret = m.hidden() || m.veiled() || m.kind == Foe::Mimic && m.act == Act::Hide;
            if secret || m.kind.is_boss() || x < cx - 20 || x > cx + W + 20 || y < cy - 10 || y > cy + H + 30 {
                continue;
            }
            if m.hp < m.max_hp {
                rectfill(x - 8, y - 7, 16, 4, 0x140E1CC0);
                rectfill(x - 7, y - 6, (m.hp / m.max_hp * 14.0).ceil() as i32, 2, BLOOD_RED);
            }
            let tag = match m.elite {
                Some(e) => Some((e.name(), crate::foe_view::aura(e))),
                None => m.great.then(|| (m.name(), 0xF0D8A0FF)),
            };
            if let Some((name, c)) = tag.filter(|_| m.awake) {
                let half = text_width(name) / 2;
                let mut ty = y - 14;
                while taken[..n].iter().any(|t| (t.0 - x).abs() < t.2 + half + 2 && (t.1 - ty).abs() < 7) {
                    ty -= 7;
                }
                if n < taken.len() {
                    taken[n] = (x, ty, half);
                    n += 1;
                }
                shaded(name, x - half, ty, c);
            }
        }
    }

    /// Banners, messages, and a red edge when it is going badly.
    pub(crate) fn draw_feel(&self, run: &Run) {
        let (p, f) = (&run.p, &self.feel);
        let low = p.hp < p.max_hp * 0.25 && run.state != State::Dead;
        if low || f.hurt > 0 {
            let pulse = 45.0 + 35.0 * math::sin(self.t as f32 * 0.125);
            let a = (f.hurt as f32 * 12.0).max(if low { pulse } else { 0.0 });
            for i in 0..6 {
                rect(i, i, W - 2 * i, H - 2 * i, with_alpha(0xE02838FF, (a * (6 - i) as f32 / 6.0) as u8));
            }
        }
        if let Some((b, t)) = f.banner {
            let a = (t * 16).min((BANNER - t) * 10).clamp(0, 255) as u8;
            let mut s = StrBuf::<64>::new();
            let (name, tint) = match b {
                Banner::Boss(k) => (k.name(), 0xFF7068FF),
                Banner::Floor => {
                    use core::fmt::Write;
                    let t = run.tract();
                    let _ = match run.route.twist {
                        _ if t.depth == 0 => write!(s, "UNDER THE SKY"),
                        crate::gen::Twist::Plain if t.depth > LAST_FLOOR => write!(s, "LAYER {}, BELOW THE KING", t.depth),
                        crate::gen::Twist::Plain => write!(s, "LAYER {}", t.depth),
                        w => write!(s, "LAYER {}, {}", t.depth, w.text().0),
                    };
                    (if t.depth == 0 { t.place().name() } else { run.world.floor.den.name }, PAPER)
                }
            };
            let y = 38;
            // A band that thins out towards its ends.
            for (half, k) in [(170, 3), (130, 4), (90, 5)] {
                rectfill(W / 2 - half, y - 5, half * 2, if b == Banner::Floor { 27 } else { 18 }, with_alpha(0x0A0610FF, (a as i32 * k / 16) as u8));
            }
            font(FONT_8X8, 1);
            text_centered(name, W / 2 + 1, y + 1, with_alpha(0x140E1CFF, a));
            text_centered(name, W / 2, y, with_alpha(tint, a));
            font(FONT_MICRO, 1);
            text_centered(s.as_str(), W / 2, y + 13, with_alpha(0xC0B8CCFF, a));
        }
        if let Some(&(s, t)) = f.says.front() {
            let y = 72 - (t / 3).min(6);
            let (name, more) = match s {
                Say::Text(s) => (s, None),
                Say::Found(name) => (name, card_for(name)),
            };
            let w = text_width(name) + if more.is_some() { 11 } else { 0 };
            let what = more.map(|m| m.1.replace('\n', " "));
            // How much of it there is by now, and what that comes to.
            let sum = MODS.iter().find(|m| m.text().0 == name && run.p.fit(**m) > 0).map(|m| {
                let n = run.p.fit(*m);
                let all: Vec<String> = m.ladder(run.p.class).iter().map(|r| format!("{} {}", r.what, r.at[n as usize - 1])).collect();
                format!("LEVEL {n}:  {}", all.join("   "))
            });
            let wide = w.max(what.as_deref().map_or(0, text_width)).max(sum.as_deref().map_or(0, text_width)) + 10;
            let high = if sum.is_some() { 30 } else if what.is_some() { 21 } else { 12 };
            rectfill(W / 2 - wide / 2, y - 3, wide, high, 0x140E1CB0);
            let x = W / 2 - w / 2;
            if let Some((i, _)) = more {
                self.icon(i, x, y - 1, 1.0, WHITE_TINT);
            }
            shaded(name, x + w - text_width(name), y, GOLD);
            if let Some(what) = what {
                text_centered(&what, W / 2, y + 10, 0xC0B8CCFF);
            }
            if let Some(sum) = sum {
                text_centered(&sum, W / 2, y + 19, GOLD);
            }
        }
    }
}

/// Whether it means nothing to anyone but the player it happened to.
fn is_private(c: &Cue) -> bool {
    use Cue::*;
    matches!(c, Hurt | Level | Found(_) | Own(_) | Empty | Clink | Swap | Coin | Heal | Jump | Land | Dodge | Enter | Stone)
}

/// The picture of something by its name, and what it does.
fn card_for(name: &str) -> Option<(Icon, &'static str)> {
    let mods = MODS.iter().map(|m| (m.text(), Icon::Mod(*m)));
    let tools = TOOLS.iter().map(|t| (t.text(), Icon::Tool(*t)));
    let boons = BOONS.iter().map(|b| (b.text(), Icon::Boon(*b)));
    let relics = RELICS.iter().map(|r| (r.text(), Icon::Relic(*r)));
    mods.chain(tools).chain(boons).chain(relics).find(|c| c.0 .0 == name).map(|(t, i)| (i, t.1))
}
