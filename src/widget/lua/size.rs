//! `size:set_length(n)` — изменить длину виджета вдоль панели.
//!
//! Одна ответственность: `LuaSize` — `UserData`-обёртка, через
//! которую Lua-виджет сообщает панели, что его длина вдоль главной
//! оси теперь `n` пикселей.
//!
//! ## Что делает
//!
//! - `size:set_length(n)` — записать `n` в `length`, поставить
//!   `relayout_dirty = true`. Панель при следующем `refresh_sizes`
//!   пересчитает размер `Field` и сделает `reflow`.
//!
//! ## Как используется
//!
//! В Lua:
//! ```lua
//! M.on_socket_ready = function(state)
//!     local len = #state.items * (ICON_SIZE + ICON_GAP)
//!     size:set_length(len)
//! end
//! ```
//!
//! ## Чего здесь НЕТ
//!
//! - пересчёта `positions` (это `panel/layout.rs::reflow`);
//! - рендера (это `panel/render.rs`).

use std::cell::Cell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use mlua::{UserData, UserDataMethods};

pub struct LuaSize {
    /// Длина вдоль главной оси. `None` — не задана (размер по
    /// `size_mode`/`ratio`).
    pub length: Rc<Cell<Option<u32>>>,
    /// Флаг «layout грязный» (нужен `reflow` в `Panel::refresh_sizes`).
    pub dirty: Arc<AtomicBool>,
    /// id виджета (для отладки).
    pub widget_id: String,
}

impl UserData for LuaSize {
    fn add_methods<M: UserDataMethods<Self>>(methods: &mut M) {
        methods.add_method("set_length", |_, this, n: u32| {
            this.length.set(Some(n));
            this.dirty.store(true, Ordering::Relaxed);
            Ok(())
        });
    }
}