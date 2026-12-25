//! Чтение фреймов из общего сокета панели, отладочное логирование и рассылка виджетам.

use std::cell::RefCell;
use std::rc::Rc;

use crate::app::r#loop::menu_actions::apply_menu_action;
use crate::app::runtime::Runtime;
use crate::bridge::ipc::UnixStreamClient;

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

    let is_disc = sock_rc.borrow().is_disconnected();

    let mut theme_updated = false;
    if !frames.is_empty() {
        eprintln!("[sockets] received {} frame(s) from nsbridge", frames.len());
        for (idx, frame) in frames.iter().enumerate() {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(frame) {
                let msg_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("<unknown>");
                eprintln!("[sockets]   frame[{}]: type={:?} bytes={}", idx, msg_type, frame.len());
                if msg_type == "theme" {
                    if let Some(data) = val.get("data") {
                        rt.apply_de_theme_json(data);
                        theme_updated = true;
                    }
                }
            } else {
                eprintln!("[sockets]   frame[{}]: non-json ({} bytes)", idx, frame.len());
            }
        }

        rt.panel.notify_socket_frames(&frames, &rt.theme);
        apply_menu_action(rt);

        if rt.panel.refresh_sizes() {
            eprintln!("[sockets] panel widget sizes changed after frames, re-rendering");
            let panel_idx = rt.panel.panel_idx;
            let children = &mut rt.panel.root.children[panel_idx].children;
            for (i, w) in rt.panel.widgets.iter_mut().enumerate() {
                if let Some(field) = children.get_mut(i) {
                    w.render(field, &rt.theme);
                }
            }
            rt.panel.root.invalidate(nstk::field::Invalidate::Recursive);
        }
    }

    if is_disc {
        eprintln!("[sockets] bridge socket disconnected (EOF/err), scheduling recovery");
        *socket = None;
        rt.panel.set_shared_socket(None);
    }

    theme_updated || rt.panel.is_dirty()
}
