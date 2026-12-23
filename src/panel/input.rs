//! Ввод: панель передаёт события виджетам + drag виджетов (через `nstk`).

use nstk::field::{Invalidate, Theme};

use crate::widget::{EventResult, WidgetEvent};

use super::Panel;

impl Panel {
    pub fn widget_index_at(&self, x: i32, y: i32) -> Option<usize> {
        let pf = self.panel_field();
        let mut best: Option<(usize, u8)> = None;
        for (i, child) in pf.children.iter().enumerate() {
            if i >= self.widgets.len() {
                break;
            }
            if !child.visible {
                continue;
            }
            if !child.rect().contains(x, y) {
                continue;
            }
            let layer = child.layer();
            let better = match best {
                None => true,
                Some((_, bl)) => {
                    // Оверлей панели (layer == 1) не перекрывает обычные виджеты (layer == 0),
                    // но виджеты поверх оверлея (layer >= 2) имеют приоритет.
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
        let pf = self.panel_field();
        let field = &pf.children[idx];
        (x - field.x, y - field.y)
    }

    fn normal_widget_index_at(&self, lx: i32, ly: i32) -> Option<usize> {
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
        if button != 1 || self.widget_drag.is_some() {
            return false;
        }
        if self.widgets_locked {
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

        eprintln!(
            "[click] widget='{}' idx={} button={} root=({},{}) local=({},{})",
            self.widgets[idx].id(), idx, button, x, y, lx, ly
        );
        self.hidden_overlays = hidden;
        self.begin_widget_drag(idx, x, y);
        self.create_insert_line();
        let strip = self.widget_drag.map(|d| d.strip).unwrap_or(0);
        self.move_insert_line(strip);
        true
    }

    pub fn handle_motion(&mut self, x: i32, y: i32) -> bool {
        if self.widget_drag.is_none() {
            return false;
        }
        let area = self.area();
        let lx = x - area.x;
        let ly = y - area.y;

        let Some(d) = self.widget_drag else {
            return false;
        };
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
        _x: i32,
        _y: i32,
    ) -> Option<std::collections::HashMap<String, crate::config::widgets::WidgetPrefs>> {
        if self.widget_drag.is_none() {
            return None;
        }
        let hidden = std::mem::take(&mut self.hidden_overlays);
        self.remove_insert_line();
        let prefs = self.finish_widget_drag();
        self.reflow();
        self.restore_overlays(&hidden);
        eprintln!("[release] drag finished, {} prefs updated", prefs.len());
        Some(prefs)
    }

    pub fn dispatch(&mut self, ev: WidgetEvent, theme: &Theme) -> EventResult {
        match ev {
            WidgetEvent::Click { x, y, root_x, root_y, button } => {
                let lx = x - self.area().x;
                let ly = y - self.area().y;
                let Some(idx) = self.widget_index_at(lx, ly) else {
                    return EventResult::None;
                };
                eprintln!(
                    "[click] widget='{}' idx={} button={} (no drag: locked or busy)",
                    self.widgets[idx].id(), idx, button
                );
                let (wlx, wly) = self.local_at(idx, lx, ly);
                self.dispatch_to(
                    idx,
                    WidgetEvent::Click { x: wlx, y: wly, root_x, root_y, button },
                    theme,
                )
            }
            WidgetEvent::Release { x, y, root_x, root_y, button } => {
                let lx = x - self.area().x;
                let ly = y - self.area().y;
                let Some(idx) = self.widget_index_at(lx, ly) else {
                    return EventResult::None;
                };
                let (wlx, wly) = self.local_at(idx, lx, ly);
                self.dispatch_to(
                    idx,
                    WidgetEvent::Release { x: wlx, y: wly, root_x, root_y, button },
                    theme,
                )
            }
            WidgetEvent::Hover { x, y, root_x, root_y } => {
                let lx = x - self.area().x;
                let ly = y - self.area().y;
                let Some(idx) = self.widget_index_at(lx, ly) else {
                    if self.clear_hover() {
                        return EventResult::Handled;
                    }
                    return EventResult::None;
                };
                let (wlx, wly) = self.local_at(idx, lx, ly);
                self.dispatch_to(
                    idx,
                    WidgetEvent::Hover { x: wlx, y: wly, root_x, root_y },
                    theme,
                )
            }
            WidgetEvent::Scroll { x, y, root_x, root_y, dir } => {
                let lx = x - self.area().x;
                let ly = y - self.area().y;
                let Some(idx) = self.widget_index_at(lx, ly) else {
                    return EventResult::None;
                };
                let (wlx, wly) = self.local_at(idx, lx, ly);
                self.dispatch_to(
                    idx,
                    WidgetEvent::Scroll { x: wlx, y: wly, root_x, root_y, dir },
                    theme,
                )
            }
            WidgetEvent::HoverLeave => {
                if self.clear_hover() {
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
            WidgetEvent::Key { .. } => EventResult::None,
            WidgetEvent::SocketReady | WidgetEvent::Timer | WidgetEvent::Custom(_) => {
                EventResult::None
            }
        }
    }

    pub fn dispatch_to(
        &mut self,
        idx: usize,
        ev: WidgetEvent,
        theme: &Theme,
    ) -> EventResult {
        if idx >= self.widgets.len() {
            return EventResult::None;
        }
        let field = &mut self.root.children[self.panel_idx].children[idx];
        let result = self.widgets[idx].on_event(field, ev);
        self.apply_result(idx, result, theme)
    }

    fn apply_result(
        &mut self,
        idx: usize,
        result: EventResult,
        theme: &Theme,
    ) -> EventResult {
        match &result {
            EventResult::None => {}
            EventResult::Handled => {
                if let Some(field) = self.root.children[self.panel_idx].children.get_mut(idx) {
                    field.invalidate(Invalidate::Recursive);
                }
                self.root.mark_dirty();
            }
            EventResult::OpenMenu(_) | EventResult::OpenPopup(_) | EventResult::ClosePopup => {
                return result;
            }
            EventResult::Custom(_) => {
                if let Some(field) = self.root.children[self.panel_idx].children.get_mut(idx) {
                    field.invalidate(Invalidate::Recursive);
                }
                self.root.mark_dirty();
                return result;
            }
            EventResult::Quit => {
                return EventResult::Quit;
            }
        }
        let _ = theme;
        result
    }

    pub fn clear_hover(&mut self) -> bool {
        let mut any = false;
        let panel_children = &mut self.root.children[self.panel_idx].children;
        let widgets = &mut self.widgets;
        for i in 0..widgets.len() {
            let r = widgets[i].on_event(&mut panel_children[i], WidgetEvent::HoverLeave);
            if r.needs_render() {
                any = true;
                panel_children[i].invalidate(Invalidate::Recursive);
            }
        }
        if any {
            self.root.mark_dirty();
        }
        any
    }
}
