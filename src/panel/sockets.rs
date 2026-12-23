//! Сокеты виджетов.

use nstk::field::Theme;

use crate::bridge::ipc::UnixStreamClient;
use crate::widget::WidgetEvent;

use super::Panel;

impl Panel {
    pub fn set_socket_for(&mut self, id: &str, socket: UnixStreamClient) {
        if let Some(idx) = self.index_of(id) {
            self.widgets[idx].set_socket(socket);
        }
    }

    pub fn notify_socket_ready(&mut self, id: &str, theme: &Theme) {
        if let Some(idx) = self.index_of(id) {
            eprintln!("[panel] notify_socket_ready '{}' idx={}", id, idx);
            let _ = self.dispatch_to(idx, WidgetEvent::SocketReady, theme);
        } else {
            eprintln!("[panel] notify_socket_ready '{}' — no idx", id);
        }
    }
}