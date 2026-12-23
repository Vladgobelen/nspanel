//! Связь с `nsbridge` по Unix-сокету (`install_socket`, `on_socket_ready_lua`).

use std::rc::Rc;

use mlua::{Function, Value};

use nstk::Field;

use super::super::socket::LuaSocket;
use super::LuaWidget;

impl LuaWidget {
    pub(super) fn install_socket(&self) {
        let globals = self.lua.globals();
        if let Some(ref s) = self.socket {
            let _ = globals.set(
                "socket",
                LuaSocket {
                    widget_id: self.id.clone(),
                    stream: Rc::clone(s),
                },
            );
        } else {
            let _ = globals.set("socket", Value::Nil);
        }
    }

    pub(super) fn on_socket_ready_lua(&mut self, field: &mut Field) {
        self.install_size();
        self.install_socket();
        let f = match self.api.get::<Function>("on_socket_ready") {
            Ok(f) => f,
            Err(_) => return,
        };
        if let Err(e) = f.call::<()>(&self.state) {
            eprintln!("[lua] on_socket_ready error ({}): {e}", self.id);
            self.mark_error();
            return;
        }
        self.mark_ok();
        self.render_field(field);
    }
}
