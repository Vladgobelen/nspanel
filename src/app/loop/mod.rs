//! Главный триггерный poll-цикл панели (`PollTimeout::NONE`) с поддержкой `timerfd` виджетов.

pub mod menu_actions;
pub mod panel_drag;
pub mod widget_drag;
pub mod x11;

use std::cell::RefCell;
use std::os::fd::AsFd;
use std::rc::Rc;

use nix::poll::{poll, PollFd, PollFlags, PollTimeout};
use nstk::field::Invalidate;
use nstk::DirWatcher;

use crate::app::reconnect::{try_reconnect_bridge, BridgeReconnectTrigger};
use crate::app::runtime::Runtime;
use crate::app::sockets::handle_socket;
use crate::bridge::ipc::UnixStreamClient;

use menu_actions::flush_panel_commands;

pub fn run(rt: &mut Runtime) -> Result<(), Box<dyn std::error::Error>> {
    let mut reconnect_trigger = BridgeReconnectTrigger::new()?;
    let mut socket: Option<Rc<RefCell<UnixStreamClient>>> = None;

    let sock_watcher = rt
        .bridge_path
        .parent()
        .and_then(|dir| DirWatcher::new(dir).ok());

    try_reconnect_bridge(rt, &mut socket, &mut reconnect_trigger);
    rt.shared_socket = socket.as_ref().map(Rc::clone);

    if !rt.panel_hidden {
        rt.panel.render(&rt.theme);
    }
    rt.panel.sync_flags(
        rt.panel_locked,
        rt.widgets_locked,
        rt.panel_centered,
        rt.auto_hide,
    );
    rt.sync_host_state();

    let mut dragging_panel = false;

    loop {
        let (x11_ready, socket_ready, dir_ready, trigger_ready, ready_timers) = {
            let x11_conn = rt.x11.conn.borrow();
            let sock_guard = socket.as_ref().map(|s| s.borrow());

            let mut fds: Vec<PollFd> = Vec::with_capacity(8);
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

            let mut timer_entries: Vec<(usize, usize)> = Vec::new();
            for (w_idx, w) in rt.panel.widgets.iter().enumerate() {
                if let Some(tfd) = w.timer_fd() {
                    let p_idx = fds.len();
                    fds.push(PollFd::new(tfd, PollFlags::POLLIN));
                    timer_entries.push((w_idx, p_idx));
                }
            }

            match poll(&mut fds, PollTimeout::NONE) {
                Ok(0) => (false, false, false, false, Vec::new()),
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

                    let mut timers = Vec::new();
                    for (w_idx, p_idx) in timer_entries {
                        let fired = fds
                            .get(p_idx)
                            .and_then(|fd| fd.revents())
                            .map(|r| r.intersects(PollFlags::POLLIN | PollFlags::POLLERR))
                            .unwrap_or(false);
                        if fired {
                            timers.push(w_idx);
                        }
                    }

                    (x_r, s_r, d_r, t_r, timers)
                }
                Err(nix::errno::Errno::EINTR) => continue,
                Err(e) => return Err(format!("poll failed: {e}").into()),
            }
        };

        if trigger_ready {
            reconnect_trigger.disarm();
        }

        if dir_ready {
            if let Some(ref dw) = sock_watcher {
                let _ = dw.drain();
            }
        }

        if x11_ready {
            x11::handle_x11_events(rt, &mut dragging_panel)?;
        }

        if !ready_timers.is_empty() {
            let mut any_dirty = false;
            {
                let children = &mut rt.panel.root.children[rt.panel.panel_idx].children;
                for w_idx in ready_timers {
                    if w_idx < rt.panel.widgets.len() {
                        if let Some(field) = children.get_mut(w_idx) {
                            if rt.panel.widgets[w_idx].handle_timer(field, &rt.theme) {
                                field.invalidate(Invalidate::Recursive);
                                any_dirty = true;
                            }
                        }
                    }
                }
            }
            flush_panel_commands(rt);
            if any_dirty {
                rt.panel.root.mark_dirty();
                if !rt.panel_hidden {
                    rt.panel.render(&rt.theme);
                }
                rt.panel.root.clear_dirty();
            }
        }

        if socket_ready {
            let dirty = handle_socket(rt, &mut socket);
            rt.shared_socket = socket.as_ref().map(Rc::clone);
            if dirty {
                let rect = nstk::Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
                rt.panel.root.layout(rect);
                if !rt.panel_hidden {
                    rt.panel.render(&rt.theme);
                }
                rt.panel.root.clear_dirty();
            }
            if socket.is_none() {
                reconnect_trigger.arm();
            }
        }

        if socket.is_none() && (dir_ready || trigger_ready) {
            try_reconnect_bridge(rt, &mut socket, &mut reconnect_trigger);
            rt.shared_socket = socket.as_ref().map(Rc::clone);
        }

        if !rt.panel_hidden {
            rt.panel.render_widget_overlays(&rt.theme);
        }
        rt.evaluate_auto_hide(dragging_panel);
    }
}
