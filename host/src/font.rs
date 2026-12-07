//! Built-in bitmap fonts.
//!
//! * Font 0 — 8x8 (public-domain `font8x8` glyphs), advance 8, line height 9.
//! * Font 1 — 3x5 "micro" font, advance 4, line height 6. Lowercase renders as uppercase.

pub struct FontMetrics {
    pub advance: i32,
    pub line_height: i32,
}

#[allow(dead_code)]
pub const FONT_8X8: u8 = 0;
pub const FONT_MICRO: u8 = 1;

pub fn metrics(font: u8) -> FontMetrics {
    match font {
        FONT_MICRO => FontMetrics { advance: 4, line_height: 6 },
        _ => FontMetrics { advance: 8, line_height: 9 },
    }
}

/// Calls `f(x, y)` for every set pixel of glyph `ch` in `font`.
pub fn for_each_pixel(font: u8, ch: char, mut f: impl FnMut(i32, i32)) {
    match font {
        FONT_MICRO => {
            let bits = micro_glyph(ch);
            for row in 0..5 {
                for col in 0..3 {
                    if bits & (1 << (14 - (row * 3 + col))) != 0 {
                        f(col, row);
                    }
                }
            }
        }
        _ => {
            let code = ch as u32;
            let glyph = if code < 128 {
                font8x8::legacy::BASIC_LEGACY[code as usize]
            } else {
                font8x8::legacy::BASIC_LEGACY[b'?' as usize]
            };
            for (row, bits) in glyph.iter().enumerate() {
                for col in 0..8 {
                    if bits & (1 << col) != 0 {
                        f(col, row as i32);
                    }
                }
            }
        }
    }
}

/// Width/height in pixels of `text` (multi-line aware), unscaled.
pub fn measure(font: u8, text: &str) -> (i32, i32) {
    let m = metrics(font);
    let mut w = 0;
    let mut lines = 1;
    let mut cur = 0;
    for ch in text.chars() {
        if ch == '\n' {
            lines += 1;
            cur = 0;
        } else {
            cur += m.advance;
            w = w.max(cur);
        }
    }
    (w, lines * m.line_height)
}

fn micro_glyph(ch: char) -> u16 {
    let ch = ch.to_ascii_uppercase();
    let idx = ch as u32;
    if !(32..=126).contains(&idx) {
        return MICRO[(b'?' - 32) as usize];
    }
    MICRO[(idx - 32) as usize]
}

/// Compile-time packing of the 3x5 glyph art below into 15-bit masks.
const fn pack(art: &str) -> u16 {
    let b = art.as_bytes();
    let mut out = 0u16;
    let mut n = 0;
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'#' => {
                out |= 1 << (14 - n);
                n += 1;
            }
            b'.' => n += 1,
            _ => {}
        }
        i += 1;
    }
    out
}

macro_rules! glyphs {
    ($($art:literal)*) => { [$(pack($art)),*] };
}

#[rustfmt::skip]
static MICRO: [u16; 95] = glyphs![
    "... ... ... ... ..." // ' '
    ".#. .#. .#. ... .#." // !
    "#.# #.# ... ... ..." // "
    "#.# ### #.# ### #.#" // #
    ".## ##. .#. .## ##." // $
    "#.# ..# .#. #.. #.#" // %
    ".#. #.# .#. #.# .##" // &
    ".#. .#. ... ... ..." // '
    "..# .#. .#. .#. ..#" // (
    "#.. .#. .#. .#. #.." // )
    "... #.# .#. #.# ..." // *
    "... .#. ### .#. ..." // +
    "... ... ... .#. #.." // ,
    "... ... ### ... ..." // -
    "... ... ... ... .#." // .
    "..# ..# .#. #.. #.." // /
    "### #.# #.# #.# ###" // 0
    ".#. ##. .#. .#. ###" // 1
    "### ..# ### #.. ###" // 2
    "### ..# .## ..# ###" // 3
    "#.# #.# ### ..# ..#" // 4
    "### #.. ### ..# ###" // 5
    "### #.. ### #.# ###" // 6
    "### ..# ..# .#. .#." // 7
    "### #.# ### #.# ###" // 8
    "### #.# ### ..# ###" // 9
    "... .#. ... .#. ..." // :
    "... .#. ... .#. #.." // ;
    "..# .#. #.. .#. ..#" // <
    "... ### ... ### ..." // =
    "#.. .#. ..# .#. #.." // >
    "### ..# .## ... .#." // ?
    ".#. #.# ### #.. .##" // @
    ".#. #.# ### #.# #.#" // A
    "##. #.# ##. #.# ##." // B
    ".## #.. #.. #.. .##" // C
    "##. #.# #.# #.# ##." // D
    "### #.. ##. #.. ###" // E
    "### #.. ##. #.. #.." // F
    ".## #.. #.# #.# .##" // G
    "#.# #.# ### #.# #.#" // H
    "### .#. .#. .#. ###" // I
    "..# ..# ..# #.# .#." // J
    "#.# #.# ##. #.# #.#" // K
    "#.. #.. #.. #.. ###" // L
    "#.# ### ### #.# #.#" // M
    "##. #.# #.# #.# #.#" // N
    ".#. #.# #.# #.# .#." // O
    "##. #.# ##. #.. #.." // P
    ".#. #.# #.# ##. .##" // Q
    "##. #.# ##. #.# #.#" // R
    ".## #.. .#. ..# ##." // S
    "### .#. .#. .#. .#." // T
    "#.# #.# #.# #.# ###" // U
    "#.# #.# #.# .#. .#." // V
    "#.# #.# ### ### #.#" // W
    "#.# #.# .#. #.# #.#" // X
    "#.# #.# .#. .#. .#." // Y
    "### ..# .#. #.. ###" // Z
    "##. #.. #.. #.. ##." // [
    "#.. #.. .#. ..# ..#" // backslash
    ".## ..# ..# ..# .##" // ]
    ".#. #.# ... ... ..." // ^
    "... ... ... ... ###" // _
    "#.. .#. ... ... ..." // `
    "... ... ... ... ..." // a-z map to uppercase; these 26 slots are unused
    "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..."
    "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..."
    "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..."
    "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..."
    "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..."
    "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..." "... ... ... ... ..."
    "... ... ... ... ..."
    ".## .#. ##. .#. .##" // {
    ".#. .#. .#. .#. .#." // |
    "##. .#. .## .#. ##." // }
    "... #.. ### ..# ..." // ~
];

/// Draw `text` straight into a 0x00RRGGBB buffer (used for host overlays).
pub fn draw_overlay(buf: &mut [u32], w: usize, h: usize, x: i32, y: i32, text: &str, color: u32) {
    let m = metrics(FONT_MICRO);
    let mut cx = x;
    let mut cy = y;
    for ch in text.chars() {
        if ch == '\n' {
            cx = x;
            cy += m.line_height;
            continue;
        }
        for_each_pixel(FONT_MICRO, ch, |px, py| {
            let (sx, sy) = (cx + px, cy + py);
            if sx >= 0 && sy >= 0 && (sx as usize) < w && (sy as usize) < h {
                buf[sy as usize * w + sx as usize] = color;
            }
        });
        cx += m.advance;
    }
}
