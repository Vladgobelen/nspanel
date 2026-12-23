//! `socket:read` / `socket:write` — обмен с nsbridge.
//!
//! Одна ответственность: `LuaSocket` — `UserData`-обёртка над
//! `UnixStreamClient` + `frame::parse_frames`. Читает фреймы из
//! сокета, отдаёт payload'ы в Lua; пишет байты в сокет.
//!
//! ## Что делает
//!
//! - `socket:read()` → Lua-таблица строк (payload фреймов).
//!   Формат фрейма: 4 байта длины (BE) + payload. `LuaSocket` держит
//!   `pending: Vec<u8>` — неразобранный хвост между вызовами.
//! - `socket:write(bytes)` — отправить байты в сокет. Обычно:
//!   `socket:write(string.pack(">I4", #msg) .. msg)`.
//!
//! ## Как используется
//!
//! В Lua:
//! ```lua
//! M.on_socket_ready = function(state)
//!     local frames = socket:read()
//!     for _, frame in ipairs(frames) do
//!         local data = json.decode(frame)
//!         -- ...
//!     end
//! end
//! ```
//!
//! ## Чего здесь НЕТ
//!
//! - транспорта (это `bridge/ipc/socket.rs`);
//! - фрейминга (это `bridge/ipc/frame.rs`);
//! - знания о том, что внутри payload (это виджет).

use mlua::{LuaString, UserData, UserDataMethods};

use crate::bridge::ipc::{frame, UnixStreamClient};

pub struct LuaSocket {
    /// Клон сокета (чтобы не отбирать fd у основного `sockets` в
    /// `app/loop.rs`). `try_clone` делается в `LuaWidget::install_socket`.
    pub client: UnixStreamClient,
    /// Неразобранный хвост фреймов. Живёт между вызовами `read`.
    pub pending: Vec<u8>,
}

impl UserData for LuaSocket {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        // socket:read() -> { "payload1", "payload2", ... }
        methods.add_method_mut("read", |lua, this, ()| {
            // 1. Вычитать всё доступное из сокета в pending.
            let mut temp = [0u8; 4096];
            loop {
                match this.client.read_into(&mut temp) {
                    Ok(0) => break, // EOF — дальше read смысла нет
                    Ok(n) => this.pending.extend_from_slice(&temp[..n]),
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => break,
                    Err(_) => break,
                }
            }

            // 2. Разрезать pending на готовые фреймы.
            let frames = frame::parse_frames(&mut this.pending).unwrap_or_default();

            // 3. Отдать payload'ы в Lua как массив строк.
            let t = lua.create_table()?;
            for (i, payload) in frames.into_iter().enumerate() {
                let s = String::from_utf8_lossy(&payload).to_string();
                t.set(i + 1, s)?;
            }
            Ok(t)
        });

        // socket:write(bytes) — отправить байты как есть.
        // Фрейминг — на Lua-стороне: `string.pack(">I4", #msg) .. msg`.
        methods.add_method_mut("write", |_, this, data: LuaString| {
            let bytes = data.as_bytes();
            this.client.write_all(&bytes).map_err(mlua::Error::external)?;
            Ok(())
        });
    }
}