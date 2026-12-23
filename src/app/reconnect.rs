//! Подключение к nsbridge: стартовое и в рантайме.

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::app::runtime::Runtime;
use crate::bridge::connect::{recreate_bridge_connections, RECONNECT_DELAY};
use crate::bridge::ipc::UnixStreamClient;

pub fn initial_connect(
    rt: &mut Runtime,
    sockets: &mut HashMap<String, UnixStreamClient>,
) -> Option<Instant> {
    let connected = recreate_bridge_connections(&mut rt.panel, sockets, &rt.bridge_path);
    if connected {
        None
    } else {
        Some(Instant::now() + RECONNECT_DELAY)
    }
}

pub fn maybe_reconnect(
    rt: &mut Runtime,
    sockets: &mut HashMap<String, UnixStreamClient>,
    reconnect_at: Option<Instant>,
    now: Instant,
) -> Option<Instant> {
    if let Some(t) = reconnect_at {
        if now >= t {
            let ok = recreate_bridge_connections(&mut rt.panel, sockets, &rt.bridge_path);
            return if ok { None } else { Some(now + RECONNECT_DELAY) };
        }
        return reconnect_at;
    }

    if sockets.is_empty() {
        return Some(now + RECONNECT_DELAY);
    }

    None
}