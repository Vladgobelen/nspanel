//! `impl Widget for LuaWidget`.

use nstk::field::Theme;
use nstk::{Field, Timer};

use crate::bridge::ipc::UnixStreamClient;
use crate::widget::{EventResult, Widget, WidgetEvent};

use super::widget::LuaWidget;

impl Widget for LuaWidget {
    fn id(&self) -> &str {
        &self.id
    }

    fn render(&mut self, field: &mut Field, _theme: &Theme) {
        self.render_field(field);
    }

    fn on_event(&mut self, field: &mut Field, ev: WidgetEvent) -> EventResult {
        if self.disabled {
            return EventResult::None;
        }
        match ev {
            WidgetEvent::Click { x, y, button, .. } => {
                if button == 3 {
                    self.right_click_lua(field, x, y, 0, 0)
                } else {
                    EventResult::None
                }
            }
            WidgetEvent::Release { .. } => EventResult::None,
            WidgetEvent::Hover { x, y, .. } => self.on_hover_lua(field, x, y),
            WidgetEvent::HoverLeave => self.on_hover_lua(field, -1, -1),
            WidgetEvent::Scroll { x, y, dir, .. } => self.on_scroll_lua(field, x, y, dir),
            WidgetEvent::Key { .. } => EventResult::None,
            WidgetEvent::SocketReady => {
                self.on_socket_ready_lua(field);
                EventResult::Handled
            }
            WidgetEvent::Timer => {
                self.update_lua(field);
                EventResult::Handled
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
        self.socket = Some(socket);
        self.install_socket();
    }

    fn set_locked_state(&mut self, panel_locked: bool, widgets_locked: bool) {
        let _ = self.state.set("panel_locked", panel_locked);
        let _ = self.state.set("widgets_locked", widgets_locked);
    }
}