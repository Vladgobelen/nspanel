//! Соединения панели с nsbridge.
//!
//! Найти сокет, подключить к нему каждый виджет панели, разослать
//! стартовый `{"type":"request"}`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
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

/// Пересоздать все соединения с nsbridge и разослать стартовый запрос.
///
/// Возвращает `true`, если удалось подключить хотя бы один виджет.
pub fn recreate_bridge_connections(
    panel: &mut Panel,
    sockets: &mut HashMap<String, UnixStreamClient>,
    bridge_path: &Path,
) -> bool {
    eprintln!("[nspanel] recreating bridge connections...");
    sockets.clear();

    let mut any_connected = false;
    let ids = panel.widget_ids();
    for id in &ids {
        let mut client = match UnixStreamClient::connect(bridge_path) {
            Ok(c) => c,
            Err(_) => continue,
        };

        let clone = match client.try_clone() {
            Ok(c) => c,
            Err(e) => {
                eprintln!("[nspanel] widget '{}' try_clone failed: {e}", id);
                continue;
            }
        };

        panel.set_socket_for(id, clone);

        let frame = match build_frame(br#"{"type":"request"}"#) {
            Ok(f) => f,
            Err(e) => {
                eprintln!("[nspanel] widget '{}' build_frame failed: {e}", id);
                continue;
            }
        };
        if let Err(e) = client.write_all(&frame) {
            eprintln!("[nspanel] widget '{}' send request failed: {e}", id);
            continue;
        }

        sockets.insert(id.clone(), client);
        any_connected = true;
    }

    if any_connected {
        eprintln!(
            "[nspanel] bridge recreated: {}/{} connected",
            sockets.len(),
            ids.len()
        );
    } else {
        eprintln!("[nspanel] bridge recreate failed: no connections (nsbridge down?)");
    }

    any_connected
}

/// Стартовое подключение. Возвращает `reconnect_at` (или `None`, если
/// подключились).
pub fn initial_connect(
    panel: &mut Panel,
    sockets: &mut HashMap<String, UnixStreamClient>,
    bridge_path: &Path,
) -> Option<Instant> {
    let connected = recreate_bridge_connections(panel, sockets, bridge_path);
    if connected {
        None
    } else {
        Some(Instant::now() + RECONNECT_DELAY)
    }
}