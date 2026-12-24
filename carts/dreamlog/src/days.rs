//! The order of things: evenings, wakings, the door, the last entry, the curve,
//! the street; and the save. No console calls: `game.rs` shows it, and
//! `bot.rs` goes through it from the first phone call to the last line.
//!
//! The story is a list of **chapters**, each a list of **beats**. A chapter is
//! named by how many dreams are finished, 0 to 6; then 7 is the last night, 8
//! is June, and 9 is after the end. 10 is September, which only comes to
//! somebody who has been under all three of the places that aren't in the log
//! (`deep.rs`), and 11 is after that. What a beat is depends only on the save
//! ([`beats`]), so stopping anywhere and coming back picks up at the same beat.

use crate::deep::{Deep, BEFORE};
use crate::maps::{self, FlatSpot, Stop};
use crate::script::*;
use crate::sim::{rewrite, Input, Night, Sim, Walker, WALK};
use crate::words::*;
use crate::world::*;

// ------------------------------------------------------------------ the words

/// Every word a dream has in it: on its page, and lying about. Finishing a
/// dream gives you any you walked past.
pub fn words_of(place: usize) -> u16 {
    let d = maps::dream(place);
    d.words.iter().fold(page_words(d.page), |o, w| o | w.bit())
}
fn page_words(p: Page) -> u16 {
    Word::Matter(p.a).bit() | Word::Matter(p.b).bit() | Word::Manner(p.it).bit()
}
/// The words you are sure to have when a dream is first dreamt, in whichever
/// of the permitted orders.
pub fn known_before(place: usize) -> u16 {
    let before: &[usize] = match place {
        0 | 1 => &[],
        2 | 3 => &[1],
        4 | 5 => &[1, 2, 3],
        _ => &[1, 2, 3, 4, 5],
    };
    before.iter().fold(0, |o, &p| o | words_of(p))
}

// ------------------------------------------------------------------- the save

/// Everything that is kept.
#[derive(Clone, PartialEq, Debug)]
pub struct Save {
    pub chapter: u8,
    pub beat: u8,
    /// Dreams in the order they were finished; 0 is not yet.
    pub order: [u8; 6],
    pub owned: u16,
    /// Bit `n`: dream `n` has been dreamt, so it has a page.
    pub known: u8,
    /// By dream, 1-6. Index 0 is unused here and below.
    pub pages: [Page; 7],
    /// The last three words rubbed out of each blank.
    pub rubbed: [[[Option<Word>; 3]; 3]; 7],
    pub taken: [u32; 7],
    /// 0 none, else one more than the lamp.
    pub lamp: [u8; 7],
    /// Bad wakings since the last new lamp.
    pub rough: [u8; 7],
    /// Bit `n`: dream `n` has left its line in the margin; has been slept on.
    pub margins: u8,
    pub shifted: u8,
    /// Steps of the door taken; whether one was taken today; times you have
    /// put your hand on it.
    pub door: u8,
    pub door_today: bool,
    pub door_tries: u8,
    /// Things said once.
    pub woken: bool,
    pub caught_up: bool,
    pub lucid_told: bool,
    /// The dream whose page was last read over, and is next; 0 for the stairs.
    pub next: u8,
    /// That page has been read over since it was last changed.
    pub read: bool,
    /// One more than the place you are asleep in, or 0.
    pub asleep: u8,
    /// The answers given: to Callum, to the tram, and tonight's line.
    pub callum: u8,
    pub tram: u8,
    pub line: u8,
    /// Options.
    pub speed: u8,
    pub gentle: bool,
    /// The note at the front has been read.
    pub noted: bool,
    /// Bit `n`: what lives in place `n` of `deep.rs` has been beaten.
    pub beaten: u8,
    /// One more than the one of them you are in, or 0.
    pub under: u8,
    /// The furthest room come to in each.
    pub reached: [u8; 3],
    /// What was said to the coroner.
    pub oath: u8,
}

impl Default for Save {
    fn default() -> Save {
        let mut pages = [maps::dream(1).page; 7];
        for (n, p) in pages.iter_mut().enumerate().skip(1) {
            *p = maps::dream(n).page;
        }
        Save {
            chapter: 0,
            beat: 0,
            order: [0; 6],
            owned: 0,
            known: 0,
            pages,
            rubbed: [[[None; 3]; 3]; 7],
            taken: [0; 7],
            lamp: [0; 7],
            rough: [0; 7],
            margins: 0,
            shifted: 0,
            door: 0,
            door_today: false,
            door_tries: 0,
            woken: false,
            caught_up: false,
            lucid_told: false,
            next: 0,
            read: false,
            asleep: 0,
            callum: 0,
            tram: 0,
            line: 0,
            speed: 1,
            gentle: false,
            noted: false,
            beaten: 0,
            under: 0,
            reached: [0; 3],
            oath: 0,
        }
    }
}

/// The first byte of a save. The game that was here before this one used
/// 0xD7, and meant something else by the rest.
const MARK: u8 = 0xD8;
const OLD_MARK: u8 = 0xD7;
const VERSION: u8 = 1;
pub const SAVE_LEN: usize = 148;

/// What was found where the save should be.
#[derive(Clone, PartialEq, Debug)]
pub enum Found {
    Nothing,
    /// From the game that was here before.
    Old,
    /// Damaged, or from a later version.
    Bad,
    Good(Box<Save>),
}

fn byte_of(w: Option<Word>) -> u8 {
    match w {
        None => 0,
        Some(Word::Matter(m)) => 1 + m as u8,
        Some(Word::Manner(m)) => 9 + m as u8,
    }
}
fn word_of(b: u8) -> Option<Option<Word>> {
    match b {
        0 => Some(None),
        1..=8 => Some(Some(Word::Matter(Matter::ALL[b as usize - 1]))),
        9..=14 => Some(Some(Word::Manner(Manner::ALL[b as usize - 9]))),
        _ => None,
    }
}
fn sum(b: &[u8]) -> u16 {
    let (mut a, mut c) = (1u16, 0u16);
    for &x in b {
        a = (a + x as u16) % 251;
        c = (c + a) % 251;
    }
    c << 8 | a
}

impl Save {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut b = vec![MARK, VERSION, self.chapter, self.beat];
        b.extend(self.order);
        b.extend(self.owned.to_le_bytes());
        b.push(self.known);
        for n in 1..7 {
            let p = self.pages[n];
            b.extend([p.a as u8, p.b as u8, p.it as u8]);
            b.extend(self.rubbed[n].iter().flatten().map(|&w| byte_of(w)));
            b.extend(self.taken[n].to_le_bytes());
            b.extend([self.lamp[n], self.rough[n]]);
        }
        b.extend([self.margins, self.shifted, self.door, self.door_today as u8, self.door_tries]);
        b.extend([self.woken as u8, self.caught_up as u8, self.lucid_told as u8, self.next, self.read as u8, self.asleep]);
        b.extend([self.callum, self.tram, self.line, self.speed, self.gentle as u8, self.noted as u8]);
        // These were spare, and nothing, before there was anything under it.
        b.extend([self.beaten, self.under]);
        b.extend(self.reached);
        b.push(self.oath);
        b.resize(SAVE_LEN - 2, 0);
        let s = sum(&b);
        b.extend(s.to_le_bytes());
        b
    }

    pub fn from_bytes(b: &[u8]) -> Found {
        match b.first() {
            None => return Found::Nothing,
            Some(&OLD_MARK) => return Found::Old,
            Some(&MARK) => {}
            Some(_) => return Found::Bad,
        }
        if b.len() != SAVE_LEN || b[1] != VERSION || sum(&b[..SAVE_LEN - 2]).to_le_bytes() != b[SAVE_LEN - 2..] {
            return Found::Bad;
        }
        Save::fields(&b[2..SAVE_LEN - 2]).filter(Save::makes_sense).map_or(Found::Bad, |s| Found::Good(Box::new(s)))
    }

    fn fields(b: &[u8]) -> Option<Save> {
        let mut at = b.iter().copied();
        let mut byte = || at.next();
        let mut s = Save { chapter: byte()?, beat: byte()?, ..Save::default() };
        for o in &mut s.order {
            *o = byte()?;
        }
        s.owned = u16::from_le_bytes([byte()?, byte()?]);
        s.known = byte()?;
        for n in 1..7 {
            s.pages[n] = Page {
                a: *Matter::ALL.get(byte()? as usize)?,
                b: *Matter::ALL.get(byte()? as usize)?,
                it: *Manner::ALL.get(byte()? as usize)?,
            };
            for w in s.rubbed[n].iter_mut().flatten() {
                *w = word_of(byte()?)?;
            }
            s.taken[n] = u32::from_le_bytes([byte()?, byte()?, byte()?, byte()?]);
            s.lamp[n] = byte()?;
            s.rough[n] = byte()?;
        }
        (s.margins, s.shifted, s.door) = (byte()?, byte()?, byte()?);
        s.door_today = byte()? != 0;
        s.door_tries = byte()?;
        s.woken = byte()? != 0;
        s.caught_up = byte()? != 0;
        s.lucid_told = byte()? != 0;
        s.next = byte()?;
        s.read = byte()? != 0;
        s.asleep = byte()?;
        (s.callum, s.tram, s.line, s.speed) = (byte()?, byte()?, byte()?, byte()?);
        s.gentle = byte()? != 0;
        s.noted = byte()? != 0;
        (s.beaten, s.under) = (byte()?, byte()?);
        s.reached = [byte()?, byte()?, byte()?];
        s.oath = byte()?;
        Some(s)
    }

    /// Nothing in it would send the game somewhere that isn't there.
    fn makes_sense(&self) -> bool {
        let finished = self.order.iter().take_while(|&&o| o != 0).count();
        let all: u8 = self.order.iter().filter(|&&o| (1..=6).contains(&o)).fold(0, |m, &o| m | 1 << o);
        self.chapter <= 11
            && (self.chapter < 10 || self.all_beaten())
            && self.beaten < 8
            && self.under <= 3
            && (0..3).all(|n| self.reached[n] as usize <= BEFORE[n])
            && self.oath <= 2
            && (self.beat as usize) < beats(self).len()
            && finished == self.chapter.min(6) as usize
            && self.order[finished..].iter().all(|&o| o == 0)
            && all.count_ones() as usize == finished
            && self.door as usize <= DOOR_STEPS.len()
            && self.next <= 6
            && self.asleep <= 7
            && self.speed <= 2
            && self.callum <= 3
            && self.tram <= 2
            && self.line as usize <= LAST_ENTRIES.len()
    }

    // ----------------------------------------------------------- what follows

    pub fn done(&self, place: usize) -> bool {
        self.order.contains(&(place as u8))
    }
    /// Dreams finished.
    pub fn dreams(&self) -> usize {
        self.chapter.min(6) as usize
    }
    pub fn lucid(&self) -> bool {
        self.dreams() >= 2
    }
    pub fn all_beaten(&self) -> bool {
        self.beaten == 7
    }
    pub fn owns(&self, w: Word) -> bool {
        self.owned & w.bit() != 0
    }
    /// Which dreams the stairwell has a door to.
    pub fn open(&self, place: usize) -> bool {
        match place {
            1 => true,
            2 | 3 => self.done(1),
            4 | 5 => self.done(2) && self.done(3),
            6 => self.done(4) && self.done(5),
            _ => false,
        }
    }
    /// How many doors that is.
    pub fn ways(&self) -> usize {
        (1..=6).filter(|&n| self.open(n)).count()
    }
    pub fn keepsake(&self, place: usize) -> bool {
        self.taken[place] >> keepsake_in(place) & 1 != 0
    }
}

pub const IN_TRIPLICATE: Page = Page { a: Matter::Paper, b: Matter::Paper, it: Manner::Copies };
/// Where in `map.things` the blank form is, in STACKS.
pub fn form_in_stacks() -> usize {
    static AT: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    *AT.get_or_init(|| Map::read(maps::dream(3)).things.iter().position(|t| t.kind == Kind::Form).expect("the form"))
}

/// Where in `map.things` a dream's keepsake is. The flat asks for all of them
/// every frame, so the maps are only read for it once.
pub fn keepsake_in(place: usize) -> usize {
    static AT: std::sync::OnceLock<[usize; 7]> = std::sync::OnceLock::new();
    AT.get_or_init(|| {
        std::array::from_fn(|n| {
            let things = Map::read(maps::dream(n)).things;
            // There is none in the stairwell.
            things.iter().position(|t| t.kind == Kind::Keepsake).unwrap_or(31)
        })
    })[place]
}

// ------------------------------------------------------------------ the beats

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Hour {
    Evening,
    /// 4:04.
    Dark,
    Day,
    /// The morning that isn't.
    False,
    Morning,
}

/// What is there while something is said.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum With {
    Nothing,
    Phone,
    Knock,
    /// As `log_view::draw_letter` numbers them.
    Letter(usize),
    Callers,
    Tram,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Beat {
    /// Something is said.
    Talk(Scene, Hour, With),
    /// Nights go by: `NIGHTS` by number.
    Nights(usize),
    /// Up and about in the flat, until you go to bed (or, when there is
    /// nothing left to dream, sit down at the desk).
    Home(Hour),
    /// The morning that isn't, until you try the door.
    FalseMorning,
    /// Callum asks.
    Ask,
    LastEntry,
    Report,
    /// The one word, in ink.
    Written,
    Crash,
    Curve,
    /// What is left of the door, all of it.
    Door,
    Street,
    LastLine,
    Credits,
    /// Inside the back cover, all of it.
    BackCover,
    /// The fourteenth of September.
    Hearing,
    /// The last page.
    InInk,
    LastCredits,
}

const COVER: Scene = &[(Who::Paper, COVERING_LETTER)];
const POST: Scene = &[(Who::None, POST_IT)];

pub fn beats(s: &Save) -> Vec<Beat> {
    use Beat::*;
    use Hour::*;
    use With::*;
    let mut v = Vec::new();
    let n = s.chapter as usize;
    match n {
        0 => v.extend([Talk(FIRST_EVENING, Evening, Phone), Talk(FIRST_DESK, Evening, Nothing)]),
        1..=6 => {
            if s.order[n - 1] == 5 {
                v.extend([
                    Talk(FALSE_MORNING, False, Nothing),
                    FalseMorning,
                    Talk(FALSE_TRAM, False, Tram),
                    Talk(FALSE_WAKING, Dark, Nothing),
                ]);
            }
            // The clocks go forward the night the second dream is finished.
            if n == 2 {
                v.push(Talk(FIVE_OH_FOUR, Dark, Nothing));
            }
            v.push(Nights(n - 1));
            // Before the roster, whichever dream that comes after: Joan is
            // told about the rice.
            if n == 2 {
                v.push(Talk(ADEYEMI, Day, Knock));
            }
            match s.order[n - 1] {
                1 => v.extend([Talk(COUNCIL, Day, Letter(0)), Talk(FRAN_CHORD, Evening, Phone)]),
                2 => v.push(Talk(ROSTER, Day, Phone)),
                3 => v.push(Talk(NO_CONTACT, Day, Letter(1))),
                4 => v.push(Talk(PRIYA_ENVELOPE, Day, Letter(2))),
                6 => v.extend([Talk(JO_AT_THE_DOOR, Day, Callers), Ask]),
                _ => {}
            }
        }
        7 => v.extend([
            Talk(LAST_EVENING, Evening, Nothing),
            LastEntry,
            Talk(NOT_A_DREAM, Evening, Nothing),
            Talk(COVER, Evening, Letter(3)),
            Report,
            Talk(OCTOBER, Evening, Letter(4)),
            Talk(PROBABLY, Evening, Nothing),
            Written,
            Talk(TOLD, Evening, Letter(2)),
            Crash,
            Curve,
            Talk(PRIYA_ASKS, Dark, Letter(2)),
        ]),
        8 => v.extend([
            Talk(FRAN_AGAIN, Evening, Phone),
            Talk(THE_FORM, Evening, Letter(5)),
            Talk(LAST_MORNING, Morning, Nothing),
            Talk(POST, Morning, Nothing),
            Door,
            Street,
            LastLine,
            Credits,
        ]),
        10 => v.extend([
            Talk(SIDE_BY_SIDE, Evening, Nothing),
            BackCover,
            Talk(ASKING, Evening, Letter(5)),
            Nights(6),
            Talk(JOAN_RINGS, Day, Phone),
            Talk(OFFICER, Day, Letter(1)),
            Talk(FOURTEENTH, Morning, Nothing),
            Hearing,
            Talk(COURT_HOME, Evening, Nothing),
            InInk,
            LastCredits,
        ]),
        _ => {}
    }
    match n {
        0..=6 => v.push(Home(Evening)),
        9 | 11 => v.push(Home(Morning)),
        _ => {}
    }
    v
}

// ------------------------------------------------------------------- the days

pub struct Days {
    pub save: Save,
}

impl Days {
    pub fn new(save: Save) -> Days {
        Days { save }
    }
    pub fn beat(&self) -> Beat {
        beats(&self.save)[self.save.beat as usize]
    }
    /// The beat is over.
    pub fn next(&mut self) {
        self.save.beat += 1;
        if self.save.beat as usize >= beats(&self.save).len() {
            self.chapter();
        }
    }
    fn chapter(&mut self) {
        self.save.chapter += 1;
        // It was all there already, and only had to be June first.
        if self.save.chapter == 9 && self.save.all_beaten() {
            self.save.chapter = 10;
        }
        self.save.beat = 0;
        self.save.door_today = false;
    }

    // --------------------------------------------------------------- the night

    /// Going to bed: which place you will be in, or why not yet.
    pub fn bed(&self) -> Result<usize, &'static str> {
        let s = &self.save;
        match (s.chapter, s.next) {
            (0, 0) => Ok(1),
            (6, 0) => Err(ONE_LEFT),
            (_, 0) => Ok(0),
            (_, n) if s.read => Ok(n as usize),
            _ => Err(BED),
        }
    }
    /// Fall asleep in a place, or go through one of the stairwell's doors.
    pub fn sleep(&mut self, place: usize) -> Night {
        let s = &mut self.save;
        s.asleep = place as u8 + 1;
        if place > 0 {
            s.known |= 1 << place;
            s.owned |= page_words(maps::dream(place).page);
            s.next = place as u8;
        }
        Night {
            place,
            page: if place == 0 { maps::dream(0).page } else { s.pages[place] },
            lamp: s.lamp[place].checked_sub(1),
            taken: s.taken[place],
            lucid: s.lucid(),
            shifted: s.shifted >> place & 1 != 0,
            empty: s.done(place),
            gentle: s.gentle,
        }
    }
    /// Call when something is taken, a lamp lit or a word written by one:
    /// from then on it is kept, however the night goes.
    pub fn keep(&mut self, sim: &Sim) {
        let (s, n) = (&mut self.save, sim.place);
        if n == 0 {
            return;
        }
        s.taken[n] = sim.taken;
        let lamp = sim.lamp.map_or(0, |l| l + 1);
        if lamp != s.lamp[n] {
            s.lamp[n] = lamp;
            s.rough[n] = 0;
        }
        for (blank, w) in [Word::Matter(sim.page.a), Word::Matter(sim.page.b), Word::Manner(sim.page.it)].into_iter().enumerate() {
            s.put(n, blank, w);
        }
        for (i, t) in sim.map().things.iter().enumerate() {
            if let Kind::Word(w) = t.kind {
                if sim.taken >> i & 1 != 0 {
                    s.owned |= w.bit();
                }
            }
        }
    }
    /// The night is over, and the dream isn't. What is said then.
    pub fn wake(&mut self, caught: bool) -> Vec<Line> {
        let s = &mut self.save;
        let n = (s.asleep as usize).saturating_sub(1);
        s.asleep = 0;
        s.read = false;
        let mut say: Vec<Line> = Vec::new();
        if n == 0 {
            return say;
        }
        if caught {
            s.rough[n] = s.rough[n].saturating_add(1);
            s.margins |= 1 << n;
        }
        if !s.woken {
            s.woken = true;
            say.extend(FIRST_WAKING.iter().chain(FIRST_WRITING));
        }
        if s.chapter >= 2 && !s.caught_up {
            s.caught_up = true;
            say.push((Who::None, FOUR_OH_FOUR_AGAIN));
        }
        if s.done(n) {
            s.next = 0;
        }
        say
    }
    /// You met it.
    pub fn finish(&mut self, place: usize) {
        let s = &mut self.save;
        s.asleep = 0;
        s.next = 0;
        s.read = false;
        // Finishing the first one without ever having woken from it would
        // leave its lines to turn up somewhere silly.
        s.woken = true;
        if !s.done(place) {
            s.order[s.chapter as usize] = place as u8;
            s.owned |= words_of(place);
            self.chapter();
        }
    }

    // ------------------------------------------------- what isn't in the log

    /// Whether anything is to be found: not until you know a dream for one.
    pub fn can_find(&self, which: usize) -> bool {
        let s = &self.save;
        s.lucid() && s.beaten >> which & 1 == 0 && matches!(self.beat(), Beat::Home(_))
    }
    /// STACKS, after she has gone: the aisles, the lamps and who is there are
    /// all to do with copies, so the form has two more under it.
    pub fn in_triplicate(&self, page: Page, taken: u32) -> bool {
        self.can_find(2) && self.save.done(3) && page == IN_TRIPLICATE && taken >> form_in_stacks() & 1 != 0
    }
    /// Down, or in, or under. Where you had got to.
    pub fn go_under(&mut self, which: usize) -> Deep {
        let s = &mut self.save;
        // Got to by the radio, it isn't a night: the page stays read over.
        s.read &= s.asleep == 0;
        (s.asleep, s.under) = (0, which as u8 + 1);
        Deep::new(which, s.reached[which] as usize, s.gentle)
    }
    /// Another room. The last three are always begun at the first of them.
    pub fn got_to(&mut self, d: &Deep) {
        self.save.reached[d.which] = self.save.reached[d.which].max(d.room.min(BEFORE[d.which]) as u8);
    }
    /// Back in the flat, having beaten it or not. True if that was the last.
    pub fn come_up(&mut self, beaten: Option<usize>) -> bool {
        let s = &mut self.save;
        s.under = 0;
        if s.done(s.next as usize) {
            s.next = 0;
        }
        if let Some(n) = beaten {
            s.beaten |= 1 << n;
        }
        let now = beaten.is_some() && s.all_beaten() && s.chapter == 9;
        if now {
            (s.chapter, s.beat) = (10, 0);
        }
        now
    }

    // ----------------------------------------------------------------- the log

    /// Write a word at the desk. An error is what the pen says.
    pub fn write(&mut self, place: usize, blank: usize, w: Word) -> Result<(), &'static str> {
        if let (true, 2, Word::Manner(m)) = (maps::dream(place).inked, blank, w) {
            return Err(IDA_REFUSES[m as usize]);
        }
        self.save.put(place, blank, w);
        Ok(())
    }
    /// The page has been read over: that is what you will dream.
    pub fn read_over(&mut self, place: usize) {
        self.save.next = place as u8;
        self.save.read = true;
    }
    /// What a bad waking left in the margin.
    pub fn margin(&self, place: usize) -> &'static str {
        if self.save.margins >> place & 1 != 0 { MARGINS[place] } else { "" }
    }
    /// After two bad wakings in one place, and after four.
    pub fn hint(&self, place: usize) -> &'static str {
        let lacks = |w: Word| !self.save.owns(w);
        match self.save.rough[place] {
            _ if self.save.done(place) => "",
            0 | 1 => "",
            _ if place == 1 && lacks(Word::Matter(Matter::Snow)) => FIND_SNOW,
            _ if place == 2 && lacks(Word::Manner(Manner::Follows)) => FIND_FOLLOWS,
            2 | 3 => HINTS[place][0],
            _ => HINTS[place][1],
        }
    }
    /// Whether the log offers to sleep on it.
    pub fn offers(&self, place: usize) -> bool {
        self.save.rough[place] >= 4 && self.save.shifted >> place & 1 == 0 && !self.save.done(place)
    }
    pub fn sleep_on_it(&mut self, place: usize) {
        self.save.shifted |= 1 << place;
        self.read_over(place);
    }
    /// The right-hand page, for a dream.
    pub fn facts(&self, place: usize) -> &'static [&'static str] {
        if self.save.done(place) { FACTS[place] } else { &[] }
    }

    // ---------------------------------------------------------------- the flat

    /// What there is to say about a thing in the flat. The bed, the desk and
    /// the door are for `game.rs`.
    pub fn look(&self, what: FlatSpot) -> &'static str {
        let n = self.save.dreams();
        match what {
            FlatSpot::Window => WINDOW[n],
            FlatSpot::Plant => PLANT[n],
            FlatSpot::Radio if self.save.chapter == 11 => RADIO_AFTER,
            FlatSpot::Radio => RADIO[n],
            FlatSpot::Clock => if self.ticks() { CLOCK_LATER } else { CLOCK },
            FlatSpot::Phone => PHONE,
            FlatSpot::Kitchen => match self.save.chapter {
                0 | 1 => ONE_CUP,
                _ if self.dish() => DISH,
                _ => NO_DISH,
            },
            FlatSpot::Report => if self.save.chapter >= 8 { REPORT_OPEN } else { REPORT_SHUT },
            FlatSpot::Keepsakes | FlatSpot::Bed | FlatSpot::Desk | FlatSpot::Door => "",
        }
    }
    /// Mrs Adeyemi's dish is here.
    pub fn dish(&self) -> bool {
        self.save.chapter >= 2 && self.save.door < 5
    }
    /// The clock has its batteries.
    pub fn ticks(&self) -> bool {
        self.save.chapter >= 3
    }
    /// Unopened, on the desk.
    pub fn envelopes(&self) -> usize {
        match self.save.chapter {
            0..=7 => 1 + self.save.done(4) as usize,
            _ => 0,
        }
    }
    /// Trying the door: the next step of it, or why not.
    pub fn door(&self) -> Result<usize, &'static str> {
        let s = &self.save;
        match s.door as usize {
            n if n >= DOOR_STEPS.len() => Err(DOOR_DONE),
            _ if s.door_today && s.chapter < 8 => Err(DOOR_NOT_YET),
            n => Ok(n),
        }
    }
    pub fn hand_on_door(&mut self) -> Nerve {
        self.save.door_tries = self.save.door_tries.saturating_add(1);
        Nerve::new(self.save.door as usize, self.save.door_tries as usize)
    }
    pub fn door_step(&mut self) {
        self.save.door += 1;
        self.save.door_today = true;
    }
}

impl Save {
    fn put(&mut self, place: usize, blank: usize, w: Word) {
        let p = &mut self.pages[place];
        let was = match (blank, w) {
            (0, Word::Matter(m)) => Word::Matter(std::mem::replace(&mut p.a, m)),
            (1, Word::Matter(m)) => Word::Matter(std::mem::replace(&mut p.b, m)),
            (2, Word::Manner(m)) => Word::Manner(std::mem::replace(&mut p.it, m)),
            _ => unreachable!("that word doesn't go in that blank"),
        };
        if was != w {
            self.read = false;
            let r = &mut self.rubbed[place][blank];
            match r.iter().position(|x| x.is_none()) {
                Some(i) => r[i] = Some(was),
                None => {
                    r.rotate_left(1);
                    r[2] = Some(was);
                }
            }
        }
    }
}

// ------------------------------------------------------------------- the door

/// A hand on the door. Breath goes up, whatever you do; and if you stay, it
/// comes down again by itself. Leaving is allowed at any time and costs
/// nothing, but only staying does it any good. It is quicker every time.
pub struct Nerve {
    /// 0 calm, 1 as bad as it gets.
    pub level: f32,
    held: f32,
    /// Frames, up and down again.
    up: f32,
    down: f32,
    pub done: bool,
}

impl Nerve {
    pub fn new(step: usize, tries: usize) -> Nerve {
        let quick = 0.88f32.powi(tries.saturating_sub(1).max(step) as i32);
        Nerve { level: 0.0, held: 0.0, up: 130.0 * quick, down: 420.0 * quick, done: false }
    }
    /// Once a frame while the hand is there. True when it has passed.
    pub fn stay(&mut self) -> bool {
        self.held += 1.0;
        self.level = if self.held < self.up {
            let k = self.held / self.up;
            k * k * (3.0 - 2.0 * k)
        } else {
            let k = ((self.held - self.up) / self.down).min(1.0);
            // Slow to turn, and then it goes.
            1.0 - k * k * (3.0 - 2.0 * k)
        };
        // The last of it hardly shows, so letting go then is not giving up.
        self.done = self.held > self.up && self.level < 0.02;
        self.done
    }
}

// ------------------------------------------------------------- the last entry

/// `At 23:41 I _.` Every pencil word is wrong. Three refusals and the page
/// has a hole in it.
#[derive(Default)]
pub struct LastEntry {
    pub tried: Vec<Word>,
}

impl LastEntry {
    pub const ENOUGH: usize = 3;
    pub fn write(&mut self, w: Word) -> &'static str {
        if !self.tried.contains(&w) {
            self.tried.push(w);
        }
        match w {
            Word::Manner(m) => LAST_REFUSES[m as usize],
            Word::Matter(Matter::Snow) => LAST_REFUSES_SNOW,
            Word::Matter(_) => LAST_REFUSES_MATTER,
        }
    }
    pub fn done(&self) -> bool {
        self.tried.len() >= Self::ENOUGH
    }
    /// How far through the page is rubbed, 0 to 1.
    pub fn hole(&self) -> f32 {
        (self.tried.len() as f32 / Self::ENOUGH as f32).min(1.0)
    }
}

// ------------------------------------------------------------------ the curve

/// What is to be done next at the curve.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Task {
    Lights,
    Callum,
    CallumOut,
    Jo,
    JoOut,
    /// To the foot of the hill; then away up it, and back when you like.
    Hill,
    Away,
    Kofi,
    /// On three.
    Lift,
    Ida,
    Stay,
    /// Everything has been said. You can get up when you want to.
    AsLongAsYouLike,
    Over,
}

/// THE CURVE: walking through what somebody wrote down. It can't go wrong and
/// it can't be hurried; each thing is done where it happened.
pub struct Curve {
    pub place: Place,
    pub you: Walker,
    pub task: Task,
    /// How many of `script::CURVE` are due to be on the page, and are; the
    /// last of them is still printing until `printing` is 1.
    due: usize,
    pub told: usize,
    pub printing: f32,
    /// How far up the hill you went.
    away: bool,
    lift: u32,
    /// Frames sat with Ida, holding X.
    pub stay: u32,
    pub holding: bool,
    /// Lines to say, for `game.rs` to take.
    pub say: Vec<Line>,
    pub steps: Vec<(f32, f32)>,
}

/// Frames of staying before each of `CURVE_WITH_IDA`, and before 109 and 110.
const WITH_IDA: [u32; 4] = [90, 330, 570, 860];
const CREW: [u32; 2] = [480, 1060];
const STAYED: u32 = 1240;

impl Curve {
    pub fn new() -> Curve {
        let map = Map::read(maps::dream(7));
        let (x, y) = middle(map.start);
        Curve {
            place: Place::new(map),
            you: Walker::at(x, y),
            task: Task::Lights,
            due: 0,
            told: 0,
            printing: 1.0,
            away: false,
            lift: 0,
            stay: 0,
            holding: false,
            say: Vec::new(),
            steps: Vec::new(),
        }
    }
    fn spot(what: maps::Beat) -> (f32, f32) {
        let b = maps::CURVE_BEATS.iter().find(|b| b.0 == what).expect("every beat is on the map");
        middle((b.1, b.2))
    }
    /// Where the next thing is.
    pub fn next(&self) -> Option<(f32, f32)> {
        use maps::Beat as B;
        Some(Self::spot(match self.task {
            Task::Lights => B::Lights,
            Task::Callum => B::Callum,
            Task::Jo => B::Jo,
            Task::CallumOut | Task::JoOut => B::Window,
            Task::Hill => B::Hill,
            Task::Kofi | Task::Lift => B::Kofi,
            Task::Ida | Task::Stay | Task::AsLongAsYouLike => B::Ida,
            Task::Away | Task::Over => return None,
        }))
    }
    pub fn near(&self) -> bool {
        self.next().is_some_and(|(x, y)| (x - self.you.x).hypot(y - self.you.y) < 26.0)
    }
    /// Whether Z does something here.
    pub fn can_act(&self) -> bool {
        self.near() && matches!(self.task, Task::Lights | Task::Callum | Task::Jo | Task::Kofi | Task::Ida)
    }
    /// Who is with you: 1 Callum, 2 Jo, 3 Kofi.
    pub fn with(&self) -> u8 {
        match self.task {
            Task::CallumOut => 1,
            Task::JoOut => 2,
            Task::Lift => 3,
            _ => 0,
        }
    }
    pub fn kofi_moved(&self) -> bool {
        self.task as u8 > Task::Lift as u8
    }
    pub fn crew(&self) -> f32 {
        ((self.stay as f32 - CREW[0] as f32) / 300.0).clamp(0.0, 1.0)
    }
    /// It has been a good while since the last thing was said.
    pub fn may_rise(&self) -> bool {
        self.task == Task::AsLongAsYouLike && self.stay > STAYED + 600
    }
    /// Up the hill nobody was looking, so there is nothing in ink.
    pub fn unwritten(&self) -> bool {
        self.task == Task::Away
    }
    /// The pencil, where it works. It changes how the hill looks, and nothing
    /// else.
    pub fn pencil(&mut self, m: Matter) -> Result<(), &'static str> {
        if !self.unwritten() {
            return Err(CURVE_INK);
        }
        let before = self.place.map.made.clone();
        let you = tile_at(self.you.x, self.you.y);
        let kofi = tile_at(Self::spot(maps::Beat::Kofi).0, Self::spot(maps::Beat::Kofi).1);
        let ok = rewrite(&mut self.place, 0, m, you, None).is_ok() && self.place.way(Feet::You, you, kofi).is_some();
        if !ok {
            self.place.map.made = before;
            return Err(UNDERFOOT);
        }
        Ok(())
    }

    pub fn update(&mut self, inp: Input) {
        self.steps.clear();
        // One paragraph at a time.
        if self.printing < 1.0 {
            self.printing = (self.printing + 1.0 / 70.0).min(1.0);
        } else if self.told < self.due {
            self.told += 1;
            self.printing = 0.0;
        }
        let sitting = matches!(self.task, Task::Stay | Task::AsLongAsYouLike | Task::Over | Task::Lift);
        if !sitting {
            let slow = if self.with() > 0 { 0.6 } else { 0.85 };
            let before = self.you.walked;
            let p = &self.place;
            self.you.walk(inp.dx, inp.dy, WALK * slow, &|x, y| {
                let t = tile_at(x, y);
                p.holds(Feet::You, t.0, t.1)
            });
            if (before / 14.0).floor() != (self.you.walked / 14.0).floor() {
                self.steps.push((self.you.x, self.you.y));
            }
        }
        let act = inp.act && self.can_act();
        let near = self.near();
        self.task = match self.task {
            Task::Lights if act => {
                self.due = 1;
                Task::Callum
            }
            Task::Callum if act => Task::CallumOut,
            Task::CallumOut if near => Task::Jo,
            Task::Jo if act => Task::JoOut,
            Task::JoOut if near => {
                self.due = 3;
                Task::Hill
            }
            Task::Hill if near => {
                self.due = 4;
                self.say.push((Who::None, CURVE_HILL));
                Task::Away
            }
            Task::Away => {
                let hill = Self::spot(maps::Beat::Hill);
                let kofi = Self::spot(maps::Beat::Kofi);
                let d = (self.you.x - hill.0).hypot(self.you.y - hill.1);
                self.away |= d > 48.0;
                // Turned round: on the way back past the foot of the hill, or
                // there already by another way.
                if self.away && d < 28.0 || (self.you.x - kofi.0).hypot(self.you.y - kofi.1) < 40.0 {
                    self.due = 5;
                    Task::Kofi
                } else {
                    Task::Away
                }
            }
            Task::Kofi if act => Task::Lift,
            Task::Lift => {
                self.lift += 1;
                if self.lift > 100 {
                    self.due = 7;
                    Task::Ida
                } else {
                    Task::Lift
                }
            }
            Task::Ida if act => Task::Stay,
            t => t,
        };
        if matches!(self.task, Task::Stay | Task::AsLongAsYouLike) {
            let was = self.holding;
            self.holding = inp.still;
            if self.holding {
                self.stay += 1;
                if let Some(i) = WITH_IDA.iter().position(|&t| t == self.stay) {
                    self.say.push(CURVE_WITH_IDA[i]);
                }
                if let Some(i) = CREW.iter().position(|&t| t == self.stay) {
                    self.due = 8 + i;
                }
                if self.stay >= STAYED {
                    self.task = Task::AsLongAsYouLike;
                }
            } else if was && self.task == Task::AsLongAsYouLike {
                self.task = Task::Over;
            }
        }
    }
}

impl Default for Curve {
    fn default() -> Curve {
        Curve::new()
    }
}

// ----------------------------------------------------------------- the street

/// June. One way along, everything comes up in its turn, and nothing can go
/// wrong.
pub struct Street {
    pub you: Walker,
    /// The next of `maps::STREET` to come to.
    pub next: usize,
    /// The one you are at, for a while after coming to it.
    pub near: Option<usize>,
    pub posted: bool,
    pub helping: bool,
    pub beans: f32,
    pub tram: Option<f32>,
    pub tram_doors: f32,
    pub aboard: bool,
    pub evening: f32,
    pub white: f32,
    /// The tram is there: get on, or let it go?
    pub asking: bool,
    /// Frames since you answered.
    since: Option<u32>,
    pub say: Vec<Line>,
    pub over: bool,
}

impl Street {
    pub fn new() -> Street {
        Street {
            you: Walker { fx: 1.0, fy: 0.0, ..Walker::at(maps::STREET[0].1 as f32, 0.0) },
            next: 1,
            near: Some(0),
            posted: false,
            helping: false,
            beans: 0.0,
            tram: None,
            tram_doors: 0.0,
            aboard: false,
            evening: 0.0,
            white: 0.0,
            asking: false,
            since: None,
            say: Vec::new(),
            over: false,
        }
    }

    /// `talking` is while something is being said: the world goes on, but you
    /// stand still.
    pub fn update(&mut self, inp: Input, talking: bool) {
        let at_stop = self.next >= maps::STREET.len();
        let stop_x = maps::STREET.last().unwrap().1 as f32;
        let free = !talking && !self.asking && !self.aboard && (!at_stop || self.since.is_some());
        let dx = if free { inp.dx } else { 0.0 };
        let speed = if inp.hurry { 1.7 } else { 1.05 };
        let (lo, hi) = (maps::STREET[0].1 as f32 - 40.0, maps::STREET_W as f32 - 10.0);
        self.you.walk(dx, 0.0, speed, &|x, _| x > lo && x < hi);
        self.helping &= talking;
        if self.helping {
            self.beans = (self.beans + 1.0 / 400.0).min(1.0);
        } else if self.beans > 0.0 {
            self.beans = 1.0;
        }
        if self.beans > 0.0 {
            self.evening = (self.evening + 1.0 / 1500.0).min(1.0);
        }
        if self.next < maps::STREET.len() && self.you.x >= maps::STREET[self.next].1 as f32 {
            self.near = Some(self.next);
            match maps::STREET[self.next].0 {
                Stop::Step => {}
                Stop::Look(i) => {
                    self.say.push((Who::Paper, STREET[i].1));
                    self.posted |= STREET[i].0 == "POST BOX";
                    // The tram that comes round, slowly.
                    if i == 3 {
                        self.tram = Some(self.you.x + 260.0);
                    }
                }
                Stop::Plot => {
                    self.say.extend(KOFI_AT_THE_PLOT);
                    self.helping = true;
                    self.beans = 0.01;
                }
                Stop::TramStop => {
                    self.say.extend(TRAM_STOP);
                    self.tram = Some(stop_x - 420.0);
                }
            }
            self.next += 1;
        }
        // The first tram goes by; the second draws up.
        let at_stop = self.next >= maps::STREET.len();
        if let Some(x) = &mut self.tram {
            if !at_stop {
                *x -= 0.9;
                if *x < self.you.x - 420.0 {
                    self.tram = None;
                }
            } else if self.since.is_none_or(|t| t < 90) {
                let gap = stop_x + 30.0 - *x;
                *x += (gap * 0.02).clamp(0.0, 1.6);
                let there = gap < 4.0;
                let open = if there && self.since.is_none_or(|t| t < 50) { 1.0 } else { 0.0 };
                self.tram_doors += (open - self.tram_doors) * 0.06;
                self.asking = there && !talking && self.since.is_none() && self.tram_doors > 0.8;
            } else {
                self.tram_doors *= 0.9;
                *x += ((self.since.unwrap() - 90) as f32 * 0.02).min(2.2);
                if self.aboard {
                    self.you.x = *x - 60.0;
                }
            }
        }
        if let Some(t) = &mut self.since {
            *t += 1;
            if *t > 330 {
                self.white = (self.white + 0.01).min(1.0);
                self.over = self.white >= 1.0;
            }
        }
    }
    /// 0 get on, 1 let it go.
    pub fn answer(&mut self, n: usize) {
        self.asking = false;
        self.aboard = n == 0;
        self.since = Some(0);
        self.say.push((Who::None, TRAM_CHOICE[n].1));
    }
}

impl Default for Street {
    fn default() -> Street {
        Street::new()
    }
}
