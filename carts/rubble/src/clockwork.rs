//! The clockworks' foes: a sentry on the ceiling, a hound that runs until its
//! spring is down, and a coil that lets go into whatever carries a shock.

use crate::sim::*;

impl Run {
    pub(crate) fn sentry(&mut self, m: &mut Mob, l: &Look) {
        self.archer(m, l);
    }

    pub(crate) fn hound(&mut self, m: &mut Mob, l: &Look) {
        self.skeleton(m, l);
    }

    pub(crate) fn coil(&mut self, m: &mut Mob, l: &Look) {
        self.skeleton(m, l);
    }
}
