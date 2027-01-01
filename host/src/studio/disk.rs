//! A file that is open in the workshop, while other programs may change it too.

use crate::state::fnv1a;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub struct Disk {
    pub path: PathBuf,
    /// What it held when last read or written, as a hash. `None` for a new file.
    seen: Option<u64>,
    time: Option<SystemTime>,
}

fn mtime(p: &Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

/// Writes a file whole or not at all.
pub fn write_whole(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let why = |e: std::io::Error| format!("{}: {e}", path.display());
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(why)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    let part = path.with_file_name(name);
    // A link is written through, not replaced.
    let to = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    std::fs::write(&part, bytes).map_err(why)?;
    std::fs::rename(&part, &to).or_else(|_| std::fs::write(&to, bytes).inspect(|_| drop(std::fs::remove_file(&part)))).map_err(why)
}

impl Disk {
    pub fn new(path: PathBuf) -> Disk {
        Disk { path, seen: None, time: None }
    }

    pub fn read(&mut self) -> Result<Vec<u8>, String> {
        let b = std::fs::read(&self.path).map_err(|e| format!("{}: {e}", self.path.display()))?;
        (self.seen, self.time) = (Some(fnv1a(&b)), mtime(&self.path));
        Ok(b)
    }

    /// What the file holds now, if another program has changed it.
    pub fn news(&mut self) -> Option<Vec<u8>> {
        let now = mtime(&self.path);
        if now == self.time || now.is_none() {
            return None;
        }
        let was = self.seen;
        let b = self.read().ok()?;
        (self.seen != was).then_some(b)
    }

    /// Writes the file. If another program has changed it in the meantime, that
    /// version is kept beside it, and its name returned.
    pub fn write(&mut self, bytes: &[u8]) -> Result<Option<PathBuf>, String> {
        let mut kept = None;
        if let Ok(now) = std::fs::read(&self.path) {
            let h = fnv1a(&now);
            if Some(h) != self.seen && h != fnv1a(bytes) {
                let mut name = self.path.file_name().unwrap_or_default().to_os_string();
                name.push(".other");
                let other = self.path.with_file_name(name);
                write_whole(&other, &now)?;
                kept = Some(other);
            }
        }
        write_whole(&self.path, bytes)?;
        (self.seen, self.time) = (Some(fnv1a(bytes)), mtime(&self.path));
        Ok(kept)
    }

    pub fn name(&self) -> String {
        self.path.file_name().unwrap_or_default().to_string_lossy().into_owned()
    }
}
