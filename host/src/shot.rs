//! PNG screenshots.

use crate::gfx::Gfx;
use std::path::Path;

pub fn save_png(g: &Gfx, path: &Path, scale: u32) -> Result<(), String> {
    let mut rgb = Vec::new();
    g.to_rgb(&mut rgb);
    save_rgb(&rgb, g.w as u32, g.h as u32, path, scale)
}

/// Saves a picture of 0x00RRGGBB pixels.
pub fn save_rgb(rgb: &[u32], w: u32, h: u32, path: &Path, scale: u32) -> Result<(), String> {
    let (ow, oh) = (w * scale, h * scale);
    let mut bytes = Vec::with_capacity((ow * oh * 3) as usize);
    for y in 0..oh {
        for x in 0..ow {
            let p = rgb[((y / scale) * w + x / scale) as usize];
            bytes.extend_from_slice(&[(p >> 16) as u8, (p >> 8) as u8, p as u8]);
        }
    }
    let file = std::fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut enc = png::Encoder::new(std::io::BufWriter::new(file), ow, oh);
    enc.set_color(png::ColorType::Rgb);
    enc.set_depth(png::BitDepth::Eight);
    let mut writer = enc.write_header().map_err(|e| e.to_string())?;
    writer.write_image_data(&bytes).map_err(|e| e.to_string())?;
    Ok(())
}
