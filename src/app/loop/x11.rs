//! Чтение X11-событий и передача их в панель и виджеты `nstk`.

use nstk::field::Invalidate;
use nstk::geometry::Rect;
use x11rb::protocol::xproto::MotionNotifyEvent;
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
