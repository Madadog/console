//! A sprite sheet: palette indices, kept in a `.bmp` with 256 colours, which
//! paint programs open as well.

use super::disk::Disk;
use crate::assets::{Bmp, MAX_SIDE};
use crate::gfx::{default_palette, Gfx, Src};
use std::path::PathBuf;

pub struct Sheet {
    pub disk: Disk,
    pub w: i32,
    pub h: i32,
    pub px: Vec<u8>,
    /// `0xRRGGBB`.
    pub colours: [u32; 256],
    pub dirty: bool,
    /// The same as RGBA bytes, for drawing. Made again when `stale`.
    rgba: Vec<u8>,
    stale: bool,
}

impl Sheet {
    pub fn new(w: i32, h: i32) -> Sheet {
        Sheet {
            disk: Disk::new(PathBuf::new()),
            w,
            h,
            px: vec![0; (w * h) as usize],
            colours: default_palette(),
            dirty: false,
            rgba: Vec::new(),
            stale: true,
        }
    }

    pub fn open(path: PathBuf) -> Result<Sheet, String> {
        let mut s = Sheet::new(8, 8);
        s.disk = Disk::new(path);
        let b = s.disk.read()?;
        s.take(&b)?;
        Ok(s)
    }

    fn take(&mut self, b: &[u8]) -> Result<(), String> {
        let bmp = Bmp::open(b).map_err(|e| format!("{}: {e}", self.disk.name()))?;
        (self.w, self.h) = (bmp.w, bmp.h);
        self.px = (0..bmp.w * bmp.h).map(|i| bmp.get(b, i % bmp.w, i / bmp.w)).collect();
        self.colours = std::array::from_fn(|i| bmp.colour(b, i));
        (self.dirty, self.stale) = (false, true);
        Ok(())
    }

    pub fn bmp(&self) -> Vec<u8> {
        let stride = (self.w as usize).div_ceil(4) * 4;
        let at = 54 + 1024;
        let size = at + stride * self.h as usize;
        let mut b = Vec::with_capacity(size);
        b.extend(b"BM");
        for v in [size as u32, 0, at as u32, 40, self.w as u32, self.h as u32, 1 | 8 << 16, 0, (stride * self.h as usize) as u32, 2835, 2835, 256, 0] {
            b.extend(v.to_le_bytes());
        }
        self.colours.iter().for_each(|c| b.extend(c.to_le_bytes()));
        for row in self.px.chunks(self.w as usize).rev() {
            b.extend(row);
            b.resize(b.len() + stride - row.len(), 0);
        }
        b
    }

    /// Reads it again if another program changed it and there is nothing to lose.
    pub fn refresh(&mut self) -> Option<Result<(), String>> {
        if self.dirty {
            return None;
        }
        let b = self.disk.news()?;
        Some(self.take(&b))
    }

    pub fn save(&mut self) -> Result<Option<PathBuf>, String> {
        let kept = self.disk.write(&self.bmp())?;
        self.dirty = false;
        Ok(kept)
    }

    pub fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= self.w || y >= self.h { 0 } else { self.px[(y * self.w + x) as usize] }
    }

    pub fn set(&mut self, x: i32, y: i32, c: u8) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.px[(y * self.w + x) as usize] = c;
            self.touch();
        }
    }

    /// Says that `px` was changed.
    pub fn touch(&mut self) {
        (self.dirty, self.stale) = (true, true);
    }

    pub fn resize(&mut self, w: i32, h: i32) {
        let (w, h) = (w.clamp(8, MAX_SIDE), h.clamp(8, MAX_SIDE));
        let px = (0..w * h).map(|i| self.get(i % w, i / w)).collect();
        (self.w, self.h, self.px) = (w, h, px);
        self.touch();
    }

    pub fn colour(&self, i: u8) -> u32 {
        self.colours[i as usize] << 8 | 0xFF
    }

    /// Draws a part of it. Colour 0 is left out.
    pub fn draw(&mut self, g: &mut Gfx, (sx, sy, sw, sh): (i32, i32, i32, i32), (dx, dy, dw, dh): (i32, i32, i32, i32)) {
        if self.stale {
            self.rgba.clear();
            for &p in &self.px {
                let c = self.colours[p as usize];
                self.rgba.extend([(c >> 16) as u8, (c >> 8) as u8, c as u8, if p == 0 { 0 } else { 255 }]);
            }
            self.stale = false;
        }
        // What is past the edge of the sheet isn't drawn.
        let (w, h) = (sw.min(self.w - sx), sh.min(self.h - sy));
        if w <= 0 || h <= 0 || sx < 0 || sy < 0 {
            return;
        }
        if let Ok(src) = Src::new(&self.rgba, 0, 32, self.w as u32, self.h as u32) {
            g.blit(&src, sx as u32, sy as u32, w as u32, h as u32, dx, dy, dw * w / sw, dh * h / sh, 0);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sheets_come_back_as_they_were() {
        let dir = std::env::temp_dir().join(format!("amigo-sheet-{}", std::process::id()));
        for w in [8, 9, 10, 11, 128] {
            let mut s = Sheet::new(w, 16);
            for i in 0..w * 16 {
                s.set(i % w, i / w, (i * 7) as u8);
            }
            s.colours[3] = 0x123456;
            s.disk = Disk::new(dir.join("a.bmp"));
            s.save().unwrap();
            let r = Sheet::open(dir.join("a.bmp")).unwrap();
            assert_eq!((r.w, r.h, &r.px, r.colours), (w, 16, &s.px, s.colours));
        }
        assert!(Bmp::open(b"BM").is_err());
        let mut b = Sheet::new(8, 8).bmp();
        b.truncate(b.len() - 1);
        assert_eq!(Bmp::open(&b).unwrap_err(), "the file ends too early");
        b[14..18].copy_from_slice(&[255; 4]);
        assert!(Bmp::open(&b).is_err());
        std::fs::remove_dir_all(&dir).ok();
    }
}
