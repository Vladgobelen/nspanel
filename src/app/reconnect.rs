//! Событийное восстановление связи с `nsbridge` через `TimerFd` (one-shot 200мс) + `DirWatcher`.

use std::cell::RefCell;
use std::io;
use std::os::fd::{AsFd, BorrowedFd};
use std::rc::Rc;

use nix::sys::time::TimeSpec;
use nix::sys::timerfd::{ClockId, Expiration, TimerFd, TimerFlags, TimerSetTimeFlags};

use crate::app::runtime::Runtime;
use crate::bridge::connect::connect_bridge;
use crate::bridge::ipc::UnixStreamClient;

pub struct BridgeReconnectTrigger {
    tfd: TimerFd,
    armed: bool,
}

impl BridgeReconnectTrigger {
    pub fn new() -> io::Result<Self> {
        let tfd = TimerFd::new(
            ClockId::CLOCK_MONOTONIC,
            TimerFlags::TFD_NONBLOCK | TimerFlags::TFD_CLOEXEC,
        )?;
        Ok(Self { tfd, armed: false })
    }

    pub fn as_fd(&self) -> BorrowedFd<'_> {
        self.tfd.as_fd()
    }

    pub fn arm(&mut self) {
        if !self.armed {
            let _ = self.tfd.set(
                Expiration::OneShot(TimeSpec::new(0, 200_000_000)),
                TimerSetTimeFlags::empty(),
            );
            self.armed = true;
        }
    }

    pub fn disarm(&mut self) {
        if self.armed {
            let _ = self.tfd.wait();
            let _ = self.tfd.unset();
            self.armed = false;
        }
    }
}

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
        eprintln!("[reconnect] dropping disconnected bridge socket");
        *socket = None;
        rt.panel.set_shared_socket(None);
    }

    match connect_bridge(&mut rt.panel, &rt.bridge_path) {
        Some(sock) => {
            eprintln!("[reconnect] connected to nsbridge successfully");
            *socket = Some(sock);
            trigger.disarm();
            true
        }
        None => {
            eprintln!(
                "[reconnect] connect failed (exists={}), arming 200ms retry",
                rt.bridge_path.exists()
            );
            trigger.arm();
            false
        }
    }
}
