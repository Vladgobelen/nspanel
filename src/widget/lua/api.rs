//! Глобальные функции и константы для Lua-виджетов (`Color`, `eprintln`, `slider`, `input`, `ipc_request`, `set_color_temp`).

use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::rc::Rc;
use std::time::Duration;

use mlua::{Lua, Table, Value};
use nstk::x11::X11Backend;

pub fn install(lua: &Lua, globals: &Table, x11: Rc<X11Backend>) -> mlua::Result<()> {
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

    let ipc_fn = lua.create_function(|lua, (sock_path, payload): (String, String)| {
        let Ok(mut stream) = UnixStream::connect(&sock_path) else {
            return Ok(Value::Nil);
        };
        let _ = stream.set_read_timeout(Some(Duration::from_millis(80)));
        let _ = stream.set_write_timeout(Some(Duration::from_millis(80)));

        let mut msg = payload;
        if !msg.ends_with('\n') {
            msg.push('\n');
        }
        if stream.write_all(msg.as_bytes()).is_err() {
            return Ok(Value::Nil);
        }

        let mut reply = String::new();
        let mut reader = BufReader::new(stream);
        match reader.read_line(&mut reply) {
            Ok(n) if n > 0 => Ok(Value::String(lua.create_string(reply.trim_end())?)),
            _ => Ok(Value::Nil),
        }
    })?;
    globals.set("ipc_request", ipc_fn)?;

    let temp_fn = lua.create_function(move |_, kelvin: Option<u32>| {
        let _ = x11.set_color_temp(kelvin);
        Ok(())
    })?;
    globals.set("set_color_temp", temp_fn)?;

    Ok(())
}
