//! Writes the run down as it goes, a little in every frame, so that it can be
//! gone on with later from about where it was.

use crate::save::*;
use crate::sim::*;
use lumen_sdk::save;

/// Frames between one time and the next, and until the first.
const OFTEN: u32 = 60 * 15;
const SOON: u32 = 60 * 3;
/// Bytes to pack in a frame.
const BIT: usize = 2500;

#[derive(Default)]
pub struct Diary {
    page: Option<Packer>,
    left: u32,
}

impl Diary {
    /// For a run that begins now.
    pub fn new() -> Diary {
        Diary { page: None, left: SOON }
    }

    /// Something has happened that is worth writing down soon.
    pub fn hurry(&mut self) {
        self.left = self.left.min(60);
    }

    /// Another frame of the run went by.
    pub fn tick(&mut self, run: &mut Run, best: &Best, kept: &mut Option<Kept>) {
        self.left = self.left.saturating_sub(1);
        if let Some(p) = &mut self.page {
            if !p.go_on(BIT) {
                save(&self.page.take().unwrap().finish());
            }
        } else if self.left == 0 && run.at_peace() && run.world.jot() {
            let k = Kept::of(run);
            self.page = Some(Packer::new(best, Some(&k)));
            (*kept, self.left) = (Some(k), OFTEN);
        }
    }

    /// Writes all of it at once, on leaving. In the middle of a fight that
    /// isn't kept, what was written last has to do.
    pub fn close(&mut self, run: &mut Run, best: &Best, kept: &mut Option<Kept>) {
        self.page = None;
        if run.at_peace() {
            while !run.world.jot() {}
            *kept = Some(Kept::of(run));
        }
        store(best, kept);
    }
}

/// Writes down everything there is to keep.
pub fn store(best: &Best, kept: &Option<Kept>) {
    save(&pack(best, kept.as_ref()));
}
