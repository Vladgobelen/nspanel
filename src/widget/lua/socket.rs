//! `socket` userdata для Lua-виджетов (`socket:read()`, `socket:write(frame)`).
//!
//! `socket:read()` возвращает пакет фреймов, прочитанный общим сокетом панели
//! за текущее событие. `socket:write(frame)` пишет в общий сокет панели.

use std::cell::RefCell;
use std::rc::Rc;

use mlua::{Lua, LuaString, UserData, UserDataMethods};

use crate::bridge::ipc::UnixStreamClient;

pub struct LuaSocket {
    pub widget_id: String,
    pub stream: Rc<RefCell<UnixStreamClient>>,
    pub incoming: Rc<RefCell<Vec<Vec<u8>>>>,
}

impl UserData for LuaSocket {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method_mut("read", |lua: &Lua, this, ()| {
            let frames_tbl = lua.create_table()?;
            let frames = this.incoming.borrow();
            for (i, body) in frames.iter().enumerate() {
                let s = lua.create_string(body)?;
                frames_tbl.set(i + 1, s)?;
            }
            Ok(frames_tbl)
        });

        methods.add_method_mut("write", |_, this, data: LuaString| {
            let bytes = data.as_bytes();
            match this.stream.borrow_mut().write_all(&bytes) {
                Ok(()) => Ok(true),
                Err(e) => {
                    eprintln!("[SOCK] '{}' write err: {e}", this.widget_id);
                    Ok(false)
                }
            }
        });
    }
}
