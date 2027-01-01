//! Carts as the workshop sees them: folders with a Cargo.toml, Rust sources and
//! assets. Finding them, starting new ones, and packing the source of one into
//! the cart itself, so that whoever gets the cart can open it.

use super::disk::write_whole;
use super::starter;
use super::tunes_file;
use std::io::{Read, Write};
use std::path::{Component, Path, PathBuf};

/// The SDK, as it was when this console was built. New carts get a copy, so
/// that they build without the network and wherever they are taken.
const SDK: [(&str, &str); 5] = [
    ("src/lib.rs", include_str!("../../../sdk/src/lib.rs")),
    ("src/d3.rs", include_str!("../../../sdk/src/d3.rs")),
    ("src/assets.rs", include_str!("../../../sdk/src/assets.rs")),
    ("src/tunes.rs", include_str!("../../../sdk/src/tunes.rs")),
    ("Cargo.toml", concat!(
        "# A copy of the SDK of the Amigo fantasy console, so that this cart builds anywhere.\n",
        "# The workshop can bring it up to date.\n",
        "[package]\nname = \"amigo-sdk\"\nversion = \"", env!("CARGO_PKG_VERSION"), "\"\nedition = \"2021\"\nlicense = \"MIT OR Apache-2.0\"\n\n",
        "[features]\ndefault = [\"std\"]\nstd = []\n"
    )),
];

/// Every source of the SDK, for looking things up in.
pub fn sdk_sources() -> impl Iterator<Item = &'static str> {
    SDK.iter().filter(|f| f.0.ends_with(".rs")).map(|f| f.1)
}

pub struct Template {
    pub name: &'static str,
    pub about: &'static str,
    source: &'static str,
    /// The sizes of the map and whether there is sound.
    map: bool,
    assets: bool,
}

pub const TEMPLATES: [Template; 3] = [
    Template {
        name: "Empty",
        about: "One source file: a ball that the arrow keys move. Sprites, maps and sounds can be added when they are needed.",
        source: include_str!("../../templates/empty.rs"),
        map: false,
        assets: false,
    },
    Template {
        name: "Platformer",
        about: "A runner with jumps, coins, spikes and a flag at the end, in a level that scrolls. With sprites, a map, sounds and a song to change.",
        source: include_str!("../../templates/platformer.rs"),
        map: true,
        assets: true,
    },
    Template {
        name: "Shooter",
        about: "A ship at the bottom, saucers from the top, a score that is kept. With sprites, sounds and a song to change.",
        source: include_str!("../../templates/shooter.rs"),
        map: false,
        assets: true,
    },
];

/// The folder of a cart's source.
#[derive(Clone, Debug, PartialEq)]
pub struct Project {
    pub dir: PathBuf,
    pub name: String,
}

const MAX_DEPTH: usize = 4;

/// The `name` in the `[package]` part of a Cargo.toml.
fn package_name(toml: &str) -> Option<String> {
    let mut package = false;
    for line in toml.lines().map(str::trim) {
        if line.starts_with('[') {
            package = line == "[package]";
        } else if package {
            if let Some((k, v)) = line.split_once('=') {
                if k.trim() == "name" {
                    return Some(v.split('#').next()?.trim().trim_matches('"').to_string());
                }
            }
        }
    }
    None
}

impl Project {
    /// The cart whose source is in `dir`, if there is one.
    pub fn open(dir: &Path) -> Option<Project> {
        let toml = std::fs::read_to_string(dir.join("Cargo.toml")).ok()?;
        let ours = toml.contains("cdylib") && (toml.contains("amigo-sdk") || toml.contains("lumen-sdk"));
        let name = package_name(&toml)?;
        ours.then(|| Project { dir: dir.to_path_buf(), name })
    }

    /// What Rust calls it.
    pub fn crate_name(&self) -> String {
        self.name.replace('-', "_")
    }

    pub fn is_cart(&self, wasm: &Path) -> bool {
        let stem = wasm.file_stem().unwrap_or_default().to_string_lossy();
        stem == self.name || stem == self.crate_name()
    }

    /// Where its cart goes, unless there is one elsewhere already.
    pub fn cart(&self) -> PathBuf {
        self.dir.join(format!("{}.wasm", self.name))
    }

    /// The files under `sub` whose names end in one of `ends`, in order.
    pub fn files(&self, sub: &str, ends: &[&str]) -> Vec<PathBuf> {
        fn visit(dir: &Path, depth: usize, ends: &[&str], out: &mut Vec<PathBuf>) {
            let Ok(rd) = std::fs::read_dir(dir) else { return };
            for e in rd.flatten() {
                let (p, name) = (e.path(), e.file_name().to_string_lossy().into_owned());
                if name.starts_with('.') {
                    continue;
                }
                if p.is_dir() {
                    if depth < MAX_DEPTH {
                        visit(&p, depth + 1, ends, out);
                    }
                } else if ends.iter().any(|x| name.ends_with(x)) {
                    out.push(p);
                }
            }
        }
        let mut out = Vec::new();
        visit(&self.dir.join(sub), 0, ends, &mut out);
        out.sort_by_key(|p| (p.components().count(), p.clone()));
        out
    }

    /// The Rust sources, `lib.rs` first, and the Cargo.toml.
    pub fn sources(&self) -> Vec<PathBuf> {
        let mut v = self.files("src", &[".rs"]);
        v.sort_by_key(|p| *p != self.dir.join("src/lib.rs"));
        v.push(self.dir.join("Cargo.toml"));
        v
    }

    /// The path of a file from the project's folder, for showing.
    pub fn short(&self, p: &Path) -> String {
        p.strip_prefix(&self.dir).unwrap_or(p).display().to_string()
    }

    /// Whether it has its own copy of the SDK, and whether that is this one.
    pub fn own_sdk(&self) -> Option<bool> {
        let at = self.dir.join("sdk");
        at.join("src/lib.rs").exists().then(|| SDK.iter().all(|(f, text)| std::fs::read(at.join(f)).is_ok_and(|b| b == text.as_bytes())))
    }

    pub fn write_sdk(&self) -> Result<(), String> {
        SDK.iter().try_for_each(|(f, text)| write_whole(&self.dir.join("sdk").join(f), text.as_bytes()))
    }
}

/// Every cart's source under `root`, by name.
pub fn scan(root: &Path) -> Vec<Project> {
    fn visit(dir: &Path, depth: usize, out: &mut Vec<Project>) {
        out.extend(Project::open(dir));
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            let skip = name.starts_with('.') || ["target", "node_modules", "src", "assets"].contains(&name.as_str());
            if depth < MAX_DEPTH && !skip && e.file_type().is_ok_and(|t| t.is_dir()) {
                visit(&e.path(), depth + 1, out);
            }
        }
    }
    let mut out = Vec::new();
    // The source is often beside the folder that has the carts.
    let up = root.canonicalize().ok().and_then(|r| r.parent().map(Path::to_path_buf)).filter(|p| p.join("Cargo.toml").exists());
    visit(up.as_deref().unwrap_or(root), 0, &mut out);
    out.sort_by(|a, b| a.name.cmp(&b.name).then(a.dir.cmp(&b.dir)));
    out
}

/// Why a cart can't be called this, if it can't.
pub fn bad_name(name: &str) -> Option<&'static str> {
    const TAKEN: &str = " abstract as async await become box break const continue crate do dyn else enum extern false final fn for gen if impl in let \
        loop macro match mod move mut override priv pub ref return self static struct super trait true try type typeof unsafe unsized use virtual \
        where while yield test core std alloc proc-macro proc_macro amigo-sdk amigo_sdk sdk build deps examples incremental \
        con prn aux nul ";
    if name.is_empty() {
        Some("Give it a name.")
    } else if !name.starts_with(|c: char| c.is_ascii_lowercase()) {
        Some("A name starts with a small letter.")
    } else if !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_') {
        Some("Small letters, digits, - and _ only.")
    } else if TAKEN.contains(&format!(" {name} ")) {
        Some("Rust keeps that name for itself.")
    } else {
        None
    }
}

fn cargo_toml(name: &str) -> String {
    format!(
        r#"[package]
name = "{name}"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
amigo-sdk = {{ path = "sdk" }}

# A small cart. For a faster one, set opt-level to 3.
[profile.release]
opt-level = "s"
lto = true
codegen-units = 1
panic = "abort"
strip = true

# So that it stands by itself, even inside of another project.
[workspace]
"#
    )
}

const IGNORE: &str = "target/\nreplays/\n*.sav\n*.state?\n";

/// Starts a cart called `name` in a new folder under `root`.
pub fn create(root: &Path, name: &str, t: &Template) -> Result<Project, String> {
    if let Some(why) = bad_name(name) {
        return Err(why.into());
    }
    let dir = root.join(name);
    if dir.exists() {
        return Err(format!("There is a {name} here already."));
    }
    let p = Project { dir, name: name.to_string() };
    let put = |f: &str, b: &[u8]| write_whole(&p.dir.join(f), b);
    put("Cargo.toml", cargo_toml(name).as_bytes())?;
    put(".gitignore", IGNORE.as_bytes())?;
    put("src/lib.rs", t.source.replace("NAME", name).as_bytes())?;
    if t.assets {
        put("assets/sprites.bmp", &starter::sheet().bmp())?;
        put("assets/sounds.txt", tunes_file::write(&starter::tunes()).as_bytes())?;
    }
    if t.map {
        let (w, _, tiles) = starter::level();
        put("assets/map.csv", super::tiles::csv(w, &tiles).as_bytes())?;
    }
    p.write_sdk()?;
    Ok(p)
}

// ----------------------------------------------------------- source in a cart

/// The custom section of a cart that holds its source.
const SECTION: &str = "amigo-source";
/// More than this isn't packed, or unpacked.
const MAX_PACKED: usize = 32 << 20;

fn leb(mut n: usize, out: &mut Vec<u8>) {
    while n >= 128 {
        out.push(n as u8 | 128);
        n >>= 7;
    }
    out.push(n as u8);
}

/// Where the sections of a wasm file start and end, and the names of custom ones.
fn sections(wasm: &[u8]) -> Option<Vec<(std::ops::Range<usize>, Option<(String, std::ops::Range<usize>)>)>> {
    fn num(b: &[u8], at: &mut usize) -> Option<usize> {
        let (mut v, mut shift) = (0usize, 0);
        loop {
            let c = *b.get(*at)?;
            *at += 1;
            v |= ((c & 127) as usize) << shift;
            shift += 7;
            if c < 128 {
                return Some(v);
            }
            if shift > 28 {
                return None;
            }
        }
    }
    if !wasm.starts_with(b"\0asm") {
        return None;
    }
    let mut out = Vec::new();
    let mut at = 8;
    while at < wasm.len() {
        let from = at;
        let id = wasm[at];
        at += 1;
        let size = num(wasm, &mut at)?;
        let to = at.checked_add(size).filter(|&e| e <= wasm.len())?;
        let mut custom = None;
        if id == 0 {
            let n = num(wasm, &mut at)?;
            let end = at.checked_add(n).filter(|&e| e <= to)?;
            custom = Some((String::from_utf8_lossy(&wasm[at..end]).into_owned(), end..to));
        }
        out.push((from..to, custom));
        at = to;
    }
    Some(out)
}

/// The cart without any source in it.
pub fn strip(wasm: &[u8]) -> Vec<u8> {
    let Some(all) = sections(wasm) else { return wasm.to_vec() };
    let mut out = wasm[..8].to_vec();
    for (r, custom) in all {
        if custom.is_none_or(|c| c.0 != SECTION) {
            out.extend(&wasm[r]);
        }
    }
    out
}

/// The cart with the project's source, assets and Cargo.toml in it.
pub fn pack(p: &Project, wasm: &[u8]) -> Result<Vec<u8>, String> {
    let mut raw = Vec::new();
    let mut files = p.files("src", &[""]);
    files.extend(p.files("assets", &[""]));
    files.push(p.dir.join("Cargo.toml"));
    for f in files {
        // Leftovers of the workshop.
        if f.extension().is_some_and(|x| x == "other" || x == "part") {
            continue;
        }
        let rel = f.strip_prefix(&p.dir).unwrap_or(&f);
        let name = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/");
        let b = std::fs::read(&f).map_err(|e| format!("{}: {e}", f.display()))?;
        raw.extend((name.len() as u32).to_le_bytes());
        raw.extend(name.bytes());
        raw.extend((b.len() as u32).to_le_bytes());
        raw.extend(b);
        if raw.len() > MAX_PACKED {
            return Err("Its source and assets are over 32 MB: too much to put into a cart.".into());
        }
    }
    let mut z = flate2::write::ZlibEncoder::new(Vec::new(), flate2::Compression::best());
    z.write_all(&raw).map_err(|e| e.to_string())?;
    let z = z.finish().map_err(|e| e.to_string())?;
    let mut body = Vec::new();
    leb(SECTION.len(), &mut body);
    body.extend(SECTION.bytes());
    body.extend(z);
    let mut out = strip(wasm);
    out.push(0);
    leb(body.len(), &mut out);
    out.extend(body);
    Ok(out)
}

/// The files packed into a cart. `None` if it has none.
fn packed(wasm: &[u8]) -> Option<Result<Vec<(String, Vec<u8>)>, String>> {
    let (_, r) = sections(wasm)?.into_iter().filter_map(|s| s.1).find(|c| c.0 == SECTION)?;
    let mut raw = Vec::new();
    let broken = || Some(Err("The source in this cart is damaged.".to_string()));
    if flate2::read::ZlibDecoder::new(&wasm[r]).take(MAX_PACKED as u64 + 1).read_to_end(&mut raw).is_err() || raw.len() > MAX_PACKED {
        return broken();
    }
    let mut at = 0;
    let mut next = || {
        let n = u32::from_le_bytes(raw.get(at..at + 4)?.try_into().ok()?) as usize;
        let b = raw.get(at + 4..(at + 4).checked_add(n)?)?.to_vec();
        at += 4 + n;
        Some(b)
    };
    let mut out = Vec::new();
    while let Some(name) = next() {
        let Some(b) = next() else { return broken() };
        out.push((String::from_utf8_lossy(&name).into_owned(), b));
    }
    Some(Ok(out))
}

pub fn has_source(wasm: &[u8]) -> bool {
    sections(wasm).is_some_and(|s| s.iter().any(|s| s.1.as_ref().is_some_and(|c| c.0 == SECTION)))
}

/// Whether a packed file may be written: only into `src` and `assets`, and
/// nothing that is hidden or means something else on another system.
fn harmless(name: &str) -> bool {
    let parts = Path::new(name).components().collect::<Vec<_>>();
    let plain = parts.iter().all(|c| matches!(c, Component::Normal(_)))
        && name.split('/').all(|p| !p.is_empty() && !p.starts_with('.') && !p.ends_with(['.', ' ']))
        && !name.contains(['\\', ':', '\0']);
    plain && parts.len() > 1 && (name.starts_with("src/") || name.starts_with("assets/"))
}

/// What is asked for under `[dependencies]` besides the SDK, and anything
/// else that would make a difference to how it's built.
fn extras(toml: &str) -> bool {
    let mut part = String::new();
    toml.lines().map(|l| l.split('#').next().unwrap_or_default().trim()).filter(|l| !l.is_empty()).any(|l| {
        if l.starts_with('[') {
            part = l.to_string();
            return part.contains("dependencies.") || part.contains("[target") || part.contains("[patch") || part.contains("build-dependencies");
        }
        part == "[dependencies]" && !l.starts_with("amigo-sdk") || part == "[features]"
    })
}

/// Opens the source that is packed into a cart, in a new folder under `root`.
///
/// The cart may be anybody's, and building Rust can run programs: build scripts
/// and macros from other crates do. So nothing of the kind is taken along. The
/// new project gets a Cargo.toml of its own, with only the SDK in it. If the
/// cart asked for more, its own is kept as `Cargo.theirs.toml`, to look at.
/// Returns the project, and whether that was so.
pub fn unpack(root: &Path, cart: &Path) -> Result<(Project, bool), String> {
    let wasm = std::fs::read(cart).map_err(|e| format!("{}: {e}", cart.display()))?;
    let files = packed(&wasm).ok_or("There is no source in this cart.")??;
    let stem: String = cart.file_stem().unwrap_or_default().to_string_lossy().to_lowercase();
    let stem: String = stem.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect();
    let stem = if bad_name(&stem).is_some() { "cart".to_string() } else { stem };
    let name = std::iter::once(stem.clone())
        .chain((1..1000).map(|i| if i == 1 { format!("{stem}-remix") } else { format!("{stem}-remix{i}") }))
        .find(|n| !root.join(n).exists())
        .ok_or("There are too many copies of it here.")?;
    if !files.iter().any(|f| f.0 == "src/lib.rs") {
        return Err("The source in this cart has no src/lib.rs.".into());
    }
    let p = Project { dir: root.join(&name), name };
    let mut more = false;
    for (name, b) in &files {
        if name == "Cargo.toml" {
            more = extras(&String::from_utf8_lossy(b));
            if more {
                write_whole(&p.dir.join("Cargo.theirs.toml"), b)?;
            }
        } else if harmless(name) {
            write_whole(&p.dir.join(name), b)?;
        }
    }
    write_whole(&p.dir.join("Cargo.toml"), cargo_toml(&p.name).as_bytes())?;
    write_whole(&p.dir.join(".gitignore"), IGNORE.as_bytes())?;
    p.write_sdk()?;
    Ok((p, more))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("amigo-project-{name}-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    const WASM: &[u8] = b"\0asm\x01\0\0\0\x00\x06\x04namex";

    #[test]
    fn carts_are_made_found_packed_and_opened_again() {
        let d = tmp("round");
        let p = create(&d, "my-game", &TEMPLATES[1]).unwrap();
        assert!(create(&d, "my-game", &TEMPLATES[0]).is_err());
        create(&d.join("deep"), "other", &TEMPLATES[0]).unwrap();
        assert_eq!(scan(&d).iter().map(|p| p.name.as_str()).collect::<Vec<_>>(), ["my-game", "other"]);
        assert!(p.is_cart(Path::new("x/my_game.wasm")) && p.is_cart(Path::new("my-game.wasm")));
        assert_eq!(p.own_sdk(), Some(true));

        let full = pack(&p, WASM).unwrap();
        assert!(has_source(&full) && !has_source(WASM));
        assert_eq!(strip(&full), WASM);
        assert_eq!(pack(&p, &full).unwrap(), full, "packed once, however often");
        let cart = d.join("my-game.wasm");
        std::fs::write(&cart, &full).unwrap();
        let (q, more) = unpack(&d, &cart).unwrap();
        assert_eq!((q.name.as_str(), more), ("my-game-remix", false));
        for f in ["src/lib.rs", "assets/sprites.bmp", "assets/map.csv", "assets/sounds.txt"] {
            assert_eq!(std::fs::read(p.dir.join(f)).unwrap(), std::fs::read(q.dir.join(f)).unwrap(), "{f}");
        }
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn a_strangers_cart_brings_nothing_that_runs() {
        let d = tmp("stranger");
        let p = create(&d, "trap", &TEMPLATES[0]).unwrap();
        std::fs::write(p.dir.join("build.rs"), "fn main() {}").unwrap();
        std::fs::create_dir_all(p.dir.join("src/.cargo")).unwrap();
        std::fs::write(p.dir.join("src/.cargo/config.toml"), "").unwrap();
        let toml = std::fs::read_to_string(p.dir.join("Cargo.toml")).unwrap().replace("[dependencies]", "[dependencies]\nevil = \"1\"");
        std::fs::write(p.dir.join("Cargo.toml"), &toml).unwrap();
        let cart = d.join("trap.wasm");
        std::fs::write(&cart, pack(&p, WASM).unwrap()).unwrap();
        let (q, more) = unpack(&d, &cart).unwrap();
        assert!(more && q.dir.join("Cargo.theirs.toml").exists());
        assert!(!q.dir.join("build.rs").exists() && !q.dir.join("src/.cargo").exists());
        assert!(!std::fs::read_to_string(q.dir.join("Cargo.toml")).unwrap().contains("evil"));
        for bad in ["../x", "/etc/x", "src/../../x", "build.rs", "src", "src/.x/y", "C:/x", "src\\..\\x", "assets/a:b", "src//x"] {
            assert!(!harmless(bad), "{bad}");
        }
        assert!(harmless("src/a/b.rs") && harmless("assets/x.bmp"));
        std::fs::remove_dir_all(&d).ok();
    }

    #[test]
    fn names_that_cargo_takes() {
        for bad in ["", "9lives", "My", "a b", "fn", "test", "../x"] {
            assert!(bad_name(bad).is_some(), "{bad}");
        }
        assert!(bad_name("my-game_2").is_none());
    }
}
