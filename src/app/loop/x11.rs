//! Чтение и диспетчеризация X11-событий панели + глобальные хоткеи виджетов.

use std::rc::Rc;

use mlua::Table;
use nstk::field::Invalidate;
use nstk::geometry::Rect;
use nstk::{PopupPlacement, Tooltip};
use x11rb::protocol::xproto::MotionNotifyEvent;
use x11rb::protocol::Event;

use crate::app::runtime::{Popup, Runtime};
use crate::panel::PanelPosition;
use crate::widget::lua::field_lua::sync_popup_from_table;
use crate::widget::{EventResult, WidgetEvent};

use super::panel_drag::handle_panel_drag;
use super::popup::{close_popup_cleanly, grab_popup_keyboard, handle_popup_event};
use super::widget_drag::handle_widget_drag;

pub fn hide_tooltip(rt: &mut Runtime) {
    rt.tooltip_target = None;
    if let Some(tt) = rt.tooltip.as_mut() {
        tt.hide();
    }
}

fn is_capturing_hotkey(rt: &Runtime) -> bool {
    if let Some(Popup::Field(_, Some((_, state_key)))) = rt.popup.as_ref() {
        if let Ok(st) = rt.lua.registry_value::<Table>(state_key) {
            if let Ok(cap) = st.get::<String>("capturing_hotkey") {
                return !cap.is_empty();
            }
        }
    }
    false
}

pub fn refresh_open_popup_after_hotkey(rt: &mut Runtime) {
    if let Some(Popup::Field(p, Some((tbl_key, state_key)))) = rt.popup.as_mut() {
        if let (Ok(tbl), Ok(st)) = (
            rt.lua.registry_value::<Table>(tbl_key),
            rt.lua.registry_value::<Table>(state_key),
        ) {
            if let Ok(on_sync) = tbl.get::<mlua::Function>("on_sync") {
                let _ = on_sync.call::<()>(&st);
            }
            sync_popup_from_table(&tbl, p, &rt.lua, &st);
            p.invalidate(Invalidate::Recursive);
            p.render(&rt.theme);
            p.clear_dirty();
        }
    }
}

fn update_tooltip_at(rt: &mut Runtime, root_x: i32, root_y: i32) {
    if rt.popup.is_some() || rt.panel.widget_drag.is_some() {
        hide_tooltip(rt);
        return;
    }

    let area = rt.panel.area();
    if !area.contains(root_x, root_y) {
        hide_tooltip(rt);
        return;
    }

    let lx = root_x - area.x;
    let ly = root_y - area.y;
    let Some(idx) = rt.panel.widget_index_at(lx, ly) else {
        hide_tooltip(rt);
        return;
    };

    let (wlx, wly) = rt.panel.local_at(idx, lx, ly);
    let widget_field = &rt.panel.panel_field().children[idx];
    let mut anchor = Rect::new(
        area.x + widget_field.x,
        area.y + widget_field.y,
        widget_field.w,
        widget_field.h,
    );
    for child in widget_field.children.iter().rev() {
        if child.visible && child.rect().contains(wlx, wly) {
            anchor = Rect::new(
                area.x + widget_field.x + child.x,
                area.y + widget_field.y + child.y,
                child.w,
                child.h,
            );
            break;
        }
    }

    let target = (idx, anchor);
    if rt.tooltip_target == Some(target) {
        return;
    }
    rt.tooltip_target = Some(target);

    let Some(lines) = rt.panel.widgets[idx].tooltip(wlx, wly) else {
        if let Some(tt) = rt.tooltip.as_mut() {
            tt.hide();
        }
        return;
    };
    if lines.is_empty() {
        if let Some(tt) = rt.tooltip.as_mut() {
            tt.hide();
        }
        return;
    }

    let placement = match rt.panel.position {
        PanelPosition::Top => PopupPlacement::Bottom,
        PanelPosition::Bottom => PopupPlacement::Top,
        PanelPosition::Left => PopupPlacement::Right,
        PanelPosition::Right => PopupPlacement::Left,
    };

    if rt.tooltip.is_none() {
        let Ok(tt) = Tooltip::new(Rc::clone(&rt.x11), rt.tooltip_style) else {
            return;
        };
        rt.tooltip = Some(tt);
    }

    if let Some(tt) = rt.tooltip.as_mut() {
        tt.set_style(rt.tooltip_style);
        let _ = tt.show_near(anchor, placement, 4, lines.join("\n"), &rt.theme);
    }
}

fn flush_pending_motion(rt: &mut Runtime, pending: &mut Option<MotionNotifyEvent>) {
    if let Some(e) = pending.take() {
        let mx = e.root_x as i32;
        let my = e.root_y as i32;
        dispatch_to_widgets(rt, &Event::MotionNotify(e));
        update_tooltip_at(rt, mx, my);
    }
}

pub fn handle_x11_events(
    rt: &mut Runtime,
    dragging_panel: &mut bool,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut pending_motion: Option<MotionNotifyEvent> = None;

    while let Some(ev) = rt.x11.poll_event()? {
        if !is_capturing_hotkey(rt) {
            if let Event::KeyPress(e) = &ev {
                if let Some((w_idx, action)) = rt.hotkeys.match_event(e.detail, u16::from(e.state)) {
                    let res = rt
                        .panel
                        .dispatch_to(w_idx, WidgetEvent::Hotkey(action), &rt.theme);
                    if res.needs_render() {
                        rt.panel.render(&rt.theme);
                        rt.panel.root.clear_dirty();
                    }
                    refresh_open_popup_after_hotkey(rt);
                    continue;
                }
            }
        }

        if let Event::ButtonPress(_) = &ev {
            hide_tooltip(rt);
        }

        if handle_popup_event(rt, &ev) {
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
            flush_pending_motion(rt, &mut pending_motion);
            dispatch_to_widgets(rt, &Event::MotionNotify(e));
            continue;
        }

        flush_pending_motion(rt, &mut pending_motion);
        dispatch_to_widgets(rt, &ev);

        match &ev {
            Event::LeaveNotify(e) => {
                if Some(e.event) == rt.panel.root.window_id() {
                    hide_tooltip(rt);
                }
            }
            Event::Expose(e) => {
                if let Some(tt) = rt.tooltip.as_mut() {
                    if Some(e.window) == tt.window_id() {
                        tt.field.invalidate(Invalidate::Recursive);
                        tt.render_if_dirty(&rt.theme);
                    }
                }
            }
            _ => {}
        }

        handle_root_window_events(rt, &ev, *dragging_panel);
    }

    flush_pending_motion(rt, &mut pending_motion);

    if rt.panel.is_dirty() {
        let rect = Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
        rt.panel.root.layout(rect);
        rt.panel.render(&rt.theme);
        rt.panel.root.clear_dirty();
    }

    Ok(())
}

fn dispatch_to_widgets(rt: &mut Runtime, ev: &Event) {
    let widget_result = match ev {
        Event::ButtonPress(e) => {
            let x = e.root_x as i32;
            let y = e.root_y as i32;
            Some(rt.panel.dispatch(
                WidgetEvent::Click { x, y, root_x: x, root_y: y, button: e.detail },
                &rt.theme,
            ))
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
                hide_tooltip(rt);
                close_popup_cleanly(rt);
                rt.popup = Some(Popup::Menu(menu));
            }
            EventResult::OpenPopup(field, spec) => {
                hide_tooltip(rt);
                close_popup_cleanly(rt);
                if field.grab_pointer {
                    if let Some(wid) = field.window_id() {
                        grab_popup_keyboard(&rt.x11, wid);
                    }
                }
                rt.popup = Some(Popup::Field(field, spec));
            }
            EventResult::ClosePopup => {
                close_popup_cleanly(rt);
            }
            EventResult::Quit => std::process::exit(0),
            r if r.needs_render() => {
                rt.panel.render(&rt.theme);
                rt.panel.root.clear_dirty();
            }
            _ => {}
        }
    }
}

fn handle_root_window_events(rt: &mut Runtime, ev: &Event, dragging_panel: bool) {
    if let Event::Expose(e) = ev {
        if Some(e.window) == rt.panel.root.window_id() {
            rt.panel.root.invalidate(Invalidate::Recursive);
        }
    }
    if let Event::ConfigureNotify(e) = ev {
        if Some(e.window) == rt.panel.root.window_id() && !dragging_panel {
            rt.panel.root.sync_geometry(
                e.x as i32,
                e.y as i32,
                e.width as i32,
                e.height as i32,
            );
            rt.panel.refresh_sizes();
        }
    }
}
