//! The people of the village at home: where they are, and what they say. They
//! can't be hurt, and they keep out of the way of whatever could.

use crate::actor::*;
use crate::arms::Class;
use crate::atlas::*;
use crate::cells::{middle, Grid};
use crate::site::DT;
use crate::gen::doorsteps;
use crate::maths::*;
use crate::mend::*;
use crate::run::*;
use crate::sky::is_night;
use crate::town::*;

/// How many of them there are, and each by number.
pub const FOLK: usize = 5;
pub const HESTER: usize = 0;
pub const BRAM: usize = 1;
pub const TILDA: usize = 2;
pub const OSRIC: usize = 3;
pub const PIP: usize = 4;
pub const NAMES: [&str; FOLK] = ["HESTER", "BRAM", "TILDA", "OSRIC", "PIP"];

/// How near one has to come to be talked to, and how far off that ends.
const EARSHOT: f32 = 18.0;
const LEAVES: f32 = 48.0;
/// How near a foe scares them, and for how many ticks.
const FEAR: f32 = 100.0;
const SHAKEN: u32 = 200;
const STEP: f32 = 22.0;
const FLIGHT: f32 = 66.0;
/// How fast they walk to work, and climb a ladder, and get off it in a hurry.
const BUSY: f32 = 44.0;
const CLIMB: f32 = 40.0;
const SLIDE: f32 = 100.0;
/// The share of all health in a bowl of broth, and ticks until the next.
const BROTH: (f32, u32) = (0.4, 5400);

#[derive(Clone, Copy, Debug)]
pub struct Villager {
    pub who: usize,
    pub a: Actor,
    pub yaw: f32,
    /// Where they live, and stand about.
    pub door: V3,
    pub inside: bool,
    /// Ticks of fear left.
    pub scared: u32,
    pub walk: f32,
    pub pace: f32,
    /// Where they are off to, and ticks before they think of somewhere else.
    goal: V3,
    wait: i32,
    stuck: u32,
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
    pub t: u32,
    pub deal: Option<Deal>,
}

/// Everyone in the village, while the player is in the Vale.
#[derive(Clone, Default)]
pub struct Folk {
    pub there: Vec<Villager>,
    pub said: Option<Said>,
    /// The job that got further last, and how long ago.
    pub news: Option<(Job, u32)>,
    pub(crate) mend: Mend,
}

impl Said {
    /// Ticks it takes to read.
    pub fn long(&self) -> u32 {
        150 + self.text.len() as u32 * 4 + if self.deal.is_some() { 240 } else { 0 }
    }
}

/// Who stays out after dark, by the lamp and by the forge.
fn late(who: usize) -> bool {
    matches!(who, HESTER | BRAM)
}

impl Run {
    /// One tick of village life.
    pub(crate) fn mind_folk(&mut self) {
        if let Some((_, t)) = &mut self.folk.news {
            *t += 1;
        }
        if self.layer.plan.is_none() {
            return;
        }
        let night = is_night(self.hero.time);
        if self.folk.there.is_empty() {
            let Some(g) = &self.layer.ground else { return };
            for (who, door) in doorsteps(&g.lots[0]).into_iter().enumerate().take(FOLK) {
                let door = self.doorstep(door).unwrap_or(door);
                let a = Actor::new(door, 2.5, if who == PIP { 10.0 } else { 14.0 });
                self.folk.there.push(Villager { who, a, yaw: 0.0, door, inside: night && !late(who), scared: 0, walk: 0.0, pace: 0.0, goal: door, wait: who as i32 * 50, stuck: 0, chore: None, up: 0.0, ladder: 0.0, lost: false });
            }
        }
        if let Some(s) = &mut self.folk.said {
            s.t += 1;
            let (who, over) = (s.who, s.t > s.long());
            let gone = self.folk.there.iter().find(|v| v.who == who).is_none_or(|v| v.inside || self.off_all(v.a.p) > LEAVES);
            if gone || over {
                self.hush();
            }
        }
        self.look_over();
        for k in 0..self.folk.there.len() {
            let mut v = self.folk.there[k];
            self.face_near(v.a.p);
            self.live(&mut v, night);
            self.folk.there[k] = v;
        }
        self.face_lead();
    }

    /// Ends a talk. A job that was not taken is off the board.
    fn hush(&mut self) {
        if let Some(Said { deal: Some(Deal::Job(_)), .. }) = self.folk.said.take() {
            self.hero.town.offered += 1;
        }
    }

    fn live(&mut self, v: &mut Villager, night: bool) {
        let p = v.a.p;
        let danger = |f: &crate::foes::Foe| f.awake && !f.kind.tame() && !f.hidden() && f.hp > 0.0 && (f.a.p - p).len() < FEAR;
        v.scared = if self.foes.iter().any(danger) { SHAKEN } else { v.scared.saturating_sub(1) };
        let indoors = v.scared > 0 || night && !late(v.who);
        if v.inside {
            if !indoors && self.tick % 30 == 0 {
                // Those who found no way to their work on foot turn up there.
                let at = v.chore.filter(|_| v.lost).map_or(v.door, |c| c.stand);
                if v.lost && (at - self.me.p).len() < 9.0 {
                    return;
                }
                (v.inside, v.lost) = (false, false);
                v.a = Actor::new(at, v.a.r, v.a.h);
            }
            return;
        }
        let talks = self.folk.said.as_ref().is_some_and(|s| s.who == v.who);
        // Hester stays by her board, and has the others do it.
        if indoors || v.who == HESTER {
            v.chore = None;
        } else if v.chore.is_none() && self.folk.mend.broken() && (self.tick + v.who as u32) % 4 == 0 && v.up == 0.0 {
            let taken: Vec<_> = self.folk.there.iter().filter(|o| o.who != v.who).filter_map(|o| o.chore.map(|c| c.at)).collect();
            v.chore = self.chore_for(v, &taken);
        }
        let there = v.chore.filter(|c| !talks && (c.stand - p).flat().len() < 2.5);
        let up = there.map_or(0.0, |c| c.up());
        let facing = |v: &mut Villager, to: V3| {
            if to.flat().len2() > 1.0 {
                let by = (to.yaw() - v.yaw + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
                v.yaw += by * 0.2;
            }
        };
        v.pace *= 0.85;
        if v.up > 0.0 || up > 0.0 && v.a.ground {
            // On a ladder, which stands where they do.
            if v.up == 0.0 {
                v.ladder = up;
            }
            let step = if v.scared > 0 { SLIDE } else { CLIMB } * DT;
            let was = v.up;
            v.up += (up - v.up).clamp(-step, step);
            v.walk += (v.up - was).abs() * 0.35;
            v.a.v = V3::ZERO;
            if let Some(c) = there {
                facing(v, middle(c.at) - p);
                if v.up == up {
                    v.chore = self.work(c);
                }
            }
            if v.up > 0.0 {
                return;
            }
        }
        let speed = if v.scared > 0 { FLIGHT } else if v.chore.is_some() { BUSY } else { STEP };
        v.wait -= 1;
        if indoors {
            v.goal = v.door;
            if (v.door - p).flat().len() < 4.0 {
                v.inside = true;
                return;
            }
        } else if let Some(c) = v.chore {
            (v.goal, v.wait) = (c.stand, 60);
        } else if v.wait <= 0 {
            // A few steps this way or that, and a good while to look about. The
            // smith and the keeper of the board stay where they are needed.
            let far = if late(v.who) { 6.0 } else if v.who == PIP { 44.0 } else { 26.0 };
            let o = self.rng.ball().flat() * far;
            v.goal = v.door + o;
            v.wait = self.rng.int(180, 620);
        }
        let to = (v.goal - p).flat();
        let way = if to.len() < 2.0 || talks && v.scared == 0 { V3::ZERO } else { to.unit() };
        let v2 = way * speed;
        v.a.v.x += (v2.x - v.a.v.x) * 0.2;
        v.a.v.z += (v2.z - v.a.v.z) * 0.2;
        let fast = v.a.v.flat().len();
        if way.len2() > 0.0 {
            facing(v, way * 2.0);
            v.stuck = if fast < 4.0 { v.stuck + 1 } else { 0 };
        } else if talks {
            facing(v, self.me.p - p);
        } else if let Some(c) = there.filter(|c| c.up() == 0.0) {
            facing(v, middle(c.at) - p);
            v.chore = self.work(c);
        }
        if v.a.bumped.is_some() && v.a.ground && way.len2() > 0.0 {
            v.a.v.y = 64.0;
            v.a.ground = false;
        }
        let near = Near::new(&self.site.w, &self.site.bodies.list, v.a.mid(), v.a.h + 8.0);
        v.a.go(&near, self.falls(), DT);
        v.walk += fast * DT * 0.2;
        v.pace += ((fast / 30.0).min(1.0) - v.pace) * 0.2;
        // Down a hole, under rubble or at the foot of a wall: home by the
        // back way. Hopping about in a hole gets nobody to work either.
        let fell = v.a.p.y < v.door.y - 24.0;
        let off = (v.goal - v.a.p).flat().len();
        let astray = !talks && there.is_none() && v.chore.as_mut().is_some_and(|c| c.astray(off));
        if v.stuck > 120 || fell || astray {
            (v.stuck, v.inside, v.lost) = (0, true, true);
            if v.chore.is_none() {
                // Where the door was there may be a hole now.
                v.door = self.doorstep(v.door).unwrap_or(v.door);
            }
        }
    }

    /// Where someone can stand whose doorstep may be a hole by now: there, or
    /// else at the nearest place that is about as high.
    fn doorstep(&self, p: V3) -> Option<V3> {
        let w = &self.site.w;
        (0..120).find_map(|k| {
            let (a, d) = (k as f32 * 2.4, (k as f32).sqrt() * 3.0);
            let (x, z) = ((p.x + a.cos() * d).floor() + 0.5, (p.z + a.sin() * d).floor() + 0.5);
            let y = (-6..7).map(|y| p.y.floor() + y as f32).find(|&y| w.solid(v3(x, y - 0.5, z)) && w.free(v3(x - 3.5, y + 0.1, z - 3.5), v3(x + 3.5, y + 14.0, z + 3.5)))?;
            Some(v3(x, y + 0.1, z))
        })
    }

    // ------------------------------------------------------------------ talking

    /// Whoever can be talked to from here: whoever is talking already, or the
    /// nearest.
    pub fn near_folk(&self) -> Option<usize> {
        let off = |v: &Villager| (v.a.p - self.me.p).len() - if self.folk.said.as_ref().is_some_and(|s| s.who == v.who) { 12.0 } else { 0.0 };
        self.folk.there.iter().filter(|v| !v.inside && v.up < 6.0 && off(v) < EARSHOT).min_by(|a, b| off(a).total_cmp(&off(b))).map(|v| v.who)
    }

    /// Talks to someone, or says yes to what they have to offer.
    pub(crate) fn talk(&mut self, who: usize) {
        let Some(v) = self.folk.there.iter().find(|v| v.who == who) else { return };
        let (scared, at) = (v.scared > 0, v.a.mid());
        let deal = self.folk.said.take_if(|s| s.who == who && !scared).and_then(|s| s.deal);
        self.hush();
        self.cue(Cue::Talk(who, at));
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
    }

    fn agree(&mut self, deal: Deal) -> String {
        match deal {
            Deal::Job(j) => {
                self.hero.town.offered += 1;
                match self.hero.town.jobs.iter_mut().find(|k| k.is_none()) {
                    Some(k) => *k = Some(j),
                    None => return "YOU HAVE YOUR HANDS FULL AS IT IS.".into(),
                }
                self.folk.news = Some((j, 0));
                "IT IS YOURS. COME BACK TO ME WHEN IT IS DONE.".into()
            }
            Deal::Edge(price) => {
                if self.hone() {
                    let more = (self.hero.town.keen() * 100.0 - 100.0).round();
                    format!("THERE. {more}% HARDER THAN WHEN YOU FIRST CAME.")
                } else {
                    format!("THAT IS {price} GOLD. YOU HAVE {}.", self.hero.gold)
                }
            }
        }
    }

    /// Hester: pay for what is done, and work for whoever has a hand free.
    fn board(&mut self) -> (String, Option<Deal>) {
        if let Some(j) = self.settle_up() {
            return (format!("WELL DONE! {}, AS PROMISED.", j.pay()), None);
        }
        let free = self.hero.town.jobs.iter().any(|j| j.is_none());
        match self.next_task().filter(|_| free) {
            Some(j) => (format!("{}. {}. WILL YOU?", j.text(), j.pay()), Some(Deal::Job(j))),
            None => (self.chat(HESTER), None),
        }
    }

    /// Bram: a better edge, dearer each time.
    fn smithy(&mut self) -> (String, Option<Deal>) {
        match self.hero.town.next_edge() {
            Some(price) if price <= self.hero.gold => (format!("A BETTER EDGE ON THAT? {price} GOLD, AND IT HITS 6% HARDER."), Some(Deal::Edge(price))),
            _ => (self.chat(BRAM), None),
        }
    }

    /// Tilda: something hot for whoever is hurt.
    fn kitchen(&mut self) -> String {
        let (most, now) = (self.hero.most(), self.hero.time);
        if self.hero.hp < most * 0.95 && now >= self.hero.town.broth {
            self.hero.town.broth = now + BROTH.1;
            self.heal(most * BROTH.0);
            return "SIT. EAT. THERE IS MORE IN A WHILE.".into();
        }
        self.chat(TILDA)
    }

    /// The next of the things that someone has to say just now.
    fn chat(&mut self, who: usize) -> String {
        let all = self.lines(who);
        let n = &mut self.hero.town.chats[who];
        let k = *n as usize % all.len();
        *n = n.wrapping_add(1);
        all[k].clone()
    }

    /// Everything someone has to say, going by what the player has done.
    pub(crate) fn lines(&self, who: usize) -> Vec<String> {
        let deep = self.deepest();
        let charts = &self.hero.realm.charts;
        let lands = charts.iter().filter(|c| c.depth == 0).count().max(1);
        let lit = charts.iter().filter(|c| c.lit).count();
        let felled = charts.iter().any(|c| c.open && c.depth % 2 == 1);
        let mut v: Vec<String> = Vec::new();
        let mut say = |when: bool, s: &str| {
            if when {
                v.push(s.to_string());
            }
        };
        let night = is_night(self.hero.time);
        let broken = self.folk.mend.broken();
        let edge = self.hero.town.next_edge();
        let class = self.hero.class;
        match who {
            HESTER => {
                say(broken, "THAT WAS SOMEONE'S HOUSE. THE OTHERS ARE SEEING TO IT.");
                say(night, "STAY BY THE LAMP. WOLVES WALK AT NIGHT, AND THEY COME IN PACKS.");
                say(self.hero.town.jobs.iter().all(|j| j.is_some()), "THREE JOBS ARE ENOUGH FOR ANYONE. FINISH ONE FIRST.");
                say(lit < 2, "WAKE EVERY WAYSTONE YOU FIND. FROM ONE YOU CAN GO TO ANY OTHER.");
                say(lands < 3, "SEVEN LANDS LIE SIDE BY SIDE. THE FURTHER FROM HERE, THE HARDER.");
                say(felled, "YOU BROUGHT DOWN A KEEPER? I WILL WRITE THAT ON THE BOARD.");
                say(true, "THERE IS ALWAYS WORK. ASK ME AGAIN.");
            }
            BRAM => {
                say(broken, "NAILS. I SPEND MY DAYS MAKING NAILS.");
                say(edge.is_none(), "THAT IS AS KEEN AS STEEL GETS. I AM PROUD OF IT.");
                say(true, match class {
                    Class::Hammer | Class::Flail | Class::Pick => "WITH A WEIGHT LIKE THAT, HIT THE WALL AND LET THE WALL DO IT.",
                    Class::Bow | Class::Staff => "I DO WHAT I CAN. IT IS NOT AS IF THAT HAD AN EDGE.",
                    Class::Mason => "BLOCKS? YOU ARE HARDLY A WARRIOR. I LIKE YOU.",
                    _ => "A BLADE WON'T MARK STONE. DROP SOMETHING HEAVY ON IT.",
                });
                if let Some(price) = edge {
                    say(true, &format!("BRING ME {price} GOLD, AND I MAKE THAT HIT HARDER."));
                }
                say(true, "SHOOT AT A BARREL, NOT AT WHOEVER STANDS NEXT TO IT.");
                say(deep >= 3, "THERE IS GOLD IN THE WALLS DOWN THERE. BREAK IT, AND COINS FALL OUT.");
            }
            TILDA => {
                say(broken, "MIND WHERE YOU SWING THAT. PEOPLE LIVE HERE.");
                say(true, "WOLVES WILL NOT COME NEAR A FIRE. GRASS BURNS WELL.");
                say(true, "A TROLL'S WOUNDS CLOSE WHILE YOU WATCH. BURN IT, AND THEY DON'T.");
                say(true, "WATER PUTS OUT AN ASH WISP. SO DOES A HANDFUL OF SNOW.");
                say(true, "THE LURKER IN THE MIRE HAS A LONG TONGUE. DODGE, AND IT LETS GO.");
                say(self.hero.town.broth > self.hero.time, "THE POT IS EMPTY. COME BACK LATER.");
                say(true, "A HARE MAKES A MEAL, IF YOU CAN CATCH ONE.");
            }
            OSRIC => {
                let east = self.layer.exit.x > self.layer.spawn.x;
                say(broken, "HOLD THAT BEAM FOR ME. NO, THE OTHER END.");
                say(deep == 0, &format!("THE WAY DOWN IS TO THE {}. JUMP INTO THE PIT.", if east { "EAST" } else { "WEST" }));
                say(deep > 0, "WHAT YOU CAN'T CUT, DROP THE ROOF ON.");
                say(true, "EACH LAYER LIES RIGHT UNDER THE LAST, AND WHATEVER LIVES THERE IS STRONGER.");
                say(true, "ON EVERY LAYER THERE IS A CHEST WITH A BOON IN IT. LOOK FOR THAT ONE.");
                if deep >= 4 {
                    say(true, &format!("LAYER {deep}? I NEVER GOT PAST THE THIRD."));
                }
                say(felled, "SO IT IS DEAD. I LOST TWO GOOD FRIENDS TO THAT KEEPER.");
                say(true, "OIL, WOOD, WEBS, GRASS: IF IT BURNS, IT BURNS BOTH WAYS.");
            }
            _ => {
                say(broken, "THAT WAS SO LOUD! DO IT AGAIN!");
                if lands >= 4 {
                    say(true, &format!("YOU HAVE BEEN TO {lands} LANDS? TAKE ME ALONG!"));
                }
                say(true, "CROWS STEAL GOLD. HIT ONE, AND IT DROPS THE LOT!");
                say(true, "A BOAR RAN INTO OUR TREE. IT JUST LAY THERE. I POKED IT.");
                say(true, "SKATES SWIM IN SAND. THEY CAN'T SWIM IN ROCK. HA!");
                say(true, "DEAD PEOPLE SLEEP IN THE MOUNDS. DIG THE MOUND UP AND THEY STAY DEAD.");
                say(true, &format!("IS THAT YOUR {}? CAN I HOLD IT?", class.stats().name));
                say(deep >= 2, "OSRIC SAYS YOU ARE MAD. I WANT TO BE MAD TOO.");
            }
        }
        v
    }

    /// Whether one is in the village, or near enough to see it.
    pub fn at_home(&self) -> bool {
        number(self.seed) == HOME && self.above()
    }
}
