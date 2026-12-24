//! Подключение и переподключение виджетов к `nsbridge`.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::app::runtime::Runtime;
use crate::bridge::connect::recreate_bridge_connections;
use crate::bridge::ipc::UnixStreamClient;

pub fn initial_connect(
    rt: &mut Runtime,
    sockets: &mut HashMap<String, UnixStreamClient>,
) -> Option<Instant> {
    if recreate_bridge_connections(&mut rt.panel, sockets, &rt.bridge_path) {
        None
    } else {
        Some(Instant::now() + Duration::from_secs(2))
    }
}

pub fn maybe_reconnect(
    rt: &mut Runtime,
    sockets: &mut HashMap<String, UnixStreamClient>,
    reconnect_at: Option<Instant>,
    now: Instant,
) -> Option<Instant> {
    let expected = rt.panel.widget_count();
    let any_disconnected =
        sockets.len() < expected || sockets.values().any(|s| s.is_disconnected());

    if any_disconnected {
        if let Some(due) = reconnect_at {
            if now < due {
                return Some(due);
            }
        }
        if recreate_bridge_connections(&mut rt.panel, sockets, &rt.bridge_path) {
            return None;
        } else {
            return Some(now + Duration::from_secs(1));
        }
    }

    let due = reconnect_at?;
    if now < due {
        return Some(due);
    }

    if recreate_bridge_connections(&mut rt.panel, sockets, &rt.bridge_path) {
        None
    } else {
        Some(now + Duration::from_secs(1))
    }
}
