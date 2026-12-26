//! Перетаскивание самой Dock-панели к краям экрана и смена её позиции.

use nstk::edge_corner_radii;
use nstk::field::Invalidate;
use nstk::geometry::Rect;
use x11rb::protocol::Event;

use crate::app::autohide::edge_sensor_rect;
use crate::app::geometry::{centered_panel_rect_for, nearest_edge, panel_rect_for, position_str};
use crate::app::runtime::Runtime;
use crate::panel::PanelPosition;

pub fn handle_panel_drag(
    rt: &mut Runtime,
    ev: &Event,
    dragging_panel: &mut bool,
) -> bool {
    match ev {
        Event::ButtonPress(e) => {
            if Some(e.event) == rt.panel.root.window_id()
                && e.detail == 1
                && !rt.panel_locked
            {
                let lx = e.root_x as i32 - rt.panel.area().x;
                let ly = e.root_y as i32 - rt.panel.area().y;
                if !has_interactive_widget_at(rt, lx, ly) {
                    *dragging_panel = true;
                    let _ = rt.panel.root.clear_strut();
                    if let Some(id) = rt.panel.root.window_id() {
                        let _ = rt.x11.grab_pointer(id);
                    }
                    return true;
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
                return true;
            }
        }
        Event::ButtonRelease(e) => {
            if *dragging_panel && e.detail == 1 {
                *dragging_panel = false;
                let _ = rt.x11.ungrab_pointer();
                let rx = e.root_x as i32;
                let ry = e.root_y as i32;
                rt.pointer_inside_panel = rt.panel.area().contains(rx, ry);
                let cursor_rect = Rect::new(rx, ry, 1, 1);
                let edge = nearest_edge(cursor_rect, rt.screen_w, rt.screen_h);
                apply_panel_edge(rt, edge);
                if rt.auto_hide {
                    let _ = rt.panel.root.clear_strut();
                } else {
                    set_panel_strut(rt, edge);
                }
                let pos_str = position_str(edge);
                let _ = rt.config.save_panel_position(pos_str);
                rt.sync_host_state();
                rt.panel.render(&rt.theme);
                rt.panel.root.clear_dirty();
                return true;
            }
        }
        _ => {}
    }
    false
}

fn apply_panel_edge(rt: &mut Runtime, edge: PanelPosition) {
    if rt.panel.position == edge {
        return;
    }

    let thickness = rt.config.panel.height as i32;
    let rect = if rt.panel_centered {
        let content_len = rt.panel.content_length();
        centered_panel_rect_for(edge, thickness, content_len, rt.screen_w, rt.screen_h)
    } else {
        panel_rect_for(edge, thickness, rt.screen_w, rt.screen_h)
    };
    let (tl, tr, br, bl) = edge_corner_radii(position_str(edge), 6);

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
                w.set_panel_position(edge);
                w.refresh_size(field, panel_len, panel_thick, vertical);
                w.render(field, &rt.theme);
            }
        }
    }

    if rt.panel_centered {
        rt.sync_panel_window_geometry();
    }
    let s_rect = edge_sensor_rect(edge, rt.panel.area(), rt.screen_w, rt.screen_h);
    rt.edge_sensor.set_rect(s_rect);
    rt.panel.reflow();
    rt.panel.root.layout(Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h));
    rt.panel.root.invalidate(Invalidate::Recursive);
}

fn set_panel_strut(rt: &mut Runtime, edge: PanelPosition) {
    let thickness = rt.config.panel.height as u32;
    let area = rt.panel.area();
    let (strut_edge, length) = match edge {
        PanelPosition::Top => (2u32, area.w as u32),
        PanelPosition::Bottom => (3, area.w as u32),
        PanelPosition::Left => (0, area.h as u32),
        PanelPosition::Right => (1, area.h as u32),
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
