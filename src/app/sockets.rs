//! Чтение фреймов из общего сокета панели и рассылка виджетам.

use std::cell::RefCell;
use std::rc::Rc;

use nstk::field::Invalidate;

use crate::app::r#loop::menu_actions::flush_panel_commands;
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
    let mut resized = false;
    if !frames.is_empty() {
        for frame in &frames {
            if let Ok(val) = serde_json::from_slice::<serde_json::Value>(frame) {
                let msg_type = val.get("type").and_then(|v| v.as_str()).unwrap_or("");
                if msg_type == "theme" {
                    if let Some(data) = val.get("data") {
                        rt.apply_de_theme_json(data);
                        theme_updated = true;
                    }
                }
            }
        }

        rt.panel.notify_socket_frames(&frames, &rt.theme);
        flush_panel_commands(rt);

        if rt.panel.refresh_sizes() {
            if rt.panel_centered {
                rt.sync_panel_window_geometry();
                rt.panel.reflow();
            }
            rt.panel.rerender_all(&rt.theme);
            rt.panel.root.invalidate(Invalidate::Recursive);
            resized = true;
        }

        let _ = rt.host.engine.gc_step();
    }

    if is_disc {
        *socket = None;
        rt.panel.set_shared_socket(None);
    }

    theme_updated || resized || rt.panel.is_dirty()
}
