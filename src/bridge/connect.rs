//! Одно общее соединение панели с nsbridge.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use crate::bridge::ipc::{build_frame, UnixStreamClient};
use crate::panel::Panel;

/// Задержка перед повторной попыткой подключиться к nsbridge.
pub const RECONNECT_DELAY: Duration = Duration::from_secs(1);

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

/// Стартовое подключение.
pub fn initial_connect(
    panel: &mut Panel,
    bridge_path: &Path,
) -> (Option<Rc<RefCell<UnixStreamClient>>>, Option<Instant>) {
    match connect_bridge(panel, bridge_path) {
        Some(sock) => (Some(sock), None),
        None => (None, Some(Instant::now() + RECONNECT_DELAY)),
    }
}
