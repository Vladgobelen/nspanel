//! Панель: `root` (Dock-окно) + `panel_field` + `widgets` (только геометрия и раскладка).

pub mod drag_ctrl;
pub mod input;
pub mod layout;
pub mod render;
pub mod sockets;

use std::collections::HashMap;

use nstk::{Field, Rect};

use crate::config::widgets::WidgetPrefs;
use crate::widget::PanelWidget;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PanelPosition {
    Top,
    Bottom,
    Left,
    Right,
}

pub struct Panel {
    pub root: Field,
    pub panel_idx: usize,
    pub widgets: Vec<PanelWidget>,
    pub positions: Vec<i32>,
    pub prefs: HashMap<String, WidgetPrefs>,
    pub position: PanelPosition,
    pub centered: bool,
    pub auto_hide: bool,
    pub show_borders: bool,
    pub panel_locked: bool,
    pub widgets_locked: bool,
    pub widget_drag: Option<layout::drag::WidgetDragState>,
    pub insert_line: bool,
    pub hidden_overlays: Vec<usize>,
}

impl Panel {
    pub fn new(root: Field, panel_idx: usize, position: PanelPosition) -> Self {
        Self {
            root,
            panel_idx,
            widgets: Vec::new(),
            positions: Vec::new(),
            prefs: HashMap::new(),
            position,
            centered: false,
            auto_hide: false,
            show_borders: true,
            panel_locked: true,
            widgets_locked: true,
            widget_drag: None,
            insert_line: false,
            hidden_overlays: Vec::new(),
        }
    }

    pub fn panel_field(&self) -> &Field {
        &self.root.children[self.panel_idx]
    }

    pub fn panel_field_mut(&mut self) -> &mut Field {
        &mut self.root.children[self.panel_idx]
    }

    pub fn area(&self) -> Rect {
        self.root.rect()
    }

    pub fn add_widget(&mut self, widget: PanelWidget, field: Field) -> usize {
        let idx = self.widgets.len();
        self.widgets.push(widget);
        self.root.children[self.panel_idx].add_child(field);
        self.positions.push(0);
        idx
    }

    pub fn remove_widget_at(&mut self, idx: usize) -> Option<String> {
        if idx >= self.widgets.len() {
            return None;
        }
        let id = self.widgets[idx].id().to_string();
        self.widgets.remove(idx);
        self.positions.remove(idx);
        self.root.children[self.panel_idx].remove_child(idx);
        self.prefs.remove(&id);
        Some(id)
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.widgets.iter().position(|w| w.id() == id)
    }

    pub fn is_vertical(&self) -> bool {
        matches!(self.position, PanelPosition::Left | PanelPosition::Right)
    }

    pub fn panel_len(&self) -> i32 {
        let pf = self.panel_field();
        if self.is_vertical() { pf.h } else { pf.w }
    }

    pub fn panel_thickness(&self) -> u32 {
        let pf = self.panel_field();
        if self.is_vertical() { pf.w as u32 } else { pf.h as u32 }
    }

    pub fn content_length(&self) -> i32 {
        let vertical = self.is_vertical();
        let fields = &self.root.children[self.panel_idx].children;
        let mut total = 0i32;
        for &i in &self.normal_indices() {
            total += Self::field_size(fields, i, vertical);
        }
        total.max(32)
    }

    pub fn refresh_sizes(&mut self) -> bool {
        let thickness = self.panel_thickness();
        let vertical = self.is_vertical();
        let panel_len = self.panel_len();
        let mut any = false;

        let panel_children = &mut self.root.children[self.panel_idx].children;
        let widgets = &mut self.widgets;

        for i in 0..widgets.len() {
            let field = &mut panel_children[i];
            if widgets[i].refresh_size(field, panel_len, thickness, vertical) {
                any = true;
            }
        }

        if any {
            self.reflow();
        }
        any
    }

    pub fn sync_flags(
        &mut self,
        panel_locked: bool,
        widgets_locked: bool,
        centered: bool,
        auto_hide: bool,
    ) {
        self.panel_locked = panel_locked;
        self.centered = centered;
        self.auto_hide = auto_hide;
        self.widgets_locked = widgets_locked;
        for w in &self.widgets {
            w.set_host_flags(panel_locked, widgets_locked, centered, auto_hide);
        }
        let panel_children = &mut self.root.children[self.panel_idx].children;
        for field in panel_children.iter() {
            if widgets_locked {
                field.lock_drag();
            } else {
                field.unlock_drag();
            }
        }
    }
}
