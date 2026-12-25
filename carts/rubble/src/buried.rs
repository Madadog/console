//! The buried city's foes: scarabs by the dozen, husks that get up again, and
//! a dervish that flings about whatever lies loose.

use crate::sim::*;

impl Run {
    pub(crate) fn scarab(&mut self, m: &mut Mob, l: &Look) {
        self.slime(m, l);
    }

    pub(crate) fn husk(&mut self, m: &mut Mob, l: &Look) {
        self.skeleton(m, l);
    }

    pub(crate) fn dervish(&mut self, m: &mut Mob, l: &Look) {
        self.skeleton(m, l);
    }
}
