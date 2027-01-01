//! What the player has set, kept between runs in a small text file.

use crate::post::Shader;
use std::path::{Path, PathBuf};

pub struct Settings {
    /// From 0 to 10.
    pub volume: u8,
    pub shader: Shader,
    pub fullscreen: bool,
    pub record: bool,
    /// The slot that states are saved to and loaded from. Not kept.
    pub slot: u8,
    /// The cart that was played last.
    pub last: Option<PathBuf>,
    /// Where they are kept. Nowhere, in tests and runs without a window.
    file: Option<PathBuf>,
    /// What this window can do.
    pub shaders: &'static [Shader],
    pub can_fill: bool,
    pub has_sound: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            volume: 10,
            shader: Shader::Sharp,
            fullscreen: false,
            record: true,
            slot: 1,
            last: None,
            file: None,
            shaders: &[],
            can_fill: false,
            has_sound: false,
        }
    }
}

/// The settings a player can change, in the order they are shown.
pub const ROWS: [&str; 4] = ["Volume", "Screen", "Fullscreen", "Record replays"];

/// Where programs keep such things on this system.
pub fn place() -> Option<PathBuf> {
    let var = |v: &str| std::env::var_os(v).filter(|s| !s.is_empty()).map(PathBuf::from);
    let dir = if cfg!(windows) {
        var("APPDATA")?
    } else if cfg!(target_os = "macos") {
        var("HOME")?.join("Library/Application Support")
    } else {
        var("XDG_CONFIG_HOME").or_else(|| Some(var("HOME")?.join(".config")))?
    };
    Some(dir.join("amigo").join("settings.txt"))
}

impl Settings {
    pub fn load(file: &Path, or: Shader) -> Settings {
        let mut s = Settings { shader: or, file: Some(file.to_path_buf()), ..Settings::default() };
        for line in std::fs::read_to_string(file).unwrap_or_default().lines() {
            let Some((k, v)) = line.split_once('=') else { continue };
            let v = v.trim();
            match k.trim() {
                "volume" => s.volume = v.parse().unwrap_or(10).min(10),
                "shader" => s.shader = Shader::from_name(v).unwrap_or(or),
                "fullscreen" => s.fullscreen = v == "yes",
                "record" => s.record = v != "no",
                "last" => s.last = Some(PathBuf::from(v)).filter(|p| p.exists()),
                _ => {}
            }
        }
        s
    }

    pub fn save(&self) {
        let Some(file) = &self.file else { return };
        let yes = |b| if b { "yes" } else { "no" };
        let last = self.last.as_ref().map_or(String::new(), |p| format!("last = {}\n", p.display()));
        let text = format!(
            "volume = {}\nshader = {}\nfullscreen = {}\nrecord = {}\n{last}",
            self.volume,
            self.shader.name(),
            yes(self.fullscreen),
            yes(self.record)
        );
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).ok();
        }
        if let Err(e) = std::fs::write(file, text) {
            eprintln!("amigo: {}: {e}", file.display());
        }
    }

    /// Remembers which cart was played.
    pub fn played(&mut self, cart: &Path) {
        let cart = cart.canonicalize().unwrap_or_else(|_| cart.to_path_buf());
        if self.last.as_ref() != Some(&cart) {
            self.last = Some(cart);
            self.save();
        }
    }

    pub fn next_shader(&mut self, by: i32) {
        let n = self.shaders.len() as i32;
        if n > 0 {
            let i = self.shaders.iter().position(|s| *s == self.shader).unwrap_or(0) as i32;
            self.shader = self.shaders[(i + by).rem_euclid(n) as usize];
        }
    }

    /// Changes setting `row`, up or down.
    pub fn nudge(&mut self, row: usize, by: i32) {
        match row {
            0 => self.volume = (self.volume as i32 + by).clamp(0, 10) as u8,
            1 => self.next_shader(by),
            2 if self.can_fill => self.fullscreen = !self.fullscreen,
            3 => self.record = !self.record,
            _ => return,
        }
        self.save();
    }

    /// What setting `row` is at.
    pub fn value(&self, row: usize) -> String {
        let on = |b| if b { "ON" } else { "OFF" };
        match row {
            0 if self.volume == 0 => "MUTED".into(),
            0 => format!("{}%", self.volume as u32 * 10),
            1 => self.shader.name().to_uppercase(),
            2 if !self.can_fill => "NOT HERE".into(),
            2 => on(self.fullscreen).into(),
            _ => on(self.record).into(),
        }
    }

    pub fn about(row: usize) -> &'static str {
        match row {
            0 => "How loud carts are.",
            1 => "How the pixels reach the window: plain, or like an old television or handheld. F9 changes it too.",
            2 => "Fill the whole display. F11 does the same.",
            _ => "Keep a replay of every run, so that any moment of it can be watched again. Counts from the next cart started.",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_kept() {
        let dir = std::env::temp_dir().join(format!("amigo-settings-{}", std::process::id()));
        let file = dir.join("deep/settings.txt");
        let mut s = Settings::load(&file, Shader::Nearest);
        assert_eq!((s.volume, s.shader), (10, Shader::Nearest));
        s.shaders = &Shader::ALL;
        s.nudge(0, -1);
        s.nudge(1, -1);
        s.nudge(2, 1);
        s.nudge(3, 1);
        s.played(&dir);
        let r = Settings::load(&file, Shader::Nearest);
        assert_eq!((r.volume, r.shader, r.fullscreen, r.record), (9, Shader::Crt, false, false));
        assert_eq!(r.last, dir.canonicalize().ok());
        std::fs::write(&file, "volume = lots\nshader = none\nnonsense").unwrap();
        assert_eq!(Settings::load(&file, Shader::Lcd).shader, Shader::Lcd);
        std::fs::remove_dir_all(&dir).ok();
    }
}
