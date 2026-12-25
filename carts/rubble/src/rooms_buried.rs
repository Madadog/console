//! Rooms of the buried city.

use crate::rooms::*;

impl Draft<'_> {
    pub(crate) fn tomb(&mut self, _k: i32, halves: &[Span], _tops: &[Span]) {
        for h in halves {
            self.prop(crate::gen::Prop::Sarcophagus, (h.0 + h.1) / 2, self.floor);
        }
    }

    pub(crate) fn sinkhole(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        self.tomb(k, halves, tops);
    }

    pub(crate) fn colonnade(&mut self, k: i32, halves: &[Span], tops: &[Span]) {
        self.tomb(k, halves, tops);
    }
}
