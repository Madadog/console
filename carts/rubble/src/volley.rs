//! What the player lets fly: arrows, the spear, bolts, flasks and the like.
//! They share the foes' `Shot`, with `dmg` as a share of the weapon's damage.

use crate::cells::*;
use crate::sim::*;
use crate::specials::*;
use crate::world::*;

/// Ticks the spear stays where it stuck before it comes back by itself.
const STAY: i32 = 420;
/// How far its point goes in.
const DEEP: f32 = 3.0;

impl Element {
    pub fn harm(self) -> Harm {
        match self {
            Element::Fire => Harm::Fire,
            Element::Frost => Harm::Frost,
            Element::Acid => Harm::Acid,
            Element::Sand => Harm::Plain,
        }
    }
    pub fn next(self) -> Element {
        ELEMENTS[(self as usize + 1) % ELEMENTS.len()]
    }
    pub fn name(self) -> &'static str {
        ["FIRE", "FROST", "ACID", "SAND"][self as usize]
    }
}

/// How hard a shot is pulled down.
pub(crate) fn weight(k: ShotKind) -> f32 {
    match k {
        ShotKind::Arrow | ShotKind::FireArrow => 260.0,
        ShotKind::Lance => 60.0,
        ShotKind::Bolt(Element::Sand | Element::Acid) => 240.0,
        ShotKind::Bolt(Element::Fire) => 60.0,
        ShotKind::Flask(_) => 480.0,
        _ => 0.0,
    }
}

/// The angle at which something thrown at `v`, and pulled down by `g`, comes
/// down at an offset of (`dx`, `dy`); half way up if it can't get there.
pub(crate) fn lob(dx: f32, dy: f32, v: f32, g: f32) -> f32 {
    let (d, up, vv) = (dx.abs().max(1.0), -dy, v * v);
    let root = vv * vv - g * (g * d * d + 2.0 * up * vv);
    let rise = if root < 0.0 { 1.0 } else { (vv - root.sqrt()) / (g * d) };
    (-rise).atan2(dx.signum())
}

impl Run {
    /// The angle for a throw to come down where the player points, or just
    /// along their aim if they don't.
    pub(crate) fn throw_angle(&self, v: f32, g: f32) -> f32 {
        let (x, y) = self.p.a.mid();
        match self.p.target {
            Some((tx, ty)) => lob(tx - x, ty - y, v, g),
            None => self.p.aim - 0.25 * self.p.aim.cos(),
        }
    }

    /// Lets a shot go from the player's hand; `k` times the weapon's damage.
    pub(crate) fn loose(&mut self, kind: ShotKind, angle: f32, speed: f32, life: i32, k: f32) {
        self.blows += 1;
        let (x, y) = self.p.a.mid();
        let (c, s) = (angle.cos(), angle.sin());
        self.shots.push(Shot { kind, x: x + c * 4.0, y: y - 1.0 + s * 4.0, vx: c * speed, vy: s * speed, life, id: self.blows, foe: false, dmg: k, by: self.party.seat });
    }

    /// Shoots with a bow or a staff, drawn by `draw` out of 1.
    pub(crate) fn fire(&mut self, mut angle: f32, draw: f32, k: f32) {
        let long = 1.0 + fitted::LONG * self.p.fit(Mod::Long) as f32;
        let (kind, speed, life) = match self.p.class {
            Class::Bow => (if self.p.fit(Mod::Flaming) > 0 { ShotKind::FireArrow } else { ShotKind::Arrow }, (170.0 + 230.0 * draw) * long, 150),
            _ => {
                let e = self.p.element;
                let v = match e {
                    Element::Fire => 250.0,
                    Element::Frost => 290.0,
                    Element::Acid | Element::Sand => 240.0,
                };
                // Wet and heavy things have to be lobbed.
                let kind = ShotKind::Bolt(e);
                if weight(kind) > 100.0 && self.p.pour == 0 && k > 0.9 {
                    angle = self.throw_angle(v * long, weight(kind));
                }
                (kind, v * long, 90)
            }
        };
        self.loose(kind, angle, speed, life, k * (0.35 + 0.65 * draw));
        for i in 0..self.p.fit(Mod::Forked) {
            let side = if i % 2 == 0 { 1.0 } else { -1.0 } * (1 + i / 2) as f32;
            self.loose(kind, angle + side * 0.13, speed * 0.95, life, k * 0.4 * draw);
        }
    }

    /// Moves one of the player's shots a quarter of a tick; `first` in the
    /// first quarter. Returns whether it is gone.
    pub(crate) fn fly_ours(&mut self, s: &mut Shot, first: bool, part: f32) -> bool {
        s.vy += weight(s.kind) * part;
        let (back_x, back_y) = (s.x - s.vx * part, s.y - s.vy * part);
        let (cx, cy) = (s.x.floor() as i32, s.y.floor() as i32);
        let v = s.vx.hypot(s.vy).max(1.0);
        let (c, si) = (s.vx / v, s.vy / v);
        let m = self.world.grid.mat(cx, cy);
        let kind = info(m).kind;
        let spent = s.life <= 0;
        match s.kind {
            ShotKind::Crescent => {
                let k = &CRESCENT[self.p.tier()];
                return self.crescent(s, k.half, k.keep) || spent;
            }
            ShotKind::Sliver => return self.crescent(s, 4, 1.0) || spent,
            ShotKind::Shade => {
                self.pierce(s, 5.0, s.dmg, 0);
                return spent || kind == Kind::Solid && !is_platform(m);
            }
            ShotKind::Borer => {
                if first {
                    self.bore(s.x, s.y, 9.0, 3);
                    self.pierce(s, 9.0, 0.25, 6);
                }
                return spent || m == BEDROCK || kind == Kind::Solid && info(m).hard > 3;
            }
            ShotKind::Recall => {
                let (px, py) = self.p.a.mid();
                let (dx, dy) = (px - s.x, py - s.y);
                let d = dx.hypot(dy).max(1.0);
                (s.vx, s.vy) = (dx / d * 460.0, dy / d * 460.0);
                s.life = 60;
                self.pierce(s, 4.0, s.dmg, 0);
                if d < 8.0 {
                    self.cues.push(Cue::Clink);
                    return true;
                }
                return false;
            }
            ShotKind::Lance => {
                self.world.cut_at(cx, cy);
                return self.fly_lance(s, back_x, back_y, spent);
            }
            _ => {}
        }
        // Arrows and the like part chains.
        if !matches!(s.kind, ShotKind::Flask(_)) {
            self.world.cut_at(cx, cy);
        }
        // A flame on the way lights an arrow, and a lit one lights what burns.
        if s.kind == ShotKind::Arrow && (matches!(m, FIRE | EMBER | LAVA) || first && self.torches.iter().any(|t| (t.0 as f32 - s.x).hypot(t.1 as f32 - 3.0 - s.y) < 7.0)) {
            s.kind = ShotKind::FireArrow;
        }
        let hot = matches!(s.kind, ShotKind::FireArrow | ShotKind::Bolt(Element::Fire));
        if hot && info(m).burn > 0 && kind != Kind::Body {
            self.ignite(s.x, s.y, 3.0, 2);
        }
        // Whoever is in the way.
        if let Some(i) = self.met(s, 2.0) {
            if let ShotKind::Flask(t) = s.kind {
                self.smash(t, back_x, back_y, Some(i));
                return true;
            }
            self.mobs[i].note_hit(s.id);
            self.shot_hits(s, i, c, si);
            self.mark(s.x, s.y, c, si);
            // Long ones go on through, with less behind them.
            if self.p.fit(Mod::Long) > 0 && s.dmg > 0.3 {
                s.dmg *= fitted::through(self.p.fit(Mod::Long));
                return false;
            }
            return true;
        }
        let thin = is_platform(m) || matches!(m, WEB | VINE);
        if m == CHAIN || matches!(m, WEB | VINE) {
            // Cut clean through.
            for d in -1..=1 {
                self.world.break_at(cx, cy + d, 1, c * 30.0, 0.0);
            }
            return false;
        }
        let stop = match kind {
            Kind::Solid => !thin,
            Kind::Powder | Kind::Body => true,
            Kind::Liquid => !matches!(s.kind, ShotKind::Arrow | ShotKind::FireArrow),
            _ => false,
        };
        if kind == Kind::Liquid && !stop {
            s.vx *= 0.96;
            s.vy *= 0.96;
            if s.kind == ShotKind::FireArrow && m == WATER {
                s.kind = ShotKind::Arrow;
            }
        }
        if !stop && !spent {
            return false;
        }
        if let ShotKind::Flask(t) = s.kind {
            self.smash(t, back_x, back_y, None);
            return true;
        }
        if stop {
            self.shot_lands(s, (cx, cy), (back_x, back_y), (c, si), kind);
        }
        true
    }

    /// The foe a shot is touching, that it has not hit yet.
    fn met(&self, s: &Shot, r: f32) -> Option<usize> {
        self.mobs.iter().position(|m| {
            let a = &m.a;
            !m.was_hit(s.id) && m.hp > 0.0 && s.x > a.x - r && s.y > a.y - r && s.x < a.x + a.w as f32 + r && s.y < a.y + a.h as f32 + r
        })
    }

    /// Hits everyone a shot passes through: once each, or every `again` ticks.
    fn pierce(&mut self, s: &Shot, r: f32, k: f32, again: i32) {
        if again > 0 && s.life % again == 0 {
            for m in &mut self.mobs {
                for h in m.hit_by.iter_mut().filter(|h| **h == s.id) {
                    *h = 0;
                }
            }
        }
        while let Some(i) = self.met(s, r) {
            self.mobs[i].note_hit(s.id);
            self.strike(i, k, s.vx * 0.2, -30.0, true);
        }
    }

    fn shot_hits(&mut self, s: &Shot, i: usize, c: f32, si: f32) {
        let push = self.p.class.stats().shove;
        let (kvx, kvy) = (c * push, si * push * 0.4 - 40.0);
        match s.kind {
            ShotKind::Bolt(e) => {
                let heft = if e == Element::Sand { 1.25 } else { 1.0 };
                self.smite(i, s.dmg * heft, kvx * heft * heft, kvy, true, e.harm());
                match e {
                    Element::Fire => self.afflict(i, Effect::Burn, 130),
                    Element::Frost => self.afflict(i, Effect::Chill, 80),
                    _ => {}
                }
                self.splatter(e, s.x - c * 3.0, s.y - si * 3.0, 0.7);
            }
            k => {
                let lit = k == ShotKind::FireArrow;
                self.smite(i, s.dmg, kvx, kvy, true, if lit { Harm::Fire } else { Harm::Plain });
                if lit {
                    self.afflict(i, Effect::Burn, 150);
                }
            }
        }
    }

    /// A shot meets something that is not alive.
    fn shot_lands(&mut self, s: &Shot, (cx, cy): (i32, i32), (bx, by): (f32, f32), (c, si): (f32, f32), kind: Kind) {
        if let Some(b) = self.world.grid.body(cx, cy) {
            let v = self.p.class.stats().shove * (1.0 + 0.35 * self.p.fit(Mod::Heavy) as f32);
            self.world.shove(b as usize, s.x, s.y, c * v, si * v - 30.0);
            if let Some(b) = &mut self.world.bodies[b as usize] {
                b.thrown = 90;
            }
            // Enough to crack an urn, a pane or a keg.
            self.world.carve(s.x, s.y, 1.6, self.p.power(), c * 20.0, -20.0);
        }
        match s.kind {
            ShotKind::Bolt(e) => self.splatter(e, bx, by, 1.0),
            k => {
                if k == ShotKind::FireArrow {
                    self.ignite(s.x, s.y, 4.0, 5);
                }
                if matches!(kind, Kind::Solid | Kind::Body) {
                    self.leave_arrow(s.x, s.y, si.atan2(c));
                }
            }
        }
        self.cues.push(Cue::Stick(s.x, s.y));
        self.mark(s.x, s.y, c, si);
    }

    /// Leaves an element's real stuff where a bolt of it ends.
    fn splatter(&mut self, e: Element, x: f32, y: f32, k: f32) {
        self.cues.push(Cue::Burst(x, y, 9.0, e.harm()));
        let n = |v: f32| (v * k) as u32;
        match e {
            Element::Fire => {
                self.ignite(x, y, 5.0, n(8.0) as i32);
                self.world.spray(x, y, FIRE, n(5.0), 60.0);
            }
            Element::Frost => {
                self.world.freeze(x, y, 11.0 * k);
                self.world.spray(x, y, SNOW, n(5.0), 60.0);
            }
            Element::Acid => self.world.spray(x, y, ACID, n(9.0), 60.0),
            Element::Sand => self.world.spray(x, y, SAND, n(16.0), 60.0),
        }
    }

    /// One tick of a staff's stream.
    pub(crate) fn pour(&mut self) {
        let p = &mut self.p;
        let tier = p.tier();
        p.pour -= 1;
        let e = p.element;
        let (x, y) = p.a.mid();
        let a = p.aim;
        if p.pour == 0 {
            p.element = e.next();
        }
        let (long, far, k) = POUR[tier];
        if tier == 3 && p.pour == long / 2 {
            // The next one follows at once.
            p.element = e.next();
            self.cues.push(Cue::Cast(p.element));
        }
        let m = [FIRE, SNOW, ACID, SAND][e as usize];
        for _ in 0..[6, 3, 4, 7][e as usize] {
            let r = self.world.grid.rand();
            let (da, v) = (((r & 255) as f32 / 127.5 - 1.0) * 0.16, 190.0 + (r >> 8 & 63) as f32);
            let (c, s) = ((a + da).cos(), (a + da).sin());
            self.world.throw((x + c * 9.0) as i32, (y + s * 9.0) as i32, cell(m, (r >> 16) as u8 & 15), c * v, s * v - 25.0);
        }
        // The stream itself knocks foes about.
        if self.p.pour % 6 == 0 {
            for i in 0..self.mobs.len() {
                let (mx, my) = self.mobs[i].a.mid();
                let d = (mx - x).hypot(my - y);
                if d < far && (d < 14.0 || angle_between((my - y).atan2(mx - x), a) < 0.3) && self.clear_line(x, y, mx, my) {
                    self.smite(i, k, a.cos() * 60.0, a.sin() * 30.0 - 10.0, true, e.harm());
                    match e {
                        Element::Fire => self.afflict(i, Effect::Burn, 120),
                        Element::Frost => self.afflict(i, Effect::Chill, 60),
                        _ => {}
                    }
                }
            }
            if e == Element::Frost {
                for d in [24.0, 44.0, 64.0] {
                    self.world.freeze(x + a.cos() * d, y + a.sin() * d + 4.0, 11.0);
                }
            }
        }
    }

    /// Arrows fall around where the player aims.
    pub(crate) fn rain(&mut self, tx: f32, ty: f32) {
        self.volley(tx, ty);
        if self.p.tier() == 3 {
            self.tricks.after = Some((LATER, After::Rain(tx, ty)));
        }
    }

    /// One shower of them.
    pub(crate) fn volley(&mut self, tx: f32, ty: f32) {
        let tier = self.p.tier();
        let (n, wide) = RAIN[tier];
        // From as high above as there is room, so that it works indoors.
        let mut top = ty.floor() as i32;
        while top > ty as i32 - 96 && matches!(self.world.grid.kind(tx as i32, top - 1), Kind::Empty | Kind::Gas | Kind::Liquid) {
            top -= 1;
        }
        let lit = self.p.fit(Mod::Flaming) > 0;
        for i in 0..n + 2 * self.p.fit(Mod::Forked) {
            self.blows += 1;
            let r = self.rng.next() >> 3;
            let x = tx + (r % wide) as f32 - wide as f32 / 2.0;
            let kind = if lit || tier > 1 && i % 2 == 1 { ShotKind::FireArrow } else { ShotKind::Arrow };
            // Later ones start further up in time, not in space.
            let wait = i as f32 * 0.05;
            if self.world.grid.kind(x as i32, top + 1) == Kind::Solid {
                continue;
            }
            self.shots.push(Shot { kind, x, y: top as f32 + 1.0, vx: 0.0, vy: 150.0 / (1.0 + wait * 4.0), life: 150, id: self.blows, foe: false, dmg: 0.75, by: self.party.seat });
        }
    }

    // --------------------------------------------------------------- the spear

    /// Whether the spear is out of the hand.
    pub fn spear_out(&self) -> bool {
        self.tricks.lance.is_some() || self.shots.iter().any(|s| matches!(s.kind, ShotKind::Lance | ShotKind::Recall))
    }

    /// Calls the spear back, if it is stuck somewhere.
    pub(crate) fn recall(&mut self) -> bool {
        let Some(l) = self.tricks.lance.take() else { return false };
        let tier = self.p.tier();
        if tier == 3 && l.id > 0 {
            // Whoever it holds comes along.
            let (px, py) = self.p.a.mid();
            for m in self.mobs.iter_mut().filter(|m| m.was_hit(l.id) && !m.heavy()) {
                let (mx, my) = m.a.mid();
                if (mx - l.x).hypot(my - l.y) < 26.0 {
                    let (dx, dy) = (px - mx, py - my);
                    let d = dx.hypot(dy).max(1.0);
                    let v = (d * 1.1).min(220.0);
                    (m.a.vx, m.a.vy, m.a.ground) = (dx / d * v, dy / d * v - 90.0, false);
                    m.stun = m.stun.max(40);
                }
            }
        }
        self.blows += 1;
        self.shots.push(Shot { kind: ShotKind::Recall, x: l.x, y: l.y, vx: 0.0, vy: 0.0, life: 60, id: self.blows, foe: false, dmg: THROW[tier].back, by: self.party.seat });
        true
    }

    fn fly_lance(&mut self, s: &mut Shot, bx: f32, by: f32, spent: bool) -> bool {
        let (cx, cy) = (s.x.floor() as i32, s.y.floor() as i32);
        let v = s.vx.hypot(s.vy).max(1.0);
        let (c, si) = (s.vx / v, s.vy / v);
        let back = |run: &mut Run| {
            run.tricks.lance = Some(Lance { x: bx, y: by, a: 0.0, t: 0, id: 0, hold: Hold::Wall, body: None });
            run.recall()
        };
        // At first it only takes one along.
        let laden = |run: &Run| run.p.tier() == 0 && run.mobs.iter().any(|m| m.was_hit(s.id));
        while let Some(i) = self.met(s, 3.0).filter(|_| !laden(self)) {
            self.mobs[i].note_hit(s.id);
            self.strike(i, s.dmg, c * 200.0, -20.0, true);
            self.mark(s.x, s.y, c, si);
            if self.mobs[i].heavy() && self.mobs[i].hp > 0.0 {
                return back(self);
            }
        }
        // Whoever was hit goes along.
        for m in self.mobs.iter_mut().filter(|m| m.was_hit(s.id) && !m.heavy()) {
            (m.a.vx, m.a.vy) = (s.vx * 0.9, s.vy * 0.9);
            m.stun = m.stun.max(6);
        }
        let m = self.world.grid.mat(cx, cy);
        match info(m).kind {
            Kind::Body => {
                let b = self.world.grid.body(cx, cy).unwrap() as usize;
                let light = self.world.mass(b) < 4.0;
                let (vx, vy) = self.world.velocity(b);
                // Light ones are carried along, and it sticks in heavy ones.
                self.world.shove(b, s.x, s.y, s.vx * 0.5 - vx, s.vy * 0.5 - vy - 20.0);
                if let Some(b) = &mut self.world.bodies[b] {
                    b.thrown = 90;
                }
                self.world.break_at(cx, cy, 1, 0.0, 0.0);
                if light {
                    return false;
                }
                self.stick(s, bx, by, c, si) || back(self)
            }
            Kind::Solid if !is_platform(m) => {
                self.stick(s, bx, by, c, si) || back(self)
            }
            Kind::Solid => {
                self.world.break_at(cx, cy, 1, c * 30.0, 0.0);
                false
            }
            _ if spent => back(self),
            _ => false,
        }
    }

    /// The spear bites into what it hit, and stays there as it came. Returns
    /// whether it holds.
    fn stick(&mut self, s: &Shot, x: f32, y: f32, c: f32, si: f32) -> bool {
        let (x, y, a) = (x + c * DEEP, y + si * DEEP, si.atan2(c));
        let Some(hold) = self.world.hold_at(x, y, a) else { return false };
        self.cues.push(Cue::Stick(x, y));
        self.mark(s.x, s.y, c, si);
        // A body it drove against the wall stays there.
        let own = if let Hold::Body { slot, .. } = hold { Some(slot as u8) } else { None };
        let body = (2..22).find_map(|i| self.world.grid.body((x - c * i as f32) as i32, (y - si * i as f32) as i32)).filter(|b| Some(*b) != own);
        self.tricks.lance = Some(Lance { x, y, a, t: 0, id: s.id, hold, body });
        true
    }

    /// Holds what the stuck spear pins, and brings it back in the end.
    pub(crate) fn hold_lance(&mut self) {
        let Some(l) = &mut self.tricks.lance else { return };
        l.t += 1;
        if l.t < THROW[self.p.tier()].pin {
            for m in self.mobs.iter_mut().filter(|m| m.was_hit(l.id) && !m.heavy()) {
                let (mx, my) = m.a.mid();
                if (mx - l.x).hypot(my - l.y) < 26.0 {
                    m.stun = m.stun.max(4);
                    (m.a.vx, m.a.vy) = (0.0, -10.0);
                }
            }
        }
        // It comes back by itself when what it is in breaks up.
        (l.x, l.y, l.a) = self.world.follow(&l.hold, (l.x, l.y, l.a));
        let Some(hold) = self.world.still_holds(&l.hold, (l.x, l.y, l.a)) else {
            self.recall();
            return;
        };
        l.hold = hold;
        if let Some(b) = l.body {
            let b = b as usize;
            let (vx, vy) = self.world.velocity(b);
            match self.world.bodies[b].as_ref().map(|b| (b.pose, b.pull())) {
                Some((p, pull)) if (p.x - l.x).hypot(p.y - l.y) < 40.0 => self.world.shove(b, p.x, p.y, -vx, -vy - GRAVITY * DT * pull),
                _ => l.body = None,
            }
        }
        let far = (self.p.a.mid().0 - l.x).hypot(self.p.a.mid().1 - l.y) > 240.0;
        if l.t > STAY || far {
            self.recall();
        }
    }
}
