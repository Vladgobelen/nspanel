//! Управление открытыми всплывающими окнами (`PopupMenu` и `PopupWindow`) и действиями меню.

use mlua::Table;
use nstk::field::Invalidate;
use x11rb::protocol::Event;

use crate::app::runtime::{Popup, Runtime};
use crate::widget::lua::field_lua::sync_popup_from_table;
use crate::widget::lua::hotkeys::format_combo;
use crate::widget::{EventResult, WidgetEvent};

use super::x11::refresh_open_popup_after_hotkey;

pub fn close_popup_cleanly(rt: &mut Runtime) {
    rt.de_settings_open = false;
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
    }
}

pub fn handle_popup_event(rt: &mut Runtime, ev: &Event) -> bool {
    if rt.popup.is_none() {
        return false;
    }

    let mut handled = false;
    let mut closed = false;
    let mut rebind_needed = false;
    let mut matched_hotkey: Option<(usize, String)> = None;

    if let Event::KeyPress(e) = ev {
        let mut is_capturing = false;
        if let Some(Popup::Window(_, Some((_, state_key)))) = rt.popup.as_ref() {
            if let Ok(st) = rt.lua.registry_value::<Table>(state_key) {
                if let Ok(cap) = st.get::<String>("capturing_hotkey") {
                    is_capturing = !cap.is_empty();
                }
            }
        }
        if !is_capturing {
            matched_hotkey = rt.hotkeys.match_event(e.detail, u16::from(e.state));
        }
    }

    if let Some((w_idx, action)) = matched_hotkey {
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

    match rt.popup.as_mut() {
        Some(Popup::Menu(menu)) => {
            if menu.handle_event(ev, &rt.theme) {
                handled = true;
                closed = !menu.is_open();
            } else if let Event::ButtonPress(e) = ev {
                let on_panel = rt.panel.area().contains(e.root_x as i32, e.root_y as i32);
                close_popup_cleanly(rt);
                apply_menu_action(rt);
                return !on_panel;
            }
        }
        Some(Popup::Window(win, spec)) => {
            if let Event::KeyPress(e) = ev {
                let mods = u16::from(e.state);
                let mut captured = false;
                if let Some((tbl_key, state_key)) = spec.as_ref() {
                    if let (Ok(tbl), Ok(st)) = (
                        rt.lua.registry_value::<Table>(tbl_key),
                        rt.lua.registry_value::<Table>(state_key),
                    ) {
                        if let Ok(cap_action) = st.get::<String>("capturing_hotkey") {
                            if !cap_action.is_empty() {
                                captured = true;
                                if e.detail == 9 {
                                    let _ = st.set("capturing_hotkey", "");
                                    if let Ok(on_cap) =
                                        tbl.get::<mlua::Function>("on_hotkey_captured")
                                    {
                                        let _ = on_cap.call::<()>((
                                            &st,
                                            cap_action,
                                            mlua::Value::Nil,
                                        ));
                                    }
                                } else {
                                    let combo_opt = {
                                        let conn = rt.x11.conn.borrow();
                                        format_combo(&conn, e.detail, mods)
                                    };
                                    if let Some(combo) = combo_opt {
                                        let _ = st.set("capturing_hotkey", "");
                                        if let Ok(on_cap) =
                                            tbl.get::<mlua::Function>("on_hotkey_captured")
                                        {
                                            let _ = on_cap.call::<()>((&st, cap_action, combo));
                                        }
                                    }
                                }
                                sync_popup_from_table(&tbl, &mut win.field, &rt.lua, &st);
                                win.field.invalidate(Invalidate::Recursive);
                                win.render_if_dirty(&rt.theme);
                            }
                        }
                    }
                }
                if captured {
                    return true;
                }
            }

            if win.handle_event(ev, &rt.theme) {
                handled = true;
                if matches!(ev, Event::ButtonPress(_) | Event::MotionNotify(_)) {
                    if let Some((tbl_key, state_key)) = spec.as_ref() {
                        if let (Ok(tbl), Ok(st)) = (
                            rt.lua.registry_value::<Table>(tbl_key),
                            rt.lua.registry_value::<Table>(state_key),
                        ) {
                            sync_popup_from_table(&tbl, &mut win.field, &rt.lua, &st);
                            if st.get::<bool>("_rebind_hotkeys").unwrap_or(false) {
                                let _ = st.set("_rebind_hotkeys", false);
                                rebind_needed = true;
                            }
                        }
                    }
                    win.field.invalidate(Invalidate::Recursive);
                    win.render_if_dirty(&rt.theme);
                }
                closed = !win.is_open();
            } else if let Event::ButtonPress(e) = ev {
                let on_panel = rt.panel.area().contains(e.root_x as i32, e.root_y as i32);
                close_popup_cleanly(rt);
                apply_menu_action(rt);
                return !on_panel;
            }
        }
        None => {}
    }

    if rebind_needed {
        rt.rebind_all_hotkeys();
    }

    if closed {
        close_popup_cleanly(rt);
        apply_menu_action(rt);
    }

    handled
}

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
        let is_de_settings = wid == "0" && msg == "open_de_settings";
        if let Some(idx) = rt.panel.index_of(&wid) {
            let res = rt.panel.dispatch_to(idx, WidgetEvent::Custom(msg), &rt.theme);
            match res {
                EventResult::OpenMenu(menu) => {
                    close_popup_cleanly(rt);
                    rt.popup = Some(Popup::Menu(menu));
                }
                EventResult::OpenPopup(win, spec) => {
                    close_popup_cleanly(rt);
                    rt.de_settings_open = is_de_settings;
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
