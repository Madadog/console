//! Rust, if the user has it: looking for it, and running it in the background.

use serde_json::Value;
use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{channel, Receiver, Sender, TryRecvError};

pub const TARGET: &str = "wasm32-unknown-unknown";

/// What there is to build carts with.
#[derive(Clone, Debug, PartialEq)]
pub enum Kit {
    Looking,
    /// No cargo anywhere.
    Missing,
    /// Rust, but not for WebAssembly. Whether rustup is there to add that.
    NoTarget { rustup: bool },
    /// The version.
    Ready(String),
}

/// Where rustup puts things, for consoles that aren't started from a shell.
fn cargo_bin() -> Option<PathBuf> {
    let home = std::env::var_os("CARGO_HOME").map(PathBuf::from);
    let home = home.or_else(|| Some(PathBuf::from(std::env::var_os(if cfg!(windows) { "USERPROFILE" } else { "HOME" })?).join(".cargo")))?;
    Some(home.join("bin")).filter(|b| b.is_dir())
}

/// A program of Rust's, which finds the others.
fn tool(name: &str) -> Command {
    let mut c = Command::new(name);
    if let Some(bin) = cargo_bin() {
        let own = bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        let path = std::env::var_os("PATH").unwrap_or_default();
        let on_path = std::env::split_paths(&path).any(|d| d.join(format!("{name}{}", std::env::consts::EXE_SUFFIX)).exists());
        if !on_path && own.exists() {
            c = Command::new(own);
        }
        let all: Vec<PathBuf> = std::env::split_paths(&path).chain([bin]).collect();
        c.env("PATH", std::env::join_paths(all).unwrap_or_else(|_| OsString::from(&path)));
    }
    c.stdin(Stdio::null());
    c
}

fn answer(mut c: Command) -> Option<String> {
    let o = c.output().ok().filter(|o| o.status.success())?;
    Some(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// Looks for Rust. `dir` is where the cart is, which may ask for its own.
pub fn look(dir: &Path) -> Kit {
    let run = |name: &str, args: &[&str]| {
        let mut c = tool(name);
        c.args(args).current_dir(dir);
        answer(c)
    };
    let (Some(_), Some(version)) = (run("cargo", &["--version"]), run("rustc", &["--version"])) else { return Kit::Missing };
    let there = run("rustc", &["--print", "target-libdir", "--target", TARGET])
        .is_some_and(|d| std::fs::read_dir(d).is_ok_and(|mut d| d.any(|f| f.is_ok_and(|f| f.path().extension().is_some_and(|x| x == "rlib")))));
    if there {
        Kit::Ready(version.split_whitespace().nth(1).unwrap_or("?").to_string())
    } else {
        Kit::NoTarget { rustup: run("rustup", &["--version"]).is_some() }
    }
}

/// The same, without waiting for it.
pub fn look_later(dir: &Path) -> Receiver<Kit> {
    let (tx, rx) = channel();
    let dir = dir.to_path_buf();
    std::thread::spawn(move || tx.send(look(&dir)));
    rx
}

/// Something the compiler has to say about a place in the source.
#[derive(Clone, Debug, PartialEq)]
pub struct Problem {
    pub error: bool,
    pub file: PathBuf,
    /// Both from 0.
    pub line: usize,
    pub col: usize,
    pub end: usize,
    pub message: String,
}

#[derive(Debug)]
enum News {
    Line(String),
    Problem(Problem),
    Cart(PathBuf),
}

/// A program that is running. Dropping it stops the program.
pub struct Job {
    child: Child,
    news: Receiver<News>,
    pub problems: Vec<Problem>,
    /// What it said, line by line.
    pub log: Vec<String>,
    cart: Option<PathBuf>,
    pub began: std::time::Instant,
}

impl Drop for Job {
    fn drop(&mut self) {
        self.child.kill().ok();
        self.child.wait().ok();
    }
}

/// How a job ended: the cart it made, if it was to make one, or what went wrong.
pub type Done = Result<Option<PathBuf>, String>;

impl Job {
    fn start(mut c: Command, name: Option<(String, PathBuf)>) -> Result<Job, String> {
        c.stdout(Stdio::piped()).stderr(Stdio::piped());
        let mut child = c.spawn().map_err(|e| format!("{}: {e}", c.get_program().to_string_lossy()))?;
        let (tx, news) = channel();
        let (out, err) = (child.stdout.take(), child.stderr.take());
        let more = tx.clone();
        std::thread::spawn(move || {
            for line in out.into_iter().flat_map(|o| BufReader::new(o).lines().map_while(Result::ok)) {
                match &name {
                    Some((name, dir)) => heard(&line, name, dir, &tx),
                    None => drop(tx.send(News::Line(line))),
                }
            }
        });
        std::thread::spawn(move || {
            for line in err.into_iter().flat_map(|e| BufReader::new(e).lines().map_while(Result::ok)) {
                more.send(News::Line(line)).ok();
            }
        });
        Ok(Job { child, news, problems: Vec::new(), log: Vec::new(), cart: None, began: std::time::Instant::now() })
    }

    /// Builds the cart in `dir`, whose crate is called `name`.
    pub fn build(dir: &Path, name: &str) -> Result<Job, String> {
        let mut c = tool("cargo");
        c.args(["build", "--release", "--lib", "--target", TARGET, "--message-format=json", "--color=never"]).current_dir(dir);
        Job::start(c, Some((name.to_string(), dir.to_path_buf())))
    }

    /// Has rustup add what is needed to build for WebAssembly.
    pub fn add_target() -> Result<Job, String> {
        let mut c = tool("rustup");
        c.args(["target", "add", TARGET]);
        Job::start(c, None)
    }

    /// Takes in what it has said since. Something when it has ended. With `wait`
    /// it isn't back before that.
    pub fn poll(&mut self, wait: bool) -> Option<Done> {
        loop {
            match if wait { self.news.recv().map_err(|_| TryRecvError::Disconnected) } else { self.news.try_recv() } {
                Ok(News::Line(l)) => self.log.push(l),
                Ok(News::Problem(p)) if self.problems.contains(&p) => {}
                Ok(News::Problem(p)) => self.problems.push(p),
                Ok(News::Cart(p)) => self.cart = Some(p),
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => break,
            }
        }
        // Errors first, and in the order of the source.
        self.problems.sort_by_key(|p| !p.error);
        Some(match self.child.wait() {
            Ok(s) if s.success() => Ok(self.cart.take()),
            Ok(_) => Err(match self.problems.iter().filter(|p| p.error).count() {
                0 => self.log.iter().find(|l| l.starts_with("error")).or(self.log.last()).cloned().unwrap_or("It failed.".into()),
                1 => "1 error".into(),
                n => format!("{n} errors"),
            }),
            Err(e) => Err(e.to_string()),
        })
    }
}

/// Reads a line of cargo's JSON.
fn heard(line: &str, name: &str, dir: &Path, tx: &Sender<News>) {
    let Ok(v) = serde_json::from_str::<Value>(line) else {
        tx.send(News::Line(line.to_string())).ok();
        return;
    };
    match v["reason"].as_str() {
        Some("compiler-artifact") if v["target"]["name"].as_str().is_some_and(|n| n.replace('-', "_") == name) => {
            let files = v["filenames"].as_array().into_iter().flatten().filter_map(Value::as_str);
            if let Some(f) = files.filter(|f| f.ends_with(".wasm")).next_back() {
                tx.send(News::Cart(PathBuf::from(f))).ok();
            }
        }
        Some("compiler-message") => {
            let m = &v["message"];
            for l in m["rendered"].as_str().unwrap_or_default().lines() {
                tx.send(News::Line(l.to_string())).ok();
            }
            // Paths are given from the root of the workspace, which is this
            // folder or one above it.
            let place = |file: &str| dir.ancestors().map(|d| d.join(file)).find(|p| p.exists()).unwrap_or_else(|| dir.join(file));
            let level = m["level"].as_str().unwrap_or_default();
            if !matches!(level, "error" | "warning") {
                return;
            }
            let mut message = m["message"].as_str().unwrap_or_default().to_string();
            let spans = m["spans"].as_array().into_iter().flatten();
            let Some(mut s) = spans.into_iter().find(|s| s["is_primary"] == true) else { return };
            if let Some(l) = s["label"].as_str().filter(|l| !message.contains(l)) {
                message += &format!(": {l}");
            }
            for c in m["children"].as_array().into_iter().flatten().filter(|c| c["level"] == "help" || c["level"] == "note").take(1) {
                message += &format!("  ({})", c["message"].as_str().unwrap_or_default());
            }
            // Something inside a macro of the SDK is about where that was used.
            while !s["expansion"].is_null() && !place(s["file_name"].as_str().unwrap_or_default()).starts_with(dir.join("src")) {
                s = &s["expansion"]["span"];
            }
            let n = |k: &str| (s[k].as_u64().unwrap_or(1) as usize).saturating_sub(1);
            let line = n("line_start");
            let end = if n("line_end") == line { n("column_end") } else { usize::MAX };
            let file = place(s["file_name"].as_str().unwrap_or_default());
            tx.send(News::Problem(Problem { error: level == "error", file, line, col: n("column_start"), end, message })).ok();
        }
        _ => {}
    }
}

/// Has rustfmt set a source right. `None` if it can't be read, or there is none.
pub fn tidy(source: &str) -> Option<String> {
    use std::io::Write;
    let mut c = tool("rustfmt");
    c.args(["--edition", "2021", "--emit", "stdout", "--quiet"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
    let mut child = c.spawn().ok()?;
    let (mut to, text) = (child.stdin.take()?, source.to_string());
    let writer = std::thread::spawn(move || to.write_all(text.as_bytes()).is_ok());
    let o = child.wait_with_output().ok()?;
    let sent = writer.join().unwrap_or(false);
    (sent && o.status.success()).then(|| String::from_utf8(o.stdout).ok()).flatten().filter(|s| !s.is_empty())
}

#[cfg(test)]
mod tests {
    use super::super::project::{create, TEMPLATES};
    use super::*;

    /// Needs Rust with the wasm target, so says so and passes without.
    #[test]
    fn every_template_builds_and_mistakes_are_found() {
        let d = std::env::temp_dir().join(format!("amigo-cargo-{}", std::process::id()));
        std::fs::remove_dir_all(&d).ok();
        std::fs::create_dir_all(&d).unwrap();
        if !matches!(look(&d), Kit::Ready(_)) {
            return eprintln!("skipped: no Rust for {TARGET} here");
        }
        for (i, t) in TEMPLATES.iter().enumerate() {
            let p = create(&d, &format!("cart-{i}"), t).unwrap();
            let mut job = Job::build(&p.dir, &p.crate_name()).unwrap();
            let cart = job.poll(true).unwrap().unwrap_or_else(|e| panic!("{e}\n{}", job.log.join("\n"))).unwrap();
            assert_eq!(job.problems, [], "{}", t.name);
            let mut rt = crate::cart::Runtime::load(&cart, &crate::cart::Options { fuel: 50_000_000, seed: 1, persist: false, record: false });
            for f in 0..300 {
                rt.console_mut().input.begin_frame();
                rt.console_mut().input.buttons = if f % 40 < 20 { 1 << 4 | 1 << 1 } else { 1 << 1 };
                rt.frame();
            }
            assert_eq!(rt.error, None, "{}", t.name);
        }
        let p = crate::studio::project::Project::open(&d.join("cart-0")).unwrap();
        let lib = p.dir.join("src/lib.rs");
        let good = std::fs::read_to_string(&lib).unwrap();
        std::fs::write(&lib, good.replace("cls(col::NAVY);", "cls(nothing);")).unwrap();
        let mut job = Job::build(&p.dir, &p.crate_name()).unwrap();
        assert_eq!(job.poll(true).unwrap().unwrap_err(), "1 error");
        let line = good.lines().position(|l| l.contains("cls(col::NAVY)")).unwrap();
        assert_eq!((job.problems[0].line, job.problems[0].col, job.problems[0].end), (line, 12, 19));
        assert_eq!(job.problems[0].file, lib);
        assert!(tidy("fn  main( ){}").is_none_or(|t| t == "fn main() {}\n"));
        std::fs::remove_dir_all(&d).ok();
    }
}
