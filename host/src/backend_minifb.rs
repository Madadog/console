//! minifb backend: a plain software window. minifb scales on the CPU, so
//! shaders run on the CPU at a small integer scale (see [`crate::post`]).

use crate::frontend::{Caps, Frontend, HostInput};
use crate::input::key;
use crate::post::{self, Shader};
use crate::Args;
use minifb::{Key, MouseButton, MouseMode, Scale, ScaleMode, Window, WindowOptions};
use std::sync::{Arc, Mutex};
use std::time::Instant;

const SHADERS: &[Shader] = &[Shader::Nearest, Shader::Scanlines, Shader::Lcd, Shader::Crt];

fn map_key(k: Key) -> Option<u8> {
    use Key::*;
    let code = match k {
        A => b'A', B => b'B', C => b'C', D => b'D', E => b'E', F => b'F', G => b'G', H => b'H',
        I => b'I', J => b'J', K => b'K', L => b'L', M => b'M', N => b'N', O => b'O', P => b'P',
        Q => b'Q', R => b'R', S => b'S', T => b'T', U => b'U', V => b'V', W => b'W', X => b'X',
        Y => b'Y', Z => b'Z',
        Key0 => b'0', Key1 => b'1', Key2 => b'2', Key3 => b'3', Key4 => b'4',
        Key5 => b'5', Key6 => b'6', Key7 => b'7', Key8 => b'8', Key9 => b'9',
        Space => key::SPACE, Enter | NumPadEnter => key::ENTER, Escape => key::ESCAPE,
        Backspace => key::BACKSPACE, Tab => key::TAB, Delete => key::DELETE,
        Left => key::LEFT, Right => key::RIGHT, Up => key::UP, Down => key::DOWN,
        LeftShift | RightShift => key::SHIFT, LeftCtrl | RightCtrl => key::CTRL,
        LeftAlt | RightAlt => key::ALT, Home => key::HOME, End => key::END,
        PageUp => key::PAGE_UP, PageDown => key::PAGE_DOWN,
        Minus => b'-', Equal => b'=', Comma => b',', Period => b'.', Slash => b'/',
        Semicolon => b';', Apostrophe => b'\'', LeftBracket => b'[', RightBracket => b']',
        Backslash => b'\\', Backquote => key::BACKQUOTE, Pause => key::PAUSE,
        F1 => key::f(1), F2 => key::f(2), F3 => key::f(3), F4 => key::f(4),
        F5 => key::f(5), F6 => key::f(6), F7 => key::f(7), F8 => key::f(8),
        F9 => key::f(9), F10 => key::f(10), F11 => key::f(11), F12 => key::f(12),
        _ => return None,
    };
    Some(code)
}

/// Collects the letters that are typed.
struct Typed(Arc<Mutex<Vec<char>>>);

impl minifb::InputCallback for Typed {
    fn add_char(&mut self, c: u32) {
        self.0.lock().unwrap().extend(char::from_u32(c));
    }
}

pub fn run(a: &Args) -> Result<(), String> {
    let caps = Caps { name: "minifb", shaders: SHADERS, default_shader: Shader::Nearest, fullscreen: false };
    let mut fe = Frontend::new(a, caps)?;
    let mut title = fe.title();
    let mut window = Window::new(
        &title,
        fe.screen_w * fe.window_scale(a),
        fe.screen_h * fe.window_scale(a),
        WindowOptions { resize: true, scale: Scale::X1, scale_mode: ScaleMode::AspectRatioStretch, ..Default::default() },
    )
    .map_err(|e| format!("cannot open window: {e}"))?;
    // The frontend paces frames itself.
    window.set_target_fps(0);
    let typed = Arc::new(Mutex::new(Vec::new()));
    window.set_input_callback(Box::new(Typed(typed.clone())));
    let mut cursor = true;
    let mut out = Vec::new();
    let mut inp = HostInput::default();
    #[cfg(feature = "gamepad")]
    let mut pads = crate::gamepad::Gamepads::new();
    let mut last_pos: Option<(f32, f32)> = None;

    while window.is_open() && !fe.quit {
        let (ww, wh) = window.get_size();
        inp.window = (ww as f32, wh as f32);
        inp.keys = [false; 256];
        for k in window.get_keys() {
            if let Some(code) = map_key(k) {
                inp.keys[code as usize] = true;
            }
        }
        let pos = window.get_mouse_pos(MouseMode::Pass);
        // minifb can't hold the pointer, so motion is always the change in
        // position; a "grabbed" pointer can still leave the window.
        inp.motion = match (pos, last_pos) {
            (Some((x, y)), Some((lx, ly))) => (x - lx, y - ly),
            _ => (0.0, 0.0),
        };
        last_pos = pos;
        inp.mouse = pos.filter(|&(x, y)| x >= 0.0 && y >= 0.0 && x < ww as f32 && y < wh as f32);
        inp.wheel = window.get_scroll_wheel().map(|(_, y)| y.signum() as i32).unwrap_or(0);
        inp.mouse_buttons = [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
            .iter()
            .enumerate()
            .fold(0, |m, (i, b)| m | ((window.get_mouse_down(*b) as u32) << i));

        #[cfg(feature = "gamepad")]
        {
            inp.pad = pads.poll(window.is_active());
        }
        let ctrl = inp.keys[key::CTRL as usize] != inp.keys[key::ALT as usize];
        inp.typed = std::mem::take(&mut *typed.lock().unwrap());
        inp.typed.retain(|c| !c.is_control() && !ctrl);
        fe.tick(&inp, Instant::now());
        if fe.title() != title {
            title = fe.title();
            window.set_title(&title);
        }
        if !window.is_active() {
            fe.release_grab();
        }
        if fe.cursor_visible() != cursor {
            cursor = fe.cursor_visible();
            window.set_cursor_visibility(cursor);
        }

        let (w, h) = (fe.screen_w, fe.screen_h);
        let s = post::cpu_scale(fe.shader(), ww, wh, w, h);
        post::apply(fe.shader(), &fe.screen, w, h, s, &mut out);
        window.update_with_buffer(&out, w * s, h * s).map_err(|e| e.to_string())?;
        std::thread::sleep(fe.until_next_frame());
    }
    Ok(())
}
