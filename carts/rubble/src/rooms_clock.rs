//! Rooms of the clockworks.

use crate::rooms::*;

impl Draft<'_> {
    pub(crate) fn works(&mut self, _k: i32, halves: &[Span], _tops: &[Span]) {
        for h in halves {
            self.prop(crate::gen::Prop::Gear, (h.0 + h.1) / 2, self.floor);
        }
    }

    pub(crate) fn boiler(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        self.works(k, halves, tops);
    }

    pub(crate) fn dynamo(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        self.works(k, halves, tops);
    }
}
