//! The cart around the rules: input, camera, drawing, effects, the choice
//! cards, the build sheet and the menus. The Silt's foes, the rooms' own
//! furniture and the codex are in the files under it.

mod book;
mod foes;
mod places;

use crate::bot;
use crate::codex::*;
use crate::music::Music;
use crate::score::Mood;
use crate::sfx::{self, Sfx};
use crate::sim::*;
use core::f32::consts::{FRAC_PI_2, TAU};
use lumen_sdk::*;

pub const W: i32 = 384;
pub const H: i32 = 216;
const FW: usize = RW * 16;
const FH: usize = RH * 16;

const WHITE: u32 = 0xFFFF_FFFF;
const INK: u32 = 0x0B0D_12FF;
const CREAM: u32 = 0xF4EC_D6FF;
const DIM: u32 = 0x8C93_A4FF;
const RED: u32 = 0xFF4A_5AFF;
const GOLD: u32 = 0xFFD7_5AFF;
const XP_COL: u32 = 0x6FE3_FFFF;
const HEAL_COL: u32 = 0x7DFF_8AFF;

fn fade(c: u32, a: f32) -> u32 {
    with_alpha(c, (a.clamp(0.0, 1.0) * (c & 255) as f32) as u8)
}

fn mix(a: u32, b: u32, t: f32) -> u32 {
    let t = t.clamp(0.0, 1.0);
    let ch = |s: u32| {
        let (x, y) = ((a >> s) & 255, (b >> s) & 255);
        ((x as f32 + (y as f32 - x as f32) * t) as u32) << s
    };
    ch(24) | ch(16) | ch(8) | ch(0)
}

fn skill_col(s: Skill) -> u32 {
    [
        0x5FE3_FFFF, 0xFFD7_5AFF, 0x9AA8_FFFF, 0xFF9A_3AFF, 0x7DFF_D0FF, 0xC58A_FFFF, 0xFF6A_3AFF, 0xBFE6_FFFF,
        0xD8FF_6AFF, 0xE8A8_7AFF, 0x6A8A_FFFF, 0xFFF2_B0FF, 0x5ED6_8AFF, 0xD6DE_F0FF,
    ][s as usize]
}

fn ability_col(a: Ability) -> u32 {
    [CREAM, 0xC58A_FFFF, 0x9AE0_FFFF, 0xFFA8_5AFF, 0x9CFF_6AFF, 0x6FA8_FFFF][a as usize]
}

fn rune_col(r: Rune) -> u32 {
    [
        0xFF5A_5AFF, 0xFFE6_5AFF, 0x8AE8_6AFF, 0x8AD0_FFFF, 0xF0F0_F0FF, 0xFF8A_2AFF, 0x9AE0_FFFF, 0xC08A_FFFF,
        0xFF6A_9AFF, 0xFFB8_3AFF, 0xFFD7_5AFF, 0xC8D0_DCFF, 0x4AD6_B8FF, 0xFF9A_D6FF,
        0xD040_5AFF, 0x6AF0_E0FF, 0xFFF0_6AFF, 0xD6A8_4AFF,
    ][r as usize]
}

fn kind_col(k: Kind) -> u32 {
    match k {
        Kind::Grub => 0x8FBE_4AFF,
        Kind::Dart => 0xE850_8AFF,
        Kind::Spitter => 0x3FB7_A6FF,
        Kind::Splitter => 0x9A6F_D0FF,
        Kind::Mite => 0xC8D8_8AFF,
        Kind::Brute => 0xC06A_3CFF,
        Kind::Bomber => 0xE8C2_3AFF,
        Kind::Weaver => 0x5FA8_E8FF,
        Kind::Boss => 0xE84A_5AFF,
        Kind::Hopper => 0xB0E0_3AFF,
        Kind::Hive => 0xD89A_E8FF,
        Kind::Lancer => 0xFF5A_3AFF,
        Kind::Wraith => 0xB8C8_E8FF,
        Kind::Cinder => 0xFF7A_2AFF,
        Kind::Mortar => 0xB884_5AFF,
        Kind::Wisp => 0xD0B0_FFFF,
        Kind::Blinker => 0x6AF0_E0FF,
        Kind::Husk => 0x9A86_C0FF,
        Kind::Polyp => 0x8AE8_E0FF,
        Kind::Crab => 0xE070_4AFF,
        Kind::Angler => 0x5A94_D8FF,
        Kind::Urchin => 0x9A70_E8FF,
        Kind::Siren => 0xF0B8_E0FF,
    }
}

const RELIC_COL: u32 = 0xFF7A_E0FF;

fn room_col(k: RoomKind) -> u32 {
    match k {
        RoomKind::Start => DIM,
        RoomKind::Fight => CREAM,
        RoomKind::Horde => 0xFF8A_3AFF,
        RoomKind::Hunt => 0xC58A_FFFF,
        RoomKind::Rest => HEAL_COL,
        RoomKind::Shop => GOLD,
        RoomKind::Vault => 0x5FE3_FFFF,
        RoomKind::Mini => 0xFF7A_9AFF,
        RoomKind::Boss => RED,
        RoomKind::Altar => 0xD83A_52FF,
        RoomKind::Forge => 0xE8A8_70FF,
        RoomKind::Stranger => 0x8A94_FFFF,
        RoomKind::Trial => 0xB8F0_60FF,
    }
}

fn boss_col(variant: u8) -> u32 {
    [
        0x9AD8_4AFF, 0xD8E0_4AFF, 0x5AD8_F0FF, 0xFF7A_2AFF, 0xE84A_5AFF, 0xC58A_FFFF, 0x8AA8_FFFF, 0xD89A_E8FF,
        0xFFB0_3AFF, 0xB8C8_E8FF, 0x5AE8_C8FF, 0xF4EC_D6FF,
    ][variant as usize % NBOSSES]
}

/// What a card or a shop's shelf says of a thing: its sort, name, colour and
/// what it does.
fn opt_info(s: &Sim, opt: Opt) -> (String, &'static str, u32, &'static str) {
    match opt {
        Opt::Skill(k) => ("NEW SKILL".into(), k.name(), skill_col(k), k.desc()),
        Opt::Rune(slot, r) => {
            let sk = s.slots[slot].skill;
            (format!("RUNE FOR {}", sk.name()), r.name(), rune_col(r), r.note(sk))
        }
        Opt::Rank(slot) => {
            let sl = &s.slots[slot];
            ("RANK UP".into(), sl.skill.name(), skill_col(sl.skill), "+25% of its base damage.")
        }
        Opt::Boon(b) => ("BOON".into(), b.name(), XP_COL, b.desc()),
        Opt::Relic(r) => ("RELIC".into(), r.name(), RELIC_COL, r.desc()),
        Opt::Reforge(slot, k) => {
            (format!("{} BECOMES", s.slots[slot].skill.name()), k.name(), skill_col(k), "Its runes and its rank stay on it.")
        }
        Opt::Twin(slot, r) => {
            (format!("DOUBLED ON {}", s.slots[slot].skill.name()), r.name(), rune_col(r), "As many of them again, on the same skill.")
        }
        Opt::Oath(o) => ("OATH".into(), o.name(), room_col(RoomKind::Stranger), o.desc()),
        Opt::Refuse => ("SWEAR NOTHING".into(), "WALK ON", CREAM, "10 coins for the talk, and no strings."),
    }
}

/// The words taking this would spell, for the line under its name.
fn spells(s: &Sim, opt: Opt) -> Option<String> {
    let Opt::Rune(slot, r) = opt else { return None };
    let words = finishes(&s.slots[slot], r);
    (!words.is_empty()).then(|| format!("MAKES {}", words.iter().map(|w| w.name()).collect::<Vec<_>>().join(" AND ")))
}

/// Whether nothing is left to do in a room you have seen.
fn spent(r: &Room) -> bool {
    let waits = matches!(r.kind, RoomKind::Rest | RoomKind::Vault | RoomKind::Stranger | RoomKind::Trial);
    let wares = matches!(r.kind, RoomKind::Altar | RoomKind::Forge) && r.wares.iter().any(|w| !w.sold);
    r.cleared && (r.looted || !waits) && !wares && r.kind != RoomKind::Shop
}

/// The floor you are on, against the last one you know of.
fn floor_label(depth: u32) -> String {
    match depth {
        1..=LAST_FLOOR => format!("{depth}/{LAST_FLOOR}"),
        d if d <= BOTTOM => format!("{d}/{BOTTOM}"),
        d => format!("{d}"),
    }
}

struct Pal {
    floor: [u32; 2],
    wall: u32,
    side: u32,
    accent: u32,
}

const PALS: [Pal; NACTS] = [
    Pal { floor: [0x1B2622, 0x1F2C27], wall: 0x5E7A62, side: 0x1A241E, accent: 0x9AE86A },
    Pal { floor: [0x2A1D1A, 0x30211D], wall: 0x8E5840, side: 0x2A1814, accent: 0xFF9A3A },
    Pal { floor: [0x1C1A2E, 0x211F36], wall: 0x625C98, side: 0x1A1830, accent: 0xC58AFF },
    Pal { floor: [0x10232A, 0x142A32], wall: 0x3E7A84, side: 0x0E2229, accent: 0x5AF0D8 },
];

#[inline(always)]
fn hash(x: u32, y: u32, s: u32) -> u32 {
    let mut h = x.wrapping_mul(374_761_393) ^ y.wrapping_mul(668_265_263) ^ s.wrapping_mul(2_246_822_519);
    h = (h ^ (h >> 13)).wrapping_mul(1_274_126_177);
    h ^ (h >> 16)
}

fn px(v: V2) -> (i32, i32) {
    (v.x.round() as i32, v.y.round() as i32)
}

const ROMAN: [&str; 6] = ["", "I", "II", "III", "IV", "V"];

#[derive(Clone, Copy)]
struct Part {
    pos: V2,
    vel: V2,
    life: f32,
    max: f32,
    col: u32,
    size: i32,
}

struct Num {
    pos: V2,
    val: f32,
    life: f32,
    crit: bool,
}

struct Ring {
    pos: V2,
    r: f32,
    life: f32,
    max: f32,
    col: u32,
}

struct Streak {
    a: V2,
    b: V2,
    w: f32,
    life: f32,
    max: f32,
    col: u32,
    jag: bool,
}

#[derive(PartialEq, Clone, Copy)]
enum Screen {
    /// The main menu.
    Title,
    /// The main menu's tuning knobs.
    Tune,
    Codex,
    Play,
    Over,
}

/// The main menu's rows, top to bottom.
#[derive(PartialEq, Clone, Copy)]
enum Row {
    Class,
    Weapon,
    Ability,
    Tier,
    Tune,
    Begin,
    Codex,
    Watch,
}

const ROWS: [Row; 8] = [Row::Class, Row::Weapon, Row::Ability, Row::Tier, Row::Tune, Row::Begin, Row::Codex, Row::Watch];
/// Where the main menu's rows are, and the tuning screen's.
const MENU: (i32, i32, i32, i32) = (18, 57, 204, 13);
const TUNE_MENU: (i32, i32, i32, i32) = (54, 46, 276, 14);
/// How far into a row its value is centred.
const VALUE_AT: i32 = 136;

#[derive(Default, Clone, Copy)]
struct Record {
    deepest: u32,
    wins: u32,
    runs: u32,
    /// The highest tier that may be chosen: one past the highest won.
    tier_max: u32,
    /// How many runs beat what is at the bottom.
    bottoms: u32,
}

const TOP_TIER: u32 = 5;
/// The save's length: the record, the menu's settings, a byte per knob,
/// switches, the runs that got to the bottom, and the codex.
const SAVE_LEN: usize = 13 + NKNOBS + 3 + CODEX_LEN;
/// And before there was a codex.
const SAVE_J: usize = 13 + NKNOBS;

/// The step of a knob that leaves the game as made.
fn as_made(k: Knob) -> usize {
    k.steps().iter().position(|&v| v == 1.0).unwrap_or(0)
}

/// A knob's setting, as the menu shows it.
fn knob_label(k: Knob, v: f32) -> String {
    if v == 0.0 {
        "NONE".into()
    } else if k.harder_up() || v != 1.0 {
        format!("x{v}")
    } else {
        "x1".into()
    }
}
/// A room on the big map, and the step from one to the next.
const MAP_CELL: (i32, i32) = (40, 18);
const MAP_STEP: (i32, i32) = (48, 26);

pub struct Game {
    sim: Sim,
    screen: Screen,
    sfx: Sfx,
    rng: Rng,
    t: f32,
    cam: V2,
    shake: f32,
    floor: Vec<u8>,
    floor_serial: u32,
    floor_layout: u32,
    parts: Vec<Part>,
    nums: Vec<Num>,
    rings: Vec<Ring>,
    streaks: Vec<Streak>,
    /// SPIRE's spikes, sinking back: where, how big, and seconds left.
    spikes: Vec<(V2, f32, f32)>,
    mouse_last: (i32, i32),
    mouse_idle: f32,
    sel: usize,
    choice_t: f32,
    sheet: bool,
    /// The floor's map is up, and which warp is picked on it.
    map: bool,
    map_sel: usize,
    auto: bool,
    /// The bot is playing: the main menu's demo.
    demo: bool,
    banner: (String, f32),
    /// A line under the banner.
    note: &'static str,
    /// Rune shards just picked up: slot, rune, seconds left.
    toasts: Vec<(usize, Rune, f32)>,
    hurt_t: f32,
    flash_t: f32,
    fade_in: f32,
    over_t: f32,
    hit_cd: u32,
    xp_combo: f32,
    record: Record,
    new_best: bool,
    /// The main menu's settings: indices into `CLASSES`, `SKILLS`,
    /// `ABILITIES` and each knob's steps.
    class: usize,
    weapon: usize,
    ability: usize,
    tier: u32,
    knobs: [u8; NKNOBS],
    /// The row picked on the main menu, and on the tuning screen.
    row: usize,
    knob_row: usize,
    /// This run's win opened a new tier.
    unlocked: bool,
    music: Music,
    codex: Codex,
    /// What this run has just written into it, and seconds left to say so.
    news: Vec<(Entry, f32)>,
    /// The codex's page and the entry picked on it.
    page: usize,
    entry: usize,
    /// One of every foe and boss, for the codex to draw.
    specimens: Vec<Enemy>,
}

impl Game {
    pub fn new() -> Game {
        cursor(false);
        let mut lab = Sim::new(1);
        let mut specimens: Vec<Enemy> = KINDS.iter().map(|&k| lab.make_enemy(k, V2::ZERO, false)).collect();
        specimens.extend((0..NBOSSES as u8).map(|v| lab.make_boss(v, V2::ZERO)));
        for e in specimens.iter_mut() {
            e.spawn = 0.0;
        }
        let mut g = Game {
            sim: Sim::new(random()),
            screen: Screen::Title,
            sfx: Sfx::default(),
            rng: Rng::new(random()),
            t: 0.0,
            cam: V2::ZERO,
            shake: 0.0,
            floor: vec![0; FW * FH * 4],
            floor_serial: 0,
            floor_layout: 0,
            parts: Vec::new(),
            nums: Vec::new(),
            rings: Vec::new(),
            streaks: Vec::new(),
            spikes: Vec::new(),
            mouse_last: (-1, -1),
            mouse_idle: 99.0,
            sel: 1,
            choice_t: 0.0,
            sheet: false,
            map: false,
            map_sel: 0,
            auto: false,
            demo: false,
            banner: (String::new(), 0.0),
            note: "",
            toasts: Vec::new(),
            hurt_t: 0.0,
            flash_t: 0.0,
            fade_in: 0.0,
            over_t: 0.0,
            hit_cd: 0,
            xp_combo: 0.0,
            record: Record::default(),
            new_best: false,
            class: 0,
            weapon: 0,
            ability: 0,
            tier: 0,
            knobs: KNOBS.map(|k| as_made(k) as u8),
            row: ROWS.iter().position(|&r| r == Row::Begin).unwrap_or(0),
            knob_row: 0,
            unlocked: false,
            music: Music::default(),
            codex: Codex::default(),
            news: Vec::new(),
            page: 0,
            entry: 0,
            specimens,
        };
        // 'G' is the first version's save: the same, without the last three.
        // 'G' and 'H' counted rooms, fifteen to a run; 'I' counts floors; 'J'
        // adds the weapon, the ability and the knobs; 'K' the codex.
        let mut buf = [0u8; SAVE_LEN];
        let got = load(&mut buf);
        let known = matches!(
            (got, buf[0]),
            (Some(8), b'G') | (Some(12), b'H' | b'I') | (Some(SAVE_J), b'J') | (Some(SAVE_LEN), b'K')
        );
        if known {
            let deepest = buf[1] as u32 | (buf[2] as u32) << 8;
            g.record = Record {
                deepest: if matches!(buf[0], b'G' | b'H') { (deepest * 3).div_ceil(5) } else { deepest },
                wins: buf[3] as u32 | (buf[4] as u32) << 8,
                runs: buf[5] as u32 | (buf[6] as u32) << 8,
                tier_max: (buf[8] as u32).min(TOP_TIER),
                bottoms: buf[SAVE_J + 1] as u32 | (buf[SAVE_J + 2] as u32) << 8,
            };
            g.class = (buf[9] as usize).min(CLASSES.len() - 1);
            g.tier = (buf[10] as u32).min(g.record.tier_max);
            if matches!(buf[0], b'J' | b'K') {
                g.weapon = (buf[11] as usize).min(SKILLS.len() - 1);
                g.ability = (buf[12] as usize).min(ABILITIES.len() - 1);
                for (i, k) in KNOBS.iter().enumerate() {
                    g.knobs[i] = buf[13 + i].min(k.steps().len() as u8 - 1);
                }
            }
            if buf[0] == b'K' {
                g.music.off = buf[SAVE_J] & 1 != 0;
                g.codex.bits.copy_from_slice(&buf[SAVE_J + 3..]);
            }
        }
        g.paint_floor();
        g.cam = g.cam_target();
        g
    }

    fn save_record(&self) {
        let r = &self.record;
        let lo = |v: u32| (v.min(65535) & 255) as u8;
        let hi = |v: u32| (v.min(65535) >> 8) as u8;
        let (d, w, n) = (r.deepest, r.wins, r.runs);
        let mut buf = [0u8; SAVE_LEN];
        buf[..13].copy_from_slice(&[
            b'K',
            lo(d),
            hi(d),
            lo(w),
            hi(w),
            lo(n),
            hi(n),
            0,
            r.tier_max as u8,
            self.class as u8,
            self.tier as u8,
            self.weapon as u8,
            self.ability as u8,
        ]);
        buf[13..SAVE_J].copy_from_slice(&self.knobs);
        buf[SAVE_J..SAVE_J + 3].copy_from_slice(&[self.music.off as u8, lo(r.bottoms), hi(r.bottoms)]);
        buf[SAVE_J + 3..].copy_from_slice(&self.codex.bits);
        save(&buf);
    }

    /// The run the main menu is set up for.
    fn setup(&self) -> Setup {
        Setup {
            class: CLASSES[self.class],
            tier: self.tier,
            weapon: SKILLS[self.weapon],
            ability: ABILITIES[self.ability],
            tune: Tune(core::array::from_fn(|i| KNOBS[i].steps()[self.knobs[i] as usize])),
        }
    }

    /// Back to the main menu, from a run or a bot's.
    fn back_to_menu(&mut self) {
        self.demo = false;
        self.screen = Screen::Title;
        self.parts.clear();
        self.sfx.hush();
        self.t = 0.0;
    }

    fn start_run(&mut self) {
        self.sim = Sim::start(random(), self.setup());
        // Every run's first room has the same serial, so the check in `update`
        // would keep showing the last run's first room over this one's walls.
        self.paint_floor();
        self.cam = self.cam_target();
        self.unlocked = false;
        self.screen = Screen::Play;
        self.parts.clear();
        self.nums.clear();
        self.rings.clear();
        self.streaks.clear();
        self.spikes.clear();
        self.news.clear();
        self.sheet = false;
        self.map = false;
        self.demo = false;
        self.over_t = 0.0;
        self.new_best = false;
        self.sel = 1;
        self.choice_t = 0.0;
        self.record.runs += 1;
        self.save_record();
        self.sfx.play(2, sfx::PICK);
    }

    // ---------------------------------------------------------------- floor

    /// Paint the whole room once into an RGBA image; a frame then draws it
    /// with a single blit.
    fn paint_floor(&mut self) {
        let s = &self.sim;
        self.floor_serial = s.room_serial;
        self.floor_layout = s.layout_serial;
        let pal = &PALS[act_of(s.depth)];
        let seed = s.room_serial.wrapping_mul(7919);
        let wall_at = |tx: i32, ty: i32| {
            tx < 0 || ty < 0 || tx >= RW as i32 || ty >= RH as i32 || s.tiles[ty as usize * RW + tx as usize] != 0
        };
        for ty in 0..RH as i32 {
            for tx in 0..RW as i32 {
                let wall = wall_at(tx, ty);
                let th = hash(tx as u32, ty as u32, seed);
                let open_below = wall && !wall_at(tx, ty + 1);
                let special = s.ground[ty as usize * RW + tx as usize];
                let (wl, wr, wu) = (wall_at(tx - 1, ty), wall_at(tx + 1, ty), wall_at(tx, ty - 1));
                for py in 0..16 {
                    for pxx in 0..16 {
                        let (x, y) = (tx * 16 + pxx, ty * 16 + py);
                        let n = (hash(x as u32, y as u32, seed) & 255) as f32 / 255.0;
                        // A colour, and how brightly.
                        let (c, k) = if wall {
                            if open_below && py >= 10 {
                                // The face of the wall, seen from the south.
                                let k = 1.15 - (py - 10) as f32 * 0.09 + (n - 0.5) * 0.12;
                                let brick = (pxx + (th & 7) as i32) % 8 == 0 || py == 13;
                                (pal.side, if brick { k * 0.7 } else { k } * 1.5)
                            } else {
                                let mut k = 0.92 + (n - 0.5) * 0.14;
                                if (py == 0 && !wu) || (pxx == 0 && !wl) {
                                    k *= 1.3;
                                }
                                if pxx == 15 && !wr {
                                    k *= 0.75;
                                }
                                if open_below && py == 9 {
                                    k *= 0.7;
                                }
                                (pal.wall, k)
                            }
                        } else if let Some((c, k)) = if special == 0 { None } else { places::ground_px(special, pxx, py, th, n) } {
                            (c, if wu && py < 5 { k * 0.7 } else { k })
                        } else {
                            let base = pal.floor[(th & 1) as usize];
                            let mut k = 1.0 + (n - 0.5) * 0.16 + ((th >> 4) & 7) as f32 * 0.012;
                            // Seams between slabs, and a few chips.
                            if pxx == 0 || py == 0 {
                                k *= 0.78;
                            }
                            if (th >> 8) & 15 == 0 && (pxx - 8).abs() + (py - 7).abs() < 3 {
                                k *= 0.8;
                            }
                            // The wall to the north throws a shadow.
                            if wu && py < 5 {
                                k *= 0.62 + py as f32 * 0.07;
                            }
                            if wl && pxx < 3 {
                                k *= 0.8 + pxx as f32 * 0.06;
                            }
                            (base, k)
                        };
                        let i = (y as usize * FW + x as usize) * 4;
                        // Casts to u8 stop at 0 and 255 by themselves.
                        let lit = |sh: u32| (((c >> sh) & 255) as f32 * k) as u8;
                        let px = &mut self.floor[i..i + 4];
                        px[0] = lit(16);
                        px[1] = lit(8);
                        px[2] = lit(0);
                        px[3] = 255;
                    }
                }
            }
        }
    }

    fn cam_target(&self) -> V2 {
        let p = self.sim.player.pos + self.sim.player.aim * 10.0;
        v2((p.x - W as f32 / 2.0).clamp(0.0, (FW as i32 - W) as f32), (p.y - H as f32 / 2.0 + 8.0).clamp(0.0, (FH as i32 - H + 30) as f32))
    }

    // --------------------------------------------------------------- update

    fn mouse_active(&self) -> bool {
        self.mouse_idle < 4.0
    }

    fn confirm_pressed() -> bool {
        keyp(b'Z' as u32) || keyp(keys::ENTER) || keyp(keys::SPACE) || mouse_pressed() & MOUSE_LEFT != 0
    }

    pub fn update(&mut self) {
        self.t += DT;
        self.sfx.tick();
        if keyp(b'N' as u32) {
            self.music.off = !self.music.off;
            self.save_record();
        }
        let behind = self.screen == Screen::Play && (self.sheet || self.map || self.sim.choice.is_some());
        self.music.tick(self.mood(), behind);
        let m = mouse();
        if m != self.mouse_last || mouse_buttons() != 0 {
            self.mouse_idle = 0.0;
        } else {
            self.mouse_idle += DT;
        }
        if !mouse_inside() {
            self.mouse_idle = 99.0;
        }
        self.mouse_last = m;
        self.banner.1 -= DT;
        self.hurt_t -= DT;
        self.flash_t -= DT;
        self.fade_in = (self.fade_in - DT).max(0.0);
        self.hit_cd = self.hit_cd.saturating_sub(1);
        self.xp_combo = (self.xp_combo - DT * 4.0).max(0.0);

        match self.screen {
            Screen::Title | Screen::Tune | Screen::Codex => {
                match self.screen {
                    Screen::Title => self.update_menu(),
                    Screen::Tune => self.update_tune(),
                    _ => self.update_book(),
                }
                // Motes drift up behind the menus, until a run starts.
                if self.screen == Screen::Play {
                    return;
                }
                if self.parts.len() < 70 {
                    let pos = v2(self.rng.span(0.0, W as f32), H as f32 + 4.0);
                    let col = [XP_COL, GOLD, 0xC58A_FFFF, HEAL_COL][self.rng.range(0, 4) as usize];
                    let life = self.rng.span(3.0, 7.0);
                    self.parts.push(Part { pos, vel: v2(self.rng.span(-6.0, 6.0), self.rng.span(-40.0, -14.0)), life, max: life, col, size: self.rng.range(1, 3) });
                }
                for p in self.parts.iter_mut() {
                    p.pos += p.vel * DT;
                    p.life -= DT;
                }
                self.parts.retain(|p| p.life > 0.0);
            }
            Screen::Play => self.update_play(),
            Screen::Over => {
                self.update_fx();
                self.over_t += DT;
                if self.demo && (self.over_t > 6.0 || Self::confirm_pressed()) {
                    self.back_to_menu();
                } else if !self.demo && self.over_t > 0.6 {
                    if self.sim.phase == Phase::Won && (keyp(b'X' as u32) || mouse_pressed() & MOUSE_RIGHT != 0) {
                        self.sim.descend();
                        self.screen = Screen::Play;
                        self.over_t = 0.0;
                    } else if Self::confirm_pressed() {
                        self.back_to_menu();
                        self.sfx.play(2, sfx::PICK);
                    }
                }
            }
        }
    }

    /// What the music should be doing: a theme for the act, and how much of
    /// it for how much is going on.
    fn mood(&self) -> Option<(usize, Mood)> {
        let s = &self.sim;
        let act = act_of(s.depth);
        match self.screen {
            Screen::Title | Screen::Tune | Screen::Codex => Some((0, Mood::Title)),
            _ => match s.phase {
                Phase::Dead => None,
                Phase::Won => Some((act, Mood::Title)),
                Phase::Fight if s.enemies.iter().any(|e| e.kind == Kind::Boss) => Some((act, Mood::Boss)),
                Phase::Fight => Some((act, Mood::Fight)),
                _ => Some((act, Mood::Calm)),
            },
        }
    }

    // ---------------------------------------------------------------- menus

    /// One frame of a menu of `n` rows laid out by `m`, with row `sel`
    /// picked: the row picked now, the step left or right asked of it, a
    /// press of Z, and a click on it: -1 or 1 on either side of its value,
    /// 0 on its label.
    fn menu_keys(&mut self, n: usize, m: (i32, i32, i32, i32), sel: usize) -> (usize, i32, bool, Option<i32>) {
        let (mut sel, mut step, mut click) = (sel, 0, None);
        if btnp(UP) || keyp(b'W' as u32) {
            sel = (sel + n - 1) % n;
            self.sfx.play(2, sfx::MOVE);
        }
        if btnp(DOWN) || keyp(b'S' as u32) {
            sel = (sel + 1) % n;
            self.sfx.play(2, sfx::MOVE);
        }
        if btnp(LEFT) || keyp(b'A' as u32) {
            step = -1;
        }
        if btnp(RIGHT) || keyp(b'D' as u32) {
            step = 1;
        }
        let press = self.t > 0.3 && (keyp(b'Z' as u32) || keyp(keys::ENTER) || keyp(keys::SPACE));
        let (x, y, w, h) = m;
        let (mx, my) = mouse();
        if self.mouse_active() && mx >= x && mx < x + w && my >= y && my < y + n as i32 * h {
            sel = ((my - y) / h) as usize;
            if mouse_pressed() & MOUSE_LEFT != 0 {
                let v = mx - (x + VALUE_AT);
                click = Some(if v < -48 { 0 } else if v < 0 { -1 } else { 1 });
            }
        }
        (sel, step, press, click)
    }

    /// Step the main menu's `row` by `d`; whether that changed it.
    fn change(&mut self, row: Row, d: i32) -> bool {
        let turn = |v: usize, n: usize| (v as i32 + d).rem_euclid(n as i32) as usize;
        match row {
            Row::Class => self.class = turn(self.class, CLASSES.len()),
            Row::Weapon => self.weapon = turn(self.weapon, SKILLS.len()),
            Row::Ability => self.ability = turn(self.ability, ABILITIES.len()),
            Row::Tier => {
                let tier = (self.tier as i32 + d).clamp(0, self.record.tier_max as i32) as u32;
                if tier == self.tier {
                    return false;
                }
                self.tier = tier;
            }
            Row::Tune | Row::Begin | Row::Codex | Row::Watch => return false,
        }
        true
    }

    /// The main menu: who goes down, with what, how hard; then go, or watch.
    fn update_menu(&mut self) {
        let (row, step, press, click) = self.menu_keys(ROWS.len(), MENU, self.row);
        self.row = row;
        let r = ROWS[row];
        let setting = matches!(r, Row::Class | Row::Weapon | Row::Ability | Row::Tier);
        let step = match click {
            Some(side) if setting && side != 0 => side,
            _ => step,
        };
        if step != 0 && self.change(r, step) {
            self.sfx.play(2, sfx::MOVE);
        }
        let go = press || (click.is_some() && !setting);
        if keyp(b'B' as u32) || (go && r == Row::Watch) {
            self.start_run();
            self.demo = true;
            self.record.runs -= 1;
            self.save_record();
        } else if go && r == Row::Tune {
            self.screen = Screen::Tune;
            self.knob_row = 0;
            self.sfx.play(2, sfx::PICK);
        } else if go && r == Row::Codex {
            self.open_book();
        } else if go {
            self.start_run();
        }
    }

    /// The tuning screen: a knob a row, then RESET and BACK.
    fn update_tune(&mut self) {
        let (row, step, press, click) = self.menu_keys(NKNOBS + 2, TUNE_MENU, self.knob_row);
        self.knob_row = row;
        if row < NKNOBS {
            let step = match click {
                Some(side) if side != 0 => side,
                _ => step,
            };
            let n = KNOBS[row].steps().len() as i32;
            let v = (self.knobs[row] as i32 + step).clamp(0, n - 1) as u8;
            if v != self.knobs[row] {
                self.knobs[row] = v;
                self.sfx.play(2, sfx::MOVE);
            }
        }
        let go = press || click.is_some();
        if go && row == NKNOBS {
            self.knobs = KNOBS.map(|k| as_made(k) as u8);
            self.sfx.play(2, sfx::PICK);
        }
        if keyp(keys::ESCAPE) || keyp(b'X' as u32) || (go && row == NKNOBS + 1) {
            self.screen = Screen::Title;
            self.save_record();
            self.sfx.play(2, sfx::PICK);
        }
    }

    fn update_play(&mut self) {
        if self.demo && Self::confirm_pressed() {
            // Enough watching.
            self.back_to_menu();
            return;
        }
        if keyp(keys::TAB) {
            self.sheet = !self.sheet;
            self.sfx.play(2, sfx::MOVE);
        }
        if keyp(b'F' as u32) {
            self.auto = !self.auto;
            self.sfx.play(2, sfx::MOVE);
        }
        if keyp(b'M' as u32) && !self.sheet && self.sim.choice.is_none() {
            self.map = !self.map;
            self.map_sel = 0;
            self.sfx.play(2, sfx::MOVE);
        }
        if self.sheet {
            self.map = false;
            return;
        }
        if self.map {
            self.update_map();
            return;
        }
        if self.sim.choice.is_some() {
            self.update_choice();
        } else if self.demo {
            self.choice_t = 0.0;
            let inp = bot::input(&self.sim);
            self.sim.step(&inp);
        } else {
            self.choice_t = 0.0;
            let mut inp = Input::default();
            let k = |c: u8| key(c as u32);
            inp.mx = (btn(RIGHT) || k(b'D')) as i32 as f32 - (btn(LEFT) || k(b'A')) as i32 as f32;
            inp.my = (btn(DOWN) || k(b'S')) as i32 as f32 - (btn(UP) || k(b'W')) as i32 as f32;
            let mb = mouse_buttons();
            let a = self.auto;
            inp.cast = [
                a || mb & MOUSE_LEFT != 0 || k(b'Z') || k(b'J'),
                a || mb & MOUSE_RIGHT != 0 || k(b'X') || k(b'K'),
                a || k(b'Q') || k(b'C') || k(b'L'),
                a || k(b'E') || k(b'V'),
            ];
            inp.ability = key(keys::SPACE) || key(keys::SHIFT);
            if self.mouse_active() {
                let (mx, my) = mouse();
                inp.aim = Some(v2(mx as f32 + self.cam.x, my as f32 + self.cam.y));
            }
            self.sim.step(&inp);
        }
        self.handle_events();
        if !self.demo && ((self.t * 60.0) as u32).is_multiple_of(8) {
            let new = self.codex.look(&self.sim);
            self.news.extend(new.into_iter().map(|e| (e, 4.0)));
        }
        if self.sim.layout_serial != self.floor_layout && self.sim.room_serial == self.floor_serial {
            // The doors moved: the same room, with its walls redrawn.
            self.paint_floor();
        }
        if self.sim.room_serial != self.floor_serial {
            self.paint_floor();
            self.cam = self.cam_target();
            self.fade_in = 0.4;
            self.parts.clear();
            self.rings.clear();
            self.streaks.clear();
            self.spikes.clear();
            self.nums.clear();
        }
        self.update_fx();
        let target = self.cam_target();
        self.cam += (target - self.cam) * 0.14;

        // Ambient sparks: the stairs, the waiting cache.
        match self.sim.phase {
            Phase::Open => {
                if let Some(g) = self.sim.stairs() {
                    let pos = v2(g.x + self.rng.span(-11.0, 11.0), g.y + self.rng.span(-6.0, 6.0));
                    let up = self.rng.span(-40.0, -15.0);
                    let col = hex(PALS[act_of(self.sim.depth)].accent);
                    self.spark(pos, v2(0.0, up), 0.6, col, 1);
                }
            }
            Phase::Cleared if self.sim.choice.is_none() && self.sim.room_kind != RoomKind::Stranger => {
                let a = self.rng.span(0.0, TAU);
                let pos = centre() + V2::from_angle(a) * 9.0;
                let col = if self.sim.room_kind == RoomKind::Rest { HEAL_COL } else { GOLD };
                self.spark(pos, V2::from_angle(a) * 14.0 + v2(0.0, -18.0), 0.7, col, 1);
            }
            Phase::Dead | Phase::Won => {
                self.over_t += DT;
                if self.over_t > if self.sim.phase == Phase::Dead { 1.4 } else { 0.5 } {
                    self.screen = Screen::Over;
                    self.over_t = 0.0;
                }
            }
            _ => {}
        }
    }

    /// Where on the screen the big map puts each room it shows.
    fn map_cells(&self) -> Vec<(usize, i32, i32)> {
        let s = &self.sim;
        let known = |i: usize| s.rooms[i].seen || s.rooms[i].doors.iter().flatten().any(|&j| s.rooms[j as usize].seen);
        let shown: Vec<usize> = (0..s.rooms.len()).filter(|&i| known(i)).collect();
        let xs = shown.iter().map(|&i| s.rooms[i].at.0 as i32);
        let ys = shown.iter().map(|&i| s.rooms[i].at.1 as i32);
        let (x0, x1) = (xs.clone().min().unwrap_or(0), xs.max().unwrap_or(0));
        let (y0, y1) = (ys.clone().min().unwrap_or(0), ys.max().unwrap_or(0));
        let (ox, oy) = (W / 2 - ((x1 - x0) * MAP_STEP.0 + MAP_CELL.0) / 2, 108 - ((y1 - y0) * MAP_STEP.1 + MAP_CELL.1) / 2);
        shown.iter().map(|&i| (i, ox + (s.rooms[i].at.0 as i32 - x0) * MAP_STEP.0, oy + (s.rooms[i].at.1 as i32 - y0) * MAP_STEP.1)).collect()
    }

    /// The map is up and the run waits: pick a found shop or stairs and go.
    fn update_map(&mut self) {
        let targets: Vec<usize> = (0..self.sim.rooms.len()).filter(|&i| self.sim.can_warp(i)).collect();
        if keyp(keys::ESCAPE) || keyp(b'X' as u32) {
            self.map = false;
            return;
        }
        if targets.is_empty() || self.demo {
            return;
        }
        let n = targets.len();
        self.map_sel = self.map_sel.min(n - 1);
        if btnp(LEFT) || btnp(UP) || keyp(b'A' as u32) || keyp(b'W' as u32) {
            self.map_sel = (self.map_sel + n - 1) % n;
            self.sfx.play(2, sfx::MOVE);
        }
        if btnp(RIGHT) || btnp(DOWN) || keyp(b'D' as u32) || keyp(b'S' as u32) {
            self.map_sel = (self.map_sel + 1) % n;
            self.sfx.play(2, sfx::MOVE);
        }
        let (mx, my) = mouse();
        let mut hover = None;
        for (i, x, y) in self.map_cells() {
            if mx >= x && mx < x + MAP_CELL.0 && my >= y && my < y + MAP_CELL.1 {
                hover = targets.iter().position(|&t| t == i);
            }
        }
        if self.mouse_active() {
            if let Some(k) = hover {
                self.map_sel = k;
            }
        }
        let mut go = None;
        if keyp(b'Z' as u32) || keyp(keys::ENTER) || keyp(keys::SPACE) {
            go = Some(self.map_sel);
        }
        if mouse_pressed() & MOUSE_LEFT != 0 && hover.is_some() {
            go = hover;
        }
        if let Some(k) = go {
            self.map = false;
            self.sim.step(&Input { warp: Some(targets[k] as u8), ..Default::default() });
            self.handle_events();
        }
    }

    fn update_choice(&mut self) {
        let n = self.sim.choice.as_ref().map_or(0, |c| c.opts.len());
        if n == 0 {
            return;
        }
        if self.choice_t == 0.0 {
            self.sel = (n / 2).min(n - 1);
        }
        self.choice_t += DT;
        self.sel = self.sel.min(n - 1);
        let mut pick = None;
        if self.demo {
            // The bot dithers along the cards, then takes one.
            self.sel = ((self.choice_t * 5.0) as usize + self.sim.stats.kills as usize) % n;
            if self.choice_t > 1.1 {
                self.sim.choose(self.sel);
                self.choice_t = 0.0;
                self.sfx.play(2, sfx::PICK);
            }
            return;
        }
        if btnp(LEFT) || keyp(b'A' as u32) {
            self.sel = (self.sel + n - 1) % n;
            self.sfx.play(2, sfx::MOVE);
        }
        if btnp(RIGHT) || keyp(b'D' as u32) {
            self.sel = (self.sel + 1) % n;
            self.sfx.play(2, sfx::MOVE);
        }
        let (mx, my) = mouse();
        let (rx, ry, rw, rh) = REROLL;
        let deal = mouse_pressed() & MOUSE_LEFT != 0 && mx >= rx && mx < rx + rw && my >= ry && my < ry + rh;
        if self.choice_t > 0.35 && (deal || keyp(b'R' as u32)) {
            if self.sim.reroll() {
                self.handle_events();
                self.choice_t = 0.0;
            }
            return;
        }
        let mut hover = None;
        for i in 0..n {
            let (x, y, w, h) = card_rect(i, n);
            if mx >= x && mx < x + w && my >= y && my < y + h {
                hover = Some(i);
            }
        }
        if self.mouse_active() {
            if let Some(i) = hover {
                self.sel = i;
            }
        }
        // A beat before anything can be taken, so a held fire button or a
        // stray tap in the heat of a fight doesn't choose for you.
        if self.choice_t > 0.35 {
            for i in 0..n {
                if keyp(b'1' as u32 + i as u32) {
                    pick = Some(i);
                }
            }
            if keyp(b'Z' as u32) || keyp(keys::ENTER) || keyp(keys::SPACE) {
                pick = Some(self.sel);
            }
            if mouse_pressed() & MOUSE_LEFT != 0 && hover.is_some() {
                pick = hover;
            }
        }
        if let Some(i) = pick {
            self.sim.choose(i);
            self.choice_t = 0.0;
            self.sfx.play(2, sfx::PICK);
            let pos = self.sim.player.pos;
            self.rings.push(Ring { pos, r: 40.0, life: 0.4, max: 0.4, col: GOLD });
            self.record_depth();
        }
    }

    /// Whether this run can set records and open tiers: one of yours, and no
    /// easier than the game as made.
    fn counts(&self) -> bool {
        !self.demo && !self.sim.tune.easier()
    }

    fn record_depth(&mut self) {
        if self.counts() && self.sim.depth > self.record.deepest {
            self.record.deepest = self.sim.depth;
            self.new_best = true;
            self.save_record();
        }
    }

    fn spark(&mut self, pos: V2, vel: V2, life: f32, col: u32, size: i32) {
        if self.parts.len() < 500 {
            self.parts.push(Part { pos, vel, life, max: life, col, size });
        }
    }

    fn burst(&mut self, pos: V2, n: u32, speed: f32, col: u32, life: f32) {
        for _ in 0..n {
            let v = V2::from_angle(self.rng.span(0.0, TAU)) * self.rng.span(speed * 0.3, speed);
            let l = self.rng.span(life * 0.5, life);
            let size = self.rng.range(1, 3);
            self.spark(pos, v, l, col, size);
        }
    }

    fn pan_of(&self, pos: V2) -> f32 {
        ((pos.x - self.cam.x) / W as f32 * 2.0 - 1.0).clamp(-1.0, 1.0) * 0.7
    }

    fn handle_events(&mut self) {
        let evs = std::mem::take(&mut self.sim.events);
        // A kept vow says more than a cleared room.
        let kept = evs.contains(&Ev::Vow(true));
        for ev in evs {
            match ev {
                Ev::Cast(skill, pos) => {
                    let bend = self.rng.span(-0.6, 0.6);
                    let pan = self.pan_of(pos);
                    self.sfx.play_bent(0, sfx::CASTS[skill as usize], bend, pan);
                }
                Ev::Hit { pos, dmg, crit } => {
                    let room = self.nums.len() < 48;
                    match self.nums.iter_mut().find(|n| n.life > 0.45 && n.pos.dist(pos) < 12.0) {
                        Some(n) => {
                            n.val += dmg;
                            n.crit |= crit;
                        }
                        None if room => {
                            let off = v2(self.rng.span(-4.0, 4.0), -8.0);
                            self.nums.push(Num { pos: pos + off, val: dmg, life: 0.7, crit });
                        }
                        None => {}
                    }
                    let col = if crit { GOLD } else { WHITE };
                    self.burst(pos, if crit { 5 } else { 2 }, 70.0, col, 0.25);
                    if crit {
                        self.sfx.play_bent(1, sfx::CRIT, 0.0, self.pan_of(pos));
                    } else if self.hit_cd == 0 {
                        self.hit_cd = 3;
                        let bend = self.rng.span(-2.0, 2.0);
                        self.sfx.play_bent(1, sfx::HIT, bend, self.pan_of(pos));
                    }
                }
                Ev::Kill { pos, kind, elite } => {
                    let col = kind_col(kind);
                    let big = elite || kind == Kind::Boss;
                    self.burst(pos, if big { 40 } else { 12 }, if big { 160.0 } else { 90.0 }, col, 0.6);
                    self.rings.push(Ring { pos, r: if big { 44.0 } else { 16.0 }, life: 0.3, max: 0.3, col });
                    self.shake = self.shake.max(if kind == Kind::Boss { 9.0 } else if big { 4.0 } else { 1.2 });
                    let pan = self.pan_of(pos);
                    if kind == Kind::Boss {
                        self.sfx.play(1, sfx::BOSS_DIE);
                        self.flash_t = 0.5;
                        self.burst(pos, 80, 220.0, WHITE, 1.0);
                    } else {
                        self.sfx.play_bent(1, if big { sfx::KILL_BIG } else { sfx::KILL }, 0.0, pan);
                    }
                }
                Ev::Blast { pos, r, skill: Some(Skill::Spire), .. } => {
                    // A row of them goes off at once: spikes, not booms.
                    if self.spikes.len() < 90 {
                        self.spikes.push((pos, r, 0.4));
                    }
                    self.burst(pos, 2, 50.0, skill_col(Skill::Spire), 0.25);
                    self.shake = self.shake.max(0.8);
                }
                Ev::Blast { pos, r, hostile, skill } => {
                    let col = if hostile { RED } else { skill.map_or(GOLD, skill_col) };
                    self.rings.push(Ring { pos, r, life: 0.32, max: 0.32, col });
                    self.burst(pos, (r / 3.0) as u32, r * 3.0, col, 0.35);
                    self.shake = self.shake.max((r / 16.0).min(5.0));
                    let pan = self.pan_of(pos);
                    if hostile {
                        self.sfx.play_bent(3, sfx::THREAT, 0.0, pan);
                    } else {
                        self.sfx.play_bent(1, sfx::BOOM, (40.0 - r) / 8.0, pan);
                    }
                }
                Ev::Beam { a, b, w } => {
                    self.streaks.push(Streak { a, b, w: w + 1.0, life: 0.2, max: 0.2, col: skill_col(Skill::Lance), jag: false });
                    self.shake = self.shake.max(1.5);
                }
                Ev::Arc { a, b } => {
                    self.streaks.push(Streak { a, b, w: 1.0, life: 0.14, max: 0.14, col: skill_col(Skill::Chain), jag: true });
                }
                Ev::Shards(pos) => self.burst(pos, 4, 60.0, WHITE, 0.2),
                Ev::Hurt(d) => {
                    self.hurt_t = 0.35;
                    self.shake = self.shake.max(3.0 + d * 0.2);
                    self.sfx.play(3, sfx::HURT);
                    let pos = self.sim.player.pos;
                    self.burst(pos, 10, 120.0, RED, 0.4);
                }
                Ev::Ability(a, from) => {
                    self.sfx.play(0, sfx::ABILITIES[a as usize]);
                    let pos = self.sim.player.pos;
                    let col = ability_col(a);
                    match a {
                        Ability::Roll => self.burst(pos, 6, 50.0, col, 0.3),
                        Ability::Blink => {
                            self.burst(from, 14, 70.0, col, 0.35);
                            self.burst(pos, 14, 90.0, col, 0.35);
                            self.streaks.push(Streak { a: from, b: pos, w: 2.0, life: 0.18, max: 0.18, col, jag: false });
                        }
                        Ability::Ward => self.rings.push(Ring { pos, r: WARD_R + 6.0, life: 0.25, max: 0.25, col }),
                        Ability::Shove => {
                            self.rings.push(Ring { pos, r: SHOVE_R, life: 0.3, max: 0.3, col });
                            self.burst(pos, 24, 200.0, col, 0.3);
                            self.shake = self.shake.max(2.5);
                        }
                        Ability::Sprint => self.burst(pos, 10, 60.0, col, 0.3),
                        Ability::Still => {
                            self.rings.push(Ring { pos, r: 120.0, life: 0.5, max: 0.5, col });
                            self.flash_t = 0.15;
                        }
                    }
                }
                Ev::Reflect(pos) => {
                    self.sfx.play_bent(1, sfx::REFLECT, 0.0, self.pan_of(pos));
                    self.burst(pos, 6, 80.0, ability_col(Ability::Ward), 0.25);
                }
                Ev::Xp => {
                    self.xp_combo = (self.xp_combo + 1.0).min(12.0);
                    self.sfx.play_bent(2, sfx::XP, self.xp_combo, 0.0);
                }
                Ev::Heal => {
                    self.sfx.play(2, sfx::HEAL);
                    let pos = self.sim.player.pos;
                    self.burst(pos, 10, 60.0, HEAL_COL, 0.5);
                }
                Ev::Rune(slot, r) => {
                    self.sfx.play(2, sfx::CACHE);
                    self.toasts.push((slot, r, 2.4));
                    let pos = self.sim.player.pos;
                    self.rings.push(Ring { pos, r: 30.0, life: 0.4, max: 0.4, col: rune_col(r) });
                }
                Ev::LevelUp => {
                    self.sfx.play(2, sfx::LEVEL);
                    let pos = self.sim.player.pos;
                    self.rings.push(Ring { pos, r: 60.0, life: 0.5, max: 0.5, col: XP_COL });
                }
                Ev::Spawn(_) => {}
                Ev::EnemyShot(pos) => {
                    let pan = self.pan_of(pos);
                    self.sfx.play_bent(3, sfx::ESHOT, 0.0, pan);
                }
                Ev::WindUp(pos) => {
                    let pan = self.pan_of(pos);
                    self.sfx.play_bent(3, sfx::WARN, 0.0, pan);
                }
                Ev::RoomClear => {
                    if !kept {
                        self.sfx.play(2, sfx::CLEAR);
                        self.say("ROOM CLEAR", "", 1.6);
                    }
                }
                Ev::CacheOpen => {
                    self.sfx.play(2, sfx::CACHE);
                    self.burst(centre(), 30, 120.0, GOLD, 0.7);
                }
                Ev::NewFloor => {
                    let d = self.sim.depth;
                    if d > 1 {
                        self.sfx.play(2, sfx::GATE);
                    }
                    self.say(&format!("{} - FLOOR {d}", place_name(d)), "", 2.4);
                    self.record_depth();
                    if !self.demo {
                        self.save_record();
                    }
                }
                Ev::NewRoom => {
                    let room = &self.sim.rooms[self.sim.room];
                    let fight = self.sim.phase == Phase::Fight;
                    let vow = self.sim.trial.map(|t| t.vow);
                    let text = match room.kind {
                        RoomKind::Horde if fight => "A HORDE",
                        RoomKind::Hunt if fight => "A HUNT",
                        RoomKind::Shop => "THE SHOP",
                        RoomKind::Rest if !room.looted => "A SPRING",
                        RoomKind::Vault if !room.looted => "A VAULT",
                        RoomKind::Altar => "AN ALTAR",
                        RoomKind::Forge => "THE FORGE",
                        RoomKind::Stranger if !room.looted => "A STRANGER",
                        RoomKind::Trial if fight => "A TRIAL",
                        _ => "",
                    };
                    if room.kind != RoomKind::Start {
                        self.sfx.play(0, sfx::DODGE);
                        match vow {
                            Some(v) => self.say(&format!("A TRIAL: {}", v.name()), v.desc(), 2.4),
                            None => self.say(text, "", 1.6),
                        }
                    }
                }
                Ev::Warp => {
                    self.sfx.play(2, sfx::GATE);
                    let pos = self.sim.player.pos;
                    let col = hex(PALS[act_of(self.sim.depth)].accent);
                    self.rings.push(Ring { pos, r: 34.0, life: 0.5, max: 0.5, col });
                    self.burst(pos, 20, 90.0, col, 0.5);
                }
                Ev::Coin => {
                    let bend = self.rng.span(-1.0, 1.0);
                    self.sfx.play_bent(2, sfx::COIN, bend, 0.0);
                }
                Ev::Buy(pos) => {
                    self.sfx.play(2, sfx::BUY);
                    self.burst(pos, 24, 110.0, GOLD, 0.6);
                    self.rings.push(Ring { pos, r: 26.0, life: 0.4, max: 0.4, col: GOLD });
                }
                Ev::Boss => {
                    self.sfx.play(3, sfx::BOSS);
                    let name = self.sim.enemies.iter().find(|e| e.kind == Kind::Boss).map_or("", |e| e.boss_name());
                    self.say(name, "", 2.6);
                    self.shake = 5.0;
                }
                Ev::Revive => {
                    self.sfx.play(3, sfx::REVIVE);
                    self.flash_t = 0.5;
                    self.say("THE PHOENIX RISES", "", 2.0);
                }
                Ev::Dead => {
                    self.sfx.hush();
                    self.sfx.play(3, sfx::DEATH);
                    let pos = self.sim.player.pos;
                    self.burst(pos, 50, 140.0, CREAM, 1.0);
                    self.shake = 8.0;
                    if !self.demo {
                        self.save_record();
                    }
                }
                Ev::Won => {
                    self.sfx.hush();
                    self.sfx.play(2, sfx::WIN);
                    if self.counts() && self.sim.bottomed {
                        self.record.bottoms += 1;
                        self.save_record();
                    } else if self.counts() {
                        self.record.wins += 1;
                        if self.sim.tier >= self.record.tier_max && self.record.tier_max < TOP_TIER {
                            self.record.tier_max += 1;
                            self.unlocked = true;
                        }
                        self.save_record();
                    }
                }
                Ev::EnemyBeam { a, b } => {
                    self.streaks.push(Streak { a, b, w: 3.0, life: 0.25, max: 0.25, col: RED, jag: false });
                    self.shake = self.shake.max(2.0);
                    let pan = self.pan_of(a);
                    self.sfx.play_bent(3, sfx::EBEAM, 0.0, pan);
                }
                Ev::TotemShot(pos) => self.burst(pos + v2(0.0, -8.0), 2, 40.0, skill_col(Skill::Totem), 0.2),
                Ev::Block => {
                    self.sfx.play(3, sfx::BLOCK);
                    let pos = self.sim.player.pos;
                    self.rings.push(Ring { pos, r: 22.0, life: 0.35, max: 0.35, col: 0x9AE0_FFFF });
                    self.burst(pos, 12, 90.0, 0x9AE0_FFFF, 0.4);
                }
                Ev::GateOpen => {
                    self.sfx.play(2, sfx::GATE);
                    let col = hex(PALS[act_of(self.sim.depth)].accent);
                    self.burst(stairs_point(), 24, 90.0, col, 0.7);
                }
                Ev::Word(slot, w) => {
                    self.sfx.play(2, sfx::WORD);
                    self.say(w.name(), w.desc(), 3.2);
                    let pos = self.sim.player.pos;
                    let col = self.sim.slots.get(slot).map_or(GOLD, |s| skill_col(s.skill));
                    self.rings.push(Ring { pos, r: 46.0, life: 0.5, max: 0.5, col: GOLD });
                    self.rings.push(Ring { pos, r: 30.0, life: 0.6, max: 0.6, col });
                    self.burst(pos, 26, 120.0, GOLD, 0.7);
                }
                Ev::Strike(pos) => {
                    let top = pos + v2(self.rng.span(-30.0, 30.0), -150.0);
                    self.streaks.push(Streak { a: top, b: pos, w: 1.0, life: 0.22, max: 0.22, col: 0xC08A_FFFF, jag: true });
                    self.rings.push(Ring { pos, r: 14.0, life: 0.25, max: 0.25, col: 0xC08A_FFFF });
                    self.burst(pos, 6, 110.0, WHITE, 0.25);
                    self.shake = self.shake.max(2.0);
                    self.sfx.play_bent(1, sfx::STRIKE, 0.0, self.pan_of(pos));
                }
                Ev::Freeze(pos) => {
                    self.burst(pos, 12, 70.0, 0xBFEC_FFFF, 0.45);
                    self.sfx.play_bent(1, sfx::FREEZE, 0.0, self.pan_of(pos));
                }
                Ev::Quake(pos, r) => {
                    self.rings.push(Ring { pos, r, life: 0.2, max: 0.2, col: 0xD8B0_80FF });
                    self.shake = self.shake.max(1.6);
                    self.sfx.play_bent(1, sfx::QUAKE, 0.0, self.pan_of(pos));
                }
                Ev::Guard(pos) => {
                    self.burst(pos, 3, 90.0, 0xBFEC_FFFF, 0.18);
                    let bend = self.rng.span(-1.5, 1.5);
                    self.sfx.play_bent(1, sfx::TINK, bend, self.pan_of(pos));
                }
                Ev::ShellBreak(pos) => {
                    self.burst(pos, 24, 140.0, 0x9AE0_FFFF, 0.5);
                    self.rings.push(Ring { pos, r: 26.0, life: 0.3, max: 0.3, col: 0x9AE0_FFFF });
                    self.sfx.play_bent(1, sfx::CRACK, 0.0, self.pan_of(pos));
                }
                Ev::Rise(pos) => {
                    self.burst(pos, 20, 70.0, 0x9CFF_9AFF, 0.7);
                    self.rings.push(Ring { pos, r: 30.0, life: 0.6, max: 0.6, col: 0x9CFF_9AFF });
                    self.sfx.play_bent(3, sfx::RISE, 0.0, self.pan_of(pos));
                }
                Ev::Rift { from, to } => {
                    for pos in [from, to] {
                        self.burst(pos, 16, 90.0, 0xC58A_FFFF, 0.45);
                        self.rings.push(Ring { pos, r: 20.0, life: 0.35, max: 0.35, col: 0xC58A_FFFF });
                    }
                    self.sfx.play(0, sfx::RIFT);
                }
                Ev::Vow(held) => {
                    if held {
                        self.sfx.play(2, sfx::VOW);
                        self.say("THE VOW IS KEPT", "THE CACHE GIVES TWO", 2.6);
                        self.burst(centre(), 40, 150.0, room_col(RoomKind::Trial), 0.8);
                    } else {
                        self.sfx.play(3, sfx::VOW_BROKEN);
                        self.say("THE VOW IS BROKEN", "", 1.6);
                    }
                }
                Ev::Oath(o) => {
                    self.sfx.play(2, sfx::OATH);
                    self.say(o.name(), o.desc(), 3.2);
                    let pos = self.sim.player.pos;
                    let col = room_col(RoomKind::Stranger);
                    self.rings.push(Ring { pos, r: 50.0, life: 0.7, max: 0.7, col });
                    self.burst(pos, 26, 80.0, col, 0.8);
                }
                Ev::Reroll => self.sfx.play(2, sfx::REROLL),
                Ev::Turn(pos) => {
                    self.sfx.play(3, sfx::TURN);
                    self.say("THE GLEANER GOES UNDER", "WHAT IT GLEANED COMES UP", 2.6);
                    self.flash_t = 0.25;
                    self.shake = 7.0;
                    self.burst(pos, 60, 180.0, boss_col(GLEANER), 0.9);
                    self.rings.push(Ring { pos, r: 80.0, life: 0.6, max: 0.6, col: boss_col(GLEANER) });
                }
                Ev::Reforge(_, k) => {
                    self.sfx.play(2, sfx::FORGE);
                    self.say(k.name(), "", 2.0);
                    self.burst(centre() + v2(12.0, -40.0), 30, 130.0, 0xFF9A_3AFF, 0.7);
                }
            }
        }
    }

    /// Put a line across the screen, and a smaller one under it.
    fn say(&mut self, text: &str, note: &'static str, secs: f32) {
        self.banner = (text.into(), secs);
        self.note = note;
    }

    fn update_fx(&mut self) {
        self.shake *= 0.86;
        for p in self.parts.iter_mut() {
            p.pos += p.vel * DT;
            p.vel = p.vel * 0.93;
            p.life -= DT;
        }
        self.parts.retain(|p| p.life > 0.0);
        for n in self.nums.iter_mut() {
            n.pos.y -= 22.0 * DT;
            n.life -= DT;
        }
        self.nums.retain(|n| n.life > 0.0);
        for r in self.rings.iter_mut() {
            r.life -= DT;
        }
        self.rings.retain(|r| r.life > 0.0);
        for s in self.streaks.iter_mut() {
            s.life -= DT;
        }
        for s in self.spikes.iter_mut() {
            s.2 -= DT;
        }
        self.spikes.retain(|s| s.2 > 0.0);
        for n in self.news.iter_mut() {
            n.1 -= DT;
        }
        self.news.retain(|n| n.1 > 0.0);
        for t in self.toasts.iter_mut() {
            t.2 -= DT;
        }
        self.toasts.retain(|t| t.2 > 0.0);
        self.streaks.retain(|s| s.life > 0.0);
        // Trails behind your shots.
        if ((self.t * 60.0) as u32).is_multiple_of(2) {
            for i in 0..self.sim.shots.len().min(120) {
                let s = self.sim.shots[i];
                if !s.shard {
                    let col = self.sim.slots.get(s.src.slot as usize).map_or(WHITE, |x| skill_col(x.skill));
                    self.spark(s.pos, V2::ZERO, 0.16, col, 1);
                }
            }
        }
        if let Some(r) = self.sim.player.rush {
            let pos = self.sim.player.pos;
            let side = self.rng.span(-30.0, 30.0);
            self.spark(pos - r.dir * 4.0, r.dir.perp() * side, 0.3, skill_col(Skill::Rush), 2);
        }
        let p = &self.sim.player;
        if p.sprint_t > 0.0 && p.moving {
            let (pos, back) = (p.pos + v2(0.0, 4.0), p.face * -20.0);
            let side = self.rng.span(-6.0, 6.0);
            self.spark(pos, back + p.face.perp() * side, 0.25, ability_col(Ability::Sprint), 1);
        }
    }

    // ----------------------------------------------------------------- draw

    pub fn draw(&mut self) {
        match self.screen {
            Screen::Title => self.draw_title(),
            Screen::Tune => self.draw_tune(),
            Screen::Codex => self.draw_book(),
            Screen::Play | Screen::Over => {
                self.draw_world();
                self.draw_hud();
                if self.sim.choice.is_some() && !self.sheet {
                    self.draw_choice();
                }
                if self.sheet {
                    self.draw_sheet();
                }
                if self.map {
                    self.draw_big_map();
                }
                if self.screen == Screen::Over {
                    self.draw_over();
                }
            }
        }
        // Our own pointer: a crosshair in a fight, an arrow over a menu.
        if self.mouse_active() {
            let (mx, my) = mouse();
            let menu = self.screen != Screen::Play || self.sim.choice.is_some() || self.sheet || self.map;
            if menu {
                trifill(mx, my, mx + 7, my + 4, mx + 3, my + 8, WHITE);
                tri(mx, my, mx + 7, my + 4, mx + 3, my + 8, INK);
            } else {
                let c = fade(WHITE, 0.9);
                line(mx - 5, my, mx - 2, my, c);
                line(mx + 2, my, mx + 5, my, c);
                line(mx, my - 5, mx, my - 2, c);
                line(mx, my + 2, mx, my + 5, c);
                pset(mx, my, RED);
            }
        }
    }

    fn glow(x: i32, y: i32, r: i32, col: u32, a: f32) {
        blend(Blend::Add);
        circfill(x, y, r, fade(col, a));
        blend(Blend::Alpha);
    }

    fn draw_world(&mut self) {
        let sx = if self.shake > 0.3 { self.rng.span(-self.shake, self.shake) } else { 0.0 };
        let sy = if self.shake > 0.3 { self.rng.span(-self.shake, self.shake) } else { 0.0 };
        let (cx, cy) = ((self.cam.x + sx).round() as i32, (self.cam.y + sy).round() as i32);
        cls(INK);
        camera(cx, cy);
        blend(Blend::Replace);
        Image::new(&self.floor, 32, FW as i32, FH as i32).draw(0, 0, 0);
        blend(Blend::Alpha);
        self.draw_ground();

        let s = &self.sim;
        let pal = &PALS[act_of(s.depth)];
        let accent = hex(pal.accent);
        let t = self.t;

        // Doors: barred while there is a fight, else saying where they lead.
        font(FONT_MICRO, 1);
        let here = &s.rooms[s.room];
        for d in 0..4 {
            let Some(to) = here.doors[d] else { continue };
            let to = &s.rooms[to as usize];
            let (dx, dy) = px(door_point(d));
            let (x, y, w, h) = if d % 2 == 0 { (dx - 16, dy - 8, 32, 16) } else { (dx - 8, dy - 16, 16, 32) };
            if s.phase == Phase::Fight {
                rectfill(x, y, w, h, 0x0A0C_10FF);
                for k in 0..4 {
                    if d % 2 == 0 {
                        rectfill(x + 3 + k * 8, y, 2, h, accent);
                    } else {
                        rectfill(x, y + 3 + k * 8, w, 2, accent);
                    }
                }
                rect(x, y, w, h, mix(accent, INK, 0.5));
            } else {
                let c = room_col(to.kind);
                let done = to.seen && spent(to) && !to.exit;
                let pulse = if done { 0.0 } else { 0.5 + 0.5 * math::sin(t * 4.0 + d as f32) };
                rectfill(x, y, w, h, fade(c, if done { 0.08 } else { 0.16 + 0.12 * pulse }));
                let label = if to.exit && to.kind == RoomKind::Fight { "STAIRS" } else { to.kind.name() };
                let lc = if done { mix(c, INK, 0.5) } else { c };
                match d {
                    0 => Self::centred(label, dx, dy + 12, lc),
                    2 => Self::centred(label, dx, dy - 17, lc),
                    1 => Self::shadow_text(label, dx - 12 - text_width(label), dy - 3, lc),
                    _ => Self::shadow_text(label, dx + 12, dy - 3, lc),
                }
            }
        }

        // The stairs down.
        if let Some(g) = s.stairs() {
            let (x, y) = px(g);
            let pulse = 0.5 + 0.5 * math::sin(t * 4.0);
            rrectfill(x - 13, y - 9, 26, 18, 2, 0x0608_0CFF);
            for k in 0..5 {
                rectfill(x - 11 + k, y - 7 + k * 3, 22 - 2 * k, 2, mix(hex(pal.wall), INK, 0.2 + 0.16 * k as f32));
            }
            rrect(x - 13, y - 9, 26, 18, 2, accent);
            Self::glow(x, y, 20, accent, 0.12 + 0.1 * pulse);
            let bob = (pulse * 2.0) as i32;
            trifill(x - 4, y - 17 + bob, x + 4, y - 17 + bob, x, y - 12 + bob, accent);
        }

        // The shop's keeper, or the altar's stone; and wares on their plinths.
        if s.room_kind == RoomKind::Shop {
            let (x, y) = px(centre() + v2(0.0, -34.0));
            ellipsefill(x, y + 9, 8, 3, 0x0000_0070);
            trifill(x - 8, y + 9, x + 8, y + 9, x, y - 10, 0x6A4A_8AFF);
            circfill(x, y - 5, 4, 0x2A20_3CFF);
            let look = (s.player.pos - v2(x as f32, y as f32)).norm();
            pset(x - 1 + (look.x * 1.5) as i32, y - 5, GOLD);
            pset(x + 2 + (look.x * 1.5) as i32, y - 5, GOLD);
        } else if s.room_kind == RoomKind::Altar {
            let (x, y) = px(centre() + v2(0.0, -36.0));
            let c = room_col(RoomKind::Altar);
            let pulse = 0.5 + 0.5 * math::sin(t * 2.5);
            ellipsefill(x, y + 10, 16, 4, 0x0000_0070);
            rrectfill(x - 14, y, 28, 9, 2, 0x2A1A_22FF);
            rrect(x - 14, y, 28, 9, 2, mix(c, INK, 0.3));
            rectfill(x - 10, y - 4, 20, 4, 0x3A22_2CFF);
            Self::glow(x, y - 10, 10, c, 0.2 + 0.15 * pulse);
            trifill(x - 4, y - 6, x + 4, y - 6, x, y - 15 - (pulse * 2.0) as i32, c);
            pset(x, y - 8, WHITE);
        }
        self.draw_prop();
        if !here.wares.is_empty() {
            for (i, w) in here.wares.iter().enumerate() {
                let (x, y) = px(w.pos);
                ellipsefill(x, y + 4, 10, 4, 0x0000_0070);
                ellipsefill(x, y + 2, 9, 4, mix(hex(pal.wall), INK, 0.3));
                ellipse(x, y + 2, 9, 4, mix(hex(pal.wall), WHITE, 0.2));
                if w.sold {
                    continue;
                }
                let live = s.for_sale(w);
                let can = live && s.can_pay(w);
                let bob = (math::sin(t * 3.0 + i as f32) * 1.5) as i32;
                let (cx, cy) = (x, y - 7 + bob);
                let dim = |c: u32| if live { c } else { mix(c, INK, 0.65) };
                if can {
                    Self::glow(cx, cy, 11, GOLD, 0.12);
                }
                match w.item {
                    Item::Heal => {
                        circfill(cx, cy, 6, dim(0x1A3A_22FF));
                        rectfill(cx - 1, cy - 4, 2, 8, dim(HEAL_COL));
                        rectfill(cx - 4, cy - 1, 8, 2, dim(HEAL_COL));
                    }
                    Item::Opt(Opt::Skill(k)) => icon_skill(k, cx, cy, 1.0, dim(skill_col(k))),
                    Item::Opt(Opt::Rank(slot)) => {
                        let k = s.slots.get(slot).map_or(Skill::Bolt, |x| x.skill);
                        icon_skill(k, cx, cy, 1.0, dim(skill_col(k)));
                        trifill(cx + 6, cy - 9, cx + 10, cy - 5, cx + 2, cy - 5, dim(GOLD));
                    }
                    Item::Opt(Opt::Rune(_, r)) => icon_rune(r, cx, cy, 6),
                    Item::Opt(Opt::Boon(b)) => {
                        circfill(cx, cy, 6, mix(XP_COL, INK, 0.7));
                        circ(cx, cy, 6, dim(XP_COL));
                        text(&b.name()[..1], cx - 1, cy - 2, dim(XP_COL));
                    }
                    Item::Opt(Opt::Relic(r)) => icon_relic(r, cx, cy, 6, dim(RELIC_COL)),
                    Item::Opt(Opt::Reforge(slot, k)) => {
                        // The old one, going; the new one, there.
                        if let Some(old) = s.slots.get(slot).filter(|_| live) {
                            icon_skill(old.skill, cx - 9, cy + 2, 0.6, mix(skill_col(old.skill), INK, 0.45));
                        }
                        icon_skill(k, cx + 2, cy - 2, 1.0, dim(skill_col(k)));
                    }
                    Item::Opt(Opt::Twin(_, r)) => {
                        icon_rune(r, cx + 4, cy - 2, 6);
                        icon_rune(r, cx - 3, cy + 1, 6);
                    }
                    Item::Opt(Opt::Oath(o)) => icon_oath(o, cx, cy, 7),
                    Item::Opt(Opt::Refuse) => {}
                }
                font(FONT_MICRO, 1);
                let price = format!("{}", w.price);
                let pw = text_width(&price);
                let pc = if !live {
                    DIM
                } else if w.blood {
                    if can { room_col(RoomKind::Altar) } else { mix(RED, INK, 0.5) }
                } else if can {
                    GOLD
                } else {
                    RED
                };
                if w.blood {
                    // A drop, not a coin.
                    trifill(x - pw / 2 - 5, y + 13, x - pw / 2 - 1, y + 13, x - pw / 2 - 3, y + 9, pc);
                }
                circfill(x - pw / 2 - 3, y + 13, 2, pc);
                Self::shadow_text(&price, x - pw / 2 + 2, y + 11, pc);
                // Standing on it fills a ring; a full ring is a sale.
                if let Some((j, held)) = s.buy {
                    if j == i {
                        let n = (held / 0.7 * 24.0) as i32;
                        for k in 0..n.min(24) {
                            let a = TAU * k as f32 / 24.0 - FRAC_PI_2;
                            pset(x + (math::cos(a) * 13.0) as i32, y + (math::sin(a) * 7.0) as i32 + 2, WHITE);
                        }
                    }
                }
            }
        }

        // The spring, or the cache.
        if s.room_kind == RoomKind::Rest && s.phase != Phase::Cleared {
            let (x, y) = px(centre());
            ellipsefill(x, y + 1, 15, 8, 0x0A14_18FF);
            ellipsefill(x, y + 1, 13, 6, 0x1420_26FF);
            ellipse(x, y + 1, 15, 8, mix(HEAL_COL, INK, 0.6));
        } else if s.phase == Phase::Cleared && s.room_kind == RoomKind::Rest {
            let (x, y) = px(centre());
            let pulse = 0.5 + 0.5 * math::sin(t * 3.0);
            ellipsefill(x, y + 1, 15, 8, 0x0A14_18FF);
            ellipsefill(x, y + 1, 13, 6, mix(0x1A5A_6AFF, HEAL_COL, 0.2 + 0.2 * pulse));
            ellipse(x, y + 1, 15, 8, HEAL_COL);
            ellipse(x, y + 1, (4.0 + 8.0 * (t * 0.6 % 1.0)) as i32, (2.0 + 4.0 * (t * 0.6 % 1.0)) as i32, fade(WHITE, 0.5 - 0.5 * (t * 0.6 % 1.0)));
            Self::glow(x, y - 2, 20, HEAL_COL, 0.14 + 0.08 * pulse);
        } else if s.phase == Phase::Cleared && s.room_kind != RoomKind::Stranger {
            let (x, y) = px(centre());
            let bob = (math::sin(t * 3.0) * 2.0) as i32;
            ellipsefill(x, y + 7, 7, 2, 0x0000_0070);
            Self::glow(x, y - 2 + bob, 14, GOLD, 0.22);
            let d = [[x, y - 9 + bob], [x + 7, y - 2 + bob], [x, y + 5 + bob], [x - 7, y - 2 + bob]];
            polyfill(&d, GOLD);
            polyfill(&[[x, y - 9 + bob], [x + 7, y - 2 + bob], [x, y - 2 + bob]], 0xFFF2_B0FF);
            poly(&d, 0x7A52_10FF);
        }

        // Warnings on the floor.
        for b in &s.blasts {
            if b.delay <= 0.0 || b.wait <= 0.0 {
                continue;
            }
            let (x, y) = px(b.pos);
            let f = 1.0 - b.delay / b.wait;
            let r = b.r as i32;
            if b.hostile {
                // A vent's is orange: it burns your foes as well.
                let c = if b.scald { 0xFF9A_3AFF } else { RED };
                circfill(x, y, r, fade(c, 0.10 + 0.12 * f));
                circfill(x, y, (b.r * f) as i32, fade(c, 0.22));
                circ(x, y, r, fade(c, 0.9));
            } else if b.skill == Some(Skill::Meteor) {
                let c = skill_col(Skill::Meteor);
                circ(x, y, r, fade(c, 0.35 + 0.3 * f));
                ellipsefill(x, y, (b.r * 0.5 * f) as i32, (b.r * 0.25 * f) as i32, 0x0000_0060);
            }
        }
        for f in &s.fires {
            Self::draw_fire(f, t);
        }
        // Foes rising out of the floor.
        for e in &s.enemies {
            if e.spawn > 0.0 {
                let (x, y) = px(e.pos);
                let f = (1.0 - e.spawn / 0.8).clamp(0.0, 1.0);
                let c = kind_col(e.kind);
                ellipsefill(x, y + 2, (e.r * 1.4) as i32, (e.r * 0.7) as i32, 0x0000_0080);
                ellipse(x, y + 2, (e.r * (2.2 - f)) as i32, (e.r * (1.1 - f * 0.5)) as i32, fade(c, 0.4 + 0.6 * f));
            }
        }

        // Mines.
        for m in &s.mines {
            let (x, y) = px(m.pos);
            let c = skill_col(Skill::Mine);
            ellipsefill(x, y + 2, 4, 2, 0x0000_0060);
            circfill(x, y, 3, 0x2A2A_34FF);
            circ(x, y, 3, c);
            let armed = m.arm <= 0.0;
            if armed && (t * 4.0) as i32 % 2 == 0 {
                pset(x, y, RED);
                Self::glow(x, y, 5, RED, 0.3);
            } else {
                pset(x, y, if armed { 0x6A20_20FF } else { DIM });
            }
        }

        // Vortices: a turning pool on the floor.
        for p in &s.pools {
            let (x, y) = px(p.pos);
            let c = skill_col(Skill::Vortex);
            let a = (p.life / 0.4).min(1.0);
            blend(Blend::Add);
            circfill(x, y, p.r as i32, fade(c, 0.10 * a));
            circ(x, y, p.r as i32, fade(c, 0.5 * a));
            for i in 0..10 {
                let k = (t * 0.9 + i as f32 / 10.0) % 1.0;
                let at = p.pos + V2::from_angle(t * 5.0 + i as f32 * 0.63 + k * 3.0) * (p.r * (1.0 - k));
                let (ax, ay) = px(at);
                rectfill(ax, ay, 2, 2, fade(mix(c, WHITE, k), a * (0.4 + 0.6 * k)));
            }
            blend(Blend::Alpha);
            circfill(x, y, 2, INK);
        }

        // Motes.
        for m in &s.motes {
            let (x, y) = px(m.pos);
            match m.kind {
                MoteKind::Xp(_) => {
                    Self::glow(x, y, 3, XP_COL, 0.3);
                    rectfill(x - 1, y - 1, 2, 2, XP_COL);
                }
                MoteKind::Rune => {
                    let b = (math::sin(t * 6.0 + x as f32) * 1.5) as i32;
                    Self::glow(x, y + b, 7, GOLD, 0.35);
                    let d = [[x, y - 5 + b], [x + 4, y + b], [x, y + 5 + b], [x - 4, y + b]];
                    polyfill(&d, GOLD);
                    poly(&d, WHITE);
                }
                MoteKind::Coin(_) => {
                    let wide = ((t * 8.0 + x as f32).sin().abs() * 2.0) as i32 + 1;
                    Self::glow(x, y, 4, GOLD, 0.25);
                    ellipsefill(x, y, wide, 2, GOLD);
                    pset(x, y - 1, WHITE);
                }
                MoteKind::Heal => {
                    Self::glow(x, y, 5, HEAL_COL, 0.3);
                    rectfill(x - 1, y - 3, 2, 6, HEAL_COL);
                    rectfill(x - 3, y - 1, 6, 2, HEAL_COL);
                }
            }
        }

        // A boss lining up its rays: thin while they turn, hot once they hold.
        for e in &s.enemies {
            if e.rays > 0 && e.tell > 0.0 && e.hp > 0.0 {
                let locked = e.tell < 0.4;
                for k in 0..e.rays {
                    let d = e.aim.rot(TAU * k as f32 / e.rays as f32);
                    let ((x0, y0), (x1, y1)) = (px(e.pos), px(e.pos + d * s.ray(e.pos, d, 420.0)));
                    line(x0, y0, x1, y1, fade(RED, if locked { 0.9 } else { 0.4 }));
                    if locked {
                        let (ox, oy) = px(d.perp() * 2.0);
                        line(x0 + ox, y0 + oy, x1 + ox, y1 + oy, fade(RED, 0.3));
                        line(x0 - ox, y0 - oy, x1 - ox, y1 - oy, fade(RED, 0.3));
                    }
                }
            }
        }
        let up = |e: &&Enemy| e.spawn <= 0.0 && e.hp > 0.0;
        for e in s.enemies.iter().filter(up).filter(|e| e.under) {
            Self::draw_under(e, t);
        }
        for e in s.enemies.iter().filter(up).filter(|e| e.elite) {
            Self::draw_aura(e, t);
        }
        for &(pos, r, left) in &self.spikes {
            Self::draw_spike(pos, r, left / 0.4);
        }
        // What the last boss carries: a colour for each skill of yours.
        let orbs: Vec<u32> = s.slots.iter().map(|x| skill_col(x.skill)).collect();
        for e in s.enemies.iter().filter(up).filter(|e| !e.under) {
            Self::draw_enemy(e, t, s.player.pos, &orbs);
        }
        self.draw_player();
        for h in &s.hounds {
            Self::draw_hound(h, t);
        }

        let s = &self.sim;
        // Totems.
        for tm in &s.totems {
            if tm.life < 1.0 && (t * 14.0) as i32 % 2 == 0 {
                continue;
            }
            let (x, y) = px(tm.pos);
            let c = skill_col(Skill::Totem);
            ellipsefill(x, y + 3, 5, 2, 0x0000_0070);
            rectfill(x - 2, y - 7, 4, 10, mix(c, INK, 0.55));
            rect(x - 2, y - 7, 4, 10, mix(c, INK, 0.2));
            let bob = (math::sin(t * 5.0 + tm.pos.x) * 1.5) as i32;
            Self::glow(x, y - 11 + bob, 5, c, 0.45);
            let d = [[x, y - 15 + bob], [x + 3, y - 11 + bob], [x, y - 7 + bob], [x - 3, y - 11 + bob]];
            polyfill(&d, c);
            pset(x, y - 11 + bob, WHITE);
        }
        // Glaives: a turning four-pointed blade.
        for g in &s.glaives {
            let (x, y) = px(g.pos);
            let c = skill_col(Skill::Glaive);
            Self::glow(x, y, g.r as i32 + 3, c, 0.3);
            for k in 0..2 {
                let d = V2::from_angle(t * 22.0 + k as f32 * FRAC_PI_2);
                let (ax, ay) = px(g.pos + d * (g.r + 1.0));
                let (bx, by) = px(g.pos - d * (g.r + 1.0));
                let (qx, qy) = px(g.pos + d.perp() * 2.0);
                let (rx, ry) = px(g.pos - d.perp() * 2.0);
                trifill(ax, ay, qx, qy, rx, ry, c);
                trifill(bx, by, qx, qy, rx, ry, c);
            }
            pset(x, y, WHITE);
        }
        // Blades.
        for o in &s.orbs {
            let (x, y) = px(o.pos);
            let c = skill_col(Skill::Orbit);
            let d = V2::from_angle(o.angle + 1.9);
            let (ax, ay) = px(o.pos + d * 5.0);
            let (bx, by) = px(o.pos - d * 5.0);
            let (qx, qy) = px(o.pos + d.perp() * 2.5);
            Self::glow(x, y, 6, c, 0.3);
            trifill(ax, ay, bx, by, qx, qy, c);
            line(ax, ay, bx, by, WHITE);
        }
        // Your shots.
        blend(Blend::Add);
        for sh in &s.shots {
            let (x, y) = px(sh.pos);
            let c = if sh.shard { 0xFFF0_C0FF } else { s.slots.get(sh.src.slot as usize).map_or(WHITE, |x| skill_col(x.skill)) };
            let tail = sh.pos - sh.vel.norm() * if sh.shard { 4.0 } else { 7.0 };
            let (tx, ty) = px(tail);
            circfill(x, y, sh.r as i32 + 2, fade(c, 0.3));
            line(tx, ty, x, y, c);
        }
        blend(Blend::Alpha);
        for sh in &s.shots {
            if !sh.shard {
                let (x, y) = px(sh.pos);
                circfill(x, y, (sh.r * 0.6) as i32, WHITE);
            }
        }
        // Theirs: always the same hot pink, so they read at a glance.
        for sh in &s.eshots {
            let (x, y) = px(sh.pos);
            Self::glow(x, y, 6, 0xFF30_70FF, 0.35);
            circfill(x, y, 3, 0xFF4A_8AFF);
            circfill(x, y, 1, WHITE);
        }
        // A meteor on its way down.
        for b in &s.blasts {
            if b.delay > 0.0 && !b.hostile && b.skill == Some(Skill::Meteor) {
                let f = b.delay / b.wait.max(0.01);
                let at = b.pos + v2(40.0, -170.0) * f;
                let (x, y) = px(at);
                let (tx, ty) = px(at + v2(8.0, -34.0));
                let c = skill_col(Skill::Meteor);
                line(tx, ty, x, y, fade(c, 0.7));
                line(tx + 1, ty, x + 1, y, fade(GOLD, 0.5));
                Self::glow(x, y, 7, c, 0.5);
                circfill(x, y, 3, 0xFFE0_B0FF);
            }
        }

        // Effects.
        blend(Blend::Add);
        for r in &self.rings {
            let f = 1.0 - r.life / r.max;
            let (x, y) = px(r.pos);
            let rad = (r.r * (0.35 + 0.65 * f)) as i32;
            circfill(x, y, rad, fade(r.col, 0.28 * (1.0 - f)));
            circ(x, y, rad, fade(r.col, 1.0 - f));
            circ(x, y, (rad - 1).max(0), fade(r.col, 0.6 * (1.0 - f)));
        }
        for st in &self.streaks {
            let f = st.life / st.max;
            if st.jag {
                // Lightning: a crooked path, redrawn crooked each frame.
                let n = ((st.a.dist(st.b) / 10.0) as i32).clamp(2, 12);
                let side = (st.b - st.a).norm().perp();
                let mut prev = st.a;
                for i in 1..=n {
                    let mut p = st.a + (st.b - st.a) * (i as f32 / n as f32);
                    if i < n {
                        p += side * self.rng.span(-5.0, 5.0);
                    }
                    let ((x0, y0), (x1, y1)) = (px(prev), px(p));
                    line(x0, y0, x1, y1, fade(st.col, f));
                    line(x0, y0 + 1, x1, y1 + 1, fade(WHITE, f * 0.6));
                    prev = p;
                }
            } else {
                let side = (st.b - st.a).norm().perp() * (st.w * (0.4 + 0.6 * f));
                let q = [px(st.a + side), px(st.b + side), px(st.b - side), px(st.a - side)];
                polyfill(&q.map(|(x, y)| [x, y]), fade(st.col, f * 0.8));
                let ((x0, y0), (x1, y1)) = (px(st.a), px(st.b));
                line(x0, y0, x1, y1, fade(WHITE, f));
            }
        }
        for p in &self.parts {
            let f = p.life / p.max;
            let (x, y) = px(p.pos);
            if p.size <= 1 {
                pset(x, y, fade(p.col, f));
            } else {
                rectfill(x - 1, y - 1, p.size, p.size, fade(p.col, f));
            }
        }
        blend(Blend::Alpha);

        font(FONT_MICRO, 1);
        for n in &self.nums {
            let (x, y) = px(n.pos);
            let c = if n.crit { GOLD } else { WHITE };
            let a = (n.life / 0.3).min(1.0);
            let v = n.val.round().max(1.0) as i32;
            if n.crit {
                font(FONT_8X8, 1);
                text!(x - 7, y - 2, fade(INK, a), "{}", v);
                text!(x - 8, y - 3, fade(c, a), "{}", v);
                font(FONT_MICRO, 1);
            } else {
                text!(x - 3, y + 1, fade(INK, a), "{}", v);
                text!(x - 4, y, fade(c, a), "{}", v);
            }
        }
        camera(0, 0);
    }

    fn draw_player(&self) {
        let p = &self.sim.player;
        if self.sim.phase == Phase::Dead {
            return;
        }
        let (x, y) = px(p.pos);
        let bob = if p.moving { (math::sin(self.t * 16.0) * 1.2) as i32 } else { 0 };
        let accent = 0x4AD6_C8FF;
        ellipsefill(x, y + 5, 5, 2, 0x0000_0070);
        let blink = p.inv > 0.0 && p.rush.is_none() && p.dodge_t <= 0.0 && p.ward_t <= 0.0 && (self.t * 20.0) as i32 % 2 == 0;
        let a = if blink { 0.35 } else { 1.0 };
        // Cloak trailing behind the way we walk.
        let back = p.face * -1.0;
        let (c1x, c1y) = px(p.pos + back * 1.0 + back.perp() * 4.5);
        let (c2x, c2y) = px(p.pos + back * 1.0 - back.perp() * 4.5);
        let (c3x, c3y) = px(p.pos + back * (if p.moving { 9.0 } else { 6.0 }) + v2(0.0, 2.0));
        trifill(c1x, c1y + bob, c2x, c2y + bob, c3x, c3y, fade(accent, a));
        circfill(x, y - 1 + bob, 4, fade(0x2A30_3CFF, a));
        circfill(x, y - 2 + bob, 3, fade(CREAM, a));
        // Eyes look where we aim.
        let (ex, ey) = px(p.pos + p.aim * 2.0);
        pset(ex - 1, ey - 2 + bob, INK);
        pset(ex + 1, ey - 2 + bob, INK);
        if self.sim.has_relic(Relic::Aegis) && p.aegis_cd <= 0.0 {
            circ(x, y - 1 + bob, 7, fade(0x9AE0_FFFF, 0.45 + 0.2 * math::sin(self.t * 4.0)));
        }
        if p.ward_t > 0.0 {
            let col = ability_col(Ability::Ward);
            let a = (p.ward_t / 0.1).min(1.0);
            let r = WARD_R as i32 - 2 + (math::sin(self.t * 30.0) * 1.0) as i32;
            Self::glow(x, y - 1, r, col, 0.18 * a);
            circ(x, y - 1, r, fade(col, 0.9 * a));
            circ(x, y - 1, r - 1, fade(WHITE, 0.4 * a));
        }
        let (ax, ay) = px(p.pos + p.aim * 11.0);
        let c = self.sim.slots.first().map_or(WHITE, |s| skill_col(s.skill));
        Self::glow(ax, ay, 2, c, 0.6);
        pset(ax, ay, c);
    }

    fn draw_enemy(e: &Enemy, t: f32, player: V2, orbs: &[u32]) {
        // Frozen, nothing about it moves.
        let t = if e.frozen > 0.0 { e.id as f32 } else { t };
        let (x, ground) = px(e.pos);
        let r = e.r as i32;
        // A hopper mid-leap rides an arc above its shadow.
        let lift = if e.kind == Kind::Hopper && e.state == 2 {
            let f = e.from.dist(e.pos) / e.from.dist(e.goal).max(1.0);
            math::sin(f.clamp(0.0, 1.0) * core::f32::consts::PI) * 20.0
        } else {
            e.lift * 34.0
        };
        let y = ground - lift as i32;
        let mut c = kind_col(e.kind);
        if e.kind == Kind::Wraith {
            c = fade(c, 0.55 + 0.15 * math::sin(t * 6.0 + e.id as f32));
        }
        if e.kind == Kind::Blinker && e.state == 1 {
            // Going: it thins out here and gathers where it will land.
            c = fade(c, (e.t / 0.7).clamp(0.15, 1.0));
        }
        if e.chill_t > 0.0 {
            c = mix(c, 0x9AE0_FFFF, 0.55);
        }
        if e.flash > 0.0 {
            c = WHITE;
        }
        let dark = mix(c, INK, 0.45);
        let f = e.facing;
        let wob = math::sin(t * 9.0 + e.id as f32);
        let sh = (r as f32 * (1.0 - 0.5 * e.lift)) as i32;
        ellipsefill(x, ground + r, sh, (sh / 3).max(1), 0x0000_0070);
        if e.elite {
            Self::glow(x, y, r + 5, GOLD, 0.25);
            circ(x, y, r + 2, GOLD);
        }
        // A lunge about to happen: the line it will take.
        if e.tell > 0.0 && e.rays == 0 {
            let len = e.reach;
            let ((x0, y0), (x1, y1)) = (px(e.pos), px(e.pos + e.aim * len));
            // A lancer's line is thin until it locks, then it burns.
            let lancer = e.kind == Kind::Lancer;
            let locked = lancer && e.tell < 0.35;
            line(x0, y0, x1, y1, fade(RED, if lancer && !locked { 0.4 } else { 0.85 }));
            let side = e.aim.perp() * if lancer { if locked { 2.0 } else { 0.0 } } else { e.r };
            let (ax, ay) = px(e.pos + side);
            let (bx, by) = px(e.pos + side + e.aim * len);
            let (cx, cy) = px(e.pos - side);
            let (dx, dy) = px(e.pos - side + e.aim * len);
            line(ax, ay, bx, by, fade(RED, 0.3));
            line(cx, cy, dx, dy, fade(RED, 0.3));
        }
        let eye = |ox: f32, oy: f32| {
            let (ex, ey) = px(e.pos + f * ox + f.perp() * oy);
            pset(ex, ey, INK);
        };
        match e.kind {
            Kind::Grub => {
                let (bx, by) = px(e.pos - f * 3.0);
                circfill(bx, by, r - 1 + (wob > 0.0) as i32, dark);
                circfill(x, y, r - 1, c);
                eye(3.0, 2.0);
                eye(3.0, -2.0);
            }
            Kind::Mite => {
                circfill(x, y, r, c);
                let k = if wob > 0.0 { 1 } else { -1 };
                line(x - r - 1, y + k, x + r + 1, y - k, dark);
                pset(px(e.pos + f * 2.0).0, px(e.pos + f * 2.0).1, INK);
            }
            Kind::Dart => {
                let stretch = if e.state == 2 { 1.6 } else if e.state == 1 { 0.7 } else { 1.0 };
                let d = if e.state == 0 { f } else { e.aim };
                let (ax, ay) = px(e.pos + d * (e.r * 1.5 * stretch));
                let (bx, by) = px(e.pos - d * e.r + d.perp() * e.r);
                let (cx, cy) = px(e.pos - d * e.r - d.perp() * e.r);
                trifill(ax, ay, bx, by, cx, cy, c);
                tri(ax, ay, bx, by, cx, cy, dark);
                if e.state == 1 {
                    Self::glow(x, y, r + 3, RED, 0.4);
                }
            }
            Kind::Spitter => {
                circfill(x, y, r, c);
                circ(x, y, r, dark);
                let (mx, my) = px(e.pos + f * 3.0);
                circfill(mx, my, 2, INK);
                if e.t < 0.35 {
                    Self::glow(mx, my, 4, 0xFF30_70FF, 0.5);
                }
            }
            Kind::Splitter => {
                let o = 2.0 + wob;
                let (ax, ay) = px(e.pos + v2(-o, 0.0));
                let (bx, by) = px(e.pos + v2(o, 0.0));
                circfill(ax, ay, r - 2, dark);
                circfill(bx, by, r - 2, c);
                circ(ax, ay, r - 2, c);
                pset(ax, ay, INK);
                pset(bx, by, INK);
            }
            Kind::Brute => {
                let j = if e.state == 1 { (wob * 1.5) as i32 } else { 0 };
                rrectfill(x - r + j, y - r, r * 2, r * 2, 3, c);
                rrect(x - r + j, y - r, r * 2, r * 2, 3, dark);
                trifill(x - r + j, y - r, x - r + 3 + j, y - r, x - r - 1 + j, y - r - 4, CREAM);
                trifill(x + r + j, y - r, x + r - 3 + j, y - r, x + r + 1 + j, y - r - 4, CREAM);
                rectfill(x - 3 + j, y - 1, 2, 2, INK);
                rectfill(x + 2 + j, y - 1, 2, 2, INK);
            }
            Kind::Bomber => {
                let hot = e.state == 1 && (t * 18.0) as i32 % 2 == 0;
                circfill(x, y, r, if hot { WHITE } else { c });
                circ(x, y, r, dark);
                line(x, y - r, x + 2, y - r - 3, DIM);
                Self::glow(x + 2, y - r - 3, 3, 0xFF8A_2AFF, 0.5 + 0.3 * wob);
                pset(x + 2, y - r - 3, GOLD);
            }
            Kind::Weaver => {
                let a = t * 2.0 + e.id as f32;
                let q: [[i32; 2]; 4] = core::array::from_fn(|i| {
                    let p = e.pos + V2::from_angle(a + i as f32 * FRAC_PI_2) * (e.r + 2.0);
                    [px(p).0, px(p).1]
                });
                polyfill(&q, c);
                poly(&q, dark);
                circfill(x, y, 2, INK);
                pset(px(e.pos + f * 1.0).0, px(e.pos + f * 1.0).1, WHITE);
            }
            Kind::Boss => Self::draw_boss(e, t, player, x, y, orbs),
            Kind::Polyp | Kind::Crab | Kind::Angler | Kind::Urchin | Kind::Siren => Self::draw_silt(e, t, c, dark, x, y),
            Kind::Cinder => {
                // A lick of flame on a coal.
                let k = ((t * 12.0 + e.id as f32) as i32 % 3) - 1;
                trifill(x - r + 1, y, x + r - 1, y, x + k, y - r - 4, mix(c, GOLD, 0.5));
                circfill(x, y, r - 1, c);
                circfill(x, y + 1, r - 3, mix(c, INK, 0.5));
                Self::glow(x, y, r + 3, c, 0.25);
            }
            Kind::Mortar => {
                // A squat tub with its barrel in the air; it kicks as it fires.
                let kick = if e.t > 2.6 { 2 } else { 0 };
                rrectfill(x - r, y - 2 + kick, r * 2, r + 1, 2, dark);
                rrect(x - r, y - 2 + kick, r * 2, r + 1, 2, c);
                rectfill(x - 2, y - r - 2 + kick * 2, 5, r + 1, c);
                rect(x - 2, y - r - 2 + kick * 2, 5, r + 1, dark);
                if e.t < 0.4 || kick > 0 {
                    Self::glow(x, y - r - 2, 5, 0xFF8A_2AFF, 0.6);
                }
                pset(x - 3, y + 2 + kick, INK);
                pset(x + 3, y + 2 + kick, INK);
            }
            Kind::Wisp => {
                Self::glow(x, y, r + 4, c, 0.3 + 0.15 * wob);
                circfill(x, y, r - 1, c);
                pset(x, y, WHITE);
                let (tx, ty) = px(e.pos - f * (e.r + 3.0));
                pset(tx, ty, fade(c, 0.6));
            }
            Kind::Blinker => {
                let d: [[i32; 2]; 4] = [[x, y - r - 1], [x + r - 1, y], [x, y + r + 1], [x - r + 1, y]];
                polyfill(&d, c);
                poly(&d, dark);
                rectfill(x - 2, y - 1, 2, 2, INK);
                rectfill(x + 1, y - 1, 2, 2, INK);
                if e.state == 1 {
                    let (gx, gy) = px(e.goal);
                    let a = 1.0 - (e.t / 0.7).clamp(0.0, 1.0);
                    let g: [[i32; 2]; 4] = [[gx, gy - r - 1], [gx + r - 1, gy], [gx, gy + r + 1], [gx - r + 1, gy]];
                    poly(&g, fade(kind_col(Kind::Blinker), 0.3 + 0.7 * a));
                }
            }
            Kind::Husk => {
                let swell = if e.t < 0.5 { 1 } else { 0 };
                circfill(x, y, r + swell, dark);
                circ(x, y, r + swell, c);
                for k in 0..8 {
                    let (ax, ay) = px(e.pos + V2::from_angle(e.id as f32 + TAU * k as f32 / 8.0) * (e.r - 2.0));
                    rectfill(ax - 1, ay - 1 - (ground - y), 2, 2, if swell > 0 { 0xFF4A_8AFF } else { c });
                }
                circfill(x, y, 3, INK);
                pset(px(e.pos + f * 1.5).0, px(e.pos + f * 1.5).1, RED);
            }
            Kind::Hopper => {
                // Squat before the leap, stretched in the air.
                let (w, h) = match e.state {
                    1 => (r + 2, r - 2),
                    2 => (r - 1, r + 1),
                    _ => (r, r - 1 + (wob > 0.6) as i32),
                };
                ellipsefill(x, y, w, h, c);
                ellipse(x, y, w, h, dark);
                line(x - w, y + h - 1, x - w - 2, y + h + 2, dark);
                line(x + w, y + h - 1, x + w + 2, y + h + 2, dark);
                eye(2.0, 2.0);
                eye(2.0, -2.0);
            }
            Kind::Hive => {
                let swell = if e.t < 0.5 { 1 } else { 0 };
                circfill(x, y, r + swell, dark);
                circfill(x, y - 1, r - 1 + swell, c);
                circ(x, y, r + swell, mix(c, INK, 0.6));
                for (ox, oy) in [(-3, -2), (3, -3), (0, 3), (-4, 3), (4, 2)] {
                    circfill(x + ox, y + oy, 1, INK);
                }
                if swell > 0 {
                    Self::glow(x, y, r + 4, c, 0.35);
                }
            }
            Kind::Lancer => {
                let d = if e.state == 1 { e.aim } else { f };
                let (ax, ay) = px(e.pos + d * (e.r + 5.0));
                let (bx, by) = px(e.pos - d * e.r);
                let (qx, qy) = px(e.pos + d.perp() * (e.r - 1.0));
                let (rx, ry) = px(e.pos - d.perp() * (e.r - 1.0));
                polyfill(&[[ax, ay], [qx, qy], [bx, by], [rx, ry]], c);
                poly(&[[ax, ay], [qx, qy], [bx, by], [rx, ry]], dark);
                line(x, y, ax, ay, CREAM);
                if e.state == 1 {
                    Self::glow(ax, ay, 4, RED, 0.3 + 0.5 * (1.0 - e.tell).clamp(0.0, 1.0));
                }
            }
            Kind::Wraith => {
                let (tx, ty) = px(e.pos - f * (e.r + 5.0) + f.perp() * (wob * 2.0));
                let (qx, qy) = px(e.pos + f.perp() * e.r);
                let (rx, ry) = px(e.pos - f.perp() * e.r);
                trifill(tx, ty, qx, qy, rx, ry, fade(c, 0.6));
                circfill(x, y, r, c);
                eye(2.0, 2.0);
                eye(2.0, -2.0);
            }
        }
        // Statuses.
        if e.burn_t > 0.0 {
            let k = ((t * 14.0) as i32 + e.id as i32) % 3;
            Self::glow(x, y - r, 3, 0xFF8A_2AFF, 0.6);
            pset(x - 2 + k * 2, y - r - 1 - k, 0xFFD0_5AFF);
        }
        if e.shock > 0.0 && (t * 12.0) as i32 % 2 == 0 {
            line(x - r, y - r - 2, x - r + 2, y - r, 0xC08A_FFFF);
            line(x + r, y + r - 4, x + r - 2, y + r - 2, 0xC08A_FFFF);
        }
        // Health, once hurt.
        if e.kind != Kind::Boss && e.hp < e.max_hp {
            let w = (r * 2).max(8);
            rectfill(x - w / 2, y - r - 5, w, 2, 0x0000_00A0);
            rectfill(x - w / 2, y - r - 5, ((w as f32) * (e.hp / e.max_hp)).ceil() as i32, 2, if e.elite { GOLD } else { RED });
        }
        if e.elite || e.frozen > 0.0 {
            Self::draw_worn(e, t, x, y);
        }
    }

    /// Each boss has its own body; all of them watch you, and redden when
    /// they are half dead.
    fn draw_boss(e: &Enemy, t: f32, player: V2, x: i32, y: i32, orbs: &[u32]) {
        let r = e.r as i32;
        let c = if e.flash > 0.0 { WHITE } else { boss_col(e.variant) };
        let dark = mix(c, INK, 0.55);
        let rage = e.hp < e.max_hp * 0.5;
        let at = v2(e.pos.x, y as f32);
        let look = (player - e.pos).norm();
        Self::glow(x, y, r + 10, c, if rage { 0.3 } else { 0.16 });
        let spikes = |n: i32, len: f32, spin: f32| {
            for i in 0..n {
                let d = V2::from_angle(t * spin * if rage { 2.0 } else { 1.0 } + TAU * i as f32 / n as f32);
                let (ax, ay) = px(at + d * (e.r + len));
                let (bx, by) = px(at + d * (e.r - 2.0) + d.perp() * 3.0);
                let (cx, cy) = px(at + d * (e.r - 2.0) - d.perp() * 3.0);
                trifill(ax, ay, bx, by, cx, cy, c);
            }
        };
        let eye = |off: f32, size: i32| {
            let (ex, ey) = px(at + look * off);
            circfill(ex, ey, size, CREAM);
            let (qx, qy) = px(at + look * (off + size as f32 * 0.4));
            circfill(qx, qy, (size / 2).max(1), if rage { RED } else { INK });
        };
        match e.variant {
            1 => {
                // The Bounder: a great squat hopper.
                let s = if e.lift > 0.0 { -2 } else if e.state != 0 { 2 } else { 0 };
                for side in [-1, 1] {
                    line(x + side * (r - 2), y + r - 6, x + side * (r + 7), y + r - 9 - s, dark);
                    line(x + side * (r + 7), y + r - 9 - s, x + side * (r + 5), y + r - 2, dark);
                }
                ellipsefill(x, y, r + 2 + s, r - 3 - s, dark);
                ellipsefill(x, y - 2, r + s, r - 5 - s, c);
                ellipse(x, y, r + 2 + s, r - 3 - s, c);
                eye(5.0, 4);
            }
            2 => {
                // The Lens: glass rings round one wide eye, prisms in orbit.
                for i in 0..4 {
                    let p = at + V2::from_angle(t * 1.4 + i as f32 * FRAC_PI_2) * (e.r + 8.0);
                    let (qx, qy) = px(p);
                    polyfill(&[[qx, qy - 4], [qx + 3, qy], [qx, qy + 4], [qx - 3, qy]], mix(c, WHITE, 0.4));
                }
                circfill(x, y, r, dark);
                circ(x, y, r, c);
                circ(x, y, r - 3, mix(c, WHITE, 0.4));
                eye(2.0, 7);
            }
            3 => {
                // The Furnace: an iron box with fire behind its grate.
                let hot = mix(0xFF5A_1AFF, GOLD, 0.5 + 0.5 * math::sin(t * 8.0));
                for k in -1..=1 {
                    let h = 5 + ((t * 10.0 + k as f32 * 2.0).sin() * 2.0) as i32;
                    trifill(x + k * 8 - 3, y - r, x + k * 8 + 3, y - r, x + k * 8, y - r - h, hot);
                }
                rrectfill(x - r, y - r, r * 2, r * 2, 4, dark);
                rrect(x - r, y - r, r * 2, r * 2, 4, c);
                rectfill(x - r + 4, y + 2, r * 2 - 8, r - 6, hot);
                for k in 0..5 {
                    rectfill(x - r + 5 + k * 5, y + 2, 2, r - 6, INK);
                }
                for side in [-1, 1] {
                    rectfill(x + side * 6 - 2, y - 8, 5, 4, CREAM);
                    rectfill(x + side * 6 - 1 + (look.x * 1.5) as i32, y - 7 + (look.y * 1.2) as i32, 2, 2, if rage { RED } else { INK });
                }
            }
            4 => {
                // The Maw: spikes, and jaws that follow you.
                spikes(12, 7.0, 1.6);
                circfill(x, y, r, dark);
                circ(x, y, r, c);
                let gape = 0.45 + 0.2 * math::sin(t * 5.0);
                let (ax, ay) = px(at + look.rot(gape) * (e.r - 1.0));
                let (bx, by) = px(at + look.rot(-gape) * (e.r - 1.0));
                let (mx, my) = px(at - look * 3.0);
                trifill(mx, my, ax, ay, bx, by, 0x2A06_0CFF);
                for k in [0.35, 0.7] {
                    for (px0, py0) in [(ax, ay), (bx, by)] {
                        pset(mx + ((px0 - mx) as f32 * k) as i32, my + ((py0 - my) as f32 * k) as i32, CREAM);
                    }
                }
                for side in [-1.0, 1.0] {
                    let (ex, ey) = px(at + look.rot(side * 1.2) * (e.r * 0.55));
                    circfill(ex, ey, 2, CREAM);
                    pset(ex, ey, if rage { RED } else { INK });
                }
            }
            5 | 6 => {
                // The Twins: one bright, one dark.
                let d = [[x, y - r - 3], [x + r + 1, y], [x, y + r + 3], [x - r - 1, y]];
                polyfill(&d, if e.variant == 5 { c } else { dark });
                poly(&d, if e.variant == 5 { dark } else { c });
                poly(&[[x, y - r], [x + r - 2, y], [x, y + r], [x - r + 2, y]], mix(c, WHITE, 0.3));
                eye(1.5, 4);
            }
            7 => {
                // The Matron: a swollen hive.
                circfill(x, y, r + 1, dark);
                circfill(x, y - 1, r - 1, c);
                for (ox, oy) in [(-6, -4), (6, -5), (0, 7), (-7, 4), (7, 4), (0, -8)] {
                    circfill(x + ox, y + oy, 2, INK);
                }
                eye(2.0, 3);
            }
            8 => {
                // The Bellows: a bag of hot air with a lit wick.
                let puff = (math::sin(t * 6.0) * 1.5) as i32;
                ellipsefill(x, y, r + puff, r - puff, c);
                ellipse(x, y, r + puff, r - puff, dark);
                line(x - r - puff, y, x + r + puff, y, dark);
                trifill(x - 3, y - r + puff, x + 3, y - r + puff, x, y - r - 6 + puff, mix(0xFF5A_1AFF, GOLD, 0.5 + 0.5 * math::sin(t * 9.0)));
                eye(3.0, 4);
            }
            9 => {
                // The Veil: more cloth than body.
                let sway = math::sin(t * 4.0) * 3.0;
                let (tx, ty) = px(at - look * (e.r + 9.0) + look.perp() * sway);
                let (qx, qy) = px(at + look.perp() * (e.r + 1.0));
                let (rx, ry) = px(at - look.perp() * (e.r + 1.0));
                trifill(tx, ty, qx, qy, rx, ry, fade(c, 0.45));
                circfill(x, y, r, fade(c, 0.75));
                circ(x, y, r, fade(WHITE, 0.5));
                eye(2.0, 4);
            }
            10 => Self::draw_lamplighter(e, t, at, look, c, dark),
            GLEANER => Self::draw_gleaner(e, t, at, look, c, orbs),
            _ => {
                // The Brood: a ring of spikes turning round a body.
                spikes(8, 6.0, 1.2);
                circfill(x, y, r, dark);
                circ(x, y, r, c);
                circ(x, y, r - 3, mix(c, INK, 0.3));
                eye(4.0, 5);
            }
        }
    }

    // ------------------------------------------------------------------ HUD

    fn bar(x: i32, y: i32, w: i32, h: i32, f: f32, col: u32) {
        rectfill(x - 1, y - 1, w + 2, h + 2, 0x0000_00B0);
        rectfill(x, y, w, h, 0x2228_30FF);
        rectfill(x, y, (w as f32 * f.clamp(0.0, 1.0)) as i32, h, col);
    }

    fn shadow_text(s: &str, x: i32, y: i32, c: u32) {
        text(s, x + 1, y + 1, 0x0000_00C0);
        text(s, x, y, c);
    }

    fn centred(s: &str, cx: i32, y: i32, c: u32) {
        let w = text_width(s);
        Self::shadow_text(s, cx - w / 2, y, c);
    }

    fn slot_keys(&self) -> [&'static str; 4] {
        if self.mouse_active() {
            ["LMB", "RMB", "Q", "E"]
        } else {
            ["Z", "X", "C", "V"]
        }
    }

    fn draw_hud(&mut self) {
        let s = &self.sim;
        let p = &s.player;
        // Screen tints.
        if self.hurt_t > 0.0 {
            let a = self.hurt_t / 0.35 * 0.35;
            rectfill(0, 0, W, 10, fade(RED, a));
            rectfill(0, H - 10, W, 10, fade(RED, a));
            rectfill(0, 10, 10, H - 20, fade(RED, a));
            rectfill(W - 10, 10, 10, H - 20, fade(RED, a));
        }
        if s.still_t > 0.0 {
            // The room holds its breath: cold at the edges.
            let a = (s.still_t / 0.3).min(1.0);
            let col = ability_col(Ability::Still);
            rectfill(0, 0, W, H, fade(col, 0.1 * a));
            for k in 0..4 {
                rect(k, k, W - 2 * k, H - 2 * k, fade(col, 0.4 * a * (1.0 - k as f32 / 4.0)));
            }
        }
        if self.flash_t > 0.0 {
            rectfill(0, 0, W, H, fade(WHITE, self.flash_t));
        }
        if self.fade_in > 0.0 {
            rectfill(0, 0, W, H, fade(INK, self.fade_in / 0.4));
        }

        // Health, level.
        let low = p.hp < p.max_hp * 0.3 && (self.t * 6.0) as i32 % 2 == 0;
        Self::bar(6, 6, 96, 7, p.hp / p.max_hp, if low { WHITE } else { RED });
        font(FONT_MICRO, 1);
        text!(9, 7, WHITE, "{}/{}", p.hp.ceil() as i32, p.max_hp as i32);
        Self::bar(6, 16, 96, 2, p.xp / p.xp_need, XP_COL);
        Self::shadow_text(&format!("LV {}", p.level + 1), 106, 14, XP_COL);
        if p.ability_cd > 0.0 {
            Self::bar(6, 22, 24, 1, 1.0 - p.ability_cd / s.ability_cooldown(), ability_col(s.ability));
        }
        circfill(38, 23, 2, GOLD);
        pset(38, 22, WHITE);
        Self::shadow_text(&format!("{}", s.coins), 43, 21, GOLD);
        if s.boon(Boon::Phoenix) > s.phoenix_used {
            Self::shadow_text("PHOENIX", 106, 7, GOLD);
        }
        // Relics: a seal each, and then what you have sworn.
        let mut k = 0;
        let mut place = || {
            k += 1;
            (10 + (k - 1) % 9 * 11, 31 + (k - 1) / 9 * 11)
        };
        for r in RELICS {
            if s.has_relic(r) {
                let dim = r == Relic::Aegis && p.aegis_cd > 0.0;
                let (x, y) = place();
                icon_relic(r, x, y, 4, if dim { mix(RELIC_COL, INK, 0.6) } else { RELIC_COL });
            }
        }
        for o in OATHS {
            if s.sworn(o) {
                let (x, y) = place();
                icon_oath(o, x, y, 4);
            }
        }

        // Where we are.
        font(FONT_8X8, 1);
        let room = floor_label(s.depth);
        let w = text_width(&room);
        Self::shadow_text(&room, W - 6 - w, 5, CREAM);
        font(FONT_MICRO, 1);
        let name = place_name(s.depth);
        Self::shadow_text(name, W - 6 - text_width(name), 15, hex(PALS[act_of(s.depth)].accent));
        if s.tier > 0 {
            let tier = format!("TIER {}", s.tier);
            Self::shadow_text(&tier, W - 6 - text_width(&tier), 22, RED);
        }

        let below = self.draw_map(if s.tier > 0 { 32 } else { 25 });
        if !self.demo && s.choice.is_none() {
            font(FONT_MICRO, 1);
            let warp = (0..s.rooms.len()).any(|i| s.can_warp(i));
            let label = if warp { "M: MAP, WARP" } else { "M: MAP" };
            Self::shadow_text(label, W - 6 - text_width(label), below + 2, if warp { GOLD } else { 0x5A60_70FF });
        }

        // The boss, or the pair of them.
        let bosses: Vec<&Enemy> = s.enemies.iter().filter(|e| e.kind == Kind::Boss).collect();
        if let Some(b) = bosses.first() {
            let n = bosses.len() as i32;
            let w = (120 - (n - 1) * 4) / n;
            for (i, b) in bosses.iter().enumerate() {
                Self::bar(W / 2 - 60 + i as i32 * (w + 4), 12, w, 4, b.hp / b.max_hp, boss_col(b.variant));
            }
            font(FONT_MICRO, 1);
            Self::centred(b.boss_name(), W / 2, 4, boss_col(b.variant));
        }
        self.draw_trial();

        // Skill slots.
        let keys = self.slot_keys();
        let n = s.slots.len() as i32;
        let x0 = W / 2 - (n * 30 - 6) / 2;
        for (i, slot) in s.slots.iter().enumerate() {
            let (x, y) = (x0 + i as i32 * 30, H - 31);
            let c = skill_col(slot.skill);
            let sp = &s.specs[i];
            let f = (slot.cd / sp.cd).clamp(0.0, 1.0);
            rrectfill(x, y, 24, 24, 3, 0x0C0E_14E0);
            icon_skill(slot.skill, x + 12, y + 12, 1.0, if f > 0.0 { mix(c, INK, 0.5) } else { c });
            if f > 0.0 {
                rectfill(x + 1, y + 1, 22, (22.0 * f) as i32, 0x0000_0090);
            }
            rrect(x, y, 24, 24, 3, if f > 0.0 { mix(c, INK, 0.5) } else { c });
            font(FONT_MICRO, 1);
            Self::centred(keys[i], x + 12, y - 7, DIM);
            if slot.rank > 1 {
                Self::shadow_text(ROMAN[slot.rank as usize], x + 2, y + 2, GOLD);
            }
            // A gold bar for every word on it.
            for (k, _) in WORDS.iter().filter(|&&w| sp.words[w as usize] > 0).enumerate() {
                rectfill(x + 19, y + 3 + k as i32 * 3, 3, 2, GOLD);
            }
            // One pip for every rune on it.
            let mut k = 0;
            for r in RUNES {
                for _ in 0..slot.rune(r) {
                    if k < 22 {
                        rectfill(x + 1 + (k % 11) * 2, y + 26 + (k / 11) * 2, 2, 2, rune_col(r));
                    }
                    k += 1;
                }
            }
        }
        // Rune shards: the name rises off the slot that took it.
        font(FONT_MICRO, 1);
        for (k, &(slot, r, life)) in self.toasts.iter().enumerate() {
            let x = x0 + slot as i32 * 30 + 12;
            let stacked = self.toasts[..k].iter().filter(|t| t.0 == slot).count() as i32;
            let y = H - 46 - ((2.4 - life) * 6.0) as i32 - stacked * 7;
            Self::centred(&format!("+{}", r.name()), x, y, fade(rune_col(r), life.min(1.0)));
        }
        if self.demo {
            font(FONT_MICRO, 1);
            Self::centred("A BOT IS PLAYING - Z TO STOP", W / 2, H - 50, fade(GOLD, 0.6 + 0.4 * math::sin(self.t * 4.0)));
        }
        if self.auto {
            font(FONT_MICRO, 1);
            Self::shadow_text("AUTO", x0 + n * 30 + 2, H - 22, GOLD);
        }

        // Banners and pointers.
        font(FONT_8X8, 1);
        if self.banner.1 > 0.0 && !self.banner.0.is_empty() && s.choice.is_none() {
            let a = self.banner.1.min(0.5) * 2.0;
            let big = BOSSES.iter().any(|b| b.name == self.banner.0);
            if big {
                font(FONT_8X8, 2);
            }
            let w = text_width(&self.banner.0);
            text(&self.banner.0, W / 2 - w / 2 + 1, 41, fade(INK, a));
            text(&self.banner.0, W / 2 - w / 2, 40, fade(if big { RED } else { CREAM }, a));
            if !self.note.is_empty() {
                font(FONT_MICRO, 1);
                let w = text_width(self.note);
                rrectfill(W / 2 - w / 2 - 4, 50, w + 8, 10, 2, fade(0x0508_0CFF, 0.6 * a));
                text(self.note, W / 2 - w / 2, 52, fade(GOLD, a));
            }
            font(FONT_8X8, 1);
        }
        let goal = match s.phase {
            Phase::Cleared if s.room_kind == RoomKind::Rest => Some((centre(), "DRINK FROM THE SPRING")),
            Phase::Cleared if s.room_kind == RoomKind::Stranger => Some((centre(), "SPEAK TO THE STRANGER")),
            Phase::Cleared => Some((centre(), "TAKE THE CACHE")),
            Phase::Open => s.stairs().map(|g| {
                let msg = match s.depth {
                    LAST_FLOOR => "THE WAY OUT",
                    BOTTOM => "THERE IS NOTHING FURTHER DOWN",
                    _ => "THE STAIRS LEAD DOWN",
                };
                (g, msg)
            }),
            _ => None,
        };
        if let (Some((at, msg)), true) = (goal, s.choice.is_none() && self.banner.1 <= 0.0) {
            font(FONT_MICRO, 1);
            let a = 0.6 + 0.4 * math::sin(self.t * 5.0);
            Self::centred(msg, W / 2, 30, fade(GOLD, a));
            let sp = at - self.cam;
            if sp.x < 6.0 || sp.y < 6.0 || sp.x > (W - 6) as f32 || sp.y > (H - 40) as f32 {
                let d = (at - p.pos).norm();
                let c = p.pos - self.cam + d * 26.0;
                let (ax, ay) = px(c + d * 6.0);
                let (bx, by) = px(c + d.perp() * 4.0);
                let (cx, cy) = px(c - d.perp() * 4.0);
                trifill(ax, ay, bx, by, cx, cy, fade(GOLD, a));
            }
        }
        if s.depth == 1 && s.stats.rooms == 0 && s.stats.time < 12.0 && s.choice.is_none() && !self.demo {
            font(FONT_MICRO, 1);
            let a = ((12.0 - s.stats.time) / 1.5).min(1.0);
            let help = format!("WASD/ARROWS MOVE - SPACE {} - TAB BUILD - F AUTO-CAST", s.ability.name());
            Self::centred(&help, W / 2, H - 50, fade(CREAM, a));
            Self::centred("GO THROUGH A DOOR. SOMEWHERE ON EACH FLOOR ARE STAIRS DOWN.", W / 2, H - 58, fade(GOLD, a));
        }
        // What this run has just written into the codex.
        font(FONT_MICRO, 1);
        for (k, &(e, left)) in self.news.iter().rev().take(4).enumerate() {
            let line = format!("CODEX: {}", book::entry_name(e));
            Self::shadow_text(&line, 6, H - 9 - 7 * k as i32, fade(0x8C93_A4FF, left.min(1.0)));
        }
        // What the shelf in front of you holds.
        if !s.rooms[s.room].wares.is_empty() && s.choice.is_none() && self.banner.1 <= 0.0 {
            let near = s.rooms[s.room].wares.iter().filter(|w| !w.sold).min_by(|a, b| a.pos.dist(p.pos).total_cmp(&b.pos.dist(p.pos)));
            match near.filter(|w| w.pos.dist(p.pos) < 22.0) {
                Some(w) => {
                    let (kind, name, col, note) = match w.item {
                        Item::Heal => ("DRAUGHT".to_string(), "MENDING", HEAL_COL, "Two fifths of your health back."),
                        Item::Opt(o) => opt_info(s, o),
                    };
                    rrectfill(W / 2 - 110, 28, 220, 34, 3, 0x0508_0CD0);
                    font(FONT_8X8, 1);
                    Self::centred(name, W / 2, 31, col);
                    font(FONT_MICRO, 1);
                    let cost = if w.blood { format!("{} - {} OF YOUR GREATEST HEALTH", kind, w.price) } else { format!("{} - {} COINS", kind, w.price) };
                    Self::centred(&cost, W / 2, 41, if w.blood { room_col(RoomKind::Altar) } else { DIM });
                    let more = match w.item {
                        Item::Opt(o) => spells(s, o),
                        Item::Heal => None,
                    };
                    match more {
                        Some(m) => Self::centred(&format!("{note} {m}."), W / 2, 48, GOLD),
                        None => Self::centred(note, W / 2, 48, CREAM),
                    }
                    let (msg, mc) = if !s.for_sale(w) {
                        ("NO USE TO YOU NOW", DIM)
                    } else if !s.can_pay(w) {
                        (if w.blood { "YOU HAVE TOO LITTLE LEFT TO GIVE" } else { "NOT ENOUGH COINS" }, RED)
                    } else if w.pos.dist(p.pos) < 10.0 {
                        ("HOLD STILL...", GOLD)
                    } else {
                        ("STAND ON IT TO BUY", GOLD)
                    };
                    Self::centred(msg, W / 2, 55, mc);
                }
                None => {
                    font(FONT_MICRO, 1);
                    let msg = match s.room_kind {
                        RoomKind::Altar => "THE ALTAR TAKES HEALTH, FOR GOOD. STAND ON AN OFFER TO ACCEPT",
                        RoomKind::Forge => "THE FORGE WORKS ON WHAT YOU ALREADY HAVE. STAND ON AN OFFER TO BUY IT",
                        _ => "STAND ON A WARE TO BUY IT",
                    };
                    Self::centred(msg, W / 2, 30, fade(GOLD, 0.6 + 0.4 * math::sin(self.t * 5.0)));
                }
            }
        }
    }

    /// The floor so far: rooms you have seen, and the ones their doors show.
    fn draw_map(&self, top: i32) -> i32 {
        let s = &self.sim;
        let known = |i: usize| s.rooms[i].seen || s.rooms[i].doors.iter().flatten().any(|&j| s.rooms[j as usize].seen);
        let (mut x0, mut x1, mut y0, mut y1) = (i32::MAX, i32::MIN, i32::MAX, i32::MIN);
        for (i, r) in s.rooms.iter().enumerate() {
            if known(i) {
                x0 = x0.min(r.at.0 as i32);
                x1 = x1.max(r.at.0 as i32);
                y0 = y0.min(r.at.1 as i32);
                y1 = y1.max(r.at.1 as i32);
            }
        }
        if x0 > x1 {
            return top;
        }
        let (cw, ch, sx, sy) = (7, 5, 10, 8);
        let (w, h) = ((x1 - x0) * sx + cw, (y1 - y0) * sy + ch);
        let (ox, oy) = (W - 7 - w, top + 3);
        rrectfill(ox - 3, oy - 3, w + 6, h + 6, 2, 0x0000_0090);
        let at = |r: &Room| (ox + (r.at.0 as i32 - x0) * sx, oy + (r.at.1 as i32 - y0) * sy);
        for (i, r) in s.rooms.iter().enumerate() {
            if !known(i) {
                continue;
            }
            let (x, y) = at(r);
            for d in [1, 2] {
                if let Some(j) = r.doors[d] {
                    if known(j as usize) && (r.seen || s.rooms[j as usize].seen) {
                        let (nx, ny) = at(&s.rooms[j as usize]);
                        line(x + cw / 2, y + ch / 2, nx + cw / 2, ny + ch / 2, 0x5A60_70FF);
                    }
                }
            }
        }
        for (i, r) in s.rooms.iter().enumerate() {
            if !known(i) {
                continue;
            }
            let (x, y) = at(r);
            let c = room_col(r.kind);
            rectfill(x, y, cw, ch, 0x0B0D_12FF);
            if r.seen {
                rectfill(x, y, cw, ch, if spent(r) && !r.exit { mix(c, INK, 0.6) } else { c });
            } else {
                rect(x, y, cw, ch, c);
            }
            if r.exit {
                // The way down.
                let m = if r.seen { INK } else { c };
                line(x + 2, y + 1, x + 4, y + 1, m);
                pset(x + 3, y + 3, m);
                line(x + 2, y + 2, x + 4, y + 2, m);
            }
            if i == s.room {
                let blink = (self.t * 3.0) as i32 % 2 == 0;
                rect(x - 1, y - 1, cw + 2, ch + 2, if blink { WHITE } else { CREAM });
            }
        }
        oy + h + 3
    }

    /// The whole floor, named, with the rooms you can step to picked out.
    fn draw_big_map(&mut self) {
        let s = &self.sim;
        rectfill(0, 0, W, H, 0x0508_0CD8);
        font(FONT_8X8, 1);
        Self::centred(&format!("{} - FLOOR {}", place_name(s.depth), s.depth), W / 2, 10, GOLD);
        let cells = self.map_cells();
        let targets: Vec<usize> = (0..s.rooms.len()).filter(|&i| s.can_warp(i)).collect();
        let picked = targets.get(self.map_sel.min(targets.len().saturating_sub(1))).copied();
        let (cw, ch) = MAP_CELL;
        let find = |j: usize| cells.iter().find(|c| c.0 == j);
        for &(i, x, y) in &cells {
            for d in [1, 2] {
                if let Some(&(j, nx, ny)) = s.rooms[i].doors[d].and_then(|j| find(j as usize)) {
                    if s.rooms[i].seen || s.rooms[j].seen {
                        line(x + cw / 2, y + ch / 2, nx + cw / 2, ny + ch / 2, 0x5A60_70FF);
                    }
                }
            }
        }
        font(FONT_MICRO, 1);
        for &(i, x, y) in &cells {
            let r = &s.rooms[i];
            let c = room_col(r.kind);
            let c = if r.seen && spent(r) && !r.exit { mix(c, INK, 0.55) } else { c };
            rrectfill(x, y, cw, ch, 2, if r.seen { mix(c, INK, 0.75) } else { 0x0B0D_12FF });
            rrect(x, y, cw, ch, 2, if r.seen { c } else { mix(c, INK, 0.5) });
            let label = if r.exit && r.kind == RoomKind::Fight { "STAIRS" } else { r.kind.name() };
            Self::centred(label, x + cw / 2, y + if r.exit && r.kind != RoomKind::Fight { 3 } else { ch / 2 - 2 }, if r.seen { c } else { mix(c, INK, 0.4) });
            if r.exit && r.kind != RoomKind::Fight {
                Self::centred("STAIRS", x + cw / 2, y + 10, mix(c, INK, 0.3));
            }
            if i == s.room {
                rrect(x - 2, y - 2, cw + 4, ch + 4, 3, WHITE);
                Self::centred("YOU", x + cw / 2, y - 9, WHITE);
            }
            if targets.contains(&i) {
                let on = picked == Some(i);
                let a = if on { 0.7 + 0.3 * math::sin(self.t * 8.0) } else { 0.45 };
                rrect(x - 2, y - 2, cw + 4, ch + 4, 3, fade(GOLD, a));
                if on {
                    rrect(x - 3, y - 3, cw + 6, ch + 6, 4, fade(GOLD, a * 0.6));
                    trifill(x + cw / 2 - 4, y - 10, x + cw / 2 + 4, y - 10, x + cw / 2, y - 5, GOLD);
                }
            }
        }
        let hint = if s.phase == Phase::Fight {
            "NO WARPS IN A FIGHT        M: BACK"
        } else if s.phase == Phase::Cleared {
            "TAKE WHAT IS HERE FIRST        M: BACK"
        } else if targets.is_empty() {
            "FIND THE SHOP OR THE STAIRS AND YOU CAN STEP BACK TO THEM        M: BACK"
        } else {
            "LEFT/RIGHT AND Z, OR CLICK: STEP TO A SHOP OR THE STAIRS        M: BACK"
        };
        Self::centred(hint, W / 2, H - 12, DIM);
    }

    // -------------------------------------------------------------- choices

    fn draw_choice(&mut self) {
        let Some(ch) = &self.sim.choice else { return };
        let s = &self.sim;
        rectfill(0, 0, W, H, 0x0508_0CC8);
        font(FONT_8X8, 1);
        let title = match ch.kind {
            ChoiceKind::Start => "THE PACKRAT'S SECOND SKILL".to_string(),
            ChoiceKind::Relic => "THE HOARD - TAKE A RELIC".to_string(),
            ChoiceKind::Spring => "THE SPRING - CHOOSE A BOON".to_string(),
            ChoiceKind::Cache if ch.more > 0 => "THE CACHE - TAKE ONE, THEN ANOTHER".to_string(),
            ChoiceKind::Cache => "THE CACHE - TAKE ONE".to_string(),
            ChoiceKind::Level => "LEVEL UP - CHOOSE A BOON".to_string(),
            ChoiceKind::Stranger => "THE STRANGER - SWEAR AN OATH, OR WALK ON".to_string(),
        };
        Self::centred(&title, W / 2, 26, GOLD);
        let n = ch.opts.len();
        for (i, &opt) in ch.opts.iter().enumerate() {
            let (x, y, w, h) = card_rect(i, n);
            let on = i == self.sel;
            let y = if on { y - 3 } else { y };
            let (kind, name, col, note) = opt_info(s, opt);
            let have = match opt {
                Opt::Skill(_) => format!("SLOT {}", s.slots.len() + 1),
                Opt::Rune(..) if spells(s, opt).is_some() => spells(s, opt).unwrap_or_default(),
                Opt::Rune(slot, r) | Opt::Twin(slot, r) => {
                    let have = s.slots[slot].rune(r);
                    if have > 0 { format!("x{} > x{}", have, have + 1) } else { String::new() }
                }
                Opt::Rank(slot) => {
                    let rank = s.slots[slot].rank as usize;
                    format!("{} > {}", ROMAN[rank], ROMAN[rank + 1])
                }
                Opt::Boon(b) => {
                    let have = s.boon(b);
                    if have > 0 { format!("HAVE {}", have) } else { String::new() }
                }
                Opt::Relic(_) => "ONE OF A KIND".into(),
                Opt::Oath(_) => "FOR THE REST OF THE RUN".into(),
                Opt::Reforge(..) | Opt::Refuse => String::new(),
            };
            rrectfill(x, y, w, h, 4, if on { 0x1A20_2CFF } else { 0x10141CFF });
            rrect(x, y, w, h, 4, if on { col } else { mix(col, INK, 0.6) });
            if on {
                rrect(x - 1, y - 1, w + 2, h + 2, 5, fade(col, 0.5));
            }
            font(FONT_MICRO, 1);
            Self::centred(&kind, x + w / 2, y + 6, if on { CREAM } else { DIM });
            let (cx, cy) = (x + w / 2, y + 34);
            if on {
                Self::glow(cx, cy, 16, col, 0.18);
            }
            match opt {
                Opt::Skill(k) => icon_skill(k, cx, cy, 2.0, col),
                Opt::Rank(slot) => {
                    icon_skill(s.slots[slot].skill, cx, cy, 2.0, col);
                    trifill(cx + 12, cy - 12, cx + 17, cy - 6, cx + 7, cy - 6, GOLD);
                }
                Opt::Rune(slot, r) => {
                    icon_rune(r, cx, cy, 11);
                    icon_skill(s.slots[slot].skill, x + w - 14, y + 20, 1.0, skill_col(s.slots[slot].skill));
                }
                Opt::Boon(b) => {
                    circfill(cx, cy, 11, mix(col, INK, 0.7));
                    circ(cx, cy, 11, col);
                    font(FONT_8X8, 1);
                    text(&b.name()[..1], cx - 3, cy - 3, col);
                }
                Opt::Relic(r) => icon_relic(r, cx, cy, 12, col),
                Opt::Reforge(_, k) => icon_skill(k, cx, cy, 2.0, col),
                Opt::Twin(_, r) => icon_rune(r, cx, cy, 11),
                Opt::Oath(o) => icon_oath(o, cx, cy, 12),
                Opt::Refuse => {
                    circfill(cx, cy, 8, mix(GOLD, INK, 0.7));
                    circ(cx, cy, 8, GOLD);
                    font(FONT_MICRO, 1);
                    Self::centred("10", cx, cy - 2, GOLD);
                }
            }
            font(FONT_8X8, 1);
            Self::centred(name, x + w / 2, y + 56, col);
            font(FONT_MICRO, 1);
            Self::centred(&have, x + w / 2, y + 67, GOLD);
            let mut ly = y + 78;
            for l in wrap(note, w - 12) {
                Self::centred(&l, x + w / 2, ly, CREAM);
                ly += 7;
            }
            // What the word it makes will do, where all of it fits.
            if let Opt::Rune(slot, r) = opt {
                ly += 3;
                for word in finishes(&s.slots[slot], r) {
                    let lines = wrap(word.desc(), w - 10);
                    if ly + 7 * lines.len() as i32 > y + h - 9 {
                        break;
                    }
                    for l in lines {
                        Self::centred(&l, x + w / 2, ly, GOLD);
                        ly += 7;
                    }
                }
            }
            Self::centred(&format!("{}", i + 1), x + w / 2, y + h - 9, if on { col } else { DIM });
        }
        font(FONT_MICRO, 1);
        let a = if self.choice_t > 0.35 { 1.0 } else { 0.3 };
        Self::centred("LEFT/RIGHT AND Z, OR A NUMBER, OR CLICK        TAB: YOUR BUILD", W / 2, H - 12, fade(DIM, a));
        // Other cards, for coins.
        if let Some(cost) = s.reroll_cost().filter(|_| !self.demo) {
            let (x, y, w, h) = REROLL;
            let can = s.coins >= cost;
            let (mx, my) = mouse();
            let on = can && self.mouse_active() && mx >= x && mx < x + w && my >= y && my < y + h;
            rrectfill(x, y, w, h, 3, if on { 0x2A26_18FF } else { 0x1014_1CFF });
            rrect(x, y, w, h, 3, fade(if can { GOLD } else { 0x3A42_50FF }, a));
            let line = format!("R: OTHER CARDS, {} OF YOUR {} COINS", cost, s.coins);
            Self::centred(&line, W / 2, y + 4, fade(if can { GOLD } else { DIM }, a));
        }
    }

    fn draw_sheet(&mut self) {
        let s = &self.sim;
        rectfill(0, 0, W, H, 0x0508_0CD8);
        rrectfill(14, 12, W - 28, H - 24, 5, 0x10141CFF);
        rrect(14, 12, W - 28, H - 24, 5, DIM);
        font(FONT_8X8, 1);
        Self::shadow_text("YOUR BUILD", 24, 20, GOLD);
        font(FONT_MICRO, 1);
        let who = if s.tier > 0 { format!("{} T{}", s.class.name(), s.tier) } else { s.class.name().to_string() };
        let info =
            format!("{}  {}  FLOOR {}  LEVEL {}  COINS {}  KILLS {}  TAB: BACK", who, s.ability.name(), s.depth, s.player.level + 1, s.coins, s.stats.kills);
        Self::shadow_text(&info, W - 24 - text_width(&info), 22, DIM);
        let keys = self.slot_keys();
        for (i, slot) in s.slots.iter().enumerate() {
            let y = 36 + i as i32 * 41;
            let c = skill_col(slot.skill);
            let sp = &s.specs[i];
            rrectfill(22, y, 24, 24, 3, 0x0C0E_14FF);
            rrect(22, y, 24, 24, 3, c);
            icon_skill(slot.skill, 34, y + 12, 1.0, c);
            font(FONT_MICRO, 1);
            Self::centred(keys[i], 34, y + 27, DIM);
            font(FONT_8X8, 1);
            let x = Self::text_at(slot.skill.name(), 52, y, c);
            Self::text_at(ROMAN[slot.rank as usize], x + 6, y, GOLD);
            font(FONT_MICRO, 1);
            let line = format!("{:.0} DMG   {:.2}S", sp.dmg, sp.cd);
            Self::shadow_text(&line, 52, y + 11, CREAM);
            let mut wx = 52 + text_width(&line) + 10;
            for w in WORDS {
                let n = sp.words[w as usize];
                let label = if n > 1 { format!("{} x{}", w.name(), n) } else { w.name().to_string() };
                let wide = text_width(&label);
                if n > 0 && wx + wide <= 240 {
                    Self::shadow_text(&label, wx, y + 11, GOLD);
                    wx += wide + 6;
                }
            }
            // Its runes, wrapping onto a second row.
            let (mut rx, mut ry) = (52, y + 19);
            let mut any = false;
            for r in RUNES {
                let k = slot.rune(r);
                if k == 0 {
                    continue;
                }
                any = true;
                let label = if k > 1 { format!("{} x{}", r.name(), k) } else { r.name().to_string() };
                let w = text_width(&label);
                if rx + w > 238 {
                    rx = 52;
                    ry += 8;
                }
                rectfill(rx, ry + 1, 3, 3, rune_col(r));
                Self::shadow_text(&label, rx + 5, ry, rune_col(r));
                rx += w + 12;
            }
            if !any {
                Self::shadow_text("NO RUNES YET", 52, y + 19, 0x5A60_70FF);
            }
        }
        if s.slots.len() < MAX_SLOTS {
            font(FONT_MICRO, 1);
            let y = 36 + s.slots.len() as i32 * 41;
            Self::shadow_text(&format!("{} EMPTY: CACHES HOLD MORE SKILLS", MAX_SLOTS - s.slots.len()), 24, y + 8, 0x5A60_70FF);
        }
        // Down the right, in two columns: relics, oaths and boons.
        font(FONT_MICRO, 1);
        line(246, 36, 246, H - 22, 0x2A30_3CFF);
        let list = |y: i32, head: &str, col: u32, names: &[String]| {
            Self::shadow_text(head, 254, y, col);
            for (k, n) in names.iter().enumerate() {
                Self::shadow_text(n, 254 + (k % 2) as i32 * 56, y + 9 + (k / 2) as i32 * 8, CREAM);
            }
            y + 9 + names.len().div_ceil(2) as i32 * 8 + 4
        };
        let mut y = 36;
        let relics: Vec<String> = RELICS.iter().filter(|&&r| s.has_relic(r)).map(|r| r.name().into()).collect();
        if !relics.is_empty() {
            y = list(y, "RELICS", RELIC_COL, &relics);
        }
        let oaths: Vec<String> = OATHS.iter().filter(|&&o| s.sworn(o)).map(|o| o.name().into()).collect();
        if !oaths.is_empty() {
            y = list(y, "SWORN TO", room_col(RoomKind::Stranger), &oaths);
        }
        let boons: Vec<String> = BOONS
            .iter()
            .map(|&b| (b.name(), s.boon(b)))
            .filter(|&(_, k)| k > 0)
            .map(|(n, k)| if k > 1 { format!("{n} x{k}") } else { n.into() })
            .collect();
        y = list(y, "BOONS", XP_COL, &boons);
        if boons.is_empty() {
            Self::shadow_text("ONE EACH LEVEL", 254, y - 4, 0x5A60_70FF);
        }
    }

    fn text_at(s: &str, x: i32, y: i32, c: u32) -> i32 {
        Self::shadow_text(s, x, y, c);
        x + text_width(s)
    }

    fn draw_over(&mut self) {
        let s = &self.sim;
        let won = s.phase == Phase::Won;
        let a = (self.over_t / 0.5).min(1.0);
        rectfill(0, 0, W, H, fade(0x0508_0CE0, a));
        font(FONT_8X8, 2);
        let (title, col) = match (won, s.bottomed) {
            (true, true) => ("NOTHING LEFT TO GLEAN", GOLD),
            (true, false) => ("THE HOLLOW IS QUIET", GOLD),
            _ => ("YOU FELL", RED),
        };
        Self::centred(title, W / 2, 26, col);
        font(FONT_8X8, 1);
        let sub = match (won, s.bottomed) {
            (true, true) => "TWELVE FLOORS, AND THE GLEANER AT THE BOTTOM".to_string(),
            (true, false) => "NINE FLOORS, GLEANED CLEAN".to_string(),
            _ => format!("ON FLOOR {}, IN {}", s.depth, place_name(s.depth)),
        };
        Self::centred(&sub, W / 2, 48, CREAM);
        font(FONT_MICRO, 1);
        let mut who = format!("AS THE {}, WITH {}", s.class.name(), s.ability.name());
        if s.tier > 0 {
            who += &format!(", TIER {}", s.tier);
        }
        if s.tune != Tune::default() {
            who += if s.tune.easier() { ", TUNED EASIER" } else { ", TUNED" };
        }
        Self::centred(&who, W / 2, 59, hex(PALS[2].accent));
        let t = s.stats.time as u32;
        let runes: u32 = s.slots.iter().map(|x| x.rune_total()).sum();
        let boons: u32 = s.boons.iter().map(|&b| b as u32).sum();
        let stats = format!(
            "TIME {}:{:02}    ROOMS {}    KILLS {}    LEVEL {}    RUNES {}    BOONS {}    RELICS {}",
            t / 60,
            t % 60,
            s.stats.rooms,
            s.stats.kills,
            s.player.level + 1,
            runes,
            boons,
            s.relics.iter().filter(|&&r| r).count()
        );
        Self::centred(&stats, W / 2, 68, DIM);
        // The build that got this far.
        let n = s.slots.len() as i32;
        for (i, slot) in s.slots.iter().enumerate() {
            let x = W / 2 - n * 42 + i as i32 * 84 + 6;
            let c = skill_col(slot.skill);
            rrectfill(x, 84, 72, 62, 3, 0x10141CFF);
            rrect(x, 84, 72, 62, 3, mix(c, INK, 0.4));
            icon_skill(slot.skill, x + 13, 97, 1.0, c);
            font(FONT_MICRO, 1);
            Self::shadow_text(slot.skill.name(), x + 26, 91, c);
            Self::shadow_text(ROMAN[slot.rank as usize], x + 26, 99, GOLD);
            let mut k = 0;
            for r in RUNES {
                let cnt = slot.rune(r);
                if cnt > 0 && k < 10 {
                    let label = if cnt > 1 { format!("{} x{}", r.name(), cnt) } else { r.name().to_string() };
                    let short = if cnt > 1 { format!("{} x{}", &r.name()[..r.name().len().min(5)], cnt) } else { label };
                    Self::shadow_text(&short, x + 3 + (k % 2) * 35, 110 + (k / 2) * 7, rune_col(r));
                    k += 1;
                }
            }
        }
        font(FONT_MICRO, 1);
        Self::centred(&self.record_line(false), W / 2, 156, if self.new_best { GOLD } else { DIM });
        if self.unlocked {
            Self::centred(&format!("TIER {} IS OPEN: CHOOSE IT ON THE MAIN MENU", self.record.tier_max), W / 2, 164, RED);
        } else if self.new_best {
            Self::centred("A NEW DEPTH", W / 2, 164, GOLD);
        }
        if self.demo {
            return;
        }
        if self.over_t > 0.6 && (self.t * 2.0) as i32 % 2 == 0 {
            font(FONT_8X8, 1);
            Self::centred("Z: MAIN MENU", W / 2, 180, CREAM);
        }
        if won {
            font(FONT_MICRO, 1);
            let on = if s.bottomed { "X: KEEP THIS BUILD AND GO DEEPER, WITH NO END" } else { "X: KEEP THIS BUILD AND GO ON DOWN. THERE IS SOMETHING UNDER THE HOLLOW" };
            Self::centred(on, W / 2, 196, hex(PALS[3].accent));
        }
    }

    /// The record in a line, with the runs counted if there is room for them.
    fn record_line(&self, runs: bool) -> String {
        let r = &self.record;
        let mut out = format!("DEEPEST FLOOR {}    WINS {}", r.deepest, r.wins);
        if r.bottoms > 0 {
            out += &format!("    GLEANERS BEATEN {}", r.bottoms);
        }
        if runs {
            out += &format!("    RUNS {}", r.runs);
        }
        out
    }

    fn draw_backdrop(&self) {
        gradient(0, 0, W, H, 0x0B0D_12FF, 0x1A1830FF, true);
        blend(Blend::Add);
        for p in &self.parts {
            let f = (p.life / p.max).min(1.0);
            let (x, y) = px(p.pos);
            rectfill(x, y, p.size, p.size, fade(p.col, f * 0.8));
        }
        blend(Blend::Alpha);
    }

    /// Row `i` of a menu laid out by `m`: a label, and for a setting its
    /// value, with arrows each way it can still go when the row is picked.
    #[allow(clippy::too_many_arguments)]
    fn menu_row(&self, m: (i32, i32, i32, i32), i: usize, on: bool, label: &str, value: Option<(&str, u32)>, back: bool, fore: bool) {
        let (x, y0, w, h) = m;
        let y = y0 + i as i32 * h;
        let dy = (h - 9) / 2;
        if on {
            rrectfill(x, y, w, h - 2, 2, 0x1A20_2CFF);
            rrect(x, y, w, h - 2, 2, mix(GOLD, INK, 0.5));
        }
        match value {
            Some((v, col)) => {
                font(FONT_MICRO, 1);
                Self::shadow_text(label, x + 6, y + dy + 1, if on { CREAM } else { DIM });
                font(FONT_8X8, 1);
                let cx = x + VALUE_AT;
                Self::centred(v, cx, y + dy, if on { col } else { mix(col, INK, 0.35) });
                if on {
                    let half = text_width(v) / 2;
                    let nudge = (math::sin(self.t * 6.0) * 1.5) as i32;
                    let ay = y + dy + 3;
                    if back {
                        let ax = cx - half - 7 - nudge;
                        trifill(ax - 5, ay, ax, ay - 4, ax, ay + 4, GOLD);
                    }
                    if fore {
                        let ax = cx + half + 6 + nudge;
                        trifill(ax + 5, ay, ax, ay - 4, ax, ay + 4, GOLD);
                    }
                }
            }
            None => {
                font(FONT_8X8, 1);
                Self::centred(label, x + w / 2, y + dy, if on { GOLD } else { CREAM });
            }
        }
    }

    fn draw_title(&mut self) {
        self.draw_backdrop();
        font(FONT_8X8, 4);
        let w = text_width("GLEAN");
        let x = W / 2 - w / 2;
        let wave = (math::sin(self.t * 1.5) * 2.0) as i32;
        text("GLEAN", x + 2, 9 + wave, 0x2A18_50FF);
        text("GLEAN", x + 1, 8 + wave, 0x4AD6_C8FF);
        text("GLEAN", x, 7 + wave, CREAM);
        font(FONT_8X8, 1);
        Self::centred("GATHER. STACK. DESCEND.", W / 2, 44, GOLD);

        // The menu down the left.
        let setup = self.setup();
        let tune = setup.tune;
        for (i, &r) in ROWS.iter().enumerate() {
            let on = i == self.row;
            match r {
                Row::Class => self.menu_row(MENU, i, on, "CLASS", Some((setup.class.name(), CREAM)), true, true),
                Row::Weapon => self.menu_row(MENU, i, on, "WEAPON", Some((setup.weapon.name(), skill_col(setup.weapon))), true, true),
                Row::Ability => self.menu_row(MENU, i, on, "ABILITY", Some((setup.ability.name(), ability_col(setup.ability))), true, true),
                Row::Tier => {
                    let v = format!("{}", self.tier);
                    let col = if self.record.tier_max == 0 {
                        DIM
                    } else if self.tier > 0 {
                        RED
                    } else {
                        CREAM
                    };
                    self.menu_row(MENU, i, on, "TIER", Some((&v, col)), self.tier > 0, self.tier < self.record.tier_max);
                }
                Row::Tune => {
                    let (v, col) = if tune == Tune::default() {
                        ("AS MADE", CREAM)
                    } else if tune.easier() {
                        ("EASIER", HEAL_COL)
                    } else {
                        ("HARDER", RED)
                    };
                    self.menu_row(MENU, i, on, "TUNING", Some((v, col)), false, false);
                }
                Row::Begin => self.menu_row(MENU, i, on, "BEGIN THE RUN", None, false, false),
                Row::Codex => self.menu_row(MENU, i, on, "THE CODEX", None, false, false),
                Row::Watch => self.menu_row(MENU, i, on, "WATCH A BOT", None, false, false),
            }
        }
        // Down the right, what the picked row means.
        self.draw_panel(&setup);

        font(FONT_MICRO, 1);
        let music = if self.music.off { "OFF" } else { "ON" };
        let keys = format!("WASD OR ARROWS: MOVE   SPACE: ABILITY   TAB: BUILD   M: MAP   F: AUTO-CAST   N: MUSIC {music}");
        Self::centred(&keys, W / 2, 167, DIM);
        Self::centred("SKILLS: LEFT / RIGHT MOUSE, Q, E  -  OR Z X C V AND IT AIMS FOR YOU", W / 2, 175, DIM);
        if tune.easier() {
            Self::centred("TUNED EASIER: THIS RUN SETS NO RECORDS AND OPENS NO TIERS", W / 2, 186, HEAL_COL);
        } else if self.record.runs > 0 {
            Self::centred(&self.record_line(true), W / 2, 186, hex(PALS[2].accent));
        }
        if (self.t * 2.0) as i32 % 2 == 0 {
            font(FONT_8X8, 1);
            let go = match ROWS[self.row] {
                Row::Tune | Row::Codex => "Z: OPEN",
                Row::Watch => "Z: WATCH",
                _ => "Z: BEGIN",
            };
            Self::centred(&format!("UP/DOWN: PICK   LEFT/RIGHT: CHANGE   {go}"), W / 2, 199, CREAM);
        }
    }

    /// The main menu's right side: what the picked row is set to, in words.
    fn draw_panel(&self, setup: &Setup) {
        let (x, y, w) = (MENU.0 + MENU.2 + 10, MENU.1, W - (MENU.0 + MENU.2 + 10) - 18);
        let h = ROWS.len() as i32 * MENU.3 - 2;
        rrectfill(x, y, w, h, 4, 0x1014_1CE0);
        rrect(x, y, w, h, 4, 0x2A30_3CFF);
        let (cx, iy) = (x + w / 2, y + 20);
        let accent = hex(PALS[2].accent);
        let badge = |s: &str, c: u32| {
            circfill(cx, iy, 12, mix(c, INK, 0.7));
            circ(cx, iy, 12, c);
            font(FONT_8X8, 1);
            Self::centred(s, cx, iy - 3, c);
        };
        let (name, col, body, foot): (String, u32, String, String) = match ROWS[self.row] {
            Row::Class => {
                let c = setup.class;
                badge(&c.name()[..1], accent);
                (c.name().into(), accent, c.desc().into(), "WHO GOES DOWN".into())
            }
            Row::Weapon => {
                let k = setup.weapon;
                let c = skill_col(k);
                Self::glow(cx, iy, 14, c, 0.15);
                icon_skill(k, cx, iy, 1.6, c);
                let mut body = k.desc().to_string();
                if setup.class == Class::Packrat {
                    body += " The packrat picks a second from two of the others: BOLT, LANCE, CHAIN, MINE.";
                }
                (k.name().into(), c, body, format!("{:.0} DAMAGE  EVERY {:.2}S", k.damage(), k.cooldown()))
            }
            Row::Ability => {
                let a = setup.ability;
                let c = ability_col(a);
                Self::glow(cx, iy, 14, c, 0.15);
                icon_ability(a, cx, iy, 1.4, c);
                (a.name().into(), c, a.desc().into(), format!("SPACE OR SHIFT, EVERY {:.1}S", a.cooldown()))
            }
            Row::Tier => {
                let t = self.tier;
                let c = if t > 0 { RED } else { CREAM };
                badge(&format!("{t}"), c);
                let body = if t == 0 {
                    "Foes as they come.".to_string()
                } else {
                    format!("Foes have {}% more health and do {}% more damage, and elites are more common.", t * 20, t * 12)
                };
                let foot = if self.record.tier_max == 0 {
                    "WIN A RUN TO OPEN TIER 1".to_string()
                } else if self.record.tier_max < TOP_TIER {
                    format!("{} OF {} OPEN, BY WINNING", self.record.tier_max, TOP_TIER)
                } else {
                    "EVERY TIER IS OPEN".to_string()
                };
                (format!("TIER {t}"), c, body, foot)
            }
            Row::Tune => {
                badge("~", GOLD);
                font(FONT_8X8, 1);
                Self::centred("TUNING", cx, iy + 20, GOLD);
                font(FONT_MICRO, 1);
                let mut ly = iy + 32;
                let mut any = false;
                for k in KNOBS {
                    let v = setup.tune.get(k);
                    if v != 1.0 {
                        any = true;
                        Self::shadow_text(k.name(), x + 8, ly, CREAM);
                        let label = knob_label(k, v);
                        Self::shadow_text(&label, x + w - 8 - text_width(&label), ly, if (v < 1.0) == k.harder_up() { HEAL_COL } else { RED });
                        ly += 7;
                    }
                }
                if !any {
                    Self::centred("Every knob is as made.", cx, ly, CREAM);
                }
                Self::centred("FOE DAMAGE, HEALTH, COUNT, SPEED...", cx, y + h - 10, DIM);
                return;
            }
            Row::Begin => {
                badge(">", GOLD);
                let mut body = format!("The {} goes down with {} and {}", setup.class.name(), setup.weapon.name(), setup.ability.name());
                body += &if setup.tier > 0 { format!(", at tier {}.", setup.tier) } else { ".".to_string() };
                if setup.tune != Tune::default() {
                    body += " Tuned.";
                }
                ("BEGIN".into(), GOLD, body, "NINE FLOORS TO THE WAY OUT".into())
            }
            Row::Codex => {
                badge("?", XP_COL);
                font(FONT_8X8, 1);
                let (got, all) = self.codex.total();
                Self::centred(&format!("{got} OF {all}"), cx, iy + 20, XP_COL);
                font(FONT_MICRO, 1);
                for (i, p) in PAGES.iter().enumerate() {
                    let (lx, ly) = (x + 7 + (i % 2) as i32 * 65, iy + 34 + (i / 2) as i32 * 9);
                    let (found, of) = (self.codex.found(*p), p.entries().len());
                    Self::shadow_text(p.name(), lx, ly, CREAM);
                    let n = format!("{found}/{of}");
                    Self::shadow_text(&n, lx + 54 - text_width(&n), ly, if found == of { GOLD } else { DIM });
                }
                Self::centred("WHAT YOU HAVE FOUND SO FAR", cx, y + h - 10, DIM);
                return;
            }
            Row::Watch => {
                badge("B", DIM);
                let body = "A bot plays the run as it is set up here. Z or a click stops it.".to_string();
                ("WATCH A BOT".into(), CREAM, body, "OR PRESS B ANY TIME".into())
            }
        };
        font(FONT_8X8, 1);
        Self::centred(&name, cx, iy + 20, col);
        font(FONT_MICRO, 1);
        let mut ly = iy + 32;
        for l in wrap(&body.to_uppercase(), w - 12) {
            Self::centred(&l, cx, ly, CREAM);
            ly += 7;
        }
        Self::centred(&foot, cx, y + h - 10, DIM);
    }

    fn draw_tune(&mut self) {
        self.draw_backdrop();
        font(FONT_8X8, 2);
        Self::centred("TUNING", W / 2, 10, CREAM);
        font(FONT_MICRO, 1);
        Self::centred("HOW HARD A RUN IS, KNOB BY KNOB. A TIER ADDS ITS OWN ON TOP.", W / 2, 32, DIM);
        let (x, y0, w, h) = TUNE_MENU;
        for (i, &k) in KNOBS.iter().enumerate() {
            let at = self.knobs[i] as usize;
            let n = k.steps().len();
            let v = k.steps()[at];
            let col = if at == as_made(k) {
                CREAM
            } else if (v < 1.0) == k.harder_up() {
                HEAL_COL
            } else {
                RED
            };
            self.menu_row(TUNE_MENU, i, i == self.knob_row, k.name(), Some((&knob_label(k, v), col)), at > 0, at + 1 < n);
            // A pip for each setting: this one lit, the one as made marked.
            for j in 0..n {
                let (px, py) = (x + w - 8 - (n - j) as i32 * 5, y0 + i as i32 * h + 5);
                let c = if j == at {
                    col
                } else if j == as_made(k) {
                    DIM
                } else {
                    0x2A30_3CFF
                };
                rectfill(px, py, 3, 3, c);
            }
        }
        self.menu_row(TUNE_MENU, NKNOBS, self.knob_row == NKNOBS, "RESET ALL", None, false, false);
        self.menu_row(TUNE_MENU, NKNOBS + 1, self.knob_row == NKNOBS + 1, "BACK", None, false, false);
        font(FONT_MICRO, 1);
        let below = y0 + (NKNOBS as i32 + 2) * h + 3;
        if let Some(k) = KNOBS.get(self.knob_row) {
            Self::centred(&k.desc().to_uppercase(), W / 2, below, CREAM);
        }
        if self.setup().tune.easier() {
            Self::centred("EASIER THAN AS MADE: THESE RUNS SET NO RECORDS AND OPEN NO TIERS", W / 2, below + 10, HEAL_COL);
        } else {
            Self::centred("AS HARD AS MADE, OR HARDER: RECORDS AND TIERS COUNT", W / 2, below + 10, DIM);
        }
        if (self.t * 2.0) as i32 % 2 == 0 {
            font(FONT_8X8, 1);
            Self::centred("UP/DOWN: PICK   LEFT/RIGHT: CHANGE   X: BACK", W / 2, 201, CREAM);
        }
    }
}

/// The button that deals other cards.
const REROLL: (i32, i32, i32, i32) = (W / 2 - 84, 174, 168, 13);

fn card_rect(i: usize, n: usize) -> (i32, i32, i32, i32) {
    let (w, h, gap) = if n > 3 { (88, 127, 5) } else { (112, 127, 8) };
    let total = n as i32 * w + (n as i32 - 1) * gap;
    (W / 2 - total / 2 + i as i32 * (w + gap), 42, w, h)
}

/// Break text into lines no wider than `max` pixels in the current font.
fn wrap(s: &str, max: i32) -> Vec<String> {
    let mut out = Vec::new();
    let mut line = String::new();
    for word in s.split(' ') {
        let trial = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if text_width(&trial) > max && !line.is_empty() {
            out.push(core::mem::take(&mut line));
            line = word.to_string();
        } else {
            line = trial;
        }
    }
    if !line.is_empty() {
        out.push(line);
    }
    out
}

/// A skill's sign, centred on `cx, cy`; `k` 1 fits a 16-pixel box.
fn icon_skill(s: Skill, cx: i32, cy: i32, k: f32, c: u32) {
    let p = |x: f32, y: f32| (cx + (x * k).round() as i32, cy + (y * k).round() as i32);
    let ln = |a: (f32, f32), b: (f32, f32)| {
        let ((x0, y0), (x1, y1)) = (p(a.0, a.1), p(b.0, b.1));
        line(x0, y0, x1, y1, c);
        if k > 1.5 {
            line(x0 + 1, y0, x1 + 1, y1, c);
        }
    };
    let r = |v: f32| (v * k).round() as i32;
    match s {
        Skill::Bolt => {
            ln((-5.0, 5.0), (2.0, -2.0));
            circfill(p(3.0, -3.0).0, p(3.0, -3.0).1, r(2.0), c);
        }
        Skill::Lance => {
            ln((-6.0, 6.0), (6.0, -6.0));
            ln((-6.0, 5.0), (5.0, -6.0));
            ln((-5.0, 1.0), (-1.0, 5.0));
        }
        Skill::Chain => {
            ln((-6.0, 3.0), (-2.0, -4.0));
            ln((-2.0, -4.0), (1.0, 3.0));
            ln((1.0, 3.0), (5.0, -4.0));
            circfill(p(5.0, -4.0).0, p(5.0, -4.0).1, r(1.0), c);
        }
        Skill::Mine => {
            circ(cx, cy, r(4.0), c);
            circfill(cx, cy, r(1.5), c);
            for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
                ln((dx * 4.0, dy * 4.0), (dx * 6.5, dy * 6.5));
            }
        }
        Skill::Nova => {
            circ(cx, cy, r(6.0), c);
            circ(cx, cy, r(3.0), c);
            pset(cx, cy, c);
        }
        Skill::Orbit => {
            circfill(cx, cy, r(1.5), c);
            for i in 0..3 {
                let d = V2::from_angle(-FRAC_PI_2 + i as f32 * (TAU / 3.0)) * 5.0;
                circfill(p(d.x, d.y).0, p(d.x, d.y).1, r(1.6), c);
            }
        }
        Skill::Meteor => {
            circfill(p(2.0, 2.0).0, p(2.0, 2.0).1, r(3.0), c);
            ln((-6.0, -4.0), (-1.0, 1.0));
            ln((-4.0, -6.0), (1.0, -1.0));
            ln((-6.0, -6.0), (0.0, 0.0));
        }
        Skill::Rush => {
            for o in [-4.0, 1.0] {
                ln((o, -5.0), (o + 4.0, 0.0));
                ln((o + 4.0, 0.0), (o, 5.0));
            }
        }
        Skill::Glaive => {
            // A crescent: a disc with a bite out of it.
            circfill(cx, cy, r(6.0), c);
            circfill(p(2.5, -2.5).0, p(2.5, -2.5).1, r(5.0), 0x0C0E_14FF);
            ln((-6.0, 6.0), (-3.0, 3.0));
        }
        Skill::Totem => {
            ln((-1.0, 6.0), (-1.0, -1.0));
            ln((1.0, 6.0), (1.0, -1.0));
            ln((-4.0, 6.0), (4.0, 6.0));
            let (x, y) = p(0.0, -3.0);
            polyfill(&[[x, y - r(3.5)], [x + r(3.5), y], [x, y + r(3.5)], [x - r(3.5), y]], c);
        }
        Skill::Vortex => {
            // A spiral, drawn as dots winding in.
            for i in 0..14 {
                let a = i as f32 * 0.75;
                let d = V2::from_angle(a) * (6.5 - i as f32 * 0.42);
                let (x, y) = p(d.x, d.y);
                rectfill(x, y, r(1.0).max(1), r(1.0).max(1), c);
            }
        }
        Skill::Scatter => {
            for (a, l) in [(-0.6f32, 6.0f32), (-0.3, 7.0), (0.0, 6.0), (0.3, 7.0), (0.6, 6.0)] {
                let d = V2::from_angle(a - FRAC_PI_2 * 0.5);
                ln((d.x * 2.0 - 4.0, d.y * 2.0 + 4.0), (d.x * l - 4.0, d.y * l + 4.0));
                let (x, y) = p(d.x * (l + 2.5) - 4.0, d.y * (l + 2.5) + 4.0);
                rectfill(x, y, r(1.0).max(1), r(1.0).max(1), c);
            }
        }
        Skill::Spire => {
            for (x, h) in [(-5.0, 5.0), (0.0, 12.0), (5.0, 8.0)] {
                let ((ax, ay), (bx, by), (tx, ty)) = (p(x - 2.0, 6.0), p(x + 2.0, 6.0), p(x, 6.0 - h));
                trifill(ax, ay, bx, by, tx, ty, c);
            }
        }
        Skill::Hound => {
            // A head from the front: ears up, down to a narrow muzzle.
            let q = [(-6.0, -7.0), (-2.0, -3.0), (2.0, -3.0), (6.0, -7.0), (5.0, 1.0), (1.5, 6.0), (-1.5, 6.0), (-5.0, 1.0)];
            polyfill(&q.map(|(x, y)| [p(x, y).0, p(x, y).1]), c);
            for x in [-3.0, 2.0] {
                let (ex, ey) = p(x, -1.0);
                rectfill(ex, ey, r(1.4).max(2), r(1.0).max(1), INK);
            }
            let (nx, ny) = p(-0.5, 4.5);
            rectfill(nx, ny, r(1.2).max(1), r(1.0).max(1), INK);
        }
    }
}

/// A round badge with an initial: a mark, or anything without a sign.
fn icon_badge(name: &str, cx: i32, cy: i32, size: i32, c: u32) {
    circfill(cx, cy, size, mix(c, INK, 0.72));
    circ(cx, cy, size, c);
    font(FONT_8X8, 1);
    text(&name[..1], cx - 3, cy - 3, c);
}

/// An oath: a ring with a knot at each quarter.
fn icon_oath(o: Oath, cx: i32, cy: i32, size: i32) {
    let c = room_col(RoomKind::Stranger);
    circfill(cx, cy, size, mix(c, INK, 0.72));
    circ(cx, cy, size, c);
    if size >= 7 {
        for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            rectfill(cx + dx * size - 1, cy + dy * size - 1, 3, 3, c);
        }
        font(FONT_8X8, 1);
        text(&o.name()[..1], cx - 3, cy - 3, c);
    } else {
        rectfill(cx - 1, cy - 1, 2, 2, c);
    }
}

/// A word: its two runes, run together.
fn icon_word(w: Word, cx: i32, cy: i32, size: i32) {
    let (a, b) = w.runes();
    let off = size * 5 / 9;
    for (r, dx) in [(a, -off), (b, off)] {
        let (c, x) = (rune_col(r), cx + dx);
        let d = [[x, cy - size], [x + size, cy], [x, cy + size], [x - size, cy]];
        polyfill(&d, fade(mix(c, INK, 0.5), 0.75));
        poly(&d, c);
    }
    font(FONT_8X8, 1);
    text(&w.name()[..1], cx - 3, cy - 3, WHITE);
}

/// A relic: a six-sided seal with its initial.
fn icon_relic(r: Relic, cx: i32, cy: i32, size: i32, c: u32) {
    let h: [[i32; 2]; 6] = core::array::from_fn(|i| {
        let d = V2::from_angle(i as f32 * (TAU / 6.0) + FRAC_PI_2) * size as f32;
        [cx + d.x.round() as i32, cy + d.y.round() as i32]
    });
    polyfill(&h, mix(c, INK, 0.72));
    poly(&h, c);
    if size >= 8 {
        let k: [[i32; 2]; 6] = core::array::from_fn(|i| [cx + (h[i][0] - cx) * 2 / 3, cy + (h[i][1] - cy) * 2 / 3]);
        poly(&k, mix(c, INK, 0.4));
        font(FONT_8X8, 1);
        text(&r.name()[..1], cx - 3, cy - 3, c);
    } else {
        pset(cx, cy, c);
    }
}

/// An ability's sign, centred on `cx, cy`; `k` 1 fits a 16-pixel box.
fn icon_ability(a: Ability, cx: i32, cy: i32, k: f32, c: u32) {
    let s = |v: f32| (v * k).round() as i32;
    match a {
        Ability::Roll => {
            circ(cx, cy, s(6.0), c);
            circ(cx, cy, s(6.0) - 1, fade(c, 0.4));
            trifill(cx + s(1.0), cy - s(9.0), cx + s(7.0), cy - s(6.0), cx + s(1.0), cy - s(3.0), c);
            circfill(cx, cy, s(2.0), c);
        }
        Ability::Blink => {
            circ(cx - s(5.0), cy + s(3.0), s(3.0), fade(c, 0.5));
            for i in 0..3 {
                let f = (i as f32 + 1.0) / 4.0;
                rectfill(cx - s(5.0) + s(10.0 * f), cy + s(3.0) - s(6.0 * f), 1, 1, fade(c, 0.4 + 0.2 * i as f32));
            }
            circfill(cx + s(5.0), cy - s(3.0), s(3.0), c);
        }
        Ability::Ward => {
            let pts = [[cx - s(6.0), cy - s(7.0)], [cx + s(6.0), cy - s(7.0)], [cx + s(6.0), cy], [cx, cy + s(7.0)], [cx - s(6.0), cy]];
            polyfill(&pts, mix(c, INK, 0.6));
            poly(&pts, c);
            line(cx, cy - s(5.0), cx, cy + s(4.0), c);
        }
        Ability::Shove => {
            circfill(cx, cy, s(2.0), c);
            circ(cx, cy, s(5.0), c);
            circ(cx, cy, s(8.0), fade(c, 0.5));
        }
        Ability::Sprint => {
            for (dx, a) in [(-6.0, 0.5), (0.0, 1.0)] {
                let (x0, x1) = (cx + s(dx), cx + s(dx + 5.0));
                for t in 0..2 {
                    line(x0 + t, cy - s(6.0), x1 + t, cy, fade(c, a));
                    line(x1 + t, cy, x0 + t, cy + s(6.0), fade(c, a));
                }
            }
        }
        Ability::Still => {
            let (w, h) = (s(5.0), s(7.0));
            trifill(cx - w, cy - h, cx + w, cy - h, cx, cy, mix(c, INK, 0.5));
            trifill(cx - w, cy + h, cx + w, cy + h, cx, cy, c);
            tri(cx - w, cy - h, cx + w, cy - h, cx, cy, c);
            line(cx - w - 1, cy - h - 1, cx + w + 1, cy - h - 1, c);
            line(cx - w - 1, cy + h + 1, cx + w + 1, cy + h + 1, c);
        }
    }
}

/// A rune: a lozenge in its colour, with its initial.
fn icon_rune(r: Rune, cx: i32, cy: i32, size: i32) {
    let c = rune_col(r);
    let d = [[cx, cy - size], [cx + size, cy], [cx, cy + size], [cx - size, cy]];
    polyfill(&d, mix(c, INK, 0.72));
    poly(&d, c);
    font(FONT_8X8, 1);
    text(&r.name()[..1], cx - 3, cy - 3, c);
}
