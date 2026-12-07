//! Desktop frontend (minifb): window, keyboard/mouse, hot reload, screenshots.

use crate::cart::{Options, Runtime};
use crate::font;
use crate::input::key;
use crate::Args;
use minifb::{Key, KeyRepeat, MouseButton, MouseMode, Scale, ScaleMode, Window, WindowOptions};
use std::time::{Instant, SystemTime};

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
        Backslash => b'\\', Backquote => b'`',
        F1 => key::F1, F2 => key::F1 + 1, F3 => key::F1 + 2, F4 => key::F1 + 3,
        F6 => key::F1 + 5, F7 => key::F1 + 6, F8 => key::F1 + 7,
        _ => return None,
    };
    Some(code)
}

fn mtime(p: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(p).and_then(|m| m.modified()).ok()
}

pub fn run(a: &Args) -> Result<(), String> {
    let seed = a.seed.unwrap_or_else(|| {
        SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_nanos() as u64).unwrap_or(7)
    });
    let opts = Options { fuel: a.fuel, seed };
    let mut rt = Runtime::load(&a.cart, &opts);
    let (w, h) = (rt.console().gfx.w as usize, rt.console().gfx.h as usize);
    let name = a.cart.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut window = Window::new(
        &format!("Lumen — {name}"),
        w * a.scale,
        h * a.scale,
        WindowOptions { resize: true, scale: Scale::X1, scale_mode: ScaleMode::AspectRatioStretch, ..Default::default() },
    )
    .map_err(|e| format!("cannot open window: {e}"))?;

    let mut buf = Vec::new();
    let mut overlay = false;
    let mut stamp = mtime(&a.cart);
    let mut fps_meter = (Instant::now(), 0u32, 0.0f32);
    let mut cart_ms = 0.0f32;

    while window.is_open() && !rt.console().quit {
        let ctrl = window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl);
        if ctrl && window.is_key_down(Key::Q) {
            break;
        }
        // Hot reload on F5 or when the cart file changes.
        let changed = a.watch && rt.console().frame.is_multiple_of(30) && mtime(&a.cart) != stamp;
        if window.is_key_pressed(Key::F5, KeyRepeat::No) || changed {
            stamp = mtime(&a.cart);
            rt = Runtime::load(&a.cart, &opts);
            eprintln!("lumen: reloaded {}", a.cart.display());
        }
        if window.is_key_pressed(Key::F10, KeyRepeat::No) {
            overlay = !overlay;
        }
        if rt.console().fps_changed {
            let c = rt.console_mut();
            c.fps_changed = false;
            let fps = c.fps as usize;
            window.set_target_fps(fps);
        }

        // Sample input.
        {
            let (gw, gh) = (rt.console().gfx.w, rt.console().gfx.h);
            let (ww, wh) = window.get_size();
            let mouse = window.get_mouse_pos(MouseMode::Pass);
            let wheel = window.get_scroll_wheel().map(|(_, y)| y.signum() as i32).unwrap_or(0);
            let mb = [MouseButton::Left, MouseButton::Right, MouseButton::Middle]
                .iter()
                .enumerate()
                .fold(0u32, |m, (i, b)| m | ((window.get_mouse_down(*b) as u32) << i));
            let keys = window.get_keys();
            let inp = &mut rt.console_mut().input;
            inp.begin_frame();
            inp.keys = [false; 256];
            for k in keys {
                if let Some(code) = map_key(k) {
                    inp.keys[code as usize] = true;
                }
            }
            inp.map_buttons();
            inp.wheel = wheel;
            inp.mouse_buttons = mb;
            if let Some((mx, my)) = mouse {
                // Undo the aspect-preserving letterbox.
                let s = (ww as f32 / gw as f32).min(wh as f32 / gh as f32).max(1e-3);
                let ox = (ww as f32 - gw as f32 * s) / 2.0;
                let oy = (wh as f32 - gh as f32 * s) / 2.0;
                inp.mouse = (((mx - ox) / s).floor() as i32, ((my - oy) / s).floor() as i32);
            }
        }

        let t0 = Instant::now();
        rt.frame();
        cart_ms = cart_ms * 0.9 + t0.elapsed().as_secs_f32() * 100.0;

        if window.is_key_pressed(Key::F12, KeyRepeat::No) {
            let ts = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
            let path = a.cart.with_file_name(format!("{name}-{ts}.png"));
            match crate::shot::save_png(&rt.console().gfx, &path, a.shot_scale.unwrap_or(2)) {
                Ok(()) => eprintln!("lumen: screenshot {}", path.display()),
                Err(e) => eprintln!("lumen: screenshot failed: {e}"),
            }
        }

        let g = &rt.console().gfx;
        let (gw, gh) = (g.w as usize, g.h as usize);
        g.to_rgb(&mut buf);

        fps_meter.1 += 1;
        let el = fps_meter.0.elapsed().as_secs_f32();
        if el >= 0.5 {
            fps_meter = (Instant::now(), 0, fps_meter.1 as f32 / el);
        }
        if overlay {
            let text = format!(
                "{:.0} FPS  {:.1}MS\n{}X{} {}\nFUEL {}K",
                fps_meter.2,
                cart_ms,
                gw,
                gh,
                if g.mode == crate::gfx::ColorMode::Indexed { "IDX" } else { "RGBA" },
                rt.fuel_used() / 1000
            );
            let (tw, th) = font::measure(font::FONT_MICRO, &text);
            for y in 0..(th + 2).min(gh as i32) {
                for x in 0..(tw + 3).min(gw as i32) {
                    buf[y as usize * gw + x as usize] = 0x000000;
                }
            }
            font::draw_overlay(&mut buf, gw, gh, 1, 1, &text, 0x9be564);
        }
        window.update_with_buffer(&buf, gw, gh).map_err(|e| e.to_string())?;
    }
    Ok(())
}
