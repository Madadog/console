//! Writes the run down as it goes, a little in every frame, so that it can be
//! gone on with later from about where it was.

use crate::save::*;
use crate::sim::*;
use lumen_sdk::save;

/// Frames between one time and the next, and until the first.
const OFTEN: u32 = 60 * 15;
const SOON: u32 = 60 * 3;
/// Bytes to pack in a frame: of a game, and when there is nothing else to do.
const BIT: usize = 2500;
pub const LOT: usize = 12_000;
/// Chunks to look at in a frame, on leaving.
const LOOKS: usize = 6;

#[derive(Default)]
pub struct Diary {
    page: Option<Packer>,
    left: u32,
    /// Whether this is the last time.
    closing: bool,
}

impl Diary {
    /// For a run that begins now.
    pub fn new() -> Diary {
        Diary { left: SOON, ..Diary::default() }
    }

    /// Something has happened that is worth writing down soon.
    pub fn hurry(&mut self) {
        self.left = self.left.min(60);
    }

    /// Another frame of the run went by.
    pub fn tick(&mut self, run: &mut Run, best: &Best, kept: &mut Option<Filed>) {
        self.left = self.left.saturating_sub(1);
        if self.page.is_some() {
            self.pack(BIT, best, kept);
        } else if self.left == 0 && run.at_peace() && run.world.jot() {
            self.page = Some(Packer::new(Kept::of(run)));
            self.left = OFTEN;
        }
    }

    /// Goes on with the page. `true` once it is on file.
    fn pack(&mut self, bytes: usize, best: &Best, kept: &mut Option<Filed>) -> bool {
        if self.page.as_mut().is_some_and(|p| p.go_on(bytes)) {
            return false;
        }
        *kept = self.page.take().map(Packer::finish);
        store(best, kept);
        true
    }

    /// Writes all of it, on leaving: a frame's worth, while the run stands
    /// still. `true` once that is done. In the middle of a fight that isn't
    /// kept, what was written last has to do.
    pub fn close(&mut self, run: &mut Run, best: &Best, kept: &mut Option<Filed>) -> bool {
        if !self.closing {
            (self.closing, self.page) = (true, None);
        }
        if self.page.is_some() {
            return self.pack(LOT, best, kept);
        }
        if !run.at_peace() {
            store(best, kept);
            return true;
        }
        if (0..LOOKS).any(|_| run.world.jot()) {
            self.page = Some(Packer::new(Kept::of(run)));
        }
        false
    }
}

/// Writes down everything there is to keep.
pub fn store(best: &Best, kept: &Option<Filed>) {
    save(&write(best, kept.as_ref()));
}
