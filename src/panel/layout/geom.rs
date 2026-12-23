//! Геометрия и раскладка: размеры, прямоугольники, `layout_items`,
//! `apply_positions`, `normal_indices`.

use nstk::{Field, Rect};

use crate::config::widgets::Side;
use crate::widget::Widget;

use super::super::Panel;

impl Panel {
    pub(super) fn field_size(fields: &[Box<Field>], idx: usize, vertical: bool) -> i32 {
        let f = &fields[idx];
        if vertical { f.h } else { f.w }
    }

    pub(crate) fn widget_rect(main_pos: i32, w: i32, h: i32, vertical: bool) -> Rect {
        if vertical {
            Rect::new(0, main_pos, w, h)
        } else {
            Rect::new(main_pos, 0, w, h)
        }
    }

    pub(crate) fn normal_indices(&self) -> Vec<usize> {
        (0..self.widgets.len())
            .filter(|&i| self.widgets[i].layer() == 0)
            .collect()
    }

    pub fn layout_items(&self) -> Vec<(String, Rect, i32)> {
        let vertical = self.is_vertical();
        let panel_len = self.panel_len();
        let thickness = self.panel_thickness() as i32;
        let drag_from = self.widget_drag.map(|d| d.original_index);
        let drag_strip = self.widget_drag.map(|d| d.strip).unwrap_or(0);

        let fields = &self.root.children[self.panel_idx].children;
        let mut out = Vec::with_capacity(self.widgets.len());
        for i in 0..self.widgets.len() {
            let layer = self.widgets[i].layer();
            let f = &fields[i];

            let (r, main_pos) = if layer > 0 {
                let (w, h) = if vertical {
                    (thickness, panel_len)
                } else {
                    (panel_len, thickness)
                };
                (Self::widget_rect(0, w, h, vertical), 0)
            } else {
                let main_pos = if Some(i) == drag_from {
                    drag_strip
                } else {
                    self.positions[i]
                };
                (Self::widget_rect(main_pos, f.w, f.h, vertical), main_pos)
            };

            out.push((self.widgets[i].id().to_string(), r, main_pos));
        }
        out
    }

    pub fn normal_layout_without_drag(&self) -> (Vec<(String, Rect, i32)>, usize) {
        let vertical = self.is_vertical();
        let drag_from = self.widget_drag.map(|d| d.original_index);

        let fields = &self.root.children[self.panel_idx].children;
        let mut out = Vec::new();
        let mut drag_pos_in_out = 0usize;
        for i in 0..self.widgets.len() {
            if self.widgets[i].layer() != 0 {
                continue;
            }
            if Some(i) == drag_from {
                drag_pos_in_out = out.len();
                continue;
            }
            let f = &fields[i];
            let main_pos = self.positions[i];
            let r = Self::widget_rect(main_pos, f.w, f.h, vertical);
            out.push((self.widgets[i].id().to_string(), r, main_pos));
        }
        (out, drag_pos_in_out)
    }

    pub(super) fn apply_positions(&mut self) {
        let vertical = self.is_vertical();
        let thickness = self.panel_thickness() as i32;
        for (i, pos) in self.positions.iter().enumerate() {
            if let Some(d) = self.widget_drag {
                if d.original_index == i {
                    continue;
                }
            }
            if let Some(f) = self.root.children[self.panel_idx].children.get_mut(i) {
                if vertical {
                    let cx = (thickness - f.w) / 2;
                    f.set_position(cx, *pos);
                } else {
                    let cy = (thickness - f.h) / 2;
                    f.set_position(*pos, cy);
                }
            }
        }
        self.root.mark_dirty();
    }
}