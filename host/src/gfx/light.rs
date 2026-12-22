//! Light maps: a coarse grid of colours that spreads itself around, for carts
//! to stretch over the screen with `TEX_LINEAR` and multiply blending.

/// Spreads light through a `w` by `h` grid. `light` holds the colour each cell
/// gives off, and gets the colour that reaches it: that of its brightest
/// neighbour times the cell's own `fade`, for each channel. A step across a
/// corner costs a little more. The outermost cells only give.
pub fn spread(light: &mut [[f32; 3]], fade: &[f32], w: usize, h: usize) {
    if w < 3 || h < 3 {
        return;
    }
    let mut step = |i: usize, from: [usize; 4]| {
        let k = [fade[i], fade[i] * (0.65 + 0.35 * fade[i])];
        let mut l = light[i];
        for (n, j) in from.into_iter().enumerate() {
            for (l, near) in l.iter_mut().zip(light[j]) {
                *l = l.max(near * k[n / 2]);
            }
        }
        light[i] = l;
    };
    // Two sweeps, one from each corner, carry light everywhere.
    for y in 1..h - 1 {
        let row = y * w;
        for i in row + 1..row + w - 1 {
            step(i, [i - 1, i - w, i - w - 1, i - w + 1]);
        }
        for i in (row + 1..row + w - 1).rev() {
            step(i, [i + 1, i - w, i - w - 1, i - w + 1]);
        }
    }
    for y in (1..h - 1).rev() {
        let row = y * w;
        for i in (row + 1..row + w - 1).rev() {
            step(i, [i + 1, i + w, i + w + 1, i + w - 1]);
        }
        for i in row + 1..row + w - 1 {
            step(i, [i - 1, i + w, i + w + 1, i + w - 1]);
        }
    }
}

/// A light as an opaque pixel (R, G, B, A bytes), on top of `ambient` (0xRRGGBB).
pub fn pixel(l: [f32; 3], ambient: u32) -> [u8; 4] {
    let c = |i: usize| (l[i] * 255.0 + (ambient >> (16 - i * 8) & 0xFF) as f32).min(255.0) as u8;
    [c(0), c(1), c(2), 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn light_spreads_and_walls_stop_it() {
        let (w, h) = (15, 9);
        let mut light = vec![[0.0; 3]; w * h];
        let mut fade = vec![0.9; w * h];
        // A wall right of the lamp, with a gap at the bottom.
        for y in 0..6 {
            fade[y * w + 9] = 0.0;
        }
        light[4 * w + 5] = [1.0, 0.5, 0.0];
        spread(&mut light, &fade, w, h);
        let at = |x: usize, y: usize| light[y * w + x][0];
        assert!((at(6, 4) - 0.9).abs() < 1e-6 && (at(8, 4) - 0.729).abs() < 1e-6);
        assert!((at(4, 4) - at(6, 4)).abs() < 1e-6 && (at(5, 3) - at(5, 5)).abs() < 1e-6, "the same both ways");
        assert!((light[4 * w + 6][1] - 0.45).abs() < 1e-6 && light[4 * w + 6][2] == 0.0);
        assert_eq!(at(9, 4), 0.0);
        assert!(at(10, 6) > at(10, 3) && at(10, 3) > 0.0, "it comes round through the gap");
        assert_eq!(pixel([0.5, 2.0, 0.0], 0x102030), [143, 255, 48, 255]);
    }
}
