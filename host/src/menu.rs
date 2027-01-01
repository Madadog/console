//! The pause menu: what Esc opens over a running cart.

use crate::browser::Shot;
use crate::input::{key, Input, BTN_A, BTN_B, BTN_DOWN, BTN_LEFT, BTN_RIGHT, BTN_START, BTN_UP};
use crate::settings::Settings;
use crate::ui::{tone::*, truncate, Ui, H, W};

/// What was chosen.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Choice {
    Resume,
    Restart,
    Save,
    Load,
    /// Volume, screen and fullscreen: a row of the settings.
    Setting(usize),
    Edit,
    List,
    Quit,
}

const ROW: i32 = 17;
const WIDE: i32 = 236;

pub struct Menu {
    pub ui: Ui,
    name: String,
    backdrop: Shot,
    rows: Vec<Choice>,
    sel: usize,
    held: [u32; 4],
}

impl Menu {
    /// `edit` for a cart that the workshop can open, `fill` for a window that
    /// can go fullscreen.
    pub fn new(name: &str, backdrop: Shot, input: Input, edit: bool, fill: bool) -> Menu {
        use Choice::*;
        let mut rows = vec![Resume, Restart, Save, Load, Setting(0), Setting(1)];
        if fill {
            rows.push(Setting(2));
        }
        if edit {
            rows.push(Edit);
        }
        rows.extend([List, Quit]);
        let mut ui = Ui::default();
        ui.input = input;
        ui.input.cursor = true;
        Menu { ui, name: name.to_string(), backdrop, rows, sel: 0, held: [0; 4] }
    }

    /// One frame. `kept` says which slots have a state in them.
    pub fn frame(&mut self, set: &mut Settings, kept: impl Fn(u8) -> bool) -> Option<Choice> {
        let ui = &mut self.ui;
        ui.begin();
        let i = ui.input.clone();
        let mut done = None;
        let mut go = [BTN_UP, BTN_DOWN, BTN_LEFT, BTN_RIGHT].map(|b| i.btn(b));
        for (held, on) in self.held.iter_mut().zip(&mut go) {
            *held = if *on { *held + 1 } else { 0 };
            *on = *held == 1 || *held > 18 && held.is_multiple_of(4);
        }
        let n = self.rows.len();
        self.sel = (self.sel + go[1] as usize + go[0] as usize * (n - 1)) % n;
        let mut by = go[3] as i32 - go[2] as i32;
        let mut chosen = i.btnp(BTN_A) || i.btnp(BTN_START);
        if i.keyp(key::ESCAPE as u32) || i.btnp(BTN_B) {
            done = Some(Choice::Resume);
        }

        ui.gfx.cls(DEEP);
        self.backdrop.draw_fit(&mut ui.gfx, (0, 0, W, H), false);
        ui.dim();
        let tall = n as i32 * ROW + 32;
        let (x, y) = ((W - WIDE) / 2, (H - tall) / 2);
        ui.panel((x - 1, y - 1, WIDE + 2, tall + 2), EDGE);
        ui.panel((x, y, WIDE, tall), PANEL);
        ui.title(x + 10, y + 8, 1, ACCENT, &truncate(&self.name, 26));
        let slot = set.slot;
        for (k, row) in self.rows.iter().enumerate() {
            let r = (x + 6, y + 23 + k as i32 * ROW, WIDE - 12, ROW - 2);
            let on = k == self.sel;
            if on || ui.over(r) {
                ui.panel(r, if on { HILITE } else { EDGE });
            }
            let name = match row {
                Choice::Resume => "Resume",
                Choice::Restart => "Start again",
                Choice::Save => "Save this moment",
                Choice::Load => "Load that moment",
                Choice::Setting(0) => "Volume",
                Choice::Setting(1) => "Screen",
                Choice::Setting(_) => "Fullscreen",
                Choice::Edit => "Open in the workshop",
                Choice::List => "All carts",
                Choice::Quit => "Quit Amigo",
            };
            ui.text(r.0 + 6, r.1 + 4, if on { TEXT } else { SOFT }, name);
            let value = match row {
                Choice::Save | Choice::Load => Some(format!("SLOT {slot}{}", if kept(slot) { "" } else { ", EMPTY" })),
                Choice::Setting(s) => Some(set.value(*s)),
                Choice::Resume => {
                    ui.micro_right(r.0 + r.2 - 6, r.1 + 5, if on { TEXT } else { DIM }, "ESC");
                    None
                }
                Choice::Restart => {
                    ui.micro_right(r.0 + r.2 - 6, r.1 + 5, if on { TEXT } else { DIM }, "F5");
                    None
                }
                _ => None,
            };
            let mut hit = ui.click(r);
            if let Some(v) = value {
                let a = (r.0 + r.2 - 102, r.1 + 1, 100, ROW - 4);
                let step = ui.arrows(a, &v);
                if step != 0 {
                    (by, self.sel) = (step, k);
                }
                hit &= !ui.over(a);
            }
            if hit {
                (self.sel, chosen) = (k, true);
            }
        }

        let row = self.rows[self.sel];
        match row {
            Choice::Save | Choice::Load if by != 0 => {
                let n = crate::frontend::SLOTS as i32;
                set.slot = ((slot as i32 - 1 + by).rem_euclid(n) + 1) as u8;
            }
            Choice::Setting(s) if by != 0 || chosen => {
                set.nudge(s, if by != 0 { by } else { 1 });
            }
            Choice::Setting(_) => {}
            _ if chosen => done = Some(row),
            _ => {}
        }
        done
    }
}
