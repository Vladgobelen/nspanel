//! Переподключение общего сокета панели к `nsbridge`.

use std::cell::RefCell;
use std::rc::Rc;
use std::time::Instant;

use crate::app::runtime::Runtime;
use crate::bridge::connect::{connect_bridge, RECONNECT_DELAY};
use crate::bridge::ipc::UnixStreamClient;

pub fn maybe_reconnect(
    rt: &mut Runtime,
    socket: &mut Option<Rc<RefCell<UnixStreamClient>>>,
    reconnect_at: Option<Instant>,
    now: Instant,
) -> Option<Instant> {
    let disconnected = socket
        .as_ref()
        .map(|s| s.borrow().is_disconnected())
        .unwrap_or(true);

    if !disconnected {
        return None;
    }

    if socket.is_some() {
        *socket = None;
        rt.panel.set_shared_socket(None);
    }

    if let Some(due) = reconnect_at {
        if now < due {
            return Some(due);
        }
    }

    match connect_bridge(&mut rt.panel, &rt.bridge_path) {
        Some(sock) => {
            *socket = Some(sock);
            None
        }
        None => Some(now + RECONNECT_DELAY),
    }
}
