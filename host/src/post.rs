//! Screen shaders: how the console's pixels reach the window.
//!
//! The GPU backend runs every shader as GLSL. The minifb backend has no GPU,
//! so it runs CPU versions of the cheap ones at a small integer scale and lets
//! minifb stretch the result to the window.

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Shader {
    /// Square pixels, nearest-neighbour.
    Nearest,
    /// Square pixels with anti-aliased edges, so non-integer scales stay even.
    Sharp,
    /// Dark gaps between rows.
    Scanlines,
    /// A visible pixel grid, like a handheld LCD.
    Lcd,
    /// Curved glass, scanlines, an aperture grille and a vignette.
    Crt,
}

impl Shader {
    pub const ALL: [Shader; 5] = [Shader::Nearest, Shader::Sharp, Shader::Scanlines, Shader::Lcd, Shader::Crt];

    pub fn name(self) -> &'static str {
        match self {
            Shader::Nearest => "nearest",
            Shader::Sharp => "sharp",
            Shader::Scanlines => "scanlines",
            Shader::Lcd => "lcd",
            Shader::Crt => "crt",
        }
    }

    pub fn from_name(s: &str) -> Option<Shader> {
        Shader::ALL.into_iter().find(|sh| sh.name().eq_ignore_ascii_case(s))
    }

}

/// Where a `gw`x`gh` screen sits in a `ww`x`wh` window: the largest
/// aspect-preserving rectangle, centred. Returns (x, y, w, h) in window pixels.
pub fn fit(ww: f32, wh: f32, gw: f32, gh: f32) -> (f32, f32, f32, f32) {
    let (w, h) = if ww * gh <= wh * gw { (ww, gh * ww / gw) } else { (gw * wh / gh, wh) };
    ((ww - w) / 2.0, (wh - h) / 2.0, w, h)
}

/// The integer scale the CPU path renders at for a window of `ww`x`wh`.
#[cfg_attr(not(feature = "minifb"), allow(dead_code))]
pub fn cpu_scale(shader: Shader, ww: usize, wh: usize, gw: usize, gh: usize) -> usize {
    if shader == Shader::Nearest {
        return 1;
    }
    let s = (ww / gw.max(1)).min(wh / gh.max(1));
    // Fewer than 3 output pixels per source pixel cannot show a pattern.
    s.clamp(3, 4)
}

#[inline]
#[cfg_attr(not(feature = "minifb"), allow(dead_code))]
fn scale_rgb(p: u32, f: u32) -> u32 {
    // f is 8.8 fixed point; channels saturate at 255.
    let r = ((((p >> 16) & 0xFF) * f) >> 8).min(255);
    let g = ((((p >> 8) & 0xFF) * f) >> 8).min(255);
    let b = (((p & 0xFF) * f) >> 8).min(255);
    (r << 16) | (g << 8) | b
}

#[inline]
#[cfg_attr(not(feature = "minifb"), allow(dead_code))]
fn mul_rgb(p: u32, m: [u32; 3]) -> u32 {
    let r = ((((p >> 16) & 0xFF) * m[0]) >> 8).min(255);
    let g = ((((p >> 8) & 0xFF) * m[1]) >> 8).min(255);
    let b = (((p & 0xFF) * m[2]) >> 8).min(255);
    (r << 16) | (g << 8) | b
}

#[inline]
#[cfg_attr(not(feature = "minifb"), allow(dead_code))]
fn lerp_rgb(a: u32, b: u32, t: u32) -> u32 {
    // t in 0..=256
    let ch = |s: u32| {
        let (x, y) = ((a >> s) & 0xFF, (b >> s) & 0xFF);
        ((x * (256 - t) + y * t) >> 8) << s
    };
    ch(16) | ch(8) | ch(0)
}

/// Run `shader` on a 0x00RRGGBB `src` of `w`x`h` at integer `scale`, into `out`.
#[cfg_attr(not(feature = "minifb"), allow(dead_code))]
pub fn apply(shader: Shader, src: &[u32], w: usize, h: usize, scale: usize, out: &mut Vec<u32>) {
    let s = scale.max(1);
    let ow = w * s;
    out.clear();
    out.resize(ow * h * s, 0);
    if s == 1 || shader == Shader::Nearest || shader == Shader::Sharp {
        if s == 1 {
            out.copy_from_slice(&src[..w * h]);
        } else {
            for y in 0..h {
                let row = &src[y * w..y * w + w];
                let dst = &mut out[y * s * ow..(y * s + 1) * ow];
                for (x, &p) in row.iter().enumerate() {
                    dst[x * s..x * s + s].fill(p);
                }
                for k in 1..s {
                    out.copy_within(y * s * ow..(y * s + 1) * ow, (y * s + k) * ow);
                }
            }
        }
        return;
    }
    // Per-subrow brightness (8.8), per-subcolumn colour masks.
    let t = |i: usize| (i as f32 + 0.5) / s as f32;
    let rows: Vec<u32> = (0..s)
        .map(|i| match shader {
            Shader::Scanlines => {
                let v = (std::f32::consts::PI * t(i)).sin();
                (256.0 * (0.35 + 0.85 * v * v)) as u32
            }
            Shader::Lcd => {
                if i == s - 1 {
                    180
                } else {
                    268
                }
            }
            _ => {
                let v = (std::f32::consts::PI * t(i)).sin();
                (256.0 * (0.30 + 1.0 * v.powf(1.5))) as u32
            }
        })
        .collect();
    let cols: Vec<[u32; 3]> = (0..s)
        .map(|i| match shader {
            Shader::Lcd if i == s - 1 => [180; 3],
            Shader::Lcd => [268; 3],
            Shader::Crt => match i % 3 {
                0 => [330, 230, 230],
                1 => [230, 330, 230],
                _ => [230, 230, 330],
            },
            _ => [256; 3],
        })
        .collect();
    let crt = shader == Shader::Crt;
    let mut line = vec![0u32; ow];
    for y in 0..h {
        let row = &src[y * w..y * w + w];
        // Build one output row at full brightness; CRT blends towards the
        // next pixel near its right edge to soften the beam horizontally.
        for x in 0..w {
            let p = row[x];
            let next = row[(x + 1).min(w - 1)];
            for k in 0..s {
                let mut q = p;
                if crt && k == s - 1 {
                    q = lerp_rgb(p, next, 64);
                }
                line[x * s + k] = mul_rgb(q, cols[k]);
            }
        }
        for (k, &f) in rows.iter().enumerate() {
            let dst = &mut out[(y * s + k) * ow..(y * s + k + 1) * ow];
            for (d, &p) in dst.iter_mut().zip(&line) {
                *d = scale_rgb(p, f);
            }
        }
    }
}

// ------------------------------------------------------------------ GLSL

/// Vertex shader shared by every screen shader.
#[cfg_attr(not(feature = "gl"), allow(dead_code))]
pub const GL_VERTEX: &str = r#"#version 100
attribute vec2 in_pos;
attribute vec2 in_uv;
varying highp vec2 uv;
void main() {
    gl_Position = vec4(in_pos, 0.0, 1.0);
    uv = in_uv;
}
"#;

#[cfg_attr(not(feature = "gl"), allow(dead_code))]
const GL_HEADER: &str = r#"#version 100
precision highp float;
varying vec2 uv;
uniform sampler2D tex;
uniform vec2 src_size;
uniform vec2 out_size;

// Sharp-bilinear: nearest inside each texel, a one-output-pixel blend at edges.
vec2 sharp_uv(vec2 p) {
    vec2 texel = p * src_size;
    vec2 scale = max(out_size / src_size, vec2(1.0));
    vec2 region = 0.5 - 0.5 / scale;
    vec2 d = fract(texel) - 0.5;
    vec2 f = (d - clamp(d, -region, region)) * scale + 0.5;
    return (floor(texel) + f) / src_size;
}
"#;

/// Fragment shader source for `shader`. The texture is sampled with linear
/// filtering for every shader except `Nearest`.
#[cfg_attr(not(feature = "gl"), allow(dead_code))]
pub fn gl_fragment(shader: Shader) -> String {
    let body = match shader {
        Shader::Nearest => "void main() { gl_FragColor = texture2D(tex, uv); }",
        Shader::Sharp => "void main() { gl_FragColor = texture2D(tex, sharp_uv(uv)); }",
        Shader::Scanlines => {
            r#"
void main() {
    vec2 p = sharp_uv(uv);
    float row = uv.y * src_size.y;
    p.y = (floor(row) + 0.5) / src_size.y;
    vec3 c = texture2D(tex, p).rgb;
    float s = sin(3.14159265 * fract(row));
    float lum = dot(c, vec3(0.3, 0.6, 0.1));
    // Bright rows bloom wider, like a real beam.
    float beam = mix(s * s, sqrt(s), lum * 0.6);
    gl_FragColor = vec4(c * (0.3 + 0.9 * beam), 1.0);
}"#
        }
        Shader::Lcd => {
            r#"
void main() {
    vec2 texel = uv * src_size;
    vec2 cell = fract(texel);
    vec2 px = src_size / out_size;   // one output pixel, in texels
    vec2 edge = smoothstep(vec2(0.0), px * 1.5, cell) * smoothstep(vec2(0.0), px * 1.5, 1.0 - cell);
    float grid = mix(0.62, 1.06, edge.x * edge.y);
    vec3 c = texture2D(tex, (floor(texel) + 0.5) / src_size).rgb;
    // A faint greenish backlight shows through dark pixels.
    c = max(c, vec3(0.03, 0.04, 0.03));
    gl_FragColor = vec4(c * grid, 1.0);
}"#
        }
        Shader::Crt => {
            r#"
vec2 curve(vec2 p) {
    p = p * 2.0 - 1.0;
    p *= 1.0 + vec2(p.y * p.y, p.x * p.x) * vec2(0.035, 0.045);
    return p * 0.5 + 0.5;
}
vec3 to_linear(vec3 c) { return c * c; }
void main() {
    vec2 p = curve(uv);
    if (p.x < 0.0 || p.y < 0.0 || p.x > 1.0 || p.y > 1.0) {
        gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0);
        return;
    }
    float row = p.y * src_size.y;
    float y0 = (floor(row) + 0.5) / src_size.y;
    float dy = fract(row) - 0.5;
    // Two neighbouring scanlines with a Gaussian beam each.
    float y1 = y0 + (dy > 0.0 ? 1.0 : -1.0) / src_size.y;
    vec3 a = to_linear(texture2D(tex, vec2(p.x, y0)).rgb);
    vec3 b = to_linear(texture2D(tex, vec2(p.x, y1)).rgb);
    float wa = exp(-dy * dy * 10.0);
    float wb = exp(-(1.0 - abs(dy)) * (1.0 - abs(dy)) * 10.0);
    vec3 c = a * wa + b * wb;
    // Aperture grille, one RGB triad per three output pixels.
    float m = mod(floor(gl_FragCoord.x), 3.0);
    vec3 mask = m < 1.0 ? vec3(1.0, 0.7, 0.7) : (m < 2.0 ? vec3(0.7, 1.0, 0.7) : vec3(0.7, 0.7, 1.0));
    c *= mask * 1.45;
    vec2 v = p * (1.0 - p);
    c *= pow(v.x * v.y * 16.0, 0.18);
    gl_FragColor = vec4(sqrt(c), 1.0);
}"#
        }
    };
    format!("{GL_HEADER}{body}\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_round_trip() {
        for s in Shader::ALL {
            assert_eq!(Shader::from_name(s.name()), Some(s));
        }
        assert_eq!(Shader::from_name("CRT"), Some(Shader::Crt));
        assert_eq!(Shader::from_name("bogus"), None);
    }

    #[test]
    fn fit_letterboxes() {
        let (x, y, w, h) = fit(1000.0, 400.0, 320.0, 180.0);
        assert_eq!((y, h), (0.0, 400.0));
        assert!((w - 711.111).abs() < 0.01 && (x - 144.444).abs() < 0.01);
        let (x, y, w, h) = fit(640.0, 640.0, 320.0, 180.0);
        assert_eq!((x, w), (0.0, 640.0));
        assert_eq!((y, h), (140.0, 360.0));
    }

    #[test]
    fn cpu_shaders_keep_size_and_darken_gaps() {
        let src = vec![0xFFFFFF; 4 * 2];
        let mut out = Vec::new();
        for sh in Shader::ALL {
            apply(sh, &src, 4, 2, 3, &mut out);
            assert_eq!(out.len(), 12 * 6, "{sh:?}");
        }
        apply(Shader::Scanlines, &src, 4, 2, 4, &mut out);
        let (mid, gap) = (out[16 + 1] & 0xFF, out[0] & 0xFF);
        assert!(mid > gap + 60, "scanline gap {gap} vs middle {mid}");
        apply(Shader::Nearest, &src, 4, 2, 1, &mut out);
        assert_eq!(out, src);
    }
}
