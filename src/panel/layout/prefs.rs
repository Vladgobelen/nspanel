//! `side`/`priority`: `apply_prefs`, `prefs_for_current`, `reflow`, `split_by_side`.

use std::collections::HashMap;

use crate::config::widgets::{Side, WidgetPrefs};
use crate::widget::PanelWidget;

use super::super::Panel;

impl Panel {
    pub fn apply_prefs(&mut self, prefs: &HashMap<String, WidgetPrefs>) {
        self.prefs = prefs.clone();
        let vertical = self.is_vertical();
        let panel_len = self.panel_len();
        let normal = self.normal_indices();
        let (left, right) = split_by_side(&self.widgets, &self.prefs, &normal);

        let fields = &self.root.children[self.panel_idx].children;
        let mut positions = vec![0i32; self.widgets.len()];
        if self.centered {
            let mut cursor = 0i32;
            for &i in &left {
                positions[i] = cursor;
                cursor += Self::field_size(fields, i, vertical);
            }
            for &i in right.iter().rev() {
                positions[i] = cursor;
                cursor += Self::field_size(fields, i, vertical);
            }
        } else {
            let mut cursor = 0i32;
            for &i in &left {
                positions[i] = cursor;
                cursor += Self::field_size(fields, i, vertical);
            }
            let mut cursor = panel_len;
            for &i in &right {
                cursor -= Self::field_size(fields, i, vertical);
                positions[i] = cursor;
            }
        }
        self.positions = positions;
        self.apply_positions();
    }

    pub fn prefs_for_current(&self) -> HashMap<String, WidgetPrefs> {
        let vertical = self.is_vertical();
        let panel_len = self.panel_len();
        let mid = panel_len / 2;
        let normal = self.normal_indices();

        let mut out: HashMap<String, WidgetPrefs> = HashMap::new();
        if normal.is_empty() {
            return out;
        }

        let fields = &self.root.children[self.panel_idx].children;
        let mut left: Vec<(usize, i32)> = Vec::new();
        let mut right: Vec<(usize, i32)> = Vec::new();
        for &i in &normal {
            let pos = self.positions[i];
            let size = Self::field_size(fields, i, vertical);
            let center = pos + size / 2;
            if center < mid {
                left.push((i, pos));
            } else {
                right.push((i, pos));
            }
        }

        left.sort_by_key(|(_, p)| *p);
        for (prio, (i, _)) in left.iter().enumerate() {
            out.insert(
                self.widgets[*i].id().to_string(),
                WidgetPrefs {
                    side: Side::Left,
                    priority: prio as u32,
                },
            );
        }

        right.sort_by_key(|(_, p)| -*p);
        for (prio, (i, _)) in right.iter().enumerate() {
            out.insert(
                self.widgets[*i].id().to_string(),
                WidgetPrefs {
                    side: Side::Right,
                    priority: prio as u32,
                },
            );
        }
        out
    }

    pub fn reflow(&mut self) {
        let vertical = self.is_vertical();
        let panel_len = self.panel_len();
        let mid = panel_len / 2;
        let normal = self.normal_indices();

        let fields = &self.root.children[self.panel_idx].children;
        let mut out = self.positions.clone();

        if self.centered {
            let mut ordered = normal.clone();
            ordered.sort_by_key(|&i| self.positions[i]);
            let mut cursor = 0i32;
            for &i in &ordered {
                out[i] = cursor;
                cursor += Self::field_size(fields, i, vertical);
            }
        } else {
            let mut left: Vec<usize> = Vec::new();
            let mut right: Vec<usize> = Vec::new();
            for &i in &normal {
                let pos = self.positions[i];
                let size = Self::field_size(fields, i, vertical);
                let center = pos + size / 2;
                if center < mid {
                    left.push(i);
                } else {
                    right.push(i);
                }
            }

            left.sort_by_key(|&i| self.positions[i]);
            let mut cursor = 0i32;
            for &i in &left {
                out[i] = cursor;
                cursor += Self::field_size(fields, i, vertical);
            }

            right.sort_by_key(|&i| std::cmp::Reverse(self.positions[i]));
            let mut cursor = panel_len;
            for &i in &right {
                cursor -= Self::field_size(fields, i, vertical);
                out[i] = cursor;
            }
        }

        for i in 0..self.widgets.len() {
            if self.widgets[i].layer() > 0 {
                out[i] = 0;
            }
        }
        self.positions = out;
        self.apply_positions();
    }
}

pub fn split_by_side(
    widgets: &[PanelWidget],
    prefs: &HashMap<String, WidgetPrefs>,
    normal: &[usize],
) -> (Vec<usize>, Vec<usize>) {
    let mut left: Vec<(usize, u32)> = Vec::new();
    let mut right: Vec<(usize, u32)> = Vec::new();
    for &i in normal {
        let w = &widgets[i];
        let id = w.id();
        let p = prefs.get(id).copied().unwrap_or(WidgetPrefs {
            side: Side::Left,
            priority: u32::MAX,
        });
        match p.side {
            Side::Left => left.push((i, p.priority)),
            Side::Right => right.push((i, p.priority)),
        }
    }
    left.sort_by_key(|(_, p)| *p);
    right.sort_by_key(|(_, p)| *p);
    (
        left.into_iter().map(|(i, _)| i).collect(),
        right.into_iter().map(|(i, _)| i).collect(),
    )
}
