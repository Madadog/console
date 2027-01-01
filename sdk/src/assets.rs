//! The files that Amigo's workshop makes, read while the cart is compiled:
//! sprite sheets (`.bmp`, which paint programs open too) and maps (`.csv`, as
//! Tiled and spreadsheets write them).
//!
//! The console reads them with the same code, so this file only needs `core`.

/// An uncompressed picture of up to 256 colours, as a `.bmp` file holds it.
#[derive(Clone, Copy, Debug)]
pub struct Bmp {
    pub w: i32,
    pub h: i32,
    bpp: usize,
    stride: usize,
    pixels: usize,
    colours: usize,
    count: usize,
    /// Its rows go from the bottom to the top, as they mostly do.
    upward: bool,
}

/// The largest side of a sheet.
pub const MAX_SIDE: i32 = 1024;

const fn le(b: &[u8], at: usize, bytes: usize) -> u32 {
    let mut v = 0;
    let mut i = 0;
    while i < bytes {
        v |= (b[at + i] as u32) << (8 * i);
        i += 1;
    }
    v
}

impl Bmp {
    pub const fn open(b: &[u8]) -> Result<Bmp, &'static str> {
        if b.len() < 54 || b[0] != b'B' || b[1] != b'M' {
            return Err("not a .bmp file");
        }
        let (w, h) = (le(b, 18, 4) as i32, le(b, 22, 4) as i32);
        let upward = h > 0;
        if w <= 0 || w > MAX_SIDE || h == 0 || h > MAX_SIDE || h < -MAX_SIDE {
            return Err("the picture has to be between 1 and 1024 pixels on each side");
        }
        let h = if upward { h } else { -h };
        let bpp = le(b, 28, 2) as usize;
        if !(bpp == 8 || bpp == 4 || bpp == 1) || le(b, 30, 4) != 0 {
            return Err("save the picture with 256 colours or fewer (indexed) and without compression");
        }
        let colours = 14usize.saturating_add(le(b, 14, 4) as usize);
        let stride = (w as usize * bpp).div_ceil(32) * 4;
        let pixels = le(b, 10, 4) as usize;
        let count = match le(b, 46, 4) as usize {
            0 => 1 << bpp,
            n if n < 256 => n,
            _ => 256,
        };
        if colours.saturating_add(count * 4) > b.len() || pixels.saturating_add(stride * h as usize) > b.len() {
            return Err("the file ends too early");
        }
        Ok(Bmp { w, h, bpp, stride, pixels, colours, count, upward })
    }

    /// The palette index at (x, y), counted from the top left.
    pub const fn get(&self, b: &[u8], x: i32, y: i32) -> u8 {
        let row = if self.upward { self.h - 1 - y } else { y } as usize;
        let bit = x as usize * self.bpp;
        let byte = b[self.pixels + row * self.stride + bit / 8];
        ((byte as u32) >> (8 - self.bpp - bit % 8) & ((1 << self.bpp) - 1)) as u8
    }

    /// Colour `i` of the picture's own palette, `0xRRGGBB`.
    pub const fn colour(&self, b: &[u8], i: usize) -> u32 {
        if i < self.count { le(b, self.colours + i * 4, 4) & 0xFF_FFFF } else { 0 }
    }
}

/// How many columns and rows a `.csv` of tile numbers has, or what is wrong.
pub const fn csv_size(b: &[u8]) -> Result<(i32, i32), &'static str> {
    let (mut w, mut h, mut row, mut digits, mut any, mut i) = (0, 0, 0, false, false, 0);
    while i <= b.len() {
        let c = if i < b.len() { b[i] } else { b'\n' };
        match c {
            b'0'..=b'9' => (digits, any) = (true, true),
            b',' | b'\n' => {
                if digits {
                    row += 1;
                } else if c == b',' {
                    return Err("a cell without a number");
                }
                digits = false;
                if c == b'\n' && any {
                    if h > 0 && row != w {
                        return Err("the rows aren't equally long");
                    }
                    (w, row, any) = (row, 0, false);
                    h += 1;
                }
            }
            b'-' | b' ' | b'\r' | b'\t' => {}
            _ => return Err("something that isn't a number"),
        }
        i += 1;
    }
    if h == 0 { Err("the map is empty") } else { Ok((w, h)) }
}

/// The tile numbers of a `.csv`. Tiled's -1, for nothing, becomes 0.
pub const fn csv_tiles<const N: usize>(b: &[u8]) -> [u8; N] {
    let mut out = [0; N];
    let (mut n, mut v, mut digits, mut less, mut i) = (0, 0u32, false, false, 0);
    while i <= b.len() {
        match if i < b.len() { b[i] } else { b',' } {
            c @ b'0'..=b'9' => {
                v = v * 10 + (c - b'0') as u32;
                digits = true;
                assert!(v < 256, "a map can only use tiles 0 to 255");
            }
            b'-' => less = true,
            b',' | b'\n' => {
                if digits && n < N {
                    out[n] = if less { 0 } else { v as u8 };
                    n += 1;
                }
                (v, digits, less) = (0, false, false);
            }
            _ => {}
        }
        i += 1;
    }
    out
}
