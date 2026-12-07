//! Looping ability demos shown on the character select screen.

use crate::sim::{Level, Script};

#[rustfmt::skip]
static STAGE: [&str; 8] = [
    "BBBBBBBBBBBBBBBBBBBBBB",
    "",
    "",
    " S                 BBB",
    "####               BBB",
    "####               BBB",
    "####               BBB",
    "######################",
];

pub fn stage() -> Level {
    Level::parse("DEMO", &STAGE)
}

/// One script per character, in `CHARS` order.
pub static SCRIPTS: [&[(u32, &str)]; 6] = [
    // HOP: hop off the ledge, double jump, land.
    &[(30, ""), (10, "R"), (14, "RA"), (4, "R"), (30, "RA"), (40, "R"), (40, "")],
    // WISP: leap from the ledge and glide across.
    &[(30, ""), (14, "R"), (110, "RA"), (40, "")],
    // CLINK: run to the wall, climb it, step onto the top.
    &[(30, ""), (100, "R"), (6, "RA"), (60, "RU"), (20, "R"), (50, "")],
    // ZIP: jump off the ledge, dash right, then dash up.
    &[(30, ""), (8, "R"), (8, "RA"), (2, "RB"), (30, "R"), (6, "A"), (2, "UB"), (50, "")],
    // TUMBLE: drop to the floor, flip to the ceiling, walk, flip back.
    &[(30, ""), (50, "R"), (2, "B"), (40, "R"), (2, "B"), (60, "")],
    // HOOK: grapple the ceiling and swing.
    &[(30, ""), (16, "R"), (60, "RB"), (30, "LB"), (30, "RB"), (50, "")],
];

pub fn script(ch: usize) -> Script {
    Script::new(SCRIPTS[ch])
}
