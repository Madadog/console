//! The glutton: a slime as big as a cart. It swallows rubble, spits it back,
//! and comes apart into smaller ones.

use crate::sim::*;

impl Run {
    pub(crate) fn glutton(&mut self, m: &mut Mob, l: &Look) {
        self.warden(m, l);
    }
}
