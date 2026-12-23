//! Drag виджета вдоль панели.

use std::collections::HashMap;

use nstk::Rect;

use crate::config::widgets::WidgetPrefs;

use super::super::Panel;

#[derive(Debug, Clone, Copy)]
pub struct WidgetDragState {
    pub original_index: usize,
    pub strip: i32,
}

pub fn drag_main(root_x: i32, root_y: i32, area: Rect, vertical: bool) -> i32 {
    if vertical {
        root_y - area.y
    } else {
        root_x - area.x
    }
}

pub fn is_left_side(coord: i32, panel_len: i32) -> bool {
    coord < panel_len / 2
}

/// Ближайший край (виджета или панели 0/panel_len) к coord.
pub fn nearest_edge(
    coord: i32,
    vertical: bool,
    panel_len: i32,
    layout_items: &[(String, Rect, i32)],
) -> i32 {
    let mut best = if coord < panel_len / 2 { 0 } else { panel_len };
    let mut best_d = (best - coord).abs();
    for (_, r, _) in layout_items {
        let (a, b) = if vertical {
            (r.y, r.y + r.h)
        } else {
            (r.x, r.x + r.w)
        };
        for e in [a, b] {
            let d = (e - coord).abs();
            if d < best_d {
                best_d = d;
                best = e;
            }
        }
    }
    best
}

pub fn insert_index(
    strip: i32,
    to_left: bool,
    panel_len: i32,
    positions: &[i32],
    sizes: &[i32],
) -> usize {
    let mid = panel_len / 2;

    let mut left_count = 0;
    for i in 0..positions.len() {
        if positions[i] + sizes[i] / 2 < mid {
            left_count += 1;
        } else {
            break;
        }
    }

    if to_left {
        let mut at = left_count;
        for k in 0..left_count {
            if positions[k] + sizes[k] / 2 > strip {
                at = k;
                break;
            }
        }
        at
    } else {
        let mut at = positions.len();
        for k in left_count..positions.len() {
            if positions[k] + sizes[k] / 2 > strip {
                at = k;
                break;
            }
        }
        at
    }
}

impl Panel {
    pub fn begin_widget_drag(&mut self, idx: usize, root_x: i32, root_y: i32) {
        let area = self.area();
        let vertical = self.is_vertical();
        let panel_len = self.panel_len();
        let coord_main = drag_main(root_x, root_y, area, vertical);
        let (layout, _drag_pos) = self.normal_layout_without_drag();
        let strip = nearest_edge(coord_main, vertical, panel_len, &layout);
        self.widget_drag = Some(WidgetDragState {
            original_index: idx,
            strip,
        });
    }

    pub fn update_widget_drag(&mut self, root_x: i32, root_y: i32) {
        let Some(mut d) = self.widget_drag else {
            return;
        };
        let area = self.area();
        let vertical = self.is_vertical();
        let panel_len = self.panel_len();
        let coord_main = drag_main(root_x, root_y, area, vertical);

        let (layout, _drag_pos) = self.normal_layout_without_drag();
        let strip = nearest_edge(coord_main, vertical, panel_len, &layout);
        d.strip = strip;
        self.widget_drag = Some(d);
    }

    pub fn finish_widget_drag(&mut self) -> HashMap<String, WidgetPrefs> {
        let Some(d) = self.widget_drag.take() else {
            return HashMap::new();
        };
        eprintln!("[finish] idx={} strip={}", d.original_index, d.strip);
        self.place_widget_at(d.original_index, d.strip);
        self.prefs_for_current()
    }

    pub fn place_widget_at(&mut self, index: usize, strip: i32) {
        if index >= self.widgets.len() {
            return;
        }
        if self.widgets[index].layer() != 0 {
            return;
        }
        let panel_len = self.panel_len();
        let vertical = self.is_vertical();

        eprintln!(
            "[place] idx={} strip={} panel_len={} vertical={}",
            index, strip, panel_len, vertical
        );

        let w = self.widgets.remove(index);
        let _pos = self.positions.remove(index);
        let field = self.root.children[self.panel_idx].children.remove(index);

        self.reflow();

        let mut normal = self.normal_indices();
        normal.sort_by_key(|&i| self.positions[i]);
        let fields = &self.root.children[self.panel_idx].children;
        let normal_positions: Vec<i32> = normal.iter().map(|&i| self.positions[i]).collect();
        let normal_sizes: Vec<i32> = normal
            .iter()
            .map(|&i| Self::field_size(fields, i, vertical))
            .collect();
        let to_left = is_left_side(strip, panel_len);
        let insert_at_normal =
            insert_index(strip, to_left, panel_len, &normal_positions, &normal_sizes);

        eprintln!(
            "[place] to_left={} insert_at_normal={} normal_positions={:?} normal_sizes={:?}",
            to_left, insert_at_normal, normal_positions, normal_sizes
        );

        let insert_at_global = if insert_at_normal < normal.len() {
            normal[insert_at_normal]
        } else {
            self.widgets.len()
        };

        self.widgets.insert(insert_at_global, w);
        self.root.children[self.panel_idx]
            .children
            .insert(insert_at_global, field);
        self.positions
            .insert(insert_at_global, strip.clamp(0, panel_len));

        self.reflow();
    }
}