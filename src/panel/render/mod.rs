//! Рендер панели — через `nstk`.

mod dirty;
mod invalidate;


use nstk::field::Theme;
use super::Panel;

impl Panel {
    pub fn render(&mut self, theme: &Theme) {
        self.root.render(theme);
    }
}