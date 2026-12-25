//! Доменные функции панели для Lua-виджетов (`set_color_temp`).

use std::rc::Rc;

use mlua::{Lua, Table};
use nstk::x11::X11Backend;

pub fn install(lua: &Lua, globals: &Table, x11: Rc<X11Backend>) -> mlua::Result<()> {
    let temp_fn = lua.create_function(move |_, kelvin: Option<u32>| {
        let _ = x11.set_color_temp(kelvin);
        Ok(())
    })?;
    globals.set("set_color_temp", temp_fn)?;

    Ok(())
}
