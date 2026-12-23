//! Сокет к nsbridge.

use mlua::{Function, Value};

use nstk::Field;

use super::super::socket::LuaSocket;
use super::LuaWidget;

impl LuaWidget {
    pub(super) fn install_socket(&self) {
        if let Some(client) = &self.socket {
            if let Ok(clone) = client.try_clone() {
                let _ = self.lua.globals().set(
                    "socket",
                    LuaSocket {
                        client: clone,
                        pending: Vec::new(),
                    },
                );
                return;
            }
        }
        let _ = self.lua.globals().set("socket", Value::Nil);
    }

    pub(super) fn drain_socket(&mut self) {
        if let Some(client) = &mut self.socket {
            let mut buf = [0u8; 4096];
            loop {
                match client.read_into(&mut buf) {
                    Ok(0) => break,
                    Ok(_) => {}
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }
        }
    }

    pub(super) fn on_socket_ready_lua(&mut self, field: &mut Field) {
        let has_handler = !self.disabled
            && self.api.get::<Function>("on_socket_ready").is_ok();

        if has_handler {
            self.install_size();
            self.install_socket();
            let f = self.api.get::<Function>("on_socket_ready").unwrap();
            match f.call::<()>(&self.state) {
                Ok(()) => self.mark_ok(),
                Err(e) => {
                    eprintln!("[lua] on_socket_ready error: {e}");
                    self.mark_error();
                    self.drain_socket();
                    return;
                }
            }
            self.render_field(field);
        } else {
            self.drain_socket();
        }
    }
}