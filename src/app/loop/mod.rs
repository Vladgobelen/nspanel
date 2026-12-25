//! Главный триггерный poll-цикл панели (`PollTimeout::NONE`, ноль таймеров и поллинга).

pub mod menu_actions;
pub mod panel_drag;
pub mod popup;
pub mod widget_drag;
pub mod x11;

use std::cell::RefCell;
use std::os::fd::AsFd;
use std::rc::Rc;

use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use nstk::DirWatcher;

use crate::app::reconnect::ensure_bridge_connected;
use crate::app::runtime::{Popup, Runtime};
use crate::app::sockets::handle_socket;
use crate::bridge::connect::connect_bridge;
use crate::bridge::ipc::UnixStreamClient;

pub fn run(rt: &mut Runtime) -> Result<(), Box<dyn std::error::Error>> {
    let mut socket: Option<Rc<RefCell<UnixStreamClient>>> =
        connect_bridge(&mut rt.panel, &rt.bridge_path);

    let sock_watcher = rt
        .bridge_path
        .parent()
        .and_then(|dir| DirWatcher::new(dir).ok());

    rt.panel.render(&rt.theme);
    rt.panel.set_locked_state(rt.panel_locked, rt.widgets_locked);

    let mut dragging_panel = false;

    loop {
        let (x11_ready, socket_ready, dir_ready) = {
            let x11_conn = rt.x11.conn.borrow();
            let sock_guard = socket.as_ref().map(|s| s.borrow());

            let mut fds: Vec<PollFd> = Vec::with_capacity(3);
            fds.push(PollFd::new(x11_conn.stream().as_fd(), PollFlags::POLLIN));

            let sock_idx = if let Some(ref sg) = sock_guard {
                let idx = fds.len();
                fds.push(PollFd::new(sg.as_fd(), PollFlags::POLLIN));
                Some(idx)
            } else {
                None
            };

            let dir_idx = if let Some(ref dw) = sock_watcher {
                let idx = fds.len();
                fds.push(PollFd::new(dw.as_fd(), PollFlags::POLLIN));
                Some(idx)
            } else {
                None
            };

            match poll(&mut fds, PollTimeout::NONE) {
                Ok(0) => (false, false, false),
                Ok(_) => {
                    let x_r = fds[0]
                        .revents()
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false);
                    let s_r = sock_idx
                        .and_then(|i| fds.get(i))
                        .and_then(|fd| fd.revents())
                        .map(|r| r.intersects(PollFlags::POLLIN | PollFlags::POLLHUP | PollFlags::POLLERR))
                        .unwrap_or(false);
                    let d_r = dir_idx
                        .and_then(|i| fds.get(i))
                        .and_then(|fd| fd.revents())
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false);
                    (x_r, s_r, d_r)
                }
                Err(nix::errno::Errno::EINTR) => continue,
                Err(e) => return Err(format!("poll failed: {e}").into()),
            }
        };

        if dir_ready {
            if let Some(ref dw) = sock_watcher {
                dw.drain();
            }
        }

        if x11_ready {
            x11::handle_x11_events(rt, &mut dragging_panel)?;
        }

        if socket_ready && handle_socket(rt, &mut socket) {
            rt.tooltip_target = None;
            rt.panel.render(&rt.theme);
            rt.panel.root.clear_dirty();
        }

        if socket.is_none() || dir_ready {
            ensure_bridge_connected(rt, &mut socket);
        }

        if let Some(Popup::Window(p, _)) = rt.popup.as_mut() {
            p.render_if_dirty(&rt.theme);
        }
    }
}
