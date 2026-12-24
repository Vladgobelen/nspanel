//! Управление открытыми всплывающими окнами (PopupMenu и Popup Field) и действиями меню.

use std::rc::Rc;

use mlua::Table;
use nstk::field::Invalidate;
use nstk::x11::X11Backend;
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{ConnectionExt as _, GrabMode};
use x11rb::protocol::Event;

use crate::app::runtime::{Popup, Runtime};
use crate::widget::lua::field_lua::sync_popup_from_table;
use crate::widget::lua::hotkeys::format_combo;
use crate::widget::{EventResult, WidgetEvent};

use super::keys::keycode_to_char_simple;
use super::x11::refresh_open_popup_after_hotkey;

pub fn grab_popup_keyboard(x11: &Rc<X11Backend>, win_id: u32) {
    let conn = x11.conn.borrow();
    let _ = conn.grab_keyboard(
        false,
        win_id,
        x11rb::CURRENT_TIME,
        GrabMode::ASYNC,
        GrabMode::ASYNC,
    );
    let _ = conn.flush();
}

pub fn ungrab_popup_keyboard(x11: &Rc<X11Backend>) {
    let conn = x11.conn.borrow();
    let _ = conn.ungrab_keyboard(x11rb::CURRENT_TIME);
    let _ = conn.flush();
}

pub fn close_popup_cleanly(rt: &mut Runtime) {
    rt.de_settings_open = false;
    ungrab_popup_keyboard(&rt.x11);
    if let Some(popup) = rt.popup.take() {
        match popup {
            Popup::Menu(mut m) => m.close(),
            Popup::Field(mut f, spec) => {
                f.grab_pointer = false;
                let _ = f.hide();
                if let Some((tbl_key, state_key)) = spec {
                    let _ = rt.lua.remove_registry_value(tbl_key);
                    let _ = rt.lua.remove_registry_value(state_key);
                }
            }
        }
        let _ = rt.x11.ungrab_pointer();
    }
}

pub fn handle_popup_event(rt: &mut Runtime, ev: &Event) -> bool {
    if rt.popup.is_none() {
        return false;
    }

    if let Event::ButtonRelease(_) = ev {
        if let Some(Popup::Field(p, _)) = rt.popup.as_ref() {
            if p.grab_pointer {
                if let Some(id) = p.window_id() {
                    let _ = rt.x11.grab_pointer(id);
                }
            }
        }
    }

    if let Event::ButtonPress(e) = ev {
        let rx = e.root_x as i32;
        let ry = e.root_y as i32;
        let inside = match rt.popup.as_ref() {
            Some(Popup::Menu(m)) => m.contains(rx, ry),
            Some(Popup::Field(p, _)) => {
                let (px, py) = (p.x, p.y);
                rx >= px && rx < px + p.w && ry >= py && ry < py + p.h
            }
            None => false,
        };
        if !inside {
            let on_panel = rt.panel.area().contains(rx, ry);
            close_popup_cleanly(rt);
            apply_menu_action(rt);
            if !on_panel {
                return true;
            }
            return false;
        }
    }

    if rt.popup.is_none() {
        return false;
    }

    let mut handled = false;
    let mut closed = false;
    let mut rebind_needed = false;
    let mut matched_hotkey: Option<(usize, String)> = None;

    if let Event::KeyPress(e) = ev {
        let mut is_capturing = false;
        if let Some(Popup::Field(_, Some((_, state_key)))) = rt.popup.as_ref() {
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
            }
        }
        Some(Popup::Field(p, spec)) => {
            let pid = p.window_id();
            let is_popup_event = match ev {
                Event::ButtonPress(e) => Some(e.event) == pid,
                Event::MotionNotify(e) => Some(e.event) == pid,
                Event::ButtonRelease(e) => Some(e.event) == pid,
                Event::Expose(e) => Some(e.window) == pid,
                Event::KeyPress(_) => true,
                _ => false,
            };
            if is_popup_event {
                match ev {
                    Event::ButtonPress(e) => {
                        let (ax, ay) = (e.root_x as i32, e.root_y as i32);
                        let (lx, ly) = (ax - p.x, ay - p.y);
                        let _ = p.handle_hover(lx, ly);
                        let is_drag = p.handle_press(lx, ly, e.detail);
                        if !is_drag {
                            let (hit, should_close) = p.handle_click_with_close(lx, ly, e.detail);
                            if hit {
                                if let Some((tbl_key, state_key)) = spec.as_ref() {
                                    if let (Ok(tbl), Ok(st)) = (
                                        rt.lua.registry_value::<Table>(tbl_key),
                                        rt.lua.registry_value::<Table>(state_key),
                                    ) {
                                        sync_popup_from_table(&tbl, p, &rt.lua, &st);
                                        if st.get::<bool>("_rebind_hotkeys").unwrap_or(false) {
                                            let _ = st.set("_rebind_hotkeys", false);
                                            rebind_needed = true;
                                        }
                                    }
                                }
                                p.invalidate(Invalidate::Recursive);
                                p.render(&rt.theme);
                                p.clear_dirty();
                            }
                            if should_close || !p.visible {
                                closed = true;
                            }
                        }
                    }
                    Event::MotionNotify(e) => {
                        let (ax, ay) = (e.root_x as i32, e.root_y as i32);
                        let (lx, ly) = (ax - p.x, ay - p.y);
                        p.handle_motion(0, 0, ax, ay);
                        if p.handle_hover(lx, ly) {
                            if let Some((tbl_key, state_key)) = spec.as_ref() {
                                if let (Ok(tbl), Ok(st)) = (
                                    rt.lua.registry_value::<Table>(tbl_key),
                                    rt.lua.registry_value::<Table>(state_key),
                                ) {
                                    sync_popup_from_table(&tbl, p, &rt.lua, &st);
                                }
                            }
                            p.render(&rt.theme);
                            p.clear_dirty();
                        }
                    }
                    Event::ButtonRelease(e) => {
                        let (ax, ay) = (e.root_x as i32, e.root_y as i32);
                        p.handle_release(e.detail, ax, ay, Some(&rt.theme));
                        if p.is_dirty() {
                            p.render(&rt.theme);
                            p.clear_dirty();
                        }
                    }
                    Event::KeyPress(e) => {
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
                                            sync_popup_from_table(&tbl, p, &rt.lua, &st);
                                            p.invalidate(Invalidate::Recursive);
                                            p.render(&rt.theme);
                                            p.clear_dirty();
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
                                                    let _ = on_cap
                                                        .call::<()>((&st, cap_action, combo));
                                                }
                                                sync_popup_from_table(&tbl, p, &rt.lua, &st);
                                                p.invalidate(Invalidate::Recursive);
                                                p.render(&rt.theme);
                                                p.clear_dirty();
                                            }
                                        }
                                    }
                                }
                            }
                        }

                        if !captured {
                            let ch = keycode_to_char_simple(e.detail, mods);
                            if ch == '\x1b' {
                                closed = true;
                            } else if ch != '\0' {
                                p.handle_key(ch, mods);
                                if ch == '\r' {
                                    closed = true;
                                }
                            }
                        }
                    }
                    Event::Expose(e) => {
                        if Some(e.window) == pid {
                            p.invalidate(Invalidate::Recursive);
                            p.render(&rt.theme);
                            p.clear_dirty();
                        }
                    }
                    _ => {}
                }
                handled = true;
            } else if let Event::LeaveNotify(e) = ev {
                if Some(e.event) == pid {
                    p.handle_hover(-1, -1);
                    if p.is_dirty() {
                        p.render(&rt.theme);
                        p.clear_dirty();
                    }
                    handled = true;
                }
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
                EventResult::OpenPopup(field, spec) => {
                    close_popup_cleanly(rt);
                    rt.de_settings_open = is_de_settings;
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
