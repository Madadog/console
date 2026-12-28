//! Gamepads (gilrs), read into [`HostInput::pad`](crate::frontend::HostInput).
//! Every pad that is plugged in plays the one virtual pad carts have.

use crate::input::*;
use gilrs::{Axis, Button, Gilrs};

/// How far the stick has to go to count as a direction, and how far back to
/// stop being one. Apart, so that a stick held near the edge doesn't flicker.
const STICK_ON: f32 = 0.5;
const STICK_OFF: f32 = 0.35;

/// By place, not by letter: A is the bottom button whatever is printed on it.
const BUTTONS: [(Button, u32); 11] = [
    (Button::DPadLeft, BTN_LEFT),
    (Button::DPadRight, BTN_RIGHT),
    (Button::DPadUp, BTN_UP),
    (Button::DPadDown, BTN_DOWN),
    (Button::South, BTN_A),
    (Button::East, BTN_B),
    (Button::West, BTN_X),
    (Button::North, BTN_Y),
    (Button::Start, BTN_START),
    (Button::Select, BTN_SELECT),
    (Button::Mode, PAD_MENU),
];

pub struct Gamepads {
    /// None if the system has no gamepad support; the keyboard still works.
    gilrs: Option<Gilrs>,
    /// The directions each pad's stick held last time, by pad id.
    sticks: Vec<u32>,
}

impl Gamepads {
    pub fn new() -> Gamepads {
        let gilrs = Gilrs::new().map_err(|e| eprintln!("lumen: {e}; continuing without gamepads")).ok();
        Gamepads { gilrs, sticks: Vec::new() }
    }

    /// The buttons held now on all pads together. Pads report to every
    /// program, so a window that isn't `focused` reads nothing.
    pub fn poll(&mut self, focused: bool) -> u32 {
        let Some(gilrs) = &mut self.gilrs else { return 0 };
        while gilrs.next_event().is_some() {}
        if !focused {
            return 0;
        }
        let mut held = 0;
        for (id, pad) in gilrs.gamepads() {
            let id = usize::from(id);
            if self.sticks.len() <= id {
                self.sticks.resize(id + 1, 0);
            }
            let stick = &mut self.sticks[id];
            *stick = stick_buttons(pad.value(Axis::LeftStickX), pad.value(Axis::LeftStickY), *stick);
            held |= *stick | pad_buttons(|b| pad.is_pressed(b));
        }
        held
    }
}

fn pad_buttons(pressed: impl Fn(Button) -> bool) -> u32 {
    let held = BUTTONS.iter().filter(|(b, _)| pressed(*b)).fold(0, |m, (_, bit)| m | 1 << bit);
    let both = 1 << BTN_START | 1 << BTN_SELECT;
    // Many pads have no menu button, or the system keeps it for itself.
    if held & both == both {
        held & !both | 1 << PAD_MENU
    } else {
        held
    }
}

/// The directions a stick at (x, y) holds, up being positive. `was` is what it
/// held before.
fn stick_buttons(x: f32, y: f32, was: u32) -> u32 {
    [(BTN_LEFT, -x), (BTN_RIGHT, x), (BTN_UP, y), (BTN_DOWN, -y)]
        .iter()
        .filter(|(bit, v)| *v >= if was & 1 << bit != 0 { STICK_OFF } else { STICK_ON })
        .fold(0, |m, (bit, _)| m | 1 << bit)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn held(down: &[Button]) -> u32 {
        pad_buttons(|b| down.contains(&b))
    }

    #[test]
    fn every_button_has_its_place() {
        for (button, name) in [
            (Button::DPadLeft, "LEFT"),
            (Button::DPadRight, "RIGHT"),
            (Button::DPadUp, "UP"),
            (Button::DPadDown, "DOWN"),
            (Button::South, "A"),
            (Button::East, "B"),
            (Button::West, "X"),
            (Button::North, "Y"),
            (Button::Start, "START"),
            (Button::Select, "SELECT"),
        ] {
            assert_eq!(held(&[button]), parse_buttons(name).unwrap(), "{name}");
        }
        assert_eq!(held(&[]), 0);
        assert_eq!(held(&[Button::South, Button::DPadLeft]), 1 << BTN_A | 1 << BTN_LEFT);
        assert_eq!(held(&[Button::RightTrigger, Button::LeftThumb, Button::Unknown]), 0);
    }

    #[test]
    fn the_menu_has_a_button_and_a_pair() {
        assert_eq!(held(&[Button::Mode]), 1 << PAD_MENU);
        assert_eq!(held(&[Button::Start, Button::Select]), 1 << PAD_MENU, "neither reaches the cart");
        assert_eq!(held(&[Button::Start, Button::Select, Button::South]), 1 << PAD_MENU | 1 << BTN_A);
    }

    #[test]
    fn the_stick_is_a_d_pad() {
        assert_eq!(stick_buttons(0.0, 0.0, 0), 0);
        assert_eq!(stick_buttons(-1.0, 0.0, 0), 1 << BTN_LEFT);
        assert_eq!(stick_buttons(1.0, 0.0, 0), 1 << BTN_RIGHT);
        assert_eq!(stick_buttons(0.0, 1.0, 0), 1 << BTN_UP);
        assert_eq!(stick_buttons(0.0, -1.0, 0), 1 << BTN_DOWN);
        assert_eq!(stick_buttons(0.7, 0.7, 0), 1 << BTN_RIGHT | 1 << BTN_UP, "diagonals hold two");
        assert_eq!(stick_buttons(1.0, 0.2, 0), 1 << BTN_RIGHT, "a little off is still straight");
    }

    #[test]
    fn the_stick_does_not_flicker() {
        let right = 1 << BTN_RIGHT;
        assert_eq!(stick_buttons(0.45, 0.0, 0), 0, "not far enough to start");
        assert_eq!(stick_buttons(0.45, 0.0, right), right, "but enough to go on");
        assert_eq!(stick_buttons(0.3, 0.0, right), 0);
        assert_eq!(stick_buttons(-0.45, 0.0, right), 0, "the other way starts afresh");
    }
}
