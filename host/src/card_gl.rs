//! The graphics card for carts' 3D, through the OpenGL of the window. It draws
//! into a picture of its own, the size of the cart's screen.
//!
//! miniquad remembers what it told OpenGL last, so everything it could miss is
//! put back in `rest`. `web/site/card.js` does the same in a browser; keep the
//! two alike.

use crate::gfx::card::{Card, Copied, Draw, Vertex, COPIED, FRAGMENT_SHADER, UNIFORMS, VERTEX, VERTEX_SHADER};
use crate::gfx::Blend;
use miniquad::gl::*;
use std::collections::HashMap;
use std::ffi::CString;
use std::ptr::null;

// Not among miniquad's.
const GL_CURRENT_PROGRAM: u32 = 0x8B8D;
const GL_VERTEX_ARRAY_BINDING: u32 = 0x85B5;
const GL_ARRAY_BUFFER_BINDING: u32 = 0x8894;
const GL_TEXTURE_BINDING_2D: u32 = 0x8069;

pub struct GlCard {
    program: u32,
    uniforms: i32,
    /// Where each of `VERTEX` and `COPIED` goes in.
    vertex: Vec<u32>,
    vao: u32,
    copies: u32,
    fbo: u32,
    screen: u32,
    depth: u32,
    size: (i32, i32),
    meshes: HashMap<u32, u32>,
    images: HashMap<u32, u32>,
    /// The mesh the vertex pointers are set to.
    bound: Option<u32>,
    /// What was bound before this frame's 3D, if there was any.
    before: Option<Before>,
}

struct Before {
    fbo: u32,
    program: u32,
    vao: u32,
    buffer: u32,
    texture: u32,
}

fn get(what: u32) -> u32 {
    let mut v = 0;
    unsafe { glGetIntegerv(what, &mut v) };
    v as u32
}

fn compile(kind: u32, code: &str) -> Result<u32, String> {
    unsafe {
        let s = glCreateShader(kind);
        glShaderSource(s, 1, &code.as_ptr().cast(), &(code.len() as i32));
        glCompileShader(s);
        let mut ok = 0;
        glGetShaderiv(s, GL_COMPILE_STATUS, &mut ok);
        if ok != 0 {
            return Ok(s);
        }
        let (mut log, mut n) = (vec![0u8; 4096], 0);
        glGetShaderInfoLog(s, log.len() as i32, &mut n, log.as_mut_ptr().cast());
        Err(String::from_utf8_lossy(&log[..n.clamp(0, 4096) as usize]).trim().to_owned())
    }
}

/// Says where the numbers for a vertex, or a copy, are in the buffer bound now.
fn point(at: &[u32], parts: &[(&str, i32, u32, bool, usize)], stride: usize, each: u32) {
    for (&at, &(_, n, kind, share, offset)) in at.iter().zip(parts) {
        unsafe {
            glEnableVertexAttribArray(at);
            glVertexAttribPointer(at, n, kind, share as u8, stride as i32, offset as *const _);
            glVertexAttribDivisor(at, each);
        }
    }
}

fn send<T>(data: &[T], usage: u32) {
    unsafe { glBufferData(GL_ARRAY_BUFFER, size_of_val(data) as _, data.as_ptr().cast(), usage) }
}

impl GlCard {
    pub fn new() -> Result<GlCard, String> {
        unsafe {
            let program = glCreateProgram();
            for (kind, code) in [(GL_VERTEX_SHADER, VERTEX_SHADER), (GL_FRAGMENT_SHADER, FRAGMENT_SHADER)] {
                glAttachShader(program, compile(kind, code)?);
            }
            glLinkProgram(program);
            let mut ok = 0;
            glGetProgramiv(program, GL_LINK_STATUS, &mut ok);
            if ok == 0 {
                return Err("its shaders don't fit together".into());
            }
            let place = |(name, ..): &(&str, i32, u32, bool, usize)| {
                let name = CString::new(*name).unwrap();
                u32::try_from(glGetAttribLocation(program, name.as_ptr())).map_err(|_| format!("no {name:?} in its shaders"))
            };
            let vertex = VERTEX.iter().map(place).collect::<Result<Vec<_>, _>>()?;
            let copied = COPIED.iter().map(place).collect::<Result<Vec<_>, _>>()?;
            let uniforms = glGetUniformLocation(program, c"u".as_ptr());
            let (mut vao, mut copies, mut fbo) = (0, 0, 0);
            glGenVertexArrays(1, &mut vao);
            glGenBuffers(1, &mut copies);
            glGenFramebuffers(1, &mut fbo);
            let mut c = GlCard {
                program,
                uniforms,
                vertex,
                vao,
                copies,
                fbo,
                screen: 0,
                depth: 0,
                size: (0, 0),
                meshes: HashMap::new(),
                images: HashMap::new(),
                bound: None,
                before: None,
            };
            c.enter();
            glBindBuffer(GL_ARRAY_BUFFER, copies);
            point(&copied, &COPIED, size_of::<Copied>(), 1);
            let fits = c.resize(16, 16);
            c.rest();
            fits.then_some(c).ok_or_else(|| "it can't draw into a picture".into())
        }
    }

    /// Takes the card over from miniquad.
    fn enter(&mut self) {
        if self.before.is_some() {
            return;
        }
        unsafe {
            glActiveTexture(GL_TEXTURE0);
            self.before = Some(Before {
                fbo: get(GL_FRAMEBUFFER_BINDING),
                program: get(GL_CURRENT_PROGRAM),
                vao: get(GL_VERTEX_ARRAY_BINDING),
                buffer: get(GL_ARRAY_BUFFER_BINDING),
                texture: get(GL_TEXTURE_BINDING_2D),
            });
            glBindFramebuffer(GL_FRAMEBUFFER, self.fbo);
            glUseProgram(self.program);
            glBindVertexArray(self.vao);
        }
    }

    /// Makes the picture that is drawn into another size.
    fn resize(&mut self, w: i32, h: i32) -> bool {
        unsafe {
            glDeleteTextures(1, &self.screen);
            glDeleteRenderbuffers(1, &self.depth);
            glGenTextures(1, &mut self.screen);
            glBindTexture(GL_TEXTURE_2D, self.screen);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, w, h, 0, GL_RGBA, GL_UNSIGNED_BYTE, null());
            glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_NEAREST as i32);
            glFramebufferTexture2D(GL_FRAMEBUFFER, GL_COLOR_ATTACHMENT0, GL_TEXTURE_2D, self.screen, 0);
            glGenRenderbuffers(1, &mut self.depth);
            glBindRenderbuffer(GL_RENDERBUFFER, self.depth);
            glRenderbufferStorage(GL_RENDERBUFFER, GL_DEPTH_COMPONENT24, w, h);
            glFramebufferRenderbuffer(GL_FRAMEBUFFER, GL_DEPTH_ATTACHMENT, GL_RENDERBUFFER, self.depth);
            self.size = (w, h);
            glCheckFramebufferStatus(GL_FRAMEBUFFER) == GL_FRAMEBUFFER_COMPLETE
        }
    }
}

impl Card for GlCard {
    fn show(&mut self, w: i32, h: i32, pixels: &[u32]) -> bool {
        self.enter();
        if self.size != (w, h) && !self.resize(w, h) {
            return false;
        }
        unsafe {
            glBindTexture(GL_TEXTURE_2D, self.screen);
            glTexSubImage2D(GL_TEXTURE_2D, 0, 0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_ptr().cast());
        }
        true
    }

    fn take(&mut self, w: i32, h: i32, pixels: &mut [u32]) -> bool {
        assert!(self.size == (w, h) && pixels.len() == (w * h) as usize);
        unsafe { glReadPixels(0, 0, w, h, GL_RGBA, GL_UNSIGNED_BYTE, pixels.as_mut_ptr().cast()) };
        true
    }

    fn clear_depth(&mut self) {
        unsafe {
            glDisable(GL_SCISSOR_TEST);
            glDepthMask(1);
            glClear(GL_DEPTH_BUFFER_BIT);
        }
    }

    fn mesh(&mut self, id: u32, corners: &[Vertex]) {
        let buffer = self.meshes.entry(id).or_insert_with(|| {
            let mut b = 0;
            unsafe { glGenBuffers(1, &mut b) };
            b
        });
        unsafe { glBindBuffer(GL_ARRAY_BUFFER, *buffer) };
        send(corners, GL_DYNAMIC_DRAW);
    }

    fn image(&mut self, id: u32, w: u32, h: u32, rgba: &[u8]) {
        let texture = self.images.entry(id).or_insert_with(|| {
            let mut t = 0;
            unsafe { glGenTextures(1, &mut t) };
            t
        });
        unsafe {
            glBindTexture(GL_TEXTURE_2D, *texture);
            glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA8 as i32, w as i32, h as i32, 0, GL_RGBA, GL_UNSIGNED_BYTE, rgba.as_ptr().cast());
        }
    }

    fn drop_mesh(&mut self, id: u32) {
        if let Some(b) = self.meshes.remove(&id) {
            unsafe { glDeleteBuffers(1, &b) };
            self.bound = None;
        }
    }

    fn drop_image(&mut self, id: u32) {
        if let Some(t) = self.images.remove(&id) {
            unsafe { glDeleteTextures(1, &t) };
        }
    }

    fn draw(&mut self, d: &Draw) {
        let Some(&mesh) = self.meshes.get(&d.mesh) else { return };
        let (x0, y0, x1, y1) = d.clip;
        unsafe {
            if self.bound != Some(d.mesh) {
                glBindBuffer(GL_ARRAY_BUFFER, mesh);
                point(&self.vertex, &VERTEX, size_of::<Vertex>(), 0);
                self.bound = Some(d.mesh);
            }
            glBindBuffer(GL_ARRAY_BUFFER, self.copies);
            send(d.copies, GL_STREAM_DRAW);
            glUniform4fv(self.uniforms, UNIFORMS as i32, d.uniforms.as_ptr().cast());
            if let Some(&t) = self.images.get(&d.image) {
                glBindTexture(GL_TEXTURE_2D, t);
                let filter = if d.linear { GL_LINEAR } else { GL_NEAREST } as i32;
                let wrap = if d.repeat { GL_REPEAT } else { GL_CLAMP_TO_EDGE } as i32;
                for (what, how) in [(GL_TEXTURE_MIN_FILTER, filter), (GL_TEXTURE_MAG_FILTER, filter), (GL_TEXTURE_WRAP_S, wrap), (GL_TEXTURE_WRAP_T, wrap)] {
                    glTexParameteri(GL_TEXTURE_2D, what, how);
                }
            } else {
                // Not the screen, which can't be looked at while it's drawn on.
                glBindTexture(GL_TEXTURE_2D, 0);
            }
            glViewport(0, 0, self.size.0, self.size.1);
            glEnable(GL_SCISSOR_TEST);
            glScissor(x0, y0, x1 - x0, y1 - y0);
            glEnable(GL_DEPTH_TEST);
            glDepthMask(d.keep as u8);
            glDepthFunc(if d.heed { GL_LESS } else { GL_ALWAYS });
            // The picture is upside down, which turns everything about.
            glFrontFace(if d.turned { GL_CCW } else { GL_CW });
            glCullFace(GL_BACK);
            if d.two_sided { glDisable(GL_CULL_FACE) } else { glEnable(GL_CULL_FACE) }
            glEnable(GL_BLEND);
            glBlendEquationSeparate(GL_FUNC_ADD, GL_FUNC_ADD);
            match d.blend {
                Blend::Replace => glBlendFuncSeparate(GL_ONE, GL_ZERO, GL_ONE, GL_ZERO),
                Blend::Alpha => glBlendFuncSeparate(GL_SRC_ALPHA, GL_ONE_MINUS_SRC_ALPHA, GL_ONE, GL_ONE_MINUS_SRC_ALPHA),
                Blend::Add => glBlendFuncSeparate(GL_SRC_ALPHA, GL_ONE, GL_ZERO, GL_ONE),
                Blend::Multiply => glBlendFuncSeparate(GL_DST_COLOR, GL_ZERO, GL_ZERO, GL_ONE),
            }
            glDrawArraysInstanced(GL_TRIANGLES, 0, d.n as i32, d.copies.len() as i32);
        }
    }

    fn rest(&mut self) {
        let Some(b) = self.before.take() else { return };
        unsafe {
            // miniquad thinks that these are off, as it only ever left them so.
            glDisable(GL_BLEND);
            glDisable(GL_CULL_FACE);
            glDisable(GL_DEPTH_TEST);
            glDepthMask(1);
            glBindFramebuffer(GL_FRAMEBUFFER, b.fbo);
            glUseProgram(b.program);
            glBindVertexArray(b.vao);
            glBindBuffer(GL_ARRAY_BUFFER, b.buffer);
            glBindTexture(GL_TEXTURE_2D, b.texture);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gfx::card;
    use crate::gfx::d3::{self, Corner, Mesh, Picture, Place, Shape, Stamp};
    use crate::gfx::{Gfx, Src, Tex, MODE_GL};

    const W: i32 = 240;
    const H: i32 = 136;

    fn looking(at: [f32; 3]) -> d3::Mat4 {
        let (n, f) = (0.1f32, 60.0f32);
        let a = W as f32 / H as f32;
        let (z, w) = ((f + n) / (n - f), 2.0 * f * n / (n - f));
        [1.0 / a, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, z, -1.0, -at[0] / a, -at[1], -at[2] * z + w, at[2]]
    }

    /// Two triangles from (0, 0) to (1, 1), seen from +z.
    fn square(uv: f32, rgba: [u32; 4]) -> Vec<u8> {
        let c = |i: usize| {
            let (x, y) = ([0.0, 1.0, 1.0, 0.0][i], [0.0, 0.0, 1.0, 1.0][i]);
            Corner { at: [x, y, 0.0], uv: (x * uv, (1.0 - y) * uv), rgba: rgba[i] }
        };
        let bytes = |c: Corner| [c.at[0].to_bits(), c.at[1].to_bits(), c.at[2].to_bits(), c.uv.0.to_bits(), c.uv.1.to_bits(), c.rgba];
        [0, 1, 2, 0, 2, 3].into_iter().flat_map(|i| bytes(c(i))).flat_map(u32::to_le_bytes).collect()
    }

    fn cube() -> Shape {
        let mut w = vec![8, 6];
        w.extend((0..24u32).map(|i| if i / 3 >> (i % 3) & 1 == 1 { 1f32 } else { -1.0 }.to_bits()));
        for f in [[1u32, 3, 7, 5], [0, 4, 6, 2], [2, 6, 7, 3], [0, 1, 5, 4], [4, 5, 7, 6], [0, 2, 3, 1]] {
            w.push(4);
            w.extend(f);
        }
        Shape::read(&w).unwrap()
    }

    fn at(p: [f32; 3], turn: f32, size: f32, rgba: u32) -> Place {
        let (s, c) = (turn.sin() * size, turn.cos() * size);
        Place { m: [[c, 0.0, -s], [0.0, size, 0.0], [s, 0.0, c], p], rgba }
    }

    /// Something of everything, one scene for each `which`.
    fn scene(g: &mut Gfx, which: usize) {
        let image: Vec<u8> = (0..16 * 16u32).flat_map(|i| [(i % 16 * 16) as u8, (i / 16 * 16) as u8, 128, if i % 5 == 0 { 0 } else { 255 }]).collect();
        let indexed: Vec<u8> = (0..64).map(|i| (i % 8 + i / 8) as u8).collect();
        let picture = |bpp, w, version| Some(Picture { ptr: 64, bpp, w, h: w, version });
        let plain = square(1.0, [0xFF4040FF, 0x40FF40FF, 0x4040FFFF, 0xFFFFFFFF]);
        let tiled = square(32.0, [!0; 4]);
        g.frame_start();
        g.reset_state();
        g.cls(0x102030FF);
        g.gradient(0, 0, W, H / 2, 0x204080FF, 0x80A0C0FF, true);
        g.d3_view(looking([0.0, 0.0, 4.0]));
        g.d3_ambient(0x404858, 0x302820);
        g.d3_light(3, [0.5, 1.0, 0.7], 0.0, 0xFFF0D0, 0.8);
        let mesh = |ptr, corners: &[u8]| Mesh::new(ptr, (corners.len() / Corner::BYTES) as i32, 7);
        let shape = cube();
        let stamps = |n: i32| (0..n).map(move |i| Stamp { at: [(i % 9 - 4) as f32 * 1.1, (i / 9 - 2) as f32 * 1.1, -2.0 - (i % 4) as f32], size: 0.4, faces: !(i as u32 % 5), rgba: 0x20406080u32.wrapping_mul(i as u32 + 3) | 0xFF });
        let rgba = Src::new(&image, 0, 32, 16, 16).unwrap();
        let tex = |flags| Tex { src: &rgba, x: 0, y: 0, w: 16, h: 16, flags, tint: 0xFFC0FFFF };
        match which {
            0 => g.d3_mesh(&mesh(1, &plain), None, &plain, &[at([-1.0, -1.0, 0.0], 0.0, 2.0, !0), at([0.0, -0.5, -1.0], 0.5, 2.0, 0xFF8080FF)], d3::UNLIT),
            1 => g.d3_shapes(&shape, stamps(45), 0),
            2 => {
                // A lamp, fog, a model that mirrors, and what is far away.
                g.d3_light(0, [0.0, 0.0, 0.0], 6.0, 0xFF8040, 1.5);
                g.d3_fog(0x8090A0, 4.0, 12.0);
                let mut m = [0.0; 16];
                (m[0], m[5], m[10], m[15]) = (-1.0, 1.0, 1.0, 1.0);
                g.d3_model(m);
                g.d3_shapes(&shape, stamps(45), 0);
                g.d3_shapes(&shape, [Stamp { at: [0.0, -90.0, -100.0], size: 80.0, faces: !0, rgba: 0x40A040FF }].into_iter(), 0);
            }
            3..=6 => {
                // Holes, repeated, smoothed, and seen from behind.
                let flags = [0, 16, 8, 8 | 16][which - 3] | d3::TWO_SIDED;
                let t = tex(flags);
                g.d3_image(picture(32, 16, which as u32));
                g.d3_mesh(&mesh(2, &tiled), Some(&Tex { tint: !0, ..t }), &tiled, &[at([-3.0, -1.5, 0.0], 0.0, 3.0, !0), at([3.0, -1.0, 0.0], 3.6, 2.5, 0xC0FFC0FF)], flags);
            }
            7 => {
                // Through the palette, once with a kept image and once without.
                g.pal(3, 9);
                let src = Src::new(&indexed, 0, 8, 8, 8).unwrap();
                let t = Tex { src: &src, x: 0, y: 0, w: 8, h: 8, flags: 0, tint: !0 };
                let c = square(8.0, [!0; 4]);
                g.d3_image(picture(8, 8, 1));
                g.d3_mesh(&mesh(3, &c), Some(&t), &c, &[at([-3.0, -1.0, 0.0], 0.3, 2.5, !0)], 0);
                g.d3_model([1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.5, -1.0, 0.0, 1.0]);
                g.d3_tris(Some(&Tex { tint: 0xFFFF80FF, ..t }), c.chunks_exact(Corner::BYTES).map(Corner::read), 0);
            }
            8..=11 => {
                // Every way to blend, over 2D, with 2D in between and after.
                g.d3_shapes(&shape, stamps(20), 0);
                g.settle();
                g.circfill(W / 2, H / 2, 30, 0x20C0E0FF);
                g.set_blend(which as i32 - 8);
                g.clip(20, 10, 180, 100);
                let see = square(1.0, [0xFF404080, 0x40FF40C0, 0x4040FF40, 0xFFFFFFFF]);
                g.d3_mesh(&mesh(4, &see), None, &see, &[at([-2.0, -1.0, 0.0], 0.0, 2.0, !0), at([-0.5, -1.0, 0.2], 0.0, 2.0, 0xFFFFFF80)], d3::GHOST | d3::UNLIT);
                g.settle();
                g.rectfill(100, 5, 60, 60, 0xFFFFFF60);
                g.d3_shapes(&shape, [Stamp { at: [1.5, 0.0, -9.0], size: 1.0, faces: !0, rgba: 0xE0E020FF }].into_iter(), d3::ON_TOP);
            }
            12 => {
                // Half of it by daylight.
                g.d3_light(0, [0.0, 0.0, 0.0], 6.0, 0xFF8040, 1.5);
                let dim = square(1.0, [0xFF404000, 0x40FF4080, 0x4040FFFF, 0xFFFFFFFF]);
                g.d3_mesh(&mesh(5, &dim), None, &dim, &[at([-2.0, -1.0, 0.0], 0.0, 2.0, !0), at([-0.5, -1.0, 0.2], 0.4, 2.0, 0xFFFFFF80)], d3::DAYLIT);
            }
            _ => {
                // Right through the near plane.
                g.d3_shapes(&shape, [Stamp { at: [0.6, -1.2, 4.0], size: 1.0, faces: !0, rgba: 0xC08040FF }].into_iter(), d3::UNLIT);
            }
        }
    }

    fn drawn(g: &mut Gfx, which: usize) -> Vec<u32> {
        scene(g, which);
        g.settle();
        (0..W * H).map(|i| g.pget(i % W, i / W)).collect()
    }

    struct Check;
    impl miniquad::EventHandler for Check {
        fn update(&mut self) {}
        fn draw(&mut self) {}
    }

    /// Needs a screen and OpenGL 3: `xvfb-run cargo test on_the_card -- --ignored`.
    #[test]
    #[ignore]
    fn it_looks_the_same_on_the_card() {
        let conf = miniquad::conf::Conf { window_width: 64, window_height: 64, ..Default::default() };
        miniquad::start(conf, || {
            let ctx = miniquad::window::new_rendering_backend();
            println!("{}", ctx.info().gl_version_string);
            let mut soft = Gfx::new(W, H, crate::gfx::ColorMode::Rgba);
            let software: Vec<_> = (0..14).map(|i| drawn(&mut soft, i)).collect();
            let mut g = Gfx::new(16, 16, crate::gfx::ColorMode::Rgba);
            g.set_mode_number(W, H, MODE_GL).unwrap();
            // Without a card first: then it is the very same.
            assert!((0..14).all(|i| drawn(&mut g, i) == software[i]));
            let looks: Vec<_> = (0..14).map(|i| { drawn(&mut g, i); g.look() }).collect();
            card::plug_in(Box::new(GlCard::new().unwrap()));
            let mut bad = Vec::new();
            for round in 0..2 {
                for (i, want) in software.iter().enumerate() {
                    let got = drawn(&mut g, i);
                    assert_eq!(g.look(), looks[i], "the tally of {i}");
                    let off = |a: &u32, b: &u32| (0..4).map(|k| (a >> (k * 8) & 255).abs_diff(b >> (k * 8) & 255)).max().unwrap();
                    let far = got.iter().zip(want).filter(|(a, b)| off(a, b) > 24).count();
                    let near = got.iter().zip(want).filter(|(a, b)| off(a, b) > 3).count();
                    println!("round {round} scene {i}: {near} pixels off by more than 3, {far} by more than 24, of {}", want.len());
                    if let Some(dir) = std::env::var_os("CARD_SHOTS").filter(|_| round == 0) {
                        std::fs::create_dir_all(&dir).unwrap();
                        let dir = std::path::Path::new(&dir);
                        crate::shot::save_png(&g, &dir.join(format!("{i}-card.png")), 1).unwrap();
                        drawn(&mut soft, i);
                        crate::shot::save_png(&soft, &dir.join(format!("{i}-soft.png")), 1).unwrap();
                    }
                    if far > want.len() / 50 {
                        bad.push(i);
                    }
                    while unsafe { glGetError() } != GL_NO_ERROR {
                        bad.push(100 + i);
                    }
                    card::rest();
                }
            }
            println!("bad: {bad:?}");
            std::process::exit(if bad.is_empty() { 0 } else { 1 });
            #[allow(unreachable_code)]
            Box::new(Check)
        });
    }
}
