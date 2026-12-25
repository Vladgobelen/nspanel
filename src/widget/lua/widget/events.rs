//! События: `on_hover`, `on_scroll`, `on_hotkey`, `on_custom_action`, `tooltip`.

use mlua::{Function, Value};

use nstk::Field;

use crate::widget::EventResult;

use super::LuaWidget;

impl LuaWidget {
    pub(super) fn tooltip_lua(&mut self, x: i32, y: i32) -> Option<Vec<String>> {
        if self.disabled || !self.tooltip_enabled {
            return None;
        }
        let f = self.api.get::<Function>("tooltip").ok()?;
        match f.call::<Value>((&self.state, x, y)) {
            Ok(Value::Table(t)) => {
                self.mark_ok();
                let mut lines = Vec::new();
                for v in t.sequence_values::<String>().flatten() {
                    if !v.is_empty() {
                        lines.push(v);
                    }
                }
                if lines.is_empty() { None } else { Some(lines) }
            }
            Ok(Value::String(s)) => {
                self.mark_ok();
                let txt = s.to_string_lossy().to_string();
                if txt.is_empty() { None } else { Some(vec![txt]) }
            }
            Ok(_) => {
                self.mark_ok();
                None
            }
            Err(e) => {
                eprintln!("[lua:{}] tooltip error: {e}", self.id);
                self.mark_error();
                None
            }
        }
    }

    pub(super) fn on_hover_lua(
        &mut self,
        field: &mut Field,
        x: i32,
        y: i32,
    ) -> EventResult {
        let field_changed = field.handle_hover(x, y);

        let f = match self.api.get::<Function>("on_hover") {
            Ok(f) => f,
            Err(_) => {
                return if field_changed {
                    EventResult::Handled
                } else {
                    EventResult::None
                };
            }
        };
        match f.call::<Value>((&self.state, x, y)) {
            Ok(Value::Table(t)) => {
                self.mark_ok();
                let wtype: String = t.get("window_type").unwrap_or_default();
                if wtype == "popup" || wtype == "popup_menu" {
                    let rx: i32 = t.get("x").unwrap_or(0);
                    let ry: i32 = t.get("y").unwrap_or(0);
                    return self.build_popup_from_table(&t, rx, ry);
                }
                if field_changed {
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
            Ok(v) => {
                self.mark_ok();
                if v.as_boolean().unwrap_or(false) {
                    self.render_field(field);
                    EventResult::Handled
                } else if field_changed {
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
            Err(e) => {
                eprintln!("[lua] on_hover error: {e}");
                self.mark_error();
                if field_changed {
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
        }
    }

    pub(super) fn on_scroll_lua(
        &mut self,
        field: &mut Field,
        x: i32,
        y: i32,
        dir: i32,
    ) -> EventResult {
        let f = match self.api.get::<Function>("on_scroll") {
            Ok(f) => f,
            Err(_) => return EventResult::None,
        };
        match f.call::<Value>((&self.state, x, y, dir)) {
            Ok(v) => {
                self.mark_ok();
                if v.as_boolean().unwrap_or(false) {
                    self.render_field(field);
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
            Err(e) => {
                eprintln!("[lua] on_scroll error: {e}");
                self.mark_error();
                EventResult::None
            }
        }
    }

    pub(super) fn on_hotkey_lua(
        &mut self,
        field: &mut Field,
        name: &str,
    ) -> EventResult {
        let f = match self.api.get::<Function>("on_hotkey") {
            Ok(f) => f,
            Err(_) => return EventResult::None,
        };
        match f.call::<Value>((&self.state, name)) {
            Ok(v) => {
                self.mark_ok();
                if v.as_boolean().unwrap_or(false) {
                    self.render_field(field);
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
            Err(e) => {
                eprintln!("[lua:{}] on_hotkey error: {e}", self.id);
                self.mark_error();
                EventResult::None
            }
        }
    }

    pub(super) fn on_custom_action_lua(
        &mut self,
        field: &mut Field,
        msg: &str,
    ) -> EventResult {
        if msg == "refresh_icon" {
            self.sync_widget_icon();
            self.render_field(field);
            return EventResult::Handled;
        }

        let f = match self.api.get::<Function>("on_custom_action") {
            Ok(f) => f,
            Err(_) => return EventResult::None,
        };
        match f.call::<Value>((&self.state, msg)) {
            Ok(Value::Table(t)) => {
                self.mark_ok();
                let wtype: String = t.get("window_type").unwrap_or_default();
                if wtype == "close_popup" {
                    return EventResult::ClosePopup;
                }
                if wtype == "popup" || wtype == "popup_menu" {
                    let rx: i32 = t.get("x").unwrap_or(0);
                    let ry: i32 = t.get("y").unwrap_or(0);
                    return self.build_popup_from_table(&t, rx, ry);
                }
                EventResult::None
            }
            Ok(v) => {
                self.mark_ok();
                if v.as_boolean().unwrap_or(false) {
                    self.render_field(field);
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
            Err(e) => {
                eprintln!("[lua] on_custom_action error: {e}");
                self.mark_error();
                EventResult::None
            }
        }
    }
}
