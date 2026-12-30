//! The player: moving, striking, and each class's special.

use crate::cells::*;
use crate::sim::*;
use crate::specials::*;
use crate::world::*;

/// Ticks of rest that each dodge asks for.
const REST: i32 = 42;

/// What came of a tick's keys that can be heard.
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Did {
    pub jump: bool,
    pub dodge: bool,
    pub swing: bool,
}

/// How a body moves by the keys. Nothing in here changes the world, so it also
/// serves to look ahead: see `foresee.rs`.
impl Player {
    /// Timers and aim, from where the body was.
    pub(crate) fn heed(&mut self, inp: &Input, (mx, my): (f32, f32)) {
        let p = self;
        p.target = inp.aim;
        for t in [&mut p.dodge_wait, &mut p.special_wait, &mut p.safe, &mut p.flash, &mut p.want_jump, &mut p.coyote, &mut p.drop, &mut p.landed, &mut p.combo.1] {
            *t = (*t - 1).max(0);
        }
        if (p.swing.is_none() || p.class.shoots()) && p.step == 0 && p.dodge == 0 {
            if let Some((ax, ay)) = inp.aim {
                p.aim = (ay - my).atan2(ax - mx);
                p.a.face = if ax < mx { -1.0 } else { 1.0 };
            } else {
                if inp.walk != 0 {
                    p.a.face = inp.walk as f32;
                }
                let up = inp.down as i32 - (inp.jump_held && inp.walk == 0 && !p.a.ground) as i32;
                p.aim = (up as f32 * 0.9).atan2(1.0);
                if p.a.face < 0.0 {
                    p.aim = std::f32::consts::PI - p.aim;
                }
            }
        }
    }

    /// Walks, jumps and dodges.
    pub(crate) fn stride(&mut self, inp: &Input) -> Did {
        let (s, mut did) = (self.class.stats(), Did::default());
        let p = self;
        // Walking.
        let swimming = p.a.wet > p.a.w * p.a.h / 3;
        let slow = match p.class {
            _ if p.pour > 0 => 0.4,
            Class::Hammer if p.swing.is_some() && p.a.ground => 0.35,
            Class::Bow if p.swing.is_some() => 0.7,
            Class::Flail | Class::Mason if p.swing.is_some() => 0.8,
            _ => 1.0,
        };
        let top = s.speed * (0.4 + 0.6 * p.quick()) * p.status.pace() * if swimming { 0.6 } else { slow };
        let grip = if p.a.ground { 900.0 } else { 560.0 } * if p.owns(Relic::Tread) { 1.0 } else { p.a.grip() } * DT;
        let want = inp.walk as f32 * top;
        p.a.vx += (want - p.a.vx).clamp(-grip, grip);

        // Jumping: a little grace after leaving a ledge or pressing early.
        if inp.jump {
            p.want_jump = 8;
        }
        if p.a.ground {
            p.coyote = 7;
            p.air_jumps = s.air_jumps + p.has(Boon::Feather);
        }
        if inp.down && inp.jump && p.a.ground {
            p.drop = 9;
            p.want_jump = 0;
        }
        if inp.down && (p.a.ground || p.a.sink) && inp.walk == 0 {
            p.drop = p.drop.max(9);
        }
        let leap = 250.0;
        if p.want_jump > 0 && p.step == 0 && !p.quake {
            let mut jumped = true;
            if p.coyote > 0 {
                p.a.vy = -leap;
            } else if swimming {
                p.a.vy = -130.0;
            } else if p.a.wall != 0 {
                p.a.vy = -leap;
                p.a.vx = -p.a.wall as f32 * 105.0;
            } else if p.air_jumps > 0 {
                p.air_jumps -= 1;
                p.a.vy = -leap * 0.92;
            } else {
                jumped = false;
            }
            if jumped {
                (p.want_jump, p.coyote) = (0, 0);
                p.a.ground = false;
                did.jump = true;
            }
        }
        if !inp.jump_held && p.a.vy < -90.0 && !swimming {
            p.a.vy *= 0.82;
        }

        // Dodging: a dash that nothing hurts.
        if inp.dodge && p.dodge_wait <= REST * p.has(Boon::Dash) && p.dodge == 0 && p.step == 0 && !p.quake {
            p.dodge = 13;
            p.dodge_wait += REST;
            p.riposte = if p.has(Boon::Riposte) > 0 { 75 } else { 0 };
            p.pour = 0;
            p.safe = p.safe.max(14);
            p.swing = None;
            let d = if inp.walk != 0 { inp.walk as f32 } else { p.a.face };
            p.a.face = d;
            p.step_dir = (d, 0.0);
            did.dodge = true;
        }
        did
    }

    pub(crate) fn dash(&mut self) {
        if self.dodge > 0 {
            self.dodge -= 1;
            self.a.vx = self.step_dir.0 * 215.0;
        }
    }

    /// Falls, or goes on with a shadowstep or the like. `true` if it was one.
    pub(crate) fn sink_or_step(&mut self, inp: &Input, gravity: f32) -> bool {
        let p = self;
        let stepping = p.step > 0;
        if stepping {
            p.step -= 1;
            let v = if p.class == Class::Pick { 250.0 } else { 420.0 };
            (p.a.vx, p.a.vy) = (p.step_dir.0 * v, p.step_dir.1 * v);
            if p.step == 0 {
                p.a.vx *= 0.3;
                p.a.vy *= 0.3;
            }
        } else {
            // Slide down walls slowly while pressing into them.
            let sliding = p.a.wall != 0 && p.a.wall == inp.walk && p.a.vy > 45.0 && p.a.push.is_none();
            p.a.fall(gravity);
            if sliding {
                p.a.vy = p.a.vy.min(60.0);
            }
        }
        stepping
    }

    /// Goes where all that takes it.
    pub(crate) fn travel(&mut self, w: &World) {
        if self.drop == 0 {
            self.a.sink = false;
        } else if self.a.ground && self.a.over_platform(&w.grid) {
            self.a.sink = true;
        }
        self.a.go(w, self.drop > 0 || self.quake);
        self.walk_t += self.a.vx.abs() * DT;
    }

    /// Those specials that are moves of the whole body.
    pub(crate) fn throw_oneself(&mut self) {
        let tier = self.tier();
        let p = self;
        match p.class {
            Class::Dagger => {
                p.step = SHADOWSTEP[tier].ticks;
                p.safe = p.safe.max(p.step + 5);
            }
            Class::Pick => {
                p.step = DRILL[tier].0;
                p.safe = p.safe.max(p.step + 6);
            }
            Class::Hammer => {
                p.quake = true;
                p.safe = p.safe.max(10);
                p.a.vy = if p.a.ground { -190.0 } else { p.a.vy.max(120.0) };
                p.a.ground = false;
            }
            _ => return,
        }
        if p.step > 0 {
            p.step_dir = (p.aim.cos(), p.aim.sin());
        }
        p.swing = None;
    }

    /// Whether a special would come of the button now.
    pub(crate) fn has_special(&self) -> bool {
        self.special_wait == 0 && self.dodge == 0 && self.step == 0 && self.pour == 0 && (self.class.shoots() || self.swing.is_none_or(|w| w.t > 4))
    }

    /// Begins a blow with the weapon.
    pub(crate) fn begin_swing(&mut self, id: u32) {
        let combo = if self.combo.1 > 0 { (self.combo.0 + 1) % 3 } else { 0 };
        self.combo.0 = combo;
        let side = if combo % 2 == 0 { self.a.face } else { -self.a.face };
        self.swing = Some(Swing { t: 0, angle: self.aim, side, combo, id });
    }
}

impl Run {
    pub(crate) fn player(&mut self, inp: &Input) {
        if self.hanging(inp) {
            return;
        }
        self.upkeep(inp);
        self.wonders(inp);
        let did = self.p.stride(inp);
        if did.jump {
            self.cues.push(Cue::Jump);
        }
        if did.dodge {
            self.cues.push(Cue::Dodge);
            self.cast_shadow();
        }
        self.p.dash();

        self.deeds(inp);

        let stepping = self.p.sink_or_step(inp, self.world.floor.gravity());
        let p = &self.p;
        if p.step > 0 && p.class == Class::Pick {
            // Room for the head as well as for the drill.
            let ((x, y), (c, s)) = (p.a.mid(), p.step_dir);
            self.bore(x + c * 7.0, y + s * 7.0, 9.5, 3);
        }
        let p = &mut self.p;
        let (vy, was) = (p.a.vy, p.a.ground);
        let shoving = p.a.vx;
        p.travel(&self.world);
        if p.a.ground && !was && vy > 90.0 {
            p.landed = 8;
            self.cues.push(Cue::Land);
        }
        // Lean on whatever stands in the way.
        if let Some(b) = p.a.push {
            let (x, y) = p.a.mid();
            let v = self.world.velocity(b as usize).0;
            if (v * shoving.signum()) < 40.0 {
                self.world.shove(b as usize, x, y, shoving.signum() * 34.0, -6.0);
                self.world.budge(b as usize, shoving.signum());
            }
        }
        if self.p.quake && self.p.a.ground {
            self.p.quake = false;
            self.quake();
        }
        if self.p.step > 0 || stepping {
            self.cut_through();
        }
    }

    /// What goes on whether the player stands or hangs: coins, timers, aim.
    pub(crate) fn upkeep(&mut self, inp: &Input) {
        let from = self.p.a.mid();
        let coins = self.gather();
        self.p.a.settle(&mut self.world);
        if coins > 0 {
            self.p.gold += coins;
            self.cues.push(Cue::Coin);
        }
        self.p.heed(inp, from);
    }

    /// Blows, specials and tools.
    pub(crate) fn deeds(&mut self, inp: &Input) {
        let (p, stuck) = (&self.p, self.tricks.lance.is_some());
        if inp.special && stuck {
            self.recall();
        } else if inp.special && p.has_special() && !self.spear_out() {
            self.p.special_wait = self.p.special_cooldown();
            self.bleed_for_special();
            self.special(inp);
        }
        if inp.swap {
            self.swap_tool();
        }
        if inp.tool {
            self.use_tool();
        }
        if self.p.pour > 0 {
            self.pour();
        } else {
            self.blade(inp);
        }
    }

    /// Picks up the coins in reach.
    pub(crate) fn gather(&mut self) -> u32 {
        const REACH: i32 = 7;
        let (x0, y0) = self.p.a.cell();
        let mut n = 0;
        for y in y0 - 2..y0 + self.p.a.h + 5 {
            for x in x0 - REACH..x0 + self.p.a.w + REACH {
                if self.world.grid.mat(x, y) == COIN {
                    self.world.grid.set(x, y, 0);
                    n += 1;
                }
            }
        }
        n
    }

    pub(crate) fn special(&mut self, inp: &Input) {
        self.cues.push(Cue::Special);
        self.blows += 1;
        let p = &mut self.p;
        let tier = p.tier();
        let (x, y) = p.a.mid();
        let (c, s) = (p.aim.cos(), p.aim.sin());
        match p.class {
            Class::Sword => self.shots.push(Shot {
                kind: ShotKind::Crescent,
                x: x + c * 8.0,
                y: y + s * 8.0,
                vx: c * 300.0,
                vy: s * 300.0,
                life: CRESCENT[tier].life + 8 * p.fit(Mod::Long),
                id: self.blows,
                foe: false,
                dmg: CRESCENT[tier].dmg,
                by: self.party.seat,
            }),
            Class::Dagger | Class::Pick | Class::Hammer => p.throw_oneself(),
            Class::Spear => {
                p.swing = None;
                self.loose(ShotKind::Lance, self.p.aim - 0.03 * c.signum(), 430.0, THROW[tier].life, THROW[tier].dmg);
            }
            Class::Bow => {
                p.swing = None;
                let (tx, ty) = inp.aim.unwrap_or((x + c * 80.0, y + s * 80.0));
                self.rain(tx, ty);
            }
            Class::Staff => {
                p.swing = None;
                p.pour = POUR[tier].0;
            }
            Class::Flail => self.haul(),
            Class::Mason => self.raise_wall(inp),
        }
    }

    /// The hammer comes down.
    pub(crate) fn quake(&mut self) {
        let (x, _) = self.p.a.mid();
        let y = self.p.a.y + self.p.a.h as f32;
        let power = self.p.power();
        for d in [-20.0, 0.0, 20.0] {
            self.world.shatter(x + d, y + 6.0, 13.0, power, d * 3.0, -120.0);
        }
        self.mark(x, y, 0.0, 1.0);
        self.heave(x, y, 1.0);
        if self.p.tier() == 3 {
            self.tricks.after = Some((LATER, After::Quake(x, y)));
        }
    }

    /// Throws up what lies on the ground around a place, and hurts whoever
    /// stands there, `k` times as hard as a quake does.
    pub(crate) fn heave(&mut self, x: f32, y: f32, k: f32) {
        let q = &QUAKE[self.p.tier()];
        self.cues.push(Cue::Quake(x, y));
        self.freeze = 4;
        for s in 0..self.world.bodies.len() {
            let Some(b) = &self.world.bodies[s] else { continue };
            let (dx, dy) = (b.pose.x - x, b.pose.y - y);
            if dx.abs() < q.reach && dy.abs() < 34.0 {
                self.world.shove(s, x, y, dx.signum() * 90.0, -330.0 * (1.0 - dx.abs() / (q.reach * 1.3)));
                self.world.bodies[s].as_mut().unwrap().thrown = 90;
            }
        }
        for i in 0..self.mobs.len() {
            let (mx, my) = self.mobs[i].a.mid();
            let d = (mx - x).abs();
            if d < q.reach && (my - y).abs() < 34.0 {
                let k = k * (1.0 - d / (q.reach * 1.5));
                self.strike(i, q.dmg * k, (mx - x).signum() * 160.0 * k, -230.0 * k, true);
                self.daze(i, q.stun);
            }
        }
    }

    /// A shadowstep, or a drill, cuts everyone it passes through.
    pub(crate) fn cut_through(&mut self) {
        let id = self.blows;
        let (tier, pick) = (self.p.tier(), self.p.class == Class::Pick);
        let k = if pick { DRILL[tier].1 } else { SHADOWSTEP[tier].dmg };
        for i in 0..self.mobs.len() {
            if !self.mobs[i].was_hit(id) && self.mobs[i].a.overlaps(&self.p.a, 6.0) {
                self.mobs[i].note_hit(id);
                let killed = self.strike(i, k, self.p.step_dir.0 * 60.0, -40.0, true);
                if killed && self.p.class == Class::Dagger {
                    self.p.special_wait = 0;
                }
                if !pick {
                    self.daze(i, SHADOWSTEP[tier].daze);
                } else if tier > 1 {
                    self.daze(i, 40);
                }
                if !pick && tier > 1 {
                    self.afflict(i, Effect::Bleed, 180);
                }
            }
        }
        if self.p.step > 0 || tier < 3 {
            return;
        }
        // The end of it, at its best.
        let (x, y) = self.p.a.mid();
        if pick {
            return self.burst(x, y, 34.0, 1.6, Harm::Plain, None);
        }
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            if m.was_hit(id) && m.hp > 0.0 && (m.a.mid().0 - x).hypot(m.a.mid().1 - y) < 130.0 {
                self.cues.push(Cue::Stick(m.a.mid().0, m.a.mid().1));
                if self.strike(i, PARTING, self.p.step_dir.0 * 40.0, -30.0, true) {
                    self.p.special_wait = 0;
                }
            }
        }
    }

    /// Leaves a foe standing for `n` ticks. Bosses and the heavy shrug most of
    /// that off.
    pub(crate) fn daze(&mut self, i: usize, n: i32) {
        let m = &mut self.mobs[i];
        let n = if m.kind.is_boss() { 0 } else if m.heavy() { n / 3 } else { n };
        m.stun = m.stun.max(n);
    }

    /// Starts, advances and lands blows with the weapon.
    pub(crate) fn blade(&mut self, inp: &Input) {
        let (windup, swing, recover) = self.p.timing();
        let p = &mut self.p;
        if p.dodge > 0 || p.step > 0 || p.quake {
            return;
        }
        match p.class {
            Class::Flail => return self.whirl(inp),
            Class::Mason => return self.heave_block(inp),
            _ => {}
        }
        if p.class == Class::Spear && self.spear_out() {
            // Reaching for a spear that is stuck brings it back.
            if inp.attack && self.tricks.lance.as_ref().is_some_and(|l| l.t > 24) {
                self.recall();
            }
            return;
        }
        let p = &mut self.p;
        if p.swing.is_none() && inp.attack {
            self.blows += 1;
            p.begin_swing(self.blows);
        }
        let Some(mut sw) = p.swing else { return };
        sw.t += 1;
        if p.class.shoots() {
            return self.draw_shot(inp, sw, (windup, swing + recover));
        }
        p.swing = Some(sw);
        if sw.t == windup {
            self.cues.push(Cue::Swing);
            // A small lunge into the blow.
            if p.a.ground {
                p.a.vx += sw.angle.cos() * 60.0;
            }
        }
        if sw.t >= windup && sw.t < windup + swing {
            self.land_blow(&sw, 1.0);
        }
        if sw.t == windup + swing / 2 {
            self.bite(&sw);
            self.fork(&sw);
            self.echo(&sw);
        }
        if sw.t >= windup + swing + recover {
            self.p.combo.1 = 24;
            self.p.swing = None;
        }
    }

    /// Draws a bow or raises a staff, and lets go: at once when it is full,
    /// or early, and weaker, when the button is.
    fn draw_shot(&mut self, inp: &Input, mut sw: Swing, (windup, rest): (i32, i32)) {
        if sw.t <= windup {
            sw.angle = self.p.aim;
            let early = !inp.attack && self.p.class == Class::Bow && sw.t * 3 > windup;
            if sw.t == windup || early {
                let draw = sw.t as f32 / windup as f32;
                self.cues.push(if self.p.class == Class::Bow { Cue::Swing } else { Cue::Cast(self.p.element) });
                self.fire(sw.angle, draw, 1.0);
                self.echo(&sw);
                sw.t = windup;
            }
        }
        self.p.swing = (sw.t < windup + rest).then_some(sw);
    }

    /// The ghost of a blow repeats it from where the player now stands.
    pub(crate) fn haunt(&mut self, sw: &Swing) {
        let k = self.ghostly();
        self.cues.push(Cue::Echo(*sw));
        match self.p.class {
            Class::Flail => return self.haunt_flail(sw, k),
            Class::Mason => return self.haunt_mason(sw, k),
            _ => {}
        }
        if self.p.class.shoots() {
            return self.fire(sw.angle, 1.0, k);
        }
        self.blows += 1;
        self.land_blow(&Swing { id: self.blows, ..*sw }, k);
    }

    /// Small flying cuts that come off a forked blade.
    pub(crate) fn fork(&mut self, sw: &Swing) {
        let n = self.p.fit(Mod::Forked);
        for i in 0..n {
            let a = sw.angle + (i as f32 - (n - 1) as f32 / 2.0) * 0.3;
            self.loose(ShotKind::Sliver, a, 260.0, 20, 0.35);
        }
    }

    /// Hurts the foes inside the arc, for `k` times the usual.
    pub(crate) fn land_blow(&mut self, sw: &Swing, k: f32) {
        self.land_within(sw, k, self.p.reach(), self.p.class.stats().arc);
    }

    /// The same, for a blow that reaches less far than others, or round more.
    pub(crate) fn land_within(&mut self, sw: &Swing, k: f32, reach: f32, arc: f32) {
        let s = self.p.class.stats();
        let shove = s.shove * (1.0 + 0.35 * self.p.fit(Mod::Heavy) as f32);
        let (x, y) = self.p.a.mid();
        for i in 0..self.mobs.len() {
            let m = &self.mobs[i];
            if m.was_hit(sw.id) {
                continue;
            }
            let (mx, my) = m.a.mid();
            let (dx, dy) = (mx - x, my - y);
            let size = (m.a.w.min(m.a.h)) as f32 / 2.0;
            let d = dx.hypot(dy);
            let off = angle_between(dy.atan2(dx), sw.angle);
            if d > reach + size + 3.0 || (off > arc && d > size + 6.0) || !self.clear_line(x, y, mx, my) {
                continue;
            }
            self.mobs[i].note_hit(sw.id);
            let third = if sw.combo == 2 { 1.5 } else { 1.0 } * k;
            let push = shove * 0.6 * third;
            let (c, si) = (sw.angle.cos(), sw.angle.sin());
            self.strike(i, third, c * push, si * push * 0.5 - 50.0, true);
        }
        // Shots can be batted back, the way the blow goes.
        let (c, si) = (sw.angle.cos(), sw.angle.sin());
        let near = |t: &Shot| t.foe && t.id & BACK == 0 && (t.x - x).hypot(t.y - y) <= reach.min(30.0) + 3.0;
        self.shots.retain(|t| !(near(t) && t.id & STUCK != 0));
        for t in self.shots.iter_mut().filter(|t| near(t)) {
            let v = (t.vx.hypot(t.vy) * 1.2).max(180.0);
            (t.vx, t.vy) = (c * v, si * v);
            t.id |= BACK;
            t.life = t.life.max(70);
        }
    }

    /// The weapon's effect on the world, once per blow.
    pub(crate) fn bite(&mut self, sw: &Swing) {
        let s = self.p.class.stats();
        let power = self.p.power();
        let reach = self.p.reach();
        let shove = s.shove * (1.0 + worth::BREAKER * self.p.has(Boon::Breaker) as f32 + 0.35 * self.p.fit(Mod::Heavy) as f32) * if sw.combo == 2 { 1.3 } else { 1.0 };
        let (x, y) = self.p.a.mid();
        let (c, si) = (sw.angle.cos(), sw.angle.sin());
        self.attract(x + c * reach, y + si * reach);
        // Bodies in reach get thrown.
        let mut hit: Vec<u8> = Vec::new();
        let mut touch = None;
        for k in -2..=2 {
            let a = sw.angle + k as f32 * s.arc * 0.35;
            let (c, si) = (a.cos(), a.sin());
            for r in 3..=reach as i32 {
                let (bx, by) = (x + c * r as f32, y + si * r as f32);
                match self.world.grid.kind(bx.floor() as i32, by.floor() as i32) {
                    Kind::Body => {
                        let b = self.world.grid.body(bx.floor() as i32, by.floor() as i32).unwrap();
                        if !hit.contains(&b) {
                            hit.push(b);
                            self.world.shove(b as usize, bx, by, c * shove, si * shove - shove * 0.25);
                            if let Some(b) = &mut self.world.bodies[b as usize] {
                                b.thrown = 90;
                            }
                        }
                    }
                    Kind::Solid if !is_platform(self.world.grid.mat(bx.floor() as i32, by.floor() as i32)) => {}
                    _ => continue,
                }
                if k == 0 && touch.is_none() {
                    touch = Some((bx, by));
                }
                break;
            }
        }
        let mut broken = 0;
        match self.p.class {
            Class::Hammer => {
                // Cracks whatever it meets first, or whatever it swings through.
                let (tx, ty) = touch.unwrap_or((x + c * reach * 0.8, y + si * reach * 0.8));
                broken = self.world.shatter(tx + c * 5.0, ty + si * 5.0, 12.0 + 2.0 * (sw.combo == 2) as i32 as f32, power, c * 60.0, si * 60.0 - 40.0);
            }
            Class::Pick => {
                // Bites a round hole, a little lower each time it meets a wall.
                let (tx, ty) = touch.unwrap_or((x + c * reach * 0.8, y + si * reach * 0.8));
                broken = self.bore(tx + c * 3.0, ty + si * 3.0, 9.0, power);
                if si.abs() < 0.5 && broken > 0 {
                    // Level with the feet and clear of the head, to walk through.
                    let feet = self.p.a.y + self.p.a.h as f32;
                    for up in [6.0, 14.0] {
                        broken += self.bore(tx + c * 3.0, feet - up, 6.5, power);
                    }
                }
            }
            _ => {
                // One clean line, tilted a little further on each blow.
                let a = sw.angle + sw.side * 0.12;
                let (c, si) = (a.cos(), a.sin());
                let far = reach + 3.0;
                let mut r = 4.0;
                // A blade sticks in a living tree: it takes a few blows.
                let mut wood = 0;
                while r < far && wood < 12 {
                    let (bx, by) = (x + c * r, y + si * r);
                    for w in [-0.5, 0.5] {
                        wood += (self.world.grid.mat((bx - si * w).floor() as i32, (by + c * w).floor() as i32) == TRUNK) as i32;
                        broken += self.world.break_at((bx - si * w).floor() as i32, (by + c * w).floor() as i32, power, c * 40.0, si * 40.0 - 30.0) as u32;
                    }
                    r += 0.7;
                }
                if self.p.class == Class::Dagger {
                    if let Some((tx, ty)) = touch {
                        broken += self.world.carve(tx + c * 2.0, ty + si * 2.0, 2.4, power, c * 30.0, -30.0);
                    }
                }
                if broken > 3 {
                    self.world.fx.push(Fx::Crack(x + c * far, y + si * far, broken));
                }
            }
        }
        if (broken > 0 || !hit.is_empty()) && self.p.class == Class::Hammer {
            self.freeze = 3;
        }
        let (tx, ty) = touch.unwrap_or((x + c * reach, y + si * reach));
        self.mark(tx, ty, c, si);
    }

    /// Whether nothing solid lies between two points.
    pub(crate) fn clear_line(&self, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
        let n = ((x1 - x0).abs().max((y1 - y0).abs()) / 2.0).ceil().max(1.0);
        (1..n as i32).all(|i| {
            let t = i as f32 / n;
            let m = self.world.grid.mat((x0 + (x1 - x0) * t).floor() as i32, (y0 + (y1 - y0) * t).floor() as i32);
            info(m).kind != Kind::Solid || is_platform(m)
        })
    }
}
