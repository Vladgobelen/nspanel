//! Главный триггерный poll-цикл панели (`PollTimeout::NONE`, ноль таймеров и поллинга).

pub mod keys;
pub mod panel_drag;
pub mod popup;
pub mod widget_drag;
pub mod x11;

use std::cell::RefCell;
use std::os::fd::AsFd;
use std::rc::Rc;
use std::time::Instant;

use nix::poll::{poll, PollFd, PollFlags, PollTimeout};

use crate::app::reconnect::maybe_reconnect;
use crate::app::runtime::{Popup, Runtime};
use crate::app::sockets::handle_socket;
use crate::bridge::connect::initial_connect;
use crate::bridge::ipc::UnixStreamClient;

pub fn run(rt: &mut Runtime) -> Result<(), Box<dyn std::error::Error>> {
    let (mut socket, mut reconnect_at): (Option<Rc<RefCell<UnixStreamClient>>>, Option<Instant>) =
        initial_connect(&mut rt.panel, &rt.bridge_path);

    rt.panel.render(&rt.theme);
    rt.panel.set_locked_state(rt.panel_locked, rt.widgets_locked);

    let mut dragging_panel = false;

    loop {
        let (x11_ready, socket_ready) = {
            let x11_conn = rt.x11.conn.borrow();
            let sock_guard = socket.as_ref().map(|s| s.borrow());

            let mut fds: Vec<PollFd> = Vec::with_capacity(2);
            fds.push(PollFd::new(x11_conn.stream().as_fd(), PollFlags::POLLIN));
            if let Some(ref sg) = sock_guard {
                fds.push(PollFd::new(sg.as_fd(), PollFlags::POLLIN));
            }

            match poll(&mut fds, PollTimeout::NONE) {
                Ok(0) => (false, false),
                Ok(_) => {
                    let x_r = fds[0]
                        .revents()
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false);
                    let s_r = fds
                        .get(1)
                        .and_then(|fd| fd.revents())
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false);
                    (x_r, s_r)
                }
                Err(nix::errno::Errno::EINTR) => continue,
                Err(e) => return Err(format!("poll failed: {e}").into()),
            }
        };

        if x11_ready {
            x11::handle_x11_events(rt, &mut dragging_panel)?;
        }

        if socket_ready && handle_socket(rt, &mut socket) {
            rt.tooltip_target = None;
            rt.panel.render(&rt.theme);
            rt.panel.root.clear_dirty();
        }

        reconnect_at = maybe_reconnect(rt, &mut socket, reconnect_at, Instant::now());

        if let Some(Popup::Field(p, _)) = rt.popup.as_mut() {
            if p.is_dirty() {
                p.render(&rt.theme);
                p.clear_dirty();
            }
        }
    }
}
