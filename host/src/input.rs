//! Controller, keyboard and mouse state, sampled once per frame.

pub const BTN_LEFT: u32 = 0;
pub const BTN_RIGHT: u32 = 1;
pub const BTN_UP: u32 = 2;
pub const BTN_DOWN: u32 = 3;
pub const BTN_A: u32 = 4;
pub const BTN_B: u32 = 5;
pub const BTN_X: u32 = 6;
pub const BTN_Y: u32 = 7;
pub const BTN_START: u32 = 8;
pub const BTN_SELECT: u32 = 9;

/// A gamepad's menu button. The host reads it as Esc; carts never see the bit.
pub const PAD_MENU: u32 = 10;
/// The buttons that carts do see.
pub const PAD_MASK: u32 = (1 << BUTTON_NAMES.len()) - 1;

pub const BUTTON_NAMES: [&str; 10] = ["LEFT", "RIGHT", "UP", "DOWN", "A", "B", "X", "Y", "START", "SELECT"];

/// Key codes exposed to carts: printable keys use their uppercase ASCII code.
pub mod key {
    pub const BACKSPACE: u8 = 8;
    pub const TAB: u8 = 9;
    pub const ENTER: u8 = 13;
    pub const ESCAPE: u8 = 27;
    pub const SPACE: u8 = 32;
    pub const LEFT: u8 = 128;
    pub const RIGHT: u8 = 129;
    pub const UP: u8 = 130;
    pub const DOWN: u8 = 131;
    pub const SHIFT: u8 = 132;
    pub const CTRL: u8 = 133;
    pub const ALT: u8 = 134;
    pub const DELETE: u8 = 135;
    pub const HOME: u8 = 136;
    pub const END: u8 = 137;
    pub const PAGE_UP: u8 = 138;
    pub const PAGE_DOWN: u8 = 139;
    /// F1..F12 are 140..151. Carts only see F1-F4: F5-F12 drive the host.
    pub const F1: u8 = 140;
    pub const PAUSE: u8 = 152;
    pub const BACKQUOTE: u8 = b'`';

    /// The function key `n` (1-based).
    pub const fn f(n: u8) -> u8 {
        F1 + n - 1
    }
}

/// Mouse button bits, as returned by `mouse_buttons`.
pub const MOUSE_LEFT: u32 = 1;
pub const MOUSE_RIGHT: u32 = 2;
pub const MOUSE_MIDDLE: u32 = 4;

#[derive(Clone)]
pub struct Input {
    /// Letters typed this frame, as the keyboard's layout has them. Only the
    /// console's own screens read these; carts read keys.
    pub typed: Vec<char>,
    pub buttons: u32,
    pub prev_buttons: u32,
    pub keys: [bool; 256],
    pub prev_keys: [bool; 256],
    pub mouse: (i32, i32),
    pub mouse_buttons: u32,
    pub prev_mouse_buttons: u32,
    /// Whether the pointer is over the screen (false before it first moves there).
    pub mouse_inside: bool,
    pub wheel: i32,
    /// Set by the cart: show the host's pointer over the screen.
    pub cursor: bool,
    /// Set by the cart: hold the pointer in the window and report only motion.
    /// The host clears it when the player takes the pointer back (Esc).
    pub grab: bool,
    /// Pointer motion this frame. Windowed: in host pixels (raw device
    /// motion while grabbed), so it doesn't depend on the window's size.
    pub motion: (f32, f32),
}

impl Default for Input {
    fn default() -> Self {
        Input {
            typed: Vec::new(),
            buttons: 0,
            prev_buttons: 0,
            keys: [false; 256],
            prev_keys: [false; 256],
            mouse: (0, 0),
            mouse_buttons: 0,
            prev_mouse_buttons: 0,
            mouse_inside: false,
            wheel: 0,
            cursor: true,
            grab: false,
            motion: (0.0, 0.0),
        }
    }
}

impl Input {
    /// Call at the start of each frame before writing new state.
    pub fn begin_frame(&mut self) {
        self.prev_buttons = self.buttons;
        self.prev_keys = self.keys;
        self.prev_mouse_buttons = self.mouse_buttons;
        self.wheel = 0;
        self.typed.clear();
        self.motion = (0.0, 0.0);
    }

    pub fn btn(&self, i: u32) -> bool {
        i < 32 && self.buttons & (1 << i) != 0
    }

    pub fn btnp(&self, i: u32) -> bool {
        i < 32 && self.buttons & (1 << i) != 0 && self.prev_buttons & (1 << i) == 0
    }

    pub fn key(&self, k: u32) -> bool {
        k < 256 && self.keys[k as usize]
    }

    pub fn keyp(&self, k: u32) -> bool {
        k < 256 && self.keys[k as usize] && !self.prev_keys[k as usize]
    }

    /// Mouse buttons that went down this frame.
    pub fn mouse_pressed(&self) -> u32 {
        self.mouse_buttons & !self.prev_mouse_buttons
    }

    /// Mouse buttons that went up this frame.
    pub fn mouse_released(&self) -> u32 {
        !self.mouse_buttons & self.prev_mouse_buttons
    }

    /// Derive the virtual controller from the keyboard.
    pub fn map_buttons(&mut self) {
        let k = |c: u8| self.keys[c as usize];
        let mut b = 0;
        let mut set = |bit: u32, on: bool| {
            if on {
                b |= 1 << bit
            }
        };
        set(BTN_LEFT, k(key::LEFT));
        set(BTN_RIGHT, k(key::RIGHT));
        set(BTN_UP, k(key::UP));
        set(BTN_DOWN, k(key::DOWN));
        set(BTN_A, k(b'Z') || k(key::SPACE));
        set(BTN_B, k(b'X'));
        set(BTN_X, k(b'A'));
        set(BTN_Y, k(b'S'));
        set(BTN_START, k(key::ENTER));
        set(BTN_SELECT, k(key::TAB));
        self.buttons = b;
    }
}

/// Parse "L", "LR", "L,M" (left/right/middle) into mouse button bits.
pub fn parse_mouse_buttons(s: &str) -> Result<u32, String> {
    let mut m = 0;
    for c in s.chars().filter(|c| *c != ',') {
        m |= match c.to_ascii_uppercase() {
            'L' => MOUSE_LEFT,
            'R' => MOUSE_RIGHT,
            'M' => MOUSE_MIDDLE,
            _ => return Err(format!("unknown mouse button '{c}' (expected L, R or M)")),
        };
    }
    Ok(m)
}

/// Parse "A,RIGHT,START" into a button mask (used by `--hold`).
pub fn parse_buttons(s: &str) -> Result<u32, String> {
    let mut mask = 0;
    for name in s.split(',').map(str::trim).filter(|n| !n.is_empty()) {
        let i = BUTTON_NAMES
            .iter()
            .position(|b| b.eq_ignore_ascii_case(name))
            .ok_or_else(|| format!("unknown button '{name}' (expected one of {})", BUTTON_NAMES.join(", ")))?;
        mask |= 1 << i;
    }
    Ok(mask)
}
