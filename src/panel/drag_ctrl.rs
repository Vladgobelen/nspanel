//! Управление перетаскиванием виджетов вдоль панели, индикатором вставки и оверлеями.

use std::collections::HashMap;

use nstk::Field;

use crate::config::widgets::WidgetPrefs;

use super::Panel;

impl Panel {
    pub(super) fn normal_widget_index_at(&self, lx: i32, ly: i32) -> Option<usize> {
        let pf = self.panel_field();
        for (i, child) in pf.children.iter().enumerate() {
            if i >= self.widgets.len() {
                break;
            }
            if self.widgets[i].layer() != 0 {
                continue;
            }
            if !child.visible {
                continue;
            }
            if child.rect().contains(lx, ly) {
                return Some(i);
            }
        }
        None
    }

    pub fn handle_press(&mut self, x: i32, y: i32, button: u8) -> bool {
        if button != 1 || self.widget_drag.is_some() || self.widgets_locked {
            return false;
        }
        if !self.area().contains(x, y) {
            return false;
        }
        let area = self.area();
        let lx = x - area.x;
        let ly = y - area.y;

        let Some(idx) = self.normal_widget_index_at(lx, ly) else {
            return false;
        };

        let hidden = self.hide_overlays();

        let child = &mut self.root.children[self.panel_idx].children[idx];
        let (wlx, wly) = (lx - child.x, ly - child.y);
        if !child.handle_press(wlx, wly, button) {
            self.restore_overlays(&hidden);
            return false;
        }

        self.hidden_overlays = hidden;
        self.begin_widget_drag(idx, x, y);
        self.create_insert_line();
        let strip = self.widget_drag.map(|d| d.strip).unwrap_or(0);
        self.move_insert_line(strip);
        true
    }

    pub fn handle_motion(&mut self, x: i32, y: i32) -> bool {
        let Some(d) = self.widget_drag else {
            return false;
        };
        let area = self.area();
        let lx = x - area.x;
        let ly = y - area.y;
        let idx = d.original_index;

        let vertical = self.is_vertical();
        let thickness = self.panel_thickness() as i32;
        if let Some(f) = self.root.children[self.panel_idx].children.get_mut(idx) {
            let _ = f.handle_motion(0, 0, lx, ly);
            if vertical {
                let cx = (thickness - f.w) / 2;
                f.set_position(cx, f.y);
            } else {
                let cy = (thickness - f.h) / 2;
                f.set_position(f.x, cy);
            }
        }

        self.update_widget_drag(x, y);
        let strip = self.widget_drag.map(|d| d.strip).unwrap_or(0);
        self.move_insert_line(strip);
        true
    }

    pub fn handle_release(
        &mut self,
        x: i32,
        y: i32,
    ) -> Option<HashMap<String, WidgetPrefs>> {
        if self.widget_drag.is_none() {
            return None;
        }
        let hidden = std::mem::take(&mut self.hidden_overlays);
        self.remove_insert_line();
        let prefs = self.finish_widget_drag();
        self.reflow();
        self.restore_overlays(&hidden);

        let area = self.area();
        let inside = area.contains(x, y);
        let lx = x - area.x;
        let ly = y - area.y;
        for child in self.root.children[self.panel_idx].children.iter_mut() {
            child.handle_release(1, x, y, None);
            if inside {
                let _ = child.handle_hover(lx - child.x, ly - child.y);
            } else {
                let _ = child.handle_hover(-1, -1);
            }
        }
        self.root.mark_dirty();

        Some(prefs)
    }

    pub fn hide_overlays(&mut self) -> Vec<usize> {
        let widgets_len = self.widgets.len();
        let children = &mut self.root.children[self.panel_idx].children;
        let mut was_visible = Vec::new();
        for (i, field) in children.iter_mut().enumerate() {
            if i >= widgets_len {
                break;
            }
            if self.widgets[i].layer() > 0 {
                if field.visible {
                    was_visible.push(i);
                    field.set_visible(false);
                }
                field.set_draggable(false);
            }
        }
        self.root.mark_dirty();
        was_visible
    }

    pub fn restore_overlays(&mut self, was_visible: &[usize]) {
        let widgets_locked = self.widgets_locked;
        let children = &mut self.root.children[self.panel_idx].children;
        for &i in was_visible {
            if let Some(field) = children.get_mut(i) {
                field.set_visible(true);
                if widgets_locked {
                    field.lock_drag();
                } else {
                    field.unlock_drag();
                }
            }
        }
        self.root.mark_dirty();
    }

    pub fn create_insert_line(&mut self) {
        self.remove_insert_line();
        let vertical = self.is_vertical();
        let thickness = self.panel_thickness() as i32;
        let (w, h) = if vertical {
            (thickness, 2)
        } else {
            (2, thickness)
        };
        let mut line = Field::new(0, 0, w, h);
        line.set_bg(Some(nstk::Color(0xFF70A0C0)));
        line.set_layer(99);
        line.set_draggable(false);
        self.root.children[self.panel_idx].add_child(line);
        self.insert_line = true;
    }

    pub fn move_insert_line(&mut self, strip: i32) {
        if !self.insert_line {
            return;
        }
        let vertical = self.is_vertical();
        let children = &mut self.root.children[self.panel_idx].children;
        if let Some(idx) = children.iter().position(|f| f.layer() == 99) {
            let line = &mut children[idx];
            if vertical {
                line.set_position(0, strip - 1);
            } else {
                line.set_position(strip - 1, 0);
            }
        }
    }

    pub fn remove_insert_line(&mut self) {
        if !self.insert_line {
            return;
        }
        let children = &mut self.root.children[self.panel_idx].children;
        if let Some(idx) = children.iter().position(|f| f.layer() == 99) {
            children.remove(idx);
        }
        self.insert_line = false;
        self.root.mark_dirty();
    }
}
