//! The engine: it stands where it was built, and its hall does the fighting.

use crate::sim::*;

impl Run {
    pub(crate) fn engine(&mut self, m: &mut Mob, l: &Look) {
        self.warden(m, l);
    }
}
