//! Открытие меню и всплывающих окон виджета через `nstk::lua::open_lua_popup`.

use std::rc::Rc;

use mlua::{Function, Table, Value};
use nstk::lua::{open_lua_popup, LuaPopup};
use nstk::Field;

use crate::panel::PanelPosition;
use crate::widget::EventResult;

use super::LuaWidget;

fn corner_radii(position: PanelPosition, round: i32) -> (i32, i32, i32, i32) {
    match position {
        PanelPosition::Top => (0, 0, round, round),
        PanelPosition::Bottom => (round, round, 0, 0),
        PanelPosition::Right => (round, 0, 0, round),
        PanelPosition::Left => (0, round, round, 0),
    }
}

impl LuaWidget {
    pub(super) fn open_popup_lua(
        &mut self,
        fn_name: &str,
        _field: &mut Field,
        x: i32,
        y: i32,
        root_x: i32,
        root_y: i32,
    ) -> EventResult {
        let f = match self.api.get::<Function>(fn_name) {
            Ok(f) => f,
            Err(_) => return EventResult::None,
        };
        let v = match f.call::<Value>((&self.state, x, y, root_x, root_y)) {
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

        let Value::Table(t) = v else {
            return EventResult::None;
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
        let ma = Rc::clone(&self.menu_action);
        let win_default = corner_radii(self.panel_position, 6);
        let item_default = corner_radii(self.panel_position, 4);

        let opened = match open_lua_popup(
            Rc::clone(&self.x11),
            t,
            root_x,
            root_y,
            self.popup_style,
            win_default,
            item_default,
            Some(&self.state),
            move |action| {
                if action == "toggle_panel_lock" {
                    ma.borrow_mut().toggle_panel_lock = true;
                } else if action == "toggle_widgets_lock" {
                    ma.borrow_mut().toggle_widgets_lock = true;
                } else if let Some(rest) = action.strip_prefix("custom:") {
                    if let Some((wid, msg)) = rest.split_once(':') {
                        ma.borrow_mut().custom_action = Some((wid.to_string(), msg.to_string()));
                    }
                }
            },
        ) {
            Ok(res) => res,
            Err(e) => {
                eprintln!("[lua] popup error: {e}");
                return EventResult::None;
            }
        };

        match opened {
            LuaPopup::None => EventResult::None,
            LuaPopup::Close => EventResult::ClosePopup,
            LuaPopup::Menu(menu) => EventResult::OpenMenu(menu),
            LuaPopup::Window(win) => {
                let spec = match (
                    self.lua.create_registry_value(t.clone()),
                    self.lua.create_registry_value(self.state.clone()),
                ) {
                    (Ok(tk), Ok(sk)) => Some((tk, sk)),
                    _ => None,
                };
                EventResult::OpenPopup(win, spec)
            }
        }
    }
}
