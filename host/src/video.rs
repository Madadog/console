//! `--video`: a replay as a film, for those who don't have the console. The
//! encoding is ffmpeg's, which has to be installed.

use crate::gfx::Gfx;
use crate::wav;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};

pub struct Video {
    path: PathBuf,
    fps: u32,
    scale: u32,
    size: (i32, i32),
    /// The one that is fed with pictures, from the first one on.
    ffmpeg: Option<Child>,
}

impl Video {
    pub fn new(path: &Path, fps: u32, scale: u32) -> Video {
        Video { path: path.to_path_buf(), fps, scale, size: (0, 0), ffmpeg: None }
    }

    /// A file next to the film, for as long as it's in the making.
    fn beside(&self, end: &str) -> PathBuf {
        self.path.with_extension(end)
    }

    pub fn frame(&mut self, g: &Gfx) -> Result<(), String> {
        if self.ffmpeg.is_none() {
            self.size = (g.w, g.h);
            // Pixels stay sharp, and both sides even, as the format wants.
            let shape = format!("scale=iw*{n}:ih*{n}:flags=neighbor,pad=ceil(iw/2)*2:ceil(ih/2)*2", n = self.scale);
            let child = Command::new("ffmpeg")
                .args(["-loglevel", "error", "-y", "-f", "rawvideo", "-pix_fmt", "bgr0"])
                .args(["-s", &format!("{}x{}", g.w, g.h), "-r", &self.fps.to_string(), "-i", "-", "-vf", &shape])
                .args(["-c:v", "libx264", "-preset", "veryfast", "-crf", "23", "-pix_fmt", "yuv420p"])
                .arg(self.beside("silent.mp4"))
                .stdin(Stdio::piped())
                .spawn();
            self.ffmpeg = Some(child.map_err(|e| format!("--video needs ffmpeg: {e}"))?);
        }
        if (g.w, g.h) != self.size {
            return Err("--video: the cart changed its resolution on the way".into());
        }
        let mut rgb = Vec::new();
        g.to_rgb(&mut rgb);
        let bytes: Vec<u8> = rgb.iter().flat_map(|p| p.to_le_bytes()).collect();
        let to = self.ffmpeg.as_mut().and_then(|f| f.stdin.as_mut()).ok_or("ffmpeg is gone")?;
        to.write_all(&bytes).map_err(|e| format!("ffmpeg: {e}"))
    }

    /// Puts the sound to it, and a chapter for each mark, which is a frame and a
    /// name.
    pub fn finish(mut self, sound: &[f32], frames: u32, marks: &[(u32, String)]) -> Result<(), String> {
        let done = |s: std::io::Result<std::process::ExitStatus>| match s {
            Ok(s) if s.success() => Ok(()),
            Ok(s) => Err(format!("ffmpeg: {s}")),
            Err(e) => Err(format!("ffmpeg: {e}")),
        };
        let mut child = self.ffmpeg.take().ok_or("--video: there is nothing to show")?;
        drop(child.stdin.take());
        done(child.wait())?;
        let mut notes = String::from(";FFMETADATA1\n");
        for (i, (at, what)) in marks.iter().enumerate() {
            let end = marks.get(i + 1).map_or(frames, |m| m.0);
            let name: String = what.chars().map(|c| if "=;#\\\n".contains(c) { ' ' } else { c }).collect();
            notes += &format!("[CHAPTER]\nTIMEBASE=1/{}\nSTART={at}\nEND={end}\ntitle={name}\n", self.fps);
        }
        let [silent, wave, meta] = ["silent.mp4", "sound.wav", "marks.txt"].map(|e| self.beside(e));
        wav::write(&wave, sound)?;
        std::fs::write(&meta, notes).map_err(|e| e.to_string())?;
        let made = Command::new("ffmpeg")
            .args(["-loglevel", "error", "-y", "-i"])
            .arg(&silent)
            .arg("-i")
            .arg(&wave)
            .arg("-i")
            .arg(&meta)
            .args(["-map", "0:v", "-map", "1:a", "-map_metadata", "2", "-c:v", "copy", "-c:a", "aac", "-b:a", "128k", "-movflags", "+faststart"])
            .arg(&self.path)
            .status();
        for f in [silent, wave, meta] {
            std::fs::remove_file(f).ok();
        }
        done(made)
    }
}
