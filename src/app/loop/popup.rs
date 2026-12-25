//! Маршрутизация X11-событий в открытый `PopupMenu` / `PopupWindow` из `nstk`.

use x11rb::protocol::Event;

use crate::app::runtime::{Popup, Runtime};
use crate::widget::WidgetEvent;

use super::menu_actions::apply_menu_action;
use super::x11::refresh_open_popup_after_hotkey;

pub fn close_popup_cleanly(rt: &mut Runtime) {
    if let Some(popup) = rt.popup.take() {
        match popup {
            Popup::Menu(mut m) => m.close(),
            Popup::Window(mut w, spec) => {
                w.close();
                if let Some((tbl_key, state_key)) = spec {
                    let _ = rt.lua.remove_registry_value(tbl_key);
                    let _ = rt.lua.remove_registry_value(state_key);
                }
            }
        }
        let _ = rt.lua.gc_step();
    }
}

pub fn handle_popup_event(rt: &mut Runtime, ev: &Event) -> bool {
    if rt.popup.is_none() {
        return false;
    }

    let is_capturing = matches!(
        rt.popup.as_ref(),
        Some(Popup::Window(win, _)) if win.is_capturing_combo()
    );

    if !is_capturing {
        if let Event::KeyPress(e) = ev {
            if let Some((w_idx, action)) = rt.hotkeys.match_event(e.detail, u16::from(e.state)) {
                let res = rt
                    .panel
                    .dispatch_to(w_idx, WidgetEvent::Hotkey(action), &rt.theme);
                if res.needs_render() {
                    rt.panel.render(&rt.theme);
                    rt.panel.root.clear_dirty();
                }
                refresh_open_popup_after_hotkey(rt);
                return true;
            }
        }
    }

    let mut handled = false;
    let mut closed = false;

    match rt.popup.as_mut() {
        Some(Popup::Menu(menu)) => {
            if menu.handle_event(ev, &rt.theme) {
                handled = true;
                closed = !menu.is_open();
            } else if let Event::ButtonPress(_) = ev {
                close_popup_cleanly(rt);
                apply_menu_action(rt);
                return false;
            }
        }
        Some(Popup::Window(win, _)) => {
            if win.handle_event(ev, &rt.theme) {
                handled = true;
                closed = !win.is_open();
            } else if let Event::ButtonPress(_) = ev {
                close_popup_cleanly(rt);
                apply_menu_action(rt);
                return false;
            }
        }
        None => {}
    }

    if rt.panel.widgets.iter().any(|w| w.take_hotkeys_dirty()) {
        rt.rebind_all_hotkeys();
    }

    if closed {
        close_popup_cleanly(rt);
        apply_menu_action(rt);
    }

    handled
}
