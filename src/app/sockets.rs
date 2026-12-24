//! Чтение фреймов из общего сокета панели и рассылка виджетам + перехват пакета theme.

use std::cell::RefCell;
use std::rc::Rc;

use crate::app::r#loop::popup::{apply_menu_action, close_popup_cleanly};
use crate::app::runtime::{Popup, Runtime};
use crate::bridge::ipc::UnixStreamClient;
use crate::widget::{EventResult, WidgetEvent};

pub fn handle_socket(
    rt: &mut Runtime,
    socket: &mut Option<Rc<RefCell<UnixStreamClient>>>,
) -> bool {
    let Some(sock_rc) = socket.as_ref().map(Rc::clone) else {
        return false;
    };

    let read_res = sock_rc.borrow_mut().read_frames();
    let frames = match read_res {
        Ok(f) => f,
        Err(e) => {
            eprintln!("[sockets] read_frames error: {e}");
            *socket = None;
            rt.panel.set_shared_socket(None);
            return false;
        }
    };

    if sock_rc.borrow().is_disconnected() {
        eprintln!("[sockets] bridge socket disconnected");
        *socket = None;
        rt.panel.set_shared_socket(None);
        return false;
    }

    if frames.is_empty() {
        return false;
    }

    let mut theme_updated = false;
    for frame in &frames {
        if let Ok(val) = serde_json::from_slice::<serde_json::Value>(frame) {
            if val.get("type").and_then(|v| v.as_str()) == Some("theme") {
                if let Some(data) = val.get("data") {
                    rt.apply_de_theme_json(data);
                    theme_updated = true;
                }
            }
        }
    }

    rt.panel.notify_socket_frames(&frames, &rt.theme);

    if theme_updated && rt.de_settings_open && matches!(rt.popup, Some(Popup::Field(_, _))) {
        if let Some(idx) = rt.panel.index_of("0") {
            let res = rt
                .panel
                .dispatch_to(idx, WidgetEvent::Custom("open_de_settings".into()), &rt.theme);
            if let EventResult::OpenPopup(field, spec) = res {
                close_popup_cleanly(rt);
                rt.de_settings_open = true;
                rt.popup = Some(Popup::Field(field, spec));
                if let Some(Popup::Field(p, _)) = rt.popup.as_mut() {
                    p.render(&rt.theme);
                    p.clear_dirty();
                }
            }
        }
    }

    apply_menu_action(rt);

    if rt.panel.refresh_sizes() {
        let panel_idx = rt.panel.panel_idx;
        let children = &mut rt.panel.root.children[panel_idx].children;
        for (i, w) in rt.panel.widgets.iter_mut().enumerate() {
            if let Some(field) = children.get_mut(i) {
                w.render(field, &rt.theme);
            }
        }
        rt.panel.root.invalidate(nstk::field::Invalidate::Recursive);
    }

    theme_updated || rt.panel.is_dirty()
}
