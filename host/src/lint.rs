//! `--lint`: what in a cart the sound chip has changed under, or could now do
//! for it. It reads the cart's code, then plays the cart for a while with the
//! buttons going and listens to its sound calls.

use crate::audio::{modular, modular::src, VOICES};
use crate::cart::{self, is_ours, Options, Runtime, SoundCall};
use crate::input::{key, Input};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;
use wasmparser::{FuncType, ModuleArity, Operator, Parser, Payload, SubType, TypeRef};

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    /// The cart doesn't work.
    Error,
    /// It works, but something in it does nothing, or no longer nothing.
    Warning,
    /// It's fine; the chip could do this part of it.
    Hint,
}

#[derive(Debug)]
pub struct Finding {
    pub level: Level,
    pub text: String,
}

/// Sets the input for a frame.
pub type Script<'a> = &'a dyn Fn(u32, &mut Input);

/// The sound functions from when there were four channels.
const FIRST: [&str; 10] =
    ["snd_wave", "snd_noise", "snd_freq", "snd_vol", "snd_pan", "snd_env", "snd_filter", "snd_on", "snd_off", "snd_master"];

/// Sound functions whose first argument isn't a channel.
const NO_CHANNEL: [&str; 3] = ["snd_master", "snd_sample", "snd_echo"];

/// Lint a cart, or every cart in a folder, and say what was found. An error
/// means some cart is broken.
pub fn run(path: &Path, fuel: u64, frames: u32, script: Option<Script>) -> Result<(), String> {
    let carts = if path.is_dir() { crate::browser::scan(path).into_iter().map(|c| c.0).collect() } else { vec![path.to_path_buf()] };
    if carts.is_empty() {
        return Err(format!("no carts in {}", path.display()));
    }
    let mut count = [0; 3];
    let mut broken = 0;
    for cart in &carts {
        println!("{}", cart.display());
        let found = check(cart, fuel, frames, script);
        if found.is_empty() {
            println!("  nothing to do");
        }
        broken += found.iter().any(|f| f.level == Level::Error) as u32;
        for f in &found {
            count[f.level as usize] += 1;
            let name = ["error", "warning", "hint"][f.level as usize];
            println!("  {name:<8} {}", cart::wrap(&f.text, 88).replace('\n', "\n           "));
        }
    }
    let many = |n: usize, what: &str| format!("{n} {what}{}", if n == 1 { "" } else { "s" });
    println!("\n{}: {}, {}, {}", many(carts.len(), "cart"), many(count[0], "error"), many(count[1], "warning"), many(count[2], "hint"));
    if broken > 0 { Err(format!("{} broken", many(broken as usize, "cart"))) } else { Ok(()) }
}

/// Everything worth saying about one cart, worst first.
pub fn check(path: &Path, fuel: u64, frames: u32, script: Option<Script>) -> Vec<Finding> {
    let error = |text: String| vec![Finding { level: Level::Error, text }];
    let bytes = match std::fs::read(path).map_err(|e| format!("can't be read: {e}")).and_then(|b| {
        wat::parse_bytes(&b).map(|b| b.into_owned()).map_err(|e| format!("isn't a cart: {e}"))
    }) {
        Ok(b) => b,
        Err(e) => return error(e),
    };
    match cart::bad_imports(&bytes) {
        Err(e) => return error(e),
        Ok(bad) if !bad.is_empty() => return bad.into_iter().flat_map(error).collect(),
        _ => {}
    }
    let code = read_code(&bytes).unwrap_or_default();
    let mut rt = Runtime::listen(path, &Options { fuel, seed: 1, persist: false, record: false });
    for f in 0..frames {
        if rt.error.is_some() || rt.console().quit {
            break;
        }
        let input = &mut rt.console_mut().input;
        input.begin_frame();
        match script {
            Some(s) => s(f, input),
            None => fiddle(f, input),
        }
        rt.frame();
        rt.console_mut().audio.take();
    }
    let calls = rt.console_mut().calls.take().unwrap_or_default();
    let mut found = Vec::new();
    if let Some(e) = &rt.error {
        found.push(Finding { level: Level::Error, text: format!("stops at frame {}: {e}", rt.console().frame) });
    }
    channels(&code, &calls, &mut found);
    refusals(&calls, &mut found);
    loose_ends(&calls, &mut found);
    by_hand(&calls, &mut found);
    cut_off(&code, &calls, &mut found);
    found.sort_by_key(|f| f.level);
    found
}

/// Somebody playing: past the title, then about, pressing things. Keys and the
/// pointer too, for carts that read those.
fn fiddle(f: u32, i: &mut Input) {
    let mut rnd = (f / 24 + 1).wrapping_mul(0x9E37_79B9);
    rnd ^= rnd >> 15;
    let bits = match f {
        0..30 => 0,
        // START, then A, for a frame or two each.
        30..32 | 90..92 => 1 << crate::input::BTN_START,
        60..62 | 120..122 | 150..152 => 1 << crate::input::BTN_A,
        32..160 => 0,
        // A direction for a while, with A, B, X or Y tapped now and then.
        _ => 1 << (rnd % 4) | if f % 24 < 6 { 1 << (crate::input::BTN_A + (rnd >> 8) % 4) } else { 0 },
    };
    i.buttons = bits;
    i.keys = [false; 256];
    let keys = [b'A', b'D', b'W', b'S', key::SPACE, b'E', b'R', key::SHIFT, key::ENTER];
    for (n, &k) in keys.iter().enumerate() {
        i.keys[k as usize] = bits & 1 << n != 0;
    }
    i.mouse_inside = f >= 160;
    i.mouse = (40 + (f * 3 % 240) as i32, 30 + (f * 2 % 120) as i32);
    i.mouse_buttons = (f >= 160 && f % 40 < 4) as u32;
    i.motion = if f >= 160 { (((rnd >> 16) % 9) as f32 - 4.0, 0.0) } else { (0.0, 0.0) };
}

// ------------------------------------------------------------------ the code

/// What the cart's code says about its sound.
#[derive(Default)]
struct Code {
    /// The sound functions it imports.
    sound: BTreeSet<String>,
    /// Channels written out in calls to them.
    channels: BTreeMap<i32, BTreeSet<String>>,
}

impl Code {
    /// Whether it was made for four channels, as far as anyone can tell.
    fn is_old(&self) -> bool {
        self.sound.iter().all(|s| FIRST.contains(&s.as_str()))
    }
}

#[derive(Default)]
struct Types {
    types: Vec<SubType>,
    funcs: Vec<u32>,
}

impl ModuleArity for Types {
    fn sub_type_at(&self, i: u32) -> Option<&SubType> {
        self.types.get(i as usize)
    }
    fn type_index_of_function(&self, f: u32) -> Option<u32> {
        self.funcs.get(f as usize).copied()
    }
    fn tag_type_arity(&self, _: u32) -> Option<(u32, u32)> {
        None
    }
    fn func_type_of_cont_type(&self, _: &wasmparser::ContType) -> Option<&FuncType> {
        None
    }
    fn sub_type_of_ref_type(&self, _: &wasmparser::RefType) -> Option<&SubType> {
        None
    }
    fn control_stack_height(&self) -> u32 {
        0
    }
    fn label_block(&self, _: u32) -> Option<(wasmparser::BlockType, wasmparser::FrameKind)> {
        None
    }
}

/// Find the sound imports and the channel numbers written out in the code:
/// ones in places that playing for a while may not get to.
fn read_code(bytes: &[u8]) -> Result<Code, wasmparser::BinaryReaderError> {
    let mut code = Code::default();
    let mut types = Types::default();
    let mut sound: HashMap<u32, (String, usize)> = HashMap::new();
    for payload in Parser::new(0).parse_all(bytes) {
        match payload? {
            Payload::TypeSection(s) => {
                for group in s {
                    types.types.extend(group?.into_types());
                }
            }
            Payload::ImportSection(s) => {
                for import in s.into_imports() {
                    let import = import?;
                    let (TypeRef::Func(ty) | TypeRef::FuncExact(ty)) = import.ty else { continue };
                    if is_ours(import.module) && import.name.starts_with("snd_") {
                        code.sound.insert(import.name.to_string());
                        let args = types.sub_type_at(ty).and_then(|t| types.sub_type_arity(t)).map_or(0, |a| a.0);
                        if !NO_CHANNEL.contains(&import.name) {
                            sound.insert(types.funcs.len() as u32, (import.name.to_string(), args as usize));
                        }
                    }
                    types.funcs.push(ty);
                }
            }
            Payload::FunctionSection(s) => {
                for ty in s {
                    types.funcs.push(ty?);
                }
            }
            Payload::CodeSectionEntry(body) => {
                // The numbers on the stack, as far as they are written out;
                // forgotten wherever the code branches or joins.
                let mut stack: Vec<Option<i32>> = Vec::new();
                for op in body.get_operators_reader()? {
                    let op = op?;
                    if let Operator::Call { function_index } = &op {
                        if let Some((name, args)) = sound.get(function_index) {
                            let ch = stack.len().checked_sub(*args).and_then(|i| stack[i]);
                            if let Some(ch) = ch {
                                code.channels.entry(ch).or_default().insert(name.clone());
                            }
                        }
                    }
                    match op {
                        Operator::I32Const { value } => stack.push(Some(value)),
                        op => match op.operator_arity(&types) {
                            Some((pops, pushes)) if !branches(&op) => {
                                stack.truncate(stack.len().saturating_sub(pops as usize));
                                stack.extend((0..pushes).map(|_| None));
                            }
                            _ => stack.clear(),
                        },
                    }
                }
            }
            _ => {}
        }
    }
    Ok(code)
}

fn branches(op: &Operator) -> bool {
    use Operator::*;
    matches!(op, Block { .. } | Loop { .. } | If { .. } | Else | End | Br { .. } | BrIf { .. } | BrTable { .. } | Return | Unreachable)
}

// ----------------------------------------------------------------- the calls

/// "2", "2 and 3", "1, 2 and 3".
fn list<T: std::fmt::Display>(items: impl IntoIterator<Item = T>) -> String {
    let v: Vec<String> = items.into_iter().map(|i| i.to_string()).collect();
    match v.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => v.concat(),
    }
}

fn plural(chs: &BTreeSet<i32>) -> String {
    format!("channel{} {}", if chs.len() == 1 { "" } else { "s" }, list(chs))
}

/// Channels there were none of, or are none of.
fn channels(code: &Code, calls: &[SoundCall], found: &mut Vec<Finding>) {
    let mut first: BTreeMap<i32, Option<u32>> = code.channels.keys().map(|&ch| (ch, None)).collect();
    for c in calls.iter().filter(|c| !NO_CHANNEL.contains(&c.name)) {
        // `snd_reset(-1)` is all of them.
        if (c.name, c.ch) != ("snd_reset", -1) {
            first.entry(c.ch).or_default().get_or_insert(c.frame);
        }
    }
    if code.channels.get(&-1).is_some_and(|names| names.iter().all(|n| n == "snd_reset")) && first.get(&-1) == Some(&None) {
        first.remove(&-1);
    }
    let mut say = |range: &dyn Fn(i32) -> bool, text: &str| {
        let chs: BTreeSet<i32> = first.keys().copied().filter(|&ch| range(ch)).collect();
        if !chs.is_empty() {
            let when = match chs.iter().filter_map(|ch| first[ch]).min() {
                Some(f) => format!("first at frame {f}"),
                None => "in code this run didn't get to".to_string(),
            };
            found.push(Finding { level: Level::Warning, text: format!("calls {} ({when}). {text}", plural(&chs)) });
        }
    };
    if code.is_old() {
        say(&|ch| (4..VOICES as i32).contains(&ch), "There used to be four channels, 0 to 3, and these calls did nothing; now they will be heard. Take them out, or listen to whether you like them.");
    }
    say(&|ch| !(0..VOICES as i32).contains(&ch), "There are eight, 0 to 7: these calls do nothing.");
}

/// Calls the chip said no to.
fn refusals(calls: &[SoundCall], found: &mut Vec<Finding>) {
    let mut by: BTreeMap<&str, (u32, &SoundCall)> = BTreeMap::new();
    // No such channel has been said already.
    for c in calls.iter().filter(|c| c.refused && (NO_CHANNEL.contains(&c.name) || (0..VOICES as i32).contains(&c.ch))) {
        by.entry(c.name).or_insert((0, c)).0 += 1;
    }
    for (name, (n, c)) in by {
        let why = match name {
            "snd_wave" => format!("A wave is 1 to {} samples long", crate::audio::MAX_WAVE),
            "snd_sample" => format!(
                "Slots are 0 to {}, formats 0 and 1, and all slots together hold {} KiB: free some with a length of 0",
                crate::audio::pcm::SLOTS - 1,
                crate::audio::pcm::SAMPLE_RAM / 1024
            ),
            "snd_pcm" => format!("Slot {} had no sample in it", c.args[0]),
            "snd_seq" => format!("A sequence is at most {} steps", modular::MAX_STEPS),
            "snd_patch" => format!("Either source {} or place {} doesn't exist, or the channel's {} cords are all in use", c.args[0], c.args[1], modular::CORDS),
            _ => "Its arguments made no sense".to_string(),
        };
        let times = if n == 1 { String::new() } else { format!(" {n} times") };
        found.push(Finding { level: Level::Warning, text: format!("{name} was refused{times}, first at frame {}. {why}.", c.frame) });
    }
}

/// Modulators that were set up and never plugged in.
fn loose_ends(calls: &[SoundCall], found: &mut Vec<Finding>) {
    let mut set: BTreeMap<(usize, &str), BTreeSet<i32>> = BTreeMap::new();
    let mut plugged = BTreeSet::new();
    for c in calls {
        let part = match c.name {
            "snd_lfo" if c.args[0] == 0.0 => (src::LFO_A, "LFO A"),
            "snd_lfo" => (src::LFO_B, "LFO B"),
            "snd_env2" => (src::ENV2, "the second envelope"),
            // One that plucks can be there for the rhythm.
            "snd_seq" if c.args[2] as i32 & modular::SEQ_PLUCK == 0 && c.args[0] > 0.0 => (src::SEQ, "the sequencer"),
            "snd_knob" => (src::KNOB, "the knob"),
            "snd_patch" if !c.refused => {
                let cord = modular::Cord { src: c.args[0] as i32, ..Default::default() };
                let (a, b) = cord.sources();
                plugged.insert((c.ch, a));
                plugged.extend(b.map(|b| (c.ch, b)));
                continue;
            }
            _ => continue,
        };
        set.entry(part).or_default().insert(c.ch);
    }
    for ((s, name), mut chs) in set {
        chs.retain(|&ch| (0..VOICES as i32).contains(&ch) && !plugged.contains(&(ch, s)));
        if !chs.is_empty() {
            let text = format!("sets up {name} on {}, but no cord goes from it to anything (snd_patch).", plural(&chs));
            found.push(Finding { level: Level::Warning, text });
        }
    }
}

// ------------------------------------------------------- what's done by hand

/// Something moving by a rule, one call a frame, that the chip has a part for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Hand {
    PitchSlide,
    Arpeggio,
    Vibrato,
    Fade,
    Tremolo,
    FilterSweep,
    FilterWobble,
}

/// A value set on frame after frame.
#[derive(Clone, Copy)]
struct Point {
    frame: u32,
    value: f32,
    /// A note was struck on this frame.
    struck: bool,
}

const HAND: [(Hand, &str, &str); 7] = [
    (Hand::PitchSlide, "slides the pitch a step a frame", "snd_glide moves it every sample, with no steps to hear, in one call (snd::slide in Rust)"),
    (Hand::Arpeggio, "steps through notes a call at a time", "snd_seq plays them by itself, on time whatever the frame rate (snd::arp in Rust)"),
    (Hand::Vibrato, "wobbles the pitch by hand", "that is an LFO with a cord to the pitch: snd_lfo, snd_patch"),
    (Hand::Fade, "fades the volume a step a frame", "the envelope can: a longer attack or release in snd_env"),
    (Hand::Tremolo, "wobbles the volume by hand", "that is an LFO with a cord to the level: snd_lfo, snd_patch"),
    (Hand::FilterSweep, "sweeps the filter a step a frame", "the second envelope can, with a cord to the cutoff: snd_env2, snd_patch"),
    (Hand::FilterWobble, "wobbles the filter by hand", "that is an LFO with a cord to the cutoff: snd_lfo, snd_patch"),
];

fn by_hand(calls: &[SoundCall], found: &mut Vec<Finding>) {
    // Which channels did it, when first, how many times, and over how long a
    // run of calls at most.
    let mut seen: BTreeMap<Hand, (BTreeSet<i32>, u32, u32, usize)> = BTreeMap::new();
    for ch in 0..VOICES as i32 {
        let calls = || calls.iter().filter(move |c| c.ch == ch);
        let struck: BTreeSet<u32> = calls().filter(|c| matches!(c.name, "snd_on" | "snd_on_for")).map(|c| c.frame).collect();
        for (name, arg) in [("snd_freq", 0), ("snd_vol", 0), ("snd_filter", 1)] {
            let mut run: Vec<Point> = Vec::new();
            let mut heard = false;
            let mut end = |run: &mut Vec<Point>, heard: &mut bool| {
                if *heard {
                    for (hand, frame) in moves(name, run) {
                        let s = seen.entry(hand).or_insert((BTreeSet::new(), frame, 0, 0));
                        s.0.insert(ch);
                        s.1 = s.1.min(frame);
                        s.2 += 1;
                        s.3 = s.3.max(run.len());
                    }
                }
                run.clear();
                *heard = false;
            };
            for c in calls().filter(|c| c.name == name) {
                let p = Point { frame: c.frame, value: c.args[arg], struck: struck.contains(&c.frame) };
                match run.last_mut() {
                    // The last word in a frame is the one that's heard.
                    Some(last) if last.frame == c.frame => *last = p,
                    Some(last) if last.frame + 1 != c.frame => {
                        end(&mut run, &mut heard);
                        run.push(p);
                    }
                    _ => run.push(p),
                }
                heard |= c.level > 0.001;
            }
            end(&mut run, &mut heard);
        }
    }
    for (hand, what, instead) in HAND {
        // Once, and soon over, could be anything.
        if let Some((chs, frame, n, _)) = seen.get(&hand).filter(|s| s.2 > 1 || s.3 >= 60) {
            let times = if *n > 1 { format!("{n} times, ") } else { String::new() };
            let text = format!("{what} on {} ({times}first at frame {frame}): {instead}.", plural(chs));
            found.push(Finding { level: Level::Hint, text });
        }
    }
}

/// What a run of calls a frame apart was doing.
fn moves(name: &str, run: &[Point]) -> Vec<(Hand, u32)> {
    // Pitches and cutoffs move in octaves, volumes in volume.
    let scale = |v: f32| if name == "snd_vol" { v } else { v.max(1.0).log2() };
    let v: Vec<f32> = run.iter().map(|p| scale(p.value)).collect();
    let (slide, wobble, least) = match name {
        "snd_freq" => (Hand::PitchSlide, Hand::Vibrato, 1.0 / 12.0),
        "snd_vol" => (Hand::Fade, Hand::Tremolo, 0.1),
        _ => (Hand::FilterSweep, Hand::FilterWobble, 0.25),
    };
    let start = run.first().map_or(0, |p| p.frame);
    if name == "snd_freq" && arpeggio(&v) {
        return vec![(Hand::Arpeggio, start)];
    }
    if wobbles(&v) {
        return vec![(wobble, start)];
    }
    // Each note's slide is its own.
    let mut out = Vec::new();
    let mut from = 0;
    for i in 1..=run.len() {
        if i == run.len() || run[i].struck {
            if let Some(at) = slides(&v[from..i], least) {
                out.push((slide, run[from + at].frame));
            }
            from = i;
        }
    }
    out
}

/// Where a steady slide of six frames or more begins, if there is one. A line,
/// a curve to a target and a curve away from one all have steps that grow or
/// shrink evenly; a value that follows the game mostly doesn't.
fn slides(v: &[f32], least: f32) -> Option<usize> {
    let step: Vec<f32> = v.windows(2).map(|w| w[1] - w[0]).collect();
    let mut from = 0;
    for i in 0..=step.len() {
        let on = i < step.len() && step[i].abs() > 1e-4 && {
            let ratio = |i: usize| step[i] / step[i - 1];
            let n = i - from;
            (n < 1 || (0.5..2.0).contains(&ratio(i))) && (n < 2 || (ratio(i) - ratio(i - 1)).abs() < 0.12)
        };
        if !on {
            if i - from >= 5 && (v[i] - v[from]).abs() >= least {
                return Some(from);
            }
            from = i + (i < step.len() && step[i].abs() <= 1e-4) as usize;
        }
    }
    None
}

/// Up and down evenly, four times or more, and not in jumps.
fn wobbles(v: &[f32]) -> bool {
    let mut turns = Vec::new();
    let mut up = None;
    for (i, w) in v.windows(2).enumerate().filter(|(_, w)| w[0] != w[1]) {
        let now = w[1] > w[0];
        if up.is_some_and(|u| u != now) {
            turns.push(i);
        }
        up = Some(now);
    }
    if turns.len() < 4 {
        return false;
    }
    let (lo, hi) = v.iter().fold((f32::MAX, f32::MIN), |(lo, hi), &x| (lo.min(x), hi.max(x)));
    let jump = v.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max);
    let gaps: Vec<f32> = turns.windows(2).map(|w| (w[1] - w[0]) as f32).collect();
    let mean = gaps.iter().sum::<f32>() / gaps.len() as f32;
    // An octave of vibrato isn't one.
    mean >= 2.0 && hi - lo < 1.0 && jump < (hi - lo) * 0.8 && gaps.iter().all(|g| (g - mean).abs() <= 1.0 + mean * 0.2)
}

/// Three notes or more, each as short as the next, a semitone or more apart.
fn arpeggio(v: &[f32]) -> bool {
    let mut notes: Vec<(f32, u32)> = Vec::new();
    for &x in v {
        match notes.last_mut() {
            Some(n) if n.0 == x => n.1 += 1,
            _ => notes.push((x, 1)),
        }
    }
    // The last may be held.
    let Some((_, all)) = notes.split_last() else { return false };
    let long = all.iter().map(|n| n.1).max().unwrap_or(0);
    let short = all.iter().map(|n| n.1).min().unwrap_or(0);
    let apart = notes.windows(2).all(|w| (w[1].0 - w[0].0).abs() > 0.9 / 12.0);
    // Notes of a frame each might be a slide; one that goes round is not.
    let round = || (2..=8).any(|k| all.len() >= 2 * k && (k..all.len()).all(|i| all[i].0 == all[i - k].0));
    all.len() >= 2 && long <= 8 && long - short <= 1 && apart && (short >= 2 || round())
}

// ---------------------------------------------------- effects over the music

/// Effects that take a channel off a tune in the middle of a note, in a cart
/// with channels to spare.
fn cut_off(code: &Code, calls: &[SoundCall], found: &mut Vec<Finding>) {
    let used: BTreeSet<i32> = calls.iter().map(|c| c.ch).chain(code.channels.keys().copied()).collect();
    let spare: Vec<i32> = (0..VOICES as i32).filter(|ch| !used.contains(ch)).collect();
    if spare.is_empty() {
        return;
    }
    let mut robbed = BTreeSet::new();
    let (mut times, mut first) = (0, u32::MAX);
    for ch in 0..VOICES as i32 {
        // An instrument is a wave and an envelope; notes are when each struck.
        let mut sound = (["", ""], [0.0f32; 5], [0.0f32; 5]);
        let mut notes: Vec<(u32, String, bool)> = Vec::new();
        for c in calls.iter().filter(|c| c.ch == ch) {
            match c.name {
                "snd_wave" | "snd_noise" | "snd_pcm" => (sound.0[0], sound.1) = (c.name, c.args),
                "snd_env" => (sound.0[1], sound.2) = (c.name, c.args),
                "snd_on" | "snd_on_for" => notes.push((c.frame, format!("{sound:?}"), c.held || c.level > 0.05)),
                _ => {}
            }
        }
        let mut by: HashMap<&str, Vec<u32>> = HashMap::new();
        for (f, s, _) in &notes {
            by.entry(s).or_default().push(*f);
        }
        // The tune is whatever plays most, if it keeps time.
        let Some((tune, at)) = by.iter().max_by_key(|(s, v)| (v.len(), s.len())) else { continue };
        let Some(beat) = beat(at) else { continue };
        let mut last = None;
        let mut here = 0;
        for (i, (f, s, over)) in notes.iter().enumerate() {
            if s == tune {
                last = Some(*f);
                continue;
            }
            // Something else, off the beat, over a note, with the tune to
            // come back to afterwards.
            let Some(l) = last else { continue };
            let beats = (f - l) as f32 / beat;
            let off = (beats - beats.round()).abs() * beat > 1.0;
            if off && *over && notes[i..].iter().any(|n| n.1 == **tune) {
                here += 1;
                first = first.min(*f);
            }
        }
        if here > 1 {
            robbed.insert(ch);
            times += here;
        }
    }
    if times > 0 {
        let text = format!(
            "sounds that aren't in time cut into the tune on {} ({times} times, first at frame {first}). If they are effects, channel{} {} {} free now.",
            plural(&robbed),
            if spare.len() == 1 { "" } else { "s" },
            list(&spare),
            if spare.len() == 1 { "is" } else { "are" },
        );
        found.push(Finding { level: Level::Hint, text });
    }
}

/// Frames in a beat, if enough of these notes are a whole number of beats
/// apart for it to be music.
fn beat(at: &[u32]) -> Option<f32> {
    let gaps: Vec<f32> = at.windows(2).map(|w| (w[1] - w[0]) as f32).collect();
    if gaps.len() < 8 {
        return None;
    }
    let short = gaps.iter().copied().fold(f32::MAX, f32::min);
    let near: Vec<f32> = gaps.iter().copied().filter(|g| *g <= short + 1.0).collect();
    let beat = near.iter().sum::<f32>() / near.len() as f32;
    let on = gaps.iter().filter(|g| ((*g / beat).round() * beat - *g).abs() <= 1.0).count();
    // Anything is in time with a very short beat.
    (beat >= 5.0 && near.len() >= 3 && on * 10 >= gaps.len() * 9).then_some(beat)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cart::tests::sound_cart;

    fn lint(name: &str, wat: &str) -> Vec<Finding> {
        let dir = std::env::temp_dir().join(format!("amigo-lint-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("cart.wat");
        std::fs::write(&path, wat).unwrap();
        let found = check(&path, 1_000_000, 300, None);
        let _ = std::fs::remove_dir_all(&dir);
        found
    }

    /// Lint a cart that makes these calls on these frames.
    fn plays(name: &str, frames: &[(u32, String)]) -> Vec<Finding> {
        lint(name, &sound_cart(frames))
    }

    /// The same, with only the first ten sound functions.
    fn old(name: &str, frames: &[(u32, String)]) -> Vec<Finding> {
        let new = ["sample", "pcm", "loop", "offset", "on_for", "shape", "dirt", "glide", "lfo", "env2", "seq", "knob", "patch", "send", "echo", "reset", "busy", "meter"];
        let wat = sound_cart(frames);
        let kept: Vec<&str> = wat.lines().filter(|l| !new.iter().any(|n| l.contains(&format!("\"snd_{n}\"")))).collect();
        lint(name, &kept.join("\n"))
    }

    #[track_caller]
    fn only(found: Vec<Finding>, level: Level, text: &str) {
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(found[0].level == level && found[0].text.contains(text), "{found:?}");
    }

    fn on(ch: i32) -> String {
        format!("(call $on (i32.const {ch}))")
    }

    fn set(name: &str, ch: i32, v: f32) -> String {
        format!("(call ${name} (i32.const {ch}) (f32.const {v}))")
    }

    #[test]
    fn a_tune_on_the_beat_has_nothing_to_do() {
        // Notes on the beat, drums on the same channel, and a few volumes.
        let tune: Vec<_> = (0..30)
            .map(|i| {
                let drum = if i % 4 == 2 { "(call $noise (i32.const 0) (i32.const 0))" } else { "(drop (call $wave (i32.const 0) (i32.const 0) (i32.const 32)))" };
                let note = [220.0, 330.0, 440.0, 262.0][i % 4];
                (i as u32 * 10, drum.to_string() + &set("freq", 0, note) + &set("vol", 0, 0.5 + 0.1 * (i % 2) as f32) + &on(0))
            })
            .collect();
        let found = old("tune", &tune);
        assert!(found.is_empty(), "{found:?}");
        let found = plays("quiet", &[]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn broken_carts_are_errors() {
        only(lint("junk", "(module"), Level::Error, "isn't a cart");
        only(lint("empty", "(module)"), Level::Error, "neither");
        only(plays("trap", &[(9, "unreachable".into())]), Level::Error, "stops at frame 9");
        // Every bad import is named, not only the first.
        let found = lint(
            "imports",
            r#"(module
                (import "amigo" "snd_theremin" (func (param i32)))
                (import "wasi_snapshot_preview1" "fd_write" (func (param i32 i32 i32 i32) (result i32)))
                (import "amigo" "snd_on" (func (param f64)))
                (import "amigo" "snd_off" (func (param i32)))
                (func (export "update")))"#,
        );
        assert_eq!(found.len(), 3, "{found:?}");
        assert!(found.iter().all(|f| f.level == Level::Error));
        for (f, text) in found.iter().zip(["snd_theremin", "wasm32-unknown-unknown", "wrong arguments"]) {
            assert!(f.text.contains(text), "{found:?}");
        }
    }

    #[test]
    fn channels_that_were_silent_are_pointed_out() {
        only(old("fifth", &[(5, on(5))]), Level::Warning, "calls channel 5 (first at frame 5)");
        // Also where the run never gets to.
        only(old("later", &[(9999, on(4) + &on(6))]), Level::Warning, "channels 4 and 6 (in code");
        // A cart with new calls in it knows about them, but nobody has nine.
        let new = plays("new", &[(5, on(5))]);
        assert!(new.is_empty(), "{new:?}");
        only(plays("ninth", &[(5, on(8))]), Level::Warning, "calls channel 8");
        let all = plays("reset", &[(5, "(call $reset (i32.const -1))".into()), (9999, "(call $reset (i32.const -1))".into())]);
        assert!(all.is_empty(), "{all:?}");
    }

    #[test]
    fn refusals_and_loose_ends_are_pointed_out() {
        only(plays("no_wave", &[(1, "(drop (call $wave (i32.const 0) (i32.const 0) (i32.const 999)))".into())]), Level::Warning, "snd_wave was refused");
        only(plays("no_slot", &[(1, "(drop (call $pcm (i32.const 0) (i32.const 9) (f32.const 0) (i32.const 0)))".into())]), Level::Warning, "Slot 9");
        let lfo = "(call $lfo (i32.const 2) (i32.const 0) (i32.const 0) (f32.const 5) (f32.const 0))";
        only(plays("loose", &[(1, lfo.into())]), Level::Warning, "sets up LFO A on channel 2");
        let cord = "(drop (call $patch (i32.const 2) (i32.const 0) (i32.const 0) (f32.const 1)))";
        let found = plays("plugged", &[(1, format!("{lfo}{cord}"))]);
        assert!(found.is_empty(), "{found:?}");
    }

    /// Channel 1, holding a note while `f` gives its value every frame.
    fn moving(name: &str, call: &str, f: impl Fn(u32) -> f32) -> Vec<Finding> {
        let calls = (0..200).map(|i| {
            let move_it = if call == "filter" {
                format!("(call $filter (i32.const 1) (i32.const 1) (f32.const {}) (f32.const 0))", f(i))
            } else {
                set(call, 1, f(i))
            };
            (i, if i % 50 == 0 { on(1) + &move_it } else { move_it })
        });
        old(name, &calls.collect::<Vec<_>>())
    }

    #[test]
    fn what_is_done_by_hand_is_named() {
        let t = |i: u32| (i % 50) as f32;
        let sine = |i: u32| (i as f32 * 0.5).sin();
        only(moving("line", "freq", |i| 200.0 + 10.0 * t(i)), Level::Hint, "snd_glide");
        only(moving("curve", "freq", |i| 900.0 * 0.95f32.powf(t(i))), Level::Hint, "snd_glide");
        only(moving("vibrato", "freq", |i| 440.0 + 9.0 * sine(i)), Level::Hint, "wobbles the pitch");
        only(moving("arp", "freq", |i| [262.0, 330.0, 392.0][(i / 3 % 3) as usize]), Level::Hint, "snd_seq");
        only(moving("fade", "vol", |i| 1.0 - t(i) / 50.0), Level::Hint, "snd_env");
        only(moving("tremolo", "vol", |i| 0.6 + 0.3 * sine(i)), Level::Hint, "wobbles the volume");
        only(moving("sweep", "filter", |i| 4000.0 * 0.96f32.powf(t(i))), Level::Hint, "snd_env2");
        only(moving("wah", "filter", |i| 900.0 + 300.0 * sine(i)), Level::Hint, "wobbles the filter");
    }

    #[test]
    fn what_follows_the_game_is_left_alone() {
        // Something wandering, as an engine's pitch or a distance might.
        let wander = |i: u32| {
            let i = i as f32;
            (i * 0.071).sin() + 0.7 * (i * 0.113 + 1.0).sin() + 0.5 * (i * 0.031).cos() + 0.2 * (i * 0.9).sin() * (i * 0.37).sin()
        };
        for (name, base, by) in [("freq", 200.0, 60.0), ("vol", 0.5, 0.2)] {
            let found = moving(&format!("engine_{name}"), name, |i| base + by * wander(i));
            assert!(found.is_empty(), "{found:?}");
        }
        // The same value over and over is no movement.
        let found = moving("still", "freq", |_| 440.0);
        assert!(found.is_empty(), "{found:?}");
        // One note after another, each held a while, is a tune.
        let found = moving("melody", "freq", |i| [262.0, 330.0, 392.0, 523.0][(i / 12 % 4) as usize]);
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn effects_over_a_tune_are_sent_elsewhere() {
        let mut calls: Vec<(u32, String)> = (0..30).map(|i| (i * 10, "(call $noise (i32.const 2) (i32.const 1)) (call $env (i32.const 2) (f32.const 0) (f32.const 0) (f32.const 1) (f32.const 1))".to_string() + &on(2))).collect();
        for f in [43, 87, 164] {
            calls.push((f, "(drop (call $wave (i32.const 2) (i32.const 0) (i32.const 32)))".to_string() + &on(2)));
        }
        only(old("robbed", &calls), Level::Hint, "cut into the tune on channel 2 (3 times, first at frame 43)");
    }
}
