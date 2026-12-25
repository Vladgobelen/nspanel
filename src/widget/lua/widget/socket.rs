//! Связь с `nsbridge` через общий сокет панели с подробным логированием ошибок Lua.

use mlua::Function;

use nstk::Field;

use super::LuaWidget;

impl LuaWidget {
    pub(super) fn on_socket_frames_lua(&mut self, field: &mut Field, frames: &[Vec<u8>]) -> bool {
        if self.disabled {
            eprintln!("[lua:{}] skip on_socket_ready (widget disabled)", self.id);
            return false;
        }
        let Ok(f) = self.api.get::<Function>("on_socket_ready") else {
            return false;
        };

        *self.incoming_frames.borrow_mut() = frames.to_vec();

        let res = f.call::<()>(&self.state);
        self.incoming_frames.borrow_mut().clear();

        if let Err(e) = res {
            eprintln!("[lua:{}] on_socket_ready ERROR: {e}", self.id);
            self.mark_error();
            return false;
        }
        self.mark_ok();
        self.render_field(field);
        true
    }
}
