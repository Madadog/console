//! The people of the village at home: where they are, and what they say. They
//! can't be hurt, and they keep out of the way of whatever could.

use crate::atlas::*;
use crate::beasts::Cry;
use crate::cells::LAVA;
use crate::lands::{doorsteps, village, Lot};
use crate::mend::{Chore, Mend};
use crate::sim::*;
use crate::town::*;
use crate::sky::is_night;

/// How many of them there are, and each by number.
pub const FOLK: usize = 5;
pub(crate) const HESTER: usize = 0;
pub(crate) const BRAM: usize = 1;
pub(crate) const TILDA: usize = 2;
pub(crate) const OSRIC: usize = 3;
pub(crate) const PIP: usize = 4;

/// How far from the village they are still up and about.
const ABOUT: f32 = 460.0;
/// How near one has to come to be talked to.
const EARSHOT: f32 = 17.0;
/// How near a foe scares them, and for how many ticks.
const FEAR: f32 = 120.0;
const SHAKEN: i32 = 200;
const STEP: f32 = 26.0;
const FLIGHT: f32 = 84.0;
/// How fast they walk to work, and climb a ladder, and get off it in a hurry.
const BUSY: f32 = 54.0;
const CLIMB: f32 = 44.0;
const SLIDE: f32 = 110.0;
/// The share of all health in a bowl of broth, and ticks until the next.
const BROTH: (f32, u32) = (0.4, 5400);

#[derive(Clone, Copy, Debug)]
pub struct Villager {
    pub who: usize,
    pub a: Actor,
    /// Where they live, and stand about.
    pub door: (i32, i32),
    pub inside: bool,
    /// Ticks of fear left.
    pub scared: i32,
    pub walk_t: f32,
    /// Where they are off to, and ticks before they think of somewhere else.
    goal: f32,
    wait: i32,
    stuck: i32,
    /// Where they live as long as there is no hole.
    home: (i32, i32),
    /// What they are mending, how far up a ladder they are, and whether they
    /// found no way there on foot.
    pub chore: Option<Chore>,
    pub up: f32,
    /// How high the ladder is.
    pub ladder: f32,
    lost: bool,
}

/// Something one can say yes to.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Deal {
    Job(Job),
    /// A better edge, for so much gold.
    Edge(u32),
}

/// What was said last, by whom, and how long ago.
#[derive(Clone, PartialEq, Debug)]
pub struct Said {
    pub who: usize,
    pub text: String,
    pub t: i32,
    pub deal: Option<Deal>,
}

/// Everyone in the village, while the player is around.
#[derive(Clone, Default)]
pub struct Folk {
    pub there: Vec<Villager>,
    pub said: Option<Said>,
    /// The job that got further last, and how long ago.
    pub news: Option<(Job, i32)>,
    /// What is broken, on what ground, and when the player was last there.
    pub(crate) mend: Mend,
    lot: Option<Lot>,
    left: Option<u32>,
}

impl Said {
    /// Ticks it takes to read.
    pub fn long(&self) -> i32 {
        150 + self.text.len() as i32 * 4 + if self.deal.is_some() { 240 } else { 0 }
    }
}

impl Run {
    /// One tick of village life.
    pub(crate) fn mind_folk(&mut self) {
        if let Some((_, t)) = &mut self.folk.news {
            *t += 1;
        }
        let lay = self.world.floor.lay;
        let doors = if lay.lone || lay.tract != Tract::START { Vec::new() } else if self.folk.there.is_empty() { doorsteps(&lay) } else { self.folk.there.iter().map(|v| v.door).collect() };
        let (px, py) = self.p.a.mid();
        if doors.is_empty() || (doors[0].0 as f32 - px).abs() > ABOUT {
            if !self.folk.there.is_empty() {
                self.folk.left = Some(self.ticks);
            }
            self.folk.there.clear();
            self.folk.said = None;
            return;
        }
        let night = is_night(self.ticks);
        let back = self.folk.there.is_empty();
        if back {
            self.folk.lot = village(&lay);
            self.folk.mend = Mend::after(self.folk.left.take().map_or(0, |t| self.ticks.saturating_sub(t)));
            for (who, &door) in doors.iter().enumerate().take(FOLK) {
                let a = Actor::new(door.0 as f32, door.1 as f32, 8, if who == PIP { 10 } else { 14 });
                let inside = night && !late(who);
                self.folk.there.push(Villager { who, a, door, inside, scared: 0, walk_t: 0.0, goal: door.0 as f32, wait: who as i32 * 50, stuck: 0, home: door, chore: None, up: 0.0, ladder: 0.0, lost: false });
            }
        }
        if let Some(s) = &mut self.folk.said {
            s.t += 1;
            let gone = self.folk.there.iter().find(|v| v.who == s.who).is_none_or(|v| v.inside || (v.a.mid().0 - px).hypot(v.a.mid().1 - py) > 52.0);
            if gone || s.t > s.long() {
                self.hush();
            }
        }
        let Some(lot) = self.folk.lot else { return };
        self.mind_village(&lot, back);
        for k in 0..self.folk.there.len() {
            let mut v = self.folk.there[k];
            self.live(&mut v, night, &lot);
            self.folk.there[k] = v;
        }
    }

    /// Ends a talk. A job that was not taken is off the board.
    fn hush(&mut self) {
        if let Some(Said { deal: Some(Deal::Job(_)), .. }) = self.folk.said.take() {
            self.town.offered += 1;
        }
    }

    fn live(&mut self, v: &mut Villager, night: bool, lot: &Lot) {
        let (x, y) = v.a.mid();
        let g = &self.world.grid;
        if !g.holds(x as i32 - 10, y as i32 - 20, x as i32 + 10, y as i32 + 20, 10) {
            return;
        }
        let danger = |m: &Mob| m.awake && !m.kind.tame() && !m.hidden() && m.hp > 0.0 && (m.a.mid().0 - x).hypot(m.a.mid().1 - y) < FEAR;
        v.scared = if self.mobs.iter().any(danger) { SHAKEN } else { (v.scared - 1).max(0) };
        let indoors = v.scared > 0 || night && !late(v.who);
        let home = v.door.0 as f32;
        if v.inside {
            if !indoors && self.ticks.is_multiple_of(30) {
                // Those who found no way to their work on foot turn up there.
                let (x, y) = v.chore.filter(|_| v.lost).map_or(v.door, |c| (c.stand, c.foot));
                (v.inside, v.lost) = (false, false);
                v.a = Actor::new(x as f32, y as f32, v.a.w, v.a.h);
            }
            return;
        }
        let talks = self.folk.said.as_ref().is_some_and(|s| s.who == v.who);
        // Hester stays by her board, and has the others do it.
        if indoors || v.who == HESTER {
            v.chore = None;
        } else if v.chore.is_none() && self.folk.mend.broken() && (self.ticks + v.who as u32 * 3).is_multiple_of(12) && v.up == 0.0 {
            let taken: Vec<(i32, i32)> = self.folk.there.iter().filter(|o| o.who != v.who).filter_map(|o| o.chore.map(|c| c.at)).collect();
            v.chore = self.chore_for(lot, v, &taken);
        }
        let there = v.chore.filter(|c| !talks && (c.stand as f32 - x).abs() < 3.0);
        let up = there.map_or(0.0, |c| c.up());
        if v.up > 0.0 || up > 0.0 && v.a.ground {
            // On a ladder.
            if v.up == 0.0 {
                v.ladder = up;
            }
            let foot = v.a.y + v.up;
            let step = if v.scared > 0 { SLIDE } else { CLIMB } * DT;
            v.up += (up - v.up).clamp(-step, step);
            (v.a.y, v.a.vx, v.a.vy) = (foot - v.up, 0.0, 0.0);
            if v.up > 0.0 {
                if let Some(c) = there.filter(|_| v.up == up) {
                    v.a.face = if c.at.0 < c.stand { -1.0 } else { 1.0 };
                    v.chore = self.work(lot, c);
                }
                return;
            }
        }
        let speed = if v.scared > 0 { FLIGHT } else if v.chore.is_some() { BUSY } else { STEP };
        v.wait -= 1;
        if indoors {
            v.goal = home;
            if (home - x).abs() < 4.0 {
                v.inside = true;
                return;
            }
        } else if let Some(c) = v.chore {
            (v.goal, v.wait) = (c.stand as f32, 60);
        } else if v.wait <= 0 {
            // A few steps this way or that, and a good while to look about. The
            // smith and the keeper of the board stay where they are needed.
            let far = if matches!(v.who, HESTER | BRAM) { 14 } else if v.who == PIP { 60 } else { 34 };
            v.goal = home + self.rng.range(-far, far) as f32;
            v.wait = self.rng.range(180, 620);
        }
        let way = if (v.goal - x).abs() < 3.0 || talks && v.scared == 0 { 0.0 } else { (v.goal - x).signum() };
        v.a.vx += (way * speed - v.a.vx) * 0.2;
        if way != 0.0 {
            v.a.face = way;
            v.stuck = if v.a.vx.abs() < 4.0 { v.stuck + 1 } else { 0 };
        } else if talks {
            v.a.face = if self.p.a.mid().0 < x { -1.0 } else { 1.0 };
        } else if let Some(c) = there.filter(|c| c.up() == 0.0) {
            v.a.face = if (c.at.0 as f32) < x { -1.0 } else { 1.0 };
            v.chore = self.work(lot, c);
        }
        if v.a.wall != 0 && v.a.ground && way != 0.0 {
            (v.a.vy, v.a.ground) = (-170.0, false);
        }
        v.a.settle(&mut self.world);
        v.a.fall(1.0);
        v.a.go(&self.world, false);
        v.walk_t += v.a.vx.abs() * DT;
        // Down a hole, under rubble or at the foot of a wall: home by the
        // back way.
        let fell = v.a.y > v.door.1 as f32 + 40.0;
        // Hopping about in a hole gets nobody to work either.
        let astray = !talks && there.is_none() && v.chore.as_mut().is_some_and(|c| c.astray((c.stand as f32 - x).abs()));
        if v.stuck > 120 || fell || astray {
            (v.stuck, v.inside, v.lost) = (0, true, true);
        }
        if !self.folk.mend.broken() {
            v.door = v.home;
        }
        if fell {
            v.door = self.doorstep(v.door).unwrap_or(v.door);
        }
    }

    /// Where someone can stand whose doorstep may be a hole by now: there, or
    /// else at the nearest place that is about as high.
    fn doorstep(&self, (x, y): (i32, i32)) -> Option<(i32, i32)> {
        let g = &self.world.grid;
        let clear = |x: i32| self.sites.iter().all(|s| (s.x - x).abs() > 24);
        let stand = |x: i32| {
            let t = self.turf(x as f32, y as f32 - 34.0, 0, 64)?;
            // Room for a few steps either way, too.
            let level = (-20..=20).step_by(4).all(|d| self.turf((x + d) as f32, t as f32 - 16.0, 0, 20).is_some());
            (level && clear(x) && g.mat(x, t - 1) != LAVA).then_some((x, t))
        };
        (0..60).flat_map(|k| [x + k * 4, x - k * 4]).filter(|&x| g.holds(x, y, x, y, 40)).find_map(stand)
    }

    // ------------------------------------------------------------------ talking

    /// Whoever can be talked to from here: whoever is talking already, or the
    /// nearest.
    pub fn near_folk(&self) -> Option<&Villager> {
        let (px, py) = self.p.a.mid();
        let off = |v: &&Villager| {
            let talks = self.folk.said.as_ref().is_some_and(|s| s.who == v.who);
            (v.a.mid().0 - px).abs() as i32 - if talks { 20 } else { 0 }
        };
        let near = |v: &&Villager| !v.inside && (off(v) as f32) < EARSHOT && (v.a.mid().1 - py).abs() < 20.0;
        self.folk.there.iter().filter(near).min_by_key(off)
    }

    /// Talks to whoever is there, or says yes to what they have to offer.
    /// Returns whether there was anyone.
    pub(crate) fn talk(&mut self) -> bool {
        let Some((who, x)) = self.near_folk().map(|v| (v.who, v.a.mid().0)) else { return false };
        let scared = self.folk.there.iter().any(|v| v.who == who && v.scared > 0);
        let deal = self.folk.said.take_if(|s| s.who == who && !scared).and_then(|s| s.deal);
        self.hush();
        self.cues.push(Cue::Cry(Cry::Talk(who as u8), x));
        let (text, deal) = if scared {
            ("NOT NOW! BEHIND YOU!".to_string(), None)
        } else if let Some(deal) = deal {
            (self.agree(deal), None)
        } else {
            match who {
                HESTER => self.board(),
                BRAM => self.smithy(),
                TILDA => (self.kitchen(), None),
                _ => (self.chat(who), None),
            }
        };
        self.folk.said = Some(Said { who, text, t: 0, deal });
        true
    }

    fn agree(&mut self, deal: Deal) -> String {
        match deal {
            Deal::Job(j) => {
                self.town.offered += 1;
                match self.town.jobs.iter_mut().find(|k| k.is_none()) {
                    Some(k) => *k = Some(j),
                    None => return "YOU HAVE YOUR HANDS FULL AS IT IS.".into(),
                }
                self.folk.news = Some((j, 0));
                "IT IS YOURS. COME BACK TO ME WHEN IT IS DONE.".into()
            }
            Deal::Edge(price) => {
                if self.hone() {
                    let more = (self.town.keen() * 100.0 - 100.0).round();
                    format!("THERE. {more}% HARDER THAN WHEN YOU FIRST CAME.")
                } else {
                    format!("THAT IS {price} GOLD. YOU HAVE {}.", self.p.gold)
                }
            }
        }
    }

    /// Hester: pay for what is done, and work for whoever has a hand free.
    fn board(&mut self) -> (String, Option<Deal>) {
        if let Some(j) = self.pay_out() {
            return (format!("WELL DONE! {}, AS PROMISED.", j.pay()), None);
        }
        let free = self.town.jobs.iter().any(|j| j.is_none());
        match self.next_task().filter(|_| free) {
            Some(j) => (format!("{}. {}. WILL YOU?", j.text(), j.pay()), Some(Deal::Job(j))),
            None => (self.chat(HESTER), None),
        }
    }

    /// Bram: a better edge, dearer each time.
    fn smithy(&mut self) -> (String, Option<Deal>) {
        match self.town.next_edge() {
            Some(price) if price <= self.p.gold => (format!("A BETTER EDGE ON THAT? {price} GOLD, AND IT HITS 6% HARDER."), Some(Deal::Edge(price))),
            _ => (self.chat(BRAM), None),
        }
    }

    /// Tilda: something hot for whoever is hurt.
    fn kitchen(&mut self) -> String {
        let (hurt, now) = (self.p.hp < self.p.max_hp * 0.95, self.ticks);
        // A clock that was set back must not keep anyone hungry.
        let ready = now >= self.town.broth || self.town.broth > now + BROTH.1;
        if hurt && ready {
            self.town.broth = now + BROTH.1;
            self.p.heal(self.p.max_hp * BROTH.0);
            self.cues.push(Cue::Heal);
            return "SIT. EAT. THERE IS MORE IN A WHILE.".into();
        }
        self.chat(TILDA)
    }

    /// The next of the things that someone has to say just now.
    fn chat(&mut self, who: usize) -> String {
        let all = self.lines(who);
        let n = self.town.chats[who] as usize;
        self.town.chats[who] = self.town.chats[who].wrapping_add(1);
        all[n % all.len()].clone()
    }

    /// Everything someone has to say, going by what the player has done.
    pub(crate) fn lines(&self, who: usize) -> Vec<String> {
        let deep = self.deepest;
        let lands = self.charts.keys().filter(|t| t.depth == 0).count();
        let lit = self.charts.values().filter(|c| c.lit).count();
        let seed = self.seed;
        let felled = self.charts.iter().filter(|(t, c)| c.open && t.keeper(seed).is_some()).count();
        let mut v: Vec<String> = Vec::new();
        let mut say = |when: bool, s: &str| {
            if when {
                v.push(s.to_string());
            }
        };
        let night = is_night(self.ticks);
        let broken = self.folk.mend.broken();
        match who {
            HESTER => {
                say(broken, "THAT WAS SOMEONE'S HOUSE. THE OTHERS ARE SEEING TO IT.");
                say(night, "STAY BY THE LAMP. WOLVES WALK AT NIGHT, AND THEY COME IN PACKS.");
                say(true, "THREE JOBS ARE ENOUGH FOR ANYONE. FINISH ONE FIRST.");
                say(lit < 2, "WAKE EVERY WAYSTONE YOU FIND. FROM ONE YOU CAN GO TO ANY OTHER.");
                say(lands < 3, "SEVEN LANDS LIE SIDE BY SIDE. THE FURTHER FROM HERE, THE HARDER.");
                say(felled > 0, "YOU BROUGHT DOWN A KEEPER? I WILL WRITE THAT ON THE BOARD.");
            }
            BRAM => {
                let class = match self.p.class {
                    Class::Hammer | Class::Flail | Class::Pick => "WITH A WEIGHT LIKE THAT, HIT THE WALL AND LET THE WALL DO IT.",
                    Class::Bow | Class::Staff => "I DO WHAT I CAN. IT IS NOT AS IF THAT HAD AN EDGE.",
                    Class::Mason => "BLOCKS? YOU ARE HARDLY A WARRIOR. I LIKE YOU.",
                    _ => "A BLADE WON'T MARK STONE. DROP SOMETHING HEAVY ON IT.",
                };
                say(broken, "NAILS. I SPEND MY DAYS MAKING NAILS.");
                say(self.town.next_edge().is_none(), "THAT IS AS KEEN AS STEEL GETS. I AM PROUD OF IT.");
                say(true, class);
                if let Some(price) = self.town.next_edge() {
                    say(true, &format!("BRING ME {price} GOLD, AND I MAKE THAT HIT HARDER."));
                }
                say(true, "SHOOT AT A BARREL, NOT AT WHOEVER STANDS NEXT TO IT.");
                say(deep >= 3, "THERE IS ORE DOWN THERE. BREAK IT, AND COINS FALL OUT.");
            }
            TILDA => {
                say(broken, "MIND WHERE YOU SWING THAT. PEOPLE LIVE HERE.");
                say(night, "CAN'T YOU SLEEP EITHER?");
                say(true, "WOLVES WILL NOT COME NEAR A FIRE. GRASS BURNS WELL.");
                say(true, "A TROLL'S WOUNDS CLOSE WHILE YOU WATCH. BURN IT, AND THEY DON'T.");
                say(true, "WATER PUTS OUT AN ASH WISP. SO DOES A HANDFUL OF SNOW.");
                say(true, "THE LURKER IN THE MIRE HAS A LONG TONGUE. DODGE, AND IT LETS GO.");
                say(self.town.broth > self.ticks, "THE POT IS EMPTY. COME BACK LATER.");
                say(true, "A HARE MAKES A MEAL, IF YOU CAN CATCH ONE.");
            }
            OSRIC => {
                let gate = self.world.floor.exit_pos().0 as f32 > self.folk.there.first().map_or(0.0, |v| v.door.0 as f32);
                say(broken, "HOLD THAT BEAM FOR ME. NO, THE OTHER END.");
                say(deep == 0, &format!("THE WAY DOWN IS TO THE {}. DROP THROUGH THE GRATE.", if gate { "RIGHT" } else { "LEFT" }));
                say(deep > 0, "WHAT YOU CAN'T CUT, DROP THE ROOF ON.");
                say(true, "EACH LAYER LIES RIGHT UNDER THE LAST, AND WHATEVER LIVES THERE IS STRONGER.");
                say(true, "A WAYSTONE GIVES YOU THE BOONS YOU ARE OWED. ONE FOR EVERY LAYER.");
                say(deep > 0, "SOME LAYERS HAVE A CRACK AT ONE END. THROUGH THERE YOU NEED NOT ASK THE KEEPER.");
                if deep >= 4 {
                    say(true, &format!("LAYER {deep}? I NEVER GOT PAST THE THIRD."));
                }
                say(felled > 0, "SO IT IS DEAD. I LOST TWO GOOD FRIENDS TO THAT KEEPER.");
                say(true, "OIL, WOOD, WEBS, GRASS: IF IT BURNS, IT BURNS BOTH WAYS.");
            }
            _ => {
                let class = format!("IS THAT YOUR {}? CAN I HOLD IT?", self.p.class.stats().name);
                say(broken, "THAT WAS SO LOUD! DO IT AGAIN!");
                say(lands >= 4, &format!("YOU HAVE BEEN TO {lands} LANDS? TAKE ME ALONG!"));
                say(true, "CROWS STEAL GOLD. HIT ONE, AND IT DROPS THE LOT!");
                say(true, "A BOAR RAN INTO OUR TREE. IT JUST LAY THERE. I POKED IT.");
                say(true, "SKATES SWIM IN SAND. THEY CAN'T SWIM IN ROCK. HA!");
                say(true, "DEAD PEOPLE SLEEP IN THE MOUNDS. DIG THE MOUND UP AND THEY STAY DEAD.");
                say(self.p.class.stats().name.len() < 12, &class);
                say(deep >= 2, "OSRIC SAYS YOU ARE MAD. I WANT TO BE MAD TOO.");
            }
        }
        v
    }
}

/// Who stays out after dark, by the lamp and by the forge.
pub(crate) fn late(who: usize) -> bool {
    matches!(who, HESTER | BRAM)
}
