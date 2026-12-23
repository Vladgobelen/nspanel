//! Сокеты виджетов.

use std::collections::HashMap;
use std::io::ErrorKind;

use crate::app::runtime::Runtime;
use crate::bridge::ipc::UnixStreamClient;

pub fn handle_sockets(
    rt: &mut Runtime,
    sockets: &mut HashMap<String, UnixStreamClient>,
) -> bool {
    let ids: Vec<String> = sockets.keys().cloned().collect();
    let mut dead: Vec<String> = Vec::new();
    let mut any = false;

    for id in &ids {
        // `WouldBlock` — не EOF: данных пока нет, клиент жив.
        // EOF — только `Ok(0)` или реальная ошибка (не WouldBlock).
        let eof = if let Some(s) = sockets.get_mut(id) {
            match s.peek() {
                Ok(0) => true,
                Ok(_) => false,
                Err(e) if e.kind() == ErrorKind::WouldBlock => false,
                Err(_) => true,
            }
        } else {
            true
        };

        if eof {
            eprintln!("[sockets] eof '{}'", id);
            dead.push(id.clone());
            continue;
        }

        eprintln!("[sockets] ready '{}'", id);
        rt.panel.notify_socket_ready(id, &rt.theme);
        any = true;
    }

    for id in dead {
        sockets.remove(&id);
    }

    if any {
        rt.panel.refresh_sizes();
    }

    rt.panel.is_dirty()
}