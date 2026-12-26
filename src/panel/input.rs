//! Hit-test и передача координат событий в виджеты панели.

use nstk::field::{Invalidate, Theme};
use x11rb::protocol::Event;

use super::Panel;

impl Panel {
    pub fn widget_index_at(&self, x: i32, y: i32) -> Option<usize> {
        let pf = self.panel_field();
        let mut best: Option<(usize, u8)> = None;
        for (i, child) in pf.children.iter().enumerate() {
            if i >= self.widgets.len() {
                break;
            }
            if !child.visible || !child.rect().contains(x, y) {
                continue;
            }
            let layer = child.layer();
            let better = match best {
                None => true,
                Some((_, bl)) => {
                    if bl == 0 && layer == 1 {
                        false
                    } else if bl == 1 && layer == 0 {
                        true
                    } else {
                        layer > bl
                    }
                }
            };
            if better {
                best = Some((i, layer));
            }
        }
        best.map(|(i, _)| i)
    }

    pub fn local_at(&self, idx: usize, x: i32, y: i32) -> (i32, i32) {
        let field = &self.panel_field().children[idx];
        (x - field.x, y - field.y)
    }

    pub fn has_any_open_overlay(&self) -> bool {
        self.widgets.iter().any(|w| w.has_open_overlay())
    }

    pub fn handle_widget_overlays(&mut self, ev: &Event, theme: &Theme) -> bool {
        for w in &mut self.widgets {
            if w.handle_overlay_event(ev, theme) {
                return true;
            }
        }
        false
    }

    pub fn handle_widget_hotkeys(&mut self, ev: &Event, theme: &Theme) -> bool {
        let children = &mut self.root.children[self.panel_idx].children;
        for (i, w) in self.widgets.iter_mut().enumerate() {
            if let Some(field) = children.get_mut(i) {
                if w.handle_global_hotkey(field, ev, theme) {
                    self.root.mark_dirty();
                    return true;
                }
            }
        }
        false
    }

    pub fn handle_tooltip_expose(&mut self, win: u32, theme: &Theme) {
        for w in &mut self.widgets {
            if w.handle_tooltip_expose(win, theme) {
                break;
            }
        }
    }

    pub fn render_widget_overlays(&mut self, theme: &Theme) {
        for w in &mut self.widgets {
            w.render_overlay_if_dirty(theme);
        }
    }

    pub fn close_all_overlays(&mut self) {
        for w in &mut self.widgets {
            w.close_overlays();
        }
    }

    pub fn dispatch_click(&mut self, root_x: i32, root_y: i32, button: u8, theme: &Theme) {
        let area = self.area();
        let lx = root_x - area.x;
        let ly = root_y - area.y;

        let idx = if button == 3 && !self.panel_locked {
            self.widgets
                .iter()
                .position(|w| w.layer() == 1)
                .or_else(|| self.widget_index_at(lx, ly))
        } else {
            self.widget_index_at(lx, ly)
        };
        let Some(idx) = idx else {
            return;
        };

        let (wlx, wly) = self.local_at(idx, lx, ly);
        let field = &mut self.root.children[self.panel_idx].children[idx];

        let changed = match button {
            4 => self.widgets[idx].handle_scroll(field, wlx, wly, 1, theme),
            5 => self.widgets[idx].handle_scroll(field, wlx, wly, -1, theme),
            _ => self.widgets[idx].handle_click(field, wlx, wly, root_x, root_y, button, theme),
        };
        if changed {
            field.invalidate(Invalidate::Recursive);
            self.root.mark_dirty();
        }
    }

    pub fn dispatch_hover(
        &mut self,
        root_x: i32,
        root_y: i32,
        allow_tooltip: bool,
        theme: &Theme,
    ) {
        let area = self.area();
        let lx = root_x - area.x;
        let ly = root_y - area.y;
        let hit_idx = if area.contains(root_x, root_y) {
            self.widget_index_at(lx, ly)
        } else {
            None
        };

        let mut any_dirty = false;
        let children = &mut self.root.children[self.panel_idx].children;
        for (i, w) in self.widgets.iter_mut().enumerate() {
            let Some(field) = children.get_mut(i) else {
                continue;
            };
            if Some(i) == hit_idx {
                let (wlx, wly) = (lx - field.x, ly - field.y);
                if w.handle_hover(field, area, wlx, wly, root_x, root_y, allow_tooltip, theme) {
                    any_dirty = true;
                }
            } else if w.handle_hover(field, area, -1, -1, root_x, root_y, false, theme) {
                any_dirty = true;
            }
        }
        if any_dirty {
            self.root.mark_dirty();
        }
    }

    pub fn dispatch_leave(&mut self, theme: &Theme) {
        let area = self.area();
        let mut any_dirty = false;
        let children = &mut self.root.children[self.panel_idx].children;
        for (i, w) in self.widgets.iter_mut().enumerate() {
            if let Some(field) = children.get_mut(i) {
                if w.handle_hover(field, area, -1, -1, -1, -1, false, theme) {
                    any_dirty = true;
                }
            }
        }
        if any_dirty {
            self.root.mark_dirty();
        }
    }
}
