//! Главный poll-цикл панели.

pub mod keys;
pub mod panel_drag;
pub mod popup;
pub mod widget_drag;
pub mod x11;

use std::collections::HashMap;
use std::os::fd::BorrowedFd;
use std::time::Instant;

use nix::poll::{poll, PollFd, PollFlags};

use crate::app::poll::timeout_opt;
use crate::app::reconnect::{initial_connect, maybe_reconnect};
use crate::app::runtime::{Popup, Runtime};
use crate::app::sockets::handle_sockets;
use crate::bridge::ipc::UnixStreamClient;

pub fn run(rt: &mut Runtime) -> Result<(), Box<dyn std::error::Error>> {
    let mut sockets: HashMap<String, UnixStreamClient> = HashMap::new();
    let mut reconnect_at = initial_connect(rt, &mut sockets);

    rt.panel.render(&rt.theme);
    rt.panel.set_locked_state(rt.panel_locked, rt.widgets_locked);

    let mut dragging_panel = false;

    loop {
        let x11_fd = rt.x11.as_raw_fd();
        let mut fds: Vec<PollFd> = Vec::with_capacity(1 + sockets.len());
        fds.push(PollFd::new(
            unsafe { BorrowedFd::borrow_raw(x11_fd) },
            PollFlags::POLLIN,
        ));
        let socket_ids: Vec<String> = sockets.keys().cloned().collect();
        for id in &socket_ids {
            if let Some(s) = sockets.get(id) {
                fds.push(PollFd::new(
                    unsafe { BorrowedFd::borrow_raw(s.as_raw_fd()) },
                    PollFlags::POLLIN,
                ));
            }
        }

        let mut deadline: Option<Instant> = rt.panel.next_tick();
        if let Some(t) = reconnect_at {
            deadline = Some(match deadline {
                Some(d) => d.min(t),
                None => t,
            });
        }
        let poll_timeout = timeout_opt(deadline);

        match poll(&mut fds, poll_timeout) {
            Ok(0) => {}
            Ok(_) => {
                if fds[0]
                    .revents()
                    .map(|r| r.contains(PollFlags::POLLIN))
                    .unwrap_or(false)
                {
                    x11::handle_x11_events(rt, &mut dragging_panel)?;
                }

                let socket_ready = fds[1..].iter().any(|fd| {
                    fd.revents()
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false)
                });
                if socket_ready && handle_sockets(rt, &mut sockets) {
                    rt.panel.render(&rt.theme);
                }
            }
            Err(nix::errno::Errno::EINTR) => continue,
            Err(e) => return Err(format!("poll failed: {e}").into()),
        }

        reconnect_at = maybe_reconnect(rt, &mut sockets, reconnect_at, Instant::now());

        let now = Instant::now();
        if rt.panel.tick_timers(now, &rt.theme) && rt.panel.is_dirty() {
            rt.panel.render(&rt.theme);
        }

        if let Some(Popup::Field(p)) = rt.popup.as_mut() {
            if p.is_dirty() {
                p.render(&rt.theme);
                p.clear_dirty();
            }
        }
    }
}
