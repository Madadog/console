use crate::kinds::Kind;
use crate::run::Run;
impl Run {
    pub(crate) fn wanted(&self) -> Option<Kind> { None }
    pub(crate) fn count_kill(&mut self, _k: Kind) {}
}
