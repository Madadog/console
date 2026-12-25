//! Marks: what makes one elite different from the next. Past the first
//! floor every elite has one, and shows it.

use super::*;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mark {
    Swift,
    Shelled,
    Volatile,
    Mending,
    Teeming,
    Storming,
    Numbing,
    Undying,
}

pub const NMARKS: usize = 8;
pub const MARKS: [Mark; NMARKS] = [
    Mark::Swift,
    Mark::Shelled,
    Mark::Volatile,
    Mark::Mending,
    Mark::Teeming,
    Mark::Storming,
    Mark::Numbing,
    Mark::Undying,
];

/// How far a mending elite's care reaches, and a numbing one's chill.
pub const MEND_R: f32 = 84.0;
pub const NUMB_R: f32 = 58.0;
/// How fast you walk beside a numbing elite.
pub const NUMB_SLOW: f32 = 0.7;
/// How long a shell takes to grow back once nothing hits it.
const SHELL_BACK: f32 = 5.0;

impl Mark {
    pub fn name(self) -> &'static str {
        ["SWIFT", "SHELLED", "VOLATILE", "MENDING", "TEEMING", "STORMING", "NUMBING", "UNDYING"][self as usize]
    }
    pub fn desc(self) -> &'static str {
        [
            "It moves and strikes a third faster.",
            "A shell takes the first blows, and grows back thinner.",
            "Where it dies, the floor goes up a moment later.",
            "It heals the common foes around it.",
            "Half dead, it calls out a brood.",
            "It sheds shots at you, whatever else it does.",
            "Near it, you walk slower.",
            "It gets up again, once.",
        ][self as usize]
    }
}

impl Sim {
    /// Give a new elite its mark, and what comes with it.
    pub(super) fn mark(&mut self, e: &mut Enemy) {
        let m = MARKS[self.rng.range(0, NMARKS as i32) as usize];
        // What sits still gets nothing from speed.
        let m = if m == Mark::Swift && e.kind == Kind::Hive { Mark::Shelled } else { m };
        e.mark = Some(m);
        e.mark_t = self.rng.span(0.8, 2.0);
        if m == Mark::Shelled {
            e.shell = e.full_shell();
        }
    }

    /// One frame of whatever an elite's mark does by itself.
    pub(super) fn update_mark(&mut self, e: &mut Enemy) {
        let Some(m) = e.mark else { return };
        let pp = self.player.pos;
        e.mark_t -= DT;
        match m {
            Mark::Shelled if e.shell <= 0.0 && e.mark_t <= 0.0 && e.shells < 4 => {
                // Thinner every time, or a weak build would never be through.
                e.shells += 1;
                e.shell = e.full_shell();
            }
            Mark::Mending if e.mark_t <= 0.0 => {
                e.mark_t = 1.0;
                for o in self.enemies.iter_mut() {
                    // Not each other, or two of them would never fall.
                    if !o.elite && o.hp > 0.0 && o.kind != Kind::Boss && o.pos.dist(e.pos) < MEND_R {
                        o.hp = (o.hp + o.max_hp * 0.035).min(o.max_hp);
                    }
                }
            }
            Mark::Storming if e.mark_t <= 0.0 && !e.under && e.pos.dist(pp) < 220.0 && self.sees(e.pos, pp) => {
                e.mark_t = 2.6;
                let dir = (pp - e.pos).norm();
                for k in -1..=1 {
                    self.fire(e.pos + dir * e.r, dir.rot(k as f32 * 0.3) * 82.0, 7.0);
                }
                self.events.push(Ev::EnemyShot(e.pos));
            }
            Mark::Numbing if !e.under && e.pos.dist(pp) < NUMB_R => self.numb = true,
            Mark::Teeming if !e.spent && e.hp < e.max_hp * 0.5 => {
                e.spent = true;
                let kind = brood(act_of(self.depth));
                for k in 0..3 {
                    if self.enemies.len() < MAX_ENEMIES {
                        let at = e.pos + V2::from_angle(TAU * k as f32 / 3.0) * 14.0;
                        let at = if self.blocked(at, 4.0) { e.pos } else { at };
                        let mut o = self.make_enemy(kind, at, false);
                        o.spawn = 0.4;
                        self.enemies.push(o);
                        self.events.push(Ev::Spawn(at));
                    }
                }
            }
            _ => {}
        }
    }

    /// A blow on a shell: whether the shell took it.
    pub(super) fn hit_shell(&mut self, i: usize, dmg: f32) -> bool {
        let e = &mut self.enemies[i];
        if e.shell <= 0.0 {
            return false;
        }
        e.shell -= dmg;
        e.mark_t = SHELL_BACK;
        e.flash = 0.08;
        let pos = e.pos;
        if e.shell <= 0.0 {
            e.shell = 0.0;
            self.events.push(Ev::ShellBreak(pos));
        } else {
            self.events.push(Ev::Guard(pos));
        }
        true
    }

    /// An undying elite gets up the first time it falls: whether it did.
    pub(super) fn rises(&mut self, i: usize) -> bool {
        let e = &mut self.enemies[i];
        if e.mark != Some(Mark::Undying) || e.spent {
            return false;
        }
        e.spent = true;
        e.hp = e.max_hp * 0.35;
        e.spawn = 0.7;
        (e.burn_t, e.chill_t, e.shock_t, e.frozen, e.tell) = (0.0, 0.0, 0.0, 0.0, 0.0);
        if e.kind != Kind::Angler {
            e.state = 0;
        }
        e.t = e.t.max(0.8);
        let (id, pos) = (e.id, e.pos);
        self.blasts.retain(|b| b.owner != id);
        self.events.push(Ev::Rise(pos));
        true
    }
}

impl Enemy {
    /// How much its shell takes when it is whole, half as much each time it
    /// has grown back.
    pub fn full_shell(&self) -> f32 {
        self.max_hp * 0.3 * 0.5f32.powi(self.shells as i32)
    }
}

/// The small fry of an act, for whatever calls some up.
pub(super) fn brood(act: usize) -> Kind {
    [Kind::Mite, Kind::Cinder, Kind::Wisp, Kind::Polyp][act]
}
