use nstk::field::Invalidate;
use super::super::Panel;

impl Panel {
    pub fn invalidate(&mut self, mode: Invalidate) {
        self.root.invalidate(mode);
    }
}