//! OpenGL backend (miniquad): the screen is uploaded as a texture and drawn
//! as one letterboxed quad through a GLSL shader, so scaling to any window
//! size or fullscreen costs the CPU nothing.

use crate::card_gl::GlCard;
use crate::frontend::{Caps, Frontend, HostInput};
use crate::gfx::card;
use crate::input::key;
use crate::post::{self, Shader};
use crate::Args;
use miniquad::*;
use std::time::Instant;

fn map_key(k: KeyCode) -> Option<u8> {
    use KeyCode::*;
    let code = match k {
        A => b'A', B => b'B', C => b'C', D => b'D', E => b'E', F => b'F', G => b'G', H => b'H',
        I => b'I', J => b'J', K => b'K', L => b'L', M => b'M', N => b'N', O => b'O', P => b'P',
        Q => b'Q', R => b'R', S => b'S', T => b'T', U => b'U', V => b'V', W => b'W', X => b'X',
        Y => b'Y', Z => b'Z',
        Key0 | Kp0 => b'0', Key1 | Kp1 => b'1', Key2 | Kp2 => b'2', Key3 | Kp3 => b'3', Key4 | Kp4 => b'4',
        Key5 | Kp5 => b'5', Key6 | Kp6 => b'6', Key7 | Kp7 => b'7', Key8 | Kp8 => b'8', Key9 | Kp9 => b'9',
        Space => key::SPACE, Enter | KpEnter => key::ENTER, Escape => key::ESCAPE,
        Backspace => key::BACKSPACE, Tab => key::TAB, Delete => key::DELETE,
        Left => key::LEFT, Right => key::RIGHT, Up => key::UP, Down => key::DOWN,
        LeftShift | RightShift => key::SHIFT, LeftControl | RightControl => key::CTRL,
        LeftAlt | RightAlt => key::ALT, Home => key::HOME, End => key::END,
        PageUp => key::PAGE_UP, PageDown => key::PAGE_DOWN,
        Minus | KpSubtract => b'-', Equal => b'=', Comma => b',', Period | KpDecimal => b'.',
        Slash | KpDivide => b'/', Semicolon => b';', Apostrophe => b'\'', LeftBracket => b'[',
        RightBracket => b']', Backslash => b'\\', GraveAccent => key::BACKQUOTE, Pause => key::PAUSE,
        F1 => key::f(1), F2 => key::f(2), F3 => key::f(3), F4 => key::f(4),
        F5 => key::f(5), F6 => key::f(6), F7 => key::f(7), F8 => key::f(8),
        F9 => key::f(9), F10 => key::f(10), F11 => key::f(11), F12 => key::f(12),
        _ => return None,
    };
    Some(code)
}

#[repr(C)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
}

#[repr(C)]
struct Uniforms {
    src_size: (f32, f32),
    out_size: (f32, f32),
}

struct Stage {
    fe: Frontend,
    ctx: Box<dyn RenderingBackend>,
    pipelines: Vec<(Shader, Pipeline)>,
    bindings: Bindings,
    tex_size: (usize, usize),
    filter: FilterMode,
    rgba: Vec<u8>,
    inp: HostInput,
    #[cfg(feature = "gamepad")]
    pads: crate::gamepad::Gamepads,
    #[cfg(feature = "gamepad")]
    focused: bool,
    fullscreen: bool,
    cursor: bool,
    /// The pointer is held in the window; motion comes from raw device events.
    grabbed: bool,
    last_pos: Option<(f32, f32)>,
}

impl Stage {
    fn new(fe: Frontend) -> Stage {
        let mut ctx = window::new_rendering_backend();
        #[rustfmt::skip]
        let verts = [
            Vertex { pos: [-1.0, -1.0], uv: [0.0, 1.0] },
            Vertex { pos: [ 1.0, -1.0], uv: [1.0, 1.0] },
            Vertex { pos: [ 1.0,  1.0], uv: [1.0, 0.0] },
            Vertex { pos: [-1.0,  1.0], uv: [0.0, 0.0] },
        ];
        let vb = ctx.new_buffer(BufferType::VertexBuffer, BufferUsage::Immutable, BufferSource::slice(&verts));
        let ib = ctx.new_buffer(BufferType::IndexBuffer, BufferUsage::Immutable, BufferSource::slice(&[0u16, 1, 2, 0, 2, 3]));
        let tex = ctx.new_texture_from_rgba8(1, 1, &[0, 0, 0, 255]);
        let meta = ShaderMeta {
            images: vec!["tex".to_string()],
            uniforms: UniformBlockLayout {
                uniforms: vec![
                    UniformDesc::new("src_size", UniformType::Float2),
                    UniformDesc::new("out_size", UniformType::Float2),
                ],
            },
        };
        let mut pipelines = Vec::new();
        for sh in Shader::ALL {
            let frag = post::gl_fragment(sh);
            match ctx.new_shader(ShaderSource::Glsl { vertex: post::GL_VERTEX, fragment: &frag }, meta.clone()) {
                Ok(id) => {
                    let p = ctx.new_pipeline(
                        &[BufferLayout::default()],
                        &[VertexAttribute::new("in_pos", VertexFormat::Float2), VertexAttribute::new("in_uv", VertexFormat::Float2)],
                        id,
                        PipelineParams::default(),
                    );
                    pipelines.push((sh, p));
                }
                Err(e) => eprintln!("amigo: {} shader failed to compile: {e:?}", sh.name()),
            }
        }
        // Without instancing the console draws the 3D itself, as it does anyway
        // for carts that don't ask for the card.
        if !ctx.info().features.instancing {
            eprintln!("amigo: this OpenGL is too old for carts' 3D, which is drawn without it");
        } else {
            match GlCard::new() {
                Ok(c) => card::plug_in(Box::new(c)),
                Err(e) => eprintln!("amigo: carts' 3D is drawn without the graphics card: {e}"),
            }
        }
        let bindings = Bindings { vertex_buffers: vec![vb], index_buffer: ib, images: vec![tex] };
        Stage {
            fe,
            ctx,
            pipelines,
            bindings,
            tex_size: (1, 1),
            filter: FilterMode::Nearest,
            rgba: Vec::new(),
            inp: HostInput::default(),
            #[cfg(feature = "gamepad")]
            pads: crate::gamepad::Gamepads::new(),
            #[cfg(feature = "gamepad")]
            focused: true,
            fullscreen: false,
            cursor: true,
            grabbed: false,
            last_pos: None,
        }
    }

    fn set_key(&mut self, k: KeyCode, down: bool) {
        if let Some(c) = map_key(k) {
            self.inp.keys[c as usize] = down;
        }
    }

    fn set_button(&mut self, b: MouseButton, down: bool) {
        let bit = match b {
            MouseButton::Left => 1,
            MouseButton::Right => 2,
            MouseButton::Middle => 4,
            MouseButton::Unknown => 0,
        };
        if down {
            self.inp.mouse_buttons |= bit;
        } else {
            self.inp.mouse_buttons &= !bit;
        }
    }

    fn upload(&mut self) {
        let (w, h) = (self.fe.screen_w, self.fe.screen_h);
        self.rgba.resize(w * h * 4, 255);
        for (d, &p) in self.rgba.chunks_exact_mut(4).zip(&self.fe.screen) {
            d[0] = (p >> 16) as u8;
            d[1] = (p >> 8) as u8;
            d[2] = p as u8;
        }
        let tex = self.bindings.images[0];
        if self.tex_size != (w, h) {
            self.ctx.delete_texture(tex);
            let t = self.ctx.new_texture_from_rgba8(w as u16, h as u16, &self.rgba);
            self.ctx.texture_set_wrap(t, TextureWrap::Clamp, TextureWrap::Clamp);
            self.bindings.images[0] = t;
            self.tex_size = (w, h);
            self.filter = FilterMode::Nearest;
            self.ctx.texture_set_filter(t, self.filter, MipmapFilterMode::None);
        } else {
            self.ctx.texture_update(tex, &self.rgba);
        }
        let want = if self.fe.shader() == Shader::Nearest { FilterMode::Nearest } else { FilterMode::Linear };
        if want != self.filter {
            self.filter = want;
            self.ctx.texture_set_filter(self.bindings.images[0], want, MipmapFilterMode::None);
        }
    }
}

impl EventHandler for Stage {
    fn update(&mut self) {
        self.inp.window = window::screen_size();
        #[cfg(feature = "gamepad")]
        {
            self.inp.pad = self.pads.poll(self.focused);
        }
        self.fe.tick(&self.inp, Instant::now());
        card::rest();
        self.inp.wheel = 0;
        self.inp.typed.clear();
        self.inp.motion = (0.0, 0.0);
        if self.fe.quit {
            window::order_quit();
        }
        if self.fe.fullscreen() != self.fullscreen {
            self.fullscreen = self.fe.fullscreen();
            window::set_fullscreen(self.fullscreen);
        }
        let grab = self.fe.grab_active();
        if grab != self.grabbed {
            self.grabbed = grab;
            window::set_cursor_grab(grab);
        }
        let cursor = !grab && (self.fe.cursor_visible() || !self.fe.shell.input_mut().mouse_inside);
        if cursor != self.cursor {
            self.cursor = cursor;
            window::show_mouse(cursor);
        }
        // Without vsync (or on a fast display) don't spin: wait for the next frame.
        let wait = self.fe.until_next_frame();
        if wait > std::time::Duration::from_millis(2) {
            std::thread::sleep(wait - std::time::Duration::from_millis(1));
        }
    }

    fn draw(&mut self) {
        self.upload();
        let (ww, wh) = window::screen_size();
        let (gw, gh) = (self.fe.screen_w as f32, self.fe.screen_h as f32);
        let (x, y, w, h) = post::fit(ww, wh, gw, gh);
        // Snap to whole pixels so the sharp/nearest shaders stay even.
        let (x, y, w, h) = (x.round() as i32, y.round() as i32, w.round() as i32, h.round() as i32);
        self.ctx.begin_default_pass(PassAction::clear_color(0.0, 0.0, 0.0, 1.0));
        // GL's viewport origin is bottom-left.
        self.ctx.apply_viewport(x, wh as i32 - y - h, w, h);
        let shader = self.fe.shader();
        let pipe = self.pipelines.iter().find(|(s, _)| *s == shader).or(self.pipelines.first()).map(|(_, p)| *p);
        if let Some(p) = pipe {
            self.ctx.apply_pipeline(&p);
            self.ctx.apply_bindings(&self.bindings);
            self.ctx.apply_uniforms(UniformsSource::table(&Uniforms { src_size: (gw, gh), out_size: (w as f32, h as f32) }));
            self.ctx.draw(0, 6, 1);
        }
        self.ctx.end_render_pass();
        self.ctx.commit_frame();
    }

    fn mouse_motion_event(&mut self, x: f32, y: f32) {
        if let (Some((lx, ly)), false) = (self.last_pos, self.grabbed) {
            self.inp.motion.0 += x - lx;
            self.inp.motion.1 += y - ly;
        }
        self.last_pos = Some((x, y));
        self.inp.mouse = Some((x, y));
    }

    fn raw_mouse_motion(&mut self, dx: f32, dy: f32) {
        // Raw motion arrives even when the window is in the background, so
        // only count it while the pointer is ours.
        if self.grabbed {
            self.inp.motion.0 += dx;
            self.inp.motion.1 += dy;
        }
    }

    fn mouse_wheel_event(&mut self, _x: f32, y: f32) {
        if y != 0.0 {
            self.inp.wheel += y.signum() as i32;
        }
    }

    fn mouse_button_down_event(&mut self, b: MouseButton, x: f32, y: f32) {
        self.inp.mouse = Some((x, y));
        self.set_button(b, true);
    }

    fn mouse_button_up_event(&mut self, b: MouseButton, x: f32, y: f32) {
        self.inp.mouse = Some((x, y));
        self.set_button(b, false);
    }

    fn key_down_event(&mut self, k: KeyCode, _mods: KeyMods, _repeat: bool) {
        self.set_key(k, true);
    }

    fn char_event(&mut self, c: char, m: KeyMods, _repeat: bool) {
        // Ctrl with a letter is a command, but AltGr arrives as both.
        if !c.is_control() && (m.ctrl == m.alt) && !m.logo {
            self.inp.typed.push(c);
        }
    }

    fn key_up_event(&mut self, k: KeyCode, _mods: KeyMods) {
        self.set_key(k, false);
    }

    fn window_minimized_event(&mut self) {
        // Keys released while the window is away never send key-up.
        self.inp.keys = [false; 256];
        self.inp.mouse_buttons = 0;
        self.fe.release_grab();
        // On macOS this also comes when the window is moved, with nothing to
        // say that it's back, so there pads are read in the background too.
        #[cfg(feature = "gamepad")]
        {
            self.focused = cfg!(target_os = "macos");
        }
    }

    #[cfg(feature = "gamepad")]
    fn window_restored_event(&mut self) {
        self.focused = true;
    }
}

pub fn run(a: &Args) -> Result<(), String> {
    let caps = Caps { name: "gl", shaders: &Shader::ALL, default_shader: Shader::Sharp, fullscreen: true };
    let fe = Frontend::new(a, caps)?;
    crate::ui::SYSTEM.set((window::clipboard_get, window::clipboard_set)).ok();
    let conf = conf::Conf {
        window_title: fe.title(),
        window_width: (fe.screen_w * fe.window_scale(a)) as i32,
        window_height: (fe.screen_h * fe.window_scale(a)) as i32,
        window_resizable: true,
        ..Default::default()
    };
    miniquad::start(conf, move || Box::new(Stage::new(fe)));
    Ok(())
}
