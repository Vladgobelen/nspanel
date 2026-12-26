//! Чтение X11-событий и передача их в панель и виджеты `nstk` (включая XDND).

use nstk::field::Invalidate;
use nstk::geometry::Rect;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{
    ClientMessageData, ClientMessageEvent, ConnectionExt as _, EventMask, MotionNotifyEvent,
};
use x11rb::protocol::Event;

use crate::app::runtime::Runtime;

use super::menu_actions::flush_panel_commands;
use super::panel_drag::handle_panel_drag;
use super::widget_drag::handle_widget_drag;

pub fn handle_x11_events(
    rt: &mut Runtime,
    dragging_panel: &mut bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pending_motion: Option<MotionNotifyEvent> = None;

    while let Some(ev) = rt.x11.poll_event()? {
        if let Event::ClientMessage(e) = &ev {
            if handle_xdnd_message(rt, e) {
                continue;
            }
        }

        if let Event::EnterNotify(e) = &ev {
            if e.event == rt.edge_sensor.win {
                rt.pointer_inside_panel = true;
                rt.reveal_panel();
                continue;
            }
            if Some(e.event) == rt.panel.root.window_id() {
                rt.pointer_inside_panel = true;
            }
        }

        if let Event::ConfigureNotify(e) = &ev {
            if e.window != rt.edge_sensor.win
                && Some(e.window) != rt.panel.root.window_id()
                && rt.auto_hide
                && rt.panel_hidden
            {
                rt.edge_sensor.raise();
            }
        }

        if let Event::MapNotify(e) = &ev {
            if e.window != rt.edge_sensor.win
                && Some(e.window) != rt.panel.root.window_id()
                && rt.auto_hide
                && rt.panel_hidden
            {
                rt.edge_sensor.raise();
            }
        }

        if let Event::PropertyNotify(e) = &ev {
            if e.window == rt.x11.root
                && (e.atom == rt.atom_panel_locked || e.atom == rt.atom_widgets_locked)
            {
                rt.sync_locks_from_x11();
                continue;
            }
        }

        if rt.panel.handle_widget_hotkeys(&ev, &rt.theme) {
            flush_panel_commands(rt);
            continue;
        }

        if rt.panel.handle_widget_overlays(&ev, &rt.theme) {
            flush_panel_commands(rt);
            continue;
        }

        if handle_widget_drag(rt, &ev) {
            continue;
        }

        if handle_panel_drag(rt, &ev, dragging_panel) {
            continue;
        }

        if let Event::MotionNotify(e) = ev {
            if Some(e.event) == rt.panel.root.window_id() {
                pending_motion = Some(e);
                continue;
            }
            flush_pending_motion(rt, &mut pending_motion, *dragging_panel);
            dispatch_event(rt, &Event::MotionNotify(e), *dragging_panel);
            continue;
        }

        flush_pending_motion(rt, &mut pending_motion, *dragging_panel);
        dispatch_event(rt, &ev, *dragging_panel);

        if let Event::Expose(e) = &ev {
            if Some(e.window) == rt.panel.root.window_id() {
                rt.panel.root.invalidate(Invalidate::Recursive);
            } else {
                rt.panel.handle_tooltip_expose(e.window, &rt.theme);
            }
        }

        if let Event::ConfigureNotify(e) = &ev {
            if Some(e.window) == rt.panel.root.window_id() && !*dragging_panel {
                rt.panel.root.sync_geometry(
                    e.x as i32,
                    e.y as i32,
                    e.width as i32,
                    e.height as i32,
                );
                if rt.panel.refresh_sizes() {
                    if rt.panel_centered {
                        rt.sync_panel_window_geometry();
                        rt.panel.reflow();
                    }
                    rt.panel.rerender_all(&rt.theme);
                }
            }
        }
    }

    flush_pending_motion(rt, &mut pending_motion, *dragging_panel);
    flush_panel_commands(rt);

    if rt.panel.is_dirty() {
        let rect = Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
        rt.panel.root.layout(rect);
        if !rt.panel_hidden {
            rt.panel.render(&rt.theme);
        }
        rt.panel.root.clear_dirty();
    }

    Ok(())
}

fn dispatch_widget_custom(rt: &mut Runtime, idx: usize, msg: &str) {
    if idx >= rt.panel.widgets.len() {
        return;
    }
    let field = &mut rt.panel.root.children[rt.panel.panel_idx].children[idx];
    if rt.panel.widgets[idx].handle_custom(field, msg, &rt.theme) {
        field.invalidate(Invalidate::Recursive);
        rt.panel.root.mark_dirty();
    }
    flush_panel_commands(rt);
}

fn clear_last_dnd_hover(rt: &mut Runtime) {
    if let Some(prev_idx) = rt.last_dnd_hover.take() {
        dispatch_widget_custom(rt, prev_idx, "dnd_leave");
    }
}

fn handle_xdnd_message(rt: &mut Runtime, e: &ClientMessageEvent) -> bool {
    let data = e.data.as_data32();

    if e.type_ == rt.xdnd.enter {
        rt.pointer_inside_panel = true;
        clear_last_dnd_hover(rt);
        return true;
    }

    if e.type_ == rt.xdnd.leave {
        clear_last_dnd_hover(rt);
        return true;
    }

    if e.type_ == rt.xdnd.position {
        rt.pointer_inside_panel = true;
        let source_win = data[0];
        let packed_xy = data[2];
        let rx = (packed_xy >> 16) as i16 as i32;
        let ry = (packed_xy & 0xFFFF) as i16 as i32;

        let area = rt.panel.area();
        let lx = rx - area.x;
        let ly = ry - area.y;

        let cur_idx = rt.panel.widget_index_at(lx, ly);
        if rt.last_dnd_hover != cur_idx {
            clear_last_dnd_hover(rt);
            rt.last_dnd_hover = cur_idx;
        }

        if let Some(idx) = cur_idx {
            let (wlx, wly) = rt.panel.local_at(idx, lx, ly);
            let msg = format!("dnd_hover:{wlx}:{wly}");
            dispatch_widget_custom(rt, idx, &msg);
        }

        if let Some(panel_wid) = rt.panel.root.window_id() {
            let status = ClientMessageEvent::new(
                32,
                source_win,
                rt.xdnd.status,
                ClientMessageData::from([panel_wid, 0u32, 0u32, 0u32, 0u32]),
            );
            let conn = rt.x11.conn.borrow();
            let _ = conn.send_event(false, source_win, EventMask::NO_EVENT, status);
            let _ = conn.flush();
        }
        return true;
    }

    if e.type_ == rt.xdnd.drop {
        clear_last_dnd_hover(rt);
        let source_win = data[0];
        if let Some(panel_wid) = rt.panel.root.window_id() {
            let finished = ClientMessageEvent::new(
                32,
                source_win,
                rt.xdnd.finished,
                ClientMessageData::from([panel_wid, 0u32, 0u32, 0u32, 0u32]),
            );
            let conn = rt.x11.conn.borrow();
            let _ = conn.send_event(false, source_win, EventMask::NO_EVENT, finished);
            let _ = conn.flush();
        }
        return true;
    }

    false
}

fn flush_pending_motion(
    rt: &mut Runtime,
    pending: &mut Option<MotionNotifyEvent>,
    dragging_panel: bool,
) {
    if let Some(e) = pending.take() {
        dispatch_event(rt, &Event::MotionNotify(e), dragging_panel);
    }
}

fn dispatch_event(rt: &mut Runtime, ev: &Event, dragging_panel: bool) {
    let allow_tooltip = !dragging_panel && rt.panel.widget_drag.is_none();
    match ev {
        Event::ButtonPress(e) => {
            if rt.panel.area().contains(e.root_x as i32, e.root_y as i32) {
                rt.pointer_inside_panel = true;
            }
            rt.panel.dispatch_click(
                e.root_x as i32,
                e.root_y as i32,
                e.detail,
                &rt.theme,
            );
        }
        Event::MotionNotify(e) => {
            let rx = e.root_x as i32;
            let ry = e.root_y as i32;
            rt.pointer_inside_panel = rt.panel.area().contains(rx, ry);
            rt.panel.dispatch_hover(
                rx,
                ry,
                allow_tooltip,
                &rt.theme,
            );
        }
        Event::LeaveNotify(e) => {
            if Some(e.event) == rt.panel.root.window_id() {
                let inside = rt.panel.area().contains(e.root_x as i32, e.root_y as i32);
                rt.pointer_inside_panel = inside;
                if !inside {
                    rt.panel.dispatch_leave(&rt.theme);
                }
            }
        }
        _ => {}
    }
    flush_panel_commands(rt);
}
