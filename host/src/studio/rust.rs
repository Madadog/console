//! What the editor knows about Rust: the colours of its words, and what is in
//! the SDK.

use super::project::sdk_sources;
use super::text::wordy;
use crate::ui::tone;
use std::sync::OnceLock;

/// What a line starts in the middle of.
#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub enum Within {
    #[default]
    Code,
    /// How deep, as they nest.
    Comment(u8),
    Str,
    /// A raw string, and how many # end it.
    Raw(u8),
}

const KEYWORDS: &str = " as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref \
    return self Self static struct super trait true type unsafe use where while ";
const BUILT_IN: &str = " i8 i16 i32 i64 i128 isize u8 u16 u32 u64 u128 usize f32 f64 bool char str ";

/// Colours a line, one for each letter, and says how the next one starts.
pub fn colour(line: &str, start: Within, out: &mut Vec<u32>) -> Within {
    const COMMENT: u32 = 0x767b98ff;
    let s: Vec<char> = line.chars().collect();
    out.clear();
    out.resize(s.len(), tone::TEXT);
    let mut w = start;
    let mut i = 0;
    let at = |i: usize| s.get(i).copied().unwrap_or('\0');
    let ends_raw = |i: usize, n: u8| at(i) == '"' && (1..=n as usize).all(|k| at(i + k) == '#');
    while i < s.len() {
        let from = i;
        let c = match w {
            Within::Comment(n) => {
                w = match (at(i), at(i + 1)) {
                    ('*', '/') if n == 1 => Within::Code,
                    ('*', '/') => Within::Comment(n - 1),
                    ('/', '*') => Within::Comment(n.saturating_add(1)),
                    _ => {
                        i += 1;
                        out[from] = COMMENT;
                        continue;
                    }
                };
                i += 2;
                COMMENT
            }
            Within::Str => {
                match at(i) {
                    '\\' => i += 1,
                    '"' => w = Within::Code,
                    _ => {}
                }
                i += 1;
                tone::GOOD
            }
            Within::Raw(n) => {
                if ends_raw(i, n) {
                    i += n as usize;
                    w = Within::Code;
                }
                i += 1;
                tone::GOOD
            }
            Within::Code => match at(i) {
                '/' if at(i + 1) == '/' => {
                    i = s.len();
                    COMMENT
                }
                '/' if at(i + 1) == '*' => {
                    i += 2;
                    w = Within::Comment(1);
                    COMMENT
                }
                '"' => {
                    i += 1;
                    w = Within::Str;
                    tone::GOOD
                }
                '\'' if at(i + 1) == '\\' => {
                    i += 3;
                    while i < s.len() && s[i - 1] != '\'' {
                        i += 1;
                    }
                    tone::GOOD
                }
                '\'' if at(i + 2) == '\'' => {
                    i += 3;
                    tone::GOOD
                }
                '\'' => {
                    i += 1;
                    while wordy(at(i)) {
                        i += 1;
                    }
                    tone::ORANGE
                }
                c if c.is_ascii_digit() => {
                    while wordy(at(i)) || at(i) == '.' && at(i + 1).is_ascii_digit() {
                        i += 1;
                    }
                    tone::ORANGE
                }
                c if wordy(c) => {
                    while wordy(at(i)) {
                        i += 1;
                    }
                    let word: String = s[from..i].iter().collect();
                    let hashes = (i..).take_while(|k| at(*k) == '#').count();
                    if matches!(word.as_str(), "r" | "br") && at(i + hashes) == '"' {
                        i += hashes + 1;
                        w = Within::Raw(hashes as u8);
                        tone::GOOD
                    } else if word == "b" && at(i) == '"' {
                        tone::GOOD
                    } else if KEYWORDS.contains(&format!(" {word} ")) {
                        tone::PINK
                    } else if at(i) == '!' && at(i + 1) != '=' {
                        i += 1;
                        tone::ACCENT
                    } else if at(i) == '(' {
                        tone::ACCENT
                    } else if BUILT_IN.contains(&format!(" {word} ")) || c.is_uppercase() && word.chars().any(char::is_lowercase) {
                        tone::SKY
                    } else if c.is_uppercase() {
                        tone::ORANGE
                    } else {
                        tone::TEXT
                    }
                }
                _ => {
                    i += 1;
                    tone::SOFT
                }
            },
        };
        let end = i.min(s.len());
        out[from..end].fill(c);
    }
    w
}

/// Something in the SDK.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    pub name: String,
    /// The module it is in, or nothing for the top.
    pub module: String,
    /// The type it belongs to, for methods.
    pub of: String,
    /// How it is declared.
    pub sig: String,
    pub about: String,
}

/// Everything in the SDK that a cart can use.
pub fn sdk() -> &'static [Item] {
    static ALL: OnceLock<Vec<Item>> = OnceLock::new();
    ALL.get_or_init(|| {
        let mut all: Vec<Item> = Vec::new();
        for (k, source) in sdk_sources().enumerate() {
            // The names of the files are those of their modules.
            let file = ["", "d3", "assets", "tunes"][k];
            // Open blocks that count: how far they are indented, their name, and
            // whether that is a type.
            let mut blocks: Vec<(usize, String, bool)> = Vec::new();
            let mut about: Vec<&str> = Vec::new();
            let mut lines = source.lines().peekable();
            while let Some(line) = lines.next() {
                let body = line.trim();
                let ind = line.len() - line.trim_start().len();
                if let Some(d) = body.strip_prefix("///") {
                    about.push(d.trim());
                    continue;
                }
                if body.is_empty() {
                    about.clear();
                    continue;
                }
                if body.starts_with('#') {
                    continue;
                }
                while blocks.last().is_some_and(|b| b.0 >= ind && body.starts_with('}')) {
                    blocks.pop();
                }
                let opens = body.ends_with('{');
                if let (Some(m), true) = (body.strip_prefix("pub mod "), opens) {
                    blocks.push((ind, m.trim_end_matches(" {").into(), false));
                } else if body.starts_with("impl") && opens {
                    let t = body.trim_end_matches(" {");
                    let name = t.rsplit(" for ").next().unwrap_or(t).rsplit(' ').next().unwrap_or(t);
                    // What a trait asks for is no use on its own.
                    let name = if t.contains(" for ") { "" } else { name.split('<').next().unwrap_or(name) };
                    blocks.push((ind, name.into(), true));
                } else if body.starts_with("mod ") || body.starts_with("extern") || body.starts_with("pub trait") && opens {
                    blocks.push((ind, String::new(), true));
                }
                let word = ["pub fn ", "pub const fn ", "pub const ", "pub struct ", "pub enum ", "macro_rules! ", "pub trait "]
                    .iter()
                    .find_map(|p| body.strip_prefix(p));
                if let Some(rest) = word {
                    let name: String = rest.chars().take_while(|c| wordy(*c)).collect();
                    let hidden = blocks.iter().any(|b| b.1.is_empty() || b.1 == "sys");
                    if !name.is_empty() && !hidden {
                        let mut sig = body.to_string();
                        while !sig.contains(['{', ';', '=']) && lines.peek().is_some() {
                            sig += " ";
                            sig += lines.next().unwrap_or_default().trim();
                        }
                        let sig = if body.starts_with("macro_rules") {
                            format!("{name}!(..)")
                        } else {
                            let cut = if sig.contains("fn ") { sig.split(" {").next() } else { sig.split([';', '{']).next() };
                            cut.unwrap_or(&sig).trim().trim_start_matches("pub ").replace("( ", "(").replace(", )", ")")
                        };
                        let path = |ty: bool| blocks.iter().filter(|b| b.2 == ty).map(|b| b.1.as_str()).collect::<Vec<_>>().join("::");
                        let module = [file, &path(false)].iter().filter(|m| !m.is_empty()).copied().collect::<Vec<_>>().join("::");
                        // Up to the first example or empty line.
                        let text = about.iter().take_while(|l| !l.is_empty() && !l.starts_with("```")).copied().collect::<Vec<_>>().join(" ");
                        all.push(Item { name, module, of: path(true), sig, about: text.replace(['[', ']', '`'], "") });
                    }
                }
                about.clear();
            }
        }
        // `snd` passes these on.
        for name in ["note_hz"] {
            if let Some(mut i) = all.iter().find(|i| i.name == name).cloned() {
                i.module = "snd".into();
                all.push(i);
            }
        }
        all
    })
}

/// The item that a name most likely means, given what comes before it.
pub fn look_up(name: &str, before: &str) -> Option<&'static Item> {
    let all = || sdk().iter().filter(|i| i.name == name);
    let path = before.strip_suffix("::").map(|p| p.rsplit(|c| !wordy(c)).next().unwrap_or_default());
    match path {
        Some(p) => all().find(|i| i.module.rsplit("::").next() == Some(p) && i.of.is_empty() || i.of == p),
        None if before.ends_with('.') => all().find(|i| !i.of.is_empty()),
        None => all().find(|i| i.module.is_empty() && i.of.is_empty()).or_else(|| all().find(|i| i.sig.starts_with("struct") || i.sig.starts_with("enum"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(line: &str, w: Within) -> (Vec<u32>, Within) {
        let mut out = Vec::new();
        let w = colour(line, w, &mut out);
        assert_eq!(out.len(), line.chars().count());
        (out, w)
    }

    #[test]
    fn colours() {
        let (c, w) = kinds("let s = \"a // b\\\"\"; // x", Within::Code);
        assert_eq!((c[0], c[8], c[12], c[16], c[22], w), (tone::PINK, tone::GOOD, tone::GOOD, tone::GOOD, c[21], Within::Code));
        assert_ne!(c[22], tone::GOOD);
        assert_eq!(kinds("a /* b /* c */ d", Within::Code).1, Within::Comment(1));
        assert_eq!(kinds("d */ x", Within::Comment(1)).1, Within::Code);
        assert_eq!(kinds("r#\"a\" b", Within::Code).1, Within::Raw(1));
        assert_eq!(kinds("a\"# b", Within::Raw(1)).1, Within::Code);
        assert_eq!(kinds("\"open", Within::Code).1, Within::Str);
        let (c, _) = kinds("fn f<'a>(x: &'a u8) { 'x'; '\\''; 1.5..2 }", Within::Code);
        assert_eq!((c[3], c[5], c[22]), (tone::TEXT.min(c[3]), tone::ORANGE, tone::GOOD));
        // Nothing makes it fall over.
        for s in ["'", "'\\", "\"\\", "r#", "/", "/*", "é'é", "b\"", "''"] {
            kinds(s, Within::Code);
        }
    }

    #[test]
    fn the_sdk_can_be_looked_up() {
        let i = look_up("circfill", "").unwrap();
        assert_eq!(i.sig, "fn circfill(x: i32, y: i32, r: i32, c: u32)");
        assert_eq!(look_up("note", "snd::").unwrap().module, "snd");
        assert_eq!(look_up("ORANGE", "col::").unwrap().sig, "const ORANGE: u32 = 5");
        assert_eq!(look_up("then_translate", "x.").unwrap().of, "Xform");
        assert!(look_up("text", "").unwrap().about.starts_with("Draw text"));
        assert!(look_up("include_sheet", "").is_some_and(|i| i.sig == "include_sheet!(..)"));
        assert!(look_up("snd_wave", "").is_none());
        assert!(sdk().len() > 200, "{}", sdk().len());
    }
}
