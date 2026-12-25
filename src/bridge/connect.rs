//! Одно общее соединение панели с nsbridge.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use crate::bridge::ipc::{build_frame, UnixStreamClient};
use crate::panel::Panel;

/// Путь к сокету nsbridge для текущего пользователя.
pub fn socket_path() -> PathBuf {
    let uid = nix::unistd::getuid();
    PathBuf::from(format!("/run/user/{}/nsbridge.sock", uid))
}

/// Установить одно общее соединение с nsbridge, раздать его всем виджетам
/// и отправить один стартовый `{"type":"request"}`.
pub fn connect_bridge(
    panel: &mut Panel,
    bridge_path: &Path,
) -> Option<Rc<RefCell<UnixStreamClient>>> {
    let mut client = UnixStreamClient::connect(bridge_path).ok()?;

    let frame = build_frame(br#"{"type":"request"}"#).ok()?;
    if let Err(e) = client.write_all(&frame) {
        eprintln!("[nspanel] bridge initial request failed: {e}");
        return None;
    }

    let shared = Rc::new(RefCell::new(client));
    panel.set_shared_socket(Some(Rc::clone(&shared)));
    eprintln!("[nspanel] connected to nsbridge (1 shared socket)");
    Some(shared)
}
