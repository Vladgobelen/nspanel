//! Раздача общего сокета панели, входящих фреймов и темы виджетам.

use std::cell::RefCell;
use std::rc::Rc;

use nstk::field::Theme;
use nstk::popup_menu::PopupStyle;

use crate::bridge::ipc::UnixStreamClient;

use super::Panel;

impl Panel {
    pub fn set_shared_socket(&mut self, socket: Option<Rc<RefCell<UnixStreamClient>>>) {
        for w in &mut self.widgets {
            w.set_shared_socket(socket.as_ref().map(Rc::clone));
        }
    }

    pub fn set_de_theme(&mut self, theme_json: &serde_json::Value, popup_style: PopupStyle) {
        let children = &mut self.root.children[self.panel_idx].children;
        for (i, w) in self.widgets.iter_mut().enumerate() {
            if let Some(field) = children.get_mut(i) {
                w.set_de_theme(theme_json, popup_style, field);
            }
        }
    }

    pub fn notify_socket_frames(&mut self, frames: &[Vec<u8>], theme: &Theme) {
        let mut any_dirty = false;
        {
            let children = &mut self.root.children[self.panel_idx].children;
            for (i, w) in self.widgets.iter_mut().enumerate() {
                if let Some(field) = children.get_mut(i) {
                    if w.on_socket_frames(field, frames) {
                        field.invalidate(nstk::field::Invalidate::Recursive);
                        any_dirty = true;
                    }
                }
            }
        }
        if any_dirty {
            self.root.mark_dirty();
        }
        let _ = theme;
    }
}
