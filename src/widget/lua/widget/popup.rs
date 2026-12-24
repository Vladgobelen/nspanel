//! `open_popup_lua` и `build_popup_from_table` — меню и всплывающие окна виджетов.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Function, Table, Value};

use nstk::field::{apply_alpha, Invalidate, TextAnchor};
use nstk::popup_menu::{MenuActionKind, PopupMenu, PopupMenuItem, PopupStyle};
use nstk::slider::{Orientation, Slider, SliderStyle};
use nstk::x11::window::WindowType;
use nstk::{Color, Field, Rect};

use crate::bridge::ipc::UnixStreamClient;
use crate::panel::PanelPosition;
use crate::widget::EventResult;

use super::super::field_lua::apply_table_to_field;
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

fn add_slider_to_popup(popup: &mut Field, t: &Table) {
    let x: i32 = t.get("x").unwrap_or(10);
    let y: i32 = t.get("y").unwrap_or(10);
    let w: i32 = t.get("w").unwrap_or(220);
    let h: i32 = t.get("h").unwrap_or(40);
    let min: f64 = t.get("min").unwrap_or(0.0);
    let max: f64 = t.get("max").unwrap_or(100.0);
    let value: f64 = t.get("value").unwrap_or(min);
    let step: f64 = t.get("step").unwrap_or(1.0);
    let orient_s: String = t
        .get("orientation")
        .unwrap_or_else(|_| "vertical".into());
    let orientation = if orient_s == "vertical" {
        Orientation::Vertical
    } else {
        Orientation::Horizontal
    };
    let fill: Color = match t.get::<u32>("fill") {
        Ok(c) => Color(c),
        Err(_) => Color::rgb(0x80, 0x80, 0x80),
    };

    let mut slider = Slider::new(
        x, y, w, h, min, max, value, step, orientation,
        SliderStyle { fill, ..Default::default() },
    );

    if let Ok(f) = t.get::<Function>("on_change") {
        let f = Rc::new(RefCell::new(f));
        slider.set_on_change(move |v| {
            if let Err(e) = f.borrow().call::<()>(v) {
                eprintln!("[lua] slider on_change error: {e}");
            }
        });
    }

    if let Ok(f) = t.get::<Function>("on_release") {
        let f = Rc::new(RefCell::new(f));
        slider.set_on_release(move |v| {
            if let Err(e) = f.borrow().call::<()>(v) {
                eprintln!("[lua] slider on_release error: {e}");
            }
        });
    }

    popup.add_child(slider.into_field());
}

fn add_input_to_popup(popup: &mut Field, t: &Table) {
    let x: i32 = t.get("x").unwrap_or(10);
    let y: i32 = t.get("y").unwrap_or(10);
    let w: i32 = t.get("w").unwrap_or(280);
    let h: i32 = t.get("h").unwrap_or(28);
    let value: String = t.get("value").unwrap_or_default();
    let placeholder: String = t.get("placeholder").unwrap_or_default();

    let buf = Rc::new(RefCell::new(value.clone()));
    let on_change = t
        .get::<Function>("on_change")
        .ok()
        .map(|f| Rc::new(RefCell::new(f)));
    let on_submit = t
        .get::<Function>("on_submit")
        .ok()
        .map(|f| Rc::new(RefCell::new(f)));

    let mut fld = Field::new(x, y, w, h);
    fld.set_bg(Some(Color::rgb(0x16, 0x18, 0x22)));
    fld.set_border(Some(Color::rgb(0x5A, 0x7A, 0xB8)));
    fld.set_border_width(1);
    fld.set_border_radius(4);
    fld.set_text_size(12.0);
    fld.set_text_anchor(TextAnchor::TopLeft { padding: 6 });
    fld.set_text_one_line(true);

    if value.is_empty() {
        fld.set_text_color(Color::rgb(0x88, 0x90, 0xA4));
        fld.set_text(placeholder.clone());
    } else {
        fld.set_text_color(Color::rgb(0xFF, 0xFF, 0xFF));
        fld.set_text(format!("{value}|"));
    }

    fld.focused = true;
    fld.set_on_key(move |f, ch, _mods| {
        let mut s = buf.borrow_mut();
        if ch == '\r' || ch == '\n' {
            if let Some(cb) = on_submit.as_ref() {
                if let Err(e) = cb.borrow().call::<()>(s.clone()) {
                    eprintln!("[lua] input on_submit error: {e}");
                }
            }
            return true;
        }
        if ch == '\x08' {
            s.pop();
        } else if !ch.is_control() {
            s.push(ch);
        } else {
            return false;
        }

        if s.is_empty() {
            f.set_text_color(Color::rgb(0x88, 0x90, 0xA4));
            f.set_text(placeholder.clone());
        } else {
            f.set_text_color(Color::rgb(0xFF, 0xFF, 0xFF));
            f.set_text(format!("{}|", *s));
        }

        if let Some(cb) = on_change.as_ref() {
            if let Err(e) = cb.borrow().call::<()>(s.clone()) {
                eprintln!("[lua] input on_change error: {e}");
            }
        }
        true
    });

    popup.add_child(fld);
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

            let mut popup = match Field::window_with_type(
                Rc::clone(&self.x11),
                WindowType::PopupMenu,
                false,
                root_x,
                root_y,
                w,
                h,
            ) {
                Ok(p) => p,
                Err(e) => {
                    eprintln!("[lua] popup window create error: {e}");
                    return EventResult::None;
                }
            };

            let (sw, sh) = self.x11.screen_size();
            let screen_rect = Rect::new(0, 0, sw as i32, sh as i32);
            popup.set_clamp_to_screen(true);
            popup.set_bounds(Some(screen_rect));

            if let Err(e) = popup.apply_geometry() {
                eprintln!("[lua] popup apply_geometry error: {e}");
            }

            let pop_bg = self.popup_style.bg;
            let pop_border = self.popup_style.border;
            popup.set_on_draw(move |buf, area, _theme, alpha| {
                buf.fill_rounded_rect(
                    area,
                    (6, 6, 6, 6),
                    apply_alpha(pop_bg, alpha),
                );
                buf.draw_rounded_border(
                    area,
                    (6, 6, 6, 6),
                    1,
                    apply_alpha(pop_border, alpha),
                );
            });

            if let Ok(children_t) = t.get::<Table>("children") {
                for pair in children_t.sequence_values::<Table>() {
                    let child_t = match pair {
                        Ok(c) => c,
                        Err(_) => continue,
                    };
                    let is_slider = child_t.get::<bool>("__slider").unwrap_or(false);
                    let is_input = child_t.get::<bool>("__input").unwrap_or(false);
                    if is_slider {
                        add_slider_to_popup(&mut popup, &child_t);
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

            popup.layout(Rect::new(0, 0, popup.w, popup.h));
            popup.invalidate(Invalidate::Recursive);
            popup.set_grab_pointer(grab);

            if grab {
                if let Some(id) = popup.window_id() {
                    let _ = self.x11.grab_pointer(id);
                }
            }

            if let Err(e) = popup.show() {
                eprintln!("[lua] popup show error: {e}");
                return EventResult::None;
            }

            return EventResult::OpenPopup(popup);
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
