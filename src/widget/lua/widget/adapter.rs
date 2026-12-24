//! `impl Widget for LuaWidget`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use nstk::field::Theme;
use nstk::popup_menu::PopupStyle;
use nstk::Field;

use crate::bridge::ipc::UnixStreamClient;
use crate::panel::PanelPosition;
use crate::widget::{EventResult, Widget, WidgetEvent};

use super::LuaWidget;

impl Widget for LuaWidget {
    fn id(&self) -> &str {
        &self.id
    }

    fn render(&mut self, field: &mut Field, _theme: &Theme) {
        self.render_field(field);
    }

    fn tooltip(&mut self, x: i32, y: i32) -> Option<Vec<String>> {
        self.tooltip_lua(x, y)
    }

    fn hotkeys(&self) -> HashMap<String, String> {
        self.current_hotkeys()
    }

    fn on_event(&mut self, field: &mut Field, ev: WidgetEvent) -> EventResult {
        if self.disabled {
            return EventResult::None;
        }
        match ev {
            WidgetEvent::Click { x, y, button, root_x, root_y } => {
                self.sync_screen_coords(field, root_x, root_y, x, y);

                if button == 3 {
                    let res = self.open_popup_lua("right_click", field, x, y, root_x, root_y);
                    if !matches!(res, EventResult::None) {
                        return res;
                    }
                    return self.open_icon_theme_menu(root_x, root_y);
                }

                if button == 2 {
                    let res = self.open_popup_lua("middle_click", field, x, y, root_x, root_y);
                    if !matches!(res, EventResult::None) {
                        return res;
                    }
                    self.render_field(field);
                    return EventResult::Handled;
                }

                if button == 1 {
                    let res = self.open_popup_lua("left_click", field, x, y, root_x, root_y);
                    if !matches!(res, EventResult::None) {
                        return res;
                    }

                    if field.handle_click(x, y, button) {
                        return EventResult::Handled;
                    }
                }

                EventResult::None
            }
            WidgetEvent::Release { .. } => EventResult::None,
            WidgetEvent::Hover { x, y, root_x, root_y } => {
                self.sync_screen_coords(field, root_x, root_y, x, y);
                self.on_hover_lua(field, x, y)
            }
            WidgetEvent::HoverLeave => self.on_hover_lua(field, -1, -1),
            WidgetEvent::Scroll { x, y, dir, .. } => self.on_scroll_lua(field, x, y, dir),
            WidgetEvent::Key { .. } => EventResult::None,
            WidgetEvent::Hotkey(name) => self.on_hotkey_lua(field, &name),
            WidgetEvent::Custom(msg) => self.on_custom_action_lua(field, &msg),
        }
    }

    fn refresh_size(
        &mut self,
        field: &mut Field,
        panel_len: i32,
        thickness: u32,
        vertical: bool,
    ) -> bool {
        self.update_size(field, panel_len, thickness, vertical)
    }

    fn layer(&self) -> i32 {
        self.api.get::<i32>("layer").unwrap_or(0)
    }

    fn set_shared_socket(&mut self, socket: Option<Rc<RefCell<UnixStreamClient>>>) {
        self.socket = socket;
        self.update_env_socket();
    }

    fn set_de_theme(
        &mut self,
        theme_json: &serde_json::Value,
        popup_style: PopupStyle,
        field: &mut Field,
    ) {
        self.apply_de_theme(theme_json, popup_style, field);
    }

    fn on_socket_frames(&mut self, field: &mut Field, frames: &[Vec<u8>]) -> bool {
        self.on_socket_frames_lua(field, frames)
    }

    fn set_locked_state(&mut self, panel_locked: bool, widgets_locked: bool) {
        let _ = self.state.set("panel_locked", panel_locked);
        let _ = self.state.set("widgets_locked", widgets_locked);
    }

    fn set_panel_position(&mut self, pos: PanelPosition, _field: &mut Field, _theme: &Theme) {
        self.panel_position = pos;
        let pos_str = match pos {
            PanelPosition::Top => "top",
            PanelPosition::Bottom => "bottom",
            PanelPosition::Left => "left",
            PanelPosition::Right => "right",
        };
        let _ = self.state.set("panel_position", pos_str);
    }
}
