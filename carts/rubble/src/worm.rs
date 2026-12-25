//! The worm: a head and a tail of segments that eat their way through the
//! walls, and come out where they are not expected.

use crate::sim::*;

impl Run {
    pub(crate) fn worm(&mut self, m: &mut Mob, l: &Look) {
        self.warden(m, l);
    }
}
