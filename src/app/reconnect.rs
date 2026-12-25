//! Событийное восстановление связи с `nsbridge` через `eventfd` + `DirWatcher` (ноль таймеров).

use std::cell::RefCell;
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::rc::Rc;

use nix::sys::eventfd::{EfdFlags, EventFd};

use crate::app::runtime::Runtime;
use crate::bridge::connect::connect_bridge;
use crate::bridge::ipc::UnixStreamClient;

pub struct BridgeReconnectTrigger {
    efd: EventFd,
    armed: bool,
}

impl BridgeReconnectTrigger {
    pub fn new() -> io::Result<Self> {
        let efd = EventFd::from_value_and_flags(0, EfdFlags::EFD_NONBLOCK | EfdFlags::EFD_CLOEXEC)?;
        Ok(Self { efd, armed: false })
    }

    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.efd.as_fd()
    }

    /// Взвести триггер: разбудить `poll` для повторной попытки подключения.
    pub fn arm(&mut self) {
        if !self.armed {
            let _ = self.efd.write(1);
            self.armed = true;
        }
    }

    /// Сбросить триггер после срабатывания `poll`.
    pub fn disarm(&mut self) {
        if self.armed {
            let _ = self.efd.read();
            self.armed = false;
        }
    }
}

/// Попытаться восстановить соединение с `nsbridge`.
/// Возвращает `true`, если соединение установлено.
/// Если сокет существует, но временно недоступен (идёт перезапуск моста),
/// автоматически взводит `trigger`, чтобы цикл продолжал попытки без таймеров.
pub fn try_reconnect_bridge(
    rt: &mut Runtime,
    socket: &mut Option<Rc<RefCell<UnixStreamClient>>>,
    trigger: &mut BridgeReconnectTrigger,
) -> bool {
    let disconnected = socket
        .as_ref()
        .map(|s| s.borrow().is_disconnected())
        .unwrap_or(true);

    if !disconnected {
        trigger.disarm();
        return true;
    }

    if socket.is_some() {
        *socket = None;
        rt.panel.set_shared_socket(None);
    }

    match connect_bridge(&mut rt.panel, &rt.bridge_path) {
        Some(sock) => {
            *socket = Some(sock);
            trigger.disarm();
            true
        }
        None => {
            if rt.bridge_path.exists() {
                trigger.arm();
            } else {
                trigger.disarm();
            }
            false
        }
    }
}
