//! События: `on_hover`, `on_scroll`, `on_custom_action`.

use mlua::{Function, Value};

use nstk::Field;

use crate::widget::EventResult;

use super::LuaWidget;

impl LuaWidget {
    pub(super) fn on_hover_lua(
        &mut self,
        field: &mut Field,
        x: i32,
        y: i32,
    ) -> EventResult {
        self.install_size();
        self.install_socket();
        let f = match self.api.get::<Function>("on_hover") {
            Ok(f) => f,
            Err(_) => return EventResult::None,
        };
        match f.call::<Value>((&self.state, x, y)) {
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
                eprintln!("[lua] on_hover error: {e}");
                self.mark_error();
                EventResult::None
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
        self.install_size();
        self.install_socket();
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

    pub(super) fn on_custom_action_lua(
        &mut self,
        field: &mut Field,
        msg: &str,
    ) -> EventResult {
        self.install_size();
        self.install_socket();
        let f = match self.api.get::<Function>("on_custom_action") {
            Ok(f) => f,
            Err(_) => return EventResult::None,
        };
        match f.call::<Value>((&self.state, msg)) {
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