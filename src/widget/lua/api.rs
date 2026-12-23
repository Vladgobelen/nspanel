//! Глобалы Lua: `now_hm`, `now_hms`, `Color`, `Rect`, `json`, `field`,
//! `slider`, `eprintln`.

use mlua::{Lua, Table};

use nstk::color::Color;

use super::field_lua::install as install_field;
use super::json;
use super::slider_lua;

pub fn install(lua: &Lua, globals: &Table) -> mlua::Result<()> {
    // now_hm() -> "14:35"
    globals.set(
        "now_hm",
        lua.create_function(|_, ()| {
            Ok(chrono::Local::now().format("%H:%M").to_string())
        })?,
    )?;

    // now_hms() -> "14:35:07"
    globals.set(
        "now_hms",
        lua.create_function(|_, ()| {
            Ok(chrono::Local::now().format("%H:%M:%S").to_string())
        })?,
    )?;

    // Color.rgb(r, g, b) -> u32
    // Color.rgba(r, g, b, a) -> u32
    let color_t = lua.create_table()?;
    color_t.set(
        "rgb",
        lua.create_function(|_, (r, g, b): (u8, u8, u8)| {
            Ok(Color::rgb(r, g, b).0)
        })?,
    )?;
    color_t.set(
        "rgba",
        lua.create_function(|_, (r, g, b, a): (u8, u8, u8, u8)| {
            Ok(Color::rgba(r, g, b, a).0)
        })?,
    )?;
    globals.set("Color", color_t)?;

    // Rect.new(x, y, w, h) -> {x, y, w, h}
    let rect_t = lua.create_table()?;
    rect_t.set(
        "new",
        lua.create_function(|lua, (x, y, w, h): (i32, i32, i32, i32)| {
            let t = lua.create_table()?;
            t.set("x", x)?;
            t.set("y", y)?;
            t.set("w", w)?;
            t.set("h", h)?;
            Ok(t)
        })?,
    )?;
    globals.set("Rect", rect_t)?;

    // json.decode / json.encode
    json::install(lua, globals)?;

    // field { ... }
    install_field(lua, globals)?;

    // slider { ... }
    slider_lua::install(lua, globals)?;

    // eprintln(...) -> stderr (как Rust eprintln!)
    globals.set(
        "eprintln",
        lua.create_function(|_, args: mlua::Variadic<mlua::Value>| {
            let mut parts: Vec<String> = Vec::with_capacity(args.len());
            for v in args {
                parts.push(value_to_string(&v));
            }
            eprintln!("{}", parts.join("\t"));
            Ok(())
        })?,
    )?;

    Ok(())
}

fn value_to_string(v: &mlua::Value) -> String {
    match v {
        mlua::Value::Nil => "nil".to_string(),
        mlua::Value::Boolean(b) => b.to_string(),
        mlua::Value::Integer(i) => i.to_string(),
        mlua::Value::Number(n) => n.to_string(),
        mlua::Value::String(s) => s.to_string_lossy().to_string(),
        mlua::Value::Table(_) => "<table>".to_string(),
        mlua::Value::Function(_) => "<function>".to_string(),
        _ => "<value>".to_string(),
    }
}