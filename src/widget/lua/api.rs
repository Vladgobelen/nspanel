//! Глобальные функции и константы для Lua-виджетов (`Color`, `eprintln`, `slider`, `input`).

use mlua::{Lua, Table};

pub fn install(lua: &Lua, globals: &Table) -> mlua::Result<()> {
    let color_tbl = lua.create_table()?;
    let rgb = lua.create_function(|_, (r, g, b): (u8, u8, u8)| {
        Ok(0xFF00_0000u32 | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    })?;
    let rgba = lua.create_function(|_, (r, g, b, a): (u8, u8, u8, u8)| {
        Ok(((a as u32) << 24) | ((r as u32) << 16) | ((g as u32) << 8) | (b as u32))
    })?;
    color_tbl.set("rgb", rgb)?;
    color_tbl.set("rgba", rgba)?;
    globals.set("Color", color_tbl)?;

    let eprint = lua.create_function(|_, args: mlua::Variadic<mlua::Value>| {
        let mut parts = Vec::with_capacity(args.len());
        for v in args {
            let s = match v {
                mlua::Value::String(s) => s.to_string_lossy().to_string(),
                mlua::Value::Integer(n) => n.to_string(),
                mlua::Value::Number(n) => n.to_string(),
                mlua::Value::Boolean(b) => b.to_string(),
                mlua::Value::Nil => "nil".into(),
                _ => format!("{v:?}"),
            };
            parts.push(s);
        }
        eprintln!("{}", parts.join(" "));
        Ok(())
    })?;
    globals.set("eprintln", eprint)?;

    let slider_fn = lua.create_function(|_, t: Table| {
        t.set("__slider", true)?;
        Ok(t)
    })?;
    globals.set("slider", slider_fn)?;

    let input_fn = lua.create_function(|_, t: Table| {
        t.set("__input", true)?;
        Ok(t)
    })?;
    globals.set("input", input_fn)?;

    Ok(())
}
