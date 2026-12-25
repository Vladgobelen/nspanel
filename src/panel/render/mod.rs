//! Рендер панели и перерисовка всех виджетов через `nstk`.

mod dirty;

use nstk::field::{Invalidate, Theme};

use super::Panel;

impl Panel {
    pub fn render(&mut self, theme: &Theme) {
        self.root.render(theme);
    }

    pub fn rerender_all(&mut self, theme: &Theme) {
        let panel_idx = self.panel_idx;
        let children = &mut self.root.children[panel_idx].children;
        for (i, w) in self.widgets.iter_mut().enumerate() {
            if let Some(field) = children.get_mut(i) {
                w.render(field, theme);
            }
        }
        self.root.invalidate(Invalidate::Recursive);
    }
}
