//! Панель: `root` (Dock-окно) + `panel_field` + `widgets`.

pub mod input;
pub mod layout;
pub mod render;
pub mod sockets;

use std::collections::HashMap;

use nstk::{Field, Rect, Timer};

use crate::config::widgets::WidgetPrefs;
use crate::widget::Widget;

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
    pub widgets: Vec<Box<dyn Widget>>,
    pub positions: Vec<i32>,
    pub prefs: HashMap<String, WidgetPrefs>,
    pub position: PanelPosition,
    pub show_borders: bool,
    pub widgets_locked: bool,
    pub widget_drag: Option<layout::drag::WidgetDragState>,
    pub insert_line: bool,
    pub hidden_overlays: Vec<usize>,
    pub timers: Vec<(usize, Timer)>,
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
            show_borders: true,
            widgets_locked: true,
            widget_drag: None,
            insert_line: false,
            hidden_overlays: Vec::new(),
            timers: Vec::new(),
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

    pub fn add_widget(&mut self, mut widget: Box<dyn Widget>, field: Field) -> usize {
        let idx = self.widgets.len();
        if let Some(timer) = widget.take_timer() {
            self.register_timer(idx, timer);
        }
        self.widgets.push(widget);
        self.root.children[self.panel_idx].add_child(field);
        self.positions.push(0);
        idx
    }

    pub fn widget_ids(&self) -> Vec<String> {
        self.widgets.iter().map(|w| w.id().to_string()).collect()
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

    pub fn widget_count(&self) -> usize {
        self.widgets.len()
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

    pub fn register_timer(&mut self, idx: usize, timer: Timer) {
        self.timers.retain(|(i, _)| *i != idx);
        self.timers.push((idx, timer));
    }

    pub fn remove_timer(&mut self, idx: usize) {
        self.timers.retain(|(i, _)| *i != idx);
    }

    pub fn next_tick(&self) -> Option<std::time::Instant> {
        self.timers
            .iter()
            .filter_map(|(_, t)| t.next_tick())
            .min()
    }

    pub fn tick_timers(&mut self, now: std::time::Instant, theme: &nstk::field::Theme) -> bool {
        let mut fired: Vec<usize> = Vec::new();
        for (idx, timer) in self.timers.iter_mut() {
            if timer.tick(now) {
                fired.push(*idx);
            }
        }

        let mut any = false;
        for idx in fired {
            let r = self.dispatch_to(idx, crate::widget::WidgetEvent::Timer, theme);
            if r.needs_render() {
                any = true;
            }
        }
        any
    }

    pub fn take_widget_pending_action(&mut self, id: &str) -> Option<String> {
        if let Some(idx) = self.index_of(id) {
            self.widgets[idx].take_pending_action()
        } else {
            None
        }
    }

    pub fn set_locked_state(&mut self, panel_locked: bool, widgets_locked: bool) {
        for w in &mut self.widgets {
            w.set_locked_state(panel_locked, widgets_locked);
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