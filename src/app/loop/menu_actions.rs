//! Выполнение действий контекстного меню панели и проброс кастомных команд виджетам.

use crate::app::runtime::{Popup, Runtime};
use crate::widget::{EventResult, WidgetEvent};

use super::popup::close_popup_cleanly;

pub fn apply_menu_action(rt: &mut Runtime) {
    let custom = {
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
        a.custom_action.take()
    };

    if let Some((wid, msg)) = custom {
        if let Some(idx) = rt.panel.index_of(&wid) {
            let res = rt.panel.dispatch_to(idx, WidgetEvent::Custom(msg), &rt.theme);
            match res {
                EventResult::OpenMenu(menu) => {
                    close_popup_cleanly(rt);
                    rt.popup = Some(Popup::Menu(menu));
                }
                EventResult::OpenPopup(win, spec) => {
                    close_popup_cleanly(rt);
                    if let Some(wid) = win.window_id() {
                        let _ = rt.x11.grab_pointer(wid);
                    }
                    rt.popup = Some(Popup::Window(win, spec));
                }
                EventResult::ClosePopup => {
                    close_popup_cleanly(rt);
                }
                _ => {}
            }
            if rt.panel.refresh_sizes() {
                let panel_idx = rt.panel.panel_idx;
                let children = &mut rt.panel.root.children[panel_idx].children;
                for (i, w) in rt.panel.widgets.iter_mut().enumerate() {
                    if let Some(field) = children.get_mut(i) {
                        w.render(field, &rt.theme);
                    }
                }
            }
            rt.panel.render(&rt.theme);
        }
    }
}
