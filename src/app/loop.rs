//! Poll-цикл панели.

use std::collections::HashMap;
use std::os::fd::BorrowedFd;
use std::time::Instant;

use nix::poll::{poll, PollFd, PollFlags};

use nstk::field::Invalidate;
use nstk::geometry::Rect;

use crate::app::geometry::{nearest_edge, panel_rect_for, position_str};
use crate::app::poll::timeout_opt;
use crate::app::reconnect::{initial_connect, maybe_reconnect};
use crate::app::runtime::{Popup, Runtime};
use crate::app::sockets::handle_sockets;
use crate::bridge::ipc::UnixStreamClient;
use crate::panel::PanelPosition;
use crate::widget::{EventResult, WidgetEvent};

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
                    handle_x11_events(rt, &mut dragging_panel)?;
                }

                let socket_ready = fds[1..].iter().any(|fd| {
                    fd.revents()
                        .map(|r| r.contains(PollFlags::POLLIN))
                        .unwrap_or(false)
                });
                if socket_ready {
                    if handle_sockets(rt, &mut sockets) {
                        rt.panel.render(&rt.theme);
                    }
                }
            }
            Err(nix::errno::Errno::EINTR) => continue,
            Err(e) => return Err(format!("poll failed: {e}").into()),
        }

        reconnect_at =
            maybe_reconnect(rt, &mut sockets, reconnect_at, Instant::now());

        let now = Instant::now();
        if rt.panel.tick_timers(now, &rt.theme) {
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

fn close_popup_cleanly(rt: &mut Runtime, reason: &str) {
    if let Some(popup) = rt.popup.take() {
        eprintln!("[btn-dbg] close_popup_cleanly: reason={reason}");
        match popup {
            Popup::Menu(mut m) => m.close(),
            Popup::Field(mut f) => {
                f.grab_pointer = false;
                let _ = f.hide();
            }
        }
        let _ = rt.x11.ungrab_pointer();
    }
}

fn apply_panel_edge(rt: &mut Runtime, edge: PanelPosition) {
    if rt.panel.position == edge {
        return;
    }

    let thickness = rt.config.panel.height as i32;
    let rect = panel_rect_for(edge, thickness, rt.screen_w, rt.screen_h);
    let (tl, tr, br, bl) = match edge {
        PanelPosition::Top => (0, 0, 6, 6),
        PanelPosition::Bottom => (6, 6, 0, 0),
        PanelPosition::Right => (6, 0, 0, 6),
        PanelPosition::Left => (0, 6, 6, 0),
    };

    rt.panel.root.set_position(rect.x, rect.y);
    rt.panel.root.set_size(rect.w, rect.h);
    rt.panel.root.set_border_radius_each(tl, tr, br, bl);
    rt.panel.panel_field_mut().set_border_radius_each(tl, tr, br, bl);

    rt.panel.root.layout(Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h));

    rt.panel.position = edge;
    rt.position = edge;
    let vertical = rt.panel.is_vertical();
    let panel_len = rt.panel.panel_len();
    let panel_thick = rt.panel.panel_thickness();

    {
        let panel_idx = rt.panel.panel_idx;
        let children = &mut rt.panel.root.children[panel_idx].children;
        for (i, w) in rt.panel.widgets.iter_mut().enumerate() {
            if let Some(field) = children.get_mut(i) {
                **field = nstk::Field::new(0, 0, 1, 1);
                field.set_draggable(true);
                field.set_drag_button(1);
                if rt.widgets_locked {
                    field.lock_drag();
                } else {
                    field.unlock_drag();
                }
                w.set_panel_position(edge, field, &rt.theme);
                w.refresh_size(field, panel_len, panel_thick, vertical);
                w.render(field, &rt.theme);
            }
        }
    }

    rt.panel.reflow();
    rt.panel.root.layout(Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h));
    rt.panel.root.invalidate(Invalidate::Recursive);
}

fn set_panel_strut(rt: &mut Runtime, edge: PanelPosition) {
    let thickness = rt.config.panel.height as u32;
    let (strut_edge, length) = match edge {
        PanelPosition::Top => (2u32, rt.screen_w as u32),
        PanelPosition::Bottom => (3, rt.screen_w as u32),
        PanelPosition::Left => (0, rt.screen_h as u32),
        PanelPosition::Right => (1, rt.screen_h as u32),
    };
    let _ = rt.panel.root.set_strut(strut_edge, thickness, length);
}

fn has_interactive_widget_at(rt: &Runtime, lx: i32, ly: i32) -> bool {
    let pf = rt.panel.panel_field();
    for (i, child) in pf.children.iter().enumerate() {
        if i >= rt.panel.widgets.len() {
            break;
        }
        if rt.panel.widgets[i].layer() == 1 {
            continue;
        }
        if child.visible && child.rect().contains(lx, ly) {
            return true;
        }
    }
    false
}

fn handle_x11_events(
    rt: &mut Runtime,
    dragging_panel: &mut bool,
) -> Result<(), Box<dyn std::error::Error>> {
    use x11rb::protocol::Event;

    while let Some(ev) = rt.x11.poll_event()? {
        match &ev {
            Event::ButtonPress(e) => {
                eprintln!(
                    "[btn-dbg] PRESS btn={} win=0x{:x} root=({},{}) local=({},{}) state=0x{:x} popup={} drag_panel={} drag_widget={:?} locked=(panel:{},widgets:{})",
                    e.detail,
                    e.event,
                    e.root_x,
                    e.root_y,
                    e.event_x,
                    e.event_y,
                    u16::from(e.state),
                    rt.popup.is_some(),
                    *dragging_panel,
                    rt.panel.widget_drag.map(|d| d.original_index),
                    rt.panel_locked,
                    rt.widgets_locked,
                );
            }
            Event::ButtonRelease(e) => {
                eprintln!(
                    "[btn-dbg] RELEASE btn={} win=0x{:x} root=({},{}) popup={} drag_panel={} drag_widget={:?}",
                    e.detail,
                    e.event,
                    e.root_x,
                    e.root_y,
                    rt.popup.is_some(),
                    *dragging_panel,
                    rt.panel.widget_drag.map(|d| d.original_index),
                );
            }
            Event::LeaveNotify(e) => {
                eprintln!(
                    "[btn-dbg] LEAVE win=0x{:x} mode={:?} detail={:?}",
                    e.event, e.mode, e.detail
                );
            }
            Event::EnterNotify(e) => {
                eprintln!(
                    "[btn-dbg] ENTER win=0x{:x} mode={:?} detail={:?}",
                    e.event, e.mode, e.detail
                );
            }
            _ => {}
        }

        // 1. Попап — первым.
        if rt.popup.is_some() {
            if let Event::ButtonPress(e) = &ev {
                let rx = e.root_x as i32;
                let ry = e.root_y as i32;
                let inside = match rt.popup.as_ref() {
                    Some(Popup::Menu(m)) => m.contains(rx, ry),
                    Some(Popup::Field(p)) => {
                        let (px, py) = (p.x, p.y);
                        rx >= px && rx < px + p.w && ry >= py && ry < ry + p.h
                    }
                    None => false,
                };
                eprintln!("[btn-dbg] popup active: click at ({},{}) inside={}", rx, ry, inside);
                if !inside {
                    close_popup_cleanly(rt, "click_outside");
                    apply_menu_action(rt);
                    let on_panel = rt.panel.area().contains(rx, ry);
                    if !on_panel {
                        eprintln!("[btn-dbg] click outside both popup and panel -> consumed");
                        continue;
                    }
                    eprintln!("[btn-dbg] forwarding click into panel at ({},{})", rx, ry);
                }
            }

            if rt.popup.is_some() {
                let mut handled = false;
                let mut closed = false;

                match rt.popup.as_mut() {
                    Some(Popup::Menu(menu)) => {
                        if menu.handle_event(&ev, &rt.theme) {
                            handled = true;
                            closed = !menu.is_open();
                        }
                    }
                    Some(Popup::Field(p)) => {
                        let pid = p.window_id();
                        let is_popup_event = match &ev {
                            Event::ButtonPress(e) => Some(e.event) == pid,
                            Event::MotionNotify(e) => Some(e.event) == pid,
                            Event::ButtonRelease(e) => Some(e.event) == pid,
                            Event::Expose(e) => Some(e.window) == pid,
                            _ => false,
                        };
                        if is_popup_event {
                            match &ev {
                                Event::ButtonPress(e) => {
                                    let (ax, ay) = (e.root_x as i32, e.root_y as i32);
                                    let (lx, ly) = (ax - p.x, ay - p.y);
                                    let is_drag = p.handle_press(lx, ly, e.detail);
                                    if !is_drag {
                                        p.handle_click(lx, ly, e.detail);
                                    }
                                }
                                Event::MotionNotify(e) => {
                                    let (ax, ay) = (e.root_x as i32, e.root_y as i32);
                                    let (lx, ly) = (ax - p.x, ay - p.y);
                                    p.handle_motion(0, 0, ax, ay);
                                    p.handle_hover(lx, ly);
                                }
                                Event::ButtonRelease(e) => {
                                    let (ax, ay) = (e.root_x as i32, e.root_y as i32);
                                    p.handle_release(e.detail, ax, ay, Some(&rt.theme));
                                }
                                Event::Expose(e) => {
                                    if Some(e.window) == pid {
                                        p.invalidate(Invalidate::Recursive);
                                    }
                                }
                                _ => {}
                            }
                            handled = true;
                        }
                    }
                    None => {}
                }

                if handled {
                    if closed {
                        close_popup_cleanly(rt, "popup_closed_after_event");
                        apply_menu_action(rt);
                    }
                    continue;
                }
            }
        }

        // 2. Drag виджета.
        let mut widget_drag_handled = false;

        match &ev {
            Event::ButtonPress(e) => {
                let x = e.root_x as i32;
                let y = e.root_y as i32;
                if Some(e.event) == rt.panel.root.window_id() {
                    if rt.panel.handle_press(x, y, e.detail) {
                        eprintln!("[btn-dbg] step2: widget drag intercepted PRESS at ({},{})", x, y);
                        if let Some(id) = rt.panel.root.window_id() {
                            let _ = rt.x11.grab_pointer(id);
                        }
                        rt.panel.root.invalidate(Invalidate::Recursive);
                        widget_drag_handled = true;
                    }
                }
            }
            Event::MotionNotify(e) => {
                let x = e.root_x as i32;
                let y = e.root_y as i32;
                if rt.panel.widget_drag.is_some() {
                    if rt.panel.handle_motion(x, y) {
                        rt.panel.root.invalidate(Invalidate::Recursive);
                    }
                    widget_drag_handled = true;
                }
            }
            Event::ButtonRelease(e) => {
                if rt.panel.widget_drag.is_some() {
                    let x = e.root_x as i32;
                    let y = e.root_y as i32;
                    eprintln!("[btn-dbg] step2: widget drag finished at ({},{})", x, y);

                    if let Some(prefs) = rt.panel.handle_release(x, y) {
                        rt.panel.reflow();
                        if let Err(err) = rt.config.widgets.save_all(&prefs) {
                            eprintln!("[drag-release] save_all FAILED: {err}");
                        }
                    }

                    let _ = rt.x11.ungrab_pointer();
                    rt.panel.root.invalidate(Invalidate::Recursive);
                    widget_drag_handled = true;
                }
            }
            _ => {}
        }

        if widget_drag_handled {
            if rt.panel.is_dirty() {
                let rect = Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
                rt.panel.root.layout(rect);
                rt.panel.render(&rt.theme);
                rt.panel.root.clear_dirty();
            }
            continue;
        }

        // 3. Перетаскивание самой Dock-панели к краям экрана.
        match &ev {
            Event::ButtonPress(e) => {
                if Some(e.event) == rt.panel.root.window_id()
                    && e.detail == 1
                    && !rt.panel_locked
                {
                    let lx = e.root_x as i32 - rt.panel.area().x;
                    let ly = e.root_y as i32 - rt.panel.area().y;
                    if !has_interactive_widget_at(rt, lx, ly) {
                        eprintln!("[btn-dbg] step3: panel drag intercepted PRESS at local=({},{})", lx, ly);
                        *dragging_panel = true;
                        let _ = rt.panel.root.clear_strut();
                        if let Some(id) = rt.panel.root.window_id() {
                            let _ = rt.x11.grab_pointer(id);
                        }
                        continue;
                    }
                }
            }
            Event::MotionNotify(e) => {
                if *dragging_panel {
                    let rx = e.root_x as i32;
                    let ry = e.root_y as i32;
                    let cursor_rect = Rect::new(rx, ry, 1, 1);
                    let edge = nearest_edge(cursor_rect, rt.screen_w, rt.screen_h);
                    apply_panel_edge(rt, edge);
                    rt.panel.render(&rt.theme);
                    rt.panel.root.clear_dirty();
                    continue;
                }
            }
            Event::ButtonRelease(e) => {
                if *dragging_panel && e.detail == 1 {
                    eprintln!("[btn-dbg] step3: panel drag finished");
                    *dragging_panel = false;
                    let _ = rt.x11.ungrab_pointer();
                    let rx = e.root_x as i32;
                    let ry = e.root_y as i32;
                    let cursor_rect = Rect::new(rx, ry, 1, 1);
                    let edge = nearest_edge(cursor_rect, rt.screen_w, rt.screen_h);
                    apply_panel_edge(rt, edge);
                    set_panel_strut(rt, edge);
                    let pos_str = position_str(edge);
                    if let Err(err) = rt.config.save_panel_position(pos_str) {
                        eprintln!("[config] save_panel_position error: {err}");
                    }
                    rt.panel.render(&rt.theme);
                    rt.panel.root.clear_dirty();
                    continue;
                }
            }
            _ => {}
        }

        // 4. Обычные события — виджетам через Panel::dispatch.
        let widget_result = match &ev {
            Event::ButtonPress(e) => {
                let x = e.root_x as i32;
                let y = e.root_y as i32;
                let res = rt.panel.dispatch(
                    WidgetEvent::Click { x, y, root_x: x, root_y: y, button: e.detail },
                    &rt.theme,
                );
                eprintln!(
                    "[btn-dbg] step4: Panel::dispatch Click ({},{}) -> {:?}",
                    x,
                    y,
                    std::mem::discriminant(&res)
                );
                Some(res)
            }
            Event::ButtonRelease(e) => {
                let x = e.root_x as i32;
                let y = e.root_y as i32;
                Some(rt.panel.dispatch(
                    WidgetEvent::Release { x, y, root_x: x, root_y: y, button: e.detail },
                    &rt.theme,
                ))
            }
            Event::MotionNotify(e) => {
                let x = e.root_x as i32;
                let y = e.root_y as i32;
                Some(rt.panel.dispatch(
                    WidgetEvent::Hover { x, y, root_x: x, root_y: y },
                    &rt.theme,
                ))
            }
            Event::LeaveNotify(_) => Some(rt.panel.dispatch(WidgetEvent::HoverLeave, &rt.theme)),
            _ => None,
        };

        if let Some(result) = widget_result {
            match result {
                EventResult::OpenMenu(menu) => {
                    eprintln!("[btn-dbg] step4: opening Popup::Menu");
                    rt.popup = Some(Popup::Menu(menu));
                }
                EventResult::OpenPopup(field) => {
                    eprintln!("[btn-dbg] step4: opening Popup::Field");
                    rt.popup = Some(Popup::Field(field));
                }
                EventResult::ClosePopup => {
                    close_popup_cleanly(rt, "widget_result_close");
                }
                EventResult::Quit => std::process::exit(0),
                r if r.needs_render() => {
                    rt.panel.render(&rt.theme);
                }
                _ => {}
            }
        }

        // 5. Expose / Configure для root.
        if let Event::Expose(e) = &ev {
            if Some(e.window) == rt.panel.root.window_id() {
                rt.panel.root.invalidate(Invalidate::Recursive);
            }
        }
        if let Event::ConfigureNotify(e) = &ev {
            if Some(e.window) == rt.panel.root.window_id() && !*dragging_panel {
                rt.panel.root.sync_geometry(
                    e.x as i32, e.y as i32, e.width as i32, e.height as i32,
                );
                rt.panel.refresh_sizes();
            }
        }

        if rt.panel.is_dirty() {
            let rect = Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
            rt.panel.root.layout(rect);
            rt.panel.render(&rt.theme);
            rt.panel.root.clear_dirty();
        }
    }
    Ok(())
}

fn apply_menu_action(rt: &mut Runtime) {
    let mut a = rt.menu_action.borrow_mut();
    if a.toggle_panel_lock {
        rt.panel_locked = !rt.panel_locked;
        if rt.panel_locked {
            rt.panel.root.lock_drag();
        } else {
            rt.panel.root.unlock_drag();
        }
        rt.panel
            .set_locked_state(rt.panel_locked, rt.widgets_locked);
        let _ = rt
            .config
            .save_locked_state(rt.panel_locked, rt.widgets_locked);
        a.toggle_panel_lock = false;
    }
    if a.toggle_widgets_lock {
        rt.widgets_locked = !rt.widgets_locked;
        rt.panel.widgets_locked = rt.widgets_locked;
        rt.panel
            .set_locked_state(rt.panel_locked, rt.widgets_locked);
        let _ = rt
            .config
            .save_locked_state(rt.panel_locked, rt.widgets_locked);
        a.toggle_widgets_lock = false;
    }
}
