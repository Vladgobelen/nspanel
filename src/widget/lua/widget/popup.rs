//! `open_popup_lua` и `build_popup_from_table` — меню и всплывающие окна виджетов поверх `nstk`.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Function, Lua, Table, Value};

use nstk::popup_menu::{MenuActionKind, PopupMenu, PopupMenuItem, PopupStyle};
use nstk::popup_window::{PopupWindow, PopupWindowStyle};
use nstk::text_input::{TextInput, TextInputStyle};
use nstk::Field;

use crate::bridge::ipc::UnixStreamClient;
use crate::panel::PanelPosition;
use crate::widget::EventResult;

use super::super::field_lua::apply_table_to_field;
use super::super::slider_lua::build_slider;
use super::LuaWidget;

fn corner_radii(position: PanelPosition, round: i32) -> (i32, i32, i32, i32) {
    match position {
        PanelPosition::Top => (0, 0, round, round),
        PanelPosition::Bottom => (round, round, 0, 0),
        PanelPosition::Right => (round, 0, 0, round),
        PanelPosition::Left => (0, round, round, 0),
    }
}

fn read_radius(
    t: &Table,
    key: &str,
    default: (i32, i32, i32, i32),
) -> (i32, i32, i32, i32) {
    if let Ok(rt) = t.get::<Table>(key) {
        let tl: i32 = rt.get("tl").unwrap_or(0);
        let tr: i32 = rt.get("tr").unwrap_or(0);
        let br: i32 = rt.get("br").unwrap_or(0);
        let bl: i32 = rt.get("bl").unwrap_or(0);
        (tl.max(0), tr.max(0), br.max(0), bl.max(0))
    } else {
        default
    }
}

fn add_slider_to_popup(popup: &mut PopupWindow, t: &Table, lua: &Rc<Lua>, state: &Table) {
    let init_v = t.get::<f64>("value").unwrap_or(0.0);
    let _ = t.set("_synced_value", init_v);
    if let Some(slider) = build_slider(t, lua, state) {
        popup.add_child(slider.into_field());
    }
}

fn add_input_to_popup(popup: &mut PopupWindow, t: &Table) {
    let x: i32 = t.get("x").unwrap_or(10);
    let y: i32 = t.get("y").unwrap_or(10);
    let w: i32 = t.get("w").unwrap_or(280);
    let h: i32 = t.get("h").unwrap_or(28);
    let value: String = t.get("value").unwrap_or_default();
    let placeholder: String = t.get("placeholder").unwrap_or_default();

    let mut input = TextInput::new(x, y, w, h, value, placeholder, TextInputStyle::default());

    if let Ok(f) = t.get::<Function>("on_change") {
        let cb = Rc::new(RefCell::new(f));
        input.set_on_change(move |txt| {
            if let Err(e) = cb.borrow().call::<()>(txt) {
                eprintln!("[lua] input on_change error: {e}");
            }
        });
    }

    if let Ok(f) = t.get::<Function>("on_submit") {
        let cb = Rc::new(RefCell::new(f));
        input.set_on_submit(move |txt| {
            if let Err(e) = cb.borrow().call::<()>(txt) {
                eprintln!("[lua] input on_submit error: {e}");
            }
        });
    }

    popup.add_child(input.into_field());
}

fn send_close_frame(client: &mut UnixStreamClient, id: u32) {
    let msg = format!(r#"{{"type":"close","id":{}}}"#, id);
    let mut frame = Vec::with_capacity(4 + msg.len());
    frame.extend_from_slice(&(msg.len() as u32).to_be_bytes());
    frame.extend_from_slice(msg.as_bytes());
    if let Err(e) = client.write_all(&frame) {
        eprintln!("[lua] close id={} write failed: {e}", id);
    }
}

fn parse_action_kind(action: &str) -> MenuActionKind {
    if let Some(cmd) = action.strip_prefix("run:") {
        MenuActionKind::Run(cmd.trim().to_string())
    } else if let Some(json_ids) = action.strip_prefix("close_group:") {
        match serde_json::from_str::<Vec<u32>>(json_ids) {
            Ok(ids) => MenuActionKind::CloseGroup(ids),
            Err(_) => MenuActionKind::None,
        }
    } else if let Some(rest) = action.strip_prefix("custom:") {
        MenuActionKind::Custom(rest.to_string())
    } else if action == "toggle_panel_lock" {
        MenuActionKind::TogglePanelLock
    } else if action == "toggle_widgets_lock" {
        MenuActionKind::ToggleWidgetsLock
    } else {
        MenuActionKind::None
    }
}

fn build_menu_items(items_t: &Table) -> Vec<PopupMenuItem> {
    let mut menu_items: Vec<PopupMenuItem> = Vec::new();
    for pair in items_t.clone().sequence_values::<Table>() {
        let item_t = match pair {
            Ok(t) => t,
            Err(_) => continue,
        };
        let label: String = item_t.get("label").unwrap_or_default();
        let action: String = item_t.get("action").unwrap_or_default();

        if action == "separator" {
            menu_items.push(PopupMenuItem::separator());
            continue;
        }

        let mut item = if let Ok(sub_t) = item_t.get::<Table>("submenu") {
            let sub_items = build_menu_items(&sub_t);
            PopupMenuItem::new(label, MenuActionKind::None).with_submenu(sub_items)
        } else {
            PopupMenuItem::new(label, parse_action_kind(&action))
        };

        if let Ok(sc) = item_t.get::<String>("shortcut") {
            if !sc.is_empty() {
                item = item.with_shortcut(sc);
            }
        }

        menu_items.push(item);
    }
    menu_items
}

impl LuaWidget {
    pub(super) fn open_popup_lua(
        &mut self,
        fn_name: &str,
        _field: &mut Field,
        _x: i32,
        _y: i32,
        root_x: i32,
        root_y: i32,
    ) -> EventResult {
        let f = match self.api.get::<Function>(fn_name) {
            Ok(f) => f,
            Err(_) => return EventResult::None,
        };
        let v = match f.call::<Value>((&self.state, _x, _y, root_x, root_y)) {
            Ok(v) => {
                self.mark_ok();
                v
            }
            Err(e) => {
                eprintln!("[lua] {} error: {e}", fn_name);
                self.mark_error();
                return EventResult::None;
            }
        };

        let t = match v {
            Value::Table(t) => t,
            _ => return EventResult::None,
        };

        let px = t.get::<i32>("x").unwrap_or(root_x);
        let py = t.get::<i32>("y").unwrap_or(root_y);
        self.build_popup_from_table(&t, px, py)
    }

    pub(super) fn build_popup_from_table(
        &mut self,
        t: &Table,
        root_x: i32,
        root_y: i32,
    ) -> EventResult {
        let window_type: String = t.get("window_type").unwrap_or_default();

        if window_type == "close_popup" {
            return EventResult::ClosePopup;
        }

        if window_type == "popup" {
            let w: u16 = t.get("w").unwrap_or(240);
            let h: u16 = t.get("h").unwrap_or(120);
            let grab: bool = t.get("grab_pointer").unwrap_or(true);

            let win_style = PopupWindowStyle {
                bg: self.popup_style.bg,
                border: self.popup_style.border,
                border_width: 1,
                radius: (6, 6, 6, 6),
            };

            let mut popup = match PopupWindow::new(
                Rc::clone(&self.x11),
                root_x,
                root_y,
                w,
                h,
                grab,
                win_style,
            ) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("[lua] popup window create error: {e}");
                    return EventResult::None;
                }
            };
            popup.set_grab_keyboard(grab);

            if let Ok(children_t) = t.get::<Table>("children") {
                for pair in children_t.sequence_values::<Table>() {
                    let child_t = match pair {
                        Ok(c) => c,
                        Err(_) => continue,
                    };
                    let is_slider = child_t.get::<bool>("__slider").unwrap_or(false);
                    let is_input = child_t.get::<bool>("__input").unwrap_or(false);
                    if is_slider {
                        add_slider_to_popup(&mut popup, &child_t, &self.lua, &self.state);
                    } else if is_input {
                        add_input_to_popup(&mut popup, &child_t);
                    } else {
                        let mut child = Field::new(0, 0, 1, 1);
                        apply_table_to_field(
                            &child_t,
                            &mut child,
                            &self.lua,
                            &self.state,
                            Some(&self.x11),
                        );
                        popup.add_child(child);
                    }
                }
            }

            if let Err(e) = popup.open() {
                eprintln!("[lua] popup open error: {e}");
                return EventResult::None;
            }

            let spec = match (
                self.lua.create_registry_value(t.clone()),
                self.lua.create_registry_value(self.state.clone()),
            ) {
                (Ok(tk), Ok(sk)) => Some((tk, sk)),
                _ => None,
            };

            return EventResult::OpenPopup(popup, spec);
        }

        if window_type != "popup_menu" {
            return EventResult::None;
        }

        let items_t: Table = match t.get("items") {
            Ok(it) => it,
            Err(_) => {
                eprintln!("[lua] popup_menu: no 'items' in table");
                return EventResult::None;
            }
        };

        let menu_items = build_menu_items(&items_t);
        if menu_items.is_empty() {
            return EventResult::None;
        }

        let socket_for_close = self.socket.as_ref().map(Rc::clone);
        let ma = Rc::clone(&self.menu_action);

        let win_default = corner_radii(self.panel_position, 6);
        let item_default = corner_radii(self.panel_position, 4);
        let win_r = read_radius(&t, "window_radius", win_default);
        let item_r = read_radius(&t, "item_radius", item_default);

        let style = PopupStyle {
            window_radius: win_r,
            item_radius: item_r,
            ..self.popup_style
        };

        let mut menu = PopupMenu::new(menu_items)
            .with_style(style)
            .with_executor(move |act| match act {
                MenuActionKind::Run(cmd) => {
                    if !cmd.is_empty() {
                        let _ = std::process::Command::new("sh")
                            .arg("-c")
                            .arg(format!("{cmd} >/dev/null 2>&1 &"))
                            .spawn();
                    }
                }
                MenuActionKind::CloseGroup(ids) => {
                    if let Some(sock) = socket_for_close.as_ref() {
                        let mut client = sock.borrow_mut();
                        for id in ids {
                            send_close_frame(&mut client, *id);
                        }
                    }
                }
                MenuActionKind::TogglePanelLock => {
                    ma.borrow_mut().toggle_panel_lock = true;
                }
                MenuActionKind::ToggleWidgetsLock => {
                    ma.borrow_mut().toggle_widgets_lock = true;
                }
                MenuActionKind::Custom(rest) => {
                    if let Some((wid, msg)) = rest.split_once(':') {
                        ma.borrow_mut().custom_action = Some((wid.to_string(), msg.to_string()));
                    }
                }
                MenuActionKind::None => {}
            });

        let (sw, sh) = self.x11.screen_size();
        let screen_rect = nstk::Rect::new(0, 0, sw as i32, sh as i32);

        if let Err(e) = menu.open(Rc::clone(&self.x11), root_x, root_y, screen_rect) {
            eprintln!("[lua] menu.open error: {e}");
            return EventResult::None;
        }

        EventResult::OpenMenu(menu)
    }
}
