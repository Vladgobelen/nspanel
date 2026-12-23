//! `impl Widget for LuaWidget`.

use std::cell::RefCell;
use std::rc::Rc;

use nstk::field::Theme;
use nstk::{Field, Timer};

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

    fn on_event(&mut self, field: &mut Field, ev: WidgetEvent) -> EventResult {
        if self.disabled {
            eprintln!("[CLICK-TRACE:2-WIDGET] widget='{}' DISABLED", self.id);
            return EventResult::None;
        }
        match ev {
            WidgetEvent::Click { x, y, button, root_x, root_y } => {
                self.sync_screen_coords(field, root_x, root_y, x, y);
                eprintln!(
                    "[CLICK-TRACE:2-WIDGET] widget='{}' Click local=({},{}) root=({},{}) field_rect=({},{},{},{}) children={} btn={}",
                    self.id, x, y, root_x, root_y, field.x, field.y, field.w, field.h, field.child_count(), button
                );

                if button == 3 {
                    return self.open_popup_lua("right_click", field, x, y, root_x, root_y);
                }

                if button == 1 {
                    let res = self.open_popup_lua("left_click", field, x, y, root_x, root_y);
                    if !matches!(res, EventResult::None) {
                        return res;
                    }

                    self.install_size();
                    self.install_socket();

                    let hit = field.handle_click(x, y, button);
                    eprintln!(
                        "[CLICK-TRACE:2b-WIDGET] widget='{}' field.handle_click({}, {}, {}) -> {}",
                        self.id, x, y, button, hit
                    );
                    if hit {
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
            WidgetEvent::SocketReady => {
                self.on_socket_ready_lua(field);
                EventResult::Handled
            }
            WidgetEvent::Timer => {
                if self.update_lua(field) {
                    EventResult::Handled
                } else {
                    EventResult::None
                }
            }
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

    fn take_timer(&mut self) -> Option<Timer> {
        self.timer.take()
    }

    fn set_socket(&mut self, socket: UnixStreamClient) {
        self.socket = Some(Rc::new(RefCell::new(socket)));
        self.install_socket();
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
