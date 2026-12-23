//! `render_field` — вызов `M.render` и применение результата.

use mlua::{Function, Value};

use nstk::{Field, Rect};

use super::super::field_lua::apply_table_to_field;
use super::LuaWidget;

impl LuaWidget {
    pub(super) fn render_field(&mut self, field: &mut Field) {
        if self.disabled {
            return;
        }
        self.install_size();
        self.install_socket();

        let render = match self.api.get::<Function>("render") {
            Ok(f) => f,
            Err(_) => return,
        };
        let area = Rect::new(0, 0, field.w, field.h);
        let area_t = match self.lua.create_table() {
            Ok(t) => t,
            Err(_) => return,
        };
        let _ = area_t.set("x", area.x);
        let _ = area_t.set("y", area.y);
        let _ = area_t.set("w", area.w);
        let _ = area_t.set("h", area.h);

        let result: Value = match render.call((&self.state, &area_t)) {
            Ok(v) => {
                self.mark_ok();
                v
            }
            Err(e) => {
                eprintln!("[lua] render error: {e}");
                self.mark_error();
                return;
            }
        };

        if let Value::Table(t) = result {
            let has_size = t.get::<i32>("w").is_ok() && t.get::<i32>("h").is_ok();
            let has_pos = t.get::<i32>("x").is_ok() && t.get::<i32>("y").is_ok();
            let (x, y) = (field.x, field.y);

            apply_table_to_field(&t, field, &self.lua, &self.state, Some(&self.x11));

            if !has_pos {
                field.set_position(x, y);
            }
            if !has_size {
                // не трогаем размер
            }

            eprintln!(
                "[lua:{}] render_field applied: rect=({},{},{},{}) layer={}",
                self.id, field.x, field.y, field.w, field.h, field.layer
            );
        }
    }
}