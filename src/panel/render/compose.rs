//! `Panel::render` — отрисовать панель (root + panel_field + widgets).

use nstk::field::Theme;

use super::super::Panel;

impl Panel {
    pub fn render(&mut self, theme: &Theme) {
        self.root.compose(theme);
        self.root.present();
        self.root.clear_dirty();
    }
}