//! Чтение и диспетчеризация X11-событий панели.

use std::rc::Rc;

use nstk::field::Invalidate;
use nstk::geometry::Rect;
use nstk::{Tooltip, TooltipStyle};
use x11rb::protocol::Event;

use crate::app::runtime::{Popup, Runtime};
use crate::panel::PanelPosition;
use crate::widget::{EventResult, WidgetEvent};

use super::panel_drag::handle_panel_drag;
use super::popup::{close_popup_cleanly, handle_popup_event};
use super::widget_drag::handle_widget_drag;

pub fn hide_tooltip(rt: &mut Runtime) {
    if let Some(tt) = rt.tooltip.as_mut() {
        tt.hide();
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
    let Some(lines) = rt.panel.widgets[idx].tooltip(wlx, wly) else {
        hide_tooltip(rt);
        return;
    };
    if lines.is_empty() {
        hide_tooltip(rt);
        return;
    }

    if rt.tooltip.is_none() {
        let Ok(tt) = Tooltip::new(Rc::clone(&rt.x11), TooltipStyle::default()) else {
            return;
        };
        rt.tooltip = Some(tt);
    }

    let joined = lines.join("\n");
    let style = TooltipStyle::default();
    let mut max_w = 0.0f32;
    for line in &lines {
        let w = rt.theme.font.text_width(line, style.font_size);
        if w > max_w {
            max_w = w;
        }
    }
    let line_h = rt.theme.font.line_height(style.font_size).ceil() as i32;
    let est_w = (max_w.ceil() as i32 + style.padding * 2).clamp(style.min_width, style.max_width);
    let est_h = (lines.len() as i32 * line_h + style.padding * 2).max(20);

    let (tx, ty) = match rt.panel.position {
        PanelPosition::Top => (root_x - est_w / 2, area.y + area.h + 4),
        PanelPosition::Bottom => (root_x - est_w / 2, area.y - est_h - 4),
        PanelPosition::Left => (area.x + area.w + 4, root_y - est_h / 2),
        PanelPosition::Right => (area.x - est_w - 4, root_y - est_h / 2),
    };

    if let Some(tt) = rt.tooltip.as_mut() {
        let _ = tt.show_at(tx, ty, joined, &rt.theme);
    }
}

pub fn handle_x11_events(
    rt: &mut Runtime,
    dragging_panel: &mut bool,
) -> Result<(), Box<dyn std::error::Error>> {
    while let Some(ev) = rt.x11.poll_event()? {
        if let Event::ButtonPress(e) = &ev {
            hide_tooltip(rt);
            eprintln!(
                "[CLICK-TRACE:1-PANEL-X11] ButtonPress btn={} win=0x{:x} root=({},{}) local=({},{}) popup_open={} widgets_locked={}",
                e.detail, e.event, e.root_x, e.root_y, e.event_x, e.event_y, rt.popup.is_some(), rt.widgets_locked
            );
        }

        // 1. Всплывающие окна (PopupMenu / Popup Field).
        if handle_popup_event(rt, &ev) {
            continue;
        }

        // 2. Перетаскивание виджетов вдоль панели.
        if handle_widget_drag(rt, &ev) {
            continue;
        }

        // 3. Перетаскивание самой Dock-панели к краям экрана.
        if handle_panel_drag(rt, &ev, dragging_panel) {
            continue;
        }

        // 4. Обычные события — виджетам через Panel::dispatch.
        dispatch_to_widgets(rt, &ev);

        // 5. Обновление / скрытие тултипа при движении мыши.
        match &ev {
            Event::MotionNotify(e) => {
                if Some(e.event) == rt.panel.root.window_id() {
                    update_tooltip_at(rt, e.root_x as i32, e.root_y as i32);
                }
            }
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

        // 6. Expose / Configure для root.
        handle_root_window_events(rt, &ev, *dragging_panel);

        if rt.panel.is_dirty() {
            let rect = Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
            rt.panel.root.layout(rect);
            rt.panel.render(&rt.theme);
            rt.panel.root.clear_dirty();
        }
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
            EventResult::OpenPopup(field) => {
                hide_tooltip(rt);
                close_popup_cleanly(rt);
                rt.popup = Some(Popup::Field(field));
            }
            EventResult::ClosePopup => {
                close_popup_cleanly(rt);
            }
            EventResult::Quit => std::process::exit(0),
            r if r.needs_render() => {
                rt.panel.render(&rt.theme);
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
