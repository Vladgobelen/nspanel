//! Рендер панели — через `nstk`.

mod dirty;
mod invalidate;

pub use dirty::*;
pub use invalidate::*;

use nstk::field::Theme;
use super::Panel;

impl Panel {
    pub fn render(&mut self, theme: &Theme) {
        self.root.render(theme);
    }
}