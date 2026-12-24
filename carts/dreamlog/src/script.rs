//! Every line of text in the game, in the order it is met. Nothing else in
//! the cart should hold a sentence.
//!
//! Lines are at most [`MAX_LINE`] characters of ASCII, which is three rows of
//! the text box. Narration has no speaker. `PAPER` is something read.

pub const MAX_LINE: usize = 105;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Who {
    None,
    Ellis,
    Fran,
    Adeyemi,
    Joan,
    Jo,
    Callum,
    Kofi,
    Priya,
    Ida,
    Paper,
    Coroner,
}
use Who::*;

impl Who {
    pub fn name(self) -> &'static str {
        match self {
            None | Paper => "",
            Ellis => "ELLIS",
            Fran => "FRAN DOYLE",
            Adeyemi => "MRS ADEYEMI",
            Joan => "JOAN, CONTROL",
            Jo => "JO REID",
            Callum => "CALLUM",
            Kofi => "KOFI OSEI",
            Priya => "PRIYA NAIR",
            Ida => "IDA COLE",
            Coroner => "THE CORONER",
        }
    }
}

pub type Line = (Who, &'static str);
pub type Scene = &'static [Line];

/// A question with answers, and what follows each.
pub struct Ask {
    pub lead: Scene,
    pub answers: &'static [(&'static str, Scene)],
    pub after: Scene,
}

// ------------------------------------------------------------------ the front

pub const NOTE: &[&str] = &[
    "This is about a fatal tram accident,",
    "guilt, nightmares, and being unable",
    "to leave home. A child is in danger",
    "and survives. Suicide is mentioned",
    "once. In the dreams you are followed",
    "and chased; there are no sudden scares.",
    "",
    "Stop whenever you like: it keeps your",
    "place. It is a story, not treatment.",
];

// ------------------------------------------------------------------- the days

/// Tuesday 17 March 2026, evening.
pub const FIRST_EVENING: Scene = &[
    (None, "Tuesday 17 March. The phone. You let it go six rings, which is the rule."),
    (Fran, "Ellis? It's Fran, sleep clinic. You said evenings were better. Have you still got the notebook?"),
    (Ellis, "I've got a notebook."),
    (Fran, "Good. So it's not clever. You write the dream down. Then you change it. Anything you like."),
    (Fran, "Then you read the new one over before bed. Ten minutes. That's the whole thing."),
    (Ellis, "Change it to what?"),
    (Fran, "I'm not allowed to say. Honestly, that's in the guidance. You pick."),
    (Fran, "Don't start with the worst one. Start with one you could tell somebody at a bus stop."),
    (Ellis, "Tram stop."),
    (Fran, "I'm so sorry."),
    (Ellis, "No. It's fine. It was quite funny."),
    (Fran, "This is something to be going on with, all right? You're still on the list for the proper therapy."),
    (Fran, "And I ask everybody this. Have you thought about ending your life?"),
    (Ellis, "Not lately."),
    (Fran, "Thank you for telling me. If it was lately, who would you ring?"),
    (Ellis, "The number on the fridge. Then you."),
    (Fran, "That's the right way round. Same time in a couple of weeks?"),
    (Ellis, "I'll be in."),
];

pub const FIRST_DESK: Scene = &[
    (None, "A notebook. You write DREAM LOG on the front, and feel stupid, and leave it."),
    (None, "Two pages. The left one is for the dream. You use a pencil, because of the changing."),
    (None, "The right one is for what happened. That's in ink. There isn't much on it."),
];

pub const FIRST_BED: Scene = &[(None, "You haven't dreamt it yet tonight. You know what it'll be. Lights off.")];

/// The first waking, whatever caused it.
pub const FIRST_WAKING: Scene = &[
    (None, "4:04. The ceiling. Your heart going like someone on the stairs."),
    (None, "Write it down, then. While it's still got its edges."),
];

pub const FIRST_WRITING: Scene = &[
    (None, "It's shorter than it felt. Three lines. You could rub any of it out."),
    (None, "Choose a word, and put another over it. Then read it over, and go back to bed."),
];

/// Read while the words of the new page go by and the radio plays.
pub const READ_OVER: &str = "Read it over. Hold Z.";

/// Said over the black when nights go by. One set per gap, in order.
pub const NIGHTS: [&[&str]; 7] = [
    &["Wednesday. Same dream.", "Thursday. Same dream.", "Friday. Slept."],
    &["Monday. Same dream.", "Tuesday. No dream. Awake.", "Wednesday. Something else."],
    &["Thursday. Same dream.", "Friday. Same dream.", "Saturday. Same dream.", "Sunday. Slept till five."],
    &["Tuesday. Didn't write.", "Wednesday. Didn't write.", "Thursday. Wrote."],
    &["Monday. Same dream.", "Tuesday. Same dream, but shorter."],
    &["Friday. Slept.", "Saturday. Slept.", "Sunday. Same dream. Well."],
    &["July. Nothing.", "August. Nothing. Beans.", "September. The phone."],
];

/// Fran's one small study. After the first dream is finished.
pub const FRAN_CHORD: Scene = &[
    (Fran, "It moved? That's good. No, don't tell me what it means, I only do the sheet. Sleep, out of ten?"),
    (Ellis, "Four."),
    (Fran, "Four's a number. There's one more bit, if you want. It's from one small study, in Switzerland."),
    (Fran, "They played a chord while people read theirs over. Then the same chord, quietly, once they slept."),
    (Fran, "It wasn't people like you, I should say. They left out anyone who'd had an actual something happen."),
    (Ellis, "But it's just a chord."),
    (Fran, "It's just a chord. You've got a radio? Find one note you can stand and leave it on."),
];

pub const COUNCIL: Scene = &[
    (Paper, "HARROWMOOR COUNCIL. ALLOTMENTS. Plot 14. Our letter of 2 February gave you 28 days to clear it."),
    (Paper, "This is withdrawn, as the plot is evidently in use. Please disregard. Water is back on 1 April."),
    (Ellis, "In use."),
];

pub const ADEYEMI: Scene = &[
    (None, "A knock. Not the hard kind."),
    (Adeyemi, "It's only 4B. You needn't open it. I can hear you're there, dear, I can hear everything. That's why."),
    (Adeyemi, "You shout. Four o'clock, five past. Fourteen months. I'm not complaining. Well. I am complaining."),
    (Ellis, "I'm sorry. I didn't know it was out loud."),
    (Adeyemi, "I've put a dish down. It's rice. I'm going in now, so you can fetch it without anybody looking."),
    (Adeyemi, "I'd like the dish back."),
];

/// Sunday 29 March: the clocks went forward in the night.
pub const FIVE_OH_FOUR: Scene = &[
    (None, "5:04, by the little green numbers on the radio."),
    (None, "It's never 5:04. You look at it for a long time."),
    (None, "The clocks went forward. The radio did it by itself, and you didn't. You're still an hour behind."),
    (None, "It isn't the clock. It's me."),
];
/// The next waking after it.
pub const FOUR_OH_FOUR_AGAIN: &str = "4:04 again. It took me six days to catch up.";

/// Not posted to anybody: the roster, and a call.
pub const ROSTER: Scene = &[
    (None, "In the drawer: last winter's roster, folded small. You flatten it out."),
    (Paper, "MARR. MARR. LEWIN (VACANT). MARR. LEWIN (VACANT), COVER MARR. Finish 01:10. Start 11:25."),
    (None, "You ring the depot. You know the number the way you know your own teeth."),
    (Joan, "Control. Oh. Hello, love."),
    (Ellis, "I was looking at the roster."),
    (Joan, "It was all within the limits. I checked. I've checked it a lot of times since, if that's any good."),
    (Ellis, "I know it was."),
    (Joan, "I'm not meant to ring you. You rang me, so. I'm still going to hang up now. Are you eating?"),
    (Ellis, "Rice."),
    (Joan, "Good."),
];

pub const NO_CONTACT: Scene = &[
    (Paper, "From the liaison officer. Mr Alan Cole has asked that there be no contact from you, by any means."),
    (Paper, "This isn't a legal order. It's what he has asked for, and I'm passing it on as he put it."),
    (None, "You get out a clean sheet anyway. 'Dear Mr Cole.'"),
    (None, "It takes until dark. You fold it, and put his name on it, and put it in the drawer."),
    (None, "It isn't for posting. He asked."),
];

pub const PRIYA_ENVELOPE: Scene = &[
    (None, "A thick envelope. Round handwriting. It's been in water at some point, or the pen has."),
    (Paper, "'Ellis. I heard you don't remember it. I do. I've written it down in case you ever want it."),
    (Paper, "Also I want to ask you something, and you can say no. It's on the last page. Priya N., from the back.'"),
    (None, "You put it on the desk with the other one, the big one, that came in January."),
    (None, "Two things you haven't opened. It's getting to be a pile."),
];

/// A morning that isn't one.
pub const FALSE_MORNING: Scene = &[
    (None, "Light. You slept through. You actually slept through."),
    (None, "Birds. The kettle. You should ring Fran."),
];
pub const FALSE_CLOCK: [&str; 3] = [
    "Ten past eight.",
    "Twenty to three. You must have misread it.",
    "The hands are on the wrong side of the glass.",
];
pub const FALSE_LOG: &str = "Your handwriting. It says something different each time you get to the end of the line.";
pub const FALSE_WINDOW: &str = "A lovely morning. There isn't any street.";
pub const FALSE_DOOR: &str = "No chain. No locks. It swings open like a door in an advert.";
pub const FALSE_TRAM: Scene = &[
    (None, "Tram 9, at the kerb of your landing, with all its lights on."),
    (None, "Five people sitting down, facing the front. They've got their coats on. Nobody's cross."),
    (None, "The driver's seat is empty and still warm."),
    (Callum, "Are we going?"),
];
pub const FALSE_WAKING: Scene = &[
    (None, "4:04. Dark. The real ceiling, with the real crack."),
    (None, "You read the clock twice. It says the same thing twice. All right."),
];

/// The chain is off by now, or comes off for this.
pub const JO_AT_THE_DOOR: Scene = &[
    (None, "Friday. A knock at a height you're not used to, and then one at the usual height."),
    (Jo, "It's Jo Reid. We were... It's Jo Reid. You wrote back and said a Friday."),
    (Jo, "We're not meant to talk about it. Not before September."),
    (Jo, "So we're not going to. We were passing. We're getting chips."),
];

pub const CALLUMS_QUESTION: Ask = Ask {
    lead: &[(Callum, "Were you asleep?")],
    answers: &[
        (
            "Yes.",
            &[
                (Callum, "Mum said they're not certain."),
                (Jo, "Callum."),
                (Callum, "I fall asleep in cars."),
                (Callum, "I'm not allowed to drive them."),
            ],
        ),
        (
            "They think so.",
            &[
                (Callum, "What do YOU think?"),
                (Ellis, "Yes."),
                (Callum, "What's it like?"),
                (Ellis, "It isn't like anything."),
            ],
        ),
        (
            "I don't remember.",
            &[(Callum, "That's not what I asked."), (Ellis, "No."), (Ellis, "Yes. I think so. Yes.")],
        ),
    ],
    after: &[
        (Callum, "Have the police still got my sledge?"),
        (Ellis, "I think they have."),
        (Callum, "It's MAY."),
        (Jo, "I ran for that tram. I think about that. I wanted you to know somebody else does."),
        (Jo, "I'm not here to make you feel better."),
        (Ellis, "No."),
        (Jo, "Right. Well."),
        (None, "You hear them all the way down. He jumps the last three of every flight."),
    ],
};

// ------------------------------------------------------------------- the flat

/// What the door asks, a step at a time.
pub const DOOR_STEPS: [(&str, &str); 7] = [
    ("The chair is under the handle. You could put it back at the desk.", "It's a chair. It goes with the desk."),
    ("The chain. You could take it off and leave it off.", "It swings a bit, and stops."),
    ("The spyhole. You could look.", "The landing. A light on a timer. Nobody. It isn't even interesting."),
    ("The latch. You could open it. Only that.", "The air's different. Somebody has been frying onions since about 1970."),
    ("The landing. You could stand on it.", "The dish. You take it back to 4B, and wash it first."),
    ("The stairs. Four flights. You could sit on the top one.", "Concrete, cold through your trousers. A bike. Somebody's post."),
    ("The step. You could stand on the step.", "The street, the actual one. A dog looks at you and has seen worse."),
];
pub const DOOR_ASK: &str = "Hand on it. Hold Z, and stay until it passes.";
pub const DOOR_LEFT: &str = "Not today, then. It'll still be there. That's the trouble with doors.";
pub const DOOR_NOT_YET: &str = "One thing a day. You're not training for the Olympics.";
pub const DOOR_DONE: &str = "Out, any time. That's all it's for.";

/// By how many dreams are finished.
pub const WINDOW: [&str; 7] = [
    "The street. Your light's the only one on. No. There's one.",
    "Someone's cut the hedge opposite. You missed all the noise it must have made.",
    "Rain, and the last tram going by with its lights on. You stood back from the glass before you knew.",
    "The library's got its evening hours back. A light, and a person putting chairs up.",
    "You can smell the baths when the wind's right. Chlorine and chips.",
    "They're building flats where the foundry was. They've kept the gate.",
    "It stays light till nine. You can see all the way up to Hill Top.",
];
pub const PLANT: [&str; 7] = [
    "A pot of soil. You water it anyway. You can't remember if there's anything in it.",
    "A green thread, the width of a hair.",
    "Two leaves. It's a bean. It must have been in the soil from the plot.",
    "It leans at the window.",
    "It wants something to climb. You give it a pencil.",
    "It's got to the top of the pencil.",
    "It wants to be outside. It isn't subtle about it.",
];
pub const CLOCK: &str = "It says 4:04, whenever you look. The battery went that week. You left it.";
pub const CLOCK_LATER: &str = "Mrs Adeyemi left batteries in with the rice. Two. It ticks. You'd forgotten it ticked.";
pub const PHONE: &str = "It's got a proper bell. You keep it because it's harder to look at than to answer.";
pub const RADIO: [&str; 7] = [
    "Between stations. Somebody a long way under it, reading something out.",
    "One note, and hiss. You leave it on. It's company.",
    "Two notes. You didn't touch it.",
    "Three. It's nearly something.",
    "Four. If you hum the one that's missing it stops being sad.",
    "Five. It would do. It sounds like somebody waiting for a lift.",
    "Six. There it is. It was the bottom one.",
];
/// Under the static: the names, as they come clear, by dream finished.
pub const NAMES_READ: [&str; 6] = ["...Osei, Kofi...", "...Reid, Joanne...", "...Cole, Ida...", "...Nair, Priya...", "...", "...Reid, Callum..."];
pub const REPORT_SHUT: &str = "The report. It came in January. It's as thick as a phone book, and you have not opened it.";
pub const BED: &str = "Read it over first. Then bed.";
pub const DISH: &str = "Mrs Adeyemi's dish. It's got a rooster on it. She wants it back.";

// ----------------------------------------------------------------- the dreams

pub const PLACES: [&str; 8] =
    ["THE STAIRWELL", "THE ALLOTMENT", "THE TERMINUS", "THE STACKS", "THE BATHS", "THE FOUNDRY", "THE HILL", "THE CURVE"];
pub const PRESENCES: [&str; 8] =
    ["", "THE KEEPER", "THE CONDUCTOR", "THE LIBRARIAN", "THE ATTENDANT", "THE FOREMAN", "THE DRIFT", ""];

/// The pencil page. `_` is a blank, in the order matter A, matter B, manner.
pub const ENTRIES: [&[&str]; 7] = [
    &[],
    &["Gran's allotment, at night.", "The paths are _.", "The ditch is _.", "Something there _ me."],
    &["The terminus. No trams.", "The track is _.", "The shelters are _.", "Something there _ me."],
    &["The library, after closing.", "The aisles are _.", "The lamps are _.", "She _."],
    &["The baths. Nobody's in.", "The pool is _.", "The lanes are _.", "Something there _ me."],
    &["The foundry, going.", "The floor is _.", "The air is _.", "Something there _ me."],
    &["The hill, in the dark.", "The way up is _.", "The top is _.", "It _ me."],
];

pub const STAIRWELL_SIGNS: [&str; 3] = [
    "Every landing has your door on it.",
    "4C. 4C. 4C. The stairs only go down.",
    "The timer light goes off if you stand still. You wave an arm, like at work.",
];

/// Things to read, in the order they are placed in each map.
pub const SIGNS: [&[&str]; 7] = [
    &[],
    &[
        "PLOT 14. The board's in Gran's paint.",
        "Twine, cut to length, hung on a nail. She never cut it to length.",
        "Bean canes, tied at the top. These are new.",
        "A flask, still warm.",
    ],
    &[
        "LAST TRAM 23:40. The clock over it says 23:39, and works.",
        "The timetable has one name on it, all the way down.",
        "PLEASE HAVE YOUR EXACT LIFE READY.",
        "A poster. ARE YOU FIT FOR DUTY? Somebody has written: YES, WHY",
    ],
    &[
        "RETURNS. It's full of forms. PLEASE COMPLETE ALL THREE COPIES. Nobody has.",
        "SPEED AT BATHS CURVE. Dated June. Stamped RECEIVED.",
        "SPEED AT BATHS CURVE. Dated September. A different driver. Stamped RECEIVED.",
        "NEAR MISS, BATHS CURVE. Dated October. RECEIVED. They're all in different drawers.",
    ],
    &[
        "NO RUNNING. NO DIVING. NO SLEEPING.",
        "The depth's painted on the side: 1.2, 1.2, 1.2, 1.2.",
        "You'd know where you were if there was anything to go by.",
        "A row of lockers. One's got a wet footprint going in and none coming out.",
    ],
    &[
        "THIS MACHINE STOPS IF YOU LET GO.",
        "The handle's warm. It wants about the weight of a hand.",
        "DAYS SINCE. The number's been taken down to be repainted.",
        "A clocking-in card. In, in, in, in.",
    ],
    &[
        "HILL TOP. Request stop.",
        "A window, on its own, standing in the snow. It's open. You used to open the window.",
        "You used to stand up for this bit, and sing.",
        "'You all right for the last one?' It's just written there, in the snow, in Joan's writing.",
        "'I'm fine.'",
    ],
];

/// The first bad waking in each dream leaves this in the margin.
pub const MARGINS: [&str; 7] = [
    "",
    "It had something in its hands. You don't chase someone with your hands full.",
    "She was looking past you. At the doors.",
    "She turned her head at the noise. Only the noise.",
    "It was going along the edge, touching the wall. It couldn't see either.",
    "When you put your hand up, it put its hand up.",
    "It never got any faster. You just got slower.",
];

/// Offered after two bad wakings, and more plainly after four.
pub const HINTS: [[&str; 2]; 7] = [
    ["", ""],
    ["What if the paths had been cut? What's softer than brambles?", "Snow on the paths. And let it wait for you."],
    ["The doors only stay open while someone stands there.", "Let it come after you. Hold the doors till it's through."],
    ["She can't see you. What's quiet underfoot?", "Snow in the aisles. Then walk up to her desk."],
    ["What gives light, and won't mind the water?", "Put something bright down the lanes, and something you can cross in the pool."],
    ["The handle doesn't care if you're awake. Only if you're heavy.", "Leave it standing on the handle, and write that it waits."],
    ["You've tried going faster.", "Stop by a lamp. Hold still. Let it come."],
];

/// Instead of those, while the word they lead to hasn't been found.
pub const FIND_SNOW: &str = "There was a word lying by the ditch, this side, across from him.";
pub const FIND_FOLLOWS: &str = "You keep stepping out of the wind. Where was it taking you?";

/// Seen clearly: what each one says and gives.
pub const MEETINGS: [Scene; 7] = [
    &[],
    &[
        (None, "He's old, and holding a spade the way you'd hold a rail on a tram."),
        (Kofi, "You'll want to mind the edge there. I've only just done it."),
        (None, "He gives you a key with a paper label. SHED. It's Gran's writing."),
    ],
    &[
        (None, "She's out of breath. Work shoes, and a tabard. She wasn't chasing. She was running for it."),
        (Jo, "Oh, thank you. Thank you for waiting. He's just coming."),
        (None, "She gives you a ticket. One adult, one child. You held the doors. You remember that."),
    ],
    &[
        (None, "A desk, with a lamp. She doesn't look up. She's marking her place with a bus ticket."),
        (Ida, "We close at five."),
        (None, "There's a letter by her hand. It's to the tramway. It's about the draughts."),
        (Paper, "'...and the light over the third seat has been out since the clocks changed, so one can't read."),
        (Paper, "Also I do think they take that corner by the baths rather fast. Yours, I. Cole (Miss).'"),
        (None, "She turns the page. You haven't got anything to say to her. You had a year to think of something."),
    ],
    &[
        (None, "She's got a towel round her, and her shoes on. She's counting under her breath."),
        (Priya, "Four, and me. Four, and me. Did you see where the driver went?"),
        (None, "She gives you her whistle. It's got a pea in it. It's very loud in here, even when you don't."),
    ],
    &[
        (None, "It's your uniform. It's your face, near enough, with nobody using it."),
        (None, "One hand's on the handle. It's fast asleep. It's holding it down perfectly well."),
        (None, "You take the glove off it, gently, so as not to wake you."),
    ],
    &[
        (None, "It comes up behind the eyes, like snow. It isn't angry. It's got nothing against you at all."),
        (None, "And then there's just a boy, with a sledge, cross about the rain."),
        (Callum, "Are you coming down or are you just standing there?"),
        (None, "He gives you the rope to hold while he does up his glove."),
    ],
];

/// The ink page: what each dream leaves you knowing.
pub const FACTS: [&[&str]; 7] = [
    &[],
    &["Gran's plot is kept. Not by me.", "K. Osei broke his wrist. He is 72 now."],
    &["Eleven days in fourteen. All within the limits.", "I held the doors forty seconds. She was running."],
    &[
        "Four people wrote in about that curve.",
        "Nobody put them side by side.",
        "27 December. I braked late at the curve. I told nobody.",
    ],
    &["No sign, no light, no mark on the approach.", "P. Nair counted us. She got to five. I was six."],
    &["The handle needs about a hand's weight.", "It can't tell if the hand's asleep."],
    &[
        "I knew. Window open, standing up, singing.",
        "Joan asked if I was all right for the last one. I said I was fine.",
        "Snow. My own breath. The lights of the tram, behind me.",
    ],
];

/// In STACKS, the fourth form.
pub const BLANK_FORM: Scene = &[
    (None, "NEAR MISS, BATHS CURVE. It isn't stamped. It isn't filled in, either."),
    (None, "It's yours. You know because it's got your tea on it."),
    (None, "Three weeks before. You came to that corner and it was just there. You braked. It was fine."),
    (None, "You took a form and put it in your locker and thought: they'll only say I was tired."),
];

/// Something small, belonging to before: found, and then as seen in the flat.
pub const KEEPSAKES: [(&str, &str); 7] = [
    ("", ""),
    ("A tin of plant labels. PEAS. PEAS? NOT PEAS.", "Gran's labels. NOT PEAS has gone in the pot."),
    ("Your first badge. It says TRAINEE, and you've polished it.", "TRAINEE. You were so pleased you wore it to the shops."),
    ("A library card. You were seven. It's signed in capitals.", "Your library card. 'I. Cole' is stamped on the back. It was always her."),
    ("A swimming badge, 25 metres, never sewn on.", "25 METRES. Mum was going to sew it on."),
    ("A tram token, brass, cast in the town.", "An old token. It says GOOD FOR ONE JOURNEY."),
    ("A mitten on a string. The string goes up a sleeve that isn't there.", "One mitten. You had a sledge once, too."),
];

// -------------------------------------------------------------- the pen's say

pub const UNDERFOOT: &str = "Not while I'm standing on it.";
pub const UNDER_IT: &str = "Not while it's standing there.";
pub const CANT_WRITE_HERE: &str = "Not here. By a lamp, or at the desk.";
pub const LUCID: Scene = &[
    (None, "You look at the sign, and away, and back. It says something else."),
    (None, "Oh. You're asleep. This is one of those."),
    (None, "There's a pencil behind your ear. By a lamp, there'd be light enough to write."),
];
pub const SLEEP_ON_IT: &str = "Sleep on it. (Something will have shifted.)";

/// In the order CHASES, LISTENS, WAITS, FOLLOWS, LEADS, COPIES.
pub const IDA_REFUSES: [&str; 6] = [
    "Not her.",
    "She does. That one's right.",
    "She wasn't waiting for you.",
    "She isn't yours to move.",
    "She isn't yours to move.",
    "No.",
];

// ------------------------------------------------------------- the last entry

pub const LAST_EVENING: Scene = &[
    (None, "You sit down to write the one you haven't written."),
    (None, "Left page. Pencil. 'At 23:41 I'"),
];
pub const LAST_LINE: &str = "At 23:41 I _.";
/// The same order as [`IDA_REFUSES`].
pub const LAST_REFUSES: [&str; 6] = [
    "Nothing was chasing you.",
    "You'd have heard the bell.",
    "You weren't waiting for anything.",
    "You were in front.",
    "You were driving.",
    "There was only one of you.",
];
pub const LAST_REFUSES_SNOW: &str = "There was snow. It wasn't that.";
pub const LAST_REFUSES_MATTER: &str = "It wasn't made of anything.";
pub const NOT_A_DREAM: Scene = &[
    (None, "You've rubbed a hole in the page."),
    (None, "There's nothing there to change. That one isn't a dream."),
    (None, "The report's on the desk. It has been there since January."),
];
/// Numbered as the report is. The player turns the pages.
pub const REPORT: &[(&str, &str)] = &[
    ("Cover", "Overturning of a tram at Baths Curve, Harrowmoor, 17 January 2025."),
    ("Page 2", "The purpose of this report is to prevent another. It does not say who is to blame, or liable."),
    ("41", "The driver held the doors for about 40 seconds at Hill Top so that two passengers could board."),
    ("58", "Four reports of trams taking the curve fast had been received in seven months. None was linked."),
    ("63", "There was nothing at the lineside to tell a driver, at night, how near the curve was."),
    ("71", "The handle was held down throughout. It can't tell a resting hand from a sleeping one."),
    ("77", "The roster was within the operator's limits. The limits didn't take account of turnrounds like these."),
    ("80", "We asked every driver about earlier difficulty at the curve. Three told us of some."),
    ("94", "It is probable that the driver was asleep for some seconds before the curve."),
    ("95", "The tramway held four reports of speed at this curve. It had not considered them together."),
];
/// The other envelopes in the pile, opened with it.
pub const COVERING_LETTER: &str =
    "'I can't tell you whose fault it was. I can tell you what happened. Please do ring if it would help.'";
pub const OCTOBER: Scene = &[
    (None, "Under it, one from October. The draft, 'for your comments, by 21 November.'"),
    (None, "So they'd asked. You look at paragraph 80 again. Three drivers told them."),
];
pub const PROBABLY: Scene = &[
    (None, "Probably."),
    (None, "You read it twice. It says the same thing twice."),
    (None, "It isn't a pencil word. You use the pen, and the other page."),
];
pub const LAST_WRITTEN: &str = "At 23:41 I was probably asleep.";
pub const TOLD: Scene = &[
    (None, "I don't remember the next part. I was told it."),
    (None, "Then you open Priya's, because it's no use stopping there."),
];

// ------------------------------------------------------------------ the curve

/// Told, not remembered. A key goes past the first one.
pub const CURVE_CRASH: &str = "96. The tram overturned at 23:41 and 50 seconds, and slid for 26 metres.";
/// Before the hill, on it, and after.
pub const CURVE: &[Line] = &[
    (Paper, "101. The driver, who had a head injury, turned on the emergency lighting by hand."),
    (Paper, "102. The driver passed a child, then his mother, out through the back window."),
    (Priya, "He wouldn't let go of the sledge so you put them both through. The sledge was fine. It was hilarious."),
    (Paper, "104. The driver was then seen to walk away uphill. This was for about nine minutes."),
    (Paper, "105. The driver came back. The driver can't say why, for either, and we don't speculate."),
    (Paper, "106. The driver and a passenger moved a second passenger, who could not breathe as he lay."),
    (Priya, "That was me. I'd walked past him to get to the others. You said 'on three' and went on two."),
    (Paper, "109. The first crew arrived at 23:58. They freed the fourth passenger at 00:23."),
    (Paper, "110. The driver was asked twice to move, and did not."),
];
/// Pencil works here only between the paragraphs, where nobody was looking.
pub const CURVE_GAP: &str = "Nobody wrote this bit down. You could use the pencil. (Enter)";
pub const CURVE_INK: &str = "That's in ink.";
pub const CURVE_HILL: &str = "Nobody saw this part. You can turn round when you like.";
pub const CURVE_STAY: &str = "Hold X, and stay.";
pub const CURVE_RISE: &str = "You can get up when you like.";
pub const CURVE_WITH_IDA: &[Line] = &[
    (Priya, "It was twenty-five minutes. They left that out. You have to do the sum."),
    (Priya, "She was telling you about a book somebody'd had since 1998."),
    (Priya, "Then they sent me up to the road with a blanket, so I don't know what she said after that."),
    (Priya, "One of you was singing. I could hear it from the road. I don't know which."),
];
/// The question on the last page of the letter.
pub const PRIYA_ASKS: Scene = &[
    (Priya, "So that's my question. Do you know what she said? I moved everyone else first. I need to know."),
    (None, "You don't know. You'd give a great deal to."),
    (None, "You write back and say so. It's a short letter. You post that one."),
];

// -------------------------------------------------------------------- the end

pub const LAST_MORNING: Scene = &[
    (None, "Ten to seven."),
    (None, "You look at it twice."),
];
/// Between the last dream and June.
pub const THE_FORM: Scene = &[
    (None, "You get the form out. It's been in with the roster. It's still got your tea on it."),
    (None, "You fill it in. 27 December, 23:41, Baths Curve. 'I braked late. I was tired. I told nobody.'"),
    (None, "It goes to the solicitor, for the coroner. It might change things. It isn't in the report."),
    (None, "One letter you don't send. One you do."),
];
/// Fran's second call, about the third week of May.
pub const FRAN_AGAIN: Scene = &[
    (Fran, "It's only me and the sheet. Sleep, out of ten?"),
    (Ellis, "Six. Seven on Sunday."),
    (Fran, "Look at you. Your letter's come, for the therapy. July. It's hard work, that one. I won't lie."),
    (Fran, "Then you don't need me. I'm not being nice, it's how the service is set up."),
    (Ellis, "Did it work for the others? The writing?"),
    (Fran, "Some of them. I've got a man who's had the same bear for thirty years. He feeds it now."),
    (Fran, "Have you thought about ending your life?"),
    (Ellis, "No."),
    (Fran, "Right. That's my sheet done."),
];
pub const POST_IT: &str = "June. There's a form to post. You've got your shoes on.";
pub const STREET: &[(&str, &str)] = &[
    ("LIBRARY", "Evening hours, Tuesdays and Thursdays. A card in the window: IDA'S SHELF. TAKE ONE. BRING IT BACK."),
    ("POST BOX", "The form, to the solicitor. In it goes. You put your hand in after it, in case. It's gone."),
    ("BATHS CURVE", "Two new signs, and a light, and a line on the road. And flowers. Somebody changes the water."),
    ("BATHS CURVE", "You stand there about as long as it takes. A tram comes round, slowly. The driver doesn't know you."),
    ("FOUNDRY GATE", "They've kept the gate. It isn't attached to anything."),
];
pub const KOFI_AT_THE_PLOT: Scene = &[
    (Kofi, "You're standing on my shallots."),
    (Ellis, "It's my gran's plot."),
    (Kofi, "They're my shallots."),
    (Kofi, "Doctor said use the wrist. Nobody was using this. I did think you might come and shout at me."),
    (Ellis, "I'm not really a shouter. Apparently I am."),
    (Kofi, "I won't talk about it with a spade in my hand. I'll say one thing and then it's beans."),
    (Kofi, "You were on it too. I'm not saying it again."),
    (Kofi, "Now hold that. No. Up. Have you never tied in a bean?"),
];
pub const TRAM_STOP: Scene = &[
    (None, "The stop. The board says two minutes. It says two minutes for quite a while."),
    (None, "Here it comes. Its doors open. It isn't asking anything."),
];
pub const TRAM_CHOICE: [(&str, &str); 2] = [
    ("Get on.", "You sit behind the third light. It works. Nobody looks up."),
    ("Let it go.", "The doors wait. Then they close. You walk, and it's further than you remember, and that's fine."),
];
pub const LAST_ENTRY_ASK: &str = "Tonight's page. One line.";
pub const LAST_ENTRIES: [&str; 5] = [
    "Went out.",
    "Went out. Came back.",
    "The beans are in.",
    "Slept.",
    "Inquest is 14 September. I'll be there.",
];
pub const CREDITS: &[&str] = &[
    "DREAMLOG",
    "",
    "The inquest opens in September.",
    "",
    "This is a story. The treatment is real,",
    "and so is the chord. If any of it is",
    "near to home, there are people to ring:",
    "",
    "UK and Ireland: Samaritans, 116 123",
    "US and Canada: 988",
    "Elsewhere: findahelpline.com",
    "",
    "Thank you for staying.",
];

// ------------------------------------------------------- what isn't in the log

/// The places under the places. Nothing in the game says that they are there.
pub const UNDER: [&str; 3] = ["LOWER GROUND", "THE EXCHANGE", "TRIPLICATE"];
pub const UNDER_WHO: [&str; 3] = ["THE CARETAKER", "THE ENGAGED TONE", "THE EXAMINER"];

pub const UNDER_FIRST: [Scene; 3] = [
    &[
        (None, "You don't wave an arm. You've never not waved an arm."),
        (None, "It turns out the light was hiding a flight. The stairs only go down."),
    ],
    &[
        (None, "You hold your breath, so there's only the one thing to listen to. The hiss opens."),
        (None, "A room full of sockets. It's the depot, if the depot was only telephones."),
        (None, "Every one of them has the sticker on it. You must have seen that sticker every day you worked there."),
    ],
    &[
        (None, "The form's back. There are three of it, stuck together at the top. White, pink, yellow."),
        (Paper, "PLEASE COMPLETE ALL THREE COPIES. DO NOT DETACH. PRESS HARD."),
        (None, "You press hard."),
    ],
];

/// Said on coming into a room: how it works, as it comes up, and no more.
pub const UNDER_ROOMS: [[&str; 7]; 3] = [
    [
        "The light goes off if you stand still. This time that's what you want. Z puts it on again.",
        "",
        "TIMER SET SHORT TO SAVE CURRENT. You'll have to hurry. (A)",
        "Two coats on hooks, where nobody could have hung them. In the dark they aren't coats.",
        "One coat. Uniform issue. It's between you and wherever this goes. It steps down off its hook.",
        "It picks itself up. It's going to watch its feet now. It won't follow on to nothing, if you wait there.",
        "It's hung itself up twice. That isn't fair. Nobody says anything about fair.",
    ],
    [
        "Z takes a cord up. Walk it to its other half. Back up and it winds in. X lets it go.",
        "Nobody can step over a live line. You can't either.",
        "",
        "There's only so much cord. TRUNK CALLS WILL BE CUT OFF.",
        "Engaged. Engaged. It can't cross a line that's been plugged in. Give it less and less room.",
        "It's got quicker. It bends towards whoever's talking. In a socket it can't touch you.",
        "Two of them. Of course. It takes two to be engaged.",
    ],
    [
        "Z hands the sheet in, and it's all done again with you in it as you were. X tears this one up.",
        "Three sheets to a set. Two of them can hold a door for you.",
        "",
        "",
        "Somebody's coming with a red pen. In the box you're in order. It wants all three boxes at once.",
        "It strikes out whoever's moving, and the nearest first. You could give it somebody to follow.",
        "SIGN HERE. AND HERE. AND HERE.",
    ],
];

/// Beaten: what each of them had on it.
pub const UNDER_LAST: [Scene; 3] = [
    &[
        (None, "It lands three flights down, and this time it doesn't get up. It's only your coat."),
        (None, "There's a label through the buttonhole, on string. It isn't your writing. It isn't Gran's."),
        (Paper, "PROPERTY RETAINED. MARR, E. 1 coat. 1 glove, left. 1 radio handset, key stuck down."),
        (None, "They sent you that list, the first spring. You signed for it. You read as far as 'coat'."),
    ],
    &[
        (None, "It hasn't the room to be engaged. It thins out, and it's a dialling tone, and then it's a sticker."),
        (Paper, "ALL CALLS ON THIS LINE, AND ALL RADIO TRAFFIC, ARE RECORDED AND KEPT."),
        (None, "You must have leant on that every night you worked there."),
    ],
    &[
        (None, "Three of you stand very still in three boxes. The pen goes along the row, and hasn't anything to add."),
        (Paper, "NAME OF INTERESTED PERSON. MARR, E. DOCUMENT ASKED FOR."),
        (None, "The rest is blank. White copy to the coroner. Pink to file. Yellow, retain."),
        (None, "It came with the first letter, that word. Interested person. You thought they were being rude."),
    ],
];

/// Inside the back cover, in pencil: written in the dark, on three nights.
pub const BACK_COVER: [&str; 3] = [
    "They kept the radio out of my cab. The key was stuck down.",
    "All radio traffic is recorded and kept.",
    "An interested person can ask for a document. I'm one.",
];
/// What stands on the shelf for each, under the keepsakes.
pub const UNDER_SHELF: [&str; 3] = [
    "A string label. You don't remember taking it off anything.",
    "A brass plug on a bit of cord. It isn't plugged into anything.",
    "A yellow slip, too faint to read. RETAIN, it says at the bottom.",
];

pub const SIDE_BY_SIDE: Scene = &[
    (None, "You drop the log, and it lands on its face, open at the wrong end."),
    (None, "Inside the back cover. Your writing, from three different nights. You'd never put them side by side."),
];
pub const ASKING: Scene = &[
    (None, "If the key was down, it was sending."),
    (None, "If it was sending, somebody has it. Not what happened. You know what happened. The sound of it."),
    (None, "You don't have to. It might make things worse. Priya asked you a question, and you said you didn't know."),
    (None, "One sheet, to the solicitor, for the coroner. You press hard."),
];
pub const JOAN_RINGS: Scene = &[
    (Joan, "It's Joan. I'm ringing you, so that's me in trouble. They've been for the disc."),
    (Joan, "Channel two. An open mic, from eighteen minutes to twelve. I logged it as a fault, Ellis. 'Stuck key'."),
    (Joan, "It was making that noise over everybody. I had four crews to talk to. So I turned it down."),
    (Ellis, "Did you listen to it?"),
    (Joan, "I turned it down, love. It went on for forty-one minutes, and I turned it down."),
    (Ellis, "You had four crews to talk to."),
    (Joan, "Yes. Well. I'm just telling you it's there."),
];
pub const OFFICER: Scene = &[
    (Paper, "From the coroner's officer. The recording is a document, and you may have it before the hearing."),
    (Paper, "Mr Cole has been told of it. He asks that it be played once, in the room, with the doors shut."),
    (Paper, "He has not asked who applied. He asks me to say that he will use the other door."),
    (None, "You write back: in the room, then. Once."),
];
pub const FOURTEENTH: Scene = &[
    (None, "Monday 14 September. Ten to seven. You look at it once."),
    (None, "Shoes. Chain. Latch. Landing. Stairs. It's a thing you do now, on the way to other things."),
    (None, "The tram goes round by the baths, slowly, with its new light on."),
];

/// The room.
pub const COURT: Scene = &[
    (None, "It's just a room. There's a jug. The chairs are the kind that stack."),
    (None, "Priya has sat on the end of a row so that there's somewhere to go. Kofi's in a suit with soil on it."),
    (None, "A man at the other side, by the other door, with his coat on his knee. You look at the jug."),
    (Coroner, "This isn't a trial. We're here for who, and when, and where, and how. Nobody's to be blamed in here."),
    (Coroner, "I've one question for the driver. I must say you needn't answer, if it might be used against you."),
    (Coroner, "Had you ever had any difficulty at that curve?"),
];
pub const COURT_ANSWERS: [(&str, Scene); 2] = [
    (
        "Yes. I braked late, three weeks before.",
        &[
            (Ellis, "Yes. On the 27th of December I braked late there. I was tired. I took a form, and I didn't hand it in."),
            (None, "It's quite short, out loud."),
            (Coroner, "Thank you."),
        ],
    ),
    (
        "I'd rather not answer.",
        &[
            (Ellis, "I'd rather not answer that."),
            (Coroner, "That's quite all right. I have your form. I'll read it, and you needn't add to it."),
            (None, "She reads it. It's the same three sentences, in a better voice. It's still you that wrote it."),
        ],
    ),
];
pub const COURT_TAPE: Scene = &[
    (Coroner, "There's a recording. It has not been played before. It has the last forty-one minutes of a radio."),
    (Coroner, "Anybody may go out. Anybody may ask me to stop it, at any time, and I will."),
    (None, "Nobody goes out."),
];
pub const COURT_HOLD: &str = "Hold X, and listen. Let go, and it stops.";
pub const COURT_RISE: &str = "That's all there is. Let go when you like.";

/// What is on it: the time, who, and what. `Song` is so many lines of the
/// tune, by one of them or both.
pub enum Heard {
    Said(Who, &'static str),
    Song { lines: usize, both: bool },
}
pub const TAPE: &[(&str, Heard)] = {
    use Heard::*;
    &[
        ("23:42", Said(None, "(Glass. A long way off, a bell that has got stuck.)")),
        ("23:43", Said(Ida, "Well. That was the corner, I suppose.")),
        ("23:43", Said(Ida, "Don't shout, Ida. They're busy.")),
        ("23:44", Said(Ellis, "(a long way off) Arms up. That's it. And the sledge. All right, and the sledge.")),
        ("23:45", Said(None, "(Somebody walks away. It's uphill. You can hear that it's uphill.)")),
        ("23:46", Said(Ida, "Oh. Well, I should think I would, too.")),
        ("23:47", Said(None, "(Snow makes a sound, on glass. Nobody comes.)")),
        ("23:48", Said(Ida, "Nobody's listening, so.")),
        ("23:48", Song { lines: 2, both: false }),
        ("23:52", Said(None, "(She goes back to the beginning. There's nobody to tell her to stop.)")),
        ("23:54", Said(None, "(Somebody walks down.)")),
        ("23:54", Said(Ellis, "Was somebody singing?")),
        ("23:54", Said(Ida, "I shouldn't think so.")),
        ("23:56", Said(Ellis, "On three.")),
        ("23:56", Said(Priya, "That was two!")),
        ("23:58", Said(Ida, "There you are. Sit down before you fall down. Is the little boy out?")),
        ("23:58", Said(Ellis, "He's out. He's cross.")),
        ("23:59", Said(Ida, "Good. Cross is very good.")),
        ("00:02", Said(Ida, "There's a man has had 'Bees and How to Keep Them' since 1998. I see him in Boots.")),
        ("00:02", Said(Ida, "We both look at the toothpaste.")),
        ("00:06", Said(Ellis, "I think I was asleep.")),
        ("00:06", Said(None, "(Four seconds. It's a long time, on a tape.)")),
        ("00:06", Said(Ida, "Yes. I thought you might have been.")),
        ("00:07", Said(Ellis, "I'm sorry.")),
        ("00:07", Said(Ida, "I'm not going to do that one, dear. It's rather a big one, and I'm cold.")),
        ("00:07", Said(Ida, "You could stay, though. I'd like it if somebody stayed.")),
        ("00:08", Said(Ellis, "All right.")),
        ("00:11", Said(Ida, "The girl who was counting. She's done all the others first. Quite right.")),
        ("00:11", Said(Ida, "I'd have been cross if she hadn't. Somebody might tell her. She's got the face of a worrier.")),
        ("00:11", Said(Ellis, "I'll tell her.")),
        ("00:14", Said(Ida, "Do you know the second verse?")),
        ("00:14", Said(Ellis, "No.")),
        ("00:14", Said(Ida, "Nor do I. Off we go.")),
        ("00:15", Song { lines: 4, both: true }),
        ("00:19", Said(None, "(A man's voice. 'Driver. Can you move back for us?' They go on singing.)")),
        ("00:20", Said(None, "('Driver?')")),
        ("00:22", Said(Ida, "Go on, now. You've been very good company.")),
        ("00:23", Said(None, "(A saw starts. Then the battery goes.)")),
    ]
};

pub const COURT_AFTER: Scene = &[
    (None, "Nobody moves the jug."),
    (None, "Priya has got both hands over her mouth. She's laughing, or it isn't laughing. It's five rows away."),
    (Priya, "I have not got the face of a worrier."),
    (None, "It's all right to laugh, it turns out. The coroner does. She writes something down."),
    (Coroner, "Does it help you to say why you came back down the hill?"),
    (Ellis, "No. It might have been the singing. Probably."),
    (Coroner, "Probably will do."),
    (None, "It isn't over. There's a week of it, and none of it's this. Then they'll say how, and it won't say who."),
    (None, "The man goes out by the other door, with his coat on. He doesn't look round. You didn't ask him to."),
    (None, "He's humming. You don't think he knows. He's got the second verse wrong, too."),
];
pub const COURT_HOME: Scene = &[
    (None, "You said you'd tell her. It took you twenty months, and she was in the room. But you did say."),
    (None, "The log. There's one page left, on the right."),
];
/// The last page, in ink.
pub const TOLD_AT_LAST: [&str; 5] = [
    "She said to tell Priya. Priya's been told.",
    "She didn't say it was all right.",
    "She said stay, and I stayed.",
    "I don't know why I came back. Probably.",
    "It was both of us singing.",
];
pub const LAST_CREDITS: &[&str] = &[
    "DREAMLOG",
    "",
    "Four people wrote in about a curve.",
    "Three lines were in the back of a book.",
    "Somebody has to put them side by side.",
    "",
    "An inquest doesn't say whose fault it",
    "was. This one will take a week. The",
    "beans are over. The shallots are in.",
    "",
    "If any of it is near to home, there",
    "are people to ring:",
    "",
    "UK and Ireland: Samaritans, 116 123",
    "US and Canada: 988",
    "Elsewhere: findahelpline.com",
    "",
    "Thank you for listening.",
];
/// The radio, and the report, once it has been heard.
pub const RADIO_AFTER: &str = "Six notes, and nobody under it. You turn it off, and it's just quiet. It's quite a nice quiet.";

// ------------------------------------------------ added while building the game

/// Where the save should be, a save from the game that was here before.
pub const OLD_SAVE: &[&str] = &[
    "There was another notebook here.",
    "It was somebody else's dream, and the",
    "pages don't fit this one. It has been",
    "put away. This one starts at the front.",
];
/// Or one that can't be read.
pub const BAD_SAVE: &[&str] = &[
    "The notebook has got wet, or something",
    "has. The pages won't come apart.",
    "",
    "This one starts at the front.",
];
/// Bed, when every dream has been dreamt but one.
pub const ONE_LEFT: &str = "There's one you haven't written. It'll be there in bed as well.";
/// Bed, when the stairs have another door open.
pub const BED_BACK: &str = "Back into the one you read over.";
pub const BED_STAIRS: &str = "See where the stairs go.";
/// The other answer to [`SLEEP_ON_IT`].
pub const NOT_YET: &str = "Not yet.";
/// The side by the sink, before there is a dish.
pub const ONE_CUP: &str = "One cup, one plate, one fork. It keeps the washing-up down. That's what you'd say, if anyone asked.";
/// And once the dish has gone back.
pub const NO_DISH: &str = "A space where the dish was. You wash the cup that's in it.";
pub const REPORT_OPEN: &str = "The report. It opens by itself at paragraph 94, now.";
pub const NO_KEEPSAKES: &str = "The shelf. You keep meaning to put something on it.";
/// The first time a lamp is written by.
pub const NOTHING_TO_WRITE: &str = "Nothing to write yet. You haven't dreamt it.";

/// Every line in the file that goes in the text box, for the tests.
#[cfg(test)]
pub fn all_lines() -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    let scenes: &[Scene] = &[
        FIRST_EVENING, FIRST_DESK, FIRST_BED, FIRST_WAKING, FIRST_WRITING, FRAN_CHORD, COUNCIL, ADEYEMI,
        FIVE_OH_FOUR, ROSTER, NO_CONTACT, PRIYA_ENVELOPE, FALSE_MORNING, FALSE_TRAM, FALSE_WAKING,
        JO_AT_THE_DOOR, CALLUMS_QUESTION.lead, CALLUMS_QUESTION.after, BLANK_FORM, LUCID, LAST_EVENING, OCTOBER, THE_FORM, FRAN_AGAIN,
        NOT_A_DREAM, PROBABLY, TOLD, CURVE, CURVE_WITH_IDA, PRIYA_ASKS, LAST_MORNING, KOFI_AT_THE_PLOT, TRAM_STOP,
        SIDE_BY_SIDE, ASKING, JOAN_RINGS, OFFICER, FOURTEENTH, COURT, COURT_TAPE, COURT_AFTER, COURT_HOME,
    ];
    v.extend(UNDER_FIRST.iter().chain(&UNDER_LAST).chain(COURT_ANSWERS.iter().map(|a| &a.1)).flat_map(|s| s.iter().map(|l| l.1)));
    v.extend(UNDER_ROOMS.iter().flatten().chain(&BACK_COVER).chain(&UNDER_SHELF).chain(&TOLD_AT_LAST).chain([&COURT_HOLD, &COURT_RISE, &RADIO_AFTER]));
    v.extend(TAPE.iter().filter_map(|t| if let Heard::Said(_, l) = &t.1 { Some(*l) } else { Option::None }));
    v.extend(scenes.iter().chain(MEETINGS.iter()).chain(CALLUMS_QUESTION.answers.iter().map(|a| &a.1)).flat_map(|s| s.iter().map(|l| l.1)));
    v.extend(DOOR_STEPS.iter().chain(KEEPSAKES.iter()).chain(TRAM_CHOICE.iter()).flat_map(|p| [p.0, p.1]));
    v.extend(REPORT.iter().chain(STREET.iter()).map(|p| p.1));
    v.extend(SIGNS.iter().chain(FACTS.iter()).flat_map(|s| s.iter().copied()));
    v.extend(HINTS.iter().flatten());
    for list in [&WINDOW[..], &PLANT, &RADIO, &FALSE_CLOCK, &STAIRWELL_SIGNS, &MARGINS, &IDA_REFUSES, &LAST_REFUSES] {
        v.extend(list);
    }
    v.extend([
        CURVE_GAP, CURVE_INK, CURVE_RISE, FIND_SNOW, FIND_FOLLOWS, COVERING_LETTER, FOUR_OH_FOUR_AGAIN, DOOR_ASK, DOOR_LEFT, DOOR_NOT_YET, DOOR_DONE, CLOCK, CLOCK_LATER, PHONE, REPORT_SHUT, BED, DISH, ONE_CUP, FALSE_LOG,
        FALSE_WINDOW, FALSE_DOOR, UNDERFOOT, UNDER_IT, CANT_WRITE_HERE, CURVE_CRASH, CURVE_HILL, POST_IT, ONE_LEFT, NO_DISH, REPORT_OPEN, NO_KEEPSAKES, NOTHING_TO_WRITE, BED_BACK, BED_STAIRS, NOT_YET,
    ]);
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_fits_its_box_and_the_font() {
        for l in all_lines() {
            assert!(l.len() <= MAX_LINE, "{} characters: {l}", l.len());
            assert!(l.is_ascii(), "not in the font: {l}");
        }
        assert!(NOTE.iter().chain(CREDITS).chain(LAST_CREDITS).chain(OLD_SAVE).chain(BAD_SAVE).all(|l| l.len() <= 39 && l.is_ascii()));
    }
}
