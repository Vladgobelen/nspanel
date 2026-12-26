//! Перетаскивание виджетов вдоль панели.

use nstk::field::Invalidate;
use nstk::geometry::Rect;
use x11rb::protocol::Event;

use crate::app::runtime::Runtime;

pub fn handle_widget_drag(rt: &mut Runtime, ev: &Event) -> bool {
    let mut handled = false;

    match ev {
        Event::ButtonPress(e) => {
            let x = e.root_x as i32;
            let y = e.root_y as i32;
            if Some(e.event) == rt.panel.root.window_id() {
                if rt.panel.handle_press(x, y, e.detail) {
                    if let Some(id) = rt.panel.root.window_id() {
                        let _ = rt.x11.grab_pointer(id);
                    }
                    rt.panel.root.invalidate(Invalidate::Recursive);
                    handled = true;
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
                handled = true;
            }
        }
        Event::ButtonRelease(e) => {
            if rt.panel.widget_drag.is_some() {
                let x = e.root_x as i32;
                let y = e.root_y as i32;

                if let Some(prefs) = rt.panel.handle_release(x, y) {
                    if rt.panel_centered {
                        rt.sync_panel_window_geometry();
                    }
                    rt.panel.reflow();
                    if let Err(err) = rt.config.widgets.save_all(&prefs) {
                        eprintln!("[drag-release] save_all FAILED: {err}");
                    }
                }

                let _ = rt.x11.ungrab_pointer();
                rt.panel.root.invalidate(Invalidate::Recursive);
                handled = true;
            }
        }
        _ => {}
    }

    if handled && rt.panel.is_dirty() {
        let rect = Rect::new(0, 0, rt.panel.root.w, rt.panel.root.h);
        rt.panel.root.layout(rect);
        rt.panel.render(&rt.theme);
        rt.panel.root.clear_dirty();
    }

    handled
}
