//! Hit-test и диспетчеризация событий панели в виджеты.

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

    pub fn dispatch(&mut self, ev: WidgetEvent, theme: &Theme) -> EventResult {
        match ev {
            WidgetEvent::Click { x, y, root_x, root_y, button } => {
                let lx = x - self.area().x;
                let ly = y - self.area().y;
                let Some(idx) = self.widget_index_at(lx, ly) else {
                    return EventResult::None;
                };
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
            WidgetEvent::Key { .. } | WidgetEvent::Hotkey(_) | WidgetEvent::Custom(_) => {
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
            EventResult::OpenMenu(_) | EventResult::OpenPopup(_, _) | EventResult::ClosePopup => {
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
