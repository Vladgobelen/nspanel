//! Главный триггерный poll-цикл панели (`PollTimeout::NONE`) с отладкой IPC/X11.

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

use crate::app::reconnect::{try_reconnect_bridge, BridgeReconnectTrigger};
use crate::app::runtime::{Popup, Runtime};
use crate::app::sockets::handle_socket;
use crate::bridge::ipc::UnixStreamClient;

pub fn run(rt: &mut Runtime) -> Result<(), Box<dyn std::error::Error>> {
    let mut reconnect_trigger = BridgeReconnectTrigger::new()?;
    let mut socket: Option<Rc<RefCell<UnixStreamClient>>> = None;

    let sock_watcher = rt
        .bridge_path
        .parent()
        .and_then(|dir| DirWatcher::new(dir).ok());

    eprintln!(
        "[loop] starting poll loop, bridge_path={:?}, watcher={}",
        rt.bridge_path,
        sock_watcher.is_some()
    );

    try_reconnect_bridge(rt, &mut socket, &mut reconnect_trigger);

    rt.panel.render(&rt.theme);
    rt.panel.set_locked_state(rt.panel_locked, rt.widgets_locked);

    let mut dragging_panel = false;

    loop {
        let (x11_ready, socket_ready, dir_ready, trigger_ready) = {
            let x11_conn = rt.x11.conn.borrow();
            let sock_guard = socket.as_ref().map(|s| s.borrow());

            let mut fds: Vec<PollFd> = Vec::with_capacity(4);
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

            let trig_idx = fds.len();
            fds.push(PollFd::new(reconnect_trigger.as_fd(), PollFlags::POLLIN));

            match poll(&mut fds, PollTimeout::NONE) {
                Ok(0) => (false, false, false, false),
                Ok(_) => {
                    let x_r = fds[0]
                        .revents()
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false);
                    let s_r = sock_idx
                        .and_then(|i| fds.get(i))
                        .and_then(|fd| fd.revents())
                        .map(|r| {
                            r.intersects(PollFlags::POLLIN | PollFlags::POLLHUP | PollFlags::POLLERR)
                        })
                        .unwrap_or(false);
                    let d_r = dir_idx
                        .and_then(|i| fds.get(i))
                        .and_then(|fd| fd.revents())
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false);
                    let t_r = fds
                        .get(trig_idx)
                        .and_then(|fd| fd.revents())
                        .map(|r| r.intersects(PollFlags::POLLIN | PollFlags::POLLERR))
                        .unwrap_or(false);
                    (x_r, s_r, d_r, t_r)
                }
                Err(nix::errno::Errno::EINTR) => continue,
                Err(e) => return Err(format!("poll failed: {e}").into()),
            }
        };

        if trigger_ready {
            eprintln!("[loop] reconnect_trigger fired");
            reconnect_trigger.disarm();
        }

        if dir_ready {
            if let Some(ref dw) = sock_watcher {
                if dw.drain() {
                    eprintln!("[loop] dir_watcher event in {:?}", rt.bridge_path.parent());
                }
            }
        }

        if x11_ready {
            x11::handle_x11_events(rt, &mut dragging_panel)?;
        }

        if socket_ready {
            let dirty = handle_socket(rt, &mut socket);
            if dirty {
                rt.tooltip_target = None;
                let rect = nstk::Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
                rt.panel.root.layout(rect);
                rt.panel.render(&rt.theme);
                rt.panel.root.clear_dirty();
            }
            if socket.is_none() {
                eprintln!("[loop] socket became None after handle_socket, arming trigger");
                reconnect_trigger.arm();
            }
        }

        if socket.is_none() && (dir_ready || trigger_ready) {
            try_reconnect_bridge(rt, &mut socket, &mut reconnect_trigger);
        }

        if let Some(Popup::Window(p, _)) = rt.popup.as_mut() {
            p.render_if_dirty(&rt.theme);
        }
    }
}
