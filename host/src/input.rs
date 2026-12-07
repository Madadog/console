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
    /// F1..F8 are 140..147 (F9-F12 are reserved by the host).
    pub const F1: u8 = 140;
}

#[derive(Clone)]
pub struct Input {
    pub buttons: u32,
    pub prev_buttons: u32,
    pub keys: [bool; 256],
    pub prev_keys: [bool; 256],
    pub mouse: (i32, i32),
    pub mouse_buttons: u32,
    pub wheel: i32,
}

impl Default for Input {
    fn default() -> Self {
        Input {
            buttons: 0,
            prev_buttons: 0,
            keys: [false; 256],
            prev_keys: [false; 256],
            mouse: (0, 0),
            mouse_buttons: 0,
            wheel: 0,
        }
    }
}

impl Input {
    /// Call at the start of each frame before writing new state.
    pub fn begin_frame(&mut self) {
        self.prev_buttons = self.buttons;
        self.prev_keys = self.keys;
        self.wheel = 0;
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
