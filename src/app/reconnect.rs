//! Событийное переподключение к `nsbridge` через `DirWatcher` (ноль таймеров).

use std::cell::RefCell;
use std::rc::Rc;

use crate::app::runtime::Runtime;
use crate::bridge::connect::connect_bridge;
use crate::bridge::ipc::UnixStreamClient;

pub fn ensure_bridge_connected(
    rt: &mut Runtime,
    socket: &mut Option<Rc<RefCell<UnixStreamClient>>>,
) {
    let disconnected = socket
        .as_ref()
        .map(|s| s.borrow().is_disconnected())
        .unwrap_or(true);

    if !disconnected {
        return;
    }

    if socket.is_some() {
        *socket = None;
        rt.panel.set_shared_socket(None);
    }

    if let Some(sock) = connect_bridge(&mut rt.panel, &rt.bridge_path) {
        *socket = Some(sock);
    }
}
